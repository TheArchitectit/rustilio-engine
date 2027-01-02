// completion audit wiring (2027-01-01): requirements this file proves.
// spec: product-evidence-16
//   product-evidence-16 - the live-lane manifest, markers and fail-closed plan

//! Always-run enforcement for the direct-inference live lane.
//!
//! The default suite must never need a model, a CUDA library or a device. A
//! test that reads `RUSTILIO_Q35_MODEL`, `RUSTILIO_Q35_BACKEND` or
//! `RUSTILIO_CALIBRATION_MODEL`, or that constructs a CUDA backend, is a
//! live-lane test: it must be `#[ignore]`d
//! with a `live-lane LQ-nnn` marker and have exactly one row in
//! `tests/live-lane.json`. This file fails when that join is broken in either
//! direction, and when a default gate (a workflow, `check-local.sh` or the
//! AIGGP suite script) gains `--ignored` or a model environment.
//!
//! What counts as opening CUDA: the production constructor `Cuda::new(`. The
//! dispatch-free preflight seam `Cuda::new_with_trace(` is deliberately not a
//! live trigger: it runs before any device context, asserts refusal on a host
//! without a device, and is exercised by the always-run driver-lane tests.
//!
//! Detection is static and per file: a test's body plus the bodies of the
//! local functions it calls (transitively), so a diagnostic that reaches the
//! model through a helper is still a live test. It does not resolve calls
//! across files; a live helper belongs in the same file as its test.

#[path = "support/live_lane.rs"]
mod live_lane;

use live_lane::{Budget, Cell, Manifest, Pin, Refusal, Row, Sources};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Environment variables that name a live artifact or select a live backend.
const ENV_TRIGGERS: &[&str] = &[
    "RUSTILIO_Q35_MODEL",
    "RUSTILIO_Q35_BACKEND",
    "RUSTILIO_CALIBRATION_MODEL",
    // The pinned MiniCPM5 pack is a held artifact: a test that reads it can only
    // pass where that artifact is staged, so it is a live test like the others.
    "RUSTILIO_MINICPM5_MODEL",
];

/// Device construction. `Cuda::new(` does not match `Cuda::new_with_trace(`.
const CUDA_TRIGGERS: &[&str] = &["Cuda::new("];

/// Default gates that must stay CPU-only and model-free.
const DEFAULT_GATES: &[&str] = &[
    ".github/workflows/topology-hygiene.yml",
    "scripts/check-local.sh",
    "scripts/run-aiggp-gates.sh",
];

/// Tokens a default gate must never contain.
const GATE_TOKENS: &[&str] = &[
    "--ignored",
    "--include-ignored",
    "RUSTILIO_Q35_MODEL",
    "RUSTILIO_Q35_BACKEND",
];

fn key(file: &str, test: &str) -> String {
    format!("{file}::{test}")
}

#[derive(Debug, Clone)]
struct Function {
    name: String,
    body: String,
    attrs: Vec<String>,
}

impl Function {
    fn is_test(&self) -> bool {
        self.attrs.iter().any(|attr| attr.starts_with("#[test]"))
    }

    fn ignore_reason(&self) -> Option<String> {
        self.attrs.iter().find_map(|attr| {
            let rest = attr.strip_prefix("#[ignore")?.trim_start();
            let rest = rest.strip_prefix('=')?.trim_start();
            let rest = rest.strip_prefix('"')?;
            rest.strip_suffix("\"]").map(str::to_string)
        })
    }
}

/// Top-level and module functions, in source order, each with its attached
/// attributes. Only a line at the function's own indentation that is exactly
/// `}` ends a body, so an inner block or a nested `fn` stays inside it.
fn functions(text: &str) -> Vec<Function> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim_start();
        let name = trimmed
            .strip_prefix("fn ")
            .or_else(|| trimmed.strip_prefix("pub fn "))
            .or_else(|| trimmed.strip_prefix("async fn "))
            .and_then(|rest| rest.split('(').next())
            .map(str::trim)
            .filter(|name| {
                !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
        let Some(name) = name else {
            index += 1;
            continue;
        };
        let Some(end) = (index + 1..lines.len()).find(|&line| {
            let candidate = lines[line];
            candidate.len() - candidate.trim_start().len() == indent && candidate.trim() == "}"
        }) else {
            index += 1;
            continue;
        };
        let mut attrs = Vec::new();
        let mut cursor = index;
        while cursor > 0 {
            cursor -= 1;
            let previous = lines[cursor].trim();
            if previous.starts_with("#[") {
                attrs.push(previous.to_string());
            } else if previous.starts_with("//") || previous.is_empty() {
                continue;
            } else {
                break;
            }
        }
        attrs.reverse();
        out.push(Function {
            name: name.to_string(),
            body: lines[index + 1..end].join("\n"),
            attrs,
        });
        index = end + 1;
    }
    out
}

/// Bodies by name. A name defined more than once in one file keeps every body,
/// so one live definition cannot hide behind another.
fn bodies(functions: &[Function]) -> BTreeMap<String, Vec<String>> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for function in functions {
        map.entry(function.name.clone())
            .or_default()
            .push(function.body.clone());
    }
    map
}

fn identifiers_called(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut names = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            let mut next = index;
            while next < bytes.len() && bytes[next].is_ascii_whitespace() {
                next += 1;
            }
            if next < bytes.len() && bytes[next] == b'(' {
                names.push(text[start..index].to_string());
            }
        } else {
            index += 1;
        }
    }
    names
}

fn triggers(text: &str) -> bool {
    ENV_TRIGGERS.iter().any(|needle| text.contains(needle))
        || CUDA_TRIGGERS.iter().any(|needle| text.contains(needle))
}

/// A test is live when its own body, or a local function it reaches, reads a
/// live environment variable or constructs the CUDA backend.
fn is_live(bodies: &BTreeMap<String, Vec<String>>, test: &Function) -> bool {
    let mut queue = vec![test.body.clone()];
    let mut seen = BTreeSet::new();
    while let Some(body) = queue.pop() {
        if triggers(&body) {
            return true;
        }
        for callee in identifiers_called(&body) {
            if seen.insert(callee.clone())
                && let Some(reached) = bodies.get(&callee)
            {
                queue.extend(reached.iter().cloned());
            }
        }
    }
    false
}

fn live_tests(text: &str) -> Vec<Function> {
    let parsed = functions(text);
    let bodies = bodies(&parsed);
    parsed
        .into_iter()
        .filter(|function| function.is_test() && is_live(&bodies, function))
        .collect()
}

/// Every live test under `tests/` (including `#[path]` modules and support
/// modules, which can carry `#[test]`) and the library's test modules.
fn discovered_live_tests() -> Vec<(String, Function)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    collect(&root.join("tests"), &mut files);
    collect(&root.join("src"), &mut files);
    files.sort();

    let mut live = Vec::new();
    for path in files {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        for function in live_tests(&text) {
            live.push((relative.clone(), function));
        }
    }
    live
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
}

/// Every file under `dir`, whatever its extension: a workflow or gate is not a
/// Rust source, and the gate scan must read it.
fn collect_every_file(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_every_file(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn every_live_test_is_marked_and_has_exactly_one_row() {
    let manifest = live_lane::manifest().expect("tests/live-lane.json parses");
    let mut rows: BTreeMap<String, &Row> = BTreeMap::new();
    for row in &manifest.rows {
        let duplicate = rows.insert(key(&row.file, &row.test), row);
        assert!(
            duplicate.is_none(),
            "two rows name {}",
            key(&row.file, &row.test)
        );
    }

    let live = discovered_live_tests();
    assert!(
        live.len() >= 8,
        "the detector found only {} live test(s); it is not scanning the tree",
        live.len()
    );
    for (file, function) in &live {
        let id = key(file, &function.name);
        let reason = function.ignore_reason().unwrap_or_else(|| {
            panic!("{id} reads a live input or opens CUDA but carries no #[ignore]")
        });
        let rest = reason
            .strip_prefix(live_lane::MARKER)
            .and_then(|rest| rest.strip_prefix(' '))
            .unwrap_or_else(|| {
                panic!("{id} ignore reason does not start with `live-lane <row>`: {reason:?}")
            });
        let row_id = rest
            .split(|c: char| c == ':' || c.is_whitespace())
            .next()
            .unwrap_or_default();
        let row = rows
            .get(&id)
            .unwrap_or_else(|| panic!("{id} has no row in tests/live-lane.json"));
        assert_eq!(
            row_id, row.id,
            "{id}: the marker names {row_id:?}, the manifest names {:?}",
            row.id
        );
        assert!(row.opt_in, "{id}: row {} must be opt-in", row.id);
        assert!(
            !row.blocker.trim().is_empty(),
            "{id}: row {} must name its blocker",
            row.id
        );
    }

    for (id, row) in &rows {
        assert!(
            live.iter()
                .any(|(file, function)| &key(file, &function.name) == id),
            "manifest row {} names {id}, which is not a live test",
            row.id
        );
    }
}

#[test]
fn the_manifest_declares_pins_cells_and_opt_in_rows() {
    let manifest = live_lane::manifest().expect("tests/live-lane.json parses");
    assert_eq!(live_lane::SCHEMA, "rustilio-live-lane/v1");
    assert!(!manifest.pins.is_empty(), "no pinned artifact is declared");
    assert!(!manifest.cells.is_empty(), "no cell is declared");
    assert!(!manifest.rows.is_empty(), "no row is declared");

    for pin in &manifest.pins {
        assert!(pin.bytes > 0, "pin {} has no byte count", pin.id);
        assert_eq!(pin.sha256.len(), 64, "pin {} is not a SHA-256", pin.id);
        assert!(
            pin.sha256.chars().all(|c| c.is_ascii_hexdigit()),
            "pin {} holds a non-hex SHA-256",
            pin.id
        );
        assert!(
            pin.env.starts_with("RUSTILIO_"),
            "pin {} names {} instead of a RUSTILIO_ variable",
            pin.id,
            pin.env
        );
    }

    for cell in &manifest.cells {
        assert!(
            matches!(cell.status.as_str(), "HOLD" | "NOT_RUN"),
            "cell {} has status {:?}",
            cell.id,
            cell.status
        );
        assert!(
            !cell.blocker.trim().is_empty(),
            "cell {} must name its blocker",
            cell.id
        );
        if cell.backend == "cuda" {
            assert_eq!(
                cell.feature.as_deref(),
                Some("cuda"),
                "cuda cell {} must declare the cuda feature",
                cell.id
            );
        }
    }

    let device_only = manifest
        .rows
        .iter()
        .find(|row| row.cell == "cuda-device-q35")
        .expect("the device cell has a row");
    assert!(
        device_only.pin.is_none(),
        "a device-only row must not require a model pin"
    );

    let mut ids = BTreeSet::new();
    for row in &manifest.rows {
        assert!(ids.insert(row.id.clone()), "duplicate row id {}", row.id);
        assert!(row.opt_in, "row {} must be opt-in", row.id);
        assert!(
            !row.blocker.trim().is_empty(),
            "row {} must name its blocker",
            row.id
        );
        if let Some(pin) = &row.pin {
            assert!(
                manifest.pin(pin).is_some(),
                "row {} names undeclared pin {pin}",
                row.id
            );
        }
        assert!(
            manifest.cell(&row.cell).is_some(),
            "row {} names undeclared cell {}",
            row.id,
            row.cell
        );
        assert!(
            row.budget.max_tokens() > 0 && row.budget.max_seconds() > 0,
            "row {} has a non-positive budget",
            row.id
        );
    }
}

/// The synthetic source the detector is proven against. It lives under
/// `tests/fixtures/` because the detector scans `tests/*.rs` and `src/**`: a
/// fixture that sat in either would be scanned as if it were real code.
const SYNTHETIC_FIXTURE: &str = include_str!("fixtures/live-lane-trigger-fixture.rs.txt");

#[test]
fn the_detector_separates_live_tests_from_fixture_work() {
    let live = |text: &str| {
        live_tests(text)
            .into_iter()
            .map(|function| function.name)
            .collect::<BTreeSet<_>>()
    };

    let found = live(SYNTHETIC_FIXTURE);
    assert!(found.contains("unmarked_reads_the_model_env"), "{found:?}");
    assert!(found.contains("marked_reads_the_backend_env"), "{found:?}");
    assert!(found.contains("unmarked_opens_cuda"), "{found:?}");
    assert!(
        !found.contains("preflight_seam_is_not_a_live_open"),
        "{found:?}"
    );
    assert!(!found.contains("plain_fixture_work"), "{found:?}");

    let marked = live_tests(SYNTHETIC_FIXTURE)
        .into_iter()
        .find(|function| function.name == "marked_reads_the_backend_env")
        .expect("the marked test is found");
    assert_eq!(
        marked.ignore_reason().as_deref(),
        Some("live-lane LQ-900: synthetic")
    );
}

/// A stand-in host: no model, no device, no environment unless the test sets
/// one. Every refusal path below is proven offline.
struct FakeHost {
    env: BTreeMap<String, String>,
    files: BTreeMap<PathBuf, (u64, String)>,
    features: BTreeSet<String>,
}

impl FakeHost {
    fn new() -> Self {
        Self {
            env: BTreeMap::new(),
            files: BTreeMap::new(),
            features: BTreeSet::new(),
        }
    }
}

impl Sources for FakeHost {
    fn env(&self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }

    fn digest(&self, path: &Path) -> Result<(u64, String), String> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| "not in the fake filesystem".to_string())
    }

    fn feature_enabled(&self, feature: &str) -> bool {
        self.features.contains(feature)
    }
}

fn pinned(manifest: &Manifest, fake: &mut FakeHost) {
    let pin = manifest
        .pin("qwen35-q6k")
        .expect("the manifest declares the pinned artifact");
    let path = PathBuf::from("/fake/qwen3.8-q6_k.gguf");
    fake.env.insert(pin.env.clone(), path.display().to_string());
    fake.files.insert(path, (pin.bytes, pin.sha256.clone()));
}

fn row_with(manifest: &Manifest, mutate: impl FnOnce(&mut Row)) -> Manifest {
    let mut copy = manifest.clone();
    mutate(&mut copy.rows[0]);
    copy
}

#[test]
fn a_missing_environment_is_refused() {
    let manifest = live_lane::manifest().unwrap();
    let refusal = live_lane::plan(&manifest, "LQ-001", &FakeHost::new()).unwrap_err();
    assert_eq!(
        refusal,
        Refusal::MissingEnv {
            env: manifest.pin("qwen35-q6k").unwrap().env.clone()
        }
    );
}

#[test]
fn a_mismatched_artifact_identity_is_refused() {
    let manifest = live_lane::manifest().unwrap();
    let pin = manifest.pin("qwen35-q6k").unwrap();

    let mut wrong_sha = FakeHost::new();
    pinned(&manifest, &mut wrong_sha);
    let path = PathBuf::from("/fake/qwen3.8-q6_k.gguf");
    wrong_sha
        .files
        .insert(path.clone(), (pin.bytes, "00".repeat(32)));
    let refusal = live_lane::plan(&manifest, "LQ-001", &wrong_sha).unwrap_err();
    assert_eq!(refusal.code(), "artifact-mismatch");

    let mut wrong_size = FakeHost::new();
    pinned(&manifest, &mut wrong_size);
    wrong_size
        .files
        .insert(path, (pin.bytes - 1, pin.sha256.clone()));
    let refusal = live_lane::plan(&manifest, "LQ-001", &wrong_size).unwrap_err();
    assert!(matches!(
        refusal,
        Refusal::ArtifactMismatch {
            actual_bytes,
            ref expected_sha256,
            ..
        } if actual_bytes == pin.bytes - 1 && *expected_sha256 == pin.sha256
    ));
}

#[test]
fn an_unknown_row_pin_or_cell_is_refused() {
    let manifest = live_lane::manifest().unwrap();
    let mut fake = FakeHost::new();
    pinned(&manifest, &mut fake);

    assert_eq!(
        live_lane::plan(&manifest, "LQ-404", &fake).unwrap_err(),
        Refusal::UnknownRow {
            row: "LQ-404".to_string()
        }
    );

    let unknown_pin = row_with(&manifest, |row| row.pin = Some("not-a-pin".to_string()));
    assert_eq!(
        live_lane::plan(&unknown_pin, "LQ-001", &fake).unwrap_err(),
        Refusal::UnknownPin {
            pin: "not-a-pin".to_string()
        }
    );

    let unknown_cell = row_with(&manifest, |row| row.cell = "not-a-cell".to_string());
    assert_eq!(
        live_lane::plan(&unknown_cell, "LQ-001", &fake).unwrap_err(),
        Refusal::UnknownCell {
            cell: "not-a-cell".to_string()
        }
    );
}

#[test]
fn a_row_that_is_not_opt_in_is_refused() {
    let manifest = live_lane::manifest().unwrap();
    let mut fake = FakeHost::new();
    pinned(&manifest, &mut fake);
    let not_opt_in = row_with(&manifest, |row| row.opt_in = false);
    assert_eq!(
        live_lane::plan(&not_opt_in, "LQ-001", &fake).unwrap_err(),
        Refusal::NotOptIn {
            row: "LQ-001".to_string()
        }
    );
}

#[test]
fn a_backend_without_its_feature_is_refused_before_the_artifact() {
    let manifest = live_lane::manifest().unwrap();
    // No cuda feature and no artifact: the feature refusal comes first.
    let refusal = live_lane::plan(&manifest, "LQ-009", &FakeHost::new()).unwrap_err();
    assert_eq!(
        refusal,
        Refusal::BackendWithoutFeature {
            backend: "cuda".to_string(),
            feature: "cuda".to_string()
        }
    );
    assert_eq!(refusal.code(), "backend-without-feature");

    // A device-only row carries no artifact pin, so with the feature compiled
    // in the same empty host grants: this row needs a device, not a model.
    let mut with_feature = FakeHost::new();
    with_feature.features.insert("cuda".to_string());
    let grant = live_lane::plan(&manifest, "LQ-009", &with_feature)
        .expect("a device-only row needs no artifact");
    assert!(grant.pin.is_none());
    assert!(grant.artifact.is_none());
    assert!(grant.live_line().contains("artifact_bytes=none"));
}

#[test]
fn an_invalid_budget_or_manifest_is_refused() {
    assert_eq!(Budget::new(0, 10).unwrap_err().code(), "manifest-invalid");
    assert_eq!(Budget::new(10, 0).unwrap_err().code(), "manifest-invalid");
    assert_eq!(
        Manifest::parse("{}").unwrap_err().code(),
        "manifest-invalid"
    );
    // A dangling cell reference is a manifest defect, not a surprise at run
    // time: parse rejects it and no plan can reach it.
    let text =
        live_lane::MANIFEST.replacen("\"cell\": \"cpu-reference-q35\"", "\"cell\": \"gone\"", 1);
    assert_eq!(
        Manifest::parse(&text).unwrap_err().code(),
        "manifest-invalid"
    );
}

#[test]
fn a_grant_renders_one_machine_readable_row() {
    let manifest = live_lane::manifest().unwrap();
    let mut fake = FakeHost::new();
    pinned(&manifest, &mut fake);
    let grant = live_lane::plan(&manifest, "LQ-001", &fake).expect("the pinned fake grants");

    let line = grant.live_line();
    assert_eq!(
        line.lines().count(),
        1,
        "the LIVE row is not one line: {line}"
    );
    assert!(line.starts_with("LIVE row=LQ-001 status=GRANTED"), "{line}");
    for field in [
        "pin=qwen35-q6k",
        "cell=cpu-reference-q35",
        "backend=cpu",
        "budget_tokens=1024",
    ] {
        assert!(line.contains(field), "the LIVE row omits {field}: {line}");
    }
    assert_eq!(grant.budget().max_seconds(), 1800);
    assert_eq!(
        grant.observed_sha256.as_deref(),
        Some(manifest.pin("qwen35-q6k").unwrap().sha256.as_str())
    );

    let refused = Refusal::MissingEnv {
        env: manifest.pin("qwen35-q6k").unwrap().env.clone(),
    };
    let line = refused.live_line("LQ-001");
    assert_eq!(line, "LIVE row=LQ-001 status=REFUSED reason=missing-env");
    assert_eq!(line.lines().count(), 1);
    assert!(format!("{refused}").contains(&manifest.pin("qwen35-q6k").unwrap().env));

    // The public entry point refuses an unknown row without reading the host.
    assert_eq!(
        live_lane::acquire("LQ-404").unwrap_err(),
        Refusal::UnknownRow {
            row: "LQ-404".to_string()
        }
    );
}

#[test]
fn default_gates_never_select_an_ignored_test_or_name_a_model() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for rel in DEFAULT_GATES {
        let path = root.join(rel);
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("the default gate {rel} is missing"));
        for needle in GATE_TOKENS {
            assert!(
                !text.contains(needle),
                "{rel} contains {needle:?}: a default gate never runs a live lane"
            );
        }
    }

    // The same rule for every workflow, including one added later.
    let mut workflows = Vec::new();
    collect_every_file(&root.join(".github/workflows"), &mut workflows);
    assert!(
        workflows.len() >= 2,
        "found only {} workflow file(s)",
        workflows.len()
    );
    for path in &workflows {
        let text = fs::read_to_string(path).unwrap_or_default();
        for needle in GATE_TOKENS {
            assert!(
                !text.contains(needle),
                "{} contains {needle:?}: a default workflow never runs a live lane",
                path.display()
            );
        }
    }
}

#[test]
fn the_pinned_identities_match_the_staged_artifact_contract() {
    // The identities the install contract states, so a pin edit that does not
    // match the documented artifact cannot land silently.
    let manifest = live_lane::manifest().unwrap();
    let pin: &Pin = manifest.pin("qwen35-q6k").expect("the pinned artifact");
    assert_eq!(pin.env, ENV_TRIGGERS[0]);
    assert_eq!(pin.bytes, 1_606_323_584);
    assert_eq!(
        pin.sha256,
        "0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df"
    );

    let cells: BTreeSet<&str> = manifest
        .cells
        .iter()
        .map(|cell: &Cell| cell.backend.as_str())
        .collect();
    assert!(cells.contains("cpu"));
    assert!(cells.contains("cuda"));
}
