//! The desktop bid transport (`cc_live::bids::BidsHttp`) with `cc_takeoff::bidsend::BidsClient` over a loopback stub
//! server: the HTTP request each call makes (method, path, Bearer, Content-Type, body), the data it returns, and the
//! failure codes (token_expired with retry-after, throttled, offline when the port is closed).
#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use cc_live::bids::BidsHttp;
use cc_takeoff::bidsend::BidsClient;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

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

fn json_resp(status: &str, extra: &str, body: &str) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

#[test]
fn the_bids_http_transport() {
    let ok = "{\"status\":\"success\",\"data\":{\"plan\":\"crew\"}}";
    let inv = "{\"status\":\"success\",\"data\":{\"results\":[{\"ok\":true}]}}";
    let expired = "{\"status\":\"error\",\"code\":\"token_expired\",\"errors\":{}}";
    let responses = vec![
        json_resp("200 OK", "", ok),
        json_resp("200 OK", "", inv),
        json_resp("401 Unauthorized", "Retry-After: 30\r\n", expired),
        b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\n\r\n".to_vec(),
    ];
    let (port, handle) = serve(responses);
    let client = BidsClient::new(BidsHttp::new("127.0.0.1", port, "tok"));
    // 1. a GET → the data
    let d = client.status().unwrap();
    assert_eq!(d, serde_json::json!({ "plan": "crew" }));
    // 2. a POST with a JSON body
    let results = client.invite("u1", &serde_json::json!([{ "name": "A", "email": "a@b.c" }])).unwrap();
    assert_eq!(results, serde_json::json!([{ "ok": true }]));
    // 3. the expired token: the code, status, errors and retryAfter
    let e = client.status().unwrap_err();
    assert_eq!((e.code.as_str(), e.status, e.message.as_str()), ("token_expired", 401, "token_expired"));
    assert_eq!(e.retry_after, Some(30.0));
    // 4. a 429 with no body → throttled
    let e = client.status().unwrap_err();
    assert_eq!((e.code.as_str(), e.status), ("throttled", 429));
    let seen = handle.join().unwrap();
    let (h0, _) = &seen[0];
    assert!(h0.starts_with("GET /api/v1/bids/status HTTP/1.1\r\n"), "request line: {h0}");
    assert!(h0.contains("Authorization: Bearer tok"));
    assert!(h0.contains("Accept: application/json"));
    let (h1, b1) = &seen[1];
    assert!(h1.starts_with("POST /api/v1/bids/packages/u1/invite HTTP/1.1\r\n"));
    assert!(h1.contains("Content-Type: application/json"));
    assert_eq!(b1.as_slice(), b"{\"invitees\":[{\"name\":\"A\",\"email\":\"a@b.c\"}]}");
    // the server is gone → the client reports offline (a transport failure)
    let gone = BidsClient::new(BidsHttp::new("127.0.0.1", port, "tok").with_timeout(Duration::from_millis(300)));
    let e = gone.status().unwrap_err();
    assert_eq!((e.code.as_str(), e.status), ("offline", 0));
}
