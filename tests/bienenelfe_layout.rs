// spec: product-accelerator-21
//! The `bienenelfe1` layout pin: a file is bound only when every pinned
//! fact matches, and refused before any tensor byte is read otherwise.
#![cfg(feature = "gguf")]

use rustilio_engine::bienenelfe::{Attention, Layout, attention_for};
use rustilio_engine::gguf::Index;

/// One GGUF v3 header with the pinned metadata and every tensor declared.
/// Tensor data is never present: the pin is checked against the index alone.
pub struct Header {
    bytes: Vec<u8>,
    logical_bytes: u64,
}

/// Bytes one tensor occupies, by the reader's own rule: a row is
/// (fastest dimension / block) x block bytes, and there are as many rows as
/// the product of the remaining dimensions.
fn span(shape: &[u64], kind: u32) -> u64 {
    let (block, bytes) = match kind {
        0 => (1u64, 4u64), // F32
        6 => (32, 22),     // Q5_0
        8 => (32, 34),     // Q8_0
        12 => (256, 144),  // Q4_K
        14 => (256, 210),  // Q6_K
        _ => unreachable!("unsupported kind in the test"),
    };
    shape[0] / block * bytes * shape[1..].iter().product::<u64>()
}

fn s(dst: &mut Vec<u8>, text: &str) {
    dst.extend_from_slice(&(text.len() as u64).to_le_bytes());
    dst.extend_from_slice(text.as_bytes());
}
fn kv_u32(dst: &mut Vec<u8>, key: &str, value: u32) {
    s(dst, key);
    dst.extend_from_slice(&4u32.to_le_bytes());
    dst.extend_from_slice(&value.to_le_bytes());
}
fn kv_f32(dst: &mut Vec<u8>, key: &str, value: f32) {
    s(dst, key);
    dst.extend_from_slice(&6u32.to_le_bytes());
    dst.extend_from_slice(&value.to_le_bytes());
}
fn kv_bool(dst: &mut Vec<u8>, key: &str, value: bool) {
    s(dst, key);
    dst.extend_from_slice(&7u32.to_le_bytes());
    dst.push(u8::from(value));
}
fn kv_text(dst: &mut Vec<u8>, key: &str, value: &str) {
    s(dst, key);
    dst.extend_from_slice(&8u32.to_le_bytes());
    s(dst, value);
}

/// The pinned tensor list: name, shape and GGML type.
fn tensors() -> Vec<(String, Vec<u64>, u32)> {
    let h = 1024u64;
    let mut out = Vec::new();
    let mut push = |name: String, shape: &[u64], kind: u32| out.push((name, shape.to_vec(), kind));
    push("token_embd.weight".into(), &[h, 128_000], 12);
    push("output_norm.weight".into(), &[h], 0);
    push("output.weight".into(), &[h, 128_000], 14);
    for layer in 0..50u64 {
        // Mixed types: the higher-precision pair on the first six layers of
        // each twelve, matching the file's own block pattern.
        let hi = layer % 12 < 6;
        let (v_kind, down_kind) = if hi { (14, 8) } else { (12, 6) };
        let b = format!("blk.{layer}.");
        push(b.clone() + "attn_norm.weight", &[h], 0);
        push(b.clone() + "attn_q.weight", &[h, 2560], 12);
        push(b.clone() + "attn_k.weight", &[h, 256], 12);
        push(b.clone() + "attn_v.weight", &[h, 256], v_kind);
        push(b.clone() + "attn_q_norm.weight", &[128], 0);
        push(b.clone() + "attn_k_norm.weight", &[128], 0);
        push(b.clone() + "attn_output.weight", &[2560, h], 12);
        push(b.clone() + "post_attention_norm.weight", &[h], 0);
        push(b.clone() + "ffn_norm.weight", &[h], 0);
        push(b.clone() + "ffn_gate_inp.weight", &[h, 384], 0);
        push(b.clone() + "exp_probs_b.bias", &[384], 0);
        push(b.clone() + "ffn_gate_exps.weight", &[h, 192, 384], 12);
        push(b.clone() + "ffn_up_exps.weight", &[h, 192, 384], 12);
        push(
            b.clone() + "ffn_down_exps.weight",
            &[192, h, 384],
            down_kind,
        );
        push(b.clone() + "ffn_gate_shexp.weight", &[h, 192], 12);
        push(b.clone() + "ffn_up_shexp.weight", &[h, 192], 12);
        push(b.clone() + "ffn_down_shexp.weight", &[192, h], down_kind);
        push(b.clone() + "post_ffw_norm.weight", &[h], 0);
    }
    out
}

impl Header {
    /// The pinned header, with `mutate` applied to the metadata before the
    /// tensors are written and `tensor_edit` applied to one tensor entry.
    fn build(
        mutate: impl FnOnce(&mut Vec<u8>),
        tensor_edit: impl Fn(&mut (String, Vec<u64>, u32)),
    ) -> Self {
        let mut bytes = b"GGUF\x03\0\0\0".to_vec();
        let tensors = tensors();
        bytes.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
        // The metadata count is patched after the last key is written.
        bytes.extend_from_slice(&0u64.to_le_bytes());
        let mut keys = 0u64;
        kv_text(&mut bytes, "general.architecture", "bienenelfe1");
        keys += 1;
        kv_text(&mut bytes, "general.type", "model");
        keys += 1;
        kv_u32(&mut bytes, "general.alignment", 32);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.block_count", 50);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.context_length", 262_144);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.embedding_length", 1024);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.feed_forward_length", 192);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.attention.head_count", 20);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.attention.head_count_kv", 2);
        keys += 1;
        kv_f32(&mut bytes, "bienenelfe1.rope.freq_base", 2000.0);
        keys += 1;
        kv_f32(
            &mut bytes,
            "bienenelfe1.attention.layer_norm_rms_epsilon",
            1e-6,
        );
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.expert_count", 384);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.expert_used_count", 6);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.attention.key_length", 128);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.attention.value_length", 128);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.vocab_size", 128_000);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.rope.dimension_count", 128);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.expert_shared_count", 1);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.expert_feed_forward_length", 192);
        keys += 1;
        kv_bool(&mut bytes, "bienenelfe1.expert_weights_norm", false);
        keys += 1;
        kv_u32(&mut bytes, "bienenelfe1.attention.sliding_window", 513);
        keys += 1;
        kv_u32(
            &mut bytes,
            "bienenelfe1.expert_shared_feed_forward_length",
            192,
        );
        keys += 1;
        // the 50-entry sliding-window pattern, as a bool array
        s(&mut bytes, "bienenelfe1.attention.sliding_window_pattern");
        bytes.extend_from_slice(&9u32.to_le_bytes());
        bytes.extend_from_slice(&7u32.to_le_bytes());
        bytes.extend_from_slice(&50u64.to_le_bytes());
        keys += 1;
        for layer in 0..50 {
            bytes.push(u8::from(attention_for(layer) == Attention::Sliding));
        }
        kv_u32(&mut bytes, "bienenelfe1.expert_gating_func", 2);
        keys += 1;
        bytes[16..24].copy_from_slice(&keys.to_le_bytes());
        mutate(&mut bytes);
        let mut offset = 0u64;
        for (name, shape, kind) in &tensors {
            let mut entry = (name.clone(), shape.clone(), *kind);
            tensor_edit(&mut entry);
            s(&mut bytes, &entry.0);
            bytes.extend_from_slice(&(entry.1.len() as u32).to_le_bytes());
            for d in &entry.1 {
                bytes.extend_from_slice(&d.to_le_bytes());
            }
            bytes.extend_from_slice(&entry.2.to_le_bytes());
            bytes.extend_from_slice(&offset.to_le_bytes());
            // The span a tensor of this shape and type occupies, so the
            // declared offsets never overlap. Matches the reader's own rule:
            // rows x (columns / block size) x block bytes.
            offset += span(&entry.1, entry.2);
        }
        let pad = bytes.len().div_ceil(32) * 32 - bytes.len();
        bytes.extend(std::iter::repeat_n(0, pad));
        Self {
            bytes,
            logical_bytes: offset,
        }
    }

    fn index(&self) -> Result<Index, rustilio_engine::Error> {
        // The declared logical size covers the header and the span every
        // tensor's shape implies. No tensor data is ever read: a refusal
        // proves the pin stopped at the index, before any data byte.
        Index::parse_prefix(
            &self.bytes,
            self.bytes.len() as u64 + self.logical_bytes + 32,
        )
    }
}

#[test]
fn the_pinned_layout_is_recognized() {
    let header = Header::build(|_| {}, |_| {});
    let index = header.index().expect("the pinned header parses");
    let layout = Layout::bind(&index).expect("the pinned layout binds");
    assert_eq!(layout.layers().len(), 50);
    assert_eq!(
        layout.layer(0).map(|l| l.attention),
        Some(Attention::Sliding)
    );
    assert_eq!(layout.layer(4).map(|l| l.attention), Some(Attention::Full));
    assert_eq!(layout.layer(9).map(|l| l.attention), Some(Attention::Full));
    assert_eq!(layout.layer(49).map(|l| l.attention), Some(Attention::Full));
    assert_eq!(layout.layer(50), None);
    // Mixed types inside the graph: each layer's types are read from the
    // index, and both allowed types appear.
    let values: std::collections::BTreeSet<_> =
        layout.layers().iter().map(|l| l.value_kind).collect();
    let downs: std::collections::BTreeSet<_> =
        layout.layers().iter().map(|l| l.down_kind).collect();
    assert_eq!(values.len(), 2);
    assert_eq!(downs.len(), 2);
    assert_eq!(
        layout.layer(0).map(|l| l.value_kind),
        Some(rustilio_engine::gguf::Kind::Q6K)
    );
    assert_eq!(
        layout.layer(6).map(|l| l.value_kind),
        Some(rustilio_engine::gguf::Kind::Q4K)
    );
}

#[test]
fn a_different_layout_is_refused_before_any_tensor_is_read() {
    // Each mutation changes one pinned fact. The header still parses as
    // GGUF, so the refusal comes from the layout pin, not the file reader.
    type Mutation = fn(&mut Vec<u8>);
    let cases: [(&str, Mutation); 4] = [
        ("architecture", |b| {
            let at = find_text(b, "bienenelfe1", "general.architecture");
            b[at..at + 11].copy_from_slice(b"llama\0\0\0\0\0\0");
        }),
        ("layer count", |b| {
            let at = find_u32(b, "bienenelfe1.block_count");
            b[at..at + 4].copy_from_slice(&49u32.to_le_bytes());
        }),
        ("expert count", |b| {
            let at = find_u32(b, "bienenelfe1.expert_count");
            b[at..at + 4].copy_from_slice(&64u32.to_le_bytes());
        }),
        ("window", |b| {
            let at = find_u32(b, "bienenelfe1.attention.sliding_window");
            b[at..at + 4].copy_from_slice(&512u32.to_le_bytes());
        }),
    ];
    for (label, mutate) in cases {
        let header = Header::build(mutate, |_| {});
        let index = header.index().expect("the header still parses as GGUF");
        let err = Layout::bind(&index).expect_err(label);
        let text = err.to_string();
        assert!(text.contains("bienenelfe1 layout"), "{label}: {text}");
        assert!(
            !text.contains("tensor"),
            "{label} was refused by a tensor read: {text}"
        );
    }
    // A tensor whose stored type differs from the pin is refused by name,
    // again before any data byte: the index alone carries the type.
    let header = Header::build(
        |_| {},
        |entry| {
            if entry.0 == "blk.0.attn_v.weight" {
                entry.2 = 8; // Q8_0, a type the value projection never uses
            }
        },
    );
    let index = header.index().expect("the header still parses as GGUF");
    let text = Layout::bind(&index).expect_err("mixed type").to_string();
    assert!(text.contains("blk.0.attn_v.weight"), "{text}");
}

#[test]
fn every_layer_tensor_is_pinned_including_the_shared_expert_down() {
    // The shared expert's down-projection is pinned by shape and type like
    // every other tensor: a wrong shape is refused by name, and an absent
    // tensor is refused rather than reached by a direct index.
    // A wrong type on the pinned shape reaches the pin's own check: the
    // tensor's byte size is unchanged, so the file reader still accepts
    // the header and the layout pin is what refuses.
    let header = Header::build(
        |_| {},
        |entry| {
            if entry.0 == "blk.7.ffn_down_shexp.weight" {
                entry.2 = 8; // Q8_0 where layer 7 stores Q5_0
            }
        },
    );
    let index = header.index().expect("the header still parses as GGUF");
    let text = Layout::bind(&index).expect_err("wrong type").to_string();
    assert!(text.contains("blk.7.ffn_down_shexp.weight"), "{text}");
    // A wrong shape is refused too, one step earlier, by the file reader,
    // because the shape changes the tensor's byte size.
    let header = Header::build(
        |_| {},
        |entry| {
            if entry.0 == "blk.7.ffn_down_shexp.weight" {
                entry.1 = vec![192, 1023];
            }
        },
    );
    assert!(
        header.index().is_err(),
        "a wrong shape must be refused somewhere"
    );

    let header = Header::build(
        |_| {},
        |entry| {
            if entry.0 == "blk.7.ffn_down_shexp.weight" {
                entry.0 = "blk.7.ffn_down_shexp.renamed".into();
            }
        },
    );
    let index = header.index().expect("the header still parses as GGUF");
    let text = Layout::bind(&index).expect_err("absent tensor").to_string();
    assert!(
        text.contains("missing blk.7.ffn_down_shexp.weight"),
        "{text}"
    );
    assert!(
        !text.contains("panicked"),
        "an absent tensor must be refused: {text}"
    );
}

/// Offset of the u32 value of `key` in a metadata block.
fn find_u32(bytes: &[u8], key: &str) -> usize {
    let needle = (key.len() as u64).to_le_bytes();
    let mut from = 0;
    while let Some(at) = bytes[from..].windows(8).position(|w| w == needle) {
        let start = from + at;
        if bytes[start + 8..].starts_with(key.as_bytes())
            && bytes[start + 8 + key.len()..].starts_with(&4u32.to_le_bytes())
        {
            return start + 8 + key.len() + 4;
        }
        from = start + 1;
    }
    panic!("key not found: {key}");
}

fn find_text(bytes: &[u8], value: &str, key: &str) -> usize {
    let needle = (key.len() as u64).to_le_bytes();
    let mut from = 0;
    while let Some(at) = bytes[from..].windows(8).position(|w| w == needle) {
        let start = from + at;
        if bytes[start + 8..].starts_with(key.as_bytes())
            && bytes[start + 8 + key.len()..].starts_with(&8u32.to_le_bytes())
        {
            let len_at = start + 8 + key.len() + 4;
            let len = u64::from_le_bytes(bytes[len_at..len_at + 8].try_into().unwrap()) as usize;
            let value_at = len_at + 8;
            assert_eq!(&bytes[value_at..value_at + len], value.as_bytes());
            return value_at;
        }
        from = start + 1;
    }
    panic!("key not found: {key}");
}

#[test]
fn routing_follows_the_reference_rule() {
    use rustilio_engine::bienenelfe::route_test;
    // The rule, from the reference implementation: softmax over the
    // unbiased logits gives the weights; the bias chooses the top six.
    let logits: Vec<f32> = (0..384).map(|i| (i as f32) * 0.01).collect();
    let zero = vec![0.0; 384];
    let (probabilities, chosen) = route_test(&logits, &zero, 6).unwrap();
    assert_eq!(chosen.len(), 6);
    // Highest logit first; equal logits resolve to the lower id.
    assert_eq!(chosen[0].0, 383);
    assert_eq!(chosen[5].0, 378);
    // The softmax covers all 384 experts, so the chosen six sum to well
    // under one, and each weight is its unbiased probability.
    let sum: f32 = chosen.iter().map(|c| c.1).sum();
    assert!(
        sum < 1.0,
        "six of 384 softmax weights must not sum to 1: {sum}"
    );
    assert!(chosen[0].1 > chosen[5].1);
    assert!((probabilities.iter().sum::<f32>() - 1.0).abs() < 1e-4);

    // The bias moves the selection but never the weight: the same expert
    // keeps the same weight with and without a bias.
    let mut biased = vec![0.0; 384];
    biased[0] = 100.0;
    let (_, chosen_b) = route_test(&logits, &biased, 6).unwrap();
    assert_eq!(chosen_b[0].0, 0, "a large bias selects expert 0 first");
    let weight_unbiased = probabilities[0];
    assert_eq!(
        chosen_b[0].1, weight_unbiased,
        "the bias must not change the weight"
    );
    // The next five are still the unbiased top five.
    assert_eq!(chosen_b[1].0, 383);

    // A request for more experts than exist is refused.
    assert!(route_test(&logits, &zero, 385).is_err());
}

#[test]
fn the_sliding_window_keeps_only_its_window() {
    use rustilio_engine::bienenelfe::AttentionCache;
    let width = 256; // KV_HEADS * HEAD_SIZE
    let mut cache = AttentionCache::default();
    for position in 0..600 {
        cache
            .keys
            .extend(std::iter::repeat_n(position as f32, width));
        cache
            .values
            .extend(std::iter::repeat_n(position as f32, width));
        cache.len += 1;
        cache.trim_for_test(513, position);
    }
    // Positions 87 through 599 are the last 513 of 600.
    assert_eq!(cache.len, 513);
    assert_eq!(cache.first, 87);
    assert_eq!(cache.keys[..width], [87.0; 256]);
    assert_eq!(cache.keys[(cache.len - 1) * width..], [599.0; 256]);
    // A window larger than the sequence keeps everything.
    let mut short = AttentionCache::default();
    short.keys.extend(std::iter::repeat_n(0.0, width));
    short.len = 1;
    short.trim_for_test(513, 0);
    assert_eq!(short.len, 1);
}
