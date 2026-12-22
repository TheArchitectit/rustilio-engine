//! Initial synchronous, single-device CUDA backend. No CPU fallback.

use crate::{Backend, Error, Matrix, PreparedMatvec, Result};
use cudarc::{
    driver::{CudaContext, CudaFunction, CudaSlice, CudaStream, LaunchConfig, PushKernelArg},
    nvrtc::{CompileOptions, Ptx, compile_ptx_with_opts},
};
use std::sync::Arc;

const KERNEL: &str = include_str!("../cuda/matvec.cu");
const SYMBOL: &str = "matvec_f32";
const BLOCK_ROWS: u32 = 128;

fn cuda_error(stage: &'static str) -> impl FnOnce(cudarc::driver::DriverError) -> Error {
    move |err| Error::Backend(format!("CUDA {stage}: {err:?}"))
}

fn compile(architecture: &str) -> Result<Ptx> {
    // SAFETY: checks whether a loader candidate opens; it launches no device work.
    if !unsafe { cudarc::nvrtc::sys::is_culib_present() } {
        return Err(Error::Backend("CUDA NVRTC is not loadable. Install CUDA Toolkit 12.8 NVRTC and check the library search path.".into()));
    }
    compile_ptx_with_opts(
        KERNEL,
        CompileOptions {
            fmad: Some(false),
            options: vec![format!("--gpu-architecture={architecture}")],
            name: Some("matvec.cu".into()),
            ..Default::default()
        },
    )
    .map_err(|err| {
        Error::Backend(format!(
            "CUDA NVRTC compilation for {architecture}: {err:?}"
        ))
    })
}

/// Compile the exact launch kernel for the Ada parity target without needing a device.
pub fn compile_ada_ptx() -> Result<String> {
    Ok(compile("compute_89")?.to_src())
}

pub struct Cuda {
    stream: Arc<CudaStream>,
    matvec: CudaFunction,
    description: String,
}

impl Cuda {
    pub fn new(device: usize) -> Result<Self> {
        if device > i32::MAX as usize {
            return Err(Error::Request("CUDA device index is out of range"));
        }
        // SAFETY: only tests dynamic loading, not whether a device actually works.
        if !unsafe { cudarc::driver::sys::is_culib_present() } {
            return Err(Error::Backend("CUDA driver library is not loadable. Install the NVIDIA driver on the GPU host; no CPU fallback was used.".into()));
        }
        let ctx = CudaContext::new(device).map_err(cuda_error("initialization"))?;
        let name = ctx.name().map_err(cuda_error("device name"))?;
        let (major, minor) = ctx
            .compute_capability()
            .map_err(cuda_error("device capability"))?;
        let ptx = compile(&format!("compute_{major}{minor}"))?;
        let module = ctx.load_module(ptx).map_err(cuda_error("PTX loading"))?;
        let matvec = module
            .load_function(SYMBOL)
            .map_err(cuda_error("kernel lookup"))?;
        let stream = ctx.new_stream().map_err(cuda_error("stream creation"))?;
        Ok(Self {
            stream,
            matvec,
            description: format!("device {device}: {name}, sm_{major}{minor}"),
        })
    }

    pub fn description(&self) -> &str {
        &self.description
    }
}

impl Cuda {
    fn apply_resident(
        &self,
        weights_dev: &CudaSlice<f32>,
        rows: u32,
        cols: u32,
        input: &[f32],
    ) -> Result<Vec<f32>> {
        if input.len() != cols as usize {
            return Err(Error::Shape("input length must equal columns"));
        }
        let mut output_dev = self
            .stream
            .alloc_zeros::<f32>(rows as usize)
            .map_err(cuda_error("output allocation"))?;
        let input_dev = self
            .stream
            .clone_htod(input)
            .map_err(cuda_error("input transfer"))?;
        let config = LaunchConfig {
            grid_dim: (rows.div_ceil(BLOCK_ROWS), 1, 1),
            block_dim: (BLOCK_ROWS, 1, 1),
            shared_mem_bytes: 0,
        };
        let mut args = self.stream.launch_builder(&self.matvec);
        args.arg(&mut output_dev)
            .arg(weights_dev)
            .arg(&input_dev)
            .arg(&rows)
            .arg(&cols);
        // SAFETY: argument order and widths match the embedded C signature. The
        // checked shapes cover every read and exactly one thread writes each row.
        // All buffers are on this context/stream and remain live through the copy.
        unsafe { args.launch(config) }.map_err(cuda_error("kernel launch"))?;
        // Preallocate initialized memory; the CUDA copy still writes all rows.
        let mut output = vec![0.0_f32; rows as usize];
        self.stream
            .memcpy_dtoh(&output_dev, &mut output)
            .map_err(cuda_error("output transfer"))?;
        self.stream
            .synchronize()
            .map_err(cuda_error("stream synchronization"))?;
        Ok(output)
    }
}

struct CudaWeights<'a> {
    backend: &'a Cuda,
    data: CudaSlice<f32>,
    rows: u32,
    cols: u32,
}

impl PreparedMatvec for CudaWeights<'_> {
    fn shape(&self) -> (u32, u32) {
        (self.rows, self.cols)
    }

    fn apply(&self, input: &[f32]) -> Result<Vec<f32>> {
        self.backend
            .apply_resident(&self.data, self.rows, self.cols, input)
    }
}

impl Backend for Cuda {
    fn matvec(&self, weights: Matrix<'_>, input: &[f32]) -> Result<Vec<f32>> {
        weights.check_input(input)?;
        self.prepare_matvec(weights)?.apply(input)
    }

    fn prepare_matvec<'a>(&'a self, weights: Matrix<'_>) -> Result<Box<dyn PreparedMatvec + 'a>> {
        let data = self
            .stream
            .clone_htod(weights.data())
            .map_err(cuda_error("weight upload"))?;
        self.stream
            .synchronize()
            .map_err(cuda_error("weight upload synchronization"))?;
        Ok(Box::new(CudaWeights {
            backend: self,
            data,
            rows: weights.rows(),
            cols: weights.cols(),
        }))
    }
}
