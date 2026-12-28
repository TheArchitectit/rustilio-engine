use super::*;

/// Codecs the manifest can size. Membership is pinned to block geometry the
/// engine already carries in [`crate::quant_codecs`]; a codec without a pinned
/// block size (for example `IQ2_XXS`, which appears in both target packs but has
/// no constants here) is rejected instead of being guessed.
#[allow(non_camel_case_types)] // GGML spelling: `Q4_K`, not `Q4k`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Q2_0,
    Q2_K,
    Q3_K,
    Q4_K,
    Iq2Xs,
    Iq1S,
    Iq1M,
}

impl Codec {
    /// Every codec the manifest accepts, in stable order.
    pub const ALL: [Self; 7] = [
        Self::Q2_0,
        Self::Q2_K,
        Self::Q3_K,
        Self::Q4_K,
        Self::Iq2Xs,
        Self::Iq1S,
        Self::Iq1M,
    ];

    /// The manifest spelling. Case-sensitive: `Q4_K`, not `q4_k`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Q2_0 => "Q2_0",
            Self::Q2_K => "Q2_K",
            Self::Q3_K => "Q3_K",
            Self::Q4_K => "Q4_K",
            Self::Iq2Xs => "IQ2_XS",
            Self::Iq1S => "IQ1_S",
            Self::Iq1M => "IQ1_M",
        }
    }

    /// Exact, case-sensitive lookup.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|codec| codec.name() == name)
    }

    /// Values encoded by one block of this codec.
    pub fn block_values(self) -> usize {
        match self {
            // Q2_0 is the one 64-value codec here (GGML QK2_0).
            Self::Q2_0 => crate::quant_codecs::QK2_0,
            _ => crate::quant_codecs::QK_K,
        }
    }

    /// Bytes one block occupies, from the engine's pinned GGML constants.
    pub fn block_bytes(self) -> usize {
        match self {
            Self::Q2_0 => crate::quant_codecs::Q2_0_BLOCK_BYTES,
            Self::Q2_K => crate::quant_codecs::Q2_K_BLOCK_BYTES,
            Self::Q3_K => crate::quant_codecs::Q3_K_BLOCK_BYTES,
            Self::Q4_K => crate::quant_codecs::Q4_K_BLOCK_BYTES,
            Self::Iq2Xs => crate::quant_codecs::IQ2_XS_BLOCK_BYTES,
            Self::Iq1S => crate::quant_codecs::IQ1_S_BLOCK_BYTES,
            Self::Iq1M => crate::quant_codecs::IQ1_M_BLOCK_BYTES,
        }
    }

    /// Encoded byte length of one shard slice, or `None` when a tensor slice is
    /// not a whole number of blocks. A shard range is bank-aligned by
    /// construction, so this is only reachable through a caller-built geometry
    /// that skipped validation; the per-tensor check is here because block
    /// alignment is a property of each tensor's rows, not of their sum.
    pub fn encoded_bytes(self, hidden: usize, start: usize, end: usize) -> Option<usize> {
        let per_tensor = end.checked_sub(start)?.checked_mul(hidden)?;
        let per_block = self.block_values();
        if per_block == 0 || !per_tensor.is_multiple_of(per_block) {
            return None;
        }
        let values = per_tensor.checked_mul(TENSORS)?;
        (values / per_block).checked_mul(self.block_bytes())
    }
}

/// What the caller believes it is binding. Both dimensions and the target name
/// are compared against the manifest, so a correctly shaped manifest for the
/// other dense target is refused instead of being accepted for coinciding
/// arithmetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry<'a> {
    pub target: &'a str,
    pub hidden: usize,
    pub intermediate: usize,
}
