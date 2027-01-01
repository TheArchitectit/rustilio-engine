// spec: product-efficiency-04
//! The declared placement plan's device figures, derived from a tensor table
//! alone. The table this file pins is the pinned Qwen3.8 2B Q6_K artifact's own
//! class table (335 tensors, 1 595 361 536 tensor bytes), reproduced here so the
//! count rule runs with no device, no CUDA library and no artifact on disk; the
//! independent derivation of the figures is 0025c Sec. 2.
#![cfg(feature = "gguf")]

use rustilio_engine::gguf::Index;
use rustilio_engine::graph_state::admission::Tier;
use rustilio_engine::packed_decoder::{
    QWEN35_VOCAB, device_placement, device_weights_bytes, retainable_weights,
};

/// The base graph's block count: physical block 24 is the MTP block and is
/// never prepared.
const BASE_LAYERS: u32 = 24;

const Q6K: u32 = 14;
const F32: u32 = 0;

/// One tensor-table row: the header carries its name, shape and GGML type.
struct Entry {
    name: String,
    shape: Vec<u64>,
    kind: u32,
}

fn entry(name: impl Into<String>, shape: &[u64], kind: u32) -> Entry {
    Entry {
        name: name.into(),
        shape: shape.to_vec(),
        kind,
    }
}

/// A GGUF v3 header over `tensors` at the default 32-byte alignment, with each
/// real byte span in it: `Index::parse_prefix` rejects an index whose spans do
/// not fit the declared logical size, so the table is laid out sequentially on
/// the grid the header declares.
fn index_of(tensors: Vec<Entry>) -> Index {
    fn text(dst: &mut Vec<u8>, value: &str) {
        dst.extend_from_slice(&(value.len() as u64).to_le_bytes());
        dst.extend_from_slice(value.as_bytes());
    }
    fn row_bytes(shape: &[u64], kind: u32) -> u64 {
        let (per_block, block_bytes) = match kind {
            Q6K => (256, 210),
            _ => (1, 4),
        };
        let rows: u64 = shape[1..].iter().product::<u64>().max(1);
        (shape[0] / per_block) * block_bytes * rows
    }
    let mut offsets = Vec::with_capacity(tensors.len());
    let mut cursor = 0u64;
    for tensor in &tensors {
        offsets.push(cursor);
        cursor = cursor.div_ceil(32) * 32 + row_bytes(&tensor.shape, tensor.kind);
    }
    let mut out = b"GGUF\x03\0\0\0".to_vec();
    out.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    for (tensor, offset) in tensors.iter().zip(&offsets) {
        text(&mut out, &tensor.name);
        out.extend_from_slice(&(tensor.shape.len() as u32).to_le_bytes());
        for dim in &tensor.shape {
            out.extend_from_slice(&dim.to_le_bytes());
        }
        out.extend_from_slice(&tensor.kind.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
    }
    let data_offset = out.len().div_ceil(32) * 32;
    out.resize(data_offset, 0);
    Index::parse_prefix(&out, data_offset as u64 + cursor).expect("the pinned table parses")
}

/// The pinned artifact's class table, one entry per tensor: every base block's
/// projections and norms, physical block 24 with its MTP tensors, the terminal
/// norm and the tied head.
fn pinned_table() -> Vec<Entry> {
    let mut table = Vec::new();
    for layer in 0..BASE_LAYERS + 1 {
        let block = format!("blk.{layer}");
        table.push(entry(format!("{block}.attn_norm.weight"), &[2048], F32));
        table.push(entry(
            format!("{block}.post_attention_norm.weight"),
            &[2048],
            F32,
        ));
        table.push(entry(
            format!("{block}.ffn_gate.weight"),
            &[2048, 6144],
            Q6K,
        ));
        table.push(entry(format!("{block}.ffn_up.weight"), &[2048, 6144], Q6K));
        table.push(entry(
            format!("{block}.ffn_down.weight"),
            &[6144, 2048],
            Q6K,
        ));
        // A full-attention block: its own projections, no recurrent state. The
        // MTP block is one too, with its nextn tensors beside them; the decoder
        // never prepares it, which is the point BASE_LAYERS marks.
        if (layer + 1).is_multiple_of(4) || layer == BASE_LAYERS {
            table.push(entry(format!("{block}.attn_q.weight"), &[2048, 4096], Q6K));
            table.push(entry(format!("{block}.attn_k.weight"), &[2048, 512], Q6K));
            table.push(entry(format!("{block}.attn_v.weight"), &[2048, 512], Q6K));
            table.push(entry(
                format!("{block}.attn_output.weight"),
                &[2048, 2048],
                Q6K,
            ));
            table.push(entry(format!("{block}.attn_k_norm.weight"), &[256], F32));
            table.push(entry(format!("{block}.attn_q_norm.weight"), &[256], F32));
        } else {
            // A gated-delta block: one fused mixer projection and its scalars.
            table.push(entry(
                format!("{block}.attn_qkv.weight"),
                &[2048, 6144],
                Q6K,
            ));
            table.push(entry(
                format!("{block}.attn_gate.weight"),
                &[2048, 2048],
                Q6K,
            ));
            table.push(entry(format!("{block}.ssm_out.weight"), &[2048, 2048], Q6K));
            table.push(entry(format!("{block}.ssm_alpha.weight"), &[2048, 16], Q6K));
            table.push(entry(format!("{block}.ssm_beta.weight"), &[2048, 16], Q6K));
            table.push(entry(format!("{block}.ssm_conv1d.weight"), &[4, 6144], F32));
            table.push(entry(format!("{block}.ssm_norm.weight"), &[128], F32));
            table.push(entry(format!("{block}.ssm_a"), &[16], F32));
            table.push(entry(format!("{block}.ssm_dt.bias"), &[16], F32));
        }
        if layer == BASE_LAYERS {
            table.push(entry(
                format!("{block}.nextn.eh_proj.weight"),
                &[4096, 2048],
                Q6K,
            ));
            table.push(entry(format!("{block}.nextn.enorm.weight"), &[2048], F32));
            table.push(entry(format!("{block}.nextn.hnorm.weight"), &[2048], F32));
            table.push(entry(
                format!("{block}.nextn.shared_head_norm.weight"),
                &[2048],
                F32,
            ));
        }
    }
    table.push(entry("output_norm.weight", &[2048], F32));
    table.push(entry(
        "token_embd.weight",
        &[2048, u64::from(QWEN35_VOCAB)],
        Q6K,
    ));
    table
}

#[test]
fn the_pinned_table_implies_the_declared_device_set_without_a_budget() {
    let index = index_of(pinned_table());
    assert_eq!(index.tensors.len(), 335);
    let artifact_bytes: u64 = index.tensors.values().map(|tensor| tensor.nbytes()).sum();
    assert_eq!(artifact_bytes, 1_595_361_536);
    // Unbudgeted, the retainable set is the whole device set: the base blocks'
    // Q6_K projections plus the tied head, 96.07 % of the artifact.
    let placed = device_placement(&index, true, None);
    assert_eq!(placed.gpu_bytes(&index).unwrap(), 1_543_234_560);
    // The unbudgeted set keeps the whole retainable list, so nothing it places
    // streams. Block 24's MTP Q6_K and every F32 tensor are not in the set at
    // all: the loader refuses those names rather than inventing a tier for
    // them, and they stay outside the plan's per-tensor accounting.
    assert_eq!(placed.streamed_bytes(&index).unwrap(), 0);
    // One rule, two readers: the aggregate figure and the placement agree.
    assert_eq!(device_weights_bytes(&index, true), 1_543_234_560);
    assert_eq!(
        placed.len(),
        retainable_weights(&index).len(),
        "every retainable tensor is placed either way"
    );
    // A backend that does not retain packed Q6_K keeps nothing on the device:
    // its set places every retainable tensor on the RAM tier rather than coming
    // back empty, so the run streams the artifact instead of failing each
    // projection as unplaced.
    let streamed = device_placement(&index, false, None);
    assert_eq!(streamed.gpu_bytes(&index).unwrap(), 0);
    assert_eq!(
        streamed.streamed_bytes(&index).unwrap(),
        device_weights_bytes(&index, true)
    );
    assert_eq!(streamed.names_on(Tier::Ram).count(), placed.len());
}

#[test]
fn a_device_budget_admits_the_widest_tensors_it_holds_and_streams_the_rest() {
    let index = index_of(pinned_table());
    let candidates = retainable_weights(&index);
    let budget = 512 << 20;
    let placed = device_placement(&index, true, Some(budget));

    // The budget is a ceiling, the widest tensor is inside the set, and the run
    // does not admit everything: part of the set streams.
    let admitted = placed.gpu_bytes(&index).unwrap();
    assert!(
        admitted <= budget,
        "the admitted set stays inside the budget"
    );
    let widest = candidates
        .iter()
        .max_by_key(|(name, bytes)| (*bytes, std::cmp::Reverse(*name)))
        .copied()
        .unwrap();
    assert_eq!(placed.tier_of(widest.0), Some(Tier::Gpu));
    let (mut smallest_admitted, mut largest_streamed) = (u64::MAX, 0u64);
    for (name, bytes) in &candidates {
        match placed.tier_of(name) {
            Some(Tier::Gpu) => smallest_admitted = smallest_admitted.min(*bytes),
            Some(Tier::Ram) => largest_streamed = largest_streamed.max(*bytes),
            _ => {}
        }
    }
    assert!(smallest_admitted != u64::MAX, "the set admits something");
    assert!(largest_streamed > 0, "the set streams the rest");
    assert!(
        smallest_admitted >= largest_streamed,
        "the fill is widest first: no streamed tensor is wider than an admitted one"
    );
    // Nothing is dropped: the two tiers together are the retainable set.
    assert_eq!(
        placed.gpu_bytes(&index).unwrap() + placed.streamed_bytes(&index).unwrap(),
        device_weights_bytes(&index, true)
    );
    // The alphabetical last tensor of the index is the tied head; iteration
    // order is not the fill order, so the head is placed by its size.
    assert!(index.tensors.keys().last().unwrap() == "token_embd.weight");
}

#[test]
fn the_device_set_is_the_shared_predicate_not_the_tensor_table() {
    // One Q6_K projection in a base block, one Q6_K tensor in the MTP block the
    // decoder never prepares, one F32 tensor beside them, and the tied head.
    let index = index_of(vec![
        entry("blk.0.ffn_gate.weight", &[2048, 2048], F32),
        entry("blk.3.attn_q.weight", &[2048, 4096], Q6K),
        entry("blk.24.nextn.eh_proj.weight", &[4096, 2048], Q6K),
        entry("token_embd.weight", &[2048, 256], Q6K),
    ]);
    let projection = index.tensors["blk.3.attn_q.weight"].nbytes();
    let head = index.tensors["token_embd.weight"].nbytes();
    assert_eq!(device_weights_bytes(&index, true), projection + head);
    assert_eq!(device_weights_bytes(&index, true), 6_881_280 + 430_080);
    // The same table on a backend that does not retain packed Q6_K places none
    // of it: every projection falls back to the file.
    assert_eq!(device_weights_bytes(&index, false), 0);

    let placed = device_placement(&index, true, None);
    assert_eq!(placed.gpu_bytes(&index).unwrap(), projection + head);
    assert_eq!(placed.tier_of("blk.3.attn_q.weight"), Some(Tier::Gpu));
    assert_eq!(placed.tier_of("token_embd.weight"), Some(Tier::Gpu));
    // The MTP block and the F32 tensor are outside the set, so the loader
    // refuses a name it does not place instead of guessing a tier.
    assert_eq!(placed.tier_of("blk.24.nextn.eh_proj.weight"), None);
    assert_eq!(placed.tier_of("blk.0.ffn_gate.weight"), None);
}

#[cfg(feature = "cuda")]
#[test]
fn the_widest_prepared_call_is_the_head_and_its_peak_is_the_declared_scratch() {
    use rustilio_engine::cuda::packed_call_scratch_bytes;
    // The tied head at 8 slices: partials + output + activation + scales.
    assert_eq!(packed_call_scratch_bytes(QWEN35_VOCAB, 2048), 8_941_600);
    // The widest projection in the base graph is 6 144 rows, four times smaller.
    assert_eq!(packed_call_scratch_bytes(6144, 2048), 223_264);
}

#[test]
fn the_segments_are_the_artifacts_own_bounds_or_the_set_is_refused() {
    use rustilio_engine::graph_state::admission::Tier;
    use rustilio_engine::residency::{RangeCache, TierBudgetError, TierPlan};

    // The pinned artifact, placed the way the pinned table splits it: the base
    // blocks' Q6_K projections plus the tied head on the device, the rest left
    // to the file. The three segments are the artifact's own bounds.
    let artifact_bytes = 1_595_361_536u64;
    let device_bytes = 1_543_234_560u64;
    let remainder_bytes = artifact_bytes - device_bytes;
    let plan = TierPlan::for_run(
        artifact_bytes,
        &RangeCache::new(remainder_bytes as usize, 4096),
    )
    .with_device(device_bytes, 8_941_600);
    let placed = plan
        .assign_segments(&[("device", device_bytes), ("file", remainder_bytes)])
        .expect("the segments cover the artifact exactly");
    assert_eq!(placed.len(), 2);
    assert_eq!(placed[0].tier, Tier::Gpu);
    assert_eq!(placed[1].tier, Tier::Ram);
    assert_eq!(
        placed.iter().map(|segment| segment.bytes).sum::<u64>(),
        artifact_bytes
    );

    // A set that covers short leaves part of the artifact undeclared, so a
    // reader can reach bytes no segment bounds. Refused, and the refusal names
    // the coverage, not a tier.
    assert_eq!(
        plan.assign_segments(&[("device", device_bytes), ("file", remainder_bytes - 1)])
            .unwrap_err(),
        TierBudgetError {
            required_bytes: artifact_bytes - 1,
            available_bytes: artifact_bytes,
            segment: None,
        }
    );
    assert!(
        plan.assign_segments(&[("device", device_bytes), ("file", remainder_bytes - 1)])
            .unwrap_err()
            .to_string()
            .contains("cover 1595361535 B against an artifact of 1595361536 B")
    );

    // A set that covers past the end declares bytes the artifact does not hold.
    assert_eq!(
        plan.assign_segments(&[("device", device_bytes), ("file", remainder_bytes + 1)])
            .unwrap_err(),
        TierBudgetError {
            required_bytes: artifact_bytes + 1,
            available_bytes: artifact_bytes,
            segment: None,
        }
    );

    // One segment larger than the artifact is out of bounds even where the
    // total would match, so the bound is checked at the segment, not the set.
    assert_eq!(
        plan.assign_segments(&[("every", artifact_bytes + 1), ("nothing", 0),])
            .unwrap_err(),
        TierBudgetError {
            required_bytes: artifact_bytes + 1,
            available_bytes: artifact_bytes,
            segment: Some("every".to_owned()),
        }
    );

    // Exact coverage the plan has no room for is still refused, naming the
    // segment that did not fit.
    let tight = TierPlan {
        gpu_bytes: Some(device_bytes),
        ram_budget_bytes: 0,
        ssd_backing_bytes: 0,
        ..plan
    };
    assert_eq!(
        tight
            .assign_segments(&[("device", device_bytes), ("file", remainder_bytes)])
            .unwrap_err(),
        TierBudgetError {
            required_bytes: remainder_bytes,
            available_bytes: 0,
            segment: Some("file".to_owned()),
        }
    );
}
