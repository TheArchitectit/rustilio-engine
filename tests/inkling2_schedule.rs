#![cfg(feature = "gguf")]

use rustilio_engine::{
    gguf::{Index, Metadata},
    inkling2::schedule::{CacheSlot, CpuVisitSchedule, Phase},
};

const PATTERN_KEY: &str = "inkling2_loop.attention.sliding_window_pattern";
const SLIDING: [u8; 24] = [
    1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 0,
];
const SCALARS: [(&str, u32); 5] = [
    ("block_count", 24),
    ("loop.start", 6),
    ("loop.end", 18),
    ("loop.count", 3),
    ("attn_res.block_size", 6),
];

fn u32(v: &mut Vec<u8>, x: u32) {
    v.extend(x.to_le_bytes());
}
fn u64(v: &mut Vec<u8>, x: u64) {
    v.extend(x.to_le_bytes());
}
fn text(v: &mut Vec<u8>, s: &str) {
    u64(v, s.len() as u64);
    v.extend(s.as_bytes());
}

fn fixture(architecture: &str, scalars: &[(&str, u32)], pattern: Option<(u32, &[u8])>) -> Vec<u8> {
    let mut v = b"GGUF".to_vec();
    u32(&mut v, 3);
    u64(&mut v, 1);
    u64(
        &mut v,
        1 + scalars.len() as u64 + u64::from(pattern.is_some()),
    );
    text(&mut v, "general.architecture");
    u32(&mut v, 8);
    text(&mut v, architecture);
    for &(key, value) in scalars {
        text(&mut v, &format!("inkling2_loop.{key}"));
        u32(&mut v, 4);
        u32(&mut v, value);
    }
    if let Some((kind, raw)) = pattern {
        text(&mut v, PATTERN_KEY);
        u32(&mut v, 9);
        u32(&mut v, kind);
        u64(&mut v, raw.len() as u64);
        v.extend(raw);
    }
    text(&mut v, "placeholder");
    u32(&mut v, 1);
    u64(&mut v, 1);
    u32(&mut v, 0);
    u64(&mut v, 0);
    v.resize(v.len().next_multiple_of(32) + 4, 0);
    v
}

fn assert_strata_visits(index: &Index) {
    let plan = CpuVisitSchedule::bind(index).unwrap();
    let reference = include_str!("fixtures/inkling2-mini-strata-v0238-visits.tsv");
    assert_eq!(reference.lines().count(), plan.visits().len());
    for (line, visit) in reference.lines().zip(plan.visits()) {
        let pass = match visit.phase {
            Phase::Core { pass } => pass,
            Phase::Prelude | Phase::Coda => 0,
        };
        let (kind, slot) = match visit.cache {
            CacheSlot::Sliding(i) => ("sliding", i),
            CacheSlot::Global(i) => ("global", i),
        };
        assert_eq!(
            line,
            format!(
                "{}\t{}\t{pass}\t{kind}\t{slot}",
                visit.virtual_index, visit.physical_layer
            )
        );
    }
    assert!(
        plan.visits()[0..6]
            .iter()
            .all(|v| v.phase == Phase::Prelude)
    );
    for pass in 0..3 {
        let first = 6 + pass as usize * 12;
        assert!(
            plan.visits()[first..first + 12]
                .iter()
                .all(|v| v.phase == (Phase::Core { pass }))
        );
    }
    assert!(plan.coda().iter().all(|v| v.phase == Phase::Coda));
    assert_eq!(plan.coda(), &plan.visits()[42..]);
    assert_eq!(plan.output_index(), 48);
    let selects = |p: fn(rustilio_engine::inkling2::schedule::Visit) -> bool| {
        plan.visits()
            .iter()
            .copied()
            .filter(|&v| p(v))
            .map(|v| v.virtual_index)
            .collect::<Vec<_>>()
    };
    use rustilio_engine::inkling2::schedule::Visit;
    assert_eq!(selects(Visit::resets_core), [18, 30]);
    assert_eq!(
        selects(Visit::uses_previous_pass_messages),
        (18..42).collect::<Vec<_>>()
    );
    assert_eq!(
        selects(Visit::saves_boundary),
        [0, 6, 12, 18, 24, 30, 36, 42]
    );
}

#[test]
fn schedule_matches_all_pinned_strata_visit_slots() {
    let bytes = fixture("inkling2_loop", &SCALARS, Some((7, &SLIDING)));
    let index = Index::parse_prefix(&bytes, bytes.len() as u64).unwrap();
    assert_eq!(
        index.metadata[PATTERN_KEY],
        Metadata::Array {
            element: 7,
            count: 24
        }
    );
    assert_eq!(
        index.metadata_bool_array(PATTERN_KEY),
        Some(SLIDING.map(|v| v != 0).as_slice())
    );
    assert_strata_visits(&index);
}

#[test]
fn schedule_rejects_a_missing_wrong_type_short_extra_or_changed_pattern() {
    let mut changed = SLIDING;
    changed.swap(4, 5);
    let mut extra = SLIDING.to_vec();
    extra.push(1);
    for pattern in [
        None,
        Some((0, SLIDING.as_slice())),
        Some((7, &SLIDING[..23])),
        Some((7, &extra)),
        Some((7, &changed)),
    ] {
        let bytes = fixture("inkling2_loop", &SCALARS, pattern);
        let index = Index::parse_prefix(&bytes, bytes.len() as u64).unwrap();
        assert!(CpuVisitSchedule::bind(&index).is_err());
        // Both coda entry points must reject the profile before binding weights.
        use rustilio_engine::inkling2::coda_entry::{CodaEntry18, CodaHeadSession};
        assert!(
            CodaEntry18::bind(&index)
                .err()
                .unwrap()
                .to_string()
                .contains("sliding/global pattern")
        );
        assert!(
            CodaHeadSession::bind(&index)
                .err()
                .unwrap()
                .to_string()
                .contains("sliding/global pattern")
        );
    }
    changed[0] = 2;
    let bytes = fixture("inkling2_loop", &SCALARS, Some((7, &changed)));
    assert!(
        Index::parse_prefix(&bytes, bytes.len() as u64)
            .unwrap_err()
            .to_string()
            .contains("invalid boolean array")
    );
}

#[test]
fn schedule_rejects_wrong_architecture_or_any_wrong_scalar() {
    let check = |architecture: &str, scalars: &[(&str, u32)]| {
        let bytes = fixture(architecture, scalars, Some((7, &SLIDING)));
        let index = Index::parse_prefix(&bytes, bytes.len() as u64).unwrap();
        assert!(CpuVisitSchedule::bind(&index).is_err());
    };
    check("inkling2", &SCALARS);
    for position in 0..SCALARS.len() {
        let mut scalars = SCALARS;
        scalars[position].1 += 1;
        check("inkling2_loop", &scalars);
        let mut missing = SCALARS.to_vec();
        missing.remove(position);
        check("inkling2_loop", &missing);
    }
}

#[test]
#[ignore = "requires the exact pinned Inkling Mini provider GGUF prefix"]
fn real_pinned_index_matches_all_strata_slots() {
    use sha2::{Digest, Sha256};
    let path =
        std::env::var_os("RUSTILIO_INK2_SCHEDULE_PREFIX").expect("pinned provider prefix path");
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    let index = Index::parse_prefix(&bytes, 17_629_760_736).unwrap();
    assert_strata_visits(&index);
}
