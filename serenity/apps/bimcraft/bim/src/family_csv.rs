//! family-csv.js — a family's sizes from a table, and back (0.7 BIM-FAM-MORE step 7, session bim-07): the CSV
//! reader (comma, semicolon or tab; quotes round fields with the delimiter, a doubled quote inside; BOM and CRLF
//! fine), `sizesFromCsv` (the first row names the columns: a parameter's key or label, case does not matter, or
//! "Name" / "Size" for the size's name; lengths millimetres unless a unit is written, angles degrees, Yes / No,
//! text / material / fill as written; at most 200 rows and 1 MB; untrusted input reports rather than throws) and
//! `sizesToCsv` (Name and every input parameter; formula-looking cells quoted with a leading apostrophe; BOM +
//! CRLF). The editor's paste helper `pasteSizes` (and the unit / material lists it takes) is the Types tab's and
//! waits on the family UI.

use serde_json::{Map, Value as J};

use cc_cad::expr;

use crate::family_model::{self as fm, FamErr, Family, Param, ParamValue};
use crate::js;

/// `CSV_LIMITS.rows`
pub const CSV_ROWS: usize = fm::LIMIT_SIZES;
/// `CSV_LIMITS.bytes`
pub const CSV_BYTES: usize = 1_048_576;
/// `CSV_LIMITS.cell`
pub const CSV_CELL: usize = 200;
/// `YES`
const YES: [&str; 10] = ["yes", "y", "true", "t", "1", "ja", "si", "sí", "oui", "on"];
/// `NO`
const NO: [&str; 9] = ["no", "n", "false", "f", "0", "nein", "non", "off", ""];

/// One refused row: its line (0 for the whole file), its `fam.err.*` key and the fills.
#[derive(Clone, Debug, PartialEq)]
pub struct CsvError {
    pub line: u64,
    pub key: String,
    pub fill: J,
}
impl CsvError {
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("line".into(), J::from(self.line));
        m.insert("key".into(), J::String(self.key.clone()));
        m.insert("fill".into(), self.fill.clone());
        J::Object(m)
    }
}

/// One size a table gave: its name, its size values and the line it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct CsvSize {
    pub name: String,
    pub values: Map<String, J>,
    pub line: u64,
}
impl CsvSize {
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("name".into(), J::String(self.name.clone()));
        m.insert("values".into(), J::Object(self.values.clone()));
        m.insert("line".into(), J::from(self.line));
        J::Object(m)
    }
}

/// `sizesFromCsv` → `{ sizes, errors, notes }`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CsvResult {
    pub sizes: Vec<CsvSize>,
    pub errors: Vec<CsvError>,
    pub notes: Vec<J>,
}
impl CsvResult {
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("sizes".into(), J::Array(self.sizes.iter().map(CsvSize::to_json).collect()));
        m.insert("errors".into(), J::Array(self.errors.iter().map(CsvError::to_json).collect()));
        m.insert("notes".into(), J::Array(self.notes.clone()));
        J::Object(m)
    }
}

fn note(key: &str, kv: Vec<(&str, J)>) -> J {
    let mut f = Map::new();
    for (k, v) in kv {
        f.insert(k.into(), v);
    }
    let mut m = Map::new();
    m.insert("key".into(), J::String(key.to_string()));
    m.insert("fill".into(), J::Object(f));
    J::Object(m)
}

fn err(line: u64, key: &str, kv: Vec<(&str, J)>) -> CsvError {
    let mut f = Map::new();
    for (k, v) in kv {
        f.insert(k.into(), v);
    }
    CsvError { line, key: key.to_string(), fill: J::Object(f) }
}

/// `norm(x) = String(x ?? '').trim().toLowerCase().replace(/\s+/g, ' ')`
fn norm(x: &str) -> String {
    let t = js::trim(x).to_lowercase();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `parseCsv(text, delimiter?)` → (rows, the delimiter used). The delimiter is guessed from the first line when
/// not given: the one of `,` `;` tab with the most unquoted occurrences (the first of a tie).
pub fn parse_csv(text: &str, delimiter: Option<char>) -> (Vec<Vec<String>>, char) {
    let mut s: String = text.to_string();
    if let Some(rest) = s.strip_prefix('\u{feff}') {
        s = rest.to_string();
    }
    let delim = delimiter.unwrap_or_else(|| {
        let first = s.split('\n').next().unwrap_or("").trim_end_matches('\r').to_string();
        let count = |d: char| -> usize {
            let mut n = 0usize;
            let mut q = false;
            for ch in first.chars() {
                if ch == '"' {
                    q = !q;
                } else if ch == d && !q {
                    n += 1;
                }
            }
            n
        };
        let mut best = ',';
        let mut bn = count(',');
        for d in [';', '\t'] {
            let n = count(d);
            if n > bn {
                best = d;
                bn = n;
            }
        }
        best
    });
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut q = false;
    let mut any = false;
    let chars: Vec<char> = s.chars().collect();
    let end_cell = |cell: &mut String, row: &mut Vec<String>| {
        if js::len16(cell) > CSV_CELL {
            *cell = js::slice16(cell, CSV_CELL);
        }
        row.push(std::mem::take(cell));
    };
    let end_row = |row: &mut Vec<String>, cell: &mut String, any: &mut bool, rows: &mut Vec<Vec<String>>| {
        end_cell(cell, row);
        if row.iter().any(|c| !js::trim(c).is_empty()) || *any {
            rows.push(std::mem::take(row));
        } else {
            row.clear();
        }
        *any = false;
    };
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if q {
            if ch == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    cell.push('"');
                    i += 1;
                } else {
                    q = false;
                }
            } else {
                cell.push(ch);
            }
            i += 1;
            continue;
        }
        if ch == '"' && cell.is_empty() {
            q = true;
            any = true;
        } else if ch == delim {
            end_cell(&mut cell, &mut row);
            any = true;
        } else if ch == '\r' {
            if chars.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            end_row(&mut row, &mut cell, &mut any, &mut rows);
        } else if ch == '\n' {
            end_row(&mut row, &mut cell, &mut any, &mut rows);
        } else {
            cell.push(ch);
        }
        i += 1;
    }
    if !cell.is_empty() || !row.is_empty() {
        end_row(&mut row, &mut cell, &mut any, &mut rows);
    }
    let rows = rows.into_iter().filter(|r| r.iter().any(|c| !js::trim(c).is_empty())).collect();
    (rows, delim)
}

/// `/^[-+]?\d*[.,]?\d+(e[-+]?\d+)?$/i`
fn is_plain_number(t: &str) -> bool {
    let b: Vec<char> = t.chars().collect();
    let mut i = 0usize;
    if matches!(b.get(i), Some('+' | '-')) {
        i += 1;
    }
    let start = i;
    while matches!(b.get(i), Some(c) if c.is_ascii_digit()) {
        i += 1;
    }
    let int_digits = i - start;
    let mut frac_digits = 0usize;
    if matches!(b.get(i), Some('.' | ',')) {
        i += 1;
        let f0 = i;
        while matches!(b.get(i), Some(c) if c.is_ascii_digit()) {
            i += 1;
        }
        frac_digits = i - f0;
        if frac_digits == 0 {
            return false;
        }
    }
    if int_digits == 0 && frac_digits == 0 {
        return false;
    }
    if matches!(b.get(i), Some('e' | 'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some('+' | '-')) {
            j += 1;
        }
        let d1 = j;
        while matches!(b.get(j), Some(c) if c.is_ascii_digit()) {
            j += 1;
        }
        if j == d1 {
            return false;
        }
        i = j;
    }
    i == b.len()
}

/// `t.replace(/^([-+]?[\d.]+)\s+([A-Za-z°"']+)$/, '$1$2')`: a space between the number and its unit is fine.
fn strip_unit_space(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    if matches!(chars.first(), Some('+' | '-')) {
        i += 1;
    }
    let d0 = i;
    while matches!(chars.get(i), Some(c) if c.is_ascii_digit() || *c == '.') {
        i += 1;
    }
    if i == d0 || i == chars.len() || !chars[i].is_whitespace() {
        return s.to_string();
    }
    let num: String = chars[..i].iter().collect();
    let mut j = i;
    while matches!(chars.get(j), Some(c) if c.is_whitespace()) {
        j += 1;
    }
    let rest: String = chars[j..].iter().collect();
    let ok = !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphabetic() || matches!(c, '°' | '"' | '\''));
    if ok { format!("{num}{rest}") } else { s.to_string() }
}

/// `literal(t.replace(',', '.').replace(...))`
fn literal_of(t: &str) -> Option<f64> {
    let s = t.replace(',', ".");
    expr::literal(&strip_unit_space(&s))
}

#[derive(Clone, Debug, PartialEq)]
enum CellErr {
    Bad,
}
type CellOk = Result<ParamValue, CellErr>;

/// `cellValue(p, raw)`: one cell as the parameter's value, or a `fam.err.csvvalue` refusal.
fn cell_value(p: &Param, raw: &str) -> CellOk {
    let t = js::trim(raw);
    if fm::is_word_kind(&p.kind) {
        let v = if t.is_empty() { p.value.to_json() } else { J::String(t.to_string()) };
        return Ok(fm::clean_value(&p.kind, Some(&v)));
    }
    if p.kind == "yesno" {
        let k = norm(t);
        if YES.contains(&k.as_str()) {
            return Ok(ParamValue::Num(1.0));
        }
        if NO.contains(&k.as_str()) {
            return Ok(ParamValue::Num(0.0));
        }
        return Err(CellErr::Bad);
    }
    if t.is_empty() {
        return Ok(p.value.clone());
    }
    let plain = js::str_num(&t.replace(',', "."));
    let n = if is_plain_number(t) { Some(plain) } else { literal_of(t) };
    match n {
        Some(n) if n.is_finite() && n.abs() <= fm::LIMIT_VALUE => Ok(fm::clean_value(&p.kind, Some(&js::jn(n)))),
        _ => Err(CellErr::Bad),
    }
}

/// `sizesFromCsv(fam, text, { check })`: every row a size of the family. `check(values)` is the family's own test of
/// one size (the caller evaluates it); a row it refuses is an error. Bad data is reported, never thrown.
pub fn sizes_from_csv(fam: &Family, text: &str, check: Option<&dyn Fn(&Map<String, J>) -> Option<FamErr>>) -> CsvResult {
    let mut out = CsvResult::default();
    let src = text;
    if js::len16(src) > CSV_BYTES {
        out.errors.push(err(0, "fam.err.csvbig", vec![("n", js::jn(js::round(CSV_BYTES as f64 / 1024.0)))]));
        return out;
    }
    let (rows, _) = parse_csv(src, None);
    if rows.len() < 2 {
        out.errors.push(err(0, "fam.err.csvempty", vec![]));
        return out;
    }
    let params = fm::input_params(fam);
    let header: Vec<String> = rows[0].iter().map(|c| norm(c)).collect();
    let mut col: Vec<(usize, usize)> = Vec::new(); // column index → parameter index
    let mut name_col: Option<usize> = None;
    for (i, h) in header.iter().enumerate() {
        if h.is_empty() {
            continue;
        }
        let found = params.iter().position(|x| norm(&x.key) == *h || x.label.as_ref().is_some_and(|l| norm(l) == *h));
        if let Some(pi) = found.filter(|pi| !col.iter().any(|(_, q)| *q == *pi)) {
            col.push((i, pi));
        } else if (h == "name" || h == "size") && name_col.is_none() {
            name_col = Some(i);
        } else {
            let raw = rows[0].get(i).cloned().unwrap_or_default();
            out.notes.push(note("fam.csv.ignored", vec![("column", J::String(js::slice16(&raw, 40)))]));
        }
    }
    if col.is_empty() {
        out.errors.push(err(1, "fam.err.csvcols", vec![]));
        return out;
    }
    let mut seen: Vec<String> = Vec::new();
    let body: Vec<Vec<String>> = rows.iter().skip(1).cloned().collect();
    if body.len() > CSV_ROWS {
        out.errors.push(err(0, "fam.err.csvrows", vec![("n", J::from(CSV_ROWS))]));
    }
    for (k, r) in body.iter().take(CSV_ROWS).enumerate() {
        let line = (k + 2) as u64;
        let mut values: Map<String, J> = Map::new();
        let mut failed = false;
        for (i, pi) in &col {
            let p = params[*pi];
            let raw = r.get(*i).cloned().unwrap_or_default();
            match cell_value(p, &raw) {
                Ok(v) => {
                    values.insert(p.key.clone(), v.to_json());
                }
                Err(_) => {
                    let label = p.label.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| p.key.clone());
                    out.errors.push(err(
                        line,
                        "fam.err.csvvalue",
                        vec![("line", J::from(line)), ("column", J::String(label)), ("value", J::String(js::slice16(&raw, 40)))],
                    ));
                    failed = true;
                }
            }
        }
        if failed {
            continue;
        }
        let mut sv: Map<String, J> = Map::new();
        for (kk, v) in fm::size_values(fam, Some(&values)) {
            sv.insert(kk, v.to_json());
        }
        let key = fm::size_key(fam, Some(&sv));
        if seen.contains(&key) {
            out.notes.push(note("fam.csv.duplicate", vec![("line", J::from(line))]));
            continue;
        }
        if let Some(bad) = check.and_then(|c| c(&sv)) {
            let mut fill = Map::new();
            fill.insert("line".into(), J::from(line));
            fill.insert("why".into(), J::String(bad.key.clone()));
            if let J::Object(f) = &bad.fill {
                for (kk, v) in f {
                    fill.insert(kk.clone(), v.clone());
                }
            }
            out.errors.push(CsvError { line, key: "fam.err.csvrow".into(), fill: J::Object(fill) });
            continue;
        }
        seen.push(key);
        let name = match name_col {
            Some(nc) => {
                let raw = r.get(nc).cloned().unwrap_or_default();
                let cleaned = js::trim(&raw.split_whitespace().collect::<Vec<_>>().join(" ")).to_string();
                js::slice16(&cleaned, fm::LIMIT_NAME)
            }
            None => String::new(),
        };
        out.sizes.push(CsvSize { name, values: sv, line });
    }
    out
}

/// `String(v ?? '')` as the CSV cell writer takes it.
fn cell_string(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(x) => cc_cad::js::to_js_string(x),
    }
}

/// `/^[=+\-@\t\r]/`
fn starts_formula(s: &str) -> bool {
    matches!(s.chars().next(), Some('=' | '+' | '-' | '@' | '\t' | '\r'))
}

/// `/^-?\d+([.,]\d+)?([eE][+-]?\d+)?$/`
fn is_plain_signed_number(s: &str) -> bool {
    let b: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    if matches!(b.first(), Some('-')) {
        i += 1;
    }
    let d0 = i;
    while matches!(b.get(i), Some(c) if c.is_ascii_digit()) {
        i += 1;
    }
    if i == d0 {
        return false;
    }
    if matches!(b.get(i), Some('.' | ',')) {
        let j0 = i + 1;
        let mut j = j0;
        while matches!(b.get(j), Some(c) if c.is_ascii_digit()) {
            j += 1;
        }
        if j == j0 {
            return false;
        }
        i = j;
    }
    if matches!(b.get(i), Some('e' | 'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some('+' | '-')) {
            j += 1;
        }
        let j0 = j;
        while matches!(b.get(j), Some(c) if c.is_ascii_digit()) {
            j += 1;
        }
        if j == j0 {
            return false;
        }
        i = j;
    }
    i == b.len()
}

/// The `cell(v)` of `sizesToCsv`: a formula-looking cell is kept as text; a cell with a delimiter, quote or line
/// break is quoted, its quotes doubled.
fn csv_cell(v: Option<&J>) -> String {
    let mut s = cell_string(v);
    if starts_formula(&s) && !is_plain_signed_number(&s) {
        s = format!("'{s}");
    }
    if s.chars().any(|c| matches!(c, '"' | ',' | ';' | '\t' | '\r' | '\n')) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

/// `sizesToCsv(fam, sizes)`: Name and every input parameter (lengths and the rest in millimetres, degrees, Yes / No
/// for a yes/no), BOM + CRLF.
pub fn sizes_to_csv(fam: &Family, sizes: &[(String, Map<String, J>)]) -> String {
    let params = fm::input_params(fam);
    let mut lines: Vec<String> = Vec::new();
    let mut head: Vec<String> = vec!["Name".to_string()];
    for p in &params {
        head.push(p.label.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| p.key.clone()));
    }
    lines.push(head.iter().map(|s| csv_cell(Some(&J::String(s.clone())))).collect::<Vec<_>>().join(","));
    for (name, values) in sizes {
        let mut v: Map<String, J> = Map::new();
        for (k, val) in fm::size_values(fam, Some(values)) {
            v.insert(k, val.to_json());
        }
        let mut row: Vec<String> = vec![if name.is_empty() { String::new() } else { name.clone() }];
        for p in &params {
            let cell = v.get(&p.key);
            if p.kind == "yesno" {
                row.push(if cell.is_some_and(|x| cc_cad::js::truthy(Some(x))) { "Yes".into() } else { "No".into() });
            } else {
                row.push(cell_string(cell));
            }
        }
        lines.push(row.iter().map(|s| csv_cell(Some(&J::String(s.clone())))).collect::<Vec<_>>().join(","));
    }
    format!("\u{feff}{}\r\n", lines.join("\r\n"))
}

/// `sizesToCsv`'s cell made of a plain string (the header / size name): `cell(s)` with no value coercion.
pub fn csv_text_cell(s: &str) -> String {
    csv_cell(Some(&J::String(s.to_string())))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::family_model::{Detail, EvalCtx, evaluate_family, read_family};

    fn oracle() -> J {
        serde_json::from_str(include_str!("family_ops2_oracle.json")).expect("oracle json")
    }
    fn same(a: &J, b: &J) -> bool {
        match (a, b) {
            (J::Null, J::Null) => true,
            (J::Bool(x), J::Bool(y)) => x == y,
            (J::Number(x), J::Number(y)) => {
                let x = x.as_f64().unwrap_or(f64::NAN);
                let y = y.as_f64().unwrap_or(f64::NAN);
                x == y || (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
            }
            (J::String(x), J::String(y)) => x == y,
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (J::Object(x), J::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
            _ => false,
        }
    }
    fn assert_same(name: &str, got: &J, want: &J) {
        assert!(same(got, want), "{name}:\n got {got}\nwant {want}");
    }

    /// parseCsv, sizesFromCsv (with the family's own check) and sizesToCsv against the 0.16.0 family-csv.js.
    #[test]
    fn family_csv_matches_the_js_oracle() {
        let o = oracle();
        for c in o["csv"]["parse"].as_array().unwrap() {
            let text = c["text"].as_str().unwrap_or("");
            let delim = c["delim"].as_str().and_then(|d| d.chars().next());
            let (rows, d) = parse_csv(text, delim);
            let got = json!({
                "rows": rows.iter().map(|r| J::Array(r.iter().map(|s| J::String(s.clone())).collect())).collect::<Vec<J>>(),
                "delimiter": d.to_string(),
            });
            assert_same(&format!("parseCsv {text:?}"), &got, &c["out"]);
        }
        let r = read_family(&o["csvFamily"]);
        assert!(r.ok, "csv family reads");
        let fam = r.family.expect("family");
        let ctx = EvalCtx { detail: Some(Detail::Named("auto".into())), ..EvalCtx::default() };
        let check = |sv: &Map<String, J>| -> Option<FamErr> {
            match evaluate_family(&fam, Some(sv), &ctx) {
                Ok(_) => None,
                Err(e) => Some(e),
            }
        };
        for c in o["csv"]["cases"].as_array().unwrap() {
            let text = c["text"].as_str().unwrap_or("");
            let got = sizes_from_csv(&fam, text, Some(&check)).to_json();
            assert_same(&format!("sizesFromCsv {text:?}"), &got, &c["out"]);
        }
        let sizes: Vec<(String, Map<String, J>)> = o["csv"]["sizes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|z| {
                (
                    z.get("name").and_then(J::as_str).unwrap_or("").to_string(),
                    z.get("values").and_then(J::as_object).cloned().unwrap_or_default(),
                )
            })
            .collect();
        let csv = sizes_to_csv(&fam, &sizes);
        assert_eq!(csv, o["csv"]["toCsv"].as_str().unwrap_or(""), "sizesToCsv");
    }

    #[test]
    fn parse_csv_guesses_the_delimiter_and_keeps_quotes() {
        // header picking, quotes, BOM and CRLF
        let (rows, d) = parse_csv("\u{feff}Name;Width;Height\r\nA;\"1;000\";2000\r\n", None);
        assert_eq!(d, ';');
        assert_eq!(
            rows,
            vec![
                vec!["Name".to_string(), "Width".to_string(), "Height".to_string()],
                vec!["A".to_string(), "1;000".to_string(), "2000".to_string()]
            ]
        );
        let (rows, d) = parse_csv("Name\tWidth\nA\t10\n", None);
        assert_eq!(d, '\t');
        assert_eq!(rows.len(), 2);
        // a doubled quote inside a quoted cell; a blank row dropped; cells capped at 200
        let (rows, d) = parse_csv("\"a\"\"b\",c\n\n\"x\",y\n", None);
        assert_eq!(d, ',');
        assert_eq!(rows, vec![vec!["a\"b".to_string(), "c".to_string()], vec!["x".to_string(), "y".to_string()]]);
        let long = format!(",{}\n", "z".repeat(500));
        let (rows, _) = parse_csv(&long, None);
        assert_eq!(rows[0][1].chars().count(), CSV_CELL);
    }

    #[test]
    fn cell_values_follow_the_js_rules() {
        assert!(is_plain_number("12"));
        assert!(is_plain_number("1.5"));
        assert!(is_plain_number("1,5"));
        assert!(is_plain_number("+3e-2"));
        assert!(!is_plain_number("5."));
        assert!(!is_plain_number(".5e"));
        assert_eq!(literal_of("3.5 ft"), Some(1066.8));
        assert_eq!(literal_of("42 in"), Some(1066.8));
        assert_eq!(literal_of("1067 mm"), Some(1067.0));
        assert_eq!(literal_of("5x"), None);
        assert!(starts_formula("=SUM(A1)"));
        assert!(is_plain_signed_number("-12.5"));
        assert!(is_plain_signed_number("-1e3"));
        assert!(!is_plain_signed_number("-1e"));
        assert_eq!(csv_cell(Some(&J::String("=SUM(A1)".into()))), "'=SUM(A1)");
        assert_eq!(csv_cell(Some(&J::String("-12.5".into()))), "-12.5");
        assert_eq!(csv_cell(Some(&J::String("a,\"b\"".into()))), "\"a,\"\"b\"\"\"");
    }
}
