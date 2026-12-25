//! hosted-client.js — Studio's side of the hosted connector: the pure protocol logic.
//!
//! Studio opens ONE outbound WebSocket to the relay and answers each `req` frame by calling its own local hub, after narrowing
//! what it was asked to the person's own hosted cap:
//!
//! `effective levels = relay's levels ∩ Studio's cap ∩ (save, export: only with a yes for this session)`
//!
//! The relay is semi-trusted, so every frame is a request from an untrusted party: a higher level than the cap is cut, a tool
//! whose group is not known is refused (fail closed), an absolute path never leaves in a result, a result over 64 KB (previews
//! 700 KB) is refused with advice, a request id seen before is dropped, and a per-session call ceiling stops a looping AI.
//!
//! The socket, the network, the clock and the person's yes are behind [`HostedHost`] and [`HostedSocket`]; nothing here opens a
//! connection. (`studio/live` has its own WebSocket code for the classroom relay; this is a different feature and shares none.)
//! The JavaScript is asynchronous; this is the same logic in steps: the host calls [`HostedClient::on_socket_open`],
//! [`HostedClient::on_socket_message`], [`HostedClient::on_socket_close`] and [`HostedClient::on_timer`] where the browser would
//! call `onopen`, `onmessage`, `onclose` and the retry timer.
//!
//! Messages are `serde_json::Value`s and follow the JavaScript's rules for what is truthy and how a value prints.

use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};

const META_V: &str = "io.modelcontextprotocol/protocolVersion";
const META_C: &str = "io.modelcontextprotocol/clientCapabilities";
const META_I: &str = "io.modelcontextprotocol/clientInfo";
pub const HOSTED_LEVELS: [&str; 5] = ["read", "suggest", "edit", "save", "export"];
pub const RESULT_MAX: usize = 64 * 1024;
pub const PREVIEW_MAX: usize = 700 * 1024;

// ------------------------------------------------------------------------------------------------ JavaScript values

/// JavaScript truthiness of a value that may be missing.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}
/// `String(v)`.
fn js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => {
            a.iter().map(|x| if x.is_null() { String::new() } else { js_string(Some(x)) }).collect::<Vec<_>>().join(",")
        }
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}
fn slice_units(s: &str, n: usize) -> String {
    if s.encode_utf16().count() <= n {
        return s.to_string();
    }
    let u: Vec<u16> = s.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&u)
}
fn units(s: &str) -> usize {
    s.encode_utf16().count()
}
fn get<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.as_object().and_then(|o| o.get(k))
}
/// `{...v}`: the own keys of an object, an array's indices, a string's characters; nothing for the rest.
fn spread(v: Option<&Value>) -> Map<String, Value> {
    match v {
        Some(Value::Object(o)) => o.clone(),
        Some(Value::Array(a)) => a.iter().enumerate().map(|(i, x)| (i.to_string(), x.clone())).collect(),
        Some(Value::String(s)) => s.chars().enumerate().map(|(i, c)| (i.to_string(), Value::String(c.to_string()))).collect(),
        _ => Map::new(),
    }
}

// ------------------------------------------------------------------------------------------------ levels and groups

/// `expandLevels(levels)`: Edit implies Suggest implies Read; unknown names dropped.
pub fn expand_levels(levels: Option<&Value>) -> Vec<&'static str> {
    let names: Vec<String> = match levels {
        Some(Value::Array(a)) => a.iter().map(|x| js_string(Some(x))).collect(),
        _ => vec![],
    };
    let mut l: HashSet<&str> = HOSTED_LEVELS.iter().copied().filter(|x| names.iter().any(|n| n == x)).collect();
    if l.contains("edit") {
        l.insert("suggest");
    }
    if l.contains("suggest") || l.contains("save") || l.contains("export") {
        l.insert("read");
    }
    HOSTED_LEVELS.iter().copied().filter(|x| l.contains(x)).collect()
}

/// `effectiveLevels(relayLevels, cap, yes)`: relay ∩ cap, and save/export only with a yes: the levels Studio will act on.
pub fn effective_levels(relay_levels: &[&str], cap: &Value, yes: &[String]) -> Vec<&'static str> {
    let on = truthy(get(cap, "on"));
    let c = expand_levels(if on { get(cap, "levels") } else { None });
    let relay = Value::Array(relay_levels.iter().map(|s| json!(s)).collect());
    let r = expand_levels(Some(&relay));
    let ask = truthy(get(cap, "askForSaveExport"));
    HOSTED_LEVELS
        .iter()
        .copied()
        .filter(|l| c.contains(l) && r.contains(l) && (!["save", "export"].contains(l) || !ask || yes.iter().any(|y| y == l)))
        .collect()
}

/// `allowedWithYes(relayLevels, cap)`: levels that could be acted on after a yes (used to decide whether to ask).
pub fn allowed_with_yes(relay_levels: &[&str], cap: &Value) -> Vec<&'static str> {
    let mut c = spread(Some(cap));
    c.insert("askForSaveExport".into(), Value::Bool(false));
    effective_levels(relay_levels, &Value::Object(c), &[])
}

/// `groupOfTool(t)`: the permission group a tool needs, from its description or its annotations; `None` = unknown.
pub fn group_of_tool(t: &Value) -> Option<&'static str> {
    let d = if truthy(get(t, "description")) { js_string(get(t, "description")) } else { String::new() };
    let mut from = 0;
    while let Some(i) = d.get(from..).and_then(|x| x.find("(Permission: ")) {
        let rest = d.get(from + i + 13..).unwrap_or("");
        for g in ["read", "edit", "save", "export"] {
            if let Some(after) = rest.strip_prefix(g) {
                if after.starts_with(".)") {
                    return Some(g);
                }
            }
        }
        from += i + 1;
    }
    let a = get(t, "annotations").filter(|v| truthy(Some(v)));
    let flag = |k: &str| a.and_then(|a| get(a, k)).and_then(Value::as_bool);
    if flag("readOnlyHint") == Some(true) {
        return Some("read");
    }
    if flag("destructiveHint") == Some(true) {
        return Some("save");
    }
    if flag("idempotentHint") == Some(true) {
        return Some("export");
    }
    if flag("readOnlyHint") == Some(false) {
        return Some("edit");
    }
    None
}

fn group_allowed(group: Option<&str>, levels: &[&str]) -> bool {
    let Some(g) = group else { return false };
    let needs: &[&str] = match g {
        "read" => &["read"],
        "edit" => &["edit", "suggest"],
        "save" => &["save"],
        "export" => &["export"],
        _ => return false,
    };
    needs.iter().any(|l| levels.contains(l))
}

// ------------------------------------------------------------------------------------------------ the scrubber

fn is_js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
fn eq_ci(a: char, b: char) -> bool {
    a == b || a.to_uppercase().eq(b.to_uppercase()) || a.to_lowercase().eq(b.to_lowercase())
}
fn tail_stop(c: char) -> bool {
    is_js_space(c) || "\"'<>|*?,;".contains(c)
}

struct Rule {
    pat: Vec<char>,
    rep: String,
}

/// What [`make_scrubber`] returns: takes absolute paths out of anything a result carries. Granted folders become `<folder name>`
/// (so `C:\Drawings\A\plan.dwg` becomes `<Drawings>/A/plan.dwg`), the home folder becomes `~`, and any other absolute path
/// becomes `<path removed>`.
pub struct Scrubber {
    rules: Vec<Rule>,
}

fn trim_end_seps(s: &str) -> &str {
    s.trim_end_matches(['\\', '/'])
}

/// `makeScrubber(roots, home)`.
pub fn make_scrubber(roots: &[String], home: &str) -> Scrubber {
    let mut rs: Vec<&String> = Vec::new();
    for r in roots {
        if units(r) > 2 && !rs.contains(&r) {
            rs.push(r);
        }
    }
    rs.sort_by_key(|r| std::cmp::Reverse(units(r)));
    let variants = |p: &str| -> Vec<String> {
        let n = trim_end_seps(p).to_string();
        let mut out: Vec<String> = Vec::new();
        for v in [n.clone(), n.replace('\\', "/"), n.replace('/', "\\"), n.replace('/', "\\").replace('\\', "\\\\")] {
            if !out.contains(&v) {
                out.push(v);
            }
        }
        out
    };
    let mut rules = Vec::new();
    for r in rs {
        let name = trim_end_seps(r).split(['\\', '/']).next_back().filter(|s| !s.is_empty()).unwrap_or("folder").to_string();
        for v in variants(r) {
            rules.push(Rule { pat: v.chars().collect(), rep: format!("<{name}>") });
        }
    }
    if units(home) > 2 {
        for v in variants(home) {
            rules.push(Rule { pat: v.chars().collect(), rep: "~".into() });
        }
    }
    Scrubber { rules }
}

fn replace_rule(s: &[char], rule: &Rule) -> Vec<char> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    let n = rule.pat.len();
    while i < s.len() {
        let hit = n > 0 && i + n <= s.len() && s.get(i..i + n).is_some_and(|w| w.iter().zip(&rule.pat).all(|(a, b)| eq_ci(*a, *b)));
        if hit {
            let next = s.get(i + n).copied();
            let ok = match next {
                None => true,
                Some(c) => c == '\\' || c == '/' || is_js_space(c) || "\"'<>,;)]}".contains(c),
            };
            if ok {
                out.extend(rule.rep.chars());
                i += n;
                continue;
            }
        }
        if let Some(c) = s.get(i) {
            out.push(*c);
        }
        i += 1;
    }
    out
}

fn tail_end(s: &[char], mut j: usize) -> usize {
    while s.get(j).is_some_and(|c| !tail_stop(*c)) {
        j += 1;
    }
    j
}

/// `(?<![\w])[A-Za-z]:(?:\\\\|\\|\/)[^\s"'<>|*?,;]*` -> `<path removed>`
fn replace_win(s: &[char]) -> Vec<char> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let at = |k: usize| s.get(i + k).copied();
        let behind_ok = i == 0 || !s.get(i - 1).copied().is_some_and(is_word);
        if behind_ok && at(0).is_some_and(|c| c.is_ascii_alphabetic()) && at(1) == Some(':') && matches!(at(2), Some('\\' | '/')) {
            let end = tail_end(s, i + 3);
            out.extend("<path removed>".chars());
            i = end;
            continue;
        }
        if let Some(c) = s.get(i) {
            out.push(*c);
        }
        i += 1;
    }
    out
}

/// `(?<![\w:/.~<])\/(?:home|Users|root|mnt|media|var|tmp|opt|srv|etc|private|Volumes|usr|proc|sys)\/[^\s"'<>|*?,;]*` -> `<path removed>`
fn replace_nix(s: &[char]) -> Vec<char> {
    const DIRS: [&str; 14] =
        ["home", "Users", "root", "mnt", "media", "var", "tmp", "opt", "srv", "etc", "private", "Volumes", "usr", "proc"];
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let behind_ok = i == 0 || !s.get(i - 1).copied().is_some_and(|c| is_word(c) || ":/.~<".contains(c));
        if behind_ok && s.get(i) == Some(&'/') {
            let mut hit = None;
            for d in DIRS.iter().chain(["sys"].iter()) {
                let dl = d.chars().count();
                let word_ok = s.get(i + 1..i + 1 + dl).is_some_and(|w| w.iter().copied().eq(d.chars()));
                if word_ok && s.get(i + 1 + dl) == Some(&'/') {
                    hit = Some(i + 2 + dl);
                    break;
                }
            }
            if let Some(j) = hit {
                let end = tail_end(s, j);
                out.extend("<path removed>".chars());
                i = end;
                continue;
            }
        }
        if let Some(c) = s.get(i) {
            out.push(*c);
        }
        i += 1;
    }
    out
}

/// `tidy`: `<name>\` -> `<name>/`, and a backslash inside a path that follows a `<name>` -> `/`.
fn tidy(s: &[char]) -> Vec<char> {
    let mut a = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if s.get(i) == Some(&'<') {
            let mut l = 0;
            while s.get(i + 1 + l).is_some_and(|c| !"<>\\/".contains(*c)) {
                l += 1;
            }
            if (1..=80).contains(&l) && s.get(i + 1 + l) == Some(&'>') {
                let mut j = i + 2 + l;
                while matches!(s.get(j), Some('\\' | '/')) {
                    j += 1;
                }
                if j > i + 2 + l {
                    a.extend(s.get(i..i + 2 + l).unwrap_or(&[]).iter().copied());
                    a.push('/');
                    i = j;
                    continue;
                }
            }
        }
        if let Some(c) = s.get(i) {
            a.push(*c);
        }
        i += 1;
    }
    let mut out = Vec::with_capacity(a.len());
    for (i, c) in a.iter().enumerate() {
        let mut ch = *c;
        if ch == '\\' && i > 0 {
            let prev_ok = a.get(i - 1).is_some_and(|p| *p != '\\' && *p != '<');
            let next_ok = a.get(i + 1).is_some_and(|n| n.is_ascii_alphanumeric() || "_.-".contains(*n));
            if prev_ok && next_ok && a.get(i.saturating_sub(40)..i).is_some_and(|w| w.contains(&'<')) {
                ch = '/';
            }
        }
        out.push(ch);
    }
    out
}

impl Scrubber {
    /// `str(s)`
    pub fn str(&self, s: &str) -> String {
        let mut o: Vec<char> = s.chars().collect();
        for r in &self.rules {
            o = replace_rule(&o, r);
        }
        o = replace_nix(&replace_win(&o));
        let res: String = o.iter().collect();
        if res == s {
            return res;
        }
        tidy(&o).into_iter().collect()
    }
    /// `deep(v)`: every string in `v`, to a depth of 40.
    pub fn deep(&self, v: &Value) -> Value {
        self.deep_at(v, 0)
    }
    fn deep_at(&self, v: &Value, depth: u32) -> Value {
        if depth > 40 {
            return v.clone();
        }
        match v {
            Value::String(s) => Value::String(self.str(s)),
            Value::Array(a) => Value::Array(a.iter().map(|x| self.deep_at(x, depth + 1)).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), self.deep_at(x, depth + 1))).collect()),
            other => other.clone(),
        }
    }
}

// ------------------------------------------------------------------------------------------------ the host

/// What the hub page answers.
#[derive(Clone, Debug)]
pub enum HubReply {
    /// The hub is not running (no address, or the connection failed).
    Down,
    /// An answer that is not JSON.
    Bad,
    Json(Value),
}

/// The POST to the local hub (the same POST the stdio bridge makes).
#[derive(Clone, Debug, PartialEq)]
pub struct HubRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// The answer of the website to the ticket request.
#[derive(Clone, Debug, Default)]
pub struct TicketReply {
    pub ok: bool,
    pub status: Option<u16>,
    pub code: Option<String>,
    pub message: Option<String>,
    pub address: Option<String>,
    pub relay_url: String,
    pub ticket: String,
}

/// The one socket to the relay.
pub trait HostedSocket {
    fn send(&mut self, text: &str);
    fn close(&mut self, code: u16, reason: &str);
    /// 1 = open.
    fn ready_state(&self) -> u8;
}

/// Everything the client needs from outside.
pub trait HostedHost {
    fn now(&self) -> f64;
    fn random(&mut self) -> f64;
    /// `cap()`: `{ on, levels, perSessionCalls, askForSaveExport }` (any value; a missing one is `Null`).
    fn cap(&self) -> Value;
    /// `hub()`: the local hub's url and token.
    fn hub(&self) -> Option<(String, String)>;
    fn roots(&self) -> Vec<String>;
    fn home(&self) -> String {
        String::new()
    }
    /// `confirm({ level, client, tool })`: the person's yes.
    fn confirm(&mut self, level: &str, client: &str, tool: &str) -> bool;
    fn hub_post(&mut self, req: &HubRequest) -> HubReply;
    /// POST `<site>/api/v1/connect/studio/session` with the device token.
    fn ticket(&mut self) -> TicketReply;
    fn open_socket(&mut self, url: &str) -> Option<Box<dyn HostedSocket>>;
    fn relay_url(&self, u: &str) -> String {
        u.to_string()
    }
    fn log(&mut self, _msg: &str) {}
    fn on_state(&mut self, _state: &str, _address: Option<&str>, _error: &str) {}
}

/// Why `handle_req` gave no answer: the JavaScript threw (a tool entry that is `null`).
#[derive(Clone, Debug, PartialEq)]
pub struct HostedThrew;

fn ascii_header(v: &str) -> String {
    let b = v.as_bytes();
    let printable = |c: u8| (0x21..=0x7e).contains(&c);
    let plain = !b.is_empty()
        && b.first().is_some_and(|c| printable(*c))
        && b.last().is_some_and(|c| printable(*c))
        && b.iter().all(|c| (0x20..=0x7e).contains(c));
    let b64wrapped = v.starts_with("=?base64?") && v.ends_with("?=") && v.len() >= 11;
    if plain && !b64wrapped {
        return v.to_string();
    }
    format!("=?base64?{}?=", base64_std(b))
}
fn base64_std(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for ch in b.chunks(3) {
        let g = |i: usize| u32::from(ch.get(i).copied().unwrap_or(0));
        let n = (g(0) << 16) | (g(1) << 8) | g(2);
        let c = |sh: u32| char::from(T.get(((n >> sh) & 63) as usize).copied().unwrap_or(b'A'));
        s.push(c(18));
        s.push(c(12));
        s.push(if ch.len() > 1 { c(6) } else { '=' });
        s.push(if ch.len() > 2 { c(0) } else { '=' });
    }
    s
}

/// `hubPost`'s request: the message with the client's name in its `_meta`, and the headers.
pub fn hub_request(msg: &Value, client_name: &str, url: &str, token: &str) -> HubRequest {
    let mut params = spread(if truthy(get(msg, "params")) { get(msg, "params") } else { None });
    let mut meta = spread(if truthy(params.get("_meta")) { params.get("_meta") } else { None });
    meta.insert(META_V.into(), json!("2026-07-28"));
    meta.insert(META_C.into(), json!({}));
    meta.insert(META_I.into(), json!({ "name": slice_units(&format!("hosted:{client_name}"), 100), "version": "1" }));
    params.insert("_meta".into(), Value::Object(meta));
    let mut m = Map::new();
    m.insert("jsonrpc".into(), json!("2.0"));
    if let Some(id) = get(msg, "id") {
        m.insert("id".into(), id.clone());
    }
    if let Some(method) = get(msg, "method") {
        m.insert("method".into(), method.clone());
    }
    let name = params.get("name").and_then(Value::as_str).map(str::to_string);
    m.insert("params".into(), Value::Object(params));
    let method = get(msg, "method").and_then(Value::as_str).unwrap_or("");
    let mut headers = vec![
        ("Authorization".to_string(), format!("Bearer {token}")),
        ("Content-Type".to_string(), "application/json".to_string()),
        ("Accept".to_string(), "application/json".to_string()),
        ("MCP-Protocol-Version".to_string(), "2026-07-28".to_string()),
        ("Mcp-Method".to_string(), ascii_header(method)),
    ];
    if method == "tools/call" {
        if let Some(n) = name {
            headers.push(("Mcp-Name".to_string(), ascii_header(&n)));
        }
    }
    HubRequest { url: url.to_string(), headers, body: Value::Object(m).to_string() }
}

#[derive(Default)]
struct Session {
    calls: u64,
    yes: Vec<String>,
}

/// One call in the log `status()` shows (no arguments, no results).
#[derive(Clone, Debug, PartialEq)]
pub struct CallLog {
    pub at: f64,
    pub tool: String,
    pub group: Option<String>,
    pub client: String,
}

/// What `status()` returns.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub state: String,
    pub address: Option<String>,
    pub error: String,
    /// (client, calls, allowed save/export groups)
    pub sessions: Vec<(String, u64, Vec<String>)>,
    pub recent: Vec<CallLog>,
}

fn err_answer(msg: &Value, code: &str, message: &str, next: &[&str], retry: &str) -> Value {
    let mut o = Map::new();
    o.insert("jsonrpc".into(), json!("2.0"));
    if let Some(id) = get(msg, "id") {
        o.insert("id".into(), id.clone());
    }
    o.insert(
        "result".into(),
        json!({ "content": [{ "type": "text", "text": message }], "structuredContent": { "isError": true, "error": { "code": code, "message": message, "next": next, "retry": retry } }, "isError": true }),
    );
    Value::Object(o)
}
fn rpc_err(id: Option<&Value>, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id.cloned().unwrap_or(Value::Null), "error": { "code": code, "message": message } })
}

/// `createHostedClient(...)`.
pub struct HostedClient<H: HostedHost> {
    pub host: H,
    stopped: bool,
    ws: Option<Box<dyn HostedSocket>>,
    retry: u32,
    timer: Option<f64>,
    state: String,
    address: Option<String>,
    last_error: String,
    opened: bool,
    ticket: String,
    seen_order: VecDeque<String>,
    seen: HashSet<String>,
    sessions: Vec<(String, Session)>,
    groups: HashMap<String, Option<&'static str>>,
    groups_at: f64,
    calls_log: VecDeque<CallLog>,
}

impl<H: HostedHost> HostedClient<H> {
    pub fn new(host: H) -> Self {
        HostedClient {
            host,
            stopped: true,
            ws: None,
            retry: 0,
            timer: None,
            state: "off".into(),
            address: None,
            last_error: String::new(),
            opened: false,
            ticket: String::new(),
            seen_order: VecDeque::new(),
            seen: HashSet::new(),
            sessions: Vec::new(),
            groups: HashMap::new(),
            groups_at: 0.0,
            calls_log: VecDeque::new(),
        }
    }

    fn set_state(&mut self, s: &str, error: &str) {
        self.state = s.to_string();
        self.last_error = error.to_string();
        let (st, ad, er) = (self.state.clone(), self.address.clone(), self.last_error.clone());
        self.host.on_state(&st, ad.as_deref(), &er);
    }
    fn session_index(&mut self, name: &str) -> usize {
        if let Some(i) = self.sessions.iter().position(|(n, _)| n == name) {
            return i;
        }
        self.sessions.push((name.to_string(), Session::default()));
        self.sessions.len() - 1
    }

    fn hub_post(&mut self, msg: &Value, client_name: &str) -> HubReply {
        let Some((url, token)) = self.host.hub().filter(|(u, t)| !u.is_empty() && !t.is_empty()) else { return HubReply::Down };
        let req = hub_request(msg, client_name, &url, &token);
        let r = self.host.hub_post(&req);
        if matches!(r, HubReply::Down) {
            self.host.log("hub unreachable");
        }
        r
    }
    fn refresh_groups(&mut self) -> bool {
        let m = json!({ "jsonrpc": "2.0", "id": "groups", "method": "tools/list", "params": {} });
        let r = self.hub_post(&m, "studio");
        let HubReply::Json(j) = r else { return false };
        let Some(list) = get(&j, "result").and_then(|r| get(r, "tools")).and_then(Value::as_array) else { return false };
        self.groups.clear();
        for t in list {
            if let Some(n) = get(t, "name").and_then(Value::as_str) {
                self.groups.insert(n.to_string(), group_of_tool(t));
            }
        }
        self.groups_at = self.host.now();
        true
    }

    /// `handleReq(frame)`: the JSON-RPC answer to put in the `res` frame (`Ok(None)` = say nothing). `frame` is
    /// `{ id, client: { name }, levels, msg }` from the relay (untrusted). `Err` where the JavaScript throws.
    pub fn handle_req(&mut self, frame: &Value) -> Result<Option<Value>, HostedThrew> {
        let Some(msg) = get(frame, "msg").filter(|m| m.is_object()) else { return Ok(None) };
        let Some(frame_id) = get(frame, "id").and_then(Value::as_str) else { return Ok(None) };
        if self.seen.contains(frame_id) {
            return Ok(None);
        }
        self.seen.insert(frame_id.to_string());
        self.seen_order.push_back(frame_id.to_string());
        if self.seen.len() > 2000 {
            for _ in 0..500 {
                if let Some(k) = self.seen_order.pop_front() {
                    self.seen.remove(&k);
                }
            }
        }
        let client_name = {
            let n = get(frame, "client").and_then(|c| get(c, "name"));
            slice_units(&if truthy(n) { js_string(n) } else { "unknown".to_string() }, 100)
        };
        let cap = self.host.cap();
        let cap = if truthy(Some(&cap)) { cap } else { json!({}) };
        let method = get(msg, "method");
        if !truthy(get(&cap, "on")) {
            return Ok(Some(if method.and_then(Value::as_str) == Some("tools/call") {
                err_answer(
                    msg,
                    "permission_needed",
                    "The hosted connector is turned off in CadCraft Studio.",
                    &["Ask the person to turn it on in Studio › Connect your AI."],
                    "never",
                )
            } else {
                rpc_err(get(msg, "id"), -32000, "The hosted connector is off.")
            }));
        }
        let si = self.session_index(&client_name);
        let relay_levels = expand_levels(get(frame, "levels"));
        let legacy = !truthy(get(msg, "params").and_then(|p| get(p, "_meta")).and_then(|m| get(m, META_V)));
        let strip = |a: Map<String, Value>| -> Value {
            let mut a = a;
            if legacy {
                if let Some(Value::Object(r)) = a.get("result") {
                    let mut rest = r.clone();
                    for k in ["resultType", "ttlMs", "cacheScope"] {
                        rest.remove(k);
                    }
                    a.insert("result".into(), Value::Object(rest));
                }
            }
            Value::Object(a)
        };
        let with_id = |mut a: Map<String, Value>| -> Map<String, Value> {
            match get(msg, "id") {
                Some(id) => {
                    a.insert("id".into(), id.clone());
                }
                None => {
                    a.remove("id");
                }
            }
            a
        };
        let scrub = make_scrubber(&self.host.roots(), &self.host.home());

        if method.and_then(Value::as_str) == Some("ping") {
            let mut o = Map::new();
            o.insert("jsonrpc".into(), json!("2.0"));
            if let Some(id) = get(msg, "id") {
                o.insert("id".into(), id.clone());
            }
            o.insert("result".into(), json!({}));
            return Ok(Some(Value::Object(o)));
        }
        let method_s = method.and_then(Value::as_str);
        if method_s != Some("tools/list") && method_s != Some("tools/call") {
            let m = js_string(method);
            return Ok(Some(rpc_err(get(msg, "id"), -32601, &format!("Method not found: {}", slice_units(&m, 60)))));
        }
        let reach = allowed_with_yes(&relay_levels, &cap);

        if method_s == Some("tools/list") {
            return match self.hub_post(msg, &client_name) {
                HubReply::Down => Ok(Some(rpc_err(get(msg, "id"), -32603, "CadCraft Studio's local connection is not running."))),
                HubReply::Bad => Ok(Some(rpc_err(get(msg, "id"), -32603, "Studio answered with something that is not JSON."))),
                HubReply::Json(j) if !truthy(Some(&j)) => {
                    Ok(Some(rpc_err(get(msg, "id"), -32603, "Studio answered with something that is not JSON.")))
                }
                HubReply::Json(j) => {
                    let mut a = spread(Some(&j));
                    let tools =
                        get(&j, "result").filter(|r| truthy(Some(r))).and_then(|r| get(r, "tools")).and_then(Value::as_array).cloned();
                    if let Some(tools) = tools {
                        self.groups.clear();
                        for t in &tools {
                            if t.is_null() {
                                return Err(HostedThrew);
                            }
                            if let Some(n) = get(t, "name").and_then(Value::as_str) {
                                self.groups.insert(n.to_string(), group_of_tool(t));
                            }
                        }
                        self.groups_at = self.host.now();
                        let kept: Vec<Value> =
                            tools.iter().filter(|t| group_allowed(group_of_tool(t), &reach)).map(|t| scrub.deep(t)).collect();
                        let mut r = spread(get(&j, "result"));
                        r.insert("tools".into(), Value::Array(kept));
                        a.insert("result".into(), Value::Object(r));
                    }
                    Ok(Some(strip(with_id(a))))
                }
            };
        }

        // tools/call
        let name = {
            let n = get(msg, "params").and_then(|p| get(p, "name"));
            if truthy(n) { js_string(n) } else { String::new() }
        };
        if name.is_empty() || units(&name) > 120 {
            return Ok(Some(err_answer(
                msg,
                "invalid_argument",
                "The tool name is missing.",
                &["Call tools/list to see the tool names."],
                "never",
            )));
        }
        let mut group = self.groups.get(&name).copied();
        if group.is_none() && self.host.now() - self.groups_at > 5000.0 {
            self.refresh_groups();
            group = self.groups.get(&name).copied();
        }
        let group = group.flatten();
        let at = self.host.now();
        self.calls_log.push_back(CallLog { at, tool: name.clone(), group: group.map(str::to_string), client: client_name.clone() });
        if self.calls_log.len() > 100 {
            self.calls_log.pop_front();
        }
        let Some(group) = group else {
            return Ok(Some(err_answer(
                msg,
                "not_found",
                &format!("There is no tool called {name} that the hosted connector may use."),
                &["Call tools/list to see the tool names."],
                "never",
            )));
        };
        if !group_allowed(Some(group), &reach) {
            return Ok(Some(err_answer(
                msg,
                "permission_needed",
                &format!("{name} needs the {group} permission, which the hosted connector does not have."),
                &[&format!("Ask the person to allow {group} for the hosted connector in CadCraft Studio › Connect your AI.")],
                "never",
            )));
        }
        let per = get(&cap, "perSessionCalls").filter(|v| truthy(Some(v))).and_then(Value::as_f64).unwrap_or(2000.0);
        let calls = self.sessions.get(si).map_or(0, |s| s.1.calls);
        if calls as f64 >= per {
            return Ok(Some(err_answer(
                msg,
                "busy",
                "This AI has used all the calls allowed for one session.",
                &["Ask the person to start a new session in CadCraft Studio."],
                "later",
            )));
        }
        let ask = get(&cap, "askForSaveExport") != Some(&Value::Bool(false));
        let has_yes = self.sessions.get(si).is_some_and(|s| s.1.yes.iter().any(|y| y == group));
        if (group == "save" || group == "export") && ask && !has_yes {
            let yes = self.host.confirm(group, &client_name, &name);
            if !yes {
                return Ok(Some(err_answer(
                    msg,
                    "needs_person",
                    &format!("The person did not allow {group} for this AI."),
                    &["Ask the person to say yes in CadCraft Studio when it asks."],
                    "never",
                )));
            }
            if let Some(s) = self.sessions.get_mut(si) {
                s.1.yes.push(group.to_string());
            }
        }
        if let Some(s) = self.sessions.get_mut(si) {
            s.1.calls += 1;
        }
        let j = match self.hub_post(msg, &client_name) {
            HubReply::Down => {
                return Ok(Some(err_answer(
                    msg,
                    "not_open",
                    "CadCraft Studio's local connection is not running.",
                    &["Open CadCraft Studio."],
                    "after_change",
                )));
            }
            HubReply::Bad => return Ok(Some(err_answer(msg, "failed", "Studio answered with something that is not JSON.", &[], "never"))),
            HubReply::Json(j) if !truthy(Some(&j)) => {
                return Ok(Some(err_answer(msg, "failed", "Studio answered with something that is not JSON.", &[], "never")));
            }
            HubReply::Json(j) => j,
        };
        let mut a = spread(Some(&j));
        if truthy(get(&j, "result")) {
            if let Some(r) = get(&j, "result") {
                a.insert("result".into(), scrub.deep(r));
            }
        }
        if truthy(get(&j, "error")) {
            if let Some(e) = get(&j, "error") {
                a.insert("error".into(), scrub.deep(e));
            }
        }
        let a = strip(with_id(a));
        let size = a.to_string().len();
        let preview = get(msg, "params").and_then(|p| get(p, "arguments")).and_then(|x| get(x, "preview")) == Some(&Value::Bool(true));
        let max = if preview { PREVIEW_MAX } else { RESULT_MAX };
        if size > max {
            return Ok(Some(err_answer(
                msg,
                "result_too_large",
                &format!("The result was larger than {} KB, which is the most the hosted connector carries.", max / 1024),
                &["Ask for less: use limit and offset, or a narrower filter."],
                "never",
            )));
        }
        Ok(Some(a))
    }

    // -------------------------------------------------------------- the socket

    fn connect(&mut self) {
        if self.stopped {
            return;
        }
        if !truthy(get(&self.host.cap(), "on")) {
            self.set_state("off", "");
            return;
        }
        self.set_state("connecting", "");
        let t = self.host.ticket();
        if self.stopped {
            return;
        }
        if !t.ok {
            let fatal = t
                .code
                .as_deref()
                .is_some_and(|c| ["disabled", "not_allowed", "closed", "invalid_token", "token_revoked", "account_inactive"].contains(&c));
            let msg = t
                .message
                .clone()
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| format!("HTTP {}", t.status.map_or_else(|| "undefined".to_string(), |s| s.to_string())));
            self.set_state(if fatal { "refused" } else { "retrying" }, &msg);
            if !fatal {
                self.schedule();
            }
            return;
        }
        self.address = t.address.clone();
        let url = self.host.relay_url(&t.relay_url);
        self.opened = false;
        self.ticket = t.ticket.clone();
        self.ws = self.host.open_socket(&url);
    }
    fn schedule(&mut self) {
        if self.stopped || self.timer.is_some() {
            return;
        }
        let n = self.retry;
        self.retry += 1;
        let base = (1000.0 * 2f64.powi(i32::try_from(n.min(6)).unwrap_or(6))).min(60000.0);
        let r = self.host.random();
        self.timer = Some(base * (0.7 + r * 0.6));
    }

    /// The pending retry timer's wait in milliseconds, if one is set (the host runs a timer for that long, then calls `on_timer`).
    pub fn pending_timer(&self) -> Option<f64> {
        self.timer
    }
    /// The retry timer fired.
    pub fn on_timer(&mut self) {
        if self.timer.take().is_some() {
            self.connect();
        }
    }
    /// `sock.onopen`.
    pub fn on_socket_open(&mut self) {
        self.opened = true;
        let m = json!({ "t": "studio", "ticket": self.ticket }).to_string();
        if let Some(w) = self.ws.as_mut() {
            w.send(&m);
        }
    }
    /// `sock.onmessage`: one text frame from the relay.
    pub fn on_socket_message(&mut self, data: &str) {
        let Ok(m) = serde_json::from_str::<Value>(data) else { return };
        if !truthy(Some(&m)) {
            return;
        }
        match get(&m, "t").and_then(Value::as_str) {
            Some("ready") => {
                self.retry = 0;
                self.sessions.clear();
                self.set_state("on", "");
            }
            Some("closed") => {
                let r = get(&m, "reason");
                let reason = if truthy(r) { js_string(r) } else { String::new() };
                self.set_state("refused", &format!("The relay closed the connection ({}).", slice_units(&reason, 40)));
            }
            Some("req") => {
                let out = match self.handle_req(&m) {
                    Ok(o) => o,
                    Err(HostedThrew) => {
                        self.host.log("request failed");
                        get(&m, "msg")
                            .filter(|x| truthy(Some(x)))
                            .and_then(|x| get(x, "id"))
                            .map(|id| rpc_err(Some(id), -32603, "Internal error"))
                    }
                };
                let id = get(&m, "id").cloned().unwrap_or(Value::Null);
                let frame = json!({ "t": "res", "id": id, "msg": out.unwrap_or(Value::Null) }).to_string();
                if let Some(w) = self.ws.as_mut() {
                    if w.ready_state() == 1 {
                        w.send(&frame);
                    }
                }
            }
            _ => {}
        }
    }
    /// `sock.onclose`: the socket closed with `code` (`None` when it gave none).
    pub fn on_socket_close(&mut self, code: Option<u16>) {
        self.ws = None;
        if self.stopped {
            self.set_state("off", "");
            return;
        }
        if code == Some(4002) {
            self.set_state("refused", "CadCraft Studio is open on another computer, which took over the hosted connector.");
            return;
        }
        if self.state == "refused" || code == Some(4005) || code == Some(4401) {
            let e = if self.last_error.is_empty() { "The relay refused the connection.".to_string() } else { self.last_error.clone() };
            self.set_state("refused", &e);
            if code == Some(4401) {
                self.schedule();
            }
            return;
        }
        let e = if self.opened { "The connection to the relay dropped." } else { "The relay could not be reached." };
        self.set_state("retrying", e);
        self.schedule();
    }

    /// Start, or start again after the relay refused (Studio › Turn on).
    pub fn start(&mut self) {
        if !self.stopped && self.state != "refused" {
            return;
        }
        self.timer = None;
        self.stopped = false;
        self.retry = 0;
        if let Some(mut w) = self.ws.take() {
            w.close(1000, "restart");
        }
        self.connect();
    }
    pub fn stop(&mut self) {
        self.stopped = true;
        self.timer = None;
        if let Some(mut w) = self.ws.take() {
            w.close(1000, "off");
        }
        self.sessions.clear();
        self.set_state("off", "");
    }
    /// Studio › Connect your AI shows this.
    pub fn status(&self) -> Status {
        Status {
            state: self.state.clone(),
            address: self.address.clone(),
            error: self.last_error.clone(),
            sessions: self.sessions.iter().map(|(n, s)| (n.clone(), s.calls, s.yes.clone())).collect(),
            recent: self.calls_log.iter().rev().take(20).rev().cloned().collect(),
        }
    }
    /// The person said "disconnect" for one AI platform: its session ends here (the site revokes its tokens).
    pub fn end_session(&mut self, name: &str) {
        self.sessions.retain(|(n, _)| n != name);
    }
}
