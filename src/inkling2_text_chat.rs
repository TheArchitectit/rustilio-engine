// spec: inkling2-text-chat-prompt-01, inkling2-text-chat-prompt-02, inkling2-text-chat-prompt-03
//! Text-only prompt construction for the pinned Inkling-2-Mini assets.
//!
//! This module does not select a model, execute a prompt, or apply a tool or
//! output dialect. Literal control spellings and the Strata private-use
//! thinking marker in message bodies remain ordinary text.
use crate::{Result, Token, inkling2_tokenizer::Inkling2Tokenizer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRole {
    System,
    User,
    Assistant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextMessage<'a> {
    pub role: TextRole,
    pub content: &'a str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NamedEffort {
    None,
    Minimal,
    #[default]
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

/// The text is a readable rendering; use `ids` as the model input. Re-encoding
/// `rendered` as framed text would lose the distinction between structure and
/// literal control spellings in a message body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextPrompt {
    pub rendered: String,
    pub ids: Vec<Token>,
}

#[derive(Clone, Copy)]
struct Control(&'static str, Token);
const SYSTEM: Control = Control("<|message_system|>", 200_002);
const USER: Control = Control("<|message_user|>", 200_000);
const MODEL: Control = Control("<|message_model|>", 200_001);
const TEXT: Control = Control("<|content_text|>", 200_004);
const END: Control = Control("<|end_message|>", 200_010);
const END_SAMPLE: Control = Control("<|content_model_end_sampling|>", 200_006);

impl TextRole {
    fn control(self) -> Control {
        match self {
            Self::System => SYSTEM,
            Self::User => USER,
            Self::Assistant => MODEL,
        }
    }
}

impl NamedEffort {
    fn body(self) -> &'static str {
        match self {
            Self::None => "Thinking effort level: 0",
            Self::Minimal => "Thinking effort level: 0.1",
            Self::Low => "Thinking effort level: 0.2",
            Self::Medium => "Thinking effort level: 0.7",
            Self::High => "Thinking effort level: 0.9",
            Self::XHigh | Self::Max => "Thinking effort level: 0.99",
        }
    }
}

#[derive(Clone, Copy)]
enum Piece<'a> {
    Frame(Control),
    Plain(&'a str),
}

impl<'a> Piece<'a> {
    fn as_str(self) -> &'a str {
        match self {
            Self::Frame(Control(mark, _)) => mark,
            Self::Plain(text) => text,
        }
    }
}

// Python str.strip() includes U+001C through U+001F as well as Unicode whitespace.
fn blank_assistant(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
}

fn append_turn<'a>(pieces: &mut Vec<Piece<'a>>, role: TextRole, content: &'a str) {
    pieces.extend([
        Piece::Frame(role.control()),
        Piece::Frame(TEXT),
        Piece::Plain(content),
        Piece::Frame(END),
    ]);
    if role == TextRole::Assistant {
        pieces.push(Piece::Frame(END_SAMPLE));
    }
}

fn pieces<'a>(messages: &[TextMessage<'a>], effort: NamedEffort) -> Vec<Piece<'a>> {
    let mut pieces = Vec::new();
    let mut wrote_effort = false;
    for (idx, &TextMessage { role, content }) in messages.iter().enumerate() {
        if role == TextRole::Assistant && idx + 1 != messages.len() && blank_assistant(content) {
            continue;
        }
        if role != TextRole::System && !wrote_effort {
            append_turn(&mut pieces, TextRole::System, effort.body());
            wrote_effort = true;
        }
        append_turn(&mut pieces, role, content);
    }
    if !wrote_effort {
        append_turn(&mut pieces, TextRole::System, effort.body());
    }
    if effort == NamedEffort::None {
        pieces.extend([Piece::Frame(MODEL), Piece::Frame(TEXT)]);
    }
    pieces
}

/// Render the pinned no-tools, no-tail generation prompt as text for inspection.
/// Use [`encode_text_chat`] rather than `encode_controls` for model input.
pub fn render_text_chat(messages: &[TextMessage<'_>], effort: NamedEffort) -> String {
    pieces(messages, effort)
        .into_iter()
        .map(Piece::as_str)
        .collect()
}

/// Render and tokenize using the existing exact Inkling tokenizer. Only
/// generated frame segments may contribute control IDs.
pub fn encode_text_chat(
    tokenizer: &Inkling2Tokenizer,
    messages: &[TextMessage<'_>],
    effort: NamedEffort,
) -> Result<TextPrompt> {
    let mut rendered = String::new();
    let mut ids = Vec::new();
    for piece in pieces(messages, effort) {
        rendered.push_str(piece.as_str());
        match piece {
            Piece::Frame(Control(_, id)) => ids.push(id),
            Piece::Plain(body) if !body.is_empty() => ids.extend(tokenizer.encode(body)?),
            Piece::Plain(_) => (),
        }
    }
    Ok(TextPrompt { rendered, ids })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_and_default_effort_have_different_finish_boundaries() {
        assert_eq!(
            render_text_chat(&[], NamedEffort::None),
            "<|message_system|><|content_text|>Thinking effort level: 0<|end_message|><|message_model|><|content_text|>"
        );
        assert_eq!(
            render_text_chat(&[], NamedEffort::default()),
            "<|message_system|><|content_text|>Thinking effort level: 0.2<|end_message|>"
        );
    }

    #[test]
    fn whitespace_rule_applies_only_to_prior_assistant_messages() {
        let messages = [
            TextMessage {
                role: TextRole::System,
                content: " ",
            },
            TextMessage {
                role: TextRole::Assistant,
                content: "\u{1f}\u{85}",
            },
            TextMessage {
                role: TextRole::User,
                content: "x",
            },
            TextMessage {
                role: TextRole::Assistant,
                content: "",
            },
        ];
        assert_eq!(
            render_text_chat(&messages, NamedEffort::High),
            concat!(
                "<|message_system|><|content_text|> <|end_message|>",
                "<|message_system|><|content_text|>Thinking effort level: 0.9<|end_message|>",
                "<|message_user|><|content_text|>x<|end_message|>",
                "<|message_model|><|content_text|><|end_message|><|content_model_end_sampling|>"
            )
        );
    }
}
