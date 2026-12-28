use super::{Result, problem};

// A GGML NVFP4 block stores four unsigned E4M3 scales, followed by
// four eight-byte groups. Low and high nibbles are the two halves of
// each 16-value group, not interleaved adjacent values.
pub(super) fn decode_nvfp4(raw: &[u8], elems: usize) -> Result<Vec<f32>> {
    const E2M1: [f32; 16] = [
        0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 0.0, -0.5, -1.0, -1.5, -2.0, -3.0, -4.0, -6.0,
    ];
    if !elems.is_multiple_of(64) || raw.len() != elems / 64 * 36 {
        return Err(problem("invalid NVFP4 block extent"));
    }
    let mut out = Vec::with_capacity(elems);
    for block in raw.as_chunks::<36>().0 {
        for (&encoded, packed) in block[..4].iter().zip(block[4..].as_chunks::<8>().0) {
            if encoded & 0x80 != 0 {
                return Err(problem("invalid unsigned NVFP4 scale"));
            }
            let exp = encoded >> 3;
            let frac = f32::from(encoded & 7);
            let scale = if encoded == 0x7f {
                0.0
            } else if exp == 0 {
                frac * (1.0 / 512.0)
            } else {
                (1.0 + frac / 8.0) * 2.0f32.powi(i32::from(exp) - 7)
            };
            out.extend(packed.iter().map(|b| scale * E2M1[usize::from(b & 15)]));
            out.extend(packed.iter().map(|b| scale * E2M1[usize::from(b >> 4)]));
        }
    }
    Ok(out)
}
