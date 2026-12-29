//! The OpenAI chat wire types: what the endpoint accepts and how a message
//! flattens into the prompt. Standard fields a client always sends are
//! accepted and ignored rather than rejected; the fields that change the run
//! are parsed.

use serde::{Deserialize, Deserializer};

use crate::qwen36_chat::ChatMessage;
use std::net::{IpAddr, Ipv4Addr};

#[derive(Deserialize)]
pub struct Input {
    pub model: String,
    pub messages: Vec<Message>,
    pub max_tokens: Option<usize>,
    pub max_completion_tokens: Option<usize>,
    #[serde(default)]
    pub stream: bool,
    pub stream_options: Option<StreamOptions>,
    pub n: Option<u32>,
    pub temperature: Option<f32>,
    pub chat_template_kwargs: Option<Template>,
    /// Accepted and ignored: sampling and response options this endpoint does
    /// not implement. A client sending them is choosing the model's defaults.
    #[serde(flatten)]
    #[allow(dead_code)]
    pub ignored: Ignored,
}

/// Parsed so the request is accepted; the endpoint implements none of these.
#[allow(dead_code)]
#[derive(Deserialize, Default)]
pub struct Ignored {
    pub top_p: Option<serde_json::Value>,
    pub stop: Option<serde_json::Value>,
    pub presence_penalty: Option<serde_json::Value>,
    pub frequency_penalty: Option<serde_json::Value>,
    pub seed: Option<serde_json::Value>,
    pub user: Option<serde_json::Value>,
    pub logit_bias: Option<serde_json::Value>,
    pub logprobs: Option<serde_json::Value>,
    pub top_logprobs: Option<serde_json::Value>,
    pub response_format: Option<serde_json::Value>,
    pub tools: Option<serde_json::Value>,
    pub tool_choice: Option<serde_json::Value>,
    pub parallel_tool_calls: Option<serde_json::Value>,
    pub metadata: Option<serde_json::Value>,
    pub store: Option<serde_json::Value>,
    pub service_tier: Option<serde_json::Value>,
    pub reasoning_effort: Option<serde_json::Value>,
    pub verbosity: Option<serde_json::Value>,
}

#[derive(Deserialize)]
pub struct StreamOptions {
    #[serde(default)]
    pub include_usage: bool,
}

#[derive(Deserialize)]
pub struct Template {
    #[serde(default)]
    pub enable_thinking: bool,
}

pub struct Message {
    pub role: Role,
    content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    Developer,
    User,
    Assistant,
}

/// The wire form of a message: `content` is a string or an array of typed
/// parts, as the standard clients send it. Parts flatten to their text.
#[derive(Deserialize)]
struct Wire {
    role: Role,
    content: Content,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Text(String),
    Parts(Vec<Part>),
}

#[derive(Deserialize)]
struct Part {
    #[serde(default)]
    text: Option<String>,
}

impl<'de> Deserialize<'de> for Message {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let content = match wire.content {
            Content::Text(text) => text,
            Content::Parts(parts) => parts
                .into_iter()
                .filter_map(|part| part.text)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        Ok(Self {
            role: wire.role,
            content,
        })
    }
}

impl Message {
    pub fn typed(&self) -> ChatMessage<'_> {
        match self.role {
            Role::System => ChatMessage::System(&self.content),
            Role::Developer => ChatMessage::Developer(&self.content),
            Role::User => ChatMessage::User(&self.content),
            Role::Assistant => ChatMessage::Assistant {
                content: &self.content,
                reasoning: None,
            },
        }
    }
}

/// A request peer is accepted from loopback always, and from the shared
/// address block `100.64.0.0/10` only when the server was explicitly bound to a
/// non-loopback address: a mesh-bind operator has opted into mesh clients, and
/// the Host check still requires the bound address.
pub fn peer_allowed(peer: IpAddr, bind_ip: Ipv4Addr) -> bool {
    if peer.is_loopback() {
        return true;
    }
    let IpAddr::V4(v4) = peer else {
        return false;
    };
    let [first, second, ..] = v4.octets();
    !bind_ip.is_loopback() && first == 100 && (64..=127).contains(&second)
}
