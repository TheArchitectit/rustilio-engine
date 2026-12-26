use rustilio_engine::Error;
use rustilio_engine::driver::{
    DriverKind, DriverPolicy, DriverSource, ProbeSources, classify, detect, enforce, parse_policy,
    resolve_from,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io;

const PROC_VERSION: &str = "/proc/driver/nvidia/version";
const MODULE_NVDRIVER: &str = "/sys/module/nvidia_rs";
const MODULE_PROPRIETARY: &str = "/sys/module/nvidia/initstate";

const NVDRIVER_BANNER: &str = "NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  580.178.04  Release Build  (nvdriver clean-room Rust)";
const PROPRIETARY_BANNER: &str =
    "NVRM version: NVIDIA UNIX x86_64 Kernel Module  580.196.11  Sat Nov 14 01:55:18 UTC 2026";

#[derive(Default)]
struct Fake {
    files: BTreeMap<&'static str, &'static str>,
    present: BTreeSet<&'static str>,
}

impl Fake {
    fn with_version(mut self, line: &'static str) -> Self {
        self.files.insert(PROC_VERSION, line);
        self
    }

    fn with_module(mut self, path: &'static str) -> Self {
        self.present.insert(path);
        self
    }
}

impl ProbeSources for Fake {
    fn read_first_line(&self, path: &str) -> io::Result<String> {
        self.files
            .get(path)
            .map(|text| {
                text.lines()
                    .next()
                    .unwrap_or_default()
                    .trim_end()
                    .to_string()
            })
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing"))
    }

    fn exists(&self, path: &str) -> bool {
        self.present.contains(path)
    }
}

#[test]
fn marker_wins_over_the_shared_nvrm_prefix() {
    let info = classify(Some(NVDRIVER_BANNER), true, false);
    assert_eq!(info.kind(), DriverKind::Nvdriver);
    assert_eq!(info.source(), DriverSource::ProcVersion);
    assert_eq!(info.summary(), "nvdriver (proc_version)");
}

#[test]
fn proprietary_banner_is_classified_proprietary() {
    let info = classify(Some(PROPRIETARY_BANNER), false, true);
    assert_eq!(info.kind(), DriverKind::Proprietary);
    assert_eq!(info.source(), DriverSource::ProcVersion);
}

#[test]
fn unrecognised_banner_is_unknown_not_guessed() {
    let info = classify(Some("some future driver banner"), false, false);
    assert_eq!(info.kind(), DriverKind::Unknown);
    assert_eq!(info.source(), DriverSource::ProcVersion);
    assert_eq!(info.detail(), "unrecognised version banner");
}

#[test]
fn missing_banner_falls_back_to_module_presence() {
    let nvdriver = classify(None, true, false);
    assert_eq!(nvdriver.kind(), DriverKind::Nvdriver);
    assert_eq!(nvdriver.source(), DriverSource::ModulePresence);

    let proprietary = classify(None, false, true);
    assert_eq!(proprietary.kind(), DriverKind::Proprietary);
    assert_eq!(proprietary.source(), DriverSource::ModulePresence);

    let nothing = classify(None, false, false);
    assert_eq!(nothing.kind(), DriverKind::Unknown);
    assert_eq!(nothing.source(), DriverSource::None);
    assert_eq!(nothing.detail(), "no readable driver identity");
}

#[test]
fn a_readable_banner_beats_module_presence_and_records_disagreement() {
    let info = classify(Some(PROPRIETARY_BANNER), true, false);
    assert_eq!(info.kind(), DriverKind::Proprietary);
    assert_eq!(info.source(), DriverSource::ProcVersion);
    assert!(info.detail().contains("modules disagree"));

    let info = classify(Some(NVDRIVER_BANNER), false, true);
    assert_eq!(info.kind(), DriverKind::Nvdriver);
    assert!(info.detail().contains("modules disagree"));

    // nvdriver presents /sys/module/nvidia as a link, so both paths can exist
    // while the banner is proprietary. That is still a disagreement.
    let info = classify(Some(PROPRIETARY_BANNER), true, true);
    assert_eq!(info.kind(), DriverKind::Proprietary);
    assert!(info.detail().contains("modules disagree"));
}

#[test]
fn agreeing_modules_add_no_disagreement_note() {
    let info = classify(Some(NVDRIVER_BANNER), true, true);
    assert_eq!(info.kind(), DriverKind::Nvdriver);
    assert!(!info.detail().contains("modules disagree"));
}

#[test]
fn parse_policy_defaults_to_auto_and_rejects_unknown_values() {
    assert_eq!(parse_policy(None).unwrap(), DriverPolicy::Auto);
    for raw in ["auto", "AUTO", "  Auto  "] {
        assert_eq!(parse_policy(Some(raw)).unwrap(), DriverPolicy::Auto);
    }
    assert_eq!(
        parse_policy(Some("proprietary")).unwrap(),
        DriverPolicy::Require(DriverKind::Proprietary)
    );
    assert_eq!(
        parse_policy(Some("nvdriver")).unwrap(),
        DriverPolicy::Require(DriverKind::Nvdriver)
    );
    for raw in ["", "   ", "cuda", "nvidia"] {
        assert!(
            matches!(parse_policy(Some(raw)), Err(Error::Driver(_))),
            "{raw:?} must fail closed"
        );
    }
}

#[test]
// spec: drv-pf-05
fn enforce_fails_closed_only_when_an_assertion_was_made() {
    let unknown = classify(None, false, false);
    let nvdriver = classify(Some(NVDRIVER_BANNER), true, false);
    let proprietary = classify(Some(PROPRIETARY_BANNER), false, true);

    assert!(enforce(DriverPolicy::Auto, &unknown).is_ok());
    assert!(enforce(DriverPolicy::Require(DriverKind::Nvdriver), &nvdriver).is_ok());
    assert!(enforce(DriverPolicy::Require(DriverKind::Proprietary), &proprietary).is_ok());

    assert!(matches!(
        enforce(DriverPolicy::Require(DriverKind::Nvdriver), &unknown),
        Err(Error::Driver(_))
    ));
    assert!(matches!(
        enforce(DriverPolicy::Require(DriverKind::Nvdriver), &proprietary),
        Err(Error::Driver(_))
    ));
    assert!(matches!(
        enforce(DriverPolicy::Require(DriverKind::Proprietary), &nvdriver),
        Err(Error::Driver(_))
    ));
    // `DriverPolicy` is public; `Require(Unknown)` must not pass on an unknown host.
    assert!(matches!(
        enforce(DriverPolicy::Require(DriverKind::Unknown), &unknown),
        Err(Error::Driver(_))
    ));
}

#[test]
fn disagreement_note_survives_a_capped_banner() {
    let long = format!(
        "NVRM version: {} (nvdriver clean-room Rust)",
        "x".repeat(400)
    );
    // Banner says nvdriver but the nvdriver module path is absent: disagreement.
    let info = classify(Some(&long), false, false);
    assert_eq!(info.kind(), DriverKind::Nvdriver);
    assert!(info.detail().ends_with("; modules disagree"));
    assert!(info.detail().chars().count() <= 160);
}

#[test]
fn resolve_from_reads_the_injected_sources_not_the_host() {
    let fake = Fake::default()
        .with_version(NVDRIVER_BANNER)
        .with_module(MODULE_NVDRIVER);
    let info = resolve_from(&fake, Ok("nvdriver".into())).unwrap();
    assert_eq!(info.kind(), DriverKind::Nvdriver);
}

#[test]
fn resolve_from_rejects_a_forced_mismatch() {
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    assert!(matches!(
        resolve_from(&fake, Ok("nvdriver".into())),
        Err(Error::Driver(_))
    ));
}

#[test]
fn resolve_from_treats_a_non_utf8_value_as_an_error_not_auto() {
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let raw = Err(std::env::VarError::NotUnicode(OsString::from("bad")));
    assert!(matches!(resolve_from(&fake, raw), Err(Error::Driver(_))));
}

#[test]
fn resolve_from_unset_value_is_auto() {
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let info = resolve_from(&fake, Err(std::env::VarError::NotPresent)).unwrap();
    assert_eq!(info.kind(), DriverKind::Proprietary);
}

#[test]
fn detect_uses_only_the_first_banner_line() {
    let fake = Fake {
        files: BTreeMap::from([(PROC_VERSION, "NVRM version: first line\nsecond line")]),
        present: BTreeSet::from([MODULE_PROPRIETARY]),
    };
    let info = detect(&fake);
    assert_eq!(info.detail(), "NVRM version: first line");
}

#[test]
fn detail_is_single_line_and_length_capped() {
    let long = format!("NVRM version: {}", "x".repeat(500));
    let info = classify(Some(&long), false, true);
    assert!(info.detail().chars().count() <= 160);
    assert!(!info.detail().contains('\n'));
}

#[test]
fn detail_strips_control_bytes_not_just_newlines() {
    // `lines()` removes '\n'; only the explicit filter removes ESC.
    let info = classify(Some("NVRM version: bad \u{1b}[31mred"), false, true);
    assert!(!info.detail().contains('\u{1b}'));
    assert_eq!(info.detail(), "NVRM version: bad [31mred");
}
