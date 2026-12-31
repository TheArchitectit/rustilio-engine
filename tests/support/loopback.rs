use serde_json::Value;
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpStream},
    time::Duration,
};

pub fn request(method: &str, path: &str, port: u16, body: &str, extra: &str) -> String {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}\r\n{body}",
        body.len()
    )
}
/// The raw response for routes that are not JSON (the settings page and its
/// assets). The caller asserts the status, headers and body itself.
#[allow(dead_code)] // Shared by test binaries that do not all serve HTML.
pub fn raw_client(port: u16, wire: String) -> (u16, String, String) {
    let mut sock = TcpStream::connect(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)).unwrap();
    sock.set_read_timeout(Some(Duration::from_secs(180)))
        .unwrap();
    sock.write_all(wire.as_bytes()).unwrap();
    let mut full = String::new();
    sock.read_to_string(&mut full).unwrap();
    let (headers, body) = full.split_once("\r\n\r\n").unwrap();
    let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, headers.to_string(), body.to_string())
}

pub fn client(port: u16, wire: String) -> (u16, String, Value) {
    let mut sock = TcpStream::connect(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)).unwrap();
    sock.set_read_timeout(Some(Duration::from_secs(180)))
        .unwrap();
    sock.write_all(wire.as_bytes()).unwrap();
    let mut full = String::new();
    sock.read_to_string(&mut full).unwrap();
    let (headers, body) = full.split_once("\r\n\r\n").unwrap();
    let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
    assert!(
        headers
            .to_ascii_lowercase()
            .contains("content-type: application/json"),
        "{headers}"
    );
    (
        status,
        headers.to_string(),
        serde_json::from_str(body).unwrap(),
    )
}
// Shared by several test binaries; not every binary that includes this
// module calls it, so the unused-function lint is permitted here.
#[allow(dead_code)]
pub fn roundtrip(
    server: &rustilio_engine::local_chat_api::LoopbackChat,
    backend: &impl rustilio_engine::local_chat_api::ChatBackend,
    wire: String,
) -> (u16, String, Value) {
    let port = server.port();
    let caller = std::thread::spawn(move || client(port, wire));
    server.serve_one(backend).unwrap();
    caller.join().unwrap()
}

#[allow(dead_code)] // Compiled into test binaries that answer only JSON routes.
pub struct SseClient {
    reader: std::io::BufReader<TcpStream>,
    pub headers: String,
}

#[allow(dead_code)] // See the struct: not every route binary streams.
impl SseClient {
    pub fn open(port: u16, wire: String) -> Self {
        use std::io::BufRead;
        let mut sock = TcpStream::connect(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)).unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(180)))
            .unwrap();
        sock.write_all(wire.as_bytes()).unwrap();
        let mut reader = std::io::BufReader::new(sock);
        let mut headers = String::new();
        loop {
            let mut line = String::new();
            assert_ne!(reader.read_line(&mut line).unwrap(), 0);
            if line == "\r\n" {
                break;
            }
            headers.push_str(&line);
        }
        assert!(headers.starts_with("HTTP/1.1 200 OK\r\n"), "{headers}");
        let lower = headers.to_ascii_lowercase();
        assert!(lower.contains("content-type: text/event-stream\r\n"));
        assert!(lower.contains("transfer-encoding: chunked\r\n"));
        assert!(!lower.contains("content-length:"));
        Self { reader, headers }
    }

    fn frame(&mut self) -> Option<String> {
        use std::io::BufRead;
        let mut size = String::new();
        assert_ne!(self.reader.read_line(&mut size).unwrap(), 0);
        let size = usize::from_str_radix(size.strip_suffix("\r\n").unwrap(), 16).unwrap();
        let mut chunk = vec![0; size];
        self.reader.read_exact(&mut chunk).unwrap();
        let mut suffix = [0; 2];
        self.reader.read_exact(&mut suffix).unwrap();
        assert_eq!(&suffix, b"\r\n");
        if size == 0 {
            return None;
        }
        Some(String::from_utf8(chunk).unwrap())
    }

    pub fn event(&mut self) -> Option<String> {
        self.frame().map(|frame| {
            frame
                .strip_prefix("data: ")
                .unwrap()
                .strip_suffix("\n\n")
                .unwrap()
                .to_string()
        })
    }

    #[allow(dead_code)] // Used by Anthropic tests, not the OpenAI-only target.
    pub fn named(&mut self, expected: &str) -> Value {
        let frame = self.frame().unwrap();
        let (name, data) = frame.split_once("\n").unwrap();
        assert_eq!(name, format!("event: {expected}"));
        let data = data
            .strip_prefix("data: ")
            .unwrap()
            .strip_suffix("\n\n")
            .unwrap();
        let value: Value = serde_json::from_str(data).unwrap();
        assert_eq!(value["type"], expected);
        value
    }

    pub fn json(&mut self) -> Value {
        serde_json::from_str(&self.event().unwrap()).unwrap()
    }

    pub fn done(&mut self) {
        assert_eq!(self.event().as_deref(), Some("[DONE]"));
        self.http_end();
    }

    pub fn http_end(&mut self) {
        assert_eq!(self.frame(), None);
        let mut tail = [0; 1];
        assert_eq!(self.reader.read(&mut tail).unwrap(), 0);
    }

    #[cfg(target_os = "linux")]
    #[allow(dead_code)] // This support module is also compiled by the packed-model test.
    pub fn reset(self) {
        use std::os::fd::AsRawFd;
        let linger = libc::linger {
            l_onoff: 1,
            l_linger: 0,
        };
        // SAFETY: the reader owns a live TCP socket; the option is a live linger struct of the exact size.
        assert_eq!(
            unsafe {
                libc::setsockopt(
                    self.reader.get_ref().as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_LINGER,
                    (&raw const linger).cast(),
                    std::mem::size_of::<libc::linger>() as libc::socklen_t,
                )
            },
            0
        );
        drop(self);
    }
}

#[allow(dead_code)] // Shared by the direct-wire fixture and exact model test targets.
pub enum Sdk {
    Python,
    JavaScript,
    AnthropicPython,
}

/// Runs the installed SDK in an isolated process. If the child exits before
/// sending all planned requests, a few deliberately invalid loopback requests
/// release the blocking test server. Their 404s cannot pass the success gates.
#[allow(dead_code)]
pub fn sdk_client(
    sdk: Sdk,
    port: u16,
    mode: &'static str,
    planned: usize,
) -> std::thread::JoinHandle<std::process::Output> {
    let script_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sdk");
    let mut cmd = match sdk {
        Sdk::Python => {
            let python = std::env::var_os("RUSTILIO_OPENAI_PYTHON")
                .expect("activate the pinned SDK's Python interpreter");
            let mut x = std::process::Command::new(python);
            x.arg(script_dir.join("openai_chat.py"));
            x
        }
        Sdk::AnthropicPython => {
            let python = std::env::var_os("RUSTILIO_ANTHROPIC_PYTHON")
                .expect("activate the pinned Anthropic SDK's Python interpreter");
            let mut x = std::process::Command::new(python);
            x.arg(script_dir.join("anthropic_messages.py"));
            x
        }
        Sdk::JavaScript => {
            let mut x = std::process::Command::new("node");
            x.arg(script_dir.join("openai_chat.cjs"));
            x
        }
    };
    cmd.env_clear().arg(port.to_string()).arg(mode);
    if let Some(path) = std::env::var_os("PATH") {
        cmd.env("PATH", path);
    }
    if let Sdk::JavaScript = sdk {
        cmd.arg(std::env::var_os("RUSTILIO_OPENAI_NODE_ROOT").expect("install the pinned JS SDK"));
    }
    std::thread::spawn(move || {
        let output = cmd.output();
        for _ in 0..planned {
            if let Ok(mut sock) = TcpStream::connect(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)) {
                let fallback = request("GET", "/sdk-test-child-exited", port, "", "");
                let _ = sock.write_all(fallback.as_bytes());
            }
        }
        output.expect("could not run the pinned SDK client")
    })
}

#[allow(dead_code)]
pub fn sdk_output(run: std::thread::JoinHandle<std::process::Output>) {
    let result = run.join().expect("SDK test child did not exit normally");
    let out = String::from_utf8_lossy(&result.stdout);
    let err = String::from_utf8_lossy(&result.stderr);
    assert!(
        result.status.success(),
        "SDK exited {}\n{out}\n{err}",
        result.status
    );
    eprint!("{out}{err}");
}
