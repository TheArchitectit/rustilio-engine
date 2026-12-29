// spec: product-efficiency-07, product-efficiency-08, product-efficiency-12
//! Integration tests for PT-0012 separated expert-bank vs row-table policies,
//! shared-cache accounting, and Qwen4 / Flash-Next tall-table geometries.

use rustilio_engine::residency::gather::{
    GatherError, GatherMode, InitialCacheState, RowGatherer, reference_read_rows,
};
use rustilio_engine::residency::policy::{
    ExpertBankPolicy, ExpertSubtensor, FLASH_NEXT_Q4_1_FULL_BYTES, FLASH_NEXT_Q5_1_FULL_BYTES,
    PolicyError, QWEN4_PLE_BYTES, QWEN4_PLE_ROW_BYTES, QWEN4_PLE_ROWS,
    RATIFIED_GPU_PLUS_RAM_ENVELOPE_BYTES, RowTablePolicy, SharedPolicyCache, SplitPlacementPlan,
    check_full_plan_envelope, flash_next_q4_1_descriptor, flash_next_q5_1_descriptor,
    qwen4_ple_descriptor,
};
use std::io::{self, Read, Seek, SeekFrom};

struct SparseTallSource {
    len: u64,
    pos: u64,
    bytes_read: u64,
}

impl SparseTallSource {
    fn new(len: u64) -> Self {
        Self {
            len,
            pos: 0,
            bytes_read: 0,
        }
    }

    fn byte_at(offset: u64) -> u8 {
        let mixed = offset
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(0x517C_C1B7_2722_0A95);
        ((mixed >> 32) ^ mixed) as u8
    }
}

impl Read for SparseTallSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.len {
            return Ok(0);
        }
        let avail = (self.len - self.pos).min(buf.len() as u64) as usize;
        for (i, slot) in buf[..avail].iter_mut().enumerate() {
            *slot = Self::byte_at(self.pos + i as u64);
        }
        self.pos += avail as u64;
        self.bytes_read += avail as u64;
        Ok(avail)
    }
}

impl Seek for SparseTallSource {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let next = match from {
            SeekFrom::Start(off) => off as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
            SeekFrom::End(d) => self.len as i128 + d as i128,
        };
        if next < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "negative seek"));
        }
        self.pos = u64::try_from(next).unwrap_or(u64::MAX);
        Ok(self.pos)
    }
}

#[test]
fn expert_bank_and_row_table_policies_stay_independent_with_shared_cache_counters() {
    let row_pol = RowTablePolicy {
        page_bytes: 4096,
        coalescing_window_bytes: 8192,
        working_set_budget_bytes: 32 * 1024,
        read_ahead_bytes: 0,
        allow_whole_table_promotion: false,
    };
    let exp_pol = ExpertBankPolicy::new(64 * 1024, 128 * 1024);

    assert_eq!(
        SplitPlacementPlan::new(None, Some(exp_pol), 64 * 1024),
        Err(PolicyError::MissingRowTablePolicy)
    );
    assert_eq!(
        SplitPlacementPlan::new(Some(row_pol), None, 64 * 1024),
        Err(PolicyError::MissingExpertBankPolicy)
    );

    let mut plan = SplitPlacementPlan::new(Some(row_pol), Some(exp_pol), 24 * 1024).unwrap();
    plan.set_row_coalescing_window(16 * 1024).unwrap();
    assert_eq!(plan.expert_policy(), exp_pol);
    let row_after = plan.row_policy();
    plan.set_expert_read_ahead(128 * 1024);
    assert_eq!(plan.row_policy(), row_after);
    assert_eq!(
        plan.expert_policy().accounting_unit,
        "per_expert_packed_subtensor"
    );

    let mut shared = SharedPolicyCache::new(plan);
    let qwen4_experts: Vec<ExpertSubtensor> = [3u32, 17, 42, 88, 101, 144, 200, 255]
        .iter()
        .enumerate()
        .map(|(i, &id)| ExpertSubtensor {
            layer: 1,
            expert_id: id,
            offset: 1_000_000 + (i as u64) * 2048,
            nbytes: 2048,
        })
        .collect();
    let e_trace = shared.record_expert_route(1, &qwen4_experts);
    assert_eq!(e_trace.selected_expert_ids.len(), 8);
    assert_eq!(e_trace.packed_ranges.len(), 8);
    assert_eq!((e_trace.hits, e_trace.misses), (0, 8));

    let (r_hits, r_misses, ev_experts) = shared.record_row_pages(&[0, 4096, 8192, 12288]);
    assert_eq!((r_hits, r_misses), (0, 4));
    assert!(ev_experts > 0);
    assert_eq!(shared.expert_evictions_by_rows, ev_experts);

    let flash_experts: Vec<ExpertSubtensor> = (0..10u32)
        .map(|k| ExpertSubtensor {
            layer: 4,
            expert_id: k * 50,
            offset: 5_000_000 + u64::from(k) * 4096,
            nbytes: 4096,
        })
        .collect();
    let f_trace = shared.record_expert_route(4, &flash_experts);
    assert_eq!(f_trace.selected_expert_ids.len(), 10);
    assert!(f_trace.shared_cache_evictions > 0);

    let ds_experts: Vec<ExpertSubtensor> = (0..6u32)
        .map(|k| ExpertSubtensor {
            layer: 7,
            expert_id: k * 60,
            offset: 9_000_000 + u64::from(k) * 2048,
            nbytes: 2048,
        })
        .collect();
    let d_trace = shared.record_expert_route(7, &ds_experts);
    assert_eq!(d_trace.selected_expert_ids.len(), 6);
}

#[test]
fn qwen4_and_flash_next_tall_table_geometries_never_promote_whole_table() {
    let q4 = qwen4_ple_descriptor(425_598_976).unwrap();
    assert_eq!(q4.nbytes, QWEN4_PLE_BYTES);
    assert_eq!(q4.row_bytes, QWEN4_PLE_ROW_BYTES);
    assert_eq!(q4.rows, QWEN4_PLE_ROWS);

    let mode = GatherMode::BoundedPageWindow {
        page_bytes: 4096,
        window_bytes: 64 * 1024,
        read_ahead_bytes: 0,
        allow_split: false,
    };
    let mut g_q4 = RowGatherer::new(q4.clone(), mode).unwrap();
    assert!(matches!(
        g_q4.check_no_whole_promotion(),
        Err(GatherError::WholeTablePromotionForbidden { .. })
    ));
    let mut src_q4 = SparseTallSource::new(q4.backing_bytes);
    let q4_ids = [0u64, 46, 10_000_019, QWEN4_PLE_ROWS - 1];
    let (q4_rows, q4_trace) = g_q4
        .gather(
            "qwen4-ple-geometry",
            &mut src_q4,
            &q4_ids,
            InitialCacheState::Cold,
            true,
        )
        .unwrap();
    let q4_ref =
        reference_read_rows(&q4, &mut SparseTallSource::new(q4.backing_bytes), &q4_ids).unwrap();
    assert_eq!(q4_rows, q4_ref);
    assert!(!q4_trace.whole_table_promoted);
    assert!(g_q4.resident_bytes() <= 64 * 1024);
    assert!(src_q4.bytes_read <= 32 * 1024);

    for (desc, full_bytes, label) in [
        (
            flash_next_q5_1_descriptor().unwrap(),
            FLASH_NEXT_Q5_1_FULL_BYTES,
            "flash-next-q5_1",
        ),
        (
            flash_next_q4_1_descriptor().unwrap(),
            FLASH_NEXT_Q4_1_FULL_BYTES,
            "flash-next-q4_1",
        ),
    ] {
        assert!(matches!(
            check_full_plan_envelope(label, full_bytes, RATIFIED_GPU_PLUS_RAM_ENVELOPE_BYTES),
            Err(PolicyError::FullPlanRejected { .. })
        ));
        let mut g = RowGatherer::new(desc.clone(), mode).unwrap();
        let mut src = SparseTallSource::new(desc.backing_bytes);
        let ids = [0u64, 4096, desc.rows - 1];
        let (rows, trace) = g
            .gather(label, &mut src, &ids, InitialCacheState::Cold, true)
            .unwrap();
        let ref_rows =
            reference_read_rows(&desc, &mut SparseTallSource::new(desc.backing_bytes), &ids)
                .unwrap();
        assert_eq!(rows, ref_rows);
        assert!(!trace.whole_table_promoted);
        assert!(g.resident_bytes() <= 64 * 1024);
        assert!(src.bytes_read <= 24 * 1024);
    }
}
