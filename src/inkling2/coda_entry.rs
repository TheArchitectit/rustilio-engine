//! Controlled first Inkling coda visit, physical layer 18 only.
//! This operator accepts explicit predecessor banks and does not run repeated passes.
use super::{
    MoeOutput, PackedMoe, bad,
    output_head::depth_mix,
    swa::{HIDDEN, History, PackedAttention, SwaOutput, finite, read, rms},
};
use crate::{
    Backend, Result,
    gguf::{Index, Kind, Metadata, TensorSpan},
};
use std::io::{Read, Seek};

const PHYSICAL: u32 = 18;

pub struct CodaEntryInput<'a> {
    pub embedding: &'a [f32],
    pub prelude: &'a [f32],
    pub later_core_boundary: &'a [f32],
    pub current: &'a [f32],
}

pub struct CodaEntryOutput {
    pub attention_mix: [f32; 4],
    pub attention_in: Vec<f32>,
    pub attention: SwaOutput,
    pub new_boundary: Vec<f32>,
    pub mlp_mix: [f32; 5],
    pub mlp_input: Vec<f32>,
    pub experts: MoeOutput,
    pub mlp_post: Vec<f32>,
    pub hidden: Vec<f32>,
}

pub struct CodaEntry18<'a> {
    attn: PackedAttention<'a>,
    moe: PackedMoe<'a>,
    attn_query: &'a TensorSpan,
    mlp_query: &'a TensorSpan,
    mlp_norm: &'a TensorSpan,
    mlp_taps: &'a TensorSpan,
    mlp_history: History,
    eps: f32,
}

impl<'a> CodaEntry18<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        for (name, expected) in [
            ("loop.start", 6),
            ("loop.end", PHYSICAL),
            ("loop.count", 3),
            ("block_count", 24),
            ("attn_res.block_size", 6),
        ] {
            if index.metadata.get(&format!("inkling2_loop.{name}"))
                != Some(&Metadata::U32(expected))
            {
                return Err(bad("unsupported first coda visit schedule"));
            }
        }
        let eps = match index
            .metadata
            .get("inkling2_loop.attention.layer_norm_rms_epsilon")
        {
            Some(Metadata::F32(x)) if x.is_finite() && *x > 0.0 => *x,
            _ => return Err(bad("invalid coda RMS epsilon")),
        };
        let t = |suffix, shape: &[u64]| {
            let name = format!("blk.{PHYSICAL}.{suffix}");
            index
                .tensors
                .get(&name)
                .filter(|t| t.kind() == Kind::F32 && t.shape() == shape)
                .ok_or_else(|| bad(format_args!("missing or invalid {name}")))
        };
        Ok(Self {
            attn: PackedAttention::bind_coda_entry(index)?,
            moe: PackedMoe::bind(index, PHYSICAL)?,
            attn_query: t("attn_res_query.weight", &[HIDDEN as u64])?,
            mlp_query: t("ffn_res_query.weight", &[HIDDEN as u64])?,
            mlp_norm: t("ffn_norm.weight", &[HIDDEN as u64])?,
            mlp_taps: t("ffn_post_conv.weight", &[4, HIDDEN as u64])?,
            mlp_history: History::default(),
            eps,
        })
    }

    pub fn position(&self) -> usize {
        self.attn.position()
    }

    /// Commit one causal position only after attention, MLP, and convolution all succeed.
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: CodaEntryInput<'_>,
    ) -> Result<CodaEntryOutput> {
        let CodaEntryInput {
            embedding,
            prelude,
            later_core_boundary,
            current,
        } = input;
        for state in [embedding, prelude, later_core_boundary, current] {
            if state.len() != HIDDEN {
                return Err(bad("invalid coda boundary state width"));
            }
            finite(state)?;
        }
        let (attention_mix, attention_in) = depth_mix(
            [embedding, prelude, later_core_boundary, current],
            &read(self.attn_query, file)?,
        )?;
        let attn = self.attn.stage_mixed(
            file,
            backend,
            embedding.to_vec(),
            attention_in.clone(),
            None,
        )?;
        // At physical layer 18 the prior current becomes a depth snapshot, not an additive attention residual.
        let attention_current = &attn.output.post_convolution;
        let (mlp_mix, mut mlp_input) = depth_mix(
            [
                embedding,
                prelude,
                later_core_boundary,
                current,
                attention_current,
            ],
            &read(self.mlp_query, file)?,
        )?;
        rms(&mut mlp_input, Some(&read(self.mlp_norm, file)?), self.eps)?;
        let experts = self.moe.forward(file, backend, &mlp_input)?;
        let mlp_post = self
            .mlp_history
            .preview(&read(self.mlp_taps, file)?, &experts.values);
        finite(&mlp_post)?;
        let lag = History::stage(&experts.values)?;
        let hidden: Vec<_> = attention_current
            .iter()
            .zip(&mlp_post)
            .map(|(a, b)| a + b)
            .collect();
        finite(&hidden)?;
        self.mlp_history.commit(lag);
        let attention = self.attn.commit(attn);
        Ok(CodaEntryOutput {
            attention_mix,
            attention_in,
            attention,
            new_boundary: current.to_vec(),
            mlp_mix,
            mlp_input,
            experts,
            mlp_post,
            hidden,
        })
    }
}
