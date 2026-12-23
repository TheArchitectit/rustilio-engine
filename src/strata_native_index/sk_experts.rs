//! Native S2_K through S5_K scalar whole-expert math for Inkling-2-Mini.

use half::f16;

use crate::Result;

use super::expert_rows::{SCALAR_HIDDEN as H, SCALAR_INTERMEDIATE as I, ScalarExpertPhases, situ};
use super::invalid;

const GROUP: usize = 64;
const SUPER: usize = 256;

#[derive(Clone, Copy)]
struct SkCode(u8);

impl SkCode {
    fn new(code: u8) -> Option<Self> {
        (2..=5).contains(&code).then_some(Self(code))
    }
    fn sb_bytes(self) -> usize {
        6 + 32 * usize::from(self.0)
    }
    fn midpoint(self) -> f32 {
        f32::from((1 << self.0) - 1u8) * 0.5
    }
    fn read_code(self, payload: &[u8], index: usize) -> u8 {
        let base = if self.0 <= 3 { 2 } else { 4 };
        let bits = index * base;
        let mut q = (payload[bits / 8] >> (bits % 8)) & ((1 << base) - 1);
        if self.0 != base as u8 {
            let high_plane = 32 * base;
            q |= ((payload[high_plane + index / 8] >> (index % 8)) & 1) << base;
        }
        q
    }
}

pub(super) struct SkPlan {
    gu: SkCode,
    dn: SkCode,
    gate_up: std::ops::Range<usize>,
    down: std::ops::Range<usize>,
}

impl SkPlan {
    pub(super) fn supports(gu: u8, dn: u8) -> bool {
        SkCode::new(gu).is_some() && SkCode::new(dn).is_some()
    }
    pub(super) fn new(gu: u8, dn: u8, down_at: u32, body_bytes: u32) -> Result<Self> {
        let gu = SkCode::new(gu).ok_or_else(|| invalid("unsupported native S_K gate/up code"))?;
        let dn = SkCode::new(dn).ok_or_else(|| invalid("unsupported native S_K down code"))?;
        let inter = I as usize;
        let start = 2 * inter;
        let gu_end = start + 2 * inter * (H / SUPER) * gu.sb_bytes();
        let down_at = down_at as usize;
        let dn_end = down_at.checked_add(H / 2 * (2 * inter / SUPER) * dn.sb_bytes());
        if gu_end > down_at || !dn_end.is_some_and(|e| e <= body_bytes as usize) {
            return Err(invalid("native S_K matrix exceeds body region"));
        }
        Ok(Self {
            gu,
            dn,
            gate_up: start..gu_end,
            down: down_at..dn_end.expect("validated S_K end"),
        })
    }

    pub(super) fn evaluate(&self, body: &[u8], input: &[f32]) -> Result<ScalarExpertPhases> {
        let mut inv_scales = Vec::with_capacity(I as usize);
        for &raw in body[..self.gate_up.start].as_chunks::<2>().0 {
            let scale = fp16(raw);
            if !scale.is_finite() || scale <= 0.0 {
                return Err(invalid("invalid native S_K MACaQ scale"));
            }
            inv_scales.push(1.0 / scale);
        }
        let qx = quantize(input)?;
        let gu_stride = H / SUPER * self.gu.sb_bytes();
        let mut gate_up = Vec::with_capacity(2 * I as usize);
        for row in body[self.gate_up.clone()].chunks_exact(gu_stride) {
            let (dot, _) = dot_rows(row, self.gu, &qx, false)?;
            gate_up.push(dot);
        }
        let activation = situ(&gate_up);
        let scaled: Vec<_> = activation
            .iter()
            .zip(inv_scales)
            .map(|(x, s)| x * s)
            .collect();
        let qa = quantize(&scaled)?;
        let pair_stride = 2 * I as usize / SUPER * self.dn.sb_bytes();
        let mut down = Vec::with_capacity(H);
        for pair in body[self.down.clone()].chunks_exact(pair_stride) {
            let (first, second) = dot_rows(pair, self.dn, &qa, true)?;
            down.extend([first, second]);
        }
        Ok((gate_up, activation, down))
    }
}

fn fp16(bytes: [u8; 2]) -> f32 {
    f16::from_bits(u16::from_le_bytes(bytes)).to_f32()
}

struct Q8Group {
    codes: [i8; GROUP],
    scale: f32,
    scaled_sum: f32,
}

fn quantize(input: &[f32]) -> Result<Vec<Q8Group>> {
    let (groups, rest) = input.as_chunks::<GROUP>();
    if !rest.is_empty() {
        return Err(invalid("native S_K activation group size"));
    }
    groups
        .iter()
        .map(|group| {
            if group.iter().any(|x| !x.is_finite()) {
                return Err(invalid("non-finite native S_K activation"));
            }
            let max = group.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
            let scale = max / 127.0;
            let inv = if scale > 0.0 { 1.0 / scale } else { 0.0 };
            if !inv.is_finite() {
                return Err(invalid("non-finite native S_K activation reciprocal"));
            }
            let codes = group.map(|x| (x * inv).round_ties_even().clamp(-127.0, 127.0) as i8);
            let scaled_sum = scale * codes.iter().map(|&q| i32::from(q)).sum::<i32>() as f32;
            if !scaled_sum.is_finite() {
                return Err(invalid("non-finite native S_K activation sum"));
            }
            Ok(Q8Group {
                codes,
                scale,
                scaled_sum,
            })
        })
        .collect()
}

fn dot_rows(raw: &[u8], code: SkCode, act: &[Q8Group], paired: bool) -> Result<(f32, f32)> {
    let mut sums = [0.0; 2];
    for (block_index, block) in raw.chunks_exact(code.sb_bytes()).enumerate() {
        let scale = fp16([block[0], block[1]]);
        if !scale.is_finite() {
            return Err(invalid("non-finite native S_K superblock scale"));
        }
        for group in 0..4 {
            let storage_group = 4 * block_index + group;
            let row = usize::from(paired && storage_group >= act.len());
            let x = &act[storage_group - row * act.len()];
            let isum: i32 = x
                .codes
                .iter()
                .enumerate()
                .map(|(i, &val)| {
                    i32::from(code.read_code(&block[6..], group * GROUP + i)) * i32::from(val)
                })
                .sum();
            let scale = scale * (f32::from(block[2 + group]) / 255.0);
            sums[row] += scale * (x.scale * isum as f32 - code.midpoint() * x.scaled_sum);
        }
    }
    if sums.iter().any(|x| !x.is_finite()) {
        return Err(invalid("non-finite native S_K projection"));
    }
    Ok((sums[0], sums[1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    #[test]
    fn bounded_sk_layout_and_quantization_guards() {
        assert!(!SkPlan::supports(1, 2));
        assert!(!SkPlan::supports(4, 15));
        assert!(!SkPlan::supports(16, 5));
        let gu_end = 2 * I as u32 + 2 * I as u32 * (H as u32 / 256) * 102;
        let dn_end = gu_end + (H as u32 / 2) * (2 * I as u32 / 256) * 70;
        assert!(SkPlan::new(3, 2, gu_end - 1, dn_end).is_err());
        assert!(SkPlan::new(3, 2, gu_end, dn_end - 1).is_err());
        let p = SkPlan::new(3, 2, gu_end, dn_end).unwrap();
        assert_eq!(
            (p.gate_up.end, p.down.end),
            (gu_end as usize, dn_end as usize)
        );
        assert!(
            p.evaluate(&vec![0; dn_end as usize], &[0.0; H])
                .unwrap_err()
                .to_string()
                .contains("MACaQ scale")
        );
        let mut input = [0.0; GROUP];
        input[..5].copy_from_slice(&[127.0, 0.5, 1.5, -0.5, -1.5]);
        let q = quantize(&input).unwrap();
        assert_eq!(&q[0].codes[..5], &[127, 0, 2, 0, -2]);
        assert_eq!((q[0].scale, q[0].scaled_sum), (1.0, 127.0));
        assert!(quantize(&[f32::NAN; GROUP]).is_err());
        assert!(quantize(&[f32::MAX; GROUP]).is_err());
        assert!(quantize(&[f32::MIN_POSITIVE; GROUP]).is_err());
    }

    #[test]
    #[ignore = "requires complete exact native SQ-10 and SQ-15 S_K bodies and phase reference"]
    fn exact_native_sk_phases_match_tagged_scalar_cpu() {
        let root = std::env::var("INKLING_NATIVE_SK_EXPERTS").unwrap();
        let mut cases = 0;
        for key in ["sq10", "sq15"] {
            let root = Path::new(&root).join(key);
            let bits = fs::read_to_string(root.join("bits.tsv")).unwrap();
            for line in bits.lines() {
                let r: Vec<_> = line.split('\t').collect();
                assert_eq!(r.len(), 7 + 2 * (2304 + 1152 + 2304));
                let data = fs::read(root.join(format!("{}.bin", r[4]))).unwrap();
                let bytes: u32 = r[5].parse().unwrap();
                assert_eq!(data.len(), bytes as usize);
                let plan = SkPlan::new(
                    r[2].parse().unwrap(),
                    r[3].parse().unwrap(),
                    r[6].parse().unwrap(),
                    bytes,
                )
                .unwrap();
                let mut wanted = r[7..].iter().map(|x| x.parse::<u32>().unwrap());
                for variant in [0, 1] {
                    let input: Vec<_> = (0..2304)
                        .map(|i| {
                            let n = (i * if variant == 0 { 17 } else { 97 }
                                + if variant == 0 { 3 } else { 19 })
                                % 251;
                            (n - 125) as f32
                                * if variant == 0 {
                                    1.0 / 256.0
                                } else {
                                    1.0 / 512.0
                                }
                        })
                        .collect();
                    let (gu, act, dn) = plan.evaluate(&data, &input).unwrap();
                    for (label, values) in [("gu", gu), ("act", act), ("dn", dn)] {
                        let n = values.len();
                        let mut mismatches = 0;
                        let mut peak = 0.0_f32;
                        for value in values {
                            let w = wanted.next().unwrap();
                            mismatches += usize::from(value.to_bits() != w);
                            peak = peak.max((value - f32::from_bits(w)).abs());
                        }
                        eprintln!(
                            "{key} L{} #{} {}/{} v{variant} {label}: {mismatches}/{n} diff, peak {peak:.9e}",
                            r[0], r[1], r[2], r[3]
                        );
                        assert_eq!(mismatches, 0);
                    }
                    cases += 1;
                }
                assert!(wanted.next().is_none());
            }
        }
        assert_eq!(cases, 12);
    }
}
