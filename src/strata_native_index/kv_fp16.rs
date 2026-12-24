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
const PAGE_PAYLOAD: usize = 2 * PAGE_ELEMENTS * size_of::<u16>();

pub(super) fn reserved_local_payload_bytes(max_positions: u32) -> Result<usize> {
    if !(1..=MAX_POSITIONS).contains(&max_positions) {
        return Err(invalid(
            "native FP16 cache position limit outside the model envelope",
        ));
    }
    Ok(max_positions.min(WINDOW).div_ceil(PAGE) as usize * PAGE_PAYLOAD)
}

pub(super) fn staged_global_payload_bytes(max_positions: u32) -> Result<u64> {
    if !(1..=MAX_POSITIONS).contains(&max_positions) {
        return Err(invalid(
            "native FP16 cache position limit outside the model envelope",
        ));
    }
    Ok(u64::from(max_positions.div_ceil(PAGE)) * PAGE_PAYLOAD as u64)
}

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

    fn try_empty() -> Result<Self> {
        fn band() -> Result<Vec<u16>> {
            let mut data = Vec::new();
            data.try_reserve_exact(PAGE_ELEMENTS)
                .map_err(|_| invalid("unable to reserve native FP16 cache page payload"))?;
            data.resize(PAGE_ELEMENTS, 0);
            Ok(data)
        }
        Ok(Self {
            key: band()?,
            value: band()?,
        })
    }
}

enum Pages {
    Sparse(BTreeMap<u32, Page>),
    ReservedLocal(Vec<Page>),
    StagedGlobal(Vec<Option<Page>>),
}

/// Paged K/V storage for one native scalar Inkling visit stream. It accepts
/// consecutive appends from position zero. The default constructor allocates
/// 64-token pages on demand; the opt-in local constructor reserves them up
/// front. The opt-in staged global constructor reserves a bounded page table
/// and puts any missing page into the draft during prepare. This implements
/// the tagged scalar CPU FP16 storage path only.
pub struct NativeScalarFp16Kv {
    mode: NativeScalarKvMode,
    limit: u32,
    next: u32,
    pages: Pages,
}

/// One validated encoded K/V row which is visible only through its staged
/// view. Dropping this value leaves the accepted cache and local ring intact.
pub struct NativeScalarFp16KvAppend<'a> {
    cache: &'a mut NativeScalarFp16Kv,
    key: [u16; KV],
    value: [u16; KV],
    pending_page: Option<Page>,
}

pub(super) trait NativeScalarKvView {
    fn mode(&self) -> NativeScalarKvMode;
    fn next_position(&self) -> u32;
    fn readable_positions(&self) -> std::ops::Range<u32>;
    fn load(&self, position: u32) -> Result<[Vec<f32>; 2]>;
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
            pages: Pages::Sparse(BTreeMap::new()),
        })
    }

    /// Construct a local stream with every potentially addressed ring page
    /// reserved up front. Its staged row commit never allocates a page.
    /// `max_payload_bytes` covers logical K/V page bytes rounded to whole
    /// pages; it is not a cap on metadata, allocator memory, or other weights
    /// and scratch. No payload is allocated if the declared cap is too small.
    pub fn with_reserved_local_payload(
        max_positions: u32,
        max_payload_bytes: usize,
    ) -> Result<Self> {
        let mut cache = Self::new(NativeScalarKvMode::Local, max_positions)?;
        let bytes = reserved_local_payload_bytes(max_positions)?;
        let count = bytes / PAGE_PAYLOAD;
        if bytes > max_payload_bytes {
            return Err(invalid(
                "native FP16 local page payload exceeds declared budget",
            ));
        }
        let mut pages = Vec::new();
        pages
            .try_reserve_exact(count)
            .map_err(|_| invalid("unable to reserve native FP16 local page table"))?;
        for _ in 0..count {
            pages.push(Page::try_empty()?);
        }
        cache.pages = Pages::ReservedLocal(pages);
        Ok(cache)
    }

    /// Reserve an absolute-position page table for a global stream. The cap
    /// covers logical K/V page payload for the declared context, not metadata,
    /// allocator overhead, weights or scratch. No page payload is allocated by
    /// this constructor. Preparing a first row for a page allocates its two
    /// buffers privately; publication of a validated row never allocates.
    pub fn with_staged_global_payload(max_positions: u32, max_payload_bytes: u64) -> Result<Self> {
        let mut cache = Self::new(NativeScalarKvMode::Global, max_positions)?;
        let count = max_positions.div_ceil(PAGE);
        let logical = staged_global_payload_bytes(max_positions)?;
        if logical > max_payload_bytes {
            return Err(invalid(
                "native FP16 global page payload exceeds declared budget",
            ));
        }
        let count = count as usize;
        let mut pages = Vec::new();
        pages
            .try_reserve_exact(count)
            .map_err(|_| invalid("unable to reserve native FP16 global page table"))?;
        pages.resize_with(count, || None);
        cache.pages = Pages::StagedGlobal(pages);
        Ok(cache)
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
        visible(self.mode, self.next)
    }

    /// Append one prepared K/V position. Both vectors are validated and rounded
    /// before any page or cursor changes. Finite inputs that round to an
    /// infinity are rejected. No caller can read a prior occupant of a local
    /// ring slot by supplying its expired absolute position.
    pub fn append(&mut self, key: &[f32], value: &[f32]) -> Result<u32> {
        Ok(self.prepare_append(key, value)?.commit())
    }

    /// Encode a new row without changing accepted pages. For opted-in staged
    /// global storage a missing page is allocated privately into this draft.
    /// The draft has the same visible range as the row would have on commit.
    pub fn prepare_append(
        &mut self,
        key: &[f32],
        value: &[f32],
    ) -> Result<NativeScalarFp16KvAppend<'_>> {
        if self.next == self.limit {
            return Err(invalid("native FP16 cache context exhausted"));
        }
        let key = encode(key)?;
        let value = encode(value)?;
        let (page, _) = self.address(self.next);
        let pending_page = match &self.pages {
            Pages::StagedGlobal(pages) if pages[page as usize].is_none() => {
                Some(Page::try_empty()?)
            }
            _ => None,
        };
        Ok(NativeScalarFp16KvAppend {
            cache: self,
            key,
            value,
            pending_page,
        })
    }

    /// CPU FP16 storage bits for the requested visible absolute position.
    pub fn stored_bits(&self, position: u32) -> Result<(&[u16], &[u16])> {
        if !self.readable_positions().contains(&position) {
            return Err(invalid("native FP16 cache position is not readable"));
        }
        let (page, offset) = self.address(position);
        let src = match &self.pages {
            Pages::Sparse(pages) => pages.get(&page),
            Pages::ReservedLocal(pages) => pages.get(page as usize),
            Pages::StagedGlobal(pages) => pages.get(page as usize).and_then(Option::as_ref),
        }
        .ok_or_else(|| invalid("missing native FP16 cache page"))?;
        Ok((
            &src.key[offset..offset + KV],
            &src.value[offset..offset + KV],
        ))
    }

    /// Widen the stored FP16 K and V row to the original CPU load format.
    pub fn load(&self, position: u32) -> Result<[Vec<f32>; 2]> {
        let (k, v) = self.stored_bits(position)?;
        Ok([widen(k), widen(v)])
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

impl NativeScalarFp16KvAppend<'_> {
    /// Absolute position of this pending row.
    pub fn position(&self) -> u32 {
        self.cache.next
    }

    /// The visible range if this row were accepted, including previewed local
    /// eviction. The accepted cache is unchanged while the preview is borrowed.
    pub fn readable_positions(&self) -> std::ops::Range<u32> {
        visible(self.cache.mode, self.position() + 1)
    }

    pub fn stored_bits(&self, position: u32) -> Result<(&[u16], &[u16])> {
        if !self.readable_positions().contains(&position) {
            return Err(invalid("native FP16 staged cache position is not readable"));
        }
        if position == self.position() {
            return Ok((&self.key, &self.value));
        }
        self.cache.stored_bits(position)
    }

    /// Publish the validated row to its page and advance the accepted cursor.
    pub fn commit(self) -> u32 {
        let pos = self.position();
        let (page, offset) = self.cache.address(pos);
        let dst = match &mut self.cache.pages {
            Pages::Sparse(pages) => pages.entry(page).or_insert_with(Page::empty),
            Pages::ReservedLocal(pages) => &mut pages[page as usize],
            Pages::StagedGlobal(pages) => {
                let slot = &mut pages[page as usize];
                if let Some(prepared) = self.pending_page {
                    debug_assert!(slot.is_none());
                    *slot = Some(prepared);
                }
                slot.as_mut().expect("checked global page in prepare")
            }
        };
        dst.key[offset..offset + KV].copy_from_slice(&self.key);
        dst.value[offset..offset + KV].copy_from_slice(&self.value);
        self.cache.next += 1;
        pos
    }
}

impl NativeScalarKvView for NativeScalarFp16Kv {
    fn mode(&self) -> NativeScalarKvMode {
        self.mode()
    }
    fn next_position(&self) -> u32 {
        self.next_position()
    }
    fn readable_positions(&self) -> std::ops::Range<u32> {
        self.readable_positions()
    }
    fn load(&self, position: u32) -> Result<[Vec<f32>; 2]> {
        self.load(position)
    }
}

impl NativeScalarKvView for NativeScalarFp16KvAppend<'_> {
    fn mode(&self) -> NativeScalarKvMode {
        self.cache.mode
    }
    fn next_position(&self) -> u32 {
        self.position() + 1
    }
    fn readable_positions(&self) -> std::ops::Range<u32> {
        self.readable_positions()
    }
    fn load(&self, position: u32) -> Result<[Vec<f32>; 2]> {
        let (k, v) = self.stored_bits(position)?;
        Ok([widen(k), widen(v)])
    }
}

fn visible(mode: NativeScalarKvMode, next: u32) -> std::ops::Range<u32> {
    let start = if mode == NativeScalarKvMode::Local {
        next.saturating_sub(WINDOW)
    } else {
        0
    };
    start..next
}

fn widen(bits: &[u16]) -> Vec<f32> {
    bits.iter().map(|&x| f16::from_bits(x).to_f32()).collect()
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
    fn staged_cache_preview_rolls_back_page_birth_and_local_wrap() {
        let mut global = NativeScalarFp16Kv::new(NativeScalarKvMode::Global, 2).unwrap();
        {
            let stage = global.prepare_append(&[1.0; KV], &[-0.0; KV]).unwrap();
            assert_eq!(stage.position(), 0);
            assert_eq!(stage.readable_positions(), 0..1);
            assert_eq!(stage.stored_bits(0).unwrap().1[0], 0x8000);
        }
        assert_eq!(global.next_position(), 0);
        assert!(matches!(&global.pages, Pages::Sparse(pages) if pages.is_empty()));
        let mut local = NativeScalarFp16Kv::new(NativeScalarKvMode::Local, 1026).unwrap();
        for pos in 0..1024 {
            local.append(&[pos as f32; KV], &[-0.0; KV]).unwrap();
        }
        {
            let stage = local.prepare_append(&[1024.0; KV], &[3.0; KV]).unwrap();
            assert_eq!(stage.readable_positions(), 1..1025);
            assert!(stage.stored_bits(0).is_err());
            assert_eq!(stage.stored_bits(1).unwrap().0[0], tagged_fp16(1.0));
            assert_eq!(stage.stored_bits(1024).unwrap().0[0], tagged_fp16(1024.0));
            assert!(stage.stored_bits(1025).is_err());
        }
        assert_eq!(local.readable_positions(), 0..1024);
        assert_eq!(local.stored_bits(0).unwrap().1[0], 0x8000);
        assert_eq!(
            local
                .prepare_append(&[1024.0; KV], &[3.0; KV])
                .unwrap()
                .commit(),
            1024
        );
        assert_eq!(local.readable_positions(), 1..1025);
        assert_eq!(local.stored_bits(1024).unwrap().1[0], tagged_fp16(3.0));
    }

    #[test]
    fn reserved_local_enforces_rounded_payload_limit_before_visibility() {
        assert!(NativeScalarFp16Kv::with_reserved_local_payload(0, usize::MAX).is_err());
        assert!(
            NativeScalarFp16Kv::with_reserved_local_payload(MAX_POSITIONS + 1, usize::MAX).is_err()
        );
        assert!(
            NativeScalarFp16Kv::with_reserved_local_payload(PAGE + 1, 2 * PAGE_PAYLOAD - 1)
                .is_err()
        );
        let mut fixed =
            NativeScalarFp16Kv::with_reserved_local_payload(PAGE + 1, 2 * PAGE_PAYLOAD).unwrap();
        let Pages::ReservedLocal(pages) = &fixed.pages else {
            panic!("expected reserved local pages");
        };
        assert_eq!(pages.len(), 2);
        assert!(fixed.stored_bits(0).is_err());
        for i in 0..PAGE {
            assert_eq!(fixed.append(&[i as f32; KV], &[-0.0; KV]).unwrap(), i);
        }
        {
            let abandoned = fixed.prepare_append(&[64.0; KV], &[1.0; KV]).unwrap();
            assert_eq!(abandoned.position(), PAGE);
            assert_eq!(abandoned.stored_bits(PAGE).unwrap().1[0], tagged_fp16(1.0));
        }
        assert_eq!(fixed.next_position(), PAGE);
        assert!(fixed.stored_bits(PAGE).is_err());
        assert_eq!(fixed.append(&[64.0; KV], &[2.0; KV]).unwrap(), PAGE);
        assert_eq!(fixed.stored_bits(PAGE).unwrap().1[0], tagged_fp16(2.0));
        assert!(fixed.append(&[64.0; KV], &[2.0; KV]).is_err());
        assert_eq!(fixed.next_position(), PAGE + 1);
    }

    #[test]
    fn reserved_local_reuses_pages_through_wrap_and_matches_sparse_bits() {
        let max = WINDOW + 2;
        let payload = (WINDOW / PAGE) as usize * PAGE_PAYLOAD;
        let mut fixed = NativeScalarFp16Kv::with_reserved_local_payload(max, payload).unwrap();
        let mut sparse = NativeScalarFp16Kv::new(NativeScalarKvMode::Local, max).unwrap();
        fn pointers(cache: &NativeScalarFp16Kv) -> Vec<(*const u16, *const u16)> {
            let Pages::ReservedLocal(pages) = &cache.pages else {
                panic!("expected reserved local pages");
            };
            pages
                .iter()
                .map(|p| (p.key.as_ptr(), p.value.as_ptr()))
                .collect()
        }
        let original = pointers(&fixed);
        assert_eq!(original.len(), (WINDOW / PAGE) as usize);
        for pos in 0..max {
            if pos == WINDOW {
                {
                    let pending = fixed.prepare_append(&[777.0; KV], &[-7.0; KV]).unwrap();
                    assert_eq!(pending.readable_positions(), 1..WINDOW + 1);
                    assert!(pending.stored_bits(0).is_err());
                    assert_eq!(pending.stored_bits(pos).unwrap().0[0], tagged_fp16(777.0));
                }
                assert_eq!(fixed.readable_positions(), 0..WINDOW);
                assert_eq!(fixed.stored_bits(0).unwrap().1[0], tagged_fp16(0.25));
            }
            let key = [pos as f32 / 7.0; KV];
            let value = [0.25 - pos as f32 / 11.0; KV];
            assert_eq!(fixed.append(&key, &value).unwrap(), pos);
            assert_eq!(sparse.append(&key, &value).unwrap(), pos);
            assert_eq!(fixed.readable_positions(), sparse.readable_positions());
            assert_eq!(
                fixed.stored_bits(pos).unwrap(),
                sparse.stored_bits(pos).unwrap()
            );
        }
        assert_eq!(pointers(&fixed), original);
        for pos in fixed.readable_positions() {
            assert_eq!(
                fixed.stored_bits(pos).unwrap(),
                sparse.stored_bits(pos).unwrap()
            );
        }
    }

    #[test]
    fn staged_global_page_payload_is_reserved_lazily_and_only_moved_on_commit() {
        let cap = 2 * PAGE_PAYLOAD as u64;
        assert!(NativeScalarFp16Kv::with_staged_global_payload(0, u64::MAX).is_err());
        assert!(
            NativeScalarFp16Kv::with_staged_global_payload(MAX_POSITIONS + 1, u64::MAX).is_err()
        );
        assert!(NativeScalarFp16Kv::with_staged_global_payload(PAGE + 1, cap - 1).is_err());
        let envelope =
            NativeScalarFp16Kv::with_staged_global_payload(MAX_POSITIONS, 1_u64 << 32).unwrap();
        let Pages::StagedGlobal(maximum) = &envelope.pages else {
            panic!("wrong storage mode");
        };
        assert_eq!(maximum.len() as u32, MAX_POSITIONS / PAGE);
        assert!(maximum.iter().all(Option::is_none));
        assert!(
            NativeScalarFp16Kv::with_staged_global_payload(MAX_POSITIONS, (1_u64 << 32) - 1)
                .is_err()
        );
        let mut cache = NativeScalarFp16Kv::with_staged_global_payload(PAGE + 1, cap).unwrap();
        assert_eq!(cache.mode(), NativeScalarKvMode::Global);
        assert!(cache.prepare_append(&[f32::NAN; KV], &[0.0; KV]).is_err());
        {
            let abandoned = cache.prepare_append(&[1.0; KV], &[-0.0; KV]).unwrap();
            assert!(abandoned.pending_page.is_some());
            assert_eq!(abandoned.stored_bits(0).unwrap().1[0], 0x8000);
        }
        assert!(
            matches!(&cache.pages, Pages::StagedGlobal(pages) if pages.iter().all(Option::is_none))
        );
        assert_eq!(cache.next_position(), 0);
        assert!(cache.stored_bits(0).is_err());
        let staged = cache.prepare_append(&[1.0; KV], &[-0.0; KV]).unwrap();
        let memory = staged.pending_page.as_ref().unwrap().key.as_ptr();
        assert_eq!(staged.commit(), 0);
        assert_eq!(cache.stored_bits(0).unwrap().0.as_ptr(), memory);
        for pos in 1..PAGE {
            let row = cache.prepare_append(&[pos as f32; KV], &[2.0; KV]).unwrap();
            assert!(row.pending_page.is_none());
            assert_eq!(row.commit(), pos);
        }
        {
            let abandoned = cache.prepare_append(&[3.0; KV], &[4.0; KV]).unwrap();
            assert!(abandoned.pending_page.is_some());
            assert_eq!(abandoned.position(), PAGE);
            assert_eq!(abandoned.stored_bits(0).unwrap().0.as_ptr(), memory);
        }
        assert_eq!(cache.next_position(), PAGE);
        assert!(cache.stored_bits(PAGE).is_err());
        assert!(matches!(&cache.pages, Pages::StagedGlobal(pages) if pages[1].is_none()));
        let row = cache.prepare_append(&[3.0; KV], &[4.0; KV]).unwrap();
        let last_memory = row.pending_page.as_ref().unwrap().key.as_ptr();
        assert_eq!(row.commit(), PAGE);
        assert_eq!(cache.stored_bits(PAGE).unwrap().0.as_ptr(), last_memory);
        assert_eq!(cache.readable_positions(), 0..PAGE + 1);
        assert!(cache.prepare_append(&[3.0; KV], &[4.0; KV]).is_err());
    }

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
        assert!(matches!(&cache.pages, Pages::Sparse(pages) if pages.is_empty()));
        assert_eq!(cache.append(&[1.0; KV], &[-0.0; KV]).unwrap(), 0);
        let old = cache.load(0).unwrap();
        assert!(cache.append(&[2.0; KV], &[3.0; KV]).is_err());
        assert_eq!(cache.next_position(), 1);
        assert_eq!(cache.load(0).unwrap(), old);
        assert_eq!(cache.stored_bits(0).unwrap().1[0], 0x8000);
    }
}
