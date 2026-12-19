//! `issuelog/history.js`: the ONE issue history (0.10 BK.46, BK.48). Host-free, no DOM, no imports: BimCraft's sheets,
//! MarkupCraft's pages, TakeoffCraft's sheets and DetailCraft's shop drawings all record issues in this shape, so a
//! drawing changelog reads the same in every app and in SuperCad Studio.
//!
//! An ISSUE is a set of sheets given out on a date for a purpose, each sheet at a revision, with a print of what was on it:
//!   history = { format: 'cadcraft-issues', version: 1, issues: [issue…] (oldest first), records: [record…] }
//!   issue   = { id, code, purpose, name, date, by, note, app, stage, sheets: [{ id, number, title, rev, hash, def, state,
//!               scope }], elements, snapshot }
//!   print   = Map(guid → { p (properties print), g (place and shape print), c (class), s (storey) })
//!   record  = { id, kind, issue, ref, title, date, by, note, status, sheets, elements, rev, link, file, app, target, at }
//!
//!   clean_history(raw) · empty_history() · history_json(history, { prints }) · read_history_json(text)
//!   next_rev(rev) · next_code(history) · text_print(text) · sheet_print(sheet, parts) · element_print(props, shape)
//!   plan_issue(history, { sheets, prints, … }) · add_issue(history, issue) · remove_issue(history, id)
//!   last_issue_of(history, sheetId) · sheet_rev(history, sheetId) · compare_prints(old, now)
//!   changes_since(issue, { sheets, prints, oldPrints }) · changelog(history, { records })
//!   changelog_table / changelog_csv / changelog_markdown
//!   next_ref(history, kind) · clean_record(raw) · put_record(history, record) · drop_record(history, id)
//!   records_for(history, { issue, sheet, kind, extra }) · merge_history(a, b) · from_sheet_issues(list, { app })
//!   pack_prints(Map as pairs) → text · unpack_prints(text) → pairs
//!
//! A JS Map (guid → entry) is carried as an array of [guid, entry] pairs.

use crate::js::{slice16, to_js_string, truthy};
use crate::json::stringify;
use serde_json::{Map, Value, json};

pub const FORMAT: &str = "cadcraft-issues";
pub const VERSION: f64 = 1.0;
pub const PURPOSES: [&str; 6] = ["information", "concept", "submission", "tender", "construction", "record"];
pub const RECORD_KINDS: [&str; 6] = ["instruction", "shop-drawing", "markup", "linked-model", "cloud", "note"];
pub const RECORD_STATES: [&str; 6] = ["open", "answered", "approved", "approved-as-noted", "revise", "closed"];
pub const LIMITS_ISSUES: usize = 500;
pub const LIMITS_SHEETS: usize = 2000;
pub const LIMITS_RECORDS: usize = 5000;
pub const LIMITS_ELEMENTS: usize = 60000;
pub const LIMITS_TEXT: usize = 2000;
pub const LIMITS_IDS: usize = 500;

const LETTERS: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";

fn ref_prefix(kind: &str) -> &'static str {
    match kind {
        "instruction" => "SI",
        "shop-drawing" => "SD",
        "markup" => "MK",
        "linked-model" => "LM",
        "cloud" => "RC",
        "note" => "N",
        _ => "N",
    }
}

fn str_of(v: Option<&Value>, n: usize) -> String {
    let s = match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(num)) => to_js_string(&Value::Number(num.clone())),
        _ => return String::new(),
    };
    let cleaned: String = s
        .chars()
        .filter(|c| {
            let u = *c as u32;
            !(u <= 0x08 || u == 0x0b || u == 0x0c || (0x0e..=0x1f).contains(&u) || u == 0x2028 || u == 0x2029)
        })
        .collect();
    slice16(cleaned.trim(), n)
}

fn day_of(v: Option<&Value>) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    };
    let b = s.as_bytes();
    let ok = b.len() == 10
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5].is_ascii_digit()
        && b[6].is_ascii_digit()
        && b[7] == b'-'
        && b[8].is_ascii_digit()
        && b[9].is_ascii_digit();
    if ok { s } else { String::new() }
}

fn id_ok(v: Option<&Value>) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    };
    char_id_ok(&s)
}

fn char_id_ok(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    if b.is_empty() || b.len() > 80 {
        return String::new();
    }
    let okc = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == ':' || c == '$' || c == '-';
    if b.iter().all(|c| okc(*c)) { s.to_string() } else { String::new() }
}

type Filt = dyn Fn(&Value) -> Value;

fn list(v: Option<&Value>, n: usize, f: &Filt) -> Vec<Value> {
    let Some(arr) = v.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    for item in arr.iter().take(n) {
        let x = f(item);
        let drop = match &x {
            Value::Null => true,
            Value::String(s) => s.is_empty(),
            _ => false,
        };
        if !drop {
            out.push(x);
        }
    }
    out
}

/// The revision letter after rev ('' → 'A'); I and O are skipped, after Z comes AA. A numbered revision ('P1', '03') counts up.
pub fn next_rev(rev: &str) -> String {
    let r = rev.to_uppercase();
    if r.is_empty() {
        return "A".into();
    }
    // ^([A-Z]*?)(\d+)$
    let bytes = r.as_bytes();
    let mut k = bytes.len();
    while k > 0 && bytes[k - 1].is_ascii_digit() {
        k -= 1;
    }
    if k < bytes.len() && bytes[..k].iter().all(u8::is_ascii_uppercase) {
        let prefix = &r[..k];
        let digits = &r[k..];
        let n: u128 = digits.parse().unwrap_or(0);
        return format!("{prefix}{}", format!("{}", n + 1).chars().collect::<String>()).replace(
            &format!("{prefix}{}", format!("{}", n + 1).chars().collect::<String>()),
            &format!("{prefix}{:0width$}", n + 1, width = digits.len()),
        );
    }
    let digits: Vec<i64> = r.chars().map(|c| LETTERS.find(c).map(|i| i as i64).unwrap_or(-1)).collect();
    if digits.iter().any(|d| *d < 0) {
        return "A".into();
    }
    let mut d = digits;
    let mut i = d.len() as i64 - 1;
    while i >= 0 && d[i as usize] == LETTERS.len() as i64 - 1 {
        d[i as usize] = 0;
        i -= 1;
    }
    if i < 0 {
        d.insert(0, 0);
    } else {
        d[i as usize] += 1;
    }
    d.iter().map(|x| LETTERS.chars().nth(*x as usize).unwrap_or('A')).collect()
}

/// FNV-1a (32 bit) of a text, base 36: a print, not a secret.
pub fn text_print(text: &Value) -> String {
    let s = match text {
        Value::Null => String::new(),
        x => to_js_string(x),
    };
    let mut h: u32 = 0x811c_9dc5;
    for u in s.encode_utf16() {
        h ^= u as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    base36(h)
}

fn base36(mut n: u32) -> String {
    if n == 0 {
        return "0".into();
    }
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out: Vec<u8> = Vec::new();
    while n > 0 {
        out.push(digits[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8_lossy(&out).to_string()
}

fn stable(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Array(a) => format!("[{}]", a.iter().map(stable).collect::<Vec<_>>().join(",")),
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let parts: Vec<String> =
                keys.iter().map(|k| format!("{}:{}", stringify(&Value::from((**k).clone())), stable(&m[*k]))).collect();
            format!("{{{}}}", parts.join(","))
        }
        _ => stringify(v),
    }
}

/// A sheet's print: what defines it and the prints of the parts drawn on it, in a stable order.
pub fn sheet_print(sheet: &Value, parts: &Value) -> String {
    let mut p: Vec<String> = parts
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|x| match x {
            Value::Null => "null".into(),
            x => to_js_string(x),
        })
        .collect();
    p.sort();
    text_print(&Value::from(format!("{}|{}", stable(sheet), p.join(","))))
}

/// An element's print: p from its properties, g from its place and shape (numbers rounded to 6 significant places).
pub fn element_print(props: &Value, shape: &Value) -> Value {
    fn r(v: &Value) -> Value {
        match v {
            Value::Number(n) => {
                let x = n.as_f64().unwrap_or(0.0);
                Value::from(round_sig6(x))
            }
            Value::Array(a) => Value::Array(a.iter().map(r).collect()),
            x => x.clone(),
        }
    }
    json!({ "p": text_print(&Value::from(stable(props))), "g": text_print(&Value::from(stable(&r(shape)))) })
}

fn round_sig6(v: f64) -> f64 {
    if !v.is_finite() || v == 0.0 {
        return v;
    }
    format!("{v:.5e}").parse::<f64>().unwrap_or(v)
}

fn clean_scope(s: Option<&Value>) -> Value {
    let Some(o) = s.filter(|v| v.is_object()) else { return Value::Null };
    json!({
        "all": truthy(o.get("all")),
        "storeys": list(o.get("storeys"), 200, &|x| Value::from(id_ok(Some(x)))),
        "classes": list(o.get("classes"), 100, &|c| Value::from(str_of(Some(c), 60))),
    })
}

fn clean_sheet(s: &Value) -> Value {
    let id = id_ok(s.get("id"));
    if id.is_empty() {
        return Value::Null;
    }
    let state = s.get("state").and_then(Value::as_str).filter(|x| ["first", "revised", "unchanged"].contains(x)).unwrap_or("first");
    json!({
        "id": id,
        "number": str_of(s.get("number"), 40),
        "title": str_of(s.get("title"), 160),
        "rev": str_of(s.get("rev"), 12),
        "hash": str_of(s.get("hash"), 40),
        "def": str_of(s.get("def"), 40),
        "state": state,
        "scope": clean_scope(s.get("scope")),
    })
}

fn clean_file(f: Option<&Value>) -> Value {
    let Some(o) = f.filter(|v| v.is_object()) else { return Value::Null };
    let name = str_of(o.get("name"), 200);
    if name.is_empty() {
        return Value::Null;
    }
    let bytes_v = o.get("bytes").and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(0.0);
    let bytes = cc_m3d::js::round(bytes_v).max(0.0);
    let sha = match o.get("sha256") {
        Some(Value::String(s)) if s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) => s.clone(),
        _ => String::new(),
    };
    json!({ "name": name, "bytes": bytes, "sha256": sha })
}

fn num_or0(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(0.0)
}

fn clean_issue(x: &Value) -> Value {
    let id = id_ok(x.get("id"));
    if id.is_empty() {
        return Value::Null;
    }
    let code = {
        let c = str_of(x.get("code"), 12);
        if c.is_empty() { "A".to_string() } else { c }
    };
    let purpose = x.get("purpose").and_then(Value::as_str).filter(|p| PURPOSES.contains(p)).unwrap_or("information");
    let mut seen: Vec<String> = Vec::new();
    let mut sheets: Vec<Value> = Vec::new();
    for s in list(x.get("sheets"), LIMITS_SHEETS, &|s| clean_sheet(s)) {
        let sid = s.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        if !seen.contains(&sid) {
            seen.push(sid);
            sheets.push(s);
        }
    }
    json!({
        "id": id,
        "code": code,
        "purpose": purpose,
        "name": str_of(x.get("name"), 160),
        "date": day_of(x.get("date")),
        "by": str_of(x.get("by"), 120),
        "note": str_of(x.get("note"), LIMITS_TEXT),
        "app": str_of(x.get("app"), 40),
        "stage": str_of(x.get("stage"), 40),
        "sheets": sheets,
        "elements": cc_m3d::js::round(num_or0(x.get("elements"))).max(0.0),
        "snapshot": clean_file(x.get("snapshot")),
    })
}

/// `cleanRecord(x)`.
pub fn clean_record(x: &Value) -> Value {
    let id = id_ok(x.get("id"));
    if id.is_empty() {
        return Value::Null;
    }
    let kind = x.get("kind").and_then(Value::as_str).unwrap_or("");
    if !RECORD_KINDS.contains(&kind) {
        return Value::Null;
    }
    let status = x.get("status").and_then(Value::as_str).filter(|s| RECORD_STATES.contains(s)).unwrap_or("open");
    json!({
        "id": id,
        "kind": kind,
        "issue": id_ok(x.get("issue")),
        "ref": str_of(x.get("ref"), 40),
        "title": str_of(x.get("title"), 200),
        "date": day_of(x.get("date")),
        "by": str_of(x.get("by"), 120),
        "note": str_of(x.get("note"), LIMITS_TEXT),
        "status": status,
        "sheets": list(x.get("sheets"), 200, &|s| Value::from(str_of(Some(s), 40))),
        "elements": list(x.get("elements"), LIMITS_IDS, &|s| Value::from(id_ok(Some(s)))),
        "rev": str_of(x.get("rev"), 12),
        "link": str_of(x.get("link"), 500),
        "file": clean_file(x.get("file")),
        "app": str_of(x.get("app"), 40),
        "target": str_of(x.get("target"), 120),
        "at": str_of(x.get("at"), 40),
    })
}

pub fn empty_history() -> Value {
    json!({ "format": FORMAT, "version": VERSION, "issues": [], "records": [] })
}

/// `cleanHistory(raw)`.
pub fn clean_history(raw: &Value) -> Value {
    let mut h = empty_history();
    if !raw.is_object() {
        return h;
    }
    let mut seen: Vec<String> = Vec::new();
    let mut issues: Vec<Value> = Vec::new();
    for x in list(raw.get("issues"), LIMITS_ISSUES, &|x| clean_issue(x)) {
        let id = x.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        if !seen.contains(&id) {
            seen.push(id);
            issues.push(x);
        }
    }
    let mut seenr: Vec<String> = Vec::new();
    let mut records: Vec<Value> = Vec::new();
    for r in list(raw.get("records"), LIMITS_RECORDS, &|r| clean_record(r)) {
        let id = r.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        if !seenr.contains(&id) {
            seenr.push(id);
            records.push(r);
        }
    }
    if let Some(o) = h.as_object_mut() {
        o.insert("issues".into(), Value::Array(issues));
        o.insert("records".into(), Value::Array(records));
    }
    h
}

// ---- element prints (Map as [guid, entry] pairs) ----

fn word_of(v: Option<&Value>) -> String {
    str_of(v, 60)
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == ':' || c == '$' || c == '-' { c } else { '_' })
        .collect()
}

/// `packPrints(map)`: Map(guid → { p, g, c, s }) → one text: classes,…|storeys,…|guid p g c s;…
pub fn pack_prints(map: &Value) -> String {
    let pairs = map.as_array().cloned().unwrap_or_default();
    if pairs.is_empty() {
        return String::new();
    }
    let mut cls: Vec<String> = Vec::new();
    let mut sto: Vec<String> = Vec::new();
    let mut ci: Vec<String> = Vec::new();
    let mut si: Vec<String> = Vec::new();
    let ix = |m: &mut Vec<String>, a: &mut Vec<String>, v: String| -> usize {
        match m.iter().position(|x| *x == v) {
            Some(i) => i,
            None => {
                m.push(v.clone());
                a.push(v);
                a.len() - 1
            }
        }
    };
    let mut rows: Vec<String> = Vec::new();
    for pair in &pairs {
        let Some(a) = pair.as_array() else { continue };
        let (Some(gv), Some(e)) = (a.first(), a.get(1)) else { continue };
        let g = to_js_string(gv);
        if id_ok(Some(gv)).is_empty() || rows.len() >= LIMITS_ELEMENTS {
            continue;
        }
        let p = word_of(e.get("p"));
        let gg = word_of(e.get("g"));
        let c = ix(&mut ci, &mut cls, word_of(e.get("c")));
        let s = ix(&mut si, &mut sto, word_of(e.get("s")));
        rows.push(format!("{g} {p} {gg} {c} {s}"));
    }
    format!("{}|{}|{}", cls.join(","), sto.join(","), rows.join(";"))
}

/// `unpackPrints(text)` → pairs [guid, { p, g, c, s }].
pub fn unpack_prints(text: &str) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let a: Vec<&str> = text.split('|').collect();
    if a.len() != 3 {
        return Value::Array(out);
    }
    let cls: Vec<&str> = a[0].split(',').collect();
    let sto: Vec<&str> = a[1].split(',').collect();
    for line in a[2].split(';') {
        let f: Vec<&str> = line.split(' ').collect();
        if f.len() != 5 || id_ok(Some(&Value::from(f[0]))).is_empty() || out.len() >= LIMITS_ELEMENTS {
            continue;
        }
        let ci = f[3].parse::<usize>().unwrap_or(usize::MAX);
        let si = f[4].parse::<usize>().unwrap_or(usize::MAX);
        let c = cls.get(ci).copied().unwrap_or("");
        let s = sto.get(si).copied().unwrap_or("");
        out.push(json!([f[0], { "p": f[1], "g": f[2], "c": c, "s": s }]));
    }
    Value::Array(out)
}

/// `comparePrints(old, now)` (both Maps as pairs).
pub fn compare_prints(old: &Value, now: &Value) -> Value {
    let op = old.as_array().cloned().unwrap_or_default();
    let np = now.as_array().cloned().unwrap_or_default();
    let entry_of = |pairs: &Vec<Value>, g: &str| -> Option<Value> {
        pairs.iter().find_map(|p| {
            let a = p.as_array()?;
            let k = a.first()?;
            if to_js_string(k) == g { a.get(1).cloned() } else { None }
        })
    };
    let mut added: Vec<Value> = Vec::new();
    let mut removed: Vec<Value> = Vec::new();
    let mut changed: Vec<Value> = Vec::new();
    let mut same = 0u32;
    for p in &op {
        let Some(a) = p.as_array() else { continue };
        let (Some(gv), Some(av)) = (a.first(), a.get(1)) else { continue };
        let g = to_js_string(gv);
        match entry_of(&np, &g) {
            None => removed.push(Value::from(g)),
            Some(b) => {
                let props = av.get("p") != b.get("p");
                let shape = av.get("g") != b.get("g");
                if props || shape {
                    changed.push(json!({ "guid": g, "props": props, "shape": shape }));
                } else {
                    same += 1;
                }
            }
        }
    }
    for p in &np {
        let Some(a) = p.as_array() else { continue };
        let Some(gv) = a.first() else { continue };
        let g = to_js_string(gv);
        if !op.iter().any(|q| q.as_array().and_then(|x| x.first()).is_some_and(|x| to_js_string(x) == g)) {
            added.push(Value::from(g));
        }
    }
    json!({ "added": added, "removed": removed, "changed": changed, "same": same })
}

fn in_scope(scope: &Value, e: Option<&Value>) -> bool {
    let Some(e) = e.filter(|v| v.is_object()) else { return false };
    if !scope.is_object() {
        return false;
    }
    if truthy(scope.get("all")) {
        return true;
    }
    let has = |k: &str, key: &str| -> bool {
        let want = e.get(k).map(to_js_string).unwrap_or_default();
        scope.get(key).and_then(Value::as_array).map(|a| a.iter().any(|x| to_js_string(x) == want)).unwrap_or(false)
    };
    has("s", "storeys") || has("c", "classes")
}

/// `lastIssueOf(history, sheetId, before)`.
pub fn last_issue_of(history: &Value, sheet_id: &str, before: Option<&str>) -> Value {
    let issues = history.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let end: i64 = match before {
        Some(b) => issues.iter().position(|i| i.get("id").and_then(Value::as_str) == Some(b)).map(|i| i as i64).unwrap_or(-1),
        None => issues.len() as i64,
    };
    let last = if end < 0 { issues.len() as i64 } else { end };
    let mut i = last - 1;
    while i >= 0 {
        let issue = &issues[i as usize];
        if let Some(s) = issue
            .get("sheets")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(sheet_id)))
        {
            return json!({ "issue": issue, "sheet": s });
        }
        i -= 1;
    }
    Value::Null
}

/// `sheetRev(history, sheetId)`.
pub fn sheet_rev(history: &Value, sheet_id: &str) -> String {
    let r = last_issue_of(history, sheet_id, None);
    r.get("sheet").and_then(|s| s.get("rev")).and_then(Value::as_str).unwrap_or("").to_string()
}

/// `nextCode(history)`.
pub fn next_code(history: &Value) -> String {
    let last = history
        .get("issues")
        .and_then(Value::as_array)
        .and_then(|a| a.last())
        .and_then(|i| i.get("code"))
        .and_then(Value::as_str)
        .unwrap_or("");
    next_rev(last)
}

/// `planIssue(history, { id, code, purpose, name, date, by, note, app, stage, sheets, elements, snapshot })`.
pub fn plan_issue(history: &Value, args: &Value) -> Value {
    let code_given = str_of(args.get("code"), 12);
    let c = if code_given.is_empty() { next_code(history) } else { code_given };
    let date = str_of(args.get("date"), 200);
    let name = str_of(args.get("name"), 200);
    let sheets_in = args.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut out: Vec<Value> = Vec::new();
    for s in &sheets_in {
        let sid = s.get("id").map(to_js_string).unwrap_or_default();
        let last = last_issue_of(history, &sid, None);
        let state = if !last.is_object() {
            "first"
        } else if last.get("sheet").and_then(|x| x.get("hash")).map(to_js_string) != s.get("hash").map(to_js_string) {
            "revised"
        } else {
            "unchanged"
        };
        let rev = if state == "unchanged" {
            last.get("sheet").and_then(|x| x.get("rev")).cloned().unwrap_or(Value::from(""))
        } else {
            Value::from(c.clone())
        };
        let def = match s.get("def") {
            Some(v) if truthy(Some(v)) => v.clone(),
            _ => Value::from(""),
        };
        let scope = match s.get("scope") {
            Some(v) if truthy(Some(v)) => v.clone(),
            _ => Value::Null,
        };
        out.push(json!({
            "id": s.get("id").cloned().unwrap_or(Value::Null),
            "number": s.get("number").cloned().unwrap_or(Value::Null),
            "title": s.get("title").cloned().unwrap_or(Value::Null),
            "hash": s.get("hash").cloned().unwrap_or(Value::Null),
            "def": def,
            "scope": scope,
            "state": state,
            "rev": rev,
        }));
    }
    let id_given = str_of(args.get("id"), 200);
    let n_issues = history.get("issues").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
    let ids = out.iter().map(|s| format!("{}{}", to_js_string(&s["id"]), to_js_string(&s["hash"]))).collect::<Vec<_>>().join(",");
    let id = if id_given.is_empty() {
        format!("i{}", text_print(&Value::from(format!("{c}|{date}|{name}|{n_issues}|{ids}"))))
    } else {
        id_given
    };
    clean_issue(&json!({
        "id": id,
        "code": c,
        "purpose": args.get("purpose").cloned().unwrap_or(Value::from("information")),
        "name": args.get("name").cloned().unwrap_or(Value::from("")),
        "date": args.get("date").cloned().unwrap_or(Value::from("")),
        "by": args.get("by").cloned().unwrap_or(Value::from("")),
        "note": args.get("note").cloned().unwrap_or(Value::from("")),
        "app": args.get("app").cloned().unwrap_or(Value::from("")),
        "stage": args.get("stage").cloned().unwrap_or(Value::from("")),
        "sheets": out,
        "elements": args.get("elements").cloned().unwrap_or(Value::from(0)),
        "snapshot": args.get("snapshot").cloned().unwrap_or(Value::Null),
    }))
}

fn history_with(history: &Value, key: &str, val: Value) -> Value {
    let mut m = history.as_object().cloned().unwrap_or_default();
    m.insert(key.to_string(), val);
    Value::Object(m)
}

/// `addIssue(history, issue)`.
pub fn add_issue(history: &Value, issue: &Value) -> Value {
    let x = clean_issue(issue);
    if !x.is_object() {
        return history.clone();
    }
    let id = x.get("id").cloned().unwrap_or(Value::Null);
    let mut issues: Vec<Value> = history
        .get("issues")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i.get("id") != Some(&id))
        .collect();
    issues.push(x);
    if issues.len() > LIMITS_ISSUES {
        let skip = issues.len() - LIMITS_ISSUES;
        issues = issues.into_iter().skip(skip).collect();
    }
    history_with(history, "issues", Value::Array(issues))
}

/// `removeIssue(history, id)`: its records stay, unattached.
pub fn remove_issue(history: &Value, id: &str) -> Value {
    let issues: Vec<Value> = history
        .get("issues")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i.get("id").and_then(Value::as_str) != Some(id))
        .collect();
    let records: Vec<Value> = history
        .get("records")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            if r.get("issue").and_then(Value::as_str) == Some(id) {
                let mut m = r.as_object().cloned().unwrap_or_default();
                m.insert("issue".into(), Value::from(""));
                Value::Object(m)
            } else {
                r
            }
        })
        .collect();
    let h = history_with(history, "issues", Value::Array(issues));
    history_with(&h, "records", Value::Array(records))
}

/// `changesSince(issue, { sheets, prints, oldPrints })`.
pub fn changes_since(issue: &Value, args: &Value) -> Value {
    let sheets: Vec<Value> = args.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default();
    let prints = args.get("prints").cloned().unwrap_or(Value::Null);
    let old_prints = args.get("oldPrints").cloned().unwrap_or(Value::Null);
    let els: Value = if prints.is_array() && old_prints.as_array().is_some_and(|a| !a.is_empty()) {
        compare_prints(&old_prints, &prints)
    } else {
        Value::Null
    };
    let pget = |map: &Value, g: &str| -> Option<Value> {
        map.as_array().and_then(|a| {
            a.iter().find_map(|p| {
                let pa = p.as_array()?;
                if to_js_string(pa.first()?) == g { pa.get(1).cloned() } else { None }
            })
        })
    };
    let touch = |scope: &Value| -> Value {
        let mut o = json!({ "added": [], "removed": [], "changed": [] });
        if !els.is_object() || !scope.is_object() {
            return o;
        }
        let mut added: Vec<Value> = Vec::new();
        let mut removed: Vec<Value> = Vec::new();
        let mut changed: Vec<Value> = Vec::new();
        for g in els.get("added").and_then(Value::as_array).cloned().unwrap_or_default() {
            let gs = to_js_string(&g);
            if in_scope(scope, pget(&prints, &gs).as_ref()) {
                added.push(g);
            }
        }
        for g in els.get("removed").and_then(Value::as_array).cloned().unwrap_or_default() {
            let gs = to_js_string(&g);
            if in_scope(scope, pget(&old_prints, &gs).as_ref()) {
                removed.push(g);
            }
        }
        for c in els.get("changed").and_then(Value::as_array).cloned().unwrap_or_default() {
            let g = c.get("guid").map(to_js_string).unwrap_or_default();
            if in_scope(scope, pget(&prints, &g).as_ref()) || in_scope(scope, pget(&old_prints, &g).as_ref()) {
                changed.push(Value::from(g));
            }
        }
        o = json!({ "added": added, "removed": removed, "changed": changed });
        o
    };
    let now_entry = |id: &str| -> Option<Value> { sheets.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(id)).cloned() };
    let mut rows: Vec<Value> = Vec::new();
    let mut counts = (0u32, 0u32, 0u32, 0u32); // same changed added removed
    for s in issue.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default() {
        let sid = s.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let Some(cur) = now_entry(&sid) else {
            rows.push(json!({ "id": s.get("id").cloned().unwrap_or(Value::Null), "number": s.get("number").cloned().unwrap_or(Value::Null), "title": s.get("title").cloned().unwrap_or(Value::Null), "rev": s.get("rev").cloned().unwrap_or(Value::Null), "state": "removed", "why": [], "elements": { "added": [], "removed": [], "changed": [] } }));
            counts.3 += 1;
            continue;
        };
        let e = touch(s.get("scope").unwrap_or(&Value::Null));
        let mut why: Vec<Value> = Vec::new();
        let els_n = ["added", "removed", "changed"]
            .iter()
            .map(|k| e.get(*k).and_then(Value::as_array).map(|a| a.len()).unwrap_or(0))
            .sum::<usize>();
        let sdef = s.get("def").map(to_js_string).unwrap_or_default();
        let cdef = cur.get("def").map(to_js_string).unwrap_or_default();
        let sheet_diff = if !sdef.is_empty() && !cdef.is_empty() {
            sdef != cdef
        } else {
            cur.get("hash").map(to_js_string) != s.get("hash").map(to_js_string) && els_n == 0
        };
        if sheet_diff {
            why.push(Value::from("sheet"));
        }
        if els_n > 0 {
            why.push(Value::from("elements"));
        }
        if why.is_empty() && cur.get("hash").map(to_js_string) != s.get("hash").map(to_js_string) {
            why.push(Value::from("sheet"));
        }
        let state = if why.is_empty() { "same" } else { "changed" };
        if state == "same" {
            counts.0 += 1;
        } else {
            counts.1 += 1;
        }
        rows.push(json!({
            "id": s.get("id").cloned().unwrap_or(Value::Null),
            "number": cur.get("number").cloned().unwrap_or(Value::Null),
            "title": cur.get("title").cloned().unwrap_or(Value::Null),
            "rev": s.get("rev").cloned().unwrap_or(Value::Null),
            "state": state,
            "why": why,
            "elements": e,
        }));
    }
    let issue_ids: Vec<String> = issue
        .get("sheets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|s| s.get("id").map(to_js_string).unwrap_or_default())
        .collect();
    for s in &sheets {
        let sid = s.get("id").map(to_js_string).unwrap_or_default();
        if !issue_ids.contains(&sid) {
            rows.push(json!({ "id": s.get("id").cloned().unwrap_or(Value::Null), "number": s.get("number").cloned().unwrap_or(Value::Null), "title": s.get("title").cloned().unwrap_or(Value::Null), "rev": "", "state": "added", "why": [], "elements": { "added": [], "removed": [], "changed": [] } }));
            counts.2 += 1;
        }
    }
    json!({ "sheets": rows, "elements": els, "counts": { "same": counts.0, "changed": counts.1, "added": counts.2, "removed": counts.3 } })
}

// ---- records ----

/// `nextRef(history, kind, extra)`.
pub fn next_ref(history: &Value, kind: &str, extra: &Value) -> String {
    let pre = ref_prefix(kind);
    let mut n = 0u64;
    let recs: Vec<Value> = history.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    let ex: Vec<Value> = extra.as_array().cloned().unwrap_or_default();
    for r in recs.iter().chain(ex.iter()) {
        let rf = r.get("ref").map(to_js_string).unwrap_or_default();
        let want_pre = format!("{pre}-");
        if let Some(rest) = rf.strip_prefix(&want_pre) {
            if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(v) = rest.parse::<u64>() {
                    if v > n {
                        n = v;
                    }
                }
            }
        }
    }
    format!("{pre}-{:03}", n + 1)
}

/// `putRecord(history, record)`.
pub fn put_record(history: &Value, record: &Value) -> Value {
    let r = clean_record(record);
    if !r.is_object() {
        return history.clone();
    }
    let id = r.get("id").cloned().unwrap_or(Value::Null);
    let recs: Vec<Value> = history.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    let at = recs.iter().position(|x| x.get("id") == Some(&id));
    let records: Vec<Value> = match at {
        None => {
            let mut v = recs;
            v.push(r);
            if v.len() > LIMITS_RECORDS {
                let skip = v.len() - LIMITS_RECORDS;
                v = v.into_iter().skip(skip).collect();
            }
            v
        }
        Some(i) => recs.into_iter().enumerate().map(|(k, x)| if k == i { r.clone() } else { x }).collect(),
    };
    history_with(history, "records", Value::Array(records))
}

/// `dropRecord(history, id)`.
pub fn drop_record(history: &Value, id: &str) -> Value {
    let recs: Vec<Value> = history
        .get("records")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.get("id").and_then(Value::as_str) != Some(id))
        .collect();
    history_with(history, "records", Value::Array(recs))
}

/// `recordsFor(history, { issue, sheet, kind, extra })`.
pub fn records_for(history: &Value, args: &Value) -> Vec<Value> {
    let issue = args.get("issue").cloned().unwrap_or(Value::Null);
    let sheet = args.get("sheet").cloned().unwrap_or(Value::Null);
    let kind = args.get("kind").cloned().unwrap_or(Value::Null);
    let extra: Vec<Value> = list(args.get("extra"), LIMITS_RECORDS, &|r| clean_record(r));
    let mut all: Vec<Value> = history.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    all.extend(extra);
    all.into_iter()
        .filter(|r| {
            let ok_issue = issue.is_null() || r.get("issue") == Some(&issue);
            let ok_kind = kind.is_null() || r.get("kind") == Some(&kind);
            let ok_sheet =
                sheet.is_null() || r.get("sheets").and_then(Value::as_array).map(|a| a.iter().any(|s| s == &sheet)).unwrap_or(false);
            ok_issue && ok_kind && ok_sheet
        })
        .collect()
}

// ---- the drawing changelog ----

/// `a.number.localeCompare(b.number, { numeric: true }) || a.id.localeCompare(b.id)` (a natural compare: digit runs by value).
fn by_number(a: &Value, b: &Value) -> std::cmp::Ordering {
    let an = a.get("number").map(to_js_string).unwrap_or_default();
    let bn = b.get("number").map(to_js_string).unwrap_or_default();
    let c = natural_cmp(&an, &bn);
    if c != std::cmp::Ordering::Equal {
        return c;
    }
    natural_cmp(&a.get("id").map(to_js_string).unwrap_or_default(), &b.get("id").map(to_js_string).unwrap_or_default())
}

fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    while i < ac.len() && j < bc.len() {
        if ac[i].is_ascii_digit() && bc[j].is_ascii_digit() {
            let si = i;
            while i < ac.len() && ac[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < bc.len() && bc[j].is_ascii_digit() {
                j += 1;
            }
            let na: u128 = ac[si..i].iter().collect::<String>().parse().unwrap_or(0);
            let nb: u128 = bc[sj..j].iter().collect::<String>().parse().unwrap_or(0);
            if na != nb {
                return na.cmp(&nb);
            }
            continue;
        }
        let ca = ac[i].to_lowercase().next().unwrap_or(ac[i]);
        let cb = bc[j].to_lowercase().next().unwrap_or(bc[j]);
        if ca != cb {
            return ca.cmp(&cb);
        }
        i += 1;
        j += 1;
    }
    (ac.len() - i).cmp(&(bc.len() - j))
}

/// `changelog(history, { records })`.
pub fn changelog(history: &Value, opts: &Value) -> Value {
    let all = records_for(history, &json!({ "extra": opts.get("records").cloned().unwrap_or(Value::Array(Vec::new())) }));
    let issues_v = history.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let code_of = |id: &str| -> String {
        issues_v
            .iter()
            .find(|i| i.get("id").and_then(Value::as_str) == Some(id))
            .and_then(|i| i.get("code"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let mut issues: Vec<Value> = Vec::new();
    for i in &issues_v {
        let sheets = i.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut first = 0u32;
        let mut revised = 0u32;
        let mut unchanged = 0u32;
        for s in &sheets {
            match s.get("state").and_then(Value::as_str) {
                Some("first") => first += 1,
                Some("revised") => revised += 1,
                Some("unchanged") => unchanged += 1,
                _ => {}
            }
        }
        let iid = i.get("id").map(to_js_string).unwrap_or_default();
        let nrec = all.iter().filter(|r| r.get("issue").and_then(Value::as_str) == Some(&iid)).count();
        issues.push(json!({
            "id": i.get("id").cloned().unwrap_or(Value::Null),
            "code": i.get("code").cloned().unwrap_or(Value::Null),
            "date": i.get("date").cloned().unwrap_or(Value::Null),
            "purpose": i.get("purpose").cloned().unwrap_or(Value::Null),
            "name": i.get("name").cloned().unwrap_or(Value::Null),
            "by": i.get("by").cloned().unwrap_or(Value::Null),
            "note": i.get("note").cloned().unwrap_or(Value::Null),
            "stage": i.get("stage").cloned().unwrap_or(Value::Null),
            "app": i.get("app").cloned().unwrap_or(Value::Null),
            "sheets": sheets.len(),
            "first": first,
            "revised": revised,
            "unchanged": unchanged,
            "records": nrec,
        }));
    }
    struct Row {
        id: String,
        number: String,
        title: String,
        revs: Vec<Value>,
        current: String,
    }
    let mut rows: Vec<Row> = Vec::new();
    for (k, i) in issues_v.iter().enumerate() {
        for s in i.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default() {
            let sid = s.get("id").map(to_js_string).unwrap_or_default();
            let idx = match rows.iter().position(|r| r.id == sid) {
                Some(x) => x,
                None => {
                    rows.push(Row {
                        id: sid,
                        number: String::new(),
                        title: String::new(),
                        revs: issues_v.iter().map(|_| Value::Null).collect(),
                        current: String::new(),
                    });
                    rows.len() - 1
                }
            };
            let r = &mut rows[idx];
            r.number = s.get("number").map(to_js_string).unwrap_or_default();
            r.title = s.get("title").map(to_js_string).unwrap_or_default();
            r.current = s.get("rev").map(to_js_string).unwrap_or_default();
            if k < r.revs.len() {
                r.revs[k] = json!({
                    "issue": i.get("id").cloned().unwrap_or(Value::Null),
                    "code": i.get("code").cloned().unwrap_or(Value::Null),
                    "rev": s.get("rev").cloned().unwrap_or(Value::Null),
                    "state": s.get("state").cloned().unwrap_or(Value::Null),
                });
            }
        }
    }
    let mut sheet_vals: Vec<Value> = rows
        .into_iter()
        .map(|r| json!({ "id": r.id, "number": r.number, "title": r.title, "revs": r.revs, "current": r.current }))
        .collect();
    sheet_vals.sort_by(by_number);
    let records: Vec<Value> = all
        .iter()
        .map(|r| {
            let mut m = r.as_object().cloned().unwrap_or_default();
            let code = code_of(&r.get("issue").map(to_js_string).unwrap_or_default());
            m.insert("issueCode".into(), Value::from(code));
            Value::Object(m)
        })
        .collect();
    json!({ "issues": issues, "sheets": sheet_vals, "records": records })
}

fn w_of(words: &Value, k: &str, d: &str) -> Value {
    match words.get(k) {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => Value::from(d),
    }
}

fn w_str(words: &Value, k: &str, d: &str) -> String {
    match words.get(k) {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => d.to_string(),
    }
}

/// `changelogTable(history, words, opts)`.
pub fn changelog_table(history: &Value, words: &Value, opts: &Value) -> Value {
    let l = changelog(history, opts);
    let issues = l.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut head: Vec<Value> = vec![w_of(words, "sheet", "Sheet"), w_of(words, "title", "Title")];
    for i in &issues {
        let code = i.get("code").map(to_js_string).unwrap_or_default();
        let date = i.get("date").map(to_js_string).unwrap_or_default();
        head.push(Value::from(if date.is_empty() { code } else { format!("{code} {date}") }));
    }
    head.push(w_of(words, "current", "Current revision"));
    let rows: Vec<Value> = l
        .get("sheets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|s| {
            let mut row: Vec<Value> = vec![s.get("number").cloned().unwrap_or(Value::Null), s.get("title").cloned().unwrap_or(Value::Null)];
            for r in s.get("revs").and_then(Value::as_array).cloned().unwrap_or_default() {
                if r.is_null() {
                    row.push(Value::from(""));
                } else if r.get("state").and_then(Value::as_str) == Some("unchanged") {
                    row.push(Value::from(format!("({})", r.get("rev").map(to_js_string).unwrap_or_default())));
                } else {
                    row.push(r.get("rev").cloned().unwrap_or(Value::Null));
                }
            }
            row.push(s.get("current").cloned().unwrap_or(Value::Null));
            Value::Array(row)
        })
        .collect();
    json!({ "head": head, "rows": rows, "log": l })
}

fn csv_cell(v: &Value) -> String {
    let s = match v {
        Value::Null => String::new(),
        x => to_js_string(x),
    };
    let first = s.chars().next().unwrap_or('\0');
    let dangerous = first == '=' || first == '+' || first == '-' || first == '@' || first == '\t' || first == '\r';
    let numeric = {
        let b = s.as_bytes();
        let mut i = 0;
        let mut ok = true;
        if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        ok &= i > start;
        if i < b.len() && (b[i] == b'.' || b[i] == b',') {
            i += 1;
            let st2 = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            ok &= i > st2;
        }
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            i += 1;
            if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                i += 1;
            }
            let st3 = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            ok &= i > st3;
        }
        ok && i == b.len()
    };
    let s = if dangerous && !numeric { format!("'{s}") } else { s };
    if s.contains('"') || s.contains(',') || s.contains('\r') || s.contains('\n') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

fn csv_line(cells: &[Value]) -> String {
    cells.iter().map(csv_cell).collect::<Vec<_>>().join(",")
}

/// `changelogCsv(history, words, opts)`: three blocks (the issues, the sheet table, the records), CRLF line ends.
pub fn changelog_csv(history: &Value, words: &Value, opts: &Value) -> String {
    let t = changelog_table(history, words, opts);
    let l = t.get("log").cloned().unwrap_or(Value::Null);
    let mut out: Vec<String> = Vec::new();
    out.push(csv_line(&[
        w_of(words, "issue", "Issue"),
        w_of(words, "date", "Date"),
        w_of(words, "purpose", "Purpose"),
        w_of(words, "name", "Name"),
        w_of(words, "by", "By"),
        w_of(words, "sheets", "Sheets"),
        w_of(words, "first", "First issue"),
        w_of(words, "revised", "Revised"),
        w_of(words, "unchanged", "Unchanged"),
        w_of(words, "records", "Records"),
        w_of(words, "note", "Note"),
    ]));
    for i in l.get("issues").and_then(Value::as_array).cloned().unwrap_or_default() {
        let purpose = i.get("purpose").map(to_js_string).unwrap_or_default();
        out.push(csv_line(&[
            i.get("code").cloned().unwrap_or(Value::Null),
            i.get("date").cloned().unwrap_or(Value::Null),
            w_of(words, &format!("purpose.{purpose}"), &purpose),
            i.get("name").cloned().unwrap_or(Value::Null),
            i.get("by").cloned().unwrap_or(Value::Null),
            i.get("sheets").cloned().unwrap_or(Value::Null),
            i.get("first").cloned().unwrap_or(Value::Null),
            i.get("revised").cloned().unwrap_or(Value::Null),
            i.get("unchanged").cloned().unwrap_or(Value::Null),
            i.get("records").cloned().unwrap_or(Value::Null),
            i.get("note").cloned().unwrap_or(Value::Null),
        ]));
    }
    out.push(String::new());
    out.push(csv_line(t.get("head").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[])));
    for r in t.get("rows").and_then(Value::as_array).cloned().unwrap_or_default() {
        out.push(csv_line(r.as_array().map(|a| a.as_slice()).unwrap_or(&[])));
    }
    let recs = l.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    if !recs.is_empty() {
        out.push(String::new());
        out.push(csv_line(&[
            w_of(words, "ref", "Reference"),
            w_of(words, "kind", "Kind"),
            w_of(words, "issue", "Issue"),
            w_of(words, "date", "Date"),
            w_of(words, "title", "Title"),
            w_of(words, "status", "Status"),
            w_of(words, "sheets", "Sheets"),
            w_of(words, "rev", "Revision"),
            w_of(words, "by", "By"),
            w_of(words, "link", "Link or file"),
            w_of(words, "note", "Note"),
        ]));
        for r in recs {
            let kind = r.get("kind").map(to_js_string).unwrap_or_default();
            let status = r.get("status").map(to_js_string).unwrap_or_default();
            let sheets_join: Vec<String> =
                r.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(to_js_string).collect();
            let link = {
                let lv = r.get("link").map(to_js_string).unwrap_or_default();
                if !lv.is_empty() { lv } else { r.get("file").and_then(|f| f.get("name")).map(to_js_string).unwrap_or_default() }
            };
            out.push(csv_line(&[
                r.get("ref").cloned().unwrap_or(Value::Null),
                w_of(words, &format!("kind.{kind}"), &kind),
                r.get("issueCode").cloned().unwrap_or(Value::Null),
                r.get("date").cloned().unwrap_or(Value::Null),
                r.get("title").cloned().unwrap_or(Value::Null),
                w_of(words, &format!("status.{status}"), &status),
                Value::from(sheets_join.join(" ")),
                r.get("rev").cloned().unwrap_or(Value::Null),
                r.get("by").cloned().unwrap_or(Value::Null),
                Value::from(link),
                r.get("note").cloned().unwrap_or(Value::Null),
            ]));
        }
    }
    format!("{}\r\n", out.join("\r\n"))
}

fn md_cell(v: &Value) -> String {
    let s = match v {
        Value::Null => String::new(),
        x => to_js_string(x),
    };
    let s = s.replace("\r\n", " ").replace('\n', " ");
    s.chars().map(|c| if "\\*_`|#[]".contains(c) { format!("\\{c}") } else { c.to_string() }).collect()
}

fn md_rows(head: &Value, rows: &[Value]) -> String {
    let h: Vec<Value> = head.as_array().cloned().unwrap_or_default();
    let mut all: Vec<Vec<Value>> = Vec::new();
    all.push(h.clone());
    all.push(h.iter().map(|_| Value::from("---")).collect());
    for r in rows {
        all.push(r.as_array().cloned().unwrap_or_default());
    }
    all.iter().map(|r| format!("| {} |", r.iter().map(md_cell).collect::<Vec<_>>().join(" | "))).collect::<Vec<_>>().join("\n")
}

/// `changelogMarkdown(history, words, opts)`.
pub fn changelog_markdown(history: &Value, words: &Value, opts: &Value) -> String {
    let t = changelog_table(history, words, opts);
    let l = t.get("log").cloned().unwrap_or(Value::Null);
    let issues = l.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    if issues.is_empty() {
        return w_str(words, "none", "Nothing has been issued yet.");
    }
    let issue_rows: Vec<Value> = issues
        .iter()
        .map(|i| {
            let purpose = i.get("purpose").map(to_js_string).unwrap_or_default();
            let mut named: Vec<String> = Vec::new();
            let n = i.get("name").map(to_js_string).unwrap_or_default();
            let nt = i.get("note").map(to_js_string).unwrap_or_default();
            if !n.is_empty() {
                named.push(n);
            }
            if !nt.is_empty() {
                named.push(nt);
            }
            Value::Array(vec![
                i.get("code").cloned().unwrap_or(Value::Null),
                i.get("date").cloned().unwrap_or(Value::Null),
                w_of(words, &format!("purpose.{purpose}"), &purpose),
                i.get("sheets").cloned().unwrap_or(Value::Null),
                i.get("revised").cloned().unwrap_or(Value::Null),
                Value::from(named.join(": ")),
            ])
        })
        .collect();
    let mut parts: Vec<String> = vec![
        md_rows(
            &json!([
                w_of(words, "issue", "Issue"),
                w_of(words, "date", "Date"),
                w_of(words, "purpose", "Purpose"),
                w_of(words, "sheets", "Sheets"),
                w_of(words, "revised", "Revised"),
                w_of(words, "note", "Note")
            ]),
            &issue_rows,
        ),
        md_rows(t.get("head").unwrap_or(&Value::Null), &t.get("rows").and_then(Value::as_array).cloned().unwrap_or_default()),
    ];
    let recs = l.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    if !recs.is_empty() {
        let rows: Vec<Value> = recs
            .iter()
            .map(|r| {
                let kind = r.get("kind").map(to_js_string).unwrap_or_default();
                let status = r.get("status").map(to_js_string).unwrap_or_default();
                Value::Array(vec![
                    r.get("ref").cloned().unwrap_or(Value::Null),
                    w_of(words, &format!("kind.{kind}"), &kind),
                    r.get("issueCode").cloned().unwrap_or(Value::Null),
                    r.get("date").cloned().unwrap_or(Value::Null),
                    r.get("title").cloned().unwrap_or(Value::Null),
                    w_of(words, &format!("status.{status}"), &status),
                ])
            })
            .collect();
        parts.push(md_rows(
            &json!([
                w_of(words, "ref", "Reference"),
                w_of(words, "kind", "Kind"),
                w_of(words, "issue", "Issue"),
                w_of(words, "date", "Date"),
                w_of(words, "title", "Title"),
                w_of(words, "status", "Status")
            ]),
            &rows,
        ));
    }
    parts.join("\n\n")
}

// ---- exchange between apps ----

fn pretty1(v: &Value) -> String {
    // JSON.stringify(v, null, 1): the pretty printer at two spaces, re-indented to one
    let s = crate::json::stringify_pretty(v);
    s.split('\n')
        .map(|l| {
            let n = l.chars().take_while(|c| *c == ' ').count();
            format!("{}{}", " ".repeat(n / 2), &l[n..])
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `historyJson(history, { prints })`: `JSON.stringify({ ...cleanHistory(history), ...(prints when non-empty) }, null, 1)`.
pub fn history_json(history: &Value, opts: &Value) -> String {
    let h = clean_history(history);
    let prints = opts.get("prints").cloned().unwrap_or(Value::Null);
    let has_prints = prints.as_object().is_some_and(|m| !m.is_empty());
    let mut m = h.as_object().cloned().unwrap_or_default();
    if has_prints {
        m.insert("prints".into(), prints);
    }
    pretty1(&Value::Object(m))
}

/// `readHistoryJson(text)` → { ok, history, prints } | { ok:false, why }.
pub fn read_history_json(text: &Value) -> Value {
    if let Value::String(s) = text {
        if s.encode_utf16().count() > 64 * 1024 * 1024 {
            return json!({ "ok": false, "why": "size" });
        }
    }
    let raw: Value = match text {
        Value::String(s) => match serde_json::from_str::<Value>(s) {
            Ok(v) => v,
            Err(_) => return json!({ "ok": false, "why": "json" }),
        },
        other => other.clone(),
    };
    if raw.is_null() || raw.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return json!({ "ok": false, "why": "format" });
    }
    if raw.get("version").and_then(Value::as_f64).is_some_and(|v| v > VERSION) {
        return json!({ "ok": false, "why": "newer" });
    }
    let mut prints = Map::new();
    if let Some(Value::Object(p)) = raw.get("prints") {
        for (k, v) in p {
            if !id_ok(Some(&Value::from(k.clone()))).is_empty() {
                if let Some(s) = v.as_str() {
                    prints.insert(k.clone(), Value::from(s));
                }
            }
        }
    }
    json!({ "ok": true, "history": clean_history(&raw), "prints": Value::Object(prints) })
}

/// `mergeHistory(a, b)`: issues by id (a's order, then b's new ones by date), records by id (the newer `at` wins).
pub fn merge_history(a: &Value, b: &Value) -> Value {
    let aa = clean_history(a);
    let bb = clean_history(b);
    let a_issues = aa.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let b_issues = bb.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let have: Vec<String> = a_issues.iter().map(|i| i.get("id").map(to_js_string).unwrap_or_default()).collect();
    let fresh: Vec<Value> =
        b_issues.iter().filter(|i| !have.contains(&i.get("id").map(to_js_string).unwrap_or_default())).cloned().collect();
    let mut issues: Vec<Value> = a_issues.clone();
    issues.extend(fresh.clone());
    if !fresh.is_empty() {
        issues.sort_by(|x, y| {
            let xd = x.get("date").map(to_js_string).unwrap_or_default();
            let yd = y.get("date").map(to_js_string).unwrap_or_default();
            if !xd.is_empty() && !yd.is_empty() && xd != yd { xd.cmp(&yd) } else { std::cmp::Ordering::Equal }
        });
    }
    let a_recs = aa.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    let b_recs = bb.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut recs: Vec<Value> = Vec::new();
    for r in &a_recs {
        recs.push(r.clone());
    }
    for r in &b_recs {
        let id = r.get("id").map(to_js_string).unwrap_or_default();
        match recs.iter().position(|x| x.get("id").map(to_js_string).unwrap_or_default() == id) {
            Some(i) => {
                let m_at = recs[i].get("at").map(to_js_string).unwrap_or_default();
                let r_at = r.get("at").map(to_js_string).unwrap_or_default();
                if r_at > m_at {
                    recs[i] = r.clone();
                }
            }
            None => recs.push(r.clone()),
        }
    }
    let added_records = b_recs.iter().filter(|r| !a_recs.iter().any(|x| x.get("id") == r.get("id"))).count();
    let mut out = aa.as_object().cloned().unwrap_or_default();
    out.insert("issues".into(), Value::Array(issues));
    out.insert("records".into(), Value::Array(recs));
    out.insert("added".into(), json!({ "issues": fresh.len(), "records": added_records }));
    Value::Object(out)
}

/// `fromSheetIssues(entries, { app, purpose, titles })`: a per-sheet issue log regrouped as issues by date and note.
pub fn from_sheet_issues(entries: &Value, opts: &Value) -> Value {
    let app = str_of(opts.get("app"), 200);
    let purpose = opts.get("purpose").cloned().unwrap_or(Value::from("construction"));
    let titles = opts.get("titles").cloned().unwrap_or(Value::Null);
    let mut h = empty_history();
    let mut groups: Vec<(String, String, String)> = Vec::new(); // key, date, note
    let mut by_key: Vec<(String, Vec<Value>)> = Vec::new();
    for e in entries.as_array().cloned().unwrap_or_default() {
        let k = format!("{}|{}", e.get("date").map(to_js_string).unwrap_or_default(), e.get("note").map(to_js_string).unwrap_or_default());
        match by_key.iter().position(|(kk, _)| *kk == k) {
            Some(i) => by_key[i].1.push(e.clone()),
            None => {
                let date = e.get("date").map(to_js_string).unwrap_or_default();
                let note = e.get("note").map(to_js_string).unwrap_or_default();
                by_key.push((k.clone(), vec![e.clone()]));
                groups.push((k, date, note));
            }
        }
    }
    let keys: Vec<String> = by_key.iter().map(|(k, _)| k.clone()).collect();
    let mut order: Vec<String> = keys.clone();
    let gdates: Vec<(String, String)> = groups.iter().map(|(k, d, n)| (k.clone(), format!("{d}|{n}"))).collect();
    order.sort_by(|a, b| {
        let ka = gdates.iter().find(|(k, _)| k == a).map(|(_, v)| v.clone()).unwrap_or_default();
        let kb = gdates.iter().find(|(k, _)| k == b).map(|(_, v)| v.clone()).unwrap_or_default();
        ka.cmp(&kb)
    });
    let mut seen: Vec<String> = Vec::new();
    for k in order {
        let Some((_, g)) = by_key.iter().find(|(kk, _)| *kk == k) else { continue };
        let mut revs: Vec<String> = g.iter().map(|e| e.get("rev").map(to_js_string).unwrap_or_default()).collect();
        revs.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
        let code = revs.pop().filter(|c| !c.is_empty()).unwrap_or_else(|| "A".to_string());
        let mut sheets: Vec<Value> = Vec::new();
        for e in g {
            let raw_sheet = e.get("sheet").map(to_js_string).unwrap_or_default();
            let cleaned: String = raw_sheet
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == ':' || c == '$' || c == '-' { c } else { '_' })
                .collect();
            let id = char_id_ok(&cleaned);
            let first = !seen.contains(&id);
            seen.push(id.clone());
            let title = match &titles {
                Value::Object(m) => m.get(&raw_sheet).map(to_js_string).unwrap_or_default(),
                _ => String::new(),
            };
            sheets.push(json!({
                "id": id,
                "number": e.get("number").cloned().unwrap_or(Value::Null),
                "title": title,
                "rev": e.get("rev").cloned().unwrap_or(Value::Null),
                "hash": e.get("hash").map(to_js_string).unwrap_or_default(),
                "state": if first { "first" } else { "revised" },
                "scope": Value::Null,
            }));
        }
        let date = g.first().and_then(|e| e.get("date")).cloned().unwrap_or(Value::from(""));
        let note = g.first().and_then(|e| e.get("note")).cloned().unwrap_or(Value::from(""));
        h = add_issue(
            &h,
            &json!({
                "id": format!("i{}", text_print(&Value::from(format!("{app}|{k}")))),
                "code": code,
                "purpose": purpose.clone(),
                "name": "",
                "date": date,
                "by": "",
                "note": note,
                "app": app,
                "sheets": sheets,
            }),
        );
    }
    h
}
