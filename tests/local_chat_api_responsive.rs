#![cfg(feature = "local-chat-api")]
//! Responsive control routes and one inference at a time (qwen36-local-chat-api-06).
//!
//! The worker-thread serve loop is driven over real loopback sockets with a
//! fake slow backend: a control route answers while an inference is in flight,
//! a second inference gets the documented retryable overload class, and the
//! next request after the first completes succeeds.
#[path = "support/loopback.rs"]
mod wire;

use rustilio_engine::{
    Stop,
    chat_template::ChatMessage,
    local_chat_api::{Answer, ChatBackend, Failure, LoopbackChat, inference_loop},
};
use serde_json::json;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc,
};

const PATH: &str = "/v1/chat/completions";

/// A backend whose completion blocks until the test releases it, so a request
/// can be held in flight while other connections are exercised.
struct Slow {
    entered: mpsc::Sender<()>,
    release: Mutex<mpsc::Receiver<()>>,
    prompt_tokens: usize,
    calls: AtomicUsize,
}
impl ChatBackend for Slow {
    fn count_prompt(&self, _: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        Ok(self.prompt_tokens)
    }
    fn complete(&self, _: &[ChatMessage<'_>], _: usize) -> Result<Answer, Failure> {
        // Only the first call is held in flight; later calls answer at once so
        // the post-overload retry can succeed.
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            let _ = self.entered.send(());
            let _ = self.release.lock().unwrap().recv();
        }
        Ok(Answer {
            text: "done".to_string(),
            prompt_tokens: self.prompt_tokens,
            completion_tokens: 1,
            stop: Stop::Eos,
            facts: Default::default(),
        })
    }
}

fn chat(port: u16) -> String {
    wire::request(
        "POST",
        PATH,
        port,
        &json!({"model":rustilio_engine::local_chat_api::MODEL_ID,
                "messages":[{"role":"user","content":"hi"}],
                "max_completion_tokens":4,"stream":false})
        .to_string(),
        "",
    )
}

fn models(port: u16) -> String {
    wire::request("GET", "/v1/models", port, "", "")
}

#[test]
fn control_answers_during_generation_and_concurrent_inference_is_retryable() {
    let server = LoopbackChat::bind(0).unwrap();
    let port = server.port();
    let stop = Arc::new(AtomicBool::new(false));
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let (report, report_rx) = mpsc::channel();

    let orchestrator = {
        let stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            // Start one inference and hold it in flight.
            let first = std::thread::spawn(move || wire::client(port, chat(port)));
            entered_rx
                .recv()
                .expect("the inference reached the backend");

            // A control route answers while the inference is still in flight.
            let (status, _, listed) = wire::client(port, models(port));
            let control_status = status;
            let listed_ok = listed["data"][0]["context_window"] == json!(1024);

            // A second inference gets the documented retryable overload.
            let (second, _, over) = wire::client(port, chat(port));

            // Let the first finish, then the next request succeeds.
            release.send(()).expect("release the held inference");
            let (first_status, _, _) = first.join().expect("first client joined");
            // The identical request succeeds once the slot frees; retry the
            // retryable overload until the worker has cleared its slot.
            let mut third = 429;
            for _ in 0..200 {
                let (status, _, _) = wire::client(port, chat(port));
                third = status;
                if third == 200 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }

            stop.store(true, Ordering::Relaxed);
            report
                .send((
                    control_status,
                    listed_ok,
                    second,
                    over["error"]["code"].clone(),
                    first_status,
                    third,
                ))
                .unwrap();
        })
    };

    rustilio_engine::local_chat_api::serve_until(
        &server,
        move |server, requests| {
            let backend = Slow {
                entered,
                release: Mutex::new(release_rx),
                prompt_tokens: 2,
                calls: AtomicUsize::new(0),
            };
            inference_loop(server, &backend, requests);
            Ok(())
        },
        || stop.load(Ordering::Relaxed),
    )
    .unwrap();

    orchestrator.join().unwrap();
    let (control_status, listed_ok, second, code, first_status, third) = report_rx.recv().unwrap();
    assert_eq!(control_status, 200, "a listing answered during generation");
    assert!(listed_ok, "the listing advertises the served context");
    assert_eq!(second, 429, "concurrent inference is the retryable 429");
    assert_eq!(code, json!("capacity_contention"));
    assert_eq!(first_status, 200, "the in-flight request completes");
    assert_eq!(third, 200, "the next request after completion succeeds");
}
