// spec: qwen36-packed-text-chat-02
//! A typed, bounded text-only subset of the exact pinned Qwen3.6 packed template.
use crate::{
    Error, Result, Token,
    gguf::{Index, Metadata},
    qwen_tokenizer::QwenTokenizer,
    qwen_vocab::CONTROL_IDS as RESERVED,
};
use sha2::{Digest, Sha256};

const CHAT_TEMPLATE_SHA: &str = "55d4931433fe502b794226ee7f4d206a6bdd436ac9f80eb7d8ebb4c639f9ea0c";
const PACKED_TEMPLATE_SHA: &str =
    "273d8e0e683b885071fb17e08d71e5f2a5ddfb5309756181681de4f5a1822d80";
const IM_START: &str = "<|im_start|>";
const IM_END: &str = "<|im_end|>";
const MAX_TEXT_BYTES: usize = 256 * 1024;
const MAX_MESSAGES: usize = 128;
pub(crate) const CHAT_ADDITIONAL_STOPS: &[Token] = &[248044];

/// The instruction the pinned template puts before the declared tool schema.
const TOOL_HEAD: &str = "# Tools\n\nYou have access to the following functions:\n\n<tools>\n";
/// The dialect instruction and reminder that follow the schema.
const TOOL_TAIL: &str = "</tools>\n\nIf you choose to call a function ONLY reply in the following format with NO suffix:\n\n<tool_call>\n<function=example_function_name>\n<parameter=example_parameter_1>\nvalue_1\n</parameter>\n</function>\n</tool_call>\n\n<IMPORTANT_REMINDER>\nReminder:\n- Function calls MUST follow the specified format, start with <tool_call> and end with </tool_call>\n- Required parameters MUST be specified\n- Only call one function at a time\n- Put the entire function call reply on one line\n- If there is no function call available, answer the question like normal with your current knowledge and do not tell the user about how to use the function\n</IMPORTANT_REMINDER>";

#[derive(Clone, Copy)]
pub enum ChatMessage<'a> {
    System(&'a str),
    Developer(&'a str),
    User(&'a str),
    Assistant {
        content: &'a str,
        reasoning: Option<&'a str>,
    },
    /// An assistant turn that answers with declared tool calls: `calls` is a
    /// JSON array of `{"name": ..., "arguments": ...}` objects.
    AssistantCalls {
        content: &'a str,
        calls: &'a str,
    },
    /// One tool result, rendered in the pinned template's tool turn.
    Tool(&'a str),
    /// The declared tool schema, one function object per line. A directive,
    /// not a turn: it may only lead the history, and it renders into the
    /// instruction turn before the conversation.
    Tools(&'a str),
}

#[derive(Clone, Copy)]
pub struct ChatOptions {
    pub enable_thinking: bool,
    pub preserve_thinking: bool,
}

pub struct ChatTemplate {
    _checked: (),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ChatPrompt {
    pub rendered: String,
    pub ids: Vec<Token>,
}

impl ChatTemplate {
    pub fn bind(index: &Index) -> Result<Self> {
        let Some(Metadata::Text(source)) = index.metadata.get("tokenizer.chat_template") else {
            return Err(Error::Shape("no packed Qwen3.6 chat template"));
        };
        let digest = format!("{:x}", Sha256::digest(source.as_bytes()));
        let recognized = matches!(
            (index.architecture(), digest.as_str()),
            (Some("qwen35moe"), CHAT_TEMPLATE_SHA) | (Some("qwen35"), PACKED_TEMPLATE_SHA)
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

    /// Render a bounded history. A leading `Tools` directive declares the
    /// tool schema in the pinned dialect.
    pub fn prompt(
        &self,
        tokenizer: &QwenTokenizer,
        messages: &[ChatMessage<'_>],
        options: ChatOptions,
    ) -> Result<ChatPrompt> {
        let (tools, messages) = match messages {
            [ChatMessage::Tools(schema), rest @ ..] => (Some(*schema), rest),
            _ => (None, messages),
        };
        if messages.is_empty()
            || messages.len() > MAX_MESSAGES
            || !matches!(
                messages.last(),
                Some(ChatMessage::User(_) | ChatMessage::Tool(_))
            )
        {
            return Err(Error::Request(
                "Qwen3.6 chat requires a bounded history ending in a user or tool turn",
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
        // After the instructions, turns alternate user, assistant and tool:
        // a user turn answers with a user message, an assistant turn (with or
        // without calls) answers with a tool result or a new user turn, and a
        // tool result answers with an assistant turn.
        let mut expect_user = true;
        for m in &messages[header_count..] {
            match m {
                ChatMessage::User(_) if expect_user => expect_user = false,
                ChatMessage::Assistant { .. } if !expect_user => expect_user = true,
                ChatMessage::AssistantCalls { .. } if !expect_user => {}
                ChatMessage::Tool(_) if !expect_user => {}
                _ => {
                    return Err(Error::Request(
                        "Qwen3.6 text chat requires alternating user, assistant and tool turns after instructions",
                    ));
                }
            }
        }
        let mut text_bytes = tools.map_or(0, str::len);
        for (i, m) in messages.iter().enumerate() {
            let fields = match (i, m) {
                (i, ChatMessage::System(s) | ChatMessage::Developer(s)) if i < header_count => {
                    [Some(*s), None]
                }
                (_, ChatMessage::User(s)) => [Some(*s), None],
                (_, ChatMessage::Assistant { content, reasoning }) => [Some(*content), *reasoning],
                (_, ChatMessage::AssistantCalls { content, calls }) => {
                    text_bytes = text_bytes
                        .checked_add(calls.len())
                        .filter(|&n| n <= MAX_TEXT_BYTES)
                        .ok_or(Error::Request("Qwen3.6 text chat byte bound exceeded"))?;
                    [Some(*content), Some(*calls)]
                }
                (_, ChatMessage::Tool(s)) => [Some(*s), None],
                (_, ChatMessage::Tools(_)) => [None, None],
                _ => [None, None],
            };
            for s in fields.into_iter().flatten() {
                text_bytes = text_bytes
                    .checked_add(s.len())
                    .filter(|&n| n <= MAX_TEXT_BYTES)
                    .ok_or(Error::Request("Qwen3.6 text chat byte bound exceeded"))?;
            }
        }
        // Check input content separately. Retokenizing the rendered prompt alone
        // cannot distinguish a real turn marker from one supplied as user text.
        let mut checked: Vec<&str> = tools.into_iter().collect();
        for m in messages {
            match m {
                ChatMessage::System(s) | ChatMessage::Developer(s) | ChatMessage::User(s) => {
                    checked.push(s)
                }
                ChatMessage::Assistant { content, reasoning } => {
                    checked.push(content);
                    checked.extend(*reasoning);
                }
                ChatMessage::AssistantCalls { content, calls } => {
                    checked.push(content);
                    checked.push(calls);
                }
                ChatMessage::Tool(s) => checked.push(s),
                ChatMessage::Tools(_) => {}
            }
        }
        for s in checked {
            if tokenizer.encode(s)?.iter().any(|id| RESERVED.contains(id)) {
                return Err(Error::Request(
                    "Qwen3.6 text chat rejects protocol markers in content",
                ));
            }
        }
        let mut rendered = String::new();
        if header_count > 0 || tools.is_some() {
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
            if let Some(tools) = tools {
                if !merged.is_empty() {
                    merged.insert_str(0, "\n\n");
                }
                merged.insert_str(0, TOOL_TAIL);
                merged.insert_str(0, trim(tools));
                merged.insert_str(0, TOOL_HEAD);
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
                        rendered.push_str(" thinking\n");
                        rendered.push_str(trim(reasoning.unwrap_or("")));
                        rendered.push_str("\n</think>\n\n");
                    }
                    rendered.push_str(trim(content));
                }
                ChatMessage::AssistantCalls { content, calls } => {
                    start(&mut rendered, "assistant");
                    rendered.push_str(trim(content));
                    for call in history_calls(calls) {
                        rendered.push_str(CALL_OPEN);
                        rendered.push_str("<function=");
                        rendered.push_str(&call.name);
                        rendered.push_str(">\n");
                        for (key, value) in parameters(&call.arguments) {
                            rendered.push_str("<parameter=");
                            rendered.push_str(&key);
                            rendered.push_str(">\n");
                            rendered.push_str(&value);
                            rendered.push_str("\n</parameter>\n");
                        }
                        rendered.push_str("</function>\n</tool_call>");
                    }
                }
                ChatMessage::Tool(s) => {
                    start(&mut rendered, "tool");
                    rendered.push_str("<tool_response>\n");
                    rendered.push_str(trim(s));
                    rendered.push_str("\n</tool_response>");
                }
                _ => unreachable!(),
            }
            end(&mut rendered);
        }
        start(&mut rendered, "assistant");
        rendered.push_str(if options.enable_thinking {
            " thinking\n"
        } else {
            " thinking\n\n</think>\n\n"
        });
        let ids = tokenizer.encode(&rendered)?;
        Ok(ChatPrompt { rendered, ids })
    }
}

const CALL_OPEN: &str = "<tool_call>\n";

/// One call a client sent back in the history.
struct HistoryCall {
    name: String,
    arguments: String,
}

/// Decode the history call array. A history entry this reader cannot decode
/// renders nothing here; the listener validates it before rendering.
fn history_calls(calls: &str) -> Vec<HistoryCall> {
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str(calls) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.to_string();
            let arguments = match item.get("arguments")? {
                serde_json::Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            Some(HistoryCall { name, arguments })
        })
        .collect()
}

/// The declared arguments as ordered parameter text. A value that is not an
/// object renders as one unnamed parameter holding the raw JSON.
fn parameters(arguments: &str) -> Vec<(String, String)> {
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str(arguments) else {
        return vec![("arguments".into(), arguments.into())];
    };
    map.into_iter()
        .map(|(key, value)| {
            let text = match value {
                serde_json::Value::String(s) => s,
                other => other.to_string(),
            };
            (key, text)
        })
        .collect()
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
