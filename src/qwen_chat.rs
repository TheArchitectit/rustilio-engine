// spec: qwen36-packed-text-chat-01
//! The Qwen family chat dialect shared by the Qwen3.6 and Qwen3.8 2B adapters.
//!
//! Family module (naming rule: code shared by more than one model of one
//! family carries the family name and lists the models it serves). It owns one
//! dialect's turn markers, its function-call open marker and its tool-schema
//! instruction text, and the checked binding that decides whether a pack
//! declares a supported template. The architecture string, the exact template
//! pin and the stop rows stay with each adapter, which passes them here.
//!
//! Served models: the Qwen3.6 35B-A3B adapter ([`crate::qwen36_generate`]) and
//! the Qwen3.8 2B adapter ([`crate::packed_generate`]).
use crate::{
    Error, Result,
    chat_template::{ChatDialect, ChatTemplate},
    gguf::{Index, Metadata},
    qwen_vocab::IM_END_ID,
};
use sha2::{Digest, Sha256};

/// The instruction the pinned template puts before the declared tool schema.
const TOOL_HEAD: &str = "# Tools\n\nYou have access to the following functions:\n\n<tools>\n";
/// The dialect instruction and reminder that follow the schema.
const TOOL_TAIL: &str = "</tools>\n\nIf you choose to call a function ONLY reply in the following format with NO suffix:\n\n<tool_call>\n<function=example_function_name>\n<parameter=example_parameter_1>\nvalue_1\n</parameter>\n</function>\n</tool_call>\n\n<IMPORTANT_REMINDER>\nReminder:\n- Function calls MUST follow the specified format, start with <tool_call> and end with </tool_call>\n- Required parameters MUST be specified\n- Only call one function at a time\n- Put the entire function call reply on one line\n- If there is no function call available, answer the question like normal with your current knowledge and do not tell the user about how to use the function\n</IMPORTANT_REMINDER>";

/// The turn grammar and tool-schema text of the pinned Qwen chat templates.
pub(crate) static QWEN_DIALECT: ChatDialect = ChatDialect {
    im_start: "<|im_start|>",
    im_end: "<|im_end|>",
    call_open: "<tool_call>\n",
    tool_head: TOOL_HEAD,
    tool_tail: TOOL_TAIL,
};

/// The facts one adapter declares about the pack whose chat surface it serves:
/// the GGUF architecture string and the exact pinned template digest.
pub(crate) struct ChatIdentity {
    pub(crate) architecture: &'static str,
    pub(crate) template_sha: &'static str,
}

/// Bind the dialect to one pack the caller has claimed. A pack whose declared
/// architecture, template digest or primary EOS is not the adapter's own fails
/// closed, exactly as a mismatched template does on the served path.
pub(crate) fn bind(index: &Index, identity: ChatIdentity) -> Result<ChatTemplate> {
    let Some(Metadata::Text(source)) = index.metadata.get("tokenizer.chat_template") else {
        return Err(Error::Shape("no packed Qwen chat template"));
    };
    let digest = format!("{:x}", Sha256::digest(source.as_bytes()));
    if index.architecture() != Some(identity.architecture)
        || digest != identity.template_sha
        || index.metadata.get("tokenizer.ggml.eos_token_id") != Some(&Metadata::U32(IM_END_ID))
    {
        return Err(Error::Shape(
            "unrecognized packed Qwen chat template or EOS",
        ));
    }
    Ok(ChatTemplate::new(&QWEN_DIALECT))
}
