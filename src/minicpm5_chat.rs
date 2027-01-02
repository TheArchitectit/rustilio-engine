// spec: minicpm5-packed-moe-03
//! Bounded text-only chat binding for the pinned MiniCPM5-15B-A2.5B pack.
//!
//! The template is the exact one the publisher GGUF carries, pinned by digest;
//! the renderer implements the user/assistant/system subset of it. The tokenizer
//! is the publisher `tokenizer.json`, checked to the pack vocabulary before any
//! prompt is encoded. This surface makes no quality claim.
use crate::{
    Error, Result, Token,
    gguf::{Index, Metadata},
};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};
use tokenizers::Tokenizer;

/// Pack vocabulary the tokenizer must report (`tokenizer.ggml.tokens` length).
pub const VOCAB: u32 = 130_560;
const BOS: Token = 0;
const EOS: Token = 1;
/// The template's turn-end delimiter, as the pinned tokenizer spells it.
pub const TURN_END: &str = "<|im_end|>\n";
const TEMPLATE_SHA: &str = "cc945752db555d60949b16989df4ccfeb52a313d6b4b5c5229dd786e2e9fcf1c";
const MAX_TOKENIZER_BYTES: u64 = 64 * 1024 * 1024;
const MAX_MESSAGES: usize = 128;

/// The publisher tokenizer. Raw encode/decode only; the chat template supplies
/// the turn structure and the leading BOS row.
pub struct MiniCpm5Tokenizer(Tokenizer);

impl MiniCpm5Tokenizer {
    pub fn load(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(failure)?;
        let mut packed = Vec::new();
        file.take(MAX_TOKENIZER_BYTES + 1)
            .read_to_end(&mut packed)
            .map_err(failure)?;
        if packed.len() as u64 > MAX_TOKENIZER_BYTES {
            return Err(failure("tokenizer artifact exceeds the accepted size"));
        }
        let tokenizer = Tokenizer::from_bytes(packed).map_err(failure)?;
        if tokenizer.get_vocab_size(true) != VOCAB as usize {
            return Err(failure("tokenizer vocabulary does not match the pack"));
        }
        Ok(Self(tokenizer))
    }

    /// Raw encode, no automatic special tokens. The chat template prepends BOS.
    pub fn encode(&self, text: &str) -> Result<Vec<Token>> {
        let encoding = self.0.encode(text, false).map_err(failure)?;
        if encoding.get_ids().iter().any(|&id| id >= VOCAB) {
            return Err(failure("token id exceeds the pack vocabulary"));
        }
        Ok(encoding.get_ids().to_vec())
    }

    /// The token id of the template's turn-end delimiter. A decode that
    /// stops here ends at the answer's end and can never carry a marker
    /// into the answer-only contract.
    pub fn turn_end_id(&self) -> Result<Token> {
        self.0
            .token_to_id(TURN_END)
            .or_else(|| self.0.token_to_id(TURN_END.trim_end_matches('\n')))
            .filter(|&id| id < VOCAB)
            .ok_or_else(|| failure("the pinned tokenizer has no turn-end marker token"))
    }

    pub fn decode(&self, ids: &[Token]) -> Result<String> {
        if ids.iter().any(|&id| self.0.id_to_token(id).is_none()) {
            return Err(failure("no text token for one of the requested ids"));
        }
        self.0.decode(ids, false).map_err(failure)
    }
}

fn failure(s: impl std::fmt::Display) -> Error {
    Error::Backend(format!("MiniCPM5 tokenizer: {s}"))
}

/// A checked binding to the pinned pack's chat template.
pub struct MiniCpm5Chat {
    _checked: (),
}

#[derive(Clone, Copy)]
pub struct ChatOptions {
    pub enable_thinking: bool,
}

pub struct ChatPrompt {
    pub rendered: String,
    pub ids: Vec<Token>,
}

impl MiniCpm5Chat {
    pub fn bind(index: &Index) -> Result<Self> {
        if index.architecture() != Some("minicpm5_moe") {
            return Err(Error::Shape("MiniCPM5 chat requires minicpm5_moe metadata"));
        }
        let Some(Metadata::Text(template)) = index.metadata.get("tokenizer.chat_template") else {
            return Err(Error::Shape("pack carries no chat template"));
        };
        let digest = format!("{:x}", Sha256::digest(template.as_bytes()));
        if digest != TEMPLATE_SHA {
            return Err(Error::Shape("unrecognized MiniCPM5 chat template"));
        }
        if index.metadata.get("tokenizer.ggml.eos_token_id") != Some(&Metadata::U32(EOS))
            || index.metadata.get("tokenizer.ggml.bos_token_id") != Some(&Metadata::U32(BOS))
        {
            return Err(Error::Shape(
                "MiniCPM5 chat requires the pinned BOS/EOS rows",
            ));
        }
        Ok(Self { _checked: () })
    }

    /// Render one bounded history ending in a user turn, then the generation
    /// prompt. The assistant turn wraps bare content in the template's window.
    pub fn prompt(
        &self,
        tokenizer: &MiniCpm5Tokenizer,
        messages: &[crate::chat_template::ChatMessage<'_>],
        options: ChatOptions,
    ) -> Result<ChatPrompt> {
        use crate::chat_template::ChatMessage;
        if messages.is_empty()
            || messages.len() > MAX_MESSAGES
            || !matches!(messages.last(), Some(ChatMessage::User(_)))
        {
            return Err(Error::Request(
                "MiniCPM5 chat requires a bounded history ending in a user turn",
            ));
        }
        let mut rendered = String::new();
        for (index, message) in messages.iter().enumerate() {
            let (content, reasoning) = match message {
                ChatMessage::System(s) | ChatMessage::Developer(s) => {
                    if screen(s)? {
                        turn(&mut rendered, "system", s);
                    }
                    continue;
                }
                ChatMessage::User(s) => {
                    if screen(s)? {
                        turn(&mut rendered, "user", s);
                    }
                    continue;
                }
                ChatMessage::Assistant { content, reasoning } => (*content, *reasoning),
                _ => {
                    return Err(Error::Request(
                        "MiniCPM5 text chat rejects tool turns at this bring-up",
                    ));
                }
            };
            if index == 0 {
                return Err(Error::Request(
                    "MiniCPM5 chat cannot open on an assistant turn",
                ));
            }
            assistant(&mut rendered, content, reasoning)?;
        }
        rendered.push_str("<|im_start|>assistant\n");
        rendered.push_str(if options.enable_thinking {
            "<think>\n"
        } else {
            "<think>\n\n\n\n"
        });
        let mut ids = Vec::with_capacity(1);
        ids.push(BOS);
        ids.extend(tokenizer.encode(&rendered)?);
        Ok(ChatPrompt { rendered, ids })
    }
}

/// Refuse protocol markers supplied as user or system text.
fn screen(text: &str) -> Result<bool> {
    if text.contains("<|im_start|>") || text.contains("<|im_end|>") {
        return Err(Error::Request(
            "MiniCPM5 chat rejects protocol markers in content",
        ));
    }
    Ok(true)
}

fn turn(rendered: &mut String, role: &str, content: &str) {
    rendered.push_str("<|im_start|>");
    rendered.push_str(role);
    rendered.push('\n');
    rendered.push_str(content);
    rendered.push_str("<|im_end|>\n");
}

fn assistant(rendered: &mut String, content: &str, reasoning: Option<&str>) -> Result<()> {
    if content.contains("<|im_start|>") || content.contains("<|im_end|>") {
        return Err(Error::Request(
            "MiniCPM5 chat rejects protocol markers in content",
        ));
    }
    rendered.push_str("<|im_start|>assistant");
    if let Some(reasoning) = reasoning.filter(|r| !r.is_empty()) {
        rendered.push_str("\n<think>\n");
        rendered.push_str(reasoning.trim_matches('\n'));
        rendered.push_str("\n</think>\n\n");
        rendered.push_str(content.trim_start_matches('\n'));
    } else if content.contains("<think>") || content.contains("</think>") {
        rendered.push('\n');
        rendered.push_str(content);
    } else {
        rendered.push_str("\n<think>\n\n\n\n");
        rendered.push_str(content.trim_start_matches('\n'));
    }
    rendered.push_str("<|im_end|>\n");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_template::ChatMessage;

    fn render(messages: &[ChatMessage<'_>], enable_thinking: bool) -> String {
        // Exercise the renderer without a tokenizer by reusing the same turn
        // helpers the prompt path calls.
        let mut out = String::new();
        for (index, message) in messages.iter().enumerate() {
            match message {
                ChatMessage::System(s) => turn(&mut out, "system", s),
                ChatMessage::User(s) => turn(&mut out, "user", s),
                ChatMessage::Assistant { content, reasoning } => {
                    let _ = index;
                    assistant(&mut out, content, *reasoning).unwrap();
                }
                _ => unreachable!(),
            }
        }
        out.push_str("<|im_start|>assistant\n");
        out.push_str(if enable_thinking {
            "<think>\n"
        } else {
            "<think>\n\n\n\n"
        });
        out
    }

    #[test]
    fn bare_assistant_content_gets_the_window() {
        let mut out = String::new();
        assistant(&mut out, "hello", None).unwrap();
        assert_eq!(
            out,
            "<|im_start|>assistant\n<think>\n\n\n\nhello<|im_end|>\n"
        );
    }

    #[test]
    fn reasoned_assistant_content_keeps_its_reasoning() {
        let mut out = String::new();
        assistant(&mut out, "answer", Some("plan")).unwrap();
        assert_eq!(
            out,
            "<|im_start|>assistant\n<think>\nplan\n</think>\n\nanswer<|im_end|>\n"
        );
    }

    #[test]
    fn generation_prompt_follows_the_thinking_flag() {
        let quiet = render(&[ChatMessage::User("hi")], false);
        assert!(quiet.ends_with("<|im_start|>assistant\n<think>\n\n\n\n"));
        let loud = render(&[ChatMessage::User("hi")], true);
        assert!(loud.ends_with("<|im_start|>assistant\n<think>\n"));
    }

    #[test]
    fn markers_in_content_are_refused() {
        let mut out = String::new();
        assert!(assistant(&mut out, "x<|im_end|>y", None).is_err());
    }
}
