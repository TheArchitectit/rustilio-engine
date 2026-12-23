//! Native Section 4 homogeneous SF4 and MX8 expert row reads only.

use std::io::{Read, Seek};

use super::{Kind, MAX_FP32_WINDOW_ELEMENTS, NativeTensorReader, invalid};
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
        let expert = self.index.experts[first..first + experts_per_layer]
            .iter()
            .find(|e| e.expert_id == expert_id)
            .ok_or_else(|| invalid("expert address missing from directory"))?;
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
        let (selected, outer_at) = match matrix {
            NativeExpertMatrix::GateUp => (gate_up, 0),
            NativeExpertMatrix::Down => (down, 8),
        };
        let ((packed_at, packed_n), (scales_at, scales_n)) = selected.row(row)?;
        // The index and matrix plan bound all relative requests to the complete
        // listed expert, which was itself contained in the checked Section 4.
        let body_at = self.index.header.sections[4].offset + expert.body_offset;
        let outer = if matches!(codec, Codec::Sf4) {
            let mut header = [0; 8];
            self.read_exact_at(body_at + outer_at, &mut header)?;
            let numerator = f32::from_le_bytes(header[..4].try_into().unwrap());
            let denominator = f32::from_le_bytes(header[4..].try_into().unwrap());
            let ratio = numerator / denominator;
            if !numerator.is_finite()
                || numerator < 0.0
                || !denominator.is_finite()
                || denominator <= 0.0
                || !ratio.is_finite()
            {
                return Err(invalid("invalid SF4 outer scale pair"));
            }
            ratio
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
