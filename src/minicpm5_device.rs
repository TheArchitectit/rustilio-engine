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
}
