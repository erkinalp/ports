//! typed-size.js — what a person types into a size box, read as one number (0.14 MW.164). DOM-free.
//!
//! `read_size(text, kind, bare)` → a value (millimeters, degrees, a whole count or a plain number) or the words why
//! not. `is_formula(text, names)` → true when the text belongs to the parameters (an equation: expr.js).
//!
//! Our own small recursive-descent reader (never eval):
//!   sum     := term (('+' | '-') term)*
//!   term    := unary (('*' | '/') unary)*
//!   unary   := ('-' | '+') unary | primary
//!   primary := quantity | '(' sum ')' unit?
//!   quantity := (number | whole ' ' n/d) unit? | feet inches
//!
//! "1 1/2" is one and a half; "1-1/2" is a subtraction. A unit on the bottom of a fraction names the whole fraction
//! (1/4in is a quarter inch). A number with no unit is millimeters (or degrees), or `bare` millimeters for a length
//! in the part's own unit (0.14 MW.358).

use crate::expr;
use crate::i18n::{F, t};
use crate::js;

pub const MAX_TEXT: usize = 200;
pub const MAX_DEPTH: usize = 20;

/// The result of [`read_size`].
#[derive(Clone, Debug, PartialEq)]
pub struct SizeValue {
    pub value: f64,
    pub note: String,
}

fn unit_factor(u: &str) -> f64 {
    match u {
        "cm" => 10.0,
        "m" => 1000.0,
        "in" | "\"" => 25.4,
        "ft" | "'" => 304.8,
        _ => 1.0,
    }
}

fn is_angle(u: &str) -> bool {
    u == "°" || u == "deg"
}

#[derive(Clone, Debug, PartialEq)]
struct Tok {
    /// "num", "unit", an operator, or "end".
    t: String,
    v: f64,
    u: String,
    whole: bool,
    space: bool,
}

fn end_tok() -> Tok {
    Tok { t: "end".into(), v: 0.0, u: String::new(), whole: false, space: false }
}

/// `NUMBER` at index `i` → (value, length in chars).
fn number_at(c: &[char], i: usize) -> Option<(f64, usize)> {
    let first = *c.get(i)?;
    let mut j = i;
    if first == '.' {
        j = j.saturating_add(1);
        let d = c.iter().skip(j).take_while(|x| x.is_ascii_digit()).count();
        if d == 0 {
            return None;
        }
        j = j.saturating_add(d);
    } else if first.is_ascii_digit() {
        let d = c.iter().skip(j).take_while(|x| x.is_ascii_digit()).count();
        j = j.saturating_add(d);
        if c.get(j) == Some(&'.') {
            let k = j.saturating_add(1);
            let d2 = c.iter().skip(k).take_while(|x| x.is_ascii_digit()).count();
            j = k.saturating_add(d2);
        }
    } else {
        return None;
    }
    if matches!(c.get(j), Some('e' | 'E')) {
        let mut k = j.saturating_add(1);
        if matches!(c.get(k), Some('+' | '-')) {
            k = k.saturating_add(1);
        }
        let d = c.iter().skip(k).take_while(|x| x.is_ascii_digit()).count();
        if d > 0 {
            j = k.saturating_add(d);
        }
    }
    let lit: String = c.get(i..j)?.iter().collect();
    Some((js::str_num(&lit), j.saturating_sub(i)))
}

/// `UNIT` at index `i` → (unit, length in chars).
fn unit_at(c: &[char], i: usize) -> Option<(String, usize)> {
    const WORDS: [&str; 6] = ["mm", "cm", "m", "in", "ft", "deg"];
    for w in WORDS {
        let wc: Vec<char> = w.chars().collect();
        let end = i.saturating_add(wc.len());
        if c.get(i..end) == Some(wc.as_slice()) {
            let next = c.get(end);
            let id = next.is_some_and(|ch| ch.is_ascii_alphabetic() || *ch == '_');
            if !id {
                return Some((w.to_string(), wc.len()));
            }
        }
    }
    let ch = *c.get(i)?;
    let mark = match ch {
        '°' | '"' | '\'' => ch,
        '″' | '”' => '"',
        '′' | '’' => '\'',
        _ => return None,
    };
    Some((mark.to_string(), 1))
}

fn op_of(c: char) -> Option<&'static str> {
    Some(match c {
        '+' => "+",
        '-' | '−' | '–' => "-",
        '*' | '×' | '·' => "*",
        '/' | '÷' => "/",
        '(' => "(",
        ')' => ")",
        _ => return None,
    })
}

fn tokenize(body: &str, raw: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = body.chars().collect();
    let mut out: Vec<Tok> = Vec::new();
    let mut i = 0usize;
    let mut space = false;
    while let Some(&ch) = c.get(i) {
        if ch.is_whitespace() {
            i = i.saturating_add(1);
            space = true;
            continue;
        }
        if let Some((v, len)) = number_at(&c, i) {
            let lit: String = c.get(i..i.saturating_add(len)).unwrap_or(&[]).iter().collect();
            out.push(Tok { t: "num".into(), v, u: String::new(), whole: lit.chars().all(|x| x.is_ascii_digit()), space });
            i = i.saturating_add(len);
        } else if let Some((u, len)) = unit_at(&c, i) {
            out.push(Tok { t: "unit".into(), v: 0.0, u, whole: false, space });
            i = i.saturating_add(len);
        } else if let Some(op) = op_of(ch) {
            out.push(Tok { t: op.into(), v: 0.0, u: String::new(), whole: false, space });
            i = i.saturating_add(1);
        } else {
            return Err(t("size.err.read", &[("text", F::S(raw.to_string()))]));
        }
        space = false;
    }
    out.push(end_tok());
    Ok(out)
}

#[derive(Clone, Debug)]
struct Val {
    v: f64,
    dim: Option<&'static str>,
    fraction: Option<(f64, String)>,
}

fn val(v: f64, dim: Option<&'static str>) -> Val {
    Val { v, dim, fraction: None }
}

fn refuse(key: &str, vars: &[(&str, F)]) -> String {
    t(key, vars)
}

struct Eval<'a> {
    tk: &'a [Tok],
    i: usize,
    depth: usize,
    bare: f64,
    raw: &'a str,
}

impl Eval<'_> {
    fn tk(&self, k: usize) -> Tok {
        self.tk.get(k).cloned().unwrap_or_else(end_tok)
    }
    fn unread(&self) -> String {
        t("size.err.read", &[("text", F::S(self.raw.to_string()))])
    }
    fn deeper(&mut self) -> Result<(), String> {
        self.depth = self.depth.saturating_add(1);
        if self.depth > MAX_DEPTH {
            return Err(refuse("size.err.deep", &[]));
        }
        Ok(())
    }
    fn with_unit(v: f64, u: &str) -> Val {
        val(v * unit_factor(u), Some(if is_angle(u) { "ang" } else { "len" }))
    }
    /// A number, a mixed number (and with `bare`, a fraction n/d) at token k → (value, next) or none.
    fn number_at(&self, k: usize, bare: bool) -> Option<(f64, usize)> {
        let a = self.tk(k);
        if a.t != "num" {
            return None;
        }
        let b = self.tk(k.saturating_add(1));
        let c = self.tk(k.saturating_add(2));
        let d = self.tk(k.saturating_add(3));
        if a.whole && b.t == "num" && b.whole && b.space && c.t == "/" && !c.space && d.t == "num" && d.whole && !d.space && b.v < d.v {
            return Some((a.v + b.v / d.v, k.saturating_add(4)));
        }
        if bare && a.whole && b.t == "/" && c.t == "num" && c.whole && c.v > 0.0 {
            return Some((a.v / c.v, k.saturating_add(3)));
        }
        Some((a.v, k.saturating_add(1)))
    }
    fn quantity(&mut self) -> Result<Val, String> {
        let Some((nv, next)) = self.number_at(self.i, false) else { return Err(self.unread()) };
        self.i = next;
        if self.tk(self.i).t != "unit" {
            return Ok(val(nv, None));
        }
        let u = self.tk(self.i).u;
        self.i = self.i.saturating_add(1);
        let mut q = Self::with_unit(nv, &u);
        q.fraction = Some((nv, u.clone()));
        // 1' 6" and 1ft 6in: feet with inches after them are one length
        if (u == "'" || u == "ft")
            && let Some((iv, inext)) = self.number_at(self.i, true)
        {
            let nt = self.tk(inext);
            if nt.t == "unit" && (nt.u == "\"" || nt.u == "in") {
                self.i = inext.saturating_add(1);
                return Ok(val(q.v + iv * unit_factor("in"), Some("len")));
            }
        }
        Ok(q)
    }
    fn primary(&mut self) -> Result<Val, String> {
        let t = self.tk(self.i);
        if t.t == "num" {
            return self.quantity();
        }
        if t.t != "(" {
            return Err(self.unread());
        }
        self.i = self.i.saturating_add(1);
        self.deeper()?;
        let inner = self.sum();
        self.depth = self.depth.saturating_sub(1);
        let inner = inner?;
        if self.tk(self.i).t != ")" {
            return Err(self.unread());
        }
        self.i = self.i.saturating_add(1);
        if self.tk(self.i).t != "unit" {
            return Ok(val(inner.v, inner.dim));
        }
        let u = self.tk(self.i).u;
        self.i = self.i.saturating_add(1);
        if inner.dim.is_some() {
            return Err(refuse("size.err.times", &[]));
        }
        Ok(Self::with_unit(inner.v, &u))
    }
    fn unary(&mut self) -> Result<Val, String> {
        let t = self.tk(self.i);
        if t.t != "-" && t.t != "+" {
            return self.primary();
        }
        let minus = t.t == "-";
        self.i = self.i.saturating_add(1);
        self.deeper()?;
        let a = self.unary();
        self.depth = self.depth.saturating_sub(1);
        let a = a?;
        Ok(val(if minus { -a.v } else { a.v }, a.dim))
    }
    fn term(&mut self) -> Result<Val, String> {
        let mut a = self.unary()?;
        loop {
            let t = self.tk(self.i).t;
            if t != "*" && t != "/" {
                break;
            }
            let op = t;
            self.i = self.i.saturating_add(1);
            let b = self.unary()?;
            if op == "*" {
                if a.dim.is_some() && b.dim.is_some() {
                    return Err(refuse("size.err.times", &[]));
                }
                a = val(a.v * b.v, a.dim.or(b.dim));
                continue;
            }
            if b.v == 0.0 {
                return Err(refuse("size.err.zero", &[]));
            }
            if b.dim.is_some() && a.dim.is_none() {
                if let Some((under, unit)) = &b.fraction {
                    a = Self::with_unit(a.v / under, unit);
                } else {
                    return Err(refuse("size.err.into_unit", &[]));
                }
            } else if b.dim.is_some() {
                return Err(refuse("size.err.by_unit", &[]));
            } else {
                a = val(a.v / b.v, a.dim);
            }
        }
        Ok(a)
    }
    fn sum(&mut self) -> Result<Val, String> {
        let mut a = self.term()?;
        loop {
            let t = self.tk(self.i).t;
            if t != "+" && t != "-" {
                break;
            }
            let op = t;
            self.i = self.i.saturating_add(1);
            let mut b = self.term()?;
            if a.dim.is_some() && b.dim.is_some() && a.dim != b.dim {
                return Err(refuse("size.err.mixed", &[]));
            }
            // 0.14 MW.358: a bare number beside a length is in the part's unit
            if self.bare != 1.0 {
                if a.dim == Some("len") && b.dim.is_none() {
                    b = val(b.v * self.bare, Some("len"));
                } else if b.dim == Some("len") && a.dim.is_none() {
                    a = val(a.v * self.bare, Some("len"));
                }
            }
            a = val(if op == "+" { a.v + b.v } else { a.v - b.v }, a.dim.or(b.dim));
        }
        Ok(a)
    }
    fn run(&mut self) -> Result<f64, String> {
        let r = self.sum()?;
        if self.tk(self.i).t == "unit" && r.dim.is_some() {
            return Err(refuse("size.err.times", &[]));
        }
        if self.tk(self.i).t != "end" {
            return Err(self.unread());
        }
        Ok(if r.dim.is_none() && self.bare != 1.0 { r.v * self.bare } else { r.v })
    }
}

/// `PREFIX`: a leading diameter or radius sign the box already says, dropped.
fn strip_prefix(raw: &str) -> String {
    let c: Vec<char> = raw.chars().collect();
    let mut i: usize;
    match c.first().copied() {
        Some('⌀' | 'Ø' | 'ø') => i = 1,
        Some('R' | 'r') => {
            let mut k = 1usize;
            while c.get(k).is_some_and(|x| x.is_whitespace()) {
                k = k.saturating_add(1);
            }
            if c.get(k).is_some_and(|x| x.is_ascii_digit() || *x == '.' || *x == '(') {
                i = k;
            } else {
                return raw.to_string();
            }
        }
        _ => return raw.to_string(),
    }
    while c.get(i).is_some_and(|x| x.is_whitespace()) {
        i = i.saturating_add(1);
    }
    c.get(i..).map(|x| x.iter().collect()).unwrap_or_default()
}

/// `PLAIN`: `^[-+]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$`.
fn plain_value(s: &str) -> Option<f64> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    if matches!(c.first(), Some('+' | '-')) {
        i = 1;
    }
    let (_, len) = number_at(&c, i)?;
    if i.saturating_add(len) != c.len() {
        return None;
    }
    Some(js::str_num(s))
}

/// A typed size → its value (millimeters, degrees, a whole count or a plain number), or the words why not.
/// `kind`: "length" (default) | "angle" | "count" | "number"; `bare`: millimeters in one unit-less number.
pub fn read_size(text: &str, kind: &str, bare: f64) -> Result<SizeValue, String> {
    let raw = js::trim(text);
    let refuse = |why: String| Err(why);
    if raw.is_empty() {
        return refuse(t("size.err.empty", &[]));
    }
    if js::len16(raw) > MAX_TEXT {
        return refuse(t("size.err.long", &[("n", F::N(js::f(MAX_TEXT)))]));
    }
    let body = strip_prefix(raw);
    let mut value;
    // a plain number, with or without the mm or ° the box has always ignored, is kept to the last digit
    // `body.replace(/\s*(?:mm|°)$/i, '')`
    let bc: Vec<char> = body.chars().collect();
    let n = bc.len();
    let mut cut = n;
    let mut has_mm_end = false;
    if n >= 2
        && bc.get(n.saturating_sub(2)).is_some_and(|c| c.eq_ignore_ascii_case(&'m'))
        && bc.get(n.saturating_sub(1)).is_some_and(|c| c.eq_ignore_ascii_case(&'m'))
    {
        cut = n.saturating_sub(2);
        has_mm_end = true;
    } else if bc.get(n.saturating_sub(1)) == Some(&'°') {
        cut = n.saturating_sub(1);
    }
    while cut > 0 && bc.get(cut.saturating_sub(1)).is_some_and(|c| c.is_whitespace()) {
        cut = cut.saturating_sub(1);
    }
    let pl: String = bc.get(..cut).unwrap_or(&[]).iter().collect();
    if let Some(num) = plain_value(&pl) {
        value = num;
        if kind == "length" && bare != 1.0 && !has_mm_end {
            value = js::prec_num(value * bare, 15);
        }
    } else {
        let tk = tokenize(&body, raw)?;
        for k in &tk {
            if k.t != "unit" {
                continue;
            }
            if kind == "count" || kind == "number" {
                return refuse(t("size.err.no_unit", &[]));
            }
            if kind == "angle" && !is_angle(&k.u) {
                return refuse(t("size.err.length_here", &[]));
            }
            if kind != "angle" && is_angle(&k.u) {
                return refuse(t("size.err.angle_here", &[]));
            }
        }
        let mut ev = Eval { tk: &tk, i: 0, depth: 0, bare: if kind == "length" { bare } else { 1.0 }, raw };
        value = ev.run()?;
        if value.is_finite() {
            value = js::prec_num(value, 15);
        }
    }
    if !value.is_finite() {
        return refuse(t("size.err.finite", &[]));
    }
    if kind == "count" {
        if (value - js::round(value)).abs() > 1e-9 {
            let shown = js::num_str(js::prec_num(value, 12));
            return refuse(t("size.err.whole", &[("v", F::S(shown))]));
        }
        value = js::round(value);
    }
    Ok(SizeValue { value: if value == 0.0 { 0.0 } else { value }, note: String::new() })
}

/// `isFormula(text, names)`: is this an equation (the parameters read it), not a size this reader takes?
pub fn is_formula(text: &str, names: &[String]) -> bool {
    let s = js::trim(text);
    if s.starts_with('=') {
        return true;
    }
    let have: std::collections::HashSet<&str> = names.iter().map(String::as_str).collect();
    if !have.is_empty()
        && let Ok(p) = expr::parse(s, None)
        && !p.uses.is_empty()
        && p.uses.iter().all(|n| have.contains(n.as_str()))
    {
        return true;
    }
    let body = strip_prefix(s);
    let c: Vec<char> = body.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut i = 0usize;
    while let Some(&ch) = c.get(i) {
        if ch.is_ascii_alphabetic() || ch == '_' {
            let mut j = i;
            while c.get(j).is_some_and(|x| x.is_ascii_alphanumeric() || *x == '_') {
                j = j.saturating_add(1);
            }
            words.push(c.get(i..j).unwrap_or(&[]).iter().collect());
            i = j;
        } else if let Some((_, len)) = number_at(&c, i) {
            i = i.saturating_add(len);
        } else {
            i = i.saturating_add(1);
        }
    }
    const UNIT_WORDS: [&str; 6] = ["mm", "cm", "m", "in", "ft", "deg"];
    words.iter().any(|w| !UNIT_WORDS.contains(&w.as_str()) && !w.eq_ignore_ascii_case("mm"))
        || body.chars().any(|x| matches!(x, '^' | '%' | '<' | '>' | '=' | '!'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(s: &str) -> f64 {
        match read_size(s, "length", 1.0) {
            Ok(v) => v.value,
            Err(e) => panic!("read_size({s:?}) failed: {e}"),
        }
    }
    fn err_key(s: &str, kind: &str, bare: f64) -> String {
        read_size(s, kind, bare).err().unwrap_or_default()
    }

    #[test]
    fn sizes_and_units() {
        assert_eq!(ok("1 1/2"), 1.5);
        assert_eq!(ok("1-1/2"), 0.5);
        assert_eq!(ok("1/4in"), 6.35);
        assert_eq!(ok("2in"), 50.8);
        assert_eq!(ok("1ft 6in"), 457.2);
        assert_eq!(ok("1' 6\""), 457.2);
        assert_eq!(ok("10mm"), 10.0);
        assert_eq!(ok("3/8in"), 9.525);
        assert_eq!(ok("2*3"), 6.0);
        assert_eq!(ok("1in + 2"), 27.4);
        assert_eq!(ok("(1+2)in"), 76.2);
        assert_eq!(ok("(1+2) in"), 76.2);
        assert_eq!(ok("25.4"), 25.4);
        assert_eq!(ok("Ø12.7"), 12.7);
        assert_eq!(ok("R5"), 5.0);
        assert_eq!(ok("12.7 mm"), 12.7);
        assert_eq!(ok("12.7mm"), 12.7);
        assert_eq!(ok("2.54cm"), 25.4);
        assert_eq!(ok("-1/2"), -0.5);
        assert_eq!(ok("+3"), 3.0);
        assert_eq!(ok("1.5e2"), 150.0);
        // angles
        assert_eq!(read_size("90°", "angle", 1.0).map(|v| v.value).unwrap_or(0.0), 90.0);
        assert!(read_size("1.5rad", "angle", 1.0).is_err());
        assert_eq!(read_size("90", "angle", 1.0).map(|v| v.value).unwrap_or(0.0), 90.0);
        assert_eq!(read_size("180deg", "angle", 1.0).map(|v| v.value).unwrap_or(0.0), 180.0);
        // counts and plain numbers
        assert_eq!(read_size("4", "count", 1.0).map(|v| v.value).unwrap_or(0.0), 4.0);
        assert!(read_size("4.5", "count", 1.0).is_err());
        assert_eq!(read_size("4.0", "count", 1.0).map(|v| v.value).unwrap_or(0.0), 4.0);
        assert_eq!(read_size("2.5", "number", 1.0).map(|v| v.value).unwrap_or(0.0), 2.5);
        // a bare number is the part's unit for a length
        assert_eq!(read_size("2", "length", 25.4).map(|v| v.value).unwrap_or(0.0), 50.8);
        assert_eq!(read_size("1 1/2", "length", 25.4).map(|v| v.value).unwrap_or(0.0), 38.1);
        assert_eq!(read_size("0.5", "length", 25.4).map(|v| v.value).unwrap_or(0.0), 12.7);
        assert_eq!(read_size("10mm", "length", 25.4).map(|v| v.value).unwrap_or(0.0), 10.0);
        assert_eq!(read_size("3/8in", "length", 25.4).map(|v| v.value).unwrap_or(0.0), 9.525);
        assert_eq!(read_size("1in + 2", "length", 25.4).map(|v| v.value).unwrap_or(0.0), 76.2);
        assert_eq!(read_size("2*3", "length", 25.4).map(|v| v.value).unwrap_or(0.0), 152.4);
        assert_eq!(read_size("90", "angle", 25.4).map(|v| v.value).unwrap_or(0.0), 90.0);
        assert_eq!(read_size("4", "count", 25.4).map(|v| v.value).unwrap_or(0.0), 4.0);
    }

    #[test]
    fn refused_text_says_why() {
        assert_eq!(err_key("", "length", 1.0), t("size.err.empty", &[]));
        assert!(!err_key("abc", "length", 1.0).is_empty());
        assert_eq!(err_key("mm", "length", 1.0), t("size.err.read", &[("text", F::S("mm".into()))]));
        assert_eq!(err_key("1/0", "length", 1.0), t("size.err.zero", &[]));
        assert_eq!(err_key("2mm*3mm", "length", 1.0), t("size.err.times", &[]));
        assert_eq!(err_key("1mm/2mm", "length", 1.0), t("size.err.by_unit", &[]));
        assert_eq!(err_key("1/(2mm)", "length", 1.0), t("size.err.into_unit", &[]));
        assert_eq!(read_size("1mm/2", "length", 1.0).map(|v| v.value).ok(), Some(0.5));
        assert_eq!(read_size("1/2mm", "length", 1.0).map(|v| v.value).ok(), Some(0.5));
        assert_eq!(read_size("2°", "length", 1.0).map(|v| v.value).ok(), Some(2.0));
        assert_eq!(err_key("2°+1", "length", 1.0), t("size.err.angle_here", &[]));
        assert_eq!(err_key("2mm+1", "angle", 1.0), t("size.err.length_here", &[]));
        assert_eq!(err_key("2mm+1", "count", 1.0), t("size.err.no_unit", &[]));
        assert_eq!(err_key("2mm+1", "number", 1.0), t("size.err.no_unit", &[]));
        assert!(err_key("4.5", "count", 1.0).contains("4.5"));
        assert_eq!(err_key(&"1".repeat(201), "length", 1.0), t("size.err.long", &[("n", F::N(200.0))]));
        assert_eq!(err_key(&format!("{}1{}", "(".repeat(25), ")".repeat(25)), "length", 1.0), t("size.err.deep", &[]));
        assert_eq!(err_key("2mm 3", "length", 1.0), t("size.err.read", &[("text", F::S("2mm 3".into()))]));
        assert_eq!(err_key("2 (3)", "length", 1.0), t("size.err.read", &[("text", F::S("2 (3)".into()))]));
    }

    #[test]
    fn formulas_are_told_from_sizes() {
        let names = vec!["width".to_string(), "height".to_string()];
        assert!(is_formula("=width/2", &names));
        assert!(is_formula("width/2", &names));
        assert!(is_formula("width + height", &names));
        assert!(is_formula("width", &[]));
        assert!(!is_formula("25.4", &names));
        assert!(!is_formula("1in + 2", &names));
        assert!(!is_formula("12.7mm", &names));
        assert!(is_formula("sin(30)", &names));
        assert!(is_formula("width^2", &names));
        assert!(is_formula("50%", &names));
        assert!(!is_formula("2 MM", &names));
        assert!(!is_formula("2MM", &names));
        assert!(is_formula("width + unknown", &names));
    }
}
