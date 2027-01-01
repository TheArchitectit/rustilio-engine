// spec: product-accelerator-20
//! The served prefill control arm (`served-reference-path`, TK-0127).
//!
//! The served surface reaches prefill at one call, `ModelSession::prefill`
//! inside `generate_with` (`src/lib.rs`), and the delegation there is the only
//! thing the arm changes (`src/packed_generate.rs`). Two obligations follow, and
//! this file is one of them per arm:
//!
//! * the **selector contract** — absent the feature the variable is refused, not
//!   ignored; present it accepts exactly `batched` and `reference`. Both run
//!   without an artifact or a device;
//! * the **arm parity** — the arm reaches the entry point it names, compared at
//!   the declared tolerance and the exact greedy id.
//!
//! Tolerances, declared here before any run and borrowed from 0025a's discipline
//! (`ATOL = RTOL = 0.0` where the two sides run the same arithmetic; a declared
//! distance where they do not, and never a number fitted to its own data):
//!
//! | Pair | Tolerance | Why |
//! | --- | --- | --- |
//! | one arm selected twice, one process | **0.0 / 0.0** | the same entry point over the same bytes in the same order: any inexact value is a defect, not rounding |
//! | the arm against the entry point it names | 1e-5 / 1e-5 + exact greedy | two independently constructed sessions, so the pair is compared rather than asserted identical; the declared number is the one `tests/prefill_batched_parity.rs` already gates path-vs-path with |
//!
//! What this file does **not** claim: it does not compare the served surface with
//! the in-process surface. They differ by the verified-pack re-hash, the RAM
//! tier, HTTP, the tokenizer and per-request allocation, and the campaign
//! (`0022-report-strategy` Sec. 2.2) forbids joining them. The parity claim is (i)
//! the arm calls the declared entry point, and (ii) `reference` and `batched` are
//! already the measured pair. The served before/after timing pair is a path
//! comparison in one cell, not a cross-surface numeric one.
//!
//! Which arm runs where:
//!
//! | Test | Feature | Artifact | Gate |
//! | --- | --- | --- | --- |
//! | `a_build_without_the_feature_refuses_the_variable` | absent | no | exact refusal |
//! | `a_control_build_resolves_both_arms_and_refuses_the_rest` | present | no | exact refusal |
//! | `the_reference_arm_runs_the_entry_point_it_names` | present | yes | 1e-5 + exact greedy |
//! | `the_batched_arm_runs_the_entry_point_it_names` | present | yes | 1e-5 + exact greedy |
//! | `one_arm_is_bitwise_stable_across_selections` | present | yes | **0.0 / 0.0** |

#![cfg(all(unix, feature = "qwen-tokenizer"))]

use rustilio_engine::{Error, PrefillArm};

#[cfg(feature = "served-reference-path")]
use std::cell::RefCell;
#[cfg(feature = "served-reference-path")]
use std::fs::File;
#[cfg(feature = "served-reference-path")]
use std::path::{Path, PathBuf};
#[cfg(feature = "served-reference-path")]
use std::rc::Rc;

#[cfg(feature = "served-reference-path")]
use rustilio_engine::{
    Cpu, KvType, ModelSession, check_parity, gguf::Index, greedy_id, packed_decoder::QWEN35_VOCAB,
    packed_generate::FileBackedQwen35, residency::RangeCache,
};

/// The pinned 28-token prompt the prefill controls use, so every arm this file
/// compares scores the same positions those controls do.
#[cfg(feature = "served-reference-path")]
const PROMPT: [u32; 28] = [
    248045, 8678, 198, 248046, 198, 248045, 846, 198, 657, 279, 6511, 314, 9338, 13, 21134, 440,
    799, 3299, 13, 248046, 198, 248045, 74455, 198, 248068, 271, 248069, 271,
];

/// Declared before the first run: the pair that compares two constructions of
/// two entry points, not the pair that runs one.
#[cfg(feature = "served-reference-path")]
const ATOL: f32 = 1e-5;
#[cfg(feature = "served-reference-path")]
const RTOL: f32 = 1e-5;

#[cfg(feature = "served-reference-path")]
fn model_path() -> PathBuf {
    match std::env::var_os("RUSTILIO_Q35_MODEL") {
        Some(path) => PathBuf::from(path),
        None => {
            eprintln!("NOT RUN: RUSTILIO_Q35_MODEL is not set, so no artifact is named");
            panic!("RUSTILIO_Q35_MODEL is not set");
        }
    }
}

#[cfg(feature = "served-reference-path")]
const CPU: Cpu = Cpu;

/// The artifact's index, kept beside the path it was read from.
#[cfg(feature = "served-reference-path")]
struct Artifact {
    index: Index,
    model: PathBuf,
}

#[cfg(feature = "served-reference-path")]
fn artifact() -> Artifact {
    let model = model_path();
    let index = Index::inspect(Path::new(&model)).unwrap();
    Artifact { index, model }
}

/// The oracle runs compare logits, not residency; a zero budget keeps the cache
/// inert so the arm is the only variable between two sessions.
#[cfg(feature = "served-reference-path")]
fn quiet_cache() -> Rc<RefCell<RangeCache>> {
    Rc::new(RefCell::new(RangeCache::new(0, 1)))
}

#[cfg(feature = "served-reference-path")]
fn prepare(a: &Artifact) -> FileBackedQwen35<'_, '_, impl Fn() -> rustilio_engine::Result<File>> {
    let open = move || File::open(&a.model).map_err(|e| Error::Backend(e.to_string()));
    FileBackedQwen35::prepare(&a.index, open, &CPU, 1024, KvType::Q4_0, quiet_cache()).unwrap()
}

/// One arm, through the entry point the served surface reaches: its logits, its
/// facts and the greedy id a request would act on.
#[cfg(feature = "served-reference-path")]
fn prefill_through_the_entry_point(
    prepared: &FileBackedQwen35<'_, '_, impl Fn() -> rustilio_engine::Result<File>>,
    arm: PrefillArm,
) -> (Vec<f32>, Option<PrefillArm>) {
    let mut session = prepared.start_session_arm(arm).unwrap();
    let logits = ModelSession::prefill(&mut session, &PROMPT).unwrap();
    (logits, session.session_facts().arm)
}

/// The selector's fail-closed half: this build has no control arm, so the
/// variable is refused whatever it says — an environment variable cannot put the
/// reference path into a binary that was not built for it. No artifact and no
/// device: the posture is a compile-time fact.
#[cfg(not(feature = "served-reference-path"))]
#[test]
fn a_build_without_the_feature_refuses_the_variable() {
    assert_eq!(PrefillArm::resolve(None).unwrap(), PrefillArm::Batched);
    let mut refusals = 0;
    for value in ["batched", "reference", "REFERENCE", ""] {
        match PrefillArm::resolve(Some(value)) {
            Err(Error::Request(message)) => {
                refusals += 1;
                assert!(
                    message.contains("served-reference-path"),
                    "the refusal must name the missing feature: {message}"
                );
            }
            other => panic!("{value:?} was not refused without the feature: {other:?}"),
        }
    }
    eprintln!("SERVED_ARM v=1 default=batched feature=absent refusals={refusals}");
}

/// The selector's accepting half, in a build that has the arm: exactly the two
/// names parse and everything else is refused rather than defaulted.
#[cfg(feature = "served-reference-path")]
#[test]
fn a_control_build_resolves_both_arms_and_refuses_the_rest() {
    assert_eq!(PrefillArm::resolve(None).unwrap(), PrefillArm::Batched);
    assert_eq!(
        PrefillArm::resolve(Some("batched")).unwrap(),
        PrefillArm::Batched
    );
    assert_eq!(
        PrefillArm::resolve(Some("reference")).unwrap(),
        PrefillArm::Reference
    );
    let mut refusals = 0;
    for value in ["Reference", "token", "", " "] {
        assert!(
            matches!(PrefillArm::resolve(Some(value)), Err(Error::Request(_))),
            "{value:?} must be refused, never defaulted"
        );
        refusals += 1;
    }
    eprintln!("SERVED_ARM v=1 default=batched feature=served-reference-path refusals={refusals}");
}

/// The wiring arm: the served reference selection must run `prefill_reference`
/// over the session the served surface builds. Compared against that entry point
/// called directly on its own session, at the declared 1e-5 and the exact greedy
/// id. Two constructions of the same arithmetic are compared, not asserted
/// identical, which is why the number is declared rather than 0.0.
#[cfg(feature = "served-reference-path")]
#[test]
#[ignore = "live-lane LQ-019: requires RUSTILIO_Q35_MODEL to name the pinned Q6_K artifact"]
fn the_reference_arm_runs_the_entry_point_it_names() {
    let artifact = artifact();
    let prepared = prepare(&artifact);
    let (served, arm) = prefill_through_the_entry_point(&prepared, PrefillArm::Reference);
    assert_eq!(
        arm,
        Some(PrefillArm::Reference),
        "the session's arm is not reported"
    );
    let mut direct = prepared.start_session_arm(PrefillArm::Batched).unwrap();
    let entry = direct.prefill_reference(&PROMPT).unwrap();
    assert_eq!(served.len(), QWEN35_VOCAB as usize);
    let max_abs = check_parity(&entry, &served, ATOL, RTOL)
        .unwrap_or_else(|e| panic!("the reference arm is not its entry point: {e}"));
    assert_eq!(
        greedy_id(&entry, QWEN35_VOCAB).unwrap(),
        greedy_id(&served, QWEN35_VOCAB).unwrap(),
        "the reference arm's greedy id differs from its entry point's"
    );
    eprintln!(
        "SERVED_ARM_PARITY arm=reference entry=prefill_reference prompt_tokens={} max_abs={max_abs:.3e} greedy=exact gate=atol{ATOL:.0e}rtol{RTOL:.0e}",
        PROMPT.len()
    );
}

/// The product arm, the same way: the default selection must run
/// `prefill_batched`, so the after column is the path it says it is.
#[cfg(feature = "served-reference-path")]
#[test]
#[ignore = "live-lane LQ-020: requires RUSTILIO_Q35_MODEL to name the pinned Q6_K artifact"]
fn the_batched_arm_runs_the_entry_point_it_names() {
    let artifact = artifact();
    let prepared = prepare(&artifact);
    let (served, arm) = prefill_through_the_entry_point(&prepared, PrefillArm::Batched);
    assert_eq!(
        arm,
        Some(PrefillArm::Batched),
        "the session's arm is not reported"
    );
    let mut direct = prepared.start_session_arm(PrefillArm::Batched).unwrap();
    let entry = direct.prefill_batched(&PROMPT).unwrap();
    let max_abs = check_parity(&entry, &served, ATOL, RTOL)
        .unwrap_or_else(|e| panic!("the batched arm is not its entry point: {e}"));
    assert_eq!(
        greedy_id(&entry, QWEN35_VOCAB).unwrap(),
        greedy_id(&served, QWEN35_VOCAB).unwrap(),
        "the batched arm's greedy id differs from its entry point's"
    );
    eprintln!(
        "SERVED_ARM_PARITY arm=batched entry=prefill_batched prompt_tokens={} max_abs={max_abs:.3e} greedy=exact gate=atol{ATOL:.0e}rtol{RTOL:.0e}",
        PROMPT.len()
    );
}

/// The only pair this file declares at zero: one arm selected twice in one
/// process. Same entry point, same bytes, same order, and no state shared between
/// two sessions except the read-only range cache — an inexact value here is a
/// defect, not rounding.
#[cfg(feature = "served-reference-path")]
#[test]
#[ignore = "live-lane LQ-021: requires RUSTILIO_Q35_MODEL to name the pinned Q6_K artifact"]
fn one_arm_is_bitwise_stable_across_selections() {
    let artifact = artifact();
    let prepared = prepare(&artifact);
    for arm in [PrefillArm::Reference, PrefillArm::Batched] {
        let (first, _) = prefill_through_the_entry_point(&prepared, arm);
        let (second, _) = prefill_through_the_entry_point(&prepared, arm);
        let mut inexact = Vec::new();
        if check_parity(&first, &second, 0.0, 0.0).is_err() {
            inexact.push(arm.name());
        }
        assert_eq!(
            greedy_id(&first, QWEN35_VOCAB).unwrap(),
            greedy_id(&second, QWEN35_VOCAB).unwrap(),
            "arm {}: greedy ids differ between two selections",
            arm.name()
        );
        eprintln!(
            "SERVED_ARM_STABLE arm={} selections=2 inexact_rows={inexact:?} atol=0.0 rtol=0.0",
            arm.name()
        );
        assert!(
            inexact.is_empty(),
            "arm {} is not stable across selections at zero tolerance",
            arm.name()
        );
    }
}
