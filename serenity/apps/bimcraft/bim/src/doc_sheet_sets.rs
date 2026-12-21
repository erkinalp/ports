//! sheet-sets.js (MW.301) — named sets of sheets, what a publish writes, and the receipt kept of it: cleaning sets and
//! receipts, adding/renaming/duplicating/ordering/ticking sets, file-name patterns, unique names, the FNV-1a byte
//! print, receipts per issue, publish advice, and the project's `CadCraft_SheetSets` pset (`Sets` and `Receipts` JSON
//! lists). No DOM (the JavaScript 0.14.0 `app/sheet-sets.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::{HashMap, HashSet};

use cc_io_ifc::model::Id;
use serde_json::{Map, Value as J};

use crate::api::R;
use crate::draw::writer::{W, key_err, row};
use crate::js::{self, num_str, str_num};
use crate::wapi::P;

pub const SETS_PSET: &str = "CadCraft_SheetSets";
pub const OUTS: [&str; 3] = ["pdf-one", "pdf-each", "cad-each"];
pub const DEFAULT_NAMING: &str = "{number} - {title} - {revision}";
pub const ALL_ID: &str = "all";
pub const LIMIT_SETS: usize = 100;
pub const LIMIT_SHEETS_PER_SET: usize = 2000;
pub const LIMIT_RECEIPTS: usize = 200;
pub const LIMIT_FILES: usize = 2000;
pub const LIMIT_NAME: usize = 80;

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
/// `String(v ?? '')`: null/missing is empty.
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
fn str_n(v: Option<&J>, n: usize) -> String {
    sval(v).chars().take(n).collect()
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

/// The built-in "All sheets" set.
pub fn all_sheets() -> J {
    jobj(vec![("id", jstr(ALL_ID)), ("name", jstr("")), ("sheets", J::Null), ("out", jstr("pdf-one")), ("builtIn", J::Bool(true))])
}

/// `sheetKey(s)`: the sheet's id, else `n:<number>`.
pub fn sheet_key(s: Option<&J>) -> String {
    if let Some(J::Object(_)) = s {
        let id = s.and_then(|x| x.get("id"));
        if truthy(id) {
            return sval(id);
        }
        return format!("n:{}", sval(s.and_then(|x| x.get("number"))));
    }
    "n:".to_string()
}

/// `cleanSet(s)`: a clean set or None (no id).
pub fn clean_set(s: &J) -> Option<J> {
    let o = s.as_object()?;
    if !truthy(o.get("id")) {
        return None;
    }
    let id = str_n(o.get("id"), 40);
    let name_raw = str_n(o.get("name"), LIMIT_NAME).trim().to_string();
    let mut sheets: Vec<J> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    if let Some(arr) = o.get("sheets").and_then(J::as_array) {
        for x in arr {
            let k = str_n(Some(x), 64);
            if k.is_empty() {
                continue;
            }
            if seen.insert(k.clone()) && sheets.len() < LIMIT_SHEETS_PER_SET {
                sheets.push(jstr(&k));
            }
        }
    }
    let out_raw = sval(o.get("out"));
    let out = if OUTS.contains(&out_raw.as_str()) { out_raw } else { "pdf-one".to_string() };
    let mut m = Map::new();
    m.insert("id".into(), jstr(&id));
    m.insert("name".into(), jstr(if name_raw.is_empty() { "Set" } else { &name_raw }));
    m.insert("sheets".into(), J::Array(sheets));
    m.insert("out".into(), jstr(&out));
    if truthy(o.get("cad")) {
        m.insert("cad".into(), jstr(&str_n(o.get("cad"), 20)));
    }
    if truthy(o.get("naming")) {
        m.insert("naming".into(), jstr(&str_n(o.get("naming"), 120)));
    }
    Some(J::Object(m))
}

/// `cleanSets(list)`: clean sets, at most 100.
pub fn clean_sets(list: &J) -> Vec<J> {
    let Some(arr) = list.as_array() else { return Vec::new() };
    arr.iter().filter_map(clean_set).take(LIMIT_SETS).collect()
}

/// `nextSetId(sets)`: the first free `set-<n>`.
pub fn next_set_id(sets: &[J]) -> String {
    let mut n = 1usize;
    loop {
        let id = format!("set-{n}");
        if !sets.iter().any(|x| sval(x.get("id")) == id) {
            return id;
        }
        n += 1;
    }
}

/// `addSet(sets, name, sheets, out)` → `{ sets, id }`.
pub fn add_set(sets: &[J], name: &str, sheets: &[String], out: &str) -> J {
    let id = next_set_id(sets);
    let clean = clean_set(&jobj(vec![
        ("id", jstr(&id)),
        ("name", jstr(name)),
        ("sheets", J::Array(sheets.iter().map(|s| jstr(s)).collect())),
        ("out", jstr(out)),
    ]))
    .unwrap_or(J::Null);
    let mut all: Vec<J> = sets.to_vec();
    all.push(clean);
    jobj(vec![("sets", J::Array(all)), ("id", jstr(&id))])
}

fn merge_objects(base: &J, patch: &J) -> J {
    let mut m = match base {
        J::Object(o) => o.clone(),
        _ => Map::new(),
    };
    if let Some(p) = patch.as_object() {
        for (k, v) in p {
            m.insert(k.clone(), v.clone());
        }
    }
    J::Object(m)
}

fn change_set(sets: &[J], id: &str, patch_for: impl Fn(&J) -> J) -> Vec<J> {
    sets.iter()
        .map(|s| {
            if sval(s.get("id")) == id {
                let patched = merge_objects(s, &patch_for(s));
                clean_set(&patched).unwrap_or_else(|| s.clone())
            } else {
                s.clone()
            }
        })
        .collect()
}

/// `renameSet(sets, id, name)`.
pub fn rename_set(sets: &[J], id: &str, name: &str) -> Vec<J> {
    change_set(sets, id, |_| {
        let t = name.trim();
        jobj(vec![("name", jstr(if t.is_empty() { "Set" } else { t }))])
    })
}

/// `changeSet(sets, id, ch)`.
pub fn change_set_fields(sets: &[J], id: &str, ch: &J) -> Vec<J> {
    change_set(sets, id, |_| ch.clone())
}

/// `duplicateSet(sets, id, copyWord)` → `{ sets, id }` (id null when unknown).
pub fn duplicate_set(sets: &[J], id: &str, copy_word: &str) -> J {
    let Some(s) = sets.iter().find(|x| sval(x.get("id")) == id) else {
        return jobj(vec![("sets", J::Array(sets.to_vec())), ("id", J::Null)]);
    };
    let new_id = next_set_id(sets);
    let name = str_n(Some(&jstr(&format!("{} ({copy_word})", sval(s.get("name"))))), LIMIT_NAME);
    let sheets = s.get("sheets").cloned().unwrap_or_else(|| J::Array(vec![]));
    let c = merge_objects(s, &jobj(vec![("id", jstr(&new_id)), ("name", jstr(&name)), ("sheets", sheets)]));
    let mut all: Vec<J> = sets.to_vec();
    all.push(c);
    jobj(vec![("sets", J::Array(all)), ("id", jstr(&new_id))])
}

/// `deleteSet(sets, id)`.
pub fn delete_set(sets: &[J], id: &str) -> Vec<J> {
    sets.iter().filter(|s| sval(s.get("id")) != id).cloned().collect()
}

fn sheets_vec(s: &J) -> Vec<String> {
    s.get("sheets").and_then(J::as_array).map(|a| a.iter().map(|x| sval(Some(x))).collect()).unwrap_or_default()
}

/// `orderSet(sets, id, order)`: the set's sheets in a new order; unknown keys dropped, omitted keys go last.
pub fn order_set(sets: &[J], id: &str, order: &[String]) -> Vec<J> {
    change_set(sets, id, |s| {
        let have: HashSet<String> = sheets_vec(s).into_iter().collect();
        let mut first: Vec<String> = Vec::new();
        for k in order {
            if have.contains(k) && !first.contains(k) {
                first.push(k.clone());
            }
        }
        let rest: Vec<String> = sheets_vec(s).into_iter().filter(|k| !first.contains(k)).collect();
        let all: Vec<J> = first.iter().chain(rest.iter()).map(|k| jstr(k)).collect();
        jobj(vec![("sheets", J::Array(all))])
    })
}

/// `tickSheet(sets, id, key, on)`.
pub fn tick_sheet(sets: &[J], id: &str, key: &str, on: bool) -> Vec<J> {
    change_set(sets, id, |s| {
        let cur = sheets_vec(s);
        let next: Vec<String> = if on {
            if cur.iter().any(|k| k == key) {
                cur
            } else {
                let mut c = cur;
                c.push(key.to_string());
                c
            }
        } else {
            cur.into_iter().filter(|k| k != key).collect()
        };
        jobj(vec![("sheets", J::Array(next.iter().map(|k| jstr(k)).collect()))])
    })
}

/// `dropGoneSheets(sets, keys)`: a sheet deleted from the project drops out of every set.
pub fn drop_gone_sheets(sets: &[J], keys: &[String]) -> Vec<J> {
    let have: HashSet<&str> = keys.iter().map(String::as_str).collect();
    sets.iter()
        .map(|s| {
            let kept: Vec<J> = sheets_vec(s).into_iter().filter(|k| have.contains(k.as_str())).map(|k| jstr(&k)).collect();
            merge_objects(s, &jobj(vec![("sheets", J::Array(kept))]))
        })
        .collect()
}

/// `sheetsOf(set, sheets)`: the sheets a set publishes, in the set's order (All sheets: all, in the order given).
pub fn sheets_of(set: Option<&J>, sheets: &[J]) -> Vec<J> {
    let Some(set) = set else { return sheets.to_vec() };
    let Some(keys) = set.get("sheets").and_then(J::as_array) else { return sheets.to_vec() };
    let mut by: HashMap<String, J> = HashMap::new();
    for s in sheets {
        by.insert(sheet_key(Some(s)), s.clone());
    }
    keys.iter().filter_map(|k| by.get(&sval(Some(k))).cloned()).collect()
}

// ------------------------------------------------------------------------------------------- names
fn is_js_space(c: char) -> bool {
    c.is_whitespace()
}
fn bad_name_char(c: char) -> bool {
    let u = c as u32;
    matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || u <= 0x1f
}

/// `cleanName(s)`: a name clean for file systems.
pub fn clean_name(s: &str) -> String {
    // 1. runs of path marks and control marks → '-'
    let mut t1 = String::new();
    let mut in_bad = false;
    for c in s.chars() {
        if bad_name_char(c) {
            if !in_bad {
                t1.push('-');
                in_bad = true;
            }
        } else {
            in_bad = false;
            t1.push(c);
        }
    }
    // 2. whitespace runs → ' '
    let mut t2 = String::new();
    let mut in_ws = false;
    for c in t1.chars() {
        if is_js_space(c) {
            if !in_ws {
                t2.push(' ');
                in_ws = true;
            }
        } else {
            in_ws = false;
            t2.push(c);
        }
    }
    // 3. runs of '-' → '-'
    let mut t3 = String::new();
    let mut in_dash = false;
    for c in t2.chars() {
        if c == '-' {
            if !in_dash {
                t3.push('-');
                in_dash = true;
            }
        } else {
            in_dash = false;
            t3.push(c);
        }
    }
    // 4. leading [\s.]+ and trailing [\s.-]+ out
    let cs: Vec<char> = t3.chars().collect();
    let mut a = 0usize;
    while a < cs.len() && (is_js_space(cs[a]) || cs[a] == '.') {
        a += 1;
    }
    let mut b = cs.len();
    while b > a && (is_js_space(cs[b - 1]) || cs[b - 1] == '.' || cs[b - 1] == '-') {
        b -= 1;
    }
    let cut: String = cs[a..b].iter().take(120).collect();
    // 5. trailing [\s.]+ out again; empty → 'sheet'
    let c2: Vec<char> = cut.chars().collect();
    let mut e = c2.len();
    while e > 0 && (is_js_space(c2[e - 1]) || c2[e - 1] == '.') {
        e -= 1;
    }
    let out: String = c2[..e].iter().collect();
    if out.is_empty() { "sheet".to_string() } else { out }
}

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn field_val(f: &J, k: &str) -> Option<String> {
    match k {
        "number" | "title" | "revision" | "set" | "date" => Some(sval(f.get(k))),
        _ => None,
    }
}

fn blank(s: &str) -> bool {
    s.trim().is_empty()
}

/// `fileName(pattern, fields)`: the pattern's fields filled, cleaned for file systems (no extension).
pub fn file_name(pattern: &str, f: &J) -> String {
    let mut p: String = if pattern.is_empty() { DEFAULT_NAMING.to_string() } else { pattern.to_string() };
    // pass 1: /\s*-\s*\{(\w+)\}/g — drop " - {field}" when the field is known and blank
    {
        let cs: Vec<char> = p.chars().collect();
        let mut out = String::new();
        let mut i = 0usize;
        while i < cs.len() {
            // try to match at i
            let mut j = i;
            while j < cs.len() && is_js_space(cs[j]) {
                j += 1;
            }
            if j < cs.len() && cs[j] == '-' {
                j += 1;
                while j < cs.len() && is_js_space(cs[j]) {
                    j += 1;
                }
                if j < cs.len() && cs[j] == '{' {
                    let ws = j + 1;
                    let mut k = ws;
                    while k < cs.len() && word_char(cs[k]) {
                        k += 1;
                    }
                    if k > ws && k < cs.len() && cs[k] == '}' {
                        let key: String = cs[ws..k].iter().collect();
                        let end = k + 1;
                        let is_blank = field_val(f, &key).map(|v| blank(&v)).unwrap_or(false);
                        if is_blank {
                            i = end;
                            continue;
                        }
                        out.extend(cs[i..end].iter());
                        i = end;
                        continue;
                    }
                }
            }
            out.push(cs[i]);
            i += 1;
        }
        p = out;
    }
    // pass 2: /\{(\w+)\}\s*-\s*$/ — drop a trailing "{field} - " when the field is known and blank
    {
        let cs: Vec<char> = p.chars().collect();
        let mut start: Option<usize> = None;
        for i in 0..cs.len() {
            if cs[i] != '{' {
                continue;
            }
            let ws = i + 1;
            let mut k = ws;
            while k < cs.len() && word_char(cs[k]) {
                k += 1;
            }
            if k == ws || k >= cs.len() || cs[k] != '}' {
                continue;
            }
            let mut j = k + 1;
            while j < cs.len() && is_js_space(cs[j]) {
                j += 1;
            }
            if j < cs.len() && cs[j] == '-' {
                j += 1;
                while j < cs.len() && is_js_space(cs[j]) {
                    j += 1;
                }
                if j == cs.len() {
                    let key: String = cs[ws..k].iter().collect();
                    if field_val(f, &key).map(|v| blank(&v)).unwrap_or(false) {
                        start = Some(i);
                    }
                    break;
                }
            }
        }
        if let Some(s) = start {
            p = cs[..s].iter().collect();
        }
    }
    // pass 3: /\{(\w+)\}/g — known fields replaced (null/missing as '')
    {
        let cs: Vec<char> = p.chars().collect();
        let mut out = String::new();
        let mut i = 0usize;
        while i < cs.len() {
            if cs[i] == '{' {
                let ws = i + 1;
                let mut k = ws;
                while k < cs.len() && word_char(cs[k]) {
                    k += 1;
                }
                if k > ws && k < cs.len() && cs[k] == '}' {
                    let key: String = cs[ws..k].iter().collect();
                    if let Some(v) = field_val(f, &key) {
                        out.push_str(&v);
                        i = k + 1;
                        continue;
                    }
                }
            }
            out.push(cs[i]);
            i += 1;
        }
        p = out;
    }
    clean_name(&p)
}

/// `uniqueNames(names)`: "x", "x (2)", "x (3)" — compared without regard to case.
pub fn unique_names(names: &[String]) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let k = n.to_lowercase();
        let c = seen.get(&k).copied().unwrap_or(0) + 1;
        seen.insert(k, c);
        if c == 1 {
            out.push(n.clone());
        } else if let Some(dot) = n.rfind('.') {
            out.push(format!("{} ({c}){}", &n[..dot], &n[dot..]));
        } else {
            out.push(format!("{n} ({c})"));
        }
    }
    out
}

// ------------------------------------------------------------------------------------------- receipts
/// `bytePrint(bytes)`: FNV-1a 32 bit in base 36.
pub fn byte_print(bytes: &[u8]) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in bytes {
        h ^= u32::from(*b);
        h = h.wrapping_mul(0x0100_0193);
    }
    let mut n = h;
    if n == 0 {
        return "0".to_string();
    }
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut tmp: Vec<char> = Vec::new();
    while n > 0 {
        tmp.push(digits[(n % 36) as usize] as char);
        n /= 36;
    }
    tmp.iter().rev().collect()
}

fn round_nonneg(v: Option<&J>) -> f64 {
    let n = js_number(v);
    let x = if !n.is_finite() || n == 0.0 { 0.0 } else { js::round(n) };
    x.max(0.0)
}

/// `makeReceipt(...)`: a publish receipt with its files (hundredths of pages/bytes rounded, `of` sheets kept).
pub fn make_receipt(spec: &J) -> J {
    let files: Vec<J> = spec
        .get("files")
        .and_then(J::as_array)
        .map(|a| {
            a.iter()
                .take(LIMIT_FILES)
                .map(|f| {
                    let mut m = Map::new();
                    m.insert("name".into(), jstr(&str_n(f.get("name"), 200)));
                    m.insert("sheet".into(), jstr(&str_n(f.get("sheet"), 64)));
                    m.insert("revision".into(), jstr(&str_n(f.get("revision"), 20)));
                    m.insert("pages".into(), jnum(round_nonneg(f.get("pages"))));
                    m.insert("bytes".into(), jnum(round_nonneg(f.get("bytes"))));
                    m.insert("print".into(), jstr(&str_n(f.get("print"), 20)));
                    if let Some(of) = f.get("of").and_then(J::as_array) {
                        if !of.is_empty() {
                            let list: Vec<J> = of
                                .iter()
                                .take(LIMIT_SHEETS_PER_SET)
                                .map(|x| {
                                    jobj(vec![
                                        ("sheet", jstr(&str_n(x.get("sheet"), 64))),
                                        ("revision", jstr(&str_n(x.get("revision"), 20))),
                                    ])
                                })
                                .collect();
                            m.insert("of".into(), J::Array(list));
                        }
                    }
                    J::Object(m)
                })
                .collect()
        })
        .unwrap_or_default();
    let out_raw = sval(spec.get("out"));
    let out = if OUTS.contains(&out_raw.as_str()) { out_raw } else { "pdf-one".to_string() };
    jobj(vec![
        ("id", jstr(&str_n(spec.get("id"), 40))),
        ("set", jstr(&str_n(spec.get("set"), LIMIT_NAME))),
        ("when", jstr(&str_n(spec.get("when"), 30))),
        ("by", jstr(&str_n(spec.get("by"), 80))),
        ("out", jstr(&out)),
        ("files", J::Array(files)),
    ])
}

/// `cleanReceipts(list)`: receipts with an id, cleaned, at most 200.
pub fn clean_receipts(list: &J) -> Vec<J> {
    let Some(arr) = list.as_array() else { return Vec::new() };
    arr.iter().filter(|r| truthy(r.get("id"))).map(make_receipt).take(LIMIT_RECEIPTS).collect()
}

/// `addReceipt(list, r)`: newest first, replacing the same id, at most 200.
pub fn add_receipt(list: &[J], r: &J) -> Vec<J> {
    let rid = sval(r.get("id"));
    let mut out: Vec<J> = vec![r.clone()];
    for x in list {
        if sval(x.get("id")) != rid {
            out.push(x.clone());
        }
    }
    out.truncate(LIMIT_RECEIPTS);
    out
}

/// `removeReceipt(list, id)`.
pub fn remove_receipt(list: &[J], id: &str) -> Vec<J> {
    list.iter().filter(|r| sval(r.get("id")) != id).cloned().collect()
}

/// `nextReceiptId(list)`: `rc-<n>` one past the highest.
pub fn next_receipt_id(list: &[J]) -> String {
    let mut max = 0usize;
    for r in list {
        let id = sval(r.get("id"));
        if let Some(rest) = id.strip_prefix("rc-") {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(n) = rest.parse::<usize>() {
                    max = max.max(n);
                }
            }
        }
    }
    format!("rc-{}", max + 1)
}

/// `pagesOf(r)`: the receipt's pages summed.
pub fn pages_of(r: &J) -> f64 {
    r.get("files").and_then(J::as_array).map(|a| a.iter().map(|f| js_number(f.get("pages"))).sum()).unwrap_or(0.0)
}

/// `receiptSheets(r)`: the sheets a receipt covers, each with its revision (`of` when the file holds several).
pub fn receipt_sheets(r: &J) -> Vec<J> {
    let mut out: Vec<J> = Vec::new();
    if let Some(files) = r.get("files").and_then(J::as_array) {
        for f in files {
            if let Some(of) = f.get("of").and_then(J::as_array) {
                if !of.is_empty() {
                    out.extend(of.iter().cloned());
                    continue;
                }
            }
            out.push(jobj(vec![("sheet", jstr(&sval(f.get("sheet")))), ("revision", jstr(&sval(f.get("revision"))))]));
        }
    }
    out
}

/// `receiptsForIssue(receipts, issue)`: receipts covering the issue's sheets at its revisions (or with no revision yet).
pub fn receipts_for_issue(receipts: &[J], issue: &J) -> Vec<J> {
    let mut want: Vec<(String, String)> = Vec::new();
    let mut want_map: HashMap<String, String> = HashMap::new();
    if let Some(sheets) = issue.get("sheets").and_then(J::as_array) {
        for s in sheets {
            let id = sval(s.get("id"));
            let rev = {
                let a = s.get("rev");
                let b = s.get("revision");
                if truthy(a) {
                    sval(a)
                } else if truthy(b) {
                    sval(b)
                } else {
                    String::new()
                }
            };
            if !want_map.contains_key(&id) {
                want.push((id.clone(), rev.clone()));
            }
            want_map.insert(id, rev);
        }
    }
    if want.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<J> = Vec::new();
    for r in receipts {
        let have = receipt_sheets(r);
        let ids: HashSet<String> = have.iter().map(|x| sval(x.get("sheet"))).collect();
        let all_ids = want.iter().all(|(k, _)| ids.contains(k));
        let revs_ok = have.iter().all(|x| {
            let rev = sval(x.get("revision"));
            if rev.is_empty() {
                return true;
            }
            want_map.get(&sval(x.get("sheet"))).is_some_and(|w| *w == rev)
        });
        if ids.len() == want.len() && all_ids && revs_ok {
            out.push(r.clone());
        }
    }
    out
}

/// `fileNames(sheets, { pattern, set, date, ext })`: filled, cleaned, unique names with the extension.
pub fn file_names(sheets: &[J], pattern: &str, set: &str, date: &str, ext: &str) -> Vec<String> {
    let names: Vec<String> = sheets
        .iter()
        .map(|s| {
            let revision = {
                let r = s.get("revision");
                if truthy(r) { sval(r) } else { String::new() }
            };
            let f = jobj(vec![
                ("number", s.get("number").cloned().unwrap_or(J::Null)),
                ("title", s.get("title").cloned().unwrap_or(J::Null)),
                ("revision", jstr(&revision)),
                ("set", jstr(set)),
                ("date", jstr(date)),
            ]);
            format!("{}.{ext}", file_name(pattern, &f))
        })
        .collect();
    unique_names(&names)
}

/// What is not ready on a set's sheets: empty sheet, gone view, no revision when the set has issued sheets.
pub fn advice(sheets: &[J], issued: bool, gone: Option<&dyn Fn(&J, &J) -> bool>, empty: Option<&dyn Fn(&J) -> bool>) -> Vec<J> {
    let mut out: Vec<J> = Vec::new();
    for s in sheets {
        if empty.is_some_and(|f| f(s)) {
            out.push(jobj(vec![("kind", jstr("empty")), ("sheet", jstr(&sheet_key(Some(s))))]));
        }
        let missing = s.get("missing").and_then(J::as_array).map(Vec::len).unwrap_or(0);
        if missing > 0 {
            out.push(jobj(vec![("kind", jstr("gone")), ("sheet", jstr(&sheet_key(Some(s))))]));
        } else if let Some(views) = s.get("views").and_then(J::as_array) {
            for v in views {
                if gone.is_some_and(|f| f(v, s)) {
                    let mut m = Map::new();
                    m.insert("kind".into(), jstr("gone"));
                    m.insert("sheet".into(), jstr(&sheet_key(Some(s))));
                    m.insert("view".into(), v.get("ref").cloned().unwrap_or(J::Null));
                    out.push(J::Object(m));
                    break;
                }
            }
        }
    }
    if issued {
        for s in sheets {
            let rev = {
                let a = s.get("revision");
                let b = s.get("fields").and_then(|f| f.get("revision"));
                if truthy(a) {
                    sval(a)
                } else if truthy(b) {
                    sval(b)
                } else {
                    String::new()
                }
            };
            if rev.trim().is_empty() {
                out.push(jobj(vec![("kind", jstr("norev")), ("sheet", jstr(&sheet_key(Some(s))))]));
            }
        }
    }
    out
}

// ------------------------------------------------------------------------------------------- the project
fn project_id(w: &W<'_>) -> Option<Id> {
    w.api.ids("IFCPROJECT", false).into_iter().next()
}

fn json_list(v: Option<&P>) -> J {
    let text = match v {
        Some(p) if p.truthy() => p.string(),
        _ => "null".to_string(),
    };
    match serde_json::from_str::<J>(&text) {
        Ok(x) if x.is_array() => x,
        _ => J::Array(vec![]),
    }
}

/// `readSets(w)`: the project's `CadCraft_SheetSets.Sets` list, cleaned (none without the set).
pub fn read_sets(w: &mut W<'_>) -> R<Vec<J>> {
    let Some(pj) = project_id(w) else { return Ok(Vec::new()) };
    let ps = w.read_pset(pj, SETS_PSET)?;
    Ok(clean_sets(&json_list(ps.as_ref().and_then(|m| m.get("Sets")))))
}

/// `readReceipts(w)`: the project's `CadCraft_SheetSets.Receipts` list, cleaned.
pub fn read_receipts(w: &mut W<'_>) -> R<Vec<J>> {
    let Some(pj) = project_id(w) else { return Ok(Vec::new()) };
    let ps = w.read_pset(pj, SETS_PSET)?;
    Ok(clean_receipts(&json_list(ps.as_ref().and_then(|m| m.get("Receipts")))))
}

/// `saveSetsOp(sets)`: the cleaned sets into the project's pset (one undo step in the writer's transaction).
pub fn save_sets(w: &mut W<'_>, sets: &J) -> R<Id> {
    let Some(pj) = project_id(w) else { return Err(key_err("model.err.noproject")) };
    let txt = serde_json::to_string(&J::Array(clean_sets(sets))).unwrap_or_else(|_| "[]".to_string());
    w.upsert_pset(pj, SETS_PSET, &[row("Sets", "IFCTEXT", P::s(&txt))])?;
    Ok(pj)
}

/// `saveReceiptsOp(list)`: the cleaned receipts into the project's pset.
pub fn save_receipts(w: &mut W<'_>, list: &J) -> R<Id> {
    let Some(pj) = project_id(w) else { return Err(key_err("model.err.noproject")) };
    let txt = serde_json::to_string(&J::Array(clean_receipts(list))).unwrap_or_else(|_| "[]".to_string());
    w.upsert_pset(pj, SETS_PSET, &[row("Receipts", "IFCTEXT", P::s(&txt))])?;
    Ok(pj)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }

    #[test]
    fn sheet_sets_pure_functions_match_the_js_oracle() {
        let o = j(include_str!("doc_sheet_sets_oracle.json"));
        assert_eq!(
            json!({
                "pset": SETS_PSET,
                "outs": OUTS,
                "naming": DEFAULT_NAMING,
                "allId": ALL_ID,
                "all": all_sheets(),
                "limits": {"sets": LIMIT_SETS, "sheetsPerSet": LIMIT_SHEETS_PER_SET, "receipts": LIMIT_RECEIPTS, "files": LIMIT_FILES, "name": LIMIT_NAME}
            }),
            o["consts"]
        );
        assert_eq!(
            json!([
                sheet_key(Some(&json!({"id": "sheet-3", "number": "A1"}))),
                sheet_key(Some(&json!({"number": "A1"}))),
                sheet_key(Some(&json!({}))),
                sheet_key(None)
            ]),
            o["sheetKey"]
        );
        let cs = |v: J| -> J { clean_set(&v).unwrap_or(J::Null) };
        assert_eq!(
            json!([
                cs(J::Null),
                cs(json!({})),
                cs(json!({"id": "set-1", "name": "  Drawings  ", "sheets": ["a", "a", "", "b"], "out": "evil"})),
                cs(json!({"id": "x".repeat(50), "name": "N", "sheets": "no", "out": "cad-each", "cad": "dwg", "naming": "{title}"}))
            ]),
            o["cleanSet"]
        );
        let sets_in = json!([{"id": "a", "name": "A"}, {"id": ""}, {"id": "b", "name": "B", "out": "pdf-each"}]);
        assert_eq!(J::Array(clean_sets(&sets_in)), o["cleanSets"]);
        let base = clean_sets(&json!([{"id": "set-1", "name": "First", "sheets": ["s1", "s2"], "out": "pdf-one"}]));
        assert_eq!(jstr(&next_set_id(&base)), o["nextId"]);
        assert_eq!(add_set(&base, "Second", &["s2".to_string()], "pdf-each"), o["addSet"]);
        assert_eq!(add_set(&[], "", &[], "pdf-one"), o["addDefault"]);
        assert_eq!(
            json!([
                J::Array(rename_set(&base, "set-1", "  My Set ")),
                J::Array(rename_set(&base, "set-1", "  ")),
                J::Array(rename_set(&base, "zz", "x"))
            ]),
            o["rename"]
        );
        assert_eq!(J::Array(change_set_fields(&base, "set-1", &json!({"out": "cad-each", "cad": "dwg"}))), o["change"]);
        assert_eq!(
            json!([duplicate_set(&base, "set-1", "copy"), duplicate_set(&base, "set-1", "副本"), duplicate_set(&base, "zz", "copy")]),
            o["dup"]
        );
        assert_eq!(J::Array(delete_set(&base, "set-1")), o["del"]);
        let ord_sets = clean_sets(&json!([{"id": "set-1", "name": "F", "sheets": ["a", "b", "c"], "out": "pdf-one"}]));
        assert_eq!(J::Array(order_set(&ord_sets, "set-1", &["c".to_string(), "x".to_string(), "a".to_string()])), o["order"]);
        assert_eq!(
            json!([
                J::Array(tick_sheet(&base, "set-1", "s3", true)),
                J::Array(tick_sheet(&base, "set-1", "s2", true)),
                J::Array(tick_sheet(&base, "set-1", "s1", false))
            ]),
            o["tick"]
        );
        assert_eq!(J::Array(drop_gone_sheets(&base, &["s2".to_string(), "s9".to_string()])), o["dropGone"]);
        let sheets = json!([{"id": "sheet-1", "number": "A-101", "title": "Plan", "revision": "A"}, {"number": "A-102", "title": "Elevation", "revision": ""}, {"id": "sheet-3", "number": "A-103", "title": "Section"}]);
        let sa = sheets.as_array().cloned().unwrap_or_default();
        let keys_of = |v: Vec<J>| -> J { J::Array(v.iter().map(|s| jstr(&sheet_key(Some(s)))).collect()) };
        let so = json!([
            keys_of(sheets_of(Some(&json!({"sheets": null})), &sa)),
            keys_of(sheets_of(Some(&json!({"sheets": ["n:A-102", "sheet-3", "gone"]})), &sa)),
            keys_of(sheets_of(None, &sa))
        ]);
        assert_eq!(so, o["sheetsOf"]);
        assert_eq!(
            json!([
                clean_name("A/B:C*D?E\"F<G>H|I"),
                clean_name("  ..Name..  "),
                clean_name("a\u{1}b\tc"),
                clean_name(""),
                clean_name(&"x".repeat(150)),
                clean_name("a---b   c")
            ]),
            o["cleanName"]
        );
        let fn_of = |pat: &str, f: J| jstr(&file_name(pat, &f));
        assert_eq!(
            json!([
                fn_of("{number} - {title} - {revision}", json!({"number": "A-101", "title": "Plan", "revision": "A"})),
                fn_of("{number} - {title} - {revision}", json!({"number": "A-101", "title": "Plan", "revision": ""})),
                fn_of("{number} - {title} - {set}", json!({"number": "A-101", "title": "", "set": "Issue"})),
                fn_of("{number}-{date}", json!({"number": "A-101", "date": "2026-12-20"})),
                fn_of("", json!({"number": "A-101", "title": "Plan", "revision": "B"})),
                fn_of("fixed", json!({})),
                fn_of("{unknown} - {number}", json!({"number": "5"}))
            ]),
            o["fileName"]
        );
        assert_eq!(
            json!([
                J::Array(unique_names(&["a", "A", "a", "a.pdf", "a.PDF", "b"].map(String::from)).into_iter().map(J::String).collect()),
                J::Array(unique_names(&[]).into_iter().map(J::String).collect())
            ]),
            o["uniqueNames"]
        );
        assert_eq!(
            json!([
                jstr(&byte_print(&[0, 1, 2, 255])),
                jstr(&byte_print(&[])),
                jstr(&byte_print(&(0..40).map(|i| i as u8).collect::<Vec<_>>()))
            ]),
            o["bytePrint"]
        );

        let files = json!([
            {"name": "A-101 - Plan - A.pdf", "sheet": "sheet-1", "revision": "A", "pages": 1, "bytes": 1200, "print": "p1"},
            {"name": "all.pdf", "sheet": "", "revision": "", "pages": 2, "bytes": 3400, "print": "p2", "of": [{"sheet": "sheet-1", "revision": "A"}, {"sheet": "n:A-102", "revision": ""}]}
        ]);
        let r1 =
            make_receipt(&json!({"id": "rc-1", "set": "First", "when": "2026-12-20T10:00:00Z", "by": "me", "out": "evil", "files": files}));
        assert_eq!(r1, o["receipt"]);
        let list = json!([r1, {"id": ""}, null, {"id": "rc-2", "set": "S", "when": "t", "out": "pdf-each", "files": []}]);
        assert_eq!(J::Array(clean_receipts(&list)), o["cleanReceipts"]);
        let r_a = make_receipt(
            &json!({"id": "rc-1", "set": "S", "when": "t1", "out": "pdf-one", "files": [{"name": "a", "sheet": "sheet-1", "revision": "A", "pages": 1, "bytes": 10, "print": ""}]}),
        );
        let r_b = make_receipt(
            &json!({"id": "rc-2", "set": "S", "when": "t2", "out": "pdf-one", "files": [{"name": "b", "sheet": "sheet-1", "revision": "", "pages": 1, "bytes": 10, "print": ""}, {"name": "c", "sheet": "sheet-2", "revision": "B", "pages": 1, "bytes": 10, "print": ""}]}),
        );
        let r_c = make_receipt(
            &json!({"id": "rc-3", "set": "S", "when": "t3", "out": "pdf-one", "files": [{"name": "d", "sheet": "", "revision": "", "pages": 1, "bytes": 10, "print": "", "of": [{"sheet": "sheet-1", "revision": ""}, {"sheet": "sheet-2", "revision": "B"}]}]}),
        );
        let ids_of = |v: Vec<J>| -> J { J::Array(v.iter().map(|r| jstr(&sval(r.get("id")))).collect()) };
        assert_eq!(
            json!({
                "add": ids_of(add_receipt(&[r_a.clone(), r_b.clone()], &r_a)),
                "add2": ids_of(add_receipt(&[r_a.clone(), r_b.clone()], &r_b)),
                "remove": ids_of(remove_receipt(&[r_a.clone(), r_b.clone(), r_c.clone()], "rc-2")),
                "next": next_receipt_id(&[r_a.clone(), r_b.clone(), r_c.clone()]),
                "nextEmpty": next_receipt_id(&[]),
                "pages": [jnum(pages_of(&r1)), jnum(pages_of(&r_c))],
                "sheets": [J::Array(receipt_sheets(&r1)), J::Array(receipt_sheets(&r_c))],
                "forIssue": ids_of(receipts_for_issue(&[r_a.clone(), r_b.clone(), r_c.clone()], &json!({"sheets": [{"id": "sheet-1", "rev": "A"}]}))),
                "forIssue2": ids_of(receipts_for_issue(&[r_a.clone(), r_b.clone(), r_c.clone()], &json!({"sheets": [{"id": "sheet-1", "rev": ""}, {"id": "sheet-2", "revision": "B"}]}))),
                "forIssueEmpty": ids_of(receipts_for_issue(&[r_a, r_b, r_c], &json!({"sheets": []})))
            }),
            o["receiptOps"]
        );
        let sa2 = sheets.as_array().cloned().unwrap_or_default();
        let fn_list = json!([
            file_names(&sa2, "{number} - {title} - {revision}", "Issue 1", "2026-12-20", "pdf")
                .into_iter()
                .map(J::String)
                .collect::<Vec<_>>(),
            file_names(
                &[json!({"number": "X", "title": "Same", "revision": ""}), json!({"number": "X", "title": "same", "revision": ""})],
                DEFAULT_NAMING,
                "",
                "",
                "dwg"
            )
            .into_iter()
            .map(J::String)
            .collect::<Vec<_>>()
        ]);
        assert_eq!(fn_list, o["fileNames"]);

        let adv1 = J::Array(advice(&sa2, false, None, None));
        let adv2 = J::Array(advice(&sa2, true, None, None));
        let gone = |v: &J, _s: &J| sval(v.get("ref")) == "v1";
        let empty = |s: &J| !truthy(s.get("revision"));
        let adv_sheets = json!([{"id": "sheet-1", "number": "A-101", "revision": "", "views": [{"ref": "v1"}, {"ref": "v2"}]}, {"number": "A-2", "missing": ["x"], "revision": "C"}]);
        let adv3 = J::Array(advice(adv_sheets.as_array().map(Vec::as_slice).unwrap_or(&[]), true, Some(&gone), Some(&empty)));
        assert_eq!(json!([adv1, adv2, adv3]), o["advice"]);
    }

    #[test]
    fn sheet_sets_pset_round_trip() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = crate::draw::editor::Editor::open(std::sync::Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            assert!(read_sets(&mut w).unwrap().is_empty());
            assert!(read_receipts(&mut w).unwrap().is_empty());
            w.begin();
            let sets = json!([{"id": "set-1", "name": "Issue", "sheets": ["sheet-1", "n:A-102"], "out": "pdf-one"}, {"id": ""}]);
            let pj = save_sets(&mut w, &sets).unwrap();
            let back = read_sets(&mut w).unwrap();
            assert_eq!(back.len(), 1);
            assert_eq!(back[0]["id"], json!("set-1"));
            let receipts = json!([{"id": "rc-1", "set": "Issue", "when": "2026-12-20T10:00:00Z", "by": "me", "out": "pdf-each", "files": [{"name": "A-101.pdf", "sheet": "sheet-1", "revision": "A", "pages": 1, "bytes": 120, "print": "p1"}]}]);
            let pj2 = save_receipts(&mut w, &receipts).unwrap();
            assert_eq!(pj, pj2);
            let rback = read_receipts(&mut w).unwrap();
            assert_eq!(rback, clean_receipts(&receipts));
            let ps = w.read_pset(pj, SETS_PSET).unwrap().unwrap();
            assert!(ps.get("Sets").map(|p| p.string()).unwrap_or_default().contains("set-1"));
            assert!(ps.get("Receipts").map(|p| p.string()).unwrap_or_default().contains("rc-1"));
        }
    }
}
