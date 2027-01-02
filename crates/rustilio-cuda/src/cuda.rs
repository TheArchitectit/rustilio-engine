//! Initial synchronous, single-device CUDA backend. No CPU fallback.
// spec: drv-sel-01, drv-sel-02, drv-sel-05, drv-sel-06

mod packed;
mod pipeline;

// The counter carrier. Both files have the same method surface; the feature
// decides whether the numbers exist, never which sites call them.
#[cfg(feature = "cuda-counters")]
mod metrics;
#[cfg(not(feature = "cuda-counters"))]
#[path = "cuda/metrics_off.rs"]
mod metrics;

use crate::nvrtc_compat;
use crate::pipeline::{Layer, Pipeline, PreparedPipeline, check_width};
use crate::tuning::{CudaTuning, ResolvedTuning};
use crate::{Backend, BackendKind, Error, Matrix, PreparedMatvec, Result};
use cudarc::{
    driver::{CudaContext, CudaFunction, CudaSlice, CudaStream, LaunchConfig, PushKernelArg},
    nvrtc::Ptx,
};
use std::sync::Arc;

use metrics::CudaCounters;
use packed::{CudaPacked, packed_grid, transpose_packed};
use pipeline::{CudaLayer, CudaPipeline};

pub(crate) const KERNEL: &str = include_str!("../cuda/matvec.cu");
/// PTX architecture the offline parity target is compiled for.
pub(crate) const ADA_ARCH: &str = "compute_89";
const BLOCK_ROWS: u32 = 128;

fn cuda_error(stage: &'static str) -> impl FnOnce(cudarc::driver::DriverError) -> Error {
    move |err| Error::Backend(format!("CUDA {stage}: {err:?}"))
}

/// Render `Cuda::description` from the loaded module's identity.
///
/// The NVRTC pair is the generation that produced the accepted PTX (the
/// `compiled.version` `select` returned), not whichever toolkit is newest:
/// `check-cuda` reports it as `nvrtc=<major>.<minor>` (nvrtc-sel-03). Kept as a
/// pure function so the string is asserted without a device or a module load.
// spec: nvrtc-sel-03
fn describe_device(
    device: usize,
    name: &str,
    capability: (i32, i32),
    driver: &str,
    nvrtc: (i32, i32),
) -> String {
    let (major, minor) = capability;
    let (nvrtc_major, nvrtc_minor) = nvrtc;
    format!(
        "device {device}: {name}, sm_{major}{minor}, driver={driver}, nvrtc={nvrtc_major}.{nvrtc_minor}"
    )
}

/// Compile the exact launch kernels for the Ada parity target.
///
/// This emits the candidate the runtime selection policy would use first
/// (nvrtc-sel-02): the pinned `RUSTILIO_NVRTC` library when set — compiled
/// alone, an explicit pin never silently falls back — otherwise the sole
/// candidate on a single-toolkit install, otherwise the candidate the local
/// driver accepts, exactly as `Cuda::new` selects. With several toolkits and
/// no device to ask this fails closed naming the blocker instead of guessing
/// a PTX ISA. A single candidate still compiles without any GPU.
pub fn compile_ada_ptx() -> Result<String> {
    crate::cuda_soname::anchor();
    // drv-pf-01: an explicit compile-ptx request runs the dispatch-free
    // preflight (driver identity plus NVRTC selection) before the pin or
    // multi-toolkit arms below, which create a context and load a module.
    let _pre = crate::driver::preflight::preflight(
        &crate::driver::SystemSources,
        &crate::driver::preflight::SystemNvrtcSources,
        std::env::var(crate::driver::ENV_DRIVER),
        nvrtc_compat::override_path(),
    )?;
    if let Some(pinned) = nvrtc_compat::override_path() {
        return Ok(nvrtc_compat::compile_with(&pinned, KERNEL, ADA_ARCH)?.ptx);
    }
    // The preflight above already refused an empty candidate set at
    // `preflight/nvrtc-generation` (it orders the same discovered list), so
    // this slice is never empty here.
    let candidates = nvrtc_compat::candidates();
    match candidates.as_slice() {
        [sole] => Ok(nvrtc_compat::compile_with(sole, KERNEL, ADA_ARCH)?.ptx),
        _ => {
            let ctx = CudaContext::new(0).map_err(|err| {
                Error::Backend(format!(
                    "CUDA NVRTC: {} toolkits found and no CUDA device to select against ({err:?}); set RUSTILIO_NVRTC to pin one",
                    candidates.len()
                ))
            })?;
            let (major, minor) = ctx
                .compute_capability()
                .map_err(cuda_error("device capability"))?;
            let arch = format!("compute_{major}{minor}");
            let (winner, ()) = nvrtc_compat::select(KERNEL, &arch, &mut |compiled| {
                ctx.load_module(Ptx::from_src(compiled.ptx.clone()))
                    .map(|_| ())
                    .map_err(|err| format!("driver rejected PTX: {err:?}"))
            })?;
            Ok(nvrtc_compat::compile_with(&winner.path, KERNEL, ADA_ARCH)?.ptx)
        }
    }
}

pub struct Cuda {
    stream: Arc<CudaStream>,
    matvec: CudaFunction,
    matvec_q6k: CudaFunction,
    matvec_batch: CudaFunction,
    matvec_q6k_batch: CudaFunction,
    matvec_q6k_fused: CudaFunction,
    matvec_q4k: CudaFunction,
    reduce_q6k: CudaFunction,
    relu: CudaFunction,
    add_input: CudaFunction,
    description: String,
    tuning: ResolvedTuning,
    /// Launch, synchronization, transfer and allocation counters (design Sec. 3.1).
    counters: CudaCounters,
}

impl Cuda {
    pub fn new(device: usize) -> Result<Self> {
        Self::with_tuning(device, CudaTuning::default())
    }

    /// Build with explicit tuning; environment overrides still apply.
    pub fn with_tuning(device: usize, tuning: CudaTuning) -> Result<Self> {
        crate::cuda_soname::anchor();
        if device > i32::MAX as usize {
            return Err(Error::Request("CUDA device index is out of range"));
        }
        // SAFETY: only tests dynamic loading, not whether a device actually works.
        if !unsafe { cudarc::driver::sys::is_culib_present() } {
            return Err(Error::Backend("CUDA driver library is not loadable. Install the NVIDIA driver on the GPU host; no CPU fallback was used.".into()));
        }
        // Availability outranks identity (the gate above), and a forced-kind
        // mismatch must cost no device initialisation. Never selects a backend.
        Self::new_with_tuning_trace(device, tuning, &mut |_| {})
    }

    /// The ordering seam behind [`Cuda::new`]: run the dispatch-free preflight,
    /// then open the first device context, announcing each step to `trace`.
    ///
    /// `Cuda::new` passes a no-op trace, so production behavior is unchanged.
    /// The seam exists so `tests/preflight_ordering.rs` can record that the
    /// preflight is announced before the context open (drv-pf-01) without a
    /// double standing in for either operation: the recorder delegates to the
    /// same real preflight and the same real `CudaContext::new`.
    ///
    /// This is a test seam, not a supported entry point: it must be called only
    /// after `Cuda::new`'s device-index and library-presence gates. Only the
    /// preflight and the first context open are traced; stream creation, module
    /// load, launch and transfer ordering is not observable through it.
    #[doc(hidden)]
    pub fn new_with_trace(device: usize, trace: &mut dyn FnMut(&'static str)) -> Result<Self> {
        Self::new_with_tuning_trace(device, CudaTuning::default(), trace)
    }

    fn new_with_tuning_trace(
        device: usize,
        tuning: CudaTuning,
        trace: &mut dyn FnMut(&'static str),
    ) -> Result<Self> {
        // Dispatch-free preflight (drv-pf-01): identity plus dispatch-free NVRTC
        // selection. Device acceptance stays below, after the context exists.
        trace("preflight");
        let pre = crate::driver::preflight::preflight(
            &crate::driver::SystemSources,
            &crate::driver::preflight::SystemNvrtcSources,
            std::env::var(crate::driver::ENV_DRIVER),
            crate::nvrtc_compat::override_path(),
        )?;
        trace("context");
        let ctx = CudaContext::new(device).map_err(cuda_error("initialization"))?;
        let total_vram = ctx.total_mem().map_err(cuda_error("device memory"))? as u64;
        let tuning = tuning
            .with_env()
            .map_err(Error::Backend)?
            .resolve(total_vram);
        let name = ctx.name().map_err(cuda_error("device name"))?;
        let (major, minor) = ctx
            .compute_capability()
            .map_err(cuda_error("device capability"))?;
        let arch = format!("compute_{major}{minor}");
        // spec: nvrtc-sel-01, nvrtc-sel-02, nvrtc-sel-03, nvrtc-sel-04
        // One pin policy in both paths (GAP-DRV-07): a set RUSTILIO_NVRTC is
        // first-only, exactly as compile_ada_ptx above; without a pin the
        // newer generation is compiled first, the next only after the previous
        // PTX is rejected. A newer toolkit can emit a PTX ISA this driver
        // rejects, older installed toolkits remain valid candidates, and every
        // rejection is retained for the failure report.
        let (compiled, module) = nvrtc_compat::select(KERNEL, &arch, &mut |compiled| {
            ctx.load_module(Ptx::from_src(compiled.ptx.clone()))
                .map_err(|err| format!("driver rejected PTX: {err:?}"))
        })?;
        let (nvrtc_major, nvrtc_minor) = compiled.version;
        let load = |symbol| {
            module
                .load_function(symbol)
                .map_err(cuda_error("kernel lookup"))
        };
        let matvec = load("matvec_f32")?;
        let matvec_q6k = load("matvec_q6k_q8k")?;
        let matvec_batch = load("matvec_f32_batch")?;
        let matvec_q6k_batch = load("matvec_q6k_q8k_batch")?;
        let matvec_q6k_fused = load("matvec_q6k_q8k_fused")?;
        let matvec_q4k = load("matvec_q4k_q8k")?;
        let reduce_q6k = load("reduce_q6k_partials")?;
        let relu = load("relu_f32")?;
        let add_input = load("add_input_f32")?;
        let stream = ctx.new_stream().map_err(cuda_error("stream creation"))?;
        Ok(Self {
            stream,
            matvec,
            matvec_q6k,
            matvec_batch,
            matvec_q6k_batch,
            matvec_q6k_fused,
            matvec_q4k,
            reduce_q6k,
            relu,
            add_input,
            counters: CudaCounters::new(),
            tuning,
            description: describe_device(
                device,
                &name,
                (major, minor),
                &pre.driver().summary(),
                (nvrtc_major, nvrtc_minor),
            ),
        })
    }

    pub fn description(&self) -> &str {
        &self.description
    }
}

impl Cuda {
    /// The one upload site per call: bytes are the host slice the driver was
    /// handed, and the copy is counted whether or not it succeeded.
    fn upload<T: cudarc::driver::DeviceRepr>(
        &self,
        host: &[T],
        stage: &'static str,
    ) -> Result<CudaSlice<T>> {
        let bytes = std::mem::size_of_val(host);
        self.counters.upload(
            self.stream.clone_htod(host).map_err(cuda_error(stage)),
            bytes,
        )
    }

    /// Upload into an existing activation buffer (the pipeline workspace).
    fn upload_into(
        &self,
        host: &[f32],
        device: &mut CudaSlice<f32>,
        stage: &'static str,
    ) -> Result<()> {
        let bytes = std::mem::size_of_val(host);
        self.counters.upload(
            self.stream
                .memcpy_htod(host, device)
                .map_err(cuda_error(stage)),
            bytes,
        )
    }

    fn download(
        &self,
        device: &CudaSlice<f32>,
        output: &mut [f32],
        stage: &'static str,
    ) -> Result<()> {
        let bytes = std::mem::size_of_val(output);
        self.counters.download(
            self.stream
                .memcpy_dtoh(device, output)
                .map_err(cuda_error(stage)),
            bytes,
        )
    }

    /// A zeroed f32 allocation that the caller returns.
    fn allocate_f32(&self, slots: usize, stage: &'static str) -> Result<CudaSlice<f32>> {
        self.counters
            .allocate(slots, std::mem::size_of::<f32>(), false);
        self.stream
            .alloc_zeros::<f32>(slots)
            .map_err(cuda_error(stage))
    }

    /// An f32 allocation for a kernel that writes every element before any
    /// read. Skipping the zeroing memset removes one device operation per
    /// projection; the caller must never expose the buffer on an error path.
    fn allocate_output_f32(&self, slots: usize, stage: &'static str) -> Result<CudaSlice<f32>> {
        self.counters
            .allocate(slots, std::mem::size_of::<f32>(), false);
        // SAFETY: every caller launches a kernel that writes all `slots`
        // elements before the matching download; a failed launch returns the
        // error and drops the buffer without reading it.
        unsafe { self.stream.alloc::<f32>(slots) }.map_err(cuda_error(stage))
    }

    /// An f32 allocation for per-call intermediate storage: the checked
    /// reduction-scratch partials at the two `checked_mul` sites. The Q6_K
    /// stage writes every slot, including zero for an empty slice, before the
    /// reduction reads it, so the zeroing memset is unnecessary.
    fn allocate_scratch_f32(&self, slots: usize, stage: &'static str) -> Result<CudaSlice<f32>> {
        self.counters
            .allocate(slots, std::mem::size_of::<f32>(), true);
        // SAFETY: the Q6_K stage writes every (slice, row) partial, including
        // zero for an empty slice, before the reduction reads it; a failed
        // launch returns the error and drops the buffer without reading it.
        unsafe { self.stream.alloc::<f32>(slots) }.map_err(cuda_error(stage))
    }

    fn synchronize(&self, stage: &'static str) -> Result<()> {
        self.counters
            .synchronize(self.stream.synchronize().map_err(cuda_error(stage)))
    }

    /// Count a launch, successful or not, before its error propagates.
    fn launch<T>(
        &self,
        result: std::result::Result<T, cudarc::driver::DriverError>,
        stage: &'static str,
    ) -> Result<T> {
        self.counters.launch(result.map_err(cuda_error(stage)))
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
        let mut output_dev = self.allocate_output_f32(rows as usize, "output allocation")?;
        let input_dev = self.upload(input, "input transfer")?;
        self.dispatch_matvec(weights_dev, rows, cols, &input_dev, &mut output_dev)?;
        let mut output = vec![0.0_f32; rows as usize];
        self.download(&output_dev, &mut output, "output transfer")?;
        self.synchronize("stream synchronization")?;
        Ok(output)
    }

    /// Quantize the activation against the resident Q6_K rows and reduce both
    /// in one launch; weights never return to the host.
    fn apply_packed_split(
        &self,
        weights_dev: &CudaSlice<u8>,
        rows: u32,
        cols: u32,
        input: &[f32],
    ) -> Result<Vec<f32>> {
        let blocks = crate::gguf::packed_blocks(rows, cols, weights_dev.len())?;
        if input.len() != cols as usize || input.iter().any(|x| !x.is_finite()) {
            return Err(Error::Shape(
                "Q6_K projection requires finite declared inputs",
            ));
        }
        let mut q8 = Vec::with_capacity(cols as usize);
        let mut scales = Vec::with_capacity(blocks);
        for chunk in input.as_chunks::<256>().0 {
            let (scale, values) = crate::gguf::quantize_q8k(chunk);
            scales.push(scale);
            q8.extend(values);
        }
        let q8_dev = self.upload(&q8, "input transfer")?;
        let scales_dev = self.upload(&scales, "scale transfer")?;
        let chunks = self.tuning.chunks_for(blocks);
        // Scratch cost: one partial per (slice, row), checked and failing
        // closed rather than overflowing the element count. The allocation is
        // the counted event; rows*chunks*4 is its reduction control.
        let partial_slots = (rows as usize)
            .checked_mul(chunks as usize)
            .ok_or(Error::Shape("Q6_K partial buffer element count overflows"))?;
        let mut partials_dev = self.allocate_scratch_f32(partial_slots, "partial allocation")?;
        let mut args = self.stream.launch_builder(&self.matvec_q6k);
        args.arg(&mut partials_dev)
            .arg(weights_dev)
            .arg(&q8_dev)
            .arg(&scales_dev)
            .arg(&rows)
            .arg(&cols)
            .arg(&chunks);
        // SAFETY: the packed length was checked against the shape, the
        // activation quant covers every column, and each (slice, row) thread
        // stores exactly one partial slot.
        self.launch(
            unsafe { args.launch(packed_grid(rows, chunks)) },
            "Q6_K launch",
        )?;
        let mut output_dev = self.allocate_output_f32(rows as usize, "output allocation")?;
        let single = 1u32;
        let mut reduce = self.stream.launch_builder(&self.reduce_q6k);
        reduce
            .arg(&mut output_dev)
            .arg(&partials_dev)
            .arg(&rows)
            .arg(&chunks)
            .arg(&single);
        // SAFETY: stage one filled every (slice, row) partial, and the ordered
        // reduction owns each output row exactly once.
        self.launch(
            unsafe { reduce.launch(packed_grid(rows, single)) },
            "Q6_K reduction",
        )?;
        let mut output = vec![0.0_f32; rows as usize];
        self.download(&output_dev, &mut output, "output transfer")?;
        self.synchronize("stream synchronization")?;
        if output.iter().any(|x| !x.is_finite()) {
            return Err(Error::InvalidLogits);
        }
        Ok(output)
    }

    fn matvec_q6k_q8k_batch_split(
        &self,
        rows: u32,
        cols: u32,
        packed: &[u8],
        inputs: &[&[f32]],
    ) -> Result<Vec<Vec<f32>>> {
        let blocks = crate::gguf::packed_blocks(rows, cols, packed.len())?;
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let batch = u32::try_from(inputs.len())
            .map_err(|_| Error::Request("batch exceeds the CUDA grid"))?;
        for input in inputs {
            if input.len() != cols as usize || input.iter().any(|x| !x.is_finite()) {
                return Err(Error::Shape(
                    "Q6_K projection requires finite declared inputs",
                ));
            }
        }
        let data = self.upload(&transpose_packed(rows, packed), "weight transfer")?;
        let mut q8 = Vec::with_capacity(cols as usize * inputs.len());
        let mut scales = Vec::with_capacity(blocks * inputs.len());
        for input in inputs {
            for chunk in input.as_chunks::<256>().0 {
                let (scale, values) = crate::gguf::quantize_q8k(chunk);
                scales.push(scale);
                q8.extend(values);
            }
        }
        let q8_dev = self.upload(&q8, "input transfer")?;
        let scales_dev = self.upload(&scales, "scale transfer")?;
        let chunks = self.tuning.chunks_for(blocks);
        // Scratch cost: one partial per (position, slice, row), checked and
        // failing closed rather than overflowing the element count.
        let partial_slots = (rows as usize)
            .checked_mul(chunks as usize)
            .and_then(|per_position| per_position.checked_mul(inputs.len()))
            .ok_or(Error::Shape("Q6_K partial buffer element count overflows"))?;
        let mut partials_dev = self.allocate_scratch_f32(partial_slots, "partial allocation")?;
        let mut args = self.stream.launch_builder(&self.matvec_q6k_batch);
        args.arg(&mut partials_dev)
            .arg(&data)
            .arg(&q8_dev)
            .arg(&scales_dev)
            .arg(&rows)
            .arg(&cols)
            .arg(&chunks)
            .arg(&batch);
        let config = LaunchConfig {
            grid_dim: (rows.div_ceil(BLOCK_ROWS), chunks, batch),
            block_dim: (BLOCK_ROWS, 1, 1),
            shared_mem_bytes: 0,
        };
        // SAFETY: the packed length was checked against the shape, every
        // activation plane covers all columns, and each (position, slice, row)
        // thread stores exactly one partial slot.
        self.launch(unsafe { args.launch(config) }, "batched Q6_K launch")?;
        let mut output_dev =
            self.allocate_output_f32(rows as usize * inputs.len(), "output allocation")?;
        let mut reduce = self.stream.launch_builder(&self.reduce_q6k);
        reduce
            .arg(&mut output_dev)
            .arg(&partials_dev)
            .arg(&rows)
            .arg(&chunks)
            .arg(&batch);
        // SAFETY: stage one filled every (position, slice, row) partial, and
        // the ordered reduction owns each (position, row) output exactly once.
        self.launch(
            unsafe { reduce.launch(packed_grid(rows, batch)) },
            "batched Q6_K reduction",
        )?;
        let mut output = vec![0.0_f32; rows as usize * inputs.len()];
        self.download(&output_dev, &mut output, "output transfer")?;
        self.synchronize("stream synchronization")?;
        if output.iter().any(|x| !x.is_finite()) {
            return Err(Error::InvalidLogits);
        }
        Ok(output
            .chunks_exact(rows as usize)
            .map(|row| row.to_vec())
            .collect())
    }

    /// The Q4_K x Q8_K projection: the same two-stage shape as the Q6_K split
    /// path (slice partials, then the ordered reduction), over 144-byte
    /// super-blocks. The arithmetic per sub-block is the host reference's, so a
    /// device run is compared with the operator and not with a dequantization.
    fn apply_packed_q4k(
        &self,
        weights_dev: &CudaSlice<u8>,
        rows: u32,
        cols: u32,
        input: &[f32],
    ) -> Result<Vec<f32>> {
        let blocks = crate::gguf::packed_q4k_blocks(rows, cols, weights_dev.len())?;
        if input.len() != cols as usize || input.iter().any(|x| !x.is_finite()) {
            return Err(Error::Shape(
                "Q4_K projection requires finite declared inputs",
            ));
        }
        let mut q8 = Vec::with_capacity(cols as usize);
        let mut scales = Vec::with_capacity(blocks);
        for chunk in input.as_chunks::<256>().0 {
            let (scale, values) = crate::gguf::quantize_q8k(chunk);
            scales.push(scale);
            q8.extend(values);
        }
        let q8_dev = self.upload(&q8, "input transfer")?;
        let scales_dev = self.upload(&scales, "scale transfer")?;
        let chunks = self.tuning.chunks_for(blocks);
        let partial_slots = (rows as usize)
            .checked_mul(chunks as usize)
            .ok_or(Error::Shape("Q4_K partial buffer element count overflows"))?;
        let mut partials_dev = self.allocate_scratch_f32(partial_slots, "partial allocation")?;
        let mut args = self.stream.launch_builder(&self.matvec_q4k);
        args.arg(&mut partials_dev)
            .arg(weights_dev)
            .arg(&q8_dev)
            .arg(&scales_dev)
            .arg(&rows)
            .arg(&cols)
            .arg(&chunks);
        // SAFETY: the packed length was checked against the Q4_K shape, the
        // activation quant covers every column, and each (slice, row) thread
        // stores exactly one partial slot.
        self.launch(
            unsafe { args.launch(packed_grid(rows, chunks)) },
            "Q4_K launch",
        )?;
        let mut output_dev = self.allocate_output_f32(rows as usize, "output allocation")?;
        let single = 1u32;
        let mut reduce = self.stream.launch_builder(&self.reduce_q6k);
        reduce
            .arg(&mut output_dev)
            .arg(&partials_dev)
            .arg(&rows)
            .arg(&chunks)
            .arg(&single);
        // SAFETY: stage one filled every (slice, row) partial, and the ordered
        // reduction owns each output row exactly once. The reduction kernel is
        // type-agnostic: it sums one float per slice in slice order.
        self.launch(
            unsafe { reduce.launch(packed_grid(rows, single)) },
            "Q4_K reduction",
        )?;
        let mut output = vec![0.0_f32; rows as usize];
        self.download(&output_dev, &mut output, "output transfer")?;
        self.synchronize("stream synchronization")?;
        if output.iter().any(|x| !x.is_finite()) {
            return Err(Error::InvalidLogits);
        }
        Ok(output)
    }

    fn apply_packed(
        &self,
        weights_dev: &CudaSlice<u8>,
        rows: u32,
        cols: u32,
        input: &[f32],
    ) -> Result<Vec<f32>> {
        if !self.tuning.decode_fused {
            return self.apply_packed_split(weights_dev, rows, cols, input);
        }
        let blocks = crate::gguf::packed_blocks(rows, cols, weights_dev.len())?;
        if input.len() != cols as usize || input.iter().any(|x| !x.is_finite()) {
            return Err(Error::Shape(
                "Q6_K projection requires finite declared inputs",
            ));
        }
        let mut q8 = Vec::with_capacity(cols as usize);
        let mut scales = Vec::with_capacity(blocks);
        for chunk in input.as_chunks::<256>().0 {
            let (scale, values) = crate::gguf::quantize_q8k(chunk);
            scales.push(scale);
            q8.extend(values);
        }
        let q8_dev = self.upload(&q8, "input transfer")?;
        let scales_dev = self.upload(&scales, "scale transfer")?;
        let chunks = self.tuning.chunks_for(blocks);
        let mut output_dev = self.allocate_output_f32(rows as usize, "output allocation")?;
        let single = 1u32;
        let mut args = self.stream.launch_builder(&self.matvec_q6k_fused);
        args.arg(&mut output_dev)
            .arg(weights_dev)
            .arg(&q8_dev)
            .arg(&scales_dev)
            .arg(&rows)
            .arg(&cols)
            .arg(&chunks)
            .arg(&single);
        let config = LaunchConfig {
            grid_dim: (rows.div_ceil(32), 1, 1),
            block_dim: (32, chunks, 1),
            shared_mem_bytes: 0,
        };
        // SAFETY: the packed length was checked against the shape, the
        // activation quant covers every column, and each block reduces its
        // slices in the same order as the two-kernel path.
        self.launch(unsafe { args.launch(config) }, "Q6_K fused launch")?;
        let mut output = vec![0.0_f32; rows as usize];
        self.download(&output_dev, &mut output, "output transfer")?;
        self.synchronize("stream synchronization")?;
        if output.iter().any(|x| !x.is_finite()) {
            return Err(Error::InvalidLogits);
        }
        Ok(output)
    }

    fn dispatch_matvec(
        &self,
        weights: &CudaSlice<f32>,
        rows: u32,
        cols: u32,
        input: &CudaSlice<f32>,
        output: &mut CudaSlice<f32>,
    ) -> Result<()> {
        if (rows as usize).checked_mul(cols as usize) != Some(weights.len())
            || input.len() != cols as usize
            || output.len() != rows as usize
            || rows == 0
            || rows > i32::MAX as u32
            || cols == 0
        {
            return Err(Error::Shape("invalid CUDA matvec buffers"));
        }
        let mut args = self.stream.launch_builder(&self.matvec);
        args.arg(output)
            .arg(weights)
            .arg(input)
            .arg(&rows)
            .arg(&cols);
        // SAFETY: exact checked matrix/vector sizes; arguments match the C
        // signature. Buffers are on this stream, with distinct output storage.
        self.launch(unsafe { args.launch(vector_grid(rows)) }, "matvec launch")?;
        Ok(())
    }

    fn dispatch_pointwise(
        &self,
        current: &mut CudaSlice<f32>,
        original: Option<&CudaSlice<f32>>,
    ) -> Result<()> {
        // Current is an exact linear layer output, hence fits u32 and is nonzero.
        let count = u32::try_from(current.len())
            .ok()
            .filter(|&count| count > 0 && count <= i32::MAX as u32)
            .ok_or(Error::Shape("invalid CUDA pointwise width"))?;
        if original.is_some_and(|buffer| buffer.len() != current.len()) {
            return Err(Error::Shape("invalid CUDA skip buffer width"));
        }
        let kernel = if original.is_some() {
            &self.add_input
        } else {
            &self.relu
        };
        let mut args = self.stream.launch_builder(kernel);
        args.arg(current);
        if let Some(original) = original {
            args.arg(original);
        }
        args.arg(&count);
        // SAFETY: each thread owns one in-bounds output element. Skip input is
        // a separate immutable allocation of the same validated width; both
        // buffers are on this stream, and argument types match the chosen kernel.
        self.launch(
            unsafe { args.launch(vector_grid(count)) },
            "pointwise launch",
        )?;
        Ok(())
    }
}

fn vector_grid(count: u32) -> LaunchConfig {
    LaunchConfig {
        grid_dim: (count.div_ceil(BLOCK_ROWS), 1, 1),
        block_dim: (BLOCK_ROWS, 1, 1),
        shared_mem_bytes: 0,
    }
}

pub(super) struct CudaWeights<'a> {
    backend: &'a Cuda,
    pub(super) data: CudaSlice<f32>,
    pub(super) rows: u32,
    pub(super) cols: u32,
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

/// Whether this backend retains packed Q6_K weights after preparation. One
/// predicate, not a literal: the storage rule, the tied head and the declared
/// placement plan all read it, so a plan can never promise a device set the
/// backend does not keep. It takes no instance because the plan is emitted
/// before the backend exists.
pub const fn retains_packed_q6k() -> bool {
    true
}

/// The peak device scratch one packed Q6_K projection call allocates beside the
/// resident weights: one partial per (slice, row), the output row and the
/// quantized activation with its scales. `Cuda::apply_packed` allocates these
/// per call and drops them, so the honest plan figure is the widest call's
/// peak, which in the product graph is the tied head.
pub fn packed_call_scratch_bytes(rows: u32, cols: u32) -> u64 {
    // The Q6_K block width every kernel here requires.
    const COLUMNS_PER_BLOCK: u64 = 256;
    const SLICE_LIMIT: u64 = 32;
    let blocks = u64::from(cols) / COLUMNS_PER_BLOCK;
    let slices = blocks.min(SLICE_LIMIT);
    let rows = u64::from(rows);
    rows * slices * 4 + rows * 4 + u64::from(cols) + blocks * 4
}

impl Backend for Cuda {
    /// The category this backend is. The trait's default is `Host`, which is the
    /// right answer for a host-mediated path and the wrong one here: every row
    /// that discloses where a projection ran reads this answer, so leaving the
    /// default in place made a real device run print `projection=host` for work
    /// the kernel did on the cell. Declared, not inferred from a successful
    /// call, and matched against `GraphPlan::backend` before any weight byte is
    /// read.
    #[cfg(unix)]
    fn kind(&self) -> BackendKind {
        BackendKind::Device
    }

    /// The device counters this backend keeps (design §3.1). With the counters
    /// compiled out the carrier answers the zero snapshot.
    fn counters(&self) -> crate::Counters {
        self.counters.snapshot()
    }

    fn prepares_packed_q6k(&self) -> bool {
        retains_packed_q6k()
    }

    /// The kernel `matvec_q4k_q8k` is compiled into this backend too, so a Q4_K
    /// span stored in the packed layout reduces on the device instead of being
    /// decoded and projected as F32. `packed_q4k_weights` is the device path the
    /// operator row reports.
    fn supports_q4k_q8k(&self) -> bool {
        true
    }

    /// The ad-hoc Q4_K span path, the exact twin of `matvec_q6k_q8k` above.
    fn matvec_q4k_q8k(
        &self,
        rows: u32,
        cols: u32,
        packed: &[u8],
        input: &[f32],
    ) -> Result<Vec<f32>> {
        crate::gguf::packed_q4k_blocks(rows, cols, packed.len())?;
        let data = self.upload(&transpose_packed(rows, packed), "weight transfer")?;
        self.apply_packed_q4k(&data, rows, cols, input)
    }

    /// The kernel `matvec_q6k_q8k` is compiled into this backend, so Q6_K
    /// spans reduce on the device instead of decoding to F32 per call.
    fn supports_q6k_q8k(&self) -> bool {
        true
    }

    /// The ad-hoc span path uploads the same transposed layout and reduces on
    /// the device, so an unplanned Q6_K projection never falls back to a host
    /// decode while the capability claims device support.
    fn matvec_q6k_q8k(
        &self,
        rows: u32,
        cols: u32,
        packed: &[u8],
        input: &[f32],
    ) -> Result<Vec<f32>> {
        crate::gguf::packed_blocks(rows, cols, packed.len())?;
        let data = self.upload(&transpose_packed(rows, packed), "weight transfer")?;
        self.apply_packed(&data, rows, cols, input)
    }

    fn prepare_packed<'a>(
        &'a self,
        rows: u32,
        cols: u32,
        packed: &[u8],
    ) -> Result<Option<Box<dyn PreparedMatvec + 'a>>> {
        crate::gguf::packed_blocks(rows, cols, packed.len())?;
        let data = self.upload(&transpose_packed(rows, packed), "weight transfer")?;
        self.synchronize("weight upload synchronization")?;
        Ok(Some(Box::new(CudaPacked {
            backend: self,
            data,
            rows,
            cols,
        })))
    }

    fn matvec(&self, weights: Matrix<'_>, input: &[f32]) -> Result<Vec<f32>> {
        weights.check_input(input)?;
        self.prepare_matvec(weights)?.apply(input)
    }

    /// One launch for the whole batch: the weight tile and all position
    /// activations cross PCIe once, and one thread per (position, row) reduces
    /// against the resident weights.
    fn matvec_batch(&self, weights: Matrix<'_>, inputs: &[&[f32]]) -> Result<Vec<Vec<f32>>> {
        for input in inputs {
            weights.check_input(input)?;
        }
        let rows = weights.rows();
        let cols = weights.cols();
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let batch = u32::try_from(inputs.len())
            .map_err(|_| Error::Request("batch exceeds the CUDA grid"))?;
        let flat: Vec<f32> = inputs
            .iter()
            .flat_map(|input| input.iter().copied())
            .collect();
        let weights_dev = self.upload(weights.data(), "weight transfer")?;
        let inputs_dev = self.upload(&flat, "input transfer")?;
        let mut output_dev =
            self.allocate_output_f32(rows as usize * inputs.len(), "output allocation")?;
        let mut args = self.stream.launch_builder(&self.matvec_batch);
        args.arg(&mut output_dev)
            .arg(&weights_dev)
            .arg(&inputs_dev)
            .arg(&rows)
            .arg(&cols)
            .arg(&batch);
        let config = LaunchConfig {
            grid_dim: (rows.div_ceil(BLOCK_ROWS), batch, 1),
            block_dim: (BLOCK_ROWS, 1, 1),
            shared_mem_bytes: 0,
        };
        // SAFETY: buffers match the checked matrix shape, one thread owns one
        // (position, row) output, and the grid covers exactly the batch.
        self.launch(unsafe { args.launch(config) }, "batched matvec launch")?;
        let mut output = vec![0.0_f32; rows as usize * inputs.len()];
        self.download(&output_dev, &mut output, "output transfer")?;
        self.synchronize("stream synchronization")?;
        Ok(output
            .chunks_exact(rows as usize)
            .map(|row| row.to_vec())
            .collect())
    }

    /// Q6_K weights and all position activations upload once; the split
    /// reduction runs as two launches over the whole prompt chunk — one
    /// partial per (position, slice, row), then the ordered reduction.
    fn matvec_q6k_q8k_batch(
        &self,
        rows: u32,
        cols: u32,
        packed: &[u8],
        inputs: &[&[f32]],
    ) -> Result<Vec<Vec<f32>>> {
        if !self.tuning.prefill_fused {
            return self.matvec_q6k_q8k_batch_split(rows, cols, packed, inputs);
        }
        let blocks = crate::gguf::packed_blocks(rows, cols, packed.len())?;
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let batch = u32::try_from(inputs.len())
            .map_err(|_| Error::Request("batch exceeds the CUDA grid"))?;
        for input in inputs {
            if input.len() != cols as usize || input.iter().any(|x| !x.is_finite()) {
                return Err(Error::Shape(
                    "Q6_K projection requires finite declared inputs",
                ));
            }
        }
        let data = self.upload(&transpose_packed(rows, packed), "weight transfer")?;
        let mut q8 = Vec::with_capacity(cols as usize * inputs.len());
        let mut scales = Vec::with_capacity(blocks * inputs.len());
        for input in inputs {
            for chunk in input.as_chunks::<256>().0 {
                let (scale, values) = crate::gguf::quantize_q8k(chunk);
                scales.push(scale);
                q8.extend(values);
            }
        }
        let q8_dev = self.upload(&q8, "input transfer")?;
        let scales_dev = self.upload(&scales, "scale transfer")?;
        let chunks = self.tuning.chunks_for(blocks);
        let mut output_dev =
            self.allocate_output_f32(rows as usize * inputs.len(), "output allocation")?;
        let mut args = self.stream.launch_builder(&self.matvec_q6k_fused);
        args.arg(&mut output_dev)
            .arg(&data)
            .arg(&q8_dev)
            .arg(&scales_dev)
            .arg(&rows)
            .arg(&cols)
            .arg(&chunks)
            .arg(&batch);
        let config = LaunchConfig {
            grid_dim: (rows.div_ceil(32), batch, 1),
            block_dim: (32, chunks, 1),
            shared_mem_bytes: 0,
        };
        // SAFETY: the packed length was checked against the shape, every
        // activation plane covers all columns, and each block reduces its
        // slices in the same order as the two-kernel path.
        self.launch(unsafe { args.launch(config) }, "batched Q6_K fused launch")?;
        let mut output = vec![0.0_f32; rows as usize * inputs.len()];
        self.download(&output_dev, &mut output, "output transfer")?;
        self.synchronize("stream synchronization")?;
        if output.iter().any(|x| !x.is_finite()) {
            return Err(Error::InvalidLogits);
        }
        Ok(output
            .chunks_exact(rows as usize)
            .map(|row| row.to_vec())
            .collect())
    }

    fn prepare_matvec<'a>(&'a self, weights: Matrix<'_>) -> Result<Box<dyn PreparedMatvec + 'a>> {
        Ok(Box::new(self.upload_weights(weights)?))
    }

    fn prepare_pipeline<'a>(
        &'a self,
        plan: Pipeline<'_>,
    ) -> Result<Box<dyn PreparedPipeline + 'a>> {
        let layers = plan
            .layers()
            .iter()
            .map(|layer| {
                Ok(match *layer {
                    Layer::Linear(matrix) => CudaLayer::Linear(self.upload_weights(matrix)?),
                    Layer::Relu => CudaLayer::Relu,
                    Layer::AddInput => CudaLayer::AddInput,
                })
            })
            .collect::<Result<_>>()?;
        Ok(Box::new(CudaPipeline {
            backend: self,
            layers,
            widths: plan.widths(),
        }))
    }
}

impl Cuda {
    fn upload_weights(&self, weights: Matrix<'_>) -> Result<CudaWeights<'_>> {
        let data = self.upload(weights.data(), "weight upload")?;
        self.synchronize("weight upload synchronization")?;
        Ok(CudaWeights {
            backend: self,
            data,
            rows: weights.rows(),
            cols: weights.cols(),
        })
    }
}

// The `dlopen` alias decision table lives in `cuda_soname`'s test module
// (`cuda_soname::tests`), next to the helper and the bound it documents.

#[cfg(test)]
mod tests;
