//! Pinned Qwen3.6 GGUF index accounting. No tensor payload is read here.
use std::collections::BTreeMap;

use crate::{
    Error, Result,
    gguf::{Index, Metadata, TensorSpan},
    qwen36_operators::TILE_ROWS,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct KindBytes {
    pub tensors: usize,
    pub encoded_bytes: u64,
}
#[derive(Debug, Serialize)]
pub struct MixerBytes {
    pub layers: u32,
    pub matrices: usize,
    pub encoded_bytes: u64,
    pub resident_fp32_weight_bytes: u64,
    pub largest_packed_tile_bytes: u64,
    pub largest_decoded_tile_fp32_bytes: u64,
}
#[derive(Debug, Serialize)]
pub struct MemoryPlan {
    pub scope: &'static str,
    pub logical_object_bytes: u64,
    pub index_and_header_bytes: u64,
    pub tensor_payload_bytes: u64,
    pub non_tensor_bytes_after_index: u64,
    pub tensors: usize,
    pub encoded_by_ggml_type: BTreeMap<u32, KindBytes>,
    pub prefix_dense_mixers: MixerBytes,
    pub all_base_dense_mixers: MixerBytes,
    pub prefix_file_backed_retained_dense_mixer_fp32_bytes: u64,
    pub prefix_file_backed_static_fp32_bytes: u64,
    pub prefix_recurrent_fp32_bytes_per_session: u64,
    pub prefix_fp32_kv_bytes_per_accepted_token: u64,
    pub max_gguf_row_decode_fp32_bytes: u64,
    pub dense_tile_rows: usize,
}

fn fail(s: impl std::fmt::Display) -> Error {
    Error::Backend(format!("Qwen3.6 index plan: {s}"))
}
fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b).ok_or_else(|| fail("byte total overflow"))
}
fn span<'a>(index: &'a Index, layer: u32, suffix: &str, shape: &[u64]) -> Result<&'a TensorSpan> {
    let name = format!("blk.{layer}.{suffix}");
    index
        .tensors
        .get(&name)
        .filter(|s| s.shape() == shape)
        .ok_or_else(|| fail(format_args!("missing or unexpected tensor {name}")))
}
fn mixers(index: &Index, layers: u32) -> Result<MixerBytes> {
    let recurrence = [
        ("attn_qkv.weight", [2048, 8192]),
        ("attn_gate.weight", [2048, 4096]),
        ("ssm_alpha.weight", [2048, 32]),
        ("ssm_beta.weight", [2048, 32]),
        ("ssm_out.weight", [4096, 2048]),
    ];
    let attention = [
        ("attn_q.weight", [2048, 8192]),
        ("attn_k.weight", [2048, 512]),
        ("attn_v.weight", [2048, 512]),
        ("attn_output.weight", [4096, 2048]),
    ];
    let mut v = MixerBytes {
        layers,
        matrices: 0,
        encoded_bytes: 0,
        resident_fp32_weight_bytes: 0,
        largest_packed_tile_bytes: 0,
        largest_decoded_tile_fp32_bytes: 0,
    };
    for l in 0..layers {
        let specs: &[_] = if (l + 1).is_multiple_of(4) {
            &attention
        } else {
            &recurrence
        };
        for (suffix, shape) in specs {
            let t = span(index, l, suffix, shape)?;
            v.matrices += 1;
            v.encoded_bytes = add(v.encoded_bytes, t.nbytes())?;
            v.resident_fp32_weight_bytes =
                add(v.resident_fp32_weight_bytes, shape[0] * shape[1] * 4)?;
            let rows = (TILE_ROWS as u64).min(shape[1]);
            v.largest_packed_tile_bytes = v
                .largest_packed_tile_bytes
                .max(t.nbytes() / t.rows() * rows);
            v.largest_decoded_tile_fp32_bytes =
                v.largest_decoded_tile_fp32_bytes.max(shape[0] * rows * 4);
        }
    }
    Ok(v)
}

pub fn inspect(index: &Index) -> Result<MemoryPlan> {
    if index.architecture() != Some("qwen35moe")
        || [
            ("qwen35moe.embedding_length", 2048),
            ("qwen35moe.block_count", 41),
            ("qwen35moe.nextn_predict_layers", 1),
            ("qwen35moe.full_attention_interval", 4),
            ("qwen35moe.ssm.state_size", 128),
            ("qwen35moe.ssm.time_step_rank", 32),
            ("qwen35moe.ssm.group_count", 16),
            ("qwen35moe.ssm.conv_kernel", 4),
            ("qwen35moe.ssm.inner_size", 4096),
            ("qwen35moe.attention.head_count_kv", 2),
            ("qwen35moe.attention.value_length", 256),
            ("qwen35moe.attention.key_length", 256),
        ]
        .into_iter()
        .any(|(key, want)| index.metadata.get(key) != Some(&Metadata::U32(want)))
    {
        return Err(fail("unsupported base or MTP layout"));
    }
    let mut encoded_by_ggml_type = BTreeMap::<u32, KindBytes>::new();
    let mut total = 0;
    for tensor in index.tensors.values() {
        let entry = encoded_by_ggml_type
            .entry(tensor.kind() as u32)
            .or_insert(KindBytes {
                tensors: 0,
                encoded_bytes: 0,
            });
        entry.tensors += 1;
        entry.encoded_bytes = add(entry.encoded_bytes, tensor.nbytes())?;
        total = add(total, tensor.nbytes())?;
    }
    let mut static_bytes = 0;
    for l in 0..4 {
        for name in ["attn_norm.weight", "post_attention_norm.weight"] {
            let t = span(index, l, name, &[2048])?;
            static_bytes = add(static_bytes, t.shape()[0] * 4)?;
        }
        let statics: &[(&str, &[u64])] = if l < 3 {
            &[
                ("ssm_dt.bias", &[32]),
                ("ssm_a", &[32]),
                ("ssm_conv1d.weight", &[4, 8192]),
                ("ssm_norm.weight", &[128]),
            ]
        } else {
            &[
                ("attn_q_norm.weight", &[256]),
                ("attn_k_norm.weight", &[256]),
            ]
        };
        for (name, shape) in statics {
            let t = span(index, l, name, shape)?;
            static_bytes = add(static_bytes, t.shape().iter().product::<u64>() * 4)?;
        }
    }
    let overhead = index
        .logical_bytes()
        .checked_sub(add(index.data_offset, total)?)
        .ok_or_else(|| fail("descriptor totals exceed file"))?;
    Ok(MemoryPlan {
        scope: "qwen36_gguf_index_accounting_not_peak_memory",
        logical_object_bytes: index.logical_bytes(),
        index_and_header_bytes: index.data_offset,
        tensor_payload_bytes: total,
        non_tensor_bytes_after_index: overhead,
        tensors: index.tensors.len(),
        encoded_by_ggml_type,
        prefix_dense_mixers: mixers(index, 4)?,
        all_base_dense_mixers: mixers(index, 40)?,
        prefix_file_backed_retained_dense_mixer_fp32_bytes: 0,
        prefix_file_backed_static_fp32_bytes: static_bytes,
        prefix_recurrent_fp32_bytes_per_session: 3 * (32 * 128 * 128 + 3 * 8192) * 4,
        prefix_fp32_kv_bytes_per_accepted_token: 2 * 2 * 256 * 4,
        max_gguf_row_decode_fp32_bytes: (crate::gguf::MAX_ROW_ELEMENTS as u64) * 4,
        dense_tile_rows: TILE_ROWS,
    })
}
