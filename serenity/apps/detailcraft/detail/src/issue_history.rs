//! issuelog/history.js (0.10 BK.46/BK.48, part 1): the one issue history shared by the apps — revision letters and
//! numbered codes, FNV-1a text prints (stable JSON), sheet/element prints, cleaning of untrusted history and records,
//! element-print packing/unpacking/comparison, issue planning/addition/removal, changes since an issue, record
//! references/insertion/removal/filtering.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::collapsible_if
)]

use serde_json::{Map, Value, json};

pub const FORMAT: &str = "cadcraft-issues";
pub const VERSION: i64 = 1;
pub const PURPOSES: [&str; 6] = ["information", "concept", "submission", "tender", "construction", "record"];
pub const RECORD_KINDS: [&str; 6] = ["instruction", "shop-drawing", "markup", "linked-model", "cloud", "note"];
pub const RECORD_STATES: [&str; 6] = ["open", "answered", "approved", "approved-as-noted", "revise", "closed"];
pub const REF_PREFIX: [(&str, &str); 6] =
    [("instruction", "SI"), ("shop-drawing", "SD"), ("markup", "MK"), ("linked-model", "LM"), ("cloud", "RC"), ("note", "N")];
pub const LIMITS_ISSUES: usize = 500;
pub const LIMITS_SHEETS: usize = 2000;
pub const LIMITS_RECORDS: usize = 5000;
pub const LIMITS_ELEMENTS: usize = 60000;
pub const LIMITS_TEXT: usize = 2000;
pub const LIMITS_IDS: usize = 500;
const LETTERS: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";

/// `LIMITS` as JSON.
pub fn limits() -> Value {
    json!({ "issues": LIMITS_ISSUES, "sheets": LIMITS_SHEETS, "records": LIMITS_RECORDS, "elements": LIMITS_ELEMENTS, "text": LIMITS_TEXT, "ids": LIMITS_IDS })
}

fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn str_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{v}") }
}
fn js_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(if let Some(i) = n.as_i64() { i.to_string() } else { str_num(n.as_f64().unwrap_or(0.0)) }),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}
fn js_numberish(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.0),
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}
fn clean_str(v: Option<&Value>, n: usize) -> String {
    let Some(x) = v.and_then(js_str) else { return String::new() };
    let cleaned: String = x
        .chars()
        .filter(|c| {
            let c = *c as u32;
            !((c <= 0x08) || c == 0x0b || c == 0x0c || (0x0e..=0x1f).contains(&c) || c == 0x2028 || c == 0x2029)
        })
        .collect();
    cleaned.trim().chars().take(n).collect()
}
fn is_day(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[7] == b'-'
        && b[8..10].iter().all(u8::is_ascii_digit)
}
fn day(v: Option<&Value>) -> String {
    let s = v.and_then(js_str).unwrap_or_default();
    if is_day(&s) { s } else { String::new() }
}
fn id_ok(v: Option<&Value>) -> String {
    let Some(s) = v.and_then(js_str) else { return String::new() };
    if s.is_empty() || s.chars().count() > 80 || !s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '$' | '-')) {
        return String::new();
    }
    s
}
fn id_ok_str(v: &str) -> String {
    id_ok(Some(&json!(v)))
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `nextRev(rev)`: letters skip I/O; after Z comes AA; a numbered revision ('P1', '03') counts up.
pub fn next_rev(rev: &str) -> String {
    let r = rev.to_uppercase();
    if r.is_empty() {
        return "A".to_string();
    }
    // /^([A-Z]*?)(\d+)$/
    let bytes = r.as_bytes();
    let first_digit = bytes.iter().position(|b| b.is_ascii_digit());
    if let Some(fd) = first_digit {
        if bytes[..fd].iter().all(u8::is_ascii_uppercase) && bytes[fd..].iter().all(u8::is_ascii_digit) {
            let prefix = &r[..fd];
            let digits = &r[fd..];
            let num: u64 = digits.parse().unwrap_or(0);
            let next = num + 1;
            return format!("{prefix}{:0width$}", next, width = digits.len());
        }
    }
    let digits: Vec<i32> = r.chars().map(|c| LETTERS.chars().position(|l| l == c).map(|i| i as i32).unwrap_or(-1)).collect();
    if digits.iter().any(|d| *d < 0) {
        return "A".to_string();
    }
    let last = LETTERS.len() as i32 - 1;
    let mut ds: Vec<i32> = digits;
    let mut i = ds.len() as i32 - 1;
    while i >= 0 && ds[i as usize] == last {
        ds[i as usize] = 0;
        i -= 1;
    }
    if i < 0 {
        ds.insert(0, 0);
    } else {
        ds[i as usize] += 1;
    }
    ds.iter().filter_map(|d| LETTERS.chars().nth(*d as usize)).collect()
}

fn base36(mut v: u32) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if v == 0 {
        return "0".to_string();
    }
    let mut out = Vec::new();
    while v > 0 {
        out.push(D[(v % 36) as usize]);
        v /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}
/// `textPrint(text)`: FNV-1a 32-bit over UTF-16 units, base 36.
pub fn text_print(text: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for u in text.encode_utf16() {
        h ^= u as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    base36(h)
}
fn json_string(s: &str) -> String {
    serde_json::to_string(&Value::String(s.to_string())).unwrap_or_else(|_| "\"\"".to_string())
}
/// Stable JSON (keys sorted recursively) like the reference's `stable()`.
fn stable(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                str_num(n.as_f64().unwrap_or(0.0))
            }
        }
        Value::String(s) => json_string(s),
        Value::Array(a) => format!("[{}]", a.iter().map(stable).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            // serde_json Map preserves insertion order; sort keys for the stable print
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            let parts: Vec<String> =
                keys.iter().map(|k| format!("{}:{}", json_string(k), stable(o.get(*k).unwrap_or(&Value::Null)))).collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}
/// `sheetPrint(sheet, parts)`: what defines the sheet plus the sorted prints of its parts.
pub fn sheet_print(sheet: &Value, parts: &[String]) -> String {
    let mut p: Vec<String> = parts.to_vec();
    p.sort();
    text_print(&format!("{}|{}", stable(sheet), p.join(",")))
}
fn prec6(v: f64) -> f64 {
    if !v.is_finite() {
        return v;
    }
    // Number(v.toPrecision(6))
    let s = format!("{:.5e}", v);
    s.parse::<f64>().unwrap_or(v)
}
fn round_shape(v: &Value) -> Value {
    match v {
        Value::Number(n) => json!(prec6(n.as_f64().unwrap_or(0.0))),
        Value::Array(a) => Value::Array(a.iter().map(round_shape).collect()),
        other => other.clone(),
    }
}
/// `elementPrint(props, shape)` → `{ p, g }`.
pub fn element_print(props: &Value, shape: &Value) -> Value {
    json!({ "p": text_print(&stable(props)), "g": text_print(&stable(&round_shape(shape))) })
}

fn clean_scope(s: Option<&Value>) -> Value {
    let Some(Value::Object(o)) = s else { return Value::Null };
    let all = o.get("all").map(truthy).unwrap_or(false);
    let storeys: Vec<Value> = o
        .get("storeys")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(200).map(|x| id_ok(Some(x))).filter(|s| !s.is_empty()).map(|s| json!(s)).collect())
        .unwrap_or_default();
    let classes: Vec<Value> = o
        .get("classes")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(100).map(|x| clean_str(Some(x), 60)).filter(|s| !s.is_empty()).map(|s| json!(s)).collect())
        .unwrap_or_default();
    json!({ "all": all, "storeys": storeys, "classes": classes })
}
fn clean_sheet(s: &Value) -> Option<Value> {
    let id = id_ok(s.get("id"));
    if id.is_empty() {
        return None;
    }
    let state = match s.get("state").and_then(Value::as_str) {
        Some(x) if ["first", "revised", "unchanged"].contains(&x) => x,
        _ => "first",
    };
    Some(json!({
        "id": id, "number": clean_str(s.get("number"), 40), "title": clean_str(s.get("title"), 160),
        "rev": clean_str(s.get("rev"), 12), "hash": clean_str(s.get("hash"), 40), "def": clean_str(s.get("def"), 40),
        "state": state, "scope": clean_scope(s.get("scope"))
    }))
}
fn clean_file(f: Option<&Value>) -> Value {
    let Some(Value::Object(o)) = f else { return Value::Null };
    let name = clean_str(o.get("name"), 200);
    if name.is_empty() {
        return Value::Null;
    }
    let bytes_raw = o.get("bytes").map(js_numberish).unwrap_or(f64::NAN);
    let bytes = if bytes_raw.is_finite() { 0f64.max(js_round(bytes_raw)) } else { 0.0 };
    let sha = o.get("sha256").and_then(Value::as_str).unwrap_or("");
    let sha_ok = sha.len() == 64 && sha.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
    json!({ "name": name, "bytes": if bytes == bytes.trunc() { json!(bytes as i64) } else { json!(bytes) }, "sha256": if sha_ok { sha.to_string() } else { String::new() } })
}
fn clean_issue(x: &Value) -> Option<Value> {
    let id = id_ok(x.get("id"));
    if id.is_empty() {
        return None;
    }
    let code = {
        let c = clean_str(x.get("code"), 12);
        if c.is_empty() { "A".to_string() } else { c }
    };
    let purpose = match x.get("purpose").and_then(Value::as_str) {
        Some(p) if PURPOSES.contains(&p) => p.to_string(),
        _ => "information".to_string(),
    };
    let mut seen: Vec<String> = Vec::new();
    let mut sheets: Vec<Value> = Vec::new();
    if let Some(arr) = x.get("sheets").and_then(Value::as_array) {
        for s in arr.iter().take(LIMITS_SHEETS) {
            if let Some(cs) = clean_sheet(s) {
                let sid = cs.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                if seen.contains(&sid) {
                    continue;
                }
                seen.push(sid);
                sheets.push(cs);
            }
        }
    }
    let el_raw = x.get("elements").map(js_numberish).unwrap_or(f64::NAN);
    let elements = if el_raw.is_finite() { 0f64.max(js_round(el_raw)) } else { 0.0 };
    Some(json!({
        "id": id, "code": code, "purpose": purpose, "name": clean_str(x.get("name"), 160),
        "date": day(x.get("date")), "by": clean_str(x.get("by"), 120), "note": clean_str(x.get("note"), LIMITS_TEXT),
        "app": clean_str(x.get("app"), 40), "stage": clean_str(x.get("stage"), 40),
        "sheets": sheets,
        "elements": if elements == elements.trunc() { json!(elements as i64) } else { json!(elements) },
        "snapshot": clean_file(x.get("snapshot"))
    }))
}
/// `cleanRecord(raw)`.
pub fn clean_record(x: &Value) -> Option<Value> {
    let id = id_ok(x.get("id"));
    let kind = x.get("kind").and_then(Value::as_str).unwrap_or("");
    if id.is_empty() || !RECORD_KINDS.contains(&kind) {
        return None;
    }
    let status = match x.get("status").and_then(Value::as_str) {
        Some(s) if RECORD_STATES.contains(&s) => s.to_string(),
        _ => "open".to_string(),
    };
    let sheets: Vec<Value> = x
        .get("sheets")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(200).map(|s| clean_str(Some(s), 40)).filter(|s| !s.is_empty()).map(|s| json!(s)).collect())
        .unwrap_or_default();
    let elements: Vec<Value> = x
        .get("elements")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(LIMITS_IDS).map(|s| id_ok(Some(s))).filter(|s| !s.is_empty()).map(|s| json!(s)).collect())
        .unwrap_or_default();
    Some(json!({
        "id": id, "kind": kind, "issue": id_ok(x.get("issue")), "ref": clean_str(x.get("ref"), 40),
        "title": clean_str(x.get("title"), 200), "date": day(x.get("date")), "by": clean_str(x.get("by"), 120),
        "note": clean_str(x.get("note"), LIMITS_TEXT), "status": status, "sheets": sheets, "elements": elements,
        "rev": clean_str(x.get("rev"), 12), "link": clean_str(x.get("link"), 500), "file": clean_file(x.get("file")),
        "app": clean_str(x.get("app"), 40), "target": clean_str(x.get("target"), 120), "at": clean_str(x.get("at"), 40)
    }))
}
/// `emptyHistory()`.
pub fn empty_history() -> Value {
    json!({ "format": FORMAT, "version": VERSION, "issues": [], "records": [] })
}
/// `cleanHistory(raw)`.
pub fn clean_history(raw: &Value) -> Value {
    let mut h = empty_history();
    let Some(_) = raw.as_object() else { return h };
    let mut seen: Vec<String> = Vec::new();
    let mut issues: Vec<Value> = Vec::new();
    if let Some(arr) = raw.get("issues").and_then(Value::as_array) {
        for x in arr.iter().take(LIMITS_ISSUES) {
            if let Some(cx) = clean_issue(x) {
                let id = cx.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                if !seen.contains(&id) {
                    seen.push(id);
                    issues.push(cx);
                }
            }
        }
    }
    let mut seen_r: Vec<String> = Vec::new();
    let mut records: Vec<Value> = Vec::new();
    if let Some(arr) = raw.get("records").and_then(Value::as_array) {
        for x in arr.iter().take(LIMITS_RECORDS) {
            if let Some(cx) = clean_record(x) {
                let id = cx.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                if !seen_r.contains(&id) {
                    seen_r.push(id);
                    records.push(cx);
                }
            }
        }
    }
    h["issues"] = json!(issues);
    h["records"] = json!(records);
    h
}

/// `packPrints(map)`: Map(guid → { p, g, c, s }) → one text.
pub fn pack_prints(map: &Value) -> String {
    let Some(obj) = map.as_object() else { return String::new() };
    if obj.is_empty() {
        return String::new();
    }
    let word = |v: Option<&Value>| -> String {
        clean_str(v, 60)
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '$' | '-') { c } else { '_' })
            .collect()
    };
    let mut cls: Vec<String> = Vec::new();
    let mut sto: Vec<String> = Vec::new();
    let mut rows: Vec<String> = Vec::new();
    for (g, e) in obj {
        if !id_ok_str(g).is_empty() && rows.len() < LIMITS_ELEMENTS {
            let cw = word(e.get("c"));
            let sw = word(e.get("s"));
            let ci = cls.iter().position(|x| *x == cw).unwrap_or_else(|| {
                cls.push(cw.clone());
                cls.len() - 1
            });
            let si = sto.iter().position(|x| *x == sw).unwrap_or_else(|| {
                sto.push(sw.clone());
                sto.len() - 1
            });
            rows.push(format!("{g} {} {} {ci} {si}", word(e.get("p")), word(e.get("g"))));
        }
    }
    format!("{}|{}|{}", cls.join(","), sto.join(","), rows.join(";"))
}
/// `unpackPrints(text)`: one text → Map(guid → { p, g, c, s }).
pub fn unpack_prints(text: &str) -> Value {
    let a: Vec<&str> = text.split('|').collect();
    if a.len() != 3 {
        return json!({});
    }
    let cls: Vec<&str> = a[0].split(',').collect();
    let sto: Vec<&str> = a[1].split(',').collect();
    let mut out = Map::new();
    for line in a[2].split(';') {
        let f: Vec<&str> = line.split(' ').collect();
        if f.len() != 5 || id_ok_str(f[0]).is_empty() || out.len() >= LIMITS_ELEMENTS {
            continue;
        }
        let ci: usize = f[3].parse().unwrap_or(usize::MAX);
        let si: usize = f[4].parse().unwrap_or(usize::MAX);
        if out.contains_key(f[0]) {
            continue;
        }
        out.insert(
            f[0].to_string(),
            json!({ "p": f[1], "g": f[2], "c": cls.get(ci).copied().unwrap_or(""), "s": sto.get(si).copied().unwrap_or("") }),
        );
    }
    Value::Object(out)
}
/// `comparePrints(old, now)` → { added, removed, changed, same }.
pub fn compare_prints(old: Option<&Value>, now: Option<&Value>) -> Value {
    let mut added: Vec<Value> = Vec::new();
    let mut removed: Vec<Value> = Vec::new();
    let mut changed: Vec<Value> = Vec::new();
    let mut same = 0i64;
    let empty = Map::new();
    let old_o = old.and_then(Value::as_object).unwrap_or(&empty);
    let now_o = now.and_then(Value::as_object).unwrap_or(&empty);
    for (g, a) in old_o {
        let Some(b) = now_o.get(g) else {
            removed.push(json!(g));
            continue;
        };
        let props = a.get("p") != b.get("p");
        let shape = a.get("g") != b.get("g");
        if props || shape {
            changed.push(json!({ "guid": g, "props": props, "shape": shape }));
        } else {
            same += 1;
        }
    }
    for g in now_o.keys() {
        if !old_o.contains_key(g) {
            added.push(json!(g));
        }
    }
    json!({ "added": added, "removed": removed, "changed": changed, "same": same })
}
fn in_scope(scope: &Value, e: &Value) -> bool {
    let Some(so) = scope.as_object() else { return false };
    let Some(eo) = e.as_object() else { return false };
    if so.get("all").map(truthy).unwrap_or(false) {
        return true;
    }
    let es = eo.get("s").and_then(Value::as_str).unwrap_or("");
    let ec = eo.get("c").and_then(Value::as_str).unwrap_or("");
    let has =
        |key: &str, val: &str| so.get(key).and_then(Value::as_array).map(|a| a.iter().any(|x| x.as_str() == Some(val))).unwrap_or(false);
    has("storeys", es) || has("classes", ec)
}

/// `lastIssueOf(history, sheetId, before)` → { issue, sheet } or null.
pub fn last_issue_of(history: &Value, sheet_id: &str, before: Option<&str>) -> Value {
    let issues = history.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let end: isize = match before {
        Some(b) => issues.iter().position(|x| x.get("id").and_then(Value::as_str) == Some(b)).map(|i| i as isize).unwrap_or(-1),
        None => issues.len() as isize,
    };
    let mut i = if end < 0 { issues.len() as isize } else { end } - 1;
    while i >= 0 {
        let iss = &issues[i as usize];
        if let Some(sh) = iss
            .get("sheets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|s| s.get("id").and_then(Value::as_str) == Some(sheet_id))
        {
            return json!({ "issue": iss, "sheet": sh });
        }
        i -= 1;
    }
    Value::Null
}
/// `sheetRev(history, sheetId)`.
pub fn sheet_rev(history: &Value, sheet_id: &str) -> String {
    let last = last_issue_of(history, sheet_id, None);
    last.pointer("/sheet/rev").and_then(Value::as_str).unwrap_or("").to_string()
}
/// `nextCode(history)`.
pub fn next_code(history: &Value) -> String {
    let issues = history.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let code = issues.last().and_then(|i| i.get("code")).and_then(Value::as_str).unwrap_or("");
    next_rev(code)
}
/// `planIssue(history, opts)`: a new issue worked out against the history.
pub fn plan_issue(history: &Value, opts: &Value) -> Value {
    let c = {
        let s = clean_str(opts.get("code"), 12);
        if s.is_empty() { next_code(history) } else { s }
    };
    let sheets_in = opts.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut out_sheets: Vec<Value> = Vec::new();
    for s in &sheets_in {
        let sid = s.get("id").and_then(Value::as_str).unwrap_or("");
        let last = last_issue_of(history, sid, None);
        let last_sheet = last.get("sheet").cloned().unwrap_or(Value::Null);
        let last_hash = last_sheet.get("hash").and_then(Value::as_str);
        let cur_hash = s.get("hash").and_then(Value::as_str);
        let state = if last.is_null() {
            "first"
        } else if last_hash != cur_hash {
            "revised"
        } else {
            "unchanged"
        };
        let rev = if state == "unchanged" { last_sheet.get("rev").cloned().unwrap_or(json!("")) } else { json!(c) };
        let def = s.get("def").cloned().unwrap_or(json!(""));
        let def = if def.is_null() { json!("") } else { def };
        let scope = match s.get("scope") {
            Some(v) if !v.is_null() && truthy(v) => v.clone(),
            _ => Value::Null,
        };
        out_sheets.push(json!({
            "id": sid, "number": s.get("number").cloned().unwrap_or(Value::Null),
            "title": s.get("title").cloned().unwrap_or(Value::Null),
            "hash": s.get("hash").cloned().unwrap_or(Value::Null), "def": def, "scope": scope, "state": state, "rev": rev
        }));
    }
    let id_in = opts.get("id").cloned().unwrap_or(Value::Null);
    let id = match id_in.as_str() {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => {
            let date = opts.get("date").and_then(Value::as_str).unwrap_or("");
            let name = opts.get("name").and_then(Value::as_str).unwrap_or("");
            let issues_len = history.get("issues").and_then(Value::as_array).map_or(0, Vec::len);
            let hash_list = out_sheets
                .iter()
                .map(|s| {
                    format!("{}{}", s.get("id").and_then(Value::as_str).unwrap_or(""), s.get("hash").and_then(Value::as_str).unwrap_or(""))
                })
                .collect::<Vec<_>>()
                .join(",");
            format!("i{}", text_print(&format!("{c}|{date}|{name}|{issues_len}|{hash_list}")))
        }
    };
    let purpose = opts.get("purpose").cloned().unwrap_or(json!("information"));
    let purpose = if purpose.as_str().is_some_and(|p| PURPOSES.contains(&p)) { purpose } else { json!("information") };
    let mut obj = Map::new();
    obj.insert("id".into(), json!(id));
    obj.insert("code".into(), json!(c));
    obj.insert("purpose".into(), purpose);
    obj.insert("name".into(), opts.get("name").cloned().unwrap_or(json!("")));
    obj.insert("date".into(), opts.get("date").cloned().unwrap_or(json!("")));
    obj.insert("by".into(), opts.get("by").cloned().unwrap_or(json!("")));
    obj.insert("note".into(), opts.get("note").cloned().unwrap_or(json!("")));
    obj.insert("app".into(), opts.get("app").cloned().unwrap_or(json!("")));
    obj.insert("stage".into(), opts.get("stage").cloned().unwrap_or(json!("")));
    obj.insert("sheets".into(), json!(out_sheets));
    obj.insert("elements".into(), opts.get("elements").cloned().unwrap_or(json!(0)));
    obj.insert("snapshot".into(), opts.get("snapshot").cloned().unwrap_or(Value::Null));
    clean_issue(&Value::Object(obj)).unwrap_or(Value::Null)
}
/// `addIssue(history, issue)`: replace by id, slice to the last 500 issues.
pub fn add_issue(history: &Value, issue: &Value) -> Value {
    let Some(x) = clean_issue(issue) else { return history.clone() };
    let xid = x.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let mut issues: Vec<Value> = history
        .get("issues")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|i| i.get("id").and_then(Value::as_str) != Some(xid.as_str()))
        .cloned()
        .collect();
    issues.push(x);
    if issues.len() > LIMITS_ISSUES {
        issues = issues[issues.len() - LIMITS_ISSUES..].to_vec();
    }
    let mut h = history.as_object().cloned().unwrap_or_default();
    h.insert("issues".into(), json!(issues));
    Value::Object(h)
}
/// `removeIssue(history, id)`: its records stay, unattached.
pub fn remove_issue(history: &Value, id: &str) -> Value {
    let issues: Vec<Value> = history
        .get("issues")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|i| i.get("id").and_then(Value::as_str) != Some(id))
        .cloned()
        .collect();
    let records: Vec<Value> = history
        .get("records")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|r| {
            if r.get("issue").and_then(Value::as_str) == Some(id) {
                let mut o = r.as_object().cloned().unwrap_or_default();
                o.insert("issue".into(), json!(""));
                Value::Object(o)
            } else {
                r.clone()
            }
        })
        .collect();
    let mut h = history.as_object().cloned().unwrap_or_default();
    h.insert("issues".into(), json!(issues));
    h.insert("records".into(), json!(records));
    Value::Object(h)
}
/// `changesSince(issue, { sheets, prints, oldPrints })`.
pub fn changes_since(issue: &Value, opts: &Value) -> Value {
    let sheets = opts.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default();
    let prints = opts.get("prints").filter(|v| v.is_object());
    let old_prints = opts.get("oldPrints").filter(|v| v.is_object());
    let els = match (prints, old_prints) {
        (Some(p), Some(o)) if o.as_object().is_some_and(|m| !m.is_empty()) => Some(compare_prints(Some(o), Some(p))),
        _ => None,
    };
    let now: Map<String, Value> =
        sheets.iter().filter_map(|s| s.get("id").and_then(Value::as_str).map(|id| (id.to_string(), s.clone()))).collect();
    let touch = |scope: &Value| -> Value {
        let mut added: Vec<Value> = Vec::new();
        let mut removed: Vec<Value> = Vec::new();
        let mut changed: Vec<Value> = Vec::new();
        if let Some(e) = &els {
            if !scope.is_null() {
                if let Some(p) = prints {
                    for g in e["added"].as_array().into_iter().flatten() {
                        let gs = g.as_str().unwrap_or("");
                        if in_scope(scope, p.get(gs).unwrap_or(&Value::Null)) {
                            added.push(g.clone());
                        }
                    }
                }
                if let Some(o) = old_prints {
                    for g in e["removed"].as_array().into_iter().flatten() {
                        let gs = g.as_str().unwrap_or("");
                        if in_scope(scope, o.get(gs).unwrap_or(&Value::Null)) {
                            removed.push(g.clone());
                        }
                    }
                }
                for c in e["changed"].as_array().into_iter().flatten() {
                    let gs = c.get("guid").and_then(Value::as_str).unwrap_or("");
                    let in_p = prints.and_then(|p| p.get(gs)).map(|v| in_scope(scope, v)).unwrap_or(false);
                    let in_o = old_prints.and_then(|o| o.get(gs)).map(|v| in_scope(scope, v)).unwrap_or(false);
                    if in_p || in_o {
                        changed.push(json!(gs));
                    }
                }
            }
        }
        json!({ "added": added, "removed": removed, "changed": changed })
    };
    let mut rows: Vec<Value> = Vec::new();
    let issue_sheets = issue.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default();
    for s in &issue_sheets {
        let sid = s.get("id").and_then(Value::as_str).unwrap_or("");
        let Some(cur) = now.get(sid) else {
            rows.push(json!({
                "id": s.get("id"), "number": s.get("number"), "title": s.get("title"), "rev": s.get("rev"),
                "state": "removed", "why": [], "elements": { "added": [], "removed": [], "changed": [] }
            }));
            continue;
        };
        let e = touch(&s.get("scope").cloned().unwrap_or(Value::Null));
        let mut why: Vec<Value> = Vec::new();
        let els_count = e["added"].as_array().map_or(0, Vec::len)
            + e["removed"].as_array().map_or(0, Vec::len)
            + e["changed"].as_array().map_or(0, Vec::len);
        let sdef = s.get("def").and_then(Value::as_str).unwrap_or("");
        let cdef = cur.get("def").and_then(Value::as_str).unwrap_or("");
        let hashes_differ = cur.get("hash") != s.get("hash");
        if (!sdef.is_empty() && !cdef.is_empty() && sdef != cdef) || (sdef.is_empty() || cdef.is_empty()) && hashes_differ && els_count == 0
        {
            why.push(json!("sheet"));
        }
        if els_count > 0 {
            why.push(json!("elements"));
        }
        if why.is_empty() && hashes_differ {
            why.push(json!("sheet"));
        }
        rows.push(json!({
            "id": s.get("id"), "number": cur.get("number"), "title": cur.get("title"), "rev": s.get("rev"),
            "state": if why.is_empty() { "same" } else { "changed" }, "why": why, "elements": e
        }));
    }
    for s in &sheets {
        let sid = s.get("id").and_then(Value::as_str).unwrap_or("");
        if !issue_sheets.iter().any(|x| x.get("id").and_then(Value::as_str) == Some(sid)) {
            rows.push(json!({
                "id": s.get("id"), "number": s.get("number"), "title": s.get("title"), "rev": "",
                "state": "added", "why": [], "elements": { "added": [], "removed": [], "changed": [] }
            }));
        }
    }
    let mut counts = Map::new();
    for k in ["same", "changed", "added", "removed"] {
        counts.insert(k.to_string(), json!(0));
    }
    for r in &rows {
        if let Some(st) = r.get("state").and_then(Value::as_str) {
            let cur = counts.get(st).and_then(Value::as_u64).unwrap_or(0);
            counts.insert(st.to_string(), json!(cur + 1));
        }
    }
    json!({ "sheets": rows, "elements": els.unwrap_or(Value::Null), "counts": Value::Object(counts) })
}

fn ref_prefix(kind: &str) -> String {
    REF_PREFIX.iter().find(|(k, _)| *k == kind).map(|(_, p)| p.to_string()).unwrap_or_else(|| "N".to_string())
}
/// `nextRef(history, kind, extra)`: SI-001, RC-010 …
pub fn next_ref(history: &Value, kind: &str, extra: &[Value]) -> String {
    let pre = ref_prefix(kind);
    let mut n: u64 = 0;
    let mut all: Vec<Value> = history.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    all.extend(extra.iter().cloned());
    for r in &all {
        let rf = r.get("ref").and_then(Value::as_str).unwrap_or("");
        if let Some(rest) = rf.strip_prefix(&format!("{pre}-")) {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                n = n.max(rest.parse::<u64>().unwrap_or(0));
            }
        }
    }
    format!("{pre}-{:03}", n + 1)
}
/// `putRecord(history, record)`: replace by id or append, slice to 5000.
pub fn put_record(history: &Value, record: &Value) -> Value {
    let Some(r) = clean_record(record) else { return history.clone() };
    let rid = r.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let mut records: Vec<Value> = history.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    let at = records.iter().position(|x| x.get("id").and_then(Value::as_str) == Some(rid.as_str()));
    match at {
        Some(i) => {
            records[i] = r;
        }
        None => {
            records.push(r);
            if records.len() > LIMITS_RECORDS {
                records = records[records.len() - LIMITS_RECORDS..].to_vec();
            }
        }
    }
    let mut h = history.as_object().cloned().unwrap_or_default();
    h.insert("records".into(), json!(records));
    Value::Object(h)
}
/// `dropRecord(history, id)`.
pub fn drop_record(history: &Value, id: &str) -> Value {
    let records: Vec<Value> = history
        .get("records")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|r| r.get("id").and_then(Value::as_str) != Some(id))
        .cloned()
        .collect();
    let mut h = history.as_object().cloned().unwrap_or_default();
    h.insert("records".into(), json!(records));
    Value::Object(h)
}
/// `recordsFor(history, { issue, sheet, kind, extra })`.
pub fn records_for(history: &Value, issue: Option<&str>, kind: Option<&str>, sheet: Option<&str>, extra: &[Value]) -> Vec<Value> {
    let mut all: Vec<Value> = history.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    for x in extra.iter().take(LIMITS_RECORDS) {
        if let Some(c) = clean_record(x) {
            all.push(c);
        }
    }
    all.into_iter()
        .filter(|r| {
            issue.is_none_or(|i| r.get("issue").and_then(Value::as_str) == Some(i))
                && kind.is_none_or(|k| r.get("kind").and_then(Value::as_str) == Some(k))
                && sheet.is_none_or(|sh| {
                    r.get("sheets").and_then(Value::as_array).map(|a| a.iter().any(|x| x.as_str() == Some(sh))).unwrap_or(false)
                })
        })
        .collect()
}

fn w_word(words: Option<&Value>, k: &str, d: &str) -> String {
    if let Some(v) = words.and_then(|w| w.get(k)) {
        if let Some(s) = v.as_str() {
            if !s.is_empty() {
                return s.to_string();
            }
        } else if truthy(v) {
            return v.to_string();
        }
    }
    d.to_string()
}
fn cmp_numeric(a: &str, b: &str) -> std::cmp::Ordering {
    // localeCompare with { numeric: true } for ASCII sheet numbers
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0usize, 0usize);
    while i < ab.len() && j < bb.len() {
        if ab[i].is_ascii_digit() && bb[j].is_ascii_digit() {
            let i0 = i;
            let j0 = j;
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let na: u128 = a[i0..i].parse().unwrap_or(0);
            let nb: u128 = b[j0..j].parse().unwrap_or(0);
            if na != nb {
                return na.cmp(&nb);
            }
        } else if ab[i] != bb[j] {
            return ab[i].cmp(&bb[j]);
        } else {
            i += 1;
            j += 1;
        }
    }
    (ab.len() - i).cmp(&(bb.len() - j))
}
/// `changelog(history, { records })`: issues summary, sheet revision matrix, records with issue codes.
pub fn changelog(history: &Value, records: &[Value]) -> Value {
    let all = records_for(history, None, None, None, records);
    let issues_in = history.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut code_map: Vec<(String, String)> = Vec::new();
    for i in &issues_in {
        code_map.push((
            i.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
            i.get("code").and_then(Value::as_str).unwrap_or("").to_string(),
        ));
    }
    let mut issues_out: Vec<Value> = Vec::new();
    for i in &issues_in {
        let mut n = [0i64; 3];
        for s in i.get("sheets").and_then(Value::as_array).into_iter().flatten() {
            match s.get("state").and_then(Value::as_str).unwrap_or("") {
                "first" => n[0] += 1,
                "revised" => n[1] += 1,
                "unchanged" => n[2] += 1,
                _ => {}
            }
        }
        let iid = i.get("id").and_then(Value::as_str).unwrap_or("");
        let rec_count = all.iter().filter(|r| r.get("issue").and_then(Value::as_str) == Some(iid)).count();
        issues_out.push(json!({
            "id": i.get("id"), "code": i.get("code"), "date": i.get("date"), "purpose": i.get("purpose"),
            "name": i.get("name"), "by": i.get("by"), "note": i.get("note"), "stage": i.get("stage"), "app": i.get("app"),
            "sheets": i.get("sheets").and_then(Value::as_array).map_or(0, Vec::len),
            "first": n[0], "revised": n[1], "unchanged": n[2], "records": rec_count
        }));
    }
    let mut rows: Vec<Value> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    for (k, i) in issues_in.iter().enumerate() {
        for sh in i.get("sheets").and_then(Value::as_array).into_iter().flatten() {
            let sid = sh.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            let idx = match ids.iter().position(|x| *x == sid) {
                Some(x) => x,
                None => {
                    ids.push(sid.clone());
                    rows.push(json!({
                        "id": sh.get("id"), "number": sh.get("number"), "title": sh.get("title"),
                        "revs": vec![Value::Null; issues_in.len()], "current": ""
                    }));
                    rows.len() - 1
                }
            };
            rows[idx]["number"] = sh.get("number").cloned().unwrap_or(Value::Null);
            rows[idx]["title"] = sh.get("title").cloned().unwrap_or(Value::Null);
            rows[idx]["current"] = sh.get("rev").cloned().unwrap_or(json!(""));
            if let Some(revs) = rows[idx].get_mut("revs").and_then(Value::as_array_mut) {
                if k < revs.len() {
                    revs[k] = json!({ "issue": i.get("id"), "code": i.get("code"), "rev": sh.get("rev"), "state": sh.get("state") });
                }
            }
        }
    }
    rows.sort_by(|a, b| {
        let an = a.get("number").and_then(Value::as_str).unwrap_or("");
        let bn = b.get("number").and_then(Value::as_str).unwrap_or("");
        cmp_numeric(an, bn).then_with(|| {
            let ai = a.get("id").and_then(Value::as_str).unwrap_or("");
            let bi = b.get("id").and_then(Value::as_str).unwrap_or("");
            ai.cmp(bi)
        })
    });
    let recs_out: Vec<Value> = all
        .iter()
        .map(|r| {
            let mut o = r.as_object().cloned().unwrap_or_default();
            let code = code_map
                .iter()
                .find(|(id, _)| Some(id.as_str()) == r.get("issue").and_then(Value::as_str))
                .map(|(_, c)| c.clone())
                .unwrap_or_default();
            o.insert("issueCode".into(), json!(code));
            Value::Object(o)
        })
        .collect();
    json!({ "issues": issues_out, "sheets": rows, "records": recs_out })
}
/// `changelogTable(history, words, opts)`.
pub fn changelog_table(history: &Value, words: Option<&Value>, opts: &Value) -> Value {
    let recs = opts.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    let log = changelog(history, &recs);
    let issues = log.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut head: Vec<Value> = vec![json!(w_word(words, "sheet", "Sheet")), json!(w_word(words, "title", "Title"))];
    for i in &issues {
        let code = i.get("code").and_then(Value::as_str).unwrap_or("");
        let date = i.get("date").and_then(Value::as_str).unwrap_or("");
        head.push(json!(if date.is_empty() { code.to_string() } else { format!("{code} {date}") }));
    }
    head.push(json!(w_word(words, "current", "Current revision")));
    let mut rows: Vec<Value> = Vec::new();
    for s in log.get("sheets").and_then(Value::as_array).into_iter().flatten() {
        let mut row: Vec<Value> = vec![s.get("number").cloned().unwrap_or(Value::Null), s.get("title").cloned().unwrap_or(Value::Null)];
        for r in s.get("revs").and_then(Value::as_array).into_iter().flatten() {
            if r.is_null() {
                row.push(json!(""));
            } else {
                let rev = r.get("rev").and_then(Value::as_str).unwrap_or("");
                let state = r.get("state").and_then(Value::as_str).unwrap_or("");
                row.push(json!(if state == "unchanged" { format!("({rev})") } else { rev.to_string() }));
            }
        }
        row.push(s.get("current").cloned().unwrap_or(json!("")));
        rows.push(Value::Array(row));
    }
    json!({ "head": head, "rows": rows, "log": log })
}
fn csv_cell(v: &Value) -> String {
    let mut s = match v {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        other => other.to_string(),
    };
    let b = s.as_bytes();
    let risky = !b.is_empty() && matches!(b[0], b'=' | b'+' | b'-' | b'@' | b'\t' | b'\r');
    let numeric = {
        // /^-?\d+([.,]\d+)?([eE][+-]?\d+)?$/
        let t = s.strip_prefix('-').unwrap_or(&s);
        let mut parts = t.splitn(2, |c| c == '.' || c == ',');
        let intp = parts.next().unwrap_or("");
        let rest = parts.next();
        let ok_int = !intp.is_empty() && intp.chars().all(|c| c.is_ascii_digit());
        let ok_rest = match rest {
            None => true,
            Some(r) => {
                let (mant, exp) = match r.find(['e', 'E']) {
                    Some(i) => (&r[..i], Some(&r[i + 1..])),
                    None => (r, None),
                };
                let ok_m = !mant.is_empty() && mant.chars().all(|c| c.is_ascii_digit());
                let ok_e = match exp {
                    None => true,
                    Some(e) => {
                        let e2 = e.strip_prefix('+').or_else(|| e.strip_prefix('-')).unwrap_or(e);
                        !e2.is_empty() && e2.chars().all(|c| c.is_ascii_digit())
                    }
                };
                ok_m && ok_e
            }
        };
        ok_int && ok_rest
    };
    if risky && !numeric {
        s.insert(0, '\'');
    }
    if s.contains(',') || s.contains('"') || s.contains('\r') || s.contains('\n') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}
/// `changelogCsv(history, words, opts)`: issues, sheet-by-issue table, records; CRLF.
pub fn changelog_csv(history: &Value, words: Option<&Value>, opts: &Value) -> String {
    let t = changelog_table(history, words, opts);
    let log = t.get("log").cloned().unwrap_or(Value::Null);
    let w = |k: &str, d: &str| w_word(words, k, d);
    let mut out: Vec<Vec<Value>> = Vec::new();
    out.push(vec![
        json!(w("issue", "Issue")),
        json!(w("date", "Date")),
        json!(w("purpose", "Purpose")),
        json!(w("name", "Name")),
        json!(w("by", "By")),
        json!(w("sheets", "Sheets")),
        json!(w("first", "First issue")),
        json!(w("revised", "Revised")),
        json!(w("unchanged", "Unchanged")),
        json!(w("records", "Records")),
        json!(w("note", "Note")),
    ]);
    for i in log.get("issues").and_then(Value::as_array).into_iter().flatten() {
        let purpose = i.get("purpose").and_then(Value::as_str).unwrap_or("");
        out.push(vec![
            i.get("code").cloned().unwrap_or(Value::Null),
            i.get("date").cloned().unwrap_or(Value::Null),
            json!(w(&format!("purpose.{purpose}"), purpose)),
            i.get("name").cloned().unwrap_or(Value::Null),
            i.get("by").cloned().unwrap_or(Value::Null),
            i.get("sheets").cloned().unwrap_or(Value::Null),
            i.get("first").cloned().unwrap_or(Value::Null),
            i.get("revised").cloned().unwrap_or(Value::Null),
            i.get("unchanged").cloned().unwrap_or(Value::Null),
            i.get("records").cloned().unwrap_or(Value::Null),
            i.get("note").cloned().unwrap_or(Value::Null),
        ]);
    }
    out.push(Vec::new());
    out.push(t.get("head").and_then(Value::as_array).cloned().unwrap_or_default());
    for r in t.get("rows").and_then(Value::as_array).into_iter().flatten() {
        out.push(r.as_array().cloned().unwrap_or_default());
    }
    let recs = log.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    if !recs.is_empty() {
        out.push(Vec::new());
        out.push(vec![
            json!(w("ref", "Reference")),
            json!(w("kind", "Kind")),
            json!(w("issue", "Issue")),
            json!(w("date", "Date")),
            json!(w("title", "Title")),
            json!(w("status", "Status")),
            json!(w("sheets", "Sheets")),
            json!(w("rev", "Revision")),
            json!(w("by", "By")),
            json!(w("link", "Link or file")),
            json!(w("note", "Note")),
        ]);
        for r in &recs {
            let kind = r.get("kind").and_then(Value::as_str).unwrap_or("");
            let status = r.get("status").and_then(Value::as_str).unwrap_or("");
            let sheets: Vec<String> =
                r.get("sheets").and_then(Value::as_array).into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect();
            let link = r.get("link").and_then(Value::as_str).unwrap_or("");
            let file_name = r.pointer("/file/name").and_then(Value::as_str).unwrap_or("");
            out.push(vec![
                r.get("ref").cloned().unwrap_or(Value::Null),
                json!(w(&format!("kind.{kind}"), kind)),
                r.get("issueCode").cloned().unwrap_or(Value::Null),
                r.get("date").cloned().unwrap_or(Value::Null),
                r.get("title").cloned().unwrap_or(Value::Null),
                json!(w(&format!("status.{status}"), status)),
                json!(sheets.join(" ")),
                r.get("rev").cloned().unwrap_or(Value::Null),
                r.get("by").cloned().unwrap_or(Value::Null),
                json!(if !link.is_empty() { link } else { file_name }),
                r.get("note").cloned().unwrap_or(Value::Null),
            ]);
        }
    }
    let lines: Vec<String> = out.iter().map(|r| r.iter().map(csv_cell).collect::<Vec<_>>().join(",")).collect();
    format!("{}\r\n", lines.join("\r\n"))
}
fn md_cell(v: &Value) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        other => other.to_string(),
    };
    let s = s.replace("\r\n", " ").replace('\n', " ");
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '|' | '#' | '[' | ']') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
fn md_rows(head: &[Value], rows: &[Vec<Value>]) -> String {
    let mut all: Vec<Vec<Value>> = vec![head.to_vec(), head.iter().map(|_| json!("---")).collect()];
    all.extend(rows.iter().cloned());
    all.iter().map(|r| format!("| {} |", r.iter().map(md_cell).collect::<Vec<_>>().join(" | "))).collect::<Vec<_>>().join("\n")
}
/// `changelogMarkdown(history, words, opts)`.
pub fn changelog_markdown(history: &Value, words: Option<&Value>, opts: &Value) -> String {
    let t = changelog_table(history, words, opts);
    let log = t.get("log").cloned().unwrap_or(Value::Null);
    let w = |k: &str, d: &str| w_word(words, k, d);
    let issues = log.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    if issues.is_empty() {
        return w("none", "Nothing has been issued yet.");
    }
    let irows: Vec<Vec<Value>> = issues
        .iter()
        .map(|i| {
            let purpose = i.get("purpose").and_then(Value::as_str).unwrap_or("");
            let name = i.get("name").and_then(Value::as_str).unwrap_or("");
            let note = i.get("note").and_then(Value::as_str).unwrap_or("");
            let nm: Vec<&str> = [name, note].into_iter().filter(|s| !s.is_empty()).collect();
            vec![
                i.get("code").cloned().unwrap_or(Value::Null),
                i.get("date").cloned().unwrap_or(Value::Null),
                json!(w(&format!("purpose.{purpose}"), purpose)),
                i.get("sheets").cloned().unwrap_or(Value::Null),
                i.get("revised").cloned().unwrap_or(Value::Null),
                json!(nm.join(": ")),
            ]
        })
        .collect();
    let mut parts = vec![
        md_rows(
            &[
                json!(w("issue", "Issue")),
                json!(w("date", "Date")),
                json!(w("purpose", "Purpose")),
                json!(w("sheets", "Sheets")),
                json!(w("revised", "Revised")),
                json!(w("note", "Note")),
            ],
            &irows,
        ),
        md_rows(
            t.get("head").and_then(Value::as_array).cloned().unwrap_or_default().as_slice(),
            &t.get("rows")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|r| r.as_array().cloned().unwrap_or_default())
                .collect::<Vec<_>>(),
        ),
    ];
    let recs = log.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    if !recs.is_empty() {
        let rrows: Vec<Vec<Value>> = recs
            .iter()
            .map(|r| {
                let kind = r.get("kind").and_then(Value::as_str).unwrap_or("");
                let status = r.get("status").and_then(Value::as_str).unwrap_or("");
                vec![
                    r.get("ref").cloned().unwrap_or(Value::Null),
                    json!(w(&format!("kind.{kind}"), kind)),
                    r.get("issueCode").cloned().unwrap_or(Value::Null),
                    r.get("date").cloned().unwrap_or(Value::Null),
                    r.get("title").cloned().unwrap_or(Value::Null),
                    json!(w(&format!("status.{status}"), status)),
                ]
            })
            .collect();
        parts.push(md_rows(
            &[
                json!(w("ref", "Reference")),
                json!(w("kind", "Kind")),
                json!(w("issue", "Issue")),
                json!(w("date", "Date")),
                json!(w("title", "Title")),
                json!(w("status", "Status")),
            ],
            &rrows,
        ));
    }
    parts.join("\n\n")
}

fn pretty1(v: &Value, level: usize) -> String {
    let pad = " ".repeat(level);
    let pad2 = " ".repeat(level + 1);
    match v {
        Value::Array(a) => {
            if a.is_empty() {
                return "[]".to_string();
            }
            let items: Vec<String> = a.iter().map(|x| format!("{pad2}{}", pretty1(x, level + 1))).collect();
            format!("[\n{}\n{pad}]", items.join(",\n"))
        }
        Value::Object(o) => {
            if o.is_empty() {
                return "{}".to_string();
            }
            let items: Vec<String> = o.iter().map(|(k, x)| format!("{pad2}{}: {}", json_string(k), pretty1(x, level + 1))).collect();
            format!("{{\n{}\n{pad}}}", items.join(",\n"))
        }
        Value::String(s) => json_string(s),
        Value::Null => "null".to_string(),
        other => other.to_string(),
    }
}
/// `historyJson(history, { prints })`: cleaned history JSON, 1-space indent, optional prints map.
pub fn history_json(history: &Value, prints: Option<&Value>) -> String {
    let mut h = clean_history(history);
    let has_prints = prints.and_then(Value::as_object).is_some_and(|m| !m.is_empty());
    if has_prints {
        if let Some(o) = h.as_object_mut() {
            o.insert("prints".into(), prints.cloned().unwrap_or(Value::Null));
        }
    }
    pretty1(&h, 0)
}
/// `readHistoryJson(text)` → { ok, history, prints } | { ok: false, why }.
pub fn read_history_json(text: &str) -> Value {
    if text.encode_utf16().count() > 64 * 1024 * 1024 {
        return json!({ "ok": false, "why": "size" });
    }
    let raw: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return json!({ "ok": false, "why": "json" }),
    };
    if raw.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return json!({ "ok": false, "why": "format" });
    }
    let ver = raw.get("version").map(js_numberish).unwrap_or(f64::NAN);
    if ver > VERSION as f64 {
        return json!({ "ok": false, "why": "newer" });
    }
    let mut prints = Map::new();
    if let Some(po) = raw.get("prints").and_then(Value::as_object) {
        for (k, v) in po {
            if !id_ok_str(k).is_empty() {
                if let Some(s) = v.as_str() {
                    prints.insert(k.clone(), json!(s));
                }
            }
        }
    }
    json!({ "ok": true, "history": clean_history(&raw), "prints": Value::Object(prints) })
}
/// `mergeHistory(a, b)`: issues by id, records by id (newer `at` wins).
pub fn merge_history(a: &Value, b: &Value) -> Value {
    let aa = clean_history(a);
    let bb = clean_history(b);
    let a_issues = aa.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let b_issues = bb.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let have: Vec<String> = a_issues.iter().filter_map(|i| i.get("id").and_then(Value::as_str).map(ToString::to_string)).collect();
    let fresh: Vec<Value> = b_issues
        .iter()
        .filter(|i| !i.get("id").and_then(Value::as_str).map(|s| have.iter().any(|x| x == s)).unwrap_or(false))
        .cloned()
        .collect();
    let mut issues: Vec<Value> = a_issues.clone();
    issues.extend(fresh.iter().cloned());
    if !fresh.is_empty() {
        issues.sort_by(|x, y| {
            let xd = x.get("date").and_then(Value::as_str).unwrap_or("");
            let yd = y.get("date").and_then(Value::as_str).unwrap_or("");
            if !xd.is_empty() && !yd.is_empty() && xd != yd { xd.cmp(yd) } else { std::cmp::Ordering::Equal }
        });
    }
    let a_recs = aa.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    let b_recs = bb.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut recs: Vec<(String, Value)> =
        a_recs.iter().filter_map(|r| r.get("id").and_then(Value::as_str).map(|id| (id.to_string(), r.clone()))).collect();
    for r in &b_recs {
        let Some(rid) = r.get("id").and_then(Value::as_str) else { continue };
        let at = r.get("at").map(js_str).unwrap_or_default();
        match recs.iter_mut().find(|(id, _)| id == rid) {
            Some((_, m)) => {
                let mat = m.get("at").map(js_str).unwrap_or_default();
                if at > mat {
                    *m = r.clone();
                }
            }
            None => recs.push((rid.to_string(), r.clone())),
        }
    }
    let records: Vec<Value> = recs.into_iter().map(|(_, r)| r).collect();
    let added_records = b_recs
        .iter()
        .filter(|r| {
            let rid = r.get("id").and_then(Value::as_str).unwrap_or("");
            !a_recs.iter().any(|x| x.get("id").and_then(Value::as_str) == Some(rid))
        })
        .count();
    let mut out = aa.as_object().cloned().unwrap_or_default();
    out.insert("issues".into(), json!(issues));
    out.insert("records".into(), json!(records));
    out.insert("added".into(), json!({ "issues": fresh.len(), "records": added_records }));
    Value::Object(out)
}
/// `fromSheetIssues(entries, { app, purpose, titles })`: a per-sheet issue log regrouped by date and note.
pub fn from_sheet_issues(entries: &[Value], app: &str, purpose: &str, titles: Option<&Value>) -> Value {
    let mut h = empty_history();
    let mut groups: Vec<(String, Vec<Value>)> = Vec::new();
    for e in entries {
        let d = e.get("date").and_then(js_str).unwrap_or_default();
        let n = e.get("note").and_then(js_str).unwrap_or_default();
        let k = format!("{d}|{n}");
        if let Some(g) = groups.iter_mut().find(|(kk, _)| *kk == k) {
            g.1.push(e.clone());
        } else {
            groups.push((k, vec![e.clone()]));
        }
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    let mut seen: Vec<String> = Vec::new();
    for (k, g) in &groups {
        let mut revs: Vec<String> = g.iter().map(|e| e.get("rev").and_then(Value::as_str).unwrap_or("").to_string()).collect();
        revs.sort_by(|a, b| a.chars().count().cmp(&b.chars().count()).then_with(|| a.cmp(b)));
        let code = revs.last().filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| "A".to_string());
        let mut sheets: Vec<Value> = Vec::new();
        for e in g {
            let raw_sheet = e.get("sheet").and_then(js_str).unwrap_or_default();
            let mapped: String = raw_sheet
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '$' | '-') { c } else { '_' })
                .collect();
            let id = id_ok_str(&mapped);
            if id.is_empty() {
                continue;
            }
            let first = !seen.contains(&id);
            seen.push(id.clone());
            let title = titles.and_then(|t| t.get(raw_sheet.as_str())).and_then(Value::as_str).unwrap_or("").to_string();
            let hash = match e.get("hash") {
                None | Some(Value::Null) => String::new(),
                Some(v) => js_str(v).unwrap_or_default(),
            };
            sheets.push(json!({
                "id": id, "number": e.get("number").cloned().unwrap_or(Value::Null), "title": title,
                "rev": e.get("rev").cloned().unwrap_or(Value::Null), "hash": hash,
                "state": if first { "first" } else { "revised" }, "scope": Value::Null
            }));
        }
        let date = g.first().and_then(|e| e.get("date")).cloned().unwrap_or(json!(""));
        let note = g.first().and_then(|e| e.get("note")).cloned().unwrap_or(json!(""));
        let issue = json!({
            "id": format!("i{}", text_print(&format!("{app}|{k}"))), "code": code, "purpose": purpose,
            "name": "", "date": date, "by": "", "note": note, "app": app, "sheets": sheets
        });
        h = add_issue(&h, &issue);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issue_history_part1_oracle() {
        // oracle: node on app/issuelog/history.js
        assert_eq!(FORMAT, "cadcraft-issues");
        assert_eq!(VERSION, 1);
        for (r, want) in [
            ("", "A"),
            ("A", "B"),
            ("Z", "AA"),
            ("AA", "AB"),
            ("AZ", "BA"),
            ("P1", "P2"),
            ("P09", "P10"),
            ("03", "04"),
            ("ZZ", "AAA"),
            ("A1", "A2"),
            ("x", "Y"),
            ("A-B", "A"),
        ] {
            assert_eq!(next_rev(r), want, "{r}");
        }
        assert_eq!(text_print("hello"), "m3bicr");
        assert_eq!(text_print(""), "ztntfp");
        assert_eq!(sheet_print(&json!({ "number": "S-101", "title": "Plan", "views": [{ "n": 1 }] }), &["z".into(), "a".into()]), "sqj47");
        assert_eq!(
            element_print(&json!({ "a": 1, "b": "x", "c": 1.23456789 }), &json!({ "x": 1.23456789, "y": [2.3456789, 3] })),
            json!({ "p": "1y0mawl", "g": "189v2i6" })
        );
        assert_eq!(element_print(&json!("p"), &json!({ "z": 0 })), json!({ "p": "1r7e9hz", "g": "1d124v5" }));
        let packed = pack_prints(&json!({
            "g1": { "p": "pp", "g": "gg", "c": "Wall!", "s": "S 1" },
            "bad id": { "p": "x", "g": "y", "c": "c", "s": "s" },
            "g2": { "p": "p2", "g": "g2", "c": "Wall!", "s": "S 2" }
        }));
        assert_eq!(packed, "Wall_|S_1,S_2|g1 pp gg 0 0;g2 p2 g2 0 1");
        assert_eq!(pack_prints(&json!({})), "");
        let un = unpack_prints(&packed);
        assert_eq!(un["g1"], json!({ "p": "pp", "g": "gg", "c": "Wall_", "s": "S_1" }));
        assert_eq!(un["g2"], json!({ "p": "p2", "g": "g2", "c": "Wall_", "s": "S_2" }));
        assert_eq!(unpack_prints("a|b"), json!({}));
        assert_eq!(unpack_prints(""), json!({}));
        let old = json!({
            "g1": { "p": "pp", "g": "gg" }, "g2": { "p": "p2", "g": "g2" }, "g3": { "p": "p3", "g": "g3" }
        });
        let new = json!({
            "g1": { "p": "pp", "g": "gg" }, "g2": { "p": "pX", "g": "gX" }, "g4": { "p": "p4", "g": "g4" }
        });
        assert_eq!(
            compare_prints(Some(&old), Some(&new)),
            json!({ "added": ["g4"], "removed": ["g3"], "changed": [{ "guid": "g2", "props": true, "shape": true }], "same": 1 })
        );
        let clean_in = json!({
            "issues": [
                { "id": "i1", "code": "A", "purpose": "bad", "name": " N\u{0}ame ", "date": "2026-01-02", "note": "n", "app": "detailcraft", "stage": "", "elements": "3",
                  "sheets": [
                    { "id": "s1", "number": "S1", "title": "T", "rev": "A", "hash": "h", "def": "d", "state": "weird", "scope": { "all": false, "storeys": ["s1", "bad id!"], "classes": ["Wall"] } },
                    { "id": "s1", "number": "S1" }, { "id": "bad id!", "number": "X" }
                  ],
                  "snapshot": { "name": "f.ifc", "bytes": 12.6, "sha256": "abc" } },
                { "id": "i1", "code": "B" }, { "id": "no way", "code": "C" }
            ],
            "records": [
                { "id": "r1", "kind": "cloud", "issue": "i1", "ref": "RC-003", "title": "T", "date": "2026-02-03", "by": "me", "note": "nn", "status": "revise",
                  "sheets": ["S1"], "elements": ["g1"], "rev": "B", "link": "", "file": { "name": "a.pdf", "bytes": -2, "sha256": "0000000000000000000000000000000000000000000000000000000000000000" },
                  "app": "detailcraft", "target": "t", "at": "2026-02-03T10:00:00Z" },
                { "id": "r2", "kind": "bogus" }, { "id": "r1", "kind": "note" }
            ]
        });
        let cleaned = clean_history(&clean_in);
        assert_eq!(cleaned["issues"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(cleaned["issues"][0]["id"], json!("i1"));
        assert_eq!(cleaned["issues"][0]["purpose"], json!("information"));
        assert_eq!(cleaned["issues"][0]["name"], json!("Name"));
        assert_eq!(cleaned["issues"][0]["elements"], json!(3));
        assert_eq!(cleaned["issues"][0]["sheets"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(cleaned["issues"][0]["sheets"][0]["scope"], json!({ "all": false, "storeys": ["s1"], "classes": ["Wall"] }));
        assert_eq!(cleaned["issues"][0]["sheets"][0]["state"], json!("first"));
        assert_eq!(cleaned["issues"][0]["snapshot"], json!({ "name": "f.ifc", "bytes": 13, "sha256": "" }));
        assert_eq!(cleaned["records"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(cleaned["records"][0]["file"]["bytes"], json!(0));
        assert_eq!(cleaned["records"][0]["status"], json!("revise"));
        assert_eq!(empty_history(), json!({ "format": "cadcraft-issues", "version": 1, "issues": [], "records": [] }));
        let sha_a = "a".repeat(64);
        let mut hist = empty_history();
        let issue = plan_issue(
            &hist,
            &json!({ "id": "i1", "code": "A", "purpose": "construction", "name": "First", "date": "2026-01-02", "by": "me", "note": "issued", "app": "detailcraft", "stage": "shop",
                "sheets": [{ "id": "s1", "number": "S-1", "title": "Plan", "hash": "h1", "scope": { "all": true, "storeys": [], "classes": [] } },
                           { "id": "s2", "number": "S-2", "title": "Elev", "hash": "h2" }], "elements": 2,
                "snapshot": { "name": "snap.ifc", "bytes": 100, "sha256": sha_a } }),
        );
        assert_eq!(issue["id"], json!("i1"));
        assert_eq!(issue["code"], json!("A"));
        assert_eq!(issue["sheets"][0]["rev"], json!("A"));
        assert_eq!(issue["sheets"][0]["state"], json!("first"));
        assert_eq!(issue["sheets"][1]["scope"], Value::Null);
        hist = add_issue(&hist, &issue);
        let issue2 = plan_issue(
            &hist,
            &json!({ "code": "B", "name": "Second", "date": "2026-03-04", "purpose": "construction",
                "sheets": [{ "id": "s1", "number": "S-1", "title": "Plan", "hash": "h1" }, { "id": "s2", "number": "S-2", "title": "Elev", "hash": "h2 changed" },
                           { "id": "s3", "number": "S-3", "title": "New", "hash": "h3" }], "elements": 3 }),
        );
        assert_eq!(issue2["id"], json!("ihahqdw"));
        assert_eq!(issue2["sheets"][0]["state"], json!("unchanged"));
        assert_eq!(issue2["sheets"][0]["rev"], json!("A"));
        assert_eq!(issue2["sheets"][1]["state"], json!("revised"));
        assert_eq!(issue2["sheets"][1]["rev"], json!("B"));
        hist = add_issue(&hist, &issue2);
        assert_eq!(next_code(&hist), "C");
        assert_eq!(sheet_rev(&hist, "s1"), "A");
        assert_eq!(sheet_rev(&hist, "s9"), "");
        let last = last_issue_of(&hist, "s2", None);
        assert_eq!(last["sheet"]["rev"], json!("B"));
        let last_before = last_issue_of(&hist, "s2", Some("ihahqdw"));
        assert_eq!(last_before["issue"]["id"], json!("i1"));
        let changes = changes_since(
            &hist["issues"][0],
            &json!({ "sheets": [
                { "id": "s1", "number": "S-1", "title": "Plan", "hash": "h1", "def": "d1" },
                { "id": "s2", "number": "S-2", "title": "Elev", "hash": "h2 changed" },
                { "id": "s4", "number": "S-4", "title": "Extra", "hash": "h4" }],
                "prints": new, "oldPrints": old }),
        );
        assert_eq!(changes["sheets"][0]["state"], json!("changed"));
        assert_eq!(changes["sheets"][0]["why"], json!(["elements"]));
        assert_eq!(changes["sheets"][0]["elements"], json!({ "added": ["g4"], "removed": ["g3"], "changed": ["g2"] }));
        assert_eq!(changes["sheets"][1]["why"], json!(["sheet"]));
        assert_eq!(changes["sheets"][2]["state"], json!("added"));
        assert_eq!(changes["counts"], json!({ "same": 0, "changed": 2, "added": 1, "removed": 0 }));
        assert_eq!(
            changes["elements"],
            json!({ "added": ["g4"], "removed": ["g3"], "changed": [{ "guid": "g2", "props": true, "shape": true }], "same": 1 })
        );
        assert_eq!(next_ref(&hist, "instruction", &[]), "SI-001");
        assert_eq!(next_ref(&hist, "cloud", &[json!({ "ref": "RC-009" })]), "RC-010");
        assert_eq!(next_ref(&hist, "note", &[]), "N-001");
        assert_eq!(next_ref(&hist, "weird", &[]), "N-001");
        let rec = json!({ "id": "r1", "kind": "instruction", "issue": "i1", "ref": "SI-001", "title": "Do it", "date": "2026-01-05", "by": "me", "note": "n",
            "status": "open", "sheets": ["S-1"], "elements": [], "rev": "", "link": "http://x", "app": "detailcraft", "target": "", "at": "2026-01-05T00:00:00Z" });
        hist = put_record(&hist, &rec);
        assert_eq!(hist["records"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(hist["records"][0]["file"], Value::Null);
        assert_eq!(records_for(&hist, Some("i1"), Some("instruction"), Some("S-1"), &[]).len(), 1);
        assert_eq!(records_for(&hist, None, None, None, &[]).len(), 1);
        let dropped = drop_record(&hist, "r1");
        assert_eq!(dropped["records"].as_array().map_or(0, Vec::len), 0);
        let removed = remove_issue(&hist, hist["issues"][0]["id"].as_str().unwrap_or(""));
        assert_eq!(removed["issues"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(removed["records"][0]["issue"], json!(""));
    }

    #[test]
    fn issue_history_part2_oracle() {
        // oracle: node on app/issuelog/history.js
        let sha_b = "b".repeat(64);
        let mut h = empty_history();
        let i1 = plan_issue(
            &h,
            &json!({ "id": "i1", "code": "A", "date": "2026-01-02", "purpose": "construction", "name": "First", "by": "me", "note": "issued", "app": "detailcraft", "stage": "shop",
                "sheets": [{ "id": "s1", "number": "S-10", "title": "Plan", "hash": "h1", "scope": { "all": true, "storeys": [], "classes": [] } },
                           { "id": "s2", "number": "S-2", "title": "Elev | A", "hash": "h2" }], "elements": 2 }),
        );
        h = add_issue(&h, &i1);
        let i2 = plan_issue(
            &h,
            &json!({ "code": "B", "date": "2026-03-04", "purpose": "tender", "name": "Second", "by": "you", "note": "rev", "app": "detailcraft", "stage": "tender",
                "sheets": [{ "id": "s1", "number": "S-10", "title": "Plan", "hash": "h1" }, { "id": "s2", "number": "S-2", "title": "Elev | A", "hash": "h2 changed" },
                           { "id": "s3", "number": "S-3", "title": "New", "hash": "h3" }], "elements": 3 }),
        );
        let i2id = i2["id"].as_str().unwrap_or("").to_string();
        assert_eq!(i2id, "ihahqdw");
        h = add_issue(&h, &i2);
        h = put_record(
            &h,
            &json!({ "id": "r1", "kind": "instruction", "issue": "i1", "ref": "SI-001", "title": "Do it", "date": "2026-01-05", "by": "me", "note": "n", "status": "open", "sheets": ["S-10"], "rev": "A", "link": "http://x", "at": "2026-01-05T00:00:00Z" }),
        );
        h = put_record(
            &h,
            &json!({ "id": "r2", "kind": "cloud", "issue": "", "ref": "RC-001", "title": "Cloud", "date": "2026-02-01", "by": "me", "note": "c", "status": "closed", "sheets": ["S-2"], "rev": "B", "file": { "name": "c.pdf", "bytes": 10, "sha256": sha_b }, "at": "2026-02-02T00:00:00Z" }),
        );
        let extra = [
            json!({ "id": "r3", "kind": "note", "issue": i2id, "ref": "N-001", "title": "Extra", "date": "2026-03-05", "note": "e", "status": "open", "sheets": [], "at": "2026-03-05" }),
        ];
        let log = changelog(&h, &extra);
        assert_eq!(log["issues"].as_array().map_or(0, Vec::len), 2);
        assert_eq!(log["issues"][0]["first"], json!(2));
        assert_eq!(log["issues"][0]["records"], json!(1));
        assert_eq!(log["issues"][1]["records"], json!(1));
        assert_eq!(log["issues"][1]["sheets"], json!(3));
        assert_eq!(log["issues"][1]["first"], json!(1));
        assert_eq!(log["issues"][1]["revised"], json!(1));
        assert_eq!(log["issues"][1]["unchanged"], json!(1));
        let sheets = log["sheets"].as_array().cloned().unwrap_or_default();
        assert_eq!(sheets.len(), 3);
        assert_eq!(sheets[0]["id"], json!("s2"));
        assert_eq!(sheets[1]["id"], json!("s3"));
        assert_eq!(sheets[2]["id"], json!("s1"));
        assert_eq!(sheets[2]["revs"][0], json!({ "issue": "i1", "code": "A", "rev": "A", "state": "first" }));
        assert_eq!(sheets[2]["revs"][1]["state"], json!("unchanged"));
        assert_eq!(sheets[1]["revs"][0], Value::Null);
        assert_eq!(sheets[0]["current"], json!("B"));
        assert_eq!(log["records"].as_array().map_or(0, Vec::len), 3);
        assert_eq!(log["records"][0]["issueCode"], json!("A"));
        assert_eq!(log["records"][1]["issueCode"], json!(""));
        assert_eq!(log["records"][2]["issueCode"], json!("B"));
        let words = json!({ "sheet": "Sheet", "title": "Title", "current": "Current", "issue": "Issue", "date": "Date", "purpose": "Purpose", "name": "Name", "by": "By",
            "sheets": "Sheets", "first": "First", "revised": "Revised", "unchanged": "Unchanged", "records": "Records", "note": "Note" });
        let tab = changelog_table(&h, Some(&words), &json!({}));
        assert_eq!(tab["head"], json!(["Sheet", "Title", "A 2026-01-02", "B 2026-03-04", "Current"]));
        assert_eq!(
            tab["rows"],
            json!([["S-2", "Elev | A", "A", "B", "B"], ["S-3", "New", "", "B", "B"], ["S-10", "Plan", "A", "(A)", "A"]])
        );
        let csv = changelog_csv(&h, None, &json!({}));
        let want_csv = "Issue,Date,Purpose,Name,By,Sheets,First issue,Revised,Unchanged,Records,Note\r\nA,2026-01-02,construction,First,me,2,2,0,0,1,issued\r\nB,2026-03-04,tender,Second,you,3,1,1,1,0,rev\r\n\r\nSheet,Title,A 2026-01-02,B 2026-03-04,Current revision\r\nS-2,Elev | A,A,B,B\r\nS-3,New,,B,B\r\nS-10,Plan,A,(A),A\r\n\r\nReference,Kind,Issue,Date,Title,Status,Sheets,Revision,By,Link or file,Note\r\nSI-001,instruction,A,2026-01-05,Do it,open,S-10,A,me,http://x,n\r\nRC-001,cloud,,2026-02-01,Cloud,closed,S-2,B,me,c.pdf,c\r\n";
        assert_eq!(csv, want_csv);
        let md = changelog_markdown(&h, None, &json!({}));
        let want_md = "| Issue | Date | Purpose | Sheets | Revised | Note |\n| --- | --- | --- | --- | --- | --- |\n| A | 2026-01-02 | construction | 2 | 0 | First: issued |\n| B | 2026-03-04 | tender | 3 | 1 | Second: rev |\n\n| Sheet | Title | A 2026-01-02 | B 2026-03-04 | Current revision |\n| --- | --- | --- | --- | --- |\n| S-2 | Elev \\| A | A | B | B |\n| S-3 | New |  | B | B |\n| S-10 | Plan | A | (A) | A |\n\n| Reference | Kind | Issue | Date | Title | Status |\n| --- | --- | --- | --- | --- | --- |\n| SI-001 | instruction | A | 2026-01-05 | Do it | open |\n| RC-001 | cloud |  | 2026-02-01 | Cloud | closed |";
        assert_eq!(md, want_md);
        assert_eq!(changelog_markdown(&empty_history(), None, &json!({})), "Nothing has been issued yet.");
        let hj = history_json(&h, Some(&json!({ "i1": "a|b|c" })));
        assert!(hj.starts_with("{\n \"format\": \"cadcraft-issues\",\n \"version\": 1,\n \"issues\": [\n  {\n   \"id\": \"i1\","));
        assert!(hj.contains("\"prints\": {\n  \"i1\": \"a|b|c\"\n }\n}"));
        let rd = read_history_json(&hj);
        assert_eq!(rd["ok"], json!(true));
        assert_eq!(rd["prints"], json!({ "i1": "a|b|c" }));
        assert_eq!(rd["history"]["issues"].as_array().map_or(0, Vec::len), 2);
        assert_eq!(read_history_json("{oops"), json!({ "ok": false, "why": "json" }));
        assert_eq!(read_history_json("{\"format\":\"x\"}"), json!({ "ok": false, "why": "format" }));
        assert_eq!(read_history_json("{\"format\":\"cadcraft-issues\",\"version\":2}"), json!({ "ok": false, "why": "newer" }));
        let mut a = empty_history();
        a = add_issue(&a, &i1);
        a = put_record(&a, &json!({ "id": "r1", "kind": "note", "issue": "i1", "ref": "N-001", "title": "old", "at": "2026-01-01" }));
        let mut b = empty_history();
        b = add_issue(&b, &i2);
        b = put_record(&b, &json!({ "id": "r1", "kind": "note", "issue": "i1", "ref": "N-001", "title": "new", "at": "2026-02-01" }));
        let mg = merge_history(&a, &b);
        assert_eq!(mg["issues"].as_array().map_or(0, Vec::len), 2);
        assert_eq!(mg["records"][0]["title"], json!("new"));
        assert_eq!(mg["added"], json!({ "issues": 1, "records": 0 }));
        let fs = from_sheet_issues(
            &[
                json!({ "sheet": "assembly:B1", "number": "A-B1", "rev": "A", "date": "2026-01-02", "note": "issued", "hash": "h1" }),
                json!({ "sheet": "assembly:B2", "number": "A-B2", "rev": "B", "date": "2026-01-02", "note": "issued", "hash": "h2" }),
                json!({ "sheet": "assembly:B1", "number": "A-B1", "rev": "B", "date": "2026-02-02", "note": "rev", "hash": "h3" }),
            ],
            "detailcraft",
            "construction",
            Some(&json!({ "assembly:B1": "Beam B1" })),
        );
        let fis = fs["issues"].as_array().cloned().unwrap_or_default();
        assert_eq!(fis.len(), 2);
        assert_eq!(fis[0]["id"], json!("i14rezka"));
        assert_eq!(fis[0]["code"], json!("B"));
        assert_eq!(fis[0]["sheets"][0]["title"], json!("Beam B1"));
        assert_eq!(fis[0]["sheets"][1]["title"], json!(""));
        assert_eq!(fis[0]["sheets"][1]["state"], json!("first"));
        assert_eq!(fis[1]["id"], json!("i1f281kr"));
        assert_eq!(fis[1]["sheets"][0]["state"], json!("revised"));
        assert_eq!(fis[1]["sheets"][0]["rev"], json!("B"));
    }
}
