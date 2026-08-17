use std::io::{Cursor, Read, Write};

use chrono::{SecondsFormat, TimeZone};
use tempfile::tempdir;

use crate::{
    chromium::{
        blocked_page_url, render_managed_extension_policy, write_managed_extension_policy,
        ExtensionBlockReason, FOCUS_EXTENSION_ID,
    },
    chromium_server::{
        read_http_request, render_http_response, request_method_and_target,
        run_blocked_page_server, serve_http_stream,
    },
};

#[test]
fn blocked_page_url_accepts_only_loopback_socket() {
    assert_eq!(
        blocked_page_url("127.0.0.1:47891").unwrap(),
        "http://127.0.0.1:47891"
    );
    let error = blocked_page_url("0.0.0.0:47891").unwrap_err().to_string();
    assert!(error.contains("0.0.0.0:47891"));
    assert!(error.contains("expected loopback IP"));
}

#[test]
fn managed_policy_publishes_local_page_and_redirect_metadata() {
    let blocked_until = chrono::Utc.with_ymd_and_hms(2026, 8, 17, 22, 0, 0).unwrap();
    let reason =
        ExtensionBlockReason::new("YouTube.com", vec!["work".into()], blocked_until).unwrap();
    let policy = render_managed_extension_policy("http://127.0.0.1:47891", &[reason]).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&policy).unwrap();
    let settings = &parsed["3rdparty"]["extensions"][FOCUS_EXTENSION_ID];

    assert_eq!(settings["blockedPageUrl"], "http://127.0.0.1:47891");
    assert_eq!(settings["blockedReasons"][0]["domain"], "youtube.com");
    assert_eq!(
        settings["blockedReasons"][0]["blockedUntil"],
        blocked_until.to_rfc3339_opts(SecondsFormat::Secs, true)
    );
}

#[test]
fn managed_policy_write_is_idempotent() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("managed/focus.json");
    let first = write_managed_extension_policy(&path, "http://127.0.0.1:47891", &[]).unwrap();
    let second = write_managed_extension_policy(&path, "http://127.0.0.1:47891", &[]).unwrap();

    assert!(first.changed);
    assert!(!second.changed);
}

#[test]
fn embedded_server_returns_page_assets_and_security_headers() {
    let response =
        String::from_utf8(render_http_response("GET", "/blocked?domain=youtube.com")).unwrap();

    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.contains("Content-Security-Policy: default-src 'self'"));
    assert!(!response.contains("youtube.com"));
    assert!(response.contains("Site bloqueado · Focus"));
}

#[test]
fn embedded_server_supports_head_and_rejects_writes() {
    let head = String::from_utf8(render_http_response("HEAD", "/assets/style.css")).unwrap();
    let post = String::from_utf8(render_http_response("POST", "/blocked")).unwrap();

    assert!(head.starts_with("HTTP/1.1 200 OK"));
    assert!(!head.contains(":root"));
    assert!(post.starts_with("HTTP/1.1 405 Method Not Allowed"));
}

#[test]
fn request_reader_and_parser_reject_invalid_http_shape() {
    let mut request = Cursor::new(b"GET /blocked HTTP/2\r\n\r\n".to_vec());
    let request = read_http_request(&mut request).unwrap();
    let error = request_method_and_target(&request).unwrap_err().to_string();

    assert!(error.contains("GET /blocked HTTP/2"));
    assert!(error.contains("expected METHOD TARGET HTTP/1.x"));
}

#[test]
fn stream_serving_writes_observable_health_response() {
    let mut stream = MemoryHttpStream::new(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n");

    serve_http_stream(&mut stream).unwrap();

    let response = String::from_utf8(stream.output).unwrap();
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    assert!(response.ends_with("ok\n"));
}

#[test]
fn server_reports_invalid_bind_before_listening() {
    let error = run_blocked_page_server("public-host:0")
        .unwrap_err()
        .to_string();
    assert!(error.contains("public-host:0"));
    assert!(error.contains("expected loopback IP and port"));
}

struct MemoryHttpStream {
    input: Cursor<Vec<u8>>,
    output: Vec<u8>,
}

impl MemoryHttpStream {
    fn new(request: &[u8]) -> Self {
        Self {
            input: Cursor::new(request.to_vec()),
            output: Vec::new(),
        }
    }
}

impl Read for MemoryHttpStream {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.input.read(buffer)
    }
}

impl Write for MemoryHttpStream {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.output.extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
