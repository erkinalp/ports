//! MarkupCraft's My objects panel and Library client (`myobjects/my-objects.js` mountMyObjects + MyObjectsClient, 0.12
//! PO.3 / 0.14 MW.503), on top of the pure model in `cc_markup::myobj_client` / `cc_markup::myobj_folders`.
//!
//! What is here: the panel state (`MyObjPanel`: token, cards, search, count, empty/loading/private badges, the folder
//! tree with new / rename / move / remove, the Remove confirm, Keep a file's item.json checking, the Use request hook,
//! the kept-on-this-computer indicator), the `MyObjectsClient` over a [`Transport`] trait (list, keep, remove,
//! item_json, preview_text, with the request building from `myobj_client.rs`), the egui dialog, and the `markup.myobjects`
//! commands.
//!
//! What is the browser's and is not faked here: the DOM and CSS (the egui dialog is the native form), drag-and-drop
//! (moving an object or folder is the Move select / the folder commands), the browser sign-in popup and its
//! postMessage token (a token is set with `markup.myobjects token:<ccu_…>`; the panel only shows its state and asks the
//! host), the `KeepStore` IndexedDB copies (the panel shows the kept markers from [`MyObjPanel::set_kept`]; a browser
//! host would fill and persist them), and the browser's canvas rasterization of an SVG preview for MarkupCraft's
//! "Stamp it" Use action (the Rust picture pipeline reads PNG/JPEG only, so the default Use hook says so and hosts can
//! supply their own through `Services::myobjects_use`).
//!
//! Desktop transport: [`HttpTransport`] is a small HTTP/1.1 client on std::net (GET/POST/DELETE, headers, bounded
//! response, Content-Length or chunked). The workspace's newer `cc_live::http` (takeoffcraft .21) is not in this branch;
//! this transport has the same shape and can be swapped for it once merged. Web hosts can install a fetch transport in
//! `Services::myobjects`.

use cc_markup::i18n::{Fill, t};
use cc_markup::js::{or_str, slice16, to_js_string};
use cc_markup::json::stringify;
use cc_markup::myobj_client::{
    API, LIST_ALL_PER, LIST_MAX_PAGES, MAX_ITEM_BYTES, clean_card, clean_list, en_fmt, file_body, item_json_path, keep_body, list_all_more,
    my_items_query, remove_path, size_text, valid_token,
};
use cc_markup::myobj_folders as folders;
use egui::RichText;
use serde_json::{Map, Value, json};

use crate::pdfview::PdfView;
use crate::{ImportedFile, UiApp};

/// The use actions MarkupCraft mounts (`mountMyObjects({ uses: [...] })`): the one "Stamp it".
pub struct UseDef {
    pub id: &'static str,
    pub label_key: &'static str,
    pub title_key: &'static str,
}
pub const USES: &[UseDef] = &[UseDef { id: "stamp", label_key: "myobj.use.stamp", title_key: "myobj.use.stamp.title" }];

/// The host's Use callback: the open PDF, the card, the preview text → the status line or the reason it failed.
pub type UseFn = Box<dyn FnMut(&mut PdfView, &Value, &str) -> Result<String, String>>;

/// `say(key, vars)`: the catalog's word, else the panel's English fallback (`myobj_client::EN`), as mountMyObjects does.
pub fn say(key: &str, vars: &[(&str, Value)]) -> String {
    let fills: Vec<(&str, Fill)> = vars
        .iter()
        .map(|(k, v)| {
            let f = match v {
                Value::Number(n) => Fill::N(n.as_f64().unwrap_or(0.0)),
                Value::String(s) => Fill::S(s.clone()),
                _ => Fill::S(to_js_string(v)),
            };
            (*k, f)
        })
        .collect();
    let r = t(key, &fills);
    if r != key && !r.is_empty() {
        return r;
    }
    let mut m = Map::new();
    for (k, v) in vars {
        m.insert((*k).to_string(), v.clone());
    }
    en_fmt(key, &Value::Object(m))
}

pub fn say0(key: &str) -> String {
    say(key, &[])
}

// ---------------------------------------------------------------------------------------------------------------------
// HTTP transport and client

/// One HTTP request the client makes: the method, the path from the API root (or a same-origin URL path), the headers
/// (name, value) and the body.
#[derive(Clone, Debug, PartialEq)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

/// The status and body of an answer.
#[derive(Clone, Debug, PartialEq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Where `MyObjectsClient` sends its requests: the desktop HTTP client, a web fetch, a test mock.
pub trait Transport {
    fn send(&mut self, req: &HttpRequest) -> Result<HttpResponse, String>;
    /// The origin `preview_text`'s same-origin check compares (`http://host:port`); empty = relative paths only.
    fn origin(&self) -> String {
        String::new()
    }
}

/// A host with no HTTP transport: every call is unreachable.
struct NoTransport;
impl Transport for NoTransport {
    fn send(&mut self, _req: &HttpRequest) -> Result<HttpResponse, String> {
        Err("no transport".into())
    }
}

/// The desktop's HTTP/1.1 client on std::net: one request per connection, a bounded head (16 KB, 64 headers) and body,
/// timeouts, Content-Length or chunked bodies. Plain http (no TLS): the web edition's transport is the browser's.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug)]
pub struct HttpTransport {
    pub host: String,
    pub port: u16,
    pub timeout: std::time::Duration,
    pub max_body: usize,
    pub origin: String,
}

#[cfg(not(target_arch = "wasm32"))]
impl HttpTransport {
    pub const MAX_HEAD: usize = 16 * 1024;
    pub const MAX_BODY: usize = 32 * 1024 * 1024;

    pub fn new(host: &str, port: u16) -> HttpTransport {
        let origin = if port == 80 { format!("http://{host}") } else { format!("http://{host}:{port}") };
        HttpTransport { host: host.to_string(), port, timeout: std::time::Duration::from_millis(1500), max_body: Self::MAX_BODY, origin }
    }

    /// `http://host[:port]` (or any URL under it) → a transport for that host; None for https or anything else.
    pub fn from_base(base: &str) -> Option<HttpTransport> {
        let rest = base.strip_prefix("http://")?;
        let hostport = rest.split(['/', '?', '#']).next().unwrap_or("");
        if hostport.is_empty() {
            return None;
        }
        let (host, port) = match hostport.rsplit_once(':') {
            Some((h, p)) => (h, p.parse::<u16>().ok()?),
            None => (hostport, 80u16),
        };
        if host.is_empty() {
            return None;
        }
        let mut t = HttpTransport::new(host, port);
        t.origin = format!("http://{hostport}");
        Some(t)
    }

    pub fn with_timeout(mut self, t: std::time::Duration) -> HttpTransport {
        self.timeout = t;
        self
    }
    pub fn with_max_body(mut self, n: usize) -> HttpTransport {
        self.max_body = n;
        self
    }

    fn validate(req: &HttpRequest) -> Result<(), String> {
        if req.path.contains(['\r', '\n']) || req.path.chars().any(|c| c == ' ' || c.is_control()) {
            return Err("http: bad path".into());
        }
        if req.method.is_empty() || !req.method.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err("http: bad method".into());
        }
        for (k, v) in &req.headers {
            if k.contains(['\r', '\n', ':']) || v.contains(['\r', '\n']) {
                return Err("http: bad header".into());
            }
        }
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Transport for HttpTransport {
    fn send(&mut self, req: &HttpRequest) -> Result<HttpResponse, String> {
        use std::io::{Read, Write};
        use std::net::{TcpStream, ToSocketAddrs};
        Self::validate(req)?;
        let host_header = if self.port == 80 { self.host.clone() } else { format!("{}:{}", self.host, self.port) };
        let mut head = format!("{} {} HTTP/1.1\r\nHost: {host_header}\r\nConnection: close\r\n", req.method, req.path);
        for (k, v) in &req.headers {
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        if let Some(b) = &req.body {
            head.push_str(&format!("Content-Length: {}\r\n", b.len()));
        }
        head.push_str("\r\n");
        let addrs: Vec<_> = (self.host.as_str(), self.port).to_socket_addrs().map_err(|e| e.to_string())?.collect();
        let addr = addrs.first().copied().ok_or_else(|| "http: no address".to_string())?;
        let mut s = TcpStream::connect_timeout(&addr, self.timeout).map_err(|e| e.to_string())?;
        s.set_read_timeout(Some(self.timeout)).map_err(|e| e.to_string())?;
        s.set_write_timeout(Some(self.timeout)).map_err(|e| e.to_string())?;
        s.write_all(head.as_bytes()).map_err(|e| e.to_string())?;
        if let Some(b) = &req.body {
            s.write_all(b).map_err(|e| e.to_string())?;
        }
        s.flush().map_err(|e| e.to_string())?;
        let cap = self.max_body.saturating_add(Self::MAX_HEAD).saturating_add(64 * 1024);
        let mut raw: Vec<u8> = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = s.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            if raw.len().saturating_add(n) > cap {
                return Err("http: body too big".into());
            }
            raw.extend_from_slice(buf.get(..n).unwrap_or(&[]));
            if let Some(i) = find_bytes(&raw, b"\r\n\r\n") {
                if let Some(rest) = raw.get(i.saturating_add(4)..) {
                    if let Some(cl) = content_length(raw.get(..i).unwrap_or(&[])) {
                        if cl > self.max_body {
                            return Err("http: body too big".into());
                        }
                        if rest.len() >= cl {
                            break;
                        }
                    }
                }
            }
            if raw.len() >= cap {
                return Err("http: body too big".into());
            }
        }
        let head_end = find_bytes(&raw, b"\r\n\r\n").ok_or_else(|| "http: bad answer".to_string())?;
        let head_text = String::from_utf8_lossy(raw.get(..head_end).unwrap_or(&[])).into_owned();
        let rest = raw.get(head_end.saturating_add(4)..).unwrap_or(&[]).to_vec();
        let mut lines = head_text.split("\r\n");
        let status_line = lines.next().unwrap_or("");
        let mut parts = status_line.split_whitespace();
        let version = parts.next().unwrap_or("");
        if !version.starts_with("HTTP/1.") {
            return Err("http: bad status line".into());
        }
        let status: u16 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(|| "http: bad status".to_string())?;
        let mut headers: Vec<(String, String)> = Vec::new();
        for line in lines.take(64) {
            if let Some((k, v)) = line.split_once(':') {
                headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
            }
        }
        let chunked = headers.iter().any(|(k, v)| k == "transfer-encoding" && v.to_ascii_lowercase().contains("chunked"));
        let body = if chunked {
            decode_chunked(&rest, self.max_body)?
        } else if let Some((_, v)) = headers.iter().find(|(k, _)| k == "content-length") {
            let n: usize = v.parse().map_err(|_| "http: bad content-length".to_string())?;
            if n > self.max_body {
                return Err("http: body too big".into());
            }
            rest.get(..n).unwrap_or(&rest).to_vec()
        } else {
            rest
        };
        if body.len() > self.max_body {
            return Err("http: body too big".into());
        }
        Ok(HttpResponse { status, body })
    }

    fn origin(&self) -> String {
        self.origin.clone()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(not(target_arch = "wasm32"))]
fn content_length(head: &[u8]) -> Option<usize> {
    let text = String::from_utf8_lossy(head);
    for line in text.split("\r\n").skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                return v.trim().parse().ok();
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn decode_chunked(data: &[u8], max: usize) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::new();
    let mut p = 0usize;
    loop {
        let rest = data.get(p..).ok_or_else(|| "http: bad chunk".to_string())?;
        let line_end = find_bytes(rest, b"\r\n").ok_or_else(|| "http: bad chunk".to_string())?;
        let line = String::from_utf8_lossy(rest.get(..line_end).unwrap_or(&[]));
        let hex = line.split(';').next().unwrap_or("").trim();
        let n = usize::from_str_radix(hex, 16).map_err(|_| "http: bad chunk".to_string())?;
        p = p.saturating_add(line_end).saturating_add(2);
        if n == 0 {
            break;
        }
        if out.len().saturating_add(n) > max {
            return Err("http: body too big".into());
        }
        let chunk = data.get(p..p.saturating_add(n)).ok_or_else(|| "http: bad chunk".to_string())?;
        out.extend_from_slice(chunk);
        p = p.saturating_add(n).saturating_add(2);
    }
    Ok(out)
}

/// What went wrong in a client call: as MyObjectsClient's thrown Errors (status, closed), kept structured so the panel
/// can say it in the current language.
#[derive(Clone, Debug, PartialEq)]
pub enum ClientError {
    /// fetch threw (no connection / no transport): no status
    Unreachable,
    /// 401: the token was cleared (`onEnd`)
    SignedOut,
    /// 404 on /my-items: the API is closed to this account
    Closed,
    /// an answer with a status: the server's message (message or error, clipped to 300), else the answered status
    Answered { status: u16, message: Option<String> },
    /// `not an object id` / `not an object version`
    Invalid(&'static str),
    /// other client messages (the object file is too big / not valid)
    Other(String),
}

impl ClientError {
    pub fn status(&self) -> Option<u16> {
        match self {
            ClientError::SignedOut => Some(401),
            ClientError::Closed => Some(404),
            ClientError::Answered { status, .. } => Some(*status),
            _ => None,
        }
    }
    pub fn is_closed(&self) -> bool {
        matches!(self, ClientError::Closed)
    }
}

/// The error's words (the panel's English fallback; the panel uses [`client_error_text`] with the catalog).
pub fn client_error_text(e: &ClientError) -> String {
    match e {
        ClientError::Unreachable => say0("myobj.unreachable"),
        ClientError::SignedOut => say0("myobj.signin.ended"),
        ClientError::Closed => say0("myobj.closed"),
        ClientError::Answered { status, message } => match message {
            Some(m) => m.clone(),
            None => say("myobj.answered", &[("status", Value::from(f64::from(*status)))]),
        },
        ClientError::Invalid(k) => (*k).to_string(),
        ClientError::Other(m) => m.clone(),
    }
}

/// `MyObjectsClient` (my-objects.js): the Library requests over a [`Transport`], the token, and the request building
/// from `cc_markup::myobj_client`. The answers are untrusted and cleaned (`clean_list`, `clean_card`, item bounds).
pub struct MyObjectsClient {
    pub token: Option<String>,
    pub transport: Box<dyn Transport>,
    /// the 401 `onEnd` happened: the token was cleared
    pub ended: bool,
    /// the 404 `/my-items` closed answer happened
    pub closed: bool,
}

impl MyObjectsClient {
    pub fn new(token: Option<String>, transport: Box<dyn Transport>) -> MyObjectsClient {
        MyObjectsClient { token, transport, ended: false, closed: false }
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.token.as_deref().unwrap_or("null"))
    }

    /// `call(path, {method, body})`: API + path, the Bearer token, the JSON wrapper, the 401 / 404 rules.
    fn call(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, ClientError> {
        let mut headers: Vec<(String, String)> = Vec::new();
        headers.push(("Accept".into(), "application/json".into()));
        headers.push(("Authorization".into(), self.bearer()));
        if body.is_some() {
            headers.push(("Content-Type".into(), "application/json".into()));
        }
        let body_bytes = body.map(|b| stringify(b).into_bytes());
        let req = HttpRequest { method: method.to_string(), path: format!("{API}{path}"), headers, body: body_bytes };
        let res = self.transport.send(&req).map_err(|_| ClientError::Unreachable)?;
        let json: Option<Value> = serde_json::from_slice(&res.body).ok();
        if res.status == 401 {
            self.token = None;
            self.ended = true;
            return Err(ClientError::SignedOut);
        }
        if res.status == 404 && path.contains("my-items") {
            self.closed = true;
            return Err(ClientError::Closed);
        }
        let is_error = !(200..=299).contains(&res.status)
            || json.is_none()
            || json.as_ref().and_then(|j| j.get("status")).and_then(Value::as_str) == Some("error");
        if is_error {
            let msg = json.as_ref().and_then(|j| {
                if let Some(m) = j.get("message").and_then(Value::as_str) {
                    if !m.is_empty() {
                        return Some(slice16(m, 300));
                    }
                }
                j.get("error").and_then(Value::as_str).map(|s| slice16(s, 300))
            });
            return Err(ClientError::Answered { status: res.status, message: msg });
        }
        Ok(json.and_then(|j| j.get("data").cloned()).filter(|v| !v.is_null()).unwrap_or_else(|| json!({})))
    }

    /// `list({q, page, per})` → `{ items, page, per, total, limit }`.
    pub fn list(&mut self, q: &str, page: f64, per: f64) -> Result<Value, ClientError> {
        let path = my_items_query(q, page, per);
        let d = self.call("GET", &path, None)?;
        Ok(clean_list(&d, per))
    }

    /// `listAll()`: every object, pages of 100, at most page 30 (`list_all_more`).
    pub fn list_all(&mut self) -> Result<Value, ClientError> {
        let mut page = 1.0f64;
        let mut items: Vec<Value> = Vec::new();
        loop {
            let r = self.list("", page, LIST_ALL_PER)?;
            let list = r.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
            let page_items = list.len();
            items.extend(list);
            let total = r.get("total").and_then(Value::as_f64).unwrap_or(0.0);
            let limit = r.get("limit").and_then(Value::as_f64).unwrap_or(0.0);
            if !list_all_more(page, items.len(), page_items, total) || page >= LIST_MAX_PAGES {
                return Ok(json!({ "items": items, "total": total, "limit": limit }));
            }
            page += 1.0;
        }
    }

    /// `file(uuid, folder, tags)`: file an object in a folder ("" = top level).
    pub fn file(&mut self, uuid: &str, folder: &str, tags: &[Value]) -> Result<Value, ClientError> {
        let body = file_body(uuid, folder, tags).map_err(ClientError::Invalid)?;
        self.call("POST", "/my-items", Some(&body))
    }

    /// `keep(item, sourceName)`: keep an item.json on the account.
    pub fn keep(&mut self, item: &Value, source_name: &str) -> Result<Value, ClientError> {
        let body = keep_body(item, source_name);
        self.call("POST", "/my-items", Some(&body))
    }

    /// `remove(uuid)`.
    pub fn remove(&mut self, uuid: &str) -> Result<Value, ClientError> {
        let path = remove_path(uuid).map_err(ClientError::Invalid)?;
        self.call("DELETE", &path, None)
    }

    /// `itemJson(uuid, version)`: the item.json itself (the itemJson fetch rules: text, not a list answer).
    pub fn item_json(&mut self, uuid: &str, version: &Value) -> Result<Value, ClientError> {
        let path = item_json_path(uuid, version).map_err(ClientError::Invalid)?;
        let headers = vec![("Authorization".into(), self.bearer())];
        let req = HttpRequest { method: "GET".into(), path, headers, body: None };
        let res = self.transport.send(&req).map_err(|_| ClientError::Unreachable)?;
        if !(200..=299).contains(&res.status) {
            return Err(ClientError::Answered { status: res.status, message: None });
        }
        let text = String::from_utf8_lossy(&res.body).into_owned();
        if text.encode_utf16().count() > MAX_ITEM_BYTES {
            return Err(ClientError::Other("the object file is larger than 8 MB".into()));
        }
        serde_json::from_str::<Value>(&text).map_err(|_| ClientError::Other("the object file is not valid".into()))
    }

    /// `previewText(url)`: the object's drawing (SVG) or None; same origin only, and the text must hold `<svg`.
    pub fn preview_text(&mut self, url: &str) -> Option<String> {
        if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return None;
        }
        let origin = self.transport.origin();
        let path: String = if url.starts_with('/') && !url.starts_with("//") {
            url.to_string()
        } else if !origin.is_empty() && url.starts_with(origin.as_str()) {
            let rest = url.get(origin.len()..).unwrap_or("");
            if rest.is_empty() {
                "/".to_string()
            } else if rest.starts_with('/') {
                rest.to_string()
            } else {
                return None;
            }
        } else {
            return None;
        };
        let headers = vec![("Authorization".into(), self.bearer())];
        let req = HttpRequest { method: "GET".into(), path, headers, body: None };
        let res = self.transport.send(&req).ok()?;
        if !(200..=299).contains(&res.status) {
            return None;
        }
        let text = String::from_utf8_lossy(&res.body).into_owned();
        if has_svg(&text) { Some(text) } else { None }
    }
}

/// `/<svg[\s>]/`: an `<svg` followed by whitespace or `>`.
fn has_svg(s: &str) -> bool {
    let mut rest = s;
    while let Some(i) = rest.find("<svg") {
        let after = rest.get(i.saturating_add(4)..).unwrap_or("");
        if after.chars().next().is_some_and(|c| c.is_whitespace() || c == '>') {
            return true;
        }
        rest = after;
    }
    false
}

// ---------------------------------------------------------------------------------------------------------------------
// Panel state

/// The folder-name prompt (askName): a new folder inside `parent`, or a folder renamed to a new name.
#[derive(Clone, Debug)]
pub enum AskKind {
    NewFolder { parent: String },
    RenameFolder { path: String },
}

#[derive(Clone, Debug)]
pub struct Ask {
    pub kind: AskKind,
    pub title: String,
    pub initial: String,
    pub name: String,
}

/// A Use action waiting for its host callback (card + use id).
#[derive(Clone, Debug)]
pub struct UseRequest {
    pub id: String,
    pub card: Value,
}

/// The My objects panel state, as mountMyObjects keeps it (the client's in-flight answers excepted: this panel is
/// synchronous over the transport).
#[derive(Clone, Debug)]
pub struct MyObjPanel {
    pub open: bool,
    pub token: Option<String>,
    pub cards: Vec<Value>,
    pub total: f64,
    pub limit: f64,
    pub closed: bool,
    pub offline: bool,
    pub q: String,
    pub loading: bool,
    pub empties: Vec<String>,
    pub collapsed: Vec<String>,
    /// the kept-on-this-computer copies the host reports (IndexedDB's `kept` records and folder paths in the browser)
    pub kept_recs: Vec<Value>,
    pub kept_folders: Vec<String>,
    pub asking: Option<Ask>,
    pub confirm_remove: Option<String>,
    pub message: String,
    pub bad: bool,
    pub pending_use: Option<UseRequest>,
    /// the browser sign-in was asked for by the host hook (the token arrives with `markup.myobjects token:<ccu_…>`)
    pub signin_requested: bool,
    /// the async file picker is open (the files arrive in `Services::picked`)
    pub picking: bool,
    /// an optional desktop API base URL (`http://host:port`), else `Services::myobjects`
    pub base: String,
}

impl Default for MyObjPanel {
    fn default() -> Self {
        MyObjPanel {
            open: false,
            token: None,
            cards: Vec::new(),
            total: 0.0,
            limit: 0.0,
            closed: false,
            offline: false,
            q: String::new(),
            loading: false,
            empties: Vec::new(),
            collapsed: Vec::new(),
            kept_recs: Vec::new(),
            kept_folders: Vec::new(),
            asking: None,
            confirm_remove: None,
            message: String::new(),
            bad: false,
            pending_use: None,
            signin_requested: false,
            picking: false,
            base: String::new(),
        }
    }
}

fn dedup_strings(v: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in v {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

fn clean_str(v: &Value) -> String {
    match folders::clean_path(v) {
        Value::String(s) => s,
        _ => String::new(),
    }
}

fn move_map(f: String, t: String) -> impl Fn(&str) -> String {
    move |p: &str| {
        if folders::within(&Value::from(p), &Value::from(f.clone())) {
            format!("{t}{}", p.strip_prefix(f.as_str()).unwrap_or(""))
        } else {
            p.to_string()
        }
    }
}

fn remove_map(f: String, up: String) -> impl Fn(&str) -> String {
    move |p: &str| {
        if p == f {
            up.clone()
        } else if folders::within(&Value::from(p), &Value::from(f.clone())) {
            let prefix = format!("{f}/");
            let rest = p.strip_prefix(prefix.as_str()).unwrap_or(p);
            folders::join(&Value::from(up.clone()), &Value::from(rest))
        } else {
            p.to_string()
        }
    }
}

impl MyObjPanel {
    fn cards_val(&self) -> Value {
        Value::Array(self.cards.clone())
    }
    fn empties_val(&self) -> Value {
        Value::Array(self.empties.iter().map(|s| Value::from(s.clone())).collect())
    }
    fn set_empties(&mut self, a: Vec<String>) {
        self.empties = dedup_strings(a);
    }
    fn absorb(&mut self, client: &MyObjectsClient) {
        self.token = client.token.clone();
    }

    pub fn signed_in(&self) -> bool {
        self.token.is_some()
    }

    /// `open()`: shows the dialog, clears the last message and lists (the caller refreshes with a client).
    pub fn open(&mut self) {
        self.open = true;
        self.closed = false;
        self.message.clear();
        self.bad = false;
    }
    pub fn close(&mut self) {
        self.open = false;
    }
    /// The sign-out button: forgets the token and the cards (the account is not changed).
    pub fn signout(&mut self) {
        self.token = None;
        self.cards.clear();
    }
    pub fn set_token(&mut self, token: &str) -> bool {
        if valid_token(token) {
            self.token = Some(token.to_string());
            self.signin_requested = false;
            true
        } else {
            false
        }
    }

    pub fn intro_key(&self) -> &'static str {
        if !self.signed_in() {
            "myobj.signin.intro"
        } else if self.closed {
            "myobj.closed"
        } else {
            "myobj.intro"
        }
    }

    /// The count line: `{n} of {limit} objects`, or `{n} objects` when there is no limit / offline.
    pub fn count_text(&self) -> String {
        if !(self.signed_in() && !self.closed && self.total > 0.0) {
            return String::new();
        }
        if self.limit > 0.0 && !self.offline {
            say("myobj.count", &[("n", Value::from(self.total)), ("limit", Value::from(self.limit))])
        } else {
            say("myobj.count.plain", &[("n", Value::from(self.total))])
        }
    }

    /// The cards the list shows: the search hits when `q` is set, else all of them.
    pub fn visible_cards(&self) -> Vec<Value> {
        if self.q.is_empty() {
            return self.cards.clone();
        }
        folders::search(&self.cards_val(), &Value::from(self.q.clone()))
    }

    /// `folderPaths(cards, empties)` as strings.
    pub fn folder_paths(&self) -> Vec<String> {
        folders::folder_paths(&self.cards_val(), &self.empties_val()).into_iter().filter_map(|v| v.as_str().map(str::to_string)).collect()
    }

    /// `loadKept()`/`keptSet()`/`folderKept()`/`keptBytes()` inputs: the kept copies the host reports.
    pub fn set_kept(&mut self, recs: Vec<Value>, folders: Vec<String>) {
        self.kept_recs = recs;
        self.kept_folders = folders;
    }
    pub fn kept_set_has(&self, uuid: &str) -> bool {
        self.kept_recs.iter().any(|r| r.get("uuid").and_then(Value::as_str) == Some(uuid))
    }
    pub fn kept_folder(&self, path: &str) -> bool {
        self.kept_folders.iter().any(|k| folders::within(&Value::from(path), &Value::from(k.clone())))
    }
    pub fn kept_bytes(&self, path: &str) -> f64 {
        self.kept_recs
            .iter()
            .filter(|r| folders::within(&Value::from(r.get("folder").and_then(Value::as_str).unwrap_or("")), &Value::from(path)))
            .map(|r| r.get("bytes").and_then(Value::as_f64).unwrap_or(0.0))
            .sum()
    }

    /// `syncKept(map)`: the kept copies follow renamed / removed folders (the IndexedDB write itself is the browser's).
    pub fn sync_kept(&mut self, map: Option<&dyn Fn(&str) -> String>) {
        if self.kept_folders.is_empty() {
            return;
        }
        let mapped = |p: &str| -> String { map.map_or_else(|| p.to_string(), |f| f(p)) };
        let folders: Vec<String> = dedup_strings(self.kept_folders.iter().map(|k| mapped(k)).collect());
        let mut recs: Vec<Value> = Vec::new();
        for r in &self.kept_recs {
            let uuid = r.get("uuid").and_then(Value::as_str).unwrap_or("");
            let card = self.cards.iter().find(|c| c.get("uuid").and_then(Value::as_str) == Some(uuid));
            let f = match card {
                Some(c) => c.get("folder").and_then(Value::as_str).unwrap_or("").to_string(),
                None => mapped(r.get("folder").and_then(Value::as_str).unwrap_or("")),
            };
            if folders.iter().any(|k| folders::within(&Value::from(f.clone()), &Value::from(k.clone()))) {
                let mut rr = r.clone();
                if let Some(o) = rr.as_object_mut() {
                    o.insert("folder".into(), Value::from(f));
                }
                recs.push(rr);
            }
        }
        self.kept_folders = folders;
        self.kept_recs = recs;
    }

    /// `refresh()`: lists every object (pages of 100), cleaning cards and dropping empty folders that got objects;
    /// a closed answer sets `closed`; no answer falls back to the kept copies when the host has them.
    pub fn refresh(&mut self, client: &mut MyObjectsClient) {
        if !self.signed_in() {
            self.cards.clear();
            self.total = 0.0;
            self.loading = false;
            self.absorb(client);
            return;
        }
        self.loading = true;
        let r = client.list_all();
        self.loading = false;
        match r {
            Ok(r) => {
                let items = r.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
                self.cards = items.iter().map(clean_card).collect();
                self.total = r.get("total").and_then(Value::as_f64).unwrap_or(0.0);
                self.limit = r.get("limit").and_then(Value::as_f64).unwrap_or(0.0);
                self.closed = false;
                self.offline = false;
                let cards = self.cards_val();
                let empties = self.empties_val();
                let se: Vec<String> =
                    folders::still_empty(&cards, &empties).into_iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
                self.set_empties(se);
            }
            Err(e) => {
                self.cards.clear();
                self.total = 0.0;
                self.closed = matches!(e, ClientError::Closed);
                self.offline = false;
                if e.status().is_none() && !e.is_closed() && !self.kept_recs.is_empty() {
                    let recs = self.kept_recs.clone();
                    let mut cards: Vec<Value> = Vec::new();
                    for r in &recs {
                        let mut c = r.get("card").cloned().unwrap_or_else(|| json!({}));
                        if let Some(o) = c.as_object_mut() {
                            o.insert("folder".into(), Value::from(r.get("folder").and_then(Value::as_str).unwrap_or("")));
                            o.insert("offline".into(), Value::Bool(true));
                        }
                        cards.push(c);
                    }
                    self.offline = true;
                    self.total = cards.len() as f64;
                    self.cards = cards;
                    self.message = say0("myobj.keep.offline");
                    self.bad = false;
                    self.absorb(client);
                    return;
                }
                self.message = client_error_text(&e);
                self.bad = !e.is_closed();
            }
        }
        self.absorb(client);
    }

    /// `filing(plan, okText, map)`: send each change with `client.file`, update the cards, the empty folders and the kept
    /// copies; an error of the plan says why.
    fn filing(
        &mut self,
        plan: &Value,
        ok_text: Option<String>,
        map: Option<&dyn Fn(&str) -> String>,
        client: &mut MyObjectsClient,
    ) -> bool {
        if let Some(err) = plan.get("error").and_then(Value::as_str) {
            let key = match err {
                "inside" => "myobj.folder.inside",
                "exists" => "myobj.folder.exists",
                "deep" => "myobj.folder.deep",
                _ => "myobj.folder.bad",
            };
            self.message = say(
                key,
                &[("part", Value::from(f64::from(folders::PART as u32))), ("depth", Value::from(f64::from(folders::DEPTH as u32)))],
            );
            self.bad = true;
            return false;
        }
        let changes = plan.get("changes").and_then(Value::as_array).cloned().unwrap_or_default();
        if !changes.is_empty() {
            self.message = say0("myobj.use.busy");
            self.bad = false;
            for ch in &changes {
                let uuid = ch.get("uuid").and_then(Value::as_str).unwrap_or("").to_string();
                let folder = ch.get("folder").and_then(Value::as_str).unwrap_or("").to_string();
                let Some(idx) = self.cards.iter().position(|c| c.get("uuid").and_then(Value::as_str) == Some(uuid.as_str())) else {
                    continue;
                };
                let tags: Vec<Value> =
                    self.cards.get(idx).and_then(|c| c.get("tags")).and_then(Value::as_array).cloned().unwrap_or_default();
                if let Err(e) = client.file(&uuid, &folder, &tags) {
                    self.message = say("myobj.folder.fail", &[("why", Value::from(client_error_text(&e)))]);
                    self.bad = true;
                    self.absorb(client);
                    self.refresh(client);
                    return false;
                }
                if let Some(o) = self.cards.get_mut(idx).and_then(Value::as_object_mut) {
                    o.insert("folder".into(), Value::from(folder));
                }
            }
        }
        if let Some(em) = plan.get("empties").and_then(Value::as_array) {
            let cards = self.cards_val();
            let empties = Value::Array(em.clone());
            let se: Vec<String> =
                folders::still_empty(&cards, &empties).into_iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
            self.set_empties(se);
        }
        self.sync_kept(map);
        if let Some(t) = ok_text {
            self.message = t;
            self.bad = false;
        }
        self.absorb(client);
        true
    }

    /// `newFolder(parent, name)`: a name checked and an empty folder added (no network).
    pub fn folder_new(&mut self, parent: &str, name: &str) -> bool {
        let n = folders::clean_name(&Value::from(name));
        let Some(ns) = n.as_str().map(str::to_string) else {
            self.message = say("myobj.folder.bad", &[("part", Value::from(f64::from(folders::PART as u32)))]);
            self.bad = true;
            return false;
        };
        let path = folders::join(&Value::from(parent), &Value::from(ns.clone()));
        if folders::clean_path(&Value::from(path.clone())).is_null() {
            self.message = say("myobj.folder.deep", &[("depth", Value::from(f64::from(folders::DEPTH as u32)))]);
            self.bad = true;
            return false;
        }
        if self.folder_paths().iter().any(|p| p == &path) {
            self.message = say0("myobj.folder.exists");
            self.bad = true;
            return false;
        }
        let mut e = self.empties.clone();
        e.push(path);
        self.set_empties(e);
        self.collapsed.retain(|p| p != parent);
        self.message = format!("{} {}", say("myobj.folder.made", &[("name", Value::from(ns))]), say0("myobj.folder.empty.note"));
        self.bad = false;
        true
    }

    /// `renameFolder(path, name)`: re-roots the folder and its objects, sending each object's new folder.
    pub fn folder_rename(&mut self, path: &str, name: &str, client: &mut MyObjectsClient) -> bool {
        let n = folders::clean_name(&Value::from(name));
        let Some(ns) = n.as_str().map(str::to_string) else {
            self.message = say("myobj.folder.bad", &[("part", Value::from(f64::from(folders::PART as u32)))]);
            self.bad = true;
            return false;
        };
        let to = folders::join(&Value::from(folders::parent_of(&Value::from(path))), &Value::from(ns.clone()));
        let plan = folders::plan_move_folder(&self.cards_val(), &Value::from(path), &Value::from(to.clone()), &self.empties_val());
        if plan.get("error").is_some() {
            return self.filing(&plan, None, None, client);
        }
        let f = clean_str(&Value::from(path));
        let t = clean_str(&Value::from(to));
        let map = move_map(f, t);
        let ok = say("myobj.folder.renamed", &[("name", Value::from(ns))]);
        self.filing(&plan, Some(ok), Some(&map), client)
    }

    /// `moveObject(uuid, folder)`: files one object in a folder ("" = top level).
    pub fn move_object(&mut self, uuid: &str, folder: &str, client: &mut MyObjectsClient) -> bool {
        if self.offline {
            return false;
        }
        if !self.cards.iter().any(|c| c.get("uuid").and_then(Value::as_str) == Some(uuid)) {
            return false;
        }
        let f = clean_str(&Value::from(folder));
        let plan = folders::plan_move_object(&self.cards_val(), &Value::from(uuid), &Value::from(folder));
        let ok = if !f.is_empty() { say("myobj.folder.moved", &[("name", Value::from(f))]) } else { say0("myobj.folder.top.moved") };
        let done = self.filing(&plan, Some(ok), None, client);
        let cards = self.cards_val();
        let empties = self.empties_val();
        let se: Vec<String> = folders::still_empty(&cards, &empties).into_iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
        self.set_empties(se);
        done
    }

    /// `dropFolder(from, into)`: a folder dragged into another ("" = top level).
    pub fn folder_drop(&mut self, from: &str, into: &str, client: &mut MyObjectsClient) -> bool {
        let plan = folders::plan_drop_folder(&self.cards_val(), &Value::from(from), &Value::from(into), &self.empties_val());
        if plan.get("error").is_some() {
            return self.filing(&plan, None, None, client);
        }
        let into_clean = clean_str(&Value::from(into));
        let target = folders::join(&Value::from(into_clean), &Value::from(folders::base_name(&Value::from(from))));
        let map = move_map(clean_str(&Value::from(from)), clean_str(&Value::from(target)));
        let name = if into.is_empty() { "-".to_string() } else { into.to_string() };
        let ok = say("myobj.folder.moved", &[("name", Value::from(name))]);
        self.filing(&plan, Some(ok), Some(&map), client)
    }

    /// `removeFolder(path)`: the objects go up to its parent, nothing is deleted.
    pub fn folder_remove(&mut self, path: &str, client: &mut MyObjectsClient) -> bool {
        let plan = folders::plan_remove_folder(&self.cards_val(), &Value::from(path), &self.empties_val());
        if plan.get("error").is_some() {
            return self.filing(&plan, None, None, client);
        }
        let f = clean_str(&Value::from(path));
        let up = folders::parent_of(&Value::from(f.clone()));
        let map = remove_map(f, up);
        let ok = say("myobj.folder.removed", &[("name", Value::from(folders::base_name(&Value::from(path))))]);
        self.filing(&plan, Some(ok), Some(&map), client)
    }

    /// `remove(card)`: DELETE the object from the account, then drop its kept copy.
    pub fn remove_card(&mut self, uuid: &str, client: &mut MyObjectsClient) {
        let Some(idx) = self.cards.iter().position(|c| c.get("uuid").and_then(Value::as_str) == Some(uuid)) else { return };
        let name = self.cards.get(idx).and_then(|c| c.get("name")).map(|v| to_js_string(v)).unwrap_or_default();
        match client.remove(uuid) {
            Ok(_) => {
                self.cards.retain(|c| c.get("uuid").and_then(Value::as_str) != Some(uuid));
                self.total = (self.total - 1.0).max(0.0);
                self.sync_kept(None);
                self.message = say("myobj.removed", &[("name", Value::from(name))]);
                self.bad = false;
            }
            Err(e) => {
                self.message = client_error_text(&e);
                self.bad = true;
            }
        }
        self.absorb(client);
        self.confirm_remove = None;
    }

    /// `keepFiles(files)`: item.json files (format `cadcraft-library-item`) are kept on the account; then refresh.
    pub fn keep_files(&mut self, files: &[ImportedFile], client: &mut MyObjectsClient) -> usize {
        let mut n = 0usize;
        let mut last = String::new();
        for f in files {
            let item: Option<Value> = if f.bytes.len() <= MAX_ITEM_BYTES {
                serde_json::from_slice::<Value>(&f.bytes)
                    .ok()
                    .filter(|j| j.is_object() && j.get("format").and_then(Value::as_str) == Some("cadcraft-library-item"))
            } else {
                None
            };
            let Some(item) = item else {
                self.message = say("myobj.keep.bad", &[("file", Value::from(f.name.clone()))]);
                self.bad = true;
                continue;
            };
            match client.keep(&item, &f.name) {
                Ok(_) => {
                    n += 1;
                    last = or_str(item.get("name"), &f.name);
                }
                Err(e) => {
                    self.message =
                        say("myobj.keep.fail", &[("file", Value::from(f.name.clone())), ("why", Value::from(client_error_text(&e)))]);
                    self.bad = true;
                    if e.status() == Some(401) || e.is_closed() {
                        break;
                    }
                }
            }
        }
        self.absorb(client);
        if n > 0 {
            self.message = if n == 1 {
                say("myobj.kept", &[("name", Value::from(last))])
            } else {
                say("myobj.kept.n", &[("n", Value::from(n as f64))])
            };
            self.bad = false;
        }
        self.refresh(client);
        n
    }

    /// The Remove button: asks for the confirmation (the ask is shown in the card's actions).
    pub fn ask_remove(&mut self, uuid: &str) {
        self.confirm_remove = Some(uuid.to_string());
    }
    pub fn cancel_remove(&mut self) {
        self.confirm_remove = None;
    }

    /// The "New folder" / "+" button: opens the folder-name prompt.
    pub fn ask_new(&mut self, parent: &str) {
        let title = if parent.is_empty() {
            say0("myobj.folder.new")
        } else {
            format!("{} \"{}\"", say0("myobj.folder.new.in"), folders::base_name(&Value::from(parent)))
        };
        self.asking =
            Some(Ask { kind: AskKind::NewFolder { parent: parent.to_string() }, title, initial: String::new(), name: String::new() });
    }
    pub fn ask_rename(&mut self, path: &str) {
        let base = folders::base_name(&Value::from(path));
        self.asking = Some(Ask {
            kind: AskKind::RenameFolder { path: path.to_string() },
            title: format!("{} \"{}\"", say0("myobj.folder.rename"), base),
            initial: base.clone(),
            name: base,
        });
    }
    pub fn ask_cancel(&mut self) {
        self.asking = None;
    }
    /// The prompt's OK: the new folder or the rename; the prompt closes when it worked.
    pub fn ask_ok(&mut self, client: &mut MyObjectsClient) -> bool {
        let Some(ask) = self.asking.clone() else { return false };
        let ok = match &ask.kind {
            AskKind::NewFolder { parent } => self.folder_new(parent, &ask.name),
            AskKind::RenameFolder { path } => self.folder_rename(path, &ask.name, client),
        };
        if ok {
            self.asking = None;
        }
        ok
    }

    /// The Use button: queues a Use action for the host callback (MarkupCraft's "Stamp it").
    pub fn request_use(&mut self, use_id: &str, uuid: &str) -> bool {
        if !USES.iter().any(|u| u.id == use_id) {
            return false;
        }
        let Some(card) = self.cards.iter().find(|c| c.get("uuid").and_then(Value::as_str) == Some(uuid)).cloned() else {
            return false;
        };
        self.pending_use = Some(UseRequest { id: use_id.to_string(), card });
        self.message = say0("myobj.use.busy");
        self.bad = false;
        true
    }
    pub fn take_use(&mut self) -> Option<UseRequest> {
        self.pending_use.take()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The commands and the host hook

fn transport_from_base(base: &str) -> Option<Box<dyn Transport>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        HttpTransport::from_base(base).map(|t| Box::new(t) as Box<dyn Transport>)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = base;
        None
    }
}

/// Run `f` with a `MyObjectsClient` from `Services::myobjects` (else the panel's `base` URL, else unreachable), and put
/// the token changes back into the panel.
fn with_client<R>(app: &mut UiApp, f: impl FnOnce(&mut MyObjPanel, &mut MyObjectsClient) -> R) -> R {
    let token = app.myobj.token.clone();
    let base = app.myobj.base.clone();
    let had = app.services.myobjects.is_some();
    let transport: Box<dyn Transport> = match app.services.myobjects.take() {
        Some(t) => t,
        None => transport_from_base(&base).unwrap_or_else(|| Box::new(NoTransport)),
    };
    let mut client = MyObjectsClient::new(token, transport);
    let r = f(&mut app.myobj, &mut client);
    app.myobj.token = client.token.clone();
    if had {
        app.services.myobjects = Some(client.transport);
    }
    r
}

fn keep_pick(app: &mut UiApp) -> Result<(), String> {
    let picked = {
        let Some(pick) = app.services.pick_files.as_mut() else {
            return Err("markup.myobjects keep: this window cannot open files".into());
        };
        pick("library", true)
    };
    match picked {
        Some(files) => {
            if !files.is_empty() {
                with_client(app, |p, c| {
                    p.keep_files(&files, c);
                });
            }
        }
        None => app.myobj.picking = true,
    }
    Ok(())
}

/// The default Use hook of MarkupCraft's "Stamp it": the preview is an SVG drawing; the Rust picture pipeline reads
/// PNG/JPEG only (the browser draws SVG through its canvas), so this says so. A host can install `Services::myobjects_use`.
fn default_use(_pdf: &mut PdfView, _card: &Value, _preview: &str) -> Result<String, String> {
    Err("This object's preview is an SVG drawing; stamping it needs the browser's SVG canvas, which this build does not have.".into())
}

/// Run the queued Use action: the open sheet is checked, the preview fetched through the client, then the host's Use
/// callback (`Services::myobjects_use`, else the default SVG boundary message).
pub fn run_pending_use(app: &mut UiApp) -> Result<(), String> {
    let Some(req) = app.myobj.take_use() else { return Ok(()) };
    if req.id != "stamp" {
        app.myobj.message = format!("markup.myobjects: unknown use {}", req.id);
        app.myobj.bad = true;
        return Ok(());
    }
    let has_sheet = app.pdf.as_ref().is_some_and(|p| !p.cur.pages.is_empty());
    if !has_sheet {
        app.myobj.message = say0("need.pdf");
        app.myobj.bad = false;
        return Ok(());
    }
    let preview_url = req.card.get("preview_url").and_then(Value::as_str).unwrap_or("").to_string();
    let preview = if preview_url.is_empty() { None } else { with_client(app, |_p, c| c.preview_text(&preview_url)) };
    let Some(preview) = preview else {
        app.myobj.message = say0("myobj.use.nopicture");
        app.myobj.bad = true;
        return Ok(());
    };
    let mut hook = app.services.myobjects_use.take();
    let res = if let Some(h) = hook.as_mut() {
        match app.pdf.as_mut() {
            Some(pdf) => h(pdf, &req.card, &preview),
            None => Ok(String::new()),
        }
    } else {
        match app.pdf.as_mut() {
            Some(pdf) => default_use(pdf, &req.card, &preview),
            None => Ok(String::new()),
        }
    };
    app.services.myobjects_use = hook;
    match res {
        Ok(text) => {
            app.myobj.message = text;
            app.myobj.bad = false;
        }
        Err(e) => {
            app.myobj.message = e;
            app.myobj.bad = true;
        }
    }
    Ok(())
}

/// The `markup.myobjects` commands (`pdfcmd::run`):
/// ```text
/// markup.myobjects[=open|close|refresh|signout|signin|keep|remove-no|search]
/// markup.myobjects=token:ccu_… | search:TEXT | remove:UUID | remove-yes:UUID | move:UUID|FOLDER
/// markup.myobjects=folder:new:PARENT|NAME | folder:rename:PATH|NAME | folder:move:FROM|INTO | folder:remove:PATH
/// markup.myobjects=use:UUID | base:http://host:port
/// ```
pub fn run(app: &mut UiApp, name: &str) -> Result<(), String> {
    match name {
        "" | "open" => {
            app.myobj.open();
            with_client(app, |p, c| p.refresh(c));
        }
        "close" => app.myobj.close(),
        "refresh" => with_client(app, |p, c| p.refresh(c)),
        "signout" => app.myobj.signout(),
        "signin" => app.myobj.signin_requested = true,
        "remove-no" => app.myobj.cancel_remove(),
        "search" => app.myobj.q.clear(),
        "keep" => keep_pick(app)?,
        _ => {
            if let Some(tok) = name.strip_prefix("token:") {
                if !app.myobj.set_token(tok) {
                    return Err("markup.myobjects token: not a library token (ccu_ and 20 to 80 letters/digits)".into());
                }
                app.myobj.message = say0("myobj.signed");
                app.myobj.bad = false;
            } else if let Some(q) = name.strip_prefix("search:") {
                app.myobj.q = q.trim().to_string();
            } else if let Some(uuid) = name.strip_prefix("remove:") {
                if !cc_markup::myobj_client::is_uuid(uuid) {
                    return Err("markup.myobjects remove: UUID expected".into());
                }
                if !app.myobj.cards.iter().any(|c| c.get("uuid").and_then(Value::as_str) == Some(uuid)) {
                    return Err(format!("markup.myobjects remove: no object {uuid}"));
                }
                app.myobj.ask_remove(uuid);
            } else if let Some(uuid) = name.strip_prefix("remove-yes:") {
                if !cc_markup::myobj_client::is_uuid(uuid) {
                    return Err("markup.myobjects remove-yes: UUID expected".into());
                }
                with_client(app, |p, c| p.remove_card(uuid, c));
            } else if let Some(rest) = name.strip_prefix("move:") {
                let (uuid, folder) = rest.split_once('|').ok_or("markup.myobjects move: name = UUID|FOLDER (empty FOLDER = top level)")?;
                if !cc_markup::myobj_client::is_uuid(uuid) {
                    return Err("markup.myobjects move: UUID expected".into());
                }
                with_client(app, |p, c| {
                    p.move_object(uuid, folder, c);
                });
            } else if let Some(rest) = name.strip_prefix("folder:") {
                folder_command(app, rest)?;
            } else if let Some(uuid) = name.strip_prefix("use:") {
                if !cc_markup::myobj_client::is_uuid(uuid) {
                    return Err("markup.myobjects use: UUID expected".into());
                }
                if !app.myobj.request_use("stamp", uuid) {
                    return Err(format!("markup.myobjects use: no object {uuid}"));
                }
                run_pending_use(app)?;
            } else if let Some(base) = name.strip_prefix("base:") {
                app.myobj.base = base.to_string();
            } else {
                return Err(format!(
                    "markup.myobjects: unknown action {name} (open, close, refresh, keep, remove:UUID, remove-yes:UUID, remove-no, search:TEXT, move:UUID|FOLDER, folder:new:PARENT|NAME, folder:rename:PATH|NAME, folder:move:FROM|INTO, folder:remove:PATH, use:UUID, signout, signin, token:TOKEN, base:URL)"
                ));
            }
        }
    }
    Ok(())
}

fn folder_command(app: &mut UiApp, rest: &str) -> Result<(), String> {
    let (kind, arg) = rest.split_once(':').unwrap_or((rest, ""));
    match kind {
        "new" => {
            let (parent, name) = arg.split_once('|').ok_or("markup.myobjects folder:new: name = PARENT|NAME")?;
            app.myobj.folder_new(parent, name);
        }
        "rename" => {
            let (path, name) = arg.split_once('|').ok_or("markup.myobjects folder:rename: name = PATH|NAME")?;
            with_client(app, |p, c| {
                p.folder_rename(path, name, c);
            });
        }
        "move" => {
            let (from, into) = arg.split_once('|').ok_or("markup.myobjects folder:move: name = FROM|INTO")?;
            with_client(app, |p, c| {
                p.folder_drop(from, into, c);
            });
        }
        "remove" => {
            with_client(app, |p, c| {
                p.folder_remove(arg, c);
            });
        }
        other => return Err(format!("markup.myobjects folder: unknown action {other} (new, rename, move, remove)")),
    }
    Ok(())
}

/// web: the files a library picker read for Keep a file; and any Use request a panel button queued.
pub fn sync(app: &mut UiApp) {
    if app.myobj.picking {
        let files = app.services.picked.as_ref().and_then(|p| p.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take());
        if let Some(files) = files {
            app.myobj.picking = false;
            if !files.is_empty() {
                with_client(app, |p, c| {
                    p.keep_files(&files, c);
                });
            }
        }
    }
    if app.myobj.pending_use.is_some() {
        let _ = run_pending_use(app);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The dialog

enum Act {
    AskNew(String),
    AskRename(String),
    AskOk,
    AskCancel,
    ToggleFolder(String),
    RemoveFolder(String),
    FolderMove(String, String),
    MoveObject(String, String),
    RemoveAsk(String),
    RemoveYes(String),
    RemoveNo,
    Use(String, String),
    Keep,
    SignIn,
    SignOut,
}

fn badge(ui: &mut egui::Ui, tok: &crate::theme::Tokens, text: &str) {
    ui.label(RichText::new(format!(" {text} ")).small().color(tok.text_dim));
}

fn card_row(ui: &mut egui::Ui, tok: &crate::theme::Tokens, panel: &MyObjPanel, card: &Value, flat: bool, acts: &mut Vec<Act>) {
    let uuid = card.get("uuid").and_then(Value::as_str).unwrap_or("").to_string();
    let name = card.get("name").and_then(Value::as_str).unwrap_or("");
    let display = if name.is_empty() { "-" } else { name };
    ui.group(|ui| {
        ui.horizontal_wrapped(|ui| {
            // the preview box: the browser shows the same-origin preview.svg in an <img>; this build has no SVG decoder
            ui.allocate_ui_with_layout(egui::vec2(84.0, 56.0), egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                ui.label(RichText::new(say0("myobj.nopreview")).small().color(tok.text_dim));
            });
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(display).strong());
                    badge(ui, tok, &say0("myobj.private"));
                    if panel.kept_set_has(&uuid) {
                        let text = say("myobj.keep.mark", &[("size", Value::from(""))]);
                        ui.label(RichText::new(text.trim()).small().color(tok.text_dim)).on_hover_text(say0("myobj.keep.local.title"));
                    }
                });
                let maker = card.get("maker").and_then(Value::as_str).unwrap_or("");
                let model = card.get("model").and_then(Value::as_str).unwrap_or("");
                let sub: Vec<&str> = [maker, model].into_iter().filter(|s| !s.is_empty()).collect();
                if !sub.is_empty() {
                    ui.label(RichText::new(sub.join(" ")).small().color(tok.text_dim));
                }
                let mut meta: Vec<String> = Vec::new();
                let category = card.get("category").and_then(Value::as_str).unwrap_or("");
                if !category.is_empty() {
                    meta.push(category.to_string());
                }
                let version = card.get("version").map(to_js_string).unwrap_or_default();
                meta.push(say("myobj.version", &[("v", Value::from(version))]));
                let folder = card.get("folder").and_then(Value::as_str).unwrap_or("");
                if flat && !folder.is_empty() {
                    meta.push(say("myobj.in", &[("folder", Value::from(folder))]));
                }
                ui.label(RichText::new(meta.join(" - ")).small().color(tok.text_dim));
            });
        });
        if panel.confirm_remove.as_deref() == Some(uuid.as_str()) {
            ui.horizontal_wrapped(|ui| {
                ui.label(say("myobj.remove.ask", &[("name", Value::from(name))]));
                if ui.add(crate::shell::Btn::primary(say0("myobj.remove.yes"))).clicked() {
                    acts.push(Act::RemoveYes(uuid.clone()));
                }
                if ui.add(crate::shell::Btn::new(say0("myobj.remove.no"))).clicked() {
                    acts.push(Act::RemoveNo);
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                for u in USES {
                    if ui.add(crate::shell::Btn::new(say0(u.label_key))).on_hover_text(say0(u.title_key)).clicked() {
                        acts.push(Act::Use(u.id.to_string(), uuid.clone()));
                    }
                }
                if !panel.offline {
                    let label = say0("myobj.move");
                    egui::ComboBox::from_id_salt(format!("myobj-move-{uuid}")).selected_text(format!("{label}...")).show_ui(ui, |ui| {
                        if ui.selectable_label(false, say0("myobj.folder.top")).clicked() {
                            acts.push(Act::MoveObject(uuid.clone(), String::new()));
                        }
                        for p in panel.folder_paths() {
                            if ui.selectable_label(false, &p).clicked() {
                                acts.push(Act::MoveObject(uuid.clone(), p));
                            }
                        }
                    });
                    if ui.add(crate::shell::Btn::new(say0("myobj.remove"))).clicked() {
                        acts.push(Act::RemoveAsk(uuid.clone()));
                    }
                }
            });
        }
    });
}

fn folder_row(ui: &mut egui::Ui, tok: &crate::theme::Tokens, panel: &MyObjPanel, cards: &Value, node: &Value, acts: &mut Vec<Act>) {
    let path = node.get("path").and_then(Value::as_str).unwrap_or("").to_string();
    let name = node.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let open = !panel.collapsed.contains(&path);
    let count = folders::objects_in(cards, &Value::from(path.clone())).len();
    let kept = panel.kept_folder(&path);
    ui.horizontal_wrapped(|ui| {
        if ui.small_button(if open { "▾" } else { "▸" }).on_hover_text(&path).clicked() {
            acts.push(Act::ToggleFolder(path.clone()));
        }
        ui.label(RichText::new(&name).strong());
        ui.label(RichText::new(say("myobj.folder.n", &[("n", Value::from(count as f64))])).small().color(tok.text_dim));
        if kept {
            let size = size_text(panel.kept_bytes(&path));
            ui.label(RichText::new(say("myobj.keep.mark", &[("size", Value::from(size.clone()))])).small().color(tok.text_dim))
                .on_hover_text(say("myobj.keep.size", &[("size", Value::from(size))]));
        }
        if !panel.offline {
            if ui.small_button("+").on_hover_text(format!("{} \"{name}\"", say0("myobj.folder.new.in"))).clicked() {
                acts.push(Act::AskNew(path.clone()));
            }
            if ui.add(crate::shell::Btn::new(say0("myobj.folder.rename"))).clicked() {
                acts.push(Act::AskRename(path.clone()));
            }
            if ui.add(crate::shell::Btn::new(say0("myobj.folder.remove"))).clicked() {
                acts.push(Act::RemoveFolder(path.clone()));
            }
            // drag-and-drop is the browser's; this select moves the folder into another one (or the top level)
            let label = say0("myobj.move");
            egui::ComboBox::from_id_salt(format!("myobj-fmove-{path}")).selected_text(format!("{label}...")).show_ui(ui, |ui| {
                if ui.selectable_label(false, say0("myobj.folder.top")).clicked() {
                    acts.push(Act::FolderMove(path.clone(), String::new()));
                }
                for p in panel.folder_paths() {
                    if p == path || folders::within(&Value::from(p.clone()), &Value::from(path.clone())) {
                        continue;
                    }
                    if ui.selectable_label(false, &p).clicked() {
                        acts.push(Act::FolderMove(path.clone(), p));
                    }
                }
            });
        }
    });
    if open {
        ui.indent(format!("myobj-folder-{path}"), |ui| {
            if let Some(children) = node.get("children").and_then(Value::as_array) {
                for ch in children {
                    folder_row(ui, tok, panel, cards, ch, acts);
                }
            }
            if let Some(objs) = node.get("objects").and_then(Value::as_array) {
                for c in objs {
                    card_row(ui, tok, panel, c, false, acts);
                }
            }
        });
    }
}

fn render_list(ui: &mut egui::Ui, tok: &crate::theme::Tokens, panel: &MyObjPanel, acts: &mut Vec<Act>) {
    let cards = Value::Array(panel.cards.clone());
    if !panel.q.is_empty() {
        let hits = folders::search(&cards, &Value::from(panel.q.clone()));
        if hits.is_empty() {
            ui.label(RichText::new(say0("myobj.nomatch")).small().color(tok.text_dim));
        } else {
            for c in &hits {
                card_row(ui, tok, panel, c, true, acts);
            }
        }
        return;
    }
    if panel.cards.is_empty() && panel.empties.is_empty() {
        let key = if panel.loading { "myobj.loading" } else { "myobj.empty" };
        ui.label(RichText::new(say0(key)).small().color(tok.text_dim));
        return;
    }
    if !panel.offline {
        ui.label(RichText::new(say0("myobj.folder.top")).strong());
    }
    let empties = if panel.offline { Value::Array(Vec::new()) } else { panel.empties_val() };
    let tree = folders::build_tree(&cards, &empties);
    if let Some(children) = tree.get("children").and_then(Value::as_array) {
        for node in children {
            folder_row(ui, tok, panel, &cards, node, acts);
        }
    }
    if let Some(objs) = tree.get("objects").and_then(Value::as_array) {
        for c in objs {
            card_row(ui, tok, panel, c, false, acts);
        }
    }
}

fn render_panel(ui: &mut egui::Ui, tok: &crate::theme::Tokens, panel: &mut MyObjPanel, acts: &mut Vec<Act>) {
    let on = panel.signed_in() && !panel.closed;
    ui.label(RichText::new(say0(panel.intro_key())).small().color(tok.text_dim));
    if on && !panel.offline && panel.limit > 0.0 && panel.total > 0.0 {
        ui.label(RichText::new(panel.count_text()).small().color(tok.text_dim));
    } else if on && panel.total > 0.0 {
        ui.label(RichText::new(panel.count_text()).small().color(tok.text_dim));
    }
    if on && panel.offline {
        ui.label(RichText::new(format!("{} {}", say0("myobj.keep.offline"), say0("myobj.keep.offline.only"))).small().color(tok.text_dim));
    }
    if on {
        ui.horizontal_wrapped(|ui| {
            let l = ui.label(RichText::new(say0("myobj.search.label")).small());
            ui.add(crate::shell::field(&mut panel.q).hint_text(say0("myobj.search.label")).desired_width(200.0)).labelled_by(l.id);
            if ui.add(crate::shell::Btn::new(say0("myobj.search"))).clicked() {
                panel.q = panel.q.trim().to_string();
            }
            if !panel.offline && ui.add(crate::shell::Btn::new(say0("myobj.folder.new"))).clicked() {
                acts.push(Act::AskNew(String::new()));
            }
        });
    }
    if let Some(a) = panel.asking.as_mut() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&a.title).strong());
            let l = ui.label(RichText::new(say0("myobj.folder.name")).small());
            let resp = ui.add(crate::shell::field(&mut a.name).hint_text(say0("myobj.folder.name")).desired_width(180.0)).labelled_by(l.id);
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add(crate::shell::Btn::primary(say0("myobj.folder.ok"))).clicked() || enter {
                acts.push(Act::AskOk);
            }
            if ui.add(crate::shell::Btn::new(say0("myobj.folder.cancel"))).clicked() {
                acts.push(Act::AskCancel);
            }
        });
    }
    ui.separator();
    egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(400.0).show(ui, |ui| {
        render_list(ui, tok, panel, acts);
    });
    if !panel.message.is_empty() {
        if panel.bad {
            ui.colored_label(ui.visuals().error_fg_color, &panel.message);
        } else {
            ui.label(RichText::new(&panel.message).small().color(tok.text_dim));
        }
    }
    crate::shell::foot(ui, |ui| {
        if on && !panel.offline && ui.add(crate::shell::Btn::new(say0("myobj.keep"))).on_hover_text(say0("myobj.keep.help")).clicked() {
            acts.push(Act::Keep);
        }
        if !panel.signed_in() && ui.add(crate::shell::Btn::primary(say0("myobj.signin"))).clicked() {
            acts.push(Act::SignIn);
        }
        if panel.signed_in() && ui.add(crate::shell::Btn::new(say0("myobj.signout"))).clicked() {
            acts.push(Act::SignOut);
        }
    });
}

fn apply_act(app: &mut UiApp, act: Act) {
    match act {
        Act::AskNew(parent) => app.myobj.ask_new(&parent),
        Act::AskRename(path) => app.myobj.ask_rename(&path),
        Act::AskOk => with_client(app, |p, c| {
            let _ = p.ask_ok(c);
        }),
        Act::AskCancel => app.myobj.ask_cancel(),
        Act::ToggleFolder(path) => match app.myobj.collapsed.iter().position(|p| p == &path) {
            Some(i) => {
                app.myobj.collapsed.remove(i);
            }
            None => app.myobj.collapsed.push(path),
        },
        Act::RemoveFolder(path) => with_client(app, |p, c| {
            p.folder_remove(&path, c);
        }),
        Act::FolderMove(from, into) => with_client(app, |p, c| {
            p.folder_drop(&from, &into, c);
        }),
        Act::MoveObject(uuid, folder) => with_client(app, |p, c| {
            p.move_object(&uuid, &folder, c);
        }),
        Act::RemoveAsk(uuid) => app.myobj.ask_remove(&uuid),
        Act::RemoveYes(uuid) => with_client(app, |p, c| p.remove_card(&uuid, c)),
        Act::RemoveNo => app.myobj.cancel_remove(),
        Act::Use(id, uuid) => {
            app.myobj.request_use(&id, &uuid);
        }
        Act::Keep => {
            if let Err(e) = keep_pick(app) {
                app.myobj.message = e;
                app.myobj.bad = true;
            }
        }
        Act::SignIn => app.myobj.signin_requested = true,
        Act::SignOut => app.myobj.signout(),
    }
}

/// The My objects dialog (mountMyObjects' `<dialog>`), drawn every frame while open; its buttons run the same
/// operations as the commands.
pub fn window(app: &mut UiApp, ctx: &egui::Context) {
    if !app.myobj.open {
        return;
    }
    let tok = app.tokens;
    let mut open = true;
    let mut acts: Vec<Act> = Vec::new();
    crate::shell::Dialog::new(say0("myobj.title"))
        .id(egui::Id::unique("markup_myobjects"))
        .open(&mut open)
        .resizable(true)
        .default_size([640.0, 640.0])
        .show(ctx, |ui| {
            let panel = &mut app.myobj;
            render_panel(ui, &tok, panel, &mut acts);
        });
    if !open {
        app.myobj.open = false;
    }
    for act in acts {
        apply_act(app, act);
    }
    if app.myobj.pending_use.is_some() {
        let _ = run_pending_use(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    const U1: &str = "123e4567-e89b-12d3-a456-426614174000";
    const U2: &str = "123e4567-e89b-12d3-a456-426614174001";
    const U3: &str = "123e4567-e89b-12d3-a456-426614174002";

    fn tok() -> String {
        format!("ccu_{}", "a".repeat(20))
    }
    fn want(s: &str) -> Value {
        serde_json::from_str(s).unwrap_or(Value::Null)
    }
    fn reply(status: u16, body: &str) -> Result<HttpResponse, String> {
        Ok(HttpResponse { status, body: body.as_bytes().to_vec() })
    }
    fn ok(body: &str) -> Result<HttpResponse, String> {
        reply(200, body)
    }

    struct Mock {
        log: Rc<RefCell<Vec<HttpRequest>>>,
        replies: VecDeque<Result<HttpResponse, String>>,
        origin: String,
    }
    impl Mock {
        fn new(replies: Vec<Result<HttpResponse, String>>) -> (Mock, Rc<RefCell<Vec<HttpRequest>>>) {
            let log = Rc::new(RefCell::new(Vec::new()));
            (Mock { log: log.clone(), replies: replies.into(), origin: String::new() }, log)
        }
        fn with_origin(origin: &str, replies: Vec<Result<HttpResponse, String>>) -> (Mock, Rc<RefCell<Vec<HttpRequest>>>) {
            let (mut m, log) = Mock::new(replies);
            m.origin = origin.to_string();
            (m, log)
        }
    }
    impl Transport for Mock {
        fn send(&mut self, req: &HttpRequest) -> Result<HttpResponse, String> {
            self.log.borrow_mut().push(req.clone());
            self.replies.pop_front().unwrap_or_else(|| Err("no reply".into()))
        }
        fn origin(&self) -> String {
            self.origin.clone()
        }
    }

    fn card(uuid: &str, name: &str, folder: &str) -> Value {
        json!({
            "uuid": uuid, "version": 1, "name": name, "maker": "Acme", "model": "S1", "category": "Plumbing",
            "kind": "mesh", "preview_url": "/api/v1/library/preview.svg", "folder": folder, "tags": ["tag"]
        })
    }

    #[test]
    fn the_client_builds_the_js_requests() {
        cc_lang::with(cc_lang::Locale::En, || {
            let token = tok();
            let body = format!(
                r##"{{"status":"ok","data":{{"items":[{{"uuid":"{U1}","name":"Sink"}},null,{{"uuid":"bad"}}],"page":"2","per":"10","total":"1","limit":"100"}}}}"##
            );
            let (tr, log) = Mock::new(vec![ok(&body)]);
            let mut c = MyObjectsClient::new(Some(token.clone()), Box::new(tr));
            let r = c.list("sink", 2.0, 10.0).unwrap_or(Value::Null);
            assert_eq!(
                stringify(&r),
                stringify(&want(&format!(r##"{{"items":[{{"uuid":"{U1}","name":"Sink"}}],"page":2,"per":10,"total":1,"limit":100}}"##)))
            );
            {
                let reqs = log.borrow();
                assert_eq!(reqs.len(), 1);
                let q = reqs.first().unwrap();
                assert_eq!(q.method, "GET");
                assert_eq!(q.path, "/api/v1/library/my-items?q=sink&page=2&per=10");
                assert_eq!(
                    q.headers,
                    vec![("Accept".to_string(), "application/json".to_string()), ("Authorization".to_string(), format!("Bearer {token}"))]
                );
                assert_eq!(q.body, None);
            }

            // listAll pages of 100, stopping when the count is reached
            let r1 = format!(
                r##"{{"status":"ok","data":{{"items":[{{"uuid":"{U1}"}},{{"uuid":"{U2}"}}],"page":1,"per":100,"total":3,"limit":100}}}}"##
            );
            let r2 = format!(r##"{{"status":"ok","data":{{"items":[{{"uuid":"{U3}"}}],"page":2,"per":100,"total":3,"limit":100}}}}"##);
            let (tr, log) = Mock::new(vec![ok(&r1), ok(&r2)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let all = c.list_all().unwrap_or(Value::Null);
            assert_eq!(all.get("items").and_then(Value::as_array).map(Vec::len), Some(3));
            assert_eq!(all.get("total").and_then(Value::as_f64), Some(3.0));
            assert_eq!(all.get("limit").and_then(Value::as_f64), Some(100.0));
            {
                let reqs = log.borrow();
                assert_eq!(reqs.len(), 2);
                assert_eq!(reqs.first().map(|r| r.path.as_str()), Some("/api/v1/library/my-items?page=1&per=100"));
                assert_eq!(reqs.get(1).map(|r| r.path.as_str()), Some("/api/v1/library/my-items?page=2&per=100"));
            }

            // keep / file / remove
            let (tr, log) = Mock::new(vec![
                ok(r#"{"status":"ok","data":{"ok":1}}"#),
                ok(r#"{"status":"ok","data":{"ok":2}}"#),
                ok(r#"{"status":"ok","data":{"ok":3}}"#),
            ]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let item = want(r#"{"format":"cadcraft-library-item","name":"Sink"}"#);
            assert!(c.keep(&item, "sink.json").is_ok());
            assert!(c.file(U1, "Kitchen/Sinks", &[Value::from("t")]).is_ok());
            assert!(c.remove(U1).is_ok());
            assert_eq!(c.file("bad", "", &[]), Err(ClientError::Invalid("not an object id")));
            assert_eq!(c.remove("bad"), Err(ClientError::Invalid("not an object id")));
            {
                let reqs = log.borrow();
                assert_eq!(reqs.len(), 3);
                assert_eq!(reqs.first().map(|r| (r.method.as_str(), r.path.as_str())), Some(("POST", "/api/v1/library/my-items")));
                assert_eq!(
                    reqs.first().and_then(|r| r.headers.iter().find(|(k, _)| k == "Content-Type").map(|(_, v)| v.as_str())),
                    Some("application/json")
                );
                let bay = reqs.first().and_then(|r| r.body.as_deref()).and_then(|b| serde_json::from_slice::<Value>(b).ok());
                assert_eq!(stringify(&bay.unwrap_or(Value::Null)), stringify(&keep_body(&item, "sink.json")));
                let bay2 = reqs.get(1).and_then(|r| r.body.as_deref()).and_then(|b| serde_json::from_slice::<Value>(b).ok());
                assert_eq!(
                    stringify(&bay2.unwrap_or(Value::Null)),
                    stringify(&file_body(U1, "Kitchen/Sinks", &[Value::from("t")]).unwrap_or(Value::Null))
                );
                assert_eq!(reqs.get(2).map(|r| r.method.as_str()), Some("DELETE"));
                assert_eq!(reqs.get(2).map(|r| r.path.as_str()), Some(format!("/api/v1/library/my-items?uuid={U1}").as_str()));
            }
        });
    }

    #[test]
    fn the_item_file_and_preview() {
        cc_lang::with(cc_lang::Locale::En, || {
            let token = tok();
            let item = r#"{"format":"cadcraft-library-item","name":"Sink"}"#;
            let (tr, log) = Mock::new(vec![ok(item), reply(403, "no"), ok("not json"), ok("<svg xmlns=\"...\">")]);
            let mut c = MyObjectsClient::new(Some(token.clone()), Box::new(tr));
            assert_eq!(stringify(&c.item_json(U1, &Value::from("2")).unwrap_or(Value::Null)), stringify(&want(item)));
            {
                let reqs = log.borrow();
                let q = reqs.first().unwrap();
                assert_eq!(q.method, "GET");
                assert_eq!(q.path, format!("/api/v1/library/items/{U1}/2/item.json?dynamic=1"));
                assert_eq!(q.headers, vec![("Authorization".to_string(), format!("Bearer {token}"))]);
            }
            let n = log.borrow().len();
            assert_eq!(c.item_json(U1, &Value::from("0")), Err(ClientError::Invalid("not an object version")));
            assert_eq!(log.borrow().len(), n);
            assert_eq!(c.item_json(U1, &Value::from("1")), Err(ClientError::Answered { status: 403, message: None }));
            assert_eq!(c.item_json(U1, &Value::from("1")), Err(ClientError::Other("the object file is not valid".into())));
            assert_eq!(c.preview_text("http://evil.example/a.svg"), None);
            assert_eq!(c.preview_text("javascript:alert(1)"), None);
            assert_eq!(c.preview_text("/api/v1/library/p.svg").as_deref(), Some("<svg xmlns=\"...\">"));
            assert_eq!(log.borrow().len(), 4);
            assert_eq!(log.borrow().last().map(|r| r.path.as_str()), Some("/api/v1/library/p.svg"));
        });
    }

    #[test]
    fn the_preview_same_origin_and_svg_test() {
        cc_lang::with(cc_lang::Locale::En, || {
            let svg = "<svg viewBox=\"0 0 1 1\">";
            let html = "<html><svgfoo></html>";
            let (tr, log) = Mock::with_origin("http://127.0.0.1:8080", vec![ok(svg), ok(html), ok(svg), ok(svg)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            assert_eq!(c.preview_text("http://127.0.0.1:8080/a.svg").as_deref(), Some(svg));
            assert_eq!(c.preview_text("/b.svg"), None);
            assert_eq!(c.preview_text("http://127.0.0.1:9999/c.svg"), None);
            assert_eq!(c.preview_text("http://127.0.0.1:8080"), Some(svg.to_string()));
            let reqs = log.borrow();
            assert_eq!(reqs.len(), 3);
            assert_eq!(reqs.first().map(|r| r.path.as_str()), Some("/a.svg"));
            assert_eq!(reqs.get(1).map(|r| r.path.as_str()), Some("/b.svg"));
            assert_eq!(reqs.get(2).map(|r| r.path.as_str()), Some("/"));
            assert_eq!(reqs.first().map(|r| r.headers.len()), Some(1));
            assert_eq!(reqs.first().and_then(|r| r.headers.first().map(|(k, _)| k.as_str())), Some("Authorization"));
        });
    }

    #[test]
    fn the_client_error_rules() {
        cc_lang::with(cc_lang::Locale::En, || {
            let (tr, _) = Mock::new(vec![reply(401, "{}")]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            assert_eq!(c.list("", 1.0, 48.0), Err(ClientError::SignedOut));
            assert!(c.token.is_none() && c.ended);

            let (tr, _) = Mock::new(vec![reply(404, "{}")]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            assert_eq!(c.list("", 1.0, 48.0), Err(ClientError::Closed));
            assert!(c.closed);

            let long = "m".repeat(310);
            let body = format!(r#"{{"status":"error","message":"{long}"}}"#);
            let (tr, _) = Mock::new(vec![reply(500, &body)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            assert_eq!(c.list("", 1.0, 48.0), Err(ClientError::Answered { status: 500, message: Some("m".repeat(300)) }));

            let (tr, _) = Mock::new(vec![reply(500, r#"{"error":"bad thing"}"#)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            assert_eq!(c.list("", 1.0, 48.0), Err(ClientError::Answered { status: 500, message: Some("bad thing".into()) }));

            let (tr, _) = Mock::new(vec![reply(500, "oops")]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            assert_eq!(c.list("", 1.0, 48.0), Err(ClientError::Answered { status: 500, message: None }));

            let (tr, _) = Mock::new(vec![ok("oops")]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            assert_eq!(c.list("", 1.0, 48.0), Err(ClientError::Answered { status: 200, message: None }));

            let (tr, _) = Mock::new(vec![ok(r#"{"status":"error","message":"no"}"#)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            assert_eq!(c.list("", 1.0, 48.0), Err(ClientError::Answered { status: 200, message: Some("no".into()) }));

            let (tr, _) = Mock::new(vec![ok(r#"{"status":"ok","data":null}"#)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            assert_eq!(
                stringify(&c.list("", 1.0, 48.0).unwrap_or(Value::Null)),
                stringify(&want(r#"{"items":[],"page":1,"per":48,"total":0,"limit":0}"#))
            );

            let (tr, _) = Mock::new(vec![Err("offline".into())]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            assert_eq!(c.list("", 1.0, 48.0), Err(ClientError::Unreachable));
            assert_eq!(c.preview_text("/p.svg"), None);
        });
    }

    #[test]
    fn the_panel_refresh_and_the_kept_fallback() {
        cc_lang::with(cc_lang::Locale::En, || {
            let token = tok();
            let list = format!(
                r##"{{"status":"ok","data":{{"items":[{{"uuid":"{U1}","version":"2","name":"Sink","folder":"Kitchen / Sinks","tags":["a"]}}],"page":1,"per":100,"total":1,"limit":100}}}}"##
            );
            let (tr, _) = Mock::new(vec![ok(&list)]);
            let mut c = MyObjectsClient::new(Some(token.clone()), Box::new(tr));
            let mut p =
                MyObjPanel { token: Some(token), empties: vec!["Kitchen/Empty".into(), "Kitchen/Sinks".into()], ..Default::default() };
            p.message = "old".into();
            p.refresh(&mut c);
            assert_eq!(p.cards.len(), 1);
            let first = p.cards.first().cloned().unwrap_or(Value::Null);
            assert_eq!(first.get("folder").and_then(Value::as_str), Some("Kitchen/Sinks"));
            assert_eq!(first.get("version").and_then(Value::as_f64), Some(2.0));
            assert_eq!(p.total, 1.0);
            assert_eq!(p.limit, 100.0);
            assert!(!p.closed && !p.offline && !p.loading);
            assert_eq!(p.empties, vec!["Kitchen/Empty".to_string()]);
            assert_eq!(p.message, "old");
            assert_eq!(p.count_text(), "1 of 100 objects");

            // no answer with kept copies → offline cards
            let (tr, _) = Mock::new(vec![Err("offline".into())]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel { token: Some(tok()), ..Default::default() };
            p.set_kept(
            vec![json!({"uuid": U1, "version": 1, "card": {"uuid": U1, "name": "Sink", "version": 1, "folder": "", "tags": []}, "folder": "Kitchen", "text": "x", "bytes": 10})],
            vec!["Kitchen".into()],
        );
            assert!(p.kept_set_has(U1));
            assert!(p.kept_folder("Kitchen/Sinks"));
            assert_eq!(p.kept_bytes("Kitchen"), 10.0);
            assert_eq!(p.kept_bytes("Bath"), 0.0);
            p.refresh(&mut c);
            assert!(p.offline);
            assert_eq!(p.cards.len(), 1);
            let kept_card = p.cards.first().cloned().unwrap_or(Value::Null);
            assert_eq!(kept_card.get("offline"), Some(&Value::Bool(true)));
            assert_eq!(kept_card.get("folder").and_then(Value::as_str), Some("Kitchen"));
            assert_eq!(p.total, 1.0);
            assert_eq!(p.message, say0("myobj.keep.offline"));
            assert!(!p.bad);

            // no answer without kept copies → unreachable
            let (tr, _) = Mock::new(vec![Err("offline".into())]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel { token: Some(tok()), ..Default::default() };
            p.refresh(&mut c);
            assert!(p.cards.is_empty());
            assert_eq!(p.message, "The library could not be reached.");
            assert!(p.bad && !p.offline && !p.closed);

            // 404 /my-items: closed, said without the error colour
            let (tr, _) = Mock::new(vec![reply(404, "{}")]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel { token: Some(tok()), ..Default::default() };
            p.refresh(&mut c);
            assert!(p.closed);
            assert_eq!(p.message, "My objects is not open to your account yet.");
            assert!(!p.bad);

            // 401: token cleared, said as ended
            let (tr, _) = Mock::new(vec![reply(401, "{}")]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel { token: Some(tok()), ..Default::default() };
            p.refresh(&mut c);
            assert!(p.token.is_none());
            assert_eq!(p.message, "The library sign-in ended. Sign in again.");
            assert!(p.bad);
            assert!(c.ended);

            // no token: no request, cards and total cleared
            let (tr, log) = Mock::new(Vec::new());
            let mut c = MyObjectsClient::new(None, Box::new(tr));
            let mut p = MyObjPanel { cards: vec![card(U1, "Sink", "")], total: 1.0, ..Default::default() };
            p.refresh(&mut c);
            assert!(p.cards.is_empty());
            assert_eq!(p.total, 0.0);
            assert!(log.borrow().is_empty());
        });
    }

    #[test]
    fn the_folders_new_rename_move_remove() {
        cc_lang::with(cc_lang::Locale::En, || {
            // new folder (no network)
            let mut p = MyObjPanel::default();
            assert!(p.folder_new("", " New  Folder "));
            assert_eq!(p.empties, vec!["New Folder".to_string()]);
            assert_eq!(
                p.message,
                "Made the folder \"New Folder\". An empty folder is kept on this computer only until it holds an object."
            );
            assert!(!p.bad);
            assert!(!p.folder_new("", "New Folder"));
            assert_eq!(p.message, "A folder with that name is already there.");
            assert!(p.bad);
            assert!(!p.folder_new("", "a/b"));
            assert_eq!(p.message, "A folder name is 1 to 40 characters, with no \"/\".");
            assert!(!p.folder_new("a/b/c/d", "e"));
            assert_eq!(p.message, "Folders go 4 levels deep at most.");
            p.collapsed = vec!["Kitchen".into()];
            assert!(p.folder_new("Kitchen", "Sinks"));
            assert!(p.collapsed.is_empty());
            assert!(p.empties.contains(&"Kitchen/Sinks".to_string()));
            p.ask_new("Kitchen");
            let ask = p.asking.clone().unwrap();
            assert_eq!(ask.title, "New folder inside \"Kitchen\"");
            p.ask_cancel();
            assert!(p.asking.is_none());

            // rename sends each object's new folder
            let (tr, log) = Mock::new(vec![ok(r#"{"status":"ok","data":{}}"#), ok(r#"{"status":"ok","data":{}}"#)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel {
                token: Some(tok()),
                cards: vec![card(U1, "Sink", "Kitchen/Sinks"), card(U2, "Tap", "Kitchen")],
                empties: vec!["Kitchen/Sinks".into(), "Kitchen".into()],
                ..Default::default()
            };
            assert!(p.folder_rename("Kitchen", "Pantry", &mut c));
            assert_eq!(p.cards.first().and_then(|c| c.get("folder")).and_then(Value::as_str), Some("Pantry/Sinks"));
            assert_eq!(p.cards.get(1).and_then(|c| c.get("folder")).and_then(Value::as_str), Some("Pantry"));
            assert!(p.empties.is_empty());
            assert_eq!(p.message, "Renamed to \"Pantry\".");
            assert!(!p.bad);
            {
                let reqs = log.borrow();
                assert_eq!(reqs.len(), 2);
                assert_eq!(reqs.first().map(|r| r.method.as_str()), Some("POST"));
                assert_eq!(reqs.first().map(|r| r.path.as_str()), Some("/api/v1/library/my-items"));
                let b0 = reqs
                    .first()
                    .and_then(|r| r.body.as_deref())
                    .and_then(|b| serde_json::from_slice::<Value>(b).ok())
                    .unwrap_or(Value::Null);
                assert_eq!(b0.get("action").and_then(Value::as_str), Some("file"));
                assert_eq!(b0.get("uuid").and_then(Value::as_str), Some(U1));
                assert_eq!(b0.get("folder").and_then(Value::as_str), Some("Pantry/Sinks"));
                assert_eq!(b0.get("tags"), Some(&json!(["tag"])));
            }
            // a folder cannot go inside itself (no request)
            let (tr, log) = Mock::new(Vec::new());
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel { token: Some(tok()), cards: vec![card(U1, "Sink", "Kitchen/Sinks")], ..Default::default() };
            assert!(!p.folder_drop("Kitchen", "Kitchen/Sub", &mut c));
            assert_eq!(p.message, "A folder cannot go inside itself.");
            assert!(p.bad);
            assert!(log.borrow().is_empty());

            // move folder into another
            let (tr, log) = Mock::new(vec![ok(r#"{"status":"ok","data":{}}"#)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel {
                token: Some(tok()),
                cards: vec![card(U1, "Sink", "Kitchen/Sinks")],
                empties: vec!["Kitchen/Sinks".into(), "Bath".into()],
                ..Default::default()
            };
            assert!(p.folder_drop("Kitchen/Sinks", "Bath", &mut c));
            assert_eq!(p.cards.first().and_then(|c| c.get("folder")).and_then(Value::as_str), Some("Bath/Sinks"));
            assert_eq!(p.message, "Moved to \"Bath\".");
            assert_eq!(log.borrow().len(), 1);
            let b = log
                .borrow()
                .first()
                .and_then(|r| r.body.as_deref())
                .and_then(|b| serde_json::from_slice::<Value>(b).ok())
                .unwrap_or(Value::Null);
            assert_eq!(b.get("folder").and_then(Value::as_str), Some("Bath/Sinks"));

            // remove folder: objects go up one level
            let (tr, log) = Mock::new(vec![ok(r#"{"status":"ok","data":{}}"#)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel {
                token: Some(tok()),
                cards: vec![card(U1, "Sink", "Kitchen/Sinks")],
                empties: vec!["Kitchen/Sinks".into(), "Kitchen".into(), "Attic".into()],
                ..Default::default()
            };
            assert!(p.folder_remove("Kitchen/Sinks", &mut c));
            assert_eq!(p.cards.first().and_then(|c| c.get("folder")).and_then(Value::as_str), Some("Kitchen"));
            assert_eq!(p.empties, vec!["Attic".to_string()]);
            assert_eq!(p.message, "Removed the folder \"Sinks\": its objects are one level up, none deleted.");
            let b = log
                .borrow()
                .first()
                .and_then(|r| r.body.as_deref())
                .and_then(|b| serde_json::from_slice::<Value>(b).ok())
                .unwrap_or(Value::Null);
            assert_eq!(b.get("folder").and_then(Value::as_str), Some("Kitchen"));

            // move object: to a folder, to the top, and a bad folder
            let (tr, log) = Mock::new(vec![ok(r#"{"status":"ok","data":{}}"#), ok(r#"{"status":"ok","data":{}}"#)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel { token: Some(tok()), cards: vec![card(U1, "Sink", "")], ..Default::default() };
            assert!(p.move_object(U1, "Kitchen", &mut c));
            assert_eq!(p.cards.first().and_then(|c| c.get("folder")).and_then(Value::as_str), Some("Kitchen"));
            assert_eq!(p.message, "Moved to \"Kitchen\".");
            assert!(p.move_object(U1, "", &mut c));
            assert_eq!(p.cards.first().and_then(|c| c.get("folder")).and_then(Value::as_str), Some(""));
            assert_eq!(p.message, "Moved to the top level.");
            assert_eq!(log.borrow().len(), 2);
            let (tr, log) = Mock::new(Vec::new());
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel { token: Some(tok()), cards: vec![card(U1, "Sink", "")], ..Default::default() };
            assert!(!p.move_object(U1, "a/b/c/d/e", &mut c));
            assert_eq!(p.message, "A folder name is 1 to 40 characters, with no \"/\".");
            assert!(p.bad);
            assert!(log.borrow().is_empty());

            // ask rename (OK runs the rename through the client)
            let (tr, _) = Mock::new(vec![ok(r#"{"status":"ok","data":{}}"#)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel { token: Some(tok()), cards: vec![card(U1, "Sink", "Kitchen/Sinks")], ..Default::default() };
            p.ask_rename("Kitchen/Sinks");
            let ask = p.asking.clone().unwrap();
            assert_eq!(ask.title, "Rename \"Sinks\"");
            assert_eq!(ask.name, "Sinks");
            assert!(p.ask_ok(&mut c));
            assert!(p.asking.is_none());
            assert_eq!(p.cards.first().and_then(|c| c.get("folder")).and_then(Value::as_str), Some("Kitchen/Sinks"));
        });
    }

    #[test]
    fn the_remove_confirm_keep_files_and_use() {
        cc_lang::with(cc_lang::Locale::En, || {
            let (tr, log) = Mock::new(vec![ok(r#"{"status":"ok","data":{}}"#)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p =
                MyObjPanel { token: Some(tok()), cards: vec![card(U1, "Sink", ""), card(U2, "Tap", "")], total: 2.0, ..Default::default() };
            p.ask_remove(U1);
            assert_eq!(p.confirm_remove.as_deref(), Some(U1));
            p.cancel_remove();
            assert!(p.confirm_remove.is_none());
            p.ask_remove(U1);
            p.remove_card(U1, &mut c);
            assert_eq!(p.cards.len(), 1);
            assert_eq!(p.total, 1.0);
            assert_eq!(p.message, "Removed \"Sink\" from My objects.");
            assert!(!p.bad);
            assert!(p.confirm_remove.is_none());
            {
                let reqs = log.borrow();
                assert_eq!(reqs.len(), 1);
                assert_eq!(reqs.first().map(|r| r.method.as_str()), Some("DELETE"));
                assert_eq!(reqs.first().map(|r| r.path.as_str()), Some(format!("/api/v1/library/my-items?uuid={U1}").as_str()));
            }

            // keep files: a good item.json is kept (source_name truncated), a bad one is refused before any request
            let good = r#"{"format":"cadcraft-library-item","name":"Sink"}"#.as_bytes().to_vec();
            let bad = b"not json".to_vec();
            let (tr, log) = Mock::new(vec![
                ok(r#"{"status":"ok","data":{"ok":1}}"#),
                ok(r#"{"status":"ok","data":{"items":[],"page":1,"per":100,"total":0,"limit":100}}"#),
            ]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel { token: Some(tok()), ..Default::default() };
            let files = vec![
                ImportedFile { name: "sink.json".into(), bytes: good, dir: None },
                ImportedFile { name: "notes.json".into(), bytes: bad, dir: None },
            ];
            let n = p.keep_files(&files, &mut c);
            assert_eq!(n, 1);
            assert_eq!(p.message, "Kept \"Sink\" in My objects.");
            assert!(!p.bad);
            {
                let reqs = log.borrow();
                assert_eq!(reqs.len(), 2);
                let b = reqs
                    .first()
                    .and_then(|r| r.body.as_deref())
                    .and_then(|b| serde_json::from_slice::<Value>(b).ok())
                    .unwrap_or(Value::Null);
                assert_eq!(b.get("source_name").and_then(Value::as_str), Some("sink.json"));
                assert_eq!(b.get("item").and_then(|i| i.get("format")).and_then(Value::as_str), Some("cadcraft-library-item"));
                assert_eq!(reqs.get(1).map(|r| r.path.as_str()), Some("/api/v1/library/my-items?page=1&per=100"));
            }
            // only a bad file: the message is its name, still refreshes
            let (tr, _) = Mock::new(vec![ok(r#"{"status":"ok","data":{"items":[],"page":1,"per":100,"total":0,"limit":100}}"#)]);
            let mut c = MyObjectsClient::new(Some(tok()), Box::new(tr));
            let mut p = MyObjPanel { token: Some(tok()), ..Default::default() };
            let n = p.keep_files(&[ImportedFile { name: "notes.json".into(), bytes: b"not json".to_vec(), dir: None }], &mut c);
            assert_eq!(n, 0);
            assert_eq!(p.message, "notes.json is not an object file this panel keeps.");
            assert!(p.bad);

            // Use request hook
            let mut p = MyObjPanel { cards: vec![card(U1, "Sink", "")], ..Default::default() };
            assert!(p.request_use("stamp", U1));
            let req = p.take_use().unwrap();
            assert_eq!(req.id, "stamp");
            assert_eq!(req.card.get("uuid").and_then(Value::as_str), Some(U1));
            assert_eq!(p.message, "Working...");
            assert!(!p.request_use("nope", U1));
            assert!(!p.request_use("stamp", "bad"));
        });
    }

    #[test]
    fn the_kept_sync_search_and_catalog() {
        cc_lang::with(cc_lang::Locale::En, || {
            let mut p = MyObjPanel {
                cards: vec![card(U1, "Sink", "Kitchen"), card(U2, "Tap", "Bath")],
                kept_recs: vec![json!({"uuid": "u1", "folder": "Kitchen/Sinks", "bytes": 3})],
                kept_folders: vec!["Kitchen".into()],
                ..Default::default()
            };
            p.sync_kept(Some(&|f| f.replace("Kitchen", "Pantry")));
            assert_eq!(p.kept_folders, vec!["Pantry".to_string()]);
            assert_eq!(p.kept_recs.len(), 1);
            assert_eq!(p.kept_recs.first().and_then(|r| r.get("folder")).and_then(Value::as_str), Some("Pantry/Sinks"));
            // search: every word in name/maker/model/category/folder
            p.cards = vec![card(U1, "Sink", "Kitchen"), card(U2, "Tap", "Bath")];
            p.q = "acme sink".into();
            let hits = p.visible_cards();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits.first().and_then(|c| c.get("uuid")).and_then(Value::as_str), Some(U1));
            p.q = "zzz".into();
            assert!(p.visible_cards().is_empty());
            p.q.clear();
            assert_eq!(p.visible_cards().len(), 2);
            assert_eq!(MyObjPanel::default().intro_key(), "myobj.signin.intro");
            assert_eq!(MyObjPanel { token: Some(tok()), closed: true, ..Default::default() }.intro_key(), "myobj.closed");
            assert_eq!(MyObjPanel { token: Some(tok()), ..Default::default() }.intro_key(), "myobj.intro");
            // all the fallback keys are in the 0.14.0 catalog
            for (k, _) in cc_markup::myobj_client::EN {
                assert!(cc_markup::i18n::has(k), "missing catalog key {k}");
            }
            // the error words
            assert_eq!(client_error_text(&ClientError::Unreachable), "The library could not be reached.");
            assert_eq!(client_error_text(&ClientError::SignedOut), "The library sign-in ended. Sign in again.");
            assert_eq!(client_error_text(&ClientError::Closed), "My objects is not open to your account yet.");
            assert_eq!(client_error_text(&ClientError::Answered { status: 404, message: None }), "The library answered 404.");
            assert_eq!(client_error_text(&ClientError::Answered { status: 500, message: Some("boom".into()) }), "boom");
            assert_eq!(client_error_text(&ClientError::Invalid("not an object id")), "not an object id");
            assert_eq!(client_error_text(&ClientError::Other("x".into())), "x");
        });
    }

    #[test]
    fn the_commands_run_through_pdfcmd() {
        cc_lang::with(cc_lang::Locale::En, || {
            cc_lang::with(cc_lang::Locale::En, || {
                let list = format!(
                    r##"{{"status":"ok","data":{{"items":[{{"uuid":"{U1}","version":1,"name":"Sink","folder":"","tags":[]}}],"page":1,"per":100,"total":1,"limit":100}}}}"##
                );
                let (tr, log) = Mock::new(vec![ok(&list)]);
                let mut app = UiApp::default();
                app.services.myobjects = Some(Box::new(tr));
                app.run("markup.myobjects", &crate::Params::default()).unwrap();
                assert!(app.myobj.open);
                assert!(log.borrow().is_empty());
                let token = format!("ccu_{}", "a".repeat(20));
                app.run("markup.myobjects", &crate::Params { name: Some(format!("token:{token}")), ..Default::default() }).unwrap();
                assert_eq!(app.myobj.token.as_deref(), Some(token.as_str()));
                assert_eq!(app.myobj.message, "Signed in to the library.");
                app.run("markup.myobjects", &crate::Params { name: Some("refresh".into()), ..Default::default() }).unwrap();
                assert_eq!(app.myobj.cards.len(), 1);
                assert_eq!(log.borrow().len(), 1);
                assert_eq!(app.myobj.cards.first().and_then(|c| c.get("name")).and_then(Value::as_str), Some("Sink"));
                app.run("markup.myobjects", &crate::Params { name: Some("search:sink".into()), ..Default::default() }).unwrap();
                assert_eq!(app.myobj.q, "sink");
                assert_eq!(app.myobj.visible_cards().len(), 1);
                app.run("markup.myobjects", &crate::Params { name: Some("search:".into()), ..Default::default() }).unwrap();
                assert!(app.myobj.q.is_empty());
                app.run("markup.myobjects", &crate::Params { name: Some("folder:new:Kitchen|Sinks".into()), ..Default::default() })
                    .unwrap();
                assert!(app.myobj.empties.contains(&"Kitchen/Sinks".to_string()));
                // remove: asks, then remove-no cancels
                app.run("markup.myobjects", &crate::Params { name: Some(format!("remove:{U1}")), ..Default::default() }).unwrap();
                assert_eq!(app.myobj.confirm_remove.as_deref(), Some(U1));
                app.run("markup.myobjects", &crate::Params { name: Some("remove-no".into()), ..Default::default() }).unwrap();
                assert!(app.myobj.confirm_remove.is_none());
                // use with no PDF open says need.pdf and consumes the request (no preview request)
                app.run("markup.myobjects", &crate::Params { name: Some(format!("use:{U1}")), ..Default::default() }).unwrap();
                assert_eq!(app.myobj.message, "Open a PDF first.");
                assert!(app.myobj.pending_use.is_none());
                app.run("markup.myobjects", &crate::Params { name: Some("close".into()), ..Default::default() }).unwrap();
                assert!(!app.myobj.open);
                // invalid actions
                assert!(app.run("markup.myobjects", &crate::Params { name: Some("token:nope".into()), ..Default::default() }).is_err());
                assert!(app.run("markup.myobjects", &crate::Params { name: Some("remove:bad".into()), ..Default::default() }).is_err());
                assert!(app.run("markup.myobjects", &crate::Params { name: Some("folder:nope:x".into()), ..Default::default() }).is_err());
                assert!(app.run("markup.myobjects", &crate::Params { name: Some("nope".into()), ..Default::default() }).is_err());
                // unknown object
                assert!(app.run("markup.myobjects", &crate::Params { name: Some(format!("use:{U3}")), ..Default::default() }).is_err());
            });
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_desktop_transport_sends_and_reads() {
        cc_lang::with(cc_lang::Locale::En, || {
            use std::io::{Read, Write};
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let handle = std::thread::spawn(move || {
                let (mut s, _) = listener.accept().unwrap();
                // read until the whole request is in: the headers and the body can arrive in separate reads
                let mut buf = [0u8; 4096];
                let mut n = 0usize;
                while let Some(rest) = buf.get_mut(n..).filter(|r| !r.is_empty()) {
                    let k = s.read(rest).unwrap_or(0);
                    if k == 0 {
                        break;
                    }
                    n += k;
                    if buf.get(..n).is_some_and(|b| b.ends_with(b"\r\n\r\n{\"a\":1}")) {
                        break;
                    }
                }
                let req = String::from_utf8_lossy(buf.get(..n).unwrap_or(&[])).into_owned();
                let body = br#"{"status":"ok","data":{"x":1}}"#;
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(body);
                req
            });
            let mut t = HttpTransport::new("127.0.0.1", port).with_timeout(std::time::Duration::from_millis(5000));
            let req = HttpRequest {
                method: "POST".into(),
                path: "/api/v1/library/my-items".into(),
                headers: vec![("Authorization".into(), "Bearer ccu_x".into()), ("Content-Type".into(), "application/json".into())],
                body: Some(b"{\"a\":1}".to_vec()),
            };
            let res = t.send(&req).unwrap();
            assert_eq!(res.status, 200);
            assert_eq!(res.body, br#"{"status":"ok","data":{"x":1}}"#);
            let got = handle.join().unwrap_or_default();
            assert!(got.starts_with("POST /api/v1/library/my-items HTTP/1.1\r\n"));
            assert!(got.contains("Authorization: Bearer ccu_x\r\n"));
            assert!(got.contains("Content-Type: application/json\r\n"));
            assert!(got.contains("Content-Length: 7\r\n"));
            assert!(got.ends_with("\r\n\r\n{\"a\":1}"));
            assert!(HttpTransport::from_base("https://example.org").is_none());
            assert_eq!(
                HttpTransport::from_base("http://127.0.0.1:8080/api").map(|h| (h.host, h.port, h.origin)),
                Some(("127.0.0.1".to_string(), 8080, "http://127.0.0.1:8080".to_string()))
            );
        });
    }
}
