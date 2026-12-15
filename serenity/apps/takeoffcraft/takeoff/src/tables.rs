//! `tables/table.js` — ONE layout engine for schedules and other tables of figures (TakeoffCraft 0.10 BK.149, BK.142,
//! BK.39, BK.61; the shared canonical module, byte-identical copies in every host). Host-free: no DOM, no units of its
//! own. A host hands it a table and a layout and gets the lines to draw, export or hand to an assistant. Every line and
//! every figure keeps the ids of the elements it came from.
//!
//!   clean_layout(raw) · clean_standard(raw)
//!   with_standard(layout, standard, table) → { layout, from } (which parts the office standard set)
//!   apply_layout(table, layout, fmt, words, vars) → LAID { key, title, head, colIds, kinds, groupBy, lines, note, count }
//!   figure_ids(laid, line, col) · to_matrix(laid) · to_csv(laid, csv) · to_tsv(laid) · to_sheet(laid, convert, widths)
//!   elements_sheet(laid, name, name_of, head)
//!
//! A TABLE: { key, title, head: [label…], cols: [{ id, kind, role?, order?, sum? }…], rows: [[text…]…],
//!   vals: [[number | null…]…], ids: [[element id…]…], cellIds?, total: [text…] | null, totalVals?, note }.
//! A LAYOUT: { columns?, groupBy?, totals?, title?, headings?: { case?, columns? } }.

use crate::jv;
use serde_json::{Value, json};

/// `String(n)` for a number.
fn num_to_string(x: f64) -> String {
    jv::to_string(Some(&json!(x)))
}

/// `String(s).slice(0, max)` by UTF-16 units.
fn slice16(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut n = 0usize;
    for c in s.chars() {
        let k = c.len_utf16();
        if n + k > max {
            break;
        }
        out.push(c);
        n += k;
    }
    out
}

pub const KINDS: [&str; 7] = ["text", "count", "length", "area", "volume", "money", "number"];
pub const SUMS: [&str; 5] = ["count", "length", "area", "volume", "money"];
pub const TOTALS: [&str; 4] = ["source", "none", "grand", "groups"];
pub const CASES: [&str; 3] = ["asis", "upper", "title"];
pub const GROUPS: [&str; 4] = ["none", "level", "type", "room"];
pub const LIMITS_COLUMNS: usize = 60;
pub const LIMITS_LABEL: usize = 80;
pub const LIMITS_TITLE: usize = 120;
pub const LIMITS_ID: usize = 120;

fn is_js_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// `String(s ?? '')` (objects as [object Object], arrays joined by ',').
fn js_string(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => num_to_string(n.as_f64().unwrap_or(0.0)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Array(a)) => a.iter().map(|x| js_string(Some(x))).collect::<Vec<_>>().join(","),
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}

fn tidy_value(v: Option<&Value>, max: usize) -> String {
    let s: String = js_string(v)
        .chars()
        .map(|c| {
            let u = c as u32;
            if u <= 0x1f || u == 0x7f { ' ' } else { c }
        })
        .collect();
    let mut out: String = s.split(is_js_space).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    if out.is_empty() {
        out = String::new();
    }
    slice16(out.trim(), max)
}

fn has(o: &serde_json::Map<String, Value>, k: &str) -> bool {
    o.contains_key(k)
}

pub fn clean_layout(raw: &Value) -> Value {
    let mut out = serde_json::Map::new();
    let Some(r) = raw.as_object() else { return Value::Object(out) };
    if let Some(cols) = r.get("columns").and_then(Value::as_array) {
        let mut c: Vec<Value> = Vec::new();
        for x in cols {
            let t = tidy_value(Some(x), LIMITS_ID);
            if !t.is_empty() && !c.iter().any(|v| v.as_str() == Some(t.as_str())) {
                c.push(Value::from(t));
            }
        }
        c.truncate(LIMITS_COLUMNS);
        if !c.is_empty() {
            out.insert("columns".into(), Value::Array(c));
        }
    }
    if let Some(g) = r.get("groupBy") {
        match g {
            Value::Null => {
                out.insert("groupBy".into(), Value::Null);
            }
            Value::String(s) => {
                if s.is_empty() {
                    out.insert("groupBy".into(), Value::Null);
                } else {
                    let t = tidy_value(Some(g), LIMITS_ID);
                    if !t.is_empty() {
                        out.insert("groupBy".into(), Value::from(t));
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(Value::String(s)) = r.get("totals")
        && TOTALS.contains(&s.as_str())
    {
        out.insert("totals".into(), Value::from(s.clone()));
    }
    if let Some(Value::String(s)) = r.get("title") {
        let t = tidy_value(Some(&Value::String(s.clone())), LIMITS_TITLE);
        if !t.is_empty() {
            out.insert("title".into(), Value::from(t));
        }
    }
    if let Some(hs) = r.get("headings").and_then(Value::as_object) {
        let mut h = serde_json::Map::new();
        if let Some(Value::String(s)) = hs.get("case")
            && CASES.contains(&s.as_str())
        {
            h.insert("case".into(), Value::from(s.clone()));
        }
        if let Some(cols) = hs.get("columns").and_then(Value::as_object) {
            let mut cm = serde_json::Map::new();
            for (k, v) in cols.iter().take(LIMITS_COLUMNS) {
                let id = tidy_value(Some(&Value::String(k.clone())), LIMITS_ID);
                let label = tidy_value(Some(v), LIMITS_LABEL);
                if !id.is_empty() && !label.is_empty() {
                    cm.insert(id, Value::from(label));
                }
            }
            if !cm.is_empty() {
                h.insert("columns".into(), Value::Object(cm));
            }
        }
        if !h.is_empty() {
            out.insert("headings".into(), Value::Object(h));
        }
    }
    Value::Object(out)
}

pub fn clean_standard(raw: &Value) -> Value {
    let mut out = serde_json::Map::new();
    let Some(r) = raw.as_object() else { return Value::Object(out) };
    if let Some(Value::String(s)) = r.get("group")
        && GROUPS.contains(&s.as_str())
    {
        out.insert("group".into(), Value::from(s.clone()));
    }
    if let Some(Value::String(s)) = r.get("totals")
        && ["none", "grand", "groups"].contains(&s.as_str())
    {
        out.insert("totals".into(), Value::from(s.clone()));
    }
    if let Some(Value::String(s)) = r.get("title") {
        let t = tidy_value(Some(&Value::String(s.clone())), LIMITS_TITLE);
        if !t.is_empty() {
            out.insert("title".into(), Value::from(t));
        }
    }
    if let Some(Value::String(s)) = r.get("headings")
        && CASES.contains(&s.as_str())
    {
        out.insert("headings".into(), Value::from(s.clone()));
    }
    Value::Object(out)
}

/// The layout with what it does not state taken from the office standard. `from` says which parts the standard set.
pub fn with_standard(layout: &Value, standard: &Value, table: &Value) -> Value {
    let mut l = clean_layout(layout).as_object().cloned().unwrap_or_default();
    let s = clean_standard(standard);
    let so = s.as_object().cloned().unwrap_or_default();
    let mut from = serde_json::Map::new();
    if !has(&l, "groupBy")
        && let Some(Value::String(g)) = so.get("group")
    {
        if g == "none" {
            l.insert("groupBy".into(), Value::Null);
            from.insert("groupBy".into(), Value::Bool(true));
        } else {
            let cols = table.get("cols").and_then(Value::as_array).cloned().unwrap_or_default();
            if let Some(c) = cols.iter().find(|c| c.get("role").and_then(Value::as_str) == Some(g.as_str()))
                && let Some(id) = c.get("id").and_then(Value::as_str)
            {
                l.insert("groupBy".into(), Value::from(id.to_string()));
                from.insert("groupBy".into(), Value::Bool(true));
            }
        }
    }
    if !has(&l, "totals")
        && let Some(Value::String(t)) = so.get("totals")
    {
        l.insert("totals".into(), Value::from(t.clone()));
        from.insert("totals".into(), Value::Bool(true));
    }
    if !has(&l, "title")
        && let Some(Value::String(t)) = so.get("title")
    {
        l.insert("title".into(), Value::from(t.clone()));
        from.insert("title".into(), Value::Bool(true));
    }
    let has_case = l.get("headings").and_then(Value::as_object).is_some_and(|h| h.get("case").is_some_and(|c| !c.is_null()));
    if let Some(Value::String(hs)) = so.get("headings")
        && !has_case
    {
        let mut h = l.get("headings").and_then(Value::as_object).cloned().unwrap_or_default();
        h.insert("case".into(), Value::from(hs.clone()));
        l.insert("headings".into(), Value::Object(h));
        from.insert("headings".into(), Value::Bool(true));
    }
    json!({ "layout": Value::Object(l), "from": Value::Object(from) })
}

fn is_letter(c: char) -> bool {
    c.is_alphabetic()
}

fn title_case(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        let prev = if i == 0 { None } else { Some(chars[i - 1]) };
        let boundary = i == 0 || matches!(prev, Some('(') | Some('/') | Some('-')) || prev.is_some_and(is_js_space);
        if boundary && is_letter(*c) {
            out.extend(c.to_uppercase());
        } else {
            out.push(*c);
        }
    }
    out
}

pub fn heading_case(s: &str, mode: &str) -> String {
    match mode {
        "upper" => s.to_uppercase(),
        "title" => title_case(s),
        _ => s.to_string(),
    }
}

/// `fillTitle(pattern, vars)`: {name} filled from vars, unknown kept; whitespace runs collapsed and trimmed.
pub fn fill_title(pattern: &str, vars: &serde_json::Map<String, Value>) -> String {
    let mut out = String::new();
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '}' {
                j += 1;
            }
            if j < chars.len() {
                let key: String = chars[i + 1..j].iter().collect();
                let ok = {
                    let b: Vec<char> = key.chars().collect();
                    let mut start = 0;
                    if b.first() == Some(&'@') {
                        start = 1;
                    }
                    let first_ok = b.get(start).is_some_and(|c| c.is_ascii_alphabetic());
                    let rest_ok = b.get(start + 1..).map_or(true, |r| r.iter().all(|c| c.is_ascii_alphanumeric() || *c == '.'));
                    first_ok && rest_ok
                };
                if ok {
                    match vars.get(&key) {
                        Some(v) => out.push_str(&js_string(Some(v))),
                        None => {
                            out.push('{');
                            out.push_str(&key);
                            out.push('}');
                        }
                    }
                    i = j + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    let collapsed: Vec<&str> = out.split(is_js_space).filter(|p| !p.is_empty()).collect();
    collapsed.join(" ").trim().to_string()
}

fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    while i < ac.len() && j < bc.len() {
        let ad = ac[i].is_ascii_digit();
        let bd = bc[j].is_ascii_digit();
        if ad && bd {
            let mut ie = i;
            while ie < ac.len() && ac[ie].is_ascii_digit() {
                ie += 1;
            }
            let mut je = j;
            while je < bc.len() && bc[je].is_ascii_digit() {
                je += 1;
            }
            let an: String = ac[i..ie].iter().collect();
            let bn: String = bc[j..je].iter().collect();
            let ax = an.trim_start_matches('0');
            let bx = bn.trim_start_matches('0');
            let o = ax.len().cmp(&bx.len()).then_with(|| ax.cmp(bx));
            if o != Ordering::Equal {
                return o;
            }
            i = ie;
            j = je;
            continue;
        }
        if ad != bd {
            return ac[i].cmp(&bc[j]);
        }
        // case-insensitive first, then raw code (localeCompare-like for plain text)
        let al = ac[i].to_ascii_lowercase();
        let bl = bc[j].to_ascii_lowercase();
        if al != bl {
            return al.cmp(&bl);
        }
        if ac[i] != bc[j] {
            return ac[i].cmp(&bc[j]);
        }
        i += 1;
        j += 1;
    }
    (ac.len() - i).cmp(&(bc.len() - j))
}

struct ColView {
    value: Value,
    id: String,
    kind: String,
    i: usize,
}

fn col_id(c: &Value) -> String {
    c.get("id").and_then(Value::as_str).unwrap_or("").to_string()
}

fn uniq_ids(lists: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for l in lists {
        if let Some(a) = l.as_array() {
            for id in a {
                if !out.contains(id) {
                    out.push(id.clone());
                }
            }
        }
    }
    out
}

/// `applyLayout(table, layout, { fmt, words, vars })` → LAID.
pub fn apply_layout(
    table: &Value,
    layout: &Value,
    fmt: &dyn Fn(&str, f64) -> Option<String>,
    words: Option<&Value>,
    vars: Option<&Value>,
) -> Value {
    let l = clean_layout(layout);
    let lo = l.as_object().cloned().unwrap_or_default();
    let wo = words.and_then(Value::as_object).cloned().unwrap_or_default();
    let w_total = wo.get("total").map(|v| js_string(Some(v))).filter(|s| !s.is_empty()).unwrap_or_else(|| "Total".to_string());
    let w_sub = wo.get("subtotal").map(|v| js_string(Some(v))).filter(|s| !s.is_empty()).unwrap_or_else(|| "Subtotal".to_string());
    let w_none = wo.get("none").map(|v| js_string(Some(v))).filter(|s| !s.is_empty()).unwrap_or_else(|| "—".to_string());
    let tar = table.as_object().cloned().unwrap_or_default();
    let head: Vec<Value> = tar.get("head").and_then(Value::as_array).cloned().unwrap_or_default();
    let cols_raw: Vec<Value> = match tar.get("cols").and_then(Value::as_array) {
        Some(a) if a.len() == head.len() => a.clone(),
        _ => head.iter().enumerate().map(|(i, _)| json!({ "id": format!("c{i}"), "kind": "text" })).collect(),
    };
    let mut cols: Vec<ColView> = Vec::new();
    for (i, c) in cols_raw.iter().enumerate() {
        cols.push(ColView {
            value: c.clone(),
            id: col_id(c),
            kind: c.get("kind").and_then(Value::as_str).unwrap_or("text").to_string(),
            i,
        });
    }
    let by_id = |id: &str| -> Option<&ColView> { cols.iter().find(|c| c.id == id) };
    let g: Option<&ColView> = lo.get("groupBy").and_then(Value::as_str).and_then(by_id);
    let mut show: Vec<&ColView> = match lo.get("columns").and_then(Value::as_array) {
        Some(ids) => ids.iter().filter_map(|x| x.as_str()).filter_map(by_id).collect(),
        None => cols.iter().collect(),
    };
    if show.is_empty() {
        show = cols.iter().collect();
    }
    if let Some(g) = g {
        show.retain(|c| c.id != g.id);
    }
    if show.is_empty() {
        show = cols.iter().filter(|c| g.is_none_or(|gg| c.id != gg.id)).collect();
    }
    let mode = lo.get("headings").and_then(|h| h.get("case")).and_then(Value::as_str).unwrap_or("asis").to_string();
    let label = |c: &ColView| -> String {
        let custom = lo
            .get("headings")
            .and_then(|h| h.get("columns"))
            .and_then(|x| x.get(&c.id))
            .filter(|v| !v.is_null())
            .map(|v| js_string(Some(v)))
            .filter(|s| !s.is_empty());
        let base = custom.unwrap_or_else(|| js_string(head.get(c.i)));
        heading_case(&base, &mode)
    };
    let text = |kind: &str, n: f64| -> Value { Value::from(fmt(kind, n).unwrap_or_else(|| num_to_string(n))) };
    let rows: Vec<Value> = tar.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    let vals: Vec<Value> = tar.get("vals").and_then(Value::as_array).cloned().unwrap_or_default();
    let ids_arr: Vec<Value> = tar.get("ids").and_then(Value::as_array).cloned().unwrap_or_default();
    let cell_ids: Option<Vec<Value>> = tar.get("cellIds").and_then(Value::as_array).cloned();
    let cell_at = |r: usize, i: usize| -> Value {
        rows.get(r).and_then(|row| row.get(i)).cloned().filter(|v| !v.is_null()).unwrap_or_else(|| Value::from(""))
    };
    let val_at = |r: usize, i: usize| -> Value { vals.get(r).and_then(|vr| vr.get(i)).cloned().unwrap_or(Value::Null) };
    let rows_of = |list: &[usize]| -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        for &r in list {
            let mut m = serde_json::Map::new();
            m.insert("kind".into(), Value::from("row"));
            m.insert("row".into(), json!(r));
            m.insert("cells".into(), Value::Array(show.iter().map(|c| cell_at(r, c.i)).collect()));
            m.insert("vals".into(), Value::Array(show.iter().map(|c| val_at(r, c.i)).collect()));
            let idv = ids_arr.get(r).cloned().unwrap_or(Value::Null);
            let ids: Vec<Value> = match idv {
                Value::Array(a) => a,
                Value::Null => Vec::new(),
                other => vec![other],
            };
            m.insert("ids".into(), Value::Array(ids));
            if let Some(cr) = cell_ids.as_ref().and_then(|x| x.get(r)).filter(|v| !v.is_null() && **v != Value::Bool(false)) {
                let listv: Vec<Value> = show
                    .iter()
                    .map(|c| {
                        let v = cr.get(c.i).cloned().unwrap_or(Value::Null);
                        match v {
                            Value::Null | Value::Bool(false) => Value::Null,
                            Value::String(s) if s.is_empty() => Value::Null,
                            Value::Number(n) if n.as_f64() == Some(0.0) => Value::Null,
                            other => other,
                        }
                    })
                    .collect();
                m.insert("cellIds".into(), Value::Array(listv));
            }
            out.push(Value::Object(m));
        }
        out
    };
    let sum_line = |kind: &str, first: &str, lines: &[Value]| -> Value {
        let mut svals: Vec<Value> = Vec::new();
        for (j, c) in show.iter().enumerate() {
            let sum = SUMS.contains(&c.kind.as_str())
                && c.value.get("sum") != Some(&Value::Bool(false))
                && lines.iter().any(|ln| ln.get("vals").and_then(|v| v.get(j)).and_then(Value::as_f64).is_some());
            if sum {
                let mut s = 0.0;
                for ln in lines {
                    if let Some(x) = ln.get("vals").and_then(|v| v.get(j)).and_then(Value::as_f64) {
                        s += x;
                    }
                }
                svals.push(Value::from(s));
            } else {
                svals.push(Value::Null);
            }
        }
        let cells: Vec<Value> = svals
            .iter()
            .enumerate()
            .map(|(j, v)| match v {
                Value::Null => Value::from(""),
                Value::Number(n) => text(&show[j].kind, n.as_f64().unwrap_or(0.0)),
                other => other.clone(),
            })
            .collect();
        let mut cells = cells;
        if cells.first().and_then(Value::as_str) == Some("") {
            cells[0] = Value::from(first);
        }
        let id_lists: Vec<Value> = lines.iter().map(|l| l.get("ids").cloned().unwrap_or(Value::Null)).collect();
        json!({ "kind": kind, "cells": cells, "vals": svals, "ids": uniq_ids(&id_lists), "count": lines.len() })
    };
    let all: Vec<usize> = (0..rows.len()).collect();
    let totals = lo.get("totals").and_then(Value::as_str).unwrap_or("source").to_string();
    let mut lines: Vec<Value> = Vec::new();
    if let Some(g) = g {
        let mut groups: Vec<(Value, Vec<usize>)> = Vec::new();
        for &r in &all {
            let v = rows.get(r).and_then(|row| row.get(g.i)).cloned().filter(|x| !x.is_null()).unwrap_or_else(|| Value::from(""));
            match groups.iter_mut().find(|(k, _)| *k == v) {
                Some((_, list)) => list.push(r),
                None => groups.push((v, vec![r])),
            }
        }
        let rank: Option<Vec<Value>> = g.value.get("order").and_then(Value::as_array).cloned();
        let gk = js_string(Some(&Value::String(g.id.clone())));
        let _ = gk;
        let mut keys: Vec<Value> = groups.iter().map(|(k, _)| k.clone()).collect();
        let rank_pos = |v: &Value| -> Option<usize> { rank.as_ref().and_then(|r| r.iter().position(|x| x == v)) };
        keys.sort_by(|a, b| {
            use std::cmp::Ordering;
            let ae = js_string(Some(a)).is_empty();
            let be = js_string(Some(b)).is_empty();
            if ae && be {
                return Ordering::Equal;
            }
            if ae {
                return Ordering::Greater;
            }
            if be {
                return Ordering::Less;
            }
            match (rank_pos(a), rank_pos(b)) {
                (Some(x), Some(y)) => x.cmp(&y),
                _ => natural_cmp(&js_string(Some(a)), &js_string(Some(b))),
            }
        });
        for k in &keys {
            let rs: Vec<usize> = groups.iter().find(|(kk, _)| kk == k).map(|(_, l)| l.clone()).unwrap_or_default();
            let body = rows_of(&rs);
            let ks = js_string(Some(k));
            let lab = format!("{}: {}", label(g), if ks.is_empty() { w_none.clone() } else { ks });
            let id_lists: Vec<Value> = body.iter().map(|l| l.get("ids").cloned().unwrap_or(Value::Null)).collect();
            lines.push(json!({ "kind": "group", "label": lab, "cells": [lab], "vals": [Value::Null], "ids": uniq_ids(&id_lists), "count": body.len() }));
            lines.extend(body.iter().cloned());
            if totals == "groups" {
                let mut s = sum_line("subtotal", &w_sub, &body);
                if s.get("cells").and_then(|c| c.get(0)).and_then(Value::as_str) == Some(w_sub.as_str()) {
                    let cell = format!("{} ({})", w_sub, body.len());
                    if let Some(cells) = s.get_mut("cells").and_then(Value::as_array_mut) {
                        cells[0] = Value::from(cell);
                    }
                }
                lines.push(s);
            }
        }
    } else {
        lines.extend(rows_of(&all));
    }
    let body: Vec<Value> = lines.iter().filter(|l| l.get("kind").and_then(Value::as_str) == Some("row")).cloned().collect();
    let body_ids: Vec<Value> = body.iter().map(|l| l.get("ids").cloned().unwrap_or(Value::Null)).collect();
    if totals == "source" && tar.get("total").and_then(Value::as_array).is_some() {
        let total = tar.get("total").and_then(Value::as_array).cloned().unwrap_or_default();
        let total_vals = tar.get("totalVals").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut cells: Vec<Value> =
            show.iter().map(|c| total.get(c.i).cloned().filter(|v| !v.is_null()).unwrap_or_else(|| Value::from(""))).collect();
        if cells.first().and_then(Value::as_str) == Some("") {
            let v = if lo.get("columns").is_none() && g.is_none() { Value::from("") } else { Value::from(w_total.clone()) };
            cells[0] = v;
        }
        let svals: Vec<Value> = show.iter().map(|c| total_vals.get(c.i).cloned().unwrap_or(Value::Null)).collect();
        lines.push(json!({ "kind": "total", "cells": cells, "vals": svals, "ids": uniq_ids(&body_ids), "count": body.len() }));
    } else if totals == "grand" || totals == "groups" {
        let mut s = sum_line("total", &w_total, &body);
        if s.get("cells").and_then(|c| c.get(0)).and_then(Value::as_str) == Some(w_total.as_str()) {
            let cell = format!("{} ({})", w_total, body.len());
            if let Some(cells) = s.get_mut("cells").and_then(Value::as_array_mut) {
                cells[0] = Value::from(cell);
            }
        }
        lines.push(s);
    }
    let vo = vars.and_then(Value::as_object).cloned().unwrap_or_default();
    let name = tar
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| vo.get("schedule").filter(|v| !js_string(Some(v)).is_empty()).map(|v| js_string(Some(v))))
        .unwrap_or_default();
    let title = match lo.get("title").and_then(Value::as_str) {
        Some(t) => {
            let mut merged = serde_json::Map::new();
            merged.insert("schedule".into(), Value::from(name.clone()));
            merged.insert("project".into(), Value::from(""));
            for (k, v) in &vo {
                merged.insert(k.clone(), v.clone());
            }
            fill_title(t, &merged)
        }
        None => name,
    };
    json!({
        "key": tar.get("key").map(|v| if js_string(Some(v)).is_empty() { Value::from("") } else { v.clone() }).unwrap_or(Value::from("")),
        "title": title,
        "head": show.iter().map(|c| Value::from(label(c))).collect::<Vec<_>>(),
        "colIds": show.iter().map(|c| Value::from(c.id.clone())).collect::<Vec<_>>(),
        "kinds": show.iter().map(|c| Value::from(c.kind.clone())).collect::<Vec<_>>(),
        "groupBy": g.map(|gg| Value::from(gg.id.clone())).unwrap_or(Value::Null),
        "lines": lines,
        "note": tar.get("note").and_then(Value::as_str).map(str::to_string).unwrap_or_default(),
        "count": body.len(),
    })
}

/// The elements behind one figure (a cell's own, else its line's).
pub fn figure_ids(laid: &Value, line_index: usize, col_index: Option<usize>) -> Vec<Value> {
    let Some(l) = laid.get("lines").and_then(Value::as_array).and_then(|a| a.get(line_index)) else { return Vec::new() };
    let own = match (l.get("cellIds").and_then(Value::as_array), col_index) {
        (Some(cids), Some(ci)) => cids.get(ci).cloned(),
        _ => None,
    };
    if let Some(a) = own.as_ref().and_then(Value::as_array)
        && !a.is_empty()
    {
        return a.clone();
    }
    l.get("ids").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn pad_cells(cells: &[Value], n: usize) -> Vec<Value> {
    let mut out = cells.to_vec();
    while out.len() < n {
        out.push(Value::from(""));
    }
    out
}

pub fn to_matrix(laid: &Value) -> Vec<Vec<Value>> {
    let head = laid.get("head").and_then(Value::as_array).cloned().unwrap_or_default();
    let n = head.len();
    let mut out = vec![head];
    for l in laid.get("lines").and_then(Value::as_array).cloned().unwrap_or_default() {
        let cells = l.get("cells").and_then(Value::as_array).cloned().unwrap_or_default();
        out.push(pad_cells(&cells, n));
    }
    out
}

/// `toCsv(laid, csv)`: the matrix's head and rows to the host's CSV writer.
pub fn to_csv(laid: &Value, csv: &dyn Fn(&[Value], &[Vec<Value>]) -> String) -> String {
    let m = to_matrix(laid);
    if m.is_empty() {
        return csv(&[], &[]);
    }
    csv(&m[0], &m[1..])
}

pub fn to_tsv(laid: &Value) -> String {
    let rows: Vec<String> = to_matrix(laid)
        .iter()
        .map(|r| {
            r.iter()
                .map(|c| {
                    let s = js_string(Some(c));
                    let mut out = String::new();
                    for ch in s.chars() {
                        if matches!(ch, '\t' | '\r' | '\n') {
                            if !out.ends_with(' ') {
                                out.push(' ');
                            }
                        } else {
                            out.push(ch);
                        }
                    }
                    out
                })
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect();
    rows.join("\n") + "\n"
}

/// `toSheet(laid, { convert, widths })` → { name, rows, cols, freeze } for an xlsx writer. A converted figure is a real
/// number; anything else is the cell's text.
pub fn to_sheet(laid: &Value, convert: &dyn Fn(&str, f64) -> Option<f64>, widths: Option<&[f64]>) -> Value {
    let head: Vec<Value> = laid.get("head").and_then(Value::as_array).cloned().unwrap_or_default();
    let n = head.len();
    let kinds: Vec<String> =
        laid.get("kinds").and_then(Value::as_array).map(|a| a.iter().map(|k| js_string(Some(k))).collect()).unwrap_or_default();
    let mut rows: Vec<Value> = vec![Value::Array(head.iter().map(|h| json!({ "v": h, "s": "head" })).collect())];
    let lines: Vec<Value> = laid.get("lines").and_then(Value::as_array).cloned().unwrap_or_default();
    for l in &lines {
        let kind = l.get("kind").and_then(Value::as_str).unwrap_or("");
        let cells = l.get("cells").and_then(Value::as_array).cloned().unwrap_or_default();
        if kind == "group" {
            rows.push(Value::Array(vec![json!({ "v": cells.first().cloned().unwrap_or(Value::Null), "s": "bold" })]));
            continue;
        }
        let strong = kind != "row";
        let vals = l.get("vals").and_then(Value::as_array).cloned().unwrap_or_default();
        let padded = pad_cells(&cells, n);
        let mut row: Vec<Value> = Vec::new();
        for (j, c) in padded.iter().enumerate() {
            let k = kinds.get(j).cloned().unwrap_or_else(|| "text".to_string());
            let x = vals.get(j).and_then(Value::as_f64).and_then(|v| convert(&k, v)).filter(|x| x.is_finite());
            let cell = match x {
                Some(x) => json!({ "v": x, "s": if strong { "bold" } else if k == "count" { "int" } else { "qty" } }),
                None => {
                    if c.as_str() == Some("") {
                        Value::Null
                    } else if strong {
                        json!({ "v": c, "s": "bold" })
                    } else {
                        c.clone()
                    }
                }
            };
            row.push(cell);
        }
        rows.push(Value::Array(row));
    }
    if let Some(note) = laid.get("note").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        rows.push(Value::Array(vec![]));
        rows.push(Value::Array(vec![Value::from(note)]));
    }
    let cols: Vec<Value> = match widths {
        Some(w) => w.iter().map(|x| Value::from(*x)).collect(),
        None => (0..n)
            .map(|j| {
                let mut m: usize = 10usize.max(jv::len16(&js_string(head.get(j))).saturating_add(2));
                for l in &lines {
                    if l.get("kind").and_then(Value::as_str) == Some("group") {
                        continue;
                    }
                    let cell = l.get("cells").and_then(|c| c.get(j)).cloned().unwrap_or(Value::Null);
                    m = m.max(jv::len16(&js_string(Some(&cell))).saturating_add(2));
                }
                Value::from(m.min(60))
            })
            .collect(),
    };
    let name = laid.get("title").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("Schedule");
    json!({ "name": name, "rows": rows, "cols": cols, "freeze": 1 })
}

/// A second sheet: for each line, the ids (name_of → GlobalId) behind it.
pub fn elements_sheet(laid: &Value, name: &str, name_of: &dyn Fn(&Value) -> String, head: Option<&[Value]>) -> Value {
    let head: Vec<Value> =
        head.map(|h| h.to_vec()).unwrap_or_else(|| vec![Value::from("Line"), Value::from("First cell"), Value::from("Elements")]);
    let mut rows: Vec<Value> = vec![Value::Array(head.iter().map(|h| json!({ "v": h, "s": "head" })).collect())];
    let lines: Vec<Value> = laid.get("lines").and_then(Value::as_array).cloned().unwrap_or_default();
    for (i, l) in lines.iter().enumerate() {
        let ids = l.get("ids").and_then(Value::as_array).cloned().unwrap_or_default();
        if ids.is_empty() {
            continue;
        }
        let first = js_string(l.get("cells").and_then(|c| c.get(0)));
        let named: Vec<String> = ids.iter().map(|id| name_of(id)).filter(|s| !s.is_empty()).collect();
        rows.push(json!([(i + 2) as f64, first, named.join(" ")]));
    }
    json!({ "name": name, "rows": rows, "cols": [8, 30, 80], "freeze": 1 })
}
