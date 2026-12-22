//! Original, deterministic toy token models; no upstream code or weights.

use crate::{Backend, Error, Matrix, Model, ModelSession, ModelSpec, Result, Token};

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
    Contextual,
}

impl Fixture {
    pub const ALL: [Self; 3] = [Self::Bigram, Self::Residual, Self::Contextual];
    pub fn name(self) -> &'static str {
        match self {
            Self::Bigram => "bigram",
            Self::Residual => "residual",
            Self::Contextual => "contextual",
        }
    }
}

struct ContextSession<'a> {
    backend: &'a dyn Backend,
    odd_ones: bool,
    last: Option<Token>,
}

impl ContextSession<'_> {
    fn observe(&mut self, token: Token) -> Result<()> {
        if token >= SPEC.vocab {
            return Err(Error::Request("fixture token is out of range"));
        }
        self.odd_ones ^= token == 1;
        self.last = Some(token);
        Ok(())
    }

    fn score(&self) -> Result<Vec<f32>> {
        // BOS predicts 1 or 2 depending on parity of earlier 1s. Other tokens
        // predict EOS. State size does not grow with sequence length.
        const HEAD: [f32; 12] = [0., 0., 0., 3., 0., 0., 0., 3., 0., 0., 0., 3.];
        let input = match self.last {
            Some(BOS) if self.odd_ones => [0., 1., 0.],
            Some(BOS) => [1., 0., 0.],
            Some(_) => [0., 0., 1.],
            None => return Err(Error::Request("fixture needs a last token")),
        };
        self.backend.matvec(Matrix::new(4, 3, &HEAD)?, &input)
    }
}

impl ModelSession for ContextSession<'_> {
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        self.odd_ones = false;
        self.last = None;
        for &token in prompt {
            self.observe(token)?;
        }
        self.score()
    }

    fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
        if self.last.is_none() {
            return Err(Error::Request("prefill must run before decode"));
        }
        self.observe(token)?;
        self.score()
    }
}

impl Model for Fixture {
    fn spec(&self) -> ModelSpec {
        SPEC
    }
    fn start<'a>(&'a self, backend: &'a dyn Backend) -> Result<Box<dyn ModelSession + 'a>> {
        if matches!(self, Self::Contextual) {
            Ok(Box::new(ContextSession {
                backend,
                odd_ones: false,
                last: None,
            }))
        } else {
            Ok(Box::new(crate::FullPrefix {
                model: self,
                backend,
                context: Vec::new(),
            }))
        }
    }

    fn logits(&self, backend: &dyn Backend, context: &[Token]) -> Result<Vec<f32>> {
        let token = *context
            .last()
            .ok_or(Error::Request("fixture needs a last token"))? as usize;
        if token >= SPEC.vocab as usize {
            return Err(Error::Request("fixture token is out of range"));
        }
        match self {
            Self::Contextual => self.start(backend)?.prefill(context),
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
