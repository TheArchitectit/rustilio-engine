// spec: product-efficiency-17
//! The join key a request's cache rows carry: the id the listener admitted for
//! this request, never the placeholder. One request prints exactly two rows —
//! its own delta under `scope=request req=<id>` and the unchanged cumulative
//! row beside it — through the one shared reporter every served adapter calls.
//!
//! The id is observed twice per request: the fixture backend sees the scoped id
//! the listener entered, and the client reads the served id off the wire. The
//! pair only joins if the two are the same key, so a counter that agreed only
//! with itself would not be evidence.
#![cfg(feature = "local-chat-api")]
#[path = "support/loopback.rs"]
mod wire;
use rustilio_engine::{
    Stop,
    chat_template::ChatMessage,
    local_chat_api::{Answer, ChatBackend, Failure, LoopbackChat, MODEL_ID, served},
};
use serde_json::{Value, json};
use std::cell::RefCell;

const PATH: &str = "/v1/chat/completions";

/// A snapshot with every counter zero but the three the served row takes, so
/// the delta a request earns is readable in the row it prints.
fn snapshot(hits: u64, misses: u64, bytes_read: u64) -> rustilio_engine::residency::CacheStats {
    rustilio_engine::residency::CacheStats {
        hits,
        misses,
        bytes_read,
        ..Default::default()
    }
}

/// The facts one request's cache rows report, and the id they reported under.
#[derive(Default)]
struct Seen {
    ids: RefCell<Vec<String>>,
    facts: RefCell<Vec<served::ServedFacts>>,
}

impl Seen {
    fn ids(&self) -> Vec<String> {
        self.ids.borrow().clone()
    }
}

/// The backend seam the adapters use: take the request's id from the listener's
/// scope and report the two rows under it. This fixture is driven through the
/// real `serve_request` path, so an unthreaded id shows up here as `-`.
impl ChatBackend for Seen {
    fn complete(&self, _messages: &[ChatMessage<'_>], _max_new: usize) -> Result<Answer, Failure> {
        let before = snapshot(1, 4, 32_768);
        let now = snapshot(3, 6, 40_960);
        self.ids.borrow_mut().push(served::request_id());
        let facts = served::request_facts(&now, &before, &served::request_id());
        self.facts.borrow_mut().push(facts);
        Ok(Answer {
            text: "Hello".to_string(),
            prompt_tokens: 2,
            completion_tokens: 1,
            stop: Stop::Eos,
            facts,
        })
    }
}

fn body(text: &str) -> Value {
    json!({"model":MODEL_ID,"messages":[{"role":"user","content":text}],"max_completion_tokens":1,"stream":false})
}

fn send(server: &LoopbackChat, backend: &Seen, text: &str) -> String {
    let wire = wire::request("POST", PATH, server.port(), &body(text).to_string(), "");
    let (status, _, got) = wire::roundtrip(server, backend, wire);
    assert_eq!(status, 200, "{got}");
    got["id"].as_str().expect("served id").to_string()
}

/// One request's pair: the request row first, under the admitted id, then the
/// unchanged totals. Exactly two rows, never a third.
fn pair(
    now: &rustilio_engine::residency::CacheStats,
    before: &rustilio_engine::residency::CacheStats,
    id: &str,
) -> (String, String) {
    let (request, cumulative) =
        served::request_cache_rows(now, before, id, true).expect("recording prints the pair");
    (request, cumulative)
}

/// A request's rows carry the id the listener admitted, not the placeholder: the
/// backend sees the scoped id, the client reads the served id, and the pair is
/// printed under it.
#[test]
fn a_requests_rows_carry_the_id_the_listener_admitted() {
    let server = LoopbackChat::bind(0).unwrap();
    let backend = Seen::default();
    let id = send(&server, &backend, "ok");
    // The id the served row and the cache row both print: real, joinable.
    assert!(id.starts_with("chatcmpl-"), "{id}");
    assert_ne!(id, "-", "a served request never reports the unknown");
    let seen = backend.ids();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0], id, "the cache row's id is the served row's key");
    // The facts the request reported are its own delta, taken under that id.
    let facts = *backend.facts.borrow().last().expect("one request reported");
    assert_eq!(
        (facts.cache_hits, facts.cache_misses, facts.file_bytes),
        (2, 2, 8192)
    );
    let (request, cumulative) = pair(&snapshot(3, 6, 40_960), &snapshot(1, 4, 32_768), &id);
    assert!(
        request.starts_with(&format!("residency-request: scope=request req={id} hits=2")),
        "{request}"
    );
    assert!(!request.contains("req=-"), "{request}");
    assert!(
        cumulative.starts_with("residency: scope=cumulative hits=3"),
        "{cumulative}"
    );
    assert!(!cumulative.contains("req="), "{cumulative}");
}

/// Consecutive requests are different requests and get different ids; each
/// request's own pair stays under its own key.
#[test]
fn consecutive_requests_get_distinct_ids() {
    let server = LoopbackChat::bind(0).unwrap();
    let backend = Seen::default();
    let first = send(&server, &backend, "ok");
    let second = send(&server, &backend, "ok");
    assert_ne!(first, second, "two requests share no key");
    let seen = backend.ids.borrow().clone();
    assert_eq!(seen, [first.clone(), second.clone()]);
    // The pair of the second request names the second id and not the first.
    let (request, _) = pair(&snapshot(2, 0, 0), &snapshot(0, 0, 0), &second);
    assert!(request.contains(&format!("req={second} ")), "{request}");
    assert!(!request.contains(&format!("req={first} ")), "{request}");
}

/// The scope restores the id it replaced, so a request never inherits the key
/// of the request before it and a backend driven outside a request prints the
/// unknown rather than a stale id.
#[test]
fn the_scope_restores_the_id_it_replaced() {
    assert_eq!(served::request_id(), "-", "no request is in scope");
    {
        let _outer = served::scope("chatcmpl-outer");
        assert_eq!(served::request_id(), "chatcmpl-outer");
        {
            let _inner = served::scope("chatcmpl-inner");
            assert_eq!(served::request_id(), "chatcmpl-inner");
        }
        assert_eq!(
            served::request_id(),
            "chatcmpl-outer",
            "the inner request's key does not leak outward"
        );
    }
    assert_eq!(
        served::request_id(),
        "-",
        "the outer request's key does not leak past its own scope"
    );
}

/// Every served adapter reports through the one shared reporter under the
/// scoped id, so a request prints exactly two rows on all three lanes: the
/// Qwen3.6 adapter, the Qwen3.8 adapter and the MiniCPM5 adapter.
#[test]
fn all_three_adapters_report_the_admitted_id() {
    let adapters = [
        ("qwen35", include_str!("../src/local_chat_api/qwen35.rs")),
        (
            "minicpm5",
            include_str!("../src/local_chat_api/minicpm5.rs"),
        ),
        (
            "qwen36",
            include_str!("../src/local_chat_api/qwen36.rs"),
        ),
    ];
    for (name, source) in adapters {
        let calls = source.matches("request_facts(").count()
            + source.matches("report_request_cache(").count();
        assert!(calls >= 1, "{name} reports no cache rows at all");
        assert!(
            source.contains("served::request_id()")
                || source.contains("super::served::request_id()"),
            "{name} does not report the admitted id"
        );
        assert!(
            !source.contains("req\", \"-\"") && !source.contains(", \"-\");"),
            "{name} still passes the placeholder as the join key"
        );
    }
    // One definition of the reporter, in the module that owns the format.
    let served_source = include_str!("../src/local_chat_api/served.rs");
    assert_eq!(
        served_source
            .matches("pub fn report_request_cache(")
            .count(),
        1,
        "exactly one report_request_cache is defined"
    );
    for (name, source) in adapters {
        assert!(
            !source.contains("fn report_request_cache("),
            "{name} defines a second reporter"
        );
    }
}

/// The Messages surface enters the same scope with its own served id, so the
/// Anthropic lane's cache pair joins its `msg_` row too.
#[test]
fn the_messages_lane_reports_the_id_it_serves() {
    let server = LoopbackChat::bind(0).unwrap();
    let backend = Seen::default();
    let body = json!({
        "model": MODEL_ID,
        "max_tokens": 1,
        "messages": [{"role": "user", "content": "ok"}],
        "stream": false,
    });
    let wire = wire::request(
        "POST",
        "/v1/messages",
        server.port(),
        &body.to_string(),
        "anthropic-version: 2023-06-01\r\n",
    );
    let (status, _, got) = wire::roundtrip(&server, &backend, wire);
    assert_eq!(status, 200, "{got}");
    let id = got["id"].as_str().expect("served id").to_string();
    assert!(id.starts_with("msg_"), "{id}");
    assert_eq!(backend.ids(), [id]);
}

/// The pair carries the request's own delta and the unchanged totals: the two
/// rows cannot drift apart, and the request row keeps every counter of the
/// declared set, in the cumulative row's order, with `read_ahead_bytes` last.
#[test]
fn the_pair_carries_the_delta_and_the_declared_counter_set() {
    let (request, cumulative) = pair(
        &snapshot(3, 6, 40_960),
        &snapshot(1, 4, 32_768),
        "chatcmpl-set",
    );
    let counters: Vec<&str> = request
        .split_once("req=chatcmpl-set ")
        .expect("the join key leads the row")
        .1
        .split_whitespace()
        .map(|field| field.split_once('=').expect("key=value").0)
        .collect();
    assert_eq!(
        counters,
        [
            "hits",
            "misses",
            "hit_bytes",
            "miss_bytes",
            "bytes_read",
            "fills",
            "evictions",
            "ssd_hits",
            "ssd_hit_bytes",
            "demoted_ranges",
            "demoted_bytes",
            "promoted_ranges",
            "promoted_bytes",
            "discarded_ranges",
            "discarded_bytes",
            "ssd_spilled_bytes",
            "ssd_reread_bytes",
            "ssd_spill_events",
            "ssd_reread_events",
            "window_bytes",
            "read_ahead_bytes",
        ],
        "the request row's counter set moved"
    );
    assert!(request.contains("hits=2 misses=2 "), "{request}");
    assert!(cumulative.contains("hits=3 misses=6"), "{cumulative}");
    assert!(!cumulative.contains("req="), "{cumulative}");
}
