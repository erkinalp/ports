//! `report/calc.js` — IND.5: the clause-traced engineering report kit, shared by every engine (one library, no app name
//! in it).
//!
//! A calculation report is plain data, checked here and rendered to Markdown or HTML:
//!   { format, version, id?, title, engine: {id, version}, inputs: [{name, symbol, value, unit}],
//!     equations: [{id, text, clause}], results: [{name, symbol, value, unit, equation, clause, limit?: {op, value},
//!     pass?}], revisions: [{rev, date, by, change}] }
//!
//! Rules that make a report a clause trace: every input has a unit ('-' when dimensionless); every equation names the
//! clause or source it comes from; every result names the equation it came from, and that equation exists; a limit is
//! compared here (the engine does not decide pass or fail alone); a result that fails its limit becomes a problem in the
//! shared Problems shape, so the same report lists it in the panel and on the page. The revision block needs one entry.
//! The signature line is printed on every report and is left blank: the engineer of record signs it, never the tool.
//!
//!   meets(value, limit) → bool | null
//!   validate(r) → { ok, errors[] }
//!   problems_of(r) → the failing results in the shared problems shape
//!   to_markdown(r) → String (Err when not valid)   ·   to_html(r) → String (Err when not valid)

use crate::js::{num_to_string, to_js_string, truthy};
use serde_json::{Value, json};

pub const FORMAT: &str = "cadcraft-calc-report";
pub const VERSION: f64 = 1.0;

pub const ENGINEER_LINE: &str =
    "Engineer of record: ______________________________   License or registration no.: ____________________   Date: ____________";

pub const DISCLAIMER: &str = "This calculation was made with a general-purpose design tool built from published textbook engineering. It is not a certified design and is not legal advice. The engineer of record checks every input, equation and clause against the code that applies to the job before relying on it, and signs above. No representation is made that the result is fit for any purpose.";

const OPS: [&str; 4] = ["<=", ">=", "<", ">"];

fn is_num(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

fn is_str(v: Option<&Value>, max: usize) -> bool {
    match v {
        Some(Value::String(s)) => !s.trim().is_empty() && len16(s) <= max,
        _ => false,
    }
}

fn is_date(v: Option<&Value>) -> bool {
    let Some(Value::String(s)) = v else { return false };
    let b = s.as_bytes();
    b.len() == 10
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5].is_ascii_digit()
        && b[6].is_ascii_digit()
        && b[7] == b'-'
        && b[8].is_ascii_digit()
        && b[9].is_ascii_digit()
}

/// `String(v)` for a template literal (missing → "undefined", null → "null").
fn tpl(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(x) => to_js_string(x),
    }
}

/// Does a value meet a limit? The only comparison a report makes.
pub fn meets(value: f64, limit: Option<&Value>) -> Option<bool> {
    let l = limit?;
    let op = l.get("op")?.as_str()?;
    if !OPS.contains(&op) {
        return None;
    }
    let lv = is_num(l.get("value"))?;
    Some(match op {
        "<=" => value <= lv,
        ">=" => value >= lv,
        "<" => value < lv,
        _ => value > lv,
    })
}

/// Check the shape and the trace. Returns { ok, errors[] }; errors name the item by its place in the report.
pub fn validate(r: &Value) -> Value {
    let mut errors: Vec<String> = Vec::new();
    let r_is_obj = r.is_object() || r.is_array();
    if !(r_is_obj && r.get("format").and_then(Value::as_str) == Some(FORMAT)) {
        errors.push(format!("format must be {FORMAT}"));
    }
    if !(r_is_obj && is_num(r.get("version")) == Some(VERSION)) {
        errors.push(format!("version must be {}", VERSION));
    }
    if !r_is_obj {
        return json!({ "ok": false, "errors": ["no report"] });
    }
    if !is_str(r.get("title"), 160) {
        errors.push("title is required (160 characters at most)".into());
    }
    let eng_ok = r.get("engine").is_some_and(|e| is_str(e.get("id"), 80) && is_str(e.get("version"), 40));
    if !eng_ok {
        errors.push("engine.id and engine.version are required".into());
    }
    let inputs = r.get("inputs").and_then(Value::as_array);
    if inputs.is_none() {
        errors.push("inputs must be a list".into());
    }
    for (i, x) in inputs.cloned().unwrap_or_default().iter().enumerate() {
        if !is_str(x.get("name"), 120) {
            errors.push(format!("inputs[{i}].name is required"));
        }
        if !is_str(x.get("unit"), 20) {
            errors.push(format!("inputs[{i}].unit is required ('-' when dimensionless)"));
        }
        if is_num(x.get("value")).is_none() && !is_str(x.get("value"), 80) {
            errors.push(format!("inputs[{i}].value must be a number or a short text"));
        }
    }
    let eqs = r.get("equations").and_then(Value::as_array);
    if eqs.is_none() {
        errors.push("equations must be a list".into());
    }
    let mut ids: Vec<String> = Vec::new();
    for (i, q) in eqs.cloned().unwrap_or_default().iter().enumerate() {
        if !is_str(q.get("id"), 60) {
            errors.push(format!("equations[{i}].id is required"));
        }
        let qid = tpl(q.get("id"));
        if ids.iter().any(|x| *x == qid) {
            errors.push(format!("equations[{i}].id {qid} is used twice"));
        }
        ids.push(qid);
        if !is_str(q.get("text"), 400) {
            errors.push(format!("equations[{i}].text is required"));
        }
        if !is_str(q.get("clause"), 200) {
            errors.push(format!("equations[{i}] must name its clause or source"));
        }
    }
    let results = r.get("results").and_then(Value::as_array);
    if results.is_none_or(|a| a.is_empty()) {
        errors.push("results must be a non-empty list".into());
    }
    for (i, x) in results.cloned().unwrap_or_default().iter().enumerate() {
        if !is_str(x.get("name"), 120) {
            errors.push(format!("results[{i}].name is required"));
        }
        if is_num(x.get("value")).is_none() {
            errors.push(format!("results[{i}].value must be a finite number"));
        }
        if !is_str(x.get("unit"), 20) {
            errors.push(format!("results[{i}].unit is required ('-' when dimensionless)"));
        }
        let eq = x.get("equation");
        if !(is_str(eq, 60) && eq.and_then(Value::as_str).is_some_and(|s| ids.iter().any(|id| id == s))) {
            errors.push(format!("results[{i}] must name an equation in the report"));
        }
        if let Some(l) = x.get("limit") {
            if meets(0.0, Some(l)).is_none() {
                errors.push(format!("results[{i}].limit needs op (<=, >=, <, >) and a number"));
            }
        }
        if let Some(pass) = x.get("pass") {
            if let Some(l) = x.get("limit").filter(|v| truthy(Some(v))) {
                let m = is_num(x.get("value")).and_then(|v| meets(v, Some(l)));
                let same = match (pass.as_bool(), m) {
                    (Some(b), Some(mb)) => b == mb,
                    _ => false,
                };
                if !same {
                    errors.push(format!("results[{i}].pass disagrees with its limit"));
                }
            }
        }
    }
    let revs = r.get("revisions").and_then(Value::as_array);
    if revs.is_none_or(|a| a.is_empty()) {
        errors.push("revisions needs at least one entry (the revision block)".into());
    }
    for (i, v) in revs.cloned().unwrap_or_default().iter().enumerate() {
        if !is_str(v.get("rev"), 20) {
            errors.push(format!("revisions[{i}].rev is required"));
        }
        if !is_date(v.get("date")) {
            errors.push(format!("revisions[{i}].date must be YYYY-MM-DD"));
        }
        if !is_str(v.get("by"), 120) {
            errors.push(format!("revisions[{i}].by is required"));
        }
        if !is_str(v.get("change"), 300) {
            errors.push(format!("revisions[{i}].change is required"));
        }
    }
    json!({ "ok": errors.is_empty(), "errors": errors })
}

/// The results that fail their limit, as problems in the shared shape.
pub fn problems_of(r: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let results = r.get("results").and_then(Value::as_array).cloned().unwrap_or_default();
    let rid = r.get("id").filter(|v| truthy(Some(v))).cloned().unwrap_or(Value::Null);
    let rid = if truthy(Some(&rid)) { rid } else { r.get("engine").and_then(|e| e.get("id")).cloned().unwrap_or(Value::Null) };
    let eng_id = r.get("engine").and_then(|e| e.get("id")).cloned().unwrap_or(Value::Null);
    for x in &results {
        let limit = x.get("limit").filter(|v| truthy(Some(v)));
        let m: Option<bool> = match limit {
            Some(l) => is_num(x.get("value")).and_then(|v| meets(v, Some(l))),
            None => {
                if x.get("pass") == Some(&Value::Bool(false)) {
                    Some(false)
                } else {
                    None
                }
            }
        };
        if m != Some(false) {
            continue;
        }
        let id = format!("report:{}:{}:{}", tpl(Some(&rid)), tpl(x.get("equation")), tpl(x.get("symbol")));
        let lim_text = match limit {
            Some(l) => format!("{} {}", tpl(l.get("op")), tpl(l.get("value"))),
            None => "the limit".to_string(),
        };
        let text = format!(
            "{} ({}) = {} {} does not meet {} ({})",
            tpl(x.get("name")),
            tpl(x.get("symbol")),
            tpl(x.get("value")),
            tpl(x.get("unit")),
            lim_text,
            tpl(x.get("clause")),
        );
        let req = match limit {
            Some(l) => {
                json!({ "op": l.get("op").cloned().unwrap_or(Value::Null), "value": l.get("value").cloned().unwrap_or(Value::Null), "unit": x.get("unit").cloned().unwrap_or(Value::Null) })
            }
            None => Value::Null,
        };
        out.push(json!({
            "id": id,
            "code": "report.limit",
            "severity": "error",
            "msg": { "key": "report.limit", "vars": {} },
            "text": text,
            "about": [{ "kind": "report", "id": rid, "label": x.get("name").cloned().unwrap_or(Value::Null) }],
            "source": { "kind": "engine", "name": eng_id },
            "req": req,
            "found": { "value": x.get("value").cloned().unwrap_or(Value::Null), "unit": x.get("unit").cloned().unwrap_or(Value::Null) },
            "acceptable": true,
        }));
    }
    out
}

fn sym(v: Option<&Value>) -> String {
    if truthy(v) { tpl(v) } else { String::new() }
}

fn cell(v: Option<&Value>) -> String {
    let s = tpl(v);
    let s = s.replace('|', "\\|");
    s.replace("\r\n", " ").replace('\n', " ")
}

fn round_sig6(v: f64) -> f64 {
    if !v.is_finite() || v == 0.0 {
        return v;
    }
    format!("{v:.5e}").parse::<f64>().unwrap_or(v)
}

fn num6(v: Option<&Value>) -> String {
    match is_num(v) {
        Some(x) => num_to_string(round_sig6(x)),
        None => cell(v),
    }
}

fn invalid_err(r: &Value) -> Option<String> {
    let v = validate(r);
    if v.get("ok") == Some(&Value::Bool(true)) {
        return None;
    }
    let errs: Vec<String> =
        v.get("errors").and_then(Value::as_array).map(|a| a.iter().map(|x| to_js_string(x)).collect()).unwrap_or_default();
    Some(format!("report is not valid: {}", errs.join("; ")))
}

/// The report as Markdown. Assumes validate(r).ok; refuses otherwise.
pub fn to_markdown(r: &Value) -> Result<String, String> {
    if let Some(e) = invalid_err(r) {
        return Err(e);
    }
    let g = |k: &str| r.get(k).cloned().unwrap_or(Value::Null);
    let mut l: Vec<String> = Vec::new();
    l.push(format!("# {}", tpl(r.get("title"))));
    l.push(String::new());
    let idpart = match r.get("id").filter(|v| truthy(Some(v))) {
        Some(id) => format!(" · report {}", cell(Some(id))),
        None => String::new(),
    };
    l.push(format!(
        "Engine {} {}{}",
        cell(r.get("engine").and_then(|e| e.get("id"))),
        cell(r.get("engine").and_then(|e| e.get("version"))),
        idpart
    ));
    l.push(String::new());
    l.push("## Inputs".into());
    l.push(String::new());
    l.push("| Input | Symbol | Value | Unit |".into());
    l.push("|---|---|---|---|".into());
    for x in g("inputs").as_array().cloned().unwrap_or_default() {
        l.push(format!(
            "| {} | {} | {} | {} |",
            cell(x.get("name")),
            sym(x.get("symbol")).as_str(),
            num6(x.get("value")),
            cell(x.get("unit"))
        ));
    }
    l.push(String::new());
    l.push("## Equations".into());
    l.push(String::new());
    for q in g("equations").as_array().cloned().unwrap_or_default() {
        l.push(format!("- **{}** {} — {}", cell(q.get("id")), cell(q.get("text")), cell(q.get("clause"))));
    }
    l.push(String::new());
    l.push("## Results".into());
    l.push(String::new());
    l.push("| Result | Symbol | Value | Unit | Equation | Clause | Limit | Meets |".into());
    l.push("|---|---|---|---|---|---|---|---|".into());
    for x in g("results").as_array().cloned().unwrap_or_default() {
        let lim = match x.get("limit").filter(|v| truthy(Some(v))) {
            Some(lm) => format!("{} {}", tpl(lm.get("op")), num6(lm.get("value"))),
            None => String::new(),
        };
        let m = match x.get("limit").filter(|v| truthy(Some(v))) {
            Some(lm) => {
                if is_num(x.get("value")).and_then(|v| meets(v, Some(lm))) == Some(true) {
                    "yes"
                } else {
                    "no"
                }
            }
            None => "",
        };
        l.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            cell(x.get("name")),
            sym(x.get("symbol")).as_str(),
            num6(x.get("value")),
            cell(x.get("unit")),
            cell(x.get("equation")),
            cell(x.get("clause")),
            cell(Some(&Value::String(lim))),
            m
        ));
    }
    let probs = problems_of(r);
    l.push(String::new());
    l.push("## Checks".into());
    l.push(String::new());
    if probs.is_empty() {
        l.push("Every result with a limit meets it.".into());
    } else {
        l.push(probs.iter().map(|p| format!("- Does not meet: {}", cell(p.get("text")))).collect::<Vec<_>>().join("\n"));
    }
    l.push(String::new());
    l.push("## Revisions".into());
    l.push(String::new());
    l.push("| Rev | Date | By | Change |".into());
    l.push("|---|---|---|---|".into());
    for x in g("revisions").as_array().cloned().unwrap_or_default() {
        l.push(format!("| {} | {} | {} | {} |", cell(x.get("rev")), cell(x.get("date")), cell(x.get("by")), cell(x.get("change"))));
    }
    l.push(String::new());
    l.push("---".into());
    l.push(String::new());
    l.push(ENGINEER_LINE.into());
    l.push(String::new());
    l.push(DISCLAIMER.into());
    l.push(String::new());
    Ok(l.join("\n"))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

fn rows(head: &[&str], body: &[Vec<String>]) -> String {
    let mut out = String::from("<table><thead><tr>");
    for h in head {
        out.push_str(&format!("<th>{}</th>", esc(h)));
    }
    out.push_str("</tr></thead><tbody>");
    for b in body {
        out.push_str("<tr>");
        for c in b {
            out.push_str(&format!("<td>{}</td>", esc(c)));
        }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table>");
    out
}

/// The report as one self-contained HTML document (every value escaped). Assumes validate(r).ok; refuses otherwise.
pub fn to_html(r: &Value) -> Result<String, String> {
    if let Some(e) = invalid_err(r) {
        return Err(e);
    }
    let results_v = r.get("results").and_then(Value::as_array).cloned().unwrap_or_default();
    let inputs_v = r.get("inputs").and_then(Value::as_array).cloned().unwrap_or_default();
    let eqs_v = r.get("equations").and_then(Value::as_array).cloned().unwrap_or_default();
    let revs_v = r.get("revisions").and_then(Value::as_array).cloned().unwrap_or_default();
    let probs = problems_of(r);
    let mut s = String::new();
    let title = esc(&tpl(r.get("title")));
    s.push_str(&format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>{title}</title><body><h1>{title}</h1><p>Engine {} {}",
        esc(&cell(r.get("engine").and_then(|e| e.get("id")))),
        esc(&cell(r.get("engine").and_then(|e| e.get("version"))))
    ));
    if r.get("id").is_some_and(|v| truthy(Some(v))) {
        s.push_str(&format!(" · report {}", esc(&tpl(r.get("id")))));
    }
    s.push_str("</p><h2>Inputs</h2>");
    let input_rows: Vec<Vec<String>> =
        inputs_v.iter().map(|x| vec![tpl(x.get("name")), sym(x.get("symbol")), num6(x.get("value")), tpl(x.get("unit"))]).collect();
    s.push_str(&rows(&["Input", "Symbol", "Value", "Unit"], &input_rows));
    s.push_str("<h2>Equations</h2><ul>");
    for q in &eqs_v {
        s.push_str(&format!(
            "<li><strong>{}</strong> {} — {}</li>",
            esc(&tpl(q.get("id"))),
            esc(&tpl(q.get("text"))),
            esc(&tpl(q.get("clause")))
        ));
    }
    s.push_str("</ul><h2>Results</h2>");
    let result_rows: Vec<Vec<String>> = results_v
        .iter()
        .map(|x| {
            let lim = match x.get("limit").filter(|v| truthy(Some(v))) {
                Some(lm) => format!("{} {}", tpl(lm.get("op")), num6(lm.get("value"))),
                None => String::new(),
            };
            let m = match x.get("limit").filter(|v| truthy(Some(v))) {
                Some(lm) => {
                    if is_num(x.get("value")).and_then(|v| meets(v, Some(lm))) == Some(true) {
                        "yes"
                    } else {
                        "no"
                    }
                }
                None => "",
            };
            vec![
                tpl(x.get("name")),
                sym(x.get("symbol")),
                num6(x.get("value")),
                tpl(x.get("unit")),
                tpl(x.get("equation")),
                tpl(x.get("clause")),
                lim,
                m.to_string(),
            ]
        })
        .collect();
    s.push_str(&rows(&["Result", "Symbol", "Value", "Unit", "Equation", "Clause", "Limit", "Meets"], &result_rows));
    s.push_str("<h2>Checks</h2>");
    if probs.is_empty() {
        s.push_str("<p>Every result with a limit meets it.</p>");
    } else {
        s.push_str("<ul>");
        for p in &probs {
            s.push_str(&format!("<li>Does not meet: {}</li>", esc(&tpl(p.get("text")))));
        }
        s.push_str("</ul>");
    }
    s.push_str("<h2>Revisions</h2>");
    let rev_rows: Vec<Vec<String>> =
        revs_v.iter().map(|x| vec![cell(x.get("rev")), cell(x.get("date")), cell(x.get("by")), cell(x.get("change"))]).collect();
    s.push_str(&rows(&["Rev", "Date", "By", "Change"], &rev_rows));
    s.push_str(&format!("<hr><p>{}</p><p>{}</p></body></html>\n", esc(ENGINEER_LINE), esc(DISCLAIMER)));
    Ok(s)
}
