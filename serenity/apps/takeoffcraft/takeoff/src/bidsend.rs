//! `bidsend.js` (the pure part) — sending a bid package to the website (TakeoffCraft 0.7 LC.13 B4 + B6). The website
//! does the mailing, the bidder's page and the sealing; this file is the app's side of the request:
//! `scope_lines` (the package's lines as the site wants them: no prices), `package_payload` (the body of
//! POST /api/v1/bids/packages) and `parse_invitees` ("Name <a@b.c>", addresses, commas/semicolons/lines; duplicates
//! once, what is not an address back in `bad`).
//!
//! `BidsClient` (the API calls over a transport: status, subcontractors, createPackage, invite, uploadSheets, review,
//! setStatus, remind) and `BidsError` (code, status, message, errors, retryAfter; `CONNECT_AGAIN` = the codes that mean
//! sign in again). The transport is the caller's: `BidsTransport` (call → status/json/headers), implemented in
//! `cc_live::http` over the desktop network stack (`HttpTransport`), or by a stub in tests.
//!
//! `request_text` (the request line under a package: "Sent to 3 people. Due Oct 30, 2026, 2:15 PM, sealed until …",
//! the due/opens times in the locale's medium date and short time; English and es-MX; the words from the catalog).
//!
//! Open: `packageSheetsPdf`.

use crate::jv::{self, n, s};
use serde_json::{Map, Value, json};

fn plain(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(x)) => jv::num_str(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(x) => jv::to_string(Some(x)),
    }
}

/// The package's lines for the site. `sheet_label(sheetKey)` names a sheet.
pub fn scope_lines(pkg: &Value, sheet_label: Option<&dyn Fn(&str) -> String>) -> Vec<Value> {
    let label = |k: &str| sheet_label.map_or_else(|| k.to_string(), |f| f(k));
    let mut out: Vec<Value> = Vec::new();
    if let Some(Value::Array(items)) = pkg.get("items") {
        for x in items {
            let qty = jv::num(x.get("qty")).filter(|q| q.is_finite()).map_or(Value::Null, |q| n(cc_m3d::js::round(q * 10000.0) / 10000.0));
            let sheets: Vec<String> =
                jv::arr(x.get("sheets")).map(|l| l.iter().map(|sh| label(&jv::to_string(Some(sh)))).collect()).unwrap_or_default();
            let mut m = Map::new();
            m.insert("key".into(), x.get("itemId").cloned().unwrap_or(Value::Null));
            m.insert("name".into(), x.get("name").cloned().unwrap_or(Value::Null));
            m.insert("csi".into(), s(jv::str(x.get("csi")).unwrap_or("")));
            m.insert("qty".into(), qty);
            m.insert("unit".into(), s(jv::str(x.get("unit")).unwrap_or("")));
            m.insert("sheets".into(), s(cc_m3d::js::slice16(&sheets.join("; "), 200)));
            out.push(Value::Object(m));
        }
    }
    out
}

fn parse_iso(v: &str) -> Option<(i64, i64, i64, i64, i64, i64, i64)> {
    // YYYY-MM-DD[ T]HH:MM[:SS[.fff]][Z|+HH:MM|-HH:MM|-HHMM]
    let chars: Vec<char> = v.trim().chars().collect();
    let num = |a: usize, b: usize| -> Option<i64> {
        let part: String = chars.get(a..b)?.iter().collect();
        if part.chars().all(|c| c.is_ascii_digit()) && !part.is_empty() { part.parse::<i64>().ok() } else { None }
    };
    if chars.len() < 10 || chars.get(4) != Some(&'-') || chars.get(7) != Some(&'-') {
        return None;
    }
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    if chars.len() == 10 {
        return Some((y, mo, d, 0, 0, 0, 0));
    }
    if !matches!(chars.get(10), Some('T') | Some(' ')) {
        return None;
    }
    if chars.get(13) != Some(&':') {
        return None;
    }
    let (h, mi) = (num(11, 13)?, num(14, 16)?);
    let mut i = 16usize;
    let mut sec = 0i64;
    let mut ms = 0i64;
    if chars.get(i) == Some(&':') {
        sec = num(i + 1, i + 3)?;
        i += 3;
    }
    if chars.get(i) == Some(&'.') {
        let mut j = i + 1;
        while chars.get(j).is_some_and(|c| c.is_ascii_digit()) {
            j += 1;
        }
        if j == i + 1 {
            return None;
        }
        let frac: String = chars.get(i + 1..j)?.iter().take(3).collect();
        let mut f = frac;
        while f.len() < 3 {
            f.push('0');
        }
        ms = f.parse::<i64>().ok()?;
        i = j;
    }
    let mut off = 0i64;
    match chars.get(i) {
        None => {}
        Some('Z') => {
            if i + 1 != chars.len() {
                return None;
            }
        }
        Some('+') | Some('-') => {
            let sign = if chars.get(i) == Some(&'+') { 1 } else { -1 };
            let rest: String = chars.get(i + 1..)?.iter().collect();
            let digits: String = rest.chars().filter(|c| *c != ':').collect();
            if digits.len() != 4 || !digits.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let oh: i64 = digits.get(0..2)?.parse().ok()?;
            let om: i64 = digits.get(2..4)?.parse().ok()?;
            off = sign * (oh * 60 + om);
        }
        _ => return None,
    }
    Some((y, mo, d, h, mi, sec, ms + off * 0))
}

fn iso_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) if x.is_empty() => String::new(),
        Some(Value::String(x)) => match parse_iso(x) {
            Some((y, mo, d, h, mi, sec, ms)) => {
                let mut base = format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{sec:02}.{ms:03}Z");
                // an explicit offset moves the instant: re-read the zone part
                let t = x.trim();
                if let Some(zi) = t.rfind(['+', '-']) {
                    if zi > 10 {
                        let sign = if t.as_bytes().get(zi) == Some(&b'+') { 1i64 } else { -1i64 };
                        let digits: String = t.get(zi + 1..).unwrap_or("").chars().filter(|c| *c != ':').collect();
                        if digits.len() == 4 {
                            let oh: i64 = digits.get(0..2).and_then(|a| a.parse().ok()).unwrap_or(0);
                            let om: i64 = digits.get(2..4).and_then(|a| a.parse().ok()).unwrap_or(0);
                            let off = sign * (oh * 60 + om);
                            if off != 0 {
                                // shift by the offset (minutes) using a simple civil-date conversion
                                let days_in_month = |yy: i64, mm: i64| -> i64 {
                                    match mm {
                                        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                                        4 | 6 | 9 | 11 => 30,
                                        2 => {
                                            if (yy % 4 == 0 && yy % 100 != 0) || yy % 400 == 0 {
                                                29
                                            } else {
                                                28
                                            }
                                        }
                                        _ => 30,
                                    }
                                };
                                let mut total_min = h * 60 + mi - off;
                                let (mut yy, mut mm, mut dd) = (y, mo, d);
                                while total_min < 0 {
                                    total_min += 1440;
                                    dd -= 1;
                                    if dd < 1 {
                                        mm -= 1;
                                        if mm < 1 {
                                            mm = 12;
                                            yy -= 1;
                                        }
                                        dd = days_in_month(yy, mm);
                                    }
                                }
                                while total_min >= 1440 {
                                    total_min -= 1440;
                                    dd += 1;
                                    if dd > days_in_month(yy, mm) {
                                        dd = 1;
                                        mm += 1;
                                        if mm > 12 {
                                            mm = 1;
                                            yy += 1;
                                        }
                                    }
                                }
                                base = format!("{yy:04}-{mm:02}-{dd:02}T{:02}:{:02}:{sec:02}.{ms:03}Z", total_min / 60, total_min % 60);
                            }
                        }
                    }
                }
                base
            }
            None => x.clone(),
        },
        Some(x) => plain(Some(x)),
    }
}

fn truthy_str(v: Option<&Value>) -> Option<String> {
    let x = plain(v);
    if x.is_empty() { None } else { Some(x) }
}

/// The create-package body. form: { title, project, message, due, opens, senderName, takeoff, trade, tz }.
pub fn package_payload(pkg: &Value, form: &Value, sheet_label: Option<&dyn Fn(&str) -> String>) -> Value {
    let f = form.as_object();
    let g = |k: &str| f.and_then(|o| o.get(k));
    let trim = |x: String| x.trim().to_string();
    let title = trim(plain(g("title")));
    let project = trim(plain(g("project")));
    let message = trim(plain(g("message")));
    let trade = truthy_str(g("trade")).or_else(|| pkg.get("title").map(|x| plain(Some(x)))).unwrap_or_default();
    let takeoff = plain(g("takeoff"));
    let sender = plain(g("senderName"));
    let due = iso_of(g("due"));
    let opens = match g("opens") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) if x.is_empty() => String::new(),
        Some(x) => iso_of(Some(x)),
    };
    let tz = truthy_str(g("tz")).unwrap_or_else(|| "UTC".to_string());
    let mut m = Map::new();
    m.insert("title".into(), s(title));
    m.insert("project".into(), s(project));
    m.insert("pkg".into(), pkg.get("key").cloned().unwrap_or(Value::Null));
    m.insert("trade".into(), s(trade));
    m.insert("takeoff".into(), s(takeoff));
    m.insert("sender_name".into(), s(sender));
    m.insert("message".into(), s(message));
    m.insert("due".into(), s(due));
    m.insert("opens".into(), s(opens));
    m.insert("tz".into(), s(tz));
    m.insert("lines".into(), Value::Array(scope_lines(pkg, sheet_label)));
    Value::Object(m)
}

fn email_ok(e: &str) -> bool {
    let chars: Vec<char> = e.chars().collect();
    let allowed = |c: char| !(c.is_whitespace() || matches!(c, '@' | '<' | '>' | '(' | ')' | ',' | ';' | ':' | '"'));
    let at = chars.iter().position(|c| *c == '@');
    let Some(at) = at else { return false };
    if at == 0 || chars.iter().filter(|c| **c == '@').count() != 1 {
        return false;
    }
    let local = &chars[..at];
    let rest = &chars[at + 1..];
    if !local.iter().all(|c| allowed(*c)) || rest.is_empty() || !rest.iter().all(|c| allowed(*c)) {
        return false;
    }
    // a dot with at least two characters after it
    rest.iter().enumerate().any(|(i, c)| *c == '.' && i > 0 && rest.len() - i - 1 >= 2)
}

/// "Sam Sub <sam@sub.example>", addresses, several per line or separated by commas / semicolons (a name with a comma
/// goes in quotes). Duplicates (any case) once; what is not an address comes back in `bad`.
pub fn parse_invitees(text: &str) -> Value {
    let mut chunks: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quote = false;
    let mut angle = false;
    for ch in text.chars() {
        if ch == '"' && !angle {
            quote = !quote;
        } else if ch == '<' && !quote {
            angle = true;
        } else if ch == '>' && !quote {
            angle = false;
        }
        if !quote && !angle && matches!(ch, '\n' | ';' | ',') {
            chunks.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    chunks.push(cur);
    let mut people: Vec<Value> = Vec::new();
    let mut bad: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for chunk in &chunks {
        let c = chunk.trim();
        if c.is_empty() {
            continue;
        }
        let mut name = String::new();
        let mut email = c.to_string();
        if c.ends_with('>')
            && let Some(lt) = c.find('<')
        {
            let inner = c.get(lt + 1..c.len() - 1).unwrap_or("");
            if !inner.contains('<') && !inner.contains('>') {
                let nm = c.get(..lt).unwrap_or("");
                name = nm.trim_matches(|ch: char| ch == '"' || ch == '\'' || ch.is_whitespace()).to_string();
                email = inner.trim().to_string();
            }
        }
        let email = email.trim().to_lowercase();
        if !email_ok(&email) || email.chars().count() > 190 {
            bad.push(s(c));
            continue;
        }
        if seen.contains(&email) {
            continue;
        }
        seen.push(email.clone());
        let mut m = Map::new();
        m.insert("email".into(), s(email));
        m.insert("name".into(), s(cc_m3d::js::slice16(&name, 120)));
        people.push(Value::Object(m));
    }
    json!({ "people": Value::Array(people), "bad": Value::Array(bad) })
}

use std::collections::HashMap;

/// Errors that mean "sign in / connect again".
pub const CONNECT_AGAIN: [&str; 4] = ["invalid_token", "token_revoked", "token_expired", "account_inactive"];

/// `BidsError`: code, HTTP status (0 when the call never got there), message, the field errors, how long to wait.
#[derive(Debug, Clone, PartialEq)]
pub struct BidsError {
    pub code: String,
    pub status: u16,
    pub message: String,
    pub errors: Option<Value>,
    pub retry_after: Option<f64>,
    /// true for a coded error from the site (carries `errors` and `retryAfter`, null when none), false for a transport
    /// failure (only code/status/message, as the JS error has only the cause).
    pub extras: bool,
}

impl BidsError {
    fn bare(code: &str) -> BidsError {
        BidsError { code: code.to_string(), status: 0, message: code.to_string(), errors: None, retry_after: None, extras: false }
    }
    /// The JS error as JSON: { code, status, message, errors?, retryAfter? } (`errors`/`retryAfter` only when set).
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("code".into(), Value::from(self.code.clone()));
        m.insert("status".into(), Value::from(self.status));
        m.insert("message".into(), Value::from(self.message.clone()));
        if self.extras {
            m.insert("errors".into(), self.errors.clone().unwrap_or_else(|| json!({})));
            m.insert("retryAfter".into(), self.retry_after.map_or(Value::Null, Value::from));
        }
        Value::Object(m)
    }
}
impl std::fmt::Display for BidsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for BidsError {}

/// The request a transport sends: method, path, the body (text or bytes) and its content type.
#[derive(Debug, Clone, PartialEq)]
pub struct BidRequest {
    pub method: String,
    pub path: String,
    pub body: Option<CallBody>,
    pub content_type: String,
}

/// The body a transport carries: JSON/text already stringified, or raw bytes (a PDF).
#[derive(Debug, Clone, PartialEq)]
pub enum CallBody {
    Text(String),
    Bytes(Vec<u8>),
}

/// What a transport got: the HTTP status, the parsed JSON (null when none) and the response headers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BidResponse {
    pub status: u16,
    pub json: Option<Value>,
    pub headers: HashMap<String, String>,
}

/// A transport failure: `NotAllowed` (the shell refused: the user has not allowed network) or any other (offline).
#[derive(Debug, Clone, PartialEq)]
pub enum TransportError {
    NotAllowed,
    Failed(String),
}

/// The transport `BidsClient` calls: the shell's network (browser fetch, the desktop's HTTP stack) or a stub.
pub trait BidsTransport {
    fn call(&self, req: &BidRequest) -> Result<BidResponse, TransportError>;
}

impl<T: BidsTransport + ?Sized> BidsTransport for &T {
    fn call(&self, req: &BidRequest) -> Result<BidResponse, TransportError> {
        (**self).call(req)
    }
}

/// What a client method sends: nothing, a JSON body (stringified by `call`), a text body or raw bytes.
#[derive(Debug, Clone, PartialEq)]
pub enum OutBody {
    None,
    Json(Value),
    Text(String),
    Bytes(Vec<u8>),
}

/// `BidsClient`: the bid API over a transport. Every method returns `data` on success or a `BidsError`.
pub struct BidsClient<T: BidsTransport> {
    pub transport: T,
}

impl<T: BidsTransport> BidsClient<T> {
    pub fn new(transport: T) -> Self {
        BidsClient { transport }
    }

    /// `call(method, path, body, contentType)`: JSON out, JSON back; a 2xx with `{status: 'success'}` gives `data || {}`.
    pub fn call(&self, method: &str, path: &str, body: OutBody, content_type: &str) -> Result<Value, BidsError> {
        let out = match body {
            OutBody::None => None,
            OutBody::Json(v) => Some(CallBody::Text(jv::stringify(&v))),
            OutBody::Text(s) => Some(CallBody::Text(s)),
            OutBody::Bytes(b) => Some(CallBody::Bytes(b)),
        };
        let req = BidRequest { method: method.to_string(), path: path.to_string(), body: out, content_type: content_type.to_string() };
        let res = match self.transport.call(&req) {
            Ok(r) => r,
            Err(TransportError::NotAllowed) => return Err(BidsError::bare("not_allowed")),
            Err(TransportError::Failed(_)) => return Err(BidsError::bare("offline")),
        };
        let j = res.json.as_ref();
        if (200..300).contains(&res.status) && j.and_then(|v| v.get("status")).and_then(Value::as_str) == Some("success") {
            let data = j.and_then(|v| v.get("data")).cloned().unwrap_or(Value::Null);
            return Ok(if jv::truthy(Some(&data)) { data } else { json!({}) });
        }
        let truthy_string =
            |k: &str| -> Option<String> { j.and_then(|v| v.get(k)).filter(|v| jv::truthy(Some(v))).map(|v| jv::to_string(Some(v))) };
        let code = truthy_string("code").or_else(|| truthy_string("error")).unwrap_or_else(|| {
            if res.status == 429 {
                "throttled".to_string()
            } else if res.status >= 500 {
                "server".to_string()
            } else {
                "error".to_string()
            }
        });
        let errors = j.and_then(|v| v.get("errors")).filter(|v| jv::truthy(Some(v))).cloned().unwrap_or_else(|| json!({}));
        let message = truthy_string("error").or_else(|| truthy_string("message")).unwrap_or_else(|| code.clone());
        let retry_after = res
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
            .map(|(_, v)| jv::str_to_number(v))
            .filter(|n| n.is_finite() && *n != 0.0);
        Err(BidsError { code, status: res.status, message, errors: Some(errors), retry_after, extras: true })
    }

    /// `status()` → GET /api/v1/bids/status.
    pub fn status(&self) -> Result<Value, BidsError> {
        self.call("GET", "/api/v1/bids/status", OutBody::None, "application/json")
    }

    /// `subcontractors()` → the list (or []).
    pub fn subcontractors(&self) -> Result<Value, BidsError> {
        let d = self.call("GET", "/api/v1/bids/subcontractors", OutBody::None, "application/json")?;
        let v = d.get("subcontractors").cloned().unwrap_or(Value::Null);
        Ok(if jv::truthy(Some(&v)) { v } else { json!([]) })
    }

    /// `createPackage(body)` → the new package.
    pub fn create_package(&self, body: &Value) -> Result<Value, BidsError> {
        let d = self.call("POST", "/api/v1/bids/packages", OutBody::Json(body.clone()), "application/json")?;
        Ok(d.get("package").cloned().unwrap_or(Value::Null))
    }

    /// `invite(uuid, invitees)` → the results (or []).
    pub fn invite(&self, uuid: &str, invitees: &Value) -> Result<Value, BidsError> {
        let d = self.call(
            "POST",
            &format!("/api/v1/bids/packages/{uuid}/invite"),
            OutBody::Json(json!({ "invitees": invitees })),
            "application/json",
        )?;
        let v = d.get("results").cloned().unwrap_or(Value::Null);
        Ok(if jv::truthy(Some(&v)) { v } else { json!([]) })
    }

    /// `uploadSheets(uuid, bytes)` → the response's data (the sheets are sent as a PDF).
    pub fn upload_sheets(&self, uuid: &str, bytes: Vec<u8>) -> Result<Value, BidsError> {
        self.call("POST", &format!("/api/v1/bids/packages/{uuid}/sheets"), OutBody::Bytes(bytes), "application/pdf")
    }

    /// `review(uuid)` → the package with its bids.
    pub fn review(&self, uuid: &str) -> Result<Value, BidsError> {
        self.call("GET", &format!("/api/v1/bids/packages/{uuid}"), OutBody::None, "application/json")
    }

    /// `setStatus(uuid, status)`.
    pub fn set_status(&self, uuid: &str, status: &str) -> Result<Value, BidsError> {
        self.call("POST", &format!("/api/v1/bids/packages/{uuid}/status"), OutBody::Json(json!({ "status": status })), "application/json")
    }

    /// `remind(uuid, invitation)`.
    pub fn remind(&self, uuid: &str, invitation: &str) -> Result<Value, BidsError> {
        self.call(
            "POST",
            &format!("/api/v1/bids/packages/{uuid}/remind"),
            OutBody::Json(json!({ "invitation": invitation })),
            "application/json",
        )
    }
}

// ---- the request line ----

pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// `new Date(v)` as epoch ms: ISO 8601 with Z or an offset; a datetime with no zone is taken as UTC.
pub(crate) fn iso_ms(v: &str) -> Option<f64> {
    let chars: Vec<char> = v.trim().chars().collect();
    let num = |a: usize, b: usize| -> Option<i64> {
        let part: String = chars.get(a..b)?.iter().collect();
        if !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()) { part.parse().ok() } else { None }
    };
    if chars.len() < 10 || chars.get(4) != Some(&'-') || chars.get(7) != Some(&'-') {
        return None;
    }
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (mut h, mut mi, mut sec, mut ms) = (0i64, 0i64, 0i64, 0i64);
    let mut i = 10usize;
    if i < chars.len() {
        if !matches!(chars.get(i), Some('T') | Some(' ')) {
            return None;
        }
        i += 1;
        if chars.get(i + 2) != Some(&':') {
            return None;
        }
        h = num(i, i + 2)?;
        mi = num(i + 3, i + 5)?;
        i += 5;
        if chars.get(i) == Some(&':') {
            sec = num(i + 1, i + 3)?;
            i += 3;
        }
        if chars.get(i) == Some(&'.') {
            let mut j = i + 1;
            while chars.get(j).is_some_and(|c| c.is_ascii_digit()) {
                j += 1;
            }
            let frac: String = chars.get(i + 1..j)?.iter().take(3).collect();
            let mut f = frac;
            while f.len() < 3 {
                f.push('0');
            }
            ms = f.parse().ok()?;
            i = j;
        }
    }
    let mut off = 0i64;
    match chars.get(i) {
        None => {}
        Some('Z') => {
            if i + 1 != chars.len() {
                return None;
            }
        }
        Some('+') | Some('-') => {
            let sign = if chars.get(i) == Some(&'+') { 1 } else { -1 };
            let rest: String = chars.get(i + 1..)?.iter().collect();
            let digits: String = rest.chars().filter(|c| *c != ':').collect();
            if digits.len() != 4 || !digits.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let oh: i64 = digits.get(0..2)?.parse().ok()?;
            let om: i64 = digits.get(2..4)?.parse().ok()?;
            off = sign * (oh * 60 + om);
        }
        _ => return None,
    }
    let days = days_from_civil(y, mo, d);
    let total = days * 86_400_000 + (h * 3600 + mi * 60 + sec) * 1000 + ms - off * 60_000;
    Some(total as f64)
}

/// The civil fields of a wall-clock value (ms read as UTC): (year, month, day, hour, minute).
pub(crate) fn civil_parts(local_ms: f64) -> (i64, i64, i64, i64, i64) {
    let t = local_ms.floor() as i64;
    let days = t.div_euclid(86_400_000);
    let rem = t.rem_euclid(86_400_000);
    // civil_from_days
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = mp + if mp < 10 { 3 } else { -9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    (y, mo, d, rem / 3_600_000, (rem % 3_600_000) / 60_000)
}

/// The civil date of a day number (`days_from_civil`'s inverse): (year, month, day).
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = mp + if mp < 10 { 3 } else { -9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    (y, mo, d)
}

const MONTHS_EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTHS_ES: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];

/// `new Date(ms).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' })` on the zone's wall clock:
/// en-US "Oct 30, 2026, 2:15 PM"; es-MX "30 oct 2026, 2:15 p.m.". Other locales fall back to en-US.
pub fn locale_datetime(ms: f64, locale: &str, zone: cc_clock::Zone) -> String {
    let (y, mo, d, h, mi) = civil_parts(zone.local_ms(ms));
    let spanish = locale.to_lowercase().starts_with("es");
    let hour12 = if h % 12 == 0 { 12 } else { h % 12 };
    if spanish {
        let ap = if h < 12 { "a.m." } else { "p.m." };
        let m = MONTHS_ES.get((mo - 1).clamp(0, 11) as usize).copied().unwrap_or("");
        format!("{d} {m} {y}, {hour12}:{mi:02} {ap}")
    } else {
        let ap = if h < 12 { "AM" } else { "PM" };
        let m = MONTHS_EN.get((mo - 1).clamp(0, 11) as usize).copied().unwrap_or("");
        format!("{m} {d}, {y}, {hour12}:{mi:02} {ap}")
    }
}

/// `requestText(req, locale)`: "Sent to 3 people. Due Oct 30, 2026, 2:15 PM, sealed until …" (the catalog's plural
/// words with the due/opens times; an empty date when the value is null). `zone` is the app's zone (JS uses the
/// device's). An ISO datetime with no zone is taken as UTC (JS treats it as the device's local time; the site always
/// sends Z).
pub fn request_text(req: &Value, locale: &str, zone: cc_clock::Zone) -> String {
    let d = |k: &str| -> String {
        match req.get(k) {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) if s.is_empty() => String::new(),
            Some(Value::String(s)) => iso_ms(s).map_or(String::new(), |ms| locale_datetime(ms, locale, zone)),
            Some(Value::Number(n)) => locale_datetime(n.as_f64().unwrap_or(f64::NAN), locale, zone),
            _ => String::new(),
        }
    };
    let n = jv::to_number(req.get("n"));
    let due = d("due");
    let opens = d("opens");
    let key = if jv::truthy(req.get("opens")) { "bids.req.sealed" } else { "bids.req.open" };
    crate::i18n::tf(key, &[("n", crate::i18n::F::N(n)), ("due", crate::i18n::F::S(due)), ("opens", crate::i18n::F::S(opens))])
}
