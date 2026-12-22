//! Original, deterministic toy token models; no upstream code or weights.

use crate::{Backend, Error, Matrix, Model, ModelSpec, Result, Token};

pub const BOS: Token = 0;
const SPEC: ModelSpec = ModelSpec {
    vocab: 4,
    eos: 3,
    max_context: 16,
};

#[derive(Clone, Copy, Debug)]
pub enum Fixture {
    Bigram,
    Residual,
}

impl Fixture {
    pub const ALL: [Self; 2] = [Self::Bigram, Self::Residual];
    pub fn name(self) -> &'static str {
        match self {
            Self::Bigram => "bigram",
            Self::Residual => "residual",
        }
    }
}

impl Model for Fixture {
    fn spec(&self) -> ModelSpec {
        SPEC
    }
    fn logits(&self, backend: &dyn Backend, context: &[Token]) -> Result<Vec<f32>> {
        let token = *context
            .last()
            .ok_or(Error::Request("fixture needs a last token"))? as usize;
        if token >= SPEC.vocab as usize {
            return Err(Error::Request("fixture token is out of range"));
        }
        match self {
            Self::Bigram => {
                // BOS -> 1 -> 2 -> EOS.
                const TABLE: [f32; 16] = [
                    0., 0., 0., 0., 3., 0., 0., 0., 0., 3., 0., 0., 0., 0., 3., 3.,
                ];
                let mut one_hot = [0.; 4];
                one_hot[token] = 1.0;
                backend.matvec(Matrix::new(4, 4, &TABLE)?, &one_hot)
            }
            Self::Residual => {
                // Learned-vector-shaped input, a non-square projection, ReLU and a skip connection.
                // BOS -> 2 -> 1 -> EOS.
                const EMBED: [[f32; 2]; 4] = [[-1., -1.], [0., 2.], [2., 0.], [0., 2.]];
                const UP: [f32; 6] = [1., 0., 0., 1., 1., 1.];
                const DOWN: [f32; 6] = [0.5, 0., 0.125, 0., 0.5, 0.125];
                const HEAD: [f32; 8] = [0., 0., 2., 0., -1., -1., 0., 2.];
                let residual = EMBED[token];
                let hidden = backend.matvec(Matrix::new(3, 2, &UP)?, &residual)?;
                let hidden: Vec<_> = hidden.into_iter().map(|x| x.max(0.)).collect();
                let projected = backend.matvec(Matrix::new(2, 3, &DOWN)?, &hidden)?;
                let [a, b] = projected.as_slice() else {
                    return Err(Error::Shape("invalid residual projection"));
                };
                let mixed = [a + residual[0], b + residual[1]];
                backend.matvec(Matrix::new(4, 2, &HEAD)?, &mixed)
            }
        }
    }
}
