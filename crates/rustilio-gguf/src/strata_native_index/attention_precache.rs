//! Causal native scalar K/V ShortConv and Q/K/R/V preparation before cache I/O.

use std::io::{Read, Seek};

use crate::Result;

use super::attention_projection::{
    HEAD_DIM, HEADS, KV, KV_HEADS, LAYERS, NativeAttentionInputs, NativeScalarAttentionProjections,
    REL_DIM, TAPS,
};
use super::lag_stage::NativeScalarLagStage;
use super::mlp_boundary::{rms, tagged_bf16, widen};
use super::{Kind, NativeSourceBinding, NativeTensorReader, invalid};

const LOG_FLOOR: u32 = 8192;
const LOG_ALPHA: f32 = 0.1;
const QK_CLIP: f32 = 22.627_417;
const REL_CLIP: f32 = 8.0;
const LAST_POSITION: u32 = i32::MAX as u32 - 1;
const LAGS: usize = TAPS - 1;

pub(super) fn supports_precache_profile(config: Option<&serde_json::Value>) -> bool {
    config.and_then(|c| c.get("text_config")).is_some_and(|c| {
        let matches = |key: &str, x: f32| {
            c.get(key)
                .and_then(serde_json::Value::as_f64)
                .is_some_and(|v| (v as f32).to_bits() == x.to_bits())
        };
        matches("qk_l2_clip_threshold", QK_CLIP)
            && matches("rel_l2_clip_threshold", REL_CLIP)
            && matches("log_scaling_alpha", LOG_ALPHA)
            && c.get("log_scaling_n_floor")
                .and_then(serde_json::Value::as_u64)
                == Some(LOG_FLOOR.into())
            && c.get("use_value_norm_no_gamma")
                .and_then(serde_json::Value::as_bool)
                == Some(true)
    })
}

/// One position at the pre-cache boundary. Neither cache format conversion nor
/// relative-position bias / attention have been applied. Sink and gate pass through.
#[derive(Debug)]
pub struct NativeScalarPrecacheStep {
    pub position: u32,
    pub tau: f32,
    pub key_convolved: Vec<f32>,
    pub value_convolved: Vec<f32>,
    pub query: Vec<f32>,
    pub relative: Vec<f32>,
    pub key: Vec<f32>,
    pub value: Vec<f32>,
    pub sink: Vec<f32>,
    pub gate: Vec<f32>,
}

/// One zero-initialized stream/physical-layer session. Hold a separate session
/// for a different visit; this layer does not map visits, slots or KV pages.
pub struct NativeScalarPrecacheSession<'a, R> {
    reader: &'a mut NativeTensorReader<R>,
    core: NativeScalarPrecacheCore,
}

pub(super) struct NativeScalarPrecacheCore {
    source_binding: NativeSourceBinding,
    layer: usize,
    local: bool,
    position: u32,
    key_taps: Vec<f32>,
    value_taps: Vec<f32>,
    query_scale: Vec<f32>,
    relative_scale: Vec<f32>,
    key_history: Vec<u16>,
    value_history: Vec<u16>,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Start with zero K/V lags at the caller's first absolute position. A
    /// nonzero origin does not restore any earlier tokens or cache state.
    pub fn start_native_scalar_precache(
        &mut self,
        layer: usize,
        first_position: u32,
    ) -> Result<NativeScalarPrecacheSession<'_, R>> {
        let core = self.load_native_scalar_precache_core(layer, first_position)?;
        Ok(NativeScalarPrecacheSession { reader: self, core })
    }

    pub(super) fn load_native_scalar_precache_core(
        &mut self,
        layer: usize,
        first_position: u32,
    ) -> Result<NativeScalarPrecacheCore> {
        if !matches!(
            self.index.kind,
            Kind::Text {
                physical_layers: LAYERS,
                ..
            }
        ) || layer >= LAYERS
            || !self.index.scalar_precache_profile
            || first_position > LAST_POSITION
        {
            return Err(invalid(
                "unsupported native pre-cache profile, layer or position",
            ));
        }
        let local = self
            .index
            .scalar_attention_profile
            .as_ref()
            .ok_or_else(|| invalid("unsupported native attention profile"))?
            .is_local(layer);
        let prefix = format!("model.llm.layers.{layer}.attn");
        let [ks, vs] = if local {
            ["k_sconv.weight", "v_sconv.weight"]
        } else {
            ["k_sconv.static_w", "v_sconv.static_w"]
        };
        let taps = if local {
            vec![KV as u64, 1, TAPS as u64]
        } else {
            vec![TAPS as u64, KV as u64]
        };
        let q_shape = [HEADS as u64, HEAD_DIM as u64];
        let r_shape = [HEADS as u64, REL_DIM as u64];
        let mut reads = Vec::new();
        for (name, shape, elements) in [
            (ks, taps.as_slice(), KV * TAPS),
            (vs, taps.as_slice(), KV * TAPS),
            ("q_l2_clip.scale", &q_shape[..], HEADS * HEAD_DIM),
            ("rel_l2_clip.scale", &r_shape[..], HEADS * REL_DIM),
        ] {
            let qualified = format!("{prefix}.{name}");
            if !self.is_exact_f32_tensor(&qualified, shape, elements) {
                return Err(invalid("invalid native pre-cache static tensor"));
            }
            reads.push((qualified, elements));
        }
        let mut weights = Vec::new();
        for (name, n) in reads {
            let values = self.read_fp32(&name, 0, n)?;
            if values.iter().any(|x| !x.is_finite()) {
                return Err(invalid("non-finite native pre-cache static weight"));
            }
            weights.push(values);
        }
        let [mut key_taps, mut value_taps, query_scale, relative_scale]: [Vec<f32>; 4] =
            weights.try_into().expect("four preflighted static tensors");
        if !local {
            key_taps = reverse_transpose(&key_taps);
            value_taps = reverse_transpose(&value_taps);
        }
        Ok(NativeScalarPrecacheCore {
            source_binding: self.index.source_binding.clone(),
            layer,
            local,
            position: first_position,
            key_taps,
            value_taps,
            query_scale,
            relative_scale,
            key_history: vec![0; LAGS * KV],
            value_history: vec![0; LAGS * KV],
        })
    }
}

impl<R: Read + Seek> NativeScalarPrecacheSession<'_, R> {
    /// Return the next absolute position. It advances only after both lag
    /// buffers and the full output have been staged successfully.
    pub fn next_position(&self) -> u32 {
        self.core.next_position()
    }

    /// Native BF16 K and V lag bits, in `[oldest, middle, newest]` order.
    pub fn history_bf16_bits(&self) -> [&[u16]; 2] {
        self.core.history_bf16_bits()
    }

    /// Evaluate caller-provided pre-projection inputs on this reader/layer and
    /// prepare one position. Any error leaves both lags and position unchanged.
    pub fn step(&mut self, inputs: NativeAttentionInputs<'_>) -> Result<NativeScalarPrecacheStep> {
        Ok(self.prepare(inputs)?.commit())
    }

    /// Prepare an output and both K/V lag deltas without advancing the session.
    pub fn prepare(
        &mut self,
        inputs: NativeAttentionInputs<'_>,
    ) -> Result<NativeScalarLagStage<'_, NativeScalarPrecacheStep, 2>> {
        self.core.prepare(self.reader, inputs)
    }
}

impl NativeScalarPrecacheCore {
    pub(super) fn next_position(&self) -> u32 {
        self.position
    }
    pub(super) fn history_bf16_bits(&self) -> [&[u16]; 2] {
        [&self.key_history, &self.value_history]
    }
    pub(super) fn prepare<R: Read + Seek>(
        &mut self,
        reader: &mut NativeTensorReader<R>,
        inputs: NativeAttentionInputs<'_>,
    ) -> Result<NativeScalarLagStage<'_, NativeScalarPrecacheStep, 2>> {
        self.source_binding.check(&reader.index.source_binding)?;
        if self.position > LAST_POSITION {
            return Err(invalid("native pre-cache position overflow"));
        }
        let NativeScalarAttentionProjections {
            mut query,
            key_raw,
            value_raw,
            mut relative_raw,
            sink,
            gate,
            global_taps,
            ..
        } = reader.eval_native_attention_projections_scalar(self.layer, inputs)?;
        let (kd, vd) = match global_taps.as_ref() {
            Some([k, v]) => (Some(k.as_slice()), Some(v.as_slice())),
            None => (None, None),
        };
        let (key_convolved, key_newest) =
            convolve::<KV>(&key_raw, &self.key_taps, kd, &self.key_history)?;
        let (value_convolved, value_newest) =
            convolve::<KV>(&value_raw, &self.value_taps, vd, &self.value_history)?;
        let mut key = key_convolved.clone();
        let mut value = Vec::with_capacity(KV);
        let tau = if self.local {
            1.0
        } else {
            1.0 + LOG_ALPHA * (((self.position + 1) as f32 / LOG_FLOOR as f32).max(1.0)).ln()
        };
        for (chunk, s) in query
            .as_chunks_mut::<HEAD_DIM>()
            .0
            .iter_mut()
            .zip(self.query_scale.as_chunks::<HEAD_DIM>().0)
        {
            clip(chunk, Some(s), QK_CLIP)?;
            for x in chunk {
                *x *= tau;
            }
        }
        for (chunk, s) in relative_raw
            .as_chunks_mut::<REL_DIM>()
            .0
            .iter_mut()
            .zip(self.relative_scale.as_chunks::<REL_DIM>().0)
        {
            clip(chunk, Some(s), REL_CLIP)?;
            for x in chunk {
                *x *= tau;
            }
        }
        for chunk in key.as_chunks_mut::<HEAD_DIM>().0 {
            clip(chunk, None, QK_CLIP)?;
        }
        for chunk in value_convolved.as_chunks::<HEAD_DIM>().0 {
            value.extend(rms(chunk, &[1.0; HEAD_DIM])?);
        }
        if query.iter().chain(&relative_raw).any(|x| !x.is_finite()) {
            return Err(invalid("non-finite native pre-cache tau result"));
        }
        let output = NativeScalarPrecacheStep {
            position: self.position,
            tau,
            key_convolved,
            value_convolved,
            query,
            relative: relative_raw,
            key,
            value,
            sink,
            gate,
        };
        Ok(NativeScalarLagStage::new(
            output,
            [
                (&mut self.key_history, key_newest),
                (&mut self.value_history, value_newest),
            ],
            Some(&mut self.position),
        ))
    }
}

fn reverse_transpose(weights: &[f32]) -> Vec<f32> {
    (0..KV)
        .flat_map(|ch| (0..TAPS).rev().map(move |lag| weights[lag * KV + ch]))
        .collect()
}

pub(super) fn convolve<const WIDTH: usize>(
    cur: &[f32],
    stat: &[f32],
    dynamic: Option<&[f32]>,
    history: &[u16],
) -> Result<(Vec<f32>, Vec<u16>)> {
    let scale = if dynamic.is_some() {
        1.0 / 3.0
    } else {
        1.0 / 5.0f32.sqrt()
    };
    let mut output = Vec::with_capacity(WIDTH);
    let mut newest = Vec::with_capacity(WIDTH);
    for (i, (&x, sw)) in cur.iter().zip(stat.as_chunks::<TAPS>().0).enumerate() {
        let h0 = widen(history[i]);
        let h1 = widen(history[WIDTH + i]);
        let h2 = widen(history[2 * WIDTH + i]);
        let mut acc = ((h0 * sw[0] + h1 * sw[1]) + h2 * sw[2]) + x * sw[3];
        if let Some(taps) = dynamic {
            let dt = taps.as_chunks::<TAPS>().0[i / HEAD_DIM];
            acc += ((x * dt[0] + h2 * dt[1]) + h1 * dt[2]) + h0 * dt[3];
        }
        let value = (x + acc) * scale;
        let rounded = tagged_bf16(x);
        if !value.is_finite() || !widen(rounded).is_finite() {
            return Err(invalid("non-finite native ShortConv or rounded history"));
        }
        output.push(value);
        newest.push(rounded);
    }
    Ok((output, newest))
}

fn clip<const N: usize>(xs: &mut [f32; N], scale: Option<&[f32; N]>, threshold: f32) -> Result<()> {
    let mut square = 0.0;
    for (i, v) in xs.iter_mut().enumerate() {
        if let Some(s) = scale {
            *v *= s[i];
        }
        square += *v * *v;
    }
    if !square.is_finite() {
        return Err(invalid("non-finite native pre-cache L2 energy"));
    }
    let factor = (threshold / (square.sqrt() + 1e-6)).min(1.0);
    for v in xs {
        *v *= factor;
    }
    Ok(())
}

const _: () = assert!(KV == KV_HEADS * HEAD_DIM);
