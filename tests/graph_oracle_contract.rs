// spec: product-core-08
//! The P1.2b comparison contract: the pinned inputs and the logit comparison.
//!
//! No weight is read here. The pin file is compared with the files it was
//! built from, and the comparator is exercised on both sides of its bound.

use std::path::{Path, PathBuf};

use rustilio_engine::oracle::{
    EMPTY_DIGEST, LogitReport, LogitTolerance, Pins, WC03_TOLERANCE, compare_logits,
    corpus_freeze_hash,
};
use sha2::{Digest, Sha256};

const CASE_IDS: [&str; 8] = ["S-1", "S-2", "S-3", "S-4", "S-5", "S-6", "T-20", "LC-4096"];
const FREEZE: &str = "bd4ec17461917c8958271cbc90c82fbe8a6024626dc9a5f19efc7435755c09e4";
const ARTIFACT_LEN: u64 = 1_606_323_584;
const ARTIFACT_SHA256: &str = "0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df";
const EOS: u32 = 248_046;

fn repo_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn read(relative: &str) -> Vec<u8> {
    std::fs::read(repo_path(relative))
        .unwrap_or_else(|failure| panic!("read {relative}: {failure}"))
}

fn text(relative: &str) -> String {
    String::from_utf8(read(relative)).expect("a text file in the tree")
}

fn pins() -> Pins {
    Pins::load(&read("tests/fixtures/graph_oracle/q35_pins.bin")).expect("the pin file loads")
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(bytes);
    let mut out = [0_u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The SHA-256 lines of the corpus `SHA256SUMS`, checked against the files.
///
/// A corpus file that no longer matches its line is refused, so a change to
/// any frozen file fails here even though the freeze hash covers only
/// `SHA256SUMS` itself.
fn checked_corpus(sums: &str, corpus: &Path) -> Result<(), String> {
    let mut files = 0;
    for line in sums.lines().filter(|line| !line.is_empty()) {
        let (digest, name) = line.split_once("  ").ok_or("a malformed SHA256SUMS line")?;
        let bytes = std::fs::read(corpus.join(name)).map_err(|e| format!("{name}: {e}"))?;
        if hex(&sha256(&bytes)) != digest {
            return Err(format!("{name} does not match its recorded digest"));
        }
        files += 1;
    }
    if files != 7 {
        return Err(format!("SHA256SUMS lists {files} files, expected 7"));
    }
    Ok(())
}

/// The last array of integers that follows `"key":` in a JSON text.
///
/// A row of `t-20.jsonl` holds a `malformed` counterpart before its own
/// fields, and that counterpart has a `rendered_ids` of its own. The last
/// key of a line is the row's own; in a record that holds one array under
/// the key the last is the only one.
fn json_array(json: &str, key: &str) -> Vec<u32> {
    let marker = format!("\"{key}\":");
    let start = json
        .rfind(&marker)
        .unwrap_or_else(|| panic!("no key {key}"));
    let rest = json[start + marker.len()..].trim_start();
    let rest = rest.strip_prefix('[').expect("the value is an array");
    let end = rest.find(']').expect("the array closes");
    rest[..end]
        .split(',')
        .map(|value| value.trim().parse().expect("an integer token id"))
        .collect()
}

/// The number or quoted string that follows `"key":` in a JSON text.
fn json_scalar(json: &str, key: &str) -> String {
    let marker = format!("\"{key}\":");
    let start = json.find(&marker).unwrap_or_else(|| panic!("no key {key}"));
    let rest = json[start + marker.len()..].trim_start();
    if let Some(quoted) = rest.strip_prefix('"') {
        let end = quoted.find('"').expect("the string closes");
        return quoted[..end].to_string();
    }
    let end = rest.find([',', '}']).expect("the value ends");
    rest[..end].trim().to_string()
}

#[test]
fn pin_file_loads_with_the_declared_header() {
    let pins = pins();
    assert_eq!(pins.cases.len(), 8);
    for (case, id) in pins.cases.iter().zip(CASE_IDS) {
        assert_eq!(case.id, id);
    }
    assert_eq!(hex(&pins.corpus_freeze), FREEZE);
    assert_eq!(pins.artifact_len, ARTIFACT_LEN);
    assert_eq!(hex(&pins.artifact_sha256), ARTIFACT_SHA256);
    assert_eq!(pins.eos, EOS);
    assert_eq!(pins.tolerance, WC03_TOLERANCE);
}

#[test]
fn the_freeze_hash_is_the_digest_of_the_sums_file() {
    let sums = read("openspec/changes/product-evidence/corpora/c-cal-1/SHA256SUMS");
    assert_eq!(hex(&corpus_freeze_hash(&sums)), FREEZE);
    assert_eq!(corpus_freeze_hash(&sums), pins().corpus_freeze);

    let corpus = repo_path("openspec/changes/product-evidence/corpora/c-cal-1");
    let sums = String::from_utf8(sums).expect("SHA256SUMS is text");
    checked_corpus(&sums, &corpus).expect("every frozen file matches its digest");

    // The check reads a change: a file with another digest is refused.
    let altered = sums.replacen(&sums[..64], &"0".repeat(64), 1);
    assert!(checked_corpus(&altered, &corpus).is_err());
}

#[test]
fn every_corpus_file_still_matches_its_digest() {
    let sums = text("openspec/changes/product-evidence/corpora/c-cal-1/SHA256SUMS");
    let corpus = repo_path("openspec/changes/product-evidence/corpora/c-cal-1");
    if let Err(failure) = checked_corpus(&sums, &corpus) {
        panic!("the frozen corpus changed: {failure}");
    }
}

#[test]
fn cases_hold_the_recorded_streams() {
    let pins = pins();
    let evidence = "openspec/changes/product-evidence";
    let rows: Vec<String> = text(&format!("{evidence}/corpora/c-cal-1/s-6.jsonl"))
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();

    for case in &pins.cases[..6] {
        let row = rows
            .iter()
            .find(|row| json_scalar(row, "id") == case.id)
            .unwrap_or_else(|| panic!("no corpus row {}", case.id));
        let raw = text(&format!("{evidence}/evidence/wc03/raw/{}.json", case.id));
        assert_eq!(case.prompt, json_array(row, "rendered_ids"), "{}", case.id);
        assert_eq!(case.prompt, json_array(&raw, "prompt_ids"), "{}", case.id);
        assert_eq!(
            case.expected,
            json_array(&raw, "generated_ids"),
            "{}",
            case.id
        );
        assert_eq!(case.stop_token.to_string(), json_scalar(&raw, "stop_token"));
        assert_eq!(case.stop_reason, json_scalar(&raw, "stop_reason"));
    }

    let tools: Vec<String> = text(&format!("{evidence}/corpora/c-cal-1/t-20.jsonl"))
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    let tool = &pins.cases[6];
    let row = tools
        .iter()
        .find(|row| json_scalar(row, "id") == "T-20")
        .expect("a corpus row T-20");
    let raw = text(&format!("{evidence}/evidence/wc03/raw/T-20.json"));
    assert_eq!(tool.prompt, json_array(row, "rendered_ids"));
    assert_eq!(tool.prompt, json_array(&raw, "prompt_ids"));
    assert_eq!(tool.expected, json_array(&raw, "generated_ids"));
    assert_eq!(tool.stop_token.to_string(), json_scalar(&raw, "stop_token"));

    let long = &pins.cases[7];
    for run in ["LC-4096-r0", "LC-4096-r1", "LC-4096-r2"] {
        let raw = text(&format!("{evidence}/evidence/wc03/raw/{run}.json"));
        assert_eq!(long.prompt, json_array(&raw, "prompt_ids"), "{run}");
        assert_eq!(long.expected, json_array(&raw, "generated_ids"), "{run}");
        assert_eq!(long.stop_token.to_string(), json_scalar(&raw, "stop_token"));
        assert_eq!(long.stop_reason, json_scalar(&raw, "stop_reason"));
    }
    assert_eq!(long.prompt.len(), 4082);
}

#[test]
fn the_digest_slots_hold_six_cases_and_hold_two_empty() {
    // The oracle's stream equals the recorded reference on S-1 to S-6, so
    // their slots hold its logit digests. T-20, where the oracle's stream
    // differs from the pin, and LC-4096, which has not run, hold none. The
    // decision is recorded in the declarations of p12b.
    let mut filled = Vec::new();
    let mut empty = Vec::new();
    for case in pins().cases {
        assert_eq!(case.logit_digests.len(), case.compared_positions());
        assert_eq!(case.compared_positions(), 1 + case.expected.len());
        if case.id == "T-20" || case.id == "LC-4096" {
            for position in 0..case.compared_positions() {
                assert_eq!(case.logit_digests[position], EMPTY_DIGEST);
                assert_eq!(case.logit_digest(position), None);
            }
            empty.push(case.id);
            continue;
        }
        let mut seen = Vec::new();
        for position in 0..case.compared_positions() {
            let digest = case
                .logit_digest(position)
                .expect("a digest the oracle printed");
            assert_ne!(digest, EMPTY_DIGEST);
            // The logits of two positions are not the same vector.
            assert!(!seen.contains(&digest), "{}: position {position}", case.id);
            seen.push(digest);
        }
        filled.push(case.id);
    }
    assert_eq!(filled, CASE_IDS[..6]);
    assert_eq!(empty, CASE_IDS[6..]);
    // One past the last position of a filled case holds nothing.
    assert_eq!(
        pins().cases[0].logit_digest(pins().cases[0].compared_positions()),
        None
    );
}

#[test]
fn a_wrong_magic_a_truncation_and_a_wrong_count_are_refused() {
    let good = read("tests/fixtures/graph_oracle/q35_pins.bin");

    let mut wrong = good.clone();
    wrong[7] = b'2';
    assert!(Pins::load(&wrong).is_err());
    let mut other = good.clone();
    other[..8].copy_from_slice(b"Q35PIN3\0");
    assert!(Pins::load(&other).is_err());

    for cut in 0..good.len() {
        let failure = Pins::load(&good[..cut]).expect_err("a truncated file is refused");
        assert!(failure.contains("truncated"), "cut {cut}: {failure}");
    }

    // The case count sits after the anchor profile, whose text varies in
    // length: the toolchain length is the first field of the profile.
    let toolchain_len = u32::from_le_bytes(good[100..104].try_into().expect("a length")) as usize;
    let count_at = 104 + toolchain_len + 32;
    // One case fewer in the header: the last case is left over.
    let mut fewer = good.clone();
    fewer[count_at..count_at + 4].copy_from_slice(&7_u32.to_le_bytes());
    assert!(Pins::load(&fewer).unwrap_err().contains("trailing"));
    // One case more: the bytes run out inside it.
    let mut more = good.clone();
    more[count_at..count_at + 4].copy_from_slice(&9_u32.to_le_bytes());
    assert!(Pins::load(&more).unwrap_err().contains("truncated"));

    let mut longer = good.clone();
    longer.push(0);
    assert!(Pins::load(&longer).is_err());

    // A compared position count that is not one more than the expected ids.
    // The first case compares two positions; its count follows its stop reason.
    let first = &pins().cases[0];
    let mut at = count_at + 4;
    at += 4 + first.id.len();
    at += 4 + 4 * first.prompt.len();
    at += 4 + 4 * first.expected.len();
    at += 4;
    at += 4 + first.stop_reason.len();
    assert_eq!(first.compared_positions(), 2);
    let mut miscounted = good.clone();
    miscounted[at..at + 4].copy_from_slice(&3_u32.to_le_bytes());
    assert!(
        Pins::load(&miscounted)
            .unwrap_err()
            .contains("compares 3 positions")
    );
}

#[test]
fn the_tolerance_constant_is_the_declared_pair() {
    let declared = text("openspec/changes/product-core/evidence/p12b/00-declarations.md");
    for (term, value) in [
        ("absolute tolerance", WC03_TOLERANCE.atol),
        ("relative tolerance", WC03_TOLERANCE.rtol),
    ] {
        let line = declared
            .lines()
            .find(|line| line.starts_with(&format!("| {term} |")))
            .unwrap_or_else(|| panic!("no declared {term}"));
        let number = line
            .split('`')
            .nth(1)
            .unwrap_or_else(|| panic!("no value in the declared line: {line}"));
        assert_eq!(number.parse::<f64>().unwrap(), value, "{term}");
    }
    assert_eq!(WC03_TOLERANCE.atol, 1e-3);
    assert_eq!(WC03_TOLERANCE.rtol, 1e-3);
    assert_eq!(pins().tolerance, WC03_TOLERANCE);
}

fn passes(reference: &[f32], actual: &[f32]) -> bool {
    compare_logits(reference, actual, WC03_TOLERANCE)
        .expect("the vectors compare")
        .passes
}

#[test]
fn a_pair_exactly_at_the_bound_passes_and_one_step_past_it_fails() {
    // A tolerance and values whose bound is held exactly, so that the pair
    // is on the bound and not merely near it.
    let exact = LogitTolerance {
        atol: 0.25,
        rtol: 0.0,
    };
    let report = compare_logits(&[1.0], &[1.25], exact).expect("the vectors compare");
    assert!(report.passes);
    assert_eq!(report.max_abs_diff, 0.25);
    assert_eq!(report.max_abs_diff_at, 0);

    let next = f32::from_bits(1.25_f32.to_bits() + 1);
    assert!(next > 1.25);
    assert!(!compare_logits(&[1.0], &[next], exact).unwrap().passes);
    let below = f32::from_bits(0.75_f32.to_bits() - 1);
    assert!(compare_logits(&[1.0], &[0.75], exact).unwrap().passes);
    assert!(!compare_logits(&[1.0], &[below], exact).unwrap().passes);

    // The declared pair, at a reference of zero: the nearest value below the
    // absolute term passes and the nearest value at or above it fails.
    let nearest = 1e-3_f32.to_bits();
    assert!(passes(&[0.0], &[f32::from_bits(nearest - 1)]));
    assert!(!passes(&[0.0], &[f32::from_bits(nearest)]));
    // The relative term widens the bound with the reference: a difference of
    // about a tenth fails at a reference of zero and passes at one hundred.
    assert!(!passes(&[0.0], &[0.1]));
    assert!(passes(&[100.0], &[100.1]));
}

#[test]
fn the_report_names_the_position_and_the_largest_logits() {
    let reference = [1.0, 5.0, 3.0];
    let actual = [1.0, 5.0, 3.0];
    let report = compare_logits(&reference, &actual, WC03_TOLERANCE)
        .unwrap()
        .at_position(4);
    assert_eq!(
        report,
        LogitReport {
            position: 4,
            passes: true,
            max_abs_diff: 0.0,
            max_abs_diff_at: 0,
            reference_argmax: 1,
            actual_argmax: 1,
            not_finite: false,
            reference_peak: 5.0,
        }
    );
}

#[test]
fn a_value_that_is_not_finite_fails() {
    let reference = [1.0, 2.0];
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let actual = [1.0, value];
        let report = compare_logits(&reference, &actual, WC03_TOLERANCE).unwrap();
        assert!(report.not_finite);
        assert!(!report.passes);
        let actual = [value, 2.0];
        assert!(
            !compare_logits(&actual, &reference, WC03_TOLERANCE)
                .unwrap()
                .passes
        );
    }
    assert!(
        !compare_logits(&[f32::NAN], &[f32::NAN], WC03_TOLERANCE)
            .unwrap()
            .passes
    );
}

#[test]
fn the_largest_logit_must_be_at_the_same_token() {
    let reference = [1.0, 2.0, 1.999];
    let same = [1.0, 2.0, 1.999];
    assert!(passes(&reference, &same));
    let moved = [1.0, 2.0, 2.001];
    let report = compare_logits(&reference, &moved, WC03_TOLERANCE).unwrap();
    // Every value is inside the bound; only the largest logit moved.
    assert!(!report.not_finite);
    assert_eq!(report.max_abs_diff_at, 2);
    assert!(report.max_abs_diff <= 1e-3 + 1e-3 * 1.999);
    assert_eq!(report.reference_argmax, 1);
    assert_eq!(report.actual_argmax, 2);
    assert!(!report.passes);
    // A tie is the lowest id, in both vectors.
    assert!(passes(&[5.0, 5.0], &[5.0, 5.0]));
    assert!(!passes(&[5.0, 5.0], &[5.0, 5.000001]));
    assert!(!passes(&[5.0, 5.000001], &[5.0, 5.0]));
    let report = compare_logits(&[5.0, 5.0], &[5.0, 5.0], WC03_TOLERANCE).unwrap();
    assert_eq!(report.reference_argmax, 0);
    assert_eq!(report.actual_argmax, 0);
}

#[test]
fn the_report_locates_the_largest_difference() {
    // The largest logit is the same token in both vectors, so the only
    // reason to fail would be a difference outside the bound.
    // The difference is a power of two, so the value the report holds is the
    // value written here and not a rounding of it.
    let difference = 1.0 / 1024.0;
    let reference = [1.0, 0.0, 0.0, 0.0];
    let actual = [1.0, -difference, 0.0, difference];
    let report = compare_logits(&reference, &actual, WC03_TOLERANCE).unwrap();
    assert!(report.passes);
    assert_eq!(report.max_abs_diff, f64::from(difference));
    assert_eq!(report.max_abs_diff_at, 1);
}

#[test]
fn vectors_of_different_lengths_are_refused() {
    assert!(compare_logits(&[1.0], &[1.0, 2.0], WC03_TOLERANCE).is_err());
    assert!(compare_logits(&[1.0, 2.0], &[1.0], WC03_TOLERANCE).is_err());
    assert!(compare_logits(&[], &[], WC03_TOLERANCE).is_err());
    assert!(compare_logits(&[], &[1.0], WC03_TOLERANCE).is_err());
}

#[test]
fn the_report_is_about_the_reference_side_of_the_bound() {
    // The bound scales with the reference: a difference that fails at a
    // reference of zero passes at a reference of one.
    let report = compare_logits(&[0.0], &[1.5e-3], WC03_TOLERANCE).unwrap();
    assert!(!report.passes);
    assert!(passes(&[1.0], &[1.0 + 1.5e-3]));
}
