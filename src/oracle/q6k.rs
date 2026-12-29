//! Q6_K for the oracle: one block decoded from its layout definition, and an
//! F32 matrix-vector product over rows of such blocks.
//!
//! Nothing here is shared with a runtime codec. A block holds 256 values in
//! 210 bytes: 128 bytes of low nibbles, 64 bytes that carry the upper two bits
//! of four values each, 16 signed scales and one F16 scale.

use crate::quant_codecs::f16_to_f32;

pub const VALUES: usize = 256;
pub const BYTES: usize = 210;

const LOW_BYTES: usize = 128;
const HIGH_BYTES: usize = 64;
const SCALES: usize = 16;
const SCALE_AT: usize = LOW_BYTES + HIGH_BYTES;
const F16_AT: usize = SCALE_AT + SCALES;

/// Decode one Q6_K block into 256 F32 values, in value order.
pub fn decode_block(block: &[u8], out: &mut [f32; VALUES]) -> Result<(), String> {
    if block.len() != BYTES {
        return Err(format!(
            "a Q6_K block is {BYTES} bytes, not {}",
            block.len()
        ));
    }
    let d = f16_to_f32(u16::from_le_bytes([block[F16_AT], block[F16_AT + 1]]));
    for half in 0..2 {
        let low = &block[half * 64..half * 64 + 64];
        let high = &block[LOW_BYTES + half * 32..LOW_BYTES + half * 32 + 32];
        let scales = &block[SCALE_AT + half * 8..SCALE_AT + half * 8 + 8];
        for l in 0..32 {
            let pair = l / 16;
            let h = high[l];
            let first = low[l];
            let second = low[l + 32];
            let scale = |at: usize| d * f32::from(scales[at] as i8);
            let base = half * 128;
            let quad = [
                code(first & 0xF, h & 3),
                code(second & 0xF, (h >> 2) & 3),
                code(first >> 4, (h >> 4) & 3),
                code(second >> 4, h >> 6),
            ];
            for (which, value) in quad.iter().enumerate() {
                let scale = scale(pair + 2 * which);
                let at = base + which * 32 + l;
                out[at] = scale * f32::from(*value);
            }
        }
    }
    Ok(())
}

/// A six-bit code made of a low nibble and two high bits, offset by 32.
fn code(low: u8, high: u8) -> i8 {
    (low | (high << 4)) as i8 - 32
}

/// One dense weight, row-major: row `j` holds `cols` values.
pub enum Matrix {
    Q6K {
        rows: usize,
        cols: usize,
        bytes: Vec<u8>,
    },
    F32 {
        rows: usize,
        cols: usize,
        values: Vec<f32>,
    },
}

/// Below this many products per row set a product runs on the calling thread.
const MIN_THREADED_PRODUCTS: usize = 1 << 21;
const MAX_THREADS: usize = 32;

impl Matrix {
    pub fn q6k(rows: usize, cols: usize, bytes: Vec<u8>) -> Result<Self, String> {
        let blocks = rows
            .checked_mul(cols)
            .filter(|elements| elements % VALUES == 0)
            .map(|elements| elements / VALUES);
        match blocks {
            Some(blocks) if blocks * BYTES == bytes.len() => Ok(Self::Q6K { rows, cols, bytes }),
            _ => Err(format!(
                "a Q6_K matrix of {rows} rows and {cols} columns does not match {} bytes",
                bytes.len()
            )),
        }
    }

    pub fn f32(rows: usize, cols: usize, values: Vec<f32>) -> Result<Self, String> {
        if rows.checked_mul(cols) == Some(values.len()) && rows > 0 && cols > 0 {
            Ok(Self::F32 { rows, cols, values })
        } else {
            Err(format!(
                "an F32 matrix of {rows} rows and {cols} columns does not match {} values",
                values.len()
            ))
        }
    }

    pub fn rows(&self) -> usize {
        match self {
            Self::Q6K { rows, .. } | Self::F32 { rows, .. } => *rows,
        }
    }

    pub fn cols(&self) -> usize {
        match self {
            Self::Q6K { cols, .. } | Self::F32 { cols, .. } => *cols,
        }
    }

    /// Row `row` decoded to F32 values, in column order.
    pub fn row_values(&self, row: usize) -> Result<Vec<f32>, String> {
        let cols = self.cols();
        if row >= self.rows() {
            return Err(format!("row {row} of a matrix of {} rows", self.rows()));
        }
        Ok(match self {
            Self::Q6K { bytes, .. } => {
                let row_bytes = cols / VALUES * BYTES;
                let at = row * row_bytes;
                let mut out = Vec::with_capacity(cols);
                let mut block = [0.0_f32; VALUES];
                for bytes in bytes[at..at + row_bytes].as_chunks::<BYTES>().0 {
                    decode_block(bytes, &mut block).expect("a whole block per row");
                    out.extend_from_slice(&block);
                }
                out
            }
            Self::F32 { values, .. } => values[row * cols..][..cols].to_vec(),
        })
    }

    /// The values of a matrix stored as F32, or `None` for a Q6_K matrix.
    pub fn values(&self) -> Option<&[f32]> {
        match self {
            Self::F32 { values, .. } => Some(values),
            Self::Q6K { .. } => None,
        }
    }

    /// Rows `first..first + count` of the matrix, as a matrix of their own.
    pub fn part(&self, first: usize, count: usize) -> Result<Self, String> {
        let cols = self.cols();
        if first + count > self.rows() || count == 0 {
            return Err(format!(
                "rows {first}..{} of a matrix of {} rows",
                first + count,
                self.rows()
            ));
        }
        match self {
            Self::Q6K { bytes, .. } => {
                let row_bytes = cols / VALUES * BYTES;
                let bytes = bytes[first * row_bytes..(first + count) * row_bytes].to_vec();
                Self::q6k(count, cols, bytes)
            }
            Self::F32 { values, .. } => {
                let values = values[first * cols..(first + count) * cols].to_vec();
                Self::f32(count, cols, values)
            }
        }
    }

    /// `out[j] = sum_i M[j][i] * x[i]` for every row.
    ///
    /// Each row is summed in column order in F32, one product at a time. Rows
    /// may be split across threads; a row's own order never changes.
    pub fn times(&self, x: &[f32], out: &mut [f32], threads: usize) -> Result<(), String> {
        let (rows, cols) = (self.rows(), self.cols());
        if x.len() != cols || out.len() != rows {
            return Err(format!(
                "product shape: {}x{} matrix, input {}, output {}",
                rows,
                cols,
                x.len(),
                out.len()
            ));
        }
        let threads = threads.min(MAX_THREADS).min(rows);
        if threads < 2 || rows * cols < MIN_THREADED_PRODUCTS {
            self.rows_into(x, 0, out);
            return Ok(());
        }
        let per_thread = rows.div_ceil(threads);
        std::thread::scope(|scope| {
            let input = &*x;
            let matrix = self;
            for (part, rows) in out.chunks_mut(per_thread).enumerate() {
                let first = part * per_thread;
                if part == 0 {
                    matrix.rows_into(input, first, rows);
                } else {
                    scope.spawn(move || matrix.rows_into(input, first, rows));
                }
            }
        });
        Ok(())
    }

    /// Rows `first..` of the product, written to `out` in order.
    fn rows_into(&self, x: &[f32], first: usize, out: &mut [f32]) {
        match self {
            Self::Q6K { bytes, .. } => q6k_rows(bytes, x, first, out),
            Self::F32 { values, .. } => {
                let cols = x.len();
                for (row, value) in out.iter_mut().enumerate() {
                    let weights = &values[(first + row) * cols..][..cols];
                    *value = dot(weights, x);
                }
            }
        }
    }
}

/// Row sums of a Q6_K matrix, from row `first`.
fn q6k_rows(bytes: &[u8], x: &[f32], first: usize, out: &mut [f32]) {
    let cols = x.len();
    let row_bytes = cols / VALUES * BYTES;
    let mut block = [0.0_f32; VALUES];
    for (row, value) in out.iter_mut().enumerate() {
        let at = (first + row) * row_bytes;
        let mut sum = 0.0_f32;
        for (bytes, input) in bytes[at..at + row_bytes]
            .as_chunks::<BYTES>()
            .0
            .iter()
            .zip(x.chunks(VALUES))
        {
            decode_block(bytes, &mut block).expect("a whole block per row");
            sum += dot(&block, input);
        }
        *value = sum;
    }
}

/// A sequential F32 dot product in index order.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut sum = 0.0_f32;
    for (index, &value) in a.iter().enumerate() {
        sum += value * b[index];
    }
    sum
}

/// The number of threads a product may use.
pub fn thread_count() -> usize {
    std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1)
        .min(MAX_THREADS)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block assembled from the layout. Every byte pair `l` holds the codes
    /// +1, -32, 0 and +30 in its four positions; the first half scales by 2 and
    /// the second by 3, under an F16 scale of 1.5.
    fn assembled() -> [u8; BYTES] {
        let mut block = [0_u8; BYTES];
        // Each half of 128 values has 64 low bytes and 32 high bytes of its
        // own, both filled the same way.
        for half in 0..2 {
            for l in 0..32 {
                // Stored code = value + 32: 33, 0, 32 and 62. A code is
                // a low nibble, a high nibble, then two high bits of the
                // high byte: the second pair holds 2, 0, 2, 3.
                block[half * 64 + l] = 0x01;
                block[half * 64 + 32 + l] = 0xE0;
                block[LOW_BYTES + half * 32 + l] = 0xE2;
            }
        }
        for (index, scale) in block[SCALE_AT..F16_AT].iter_mut().enumerate() {
            *scale = if index < 8 { 2 } else { 3 };
        }
        block[F16_AT..].copy_from_slice(&0x3E00_u16.to_le_bytes());
        block
    }

    #[test]
    fn a_block_assembled_from_the_layout_decodes() {
        let block = assembled();
        let mut out = [0.0; VALUES];
        decode_block(&block, &mut out).expect("a whole block");
        // The F16 scale 1.5 is bits 0x3E00 (exponent 15, mantissa 384); a
        // value is d * scale * code.
        assert_eq!(f16_to_f32(0x3E00), 1.5);
        for l in 0..32 {
            assert_eq!(out[l], 2.0 * 1.5 * 1.0);
            assert_eq!(out[l + 32], 2.0 * 1.5 * -32.0);
            assert_eq!(out[l + 64], 0.0);
            assert_eq!(out[l + 96], 2.0 * 1.5 * 30.0);
            assert_eq!(out[128 + l], 3.0 * 1.5 * 1.0);
            assert_eq!(out[128 + l + 32], 3.0 * 1.5 * -32.0);
            assert_eq!(out[128 + l + 64], 0.0);
            assert_eq!(out[128 + l + 96], 3.0 * 1.5 * 30.0);
        }
        // Sum over the block: 32 copies of each code, per half.
        //   first half:  32 * 3   * (1 - 32 + 0 + 30) = -96
        //   second half: 32 * 4.5 * (1 - 32 + 0 + 30) = -144
        let ones = [1.0_f32; VALUES];
        assert_eq!(dot(&out, &ones), -240.0);
        let halves = [0.5_f32; VALUES];
        assert_eq!(dot(&out, &halves), -120.0);

        let mut short = [0.0; VALUES];
        assert!(decode_block(&block[..BYTES - 1], &mut short).is_err());
        assert!(decode_block(&[], &mut short).is_err());
    }

    /// The decoder against three blocks that a GGML build produced, held in
    /// the tree with their 256 F32 bit patterns. The bytes come from outside
    /// this oracle, so a wrong reading of the layout that the assembled block
    /// above shares with the decoder shows here.
    #[test]
    fn three_blocks_from_ggml_decode_to_their_recorded_values() {
        let text: &str = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/q6k_ggml_oracle.txt"
        ));
        let mut lines = text
            .lines()
            .filter(|line| line.starts_with("block ") || line.starts_with("bits "));
        let mut blocks = 0;
        while let Some(header) = lines.next() {
            let hex = header.split_whitespace().nth(2).expect("the block bytes");
            assert_eq!(hex.len(), BYTES * 2);
            let packed: Vec<u8> = (0..BYTES)
                .map(|index| u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("hex"))
                .collect();
            let bits = lines
                .next()
                .expect("the values")
                .split_whitespace()
                .skip(1)
                .map(|word| u32::from_str_radix(word, 16).expect("hex"))
                .collect::<Vec<_>>();
            assert_eq!(bits.len(), VALUES);
            let mut out = [0.0; VALUES];
            decode_block(&packed, &mut out).expect("a whole block");
            for (value, &bits) in out.iter().zip(&bits) {
                assert_eq!(value.to_bits(), bits);
            }
            blocks += 1;
        }
        assert_eq!(blocks, 3);
    }

    #[test]
    fn a_row_of_two_blocks_adds_both_blocks_to_its_sum() {
        // A row of 512 values: the assembled block, then the same block
        // under an F16 scale of 1 (bits 0x3C00), so its values are
        // [2, -64, 0, 60] then [3, -96, 0, 90], each 32 times over.
        let mut unit = assembled();
        unit[F16_AT] = 0x00;
        unit[F16_AT + 1] = 0x3C;
        assert_eq!(f16_to_f32(0x3C00), 1.0);
        let matrix = Matrix::q6k(1, 2 * VALUES, [assembled(), unit].concat())
            .expect("two blocks in one row");
        // An input of 2 at value 0, 4 at value 255, 1 at value 256 and 0.5
        // at value 511, zero elsewhere:
        //   2 * 3 + 4 * 135 + 1 * 2 + 0.5 * 90 = 6 + 540 + 2 + 45
        let mut x = vec![0.0; 2 * VALUES];
        x[0] = 2.0;
        x[VALUES - 1] = 4.0;
        x[VALUES] = 1.0;
        x[2 * VALUES - 1] = 0.5;
        let mut out = vec![0.0; 1];
        matrix.times(&x, &mut out, 1).expect("shapes agree");
        assert_eq!(out, vec![593.0]);
        // Either block alone: the first gives 546, the second 47.
        x[VALUES] = 0.0;
        x[2 * VALUES - 1] = 0.0;
        matrix.times(&x, &mut out, 1).expect("shapes agree");
        assert_eq!(out, vec![546.0]);
        x[0] = 0.0;
        x[VALUES - 1] = 0.0;
        x[VALUES] = 1.0;
        x[2 * VALUES - 1] = 0.5;
        matrix.times(&x, &mut out, 1).expect("shapes agree");
        assert_eq!(out, vec![47.0]);
        // Two such rows, split over threads, give the same sum.
        let matrix = Matrix::q6k(
            2,
            2 * VALUES,
            [assembled(), unit, assembled(), unit].concat(),
        )
        .expect("two blocks in each row");
        let mut split = vec![0.0; 2];
        matrix
            .times(&x, &mut split, thread_count())
            .expect("shapes agree");
        assert_eq!(split, vec![47.0, 47.0]);
    }

    #[test]
    fn a_matrix_product_sums_each_row_in_column_order() {
        // Two rows of one block each, against an input holding 2 at its first
        // element and 4 at its last: 2 * 3 + 4 * 135 for each row.
        let matrix =
            Matrix::q6k(2, VALUES, [assembled(), assembled()].concat()).expect("one block per row");
        let mut x = vec![0.0; VALUES];
        x[0] = 2.0;
        x[255] = 4.0;
        let mut out = vec![0.0; 2];
        matrix.times(&x, &mut out, 1).expect("shapes agree");
        assert_eq!(out, vec![546.0, 546.0]);
        assert!(matrix.times(&x[..VALUES - 1], &mut out, 1).is_err());
        assert!(matrix.times(&x, &mut out[..1], 1).is_err());
        assert!(Matrix::q6k(1, VALUES - 1, assembled().to_vec()).is_err());

        // The same product split over threads gives the same rows.
        let mut split = vec![0.0; 2];
        matrix
            .times(&x, &mut split, thread_count())
            .expect("shapes agree");
        assert_eq!(split, out);
        assert_eq!(
            matrix.row_values(0).expect("the first row"),
            [
                vec![3.0; 32],
                vec![-96.0; 32],
                vec![0.0; 32],
                vec![90.0; 32],
                vec![4.5; 32],
                vec![-144.0; 32],
                vec![0.0; 32],
                vec![135.0; 32],
            ]
            .concat()
        );
        assert!(matrix.row_values(2).is_err());

        let dense = Matrix::f32(2, 3, vec![1.0, 2.0, 3.0, -1.0, 0.5, 0.25]).expect("a dense");
        let mut dense_out = vec![0.0; 2];
        dense
            .times(&[2.0, 2.0, 4.0], &mut dense_out, 1)
            .expect("shapes agree");
        assert_eq!(dense_out, vec![18.0, 0.0]);
        assert!(Matrix::f32(2, 3, vec![0.0; 5]).is_err());

        // A part holds its own rows and nothing of the rows around them.
        let part = dense.part(1, 1).expect("the second row");
        let mut part_out = vec![0.0; 1];
        part.times(&[2.0, 2.0, 4.0], &mut part_out, 1)
            .expect("shapes agree");
        assert_eq!(part_out, vec![0.0]);
        assert!(dense.part(1, 2).is_err());
    }
}
