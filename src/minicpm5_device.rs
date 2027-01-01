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
/// Every field is read from the backend that ran, never restated: a step names
/// the backend's own execution locale only when the backend publishes the
/// kernel for it, so a row cannot promise a packed device path the run does not
/// have, and a host row cannot read as a device one. This exists because the
/// coarse split ("projections on the device") is true of an F32 matrix and of a
/// packed one too, and the two are different claims about a stored weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Operators {
    /// Where the matrix-vector product every projection ends in ran.
    pub projection: &'static str,
    /// The stored Q4_K blocks: reduced by the backend's own Q4_K x Q8_K kernel,
    /// or decoded to F32 on the host before an F32 projection.
    pub q4k_weights: &'static str,
    /// The stored Q6_K blocks, split the same way.
    pub q6k_weights: &'static str,
    /// Quantizing the projection input for the packed kernels. The kernels take
    /// the quantized activation, and it is produced on the host before upload.
    pub activation_quant: &'static str,
}

impl Operators {
    /// The set `backend` can honour, from its own capability answers and its own
    /// declared locale.
    #[cfg(unix)]
    pub fn of(backend: &dyn Backend) -> Self {
        let locale = backend.kind().label();
        let packed = |supported: bool| if supported { locale } else { HOST_DECODE };
        Self {
            projection: locale,
            q4k_weights: packed(backend.supports_q4k_q8k()),
            q6k_weights: packed(backend.supports_q6k_q8k()),
            activation_quant: ON_HOST,
        }
    }

    /// The eight named host steps around the projections. They are host steps on
    /// every backend this lane serves, and the row says so instead of leaving
    /// the reader to assume the graph is device-resident.
    pub const fn host_steps(&self) -> &'static str {
        "routing=host silu=host residual=host routing_bias=host top_k=host"
    }

    /// The one row a run prints. The packed-key answer is the backend's, so two
    /// backends with different kernels print different rows.
    pub fn line(&self) -> String {
        format!(
            "graph-operators: projection={} q4k_weights={} q6k_weights={} activation_quant={} {}",
            self.projection,
            self.q4k_weights,
            self.q6k_weights,
            self.activation_quant,
            self.host_steps()
        )
    }
}

/// The operator row for `backend`.
#[cfg(unix)]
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
    #[cfg(unix)]
    struct Kernels {
        q4k: bool,
        q6k: bool,
        kind: crate::BackendKind,
    }
    #[cfg(unix)]
    impl crate::Backend for Kernels {
        fn matvec(
            &self,
            _weights: crate::Matrix<'_>,
            _input: &[f32],
        ) -> crate::Result<Vec<f32>> {
            unreachable!("the operator row never projects")
        }
        fn supports_q4k_q8k(&self) -> bool {
            self.q4k
        }
        fn supports_q6k_q8k(&self) -> bool {
            self.q6k
        }
        fn kind(&self) -> crate::BackendKind {
            self.kind
        }
    }

    #[cfg(unix)]
    fn kernels(kind: crate::BackendKind, q4k: bool, q6k: bool) -> Kernels {
        Kernels { q4k, q6k, kind }
    }

    #[cfg(unix)]
    #[test]
    fn the_operator_row_splits_the_steps_by_where_they_ran() {
        use crate::BackendKind;
        let host = kernels(BackendKind::Host, false, false);
        let line = operator_line(&host);
        assert!(
            line.starts_with(
                "graph-operators: projection=host q4k_weights=host_dequant q6k_weights=host_dequant activation_quant=host"
            ),
            "{line}"
        );
        // Every activation step is named as a host step, one by one.
        for step in ["routing=host", "silu=host", "residual=host"] {
            assert!(line.contains(step), "{line}");
        }
        // Nothing in this row may be read as a resident device graph.
        assert!(!line.contains("=resident"), "{line}");

        // A native device path with both packed kernels names itself in both
        // stored-weight keys, and still leaves the activations on the host.
        let device = kernels(BackendKind::Device, true, true);
        let line = operator_line(&device);
        assert!(
            line.starts_with(
                "graph-operators: projection=device q4k_weights=device q6k_weights=device activation_quant=host"
            ),
            "{line}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_packed_kernel_changes_only_its_own_stored_weight_key() {
        use crate::BackendKind;
        let base = Operators::of(&kernels(BackendKind::Device, false, false));
        let locale = BackendKind::Device.label();
        let q4k = Operators::of(&kernels(BackendKind::Device, true, false));
        assert_eq!(q4k.q4k_weights, locale);
        // The kernel for one stored type is not a claim about the other.
        assert_eq!(q4k.q6k_weights, base.q6k_weights);
        let q6k = Operators::of(&kernels(BackendKind::Device, false, true));
        assert_eq!(q6k.q6k_weights, locale);
        assert_eq!(q6k.q4k_weights, base.q4k_weights);
        // The projection and the activation quant are the same either way.
        assert_eq!(q4k.projection, base.projection);
        assert_eq!(q4k.activation_quant, base.activation_quant);
    }

    /// The host leg's backend publishes the scalar Q6_K reference and, at this
    /// revision, no Q4_K kernel, so its row says exactly that — in its own
    /// locale, never in the device one. Checked against the backend rather than
    /// restated.
    #[cfg(unix)]
    #[test]
    fn the_host_backend_reports_its_own_kernel_set_and_locale() {
        use crate::BackendKind;
        let line = operator_line(&crate::Cpu);
        let locale = crate::Cpu.kind().label();
        assert_eq!(locale, BackendKind::Cpu.label());
        assert!(line.contains(&format!("projection={locale}")), "{line}");
        let packed = |supported: bool| if supported { locale } else { HOST_DECODE };
        assert!(
            line.contains(&format!(
                "q4k_weights={}",
                packed(crate::Cpu.supports_q4k_q8k())
            )),
            "{line}"
        );
        assert!(
            line.contains(&format!(
                "q6k_weights={}",
                packed(crate::Cpu.supports_q6k_q8k())
            )),
            "{line}"
        );
        // A host row never carries the device locale.
        assert!(!line.contains("=device"), "{line}");
    }
}
