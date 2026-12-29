//! The prepared pipeline and its per-request device workspace.
use super::{Cuda, CudaSlice, CudaWeights, check_width, cuda_error};
use crate::pipeline::{PipelineWorkspace, PreparedPipeline};
use crate::{Error, Result};

pub(super) enum CudaLayer<'a> {
    Linear(CudaWeights<'a>),
    Relu,
    AddInput,
}

pub(super) struct CudaPipeline<'a> {
    pub(super) backend: &'a Cuda,
    pub(super) layers: Vec<CudaLayer<'a>>,
    pub(super) widths: (u32, u32),
}

// spec: session-resident-activations-02
impl PreparedPipeline for CudaPipeline<'_> {
    fn widths(&self) -> (u32, u32) {
        self.widths
    }

    fn start(&self) -> Result<Box<dyn PipelineWorkspace + '_>> {
        let alloc = |width: u32| {
            self.backend
                .stream
                .alloc_zeros::<f32>(width as usize)
                .map_err(cuda_error("workspace allocation"))
        };
        let mut activations = vec![alloc(self.widths.0)?];
        for layer in &self.layers {
            if let CudaLayer::Linear(weights) = layer {
                activations.push(alloc(weights.rows)?);
            }
        }
        Ok(Box::new(CudaWorkspace {
            pipeline: self,
            activations,
            failed: false,
        }))
    }
}

pub(super) struct CudaWorkspace<'a> {
    pipeline: &'a CudaPipeline<'a>,
    // Index 0 is the unmodified original input. The remaining entries are the
    // exact outputs of successive linear layers, overwritten on every evaluation.
    activations: Vec<CudaSlice<f32>>,
    failed: bool,
}

impl CudaWorkspace<'_> {
    fn enqueue(&mut self, input: &[f32], output: &mut [f32]) -> Result<()> {
        let gpu = self.pipeline.backend;
        gpu.stream
            .memcpy_htod(input, &mut self.activations[0])
            .map_err(cuda_error("workspace input transfer"))?;
        let mut current = 0;
        for layer in &self.pipeline.layers {
            match layer {
                CudaLayer::Linear(weights) => {
                    let (prior, next) = self.activations.split_at_mut(current + 1);
                    gpu.dispatch_matvec(
                        &weights.data,
                        weights.rows,
                        weights.cols,
                        &prior[current],
                        &mut next[0],
                    )?;
                    current += 1;
                }
                CudaLayer::Relu => gpu.dispatch_pointwise(&mut self.activations[current], None)?,
                CudaLayer::AddInput => {
                    let (original, rest) = self
                        .activations
                        .split_first_mut()
                        .expect("validated pipeline has input");
                    gpu.dispatch_pointwise(&mut rest[current - 1], Some(original))?;
                }
            }
        }
        gpu.stream
            .memcpy_dtoh(&self.activations[current], output)
            .map_err(cuda_error("workspace output transfer"))?;
        Ok(())
    }
}

impl PipelineWorkspace for CudaWorkspace<'_> {
    fn evaluate(&mut self, input: &[f32]) -> Result<Vec<f32>> {
        if self.failed {
            return Err(Error::Backend(
                "CUDA pipeline workspace already failed".into(),
            ));
        }
        check_width(input, self.pipeline.widths.0)?;
        let mut output = vec![0.0; self.pipeline.widths.1 as usize];
        let enqueue = self.enqueue(input, &mut output);
        // Drain submitted work before borrowed host input/output can go out of
        // scope, including late copy/launch error paths. Keep the first error.
        let sync = self
            .pipeline
            .backend
            .stream
            .synchronize()
            .map_err(cuda_error("workspace synchronization"));
        let result = enqueue.and(sync);
        self.failed = result.is_err();
        result.map(|()| output)
    }
}
