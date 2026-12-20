//! unit-table.js (0.7 UNITS): the one table of units every CadCraft app uses — exact factors (fraction × π for
//! angles), conversion (with the everyday °C/°F shortcuts), marks and case-sensitive lookup, number/mixed-fraction
//! reading, feet-inches / DMS / slope forms, parse/parseTo to the base unit, format (ft-in to 1/den", DMS, H:V,
//! rise:run), unit names and DXF $INSUNITS.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::collapsible_if
)]

use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;

pub const KINDS: [&str; 7] = ["length", "area", "volume", "mass", "temperature", "angle", "slope"];
const DATA: &str = include_str!("unit_table.json");

#[derive(Clone, Debug)]
pub struct Unit {
    pub id: String,
    pub kind: String,
    pub mark: String,
    pub n: f64,
    pub d: f64,
    pub pi: bool,
    pub factor: f64,
    pub on: bool,
    pub dec: u32,
    pub ins: Option<i64>,
    pub sys: String,
    pub pre: f64,
    pub bare: Option<String>,
    pub src: String,
    pub cs: bool,
    pub marks: Vec<String>,
}
fn load() -> &'static Vec<Unit> {
    static UNITS: OnceLock<Vec<Unit>> = OnceLock::new();
    UNITS.get_or_init(|| {
        let v: Vec<Value> = serde_json::from_str(DATA).unwrap_or_default();
        v.iter()
            .map(|u| Unit {
                id: u.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                kind: u.get("kind").and_then(Value::as_str).unwrap_or("").to_string(),
                mark: u.get("mark").and_then(Value::as_str).unwrap_or("").to_string(),
                n: u.get("n").and_then(Value::as_f64).unwrap_or(0.0),
                d: u.get("d").and_then(Value::as_f64).unwrap_or(1.0),
                pi: u.get("pi").and_then(Value::as_bool).unwrap_or(false),
                factor: u.get("factor").and_then(Value::as_f64).unwrap_or(f64::NAN),
                on: u.get("on").and_then(Value::as_bool).unwrap_or(false),
                dec: u.get("dec").and_then(Value::as_u64).unwrap_or(2) as u32,
                ins: u.get("ins").and_then(Value::as_i64),
                sys: u.get("sys").and_then(Value::as_str).unwrap_or("any").to_string(),
                pre: u.get("pre").and_then(Value::as_f64).unwrap_or(0.0),
                bare: u.get("bare").and_then(Value::as_str).map(ToString::to_string),
                src: u.get("src").and_then(Value::as_str).unwrap_or("").to_string(),
                cs: u.get("cs").and_then(Value::as_bool).unwrap_or(false),
                marks: u
                    .get("marks")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|m| m.as_str().map(ToString::to_string))
                    .collect(),
            })
            .collect()
    })
}
/// The table as JSON (for commands/tests).
pub fn units_json() -> Value {
    serde_json::from_str::<Value>(DATA).unwrap_or_else(|_| json!([]))
}
/// `unit(id)`.
pub fn unit(id: &str) -> Option<&'static Unit> {
    load().iter().find(|u| u.id == id)
}
/// `unitsOf(kind)`.
pub fn units_of(kind: &str) -> Vec<&'static Unit> {
    load().iter().filter(|u| u.kind == kind).collect()
}
/// `factor(id)`: base units in one (NaN when unknown).
pub fn factor(id: &str) -> f64 {
    unit(id).map(|u| u.factor).unwrap_or(f64::NAN)
}
/// `exact(id)` → `{ n, d, pi }`.
pub fn exact(id: &str) -> Option<Value> {
    unit(id).map(|u| json!({ "n": u.n, "d": u.d, "pi": u.pi }))
}

/// `toBase(v, id)`.
pub fn to_base(v: f64, id: &str) -> f64 {
    let Some(u) = unit(id) else { return f64::NAN };
    if !v.is_finite() {
        return f64::NAN;
    }
    if u.id == "hv" {
        return if v == 0.0 { f64::INFINITY } else { 1.0 / v };
    }
    if u.pre != 0.0 {
        return (v + u.pre) * u.n / u.d;
    }
    if u.pi { v * std::f64::consts::PI * u.n / u.d } else { v * u.n / u.d }
}
/// `fromBase(v, id)`.
pub fn from_base(v: f64, id: &str) -> f64 {
    let Some(u) = unit(id) else { return f64::NAN };
    if v.is_nan() {
        return f64::NAN;
    }
    if u.id == "hv" {
        return if v == 0.0 { f64::INFINITY } else { 1.0 / v };
    }
    if u.pre != 0.0 {
        return v * u.d / u.n - u.pre;
    }
    if u.pi { v / std::f64::consts::PI * u.d / u.n } else { v * u.d / u.n }
}
/// A value from one unit to another of the same kind (NaN when they do not go together).
pub fn convert(v: f64, from: &str, to: &str) -> f64 {
    let (Some(a), Some(b)) = (unit(from), unit(to)) else { return f64::NAN };
    if a.kind != b.kind || !v.is_finite() {
        return f64::NAN;
    }
    if a.kind == "slope" {
        return from_base(to_base(v, from), to);
    }
    if a.kind == "temperature" {
        if a.id == b.id {
            return v;
        }
        if from == "degc" && to == "degf" {
            return v * 9.0 / 5.0 + 32.0;
        }
        if from == "degf" && to == "degc" {
            return (v - 32.0) * 5.0 / 9.0;
        }
        return from_base(to_base(v, from), to);
    }
    if a.id == b.id || a.factor == b.factor {
        return v;
    }
    if a.pi == b.pi {
        return v * (a.n * b.d) / (a.d * b.n);
    }
    v * a.factor / b.factor
}
/// An angle (radians) → a slope (grade); and back.
pub fn angle_to_slope(rad: f64) -> f64 {
    rad.tan()
}
pub fn slope_to_angle(grade: f64) -> f64 {
    grade.atan()
}

fn norm_mark(m: &str) -> String {
    let mut out = String::new();
    let mut prev_space = false;
    for c in m.chars() {
        if c.is_whitespace() {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(c);
            prev_space = false;
        }
    }
    let mut s = out.trim().to_string();
    if let Some(stripped) = s.strip_suffix(' ') {
        s = stripped.to_string();
    }
    if s.ends_with('.') {
        s = s.trim_end_matches('.').trim_end().to_string();
    }
    s
}
fn mark_maps() -> &'static (HashMap<String, String>, HashMap<String, Vec<String>>) {
    static MAPS: OnceLock<(HashMap<String, String>, HashMap<String, Vec<String>>)> = OnceLock::new();
    MAPS.get_or_init(|| {
        let mut ex: HashMap<String, String> = HashMap::new();
        let mut low: HashMap<String, Vec<String>> = HashMap::new();
        for u in load() {
            for m in &u.marks {
                let k = format!("{}|{}", u.kind, norm_mark(m));
                ex.entry(k.clone()).or_insert_with(|| u.id.clone());
                let lk = k.to_lowercase();
                let e = low.entry(lk).or_default();
                if !e.contains(&u.id) {
                    e.push(u.id.clone());
                }
            }
        }
        (ex, low)
    })
}
/// `unitOfMark(mark, kind)`: the unit a mark names in a kind, or null ("Nm" is ambiguous → null).
pub fn unit_of_mark(mark: &str, kind: &str) -> Option<String> {
    let (ex, low) = mark_maps();
    let k = format!("{kind}|{}", norm_mark(mark));
    if let Some(id) = ex.get(&k) {
        return Some(id.clone());
    }
    let set = low.get(&k.to_lowercase())?;
    if set.len() != 1 {
        return None;
    }
    let id = set[0].clone();
    if unit(&id).map(|u| u.cs).unwrap_or(false) {
        return None;
    }
    Some(id)
}

/// Parse a NUM prefix: `\d+(\.\d*)?|\.\d+` plus optional exponent; returns (value, end index).
fn parse_num_prefix(s: &str) -> Option<(f64, usize)> {
    let b = s.as_bytes();
    let n = b.len();
    let mut i = 0;
    let mut digits = 0;
    while i < n && b[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < n && b[i] == b'.' {
        i += 1;
        while i < n && b[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    let num_end = i;
    if i < n && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < n && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let d0 = j;
        while j < n && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > d0 {
            i = j;
        }
    }
    let v = s[..i].parse::<f64>().ok()?;
    let _ = num_end;
    Some((v, i))
}
fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}
/// Try to read a fraction `digits spaces / spaces digits` at position i; returns (ratio, end).
fn parse_fraction_at(s: &str, i: usize) -> Option<(f64, usize)> {
    let b = s.as_bytes();
    let mut j = skip_ws(b, i);
    let d0 = j;
    while j < b.len() && b[j].is_ascii_digit() {
        j += 1;
    }
    if j == d0 {
        return None;
    }
    let num: f64 = s[d0..j].parse().ok()?;
    j = skip_ws(b, j);
    if j >= b.len() || b[j] != b'/' {
        return None;
    }
    j += 1;
    j = skip_ws(b, j);
    let d1 = j;
    while j < b.len() && b[j].is_ascii_digit() {
        j += 1;
    }
    if j == d1 {
        return None;
    }
    let den: f64 = s[d1..j].parse().ok()?;
    if den == 0.0 {
        return None;
    }
    Some((num / den, j))
}
/// `readNumber(s)`: "6", "6.5", "6 1/2", "6-1/2", "1/2" → a number, else None.
pub fn read_number(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let b = t.as_bytes();
    // mixed: NUM (sep) fraction, where sep is whitespace+ or spaces '-' spaces
    if let Some((first, end1)) = parse_num_prefix(t) {
        let token = &t[..end1];
        let i = end1;
        // separator: whitespace, or optional whitespace + '-' + optional whitespace
        let mut j = i;
        let j1 = skip_ws(b, j);
        let mut sep = j1 > j;
        if sep {
            j = j1;
        }
        if j < b.len() && b[j] == b'-' {
            sep = true;
            j += 1;
            j = skip_ws(b, j);
        }
        if sep {
            if let Some((frac, end2)) = parse_fraction_at(t, j) {
                if end2 == b.len() && !token.contains('.') && !token.contains('e') && !token.contains('E') {
                    return Some(first + frac);
                }
            }
        }
    }
    // simple fraction
    if let Some((frac, end)) = parse_fraction_at(t, 0) {
        if end == b.len() {
            return Some(frac);
        }
    }
    // plain number
    if let Some((v, end)) = parse_num_prefix(t) {
        if end == b.len() {
            return Some(v);
        }
    }
    None
}
fn clean_text(text: &str) -> String {
    let mut s = String::new();
    let mut prev_space = false;
    for c in text.chars() {
        let c = match c {
            '′' | '’' | '‘' | '`' | '´' => '\'',
            '″' | '“' | '”' => '"',
            '−' | '–' | '—' => '-',
            c => c,
        };
        if c.is_whitespace() {
            if !prev_space {
                s.push(' ');
            }
            prev_space = true;
        } else {
            s.push(c);
            prev_space = false;
        }
    }
    s.replace("''", "\"").trim().to_string()
}
fn js_num_text(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{v}") }
}
fn done(value: f64, id: &str, amount: Option<f64>, per: Option<&str>) -> Value {
    if !value.is_finite() {
        return json!({ "ok": false, "code": "number" });
    }
    let per_id = per.unwrap_or(id).to_string();
    let amt = amount.unwrap_or_else(|| from_base(value, id));
    json!({ "ok": true, "value": value, "unit": id, "amount": amt, "per": per_id })
}
fn fail(code: &str) -> Value {
    json!({ "ok": false, "code": code })
}

/// "12'", "12'6\"", "12' 6 1/2\"", "12'-6-1/2\"", "12'-6", "6\"", "6 1/2\"", "1/2\"" → inches.
fn feet_inches(s: &str) -> Option<f64> {
    let t = s.trim();
    if !t.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    if let Some(pi) = t.find('\'') {
        let ft_part = t[..pi].trim();
        let ft = read_number(ft_part)?;
        let mut rest = t[pi + 1..].trim().to_string();
        if let Some(stripped) = rest.strip_prefix('-') {
            rest = stripped.trim().to_string();
        }
        if rest.is_empty() || rest == "\"" {
            return Some(ft * 12.0);
        }
        let rest = rest.trim_end_matches('"').trim();
        let cleaned = rest.replace('-', " ");
        let inch = read_number(&cleaned)?;
        return Some(ft * 12.0 + inch);
    }
    if let Some(stripped) = t.strip_suffix('"') {
        let cleaned = stripped.replace('-', " ");
        return read_number(&cleaned);
    }
    None
}
/// "45°30'15\"", "45° 30'", "45d30m15s", "45°" → degrees.
fn dms_parse(s: &str) -> Option<f64> {
    let t = s.trim();
    let b = t.as_bytes();
    let (deg, mut i) = parse_num_prefix(t)?;
    i = skip_ws(b, i);
    if i >= b.len() || !(b[i] == b'D' || b[i] == b'd' || t[i..].starts_with('°')) {
        return None;
    }
    if t[i..].starts_with('°') {
        i += '°'.len_utf8();
    } else {
        i += 1;
    }
    i = skip_ws(b, i);
    let mut min = 0.0f64;
    let mut sec = 0.0f64;
    if i < b.len() {
        if let Some((m, j)) = parse_num_prefix(&t[i..]) {
            let mut k = skip_ws(b, i + j);
            if k < b.len() && (b[k] == b'\'' || b[k] == b'm' || b[k] == b'M') {
                min = m;
                k += 1;
                i = skip_ws(b, k);
            } else {
                return None;
            }
        } else {
            return None;
        }
    }
    if i < b.len() {
        if let Some((sval, j)) = parse_num_prefix(&t[i..]) {
            let k = skip_ws(b, i + j);
            if k < b.len() && (b[k] == b'"' || b[k] == b's' || b[k] == b'S') && k + 1 == b.len() {
                sec = sval;
                i = k + 1;
            } else {
                return None;
            }
        } else {
            return None;
        }
    }
    if i != b.len() || min >= 60.0 || sec >= 60.0 {
        return None;
    }
    Some(deg + min / 60.0 + sec / 3600.0)
}
/// Slope forms: 2%, 3H:1V, 1V:3H, 3:1 (H:V), 1:3, 6/12, 6 in 12.
fn slope_parse(s: &str, bare_unit: Option<&str>) -> Option<Value> {
    let t = s.trim();
    // percent
    if let Some(pre) = t.strip_suffix('%') {
        if let Some((n, end)) = parse_num_prefix(pre.trim()) {
            if end == pre.trim().len() {
                return Some(done(n / 100.0, "pct", Some(n), Some("pct")));
            }
        }
    }
    let b = t.as_bytes();
    // NUM <sep> NUM
    if let Some((first, end1)) = parse_num_prefix(t) {
        let i = skip_ws(b, end1);
        if i < b.len() {
            if b[i] == b'H' || b[i] == b'h' {
                let mut j = skip_ws(b, i + 1);
                if j < b.len() && b[j] == b':' {
                    j = skip_ws(b, j + 1);
                    if let Some((v, e2)) = parse_num_prefix(&t[j..]) {
                        let mut k = skip_ws(b, j + e2);
                        if k < b.len() && (b[k] == b'V' || b[k] == b'v') {
                            k += 1;
                            if skip_ws(b, k) == b.len() && v > 0.0 {
                                return Some(done(v / first, "hv", Some(first), Some("hv")));
                            }
                        }
                    }
                }
            } else if b[i] == b'V' || b[i] == b'v' {
                let mut j = skip_ws(b, i + 1);
                if j < b.len() && b[j] == b':' {
                    j = skip_ws(b, j + 1);
                    if let Some((h, e2)) = parse_num_prefix(&t[j..]) {
                        let mut k = skip_ws(b, j + e2);
                        if k < b.len() && (b[k] == b'H' || b[k] == b'h') {
                            k += 1;
                            if skip_ws(b, k) == b.len() && h > 0.0 {
                                return Some(done(first / h, "riserun", Some(first / h), Some("riserun")));
                            }
                        }
                    }
                }
            } else if b[i] == b':' || b[i] == b'/' || t[i..].to_ascii_lowercase().starts_with("in") {
                let sep_in = t[i..].to_ascii_lowercase().starts_with("in");
                let sep_colon = b[i] == b':';
                let j = if sep_in { skip_ws(b, i + 2) } else { skip_ws(b, i + 1) };
                if let Some((second, e2)) = parse_num_prefix(&t[j..]) {
                    let k = skip_ws(b, j + e2);
                    if k == b.len() {
                        if sep_colon && bare_unit == Some("hv") {
                            if first > 0.0 {
                                return Some(done(second / first, "hv", None, Some("hv")));
                            }
                            return Some(fail("number"));
                        }
                        if second != 0.0 {
                            return Some(done(first / second, "riserun", Some(first / second), Some("riserun")));
                        }
                        return Some(fail("number"));
                    }
                }
            }
        }
    }
    None
}

/// A leading number (plain, mixed fraction or simple fraction) with the rest as mark.
fn split_number_mark(s: &str) -> Option<(f64, &str)> {
    let b = s.as_bytes();
    if let Some((first, end1)) = parse_num_prefix(s) {
        let token = &s[..end1];
        let i = end1;
        let mut j = skip_ws(b, i);
        let mut had_ws = j > i;
        if j < b.len() && b[j] == b'-' {
            j = skip_ws(b, j + 1);
            had_ws = true;
        }
        if had_ws {
            if let Some((frac, end2)) = parse_fraction_at(s, j) {
                if !token.contains('.') && !token.contains('e') && !token.contains('E') {
                    return Some((first + frac, s[end2..].trim()));
                }
            }
        }
        return Some((first, s[i..].trim()));
    }
    if let Some((frac, end)) = parse_fraction_at(s, 0) {
        return Some((frac, s[end..].trim()));
    }
    None
}
fn parse_abs(s: &str, kind: &str, bare_unit: Option<&str>) -> Value {
    if kind == "length" && (s.contains('\'') || s.contains('"')) {
        if let Some(v) = feet_inches(s) {
            return done(to_base(v, "in"), "ft-in", Some(v), Some("in"));
        }
    }
    if kind == "length" {
        let low = s.to_ascii_lowercase();
        if let Some(pos) = low.find(" ft").or_else(|| low.find(" foot")).or_else(|| low.find(" feet")) {
            let after_ws = s[pos..].trim_start();
            let alow = after_ws.to_ascii_lowercase();
            let kwlen = if alow.starts_with("feet") || alow.starts_with("foot") {
                4
            } else if alow.starts_with("ft") {
                2
            } else {
                0
            };
            if kwlen > 0 {
                let rest = after_ws[kwlen..].trim();
                let rlow = rest.to_ascii_lowercase();
                let suflen = if rlow.ends_with("inches") {
                    6
                } else if rlow.ends_with("inch") {
                    4
                } else if rlow.ends_with("in") {
                    2
                } else {
                    0
                };
                if suflen > 0 {
                    let ft_txt = s[..pos].trim();
                    let in_txt = rest[..rest.len() - suflen].trim();
                    if let (Some(f), Some(i)) = (read_number(ft_txt), read_number(in_txt)) {
                        let v = f * 12.0 + i;
                        return done(to_base(v, "in"), "ft-in", Some(v), Some("in"));
                    }
                }
            }
        }
    }
    if kind == "angle" && (s.contains('\'') || s.contains('"') || s.contains('°') || s.to_ascii_lowercase().contains("d")) {
        if let Some(v) = dms_parse(s) {
            return done(to_base(v, "deg"), "dms", Some(v), Some("deg"));
        }
    }
    if kind == "slope" {
        if let Some(v) = slope_parse(s, bare_unit) {
            return v;
        }
    }
    let Some((n, mark)) = split_number_mark(s) else { return fail("number") };
    if mark.is_empty() {
        let Some(bu) = bare_unit else { return fail("bare") };
        let Some(u) = unit(bu) else { return fail("bare") };
        if u.kind != kind {
            return fail("bare");
        }
        let b = u.bare.clone().unwrap_or_else(|| bu.to_string());
        return done(to_base(n, &b), bu, Some(n), Some(&b));
    }
    let Some(id) = unit_of_mark(mark, kind) else { return fail("unit") };
    done(to_base(n, &id), &id, Some(n), Some(&id))
}
/// `parse(text, kind, { unit })`: typed value → base value with the amount and its unit.
pub fn parse(text: &str, kind: &str, bare_unit: Option<&str>) -> Value {
    let mut s = clean_text(text);
    if s.is_empty() {
        return fail("empty");
    }
    let mut sign = 1.0f64;
    if s.starts_with('-') || s.starts_with('+') {
        if s.starts_with('-') {
            sign = -1.0;
        }
        s = s[1..].trim().to_string();
    }
    if s.is_empty() {
        return fail("number");
    }
    let mut r = parse_abs(&s, kind, bare_unit);
    if r.get("ok").and_then(Value::as_bool).unwrap_or(false) && sign < 0.0 {
        let amount = -r.get("amount").and_then(Value::as_f64).unwrap_or(0.0);
        let per = r.get("per").and_then(Value::as_str).unwrap_or("").to_string();
        let value = if unit(&per).map(|u| u.pre != 0.0).unwrap_or(false) {
            to_base(amount, &per)
        } else {
            -r.get("value").and_then(Value::as_f64).unwrap_or(0.0)
        };
        r["amount"] = json!(amount);
        r["value"] = json!(value);
    }
    r
}
/// `parseTo(text, kind, to, opts)`: the value in unit `to` with one rounding.
pub fn parse_to(text: &str, kind: &str, to: &str, bare_unit: Option<&str>) -> Value {
    let mut r = parse(text, kind, bare_unit);
    if !r.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        return r;
    }
    let base = r.get("value").and_then(Value::as_f64).unwrap_or(0.0);
    let amount = r.get("amount").and_then(Value::as_f64).unwrap_or(0.0);
    let per = r.get("per").and_then(Value::as_str).unwrap_or("").to_string();
    let value = if kind == "slope" { from_base(base, to) } else { convert(amount, &per, to) };
    r["value"] = json!(value);
    r
}

fn js_to_fixed(v: f64, dec: u32) -> String {
    let d = dec as usize;
    format!("{v:.d$}")
}
fn num_str(v: f64, dec: u32, trim: bool) -> String {
    let mut s = js_to_fixed(if v == 0.0 { 0.0 } else { v }, dec);
    if trim && s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    s
}
fn reduce_frac(n: i64, d: i64) -> (i64, i64) {
    let (mut n, mut d) = (n, d);
    while n != 0 && n % 2 == 0 && d % 2 == 0 {
        n /= 2;
        d /= 2;
    }
    (n, d)
}
/// `format(value, id, { dec, den, mark, trim })`: base value → text in unit `id`.
pub fn format(value: f64, id: &str, dec: Option<u32>, den: i64, mark: bool, trim: bool) -> String {
    let Some(u) = unit(id) else { return String::new() };
    if !value.is_finite() {
        return String::new();
    }
    let d = dec.unwrap_or(u.dec);
    if id == "ft-in" {
        let neg = value < 0.0;
        let mut n = (from_base(value, "in").abs() * den as f64).round() as i64;
        let ft = n / (12 * den);
        n -= ft * 12 * den;
        let inch = n / den;
        let (fnm, fd) = reduce_frac(n - inch * den, den);
        let zero = ft == 0 && inch == 0 && fnm == 0;
        let mut out = String::new();
        if neg && !zero {
            out.push('-');
        }
        out.push_str(&format!("{ft}'-{inch}"));
        if fnm != 0 {
            out.push_str(&format!(" {fnm}/{fd}"));
        }
        out.push('"');
        return out;
    }
    if id == "dms" {
        let neg = value < 0.0;
        let p = 10f64.powi(d as i32);
        let mut t = (from_base(value, "deg").abs() * 3600.0 * p).round();
        let dg = (t / (3600.0 * p)).floor();
        t -= dg * 3600.0 * p;
        let mi = (t / (60.0 * p)).floor();
        t -= mi * 60.0 * p;
        let du = d as usize;
        let sec = format!("{:.du$}", t / p);
        let mut out = String::new();
        if neg && (dg != 0.0 || mi != 0.0 || sec.parse::<f64>().unwrap_or(0.0) != 0.0) {
            out.push('-');
        }
        out.push_str(&format!("{}°", dg as i64));
        out.push_str(&format!("{:0>2}", mi as i64));
        out.push('\'');
        let width = if d > 0 { 3 + d as usize } else { 2 };
        out.push_str(&format!("{sec:0>width$}"));
        out.push('"');
        return out;
    }
    if id == "hv" {
        return if value == 0.0 { "∞:1".to_string() } else { format!("{}:1", num_str(1.0 / value, d, trim)) };
    }
    if id == "riserun" {
        return if value.abs() >= 1.0 || value == 0.0 {
            format!("{}:1", num_str(value, d, trim))
        } else {
            format!("1:{}", num_str(1.0 / value, d, trim))
        };
    }
    let v = from_base(value, id);
    let s = num_str(v, d, trim);
    if !mark {
        return s;
    }
    if id == "pct" || id == "deg" || (u.kind == "temperature" && u.mark.starts_with('°')) {
        format!("{s}{}", u.mark)
    } else {
        format!("{s} {}", u.mark)
    }
}

/// `unitName(id, tr)`: tr('shell.units.<id>') when it gives words, else the mark.
pub fn unit_name(id: &str, tr: Option<&dyn Fn(&str) -> String>) -> String {
    let Some(u) = unit(id) else { return id.to_string() };
    let key = format!("shell.units.{id}");
    if let Some(t) = tr {
        let w = t(&key);
        if !w.is_empty() && w != key {
            return w;
        }
    }
    u.mark.clone()
}
/// `byInsunits(code)`: DXF $INSUNITS code → length unit id.
pub fn by_insunits(code: i64) -> Option<String> {
    let c = (code as i32) as i64;
    load().iter().find(|u| u.kind == "length" && u.ins == Some(c)).map(|u| u.id.clone())
}
/// `insunitsOf(id)`: unit id → DXF $INSUNITS code (0 when none).
pub fn insunits_of(id: &str) -> i64 {
    unit(id).and_then(|u| u.ins).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t * b.abs().max(1.0), "{a} vs {b}");
    }

    #[test]
    fn unit_table_oracle() {
        // oracle: node on app/unit-table.js
        assert_eq!(units_json().as_array().map_or(0, Vec::len), 69);
        for (k, n) in [("length", 25), ("area", 13), ("volume", 12), ("mass", 8), ("temperature", 4), ("angle", 4), ("slope", 3)] {
            assert_eq!(units_of(k).len(), n);
        }
        near(factor("in"), 0.0254, 0.0);
        near(factor("deg"), 0.017453292519943295, 1e-15);
        near(factor("ft-in"), 0.3048, 0.0);
        near(factor("usft"), 0.3048006096012192, 1e-15);
        near(factor("gal"), 0.003785411784, 1e-15);
        near(factor("degf"), 0.5555555555555556, 1e-15);
        assert!(factor("none").is_nan());
        assert_eq!(exact("deg"), Some(json!({ "n": 1.0, "d": 180.0, "pi": true })));
        assert_eq!(exact("nm"), Some(json!({ "n": 1.0, "d": 1000000000.0, "pi": false })));
        assert_eq!(exact("zz"), None);
        near(convert(1.0, "ft", "in"), 12.0, 1e-15);
        near(convert(1.0, "in", "cm"), 2.54, 1e-15);
        near(convert(32.0, "degf", "degc"), 0.0, 1e-15);
        near(convert(0.0, "degc", "degf"), 32.0, 1e-15);
        near(convert(45.0, "deg", "rad"), 0.7853981633974483, 1e-15);
        near(convert(1.0, "hv", "pct"), 100.0, 1e-12);
        near(convert(100.0, "pct", "riserun"), 1.0, 1e-12);
        near(convert(3.0, "hv", "riserun"), 0.3333333333333333, 1e-15);
        assert!(convert(1.0, "ft", "kg").is_nan());
        near(to_base(1.0, "hv"), 1.0, 0.0);
        near(to_base(2.0, "pct"), 0.02, 1e-15);
        near(to_base(32.0, "degf"), 273.15, 1e-12);
        near(to_base(100.0, "degc"), 373.15, 1e-12);
        near(to_base(-40.0, "degc"), 233.14999999999998, 1e-12);
        near(from_base(0.5, "pct"), 50.0, 1e-12);
        near(from_base(273.15, "degc"), 0.0, 1e-12);
        near(from_base(1.0, "hv"), 1.0, 0.0);
        assert_eq!(unit_of_mark("nm", "length"), Some("nm".into()));
        assert_eq!(unit_of_mark("NM", "length"), Some("nmi".into()));
        assert_eq!(unit_of_mark("Nm", "length"), None);
        assert_eq!(unit_of_mark("ft", "length"), Some("ft".into()));
        assert_eq!(unit_of_mark("sqm", "area"), Some("m2".into()));
        assert_eq!(unit_of_mark("K", "temperature"), Some("kelvin".into()));
        assert_eq!(unit_of_mark("k", "temperature"), None);
        assert_eq!(read_number("6"), Some(6.0));
        assert_eq!(read_number("6.5"), Some(6.5));
        assert_eq!(read_number("6 1/2"), Some(6.5));
        assert_eq!(read_number("6-1/2"), Some(6.5));
        assert_eq!(read_number("1/2"), Some(0.5));
        assert_eq!(read_number("6 1/0"), None);
        assert_eq!(read_number("1 1/2e2"), None);
        let cases: Vec<(&str, &str, Option<&str>, Option<f64>, Option<&str>, Option<&str>)> = vec![
            ("12'-6 1/2\"", "length", None, Some(3.8227), Some("ft-in"), Some("in")),
            ("12'-6\"", "length", None, Some(3.81), Some("ft-in"), Some("in")),
            ("6\"", "length", None, Some(0.1524), Some("ft-in"), Some("in")),
            ("3 ft 6 in", "length", None, Some(1.0668), Some("ft-in"), Some("in")),
            ("3.5", "length", Some("ft"), Some(1.0668), Some("ft"), None),
            ("45°30'15\"", "angle", None, Some(0.7941975317095864), Some("dms"), None),
            ("45d30m15s", "angle", None, Some(0.7941975317095864), Some("dms"), None),
            ("2%", "slope", None, Some(0.02), Some("pct"), None),
            ("3H:1V", "slope", None, Some(0.3333333333333333), Some("hv"), None),
            ("1V:3H", "slope", None, Some(0.3333333333333333), Some("riserun"), None),
            ("1:3", "slope", None, Some(0.3333333333333333), Some("riserun"), None),
            ("3:1", "slope", Some("hv"), Some(0.3333333333333333), Some("hv"), None),
            ("6/12", "slope", None, Some(0.5), Some("riserun"), None),
            ("-12'-6\"", "length", None, Some(-3.81), Some("ft-in"), Some("in")),
            ("5 mm", "length", None, Some(0.005), Some("mm"), None),
            ("100 °C", "temperature", None, Some(373.15), Some("degc"), None),
            ("-40 °C", "temperature", None, Some(233.14999999999998), Some("degc"), None),
            ("3 yd", "length", None, Some(2.7432), Some("yd"), None),
            ("1 nm", "length", None, Some(1e-9), Some("nm"), None),
            ("1 NM", "length", None, Some(1852.0), Some("nmi"), None),
        ];
        for (t, k, u, val, id, per) in cases {
            let r = parse(t, k, u);
            assert_eq!(r["ok"], json!(true), "{t} -> {r}");
            near(r["value"].as_f64().unwrap_or(0.0), val.unwrap_or(0.0), 1e-12);
            assert_eq!(r["unit"].as_str(), id, "{t}");
            if let Some(p) = per {
                assert_eq!(r["per"].as_str(), Some(p), "{t}");
            }
        }
        for (t, k, code) in [
            ("12 abc", "length", "unit"),
            ("", "length", "empty"),
            ("abc", "length", "number"),
            ("5", "length", "bare"),
            ("12 m", "area", "unit"),
            ("1 Nm", "length", "unit"),
        ] {
            assert_eq!(parse(t, k, None), json!({ "ok": false, "code": code }), "{t}");
        }
        near(parse_to("3 yd", "length", "ft", None)["value"].as_f64().unwrap_or(0.0), 9.0, 0.0);
        near(parse_to("12'-6\"", "length", "m", None)["value"].as_f64().unwrap_or(0.0), 3.81, 1e-12);
        near(parse_to("45°", "angle", "rad", None)["value"].as_f64().unwrap_or(0.0), 0.7853981633974483, 1e-15);
        near(parse_to("1:3", "slope", "pct", None)["value"].as_f64().unwrap_or(0.0), 33.33333333333333, 1e-12);
        near(parse_to("100 °C", "temperature", "degf", None)["value"].as_f64().unwrap_or(0.0), 212.0, 1e-12);
        assert_eq!(format(3.81, "ft-in", None, 16, true, true), "12'-6\"");
        assert_eq!(format(0.7853981633974483, "dms", None, 16, true, true), "45°00'00\"");
        assert_eq!(format(0.5, "dms", Some(2), 16, true, true), "28°38'52.40\"");
        assert_eq!(format(1.0 / 3.0, "hv", None, 16, true, true), "3:1");
        assert_eq!(format(2.0, "riserun", None, 16, true, true), "2:1");
        assert_eq!(format(0.05, "riserun", None, 16, true, true), "1:20");
        assert_eq!(format(1000.0, "mm", None, 16, true, true), "1000000 mm");
        assert_eq!(format(1000.1234, "mm", Some(2), 16, true, false), "1000123.40 mm");
        assert_eq!(format(0.6096, "in", None, 16, true, true), "24 in");
        assert_eq!(format(0.6096, "in", None, 16, false, true), "24");
        assert_eq!(format(298.15, "degc", None, 16, true, true), "25°C");
        assert_eq!(format(0.05, "pct", None, 16, true, true), "5%");
        assert_eq!(format(0.7853981633974483, "deg", None, 16, true, true), "45°");
        assert_eq!(unit_name("mm", None), "mm");
        let tr = |k: &str| if k == "shell.units.mm" { "millimetre".to_string() } else { k.to_string() };
        assert_eq!(unit_name("mm", Some(&tr)), "millimetre");
        assert_eq!(unit_name("zz", None), "zz");
        assert_eq!(by_insunits(4), Some("mm".into()));
        assert_eq!(by_insunits(2), Some("ft".into()));
        assert_eq!(by_insunits(999), None);
        assert_eq!(insunits_of("mm"), 4);
        assert_eq!(insunits_of("mm2"), 0);
        near(angle_to_slope(std::f64::consts::PI / 4.0), 0.9999999999999999, 1e-15);
        near(slope_to_angle(1.0), 0.7853981633974483, 1e-15);
        // a few more sanity marks built from the JSON table
        assert_eq!(units_json()[0]["id"], json!("nm"));
        let _ = js_num_text(1.0);
    }
}
