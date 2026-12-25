//! Fixed contiguous prelude composition for native scalar inference.

use std::io::{Read, Seek};

use crate::Result;

use super::attention_precache::NativeScalarPrecacheCore;
use super::attention_projection::LAYERS;
use super::attention_tail::NativeScalarAttentionTailCore;
use super::kv_fp16::{reserved_local_payload_bytes, staged_global_payload_bytes};
use super::loop_controller::{CORE_END, CORE_START};
use super::mlp_boundary::NativeScalarMlpCore;
use super::{
    NativeAttentionInputs, NativeScalarAttentionTailStep, NativeScalarControllerKind,
    NativeScalarCoreMessages, NativeScalarFp16Kv, NativeScalarFp16KvAppend, NativeScalarGqa,
    NativeScalarGqaInputs, NativeScalarHead, NativeScalarLagStage, NativeScalarLoopController,
    NativeScalarMlpStep, NativeScalarPrecacheStep, NativeTensorReader, invalid,
};

struct VisitCore {
    layer: usize,
    max_positions: u32,
    cache: NativeScalarFp16Kv,
    precache: NativeScalarPrecacheCore,
    gqa: NativeScalarGqa,
    tail: NativeScalarAttentionTailCore,
    mlp: NativeScalarMlpCore,
}

struct VisitDraft<'a> {
    precache: NativeScalarLagStage<'a, NativeScalarPrecacheStep, 2>,
    cache: NativeScalarFp16KvAppend<'a>,
    tail: NativeScalarLagStage<'a, NativeScalarAttentionTailStep, 1>,
    mlp: NativeScalarLagStage<'a, NativeScalarMlpStep, 1>,
}

/// Fixed native local layer zero for one caller-owned stream.
pub struct NativeScalarFirstLocalVisit<'a, R> {
    reader: &'a mut NativeTensorReader<R>,
    core: VisitCore,
}

/// Fixed contiguous prefix of physical local layers zero and one. Neither
/// visit publishes its lags or FP16 K/V while preparing the prefix.
pub struct NativeScalarTwoLocalPrelude<'a, R> {
    reader: &'a mut NativeTensorReader<R>,
    first: VisitCore,
    second: VisitCore,
}

const LOCAL_PRELUDE_VISITS: usize = 5;

/// The five contiguous native local physical layers starting at zero and
/// ending before the tagged global layer five.
pub struct NativeScalarLocalPrelude<'a, R> {
    reader: &'a mut NativeTensorReader<R>,
    visits: Vec<VisitCore>,
}

/// Pending contiguous local prefix. No visit is published while preparing it.
#[must_use = "dropping the draft abandons all prefix visits"]
pub struct NativeScalarLocalPreludeDraft<'a>(ContiguousDraft<'a>);

struct ContiguousDraft<'a> {
    visits: Vec<VisitDraft<'a>>,
}

/// Result of a contiguous local prefix: the single retained block from L0 and
/// the current hidden vector after the final configured local visit.
#[derive(Debug)]
pub struct NativeScalarLocalPreludeStep {
    pub position: u32,
    pub saved_residual: Vec<f32>,
    pub current: Vec<f32>,
}

/// Fixed physical layers zero through five: five local visits followed by
/// one global visit. The final visit uses split Q/K/V depth queries and a
/// staged global FP16 cache, without opening a second residual block.
pub struct NativeScalarMixedPrelude<'a, R> {
    reader: &'a mut NativeTensorReader<R>,
    visits: Vec<VisitCore>,
}

/// Pending mixed prefix. Dropping it abandons all six visits.
#[must_use = "dropping the draft abandons all mixed prefix visits"]
pub struct NativeScalarMixedPreludeDraft<'a>(ContiguousDraft<'a>);

/// One retained layer-zero residual block and the current vector after L5.
#[derive(Debug)]
pub struct NativeScalarMixedPreludeStep {
    pub position: u32,
    pub saved_residual: Vec<f32>,
    pub current: Vec<f32>,
}

/// The fixed mixed prelude followed by its first core visit, physical layer
/// six on pass zero. No controller or repeated visit runs in this session.
pub struct NativeScalarFirstCorePrefix<'a, R> {
    reader: &'a mut NativeTensorReader<R>,
    prelude: Vec<VisitCore>,
    first_core: VisitCore,
}

/// Pending seven-visit prefix. No accepted visit state changes on drop.
#[must_use = "dropping the draft abandons the prelude and first core visit"]
pub struct NativeScalarFirstCorePrefixDraft<'a> {
    prelude: ContiguousDraft<'a>,
    first_core: VisitDraft<'a>,
}

/// The retained L0 and L6 residual blocks in order, and the L6 output.
#[derive(Debug)]
pub struct NativeScalarFirstCorePrefixStep {
    pub position: u32,
    pub saved_residuals: [Vec<f32>; 2],
    pub current: Vec<f32>,
}

const FIRST_CORE_BLOCK_END: usize = 2 * CORE_START;
const FIRST_CORE_BLOCK_GLOBAL: usize = FIRST_CORE_BLOCK_END - 1;

/// Fixed native prelude and first core residual block, through physical L11
/// on pass zero. This prefix does not load controllers or start another pass.
pub struct NativeScalarFirstCoreBlockPrefix<'a, R> {
    first: NativeScalarFirstCorePrefix<'a, R>,
    remaining: Vec<VisitCore>,
}

/// Pending twelve-visit prefix. Drop leaves every accepted visit unchanged.
#[must_use = "dropping the draft abandons the prelude and first core block"]
pub struct NativeScalarFirstCoreBlockPrefixDraft<'a> {
    first: NativeScalarFirstCorePrefixDraft<'a>,
    remaining: Vec<VisitDraft<'a>>,
}

/// Retained L0 and L6 residual blocks in order, and the output after L11.
#[derive(Debug)]
pub struct NativeScalarFirstCoreBlockPrefixStep {
    pub position: u32,
    pub saved_residuals: [Vec<f32>; 2],
    pub current: Vec<f32>,
}

/// Fixed native prelude and both core residual blocks on pass zero. This
/// stages physical L0–L17; it does not reset the prelude or run a later pass.
pub struct NativeScalarFirstCorePassPrefix<'a, R> {
    first: NativeScalarFirstCoreBlockPrefix<'a, R>,
    second: Vec<VisitCore>,
}

/// Pending first core pass and its prelude, with all eighteen visits staged.
#[must_use = "dropping the draft abandons the prelude and first core pass"]
pub struct NativeScalarFirstCorePassPrefixDraft<'a> {
    first: NativeScalarFirstCoreBlockPrefixDraft<'a>,
    second: Vec<VisitDraft<'a>>,
}

/// Retained L0, L6 and L12 residual blocks in order and the final L17 current.
#[derive(Debug)]
pub struct NativeScalarFirstCorePassPrefixStep {
    pub position: u32,
    pub saved_residuals: [Vec<f32>; 3],
    pub current: Vec<f32>,
}

/// Inputs to the first repeated native L6 visit after a caller-managed reset
/// to the prelude. The cross-pass bank contains only the prior L12 block and
/// prior L17 current, not the preceding pass's L6 block.
#[derive(Clone, Copy)]
pub struct NativeScalarFirstRepeatInputs<'a> {
    pub reset_current: &'a [f32],
    pub retained_prelude: &'a [f32],
    pub prior_interior_block: &'a [f32],
    pub prior_final_current: &'a [f32],
}

/// The first repeated physical L6 visit with its own K/V and ShortConv state.
/// It consumes a caller-provided bank and reset; it does not schedule a pass.
pub struct NativeScalarFirstRepeatedVisit<'a, R> {
    reader: &'a mut NativeTensorReader<R>,
    core: VisitCore,
    controls: [NativeScalarLoopController; 4],
}

/// Pending repeated L6 result. No accepted state changes on drop.
#[must_use = "dropping the draft abandons the repeated visit"]
pub struct NativeScalarFirstRepeatedDraft<'a>(VisitDraft<'a>);

/// The new L6 block and current after the first repeated visit.
#[derive(Debug)]
pub struct NativeScalarFirstRepeatedStep {
    pub position: u32,
    pub saved_residual: Vec<f32>,
    pub current: Vec<f32>,
}

struct Feedback<'a> {
    controls: &'a [NativeScalarLoopController; 4],
    messages: &'a NativeScalarCoreMessages,
}

/// The fixed pass-zero native prefix followed by the first repeated L6.
/// The pass reset and prior bank come from staged outputs of the same token.
pub struct NativeScalarFirstRepeatPrefix<'a, R> {
    first: NativeScalarFirstCorePassPrefix<'a, R>,
    repeated: VisitCore,
    controls: [NativeScalarLoopController; 4],
}

/// Pending nineteen-visit prefix, including the distinct repeated L6 state.
#[must_use = "dropping the draft abandons all nineteen visits"]
pub struct NativeScalarFirstRepeatPrefixDraft<'a> {
    first: NativeScalarFirstCorePassPrefixDraft<'a>,
    repeated: NativeScalarFirstRepeatedDraft<'a>,
}

/// The reset L0 block and newly saved repeated L6 block, plus repeated current.
#[derive(Debug)]
pub struct NativeScalarFirstRepeatPrefixStep {
    pub position: u32,
    pub saved_residuals: [Vec<f32>; 2],
    pub current: Vec<f32>,
}

/// Fixed native pass-zero prefix and the first complete repeated L6–L11
/// block. The repeated visits own distinct K/V and ShortConv state.
pub struct NativeScalarFirstRepeatBlockPrefix<'a, R> {
    first: NativeScalarFirstRepeatPrefix<'a, R>,
    remaining: Vec<ControlledVisit>,
}

struct ControlledVisit {
    core: VisitCore,
    controls: [NativeScalarLoopController; 4],
}

/// Pending first repeated block with all twenty-four visits staged.
#[must_use = "dropping the draft abandons the prelude and both staged pass portions"]
pub struct NativeScalarFirstRepeatBlockPrefixDraft<'a> {
    first: NativeScalarFirstRepeatPrefixDraft<'a>,
    remaining: Vec<VisitDraft<'a>>,
}

/// Retained reset L0 and repeated L6 blocks, with current after repeated L11.
#[derive(Debug)]
pub struct NativeScalarFirstRepeatBlockPrefixStep {
    pub position: u32,
    pub saved_residuals: [Vec<f32>; 2],
    pub current: Vec<f32>,
}

/// Fixed native prelude and two complete core passes: pass zero and the
/// first repeat. No second reset, coda or head is included.
pub struct NativeScalarFirstRepeatPassPrefix<'a, R> {
    first: NativeScalarFirstRepeatBlockPrefix<'a, R>,
    second: Vec<ControlledVisit>,
}

/// Pending thirty-visit prefix with no accepted state changes until commit.
#[must_use = "dropping the draft abandons both staged core passes"]
pub struct NativeScalarFirstRepeatPassPrefixDraft<'a> {
    first: NativeScalarFirstRepeatBlockPrefixDraft<'a>,
    second: Vec<VisitDraft<'a>>,
}

/// Reset L0, repeated L6 and repeated L12 blocks, followed by repeated L17
/// current. The old pass-zero bank does not survive in this result.
#[derive(Debug)]
pub struct NativeScalarFirstRepeatPassPrefixStep {
    pub position: u32,
    pub saved_residuals: [Vec<f32>; 3],
    pub current: Vec<f32>,
}

/// Fixed native prelude, two complete passes and the second reset's L6.
/// This L6 has its own K/V and ShortConv state, separate from both earlier L6 visits.
pub struct NativeScalarSecondRepeatPrefix<'a, R> {
    first: NativeScalarFirstRepeatPassPrefix<'a, R>,
    repeated: ControlledVisit,
}

/// All thirty-one visits remain pending until the final repeated L6 succeeds.
#[must_use = "dropping the draft abandons all thirty-one visits"]
pub struct NativeScalarSecondRepeatPrefixDraft<'a> {
    first: NativeScalarFirstRepeatPassPrefixDraft<'a>,
    repeated: NativeScalarFirstRepeatedDraft<'a>,
}

/// Reset L0, the second repeated L6 block, and its output.
#[derive(Debug)]
pub struct NativeScalarSecondRepeatPrefixStep {
    pub position: u32,
    pub saved_residuals: [Vec<f32>; 2],
    pub current: Vec<f32>,
}

/// Fixed native prelude and all three core passes, through the final repeated L17.
/// It does not run the coda or head.
pub struct NativeScalarSecondRepeatPassPrefix<'a, R> {
    first: NativeScalarSecondRepeatPrefix<'a, R>,
    remaining: Vec<ControlledVisit>,
}

/// All forty-two visits remain pending until caller commit.
#[must_use = "dropping the draft abandons the prelude and all three core passes"]
pub struct NativeScalarSecondRepeatPassPrefixDraft<'a> {
    first: NativeScalarSecondRepeatPrefixDraft<'a>,
    remaining: Vec<VisitDraft<'a>>,
}

/// Reset L0, second repeated L6 and second repeated L12 blocks, plus L17 current.
#[derive(Debug)]
pub struct NativeScalarSecondRepeatPassPrefixStep {
    pub position: u32,
    pub saved_residuals: [Vec<f32>; 3],
    pub current: Vec<f32>,
}

const REPEAT_INTERIOR_OFFSET: usize = FIRST_CORE_BLOCK_END - (CORE_START + 1);

const TEXT_FINAL_LAYER: usize = LAYERS - 1;
const TEXT_LOCAL_CODA_VISITS: usize = TEXT_FINAL_LAYER - CORE_END;
const TEXT_PREFIX_VISITS: usize = CORE_END + 2 * (CORE_END - CORE_START);
const TEXT_PREFIX_GLOBAL_VISITS: usize = 7;
const TEXT_LOCAL_VISITS: usize =
    TEXT_PREFIX_VISITS - TEXT_PREFIX_GLOBAL_VISITS + TEXT_LOCAL_CODA_VISITS;
const TEXT_GLOBAL_VISITS: usize = TEXT_PREFIX_GLOBAL_VISITS + 1;

/// Logical K/V payload plan for one tagged scalar native text request.
/// This includes only FP16 page payload, not host memory, allocator overhead,
/// global page tables, weights, ShortConv state or computation scratch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeScalarTextKvPlan {
    context: u32,
    per_local_visit: usize,
    per_global_visit: u64,
}

impl NativeScalarTextKvPlan {
    /// Plan for the declared context without opening a model or allocating
    /// pages. An out-of-envelope context fails like body construction.
    pub fn for_context(context: u32) -> Result<Self> {
        Ok(Self {
            context,
            per_local_visit: reserved_local_payload_bytes(context)?,
            per_global_visit: staged_global_payload_bytes(context)?,
        })
    }

    /// The declared context used for page rounding, in token positions.
    pub fn context(self) -> u32 {
        self.context
    }

    /// Payload reserved at construction across the forty local visit caches.
    pub fn reserved_local_bytes(self) -> u64 {
        TEXT_LOCAL_VISITS as u64 * self.per_local_visit as u64
    }

    /// Maximum staged page payload across the eight global visit caches;
    /// the full value is not allocated at construction.
    pub fn staged_global_ceiling_bytes(self) -> u64 {
        TEXT_GLOBAL_VISITS as u64 * self.per_global_visit
    }

    /// Minimum caller-supplied K/V payload cap for this context.
    pub fn required_cap_bytes(self) -> u64 {
        self.reserved_local_bytes() + self.staged_global_ceiling_bytes()
    }

    fn coda_bytes(self) -> u64 {
        TEXT_LOCAL_CODA_VISITS as u64 * self.per_local_visit as u64 + self.per_global_visit
    }
}

/// Fixed 48-visit native scalar text body from embedding vector to coda end.
/// The caller owns input embedding, output depth/head and token selection.
pub struct NativeScalarTextBody<'a, R> {
    first: NativeScalarSecondRepeatPassPrefix<'a, R>,
    coda: Vec<VisitCore>,
}

/// All visits are pending, including the coda.
#[must_use = "dropping the draft abandons every native text-body visit"]
pub struct NativeScalarTextBodyDraft<'a> {
    first: NativeScalarSecondRepeatPassPrefixDraft<'a>,
    coda: Vec<VisitDraft<'a>>,
}

/// The four retained block inputs and final coda current before head mixing.
#[derive(Debug)]
pub struct NativeScalarTextBodyStep {
    pub position: u32,
    pub saved_residuals: [Vec<f32>; 4],
    pub current: Vec<f32>,
}

/// The native text head has been evaluated; all body state is still pending.
#[must_use = "dropping the draft abandons the native text step"]
pub struct NativeScalarTextHeadDraft<'a> {
    body: NativeScalarTextBodyDraft<'a>,
    mixed: Vec<f32>,
    head: NativeScalarHead,
}

/// Position-by-position native greedy decoding with no sampling or stopping policy.
pub struct NativeScalarGreedyText<'a, R> {
    body: NativeScalarTextBody<'a, R>,
    pending_token: usize,
}

/// A greedy step with both visit state and the next input ID still pending.
#[must_use = "dropping the draft abandons the visit state and greedy token"]
pub struct NativeScalarGreedyTextDraft<'a> {
    token: &'a mut usize,
    head: NativeScalarTextHeadDraft<'a>,
}

/// Pending first visit; dropping it abandons the cache and lag changes.
#[must_use = "dropping the draft abandons the visit"]
pub struct NativeScalarFirstLocalDraft<'a>(VisitDraft<'a>);

/// Pending first two local prelude visits, borrowing each visit's private state.
#[must_use = "dropping the draft abandons both visits"]
pub struct NativeScalarTwoLocalDraft<'a> {
    first: VisitDraft<'a>,
    second: VisitDraft<'a>,
}

/// Layer-zero result: retained residual block and new current.
#[derive(Debug)]
pub struct NativeScalarFirstLocalStep {
    pub position: u32,
    pub saved_residual: Vec<f32>,
    pub current: Vec<f32>,
}

/// Two-visit prefix result: the layer-zero retained block and the current
/// vector after layer one. This does not publish a full model token.
#[derive(Debug)]
pub struct NativeScalarTwoLocalStep {
    pub position: u32,
    pub saved_residual: Vec<f32>,
    pub current: Vec<f32>,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Start layer zero at position zero. The cap covers logical reserved K/V
    /// payload only, not the weights, temporary vectors or allocator overhead.
    pub fn start_native_scalar_first_local_visit(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: usize,
    ) -> Result<NativeScalarFirstLocalVisit<'_, R>> {
        self.check_local_prelude_layer(0)?;
        let core = VisitCore::load(self, 0, max_positions, max_kv_payload_bytes)?;
        Ok(NativeScalarFirstLocalVisit { reader: self, core })
    }

    /// Start the fixed local layer-zero/layer-one prefix at position zero.
    /// `max_kv_payload_bytes` covers both caches' reserved logical payloads.
    /// The combined budget is checked before either visit reads model weights.
    pub fn start_native_scalar_two_local_prelude(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: usize,
    ) -> Result<NativeScalarTwoLocalPrelude<'_, R>> {
        self.check_local_prelude_layer(0)?;
        self.check_local_prelude_layer(1)?;
        let per_visit = reserved_local_payload_bytes(max_positions)?;
        if 2 * per_visit > max_kv_payload_bytes {
            return Err(invalid(
                "native two-visit local K/V payload exceeds declared budget",
            ));
        }
        let first = VisitCore::load(self, 0, max_positions, per_visit)?;
        let second = VisitCore::load(self, 1, max_positions, per_visit)?;
        Ok(NativeScalarTwoLocalPrelude {
            reader: self,
            first,
            second,
        })
    }

    /// Open the explicitly bounded local part of the prelude. All visited
    /// physical layers must have the tagged local profile. The aggregate cap
    /// only covers reserved logical FP16 cache payload.
    pub fn start_native_scalar_local_prelude(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: usize,
    ) -> Result<NativeScalarLocalPrelude<'_, R>> {
        let per_visit = reserved_local_payload_bytes(max_positions)?;
        if LOCAL_PRELUDE_VISITS * per_visit > max_kv_payload_bytes {
            return Err(invalid(
                "native local prelude K/V payload exceeds declared budget",
            ));
        }
        for layer in 0..LOCAL_PRELUDE_VISITS {
            self.check_local_prelude_layer(layer)?;
        }
        let visits = (0..LOCAL_PRELUDE_VISITS)
            .map(|layer| VisitCore::load(self, layer, max_positions, per_visit))
            .collect::<Result<Vec<_>>>()?;
        Ok(NativeScalarLocalPrelude {
            reader: self,
            visits,
        })
    }

    /// Open the fixed mixed prelude at position zero. The combined cap covers
    /// rounded logical K/V page payload, including all declared global positions.
    /// It is checked before model weight I/O. It is not a host memory cap.
    pub fn start_native_scalar_mixed_prelude(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: u64,
    ) -> Result<NativeScalarMixedPrelude<'_, R>> {
        let local = reserved_local_payload_bytes(max_positions)?;
        let global = staged_global_payload_bytes(max_positions)?;
        if LOCAL_PRELUDE_VISITS as u64 * local as u64 + global > max_kv_payload_bytes {
            return Err(invalid(
                "native mixed prelude K/V payload exceeds declared budget",
            ));
        }
        for layer in 0..LOCAL_PRELUDE_VISITS {
            self.check_local_prelude_layer(layer)?;
        }
        let global_layer = LOCAL_PRELUDE_VISITS;
        if !self.index.scalar_attention_tail_profile {
            return Err(invalid(
                "native mixed prelude requires the tagged six-layer residual block",
            ));
        }
        if !self
            .index
            .scalar_attention_profile
            .as_ref()
            .is_some_and(|p| !p.is_local(global_layer))
        {
            return Err(invalid(
                "native mixed prelude requires tagged global physical layer five",
            ));
        }
        let global_cache = NativeScalarFp16Kv::with_staged_global_payload(max_positions, global)?;
        let mut visits = Vec::with_capacity(global_layer + 1);
        for layer in 0..global_layer {
            visits.push(VisitCore::load(self, layer, max_positions, local)?);
        }
        visits.push(VisitCore::load_with_cache(
            self,
            global_layer,
            max_positions,
            global_cache,
        )?);
        Ok(NativeScalarMixedPrelude {
            reader: self,
            visits,
        })
    }

    /// Start the mixed prelude plus physical layer six at position zero.
    /// Checks the seven visits' total rounded logical K/V payload before
    /// reading weights; the global page payload is still allocated on demand.
    pub fn start_native_scalar_first_core_prefix(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: u64,
    ) -> Result<NativeScalarFirstCorePrefix<'_, R>> {
        let core_local = reserved_local_payload_bytes(max_positions)?;
        let prelude_cap = max_kv_payload_bytes
            .checked_sub(core_local as u64)
            .ok_or_else(|| {
                invalid("native first core prefix K/V payload exceeds declared budget")
            })?;
        if !self.index.scalar_controller_profile {
            return Err(invalid(
                "native first core prefix requires the tagged fixed core profile",
            ));
        }
        self.check_local_prelude_layer(CORE_START)?;
        let NativeScalarMixedPrelude {
            reader,
            visits: prelude,
        } = self.start_native_scalar_mixed_prelude(max_positions, prelude_cap)?;
        let first_core = VisitCore::load(reader, CORE_START, max_positions, core_local)?;
        Ok(NativeScalarFirstCorePrefix {
            reader,
            prelude,
            first_core,
        })
    }

    /// Start the fixed prelude plus L6 through L11 on pass zero. Checks the
    /// full logical payload for ten reserved local caches and two staged global
    /// caches before reading model weights. The cap does not cover host memory.
    pub fn start_native_scalar_first_core_block_prefix(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: u64,
    ) -> Result<NativeScalarFirstCoreBlockPrefix<'_, R>> {
        let local = reserved_local_payload_bytes(max_positions)?;
        let global = staged_global_payload_bytes(max_positions)?;
        let additional_local = (CORE_START + 1)..FIRST_CORE_BLOCK_GLOBAL;
        let remaining_bytes = additional_local.len() as u64 * local as u64 + global;
        let minimum_first = (LOCAL_PRELUDE_VISITS as u64 + 1) * local as u64 + global;
        if remaining_bytes + minimum_first > max_kv_payload_bytes {
            return Err(invalid(
                "native first core block prefix K/V payload exceeds declared budget",
            ));
        }
        let first_bytes = max_kv_payload_bytes
            .checked_sub(remaining_bytes)
            .ok_or_else(|| {
                invalid("native first core block prefix K/V payload exceeds declared budget")
            })?;
        for layer in additional_local.clone() {
            self.check_local_prelude_layer(layer)?;
        }
        if !self
            .index
            .scalar_attention_profile
            .as_ref()
            .is_some_and(|p| !p.is_local(FIRST_CORE_BLOCK_GLOBAL))
        {
            return Err(invalid(
                "native first core block requires tagged global physical layer eleven",
            ));
        }
        let global_cache = NativeScalarFp16Kv::with_staged_global_payload(max_positions, global)?;
        let first = self.start_native_scalar_first_core_prefix(max_positions, first_bytes)?;
        let mut remaining = Vec::with_capacity(additional_local.len() + 1);
        for layer in additional_local {
            remaining.push(VisitCore::load(first.reader, layer, max_positions, local)?);
        }
        remaining.push(VisitCore::load_with_cache(
            first.reader,
            FIRST_CORE_BLOCK_GLOBAL,
            max_positions,
            global_cache,
        )?);
        Ok(NativeScalarFirstCoreBlockPrefix { first, remaining })
    }

    /// Start all fixed native visits through the end of core pass zero. The
    /// combined cap covers fifteen local and three global logical FP16 page
    /// payloads, and is checked before weight reads or cache page allocation.
    pub fn start_native_scalar_first_core_pass_prefix(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: u64,
    ) -> Result<NativeScalarFirstCorePassPrefix<'_, R>> {
        let local = reserved_local_payload_bytes(max_positions)?;
        let global = staged_global_payload_bytes(max_positions)?;
        let final_global = CORE_END - 1;
        let additional_local = FIRST_CORE_BLOCK_END..final_global;
        let second_bytes = additional_local.len() as u64 * local as u64 + global;
        let minimum_first = (FIRST_CORE_BLOCK_END as u64 - 2) * local as u64 + 2 * global;
        if second_bytes + minimum_first > max_kv_payload_bytes {
            return Err(invalid(
                "native first core pass prefix K/V payload exceeds declared budget",
            ));
        }
        for layer in additional_local.clone() {
            self.check_local_prelude_layer(layer)?;
        }
        if !self
            .index
            .scalar_attention_profile
            .as_ref()
            .is_some_and(|p| !p.is_local(final_global))
        {
            return Err(invalid(
                "native first core pass requires tagged global physical layer seventeen",
            ));
        }
        let global_cache = NativeScalarFp16Kv::with_staged_global_payload(max_positions, global)?;
        let first = self.start_native_scalar_first_core_block_prefix(
            max_positions,
            max_kv_payload_bytes - second_bytes,
        )?;
        let mut second = Vec::with_capacity(additional_local.len() + 1);
        for layer in additional_local {
            second.push(VisitCore::load(
                first.first.reader,
                layer,
                max_positions,
                local,
            )?);
        }
        second.push(VisitCore::load_with_cache(
            first.first.reader,
            final_global,
            max_positions,
            global_cache,
        )?);
        Ok(NativeScalarFirstCorePassPrefix { first, second })
    }

    /// Start a separate reserved-local L6 stream for its first repeated visit.
    /// The logical cache cap excludes controller weights and scratch.
    pub fn start_native_scalar_first_repeated_visit(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: usize,
    ) -> Result<NativeScalarFirstRepeatedVisit<'_, R>> {
        if !self.index.scalar_controller_profile || !self.index.scalar_attention_tail_profile {
            return Err(invalid(
                "native first repeat requires the tagged fixed core and residual profiles",
            ));
        }
        self.check_local_prelude_layer(CORE_START)?;
        let core = VisitCore::load(self, CORE_START, max_positions, max_kv_payload_bytes)?;
        let controls = load_repeat_controls(self, CORE_START)?;
        Ok(NativeScalarFirstRepeatedVisit {
            reader: self,
            core,
            controls,
        })
    }

    /// Open nineteen fixed native visits, through the first repeated L6.
    /// The rounded logical cache cap covers sixteen local and three global
    /// caches before weight I/O. It excludes weights and scratch.
    pub fn start_native_scalar_first_repeat_prefix(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: u64,
    ) -> Result<NativeScalarFirstRepeatPrefix<'_, R>> {
        let local = reserved_local_payload_bytes(max_positions)?;
        let global = staged_global_payload_bytes(max_positions)?;
        let minimum = (CORE_END as u64 - 2) * local as u64 + 3 * global;
        if minimum > max_kv_payload_bytes {
            return Err(invalid(
                "native first repeat prefix K/V payload exceeds declared budget",
            ));
        }
        let first = self.start_native_scalar_first_core_pass_prefix(
            max_positions,
            max_kv_payload_bytes - local as u64,
        )?;
        let NativeScalarFirstRepeatedVisit {
            core: repeated,
            controls,
            ..
        } = first
            .first
            .first
            .reader
            .start_native_scalar_first_repeated_visit(max_positions, local)?;
        Ok(NativeScalarFirstRepeatPrefix {
            first,
            repeated,
            controls,
        })
    }

    /// Open the fixed twenty-four visits through repeated L11. The logical
    /// FP16 budget covers twenty local and four global rounded payloads. The
    /// entire capacity is checked before model weight reads or page allocation.
    pub fn start_native_scalar_first_repeat_block_prefix(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: u64,
    ) -> Result<NativeScalarFirstRepeatBlockPrefix<'_, R>> {
        let local = reserved_local_payload_bytes(max_positions)?;
        let global = staged_global_payload_bytes(max_positions)?;
        let additional_local = (CORE_START + 1)..FIRST_CORE_BLOCK_GLOBAL;
        let continuation = additional_local.len() as u64 * local as u64 + global;
        let first_minimum = (CORE_END as u64 - 2) * local as u64 + 3 * global;
        if first_minimum + continuation > max_kv_payload_bytes {
            return Err(invalid(
                "native first repeated block K/V payload exceeds declared budget",
            ));
        }
        for layer in additional_local.clone() {
            self.check_local_prelude_layer(layer)?;
        }
        if !self
            .index
            .scalar_attention_profile
            .as_ref()
            .is_some_and(|p| !p.is_local(FIRST_CORE_BLOCK_GLOBAL))
        {
            return Err(invalid(
                "native first repeated block requires tagged global L11",
            ));
        }
        let global_cache = NativeScalarFp16Kv::with_staged_global_payload(max_positions, global)?;
        let first = self.start_native_scalar_first_repeat_prefix(
            max_positions,
            max_kv_payload_bytes - continuation,
        )?;
        let reader = &mut *first.first.first.first.reader;
        let mut remaining = Vec::with_capacity(additional_local.len() + 1);
        for layer in additional_local {
            remaining.push(ControlledVisit {
                core: VisitCore::load(reader, layer, max_positions, local)?,
                controls: load_repeat_controls(reader, layer)?,
            });
        }
        let layer = FIRST_CORE_BLOCK_GLOBAL;
        remaining.push(ControlledVisit {
            core: VisitCore::load_with_cache(reader, layer, max_positions, global_cache)?,
            controls: load_repeat_controls(reader, layer)?,
        });
        Ok(NativeScalarFirstRepeatBlockPrefix { first, remaining })
    }

    /// Start the fixed thirty-visit prefix. The checked aggregate logical K/V
    /// payload covers twenty-five reserved local and five staged global caches.
    pub fn start_native_scalar_first_repeat_pass_prefix(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: u64,
    ) -> Result<NativeScalarFirstRepeatPassPrefix<'_, R>> {
        let local = reserved_local_payload_bytes(max_positions)?;
        let global = staged_global_payload_bytes(max_positions)?;
        let final_global = CORE_END - 1;
        let second_local = FIRST_CORE_BLOCK_END..final_global;
        let second_bytes = second_local.len() as u64 * local as u64 + global;
        let first_minimum =
            (CORE_END + FIRST_CORE_BLOCK_END - CORE_START - 4) as u64 * local as u64 + 4 * global;
        if first_minimum + second_bytes > max_kv_payload_bytes {
            return Err(invalid(
                "native first repeated pass K/V payload exceeds declared budget",
            ));
        }
        for layer in second_local.clone() {
            self.check_local_prelude_layer(layer)?;
        }
        if !self
            .index
            .scalar_attention_profile
            .as_ref()
            .is_some_and(|p| !p.is_local(final_global))
        {
            return Err(invalid(
                "native first repeated pass requires tagged global L17",
            ));
        }
        let global_cache = NativeScalarFp16Kv::with_staged_global_payload(max_positions, global)?;
        let first = self.start_native_scalar_first_repeat_block_prefix(
            max_positions,
            max_kv_payload_bytes - second_bytes,
        )?;
        let reader = &mut *first.first.first.first.first.reader;
        let mut second = Vec::with_capacity(second_local.len() + 1);
        for layer in second_local {
            second.push(ControlledVisit {
                core: VisitCore::load(reader, layer, max_positions, local)?,
                controls: load_repeat_controls(reader, layer)?,
            });
        }
        second.push(ControlledVisit {
            core: VisitCore::load_with_cache(reader, final_global, max_positions, global_cache)?,
            controls: load_repeat_controls(reader, final_global)?,
        });
        Ok(NativeScalarFirstRepeatPassPrefix { first, second })
    }

    /// Open through the second repeated L6, checking the combined FP16
    /// logical payload of twenty-six local and five global caches before I/O.
    pub fn start_native_scalar_second_repeat_prefix(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: u64,
    ) -> Result<NativeScalarSecondRepeatPrefix<'_, R>> {
        let local = reserved_local_payload_bytes(max_positions)?;
        let global = staged_global_payload_bytes(max_positions)?;
        let visits = CORE_END + (CORE_END - CORE_START) + 1;
        let minimum = (visits - 5) as u64 * local as u64 + 5 * global;
        if minimum > max_kv_payload_bytes {
            return Err(invalid(
                "native second repeat prefix K/V payload exceeds declared budget",
            ));
        }
        let first = self.start_native_scalar_first_repeat_pass_prefix(
            max_positions,
            max_kv_payload_bytes - local as u64,
        )?;
        let NativeScalarFirstRepeatedVisit { core, controls, .. } = first
            .first
            .first
            .first
            .first
            .first
            .reader
            .start_native_scalar_first_repeated_visit(max_positions, local)?;
        Ok(NativeScalarSecondRepeatPrefix {
            first,
            repeated: ControlledVisit { core, controls },
        })
    }

    /// Start the forty-two-visit prefix with overall logical FP16 limits for
    /// thirty-five local and seven staged global caches, checked before I/O.
    pub fn start_native_scalar_second_repeat_pass_prefix(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: u64,
    ) -> Result<NativeScalarSecondRepeatPassPrefix<'_, R>> {
        let local = reserved_local_payload_bytes(max_positions)?;
        let global = staged_global_payload_bytes(max_positions)?;
        let layers = (CORE_START + 1)..CORE_END;
        let available = 2 * global + (layers.len() as u64 - 2) * local as u64;
        let earlier_visits = CORE_END + (CORE_END - CORE_START) + 1;
        let minimum = (earlier_visits as u64 - 5) * local as u64 + 5 * global + available;
        if minimum > max_kv_payload_bytes {
            return Err(invalid(
                "native second repeated pass K/V payload exceeds declared budget",
            ));
        }
        let is_global = |layer| layer == FIRST_CORE_BLOCK_GLOBAL || layer == CORE_END - 1;
        for layer in layers.clone() {
            if !self
                .index
                .scalar_attention_profile
                .as_ref()
                .is_some_and(|p| p.is_local(layer) != is_global(layer))
            {
                return Err(invalid(
                    "native second repeated pass requires the tagged local/global profile",
                ));
            }
        }
        let first = self.start_native_scalar_second_repeat_prefix(
            max_positions,
            max_kv_payload_bytes - available,
        )?;
        let reader = &mut *first.first.first.first.first.first.first.reader;
        let mut remaining = Vec::with_capacity(layers.len());
        for layer in layers {
            let core = if is_global(layer) {
                VisitCore::load_with_cache(
                    reader,
                    layer,
                    max_positions,
                    NativeScalarFp16Kv::with_staged_global_payload(max_positions, global)?,
                )?
            } else {
                VisitCore::load(reader, layer, max_positions, local)?
            };
            remaining.push(ControlledVisit {
                core,
                controls: load_repeat_controls(reader, layer)?,
            });
        }
        Ok(NativeScalarSecondRepeatPassPrefix { first, remaining })
    }

    /// Start the fixed native 48-visit text body. The aggregate FP16 logical
    /// payload covers forty reserved local and eight staged global caches.
    /// Check the full bound before any weight I/O or cache page allocation.
    pub fn start_native_scalar_text_body(
        &mut self,
        max_positions: u32,
        max_kv_payload_bytes: u64,
    ) -> Result<NativeScalarTextBody<'_, R>> {
        let plan = NativeScalarTextKvPlan::for_context(max_positions)?;
        if plan.required_cap_bytes() > max_kv_payload_bytes {
            return Err(invalid(
                "native text body K/V payload exceeds declared budget",
            ));
        }
        let last = TEXT_FINAL_LAYER;
        let coda_local = CORE_END..last;
        for layer in coda_local.clone() {
            self.check_local_prelude_layer(layer)?;
        }
        if !self
            .index
            .scalar_attention_profile
            .as_ref()
            .is_some_and(|p| !p.is_local(last))
        {
            return Err(invalid(
                "native coda requires the tagged global final physical layer",
            ));
        }
        let first = self.start_native_scalar_second_repeat_pass_prefix(
            max_positions,
            max_kv_payload_bytes - plan.coda_bytes(),
        )?;
        let reader = &mut *first.first.first.first.first.first.first.first.reader;
        let mut coda = Vec::with_capacity(coda_local.len() + 1);
        for layer in coda_local {
            coda.push(VisitCore::load(
                reader,
                layer,
                max_positions,
                plan.per_local_visit,
            )?);
        }
        coda.push(VisitCore::load_with_cache(
            reader,
            last,
            max_positions,
            NativeScalarFp16Kv::with_staged_global_payload(max_positions, plan.per_global_visit)?,
        )?);
        Ok(NativeScalarTextBody { first, coda })
    }

    fn check_local_prelude_layer(&self, layer: usize) -> Result<()> {
        if !self
            .index
            .scalar_attention_profile
            .as_ref()
            .is_some_and(|p| p.is_local(layer))
        {
            return Err(invalid(
                "native prelude requires the tagged local physical layer",
            ));
        }
        Ok(())
    }
}

fn load_repeat_controls<R: Read + Seek>(
    reader: &mut NativeTensorReader<R>,
    layer: usize,
) -> Result<[NativeScalarLoopController; 4]> {
    Ok([
        reader.load_native_scalar_loop_controller(layer, NativeScalarControllerKind::Attention)?,
        reader.load_native_scalar_loop_controller(layer, NativeScalarControllerKind::Key)?,
        reader.load_native_scalar_loop_controller(layer, NativeScalarControllerKind::Value)?,
        reader.load_native_scalar_loop_controller(layer, NativeScalarControllerKind::Mlp)?,
    ])
}

impl ControlledVisit {
    fn prepare<R: Read + Seek>(
        &mut self,
        reader: &mut NativeTensorReader<R>,
        current: &[f32],
        earlier_blocks: &[&[f32]],
        bank: [&[f32]; 2],
    ) -> Result<VisitDraft<'_>> {
        let messages = reader.native_scalar_core_messages(self.core.layer, bank[0], bank[1])?;
        self.core.prepare_conditioned(
            reader,
            current,
            earlier_blocks,
            Some(Feedback {
                controls: &self.controls,
                messages: &messages,
            }),
        )
    }
}

impl VisitCore {
    fn load<R: Read + Seek>(
        reader: &mut NativeTensorReader<R>,
        layer: usize,
        max_positions: u32,
        payload: usize,
    ) -> Result<Self> {
        let cache = NativeScalarFp16Kv::with_reserved_local_payload(max_positions, payload)?;
        Self::load_with_cache(reader, layer, max_positions, cache)
    }

    fn load_with_cache<R: Read + Seek>(
        reader: &mut NativeTensorReader<R>,
        layer: usize,
        max_positions: u32,
        cache: NativeScalarFp16Kv,
    ) -> Result<Self> {
        let precache = reader.load_native_scalar_precache_core(layer, 0)?;
        let gqa = reader.load_native_scalar_gqa(layer)?;
        let tail = reader.load_native_scalar_attention_tail_core(layer, 0)?;
        let mlp = reader.load_native_scalar_mlp_core(layer)?;
        Ok(Self {
            layer,
            max_positions,
            cache,
            precache,
            gqa,
            tail,
            mlp,
        })
    }

    fn check_position(&self, position: u32) -> Result<()> {
        if position >= self.max_positions
            || self.cache.next_position() != position
            || self.precache.next_position() != position
            || self.tail.next_position() != position
        {
            return Err(invalid("native visit cursor exhausted or out of sync"));
        }
        Ok(())
    }

    fn prepare<R: Read + Seek>(
        &mut self,
        reader: &mut NativeTensorReader<R>,
        current: &[f32],
        earlier_blocks: &[&[f32]],
    ) -> Result<VisitDraft<'_>> {
        self.prepare_conditioned(reader, current, earlier_blocks, None)
    }

    fn prepare_conditioned<R: Read + Seek>(
        &mut self,
        reader: &mut NativeTensorReader<R>,
        current: &[f32],
        earlier_blocks: &[&[f32]],
        feedback: Option<Feedback<'_>>,
    ) -> Result<VisitDraft<'_>> {
        // The bounded native prefixes retain blocks at physical L0/L6/L12.
        // A repeated visit receives independent feedback and state.
        if self.layer >= LAYERS || (self.layer >= CORE_END && feedback.is_some()) {
            return Err(invalid("unsupported native contiguous visit"));
        }
        let expected = self.layer.div_ceil(CORE_START);
        if earlier_blocks.len() != expected {
            return Err(invalid("unexpected native prefix residual block count"));
        }
        let depth = reader.native_scalar_attention_depth(self.layer, earlier_blocks, current)?;
        let raw = depth.as_inputs();
        let controlled = if let Some(f) = &feedback {
            let (query, key, value) = match raw {
                NativeAttentionInputs::SharedLocal(x) => (x, x, x),
                NativeAttentionInputs::Split { query, key, value } => (query, key, value),
            };
            Some([
                f.controls[0].eval(query, &f.messages.attention)?,
                f.controls[1].eval(key, &f.messages.key)?,
                f.controls[2].eval(value, &f.messages.value)?,
            ])
        } else {
            None
        };
        let inputs = match &controlled {
            Some([query, key, value]) => NativeAttentionInputs::Split { query, key, value },
            None => raw,
        };
        let precache = self.precache.prepare(reader, inputs)?;
        let stage = precache.output();
        let cache = self.cache.prepare_append(&stage.key, &stage.value)?;
        let attention = self.gqa.eval_staged(
            &cache,
            NativeScalarGqaInputs {
                query: &stage.query,
                relative: &stage.relative,
                sink: &stage.sink,
                gate: &stage.gate,
            },
        )?;
        let tail = self.tail.prepare(reader, &attention.attention, current)?;
        let next = tail.output();
        let mut retained: [&[f32]; 4] = [&[]; 4];
        let blocks = match (
            self.layer.is_multiple_of(CORE_START),
            next.saved_residual.as_deref(),
        ) {
            (true, Some(saved)) => {
                retained[..expected].copy_from_slice(earlier_blocks);
                retained[expected] = saved;
                &retained[..expected + 1]
            }
            (false, None) => earlier_blocks,
            _ => {
                return Err(invalid(
                    "native prefix changed the retained blocks unexpectedly",
                ));
            }
        };
        let mut mlp_input = reader.native_scalar_mlp_depth(self.layer, blocks, &next.current)?;
        if let Some(f) = &feedback {
            mlp_input = f.controls[3].eval(&mlp_input, &f.messages.mlp)?;
        }
        let mlp = self.mlp.prepare(reader, &mlp_input, &next.current)?;
        Ok(VisitDraft {
            precache,
            cache,
            tail,
            mlp,
        })
    }
}

impl<R: Read + Seek> NativeScalarFirstLocalVisit<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.core.cache.next_position()
    }

    /// Prepare the supported layer-zero visit without changing accepted state.
    pub fn prepare(&mut self, current: &[f32]) -> Result<NativeScalarFirstLocalDraft<'_>> {
        self.core.check_position(self.next_position())?;
        Ok(NativeScalarFirstLocalDraft(self.core.prepare(
            self.reader,
            current,
            &[],
        )?))
    }
}

impl<R: Read + Seek> NativeScalarTwoLocalPrelude<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.first.cache.next_position()
    }

    /// Prepare both visits using the same reader, carrying only the first
    /// draft's new current and retained block forward. An ordinary error or
    /// dropped prefix leaves both visits' accepted state unchanged.
    pub fn prepare(&mut self, current: &[f32]) -> Result<NativeScalarTwoLocalDraft<'_>> {
        let position = self.next_position();
        self.first.check_position(position)?;
        self.second.check_position(position)?;
        let first = self.first.prepare(self.reader, current, &[])?;
        let block = first
            .tail
            .output()
            .saved_residual
            .as_deref()
            .ok_or_else(|| invalid("native layer zero did not retain its residual block"))?;
        let second = self
            .second
            .prepare(self.reader, &first.mlp.output().values, &[block])?;
        Ok(NativeScalarTwoLocalDraft { first, second })
    }
}

impl<R: Read + Seek> NativeScalarLocalPrelude<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.visits[0].cache.next_position()
    }

    /// Prepare this position through every configured local visit. Ordinary
    /// errors and dropping a prepared prefix leave all accepted state intact.
    pub fn prepare(&mut self, current: &[f32]) -> Result<NativeScalarLocalPreludeDraft<'_>> {
        prepare_contiguous(self.reader, &mut self.visits, current)
            .map(NativeScalarLocalPreludeDraft)
    }
}

impl<R: Read + Seek> NativeScalarMixedPrelude<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.visits[0].cache.next_position()
    }

    /// Prepare all six visits, leaving every accepted cursor, cache and lag
    /// unchanged until the caller commits the complete mixed prefix.
    pub fn prepare(&mut self, current: &[f32]) -> Result<NativeScalarMixedPreludeDraft<'_>> {
        prepare_contiguous(self.reader, &mut self.visits, current)
            .map(NativeScalarMixedPreludeDraft)
    }
}

impl NativeScalarMixedPreludeDraft<'_> {
    pub fn position(&self) -> u32 {
        self.0.position()
    }

    pub fn current(&self) -> &[f32] {
        self.0.current()
    }

    /// Publish all six already checked rows and lags. The global page, if
    /// newly required, has already been allocated in the draft.
    pub fn commit(self) -> NativeScalarMixedPreludeStep {
        let (position, saved_residual, current) = self.0.commit();
        NativeScalarMixedPreludeStep {
            position,
            saved_residual,
            current,
        }
    }
}

impl<R: Read + Seek> NativeScalarFirstCorePrefix<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.prelude[0].cache.next_position()
    }

    /// Stage the six prelude visits, then the first core visit, using the
    /// prelude draft's current and its retained L0 residual as L6 inputs.
    pub fn prepare(&mut self, current: &[f32]) -> Result<NativeScalarFirstCorePrefixDraft<'_>> {
        prepare_first_core(
            self.reader,
            &mut self.prelude,
            &mut self.first_core,
            current,
        )
    }
}

impl NativeScalarFirstCorePrefixDraft<'_> {
    pub fn position(&self) -> u32 {
        self.first_core.cache.position()
    }

    pub fn current(&self) -> &[f32] {
        &self.first_core.mlp.output().values
    }

    /// Publish all seven checked visits and return the ordered residual blocks.
    pub fn commit(self) -> NativeScalarFirstCorePrefixStep {
        let (position, l0, _) = self.prelude.commit();
        let (core_position, l6, current) = self.first_core.commit();
        debug_assert_eq!(position, core_position);
        NativeScalarFirstCorePrefixStep {
            position,
            saved_residuals: [l0, l6.expect("checked layer-six block")],
            current,
        }
    }
}

impl<R: Read + Seek> NativeScalarFirstCoreBlockPrefix<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.first.next_position()
    }

    /// Stage all twelve physical visits with the same reader. Subsequent
    /// visits receive both retained blocks from the uncommitted L0/L6 drafts.
    pub fn prepare(
        &mut self,
        current: &[f32],
    ) -> Result<NativeScalarFirstCoreBlockPrefixDraft<'_>> {
        let NativeScalarFirstCorePrefix {
            reader,
            prelude,
            first_core,
        } = &mut self.first;
        prepare_first_core_block(reader, prelude, first_core, &mut self.remaining, current)
    }
}

impl NativeScalarFirstCoreBlockPrefixDraft<'_> {
    pub fn position(&self) -> u32 {
        self.first.position()
    }

    pub fn current(&self) -> &[f32] {
        &self
            .remaining
            .last()
            .expect("fixed first core block continuation")
            .mlp
            .output()
            .values
    }

    /// Publish the fully checked state of all twelve visits.
    pub fn commit(self) -> NativeScalarFirstCoreBlockPrefixStep {
        let NativeScalarFirstCorePrefixStep {
            position,
            saved_residuals,
            mut current,
        } = self.first.commit();
        for visit in self.remaining {
            let (at, saved, output) = visit.commit();
            debug_assert_eq!(at, position);
            debug_assert!(saved.is_none());
            current = output;
        }
        NativeScalarFirstCoreBlockPrefixStep {
            position,
            saved_residuals,
            current,
        }
    }
}

impl<R: Read + Seek> NativeScalarFirstCorePassPrefix<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.first.next_position()
    }

    /// Stage all eighteen visits before exposing the pass-zero result. No
    /// visit state changes unless the caller commits the complete draft.
    pub fn prepare(&mut self, current: &[f32]) -> Result<NativeScalarFirstCorePassPrefixDraft<'_>> {
        let NativeScalarFirstCoreBlockPrefix { first, remaining } = &mut self.first;
        let NativeScalarFirstCorePrefix {
            reader,
            prelude,
            first_core,
        } = first;
        prepare_first_core_pass(
            reader,
            prelude,
            first_core,
            remaining,
            &mut self.second,
            current,
        )
    }
}

impl NativeScalarFirstCorePassPrefixDraft<'_> {
    pub fn position(&self) -> u32 {
        self.first.position()
    }

    pub fn current(&self) -> &[f32] {
        &self
            .second
            .last()
            .expect("fixed second core block")
            .mlp
            .output()
            .values
    }

    /// Publish the checked rows and lag state and return the three retained
    /// blocks and the current output, with no later-pass reset or head.
    pub fn commit(self) -> NativeScalarFirstCorePassPrefixStep {
        let NativeScalarFirstCoreBlockPrefixStep {
            position,
            saved_residuals: [l0, l6],
            ..
        } = self.first.commit();
        let mut second = self.second.into_iter();
        let (at, l12, mut current) = second.next().expect("checked second core block").commit();
        debug_assert_eq!(at, position);
        for visit in second {
            let (at, saved, output) = visit.commit();
            debug_assert_eq!(at, position);
            debug_assert!(saved.is_none());
            current = output;
        }
        NativeScalarFirstCorePassPrefixStep {
            position,
            saved_residuals: [l0, l6, l12.expect("checked layer-twelve block")],
            current,
        }
    }
}

impl<R: Read + Seek> NativeScalarFirstRepeatedVisit<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.core.cache.next_position()
    }

    /// Evaluate the four tagged feedback messages from the caller-managed
    /// prior pass bank and stage one new, separately owned L6 state.
    pub fn prepare(
        &mut self,
        inputs: NativeScalarFirstRepeatInputs<'_>,
    ) -> Result<NativeScalarFirstRepeatedDraft<'_>> {
        prepare_repeated(self.reader, &mut self.core, &self.controls, inputs)
    }
}

fn prepare_repeated<'a, R: Read + Seek>(
    reader: &mut NativeTensorReader<R>,
    core: &'a mut VisitCore,
    controls: &[NativeScalarLoopController; 4],
    inputs: NativeScalarFirstRepeatInputs<'_>,
) -> Result<NativeScalarFirstRepeatedDraft<'a>> {
    core.check_position(core.cache.next_position())?;
    if [inputs.reset_current, inputs.retained_prelude]
        .iter()
        .any(|x| x.len() != super::expert_rows::SCALAR_HIDDEN || x.iter().any(|v| !v.is_finite()))
    {
        return Err(invalid("invalid native first repeat prelude residual"));
    }
    let messages = reader.native_scalar_core_messages(
        CORE_START,
        inputs.prior_interior_block,
        inputs.prior_final_current,
    )?;
    let feedback = Feedback {
        controls,
        messages: &messages,
    };
    core.prepare_conditioned(
        reader,
        inputs.reset_current,
        &[inputs.retained_prelude],
        Some(feedback),
    )
    .map(NativeScalarFirstRepeatedDraft)
}

impl NativeScalarFirstRepeatedDraft<'_> {
    pub fn position(&self) -> u32 {
        self.0.cache.position()
    }

    pub fn current(&self) -> &[f32] {
        &self.0.mlp.output().values
    }

    /// Publish only the already checked repeated L6 state.
    pub fn commit(self) -> NativeScalarFirstRepeatedStep {
        let (position, saved, current) = self.0.commit();
        NativeScalarFirstRepeatedStep {
            position,
            saved_residual: saved.expect("checked repeated L6 block"),
            current,
        }
    }
}

impl<R: Read + Seek> NativeScalarFirstRepeatPrefix<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.first.next_position()
    }

    /// Stage one token through pass zero and the first reset L6, without
    /// accepting any pass-zero state before the repeated draft succeeds.
    pub fn prepare(&mut self, current: &[f32]) -> Result<NativeScalarFirstRepeatPrefixDraft<'_>> {
        self.prepare_with_reader(current).map(|(_, draft)| draft)
    }

    fn prepare_with_reader(
        &mut self,
        current: &[f32],
    ) -> Result<(
        &mut NativeTensorReader<R>,
        NativeScalarFirstRepeatPrefixDraft<'_>,
    )> {
        self.repeated.check_position(self.next_position())?;
        let NativeScalarFirstCorePassPrefix { first, second } = &mut self.first;
        let NativeScalarFirstCoreBlockPrefix { first, remaining } = first;
        let NativeScalarFirstCorePrefix {
            reader,
            prelude,
            first_core,
        } = first;
        let first =
            prepare_first_core_pass(reader, prelude, first_core, remaining, second, current)?;
        let reset = &first.first.first.prelude;
        let [Some(l0), Some(l12)] = [
            reset.visits[0].tail.output().saved_residual.as_deref(),
            first.second[0].tail.output().saved_residual.as_deref(),
        ] else {
            return Err(invalid(
                "native first repeat prefix lost the reset or bank residual",
            ));
        };
        let inputs = NativeScalarFirstRepeatInputs {
            reset_current: reset.current(),
            retained_prelude: l0,
            prior_interior_block: l12,
            prior_final_current: first.current(),
        };
        let repeated = prepare_repeated(reader, &mut self.repeated, &self.controls, inputs)?;
        Ok((
            reader,
            NativeScalarFirstRepeatPrefixDraft { first, repeated },
        ))
    }
}

impl NativeScalarFirstRepeatPrefixDraft<'_> {
    pub fn position(&self) -> u32 {
        self.repeated.position()
    }

    pub fn current(&self) -> &[f32] {
        self.repeated.current()
    }

    /// Publish the checked prior-pass and repeated visit state together.
    pub fn commit(self) -> NativeScalarFirstRepeatPrefixStep {
        let NativeScalarFirstCorePassPrefixStep {
            position,
            saved_residuals: [l0, _, _],
            ..
        } = self.first.commit();
        let NativeScalarFirstRepeatedStep {
            position: at,
            saved_residual,
            current,
        } = self.repeated.commit();
        debug_assert_eq!(at, position);
        NativeScalarFirstRepeatPrefixStep {
            position,
            saved_residuals: [l0, saved_residual],
            current,
        }
    }
}

impl<R: Read + Seek> NativeScalarFirstRepeatBlockPrefix<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.first.next_position()
    }

    /// Stage pass zero and the first repeated block with the same fixed
    /// prior-pass bank for every repeat controller. No earlier state is
    /// published if any repeated visit fails or if this draft is dropped.
    pub fn prepare(
        &mut self,
        current: &[f32],
    ) -> Result<NativeScalarFirstRepeatBlockPrefixDraft<'_>> {
        self.prepare_with_reader(current).map(|(_, draft)| draft)
    }

    fn prepare_with_reader(
        &mut self,
        current: &[f32],
    ) -> Result<(
        &mut NativeTensorReader<R>,
        NativeScalarFirstRepeatBlockPrefixDraft<'_>,
    )> {
        let position = self.next_position();
        for entry in &self.remaining {
            entry.core.check_position(position)?;
        }
        let (reader, first) = self.first.prepare_with_reader(current)?;
        let [
            Some(prelude_block),
            Some(repeated_block),
            Some(prior_interior),
        ] = [
            first.first.first.first.prelude.visits[0]
                .tail
                .output()
                .saved_residual
                .as_deref(),
            first.repeated.0.tail.output().saved_residual.as_deref(),
            first.first.second[0]
                .tail
                .output()
                .saved_residual
                .as_deref(),
        ]
        else {
            return Err(invalid("native first repeated block lost a residual"));
        };
        let bank = [prior_interior, first.first.current()];
        let blocks = [prelude_block, repeated_block];
        let mut remaining = Vec::<VisitDraft<'_>>::with_capacity(self.remaining.len());
        for entry in &mut self.remaining {
            let current = remaining
                .last()
                .map_or(first.current(), |draft| &draft.mlp.output().values);
            remaining.push(entry.prepare(reader, current, &blocks, bank)?);
        }
        Ok((
            reader,
            NativeScalarFirstRepeatBlockPrefixDraft { first, remaining },
        ))
    }
}

impl NativeScalarFirstRepeatBlockPrefixDraft<'_> {
    pub fn position(&self) -> u32 {
        self.first.position()
    }

    pub fn current(&self) -> &[f32] {
        &self
            .remaining
            .last()
            .expect("fixed repeated block")
            .mlp
            .output()
            .values
    }

    /// Publish the fixed earlier visits and the new repeated block together.
    pub fn commit(self) -> NativeScalarFirstRepeatBlockPrefixStep {
        let NativeScalarFirstRepeatPrefixStep {
            position,
            saved_residuals,
            mut current,
        } = self.first.commit();
        for draft in self.remaining {
            let (at, saved, output) = draft.commit();
            debug_assert_eq!(at, position);
            debug_assert!(saved.is_none());
            current = output;
        }
        NativeScalarFirstRepeatBlockPrefixStep {
            position,
            saved_residuals,
            current,
        }
    }
}

impl<R: Read + Seek> NativeScalarFirstRepeatPassPrefix<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.first.next_position()
    }

    /// Continue from repeated L11 with the same pass-zero feedback bank. The
    /// new repeated L12 block joins the within-pass depth bank only.
    pub fn prepare(
        &mut self,
        current: &[f32],
    ) -> Result<NativeScalarFirstRepeatPassPrefixDraft<'_>> {
        self.prepare_with_reader(current).map(|(_, draft)| draft)
    }

    fn prepare_with_reader(
        &mut self,
        current: &[f32],
    ) -> Result<(
        &mut NativeTensorReader<R>,
        NativeScalarFirstRepeatPassPrefixDraft<'_>,
    )> {
        let position = self.next_position();
        for entry in &self.second {
            entry.core.check_position(position)?;
        }
        let (reader, first) = self.first.prepare_with_reader(current)?;
        let pass0 = &first.first.first;
        let [Some(l0), Some(repeated_l6), Some(prior_l12)] = [
            pass0.first.first.prelude.visits[0]
                .tail
                .output()
                .saved_residual
                .as_deref(),
            first
                .first
                .repeated
                .0
                .tail
                .output()
                .saved_residual
                .as_deref(),
            pass0.second[0].tail.output().saved_residual.as_deref(),
        ] else {
            return Err(invalid("native first repeated pass lost a residual"));
        };
        let bank = [prior_l12, pass0.current()];
        let mut second = Vec::<VisitDraft<'_>>::with_capacity(self.second.len());
        for entry in &mut self.second {
            if let Some(previous) = second.last() {
                let l12 = second[0]
                    .tail
                    .output()
                    .saved_residual
                    .as_deref()
                    .ok_or_else(|| {
                        invalid("native first repeated pass lost its new L12 residual")
                    })?;
                second.push(entry.prepare(
                    reader,
                    &previous.mlp.output().values,
                    &[l0, repeated_l6, l12],
                    bank,
                )?);
            } else {
                second.push(entry.prepare(reader, first.current(), &[l0, repeated_l6], bank)?);
            }
        }
        Ok((
            reader,
            NativeScalarFirstRepeatPassPrefixDraft { first, second },
        ))
    }
}

impl NativeScalarFirstRepeatPassPrefixDraft<'_> {
    pub fn position(&self) -> u32 {
        self.first.position()
    }

    pub fn current(&self) -> &[f32] {
        &self
            .second
            .last()
            .expect("fixed second repeated block")
            .mlp
            .output()
            .values
    }

    /// Publish the two fully staged core passes and return the surviving blocks.
    pub fn commit(self) -> NativeScalarFirstRepeatPassPrefixStep {
        let NativeScalarFirstRepeatBlockPrefixStep {
            position,
            saved_residuals: [l0, l6],
            ..
        } = self.first.commit();
        let mut second = self.second.into_iter();
        let (at, l12, mut current) = second.next().expect("checked repeated L12").commit();
        debug_assert_eq!(at, position);
        for entry in second {
            let (at, saved, output) = entry.commit();
            debug_assert_eq!(at, position);
            debug_assert!(saved.is_none());
            current = output;
        }
        NativeScalarFirstRepeatPassPrefixStep {
            position,
            saved_residuals: [l0, l6, l12.expect("checked repeated L12 block")],
            current,
        }
    }
}

impl<R: Read + Seek> NativeScalarSecondRepeatPrefix<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.first.next_position()
    }

    /// Reset to the L0 saved block/L5 current again. This time only the
    /// first repeat's L12/L17 pair feeds the cross-pass controllers.
    pub fn prepare(&mut self, current: &[f32]) -> Result<NativeScalarSecondRepeatPrefixDraft<'_>> {
        self.prepare_with_reader(current).map(|(_, draft)| draft)
    }

    fn prepare_with_reader(
        &mut self,
        current: &[f32],
    ) -> Result<(
        &mut NativeTensorReader<R>,
        NativeScalarSecondRepeatPrefixDraft<'_>,
    )> {
        self.repeated.core.check_position(self.next_position())?;
        let (reader, first) = self.first.prepare_with_reader(current)?;
        let prelude = &first.first.first.first.first.first.prelude;
        let [Some(l0), Some(prior_l12)] = [
            prelude.visits[0].tail.output().saved_residual.as_deref(),
            first.second[0].tail.output().saved_residual.as_deref(),
        ] else {
            return Err(invalid(
                "native second repeat prefix lost the reset or previous bank",
            ));
        };
        let repeated = prepare_repeated(
            reader,
            &mut self.repeated.core,
            &self.repeated.controls,
            NativeScalarFirstRepeatInputs {
                reset_current: prelude.current(),
                retained_prelude: l0,
                prior_interior_block: prior_l12,
                prior_final_current: first.current(),
            },
        )?;
        Ok((
            reader,
            NativeScalarSecondRepeatPrefixDraft { first, repeated },
        ))
    }
}

impl NativeScalarSecondRepeatPrefixDraft<'_> {
    pub fn position(&self) -> u32 {
        self.repeated.position()
    }

    pub fn current(&self) -> &[f32] {
        self.repeated.current()
    }

    /// Publish all fixed visits, returning only the new pass's L0/L6 blocks.
    pub fn commit(self) -> NativeScalarSecondRepeatPrefixStep {
        let NativeScalarFirstRepeatPassPrefixStep {
            position,
            saved_residuals: [l0, _, _],
            ..
        } = self.first.commit();
        let NativeScalarFirstRepeatedStep {
            position: at,
            saved_residual,
            current,
        } = self.repeated.commit();
        debug_assert_eq!(position, at);
        NativeScalarSecondRepeatPrefixStep {
            position,
            saved_residuals: [l0, saved_residual],
            current,
        }
    }
}

impl<R: Read + Seek> NativeScalarSecondRepeatPassPrefix<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.first.next_position()
    }

    /// Complete the last core pass from the staged reset. The feedback bank
    /// stays the preceding pass's L12/L17 pair; later depth uses the new L12.
    pub fn prepare(
        &mut self,
        current: &[f32],
    ) -> Result<NativeScalarSecondRepeatPassPrefixDraft<'_>> {
        self.prepare_with_reader(current).map(|(_, draft)| draft)
    }

    fn prepare_with_reader(
        &mut self,
        current: &[f32],
    ) -> Result<(
        &mut NativeTensorReader<R>,
        NativeScalarSecondRepeatPassPrefixDraft<'_>,
    )> {
        let position = self.next_position();
        for entry in &self.remaining {
            entry.core.check_position(position)?;
        }
        let (reader, first) = self.first.prepare_with_reader(current)?;
        let prelude = &first.first.first.first.first.first.first.prelude;
        let [Some(l0), Some(l6), Some(prior_l12)] = [
            prelude.visits[0].tail.output().saved_residual.as_deref(),
            first.repeated.0.tail.output().saved_residual.as_deref(),
            first.first.second[0]
                .tail
                .output()
                .saved_residual
                .as_deref(),
        ] else {
            return Err(invalid("native second repeated pass lost a residual"));
        };
        let bank = [prior_l12, first.first.current()];
        let mut remaining = Vec::<VisitDraft<'_>>::with_capacity(self.remaining.len());
        for entry in &mut self.remaining {
            let current = remaining
                .last()
                .map_or(first.current(), |draft| &draft.mlp.output().values);
            if entry.core.layer > FIRST_CORE_BLOCK_END {
                let l12 = remaining[REPEAT_INTERIOR_OFFSET]
                    .tail
                    .output()
                    .saved_residual
                    .as_deref()
                    .ok_or_else(|| {
                        invalid("native second repeated pass lost its own L12 residual")
                    })?;
                remaining.push(entry.prepare(reader, current, &[l0, l6, l12], bank)?);
            } else {
                remaining.push(entry.prepare(reader, current, &[l0, l6], bank)?);
            }
        }
        Ok((
            reader,
            NativeScalarSecondRepeatPassPrefixDraft { first, remaining },
        ))
    }
}

impl NativeScalarSecondRepeatPassPrefixDraft<'_> {
    pub fn position(&self) -> u32 {
        self.first.position()
    }

    pub fn current(&self) -> &[f32] {
        &self
            .remaining
            .last()
            .expect("fixed final core visit")
            .mlp
            .output()
            .values
    }

    /// Publish all checked core state; no coda, head or generated token yet.
    pub fn commit(self) -> NativeScalarSecondRepeatPassPrefixStep {
        let NativeScalarSecondRepeatPrefixStep {
            position,
            saved_residuals: [l0, l6],
            mut current,
        } = self.first.commit();
        let mut l12 = None;
        for (index, entry) in self.remaining.into_iter().enumerate() {
            let (at, saved, output) = entry.commit();
            debug_assert_eq!(position, at);
            if index == REPEAT_INTERIOR_OFFSET {
                l12 = saved;
            } else {
                debug_assert!(saved.is_none());
            }
            current = output;
        }
        NativeScalarSecondRepeatPassPrefixStep {
            position,
            saved_residuals: [l0, l6, l12.expect("checked repeat L12 block")],
            current,
        }
    }
}

impl<'a, R: Read + Seek> NativeScalarTextBody<'a, R> {
    /// Use a caller-given next unconsumed token as the seed, then feed back
    /// the deterministic maximum score after each accepted step.
    pub fn into_greedy(self, seed: usize) -> NativeScalarGreedyText<'a, R> {
        NativeScalarGreedyText {
            body: self,
            pending_token: seed,
        }
    }
}

impl<R: Read + Seek> NativeScalarGreedyText<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.body.next_position()
    }

    pub fn pending_token(&self) -> usize {
        self.pending_token
    }

    /// Evaluate the pending ID without publishing it or any visit state.
    /// The caller determines when to stop and whether a prepared step commits.
    pub fn prepare_next(&mut self) -> Result<NativeScalarGreedyTextDraft<'_>> {
        let head = self.body.prepare_token(self.pending_token)?;
        Ok(NativeScalarGreedyTextDraft {
            token: &mut self.pending_token,
            head,
        })
    }
}

impl NativeScalarGreedyTextDraft<'_> {
    pub fn position(&self) -> u32 {
        self.head.position()
    }

    pub fn input_token(&self) -> usize {
        *self.token
    }

    pub fn head(&self) -> &NativeScalarHead {
        self.head.head()
    }

    /// Publish the accepted visit state and queue the winning ID for feedback.
    pub fn commit(self) -> NativeScalarHead {
        let head = self.head.commit();
        *self.token = head.winning_id;
        head
    }
}

impl<R: Read + Seek> NativeScalarTextBody<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.first.next_position()
    }

    /// Stage the full text body without a fourth controlled pass. The first
    /// coda layer retains the last core current as the final saved block.
    pub fn prepare(&mut self, current: &[f32]) -> Result<NativeScalarTextBodyDraft<'_>> {
        self.prepare_with_reader(current).map(|(_, draft)| draft)
    }

    /// Stage a caller-provided normalized input through all visits, the final
    /// depth query and the text head. This does not look up a token embedding.
    /// Head errors or a dropped draft leave every accepted visit unchanged.
    pub fn prepare_head(&mut self, current: &[f32]) -> Result<NativeScalarTextHeadDraft<'_>> {
        let (reader, body) = self.prepare_with_reader(current)?;
        let mixed =
            reader.native_scalar_pre_head_depth(&body.saved_residuals()?, body.current())?;
        let head = reader.eval_native_text_head_scalar(&mixed)?;
        Ok(NativeScalarTextHeadDraft { body, mixed, head })
    }

    /// Stage one native text token ID through embedding, all forty-eight
    /// visits and the streamed head. Selection and subsequent tokens are
    /// caller-owned. Errors and abandonment do not publish visit state.
    pub fn prepare_token(&mut self, token: usize) -> Result<NativeScalarTextHeadDraft<'_>> {
        let embedding = self.token_embedding(token)?;
        self.prepare_head(&embedding.normalized)
    }

    #[cfg(feature = "inkling2-tokenizer")]
    pub(crate) fn accept_native_prefill_token(&mut self, token: usize) -> Result<()> {
        let embedding = self.token_embedding(token)?;
        self.prepare(&embedding.normalized)?.commit();
        Ok(())
    }

    fn token_embedding(&mut self, token: usize) -> Result<super::NativeScalarEmbedding> {
        let position = self.next_position();
        let prefix = &mut self.first.first.first.first.first.first.first.first;
        prefix.prelude[0].check_position(position)?;
        prefix.reader.read_native_text_embedding_scalar(token)
    }

    fn prepare_with_reader(
        &mut self,
        current: &[f32],
    ) -> Result<(&mut NativeTensorReader<R>, NativeScalarTextBodyDraft<'_>)> {
        let position = self.next_position();
        for core in &self.coda {
            core.check_position(position)?;
        }
        let (reader, first) = self.first.prepare_with_reader(current)?;
        let prelude = &first.first.first.first.first.first.first.first.prelude;
        let [Some(l0), Some(l6), Some(l12)] = [
            prelude.visits[0].tail.output().saved_residual.as_deref(),
            first
                .first
                .repeated
                .0
                .tail
                .output()
                .saved_residual
                .as_deref(),
            first.remaining[REPEAT_INTERIOR_OFFSET]
                .tail
                .output()
                .saved_residual
                .as_deref(),
        ] else {
            return Err(invalid("native coda lost a retained core block"));
        };
        let mut coda = Vec::<VisitDraft<'_>>::with_capacity(self.coda.len());
        for core in &mut self.coda {
            if let Some(previous) = coda.last() {
                let l18 = coda[0]
                    .tail
                    .output()
                    .saved_residual
                    .as_deref()
                    .ok_or_else(|| invalid("native coda lost its boundary block"))?;
                coda.push(core.prepare(
                    reader,
                    &previous.mlp.output().values,
                    &[l0, l6, l12, l18],
                )?);
            } else {
                coda.push(core.prepare(reader, first.current(), &[l0, l6, l12])?);
            }
        }
        Ok((reader, NativeScalarTextBodyDraft { first, coda }))
    }
}

impl NativeScalarTextHeadDraft<'_> {
    pub fn position(&self) -> u32 {
        self.body.position()
    }

    /// The four-block depth mix, before final RMS normalization.
    pub fn mixed(&self) -> &[f32] {
        &self.mixed
    }

    pub fn head(&self) -> &NativeScalarHead {
        &self.head
    }

    /// Publish all checked visit state and return the already evaluated head.
    pub fn commit(self) -> NativeScalarHead {
        self.body.commit();
        self.head
    }
}

impl NativeScalarTextBodyDraft<'_> {
    fn saved_residuals(&self) -> Result<[&[f32]; 4]> {
        let prelude = &self.first.first.first.first.first.first.first.first.prelude;
        let blocks = [
            &prelude.visits[0],
            &self.first.first.repeated.0,
            &self.first.remaining[REPEAT_INTERIOR_OFFSET],
            &self.coda[0],
        ];
        let [Some(l0), Some(l6), Some(l12), Some(l18)] =
            blocks.map(|draft| draft.tail.output().saved_residual.as_deref())
        else {
            return Err(invalid("native text head lost a retained block"));
        };
        Ok([l0, l6, l12, l18])
    }

    pub fn position(&self) -> u32 {
        self.first.position()
    }

    pub fn current(&self) -> &[f32] {
        &self
            .coda
            .last()
            .expect("final coda visit")
            .mlp
            .output()
            .values
    }

    /// Publish the whole body when the caller is satisfied with its output.
    pub fn commit(self) -> NativeScalarTextBodyStep {
        let NativeScalarSecondRepeatPassPrefixStep {
            position,
            saved_residuals: [l0, l6, l12],
            ..
        } = self.first.commit();
        let mut coda = self.coda.into_iter();
        let (at, l18, mut current) = coda.next().expect("checked coda boundary").commit();
        debug_assert_eq!(position, at);
        for entry in coda {
            let (at, saved, output) = entry.commit();
            debug_assert_eq!(position, at);
            debug_assert!(saved.is_none());
            current = output;
        }
        NativeScalarTextBodyStep {
            position,
            saved_residuals: [l0, l6, l12, l18.expect("checked coda boundary block")],
            current,
        }
    }
}

fn prepare_first_core_pass<'a, R: Read + Seek>(
    reader: &mut NativeTensorReader<R>,
    prelude: &'a mut [VisitCore],
    first_core: &'a mut VisitCore,
    remaining: &'a mut [VisitCore],
    second_cores: &'a mut [VisitCore],
    current: &[f32],
) -> Result<NativeScalarFirstCorePassPrefixDraft<'a>> {
    let position = prelude[0].cache.next_position();
    for core in &*second_cores {
        core.check_position(position)?;
    }
    let first = prepare_first_core_block(reader, prelude, first_core, remaining, current)?;
    let [Some(l0), Some(l6)] = [
        first.first.prelude.visits[0]
            .tail
            .output()
            .saved_residual
            .as_deref(),
        first
            .first
            .first_core
            .tail
            .output()
            .saved_residual
            .as_deref(),
    ] else {
        return Err(invalid(
            "native first core pass lost an earlier residual block",
        ));
    };
    let mut second = Vec::<VisitDraft<'_>>::with_capacity(second_cores.len());
    for core in second_cores {
        if let Some(previous) = second.last() {
            let l12 = second[0]
                .tail
                .output()
                .saved_residual
                .as_deref()
                .ok_or_else(|| invalid("native first core pass lost the layer-twelve block"))?;
            second.push(core.prepare(reader, &previous.mlp.output().values, &[l0, l6, l12])?);
        } else {
            second.push(core.prepare(reader, first.current(), &[l0, l6])?);
        }
    }
    Ok(NativeScalarFirstCorePassPrefixDraft { first, second })
}

fn prepare_first_core_block<'a, R: Read + Seek>(
    reader: &mut NativeTensorReader<R>,
    prelude: &'a mut [VisitCore],
    first_core: &'a mut VisitCore,
    continuation: &'a mut [VisitCore],
    current: &[f32],
) -> Result<NativeScalarFirstCoreBlockPrefixDraft<'a>> {
    let position = prelude[0].cache.next_position();
    for core in &*continuation {
        core.check_position(position)?;
    }
    let first = prepare_first_core(reader, prelude, first_core, current)?;
    let saved = [
        first.prelude.visits[0]
            .tail
            .output()
            .saved_residual
            .as_deref(),
        first.first_core.tail.output().saved_residual.as_deref(),
    ];
    let [Some(prelude_block), Some(core_block)] = saved else {
        return Err(invalid("native first core block lost a retained residual"));
    };
    let mut remaining = Vec::<VisitDraft<'_>>::with_capacity(continuation.len());
    for core in continuation {
        let previous = remaining
            .last()
            .map_or(first.current(), |draft| &draft.mlp.output().values);
        remaining.push(core.prepare(reader, previous, &[prelude_block, core_block])?);
    }
    Ok(NativeScalarFirstCoreBlockPrefixDraft { first, remaining })
}

fn prepare_first_core<'a, R: Read + Seek>(
    reader: &mut NativeTensorReader<R>,
    prelude: &'a mut [VisitCore],
    first_core: &'a mut VisitCore,
    current: &[f32],
) -> Result<NativeScalarFirstCorePrefixDraft<'a>> {
    first_core.check_position(prelude[0].cache.next_position())?;
    let prelude = prepare_contiguous(reader, prelude, current)?;
    let saved = prelude.visits[0]
        .tail
        .output()
        .saved_residual
        .as_deref()
        .ok_or_else(|| invalid("native first core prefix lost layer zero's retained block"))?;
    let first_core = first_core.prepare(reader, prelude.current(), &[saved])?;
    Ok(NativeScalarFirstCorePrefixDraft {
        prelude,
        first_core,
    })
}

fn prepare_contiguous<'a, R: Read + Seek>(
    reader: &mut NativeTensorReader<R>,
    visits: &'a mut [VisitCore],
    current: &[f32],
) -> Result<ContiguousDraft<'a>> {
    let position = visits[0].cache.next_position();
    for visit in &*visits {
        visit.check_position(position)?;
    }
    let mut drafts = Vec::<VisitDraft<'_>>::with_capacity(visits.len());
    for core in visits {
        let (input, saved) = match drafts.as_slice() {
            [] => (current, None),
            [first, ..] => {
                let block = first
                    .tail
                    .output()
                    .saved_residual
                    .as_deref()
                    .ok_or_else(|| invalid("native prelude lost layer zero's retained block"))?;
                let previous = drafts.last().expect("non-empty prefix");
                (previous.mlp.output().values.as_slice(), Some(block))
            }
        };
        drafts.push(core.prepare(reader, input, saved.as_slice())?);
    }
    Ok(ContiguousDraft { visits: drafts })
}

impl NativeScalarLocalPreludeDraft<'_> {
    pub fn position(&self) -> u32 {
        self.0.position()
    }
    pub fn current(&self) -> &[f32] {
        self.0.current()
    }

    /// Publish the already checked caches and lags for every local visit.
    pub fn commit(self) -> NativeScalarLocalPreludeStep {
        let (position, saved_residual, current) = self.0.commit();
        NativeScalarLocalPreludeStep {
            position,
            saved_residual,
            current,
        }
    }
}

impl ContiguousDraft<'_> {
    fn position(&self) -> u32 {
        self.visits[0].cache.position()
    }
    fn current(&self) -> &[f32] {
        &self
            .visits
            .last()
            .expect("non-empty prefix")
            .mlp
            .output()
            .values
    }

    fn commit(self) -> (u32, Vec<f32>, Vec<f32>) {
        let mut visits = self.visits.into_iter();
        let (position, saved, mut current) = visits.next().expect("non-empty prefix").commit();
        for visit in visits {
            let (p, extra, output) = visit.commit();
            debug_assert_eq!(p, position);
            debug_assert!(extra.is_none());
            current = output;
        }
        (position, saved.expect("checked layer-zero block"), current)
    }
}

impl VisitDraft<'_> {
    fn commit(self) -> (u32, Option<Vec<f32>>, Vec<f32>) {
        let position = self.cache.commit();
        self.precache.commit();
        let tail = self.tail.commit();
        let mlp = self.mlp.commit();
        (position, tail.saved_residual, mlp.values)
    }
}

impl NativeScalarFirstLocalDraft<'_> {
    pub fn position(&self) -> u32 {
        self.0.cache.position()
    }
    pub fn current(&self) -> &[f32] {
        &self.0.mlp.output().values
    }

    /// Publish the checked cache row and lags using reserved storage.
    pub fn commit(self) -> NativeScalarFirstLocalStep {
        let (position, saved, current) = self.0.commit();
        NativeScalarFirstLocalStep {
            position,
            saved_residual: saved.expect("checked layer-zero residual block"),
            current,
        }
    }
}

impl NativeScalarTwoLocalDraft<'_> {
    pub fn position(&self) -> u32 {
        self.first.cache.position()
    }
    pub fn current(&self) -> &[f32] {
        &self.second.mlp.output().values
    }

    /// Publish both visits. No stage reads weights or reserves a page here.
    pub fn commit(self) -> NativeScalarTwoLocalStep {
        let (position, saved, _) = self.first.commit();
        let (second_position, _, current) = self.second.commit();
        debug_assert_eq!(position, second_position);
        NativeScalarTwoLocalStep {
            position,
            saved_residual: saved.expect("checked layer-zero residual block"),
            current,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use sha2::{Digest, Sha256};
    use std::{
        collections::BTreeMap,
        fs, io,
        path::{Path, PathBuf},
    };

    type Range = (u64, usize);
    type Phases = BTreeMap<String, Vec<u32>>;

    struct Ranges {
        size: u64,
        at: u64,
        parts: BTreeMap<u64, Vec<u8>>,
        files: BTreeMap<u64, (PathBuf, usize)>,
        requested: Vec<Range>,
        head: Option<fs::File>,
        fail_once_at: Option<u64>,
        prior_matching_reads: usize,
    }
    impl Read for Ranges {
        fn read(&mut self, dest: &mut [u8]) -> io::Result<usize> {
            self.requested.push((self.at, dest.len()));
            if self.fail_once_at == Some(self.at) {
                if self.prior_matching_reads == 0 {
                    self.fail_once_at = None;
                    return Err(io::Error::other(
                        "injected composed visit last expert failure",
                    ));
                }
                self.prior_matching_reads -= 1;
            }
            if let Some(data) = self.parts.get(&self.at).filter(|x| x.len() == dest.len()) {
                dest.copy_from_slice(data);
            } else if let Some((path, _)) = self
                .files
                .get(&self.at)
                .filter(|(_, len)| *len == dest.len())
            {
                fs::File::open(path)?.read_exact(dest)?;
            } else if let Some(head) = self.head.as_mut().filter(|_| {
                if self.at == CODA_HEAD_QUERY || self.at == CODA_HEAD_NORM {
                    return dest.len() == 4 * 2304;
                }
                if TOKEN_EMBEDDING_READS
                    .iter()
                    .flatten()
                    .chain(&GREEDY_EMBEDDING_READS)
                    .any(|&r| r == (self.at, dest.len()))
                {
                    return true;
                }
                let len = (CODA_HEAD_TOKENS * CODA_HEAD_ROW) as u64;
                self.at.checked_sub(CODA_HEAD_START).is_some_and(|offset| {
                    offset < len
                        && offset.is_multiple_of(CODA_HEAD_TILE as u64)
                        && dest.len() == (len - offset).min(CODA_HEAD_TILE as u64) as usize
                })
            }) {
                head.seek(io::SeekFrom::Start(self.at))?;
                head.read_exact(dest)?;
            } else {
                return Err(io::Error::other(format!(
                    "unplanned composed-visit read {}:{}",
                    self.at,
                    dest.len()
                )));
            }
            self.at += dest.len() as u64;
            Ok(dest.len())
        }
    }
    impl Seek for Ranges {
        fn seek(&mut self, at: io::SeekFrom) -> io::Result<u64> {
            self.at = match at {
                io::SeekFrom::Start(at) if at <= self.size => at,
                io::SeekFrom::End(0) => self.size,
                _ => return Err(io::Error::other("unexpected composed-visit seek")),
            };
            Ok(self.at)
        }
    }

    fn json(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }
    fn span(row: &Value) -> Range {
        (
            row["at"].as_u64().unwrap(),
            row["bytes"].as_u64().unwrap() as usize,
        )
    }
    fn frames(path: &Path, marker: &str) -> Vec<Phases> {
        let mut rows = Vec::new();
        for line in fs::read_to_string(path).unwrap().lines() {
            let mut fields = line.split('\t');
            let name = fields.next().unwrap();
            if name == marker {
                if rows.len() == 2 {
                    break;
                }
                assert_eq!(fields.next().unwrap().parse::<usize>().unwrap(), rows.len());
                rows.push(Phases::new());
            } else {
                let bits = fields.map(|v| v.parse::<u32>().unwrap()).collect();
                assert!(
                    rows.last_mut()
                        .unwrap()
                        .insert(name.to_owned(), bits)
                        .is_none()
                );
            }
        }
        assert_eq!(rows.len(), 2);
        rows
    }
    fn f32_bits(values: &[f32], expected: &[u32]) {
        assert_eq!(values.len(), expected.len());
        assert!(
            values
                .iter()
                .map(|v| v.to_bits())
                .eq(expected.iter().copied())
        );
    }
    fn u16_bits(values: &[u16], expected: &[u32]) {
        assert_eq!(values.len(), expected.len());
        assert!(
            values
                .iter()
                .map(|&v| u32::from(v))
                .eq(expected.iter().copied())
        );
    }
    fn widened(values: &[u16], expected: &[u32]) {
        assert_eq!(values.len(), expected.len());
        assert!(
            values
                .iter()
                .map(|&v| half::f16::from_bits(v).to_f32().to_bits())
                .eq(expected.iter().copied())
        );
    }
    fn histories<R>(visit: &NativeScalarFirstLocalVisit<'_, R>) -> [Vec<u16>; 4] {
        let [k, v] = visit.core.precache.history_bf16_bits();
        [
            k.to_vec(),
            v.to_vec(),
            visit.core.tail.history_bf16_bits().to_vec(),
            visit.core.mlp.history_bf16_bits().to_vec(),
        ]
    }

    #[test]
    #[ignore = "requires independent tagged composed SQ10 layer-zero fixture"]
    fn first_local_visit_matches_tagged_composition_and_rolls_back_all_drafts() {
        let metadata = std::env::var("INKLING_NATIVE_METADATA").unwrap();
        let root = std::env::var("INKLING_NATIVE_FIRST_LOCAL_VISIT").unwrap();
        let meta = Path::new(&metadata).join("sq10");
        let root = Path::new(&root);
        for (name, digest) in [
            (
                "static-report.json",
                "f6217af57410170c6e7e3928061136d1ebecc348ea1665acc10561c1b7b887ca",
            ),
            (
                "expert-report.json",
                "b7344434334af8d0d3919e26a24494e69b4ce2f305cfd945ffaac9abc7272898",
            ),
            (
                "precache.tsv",
                "0eb746ebcf8cc8097d97de209a073f8efc2331fd978fe745bb131d9c55156c1d",
            ),
            (
                "attention-to-depth.tsv",
                "54376a9a93c1efe8ad4950f032408281c13cb161ccbef635f66cb6e9c38fe812",
            ),
            (
                "final.tsv",
                "1dcff08d50b6b7dc426e2ab424b0874e9239ce8757be38ec3b33b6abd9f60d2c",
            ),
        ] {
            let bytes = fs::read(root.join(name)).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(bytes)), digest, "{name}");
        }
        let hdr = json(&meta.join("header.json"));
        let reports = json(&root.join("static-report.json"));
        let expert_report = json(&root.join("expert-report.json"));
        assert_eq!(reports["pack"], "sq10");
        assert_eq!(expert_report["pack"], "sq10");
        let fixture = frames(&root.join("attention-to-depth.tsv"), "position");
        let precursor = frames(&root.join("precache.tsv"), "pos");
        let final_frames = frames(&root.join("final.tsv"), "position");
        let offset = |i: usize| hdr["sections"][i]["offset"].as_u64().unwrap();
        let mut src = Ranges {
            size: hdr["size"].as_u64().unwrap(),
            at: 0,
            requested: vec![],
            head: None,
            fail_once_at: None,
            prior_matching_reads: 0,
            files: BTreeMap::new(),
            parts: BTreeMap::from([
                (0, fs::read(meta.join("header.bin")).unwrap()),
                (offset(0), fs::read(meta.join("section0.bin")).unwrap()),
                (offset(3), fs::read(meta.join("section3.bin")).unwrap()),
            ]),
        };
        let mut static_map = BTreeMap::new();
        let mut experts = BTreeMap::new();
        for (report, key) in [
            (&reports, "static_spans"),
            (&expert_report, "expert_bodies"),
        ] {
            for row in report[key].as_array().unwrap() {
                let (at, len) = span(row);
                let data = fs::read(root.join("ranges").join(format!("{at}.bin"))).unwrap();
                assert_eq!(data.len(), len);
                assert_eq!(
                    format!("{:x}", Sha256::digest(&data)),
                    row["sha256"].as_str().unwrap()
                );
                assert!(src.parts.insert(at, data).is_none());
                if let Some(name) = row["name"].as_str() {
                    assert!(static_map.insert(name, (at, len)).is_none());
                } else {
                    assert!(
                        experts
                            .insert(row["id"].as_u64().unwrap(), (at, len))
                            .is_none()
                    );
                }
            }
        }
        assert_eq!((static_map.len(), experts.len()), (19, 15));
        let layer = |name: &str| static_map[format!("model.llm.layers.0.{name}").as_str()];
        let initialize = [
            "attn.k_sconv.weight",
            "attn.v_sconv.weight",
            "attn.q_l2_clip.scale",
            "attn.rel_l2_clip.scale",
            "attn.rel_logits_proj.proj",
            "attn_sconv.weight",
            "mlp_norm.weight",
            "mlp_sconv.weight",
        ]
        .map(layer);
        let visits = |p: usize| {
            let mut plan = [
                "attn_norm.weight",
                "attn.wq_du.weight",
                "attn.wk_dv.weight",
                "attn.wv_dv.weight",
                "attn.wr_du.weight",
                "attn.attn_sink_proj.weight",
                "attn.gate_attn.weight",
                "attn.wo_ud.weight",
            ]
            .map(layer)
            .to_vec();
            plan.push(static_map["model.llm.attn_res.mlp_queries.0"]);
            plan.extend(["mlp.gate.weight", "mlp.gate.bias"].map(layer));
            plan.extend(
                expert_report["selected_by_position"][p]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| experts[&v.as_u64().unwrap()]),
            );
            assert_eq!(plan.len(), 19);
            plan
        };
        let [first_reads, second_reads] = [visits(0), visits(1)];
        let mut reader = NativeTensorReader::open(src).unwrap();
        let mut visit = reader
            .start_native_scalar_first_local_visit(2, 256 * 1024)
            .unwrap();
        assert!(visit.prepare(&[0.0]).is_err());
        for p in 0..2 {
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            let oracle = &fixture[p];
            let final_row = &final_frames[p];
            if p == 1 {
                let before = histories(&visit);
                let (k, v) = visit.core.cache.stored_bits(0).unwrap();
                let old = (k.to_vec(), v.to_vec());
                visit.reader.source.fail_once_at = Some(second_reads.last().unwrap().0);
                let err = visit.prepare(&input).err().unwrap();
                assert!(
                    err.to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(visit.next_position(), 1);
                assert_eq!(histories(&visit), before);
                assert_eq!(
                    visit.core.cache.stored_bits(0).unwrap(),
                    (old.0.as_slice(), old.1.as_slice())
                );
                assert!(visit.core.cache.stored_bits(1).is_err());
                {
                    let abandoned = visit.prepare(&input).unwrap();
                    assert_eq!(abandoned.position(), 1);
                    f32_bits(abandoned.current(), &final_row["output"]);
                }
                assert_eq!(visit.next_position(), 1);
                assert_eq!(histories(&visit), before);
                assert_eq!(
                    visit.core.cache.stored_bits(0).unwrap(),
                    (old.0.as_slice(), old.1.as_slice())
                );
                assert!(visit.core.cache.stored_bits(1).is_err());
            }
            let prepared = visit.prepare(&input).unwrap();
            assert_eq!(prepared.position(), p as u32);
            let (k, v) = prepared.0.cache.stored_bits(p as u32).unwrap();
            widened(k, &oracle["k_load"]);
            widened(v, &oracle["v_load"]);
            f32_bits(
                &prepared.0.tail.output().output_projection,
                &oracle["output_projection"],
            );
            f32_bits(&prepared.0.tail.output().current, &oracle["mlp_residual"]);
            let mlp = prepared.0.mlp.output();
            f32_bits(&mlp.normalized, &final_row["normalized"]);
            f32_bits(&mlp.routed.logits, &final_row["logits"]);
            assert_eq!(mlp.routed.selected.len() * 2, final_row["selected"].len());
            assert!(
                mlp.routed
                    .selected
                    .iter()
                    .flat_map(|&(id, w)| [u32::from(id), w.to_bits()])
                    .eq(final_row["selected"].iter().copied())
            );
            f32_bits(&mlp.routed.values, &final_row["reduced"]);
            f32_bits(&mlp.convolved, &final_row["convolved"]);
            let accepted = prepared.commit();
            assert_eq!(accepted.position, p as u32);
            f32_bits(&accepted.saved_residual, &oracle["saved"]);
            f32_bits(&accepted.current, &final_row["output"]);
            assert_eq!(visit.next_position(), p as u32 + 1);
            let [kh, vh, oh, mh] = histories(&visit);
            u16_bits(&kh, &precursor[p]["kh"]);
            u16_bits(&vh, &precursor[p]["vh"]);
            u16_bits(&oh, &oracle["tail_history"]);
            u16_bits(&mh, &final_row["history"]);
        }
        assert!(visit.prepare(&[0.0; 2304]).is_err());
        let expected = initialize
            .into_iter()
            .chain(first_reads)
            .chain(
                second_reads
                    .iter()
                    .copied()
                    .cycle()
                    .take(3 * second_reads.len()),
            )
            .collect::<Vec<_>>();
        assert_eq!(&reader.into_inner().requested[3..], expected);
    }

    struct PrefixFixture {
        initial: Vec<Range>,
        reads: [Vec<Range>; 2],
        phases: [Vec<Phases>; 3],
    }

    fn append_prefix_fixture(root: &Path, layer: usize, source: &mut Ranges) -> PrefixFixture {
        let expected = [
            [
                "f6217af57410170c6e7e3928061136d1ebecc348ea1665acc10561c1b7b887ca",
                "b7344434334af8d0d3919e26a24494e69b4ce2f305cfd945ffaac9abc7272898",
                "0eb746ebcf8cc8097d97de209a073f8efc2331fd978fe745bb131d9c55156c1d",
                "54376a9a93c1efe8ad4950f032408281c13cb161ccbef635f66cb6e9c38fe812",
                "1dcff08d50b6b7dc426e2ab424b0874e9239ce8757be38ec3b33b6abd9f60d2c",
            ],
            [
                "10c1622829241046cbf9ff9ab9ffc888c5db3d81755a7ce74ea0b0dc0d87265d",
                "e6760d594b7f1c8ae23c67e8546133e06e43588b4b19c788e8ab877d398b7eff",
                "e373d4a2c8eafedabfeae5bc254399e31fadf00db3a6b78b72f2467f33184a47",
                "2b10d6024535189e5784bc757d5d236d055820394d6a382b8a1fc19bfae5de80",
                "9bc96dd2e8a5a789526e22bdfb126e90c34290b6bf2d8a666a5728658ce8016b",
            ],
            [
                "39ffd0ae561e4b82a78ac16766a639d29e6532f9f598b2ddbb94b42fc27c2d79",
                "2efb0e92e4c77f00c52adfbbd8a117686b7b25846461541016e2b1167ca6c338",
                "dc0aae85f7ea087e5c8de6ab6ce076eeba98c6719692a719a5f569d3cf42ad3c",
                "661174f6e3861600077db0a97538d4f4aab9c0976f3b919fa7ee4604201029e4",
                "6ad1de198492b3ba1844c94ec4e088b3b2834643cb9ebbfe240c39a549f10a79",
            ],
            [
                "0890b39e184eb012c66960046081cac9830fe0db87aa8282024c43b31d6386bb",
                "bbaf7c604a1fa9cfa432c5bab2a0e9feda15eefc05dd561a06d7b8cf6a0584c5",
                "4b86face6114249b157f4fc2827e51ab2f7b79350c77f2dae1de7681e2dacd35",
                "d6ff72bc96c4dfaa7dfa9686cf89f802ac120d573d709841b4fbbc08cd4c1792",
                "24d98614af80c403bd739287a4f71df77b0135c670aa9549498ee47e18ac82fc",
            ],
            [
                "7a518e59d0a20523af840c7f534db4196a9ea09b9e6afbd9b2bd032b5a1cf4c9",
                "ae71806f25f1f7c181d56b46d85a48616dd00e3fc3c73f8cf12b2dca6238d47f",
                "c761a1c60a53560a6d01483a1e3ac9faf1c1eb2529efd6c14abacabaff90507d",
                "e6129d9e1f8938dcb4101d32eeaf916876c908b1a4fb8f4fd872f0d65e834002",
                "dd951ea7e1d575cd9eb563d4be50fc4e25b1e01d0544c7346ca7a65800b7c0bc",
            ],
            [
                "bf2d20cde489a3fe30610eb07ebfc24d922e4ec0b5e6e652fa32b290b0934bf3",
                "9e07ab85a6ca5ad921ea7f77d5624ff65e70ab48692392ff6441ffea6b1fc8e2",
                "b5a5ab887ee065f52136006064d4252cf2d4cfb19cadd4a258f6516bd7e6b1f7",
                "7297eaf0fe59827c9706b36bccac961a841ca6f5d3c687b187fe7c9528ca88bd",
                "75cfd5d51ca6a823288a09d9f47c58f794e3f946d128ad8edace38fb607eaad3",
            ],
            [
                "ffe174d1e7378c9b1ca60f1900178bde8086fee9981ef3a78fd68d8926f0c8bb",
                "f4ad919cbca18ee8b8a3caaa660d6a9f236caee0476988ac511f3bdf3702ff43",
                "9f038740eaef492162af1160fb3b34a02857ab00641cc86311a63b48152711bd",
                "79a32f6c3c6d1a69083c11d913e97cf7108deede2d2992797d295345f9b9147d",
                "10d6a9cd463f0f3866d3a494d27464e7c6e732ef918902c990ae3ac8ee2fc5af",
            ],
            [
                "4ef5e86690f3e80ecea0072ecefbd4eeaff92510441210d929ef37527fce9f4d",
                "e394129ec99a370aece953c5770eb403604313f07e74612d147647b77cccbdc4",
                "15dbc13c0698c093b2436de78ee18fce6f3fda8bc011f4465b7694d2318c22bc",
                "40f230b98b8f20c380c1a60fab15d1b697de0527d3923058e020a83c7d60b2e3",
                "5c057196b9e22739aaa6c959816990b18f14283fc920d8258dc619deb602be97",
            ],
            [
                "38f59adbb430026f0dcd16e2340f8a1ef882ba60c3712272a281367c3480d317",
                "a969e130f8f40c4a25d8f795e667e0a72fd2251fa3770010733a19eeb0e8bca8",
                "ef4f5eab2cbcb43935703078fe3a97f687fea0ff5f08d507d56ac87892ad50fc",
                "ba1b1a21f9a062c9af2253a6d6b4d9bf04ed6211a8ca4892f9cca67147737836",
                "c5c388e20342215d27379e3c4c25ab80544ff5ccb3fb08d3aad532f585408056",
            ],
            [
                "007a3c194e206b720acf55fa5725b61fd9dda99652e0764e6c69118dbd0d8f91",
                "6e9adc6cea993031faca6cf689e033fa4409cc44d8d619e8e9c9293630cfa8e7",
                "56b713515ed7ccbf4d71cded07a95ff54094539a150756746067488b0755b0cd",
                "b6fe99ee80052fb6fc2326af86911c6cdb75ef45d45ab66a6a15d68618da7064",
                "a20c88309801e4df40a802c9807548db63d27711eeb18e0a7606b35d175012e2",
            ],
            [
                "b3f680b39fd2652917e1367a9f849013042d72573445a3a9cef9c79407ae5fca",
                "02dabe3693ff10317e87f99afc6c63e0458595d7aaebd6326e67099e58938321",
                "28d13d9c8f9afb63889021c3c314b149c234921ee40b537076a0f7cf33f52fbd",
                "a751d30323a3d2229352cfa4bfb94a457b519fb9a5a3f0789b042449a2d8ac9d",
                "74312de3bf3dfe9a1b98bd93bcea04c4302375e001532a0cc3cfb670ee8edd25",
            ],
            [
                "5787d30866c876f430680cb736cd8ad0c9f4173233faf7710d60b2f1c2f8e384",
                "df3a7977c066dd51fa84f3c034f63f6ee0fda7b0c4ec837b5c1c8275f32ce81e",
                "081ffb075294cfa16339c485d6c410d84772ec5bef6b26a64c9ffedc2d3dd442",
                "328f8374a0d309414cefa48a8f258d59dcf6d68264679c23d432d5c288b1d489",
                "6fe5d80f639403e28b84da89ac9e65955969222a294608f24e9b1d3022141851",
            ],
            [
                "398ef6e0b9a20f0baf29523d736e7160bf1d56b2a5a75cd3fde6539c1acbff13",
                "b98784967951ea817353166f43f6b9954be1d4a5accaa2a40a1afc52b6d7f0f9",
                "71216c68ccd9571e44ae2946c901dc5b114dfc4bdf25c62fdf92adc360df9ce3",
                "93f94c47ae4ddb778217477963b8f2d0326f9f881b5a8eed1db3d57ce6cf3abe",
                "bd4371e123e32ee374724420eb3a8b8fdce25fa40eb01d027582d1f6ea42f630",
            ],
            [
                "78b4000b32b2e90416182668cb3eb7bd3f0d4c10a9d411633b7bc05981037b2c",
                "cd42e90b886a8994d1d308aae2741f900524f6f42b204ae2015ee6cc1b70bbc8",
                "7bcd09fe2e9d7bef4aa5bd1c107fdbb0911f3d4551d4d8d3ea76ffeeb58009d0",
                "ac56d63d69fc4418ec67fcf49c202ceec150bfd629ff573e906ea00577f6bc1c",
                "ea9adba6a313e1bc17e60caa14a3e2c26e760bc2fe4acc7cde40b8e9007ef647",
            ],
            [
                "89345db0098648becefe5975043ef746a7f7280b6ad15114db8817d3bf90bf6b",
                "64ce106c77c62e106efebfb7afbd7cab4593fa614b811593b81a6a218ae1dfba",
                "799a35d2e017a0919f9943d450d7a2aec59a49353ff7883417eb05323d97c04c",
                "3e22f7cee68ce4ca68ef3473812bbc9adedf990fbd2909f1d93885da96368fd6",
                "8b707c0c16e0b884da7a5e0bd14348d3372744976eec3ec96084d28a94e6df14",
            ],
            [
                "633a1f15067ee1c48b2f7fd103293576e51a79cf3081986e637ee7eae9eae73f",
                "e32b96a7e1284fe6b6d95015b141c8da45152739afdca97d685b1045fca80f71",
                "4060f80e501e930cc4fda0a5c4349d6ff372ac00d1d477c35211c83bc7ddf87f",
                "e79d09e63cf646602208c7f4973e0e235a914b54194354ca4652ec905b53be70",
                "585c0c6155d7350c37648b744f8dbd342d9b2e15254ad53d9de53eb08d7cc07c",
            ],
            [
                "fd56ad1f7a9eb2c1e450a77ea063c3880b89814d5bfc1bbe47f2200f7839583c",
                "36efaa7afd30fa27e2cb1dbf45c5e3c6cf3a7be3f9a9fd5ae0975da2fae38130",
                "28a2e4727f083eac53a087c2ca98d8ca441355663d63b2a4af93d7adc060804e",
                "ea1790746410192e9b16b611630a792a70bf100bdfa3caadd19b9313167f06da",
                "fbbf7a4f7ee553dbce937db4bef61647db8add4deeebc44a6a66f306f772ff18",
            ],
            [
                "4297948361a5dc27532e95a1fd55097ffb3955e7a0a3a83b7b78a7bb810b1a9d",
                "fa153a79a57e97d0892c0e0d2c09915928cdd8cbf93e0b852971b2b4a0989800",
                "cbe9860bd420c6935033432510ea0e136455dcb10ab9c9f2766bfb4f4504e818",
                "5975dfc7d09f0f4207e6e245ee1f4114f1e625b06209ed746c137233ffe273d3",
                "37eb5bac0559a35f74cc838ae38730ec2d8bbb6c833ae4325a9f1b5c402d54b5",
            ],
        ];
        append_prefix_fixture_checked(root, layer, source, expected[layer], false)
    }

    fn append_prefix_fixture_checked(
        root: &Path,
        layer: usize,
        source: &mut Ranges,
        pinned: [&str; 5],
        repeated: bool,
    ) -> PrefixFixture {
        for (name, digest) in [
            "static-report.json",
            "expert-report.json",
            "precache.tsv",
            "attention-to-depth.tsv",
            "final.tsv",
        ]
        .into_iter()
        .zip(pinned)
        {
            let bytes = fs::read(root.join(name)).unwrap();
            assert_eq!(
                format!("{:x}", Sha256::digest(bytes)),
                digest,
                "L{layer} {name}"
            );
        }
        let reports = json(&root.join("static-report.json"));
        let expert_report = json(&root.join("expert-report.json"));
        assert_eq!(reports["pack"], "sq10");
        assert_eq!(expert_report["pack"], "sq10");
        assert_eq!(reports["layer"], layer);
        assert_eq!(expert_report["layer"], layer);
        let mut static_map = BTreeMap::new();
        let mut experts = BTreeMap::new();
        for (report, key) in [
            (&reports, "static_spans"),
            (&expert_report, "expert_bodies"),
        ] {
            for row in report[key].as_array().unwrap() {
                let (at, len) = span(row);
                let path = root.join("ranges").join(format!("{at}.bin"));
                let data = fs::read(&path).unwrap();
                assert_eq!(data.len(), len);
                assert_eq!(
                    format!("{:x}", Sha256::digest(&data)),
                    row["sha256"].as_str().unwrap()
                );
                // Keep exact metadata in memory, but stream validated model spans
                // so opt-in prefix tests can run concurrently without cloning a
                // gigabyte-scale range set into every test's address space.
                assert!(!source.parts.contains_key(&at));
                if repeated {
                    if let Some((prior_path, prior_len)) = source.files.get(&at) {
                        assert_eq!(*prior_len, len);
                        assert_eq!(
                            Sha256::digest(fs::read(prior_path).unwrap()),
                            Sha256::digest(&data)
                        );
                    } else {
                        source.files.insert(at, (path, len));
                    }
                } else {
                    assert!(source.files.insert(at, (path, len)).is_none());
                }
                if let Some(name) = row["name"].as_str() {
                    assert!(static_map.insert(name, (at, len)).is_none());
                } else {
                    assert!(
                        experts
                            .insert(row["id"].as_u64().unwrap(), (at, len))
                            .is_none()
                    );
                }
            }
        }
        let global = (layer + 1).is_multiple_of(CORE_START);
        let tensor_count = 19 + usize::from(layer > 0) + 4 * usize::from(global);
        assert_eq!(static_map.len(), tensor_count + 14 * usize::from(repeated));
        let selected: std::collections::BTreeSet<_> = expert_report["selected_by_position"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|row| row.as_array().unwrap())
            .map(|id| id.as_u64().unwrap())
            .collect();
        assert_eq!(
            experts
                .keys()
                .copied()
                .collect::<std::collections::BTreeSet<_>>(),
            selected
        );
        let lookup = |name: &str| static_map[format!("model.llm.layers.{layer}.{name}").as_str()];
        let mut initial = [
            if global {
                "attn.k_sconv.static_w"
            } else {
                "attn.k_sconv.weight"
            },
            if global {
                "attn.v_sconv.static_w"
            } else {
                "attn.v_sconv.weight"
            },
            "attn.q_l2_clip.scale",
            "attn.rel_l2_clip.scale",
            "attn.rel_logits_proj.proj",
            "attn_sconv.weight",
            "mlp_norm.weight",
            "mlp_sconv.weight",
        ]
        .map(lookup)
        .to_vec();
        if repeated {
            for family in ["attn", "k", "v", "mlp"] {
                for matrix in ["down", "gain", "forget"] {
                    initial.push(lookup(&format!("controllers.{family}.{matrix}_weight")));
                }
            }
        }
        let reads = [0, 1].map(|p| {
            let mut plan = Vec::new();
            if repeated {
                plan.push(static_map["model.llm.middle_cycle_cross_pass_queries"]);
                plan.push(static_map["model.llm.middle_cycle_cross_pass_kv_queries"]);
            }
            if layer > 0 {
                plan.push(
                    static_map[format!("model.llm.attn_res.attn_queries.{}", layer - 1).as_str()],
                );
            }
            if global {
                plan.extend(
                    [
                        "q_input_norm.weight",
                        "k_input_norm.weight",
                        "v_input_norm.weight",
                    ]
                    .map(lookup),
                );
            } else {
                plan.push(lookup("attn_norm.weight"));
            }
            plan.extend(
                [
                    "attn.wq_du.weight",
                    "attn.wk_dv.weight",
                    "attn.wv_dv.weight",
                    "attn.wr_du.weight",
                    "attn.attn_sink_proj.weight",
                    "attn.gate_attn.weight",
                ]
                .map(lookup),
            );
            if global {
                plan.extend(["attn.k_sconv.weight_proj", "attn.v_sconv.weight_proj"].map(lookup));
            }
            plan.push(lookup("attn.wo_ud.weight"));
            plan.push(static_map[format!("model.llm.attn_res.mlp_queries.{layer}").as_str()]);
            plan.extend(["mlp.gate.weight", "mlp.gate.bias"].map(lookup));
            plan.extend(
                expert_report["selected_by_position"][p]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| experts[&v.as_u64().unwrap()]),
            );
            assert_eq!(plan.len(), tensor_count + 2 * usize::from(repeated));
            plan
        });
        let phases = [
            frames(&root.join("attention-to-depth.tsv"), "position"),
            frames(&root.join("precache.tsv"), "pos"),
            frames(&root.join("final.tsv"), "position"),
        ];
        PrefixFixture {
            initial,
            reads,
            phases,
        }
    }

    fn core_history(core: &VisitCore) -> [Vec<u16>; 4] {
        let [k, v] = core.precache.history_bf16_bits();
        [
            k.to_vec(),
            v.to_vec(),
            core.tail.history_bf16_bits().to_vec(),
            core.mlp.history_bf16_bits().to_vec(),
        ]
    }

    fn check_prefix_draft(draft: &VisitDraft<'_>, fixture: &PrefixFixture, p: usize) {
        assert_eq!(draft.cache.position(), p as u32);
        let (k, v) = draft.cache.stored_bits(p as u32).unwrap();
        let [attention, precache, mlp] = &fixture.phases;
        let phase = draft.precache.output();
        f32_bits(&phase.query, &precache[p]["q"]);
        f32_bits(&phase.relative, &precache[p]["r"]);
        f32_bits(&phase.key, &precache[p]["k"]);
        f32_bits(&phase.value, &precache[p]["v"]);
        widened(k, &attention[p]["k_load"]);
        widened(v, &attention[p]["v_load"]);
        f32_bits(
            &draft.tail.output().output_projection,
            &attention[p]["output_projection"],
        );
        f32_bits(&draft.tail.output().current, &attention[p]["mlp_residual"]);
        let produced = draft.mlp.output();
        f32_bits(&produced.normalized, &mlp[p]["normalized"]);
        f32_bits(&produced.routed.logits, &mlp[p]["logits"]);
        assert_eq!(produced.routed.selected.len() * 2, mlp[p]["selected"].len());
        assert!(
            produced
                .routed
                .selected
                .iter()
                .flat_map(|&(id, w)| [u32::from(id), w.to_bits()])
                .eq(mlp[p]["selected"].iter().copied())
        );
        f32_bits(&produced.routed.values, &mlp[p]["reduced"]);
        f32_bits(&produced.convolved, &mlp[p]["convolved"]);
        f32_bits(&produced.values, &mlp[p]["output"]);
    }

    fn check_prefix_history(core: &VisitCore, fixture: &PrefixFixture, p: usize) {
        let [attention, precache, mlp] = &fixture.phases;
        let (accepted_k, accepted_v) = core.cache.stored_bits(p as u32).unwrap();
        widened(accepted_k, &attention[p]["k_load"]);
        widened(accepted_v, &attention[p]["v_load"]);
        let [k, v, o, m] = core_history(core);
        u16_bits(&k, &precache[p]["kh"]);
        u16_bits(&v, &precache[p]["vh"]);
        u16_bits(&o, &attention[p]["tail_history"]);
        u16_bits(&m, &mlp[p]["history"]);
    }

    #[test]
    #[ignore = "requires independently stitched SQ10 local prefix positions and selected expert bodies"]
    fn two_local_prelude_visits_match_tagged_prefix_and_roll_back_together() {
        let meta = Path::new(&std::env::var("INKLING_NATIVE_METADATA").unwrap()).join("sq10");
        let l0 = std::env::var("INKLING_NATIVE_FIRST_LOCAL_VISIT").unwrap();
        let l1 = std::env::var("INKLING_NATIVE_SECOND_LOCAL_VISIT").unwrap();
        let hdr = json(&meta.join("header.json"));
        let offset = |i: usize| hdr["sections"][i]["offset"].as_u64().unwrap();
        let mut src = Ranges {
            size: hdr["size"].as_u64().unwrap(),
            at: 0,
            requested: vec![],
            head: None,
            fail_once_at: None,
            prior_matching_reads: 0,
            files: BTreeMap::new(),
            parts: BTreeMap::from([
                (0, fs::read(meta.join("header.bin")).unwrap()),
                (offset(0), fs::read(meta.join("section0.bin")).unwrap()),
                (offset(3), fs::read(meta.join("section3.bin")).unwrap()),
            ]),
        };
        let first = append_prefix_fixture(Path::new(&l0), 0, &mut src);
        let second = append_prefix_fixture(Path::new(&l1), 1, &mut src);
        let mut reader = NativeTensorReader::open(src).unwrap();
        let budget = 2 * 256 * 1024;
        assert!(
            reader
                .start_native_scalar_two_local_prelude(2, budget - 1)
                .err()
                .unwrap()
                .to_string()
                .contains("payload exceeds declared budget")
        );
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader
            .start_native_scalar_two_local_prelude(2, budget)
            .unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        for p in 0..2 {
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            if p == 1 {
                let old = [&prefix.first, &prefix.second].map(|core| {
                    let (k, v) = core.cache.stored_bits(0).unwrap();
                    (k.to_vec(), v.to_vec(), core_history(core))
                });
                let check_unchanged = |p: &NativeScalarTwoLocalPrelude<'_, Ranges>| {
                    assert_eq!(
                        (
                            p.first.cache.next_position(),
                            p.second.cache.next_position()
                        ),
                        (1, 1)
                    );
                    for (core, (k, v, history)) in [&p.first, &p.second].into_iter().zip(&old) {
                        assert_eq!(
                            core.cache.stored_bits(0).unwrap(),
                            (k.as_slice(), v.as_slice())
                        );
                        assert!(core.cache.stored_bits(1).is_err());
                        assert_eq!(core_history(core), *history);
                    }
                };
                prefix.reader.source.fail_once_at = Some(second.reads[1].last().unwrap().0);
                assert!(
                    prefix
                        .prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                check_unchanged(&prefix);
                {
                    let abandoned = prefix.prepare(&input).unwrap();
                    assert_eq!(abandoned.position(), 1);
                    check_prefix_draft(&abandoned.first, &first, p);
                    check_prefix_draft(&abandoned.second, &second, p);
                }
                check_unchanged(&prefix);
            }
            let prepared = prefix.prepare(&input).unwrap();
            check_prefix_draft(&prepared.first, &first, p);
            check_prefix_draft(&prepared.second, &second, p);
            assert!(prepared.second.tail.output().saved_residual.is_none());
            let output = prepared.commit();
            assert_eq!(output.position, p as u32);
            f32_bits(&output.saved_residual, &first.phases[0][p]["saved"]);
            f32_bits(&output.current, &second.phases[2][p]["output"]);
            assert_eq!(
                (
                    prefix.first.cache.next_position(),
                    prefix.second.cache.next_position()
                ),
                (p as u32 + 1, p as u32 + 1)
            );
            check_prefix_history(&prefix.first, &first, p);
            check_prefix_history(&prefix.second, &second, p);
        }
        assert!(prefix.prepare(&[0.0; 2304]).is_err());
        let mut expected = first.initial.clone();
        expected.extend(&second.initial);
        expected.extend(&first.reads[0]);
        expected.extend(&second.reads[0]);
        for _ in 0..3 {
            expected.extend(&first.reads[1]);
            expected.extend(&second.reads[1]);
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
    }

    #[test]
    #[ignore = "requires independently stitched SQ10 local prelude through physical layer four"]
    fn five_local_prelude_visits_match_tagged_prefix_and_roll_back_together() {
        let meta = Path::new(&std::env::var("INKLING_NATIVE_METADATA").unwrap()).join("sq10");
        let later = std::env::var("INKLING_NATIVE_LATER_LOCAL_VISITS").unwrap();
        let hdr = json(&meta.join("header.json"));
        let offset = |i: usize| hdr["sections"][i]["offset"].as_u64().unwrap();
        let mut source = Ranges {
            size: hdr["size"].as_u64().unwrap(),
            at: 0,
            requested: vec![],
            head: None,
            fail_once_at: None,
            prior_matching_reads: 0,
            files: BTreeMap::new(),
            parts: BTreeMap::from([
                (0, fs::read(meta.join("header.bin")).unwrap()),
                (offset(0), fs::read(meta.join("section0.bin")).unwrap()),
                (offset(3), fs::read(meta.join("section3.bin")).unwrap()),
            ]),
        };
        let mut fixtures = Vec::new();
        for (layer, var) in [
            "INKLING_NATIVE_FIRST_LOCAL_VISIT",
            "INKLING_NATIVE_SECOND_LOCAL_VISIT",
        ]
        .into_iter()
        .enumerate()
        {
            fixtures.push(append_prefix_fixture(
                Path::new(&std::env::var(var).unwrap()),
                layer,
                &mut source,
            ));
        }
        for layer in 2..5 {
            fixtures.push(append_prefix_fixture(
                &Path::new(&later).join(format!("L{layer}")),
                layer,
                &mut source,
            ));
        }
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 5 * 256 * 1024;
        assert!(reader.start_native_scalar_local_prelude(0, cap).is_err());
        assert!(
            reader
                .start_native_scalar_local_prelude(2, cap - 1)
                .is_err()
        );
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader.start_native_scalar_local_prelude(2, cap).unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        for p in 0..2 {
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            if p == 1 {
                let old = prefix
                    .visits
                    .iter()
                    .map(|visit| {
                        let (k, v) = visit.cache.stored_bits(0).unwrap();
                        (k.to_vec(), v.to_vec(), core_history(visit))
                    })
                    .collect::<Vec<_>>();
                let check_unchanged = |p: &NativeScalarLocalPrelude<'_, Ranges>| {
                    assert_eq!(p.visits.len(), old.len());
                    for (visit, (k, v, history)) in p.visits.iter().zip(&old) {
                        assert_eq!(visit.cache.next_position(), 1);
                        assert_eq!(
                            visit.cache.stored_bits(0).unwrap(),
                            (k.as_slice(), v.as_slice())
                        );
                        assert!(visit.cache.stored_bits(1).is_err());
                        assert_eq!(core_history(visit), *history);
                    }
                };
                prefix.reader.source.fail_once_at =
                    Some(fixtures.last().unwrap().reads[1].last().unwrap().0);
                assert!(
                    prefix
                        .prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                check_unchanged(&prefix);
                {
                    let dropped = prefix.prepare(&input).unwrap();
                    assert_eq!(dropped.position(), 1);
                    assert_eq!(dropped.0.visits.len(), fixtures.len());
                    for (draft, fixture) in dropped.0.visits.iter().zip(&fixtures) {
                        check_prefix_draft(draft, fixture, p);
                    }
                }
                check_unchanged(&prefix);
            }
            let prepared = prefix.prepare(&input).unwrap();
            assert_eq!(prepared.0.visits.len(), fixtures.len());
            for (layer, (draft, fixture)) in prepared.0.visits.iter().zip(&fixtures).enumerate() {
                assert_eq!(draft.tail.output().saved_residual.is_some(), layer == 0);
                check_prefix_draft(draft, fixture, p);
            }
            let output = prepared.commit();
            assert_eq!(output.position, p as u32);
            f32_bits(&output.saved_residual, &fixtures[0].phases[0][p]["saved"]);
            f32_bits(&output.current, &fixtures[4].phases[2][p]["output"]);
            for (visit, fixture) in prefix.visits.iter().zip(&fixtures) {
                assert_eq!(visit.cache.next_position(), p as u32 + 1);
                check_prefix_history(visit, fixture, p);
            }
        }
        assert!(prefix.prepare(&[0.0; 2304]).is_err());
        let mut expected = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect::<Vec<_>>();
        expected.extend(fixtures.iter().flat_map(|f| f.reads[0].iter().copied()));
        for _ in 0..3 {
            expected.extend(fixtures.iter().flat_map(|f| f.reads[1].iter().copied()));
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        assert_eq!(expected.len(), 436);
    }

    #[test]
    #[ignore = "requires independently stitched SQ10 mixed prelude through physical layer five"]
    fn mixed_prelude_visits_match_tagged_prefix_and_roll_back_together() {
        let (source, fixtures) = mixed_prefix_source(None);
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 6 * 256 * 1024;
        assert!(reader.start_native_scalar_mixed_prelude(0, cap).is_err());
        assert!(
            reader
                .start_native_scalar_mixed_prelude(2, cap - 1)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_mixed_prelude(65, 2 * cap - 1)
                .is_err()
        );
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader.start_native_scalar_mixed_prelude(2, cap).unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        for p in 0..2 {
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            let old = prefix
                .visits
                .iter()
                .map(|visit| {
                    let rows = (0..p as u32)
                        .map(|at| {
                            let (k, v) = visit.cache.stored_bits(at).unwrap();
                            (k.to_vec(), v.to_vec())
                        })
                        .collect::<Vec<_>>();
                    (rows, core_history(visit))
                })
                .collect::<Vec<_>>();
            let check_unchanged = |prefix: &NativeScalarMixedPrelude<'_, Ranges>| {
                assert_eq!(prefix.next_position(), p as u32);
                for (visit, (rows, history)) in prefix.visits.iter().zip(&old) {
                    assert_eq!(visit.cache.next_position(), p as u32);
                    assert_eq!(visit.cache.readable_positions(), 0..p as u32);
                    for (at, (k, v)) in rows.iter().enumerate() {
                        assert_eq!(
                            visit.cache.stored_bits(at as u32).unwrap(),
                            (k.as_slice(), v.as_slice())
                        );
                    }
                    assert!(visit.cache.stored_bits(p as u32).is_err());
                    assert_eq!(core_history(visit), *history);
                }
            };
            prefix.reader.source.fail_once_at = Some(fixtures[5].reads[p].last().unwrap().0);
            assert!(
                prefix
                    .prepare(&input)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("injected composed visit last expert failure")
            );
            check_unchanged(&prefix);
            for publish in [false, true] {
                let prepared = prefix.prepare(&input).unwrap();
                assert_eq!(prepared.position(), p as u32);
                f32_bits(prepared.current(), &fixtures[5].phases[2][p]["output"]);
                assert_eq!(prepared.0.visits.len(), fixtures.len());
                for (layer, (draft, fixture)) in prepared.0.visits.iter().zip(&fixtures).enumerate()
                {
                    assert_eq!(draft.tail.output().saved_residual.is_some(), layer == 0);
                    check_prefix_draft(draft, fixture, p);
                }
                if !publish {
                    drop(prepared);
                    check_unchanged(&prefix);
                    continue;
                }
                let output = prepared.commit();
                assert_eq!(output.position, p as u32);
                f32_bits(&output.saved_residual, &fixtures[0].phases[0][p]["saved"]);
                f32_bits(&output.current, &fixtures[5].phases[2][p]["output"]);
                for (visit, fixture) in prefix.visits.iter().zip(&fixtures) {
                    assert_eq!(visit.cache.next_position(), p as u32 + 1);
                    check_prefix_history(visit, fixture, p);
                }
            }
        }
        assert!(prefix.prepare(&[0.0; 2304]).is_err());
        let mut expected = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect::<Vec<_>>();
        for p in 0..2 {
            for _ in 0..3 {
                expected.extend(fixtures.iter().flat_map(|f| f.reads[p].iter().copied()));
            }
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        // Eight initialization reads per visit; 123 reads per step, three attempts per position.
        assert_eq!(expected.len(), 786);
    }

    fn mixed_prefix_source(
        extra: impl IntoIterator<Item = PathBuf>,
    ) -> (Ranges, Vec<PrefixFixture>) {
        let meta = Path::new(&std::env::var("INKLING_NATIVE_METADATA").unwrap()).join("sq10");
        let later = std::env::var("INKLING_NATIVE_LATER_LOCAL_VISITS").unwrap();
        let global = std::env::var("INKLING_NATIVE_FIRST_GLOBAL_VISIT").unwrap();
        let hdr = json(&meta.join("header.json"));
        let offset = |i: usize| hdr["sections"][i]["offset"].as_u64().unwrap();
        let mut source = Ranges {
            size: hdr["size"].as_u64().unwrap(),
            at: 0,
            requested: vec![],
            head: None,
            fail_once_at: None,
            prior_matching_reads: 0,
            files: BTreeMap::new(),
            parts: BTreeMap::from([
                (0, fs::read(meta.join("header.bin")).unwrap()),
                (offset(0), fs::read(meta.join("section0.bin")).unwrap()),
                (offset(3), fs::read(meta.join("section3.bin")).unwrap()),
            ]),
        };
        let mut roots = vec![
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_LOCAL_VISIT").unwrap()),
            PathBuf::from(std::env::var("INKLING_NATIVE_SECOND_LOCAL_VISIT").unwrap()),
            Path::new(&later).join("L2"),
            Path::new(&later).join("L3"),
            Path::new(&later).join("L4"),
            PathBuf::from(global),
        ];
        roots.extend(extra);
        let fixtures = roots
            .iter()
            .enumerate()
            .map(|(layer, root)| append_prefix_fixture(root, layer, &mut source))
            .collect();
        (source, fixtures)
    }

    #[test]
    #[ignore = "requires independently stitched SQ10 first core visit and six-visit prelude"]
    fn first_core_prefix_matches_tagged_two_block_boundary_and_rollback() {
        let l6 = std::env::var("INKLING_NATIVE_FIRST_CORE_VISIT").unwrap();
        let (source, fixtures) = mixed_prefix_source(Some(PathBuf::from(l6)));
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 7 * 256 * 1024;
        assert!(
            reader
                .start_native_scalar_first_core_prefix(0, cap)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_first_core_prefix(2, cap - 1)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_first_core_prefix(65, 2 * cap - 1)
                .is_err()
        );
        let profile = std::mem::replace(&mut reader.index.scalar_controller_profile, false);
        assert!(profile);
        assert!(
            reader
                .start_native_scalar_first_core_prefix(2, cap)
                .is_err()
        );
        reader.index.scalar_controller_profile = profile;
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader
            .start_native_scalar_first_core_prefix(2, cap)
            .unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        for p in 0..2 {
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            if p == 1 {
                let accepted = |prefix: &NativeScalarFirstCorePrefix<'_, Ranges>| {
                    assert_eq!(prefix.next_position(), 1);
                    prefix
                        .prelude
                        .iter()
                        .chain([&prefix.first_core])
                        .map(|core| {
                            assert_eq!(core.cache.next_position(), 1);
                            assert_eq!(core.cache.readable_positions(), 0..1);
                            assert!(core.cache.stored_bits(1).is_err());
                            let (k, v) = core.cache.stored_bits(0).unwrap();
                            (k.to_vec(), v.to_vec(), core_history(core))
                        })
                        .collect::<Vec<_>>()
                };
                let old = accepted(&prefix);
                prefix.reader.source.fail_once_at = Some(fixtures[6].reads[p].last().unwrap().0);
                assert!(
                    prefix
                        .prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(accepted(&prefix), old);
                let draft = prefix.prepare(&input).unwrap();
                check_prefix_draft(&draft.first_core, &fixtures[6], p);
                drop(draft);
                assert_eq!(accepted(&prefix), old);
            }
            let draft = prefix.prepare(&input).unwrap();
            assert_eq!(draft.position(), p as u32);
            assert_eq!(draft.prelude.visits.len(), 6);
            for (core, fixture) in draft
                .prelude
                .visits
                .iter()
                .chain([&draft.first_core])
                .zip(&fixtures)
            {
                check_prefix_draft(core, fixture, p);
            }
            let [l0, l6] = [
                draft.prelude.visits[0].tail.output(),
                draft.first_core.tail.output(),
            ];
            f32_bits(
                l0.saved_residual.as_deref().unwrap(),
                &fixtures[0].phases[0][p]["saved"],
            );
            f32_bits(
                l6.saved_residual.as_deref().unwrap(),
                &fixtures[6].phases[0][p]["new_saved"],
            );
            f32_bits(
                l6.saved_residual.as_deref().unwrap(),
                &fixtures[5].phases[2][p]["output"],
            );
            assert_eq!(l6.current, l6.convolved);
            f32_bits(draft.current(), &fixtures[6].phases[2][p]["output"]);
            let step = draft.commit();
            assert_eq!(step.position, p as u32);
            f32_bits(&step.saved_residuals[0], &fixtures[6].phases[0][p]["saved"]);
            f32_bits(
                &step.saved_residuals[1],
                &fixtures[6].phases[0][p]["new_saved"],
            );
            f32_bits(&step.current, &fixtures[6].phases[2][p]["output"]);
            for (core, fixture) in prefix
                .prelude
                .iter()
                .chain([&prefix.first_core])
                .zip(&fixtures)
            {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
        }
        assert!(prefix.prepare(&[0.0; 2304]).is_err());
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        expected.extend(fixtures.iter().flat_map(|f| f.reads[0].iter().copied()));
        for _ in 0..3 {
            expected.extend(fixtures.iter().flat_map(|f| f.reads[1].iter().copied()));
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        // Eight initialization reads per visit; 143 reads per step, four attempts.
        assert_eq!(expected.len(), 628);
    }

    #[test]
    #[ignore = "requires independent SQ10 tagged captures through global physical layer eleven"]
    fn first_core_block_prefix_matches_tagged_twelve_visit_rollback() {
        let l6 = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_VISIT").unwrap());
        let later =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_BLOCK_CONTINUATION").unwrap());
        let extra = std::iter::once(l6).chain((7..12).map(|layer| later.join(format!("L{layer}"))));
        let (source, fixtures) = mixed_prefix_source(extra);
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 12 * 256 * 1024;
        assert!(
            reader
                .start_native_scalar_first_core_block_prefix(0, cap)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_first_core_block_prefix(2, cap - 1)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_first_core_block_prefix(65, 2 * cap - 1)
                .is_err()
        );
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader
            .start_native_scalar_first_core_block_prefix(2, cap)
            .unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        for p in 0..2 {
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            if p == 1 {
                let accepted = |prefix: &NativeScalarFirstCoreBlockPrefix<'_, Ranges>| {
                    assert_eq!(prefix.next_position(), 1);
                    prefix
                        .first
                        .prelude
                        .iter()
                        .chain([&prefix.first.first_core])
                        .chain(&prefix.remaining)
                        .map(|core| {
                            assert_eq!(core.cache.next_position(), 1);
                            assert_eq!(core.cache.readable_positions(), 0..1);
                            assert!(core.cache.stored_bits(1).is_err());
                            let (k, v) = core.cache.stored_bits(0).unwrap();
                            (k.to_vec(), v.to_vec(), core_history(core))
                        })
                        .collect::<Vec<_>>()
                };
                let old = accepted(&prefix);
                prefix.first.reader.source.fail_once_at =
                    Some(fixtures[11].reads[p].last().unwrap().0);
                assert!(
                    prefix
                        .prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(accepted(&prefix), old);
                let draft = prefix.prepare(&input).unwrap();
                check_prefix_draft(draft.remaining.last().unwrap(), &fixtures[11], p);
                drop(draft);
                assert_eq!(accepted(&prefix), old);
            }
            let draft = prefix.prepare(&input).unwrap();
            assert_eq!(draft.position(), p as u32);
            f32_bits(draft.current(), &fixtures[11].phases[2][p]["output"]);
            let visits = draft
                .first
                .prelude
                .visits
                .iter()
                .chain([&draft.first.first_core])
                .chain(&draft.remaining);
            assert_eq!(
                draft.first.prelude.visits.len() + 1 + draft.remaining.len(),
                fixtures.len()
            );
            for (layer, (core, fixture)) in visits.zip(&fixtures).enumerate() {
                assert_eq!(
                    core.tail.output().saved_residual.is_some(),
                    matches!(layer, 0 | CORE_START)
                );
                check_prefix_draft(core, fixture, p);
            }
            let step = draft.commit();
            assert_eq!(step.position, p as u32);
            f32_bits(&step.current, &fixtures[11].phases[2][p]["output"]);
            for fixture in &fixtures[7..] {
                f32_bits(&step.saved_residuals[0], &fixture.phases[0][p]["saved"]);
                f32_bits(
                    &step.saved_residuals[1],
                    &fixture.phases[0][p]["core_saved"],
                );
            }
            for (core, fixture) in prefix
                .first
                .prelude
                .iter()
                .chain([&prefix.first.first_core])
                .chain(&prefix.remaining)
                .zip(&fixtures)
            {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
        }
        assert!(prefix.prepare(&[0.0; 2304]).is_err());
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        expected.extend(fixtures.iter().flat_map(|f| f.reads[0].iter().copied()));
        for _ in 0..3 {
            expected.extend(fixtures.iter().flat_map(|f| f.reads[1].iter().copied()));
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        // Eight initialization reads per visit; 247 reads per step, four attempts.
        assert_eq!(expected.len(), 1084);
    }

    #[test]
    #[ignore = "requires independent SQ10 tagged captures through the full first core pass"]
    fn first_core_pass_prefix_matches_tagged_eighteen_visit_rollback() {
        let l6 = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_VISIT").unwrap());
        let first =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_BLOCK_CONTINUATION").unwrap());
        let second =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION").unwrap());
        let extra = std::iter::once(l6)
            .chain((7..12).map(|layer| first.join(format!("L{layer}"))))
            .chain((12..18).map(|layer| second.join(format!("L{layer}"))));
        let (source, fixtures) = mixed_prefix_source(extra);
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 18 * 256 * 1024;
        assert!(
            reader
                .start_native_scalar_first_core_pass_prefix(0, cap)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_first_core_pass_prefix(2, cap - 1)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_first_core_pass_prefix(65, 2 * cap - 1)
                .is_err()
        );
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader
            .start_native_scalar_first_core_pass_prefix(2, cap)
            .unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        fn cores<'a>(
            prefix: &'a NativeScalarFirstCorePassPrefix<'_, Ranges>,
        ) -> impl Iterator<Item = &'a VisitCore> {
            prefix
                .first
                .first
                .prelude
                .iter()
                .chain([&prefix.first.first.first_core])
                .chain(&prefix.first.remaining)
                .chain(&prefix.second)
        }
        for p in 0..2 {
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            if p == 1 {
                let accepted = |prefix: &NativeScalarFirstCorePassPrefix<'_, Ranges>| {
                    assert_eq!(prefix.next_position(), 1);
                    cores(prefix)
                        .map(|core| {
                            assert_eq!(core.cache.next_position(), 1);
                            assert_eq!(core.cache.readable_positions(), 0..1);
                            assert!(core.cache.stored_bits(1).is_err());
                            let (k, v) = core.cache.stored_bits(0).unwrap();
                            (k.to_vec(), v.to_vec(), core_history(core))
                        })
                        .collect::<Vec<_>>()
                };
                let old = accepted(&prefix);
                prefix.first.first.reader.source.fail_once_at =
                    Some(fixtures[17].reads[p].last().unwrap().0);
                assert!(
                    prefix
                        .prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(accepted(&prefix), old);
                let draft = prefix.prepare(&input).unwrap();
                check_prefix_draft(draft.second.last().unwrap(), &fixtures[17], p);
                drop(draft);
                assert_eq!(accepted(&prefix), old);
            }
            let draft = prefix.prepare(&input).unwrap();
            assert_eq!(draft.position(), p as u32);
            f32_bits(draft.current(), &fixtures[17].phases[2][p]["output"]);
            let visits = draft
                .first
                .first
                .prelude
                .visits
                .iter()
                .chain([&draft.first.first.first_core])
                .chain(&draft.first.remaining)
                .chain(&draft.second);
            assert_eq!(
                draft.first.first.prelude.visits.len()
                    + 1
                    + draft.first.remaining.len()
                    + draft.second.len(),
                fixtures.len()
            );
            for (layer, (core, fixture)) in visits.zip(&fixtures).enumerate() {
                assert_eq!(
                    core.tail.output().saved_residual.is_some(),
                    layer.is_multiple_of(CORE_START)
                );
                check_prefix_draft(core, fixture, p);
            }
            let l12 = draft.second[0].tail.output();
            assert_eq!(l12.current, l12.convolved);
            f32_bits(
                l12.saved_residual.as_deref().unwrap(),
                &fixtures[11].phases[2][p]["output"],
            );
            let step = draft.commit();
            assert_eq!(step.position, p as u32);
            f32_bits(&step.current, &fixtures[17].phases[2][p]["output"]);
            for fixture in &fixtures[12..] {
                for (index, field) in ["saved", "core_saved", "late_saved"]
                    .into_iter()
                    .enumerate()
                {
                    f32_bits(&step.saved_residuals[index], &fixture.phases[0][p][field]);
                }
            }
            for (core, fixture) in cores(&prefix).zip(&fixtures) {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
        }
        assert!(prefix.prepare(&[0.0; 2304]).is_err());
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        expected.extend(fixtures.iter().flat_map(|f| f.reads[0].iter().copied()));
        for _ in 0..3 {
            expected.extend(fixtures.iter().flat_map(|f| f.reads[1].iter().copied()));
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        // Eight initialization reads per visit; 371 reads per step, four attempts.
        assert_eq!(expected.len(), 1628);
    }

    #[test]
    #[ignore = "requires independent SQ10 tagged repeated L6 using actual first-core pass bank"]
    fn first_repeated_native_l6_matches_tagged_conditioned_visit() {
        let meta = Path::new(&std::env::var("INKLING_NATIVE_METADATA").unwrap()).join("sq10");
        let r = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_REPEAT").unwrap());
        let l0 = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_LOCAL_VISIT").unwrap());
        let l5 = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_GLOBAL_VISIT").unwrap());
        let first =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION").unwrap());
        let hdr = json(&meta.join("header.json"));
        let offset = |i: usize| hdr["sections"][i]["offset"].as_u64().unwrap();
        let mut source = Ranges {
            size: hdr["size"].as_u64().unwrap(),
            at: 0,
            requested: vec![],
            head: None,
            fail_once_at: None,
            prior_matching_reads: 0,
            files: BTreeMap::new(),
            parts: BTreeMap::from([
                (0, fs::read(meta.join("header.bin")).unwrap()),
                (offset(0), fs::read(meta.join("section0.bin")).unwrap()),
                (offset(3), fs::read(meta.join("section3.bin")).unwrap()),
            ]),
        };
        let check = |path: &Path, digest: &str, marker: &str| {
            assert_eq!(
                format!("{:x}", Sha256::digest(fs::read(path).unwrap())),
                digest
            );
            frames(path, marker)
        };
        let l0 = check(
            &l0.join("attention-to-depth.tsv"),
            "54376a9a93c1efe8ad4950f032408281c13cb161ccbef635f66cb6e9c38fe812",
            "position",
        );
        let l5 = check(
            &l5.join("final.tsv"),
            "75cfd5d51ca6a823288a09d9f47c58f794e3f946d128ad8edace38fb607eaad3",
            "position",
        );
        let l12 = check(
            &first.join("L12/attention-to-depth.tsv"),
            "93f94c47ae4ddb778217477963b8f2d0326f9f881b5a8eed1db3d57ce6cf3abe",
            "position",
        );
        let l17 = check(
            &first.join("L17/final.tsv"),
            "37eb5bac0559a35f74cc838ae38730ec2d8bbb6c833ae4325a9f1b5c402d54b5",
            "position",
        );
        let messages = check(
            &r.join("projection.tsv"),
            "d205903e0e570c93f2807df9fe8adf196b8d20b697a5415f36db6b28d85fd415",
            "pattern",
        );
        let fixture = append_repeated_fixture(&r, &mut source);
        let vector = |row: &Phases, key: &str| {
            row[key]
                .iter()
                .map(|&v| f32::from_bits(v))
                .collect::<Vec<_>>()
        };
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 256 * 1024;
        assert!(
            reader
                .start_native_scalar_first_repeated_visit(2, cap - 1)
                .is_err()
        );
        assert_eq!(reader.source.requested.len(), 3);
        let mut repeat = reader
            .start_native_scalar_first_repeated_visit(2, cap)
            .unwrap();
        let mut expected = fixture.initial.clone();
        for p in 0..2 {
            let reset = vector(&l5[p], "output");
            let retained = vector(&l0[p], "saved");
            let bank = vector(&l12[p], "late_saved");
            let prior = vector(&l17[p], "output");
            let input = NativeScalarFirstRepeatInputs {
                reset_current: &reset,
                retained_prelude: &retained,
                prior_interior_block: &bank,
                prior_final_current: &prior,
            };
            assert!(
                repeat
                    .prepare(NativeScalarFirstRepeatInputs {
                        reset_current: &[],
                        ..input
                    })
                    .is_err()
            );
            assert!(
                repeat
                    .prepare(NativeScalarFirstRepeatInputs {
                        prior_interior_block: &[],
                        ..input
                    })
                    .is_err()
            );
            let comparison = repeat
                .reader
                .native_scalar_core_messages(CORE_START, &bank, &prior)
                .unwrap();
            expected.extend(&fixture.reads[p][..2]);
            let ordered = [
                comparison.attention,
                comparison.key,
                comparison.value,
                comparison.mlp,
            ]
            .concat();
            f32_bits(&ordered, &messages[p]["messages"]);
            if p == 1 {
                let accepted = |repeat: &NativeScalarFirstRepeatedVisit<'_, Ranges>| {
                    assert_eq!(repeat.next_position(), 1);
                    assert_eq!(repeat.core.cache.readable_positions(), 0..1);
                    let (k, v) = repeat.core.cache.stored_bits(0).unwrap();
                    assert!(repeat.core.cache.stored_bits(1).is_err());
                    (k.to_vec(), v.to_vec(), core_history(&repeat.core))
                };
                let old = accepted(&repeat);
                repeat.reader.source.fail_once_at = Some(fixture.reads[p].last().unwrap().0);
                assert!(
                    repeat
                        .prepare(input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(accepted(&repeat), old);
                let draft = repeat.prepare(input).unwrap();
                check_prefix_draft(&draft.0, &fixture, p);
                drop(draft);
                assert_eq!(accepted(&repeat), old);
                expected.extend(&fixture.reads[p]);
                expected.extend(&fixture.reads[p]);
            }
            let draft = repeat.prepare(input).unwrap();
            assert_eq!(draft.position(), p as u32);
            check_prefix_draft(&draft.0, &fixture, p);
            f32_bits(draft.current(), &fixture.phases[2][p]["output"]);
            let step = draft.commit();
            assert_eq!(step.position, p as u32);
            f32_bits(&step.saved_residual, &fixture.phases[0][p]["new_saved"]);
            f32_bits(&step.saved_residual, &l5[p]["output"]);
            f32_bits(&step.current, &fixture.phases[2][p]["output"]);
            assert_eq!(repeat.next_position(), p as u32 + 1);
            check_prefix_history(&repeat.core, &fixture, p);
            expected.extend(&fixture.reads[p]);
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        assert_eq!(expected.len(), 112);
    }

    fn append_repeated_fixture(root: &Path, source: &mut Ranges) -> PrefixFixture {
        append_prefix_fixture_checked(
            root,
            6,
            source,
            [
                "08fb3fe07ab2de4b4180181ff3041990fb4495a7c9b4a2d8b000694a341b25c3",
                "e91dd42abd22b99b45a2d6cba6413c565e5c54906a3dd806b7f9f5cb457ee856",
                "d2b96a9936ec970113a34e575896d4a20f259d656a672639fb5a877061a7f424",
                "364c8ed0f01efd806d06f0141d6ef01088662eb3a5ea7a25050f3abee858237f",
                "6bec5b94edd40f771e3fccec1a56199efa93085b6573b53a2dba7b50dbca7974",
            ],
            true,
        )
    }

    #[test]
    #[ignore = "requires exact SQ10 prelude, pass zero and first repeated L6 captures"]
    fn first_repeat_prefix_matches_tagged_nineteen_visit_rollback() {
        let l6 = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_VISIT").unwrap());
        let first =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_BLOCK_CONTINUATION").unwrap());
        let second =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION").unwrap());
        let repeated = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_REPEAT").unwrap());
        let extra = std::iter::once(l6)
            .chain((7..12).map(|layer| first.join(format!("L{layer}"))))
            .chain((12..18).map(|layer| second.join(format!("L{layer}"))));
        let (mut source, mut fixtures) = mixed_prefix_source(extra);
        let repeat_fixture = append_repeated_fixture(&repeated, &mut source);
        fixtures.push(repeat_fixture);
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 19 * 256 * 1024;
        assert!(
            reader
                .start_native_scalar_first_repeat_prefix(0, cap)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_first_repeat_prefix(2, cap - 1)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_first_repeat_prefix(65, 2 * cap - 1)
                .is_err()
        );
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader
            .start_native_scalar_first_repeat_prefix(2, cap)
            .unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        fn cores<'a>(
            prefix: &'a NativeScalarFirstRepeatPrefix<'_, Ranges>,
        ) -> impl Iterator<Item = &'a VisitCore> {
            let pass = &prefix.first;
            pass.first
                .first
                .prelude
                .iter()
                .chain([&pass.first.first.first_core])
                .chain(&pass.first.remaining)
                .chain(&pass.second)
                .chain([&prefix.repeated])
        }
        for p in 0..2 {
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            if p == 1 {
                let accepted = |prefix: &NativeScalarFirstRepeatPrefix<'_, Ranges>| {
                    assert_eq!(prefix.next_position(), 1);
                    cores(prefix)
                        .map(|core| {
                            assert_eq!(core.cache.next_position(), 1);
                            assert_eq!(core.cache.readable_positions(), 0..1);
                            assert!(core.cache.stored_bits(1).is_err());
                            let (k, v) = core.cache.stored_bits(0).unwrap();
                            (k.to_vec(), v.to_vec(), core_history(core))
                        })
                        .collect::<Vec<_>>()
                };
                let old = accepted(&prefix);
                let final_expert = *fixtures[18].reads[p].last().unwrap();
                // The same expert is selected at physical L6 before and after
                // reset; arm the fault for its second read, never the first.
                assert_eq!(
                    fixtures[..18]
                        .iter()
                        .flat_map(|f| &f.reads[p])
                        .filter(|&&x| x == final_expert)
                        .count(),
                    1
                );
                let source = &mut prefix.first.first.first.reader.source;
                source.fail_once_at = Some(final_expert.0);
                source.prior_matching_reads = 1;
                assert!(
                    prefix
                        .prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(accepted(&prefix), old);
                let draft = prefix.prepare(&input).unwrap();
                check_prefix_draft(&draft.repeated.0, &fixtures[18], p);
                drop(draft);
                assert_eq!(accepted(&prefix), old);
            }
            let draft = prefix.prepare(&input).unwrap();
            assert_eq!(draft.position(), p as u32);
            f32_bits(draft.current(), &fixtures[18].phases[2][p]["output"]);
            let pass = &draft.first;
            let visits = pass
                .first
                .first
                .prelude
                .visits
                .iter()
                .chain([&pass.first.first.first_core])
                .chain(&pass.first.remaining)
                .chain(&pass.second)
                .chain([&draft.repeated.0]);
            assert_eq!(
                pass.first.first.prelude.visits.len()
                    + 2
                    + pass.first.remaining.len()
                    + pass.second.len(),
                fixtures.len()
            );
            for (layer, (core, fixture)) in visits.zip(&fixtures).enumerate() {
                assert_eq!(
                    core.tail.output().saved_residual.is_some(),
                    layer.is_multiple_of(CORE_START)
                );
                check_prefix_draft(core, fixture, p);
            }
            let step = draft.commit();
            assert_eq!(step.position, p as u32);
            f32_bits(&step.current, &fixtures[18].phases[2][p]["output"]);
            f32_bits(
                &step.saved_residuals[0],
                &fixtures[18].phases[0][p]["saved"],
            );
            f32_bits(
                &step.saved_residuals[1],
                &fixtures[18].phases[0][p]["new_saved"],
            );
            f32_bits(
                &step.saved_residuals[1],
                &fixtures[5].phases[2][p]["output"],
            );
            assert_ne!(
                prefix.repeated.cache.stored_bits(p as u32).unwrap(),
                prefix
                    .first
                    .first
                    .first
                    .first_core
                    .cache
                    .stored_bits(p as u32)
                    .unwrap()
            );
            for (core, fixture) in cores(&prefix).zip(&fixtures) {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
        }
        assert!(prefix.prepare(&[0.0; 2304]).is_err());
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        expected.extend(fixtures.iter().flat_map(|f| f.reads[0].iter().copied()));
        for _ in 0..3 {
            expected.extend(fixtures.iter().flat_map(|f| f.reads[1].iter().copied()));
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        assert_eq!(expected.len(), 1736);
    }
    #[test]
    #[ignore = "requires exact SQ10 prelude, pass zero and first repeated block captures"]
    fn first_repeat_block_matches_tagged_twenty_four_visit_late_error() {
        check_first_repeat_block(true);
    }

    #[test]
    #[ignore = "requires exact SQ10 prelude, pass zero and first repeated block captures"]
    fn first_repeat_block_matches_tagged_twenty_four_visit_dropped_first_page() {
        check_first_repeat_block(false);
    }

    const FIRST_PINNED: [[&str; 5]; 5] = [
        [
            "5719060b1690f1b833a4dab5348b72c06ea22388951a96b89499d76f78dd6b53",
            "2aa6b40079486ac387fa6366f8503e62e4e14a0cd103d7c168e970fb508e2d7f",
            "63334f936b22a9ce94a5e91240f3bd419968e0e029ece88fa3a5499e4015fffa",
            "1ce9391459ccdc6c43d5ae490e9cb449e30d14ebfea8ab9eeff45b89f0b3a719",
            "067aea19e128da8d52fa77dbfbb39e51107bda36028ef3fca46a476e8771c51c",
        ],
        [
            "60183fe73e47f2621fdf8e6f76d104743729854d2bccdb66b05fb7fb52ff2126",
            "e8b01bbfbdba59019cf9ce29588e62f8d94dbf656e56f4e77cea5cc5c9ec9103",
            "cb109c11713fcbddb88822b1bdf4bd3b988c588755b36dcec2b09a06b1de1ab6",
            "76710d057b26ee10a40924f277fe92e6571bfc180d0c474a29fd2d838f3966ac",
            "a6ba57690d4527db384e42817d6e3bad18b6f2325e5be2388b52b35b2fe11bee",
        ],
        [
            "138151fff0f78113ebe02c30d25abd90c87476627907675a79468e0c20b2bcdf",
            "065c1f632795be2bdb5c5910655ff578f5a8ebf3f3119214ac9258cca790a75b",
            "f2a12ee1ca0147718602065e5a3ea925ebfef25f3a04e976d0471afd9639bee4",
            "d30f0aba666868074aa5e903273741697e3b13ddb95874bcf8697fe018b36375",
            "fde6fc0060c0c482acd4ec17e6ae6874eff00416114bdb1ade268f28962499cd",
        ],
        [
            "a2c96e07b051448e763fad9f777339c6058d206b10f968e622b0b753792d3461",
            "35d09f737367d0acb418ab790c1d7354437e2618df22daccd7cb9b652d1e56f8",
            "df7b83afa29e4c850977268b48b6365c3d598c1246e47a10371b06a6153bf802",
            "e3322019b32b943107e88949607e91ce32338717eaa5fe613f0211184ac6f67b",
            "93268531898ff1f9e862050ae3198d02fa332c086e940b75e5cdaff8529cd8cc",
        ],
        [
            "17db98fbce581c388aa3c76099f221031d8f298e97a25c241660d4c9a53c3dc6",
            "9cdb8e684fed1f22e5dfb56af568cfa9ad52ed5efab819d52252bafcd9b58f19",
            "9cb398be35ef1e39a12ab11fa11657243975b15674dd9f2815e6da7b1bc3de9c",
            "4a7a7a6b02b2f897cf73728baf6aeea548000a9501f85dbf76f8ed0931dc7fb2",
            "45458ebaa2df96501858fa7830f4a1cdcb4fe0ca102061c45153e9535c2168ac",
        ],
    ];

    fn check_first_repeat_block(fault_after_first_page: bool) {
        let l6 = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_VISIT").unwrap());
        let first =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_BLOCK_CONTINUATION").unwrap());
        let second =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION").unwrap());
        let repeated = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_REPEAT").unwrap());
        let extra = std::iter::once(l6)
            .chain((7..12).map(|layer| first.join(format!("L{layer}"))))
            .chain((12..18).map(|layer| second.join(format!("L{layer}"))));
        let (mut source, mut fixtures) = mixed_prefix_source(extra);
        let repeat_fixture = append_repeated_fixture(&repeated, &mut source);
        fixtures.push(repeat_fixture);
        let continuation =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_REPEAT_BLOCK").unwrap());
        for layer in 7..12 {
            fixtures.push(append_prefix_fixture_checked(
                &continuation.join(format!("L{layer}")),
                layer,
                &mut source,
                FIRST_PINNED[layer - 7],
                true,
            ));
        }
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 24 * 256 * 1024;
        assert!(
            reader
                .start_native_scalar_first_repeat_block_prefix(0, cap)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_first_repeat_block_prefix(2, cap - 1)
                .is_err()
        );
        assert!(
            reader
                .start_native_scalar_first_repeat_block_prefix(65, 2 * cap - 1)
                .is_err()
        );
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader
            .start_native_scalar_first_repeat_block_prefix(2, cap)
            .unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        fn cores<'a>(
            prefix: &'a NativeScalarFirstRepeatBlockPrefix<'_, Ranges>,
        ) -> impl Iterator<Item = &'a VisitCore> {
            let pass = &prefix.first.first;
            pass.first
                .first
                .prelude
                .iter()
                .chain([&pass.first.first.first_core])
                .chain(&pass.first.remaining)
                .chain(&pass.second)
                .chain([&prefix.first.repeated])
                .chain(prefix.remaining.iter().map(|v| &v.core))
        }
        assert_eq!(
            prefix.remaining[4].core.cache.mode(),
            super::super::NativeScalarKvMode::Global
        );
        assert_eq!(prefix.remaining[4].core.cache.readable_positions(), 0..0);
        for p in 0..2 {
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            if p == 0 && !fault_after_first_page {
                let before: Vec<_> = cores(&prefix).map(core_history).collect();
                let draft = prefix.prepare(&input).unwrap();
                check_prefix_draft(&draft.remaining[4], &fixtures[23], p);
                drop(draft);
                assert_eq!(prefix.next_position(), 0);
                for (core, old) in cores(&prefix).zip(before) {
                    assert_eq!(core.cache.next_position(), 0);
                    assert_eq!(core.cache.readable_positions(), 0..0);
                    assert!(core.cache.stored_bits(0).is_err());
                    assert_eq!(core_history(core), old);
                }
            }
            if p == 1 && fault_after_first_page {
                let accepted = |prefix: &NativeScalarFirstRepeatBlockPrefix<'_, Ranges>| {
                    assert_eq!(prefix.next_position(), 1);
                    cores(prefix)
                        .map(|core| {
                            assert_eq!(core.cache.next_position(), 1);
                            assert_eq!(core.cache.readable_positions(), 0..1);
                            assert!(core.cache.stored_bits(1).is_err());
                            let (k, v) = core.cache.stored_bits(0).unwrap();
                            (k.to_vec(), v.to_vec(), core_history(core))
                        })
                        .collect::<Vec<_>>()
                };
                let old = accepted(&prefix);
                let final_expert = *fixtures[23].reads[p].last().unwrap();
                // The same expert is selected at physical L11 before and after
                // reset; arm the fault for its second read, never the first.
                assert_eq!(
                    fixtures[..23]
                        .iter()
                        .flat_map(|f| &f.reads[p])
                        .filter(|&&x| x == final_expert)
                        .count(),
                    1
                );
                let source = &mut prefix.first.first.first.first.reader.source;
                source.fail_once_at = Some(final_expert.0);
                source.prior_matching_reads = 1;
                assert!(
                    prefix
                        .prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(accepted(&prefix), old);
            }
            let draft = prefix.prepare(&input).unwrap();
            assert_eq!(draft.position(), p as u32);
            f32_bits(draft.current(), &fixtures[23].phases[2][p]["output"]);
            let pass = &draft.first.first;
            let visits = pass
                .first
                .first
                .prelude
                .visits
                .iter()
                .chain([&pass.first.first.first_core])
                .chain(&pass.first.remaining)
                .chain(&pass.second)
                .chain([&draft.first.repeated.0])
                .chain(&draft.remaining);
            assert_eq!(
                pass.first.first.prelude.visits.len()
                    + 2
                    + pass.first.remaining.len()
                    + pass.second.len()
                    + draft.remaining.len(),
                fixtures.len()
            );
            for (layer, (core, fixture)) in visits.zip(&fixtures).enumerate() {
                assert_eq!(
                    core.tail.output().saved_residual.is_some(),
                    layer.is_multiple_of(CORE_START)
                );
                check_prefix_draft(core, fixture, p);
            }
            let step = draft.commit();
            assert_eq!(step.position, p as u32);
            f32_bits(&step.current, &fixtures[23].phases[2][p]["output"]);
            f32_bits(
                &step.saved_residuals[0],
                &fixtures[18].phases[0][p]["saved"],
            );
            f32_bits(
                &step.saved_residuals[1],
                &fixtures[18].phases[0][p]["new_saved"],
            );
            f32_bits(
                &step.saved_residuals[1],
                &fixtures[5].phases[2][p]["output"],
            );
            assert_ne!(
                prefix.remaining[4]
                    .core
                    .cache
                    .stored_bits(p as u32)
                    .unwrap(),
                prefix.first.first.first.remaining[4]
                    .cache
                    .stored_bits(p as u32)
                    .unwrap()
            );
            for (core, fixture) in cores(&prefix).zip(&fixtures) {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
        }
        assert!(prefix.prepare(&[0.0; 2304]).is_err());
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        for p in 0..2 {
            let attempts = 1 + usize::from((p == 1) == fault_after_first_page);
            for _ in 0..attempts {
                expected.extend(fixtures.iter().flat_map(|f| f.reads[p].iter().copied()));
            }
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        assert_eq!(expected.len(), 1785);
    }
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum RepeatPassCase {
        Exact,
        FreshPageErrorRetry,
        ExistingPageDrop,
    }

    #[test]
    #[ignore = "requires exact SQ10 independent captures for thirty visits"]
    fn first_repeat_pass_matches_tagged_thirty_visits() {
        check_first_repeat_pass(RepeatPassCase::Exact);
    }

    #[test]
    #[ignore = "requires exact SQ10 independent captures for thirty visits"]
    fn first_repeat_pass_matches_tagged_late_fresh_page_error_retry() {
        check_first_repeat_pass(RepeatPassCase::FreshPageErrorRetry);
    }

    #[test]
    #[ignore = "requires exact SQ10 independent captures for thirty visits"]
    fn first_repeat_pass_matches_tagged_existing_page_drop() {
        check_first_repeat_pass(RepeatPassCase::ExistingPageDrop);
    }

    fn repeat_pass_fixtures() -> (Ranges, Vec<PrefixFixture>) {
        const PINNED: [[&str; 5]; 6] = [
            [
                "b56fafacc5ce881b91ec3d36ae39a44f36c048685d82a62040b1352b9b951e9d",
                "fc724aaf9658a026b447a4aa70bf25c7f0660bfa01b11fe99bb7398aea7d0c50",
                "c46aa9415a437728d4c3ecf398bdeca99b5c2df0816951e51a7c513b9278c65a",
                "8d0580c229cea4106b0ed3ebef3e71cddfa298bddfd72660fb7aec8ac5caccec",
                "890d6adbc43bb452cf17c13342e68de5a7200bf412907dea36cb14c9693a056c",
            ],
            [
                "e42c58ef4acc2c2db6211fd2c68b30b09259585b9832ed2435e601040174d0d6",
                "1ad2446407c29a7549cb9cc2e7b6fc5d1e812ef4e07cf5c59b35ee7d1355e7a6",
                "dd80cb0d3fa8c8f0a0710b21903757db6247244e5438b0774009aaa78a77321e",
                "003fb52f0a2ef542948bb9a9082032afedcaf7899e77471689ba72ec07660e55",
                "b9dbc4dbffd494c9865cf4e9888650f6862ef8c96873930b6bc43fff4e788178",
            ],
            [
                "2eb34e74c8a574bf3c729bca78187d556adc39888d706fc09d72a1c34993cd00",
                "3381df85f5d186103cbbaf406960f96f34de37642bc5aaba7c2306eb55b4bb8c",
                "dde744c570b2cfa27bf526ad6b08c8eb047057e84463a38033b41210de4be752",
                "85da94bedb90f4b54da0cfc9b969f4b1d6bd439388ac53c02c5d1c197f56869d",
                "9d4f40dfdb7b4ffac7c1192e71d557e02cd2082d193173490634d9a41295dc6e",
            ],
            [
                "a521703e4768f29df4516ac489a3b8ca5100ad3c75afb1bf480d38c57d19e0bc",
                "be77740659b9dfd8e76e9de009bd363d90b2233252665cb4ff84cfe012d40b22",
                "fa4855ef88433faf77094740c84479e32ecb0a06ec57fb21049efc7fd3b619e4",
                "25645a0388e25b360687295f97a269257ec6e581987f94a5b29efb016fa1fff9",
                "7c787946201956b1aeecb96aa26d87d3cd0627c7a239be0c31b93ac379de9b55",
            ],
            [
                "cdb1545530c50e15442142a37bf36e4d3ef967b4f359f4a65eab45116eec7edd",
                "dd20a5f9ee8a44aa411052628929bab525fe3870345119571c88e46b2d1feb78",
                "35d98d2d4bf7ea3527d34c3dfafce54ebd0df904ddf50847c66ffe50b0864fd2",
                "e6acf4d0588e0e351fd176d081a9f8715d00ba4f9c0e7010b574c7758c422904",
                "65211699134186d941572be7667866109cdd48a086c11902d43390b2981b295a",
            ],
            [
                "6bc878fbb37c55f0f3640b75d6061ecabe7ae211b54f5c20536f7bb3d7cd1c90",
                "4c0d5f30c208ee48462b31ebcf083b39ad9afde15c8285349d0de681fe4c4990",
                "296c2e337985721fd84ac4c6f3ad5c263127f5a06950dcd5763d60da4fca3da0",
                "2cbb7bdf167befa7d7480fbaa5d50273532a7688f43f13659ccbd2297bf7b135",
                "6a172a9e684c2e084c2eb3bfb95c779b39ecf3e7b4155ab161bc9a824511b314",
            ],
        ];
        let l6 = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_VISIT").unwrap());
        let first =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_BLOCK_CONTINUATION").unwrap());
        let second =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_CORE_PASS_CONTINUATION").unwrap());
        let repeated = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_REPEAT").unwrap());
        let extra = std::iter::once(l6)
            .chain((7..12).map(|layer| first.join(format!("L{layer}"))))
            .chain((12..18).map(|layer| second.join(format!("L{layer}"))));
        let (mut source, mut fixtures) = mixed_prefix_source(extra);
        let repeat_fixture = append_repeated_fixture(&repeated, &mut source);
        fixtures.push(repeat_fixture);
        let continuation =
            PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_REPEAT_BLOCK").unwrap());
        for layer in 7..12 {
            fixtures.push(append_prefix_fixture_checked(
                &continuation.join(format!("L{layer}")),
                layer,
                &mut source,
                FIRST_PINNED[layer - 7],
                true,
            ));
        }
        let second = PathBuf::from(std::env::var("INKLING_NATIVE_FIRST_REPEAT_PASS").unwrap());
        for layer in 12..18 {
            fixtures.push(append_prefix_fixture_checked(
                &second.join(format!("L{layer}")),
                layer,
                &mut source,
                PINNED[layer - 12],
                true,
            ));
        }
        (source, fixtures)
    }

    fn repeat_pass_cores<'a>(
        prefix: &'a NativeScalarFirstRepeatPassPrefix<'_, Ranges>,
    ) -> impl Iterator<Item = &'a VisitCore> {
        let block = &prefix.first;
        let pos0 = &block.first.first;
        pos0.first
            .first
            .prelude
            .iter()
            .chain([&pos0.first.first.first_core])
            .chain(&pos0.first.remaining)
            .chain(&pos0.second)
            .chain([&block.first.repeated])
            .chain(block.remaining.iter().map(|v| &v.core))
            .chain(prefix.second.iter().map(|v| &v.core))
    }

    fn check_first_repeat_pass(case: RepeatPassCase) {
        let (source, fixtures) = repeat_pass_fixtures();
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 30 * 256 * 1024;
        for (positions, bytes) in [(0, cap), (2, cap - 1), (65, 2 * cap - 1)] {
            assert!(
                reader
                    .start_native_scalar_first_repeat_pass_prefix(positions, bytes)
                    .is_err()
            );
        }
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader
            .start_native_scalar_first_repeat_pass_prefix(2, cap)
            .unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        let snapshot = |prefix: &NativeScalarFirstRepeatPassPrefix<'_, Ranges>, p: u32| {
            assert_eq!(prefix.next_position(), p);
            let states: Vec<_> = repeat_pass_cores(prefix)
                .map(|core| {
                    assert_eq!(core.cache.next_position(), p);
                    assert_eq!(core.cache.readable_positions(), 0..p);
                    assert!(core.cache.stored_bits(p).is_err());
                    let history = core_history(core);
                    let last_row = p.checked_sub(1).map(|at| {
                        let (k, v) = core.cache.stored_bits(at).unwrap();
                        (k.to_vec(), v.to_vec())
                    });
                    (last_row, history)
                })
                .collect();
            assert_eq!(states.len(), fixtures.len());
            states
        };
        let mut trace = Vec::new();
        for p in 0..2 {
            if p == 1 && case == RepeatPassCase::FreshPageErrorRetry {
                break;
            }
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            if p == 0 && case == RepeatPassCase::FreshPageErrorRetry {
                let old = snapshot(&prefix, 0);
                let final_expert = *fixtures[29].reads[p].last().unwrap();
                let previous_reads = fixtures[..29]
                    .iter()
                    .flat_map(|f| &f.reads[p])
                    .filter(|&&x| x == final_expert)
                    .count();
                let source = &mut prefix.first.first.first.first.first.reader.source;
                source.fail_once_at = Some(final_expert.0);
                source.prior_matching_reads = previous_reads;
                assert!(
                    prefix
                        .prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(snapshot(&prefix, 0), old);
                trace.push(p);
            }
            let drop_draft = p == 1 && case == RepeatPassCase::ExistingPageDrop;
            let before_drop = drop_draft.then(|| snapshot(&prefix, p as u32));
            let draft = prefix.prepare(&input).unwrap();
            trace.push(p);
            assert_eq!(draft.position(), p as u32);
            f32_bits(draft.current(), &fixtures[29].phases[2][p]["output"]);
            let block = &draft.first;
            let pass0 = &block.first.first;
            let visits = pass0
                .first
                .first
                .prelude
                .visits
                .iter()
                .chain([&pass0.first.first.first_core])
                .chain(&pass0.first.remaining)
                .chain(&pass0.second)
                .chain([&block.first.repeated.0])
                .chain(&block.remaining)
                .chain(&draft.second);
            assert_eq!(visits.clone().count(), fixtures.len());
            for (visit, (core, fixture)) in visits.zip(&fixtures).enumerate() {
                let layer = if visit < CORE_END {
                    visit
                } else {
                    visit - (CORE_END - CORE_START)
                };
                assert_eq!(
                    core.tail.output().saved_residual.is_some(),
                    layer.is_multiple_of(CORE_START)
                );
                check_prefix_draft(core, fixture, p);
            }
            f32_bits(
                &draft.second[0].tail.output().current,
                &fixtures[24].phases[0][p]["mlp_residual"],
            );
            if let Some(old) = before_drop {
                drop(draft);
                assert_eq!(snapshot(&prefix, p as u32), old);
                break;
            }
            let step = draft.commit();
            assert_eq!(step.position, p as u32);
            f32_bits(&step.current, &fixtures[29].phases[2][p]["output"]);
            for (residual, label) in
                step.saved_residuals
                    .iter()
                    .zip(["saved", "core_saved", "late_saved"])
            {
                f32_bits(residual, &fixtures[29].phases[0][p][label]);
            }
            f32_bits(
                &step.saved_residuals[2],
                &fixtures[23].phases[2][p]["output"],
            );
            assert_ne!(
                prefix.second[5].core.cache.stored_bits(p as u32).unwrap(),
                prefix.first.first.first.second[5]
                    .cache
                    .stored_bits(p as u32)
                    .unwrap(),
            );
            for (core, fixture) in repeat_pass_cores(&prefix).zip(&fixtures) {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
        }
        if case == RepeatPassCase::Exact {
            assert!(prefix.prepare(&[0.0; 2304]).is_err());
        }
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        for p in trace {
            expected.extend(fixtures.iter().flat_map(|f| f.reads[p].iter().copied()));
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        assert_eq!(expected.len(), 1670);
    }
    #[test]
    #[ignore = "requires exact SQ10 independent captures for thirty-one visits"]
    fn second_repeat_prefix_matches_tagged_thirty_one_visits() {
        check_second_repeat(false);
    }

    #[test]
    #[ignore = "requires exact SQ10 independent captures for thirty-one visits"]
    fn second_repeat_prefix_matches_tagged_late_second_reset_error() {
        check_second_repeat(true);
    }

    fn second_repeat_fixtures() -> (Ranges, Vec<PrefixFixture>) {
        let (mut source, mut fixtures) = repeat_pass_fixtures();
        let root = PathBuf::from(std::env::var("INKLING_NATIVE_SECOND_REPEAT").unwrap());
        fixtures.push(append_prefix_fixture_checked(
            &root,
            6,
            &mut source,
            [
                "08fb3fe07ab2de4b4180181ff3041990fb4495a7c9b4a2d8b000694a341b25c3",
                "b70cd6e5921aa6a09ee8c316b885522aca462c668dff4714bb48587c4b765768",
                "9a0150663ee72f3c3ee8dd54ca32e9b5bc97e074a3cd64bd3d7a8bb02d3c6de2",
                "f1496ba286d32fe87037ea767f7c88c53575a62655e279955f92bd1b052d7526",
                "5c6c7ca4ac70a21f1e5ca0ad3194b12389f338a895200ae4deecba964f8d6ace",
            ],
            true,
        ));
        (source, fixtures)
    }

    fn check_second_repeat(late_error: bool) {
        let (source, fixtures) = second_repeat_fixtures();
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 31 * 256 * 1024;
        for (positions, bytes) in [(0, cap), (2, cap - 1), (65, 2 * cap - 1)] {
            assert!(
                reader
                    .start_native_scalar_second_repeat_prefix(positions, bytes)
                    .is_err()
            );
        }
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader
            .start_native_scalar_second_repeat_prefix(2, cap)
            .unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        for p in 0..2 {
            if late_error && p == 1 {
                break;
            }
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            if late_error {
                let read = *fixtures[30].reads[p].last().unwrap();
                let prior_matches = fixtures[..30]
                    .iter()
                    .flat_map(|f| &f.reads[p])
                    .filter(|&&x| x == read)
                    .count();
                let snapshot = |prefix: &NativeScalarSecondRepeatPrefix<'_, Ranges>| {
                    assert_eq!(prefix.next_position(), 0);
                    repeat_pass_cores(&prefix.first)
                        .chain([&prefix.repeated.core])
                        .map(|core| {
                            assert_eq!(core.cache.next_position(), 0);
                            assert_eq!(core.cache.readable_positions(), 0..0);
                            assert!(core.cache.stored_bits(0).is_err());
                            core_history(core)
                        })
                        .collect::<Vec<_>>()
                };
                let before = snapshot(&prefix);
                assert_eq!(before.len(), 31);
                let source = &mut prefix.first.first.first.first.first.first.reader.source;
                source.fail_once_at = Some(read.0);
                source.prior_matching_reads = prior_matches;
                assert!(
                    prefix
                        .prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(snapshot(&prefix), before);
                expected.extend(fixtures.iter().flat_map(|f| f.reads[p].iter().copied()));
            }
            let draft = prefix.prepare(&input).unwrap();
            assert_eq!(draft.position(), p as u32);
            f32_bits(draft.current(), &fixtures[30].phases[2][p]["output"]);
            let block = &draft.first.first;
            let pass0 = &block.first.first;
            let visits = pass0
                .first
                .first
                .prelude
                .visits
                .iter()
                .chain([&pass0.first.first.first_core])
                .chain(&pass0.first.remaining)
                .chain(&pass0.second)
                .chain([&block.first.repeated.0])
                .chain(&block.remaining)
                .chain(&draft.first.second)
                .chain([&draft.repeated.0]);
            assert_eq!(visits.clone().count(), fixtures.len());
            for (core, fixture) in visits.zip(&fixtures) {
                check_prefix_draft(core, fixture, p);
            }
            let step = draft.commit();
            assert_eq!(step.position, p as u32);
            f32_bits(&step.current, &fixtures[30].phases[2][p]["output"]);
            f32_bits(
                &step.saved_residuals[0],
                &fixtures[30].phases[0][p]["saved"],
            );
            f32_bits(
                &step.saved_residuals[1],
                &fixtures[30].phases[0][p]["new_saved"],
            );
            f32_bits(
                &step.saved_residuals[1],
                &fixtures[5].phases[2][p]["output"],
            );
            let repeated_row = prefix.repeated.core.cache.stored_bits(p as u32).unwrap();
            let previous = &prefix.first.first.first;
            for visit in [&previous.repeated, &previous.first.first.first.first_core] {
                assert_ne!(repeated_row, visit.cache.stored_bits(p as u32).unwrap());
            }
            for (core, fixture) in repeat_pass_cores(&prefix.first)
                .chain([&prefix.repeated.core])
                .zip(&fixtures)
            {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
            expected.extend(fixtures.iter().flat_map(|f| f.reads[p].iter().copied()));
        }
        if !late_error {
            assert!(prefix.prepare(&[0.0; 2304]).is_err());
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        assert_eq!(expected.len(), 1734);
    }

    fn second_repeat_cores<'a>(
        prefix: &'a NativeScalarSecondRepeatPrefix<'_, Ranges>,
    ) -> impl Iterator<Item = &'a VisitCore> {
        repeat_pass_cores(&prefix.first).chain([&prefix.repeated.core])
    }

    #[test]
    #[ignore = "requires exact SQ10 independent captures for forty-two visits"]
    fn second_repeat_pass_matches_tagged_forty_two_visits() {
        check_second_repeat_pass(false);
    }

    #[test]
    #[ignore = "requires exact SQ10 independent captures for forty-two visits"]
    fn second_repeat_pass_matches_tagged_final_late_error() {
        check_second_repeat_pass(true);
    }

    fn second_repeat_pass_fixtures() -> (Ranges, Vec<PrefixFixture>) {
        const PINS: [[&str; 5]; 11] = [
            [
                "5719060b1690f1b833a4dab5348b72c06ea22388951a96b89499d76f78dd6b53",
                "9bca5a2b50d3f5fb8eaafa50c8d75927da52ba8e966a750c796f986cfc760c67",
                "199776932e5125dd1e09d552208918c01c3c95709429b5070a98d52ece1db6f0",
                "9c34219d1ef60481668017ee6f5cf6fc139e453898f04b06955aada940561ab9",
                "783b1474ab3a7980b39b43f8b60013a500a1779805f22e97f951cd002cd34078",
            ],
            [
                "60183fe73e47f2621fdf8e6f76d104743729854d2bccdb66b05fb7fb52ff2126",
                "aced1ab322221eb1bf46f684a522d8d9efa02a5a64b2dd1e291762a9b474e3fe",
                "c3fe49c3857d763046db7fbe247ec6ebdff352ae470cd526745e803ff2d01f50",
                "33a0d78d5ec90febcb928f8c4157a5961baee88358dadcd954bb4441aeb42db5",
                "b98b1cab131159bc4dd810c54ab803635cce1933bbb412f1d356fa16ef124f77",
            ],
            [
                "138151fff0f78113ebe02c30d25abd90c87476627907675a79468e0c20b2bcdf",
                "a8002a1fafe2d743d1d0b00e39ac854dfbae647d066b66b9f66768be97dc7f92",
                "84cea9be0c2bbff6dda873bdcfad08ae1eea1195c7d94ec3eb42d3a81edea47a",
                "653facde3d65cb792ee3edb89112d31ef868211b2a27b5f6da10d2f42d41011c",
                "66067283034d25801815b4e28c53f61c8656affb86aca32eeacc9ec666060e43",
            ],
            [
                "a2c96e07b051448e763fad9f777339c6058d206b10f968e622b0b753792d3461",
                "c7c51c9a892871e5cb23e3658dcf5d5073f1a00d614b717621187ea24c893a05",
                "f4e23e87275c120cfd173dbd421e620984fb6a7d688efcce5a91048e80abaa3c",
                "041b9b2c83bc4d7ddcd5ae27a74b26a84042907272d8e499f1728e1aa448bfd6",
                "6345497d4d2c637acac2232e10e81096ddc8da2fe39aead240893726143d6cba",
            ],
            [
                "17db98fbce581c388aa3c76099f221031d8f298e97a25c241660d4c9a53c3dc6",
                "54944d065af476ef82de958f08f46f3578093b4e07891868d973f08cec8aa830",
                "e0413ad50d11f1c3d073a13a4b3ca64d7a0e3a5b4e029224691918322d5eeb05",
                "32d83a3a20c60c8a231e430899595c99cd4144ecffbe5fe6d757cf1f19307e1c",
                "7f208893f7e92e63fd66a342209ae587705d9c37ec2eac28b1254eba6a2e1542",
            ],
            [
                "b56fafacc5ce881b91ec3d36ae39a44f36c048685d82a62040b1352b9b951e9d",
                "eb47785f699b2bd4d9e474fa80a1f05264ce97dcee83baa98c5032affce96aa7",
                "eed4e6168638c7fe50de45ac6528d594186c0a5463c4d911bc3949f73fe74bef",
                "f66ed95c37eff4f76b878d5ef9bb31778f1b5375b7434b59a95e48e8d3879bb9",
                "3d78588ebdc97dc8faa939828505d771294eddf5e5ab4bd1e0b6cba5b2eeda2b",
            ],
            [
                "e42c58ef4acc2c2db6211fd2c68b30b09259585b9832ed2435e601040174d0d6",
                "01866f497ebaf4f49839bedd3a250d3fc4f44f642286c479ee4b2f3a7f210a25",
                "808541836a1fd695643d86f9be0d4c90137d520099359bfd86098d13498dbed6",
                "e5dde7eefba181dc2b21a20f8c1eed643a643e6a5fb76cbab3eac58e12d4034c",
                "16b1e57fec7b87c31649fddcc7416b887a80e0d842b57d303fb596b9255a3438",
            ],
            [
                "2eb34e74c8a574bf3c729bca78187d556adc39888d706fc09d72a1c34993cd00",
                "91bba6f0cc46296e9216db2b76c0d45782cd9c34d53e5c764cb1ef4636817c3d",
                "f93bc5f12b234ba3d07c601623542cd1c6441ad9a1e7f18f7cb41ad6c852677b",
                "af7a394720e178508027a26d7e82ae57980e328d7b27043ee6b39e2cf98f9206",
                "d24e49a105b7ef4d6fc5f262fcccab5f47650f70e29c81ce86cffa4bb08d5b2d",
            ],
            [
                "a521703e4768f29df4516ac489a3b8ca5100ad3c75afb1bf480d38c57d19e0bc",
                "f6e1745a561df8c063631969d36878b1be2e502006d7185aec8c1a9099909a8d",
                "755ac5ac0b0af034df90d2aed2c8202879be0f3a73d7e68313179036cbf6d52d",
                "c57efb103d2f92cc687975ea4cdebef5134ce74984b5bb79c9f9ac83e6994d99",
                "7662d47e0911105d4b8113da0b7a029516ea0c5dca57475ebedc24c6a7c6f9f9",
            ],
            [
                "cdb1545530c50e15442142a37bf36e4d3ef967b4f359f4a65eab45116eec7edd",
                "d6976a3273dbd2aedda2fdd92b32df7dadb7507cab0671952e1b74151e6f4d18",
                "0921accf6b5b28d5c57b878b7cf932e83bf80179f6fcc250205bfe4b54cba09c",
                "91f69b89f7cdb482510359bf68ef54d1e5ac14b2a63376c3829467b2d6ffc0c9",
                "60d614f462a109bf20c309c3aec5168662916f692d6beaed4c0964eb547e286a",
            ],
            [
                "6bc878fbb37c55f0f3640b75d6061ecabe7ae211b54f5c20536f7bb3d7cd1c90",
                "77a32dc4285f171ede67f92d7c5103f181feeb298543f782edf85386d50a80e8",
                "2519ec410bda7744e412464c4c819517fef20701b6e350393a987b47539fdf9c",
                "6940f2b3f3452e9c8c1e590c106bf1baafd133ddbb0f93b967df2c007b3123d3",
                "925774c60d2990223b16ad47e284ed30183ee73fc600375280a869f244b972bb",
            ],
        ];
        let (mut source, mut fixtures) = second_repeat_fixtures();
        let root = PathBuf::from(std::env::var("INKLING_NATIVE_SECOND_REPEAT_PASS").unwrap());
        for layer in 7..18 {
            fixtures.push(append_prefix_fixture_checked(
                &root.join(format!("L{layer}")),
                layer,
                &mut source,
                PINS[layer - 7],
                true,
            ));
        }
        (source, fixtures)
    }

    fn check_second_repeat_pass(late_error: bool) {
        let (source, fixtures) = second_repeat_pass_fixtures();
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 42 * 256 * 1024;
        for (positions, bytes) in [(0, cap), (2, cap - 1), (65, 2 * cap - 1)] {
            assert!(
                reader
                    .start_native_scalar_second_repeat_pass_prefix(positions, bytes)
                    .is_err()
            );
        }
        assert_eq!(reader.source.requested.len(), 3);
        let mut prefix = reader
            .start_native_scalar_second_repeat_pass_prefix(2, cap)
            .unwrap();
        assert!(prefix.prepare(&[0.0]).is_err());
        fn cores<'a>(
            prefix: &'a NativeScalarSecondRepeatPassPrefix<'_, Ranges>,
        ) -> impl Iterator<Item = &'a VisitCore> {
            second_repeat_cores(&prefix.first).chain(prefix.remaining.iter().map(|v| &v.core))
        }
        let mut trace = Vec::new();
        for p in 0..2 {
            if late_error && p == 1 {
                break;
            }
            let input: Vec<_> = (0..2304)
                .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
                .collect();
            if late_error {
                let accepted = |prefix: &NativeScalarSecondRepeatPassPrefix<'_, Ranges>| {
                    assert_eq!(prefix.next_position(), 0);
                    cores(prefix)
                        .map(|core| {
                            assert_eq!(core.cache.next_position(), 0);
                            assert_eq!(core.cache.readable_positions(), 0..0);
                            assert!(core.cache.stored_bits(0).is_err());
                            core_history(core)
                        })
                        .collect::<Vec<_>>()
                };
                let old = accepted(&prefix);
                assert_eq!(old.len(), 42);
                let last_read = *fixtures[41].reads[p].last().unwrap();
                let ordinal = fixtures[..41]
                    .iter()
                    .flat_map(|f| &f.reads[p])
                    .filter(|&&x| x == last_read)
                    .count();
                let source = &mut prefix
                    .first
                    .first
                    .first
                    .first
                    .first
                    .first
                    .first
                    .reader
                    .source;
                source.fail_once_at = Some(last_read.0);
                source.prior_matching_reads = ordinal;
                assert!(
                    prefix
                        .prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(accepted(&prefix), old);
                trace.push(p);
            }
            let draft = prefix.prepare(&input).unwrap();
            trace.push(p);
            assert_eq!(draft.position(), p as u32);
            f32_bits(draft.current(), &fixtures[41].phases[2][p]["output"]);
            let pass1 = &draft.first.first;
            let block = &pass1.first;
            let pass0 = &block.first.first;
            let visits = pass0
                .first
                .first
                .prelude
                .visits
                .iter()
                .chain([&pass0.first.first.first_core])
                .chain(&pass0.first.remaining)
                .chain(&pass0.second)
                .chain([&block.first.repeated.0])
                .chain(&block.remaining)
                .chain(&pass1.second)
                .chain([&draft.first.repeated.0])
                .chain(&draft.remaining);
            assert_eq!(visits.clone().count(), fixtures.len());
            let core_len = CORE_END - CORE_START;
            for (visit, (core, fixture)) in visits.zip(&fixtures).enumerate() {
                let layer = if visit < CORE_END {
                    visit
                } else {
                    CORE_START + (visit - CORE_END) % core_len
                };
                assert_eq!(
                    core.tail.output().saved_residual.is_some(),
                    layer.is_multiple_of(CORE_START)
                );
                check_prefix_draft(core, fixture, p);
            }
            let step = draft.commit();
            assert_eq!(step.position, p as u32);
            f32_bits(&step.current, &fixtures[41].phases[2][p]["output"]);
            for (residual, label) in
                step.saved_residuals
                    .iter()
                    .zip(["saved", "core_saved", "late_saved"])
            {
                f32_bits(residual, &fixtures[41].phases[0][p][label]);
            }
            f32_bits(
                &step.saved_residuals[2],
                &fixtures[35].phases[2][p]["output"],
            );
            let row = prefix.remaining[10]
                .core
                .cache
                .stored_bits(p as u32)
                .unwrap();
            assert_ne!(
                row,
                prefix.first.first.second[5]
                    .core
                    .cache
                    .stored_bits(p as u32)
                    .unwrap()
            );
            assert_ne!(
                row,
                prefix.first.first.first.first.first.second[5]
                    .cache
                    .stored_bits(p as u32)
                    .unwrap()
            );
            for (core, fixture) in cores(&prefix).zip(&fixtures) {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
        }
        if !late_error {
            assert!(prefix.prepare(&[0.0; 2304]).is_err());
        }
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        for p in trace {
            expected.extend(fixtures.iter().flat_map(|f| f.reads[p].iter().copied()));
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        assert_eq!(expected.len(), 2454);
    }

    fn second_repeat_pass_cores<'a>(
        prefix: &'a NativeScalarSecondRepeatPassPrefix<'_, Ranges>,
    ) -> impl Iterator<Item = &'a VisitCore> {
        second_repeat_cores(&prefix.first).chain(prefix.remaining.iter().map(|v| &v.core))
    }

    #[test]
    #[ignore = "requires exact SQ10 captures through all forty-eight body visits"]
    fn native_text_body_matches_tagged_forty_eight_visits() {
        check_native_text_body(false);
    }

    #[test]
    #[ignore = "requires exact SQ10 captures through all forty-eight body visits"]
    fn native_text_body_matches_tagged_coda_late_error_and_retry() {
        check_native_text_body(true);
    }

    fn coda_fixtures() -> (Ranges, Vec<PrefixFixture>) {
        const PINS: [[&str; 5]; 6] = [
            [
                "8b079da495bd4396a56a82b88ac744cdac4aa72f4d1c3270f9ffe5fa070012d8",
                "c9fa80b8b7ea1b69c21d0392270bffa8d7e7f4aace79204d4c7fa24027934841",
                "edae573be4d0a0c564171454f8bdfe98a1aeca9c28f1bf8f1e74589bc063a34e",
                "e8c5b533a9f066b269f97a56ea750758df364a32f4c61ee097f8c180cf2dfba4",
                "0f01ad22864253f8e9b29b2c3f0d6c8563e7314370251c215208ac001bae6ba7",
            ],
            [
                "b596412d217e73fc9b50fe48adbc2bf91373929f06c3bd7881d10b6eca0f206a",
                "1150c0f3c871307ee833211942ec29cf100ab88d61442e33f97c48d2ddb16565",
                "ef7c572cad6347406efed15142e341001dd301660ec59ecb6fac46ec1d5bcd08",
                "ffe99d696ba211a22e86759586376c99d844713f9061e95e878947e22a399538",
                "05ccace9f83d01c6310fc859b0c4f770c9eb3a5ee03d05002f44b4304c94f5b9",
            ],
            [
                "e6b6fc5cf6e88603accb23cb06d274d4487ea12330cb11ebe3e6a77918a3e68b",
                "ccb7671b19fbbfb7032cdefaffdbc960f7637ca4956c742e7159f8b521f0f8b4",
                "3283e9032b21d3c2ba0fc25d1b0c2214472fff40cc190265bb1ed78f1cbbfae9",
                "53b62652aca5282520f6a849ff142127f5b137cbe5d47da1407a474ab3d3003d",
                "02de217e92952745ac6e21aba0ecbac207a90caa6a28193e8cb74b8bf9d5d3dd",
            ],
            [
                "75ef751a13c06f7eddcbb499dc741efa3d6b17e96b57e6035c9e983cd5d6d737",
                "42bbce869086fce7d240c018f9d49c17fb836ecec610136ad0825906fa00eaff",
                "275695f57a763598de74eb44271445bc8833cc662135d9add59fbe07e284c848",
                "9eec301dcb8c1794a95cacf86d580e1b5cf3df3d5916321cb5320d3a82821164",
                "e56499f57dcafe8c0869b4fd3be0ad6c0d77332c38533820d1269ec6600ca2d6",
            ],
            [
                "cb2db7ef8b8efe742b1c6e9de95920d22bf8ce4a74e235f4ae810ae6f7bb8130",
                "da8baee63beac9ff6616c771d659d8fa76387659e1313d3bd4a660a0ec6373a6",
                "7ec2d54f771b3fbf8ce925df648599fef38cace3194bf5cf0ce1c98ccf7940e7",
                "fcdea42c6d51b6ece83cead42220cf2faaca676109cc0670cf66ff729ab523cd",
                "a2bd52313c1797a96d289637e451db6d779c84cd3a59b9cac3939e8a1a74b8e2",
            ],
            [
                "1b810b6d972aa31da6fca3608a2f7ec9838a3c6378c2f3a44bcb96a293f2525c",
                "cdff3698e1adc4f132e890e36027ec47522fdfa7f5f8f046b2a6f46fc77f7640",
                "04e151650cf94e383bfbb543f867fd5f3ef7efba9a01f0e4299f218f3c8c633d",
                "e34a544f1faa838edf7518e3ada55c2fb4f8667b9fb8a6bbde827474e3462635",
                "8a695bc7fdf5ea1d82b27ef4efb7c15c7b45d4932efe3d1f36dafd979ee668d9",
            ],
        ];
        let (mut source, mut fixtures) = second_repeat_pass_fixtures();
        let root = PathBuf::from(std::env::var("INKLING_NATIVE_CODA").unwrap());
        for layer in 18..24 {
            fixtures.push(append_prefix_fixture_checked(
                &root.join(format!("L{layer}")),
                layer,
                &mut source,
                PINS[layer - 18],
                false,
            ));
        }
        (source, fixtures)
    }

    fn coda_cores<'a>(
        body: &'a NativeScalarTextBody<'_, Ranges>,
    ) -> impl Iterator<Item = &'a VisitCore> {
        second_repeat_pass_cores(&body.first).chain(&body.coda)
    }

    fn coda_input(p: usize) -> Vec<f32> {
        (0..2304)
            .map(|i| (((i * (97 + 20 * p) + 7 + 23 * p) % 503) as i32 - 251) as f32 / 128.0)
            .collect()
    }

    fn check_native_text_body(late_error: bool) {
        let (source, fixtures) = coda_fixtures();
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 48 * 256 * 1024;
        for (positions, bytes) in [(0, cap), (2, cap - 1), (65, 2 * cap - 1)] {
            assert!(
                reader
                    .start_native_scalar_text_body(positions, bytes)
                    .is_err()
            );
        }
        assert_eq!(reader.source.requested.len(), 3);
        let mut body = reader.start_native_scalar_text_body(2, cap).unwrap();
        let global_visit_slots: Vec<_> = coda_cores(&body)
            .enumerate()
            .filter_map(|(slot, visit)| {
                (visit.cache.mode() == super::super::NativeScalarKvMode::Global).then_some(slot)
            })
            .collect();
        assert_eq!(coda_cores(&body).count(), 48);
        assert_eq!(global_visit_slots, [5, 11, 17, 23, 29, 35, 41, 47]);
        assert!(body.prepare(&[0.0]).is_err());
        let mut trace = Vec::new();
        for p in 0..2 {
            if late_error && p == 1 {
                break;
            }
            let input = coda_input(p);
            if late_error {
                let accepted = |body: &NativeScalarTextBody<'_, Ranges>| {
                    assert_eq!(body.next_position(), 0);
                    coda_cores(body)
                        .map(|core| {
                            assert_eq!(core.cache.next_position(), 0);
                            assert_eq!(core.cache.readable_positions(), 0..0);
                            assert!(core.cache.stored_bits(0).is_err());
                            core_history(core)
                        })
                        .collect::<Vec<_>>()
                };
                let old = accepted(&body);
                assert_eq!(old.len(), 48);
                let last_read = *fixtures[47].reads[p].last().unwrap();
                let source = &mut body
                    .first
                    .first
                    .first
                    .first
                    .first
                    .first
                    .first
                    .first
                    .reader
                    .source;
                source.fail_once_at = Some(last_read.0);
                assert!(
                    body.prepare(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected composed visit last expert failure")
                );
                assert_eq!(accepted(&body), old);
                trace.push(p);
            }
            let draft = body.prepare(&input).unwrap();
            trace.push(p);
            assert_eq!(draft.position(), p as u32);
            f32_bits(draft.current(), &fixtures[47].phases[2][p]["output"]);
            let pass2 = &draft.first;
            let pass1 = &pass2.first.first;
            let block = &pass1.first;
            let pass0 = &block.first.first;
            let visits = pass0
                .first
                .first
                .prelude
                .visits
                .iter()
                .chain([&pass0.first.first.first_core])
                .chain(&pass0.first.remaining)
                .chain(&pass0.second)
                .chain([&block.first.repeated.0])
                .chain(&block.remaining)
                .chain(&pass1.second)
                .chain([&pass2.first.repeated.0])
                .chain(&pass2.remaining)
                .chain(&draft.coda);
            assert_eq!(visits.clone().count(), fixtures.len());
            let core_len = CORE_END - CORE_START;
            let coda_start = CORE_END + 2 * core_len;
            for (visit, (core, fixture)) in visits.zip(&fixtures).enumerate() {
                let layer = if visit < CORE_END {
                    visit
                } else if visit < coda_start {
                    CORE_START + (visit - CORE_END) % core_len
                } else {
                    CORE_END + (visit - coda_start)
                };
                assert_eq!(
                    core.tail.output().saved_residual.is_some(),
                    layer.is_multiple_of(CORE_START)
                );
                check_prefix_draft(core, fixture, p);
            }
            assert_eq!(
                draft.coda[0].tail.output().current,
                draft.coda[0].tail.output().convolved
            );
            let step = draft.commit();
            assert_eq!(step.position, p as u32);
            f32_bits(&step.current, &fixtures[47].phases[2][p]["output"]);
            for (residual, label) in
                step.saved_residuals
                    .iter()
                    .zip(["saved", "core_saved", "late_saved", "coda_saved"])
            {
                f32_bits(residual, &fixtures[47].phases[0][p][label]);
            }
            f32_bits(
                &step.saved_residuals[3],
                &fixtures[41].phases[2][p]["output"],
            );
            for (core, fixture) in coda_cores(&body).zip(&fixtures) {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
        }
        if !late_error {
            assert!(body.prepare(&[0.0; 2304]).is_err());
        }
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        for p in trace {
            expected.extend(fixtures.iter().flat_map(|f| f.reads[p].iter().copied()));
        }
        assert_eq!(&reader.into_inner().requested[3..], expected);
        assert_eq!(expected.len(), 2750);
    }

    const CODA_HEAD_QUERY: u64 = 510_976;
    const CODA_HEAD_NORM: u64 = 1_286_656_256;
    const CODA_HEAD_START: u64 = 1_286_665_472;
    const CODA_HEAD_TOKENS: usize = 200_058;
    const CODA_HEAD_ROW: usize = 1782;
    const CODA_HEAD_TILE: usize = 128 * CODA_HEAD_ROW;

    #[test]
    #[ignore = "requires exact SQ10 body and coda-head captures with all unpadded output rows"]
    fn native_text_head_matches_tagged_coda_logits_and_retries_last_tile() {
        let (mut source, fixtures) = coda_fixtures();
        let root = PathBuf::from(std::env::var("INKLING_NATIVE_CODA_HEAD").unwrap());
        let bits = root.join("replay.tsv");
        assert_eq!(
            format!("{:x}", Sha256::digest(fs::read(&bits).unwrap())),
            "5fa918068563d2fc083e61867ec7c4538385609fb0532bf082f199ae99206586",
        );
        let oracle = frames(&bits, "position");
        source.head = Some(fs::File::open(root.join("ranges.strata")).unwrap());
        let mut reader = NativeTensorReader::open(source).unwrap();
        let mut body = reader
            .start_native_scalar_text_body(2, 48 * 256 * 1024)
            .unwrap();
        let tile_reads: Vec<_> = (0..CODA_HEAD_TOKENS)
            .step_by(128)
            .map(|first| {
                (
                    CODA_HEAD_START + (first * CODA_HEAD_ROW) as u64,
                    (CODA_HEAD_TOKENS - first).min(128) * CODA_HEAD_ROW,
                )
            })
            .collect();
        let history = |body: &NativeScalarTextBody<'_, Ranges>| {
            coda_cores(body)
                .map(|core| {
                    let visible = core.cache.readable_positions();
                    let rows: Vec<_> = visible
                        .clone()
                        .map(|p| {
                            let (k, v) = core.cache.stored_bits(p).unwrap();
                            (k.to_vec(), v.to_vec())
                        })
                        .collect();
                    assert!(core.cache.stored_bits(core.cache.next_position()).is_err());
                    (
                        core.cache.next_position(),
                        visible,
                        rows,
                        core_history(core),
                    )
                })
                .collect::<Vec<_>>()
        };
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        for (p, reference) in oracle.iter().enumerate() {
            let input = coda_input(p);
            let old = history(&body);
            assert_eq!(old.len(), 48);
            let attempt: Vec<_> = fixtures
                .iter()
                .flat_map(|f| f.reads[p].iter().copied())
                .chain([(CODA_HEAD_QUERY, 4 * 2304), (CODA_HEAD_NORM, 4 * 2304)])
                .chain(tile_reads.iter().copied())
                .collect();
            if p == 0 {
                let draft = body.prepare_head(&input).unwrap();
                assert_eq!(draft.position(), 0);
                f32_bits(draft.mixed(), &reference["mixed"]);
                f32_bits(&draft.head().scores, &reference["scores"]);
                drop(draft);
            } else {
                let source = &mut body
                    .first
                    .first
                    .first
                    .first
                    .first
                    .first
                    .first
                    .first
                    .reader
                    .source;
                source.fail_once_at = Some(tile_reads.last().unwrap().0);
                assert!(
                    body.prepare_head(&input)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("injected")
                );
            }
            expected.extend_from_slice(&attempt);
            assert_eq!(body.next_position(), p as u32);
            assert_eq!(history(&body), old);
            let draft = body.prepare_head(&input).unwrap();
            assert_eq!(draft.position(), p as u32);
            f32_bits(draft.mixed(), &reference["mixed"]);
            f32_bits(&draft.head().normalized, &reference["norm"]);
            let step = draft.commit();
            f32_bits(&step.scores, &reference["scores"]);
            assert_eq!(
                reference["winner"],
                [
                    step.winning_id as u32,
                    step.scores[step.winning_id].to_bits()
                ]
            );
            expected.extend(attempt);
            assert_eq!(body.next_position(), p as u32 + 1);
            for (core, fixture) in coda_cores(&body).zip(&fixtures) {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
        }
        assert_eq!(oracle.len(), 2);
        assert_eq!(tile_reads.len(), 1563);
        assert_eq!(&reader.into_inner().requested[3..], expected);
    }

    const TOKEN_EMBEDDING_READS: [[Range; 3]; 2] = [
        [(464_483_584, 9216), (520_192, 4), (1_324_288, 2304)],
        [(464_483_584, 9216), (520_232, 4), (1_347_328, 2304)],
    ];

    const GREEDY_EMBEDDING_READS: [Range; 3] =
        [(464_483_584, 9216), (645_288, 4), (73_379_584, 2304)];

    fn token_step_fixtures(
        root: &Path,
        fixture_sha: &str,
        output_sha: &str,
    ) -> (Ranges, Vec<PrefixFixture>, Vec<Phases>) {
        let captures = root.join("replay");
        let meta = Path::new(&std::env::var("INKLING_NATIVE_METADATA").unwrap()).join("sq10");
        let hdr = json(&meta.join("header.json"));
        let offset = |i: usize| hdr["sections"][i]["offset"].as_u64().unwrap();
        let mut source = Ranges {
            size: hdr["size"].as_u64().unwrap(),
            at: 0,
            requested: vec![],
            head: Some(fs::File::open(root.join("ranges.strata")).unwrap()),
            fail_once_at: None,
            prior_matching_reads: 0,
            files: BTreeMap::new(),
            parts: BTreeMap::from([
                (0, fs::read(meta.join("header.bin")).unwrap()),
                (offset(0), fs::read(meta.join("section0.bin")).unwrap()),
                (offset(3), fs::read(meta.join("section3.bin")).unwrap()),
            ]),
        };
        let manifest = fs::read(root.join("fixture-pins.json")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&manifest)), fixture_sha);
        let pinned: Vec<[String; 5]> = serde_json::from_slice(&manifest).unwrap();
        assert_eq!(pinned.len(), 48);
        let fixtures: Vec<_> = pinned
            .iter()
            .enumerate()
            .map(|(visit, pins)| {
                let (layer, repeated) = match visit {
                    0..=17 => (visit, false),
                    18..=29 => (visit - 12, true),
                    30..=41 => (visit - 24, true),
                    _ => (visit - 24, false),
                };
                append_prefix_fixture_checked(
                    &captures.join(format!("V{visit:02}")),
                    layer,
                    &mut source,
                    pins.each_ref().map(String::as_str),
                    repeated,
                )
            })
            .collect();
        let output = captures.join("head.tsv");
        assert_eq!(
            format!("{:x}", Sha256::digest(fs::read(&output).unwrap())),
            output_sha
        );
        let oracle = frames(&output, "position");
        (source, fixtures, oracle)
    }

    #[test]
    #[ignore = "requires paired SQ10 tagged token-to-head visits and all unpadded output rows"]
    fn native_text_token_ids_match_tagged_full_step_and_abandon_cleanly() {
        let root = PathBuf::from(std::env::var("INKLING_NATIVE_TOKEN_STEP").unwrap());
        let (source, fixtures, oracle) = token_step_fixtures(
            &root,
            "d25eb20301bf77f3e5125f08a8763af55b2983664e32c69c25d9b6ceb0603a5b",
            "0e5714058aa7c55746567ad639ffe677805eb1c2c3761d7c8d5b565e157014c6",
        );
        let mut reader = NativeTensorReader::open(source).unwrap();
        let mut body = reader
            .start_native_scalar_text_body(2, 48 * 256 * 1024)
            .unwrap();
        assert!(body.prepare_token(200_058).is_err());
        let source = &mut body
            .first
            .first
            .first
            .first
            .first
            .first
            .first
            .first
            .reader
            .source;
        source.fail_once_at = Some(TOKEN_EMBEDDING_READS[0][2].0);
        assert!(
            body.prepare_token(0)
                .err()
                .unwrap()
                .to_string()
                .contains("injected")
        );
        assert_eq!(body.next_position(), 0);
        for core in coda_cores(&body) {
            assert_eq!(core.cache.next_position(), 0);
            assert_eq!(core.cache.readable_positions(), 0..0);
            assert!(core_history(core).iter().flatten().all(|&x| x == 0));
        }
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        expected.extend(TOKEN_EMBEDDING_READS[0]);
        for (p, token) in [0, 10].into_iter().enumerate() {
            let expected_step: Vec<_> = TOKEN_EMBEDDING_READS[p]
                .into_iter()
                .chain(fixtures.iter().flat_map(|f| f.reads[p].iter().copied()))
                .chain([(CODA_HEAD_QUERY, 4 * 2304), (CODA_HEAD_NORM, 4 * 2304)])
                .chain((0..CODA_HEAD_TOKENS).step_by(128).map(|id| {
                    (
                        CODA_HEAD_START + (id * CODA_HEAD_ROW) as u64,
                        (CODA_HEAD_TOKENS - id).min(128) * CODA_HEAD_ROW,
                    )
                }))
                .collect();
            let reference = &oracle[p];
            let check = |draft: &NativeScalarTextHeadDraft<'_>| {
                assert_eq!(draft.position(), p as u32);
                f32_bits(draft.mixed(), &reference["mixed"]);
                f32_bits(&draft.head().normalized, &reference["norm"]);
                f32_bits(&draft.head().scores, &reference["scores"]);
                assert_eq!(
                    reference["winner"],
                    [
                        draft.head().winning_id as u32,
                        draft.head().scores[draft.head().winning_id].to_bits()
                    ]
                );
            };
            if p > 0 {
                let draft = body.prepare_token(token).unwrap();
                check(&draft);
                drop(draft);
                expected.extend_from_slice(&expected_step);
                for (core, fixture) in coda_cores(&body).zip(&fixtures) {
                    assert_eq!(core.cache.next_position(), 1);
                    assert_eq!(core.cache.readable_positions(), 0..1);
                    assert!(core.cache.stored_bits(1).is_err());
                    check_prefix_history(core, fixture, 0);
                }
            }
            let draft = body.prepare_token(token).unwrap();
            check(&draft);
            draft.commit();
            assert_eq!(body.next_position(), p as u32 + 1);
            for (core, fixture) in coda_cores(&body).zip(&fixtures) {
                assert_eq!(core.cache.next_position(), p as u32 + 1);
                check_prefix_history(core, fixture, p);
            }
            expected.extend(expected_step);
        }
        assert!(body.prepare_token(0).is_err());
        assert_eq!(oracle.len(), 2);
        assert_eq!(&reader.into_inner().requested[3..], expected);
    }

    #[test]
    #[ignore = "requires paired SQ10 greedy autoregressive captures with tagged winner feedback"]
    fn native_text_greedy_feedback_matches_tagged_scores_and_retries() {
        let root = PathBuf::from(std::env::var("INKLING_NATIVE_GREEDY").unwrap());
        let (source, fixtures, oracle) = token_step_fixtures(
            &root,
            "a97796119cdd33e1ae909818164217d67dd4ae0f666a3eeffd0dd9d87c3e115f",
            "94947bc9bbe062dce5b91c9f417cbaf60af830cc9143f02c06e590f161634b30",
        );
        let mut reader = NativeTensorReader::open(source).unwrap();
        let mut greedy = reader
            .start_native_scalar_text_body(2, 48 * 256 * 1024)
            .unwrap()
            .into_greedy(0);
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        let suffix = [(CODA_HEAD_QUERY, 4 * 2304), (CODA_HEAD_NORM, 4 * 2304)]
            .into_iter()
            .chain((0..CODA_HEAD_TOKENS).step_by(128).map(|id| {
                (
                    CODA_HEAD_START + (id * CODA_HEAD_ROW) as u64,
                    (CODA_HEAD_TOKENS - id).min(128) * CODA_HEAD_ROW,
                )
            }))
            .collect::<Vec<_>>();
        let step_reads = |p: usize| {
            [TOKEN_EMBEDDING_READS[0], GREEDY_EMBEDDING_READS][p]
                .into_iter()
                .chain(fixtures.iter().flat_map(|f| f.reads[p].iter().copied()))
                .chain(suffix.iter().copied())
                .collect::<Vec<_>>()
        };
        let check = |draft: &NativeScalarGreedyTextDraft<'_>, p: usize, input_token: usize| {
            assert_eq!(draft.position(), p as u32);
            assert_eq!(draft.input_token(), input_token);
            f32_bits(draft.head.mixed(), &oracle[p]["mixed"]);
            f32_bits(&draft.head().normalized, &oracle[p]["norm"]);
            f32_bits(&draft.head().scores, &oracle[p]["scores"]);
            assert_eq!(
                oracle[p]["winner"],
                [
                    draft.head().winning_id as u32,
                    draft.head().scores[draft.head().winning_id].to_bits()
                ]
            );
        };
        let first = greedy.prepare_next().unwrap();
        check(&first, 0, 0);
        let generated = first.commit().winning_id;
        assert_eq!(generated, 31274);
        expected.extend(step_reads(0));
        assert_eq!(greedy.pending_token(), generated);
        let source = &mut greedy
            .body
            .first
            .first
            .first
            .first
            .first
            .first
            .first
            .first
            .reader
            .source;
        source.fail_once_at = Some(suffix.last().unwrap().0);
        assert!(
            greedy
                .prepare_next()
                .err()
                .unwrap()
                .to_string()
                .contains("injected")
        );
        expected.extend(step_reads(1));
        let assert_still_first = |greedy: &NativeScalarGreedyText<'_, Ranges>| {
            assert_eq!(greedy.pending_token(), generated);
            assert_eq!(greedy.next_position(), 1);
            for (core, fixture) in coda_cores(&greedy.body).zip(&fixtures) {
                assert_eq!(core.cache.next_position(), 1);
                assert_eq!(core.cache.readable_positions(), 0..1);
                assert!(core.cache.stored_bits(1).is_err());
                check_prefix_history(core, fixture, 0);
            }
        };
        assert_still_first(&greedy);
        let abandoned = greedy.prepare_next().unwrap();
        check(&abandoned, 1, generated);
        drop(abandoned);
        expected.extend(step_reads(1));
        assert_still_first(&greedy);
        let retry = greedy.prepare_next().unwrap();
        check(&retry, 1, generated);
        assert_eq!(retry.commit().winning_id, 151056);
        expected.extend(step_reads(1));
        assert_eq!(greedy.pending_token(), 151056);
        assert_eq!(greedy.next_position(), 2);
        for (core, fixture) in coda_cores(&greedy.body).zip(&fixtures) {
            assert_eq!(core.cache.next_position(), 2);
            check_prefix_history(core, fixture, 1);
        }
        assert!(greedy.prepare_next().is_err());
        assert_eq!(greedy.pending_token(), 151056);
        assert_eq!(&reader.into_inner().requested[3..], expected);
    }

    #[cfg(feature = "inkling2-tokenizer")]
    #[test]
    #[ignore = "requires exact native SQ10 raw tokenizer and tagged greedy captures"]
    fn native_text_shared_raw_prompt_feeds_back_generated_id() {
        use crate::{Generation, Stop, inkling2_tokenizer::Inkling2Tokenizer};
        let raw_path = PathBuf::from(std::env::var("INKLING_NATIVE_RAW_TOKENIZER").unwrap());
        let tokenizer = Inkling2Tokenizer::load(&raw_path).unwrap();
        let greedy_root = PathBuf::from(std::env::var("INKLING_NATIVE_GREEDY").unwrap());
        let (source, fixtures, greedy) = token_step_fixtures(
            &greedy_root,
            "a97796119cdd33e1ae909818164217d67dd4ae0f666a3eeffd0dd9d87c3e115f",
            "94947bc9bbe062dce5b91c9f417cbaf60af830cc9143f02c06e590f161634b30",
        );
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 48 * 256 * 1024;
        let old = reader.source.requested.len();
        assert!(
            reader
                .generate_native_scalar_text(&tokenizer, "", 1, 3, cap)
                .is_err()
        );
        assert!(
            reader
                .generate_native_scalar_ids(&[200_058], 1, 3, cap)
                .is_err()
        );
        assert_eq!(
            reader
                .generate_native_scalar_text(&tokenizer, "!", 0, 3, cap)
                .unwrap()
                .generation,
            Generation {
                tokens: vec![],
                stop: Stop::TokenLimit
            }
        );
        assert_eq!(
            reader
                .generate_native_scalar_text(&tokenizer, "!", 2, 1, cap)
                .unwrap()
                .generation,
            Generation {
                tokens: vec![],
                stop: Stop::ContextLimit
            }
        );
        assert_eq!(reader.source.requested.len(), old);
        let answer = reader
            .generate_native_scalar_text(&tokenizer, "!", 2, 3, cap)
            .unwrap();
        assert_eq!(
            answer.generation.tokens,
            [greedy[0]["winner"][0], greedy[1]["winner"][0]]
        );
        assert_eq!(answer.generation.stop, Stop::TokenLimit);
        assert_eq!(answer.text, "pip install");
        let expected = native_text_shared_request_reads(
            &fixtures,
            &[TOKEN_EMBEDDING_READS[0], GREEDY_EMBEDDING_READS],
            0,
        );
        assert_eq!(&reader.into_inner().requested[3..], expected);
    }

    #[cfg(feature = "inkling2-tokenizer")]
    #[test]
    #[ignore = "requires exact native SQ10 tagged token-step captures"]
    fn native_text_shared_token_prompt_skips_early_prefill_head() {
        use crate::{Generation, Stop};
        let cap = 48 * 256 * 1024;
        let forced_root = PathBuf::from(std::env::var("INKLING_NATIVE_TOKEN_STEP").unwrap());
        let (source, fixtures, forced) = token_step_fixtures(
            &forced_root,
            "d25eb20301bf77f3e5125f08a8763af55b2983664e32c69c25d9b6ceb0603a5b",
            "0e5714058aa7c55746567ad639ffe677805eb1c2c3761d7c8d5b565e157014c6",
        );
        let mut reader = NativeTensorReader::open(source).unwrap();
        let next = reader
            .generate_native_scalar_ids(&[0, 10], 1, 3, cap)
            .unwrap();
        assert_eq!(
            next,
            Generation {
                tokens: vec![forced[1]["winner"][0]],
                stop: Stop::TokenLimit
            }
        );
        let expected = native_text_shared_request_reads(&fixtures, &TOKEN_EMBEDDING_READS, 1);
        assert_eq!(&reader.into_inner().requested[3..], expected);
    }

    #[cfg(feature = "inkling2-tokenizer")]
    #[test]
    #[ignore = "requires exact native SQ10 tagged generated-token captures"]
    fn native_text_observer_aborts_before_feedback_and_next_request_is_fresh() {
        use crate::{Error, Generation, Stop};

        #[derive(Debug)]
        enum ObserverError {
            Model(Error),
            Ended,
        }

        impl From<Error> for ObserverError {
            fn from(error: Error) -> Self {
                Self::Model(error)
            }
        }

        let greedy_root = PathBuf::from(std::env::var("INKLING_NATIVE_GREEDY").unwrap());
        let (source, fixtures, greedy) = token_step_fixtures(
            &greedy_root,
            "a97796119cdd33e1ae909818164217d67dd4ae0f666a3eeffd0dd9d87c3e115f",
            "94947bc9bbe062dce5b91c9f417cbaf60af830cc9143f02c06e590f161634b30",
        );
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 48 * 256 * 1024;
        let header_reads = reader.source.requested.len();
        let mut seen = Vec::new();
        match reader.observe_native_scalar_ids(&[200_058], 2, 3, cap, |id| {
            seen.push(id);
            Ok::<_, ObserverError>(())
        }) {
            Err(ObserverError::Model(Error::Request(_))) => {}
            other => panic!("expected typed validation error, got {other:?}"),
        }
        assert!(seen.is_empty());
        assert_eq!(reader.source.requested.len(), header_reads);

        let stopped = reader.observe_native_scalar_ids(&[0], 2, 3, cap, |id| {
            seen.push(id);
            Err(ObserverError::Ended)
        });
        assert!(matches!(stopped, Err(ObserverError::Ended)));
        assert_eq!(seen, [greedy[0]["winner"][0]]);
        let expected_first =
            native_text_shared_request_reads(&fixtures, &[TOKEN_EMBEDDING_READS[0]], 0);
        assert_eq!(&reader.source.requested[header_reads..], expected_first);

        let after_abort = reader.source.requested.len();
        seen.clear();
        let retry = reader
            .observe_native_scalar_ids(&[0], 2, 3, cap, |id| {
                seen.push(id);
                Ok::<_, ObserverError>(())
            })
            .unwrap();
        assert_eq!(seen, [greedy[0]["winner"][0], greedy[1]["winner"][0]]);
        assert_eq!(
            retry,
            Generation {
                tokens: seen,
                stop: Stop::TokenLimit
            }
        );
        let expected_both = native_text_shared_request_reads(
            &fixtures,
            &[TOKEN_EMBEDDING_READS[0], GREEDY_EMBEDDING_READS],
            0,
        );
        assert_eq!(&reader.into_inner().requested[after_abort..], expected_both);
    }

    #[cfg(feature = "inkling2-tokenizer")]
    #[test]
    #[ignore = "requires the pinned SQ10 raw tokenizer and tagged generated-token captures"]
    fn native_text_utf8_deltas_match_tagged_raw_text_without_extra_reads() {
        use crate::{Error, Stop, inkling2_tokenizer::Inkling2Tokenizer};
        let file = PathBuf::from(std::env::var("INKLING_NATIVE_RAW_TOKENIZER").unwrap());
        let codec = Inkling2Tokenizer::load(&file).unwrap();
        let greedy_root = PathBuf::from(std::env::var("INKLING_NATIVE_GREEDY").unwrap());
        let (source, fixtures, greedy) = token_step_fixtures(
            &greedy_root,
            "a97796119cdd33e1ae909818164217d67dd4ae0f666a3eeffd0dd9d87c3e115f",
            "94947bc9bbe062dce5b91c9f417cbaf60af830cc9143f02c06e590f161634b30",
        );
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 48 * 256 * 1024;
        let result = reader
            .observe_native_scalar_text(
                &codec,
                "!",
                0,
                3,
                cap,
                |_| -> std::result::Result<(), Error> {
                    panic!("no accepted tokens or text deltas at zero output budget")
                },
            )
            .unwrap();
        assert_eq!(result.generation.stop, Stop::TokenLimit);
        assert!(result.text.is_empty());
        assert_eq!(reader.source.requested.len(), 3);
        let mut interrupted = Vec::new();
        let aborted = reader.observe_native_scalar_text(&codec, "!", 2, 3, cap, |delta| {
            interrupted.push(delta.to_owned());
            Err(Error::Request("caller stopped native text deltas"))
        });
        assert!(matches!(
            aborted,
            Err(Error::Request("caller stopped native text deltas"))
        ));
        assert_eq!(interrupted, ["pip"]);
        let first_reads =
            native_text_shared_request_reads(&fixtures, &[TOKEN_EMBEDDING_READS[0]], 0);
        assert_eq!(&reader.source.requested[3..], first_reads);
        let after_abort = reader.source.requested.len();
        let mut deltas = Vec::new();
        let result = reader
            .observe_native_scalar_text(&codec, "!", 2, 3, cap, |delta| {
                deltas.push(delta.to_owned());
                Ok::<(), Error>(())
            })
            .unwrap();
        assert_eq!(
            result.generation.tokens,
            [greedy[0]["winner"][0], greedy[1]["winner"][0]]
        );
        assert_eq!(result.generation.stop, Stop::TokenLimit);
        assert_eq!(deltas, ["pip", " install"]);
        assert_eq!(result.text, "pip install");
        assert_eq!(
            result.text,
            codec.decode(&result.generation.tokens).unwrap()
        );
        let expected = native_text_shared_request_reads(
            &fixtures,
            &[TOKEN_EMBEDDING_READS[0], GREEDY_EMBEDDING_READS],
            0,
        );
        assert_eq!(&reader.into_inner().requested[after_abort..], expected);
    }

    #[cfg(feature = "inkling2-tokenizer")]
    #[test]
    #[ignore = "requires the pinned SQ10 raw tokenizer and tagged generated-token captures"]
    fn native_text_late_read_failure_keeps_prior_delta_and_resets_request() {
        use crate::{Error, Stop, inkling2_tokenizer::Inkling2Tokenizer};
        let file = PathBuf::from(std::env::var("INKLING_NATIVE_RAW_TOKENIZER").unwrap());
        let codec = Inkling2Tokenizer::load(&file).unwrap();
        let root = PathBuf::from(std::env::var("INKLING_NATIVE_GREEDY").unwrap());
        let (mut source, fixtures, greedy) = token_step_fixtures(
            &root,
            "a97796119cdd33e1ae909818164217d67dd4ae0f666a3eeffd0dd9d87c3e115f",
            "94947bc9bbe062dce5b91c9f417cbaf60af830cc9143f02c06e590f161634b30",
        );
        let expected = native_text_shared_request_reads(
            &fixtures,
            &[TOKEN_EMBEDDING_READS[0], GREEDY_EMBEDDING_READS],
            0,
        );
        let tail = *expected.last().unwrap();
        assert_eq!(expected.iter().filter(|r| r.0 == tail.0).count(), 2);
        source.fail_once_at = Some(tail.0);
        source.prior_matching_reads = 1;
        let mut reader = NativeTensorReader::open(source).unwrap();
        let cap = 48 * 256 * 1024;
        let mark = reader.source.requested.len();
        let mut visible = Vec::new();
        let failed = reader.observe_native_scalar_text(&codec, "!", 2, 3, cap, |delta| {
            visible.push(delta.to_owned());
            Ok::<(), Error>(())
        });
        assert!(matches!(failed, Err(Error::Backend(message)) if message.contains("injected")));
        assert_eq!(visible, ["pip"]);
        assert_eq!(&reader.source.requested[mark..], expected);
        assert!(reader.source.fail_once_at.is_none());
        let after_error = reader.source.requested.len();

        let filled = reader
            .observe_native_scalar_text(
                &codec,
                "!",
                2,
                1,
                cap,
                |_| -> std::result::Result<(), Error> {
                    panic!("no output when the prompt fills the context")
                },
            )
            .unwrap();
        assert_eq!(filled.generation.stop, Stop::ContextLimit);
        assert!(filled.generation.tokens.is_empty());
        assert!(filled.text.is_empty());
        assert_eq!(reader.source.requested.len(), after_error);

        let retry = reader
            .generate_native_scalar_text(&codec, "!", 2, 3, cap)
            .unwrap();
        assert_eq!(
            retry.generation.tokens,
            [greedy[0]["winner"][0], greedy[1]["winner"][0]]
        );
        assert_eq!(retry.generation.stop, Stop::TokenLimit);
        assert_eq!(retry.text, "pip install");
        assert_eq!(&reader.into_inner().requested[after_error..], expected);
    }

    #[cfg(feature = "inkling2-tokenizer")]
    fn native_text_shared_request_reads(
        fixtures: &[PrefixFixture],
        embeddings: &[[Range; 3]],
        first_head: usize,
    ) -> Vec<Range> {
        let mut expected: Vec<_> = fixtures
            .iter()
            .flat_map(|f| f.initial.iter().copied())
            .collect();
        for (p, embedding) in embeddings.iter().enumerate() {
            expected.extend_from_slice(embedding);
            expected.extend(fixtures.iter().flat_map(|f| f.reads[p].iter().copied()));
            if p >= first_head {
                expected.extend([(CODA_HEAD_QUERY, 4 * 2304), (CODA_HEAD_NORM, 4 * 2304)]);
                expected.extend((0..CODA_HEAD_TOKENS).step_by(128).map(|id| {
                    (
                        CODA_HEAD_START + (id * CODA_HEAD_ROW) as u64,
                        (CODA_HEAD_TOKENS - id).min(128) * CODA_HEAD_ROW,
                    )
                }));
            }
        }
        expected
    }
}
