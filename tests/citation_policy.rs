// completion audit wiring (2027-01-01): requirements this file proves.
// spec: ops-sha-02
//   ops-sha-02 - provenance pins are full SHAs and an abbreviated pin is rejected

// spec: ops-sha-02
//! Policy test for full-SHA evidence citations (`ops-sha-02`).
//!
//! The requirement: a citation of committed work names a full 40-hex commit
//! SHA; an abbreviated SHA offered as a pin is rejected. This test enforces the
//! rule on the surfaces the requirement names — the tracked provenance record
//! `openspec/SHA-PROVENANCE.md` and the QA device records under `docs/qa/`
//! (every backticked commit-shaped token must be a full 40-hex SHA), plus an
//! explicit pin predicate in any scanned package or QA markdown (`pins`,
//! `pinned at`, `pinned to`, `authored at`, `authored-at`, `landed at`,
//! `last-commit`, `last commit`).
//!
//! What it does NOT cover: free-form historical references in package prose
//! outside the two named surfaces (for example "measured at `d751ba8`" in a
//! design note); a relative link that resolves to HEAD, which a tree scan
//! cannot see; and resolution of a cited SHA against the commit graph. Those
//! clauses stay review-enforced. `openspec/SHA-PROVENANCE.md` says the same
//! thing about itself: its column is a grep, not a resolution.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn collect_md(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if matches!(
                name.as_ref(),
                "target" | ".git" | ".devgate" | "node_modules"
            ) {
                continue;
            }
            collect_md(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
}

fn rel(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// Exactly 40 lowercase hex characters — a full commit SHA.
fn is_full_sha(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The manifest table rows of `openspec/SHA-PROVENANCE.md`, as trimmed cells.
fn manifest_rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut in_manifest = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("## Manifest") {
            in_manifest = true;
            continue;
        }
        if in_manifest && trimmed.starts_with("## ") {
            break;
        }
        if !in_manifest || !trimmed.starts_with('|') {
            continue;
        }
        let cells: Vec<String> = trimmed
            .trim_matches('|')
            .split('|')
            .map(|cell| cell.trim().to_string())
            .collect();
        if cells.len() < 5 {
            continue;
        }
        if cells[0] == "Package" || cells.iter().all(|cell| cell.chars().all(|c| c == '-')) {
            continue;
        }
        rows.push(cells);
    }
    rows
}

const PIN_PHRASES: &[&str] = &[
    "pins",
    "pinned at",
    "pinned to",
    "authored at",
    "authored-at",
    "landed at",
    "last-commit",
    "last commit",
];

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// An explicit pin predicate immediately followed by a backticked or bare hex
/// run of 7..39 characters — an abbreviated SHA offered as a pin.
fn abbreviated_pin(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    let bytes = line.as_bytes();
    for phrase in PIN_PHRASES {
        let mut from = 0;
        while let Some(found) = lower[from..].find(phrase) {
            let start = from + found;
            from = start + 1;
            let before_ok = match lower[..start].chars().next_back() {
                Some(c) => !word_char(c),
                None => true,
            };
            let end = start + phrase.len();
            let after_ok = match lower[end..].chars().next() {
                Some(c) => !word_char(c),
                None => true,
            };
            if !(before_ok && after_ok) {
                continue;
            }
            // Only whitespace, then an optional backtick, then the run: a
            // predicate like "pins the manifest as of commit `...`" does not
            // name its SHA directly and is not treated as a pin here.
            let mut cursor = end;
            while cursor < bytes.len() && (bytes[cursor] == b' ' || bytes[cursor] == b'\t') {
                cursor += 1;
            }
            if cursor < bytes.len() && bytes[cursor] == b'`' {
                cursor += 1;
            }
            let run_start = cursor;
            while cursor < bytes.len() && bytes[cursor].is_ascii_hexdigit() {
                cursor += 1;
            }
            let run = &line[run_start..cursor];
            if (7..40).contains(&run.len()) && run.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Some(run.to_string());
            }
        }
    }
    None
}

/// A pin predicate immediately followed by a full 40-hex SHA.
fn full_pin(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    let bytes = line.as_bytes();
    for phrase in PIN_PHRASES {
        let mut from = 0;
        while let Some(found) = lower[from..].find(phrase) {
            let start = from + found;
            from = start + 1;
            let end = start + phrase.len();
            let before_ok = match lower[..start].chars().next_back() {
                Some(c) => !word_char(c),
                None => true,
            };
            let after_ok = match lower[end..].chars().next() {
                Some(c) => !word_char(c),
                None => true,
            };
            if !(before_ok && after_ok) {
                continue;
            }
            let mut cursor = end;
            while cursor < bytes.len() && (bytes[cursor] == b' ' || bytes[cursor] == b'\t') {
                cursor += 1;
            }
            if cursor < bytes.len() && bytes[cursor] == b'`' {
                cursor += 1;
            }
            let run_start = cursor;
            while cursor < bytes.len() && bytes[cursor].is_ascii_hexdigit() {
                cursor += 1;
            }
            if cursor - run_start == 40 {
                return true;
            }
        }
    }
    false
}

#[test]
fn detector_rejects_an_abbreviated_pin_and_accepts_a_full_one() {
    let full = "188dfdea0f5a984d3d601fccac968eb017c4ef3e";
    assert_eq!(
        abbreviated_pin(&format!(
            "- `baseline-ledger` pins `{}` as the tree",
            "188dfde"
        )),
        Some("188dfde".to_string())
    );
    assert_eq!(
        abbreviated_pin(&format!("The manifest is pinned at {full}")),
        None
    );
    // Not a pin predicate: a bare reference or a phrase whose SHA is not
    // adjacent is not asserted by this scan.
    assert_eq!(abbreviated_pin("measured at `d751ba8`"), None);
    assert_eq!(
        abbreviated_pin("the manifest is pinned as of the release commit `0feaba0`"),
        None
    );
    assert!(full_pin(&format!(
        "the release commit is pinned at `{full}`"
    )));
}

#[test]
fn provenance_manifest_pin_columns_are_full_sha() {
    let path = root().join("openspec/SHA-PROVENANCE.md");
    let text = fs::read_to_string(&path).expect("openspec/SHA-PROVENANCE.md is missing");
    let rows = manifest_rows(&text);
    assert!(
        rows.len() >= 60,
        "expected the package manifest, found {} row(s)",
        rows.len()
    );

    let mut pinned = 0;
    let mut recorded = 0;
    let mut new_this_wave = 0;
    for cells in &rows {
        let package = &cells[0];
        let last = &cells[1];
        let cited = &cells[3];
        let state = &cells[4];
        assert!(
            is_full_sha(last),
            "{package}: Last-commit SHA is not a full 40-hex SHA: {last:?}"
        );
        assert!(
            matches!(
                state.as_str(),
                "pinned" | "recorded-no-citations" | "new-this-wave"
            ),
            "{package}: unknown provenance state {state:?}"
        );
        if cited != "none" {
            for sha in cited.split(',') {
                let sha = sha.trim();
                assert!(
                    is_full_sha(sha),
                    "{package}: cited evidence SHA is not full 40-hex: {sha:?}"
                );
            }
        }
        match state.as_str() {
            "pinned" => pinned += 1,
            "recorded-no-citations" => recorded += 1,
            _ => new_this_wave += 1,
        }
    }
    let summary = text
        .lines()
        .find(|line| line.contains("packages:"))
        .expect("the manifest summary line is missing");
    for (count, label) in [
        (pinned, "pinned"),
        (recorded, "recorded-no-citations"),
        (new_this_wave, "new-this-wave"),
    ] {
        assert!(
            summary.contains(&format!("{count} {label}")),
            "summary {summary:?} disagrees with the table count {count} {label}"
        );
    }
}

/// Backticked hex runs of 7..39 characters — abbreviated commit-shaped tokens.
/// A decimal value such as `0.00000000e0` is not a run from the opening
/// backtick (the dot ends it), so it is not flagged.
fn abbreviated_backticked_shas(text: &str) -> Vec<(usize, String)> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'`' {
            index += 1;
            continue;
        }
        let start = index + 1;
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
            end += 1;
        }
        if end < bytes.len() && bytes[end] == b'`' {
            let run = &text[start..end];
            if (7..40).contains(&run.len()) {
                found.push((start, run.to_string()));
            }
        }
        index = end.max(index + 1);
    }
    found
}

#[test]
fn provenance_and_device_records_cite_no_abbreviated_sha() {
    // The requirement names the provenance record and a device record as
    // citation surfaces. Every commit-shaped backticked token in them is a
    // full 40-hex SHA; an abbreviation cannot be resolved and is rejected.
    let mut files = vec![root().join("openspec/SHA-PROVENANCE.md")];
    collect_md(&root().join("docs/qa"), &mut files);

    let mut violations = Vec::new();
    let mut full = 0;
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        for (offset, run) in abbreviated_backticked_shas(&text) {
            let line = text[..offset].matches('\n').count() + 1;
            violations.push(format!(
                "{}:{line} cites the abbreviated SHA {run}",
                rel(file)
            ));
        }
        full += text
            .split('`')
            .filter(|token| token.len() == 40 && token.bytes().all(|b| b.is_ascii_hexdigit()))
            .count();
    }
    assert!(
        violations.is_empty(),
        "abbreviated commit citation(s) in a provenance or device record:\n{}",
        violations.join("\n")
    );
    assert!(
        files.len() >= 10,
        "expected the provenance record and the QA device records, found {} file(s)",
        files.len()
    );
    assert!(
        full >= 4,
        "the scan found {full} full-SHA citation(s); it would be vacuous"
    );
}

#[test]
fn no_abbreviated_sha_is_offered_as_a_pin() {
    let mut files = Vec::new();
    collect_md(&root().join("openspec/changes"), &mut files);
    collect_md(&root().join("docs/qa"), &mut files);
    files.push(root().join("openspec/SHA-PROVENANCE.md"));

    let mut violations = Vec::new();
    let mut full_pins = 0;
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        for (index, line) in text.lines().enumerate() {
            if let Some(short) = abbreviated_pin(line) {
                violations.push(format!("{}:{} names pin {short}", rel(file), index + 1));
            }
            if full_pin(line) {
                full_pins += 1;
            }
        }
    }
    assert!(
        violations.is_empty(),
        "abbreviated SHA(s) offered as a pin:\n{}",
        violations.join("\n")
    );
    assert!(
        files.len() >= 60,
        "expected to scan the package and QA citation tree, found {} file(s)",
        files.len()
    );
    assert!(
        full_pins >= 4,
        "the full-SHA pin scan found {full_pins} pin(s); it would be vacuous"
    );
}
