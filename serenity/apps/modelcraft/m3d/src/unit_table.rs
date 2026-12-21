//! unit-table.js — the one table of units every CadCraft app uses (0.7 UNITS; canonical in lib/units/; the
//! JavaScript 0.14.0 copy is BimCraft's `app/unit-table.js`). No DOM, no imports; every value is held in the base
//! unit: length metre, area square metre, volume cubic metre, mass kilogram, temperature kelvin (an offset scale: a
//! temperature is absolute), angle radian and slope grade (rise / run).
//!
//! Ported function for function: `UNITS`, `unit`, `unitsOf`, `factor`, `exact`, `convert`, `toBase`, `fromBase`,
//! `angleToSlope`, `slopeToAngle`, `unitOfMark`, `readNumber`, `parse`, `parseTo`, `format`, `byInsunits`,
//! `insunitsOf`. The 69 rows (marks, exact fractions, square/cubic aliases, sources) are in `unit_data.rs`, generated
//! from the JS table so nothing is retyped.

#![allow(clippy::arithmetic_side_effects)]

/// The kinds, in the table's order.
pub const KINDS: [&str; 7] = ["length", "area", "volume", "mass", "temperature", "angle", "slope"];
/// The base unit of each kind.
pub const BASE: [(&str, &str); 7] =
    [("length", "m"), ("area", "m2"), ("volume", "m3"), ("mass", "kg"), ("temperature", "kelvin"), ("angle", "rad"), ("slope", "riserun")];

/// One row of the table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    pub id: &'static str,
    pub kind: &'static str,
    pub mark: &'static str,
    pub n: f64,
    pub d: f64,
    pub pi: bool,
    pub on: bool,
    pub dec: u8,
    pub ins: Option<i32>,
    pub sys: &'static str,
    pub pre: f64,
    pub bare: Option<&'static str>,
    pub src: &'static str,
    pub cs: bool,
    pub marks: &'static [&'static str],
}

impl Unit {
    /// `(x.pi ? Math.PI : 1) * n / d`
    pub fn factor(&self) -> f64 {
        (if self.pi { std::f64::consts::PI } else { 1.0 }) * self.n / self.d
    }
}

/// Every unit, in list order (each kind in its own run).
pub static UNITS: &[Unit] = include!("unit_data.rs");

pub fn unit(id: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|u| u.id == id)
}

pub fn units_of(kind: &str) -> Vec<&'static Unit> {
    UNITS.iter().filter(|u| u.kind == kind).collect()
}

/// `factor(id)`: base units in one (NaN when there is no such unit).
pub fn factor(id: &str) -> f64 {
    unit(id).map_or(f64::NAN, Unit::factor)
}

/// The exact fraction behind a unit: `n / d`, times π when `pi`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exact {
    pub n: f64,
    pub d: f64,
    pub pi: bool,
}

pub fn exact(id: &str) -> Option<Exact> {
    unit(id).map(|u| Exact { n: u.n, d: u.d, pi: u.pi })
}

/// A number in a unit → the base (slopes: H:V 3 → 1/3, percent 2 → 0.02).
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

/// The base → a number in a unit.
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

/// A value from one unit to another of the same kind (slopes: through the grade). NaN when they do not go together.
pub fn convert(v: f64, from: &str, to: &str) -> f64 {
    let (Some(a), Some(b)) = (unit(from), unit(to)) else { return f64::NAN };
    if a.kind != b.kind || !v.is_finite() {
        return f64::NAN;
    }
    if a.kind == "slope" {
        return from_base(to_base(v, from), to);
    }
    if a.kind == "temperature" {
        if a == b {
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
    if a == b || a.factor() == b.factor() {
        return v;
    }
    if a.pi == b.pi {
        return v * (a.n * b.d) / (a.d * b.n);
    }
    v * a.factor() / b.factor()
}

/// An angle (radians) ↔ a slope (grade).
pub fn angle_to_slope(rad: f64) -> f64 {
    rad.tan()
}
pub fn slope_to_angle(grade: f64) -> f64 {
    grade.atan()
}

fn norm_mark(m: &str) -> String {
    // String(m).replace(/\s+/g, ' ').replace(/\s*\.$/, '').trim()
    let mut s = String::with_capacity(m.len());
    let mut in_ws = false;
    for c in m.chars() {
        if c.is_whitespace() {
            if !in_ws {
                s.push(' ');
                in_ws = true;
            }
        } else {
            in_ws = false;
            s.push(c);
        }
    }
    if s.ends_with('.') {
        let stripped = s.trim_end_matches('.');
        if s.len() == stripped.len().saturating_add(1) {
            // remove the whitespace before a final dot too: `\s*\.$`
            let before = s.strip_suffix('.').unwrap_or("");
            s = before.trim_end_matches(' ').to_string();
        }
    }
    s.trim().to_string()
}

/// The unit a mark names in a kind, or None ("nm" → nm, "NM" → nmi, "Nm" → None: it could be either).
pub fn unit_of_mark(mark: &str, kind: &str) -> Option<&'static str> {
    let nm = norm_mark(mark);
    // exact first, first in table order (the JS EXACT map keeps the first row that has the mark)
    for u in UNITS {
        if u.kind != kind {
            continue;
        }
        for m in u.marks {
            if norm_mark(m) == nm {
                return Some(u.id);
            }
        }
    }
    let low = nm.to_lowercase();
    let mut found: Option<&'static Unit> = None;
    let mut many = false;
    for u in UNITS {
        if u.kind != kind {
            continue;
        }
        if u.marks.iter().any(|m| norm_mark(m).to_lowercase() == low) {
            if found.is_some_and(|f| f.id != u.id) {
                many = true;
            } else {
                found.get_or_insert(u);
            }
        }
    }
    if many {
        return None;
    }
    let u = found?;
    if u.cs { None } else { Some(u.id) }
}

const NUM_PAT: &str = r"(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?";

/// "6", "6.5", "6 1/2", "6-1/2", "1/2" → a number, else None.
pub fn read_number(s: &str) -> Option<f64> {
    let pat = format!(r"^({NUM_PAT})(?:(?:\s+|\s*-\s*)(\d+)\s*/\s*(\d+))?$|^(\d+)\s*/\s*(\d+)$");
    let rx = regex::Regex::new(&pat).ok()?;
    let t = s.trim();
    let caps = rx.captures(t)?;
    if let Some(num) = caps.get(4) {
        let den = caps.get(5).and_then(|m| m.as_str().parse::<f64>().ok())?;
        if den == 0.0 {
            return None;
        }
        return num.as_str().parse::<f64>().ok().map(|n| n / den);
    }
    let whole = caps.get(1).and_then(|m| m.as_str().parse::<f64>().ok())?;
    if let Some(fr) = caps.get(2) {
        let den = caps.get(3).and_then(|m| m.as_str().parse::<f64>().ok())?;
        if den == 0.0 {
            return None;
        }
        let mixed = !whole_part_has_dot_or_exp(caps.get(1).map_or("", |m| m.as_str()));
        if !mixed {
            return None;
        }
        return Some(whole + fr.as_str().parse::<f64>().ok()? / den);
    }
    Some(whole)
}

fn whole_part_has_dot_or_exp(s: &str) -> bool {
    s.contains('.') || s.contains('e') || s.contains('E')
}

fn clean_text(text: &str) -> String {
    let s: String = text
        .chars()
        .map(|c| match c {
            '\u{2032}' | '\u{2019}' | '\u{2018}' | '`' | '\u{00b4}' => '\'',
            '\u{2033}' | '\u{201c}' | '\u{201d}' => '"',
            '\u{2212}' | '\u{2013}' | '\u{2014}' => '-',
            other => other,
        })
        .collect();
    let s = s.replace("''", "\"");
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            in_ws = false;
            out.push(c);
        }
    }
    out.trim().to_string()
}

/// Why a typed value was refused (`parse`'s error code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseCode {
    Empty,
    Unit,
    Number,
    Bare,
}

impl ParseCode {
    pub fn code(self) -> &'static str {
        match self {
            ParseCode::Empty => "empty",
            ParseCode::Unit => "unit",
            ParseCode::Number => "number",
            ParseCode::Bare => "bare",
        }
    }
}

/// A typed value that parsed: `value` in the base unit, `unit` the id of what was typed, `amount` the number in
/// unit `per` (12'6" → 150, 'in').
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub value: f64,
    pub unit: String,
    pub amount: f64,
    pub per: String,
}

type PResult = Result<Parsed, ParseCode>;

fn fail(code: ParseCode) -> PResult {
    Err(code)
}

fn done(value: f64, id: &str) -> PResult {
    if !value.is_finite() {
        return fail(ParseCode::Number);
    }
    Ok(Parsed { value, unit: id.to_string(), amount: from_base(value, id), per: id.to_string() })
}

fn done_amt(value: f64, id: &str, amount: f64, per: &str) -> PResult {
    if !value.is_finite() {
        return fail(ParseCode::Number);
    }
    Ok(Parsed { value, unit: id.to_string(), amount, per: per.to_string() })
}

/// A typed value of a kind → the base value and the unit typed; `bare_unit` is the unit a bare number is read in.
pub fn parse(text: &str, kind: &str, bare_unit: Option<&str>) -> PResult {
    let mut s = clean_text(text);
    if s.is_empty() {
        return fail(ParseCode::Empty);
    }
    let mut sign = 1.0;
    if let Some(rest) = s.strip_prefix('-') {
        sign = -1.0;
        s = rest.trim().to_string();
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest.trim().to_string();
    }
    if s.is_empty() {
        return fail(ParseCode::Number);
    }
    let r = parse_abs(&s, kind, bare_unit);
    match r {
        Ok(mut p) if sign < 0.0 => {
            p.amount = -p.amount;
            p.value = if unit(&p.per).is_some_and(|u| u.pre != 0.0) { to_base(p.amount, &p.per) } else { -p.value };
            Ok(p)
        }
        other => other,
    }
}

/// `parse()`, with the value in unit `to` (same kind) and one rounding.
pub fn parse_to(text: &str, kind: &str, to: &str, bare_unit: Option<&str>) -> PResult {
    let mut r = parse(text, kind, bare_unit)?;
    r.value = if kind == "slope" { from_base(r.value, to) } else { convert(r.amount, &r.per, to) };
    Ok(r)
}

fn parse_abs(s: &str, kind: &str, bare_unit: Option<&str>) -> PResult {
    if kind == "length"
        && (s.contains('\'') || s.contains('"'))
        && let Some(v) = feet_inches(s)
    {
        return done_amt(to_base(v, "in"), "ft-in", v, "in");
    }
    if kind == "length"
        && let Ok(rx) = regex::Regex::new(r"^(.+?)\s*(?:ft|foot|feet)\s*(.+?)\s*(?:in|inch|inches)$")
        && let Some(c) = rx.captures(s)
    {
        let f = c.get(1).and_then(|m| read_number(m.as_str()));
        let i = c.get(2).and_then(|m| read_number(m.as_str()));
        if let (Some(f), Some(i)) = (f, i) {
            let inches = f * 12.0 + i;
            return done_amt(to_base(inches, "in"), "ft-in", inches, "in");
        }
    }
    if kind == "angle"
        && let Ok(rx) = regex::Regex::new(r#"(?i)['"]|°\s*\d|\d\s*d\s*\d|\d\s*d$"#)
        && rx.is_match(s)
        && let Some(v) = dms(s)
    {
        return done_amt(to_base(v, "deg"), "dms", v, "deg");
    }
    if kind == "slope"
        && let Some(r) = slope(s, bare_unit)
    {
        return r;
    }
    let pat = format!(r"^({NUM_PAT}(?:(?:\s+|\s*-\s*)\d+\s*/\s*\d+)?|\d+\s*/\s*\d+)\s*(.*)$");
    let Ok(rx) = regex::Regex::new(&pat) else { return fail(ParseCode::Number) };
    let Some(c) = rx.captures(s) else { return fail(ParseCode::Number) };
    let Some(n) = c.get(1).and_then(|m| read_number(m.as_str())) else { return fail(ParseCode::Number) };
    let mark = c.get(2).map_or("", |m| m.as_str()).trim().to_string();
    if mark.is_empty() {
        let Some(bu) = bare_unit.filter(|b| unit(b).is_some_and(|u| u.kind == kind)) else {
            return fail(ParseCode::Bare);
        };
        let b = unit(bu).and_then(|u| u.bare).unwrap_or(bu);
        return done_amt(to_base(n, b), bu, n, b);
    }
    let Some(id) = unit_of_mark(&mark, kind) else { return fail(ParseCode::Unit) };
    done_amt(to_base(n, id), id, n, id)
}

fn feet_inches(s: &str) -> Option<f64> {
    if !s.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    // replace `\s*-\s*(?=\d+\s*/)` with a space: a fraction's minus reads as a whole + fraction
    let prepared =
        regex::Regex::new(r"\s*-\s*(\d+\s*/)").ok().map(|rx| rx.replace_all(s, " $1").to_string()).unwrap_or_else(|| s.to_string());
    let rx = regex::Regex::new(r#"^(?:([\d./ ]+?)\s*')?\s*(?:-?\s*([\d./ -]+?)\s*"?)?$"#).ok()?;
    let caps = rx.captures(&prepared)?;
    let ft_c = caps.get(1);
    let in_c = caps.get(2);
    if ft_c.is_none() && in_c.is_none() {
        return None;
    }
    if ft_c.is_none() && !s.ends_with('"') {
        return None;
    }
    let ft = match ft_c {
        Some(m) => read_number(m.as_str())?,
        None => 0.0,
    };
    let inch = match in_c {
        Some(m) if !m.as_str().trim().is_empty() => {
            let replaced = m.as_str().replace('-', " ");
            read_number(&replaced)?
        }
        _ => 0.0,
    };
    Some(ft * 12.0 + inch)
}

fn dms(s: &str) -> Option<f64> {
    let rx =
        regex::Regex::new(r#"(?i)^(\d+(?:\.\d+)?)\s*(?:°|d)\s*(?:(\d+(?:\.\d+)?)\s*(?:'|m))?\s*(?:(\d+(?:\.\d+)?)\s*(?:"|s))?$"#).ok()?;
    let c = rx.captures(s)?;
    let dg: f64 = c.get(1)?.as_str().parse().ok()?;
    let mi: f64 = c.get(2).map_or(Ok(0.0), |m| m.as_str().parse()).ok()?;
    let se: f64 = c.get(3).map_or(Ok(0.0), |m| m.as_str().parse()).ok()?;
    if mi >= 60.0 || se >= 60.0 {
        return None;
    }
    Some(dg + mi / 60.0 + se / 3600.0)
}

fn slope(s: &str, bare_unit: Option<&str>) -> Option<PResult> {
    let np: &str = NUM_PAT;
    let f = |c: &regex::Captures, i: usize| -> Option<f64> { c.get(i)?.as_str().parse::<f64>().ok() };
    let pct = regex::Regex::new(&format!(r"^({np})\s*%$")).ok()?;
    if let Some(c) = pct.captures(s) {
        let v = f(&c, 1)?;
        return Some(done(v / 100.0, "pct"));
    }
    let hv = regex::Regex::new(&format!(r"(?i)^({np})\s*H\s*:\s*({np})\s*V$")).ok()?;
    if let Some(c) = hv.captures(s) {
        let a = f(&c, 1)?;
        let b = f(&c, 2)?;
        return Some(done(b / a, "hv"));
    }
    let vh = regex::Regex::new(&format!(r"(?i)^({np})\s*V\s*:\s*({np})\s*H$")).ok()?;
    if let Some(c) = vh.captures(s) {
        let a = f(&c, 1)?;
        let b = f(&c, 2)?;
        return Some(done(a / b, "riserun"));
    }
    let ratio = regex::Regex::new(&format!(r"(?i)^({np})\s*(:|/|in)\s*({np})$")).ok()?;
    if let Some(c) = ratio.captures(s) {
        let a = f(&c, 1)?;
        let sep = c.get(2).map_or("", |m| m.as_str());
        let b = f(&c, 3)?;
        if sep == ":" && bare_unit == Some("hv") {
            return Some(done(b / a, "hv"));
        }
        if b != 0.0 {
            return Some(done(a / b, "riserun"));
        }
        return Some(fail(ParseCode::Number));
    }
    None
}

/// How `format` writes a value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormatOpts {
    /// decimals; the unit's own when None
    pub dec: Option<u8>,
    /// ft-in: inches to 1/den
    pub den: u32,
    /// with the mark
    pub mark: bool,
    /// drop trailing zeros
    pub trim: bool,
}

impl Default for FormatOpts {
    fn default() -> Self {
        FormatOpts { dec: None, den: 16, mark: true, trim: true }
    }
}

fn fmt_num(v: f64, dec: u8, trim: bool) -> String {
    if !v.is_finite() {
        return crate::js::num_str(v);
    }
    let d = usize::from(dec);
    let r = crate::js::str_num(&crate::js::to_fixed(v, d));
    let r = if r == 0.0 { 0.0 } else { r };
    let mut s = crate::js::to_fixed(r, d);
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

fn pad_start(s: &str, width: usize, ch: char) -> String {
    let n = s.chars().count();
    if n >= width {
        return s.to_string();
    }
    let mut out = String::with_capacity(width);
    for _ in 0..width.saturating_sub(n) {
        out.push(ch);
    }
    out.push_str(s);
    out
}

/// A value in the base unit as text in unit `id` (`format(3.81, "ft-in", ..)` → `12'-6"`).
pub fn format(value: f64, id: &str, opts: FormatOpts) -> String {
    let Some(u) = unit(id) else { return String::new() };
    if !value.is_finite() {
        return String::new();
    }
    let d = opts.dec.unwrap_or(u.dec);
    if id == "ft-in" {
        if opts.den == 0 {
            return String::new();
        }
        let neg = value < 0.0;
        let den = f64::from(opts.den);
        let mut n = crate::js::round(from_base(value, "in").abs() * den);
        let ft = (n / (12.0 * den)).floor();
        n -= ft * 12.0 * den;
        let inch = (n / den).floor();
        let mut fnv = n - inch * den;
        let mut fdv = den;
        while fnv != 0.0 && fnv % 2.0 == 0.0 && fdv % 2.0 == 0.0 {
            fnv /= 2.0;
            fdv /= 2.0;
        }
        let zero = ft == 0.0 && inch == 0.0 && fnv == 0.0;
        let mut out = String::new();
        if neg && !zero {
            out.push('-');
        }
        out.push_str(&format!("{ft}'-{inch}"));
        if fnv != 0.0 {
            out.push_str(&format!(" {fnv}/{fdv}"));
        }
        out.push('"');
        return out;
    }
    if id == "dms" {
        let neg = value < 0.0;
        let p = 10f64.powi(i32::from(d));
        let mut t = crate::js::round(from_base(value, "deg").abs() * 3600.0 * p);
        let dg = (t / (3600.0 * p)).floor();
        t -= dg * 3600.0 * p;
        let mi = (t / (60.0 * p)).floor();
        t -= mi * 60.0 * p;
        let sec = crate::js::to_fixed(t / p, usize::from(d));
        let sec_n = crate::js::str_num(&sec);
        let mut out = String::new();
        if neg && (dg != 0.0 || mi != 0.0 || sec_n != 0.0) {
            out.push('-');
        }
        out.push_str(&format!("{dg}°"));
        out.push_str(&pad_start(&format!("{mi}"), 2, '0'));
        out.push('\'');
        let w = if d > 0 { 3usize.saturating_add(usize::from(d)) } else { 2 };
        out.push_str(&pad_start(&sec, w, '0'));
        out.push('"');
        return out;
    }
    if id == "hv" {
        return if value == 0.0 { "∞:1".to_string() } else { format!("{}:1", fmt_num(1.0 / value, d, opts.trim)) };
    }
    if id == "riserun" {
        return if value.abs() >= 1.0 || value == 0.0 {
            format!("{}:1", fmt_num(value, d, opts.trim))
        } else {
            format!("1:{}", fmt_num(1.0 / value, d, opts.trim))
        };
    }
    let v = from_base(value, id);
    let s = fmt_num(v, d, opts.trim);
    if !opts.mark {
        return s;
    }
    if id == "pct" || id == "deg" || (u.kind == "temperature" && u.mark.starts_with('°')) {
        format!("{s}{}", u.mark)
    } else {
        format!("{s} {}", u.mark)
    }
}

/// DWG / DXF `$INSUNITS` → a length unit id (1 in, 2 ft, 4 mm, 6 m, 21 US survey ft …).
pub fn by_insunits(code: i32) -> Option<&'static str> {
    UNITS.iter().find(|u| u.ins == Some(code) && u.kind == "length").map(|u| u.id)
}

/// A length unit id → its `$INSUNITS` code (0 when unknown or none).
pub fn insunits_of(id: &str) -> i32 {
    unit(id).and_then(|u| u.ins).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9, "{a} != {b}");
    }

    #[test]
    fn table_and_factors() {
        assert_eq!(UNITS.len(), 69);
        let ids: Vec<&str> = UNITS.iter().map(|u| u.id).collect();
        for k in KINDS {
            assert!(!units_of(k).is_empty(), "{k}");
            assert!(unit(BASE.iter().find(|(x, _)| *x == k).map(|(_, b)| *b).unwrap_or("")).is_some());
        }
        assert!(ids.contains(&"ft-in") && ids.contains(&"acre") && ids.contains(&"riserun"));
        close(factor("ft"), 0.3048);
        close(factor("in"), 0.0254);
        close(factor("deg"), std::f64::consts::PI / 180.0);
        close(factor("acre"), 4046.8564224);
        assert!(factor("nope").is_nan());
        assert_eq!(exact("ft-in").map(|e| (e.n, e.d, e.pi)), Some((3048.0, 1e4, false)));
    }

    #[test]
    fn conversions_as_the_js() {
        close(convert(1.0, "m", "ft"), 3.2808398950131235);
        close(convert(1.0, "ft", "in"), 12.0);
        close(convert(180.0, "deg", "rad"), std::f64::consts::PI);
        close(convert(1.0, "deg", "gon"), 1.1111111111111112);
        close(convert(0.02, "pct", "hv"), 5000.0);
        close(convert(0.5, "hv", "pct"), 200.0);
        close(convert(20.0, "degc", "degf"), 68.0);
        close(convert(32.0, "degf", "degc"), 0.0);
        close(convert(0.0, "degc", "kelvin"), 273.15);
        close(convert(100.0, "mm2", "m2"), 0.0001);
        close(convert(2.0, "m3", "l"), 2000.0);
        close(convert(1.0, "lb", "kg"), 0.45359237);
        close(convert(1.0, "acre", "m2"), 4046.8564224);
        assert!(convert(1.0, "m", "kg").is_nan());
        close(angle_to_slope(std::f64::consts::FRAC_PI_4), 1.0);
        close(slope_to_angle(1.0), std::f64::consts::FRAC_PI_4);
    }

    #[test]
    fn marks_follow_the_js() {
        assert_eq!(unit_of_mark("nm", "length"), Some("nm"));
        assert_eq!(unit_of_mark("NM", "length"), Some("nmi"));
        assert_eq!(unit_of_mark("Nm", "length"), None);
        assert_eq!(unit_of_mark("sqm", "area"), Some("m2"));
        assert_eq!(unit_of_mark("sq m", "area"), Some("m2"));
        assert_eq!(unit_of_mark("ft", "length"), Some("ft"));
        assert_eq!(unit_of_mark("FT", "length"), Some("ft"));
        assert_eq!(unit_of_mark("meters", "length"), Some("m"));
        assert_eq!(unit_of_mark("deg C", "temperature"), Some("degc"));
        assert_eq!(unit_of_mark("x", "length"), None);
    }

    #[test]
    fn read_numbers_and_parse() {
        assert_eq!(read_number("6"), Some(6.0));
        assert_eq!(read_number("6.5"), Some(6.5));
        assert_eq!(read_number("6 1/2"), Some(6.5));
        assert_eq!(read_number("6-1/2"), Some(6.5));
        assert_eq!(read_number("1/2"), Some(0.5));
        assert_eq!(read_number("x"), None);
        assert_eq!(read_number(""), None);

        let p = parse("3 yd", "length", Some("ft")).unwrap();
        close(p.value, 2.7432);
        assert_eq!((p.unit.as_str(), p.amount, p.per.as_str()), ("yd", 3.0, "yd"));
        let p = parse("12'6\"", "length", Some("m")).unwrap();
        close(p.value, 3.81);
        assert_eq!((p.unit.as_str(), p.amount, p.per.as_str()), ("ft-in", 150.0, "in"));
        let p = parse("12' 6 1/2\"", "length", Some("m")).unwrap();
        close(p.value, 3.8227);
        close(p.amount, 150.5);
        let p = parse("3 ft 6 in", "length", Some("m")).unwrap();
        close(p.value, 1.0668);
        let p = parse("6\"", "length", Some("m")).unwrap();
        close(p.value, 0.1524);
        let p = parse("1/2\"", "length", Some("m")).unwrap();
        close(p.value, 0.0127);
        assert_eq!(parse("45°30'15\"", "length", None).unwrap_err(), ParseCode::Unit);
        let p = parse("45°30'15\"", "angle", Some("rad")).unwrap();
        close(p.value, 0.7941975317095864);
        close(p.amount, 45.50416666666667);
        let p = parse("2%", "slope", None).unwrap();
        close(p.value, 0.02);
        let p = parse("3H:1V", "slope", None).unwrap();
        close(p.value, 1.0 / 3.0);
        let p = parse("3:1", "slope", Some("hv")).unwrap();
        close(p.value, 1.0 / 3.0);
        let p = parse("3:1", "slope", None).unwrap();
        close(p.value, 3.0);
        let p = parse("6/12", "slope", None).unwrap();
        close(p.value, 0.5);
        let p = parse("100 mm", "length", Some("m")).unwrap();
        close(p.value, 0.1);
        let p = parse("100", "length", Some("m")).unwrap();
        assert_eq!(p.value, 100.0);
        let p = parse("100", "length", Some("ft-in")).unwrap();
        close(p.value, 2.54);
        assert_eq!(p.amount, 100.0);
        assert_eq!(p.per, "in");
        assert_eq!(parse("10", "length", None).unwrap_err(), ParseCode::Bare);
        assert_eq!(parse("10 xx", "length", Some("m")).unwrap_err(), ParseCode::Unit);
        assert_eq!(parse("", "length", Some("m")).unwrap_err(), ParseCode::Empty);
        assert_eq!(parse("--", "length", Some("m")).unwrap_err(), ParseCode::Number);
        let p = parse("-40 degC", "temperature", Some("degf")).unwrap();
        close(p.value, 233.15);
        assert_eq!(p.amount, -40.0);
        let p = parse("-40 degF", "temperature", Some("degc")).unwrap();
        close(p.value, 233.15);
        let p = parse("100", "temperature", Some("degc")).unwrap();
        close(p.value, 373.15);
        let p = parse("0", "temperature", Some("degc")).unwrap();
        close(p.value, 273.15);
        let p = parse("0", "temperature", Some("degf")).unwrap();
        close(p.value, 255.3722222222222);
        let p = parse_to("3 yd", "length", "ft", None).unwrap();
        assert_eq!(p.value, 9.0);
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn formatting_as_the_js() {
        let f = |v: f64, id: &str| format(v, id, FormatOpts::default());
        assert_eq!(f(3.81, "ft-in"), "12'-6\"");
        assert_eq!(f(0.785398, "dms"), "45°00'00\"");
        assert_eq!(f(1.0 / 3.0, "hv"), "3:1");
        assert_eq!(f(0.5, "riserun"), "1:2");
        assert_eq!(f(2.0, "riserun"), "2:1");
        assert_eq!(f(1.0, "m"), "1 m");
        assert_eq!(f(0.001, "mm"), "1 mm");
        assert_eq!(f(0.0254, "in"), "1 in");
        assert_eq!(f(293.15, "degc"), "20°C");
        assert_eq!(f(293.15, "degf"), "68°F");
        assert_eq!(f(0.02, "pct"), "2%");
        assert_eq!(format(3.0, "ft-in", FormatOpts { mark: false, ..FormatOpts::default() }), "9'-10 1/8\"");
        assert_eq!(format(1.0, "m", FormatOpts { mark: false, ..FormatOpts::default() }), "1");
    }

    #[test]
    fn insunits_and_twos() {
        assert_eq!(by_insunits(1), Some("in"));
        assert_eq!(by_insunits(2), Some("ft"));
        assert_eq!(by_insunits(4), Some("mm"));
        assert_eq!(by_insunits(6), Some("m"));
        assert_eq!(by_insunits(21), Some("usft"));
        assert_eq!(by_insunits(0), None);
        assert_eq!(by_insunits(999), None);
        assert_eq!(insunits_of("m"), 6);
        assert_eq!(insunits_of("nope"), 0);
    }
}

/// The unit's name in the page's language: tr('shell.units.<id>') when the words are there, else the mark.
pub fn unit_name(id: &str, tr: Option<&dyn Fn(&str) -> String>) -> String {
    let Some(u) = unit(id) else { return id.to_string() };
    if let Some(tr) = tr {
        let key = format!("shell.units.{id}");
        let w = tr(&key);
        if !w.is_empty() && w != key {
            return w;
        }
    }
    u.mark.to_string()
}
