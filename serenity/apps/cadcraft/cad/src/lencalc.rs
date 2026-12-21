//! lencalc.js (0.6 DF.3, shared; canonical in CadCraft): arithmetic over typed lengths — a never-eval expression
//! evaluator over lengths (handed in as `atom`), plain numbers, names (optional lookup), the four functions abs/round/
//! ceil/floor, length-unit algebra (two lengths multiplied = area, a plain number divided by a length = ratio), the
//! length's own marks (fractions, 6-1/2, 12'-6", exponents 1.5e-3) and errors that say where.

#![allow(clippy::indexing_slicing, clippy::too_many_lines, clippy::cast_possible_truncation, clippy::needless_range_loop)]

use serde_json::{Value, json};

pub const CALC_ERRORS: [&str; 12] =
    ["char", "end", "paren", "extra", "length", "divide", "deep", "long", "area", "ratio", "function", "number"];

/// One length as the app's own parser read it.
#[derive(Clone, Copy, Debug)]
pub struct Atom {
    pub value: f64,
    pub unit: bool,
}
/// A name lookup's answer.
#[derive(Clone, Copy, Debug)]
pub enum NameRes {
    Val { value: f64, unit: bool },
    Broken,
}
/// `calc` options: limits, what a plain number is when used as a length, and the optional name lookup.
pub struct CalcOpt<'a> {
    pub max_length: usize,
    pub max_depth: i64,
    pub plain: f64,
    pub name: Option<&'a dyn Fn(&str) -> Option<NameRes>>,
}
impl Default for CalcOpt<'_> {
    fn default() -> Self {
        CalcOpt { max_length: 500, max_depth: 50, plain: 1.0, name: None }
    }
}
#[derive(Debug)]
struct CErr {
    code: &'static str,
    pos: usize,
    text: String,
}
fn err(code: &'static str, pos: usize, text: &str) -> CErr {
    CErr { code, pos, text: text.to_string() }
}
fn is_minus(c: char) -> bool {
    c == '-' || c == '−' || c == '–'
}
fn op_of(c: char) -> char {
    match c {
        '×' => '*',
        '÷' => '/',
        c if is_minus(c) => '-',
        other => other,
    }
}
fn is_mark(c: char) -> bool {
    let u = c as u32;
    (0x300..=0x36f).contains(&u)
        || (0x1ab0..=0x1aff).contains(&u)
        || (0x1dc0..=0x1dff).contains(&u)
        || (0x20d0..=0x20ff).contains(&u)
        || (0xfe20..=0xfe2f).contains(&u)
}
fn word_char(c: char) -> bool {
    c.is_alphabetic() || c.is_numeric() || c == '_' || is_mark(c)
}
#[derive(Clone, Debug)]
struct Tok {
    t: &'static str,
    v: String,
    pos: usize,
}
fn is_unit_word(w: &str) -> bool {
    matches!(w.to_ascii_lowercase().as_str(), "mm" | "cm" | "m" | "in" | "ft" | "inch" | "inches" | "feet" | "foot")
}
/// `^([A-Za-z_][A-Za-z0-9_]*)\s*\(` at position i: the function name and the index of its '('.
fn fn_match(s: &[char], i: usize) -> Option<(String, usize)> {
    let c0 = *s.get(i)?;
    if !(c0.is_ascii_alphabetic() || c0 == '_') {
        return None;
    }
    let mut j = i + 1;
    while j < s.len() && (s[j].is_ascii_alphanumeric() || s[j] == '_') {
        j += 1;
    }
    let name: String = s[i..j].iter().collect();
    let mut k = j;
    while k < s.len() && s[k].is_whitespace() {
        k += 1;
    }
    if s.get(k) == Some(&'(') { Some((name, k)) } else { None }
}
/// `^\d+\/\d+` at position i (a prefix match of the rest).
fn slash_fraction(s: &[char], i: usize) -> bool {
    let mut j = i;
    let d0 = j;
    while j < s.len() && s[j].is_ascii_digit() {
        j += 1;
    }
    if j == d0 || s.get(j) != Some(&'/') {
        return false;
    }
    j += 1;
    let d1 = j;
    while j < s.len() && s[j].is_ascii_digit() {
        j += 1;
    }
    j > d1
}
/// `/(^|[^\d.])\d+$/` on the length's text so far.
fn fraction_before(s: &[char], start: usize, j: usize) -> bool {
    let seg = &s[start..j];
    let mut run = 0usize;
    while run < seg.len() && seg[seg.len() - 1 - run].is_ascii_digit() {
        run += 1;
    }
    if run == 0 {
        return false;
    }
    if run == seg.len() {
        return true;
    }
    let before = seg[seg.len() - run - 1];
    !(before.is_ascii_digit() || before == '.')
}
/// Split into lengths, names (when asked) and operators.
fn tokenize(s: &[char], named: bool) -> Result<Vec<Tok>, CErr> {
    let n = s.len();
    let mut out: Vec<Tok> = Vec::new();
    let mut i = 0usize;
    let mut operand = true;
    let char_at = |j: usize| -> char { s.get(j).copied().unwrap_or('\0') };
    while i < n {
        let c = s[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if operand && (c == '+' || is_minus(c)) {
            out.push(Tok { t: "sign", v: op_of(c).to_string(), pos: i });
            i += 1;
            continue;
        }
        if operand {
            let f = fn_match(s, i);
            if let Some((name, lp)) = &f {
                let low = name.to_ascii_lowercase();
                if matches!(low.as_str(), "abs" | "round" | "ceil" | "floor") {
                    out.push(Tok { t: "fn", v: low, pos: i });
                    i = *lp;
                    continue;
                }
                if !is_unit_word(name) {
                    return Err(err("function", i, name));
                }
            }
            if named && f.is_none() {
                let c0 = s[i];
                if c0.is_alphabetic() || c0 == '_' {
                    let mut j = i + 1;
                    while j < n && word_char(s[j]) {
                        j += 1;
                    }
                    let w: String = s[i..j].iter().collect();
                    out.push(Tok { t: "name", v: w, pos: i });
                    i = j;
                    operand = false;
                    continue;
                }
            }
        }
        if c == '(' || c == ')' || c == '*' || c == '×' || c == '/' || c == '÷' || c == '+' || is_minus(c) {
            if operand && c != '(' {
                return Err(err("char", i, &c.to_string()));
            }
            out.push(Tok {
                t: if c == '(' {
                    "("
                } else if c == ')' {
                    ")"
                } else if c == '*' || c == '×' {
                    "*"
                } else if c == '/' || c == '÷' {
                    "/"
                } else if c == '+' {
                    "+"
                } else {
                    "-"
                },
                v: String::new(),
                pos: i,
            });
            i += 1;
            operand = c != ')';
            continue;
        }
        if !operand {
            return Err(err("char", i, &c.to_string()));
        }
        // a length: up to the next operator that is not one of its own marks
        let start = i;
        let mut j = i;
        while j < n {
            let d = s[j];
            let prev = if j > 0 { s[j - 1] } else { '\0' };
            let next = char_at(j + 1);
            if d == '(' || d == ')' || d == '*' || d == '×' || d == '÷' {
                break;
            }
            if d == '+' || is_minus(d) {
                // 1.5e-3
                if (prev == 'e' || prev == 'E') && j >= 2 && s[j - 2].is_ascii_digit() && next.is_ascii_digit() {
                    j += 1;
                    continue;
                }
                // 6-1/2
                if is_minus(d) && prev.is_ascii_digit() && slash_fraction(s, j + 1) {
                    j += 1;
                    continue;
                }
                // 12'-6"
                if is_minus(d) && prev == '\'' && (next.is_ascii_digit() || next == '.') {
                    j += 1;
                    continue;
                }
                break;
            }
            if d == '/' || d == '÷' {
                if d == '/' && fraction_before(s, start, j) && matches!(next, '1'..='9') {
                    j += 1;
                    continue;
                }
                break;
            }
            j += 1;
        }
        let raw: String = s[start..j].iter().collect();
        let text = raw.trim_end().to_string();
        out.push(Tok { t: "len", v: text.clone(), pos: start });
        i = start + text.chars().count();
        operand = false;
    }
    out.push(Tok { t: "end", v: String::new(), pos: n });
    Ok(out)
}

/// Does the text hold arithmetic a single length never has? (A leading sign does not count.)
pub fn has_arithmetic(src: &str) -> bool {
    let t = src.trim();
    let chars: Vec<char> = t.chars().collect();
    let mut k = 0usize;
    if let Some(&c) = chars.first() {
        if c == '-' || c == '+' || c == '−' || c == '–' {
            k = 1;
            while k < chars.len() && chars[k].is_whitespace() {
                k += 1;
            }
        }
    }
    let rest: String = chars[k..].iter().collect();
    if rest.chars().any(|c| matches!(c, '*' | '×' | '÷' | '(' | ')')) {
        return true;
    }
    match tokenize(&chars[k..], false) {
        Ok(toks) => toks.iter().filter(|k| k.t != "end").count() > 1,
        Err(_) => false,
    }
}
/// The words of the text that a name lookup would be asked about.
pub fn names_in(src: &str) -> Vec<String> {
    let chars: Vec<char> = src.chars().collect();
    let mut p = 0usize;
    while p < chars.len() && chars[p].is_whitespace() {
        p += 1;
    }
    let fixed: Vec<char> = if chars.get(p) == Some(&'=') {
        let mut v = vec![' '];
        v.extend_from_slice(&chars[p + 1..]);
        v
    } else {
        chars
    };
    match tokenize(&fixed, true) {
        Ok(toks) => toks.iter().filter(|k| k.t == "name").map(|k| k.v.clone()).collect(),
        Err(_) => Vec::new(),
    }
}
struct Parser<'a> {
    toks: Vec<Tok>,
    k: usize,
    depth: i64,
    max_depth: i64,
    s: Vec<char>,
    atom: &'a dyn Fn(&str) -> Option<Atom>,
    name: Option<&'a dyn Fn(&str) -> Option<NameRes>>,
    plain: f64,
}
#[derive(Clone, Copy)]
struct Al {
    v: f64,
    u: i64,
}
impl Parser<'_> {
    fn peek(&self) -> Tok {
        self.toks.get(self.k).cloned().unwrap_or(Tok { t: "end", v: String::new(), pos: self.s.len() })
    }
    fn enter(&mut self, pos: usize) -> Result<(), CErr> {
        self.depth += 1;
        if self.depth > self.max_depth {
            return Err(err("deep", pos, ""));
        }
        Ok(())
    }
    fn fin(&self, v: f64, pos: usize) -> Result<f64, CErr> {
        if !v.is_finite() { Err(err("number", pos, "")) } else { Ok(v) }
    }
    fn ch(&self, pos: usize) -> String {
        self.s.get(pos).map(|c| c.to_string()).unwrap_or_default()
    }
    fn expr(&mut self) -> Result<Al, CErr> {
        let mut a = self.term()?;
        while self.peek().t == "+" || self.peek().t == "-" {
            let o = self.peek().clone();
            self.k += 1;
            let b = self.term()?;
            let av = if a.u < b.u { a.v * self.plain } else { a.v };
            let bv = if b.u < a.u { b.v * self.plain } else { b.v };
            let v = self.fin(if o.t == "+" { av + bv } else { av - bv }, o.pos)?;
            a = Al { v, u: a.u.max(b.u) };
        }
        Ok(a)
    }
    fn term(&mut self) -> Result<Al, CErr> {
        let mut a = self.unary()?;
        while self.peek().t == "*" || self.peek().t == "/" {
            let o = self.peek().clone();
            self.k += 1;
            let b = self.unary()?;
            if o.t == "/" && b.v == 0.0 {
                return Err(err("divide", o.pos, ""));
            }
            let u = if o.t == "*" { a.u + b.u } else { a.u - b.u };
            if u > 1 {
                return Err(err("area", o.pos, ""));
            }
            if u < 0 {
                return Err(err("ratio", o.pos, ""));
            }
            let v = self.fin(if o.t == "*" { a.v * b.v } else { a.v / b.v }, o.pos)?;
            a = Al { v, u };
        }
        Ok(a)
    }
    fn unary(&mut self) -> Result<Al, CErr> {
        let x = self.peek().clone();
        if x.t == "sign" {
            self.k += 1;
            self.enter(x.pos)?;
            let a = self.unary()?;
            self.depth -= 1;
            return Ok(Al { v: if x.v == "-" { -a.v } else { a.v }, u: a.u });
        }
        self.primary()
    }
    fn primary(&mut self) -> Result<Al, CErr> {
        let x = self.peek().clone();
        self.k += 1;
        match x.t {
            "len" => {
                let r = (self.atom)(&x.v);
                let Some(r) = r.filter(|r| r.value.is_finite()) else {
                    return Err(err("length", x.pos, &x.v));
                };
                Ok(Al { v: r.value, u: if r.unit { 1 } else { 0 } })
            }
            "name" => {
                let lookup = self.name.ok_or_else(|| err("name", x.pos, &x.v))?;
                match lookup(&x.v) {
                    Some(NameRes::Broken) => Err(err("broken", x.pos, &x.v)),
                    Some(NameRes::Val { value, unit }) if value.is_finite() => Ok(Al { v: value, u: if unit { 1 } else { 0 } }),
                    _ => Err(err("name", x.pos, &x.v)),
                }
            }
            "fn" => {
                self.enter(x.pos)?;
                let open = self.peek().clone();
                self.k += 1;
                if open.t != "(" {
                    let p = if open.t == "end" { x.pos } else { open.pos };
                    return Err(err("char", p, ""));
                }
                let a = self.expr()?;
                let pk = self.peek().clone();
                if pk.t != ")" {
                    return Err(if pk.t == "end" { err("paren", pk.pos, "") } else { err("char", pk.pos, &self.ch(pk.pos)) });
                }
                self.k += 1;
                self.depth -= 1;
                let f = match x.v.as_str() {
                    "abs" => a.v.abs(),
                    "round" => {
                        if a.v < 0.0 {
                            -((-a.v + 0.5f64).floor())
                        } else {
                            (a.v + 0.5).floor()
                        }
                    }
                    "ceil" => (a.v - 1e-9 * 1.0f64.max(a.v.abs())).ceil(),
                    "floor" => (a.v + 1e-9 * 1.0f64.max(a.v.abs())).floor(),
                    _ => return Err(err("function", x.pos, &x.v)),
                };
                Ok(Al { v: self.fin(f, x.pos)?, u: a.u })
            }
            "(" => {
                self.enter(x.pos)?;
                let a = self.expr()?;
                let pk = self.peek().clone();
                if pk.t != ")" {
                    return Err(if pk.t == "end" { err("paren", pk.pos, "") } else { err("char", pk.pos, &self.ch(pk.pos)) });
                }
                self.k += 1;
                self.depth -= 1;
                Ok(a)
            }
            "end" => Err(err("end", x.pos, "")),
            _ => Err(err("char", x.pos, &self.ch(x.pos))),
        }
    }
}
/// `calc(src, atom, opt)`.
pub fn calc(src: &str, atom: &dyn Fn(&str) -> Option<Atom>, opt: Option<&CalcOpt<'_>>) -> Value {
    let def = CalcOpt::default();
    let o = opt.unwrap_or(&def);
    let named = o.name.is_some();
    let mut s: Vec<char> = src.chars().collect();
    if named {
        let mut p = 0usize;
        while p < s.len() && s[p].is_whitespace() {
            p += 1;
        }
        if s.get(p) == Some(&'=') {
            s[p] = ' ';
        }
    }
    let run = || -> Result<Value, CErr> {
        if s.len() > o.max_length {
            return Err(err("long", o.max_length, ""));
        }
        let toks = tokenize(&s, named)?;
        if toks.len() == 1 {
            return Err(err("end", 0, ""));
        }
        let mut p = Parser { toks: toks.clone(), k: 0, depth: 0, max_depth: o.max_depth, s: s.clone(), atom, name: o.name, plain: o.plain };
        let r = p.expr()?;
        if p.peek().t != "end" {
            return Err(err("extra", p.peek().pos, &p.ch(p.peek().pos)));
        }
        let single = toks.len() == 2 || (toks.len() == 3 && toks[0].t == "sign");
        let value = p.fin(if r.u != 0 { r.v } else { r.v * o.plain }, 0)?;
        let mut out = serde_json::Map::new();
        out.insert("ok".into(), json!(true));
        out.insert("value".into(), json!(value));
        out.insert("unit".into(), json!(r.u));
        out.insert("plain".into(), json!(single));
        if named && r.u == 0 {
            out.insert("number".into(), json!(r.v));
        }
        Ok(Value::Object(out))
    };
    match run() {
        Ok(v) => v,
        Err(e) => json!({ "ok": false, "code": e.code, "pos": e.pos, "text": e.text }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn num(t: &str) -> Option<f64> {
        if t.is_empty() || t.matches('.').count() > 1 {
            return None;
        }
        let ok = t.chars().all(|c| c.is_ascii_digit() || c == '.');
        if ok { t.parse::<f64>().ok() } else { None }
    }
    fn atom_full(s: &str) -> Option<Atom> {
        let t = s.trim();
        if let Some(v) = num(t) {
            return Some(Atom { value: v, unit: false });
        }
        // feet-inches: 12'-6", 12'6", 24'-0"
        if let Some(i) = t.find('\'') {
            if t[i + 1..].ends_with('"') || !t[i + 1..].is_empty() {
                let ft = &t[..i];
                let mut rest = t[i + 1..].trim_start();
                if let Some(r) = rest.strip_prefix('-') {
                    rest = r.trim_start();
                }
                let inch = rest.strip_suffix('"').unwrap_or(rest);
                if let (Some(f), Some(inchv)) = (num(ft), num(inch)) {
                    return Some(Atom { value: f * 304.8 + inchv * 25.4, unit: true });
                }
            }
        }
        if let Some(rest) = t.strip_suffix("mm") {
            if let Some(v) = num(rest) {
                return Some(Atom { value: v, unit: true });
            }
        }
        if let Some(rest) = t.strip_suffix('"') {
            if let Some(v) = num(rest) {
                return Some(Atom { value: v * 25.4, unit: true });
            }
        }
        // fractions: 3/4, 6-1/2, 6 1/2
        if let Some((a, b)) = t.split_once('/') {
            let (whole, nump) = match a.rfind(['-', ' ']) {
                Some(p) => (Some(&a[..p]), &a[p + 1..]),
                None => (None, a),
            };
            let digits = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit());
            if digits(nump) && digits(b) {
                let den = b.parse::<f64>().ok()?;
                if den > 0.0 {
                    let w = match whole {
                        Some(w) => w.parse::<f64>().ok()?,
                        None => 0.0,
                    };
                    if w >= 0.0 {
                        return Some(Atom { value: w + nump.parse::<f64>().ok()? / den, unit: false });
                    }
                }
            }
        }
        None
    }
    fn atom_plain(s: &str) -> Option<Atom> {
        let t = s.trim();
        let mut m = t.strip_suffix("mm").unwrap_or(t);
        m = m.strip_suffix('"').unwrap_or(m);
        m.parse::<f64>().ok().map(|v| Atom { value: v, unit: t != m })
    }
    fn okv(v: Value) -> (f64, i64, bool) {
        (v["value"].as_f64().unwrap_or(f64::NAN), v["unit"].as_i64().unwrap_or(-1), v["plain"].as_bool().unwrap_or(false))
    }

    #[test]
    fn lencalc_oracle() {
        // oracle: node on app/lencalc.js
        assert_eq!(
            CALC_ERRORS,
            ["char", "end", "paren", "extra", "length", "divide", "deep", "long", "area", "ratio", "function", "number"]
        );
        let cases = [
            ("4+7/16", 4.4375, 0, false),
            ("12'-6\" + 3", 3813.0000000000005, 1, false),
            ("24'-0\" / 3", 2438.4, 1, false),
            ("6-1/2", 6.5, 0, true),
            ("2*450mm", 900.0, 1, false),
            ("(12'-6\")/2", 1905.0000000000002, 1, false),
            ("12'-6\" - 3", 3807.0000000000005, 1, false),
            ("abs(-3mm)", 3.0, 1, false),
            ("100mm + 1", 101.0, 1, false),
            ("12'-6\"", 3810.0000000000005, 1, true),
        ];
        for (src, val, unit, plain) in cases {
            let r = calc(src, &atom_full, None);
            assert_eq!(r["ok"], json!(true), "{src}: {r}");
            let (v, u, p) = okv(r);
            assert!((v - val).abs() <= 1e-9 * (1.0 + val.abs()), "{src}: {v} vs {val}");
            assert_eq!((u, p), (unit, plain), "{src}");
        }
        let plain_cases = [
            ("2*450", 900.0, 0, false),
            ("(1200-2*25)/2", 575.0, 0, false),
            ("abs(-3)", 3.0, 0, false),
            ("round(2.5)", 3.0, 0, false),
            ("round(-2.5)", -3.0, 0, false),
            ("ceil(2.0000000001)", 2.0, 0, false),
            ("floor(2.9999999999)", 3.0, 0, false),
            ("-2", -2.0, 0, true),
            ("+3*2", 6.0, 0, false),
            ("4 × 2", 8.0, 0, false),
            ("4 ÷ 2", 2.0, 0, false),
            ("4 − 2", 2.0, 0, false),
            ("3*4*5", 60.0, 0, false),
        ];
        for (src, val, unit, plain) in plain_cases {
            let r = calc(src, &atom_plain, None);
            assert_eq!(r["ok"], json!(true), "{src}: {r}");
            let (v, u, p) = okv(r);
            assert!((v - val).abs() <= 1e-9 * (1.0 + val.abs()), "{src}");
            assert_eq!((u, p), (unit, plain), "{src}");
        }
        // errors with the full atom
        for (src, code, pos, text) in [
            ("12' 6 1/2\"", "length", 0, "12' 6 1/2\""),
            ("1.5e-3", "length", 0, "1.5e-3"),
            ("3/4\"", "length", 0, "3/4\""),
            ("4+", "end", 2, ""),
            ("(4+2", "paren", 4, ""),
            ("4 2", "length", 0, "4 2"),
            ("4+*2", "char", 2, "*"),
            ("1/0", "divide", 1, ""),
            ("4m", "length", 0, "4m"),
            ("foo(2)", "function", 0, "foo"),
            ("2++", "end", 3, ""),
            ("4)", "extra", 1, ")"),
            ("4 (2)", "extra", 2, "("),
        ] {
            let r = calc(src, &atom_full, None);
            assert_eq!(r["ok"], json!(false), "{src}");
            assert_eq!(
                (r["code"].as_str().unwrap_or(""), r["pos"].as_u64().unwrap_or(99) as usize, r["text"].as_str().unwrap_or("")),
                (code, pos, text),
                "{src}: {r}"
            );
        }
        // the first oracle's plain atom: fractions are a length with no parser for them
        for (src, code, pos, text) in
            [("4+7/16", "length", 2, "7/16"), ("4500/3", "length", 0, "4500/3"), ("12'-6\" + 3", "length", 0, "12'-6\"")]
        {
            let r = calc(src, &atom_plain, None);
            assert_eq!(
                (r["code"].as_str().unwrap_or(""), r["pos"].as_u64().unwrap_or(99) as usize, r["text"].as_str().unwrap_or("")),
                (code, pos, text),
                "{src}"
            );
        }
        // names
        assert_eq!(names_in("a + b*2"), vec!["a", "b"]);
        assert_eq!(names_in("4+7/16"), Vec::<String>::new());
        assert_eq!(names_in("=x1 + y_2"), vec!["x1", "y_2"]);
        for (src, want) in [
            ("4+7/16", true),
            ("450", false),
            ("-450", false),
            ("2*450", true),
            ("4500/3", false),
            ("4", false),
            ("(2)", true),
            ("4m", false),
        ] {
            assert_eq!(has_arithmetic(src), want, "{src}");
        }
        let nam = |id: &str| -> Option<NameRes> {
            match id {
                "x1" => Some(NameRes::Val { value: 2.0, unit: true }),
                "k" => Some(NameRes::Val { value: 3.0, unit: false }),
                "bad" => Some(NameRes::Broken),
                _ => None,
            }
        };
        let opt = CalcOpt { name: Some(&nam), ..Default::default() };
        let named = |src: &str| calc(src, &atom_full, Some(&opt));
        let r = named("x1+1");
        assert_eq!((r["ok"].clone(), okv(r)), (json!(true), (3.0, 1, false)));
        let r = named("k*2");
        assert_eq!(r, json!({ "ok": true, "value": 6.0, "unit": 0, "plain": false, "number": 6.0 }));
        let r = named("x1*2");
        assert_eq!(okv(r), (4.0, 1, false));
        assert_eq!(named("missing+1"), json!({ "ok": false, "code": "name", "pos": 0, "text": "missing" }));
        assert_eq!(named("bad+1"), json!({ "ok": false, "code": "broken", "pos": 0, "text": "bad" }));
        let r = named("=x1+2");
        assert_eq!(okv(r), (4.0, 1, false));
        let r = named("k");
        assert_eq!(r, json!({ "ok": true, "value": 3.0, "unit": 0, "plain": true, "number": 3.0 }));
    }
}
