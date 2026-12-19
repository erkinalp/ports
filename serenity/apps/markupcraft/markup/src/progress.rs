//! `progress-marks.js` — site progress from drone flights and scans as notes on a sheet (MarkupCraft 0.8 EG.39, the
//! MarkupCraft half; the engine is CivilCraft's progress.js and the file is the survey rows CivilCraft keeps in its
//! project, `state.progress`: { date, label, pct, remainingCut, remainingFill, overCut, overFill, stockpile, dig,
//! within, covered } per survey, volumes in cubic metres).
//!
//!   progress_from_json(text) → { rows, bad }   accepts the array itself, { progress: [...] } or CivilCraft's project json
//!   progress_notes(rows, { sheet, view, author, words, step }) → [fields]   one note per survey, newest at the top of a
//!                                             column down the left margin
//!   progress_line(row, words) → text            "2026-10-20, drone flight: 42 % done; left to cut 1,200 m³ …"

use crate::js::{num_to_string, round as js_round, slice16, to_js_string};
use serde_json::{Map, Value, json};

fn plain(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(x)) => num_to_string(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(x) => to_js_string(x),
    }
}

fn fin(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(x)) => x.as_f64().filter(|x| x.is_finite()),
        _ => None,
    }
}

fn str_clean(v: Option<&Value>, n: usize) -> String {
    let s = plain(v);
    let replaced: String = s.chars().map(|c| if (c as u32) <= 0x1f || c == '\u{7f}' { ' ' } else { c }).collect();
    slice16(replaced.trim(), n)
}

fn date_re(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.get(4) == Some(&b'-')
        && b.get(7) == Some(&b'-')
        && b.iter().enumerate().all(|(i, c)| matches!(i, 4 | 7) || c.is_ascii_digit())
}

fn is_num_in(v: &Value, hi: f64) -> Option<f64> {
    fin(Some(v)).filter(|x| *x >= 0.0 && *x < hi)
}

/// `progressFromJson(text)`: the survey rows, cleaned field by field, newest first.
pub fn progress_from_json(text: &str) -> Value {
    let j: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return json!({ "rows": [], "bad": 1 }),
    };
    let list: Vec<Value> = if let Some(a) = j.as_array() {
        a.clone()
    } else if let Some(a) = j.get("progress").and_then(Value::as_array) {
        a.clone()
    } else if let Some(a) = j.get("state").and_then(|s| s.get("progress")).and_then(Value::as_array) {
        a.clone()
    } else {
        Vec::new()
    };
    let mut rows: Vec<Value> = Vec::new();
    let mut bad: usize = 0;
    for r in list.iter().take(400) {
        let Some(o) = r.as_object() else {
            bad = bad.saturating_add(1);
            continue;
        };
        let date = plain(o.get("date"));
        if !date_re(&date) || fin(o.get("pct")).is_none() {
            bad = bad.saturating_add(1);
            continue;
        }
        let n = |k: &str, hi: f64| -> f64 { o.get(k).and_then(|v| is_num_in(v, hi)).unwrap_or(0.0) };
        let pct = n("pct", 1000.0).min(100.0);
        let mut m = Map::new();
        m.insert("date".into(), Value::from(date));
        m.insert("label".into(), Value::from(str_clean(o.get("label"), 80)));
        m.insert("pct".into(), Value::from(pct));
        for (k, hi) in [
            ("remainingCut", 1e15),
            ("remainingFill", 1e15),
            ("overCut", 1e15),
            ("overFill", 1e15),
            ("stockpile", 1e15),
            ("dig", 1e15),
            ("within", 2.0),
        ] {
            m.insert(k.into(), Value::from(n(k, hi)));
        }
        rows.push(Value::Object(m));
    }
    rows.sort_by(|a, b| {
        let da = a.get("date").and_then(Value::as_str).unwrap_or("");
        let db = b.get("date").and_then(Value::as_str).unwrap_or("");
        db.cmp(da)
    });
    json!({ "rows": rows, "bad": bad })
}

fn num(r: &Value, k: &str) -> f64 {
    r.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// `Math.round(v).toLocaleString('en-US')`.
fn commas(v: f64) -> String {
    let n = js_round(v);
    let s = format!("{}", n as i64);
    let neg = s.starts_with('-');
    let digits = s.trim_start_matches('-');
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len().saturating_sub(i)) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if neg { format!("-{out}") } else { out }
}

fn vol(v: f64) -> String {
    format!("{} m³", commas(v))
}

/// `progressLine(r, words)`: the words for one survey. `words` = { done, cut, fill, overCut, overFill, stockpile, dig,
/// within } — the page's translated labels (English by default).
pub fn progress_line(r: &Value, words: Option<&Value>) -> String {
    let mut w: Vec<(&str, String)> = vec![
        ("done", "done".into()),
        ("cut", "left to cut".into()),
        ("fill", "left to fill".into()),
        ("overCut", "over-dug".into()),
        ("overFill", "over-filled".into()),
        ("stockpile", "stockpile off the plan".into()),
        ("dig", "dug off the plan".into()),
        ("within", "of ground within tolerance".into()),
    ];
    if let Some(wo) = words.and_then(Value::as_object) {
        for (k, v) in wo {
            if let Some(slot) = w.iter_mut().find(|(key, _)| key == k) {
                slot.1 = plain(Some(v));
            }
        }
    }
    let wv = |k: &str| -> String { w.iter().find(|(key, _)| *key == k).map(|(_, v)| v.clone()).unwrap_or_default() };
    let pct = num(r, "pct");
    let mut parts: Vec<String> = Vec::new();
    let pct_text = if pct < 10.0 { format!("{pct:.1}") } else { format!("{pct:.0}") };
    parts.push(format!("{pct_text} % {}", wv("done")));
    if num(r, "remainingCut") > 0.5 {
        parts.push(format!("{} {}", wv("cut"), vol(num(r, "remainingCut"))));
    }
    if num(r, "remainingFill") > 0.5 {
        parts.push(format!("{} {}", wv("fill"), vol(num(r, "remainingFill"))));
    }
    if num(r, "overCut") > 0.5 {
        parts.push(format!("{} {}", vol(num(r, "overCut")), wv("overCut")));
    }
    if num(r, "overFill") > 0.5 {
        parts.push(format!("{} {}", vol(num(r, "overFill")), wv("overFill")));
    }
    if num(r, "stockpile") > 0.5 {
        parts.push(format!("{} {}", vol(num(r, "stockpile")), wv("stockpile")));
    }
    if num(r, "dig") > 0.5 {
        parts.push(format!("{} {}", vol(num(r, "dig")), wv("dig")));
    }
    if num(r, "within") > 0.0 {
        parts.push(format!("{} % {}", js_round(num(r, "within") * 100.0) as i64, wv("within")));
    }
    let date = r.get("date").and_then(Value::as_str).unwrap_or("");
    let label = r.get("label").and_then(Value::as_str).unwrap_or("");
    let head = if label.is_empty() { date.to_string() } else { format!("{date}, {label}") };
    format!("{head}: {}", parts.join("; "))
}

/// `progressNotes(rows, { sheet, view, author, words, step })`: one note per survey, down the left margin.
#[allow(clippy::too_many_arguments)]
pub fn progress_notes(
    rows: &[Value],
    sheet: Option<&str>,
    view: Option<[f64; 4]>,
    author: &str,
    words: Option<&Value>,
    step: f64,
) -> Vec<Value> {
    let [x0, _, _, y1] = view.unwrap_or([0.0, 0.0, 612.0, 792.0]);
    let subject =
        words.and_then(|w| w.get("subject")).and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("Site progress").to_string();
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let open = num(r, "overCut") > 0.5 || num(r, "overFill") > 0.5 || num(r, "stockpile") > 0.5;
            json!({
                "sheet": sheet,
                "type": "note",
                "pts": [[x0 + 24.0, y1 - 24.0 - (i as f64) * step]],
                "author": author,
                "text": progress_line(r, words),
                "subject": subject,
                "status": if open { "Open" } else { "Accepted" },
            })
        })
        .collect()
}
