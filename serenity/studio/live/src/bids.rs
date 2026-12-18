//! `bidsend.js`'s desktop transport — `BidsClient`'s `BidsTransport` over [`crate::http`], the desktop's network stack:
//! one request per call to the website's bid API, the shell's Bearer token, the JSON parsed, the headers kept.
//!
//!   BidsHttp::new(host, port, token) → a transport for `cc_takeoff::bidsend::BidsClient::new(...)`
//!
//! The JS desktop transport is `cadcraftDesktop.cloud.request` (the shell adds the Bearer); here the token is held by the
//! transport and every call is `method path [Content-Type] [Content-Length] body` over `http::Client`. `not_allowed`
//! (the shell refusing the network) is the caller's permission check; every I/O or protocol failure is `Failed` →
//! `BidsError` code `offline`. No TLS here (see [`crate::http`]).

use crate::http::Client;
use cc_takeoff::bidsend::{BidRequest, BidResponse, BidsTransport, CallBody, TransportError};
use std::collections::HashMap;
use std::time::Duration;

/// The bid API's transport on the desktop: an HTTP client for one host and an optional Bearer token.
#[derive(Debug, Clone)]
pub struct BidsHttp {
    pub client: Client,
}

impl BidsHttp {
    /// A transport to `host:port` with the token the shell got from the site (empty = none).
    pub fn new(host: &str, port: u16, token: &str) -> BidsHttp {
        let mut c = Client::new(host, port);
        if !token.is_empty() {
            c = c.with_bearer(token);
        }
        BidsHttp { client: c }
    }
    pub fn with_timeout(mut self, t: Duration) -> BidsHttp {
        self.client = self.client.with_timeout(t);
        self
    }
}

impl BidsTransport for BidsHttp {
    fn call(&self, req: &BidRequest) -> Result<BidResponse, TransportError> {
        let (ct, body): (Option<(&str, &str)>, Option<&[u8]>) = match &req.body {
            None => (None, None),
            Some(CallBody::Text(s)) => (Some(("Content-Type", req.content_type.as_str())), Some(s.as_bytes())),
            Some(CallBody::Bytes(b)) => (Some(("Content-Type", req.content_type.as_str())), Some(b.as_slice())),
        };
        let headers: Vec<(&str, &str)> = ct.into_iter().collect();
        let res = self.client.request(&req.method, &req.path, &headers, body).map_err(|e| TransportError::Failed(e.to_string()))?;
        let mut hs: HashMap<String, String> = HashMap::new();
        for (k, v) in &res.headers {
            hs.insert(k.to_ascii_lowercase(), v.clone());
        }
        Ok(BidResponse { status: res.status, json: res.json(), headers: hs })
    }
}
