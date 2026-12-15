//! `tables/formula.js` — worked-out columns for the one table engine (MarkupCraft 0.10; shared `lib/tables`). No DOM,
//! no eval: the formulas travel inside files other people open. The text is read by the worksheet parser
//! ([`crate::worksheet::parse_expr`]); this file checks the units over its tree and works each row out in 64-bit
//! numbers.
//!
//! A FORMULA (kept with a host's set-up): { id, label, expr, unit?, decimals? }. Every number carries the power of
//! length it stands for (0 plain or count, 1 length, 2 area, 3 volume); * and / add and subtract them; + - comparisons,
//! min, max and the sides of if() need equal powers; a number written in the formula takes the power of what it stands
//! beside there; a result of power 1–3 is a length, area or volume (other powers are refused).
//!
//!   clean_formulas(raw) → { formulas, errors }        (untrusted; never throws)
//!   with_formulas(table, formulas, fmt, words) → { table, errors }
//!   check_formula(table, formula) → { kind } | { error } · names_of(table) · describe_error(error)

use crate::worksheet::{Ast, js_to_fixed, parse_expr};
use serde_json::{Map, Value, json};
use std::rc::Rc;

/// The JS semantics this file leans on (the takeoff branch's `jv` names, kept local).
mod jv {
    use serde_json::Value;

    pub fn to_string(v: Option<&Value>) -> String {
        match v {
            None | Some(Value::Null) => String::new(),
            Some(x) => crate::js::to_js_string(x),
        }
    }
    pub fn num_str(x: f64) -> String {
        crate::js::num_to_string(x)
    }
    pub fn truthy(v: Option<&Value>) -> bool {
        crate::js::truthy(v)
    }
    pub fn len16(s: &str) -> usize {
        crate::js::len16(s)
    }
}

pub const MAX_FORMULAS: usize = 12;
pub const FORMULA_LIMITS_LABEL: usize = 80;
pub const FORMULA_LIMITS_EXPR: usize = 500;

const UNIT_MM: [(&str, f64); 5] = [("mm", 1.0), ("cm", 10.0), ("m", 1000.0), ("in", 25.4), ("ft", 304.8)];
const LENGTH_NAMES: [(&str, f64); 5] = [("mm", 1.0), ("cm", 10.0), ("m", 1000.0), ("inch", 25.4), ("ft", 304.8)];
const DIM: [&str; 4] = ["number", "length", "area", "volume"];

fn is_ws_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// `tidy(s, max)`: String(s ?? ''), control characters to spaces, whitespace runs collapsed, trimmed, cut.
fn tidy(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => jv::to_string(Some(x)),
    };
    let r: String = s.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    let collapsed: Vec<&str> = r.split(is_ws_space).filter(|p| !p.is_empty()).collect();
    crate::js::slice16(collapsed.join(" ").trim(), max)
}

/// `slug(s)`: lowercase, non [a-z0-9] runs → '-', trimmed of '-', 40 characters, "col" when empty.
fn slug(s: &str) -> String {
    let low = s.to_lowercase();
    let mut out = String::new();
    let mut dash = false;
    for c in low.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c);
        } else {
            dash = true;
        }
    }
    let cut = crate::js::slice16(&out, 40);
    if cut.is_empty() { "col".to_string() } else { cut }
}

fn plain(v: &Value) -> bool {
    v.is_object()
}

fn to_precision(x: f64, p: usize) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    format!("{:.*e}", p.saturating_sub(1), x).parse::<f64>().unwrap_or(x)
}

#[derive(Debug, Clone, PartialEq)]
enum Ty {
    Num { p: i32, count: bool, lit: bool },
    Text,
    Bool,
    Any,
}

fn num_ty(p: i32) -> Ty {
    Ty::Num { p, count: false, lit: false }
}

#[derive(Debug, Clone)]
enum Val {
    Null,
    Num(f64),
    Bool(bool),
    Text(String),
}

#[derive(Debug, Clone)]
enum FErr {
    Wrong(Value),
    Cell(String),
}

type Run = Rc<dyn Fn(usize) -> Result<Val, String>>;

#[derive(Clone)]
struct Comp {
    ty: Ty,
    run: Run,
}

struct TableData {
    rows: Vec<Value>,
    vals: Vec<Value>,
}

#[derive(Clone)]
struct ColInfo {
    id: String,
    formula: Option<String>,
    prop: Option<String>,
    names: Vec<String>,
    ty: Ty,
    bad: Option<String>,
    j: usize,
    data: Rc<TableData>,
}

fn val_js(v: &Val) -> String {
    match v {
        Val::Null => "null".to_string(),
        Val::Bool(b) => b.to_string(),
        Val::Num(x) => jv::num_str(*x),
        Val::Text(s) => s.clone(),
    }
}

fn ty_from(v: &Value) -> Ty {
    match v.get("k").and_then(Value::as_str) {
        Some("num") => Ty::Num {
            p: v.get("p").and_then(Value::as_f64).unwrap_or(0.0) as i32,
            count: v.get("count").and_then(Value::as_bool).unwrap_or(false),
            lit: v.get("lit").and_then(Value::as_bool).unwrap_or(false),
        },
        Some("text") => Ty::Text,
        Some("bool") => Ty::Bool,
        _ => Ty::Any,
    }
}

fn ty_json(t: &Ty) -> Value {
    match t {
        Ty::Num { p, count, lit } => json!({ "k": "num", "p": p, "count": count, "lit": lit }),
        Ty::Text => json!({ "k": "text" }),
        Ty::Bool => json!({ "k": "bool" }),
        Ty::Any => json!({ "k": "any" }),
    }
}

fn type_of_col(c: &Value) -> Ty {
    if c.get("prop").is_some_and(|v| jv::truthy(Some(v))) {
        return Ty::Any;
    }
    match c.get("kind").and_then(Value::as_str) {
        Some("length") => num_ty(1),
        Some("area") => num_ty(2),
        Some("volume") => num_ty(3),
        Some("count") => Ty::Num { p: 0, count: true, lit: false },
        Some("number") | Some("money") => num_ty(0),
        _ => Ty::Text,
    }
}

/// `bare(h)`: a heading without a trailing "(...)".
fn bare(h: &str) -> String {
    let t = h.trim_end();
    if t.ends_with(')') {
        if let Some(open) = t.rfind('(') {
            if let Some(inner) = t.get(open + 1..t.len().saturating_sub(1)) {
                if !inner.contains('(') && !inner.contains(')') {
                    return t.get(..open).unwrap_or("").trim().to_string();
                }
            }
        }
    }
    t.trim().to_string()
}

impl ColInfo {
    fn get(&self, r: usize) -> Result<Val, String> {
        if let Some(b) = &self.bad {
            return Err(b.clone());
        }
        if matches!(self.ty, Ty::Num { .. }) {
            let v = self.data.vals.get(r).and_then(|row| row.get(self.j)).and_then(Value::as_f64);
            return Ok(match v {
                Some(x) if x.is_finite() => Val::Num(x),
                _ => Val::Null,
            });
        }
        if self.formula.is_some() && matches!(self.ty, Ty::Bool) {
            let v = self.data.vals.get(r).and_then(|row| row.get(self.j));
            return Ok(match v {
                None | Some(Value::Null) => Val::Null,
                Some(x) if x.as_f64() == Some(1.0) => Val::Bool(true),
                _ => Val::Bool(false),
            });
        }
        let s = match self.data.rows.get(r).and_then(|row| row.get(self.j)) {
            Some(Value::String(s)) => s.clone(),
            Some(v) if !v.is_null() => jv::to_string(Some(v)),
            _ => String::new(),
        };
        Ok(Val::Text(s))
    }
}

/// Every column of the table as a name: its id, its heading, a property's own name, an earlier formula's label.
fn column_names(table: &Value) -> Vec<ColInfo> {
    let cols = table.get("cols").and_then(Value::as_array).cloned().unwrap_or_default();
    let head = table.get("head").and_then(Value::as_array).cloned().unwrap_or_default();
    let data = Rc::new(TableData {
        rows: table.get("rows").and_then(Value::as_array).cloned().unwrap_or_default(),
        vals: table.get("vals").and_then(Value::as_array).cloned().unwrap_or_default(),
    });
    let mut out: Vec<ColInfo> = Vec::new();
    for (j, c) in cols.iter().enumerate() {
        let id = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let formula = c.get("formula").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
        let prop = c.get("prop").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
        let h = head.get(j).map(|v| jv::to_string(Some(v))).unwrap_or_default();
        let mut names: Vec<String> = Vec::new();
        for n in [id.clone(), bare(&h), h.clone()] {
            if !n.is_empty() && !names.contains(&n) {
                names.push(n);
            }
        }
        if let Some(p) = &prop {
            if !names.contains(p) {
                names.push(p.clone());
            }
        }
        if let Some(f) = &formula {
            if !names.contains(f) {
                names.push(f.clone());
            }
        }
        let ty = if formula.is_some() && c.get("type").is_some() && !c.get("type").is_some_and(Value::is_null) {
            ty_from(c.get("type").unwrap_or(&Value::Null))
        } else {
            type_of_col(c)
        };
        let bad = c.get("bad").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
        out.push(ColInfo { id, formula, prop, names, ty, bad, j, data: data.clone() });
    }
    out
}

fn lowercase_collapse(s: &str) -> String {
    let low = s.to_lowercase();
    let collapsed: Vec<String> = low
        .chars()
        .fold((String::new(), false), |(mut acc, mut sp), c| {
            if is_ws_space(c) {
                sp = true;
            } else {
                if sp && !acc.is_empty() {
                    acc.push(' ');
                }
                sp = false;
                acc.push(c);
            }
            (acc, sp)
        })
        .0
        .chars()
        .collect::<String>()
        .split(' ')
        .map(str::to_string)
        .collect();
    collapsed.join(" ").trim().to_string()
}

/// `lookup(names, wanted)`: by id, an earlier formula's label, a property, or the same name case-insensitively.
fn lookup(names: &[ColInfo], wanted: &str) -> Option<ColInfo> {
    let exact = names
        .iter()
        .find(|n| n.formula.is_none() && n.prop.is_none() && n.id == wanted)
        .or_else(|| names.iter().find(|n| n.formula.as_deref() == Some(wanted)))
        .or_else(|| names.iter().find(|n| n.prop.is_some() && n.names.iter().any(|x| x == wanted)));
    if let Some(n) = exact {
        return Some(n.clone());
    }
    let low = lowercase_collapse(wanted);
    let same = |n: &ColInfo| n.names.iter().any(|x| x.to_lowercase() == low);
    names.iter().find(|n| n.formula.is_some() && same(n)).or_else(|| names.iter().find(|n| same(n))).cloned()
}

struct Env {
    names: Vec<ColInfo>,
    unit: f64,
    later: Vec<String>,
}

fn to_num(v: &Val) -> Result<Val, String> {
    match v {
        Val::Null => Ok(Val::Null),
        Val::Num(x) => Ok(Val::Num(*x)),
        Val::Bool(b) => Ok(Val::Num(if *b { 1.0 } else { 0.0 })),
        Val::Text(s) => {
            let t = s.trim_matches(is_ws_space);
            if t.is_empty() {
                return Ok(Val::Null);
            }
            let ok = numeric_string(t);
            if !ok {
                return Err("value".to_string());
            }
            t.parse::<f64>().map(Val::Num).map_err(|_| "value".to_string())
        }
    }
}

/// /^[+-]?(\d+(\.\d*)?|\.\d+)(e[+-]?\d+)?$/i
fn numeric_string(t: &str) -> bool {
    let b = t.as_bytes();
    let mut i = 0usize;
    if matches!(b.get(i), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    let mut digits = 0usize;
    while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
        i += 1;
        digits += 1;
    }
    if digits > 0 {
        if b.get(i) == Some(&b'.') {
            i += 1;
            while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
            }
        }
    } else if b.get(i) == Some(&b'.') {
        i += 1;
        let s = i;
        while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
        }
        if i == s {
            return false;
        }
    } else {
        return false;
    }
    if matches!(b.get(i), Some(b'e') | Some(b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+') | Some(b'-')) {
            i += 1;
        }
        let s = i;
        while b.get(i).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
        }
        if i == s {
            return false;
        }
    }
    i == b.len()
}

fn finite(x: f64) -> Result<Val, String> {
    if !x.is_finite() {
        return Err("error".to_string());
    }
    Ok(Val::Num(x))
}

fn as_num(c: &Comp) -> Option<Comp> {
    match &c.ty {
        Ty::Num { .. } => Some(c.clone()),
        Ty::Any | Ty::Bool => {
            let run = c.run.clone();
            Some(Comp {
                ty: num_ty(0),
                run: Rc::new(move |r| {
                    let v = run(r)?;
                    to_num(&v)
                }),
            })
        }
        Ty::Text => None,
    }
}

fn scaled(c: &Comp, p: i32, unit: f64) -> Comp {
    let k = unit.powi(p);
    let run = c.run.clone();
    let lit = matches!(c.ty, Ty::Num { lit: true, .. });
    Comp {
        ty: Ty::Num { p, count: false, lit },
        run: Rc::new(move |r| match run(r)? {
            Val::Null => Ok(Val::Null),
            Val::Num(x) => Ok(Val::Num(x * k)),
            other => Ok(other),
        }),
    }
}

fn dim_word(t: &Ty) -> &'static str {
    match t {
        Ty::Num { p, count, .. } => {
            if *count {
                "count"
            } else {
                DIM.get(usize::try_from(*p).unwrap_or(99)).copied().unwrap_or("power")
            }
        }
        Ty::Text => "words",
        Ty::Bool => "answer",
        Ty::Any => "number",
    }
}

fn both(a: &Ty, b: &Ty) -> Ty {
    let (ap, al, ac) = match a {
        Ty::Num { p, lit, count } => (*p, *lit, *count),
        _ => (0, false, false),
    };
    let (bp, bl, bc) = match b {
        Ty::Num { p, lit, count } => (*p, *lit, *count),
        _ => (0, false, false),
    };
    let _ = bp;
    Ty::Num { p: ap, count: (ac || al) && (bc || bl) && (ac || bc), lit: al && bl }
}

fn units_err(verb: &str, a: &Ty, b: &Ty) -> FErr {
    FErr::Wrong(json!({ "code": "units", "verb": verb, "a": dim_word(a), "b": dim_word(b) }))
}

fn lift_fn(list: Vec<Comp>, f: impl Fn(&[Val]) -> Result<Val, String> + 'static) -> Run {
    Rc::new(move |r| {
        let mut v: Vec<Val> = Vec::with_capacity(list.len());
        for c in &list {
            let x = (c.run)(r)?;
            if matches!(x, Val::Null) {
                return Ok(Val::Null);
            }
            v.push(x);
        }
        f(&v)
    })
}

fn num_at(v: &[Val], i: usize) -> f64 {
    match v.get(i) {
        Some(Val::Num(x)) => *x,
        _ => 0.0,
    }
}

fn const_run(v: Val) -> Run {
    Rc::new(move |_r| Ok(v.clone()))
}

fn cmp_num(kind: u8, x: f64, y: f64) -> bool {
    match kind {
        0 => x == y,
        1 => x != y,
        2 => x < y,
        3 => x <= y,
        4 => x > y,
        _ => x >= y,
    }
}

fn cmp_str(kind: u8, x: &str, y: &str) -> bool {
    match kind {
        0 => x == y,
        1 => x != y,
        2 => x < y,
        3 => x <= y,
        4 => x > y,
        _ => x >= y,
    }
}

fn even(a: &Comp, b: &Comp, verb: &str, unit: f64) -> Result<(Comp, Comp), FErr> {
    let (Some(x), Some(y)) = (as_num(a), as_num(b)) else {
        return Err(FErr::Wrong(json!({ "code": "words" })));
    };
    let (xp, xl) = match &x.ty {
        Ty::Num { p, lit, .. } => (*p, *lit),
        _ => (0, false),
    };
    let (yp, yl) = match &y.ty {
        Ty::Num { p, lit, .. } => (*p, *lit),
        _ => (0, false),
    };
    if xp == yp {
        return Ok((x, y));
    }
    if xl && xp == 0 {
        return Ok((scaled(&x, yp, unit), y));
    }
    if yl && yp == 0 {
        return Ok((x, scaled(&y, xp, unit)));
    }
    Err(units_err(verb, &x.ty, &y.ty))
}

fn compile(node: &Ast, env: &Env) -> Result<Comp, FErr> {
    match node {
        Ast::Num(v) => Ok(Comp { ty: Ty::Num { p: 0, count: false, lit: true }, run: const_run(Val::Num(*v)) }),
        Ast::Str(s) => Ok(Comp { ty: Ty::Text, run: const_run(Val::Text(s.clone())) }),
        Ast::Bool(b) => Ok(Comp { ty: Ty::Bool, run: const_run(Val::Bool(*b)) }),
        Ast::Field(name) => {
            if let Some(n) = lookup(&env.names, name) {
                if n.bad.is_some() {
                    return Err(FErr::Wrong(json!({ "code": "badref", "name": name })));
                }
                let ty = match &n.ty {
                    Ty::Num { p, count, .. } => Ty::Num { p: *p, count: *count, lit: false },
                    other => other.clone(),
                };
                let col = n.clone();
                let run: Run = Rc::new(move |r| col.get(r));
                return Ok(Comp { ty, run });
            }
            if env.later.iter().any(|x| x.to_lowercase() == name.to_lowercase()) {
                return Err(FErr::Wrong(json!({ "code": "loop", "name": name })));
            }
            if let Some((_, v)) = LENGTH_NAMES.iter().find(|(k, _)| *k == name) {
                return Ok(Comp { ty: num_ty(1), run: const_run(Val::Num(*v)) });
            }
            Err(FErr::Wrong(json!({ "code": "unknown", "name": name })))
        }
        Ast::Neg(e) => {
            let a = compile(e, env)?;
            let Some(a) = as_num(&a) else {
                return Err(FErr::Wrong(json!({ "code": "words" })));
            };
            let ty = match &a.ty {
                Ty::Num { p, lit, .. } => Ty::Num { p: *p, count: false, lit: *lit },
                other => other.clone(),
            };
            let run = lift_fn(vec![a], |v| Ok(Val::Num(-num_at(v, 0))));
            Ok(Comp { ty, run })
        }
        Ast::Bin { op, l, r } => {
            let a = compile(l, env)?;
            let b = compile(r, env)?;
            binary(op, a, b, env)
        }
        Ast::Fn { f, args } => {
            let mut a: Vec<Comp> = Vec::new();
            for x in args {
                a.push(compile(x, env)?);
            }
            func(f, a, env)
        }
    }
}

fn binary(op: &str, a: Comp, b: Comp, env: &Env) -> Result<Comp, FErr> {
    if op == "+" || op == "-" {
        let (x, y) = even(&a, &b, if op == "+" { "add" } else { "subtract" }, env.unit)?;
        let ty = both(&x.ty, &y.ty);
        let plus = op == "+";
        let run = lift_fn(vec![x, y], move |v| {
            let (p, q) = (num_at(v, 0), num_at(v, 1));
            finite(if plus { p + q } else { p - q })
        });
        return Ok(Comp { ty, run });
    }
    if op == "*" || op == "/" || op == "^" {
        let (Some(x), Some(y)) = (as_num(&a), as_num(&b)) else {
            return Err(FErr::Wrong(json!({ "code": "words" })));
        };
        let (xp, xl) = match &x.ty {
            Ty::Num { p, lit, .. } => (*p, *lit),
            _ => (0, false),
        };
        let (yp, yl) = match &y.ty {
            Ty::Num { p, lit, .. } => (*p, *lit),
            _ => (0, false),
        };
        let lit = xl && yl;
        if op == "*" {
            let run = lift_fn(vec![x, y], |v| finite(num_at(v, 0) * num_at(v, 1)));
            return Ok(Comp { ty: Ty::Num { p: xp + yp, count: false, lit }, run });
        }
        if op == "/" {
            let run = lift_fn(vec![x, y], |v| {
                let q = num_at(v, 1);
                if q == 0.0 {
                    return Err("zero".to_string());
                }
                finite(num_at(v, 0) / q)
            });
            return Ok(Comp { ty: Ty::Num { p: xp - yp, count: false, lit }, run });
        }
        // '^'
        if yp != 0 {
            return Err(FErr::Wrong(json!({ "code": "exponent" })));
        }
        if xp == 0 {
            let run = lift_fn(vec![x, y], |v| finite(num_at(v, 0).powf(num_at(v, 1))));
            return Ok(Comp { ty: Ty::Num { p: 0, count: false, lit }, run });
        }
        if !yl {
            return Err(FErr::Wrong(json!({ "code": "exponent" })));
        }
        let e = match (y.run)(0) {
            Ok(Val::Num(v)) => v,
            Ok(_) => f64::NAN,
            Err(c) => return Err(FErr::Cell(c)),
        };
        if !e.is_finite() || e.fract() != 0.0 || e.abs() > 9.0 {
            return Err(FErr::Wrong(json!({ "code": "exponent" })));
        }
        let ei = e as i32;
        let run = lift_fn(vec![x], move |v| finite(num_at(v, 0).powi(ei)));
        return Ok(Comp { ty: Ty::Num { p: xp * ei, count: false, lit }, run });
    }
    let kind: u8 = match op {
        "=" => 0,
        "<>" => 1,
        "<" => 2,
        "<=" => 3,
        ">" => 4,
        ">=" => 5,
        _ => return Err(FErr::Wrong(json!({ "code": "unsupported", "name": op }))),
    };
    let wordy = |c: &Comp| matches!(c.ty, Ty::Text);
    if wordy(&a) || wordy(&b) {
        if matches!(a.ty, Ty::Num { .. }) || matches!(b.ty, Ty::Num { .. }) {
            return Err(units_err("compare", &a.ty, &b.ty));
        }
        let run = lift_fn(vec![a, b], move |v| Ok(Val::Bool(cmp_str(kind, &val_js(&v[0]).to_lowercase(), &val_js(&v[1]).to_lowercase()))));
        return Ok(Comp { ty: Ty::Bool, run });
    }
    if !matches!(a.ty, Ty::Num { .. }) && !matches!(b.ty, Ty::Num { .. }) {
        let run = lift_fn(vec![a, b], move |v| {
            let (p, q) = (&v[0], &v[1]);
            if let (Ok(Val::Num(x)), Ok(Val::Num(y))) = (to_num(p), to_num(q)) {
                return Ok(Val::Bool(cmp_num(kind, x, y)));
            }
            Ok(Val::Bool(cmp_str(kind, &val_js(p).to_lowercase(), &val_js(q).to_lowercase())))
        });
        return Ok(Comp { ty: Ty::Bool, run });
    }
    let (x, y) = even(&a, &b, "compare", env.unit)?;
    let run = lift_fn(vec![x, y], move |v| Ok(Val::Bool(cmp_num(kind, to_precision(num_at(v, 0), 12), to_precision(num_at(v, 1), 12)))));
    Ok(Comp { ty: Ty::Bool, run })
}

fn func(f: &str, args: Vec<Comp>, env: &Env) -> Result<Comp, FErr> {
    let want = |ok: bool| -> Result<(), FErr> { if ok { Ok(()) } else { Err(FErr::Wrong(json!({ "code": "args", "name": f }))) } };
    if f == "abs" {
        want(args.len() == 1)?;
        let Some(a) = as_num(&args[0]) else {
            return Err(FErr::Wrong(json!({ "code": "words" })));
        };
        let ty = match &a.ty {
            Ty::Num { p, lit, .. } => Ty::Num { p: *p, count: false, lit: *lit },
            other => other.clone(),
        };
        let run = lift_fn(vec![a], |v| finite(num_at(v, 0).abs()));
        return Ok(Comp { ty, run });
    }
    if f == "round" {
        want(args.len() == 1 || args.len() == 2)?;
        let Some(a) = as_num(&args[0]) else {
            return Err(FErr::Wrong(json!({ "code": "words" })));
        };
        let d = if args.len() > 1 {
            match as_num(&args[1]) {
                Some(d) => d,
                None => return Err(FErr::Wrong(json!({ "code": "words" }))),
            }
        } else {
            Comp { ty: Ty::Num { p: 0, count: false, lit: true }, run: const_run(Val::Num(0.0)) }
        };
        if matches!(&d.ty, Ty::Num { p, .. } if *p != 0) {
            return Err(FErr::Wrong(json!({ "code": "args", "name": f })));
        }
        let (ap, al) = match &a.ty {
            Ty::Num { p, lit, .. } => (*p, *lit),
            _ => (0, false),
        };
        let ty = Ty::Num { p: ap, count: false, lit: al && false };
        let u = env.unit.powi(ap);
        let run = lift_fn(vec![a, d], move |v| {
            let x = num_at(v, 0);
            let y = num_at(v, 1);
            let k = 10f64.powf(crate::js::round(y).clamp(0.0, 10.0));
            finite(crate::js::round(to_precision(x / u * k, 15)) / k * u)
        });
        return Ok(Comp { ty, run });
    }
    if f == "min" || f == "max" {
        want(!args.is_empty())?;
        let Some(first) = as_num(&args[0]) else {
            return Err(FErr::Wrong(json!({ "code": "words" })));
        };
        let mut list: Vec<Comp> = vec![first];
        for next in args.iter().skip(1) {
            let lead = list.iter().position(|c| !matches!(c.ty, Ty::Num { lit: true, .. })).unwrap_or(0);
            let (x, y) = even(&list[lead], next, "pick", env.unit)?;
            let lp = match &list[lead].ty {
                Ty::Num { p, .. } => *p,
                _ => 0,
            };
            let xp = match &x.ty {
                Ty::Num { p, .. } => *p,
                _ => 0,
            };
            if xp != lp {
                list = list.iter().map(|c| scaled(c, xp, env.unit)).collect();
            }
            list.push(y);
        }
        let mut ty = match &list[0].ty {
            t => t.clone(),
        };
        for c in list.iter().skip(1) {
            ty = both(&ty, &c.ty);
        }
        let is_min = f == "min";
        let run = lift_fn(list, move |v| {
            let mut m = num_at(v, 0);
            for i in 1..v.len() {
                let x = num_at(v, i);
                m = if is_min { m.min(x) } else { m.max(x) };
            }
            Ok(Val::Num(m))
        });
        return Ok(Comp { ty, run });
    }
    if f == "if" {
        want(args.len() == 3)?;
        let mut it = args.into_iter();
        let (Some(test), Some(a), Some(b)) = (it.next(), it.next(), it.next()) else {
            return Err(FErr::Wrong(json!({ "code": "args", "name": f })));
        };
        if matches!(test.ty, Ty::Text) || matches!(test.ty, Ty::Num { p, .. } if p != 0) {
            return Err(FErr::Wrong(json!({ "code": "iftest" })));
        }
        let tv = test.run.clone();
        let truth = move |r: usize| -> Result<Option<bool>, String> {
            let v = tv(r)?;
            if matches!(v, Val::Null) {
                return Ok(None);
            }
            if let Val::Bool(b) = v {
                return Ok(Some(b));
            }
            match to_num(&v)? {
                Val::Num(x) => Ok(Some(x != 0.0)),
                _ => Ok(Some(false)),
            }
        };
        let choose = |x: Comp, y: Comp| -> Run {
            Rc::new(move |r| match truth(r)? {
                None => Ok(Val::Null),
                Some(true) => (x.run)(r),
                Some(false) => (y.run)(r),
            })
        };
        let words = |c: &Comp| matches!(c.ty, Ty::Text | Ty::Any);
        if matches!(a.ty, Ty::Num { .. }) || matches!(b.ty, Ty::Num { .. }) {
            if matches!(a.ty, Ty::Text) || matches!(b.ty, Ty::Text) {
                return Err(FErr::Wrong(json!({ "code": "ifmix", "a": dim_word(&a.ty), "b": dim_word(&b.ty) })));
            }
            let (x, y) = even(&a, &b, "choose", env.unit)?;
            let ty = both(&x.ty, &y.ty);
            return Ok(Comp { ty, run: choose(x, y) });
        }
        if matches!(a.ty, Ty::Bool) && matches!(b.ty, Ty::Bool) {
            return Ok(Comp { ty: Ty::Bool, run: choose(a, b) });
        }
        if words(&a) && words(&b) {
            return Ok(Comp { ty: Ty::Text, run: choose(a, b) });
        }
        return Err(FErr::Wrong(json!({ "code": "ifmix", "a": dim_word(&a.ty), "b": dim_word(&b.ty) })));
    }
    Err(FErr::Wrong(json!({ "code": "unsupported", "name": f })))
}

/// `read(expr)`: the AST or the error { code, at } ("unsupported" for a function the language does not have).
fn read(expr: &str) -> Result<Ast, Value> {
    if expr.trim_matches(is_ws_space).is_empty() {
        return Err(json!({ "code": "empty" }));
    }
    if jv::len16(expr) > FORMULA_LIMITS_EXPR {
        return Err(json!({ "code": "long" }));
    }
    match parse_expr(expr) {
        Ok(ast) => Ok(ast),
        Err(msg) => {
            let (word, at) = split_at_pos(&msg);
            let code = if word == "function" { "unsupported" } else { "syntax" };
            Err(json!({ "code": code, "at": at }))
        }
    }
}

/// `/^([a-z-]+).*? at (\d+)$/` on a parser message → (the first word, position + 1).
fn split_at_pos(msg: &str) -> (String, usize) {
    let Some(at) = msg.rfind(" at ") else {
        return (String::new(), 1);
    };
    let tail = msg.get(at.saturating_add(4)..).unwrap_or("");
    let n: f64 = tail.trim().parse().unwrap_or(0.0);
    let word: String = msg.chars().take_while(|c| c.is_ascii_lowercase() || *c == '-').collect();
    (word, if n.is_finite() && n >= 0.0 { (n as usize).saturating_add(1) } else { 1 })
}

struct Built {
    c: Comp,
    kind: String,
}

fn build(table: &Value, formula: &Value, later: &[String]) -> Result<Built, FErr> {
    let expr = match formula.get("expr") {
        None | Some(Value::Null) => String::new(),
        Some(v) => jv::to_string(Some(v)),
    };
    let tree = read(&expr).map_err(FErr::Wrong)?;
    let names = column_names(table);
    let unit =
        formula.get("unit").and_then(Value::as_str).and_then(|u| UNIT_MM.iter().find(|(k, _)| *k == u).map(|(_, v)| *v)).unwrap_or(1000.0);
    let mut lt: Vec<String> = later.to_vec();
    for k in ["label", "id"] {
        let s = match formula.get(k) {
            None | Some(Value::Null) => String::new(),
            Some(v) => jv::to_string(Some(v)),
        };
        if !s.is_empty() {
            lt.push(s);
        }
    }
    let env = Env { names, unit, later: lt };
    let c = compile(&tree, &env)?;
    let mut kind = "text".to_string();
    if let Ty::Num { p, count, .. } = &c.ty {
        if *p < 0 || *p > 3 {
            return Err(FErr::Wrong(json!({ "code": "power" })));
        }
        kind = if *p == 0 {
            if *count { "count".to_string() } else { "number".to_string() }
        } else {
            DIM.get(usize::try_from(*p).unwrap_or(0)).copied().unwrap_or("number").to_string()
        };
    }
    Ok(Built { c, kind })
}

/// `cleanFormulas(raw)`: untrusted formulas cleaned (a bad one dropped with an error); a formula that goes round
/// through the others' labels is refused.
pub fn clean_formulas(raw: &Value) -> Value {
    let list: Vec<Value> = raw.as_array().cloned().unwrap_or_default();
    let mut formulas: Vec<Value> = Vec::new();
    let mut errors: Vec<Value> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    let mut trees: Vec<Ast> = Vec::new();
    for f in &list {
        let fo = if f.is_object() { Some(f) } else { None };
        let label = tidy(fo.and_then(|o| o.get("label")), FORMULA_LIMITS_LABEL);
        let expr = tidy(fo.and_then(|o| o.get("expr")), FORMULA_LIMITS_EXPR.saturating_add(1));
        if fo.is_none() || !plain(f) || label.is_empty() {
            errors.push(json!({ "label": label, "code": "nolabel" }));
            continue;
        }
        if formulas.len() >= MAX_FORMULAS {
            errors.push(json!({ "label": label, "code": "many" }));
            continue;
        }
        if labels.iter().any(|l| *l == label.to_lowercase()) {
            errors.push(json!({ "label": label, "code": "twice" }));
            continue;
        }
        let tree = match read(&expr) {
            Ok(t) => t,
            Err(e) => {
                let mut m = Map::new();
                m.insert("label".into(), Value::from(label.clone()));
                if let Some(eo) = e.as_object() {
                    for (k, v) in eo {
                        m.insert(k.clone(), v.clone());
                    }
                }
                errors.push(Value::Object(m));
                continue;
            }
        };
        let id0 = f.get("id").map(|v| jv::to_string(Some(v))).unwrap_or_default();
        let base = if id_ok(&id0) { id0 } else { slug(&label) };
        let mut id = base.clone();
        let mut k = 2usize;
        while ids.contains(&id) {
            id = format!("{}-{}", crate::js::slice16(&base, 36), k);
            k = k.saturating_add(1);
        }
        ids.push(id.clone());
        labels.push(label.to_lowercase());
        let mut m = Map::new();
        m.insert("id".into(), Value::from(id.clone()));
        m.insert("label".into(), Value::from(label.clone()));
        m.insert("expr".into(), Value::from(expr));
        if let Some(unit) = f.get("unit").and_then(Value::as_str) {
            if UNIT_MM.iter().any(|(k, _)| *k == unit) {
                m.insert("unit".into(), Value::from(unit.to_string()));
            }
        }
        if let Some(d) = f.get("decimals").and_then(Value::as_f64) {
            if d.fract() == 0.0 && (0.0..=6.0).contains(&d) {
                m.insert("decimals".into(), Value::from(d));
            }
        }
        formulas.push(Value::Object(m));
        trees.push(tree);
    }
    // a formula naming itself is only told apart against a table: cleanFormulas keeps it (checkFormula says)
    let at: Vec<(String, usize)> =
        formulas.iter().enumerate().filter_map(|(i, f)| f.get("label").and_then(Value::as_str).map(|l| (l.to_string(), i))).collect();
    let mut next: Vec<Vec<usize>> = Vec::new();
    for (i, t) in trees.iter().enumerate() {
        let mut refs: Vec<String> = Vec::new();
        refs_of(t, &mut refs);
        let mut ns: Vec<usize> = Vec::new();
        for r in refs {
            if let Some((_, j)) = at.iter().find(|(l, _)| *l == r) {
                if *j != i && !ns.contains(j) {
                    ns.push(*j);
                }
            }
        }
        next.push(ns);
    }
    let reaches = |from: usize, to: usize| -> bool {
        fn go(next: &[Vec<usize>], from: usize, to: usize, seen: &mut Vec<usize>, depth: u32) -> bool {
            if depth > 64 {
                return false;
            }
            let Some(ns) = next.get(from) else { return false };
            for j in ns {
                if *j == to
                    || (!seen.contains(j) && {
                        seen.push(*j);
                        go(next, *j, to, seen, depth.saturating_add(1))
                    })
                {
                    return true;
                }
            }
            false
        }
        let mut seen: Vec<usize> = Vec::new();
        go(&next, from, to, &mut seen, 0)
    };
    let loops: Vec<bool> = (0..formulas.len()).map(|i| reaches(i, i)).collect();
    for (i, f) in formulas.iter().enumerate() {
        if loops.get(i).copied().unwrap_or(false) {
            let label = f.get("label").and_then(Value::as_str).unwrap_or("");
            errors.push(json!({ "label": label, "code": "loop", "name": label }));
        }
    }
    let kept: Vec<Value> =
        formulas.into_iter().enumerate().filter(|(i, _)| !loops.get(*i).copied().unwrap_or(false)).map(|(_, f)| f).collect();
    json!({ "formulas": kept, "errors": errors })
}

fn id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    let Some(&first) = b.first() else { return false };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    b.len() <= 40 && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

fn refs_of(n: &Ast, out: &mut Vec<String>) {
    match n {
        Ast::Field(name) => out.push(name.clone()),
        Ast::Neg(e) => refs_of(e, out),
        Ast::Bin { l, r, .. } => {
            refs_of(l, out);
            refs_of(r, out);
        }
        Ast::Fn { args, .. } => {
            for a in args {
                refs_of(a, out);
            }
        }
        _ => {}
    }
}

/// `namesOf(table)`: the names a formula can use.
pub fn names_of(table: &Value) -> Vec<String> {
    column_names(table)
        .iter()
        .map(|n| {
            if let Some(f) = &n.formula {
                f.clone()
            } else if let Some(p) = &n.prop {
                n.names.iter().find(|x| *x == p).cloned().unwrap_or_else(|| n.id.clone())
            } else {
                n.id.clone()
            }
        })
        .collect()
}

/// `checkFormula(table, formula)` → { kind } | { error }.
pub fn check_formula(table: &Value, formula: &Value) -> Value {
    match build(table, formula, &[]) {
        Ok(b) => json!({ "kind": b.kind }),
        Err(FErr::Wrong(e)) => json!({ "error": e }),
        Err(FErr::Cell(c)) => json!({ "error": { "code": c } }),
    }
}

fn plain_number(v: f64, d: Option<usize>) -> String {
    match d {
        None => jv::num_str(to_precision(v, 12)),
        Some(d) => js_to_fixed(v, d),
    }
}

fn pad_to(mut a: Vec<Value>, n: usize, fill: Value) -> Vec<Value> {
    if a.len() >= n {
        a.truncate(n);
        return a;
    }
    while a.len() < n {
        a.push(fill.clone());
    }
    a
}

fn w_get(w: &Map<String, Value>, k: &str) -> String {
    match w.get(k) {
        None | Some(Value::Null) => String::new(),
        Some(v) => jv::to_string(Some(v)),
    }
}

/// `withFormulas(table, formulas, { fmt, words })`: a column per formula added (its kind from the result), the numbers
/// in `vals` and the sum in `total` / `totalVals`; a formula that fails gets its word in every cell and an error entry.
pub fn with_formulas(
    table: &Value,
    formulas: &Value,
    fmt: &dyn Fn(&str, f64) -> Option<String>,
    words: Option<&Value>,
) -> Result<Value, String> {
    let list: Vec<Value> = formulas.as_array().map(|a| a.iter().take(MAX_FORMULAS).cloned().collect()).unwrap_or_default();
    if list.is_empty() {
        return Ok(json!({ "table": table.clone(), "errors": [] }));
    }
    let mut w = Map::new();
    w.insert("units".into(), Value::from("units?"));
    w.insert("zero".into(), Value::from("÷0"));
    w.insert("value".into(), Value::from("not a number"));
    w.insert("error".into(), Value::from("error"));
    w.insert("yes".into(), Value::from("Yes"));
    w.insert("no".into(), Value::from("No"));
    if let Some(wo) = words.and_then(Value::as_object) {
        for (k, v) in wo {
            w.insert(k.clone(), v.clone());
        }
    }
    let mut errors: Vec<Value> = Vec::new();
    let mut used: Vec<String> = table
        .get("cols")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|c| c.get("id").and_then(Value::as_str).unwrap_or("").to_string()).collect())
        .unwrap_or_default();
    let head0: Vec<Value> = table.get("head").and_then(Value::as_array).cloned().unwrap_or_default();
    let rows_in: Vec<Value> = table.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    let vals_in: Vec<Value> = table.get("vals").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut head = head0.clone();
    let mut cols: Vec<Value> = table.get("cols").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut rows: Vec<Value> = rows_in.iter().map(|r| Value::Array(r.as_array().cloned().unwrap_or_default())).collect();
    let mut vals: Vec<Value> = (0..rows_in.len())
        .map(|i| {
            let row = head0
                .iter()
                .enumerate()
                .map(|(j, _)| vals_in.get(i).and_then(|v| v.get(j)).cloned().unwrap_or(Value::Null))
                .collect::<Vec<_>>();
            Value::Array(row)
        })
        .collect();
    let cell_ids0: Option<Vec<Value>> = match table.get("cellIds") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => None,
        Some(Value::Array(a)) => Some(a.clone()),
        Some(_) => Some(Vec::new()),
    };
    let mut cell_ids: Option<Vec<Value>> = cell_ids0;
    let truthy_arr = |v: Option<&Value>| -> Option<Vec<Value>> {
        match v {
            None | Some(Value::Null) | Some(Value::Bool(false)) => None,
            Some(Value::Array(a)) => Some(a.clone()),
            Some(_) => Some(Vec::new()),
        }
    };
    let mut total: Option<Vec<Value>> = truthy_arr(table.get("total"));
    let mut total_vals: Option<Vec<Value>> = truthy_arr(table.get("totalVals"));
    for (at, f) in list.iter().enumerate() {
        let label = match f.get("label") {
            None | Some(Value::Null) => String::new(),
            Some(v) => jv::to_string(Some(v)),
        };
        let id0 = match f.get("id") {
            Some(v) if jv::truthy(Some(v)) => jv::to_string(Some(v)),
            _ => slug(&label),
        };
        let mut id = format!("fx-{id0}");
        while used.contains(&id) {
            id.push_str("-x");
        }
        used.push(id.clone());
        let later: Vec<String> = list
            .iter()
            .skip(at.saturating_add(1))
            .flat_map(|x| {
                let l = match x.get("label") {
                    None | Some(Value::Null) => String::new(),
                    Some(v) => jv::to_string(Some(v)),
                };
                let i = match x.get("id") {
                    None | Some(Value::Null) => String::new(),
                    Some(v) if jv::truthy(Some(v)) => jv::to_string(Some(v)),
                    _ => String::new(),
                };
                [l, i]
            })
            .filter(|s| !s.is_empty())
            .collect();
        // the table as it stands (with the earlier formula columns)
        let t_now = build_table_view(table, &head, &cols, &rows, &vals, cell_ids.as_ref(), total.as_ref(), total_vals.as_ref());
        let mut bad: Option<Value> = None;
        let mut made: Option<Built> = None;
        match build(&t_now, f, &later) {
            Ok(b) => made = Some(b),
            Err(FErr::Wrong(e)) => {
                let mut m = Map::new();
                if let Some(s) = f.get("id").filter(|v| !v.is_null() && jv::truthy(Some(v))) {
                    m.insert("id".into(), s.clone());
                }
                m.insert("label".into(), Value::from(label.clone()));
                m.insert("error".into(), e.clone());
                errors.push(Value::Object(m));
                bad = Some(e);
            }
            Err(FErr::Cell(c)) => return Err(c),
        }
        let bad_word = bad.as_ref().map(|e| match e.get("code").and_then(Value::as_str) {
            Some("units") | Some("power") | Some("ifmix") => "units",
            _ => "error",
        });
        let kind: String = if bad.is_some() { "text".to_string() } else { made.as_ref().map(|b| b.kind.clone()).unwrap_or_default() };
        let sums = matches!(kind.as_str(), "length" | "area" | "volume" | "count");
        let f_dec: Option<usize> =
            f.get("decimals").and_then(Value::as_f64).filter(|d| d.fract() == 0.0 && (0.0..=6.0).contains(d)).map(|d| d as usize);
        let mut cells: Vec<Value> = Vec::new();
        let mut nvals: Vec<Value> = Vec::new();
        for r in 0..rows.len() {
            let mut text = String::new();
            let mut n = Value::Null;
            if let Some(bw) = bad_word {
                text = w_get(&w, bw);
            } else if let Some(b) = &made {
                match (b.c.run)(r) {
                    Ok(Val::Null) => {}
                    Ok(Val::Num(v)) => {
                        if matches!(b.c.ty, Ty::Num { .. }) {
                            if v.is_finite() {
                                n = Value::from(v);
                                text = if kind != "number" && fmt(&kind, v).is_some() {
                                    fmt(&kind, v).unwrap_or_default()
                                } else {
                                    plain_number(v, if kind == "number" { f_dec } else { None })
                                };
                            } else {
                                text = w_get(&w, "error");
                            }
                        } else {
                            text = jv::num_str(v);
                        }
                    }
                    Ok(Val::Bool(bv)) => {
                        n = if matches!(b.c.ty, Ty::Bool) { Value::from(if bv { 1.0 } else { 0.0 }) } else { Value::Null };
                        text = if bv { w_get(&w, "yes") } else { w_get(&w, "no") };
                    }
                    Ok(Val::Text(s)) => text = s,
                    Err(code) => {
                        let s = w_get(&w, &code);
                        text = if s.is_empty() { w_get(&w, "error") } else { s };
                    }
                }
            }
            cells.push(Value::from(text));
            nvals.push(n);
        }
        let j = head.len();
        let mut col = Map::new();
        col.insert("id".into(), Value::from(id.clone()));
        col.insert("kind".into(), Value::from(kind.clone()));
        col.insert("formula".into(), Value::from(label.clone()));
        match (&bad_word, &made) {
            (Some(bw), _) => {
                col.insert("bad".into(), Value::from(*bw));
            }
            (None, Some(b)) => {
                col.insert("type".into(), ty_json(&b.c.ty));
            }
            _ => {}
        }
        head.push(Value::from(label.clone()));
        cols.push(Value::Object(col));
        for i in 0..rows.len() {
            let row: Vec<Value> = rows.get(i).and_then(Value::as_array).cloned().unwrap_or_default();
            let mut row = pad_to(row, j, Value::from(""));
            row.push(cells.get(i).cloned().unwrap_or(Value::Null));
            rows[i] = Value::Array(row);
            let vr: Vec<Value> = vals.get(i).and_then(Value::as_array).cloned().unwrap_or_default();
            let mut vr = pad_to(vr, j, Value::Null);
            vr.push(nvals.get(i).cloned().unwrap_or(Value::Null));
            vals[i] = Value::Array(vr);
        }
        if let Some(cids) = cell_ids.as_mut() {
            for c in cids.iter_mut() {
                match c {
                    Value::Null | Value::Bool(false) => {}
                    Value::Array(a) => a.push(Value::Null),
                    _ => {}
                }
            }
        }
        if let Some(tot) = total.as_mut() {
            let has = sums && nvals.iter().any(|v| !v.is_null());
            let sum: Option<f64> = if has { Some(nvals.iter().filter_map(|v| v.as_f64()).fold(0.0, |a, b| a + b)) } else { None };
            let cell = match sum {
                Some(s) => match fmt(&kind, s) {
                    Some(t) => Value::from(t),
                    None => Value::from(plain_number(s, None)),
                },
                None => Value::from(""),
            };
            let mut tot2 = pad_to(tot.clone(), j, Value::from(""));
            tot2.push(cell);
            *tot = tot2;
            let tv = total_vals.clone().unwrap_or_default();
            let mut tv2 = pad_to(tv, j, Value::Null);
            tv2.push(sum.map_or(Value::Null, Value::from));
            total_vals = Some(tv2);
        }
    }
    let t_now = build_table_view(table, &head, &cols, &rows, &vals, cell_ids.as_ref(), total.as_ref(), total_vals.as_ref());
    Ok(json!({ "table": t_now, "errors": errors }))
}

/// The table as a JSON value with the given arrays (the original's other keys kept, in their order; cellIds appended).
fn build_table_view(
    table: &Value,
    head: &[Value],
    cols: &[Value],
    rows: &[Value],
    vals: &[Value],
    cell_ids: Option<&Vec<Value>>,
    total: Option<&Vec<Value>>,
    total_vals: Option<&Vec<Value>>,
) -> Value {
    let mut m = table.as_object().cloned().unwrap_or_default();
    m.insert("head".into(), Value::Array(head.to_vec()));
    m.insert("cols".into(), Value::Array(cols.to_vec()));
    m.insert("rows".into(), Value::Array(rows.to_vec()));
    m.insert("vals".into(), Value::Array(vals.to_vec()));
    m.insert("cellIds".into(), cell_ids.map_or(Value::Null, |a| Value::Array(a.clone())));
    m.insert("total".into(), total.map_or(Value::Null, |a| Value::Array(a.clone())));
    m.insert("totalVals".into(), total_vals.map_or(Value::Null, |a| Value::Array(a.clone())));
    Value::Object(m)
}

fn say(word: &str) -> Option<&'static str> {
    match word {
        "number" => Some("a plain number"),
        "count" => Some("a count"),
        "length" => Some("a length"),
        "area" => Some("an area"),
        "volume" => Some("a volume"),
        "words" => Some("words"),
        "answer" => Some("a yes or no"),
        "power" => Some("a higher power of length"),
        _ => None,
    }
}

fn verb_text(verb: &str) -> Option<&'static str> {
    match verb {
        "add" => Some("adds {a} to {b}"),
        "subtract" => Some("subtracts {b} from {a}"),
        "compare" => Some("compares {a} with {b}"),
        "pick" => Some("picks between {a} and {b}"),
        "choose" => Some("gives {a} one way and {b} the other"),
        _ => None,
    }
}

fn code_text(code: &str) -> Option<&'static str> {
    match code {
        "empty" => Some("there is no formula"),
        "long" => Some("the formula is too long"),
        "syntax" => Some("it cannot be read at character {at}"),
        "unknown" => Some("there is nothing called “{name}” here"),
        "loop" => Some("“{name}” would make a loop: a formula uses columns and the formulas above it"),
        "words" => Some("it does arithmetic with words"),
        "power" => Some("the result is not a number, length, area or volume"),
        "exponent" => Some("a length can only be raised to a whole number written in the formula"),
        "iftest" => Some("the test of if() has to be a yes or no"),
        "ifmix" => Some("if() gives {a} one way and {b} the other"),
        "args" => Some("{name}() has the wrong number or kind of values"),
        "unsupported" => Some("that function or sign cannot be used here"),
        "badref" => Some("“{name}” has an error of its own"),
        "nolabel" => Some("a formula column needs a name"),
        "many" => Some("at most 12 formula columns"),
        "twice" => Some("two formula columns have the same name"),
        _ => None,
    }
}

/// `describeError(error)`: English words for an error object (hosts translate by `error.code`).
pub fn describe_error(e: &Value) -> String {
    let code = e.get("code").and_then(Value::as_str).unwrap_or("");
    let text = if code == "units" {
        verb_text(e.get("verb").and_then(Value::as_str).unwrap_or("")).unwrap_or(code)
    } else {
        code_text(code).unwrap_or(code)
    };
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars.get(i) == Some(&'{') {
            let mut j = i.saturating_add(1);
            while j < chars.len() && chars.get(j).is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_') {
                j = j.saturating_add(1);
            }
            if chars.get(j) == Some(&'}') {
                let key: String = chars[i.saturating_add(1)..j].iter().collect();
                let v = e.get(&key);
                let word = v.map(|x| match x {
                    Value::Null => String::new(),
                    other => jv::to_string(Some(other)),
                });
                let subst = if key == "a" || key == "b" {
                    match word.as_deref() {
                        Some(w) => say(w).map(str::to_string).unwrap_or_else(|| w.to_string()),
                        None => String::new(),
                    }
                } else {
                    word.unwrap_or_default()
                };
                out.push_str(&subst);
                i = j.saturating_add(1);
                continue;
            }
        }
        out.push(chars.get(i).copied().unwrap_or(' '));
        i = i.saturating_add(1);
    }
    out
}
