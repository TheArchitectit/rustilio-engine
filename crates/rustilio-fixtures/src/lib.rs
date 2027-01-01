//! Integer fixtures, the CPU oracle and the host CPU backend.

pub use rustilio_base::*;
#[cfg(feature = "gguf")]
pub use rustilio_gguf::gguf;
pub use rustilio_gguf::{artifact, quant_codecs};

pub mod fixtures;
pub mod oracle;

pub struct Cpu;
impl Backend for Cpu {
    fn matvec(&self, weights: Matrix<'_>, input: &[f32]) -> Result<Vec<f32>> {
        weights.check_input(input)?;
        Ok(weights
            .data()
            .chunks_exact(weights.cols() as usize)
            .map(|row| row.iter().zip(input).fold(0.0, |sum, (w, x)| sum + w * x))
            .collect())
    }

    #[cfg(unix)]
    fn kind(&self) -> BackendKind {
        BackendKind::Cpu
    }

    fn supports_f32_vector(&self) -> bool {
        true
    }

    fn scale_f32_vector(&self, vector: &[f32], input: &[f32]) -> Result<Vec<f32>> {
        if input.is_empty() {
            return Err(Error::Shape("vector must be nonzero"));
        }
        if vector.len() != input.len() {
            return Err(Error::Shape("vector length must equal input length"));
        }
        Ok(input
            .iter()
            .zip(vector)
            .map(|(value, weight)| value * weight)
            .collect())
    }

    #[cfg(feature = "gguf")]
    fn supports_q6k_q8k(&self) -> bool {
        true
    }

    #[cfg(feature = "gguf")]
    fn matvec_q6k_q8k(
        &self,
        rows: u32,
        cols: u32,
        packed: &[u8],
        input: &[f32],
    ) -> Result<Vec<f32>> {
        gguf::matvec_q6k_q8k(rows, cols, packed, input)
    }

    /// The host leg's Q4_K reference. It is the same scalar contract the device
    /// kernel keeps, so a device run is compared with this backend and not with
    /// the dequantizing path.
    #[cfg(feature = "gguf")]
    fn supports_q4k_q8k(&self) -> bool {
        true
    }

    #[cfg(feature = "gguf")]
    fn matvec_q4k_q8k(
        &self,
        rows: u32,
        cols: u32,
        packed: &[u8],
        input: &[f32],
    ) -> Result<Vec<f32>> {
        gguf::matvec_q4k_q8k(rows, cols, packed, input)
    }
}
