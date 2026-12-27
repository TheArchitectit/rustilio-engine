// spec: gate-wire-04
//! Policy test for `gate-wire-04`: the fleet runner image carries the pinned
//! Rust and gate toolchain.
//!
//! The implementer is `ops/ci/fleet-image/REQUIREMENTS.md` (the pin contract)
//! plus `ops/ci/fleet-image/Containerfile` (the build). Neither is a scanned
//! source extension, so this test reads both and asserts:
//!   1. every pinned tool row in the contract table has a matching fail-closed
//!      assertion in the Containerfile, and no row is left unmapped; and
//!   2. every pinned version in the Containerfile matches the version named in
//!      REQUIREMENTS.md.
//!
//! What it does NOT cover: it does not build the image. That the image actually
//! resolves these tools is proven by build/CI evidence (a built tag and its
//! gate-report lines), not by this static check; the UNSET-OPERATOR rows are
//! the operator's to pin and are not invented here.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    fs::read_to_string(root().join(rel)).unwrap_or_else(|_| panic!("{rel} is missing"))
}

/// `ARG KEY=VALUE` lines of the Containerfile, first assignment wins.
fn args(containerfile: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in containerfile.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("ARG ") else {
            continue;
        };
        let Some((key, value)) = rest.split_once('=') else {
            continue;
        };
        map.entry(key.trim().to_string())
            .or_insert_with(|| value.trim().to_string());
    }
    map
}

#[derive(Clone)]
struct Row {
    tool: String,
}

/// Data rows of the contract table in REQUIREMENTS.md.
fn contract_rows(requirements: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut in_table = false;
    for line in requirements.lines() {
        if line.starts_with("| Tool |") {
            in_table = true;
            continue;
        }
        if !in_table {
            continue;
        }
        if !line.starts_with("| ") {
            break;
        }
        let cells: Vec<&str> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cells.len() < 4 || cells.iter().all(|cell| cell.chars().all(|c| c == '-')) {
            continue;
        }
        rows.push(Row {
            tool: cells[0].to_string(),
        });
    }
    rows
}

/// The fail-closed assertion an operator must see in the Containerfile for a
/// given contract row. A row whose label is not here fails the test, so a new
/// requirement cannot silently arrive without an assertion.
fn required_assertions(tool: &str) -> Option<&'static [&'static str]> {
    let tool = tool.to_ascii_lowercase();
    let needles: &'static [&'static str] = if tool.starts_with("base distro") {
        &[
            "ARG BASE_IMAGE=debian:13-slim",
            "/etc/debian_version",
            "13*",
        ]
    } else if tool.starts_with("rust toolchain") {
        &["ARG RUST_VERSION=1.100.1", "rustc ${RUST_VERSION} "]
    } else if tool.starts_with("rustfmt") {
        &["--component rustfmt", "grep -q '^rustfmt-'"]
    } else if tool.starts_with("clippy") {
        &["--component clippy", "grep -q '^clippy-'"]
    } else if tool.starts_with("rust-src") {
        &["--component rust-src", "grep -q '^rust-src'"]
    } else if tool.starts_with("rust target") {
        &[
            "ARG RUST_TARGET=x86_64-unknown-linux-gnu",
            "rustc --print target-list",
        ]
    } else if tool.starts_with("build-essential") {
        &["build-essential", "command -v cc"]
    } else if tool.starts_with("pkg-config") {
        &["pkg-config", "command -v pkg-config"]
    } else if tool.starts_with("ca-certificates") {
        &["ca-certificates", "/etc/ssl/certs/ca-certificates.crt"]
    } else if tool.starts_with("git") {
        &["command -v git"]
    } else if tool.starts_with("curl") {
        &["command -v curl"]
    } else if tool.starts_with("python3") {
        &["python3-venv", "command -v python3", "import venv"]
    } else if tool.starts_with("node") {
        &[
            "ARG NODE_VERSION=20.20.2",
            "node --version",
            "v${NODE_VERSION}",
        ]
    } else if tool.starts_with("gitleaks") {
        &[
            "ARG GITLEAKS_VERSION=8.30.1",
            "ARG GITLEAKS_SHA256=551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb",
            "sha256sum -c -",
            "gitleaks version",
        ]
    } else if tool.starts_with("openspec cli") {
        &[
            "ARG OPENSPEC_VERSION=1.14.3",
            "openspec --version",
            "${OPENSPEC_VERSION}",
        ]
    } else if tool.starts_with("typescript") {
        &[
            "ARG TYPESCRIPT_VERSION=5.9.3",
            "createSourceFile",
            "ScriptTarget",
        ]
    } else if tool.starts_with("libicu") {
        &["libicu-dev", "ldconfig -p | grep -q 'libicu'", "ICU"]
    } else if tool.starts_with("aiggp framework") {
        &[
            "ARG AIGGP_COMMIT=3990af58bf649cff9b334025f81f38b182135d25",
            "COPY aiggp/",
            "/opt/devgate",
        ]
    } else if tool.starts_with("runner user") {
        &[
            "CARGO_HOME=",
            "PATH=",
            "/home/runner/.cargo/bin",
            "settings.toml",
            "${CARGO_HOME}/bin",
        ]
    } else if tool.starts_with("workdir") {
        &["WORKDIR /work"]
    } else if tool.starts_with("no kernel content") {
        &["! command -v dkms", "! command -v mokutil", "/lib/modules"]
    } else {
        return None;
    };
    Some(needles)
}

/// The version pins the contract names, and where the Containerfile must carry
/// the same value.
const PIN_PAIRS: &[(&str, &str, &str)] = &[
    ("**1.100.1**", "RUST_VERSION", "1.100.1"),
    ("**20.20.2**", "NODE_VERSION", "20.20.2"),
    ("**8.30.1**", "GITLEAKS_VERSION", "8.30.1"),
    ("**1.14.3**", "OPENSPEC_VERSION", "1.14.3"),
    ("**5.9.3**", "TYPESCRIPT_VERSION", "5.9.3"),
    (
        "3990af58bf649cff9b334025f81f38b182135d25",
        "AIGGP_COMMIT",
        "3990af58bf649cff9b334025f81f38b182135d25",
    ),
    (
        "x86_64-unknown-linux-gnu",
        "RUST_TARGET",
        "x86_64-unknown-linux-gnu",
    ),
    (
        "551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb",
        "GITLEAKS_SHA256",
        "551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb",
    ),
    ("debian:13-slim", "BASE_IMAGE", "debian:13-slim"),
];

#[test]
fn every_contract_row_has_a_fail_closed_assertion() {
    let requirements = read("ops/ci/fleet-image/REQUIREMENTS.md");
    let containerfile = read("ops/ci/fleet-image/Containerfile");
    let rows = contract_rows(&requirements);
    assert_eq!(
        rows.len(),
        21,
        "the contract table holds {} row(s); a new row must add a mapping and an assertion",
        rows.len()
    );
    for row in &rows {
        let Some(needles) = required_assertions(&row.tool) else {
            panic!(
                "contract row {:?} has no fail-closed assertion mapping",
                row.tool
            );
        };
        for needle in needles {
            assert!(
                containerfile.contains(needle),
                "contract row {:?} expects the assertion {needle:?}, absent from the Containerfile",
                row.tool
            );
        }
    }
}

#[test]
fn containerfile_pins_match_the_requirement_versions() {
    let requirements = read("ops/ci/fleet-image/REQUIREMENTS.md");
    let containerfile = read("ops/ci/fleet-image/Containerfile");
    let args = args(&containerfile);
    for (named_in_requirements, arg_key, value) in PIN_PAIRS {
        assert!(
            requirements.contains(named_in_requirements),
            "REQUIREMENTS.md no longer names the pin {named_in_requirements:?}"
        );
        let actual = args
            .get(*arg_key)
            .unwrap_or_else(|| panic!("the Containerfile does not set ARG {arg_key}"));
        assert_eq!(
            actual, value,
            "ARG {arg_key} is {actual:?} but REQUIREMENTS.md names {value:?}"
        );
    }
}

#[test]
fn the_image_carries_the_rust_gate_surface() {
    let containerfile = read("ops/ci/fleet-image/Containerfile");
    // The Wave-4 Rust gate list named by REQUIREMENTS.md needs the component
    // and target pins above; this asserts the toolchain install command asks
    // for the explicit version and every component at once.
    for needle in [
        "--default-toolchain ${RUST_VERSION}",
        "--target ${RUST_TARGET}",
        "--component rustfmt",
        "--component clippy",
        "--component rust-src",
    ] {
        assert!(
            containerfile.contains(needle),
            "the Rust toolchain install is missing {needle:?}"
        );
    }
}
