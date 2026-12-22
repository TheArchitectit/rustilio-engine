//! Original, deterministic toy token models; no upstream code or weights.

use crate::{
    Backend, Error, Matrix, Model, ModelSession, ModelSpec, PreparedMatvec, PreparedModel, Result,
    Token,
};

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Projection {
    Bigram,
    Up,
    Down,
    ResidualHead,
    ContextHead,
}

impl Projection {
    fn weights(self) -> Result<Matrix<'static>> {
        match self {
            Self::Bigram => Matrix::new(
                4,
                4,
                &[
                    0., 0., 0., 0., 3., 0., 0., 0., 0., 3., 0., 0., 0., 0., 3., 3.,
                ],
            ),
            Self::Up => Matrix::new(3, 2, &[1., 0., 0., 1., 1., 1.]),
            Self::Down => Matrix::new(2, 3, &[0.5, 0., 0.125, 0., 0.5, 0.125]),
            Self::ResidualHead => Matrix::new(4, 2, &[0., 0., 2., 0., -1., -1., 0., 2.]),
            Self::ContextHead => {
                Matrix::new(4, 3, &[0., 0., 0., 3., 0., 0., 0., 3., 0., 0., 0., 3.])
            }
        }
    }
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

    /// Load model-scope weights once; keep this value across requests.
    pub fn prepare(self, backend: &dyn Backend) -> Result<PreparedFixture<'_>> {
        let keys: &[Projection] = match self {
            Self::Bigram => &[Projection::Bigram],
            Self::Residual => &[Projection::Up, Projection::Down, Projection::ResidualHead],
            Self::Contextual => &[Projection::ContextHead],
        };
        let projections = keys
            .iter()
            .map(|&key| Ok((key, backend.prepare_matvec(key.weights()?)?)))
            .collect::<Result<_>>()?;
        Ok(PreparedFixture {
            model: self,
            projections,
        })
    }
}

pub struct PreparedFixture<'a> {
    model: Fixture,
    projections: Vec<(Projection, Box<dyn PreparedMatvec + 'a>)>,
}

trait ProjectionRunner {
    fn project(&self, key: Projection, input: &[f32]) -> Result<Vec<f32>>;
}
struct Unprepared<'a>(&'a dyn Backend);

impl ProjectionRunner for Unprepared<'_> {
    fn project(&self, key: Projection, input: &[f32]) -> Result<Vec<f32>> {
        self.0.matvec(key.weights()?, input)
    }
}
impl ProjectionRunner for &PreparedFixture<'_> {
    fn project(&self, key: Projection, input: &[f32]) -> Result<Vec<f32>> {
        let (_, projection) = self
            .projections
            .iter()
            .find(|(id, _)| *id == key)
            .ok_or(Error::Shape("missing prepared fixture projection"))?;
        projection.apply(input)
    }
}

struct FixtureSession<R> {
    model: Fixture,
    runner: R,
    odd_ones: bool,
    last: Option<Token>,
}

impl<R: ProjectionRunner> FixtureSession<R> {
    fn new(model: Fixture, runner: R) -> Self {
        Self {
            model,
            runner,
            odd_ones: false,
            last: None,
        }
    }

    fn observe(&mut self, token: Token) -> Result<()> {
        if token >= SPEC.vocab {
            return Err(Error::Request("fixture token is out of range"));
        }
        self.odd_ones ^= token == 1;
        self.last = Some(token);
        Ok(())
    }

    fn score(&self) -> Result<Vec<f32>> {
        let token = self
            .last
            .ok_or(Error::Request("fixture needs a last token"))?;
        match self.model {
            Fixture::Bigram => {
                let mut one_hot = [0.; 4];
                one_hot[token as usize] = 1.0;
                self.runner.project(Projection::Bigram, &one_hot)
            }
            Fixture::Residual => {
                const EMBED: [[f32; 2]; 4] = [[-1., -1.], [0., 2.], [2., 0.], [0., 2.]];
                let residual = EMBED[token as usize];
                let hidden = self.runner.project(Projection::Up, &residual)?;
                let hidden: Vec<_> = hidden.into_iter().map(|x| x.max(0.)).collect();
                let projected = self.runner.project(Projection::Down, &hidden)?;
                let [a, b] = projected.as_slice() else {
                    return Err(Error::Shape("invalid residual projection"));
                };
                let mixed = [a + residual[0], b + residual[1]];
                self.runner.project(Projection::ResidualHead, &mixed)
            }
            Fixture::Contextual => {
                // BOS predicts 1 or 2 depending on parity of earlier 1s. Other tokens predict EOS.
                let input = match token {
                    BOS if self.odd_ones => [0., 1., 0.],
                    BOS => [1., 0., 0.],
                    _ => [0., 0., 1.],
                };
                self.runner.project(Projection::ContextHead, &input)
            }
        }
    }
}

impl<R: ProjectionRunner> ModelSession for FixtureSession<R> {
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
        Ok(Box::new(FixtureSession::new(*self, Unprepared(backend))))
    }
    fn logits(&self, backend: &dyn Backend, context: &[Token]) -> Result<Vec<f32>> {
        FixtureSession::new(*self, Unprepared(backend)).prefill(context)
    }
}

impl PreparedModel for PreparedFixture<'_> {
    fn spec(&self) -> ModelSpec {
        SPEC
    }
    fn start(&self) -> Result<Box<dyn ModelSession + '_>> {
        Ok(Box::new(FixtureSession::new(self.model, self)))
    }
}
