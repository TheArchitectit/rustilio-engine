// spec: session-resident-activations-03
//! Original, deterministic toy token models; no upstream code or weights.

use crate::{Backend, Error, Matrix, Model, ModelSession, ModelSpec, PreparedModel, Result, Token};

use crate::pipeline::{Layer, Pipeline, PipelineWorkspace, PreparedPipeline};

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
    /// The contextual scoring rule with a three-token context. It is a real
    /// deterministic model used to exercise the request-boundary limit without
    /// shrinking a mock's specification.
    Tiny,
}

#[derive(Clone, Copy)]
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
            Self::Tiny => "tiny",
        }
    }

    /// The model-scope specification. Every fixture shares the vocabulary and
    /// EOS; `Tiny` carries a three-token context for boundary coverage.
    pub fn model_spec(self) -> ModelSpec {
        ModelSpec {
            max_context: match self {
                Self::Tiny => 3,
                _ => SPEC.max_context,
            },
            ..SPEC
        }
    }

    /// Load model-scope weights once; keep this value across requests.
    pub fn prepare(self, backend: &dyn Backend) -> Result<PreparedFixture<'_>> {
        let layers: &[_] = match self {
            Self::Bigram => &[Layer::Linear(Projection::Bigram.weights()?)],
            Self::Residual => &[
                Layer::Linear(Projection::Up.weights()?),
                Layer::Relu,
                Layer::Linear(Projection::Down.weights()?),
                Layer::AddInput,
                Layer::Linear(Projection::ResidualHead.weights()?),
            ],
            Self::Contextual | Self::Tiny => &[Layer::Linear(Projection::ContextHead.weights()?)],
        };
        Ok(PreparedFixture {
            model: self,
            pipeline: backend.prepare_pipeline(Pipeline::new(layers)?)?,
        })
    }
}

pub struct PreparedFixture<'a> {
    model: Fixture,
    pipeline: Box<dyn PreparedPipeline + 'a>,
}

trait FixtureRunner {
    fn score(&mut self, fixture: Fixture, input: &[f32]) -> Result<Vec<f32>>;
}

struct Unprepared<'a>(&'a dyn Backend);

impl FixtureRunner for Unprepared<'_> {
    fn score(&mut self, fixture: Fixture, input: &[f32]) -> Result<Vec<f32>> {
        let project = |key: Projection, vector: &[f32]| self.0.matvec(key.weights()?, vector);
        match fixture {
            Fixture::Bigram => project(Projection::Bigram, input),
            Fixture::Contextual | Fixture::Tiny => project(Projection::ContextHead, input),
            Fixture::Residual => {
                let mut hidden = project(Projection::Up, input)?;
                for value in &mut hidden {
                    *value = value.max(0.0);
                }
                let projected = project(Projection::Down, &hidden)?;
                let [a, b] = projected.as_slice() else {
                    return Err(Error::Shape("invalid residual projection"));
                };
                let mixed = [a + input[0], b + input[1]];
                project(Projection::ResidualHead, &mixed)
            }
        }
    }
}

impl FixtureRunner for Box<dyn PipelineWorkspace + '_> {
    fn score(&mut self, _: Fixture, input: &[f32]) -> Result<Vec<f32>> {
        self.evaluate(input)
    }
}

struct FixtureSession<R> {
    model: Fixture,
    runner: R,
    odd_ones: bool,
    last: Option<Token>,
}

impl<R: FixtureRunner> FixtureSession<R> {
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

    fn score(&mut self) -> Result<Vec<f32>> {
        let token = self
            .last
            .ok_or(Error::Request("fixture needs a last token"))?;
        let mut one_hot = [0.; 4];
        let input: &[f32] = match self.model {
            Fixture::Bigram => {
                one_hot[token as usize] = 1.0;
                &one_hot
            }
            Fixture::Residual => {
                const EMBED: [[f32; 2]; 4] = [[-1., -1.], [0., 2.], [2., 0.], [0., 2.]];
                &EMBED[token as usize]
            }
            Fixture::Contextual | Fixture::Tiny => match token {
                // BOS predicts 1 or 2 depending on parity of earlier 1s. Other tokens predict EOS.
                BOS if self.odd_ones => &[0., 1., 0.],
                BOS => &[1., 0., 0.],
                _ => &[0., 0., 1.],
            },
        };
        self.runner.score(self.model, input)
    }
}

impl<R: FixtureRunner> ModelSession for FixtureSession<R> {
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
        self.model_spec()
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
        self.model.model_spec()
    }
    fn start(&self) -> Result<Box<dyn ModelSession + '_>> {
        Ok(Box::new(FixtureSession::new(
            self.model,
            self.pipeline.start()?,
        )))
    }
}
