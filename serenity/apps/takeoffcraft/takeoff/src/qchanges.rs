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

// ---- the table in files: CSV and worksheet rows (changesCsv, changesRows) ----

const W0: [(&str, &str); 23] = [
    ("title", "Quantity changes"),
    ("from", "From"),
    ("to", "To"),
    ("item", "Item"),
    ("status", "Status"),
    ("unit", "Unit"),
    ("before", "Before"),
    ("now", "Now"),
    ("diff", "Difference"),
    ("pct", "Percent"),
    ("money", "Money difference"),
    ("st_new", "New"),
    ("st_gone", "Gone"),
    ("st_changed", "Changed"),
    ("st_same", "Unchanged"),
    ("net", "Net change"),
    ("netmoney", "Net change in money"),
    ("netunit", "Net change in {unit}"),
    ("counts", "Items"),
    ("counts_text", "{added} new, {gone} gone, {changed} changed, {same} unchanged"),
    ("worked", "Worked out"),
    ("totalbefore", "Estimate total before"),
    ("totalafter", "Estimate total now"),
];
const W_EXTRA: [(&str, &str); 2] = [("part", "{owner}: {name}"), ("cond", "{name} ({type})")];

/// The word table: the defaults with the caller's `words` laid over.
fn words(info: &Value) -> std::collections::HashMap<String, String> {
    let mut w: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for (k, v) in W0.iter().chain(W_EXTRA.iter()) {
        w.insert((*k).to_string(), (*v).to_string());
    }
    if let Some(o) = info.get("words").and_then(Value::as_object) {
        for (k, v) in o {
            if let Some(x) = v.as_str() {
                w.insert(k.clone(), x.to_string());
            }
        }
    }
    w
}

/// `fill(text, o)`: `{name}` → the value, a missing name → empty.
fn fill_words(text: &str, vars: &[(&str, String)]) -> String {
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars.get(i) == Some(&'{') {
            let mut j = i + 1;
            let mut name = String::new();
            while let Some(c) = chars.get(j) {
                if *c == '}' {
                    break;
                }
                if c.is_ascii_alphanumeric() || *c == '_' {
                    name.push(*c);
                    j += 1;
                } else {
                    name.clear();
                    break;
                }
            }
            if !name.is_empty() && chars.get(j) == Some(&'}') {
                out.push_str(&vars.iter().find(|(k, _)| *k == name).map_or(String::new(), |(_, v)| v.clone()));
                i = j + 1;
                continue;
            }
        }
        if let Some(c) = chars.get(i) {
            out.push(*c);
        }
        i += 1;
    }
    out
}

fn wget(w: &std::collections::HashMap<String, String>, k: &str) -> String {
    w.get(k).cloned().unwrap_or_else(|| k.to_string())
}

fn num2(v: Option<&Value>) -> Value {
    match v.and_then(Value::as_f64) {
        Some(x) => n(crate::units::round_to(x, 2)),
        None => s(""),
    }
}

fn dollars_num(c: Option<f64>) -> String {
    match c {
        None => String::new(),
        Some(x) => {
            let x = if x == 0.0 { 0.0 } else { x / 100.0 };
            format!("{x:.2}")
        }
    }
}

fn plain_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(x)) => jv::num_str(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(x) => jv::to_string(Some(x)),
    }
}

fn rev_text(rev: Option<&Value>) -> String {
    let r = rev.and_then(Value::as_object);
    let mut parts: Vec<String> = Vec::new();
    for k in ["name", "date"] {
        let x = r.and_then(|o| o.get(k)).map_or(String::new(), |v| plain_text(Some(v)));
        if !x.is_empty() {
            parts.push(x);
        }
    }
    parts.join(", ")
}

/// The rows the table is made of.
pub struct Table {
    pub w: std::collections::HashMap<String, String>,
    pub head: Vec<Value>,
    pub body: Vec<Vec<Value>>,
    pub foot: Vec<Vec<Value>>,
    pub top: Vec<Vec<Value>>,
}

/// `table(d, info)`.
pub fn table(d: &Value, info: &Value) -> Table {
    let w = words(info);
    let shown = d.get("shown").and_then(Value::as_array).cloned().unwrap_or_default();
    let totals = d.get("totals").cloned().unwrap_or(Value::Null);
    let currency = jv::str(info.get("currency")).unwrap_or("").trim().to_string();
    let head = vec![
        s(wget(&w, "item")),
        s(wget(&w, "status")),
        s(wget(&w, "unit")),
        s(wget(&w, "before")),
        s(wget(&w, "now")),
        s(wget(&w, "diff")),
        s(wget(&w, "pct")),
        s(format!("{}{}", wget(&w, "money"), if currency.is_empty() { String::new() } else { format!(" ({currency})") })),
    ];
    let mut body: Vec<Vec<Value>> = Vec::new();
    for r in &shown {
        let name = {
            let nm = jv::str(r.get("name")).unwrap_or("").to_string();
            if jv::str(r.get("kind")) == Some("component") {
                fill_words(&wget(&w, "part"), &[("owner", jv::str(r.get("owner")).unwrap_or("").to_string()), ("name", nm)])
            } else {
                nm
            }
        };
        let st = jv::str(r.get("status")).unwrap_or("");
        let st_word = wget(&w, &format!("st_{st}"));
        let pct = r.get("pct").and_then(Value::as_f64).map_or(Value::String(String::new()), |x| n(crate::units::round_to(x, 1)));
        body.push(vec![
            s(name),
            s(st_word),
            s(jv::str(r.get("unit")).unwrap_or("")),
            num2(r.get("before")),
            num2(r.get("now")),
            num2(r.get("diff")),
            pct,
            s(dollars_num(r.get("money").and_then(Value::as_f64))),
        ]);
    }
    let mut foot: Vec<Vec<Value>> = Vec::new();
    let mut money_row = vec![s(wget(&w, "netmoney"))];
    for _ in 0..6 {
        money_row.push(s(""));
    }
    money_row.push(s(dollars_num(totals.get("money").and_then(Value::as_f64))));
    foot.push(money_row);
    if let Some(bu) = totals.get("byUnit").and_then(Value::as_array) {
        for u in bu {
            let unit = jv::str(u.get("unit")).unwrap_or("").to_string();
            foot.push(vec![
                s(fill_words(&wget(&w, "netunit"), &[("unit", unit.clone())])),
                s(""),
                s(unit),
                s(""),
                s(""),
                num2(u.get("diff")),
                s(""),
                s(""),
            ]);
        }
    }
    let counts_text = fill_words(
        &wget(&w, "counts_text"),
        &[
            ("added", plain_text(totals.get("added"))),
            ("gone", plain_text(totals.get("gone"))),
            ("changed", plain_text(totals.get("changed"))),
            ("same", plain_text(totals.get("same"))),
        ],
    );
    foot.push(vec![s(wget(&w, "counts")), s(counts_text), s(""), s(""), s(""), s(""), s(""), s("")]);
    foot.push(vec![
        s(wget(&w, "totalbefore")),
        s(""),
        s(""),
        s(""),
        s(""),
        s(""),
        s(""),
        s(dollars_num(totals.get("moneyBefore").and_then(Value::as_f64))),
    ]);
    foot.push(vec![
        s(wget(&w, "totalafter")),
        s(""),
        s(""),
        s(""),
        s(""),
        s(""),
        s(""),
        s(dollars_num(totals.get("moneyAfter").and_then(Value::as_f64))),
    ]);
    let mut top: Vec<Vec<Value>> = Vec::new();
    top.push(vec![s(wget(&w, "title")), s(jv::str(info.get("title")).unwrap_or(""))]);
    top.push(vec![s(wget(&w, "from")), s(rev_text(info.get("from")))]);
    top.push(vec![s(wget(&w, "to")), s(rev_text(info.get("to")))]);
    if let Some(x) = info.get("worked").and_then(Value::as_str) {
        if !x.is_empty() {
            top.push(vec![s(wget(&w, "worked")), s(x)]);
        }
    }
    Table { w, head, body, foot, top }
}

fn csv_cell(v: &Value) -> String {
    let x = plain_text(Some(v));
    let special = x.contains(',') || x.contains('"') || x.contains('\n') || x.contains('\r');
    let first = x.chars().next();
    let injection = first.is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t'));
    let plain_num = {
        let t = x.strip_prefix('+').or_else(|| x.strip_prefix('-')).unwrap_or(&x);
        let mut parts = t.split('.');
        let a = parts.next().unwrap_or("");
        let b = parts.next();
        !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.is_none_or(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_digit()))
    };
    if special || (injection && !plain_num) { format!("\"{}\"", x.replace('"', "\"\"")) } else { x }
}

/// `changesCsv(d, info)`: the table as a CSV file, CRLF line ends.
pub fn changes_csv(d: &Value, info: &Value) -> String {
    let t = table(d, info);
    let mut lines: Vec<String> = Vec::new();
    for r in &t.top {
        lines.push(r.iter().map(csv_cell).collect::<Vec<_>>().join(","));
    }
    lines.push(String::new());
    lines.push(t.head.iter().map(csv_cell).collect::<Vec<_>>().join(","));
    for r in &t.body {
        lines.push(r.iter().map(csv_cell).collect::<Vec<_>>().join(","));
    }
    for r in &t.foot {
        lines.push(r.iter().map(csv_cell).collect::<Vec<_>>().join(","));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

fn cell_v(v: &Value, style: &str) -> Value {
    json!({ "v": v, "s": style })
}

/// `changesRows(d, info)`: worksheet rows for the XLSX writer (cells: null | text | number | { v, s }).
pub fn changes_rows(d: &Value, info: &Value) -> Value {
    let t = table(d, info);
    let mut rows: Vec<Value> = Vec::new();
    for r in &t.top {
        rows.push(Value::Array(vec![cell_v(r.first().unwrap_or(&Value::Null), "bold"), r.get(1).cloned().unwrap_or(Value::Null)]));
    }
    rows.push(Value::Array(Vec::new()));
    rows.push(Value::Array(t.head.iter().map(|h| cell_v(h, "head")).collect()));
    let shown = d.get("shown").and_then(Value::as_array).cloned().unwrap_or_default();
    for (i, r) in shown.iter().enumerate() {
        let x = t.body.get(i).cloned().unwrap_or_default();
        let get = |k: usize| x.get(k).cloned().unwrap_or(Value::Null);
        let numcell = |v: Value| {
            if v.as_str() == Some("") { Value::Null } else { cell_v(&v, "qty") }
        };
        let money = r.get("money").and_then(Value::as_f64).map_or(Value::Null, |m| cell_v(&n(m / 100.0), "money"));
        rows.push(Value::Array(vec![
            get(0),
            get(1),
            get(2),
            numcell(get(3)),
            numcell(get(4)),
            numcell(get(5)),
            if get(6).as_str() == Some("") { Value::Null } else { get(6) },
            money,
        ]));
    }
    rows.push(Value::Array(Vec::new()));
    for f in &t.foot {
        let get = |k: usize| f.get(k).cloned().unwrap_or(Value::Null);
        let p_num = |v: &Value| -> Value {
            let t = plain_text(Some(v));
            if t.is_empty() { Value::Null } else { cell_v(&v, "qty") }
        };
        let p_money = |v: &Value| -> Value {
            let t = plain_text(Some(v));
            if t.is_empty() {
                Value::Null
            } else {
                let x = t.parse::<f64>().unwrap_or(f64::NAN);
                cell_v(&n(x), "boldMoney")
            }
        };
        let f1 = {
            let v = get(1);
            if plain_text(Some(&v)).is_empty() { Value::Null } else { v }
        };
        let f2 = {
            let v = get(2);
            if plain_text(Some(&v)).is_empty() { Value::Null } else { v }
        };
        rows.push(Value::Array(vec![
            cell_v(&get(0), "bold"),
            f1,
            f2,
            Value::Null,
            Value::Null,
            p_num(&get(5)),
            Value::Null,
            p_money(&get(7)),
        ]));
    }
    Value::Array(rows)
}
