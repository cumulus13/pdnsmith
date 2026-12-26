//! End to end tests against a tiny in-process HTTP server.

use std::{
    io::{Read, Write},
    net::TcpListener,
    process::{Command, Output},
    sync::mpsc,
    thread,
};

fn serve(status: &'static str, body: &'static str) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut data = Vec::new();
            let mut buf = [0; 4096];
            while let Ok(n) = stream.read(&mut buf) {
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data).to_ascii_lowercase();
                let complete = text.split_once("\r\n\r\n").is_some_and(|(head, rest)| {
                    let length = head
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: "))
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                    rest.len() >= length
                });
                if n == 0 || complete {
                    break;
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&data).into_owned());
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (url, rx)
}

fn run(url: &str, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pdnsmith"));
    for var in ["PDNS_SERVER_ID", "PDNS_PROFILE", "PDNSMITH_CONFIG", "HTTP_PROXY", "http_proxy"] {
        command.env_remove(var);
    }
    command
        .env("XDG_CONFIG_HOME", env!("CARGO_TARGET_TMPDIR"))
        .env("NO_PROXY", "127.0.0.1")
        .env("PDNS_API_URL", url)
        .env("PDNS_API_KEY", "secret")
        .args(args)
        .output()
        .expect("run binary")
}

#[test]
fn lists_zones_with_api_key() {
    let (url, requests) = serve("200 OK", r#"[{"name":"example.org.","kind":"Native"}]"#);
    let out = run(&url, &["zone", "list", "-o", "plain"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("example.org.\tNative"));
    let request = requests.recv().expect("request");
    assert!(request.starts_with("GET /api/v1/servers/localhost/zones "));
    assert!(request.to_ascii_lowercase().contains("x-api-key: secret"));
}

#[test]
fn record_add_sends_extend() {
    let (url, requests) = serve("204 No Content", "");
    let args = ["record", "add", "example.org", "www", "A", "192.0.2.1", "--ttl", "60"];
    let out = run(&url, &args);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let request = requests.recv().expect("request");
    assert!(request.starts_with("PATCH /api/v1/servers/localhost/zones/example.org. "));
    assert!(request.contains(r#""changetype":"EXTEND""#));
    assert!(request.contains(r#""name":"www.example.org.""#));
}

#[test]
fn dry_run_sends_nothing() {
    let (url, requests) = serve("500 Internal Server Error", "");
    let out = run(&url, &["zone", "delete", "example.org", "--dry-run"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("DELETE"));
    assert!(requests.try_recv().is_err());
}

#[test]
fn delete_needs_confirmation() {
    let (url, _requests) = serve("204 No Content", "");
    let out = run(&url, &["zone", "delete", "example.org"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn api_errors_map_to_exit_codes() {
    let (url, _requests) = serve("401 Unauthorized", r#"{"error":"Unauthorized"}"#);
    let out = run(&url, &["server", "show"]);
    assert_eq!(out.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Unauthorized"));
}
