// completion audit wiring (2027-01-01): requirements this file proves.
// spec: ev-env-02
//   ev-env-02 - evidence records carry no host identifier and no personal absolute path

// spec: ev-env-02
//! Policy test for the evidence-envelope rule `ev-env-02`: a tracked evidence
//! record names its environment by host class and authorization reference,
//! never by a raw hostname, username, personal absolute path or serial.
//!
//! The operator's real topology deny-list lives outside the tree (gitignored),
//! so this test carries a PLACEHOLDER deny-list fixture, in the shape
//! `tests/test_topology_hygiene.py` uses, and asserts the identifier CLASSES
//! over the tracked evidence-record surfaces: QA records (`docs/qa/`), the
//! benchmark window record (`docs/BENCH.md`), release records
//! (`docs/releases/`) and the gate ledger (`ops/ci/GATES.md`).
//!
//! What it does NOT cover: the real operator values (absent from the tree by
//! design); serial numbers or usernames outside the fixture; and the positive
//! clause that a record DOES name its host class and authorization reference —
//! presence needs review, a scan can only prove absence. Those stay
//! review-enforced.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn rel(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

#[derive(Clone)]
struct Rule {
    kind: String,
    value: String,
}

fn load_rules(path: &Path) -> Vec<Rule> {
    let text = fs::read_to_string(path).expect("the deny-list fixture is missing");
    let mut rules = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let kind = parts.next().unwrap_or_default().trim().to_string();
        let value = parts.next().unwrap_or_default().trim().to_string();
        if kind.is_empty() || value.is_empty() {
            continue;
        }
        rules.push(Rule { kind, value });
    }
    assert!(!rules.is_empty(), "the deny-list fixture carries no rules");
    rules
}

/// Parse `a.b.c.d/len` into a network address and prefix length.
fn parse_cidr(value: &str) -> Option<([u8; 4], u32)> {
    let (addr, len) = value.split_once('/')?;
    let len: u32 = len.parse().ok()?;
    if len > 32 {
        return None;
    }
    let octets: Vec<u8> = addr
        .split('.')
        .map(|octet| octet.parse::<u8>().ok())
        .collect::<Option<Vec<_>>>()?;
    if octets.len() != 4 {
        return None;
    }
    Some(([octets[0], octets[1], octets[2], octets[3]], len))
}

fn in_cidr(address: [u8; 4], network: [u8; 4], prefix: u32) -> bool {
    if prefix == 0 {
        return true;
    }
    let address = u32::from_be_bytes(address);
    let network = u32::from_be_bytes(network);
    let mask = u32::MAX << (32 - prefix);
    (address & mask) == (network & mask)
}

/// Every dotted-quad token in `text`, parsed.
fn ipv4_tokens(text: &str) -> Vec<[u8; 4]> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if !bytes[index].is_ascii_digit() {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'.') {
            index += 1;
        }
        let token = &text[start..index];
        let before_ok =
            start == 0 || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'.');
        let after_ok =
            index == bytes.len() || !(bytes[index].is_ascii_alphanumeric() || bytes[index] == b'.');
        if before_ok && after_ok {
            let octets: Vec<u8> = token
                .split('.')
                .map(|octet| octet.parse::<u8>().ok())
                .collect::<Option<Vec<_>>>()
                .unwrap_or_default();
            if octets.len() == 4 {
                tokens.push([octets[0], octets[1], octets[2], octets[3]]);
            }
        }
    }
    tokens
}

/// Does `text` carry an identifier the rule forbids? The matched value is never
/// returned, so a failure cannot echo it.
fn rule_hits(text: &str, rule: &Rule) -> bool {
    match rule.kind.as_str() {
        "literal" | "dns" | "path" | "user" | "serial" => text
            .to_ascii_lowercase()
            .contains(&rule.value.to_ascii_lowercase()),
        "ipv4_cidr" => match parse_cidr(&rule.value) {
            Some((network, prefix)) => ipv4_tokens(text)
                .into_iter()
                .any(|address| in_cidr(address, network, prefix)),
            None => panic!("the fixture holds an invalid CIDR for kind ipv4_cidr"),
        },
        other => panic!("the fixture holds an unknown rule kind: {other}"),
    }
}

fn evidence_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    let qa = root().join("docs/qa");
    if let Ok(entries) = fs::read_dir(&qa) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "md") {
                files.push(path);
            }
        }
    }
    for rel in ["docs/BENCH.md", "ops/ci/GATES.md"] {
        files.push(root().join(rel));
    }
    let releases = root().join("docs/releases");
    if let Ok(entries) = fs::read_dir(&releases) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "md") {
                files.push(path);
            }
        }
    }
    files
}

#[test]
fn detector_catches_each_identifier_class() {
    let rules = load_rules(&root().join("tests/fixtures/topology-denylist.fixture.txt"));
    let first = |kind: &str| {
        rules
            .iter()
            .find(|rule| rule.kind == kind)
            .unwrap_or_else(|| panic!("the fixture has no {kind} rule"))
    };

    let literal = first("literal");
    assert!(rule_hits(
        &format!("host {} answered", literal.value),
        literal
    ));
    let dns = first("dns");
    assert!(rule_hits(&format!("db01.{} is up", dns.value), dns));
    let path = first("path");
    assert!(rule_hits(&format!("log under {}logs", path.value), path));
    let user = first("user");
    assert!(rule_hits(&format!("run as {}", user.value), user));
    let serial = first("serial");
    assert!(rule_hits(
        &format!("board {} present", serial.value),
        serial
    ));
    let cidr = first("ipv4_cidr");
    let (network, prefix) = parse_cidr(&cidr.value).expect("fixture CIDR");
    let mut inside = network;
    inside[3] = inside[3].wrapping_add(7);
    assert!(in_cidr(inside, network, prefix));
    assert!(rule_hits(
        &format!(
            "peer {}.{}.{}.{} answered",
            inside[0], inside[1], inside[2], inside[3]
        ),
        cidr
    ));
    assert!(!rule_hits("peer 127.0.0.1 answered", cidr));

    // A sanitized QA header carries no raw identifier of any class.
    let clean = "**Cell:** one Ada-generation 16 GiB card, `sm_89`";
    assert!(!rules.iter().any(|rule| rule_hits(clean, rule)));
}

#[test]
fn evidence_records_carry_no_host_identifier() {
    let rules = load_rules(&root().join("tests/fixtures/topology-denylist.fixture.txt"));
    let files = evidence_files();
    assert!(
        files.len() >= 10,
        "expected the QA, benchmark, release and gate evidence surfaces, found {} file(s)",
        files.len()
    );
    let mut violations = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        for rule in &rules {
            if rule_hits(&text, rule) {
                // Name the rule kind and the file, never the matched value.
                violations.push(format!("{}: rule kind {}", rel(file), rule.kind));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "an evidence record carries a denied identifier class:\n{}",
        violations.join("\n")
    );
}

#[test]
fn evidence_records_cite_no_personal_absolute_path() {
    let files = evidence_files();
    assert!(
        files.len() >= 10,
        "expected the evidence surfaces, found {} file(s)",
        files.len()
    );
    let mut violations = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        for needle in ["/home/", "/Users/", "C:\\Users\\"] {
            if text.contains(needle) {
                violations.push(format!("{}: a personal absolute path is pasted", rel(file)));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "a local-only location was pasted instead of described:\n{}",
        violations.join("\n")
    );
}
