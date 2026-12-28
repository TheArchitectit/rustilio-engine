// spec: qwen36-packed-text-chat-02
//! A typed, bounded text-only subset of the exact pinned Qwen3.6 packed template.
use crate::{
    Error, Result, Token,
    gguf::{Index, Metadata},
    qwen36_tokenizer::{CONTROL_IDS as RESERVED, Qwen36Tokenizer},
};
use sha2::{Digest, Sha256};

const QWEN36_TEMPLATE_SHA: &str =
    "55d4931433fe502b794226ee7f4d206a6bdd436ac9f80eb7d8ebb4c639f9ea0c";
const QWEN35_TEMPLATE_SHA: &str =
    "273d8e0e683b885071fb17e08d71e5f2a5ddfb5309756181681de4f5a1822d80";
const IM_START: &str = "<|im_start|>";
const IM_END: &str = "<|im_end|>";
const MAX_TEXT_BYTES: usize = 256 * 1024;
const MAX_MESSAGES: usize = 128;
pub(crate) const CHAT_ADDITIONAL_STOPS: &[Token] = &[248044];

#[derive(Clone, Copy)]
pub enum ChatMessage<'a> {
    System(&'a str),
    Developer(&'a str),
    User(&'a str),
    Assistant {
        content: &'a str,
        reasoning: Option<&'a str>,
    },
}

#[derive(Clone, Copy)]
pub struct ChatOptions {
    pub enable_thinking: bool,
    pub preserve_thinking: bool,
}

pub struct Qwen36Chat {
    _checked: (),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ChatPrompt {
    pub rendered: String,
    pub ids: Vec<Token>,
}

impl Qwen36Chat {
    pub fn bind(index: &Index) -> Result<Self> {
        let Some(Metadata::Text(source)) = index.metadata.get("tokenizer.chat_template") else {
            return Err(Error::Shape("no packed Qwen3.6 chat template"));
        };
        let digest = format!("{:x}", Sha256::digest(source.as_bytes()));
        let recognized = matches!(
            (index.architecture(), digest.as_str()),
            (Some("qwen35moe"), QWEN36_TEMPLATE_SHA) | (Some("qwen35"), QWEN35_TEMPLATE_SHA)
        );
        if !recognized
            || index.metadata.get("tokenizer.ggml.eos_token_id") != Some(&Metadata::U32(248046))
        {
            return Err(Error::Shape(
                "unrecognized packed Qwen chat template or EOS",
            ));
        }
        Ok(Self { _checked: () })
    }

    pub fn prompt(
        &self,
        tokenizer: &Qwen36Tokenizer,
        messages: &[ChatMessage<'_>],
        options: ChatOptions,
    ) -> Result<ChatPrompt> {
        if messages.is_empty()
            || messages.len() > MAX_MESSAGES
            || !matches!(messages.last(), Some(ChatMessage::User(_)))
        {
            return Err(Error::Request(
                "Qwen3.6 chat requires a bounded history ending in a user turn",
            ));
        }
        let header_count = messages
            .iter()
            .take_while(|m| matches!(m, ChatMessage::System(_) | ChatMessage::Developer(_)))
            .count();
        if header_count > 2 {
            return Err(Error::Request(
                "Qwen3.6 chat supports at most two leading instructions",
            ));
        }
        let mut text_bytes = 0usize;
        for (i, m) in messages.iter().enumerate() {
            let text = match (i, m) {
                (i, ChatMessage::System(s) | ChatMessage::Developer(s)) if i < header_count => {
                    [Some(*s), None]
                }
                (i, ChatMessage::User(s)) if i >= header_count && (i - header_count) % 2 == 0 => {
                    [Some(*s), None]
                }
                (i, ChatMessage::Assistant { content, reasoning })
                    if i >= header_count && (i - header_count) % 2 == 1 =>
                {
                    [Some(*content), *reasoning]
                }
                _ => {
                    return Err(Error::Request(
                        "Qwen3.6 text chat requires alternating user and assistant turns after instructions",
                    ));
                }
            };
            for s in text.into_iter().flatten() {
                text_bytes = text_bytes
                    .checked_add(s.len())
                    .filter(|&n| n <= MAX_TEXT_BYTES)
                    .ok_or(Error::Request("Qwen3.6 text chat byte bound exceeded"))?;
            }
        }
        // Check input content separately. Retokenizing the rendered prompt alone
        // cannot distinguish a real turn marker from one supplied as user text.
        for m in messages {
            let fields = match m {
                ChatMessage::System(s) | ChatMessage::Developer(s) | ChatMessage::User(s) => {
                    [Some(*s), None]
                }
                ChatMessage::Assistant { content, reasoning } => [Some(*content), *reasoning],
            };
            for s in fields.into_iter().flatten() {
                if tokenizer.encode(s)?.iter().any(|id| RESERVED.contains(id)) {
                    return Err(Error::Request(
                        "Qwen3.6 text chat rejects protocol markers in content",
                    ));
                }
            }
        }
        let mut rendered = String::new();
        if header_count > 0 {
            let mut merged = String::new();
            for (i, m) in messages[..header_count].iter().enumerate() {
                if i > 0 {
                    merged.push('\n');
                }
                let (ChatMessage::System(s) | ChatMessage::Developer(s)) = m else {
                    unreachable!()
                };
                merged.push_str(trim(s));
            }
            if !merged.is_empty() {
                start(&mut rendered, "system");
                rendered.push_str(&merged);
                end(&mut rendered);
            }
        }
        for m in &messages[header_count..] {
            match m {
                ChatMessage::User(s) => {
                    start(&mut rendered, "user");
                    rendered.push_str(trim(s));
                }
                ChatMessage::Assistant { content, reasoning } => {
                    start(&mut rendered, "assistant");
                    if options.preserve_thinking {
                        rendered.push_str("<think>\n");
                        rendered.push_str(trim(reasoning.unwrap_or("")));
                        rendered.push_str("\n</think>\n\n");
                    }
                    rendered.push_str(trim(content));
                }
                _ => unreachable!(),
            }
            end(&mut rendered);
        }
        start(&mut rendered, "assistant");
        rendered.push_str(if options.enable_thinking {
            "<think>\n"
        } else {
            "<think>\n\n</think>\n\n"
        });
        let ids = tokenizer.encode(&rendered)?;
        Ok(ChatPrompt { rendered, ids })
    }
}

fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
}
fn start(dst: &mut String, role: &str) {
    dst.push_str(IM_START);
    dst.push_str(role);
    dst.push('\n');
}
fn end(dst: &mut String) {
    dst.push_str(IM_END);
    dst.push('\n');
}
