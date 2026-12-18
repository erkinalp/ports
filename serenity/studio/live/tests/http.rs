//! The desktop HTTP client (`cc_live::http`) over a loopback stub server: the request it sends (method, path, Host,
//! Bearer, Content-Type, Content-Length, body), the JSON/status/headers it reads, a chunked body, a non-JSON body, a
//! body past the cap and a closed port.
#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use cc_live::http::{Client, HttpError};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// A stub server answering `responses` in order, one connection each; returns the port and a handle to what it saw.
fn serve(responses: Vec<Vec<u8>>) -> (u16, thread::JoinHandle<Vec<(String, Vec<u8>)>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        let mut seen = Vec::new();
        for resp in responses {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf: Vec<u8> = Vec::new();
            let mut tmp = [0u8; 4096];
            let head_end = loop {
                if let Some(p) = find(&buf, b"\r\n\r\n") {
                    break p;
                }
                let n = s.read(&mut tmp).unwrap();
                assert!(n > 0, "request cut");
                buf.extend_from_slice(&tmp[..n]);
            };
            let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
            let clen: usize = head
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    if k.eq_ignore_ascii_case("content-length") { v.trim().parse().ok() } else { None }
                })
                .unwrap_or(0);
            let mut body = buf[head_end + 4..].to_vec();
            while body.len() < clen {
                let n = s.read(&mut tmp).unwrap();
                assert!(n > 0, "body cut");
                body.extend_from_slice(&tmp[..n]);
            }
            body.truncate(clen);
            seen.push((head, body));
            s.write_all(&resp).unwrap();
            s.flush().unwrap();
        }
        seen
    });
    (port, handle)
}

#[test]
fn the_http_client() {
    let mut responses: Vec<Vec<u8>> = Vec::new();
    let ok = "{\"status\":\"success\",\"data\":{\"plan\":\"crew\"}}";
    responses.push(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{ok}", ok.len()).into_bytes());
    let err = "{\"status\":\"error\",\"code\":\"token_expired\"}";
    responses.push(
        format!(
            "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nRetry-After: 30\r\nContent-Length: {}\r\n\r\n{err}",
            err.len()
        )
        .into_bytes(),
    );
    responses.push(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n".to_vec());
    responses.push(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 4\r\n\r\nboom".to_vec());
    responses.push(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n".to_vec());
    let (port, handle) = serve(responses);
    let c = Client::new("127.0.0.1", port).with_bearer("tok");
    // 1. a GET with the bearer token
    let r = c.get("/api/v1/bids/status").unwrap();
    assert_eq!(r.status, 200);
    assert_eq!(r.header("content-type"), Some("application/json"));
    assert_eq!(r.json(), Some(serde_json::json!({ "status": "success", "data": { "plan": "crew" } })));
    // 2. a POST with a body: the 401 with its Retry-After
    let body = b"{\"status\":\"closed\"}";
    let r = c.post("/api/v1/bids/packages/u1/status", "application/json", body).unwrap();
    assert_eq!(r.status, 401);
    assert_eq!(r.header("retry-after"), Some("30"));
    assert_eq!(r.json().and_then(|j| j.get("code").and_then(|v| v.as_str()).map(str::to_string)), Some("token_expired".to_string()));
    // 3. a chunked body
    let r = c.get("/chunked").unwrap();
    assert_eq!(r.status, 200);
    assert_eq!(r.text(), "hello world");
    assert!(r.json().is_none());
    // 4. a non-JSON body
    let r = c.get("/boom").unwrap();
    assert_eq!(r.status, 500);
    assert_eq!(r.text(), "boom");
    // 5. a declared body past the cap
    let small = Client::new("127.0.0.1", port).with_max_body(10);
    assert!(matches!(small.get("/big"), Err(HttpError::TooBig)));
    let seen = handle.join().unwrap();
    let (h0, _) = &seen[0];
    assert!(h0.starts_with("GET /api/v1/bids/status HTTP/1.1\r\n"), "request line: {h0}");
    assert!(h0.contains(&format!("Host: 127.0.0.1:{port}\r\n")));
    assert!(h0.contains("Connection: close\r\n"));
    assert!(h0.contains("Accept: application/json\r\n"));
    assert!(h0.contains("Authorization: Bearer tok"));
    let (h1, b1) = &seen[1];
    assert!(h1.starts_with("POST /api/v1/bids/packages/u1/status HTTP/1.1\r\n"));
    assert!(h1.contains("Content-Type: application/json\r\n"));
    assert!(h1.contains("Content-Length: 19"));
    assert_eq!(b1.as_slice(), body.as_slice());
    // the server is gone: a closed port is an I/O error
    let gone = Client::new("127.0.0.1", port).with_timeout(Duration::from_millis(300));
    assert!(matches!(gone.get("/api/v1/bids/status"), Err(HttpError::Io(_))));
}
