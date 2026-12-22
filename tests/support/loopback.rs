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

pub struct SseClient {
    reader: std::io::BufReader<TcpStream>,
    pub headers: String,
}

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

    pub fn event(&mut self) -> Option<String> {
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
        let chunk = String::from_utf8(chunk).unwrap();
        Some(
            chunk
                .strip_prefix("data: ")
                .unwrap()
                .strip_suffix("\n\n")
                .unwrap()
                .to_string(),
        )
    }

    pub fn json(&mut self) -> Value {
        serde_json::from_str(&self.event().unwrap()).unwrap()
    }

    pub fn done(&mut self) {
        assert_eq!(self.event().as_deref(), Some("[DONE]"));
        assert_eq!(self.event(), None);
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
