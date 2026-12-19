//! `permit.js` — the likely review comments of BimCraft's permit package (EG.44, bim_PART_2) as MarkupCraft notes (0.8
//! round 3, markup_PART_3). DOM-free. The package's `01-review-comments.csv` has the columns kind, where, rule,
//! clause, required, found, source, comment, what to do; kind is fail | heads-up | question | problem. Each row becomes
//! a note on the chosen sheet in a column down its left margin (the CSV has no place on the sheet: a person moves each
//! note to the spot it is about), status Open, with the rule, clause, required and found in the text and what to do in
//! the comment.
//!
//!   parse_csv(text) → [[cell]]                     RFC 4180 (quotes, doubled quotes, line breaks inside quotes); a
//!                                                  leading ' on a cell (formula guard) is dropped
//!   comments_from_csv(text) → { comments, bad }
//!   permit_notes(comments, { sheet, view, author, step, words }) → [fields]

use crate::js::slice16;

fn clean(v: &str, n: usize) -> String {
    let replaced: String = v
        .chars()
        .map(|c| {
            let u = c as u32;
            if u <= 0x08 || u == 0x0b || u == 0x0c || (0x0e..=0x1f).contains(&u) || u == 0x7f { ' ' } else { c }
        })
        .collect();
    slice16(replaced.trim(), n)
}

/// RFC 4180 (quotes, doubled quotes, line breaks inside quotes); a leading `'` on a cell (formula guard) is dropped.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let s: String = text.strip_prefix('\u{feff}').map_or_else(|| text.to_string(), str::to_string);
    let chars: Vec<char> = s.chars().collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut q = false;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if q {
            if c == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    cell.push('"');
                    i += 1;
                } else {
                    q = false;
                }
            } else {
                cell.push(c);
            }
            i += 1;
            continue;
        }
        if c == '"' {
            q = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut cell));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            row.push(std::mem::take(&mut cell));
            if row.iter().any(|x| !x.is_empty()) {
                rows.push(std::mem::take(&mut row));
            }
            row.clear();
        } else {
            cell.push(c);
        }
        i += 1;
    }
    row.push(cell);
    if row.iter().any(|x| !x.is_empty()) {
        rows.push(row);
    }
    rows.iter()
        .map(|r| {
            r.iter()
                .map(|x| {
                    let cs: Vec<char> = x.chars().collect();
                    if cs.len() >= 2 && cs[0] == '\'' && matches!(cs[1], '=' | '+' | '-' | '@') {
                        cs[1..].iter().collect()
                    } else {
                        x.clone()
                    }
                })
                .collect()
        })
        .collect()
}

const KINDS: [&str; 4] = ["fail", "heads-up", "question", "problem"];

/// `commentsFromCsv(text)`: the review comments, cleaned; rows whose kind or comment is not there count in `bad`.
pub fn comments_from_csv(text: &str) -> serde_json::Value {
    use serde_json::{Map, Value, json};
    let mut rows = parse_csv(text);
    let head: Vec<String> = if rows.is_empty() { Vec::new() } else { rows.remove(0) }.iter().map(|h| clean(h, 40).to_lowercase()).collect();
    let col = |n: &str| -> Option<usize> { head.iter().position(|h| h == n) };
    let ix = |n: &str| col(n);
    let (ik, ic) = (ix("kind"), ix("comment"));
    if ik.is_none() || ic.is_none() {
        return json!({ "comments": [], "bad": rows.len() });
    }
    let mut comments: Vec<Value> = Vec::new();
    let mut bad: usize = 0;
    for r in rows.iter().take(2000) {
        let g = |k: &str, n: usize| -> String {
            match ix(k) {
                Some(i) => clean(r.get(i).map(String::as_str).unwrap_or(""), n),
                None => String::new(),
            }
        };
        let kind = g("kind", 20).to_lowercase();
        let comment = g("comment", 1000);
        if !KINDS.contains(&kind.as_str()) || comment.is_empty() {
            bad = bad.saturating_add(1);
            continue;
        }
        let mut m = Map::new();
        m.insert("kind".into(), Value::from(kind));
        m.insert("where".into(), Value::from(g("where", 120)));
        m.insert("rule".into(), Value::from(g("rule", 160)));
        m.insert("clause".into(), Value::from(g("clause", 80)));
        m.insert("required".into(), Value::from(g("required", 80)));
        m.insert("found".into(), Value::from(g("found", 80)));
        m.insert("source".into(), Value::from(g("source", 200)));
        m.insert("comment".into(), Value::from(comment));
        m.insert("fix".into(), Value::from(g("what to do", 600)));
        comments.push(Value::Object(m));
    }
    json!({ "comments": comments, "bad": bad })
}

fn truthy(v: Option<&serde_json::Value>) -> bool {
    crate::js::truthy(v)
}

/// `permitNotes(comments, { sheet, view, author, step, words })`: one note field per comment down the left margin.
/// `words` = the page's translated words { fail, 'heads-up', question, problem, needs, found, subject }.
#[allow(clippy::too_many_arguments)]
pub fn permit_notes(
    comments: &[serde_json::Value],
    sheet: Option<&str>,
    view: Option<[f64; 4]>,
    author: &str,
    step: f64,
    words: Option<&serde_json::Value>,
) -> Vec<serde_json::Value> {
    use serde_json::{Map, Value, json};
    let mut w: Vec<(String, String)> = vec![
        ("fail".into(), "Fails".into()),
        ("heads-up".into(), "Heads-up".into()),
        ("question".into(), "Question".into()),
        ("problem".into(), "Check".into()),
        ("needs".into(), "needs".into()),
        ("found".into(), "found".into()),
        ("subject".into(), "Permit review".into()),
    ];
    if let Some(wo) = words.and_then(Value::as_object) {
        for (k, v) in wo {
            if let Some(slot) = w.iter_mut().find(|(key, _)| key == k) {
                slot.1 = match v {
                    Value::String(x) => x.clone(),
                    x => crate::js::to_js_string(x),
                };
            }
        }
    }
    let wv = |k: &str| -> String { w.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone()).unwrap_or_default() };
    let [x0, _, _, y1] = view.unwrap_or([0.0, 0.0, 612.0, 792.0]);
    comments
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let s = |k: &str| -> String { c.get(k).and_then(Value::as_str).unwrap_or("").to_string() };
            let (kind, rule, where_, clause, required, found, comment, fix) =
                (s("kind"), s("rule"), s("where"), s("clause"), s("required"), s("found"), s("comment"), s("fix"));
            let head_parts: Vec<String> = [wv(&kind), if rule.is_empty() { where_.clone() } else { rule.clone() }]
                .into_iter()
                .filter(|x| truthy(Some(&Value::String(x.clone()))))
                .collect();
            let cite_parts: Vec<String> = [
                clause.clone(),
                if !required.is_empty() { format!("{} {}", wv("needs"), required) } else { String::new() },
                if !found.is_empty() { format!("{} {}", wv("found"), found) } else { String::new() },
                if !where_.is_empty() && !rule.is_empty() { where_.clone() } else { String::new() },
            ]
            .into_iter()
            .filter(|x| truthy(Some(&Value::String(x.clone()))))
            .collect();
            let text_parts: Vec<String> =
                [head_parts.join(": "), comment].into_iter().filter(|x| truthy(Some(&Value::String(x.clone())))).collect();
            let cite = cite_parts.join(", ");
            let mut text = text_parts.join(". ");
            if !cite.is_empty() {
                text.push_str(&format!(" ({cite})"));
            }
            let mut m = Map::new();
            m.insert("sheet".into(), sheet.map_or(Value::Null, Value::from));
            m.insert("type".into(), Value::from("note"));
            m.insert("pts".into(), json!([[x0 + 24.0, y1 - 24.0 - (i as f64) * step]]));
            m.insert("author".into(), Value::from(author));
            m.insert("text".into(), Value::from(text));
            m.insert("comment".into(), Value::from(if fix.is_empty() { String::new() } else { fix }));
            m.insert("subject".into(), Value::from(wv("subject")));
            m.insert("status".into(), Value::from("Open"));
            Value::Object(m)
        })
        .collect()
}
