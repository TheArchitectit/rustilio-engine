// completion audit wiring (2027-01-01): requirements this file proves.
// spec: product-loopback-08
//   product-loopback-08 - Host exposure is explicit, authenticated and bounded

#![cfg(feature = "local-chat-api")]
//! Explicit, authenticated and bounded host exposure (TK-0096..TK-0102):
//! loopback stays the default; an exposed scope needs a credential and a Host
//! allowlist; each scope admits only its own clients; refusals precede model
//! work. No port is opened: the exposure is configured and authorized directly.

use rustilio_engine::local_chat_api::exposure::{
    ClientRule, CredentialSource, Exposure, ExposureError, ExposureScope, HostAllowlist,
    ObservedInterfaces,
};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;

const SECRET: &str = "s3cr3t-bearer-value";

fn hosts() -> HostAllowlist {
    HostAllowlist::new(vec![
        String::from("api.test"),
        String::from("api.test:8443"),
    ])
}

fn cred(tag: &str) -> (CredentialSource, PathBuf) {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "rustilio-exposure-{}-{tag}.secret",
        std::process::id()
    ));
    std::fs::write(&path, format!("{SECRET}\n")).unwrap();
    (CredentialSource::File(path.clone()), path)
}

fn v4(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(a, b, c, d))
}

#[test]
fn the_default_exposure_stays_loopback_only() {
    let exposure = Exposure::loopback();
    let port = 8090;
    assert!(
        exposure
            .authorize(port, Some(v4(127, 0, 0, 1)), Some("127.0.0.1:8090"), None)
            .is_ok()
    );
    let off = exposure
        .authorize(port, Some(v4(192, 168, 1, 5)), Some("127.0.0.1:8090"), None)
        .expect_err("a non-loopback client is refused");
    assert_eq!(off.status, 403);
    assert_eq!(off.code, "local_only");
    let bad_host = exposure
        .authorize(port, Some(v4(127, 0, 0, 1)), Some("evil.test"), None)
        .expect_err("an unknown Host is refused");
    assert_eq!(bad_host.status, 403);
}

#[test]
fn an_exposed_scope_demands_a_credential_a_host_allowlist_and_a_client() {
    let (source, path) = cred("allowlist");
    let exposure = Exposure::configure(
        ExposureScope::Allowlist(vec![ClientRule::parse("10.1.0.0/16").unwrap()]),
        hosts(),
        Some(source),
        &ObservedInterfaces::default(),
    )
    .expect("a fully specified allowlist exposure configures");
    let ok = exposure.authorize(
        8443,
        Some(v4(10, 1, 2, 3)),
        Some("api.test"),
        Some(format!("Bearer {SECRET}").as_str()),
    );
    assert!(ok.is_ok());
    let no_cred = exposure
        .authorize(8443, Some(v4(10, 1, 2, 3)), Some("api.test"), None)
        .expect_err("no credential");
    assert_eq!(no_cred.status, 401);
    assert_eq!(no_cred.code, "unauthorized");
    let wrong_host = exposure
        .authorize(
            8443,
            Some(v4(10, 1, 2, 3)),
            Some("evil.test"),
            Some(format!("Bearer {SECRET}").as_str()),
        )
        .expect_err("Host not allowlisted");
    assert_eq!(wrong_host.status, 403);
    assert_eq!(wrong_host.code, "forbidden");
    let wrong_client = exposure
        .authorize(
            8443,
            Some(v4(10, 2, 0, 1)),
            Some("api.test"),
            Some(format!("Bearer {SECRET}").as_str()),
        )
        .expect_err("client out of scope");
    assert_eq!(wrong_client.status, 403);
    std::fs::remove_file(path).ok();
}

#[test]
fn an_exposure_without_a_credential_or_allowlist_is_refused() {
    let no_cred = Exposure::configure(
        ExposureScope::Any,
        hosts(),
        None,
        &ObservedInterfaces::default(),
    )
    .expect_err("no credential");
    assert!(matches!(no_cred, ExposureError::MissingCredential(_)));
    let (source, path) = cred("noallow");
    let no_hosts = Exposure::configure(
        ExposureScope::Any,
        HostAllowlist::default(),
        Some(source),
        &ObservedInterfaces::default(),
    )
    .expect_err("no Host allowlist");
    assert_eq!(no_hosts, ExposureError::MissingHostAllowlist);
    std::fs::remove_file(path).ok();
}

#[test]
fn an_unresolvable_scope_is_refused_not_widened() {
    let (source, path) = cred("lan");
    let lan = Exposure::configure(
        ExposureScope::Lan,
        hosts(),
        Some(source),
        &ObservedInterfaces::default(),
    )
    .expect_err("no lan address on this host");
    assert!(matches!(lan, ExposureError::UnresolvedScope(_)));
    std::fs::remove_file(path).ok();
    let (source, path) = cred("tail");
    let tail = Exposure::configure(
        ExposureScope::Tailnet,
        hosts(),
        Some(source),
        &ObservedInterfaces::default(),
    )
    .expect_err("no tailnet interface");
    assert!(matches!(tail, ExposureError::UnresolvedScope(_)));
    std::fs::remove_file(path).ok();
}

#[test]
fn each_scope_admits_only_its_own_clients() {
    // lan: one allowed and one denied client.
    let (source, path) = cred("lanok");
    let observed = ObservedInterfaces {
        lan_subnets: vec![(Ipv4Addr::new(10, 0, 0, 0), 8)],
        lan_bind: Some(Ipv4Addr::new(10, 0, 0, 5)),
        tailnet: None,
    };
    let lan = Exposure::configure(ExposureScope::Lan, hosts(), Some(source), &observed).unwrap();
    assert!(
        lan.authorize(
            8443,
            Some(v4(10, 1, 2, 3)),
            Some("api.test"),
            Some(format!("Bearer {SECRET}").as_str())
        )
        .is_ok()
    );
    assert_eq!(
        lan.authorize(
            8443,
            Some(v4(8, 8, 8, 8)),
            Some("api.test"),
            Some(format!("Bearer {SECRET}").as_str())
        )
        .unwrap_err()
        .status,
        403
    );
    std::fs::remove_file(path).ok();

    // tailnet: one allowed and one denied client.
    let (source, path) = cred("tailok");
    let observed = ObservedInterfaces {
        tailnet: Some(Ipv4Addr::new(100, 64, 0, 9)),
        ..ObservedInterfaces::default()
    };
    let tail =
        Exposure::configure(ExposureScope::Tailnet, hosts(), Some(source), &observed).unwrap();
    assert!(
        tail.authorize(
            8443,
            Some(v4(100, 64, 0, 20)),
            Some("api.test"),
            Some(format!("Bearer {SECRET}").as_str())
        )
        .is_ok()
    );
    assert_eq!(
        tail.authorize(
            8443,
            Some(v4(8, 8, 8, 8)),
            Some("api.test"),
            Some(format!("Bearer {SECRET}").as_str())
        )
        .unwrap_err()
        .status,
        403
    );
    std::fs::remove_file(path).ok();

    // any: every client is in scope, still behind the credential.
    let (source, path) = cred("any");
    let any = Exposure::configure(
        ExposureScope::Any,
        hosts(),
        Some(source),
        &ObservedInterfaces::default(),
    )
    .unwrap();
    assert!(
        any.authorize(
            8443,
            Some(v4(203, 0, 113, 7)),
            Some("api.test"),
            Some(format!("Bearer {SECRET}").as_str())
        )
        .is_ok()
    );
    assert_eq!(
        any.authorize(8443, Some(v4(203, 0, 113, 7)), Some("api.test"), None)
            .unwrap_err()
            .status,
        401
    );
    std::fs::remove_file(path).ok();

    // allowlist: only the named client.
    let (source, path) = cred("alok");
    let allow = Exposure::configure(
        ExposureScope::Allowlist(vec![ClientRule::parse("192.168.50.0/24").unwrap()]),
        hosts(),
        Some(source),
        &ObservedInterfaces::default(),
    )
    .unwrap();
    assert!(
        allow
            .authorize(
                8443,
                Some(v4(192, 168, 50, 9)),
                Some("api.test"),
                Some(format!("Bearer {SECRET}").as_str())
            )
            .is_ok()
    );
    assert_eq!(
        allow
            .authorize(
                8443,
                Some(v4(192, 168, 51, 9)),
                Some("api.test"),
                Some(format!("Bearer {SECRET}").as_str())
            )
            .unwrap_err()
            .status,
        403
    );
    std::fs::remove_file(path).ok();
}

#[test]
fn a_bad_allowlist_entry_is_refused() {
    assert!(ClientRule::parse("10.0.0.0/33").is_err());
    assert!(ClientRule::parse("not-an-address").is_err());
    assert!(ClientRule::parse("::1/129").is_err());
    assert!(ClientRule::new(v4(10, 0, 0, 0), 40).is_err());
    let ok = ClientRule::parse("fd00::/8").unwrap();
    assert!(!ok.contains(IpAddr::V6(Ipv6Addr::LOCALHOST)));
}

#[test]
fn an_ipv6_rule_admits_only_clients_inside_its_prefix() {
    let v6 = |text: &str| IpAddr::V6(text.parse::<Ipv6Addr>().unwrap());
    let fd = ClientRule::parse("fd00::/8").unwrap();
    assert!(
        fd.contains(v6("fd12:3456::1")),
        "an in-prefix IPv6 client is admitted"
    );
    assert!(!fd.contains(v6("::1")), "loopback is outside fd00::/8");
    assert!(
        !fd.contains(v6("fe80::1")),
        "link-local is outside fd00::/8"
    );
    let doc = ClientRule::parse("2001:db8::/32").unwrap();
    assert!(
        doc.contains(v6("2001:db8:1::5")),
        "an in-prefix IPv6 client is admitted"
    );
    assert!(
        !doc.contains(v6("2002::1")),
        "2002::/16 is outside 2001:db8::/32"
    );
    let host = ClientRule::parse("2001:db8::1/128").unwrap();
    assert!(
        host.contains(v6("2001:db8::1")),
        "/128 admits its exact address"
    );
    assert!(
        !host.contains(v6("2001:db8::2")),
        "/128 refuses a sibling address"
    );
    // The tailnet host rule still matches its exact address.
    assert!(ClientRule::host(v4(100, 64, 0, 9)).contains(v4(100, 64, 0, 9)));
}

#[test]
fn the_credential_value_is_never_recorded_or_named() {
    let (source, path) = cred("record");
    let exposure = Exposure::configure(
        ExposureScope::Allowlist(vec![ClientRule::parse("10.1.0.0/16").unwrap()]),
        hosts(),
        Some(source),
        &ObservedInterfaces::default(),
    )
    .unwrap();
    let record = exposure.record();
    assert!(!record.contains(SECRET), "{record}");
    assert!(record.contains("credential_source=file:"));
    let rejection = exposure
        .authorize(
            8443,
            Some(v4(10, 1, 2, 3)),
            Some("api.test"),
            Some(format!("Bearer wrong-{SECRET}").as_str()),
        )
        .unwrap_err();
    assert!(!rejection.message.contains(SECRET));
    std::fs::remove_file(path).ok();
}
