//! One bounded scalar native Inkling FP16 K/V stream, independent of the graph.

use std::collections::BTreeMap;

use half::f16;

use crate::Result;

use super::attention_projection::KV;
use super::invalid;

const PAGE: u32 = 64;
const WINDOW: u32 = 1024;
const MAX_POSITIONS: u32 = 1_048_576;
const PAGE_ELEMENTS: usize = PAGE as usize * KV;

/// Native default FP16 cache addressing modes for one visit stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeScalarKvMode {
    /// Position modulo 1,024 with a sliding readable interval.
    Local,
    /// Full absolute positions within the caller's declared context bound.
    Global,
}

struct Page {
    key: Vec<u16>,
    value: Vec<u16>,
}

impl Page {
    fn empty() -> Self {
        Self {
            key: vec![0; PAGE_ELEMENTS],
            value: vec![0; PAGE_ELEMENTS],
        }
    }
}

/// Paged K/V storage for one native scalar Inkling visit stream. It accepts
/// consecutive appends from position zero and allocates 64-token pages on
/// demand. This cut implements the tagged CPU FP16 storage path only.
pub struct NativeScalarFp16Kv {
    mode: NativeScalarKvMode,
    limit: u32,
    next: u32,
    pages: BTreeMap<u32, Page>,
}

impl NativeScalarFp16Kv {
    /// Create an empty cache for up to the requested number of positions,
    /// capped at the declared Inkling-2-Mini model envelope of 1,048,576.
    /// A local cache retains at most 1,024 of its accepted positions.
    pub fn new(mode: NativeScalarKvMode, max_positions: u32) -> Result<Self> {
        if !(1..=MAX_POSITIONS).contains(&max_positions) {
            return Err(invalid(
                "native FP16 cache position limit outside the model envelope",
            ));
        }
        Ok(Self {
            mode,
            limit: max_positions,
            next: 0,
            pages: BTreeMap::new(),
        })
    }

    /// Addressing mode used to select visible positions.
    pub fn mode(&self) -> NativeScalarKvMode {
        self.mode
    }

    /// The next logical position, even if the context limit was reached.
    pub fn next_position(&self) -> u32 {
        self.next
    }

    /// Absolute positions whose data is accepted and still readable.
    pub fn readable_positions(&self) -> std::ops::Range<u32> {
        let start = if self.mode == NativeScalarKvMode::Local {
            self.next.saturating_sub(WINDOW)
        } else {
            0
        };
        start..self.next
    }

    /// Append one prepared K/V position. Both vectors are validated and rounded
    /// before any page or cursor changes. Finite inputs that round to an
    /// infinity are rejected. No caller can read a prior occupant of a local
    /// ring slot by supplying its expired absolute position.
    pub fn append(&mut self, key: &[f32], value: &[f32]) -> Result<u32> {
        if self.next == self.limit {
            return Err(invalid("native FP16 cache context exhausted"));
        }
        let k = encode(key)?;
        let v = encode(value)?;
        let pos = self.next;
        let (page, offset) = self.address(pos);
        let dst = self.pages.entry(page).or_insert_with(Page::empty);
        dst.key[offset..offset + KV].copy_from_slice(&k);
        dst.value[offset..offset + KV].copy_from_slice(&v);
        self.next += 1;
        Ok(pos)
    }

    /// CPU FP16 storage bits for the requested visible absolute position.
    pub fn stored_bits(&self, position: u32) -> Result<(&[u16], &[u16])> {
        if !self.readable_positions().contains(&position) {
            return Err(invalid("native FP16 cache position is not readable"));
        }
        let (page, offset) = self.address(position);
        let src = self
            .pages
            .get(&page)
            .ok_or_else(|| invalid("missing native FP16 cache page"))?;
        Ok((
            &src.key[offset..offset + KV],
            &src.value[offset..offset + KV],
        ))
    }

    /// Widen the stored FP16 K and V row to the original CPU load format.
    pub fn load(&self, position: u32) -> Result<[Vec<f32>; 2]> {
        let (k, v) = self.stored_bits(position)?;
        Ok([k, v].map(|row| {
            row.iter()
                .map(|&bits| f16::from_bits(bits).to_f32())
                .collect()
        }))
    }

    fn address(&self, position: u32) -> (u32, usize) {
        let row = if self.mode == NativeScalarKvMode::Local {
            position % WINDOW
        } else {
            position
        };
        (row / PAGE, (row % PAGE) as usize * KV)
    }
}

fn encode(row: &[f32]) -> Result<[u16; KV]> {
    if row.len() != KV || row.iter().any(|x| !x.is_finite()) {
        return Err(invalid(
            "native FP16 cache needs finite 1,024-lane K and V rows",
        ));
    }
    let mut bits = [0; KV];
    for (out, &x) in bits.iter_mut().zip(row) {
        let h = tagged_fp16(x);
        if h & 0x7c00 == 0x7c00 {
            return Err(invalid(
                "native FP16 cache value is non-finite after rounding",
            ));
        }
        *out = h;
    }
    Ok(bits)
}

// Match ink_batch.h's tagged CPU storage narrowing, including its halfway
// rule and bitwise carry. Do not substitute a generic ties-even conversion.
fn tagged_fp16(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = bits & 0x7f_ffff;
    if exponent < -10 {
        return sign;
    }
    if exponent <= 0 {
        let shift = 14 - exponent;
        return sign | (((mantissa | 0x80_0000) + (1 << (shift - 1))) >> shift) as u16;
    }
    if exponent >= 31 {
        return sign | 0x7c00;
    }
    sign | ((exponent as u16) << 10) | ((mantissa + 0x1000) >> 13) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_rows_and_full_context_do_not_mutate_cache() {
        assert!(NativeScalarFp16Kv::new(NativeScalarKvMode::Global, 0).is_err());
        assert!(NativeScalarFp16Kv::new(NativeScalarKvMode::Local, MAX_POSITIONS + 1).is_err());
        let mut cache = NativeScalarFp16Kv::new(NativeScalarKvMode::Local, 1).unwrap();
        assert!(cache.load(0).is_err());
        assert!(cache.append(&[0.0; KV], &[0.0; 1]).is_err());
        assert!(cache.append(&[0.0; KV], &[f32::NAN; KV]).is_err());
        assert!(cache.append(&[0.0; KV], &[f32::MAX; KV]).is_err());
        assert_eq!(cache.next_position(), 0);
        assert!(cache.pages.is_empty());
        assert_eq!(cache.append(&[1.0; KV], &[-0.0; KV]).unwrap(), 0);
        let old = cache.load(0).unwrap();
        assert!(cache.append(&[2.0; KV], &[3.0; KV]).is_err());
        assert_eq!(cache.next_position(), 1);
        assert_eq!(cache.load(0).unwrap(), old);
        assert_eq!(cache.stored_bits(0).unwrap().1[0], 0x8000);
    }
}
