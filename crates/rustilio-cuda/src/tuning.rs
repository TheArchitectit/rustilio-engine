//! Runtime kernel tuning. The default is chosen from device VRAM, and every
//! choice can be overridden by settings or environment.

/// Which Q6_K projection kernel a path uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelChoice {
    /// Pick from device VRAM and the path (decode or prefill).
    Auto,
    /// One launch with an in-block ordered slice reduction.
    Fused,
    /// Separate partial and reduction launches.
    Split,
}

impl KernelChoice {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "auto" => Some(Self::Auto),
            "fused" => Some(Self::Fused),
            "split" => Some(Self::Split),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Fused => "fused",
            Self::Split => "split",
        }
    }
}

/// Requested tuning. `Auto` fields are resolved against the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CudaTuning {
    pub decode: KernelChoice,
    pub prefill: KernelChoice,
    /// 0 means the kernel's default slice count.
    pub chunks: u32,
}

impl Default for CudaTuning {
    fn default() -> Self {
        Self {
            decode: KernelChoice::Auto,
            prefill: KernelChoice::Auto,
            chunks: 0,
        }
    }
}

/// The resolved choices a backend runs with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedTuning {
    pub decode_fused: bool,
    pub prefill_fused: bool,
    pub chunks: u32,
}

impl ResolvedTuning {
    /// Slice count for a projection with `blocks` super-blocks.
    pub fn chunks_for(self, blocks: usize) -> u32 {
        let auto = blocks.clamp(1, 32) as u32;
        if self.chunks == 0 {
            auto
        } else {
            blocks.clamp(1, self.chunks as usize) as u32
        }
    }
}

impl CudaTuning {
    /// Apply environment overrides on top of settings. An explicit `auto` or
    /// zero in the environment leaves the settings value in place.
    pub fn with_env(self) -> Result<Self, String> {
        let env = Self::from_env()?;
        Ok(Self {
            decode: if env.decode == KernelChoice::Auto {
                self.decode
            } else {
                env.decode
            },
            prefill: if env.prefill == KernelChoice::Auto {
                self.prefill
            } else {
                env.prefill
            },
            chunks: if env.chunks == 0 {
                self.chunks
            } else {
                env.chunks
            },
        })
    }

    /// Resolve against total device memory. Below 3 GiB the decode path uses
    /// the fused kernel because it removes the partial allocation and a launch
    /// per projection. At the measured 3.61 GiB laptop cell the split path is
    /// faster, so 3 GiB and above keeps split; the threshold is a policy
    /// boundary, not a claim about unmeasured cards. Prefill keeps the split
    /// path on every size because its batch already saturates the device and
    /// the extra slice parallelism wins.
    pub fn resolve(self, total_vram: u64) -> ResolvedTuning {
        let small = total_vram < 3 * (1 << 30);
        let decode_fused = match self.decode {
            KernelChoice::Auto => small,
            KernelChoice::Fused => true,
            KernelChoice::Split => false,
        };
        let prefill_fused = match self.prefill {
            KernelChoice::Auto => false,
            KernelChoice::Fused => true,
            KernelChoice::Split => false,
        };
        ResolvedTuning {
            decode_fused,
            prefill_fused,
            chunks: self.chunks.min(32),
        }
    }

    /// Read `RUSTILIO_Q6K_DECODE`, `RUSTILIO_Q6K_PREFILL` and
    /// `RUSTILIO_Q6K_CHUNKS`. Invalid values are refused, not ignored.
    pub fn from_env() -> Result<Self, String> {
        let mut tuning = Self::default();
        if let Ok(value) = std::env::var("RUSTILIO_Q6K_DECODE") {
            tuning.decode = KernelChoice::parse(&value)
                .ok_or("RUSTILIO_Q6K_DECODE must be auto, fused or split")?;
        }
        if let Ok(value) = std::env::var("RUSTILIO_Q6K_PREFILL") {
            tuning.prefill = KernelChoice::parse(&value)
                .ok_or("RUSTILIO_Q6K_PREFILL must be auto, fused or split")?;
        }
        if let Ok(value) = std::env::var("RUSTILIO_Q6K_CHUNKS") {
            tuning.chunks = value
                .parse::<u32>()
                .ok()
                .filter(|v| *v <= 32)
                .ok_or("RUSTILIO_Q6K_CHUNKS must be 0 to 32")?;
        }
        Ok(tuning)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_uses_vram_for_decode_and_keeps_prefill_split() {
        let small = CudaTuning::default().resolve(2 * (1 << 30));
        assert!(small.decode_fused);
        assert!(!small.prefill_fused);
        // The measured laptop reports 3.61 GiB through CUDA; it must use the
        // split decode path that won the same-cell A/B.
        let laptop = CudaTuning::default().resolve(3_875_274_752);
        assert!(!laptop.decode_fused);
        assert!(!laptop.prefill_fused);
        let large = CudaTuning::default().resolve(16 * (1 << 30));
        assert!(!large.decode_fused);
        assert!(!large.prefill_fused);
    }

    #[test]
    fn explicit_choices_are_never_changed_by_vram() {
        let tuning = CudaTuning {
            decode: KernelChoice::Fused,
            prefill: KernelChoice::Split,
            chunks: 7,
        };
        for vram in [1, 4, 16, 48] {
            let resolved = tuning.resolve(vram * (1 << 30));
            assert!(resolved.decode_fused);
            assert!(!resolved.prefill_fused);
            assert_eq!(resolved.chunks_for(32), 7);
            assert_eq!(resolved.chunks_for(4), 4);
        }
    }
}
