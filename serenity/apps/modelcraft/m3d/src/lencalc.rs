//! lencalc.js (0.7 DF.3, names from 0.14 MW.274): arithmetic over typed lengths — the canonical file is CadCraft's
//! `lencalc.js`. Ported from `modelcraft-v0.14.0/app/lencalc.js`: tokenizer (lengths' own marks win over operators,
//! Unicode names, `=` before a calculation), recursive descent with a depth limit, functions (abs, round, ceil,
//! floor), and the refusal codes with their 0-based positions.

use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::UnicodeNormalization;

/// The codes a refusal can carry.
pub const CALC_ERRORS: [&str; 12] =
    ["char", "end", "paren", "extra", "length", "divide", "deep", "long", "area", "ratio", "function", "number"];

#[derive(Clone, Debug, PartialEq)]
pub struct AtomValue {
    pub value: f64,
    pub unit: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NameValue {
    Value { value: f64, unit: bool },
    Broken,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CalcResult {
    Ok { value: f64, unit: bool, plain: bool, number: Option<f64> },
    Err { code: &'static str, pos: usize, text: String },
}

fn is_letter(c: char) -> bool {
    matches!(
        get_general_category(c),
        GeneralCategory::UppercaseLetter
            | GeneralCategory::LowercaseLetter
            | GeneralCategory::TitlecaseLetter
            | GeneralCategory::ModifierLetter
            | GeneralCategory::OtherLetter
    )
}
fn is_mark(c: char) -> bool {
    matches!(get_general_category(c), GeneralCategory::NonspacingMark | GeneralCategory::SpacingMark | GeneralCategory::EnclosingMark)
}
fn is_number(c: char) -> bool {
    matches!(get_general_category(c), GeneralCategory::DecimalNumber | GeneralCategory::LetterNumber | GeneralCategory::OtherNumber)
}
fn is_word_start(c: char) -> bool {
    is_letter(c) || c == '_'
}
fn is_word_part(c: char) -> bool {
    is_letter(c) || is_mark(c) || is_number(c) || c == '_'
}
fn is_minus(c: char) -> bool {
    matches!(c, '-' | '\u{2212}' | '\u{2013}')
}
fn op_of(c: char) -> char {
    match c {
        '×' => '*',
        '÷' => '/',
        c if is_minus(c) => '-',
        c => c,
    }
}
fn func_of(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "abs" => Some("abs"),
        "round" => Some("round"),
        "ceil" => Some("ceil"),
        "floor" => Some("floor"),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Len(String),
    Name(String),
    Sign(char),
    Op(char),
    Fn(&'static str),
    End,
}

#[derive(Clone, Debug, PartialEq)]
struct Toks {
    t: Tok,
    pos: usize,
}

struct CalcError {
    code: &'static str,
    pos: usize,
    text: String,
}

fn word_at(src: &[char], i: usize) -> Option<String> {
    let first = src.get(i).copied()?;
    if !is_word_start(first) {
        return None;
    }
    let mut j = i.saturating_add(1);
    while src.get(j).copied().is_some_and(is_word_part) {
        j += 1;
    }
    Some(src.get(i..j)?.iter().collect())
}

/// Split into lengths, names (when asked) and operators, by the rules in lencalc.js.
fn tokenize(src: &str, named: bool) -> Result<Vec<Toks>, CalcError> {
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut out: Vec<Toks> = Vec::new();
    let mut i = 0usize;
    let mut operand = true;
    while i < n {
        let c = chars.get(i).copied().unwrap_or(' ');
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if operand && (c == '+' || is_minus(c)) {
            out.push(Toks { t: Tok::Sign(op_of(c)), pos: i });
            i += 1;
            continue;
        }
        if operand {
            // a function name followed by '('
            let mut fname: Option<String> = None;
            if is_letter(c) || c == '_' {
                let mut j = i;
                if chars.get(j).is_some_and(|x| x.is_ascii_alphabetic() || *x == '_') {
                    while chars.get(j).is_some_and(|x| x.is_ascii_alphanumeric() || *x == '_') {
                        j += 1;
                    }
                    let name: String = chars.get(i..j).map(|s| s.iter().collect()).unwrap_or_default();
                    let mut k = j;
                    while chars.get(k).is_some_and(|x| x.is_whitespace()) {
                        k += 1;
                    }
                    if chars.get(k) == Some(&'(') {
                        fname = Some(name);
                    }
                }
            }
            if let Some(ref name) = fname {
                if let Some(f) = func_of(&name) {
                    out.push(Toks { t: Tok::Fn(f), pos: i });
                    // i ends on the '(' (the loop handles it next)
                    let mut j = i;
                    while chars.get(j).is_some_and(|x| x.is_ascii_alphanumeric() || *x == '_') {
                        j += 1;
                    }
                    while chars.get(j).is_some_and(|x| x.is_whitespace()) {
                        j += 1;
                    }
                    i = j;
                    continue;
                }
                let unit_word =
                    matches!(name.to_ascii_lowercase().as_str(), "mm" | "cm" | "m" | "in" | "ft" | "inch" | "inches" | "feet" | "foot");
                if !unit_word {
                    return Err(CalcError { code: "function", pos: i, text: name.clone() });
                }
            }
            if named
                && fname.is_none()
                && let Some(w) = word_at(&chars, i)
            {
                let len = w.chars().count();
                out.push(Toks { t: Tok::Name(w), pos: i });
                i += len;
                operand = false;
                continue;
            }
        }
        let c = chars.get(i).copied().unwrap_or(' ');
        let is_op = matches!(c, '(' | ')' | '*' | '×' | '/' | '÷' | '+') || is_minus(c);
        if is_op {
            if operand && c != '(' {
                return Err(CalcError { code: "char", pos: i, text: c.to_string() });
            }
            out.push(Toks { t: Tok::Op(op_of(c)), pos: i });
            i += 1;
            operand = c != ')';
            continue;
        }
        if !operand {
            return Err(CalcError { code: "char", pos: i, text: c.to_string() });
        }
        let start = i;
        let mut j = i;
        while j < n {
            let d = chars.get(j).copied().unwrap_or(' ');
            let prev = if j > 0 { chars.get(j - 1).copied().unwrap_or(' ') } else { ' ' };
            let next = chars.get(j + 1).copied().unwrap_or(' ');
            if matches!(d, '(' | ')' | '*' | '×' | '÷') {
                break;
            }
            if d == '+' || is_minus(d) {
                if matches!(prev, 'e' | 'E')
                    && j >= 2
                    && chars.get(j - 2).copied().is_some_and(|x| x.is_ascii_digit())
                    && next.is_ascii_digit()
                {
                    j += 1;
                    continue;
                }
                if is_minus(d) && prev.is_ascii_digit() {
                    // /^\d+\/\d+/
                    let mut k = j + 1;
                    let mut d1 = 0usize;
                    while chars.get(k).copied().is_some_and(|x| x.is_ascii_digit()) {
                        d1 += 1;
                        k += 1;
                    }
                    if d1 > 0 && chars.get(k) == Some(&'/') {
                        let mut k2 = k + 1;
                        let mut d2 = 0usize;
                        while chars.get(k2).copied().is_some_and(|x| x.is_ascii_digit()) {
                            d2 += 1;
                            k2 += 1;
                        }
                        if d2 > 0 {
                            j += 1;
                            continue;
                        }
                    }
                }
                if is_minus(d) && prev == '\'' && (next.is_ascii_digit() || next == '.') {
                    j += 1;
                    continue;
                }
                break;
            }
            if d == '/' || d == '÷' {
                // /(^|[^\d.])\d+$/ on src[start..j]
                let seg: String = chars.get(start..j).map(|s| s.iter().collect()).unwrap_or_default();
                let digits_ok = {
                    let trimmed = seg.trim_end();
                    if trimmed.is_empty() {
                        false
                    } else {
                        let end_digits = trimmed.chars().rev().take_while(|x| x.is_ascii_digit()).count();
                        if end_digits == 0 {
                            false
                        } else {
                            let before: String = trimmed.chars().rev().skip(end_digits).take(1).collect();
                            before.is_empty() || !before.chars().next().is_some_and(|x| x.is_ascii_digit() || x == '.')
                        }
                    }
                };
                if d == '/' && digits_ok && matches!(next, '1'..='9') {
                    j += 1;
                    continue;
                }
                break;
            }
            j += 1;
        }
        let raw: String = chars.get(start..j).map(|s| s.iter().collect()).unwrap_or_default();
        let text = raw.trim_end().to_string();
        let len = text.chars().count();
        out.push(Toks { t: Tok::Len(text), pos: start });
        i = start + len;
        operand = false;
    }
    out.push(Toks { t: Tok::End, pos: n });
    Ok(out)
}

/// Does the text hold arithmetic a single length never has? (A leading sign does not count.)
pub fn has_arithmetic(src: &str) -> bool {
    let s = src.trim();
    let s = if s.starts_with(['-', '+', '\u{2212}', '\u{2013}']) {
        s.trim_start_matches(['-', '+', '\u{2212}', '\u{2013}']).trim_start()
    } else {
        s
    };
    if s.chars().any(|c| matches!(c, '*' | '×' | '÷' | '(' | ')')) {
        return true;
    }
    match tokenize(s, false) {
        Ok(t) => t.iter().filter(|k| !matches!(k.t, Tok::End)).count() > 1,
        Err(_) => false,
    }
}

/// The words of the text that a name lookup would be asked about.
pub fn names_in(src: &str) -> Vec<String> {
    let s = src.trim_start_matches(char::is_whitespace);
    let s = s.strip_prefix('=').map_or(src.to_string(), |r| format!(" {r}"));
    match tokenize(&s, true) {
        Ok(t) => t
            .into_iter()
            .filter_map(|k| match k.t {
                Tok::Name(w) => Some(w),
                _ => None,
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

struct Parser<'a> {
    toks: Vec<Toks>,
    k: usize,
    depth: usize,
    max_depth: usize,
    plain: f64,
    atom: &'a mut dyn FnMut(&str) -> Option<AtomValue>,
    name: Option<&'a mut dyn FnMut(&str) -> Option<NameValue>>,
    chars: Vec<char>,
}

#[derive(Clone, Copy, Debug)]
struct V {
    v: f64,
    u: i32,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Toks {
        self.toks.get(self.k).cloned().unwrap_or(Toks { t: Tok::End, pos: self.chars.len() })
    }
    fn enter(&mut self, pos: usize) -> Result<(), CalcError> {
        self.depth += 1;
        if self.depth > self.max_depth {
            return Err(CalcError { code: "deep", pos, text: String::new() });
        }
        Ok(())
    }
    fn fin(&self, v: f64, pos: usize) -> Result<f64, CalcError> {
        if !v.is_finite() {
            return Err(CalcError { code: "number", pos, text: String::new() });
        }
        Ok(v)
    }
    fn expr(&mut self) -> Result<V, CalcError> {
        let mut a = self.term()?;
        loop {
            let p = self.peek();
            let Tok::Op(o) = p.t else { break };
            if o != '+' && o != '-' {
                break;
            }
            self.k += 1;
            let b = self.term()?;
            let av = if a.u < b.u { a.v * self.plain } else { a.v };
            let bv = if b.u < a.u { b.v * self.plain } else { b.v };
            let v = self.fin(if o == '+' { av + bv } else { av - bv }, p.pos)?;
            a = V { v, u: a.u.max(b.u) };
        }
        Ok(a)
    }
    fn term(&mut self) -> Result<V, CalcError> {
        let mut a = self.unary()?;
        loop {
            let p = self.peek();
            let Tok::Op(o) = p.t else { break };
            if o != '*' && o != '/' {
                break;
            }
            self.k += 1;
            let b = self.unary()?;
            if o == '/' && b.v == 0.0 {
                return Err(CalcError { code: "divide", pos: p.pos, text: String::new() });
            }
            let u = if o == '*' { a.u + b.u } else { a.u - b.u };
            if u > 1 {
                return Err(CalcError { code: "area", pos: p.pos, text: String::new() });
            }
            if u < 0 {
                return Err(CalcError { code: "ratio", pos: p.pos, text: String::new() });
            }
            let v = self.fin(if o == '*' { a.v * b.v } else { a.v / b.v }, p.pos)?;
            a = V { v, u };
        }
        Ok(a)
    }
    fn unary(&mut self) -> Result<V, CalcError> {
        let x = self.peek();
        if let Tok::Sign(ch) = x.t {
            self.k += 1;
            self.enter(x.pos)?;
            let mut a = self.unary()?;
            self.depth = self.depth.saturating_sub(1);
            if ch == '-' {
                a.v = -a.v;
            }
            return Ok(a);
        }
        self.primary()
    }
    fn primary(&mut self) -> Result<V, CalcError> {
        let x = self.peek();
        self.k += 1;
        match x.t {
            Tok::Len(text) => {
                let r = (self.atom)(&text);
                match r {
                    Some(a) if a.value.is_finite() => Ok(V { v: a.value, u: i32::from(a.unit) }),
                    _ => Err(CalcError { code: "length", pos: x.pos, text }),
                }
            }
            Tok::Name(w) => {
                let r = self.name.as_deref_mut().and_then(|nf| nf(&w));
                match r {
                    Some(NameValue::Broken) => Err(CalcError { code: "broken", pos: x.pos, text: w }),
                    Some(NameValue::Value { value, unit }) if value.is_finite() => Ok(V { v: value, u: i32::from(unit) }),
                    _ => Err(CalcError { code: "name", pos: x.pos, text: w }),
                }
            }
            Tok::Fn(f) => {
                self.enter(x.pos)?;
                let open = self.peek();
                if open.t != Tok::Op('(') {
                    return Err(CalcError {
                        code: "char",
                        pos: open.pos,
                        text: self.chars.get(open.pos).copied().unwrap_or(' ').to_string(),
                    });
                }
                self.k += 1;
                let a = self.expr()?;
                let close = self.peek();
                if close.t != Tok::Op(')') {
                    let code = if close.t == Tok::End { "paren" } else { "char" };
                    let text = self.chars.get(close.pos).copied().unwrap_or(' ').to_string();
                    return Err(CalcError { code, pos: close.pos, text });
                }
                self.k += 1;
                self.depth = self.depth.saturating_sub(1);
                let v = match f {
                    "abs" => a.v.abs(),
                    "round" => {
                        if a.v < 0.0 {
                            -((-a.v + 0.5).floor())
                        } else {
                            (a.v + 0.5).floor()
                        }
                    }
                    "ceil" => (a.v - 1e-9 * 1.0_f64.max(a.v.abs())).ceil(),
                    _ => (a.v + 1e-9 * 1.0_f64.max(a.v.abs())).floor(),
                };
                Ok(V { v: self.fin(v, x.pos)?, u: a.u })
            }
            Tok::Op('(') => {
                self.enter(x.pos)?;
                let a = self.expr()?;
                let close = self.peek();
                if close.t != Tok::Op(')') {
                    let code = if close.t == Tok::End { "paren" } else { "char" };
                    let text = self.chars.get(close.pos).copied().unwrap_or(' ').to_string();
                    return Err(CalcError { code, pos: close.pos, text });
                }
                self.k += 1;
                self.depth = self.depth.saturating_sub(1);
                Ok(a)
            }
            Tok::End => Err(CalcError { code: "end", pos: x.pos, text: String::new() }),
            _ => Err(CalcError { code: "char", pos: x.pos, text: self.chars.get(x.pos).copied().unwrap_or(' ').to_string() }),
        }
    }
}

/// `calc(src, atom, opt)` with `opt.name` optional.
#[allow(clippy::too_many_arguments)]
pub fn calc<'a>(
    src: &str,
    atom: &'a mut dyn FnMut(&str) -> Option<AtomValue>,
    max_length: usize,
    max_depth: usize,
    plain: f64,
    name: Option<&'a mut dyn FnMut(&str) -> Option<NameValue>>,
) -> CalcResult {
    let s = match name.is_some() {
        true => {
            let trimmed = src.trim_start_matches(char::is_whitespace);
            if let Some(rest) = trimmed.strip_prefix('=') {
                let lead = src.len() - trimmed.len();
                format!("{} {}", src.get(..lead).unwrap_or(""), rest)
            } else {
                src.to_string()
            }
        }
        false => src.to_string(),
    };
    let map = |e: CalcError| CalcResult::Err { code: e.code, pos: e.pos, text: e.text };
    if s.chars().count() > max_length {
        return CalcResult::Err { code: "long", pos: max_length, text: String::new() };
    }
    let toks = match tokenize(&s, name.is_some()) {
        Ok(t) => t,
        Err(e) => return map(e),
    };
    if toks.len() == 1 {
        return CalcResult::Err { code: "end", pos: 0, text: String::new() };
    }
    let single = toks.len() == 2 || (toks.len() == 3 && matches!(toks.first().map(|x| &x.t), Some(Tok::Sign(_))));
    let chars: Vec<char> = s.chars().collect();
    let named = name.is_some();
    let mut p = Parser { toks, k: 0, depth: 0, max_depth, plain, atom, name, chars };
    let r = match p.expr() {
        Ok(r) => r,
        Err(e) => return map(e),
    };
    let end = p.peek();
    if end.t != Tok::End {
        let text = p.chars.get(end.pos).copied().unwrap_or(' ').to_string();
        return CalcResult::Err { code: "extra", pos: end.pos, text };
    }
    let value = match p.fin(if r.u > 0 { r.v } else { r.v * plain }, 0) {
        Ok(v) => v,
        Err(e) => return map(e),
    };
    CalcResult::Ok { value, unit: r.u > 0, plain: single, number: if named && r.u == 0 { Some(r.v) } else { None } }
}

/// `nameKey(s)`: Unicode-normalized, without case.
pub fn name_key(s: &str) -> String {
    s.nfc().collect::<String>().to_lowercase().nfc().collect::<String>()
}
