//! carbon-factors.js — the embodied-carbon factor table (0.8 EG.14; the JavaScript 0.14.0 `app/carbon-factors.js`).
//! The shipped rows are STARTER values (generic order-of-magnitude figures, not from any licensed database, every one
//! `checked: false`). Rows can be edited, merged, moved as CSV or JSON; keywords match whole words (case/accent
//! insensitive, plural s/es allowed); a row with `classes` also needs the IFC class.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::BTreeSet;

use serde_json::{Map, Value as J, json};

use crate::js::{num_str, str_num};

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
pub const CSV_HEADER: [&str; 11] = ["id", "match", "classes", "basis", "density", "a1a3", "a4", "a5", "source", "checked", "note"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub match_: Vec<String>,
    pub classes: Vec<String>,
    pub basis: String,
    pub density: Option<f64>,
    pub a1a3: f64,
    pub a4: Option<f64>,
    pub a5: Option<f64>,
    pub source: String,
    pub checked: bool,
    pub note: String,
    /// "starter" | "yours" | "edited" after merge; None from cleanRow / read files.
    pub origin: Option<String>,
}

fn text(v: Option<&J>, max: usize) -> String {
    let raw = match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    };
    let mut out = String::new();
    let mut ws = false;
    for ch in raw.chars() {
        let c = ch as u32;
        let junk = (0x00..=0x08).contains(&c)
            || c == 0x0b
            || c == 0x0c
            || (0x0e..=0x1f).contains(&c)
            || (0x7f..=0x9f).contains(&c)
            || (0x202a..=0x202e).contains(&c)
            || (0x2066..=0x2069).contains(&c);
        if junk || ch.is_whitespace() {
            if !ws {
                out.push(' ');
                ws = true;
            }
        } else {
            ws = false;
            out.push(ch);
        }
    }
    out.trim().chars().take(max).collect()
}

fn num_or_null(v: Option<&J>) -> Option<f64> {
    match v {
        None | Some(J::Null) => None,
        Some(J::String(s)) if s.is_empty() => None,
        Some(J::Number(n)) => Some(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::String(s)) => Some(str_num(s.trim())),
        Some(_) => Some(f64::NAN),
    }
}

fn as_text(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

fn fold_char(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ŭ' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ñ' | 'ń' | 'ň' => 'n',
        'ç' | 'ć' | 'č' => 'c',
        'š' | 'ś' | 'ş' => 's',
        'ž' | 'ź' | 'ż' => 'z',
        'ť' | 'ţ' => 't',
        'ď' | 'đ' => 'd',
        'ř' => 'r',
        'ł' => 'l',
        'æ' => 'a',
        'œ' => 'o',
        'ß' => 's',
        _ => c,
    }
}

/// `norm(s)`: lowercase, accents folded, anything not a–z/0–9 becomes a space, trimmed.
pub fn norm(s: &str) -> String {
    let low: String = s.chars().flat_map(|c| c.to_lowercase()).map(fold_char).collect();
    let mut out = String::new();
    let mut sep = false;
    for c in low.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if sep && !out.is_empty() {
                out.push(' ');
            }
            sep = false;
            out.push(c);
        } else {
            sep = true;
        }
    }
    out
}

fn vec_from(v: Option<&J>, split: char, map: fn(&str) -> String, drop_empty: bool) -> Vec<String> {
    match v {
        Some(J::Array(a)) => a.iter().map(|x| map(&as_text(Some(x)))).filter(|s| !drop_empty || !s.is_empty()).collect(),
        Some(J::String(s)) => s.split(split).map(map).filter(|s| !drop_empty || !s.is_empty()).collect(),
        Some(J::Null) | None => Vec::new(),
        Some(other) => as_text(Some(other)).split(split).map(map).filter(|s| !drop_empty || !s.is_empty()).collect(),
    }
}

/// `cleanRow(raw)` → row and errors (empty when good); strict ids, numbers, bounds, text lengths.
pub fn clean_row(raw: &J) -> (Option<Row>, Vec<String>) {
    if !raw.is_object() {
        return (None, vec!["row".into()]);
    }
    let mut errors: Vec<String> = Vec::new();
    let id = as_text(raw.get("id")).trim().to_lowercase();
    let id_ok = regex::Regex::new(r"^[a-z0-9][a-z0-9._-]{0,63}$").is_ok_and(|rx| rx.is_match(&id));
    if !id_ok {
        errors.push("bad-id".into());
    }
    let match_: Vec<String> = vec_from(raw.get("match"), '|', |s| norm(s).chars().take(LIMIT_KEYWORD).collect(), true);
    if match_.is_empty() || match_.len() > LIMIT_KEYWORDS {
        errors.push("match".into());
    }
    let classes: Vec<String> = vec_from(raw.get("classes"), '|', |s| s.trim().to_uppercase(), true);
    let class_rx = regex::Regex::new(r"^IFC[A-Z0-9]{3,60}$").ok();
    if classes.iter().any(|c| !class_rx.as_ref().is_some_and(|rx| rx.is_match(c))) {
        errors.push("classes".into());
    }
    let basis = as_text(raw.get("basis")).trim().to_lowercase();
    if !BASES.contains(&basis.as_str()) {
        errors.push("basis".into());
    }
    let density = num_or_null(raw.get("density"));
    if basis == "kg" && !(density.is_some_and(|d| d > 0.0 && d <= 30000.0)) {
        errors.push("density".into());
    }
    let a1a3 = num_or_null(raw.get("a1a3"));
    let a4 = num_or_null(raw.get("a4"));
    let a5 = num_or_null(raw.get("a5"));
    if a1a3.is_none() || !a1a3.is_some_and(f64::is_finite) {
        errors.push("a1a3".into());
    }
    if a4.is_some_and(|v| !v.is_finite()) {
        errors.push("a4".into());
    }
    if a5.is_some_and(|v| !v.is_finite()) {
        errors.push("a5".into());
    }
    for (k, v) in [("a1a3", a1a3), ("a4", a4), ("a5", a5)] {
        if v.is_some_and(|x| x.is_finite()) && v.is_some_and(|x| x < -1e4 || x > 1e6) {
            errors.push(format!("{k}-range"));
        }
    }
    if !errors.is_empty() {
        return (None, errors);
    }
    let checked = match raw.get("checked") {
        Some(J::Bool(true)) => true,
        Some(J::Bool(false)) | None | Some(J::Null) => false,
        Some(other) => matches!(as_text(Some(other)).to_lowercase().as_str(), "true" | "yes" | "1"),
    };
    let source = {
        let t = text(raw.get("source"), LIMIT_SOURCE);
        if t.is_empty() { "yours".into() } else { t }
    };
    let row = Row {
        id,
        match_,
        classes,
        basis: basis.clone(),
        density: if basis == "kg" { density } else { density.filter(|d| d.is_finite() && *d > 0.0) },
        a1a3: a1a3.unwrap_or(0.0),
        a4,
        a5,
        source,
        checked,
        note: text(raw.get("note"), LIMIT_NOTE),
        origin: None,
    };
    (Some(row), Vec::new())
}

fn srow(id: &str, match_: &[&str], density: f64, a1a3: f64, note: &str) -> Row {
    Row {
        id: id.into(),
        match_: match_.iter().map(|s| s.to_string()).collect(),
        classes: Vec::new(),
        basis: "kg".into(),
        density: Some(density),
        a1a3,
        a4: None,
        a5: None,
        source: "starter".into(),
        checked: false,
        note: note.into(),
        origin: Some("starter".into()),
    }
}

/// `STARTER` — 19 generic order-of-magnitude rows, all source "starter", unchecked.
pub fn starter() -> Vec<Row> {
    vec![
        srow("concrete", &["concrete", "cement"], 2400.0, 0.12, "Ordinary structural concrete; mixes with cement replacement are lower."),
        srow("screed", &["screed"], 2100.0, 0.15, ""),
        srow("rebar", &["rebar", "reinforcement", "reinforcing steel"], 7850.0, 1.2, "Mostly recycled steel."),
        srow("steel", &["steel"], 7850.0, 1.7, "Structural sections; varies a lot with recycled content."),
        srow("aluminium", &["aluminium", "aluminum"], 2700.0, 8.0, "Mixed primary and recycled; the range is wide."),
        srow("copper", &["copper"], 8960.0, 3.5, ""),
        srow(
            "timber",
            &["timber", "wood", "lumber", "softwood", "hardwood", "glulam", "clt", "stud", "joist", "rafter"],
            500.0,
            0.45,
            "Product stage only; the carbon stored in the wood is not credited here.",
        ),
        srow("plywood", &["plywood", "osb", "mdf", "chipboard"], 600.0, 0.7, ""),
        srow("brick", &["brick"], 1800.0, 0.24, ""),
        srow("block", &["block", "masonry"], 1900.0, 0.1, ""),
        srow("glass", &["glass", "glazing"], 2500.0, 1.4, ""),
        srow("plasterboard", &["plasterboard", "gypsum", "drywall"], 800.0, 0.4, ""),
        srow("plaster", &["plaster", "render", "stucco"], 1200.0, 0.2, ""),
        srow("mineral-wool", &["mineral wool", "rock wool", "glass wool", "insulation"], 40.0, 1.2, ""),
        srow("polystyrene", &["eps", "xps", "polystyrene"], 30.0, 3.3, ""),
        srow("tile", &["tile", "ceramic", "porcelain"], 2000.0, 0.78, ""),
        srow("bitumen", &["bitumen", "asphalt", "membrane"], 1100.0, 0.45, ""),
        srow("pvc", &["pvc", "vinyl"], 1400.0, 3.1, ""),
        srow("aggregate", &["gravel", "sand", "aggregate", "hardcore"], 1600.0, 0.005, ""),
    ]
}

/// `mergeTable(user)`: starter rows with the person's rows laid over them (same id replaces → "edited", new id → "yours").
pub fn merge_table(user: &[J]) -> Vec<Row> {
    let mut out = starter();
    for u in user {
        let (c, _) = clean_row(u);
        let Some(c) = c else { continue };
        if let Some(existing) = out.iter_mut().find(|r| r.id == c.id) {
            *existing = Row { origin: Some("edited".into()), ..c };
        } else {
            out.push(Row { origin: Some("yours".into()), ..c });
        }
    }
    out
}

/// The JSON object of a row as the table files store it (origin only when asked).
pub fn row_value(r: &Row, with_origin: bool) -> J {
    let mut m = Map::new();
    m.insert("id".into(), J::String(r.id.clone()));
    m.insert("match".into(), J::Array(r.match_.iter().map(|s| J::String(s.clone())).collect()));
    m.insert("classes".into(), J::Array(r.classes.iter().map(|s| J::String(s.clone())).collect()));
    m.insert("basis".into(), J::String(r.basis.clone()));
    m.insert("density".into(), r.density.filter(|v| v.is_finite()).map_or(J::Null, |v| json!(v)));
    m.insert("a1a3".into(), json!(r.a1a3));
    m.insert("a4".into(), r.a4.filter(|v| v.is_finite()).map_or(J::Null, |v| json!(v)));
    m.insert("a5".into(), r.a5.filter(|v| v.is_finite()).map_or(J::Null, |v| json!(v)));
    m.insert("source".into(), J::String(r.source.clone()));
    m.insert("checked".into(), J::Bool(r.checked));
    m.insert("note".into(), J::String(r.note.clone()));
    if with_origin && let Some(o) = &r.origin {
        m.insert("origin".into(), J::String(o.clone()));
    }
    J::Object(m)
}

/// `tableJson(rows)`: `{ format, version: 1, label: STARTER_LABEL, rows: cleanRows }` (no `origin` field).
pub fn table_json(rows: &[Row]) -> String {
    let clean: Vec<J> = rows.iter().filter_map(|r| clean_row(&row_value(r, false)).0).map(|r| row_value(&r, false)).collect();
    serde_json::to_string_pretty(&json!({ "format": FORMAT, "version": 1, "label": STARTER_LABEL, "rows": clean })).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexError {
    pub index: i64,
    pub code: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TableRead {
    pub rows: Vec<Row>,
    pub errors: Vec<IndexError>,
}

/// `readTableJson(src)`: the saved object or a bare array of rows; a bad row/duplicate is an indexed error.
pub fn read_table_json(src: &str) -> TableRead {
    if src.chars().count() > LIMIT_TEXT {
        return TableRead { rows: Vec::new(), errors: vec![IndexError { index: -1, code: "big".into() }] };
    }
    let clean = src.strip_prefix('\u{feff}').unwrap_or(src);
    let Ok(j) = serde_json::from_str::<J>(clean) else {
        return TableRead { rows: Vec::new(), errors: vec![IndexError { index: -1, code: "json".into() }] };
    };
    let list: Option<Vec<J>> = if let Some(a) = j.as_array() {
        Some(a.clone())
    } else if j.get("format").and_then(J::as_str) == Some(FORMAT) && j.get("version").and_then(J::as_i64) == Some(1) {
        j.get("rows").and_then(J::as_array).cloned()
    } else {
        None
    };
    let Some(list) = list else {
        return TableRead { rows: Vec::new(), errors: vec![IndexError { index: -1, code: "format".into() }] };
    };
    let mut rows: Vec<Row> = Vec::new();
    let mut errors: Vec<IndexError> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (index, raw) in list.iter().take(LIMIT_ROWS).enumerate() {
        let (c, errs) = clean_row(raw);
        let Some(c) = c else {
            errors.push(IndexError { index: i64::try_from(index).unwrap_or(-1), code: errs.first().cloned().unwrap_or_default() });
            continue;
        };
        if !seen.insert(c.id.clone()) {
            errors.push(IndexError { index: i64::try_from(index).unwrap_or(-1), code: "duplicate".into() });
            continue;
        }
        rows.push(c);
    }
    TableRead { rows, errors }
}

/// `guard(s)` — a text cell a spreadsheet would run gets a leading apostrophe.
pub fn guard(s: &str) -> String {
    if s.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')) { format!("'{s}") } else { s.to_string() }
}

/// `unguard(s)` — take the guard apostrophe off again.
pub fn unguard(s: &str) -> String {
    let mut it = s.chars();
    let first = it.next();
    let second = it.next();
    if first == Some('\'') && second.is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')) {
        let mut out = String::new();
        if let Some(c) = second {
            out.push(c);
        }
        out.extend(it);
        out
    } else {
        s.to_string()
    }
}

/// `cell(s)` — guard and CSV-quote one cell.
pub fn cell(s: &str) -> String {
    let g = guard(s);
    if g.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", g.replace('"', "\"\"")) } else { g }
}

fn num_cell(v: Option<f64>) -> String {
    v.filter(|x| x.is_finite()).map_or_else(String::new, num_str)
}

/// `tableCsv(rows)`: CSV header plus rows; formula-looking text cells guarded.
pub fn table_csv(rows: &[Row]) -> String {
    let mut lines: Vec<String> = vec![CSV_HEADER.join(",")];
    for r in rows {
        let cells = [
            cell(&r.id),
            cell(&r.match_.join("|")),
            cell(&r.classes.join("|")),
            r.basis.clone(),
            num_cell(r.density),
            num_cell(Some(r.a1a3)),
            num_cell(r.a4),
            num_cell(r.a5),
            cell(&r.source),
            if r.checked { "true".to_string() } else { "false".to_string() },
            cell(&r.note),
        ];
        lines.push(cells.join(","));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvRow {
    pub cells: Vec<String>,
    pub line: usize,
}

/// `parseCsv(src)`: quoted cells with doubled quotes and newlines; blank rows dropped; each row carries its line.
pub fn parse_csv(src: &str) -> Vec<CsvRow> {
    let s = src.strip_prefix('\u{feff}').unwrap_or(src);
    let chars: Vec<char> = s.chars().collect();
    let mut rows: Vec<CsvRow> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let mut line = 1usize;
    let mut start = 1usize;
    let mut i = 0usize;
    while let Some(&c) = chars.get(i) {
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
        } else if c == '"' && cur.is_empty() {
            q = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut cur));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            row.push(std::mem::take(&mut cur));
            if row.iter().any(|x| !x.is_empty()) {
                rows.push(CsvRow { cells: std::mem::take(&mut row), line: start });
            } else {
                row.clear();
            }
            line += 1;
            start = line;
        } else {
            cur.push(c);
        }
        i += 1;
    }
    row.push(cur);
    if row.iter().any(|x| !x.is_empty()) {
        rows.push(CsvRow { cells: row, line: start });
    }
    rows
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineError {
    pub line: usize,
    pub code: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CsvRead {
    pub rows: Vec<Row>,
    pub errors: Vec<LineError>,
}

fn obj(pairs: Vec<(&str, String)>) -> J {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), J::String(v));
    }
    J::Object(m)
}

/// `readTableCsv(src)`: header needs id, match, basis, a1a3; guarded cells unguarded; bad rows carry their line.
pub fn read_table_csv(src: &str) -> CsvRead {
    if src.chars().count() > LIMIT_TEXT {
        return CsvRead { rows: Vec::new(), errors: vec![LineError { line: 0, code: "big".into() }] };
    }
    let all = parse_csv(src);
    let Some(head_row) = all.first() else {
        return CsvRead { rows: Vec::new(), errors: vec![LineError { line: 0, code: "empty".into() }] };
    };
    let head: Vec<String> = head_row.cells.iter().map(|h| h.trim().to_lowercase()).collect();
    let col = |n: &str| head.iter().position(|h| h == n);
    if col("id").is_none() || col("a1a3").is_none() || col("basis").is_none() || col("match").is_none() {
        return CsvRead { rows: Vec::new(), errors: vec![LineError { line: head_row.line, code: "header".into() }] };
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut errors: Vec<LineError> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for r in all.iter().skip(1).take(LIMIT_ROWS) {
        let g = |n: &str| -> String { col(n).and_then(|i| r.cells.get(i)).map(|s| unguard(s)).unwrap_or_default() };
        let raw = obj(vec![
            ("id", g("id")),
            ("match", g("match")),
            ("classes", g("classes")),
            ("basis", g("basis")),
            ("density", g("density")),
            ("a1a3", g("a1a3")),
            ("a4", g("a4")),
            ("a5", g("a5")),
            ("source", g("source")),
            ("checked", g("checked")),
            ("note", g("note")),
        ]);
        let (c, errs) = clean_row(&raw);
        let Some(c) = c else {
            errors.push(LineError { line: r.line, code: errs.first().cloned().unwrap_or_default() });
            continue;
        };
        if !seen.insert(c.id.clone()) {
            errors.push(LineError { line: r.line, code: "duplicate".into() });
            continue;
        }
        rows.push(c);
    }
    CsvRead { rows, errors }
}

fn strip_case_suffix(s: &str) -> String {
    let rx = regex::Regex::new(r"(STANDARDCASE|ELEMENTEDCASE)$").ok();
    rx.map_or_else(|| s.to_string(), |r| r.replace(s, "").to_string())
}

/// `matchRow(rows, { material, name, cls })`: the longest matching keyword wins; a row with `classes` must fit the class.
pub fn match_row<'a>(rows: &'a [Row], material: &str, name: &str, cls: &str) -> Option<&'a Row> {
    let c = strip_case_suffix(&cls.to_uppercase());
    let hay = if !norm(material).is_empty() { norm(material) } else { norm(name) };
    if hay.is_empty() {
        return None;
    }
    let mut best: Option<&Row> = None;
    let mut len = 0usize;
    for r in rows {
        if !r.classes.is_empty() && !r.classes.iter().any(|cl| c == *cl || c == strip_case_suffix(cl)) {
            continue;
        }
        for kw in &r.match_ {
            if kw.chars().count() > len {
                let rx = regex::Regex::new(&format!("(^| ){}(s|es)?( |$)", regex::escape(kw))).ok();
                if rx.is_some_and(|rx| rx.is_match(&hay)) {
                    best = Some(r);
                    len = kw.chars().count();
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factor_table_cleaning_csv_json_and_matching() {
        let s = starter();
        assert_eq!(s.len(), 19);
        assert!(s.iter().all(|r| !r.checked && r.source == "starter" && r.origin.as_deref() == Some("starter")));
        assert!(
            STARTER_LABEL.contains("Starter values")
                && STARTER_LABEL.contains("unverified")
                && STARTER_LABEL.contains("not from any licensed database")
        );
        let base = json!({ "id": "x1", "match": "foam board|eps", "basis": "kg", "density": 30, "a1a3": 3.3 });
        let (row, errs) = clean_row(&base);
        assert!(errs.is_empty());
        assert_eq!(row.unwrap().match_.join(","), "foam board,eps");
        let first_err = |patch: J| -> String {
            let mut v = base.clone();
            for (k, val) in patch.as_object().unwrap().iter() {
                v[k] = val.clone();
            }
            clean_row(&v).1.first().cloned().unwrap_or_default()
        };
        assert_eq!(first_err(json!({"id": "Bad Id!"})), "bad-id");
        assert_eq!(first_err(json!({"match": ""})), "match");
        assert_eq!(first_err(json!({"basis": "lb"})), "basis");
        assert_eq!(first_err(json!({"density": 0})), "density");
        assert_eq!(first_err(json!({"a1a3": "abc"})), "a1a3");
        assert_eq!(first_err(json!({"a4": "z"})), "a4");
        assert_eq!(first_err(json!({"a1a3": 1e9})), "a1a3-range");
        assert_eq!(first_err(json!({"classes": "wall"})), "classes");
        let (r, _) = clean_row(&json!({ "id": "x1", "match": "eps", "basis": "m3", "density": "", "a1a3": 3.3, "a4": "" }));
        let r = r.unwrap();
        assert_eq!((r.density, r.a4), (None, None));
        let m = merge_table(&[
            json!({ "id": "concrete", "match": "concrete", "basis": "m3", "a1a3": 250, "source": "my EPD list", "checked": true }),
            json!({ "id": "hemp", "match": "hempcrete", "basis": "m3", "a1a3": -40 }),
            json!({ "id": "broken" }),
        ]);
        let conc = m.iter().find(|r| r.id == "concrete").unwrap();
        assert_eq!((conc.a1a3, conc.basis.as_str(), conc.origin.as_deref(), conc.checked), (250.0, "m3", Some("edited"), true));
        assert_eq!(m.iter().find(|r| r.id == "hemp").unwrap().origin.as_deref(), Some("yours"));
        assert!(!m.iter().any(|r| r.id == "broken"));
        assert_eq!(m.len(), s.len() + 1);
        assert_eq!(s.iter().find(|r| r.id == "concrete").unwrap().a1a3, 0.12);
        let mut r0 = clean_row(&base).0.unwrap();
        r0.note = "=HYPERLINK(\"http://x\",\"y\"), with comma".into();
        r0.source = "@src".into();
        let mut rows = vec![r0];
        rows.extend(merge_table(&[]).into_iter().take(3).map(|r| clean_row(&row_value(&r, false)).0.unwrap()));
        let csv = table_csv(&rows);
        assert!(csv.contains("'=HYPERLINK") && csv.contains("'@src"));
        let back = read_table_csv(&csv);
        assert!(back.errors.is_empty());
        assert_eq!(back.rows.len(), 4);
        assert_eq!(back.rows[0].note, "=HYPERLINK(\"http://x\",\"y\"), with comma");
        assert_eq!((back.rows[0].source.as_str(), back.rows[0].a1a3, back.rows[0].a4), ("@src", 3.3, None));
        let js = read_table_json(&table_json(&rows));
        assert!(js.errors.is_empty());
        assert_eq!(js.rows.len(), 4);
        assert_eq!(row_value(&js.rows[1], false), row_value(&rows[1], false));
        assert_eq!(read_table_csv("a,b\n1,2\n").errors[0].code, "header");
        assert_eq!(read_table_csv("").errors[0].code, "empty");
        assert_eq!(read_table_json("{").errors[0].code, "json");
        assert_eq!(read_table_json("{\"format\":\"other\"}").errors[0].code, "format");
        let dup = read_table_csv("id,match,basis,a1a3,density\nq,steel,m3,5,\nq,iron,m3,6,\nz,,m3,1,\n");
        assert_eq!(dup.rows.len(), 1);
        assert_eq!(dup.errors, vec![LineError { line: 3, code: "duplicate".into() }, LineError { line: 4, code: "match".into() }]);
        let t = merge_table(&[]);
        let hit = |mat: &str, name: &str, cls: &str| match_row(&t, mat, name, cls).map(|r| r.id.as_str());
        assert_eq!(hit("Plasterboard 12.5", "", ""), Some("plasterboard"));
        assert_eq!(hit("plaster", "", ""), Some("plaster"));
        assert_eq!(hit("Mineral wool insulation", "", ""), Some("mineral-wool"));
        assert_eq!(hit("Clay bricks", "", ""), Some("brick"));
        assert_eq!(hit("steps", "", ""), None);
        assert_eq!(hit("", "Concrete slab 200", ""), Some("concrete"));
        assert_eq!(hit("unobtainium", "Concrete slab", ""), None);
        let (ra, _) = clean_row(&json!({ "id": "a", "match": ["panel"], "classes": ["IFCWALL"], "basis": "m2", "a1a3": 1 }));
        let (rb, _) = clean_row(&json!({ "id": "b", "match": ["panel"], "classes": [], "basis": "m2", "a1a3": 2 }));
        let cls_rows = vec![ra.unwrap(), rb.unwrap()];
        assert_eq!(match_row(&cls_rows, "panel", "", "IFCWALLSTANDARDCASE").map(|r| r.id.as_str()), Some("a"));
        assert_eq!(match_row(&cls_rows, "panel", "", "IFCSLAB").map(|r| r.id.as_str()), Some("b"));
        assert_eq!(norm("Mineral Wool"), "mineral wool");
        assert_eq!(str_num(&num_cell(Some(1.5))), 1.5);
    }
}
