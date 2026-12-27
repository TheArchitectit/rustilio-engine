// spec: inkling2-text-output-dialect-01, inkling2-text-output-dialect-02
//! Token-aware text and reasoning events for one Inkling-2-Mini reply.
//!
//! This adapter parses the tested text-only subset. It does not serve an API,
//! invoke tools, or move reasoning into the visible text lane.
use crate::{
    Error, Result, Token,
    inkling2_tokenizer::{EOS, Inkling2Tokenizer, PAD},
};
use std::{mem, str};

const MODEL: Token = 200_001;
const TEXT: Token = 200_004;
const THINK: Token = 200_008;
const END: Token = 200_010;
const TOOL_ERROR_TEXT: Token = 200_022;
const TOOL_XML: Token = 200_024;
const TOOL_JSON: Token = 200_049;
const TOOL_TEXT: Token = 200_057;
const END_TEXT: &str = "<|end_message|>";
const HEADER_CHARS: usize = 128;
const END_WHITESPACE_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextLane {
    Content,
    Reasoning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextDelta {
    pub lane: TextLane,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    Header,
    Think,
    ThinkEnd,
    Text,
    TextEnd,
}

#[derive(Default)]
struct Channel {
    phase: Phase,
    header: String,
    end_whitespace: String,
}

fn nonblank(text: &str) -> bool {
    text.chars()
        .any(|c| !c.is_whitespace() && !('\u{1c}'..='\u{1f}').contains(&c))
}

fn emit(deltas: &mut Vec<TextDelta>, lane: TextLane, text: String) {
    if !text.is_empty() {
        deltas.push(TextDelta { lane, text });
    }
}

impl Channel {
    fn accepts(&self, id: Token) -> bool {
        match self.phase {
            Phase::Idle | Phase::Header | Phase::TextEnd | Phase::ThinkEnd => {
                matches!(id, MODEL | TEXT | THINK | END | TOOL_ERROR_TEXT)
            }
            Phase::Think => matches!(id, END | TEXT | TOOL_ERROR_TEXT),
            Phase::Text => id == END,
        }
    }

    fn finish(&mut self, deltas: &mut Vec<TextDelta>) {
        if self.phase == Phase::Header {
            emit(deltas, TextLane::Content, mem::take(&mut self.header));
        }
        *self = Self::default();
    }

    fn control(&mut self, id: Token, deltas: &mut Vec<TextDelta>) {
        match id {
            MODEL => {
                self.finish(deltas);
                self.phase = Phase::Header;
            }
            THINK => {
                self.finish(deltas);
                self.phase = Phase::Think;
            }
            TEXT | TOOL_ERROR_TEXT => {
                self.header.clear();
                self.end_whitespace.clear();
                self.phase = Phase::Text;
            }
            END => match self.phase {
                Phase::Idle | Phase::Header => self.finish(deltas),
                Phase::Think => self.phase = Phase::ThinkEnd,
                Phase::Text => self.phase = Phase::TextEnd,
                Phase::ThinkEnd | Phase::TextEnd => {
                    let lane = if self.phase == Phase::ThinkEnd {
                        TextLane::Reasoning
                    } else {
                        TextLane::Content
                    };
                    let held = mem::take(&mut self.end_whitespace);
                    emit(deltas, lane, format!("{END_TEXT}{held}"));
                }
            },
            _ => unreachable!("only recognized channel marker IDs reach control"),
        }
    }

    fn plain(&mut self, text: String, deltas: &mut Vec<TextDelta>) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        match self.phase {
            Phase::Idle => {
                if nonblank(&text) {
                    self.phase = Phase::Text;
                }
                emit(deltas, TextLane::Content, text);
            }
            Phase::Text => emit(deltas, TextLane::Content, text),
            Phase::Think => emit(deltas, TextLane::Reasoning, text),
            Phase::Header => {
                self.header.push_str(&text);
                if self.header.contains('\n') || self.header.chars().count() > HEADER_CHARS {
                    self.phase = Phase::Text;
                    emit(deltas, TextLane::Content, mem::take(&mut self.header));
                }
            }
            Phase::TextEnd | Phase::ThinkEnd => {
                if nonblank(&text) {
                    let (phase, lane) = if self.phase == Phase::ThinkEnd {
                        (Phase::Think, TextLane::Reasoning)
                    } else {
                        (Phase::Text, TextLane::Content)
                    };
                    self.phase = phase;
                    let whitespace = mem::take(&mut self.end_whitespace);
                    emit(deltas, lane, format!("{END_TEXT}{whitespace}{text}"));
                } else {
                    if text.len() > END_WHITESPACE_BYTES - self.end_whitespace.len() {
                        return Err(Error::Request("Inkling end lookahead exceeded 64 KiB"));
                    }
                    self.end_whitespace.push_str(&text);
                }
            }
        }
        Ok(())
    }
}

// A normal byte token may carry only part of a Unicode scalar. Emit complete
// text (including resynchronization on bad bytes) and retain at most 3 bytes.
fn incremental_utf8(pending: &mut Vec<u8>, bytes: &[u8]) -> String {
    let mut data = mem::take(pending);
    data.extend_from_slice(bytes);
    let mut rest = data.as_slice();
    let mut out = String::new();
    loop {
        match str::from_utf8(rest) {
            Ok(text) => {
                out.push_str(text);
                return out;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                out.push_str(str::from_utf8(&rest[..valid]).expect("verified UTF-8 prefix"));
                // CPython's incremental UTF-8 decoder defers exactly this
                // incomplete surrogate prefix despite its invalid second byte.
                // A third byte disambiguates the errors; a reply end drops it.
                let suffix = &rest[valid..];
                if matches!(suffix, [0xed, 0xa0..=0xbf]) {
                    pending.extend_from_slice(suffix);
                    return out;
                }
                match error.error_len() {
                    Some(invalid) => {
                        out.push('\u{fffd}');
                        rest = &rest[valid + invalid..];
                    }
                    None => {
                        pending.extend_from_slice(&rest[valid..]);
                        return out;
                    }
                }
            }
        }
    }
}

pub struct TextOutput<'a> {
    tokenizer: &'a Inkling2Tokenizer,
    channel: Channel,
    utf8_tail: Vec<u8>,
    closed: bool,
    stop_id: Option<Token>,
}

impl<'a> TextOutput<'a> {
    pub fn new(tokenizer: &'a Inkling2Tokenizer) -> Self {
        Self {
            tokenizer,
            channel: Channel::default(),
            utf8_tail: Vec::new(),
            closed: false,
            stop_id: None,
        }
    }

    /// The pinned stop ID, if a real stop token closed the parser.
    pub fn stop_id(&self) -> Option<Token> {
        self.stop_id
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn reasoning_now(&self) -> bool {
        matches!(self.channel.phase, Phase::Think | Phase::ThinkEnd)
    }

    /// Push one model token. IDs are checked by the pinned codec before any
    /// byte or channel state changes. Genuine invocation tags are unsupported.
    pub fn push(&mut self, id: Token) -> Result<Vec<TextDelta>> {
        if self.closed {
            return Err(Error::Request("Inkling output is closed"));
        }
        let bytes = self.tokenizer.decode_bytes(&[id])?;
        if matches!(id, EOS | PAD) {
            self.stop_id = Some(id);
            return Ok(self.finish());
        }
        if matches!(id, TOOL_XML | TOOL_JSON | TOOL_TEXT) {
            return self.fail(Error::Request(
                "Inkling text output does not accept tool invocation controls",
            ));
        }
        let mut deltas = Vec::new();
        let marker = matches!(id, MODEL | TEXT | THINK | END | TOOL_ERROR_TEXT);
        if marker {
            // Evaluate the actual marker from the phase before consuming a
            // malformed prefix. Emitting its replacement can resolve held
            // lookahead or change Idle to Text, but cannot mask this marker.
            let accepted = self.channel.accepts(id);
            if !self.utf8_tail.is_empty() {
                let bytes = mem::take(&mut self.utf8_tail);
                let replacement = String::from_utf8_lossy(&bytes).into_owned();
                if self.channel.phase == Phase::Header && matches!(id, TEXT | TOOL_ERROR_TEXT) {
                    // Those controls intentionally discard the header; an
                    // incomplete scalar instead belongs to the prior lane.
                    emit(&mut deltas, TextLane::Content, replacement);
                } else if let Err(error) = self.channel.plain(replacement, &mut deltas) {
                    return self.fail(error);
                }
            }
            if accepted {
                self.channel.control(id, &mut deltas);
                return Ok(deltas);
            }
        }
        let text = incremental_utf8(&mut self.utf8_tail, &bytes);
        if let Err(error) = self.channel.plain(text, &mut deltas) {
            return self.fail(error);
        }
        Ok(deltas)
    }

    /// Close a reply after caller-observed end or length limit. Discard a
    /// dangling incomplete UTF-8 scalar and unconfirmed end lookahead.
    pub fn finish(&mut self) -> Vec<TextDelta> {
        if self.closed {
            return Vec::new();
        }
        self.closed = true;
        self.utf8_tail.clear();
        let mut deltas = Vec::new();
        self.channel.finish(&mut deltas);
        deltas
    }

    fn fail(&mut self, error: Error) -> Result<Vec<TextDelta>> {
        self.closed = true;
        self.utf8_tail.clear();
        self.channel = Channel::default();
        Err(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_deltas_keep_partial_scalars_and_replace_complete_bad_bytes() {
        let mut tail = Vec::new();
        assert_eq!(incremental_utf8(&mut tail, &[b'a', 0xf0, 0x9f]), "a");
        assert_eq!(tail, [0xf0, 0x9f]);
        assert_eq!(
            incremental_utf8(&mut tail, &[0xa7, 0xaa, 0xff, b'b']),
            "\u{1F9EA}\u{fffd}b"
        );
        assert!(tail.is_empty());
    }

    #[test]
    fn split_surrogate_prefix_defers_until_the_next_ordinary_byte() {
        let mut tail = Vec::new();
        for second in [0xa0, 0xbf] {
            assert_eq!(incremental_utf8(&mut tail, &[0xed]), "");
            assert_eq!(incremental_utf8(&mut tail, &[second]), "");
            assert_eq!(tail, [0xed, second]);
            assert_eq!(incremental_utf8(&mut tail, b"a"), "\u{fffd}\u{fffd}a");
            assert!(tail.is_empty());
        }
    }

    #[test]
    fn quoted_end_marker_remains_reasoning_when_ordinary_text_follows() {
        let mut c = Channel::default();
        let mut events = Vec::new();
        c.control(THINK, &mut events);
        c.control(END, &mut events);
        c.plain(" \t".to_owned(), &mut events).unwrap();
        assert!(events.is_empty());
        c.plain("literal".to_owned(), &mut events).unwrap();
        assert_eq!(
            events,
            [TextDelta {
                lane: TextLane::Reasoning,
                text: "<|end_message|> \tliteral".into()
            }]
        );
    }

    #[test]
    fn end_lookahead_has_a_finite_bound() {
        let mut c = Channel {
            phase: Phase::TextEnd,
            ..Channel::default()
        };
        let mut events = Vec::new();
        c.plain(" ".repeat(END_WHITESPACE_BYTES), &mut events)
            .unwrap();
        assert!(c.plain(" ".to_owned(), &mut events).is_err());
        assert!(events.is_empty());
    }
}
