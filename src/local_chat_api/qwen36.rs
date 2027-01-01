// spec: qwen36-local-chat-api-04, product-accelerator-06, product-efficiency-16, product-efficiency-17
//! Qwen3.6 loopback chat on the declared backend.
//!
//! This adapter is served from the CPU reference the gates exercise: its
//! prepared decoder resolves every projection through `crate::Cpu`, and the entry
//! point below declares that in the served row. A device index is parsed by the
//! CLI and refused here by name (`local_chat_api::device`), because this adapter
//! has no device backend; nothing serves the host under a device index.
//!
//! The entry point reads its weights through the shared tiered cache, so the SSD
//! pair a process declares is the tier this model reads through, and the
//! placement plan and the readiness line state the same tier.

use super::{
    ANSWER, Answer, ChatBackend, ChatMessage, Error, Failure, LoopbackChat, Request, SafeText,
    StreamAnswer, StreamFailure, contains_marker, device, longest_marker, marker_prefix_hold,
    open_verified_pack,
};
use crate::{
    PreparedModel, Token,
    chat_template::ChatPrompt,
    gguf::{Index, MAX_HEADER_BYTES},
    qwen_tokenizer::QwenTokenizer,
    qwen_vocab::TEXT_IDS,
    qwen36_generate::{FileBackedQwen36, bind_chat},
    residency::TierPlan,
};
use std::io::{Read, Seek};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;

pub const QWEN36_MODEL_ID: &str = "qwen3.6-35b-a3b";
const PACK_SIZE: u64 = 22_853_663_008;
const PACK_SHA: &str = "55983c5a75a1ab969824077b3bb3de4146e82a9234072b48ad4e8f92ad3fe9f1";

pub struct Qwen36Answer<'a, 'i, F> {
    pub model: &'a FileBackedQwen36<'i, F>,
    pub tokenizer: &'a QwenTokenizer,
}

impl<F, R> Qwen36Answer<'_, '_, F>
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    fn render_prompt(&self, messages: &[ChatMessage<'_>]) -> Result<ChatPrompt, Failure> {
        self.model
            .chat_prompt(self.tokenizer, messages, ANSWER)
            .map_err(|e| match e {
                Error::Request(msg) => Failure::Invalid(msg),
                _ => Failure::Backend,
            })
    }

    fn prompt(&self, messages: &[ChatMessage<'_>]) -> Result<ChatPrompt, Failure> {
        let prompt = self.render_prompt(messages)?;
        if prompt.ids.len() >= self.model.spec().max_context {
            return Err(Failure::Context);
        }
        Ok(prompt)
    }

    /// This request's facts, with the backend this adapter declared. The row
    /// names the CPU reference; a run served here never reports a device.
    fn facts(&self, before: &crate::residency::CacheStats) -> super::served::ServedFacts {
        super::served::request_facts(
            &self.model.residency_stats(),
            before,
            &super::served::request_id(),
        )
        .declared_on(device::DECLARED)
    }
}

impl<F, R> ChatBackend for Qwen36Answer<'_, '_, F>
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    fn count_prompt(&self, messages: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        self.render_prompt(messages).map(|p| p.ids.len())
    }

    fn complete(&self, messages: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure> {
        let prompt = self.prompt(messages)?;
        let before = self.model.residency_stats();
        let output = self
            .model
            .generate_chat_prompt(self.tokenizer, &prompt, max_new)
            .map_err(|_| Failure::Backend)?;
        // Do not represent protocol or reasoning control as assistant content,
        // including markers assembled from several ordinary generated pieces.
        // Same verdicts as the stream surface: any non-text row ID (control or
        // reserved) and any text-level marker/marker-prefix is unsupported.
        let marked = self
            .tokenizer
            .encode(&output.text)
            .map_err(|_| Failure::Backend)?;
        if output
            .generation
            .tokens
            .iter()
            .chain(&marked)
            .any(|&id| !TEXT_IDS.contains(&id))
        {
            return Err(Failure::UnsupportedOutput);
        }
        let markers: Vec<String> = self.tokenizer.control_tokens().collect();
        if contains_marker(&output.text, &markers)
            || marker_prefix_hold(&output.text, &markers, longest_marker(&markers)) != 0
        {
            return Err(Failure::UnsupportedOutput);
        }
        Ok(Answer {
            text: output.text,
            prompt_tokens: prompt.ids.len(),
            completion_tokens: output.generation.tokens.len(),
            stop: output.generation.stop,
            facts: self.facts(&before),
        })
    }

    fn stream(
        &self,
        messages: &[ChatMessage<'_>],
        max_new: usize,
        emit: &mut dyn FnMut(&str) -> std::io::Result<()>,
    ) -> Result<StreamAnswer, StreamFailure> {
        let prompt = self.prompt(messages)?;
        let before = self.model.residency_stats();
        let mut tokens = Vec::with_capacity(max_new);
        let mut text = SafeText::new(self.tokenizer);
        let generation =
            self.model
                .observe_chat_prompt(self.tokenizer, &prompt, max_new, |id: Token| {
                    if !TEXT_IDS.contains(&id) {
                        return Err(StreamFailure::from(Failure::UnsupportedOutput));
                    }
                    tokens.push(id);
                    text.send(&self.tokenizer.decode(&tokens)?, false, emit)
                })?;
        text.send(&self.tokenizer.decode(&tokens)?, true, emit)?;
        Ok(StreamAnswer {
            prompt_tokens: prompt.ids.len(),
            completion_tokens: generation.tokens.len(),
            stop: generation.stop,
            facts: self.facts(&before),
        })
    }
}

/// Authorize only the exact whole packed artifact for the CLI and serve it from
/// the CPU reference. The in-process adapter can also be constructed from an
/// independently checked range source.
///
/// The refusal comes before the artifact is opened or hashed: a device index
/// this adapter cannot honour is answered by name without reading a model it
/// would never run.
pub fn serve_verified_model(
    pack: &std::path::Path,
    tokenizer: &std::path::Path,
    port: u16,
    max_context: usize,
    device: Option<usize>,
) -> crate::Result<()> {
    fn input(error: std::io::Error) -> Error {
        Error::Backend(format!("local chat setup: {error}"))
    }
    device::require_declared_backend("Qwen3.6", device)?;
    if !(1..=1024).contains(&max_context) {
        return Err(Error::Request("Qwen3.6 CPU context must be 1 to 1024"));
    }
    let open = open_verified_pack(pack, PACK_SIZE, PACK_SHA)?;
    let tokenizer_path = tokenizer.to_path_buf();
    let server = LoopbackChat::bind(port)
        .map_err(input)?
        .with_context(max_context);
    // Announce readiness only once the worker has built the model: a bind whose
    // worker never finishes setup is never advertised and the process exits
    // non-zero.
    let built = AtomicBool::new(false);
    let failed = AtomicBool::new(false);
    let announced = AtomicBool::new(false);
    let ready_port = server.port();
    let built_ref = &built;
    let failed_ref = &failed;
    let announced_ref = &announced;
    // The prepared model owns `Rc`/`RefCell` state and is not `Send`, so it is
    // built and held entirely inside the inference worker thread; only the
    // `Send` pack opener crosses the thread boundary.
    super::serve::serve_until(
        &server,
        move |server, requests| {
            let result = worker(
                server,
                &tokenizer_path,
                open,
                PACK_SIZE,
                max_context,
                requests,
                built_ref,
            );
            if let Err(err) = &result {
                eprintln!("Local chat setup failed: {err}");
                failed_ref.store(true, Ordering::Release);
            }
            result
        },
        move || {
            if failed_ref.load(Ordering::Acquire) {
                return true;
            }
            if built_ref.load(Ordering::Acquire) && !announced_ref.swap(true, Ordering::AcqRel) {
                println!(
                    "Local text chat ready: http://127.0.0.1:{ready_port}/v1/chat/completions or http://127.0.0.1:{ready_port}/v1/messages"
                );
            }
            false
        },
    )
    .map_err(input)
}

/// Build the pinned Qwen3.6 model on the worker thread, raise `built` once it
/// exists, then serve inferences; a setup error returns before `built` is raised
/// so readiness is never announced for a dead worker.
#[allow(clippy::too_many_arguments)]
fn worker<F, R>(
    server: &LoopbackChat,
    tokenizer_path: &std::path::Path,
    open: F,
    pack_size: u64,
    max_context: usize,
    requests: Receiver<Request>,
    built: &AtomicBool,
) -> std::io::Result<()>
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    fn setup(error: Error) -> std::io::Error {
        std::io::Error::other(format!("local chat setup: {error:?}"))
    }
    let tokenizer = QwenTokenizer::load(tokenizer_path).map_err(setup)?;
    let mut pack = open().map_err(setup)?;
    let mut prefix = Vec::new();
    (&mut pack)
        .take(MAX_HEADER_BYTES as u64)
        .read_to_end(&mut prefix)?;
    let index = Index::parse_prefix(&prefix, pack_size).map_err(setup)?;
    bind_chat(&index).map_err(setup)?;
    // The declared plan is emitted from the header index, before the model
    // exists and before the first weight byte is read.
    let cache = crate::residency::served_cache().map_err(setup)?;
    let artifact_bytes = index.tensors.values().map(|span| span.nbytes()).sum();
    println!(
        "{}",
        TierPlan::for_run(artifact_bytes, &cache.borrow()).line()
    );
    let ssd_backing_bytes = cache.borrow().ssd_budget();
    println!(
        "Qwen3.6 SSD tier: backing_bytes={ssd_backing_bytes} tier={}",
        crate::residency::ssd_tier_state(ssd_backing_bytes)
    );
    let model =
        FileBackedQwen36::prepare_with_cache(&index, open, max_context, cache).map_err(setup)?;
    let answer = Qwen36Answer {
        model: &model,
        tokenizer: &tokenizer,
    };
    built.store(true, Ordering::Release);
    super::inference_loop(server, &answer, requests);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The CPU reference adapter refuses a requested device instead of servicing
    /// it from the host, and a reference run keeps the listener.
    #[test]
    fn a_device_request_is_refused_by_the_qwen36_listener() {
        let refused = device::require_declared_backend("Qwen3.6", Some(0))
            .unwrap_err()
            .to_string();
        assert!(refused.contains("device 0 refused"), "{refused}");
        assert!(refused.contains("no device backend"), "{refused}");
        assert!(device::require_declared_backend("Qwen3.6", None).is_ok());
    }

    /// The served row and the refusal are one declaration: the row's name for
    /// the backend is the name the refusal prints.
    #[test]
    fn the_row_name_is_the_declared_backend() {
        assert_eq!(device::DECLARED.name(), "cpu");
    }
}
