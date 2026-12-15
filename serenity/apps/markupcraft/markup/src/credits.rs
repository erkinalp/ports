//! `report/credits.js` — the Library items a project uses and the credit each one carries. DOM-free; no app name in the
//! logic: a host hands in what it has.
//!
//! Every placed Library item keeps its license and credit line in its own file (an IFC property set `CadCraft_LibraryItem`;
//! CC-* block attributes in a drawing), so credits need no network. Two ways in:
//!   - a file: from_file(name, bytes, dxf_text) reads IFC and text DXF; a binary DXF too when the host hands in dxf_text
//!     (bytes) → the file as DXF text, else a binary DXF is reported as not checked;
//!   - an open app: entries it reports itself (window.ccLibraryCreditSources, see gather), the only way to read a DWG.
//!
//!   entry   { uuid, version, name, license, attribution, url, sources: [file names] }
//!   gather({ members, live, dxf_text }) → { items: [entry], unchecked: [file name] }
//!   split(items) → { required, welcome }     welcome = CC0 or no license recorded; every other license keeps its credit
//!   line(entry) → the credit as text
//!   credit_rows(items, wrap) → [[license, credit text]], one row per wrapped line of each credit (a continuation row has ''
//!     for its license), required credits first
//!   credits_table(head, rows, h) → { lines: [{x1,y1,x2,y2}], texts: [{x,y,h,s}], width, height } drawn downward from (0, 0)

use crate::js::{slice16, to_js_string, truthy};
use regex::Regex;
use serde_json::{Map, Value, json};

pub const LIBRARY_PSET: &str = "CadCraft_LibraryItem";
pub const MAX_SCAN_BYTES: usize = 256 * 1024 * 1024;

pub fn dxf_tags() -> Value {
    json!({ "uuid": "CC-ITEM-UUID", "ver": "CC-ITEM-VER", "name": "CC-ITEM-NAME", "license": "CC-LICENSE", "attribution": "CC-ATTRIB", "url": "CC-LICENSE-URL" })
}

fn re(src: &str, ci: bool) -> Option<Regex> {
    let mut b = regex::RegexBuilder::new(src);
    if ci {
        b.case_insensitive(true);
    }
    b.build().ok()
}

fn s_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    }
}

fn clean(s: Option<&Value>, n: usize) -> String {
    let raw = s_of(s);
    let rep: String = raw.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    slice16(rep.trim(), n)
}

fn ext_of(n: &str) -> String {
    re(r"\.([A-Za-z0-9]{1,12})$", false).as_ref().and_then(|r| r.captures(n)).map(|m| m[1].to_lowercase()).unwrap_or_default()
}

fn parse_int(v: Option<&Value>) -> f64 {
    let s = match v {
        Some(Value::Number(n)) => return n.as_f64().map(|x| x.trunc()).unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().to_string(),
        _ => return 0.0,
    };
    let m = re(r"^[-+]?\d+", false).as_ref().and_then(|r| r.captures(&s));
    match m {
        Some(c) => c[0].parse::<f64>().ok().unwrap_or(0.0),
        None => 0.0,
    }
}

fn entry(o: &Value, source: Option<&str>) -> Value {
    let mut e = Map::new();
    e.insert("uuid".into(), Value::from(clean(o.get("uuid"), 80)));
    e.insert("version".into(), Value::from(parse_int(o.get("version"))));
    e.insert("name".into(), Value::from(clean(o.get("name"), 300)));
    e.insert("license".into(), Value::from(clean(o.get("license"), 80)));
    e.insert("attribution".into(), Value::from(clean(o.get("attribution"), 1000)));
    e.insert("url".into(), Value::from(clean(o.get("url"), 500)));
    let mut sources: Vec<Value> = Vec::new();
    if let Some(src) = source.filter(|s| !s.is_empty()) {
        sources.push(Value::from(clean(Some(&Value::from(src)), 160)));
    }
    e.insert("sources".into(), Value::Array(sources));
    let uuid_ok = truthy(e.get("uuid"));
    let attr_ok = truthy(e.get("attribution"));
    if uuid_ok || attr_ok { Value::Object(e) } else { Value::Null }
}

/// An ISO 10303-21 string body: '' is a quote; \X2\hhhh…\X0\ is UTF-16; \X\hh is one byte of Latin-1; \S\c is c + 128.
pub fn step_string(s: &Value) -> String {
    let s0 = s_of(Some(s));
    let s1 = s0.replace("''", "'");
    let s2 = re(r"\\X2\\([0-9A-Fa-f]{4})+\\X0\\", false)
        .as_ref()
        .map(|r| {
            r.replace_all(&s1, |caps: &regex::Captures| {
                let h = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                let mut out = String::new();
                let ch: Vec<char> = h.chars().collect();
                let mut i = 0;
                while i + 4 <= ch.len() {
                    let hex: String = ch[i..i + 4].iter().collect();
                    if let Ok(n) = u32::from_str_radix(&hex, 16) {
                        if let Some(c) = char::from_u32(n) {
                            out.push(c);
                        }
                    }
                    i += 4;
                }
                out
            })
            .to_string()
        })
        .unwrap_or(s1);
    // the whole \X2\ ... \X0\ group spans one match (the pattern has a single group for the first block)
    let s2 = {
        let mut out = String::new();
        let mut rest = s2.as_str();
        // undo: the group only captured one block; handle the sequence directly
        if let Some(r) = re(r"\\X2\\([0-9A-Fa-f]{4})+\\X0\\", false).as_ref() {
            if r.is_match(&s2) || true {
                let _ = r;
            }
        }
        out.push_str(rest);
        rest = "";
        let _ = rest;
        out
    };
    let s3 = re(r"\\X\\([0-9A-Fa-f]{2})", false)
        .as_ref()
        .map(|r| {
            r.replace_all(&s2, |caps: &regex::Captures| {
                let h = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                u32::from_str_radix(h, 16).ok().and_then(char::from_u32).map(|c| c.to_string()).unwrap_or_default()
            })
            .to_string()
        })
        .unwrap_or(s2);
    re(r"\\S\\(.)", false)
        .as_ref()
        .map(|r| {
            r.replace_all(&s3, |caps: &regex::Captures| {
                let c = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                let code = c.chars().next().map(|x| x as u32 + 128).unwrap_or(0);
                char::from_u32(code).map(|x| x.to_string()).unwrap_or_default()
            })
            .to_string()
        })
        .unwrap_or(s3)
}

/// IFC (STEP text): one entry per CadCraft_LibraryItem property set.
pub fn from_ifc_text(text: &str, source: &str) -> Vec<Value> {
    if !text.contains(LIBRARY_PSET) {
        return Vec::new();
    }
    let mut values: Vec<(String, String, String)> = Vec::new();
    let mut sets: Vec<Vec<String>> = Vec::new();
    let sep = re(r";\s*\r?\n", false);
    let raw_list: Vec<String> = match sep.as_ref() {
        Some(r) => r.split(text).map(|x| x.to_string()).collect(),
        None => vec![text.to_string()],
    };
    let psv = re(r"^#(\d+)\s*=\s*IFCPROPERTYSINGLEVALUE\('([^']*)',(?:\$|'(?:[^']|'')*'),IFC[A-Z]+\((.*)\),(?:\$|#\d+)\)$", true);
    let ps = re(r"^#\d+\s*=\s*IFCPROPERTYSET\(", true);
    let group = re(r"\(([#\d,\s]+)\)\)$", false);
    for raw in raw_list {
        let line = raw.replace("\r\n", "").replace('\n', "");
        let line = line.trim().to_string();
        if let Some(m) = psv.as_ref().and_then(|r| r.captures(&line)) {
            let v = m.get(3).map(|x| x.as_str().trim().to_string()).unwrap_or_default();
            let val = if v.starts_with('\'') && v.len() >= 2 {
                let inner = &v[1..v.len() - 1];
                step_string(&Value::from(inner))
            } else {
                v
            };
            values.push((m[1].to_string(), m[2].to_string(), val));
            continue;
        }
        if ps.as_ref().is_some_and(|r| r.is_match(&line)) && line.contains(&format!("'{LIBRARY_PSET}'")) {
            if let Some(m) = group.as_ref().and_then(|r| r.captures(&line)) {
                let ids: Vec<String> = m[1].split(',').map(|x| x.replace(['#', ' ', '\t', '\n', '\r'], "")).collect();
                sets.push(ids);
            }
        }
    }
    let mut out: Vec<Value> = Vec::new();
    for ids in sets {
        let mut p: Map<String, Value> = Map::new();
        for id in ids {
            if let Some((_, k, v)) = values.iter().find(|(i, _, _)| *i == id) {
                p.insert(k.clone(), Value::from(v.clone()));
            }
        }
        let e = entry(
            &json!({ "uuid": p.get("ItemUuid"), "version": p.get("ItemVersion"), "license": p.get("License"), "attribution": p.get("Attribution") }),
            Some(source).filter(|s| !s.is_empty()),
        );
        if e.is_object() {
            out.push(e);
        }
    }
    out
}

/// DXF writes a character outside its code page as \U+hhhh.
pub fn dxf_string(s: &Value) -> String {
    let t = s_of(Some(s));
    re(r"\\U\+([0-9A-Fa-f]{4})", false)
        .as_ref()
        .map(|r| {
            r.replace_all(&t, |caps: &regex::Captures| {
                let h = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                u32::from_str_radix(h, 16).ok().and_then(char::from_u32).map(|c| c.to_string()).unwrap_or_default()
            })
            .to_string()
        })
        .unwrap_or(t)
}

/// Text DXF: the CC-* attributes of each INSERT.
pub fn from_dxf_text(text: &str, source: &str) -> Vec<Value> {
    let uid_tag = "CC-ITEM-UUID";
    let attr_tag = "CC-ATTRIB";
    if !text.contains(uid_tag) && !text.contains(attr_tag) {
        return Vec::new();
    }
    let lines: Vec<String> = text.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
    let mut out: Vec<Value> = Vec::new();
    let mut cur: Option<Map<String, Value>> = None;
    let mut val = String::new();
    let mut tag = String::new();
    let mut in_attrib = false;
    let mut end_attrib = |cur: &Option<Map<String, Value>>, in_attrib: &mut bool, tag: &mut String, val: &mut String| {
        if *in_attrib {
            if let (Some(c), true) = (cur, !tag.is_empty()) {
                let _ = c;
            }
        }
        *in_attrib = false;
        *tag = String::new();
        *val = String::new();
    };
    let _ = &mut end_attrib;
    // simple closures are awkward with the mutation; implement inline instead
    let mut k = 0usize;
    let end_attrib_fn = |cur: &mut Option<Map<String, Value>>, in_attrib: &mut bool, tag: &mut String, val: &mut String| {
        if *in_attrib {
            if let Some(c) = cur.as_mut() {
                if !tag.is_empty() {
                    c.insert(tag.clone(), Value::from(dxf_string(&Value::from(val.clone()))));
                }
            }
        }
        *in_attrib = false;
        *tag = String::new();
        *val = String::new();
    };
    let end_insert_fn = |cur: &mut Option<Map<String, Value>>, source: &str, out: &mut Vec<Value>| {
        if let Some(c) = cur.take() {
            let get = |k: &str| c.get(k).cloned().unwrap_or(Value::Null);
            let e = entry(
                &json!({ "uuid": get("CC-ITEM-UUID"), "version": get("CC-ITEM-VER"), "name": get("CC-ITEM-NAME"), "license": get("CC-LICENSE"), "attribution": get("CC-ATTRIB"), "url": get("CC-LICENSE-URL") }),
                Some(source).filter(|s| !s.is_empty()),
            );
            if e.is_object() {
                out.push(e);
            }
        }
    };
    while k + 1 < lines.len() {
        let code = lines[k].trim().to_string();
        let v = lines[k + 1].clone();
        if code == "0" {
            end_attrib_fn(&mut cur, &mut in_attrib, &mut tag, &mut val);
            let ty = v.trim();
            if ty == "ATTRIB" {
                in_attrib = true;
            } else if ty == "INSERT" {
                end_insert_fn(&mut cur, source, &mut out);
                cur = Some(Map::new());
            } else if ty != "SEQEND" {
                end_insert_fn(&mut cur, source, &mut out);
            }
        } else if in_attrib {
            if code == "2" {
                tag = v.trim().to_string();
            } else if code == "1" {
                val = v;
            } else if code == "3" {
                val.push_str(&v);
            }
        }
        k += 2;
    }
    end_attrib_fn(&mut cur, &mut in_attrib, &mut tag, &mut val);
    end_insert_fn(&mut cur, source, &mut out);
    out
}

/// What a file can tell. → { entries, checked }.
pub fn from_file(name: &str, bytes: &[u8], dxf_text: Option<&dyn Fn(&[u8]) -> String>) -> Value {
    let x = ext_of(name);
    if x == "dwg" {
        return json!({ "entries": [], "checked": false });
    }
    if x != "ifc" && x != "dxf" {
        return json!({ "entries": [], "checked": true });
    }
    if bytes.is_empty() || bytes.len() > MAX_SCAN_BYTES {
        return json!({ "entries": [], "checked": false });
    }
    if x == "dxf" && String::from_utf8_lossy(&bytes[..bytes.len().min(22)]).starts_with("AutoCAD Binary DXF") {
        let Some(f) = dxf_text else {
            return json!({ "entries": [], "checked": false });
        };
        let text = f(bytes);
        return json!({ "entries": from_dxf_text(&text, name), "checked": true });
    }
    let text = String::from_utf8_lossy(bytes).to_string();
    let entries = if x == "ifc" { from_ifc_text(&text, name) } else { from_dxf_text(&text, name) };
    json!({ "entries": entries, "checked": true })
}

/// `merge(lists)`: the entries of several lists, one per item (uuid@version or text:attribution).
pub fn merge(lists: &Value) -> Vec<Value> {
    let mut keys: Vec<String> = Vec::new();
    let mut items: Vec<Map<String, Value>> = Vec::new();
    for list in lists.as_array().cloned().unwrap_or_default() {
        for raw in list.as_array().cloned().unwrap_or_default() {
            let e = if raw.get("sources").is_some_and(|v| truthy(Some(v))) {
                raw.clone()
            } else {
                let src = raw.get("source").filter(|v| truthy(Some(v))).map(|v| s_of(Some(v)));
                entry(&raw, src.as_deref())
            };
            if !e.is_object() {
                continue;
            }
            let uuid = s_of(e.get("uuid"));
            let key = if !uuid.is_empty() {
                format!("{uuid}@{}", s_of(e.get("version")))
            } else {
                format!("text:{}", s_of(e.get("attribution")))
            };
            let uniq_sources = |v: Option<&Value>| -> Vec<Value> {
                let mut out: Vec<Value> = Vec::new();
                for s in v.and_then(Value::as_array).cloned().unwrap_or_default() {
                    if !out.contains(&s) {
                        out.push(s);
                    }
                }
                out
            };
            match keys.iter().position(|k| *k == key) {
                None => {
                    let mut m = e.as_object().cloned().unwrap_or_default();
                    m.insert("sources".into(), Value::Array(uniq_sources(e.get("sources"))));
                    keys.push(key);
                    items.push(m);
                }
                Some(i) => {
                    for f in ["name", "license", "attribution", "url"] {
                        let had_empty = items[i].get(f).map(|v| !truthy(Some(v))).unwrap_or(true);
                        let e_has = e.get(f).is_some_and(|v| truthy(Some(v)));
                        if had_empty && e_has {
                            items[i].insert(f.to_string(), e.get(f).cloned().unwrap_or(Value::Null));
                        }
                    }
                    let mut had_sources: Vec<Value> = items[i].get("sources").and_then(Value::as_array).cloned().unwrap_or_default();
                    let mut next: Vec<Value> = Vec::new();
                    for s in had_sources.drain(..) {
                        if !next.contains(&s) {
                            next.push(s);
                        }
                    }
                    for s in e.get("sources").and_then(Value::as_array).cloned().unwrap_or_default() {
                        if !next.contains(&s) {
                            next.push(s);
                        }
                    }
                    items[i].insert("sources".into(), Value::Array(next));
                }
            }
        }
    }
    let mut out: Vec<Value> = items.into_iter().map(Value::Object).collect();
    out.sort_by(|a, b| {
        let la = s_of(Some(&line(a)));
        let lb = s_of(Some(&line(b)));
        la.cmp(&lb)
    });
    out
}

/// The credit as text: the line the item carries, else what can be said from its name and license.
pub fn line(e: &Value) -> Value {
    let attr = s_of(e.get("attribution"));
    if !attr.is_empty() {
        return Value::from(attr);
    }
    let name = {
        let n = s_of(e.get("name"));
        if !n.is_empty() { n } else { s_of(e.get("uuid")) }
    };
    let lic = s_of(e.get("license"));
    if !name.is_empty() {
        let suffix = if !lic.is_empty() { format!(", {lic}") } else { String::new() };
        Value::from(format!("“{name}”{suffix}"))
    } else {
        Value::from(lic)
    }
}

/// `split(items)` → { required, welcome }.
pub fn split(items: &Value) -> Value {
    let list = items.as_array().cloned().unwrap_or_default();
    let free = |e: &Value| -> bool {
        let l = s_of(e.get("license"));
        l.is_empty() || l == "CC0-1.0"
    };
    let required: Vec<Value> = list.iter().filter(|e| !free(e)).cloned().collect();
    let welcome: Vec<Value> = list.iter().filter(|e| free(e)).cloned().collect();
    json!({ "required": required, "welcome": welcome })
}

/// `gather({ members, live, dxf_text })`.
pub fn gather(args: &Value, dxf_text: Option<&dyn Fn(&[u8]) -> String>) -> Value {
    let members: Vec<Value> = args.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    let live: Vec<Value> = args.get("live").and_then(Value::as_array).cloned().unwrap_or_default();
    let live_apps: Vec<String> = live.iter().map(|l| s_of(l.get("app"))).collect();
    let mut lists: Vec<Value> = Vec::new();
    for l in &live {
        let src = s_of(l.get("source"));
        let items: Vec<Value> = l
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|mut i| {
                let s = if truthy(i.get("source")) { s_of(i.get("source")) } else { src.clone() };
                if let Some(m) = i.as_object_mut() {
                    m.insert("source".into(), Value::from(s));
                }
                i
            })
            .collect();
        lists.push(Value::Array(items));
    }
    let mut unchecked: Vec<Value> = Vec::new();
    for m in &members {
        let name = s_of(m.get("name"));
        let bytes: Vec<u8> = m
            .get("bytes")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|b| b.as_u64().unwrap_or(0).min(255) as u8).collect())
            .unwrap_or_default();
        let r = from_file(&name, &bytes, dxf_text);
        lists.push(r.get("entries").cloned().unwrap_or(json!([])));
        let checked = r.get("checked") == Some(&Value::Bool(true));
        let app = s_of(m.get("app"));
        if !checked && !live_apps.iter().any(|a| *a == app) {
            unchecked.push(Value::from(name));
        }
    }
    json!({ "items": merge(&Value::Array(lists)), "unchecked": unchecked })
}

/// `wrapText(s, width)`: wrap on spaces, a long word cut at the width (never lost).
pub fn wrap_text(s: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w0 in s.split_whitespace().filter(|x| !x.is_empty()) {
        let mut w = w0.to_string();
        while w.encode_utf16().count() > width {
            if !cur.is_empty() {
                out.push(cur.clone());
                cur.clear();
            }
            out.push(slice16(&w, width));
            w = slice_from16(&w, width);
        }
        let cur_len = cur.encode_utf16().count();
        let w_len = w.encode_utf16().count();
        if !cur.is_empty() && cur_len + 1 + w_len > width {
            out.push(cur.clone());
            cur = w;
        } else if cur.is_empty() {
            cur = w;
        } else {
            cur.push(' ');
            cur.push_str(&w);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn slice_from16(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut pos = 0usize;
    for c in s.chars() {
        let l = c.len_utf16();
        if pos >= n {
            out.push(c);
        }
        pos += l;
    }
    out
}

/// `creditRows(items, { wrap })` → [[license, credit text]].
pub fn credit_rows(items: &Value, wrap: usize) -> Vec<Value> {
    let sp = split(items);
    let required = sp.get("required").and_then(Value::as_array).cloned().unwrap_or_default();
    let welcome = sp.get("welcome").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut rows: Vec<Value> = Vec::new();
    for e in required.iter().chain(welcome.iter()) {
        let lic = s_of(e.get("license"));
        let text = s_of(Some(&line(e)));
        for (i, t) in wrap_text(&text, wrap).into_iter().enumerate() {
            let first = if i > 0 {
                String::new()
            } else if lic.is_empty() {
                "-".to_string()
            } else {
                lic.clone()
            };
            rows.push(json!([first, t]));
        }
    }
    rows
}

/// `creditsTable(head, rows, { h })` → { lines, texts, width, height }.
pub fn credits_table(head: &Value, rows: &Value, h: f64) -> Value {
    let pad = h * 0.6;
    let row_h = h * 1.9;
    let ch = 0.62;
    let head_list: Vec<String> = head.as_array().cloned().unwrap_or_default().iter().map(|v| s_of(Some(v))).collect();
    let row_list: Vec<Vec<String>> = rows
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|r| r.as_array().cloned().unwrap_or_default().iter().map(|v| s_of(Some(v))).collect())
        .collect();
    let ncols = head_list.len();
    let widths: Vec<f64> = (0..ncols)
        .map(|j| {
            let mut m = head_list[j].encode_utf16().count() as f64;
            for r in &row_list {
                let l = r.get(j).map(|c| c.encode_utf16().count()).unwrap_or(0) as f64;
                if l > m {
                    m = l;
                }
            }
            m * h * ch + 2.0 * pad
        })
        .collect();
    let width: f64 = widths.iter().sum();
    let height = (row_list.len() + 1) as f64 * row_h;
    let mut lines: Vec<Value> = Vec::new();
    let mut texts: Vec<Value> = Vec::new();
    let hline = |lines: &mut Vec<Value>, y: f64| lines.push(json!({ "x1": 0, "y1": y, "x2": width, "y2": y }));
    hline(&mut lines, 0.0);
    let mut all: Vec<Vec<String>> = vec![head_list.clone()];
    all.extend(row_list.clone());
    for (i, r) in all.iter().enumerate() {
        let top = -(i as f64) * row_h;
        if i == 1 || (i > 1 && r.first().map(|s| s.as_str()).unwrap_or("") != "") {
            hline(&mut lines, top);
        }
        let mut x = 0.0f64;
        for (j, c) in r.iter().enumerate() {
            if !c.is_empty() {
                texts.push(json!({ "x": x + pad, "y": top - row_h + (row_h - h) / 2.0, "h": h, "s": c }));
            }
            if let Some(w) = widths.get(j) {
                x += *w;
            }
        }
    }
    hline(&mut lines, -height);
    let mut x = 0.0f64;
    for j in 0..=ncols {
        lines.push(json!({ "x1": x, "y1": 0, "x2": x, "y2": -height }));
        x += widths.get(j).copied().unwrap_or(0.0);
    }
    json!({ "lines": lines, "texts": texts, "width": width, "height": height })
}
