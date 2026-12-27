// spec: inkling2-repeat-entry-controller-01
//! Stateless first repeat-entry messages and four folded layer-six controllers.
//! This does not run attention, open a second-pass cache, or produce a token.
use super::{
    bad,
    layer_zero::depth_mix,
    swa::{HIDDEN, dense, finite, read, rms},
};
use crate::{
    Backend, Result,
    gguf::{Index, Kind, Metadata, TensorSpan},
};
use std::io::{Read, Seek};

const RANK: u64 = 64;
const EPS: f32 = 1e-6;
const LAYER: u32 = 6;

struct Controller<'a> {
    down: &'a TensorSpan,
    gain: &'a TensorSpan,
    forget: &'a TensorSpan,
}

pub struct RepeatEntry6<'a> {
    current_query: &'a TensorSpan,
    message_queries: &'a TensorSpan,
    controllers: [Controller<'a>; 4],
}

pub struct RepeatEntryInputs<'a> {
    pub embedding: &'a [f32],
    pub prelude: &'a [f32],
    pub previous_first_block: &'a [f32],
    pub previous_pass_output: &'a [f32],
    /// Supplied explicitly: the MLP input cannot be inferred before attention.
    pub mlp_current: &'a [f32],
}

pub struct ControlledBranch {
    pub weights: [f32; 2],
    pub message: Vec<f32>,
    pub current: Vec<f32>,
    pub rank_state: Vec<f32>,
    pub gain: Vec<f32>,
    pub forget: Vec<f32>,
    pub output: Vec<f32>,
}

impl<'a> RepeatEntry6<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        if index.architecture() != Some("inkling2_loop") {
            return Err(bad("expected a packed Inkling loop checkpoint"));
        }
        for (key, value) in [
            ("loop.start", 6),
            ("loop.end", 18),
            ("loop.count", 3),
            ("loop.gate_rank", RANK as u32),
            ("attn_res.block_size", 6),
            ("embedding_length", HIDDEN as u32),
        ] {
            if index.metadata.get(&format!("inkling2_loop.{key}")) != Some(&Metadata::U32(value)) {
                return Err(bad(format_args!("unsupported repeat-entry {key}")));
            }
        }
        let get = |suffix: &str, shape: &[u64]| {
            let name = format!("blk.{LAYER}.{suffix}");
            match index.tensors.get(&name) {
                Some(t) if t.kind() == Kind::F32 && t.shape() == shape => Ok(t),
                _ => Err(bad(format_args!("invalid or missing {name}"))),
            }
        };
        let h = HIDDEN as u64;
        let ctrl = |branch| -> Result<Controller<'a>> {
            let tensor =
                |name, shape: &[u64]| get(&format!("loop_{branch}_ctrl_{name}.weight"), shape);
            Ok(Controller {
                down: tensor("down", &[2 * h, RANK])?,
                gain: tensor("gain", &[RANK, h])?,
                forget: tensor("forget", &[RANK, h])?,
            })
        };
        Ok(Self {
            current_query: get("attn_res_query.weight", &[h])?,
            message_queries: get("loop_msg_query.weight", &[h, 4])?,
            controllers: [ctrl("q")?, ctrl("k")?, ctrl("v")?, ctrl("ffn")?],
        })
    }

    /// Branch order: Q, K, V, then MLP. The MLP input is caller-supplied.
    pub fn forward(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        inputs: RepeatEntryInputs<'_>,
    ) -> Result<[ControlledBranch; 4]> {
        for state in [
            inputs.embedding,
            inputs.prelude,
            inputs.previous_first_block,
            inputs.previous_pass_output,
            inputs.mlp_current,
        ] {
            if state.len() != HIDDEN {
                return Err(bad("wrong repeat-entry state width"));
            }
            finite(state)?;
        }
        let (_, attn) = depth_mix(
            inputs.embedding,
            inputs.prelude,
            &read(self.current_query, file)?,
        )?;
        let queries = read(self.message_queries, file)?;
        let [q, k, v, mlp] = queries.as_chunks::<HIDDEN>().0 else {
            return Err(bad("wrong loop message query layout"));
        };
        let mut state = |i: usize, query: &[f32], current: &[f32]| -> Result<ControlledBranch> {
            let (weights, message) = depth_mix(
                inputs.previous_first_block,
                inputs.previous_pass_output,
                query,
            )?;
            let mut normalized = Vec::with_capacity(2 * HIDDEN);
            normalized.extend_from_slice(current);
            normalized.extend_from_slice(&message);
            let (first, second) = normalized.split_at_mut(HIDDEN);
            rms(first, None, EPS)?;
            rms(second, None, EPS)?;
            let ctrl = &self.controllers[i];
            let rank_state = dense(ctrl.down, file, backend, &normalized)?;
            let gain: Vec<_> = dense(ctrl.gain, file, backend, &rank_state)?
                .into_iter()
                .map(f32::tanh)
                .collect();
            let forget: Vec<_> = dense(ctrl.forget, file, backend, &rank_state)?
                .into_iter()
                .map(f32::tanh)
                .collect();
            let output: Vec<_> = (0..HIDDEN)
                .map(|j| (1.0 - forget[j]) * current[j] + gain[j] * message[j])
                .collect();
            finite(&output)?;
            Ok(ControlledBranch {
                weights,
                message,
                current: current.to_vec(),
                rank_state,
                gain,
                forget,
                output,
            })
        };
        Ok([
            state(0, q, &attn)?,
            state(1, k, &attn)?,
            state(2, v, &attn)?,
            state(3, mlp, inputs.mlp_current)?,
        ])
    }
}
