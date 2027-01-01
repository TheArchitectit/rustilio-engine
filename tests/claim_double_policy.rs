// completion audit wiring (2027-01-01): requirements this file proves.
// spec: td-04, product-evidence-14
//   td-04 - no closure or evidence row rests a claim on a double
//   product-evidence-14 - a success claim backed by a double is rejected

// spec: td-04
//! Policy test for `td-04`: no success, parity, throughput, quality or
//! acceptance claim may rest on a test double.
//!
//! The scan reads the closure and evidence TABLES — the rows where this repo
//! grades a requirement or a run — and fails when a row carries both a
//! success/acceptance word and a double word (`fake`, `stub`, `mock`,
//! `double`, `simulated`) without an explicit refusal/negative qualifier. That
//! is the requirement's scenario: an acceptance or parity claim that cites a
//! fake, stub or simulated component is rejected (the row returns to
//! `NOT_RUN`); a refusal claim may cite a double because it claims only the
//! refusal.
//!
//! What it does NOT cover: a claim written in prose rather than a table row; a
//! double named on a different row than the claim it backs; and the semantic
//! question of whether a cited data fixture is a double at all (a fixture used
//! as input to a REAL run on its cell is legitimate and is not flagged). Those
//! stay review-enforced.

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

fn collect(dir: &Path, suffix: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name == "target") {
                continue;
            }
            collect(&path, suffix, out);
        } else if path.extension().is_some_and(|ext| ext == suffix) {
            out.push(path);
        }
    }
}

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Does `text` contain `needle` as a whole word (case-insensitive)?
fn contains_word(text: &str, needle: &str) -> bool {
    let text = text.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = text[from..].find(&needle) {
        let start = from + found;
        from = start + 1;
        let before_ok = match text[..start].chars().next_back() {
            Some(c) => !word_char(c),
            None => true,
        };
        let end = start + needle.len();
        let after_ok = match text[end..].chars().next() {
            Some(c) => !word_char(c),
            None => true,
        };
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

fn cites_double(row: &str) -> bool {
    [
        "fake",
        "stub",
        "mock",
        "mocked",
        "double",
        "doubles",
        "simulated",
    ]
    .iter()
    .any(|needle| contains_word(row, needle))
}

fn claims_success(row: &str) -> bool {
    [
        "pass",
        "passed",
        "accepted",
        "acceptance",
        "parity",
        "throughput",
        "quality",
        "ok",
    ]
    .iter()
    .any(|needle| contains_word(row, needle))
}

fn carries_refusal_qualifier(row: &str) -> bool {
    let lower = row.to_ascii_lowercase();
    [
        "refus",
        "fail-closed",
        "fail closed",
        "negative",
        "not_run",
        "not run",
        "not covered",
        "cannot",
        "never",
        "no success",
        "permitted",
        "forbidden",
        "only",
        "error-boundary",
        "error boundary",
        "prove only",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn is_violation(row: &str) -> bool {
    cites_double(row) && claims_success(row) && !carries_refusal_qualifier(row)
}

fn table_rows(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .filter(|line| line.trim_start().starts_with('|'))
}

#[test]
fn detector_rejects_a_success_claim_backed_by_a_double() {
    assert!(is_violation(
        "| x | PASS | a fake driver produced the parity result | measured |"
    ));
    assert!(is_violation(
        "| x | accepted | a simulated server returned throughput | measured |"
    ));
    // A refusal claim may cite a double: it claims only the refusal.
    assert!(!is_violation(
        "| x | NOT_RUN | a double proves the fail-closed refusal only | measured |"
    ));
    assert!(!is_violation(
        "| x | PARTIAL | doubles are permitted only for negative proof | inspected |"
    ));
    // A real run that inputs a data fixture is not a double-backed claim.
    assert!(!is_violation(
        "| x | PASS | the check-cuda fixture loop passed on the real device | measured |"
    ));
}

#[test]
fn no_closure_or_evidence_row_rests_a_claim_on_a_double() {
    let mut files = Vec::new();
    let changes = root().join("openspec/changes");
    if let Ok(entries) = fs::read_dir(&changes) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            for name in ["traceability.md", "design.md"] {
                let candidate = path.join(name);
                if candidate.is_file() {
                    files.push(candidate);
                }
            }
            collect(&path.join("specs"), "md", &mut files);
        }
    }
    collect(&root().join("docs/qa"), "md", &mut files);
    files.push(root().join("docs/BENCH.md"));

    let mut violations = Vec::new();
    let mut inspected = 0;
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        for (index, row) in table_rows(&text).enumerate() {
            if cites_double(row) && claims_success(row) {
                inspected += 1;
            }
            if is_violation(row) {
                let line = index + 1;
                violations.push(format!("{}:{} grades a claim on a double", rel(file), line));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "a claim rests on a double:\n{}",
        violations.join("\n")
    );
    assert!(
        files.len() >= 40,
        "expected the closure and evidence tables, found {} file(s)",
        files.len()
    );
    assert!(
        inspected >= 1,
        "the scan found no row that mentions a double beside a claim; it would be vacuous"
    );
}
