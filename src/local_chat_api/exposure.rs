// spec: product-loopback-08
//! Explicit host exposure: scope, credential and `Host` allowlist.
//!
//! The HTTP server binds the loopback address by default. A non-loopback
//! exposure exists only when it is explicitly requested — never inferred from
//! a bind address, an interface list or an environment default. An exposure
//! selects exactly one declared scope (`allowlist`, `lan`, `tailnet`, `any`),
//! resolves it to its client addresses, binds within it, and admits only
//! clients inside it. An exposed server requires a bearer credential on every
//! request and answers only requests whose `Host` header is in the declared
//! allowlist. Startup refuses an exposure without a credential, without a
//! `Host` allowlist, or whose scope cannot resolve — never widening to a
//! broader scope or to an unauthenticated listener.
//!
//! Requests are checked before routing and before any model work: out-of-scope
//! client or unallowlisted `Host` is the forbidden class (403); a missing or
//! wrong bearer credential is the unauthorized class (401). The credential
//! value is never logged, never formatted and never part of the exposure
//! record.

use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;

use super::exposure_scope::resolve_scope;
pub use super::exposure_scope::{
    ClientRule, ExposureError, ExposureScope, ObservedInterfaces, TAILNET_RANGE,
};

/// Where a bearer credential comes from: an environment variable name or a
/// file path. Never the value itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CredentialSource {
    Env(String),
    File(PathBuf),
}

impl CredentialSource {
    /// The source label for evidence records: the name or path, never a value.
    pub fn label(&self) -> String {
        match self {
            CredentialSource::Env(name) => format!("env:{name}"),
            CredentialSource::File(path) => format!("file:{}", path.display()),
        }
    }

    /// Load the credential value. A missing or empty credential is refused.
    pub fn load(&self) -> Result<Credential, ExposureError> {
        let raw = match self {
            CredentialSource::Env(name) => std::env::var(name).map_err(|_| {
                ExposureError::MissingCredential(format!("environment variable {name}"))
            })?,
            CredentialSource::File(path) => std::fs::read_to_string(path).map_err(|_| {
                ExposureError::MissingCredential(format!("credential file {}", path.display()))
            })?,
        };
        let value = raw.trim();
        if value.is_empty() {
            return Err(ExposureError::EmptyCredential);
        }
        Ok(Credential(value.to_string()))
    }
}

/// The bearer credential. Its value is never shown: `Debug` and `Display`
/// redact it.
#[derive(Clone, PartialEq, Eq)]
pub struct Credential(String);

impl Credential {
    /// Compare a presented secret in constant time.
    fn matches(&self, presented: &str) -> bool {
        let a = self.0.as_bytes();
        let b = presented.as_bytes();
        if a.len() != b.len() {
            return false;
        }
        let mut diff = 0u8;
        for (x, y) in a.iter().zip(b.iter()) {
            diff |= x ^ y;
        }
        diff == 0
    }
}

impl std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Credential(Redacted)")
    }
}

impl std::fmt::Display for Credential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[redacted]")
    }
}

/// The declared `Host` allowlist, checked before routing. Entries are exact
/// `host` or `host:port` strings matched case-insensitively.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostAllowlist {
    entries: Vec<String>,
}

impl HostAllowlist {
    pub fn new(entries: Vec<String>) -> Self {
        Self { entries }
    }

    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn matches(&self, host: &str) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.eq_ignore_ascii_case(host))
    }
}

/// A refused request at the exposure layer, before routing and model work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthRejection {
    pub status: u16,
    pub kind: &'static str,
    pub code: &'static str,
    pub message: String,
}

/// A resolved, configured exposure.
#[derive(Clone, Debug)]
pub struct Exposure {
    scope: ExposureScope,
    rules: Vec<ClientRule>,
    bind: IpAddr,
    hosts: HostAllowlist,
    credential: Option<(CredentialSource, Credential)>,
    /// True for the untouched default surface, whose refusals keep the
    /// historical `local_only` class.
    loopback_default: bool,
}

impl Exposure {
    /// The default: loopback only, no credential, and the historical
    /// `127.0.0.1:<port>` / `localhost:<port>` Host rule.
    pub fn loopback() -> Self {
        Self {
            scope: ExposureScope::Loopback,
            rules: vec![
                ClientRule::host(IpAddr::V4(Ipv4Addr::LOCALHOST)),
                ClientRule::host(IpAddr::V6(std::net::Ipv6Addr::LOCALHOST)),
            ],
            bind: IpAddr::V4(Ipv4Addr::LOCALHOST),
            hosts: HostAllowlist::default(),
            credential: None,
            loopback_default: true,
        }
    }

    /// Configure an exposure from an explicitly named scope. An exposed scope
    /// refuses without a credential and without a `Host` allowlist, and an
    /// unresolvable scope refuses instead of widening.
    pub fn configure(
        scope: ExposureScope,
        hosts: HostAllowlist,
        credential: Option<CredentialSource>,
        observed: &ObservedInterfaces,
    ) -> Result<Self, ExposureError> {
        if scope == ExposureScope::Loopback {
            let mut exposure = Self::loopback();
            if !hosts.is_empty() {
                exposure.hosts = hosts;
                exposure.loopback_default = false;
            }
            return Ok(exposure);
        }
        if hosts.is_empty() {
            return Err(ExposureError::MissingHostAllowlist);
        }
        let (rules, bind) = resolve_scope(&scope, observed)?;
        let credential = match credential {
            None => return Err(ExposureError::MissingCredential("a named source".into())),
            Some(source) => {
                let value = source.load()?;
                (source, value)
            }
        };
        Ok(Self {
            scope,
            rules,
            bind,
            hosts,
            credential: Some(credential),
            loopback_default: false,
        })
    }

    /// The scope this exposure serves.
    pub fn scope(&self) -> &ExposureScope {
        &self.scope
    }

    /// The resolved client rules.
    pub fn rules(&self) -> &[ClientRule] {
        &self.rules
    }

    /// The address the listener binds for this scope.
    pub fn bind_ip(&self) -> IpAddr {
        self.bind
    }

    /// Check one request before routing and before any model work: client
    /// scope first, then the `Host` allowlist, then the bearer credential.
    /// The credential value is never placed in a message.
    pub fn authorize(
        &self,
        port: u16,
        client: Option<IpAddr>,
        host: Option<&str>,
        authorization: Option<&str>,
    ) -> Result<(), AuthRejection> {
        let default_class = |message: &str| {
            let code = if self.loopback_default {
                "local_only"
            } else {
                "forbidden"
            };
            AuthRejection {
                status: 403,
                kind: "invalid_request_error",
                code,
                message: message.to_string(),
            }
        };
        let Some(client) = client else {
            return Err(default_class(if self.loopback_default {
                "Only local non-browser clients are supported."
            } else {
                "The client is outside the exposure scope."
            }));
        };
        if !self.rules.iter().any(|rule| rule.contains(client)) {
            return Err(default_class(if self.loopback_default {
                "Only local non-browser clients are supported."
            } else {
                "The client is outside the exposure scope."
            }));
        }
        let host_ok = if self.loopback_default {
            host.is_some_and(|host| {
                host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
            })
        } else {
            host.is_some_and(|host| self.hosts.matches(host))
        };
        if !host_ok {
            return Err(default_class(if self.loopback_default {
                "Only local non-browser clients are supported."
            } else {
                "The Host header is not in the declared allowlist."
            }));
        }
        if let Some((_, credential)) = &self.credential {
            let presented = authorization
                .and_then(|value| value.strip_prefix("Bearer "))
                .unwrap_or("");
            if !credential.matches(presented) {
                return Err(AuthRejection {
                    status: 401,
                    kind: "invalid_request_error",
                    code: "unauthorized",
                    message: String::from(
                        "A valid bearer credential is required; it is never echoed.",
                    ),
                });
            }
        }
        Ok(())
    }

    /// The exposure record for evidence: the scope, the bind class, the client
    /// and `Host` allowlists and the credential source label — never the
    /// credential value.
    pub fn record(&self) -> String {
        let scope = match &self.scope {
            ExposureScope::Loopback => String::from("loopback"),
            ExposureScope::Allowlist(_) => String::from("allowlist"),
            ExposureScope::Lan => String::from("lan"),
            ExposureScope::Tailnet => String::from("tailnet"),
            ExposureScope::Any => String::from("any"),
        };
        let rules: Vec<String> = self
            .rules
            .iter()
            .map(|rule| format!("{}/{}", rule.addr, rule.prefix))
            .collect();
        let hosts = self.hosts.entries();
        let source = self
            .credential
            .as_ref()
            .map(|(source, _)| source.label())
            .unwrap_or_else(|| String::from("none"));
        format!(
            "exposure: scope={scope} bind={} clients=[{}] hosts=[{}] credential_source={source}",
            self.bind,
            rules.join(","),
            hosts.join(","),
        )
    }
}

/// The exposure settings from the environment. The scope is read only from
/// `RUSTILIO_CHAT_EXPOSURE` when it is explicitly set; without it the surface
/// stays loopback and nothing is inferred from any other variable.
pub fn from_env() -> Result<Exposure, ExposureError> {
    let scope_name = std::env::var("RUSTILIO_CHAT_EXPOSURE").unwrap_or_default();
    let scope_name = scope_name.trim();
    if scope_name.is_empty() || scope_name == "loopback" {
        return Ok(Exposure::loopback());
    }
    let entries = |name: &str| -> Vec<String> {
        std::env::var(name)
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(str::to_string)
            .collect()
    };
    let scope = match scope_name {
        "allowlist" => {
            let mut rules = Vec::new();
            for entry in entries("RUSTILIO_CHAT_CLIENT_ALLOWLIST") {
                rules.push(ClientRule::parse(&entry)?);
            }
            ExposureScope::Allowlist(rules)
        }
        "lan" => ExposureScope::Lan,
        "tailnet" => ExposureScope::Tailnet,
        "any" => ExposureScope::Any,
        other => {
            return Err(ExposureError::UnresolvedScope(format!(
                "`{other}` is not a declared scope (loopback, allowlist, lan, tailnet, any)"
            )));
        }
    };
    let hosts = HostAllowlist::new(entries("RUSTILIO_CHAT_HOST_ALLOWLIST"));
    let credential = if let Ok(path) = std::env::var("RUSTILIO_CHAT_CREDENTIAL_FILE") {
        Some(CredentialSource::File(PathBuf::from(path)))
    } else {
        std::env::var("RUSTILIO_CHAT_CREDENTIAL_ENV")
            .ok()
            .map(CredentialSource::Env)
    };
    Exposure::configure(scope, hosts, credential, &ObservedInterfaces::probe())
}

impl From<AuthRejection> for super::JsonResponse {
    fn from(rejection: AuthRejection) -> Self {
        super::error(
            rejection.status,
            rejection.kind,
            rejection.code,
            &rejection.message,
        )
    }
}

impl super::LoopbackChat {
    /// Bind one listener for an explicitly configured exposure. The default
    /// loopback exposure binds the loopback address exactly like `bind`; an
    /// exposed scope binds the address its scope resolved to, never a broader
    /// one.
    pub fn bind_exposed(
        port: u16,
        model: &'static str,
        exposure: Exposure,
    ) -> std::io::Result<Self> {
        let listener = match exposure.bind_ip() {
            IpAddr::V4(v4) => std::net::TcpListener::bind((v4, port))?,
            IpAddr::V6(v6) => std::net::TcpListener::bind((v6, port))?,
        };
        let port = listener.local_addr()?.port();
        let server =
            tiny_http::Server::from_listener(listener, None).map_err(std::io::Error::other)?;
        Ok(Self {
            server,
            port,
            model,
            created: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            output_limit: None,
            context: super::DEFAULT_CONTEXT,
            busy: std::sync::atomic::AtomicBool::new(false),
            next: std::sync::atomic::AtomicU64::new(0),
            admission: super::admission::Admission::new(super::admission::AdmissionLimits::serial()),
            demand: super::admission::Demand::serial(),
            exposure,
            #[cfg(feature = "cuda")]
            settings_ui: None,
        })
    }

    /// The exposure this listener admits through.
    pub fn exposure(&self) -> &Exposure {
        &self.exposure
    }
}
