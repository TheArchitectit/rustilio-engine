// spec: minicpm5-packed-moe-03
//! The MiniCPM5 device lane: what a device run says about itself.
//!
//! The graph is backend-generic, so this lane is a selection and a disclosure,
//! not a second implementation. Two rules it keeps:
//!
//! - the cell is named, never defaulted. A run that asked for a cell and could
//!   not open it stops with that cell's number in the refusal; it does not slide
//!   to cell 0 and call the result the requested cell;
//! - the composition line states what the device actually executes. The
//!   projections run on the device, every activation stays on the host, and no
//!   weight is resident: each projection streams its rows through the tiered
//!   cache. A row here must never be read as a resident device graph.

use crate::{Backend, Error};

/// The tensor tiers this lane keeps: none. The projections stream their rows
/// and nothing is retained between calls.
pub const RESIDENT_DEVICE_TENSORS: u64 = 0;

/// The tier the activations live in for this lane.
pub const ACTIVATION_TIER: &str = "host";

/// The refusal a device-lane run reports when the selected cell cannot be
/// opened. The cell's own number is in the message, so a log cannot be read as
/// "cell 0 ran" when a different cell was requested, and the backend's reason is
/// carried rather than replaced.
pub fn absent_cell(ordinal: usize, error: &dyn std::fmt::Display) -> Error {
    Error::Backend(format!(
        "MiniCPM5 device lane: device cell {ordinal} is not available: {error}"
    ))
}

/// What the device executes for one MiniCPM5 request, in one line. The three
/// facts are the lane's whole composition claim: projections on the device,
/// activations on the host, no resident weight.
pub fn composition_line() -> String {
    format!(
        "graph-composition: projections=device activations={ACTIVATION_TIER} residency=none device_tensors={RESIDENT_DEVICE_TENSORS}"
    )
}

/// Where one step of the routed transform ran, for the operator row.
pub const ON_DEVICE: &str = "device";
/// The step ran on the host because the backend publishes no kernel for it.
pub const ON_HOST: &str = "host";
/// The weights were decoded to F32 on the host and projected on the device,
/// so the device saw numbers and not the stored blocks.
pub const HOST_DECODE: &str = "host_dequant";

/// The operator set one run actually placed, split by where each step ran.
///
/// Every field is read from the backend that ran, never restated: a step is
/// `device` only when the backend publishes the kernel for it, so a row cannot
/// promise a packed device path the run does not have. This exists because the
/// coarse split ("projections on the device") is true of an F32 matrix and of a
/// packed one too, and the two are different claims about a stored weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Operators {
    /// The F32 matrix-vector product every projection ends in.
    pub projection: &'static str,
    /// The stored Q4_K blocks. This lane's transform decodes them to F32 on the
    /// host before the device projection, so the step reports the path taken.
    pub q4k_weights: &'static str,
    /// The stored Q6_K blocks, reported the same way.
    pub q6k_weights: &'static str,
    /// Quantizing the projection input for the packed kernels. The kernels take
    /// the quantized activation, and it is produced on the host before upload.
    pub activation_quant: &'static str,
    /// Whether the backend publishes the packed Q4_K kernel. Reported beside the
    /// path, never read as the path: a kernel that exists and a kernel this
    /// transform calls are different facts, and the row keeps them apart.
    pub packed_q4k: bool,
    /// Whether the backend publishes the packed Q6_K kernel.
    pub packed_q6k: bool,
}

impl Operators {
    /// The set this lane's transform actually takes on `backend`.
    ///
    /// Every stored weight reports `host_dequant`, because that is the path the
    /// graph runs: each projection reads its rows through the tiered cache,
    /// decodes them to F32, and calls the device projection. The backend's
    /// packed-kernel answers are carried beside those keys so a reader can see
    /// the kernel the cell has and the path the transform uses, and cannot read
    /// one as the other.
    pub fn of(backend: &dyn Backend) -> Self {
        Self {
            projection: ON_DEVICE,
            q4k_weights: HOST_DECODE,
            q6k_weights: HOST_DECODE,
            activation_quant: ON_HOST,
            packed_q4k: backend.supports_q4k_q8k(),
            packed_q6k: backend.supports_q6k_q8k(),
        }
    }

    /// The same split for the CPU test-phase control, where no projection step
    /// runs on a device. The lane is a fact the row carries rather than infers:
    /// a control run must not print the device lane's answer for its own.
    pub fn host_control(backend: &dyn Backend) -> Self {
        Self {
            projection: ON_HOST,
            ..Self::of(backend)
        }
    }

    /// The named host steps around the projections. They are host steps on
    /// every backend this lane serves, and the row says so instead of leaving
    /// the reader to assume the graph is device-resident.
    pub const fn host_steps(&self) -> &'static str {
        "routing=host silu=host residual=host routing_bias=host top_k=host"
    }

    /// The one row a run prints.
    pub fn line(&self) -> String {
        format!(
            "graph-operators: projection={} q4k_weights={} q6k_weights={} activation_quant={} packed_kernel_q4k={} packed_kernel_q6k={} {}",
            self.projection,
            self.q4k_weights,
            self.q6k_weights,
            self.activation_quant,
            self.packed_q4k,
            self.packed_q6k,
            self.host_steps()
        )
    }
}

/// The operator row for `backend`.
pub fn operator_line(backend: &dyn Backend) -> String {
    Operators::of(backend).line()
}

/// The device tensors this lane retains for `backend`. Always empty, and
/// reported as the empty count rather than as an unknown: the lane knows it
/// keeps nothing, which is not the same fact as a plan that could not say.
pub fn admitted_device_tensors(_backend: &dyn Backend) -> u64 {
    RESIDENT_DEVICE_TENSORS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absent_cell_names_the_cell_it_tried() {
        let error = absent_cell(7, &"device index out of range").to_string();
        assert!(error.contains("device cell 7 is not available"), "{error}");
        assert!(error.contains("device index out of range"), "{error}");
        assert!(!error.contains("cell 0"), "{error}");
    }

    #[test]
    fn the_composition_line_never_claims_a_resident_graph() {
        let line = composition_line();
        assert!(line.contains("projections=device"), "{line}");
        assert!(line.contains("activations=host"), "{line}");
        assert!(line.contains("residency=none"), "{line}");
        assert!(line.contains("device_tensors=0"), "{line}");
        assert!(!line.contains("resident=true"), "{line}");
    }

    /// A backend that publishes no packed kernel, and one that does. The row is
    /// the capability answer, so these two are the only difference in it.
    struct Kernels {
        q4k: bool,
        q6k: bool,
    }
    impl crate::Backend for Kernels {
        fn matvec(&self, _weights: crate::Matrix<'_>, _input: &[f32]) -> crate::Result<Vec<f32>> {
            unreachable!("the operator row never projects")
        }
        fn supports_q4k_q8k(&self) -> bool {
            self.q4k
        }
        fn supports_q6k_q8k(&self) -> bool {
            self.q6k
        }
    }

    #[test]
    fn the_operator_row_splits_the_steps_by_where_they_ran() {
        let host = Kernels {
            q4k: false,
            q6k: false,
        };
        let line = operator_line(&host);
        assert!(
            line.starts_with(
                "graph-operators: projection=device q4k_weights=host_dequant q6k_weights=host_dequant activation_quant=host"
            ),
            "{line}"
        ); // Every activation step is named as a host step, one by one.
        for step in ["routing=host", "silu=host", "residual=host"] {
            assert!(line.contains(step), "{line}");
        }
        // Nothing in this row may be read as a resident device graph.
        assert!(!line.contains("=resident"), "{line}");
    }

    #[test]
    fn a_packed_kernel_is_reported_beside_the_path_not_as_the_path() {
        let base = Operators::of(&Kernels {
            q4k: false,
            q6k: false,
        });
        let packed = Operators::of(&Kernels {
            q4k: true,
            q6k: true,
        });
        // The cell carries both packed kernels...
        assert!(!base.packed_q4k && !base.packed_q6k);
        assert!(packed.packed_q4k && packed.packed_q6k);
        // ...and the transform still reports the path it takes, because this
        // lane decodes stored blocks on the host before projecting them.
        assert_eq!(packed.q4k_weights, HOST_DECODE);
        assert_eq!(packed.q6k_weights, HOST_DECODE);
        assert_eq!(packed.q4k_weights, base.q4k_weights);
        assert_eq!(packed.projection, base.projection);
        let line = packed.line();
        assert!(line.contains("q4k_weights=host_dequant"), "{line}");
        assert!(line.contains("packed_kernel_q4k=true"), "{line}");
    }

    /// The backend this build actually runs the host leg on publishes no packed
    /// kernel, and it is not the device lane: its row is the decoded one with a
    /// host projection. This is the row a CPU control run prints, and it is
    /// checked against the backend rather than restated.
    #[test]
    fn the_host_control_reports_the_decoded_row_and_no_device_projection() {
        let line = Operators::host_control(&crate::Cpu).line();
        assert!(line.contains("projection=host "), "{line}");
        assert!(!line.contains("projection=device"), "{line}");
        assert!(line.contains("q4k_weights=host_dequant"), "{line}");
        assert!(line.contains("q6k_weights=host_dequant"), "{line}");
    }
}
