//! The `counter_build=off` carrier: the same surface as `cuda/metrics.rs` with
//! no state and no work.
//!
//! The counter feature is a compile-time switch, so this is the build that
//! carries any timing statement when the instrumentation cost turns out not to
//! be small (design Sec. 8.4). The call sites in `src/cuda.rs` and
//! `src/cuda/pipeline.rs` do not change between the two files: that is the
//! point, so the off build cannot drift from the counted one.

use crate::Counters;

/// No state. Every method is a pass-through and every snapshot is zero.
pub(crate) struct CudaCounters;

impl CudaCounters {
    pub(crate) const fn new() -> Self {
        Self
    }

    pub(crate) const fn snapshot(&self) -> Counters {
        Counters {
            launches: 0,
            launch_failures: 0,
            syncs: 0,
            h2d_copies: 0,
            h2d_bytes: 0,
            dtoh_copies: 0,
            dtoh_bytes: 0,
            alloc_calls: 0,
            alloc_bytes: 0,
            scratch_bytes: 0,
            reduction_scratch_bytes: 0,
        }
    }

    pub(super) fn launch<T, E>(
        &self,
        result: std::result::Result<T, E>,
    ) -> std::result::Result<T, E> {
        result
    }

    pub(super) fn synchronize<T, E>(
        &self,
        result: std::result::Result<T, E>,
    ) -> std::result::Result<T, E> {
        result
    }

    pub(super) fn upload<T, E>(
        &self,
        result: std::result::Result<T, E>,
        _bytes: usize,
    ) -> std::result::Result<T, E> {
        result
    }

    pub(super) fn download<T, E>(
        &self,
        result: std::result::Result<T, E>,
        _bytes: usize,
    ) -> std::result::Result<T, E> {
        result
    }

    pub(super) fn allocate(&self, _slots: usize, _elem: usize, _scratch: bool) {}
}
