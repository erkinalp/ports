//! `lencalc.js` — arithmetic over typed lengths (0.6 DF.3; TakeoffCraft, DetailCraft, CivilCraft and MarkupCraft keep
//! copies of the same canonical file). Import-free and DOM-free: each app reads the lengths themselves and hands the
//! first one in as an atom.
//!
//! `calc(src, atom, opt)` → { ok: true, value, unit (0 a plain number | 1 a length), plain (one length, no arithmetic) }
//! | { ok: false, code, pos, text }. `names_in`, `has_arithmetic` and the codes (`CALC_ERRORS`).
//!
//! `expr := term (('+' | '-') term)*`; `term := unary (('*' | '/') unary)*`; `unary := ('-' | '+') unary | primary`;
//! `primary := length | name '(' expr ')' | '(' expr ')'`. Never eval; functions only from a table (abs, round, ceil,
//! floor: they keep the unit), a depth limit and a refusal that says where. × ÷ − – are read as * / - -.
//!
//! Where a length's own marks and the operators meet, the length wins: 4-7/16 = 4 7/16, 12'-6" = 12'6" (24' - 6"
//! subtracts), 3/4" is a fraction, 1.5e-3 is one number, spaces inside a length stay inside it.

use cc_m3d::js::max;

pub const CALC_ERRORS: [&str; 12] =
    ["char", "end", "paren", "extra", "length", "divide", "deep", "long", "area", "ratio", "function", "number"];

/// A length read by the app: the value and whether it is a length (true) or a plain number (false).
#[derive(Debug, Clone, Copy)]
pub struct Atom {
    pub value: f64,
    pub unit: bool,
}

/// A word where a length may stand, from the app's name lookup.
#[derive(Debug, Clone, Copy)]
pub struct NameRes {
    pub value: f64,
    pub unit: bool,
    pub broken: bool,
}

/// `calc`'s options.
pub struct Opt<'a> {
    pub max_length: usize,
    pub max_depth: usize,
    pub plain: f64,
    pub name: Option<&'a dyn Fn(&str) -> Option<NameRes>>,
}

impl Default for Opt<'_> {
    fn default() -> Self {
        Opt { max_length: 500, max_depth: 50, plain: 1.0, name: None }
    }
}

#[derive(Debug, Clone)]
pub struct CalcErr {
    pub code: &'static str,
    pub pos: usize,
    pub text: String,
}

fn err(code: &'static str, pos: usize, text: impl Into<String>) -> CalcErr {
    CalcErr { code, pos, text: text.into() }
}

fn is_minus(c: char) -> bool {
    matches!(c, '-' | '−' | '–')
}

fn is_op(c: char) -> bool {
    matches!(c, '+' | '*' | '/' | '(' | ')' | '×' | '÷') || is_minus(c)
}

fn op_of(c: char) -> char {
    match c {
        '×' => '*',
        '÷' => '/',
        c if is_minus(c) => '-',
        c => c,
    }
}

fn int_like(c: char) -> bool {
    c.is_ascii_digit()
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Sign(char, usize),
    Fn(String, usize),
    Name(String, usize),
    Len(String, usize),
    Op(char, usize),
    End(usize),
}

fn tok_pos(t: &Tok) -> usize {
    match t {
        Tok::Sign(_, p) | Tok::Fn(_, p) | Tok::Name(_, p) | Tok::Len(_, p) | Tok::Op(_, p) | Tok::End(p) => *p,
    }
}

fn func_of(name: &str) -> bool {
    matches!(name, "abs" | "round" | "ceil" | "floor")
}

fn src_slice(chars: &[char], a: usize, b: usize) -> String {
    chars.get(a..b).map(|x| x.iter().collect()).unwrap_or_default()
}

/// `tokenize(src, named)`.
fn tokenize(src: &str, named: bool) -> Result<Vec<Tok>, CalcErr> {
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut out: Vec<Tok> = Vec::new();
    let mut i = 0usize;
    let mut operand = true;
    let at = |k: usize| chars.get(k).copied().unwrap_or('\0');
    while i < n {
        let c = at(i);
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if operand && (c == '+' || is_minus(c)) {
            out.push(Tok::Sign(op_of(c), i));
            i += 1;
            continue;
        }
        if operand {
            // the function word followed by "("
            let mut j = i;
            let first_ok = c.is_ascii_alphabetic() || c == '_';
            if first_ok {
                j += 1;
                while j < n && (at(j).is_ascii_alphanumeric() || at(j) == '_') {
                    j += 1;
                }
            }
            let name_end = j;
            while j < n && at(j).is_whitespace() {
                j += 1;
            }
            let has_paren = first_ok && at(j) == '(';
            if has_paren {
                let fname: String = src_slice(&chars, i, name_end).to_lowercase();
                if func_of(&fname) {
                    out.push(Tok::Fn(fname, i));
                    i = j; // the "("
                    continue;
                }
                let unit_words = ["mm", "cm", "m", "in", "ft", "inch", "inches", "feet", "foot"];
                if !unit_words.contains(&fname.as_str()) {
                    return Err(err("function", i, src_slice(&chars, i, name_end)));
                }
            }
            if named && !has_paren && first_ok {
                let mut w = String::new();
                w.push(c);
                let mut k = i + 1;
                while k < n && (at(k).is_alphanumeric() || at(k) == '_') {
                    w.push(at(k));
                    k += 1;
                }
                out.push(Tok::Name(w, i));
                i = k;
                operand = false;
                continue;
            }
        }
        if is_op(c) {
            if operand && c != '(' {
                return Err(err("char", i, c.to_string()));
            }
            out.push(Tok::Op(op_of(c), i));
            i += 1;
            operand = c != ')';
            continue;
        }
        if !operand {
            return Err(err("char", i, c.to_string()));
        }
        // a length: up to the next operator that is not one of its own marks
        let start = i;
        let mut j = i;
        while j < n {
            let d = at(j);
            let prev = if j > 0 { at(j - 1) } else { '\0' };
            let next = if j + 1 < n { at(j + 1) } else { '\0' };
            if matches!(d, '(' | ')' | '*' | '×' | '÷') {
                break;
            }
            if d == '+' || is_minus(d) {
                if (prev == 'e' || prev == 'E') && j >= 2 && int_like(at(j - 2)) && int_like(next) {
                    j += 1;
                    continue;
                }
                if is_minus(d) && int_like(prev) {
                    // /^\d+\/\d+/ at j + 1
                    let mut k = j + 1;
                    let mut digits = 0usize;
                    while k < n && int_like(at(k)) {
                        k += 1;
                        digits += 1;
                    }
                    if digits > 0 && at(k) == '/' {
                        let mut m = k + 1;
                        let mut d2 = 0usize;
                        while m < n && int_like(at(m)) {
                            m += 1;
                            d2 += 1;
                        }
                        if d2 > 0 {
                            j += 1;
                            continue;
                        }
                    }
                }
                if is_minus(d) && prev == '\'' && (int_like(next) || next == '.') {
                    j += 1;
                    continue;
                }
                break;
            }
            if d == '/' || d == '÷' {
                if d == '/' && next != '\0' && ('1'..='9').contains(&next) {
                    let before = src_slice(&chars, start, j);
                    let b: Vec<char> = before.chars().collect();
                    // /(^|[^\d.])\d+$/
                    let mut e = b.len();
                    let mut digits = 0usize;
                    while e > 0 && b.get(e.saturating_sub(1)).is_some_and(|c| int_like(*c)) {
                        e = e.saturating_sub(1);
                        digits += 1;
                    }
                    let ok = digits > 0 && (e == 0 || !matches!(b.get(e.saturating_sub(1)), Some('0'..='9') | Some('.')));
                    if ok {
                        j += 1;
                        continue;
                    }
                }
                break;
            }
            j += 1;
        }
        let text = src_slice(&chars, start, j).trim_end().to_string();
        let len = text.chars().count();
        out.push(Tok::Len(text, start));
        i = start + len;
        operand = false;
    }
    out.push(Tok::End(n));
    Ok(out)
}

/// Does the text hold arithmetic a single length never has? (A leading sign does not count.)
pub fn has_arithmetic(src: &str) -> bool {
    let mut s = src.trim().to_string();
    // replace(/^[-+−–]\s*/, '')
    if let Some(c) = s.chars().next() {
        if c == '+' || is_minus(c) {
            s = s.chars().skip(1).collect::<String>().trim_start().to_string();
        }
    }
    if s.chars().any(|c| matches!(c, '*' | '×' | '÷' | '(' | ')')) {
        return true;
    }
    match tokenize(&s, false) {
        Ok(t) => t.iter().filter(|k| !matches!(k, Tok::End(_))).count() > 1,
        Err(_) => false,
    }
}

/// The words of the text that a name lookup would be asked about.
pub fn names_in(src: &str) -> Vec<String> {
    // String(src ?? '').replace(/^\s*=/, ' ')
    let s0: String = src.chars().collect();
    let mut s = String::new();
    let rest = s0.as_str();
    let trimmed = rest.trim_start();
    let lead_len = rest.len() - trimmed.len();
    if let Some(after) = trimmed.strip_prefix('=') {
        s.push_str(&s0[..lead_len]);
        s.push(' ');
        s.push_str(after);
    } else {
        s = s0;
    }
    match tokenize(&s, true) {
        Ok(t) => t.iter().filter_map(|k| if let Tok::Name(v, _) = k { Some(v.clone()) } else { None }).collect(),
        Err(_) => Vec::new(),
    }
}

fn func_apply(name: &str, x: f64) -> f64 {
    match name {
        "abs" => x.abs(),
        "round" => {
            if x < 0.0 {
                -(-x + 0.5).floor()
            } else {
                (x + 0.5).floor()
            }
        }
        "ceil" => (x - 1e-9 * max(1.0, x.abs())).ceil(),
        "floor" => (x + 1e-9 * max(1.0, x.abs())).floor(),
        _ => x,
    }
}

#[derive(Debug, Clone, Copy)]
struct Val {
    v: f64,
    u: f64,
}

/// `calc(src, atom, { maxLength, maxDepth, plain, name })`.
pub fn calc(src: &str, atom: &dyn Fn(&str) -> Option<Atom>, opt: &Opt) -> serde_json::Value {
    use serde_json::{Value, json};
    let s = if opt.name.is_some() {
        // replace(/^(\s*)=/, '$1 ')
        let trimmed = src.trim_start();
        let lead_len = src.len() - trimmed.len();
        if let Some(after) = trimmed.strip_prefix('=') { format!("{} {}", &src[..lead_len], after) } else { src.to_string() }
    } else {
        src.to_string()
    };
    match calc_inner(&s, atom, opt) {
        Ok((value, unit, plain, number)) => {
            let mut m = serde_json::Map::new();
            m.insert("ok".into(), Value::Bool(true));
            m.insert("value".into(), json!(value));
            m.insert("unit".into(), json!(unit));
            m.insert("plain".into(), json!(plain));
            if let Some(x) = number {
                m.insert("number".into(), json!(x));
            }
            Value::Object(m)
        }
        Err(e) => json!({ "ok": false, "code": e.code, "pos": e.pos, "text": e.text }),
    }
}

fn calc_inner(s: &str, atom: &dyn Fn(&str) -> Option<Atom>, opt: &Opt) -> Result<(f64, f64, bool, Option<f64>), CalcErr> {
    if s.chars().count() > opt.max_length {
        return Err(err("long", opt.max_length, ""));
    }
    let toks = tokenize(s, opt.name.is_some())?;
    let chars: Vec<char> = s.chars().collect();
    let fin = |v: f64, pos: usize| -> Result<f64, CalcErr> { if v.is_finite() { Ok(v) } else { Err(err("number", pos, "")) } };
    let char_at = |pos: usize| chars.get(pos).map(|c| c.to_string()).unwrap_or_default();

    struct P<'a> {
        toks: &'a [Tok],
        k: usize,
        depth: usize,
        s: &'a str,
    }
    // recursive descent, mirroring the JS closures
    fn expr(p: &mut P, atom: &dyn Fn(&str) -> Option<Atom>, opt: &Opt) -> Result<Val, CalcErr> {
        let mut a = term(p, atom, opt)?;
        loop {
            let t = p.toks.get(p.k).cloned().unwrap_or(Tok::End(0));
            let Some(op) = (match t {
                Tok::Op(c, _) if c == '+' || c == '-' => Some(c),
                _ => None,
            }) else {
                break;
            };
            let pos = tok_pos(&t);
            p.k += 1;
            let b = term(p, atom, opt)?;
            let av = if a.u < b.u { a.v * opt.plain } else { a.v };
            let bv = if b.u < a.u { b.v * opt.plain } else { b.v };
            let v = if op == '+' { av + bv } else { av - bv };
            let v = if v.is_finite() { v } else { return Err(err("number", pos, "")) };
            a = Val { v, u: a.u.max(b.u) };
        }
        Ok(a)
    }
    fn unary(p: &mut P, atom: &dyn Fn(&str) -> Option<Atom>, opt: &Opt) -> Result<Val, CalcErr> {
        let t = p.toks.get(p.k).cloned().unwrap_or(Tok::End(0));
        if let Tok::Sign(sign, pos) = t {
            p.k += 1;
            p.depth += 1;
            if p.depth > opt.max_depth {
                return Err(err("deep", pos, ""));
            }
            let a = unary(p, atom, opt)?;
            p.depth -= 1;
            return Ok(Val { v: if sign == '-' { -a.v } else { a.v }, u: a.u });
        }
        primary(p, atom, opt)
    }
    fn primary(p: &mut P, atom: &dyn Fn(&str) -> Option<Atom>, opt: &Opt) -> Result<Val, CalcErr> {
        let x = p.toks.get(p.k).cloned().unwrap_or(Tok::End(0));
        p.k += 1;
        match x {
            Tok::Len(text, pos) => match atom(&text) {
                Some(r) if r.value.is_finite() => Ok(Val { v: r.value, u: if r.unit { 1.0 } else { 0.0 } }),
                _ => Err(err("length", pos, text)),
            },
            Tok::Name(word, pos) => {
                let Some(f) = opt.name else { return Err(err("name", pos, word)) };
                match f(&word) {
                    Some(r) if r.broken => Err(err("broken", pos, word)),
                    Some(r) if r.value.is_finite() => Ok(Val { v: r.value, u: if r.unit { 1.0 } else { 0.0 } }),
                    _ => Err(err("name", pos, word)),
                }
            }
            Tok::Fn(fname, pos) => {
                p.depth += 1;
                if p.depth > opt.max_depth {
                    return Err(err("deep", pos, ""));
                }
                let open = p.toks.get(p.k).cloned().unwrap_or(Tok::End(pos));
                p.k += 1;
                if !matches!(open, Tok::Op('(', _)) {
                    return Err(err("char", tok_pos(&open), p.s.chars().nth(tok_pos(&open)).map(|c| c.to_string()).unwrap_or_default()));
                }
                let a = expr(p, atom, opt)?;
                let nx = p.toks.get(p.k).cloned().unwrap_or(Tok::End(0));
                if !matches!(nx, Tok::Op(')', _)) {
                    let code = if matches!(nx, Tok::End(_)) { "paren" } else { "char" };
                    let pos = tok_pos(&nx);
                    let text = p.s.chars().nth(pos).map(|c| c.to_string()).unwrap_or_default();
                    return Err(err(code, pos, text));
                }
                p.k += 1;
                p.depth -= 1;
                let v = func_apply(&fname, a.v);
                if !v.is_finite() {
                    return Err(err("number", pos, ""));
                }
                Ok(Val { v, u: a.u })
            }
            Tok::Op('(', pos) => {
                p.depth += 1;
                if p.depth > opt.max_depth {
                    return Err(err("deep", pos, ""));
                }
                let a = expr(p, atom, opt)?;
                let nx = p.toks.get(p.k).cloned().unwrap_or(Tok::End(0));
                if !matches!(nx, Tok::Op(')', _)) {
                    let code = if matches!(nx, Tok::End(_)) { "paren" } else { "char" };
                    let pos = tok_pos(&nx);
                    let text = p.s.chars().nth(pos).map(|c| c.to_string()).unwrap_or_default();
                    return Err(err(code, pos, text));
                }
                p.k += 1;
                p.depth -= 1;
                Ok(a)
            }
            Tok::End(pos) => Err(err("end", pos, "")),
            t => {
                let pos = tok_pos(&t);
                let text = p.s.chars().nth(pos).map(|c| c.to_string()).unwrap_or_default();
                Err(err("char", pos, text))
            }
        }
    }
    fn term(p: &mut P, atom: &dyn Fn(&str) -> Option<Atom>, opt: &Opt) -> Result<Val, CalcErr> {
        let mut a = unary(p, atom, opt)?;
        loop {
            let t = p.toks.get(p.k).cloned().unwrap_or(Tok::End(0));
            let Some(op) = (match t {
                Tok::Op(c, _) if c == '*' || c == '/' => Some(c),
                _ => None,
            }) else {
                break;
            };
            let pos = tok_pos(&t);
            p.k += 1;
            let b = unary(p, atom, opt)?;
            if op == '/' && b.v == 0.0 {
                return Err(err("divide", pos, ""));
            }
            let u = if op == '*' { a.u + b.u } else { a.u - b.u };
            if u > 1.0 {
                return Err(err("area", pos, ""));
            }
            if u < 0.0 {
                return Err(err("ratio", pos, ""));
            }
            let v = if op == '*' { a.v * b.v } else { a.v / b.v };
            if !v.is_finite() {
                return Err(err("number", pos, ""));
            }
            a = Val { v, u };
        }
        Ok(a)
    }

    let mut p = P { toks: &toks, k: 0, depth: 0, s };
    if toks.len() == 1 {
        return Err(err("end", 0, ""));
    }
    let r = expr(&mut p, atom, opt)?;
    let nx = toks.get(p.k).cloned().unwrap_or(Tok::End(0));
    if !matches!(nx, Tok::End(_)) {
        let pos = tok_pos(&nx);
        let text = char_at(pos);
        return Err(err("extra", pos, text));
    }
    let single = toks.len() == 2 || (toks.len() == 3 && matches!(toks.first(), Some(Tok::Sign(_, _))));
    let value = if r.u != 0.0 { r.v } else { r.v * opt.plain };
    let value = fin(value, 0)?;
    let number = if opt.name.is_some() && r.u == 0.0 { Some(r.v) } else { None };
    Ok((value, if r.u != 0.0 { 1.0 } else { 0.0 }, single, number))
}
