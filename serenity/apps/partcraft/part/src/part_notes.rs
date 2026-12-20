//! part-notes.js — numbered notes pinned to a part or placed parts of an assembly (0.13 MW.65; DOM-free).
//! Ported: the limits, `cleanOn(on)`, `cleanNotes(raw)` and `cleanAsmNotes(raw)` (a note's `on` carrying `inst`), with
//! `topo_refs::clean_ref` for the face / edge / point references, and the editing helpers `byId`, `addNote`,
//! `editNote`, `addReply`, `removeNote`, `renumber`, `counts`, `stateOf` and `filtered`, plus `nearestOn` and
//! `sketchHolds`. Following a rebuild (`resolveNotes`, `resolveItems`) waits on the topo-ref tables.

use crate::js;
use crate::jv;
use crate::topo_refs;
use serde_json::Value;
use std::collections::HashSet;

pub const MAX_TEXT: usize = 2000;
pub const MAX_NOTES: usize = 2000;
pub const MAX_REPLIES: usize = 20;
pub const KINDS: [&str; 4] = ["face", "edge", "point", "sketch"];

fn pt3(p: Option<&Value>) -> bool {
    p.and_then(Value::as_array)
        .is_some_and(|a| a.len() == 3 && a.iter().all(|x| x.as_f64().is_some_and(|n| n.is_finite() && n.abs() <= 1e7)))
}

fn r6(v: f64) -> f64 {
    let x = js::round(v * 1e6) / 1e6;
    if x == 0.0 { 0.0 } else { x }
}

fn clean1(v: Option<&Value>, n: usize) -> String {
    let s = js::str_of(v);
    let clean: String = s.chars().map(|c| if c <= '\u{8}' || ('\u{b}'..='\u{1f}').contains(&c) { ' ' } else { c }).collect();
    js::slice16(&clean, n)
}

fn iso_day(v: Option<&Value>) -> String {
    let s = js::str_of(v);
    let b = s.as_bytes();
    let ok = b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if ok { s } else { String::new() }
}

fn iso_time(v: Option<&Value>) -> String {
    let s = js::str_of(v);
    let b = s.as_bytes();
    let d_ok =
        b.len() >= 10 && b[4] == b'-' && b[7] == b'-' && b[..10].iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if !d_ok {
        return String::new();
    }
    if b.len() == 10 {
        return s;
    }
    let mut i = 10usize;
    let digits = |i: usize, n: usize| -> bool { b.len() >= i + n && b[i..i + n].iter().all(u8::is_ascii_digit) };
    if b.get(i) != Some(&b'T') {
        return String::new();
    }
    i += 1;
    if !digits(i, 2) {
        return String::new();
    }
    i += 2;
    if b.get(i) != Some(&b':') {
        return String::new();
    }
    i += 1;
    if !digits(i, 2) {
        return String::new();
    }
    i += 2;
    if b.get(i) == Some(&b':') {
        i += 1;
        if !digits(i, 2) {
            return String::new();
        }
        i += 2;
        if b.get(i) == Some(&b'.') {
            i += 1;
            let mut k = 0usize;
            while i + k < b.len() && b[i + k].is_ascii_digit() && k < 3 {
                k += 1;
            }
            if k == 0 || (i + k < b.len() && b[i + k].is_ascii_digit()) {
                return String::new();
            }
            i += k;
        }
    }
    if b.get(i) == Some(&b'Z') && i + 1 == b.len() { s } else { String::new() }
}

fn clean_replies(raw: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let Some(arr) = raw.and_then(Value::as_array) else { return out };
    for r in arr {
        if out.len() >= MAX_REPLIES {
            break;
        }
        if !r.is_object() {
            continue;
        }
        let Some(text) = r.get("text").and_then(Value::as_str) else { continue };
        let cleaned = clean1(Some(&Value::String(text.to_string())), MAX_TEXT);
        let text = js::trim(&cleaned).to_string();
        if text.is_empty() {
            continue;
        }
        out.push(jv::obj(vec![("text", text.into()), ("by", clean1(r.get("by"), 60).into()), ("date", iso_time(r.get("date")).into())]));
    }
    out
}

fn sketch_feature_ok(s: &str) -> bool {
    s.len() >= 2 && s.starts_with('f') && s[1..].bytes().all(|c| c.is_ascii_digit())
}

fn item_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 40 && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

/// `cleanOn(on)`: the `on` of an untrusted note → clean, or null.
pub fn clean_on(on: Option<&Value>) -> Value {
    let Some(on) = on.filter(|o| o.is_object()) else { return Value::Null };
    let Some(kind) = on.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k)) else { return Value::Null };
    let Some(rf) = on.get("ref").filter(|r| r.is_object() || r.is_array()) else { return Value::Null };
    if kind == "sketch" {
        let Some(feature) = rf.get("feature").and_then(Value::as_str).filter(|f| sketch_feature_ok(f)) else { return Value::Null };
        let mut refo = jv::obj(vec![("feature", feature.into())]);
        if let Some(item) = rf.get("item").and_then(Value::as_str).filter(|s| item_ok(s)) {
            jv::set(&mut refo, "item", item.into());
        }
        let mut out = jv::obj(vec![("kind", "sketch".into()), ("ref", refo)]);
        if let Some(inst) = on.get("inst").and_then(Value::as_str) {
            jv::set(&mut out, "inst", js::slice16(inst, 40).into());
        }
        return out;
    }
    let ref_kind = match kind {
        "face" => "face",
        "edge" => "edge",
        _ => "vertex",
    };
    let cleaned = topo_refs::clean_ref(ref_kind, Some(rf));
    if cleaned.is_null() {
        return Value::Null;
    }
    let mut out = jv::obj(vec![("kind", kind.into()), ("ref", cleaned)]);
    if let Some(inst) = on.get("inst").and_then(Value::as_str) {
        jv::set(&mut out, "inst", js::slice16(inst, 40).into());
    }
    out
}

fn id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 24 && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

fn num_key(n: f64) -> String {
    js::string_of(Some(&jv::num(n)))
}

/// `cleanNotes(raw)`: a file's `notes` → the clean list (a broken note is dropped; renumbered only when numbers clash).
pub fn clean_notes(raw: Option<&Value>) -> Vec<Value> {
    let Some(arr) = raw.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    let mut ids: HashSet<String> = HashSet::new();
    let mut ns: HashSet<String> = HashSet::new();
    for r in arr {
        if out.len() >= MAX_NOTES {
            break;
        }
        if !r.is_object() || r.get("text").and_then(Value::as_str).is_none() {
            continue;
        }
        let on = clean_on(r.get("on"));
        if on.is_null() || !pt3(r.get("at")) {
            continue;
        }
        let id = r.get("id").and_then(Value::as_str).filter(|s| id_ok(s) && !ids.contains(*s)).map(str::to_string);
        let n_val =
            r.get("n").and_then(Value::as_f64).filter(|x| x.is_finite() && x.fract() == 0.0 && *x > 0.0 && !ns.contains(&num_key(*x)));
        let n = n_val.map_or(Value::Null, |_| r.get("n").cloned().unwrap_or(Value::Null));
        let replies = clean_replies(r.get("replies"));
        let at: Vec<Value> = jv::arr(r.get("at")).iter().map(|x| jv::num(r6(jv::as_num(Some(x)).unwrap_or(f64::NAN)))).collect();
        let mut o = jv::obj(vec![
            ("id", id.clone().map_or(Value::Null, Into::into)),
            ("n", n),
            ("text", clean1(r.get("text"), MAX_TEXT).into()),
            ("on", on),
            ("at", Value::Array(at)),
            ("by", clean1(r.get("by"), 60).into()),
            ("date", iso_day(r.get("date")).into()),
            ("done", jv::truthy(r.get("done")).into()),
            ("lost", jv::truthy(r.get("lost")).into()),
        ]);
        if matches!(r.get("ai"), Some(Value::Bool(true))) {
            jv::set(&mut o, "ai", true.into());
        }
        if !replies.is_empty() {
            jv::set(&mut o, "replies", Value::Array(replies));
        }
        out.push(o);
        if let Some(id) = &id {
            ids.insert(id.clone());
        }
        if let Some(n) = n_val {
            ns.insert(num_key(n));
        }
    }
    let mut seq = 1usize;
    for o in out.iter_mut() {
        if o.get("id").is_some_and(Value::is_null) {
            while ids.contains(&format!("n{seq}")) {
                seq += 1;
            }
            let id = format!("n{seq}");
            jv::set(o, "id", id.clone().into());
            ids.insert(id);
        }
    }
    let mut m = 1usize;
    for o in out.iter_mut() {
        if o.get("n").is_some_and(Value::is_null) {
            while ns.contains(&num_key(m as f64)) {
                m += 1;
            }
            jv::set(o, "n", jv::unum(m));
            ns.insert(num_key(m as f64));
        }
    }
    out
}

/// `cleanAsmNotes(raw)`: notes whose `on` names a placed instance.
pub fn clean_asm_notes(raw: Option<&Value>) -> Vec<Value> {
    clean_notes(raw).into_iter().filter(|n| n.get("on").and_then(|o| o.get("inst")).is_some_and(|v| jv::truthy(Some(v)))).collect()
}

// ---------------------------------------------------------------- editing the notes

fn js_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(Value::String(x)), Some(Value::String(y))) => x == y,
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        (Some(Value::Null), Some(Value::Null)) => true,
        _ => false,
    }
}

fn names(part: &Value) -> &[Value] {
    jv::arr(part.get("notes"))
}

fn note_index(part: &Value, id: &Value) -> Option<usize> {
    names(part).iter().position(|x| js_eq(x.get("id"), Some(id)) || js_eq(x.get("n"), Some(id)))
}

/// `byId(part, id)`: the note with this id or number, or null.
pub fn by_id(part: &Value, id: &Value) -> Value {
    note_index(part, id).map_or(Value::Null, |i| names(part)[i].clone())
}

fn next_id(part: &Value) -> String {
    let list = names(part);
    let mut i = list.len() + 1;
    loop {
        let cand = format!("n{i}");
        if !list.iter().any(|x| x.get("id").and_then(Value::as_str) == Some(cand.as_str())) {
            return cand;
        }
        i += 1;
    }
}

fn next_n(part: &Value) -> f64 {
    names(part).iter().fold(0.0f64, |m, x| js::max(m, jv::as_num(x.get("n")).unwrap_or(f64::NAN))) + 1.0
}

fn utc_parts() -> (i64, i64, i64, i64, i64, i64) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    if m <= 2 {
        y += 1;
    }
    (y, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn today() -> String {
    let (y, m, d, _, _, _) = utc_parts();
    format!("{y:04}-{m:02}-{d:02}")
}

fn now_time() -> String {
    let (y, m, d, hh, mm, ss) = utc_parts();
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// `addNote(part, { text, on, at, by, date, ai })` → the note, or `{ error }`.
pub fn add_note(part: &mut Value, opts: Option<&Value>) -> Value {
    let o = opts.unwrap_or(&Value::Null);
    let cleaned = clean1(o.get("text"), MAX_TEXT);
    let tx = js::trim(&cleaned).to_string();
    if tx.is_empty() {
        return jv::obj(vec![("error", "notes.err.empty".into())]);
    }
    if names(part).len() >= MAX_NOTES {
        return jv::obj(vec![("error", "notes.err.many".into())]);
    }
    let oon = clean_on(o.get("on"));
    if oon.is_null() || !pt3(o.get("at")) {
        return jv::obj(vec![("error", "notes.err.where".into())]);
    }
    let id = next_id(part);
    let n = next_n(part);
    let at: Vec<Value> = jv::arr(o.get("at")).iter().map(|x| jv::num(r6(jv::as_num(Some(x)).unwrap_or(f64::NAN)))).collect();
    let by = clean1(o.get("by"), 60);
    let day = iso_day(o.get("date"));
    let date = if day.is_empty() { today() } else { day };
    let mut note = jv::obj(vec![
        ("id", id.into()),
        ("n", jv::num(n)),
        ("text", tx.into()),
        ("on", oon),
        ("at", Value::Array(at)),
        ("by", by.into()),
        ("date", date.into()),
        ("done", false.into()),
        ("lost", false.into()),
    ]);
    if jv::truthy(o.get("ai")) {
        jv::set(&mut note, "ai", true.into());
    }
    let mut arr = names(part).to_vec();
    arr.push(note.clone());
    jv::set(part, "notes", Value::Array(arr));
    note
}

/// `editNote(part, id, { text, done, ai })` → the note or null / `{ error }`.
pub fn edit_note(part: &mut Value, id: &Value, opts: Option<&Value>) -> Value {
    let Some(idx) = note_index(part, id) else { return Value::Null };
    let o = opts.unwrap_or(&Value::Null);
    let mut note = names(part)[idx].clone();
    if let Some(t) = o.get("text") {
        let cleaned = clean1(Some(t), MAX_TEXT);
        let tx = js::trim(&cleaned).to_string();
        if tx.is_empty() {
            return jv::obj(vec![("error", "notes.err.empty".into())]);
        }
        jv::set(&mut note, "text", tx.into());
    }
    if let Some(d) = o.get("done") {
        jv::set(&mut note, "done", jv::truthy(Some(d)).into());
    }
    if let Some(a) = o.get("ai") {
        if jv::truthy(Some(a)) {
            jv::set(&mut note, "ai", true.into());
        } else {
            jv::del(&mut note, "ai");
        }
    }
    if let Some(arr) = part.get_mut("notes").and_then(Value::as_array_mut) {
        arr[idx] = note.clone();
    }
    note
}

/// `addReply(part, id, { text, by, date })` → the answer, null or `{ error }`.
pub fn add_reply(part: &mut Value, id: &Value, opts: Option<&Value>) -> Value {
    let Some(idx) = note_index(part, id) else { return Value::Null };
    let o = opts.unwrap_or(&Value::Null);
    let cleaned = clean1(o.get("text"), MAX_TEXT);
    let tx = js::trim(&cleaned).to_string();
    if tx.is_empty() {
        return jv::obj(vec![("error", "notes.err.empty".into())]);
    }
    let mut note = names(part)[idx].clone();
    let existing = jv::arr(note.get("replies"));
    if existing.len() >= MAX_REPLIES {
        return jv::obj(vec![("error", "notes.err.replies".into())]);
    }
    let day = iso_time(o.get("date"));
    let date = if day.is_empty() { now_time() } else { day };
    let reply = jv::obj(vec![("text", tx.into()), ("by", clean1(o.get("by"), 60).into()), ("date", date.into())]);
    let mut reps = existing.to_vec();
    reps.push(reply.clone());
    jv::set(&mut note, "replies", Value::Array(reps));
    if let Some(arr) = part.get_mut("notes").and_then(Value::as_array_mut) {
        arr[idx] = note;
    }
    reply
}

/// `removeNote(part, id)`: delete a note (the others keep their numbers until Renumber).
pub fn remove_note(part: &mut Value, id: &Value) -> bool {
    let Some(idx) = note_index(part, id) else { return false };
    let empty = if let Some(arr) = part.get_mut("notes").and_then(Value::as_array_mut) {
        arr.remove(idx);
        arr.is_empty()
    } else {
        false
    };
    if empty {
        jv::del(part, "notes");
    }
    true
}

/// `renumber(part)`: number the notes 1, 2, 3 … in their present order of number.
pub fn renumber(part: &mut Value) -> usize {
    let mut arridx: Vec<(usize, f64)> =
        names(part).iter().enumerate().map(|(i, x)| (i, jv::as_num(x.get("n")).unwrap_or(f64::NAN))).collect();
    arridx.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let n = arridx.len();
    if let Some(arr) = part.get_mut("notes").and_then(Value::as_array_mut) {
        for (rank, (idx, _)) in arridx.iter().enumerate() {
            jv::set(&mut arr[*idx], "n", jv::unum(rank + 1));
        }
    }
    n
}

/// `counts(part, extra)`: open (not done, not lost), done, lost and all.
pub fn counts(part: &Value, extra: Option<&Value>) -> Value {
    let mut open = 0usize;
    let mut done = 0usize;
    let mut lost = 0usize;
    let mut all = 0usize;
    let mut tally = |x: &Value| {
        let is_lost = jv::truthy(x.get("lost"));
        let is_done = jv::truthy(x.get("done"));
        if is_lost {
            lost += 1;
        } else if is_done {
            done += 1;
        } else {
            open += 1;
        }
        all += 1;
    };
    for x in names(part) {
        tally(x);
    }
    for x in jv::arr(extra) {
        tally(x);
    }
    jv::obj(vec![("open", jv::unum(open)), ("done", jv::unum(done)), ("lost", jv::unum(lost)), ("all", jv::unum(all))])
}

/// `stateOf(n)`: lost, done or open.
pub fn state_of(n: &Value) -> &'static str {
    if jv::truthy(n.get("lost")) {
        "lost"
    } else if jv::truthy(n.get("done")) {
        "done"
    } else {
        "open"
    }
}

fn str_or_empty(v: Option<&Value>) -> String {
    if jv::truthy(v) { js::str_of(v) } else { String::new() }
}

/// `filtered(part, { filter, query, extra })`: the notes the filter and search let through; a placed part's own
/// notes follow, in their own order.
pub fn filtered(part: &Value, opts: Option<&Value>) -> Vec<Value> {
    let o = opts.unwrap_or(&Value::Null);
    let filter_v = o.get("filter");
    let state_ok = |n: &Value| -> bool {
        match filter_v {
            None => true,
            Some(v) => v.as_str() == Some("all") || v.as_str() == Some(state_of(n)),
        }
    };
    let qraw = match o.get("query") {
        Some(v) if jv::truthy(Some(v)) => js::str_of(Some(v)),
        _ => String::new(),
    };
    let q = js::lower(&js::trim(&qraw));
    let keep = |n: &Value| -> bool {
        if !state_ok(n) {
            return false;
        }
        if q.is_empty() {
            return true;
        }
        let text = js::lower(&js::str_of(n.get("text")));
        if text.contains(&q) {
            return true;
        }
        if js::lower(&str_or_empty(n.get("by"))).contains(&q) {
            return true;
        }
        let n_str = match n.get("n") {
            Some(v) => js::str_of(Some(v)),
            None => "undefined".into(),
        };
        if n_str == q {
            return true;
        }
        js::lower(&str_or_empty(n.get("partName"))).contains(&q)
    };
    let mut own: Vec<Value> = names(part).iter().filter(|n| keep(n)).cloned().collect();
    own.sort_by(|a, b| {
        let an = jv::as_num(a.get("n")).unwrap_or(f64::NAN);
        let bn = jv::as_num(b.get("n")).unwrap_or(f64::NAN);
        an.partial_cmp(&bn).unwrap_or(std::cmp::Ordering::Equal)
    });
    for x in jv::arr(o.get("extra")) {
        if keep(x) {
            own.push(x.clone());
        }
    }
    own
}

// ---------------------------------------------------------------- following a rebuild

fn as_v3(v: Option<&Value>) -> [f64; 3] {
    let a = jv::arr(v);
    let g = |i: usize| jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    [g(0), g(1), g(2)]
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mul3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `nearestOn(kind, rec, p)`: the nearest point of a record's geometry to p (face: its plane or axis; edge: its segment
/// or circle; vertex: itself).
pub fn nearest_on(kind: &str, rec: &Value, p: &Value) -> Value {
    let pp = as_v3(Some(p));
    if kind == "vertex" {
        return Value::Array(jv::arr(rec.get("at")).to_vec());
    }
    if kind == "face" {
        if rec.get("type").and_then(Value::as_str) == Some("plane")
            && let Some(nv) = rec.get("n").filter(|n| jv::truthy(Some(n)))
        {
            let n = as_v3(Some(nv));
            let d = dot3(sub3(pp, as_v3(rec.get("at"))), n);
            return jv::nums(&sub3(pp, mul3(n, d)));
        }
        return Value::Array(jv::arr(rec.get("at")).to_vec());
    }
    if let Some(circ) = rec.get("circ").filter(|c| jv::truthy(Some(c))) {
        let c = as_v3(circ.get("c"));
        let n = as_v3(circ.get("n"));
        let r = jv::as_num(circ.get("r")).unwrap_or(f64::NAN);
        let v = sub3(pp, c);
        let d = dot3(v, n);
        let q = sub3(v, mul3(n, d));
        let l = js::hypot3(q[0], q[1], q[2]);
        if l < 1e-12 {
            return Value::Array(jv::arr(rec.get("at")).to_vec());
        }
        return jv::nums(&[c[0] + q[0] / l * r, c[1] + q[1] / l * r, c[2] + q[2] / l * r]);
    }
    let a = as_v3(rec.get("a"));
    let b = as_v3(rec.get("b"));
    let ab = sub3(b, a);
    let l2 = dot3(ab, ab);
    let u = if l2 < 1e-18 { 0.0 } else { js::max(0.0, js::min(1.0, dot3(sub3(pp, a), ab) / l2)) };
    jv::nums(&add3(a, mul3(ab, u)))
}

/// `sketchHolds(part, ref)`: a sketch note holds while its sketch step is there and, when it names an item, the item is
/// in the sketch.
pub fn sketch_holds(part: &Value, rf: &Value) -> bool {
    let feats = jv::arr(part.get("features"));
    let Some(f) = feats.iter().find(|g| {
        g.get("id").and_then(Value::as_str) == rf.get("feature").and_then(Value::as_str)
            && g.get("type").and_then(Value::as_str) == Some("sketch")
    }) else {
        return false;
    };
    let item = rf.get("item");
    if !jv::truthy(item) || item.and_then(Value::as_str) == Some("O") {
        return true;
    }
    let Some(sk) = f.get("sketch").filter(|s| jv::truthy(Some(s))) else { return true };
    let Some(so) = sk.as_object() else { return true };
    let Some(entities) = so.get("entities").filter(|e| e.is_array()) else { return true };
    let has_in = |list: &[Value]| list.iter().any(|e| js_eq(e.get("id"), item));
    if has_in(jv::arr(Some(entities))) {
        return true;
    }
    let texts = so.get("texts").filter(|t| jv::truthy(Some(t)));
    texts.is_some_and(|t| has_in(jv::arr(Some(t))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }
    fn merge(base: Value, extra: Value) -> Value {
        let mut m = base.as_object().unwrap().clone();
        if let Some(e) = extra.as_object() {
            for (k, v) in e {
                m.insert(k.clone(), v.clone());
            }
        }
        Value::Object(m)
    }
    fn note(extra: Value) -> Value {
        merge(
            json!({"id": "n1", "n": 1, "text": "hello", "on": {"kind": "face", "ref": {"name": "f1.side", "at": [0, 0, 0]}},
                "at": [1, 2, 3], "by": "me", "date": "2026-12-07"}),
            extra,
        )
    }

    #[test]
    fn notes_match_the_js_under_node() {
        // the hashes of `node tests/asm_notes_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let consts = jv::obj(vec![
            ("MAX_TEXT", jv::unum(MAX_TEXT)),
            ("MAX_NOTES", jv::unum(MAX_NOTES)),
            ("MAX_REPLIES", jv::unum(MAX_REPLIES)),
            ("KINDS", Value::Array(KINDS.iter().map(|s| (*s).into()).collect())),
        ]);
        check("consts", &consts, "de687b310537151f");
        let cr = |kind: &str, raw: Value| topo_refs::clean_ref(kind, Some(&raw));
        let clean_ref = Value::Array(vec![
            cr("face", json!({"name": "f1.side", "at": [1, 2, 3]})),
            cr("face", json!({"kind": "face", "name": "f1.side", "at": [1.12345678, 2, 3]})),
            cr("face", json!({"kind": "edge", "name": "f1.side", "at": [1, 2, 3]})),
            cr("face", json!({"name": "f1.side"})),
            cr("face", json!({"name": "bad name", "at": [1, 2, 3]})),
            cr("face", json!({"name": "f1.side", "at": [1, 2, 1e8]})),
            cr("edge", json!({"name": "a|b", "faces": ["b", "a"], "at": [0, 1, 2]})),
            cr("edge", json!({"kind": "edge", "name": "a|b", "faces": ["a", "b"], "at": [0, 1, 2]})),
            cr("edge", json!({"name": "a|c", "faces": ["a", "b"], "at": [0, 1, 2]})),
            cr("edge", json!({"name": "a", "faces": ["a"], "at": [0, 1, 2]})),
            cr("vertex", json!({"kind": "vertex", "name": "a|b|c", "at": [1, 2, 3]})),
            cr("vertex", json!({"name": "a|b", "at": [1, 2, 3]})),
            topo_refs::clean_ref("vertex", Some(&json!([]))),
            topo_refs::clean_ref("vertex", Some(&Value::Null)),
            topo_refs::clean_ref("bad", Some(&json!({"name": "a", "at": [1, 2, 3]}))),
            cr("face", json!({"name": "x".repeat(401), "at": [1, 2, 3]})),
            cr("face", json!({"name": "f1.end@~f2#3:l4", "at": [-0.0000001, 0, 0]})),
        ]);
        check("cleanRef", &clean_ref, "37b8b6e48a2c2972");

        let co = |v: Value| clean_on(Some(&v));
        let on = Value::Array(vec![
            clean_on(None),
            co(json!([])),
            co(json!("x")),
            co(json!({"kind": "bad", "ref": {"name": "a", "at": [1, 2, 3]}})),
            co(json!({"kind": "face"})),
            co(json!({"kind": "face", "ref": "x"})),
            co(json!({"kind": "face", "ref": []})),
            co(json!({"kind": "face", "ref": {"name": "f1.side", "at": [1, 2, 3]}, "inst": "i2"})),
            co(json!({"kind": "face", "ref": {"name": "f1.side", "at": [1, 2, 3]}, "inst": 5})),
            co(json!({"kind": "face", "ref": {"name": "f1.side", "at": [1, 2, 3]}, "inst": ""})),
            co(json!({"kind": "face", "ref": {"name": "f1.side", "at": [1, 2, 3]}, "inst": "x".repeat(50)})),
            co(json!({"kind": "edge", "ref": {"name": "a|b", "faces": ["b", "a"], "at": [1, 2, 3]}})),
            co(json!({"kind": "edge", "ref": {"name": "a|b", "faces": ["a", "b"], "at": [1, 2, 3]}, "inst": "i1"})),
            co(json!({"kind": "edge", "ref": {"name": "bad", "faces": ["a", "b"], "at": [1, 2, 3]}})),
            co(json!({"kind": "point", "ref": {"kind": "vertex", "name": "a|b", "at": [1, 2, 3]}})),
            co(json!({"kind": "point", "ref": {"name": "a|b", "at": [1, 2, 3]}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f12"}})),
            co(json!({"kind": "sketch", "ref": {"feature": "x1"}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f", "item": "e1"}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f12", "item": "e-1.a_b"}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f12", "item": "bad item"}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f12", "item": "x".repeat(41)}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f12"}, "inst": "i9"})),
        ]);
        check("on", &on, "dbabb43c6901ae1c");

        let cn = |raw: Option<&Value>| Value::Array(clean_notes(raw));
        let notes = Value::Array(vec![
            cn(None),
            cn(Some(&json!({}))),
            cn(Some(&json!([]))),
            cn(Some(&json!([
                note(json!({})),
                note(
                    json!({"id": "n2", "n": 2, "text": "a\u{1}b\u{b}c\td\ne", "done": 1, "lost": "x", "ai": true, "at": [1.23456789, -0.0000001, 3], "by": "m\u{0}e", "date": "bad"})
                )
            ]))),
            cn(Some(&json!([
                note(json!({"id": "bad id!", "n": 0})),
                note(json!({"id": "n1", "n": 1})),
                note(json!({"id": "x".repeat(25), "n": 1.5})),
                note(json!({"id": "n1", "n": 2}))
            ]))),
            cn(Some(&json!([
                note(json!({"id": null, "n": null})),
                note(json!({"id": "n2", "n": 2})),
                note(json!({"id": null, "n": null})),
                note(json!({"id": "n4", "n": 2})),
                note(json!({"id": "n4", "n": null}))
            ]))),
            cn(Some(&json!([
                note(json!({"on": null})),
                note(json!({"text": 5})),
                note(json!({"at": [1, 2]})),
                null,
                "x",
                note(json!({"on": {"kind": "sketch", "ref": {"feature": "f5", "item": "e2"}}, "inst": "i3"}))
            ]))),
            cn(Some(&json!([note(
                json!({"replies": [{"text": "r1", "by": "a", "date": "2026-12-07T14:03:00Z"}, {"text": "", "by": "b"}, {"text": 5}, null, {"text": "r\u{2}2", "date": "bad"}]})
            )]))),
            cn(Some(&json!([note(json!({"replies": (0..25).map(|i| json!({"text": format!("r{i}")})).collect::<Vec<_>>()}))]))),
            cn(Some(&json!([
                note(json!({"ai": 1, "id": "_a-b", "n": 7, "done": 0, "lost": 0})),
                note(json!({"id": "-", "n": 3, "text": ""}))
            ]))),
        ]);
        check("notes", &notes, "6876beb239332f24");
        let asm_notes = Value::Array(clean_asm_notes(Some(&json!([
            note(json!({})),
            note(json!({"id": "n2", "n": 2, "on": {"kind": "face", "ref": {"name": "f1.side", "at": [0, 0, 0]}, "inst": "i1"}})),
            note(json!({"id": "n3", "n": 3, "on": {"kind": "sketch", "ref": {"feature": "f2"}, "inst": ""}})),
            note(json!({"id": "n4", "n": 4, "on": {"kind": "sketch", "ref": {"feature": "f2"}, "inst": "i2"}}))
        ]))));
        check("asmNotes", &asm_notes, "2ccf42a360df1d6f");
        assert!(bad.is_empty(), "{bad:?}");
    }
    #[test]
    fn note_editing_matches_the_js_under_node() {
        // the hashes of `node tests/asm_notes_edit_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let on = || json!({"kind": "face", "ref": {"name": "f1.side", "at": [0, 0, 0]}});
        let note = |id: &str, n: i64, extra: Value| -> Value {
            merge(
                json!({"id": id, "n": n, "text": format!("T{n}"), "on": on(), "at": [n, 0, 0], "by": "me", "date": "2026-12-07", "done": false, "lost": false}),
                extra,
            )
        };
        let part = || -> Value {
            json!({"format": "partcraft-part", "notes": [
                note("n1", 1, json!({})), note("n2", 2, json!({"done": true})),
                note("n3", 3, json!({"lost": true, "replies": [{"text": "old", "by": "a", "date": "2026-12-07T14:03:00Z"}]}))
            ]})
        };
        let p = part();
        check(
            "byId",
            &Value::Array(vec![by_id(&p, &json!("n2")), by_id(&p, &json!(3)), by_id(&p, &json!("n9")), by_id(&json!({}), &json!("n1"))]),
            "d5741c530c1301dd",
        );

        let mut p = part();
        let a1 =
            add_note(&mut p, Some(&json!({"text": "  hi  ", "on": on(), "at": [1.23456789, 2, 3], "by": "m\u{1}e", "date": "2026-12-08"})));
        let mut p2 = p.clone();
        let a2 = add_note(
            &mut p2,
            Some(
                &json!({"text": "with ai", "on": {"kind": "edge", "ref": {"name": "a|b", "faces": ["a", "b"], "at": [0, 0, 0]}, "inst": "i1"}, "at": [0, 0, 0], "ai": true, "date": "2026-12-08"}),
            ),
        );
        let big = json!({"notes": (0..2000).map(|i| json!({"id": format!("n{}", i + 1), "n": i + 1})).collect::<Vec<_>>()});
        let mut big = big;
        let errs = Value::Array(vec![
            add_note(&mut p2, Some(&json!({"text": "   ", "on": on(), "at": [0, 0, 0]}))),
            add_note(&mut p2, Some(&json!({"text": "x", "on": null, "at": [0, 0, 0]}))),
            add_note(&mut p2, Some(&json!({"text": "x", "on": on(), "at": [0, 0] }))),
            add_note(&mut big, Some(&json!({"text": "x", "on": on(), "at": [0, 0, 0]}))),
        ]);
        let mut q =
            json!({"notes": [note("n1", 1, json!({})), note("n2", 2, json!({})), note("n3", 3, json!({})), note("n4", 4, json!({}))]});
        let ar = add_note(&mut q, Some(&json!({"text": "r", "on": on(), "at": [0, 0, 0], "date": "2026-12-08"})));
        check(
            "add",
            &jv::obj(vec![
                ("p", p.clone()),
                ("a1", a1),
                ("p2", p2.clone()),
                ("a2", a2),
                ("errs", errs),
                ("ren", jv::obj(vec![("a", ar), ("q", q.clone())])),
            ]),
            "dd7b2732fd4fbe6f",
        );

        let mut p = part();
        let _ = edit_note(&mut p, &json!("n1"), Some(&json!({"text": "  new  ", "done": 1, "ai": true})));
        let _ = edit_note(&mut p, &json!(2), Some(&json!({"text": "x", "done": 0})));
        let _e3 = edit_note(&mut p, &json!("n1"), Some(&json!({"ai": false})));
        let e_err1 = edit_note(&mut p, &json!("n1"), Some(&json!({"text": "   "})));
        let e_err2 = edit_note(&mut p, &json!("n9"), Some(&json!({"text": "x"})));
        let e_err3 = edit_note(&mut p, &json!("n1"), Some(&json!({"text": null})));
        let _ = edit_note(&mut p, &json!("n2"), Some(&json!({"done": null})));
        let _ = edit_note(&mut p, &json!("n2"), Some(&json!({"ai": 1})));
        let live = |p: &Value, id: &Value| by_id(p, id);
        // in the JS the returned notes are the live notes in p.notes (n2 shows the later ai tick in both errs entries)
        let errs = Value::Array(vec![e_err1, e_err2, e_err3, live(&p, &json!(2)), live(&p, &json!(2))]);
        check(
            "edit",
            &jv::obj(vec![
                ("p", p.clone()),
                ("e1", live(&p, &json!("n1"))),
                ("e2", live(&p, &json!(2))),
                ("e3", live(&p, &json!("n1"))),
                ("errs", errs),
            ]),
            "844b316d6406a811",
        );

        let mut p = part();
        let r1 = add_reply(&mut p, &json!("n1"), Some(&json!({"text": "  answer  ", "by": "b\u{1}", "date": "2026-12-08T10:20:30Z"})));
        let r2 = add_reply(&mut p, &json!("n3"), Some(&json!({"text": "second", "by": "c", "date": "2026-12-08T10:20:30.500Z"})));
        let errs = Value::Array(vec![
            add_reply(&mut p, &json!("n1"), Some(&json!({"text": "  "}))),
            add_reply(&mut p, &json!("n9"), Some(&json!({"text": "x"}))),
        ]);
        let mut many = json!({"notes": [note(
            "n1",
            1,
            json!({"replies": (0..20).map(|i| json!({"text": format!("r{i}")})).collect::<Vec<_>>()})
        )]});
        let full = add_reply(&mut many, &json!("n1"), Some(&json!({"text": "x"})));
        check(
            "reply",
            &jv::obj(vec![("p", p.clone()), ("r1", r1), ("r2", r2), ("errs", errs), ("full", full), ("many", many.clone())]),
            "a8907e8910241c0c",
        );

        let mut p = part();
        let ok1 = remove_note(&mut p, &json!("n2"));
        let ok2 = remove_note(&mut p, &json!("n9"));
        let mut p2 = json!({"notes": [note("n1", 1, json!({}))]});
        let ok3 = remove_note(&mut p2, &json!("n1"));
        let mut p3 = part();
        let ok4 = remove_note(&mut p3, &json!(3));
        check(
            "remove",
            &jv::obj(vec![
                ("p", p.clone()),
                ("ok1", ok1.into()),
                ("ok2", ok2.into()),
                ("p2", p2.clone()),
                ("ok3", ok3.into()),
                ("hasKey2", p2.get("notes").is_some().into()),
                ("p3", p3.clone()),
                ("ok4", ok4.into()),
            ]),
            "5e1c78cdf1864fa5",
        );

        let mut rp =
            json!({"notes": [note("n1", 5, json!({})), note("n2", 2, json!({})), note("n3", 8, json!({})), note("n4", 2, json!({}))]});
        let rn = renumber(&mut rp);
        let mut empty = json!({});
        let re = renumber(&mut empty);
        check("renumber", &jv::obj(vec![("n", jv::unum(rn)), ("p", rp.clone()), ("empty", jv::unum(re))]), "11a41ffe3f8838c1");

        let p = part();
        let extra = json!([{"done": true}, {"lost": true}, {"done": true, "lost": true}, {}]);
        let counts = Value::Array(vec![
            counts(&json!({}), None),
            counts(&p, None),
            counts(&p, Some(&extra)),
            Value::Array(vec![
                state_of(&note("a", 1, json!({}))).into(),
                state_of(&note("a", 1, json!({"done": true}))).into(),
                state_of(&note("a", 1, json!({"done": true, "lost": true}))).into(),
                state_of(&json!({"lost": 1})).into(),
            ]),
        ]);
        check("counts", &counts, "48eaedc4a60eb5b2");

        let fp = json!({"notes": [
            note("n1", 3, json!({"text": "Bolt hole", "by": "Ali", "partName": "Plate"})),
            note("n2", 1, json!({"text": "Check bolt", "by": "Me", "done": true, "partName": "Base"})),
            note("n3", 2, json!({"text": "Lost note", "by": "Z", "lost": true})),
            note("n4", 4, json!({"text": "other", "by": "B", "partName": "plate"}))
        ]});
        let extra =
            json!([note("e1", 9, json!({"text": "Bolt extra", "by": "X", "partName": "Plate"})), note("e2", 8, json!({"text": "nope"}))]);
        let fl = |opts: Option<Value>| Value::Array(filtered(&fp, opts.as_ref()));
        let filt = Value::Array(vec![
            fl(None),
            fl(Some(json!({"filter": "open"}))),
            fl(Some(json!({"filter": "done"}))),
            fl(Some(json!({"filter": "lost"}))),
            fl(Some(json!({"query": "BOLT"}))),
            fl(Some(json!({"query": "ali"}))),
            fl(Some(json!({"query": "plate"}))),
            fl(Some(json!({"query": "3"}))),
            fl(Some(json!({"query": "  bolt  ", "filter": "open"}))),
            fl(Some(json!({"filter": "all", "extra": extra}))),
            fl(Some(json!({"filter": "open", "query": "bolt", "extra": extra}))),
            fl(Some(json!({"filter": "bad"}))),
            fl(Some(json!({"filter": null}))),
            Value::Array(filtered(&json!({}), None)),
        ]);
        check("filtered", &filt, "6b72b3f651fdc5c3");
        assert!(bad.is_empty(), "{bad:?}");
    }
    #[test]
    fn note_follow_helpers_match_the_js_under_node() {
        // the hashes of `node tests/asm_notes_follow_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let near = Value::Array(vec![
            nearest_on("vertex", &json!({"at": [1, 2, 3]}), &json!([4, 5, 6])),
            nearest_on("face", &json!({"type": "plane", "at": [0, 0, 0], "n": [0, 0, 1]}), &json!([1, 2, 3])),
            nearest_on("face", &json!({"type": "plane", "at": [0, 0, 0], "n": [0, 0, 1]}), &json!([1, 2, -3])),
            nearest_on("face", &json!({"type": "cyl", "at": [5, 5, 5]}), &json!([1, 2, 3])),
            nearest_on("face", &json!({"type": "plane", "at": [0, 0, 0]}), &json!([1, 2, 3])),
            nearest_on("edge", &json!({"circ": {"c": [0, 0, 0], "n": [0, 0, 1], "r": 2}, "at": [2, 0, 0]}), &json!([3, 0, 0])),
            nearest_on("edge", &json!({"circ": {"c": [0, 0, 0], "n": [0, 0, 1], "r": 2}, "at": [2, 0, 0]}), &json!([0, 0, 5])),
            nearest_on("edge", &json!({"circ": {"c": [0, 0, 0], "n": [0, 0, 1], "r": 2}, "at": [2, 0, 0]}), &json!([3, 4, 7])),
            nearest_on("edge", &json!({"a": [0, 0, 0], "b": [10, 0, 0], "at": [5, 0, 0]}), &json!([5, 3, 0])),
            nearest_on("edge", &json!({"a": [0, 0, 0], "b": [10, 0, 0], "at": [5, 0, 0]}), &json!([-2, 1, 0])),
            nearest_on("edge", &json!({"a": [0, 0, 0], "b": [10, 0, 0], "at": [5, 0, 0]}), &json!([20, 1, 0])),
            nearest_on("edge", &json!({"a": [1, 1, 1], "b": [1, 1, 1], "at": [1, 1, 1]}), &json!([5, 5, 5])),
            nearest_on("face", &json!({"type": "plane", "at": [0, 0, 0], "n": [1, 0, 0]}), &json!([3, 4, 5])),
        ]);
        check("nearest", &near, "349d6cdb739ebe3c");
        let p = json!({"features": [
            {"id": "f1", "type": "sketch", "sketch": {"entities": [{"id": "e1"}, {"id": "e2"}], "texts": [{"id": "t1"}]}},
            {"id": "f2", "type": "extrude"},
            {"id": "f3", "type": "sketch", "sketch": {"entities": null, "texts": [{"id": "t2"}]}},
            {"id": "f4", "type": "sketch"},
            {"id": "f5", "type": "sketch", "sketch": {"entities": [{"id": "e1"}]}}
        ]});
        let r = |feature: &str, item: Option<Value>| -> Value {
            match item {
                Some(it) => json!({"feature": feature, "item": it}),
                None => json!({"feature": feature}),
            }
        };
        let holds = Value::Array(vec![
            sketch_holds(&p, &r("f1", None)).into(),
            sketch_holds(&p, &r("f1", Some(json!("O")))).into(),
            sketch_holds(&p, &r("f1", Some(json!("e1")))).into(),
            sketch_holds(&p, &r("f1", Some(json!("t1")))).into(),
            sketch_holds(&p, &r("f1", Some(json!("x")))).into(),
            sketch_holds(&p, &r("f2", None)).into(),
            sketch_holds(&p, &r("f9", None)).into(),
            sketch_holds(&p, &r("f3", Some(json!("x")))).into(),
            sketch_holds(&p, &r("f4", Some(json!("x")))).into(),
            sketch_holds(&p, &r("f5", Some(json!("e1")))).into(),
            sketch_holds(&p, &json!({"feature": "f1", "item": ""})).into(),
        ]);
        check("holds", &holds, "158c3c4cf0890a40");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
