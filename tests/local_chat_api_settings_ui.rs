#![cfg(all(feature = "local-chat-api", feature = "cuda"))]
#[path = "support/loopback.rs"]
mod wire;
use rustilio_engine::{
    chat_template::ChatMessage,
    local_chat_api::{
        Answer, ChatBackend, Failure, LoopbackChat, Settings, StreamAnswer, StreamFailure,
    },
};
use std::cell::Cell;
use std::path::PathBuf;

struct Unopened {
    calls: Cell<usize>,
}

impl ChatBackend for Unopened {
    fn complete(&self, _: &[ChatMessage<'_>], _: usize) -> Result<Answer, Failure> {
        self.calls.set(self.calls.get() + 1);
        Err(Failure::Backend)
    }
    fn count_prompt(&self, _: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        self.calls.set(self.calls.get() + 1);
        Err(Failure::Backend)
    }
    fn stream(
        &self,
        _: &[ChatMessage<'_>],
        _: usize,
        _: &mut dyn FnMut(&str) -> std::io::Result<()>,
    ) -> Result<StreamAnswer, StreamFailure> {
        self.calls.set(self.calls.get() + 1);
        Err(Failure::Backend.into())
    }
}

fn roundtrip(
    server: &LoopbackChat,
    backend: &Unopened,
    wire_text: String,
) -> (u16, String, String) {
    let port = server.port();
    let caller = std::thread::spawn(move || wire::raw_client(port, wire_text));
    server.serve_one(backend).unwrap();
    caller.join().unwrap()
}

fn temp_settings() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "rustilio-settings-ui-{}-{}",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ));
    std::fs::create_dir_all(&directory).unwrap();
    directory.join("chat.json")
}

// spec: product-release-09
#[test]
fn settings_page_reads_validates_and_persists_without_touching_inference() {
    let path = temp_settings();
    std::fs::write(
        &path,
        "{\"context\":2048,\"max_new\":512,\"kv_type\":\"Q4_0\"}\n",
    )
    .unwrap();
    let previous = std::env::var_os("RUSTILIO_CHAT_SETTINGS");
    // SAFETY: this test binary has one test, so no other thread reads the
    // environment while the listener and its settings handle are built.
    unsafe { std::env::set_var("RUSTILIO_CHAT_SETTINGS", &path) };
    let settings = Settings::new(2048, Some(512), Some("Q4_0")).unwrap();
    let server = LoopbackChat::bind_qwen35(0, settings).unwrap();
    let backend = Unopened {
        calls: Cell::new(0),
    };
    let port = server.port();

    let (status, headers, body) = roundtrip(
        &server,
        &backend,
        wire::request("GET", "/settings", port, "", ""),
    );
    assert_eq!(status, 200);
    assert!(
        headers
            .to_ascii_lowercase()
            .contains("content-type: text/html")
    );
    assert!(
        headers
            .to_ascii_lowercase()
            .contains("content-security-policy:")
    );
    assert!(
        headers
            .to_ascii_lowercase()
            .contains("x-frame-options: deny")
    );
    assert!(body.contains("Engine settings"));

    let (status, _, body) = roundtrip(
        &server,
        &backend,
        wire::request("GET", "/settings/page.css", port, "", ""),
    );
    assert_eq!(status, 200);
    assert!(body.contains("color-scheme"));

    let (status, _, body) = roundtrip(
        &server,
        &backend,
        wire::request("GET", "/settings/api", port, "", ""),
    );
    assert_eq!(status, 200);
    let snapshot: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(snapshot["effective"]["context"], 2048);
    assert_eq!(snapshot["effective"]["kv_type"], "Q4_0");
    assert_eq!(snapshot["effective"]["decode_kernel"], "auto");
    assert_eq!(snapshot["path"], path.to_string_lossy().as_ref());
    assert_eq!(snapshot["provenance"]["context"], "file");
    assert_eq!(snapshot["provenance"]["decode_kernel"], "default");
    assert_eq!(snapshot["effective"]["ssd_path"], "");
    assert_eq!(snapshot["effective"]["ssd_bytes"], 0);

    let update = r#"{"context":4096,"max_new":777,"kv_type":"Q8_0","decode_kernel":"fused","prefill_kernel":"split","q6k_chunks":7,"ssd_path":"","ssd_bytes":0}"#;
    let origin = format!("Origin: http://127.0.0.1:{port}\r\n");
    let (status, _, body) = roundtrip(
        &server,
        &backend,
        wire::request("PUT", "/settings/api", port, update, &origin),
    );
    assert_eq!(status, 200, "{body}");
    let saved: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(saved["saved"], true);
    assert_eq!(saved["restart_required"], true);
    let changed = saved["changed"].as_array().unwrap();
    for key in [
        "context",
        "max_new",
        "kv_type",
        "decode_kernel",
        "prefill_kernel",
        "q6k_chunks",
    ] {
        assert!(changed.iter().any(|value| value == key), "missing {key}");
    }
    let on_disk: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(on_disk["context"], 4096);
    assert_eq!(on_disk["max_new"], 777);
    assert_eq!(on_disk["kv_type"], "Q8_0");
    assert_eq!(on_disk["decode_kernel"], "fused");
    assert_eq!(on_disk["prefill_kernel"], "split");
    assert_eq!(on_disk["q6k_chunks"], 7);
    assert_eq!(on_disk["ssd_path"], "");
    assert_eq!(on_disk["ssd_bytes"], 0);
    Settings::load(2048).expect("the listener accepts the saved document");

    // POST is the same save path, and an unsupported method is refused with
    // its Allow header rather than reaching the store.
    let (status, _, _) = roundtrip(
        &server,
        &backend,
        wire::request("POST", "/settings/api", port, update, &origin),
    );
    assert_eq!(status, 200);
    let (status, headers, _) = roundtrip(
        &server,
        &backend,
        wire::request("DELETE", "/settings/api", port, "", ""),
    );
    assert_eq!(status, 405);
    assert!(
        headers
            .to_ascii_lowercase()
            .contains("allow: get, put, post")
    );

    let before = std::fs::read_to_string(&path).unwrap();
    let oversized = format!("{{\"context\":\"{}\"}}", "x".repeat(70 * 1024));
    let (status, _, _) = roundtrip(
        &server,
        &backend,
        wire::request("PUT", "/settings/api", port, &oversized, &origin),
    );
    assert_eq!(status, 413);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

    let before = std::fs::read_to_string(&path).unwrap();
    let invalid = r#"{"context":4096,"max_new":777,"kv_type":"Q8_0","decode_kernel":"fused","prefill_kernel":"split","q6k_chunks":33,"ssd_path":"","ssd_bytes":0}"#;
    let (status, _, _) = roundtrip(
        &server,
        &backend,
        wire::request("PUT", "/settings/api", port, invalid, &origin),
    );
    assert_eq!(status, 400);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

    let (status, _, _) = roundtrip(
        &server,
        &backend,
        wire::request(
            "PUT",
            "/settings/api",
            port,
            update,
            "Origin: http://evil.example\r\n",
        ),
    );
    assert_eq!(status, 403);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

    let foreign_host =
        "GET /settings HTTP/1.1\r\nHost: evil.example\r\nConnection: close\r\n\r\n".to_string();
    let (status, _, _) = roundtrip(&server, &backend, foreign_host);
    assert_eq!(status, 403);

    // The inference/control surface keeps its non-browser guard.
    let (status, _, _) = roundtrip(
        &server,
        &backend,
        wire::request("GET", "/v1/models", port, "", &origin),
    );
    assert_eq!(status, 403);
    assert_eq!(backend.calls.get(), 0, "settings routes opened the backend");

    // SAFETY: same single-test reasoning as the set above.
    unsafe {
        match previous {
            Some(value) => std::env::set_var("RUSTILIO_CHAT_SETTINGS", value),
            None => std::env::remove_var("RUSTILIO_CHAT_SETTINGS"),
        }
    }
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
