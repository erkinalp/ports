//! A small HTTP/1.1 client on std::net for the desktop's website calls (the bid API, BidsClient's transport): GET and
//! POST, a Bearer token, the JSON back. Plain http, no TLS: the relay's https is the web edition's (the desktop's
//! network stack is the WebSocket of [`crate::ws`] and this); a build that needs https wraps the stream.
//!
//! Everything read is bounded: the head (16 KB, 64 header lines), the body (the caller's cap, checked against a declared
//! Content-Length before anything is allocated), one request per connection (Connection: close), a read/write timeout.
//! Desktop only.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// The HTTP head of a response, at most.
pub const MAX_HEAD: usize = 16 * 1024;
const MAX_HEADERS: usize = 64;
/// The body of a response, at most.
pub const MAX_BODY: usize = 32 * 1024 * 1024;

/// What went wrong on an HTTP call.
#[derive(Debug)]
pub enum HttpError {
    Io(std::io::Error),
    /// The peer broke the protocol (bad status line, bad header, a bad chunk, a body past the cap).
    Protocol(&'static str),
    /// A body larger than the cap.
    TooBig,
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HttpError::Io(e) => write!(f, "{e}"),
            HttpError::Protocol(w) => write!(f, "http: {w}"),
            HttpError::TooBig => f.write_str("http: body too big"),
        }
    }
}
impl std::error::Error for HttpError {}
impl From<std::io::Error> for HttpError {
    fn from(e: std::io::Error) -> Self {
        HttpError::Io(e)
    }
}

/// A response: the status, the headers (the first of a name), the body.
#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    /// A header's value (case-insensitive name).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
    /// The body as JSON (None when it is not JSON).
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(&self.body).ok()
    }
    /// The body as UTF-8 text (lossy).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// An HTTP client for one host:port with an optional Bearer token.
#[derive(Debug, Clone)]
pub struct Client {
    pub host: String,
    pub port: u16,
    pub bearer: Option<String>,
    pub timeout: Duration,
    pub max_body: usize,
}

impl Client {
    pub fn new(host: &str, port: u16) -> Client {
        Client { host: host.to_string(), port, bearer: None, timeout: Duration::from_millis(1500), max_body: MAX_BODY }
    }
    /// A client that adds `Authorization: Bearer <token>` to every call.
    pub fn with_bearer(mut self, token: &str) -> Client {
        self.bearer = Some(token.to_string());
        self
    }
    pub fn with_timeout(mut self, t: Duration) -> Client {
        self.timeout = t;
        self
    }
    pub fn with_max_body(mut self, n: usize) -> Client {
        self.max_body = n;
        self
    }

    /// One request on a fresh connection: the method, path (with any query), extra headers, the body.
    pub fn request(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Option<&[u8]>) -> Result<Response, HttpError> {
        let host = &self.host;
        let addr = format!("{host}:{}", self.port).to_socket_addrs()?.next().ok_or(HttpError::Protocol("no address"))?;
        let mut s = TcpStream::connect_timeout(&addr, self.timeout)?;
        s.set_read_timeout(Some(self.timeout))?;
        s.set_write_timeout(Some(self.timeout))?;
        let mut head =
            format!("{method} {path} HTTP/1.1\r\nHost: {host}:{}\r\nConnection: close\r\nAccept: application/json\r\n", self.port);
        if let Some(t) = &self.bearer {
            head.push_str(&format!("Authorization: Bearer {t}\r\n"));
        }
        for (k, v) in headers {
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        if let Some(b) = body {
            head.push_str(&format!("Content-Length: {}\r\n", b.len()));
        }
        head.push_str("\r\n");
        s.write_all(head.as_bytes())?;
        if let Some(b) = body {
            s.write_all(b)?;
        }
        s.flush()?;
        read_response(&mut s, self.max_body)
    }

    /// `GET path`.
    pub fn get(&self, path: &str) -> Result<Response, HttpError> {
        self.request("GET", path, &[], None)
    }
    /// `POST path` with a body and its content type.
    pub fn post(&self, path: &str, content_type: &str, body: &[u8]) -> Result<Response, HttpError> {
        self.request("POST", path, &[("Content-Type", content_type)], Some(body))
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn read_more(s: &mut impl Read, buf: &mut Vec<u8>, max: usize) -> Result<usize, HttpError> {
    if buf.len() >= max {
        return Err(HttpError::TooBig);
    }
    let mut tmp = [0u8; 8192];
    let n = s.read(&mut tmp)?;
    buf.extend_from_slice(&tmp[..n]);
    Ok(n)
}

/// The response's status, headers and body (bounded): Content-Length, chunked, or to the connection's close.
pub fn read_response(s: &mut impl Read, max_body: usize) -> Result<Response, HttpError> {
    let mut buf: Vec<u8> = Vec::new();
    let head_end = loop {
        if let Some(p) = find(&buf, b"\r\n\r\n") {
            break p;
        }
        if buf.len() > MAX_HEAD {
            return Err(HttpError::Protocol("head too big"));
        }
        if read_more(s, &mut buf, MAX_HEAD + 4)? == 0 {
            return Err(HttpError::Protocol("no head"));
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let mut parts = status_line.split(' ');
    let version = parts.next().unwrap_or("");
    if !version.starts_with("HTTP/") {
        return Err(HttpError::Protocol("bad status line"));
    }
    let status: u16 = parts.next().and_then(|x| x.parse().ok()).ok_or(HttpError::Protocol("bad status"))?;
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines {
        if headers.len() >= MAX_HEADERS {
            return Err(HttpError::Protocol("too many headers"));
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let mut rest: Vec<u8> = buf[head_end + 4..].to_vec();
    let get = |name: &str| headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone());
    let chunked = get("transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    let body: Vec<u8> = if chunked {
        let mut out: Vec<u8> = Vec::new();
        loop {
            let line_end = loop {
                if let Some(p) = find(&rest, b"\r\n") {
                    break p;
                }
                if read_more(s, &mut rest, MAX_HEAD)? == 0 {
                    return Err(HttpError::Protocol("chunk cut"));
                }
            };
            let line = String::from_utf8_lossy(&rest[..line_end]).into_owned();
            let hex = line.split(';').next().unwrap_or("").trim();
            let size = usize::from_str_radix(hex, 16).map_err(|_| HttpError::Protocol("bad chunk size"))?;
            rest.drain(..line_end + 2);
            if size == 0 {
                break;
            }
            if out.len() + size > max_body {
                return Err(HttpError::TooBig);
            }
            while rest.len() < size + 2 {
                if read_more(s, &mut rest, max_body + MAX_HEAD)? == 0 {
                    return Err(HttpError::Protocol("chunk cut"));
                }
            }
            out.extend_from_slice(&rest[..size]);
            rest.drain(..size + 2);
        }
        out
    } else if let Some(len) = get("content-length").and_then(|v| v.parse::<usize>().ok()) {
        if len > max_body {
            return Err(HttpError::TooBig);
        }
        while rest.len() < len {
            if read_more(s, &mut rest, max_body + MAX_HEAD)? == 0 {
                return Err(HttpError::Protocol("body cut"));
            }
        }
        rest.truncate(len);
        rest
    } else {
        while rest.len() <= max_body {
            if read_more(s, &mut rest, max_body + 1)? == 0 {
                break;
            }
        }
        if rest.len() > max_body {
            return Err(HttpError::TooBig);
        }
        rest
    };
    Ok(Response { status, headers, body })
}
