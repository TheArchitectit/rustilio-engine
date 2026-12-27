// spec: session-resident-activations-01
//! Checked FP32 pipelines with immutable weights and request-owned workspaces.

use crate::{Backend, Error, Matrix, PreparedMatvec, Result};

/// One step in a linear chain. `AddInput` always uses the original pipeline input.
#[derive(Clone, Copy)]
pub enum Layer<'a> {
    Linear(Matrix<'a>),
    Relu,
    AddInput,
}

/// A fully checked pipeline layout; its layers cannot be modified after validation.
#[derive(Clone, Copy)]
pub struct Pipeline<'a> {
    layers: &'a [Layer<'a>],
    input: u32,
    output: u32,
}

impl<'a> Pipeline<'a> {
    pub fn new(layers: &'a [Layer<'a>]) -> Result<Self> {
        let Some(Layer::Linear(first)) = layers.first() else {
            return Err(Error::Shape("pipeline must begin with a linear layer"));
        };
        let input = first.cols();
        let mut width = input;
        for layer in layers {
            match layer {
                Layer::Linear(matrix) if matrix.cols() == width => width = matrix.rows(),
                Layer::Linear(_) => return Err(Error::Shape("pipeline linear widths must match")),
                Layer::Relu => (),
                Layer::AddInput if width == input => (),
                Layer::AddInput => {
                    return Err(Error::Shape("pipeline skip width must match input"));
                }
            }
        }
        Ok(Self {
            layers,
            input,
            output: width,
        })
    }

    pub fn layers(self) -> &'a [Layer<'a>] {
        self.layers
    }

    /// Input and output widths, in that order.
    pub fn widths(self) -> (u32, u32) {
        (self.input, self.output)
    }
}

pub trait PreparedPipeline {
    /// Input and output widths, in that order.
    fn widths(&self) -> (u32, u32);
    /// Create a workspace that borrows the weights and has no shared mutable activations.
    fn start(&self) -> Result<Box<dyn PipelineWorkspace + '_>>;
}

pub trait PipelineWorkspace {
    /// Evaluate synchronously. A wrong-width input leaves the workspace usable.
    /// After any execution error, discard the workspace.
    fn evaluate(&mut self, input: &[f32]) -> Result<Vec<f32>>;
}

pub(crate) fn check_width(input: &[f32], width: u32) -> Result<()> {
    if input.len() != width as usize {
        return Err(Error::Shape(
            "activation length must equal pipeline input width",
        ));
    }
    Ok(())
}

enum HostLayer<'a> {
    Linear(Box<dyn PreparedMatvec + 'a>, u32),
    Relu,
    AddInput,
}

struct HostPipeline<'a> {
    layers: Vec<HostLayer<'a>>,
    widths: (u32, u32),
}

pub(crate) fn prepare_host<'a>(
    backend: &'a (impl Backend + ?Sized),
    plan: Pipeline<'_>,
) -> Result<Box<dyn PreparedPipeline + 'a>> {
    let layers = plan
        .layers()
        .iter()
        .map(|layer| {
            Ok(match *layer {
                Layer::Linear(weights) => {
                    HostLayer::Linear(backend.prepare_matvec(weights)?, weights.rows())
                }
                Layer::Relu => HostLayer::Relu,
                Layer::AddInput => HostLayer::AddInput,
            })
        })
        .collect::<Result<_>>()?;
    Ok(Box::new(HostPipeline {
        layers,
        widths: plan.widths(),
    }))
}

impl PreparedPipeline for HostPipeline<'_> {
    fn widths(&self) -> (u32, u32) {
        self.widths
    }

    fn start(&self) -> Result<Box<dyn PipelineWorkspace + '_>> {
        Ok(Box::new(HostWorkspace {
            pipeline: self,
            failed: false,
        }))
    }
}

struct HostWorkspace<'a> {
    pipeline: &'a HostPipeline<'a>,
    failed: bool,
}

impl HostWorkspace<'_> {
    fn run(&self, input: &[f32]) -> Result<Vec<f32>> {
        let mut current = Vec::new();
        for layer in &self.pipeline.layers {
            match layer {
                HostLayer::Linear(projection, width) => {
                    let src = if current.is_empty() { input } else { &current };
                    current = projection.apply(src)?;
                    if current.len() != *width as usize {
                        return Err(Error::Shape("backend returned the wrong activation width"));
                    }
                }
                HostLayer::Relu => current.iter_mut().for_each(|x| *x = x.max(0.0)),
                HostLayer::AddInput => current.iter_mut().zip(input).for_each(|(x, y)| *x += y),
            }
        }
        Ok(current)
    }
}

impl PipelineWorkspace for HostWorkspace<'_> {
    fn evaluate(&mut self, input: &[f32]) -> Result<Vec<f32>> {
        if self.failed {
            return Err(Error::Backend("pipeline workspace already failed".into()));
        }
        check_width(input, self.pipeline.widths.0)?;
        let result = self.run(input);
        self.failed = result.is_err();
        result
    }
}
