//! `qchanges.js` — quantity changes (MW.354): what each item of the estimate measured before and after a revision, with
//! the difference in its unit, in percent and in money. DOM-free:
//! - `snapshot_of(est, label, when)` → { label, when, total, lines: [{ key, name, unit, qty, total, rated, kind, item,
//!   owner?, cond? }] }; one line per estimate row that has a quantity (a formula error has none); quantities to 6
//!   decimals, money in whole cents.
//! - `diff(before, after, hide_unchanged)` → { lines, shown, totals, before, after }; a line is matched by its key and,
//!   between two different files, by its name and unit; a line only on one side is `new` or `gone`; `same` means the
//!   quantity and the money are both unchanged; money is null for a line with no rate on either side.
//! - `clean_qchg(raw)` → the record kept in the project file { at, before, old, now } or None (untrusted).
//!
//! Open: the CSV / worksheet / PDF writers (`changesCsv`, `changesRows`, `changesPdf`).

use crate::jv::{self, n, s};
use cc_m3d::js::round;
use serde_json::{Map, Value, json};

pub const MAX_LINES: usize = 8000;
const EPS: f64 = 5e-7;

fn q6(v: f64) -> f64 {
    round(v * 1e6) / 1e6
}

fn fin_of(v: Option<&Value>) -> Option<f64> {
    jv::num(v).filter(|x| x.is_finite())
}

/// `snapshotOf(est, { label, when })`.
pub fn snapshot_of(est: &Value, label: &str, when: &str) -> Value {
    let mut lines: Vec<Value> = Vec::new();
    let mut owner = String::new();
    if let Some(rows) = est.get("rows").and_then(Value::as_array) {
        for r in rows {
            let kind = jv::str(r.get("kind")).unwrap_or("");
            if kind == "item" {
                owner = jv::str(r.get("name")).unwrap_or("").to_string();
            }
            if r.get("error").is_some_and(|e| jv::truthy(Some(e))) {
                continue;
            }
            let Some(qty) = fin_of(r.get("qty")) else { continue };
            let has = jv::num(r.get("mat")).unwrap_or(0.0) != 0.0
                || jv::num(r.get("lab")).unwrap_or(0.0) != 0.0
                || r.get("crew").is_some_and(|c| jv::truthy(Some(c)));
            let item_id = jv::str(r.get("itemId")).unwrap_or("");
            let comp = jv::str(r.get("compId")).unwrap_or("");
            let cond = jv::str(r.get("cond")).unwrap_or("");
            let key = format!("{kind}:{item_id}:{}", if !comp.is_empty() { comp } else { cond });
            let mut m = Map::new();
            m.insert("key".into(), s(key));
            m.insert("name".into(), s(jv::str(r.get("name")).unwrap_or("")));
            m.insert("unit".into(), s(jv::str(r.get("unit")).unwrap_or("")));
            m.insert("qty".into(), n(q6(qty)));
            m.insert("total".into(), n(round(fin_of(r.get("total")).unwrap_or(0.0))));
            m.insert("rated".into(), Value::Bool(has));
            m.insert("kind".into(), s(kind));
            m.insert("item".into(), s(if r.get("itemId").is_some_and(|x| !x.is_null()) { item_id.to_string() } else { String::new() }));
            if kind == "component" {
                m.insert("owner".into(), s(owner.clone()));
            }
            if kind == "condition" {
                m.insert("cond".into(), s(cond));
            }
            lines.push(Value::Object(m));
            if lines.len() >= MAX_LINES {
                break;
            }
        }
    }
    let mut out = Map::new();
    out.insert("label".into(), s(label));
    out.insert("when".into(), s(when));
    out.insert("total".into(), n(round(fin_of(est.get("total")).unwrap_or(0.0))));
    out.insert("lines".into(), Value::Array(lines));
    Value::Object(out)
}

/// `Math.round(v * 100) / 100` as JS text, for the panels.
pub fn norm_key_of(l: &Value) -> String {
    let norm = |x: &str| {
        let low = x.trim().to_lowercase();
        let mut out = String::new();
        let mut space = false;
        for c in low.chars() {
            if c.is_whitespace() {
                if !space {
                    out.push(' ');
                    space = true;
                }
            } else {
                out.push(c);
                space = false;
            }
        }
        out
    };
    let kind = jv::str(l.get("kind")).unwrap_or("").to_string();
    let name = norm(jv::str(l.get("name")).unwrap_or(""));
    let unit = norm(jv::str(l.get("unit")).unwrap_or(""));
    let cond = jv::str(l.get("cond")).unwrap_or("").to_string();
    let owner = norm(jv::str(l.get("owner")).unwrap_or(""));
    format!("{kind}|{name}|{unit}|{cond}|{owner}")
}

fn line_key(l: &Value) -> String {
    jv::str(l.get("key")).unwrap_or("").to_string()
}

/// The line object `make(b, a)` in the JS.
fn make_line(b: Option<&Value>, a: Option<&Value>) -> Value {
    let qb = b.and_then(|x| x.get("qty")).and_then(Value::as_f64);
    let qa = a.and_then(|x| x.get("qty")).and_then(Value::as_f64);
    let d = qa.unwrap_or(0.0) - qb.unwrap_or(0.0);
    let rated = b.and_then(|x| x.get("rated")).and_then(Value::as_bool).unwrap_or(false)
        || a.and_then(|x| x.get("rated")).and_then(Value::as_bool).unwrap_or(false);
    let money: Option<f64> = if rated {
        let at = a.and_then(|x| x.get("total")).and_then(Value::as_f64).unwrap_or(0.0);
        let bt = b.and_then(|x| x.get("total")).and_then(Value::as_f64).unwrap_or(0.0);
        Some(at - bt)
    } else {
        None
    };
    let same = a.is_some() && b.is_some() && d.abs() <= EPS && (money.is_none() || money == Some(0.0));
    let status = if b.is_none() {
        "new"
    } else if a.is_none() {
        "gone"
    } else if same {
        "same"
    } else {
        "changed"
    };
    let reference = a.or(b);
    let rf = |k: &str| reference.and_then(|x| x.get(k)).and_then(Value::as_str).unwrap_or("").to_string();
    let f = |k: &str| reference.and_then(|x| x.get(k)).and_then(Value::as_f64);
    let pct: Option<f64> = match qb {
        Some(x) if x > 0.0 && d.abs() > EPS => Some((d / x) * 100.0),
        Some(x) if x > 0.0 => Some(0.0),
        _ => None,
    };
    let mut m = Map::new();
    m.insert("key".into(), s(rf("key")));
    m.insert("name".into(), s(rf("name")));
    m.insert("owner".into(), s(rf("owner")));
    m.insert("kind".into(), s(rf("kind")));
    m.insert("cond".into(), s(rf("cond")));
    m.insert("item".into(), s(rf("item")));
    m.insert("unit".into(), s(rf("unit")));
    m.insert("before".into(), qb.map_or(Value::Null, n));
    m.insert("now".into(), qa.map_or(Value::Null, n));
    m.insert("diff".into(), n(if d.abs() <= EPS { 0.0 } else { d }));
    m.insert("pct".into(), pct.map_or(Value::Null, n));
    m.insert("money".into(), money.map_or(Value::Null, n));
    m.insert("status".into(), s(status));
    let _ = f;
    Value::Object(m)
}

/// `diff(before, after, { hideUnchanged })`.
pub fn diff(before: &Value, after: &Value, hide_unchanged: bool) -> Value {
    let bl = before.get("lines").and_then(Value::as_array).cloned().unwrap_or_default();
    let al = after.get("lines").and_then(Value::as_array).cloned().unwrap_or_default();
    // the key match: the last line of a key in `before` wins
    let mut by_key: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (i, b) in bl.iter().enumerate() {
        by_key.insert(line_key(b), i);
    }
    let mut used = vec![false; bl.len()];
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut unmatched_after: Vec<usize> = Vec::new();
    for (ai, a) in al.iter().enumerate() {
        if let Some(&bi) = by_key.get(&line_key(a)) {
            used[bi] = true;
            pairs.push((bi, ai));
        } else {
            unmatched_after.push(ai);
        }
    }
    // two takeoffs that are different files: the same names in the same unit are the same item
    let mut by_name: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
    for (bi, b) in bl.iter().enumerate() {
        if !used[bi] {
            by_name.entry(norm_key_of(b)).or_default().push(bi);
        }
    }
    let mut loose: Vec<usize> = Vec::new();
    for ai in unmatched_after {
        let k = norm_key_of(&al[ai]);
        let mut matched = false;
        if let Some(list) = by_name.get_mut(&k) {
            if !list.is_empty() {
                let bi = list.remove(0);
                used[bi] = true;
                pairs.push((bi, ai));
                matched = true;
            }
        }
        if !matched {
            loose.push(ai);
        }
    }
    let mut ordered: Vec<(usize, usize, usize)> = Vec::new(); // (after index, kind: 0 pair 1 new, before index)
    for (bi, ai) in pairs {
        ordered.push((ai, 0, bi));
    }
    for ai in loose {
        ordered.push((ai, 1, ai));
    }
    ordered.sort_by_key(|x| x.0);
    let mut rows: Vec<Value> = Vec::new();
    for (ai, kind, bi) in ordered {
        if kind == 0 {
            rows.push(make_line(Some(&bl[bi]), Some(&al[ai])));
        } else {
            rows.push(make_line(None, Some(&al[ai])));
        }
    }
    for (bi, b) in bl.iter().enumerate() {
        if !used[bi] {
            rows.push(make_line(Some(b), None));
        }
    }
    let mut money = 0.0f64;
    let mut added = 0usize;
    let mut gone = 0usize;
    let mut changed = 0usize;
    let mut same = 0usize;
    let mut units: Vec<(String, f64)> = Vec::new();
    for r in &rows {
        let st = jv::str(r.get("status")).unwrap_or("");
        match st {
            "new" => added = added.saturating_add(1),
            "gone" => gone = gone.saturating_add(1),
            "changed" => changed = changed.saturating_add(1),
            _ => same = same.saturating_add(1),
        }
        if let Some(mv) = r.get("money").and_then(Value::as_f64) {
            money += mv;
        }
        let kind = jv::str(r.get("kind")).unwrap_or("");
        if kind == "item" || kind == "condition" {
            let unit = jv::str(r.get("unit")).unwrap_or("").to_string();
            let d = jv::num(r.get("diff")).unwrap_or(0.0);
            if let Some(e) = units.iter_mut().find(|(u, _)| *u == unit) {
                e.1 += d;
            } else {
                units.push((unit, d));
            }
        }
    }
    let by_unit: Vec<Value> = units.iter().filter(|(_, v)| v.abs() > EPS).map(|(u, v)| json!({ "unit": u, "diff": n(*v) })).collect();
    let shown: Vec<Value> =
        if hide_unchanged { rows.iter().filter(|r| jv::str(r.get("status")) != Some("same")).cloned().collect() } else { rows.clone() };
    let mut totals = Map::new();
    totals.insert("money".into(), n(money));
    totals.insert("moneyBefore".into(), n(fin_of(before.get("total")).unwrap_or(0.0)));
    totals.insert("moneyAfter".into(), n(fin_of(after.get("total")).unwrap_or(0.0)));
    totals.insert("added".into(), n(added as f64));
    totals.insert("gone".into(), n(gone as f64));
    totals.insert("changed".into(), n(changed as f64));
    totals.insert("same".into(), n(same as f64));
    totals.insert("byUnit".into(), Value::Array(by_unit));
    let rev = |x: &Value| json!({ "label": jv::str(x.get("label")).unwrap_or(""), "when": jv::str(x.get("when")).unwrap_or("") });
    let mut out = Map::new();
    out.insert("lines".into(), Value::Array(rows.clone()));
    out.insert("shown".into(), Value::Array(shown));
    out.insert("totals".into(), Value::Object(totals));
    out.insert("before".into(), rev(before));
    out.insert("after".into(), rev(after));
    Value::Object(out)
}

/// `s(v, n)`: a string only, control characters to space, cut to n.
fn sv(v: Option<&Value>, max: usize) -> String {
    match v {
        Some(Value::String(x)) => {
            let cleaned: String = x.chars().map(|c| if (c as u32) < 0x20 { ' ' } else { c }).collect();
            cc_m3d::js::slice16(&cleaned, max)
        }
        _ => String::new(),
    }
}

fn clean_line(l: &Value) -> Option<Value> {
    let o = l.as_object()?;
    let qty = fin_of(o.get("qty"))?;
    if qty.abs() > 1e15 {
        return None;
    }
    let total = fin_of(o.get("total"))?;
    if total.abs() > 1e15 {
        return None;
    }
    let kind0 = jv::str(o.get("kind")).unwrap_or("item");
    let kind = if ["item", "condition", "component", "subcontract"].contains(&kind0) { kind0 } else { "item" };
    let mut m = Map::new();
    m.insert("key".into(), s(sv(o.get("key"), 120)));
    m.insert("name".into(), s(sv(o.get("name"), 200)));
    m.insert("unit".into(), s(sv(o.get("unit"), 20)));
    m.insert("qty".into(), n(q6(qty)));
    m.insert("total".into(), n(round(total)));
    m.insert("rated".into(), Value::Bool(o.get("rated") == Some(&Value::Bool(true))));
    m.insert("kind".into(), s(kind));
    m.insert("item".into(), s(sv(o.get("item"), 40)));
    if o.get("owner").is_some_and(|x| jv::truthy(Some(x))) {
        m.insert("owner".into(), s(sv(o.get("owner"), 200)));
    }
    if o.get("cond").is_some_and(|x| jv::truthy(Some(x))) {
        m.insert("cond".into(), s(sv(o.get("cond"), 20)));
    }
    Some(Value::Object(m))
}

fn clean_rev(r: Option<&Value>) -> Value {
    match r.and_then(Value::as_object) {
        Some(o) => json!({ "name": sv(o.get("name"), 200), "file": sv(o.get("file"), 255), "date": sv(o.get("date"), 40) }),
        None => json!({ "name": "", "file": "", "date": "" }),
    }
}

/// The record the project file keeps after a takeoff is moved onto a revised sheet; None when it is not a good one.
pub fn clean_qchg(raw: &Value) -> Option<Value> {
    let o = raw.as_object()?;
    let before = o.get("before")?.as_object()?;
    let lines_in = before.get("lines")?.as_array()?;
    let mut lines: Vec<Value> = Vec::new();
    for l in lines_in.iter().take(MAX_LINES) {
        if let Some(c) = clean_line(l) {
            lines.push(c);
        }
    }
    if lines.is_empty() {
        return None;
    }
    let total = fin_of(before.get("total")).map_or(0.0, round);
    let mut b = Map::new();
    b.insert("label".into(), s(sv(before.get("label"), 200)));
    b.insert("when".into(), s(sv(before.get("when"), 40)));
    b.insert("total".into(), n(total));
    b.insert("lines".into(), Value::Array(lines));
    let mut out = Map::new();
    out.insert("at".into(), s(sv(o.get("at"), 40)));
    out.insert("before".into(), Value::Object(b));
    out.insert("old".into(), clean_rev(o.get("old")));
    out.insert("now".into(), clean_rev(o.get("now")));
    Some(Value::Object(out))
}
