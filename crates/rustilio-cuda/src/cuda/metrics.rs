//! Device-side counter carrier for `Cuda` (design Sec. 3.1).
//!
//! One increment site per counter class, all in the backend: the
//! `clone_htod` uploads, the `memcpy_dtoh` downloads, the device allocations
//! (zeroed or written-before-read), the explicit synchronizations and the
//! kernel launches of `src/cuda.rs`, plus the device calls the per-request
//! workspace makes in `src/cuda/pipeline.rs`. Sites call the `Cuda` helpers in
//! `src/cuda.rs`; nothing else touches these fields. The counters do not count
//! the zeroing memsets an allocation may perform.
//!
//! Counting is `Relaxed`: no counter orders against another, and the run reads
//! them only between requests. The counters never feed a value back into a
//! computation, so an exact count cannot change an output byte.

use crate::Counters;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Cumulative device counters for one `Cuda` instance.
pub(crate) struct CudaCounters {
    launches: AtomicU64,
    launch_failures: AtomicU64,
    syncs: AtomicU64,
    h2d_copies: AtomicU64,
    h2d_bytes: AtomicU64,
    dtoh_copies: AtomicU64,
    dtoh_bytes: AtomicU64,
    alloc_calls: AtomicU64,
    alloc_bytes: AtomicU64,
    scratch_bytes: AtomicU64,
    reduction_scratch_bytes: AtomicU64,
}

impl CudaCounters {
    pub(crate) const fn new() -> Self {
        Self {
            launches: AtomicU64::new(0),
            launch_failures: AtomicU64::new(0),
            syncs: AtomicU64::new(0),
            h2d_copies: AtomicU64::new(0),
            h2d_bytes: AtomicU64::new(0),
            dtoh_copies: AtomicU64::new(0),
            dtoh_bytes: AtomicU64::new(0),
            alloc_calls: AtomicU64::new(0),
            alloc_bytes: AtomicU64::new(0),
            scratch_bytes: AtomicU64::new(0),
            reduction_scratch_bytes: AtomicU64::new(0),
        }
    }

    pub(crate) fn snapshot(&self) -> Counters {
        Counters {
            launches: self.launches.load(Relaxed),
            launch_failures: self.launch_failures.load(Relaxed),
            syncs: self.syncs.load(Relaxed),
            h2d_copies: self.h2d_copies.load(Relaxed),
            h2d_bytes: self.h2d_bytes.load(Relaxed),
            dtoh_copies: self.dtoh_copies.load(Relaxed),
            dtoh_bytes: self.dtoh_bytes.load(Relaxed),
            alloc_calls: self.alloc_calls.load(Relaxed),
            alloc_bytes: self.alloc_bytes.load(Relaxed),
            scratch_bytes: self.scratch_bytes.load(Relaxed),
            reduction_scratch_bytes: self.reduction_scratch_bytes.load(Relaxed),
        }
    }

    /// A launch counts once whether it returned `Ok` or `Err`; the failure is
    /// also counted before the error propagates.
    pub(super) fn launch<T, E>(
        &self,
        result: std::result::Result<T, E>,
    ) -> std::result::Result<T, E> {
        match result {
            Ok(value) => {
                self.launches.fetch_add(1, Relaxed);
                Ok(value)
            }
            Err(err) => {
                self.launch_failures.fetch_add(1, Relaxed);
                Err(err)
            }
        }
    }

    /// An explicit `synchronize` counts whether or not it succeeded.
    pub(super) fn synchronize<T, E>(
        &self,
        result: std::result::Result<T, E>,
    ) -> std::result::Result<T, E> {
        self.syncs.fetch_add(1, Relaxed);
        result
    }

    /// A host→device copy counts as the call plus its byte length; a copy that
    /// failed still moved (or attempted) those bytes, so it is counted too.
    pub(super) fn upload<T, E>(
        &self,
        result: std::result::Result<T, E>,
        bytes: usize,
    ) -> std::result::Result<T, E> {
        self.h2d_copies.fetch_add(1, Relaxed);
        self.h2d_bytes.fetch_add(bytes as u64, Relaxed);
        result
    }

    pub(super) fn download<T, E>(
        &self,
        result: std::result::Result<T, E>,
        bytes: usize,
    ) -> std::result::Result<T, E> {
        self.dtoh_copies.fetch_add(1, Relaxed);
        self.dtoh_bytes.fetch_add(bytes as u64, Relaxed);
        result
    }

    /// Every device allocation, zeroed or written-before-read; `scratch`
    /// marks the per-call intermediate storage and adds it to the two scratch
    /// figures as well.
    pub(super) fn allocate(&self, slots: usize, elem: usize, scratch: bool) {
        let bytes = (slots as u64).saturating_mul(elem as u64);
        self.alloc_calls.fetch_add(1, Relaxed);
        self.alloc_bytes.fetch_add(bytes, Relaxed);
        if scratch {
            self.scratch_bytes.fetch_add(bytes, Relaxed);
            self.reduction_scratch_bytes.fetch_add(bytes, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The counter seam without a device: every increment site the backend has
    /// funnels through these four calls, so this is the arithmetic a device run
    /// reports, exercised offline.
    #[test]
    fn every_class_counts_and_a_failure_is_not_a_launch() {
        let counters = CudaCounters::new();
        assert_eq!(counters.snapshot(), Counters::default());

        let ok: std::result::Result<(), &str> = counters.launch(Ok(()));
        assert!(ok.is_ok());
        let failed: std::result::Result<(), &str> = counters.launch(Err("driver refused"));
        assert!(failed.is_err());
        let _ = counters.synchronize::<(), &str>(Ok(()));
        let _ = counters.upload::<(), &str>(Err("denied"), 2048);
        let _ = counters.download::<(), &str>(Ok(()), 4096);
        counters.allocate(2048, 4, false);
        // The two checked_mul sites: one partial per (row, chunk), f32.
        counters.allocate(128 * 8, 4, true);

        let snapshot = counters.snapshot();
        assert_eq!(snapshot.launches, 1);
        assert_eq!(snapshot.launch_failures, 1);
        assert_eq!(snapshot.syncs, 1);
        assert_eq!(snapshot.h2d_copies, 1);
        assert_eq!(snapshot.h2d_bytes, 2048);
        assert_eq!(snapshot.dtoh_copies, 1);
        assert_eq!(snapshot.dtoh_bytes, 4096);
        assert_eq!(snapshot.alloc_calls, 2);
        assert_eq!(snapshot.alloc_bytes, 8192 + 4096);
        assert_eq!(
            snapshot.scratch_bytes, 4096,
            "only the partials are scratch"
        );
        assert_eq!(
            snapshot.reduction_scratch_bytes, 4096,
            "rows*chunks*4 is the reduction control"
        );
    }
}
