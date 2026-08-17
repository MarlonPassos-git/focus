use std::{
    io::{ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    time::Duration,
};

use anyhow::{bail, Context, Result};

const MAX_REQUEST_BYTES: usize = 8 * 1024;
const BLOCKED_HTML: &[u8] = include_bytes!("../assets/chromium/blocked-page/index.html");
const BLOCKED_SCRIPT: &[u8] = include_bytes!("../assets/chromium/blocked-page/blocked-page.js");
const MAIN_SCRIPT: &[u8] = include_bytes!("../assets/chromium/blocked-page/main.js");
const BLOCKED_STYLE: &[u8] = include_bytes!("../assets/chromium/blocked-page/style.css");

struct StaticResponse {
    status: &'static str,
    content_type: &'static str,
    body: &'static [u8],
}

/// Serve the embedded Chromium block page on a loopback socket.
///
/// # Example
/// ```no_run
/// # use focus::chromium_server::run_blocked_page_server;
/// run_blocked_page_server("127.0.0.1:47891").unwrap();
/// ```
pub fn run_blocked_page_server(bind: &str) -> Result<()> {
    crate::chromium::blocked_page_url(bind)?;
    let listener = TcpListener::bind(bind).with_context(|| {
        format!("Chromium server cannot bind '{bind}', expected free loopback socket")
    })?;
    for connection in listener.incoming() {
        if let Err(error) = serve_connection(connection) {
            log_connection_error(&error);
        }
    }
    Ok(())
}

fn serve_connection(connection: std::io::Result<TcpStream>) -> Result<()> {
    let mut stream =
        connection.context("Chromium server connection failed, expected TCP stream")?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    serve_http_stream(&mut stream)
}

pub(crate) fn serve_http_stream(stream: &mut (impl Read + Write)) -> Result<()> {
    let request = read_http_request(stream)?;
    let (method, target) = request_method_and_target(&request)?;
    let response = render_http_response(method, target);
    stream.write_all(&response)?;
    stream.flush()?;
    Ok(())
}

pub(crate) fn read_http_request(stream: &mut impl Read) -> Result<String> {
    let mut request = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !request.ends_with(b"\r\n\r\n") {
        let read = stream
            .read(&mut chunk)
            .context("Chromium request read failed, expected HTTP headers")?;
        if read == 0 || request.len() + read > MAX_REQUEST_BYTES {
            bail!("Chromium request size '{}' is invalid, expected complete headers within {MAX_REQUEST_BYTES} bytes", request.len() + read);
        }
        request.extend_from_slice(&chunk[..read]);
    }
    String::from_utf8(request)
        .context("Chromium request bytes are invalid, expected UTF-8 HTTP headers")
}

pub(crate) fn request_method_and_target(request: &str) -> Result<(&str, &str)> {
    let request_line = request.lines().next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let (method, target, version) = (parts.next(), parts.next(), parts.next());
    if parts.next().is_some() || !matches!(version, Some("HTTP/1.0" | "HTTP/1.1")) {
        bail!("Chromium request line '{request_line}' is invalid, expected METHOD TARGET HTTP/1.x");
    }
    match (method, target) {
        (Some(method), Some(target)) => Ok((method, target)),
        _ => bail!(
            "Chromium request line '{request_line}' is invalid, expected METHOD TARGET HTTP/1.x"
        ),
    }
}

pub(crate) fn render_http_response(method: &str, target: &str) -> Vec<u8> {
    let response = route_response(method, target);
    let include_body = method != "HEAD";
    serialize_response(response, include_body)
}

fn route_response(method: &str, target: &str) -> StaticResponse {
    if !matches!(method, "GET" | "HEAD") {
        return response(
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            b"method not allowed\n",
        );
    }
    let path = target.split('?').next().unwrap_or(target);
    static_response(path)
}

fn static_response(path: &str) -> StaticResponse {
    match path {
        "/blocked" => response("200 OK", "text/html; charset=utf-8", BLOCKED_HTML),
        "/assets/blocked-page.js" => {
            response("200 OK", "text/javascript; charset=utf-8", BLOCKED_SCRIPT)
        }
        "/assets/main.js" => response("200 OK", "text/javascript; charset=utf-8", MAIN_SCRIPT),
        "/assets/style.css" => response("200 OK", "text/css; charset=utf-8", BLOCKED_STYLE),
        "/health" => response("200 OK", "text/plain; charset=utf-8", b"ok\n"),
        _ => response("404 Not Found", "text/plain; charset=utf-8", b"not found\n"),
    }
}

fn response(
    status: &'static str,
    content_type: &'static str,
    body: &'static [u8],
) -> StaticResponse {
    StaticResponse {
        status,
        content_type,
        body,
    }
}

fn serialize_response(response: StaticResponse, include_body: bool) -> Vec<u8> {
    let headers = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nContent-Security-Policy: default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        response.status,
        response.content_type,
        response.body.len()
    );
    let mut serialized = headers.into_bytes();
    if include_body {
        serialized.extend_from_slice(response.body);
    }
    serialized
}

fn log_connection_error(error: &anyhow::Error) {
    if error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|io| io.kind() == ErrorKind::TimedOut)
    {
        return;
    }
    eprintln!(
        "{}",
        serde_json::json!({"event": "chromium_server_request_failed", "error": format!("{error:#}")})
    );
}
