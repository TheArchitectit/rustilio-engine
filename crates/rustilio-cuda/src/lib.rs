//! The CUDA device backend, its driver probe and NVRTC compatibility layer.

pub use rustilio_base::*;

#[cfg(feature = "cuda")]
pub use rustilio_gguf::gguf;
#[cfg(feature = "cuda")]
pub mod cuda;
#[cfg(all(feature = "cuda", target_os = "linux"))]
pub mod cuda_soname;
pub mod driver;
pub mod tuning;
pub use tuning::{CudaTuning, KernelChoice, ResolvedTuning};
#[cfg(feature = "cuda")]
pub mod nvrtc_compat;
