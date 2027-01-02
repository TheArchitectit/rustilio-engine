// spec: qwen36-packed-text-chat-03, product-core-09
//! Shared greedy token runtime and a small FP32 backend contract.

pub mod async_ring;
pub mod bank_ceiling;
#[cfg(all(feature = "cuda", not(target_os = "linux")))]
compile_error!(
    "unsupported pairing: the `cuda` feature is supported only on target_os = \"linux\"; \
     `cuda_soname` and `nvrtc_compat` depend on glibc loader symbols (RTLD_NEXT, dlsym, dladdr)"
);
/// The `bienenelfe1` layout pin (Apache 2.0; research use under the end user's licence).
#[cfg(feature = "gguf")]
pub mod bienenelfe;
#[cfg(unix)]
pub mod daily_acceptance;
pub mod dense_text;
pub mod expansion_registry;
pub mod ffn_shard;
#[cfg(unix)]
pub mod graph_state;
#[cfg(feature = "gguf")]
pub mod inkling2;
#[cfg(feature = "inkling2-tokenizer")]
pub mod inkling2_text_chat;
#[cfg(feature = "inkling2-tokenizer")]
pub mod inkling2_text_output;
#[cfg(feature = "gguf")]
pub mod kv_cache;
#[cfg(feature = "local-chat-api")]
pub mod local_chat_api;
#[cfg(feature = "gguf")]
pub mod minicpm5;
#[cfg(feature = "local-chat-api")]
pub mod minicpm5_chat;
#[cfg(feature = "gguf")]
pub mod minicpm5_device;
#[cfg(feature = "gguf")]
pub mod minicpm5_graph;
#[cfg(feature = "gguf")]
pub mod minicpm5_identity;
#[cfg(feature = "gguf")]
pub mod packed_decoder;
#[cfg(feature = "qwen-tokenizer")]
pub mod packed_generate;
#[cfg(feature = "gguf")]
pub mod qwen35_head;
#[cfg(feature = "gguf")]
pub use kv_cache::KvType;
#[cfg(feature = "qwen-tokenizer")]
pub mod chat_template;
#[cfg(feature = "gguf")]
pub mod packed_operators;
#[cfg(feature = "gguf")]
pub mod qwen36;
#[cfg(feature = "gguf")]
pub mod qwen36_block;
#[cfg(feature = "qwen-tokenizer")]
pub mod qwen36_generate;
#[cfg(feature = "gguf")]
pub mod qwen36_head;
#[cfg(feature = "gguf")]
pub mod qwen36_memory;
#[cfg(feature = "gguf")]
pub mod qwen36_operators;
#[cfg(feature = "qwen-tokenizer")]
pub mod qwen_chat;
#[cfg(feature = "qwen-tokenizer")]
pub mod qwen_tokenizer;
#[cfg(feature = "gguf")]
pub mod qwen_vocab;
#[cfg(unix)]
pub mod release_assembly;
pub mod residency;
pub mod shard_manifest;
#[cfg(feature = "smollm2")]
pub mod smollm2;
pub mod split_plan;
#[cfg(feature = "local-chat-api")]
mod verified_pack;

pub use rustilio_base::*;
#[cfg(feature = "cuda")]
pub use rustilio_cuda::cuda;
pub use rustilio_cuda::driver;
#[cfg(feature = "cuda")]
pub use rustilio_cuda::{CudaTuning, KernelChoice};
pub use rustilio_fixtures::{Cpu, fixtures, oracle};
#[cfg(unix)]
pub use rustilio_gguf::artifact;
#[cfg(feature = "gguf")]
pub use rustilio_gguf::gguf;
#[cfg(feature = "inkling2-tokenizer")]
pub use rustilio_gguf::inkling2_tokenizer;
pub use rustilio_gguf::quant_codecs;
#[cfg(feature = "strata-native-index")]
pub use rustilio_gguf::strata_native_index;

pub struct Runtime<'a> {
    backend: &'a dyn Backend,
}
impl<'a> Runtime<'a> {
    pub fn new(backend: &'a dyn Backend) -> Self {
        Self { backend }
    }

    pub fn generate(
        &self,
        model: &dyn Model,
        prompt: &[Token],
        max_new: usize,
    ) -> Result<Generation> {
        generate_with(
            model.spec(),
            prompt,
            max_new,
            &[],
            || model.start(self.backend),
            |_| Ok(()),
        )
    }

    /// Use the same request loop with a model whose backend is already bound.
    pub fn generate_prepared(
        model: &dyn PreparedModel,
        prompt: &[Token],
        max_new: usize,
    ) -> Result<Generation> {
        Self::generate_prepared_with_stops(model, prompt, max_new, &[])
    }
    /// Add request-scoped end IDs without changing a model's primary EOS.
    pub fn generate_prepared_with_stops(
        model: &dyn PreparedModel,
        prompt: &[Token],
        max_new: usize,
        additional_stops: &[Token],
    ) -> Result<Generation> {
        Self::generate_prepared_observed(model, prompt, max_new, additional_stops, |_| Ok(()))
    }

    /// Calls `observe` after each accepted non-stop token, before the next decode.
    /// An observer error aborts the request without any further model work.
    pub fn generate_prepared_observed<E: From<Error>>(
        model: &dyn PreparedModel,
        prompt: &[Token],
        max_new: usize,
        additional_stops: &[Token],
        observe: impl FnMut(Token) -> std::result::Result<(), E>,
    ) -> std::result::Result<Generation, E> {
        generate_with(
            model.spec(),
            prompt,
            max_new,
            additional_stops,
            || model.start(),
            observe,
        )
    }
}

pub fn check_parity(reference: &[f32], actual: &[f32], atol: f32, rtol: f32) -> Result<f32> {
    if !atol.is_finite() || !rtol.is_finite() || atol < 0.0 || rtol < 0.0 {
        return Err(Error::Request(
            "parity tolerances must be finite and nonnegative",
        ));
    }
    if reference.len() != actual.len() || reference.is_empty() {
        return Err(Error::Shape(
            "parity requires nonempty vectors of equal length",
        ));
    }
    let mut max_delta = 0.0_f64;
    for (index, (&expected, &value)) in reference.iter().zip(actual).enumerate() {
        let delta = (f64::from(expected) - f64::from(value)).abs();
        let bound = f64::from(atol) + f64::from(rtol) * f64::from(expected).abs();
        if !expected.is_finite() || !value.is_finite() || delta > bound {
            return Err(Error::Backend(format!(
                "parity failed at index {index}: CPU {expected}, backend {value}, tolerance {bound}"
            )));
        }
        max_delta = max_delta.max(delta);
    }
    Ok(max_delta as f32)
}
