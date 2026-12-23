//! Controlled Inkling coda visits for physical layers 18 through 20.
//! This operator accepts explicit predecessor banks and does not run repeated passes.
use super::{
    MoeOutput, PackedMoe, bad,
    output_head::depth_mix,
    swa::{HIDDEN, History, PackedAttention, PendingSwa, SwaOutput, finite, read, rms},
};
use crate::{
    Backend, Result,
    gguf::{Index, Kind, Metadata, TensorSpan},
};
use half::bf16;
use std::io::{Read, Seek};

const ENTRY: u32 = 18;
const NEXT: u32 = 19;
const Q8: u32 = 20;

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

pub struct CodaStaticInput<'a> {
    pub bank: [&'a [f32]; 4],
    pub current: &'a [f32],
}

pub struct CodaStaticOutput {
    pub attention_mix: [f32; 5],
    pub attention_in: Vec<f32>,
    pub attention: SwaOutput,
    pub attention_residual: Vec<f32>,
    pub mlp_mix: [f32; 5],
    pub mlp_input: Vec<f32>,
    pub experts: MoeOutput,
    pub mlp_post: Vec<f32>,
    pub hidden: Vec<f32>,
}

struct PendingMlp {
    weights: [f32; 5],
    input: Vec<f32>,
    experts: MoeOutput,
    post: Vec<f32>,
    hidden: Vec<f32>,
    lag: Vec<bf16>,
}

pub struct CodaStatic19<'a>(CodaVisit<'a>);
pub struct CodaStatic20<'a>(CodaVisit<'a>);
pub struct CodaEntry18<'a>(CodaVisit<'a>);

struct CodaVisit<'a> {
    attn: PackedAttention<'a>,
    moe: PackedMoe<'a>,
    attn_query: &'a TensorSpan,
    mlp_query: &'a TensorSpan,
    mlp_norm: &'a TensorSpan,
    mlp_taps: &'a TensorSpan,
    mlp_history: History,
    eps: f32,
}

impl<'a> CodaVisit<'a> {
    fn bind_visit(index: &'a Index, physical: u32) -> Result<Self> {
        for (name, expected) in [
            ("loop.start", 6),
            ("loop.end", ENTRY),
            ("loop.count", 3),
            ("block_count", 24),
            ("attn_res.block_size", 6),
        ] {
            if index.metadata.get(&format!("inkling2_loop.{name}"))
                != Some(&Metadata::U32(expected))
            {
                return Err(bad("unsupported coda visit schedule"));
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
            let name = format!("blk.{physical}.{suffix}");
            index
                .tensors
                .get(&name)
                .filter(|t| t.kind() == Kind::F32 && t.shape() == shape)
                .ok_or_else(|| bad(format_args!("missing or invalid {name}")))
        };
        Ok(Self {
            attn: match physical {
                ENTRY => PackedAttention::bind_coda_entry(index)?,
                NEXT => PackedAttention::bind_coda_next(index)?,
                Q8 => PackedAttention::bind_coda_q8(index)?,
                _ => return Err(bad("unsupported coda physical visit")),
            },
            moe: if physical == Q8 {
                PackedMoe::bind_unscaled_q8_coda20(index)?
            } else {
                PackedMoe::bind(index, physical)?
            },
            attn_query: t("attn_res_query.weight", &[HIDDEN as u64])?,
            mlp_query: t("ffn_res_query.weight", &[HIDDEN as u64])?,
            mlp_norm: t("ffn_norm.weight", &[HIDDEN as u64])?,
            mlp_taps: t("ffn_post_conv.weight", &[4, HIDDEN as u64])?,
            mlp_history: History::default(),
            eps,
        })
    }

    fn stage_mlp(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        bank: [&[f32]; 4],
        current: &[f32],
    ) -> Result<PendingMlp> {
        let [a, b, c, d] = bank;
        let (weights, mut input) = depth_mix([a, b, c, d, current], &read(self.mlp_query, file)?)?;
        rms(&mut input, Some(&read(self.mlp_norm, file)?), self.eps)?;
        let experts = self.moe.forward(file, backend, &input)?;
        let post = self
            .mlp_history
            .preview(&read(self.mlp_taps, file)?, &experts.values);
        finite(&post)?;
        let lag = History::stage(&experts.values)?;
        let hidden: Vec<_> = current.iter().zip(&post).map(|(x, y)| x + y).collect();
        finite(&hidden)?;
        Ok(PendingMlp {
            weights,
            input,
            experts,
            post,
            hidden,
            lag,
        })
    }

    fn commit(&mut self, attn: PendingSwa, lag: Vec<bf16>) -> SwaOutput {
        self.mlp_history.commit(lag);
        self.attn.commit(attn)
    }
}

impl<'a> CodaEntry18<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(CodaVisit::bind_visit(index, ENTRY)?))
    }

    pub fn position(&self) -> usize {
        self.0.attn.position()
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
        let bank = [embedding, prelude, later_core_boundary, current];
        check(&bank)?;
        let (attention_mix, attention_in) = depth_mix(
            [embedding, prelude, later_core_boundary, current],
            &read(self.0.attn_query, file)?,
        )?;
        let attn = self.0.attn.stage_mixed(
            file,
            backend,
            embedding.to_vec(),
            attention_in.clone(),
            None,
        )?;
        // The previous current is a new depth snapshot at the block boundary, not an additive residual.
        let attention_current = &attn.output.post_convolution;
        let pending = self.0.stage_mlp(file, backend, bank, attention_current)?;
        let attention = self.0.commit(attn, pending.lag);
        Ok(CodaEntryOutput {
            attention_mix,
            attention_in,
            attention,
            new_boundary: current.to_vec(),
            mlp_mix: pending.weights,
            mlp_input: pending.input,
            experts: pending.experts,
            mlp_post: pending.post,
            hidden: pending.hidden,
        })
    }
}

impl<'a> CodaStatic19<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(CodaVisit::bind_visit(index, NEXT)?))
    }
    pub fn position(&self) -> usize {
        self.0.attn.position()
    }

    /// An interior visit reuses the existing four snapshots and adds back its current residual.
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: CodaStaticInput<'_>,
    ) -> Result<CodaStaticOutput> {
        self.0.step_interior(file, backend, input)
    }
}

impl<'a> CodaStatic20<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(CodaVisit::bind_visit(index, Q8)?))
    }
    pub fn position(&self) -> usize {
        self.0.attn.position()
    }

    /// An interior visit reuses the existing four snapshots and adds back its current residual.
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: CodaStaticInput<'_>,
    ) -> Result<CodaStaticOutput> {
        self.0.step_interior(file, backend, input)
    }
}

impl CodaVisit<'_> {
    /// An interior visit reuses the existing four snapshots and adds back its current residual.
    fn step_interior(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: CodaStaticInput<'_>,
    ) -> Result<CodaStaticOutput> {
        let CodaStaticInput { bank, current } = input;
        let [a, b, c, d] = bank;
        let states = [a, b, c, d, current];
        check(&states)?;
        let (attention_mix, attention_in) = depth_mix(states, &read(self.attn_query, file)?)?;
        let attn = self
            .attn
            .stage_mixed(file, backend, a.to_vec(), attention_in.clone(), None)?;
        let attention_residual: Vec<_> = attn
            .output
            .post_convolution
            .iter()
            .zip(current)
            .map(|(x, y)| x + y)
            .collect();
        finite(&attention_residual)?;
        let pending = self.stage_mlp(file, backend, bank, &attention_residual)?;
        let attention = self.commit(attn, pending.lag);
        Ok(CodaStaticOutput {
            attention_mix,
            attention_in,
            attention,
            attention_residual,
            mlp_mix: pending.weights,
            mlp_input: pending.input,
            experts: pending.experts,
            mlp_post: pending.post,
            hidden: pending.hidden,
        })
    }
}

fn check(states: &[&[f32]]) -> Result<()> {
    for state in states {
        if state.len() != HIDDEN {
            return Err(bad("invalid coda boundary state width"));
        }
        finite(state)?;
    }
    Ok(())
}
