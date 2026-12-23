//! Native Section 4 expert lookup, scalar rows and whole-expert evaluation.

use std::io::{Read, Seek};

use super::sk_experts::SkPlan;
use super::{Expert, Kind, MAX_FP32_WINDOW_ELEMENTS, NativeTensorReader, invalid};
use crate::Result;

/// Expert matrix in the packed native artifact; gate/up uses its original
/// stored row order, with no claim about graph-level row semantics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeExpertMatrix {
    GateUp,
    Down,
}

#[derive(Clone, Copy)]
enum Codec {
    Sf4,
    Mx8,
}

/// Maximum bytes read for a single complete native expert body, including padding.
pub const MAX_NATIVE_EXPERT_BODY_BYTES: usize = 16 * 1024 * 1024;
pub(super) const SCALAR_HIDDEN: usize = 2304;
pub(super) const SCALAR_INTERMEDIATE: u64 = 1152;

struct ExpertPlan {
    codec: Codec,
    body_at: u64,
    gate_up: MatrixSpan,
    down: MatrixSpan,
}

enum ScalarLayout {
    Lossless(ExpertPlan),
    Sk(SkPlan),
}

pub(super) struct CheckedScalarExpert {
    at: u64,
    bytes: u32,
    layout: ScalarLayout,
}

#[derive(Clone, Copy)]
struct MatrixSpan {
    start: u64,
    packed_row: u64,
    scales_row: u64,
    rows: u64,
    columns: u64,
}

impl MatrixSpan {
    fn new(codec: Codec, start: u64, limit: u64, rows: u64, columns: u64) -> Result<Self> {
        let (div, packed_row) = match codec {
            Codec::Sf4 => (16, columns / 2),
            Codec::Mx8 => (32, columns),
        };
        if rows == 0
            || columns == 0
            || columns > MAX_FP32_WINDOW_ELEMENTS as u64
            || !columns.is_multiple_of(div)
        {
            return Err(invalid("invalid native expert matrix dimensions"));
        }
        let scales_row = columns / div;
        let matrix_bytes = rows
            .checked_mul(packed_row + scales_row)
            .and_then(|n| start.checked_add(n));
        if !matrix_bytes.is_some_and(|end| end <= limit) {
            return Err(invalid("native expert matrix exceeds body region"));
        }
        Ok(Self {
            start,
            packed_row,
            scales_row,
            rows,
            columns,
        })
    }

    fn row(self, row: u64) -> Result<((u64, usize), (u64, usize))> {
        if row >= self.rows {
            return Err(invalid("native expert row outside matrix"));
        }
        Ok((
            (self.start + row * self.packed_row, self.packed_row as usize),
            (
                self.start + self.rows * self.packed_row + row * self.scales_row,
                self.scales_row as usize,
            ),
        ))
    }
}

fn e4m3(code: u8) -> f32 {
    let masked = code & 127;
    let exponent = u32::from(masked >> 3);
    let mantissa = u32::from(masked & 7);
    let positive = if masked == 127 {
        0.0
    } else if exponent == 0 {
        mantissa as f32 * (1.0 / 512.0)
    } else {
        f32::from_bits((exponent + 120) << 23 | mantissa << 20)
    };
    // Match the tagged native scalar decoder's guarded sentinel and sign.
    if code & 128 != 0 { -positive } else { positive }
}
fn e2m1(code: u8) -> f32 {
    const MAG: [f32; 8] = [0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0];
    let m = MAG[usize::from(code & 7)];
    if code & 8 != 0 { -m } else { m }
}
fn ue8m0(code: u8) -> f32 {
    match code {
        0 => f32::from_bits(0x0040_0000),
        255 => 0.0,
        _ => f32::from_bits(u32::from(code) << 23),
    }
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Decode one complete stored row from a homogeneous SF4 or MX8 expert.
    /// Resolves the physical layer and local expert ID through Section 3, then
    /// requests only the selected Section 4 row's packed bytes, block scales,
    /// and (for SF4) outer scale pair, as logical spans at the supplied reader
    /// interface. An invalid SF4 outer scale pair is rejected before reading
    /// row payload. Matches the tagged scalar F32 decoder for accepted inputs;
    /// does not implement an expert dot or graph.
    pub fn read_native_expert_row_fp32(
        &mut self,
        physical_layer: usize,
        expert_id: u16,
        matrix: NativeExpertMatrix,
        row: u64,
    ) -> Result<Vec<f32>> {
        let ExpertPlan {
            codec,
            body_at,
            gate_up,
            down,
            ..
        } = self.expert_plan(self.expert_entry(physical_layer, expert_id)?)?;
        let (selected, outer_at) = match matrix {
            NativeExpertMatrix::GateUp => (gate_up, 0),
            NativeExpertMatrix::Down => (down, 8),
        };
        let ((packed_at, packed_n), (scales_at, scales_n)) = selected.row(row)?;
        let outer = if matches!(codec, Codec::Sf4) {
            let mut header = [0; 8];
            self.read_exact_at(body_at + outer_at, &mut header)?;
            sf4_outer(&header)?
        } else {
            1.0
        };
        let mut packed = vec![0; packed_n];
        let mut scales = vec![0; scales_n];
        self.read_exact_at(body_at + packed_at, &mut packed)?;
        self.read_exact_at(body_at + scales_at, &mut scales)?;
        let mut out = Vec::with_capacity(selected.columns as usize);
        match codec {
            Codec::Sf4 => {
                for (p, &s) in packed.as_chunks::<8>().0.iter().zip(&scales) {
                    let block_scale = e4m3(s) * outer;
                    for &pair in p {
                        out.push(e2m1(pair & 15) * block_scale);
                        out.push(e2m1(pair >> 4) * block_scale);
                    }
                }
            }
            Codec::Mx8 => {
                for (p, &s) in packed.as_chunks::<32>().0.iter().zip(&scales) {
                    let block_scale = ue8m0(s);
                    out.extend(p.iter().map(|&code| e4m3(code) * block_scale));
                }
            }
        }
        Ok(out)
    }

    fn expert_entry(&self, physical_layer: usize, expert_id: u16) -> Result<&Expert> {
        let Kind::Text {
            physical_layers,
            experts_per_layer,
            ..
        } = &self.index.kind
        else {
            return Err(invalid("expert rows require a text pack"));
        };
        if physical_layer >= *physical_layers || usize::from(expert_id) >= *experts_per_layer {
            return Err(invalid("expert address outside text geometry"));
        }
        // The checked index already validated the directory geometry and the
        // local expert ID permutation within each consecutive physical layer.
        let first = physical_layer * experts_per_layer;
        self.index.experts[first..first + experts_per_layer]
            .iter()
            .find(|e| e.expert_id == expert_id)
            .ok_or_else(|| invalid("expert address missing from directory"))
    }

    fn expert_plan(&self, expert: &Expert) -> Result<ExpertPlan> {
        let codec = match (expert.gate_up_code, expert.down_code) {
            (15, 15) => Codec::Sf4,
            (16, 16) => Codec::Mx8,
            _ => return Err(invalid("unsupported native expert codec pair")),
        };
        let (hidden, intermediate) = self
            .index
            .expert_geometry
            .ok_or_else(|| invalid("missing native expert geometry"))?;
        let gate_up_rows = intermediate
            .checked_mul(2)
            .ok_or_else(|| invalid("native expert geometry overflow"))?;
        let down_at = u64::from(expert.down_offset);
        let head_bytes = if matches!(codec, Codec::Sf4) { 16 } else { 0 };
        let gate_up = MatrixSpan::new(codec, head_bytes, down_at, gate_up_rows, hidden)?;
        let down = MatrixSpan::new(
            codec,
            down_at,
            u64::from(expert.body_bytes),
            hidden,
            intermediate,
        )?;
        Ok(ExpertPlan {
            codec,
            body_at: self.index.header.sections[4].offset + expert.body_offset,
            gate_up,
            down,
        })
    }

    /// Evaluate one homogeneous SF4/MX8 or S2_K through S5_K expert with the tagged scalar
    /// dot ordering, fixed SiTU and a bounded full Expert Body read. Takes
    /// caller-supplied F32 hidden state, not a full model activation path.
    /// Does not reduce experts or request other bodies. The
    /// body read is one logical span at the supplied reader interface; no
    /// promise is made about adapter prefetching. Returns no partial output
    /// on read, scale or arithmetic failure. Allows mixed S_K gate/up and
    /// down codes in that range. Does not verify a Section 4
    /// digest or routing and is not tied to an inference graph.
    pub fn eval_native_expert_scalar_fp32(
        &mut self,
        physical_layer: usize,
        expert_id: u16,
        input: &[f32],
    ) -> Result<Vec<f32>> {
        let plan = self.scalar_expert_plan(physical_layer, expert_id)?;
        if input.len() != SCALAR_HIDDEN || input.iter().any(|x| !x.is_finite()) {
            return Err(invalid(
                "native scalar expert requires a finite full hidden vector",
            ));
        }
        self.eval_planned_scalar_expert(&plan, input)
    }

    pub(super) fn scalar_expert_plan(
        &self,
        physical_layer: usize,
        expert_id: u16,
    ) -> Result<CheckedScalarExpert> {
        let entry = self.expert_entry(physical_layer, expert_id)?;
        if self.index.expert_geometry != Some((SCALAR_HIDDEN as u64, SCALAR_INTERMEDIATE)) {
            return Err(invalid("unsupported native scalar expert dimensions"));
        }
        if entry.body_bytes as usize > MAX_NATIVE_EXPERT_BODY_BYTES {
            return Err(invalid("native scalar expert body exceeds read limit"));
        }
        let layout = if SkPlan::supports(entry.gate_up_code, entry.down_code) {
            ScalarLayout::Sk(SkPlan::new(
                entry.gate_up_code,
                entry.down_code,
                entry.down_offset,
                entry.body_bytes,
            )?)
        } else {
            ScalarLayout::Lossless(self.expert_plan(entry)?)
        };
        Ok(CheckedScalarExpert {
            at: self.index.header.sections[4].offset + entry.body_offset,
            bytes: entry.body_bytes,
            layout,
        })
    }

    pub(super) fn eval_planned_scalar_expert(
        &mut self,
        plan: &CheckedScalarExpert,
        input: &[f32],
    ) -> Result<Vec<f32>> {
        let mut body = vec![0; plan.bytes as usize];
        self.read_exact_at(plan.at, &mut body)?;
        let (_, _, output) = match &plan.layout {
            ScalarLayout::Lossless(layout) => evaluate_body(layout, &body, input)?,
            ScalarLayout::Sk(layout) => layout.evaluate(&body, input)?,
        };
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_expert_codec_extremes_match_tagged_rules() {
        assert_eq!(e2m1(8).to_bits(), (-0.0f32).to_bits());
        assert_eq!(e2m1(15), -6.0);
        assert_eq!(e4m3(1), 1.0 / 512.0);
        assert_eq!(e4m3(0x38), 1.0);
        assert_eq!(e4m3(0x7e), 448.0);
        assert_eq!(e4m3(0xfe), -448.0);
        assert_eq!(e4m3(0x7f).to_bits(), 0);
        assert_eq!(e4m3(0xff).to_bits(), 0x80000000);
        assert_eq!(ue8m0(0).to_bits(), 0x00400000);
        assert_eq!(ue8m0(1).to_bits(), 0x00800000);
        assert_eq!(ue8m0(127), 1.0);
        assert_eq!(ue8m0(254).to_bits(), 0x7f000000);
        assert_eq!(ue8m0(255).to_bits(), 0);
    }

    #[test]
    fn checked_matrix_plan_bounds_geometry_before_access() {
        for codec in [Codec::Sf4, Codec::Mx8] {
            let planner =
                |start, limit, rows, columns| MatrixSpan::new(codec, start, limit, rows, columns);
            assert!(planner(0, 32, 0, 32).is_err());
            assert!(planner(0, 32, 1, 31).is_err());
            assert!(planner(0, u64::MAX, 1, 2 * MAX_FP32_WINDOW_ELEMENTS as u64).is_err());
            assert!(planner(0, u64::MAX, u64::MAX, 32).is_err());
            assert!(planner(u64::MAX, u64::MAX, 1, 32).is_err());
            assert!(planner(16, 16, 1, 32).is_err());
            assert!(planner(16, 82, 2, 32).unwrap().row(2).is_err());
        }
        assert_eq!(
            MatrixSpan::new(Codec::Sf4, 16, 52, 2, 32)
                .unwrap()
                .row(1)
                .unwrap(),
            ((32, 16), (50, 2))
        );
        assert_eq!(
            MatrixSpan::new(Codec::Mx8, 16, 82, 2, 32)
                .unwrap()
                .row(1)
                .unwrap(),
            ((48, 32), (81, 1))
        );
    }
}

fn sf4_outer(bytes: &[u8; 8]) -> Result<f32> {
    let (a, b) = bytes.split_at(4);
    let numerator = f32::from_le_bytes(a.try_into().unwrap());
    let denominator = f32::from_le_bytes(b.try_into().unwrap());
    let ratio = numerator / denominator;
    if !numerator.is_finite()
        || numerator < 0.0
        || !denominator.is_finite()
        || denominator <= 0.0
        || !ratio.is_finite()
    {
        return Err(invalid("invalid SF4 outer scale pair"));
    }
    Ok(ratio)
}

fn matrix_dot(
    codec: Codec,
    body: &[u8],
    plan: MatrixSpan,
    outer: f32,
    x: &[f32],
) -> Result<Vec<f32>> {
    let mut output = Vec::with_capacity(plan.rows as usize);
    for row in 0..plan.rows {
        let ((p, pn), (s, sn)) = plan.row(row)?;
        let (p, s) = (p as usize, s as usize);
        let y = dot_row(codec, &body[p..p + pn], &body[s..s + sn], outer, x);
        if !y.is_finite() {
            return Err(invalid("non-finite native scalar expert dot"));
        }
        output.push(y);
    }
    Ok(output)
}

pub(super) type ScalarExpertPhases = (Vec<f32>, Vec<f32>, Vec<f32>);

fn evaluate_body(plan: &ExpertPlan, body: &[u8], input: &[f32]) -> Result<ScalarExpertPhases> {
    let (gu_outer, dn_outer) = if matches!(plan.codec, Codec::Sf4) {
        (
            sf4_outer(body[..8].try_into().unwrap())?,
            sf4_outer(body[8..16].try_into().unwrap())?,
        )
    } else {
        (1.0, 1.0)
    };
    let gate_up = matrix_dot(plan.codec, body, plan.gate_up, gu_outer, input)?;
    let activation = situ(&gate_up);
    let output = matrix_dot(plan.codec, body, plan.down, dn_outer, &activation)?;
    Ok((gate_up, activation, output))
}

pub(super) fn situ(gate_up: &[f32]) -> Vec<f32> {
    gate_up
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[g, u]| {
            let sig = 1.0 / (1.0 + (-g).exp());
            (4.0 * (g / 4.0).tanh() * sig) * (25.0 * (u / 25.0).tanh())
        })
        .collect()
}

fn dot_row(codec: Codec, p: &[u8], sc: &[u8], outer: f32, x: &[f32]) -> f32 {
    let mut total = 0.0f32;
    match codec {
        Codec::Sf4 => {
            for ((block, &s), xb) in p
                .as_chunks::<8>()
                .0
                .iter()
                .zip(sc)
                .zip(x.as_chunks::<16>().0)
            {
                let mut subtotal = 0.0;
                for (j, &b) in block.iter().enumerate() {
                    subtotal += e2m1(b & 15) * xb[j * 2] + e2m1(b >> 4) * xb[j * 2 + 1];
                }
                total += subtotal * (e4m3(s) * outer);
            }
        }
        Codec::Mx8 => {
            for ((block, &s), xb) in p
                .as_chunks::<32>()
                .0
                .iter()
                .zip(sc)
                .zip(x.as_chunks::<32>().0)
            {
                let mut a = [0.0f32; 4];
                for (b, x) in block.as_chunks::<4>().0.iter().zip(xb.as_chunks::<4>().0) {
                    for lane in 0..4 {
                        a[lane] += e4m3(b[lane]) * x[lane];
                    }
                }
                total += ((a[0] + a[1]) + (a[2] + a[3])) * ue8m0(s);
            }
        }
    }
    total
}

#[cfg(test)]
mod controlled_provider_phases {
    use super::*;
    use std::{fs, path::Path};

    #[test]
    #[ignore = "requires exact SQv2-20 complete scalar controlled expert references"]
    fn exact_native_scalar_expert_phases_match_tagged_cpu() {
        let dir = std::env::var("INKLING_NATIVE_FULL_EXPERT").unwrap();
        let dir = Path::new(&dir).join("sq20");
        let carrier = fs::read_to_string(dir.join("bits.tsv")).unwrap();
        let mut cases = 0;
        for line in carrier.lines() {
            let x: Vec<_> = line.split('\t').collect();
            assert_eq!(x.len(), 6 + 2 * (2304 + 1152 + 2304));
            let (layer, id, code, at, n, down) = (
                x[0],
                x[1],
                x[2],
                x[3],
                x[4].parse::<u64>().unwrap(),
                x[5].parse::<u64>().unwrap(),
            );
            let data = fs::read(dir.join(format!("{at}.bin"))).unwrap();
            assert_eq!(data.len() as u64, n);
            let codec = if code == "15" {
                Codec::Sf4
            } else {
                assert_eq!(code, "16");
                Codec::Mx8
            };
            let head = if matches!(codec, Codec::Sf4) { 16 } else { 0 };
            let gu = MatrixSpan::new(codec, head, down, 2304, 2304).unwrap();
            let dn = MatrixSpan::new(codec, down, n, 2304, 1152).unwrap();
            let plan = ExpertPlan {
                codec,
                body_at: at.parse().unwrap(),
                gate_up: gu,
                down: dn,
            };
            let mut expected = x[6..].iter().map(|b| f32::from_bits(b.parse().unwrap()));
            for variant in [0, 1] {
                let input: Vec<_> = (0..2304)
                    .map(|i| {
                        let x = (i * if variant == 0 { 17 } else { 97 }
                            + if variant == 0 { 3 } else { 19 })
                            % 251;
                        (x - 125) as f32
                            * if variant == 0 {
                                1.0 / 256.0
                            } else {
                                1.0 / 512.0
                            }
                    })
                    .collect();
                let (gate_up, activation, output) = evaluate_body(&plan, &data, &input).unwrap();
                for (label, vals) in [("gu", &gate_up), ("act", &activation), ("down", &output)] {
                    let mut diff = 0;
                    let mut max = 0.0f32;
                    for (a, b) in vals.iter().zip(expected.by_ref().take(vals.len())) {
                        diff += usize::from(a.to_bits() != b.to_bits());
                        max = max.max((*a - b).abs());
                    }
                    eprintln!(
                        "layer {layer} id {id} codec {code} variant {variant} phase {label}: diff {diff}/{} peak {max:.9e}",
                        vals.len()
                    );
                    assert_eq!(diff, 0, "full real expert reference mismatch");
                }
                cases += 1;
            }
            assert!(expected.next().is_none());
        }
        assert_eq!(cases, 4);
    }
}
