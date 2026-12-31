//! Source-bound native MLP boundary for one causal position at a time.

use std::io::{Read, Seek};

use crate::Result;

use super::expert_rows::SCALAR_HIDDEN as HIDDEN;
use super::lag_stage::NativeScalarLagStage;
use super::{NativeRoutedExpertOutput, NativeSourceBinding, NativeTensorReader, invalid};

const EPS: f32 = 1e-6;
const TAPS: usize = 4;
const LAGS: usize = TAPS - 1;

pub(super) fn supports_mlp_profile(config: Option<&serde_json::Value>) -> bool {
    config.and_then(|c| c.get("text_config")).is_some_and(|c| {
        c.get("sconv_kernel_size")
            .and_then(serde_json::Value::as_u64)
            == Some(TAPS as u64)
            && c.get("rms_norm_eps").and_then(serde_json::Value::as_f64) == Some(1e-6)
    })
}

/// Per-stream static MLP ShortConv state for one native physical layer.
/// The borrow prevents moving this state to another reader or physical layer.
/// This does not assign a virtual visit or manage a model's slot/visit histories.
pub struct NativeScalarMlpSession<'a, R> {
    reader: &'a mut NativeTensorReader<R>,
    core: NativeScalarMlpCore,
}

pub(super) struct NativeScalarMlpCore {
    source_binding: NativeSourceBinding,
    physical_layer: usize,
    norm: Vec<f32>,
    taps: Vec<f32>,
    history: Vec<u16>,
}

/// Fully accepted native MLP-boundary step for one caller-provided position.
#[derive(Debug)]
pub struct NativeScalarMlpStep {
    /// Output of the native MLP RMS normalization.
    pub normalized: Vec<f32>,
    /// Tagged scalar router and reduced expert output before ShortConv.
    pub routed: NativeRoutedExpertOutput,
    /// Static four-tap ShortConv output, before the residual add.
    pub convolved: Vec<f32>,
    /// Residual plus static ShortConv output.
    pub values: Vec<f32>,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Open a zero-history native MLP boundary bound to this reader and layer.
    /// Validates both F32 tensor descriptors and the router descriptors first, then requests
    /// the layer's norm weights and static conv taps as two logical spans.
    /// Adapter prefetching is outside this bound. This only binds one layer and
    /// stream; start separate histories for separate causal visits. The
    /// session exclusively borrows the reader for its lifetime.
    pub fn start_native_scalar_mlp(
        &mut self,
        physical_layer: usize,
    ) -> Result<NativeScalarMlpSession<'_, R>> {
        let core = self.load_native_scalar_mlp_core(physical_layer)?;
        Ok(NativeScalarMlpSession { reader: self, core })
    }

    pub(super) fn load_native_scalar_mlp_core(
        &mut self,
        physical_layer: usize,
    ) -> Result<NativeScalarMlpCore> {
        if !self.index.scalar_mlp_profile {
            return Err(invalid(
                "unsupported native scalar MLP normalization or convolution profile",
            ));
        }
        self.checked_routing_tensors(physical_layer)?;
        let prefix = format!("model.llm.layers.{physical_layer}");
        let norm_name = format!("{prefix}.mlp_norm.weight");
        let conv_name = format!("{prefix}.mlp_sconv.weight");
        if !self.is_exact_f32_tensor(&norm_name, &[HIDDEN as u64], HIDDEN)
            || !self.is_exact_f32_tensor(
                &conv_name,
                &[HIDDEN as u64, 1, TAPS as u64],
                HIDDEN * TAPS,
            )
        {
            return Err(invalid(
                "missing or invalid native F32 MLP norm or convolution tensor",
            ));
        }
        let norm = self.read_fp32(&norm_name, 0, HIDDEN)?;
        let taps = self.read_fp32(&conv_name, 0, HIDDEN * TAPS)?;
        if norm.iter().chain(&taps).any(|v| !v.is_finite()) {
            return Err(invalid("non-finite native MLP norm or convolution weights"));
        }
        Ok(NativeScalarMlpCore {
            source_binding: self.index.source_binding.clone(),
            physical_layer,
            norm,
            taps,
            history: vec![0; LAGS * HIDDEN],
        })
    }
}

impl<R: Read + Seek> NativeScalarMlpSession<'_, R> {
    /// Advance one controlled position with a pre-RMS MLP input after AttnRes
    /// mixing and the MLP controller when present, plus a separate FP32 residual.
    /// The session does not run attention, AttnRes or the controller.
    /// The three BF16 lags advance only after all weights, experts, convolution
    /// and residual have been checked; a failed step leaves history unchanged.
    pub fn step(&mut self, pre_norm: &[f32], residual: &[f32]) -> Result<NativeScalarMlpStep> {
        Ok(self.prepare(pre_norm, residual)?.commit())
    }

    /// Prepare the MLP output and lag delta without changing accepted lags.
    pub fn prepare(
        &mut self,
        pre_norm: &[f32],
        residual: &[f32],
    ) -> Result<NativeScalarLagStage<'_, NativeScalarMlpStep, 1>> {
        self.core.prepare(self.reader, pre_norm, residual)
    }

    /// Three stored lags in `[oldest, middle, newest]` order, as BF16 bits.
    pub fn history_bf16_bits(&self) -> &[u16] {
        self.core.history_bf16_bits()
    }
}

impl NativeScalarMlpCore {
    pub(super) fn history_bf16_bits(&self) -> &[u16] {
        &self.history
    }
    pub(super) fn prepare<R: Read + Seek>(
        &mut self,
        reader: &mut NativeTensorReader<R>,
        pre_norm: &[f32],
        residual: &[f32],
    ) -> Result<NativeScalarLagStage<'_, NativeScalarMlpStep, 1>> {
        self.source_binding.check(&reader.index.source_binding)?;
        if pre_norm.len() != HIDDEN
            || residual.len() != HIDDEN
            || pre_norm.iter().chain(residual).any(|p| !p.is_finite())
        {
            return Err(invalid("native MLP requires two finite hidden vectors"));
        }
        let normalized = rms(pre_norm, &self.norm)?;
        let routed =
            reader.eval_native_routed_experts_scalar_fp32(self.physical_layer, &normalized)?;
        let (convolved, values, newest) =
            convolve(&routed.values, residual, &self.taps, &self.history)?;
        let output = NativeScalarMlpStep {
            normalized,
            routed,
            convolved,
            values,
        };
        Ok(NativeScalarLagStage::new(
            output,
            [(&mut self.history, newest)],
            None,
        ))
    }
}

pub(super) fn rms(input: &[f32], weights: &[f32]) -> Result<Vec<f32>> {
    rms_impl(input, Some(weights))
}

pub(super) fn rms_unweighted(input: &[f32]) -> Result<Vec<f32>> {
    rms_impl(input, None)
}

fn rms_impl(input: &[f32], weights: Option<&[f32]>) -> Result<Vec<f32>> {
    let mut ss = 0.0;
    for &v in input {
        ss += v * v;
    }
    if !ss.is_finite() {
        return Err(invalid("non-finite native RMS energy"));
    }
    let inv = 1.0 / (ss / input.len() as f32 + EPS).sqrt();
    // Tagged native CPU association differs from the GGUF path.
    let y: Vec<_> = match weights {
        Some(w) => input.iter().zip(w).map(|(&x, &w)| (x * inv) * w).collect(),
        None => input.iter().map(|&x| x * inv).collect(),
    };
    if y.iter().any(|v| !v.is_finite()) {
        return Err(invalid("non-finite native normalized input"));
    }
    Ok(y)
}

pub(super) fn widen(u: u16) -> f32 {
    f32::from_bits(u32::from(u) << 16)
}

pub(super) fn tagged_bf16(v: f32) -> u16 {
    let bits = v.to_bits();
    ((bits + (0x7fff + ((bits >> 16) & 1))) >> 16) as u16
}

type MlpTail = (Vec<f32>, Vec<f32>, Vec<u16>);

fn convolve(current: &[f32], residual: &[f32], taps: &[f32], history: &[u16]) -> Result<MlpTail> {
    let scale = 1.0 / 5.0f32.sqrt();
    let mut convolved = Vec::with_capacity(HIDDEN);
    let mut values = Vec::with_capacity(HIDDEN);
    let mut newest = Vec::with_capacity(HIDDEN);
    for (i, (&x, wt)) in current.iter().zip(taps.as_chunks::<TAPS>().0).enumerate() {
        let a = widen(history[i]) * wt[0];
        let b = widen(history[HIDDEN + i]) * wt[1];
        let c = widen(history[2 * HIDDEN + i]) * wt[2];
        let d = x * wt[3];
        let acc = ((a + b) + c) + d;
        let conv = (x + acc) * scale;
        let value = residual[i] + conv;
        let rounded = tagged_bf16(x);
        if !conv.is_finite() || !value.is_finite() || !widen(rounded).is_finite() {
            return Err(invalid(
                "non-finite native MLP convolution, residual or rounded history",
            ));
        }
        convolved.push(conv);
        values.push(value);
        newest.push(rounded);
    }
    Ok((convolved, values, newest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_mlp_requires_explicit_tagged_rms_and_tap_profile() {
        let correct =
            serde_json::json!({"text_config":{"rms_norm_eps":1e-6,"sconv_kernel_size":4}});
        assert!(supports_mlp_profile(Some(&correct)));
        assert!(!supports_mlp_profile(None));
        for (field, value) in [
            ("rms_norm_eps", serde_json::json!(1e-5)),
            ("sconv_kernel_size", serde_json::json!(3)),
        ] {
            let mut altered = correct.clone();
            altered["text_config"][field] = value;
            assert!(!supports_mlp_profile(Some(&altered)), "{field}");
            altered["text_config"]
                .as_object_mut()
                .unwrap()
                .remove(field);
            assert!(!supports_mlp_profile(Some(&altered)), "{field}");
        }
    }

    #[test]
    fn native_mlp_tail_rounds_ties_even_and_stages_before_return() {
        let mut current = [0.0; HIDDEN];
        current[0] = f32::from_bits(0x3f80_8000);
        current[1] = f32::from_bits(0x3f81_8000);
        let mut lags = [0; LAGS * HIDDEN];
        for (row, value) in lags
            .as_chunks_mut::<HIDDEN>()
            .0
            .iter_mut()
            .zip([1., 2., 3.])
        {
            row[..2].fill(tagged_bf16(value));
        }
        let taps = [1.0, 2.0, 3.0, 4.0].repeat(HIDDEN);
        let (conv, res, new) = convolve(&current, &[0.5; HIDDEN], &taps, &lags).unwrap();
        assert_eq!(&new[..2], &[0x3f80, 0x3f82]);
        assert_eq!(
            conv[0],
            (current[0] + ((1.0 + 4.0) + 9.0) + 4.0 * current[0]) * (1.0 / 5.0f32.sqrt())
        );
        assert_eq!(res[0], 0.5 + conv[0]);
        current[HIDDEN - 1] = f32::MAX;
        assert!(convolve(&current, &[0.0; HIDDEN], &[0.0; TAPS * HIDDEN], &lags).is_err());
        assert!(rms(&[f32::MAX; HIDDEN], &[1.0; HIDDEN]).is_err());
    }
}
