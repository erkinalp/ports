//! records.js — field records (MarkupCraft 0.7): RFIs, submittals and daily logs tied to a sheet and a place on it.
//!
//! A record is its own object (not a markup): its own number per type, status list, assignee, due date, thread and
//! attachment names. Everything read is untrusted and cleaned field by field as the JS does, with the same caps and
//! the same coercions. Time and ids come from the [`Env`] the caller passes in (a session replays exactly).
//!
//! The file carries the records in the Info entry `/MarkupCraftRecords` as JSON by page index (`pack_records` /
//! `unpack_records`); `merge_records` joins two copies of the same set by stable ids.

use crate::i18n::{Fill, t, t0};
use crate::js::{parse_date, slice16, str_or_empty, to_iso_s, to_js_string, to_number, trim, truthy};
use crate::model::Env;
use indexmap::{IndexMap, IndexSet};
use serde_json::{Map, Value};

pub const RECORD_TYPES: [&str; 3] = ["rfi", "submittal", "log"];

/// The caps records.js uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub records: usize,
    pub replies: usize,
    pub attachments: usize,
    pub json: usize,
}

pub const LIMITS: Limits = Limits { records: 5000, replies: 1000, attachments: 50, json: 8 * 1024 * 1024 };

const RFI_STATUSES: [&str; 3] = ["Open", "Answered", "Closed"];
const SUBMITTAL_STATUSES: [&str; 6] = ["Open", "In review", "Approved", "Approved as noted", "Revise and resubmit", "Closed"];
const LOG_STATUSES: [&str; 2] = ["Draft", "Final"];

const RFI_DONE: [&str; 2] = ["Answered", "Closed"];
const SUBMITTAL_DONE: [&str; 4] = ["Approved", "Approved as noted", "Revise and resubmit", "Closed"];
const LOG_DONE: [&str; 2] = ["Draft", "Final"];

/// The statuses of a type (`RECORD_STATUSES[type]`), `None` when the type is unknown.
fn record_statuses(typ: &str) -> Option<&'static [&'static str]> {
    match typ {
        "rfi" => Some(&RFI_STATUSES),
        "submittal" => Some(&SUBMITTAL_STATUSES),
        "log" => Some(&LOG_STATUSES),
        _ => None,
    }
}

/// `statusesOf(type)`: the type's list, else the RFI list.
pub fn statuses_of(typ: &str) -> &'static [&'static str] {
    record_statuses(typ).unwrap_or(&RFI_STATUSES)
}

/// Every record status, in `Object.values(RECORD_STATUSES).flat()` order, deduped (the BCF extension schema's
/// `TopicStatus` list adds these after the markup statuses).
pub fn all_record_statuses() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for list in [&RFI_STATUSES[..], &SUBMITTAL_STATUSES[..], &LOG_STATUSES[..]] {
        for s in list {
            if !out.contains(s) {
                out.push(*s);
            }
        }
    }
    out
}

fn done_statuses(typ: &str) -> &'static [&'static str] {
    match typ {
        "rfi" => &RFI_DONE,
        "submittal" => &SUBMITTAL_DONE,
        "log" => &LOG_DONE,
        _ => &[],
    }
}

/// `String(s).toLowerCase().replace(/[^a-z0-9]+/g, '_')`.
fn key_of(s: &str) -> String {
    let l = crate::js::lower(s);
    let mut out = String::new();
    let mut run = false;
    for c in l.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
            run = false;
        } else if !run {
            out.push('_');
            run = true;
        }
    }
    out
}

/// `recordTypeName(type)`.
pub fn record_type_name(typ: &str) -> String {
    if RECORD_TYPES.contains(&typ) { t0(&format!("rec.type.{typ}")) } else { typ.to_string() }
}

/// `recordStatusName(type, s)`.
pub fn record_status_name(typ: &str, s: &str) -> String {
    if record_statuses(typ).is_some_and(|l| l.contains(&s)) { t0(&format!("rec.status.{}", key_of(s))) } else { s.to_string() }
}

/// `String(s).padStart(4, '0')` for a number's `String(n)`.
fn pad4(s: &str) -> String {
    let n = s.chars().count();
    if n >= 4 {
        return s.to_string();
    }
    let mut out = String::new();
    for _ in 0..4usize.saturating_sub(n) {
        out.push('0');
    }
    out.push_str(s);
    out
}

/// `recordNo(r)`: the prefix's word and the number, at least four digits.
pub fn record_no(r: &Record) -> String {
    let prefix = t(&format!("rec.prefix.{}", r.typ), &[]);
    format!("{prefix}-{}", pad4(&crate::js::ns(r.n)))
}

/// One reply of a record's thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordReply {
    pub id: String,
    pub author: String,
    pub date: String,
    pub text: String,
    pub kind: String,
    pub status: String,
}

impl RecordReply {
    /// The reply as stored (cleanRecordReply's key order: id, author, date, text, kind, status).
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), Value::String(self.id.clone()));
        m.insert("author".into(), Value::String(self.author.clone()));
        m.insert("date".into(), Value::String(self.date.clone()));
        m.insert("text".into(), Value::String(self.text.clone()));
        m.insert("kind".into(), Value::String(self.kind.clone()));
        m.insert("status".into(), Value::String(self.status.clone()));
        Value::Object(m)
    }
}

/// A field record as stored (cleanRecord's shape).
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub id: String,
    pub typ: String,
    pub n: f64,
    pub title: String,
    pub text: String,
    pub sheet: String,
    pub at: Option<[f64; 2]>,
    pub status: String,
    pub assignee: String,
    pub due: String,
    pub date: String,
    pub weather: String,
    pub crew: Option<f64>,
    pub author: String,
    pub created: String,
    pub modified: String,
    pub removed: String,
    pub attachments: Vec<String>,
    pub replies: Vec<RecordReply>,
}

fn jnum(x: f64) -> Value {
    serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
}

impl Record {
    /// The record as the JS object (cleanRecord's key order), with `sheet` unless `with_sheet` is false (packRecords).
    pub fn to_map(&self, with_sheet: bool) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("id".into(), Value::String(self.id.clone()));
        m.insert("type".into(), Value::String(self.typ.clone()));
        m.insert("n".into(), jnum(self.n));
        m.insert("title".into(), Value::String(self.title.clone()));
        m.insert("text".into(), Value::String(self.text.clone()));
        if with_sheet {
            m.insert("sheet".into(), Value::String(self.sheet.clone()));
        }
        m.insert(
            "at".into(),
            match self.at {
                Some([x, y]) => Value::Array(vec![jnum(x), jnum(y)]),
                None => Value::Null,
            },
        );
        m.insert("status".into(), Value::String(self.status.clone()));
        m.insert("assignee".into(), Value::String(self.assignee.clone()));
        m.insert("due".into(), Value::String(self.due.clone()));
        m.insert("date".into(), Value::String(self.date.clone()));
        m.insert("weather".into(), Value::String(self.weather.clone()));
        m.insert(
            "crew".into(),
            match self.crew {
                Some(c) => jnum(c),
                None => Value::Null,
            },
        );
        m.insert("author".into(), Value::String(self.author.clone()));
        m.insert("created".into(), Value::String(self.created.clone()));
        m.insert("modified".into(), Value::String(self.modified.clone()));
        m.insert("removed".into(), Value::String(self.removed.clone()));
        m.insert("attachments".into(), Value::Array(self.attachments.iter().map(|s| Value::String(s.clone())).collect()));
        m.insert("replies".into(), Value::Array(self.replies.iter().map(RecordReply::to_value).collect()));
        m
    }

    /// The record as a JSON value (the object of `to_map(true)`).
    pub fn to_value(&self) -> Value {
        Value::Object(self.to_map(true))
    }
}

/// `typeof v === 'string' && /^[A-Za-z0-9._-]{1,80}$/.test(v) ? v : newId()`.
fn id_or(v: Option<&Value>, env: &mut Env) -> String {
    if let Some(s) = v.and_then(Value::as_str)
        && !s.is_empty()
        && s.len() <= 80
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return s.to_string();
    }
    env.new_id()
}

/// `Number.isFinite(v) && Math.abs(v) < 1e7`.
fn fin(x: f64) -> bool {
    x.is_finite() && x.abs() < 1e7
}

/// `Number.isInteger(x)`.
fn is_integer(x: f64) -> bool {
    x.is_finite() && x.fract() == 0.0
}

/// `+v` for a present JSON value (`+undefined` is NaN); `None` = absent.
fn plus(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(x) => to_number(x),
    }
}

/// `String(v ?? '')`.
fn js_str(v: Option<&Value>) -> String {
    str_or_empty(v)
}

/// `v || ''` then `String(...)`.
fn or_empty(v: Option<&Value>) -> String {
    if truthy(v) { v.map(to_js_string).unwrap_or_default() } else { String::new() }
}

/// The characters `plain` drops: `/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g`.
fn plain_drop(c: char) -> bool {
    let o = c as u32;
    o <= 8 || o == 0x0b || o == 0x0c || (0x0e..=0x1f).contains(&o) || o == 0x7f
}

/// `plain(v, max)`: `String(v ?? '')` without the control characters, cut to `max` UTF-16 units.
fn plain(v: Option<&Value>, max: usize) -> String {
    let s = js_str(v);
    let clean: String = s.chars().filter(|c| !plain_drop(*c)).collect();
    slice16(&clean, max)
}

/// `line(v, max)`: `plain` with runs of CR / LF / TAB as one space, trimmed.
fn line(v: Option<&Value>, max: usize) -> String {
    let s = plain(v, max);
    let mut out = String::with_capacity(s.len());
    let mut run = false;
    for c in s.chars() {
        if c == '\r' || c == '\n' || c == '\t' {
            if !run {
                out.push(' ');
                run = true;
            }
        } else {
            out.push(c);
            run = false;
        }
    }
    trim(&out).to_string()
}

/// `^\d{4}-\d{2}-\d{2}$` and a real calendar day.
fn day_ok(s: &str) -> bool {
    let b = s.as_bytes();
    let d = |a: Option<&[u8]>| a.is_some_and(|a| a.iter().all(u8::is_ascii_digit));
    if b.len() != 10 || !(d(b.get(0..4)) && b.get(4) == Some(&b'-') && d(b.get(5..7)) && b.get(7) == Some(&b'-') && d(b.get(8..10))) {
        return false;
    }
    !parse_date(&format!("{s}T12:00:00Z")).is_nan()
}

/// `isoOr(v, fallback)`.
fn iso_or(v: Option<&Value>, fallback: &str) -> String {
    let s = or_empty(v);
    if iso_ok(&s) { s } else { fallback.to_string() }
}

/// `^\d{4}-\d{2}-\d{2}(T[\d:.]+(Z|[+-]\d\d:?\d\d)?)?$` and a real date.
fn iso_ok(s: &str) -> bool {
    if !day_ok(&s.get(..10).unwrap_or("")) {
        return false;
    }
    if s.len() == 10 {
        return true;
    }
    if s.as_bytes().get(10) != Some(&b'T') {
        return false;
    }
    let rest = s.get(11..).unwrap_or("");
    let (time, tz) = if let Some(t) = rest.strip_suffix('Z') {
        (t, 1usize)
    } else {
        let b = rest.as_bytes();
        let try_tz = |n: usize, colon: bool| -> Option<(&str, usize)> {
            if b.len() < n {
                return None;
            }
            let z = b.get(b.len() - n..).unwrap_or(&[]);
            let sign = z.first().copied()?;
            if sign != b'+' && sign != b'-' {
                return None;
            }
            if colon {
                let ok = z.get(1..3).is_some_and(|d| d.iter().all(u8::is_ascii_digit))
                    && z.get(3) == Some(&b':')
                    && z.get(4..6).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
                if ok { Some((rest.get(..b.len() - n).unwrap_or(""), n)) } else { None }
            } else {
                let ok = z.get(1..5).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
                if ok { Some((rest.get(..b.len() - n).unwrap_or(""), n)) } else { None }
            }
        };
        try_tz(6, true).or_else(|| try_tz(5, false)).unwrap_or((rest, 0))
    };
    let _ = tz;
    if time.is_empty() || !time.bytes().all(|c| c.is_ascii_digit() || c == b'.' || c == b':') {
        return false;
    }
    !parse_date(s).is_nan()
}

/// `cleanRecordReply(r, type)`.
pub fn clean_record_reply(r: &Value, typ: &str, env: &mut Env) -> Option<RecordReply> {
    let o = r.as_object()?;
    let kind = if o.get("kind").and_then(Value::as_str) == Some("status") { "status" } else { "comment" };
    let status = if kind == "status" {
        o.get("status").and_then(Value::as_str).filter(|s| statuses_of(typ).contains(s)).unwrap_or("").to_string()
    } else {
        String::new()
    };
    let text = plain(o.get("text"), 20000);
    if kind == "comment" && trim(&text).is_empty() {
        return None;
    }
    if kind == "status" && status.is_empty() {
        return None;
    }
    let date = iso_or(o.get("date"), &env.now_iso());
    let id = id_or(o.get("id"), env);
    Some(RecordReply { id, author: line(o.get("author"), 120), date, text, kind: kind.to_string(), status })
}

/// `cleanRecord(raw)`: a record from anything, null when it cannot be one.
pub fn clean_record(raw: &Value, env: &mut Env) -> Option<Record> {
    let o = raw.as_object()?;
    let typ = o.get("type").and_then(Value::as_str)?;
    if !RECORD_TYPES.contains(&typ) {
        return None;
    }
    let typ = typ.to_string();
    let now = env.now_iso();
    let n = {
        let x = plus(o.get("n"));
        if is_integer(x) && x >= 1.0 && x <= 999999.0 { x } else { 1.0 }
    };
    let at = match o.get("at") {
        Some(Value::Array(a)) if a.len() == 2 => {
            let x = plus(a.first());
            let y = plus(a.get(1));
            if fin(x) && fin(y) { Some([x, y]) } else { None }
        }
        _ => None,
    };
    let mut names: Vec<String> = Vec::new();
    if let Some(Value::Array(list)) = o.get("attachments") {
        for a in list {
            let v = match a {
                Value::String(_) => Some(a),
                _ => a.get("name"),
            };
            let nm = line(v, 160);
            if !nm.is_empty() && !names.iter().any(|x| *x == nm) && names.len() < LIMITS.attachments {
                names.push(nm);
            }
        }
    }
    let mut replies: Vec<RecordReply> = Vec::new();
    let mut seen: IndexSet<String> = IndexSet::new();
    if let Some(Value::Array(list)) = o.get("replies") {
        for x in list.iter().take(LIMITS.replies) {
            if let Some(c) = clean_record_reply(x, &typ, env)
                && seen.insert(c.id.clone())
            {
                replies.push(c);
            }
        }
    }
    let created = iso_or(o.get("created"), &now);
    let modified = iso_or(o.get("modified"), &created);
    let crew = match o.get("crew") {
        None => None,
        Some(v) => {
            let x = to_number(v);
            if is_integer(x) && (0.0..=100000.0).contains(&x) && to_js_string(v) != "" { Some(x) } else { None }
        }
    };
    let status = o
        .get("status")
        .and_then(Value::as_str)
        .filter(|s| statuses_of(&typ).contains(s))
        .unwrap_or(statuses_of(&typ).first().copied().unwrap_or("Open"))
        .to_string();
    let id = id_or(o.get("id"), env);
    replies.sort_by(|a, b| a.date.cmp(&b.date));
    Some(Record {
        id,
        typ: typ.clone(),
        n,
        title: line(o.get("title"), 200),
        text: plain(o.get("text"), 20000),
        sheet: match o.get("sheet") {
            Some(Value::String(s)) => slice16(s, 200),
            _ => String::new(),
        },
        at,
        status,
        assignee: line(o.get("assignee"), 120),
        due: match o.get("due") {
            Some(Value::String(s)) if day_ok(s) => s.clone(),
            _ => String::new(),
        },
        date: if typ == "log" {
            match o.get("date") {
                Some(Value::String(s)) if day_ok(s) => s.clone(),
                _ => String::new(),
            }
        } else {
            String::new()
        },
        weather: if typ == "log" { line(o.get("weather"), 120) } else { String::new() },
        crew: if typ == "log" { crew } else { None },
        author: line(o.get("author"), 120),
        created,
        modified,
        removed: if truthy(o.get("removed")) { iso_or(o.get("removed"), &now) } else { String::new() },
        attachments: names,
        replies,
    })
}

/// `makeRecord(fields, existing)`: a new record with every field present; `n` the next free number of its type
/// among `existing` (all, removed too).
pub fn make_record(fields: &Value, existing: &[Value], env: &mut Env) -> Option<Record> {
    let fo = fields.as_object()?;
    let typ = fo.get("type").and_then(Value::as_str).filter(|t| RECORD_TYPES.contains(t)).unwrap_or("rfi");
    let mut max = 0.0f64;
    for r in existing {
        let Some(ro) = r.as_object() else { continue };
        if ro.get("type").and_then(Value::as_str) == Some(typ) {
            let n = plus(ro.get("n"));
            if n > max {
                max = n;
            }
        }
    }
    let now = env.now_iso();
    let day = slice16(&now, 10);
    let mut m = Map::new();
    m.insert("date".into(), Value::String(if typ == "log" { day } else { String::new() }));
    for (k, v) in fo {
        m.insert(k.clone(), v.clone());
    }
    m.insert("type".into(), Value::String(typ.to_string()));
    m.insert(
        "n".into(),
        match fo.get("n") {
            Some(v) if truthy(Some(v)) => v.clone(),
            _ => jnum(max + 1.0),
        },
    );
    let id = match fo.get("id") {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => Value::String(env.new_id()),
    };
    m.insert("id".into(), id);
    let created = match fo.get("created") {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => Value::String(now.clone()),
    };
    m.insert("created".into(), created.clone());
    let modified = match fo.get("modified") {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => created,
    };
    m.insert("modified".into(), modified);
    m.insert("removed".into(), Value::String(String::new()));
    clean_record(&Value::Object(m), env)
}

/// Is the due date past and the record still waiting on someone? `today` = YYYY-MM-DD.
pub fn is_overdue(r: &Record, today: &str) -> bool {
    r.removed.is_empty() && !r.due.is_empty() && r.due.as_str() < today && !done_statuses(&r.typ).contains(&r.status.as_str())
}

/// `isDone(r)`.
pub fn is_done(r: &Record) -> bool {
    done_statuses(&r.typ).contains(&r.status.as_str())
}

/// `assignedTo(r, name)`: names compare without case or surrounding space; an empty name matches nothing.
pub fn assigned_to(r: &Record, name: &str) -> bool {
    let a = crate::js::lower(trim(&r.assignee));
    let n = crate::js::lower(trim(name));
    !a.is_empty() && !n.is_empty() && a == n
}

/// The filter object of `filterRecords` (the JS `f`), kept loose so a partial object can be passed.
pub fn filter_of(f: &Value) -> Option<&Map<String, Value>> {
    f.as_object()
}

/// The log view: filter and sort by type then number. `me` = the person's name, `today` = YYYY-MM-DD.
pub fn filter_records(list: &[Record], f: &Value, me: &str, today: &str) -> Vec<Record> {
    let empty = Map::new();
    let fo = f.as_object().unwrap_or(&empty);
    let week = {
        let t = parse_date(&format!("{today}T12:00:00Z"));
        let iso = to_iso_s(t + 7.0 * 86400000.0).unwrap_or_default();
        slice16(&iso, 10)
    };
    let q = crate::js::lower(trim(&or_empty(fo.get("q")))).to_string();
    let mut out: Vec<Record> = list
        .iter()
        .filter(|r| {
            if !r.removed.is_empty() {
                return false;
            }
            if let Some(v) = fo.get("type")
                && truthy(Some(v))
                && v != &Value::String(r.typ.clone())
            {
                return false;
            }
            if let Some(v) = fo.get("status")
                && truthy(Some(v))
                && v != &Value::String(r.status.clone())
            {
                return false;
            }
            if let Some(v) = fo.get("sheet")
                && truthy(Some(v))
                && v != &Value::String(r.sheet.clone())
            {
                return false;
            }
            if fo.get("mine").is_some_and(|v| truthy(Some(v))) && !assigned_to(r, me) {
                return false;
            }
            match fo.get("due").and_then(Value::as_str) {
                Some("overdue") if !is_overdue(r, today) => return false,
                Some("week") => {
                    if !(!r.due.is_empty() && r.due.as_str() >= today && r.due.as_str() <= week.as_str() && !is_done(r)) {
                        return false;
                    }
                }
                Some("none") if !r.due.is_empty() => return false,
                Some("set") if r.due.is_empty() => return false,
                _ => {}
            }
            if !q.is_empty() {
                let mut parts = vec![record_no(r), r.title.clone(), r.text.clone(), r.assignee.clone(), r.weather.clone()];
                parts.extend(r.attachments.iter().cloned());
                if !crate::js::lower(&parts.join("\n")).contains(&q) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();
    let idx = |t: &str| RECORD_TYPES.iter().position(|x| *x == t).unwrap_or(usize::MAX);
    out.sort_by(|a, b| idx(&a.typ).cmp(&idx(&b.typ)).then(a.n.partial_cmp(&b.n).unwrap_or(std::cmp::Ordering::Equal)));
    out
}

// ---- in the file ----

/// The records of one file as JSON text for Info `/MarkupCraftRecords`: `page_of(sheet)` → page index or -1.
/// `None` when there is nothing to keep.
pub fn pack_records(records: &[Record], page_of: &dyn Fn(&str) -> f64) -> Option<String> {
    let mut out: Vec<Value> = Vec::new();
    for r in records {
        let page = page_of(&r.sheet);
        if !(page >= 0.0) {
            continue;
        }
        let mut m = r.to_map(false);
        m.insert("page".into(), jnum(page));
        out.push(Value::Object(m));
    }
    if out.is_empty() {
        return None;
    }
    let mut top = Map::new();
    top.insert("v".into(), jnum(1.0));
    top.insert("records".into(), Value::Array(out));
    Some(crate::json::stringify(&Value::Object(top)))
}

/// Records out of Info text: untrusted. Each with its `page`, `sheet` left empty for the caller to map.
pub fn unpack_records(text: &str, page_count: usize, env: &mut Env) -> Vec<(Record, f64)> {
    if text.is_empty() || text.len() > LIMITS.json {
        return Vec::new();
    }
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let Some(root) = v.as_object() else { return Vec::new() };
    if root.get("v").and_then(Value::as_f64) != Some(1.0) {
        return Vec::new();
    }
    let Some(Value::Array(list)) = root.get("records") else { return Vec::new() };
    let mut out: Vec<(Record, f64)> = Vec::new();
    let mut ids: IndexSet<String> = IndexSet::new();
    for raw in list.iter().take(LIMITS.records) {
        let page = match raw.get("page").and_then(Value::as_f64) {
            Some(p) if is_integer(p) => p,
            _ => -1.0,
        };
        let count = page_count as f64;
        if !(page >= 0.0 && page < count) {
            continue;
        }
        let Some(r) = clean_record(raw, env) else { continue };
        if !ids.insert(r.id.clone()) {
            continue;
        }
        out.push((r, page));
    }
    out
}

// ---- merging two copies of a set (offline tablets) ----

fn later(a: &str, b: &str) -> String {
    if a >= b { a.to_string() } else { b.to_string() }
}

/// When a record last changed, counting its removal and its newest reply.
fn stamp(r: &Record) -> String {
    let last = r.replies.last().map_or(String::new(), |x| x.date.clone());
    later(&later(&r.modified, &r.removed), &last)
}

/// What a merge did.
#[derive(Debug, Clone, Default)]
pub struct MergeResult {
    pub records: Vec<Record>,
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub renumbered: Vec<Renumber>,
    pub kept: usize,
}

/// A record whose number was moved off a clash.
#[derive(Debug, Clone, PartialEq)]
pub struct Renumber {
    pub id: String,
    pub from: f64,
    pub to: f64,
}

fn numkey(typ: &str, n: f64) -> String {
    format!("{typ}:{}", crate::js::ns(n))
}

/// Join `incoming` (records read from another copy of the set) into `local`, by stable id. **/
pub fn merge_records(local: &[Record], incoming: &[Value], env: &mut Env) -> MergeResult {
    let mut by_id: IndexMap<String, Record> = IndexMap::new();
    for r in local {
        by_id.insert(r.id.clone(), r.clone());
    }
    let mut added: Vec<String> = Vec::new();
    let mut changed: Vec<String> = Vec::new();
    let mut kept = 0usize;
    for raw in incoming {
        let Some(inc) = clean_record(raw, env) else { continue };
        let Some(mine) = by_id.get(&inc.id).cloned() else {
            by_id.insert(inc.id.clone(), inc.clone());
            added.push(inc.id);
            continue;
        };
        let theirs_newer = stamp(&inc) > stamp(&mine);
        let base = if theirs_newer { inc.clone() } else { mine.clone() };
        let mut replies: IndexMap<String, RecordReply> = IndexMap::new();
        for r in mine.replies.iter().chain(inc.replies.iter()) {
            if !replies.contains_key(&r.id) {
                replies.insert(r.id.clone(), r.clone());
            }
        }
        let mut reply_v: Vec<RecordReply> = replies.into_values().collect();
        reply_v.sort_by(|a, b| a.date.cmp(&b.date));
        let mut attachments: Vec<String> = Vec::new();
        for a in mine.attachments.iter().chain(inc.attachments.iter()) {
            if !attachments.contains(a) {
                attachments.push(a.clone());
            }
        }
        attachments.truncate(LIMITS.attachments);
        let created = if mine.created < inc.created { mine.created.clone() } else { inc.created.clone() };
        let modified = if mine.modified >= inc.modified { mine.modified.clone() } else { inc.modified.clone() };
        let mut merged = base;
        merged.replies = reply_v;
        merged.attachments = attachments;
        merged.created = created;
        merged.modified = modified;
        if merged.sheet.is_empty() {
            merged.sheet = mine.sheet.clone();
        }
        if crate::json::stringify(&merged.to_value()) == crate::json::stringify(&mine.to_value()) {
            kept = kept.saturating_add(1);
            continue;
        }
        by_id.insert(inc.id.clone(), merged);
        changed.push(inc.id);
    }
    let mut records: Vec<Record> = by_id.into_values().collect();
    let mut taken: IndexMap<String, usize> = IndexMap::new();
    for r in &records {
        let k = numkey(&r.typ, r.n);
        let c = taken.get(&k).copied().unwrap_or(0).saturating_add(1);
        taken.insert(k, c);
    }
    let mut used: IndexSet<String> = records.iter().map(|r| numkey(&r.typ, r.n)).collect();
    let mut renumbered: Vec<Renumber> = Vec::new();
    for r in &mut records {
        let k = numkey(&r.typ, r.n);
        if taken.get(&k).copied().unwrap_or(0) < 2 || !added.contains(&r.id) {
            continue;
        }
        let mut n = r.n;
        while used.contains(&numkey(&r.typ, n)) {
            n += 1.0;
        }
        renumbered.push(Renumber { id: r.id.clone(), from: r.n, to: n });
        if let Some(c) = taken.get_mut(&k) {
            *c = c.saturating_sub(1);
        }
        r.n = n;
        used.insert(numkey(&r.typ, n));
    }
    MergeResult { records, added, changed, renumbered, kept }
}

// ---- exports ----

fn day_of(iso: &str) -> String {
    if iso.is_empty() { String::new() } else { slice16(iso, 10) }
}

/// What `sheetOf(r)` answers for the CSV rows.
#[derive(Debug, Clone, Default)]
pub struct SheetRef {
    pub title: String,
    pub file: String,
    pub page: Option<f64>,
}

const RCSV: [&str; 20] = [
    "no",
    "type",
    "sheet",
    "file",
    "page",
    "title",
    "text",
    "status",
    "assignee",
    "due",
    "overdue",
    "date",
    "weather",
    "crew",
    "attachments",
    "author",
    "created",
    "modified",
    "replies",
    "last_reply",
];

/// The CSV rows of the records (removed ones left out).
pub fn record_rows(records: &[Record], sheet_of: &dyn Fn(&Record) -> SheetRef, today: &str) -> Vec<Vec<String>> {
    let head: Vec<String> = RCSV.iter().map(|k| t(&format!("rcsv.{k}"), &[])).collect();
    let mut rows: Vec<Vec<String>> = vec![head];
    let mut live: Vec<&Record> = records.iter().filter(|r| r.removed.is_empty()).collect();
    let idx = |t: &str| RECORD_TYPES.iter().position(|x| *x == t).unwrap_or(usize::MAX);
    live.sort_by(|a, b| idx(&a.typ).cmp(&idx(&b.typ)).then(a.n.partial_cmp(&b.n).unwrap_or(std::cmp::Ordering::Equal)));
    for r in live {
        let s = sheet_of(r);
        let last = r.replies.last();
        rows.push(vec![
            record_no(r),
            record_type_name(&r.typ),
            s.title,
            s.file,
            s.page.map_or(String::new(), crate::js::ns),
            r.title.clone(),
            r.text.clone(),
            record_status_name(&r.typ, &r.status),
            r.assignee.clone(),
            r.due.clone(),
            if is_overdue(r, today) { t("csv.yes", &[]) } else { String::new() },
            r.date.clone(),
            r.weather.clone(),
            r.crew.map_or(String::new(), crate::js::ns),
            r.attachments.join("; "),
            r.author.clone(),
            day_of(&r.created),
            day_of(&r.modified),
            r.replies.len().to_string(),
            last.map_or(String::new(), |l| if l.author.is_empty() { l.text.clone() } else { format!("{}: {}", l.author, l.text) }),
        ]);
    }
    rows
}

/// A record as the topic data bcf.js writes.
pub fn record_topic(r: &Record, sheet_title: &str, sheet_file: &str) -> Value {
    let what = if r.title.is_empty() { record_no(r) } else { format!("{} {}", record_no(r), r.title) };
    let mut facts: Vec<String> = Vec::new();
    if r.typ == "log" {
        if !r.date.is_empty() {
            facts.push(t("rec.bcf.date", &[("date", Fill::from(r.date.as_str()))]));
        }
        if !r.weather.is_empty() {
            facts.push(t("rec.bcf.weather", &[("weather", Fill::from(r.weather.as_str()))]));
        }
        if let Some(c) = r.crew {
            facts.push(t("rec.bcf.crew", &[("n", Fill::N(c))]));
        }
    }
    let mut parts: Vec<String> = Vec::new();
    if !r.text.is_empty() {
        parts.push(r.text.clone());
    }
    parts.extend(facts);
    if !r.attachments.is_empty() {
        parts.push(t("rec.bcf.attachments", &[("names", Fill::from(r.attachments.join(", ")))]));
    }
    if !sheet_title.is_empty() {
        if !sheet_file.is_empty() {
            parts.push(t("bcf.desc.sheet_file", &[("sheet", Fill::from(sheet_title)), ("file", Fill::from(sheet_file))]));
        } else {
            parts.push(t("bcf.desc.sheet", &[("sheet", Fill::from(sheet_title))]));
        }
    }
    let description: Vec<String> = parts.into_iter().filter(|s| !s.is_empty()).collect();
    let replies: Vec<Value> = r.replies.iter().filter(|x| x.kind == "comment").map(RecordReply::to_value).collect();
    let mut labels: Vec<String> = Vec::new();
    if !r.typ.is_empty() {
        labels.push(record_type_name(&r.typ));
    }
    if !sheet_title.is_empty() {
        labels.push(sheet_title.to_string());
    }
    let mut m = Map::new();
    m.insert("id".into(), Value::String(r.id.clone()));
    m.insert("kind".into(), Value::String(r.typ.clone()));
    m.insert("what".into(), Value::String(what));
    m.insert("status".into(), Value::String(r.status.clone()));
    m.insert("created".into(), Value::String(r.created.clone()));
    m.insert("modified".into(), Value::String(r.modified.clone()));
    m.insert("author".into(), Value::String(r.author.clone()));
    m.insert("due".into(), Value::String(r.due.clone()));
    m.insert("assignee".into(), Value::String(r.assignee.clone()));
    m.insert("description".into(), Value::String(description.join("\n")));
    m.insert("replies".into(), Value::Array(replies));
    m.insert("labels".into(), Value::Array(labels.into_iter().map(Value::String).collect()));
    Value::Object(m)
}
