// spec: product-loopback-08
//! Scope resolution and client address matching for the exposure surface.
//!
//! Kept apart from the credential and `Host` allowlist in `exposure`: this
//! module turns a declared scope into its client rules and bind address, and
//! tests whether an address is inside a rule's prefix. It never widens a
//! scope; an unresolvable scope is an error, not a broader bind.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

/// The declared exposure scope. `Loopback` is the default; the rest exist only
/// when named explicitly at configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExposureScope {
    Loopback,
    Allowlist(Vec<ClientRule>),
    Lan,
    Tailnet,
    Any,
}

/// One client address or CIDR in an exposure scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientRule {
    pub addr: IpAddr,
    pub prefix: u8,
}

impl ClientRule {
    /// A rule for one address or CIDR. The prefix must fit the address family.
    pub fn new(addr: IpAddr, prefix: u8) -> Result<Self, ExposureError> {
        let max = if addr.is_ipv4() { 32 } else { 128 };
        if prefix > max {
            return Err(ExposureError::BadAllowlistEntry(format!(
                "{addr}/{prefix} has a prefix longer than its address family"
            )));
        }
        Ok(Self { addr, prefix })
    }

    /// A single-address rule.
    pub fn host(addr: IpAddr) -> Self {
        Self {
            addr,
            prefix: if addr.is_ipv4() { 32 } else { 128 },
        }
    }

    /// Parse `a.b.c.d`, `a.b.c.d/len` or the IPv6 forms.
    pub fn parse(entry: &str) -> Result<Self, ExposureError> {
        let bad =
            || ExposureError::BadAllowlistEntry(format!("`{entry}` is not an IP address or CIDR"));
        let (addr, prefix) = match entry.split_once('/') {
            Some((addr, len)) => {
                let addr: IpAddr = addr.parse().map_err(|_| bad())?;
                let prefix: u8 = len.parse().map_err(|_| bad())?;
                (addr, prefix)
            }
            None => (entry.parse().map_err(|_| bad())?, u8::MAX),
        };
        if prefix == u8::MAX {
            return Ok(Self::host(addr));
        }
        Self::new(addr, prefix)
    }

    /// The network address of this rule's prefix.
    pub fn contains(&self, client: IpAddr) -> bool {
        match (self.addr, client) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                let mask = if self.prefix == 0 {
                    0
                } else {
                    u32::MAX << (32 - u32::from(self.prefix))
                };
                (u32::from(net) & mask) == (u32::from(ip) & mask)
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                // One top-aligned 128-bit mask: `prefix` is bounded to <= 128
                // by `ClientRule::new`, so this compares the prefix bits
                // exactly and cannot widen the rule.
                let mask: u128 = if self.prefix == 0 {
                    0
                } else {
                    u128::MAX << (128 - u32::from(self.prefix))
                };
                (u128::from(net) & mask) == (u128::from(ip) & mask)
            }
            _ => false,
        }
    }
}

/// What the scope resolver observes about the host's own interfaces.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObservedInterfaces {
    /// On-link subnets the host is directly attached to: `(network, prefix)`.
    pub lan_subnets: Vec<(Ipv4Addr, u8)>,
    /// The primary local address for those networks; the `lan` bind address.
    pub lan_bind: Option<Ipv4Addr>,
    /// The tailnet interface address, when a tailnet is present.
    pub tailnet: Option<Ipv4Addr>,
}

/// The documented tailnet address range (Tailscale CGNAT, 100.64.0.0/10).
pub const TAILNET_RANGE: (Ipv4Addr, u8) = (Ipv4Addr::new(100, 64, 0, 0), 10);

impl ObservedInterfaces {
    /// Probe the host: on-link subnets from `/proc/net/route`, the primary
    /// local address and any tailnet address via the UDP source-address trick
    /// (a routing lookup that sends no packets). A host with no readable
    /// routing state simply resolves to nothing, and an unresolvable scope
    /// refuses rather than widening.
    pub fn probe() -> Self {
        let mut lan_subnets = Vec::new();
        if let Ok(text) = std::fs::read_to_string("/proc/net/route") {
            for line in text.lines().skip(1) {
                let fields: Vec<&str> = line.split_whitespace().collect();
                if fields.len() < 8 || fields[0] == "lo" {
                    continue;
                }
                let (Some(dest), Some(mask)) = (hex_le(fields[1]), hex_le(fields[7])) else {
                    continue;
                };
                if dest == 0 {
                    // The default route names no local network.
                    continue;
                }
                let prefix = u32::from(mask).count_ones() as u8;
                lan_subnets.push((Ipv4Addr::from(dest), prefix));
            }
        }
        // The scope model records the IPv4 LAN/tailnet addresses; a v6-only
        // interface is not representable here (open gap, not a widening).
        let lan_bind = udp_source("192.0.2.1:9").and_then(|ip| match ip {
            IpAddr::V4(v4) if !v4.is_loopback() => Some(v4),
            _ => None,
        });
        let tailnet = udp_source(&format!("{}:9", TAILNET_RANGE.0)).and_then(|ip| match ip {
            IpAddr::V4(v4)
                if ClientRule::host(IpAddr::V4(v4)).contains(IpAddr::V4(TAILNET_RANGE.0))
                    || in_prefix(v4, TAILNET_RANGE.0, TAILNET_RANGE.1) =>
            {
                Some(v4)
            }
            _ => None,
        });
        Self {
            lan_subnets,
            lan_bind,
            tailnet,
        }
    }
}

fn in_prefix(ip: Ipv4Addr, net: Ipv4Addr, prefix: u8) -> bool {
    ClientRule {
        addr: IpAddr::V4(net),
        prefix,
    }
    .contains(IpAddr::V4(ip))
}

fn hex_le(field: &str) -> Option<u32> {
    let bytes = u32::from_str_radix(field, 16).ok()?;
    // /proc/net/route prints each address as little-endian hex.
    Some(bytes.swap_bytes())
}

fn udp_source(target: &str) -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect(target).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

/// A refused exposure configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExposureError {
    MissingCredential(String),
    EmptyCredential,
    MissingHostAllowlist,
    UnresolvedScope(String),
    BadAllowlistEntry(String),
}

impl std::fmt::Display for ExposureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExposureError::MissingCredential(source) => {
                write!(f, "exposure requires a bearer credential from {source}")
            }
            ExposureError::EmptyCredential => f.write_str("the bearer credential is empty"),
            ExposureError::MissingHostAllowlist => {
                f.write_str("exposure requires a declared Host allowlist")
            }
            ExposureError::UnresolvedScope(scope) => {
                write!(
                    f,
                    "exposure scope `{scope}` cannot be resolved on this host"
                )
            }
            ExposureError::BadAllowlistEntry(entry) => f.write_str(entry),
        }
    }
}

/// Resolve a scope to its client rules and bind address. An unresolvable
/// scope is refused, never widened.
pub(crate) fn resolve_scope(
    scope: &ExposureScope,
    observed: &ObservedInterfaces,
) -> Result<(Vec<ClientRule>, IpAddr), ExposureError> {
    match scope {
        ExposureScope::Loopback => Ok((
            vec![
                ClientRule::host(IpAddr::V4(Ipv4Addr::LOCALHOST)),
                ClientRule::host(IpAddr::V6(std::net::Ipv6Addr::LOCALHOST)),
            ],
            IpAddr::V4(Ipv4Addr::LOCALHOST),
        )),
        ExposureScope::Allowlist(entries) => {
            if entries.is_empty() {
                return Err(ExposureError::BadAllowlistEntry(String::from(
                    "the allowlist names no client",
                )));
            }
            let all_loopback = entries.iter().all(|rule| match rule.addr {
                IpAddr::V4(v4) => v4.is_loopback(),
                IpAddr::V6(v6) => v6.is_loopback(),
            });
            let bind = if all_loopback {
                IpAddr::V4(Ipv4Addr::LOCALHOST)
            } else {
                IpAddr::V4(Ipv4Addr::UNSPECIFIED)
            };
            Ok((entries.clone(), bind))
        }
        ExposureScope::Lan => {
            let (Some(bind), false) = (observed.lan_bind, observed.lan_subnets.is_empty()) else {
                return Err(ExposureError::UnresolvedScope(String::from("lan")));
            };
            let rules = observed
                .lan_subnets
                .iter()
                .map(|(net, prefix)| ClientRule::new(IpAddr::V4(*net), *prefix))
                .collect::<Result<Vec<_>, _>>()?;
            Ok((rules, IpAddr::V4(bind)))
        }
        ExposureScope::Tailnet => {
            let Some(bind) = observed.tailnet else {
                return Err(ExposureError::UnresolvedScope(String::from("tailnet")));
            };
            let (net, prefix) = TAILNET_RANGE;
            Ok((
                vec![
                    ClientRule::new(IpAddr::V4(net), prefix)?,
                    ClientRule::host(IpAddr::V4(bind)),
                ],
                IpAddr::V4(bind),
            ))
        }
        ExposureScope::Any => Ok((
            vec![
                ClientRule::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0)?,
                ClientRule::new(IpAddr::V6(std::net::Ipv6Addr::UNSPECIFIED), 0)?,
            ],
            IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        )),
    }
}
