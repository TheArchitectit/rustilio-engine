//! Device-gated and NVRTC-generation tests for the CUDA backend.

use super::*;

/// Encode one Q6_K super-block (256 values: ql[128] qh[64] scales[16] d) from
/// 6-bit codes and per-group scales, the llama.cpp layout the kernel decodes.
#[cfg(feature = "gguf")]
fn encode(scales: &[i8; 16], codes: &[u8; 256]) -> [u8; 210] {
    let mut block = [0u8; 210];
    for half in 0..2usize {
        let base = half * 128;
        for l in 0..32usize {
            for (slot, index) in [
                (0usize, base + l),
                (1, base + l + 32),
                (2, base + l + 64),
                (3, base + l + 96),
            ] {
                let code = codes[index];
                match slot {
                    0 => block[half * 64 + l] |= code & 0x0f,
                    1 => block[half * 64 + l + 32] |= code & 0x0f,
                    2 => block[half * 64 + l] |= (code & 0x0f) << 4,
                    _ => block[half * 64 + l + 32] |= (code & 0x0f) << 4,
                }
                block[128 + half * 32 + l] |= (code >> 4) << (2 * slot);
            }
        }
    }
    for (slot, &scale) in block[192..208].iter_mut().zip(scales) {
        *slot = scale as u8;
    }
    block[208..210].copy_from_slice(&0x3c00u16.to_le_bytes());
    block
}

/// The packed test matrix: `rows` rows of `blocks` super-blocks with varying
/// scales and codes, and a varying finite input.
#[cfg(feature = "gguf")]
fn packed_fixture(rows: u32, blocks: usize) -> (Vec<u8>, Vec<f32>) {
    let cols = (blocks * 256) as u32;
    let packed: Vec<u8> = (0..(rows as usize * blocks))
        .flat_map(|n| {
            let scales = std::array::from_fn(|g| ((n * 7 + g * 3) % 17) as i8 - 8);
            let codes = std::array::from_fn(|i| ((n * 13 + i * 5) % 64) as u8);
            encode(&scales, &codes)
        })
        .collect();
    let input: Vec<f32> = (0..cols)
        .map(|i| ((i * 37 % 23) as f32 - 11.) / 9.)
        .collect();
    (packed, input)
}

/// nvrtc-sel-03: `check-cuda` reports the generation that produced the
/// loaded PTX as `nvrtc=<major>.<minor>`. This asserts the rendered string
/// and both version components; the real module load that supplies the
/// pair is device-gated and is not covered here.
// spec: nvrtc-sel-03
/// The real backend declares its own kind. The trait default answers `Host`, so
/// a device backend that never overrode `kind` compiled, ran and projected on
/// the cell while every disclosure row that reads this answer called the work
/// host work. The unit test beside `minicpm5_device`'s operator row builds a
/// double that answers `Device` by construction and could not catch it; this
/// opens the real backend and asks it.
/// Device-gated: run with `cargo test --lib --features gguf,cuda the_real_backend -- --ignored`.
#[test]
#[ignore = "requires a CUDA device: it opens the real backend to read its own answer"]
fn the_real_backend_declares_the_device_kind() {
    let gpu = Cuda::new(0).unwrap();
    assert_eq!(gpu.kind(), BackendKind::Device);
    // Never the default: the failure this test exists for is exactly the
    // default being taken silently.
    assert_ne!(gpu.kind(), BackendKind::Host);
}

/// A packed Q6_K matrix keeps its rows on the device and reduces them with
/// the same products as the CPU reference. Device-gated: run with
/// `cargo test --lib packed_q6k -- --ignored`.
#[cfg(feature = "gguf")]
#[test]
#[ignore = "live-lane LQ-009: requires a CUDA device"]
fn packed_q6k_rows_match_the_cpu_reference() {
    let rows = 3u32;
    let blocks = 2usize;
    let cols = (blocks * 256) as u32;
    let (packed, input) = packed_fixture(rows, blocks);
    let expected = crate::gguf::matvec_q6k_q8k(rows, cols, &packed, &input).unwrap();
    let gpu = Cuda::new(0).unwrap();
    let handle = gpu.prepare_packed(rows, cols, &packed).unwrap().unwrap();
    assert_eq!(handle.shape(), (rows, cols));
    let actual = handle.apply(&input).unwrap();
    for (want, got) in expected.iter().zip(&actual) {
        assert!((want - got).abs() <= 1e-4, "{want} != {got}");
    }
}

/// Deterministic reduction control: the split Q6_K reduction is two ordered
/// stages, so two identical runs must be bitwise identical. A chunk-parallel
/// reduction that meets through atomics fails this control, and a split
/// reduction without it cannot be compared to an unsplit reference.
/// Device-gated: run with `cargo test --lib packed_q6k -- --ignored`.
#[cfg(feature = "gguf")]
#[test]
#[ignore = "live-lane LQ-010: requires a CUDA device"]
fn packed_q6k_split_reduction_is_repeatable() {
    let rows = 3u32;
    let blocks = 2usize;
    let (packed, input) = packed_fixture(rows, blocks);
    let gpu = Cuda::new(0).unwrap();
    let handle = gpu
        .prepare_packed(rows, (blocks * 256) as u32, &packed)
        .unwrap()
        .unwrap();
    let first = handle.apply(&input).unwrap();
    let second = handle.apply(&input).unwrap();
    assert_eq!(first, second, "split reduction is not bitwise repeatable");
}

#[test]
fn description_reports_the_nvrtc_generation() {
    let text = describe_device(
        0,
        "NVIDIA GeForce RTX 4090",
        (8, 9),
        "proprietary (proc_version)",
        (12, 4),
    );
    assert!(text.contains("nvrtc=12.4"), "major.minor form: {text}");
    // The pair is rendered whole at the end of the line: a major-only
    // truncation would fail the exact suffix.
    let other = describe_device(1, "NVIDIA A100", (8, 0), "nvdriver (proc_version)", (10, 3));
    assert!(other.ends_with(", nvrtc=10.3"), "major.minor form: {other}");
}
