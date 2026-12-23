//! Controlled Inkling coda visits for physical layers 18 through 23.
//! This operator accepts explicit predecessor banks and does not run repeated passes.
use super::{
    MoeOutput, PackedMoe, bad,
    output_head::{OutputDepth, OutputHead, VocabularyScores, depth_mix},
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
const Q8_FIRST: u32 = 20;
const TAIL_FIRST: u32 = 21;
const TAIL_LAST: u32 = 22;
const EXIT: u32 = 23;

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

pub struct CodaExitOutput {
    /// Separate query, key and value depth mixtures, in that order.
    pub attention_mix: [[f32; 5]; 3],
    pub attention_in: [Vec<f32>; 3],
    pub attention: SwaOutput,
    pub attention_residual: Vec<f32>,
    pub mlp_mix: [f32; 5],
    pub mlp_input: Vec<f32>,
    pub experts: MoeOutput,
    pub mlp_post: Vec<f32>,
    pub hidden: Vec<f32>,
}

/// One position evaluated from explicit predecessor banks through the CPU head.
pub struct CodaHeadOutput {
    pub hidden: Vec<f32>,
    pub depth: OutputDepth,
    pub vocabulary: Option<VocabularyScores>,
}

/// All six coda visits and the output head. A step is atomic across those visits.
pub struct CodaHeadSession<'a> {
    visits: [CodaVisit<'a>; 6],
    head: OutputHead<'a>,
}

struct PendingEntry {
    weights: [f32; 4],
    input: Vec<f32>,
    attention: PendingSwa,
    boundary: Vec<f32>,
    mlp: PendingMlp,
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
pub struct CodaExit23<'a>(CodaVisit<'a>);

/// The last two static coda visits, with an atomic per-position commit.
pub struct CodaStaticTail<'a>([CodaVisit<'a>; 2]);

struct PendingInterior {
    weights: [f32; 5],
    input: Vec<f32>,
    attention: PendingSwa,
    residual: Vec<f32>,
    mlp: PendingMlp,
}

struct PendingExit {
    weights: [[f32; 5]; 3],
    input: [Vec<f32>; 3],
    attention: PendingSwa,
    residual: Vec<f32>,
    mlp: PendingMlp,
}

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
                Q8_FIRST..=EXIT => PackedAttention::bind_coda_q8(index, physical)?,
                _ => return Err(bad("unsupported coda physical visit")),
            },
            moe: if (Q8_FIRST..=EXIT).contains(&physical) {
                PackedMoe::bind_unscaled_q8_coda(index, physical)?
            } else {
                PackedMoe::bind(index, physical)?
            },
            attn_query: if physical == EXIT {
                t("attn_res_query.weight", &[HIDDEN as u64, 3])?
            } else {
                t("attn_res_query.weight", &[HIDDEN as u64])?
            },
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
        let pending = self.0.stage_entry(file, backend, input)?;
        Ok(self.0.finish_entry(pending))
    }
}

impl CodaVisit<'_> {
    fn stage_entry(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: CodaEntryInput<'_>,
    ) -> Result<PendingEntry> {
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
            &read(self.attn_query, file)?,
        )?;
        let attn = self.attn.stage_mixed(
            file,
            backend,
            embedding.to_vec(),
            attention_in.clone(),
            None,
        )?;
        // The previous current is a new depth snapshot at the block boundary, not an additive residual.
        let attention_current = &attn.output.post_convolution;
        let mlp = self.stage_mlp(file, backend, bank, attention_current)?;
        Ok(PendingEntry {
            weights: attention_mix,
            input: attention_in,
            attention: attn,
            boundary: current.to_vec(),
            mlp,
        })
    }

    fn finish_entry(&mut self, pending: PendingEntry) -> CodaEntryOutput {
        let mlp = pending.mlp;
        let attention = self.commit(pending.attention, mlp.lag);
        CodaEntryOutput {
            attention_mix: pending.weights,
            attention_in: pending.input,
            attention,
            new_boundary: pending.boundary,
            mlp_mix: mlp.weights,
            mlp_input: mlp.input,
            experts: mlp.experts,
            mlp_post: mlp.post,
            hidden: mlp.hidden,
        }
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
        Ok(Self(CodaVisit::bind_visit(index, Q8_FIRST)?))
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

impl<'a> CodaStaticTail<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self([
            CodaVisit::bind_visit(index, TAIL_FIRST)?,
            CodaVisit::bind_visit(index, TAIL_LAST)?,
        ]))
    }

    pub fn position(&self) -> usize {
        let [first, last] = &self.0;
        debug_assert_eq!(first.attn.position(), last.attn.position());
        first.attn.position()
    }

    /// The bank stays fixed while layer 22 uses layer 21's staged hidden output.
    /// Neither layer advances unless the whole continuation succeeds.
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: CodaStaticInput<'_>,
    ) -> Result<[CodaStaticOutput; 2]> {
        let [first, last] = &mut self.0;
        let bank = input.bank;
        let a = first.stage_interior(file, backend, input)?;
        let b = last.stage_interior(
            file,
            backend,
            CodaStaticInput {
                bank,
                current: &a.mlp.hidden,
            },
        )?;
        Ok([first.finish_interior(a), last.finish_interior(b)])
    }
}

impl<'a> CodaExit23<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(CodaVisit::bind_visit(index, EXIT)?))
    }

    pub fn position(&self) -> usize {
        self.0.attn.position()
    }

    /// Run one global coda visit with three independent bank/current mixes.
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: CodaStaticInput<'_>,
    ) -> Result<CodaExitOutput> {
        let pending = self.0.stage_exit(file, backend, input)?;
        Ok(self.0.finish_exit(pending))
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
        let pending = self.stage_interior(file, backend, input)?;
        Ok(self.finish_interior(pending))
    }

    fn stage_interior(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: CodaStaticInput<'_>,
    ) -> Result<PendingInterior> {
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
        let mlp = self.stage_mlp(file, backend, bank, &attention_residual)?;
        Ok(PendingInterior {
            weights: attention_mix,
            input: attention_in,
            attention: attn,
            residual: attention_residual,
            mlp,
        })
    }

    fn stage_exit(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: CodaStaticInput<'_>,
    ) -> Result<PendingExit> {
        let CodaStaticInput { bank, current } = input;
        let [a, b, c, d] = bank;
        let states = [a, b, c, d, current];
        check(&states)?;
        let queries = read(self.attn_query, file)?;
        let ([q, k, v], []) = queries.as_chunks::<HIDDEN>() else {
            return Err(bad("invalid coda exit depth query width"));
        };
        let (qw, qi) = depth_mix(states, q)?;
        let (kw, ki) = depth_mix(states, k)?;
        let (vw, vi) = depth_mix(states, v)?;
        let weights = [qw, kw, vw];
        let attention = self.attn.stage_mixed(
            file,
            backend,
            a.to_vec(),
            qi.clone(),
            Some([ki.clone(), vi.clone()]),
        )?;
        let input = [qi, ki, vi];
        let residual: Vec<_> = attention
            .output
            .post_convolution
            .iter()
            .zip(current)
            .map(|(x, y)| x + y)
            .collect();
        finite(&residual)?;
        let mlp = self.stage_mlp(file, backend, bank, &residual)?;
        Ok(PendingExit {
            weights,
            input,
            attention,
            residual,
            mlp,
        })
    }

    fn finish_exit(&mut self, pending: PendingExit) -> CodaExitOutput {
        let mlp = pending.mlp;
        let attention = self.commit(pending.attention, mlp.lag);
        CodaExitOutput {
            attention_mix: pending.weights,
            attention_in: pending.input,
            attention,
            attention_residual: pending.residual,
            mlp_mix: mlp.weights,
            mlp_input: mlp.input,
            experts: mlp.experts,
            mlp_post: mlp.post,
            hidden: mlp.hidden,
        }
    }

    fn finish_interior(&mut self, pending: PendingInterior) -> CodaStaticOutput {
        let mlp = pending.mlp;
        let attention = self.commit(pending.attention, mlp.lag);
        CodaStaticOutput {
            attention_mix: pending.weights,
            attention_in: pending.input,
            attention,
            attention_residual: pending.residual,
            mlp_mix: mlp.weights,
            mlp_input: mlp.input,
            experts: mlp.experts,
            mlp_post: mlp.post,
            hidden: mlp.hidden,
        }
    }
}

impl<'a> CodaHeadSession<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self {
            visits: [
                CodaVisit::bind_visit(index, ENTRY)?,
                CodaVisit::bind_visit(index, NEXT)?,
                CodaVisit::bind_visit(index, Q8_FIRST)?,
                CodaVisit::bind_visit(index, TAIL_FIRST)?,
                CodaVisit::bind_visit(index, TAIL_LAST)?,
                CodaVisit::bind_visit(index, EXIT)?,
            ],
            head: OutputHead::bind(index)?,
        })
    }

    pub fn position(&self) -> usize {
        let first = self.visits[0].attn.position();
        debug_assert!(
            self.visits
                .iter()
                .all(|visit| visit.attn.position() == first)
        );
        first
    }

    /// Stage all visits and the head before updating any causal history.
    /// Depth mix and normalization always run; scoring is optional.
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: CodaEntryInput<'_>,
        want_scores: bool,
    ) -> Result<CodaHeadOutput> {
        let [v18, v19, v20, v21, v22, v23] = &mut self.visits;
        let CodaEntryInput {
            embedding,
            prelude,
            later_core_boundary,
            ..
        } = input;
        let start = v18.stage_entry(file, backend, input)?;
        let bank = [embedding, prelude, later_core_boundary, &start.boundary];
        let one = v19.stage_interior(
            file,
            backend,
            CodaStaticInput {
                bank,
                current: &start.mlp.hidden,
            },
        )?;
        let two = v20.stage_interior(
            file,
            backend,
            CodaStaticInput {
                bank,
                current: &one.mlp.hidden,
            },
        )?;
        let three = v21.stage_interior(
            file,
            backend,
            CodaStaticInput {
                bank,
                current: &two.mlp.hidden,
            },
        )?;
        let four = v22.stage_interior(
            file,
            backend,
            CodaStaticInput {
                bank,
                current: &three.mlp.hidden,
            },
        )?;
        let exit = v23.stage_exit(
            file,
            backend,
            CodaStaticInput {
                bank,
                current: &four.mlp.hidden,
            },
        )?;
        let depth = self.head.mix(file, bank, &exit.mlp.hidden)?;
        let vocabulary = if want_scores {
            Some(self.head.score_all(file, backend, &depth.normalized)?)
        } else {
            None
        };
        v18.finish_entry(start);
        v19.finish_interior(one);
        v20.finish_interior(two);
        v21.finish_interior(three);
        v22.finish_interior(four);
        let hidden = v23.finish_exit(exit).hidden;
        Ok(CodaHeadOutput {
            hidden,
            depth,
            vocabulary,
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
