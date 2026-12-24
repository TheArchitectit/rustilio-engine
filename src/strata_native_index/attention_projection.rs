//! Source-bound native scalar attention input RMS and dense projections.

use std::io::{Read, Seek};

use crate::Result;

use super::expert_rows::SCALAR_HIDDEN as H;
use super::mlp_boundary::rms;
use super::routed_experts::scalar_dense_dot;
use super::{Kind, NativeTensorReader, invalid};

pub(super) const LAYERS: usize = 24;
pub(super) const HEADS: usize = 24;
pub(super) const KV_HEADS: usize = 8;
pub(super) const HEAD_DIM: usize = 128;
pub(super) const REL_DIM: usize = 16;
pub(super) const TAPS: usize = 4;
pub(super) const Q: usize = HEADS * HEAD_DIM;
pub(super) const KV: usize = KV_HEADS * HEAD_DIM;
const MAX_PACKED_MATRIX_BYTES: usize = Q * H * 4;

#[derive(Debug)]
pub(super) struct AttentionProfile(u32);

impl AttentionProfile {
    pub(super) fn from_config(config: Option<&serde_json::Value>) -> Option<Self> {
        let c = config?.get("text_config")?;
        for (name, expected) in [
            ("hidden_size", H),
            ("num_hidden_layers", LAYERS),
            ("num_attention_heads", HEADS),
            ("num_key_value_heads", KV_HEADS),
            ("head_dim", HEAD_DIM),
            ("d_rel", REL_DIM),
            ("swa_num_attention_heads", HEADS),
            ("swa_num_key_value_heads", KV_HEADS),
            ("swa_head_dim", HEAD_DIM),
            ("sconv_kernel_size", TAPS),
        ] {
            if c.get(name)?.as_u64()? != expected as u64 {
                return None;
            }
        }
        if c.get("rms_norm_eps")?.as_f64()? != 1e-6 {
            return None;
        }
        let mut mask = 0;
        for value in c.get("local_layer_ids")?.as_array()? {
            let id = value.as_u64()?;
            if id >= LAYERS as u64 || mask & (1 << id) != 0 {
                return None;
            }
            mask |= 1 << id;
        }
        Some(Self(mask))
    }

    pub(super) fn is_local(&self, layer: usize) -> bool {
        self.0 & (1 << layer) != 0
    }
}

/// One controlled token's post-depth-mix, post-controller attention inputs.
/// This API does not compute or validate a visit's upstream activations.
#[derive(Clone, Copy)]
pub enum NativeAttentionInputs<'a> {
    /// Local attention with one shared vector, which is normalized once.
    SharedLocal(&'a [f32]),
    /// Three post-controller vectors. Local attention uses the same norm
    /// weights for all three; global attention uses the separate Q/K/V norms.
    Split {
        query: &'a [f32],
        key: &'a [f32],
        value: &'a [f32],
    },
}

/// Scalar projections before local/global K/V ShortConv, clipping or attention.
#[derive(Debug)]
pub struct NativeScalarAttentionProjections {
    pub query_norm: Vec<f32>,
    pub key_norm: Vec<f32>,
    pub value_norm: Vec<f32>,
    pub query: Vec<f32>,
    pub key_raw: Vec<f32>,
    pub value_raw: Vec<f32>,
    pub relative_raw: Vec<f32>,
    pub sink: Vec<f32>,
    pub gate: Vec<f32>,
    /// Global-only K and V dynamic ShortConv tap projections respectively.
    pub global_taps: Option<[Vec<f32>; 2]>,
}

#[derive(Clone, Copy)]
enum Layout {
    Float,
    Bfloat,
    RowQ8,
}

#[derive(Clone, Copy)]
pub(super) struct Matrix {
    layout: Layout,
    at: u64,
    size: usize,
    rows: usize,
    cols: usize,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Evaluate the native scalar projection boundary for a physical layer.
    /// All descriptors and the finite, full hidden inputs are checked before
    /// weight I/O. It reads one norm or complete packed matrix at a time, at
    /// most 28,311,552 packed bytes, through the source-bound reader.
    /// This stage owns no history and does not run attention or a model visit.
    pub fn eval_native_attention_projections_scalar(
        &mut self,
        layer: usize,
        inputs: NativeAttentionInputs<'_>,
    ) -> Result<NativeScalarAttentionProjections> {
        if !matches!(
            self.index.kind,
            Kind::Text {
                physical_layers: LAYERS,
                ..
            }
        ) || layer >= LAYERS
        {
            return Err(invalid("invalid native attention layer"));
        }
        let is_local = self
            .index
            .scalar_attention_profile
            .as_ref()
            .ok_or_else(|| invalid("unsupported native attention profile"))?
            .is_local(layer);
        let args = match inputs {
            NativeAttentionInputs::SharedLocal(x) if is_local => [x; 3],
            NativeAttentionInputs::SharedLocal(_) => {
                return Err(invalid("global native attention needs separate inputs"));
            }
            NativeAttentionInputs::Split { query, key, value } => [query, key, value],
        };
        if args
            .iter()
            .any(|x| x.len() != H || x.iter().any(|v| !v.is_finite()))
        {
            return Err(invalid(
                "native attention projection needs finite full hidden vectors",
            ));
        }
        let prefix = format!("model.llm.layers.{layer}");
        let names = if is_local {
            ["attn_norm.weight"; 3]
        } else {
            [
                "q_input_norm.weight",
                "k_input_norm.weight",
                "v_input_norm.weight",
            ]
        };
        let norms = names.map(|x| format!("{prefix}.{x}"));
        if norms
            .iter()
            .any(|n| !self.is_exact_f32_tensor(n, &[H as u64], H))
        {
            return Err(invalid("invalid native attention RMS tensor"));
        }
        let query = self.projection_matrix(&prefix, "wq_du.weight", Q)?;
        let key = self.projection_matrix(&prefix, "wk_dv.weight", KV)?;
        let value = self.projection_matrix(&prefix, "wv_dv.weight", KV)?;
        let rel = self.projection_matrix(&prefix, "wr_du.weight", HEADS * REL_DIM)?;
        let sink = self.projection_matrix(&prefix, "attn_sink_proj.weight", HEADS)?;
        let gate = self.projection_matrix(&prefix, "gate_attn.weight", Q)?;
        let dynamic = if is_local {
            None
        } else {
            Some([
                self.projection_matrix(&prefix, "k_sconv.weight_proj", KV_HEADS * TAPS)?,
                self.projection_matrix(&prefix, "v_sconv.weight_proj", KV_HEADS * TAPS)?,
            ])
        };

        let first = self.read_fp32(&norms[0], 0, H)?;
        let query_norm = rms(args[0], &first)?;
        let [key_norm, value_norm] = if is_local {
            if matches!(inputs, NativeAttentionInputs::SharedLocal(_)) {
                [query_norm.clone(), query_norm.clone()]
            } else {
                [rms(args[1], &first)?, rms(args[2], &first)?]
            }
        } else {
            [
                rms(args[1], &self.read_fp32(&norms[1], 0, H)?)?,
                rms(args[2], &self.read_fp32(&norms[2], 0, H)?)?,
            ]
        };
        let query = self.project(query, &query_norm)?;
        let key_raw = self.project(key, &key_norm)?;
        let value_raw = self.project(value, &value_norm)?;
        let relative_raw = self.project(rel, &query_norm)?;
        let sink = self.project(sink, &query_norm)?;
        let gate = self.project(gate, &query_norm)?;
        let global_taps = if let Some([k, v]) = dynamic {
            Some([self.project(k, &key_norm)?, self.project(v, &value_norm)?])
        } else {
            None
        };
        Ok(NativeScalarAttentionProjections {
            query_norm,
            key_norm,
            value_norm,
            query,
            key_raw,
            value_raw,
            relative_raw,
            sink,
            gate,
            global_taps,
        })
    }

    fn projection_matrix(&self, prefix: &str, name: &str, rows: usize) -> Result<Matrix> {
        self.projection_matrix_width(prefix, name, rows, H)
    }

    pub(super) fn projection_matrix_width(
        &self,
        prefix: &str,
        name: &str,
        rows: usize,
        cols: usize,
    ) -> Result<Matrix> {
        if !matches!(cols, H | Q) || !(1..=Q).contains(&rows) {
            return Err(invalid("unsupported native attention matrix dimensions"));
        }
        let label = format!("{prefix}.attn.{name}");
        let t = self
            .index
            .tensors
            .iter()
            .find(|t| t.name == label)
            .ok_or_else(|| invalid("missing native attention projection tensor"))?;
        let (layout, stride) = match t.format.as_str() {
            "F32" => (Layout::Float, 4 * cols),
            "BF16" | "bfloat16" => (Layout::Bfloat, 2 * cols),
            "Q8_ROW" => (Layout::RowQ8, cols + 4),
            _ => return Err(invalid("unsupported native attention projection codec")),
        };
        let size = rows * stride;
        if t.shape != [rows as u64, cols as u64]
            || t.bytes != size as u64
            || size > MAX_PACKED_MATRIX_BYTES
        {
            return Err(invalid("invalid native attention projection geometry"));
        }
        let at = self.index.header.sections[1].offset + t.offset;
        Ok(Matrix {
            layout,
            at,
            size,
            rows,
            cols,
        })
    }

    pub(super) fn project(&mut self, m: Matrix, input: &[f32]) -> Result<Vec<f32>> {
        let mut packed = vec![0; m.size];
        self.read_exact_at(m.at, &mut packed)?;
        let mut result = Vec::with_capacity(m.rows);
        let cols = m.cols;
        let mut storage = [0.0; Q];
        let row = &mut storage[..cols];
        for i in 0..m.rows {
            match m.layout {
                Layout::Float => {
                    for (&bits, out) in packed[i * 4 * cols..(i + 1) * 4 * cols]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(row.iter_mut())
                    {
                        *out = f32::from_le_bytes(bits);
                    }
                }
                Layout::Bfloat => {
                    for (&bits, out) in packed[i * 2 * cols..(i + 1) * 2 * cols]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .zip(row.iter_mut())
                    {
                        *out = f32::from_bits(u32::from(u16::from_le_bytes(bits)) << 16);
                    }
                }
                Layout::RowQ8 => {
                    let scale = f32::from_le_bytes(packed.as_chunks::<4>().0[i]);
                    if !scale.is_finite() {
                        return Err(invalid("non-finite native attention Q8_ROW scale"));
                    }
                    let start = m.rows * 4 + i * cols;
                    for (&bits, out) in packed[start..start + cols].iter().zip(row.iter_mut()) {
                        *out = f32::from(i8::from_ne_bytes([bits])) * scale;
                    }
                }
            }
            // The tagged dense projection includes zero bias after its dot.
            let val = scalar_dense_dot(input, row) + 0.0;
            if !val.is_finite() {
                return Err(invalid("non-finite native attention projection"));
            }
            result.push(val);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strata_native_index::{Header, NativeIndex, Section, Tensor};
    use std::io::{self, SeekFrom};

    fn profile() -> serde_json::Value {
        serde_json::json!({"text_config":{
            "hidden_size": H, "num_hidden_layers": LAYERS, "num_attention_heads": HEADS,
            "num_key_value_heads": KV_HEADS, "head_dim": HEAD_DIM, "d_rel": REL_DIM,
            "swa_num_attention_heads": HEADS, "swa_num_key_value_heads": KV_HEADS,
            "swa_head_dim": HEAD_DIM, "sconv_kernel_size": TAPS, "rms_norm_eps": 1e-6,
            "local_layer_ids": [0, 20]
        }})
    }

    #[test]
    fn native_attention_profile_requires_exact_dims_and_unambiguous_local_ids() {
        let mut config = profile();
        let p = AttentionProfile::from_config(Some(&config)).unwrap();
        assert!(p.is_local(0));
        assert!(p.is_local(20));
        assert!(!p.is_local(5));
        config["text_config"]["local_layer_ids"] = serde_json::json!([0, 0]);
        assert!(AttentionProfile::from_config(Some(&config)).is_none());
        config["text_config"]["local_layer_ids"] = serde_json::json!([24]);
        assert!(AttentionProfile::from_config(Some(&config)).is_none());
        config["text_config"]["local_layer_ids"] = serde_json::json!([0, 20]);
        config["text_config"]["swa_head_dim"] = serde_json::json!(64);
        assert!(AttentionProfile::from_config(Some(&config)).is_none());
    }

    struct NoWeights;
    impl Read for NoWeights {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            panic!("weight read before all descriptors were checked")
        }
    }
    impl Seek for NoWeights {
        fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
            panic!("weight seek before all descriptors were checked")
        }
    }

    fn projection_reader(tensors: Vec<Tensor>) -> NativeTensorReader<NoWeights> {
        NativeTensorReader {
            static_read_cache: None,
            source: NoWeights,
            index: NativeIndex {
                header: Header {
                    flags: 0,
                    profile: 1,
                    page_size: 4096,
                    tile_layout_id: 0,
                    sections: std::array::from_fn(|_| Section::default()),
                    engram_digest: [0; 32],
                },
                kind: Kind::Text {
                    build: "test".to_owned(),
                    physical_layers: LAYERS,
                    experts_per_layer: 128,
                },
                tensors,
                experts: vec![],
                vram_order: vec![],
                raw_manifest: vec![],
                source_binding: Default::default(),
                expert_geometry: None,
                scalar_router_profile: false,
                scalar_mlp_profile: false,
                scalar_token_profile: None,
                scalar_attention_profile: AttentionProfile::from_config(Some(&profile())),
                scalar_precache_profile: false,
                scalar_gqa_profile: false,
                scalar_attention_tail_profile: false,
                scalar_controller_profile: false,
            },
        }
    }

    fn gqa_query() -> Tensor {
        Tensor {
            name: "model.llm.layers.5.attn.rel_logits_proj.proj".to_owned(),
            format: "F32".to_owned(),
            shape: vec![16, 1024],
            offset: 4096,
            bytes: 65_536,
        }
    }

    #[test]
    fn native_gqa_rejects_profile_layer_and_geometry_before_weight_io() {
        let mut reader = projection_reader(vec![gqa_query()]);
        let bad_profile = reader.load_native_scalar_gqa(5).err().unwrap();
        assert!(
            bad_profile
                .to_string()
                .contains("unsupported native GQA profile or layer")
        );
        reader.index.scalar_gqa_profile = true;
        let bad_layer = reader.load_native_scalar_gqa(LAYERS).err().unwrap();
        assert!(
            bad_layer
                .to_string()
                .contains("unsupported native GQA profile or layer")
        );
        for (shape, bytes) in [(vec![1024, 16], 65_536), (vec![16, 1024], 65_532)] {
            reader.index.tensors[0].shape = shape;
            reader.index.tensors[0].bytes = bytes;
            let err = reader.load_native_scalar_gqa(5).err().unwrap();
            assert!(
                err.to_string()
                    .contains("invalid native relative projection geometry")
            );
        }
    }

    #[test]
    fn native_gqa_rejects_non_finite_weights_after_one_exact_read() {
        struct OneRead {
            reads: usize,
        }
        impl Read for OneRead {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                assert_eq!(self.reads, 0);
                assert_eq!(b.len(), 65_536);
                self.reads += 1;
                b.fill(0);
                b.last_chunk_mut::<4>()
                    .unwrap()
                    .copy_from_slice(&f32::NAN.to_le_bytes());
                Ok(b.len())
            }
        }
        impl Seek for OneRead {
            fn seek(&mut self, at: SeekFrom) -> io::Result<u64> {
                assert_eq!(at, SeekFrom::Start(4096));
                Ok(4096)
            }
        }
        let mut index = projection_reader(vec![gqa_query()]).index;
        index.scalar_gqa_profile = true;
        let mut reader = NativeTensorReader {
            static_read_cache: None,
            source: OneRead { reads: 0 },
            index,
        };
        let err = reader.load_native_scalar_gqa(5).err().unwrap();
        assert!(
            err.to_string()
                .contains("non-finite native relative projection weight")
        );
        assert_eq!(reader.source.reads, 1);
    }

    fn synthetic_attention_tail_reader() -> NativeTensorReader<impl Read + Seek> {
        const TAP_AT: u64 = 0;
        const O_AT: u64 = 65_536;
        const O_BYTES: usize = H * (Q + 4);
        struct TailWeights {
            at: u64,
        }
        impl Seek for TailWeights {
            fn seek(&mut self, at: SeekFrom) -> io::Result<u64> {
                let SeekFrom::Start(at) = at else {
                    panic!("unexpected weight seek");
                };
                self.at = at;
                Ok(at)
            }
        }
        impl Read for TailWeights {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                b.fill(0);
                match self.at {
                    TAP_AT => {
                        assert_eq!(b.len(), H * TAPS * 4);
                        b[12..16].copy_from_slice(&2.0f32.to_le_bytes());
                    }
                    O_AT => {
                        assert_eq!(b.len(), O_BYTES);
                        b[..4].copy_from_slice(&1.0f32.to_le_bytes());
                        b[4..8].copy_from_slice(&1.0f32.to_le_bytes());
                        b[4 * H] = 1;
                        b[4 * H + Q + 1] = 1;
                    }
                    _ => panic!("unexpected weight position"),
                }
                Ok(b.len())
            }
        }
        let mut index = projection_reader(vec![
            Tensor {
                name: "model.llm.layers.5.attn.wo_ud.weight".to_owned(),
                format: "Q8_ROW".to_owned(),
                shape: vec![H as u64, Q as u64],
                offset: O_AT,
                bytes: O_BYTES as u64,
            },
            Tensor {
                name: "model.llm.layers.5.attn_sconv.weight".to_owned(),
                format: "F32".to_owned(),
                shape: vec![H as u64, 1, TAPS as u64],
                offset: TAP_AT,
                bytes: (H * TAPS * 4) as u64,
            },
        ])
        .index;
        index.scalar_attention_tail_profile = true;
        NativeTensorReader {
            static_read_cache: None,
            source: TailWeights { at: 0 },
            index,
        }
    }

    #[test]
    fn native_detached_stages_share_one_reader_without_crossing_sources_or_state() {
        let mut reader = synthetic_attention_tail_reader();
        // Same exact fixture descriptors, fresh reader instance, no weight I/O.
        let other = synthetic_attention_tail_reader();
        assert_eq!(other.index.header, reader.index.header);
        assert_eq!(other.index.kind, reader.index.kind);
        assert_eq!(other.index.tensors, reader.index.tensors);
        let mut wrong = NativeTensorReader {
            static_read_cache: None,
            source: NoWeights,
            index: other.index,
        };
        let mut a = reader.load_native_scalar_attention_tail_core(5, 7).unwrap();
        let mut b = reader
            .load_native_scalar_attention_tail_core(5, 10)
            .unwrap();
        let mut x = [0.0; Q];
        x[0] = 2.0;
        let residual = [0.0; H];
        let err = a.prepare(&mut wrong, &x, &residual).err().unwrap();
        assert!(
            err.to_string()
                .contains("native operator is bound to a different reader")
        );
        {
            let pending_a = a.prepare(&mut reader, &x, &residual).unwrap();
            let pending_b = b.prepare(&mut reader, &x, &residual).unwrap();
            assert_eq!(pending_a.output().position, 7);
            assert_eq!(pending_b.output().position, 10);
            assert_eq!(
                pending_a.output().output_projection,
                pending_b.output().output_projection
            );
            assert_eq!(pending_b.commit().position, 10);
        }
        assert_eq!(a.next_position(), 7);
        assert!(a.history_bf16_bits().iter().all(|&h| h == 0));
        assert_eq!(b.next_position(), 11);
        assert_ne!(b.history_bf16_bits()[2 * H], 0);
        assert_eq!(
            a.prepare(&mut reader, &x, &residual)
                .unwrap()
                .commit()
                .position,
            7
        );
        assert_eq!(a.history_bf16_bits(), b.history_bf16_bits());
    }

    #[test]
    fn native_attention_tail_late_arithmetic_failures_leave_lags_uncommitted() {
        let mut reader = synthetic_attention_tail_reader();
        let mut session = reader.start_native_scalar_attention_tail(5, 7).unwrap();
        let mut x = [0.0; Q];
        let mut residual = [0.0; H];
        x[..2].copy_from_slice(&[1.0, 2.0]);
        assert_eq!(session.step(&x, &residual).unwrap().position, 7);
        let prior = session.history_bf16_bits().to_vec();
        assert_ne!(prior[2 * H], 0);
        // No nonzero taps at channel 1: the F32 ShortConv stays finite,
        // but rounding the successful F32 projection to BF16 yields infinity.
        x[1] = f32::MAX;
        let err = session.step(&x, &residual).unwrap_err();
        assert!(
            err.to_string()
                .contains("non-finite native ShortConv or rounded history")
        );
        assert_eq!(session.next_position(), 8);
        assert_eq!(session.history_bf16_bits(), prior);
        // The F32 projection and BF16 narrowing both succeed on channel 0,
        // but its two-times current tap overflows during ShortConv.
        x[..2].copy_from_slice(&[2e38, 2.0]);
        let err = session.step(&x, &residual).unwrap_err();
        assert!(
            err.to_string()
                .contains("non-finite native ShortConv or rounded history")
        );
        assert_eq!(session.next_position(), 8);
        assert_eq!(session.history_bf16_bits(), prior);
        // Here ShortConv and BF16 history staging succeed; only the final
        // non-block residual add overflows. The staged history must not land.
        x[0] = 1e38;
        residual[0] = f32::MAX;
        let err = session.step(&x, &residual).unwrap_err();
        assert!(
            err.to_string()
                .contains("non-finite native attention tail residual")
        );
        assert_eq!(session.next_position(), 8);
        assert_eq!(session.history_bf16_bits(), prior);
        x[0] = 3.0;
        residual[0] = 0.0;
        let retry = session.step(&x, &residual).unwrap();
        assert_eq!(retry.output_projection[..2], [3.0, 2.0]);
        assert_eq!(retry.position, 8);
        assert_eq!(session.next_position(), 9);
        assert_ne!(session.history_bf16_bits(), prior);
    }

    #[test]
    fn native_controller_checks_last_matrix_before_weight_io() {
        use crate::strata_native_index::NativeScalarControllerKind;
        let mut tensors: Vec<_> = [
            ("down_weight", 64, 2 * H),
            ("gain_weight", H, 64),
            ("forget_weight", H, 64),
        ]
        .map(|(name, rows, cols)| Tensor {
            name: format!("model.llm.layers.6.controllers.attn.{name}"),
            format: "F32".to_owned(),
            shape: vec![rows as u64, cols as u64],
            offset: 0,
            bytes: (rows * cols * 4) as u64,
        })
        .into();
        tensors.last_mut().unwrap().shape.swap(0, 1);
        let mut reader = projection_reader(tensors);
        let profile = reader
            .load_native_scalar_loop_controller(6, NativeScalarControllerKind::Attention)
            .err()
            .unwrap();
        assert!(
            profile
                .to_string()
                .contains("unsupported native loop controller profile or layer")
        );
        reader.index.scalar_controller_profile = true;
        let geometry = reader
            .load_native_scalar_loop_controller(6, NativeScalarControllerKind::Attention)
            .err()
            .unwrap();
        assert!(
            geometry
                .to_string()
                .contains("invalid native loop controller matrix descriptor")
        );
    }

    #[test]
    fn native_depth_rejects_transposed_and_non_finite_split_query() {
        const BYTES: usize = 3 * H * 4;
        struct DepthQueryRead {
            reads: usize,
        }
        impl Read for DepthQueryRead {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                assert_eq!(self.reads, 0);
                assert_eq!(b.len(), BYTES);
                self.reads += 1;
                b.fill(0);
                b.last_chunk_mut::<4>()
                    .unwrap()
                    .copy_from_slice(&f32::NAN.to_le_bytes());
                Ok(b.len())
            }
        }
        impl Seek for DepthQueryRead {
            fn seek(&mut self, at: SeekFrom) -> io::Result<u64> {
                assert_eq!(at, SeekFrom::Start(4096));
                Ok(4096)
            }
        }
        let query = Tensor {
            name: "model.llm.attn_res.attn_queries.4".to_owned(),
            format: "F32".to_owned(),
            shape: vec![H as u64, 3],
            offset: 4096,
            bytes: BYTES as u64,
        };
        let zero = [0.0; H];
        let mut malformed = projection_reader(vec![query]);
        malformed.index.scalar_attention_tail_profile = true;
        let err = malformed
            .native_scalar_attention_depth(5, &[&zero], &zero)
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("invalid native depth residual query tensor")
        );
        let mut index = malformed.index;
        index.tensors[0].shape.swap(0, 1);
        let mut non_finite = NativeTensorReader {
            static_read_cache: None,
            source: DepthQueryRead { reads: 0 },
            index,
        };
        let err = non_finite
            .native_scalar_attention_depth(5, &[&zero], &zero)
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("non-finite native depth residual query weight")
        );
        assert_eq!(non_finite.source.reads, 1);
    }

    #[test]
    fn native_controller_rejects_nan_in_final_forget_lane_after_exact_reads() {
        use crate::strata_native_index::NativeScalarControllerKind;
        const RANGES: [(u64, usize); 3] = [
            (4096, 1_179_648),
            (2_000_000, 589_824),
            (3_000_000, 589_824),
        ];
        struct ControllerRead {
            seeks: usize,
            reads: usize,
        }
        impl Seek for ControllerRead {
            fn seek(&mut self, at: SeekFrom) -> io::Result<u64> {
                assert_eq!(self.seeks, self.reads);
                let (offset, _) = RANGES[self.seeks];
                assert_eq!(at, SeekFrom::Start(offset));
                self.seeks += 1;
                Ok(offset)
            }
        }
        impl Read for ControllerRead {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                assert_eq!(self.seeks, self.reads + 1);
                assert_eq!(b.len(), RANGES[self.reads].1);
                b.fill(0);
                if self.reads == 2 {
                    b.last_chunk_mut::<4>()
                        .unwrap()
                        .copy_from_slice(&f32::NAN.to_le_bytes());
                }
                self.reads += 1;
                Ok(b.len())
            }
        }
        let matrices = [
            ("down_weight", 64, 2 * H),
            ("gain_weight", H, 64),
            ("forget_weight", H, 64),
        ];
        let tensors = matrices
            .into_iter()
            .zip(RANGES)
            .map(|((name, rows, cols), (offset, bytes))| Tensor {
                name: format!("model.llm.layers.6.controllers.attn.{name}"),
                format: "F32".to_owned(),
                shape: vec![rows as u64, cols as u64],
                offset,
                bytes: bytes as u64,
            })
            .collect();
        let mut index = projection_reader(tensors).index;
        index.scalar_controller_profile = true;
        let mut reader = NativeTensorReader {
            static_read_cache: None,
            source: ControllerRead { seeks: 0, reads: 0 },
            index,
        };
        let err = reader
            .load_native_scalar_loop_controller(6, NativeScalarControllerKind::Attention)
            .err()
            .unwrap();
        assert!(
            err.to_string()
                .contains("non-finite native loop controller weight")
        );
        assert_eq!((reader.source.seeks, reader.source.reads), (3, 3));
    }

    #[test]
    fn native_cross_pass_rejects_last_descriptor_and_non_finite_selected_lane() {
        const WINDOW: usize = 2 * H * 4;
        const Q_AT: u64 = 4096;
        const KV_AT: u64 = 262_144;
        const LAST_WINDOW: u64 = (22 * H * 4) as u64;
        struct CrossPassRead {
            seeks: usize,
            reads: usize,
        }
        impl Seek for CrossPassRead {
            fn seek(&mut self, at: SeekFrom) -> io::Result<u64> {
                assert_eq!(self.seeks, self.reads);
                let offset = [Q_AT + LAST_WINDOW, KV_AT + LAST_WINDOW][self.seeks];
                assert_eq!(at, SeekFrom::Start(offset));
                self.seeks += 1;
                Ok(offset)
            }
        }
        impl Read for CrossPassRead {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                assert_eq!(self.seeks, self.reads + 1);
                assert_eq!(b.len(), WINDOW);
                b.fill(0);
                if self.reads == 1 {
                    b.last_chunk_mut::<4>()
                        .unwrap()
                        .copy_from_slice(&f32::NAN.to_le_bytes());
                }
                self.reads += 1;
                Ok(b.len())
            }
        }
        let tensors = [
            (
                "model.llm.middle_cycle_cross_pass_queries",
                Q_AT,
                vec![24, H as u64],
            ),
            (
                "model.llm.middle_cycle_cross_pass_kv_queries",
                KV_AT,
                vec![H as u64, 24],
            ),
        ]
        .map(|(name, offset, shape)| Tensor {
            name: name.to_owned(),
            format: "F32".to_owned(),
            shape,
            offset,
            bytes: (24 * H * 4) as u64,
        })
        .into();
        let zero = [0.0; H];
        let mut malformed = projection_reader(tensors);
        malformed.index.scalar_attention_tail_profile = true;
        malformed.index.scalar_controller_profile = true;
        let err = malformed
            .native_scalar_core_messages(17, &zero, &zero)
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("invalid native cross-pass query tensor")
        );
        let mut index = malformed.index;
        index.tensors[1].shape.swap(0, 1);
        let mut non_finite = NativeTensorReader {
            static_read_cache: None,
            source: CrossPassRead { seeks: 0, reads: 0 },
            index,
        };
        let err = non_finite
            .native_scalar_core_messages(17, &zero, &zero)
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("non-finite native cross-pass query weight")
        );
        assert_eq!((non_finite.source.seeks, non_finite.source.reads), (2, 2));
    }

    #[test]
    fn native_supported_token_profile_rejects_geometry_and_codec_before_weights() {
        let norm = |name: &str| Tensor {
            name: name.to_owned(),
            format: "F32".to_owned(),
            shape: vec![H as u64],
            offset: 0,
            bytes: (4 * H) as u64,
        };
        let embed = Tensor {
            name: "model.llm.embed.weight".to_owned(),
            format: "Q8_ROW".to_owned(),
            shape: vec![201024, H as u64],
            offset: 8192,
            bytes: (201024 * (H + 4) - 1) as u64,
        };
        let head = Tensor {
            name: "model.llm.unembed.weight".to_owned(),
            format: "F16".to_owned(),
            shape: vec![201024, H as u64],
            offset: 8192,
            bytes: (201024 * H * 2) as u64,
        };
        let mut reader = projection_reader(vec![
            norm("model.llm.embed_norm.weight"),
            norm("model.llm.norm.weight"),
            embed,
            head,
        ]);
        let cfg = serde_json::json!({"text_config": {
            "vocab_size": 201024, "unpadded_vocab_size": 200058, "hidden_size": H,
            "rms_norm_eps": 1e-6, "final_logit_softcapping": 30.0,
        }});
        reader.index.scalar_token_profile =
            super::super::token_boundaries::TokenProfile::from_config(Some(&cfg));
        let embedding = reader.read_native_text_embedding_scalar(0).unwrap_err();
        assert!(
            embedding
                .to_string()
                .contains("invalid native token matrix geometry")
        );
        let head = reader.eval_native_text_head_scalar(&[0.0; H]).unwrap_err();
        assert!(head.to_string().contains("unsupported native head codec"));
    }

    fn synthetic_head_reader(format: &str, width: usize) -> NativeTensorReader<NoWeights> {
        const PADDED: usize = 201024;
        let mut reader = projection_reader(vec![
            Tensor {
                name: "model.llm.norm.weight".to_owned(),
                format: "F32".to_owned(),
                shape: vec![H as u64],
                offset: 0,
                bytes: (4 * H) as u64,
            },
            Tensor {
                name: "model.llm.unembed.weight".to_owned(),
                format: format.to_owned(),
                shape: vec![PADDED as u64, H as u64],
                offset: 16_384,
                bytes: (PADDED * width) as u64,
            },
        ]);
        let cfg = serde_json::json!({"text_config": {
            "vocab_size": PADDED, "unpadded_vocab_size": 200058, "hidden_size": H,
            "rms_norm_eps": 1e-6, "final_logit_softcapping": 30.0,
        }});
        reader.index.scalar_token_profile =
            super::super::token_boundaries::TokenProfile::from_config(Some(&cfg));
        reader
    }

    #[test]
    fn native_public_head_rejects_supported_codecs_with_bad_extent_before_io() {
        for (format, width) in [("BF16", H * 2), ("S6_K", H / 256 * 198)] {
            let mut reader = synthetic_head_reader(format, width);
            reader.index.tensors[1].bytes -= 1;
            let short = reader.eval_native_text_head_scalar(&[0.0; H]).unwrap_err();
            assert!(
                short
                    .to_string()
                    .contains("invalid native token matrix geometry"),
                "{format}: {short}"
            );
        }
    }

    #[test]
    fn native_public_head_restarts_exact_plan_after_last_tile_read_failure() {
        use super::super::token_boundaries::MAX_NATIVE_HEAD_TILE_ROWS as TILE;
        const ROW: usize = H * 2;
        const VOCAB: usize = 200058;
        const HEAD_AT: u64 = 16_384;
        const TIED: [usize; 2] = [3, VOCAB - 1];

        struct HeadRead {
            block: usize,
            total: usize,
            seek_pending_read: bool,
            fail_last_once: bool,
        }
        impl Seek for HeadRead {
            fn seek(&mut self, target: SeekFrom) -> io::Result<u64> {
                assert!(!self.seek_pending_read);
                let expected = if self.block == 0 {
                    0
                } else {
                    HEAD_AT + ((self.block - 1) * TILE * ROW) as u64
                };
                assert_eq!(target, SeekFrom::Start(expected));
                self.seek_pending_read = true;
                Ok(expected)
            }
        }
        impl Read for HeadRead {
            fn read(&mut self, dest: &mut [u8]) -> io::Result<usize> {
                assert!(self.seek_pending_read);
                self.seek_pending_read = false;
                self.total += 1;
                if self.block == 0 {
                    assert_eq!(dest.len(), 4 * H);
                    for element in dest.as_chunks_mut::<4>().0 {
                        *element = 1.0_f32.to_le_bytes();
                    }
                    self.block += 1;
                } else {
                    let first = (self.block - 1) * TILE;
                    assert!(first < VOCAB, "padding request");
                    let rows = TILE.min(VOCAB - first);
                    assert_eq!(dest.len(), rows * ROW);
                    self.block += 1;
                    if first + rows == VOCAB {
                        assert!(rows < TILE, "fixture must cover a short tail tile");
                        self.block = 0;
                        if std::mem::take(&mut self.fail_last_once) {
                            return Err(io::Error::other(
                                "synthetic final native head tile failure",
                            ));
                        }
                    }
                    dest.fill(0);
                    for id in TIED
                        .into_iter()
                        .filter(|id| (first..first + rows).contains(id))
                    {
                        let at = (id - first) * ROW;
                        dest[at..at + 2].copy_from_slice(&0x3f80_u16.to_le_bytes());
                    }
                }
                Ok(dest.len())
            }
        }
        let mut reader = NativeTensorReader {
            static_read_cache: None,
            index: synthetic_head_reader("BF16", ROW).index,
            source: HeadRead {
                block: 0,
                total: 0,
                seek_pending_read: false,
                fail_last_once: true,
            },
        };
        let mut input = [0.0; H];
        input[0] = 1.0;
        let reads = 1 + VOCAB.div_ceil(TILE);
        let err = reader.eval_native_text_head_scalar(&input).unwrap_err();
        assert!(
            err.to_string()
                .contains("synthetic final native head tile failure")
        );
        assert_eq!(reader.source.total, reads);
        let retry = reader.eval_native_text_head_scalar(&input).unwrap();
        assert_eq!(reader.source.total, 2 * reads);
        assert_eq!(retry.winning_id, TIED[0]);
        assert_eq!(retry.scores.len(), VOCAB);
        let winner = retry.scores[TIED[0]];
        assert!(winner > 0.0);
        for (id, score) in retry.scores.iter().enumerate() {
            let expected = if TIED.contains(&id) { winner } else { 0.0 };
            assert_eq!(score.to_bits(), expected.to_bits(), "score {id}");
        }
    }

    #[test]
    fn native_projection_bfloat16_alias_matches_canonical_row_plan() {
        for format in ["BF16", "bfloat16"] {
            let reader = projection_reader(vec![Tensor {
                name: "model.llm.layers.5.attn.wq_du.weight".to_owned(),
                format: format.to_owned(),
                shape: vec![Q as u64, H as u64],
                offset: 4096,
                bytes: (Q * H * 2) as u64,
            }]);
            let matrix = reader
                .projection_matrix("model.llm.layers.5", "wq_du.weight", Q)
                .unwrap();
            assert!(matches!(matrix.layout, Layout::Bfloat));
            assert_eq!((matrix.at, matrix.size, matrix.rows), (4096, Q * H * 2, Q));
        }
    }

    #[test]
    fn malformed_last_global_matrix_is_rejected_before_any_weight_request() {
        let mut tensors: Vec<_> = ["q", "k", "v"]
            .map(|name| Tensor {
                name: format!("model.llm.layers.5.{name}_input_norm.weight"),
                format: "F32".to_owned(),
                shape: vec![H as u64],
                offset: 0,
                bytes: (4 * H) as u64,
            })
            .into();
        tensors.extend(
            [
                ("wq_du.weight", Q),
                ("wk_dv.weight", KV),
                ("wv_dv.weight", KV),
                ("wr_du.weight", HEADS * REL_DIM),
                ("attn_sink_proj.weight", HEADS),
                ("gate_attn.weight", Q),
                ("k_sconv.weight_proj", KV_HEADS * TAPS),
                ("v_sconv.weight_proj", KV_HEADS * TAPS),
            ]
            .map(|(name, rows)| Tensor {
                name: format!("model.llm.layers.5.attn.{name}"),
                format: "F32".to_owned(),
                shape: vec![rows as u64, H as u64],
                offset: 0,
                bytes: (rows * 4 * H) as u64,
            }),
        );
        tensors.last_mut().unwrap().bytes -= 1;
        let mut reader = projection_reader(tensors);
        let x = [0.0; H];
        let err = reader
            .eval_native_attention_projections_scalar(
                5,
                NativeAttentionInputs::Split {
                    query: &x,
                    key: &x,
                    value: &x,
                },
            )
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("invalid native attention projection geometry")
        );
    }
}
