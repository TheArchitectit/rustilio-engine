//! Per-operator profiling counters and the snapshot/diff recorder.
//!
//! Design: `perf-plan/0001-profiling-baseline-design.md` Sec. 3–Sec. 4. Each counter
//! class has exactly one increment site, inside the backend
//! (`src/cuda/metrics.rs`); this module carries the snapshot a backend answers,
//! and the operator-level diff the call sites that own an operator name take
//! around one backend call.
//!
//! Two switches, and they are different things:
//!
//! - the `cuda-counters` feature compiles the device counters in or out
//!   (`counter_build=on|off` in every row). Out, the carrier is a no-op with the
//!   same method surface, so the sites read identically and cost nothing;
//! - `RUSTILIO_PROFILE=1` turns recording on at run time (the design's "only
//!   when verbosity is on"). Off, [`guard`] allocates nothing, formats nothing
//!   and reads no clock.
//!
//! Neither switch may change an output: counters are observed, never fed back.
//! A row that cannot answer is `-`, never `0`; the harness prints no `PROFILE`
//! row at all when `counter_build=off`, because a zeroed row would be a claim.

use std::cell::RefCell;
use std::time::{Duration, Instant};

/// One observed snapshot of the counters a backend keeps.
///
/// `syncs` counts explicit synchronizations only. `memcpy_dtoh` blocks too, so
/// `syncs` and `dtoh_copies` are reported side by side and never summed into a
/// single "sync cost" figure — that separation is the contract.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    pub launches: u64,
    pub launch_failures: u64,
    pub syncs: u64,
    pub h2d_copies: u64,
    pub h2d_bytes: u64,
    pub dtoh_copies: u64,
    pub dtoh_bytes: u64,
    pub alloc_calls: u64,
    pub alloc_bytes: u64,
    /// The subset of `alloc_bytes` that is per-call intermediate storage, not
    /// the returned output.
    pub scratch_bytes: u64,
    /// One partial per `(row, chunk)`; the allocation is the counter and the
    /// `rows * chunks * 4` formula is only the sanity check.
    pub reduction_scratch_bytes: u64,
}

impl Counters {
    /// `self` minus `before`, field by field. A counter that went backwards is a
    /// different backend or a reset, so it saturates rather than wrapping.
    pub fn since(&self, before: &Self) -> Self {
        fn sub(now: u64, before: u64) -> u64 {
            now.saturating_sub(before)
        }
        Self {
            launches: sub(self.launches, before.launches),
            launch_failures: sub(self.launch_failures, before.launch_failures),
            syncs: sub(self.syncs, before.syncs),
            h2d_copies: sub(self.h2d_copies, before.h2d_copies),
            h2d_bytes: sub(self.h2d_bytes, before.h2d_bytes),
            dtoh_copies: sub(self.dtoh_copies, before.dtoh_copies),
            dtoh_bytes: sub(self.dtoh_bytes, before.dtoh_bytes),
            alloc_calls: sub(self.alloc_calls, before.alloc_calls),
            alloc_bytes: sub(self.alloc_bytes, before.alloc_bytes),
            scratch_bytes: sub(self.scratch_bytes, before.scratch_bytes),
            reduction_scratch_bytes: sub(
                self.reduction_scratch_bytes,
                before.reduction_scratch_bytes,
            ),
        }
    }

    /// The fixed-key part of every row, shared by the request and operator
    /// lines; the caller appends the interval keys it owns.
    pub fn line(&self) -> String {
        format!(
            "launches={} launch_failures={} syncs={} h2d_copies={} h2d_bytes={} dtoh_copies={} dtoh_bytes={} alloc_calls={} alloc_bytes={} scratch_bytes={} reduction_scratch_bytes={}",
            self.launches,
            self.launch_failures,
            self.syncs,
            self.h2d_copies,
            self.h2d_bytes,
            self.dtoh_copies,
            self.dtoh_bytes,
            self.alloc_calls,
            self.alloc_bytes,
            self.scratch_bytes,
            self.reduction_scratch_bytes
        )
    }

    /// Accumulate another interval's counters, for a per-request total.
    pub fn add(&mut self, other: &Self) {
        self.launches += other.launches;
        self.launch_failures += other.launch_failures;
        self.syncs += other.syncs;
        self.h2d_copies += other.h2d_copies;
        self.h2d_bytes += other.h2d_bytes;
        self.dtoh_copies += other.dtoh_copies;
        self.dtoh_bytes += other.dtoh_bytes;
        self.alloc_calls += other.alloc_calls;
        self.alloc_bytes += other.alloc_bytes;
        self.scratch_bytes += other.scratch_bytes;
        self.reduction_scratch_bytes += other.reduction_scratch_bytes;
    }
}

/// What a resolved weight tile is: the label is the operator, this is its form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpKind {
    /// Q6_K rows reduced on the device from the packed layout.
    Q6K,
    /// Rows decoded to F32 before the backend call.
    F32,
    /// Tiles already resident on the device.
    Resident,
    /// A retained packed device handle.
    Packed,
}

impl OpKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Q6K => "Q6K",
            Self::F32 => "F32",
            Self::Resident => "resident",
            Self::Packed => "packed",
        }
    }
}

/// The operator name one frame up from the backend, built without allocating.
#[derive(Clone, Copy, Debug)]
pub struct OpLabel {
    layer: Option<u32>,
    suffix: &'static str,
}

impl OpLabel {
    /// A decoder projection: `blk.<layer>.<suffix>`.
    pub const fn layer(layer: u32, suffix: &'static str) -> Self {
        Self {
            layer: Some(layer),
            suffix,
        }
    }

    /// A tensor outside the block stack, such as the tied head.
    pub const fn named(suffix: &'static str) -> Self {
        Self {
            layer: None,
            suffix,
        }
    }

    /// Formatted only while recording, so the off path formats nothing.
    pub fn render(self) -> String {
        match self.layer {
            Some(layer) => format!("blk.{layer}.{}", self.suffix),
            None => self.suffix.to_string(),
        }
    }
}

/// One aggregated operator row: every call of one `(op, kind, shape)` since the
/// last [`take_ops`].
#[derive(Clone, Debug)]
pub struct OpRecord {
    pub op: String,
    pub kind: &'static str,
    pub rows: u32,
    pub cols: u32,
    pub calls: u64,
    pub counters: Counters,
    /// Bytes the operator requested from the artifact: `packed.len()` for Q6_K,
    /// `row_bytes * count` for decoded rows.
    pub packed_bytes: u64,
    pub elapsed: Duration,
}

impl OpRecord {
    /// The fixed-key body of one `PROFILE_OP` row; the caller prefixes the
    /// request and interval keys.
    pub fn body(&self) -> String {
        format!(
            "op={} kind={} shape={}x{} calls={} {} packed_bytes={} ms={:.3}",
            self.op,
            self.kind,
            self.rows,
            self.cols,
            self.calls,
            self.counters.line(),
            self.packed_bytes,
            self.elapsed.as_secs_f64() * 1e3
        )
    }
}

/// Whether the device counters were compiled in (`counter_build=on|off`).
pub const fn compiled() -> bool {
    cfg!(feature = "cuda-counters")
}

/// Whether this run records operator rows: compiled counters plus the verbosity
/// variable. False is the default in the suite, so nothing is recorded there.
///
/// The variable is read once per process, not once per guard: the sites run
/// thousands of times per prefill and an environment lookup per site would be
/// the largest thing this instrumentation did.
pub fn recording() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    compiled()
        && *ENABLED
            .get_or_init(|| std::env::var_os("RUSTILIO_PROFILE").is_some_and(|value| value == "1"))
}

/// The name the rows carry for the compiled state.
pub fn counter_build() -> &'static str {
    if compiled() { "on" } else { "off" }
}

thread_local! {
    /// Request-scoped operator rows. The served path is single-threaded
    /// (`Rc<RefCell<..>>` throughout the residency tier), so the thread that
    /// takes the snapshot is the thread that owns the row.
    static RECORDER: RefCell<Vec<OpRecord>> = const { RefCell::new(Vec::new()) };
}

/// The recording window around one backend call. Dropping it records the delta
/// and the elapsed time, so no early `?` can silently lose a snapshot.
pub struct OpGuard<'a> {
    /// `Some` exactly while recording; the borrow keeps the backend alive for
    /// the call the guard covers.
    window: Option<(Counters, Instant)>,
    backend: Option<&'a dyn crate::Backend>,
    label: OpLabel,
    kind: OpKind,
    shape: (u32, u32),
    packed_bytes: u64,
}

impl Drop for OpGuard<'_> {
    fn drop(&mut self) {
        let (Some((before, started)), Some(backend)) = (self.window, self.backend) else {
            return;
        };
        record(
            self.label,
            self.kind,
            self.shape,
            self.packed_bytes,
            backend.counters().since(&before),
            started.elapsed(),
        );
    }
}

/// Snapshot before one operator call. With recording off the guard is inert:
/// no clock, no format, no allocation.
pub fn guard<'a>(
    backend: &'a dyn crate::Backend,
    label: OpLabel,
    kind: OpKind,
    shape: (u32, u32),
    packed_bytes: u64,
) -> OpGuard<'a> {
    let window = recording().then(|| (backend.counters(), Instant::now()));
    OpGuard {
        window,
        backend: window.map(|_| backend), // record only when it snapshotted
        label,
        kind,
        shape,
        packed_bytes,
    }
}

fn record(
    label: OpLabel,
    kind: OpKind,
    shape: (u32, u32),
    packed_bytes: u64,
    counters: Counters,
    elapsed: Duration,
) {
    let op = label.render();
    let name = kind.name();
    RECORDER.with(|recorder| {
        let mut rows = recorder.borrow_mut();
        if let Some(row) = rows
            .iter_mut()
            .find(|row| row.op == op && row.kind == name && (row.rows, row.cols) == shape)
        {
            row.calls += 1;
            row.counters.add(&counters);
            row.packed_bytes += packed_bytes;
            row.elapsed += elapsed;
            return;
        }
        rows.push(OpRecord {
            op,
            kind: name,
            rows: shape.0,
            cols: shape.1,
            calls: 1,
            counters,
            packed_bytes,
            elapsed,
        });
    });
}

/// Drain the interval's operator rows in first-seen order (block, then layer).
pub fn take_ops() -> Vec<OpRecord> {
    RECORDER.with(|recorder| std::mem::take(&mut *recorder.borrow_mut()))
}

/// Total bytes the operators requested from the artifact in `ops`.
pub fn packed_bytes(ops: &[OpRecord]) -> u64 {
    ops.iter().map(|row| row.packed_bytes).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Backend, Cpu, Error, Matrix, Result};
    use std::cell::Cell;

    /// A backend that answers a fixed counter snapshot, for the arithmetic the
    /// real backend cannot show without a device.
    struct Fixed(Counters);

    impl Backend for Fixed {
        fn matvec(&self, _: Matrix<'_>, _: &[f32]) -> Result<Vec<f32>> {
            Err(Error::Request("fixed backend is a counter fixture"))
        }

        fn counters(&self) -> Counters {
            self.0
        }
    }

    #[test]
    fn cpu_answers_the_default_counters() {
        assert_eq!(Cpu.counters(), Counters::default());
    }

    #[test]
    fn since_subtracts_field_by_field_and_saturates() {
        let before = Counters {
            launches: 3,
            syncs: 2,
            h2d_bytes: 1024,
            ..Counters::default()
        };
        let after = Counters {
            launches: 5,
            syncs: 1,
            h2d_bytes: 4096,
            ..Counters::default()
        };
        let delta = after.since(&before);
        assert_eq!(delta.launches, 2);
        assert_eq!(delta.syncs, 0, "a backwards counter saturates");
        assert_eq!(delta.h2d_bytes, 3072);
    }

    #[test]
    fn a_label_renders_the_block_operator_or_the_bare_tensor() {
        assert_eq!(
            OpLabel::layer(0, "ffn_gate.weight").render(),
            "blk.0.ffn_gate.weight"
        );
        assert_eq!(
            OpLabel::named("token_embd.weight").render(),
            "token_embd.weight"
        );
    }

    #[test]
    fn operator_rows_aggregate_by_operator_and_kind() {
        let one = Counters {
            launches: 2,
            syncs: 1,
            ..Counters::default()
        };
        record(
            OpLabel::layer(1, "x"),
            OpKind::Q6K,
            (128, 2048),
            100,
            one,
            Duration::ZERO,
        );
        record(
            OpLabel::layer(1, "x"),
            OpKind::Q6K,
            (128, 2048),
            100,
            one,
            Duration::ZERO,
        );
        record(
            OpLabel::layer(1, "x"),
            OpKind::F32,
            (128, 2048),
            50,
            Counters::default(),
            Duration::ZERO,
        );
        let rows = take_ops();
        assert_eq!(rows.len(), 2, "one row per (operator, kind)");
        assert_eq!(rows[0].calls, 2);
        assert_eq!(rows[0].counters.launches, 4);
        assert_eq!(rows[0].packed_bytes, 200);
        assert_eq!(rows[1].kind, "F32");
        assert_eq!(packed_bytes(&rows), 250);
        assert!(take_ops().is_empty(), "taking drains the interval");
    }

    #[test]
    fn a_guard_records_nothing_when_recording_is_off() {
        // The suite leaves RUSTILIO_PROFILE unset; skip rather than assert if a
        // caller opted in for a device run.
        if recording() {
            return;
        }
        let backend = Fixed(Counters {
            launches: 9,
            ..Counters::default()
        });
        {
            let _guard = guard(
                &backend,
                OpLabel::named("probe"),
                OpKind::Resident,
                (1, 1),
                0,
            );
        }
        assert!(take_ops().is_empty());
    }

    /// A backend whose snapshot moves while the guard is open, standing in for
    /// the device work one operator call does.
    struct Shift(Cell<Counters>);

    impl Backend for Shift {
        fn matvec(&self, _: Matrix<'_>, _: &[f32]) -> Result<Vec<f32>> {
            Err(Error::Request("shift backend is a counter fixture"))
        }

        fn counters(&self) -> Counters {
            self.0.get()
        }
    }

    #[test]
    fn a_guard_records_the_delta_when_recording_is_on() {
        if !recording() {
            return;
        }
        let backend = Shift(Cell::new(Counters::default()));
        {
            let _guard = guard(
                &backend,
                OpLabel::layer(2, "attn_qkv.weight"),
                OpKind::Q6K,
                (128, 2048),
                52_480,
            );
            backend.0.set(Counters {
                launches: 2,
                syncs: 1,
                h2d_bytes: 4096,
                ..Counters::default()
            });
        }
        let rows = take_ops();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].op, "blk.2.attn_qkv.weight");
        assert_eq!(rows[0].counters.launches, 2);
        assert_eq!(rows[0].packed_bytes, 52_480);
        assert!(rows[0].body().contains("kind=Q6K shape=128x2048 calls=1"));
    }

    #[test]
    fn counter_build_names_the_compiled_state() {
        let expected = if cfg!(feature = "cuda-counters") {
            "on"
        } else {
            "off"
        };
        assert_eq!(counter_build(), expected);
    }
}
