//! Validated traversal and cache identities for the pinned Inkling Mini CPU profile.
use super::bad;
use crate::{
    Result,
    gguf::{Index, Metadata},
};

const PHYSICAL: u8 = 24;
const CORE_START: u8 = 6;
const CORE_END: u8 = 18;
const CORE_LEN: u8 = CORE_END - CORE_START;
const PASSES: u8 = 3;
const BLOCK: u8 = 6;
const CODA: u8 = CORE_START + CORE_LEN * PASSES;
const N: u8 = CODA + PHYSICAL - CORE_END;
const PATTERN: &str = "inkling2_loop.attention.sliding_window_pattern";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Prelude,
    /// Zero-based core pass; pass zero has no controller messages.
    Core {
        pass: u8,
    },
    Coda,
}

/// The two K/V cache pools use separately numbered slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheSlot {
    Sliding(u8),
    Global(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visit {
    /// Index of the causal visit, also the separate ShortConv history identity.
    pub virtual_index: u8,
    pub physical_layer: u8,
    pub phase: Phase,
    pub cache: CacheSlot,
}

impl Visit {
    /// The previous pass is captured and the prelude state restored before this visit.
    pub fn resets_core(self) -> bool {
        self.physical_layer == CORE_START && self.uses_previous_pass_messages()
    }

    pub fn uses_previous_pass_messages(self) -> bool {
        matches!(self.phase, Phase::Core { pass: 1.. })
    }

    /// At block boundaries the old current is saved instead of added to attention.
    pub fn saves_boundary(self) -> bool {
        self.physical_layer.is_multiple_of(BLOCK)
    }
}

pub struct CpuVisitSchedule {
    visits: [Visit; N as usize],
}

/// Validate the observed Mini loop geometry and the whole sliding/global pattern.
/// This planner does not guess layouts for other checkpoints.
pub(super) fn validate_profile(index: &Index) -> Result<&[bool]> {
    if index.architecture() != Some("inkling2_loop") {
        return Err(bad("expected the Inkling loop CPU profile"));
    }
    for (key, expected) in [
        ("block_count", PHYSICAL),
        ("loop.start", CORE_START),
        ("loop.end", CORE_END),
        ("loop.count", PASSES),
        ("attn_res.block_size", BLOCK),
    ] {
        let key = format!("inkling2_loop.{key}");
        if index.metadata.get(&key) != Some(&Metadata::U32(u32::from(expected))) {
            return Err(bad(format_args!("unsupported CPU schedule metadata {key}")));
        }
    }
    index
        .metadata_bool_array(PATTERN)
        .filter(|p| p.len() == PHYSICAL as usize)
        .filter(|p| {
            p.iter()
                .enumerate()
                .all(|(layer, &sliding)| sliding != (layer + 1).is_multiple_of(BLOCK as usize))
        })
        .ok_or_else(|| bad("unsupported CPU schedule sliding/global pattern"))
}

impl CpuVisitSchedule {
    pub fn bind(index: &Index) -> Result<Self> {
        let pattern = validate_profile(index)?;
        let mut sliding = 0;
        let mut global = 0;
        let visits = std::array::from_fn(|virtual_index| {
            let v = virtual_index as u8;
            let (physical_layer, phase) = if v < CORE_START {
                (v, Phase::Prelude)
            } else if v < CODA {
                let offset = v - CORE_START;
                (
                    CORE_START + offset % CORE_LEN,
                    Phase::Core {
                        pass: offset / CORE_LEN,
                    },
                )
            } else {
                (CORE_END + v - CODA, Phase::Coda)
            };
            let cache = if pattern[physical_layer as usize] {
                let slot = CacheSlot::Sliding(sliding);
                sliding += 1;
                slot
            } else {
                let slot = CacheSlot::Global(global);
                global += 1;
                slot
            };
            Visit {
                virtual_index: v,
                physical_layer,
                phase,
                cache,
            }
        });
        Ok(Self { visits })
    }

    pub fn visits(&self) -> &[Visit; N as usize] {
        &self.visits
    }

    pub fn coda(&self) -> &[Visit; (PHYSICAL - CORE_END) as usize] {
        self.visits[CODA as usize..]
            .try_into()
            .expect("fixed checked coda extent")
    }

    /// Final depth mix follows the causal visits and has no cache slot of its own.
    pub fn output_index(&self) -> u8 {
        N
    }
}
