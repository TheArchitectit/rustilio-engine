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
