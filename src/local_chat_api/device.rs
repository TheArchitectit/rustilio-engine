// spec: product-efficiency-16, product-accelerator-06, minicpm5-packed-moe-03
//! The device selection of the CPU-reference listeners.
//!
//! Qwen3.6 and the CPU arm of MiniCPM5 are served from the CPU reference: their
//! prepared graphs resolve every projection through `crate::Cpu` and neither
//! entry point has a device backend. Nothing used to say so, so a run on a host
//! with a GPU present looked like a device run while every projection stayed on
//! the host. The backend is declared here, the served row prints it, and a
//! requested device is refused by name instead of being ignored or served from
//! the host.
//!
//! A device arm for either model is not part of this module: `serve-minicpm5`
//! keeps its own device entry point and `serve-qwen36` has none.

use crate::Error;
use crate::local_chat_api::served::BackendName;

/// The backend these listeners declare: the CPU reference, not a device.
pub(super) const DECLARED: BackendName = BackendName::Cpu;

/// Refuse a requested device on a listener that declares no device backend.
/// `None` is the CLI's "no device requested" and stays accepted.
pub(super) fn require_declared_backend(adapter: &str, device: Option<usize>) -> crate::Result<()> {
    match device {
        None => Ok(()),
        Some(index) => Err(Error::Backend(format!(
            "{adapter} declares backend={} and has no device backend; device {index} refused",
            DECLARED.name()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_requested_device_is_refused_naming_the_declared_backend() {
        let error = require_declared_backend("Qwen3.6", Some(0)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Qwen3.6 declares backend=cpu and has no device backend; device 0 refused"
        );
    }

    #[test]
    fn no_device_request_keeps_the_declared_listener() {
        assert!(require_declared_backend("MiniCPM5", None).is_ok());
    }

    /// The served row's own name for the fact, so the refusal and the row
    /// cannot disagree about what the listener declared.
    #[test]
    fn the_declaration_is_the_cpu_row_name() {
        assert_eq!(DECLARED.name(), "cpu");
    }
}
