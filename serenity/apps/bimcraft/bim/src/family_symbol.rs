//! family-symbol.js — a family's own 2D symbol (0.7 BIM-FAM-MORE step 2, session bim-07; the JavaScript 0.16.0
//! `app/family-symbol.js`). No DOM, no writer.
//!
//! The symbol is part of the recipe: `{ mode: 'symbol' | 'cut', parts: [...] }`. A part is
//! `{ id, kind: line | rect | circle | arc | poly | text, visible?, pen?, fill?, zmin?, zmax?, …fields }`:
//! line { x0, y0, x1, y1 } · rect { x0, y0, x1, y1 } · circle { cx, cy, r } · arc { cx, cy, r, a0, a1 } (degrees,
//! anticlockwise from +x) · poly { pts: [[x, y]…], closed } · text { x, y, h, rot?, text } (text may name parameters
//! as {Name}). Any part may carry detail: 'medium' | 'fine' and array { count, dx, dy }.
//!
//! Ported here: `readSymbol`, `symbolExprs`, `evalSymbol`, `symbolGeometry` / `ruleOf` / `symbolCurves`,
//! `FILL_KEYS`, `DETAIL_LEVELS`, `detailRank` and the limits. All expressions are strings over the family's number
//! parameters; evaluation reads `env` (numbers) and `texts` (words) and reports an error with its `where`.

use std::collections::HashMap;

use cc_cad::expr;
use serde_json::{Map, Value as J};

use crate::js;

/// `SYMBOL_KINDS`
pub const SYMBOL_KINDS: [&str; 6] = ["line", "rect", "circle", "arc", "poly", "text"];
/// `SYMBOL_FIELDS[kind]`
pub fn symbol_fields(kind: &str) -> &'static [&'static str] {
    match kind {
        "line" | "rect" => &["x0", "y0", "x1", "y1"],
        "circle" => &["cx", "cy", "r"],
        "arc" => &["cx", "cy", "r", "a0", "a1"],
        "text" => &["x", "y", "h"],
        _ => &[],
    }
}
/// `FILL_KEYS` (drafting.js's patterns, and none)
pub const FILL_KEYS: [&str; 7] = ["none", "solid", "diagonal", "cross", "concrete", "insulation", "earth"];
/// `DETAIL_LEVELS`
pub const DETAIL_LEVELS: [&str; 3] = ["coarse", "medium", "fine"];
/// `detailRank(d)`
pub fn detail_rank(d: &str) -> f64 {
    match DETAIL_LEVELS.iter().position(|x| *x == d) {
        Some(i) => i as f64,
        None => 0.0,
    }
}
/// `SYMBOL_LIMITS`
pub const SYMBOL_PARTS: usize = 200;
pub const SYMBOL_POINTS: usize = 400;
pub const SYMBOL_EXPR: usize = 300;
pub const SYMBOL_TEXT: usize = 120;
pub const SYMBOL_VALUE: f64 = 1e7;

fn id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 24
        && b.first().is_some_and(|c| c.is_ascii_lowercase())
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}

fn is_obj(v: Option<&J>) -> bool {
    matches!(v, Some(J::Object(_)))
}

fn get<'a>(v: &'a J, k: &str) -> Option<&'a J> {
    v.get(k)
}

/// `String(v ?? '')`
fn str_or_empty(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(x) => cc_cad::js::to_js_string(x),
    }
}

/// A `Number(x)` field: a finite number (in the value bound) or text the parser takes, trimmed.
fn expr_field(v: Option<&J>) -> Option<String> {
    match v {
        Some(J::Number(n)) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if x.is_finite() && x.abs() <= SYMBOL_VALUE { Some(js::num_str(x)) } else { None }
        }
        Some(J::String(s)) => {
            let t = js::trim(s);
            if t.is_empty() || js::len16(t) > SYMBOL_EXPR {
                None
            } else if expr::parses(t) {
                Some(t.to_string())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// One symbol part as read (fields are expressions or text).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SymPart {
    pub id: String,
    pub kind: String,
    /// the kind's fields in `SYMBOL_FIELDS` order (`[field, expression]`)
    pub nums: Vec<(String, String)>,
    pub pts: Option<Vec<[String; 2]>>,
    pub closed: bool,
    pub text: Option<String>,
    pub rot: Option<String>,
    pub visible: Option<String>,
    pub pen: Option<String>,
    pub zmin: Option<String>,
    pub zmax: Option<String>,
    pub detail: Option<String>,
    pub array: Option<SymArray>,
    pub fill: Option<String>,
}

/// `{ count, dx, dy }` of a part's array.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SymArray {
    pub count: String,
    pub dx: String,
    pub dy: String,
}

impl SymPart {
    /// A field's expression text, by name.
    pub fn field(&self, k: &str) -> Option<&str> {
        match k {
            "visible" => self.visible.as_deref(),
            "pen" => self.pen.as_deref(),
            "zmin" => self.zmin.as_deref(),
            "zmax" => self.zmax.as_deref(),
            "rot" => self.rot.as_deref(),
            _ => self.nums.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()),
        }
    }
    /// The part as the JS object (fields in the order `readSymbol` makes them).
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), J::String(self.id.clone()));
        m.insert("kind".into(), J::String(self.kind.clone()));
        for (k, v) in &self.nums {
            m.insert(k.clone(), J::String(v.clone()));
        }
        if let Some(pts) = &self.pts {
            m.insert(
                "pts".into(),
                J::Array(pts.iter().map(|p| J::Array(vec![J::String(p[0].clone()), J::String(p[1].clone())])).collect()),
            );
            m.insert("closed".into(), J::Bool(self.closed));
        }
        if let Some(t) = &self.text {
            m.insert("text".into(), J::String(t.clone()));
        }
        if let Some(r) = &self.rot {
            m.insert("rot".into(), J::String(r.clone()));
        }
        for (k, v) in [("visible", &self.visible), ("pen", &self.pen), ("zmin", &self.zmin), ("zmax", &self.zmax)] {
            if let Some(x) = v {
                m.insert(k.into(), J::String(x.clone()));
            }
        }
        if let Some(d) = &self.detail {
            m.insert("detail".into(), J::String(d.clone()));
        }
        if let Some(a) = &self.array {
            let mut am = Map::new();
            am.insert("count".into(), J::String(a.count.clone()));
            am.insert("dx".into(), J::String(a.dx.clone()));
            am.insert("dy".into(), J::String(a.dy.clone()));
            m.insert("array".into(), J::Object(am));
        }
        if let Some(f) = &self.fill {
            m.insert("fill".into(), J::String(f.clone()));
        }
        J::Object(m)
    }
}

/// A family's own plan symbol.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Symbol {
    pub mode: String,
    pub parts: Vec<SymPart>,
}

impl Symbol {
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("mode".into(), J::String(self.mode.clone()));
        m.insert("parts".into(), J::Array(self.parts.iter().map(SymPart::to_json).collect()));
        J::Object(m)
    }
}

/// `readSymbol(obj, { bad, hosted })`: untrusted — limits, ids, expressions checked against `names` later.
pub fn read_symbol(obj: Option<&J>, hosted: bool, bad: &mut dyn FnMut(&str, J)) -> Option<Symbol> {
    if !is_obj(obj) || hosted {
        return None;
    }
    let obj = obj?;
    let raw: Vec<J> = match get(obj, "parts") {
        Some(J::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    if raw.len() > SYMBOL_PARTS {
        bad("fam.err.toomany", err_fill(&[("what", J::String("symbols".into())), ("n", js::jn(SYMBOL_PARTS as f64))]));
    }
    let mut parts: Vec<SymPart> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for p in raw.iter().take(SYMBOL_PARTS) {
        let id = match p.get("id") {
            Some(J::String(s)) if id_ok(s) => s.clone(),
            _ => String::new(),
        };
        let kind = match p.get("kind") {
            Some(J::String(s)) if SYMBOL_KINDS.contains(&s.as_str()) => s.clone(),
            _ => String::new(),
        };
        if !is_obj(Some(p)) || id.is_empty() || seen.contains(&id) || kind.is_empty() {
            let raw_id = match p.get("id") {
                Some(J::String(s)) => s.clone(),
                _ => str_or_empty(Some(p)),
            };
            bad("fam.err.sympart", err_fill(&[("id", J::String(js::slice16(&raw_id, 24)))]));
            continue;
        }
        seen.push(id.clone());
        let mut q = SymPart { id: id.clone(), kind: kind.clone(), ..SymPart::default() };
        let mut need = |q: &mut SymPart, k: &str, bad: &mut dyn FnMut(&str, J)| {
            let v = expr_field(get(p, k));
            if v.is_none() {
                bad("fam.err.symfield", err_fill(&[("id", J::String(id.clone())), ("field", J::String(k.into()))]));
            }
            q.nums.push((k.to_string(), v.unwrap_or_default()));
        };
        for k in symbol_fields(&kind) {
            need(&mut q, k, bad);
        }
        if kind == "poly" {
            let raw_pts: Vec<J> = match get(p, "pts") {
                Some(J::Array(a)) => a.iter().take(SYMBOL_POINTS + 1).cloned().collect(),
                _ => Vec::new(),
            };
            if raw_pts.len() < 2 || raw_pts.len() > SYMBOL_POINTS {
                bad("fam.err.symfield", err_fill(&[("id", J::String(id.clone())), ("field", J::String("pts".into()))]));
            }
            let mut pts: Vec<[String; 2]> = Vec::new();
            for pt in raw_pts.iter().take(SYMBOL_POINTS) {
                let pair = match pt {
                    J::Array(a) if a.len() >= 2 => [expr_field(a.first()), expr_field(a.get(1))],
                    _ => [None, None],
                };
                match pair {
                    [Some(x), Some(y)] => pts.push([x, y]),
                    _ => {
                        bad("fam.err.symfield", err_fill(&[("id", J::String(id.clone())), ("field", J::String("pts".into()))]));
                    }
                }
            }
            q.pts = Some(pts);
            q.closed = p.get("closed") != Some(&J::Bool(false));
        }
        if kind == "text" {
            let t: String =
                str_or_empty(get(p, "text")).chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
            let t = js::slice16(&t, SYMBOL_TEXT);
            if js::trim(&t).is_empty() {
                bad("fam.err.symfield", err_fill(&[("id", J::String(id.clone())), ("field", J::String("text".into()))]));
            }
            q.text = Some(t);
            opt(&mut q, "rot", p, &id, bad);
        }
        opt(&mut q, "visible", p, &id, bad);
        opt(&mut q, "pen", p, &id, bad);
        opt(&mut q, "zmin", p, &id, bad);
        opt(&mut q, "zmax", p, &id, bad);
        if let Some(J::String(d)) = get(p, "detail")
            && DETAIL_LEVELS.contains(&d.as_str())
            && d != "coarse"
        {
            q.detail = Some(d.clone());
        }
        if let Some(a) = get(p, "array")
            && !matches!(a, J::Null)
        {
            let a_obj = if is_obj(Some(a)) { Some(a) } else { None };
            let cnt = a_obj.and_then(|a| expr_field(get(a, "count")));
            if cnt.is_none() {
                bad("fam.err.symfield", err_fill(&[("id", J::String(id.clone())), ("field", J::String("array-count".into()))]));
            } else {
                let mut arr = SymArray { count: cnt.unwrap_or_default(), dx: "0".into(), dy: "0".into() };
                for k in ["dx", "dy"] {
                    let raw = a_obj.and_then(|a| get(a, k));
                    let defaulted = matches!(raw, None | Some(J::Null)) || matches!(raw, Some(J::String(s)) if s.is_empty());
                    let v = if defaulted { Some("0".to_string()) } else { expr_field(raw) };
                    match v {
                        Some(x) => {
                            if k == "dx" {
                                arr.dx = x
                            } else {
                                arr.dy = x
                            }
                        }
                        None => {
                            bad("fam.err.symfield", err_fill(&[("id", J::String(id.clone())), ("field", J::String(format!("array {k}")))]))
                        }
                    }
                }
                q.array = Some(arr);
            }
        }
        if let Some(f) = get(p, "fill")
            && !matches!(f, J::Null)
            && !matches!(f, J::String(s) if s.is_empty())
        {
            let ok = match f {
                J::String(s) => FILL_KEYS.contains(&s.as_str()) || expr::name_ok(s),
                _ => false,
            };
            if ok {
                q.fill = Some(f.as_str().unwrap_or_default().to_string());
            } else {
                bad("fam.err.symfield", err_fill(&[("id", J::String(id.clone())), ("field", J::String("fill".into()))]));
            }
        }
        parts.push(q);
    }
    let mode = if get(obj, "mode") == Some(&J::String("cut".into())) { "cut" } else { "symbol" };
    Some(Symbol { mode: mode.to_string(), parts })
}

fn opt(q: &mut SymPart, k: &str, p: &J, id: &str, bad: &mut dyn FnMut(&str, J)) {
    let raw = get(p, k);
    if raw.is_none() || matches!(raw, Some(J::Null)) || matches!(raw, Some(J::String(s)) if s.is_empty()) {
        return;
    }
    let v = expr_field(raw);
    match v {
        None => bad("fam.err.symfield", err_fill(&[("id", J::String(id.into())), ("field", J::String(k.into()))])),
        Some(x) => match k {
            "rot" => q.rot = Some(x),
            "visible" => q.visible = Some(x),
            "pen" => q.pen = Some(x),
            "zmin" => q.zmin = Some(x),
            "zmax" => q.zmax = Some(x),
            _ => {}
        },
    }
}

fn err_fill(kv: &[(&str, J)]) -> J {
    let mut m = Map::new();
    for (k, v) in kv {
        m.insert((*k).into(), v.clone());
    }
    J::Object(m)
}

/// `symbolExprs(sym)` → every expression as `[label, text]`.
pub fn symbol_exprs(sym: Option<&Symbol>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(sym) = sym else { return out };
    for p in &sym.parts {
        let w = format!("symbol {}", p.id);
        for k in ["visible", "pen", "zmin", "zmax", "rot"] {
            if let Some(v) = p.field(k) {
                out.push((format!("{w} {k}"), v.to_string()));
            }
        }
        for k in symbol_fields(&p.kind) {
            if let Some(v) = p.field(k) {
                out.push((format!("{w} {k}"), v.to_string()));
            }
        }
        if let Some(a) = &p.array {
            out.push((format!("{w} array count"), a.count.clone()));
            out.push((format!("{w} array dx"), a.dx.clone()));
            out.push((format!("{w} array dy"), a.dy.clone()));
        }
        if p.kind == "poly"
            && let Some(pts) = &p.pts
        {
            for (i, pt) in pts.iter().enumerate() {
                out.push((format!("{w} point {} x", i + 1), pt[0].clone()));
                out.push((format!("{w} point {} y", i + 1), pt[1].clone()));
            }
        }
    }
    out
}

/// A symbol evaluation failure: the `where` and the expression engine's message.
#[derive(Clone, Debug, PartialEq)]
pub struct SymErr {
    pub where_: String,
    pub message: String,
}

fn eval_num(src: &str, where_: &str, env: &HashMap<String, f64>) -> Result<f64, SymErr> {
    let p = expr::parse(src, None).map_err(|e| SymErr { where_: where_.to_string(), message: e.message })?;
    expr::evaluate(&p.ast, env).map_err(|e| SymErr { where_: where_.to_string(), message: e.message })
}

fn clamp_pen(v: f64) -> f64 {
    let x = if v.is_finite() { v } else { 3.0 };
    js::min(16.0, js::max(1.0, js::round(x)))
}

/// An evaluated symbol part (numbers worked out).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SymEval {
    pub id: String,
    pub kind: String,
    pub pen: f64,
    pub fill: String,
    pub zmin: Option<f64>,
    pub zmax: Option<f64>,
    pub nums: Vec<(String, f64)>,
    pub pts: Option<Vec<[f64; 2]>>,
    pub closed: bool,
    pub rot: f64,
    pub text: String,
}

impl SymEval {
    pub fn field(&self, k: &str) -> Option<f64> {
        self.nums.iter().find(|(n, _)| n == k).map(|(_, v)| *v)
    }
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), J::String(self.id.clone()));
        m.insert("kind".into(), J::String(self.kind.clone()));
        m.insert("pen".into(), js::jn(self.pen));
        m.insert("fill".into(), J::String(self.fill.clone()));
        if let Some(z) = self.zmin {
            m.insert("zmin".into(), js::jn(z));
        }
        if let Some(z) = self.zmax {
            m.insert("zmax".into(), js::jn(z));
        }
        for (k, v) in &self.nums {
            m.insert(k.clone(), js::jn(*v));
        }
        if let Some(pts) = &self.pts {
            m.insert("pts".into(), J::Array(pts.iter().map(|p| J::Array(vec![js::jn(p[0]), js::jn(p[1])])).collect()));
            m.insert("closed".into(), J::Bool(self.closed));
        }
        if self.kind == "text" {
            m.insert("rot".into(), js::jn(self.rot));
            m.insert("text".into(), J::String(self.text.clone()));
        }
        J::Object(m)
    }
}

fn name_placeholder_replace(text: &str, env: &HashMap<String, f64>, texts: &HashMap<String, String>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '{' {
            let mut j = i + 1;
            if j < chars.len() && (chars[j].is_ascii_alphabetic() || chars[j] == '_') {
                j += 1;
                while j < chars.len() && j - (i + 1) < 40 && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                if j < chars.len() && chars[j] == '}' {
                    let name: String = chars[i + 1..j].iter().collect();
                    if let Some(t) = texts.get(&name) {
                        out.push_str(t);
                        i = j + 1;
                        continue;
                    }
                    if let Some(v) = env.get(&name) {
                        out.push_str(&js::num_str(js::round(v * 1000.0) / 1000.0));
                        i = j + 1;
                        continue;
                    }
                    out.extend(&chars[i..=j]);
                    i = j + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn fill_of(f: Option<&String>, texts: &HashMap<String, String>) -> String {
    match f {
        None => "none".into(),
        Some(f) if FILL_KEYS.contains(&f.as_str()) => f.clone(),
        Some(f) => match texts.get(f).map(String::as_str) {
            Some(t) if FILL_KEYS.contains(&t) => t.to_string(),
            _ => "none".into(),
        },
    }
}

fn moved(e: &SymEval, dx: f64, dy: f64) -> SymEval {
    let mut c = e.clone();
    for (a, b) in [("x0", "y0"), ("x1", "y1"), ("cx", "cy"), ("x", "y")] {
        if let Some(pos) = c.nums.iter().position(|(n, _)| n == a) {
            c.nums[pos].1 += dx;
        }
        if let Some(pos) = c.nums.iter().position(|(n, _)| n == b) {
            c.nums[pos].1 += dy;
        }
    }
    if let Some(pts) = &e.pts {
        c.pts = Some(pts.iter().map(|p| [p[0] + dx, p[1] + dy]).collect());
    }
    c
}

/// `evalSymbol(sym, env, texts, { rank })`: the visible parts with their numbers worked out.
pub fn eval_symbol(sym: &Symbol, env: &HashMap<String, f64>, texts: &HashMap<String, String>, rank: i64) -> Result<Vec<SymEval>, SymErr> {
    let mut out: Vec<SymEval> = Vec::new();
    for p in &sym.parts {
        let where_ = format!("symbol {}", p.id);
        if let Some(d) = &p.detail
            && detail_rank(d) as i64 > rank
        {
            continue;
        }
        if let Some(v) = &p.visible
            && eval_num(v, &format!("{where_} visible"), env)? == 0.0
        {
            continue;
        }
        let mut e = SymEval { id: p.id.clone(), kind: p.kind.clone(), ..SymEval::default() };
        e.pen = match &p.pen {
            Some(pn) => clamp_pen(eval_num(pn, &format!("{where_} pen"), env)?),
            None => 3.0,
        };
        e.fill = fill_of(p.fill.as_ref(), texts);
        if let Some(z) = &p.zmin {
            e.zmin = Some(eval_num(z, &format!("{where_} zmin"), env)?);
        }
        if let Some(z) = &p.zmax {
            e.zmax = Some(eval_num(z, &format!("{where_} zmax"), env)?);
        }
        for k in symbol_fields(&p.kind) {
            if let Some(src) = p.field(k) {
                e.nums.push((k.to_string(), eval_num(src, &format!("{where_} {k}"), env)?));
            }
        }
        if p.kind == "poly"
            && let Some(pts) = &p.pts
        {
            let mut out_pts: Vec<[f64; 2]> = Vec::new();
            for (i, pt) in pts.iter().enumerate() {
                let x = eval_num(&pt[0], &format!("{where_} point {}", i + 1), env)?;
                let y = eval_num(&pt[1], &format!("{where_} point {}", i + 1), env)?;
                out_pts.push([x, y]);
            }
            e.pts = Some(out_pts);
            e.closed = p.closed;
        }
        if p.kind == "text" {
            e.rot = match &p.rot {
                Some(r) => eval_num(r, &format!("{where_} rot"), env)?,
                None => 0.0,
            };
            e.text = name_placeholder_replace(p.text.as_deref().unwrap_or(""), env, texts);
        }
        if let Some(a) = &p.array {
            let n = js::round(eval_num(&a.count, &format!("{where_} array-count"), env)?);
            if !(n >= 1.0 && n <= SYMBOL_PARTS as f64) {
                return Err(SymErr { where_: format!("{where_} array-count"), message: "array-count".into() });
            }
            let dx = eval_num(&a.dx, &format!("{where_} array-dx"), env)?;
            let dy = eval_num(&a.dy, &format!("{where_} array-dy"), env)?;
            let n = n as i64;
            for i in 0..n {
                if i == 0 {
                    out.push(e.clone());
                } else {
                    out.push(moved(&e, dx * i as f64, dy * i as f64));
                }
            }
            continue;
        }
        out.push(e);
    }
    Ok(out)
}

/// `ruleOf(e, cutZ)`: how the cut-plane rule treats a part at the plan cut height.
pub fn rule_of(e: &SymEval, cut_z: Option<f64>) -> &'static str {
    let Some(z) = cut_z else { return "cut" };
    if e.zmin.is_none() && e.zmax.is_none() {
        return "cut";
    }
    if let Some(zmax) = e.zmax
        && z > zmax
    {
        return "below";
    }
    if let Some(zmin) = e.zmin
        && z < zmin
    {
        return "above";
    }
    "cut"
}

fn arc_pts(cx: f64, cy: f64, r: f64, a0: f64, a1: f64) -> Vec<[f64; 2]> {
    let mut sweep = a1 - a0;
    while sweep <= 0.0 {
        sweep += 360.0;
    }
    let n = js::max(2.0, (sweep / 7.5).ceil());
    let n = n as i64;
    let mut pts = Vec::new();
    for i in 0..=n {
        let a = (a0 + sweep * i as f64 / n as f64) * std::f64::consts::PI / 180.0;
        pts.push([cx + r * a.cos(), cy + r * a.sin()]);
    }
    pts
}

fn ring_pts(e: &SymEval) -> Vec<[f64; 2]> {
    match e.kind.as_str() {
        "rect" => {
            let x0 = js::min(e.field("x0").unwrap_or(0.0), e.field("x1").unwrap_or(0.0));
            let x1 = js::max(e.field("x0").unwrap_or(0.0), e.field("x1").unwrap_or(0.0));
            let y0 = js::min(e.field("y0").unwrap_or(0.0), e.field("y1").unwrap_or(0.0));
            let y1 = js::max(e.field("y0").unwrap_or(0.0), e.field("y1").unwrap_or(0.0));
            vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
        }
        "circle" => {
            let r = e.field("r").unwrap_or(0.0).abs();
            let mut p = arc_pts(e.field("cx").unwrap_or(0.0), e.field("cy").unwrap_or(0.0), r, 0.0, 360.0);
            p.pop();
            p
        }
        _ => e.pts.clone().unwrap_or_default(),
    }
}

/// A plain 2D item of a symbol in the family's axes.
#[derive(Clone, Debug, PartialEq)]
pub struct SymItem {
    pub kind: &'static str, // "line" | "ring" | "text"
    pub rule: &'static str,
    pub pen: f64,
    pub pts: Vec<[f64; 2]>,
    pub at: [f64; 2],
    pub h: f64,
    pub rot: f64,
    pub text: String,
    pub fill: String,
}

/// `symbolGeometry(parts, cutZ)`: lines, rings and texts with their pen and cut rule.
pub fn symbol_geometry(parts: &[SymEval], cut_z: Option<f64>) -> Vec<SymItem> {
    let mut items = Vec::new();
    for e in parts {
        let rule = rule_of(e, cut_z);
        let base = SymItem {
            kind: "line",
            rule,
            pen: e.pen,
            pts: Vec::new(),
            at: [0.0, 0.0],
            h: 0.0,
            rot: 0.0,
            text: String::new(),
            fill: String::new(),
        };
        match e.kind.as_str() {
            "text" => {
                items.push(SymItem {
                    kind: "text",
                    at: [e.field("x").unwrap_or(0.0), e.field("y").unwrap_or(0.0)],
                    h: e.field("h").unwrap_or(0.0),
                    rot: e.rot,
                    text: e.text.clone(),
                    ..base
                });
            }
            "line" => {
                items.push(SymItem {
                    pts: vec![
                        [e.field("x0").unwrap_or(0.0), e.field("y0").unwrap_or(0.0)],
                        [e.field("x1").unwrap_or(0.0), e.field("y1").unwrap_or(0.0)],
                    ],
                    ..base
                });
            }
            "arc" => {
                let pts = arc_pts(
                    e.field("cx").unwrap_or(0.0),
                    e.field("cy").unwrap_or(0.0),
                    e.field("r").unwrap_or(0.0).abs(),
                    e.field("a0").unwrap_or(0.0),
                    e.field("a1").unwrap_or(0.0),
                );
                items.push(SymItem { pts, ..base });
            }
            "poly" if !e.closed => {
                items.push(SymItem { pts: e.pts.clone().unwrap_or_default(), ..base });
            }
            _ => {
                items.push(SymItem { kind: "ring", fill: e.fill.clone(), pts: ring_pts(e), ..base });
            }
        }
    }
    items
}

/// `symbolCurves(parts)` → what the file's FootPrint keeps (text is left out): `[pts, closed]`.
pub fn symbol_curves(parts: &[SymEval]) -> Vec<(Vec<[f64; 2]>, bool)> {
    let mut out = Vec::new();
    for it in symbol_geometry(parts, None) {
        if it.kind != "text" && it.pts.len() >= 2 {
            out.push((it.pts, it.kind == "ring"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn env(pairs: &[(&str, f64)]) -> HashMap<String, f64> {
        pairs.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
    }
    fn texts(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect()
    }

    #[test]
    fn detail_and_helpers() {
        // Node oracle: family-symbol.js detailRank / FILL_KEYS.
        assert_eq!(detail_rank("coarse"), 0.0);
        assert_eq!(detail_rank("medium"), 1.0);
        assert_eq!(detail_rank("fine"), 2.0);
        assert_eq!(detail_rank("nope"), 0.0);
        assert_eq!(FILL_KEYS, ["none", "solid", "diagonal", "cross", "concrete", "insulation", "earth"]);
    }

    #[test]
    fn read_symbol_untrusted() {
        // Node oracle: readSymbol cases from app/family-symbol.js at bimcraft-v0.16.0.
        let mut errs: Vec<(String, J)> = Vec::new();
        let mut bad = |k: &str, f: J| errs.push((k.to_string(), f));
        assert_eq!(read_symbol(Some(&json!(null)), false, &mut bad), None);
        assert_eq!(
            read_symbol(Some(&json!({"parts":[{"id":"p1","kind":"line","x0":10,"y0":"w/2","x1":"w","y1":0}]})), true, &mut bad),
            None
        );
        let s = read_symbol(
            Some(&json!({"mode":"cut","parts":[
                {"id":"p1","kind":"line","x0":10,"y0":"w/2","x1":"w","y1":0},
                {"id":"p2","kind":"rect","x0":0,"y0":0,"x1":"w","y1":"d","pen":2,"fill":"diagonal","detail":"medium"},
                {"id":"p3","kind":"circle","cx":"w/2","cy":"d/2","r":50,"visible":"w > 100"},
                {"id":"p4","kind":"arc","cx":0,"cy":0,"r":75,"a0":0,"a1":90},
                {"id":"p5","kind":"poly","pts":[[0,0],[100,0],[100,"d"]],"closed":false},
                {"id":"p6","kind":"text","x":"w/2","y":10,"h":100,"rot":90,"text":"{w} × {d} {code}"}
            ]})),
            false,
            &mut bad,
        );
        assert!(errs.is_empty(), "{errs:?}");
        let s = s.unwrap();
        assert_eq!(s.mode, "cut");
        assert_eq!(s.parts.len(), 6);
        assert_eq!(
            s.parts[0].nums,
            [("x0".to_string(), "10".to_string()), ("y0".into(), "w/2".into()), ("x1".into(), "w".into()), ("y1".into(), "0".into())]
        );
        assert_eq!(s.parts[1].detail.as_deref(), Some("medium"));
        assert_eq!(s.parts[1].fill.as_deref(), Some("diagonal"));
        assert_eq!(s.parts[4].pts.as_ref().unwrap().len(), 3);
        assert_eq!(s.parts[4].closed, false);
        assert_eq!(s.parts[5].text.as_deref(), Some("{w} × {d} {code}"));
        // bad parts are reported and dropped
        let mut errs2: Vec<(String, J)> = Vec::new();
        let mut bad2 = |k: &str, f: J| errs2.push((k.to_string(), f));
        let s2 = read_symbol(
            Some(&json!({"parts":[{"id":"BAD","kind":"line","x0":1,"y0":0,"x1":2,"y1":0},{"id":"a","kind":"blob"},{"id":"b","kind":"circle","cx":0,"cy":0,"r":"x +"},{"id":"c","kind":"line","x0":1,"y0":0,"x1":2,"y1":0},{"id":"c","kind":"line","x0":1,"y0":0,"x1":2,"y1":0}]})),
            false,
            &mut bad2,
        )
        .unwrap();
        assert_eq!(s2.parts.len(), 2);
        assert_eq!(s2.parts[0].id, "b");
        assert_eq!(s2.parts[0].nums, [("cx".to_string(), "0".to_string()), ("cy".into(), "0".into()), ("r".into(), "".into())]);
        assert_eq!(s2.parts[1].id, "c");
        assert_eq!(errs2.len(), 4);
        assert_eq!(errs2[0].0, "fam.err.sympart");
        assert_eq!(errs2[0].1, json!({"id":"BAD"}));
        assert_eq!(errs2[1].0, "fam.err.sympart");
        assert_eq!(errs2[1].1, json!({"id":"a"}));
        assert_eq!(errs2[2].0, "fam.err.symfield");
        assert_eq!(errs2[2].1, json!({"id":"b","field":"r"}));
        assert_eq!(errs2[3].0, "fam.err.sympart");
        assert_eq!(errs2[3].1, json!({"id":"c"}));
        // symbolExprs
        let ex = symbol_exprs(Some(&s));
        assert_eq!(ex[0], ("symbol p1 x0".to_string(), "10".to_string()));
        assert!(ex.contains(&("symbol p3 visible".to_string(), "w > 100".to_string())));
        assert!(ex.contains(&("symbol p2 pen".to_string(), "2".to_string())));
        assert!(ex.contains(&("symbol p5 point 3 y".to_string(), "d".to_string())));
        assert!(ex.contains(&("symbol p6 rot".to_string(), "90".to_string())));
        assert_eq!(ex.len(), 28);
    }

    #[test]
    fn eval_symbol_parts() {
        // Node oracle: evalSymbol on the sample symbol (env w=800, d=600, code='OK').
        let mut errs = Vec::new();
        let mut bad = |k: &str, f: J| errs.push((k.to_string(), f));
        let s = read_symbol(
            Some(&json!({"parts":[
                {"id":"p1","kind":"line","x0":10,"y0":"w/2","x1":"w","y1":0},
                {"id":"p2","kind":"rect","x0":0,"y0":0,"x1":"w","y1":"d","pen":2,"fill":"diagonal","detail":"medium"},
                {"id":"p3","kind":"circle","cx":"w/2","cy":"d/2","r":50,"visible":"w > 100"},
                {"id":"p4","kind":"arc","cx":0,"cy":0,"r":75,"a0":0,"a1":90},
                {"id":"p5","kind":"poly","pts":[[0,0],[100,0],[100,"d"]],"closed":false},
                {"id":"p6","kind":"text","x":"w/2","y":10,"h":100,"rot":90,"text":"{w} × {d} {code}"},
                {"id":"p7","kind":"line","x0":0,"y0":0,"x1":10,"y1":0,"array":{"count":3,"dx":20,"dy":5}},
                {"id":"p8","kind":"line","x0":0,"y0":0,"x1":10,"y1":0,"visible":"w < 100"},
                {"id":"p9","kind":"circle","cx":0,"cy":0,"r":5,"pen":40,"fill":"Hatch"},
                {"id":"p10","kind":"line","x0":0,"y0":0,"x1":10,"y1":0,"detail":"fine"}
            ]})),
            false,
            &mut bad,
        )
        .unwrap();
        let e = env(&[("w", 800.0), ("d", 600.0)]);
        let t = texts(&[("code", "OK"), ("Hatch", "cross")]);
        let parts = eval_symbol(&s, &e, &t, 2).unwrap();
        let ids: Vec<&str> = parts.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["p1", "p2", "p3", "p4", "p5", "p6", "p7", "p7", "p7", "p9", "p10"]);
        assert_eq!(parts[0].nums, [("x0".into(), 10.0), ("y0".into(), 400.0), ("x1".into(), 800.0), ("y1".into(), 0.0)]);
        assert_eq!((parts[1].pen, parts[1].fill.as_str()), (2.0, "diagonal"));
        assert_eq!(parts[2].field("cx"), Some(400.0));
        assert_eq!(parts[5].text, "800 × 600 OK");
        assert_eq!((parts[6].field("x0"), parts[7].field("x0"), parts[8].field("x0")), (Some(0.0), Some(20.0), Some(40.0)));
        assert_eq!((parts[6].field("y0"), parts[7].field("y0"), parts[8].field("y0")), (Some(0.0), Some(5.0), Some(10.0)));
        assert_eq!((parts[9].pen, parts[9].fill.as_str()), (16.0, "cross"));
        // rank 1 hides medium; rank 0 hides medium and fine
        let r1 = eval_symbol(&s, &e, &t, 1).unwrap();
        assert!(r1.iter().any(|p| p.id == "p2"));
        assert!(!r1.iter().any(|p| p.id == "p10"));
        let r0 = eval_symbol(&s, &e, &t, 0).unwrap();
        assert!(!r0.iter().any(|p| p.id == "p10"));
        assert!(!r0.iter().any(|p| p.id == "p2"));
        // array bounds error: where is the part's array-count and the message is 'array-count'
        let mut errs3: Vec<(String, J)> = Vec::new();
        let mut bad3 = |k: &str, f: J| errs3.push((k.to_string(), f));
        let s3 = read_symbol(
            Some(&json!({"parts":[{"id":"a","kind":"line","x0":0,"y0":0,"x1":1,"y1":0,"array":{"count":201,"dx":1,"dy":0}}]})),
            false,
            &mut bad3,
        )
        .unwrap();
        let err = eval_symbol(&s3, &env(&[]), &texts(&[]), 2).unwrap_err();
        assert_eq!(err, SymErr { where_: "symbol a array-count".into(), message: "array-count".into() });
        // geometry: line, ring, text with cut rules
        let geo = symbol_geometry(&parts, Some(50.0));
        assert_eq!(geo[0].kind, "line");
        assert_eq!(geo[1].kind, "ring");
        assert_eq!(geo[5].kind, "text");
        assert_eq!((geo[5].at, geo[5].h, geo[5].text.as_str(), geo[5].rot), ([400.0, 10.0], 100.0, "800 × 600 OK", 90.0));
        let curves = symbol_curves(&parts);
        assert_eq!(curves.len(), 10);
        assert!(curves[1].1);
    }
}
