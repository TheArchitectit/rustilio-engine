//! Exact-range, bounded first-fit retention for native repeated-layer data.

use std::{collections::HashMap, ops::Range};

use crate::Result;

use super::{
    Kind, NativeIndex, invalid,
    loop_controller::{CORE_END, CORE_START},
};

pub const MAX_STATIC_CACHE_PAYLOAD_BYTES: usize = 512 * 1024 * 1024;
const MAX_STATIC_CACHE_RANGES: usize = 4096;
const MAX_STATIC_CACHE_ENTRIES: usize = 4096;
const LAYER_PREFIX: &str = "model.llm.layers.";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NativeStaticCacheStats {
    pub hits: u64,
    pub hit_bytes: u64,
    pub entries: usize,
    pub payload_bytes: usize,
}

pub(super) struct StaticReadCache {
    ranges: Vec<Range<u64>>,
    windows: HashMap<(u64, usize), Vec<u8>>,
    cap: usize,
    stats: NativeStaticCacheStats,
}

fn repeated_layer_tensor(name: &str) -> bool {
    let Some((layer, tensor)) = name
        .strip_prefix(LAYER_PREFIX)
        .and_then(|rest| rest.split_once('.'))
    else {
        return false;
    };
    !tensor.is_empty()
        && !layer.starts_with('0')
        && layer.bytes().all(|byte| byte.is_ascii_digit())
        && layer
            .parse::<usize>()
            .is_ok_and(|layer| (CORE_START..CORE_END).contains(&layer))
}

impl StaticReadCache {
    pub(super) fn from_index(index: &NativeIndex, cap: usize) -> Result<Self> {
        if cap > MAX_STATIC_CACHE_PAYLOAD_BYTES {
            return Err(invalid("native static cache payload exceeds 512 MiB"));
        }
        if !matches!(index.kind, Kind::Text { .. }) || !index.scalar_controller_profile {
            return Err(invalid(
                "native static cache requires the tagged scalar text profile",
            ));
        }
        let section = &index.header.sections[1];
        let mut ranges = Vec::new();
        let count = index
            .tensors
            .iter()
            .filter(|t| repeated_layer_tensor(&t.name))
            .count();
        if count == 0 || count > MAX_STATIC_CACHE_RANGES {
            return Err(invalid("native static cache tensor count outside limit"));
        }
        ranges
            .try_reserve_exact(count)
            .map_err(|_| invalid("could not allocate native static cache index"))?;
        for tensor in index
            .tensors
            .iter()
            .filter(|t| repeated_layer_tensor(&t.name))
        {
            // The parsed native index already proved all tensor ends lie
            // inside disjoint Section 1 ranges, and Section 1 is in the file.
            let at = section.offset + tensor.offset;
            ranges.push(at..at + tensor.bytes);
        }
        ranges.sort_unstable_by_key(|range| range.start);
        Ok(Self::new(ranges, cap))
    }

    fn new(ranges: Vec<Range<u64>>, cap: usize) -> Self {
        Self {
            ranges,
            windows: HashMap::new(),
            cap,
            stats: NativeStaticCacheStats::default(),
        }
    }

    pub(super) fn stats(&self) -> NativeStaticCacheStats {
        self.stats
    }

    pub(super) fn read_with(
        &mut self,
        at: u64,
        out: &mut [u8],
        load: impl FnOnce(u64, &mut [u8]) -> Result<()>,
    ) -> Result<()> {
        if !self.copy_hit(at, out) {
            load(at, out)?;
            self.retain(at, out);
        }
        Ok(())
    }

    fn copy_hit(&mut self, at: u64, out: &mut [u8]) -> bool {
        let Some(saved) = self.windows.get(&(at, out.len())) else {
            return false;
        };
        out.copy_from_slice(saved);
        self.stats.hits = self.stats.hits.saturating_add(1);
        self.stats.hit_bytes = self.stats.hit_bytes.saturating_add(out.len() as u64);
        true
    }

    /// Only call after the entire original exact read has succeeded. Cache
    /// insertion is best effort; allocation failure is an ordinary miss.
    fn retain(&mut self, at: u64, bytes: &[u8]) {
        if bytes.is_empty()
            || bytes.len() > self.cap - self.stats.payload_bytes
            || self.stats.entries == MAX_STATIC_CACHE_ENTRIES
        {
            return;
        }
        let Some(end) = at.checked_add(bytes.len() as u64) else {
            return;
        };
        let i = self.ranges.partition_point(|range| range.start <= at);
        if i == 0 || end > self.ranges[i - 1].end {
            return;
        }
        let key = (at, bytes.len());
        if self.windows.contains_key(&key) || self.windows.try_reserve(1).is_err() {
            return;
        }
        let mut copy = Vec::new();
        if copy.try_reserve_exact(bytes.len()).is_err() {
            return;
        }
        copy.extend_from_slice(bytes);
        self.windows.insert(key, copy);
        self.stats.entries += 1;
        self.stats.payload_bytes += bytes.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_layer_tensor_prefix_is_exact() {
        for layer in CORE_START..CORE_END {
            assert!(repeated_layer_tensor(&format!(
                "model.llm.layers.{layer}.attn.q_proj.weight"
            )));
        }
        for name in [
            "model.llm.attn_res.attn_queries.6",
            "model.llm.layers.5.attn.q_proj.weight",
            "model.llm.layers.18.attn.q_proj.weight",
            "model.llm.layers.06.attn.q_proj.weight",
            "model.llm.layers.+6.attn.q_proj.weight",
            "model.llm.layers.6.",
            "model.llm.layers.6",
        ] {
            assert!(!repeated_layer_tensor(name), "{name}");
        }
    }

    #[test]
    fn entry_count_is_bounded_independently_of_raw_bytes() {
        let limit = MAX_STATIC_CACHE_ENTRIES as u64;
        let mut cache = StaticReadCache::new(
            vec![0..limit, limit..limit + 2],
            2 * MAX_STATIC_CACHE_ENTRIES,
        );
        for at in 0..=limit {
            cache.retain(at, &[1]);
        }
        assert_eq!(cache.stats().entries, MAX_STATIC_CACHE_ENTRIES);
        assert_eq!(cache.stats().payload_bytes, MAX_STATIC_CACHE_ENTRIES);
        assert!(!cache.copy_hit(limit, &mut [0]));
        assert!(cache.copy_hit(0, &mut [0]));
    }

    #[test]
    fn a_partial_backend_failure_is_never_admitted() {
        let mut cache = StaticReadCache::new(vec![4..8, 9..12], 4);
        let mut out = [0; 4];
        let err = cache
            .read_with(4, &mut out, |_, out| {
                out[0] = 99;
                Err(invalid("synthetic late read failure"))
            })
            .unwrap_err();
        assert!(err.to_string().contains("synthetic late read failure"));
        assert_eq!(cache.stats(), NativeStaticCacheStats::default());
        cache
            .read_with(4, &mut out, |pos, out| {
                assert_eq!(pos, 4);
                out.copy_from_slice(&[1, 2, 3, 4]);
                Ok(())
            })
            .unwrap();
        assert_eq!(cache.stats().payload_bytes, 4);
        out.fill(0);
        cache
            .read_with(4, &mut out, |_, _| {
                panic!("cache hit should not read again")
            })
            .unwrap();
        assert_eq!(out, [1, 2, 3, 4]);
    }

    #[test]
    fn exact_windows_first_fit_never_exceed_payload_or_cross_tensor_extent() {
        let mut cache = StaticReadCache::new(vec![4..8, 8..12, 20..24], 5);
        cache.retain(7, &[9, 9]); // crosses even adjacent tensors
        cache.retain(0, &[8]);
        cache.retain(u64::MAX, &[7]);
        cache.retain(4, &[1, 2, 3]);
        cache.retain(8, &[4, 5, 6]); // does not fit, no eviction
        cache.retain(8, &[4, 5]);
        cache.retain(4, &[9, 9, 9]); // cannot replace an accepted entry
        cache.retain(20, &[7]);
        let mut out = [0; 3];
        assert!(cache.copy_hit(4, &mut out));
        assert_eq!(out, [1, 2, 3]);
        assert!(!cache.copy_hit(4, &mut out[..2]));
        assert!(!cache.copy_hit(8, &mut out));
        assert!(cache.copy_hit(8, &mut out[..2]));
        assert_eq!(out[..2], [4, 5]);
        assert_eq!(
            cache.stats(),
            NativeStaticCacheStats {
                hits: 2,
                hit_bytes: 5,
                entries: 2,
                payload_bytes: 5
            }
        );
    }
}
