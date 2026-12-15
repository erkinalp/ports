//! `worksheet.js` — worksheets linked to objects (TakeoffCraft 0.8 LA.8; the shared canonical module). No DOM, no
//! eval: the formulas go through our own small parser (`parse_expr`).
//!
//!   parse_expr(text) → ast (Err("<code> at <pos>") on bad input) · eval_expr(ast, row) → number | string | boolean | null,
//!   a cell error as its code string ("#ERR", "#DIV/0")
//!   operators + - * / % ^, & (join text), = <> < <= > >=, unary −; numbers, "text", fields by name (botanical, qty, area)
//!   or in brackets ([Net area]); functions round(x, d) ceil floor abs sqrt min max if(c, a, b) and or not concat upper
//!   lower len text(x, d). A missing field is null (and a null in arithmetic is 0).
//!
//!   clean_worksheet(raw, sources) → a worksheet | None (untrusted) · run_worksheet(ws, rows) → { head, body, totals,
//!   errors, count } · fields_of(rows) · to_csv(res, totalLabel) · to_xlsx_sheet(res, name, totalLabel) ·
//!   table_layout(res, opts) (paper mm: strokes, texts, height, rows). `tables/formula.js` rides on this.
//!
//!   A worksheet = { id, name, source, columns: [{ label, expr, total: '' | 'sum' | 'count' | 'avg' | 'min' | 'max',
//!     dec: 0–6 | null }], group: '' | expr, filter: '' | expr, sort: { col, dir: 1 | -1 } | null, onSheet: bool }.

use crate::jv;
use cc_m3d::js::{round as js_round, slice16};
use serde_json::{Value, json};

fn len16(s: &str) -> usize {
    jv::len16(s)
}
fn num_to_string(x: f64) -> String {
    jv::num_str(x)
}
pub const LIMITS_EXPR: usize = 500;
pub const LIMITS_TOKENS: usize = 400;
pub const LIMITS_COLUMNS: usize = 40;
pub const LIMITS_ROWS: usize = 20000;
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
        other => jv::to_string(Some(other)),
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
                    Ok(Value::from(js_to_fixed(num_coerce(&a(0)?)?, d)))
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

// ---- worksheets ----

fn is_ws_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// `String(v ?? '')`.
fn value_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => jv::to_string(Some(x)),
    }
}

/// `clean(v, n)`: control characters to spaces, trimmed, cut.
fn clean_text(v: Option<&Value>, n: usize) -> String {
    let s = value_text(v);
    let r: String = s.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    slice16(r.trim_matches(is_ws_space), n)
}

fn text_cut(v: Option<&Value>, n: usize) -> String {
    slice16(&value_text(v), n)
}

fn id_ok(s: &str) -> bool {
    match s.strip_prefix('w') {
        Some(rest) => (1..=16).contains(&rest.chars().count()) && rest.chars().all(|c| c.is_ascii_digit()),
        None => false,
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn index_of(n: f64) -> Option<usize> {
    if n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= 9_007_199_254_740_991.0 { Some(n as usize) } else { None }
}

/// `cleanWorksheet(raw, sources)` (untrusted): null for a bad id/source/empty columns.
pub fn clean_worksheet(raw: &Value, sources: Option<&[String]>) -> Option<Value> {
    let obj = raw.as_object()?;
    let id = match obj.get("id") {
        None | Some(Value::Null) => String::new(),
        Some(v) => jv::to_string(Some(v)),
    };
    if !id_ok(&id) {
        return None;
    }
    let source = clean_text(obj.get("source"), 40);
    if source.is_empty() || sources.is_some_and(|s| !s.iter().any(|x| *x == source)) {
        return None;
    }
    let mut columns: Vec<Value> = Vec::new();
    if let Some(list) = obj.get("columns").and_then(Value::as_array) {
        for c in list.iter().take(LIMITS_COLUMNS) {
            let Some(co) = c.as_object() else { continue };
            let expr = text_cut(co.get("expr"), LIMITS_EXPR);
            let mut label = clean_text(co.get("label"), 60);
            if label.is_empty() {
                label = clean_text(Some(&Value::String(expr.clone())), 60);
            }
            let total = co.get("total").and_then(Value::as_str).filter(|t| TOTALS.contains(t)).unwrap_or("").to_string();
            let dec = co
                .get("dec")
                .and_then(Value::as_f64)
                .filter(|d| *d >= 0.0 && *d <= 6.0 && d.fract() == 0.0)
                .map_or(Value::Null, Value::from);
            columns.push(json!({ "label": label, "expr": expr, "total": total, "dec": dec }));
        }
    }
    if columns.is_empty() {
        return None;
    }
    let group = text_cut(obj.get("group"), LIMITS_EXPR);
    let filter = text_cut(obj.get("filter"), LIMITS_EXPR);
    let sort = match obj.get("sort").and_then(Value::as_object) {
        Some(s) => {
            let col = s.get("col").and_then(Value::as_f64).and_then(index_of).filter(|c| *c < columns.len());
            match col {
                Some(c) => {
                    let dir = if s.get("dir").and_then(Value::as_f64) == Some(-1.0) { -1 } else { 1 };
                    Some(json!({ "col": c, "dir": dir }))
                }
                None => None,
            }
        }
        None => None,
    };
    let name = clean_text(obj.get("name"), 120);
    Some(json!({
        "id": id,
        "name": if name.is_empty() { id.clone() } else { name },
        "source": source,
        "columns": columns,
        "group": if parse_expr(&group).is_ok() { group } else { String::new() },
        "filter": if parse_expr(&filter).is_ok() { filter } else { String::new() },
        "sort": sort,
        "onSheet": obj.get("onSheet") == Some(&Value::Bool(true)),
    }))
}

/// `Number.prototype.toFixed(d)` (the ECMAScript rule: the nearest multiple of 10^-d, ties to the larger
/// magnitude, on the exact binary value).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn js_to_fixed(x: f64, d: usize) -> String {
    if !x.is_finite() {
        return x.to_string();
    }
    let neg = x < 0.0;
    let k = 10f64.powi(i32::try_from(d).unwrap_or(0));
    let scaled = (x.abs() * k + 0.5).floor();
    let format_fallback = || format!("{:.*}", d, x);
    if !scaled.is_finite() || scaled >= 9.0e15 {
        return format_fallback();
    }
    let n = scaled as u64;
    let ds = n.to_string();
    let (int_part, frac_part) = if d == 0 {
        (ds, String::new())
    } else if ds.len() <= d {
        ("0".to_string(), format!("{}{}", "0".repeat(d.saturating_sub(ds.len())), ds))
    } else {
        let cut = ds.len().saturating_sub(d);
        (ds.get(..cut).unwrap_or("0").to_string(), ds.get(cut..).unwrap_or("").to_string())
    };
    let sign = if neg && n != 0 { "-" } else { "" };
    if d == 0 { format!("{sign}{int_part}") } else { format!("{sign}{int_part}.{frac_part}") }
}

/// `fmt(v, dec)`: a finite number with its decimals (`Number(v.toFixed(dec))`), anything else as it is.
fn fmt_dec(v: &Value, dec: Option<usize>) -> Value {
    match (v.as_f64().filter(|_| v.is_number()), dec) {
        (Some(x), Some(d)) if x.is_finite() => js_to_fixed(x, d).parse::<f64>().map_or(v.clone(), Value::from),
        _ => v.clone(),
    }
}

fn total_of(kind: &str, vals: &[Value]) -> Value {
    let nums: Vec<f64> =
        vals.iter().filter_map(|v| v.as_f64().filter(|_| v.is_number() && v.as_f64().is_some_and(f64::is_finite))).collect();
    if kind == "count" {
        let n = vals.iter().filter(|v| !(v.is_null() || v.as_str() == Some(""))).count();
        return Value::from(n);
    }
    if nums.is_empty() {
        return Value::from("");
    }
    let sum: f64 = nums.iter().fold(0.0, |a, b| a + b);
    let v = match kind {
        "sum" => sum,
        "avg" => sum / nums.len() as f64,
        "min" => nums.iter().copied().fold(f64::INFINITY, f64::min),
        "max" => nums.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        _ => return Value::from(""),
    };
    Value::from(v)
}

fn locale_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let n = ac.len().min(bc.len());
    for i in 0..n {
        let (x, y) = (ac.get(i).copied().unwrap_or('\0'), bc.get(i).copied().unwrap_or('\0'));
        let xl = x.to_ascii_lowercase();
        let yl = y.to_ascii_lowercase();
        if xl != yl {
            return xl.cmp(&yl);
        }
        if x != y {
            return x.cmp(&y);
        }
    }
    ac.len().cmp(&bc.len())
}

struct WsLine {
    g: String,
    cells: Vec<Value>,
}

/// `runWorksheet(ws, rows)` → { head, body, totals, errors, count }.
pub fn run_worksheet(ws: &Value, rows: &Value) -> Value {
    let cols: Vec<Value> = ws.get("columns").and_then(Value::as_array).cloned().unwrap_or_default();
    let n = cols.len();
    let mut errors: Vec<Value> = Vec::new();
    let mut parsed: Vec<Option<Ast>> = Vec::new();
    for (i, c) in cols.iter().enumerate() {
        let expr = c.get("expr").and_then(Value::as_str).unwrap_or("");
        match parse_expr(expr) {
            Ok(a) => parsed.push(Some(a)),
            Err(e) => {
                errors.push(json!({ "col": i, "msg": e }));
                parsed.push(None);
            }
        }
    }
    let mut filter_ast: Option<Ast> = None;
    if let Some(f) = ws.get("filter").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        match parse_expr(f) {
            Ok(a) => filter_ast = Some(a),
            Err(e) => errors.push(json!({ "col": -1, "msg": e })),
        }
    }
    let mut group_ast: Option<Ast> = None;
    if let Some(g) = ws.get("group").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        match parse_expr(g) {
            Ok(a) => group_ast = Some(a),
            Err(e) => errors.push(json!({ "col": -2, "msg": e })),
        }
    }
    let all_rows: Vec<Value> = rows.as_array().cloned().unwrap_or_default();
    let src: Vec<Value> =
        all_rows.into_iter().take(LIMITS_ROWS).filter(|r| filter_ast.as_ref().is_none_or(|a| jv::truthy(Some(&eval_expr(a, r))))).collect();
    let dec_of = |i: usize| -> Option<usize> { cols.get(i).and_then(|c| c.get("dec")).and_then(Value::as_f64).and_then(index_of) };
    let mut lines: Vec<WsLine> = src
        .iter()
        .map(|r| {
            let g = group_ast.as_ref().map_or_else(String::new, |a| jv::to_string(Some(&eval_expr(a, r))));
            let cells: Vec<Value> = parsed
                .iter()
                .enumerate()
                .map(|(i, a)| match a {
                    Some(ast) => fmt_dec(&eval_expr(ast, r), dec_of(i)),
                    None => Value::from("#ERR"),
                })
                .collect();
            WsLine { g, cells }
        })
        .collect();
    if let Some(s) = ws.get("sort").and_then(Value::as_object) {
        if let Some(c) = s.get("col").and_then(Value::as_f64).and_then(index_of).filter(|c| *c < n) {
            let dir = s.get("dir").and_then(Value::as_f64).unwrap_or(1.0);
            lines.sort_by(|a, b| {
                let x = a.cells.get(c).cloned().unwrap_or(Value::Null);
                let y = b.cells.get(c).cloned().unwrap_or(Value::Null);
                let ord = match (
                    x.as_f64().filter(|_| x.is_number() && x.as_f64().is_some_and(f64::is_finite)),
                    y.as_f64().filter(|_| y.is_number() && y.as_f64().is_some_and(f64::is_finite)),
                ) {
                    (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
                    _ => locale_cmp(&value_text(Some(&x)), &value_text(Some(&y))),
                };
                if dir == -1.0 { ord.reverse() } else { ord }
            });
        }
    }
    let has_total = |c: &Value| c.get("total").and_then(Value::as_str).is_some_and(|t| !t.is_empty());
    let sub = |ls: &[&WsLine]| -> Vec<Value> {
        cols.iter()
            .enumerate()
            .map(|(i, c)| {
                let kind = c.get("total").and_then(Value::as_str).unwrap_or("");
                if kind.is_empty() {
                    return Value::from("");
                }
                let vals: Vec<Value> = ls.iter().map(|l| l.cells.get(i).cloned().unwrap_or(Value::Null)).collect();
                fmt_dec(&total_of(kind, &vals), dec_of(i))
            })
            .collect()
    };
    let mut body: Vec<Value> = Vec::new();
    if let Some(_g) = group_ast.as_ref() {
        let mut groups: Vec<(String, Vec<&WsLine>)> = Vec::new();
        for l in &lines {
            match groups.iter_mut().find(|(k, _)| *k == l.g) {
                Some((_, ls)) => ls.push(l),
                None => groups.push((l.g.clone(), vec![l])),
            }
        }
        groups.sort_by(|a, b| locale_cmp(&a.0, &b.0));
        for (g, ls) in &groups {
            let mut cells: Vec<Value> = vec![Value::from(g.clone())];
            for _ in 1..n {
                cells.push(Value::from(""));
            }
            body.push(json!({ "kind": "group", "cells": cells }));
            for l in ls {
                body.push(json!({ "kind": "row", "cells": l.cells }));
            }
            if cols.iter().any(has_total) {
                body.push(json!({ "kind": "subtotal", "cells": sub(ls) }));
            }
        }
    } else {
        for l in &lines {
            body.push(json!({ "kind": "row", "cells": l.cells }));
        }
    }
    let totals = if cols.iter().any(has_total) {
        let all: Vec<&WsLine> = lines.iter().collect();
        Value::Array(sub(&all))
    } else {
        Value::Null
    };
    let head: Vec<Value> = cols.iter().map(|c| c.get("label").cloned().unwrap_or(Value::Null)).collect();
    json!({ "head": head, "body": body, "totals": totals, "errors": errors, "count": lines.len() })
}

/// `fieldsOf(rows)`: the field names seen (first 200 rows), in order.
pub fn fields_of(rows: &Value) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for r in rows.as_array().map(|a| a.to_vec()).unwrap_or_default().iter().take(200) {
        if let Some(o) = r.as_object() {
            for k in o.keys() {
                if !seen.iter().any(|x| x == k) {
                    seen.push(k.clone());
                }
            }
        }
    }
    seen
}

fn csv_cell(v: &Value) -> String {
    let s = match v {
        Value::Null => String::new(),
        other => jv::to_string(Some(other)),
    };
    let first = s.chars().next();
    let formula = matches!(first, Some('=') | Some('+') | Some('-') | Some('@') | Some('\t') | Some('\r'));
    // /^-?\d+([.,]\d+)?([eE][+-]?\d+)?$/
    let numeric_re = |t: &str| -> bool {
        let b = t.as_bytes();
        let mut i = 0usize;
        if b.get(i) == Some(&b'-') {
            i += 1;
        }
        let ds = i;
        while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
        }
        if i == ds {
            return false;
        }
        if matches!(b.get(i), Some(b'.') | Some(b',')) {
            i += 1;
            let fs = i;
            while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
            }
            if i == fs {
                return false;
            }
        }
        if matches!(b.get(i), Some(b'e') | Some(b'E')) {
            i += 1;
            if matches!(b.get(i), Some(b'+') | Some(b'-')) {
                i += 1;
            }
            let es = i;
            while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
            }
            if i == es {
                return false;
            }
        }
        i == b.len()
    };
    let guarded = if formula && !numeric_re(&s) { format!("'{s}") } else { s };
    if guarded.contains(',') || guarded.contains('"') || guarded.contains('\r') || guarded.contains('\n') {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

/// `toCsv(res, { totalLabel })`: the head, the body lines and the totals as CSV (guarded cells, \r\n rows).
pub fn to_csv(res: &Value, total_label: &str) -> String {
    let mut rows: Vec<Vec<Value>> = Vec::new();
    rows.push(res.get("head").and_then(Value::as_array).cloned().unwrap_or_default());
    for b in res.get("body").and_then(Value::as_array).cloned().unwrap_or_default() {
        rows.push(b.get("cells").and_then(Value::as_array).cloned().unwrap_or_default());
    }
    if let Some(t) = res.get("totals").and_then(Value::as_array) {
        let cells: Vec<Value> = t
            .iter()
            .enumerate()
            .map(|(i, v)| if i == 0 && v.as_str() == Some("") { Value::from(total_label) } else { v.clone() })
            .collect();
        rows.push(cells);
    }
    let mut out = String::new();
    for r in rows {
        let line: Vec<String> = r.iter().map(csv_cell).collect();
        out.push_str(&line.join(","));
        out.push_str("\r\n");
    }
    out
}

/// `toXlsxSheet(res, { name, totalLabel })` → { name, cols, rows, freeze }.
pub fn to_xlsx_sheet(res: &Value, name: &str, total_label: &str) -> Value {
    let head: Vec<Value> = res.get("head").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut rows: Vec<Value> = Vec::new();
    rows.push(Value::Array(head.iter().map(|h| json!({ "v": h, "s": "head" })).collect()));
    let body: Vec<Value> = res.get("body").and_then(Value::as_array).cloned().unwrap_or_default();
    for b in &body {
        let kind = b.get("kind").and_then(Value::as_str).unwrap_or("");
        let cells: Vec<Value> = b.get("cells").and_then(Value::as_array).cloned().unwrap_or_default();
        if kind == "row" {
            rows.push(Value::Array(cells));
        } else {
            rows.push(Value::Array(cells.iter().map(|v| json!({ "v": v, "s": "head" })).collect()));
        }
    }
    if let Some(t) = res.get("totals").and_then(Value::as_array) {
        rows.push(Value::Array(t.iter().enumerate().map(|(i, v)| json!({ "v": if i == 0 && v.as_str() == Some("") { Value::from(total_label) } else { v.clone() }, "s": "head" })).collect()));
    }
    let cols: Vec<Value> = head
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let mut m = jv::len16(&value_text(Some(h)));
            for b in body.iter().take(200) {
                let v = b.get("cells").and_then(|c| c.get(i)).cloned().unwrap_or(Value::Null);
                m = m.max(jv::len16(&value_text(Some(&v))));
            }
            let wid = m.saturating_add(2).clamp(8, 40);
            Value::from(wid)
        })
        .collect();
    let safe: String = name.chars().map(|c| if matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':') { ' ' } else { c }).collect();
    let nm = slice16(&safe, 31);
    json!({ "name": if nm.is_empty() { "Worksheet".to_string() } else { nm }, "cols": cols, "rows": rows, "freeze": 1 })
}

/// The options of `table_layout` (the JS defaults).
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    pub x0: f64,
    pub y1: f64,
    pub width: f64,
    pub row_h: f64,
    pub text_h: f64,
    pub max_rows: usize,
    pub total_label: &'static str,
}
impl Default for Layout {
    fn default() -> Layout {
        Layout { x0: 0.0, y1: 0.0, width: 180.0, row_h: 5.0, text_h: 1.8, max_rows: 1000, total_label: "Total" }
    }
}

/// `tableLayout(res, opts)`: the lined grid in paper mm — strokes, texts, the height and the row count.
pub fn table_layout(res: &Value, o: Layout) -> Value {
    let head: Vec<Value> = res.get("head").and_then(Value::as_array).cloned().unwrap_or_default();
    let n = head.len();
    let mut all: Vec<(String, Vec<Value>)> = vec![("head".to_string(), head.clone())];
    for b in res.get("body").and_then(Value::as_array).cloned().unwrap_or_default() {
        let kind = b.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
        all.push((kind, b.get("cells").and_then(Value::as_array).cloned().unwrap_or_default()));
    }
    if let Some(t) = res.get("totals").and_then(Value::as_array) {
        let cells: Vec<Value> = t
            .iter()
            .enumerate()
            .map(|(i, v)| if i == 0 && v.as_str() == Some("") { Value::from(o.total_label) } else { v.clone() })
            .collect();
        all.push(("total".to_string(), cells));
    }
    all.truncate(o.max_rows);
    let w: Vec<usize> = (0..n)
        .map(|i| {
            let mut m = jv::len16(&value_text(head.get(i)));
            for (_, cells) in all.iter().take(200) {
                let v = cells.get(i).cloned().unwrap_or(Value::Null);
                m = m.max(jv::len16(&value_text(Some(&v))));
            }
            m.max(3)
        })
        .collect();
    let sum: usize = w.iter().fold(0usize, |a, b| a.saturating_add(*b));
    let sum = if sum == 0 { 1 } else { sum };
    let cw: Vec<f64> = w.iter().map(|x| (*x as f64 / sum as f64) * o.width).collect();
    let mut strokes: Vec<Value> = Vec::new();
    let mut texts: Vec<Value> = Vec::new();
    let mut y = o.y1;
    for (kind, cells) in &all {
        let mut x = o.x0;
        for i in 0..n {
            let v = cells.get(i).cloned().unwrap_or(Value::Null);
            let numeric = v.as_f64().is_some_and(|g| v.is_number() && g.is_finite());
            let text = if numeric {
                let g = v.as_f64().unwrap_or(0.0);
                jv::to_string(Some(&Value::from(js_round(g * 1e6) / 1e6)))
            } else {
                value_text(Some(&v))
            };
            let cwi = cw.get(i).copied().unwrap_or(0.0);
            let fits = (cwi / (o.text_h * 0.55)).floor().max(1.0);
            let fits = index_of(fits).unwrap_or(1);
            let chars = jv::len16(&text);
            let shown = if chars > fits { format!("{}…", slice16(&text, fits.saturating_sub(1))) } else { text.clone() };
            texts.push(json!({
                "x": if numeric { x + cwi - 1.0 } else { x + 1.0 },
                "y": y - o.row_h + (o.row_h - o.text_h) / 2.0 + 0.2,
                "h": o.text_h,
                "text": shown,
                "align": if numeric { "right" } else { "left" },
                "bold": kind != "row",
            }));
            x += cwi;
        }
        let (wgt, kind_stroke) = if kind == "head" || kind == "total" { (0.35, true) } else { (0.13, false) };
        let _ = kind_stroke;
        strokes.push(json!({ "pts": [{ "x": o.x0, "y": y - o.row_h }, { "x": o.x0 + o.width, "y": y - o.row_h }], "w": wgt }));
        y -= o.row_h;
    }
    strokes.push(json!({ "pts": [{ "x": o.x0, "y": o.y1 }, { "x": o.x0 + o.width, "y": o.y1 }], "w": 0.35 }));
    let mut x = o.x0;
    for i in 0..=n {
        strokes.push(json!({
            "pts": [{ "x": x, "y": o.y1 }, { "x": x, "y": y }],
            "w": if i == 0 || i == n { 0.35 } else { 0.13 },
        }));
        x += cw.get(i).copied().unwrap_or(0.0);
    }
    json!({ "strokes": strokes, "texts": texts, "height": o.y1 - y, "rows": all.len() })
}
