//! issuelog/history.js (0.10 BK.46, BK.48) — the one issue history: issues (sheets given out at a revision with a
//! print of what was on them), their element prints (packed beside the history), records against issues, the drawing
//! changelog (table / CSV / Markdown), the exchange JSON read/written between apps, history merging and the regrouping
//! of a per-sheet issue log. Host-free, pure (the JavaScript 0.14.0 `app/issuelog/history.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value as J};

use crate::doc_issue_fields::fnv as text_print_impl;
use crate::js::{self, locale_cmp_plain, num_str, str_num};

pub const FORMAT: &str = "cadcraft-issues";
pub const VERSION: i64 = 1;
pub const PURPOSES: [&str; 6] = ["information", "concept", "submission", "tender", "construction", "record"];
pub const RECORD_KINDS: [&str; 6] = ["instruction", "shop-drawing", "markup", "linked-model", "cloud", "note"];
pub const RECORD_STATES: [&str; 6] = ["open", "answered", "approved", "approved-as-noted", "revise", "closed"];
pub const LIMIT_ISSUES: usize = 500;
pub const LIMIT_SHEETS: usize = 2000;
pub const LIMIT_RECORDS: usize = 5000;
pub const LIMIT_ELEMENTS: usize = 60000;
pub const LIMIT_TEXT: usize = 2000;
pub const LIMIT_IDS: usize = 500;

const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn jobj(pairs: Vec<(&str, J)>) -> J {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    J::Object(m)
}
fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}
fn truthy(v: Option<&J>) -> bool {
    match v {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(J::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn truthy_str(v: Option<&J>) -> String {
    if truthy(v) { sval(v) } else { String::new() }
}
fn js_number(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(_) => f64::NAN,
    }
}

fn is_control(c: char) -> bool {
    let u = c as u32;
    u <= 0x08 || u == 0x0b || u == 0x0c || (0x0e..=0x1f).contains(&u) || u == 0x2028 || u == 0x2029
}

/// `str(v, n)`: string or number only; control characters removed, trimmed, cut to n.
pub fn str_clean(v: Option<&J>, n: usize) -> String {
    let raw = match v {
        Some(J::String(s)) => s.clone(),
        Some(J::Number(x)) => num_str(x.as_f64().unwrap_or(f64::NAN)),
        _ => return String::new(),
    };
    raw.chars().filter(|c| !is_control(*c)).collect::<String>().trim().chars().take(n).collect()
}

fn day_clean(v: Option<&J>) -> String {
    let s = truthy_str(v);
    let cs: Vec<char> = s.chars().collect();
    if cs.len() == 10 {
        let d = |i: usize| cs[i].is_ascii_digit();
        if d(0) && d(1) && d(2) && d(3) && cs[4] == '-' && d(5) && d(6) && cs[7] == '-' && d(8) && d(9) {
            return s;
        }
    }
    String::new()
}

/// `idOk(v)`: `[A-Za-z0-9._:$-]{1,80}`, else ''.
pub fn id_ok(v: Option<&J>) -> String {
    let s = sval(v);
    let cs: Vec<char> = s.chars().collect();
    if cs.is_empty() || cs.len() > 80 {
        return String::new();
    }
    if cs.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '$' | '-')) { s } else { String::new() }
}

fn id_of(v: &J) -> String {
    id_ok(Some(v))
}
fn str_list(v: Option<&J>, n: usize, f: fn(&J) -> String) -> Vec<J> {
    let Some(arr) = v.and_then(J::as_array) else { return Vec::new() };
    arr.iter().take(n).map(f).filter(|s| !s.is_empty()).map(J::String).collect()
}

/// The constants as JSON (`consts`).
pub fn consts_json() -> J {
    let mut pref = Map::new();
    pref.insert("instruction".into(), jstr("SI"));
    pref.insert("shop-drawing".into(), jstr("SD"));
    pref.insert("markup".into(), jstr("MK"));
    pref.insert("linked-model".into(), jstr("LM"));
    pref.insert("cloud".into(), jstr("RC"));
    pref.insert("note".into(), jstr("N"));
    jobj(vec![
        ("format", jstr(FORMAT)),
        ("version", jnum(VERSION as f64)),
        ("purposes", J::Array(PURPOSES.iter().map(|s| jstr(s)).collect())),
        ("kinds", J::Array(RECORD_KINDS.iter().map(|s| jstr(s)).collect())),
        ("states", J::Array(RECORD_STATES.iter().map(|s| jstr(s)).collect())),
        ("refPrefix", J::Object(pref)),
        (
            "limits",
            jobj(vec![
                ("issues", jnum(LIMIT_ISSUES as f64)),
                ("sheets", jnum(LIMIT_SHEETS as f64)),
                ("records", jnum(LIMIT_RECORDS as f64)),
                ("elements", jnum(LIMIT_ELEMENTS as f64)),
                ("text", jnum(LIMIT_TEXT as f64)),
                ("ids", jnum(LIMIT_IDS as f64)),
            ]),
        ),
    ])
}

/// `nextRev(rev)`: the revision letter after rev. I and O are skipped; Z → AA; a numbered revision counts up.
pub fn next_rev(rev: &str) -> String {
    let r = rev.to_uppercase();
    if r.is_empty() {
        return "A".to_string();
    }
    // /^([A-Z]*?)(\d+)$/
    let cs: Vec<char> = r.chars().collect();
    let mut i = cs.len();
    while i > 0 && cs[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i < cs.len() && cs[..i].iter().all(|c| c.is_ascii_uppercase()) {
        let prefix: String = cs[..i].iter().collect();
        let digits: String = cs[i..].iter().collect();
        let n = str_num(&digits);
        let next = (n + 1.0).trunc();
        let next_s = if next.is_finite() { format!("{}", next as i128) } else { "0".to_string() };
        let pad = digits.chars().count();
        let mut out = prefix;
        for _ in next_s.chars().count()..pad {
            out.push('0');
        }
        out.push_str(&next_s);
        return out;
    }
    let mut digits: Vec<i32> = Vec::new();
    for c in r.chars() {
        let idx = LETTERS.iter().position(|x| *x as char == c);
        match idx {
            Some(k) => digits.push(k as i32),
            None => return "A".to_string(),
        }
    }
    let mut i = digits.len() as i32 - 1;
    while i >= 0 && digits[i as usize] == LETTERS.len() as i32 - 1 {
        digits[i as usize] = 0;
        i -= 1;
    }
    if i < 0 {
        digits.insert(0, 0);
    } else {
        digits[i as usize] += 1;
    }
    digits.iter().map(|d| LETTERS[*d as usize] as char).collect()
}

/// `textPrint(text)`: FNV-1a 32 bit base 36 (a print, not a secret).
pub fn text_print(text: &str) -> String {
    text_print_impl(text)
}

fn js_json_scalar(v: &J) -> String {
    match v {
        J::Null => "null".to_string(),
        J::Bool(b) => b.to_string(),
        J::Number(n) => n.as_f64().filter(|x| x.is_finite()).map(num_str).unwrap_or_else(|| "null".to_string()),
        J::String(s) => serde_json::to_string(s).unwrap_or_default(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// `stable(v)`: JSON with object keys sorted, so the same value always prints the same.
pub fn stable(v: &J) -> String {
    match v {
        J::Array(a) => format!("[{}]", a.iter().map(stable).collect::<Vec<_>>().join(",")),
        J::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .iter()
                .map(|k| {
                    let val = o.get(*k).unwrap_or(&J::Null);
                    format!("{}:{}", serde_json::to_string(k).unwrap_or_default(), stable(val))
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        _ => js_json_scalar(v),
    }
}

/// `sheetPrint(sheet, parts)`: a sheet's print (set-up and the prints of the parts drawn on it).
pub fn sheet_print(sheet: &J, parts: &[String]) -> String {
    let mut sorted = parts.to_vec();
    sorted.sort();
    text_print(&format!("{}|{}", stable(sheet), sorted.join(",")))
}

fn precise(v: &J) -> J {
    match v {
        J::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if x.is_finite() {
                let s = cc_m3d::js::to_precision(x, 6);
                let y = str_num(&s);
                js::jn(y)
            } else {
                v.clone()
            }
        }
        J::Array(a) => J::Array(a.iter().map(precise).collect()),
        other => other.clone(),
    }
}

/// `elementPrint(props, shape)`: `{ p, g }` prints of properties and of place and shape (numbers rounded to 6
/// significant places first).
pub fn element_print(props: &J, shape: &J) -> J {
    jobj(vec![("p", jstr(&text_print(&stable(props)))), ("g", jstr(&text_print(&stable(&precise(shape)))))])
}

fn clean_scope(s: Option<&J>) -> J {
    let Some(o) = s.and_then(J::as_object) else { return J::Null };
    let storeys = str_list(o.get("storeys"), 200, id_of);
    let classes = str_list(o.get("classes"), 100, |c| str_clean(Some(c), 60));
    jobj(vec![("all", J::Bool(truthy(o.get("all")))), ("storeys", J::Array(storeys)), ("classes", J::Array(classes))])
}

fn clean_sheet(s: &J) -> Option<J> {
    let id = id_ok(s.get("id"));
    if id.is_empty() {
        return None;
    }
    let state = match s.get("state").and_then(J::as_str) {
        Some(v) if matches!(v, "first" | "revised" | "unchanged") => v.to_string(),
        _ => "first".to_string(),
    };
    Some(jobj(vec![
        ("id", jstr(&id)),
        ("number", jstr(&str_clean(s.get("number"), 40))),
        ("title", jstr(&str_clean(s.get("title"), 160))),
        ("rev", jstr(&str_clean(s.get("rev"), 12))),
        ("hash", jstr(&str_clean(s.get("hash"), 40))),
        ("def", jstr(&str_clean(s.get("def"), 40))),
        ("state", jstr(&state)),
        ("scope", clean_scope(s.get("scope"))),
    ]))
}

fn clean_file(f: Option<&J>) -> J {
    let Some(o) = f.and_then(J::as_object) else { return J::Null };
    let name = str_clean(o.get("name"), 200);
    if name.is_empty() {
        return J::Null;
    }
    let bytes_n = js_number(o.get("bytes"));
    let bytes = if !bytes_n.is_finite() || bytes_n == 0.0 { 0.0 } else { js::round(bytes_n).max(0.0) };
    let sha_raw = sval(o.get("sha256"));
    let sc: Vec<char> = sha_raw.chars().collect();
    let sha_ok = sc.len() == 64 && sc.iter().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
    jobj(vec![("name", jstr(&name)), ("bytes", jnum(bytes)), ("sha256", jstr(if sha_ok { &sha_raw } else { "" }))])
}

/// `cleanIssue(x)`: a checked issue or None (id required).
pub fn clean_issue(x: &J) -> Option<J> {
    let id = id_ok(x.get("id"));
    if id.is_empty() {
        return None;
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut sheets: Vec<J> = Vec::new();
    if let Some(arr) = x.get("sheets").and_then(J::as_array) {
        for s in arr.iter().take(LIMIT_SHEETS) {
            if let Some(cs) = clean_sheet(s) {
                let sid = sval(cs.get("id"));
                if seen.insert(sid) {
                    sheets.push(cs);
                }
            }
        }
    }
    let code = str_clean(x.get("code"), 12);
    let purpose_raw = sval(x.get("purpose"));
    let purpose = if PURPOSES.contains(&purpose_raw.as_str()) { purpose_raw } else { "information".to_string() };
    let el_n = js_number(x.get("elements"));
    let elements = if !el_n.is_finite() || el_n == 0.0 { 0.0 } else { js::round(el_n).max(0.0) };
    Some(jobj(vec![
        ("id", jstr(&id)),
        ("code", jstr(if code.is_empty() { "A" } else { &code })),
        ("purpose", jstr(&purpose)),
        ("name", jstr(&str_clean(x.get("name"), 160))),
        ("date", jstr(&day_clean(x.get("date")))),
        ("by", jstr(&str_clean(x.get("by"), 120))),
        ("note", jstr(&str_clean(x.get("note"), LIMIT_TEXT))),
        ("app", jstr(&str_clean(x.get("app"), 40))),
        ("stage", jstr(&str_clean(x.get("stage"), 40))),
        ("sheets", J::Array(sheets)),
        ("elements", jnum(elements)),
        ("snapshot", clean_file(x.get("snapshot"))),
    ]))
}

/// `cleanRecord(x)`: a checked record or None (valid id and kind required).
pub fn clean_record(x: &J) -> Option<J> {
    let id = id_ok(x.get("id"));
    let kind = sval(x.get("kind"));
    if id.is_empty() || !RECORD_KINDS.contains(&kind.as_str()) {
        return None;
    }
    let status_raw = sval(x.get("status"));
    let status = if RECORD_STATES.contains(&status_raw.as_str()) { status_raw } else { "open".to_string() };
    Some(jobj(vec![
        ("id", jstr(&id)),
        ("kind", jstr(&kind)),
        ("issue", jstr(&id_ok(x.get("issue")))),
        ("ref", jstr(&str_clean(x.get("ref"), 40))),
        ("title", jstr(&str_clean(x.get("title"), 200))),
        ("date", jstr(&day_clean(x.get("date")))),
        ("by", jstr(&str_clean(x.get("by"), 120))),
        ("note", jstr(&str_clean(x.get("note"), LIMIT_TEXT))),
        ("status", jstr(&status)),
        ("sheets", J::Array(str_list(x.get("sheets"), 200, |v| str_clean(Some(v), 40)))),
        ("elements", J::Array(str_list(x.get("elements"), LIMIT_IDS, id_of))),
        ("rev", jstr(&str_clean(x.get("rev"), 12))),
        ("link", jstr(&str_clean(x.get("link"), 500))),
        ("file", clean_file(x.get("file"))),
        ("app", jstr(&str_clean(x.get("app"), 40))),
        ("target", jstr(&str_clean(x.get("target"), 120))),
        ("at", jstr(&str_clean(x.get("at"), 40))),
    ]))
}

/// `emptyHistory()`.
pub fn empty_history() -> J {
    jobj(vec![("format", jstr(FORMAT)), ("version", jnum(VERSION as f64)), ("issues", J::Array(vec![])), ("records", J::Array(vec![]))])
}

/// `cleanHistory(raw)`: issues and records cleaned, unique by id, bounded.
pub fn clean_history(raw: &J) -> J {
    let mut h = empty_history();
    if !raw.is_object() {
        return h;
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut issues: Vec<J> = Vec::new();
    if let Some(arr) = raw.get("issues").and_then(J::as_array) {
        for x in arr.iter().take(LIMIT_ISSUES) {
            if let Some(c) = clean_issue(x) {
                let id = sval(c.get("id"));
                if seen.insert(id) {
                    issues.push(c);
                }
            }
        }
    }
    let mut seen_r: HashSet<String> = HashSet::new();
    let mut records: Vec<J> = Vec::new();
    if let Some(arr) = raw.get("records").and_then(J::as_array) {
        for x in arr.iter().take(LIMIT_RECORDS) {
            if let Some(c) = clean_record(x) {
                let id = sval(c.get("id"));
                if seen_r.insert(id) {
                    records.push(c);
                }
            }
        }
    }
    if let Some(o) = h.as_object_mut() {
        o.insert("issues".into(), J::Array(issues));
        o.insert("records".into(), J::Array(records));
    }
    h
}

// ------------------------------------------------------------------------------------------------ element prints
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ElemPrint {
    pub p: String,
    pub g: String,
    pub c: String,
    pub s: String,
}
impl ElemPrint {
    pub fn json(&self) -> J {
        jobj(vec![("p", jstr(&self.p)), ("g", jstr(&self.g)), ("c", jstr(&self.c)), ("s", jstr(&self.s))])
    }
}

fn word_of(v: &str) -> String {
    str_clean(Some(&jstr(v)), 60)
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '$' | '-') { c } else { '_' })
        .collect()
}

/// `packPrints(map)`: classes and storeys as index lists, then `guid p g c s;…` in one text.
pub fn pack_prints(lines: &[(String, ElemPrint)]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut cls: Vec<String> = Vec::new();
    let mut sto: Vec<String> = Vec::new();
    let mut rows: Vec<String> = Vec::new();
    let ix = |arr: &mut Vec<String>, v: String| -> usize {
        if let Some(i) = arr.iter().position(|x| *x == v) {
            i
        } else {
            arr.push(v);
            arr.len() - 1
        }
    };
    for (g, e) in lines {
        if id_ok(Some(&jstr(g))).is_empty() || rows.len() >= LIMIT_ELEMENTS {
            continue;
        }
        let cp = word_of(&e.p);
        let cg = word_of(&e.g);
        let ci = ix(&mut cls, word_of(&e.c));
        let si = ix(&mut sto, word_of(&e.s));
        rows.push(format!("{g} {cp} {cg} {ci} {si}"));
    }
    format!("{}|{}|{}", cls.join(","), sto.join(","), rows.join(";"))
}

/// `unpackPrints(text)`: the packed text back as (guid, print) pairs.
pub fn unpack_prints(text: &str) -> Vec<(String, ElemPrint)> {
    let mut out: Vec<(String, ElemPrint)> = Vec::new();
    let parts: Vec<&str> = text.split('|').collect();
    if parts.len() != 3 {
        return out;
    }
    let cls: Vec<&str> = parts[0].split(',').collect();
    let sto: Vec<&str> = parts[1].split(',').collect();
    for line in parts[2].split(';') {
        let f: Vec<&str> = line.split(' ').collect();
        if f.len() != 5 || id_ok(Some(&jstr(f[0]))).is_empty() || out.len() >= LIMIT_ELEMENTS {
            continue;
        }
        let idx = |s: &str| -> usize {
            let x = str_num(s);
            if x.is_finite() && x >= 0.0 && x == x.trunc() && x < 1e9 { x as usize } else { usize::MAX }
        };
        let c = *cls.get(idx(f[3])).unwrap_or(&"");
        let s = *sto.get(idx(f[4])).unwrap_or(&"");
        out.push((f[0].to_string(), ElemPrint { p: f[1].to_string(), g: f[2].to_string(), c: c.to_string(), s: s.to_string() }));
    }
    out
}

/// `comparePrints(old, now)`: `{ added, removed, changed: [{guid, props, shape}], same }`.
pub fn compare_prints(old: &[(String, ElemPrint)], now: &[(String, ElemPrint)]) -> J {
    let mut added: Vec<J> = Vec::new();
    let mut removed: Vec<J> = Vec::new();
    let mut changed: Vec<J> = Vec::new();
    let mut same = 0usize;
    let find = |list: &[(String, ElemPrint)], g: &str| list.iter().find(|(k, _)| k == g).map(|(_, e)| e.clone());
    for (g, a) in old {
        match find(now, g) {
            None => removed.push(jstr(g)),
            Some(b) => {
                let props = a.p != b.p;
                let shape = a.g != b.g;
                if props || shape {
                    changed.push(jobj(vec![("guid", jstr(g)), ("props", J::Bool(props)), ("shape", J::Bool(shape))]));
                } else {
                    same += 1;
                }
            }
        }
    }
    for (g, _) in now {
        if !old.iter().any(|(k, _)| k == g) {
            added.push(jstr(g));
        }
    }
    jobj(vec![("added", J::Array(added)), ("removed", J::Array(removed)), ("changed", J::Array(changed)), ("same", jnum(same as f64))])
}

fn in_scope(scope: Option<&J>, e: Option<&ElemPrint>) -> bool {
    let Some(scope) = scope.and_then(J::as_object) else { return false };
    let Some(e) = e else { return false };
    if truthy(scope.get("all")) {
        return true;
    }
    let has_in = |k: &str, val: &str| scope.get(k).and_then(J::as_array).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(val)));
    has_in("storeys", &e.s) || has_in("classes", &e.c)
}

fn history_issues(h: &J) -> Vec<J> {
    h.get("issues").and_then(J::as_array).cloned().unwrap_or_default()
}
fn history_records(h: &J) -> Vec<J> {
    h.get("records").and_then(J::as_array).cloned().unwrap_or_default()
}

/// `lastIssueOf(history, sheetId, before)`: the last issue holding the sheet (stop before an issue id when given).
pub fn last_issue_of(history: &J, sheet_id: &str, before: Option<&str>) -> Option<(J, J)> {
    let issues = history_issues(history);
    let end: usize = match before {
        Some(b) => match issues.iter().position(|x| sval(x.get("id")) == b) {
            Some(k) => k,
            None => issues.len(),
        },
        None => issues.len(),
    };
    let mut i = end;
    while i > 0 {
        i -= 1;
        if let Some(sheets) = issues[i].get("sheets").and_then(J::as_array) {
            if let Some(s) = sheets.iter().find(|s| sval(s.get("id")) == sheet_id) {
                return Some((issues[i].clone(), s.clone()));
            }
        }
    }
    None
}

/// `sheetRev(history, sheetId)`: the revision the sheet last had, or ''.
pub fn sheet_rev(history: &J, sheet_id: &str) -> String {
    last_issue_of(history, sheet_id, None).map(|(_, s)| sval(s.get("rev"))).unwrap_or_default()
}

/// `nextCode(history)`: the code a new issue would take.
pub fn next_code(history: &J) -> String {
    let issues = history_issues(history);
    let last_code = issues.last().map(|i| sval(i.get("code"))).unwrap_or_default();
    next_rev(&last_code)
}

/// `planIssue(history, { ... })`: a new issue worked out against the history (first / revised / unchanged sheets).
pub fn plan_issue(history: &J, spec: &J) -> J {
    let c0 = str_clean(spec.get("code"), 12);
    let c = if c0.is_empty() { next_code(history) } else { c0 };
    let mut out: Vec<J> = Vec::new();
    let sheets = spec.get("sheets").and_then(J::as_array).cloned().unwrap_or_default();
    for s in &sheets {
        let sid = sval(s.get("id"));
        let last = last_issue_of(history, &sid, None);
        let last_hash = last.as_ref().map(|(_, ls)| sval(ls.get("hash"))).unwrap_or_default();
        let cur_hash = sval(s.get("hash"));
        let state = match &last {
            None => "first",
            Some(_) if last_hash != cur_hash => "revised",
            Some(_) => "unchanged",
        };
        let rev = if state == "unchanged" { last.as_ref().map(|(_, ls)| sval(ls.get("rev"))).unwrap_or_default() } else { c.clone() };
        out.push(jobj(vec![
            ("id", jstr(&sid)),
            ("number", s.get("number").cloned().unwrap_or(J::Null)),
            ("title", s.get("title").cloned().unwrap_or(J::Null)),
            ("hash", s.get("hash").cloned().unwrap_or(J::Null)),
            ("def", jstr(&truthy_str(s.get("def")))),
            (
                "scope",
                match s.get("scope") {
                    Some(v) if truthy(Some(v)) => v.clone(),
                    _ => J::Null,
                },
            ),
            ("state", jstr(state)),
            ("rev", jstr(&rev)),
        ]));
    }
    let date = sval(spec.get("date"));
    let name = sval(spec.get("name"));
    let ids_hash: String = out.iter().map(|s| format!("{}{}", sval(s.get("id")), sval(s.get("hash")))).collect::<Vec<_>>().join(",");
    let auto_id = format!("i{}", text_print(&format!("{c}|{date}|{name}|{}|{ids_hash}", history_issues(history).len())));
    let id = if truthy(spec.get("id")) { sval(spec.get("id")) } else { auto_id };
    let mut m = match spec {
        J::Object(o) => o.clone(),
        _ => Map::new(),
    };
    m.insert("id".into(), jstr(&id));
    m.insert("code".into(), jstr(&c));
    m.insert("sheets".into(), J::Array(out));
    let candidate = J::Object(m);
    clean_issue(&candidate).unwrap_or(J::Null)
}

/// `addIssue(history, issue)`: the issue replaced by id, appended, at most 500.
pub fn add_issue(history: &J, issue: &J) -> J {
    let Some(x) = clean_issue(issue) else { return history.clone() };
    let xid = sval(x.get("id"));
    let mut next: Vec<J> = history_issues(history).into_iter().filter(|i| sval(i.get("id")) != xid).collect();
    next.push(x);
    let len = next.len();
    if len > LIMIT_ISSUES {
        next = next.into_iter().skip(len - LIMIT_ISSUES).collect();
    }
    let mut out = history.clone();
    if let Some(o) = out.as_object_mut() {
        o.insert("issues".into(), J::Array(next));
    }
    out
}

/// `removeIssue(history, id)`: the issue gone; its records stay, unattached (`issue: ''`).
pub fn remove_issue(history: &J, id: &str) -> J {
    let issues: Vec<J> = history_issues(history).into_iter().filter(|i| sval(i.get("id")) != id).collect();
    let records: Vec<J> = history_records(history)
        .into_iter()
        .map(|r| {
            if sval(r.get("issue")) == id {
                let mut m = match r {
                    J::Object(o) => o,
                    _ => Map::new(),
                };
                m.insert("issue".into(), jstr(""));
                J::Object(m)
            } else {
                r
            }
        })
        .collect();
    let mut out = history.clone();
    if let Some(o) = out.as_object_mut() {
        o.insert("issues".into(), J::Array(issues));
        o.insert("records".into(), J::Array(records));
    }
    out
}

/// `changesSince(issue, { sheets, prints, oldPrints })`.
pub fn changes_since(issue: &J, sheets: &[J], prints: Option<&[(String, ElemPrint)]>, old_prints: Option<&[(String, ElemPrint)]>) -> J {
    let els: Option<J> = match (prints, old_prints) {
        (Some(now), Some(old)) if !old.is_empty() => Some(compare_prints(old, now)),
        _ => None,
    };
    let find_print = |list: Option<&[(String, ElemPrint)]>, g: &str| -> Option<ElemPrint> {
        list.and_then(|l| l.iter().find(|(k, _)| k == g).map(|(_, e)| e.clone()))
    };
    let empty_el = || jobj(vec![("added", J::Array(vec![])), ("removed", J::Array(vec![])), ("changed", J::Array(vec![]))]);
    let touch = |scope: Option<&J>| -> J {
        let mut o_add: Vec<J> = Vec::new();
        let mut o_rem: Vec<J> = Vec::new();
        let mut o_chg: Vec<J> = Vec::new();
        if let (Some(e), Some(_)) = (&els, scope) {
            for g in e.get("added").and_then(J::as_array).cloned().unwrap_or_default() {
                let gs = sval(Some(&g));
                if in_scope(scope, find_print(prints, &gs).as_ref()) {
                    o_add.push(jstr(&gs));
                }
            }
            for g in e.get("removed").and_then(J::as_array).cloned().unwrap_or_default() {
                let gs = sval(Some(&g));
                if in_scope(scope, find_print(old_prints, &gs).as_ref()) {
                    o_rem.push(jstr(&gs));
                }
            }
            for c in e.get("changed").and_then(J::as_array).cloned().unwrap_or_default() {
                let gs = sval(c.get("guid"));
                if in_scope(scope, find_print(prints, &gs).as_ref()) || in_scope(scope, find_print(old_prints, &gs).as_ref()) {
                    o_chg.push(jstr(&gs));
                }
            }
        }
        jobj(vec![("added", J::Array(o_add)), ("removed", J::Array(o_rem)), ("changed", J::Array(o_chg))])
    };
    let now: HashMap<String, J> = sheets.iter().map(|s| (sval(s.get("id")), s.clone())).collect();
    let mut rows: Vec<J> = Vec::new();
    for s in issue.get("sheets").and_then(J::as_array).cloned().unwrap_or_default() {
        let sid = sval(s.get("id"));
        let Some(cur) = now.get(&sid) else {
            rows.push(jobj(vec![
                ("id", jstr(&sid)),
                ("number", s.get("number").cloned().unwrap_or(J::Null)),
                ("title", s.get("title").cloned().unwrap_or(J::Null)),
                ("rev", s.get("rev").cloned().unwrap_or(J::Null)),
                ("state", jstr("removed")),
                ("why", J::Array(vec![])),
                ("elements", empty_el()),
            ]));
            continue;
        };
        let e = touch(s.get("scope"));
        let mut why: Vec<J> = Vec::new();
        let n_add = e.get("added").and_then(J::as_array).map(Vec::len).unwrap_or(0);
        let n_rem = e.get("removed").and_then(J::as_array).map(Vec::len).unwrap_or(0);
        let n_chg = e.get("changed").and_then(J::as_array).map(Vec::len).unwrap_or(0);
        let els_n = n_add + n_rem + n_chg;
        let s_def = truthy_str(s.get("def"));
        let c_def = truthy_str(cur.get("def"));
        let sheet_why = if !s_def.is_empty() && !c_def.is_empty() {
            s_def != c_def
        } else {
            sval(cur.get("hash")) != sval(s.get("hash")) && els_n == 0
        };
        if sheet_why {
            why.push(jstr("sheet"));
        }
        if els_n > 0 {
            why.push(jstr("elements"));
        }
        if why.is_empty() && sval(cur.get("hash")) != sval(s.get("hash")) {
            why.push(jstr("sheet"));
        }
        rows.push(jobj(vec![
            ("id", jstr(&sid)),
            ("number", cur.get("number").cloned().unwrap_or(J::Null)),
            ("title", cur.get("title").cloned().unwrap_or(J::Null)),
            ("rev", s.get("rev").cloned().unwrap_or(J::Null)),
            ("state", jstr(if why.is_empty() { "same" } else { "changed" })),
            ("why", J::Array(why)),
            ("elements", e),
        ]));
    }
    let issue_sheets = issue.get("sheets").and_then(J::as_array).cloned().unwrap_or_default();
    for s in sheets {
        let sid = sval(s.get("id"));
        if !issue_sheets.iter().any(|x| sval(x.get("id")) == sid) {
            rows.push(jobj(vec![
                ("id", jstr(&sid)),
                ("number", s.get("number").cloned().unwrap_or(J::Null)),
                ("title", s.get("title").cloned().unwrap_or(J::Null)),
                ("rev", jstr("")),
                ("state", jstr("added")),
                ("why", J::Array(vec![])),
                ("elements", empty_el()),
            ]));
        }
    }
    let mut same = 0usize;
    let mut changed = 0usize;
    let mut added = 0usize;
    let mut removed = 0usize;
    for r in &rows {
        match sval(r.get("state")).as_str() {
            "same" => same += 1,
            "changed" => changed += 1,
            "added" => added += 1,
            "removed" => removed += 1,
            _ => {}
        }
    }
    jobj(vec![
        ("sheets", J::Array(rows)),
        ("elements", els.unwrap_or(J::Null)),
        (
            "counts",
            jobj(vec![
                ("same", jnum(same as f64)),
                ("changed", jnum(changed as f64)),
                ("added", jnum(added as f64)),
                ("removed", jnum(removed as f64)),
            ]),
        ),
    ])
}

fn ref_prefix(kind: &str) -> &'static str {
    match kind {
        "instruction" => "SI",
        "shop-drawing" => "SD",
        "markup" => "MK",
        "linked-model" => "LM",
        "cloud" => "RC",
        _ => "N",
    }
}

/// `nextRef(history, kind, extra)`: the next reference like `SI-003`.
pub fn next_ref(history: &J, kind: &str, extra: &[J]) -> String {
    let pre = ref_prefix(kind);
    let mut n = 0i64;
    let mut all = history_records(history);
    all.extend(extra.iter().cloned());
    for r in &all {
        let rref = sval(r.get("ref"));
        if let Some(rest) = rref.strip_prefix(&format!("{pre}-")) {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(v) = rest.parse::<i64>() {
                    n = n.max(v);
                }
            }
        }
    }
    format!("{pre}-{:03}", n + 1)
}

/// `putRecord(history, record)`: the record replaced by id or appended, at most 5000.
pub fn put_record(history: &J, record: &J) -> J {
    let Some(r) = clean_record(record) else { return history.clone() };
    let rid = sval(r.get("id"));
    let recs = history_records(history);
    let records: Vec<J> = match recs.iter().position(|x| sval(x.get("id")) == rid) {
        None => {
            let mut v = recs;
            v.push(r);
            let len = v.len();
            if len > LIMIT_RECORDS { v.into_iter().skip(len - LIMIT_RECORDS).collect() } else { v }
        }
        Some(at) => recs.into_iter().enumerate().map(|(i, x)| if i == at { r.clone() } else { x }).collect(),
    };
    let mut out = history.clone();
    if let Some(o) = out.as_object_mut() {
        o.insert("records".into(), J::Array(records));
    }
    out
}

/// `dropRecord(history, id)`.
pub fn drop_record(history: &J, id: &str) -> J {
    let records: Vec<J> = history_records(history).into_iter().filter(|r| sval(r.get("id")) != id).collect();
    let mut out = history.clone();
    if let Some(o) = out.as_object_mut() {
        o.insert("records".into(), J::Array(records));
    }
    out
}

/// `recordsFor(history, { issue, sheet, kind, extra })`.
pub fn records_for(history: &J, issue: Option<&str>, sheet: Option<&str>, kind: Option<&str>, extra: &[J]) -> Vec<J> {
    let mut all = history_records(history);
    for x in extra.iter().take(LIMIT_RECORDS) {
        if let Some(c) = clean_record(x) {
            all.push(c);
        }
    }
    all.into_iter()
        .filter(|r| {
            issue.is_none_or(|i| sval(r.get("issue")) == i)
                && kind.is_none_or(|k| sval(r.get("kind")) == k)
                && sheet.is_none_or(|s| r.get("sheets").and_then(J::as_array).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(s))))
        })
        .collect()
}

fn by_number(a: &J, b: &J) -> Ordering {
    js::locale_cmp(&sval(a.get("number")), &sval(b.get("number"))).then_with(|| locale_cmp_plain(&sval(a.get("id")), &sval(b.get("id"))))
}

/// `changelog(history, { records })`: issues, sheets by issue, and records with their issue codes.
pub fn changelog(history: &J, extra_records: &[J]) -> J {
    let all = records_for(history, None, None, None, extra_records);
    let issues_h = history_issues(history);
    let code: HashMap<String, String> = issues_h.iter().map(|i| (sval(i.get("id")), sval(i.get("code")))).collect();
    let issues: Vec<J> = issues_h
        .iter()
        .map(|i| {
            let (mut first, mut revised, mut unchanged) = (0usize, 0usize, 0usize);
            let sheets = i.get("sheets").and_then(J::as_array).cloned().unwrap_or_default();
            for s in &sheets {
                match sval(s.get("state")).as_str() {
                    "first" => first += 1,
                    "revised" => revised += 1,
                    "unchanged" => unchanged += 1,
                    _ => {}
                }
            }
            let iid = sval(i.get("id"));
            let recs = all.iter().filter(|r| sval(r.get("issue")) == iid).count();
            jobj(vec![
                ("id", jstr(&iid)),
                ("code", i.get("code").cloned().unwrap_or(J::Null)),
                ("date", i.get("date").cloned().unwrap_or(J::Null)),
                ("purpose", i.get("purpose").cloned().unwrap_or(J::Null)),
                ("name", i.get("name").cloned().unwrap_or(J::Null)),
                ("by", i.get("by").cloned().unwrap_or(J::Null)),
                ("note", i.get("note").cloned().unwrap_or(J::Null)),
                ("stage", i.get("stage").cloned().unwrap_or(J::Null)),
                ("app", i.get("app").cloned().unwrap_or(J::Null)),
                ("sheets", jnum(sheets.len() as f64)),
                ("first", jnum(first as f64)),
                ("revised", jnum(revised as f64)),
                ("unchanged", jnum(unchanged as f64)),
                ("records", jnum(recs as f64)),
            ])
        })
        .collect();
    let mut sheet_order: Vec<String> = Vec::new();
    let mut sheet_rows: HashMap<String, J> = HashMap::new();
    let n_issues = issues_h.len();
    for (k, i) in issues_h.iter().enumerate() {
        let iid = sval(i.get("id"));
        let icode = sval(i.get("code"));
        for s in i.get("sheets").and_then(J::as_array).cloned().unwrap_or_default() {
            let sid = sval(s.get("id"));
            if !sheet_rows.contains_key(&sid) {
                sheet_order.push(sid.clone());
                let mut m = Map::new();
                m.insert("id".into(), jstr(&sid));
                m.insert("number".into(), s.get("number").cloned().unwrap_or(J::Null));
                m.insert("title".into(), s.get("title").cloned().unwrap_or(J::Null));
                m.insert("revs".into(), J::Array(vec![J::Null; n_issues]));
                m.insert("current".into(), jstr(""));
                sheet_rows.insert(sid.clone(), J::Object(m));
            }
            if let Some(row) = sheet_rows.get_mut(&sid).and_then(J::as_object_mut) {
                row.insert("number".into(), s.get("number").cloned().unwrap_or(J::Null));
                row.insert("title".into(), s.get("title").cloned().unwrap_or(J::Null));
                row.insert("current".into(), s.get("rev").cloned().unwrap_or(J::Null));
                if let Some(J::Array(revs)) = row.get_mut("revs") {
                    if let Some(slot) = revs.get_mut(k) {
                        *slot = jobj(vec![
                            ("issue", jstr(&iid)),
                            ("code", jstr(&icode)),
                            ("rev", s.get("rev").cloned().unwrap_or(J::Null)),
                            ("state", s.get("state").cloned().unwrap_or(J::Null)),
                        ]);
                    }
                }
            }
        }
    }
    let mut sheets: Vec<J> = sheet_order.iter().filter_map(|id| sheet_rows.get(id).cloned()).collect();
    sheets.sort_by(by_number);
    let records: Vec<J> = all
        .iter()
        .map(|r| {
            let mut m = match r {
                J::Object(o) => o.clone(),
                _ => Map::new(),
            };
            let c = code.get(&sval(r.get("issue"))).cloned().unwrap_or_default();
            m.insert("issueCode".into(), jstr(&c));
            J::Object(m)
        })
        .collect();
    jobj(vec![("issues", J::Array(issues)), ("sheets", J::Array(sheets)), ("records", J::Array(records))])
}

fn w_words(words: &J, k: &str, d: &str) -> String {
    match words.get(k) {
        Some(v) if truthy(Some(v)) => sval(Some(v)),
        _ => d.to_string(),
    }
}

/// `changelogTable(history, words, opts)` → `{ head, rows, log }`.
pub fn changelog_table(history: &J, words: &J, extra_records: &[J]) -> J {
    let log = changelog(history, extra_records);
    let issues = log.get("issues").and_then(J::as_array).cloned().unwrap_or_default();
    let sheets = log.get("sheets").and_then(J::as_array).cloned().unwrap_or_default();
    let mut head: Vec<J> = vec![jstr(&w_words(words, "sheet", "Sheet")), jstr(&w_words(words, "title", "Title"))];
    for i in &issues {
        let code = sval(i.get("code"));
        let date = sval(i.get("date"));
        head.push(jstr(&format!("{code}{}", if date.is_empty() { String::new() } else { format!(" {date}") })));
    }
    head.push(jstr(&w_words(words, "current", "Current revision")));
    let rows: Vec<J> = sheets
        .iter()
        .map(|s| {
            let mut row: Vec<J> = vec![s.get("number").cloned().unwrap_or(J::Null), s.get("title").cloned().unwrap_or(J::Null)];
            if let Some(revs) = s.get("revs").and_then(J::as_array) {
                for r in revs {
                    if r.is_null() {
                        row.push(jstr(""));
                    } else {
                        let rv = sval(r.get("rev"));
                        if sval(r.get("state")) == "unchanged" {
                            row.push(jstr(&format!("({rv})")));
                        } else {
                            row.push(jstr(&rv));
                        }
                    }
                }
            }
            row.push(s.get("current").cloned().unwrap_or(J::Null));
            J::Array(row)
        })
        .collect();
    jobj(vec![("head", J::Array(head)), ("rows", J::Array(rows)), ("log", log)])
}

fn numeric_cell(s: &str) -> bool {
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    if i < cs.len() && cs[i] == '-' {
        i += 1;
    }
    let st = i;
    while i < cs.len() && cs[i].is_ascii_digit() {
        i += 1;
    }
    if i == st {
        return false;
    }
    if i < cs.len() && (cs[i] == '.' || cs[i] == ',') {
        i += 1;
        let st2 = i;
        while i < cs.len() && cs[i].is_ascii_digit() {
            i += 1;
        }
        if i == st2 {
            return false;
        }
    }
    if i < cs.len() && (cs[i] == 'e' || cs[i] == 'E') {
        i += 1;
        if i < cs.len() && (cs[i] == '+' || cs[i] == '-') {
            i += 1;
        }
        let st3 = i;
        while i < cs.len() && cs[i].is_ascii_digit() {
            i += 1;
        }
        if i == st3 {
            return false;
        }
    }
    i == cs.len()
}

fn csv_cell(v: &J) -> String {
    let s = match v {
        J::Null => String::new(),
        J::String(x) => x.clone(),
        J::Number(n) => num_str(n.as_f64().unwrap_or(0.0)),
        other => other.to_string(),
    };
    let mut s = s;
    let first = s.chars().next();
    if first.is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')) && !numeric_cell(&s) {
        s = format!("'{s}");
    }
    if s.contains('"') || s.contains(',') || s.contains('\r') || s.contains('\n') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

fn csv_line(cells: &[J]) -> String {
    cells.iter().map(csv_cell).collect::<Vec<_>>().join(",")
}

fn str_cell(s: &str) -> J {
    jstr(s)
}

/// `changelogCsv(history, words, opts)`: three blocks in one CSV (issues, sheet-by-issue table, records), CRLF.
pub fn changelog_csv(history: &J, words: &J, extra_records: &[J]) -> String {
    let table = changelog_table(history, words, extra_records);
    let log = table.get("log").cloned().unwrap_or(J::Null);
    let issues = log.get("issues").and_then(J::as_array).cloned().unwrap_or_default();
    let records = log.get("records").and_then(J::as_array).cloned().unwrap_or_default();
    let w = |k: &str, d: &str| w_words(words, k, d);
    let mut out: Vec<String> = Vec::new();
    out.push(csv_line(&[
        str_cell(&w("issue", "Issue")),
        str_cell(&w("date", "Date")),
        str_cell(&w("purpose", "Purpose")),
        str_cell(&w("name", "Name")),
        str_cell(&w("by", "By")),
        str_cell(&w("sheets", "Sheets")),
        str_cell(&w("first", "First issue")),
        str_cell(&w("revised", "Revised")),
        str_cell(&w("unchanged", "Unchanged")),
        str_cell(&w("records", "Records")),
        str_cell(&w("note", "Note")),
    ]));
    for i in &issues {
        let purpose = sval(i.get("purpose"));
        out.push(csv_line(&[
            i.get("code").cloned().unwrap_or(J::Null),
            i.get("date").cloned().unwrap_or(J::Null),
            str_cell(&w(&format!("purpose.{purpose}"), &purpose)),
            i.get("name").cloned().unwrap_or(J::Null),
            i.get("by").cloned().unwrap_or(J::Null),
            i.get("sheets").cloned().unwrap_or(J::Null),
            i.get("first").cloned().unwrap_or(J::Null),
            i.get("revised").cloned().unwrap_or(J::Null),
            i.get("unchanged").cloned().unwrap_or(J::Null),
            i.get("records").cloned().unwrap_or(J::Null),
            i.get("note").cloned().unwrap_or(J::Null),
        ]));
    }
    out.push(String::new());
    out.push(csv_line(table.get("head").and_then(J::as_array).cloned().unwrap_or_default().as_slice()));
    for r in table.get("rows").and_then(J::as_array).cloned().unwrap_or_default() {
        out.push(csv_line(r.as_array().cloned().unwrap_or_default().as_slice()));
    }
    if !records.is_empty() {
        out.push(String::new());
        out.push(csv_line(&[
            str_cell(&w("ref", "Reference")),
            str_cell(&w("kind", "Kind")),
            str_cell(&w("issue", "Issue")),
            str_cell(&w("date", "Date")),
            str_cell(&w("title", "Title")),
            str_cell(&w("status", "Status")),
            str_cell(&w("sheets", "Sheets")),
            str_cell(&w("rev", "Revision")),
            str_cell(&w("by", "By")),
            str_cell(&w("link", "Link or file")),
            str_cell(&w("note", "Note")),
        ]));
        for r in &records {
            let kind = sval(r.get("kind"));
            let status = sval(r.get("status"));
            let sheets: Vec<String> =
                r.get("sheets").and_then(J::as_array).map(|a| a.iter().map(|x| sval(Some(x))).collect()).unwrap_or_default();
            let link = {
                let l = truthy_str(r.get("link"));
                if !l.is_empty() { l } else { truthy_str(r.get("file").and_then(|f| f.get("name"))) }
            };
            out.push(csv_line(&[
                r.get("ref").cloned().unwrap_or(J::Null),
                str_cell(&w(&format!("kind.{kind}"), &kind)),
                r.get("issueCode").cloned().unwrap_or(J::Null),
                r.get("date").cloned().unwrap_or(J::Null),
                r.get("title").cloned().unwrap_or(J::Null),
                str_cell(&w(&format!("status.{status}"), &status)),
                str_cell(&sheets.join(" ")),
                r.get("rev").cloned().unwrap_or(J::Null),
                r.get("by").cloned().unwrap_or(J::Null),
                str_cell(&link),
                r.get("note").cloned().unwrap_or(J::Null),
            ]));
        }
    }
    format!("{}\r\n", out.join("\r\n"))
}

fn md_cell(v: &J) -> String {
    let s = match v {
        J::Null => String::new(),
        J::String(x) => x.clone(),
        J::Number(n) => num_str(n.as_f64().unwrap_or(0.0)),
        other => other.to_string(),
    };
    // replace /\r?\n/g with ' '
    let mut flat = String::new();
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < cs.len() {
        if cs[i] == '\r' && i + 1 < cs.len() && cs[i + 1] == '\n' {
            flat.push(' ');
            i += 2;
            continue;
        }
        if cs[i] == '\n' {
            flat.push(' ');
            i += 1;
            continue;
        }
        flat.push(cs[i]);
        i += 1;
    }
    let mut out = String::new();
    for c in flat.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '|' | '#' | '[' | ']') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn md_rows(head: &[J], rows: &[J]) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("| {} |", head.iter().map(md_cell).collect::<Vec<_>>().join(" | ")));
    lines.push(format!("| {} |", head.iter().map(|_| "---").collect::<Vec<_>>().join(" | ")));
    for r in rows {
        let cells: Vec<String> = r.as_array().map(|a| a.iter().map(md_cell).collect()).unwrap_or_default();
        lines.push(format!("| {} |", cells.join(" | ")));
    }
    lines.join("\n")
}

/// `changelogMarkdown(history, words, opts)`: the changelog as Markdown tables.
pub fn changelog_markdown(history: &J, words: &J, extra_records: &[J]) -> String {
    let table = changelog_table(history, words, extra_records);
    let log = table.get("log").cloned().unwrap_or(J::Null);
    let issues = log.get("issues").and_then(J::as_array).cloned().unwrap_or_default();
    let records = log.get("records").and_then(J::as_array).cloned().unwrap_or_default();
    let w = |k: &str, d: &str| w_words(words, k, d);
    if issues.is_empty() {
        return w("none", "Nothing has been issued yet.");
    }
    let mut parts: Vec<String> = Vec::new();
    let head1: Vec<J> = vec![
        jstr(&w("issue", "Issue")),
        jstr(&w("date", "Date")),
        jstr(&w("purpose", "Purpose")),
        jstr(&w("sheets", "Sheets")),
        jstr(&w("revised", "Revised")),
        jstr(&w("note", "Note")),
    ];
    let rows1: Vec<J> = issues
        .iter()
        .map(|i| {
            let purpose = sval(i.get("purpose"));
            let nn: Vec<String> = [sval(i.get("name")), sval(i.get("note"))].into_iter().filter(|x| !x.is_empty()).collect();
            J::Array(vec![
                i.get("code").cloned().unwrap_or(J::Null),
                i.get("date").cloned().unwrap_or(J::Null),
                jstr(&w(&format!("purpose.{purpose}"), &purpose)),
                i.get("sheets").cloned().unwrap_or(J::Null),
                i.get("revised").cloned().unwrap_or(J::Null),
                jstr(&nn.join(": ")),
            ])
        })
        .collect();
    parts.push(md_rows(&head1, &rows1));
    parts.push(md_rows(
        table.get("head").and_then(J::as_array).cloned().unwrap_or_default().as_slice(),
        table.get("rows").and_then(J::as_array).cloned().unwrap_or_default().as_slice(),
    ));
    if !records.is_empty() {
        let head2: Vec<J> = vec![
            jstr(&w("ref", "Reference")),
            jstr(&w("kind", "Kind")),
            jstr(&w("issue", "Issue")),
            jstr(&w("date", "Date")),
            jstr(&w("title", "Title")),
            jstr(&w("status", "Status")),
        ];
        let rows2: Vec<J> = records
            .iter()
            .map(|r| {
                let kind = sval(r.get("kind"));
                let status = sval(r.get("status"));
                J::Array(vec![
                    r.get("ref").cloned().unwrap_or(J::Null),
                    jstr(&w(&format!("kind.{kind}"), &kind)),
                    r.get("issueCode").cloned().unwrap_or(J::Null),
                    r.get("date").cloned().unwrap_or(J::Null),
                    r.get("title").cloned().unwrap_or(J::Null),
                    jstr(&w(&format!("status.{status}"), &status)),
                ])
            })
            .collect();
        parts.push(md_rows(&head2, &rows2));
    }
    parts.join("\n\n")
}

/// `historyJson(history, { prints })`: the exchange file text (`JSON.stringify(…, null, 1)`).
pub fn history_json(history: &J, prints: Option<&J>) -> String {
    let h = clean_history(history);
    let mut m = match h {
        J::Object(o) => o,
        _ => Map::new(),
    };
    if let Some(J::Object(p)) = prints {
        if !p.is_empty() {
            m.insert("prints".into(), J::Object(p.clone()));
        }
    }
    let text = serde_json::to_string_pretty(&J::Object(m)).unwrap_or_default();
    // serde_json indents two spaces a level; JSON.stringify(…, null, 1) one
    text.split('\n')
        .map(|line| {
            let n = line.chars().take_while(|c| *c == ' ').count();
            if n > 0 && n % 2 == 0 { format!("{}{}", " ".repeat(n / 2), &line[n..]) } else { line.to_string() }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn read_history_value(raw: &J) -> J {
    if !raw.is_object() || raw.get("format").and_then(J::as_str) != Some(FORMAT) {
        return jobj(vec![("ok", J::Bool(false)), ("why", jstr("format"))]);
    }
    if js_number(raw.get("version")) > VERSION as f64 {
        return jobj(vec![("ok", J::Bool(false)), ("why", jstr("newer"))]);
    }
    let mut prints = Map::new();
    if let Some(p) = raw.get("prints").and_then(J::as_object) {
        for (k, v) in p {
            if !id_ok(Some(&jstr(k))).is_empty() {
                if let J::String(s) = v {
                    prints.insert(k.clone(), jstr(s));
                }
            }
        }
    }
    jobj(vec![("ok", J::Bool(true)), ("history", clean_history(raw)), ("prints", J::Object(prints))])
}

/// `readHistoryJson(text)`: `{ ok, history, prints }` or `{ ok: false, why: size|json|format|newer }`.
pub fn read_history_json(text: &str) -> J {
    if text.chars().count() > 64 * 1024 * 1024 {
        return jobj(vec![("ok", J::Bool(false)), ("why", jstr("size"))]);
    }
    match serde_json::from_str::<J>(text) {
        Ok(raw) => read_history_value(&raw),
        Err(_) => jobj(vec![("ok", J::Bool(false)), ("why", jstr("json"))]),
    }
}

/// `readHistoryJson(text | object)` when the caller already has the parsed value.
pub fn read_history_json_value(raw: &J) -> J {
    read_history_value(raw)
}

/// `mergeHistory(a, b)`: the union by issue and record id (a record's newer `at` wins).
pub fn merge_history(a: &J, b: &J) -> J {
    let a = clean_history(a);
    let b = clean_history(b);
    let a_issues = history_issues(&a);
    let b_issues = history_issues(&b);
    let have: HashSet<String> = a_issues.iter().map(|i| sval(i.get("id"))).collect();
    let fresh: Vec<J> = b_issues.iter().filter(|i| !have.contains(&sval(i.get("id")))).cloned().collect();
    let mut issues = a_issues.clone();
    issues.extend(fresh.iter().cloned());
    if !fresh.is_empty() {
        issues.sort_by(|x, y| {
            let xd = sval(x.get("date"));
            let yd = sval(y.get("date"));
            if !xd.is_empty() && !yd.is_empty() && xd != yd { locale_cmp_plain(&xd, &yd) } else { Ordering::Equal }
        });
    }
    let a_records = history_records(&a);
    let mut recs: js::OMap<String, J> = js::OMap::new();
    for r in &a_records {
        recs.set(sval(r.get("id")), r.clone());
    }
    let b_records = history_records(&b);
    for r in &b_records {
        let rid = sval(r.get("id"));
        let newer = match recs.get(&rid) {
            None => true,
            Some(m) => sval(r.get("at")) > sval(m.get("at")),
        };
        if newer {
            recs.set(rid, r.clone());
        }
    }
    let records: Vec<J> = recs.iter().map(|(_, v)| v.clone()).collect();
    let added_records = b_records.iter().filter(|r| !a_records.iter().any(|x| sval(x.get("id")) == sval(r.get("id")))).count();
    let mut m = match a {
        J::Object(o) => o,
        _ => Map::new(),
    };
    m.insert("issues".into(), J::Array(issues));
    m.insert("records".into(), J::Array(records));
    m.insert("added".into(), jobj(vec![("issues", jnum(fresh.len() as f64)), ("records", jnum(added_records as f64))]));
    J::Object(m)
}

fn replace_bad_chars(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '$' | '-') { c } else { '_' }).collect()
}

/// `fromSheetIssues(entries, { app, purpose, titles })`: a per-sheet issue log regrouped as issues by date and note.
pub fn from_sheet_issues(entries: &J, app: &str, purpose: &str, titles: Option<&HashMap<String, String>>) -> J {
    let mut h = empty_history();
    let mut keys: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<J>> = HashMap::new();
    if let Some(arr) = entries.as_array() {
        for e in arr {
            let k = format!("{}|{}", sval(e.get("date")), sval(e.get("note")));
            if !groups.contains_key(&k) {
                keys.push(k.clone());
                groups.insert(k.clone(), Vec::new());
            }
            if let Some(g) = groups.get_mut(&k) {
                g.push(e.clone());
            }
        }
    }
    keys.sort_by(|a, b| locale_cmp_plain(a, b));
    let mut seen: HashSet<String> = HashSet::new();
    for k in keys {
        let Some(g) = groups.get(&k) else { continue };
        let mut revs: Vec<String> = g.iter().map(|e| truthy_str(e.get("rev"))).collect();
        revs.sort_by(|a, b| a.chars().count().cmp(&b.chars().count()).then_with(|| locale_cmp_plain(a, b)));
        let code = revs.last().cloned().filter(|s| !s.is_empty()).unwrap_or_else(|| "A".to_string());
        let mut sheets: Vec<J> = Vec::new();
        for e in g {
            let raw_sheet = sval(e.get("sheet"));
            let id = id_ok(Some(&jstr(&replace_bad_chars(&raw_sheet))));
            let first = seen.insert(id.clone());
            if id.is_empty() {
                continue;
            }
            let title = titles.and_then(|m| m.get(&raw_sheet)).cloned().unwrap_or_default();
            sheets.push(jobj(vec![
                ("id", jstr(&id)),
                ("number", e.get("number").cloned().unwrap_or(J::Null)),
                ("title", jstr(&title)),
                ("rev", e.get("rev").cloned().unwrap_or(J::Null)),
                ("hash", jstr(&sval(e.get("hash")))),
                ("state", jstr(if first { "first" } else { "revised" })),
                ("scope", J::Null),
            ]));
        }
        let g0 = g.first().cloned().unwrap_or(J::Null);
        let issue = jobj(vec![
            ("id", jstr(&format!("i{}", text_print(&format!("{app}|{k}"))))),
            ("code", jstr(&code)),
            ("purpose", jstr(purpose)),
            ("name", jstr("")),
            ("date", g0.get("date").cloned().unwrap_or(J::Null)),
            ("by", jstr("")),
            ("note", g0.get("note").cloned().unwrap_or(J::Null)),
            ("app", jstr(app)),
            ("sheets", J::Array(sheets)),
        ]);
        h = add_issue(&h, &issue);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }
    fn ep(p: &str, g: &str, c: &str, s: &str) -> ElemPrint {
        ElemPrint { p: p.into(), g: g.into(), c: c.into(), s: s.into() }
    }
    #[test]
    fn issue_history_pure_functions_match_the_js_oracle() {
        let o = j(include_str!("doc_issue_history_oracle.json"));
        assert_eq!(consts_json(), o["consts"]);
        let nr: Vec<J> = ["", "A", "B", "Z", "AA", "AZ", "H", "J", "P1", "P9", "03", "009", "P01", "ABZ"]
            .iter()
            .map(|r| json!([r, next_rev(r)]))
            .collect();
        assert_eq!(J::Array(nr), o["nextRev"]);
        assert_eq!(json!([text_print(""), text_print("hello world"), text_print("Ünicode ✓"), text_print("sheet-3|def")]), o["textPrint"]);
        let sheet = json!({"number": "A-101", "title": "Plan", "rev": "A"});
        assert_eq!(
            json!([
                sheet_print(&sheet, &[]),
                sheet_print(&sheet, &["b".into(), "a".into(), "c".into()]),
                sheet_print(&sheet, &["a".into()])
            ]),
            o["sheetPrint"]
        );
        assert_eq!(
            json!([
                element_print(
                    &json!({"a": 1, "b": "x", "nested": {"k": 1.23456789}}),
                    &json!({"p": [1.23456789, 0.000123456789], "m": {"x": 5.55555555}})
                ),
                element_print(&j("[]"), &j("[]"))
            ]),
            o["elementPrint"]
        );
        let cr = |v: J| -> J { clean_record(&v).unwrap_or(J::Null) };
        assert_eq!(
            json!([
                cr(J::Null),
                cr(json!({"id": "bad id!", "kind": "note"})),
                cr(json!({"id": "r1", "kind": "evil"})),
                cr(
                    json!({"id": "r-1", "kind": "instruction", "issue": "i1", "ref": "SI-003", "title": "  Move  wall ", "date": "2026-12-20", "by": "Ann", "note": "a\u{1}b", "status": "evil", "sheets": ["A-1", "A-2", 7, ""], "elements": ["0aBcDeFgHiJkLmNoPqRsTu", "bad!"], "rev": "B", "link": "x", "file": {"name": "si.pdf", "bytes": 12.6, "sha256": "a".repeat(64)}, "app": "bim", "target": "t", "at": "2026-12-20T10:00:00Z"})
                ),
            ]),
            o["cleanRecord"]
        );
        let ch = clean_history(
            &json!({"issues": [{"id": "i1", "code": "A", "purpose": "tender", "date": "2026-12-01", "sheets": [{"id": "sheet-1", "number": "A-1", "title": "Plan", "rev": "A", "hash": "h1", "state": "first", "scope": {"all": false, "storeys": ["lvl1"], "classes": ["IfcWall", 5]}}, {"id": "sheet-1", "rev": "B"}, {"id": ""}]}, {"id": "i1", "code": "B"}, {"id": "bad id"}], "records": [{"id": "r1", "kind": "note", "issue": "i1", "ref": "N-001"}, {"id": "r1", "kind": "cloud"}, {"id": "bad id", "kind": "note"}]}),
        );
        assert_eq!(ch, o["cleanHistory"]);
        assert_eq!(
            json!([clean_history(&J::Null), clean_history(&j("\"x\"")), clean_history(&j("[]")), empty_history()]),
            o["cleanHistoryBad"]
        );
        let prints = vec![
            ("0aBcDeFgHiJkLmNoPqRsTu".to_string(), ep("p1", "g1", "IfcWall", "lvl1")),
            ("1aBcDeFgHiJkLmNoPqRsTu".to_string(), ep("p2", "g2", "IfcWall", "lvl2")),
            ("2aBcDeFgHiJkLmNoPqRsTu".to_string(), ep("p1", "g1x", "IfcDoor", "lvl1")),
        ];
        let packed = pack_prints(&prints);
        assert_eq!(packed, o["prints"]["packed"].as_str().unwrap_or(""));
        let unpacked_json = |v: Vec<(String, ElemPrint)>| -> J { J::Array(v.iter().map(|(g, e)| json!([g, e.json()])).collect()) };
        assert_eq!(unpacked_json(unpack_prints(&packed)), o["prints"]["unpacked"]);
        assert_eq!(
            json!([
                unpacked_json(unpack_prints("")),
                unpacked_json(unpack_prints("a|b|c|d")),
                unpacked_json(unpack_prints("x|y|bad line"))
            ]),
            o["prints"]["bad"]
        );
        let old_prints = vec![
            ("0aBcDeFgHiJkLmNoPqRsTu".to_string(), ep("p1", "g1", "IfcWall", "lvl1")),
            ("1aBcDeFgHiJkLmNoPqRsTu".to_string(), ep("p0", "g2", "IfcWall", "lvl2")),
            ("3aBcDeFgHiJkLmNoPqRsTu".to_string(), ep("p9", "g9", "IfcSlab", "lvl1")),
        ];
        assert_eq!(compare_prints(&old_prints, &prints), o["compare"]);

        let mut hist = empty_history();
        hist = add_issue(
            &hist,
            &json!({"id": "i1", "code": "A", "purpose": "tender", "name": "Tender", "date": "2026-12-01", "by": "Ann", "note": "first", "app": "bim", "stage": "DD", "sheets": [
                {"id": "sheet-1", "number": "A-101", "title": "Plan", "hash": "h1", "scope": {"all": false, "storeys": ["lvl1"], "classes": ["IfcWall"]}},
                {"id": "sheet-2", "number": "A-102", "title": "Elevation", "hash": "h2", "scope": null}
            ], "elements": 2}),
        );
        assert_eq!(hist, o["hist1"]);
        let li = |h: &J, v: &str, b: Option<&str>| -> J {
            match last_issue_of(h, v, b) {
                Some((i, s)) => json!({"issue": i, "sheet": s}),
                None => J::Null,
            }
        };
        assert_eq!(
            json!([
                li(&hist, "sheet-1", None),
                li(&hist, "sheet-1", Some("i1")),
                li(&hist, "nope", None),
                jstr(&sheet_rev(&hist, "sheet-2")),
                jstr(&sheet_rev(&hist, "nope"))
            ]),
            o["lastIssue"]
        );
        assert_eq!(jstr(&next_code(&hist)), o["nextCode"]);
        let planned = plan_issue(
            &hist,
            &json!({"purpose": "construction", "name": "Construction", "date": "2026-12-20", "by": "Me", "note": "second", "app": "bim", "stage": "CD", "sheets": [
                {"id": "sheet-1", "number": "A-101", "title": "Plan", "hash": "h1", "scope": {"all": false, "storeys": ["lvl1"], "classes": ["IfcWall"]}},
                {"id": "sheet-2", "number": "A-102", "title": "Elevation", "hash": "h2x", "scope": null},
                {"id": "sheet-3", "number": "A-103", "title": "Section", "hash": "h3", "scope": {"all": true, "storeys": [], "classes": []}}
            ], "elements": 2, "snapshot": {"name": "snap.json", "bytes": 1024, "sha256": "b".repeat(64)}}),
        );
        assert_eq!(planned, o["planned"]);
        let hist2 = add_issue(&hist, &planned);
        assert_eq!(hist2, o["hist2Added"]);
        assert_eq!(remove_issue(&hist2, "i1"), o["removedIssue"]);
        let sheets_now = json!([
            {"id": "sheet-1", "number": "A-101", "title": "Plan", "hash": "h1", "def": "d1"},
            {"id": "sheet-2", "number": "A-102", "title": "Elevation", "hash": "h2y"},
            {"id": "sheet-4", "number": "A-104", "title": "Detail", "hash": "h4"}
        ]);
        let s_now = sheets_now.as_array().cloned().unwrap_or_default();
        let issue1 = hist2.get("issues").and_then(J::as_array).and_then(|a| a.first()).cloned().unwrap_or(J::Null);
        assert_eq!(changes_since(&issue1, &s_now, Some(&prints), Some(&old_prints)), o["changes"]);
        assert_eq!(changes_since(&issue1, &s_now, None, None), o["changesNoPrints"]);

        // records
        let mut h = hist2.clone();
        let r1 = json!({"id": "r1", "kind": "instruction", "issue": "i1", "ref": "SI-003", "title": "Move wall", "date": "2026-12-20", "by": "Ann", "status": "open", "sheets": ["A-101"], "elements": [], "rev": "", "link": "", "file": {"name": "si.pdf", "bytes": 10, "sha256": ""}, "app": "bim", "target": "t1", "at": "2026-12-20T10:00:00Z"});
        let r2 = json!({"id": "r2", "kind": "cloud", "issue": "i2", "ref": "RC-001", "title": "Cloud", "date": "2026-12-21", "rev": "B", "sheets": ["A-101"], "at": "2026-12-21T10:00:00Z"});
        h = put_record(&h, &r1);
        h = put_record(&h, &r2);
        let r1b = json!({"id": "r1", "kind": "instruction", "issue": "i1", "ref": "SI-003", "title": "Move wall (edited)", "date": "2026-12-20", "by": "Ann", "status": "answered", "sheets": ["A-101"], "elements": [], "rev": "", "link": "", "file": {"name": "si.pdf", "bytes": 10, "sha256": ""}, "app": "bim", "target": "t1", "at": "2026-12-22T10:00:00Z"});
        h = put_record(&h, &r1b);
        let ids = |v: Vec<J>| -> J { J::Array(v.iter().map(|r| r.get("id").cloned().unwrap_or(J::Null)).collect()) };
        assert_eq!(
            json!({
                "history": h,
                "nextRef": [next_ref(&h, "instruction", &[]), next_ref(&h, "shop-drawing", &[]), next_ref(&h, "cloud", &[json!({"ref": "RC-009"})]), next_ref(&h, "weird", &[])],
                "forIssue": ids(records_for(&h, Some("i1"), None, None, &[])),
                "forKind": ids(records_for(&h, None, None, Some("cloud"), &[])),
                "forSheet": ids(records_for(&h, None, Some("A-101"), None, &[])),
                "extra": ids(records_for(&h, None, None, Some("note"), &[json!({"id": "x1", "kind": "note", "ref": "N-001"})])),
                "dropped": ids(history_records(&drop_record(&h, "r2")))
            }),
            o["records"]
        );
        let extra = json!([{"id": "x1", "kind": "note", "ref": "N-001", "issue": "i1", "date": "2026-12-22", "title": "Extra note", "at": "2026-12-22T00:00:00Z"}]);
        let extra_a = extra.as_array().cloned().unwrap_or_default();
        assert_eq!(changelog(&h, &extra_a), o["changelog"]);
        let words = json!({"sheet": "Sheet", "title": "Title", "current": "Current", "purpose": "Purpose", "purpose.tender": "Tender", "purpose.construction": "Construction"});
        assert_eq!(changelog_table(&h, &words, &[]), o["table"]);
        let words_csv = json!({"sheet": "Sheet", "title": "Title", "current": "Current", "issue": "Issue", "date": "Date", "purpose": "Purpose", "name": "Name", "by": "By", "sheets": "Sheets", "first": "First issue", "revised": "Revised", "unchanged": "Unchanged", "records": "Records", "note": "Note", "ref": "Reference", "kind": "Kind", "status": "Status", "rev": "Revision", "kind.note": "Note", "status.answered": "Answered", "status.open": "Open"});
        assert_eq!(changelog_csv(&h, &words_csv, &[]), o["csv"].as_str().unwrap_or(""));
        let words_md = json!({"issue": "Issue", "date": "Date", "purpose": "Purpose", "sheets": "Sheets", "revised": "Revised", "note": "Note", "ref": "Reference", "kind": "Kind", "status": "Status", "purpose.tender": "Tender", "purpose.construction": "Construction", "kind.note": "Note", "status.answered": "Answered", "status.open": "Open"});
        assert_eq!(changelog_markdown(&h, &words_md, &[]), o["md"].as_str().unwrap_or(""));
        assert_eq!(changelog_markdown(&empty_history(), &json!({"none": "Nothing yet."}), &[]), o["mdEmpty"].as_str().unwrap_or(""));
        assert_eq!(history_json(&h, None), o["json"].as_str().unwrap_or(""));
        assert_eq!(history_json(&h, Some(&json!({"i1": packed}))), o["jsonPrints"].as_str().unwrap_or(""));
        assert_eq!(
            json!([
                read_history_json(o["json"].as_str().unwrap_or("")),
                read_history_json("not json"),
                read_history_json("{\"format\":\"other\"}"),
                read_history_json("{\"format\":\"cadcraft-issues\",\"version\":9}"),
                read_history_json(o["jsonPrints"].as_str().unwrap_or(""))
            ]),
            o["read"]
        );
        let b = clean_history(
            &json!({"issues": [{"id": "i3", "code": "C", "date": "2026-12-10", "sheets": []}], "records": [{"id": "r3", "kind": "note", "at": "t3"}, {"id": "r1", "kind": "instruction", "at": "2026-12-23T00:00:00Z", "title": "newer"}]}),
        );
        assert_eq!(merge_history(&h, &b), o["merge"]);
        let entries = json!([
            {"sheet": "sheet-1", "number": "A-101", "rev": "A", "date": "2026-12-01", "note": "Tender", "hash": "h1"},
            {"sheet": "sheet-2", "number": "A-102", "rev": "A", "date": "2026-12-01", "note": "Tender", "hash": "h2"},
            {"sheet": "sheet-1", "number": "A-101", "rev": "B", "date": "2026-12-20", "note": "Construction", "hash": "h1b"},
            {"sheet": "sheet 3?", "number": "A-103", "rev": "P2", "date": "2026-12-20", "note": "Construction", "hash": "h3"}
        ]);
        let titles: HashMap<String, String> = [("sheet-1".to_string(), "Plan title".to_string())].into_iter().collect();
        assert_eq!(from_sheet_issues(&entries, "detail", "construction", Some(&titles)), o["fromSheetIssues"]);
    }
}
