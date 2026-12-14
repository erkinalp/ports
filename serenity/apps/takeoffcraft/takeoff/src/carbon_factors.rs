//! `carbon-factors.js` — the embodied-carbon factor table (TakeoffCraft 0.8 EG.14 / BimCraft's open copy). OPEN and
//! EDITABLE: a plain list of rows the person can read, change, add to, replace with the figures of their own source, and
//! move as CSV or JSON. THE SHIPPED ROWS ARE STARTER VALUES (`STARTER_LABEL`): generic order-of-magnitude figures for
//! common materials, NOT from any licensed database or environmental product declaration, every one `checked: false`.
//!
//! `STARTER`, `STARTER_LABEL`; `clean_row` (strict: ids, numbers, bounds, text lengths; error codes); `merge_table`
//! (starter rows with the person's rows laid over the same id; each has `origin`); `table_json` / `read_table_json`;
//! `table_csv` / `read_table_csv` (formula-looking cells guarded); `match_row` (the longest keyword wins; a row with
//! `classes` must also fit the class).

use crate::jv::{self, n, s};
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

pub const FORMAT: &str = "cadcraft-carbon-factors";
pub const STARTER_LABEL: &str =
    "Starter values: generic order-of-magnitude figures, not from any licensed database, unverified. Replace them with your source.";
pub const BASES: [&str; 5] = ["kg", "m3", "m2", "m", "item"];
pub const LIMIT_ROWS: usize = 2000;
pub const LIMIT_KEYWORDS: usize = 20;
pub const LIMIT_KEYWORD: usize = 60;
pub const LIMIT_SOURCE: usize = 200;
pub const LIMIT_NOTE: usize = 300;
pub const LIMIT_TEXT: usize = 2_000_000;

const STARTER_JSON: &str = include_str!("carbon_starter.json");

/// `STARTER`: the shipped rows (frozen), a fresh copy each call.
pub fn starter() -> Vec<Value> {
    serde_json::from_str::<Vec<Value>>(STARTER_JSON).unwrap_or_default()
}

/// `norm(s)`: lower case, NFKD without combining marks, letters and digits, one space between words.
pub fn norm(name: &str) -> String {
    let lower = jv::lower(name);
    let nfkd: String = lower.nfkd().collect();
    let stripped: String = nfkd.chars().filter(|c| !(0x0300..=0x036f).contains(&(*c as u32))).collect();
    let mut out = String::new();
    let mut space = false;
    for c in stripped.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    cc_m3d::js::trim(&out).to_string()
}

/// `text(v, max)`: control and bidi controls to space, whitespace collapsed, trimmed, cut to `max`.
fn text(v: &Value, max: usize) -> String {
    let raw = match v {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(x) => jv::num_str(x.as_f64().unwrap_or(f64::NAN)),
        _ => String::new(),
    };
    let replaced: String = raw
        .chars()
        .map(|c| {
            let o = c as u32;
            if (0x0000..=0x0008).contains(&o)
                || o == 0x000b
                || o == 0x000c
                || (0x000e..=0x001f).contains(&o)
                || (0x007f..=0x009f).contains(&o)
                || (0x202a..=0x202e).contains(&o)
                || (0x2066..=0x2069).contains(&o)
            {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut out = String::new();
    let mut space = false;
    for c in replaced.chars() {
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
    cc_m3d::js::slice16(cc_m3d::js::trim(&out), max)
}

/// `numOrNull(v)`: None for null/undefined/""; else Some(number) or Some(NaN) when it is not a number.
fn num_or_null(v: Option<&Value>) -> Option<f64> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::String(x)) if x.is_empty() => None,
        Some(Value::Number(x)) => Some(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(x)) => {
            let t = x.trim();
            if t.is_empty() { Some(0.0) } else { Some(t.parse::<f64>().unwrap_or(f64::NAN)) }
        }
        Some(x) => {
            let t = jv::to_string(Some(x));
            let t = t.trim();
            if t.is_empty() { Some(0.0) } else { Some(t.parse::<f64>().unwrap_or(f64::NAN)) }
        }
    }
}

fn id_ok(id: &str) -> bool {
    let b = id.as_bytes();
    b.len() >= 1
        && b.len() <= 64
        && b.first().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-'))
}

fn class_ok(c: &str) -> bool {
    let b = c.as_bytes();
    b.len() >= 6 && b.len() <= 63 && b.starts_with(b"IFC") && b.iter().all(|x| x.is_ascii_uppercase() || x.is_ascii_digit())
}

/// One row, validated; the error codes (`row`, `bad-id`, `match`, `classes`, `basis`, `density`, `a1a3`, `a4`, `a5`,
/// `a1a3-range`, `a4-range`, `a5-range`); an erroring row has no row.
pub fn clean_row(raw: &Value) -> (Option<Value>, Vec<&'static str>) {
    let mut errors: Vec<&'static str> = Vec::new();
    let Some(o) = raw.as_object() else {
        return (None, vec!["row"]);
    };
    let id = jv::to_string(o.get("id")).trim().to_lowercase();
    if !id_ok(&id) {
        errors.push("bad-id");
    }
    let list_of = |k: &str| -> Vec<String> {
        match o.get(k) {
            Some(Value::Array(a)) => a
                .iter()
                .map(|x| match x {
                    Value::String(s) => s.clone(),
                    Value::Null => "null".to_string(),
                    x => jv::to_string(Some(x)),
                })
                .collect(),
            Some(Value::String(x)) => x.split('|').map(str::to_string).collect(),
            Some(Value::Null) | None => Vec::new(),
            Some(x) => jv::to_string(Some(x)).split('|').map(str::to_string).collect(),
        }
    };
    let match_kw: Vec<String> =
        list_of("match").iter().map(|k| cc_m3d::js::slice16(&norm(k), LIMIT_KEYWORD)).filter(|k| !k.is_empty()).collect();
    if match_kw.is_empty() || match_kw.len() > LIMIT_KEYWORDS {
        errors.push("match");
    }
    let classes: Vec<String> = list_of("classes").iter().map(|c| c.trim().to_uppercase()).filter(|c| !c.is_empty()).collect();
    if classes.iter().any(|c| !class_ok(c)) {
        errors.push("classes");
    }
    let basis = jv::to_string(o.get("basis")).trim().to_lowercase();
    if !BASES.contains(&basis.as_str()) {
        errors.push("basis");
    }
    let density = num_or_null(o.get("density"));
    if basis == "kg" && !(density.is_some_and(|d| d > 0.0 && d <= 30000.0)) {
        errors.push("density");
    }
    let a1a3 = num_or_null(o.get("a1a3"));
    let a4 = num_or_null(o.get("a4"));
    let a5 = num_or_null(o.get("a5"));
    if !a1a3.is_some_and(f64::is_finite) {
        errors.push("a1a3");
    }
    if a4.is_some_and(|x| !x.is_finite()) {
        errors.push("a4");
    }
    if a5.is_some_and(|x| !x.is_finite()) {
        errors.push("a5");
    }
    for (k, v) in [("a1a3", a1a3), ("a4", a4), ("a5", a5)] {
        if let Some(x) = v {
            if x.is_finite() && (x < -1e4 || x > 1e6) {
                errors.push(if k == "a1a3" {
                    "a1a3-range"
                } else if k == "a4" {
                    "a4-range"
                } else {
                    "a5-range"
                });
            }
        }
    }
    if !errors.is_empty() {
        return (None, errors);
    }
    let checked = o.get("checked") == Some(&Value::Bool(true))
        || match o.get("checked") {
            Some(Value::String(x)) => matches!(x.to_lowercase().as_str(), "true" | "yes" | "1"),
            Some(Value::Number(x)) => x.as_f64() == Some(1.0),
            _ => false,
        };
    let source = text(o.get("source").unwrap_or(&Value::Null), LIMIT_SOURCE);
    let note = text(o.get("note").unwrap_or(&Value::Null), LIMIT_NOTE);
    let mut m = Map::new();
    m.insert("id".into(), s(id));
    m.insert("match".into(), Value::Array(match_kw.into_iter().map(Value::String).collect()));
    m.insert("classes".into(), Value::Array(classes.into_iter().map(Value::String).collect()));
    m.insert("basis".into(), s(basis.clone()));
    let dens_store = if basis == "kg" {
        density.map_or(Value::Null, n)
    } else if density.is_some_and(|d| d.is_finite() && d > 0.0) {
        n(density.unwrap_or(0.0))
    } else {
        Value::Null
    };
    m.insert("density".into(), dens_store);
    m.insert("a1a3".into(), a1a3.map_or(Value::Null, n));
    m.insert("a4".into(), a4.map_or(Value::Null, n));
    m.insert("a5".into(), a5.map_or(Value::Null, n));
    m.insert("source".into(), s(if source.is_empty() { "yours".to_string() } else { source }));
    m.insert("checked".into(), Value::Bool(checked));
    m.insert("note".into(), s(note));
    (Some(Value::Object(m)), Vec::new())
}

/// The starter rows with the person's rows laid over them: the same id replaces, a new id is added.
pub fn merge_table(user: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = starter();
    for u in user {
        let (row, errors) = clean_row(u);
        if errors.is_empty() {
            if let Some(row) = row {
                let id = jv::str(row.get("id")).unwrap_or("").to_string();
                let exists = out.iter().any(|r| jv::str(r.get("id")) == Some(id.as_str()));
                let mut m = row.as_object().cloned().unwrap_or_default();
                m.insert("origin".into(), s(if exists { "edited" } else { "yours" }));
                let nr = Value::Object(m);
                if exists {
                    if let Some(pos) = out.iter().position(|r| jv::str(r.get("id")) == Some(id.as_str())) {
                        out[pos] = nr;
                    }
                } else {
                    out.push(nr);
                }
            }
        }
    }
    out
}

/// `tableJson(rows)`.
pub fn table_json(rows: &[Value]) -> String {
    let clean: Vec<Value> = rows.iter().filter_map(|r| clean_row(r).0).collect();
    let mut top = Map::new();
    top.insert("format".into(), s(FORMAT));
    top.insert("version".into(), json!(1));
    top.insert("label".into(), s(STARTER_LABEL));
    top.insert("rows".into(), Value::Array(clean));
    serde_json::to_string_pretty(&Value::Object(top)).unwrap_or_default()
}

/// `readTableJson(src)` → (rows, errors).
pub fn read_table_json(src: &str) -> (Vec<Value>, Vec<Value>) {
    let mut errors: Vec<Value> = Vec::new();
    if src.len() > LIMIT_TEXT {
        return (Vec::new(), vec![serde_json::json!({ "index": -1, "code": "big" })]);
    }
    let stripped = src.strip_prefix('\u{feff}').unwrap_or(src);
    let Ok(j) = serde_json::from_str::<Value>(stripped) else {
        return (Vec::new(), vec![serde_json::json!({ "index": -1, "code": "json" })]);
    };
    let list: Option<Vec<Value>> = if let Some(a) = j.as_array() {
        Some(a.clone())
    } else if j.get("format").and_then(Value::as_str) == Some(FORMAT) && j.get("version").and_then(Value::as_f64) == Some(1.0) {
        j.get("rows").and_then(Value::as_array).cloned()
    } else {
        None
    };
    let Some(list) = list else {
        return (Vec::new(), vec![serde_json::json!({ "index": -1, "code": "format" })]);
    };
    let mut rows: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (index, raw) in list.iter().take(LIMIT_ROWS).enumerate() {
        let (row, errs) = clean_row(raw);
        let Some(row) = row else {
            errors.push(serde_json::json!({ "index": index, "code": errs.first().copied().unwrap_or("row") }));
            continue;
        };
        let id = jv::str(row.get("id")).unwrap_or("").to_string();
        if seen.contains(&id) {
            errors.push(serde_json::json!({ "index": index, "code": "duplicate" }));
            continue;
        }
        seen.push(id);
        rows.push(row);
    }
    (rows, errors)
}

pub const CSV_HEADER: [&str; 11] = ["id", "match", "classes", "basis", "density", "a1a3", "a4", "a5", "source", "checked", "note"];

/// `guard(s)`: a text cell a spreadsheet would run as a formula gets a leading apostrophe.
pub fn guard(v: &str) -> String {
    match v.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{v}"),
        _ => v.to_string(),
    }
}
/// `unguard(s)`.
pub fn unguard(v: &str) -> String {
    let mut ch = v.chars();
    if ch.next() == Some('\'') && matches!(ch.next(), Some('=' | '+' | '-' | '@' | '\t' | '\r')) {
        v.chars().skip(1).collect()
    } else {
        v.to_string()
    }
}
pub(crate) fn cell(v: &Value) -> String {
    let g = guard(&plain(v));
    if g.contains(',') || g.contains('"') || g.contains('\r') || g.contains('\n') { format!("\"{}\"", g.replace('"', "\"\"")) } else { g }
}
pub(crate) fn plain(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        Value::Number(x) => jv::num_str(x.as_f64().unwrap_or(f64::NAN)),
        Value::Bool(b) => b.to_string(),
        x => jv::to_string(Some(x)),
    }
}
fn num_cell(v: Option<&Value>) -> String {
    match v {
        Some(Value::Number(x)) => jv::num_str(x.as_f64().unwrap_or(f64::NAN)),
        _ => String::new(),
    }
}

/// `tableCsv(rows)`.
pub fn table_csv(rows: &[Value]) -> String {
    let mut lines: Vec<String> = vec![CSV_HEADER.join(",")];
    for r in rows {
        let join = |k: &str| -> String {
            match r.get(k) {
                Some(Value::Array(a)) => a.iter().map(plain).collect::<Vec<_>>().join("|"),
                _ => String::new(),
            }
        };
        let cells = [
            cell(r.get("id").unwrap_or(&Value::Null)),
            cell(&Value::String(join("match"))),
            cell(&Value::String(join("classes"))),
            plain(r.get("basis").unwrap_or(&Value::Null)),
            num_cell(r.get("density")),
            num_cell(r.get("a1a3")),
            num_cell(r.get("a4")),
            num_cell(r.get("a5")),
            cell(r.get("source").unwrap_or(&Value::Null)),
            if r.get("checked") == Some(&Value::Bool(true)) { "true".to_string() } else { "false".to_string() },
            cell(r.get("note").unwrap_or(&Value::Null)),
        ];
        lines.push(cells.join(","));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

/// The reader's CSV: rows of cells with their starting line.
pub fn parse_csv(src: &str) -> Vec<(Vec<String>, usize)> {
    let mut rows: Vec<(Vec<String>, usize)> = Vec::new();
    let s = src.strip_prefix('\u{feff}').unwrap_or(src);
    let chars: Vec<char> = s.chars().collect();
    let mut row: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let mut line = 1usize;
    let mut start = 1usize;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars.get(i).copied().unwrap_or('\0');
        if q {
            if c == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    cur.push('"');
                    i += 1;
                } else {
                    q = false;
                }
            } else {
                if c == '\n' {
                    line += 1;
                }
                cur.push(c);
            }
            i += 1;
            continue;
        }
        if c == '"' && cur.is_empty() {
            q = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut cur));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            row.push(std::mem::take(&mut cur));
            if row.iter().any(|x| !x.is_empty()) {
                rows.push((row.clone(), start));
            }
            row = Vec::new();
            line += 1;
            start = line;
        } else {
            cur.push(c);
        }
        i += 1;
    }
    row.push(cur);
    if row.iter().any(|x| !x.is_empty()) {
        rows.push((row, start));
    }
    rows
}

/// `readTableCsv(src)` → (rows, errors { line, code }).
pub fn read_table_csv(src: &str) -> (Vec<Value>, Vec<Value>) {
    if src.len() > LIMIT_TEXT {
        return (Vec::new(), vec![serde_json::json!({ "line": 0, "code": "big" })]);
    }
    let all = parse_csv(src);
    let Some((head_cells, _)) = all.first() else {
        return (Vec::new(), vec![serde_json::json!({ "line": 0, "code": "empty" })]);
    };
    let head: Vec<String> = head_cells.iter().map(|h| h.trim().to_lowercase()).collect();
    let col = |name: &str| head.iter().position(|h| h == name);
    if col("id").is_none() || col("a1a3").is_none() || col("basis").is_none() || col("match").is_none() {
        let l = all.first().map_or(0, |x| x.1);
        return (Vec::new(), vec![serde_json::json!({ "line": l, "code": "header" })]);
    }
    let mut rows: Vec<Value> = Vec::new();
    let mut errors: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (cells, line) in all.iter().skip(1).take(LIMIT_ROWS) {
        let g = |name: &str| -> String {
            match col(name).and_then(|i| cells.get(i)) {
                Some(c) => unguard(c),
                None => String::new(),
            }
        };
        let mut raw = Map::new();
        for k in CSV_HEADER {
            raw.insert(k.to_string(), s(g(k)));
        }
        let (row, errs) = clean_row(&Value::Object(raw));
        let Some(row) = row else {
            errors.push(serde_json::json!({ "line": line, "code": errs.first().copied().unwrap_or("row") }));
            continue;
        };
        let id = jv::str(row.get("id")).unwrap_or("").to_string();
        if seen.contains(&id) {
            errors.push(serde_json::json!({ "line": line, "code": "duplicate" }));
            continue;
        }
        seen.push(id);
        rows.push(row);
    }
    (rows, errors)
}

fn strip_case(c: &str) -> String {
    for suf in ["STANDARDCASE", "ELEMENTEDCASE"] {
        if let Some(r) = c.strip_suffix(suf) {
            return r.to_string();
        }
    }
    c.to_string()
}

/// `wordRe(kw)` on a normalised haystack: `(^| )kw(s|es)?( |$)`.
fn word_matches(hay: &str, kw: &str) -> bool {
    let mut from = 0usize;
    while let Some(rel) = hay.get(from..).and_then(|h| h.find(kw)) {
        let idx = from + rel;
        let boundary_before = idx == 0 || hay.get(..idx).is_some_and(|p| p.ends_with(' '));
        if boundary_before {
            let after = idx + kw.len();
            let rest = hay.get(after..).unwrap_or("");
            let ends_ok = |r: &str| r.is_empty() || r.starts_with(' ');
            if rest.starts_with("es") && ends_ok(&rest[2..]) {
                return true;
            }
            if rest.starts_with('s') && ends_ok(&rest[1..]) {
                return true;
            }
            if ends_ok(rest) {
                return true;
            }
        }
        from = idx + kw.len().max(1);
        if from >= hay.len() {
            break;
        }
    }
    false
}

/// The row whose longest keyword is found in the material name (the element's name only when it has no material); a
/// row with `classes` also needs the class.
pub fn match_row(rows: &[Value], material: &str, name: &str, cls: &str) -> Option<Value> {
    let c = strip_case(&cls.to_uppercase());
    let m = norm(material);
    let n2 = norm(name);
    let hays: Vec<String> = if !m.is_empty() { vec![m] } else { vec![n2] };
    for hay in hays {
        if hay.is_empty() {
            continue;
        }
        let mut best: Option<Value> = None;
        let mut len = 0usize;
        for r in rows {
            if let Some(Value::Array(classes)) = r.get("classes") {
                if !classes.is_empty() {
                    let fits = classes.iter().any(|x| {
                        let cc = x.as_str().unwrap_or("").to_string();
                        c == cc || c == strip_case(&cc)
                    });
                    if !fits {
                        continue;
                    }
                }
            }
            if let Some(Value::Array(kws)) = r.get("match") {
                for kw in kws {
                    let k = kw.as_str().unwrap_or("");
                    if k.len() > len && word_matches(&hay, k) {
                        best = Some(r.clone());
                        len = k.len();
                    }
                }
            }
        }
        if best.is_some() {
            return best;
        }
    }
    None
}
