//! The packed Q6_K path: the transposed device layout and its launch grid.
use super::{BLOCK_ROWS, Cuda, CudaSlice, PreparedMatvec, Result};
use cudarc::driver::LaunchConfig;

pub(super) fn packed_grid(count: u32, chunks: u32) -> LaunchConfig {
    LaunchConfig {
        grid_dim: (count.div_ceil(BLOCK_ROWS), chunks, 1),
        block_dim: (BLOCK_ROWS, 1, 1),
        shared_mem_bytes: 0,
    }
}

/// Packed Q6_K rows rearranged from row-major to `(block byte, row)` so that
/// consecutive threads in a warp read consecutive addresses.
pub(super) fn transpose_packed(rows: u32, packed: &[u8]) -> Vec<u8> {
    let rows = rows as usize;
    let row_bytes = packed.len() / rows;
    let mut out = vec![0u8; packed.len()];
    const TILE: usize = 64;
    for k0 in (0..row_bytes).step_by(TILE) {
        for r0 in (0..rows).step_by(TILE) {
            let k1 = (k0 + TILE).min(row_bytes);
            let r1 = (r0 + TILE).min(rows);
            for r in r0..r1 {
                for k in k0..k1 {
                    out[k * rows + r] = packed[r * row_bytes + k];
                }
            }
        }
    }
    out
}

pub(super) struct CudaPacked<'a> {
    pub(super) backend: &'a Cuda,
    pub(super) data: CudaSlice<u8>,
    pub(super) rows: u32,
    pub(super) cols: u32,
}

impl PreparedMatvec for CudaPacked<'_> {
    fn shape(&self) -> (u32, u32) {
        (self.rows, self.cols)
    }

    fn apply(&self, input: &[f32]) -> Result<Vec<f32>> {
        self.backend
            .apply_packed(&self.data, self.rows, self.cols, input)
    }
}
