//! `worksheet.js` (the formula language) — worksheets linked to objects (MarkupCraft 0.8 LA.8). No DOM, no imports, no
//! eval: the formulas go through our own small parser (`parse_expr`).
//!
//!   parse_expr(text) → ast (Err("<code> at <pos>") on bad input) · eval_expr(ast, row) → number | string | boolean | null,
//!   a cell error as its code string ("#ERR", "#DIV/0")
//!   operators + - * / % ^, & (join text), = <> < <= > >=, unary −; numbers, "text", fields by name (botanical, qty, area)
//!   or in brackets ([Net area]); functions round(x, d) ceil floor abs sqrt min max if(c, a, b) and or not concat upper
//!   lower len text(x, d). A missing field is null (and a null in arithmetic is 0).
//!
//! Open: clean_worksheet, run_worksheet, to_csv, to_xlsx_sheet, table_layout, fields_of; `tables/formula.js` rides on this.

use crate::js::{len16, num_to_string, round as js_round, slice16};
use serde_json::Value;

pub const LIMITS_EXPR: usize = 500;
pub const LIMITS_TOKENS: usize = 400;
pub const LIMITS_DEPTH: usize = 40;
pub const TOTALS: [&str; 6] = ["", "sum", "count", "avg", "min", "max"];
const FUNCS: [&str; 16] =
    ["round", "ceil", "floor", "abs", "sqrt", "min", "max", "if", "and", "or", "not", "concat", "upper", "lower", "len", "text"];
const OPS: [&str; 16] = ["<=", ">=", "<>", "+", "-", "*", "/", "%", "^", "&", "=", "<", ">", "(", ")", ","];

fn is_js_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ast {
    Num(f64),
    Str(String),
    Bool(bool),
    Field(String),
    Neg(Box<Ast>),
    Bin { op: String, l: Box<Ast>, r: Box<Ast> },
    Fn { f: String, args: Vec<Ast> },
}

pub fn ast_to_value(a: &Ast) -> Value {
    match a {
        Ast::Num(v) => serde_json::json!({ "t": "num", "v": v }),
        Ast::Str(v) => serde_json::json!({ "t": "str", "v": v }),
        Ast::Bool(v) => serde_json::json!({ "t": "bool", "v": v }),
        Ast::Field(n) => serde_json::json!({ "t": "field", "name": n }),
        Ast::Neg(e) => serde_json::json!({ "t": "neg", "e": ast_to_value(e) }),
        Ast::Bin { op, l, r } => serde_json::json!({ "t": "bin", "op": op, "l": ast_to_value(l), "r": ast_to_value(r) }),
        Ast::Fn { f, args } => serde_json::json!({ "t": "fn", "f": f, "args": args.iter().map(ast_to_value).collect::<Vec<_>>() }),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Id(String),
    Op(&'static str),
}

#[derive(Debug, Clone)]
struct Token {
    kind: Tok,
    at: usize,
}

fn tokenize(src: &str) -> Result<Vec<Token>, String> {
    if len16(src) > LIMITS_EXPR {
        return Err("too-long at 0".to_string());
    }
    let chars: Vec<char> = src.chars().collect();
    let mut out: Vec<Token> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if is_js_space(c) {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            let mut j = i;
            if chars[j] == '.' {
                j += 1;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j == start + 1 {
                    return Err(format!("number at {start}"));
                }
            } else {
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j < chars.len() && chars[j] == '.' {
                    j += 1;
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        j += 1;
                    }
                }
            }
            if j < chars.len() && (chars[j] == 'e' || chars[j] == 'E') {
                let mut k = j + 1;
                if k < chars.len() && (chars[k] == '+' || chars[k] == '-') {
                    k += 1;
                }
                let mut d = k;
                while d < chars.len() && chars[d].is_ascii_digit() {
                    d += 1;
                }
                if d > k {
                    j = d;
                }
            }
            let text: String = chars[start..j].iter().collect();
            let n: f64 = text.parse().map_err(|_| format!("number at {start}"))?;
            out.push(Token { kind: Tok::Num(n), at: start });
            i = j;
            continue;
        }
        if c == '"' {
            let start = i;
            let mut j = i + 1;
            let mut v = String::new();
            let mut closed = false;
            while j < chars.len() {
                if chars[j] == '"' {
                    if j + 1 < chars.len() && chars[j + 1] == '"' {
                        v.push('"');
                        j += 2;
                        continue;
                    }
                    closed = true;
                    break;
                }
                v.push(chars[j]);
                j += 1;
            }
            if !closed {
                return Err(format!("unclosed-text at {start}"));
            }
            out.push(Token { kind: Tok::Str(v), at: start });
            i = j + 1;
            continue;
        }
        if c == '[' {
            match chars.iter().skip(i + 1).position(|x| *x == ']') {
                Some(off) => {
                    let j = i + 1 + off;
                    let inner: String = chars[i + 1..j].iter().collect();
                    out.push(Token { kind: Tok::Id(inner.trim_matches(is_js_space).to_string()), at: i });
                    i = j + 1;
                    continue;
                }
                None => return Err(format!("unclosed-field at {i}")),
            }
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_' || chars[j] == '.') {
                j += 1;
            }
            out.push(Token { kind: Tok::Id(chars[start..j].iter().collect()), at: start });
            i = j;
            continue;
        }
        let rest: String = chars[i..].iter().collect();
        let op = OPS.iter().find(|o| rest.starts_with(**o));
        let Some(op) = op else { return Err(format!("character at {i}")) };
        out.push(Token { kind: Tok::Op(op), at: i });
        i += op.chars().count();
        if out.len() > LIMITS_TOKENS {
            return Err(format!("too-long at {i}"));
        }
    }
    Ok(out)
}

struct Parser {
    tk: Vec<Token>,
    p: usize,
    depth: usize,
    text_len: usize,
}

impl Parser {
    fn at(&self) -> usize {
        self.tk.get(self.p).map(|t| t.at).unwrap_or(self.text_len)
    }
    fn is_op(&self, v: &str) -> bool {
        matches!(self.tk.get(self.p), Some(Token { kind: Tok::Op(o), .. }) if *o == v)
    }
    fn need(&mut self, v: &str) -> Result<(), String> {
        if !self.is_op(v) {
            return Err(format!("expected {v} at {}", self.at()));
        }
        self.p += 1;
        Ok(())
    }
    fn peek_op_in(&self, ops: &[&str]) -> Option<&'static str> {
        match self.tk.get(self.p) {
            Some(Token { kind: Tok::Op(o), .. }) if ops.contains(o) => Some(o),
            _ => None,
        }
    }
    fn bin_loop(&mut self, ops: &[&str], next: fn(&mut Parser) -> Result<Ast, String>) -> Result<Ast, String> {
        let mut l = next(self)?;
        while let Some(op) = self.peek_op_in(ops) {
            self.p += 1;
            let r = next(self)?;
            l = Ast::Bin { op: op.to_string(), l: Box::new(l), r: Box::new(r) };
        }
        Ok(l)
    }
    fn prim(&mut self) -> Result<Ast, String> {
        self.depth += 1;
        if self.depth > LIMITS_DEPTH {
            return Err(format!("too-deep at {}", self.at()));
        }
        let r = self.prim_inner();
        self.depth -= 1;
        r
    }
    fn prim_inner(&mut self) -> Result<Ast, String> {
        let Some(x) = self.tk.get(self.p).cloned() else { return Err(format!("missing at {}", self.at())) };
        match x.kind {
            Tok::Num(v) => {
                self.p += 1;
                Ok(Ast::Num(v))
            }
            Tok::Str(v) => {
                self.p += 1;
                Ok(Ast::Str(v))
            }
            Tok::Op("(") => {
                self.p += 1;
                let e = self.cmp()?;
                self.need(")")?;
                Ok(e)
            }
            Tok::Op("-") => {
                self.p += 1;
                Ok(Ast::Neg(Box::new(self.pow()?)))
            }
            Tok::Id(name) => {
                self.p += 1;
                let low = name.to_lowercase();
                if self.is_op("(") {
                    if !FUNCS.contains(&low.as_str()) {
                        return Err(format!("function at {}", x.at));
                    }
                    self.p += 1;
                    let mut args: Vec<Ast> = Vec::new();
                    if !self.is_op(")") {
                        args.push(self.cmp()?);
                        while self.is_op(",") {
                            self.p += 1;
                            args.push(self.cmp()?);
                        }
                    }
                    self.need(")")?;
                    Ok(Ast::Fn { f: low, args })
                } else if low == "true" || low == "false" {
                    Ok(Ast::Bool(low == "true"))
                } else {
                    Ok(Ast::Field(name))
                }
            }
            Tok::Op(_) => Err(format!("unexpected at {}", x.at)),
        }
    }
    fn pow(&mut self) -> Result<Ast, String> {
        let b = self.prim()?;
        if self.is_op("^") {
            self.p += 1;
            self.depth += 1;
            if self.depth > LIMITS_DEPTH {
                return Err(format!("too-deep at {}", self.at()));
            }
            let r = self.pow()?;
            self.depth -= 1;
            return Ok(Ast::Bin { op: "^".to_string(), l: Box::new(b), r: Box::new(r) });
        }
        Ok(b)
    }
    fn mul(&mut self) -> Result<Ast, String> {
        self.bin_loop(&["*", "/", "%"], |p| p.pow())
    }
    fn add(&mut self) -> Result<Ast, String> {
        self.bin_loop(&["+", "-"], |p| p.mul())
    }
    fn cat(&mut self) -> Result<Ast, String> {
        self.bin_loop(&["&"], |p| p.add())
    }
    fn cmp(&mut self) -> Result<Ast, String> {
        let l = self.cat()?;
        if let Some(op) = self.peek_op_in(&["=", "<>", "<", "<=", ">", ">="]) {
            self.p += 1;
            let r = self.cat()?;
            return Ok(Ast::Bin { op: op.to_string(), l: Box::new(l), r: Box::new(r) });
        }
        Ok(l)
    }
}

/// `parseExpr(text)`.
pub fn parse_expr(text: &str) -> Result<Ast, String> {
    let tk = tokenize(text)?;
    if tk.is_empty() {
        return Ok(Ast::Str(String::new()));
    }
    let mut p = Parser { tk, p: 0, depth: 0, text_len: len16(text) };
    let e = p.cmp()?;
    if p.p < p.tk.len() {
        return Err(format!("unexpected at {}", p.tk[p.p].at));
    }
    Ok(e)
}

fn finite_num(v: &Value) -> bool {
    v.as_f64().is_some_and(f64::is_finite) && v.is_number()
}

fn num_coerce(v: &Value) -> Result<f64, String> {
    if finite_num(v) {
        return Ok(v.as_f64().unwrap_or(0.0));
    }
    match v {
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        Value::Null => Ok(0.0),
        Value::String(s) => {
            if s.is_empty() {
                return Ok(0.0);
            }
            let t = s.trim_matches(is_js_space);
            if t.is_empty() {
                return Ok(0.0);
            }
            match t.parse::<f64>() {
                Ok(x) if x.is_finite() => Ok(x),
                _ => Err("#ERR".to_string()),
            }
        }
        _ => Err("#ERR".to_string()),
    }
}

fn str_coerce(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(0.0);
            if x.is_finite() { num_to_string(js_round(x * 1e9) / 1e9) } else { num_to_string(x) }
        }
        other => crate::js::to_js_string(other),
    }
}

fn truthy_val(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if x.is_finite() { x != 0.0 } else { true }
        }
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// A field by name: exact, else case-insensitive, else with spaces ↔ underscores ("Net area" finds net_area).
fn field_of(row: &Value, name: &str) -> Option<Value> {
    let o = row.as_object()?;
    if let Some(v) = o.get(name) {
        return Some(v.clone());
    }
    let mut k = String::new();
    let mut in_space = false;
    for c in name.to_lowercase().chars() {
        if is_js_space(c) {
            if !in_space {
                k.push('_');
            }
            in_space = true;
        } else {
            k.push(c);
            in_space = false;
        }
    }
    for (key, val) in o {
        if key.to_lowercase() == k {
            return Some(val.clone());
        }
    }
    None
}

fn ev(n: &Ast, row: &Value) -> Result<Value, String> {
    match n {
        Ast::Num(v) => Ok(serde_json::json!(v)),
        Ast::Str(v) => Ok(Value::from(v.clone())),
        Ast::Bool(v) => Ok(Value::Bool(*v)),
        Ast::Field(name) => Ok(field_of(row, name).unwrap_or(Value::Null)),
        Ast::Neg(e) => Ok(Value::from(-num_coerce(&ev(e, row)?)?)),
        Ast::Bin { op, l, r } => {
            let a = ev(l, row)?;
            let b = ev(r, row)?;
            match op.as_str() {
                "+" => Ok(Value::from(num_coerce(&a)? + num_coerce(&b)?)),
                "-" => Ok(Value::from(num_coerce(&a)? - num_coerce(&b)?)),
                "*" => Ok(Value::from(num_coerce(&a)? * num_coerce(&b)?)),
                "/" => {
                    let d = num_coerce(&b)?;
                    if d == 0.0 {
                        return Err("#DIV/0".to_string());
                    }
                    Ok(Value::from(num_coerce(&a)? / d))
                }
                "%" => {
                    let d = num_coerce(&b)?;
                    if d == 0.0 {
                        return Err("#DIV/0".to_string());
                    }
                    Ok(Value::from(num_coerce(&a)? % d))
                }
                "^" => {
                    let x = num_coerce(&a)?.powf(num_coerce(&b)?);
                    if !x.is_finite() {
                        return Err("#ERR".to_string());
                    }
                    Ok(Value::from(x))
                }
                "&" => {
                    let s = format!("{}{}", str_coerce(&a), str_coerce(&b));
                    Ok(Value::from(slice16(&s, 2000)))
                }
                _ => {
                    let both = (finite_num(&a) || a.is_boolean()) && (finite_num(&b) || b.is_boolean());
                    if both {
                        let x = num_coerce(&a)?;
                        let y = num_coerce(&b)?;
                        let r = match op.as_str() {
                            "=" => x == y,
                            "<>" => x != y,
                            "<" => x < y,
                            "<=" => x <= y,
                            ">" => x > y,
                            ">=" => x >= y,
                            _ => false,
                        };
                        Ok(Value::Bool(r))
                    } else {
                        let x = str_coerce(&a).to_lowercase();
                        let y = str_coerce(&b).to_lowercase();
                        let r = match op.as_str() {
                            "=" => x == y,
                            "<>" => x != y,
                            "<" => x < y,
                            "<=" => x <= y,
                            ">" => x > y,
                            ">=" => x >= y,
                            _ => false,
                        };
                        Ok(Value::Bool(r))
                    }
                }
            }
        }
        Ast::Fn { f, args } => {
            let a = |i: usize| -> Result<Value, String> { ev(&args[i], row) };
            match f.as_str() {
                "if" => {
                    if truthy_val(&a(0)?) {
                        Ok(if args.len() > 1 { a(1)? } else { Value::Bool(true) })
                    } else {
                        Ok(if args.len() > 2 { a(2)? } else { Value::Bool(false) })
                    }
                }
                "and" => {
                    for i in 0..args.len() {
                        if !truthy_val(&a(i)?) {
                            return Ok(Value::Bool(false));
                        }
                    }
                    Ok(Value::Bool(true))
                }
                "or" => {
                    for i in 0..args.len() {
                        if truthy_val(&a(i)?) {
                            return Ok(Value::Bool(true));
                        }
                    }
                    Ok(Value::Bool(false))
                }
                "not" => Ok(Value::Bool(!truthy_val(&a(0)?))),
                "round" => {
                    let d = if args.len() > 1 { num_coerce(&a(1)?)?.max(0.0).min(10.0) } else { 0.0 };
                    let d = js_round(d);
                    let k = 10f64.powf(d);
                    Ok(Value::from(js_round(num_coerce(&a(0)?)? * k) / k))
                }
                "ceil" => Ok(Value::from(num_coerce(&a(0)?)?.ceil())),
                "floor" => Ok(Value::from(num_coerce(&a(0)?)?.floor())),
                "abs" => Ok(Value::from(num_coerce(&a(0)?)?.abs())),
                "sqrt" => {
                    let v = num_coerce(&a(0)?)?;
                    if v < 0.0 {
                        return Err("#ERR".to_string());
                    }
                    Ok(Value::from(v.sqrt()))
                }
                "min" | "max" => {
                    if args.is_empty() {
                        return Err("#ERR".to_string());
                    }
                    let mut m = num_coerce(&a(0)?)?;
                    for i in 1..args.len() {
                        let v = num_coerce(&a(i)?)?;
                        m = if f == "min" { m.min(v) } else { m.max(v) };
                    }
                    Ok(Value::from(m))
                }
                "concat" => {
                    let mut s = String::new();
                    for i in 0..args.len() {
                        s.push_str(&str_coerce(&a(i)?));
                    }
                    Ok(Value::from(slice16(&s, 2000)))
                }
                "upper" => Ok(Value::from(str_coerce(&a(0)?).to_uppercase())),
                "lower" => Ok(Value::from(str_coerce(&a(0)?).to_lowercase())),
                "len" => Ok(Value::from(len16(&str_coerce(&a(0)?)) as f64)),
                "text" => {
                    let d = if args.len() > 1 { num_coerce(&a(1)?)?.max(0.0).min(10.0) } else { 2.0 };
                    let d = js_round(d) as usize;
                    Ok(Value::from(format!("{:.*}", d, num_coerce(&a(0)?)?)))
                }
                _ => Err("#ERR".to_string()),
            }
        }
    }
}

/// `evalExpr(ast, row)`: a cell error comes back as its code string ("#ERR", "#DIV/0"); a non-finite number is "#ERR".
pub fn eval_expr(ast: &Ast, row: &Value) -> Value {
    match ev(ast, row) {
        Ok(v) => match &v {
            Value::Number(n) if !n.as_f64().is_some_and(f64::is_finite) => Value::from("#ERR"),
            _ => v,
        },
        Err(code) => Value::from(code),
    }
}
