// spec: ops-sha-02
//! Policy test for full-SHA evidence citations (`ops-sha-02`).
//!
//! The requirement: a citation of committed work names a full 40-hex commit
//! SHA; an abbreviated SHA offered as a pin is rejected. This test enforces the
//! rule on the surfaces the requirement names — the tracked provenance record
//! `openspec/SHA-PROVENANCE.md`, the QA device records under `docs/qa/` and the
//! independent review records under `openspec/changes/**/reviews/`. Every
//! backticked commit-shaped token is a full 40-hex SHA (no abbreviation), an
//! explicit pin predicate names a full SHA, and a full-SHA citation in a review
//! record RESOLVES: `git cat-file -t` finds it and the object type is the one
//! the citation claims (a commit citation is a commit, a tree citation is a
//! tree). A fabricated 40-hex expansion passes an abbreviation check and fails
//! resolution; that is the defect class this clause exists for.
//!
//! Abbreviation on the review surface is a shrink-only ratchet: the thirteen
//! records that predate this clause still carry 79 abbreviated references
//! (measured at this tree), and rewriting what an independent reviewer wrote is
//! an errata, not a gate edit. Each of them is named with its exact count, the
//! count may only fall, a repaired record drops its row, and a review record
//! that is not in the table must cite no abbreviation at all.
//!
//! The surface is the TRACKED set (`git ls-files`), not the working directory:
//! an unlanded draft is not a record and cannot be cited, so a draft cannot
//! fail the gate and cannot silently satisfy it either. When `git ls-files`
//! cannot run the scan is NOT_RUN and fails closed.
//!
//! Resolution is scanned on the review records only. The provenance record and
//! the QA device records cite historical trees that this checkout no longer
//! contains — a rewritten-history citation is not a fabricated one — so a
//! resolution clause there would reject true history. Measured at this tree,
//! tracked: 82 full-SHA tokens in those two records and 51 of them absent
//! objects; 66 in the review records and none absent. Review records start
//! from the tracked tip's own history, so resolution applies exactly there.
//!
//! Foreign objects are labelled, never swept in silently: a 40-hex token that
//! does not resolve is accepted only on a line that names its external source
//! (`nvdriver`, `rustc`/`toolchain`, `upstream`, `huggingface`, `hf.co`,
//! `llama.cpp`, `ggml`, `revision`) and the accepted count is bounded, so a new
//! foreign pin has to be looked at once. A foreign pin cited as a repository
//! object is not exempt.
//!
//! What it does NOT cover: free-form historical references in package prose
//! outside the three named surfaces; a relative link that resolves to HEAD,
//! which a tree scan cannot see; and resolution of the provenance record's and
//! the QA records' historical SHAs, as above. Those clauses stay review-enforced.
//! `openspec/SHA-PROVENANCE.md` says the same thing about itself: its column is
//! a grep, not a resolution.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn rel(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// The tracked markdown under each citation surface. The scan reads the tracked
/// set: an unlanded draft is not a record, and a checkout without git cannot
/// prove the surface, so a failed `git ls-files` panics instead of passing.
fn tracked_md(surface: &[&str]) -> Vec<PathBuf> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(root())
        .args(["ls-files", "-z", "--"])
        .args(surface);
    let output = command.output().unwrap_or_else(|error| {
        panic!(
            "git ls-files failed ({error}); the citation surface cannot be \
             enumerated, so this check is NOT_RUN, never a pass"
        )
    });
    assert!(
        output.status.success(),
        "git ls-files exited {:?} for {surface:?}; NOT_RUN, never a pass",
        output.status.code()
    );
    let listing = String::from_utf8(output.stdout).expect("git ls-files emitted non-UTF-8 paths");
    let mut files: Vec<PathBuf> = listing
        .split('\0')
        .filter(|name| name.ends_with(".md"))
        .map(|name| root().join(name))
        .collect();
    files.sort();
    files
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

/// Backticked hex runs of 7..39 characters — abbreviated commit-shaped tokens.
/// A decimal value such as `0.00000000e0` is not a run from the opening
/// backtick (the dot ends it), so it is not flagged.
fn abbreviated_backticked_shas(text: &str) -> Vec<(usize, String)> {
    backticked_hex_runs(text, 7..40)
}

/// Backticked hex runs of exactly 40 characters — full-SHA citations.
fn full_backticked_shas(text: &str) -> Vec<(usize, String)> {
    backticked_hex_runs(text, 40..41)
}

fn backticked_hex_runs(text: &str, lengths: std::ops::Range<usize>) -> Vec<(usize, String)> {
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
            if lengths.contains(&run.len()) {
                found.push((start, run.to_string()));
            }
        }
        index = end.max(index + 1);
    }
    found
}

/// The object type `git cat-file -t` reports, or `None` when the object is not
/// in this repository. An abbreviation is `None` too: the token is a full SHA
/// by the time it gets here, so absence means fabricated or foreign.
fn git_object_type(sha: &str) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root())
        .args(["cat-file", "-t", sha])
        .output()
        .unwrap_or_else(|error| {
            panic!(
                "git cat-file failed ({error}); citation {sha} cannot be resolved, \
                 so this check is NOT_RUN, never a pass"
            )
        });
    if !output.status.success() {
        return None;
    }
    Some(
        String::from_utf8(output.stdout)
            .expect("git cat-file -t emitted non-UTF-8")
            .trim()
            .to_string(),
    )
}

/// The object type a citation claims, read from the word immediately before the
/// token (`with tree\n`\<token\>``, `blob`, `tag`); anything else is a commit,
/// because a SHA offered as evidence of work is a commit unless it says so.
fn claimed_object_kind(text: &str, offset: usize) -> &'static str {
    let window_start = offset.saturating_sub(64);
    let window: String = text[window_start..offset]
        .chars()
        .map(|c| {
            if word_char(c) {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect();
    match window.split_whitespace().next_back() {
        Some("tree") => "tree",
        Some("blob") => "blob",
        Some("tag") => "tag",
        _ => "commit",
    }
}

/// External sources whose object ids legitimately do not live in this
/// repository: a token that names one of these may be an absent object.
const FOREIGN_MARKERS: &[&str] = &[
    "nvdriver",
    "rustc",
    "toolchain",
    "upstream",
    "huggingface",
    "hf.co",
    "llama.cpp",
    "ggml",
    "revision",
];

/// Whether a resolved object satisfies the claim. A tag citation normally names
/// the commit the tag carries — a lightweight tag has no object of its own — so
/// a commit satisfies a `tag` claim; a `tree` cite is never satisfied by a
/// commit, because that is the claim being made about the bytes.
fn kind_matches(claimed: &str, actual: &str) -> bool {
    claimed == actual || (claimed == "tag" && actual == "commit")
}

fn physical_line(text: &str, offset: usize) -> &str {
    let start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |index| offset + index);
    &text[start..end]
}

fn declares_foreign_source(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    FOREIGN_MARKERS.iter().any(|marker| lower.contains(marker))
}

/// Resolve every full-SHA citation in one record: the violations, the number of
/// repository objects confirmed, and the labelled foreign pins accepted.
fn resolution_violations(record: &str, label: &str) -> (Vec<String>, usize, Vec<String>) {
    let mut violations = Vec::new();
    let mut resolved = 0;
    let mut foreign = Vec::new();
    let mut types: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (offset, sha) in full_backticked_shas(record) {
        let line_number = record[..offset].matches('\n').count() + 1;
        let kind = claimed_object_kind(record, offset);
        let found = types
            .entry(sha.clone())
            .or_insert_with(|| git_object_type(&sha))
            .clone();
        match found {
            Some(actual) if kind_matches(kind, &actual) => resolved += 1,
            Some(actual) => violations.push(format!(
                "{label}:{line_number} cites {sha} as a {kind} but it resolves to a {actual}"
            )),
            None => {
                let line = physical_line(record, offset);
                if declares_foreign_source(line) {
                    foreign.push(format!("{label}:{line_number} {sha}"));
                } else {
                    violations.push(format!(
                        "{label}:{line_number} cites {sha}, which does not resolve in this \
                         repository and is not labelled as an external source"
                    ));
                }
            }
        }
    }
    (violations, resolved, foreign)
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

#[test]
fn provenance_and_device_records_cite_no_abbreviated_sha() {
    // The requirement names the provenance record and a device record as
    // citation surfaces. Every commit-shaped backticked token in them is a
    // full 40-hex SHA; an abbreviation cannot be resolved and is rejected.
    let files = tracked_md(&["openspec/SHA-PROVENANCE.md", "docs/qa"]);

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
        full += full_backticked_shas(&text).len();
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
    let files = tracked_md(&["openspec/changes", "docs/qa", "openspec/SHA-PROVENANCE.md"]);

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

/// The review records that were written before the review surface existed and
/// still carry an abbreviated reference, with the exact number each carries at
/// the tree that introduced this clause. The table is shrink-only: a repaired
/// record loses its row, a record may never grow, and a count below the recorded
/// one fails until the row is lowered. Two of the twelve-character entries in
/// `p21a-text-contract.md` are tokenizer fragments, not SHAs — the gate cannot
/// tell, and the baseline is where that reading is recorded.
const REVIEW_ABBREVIATION_DEBT: &[(&str, usize)] = &[
    (
        "openspec/changes/minicpm5-packed-moe/reviews/pt0022-routed-experts.md",
        20,
    ),
    (
        "openspec/changes/product-core/reviews/p12a-graph-state.md",
        15,
    ),
    (
        "openspec/changes/product-efficiency/reviews/2026-12-29-pt0012-packed-kernel-window.md",
        7,
    ),
    (
        "openspec/changes/product-efficiency/reviews/p41a-packed-descriptors.md",
        1,
    ),
    (
        "openspec/changes/product-efficiency/reviews/p41b-packed-operators.md",
        8,
    ),
    (
        "openspec/changes/product-efficiency/reviews/pt0011-tier-plan.md",
        3,
    ),
    (
        "openspec/changes/product-efficiency/reviews/pt0012-audit-repairs.md",
        3,
    ),
    (
        "openspec/changes/product-efficiency/reviews/pt0012-gather-policy.md",
        3,
    ),
    (
        "openspec/changes/product-evidence/reviews/2026-12-27-p01a.md",
        2,
    ),
    (
        "openspec/changes/product-evidence/reviews/pt0007-run-methods.md",
        5,
    ),
    (
        "openspec/changes/product-loopback/reviews/p21a-text-contract.md",
        4,
    ),
    (
        "openspec/changes/product-loopback/reviews/p21b-limits.md",
        6,
    ),
    (
        "openspec/changes/qwen36-local-chat-api/reviews/pt0023-scope-and-closure.md",
        2,
    ),
];

/// The tracked independent review records.
fn review_files() -> Vec<PathBuf> {
    tracked_md(&["openspec/changes"])
        .into_iter()
        .filter(|path| {
            path.components()
                .any(|component| component.as_os_str() == "reviews")
        })
        .collect()
}

/// Judge one review record's abbreviation count against the shrink-only table.
fn debt_violation(name: &str, found: usize, sample: &str) -> Option<String> {
    let allowed = REVIEW_ABBREVIATION_DEBT
        .iter()
        .find(|(path, _)| *path == name)
        .map(|(_, count)| *count);
    match allowed {
        None if found == 0 => None,
        None => Some(format!(
            "{name} cites {found} abbreviated SHA(s) ({sample}) and is not in the debt table; \
             cite the full 40-hex SHA"
        )),
        Some(count) if found > count => Some(format!(
            "{name} carries {found} abbreviated SHA(s) against a recorded {count}; the table is \
             shrink-only"
        )),
        Some(count) if found < count => Some(format!(
            "{name} carries {found} abbreviated SHA(s) against a recorded {count}; lower the debt \
             row to {found} so the table stays exact"
        )),
        Some(_) => None,
    }
}

/// Review records cite no new abbreviated SHA: a record outside the debt table
/// cites none at all, and a record inside it may only stand still or shrink.
#[test]
fn review_records_carry_no_new_abbreviated_sha() {
    let files = review_files();
    assert!(
        files.len() >= 5,
        "expected the independent review records, found {} file(s)",
        files.len()
    );

    let mut violations = Vec::new();
    let mut total = 0;
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        let found = abbreviated_backticked_shas(&text);
        total += found.len();
        let sample = found.first().map_or("", |(_, run)| run.as_str());
        violations.extend(debt_violation(&rel(file), found.len(), sample));
    }
    assert!(
        violations.is_empty(),
        "abbreviated commit citation(s) in a review record:\n{}",
        violations.join("\n")
    );
    assert!(
        total <= 79,
        "the review surface now carries {total} abbreviated SHA(s), above the 79 it recorded"
    );
}

/// Every full-SHA citation in an independent review record resolves to the
/// object type it claims. An abbreviation fails the scans above; a fabricated
/// 40-hex expansion fails here, which is the clause the citation gate lacked.
#[test]
fn every_full_sha_citation_in_a_review_record_resolves() {
    let reviews = review_files();
    assert!(
        reviews.len() >= 5,
        "expected the independent review records, found {} file(s)",
        reviews.len()
    );

    let mut violations = Vec::new();
    let mut resolved = 0;
    let mut foreign = Vec::new();
    for file in &reviews {
        let text = fs::read_to_string(file).unwrap_or_default();
        let (found, confirmed, labelled) = resolution_violations(&text, &rel(file));
        violations.extend(found);
        resolved += confirmed;
        foreign.extend(labelled);
    }
    assert!(
        violations.is_empty(),
        "unresolved or mislabelled commit citation(s) in a review record:\n{}",
        violations.join("\n")
    );
    assert!(
        resolved >= 4,
        "the review-record scan resolved {resolved} repository citation(s); it would be vacuous"
    );
    // A labelled external pin is accepted, not swept in. The bound keeps the
    // exemption reviewable: a new foreign source arrives as a visible count.
    assert!(
        foreign.len() <= 8,
        "the review records now cite {} external object(s); review each before \
         raising the bound:\n{}",
        foreign.len(),
        foreign.join("\n")
    );
}

/// The negative control for the clause above, and for the abbreviation scans, in
/// one place: a fabricated full-SHA citation and an abbreviated citation in a
/// scanned record are both refused, while the real commit, the real tree and a
/// labelled external pin are accepted.
#[test]
fn the_record_scans_refuse_a_fabricated_and_an_abbreviated_citation() {
    // The 2026-12-30 errata: a fabricated 40-hex expansion of the real commit.
    const FABRICATED: &str = "b1dd4fd1c754f598fa1cf23ec4c9c4bd2c1a3182";
    const REAL: &str = "b1dd4fd9b2588414f21cc95d929aefe3ac51b52b";
    const TREE: &str = "fadc8872b0e10858efb96555345068954fee97d8";
    const NOT_IN_TABLE: &str = "is not in the debt table";
    const SHRINK_ONLY: &str = "shrink-only";
    const LOWER_ROW: &str = "lower the debt row";
    assert_eq!(
        None,
        git_object_type(FABRICATED),
        "the control must not exist"
    );
    assert_eq!(Some("commit".to_string()), git_object_type(REAL));
    assert_eq!(Some("tree".to_string()), git_object_type(TREE));

    let accepted = format!("the attribution fix landed at `{REAL}`.\n");
    let (violations, resolved, foreign) = resolution_violations(&accepted, "accepted.md");
    assert!(violations.is_empty(), "{violations:?}");
    assert_eq!(1, resolved);
    assert!(foreign.is_empty());

    let fabricated = format!("the fix landed at `{FABRICATED}`.\n");
    let (violations, resolved, _) = resolution_violations(&fabricated, "fabricated.md");
    assert_eq!(1, violations.len(), "{violations:?}");
    assert!(violations[0].contains("does not resolve"), "{violations:?}");
    assert_eq!(0, resolved);

    // Abbreviation in a scanned record, both directions of the same defect.
    let abbreviated = abbreviated_backticked_shas("the fix landed at `b1dd4fd`.\n");
    assert_eq!(1, abbreviated.len());
    assert_eq!("b1dd4fd", abbreviated[0].1);

    // A tree citation is accepted as a tree and refused as a commit.
    let as_tree = format!("Reproduced the pin with tree\n`{TREE}` and its date.\n");
    let (violations, resolved, _) = resolution_violations(&as_tree, "tree.md");
    assert!(violations.is_empty(), "{violations:?}");
    assert_eq!(1, resolved);
    let as_commit = format!("the commit `{TREE}` carries the text.\n");
    let (violations, _, _) = resolution_violations(&as_commit, "commit.md");
    assert_eq!(1, violations.len(), "{violations:?}");
    assert!(
        violations[0].contains("resolves to a tree"),
        "{violations:?}"
    );

    // A tag citation names the commit the tag carries, never a tree.
    let as_tag = format!("the release tag\n`{REAL}` names this commit.\n");
    let (violations, resolved, _) = resolution_violations(&as_tag, "tag.md");
    assert!(violations.is_empty(), "{violations:?}");
    assert_eq!(1, resolved);
    let tag_over_tree = format!("the release tag\n`{TREE}` names this commit.\n");
    let (violations, _, _) = resolution_violations(&tag_over_tree, "tag-tree.md");
    assert_eq!(1, violations.len(), "{violations:?}");
    assert!(
        violations[0].contains("resolves to a tree"),
        "{violations:?}"
    );

    // A foreign pin names its source and is recorded, not failed.
    let external = "PASS nvdriver master `ff2b46eae4896b12ad9db721faaf2c67589a02b4`\n";
    let (violations, resolved, foreign) = resolution_violations(external, "external.md");
    assert!(violations.is_empty(), "{violations:?}");
    assert_eq!(0, resolved);
    assert_eq!(1, foreign.len());
    // The same absent object without its label is a violation.
    let unlabelled = "master `ff2b46eae4896b12ad9db721faaf2c67589a02b4`\n";
    let (violations, _, _) = resolution_violations(unlabelled, "unlabelled.md");
    assert_eq!(1, violations.len(), "{violations:?}");

    // A review record written after this clause carries no abbreviation, and a
    // baseline row cannot grow.
    let fresh = "openspec/changes/new-package/reviews/new.md";
    let refused =
        debt_violation(fresh, 1, "b1dd4fd").expect("a new record's abbreviation is refused");
    assert!(refused.contains(NOT_IN_TABLE), "{refused}");
    let (known, recorded) = REVIEW_ABBREVIATION_DEBT[0];
    assert!(debt_violation(known, recorded, "188dfde").is_none());
    let grown = debt_violation(known, recorded + 1, "188dfde").expect("growth is refused");
    assert!(grown.contains(SHRINK_ONLY), "{grown}");
    let lowered = debt_violation(known, recorded - 1, "188dfde").expect("slack is refused");
    assert!(lowered.contains(LOWER_ROW), "{lowered}");
}
