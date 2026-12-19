//! gis-analysis.js — GIS analysis on layer documents: geometry distance / within, measure, statistics, the attribute
//! query language (no eval, a fixed function table), buffers, overlay (intersect / union / erase), dissolve and joins.

#![allow(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::collapsible_if,
    clippy::redundant_closure,
    clippy::redundant_closure_for_method_calls,
    clippy::map_unwrap_or,
    clippy::only_used_in_recursion,
    clippy::needless_pass_by_ref_mut,
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::many_single_char_names,
    clippy::nonminimal_bool,
    clippy::manual_range_contains,
    clippy::unnecessary_map_or,
    clippy::option_if_let_else,
    clippy::needless_range_loop,
    clippy::comparison_chain,
    clippy::manual_find,
    clippy::manual_contains,
    clippy::let_and_return,
    clippy::needless_return,
    clippy::match_like_matches_macro,
    clippy::bool_comparison,
    clippy::len_zero
)]

use crate::gis_poly as gp;
use crate::gis_state::Pos as GPos;
use crate::js::arr;
use serde_json::{Map, Value, json};

pub const MAX_PAIRS: f64 = 4e6;
pub const MAX_VERTS: usize = 200000;
pub const FIELD_TYPES: [&str; 4] = ["text", "number", "date", "bool"];

pub fn to_multi(g: &Value) -> gp::Multi {
    if g.get("t").and_then(Value::as_str) != Some("pg") {
        return Vec::new();
    }
    arr(g.get("c")).iter().map(pos_multi).collect()
}
pub fn from_multi(m: &gp::Multi) -> Value {
    if m.is_empty() { Value::Null } else { json!({ "t": "pg", "c": multi_json(m) }) }
}
fn pos(v: &Value) -> GPos {
    arr(Some(v)).iter().take(3).filter_map(|x| x.as_f64()).collect()
}
fn pos_multi(v: &Value) -> gp::Polygon {
    arr(Some(v)).iter().map(|r| arr(Some(r)).iter().map(pos).collect()).collect()
}
pub fn multi_json(m: &gp::Multi) -> Value {
    Value::Array(m.iter().map(|p| Value::Array(p.iter().map(|r| Value::Array(r.iter().map(|q| json!(q)).collect())).collect())).collect())
}
fn plain(p: Option<&Value>) -> Map<String, Value> {
    p.and_then(Value::as_object).cloned().unwrap_or_default()
}
fn verts(g: Option<&Value>) -> usize {
    let Some(g) = g else { return 0 };
    match g.get("t").and_then(Value::as_str).unwrap_or("") {
        "pt" => 1,
        "ln" => arr(g.get("c")).iter().map(|q| arr(Some(q)).len()).sum(),
        _ => arr(g.get("c")).iter().map(|poly| arr(Some(poly)).iter().map(|r| arr(Some(r)).len()).sum::<usize>()).sum(),
    }
}
#[derive(Clone, Copy)]
struct BB {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}
fn bbox(g: Option<&Value>) -> BB {
    let mut b = BB { min_x: f64::INFINITY, min_y: f64::INFINITY, max_x: f64::NEG_INFINITY, max_y: f64::NEG_INFINITY };
    let mut add = |p: &[f64]| {
        if let (Some(x), Some(y)) = (p.first(), p.get(1)) {
            b.min_x = b.min_x.min(*x);
            b.min_y = b.min_y.min(*y);
            b.max_x = b.max_x.max(*x);
            b.max_y = b.max_y.max(*y);
        }
    };
    let Some(g) = g else { return b };
    match g.get("t").and_then(Value::as_str).unwrap_or("") {
        "pt" => add(&arr(g.get("c")).iter().filter_map(Value::as_f64).collect::<Vec<_>>()),
        "ln" => {
            for r in arr(g.get("c")) {
                for p in arr(Some(r)) {
                    add(&arr(Some(p)).iter().filter_map(Value::as_f64).collect::<Vec<_>>());
                }
            }
        }
        _ => {
            for poly in arr(g.get("c")) {
                for r in arr(Some(poly)) {
                    for p in arr(Some(r)) {
                        add(&arr(Some(p)).iter().filter_map(Value::as_f64).collect::<Vec<_>>());
                    }
                }
            }
        }
    }
    b
}
fn near(a: BB, b: BB, d: f64) -> bool {
    !(a.max_x + d < b.min_x || b.max_x + d < a.min_x || a.max_y + d < b.min_y || b.max_y + d < a.min_y)
}
fn segments(g: &Value) -> Vec<(GPos, GPos)> {
    let mut out = Vec::new();
    let Some(t) = g.get("t").and_then(Value::as_str) else { return out };
    if t == "pt" {
        return out;
    }
    let rings_vals: Vec<Value> =
        if t == "ln" { arr(g.get("c")).to_vec() } else { arr(g.get("c")).iter().flat_map(|p| arr(Some(p)).to_vec()).collect() };
    for r in rings_vals {
        let pts: Vec<GPos> = arr(Some(&r)).iter().map(pos).collect();
        for w in pts.windows(2) {
            if let [a, b] = w {
                out.push((a.clone(), b.clone()));
            }
        }
    }
    out
}
fn all_points(g: &Value) -> Vec<GPos> {
    let mut out = Vec::new();
    let Some(t) = g.get("t").and_then(Value::as_str) else { return out };
    if t == "pt" {
        out.push(pos(&g["c"]));
        return out;
    }
    let rings_vals: Vec<Value> =
        if t == "ln" { arr(g.get("c")).to_vec() } else { arr(g.get("c")).iter().flat_map(|p| arr(Some(p)).to_vec()).collect() };
    for r in rings_vals {
        out.extend(arr(Some(&r)).iter().map(pos));
    }
    out
}
fn inside_pg(m: &gp::Multi, p: &GPos) -> bool {
    p.get(1).is_some_and(|y| gp::point_in(m, p[0], *y))
}
fn geom_poly_inside(g: &Value, pg: &Value) -> bool {
    // geomWithin's polygon part: a polygon's area outside b is zero (tol 1e-9)
    let a = to_multi(g);
    let ar = gp::area(&a);
    let b = to_multi(pg);
    let diff = gp::difference(&a, &b);
    ar > 0.0 && gp::area(&diff) <= ar * 1e-9
}
fn first_point(g: &Value) -> Option<GPos> {
    if g.get("t").and_then(Value::as_str) == Some("pt") {
        return Some(pos(&g["c"]));
    }
    all_points(g).into_iter().next()
}
pub fn geom_distance(a: &Value, b: &Value) -> f64 {
    if a.is_null() || b.is_null() {
        return f64::INFINITY;
    }
    let ta = a.get("t").and_then(Value::as_str).unwrap_or("");
    let tb = b.get("t").and_then(Value::as_str).unwrap_or("");
    if ta == "pt" && tb == "pt" {
        let (pa, pb) = (pos(&a["c"]), pos(&b["c"]));
        return crate::js::hypot(pa[0] - pb[0], pa[1] - pb[1]);
    }
    if ta == "pg" && first_point(b).is_some_and(|p| inside_pg(&to_multi(a), &p)) {
        return 0.0;
    }
    if tb == "pg" && first_point(a).is_some_and(|p| inside_pg(&to_multi(b), &p)) {
        return 0.0;
    }
    if ta == "pt" {
        let p = pos(&a["c"]);
        let sb = segments(b);
        return sb.iter().map(|(q, q2)| gp::pt_seg_dist(&p, q, q2)).fold(f64::INFINITY, f64::min);
    }
    if tb == "pt" {
        let p = pos(&b["c"]);
        let sa = segments(a);
        return sa.iter().map(|(q, q2)| gp::pt_seg_dist(&p, q, q2)).fold(f64::INFINITY, f64::min);
    }
    let (sa, sb) = (segments(a), segments(b));
    let mut best = f64::INFINITY;
    for (p, p2) in &sa {
        for (q, q2) in &sb {
            let d = gp::seg_dist(p, p2, q, q2);
            if d < best {
                best = d;
                if best == 0.0 {
                    return 0.0;
                }
            }
        }
    }
    best
}
pub fn geom_intersects(a: &Value, b: &Value) -> bool {
    let fp = first_point(a);
    let scale = if let Some(p) = fp { (p.first().copied().unwrap_or(0.0).abs() * 1e-3).max(1.0) } else { 1.0 };
    geom_distance(a, b) <= 1e-9 * scale
}
pub fn geom_within(a: &Value, b: &Value) -> bool {
    if a.is_null() || b.get("t").and_then(Value::as_str) != Some("pg") {
        return false;
    }
    let bm = to_multi(b);
    match a.get("t").and_then(Value::as_str).unwrap_or("") {
        "pt" => {
            let p = pos(&a["c"]);
            p.get(1).is_some_and(|y| gp::point_in(&bm, p[0], *y) || gp::on_boundary(&bm, p[0], *y, 1e-9))
        }
        "ln" => {
            let parts: Vec<Vec<GPos>> = arr(a.get("c")).iter().map(|r| arr(Some(r)).iter().map(pos).collect()).collect();
            let clipped = gp::clip_line(&parts, &bm);
            let out: f64 = clipped.outside.iter().map(|q| gp::ring_len(q)).sum();
            let tot: f64 = parts.iter().map(|q| gp::ring_len(q)).sum();
            tot > 0.0 && out <= tot * 1e-9
        }
        _ => geom_poly_inside(a, b),
    }
}

pub fn measure_feature(g: &Value) -> Value {
    match g.get("t").and_then(Value::as_str).unwrap_or("") {
        "" => json!({ "kind": "none" }),
        "pt" => {
            let p = pos(&g["c"]);
            json!({ "kind": "pt", "x": p.first().copied().unwrap_or(f64::NAN), "y": p.get(1).copied().unwrap_or(f64::NAN) })
        }
        "ln" => {
            let (mut len, mut len3, mut z) = (0.0, 0.0, true);
            for part in arr(g.get("c")) {
                let pts = arr(Some(part));
                for w in pts.windows(2) {
                    if let [a, b] = w {
                        let pa = arr(Some(a)).iter().filter_map(Value::as_f64).collect::<Vec<_>>();
                        let pb = arr(Some(b)).iter().filter_map(Value::as_f64).collect::<Vec<_>>();
                        let dx = pb[0] - pa[0];
                        let dy = pb[1] - pa[1];
                        len += crate::js::hypot(dx, dy);
                        if pa.len() > 2 && pb.len() > 2 {
                            len3 += (dx * dx + dy * dy + (pb[2] - pa[2]).powi(2)).sqrt();
                        } else {
                            z = false;
                            len3 += crate::js::hypot(dx, dy);
                        }
                    }
                }
            }
            if z { json!({ "kind": "ln", "length": len, "length3d": len3 }) } else { json!({ "kind": "ln", "length": len }) }
        }
        _ => {
            let m = to_multi(g);
            json!({ "kind": "pg", "area": gp::area(&m), "perimeter": gp::perimeter(&m) })
        }
    }
}
fn fresh_name(fields: &[Value], base: &str) -> String {
    let have: Vec<String> = fields.iter().filter_map(|f| f.get("name").and_then(Value::as_str).map(str::to_lowercase)).collect();
    if !have.contains(&base.to_lowercase()) {
        return base.to_string();
    }
    let mut i = 2;
    loop {
        let n = format!("{base}_{i}");
        if !have.contains(&n.to_lowercase()) {
            return n;
        }
        i += 1;
    }
}
pub fn add_measure(layer: &Value) -> Value {
    let mut fields: Vec<Value> = arr(layer.get("fields")).to_vec();
    let geom = layer.get("geom").and_then(Value::as_str).unwrap_or("").to_string();
    let names: Vec<&str> = if geom == "pg" {
        vec!["AREA", "PERIMETER"]
    } else if geom == "ln" {
        vec!["LENGTH"]
    } else {
        vec!["X", "Y"]
    };
    let mut ours: Vec<String> = Vec::new();
    for n in names {
        let m = fresh_name(&fields, n);
        fields.push(json!({ "name": m, "type": "number" }));
        ours.push(m);
    }
    let features: Vec<Value> = arr(layer.get("features"))
        .iter()
        .map(|f| {
            let mut p = plain(f.get("p"));
            let m = measure_feature(f.get("g").unwrap_or(&Value::Null));
            if geom == "pg" {
                p.insert(ours[0].clone(), m.get("area").cloned().unwrap_or(Value::Null));
                p.insert(ours[1].clone(), m.get("perimeter").cloned().unwrap_or(Value::Null));
            } else if geom == "ln" {
                p.insert(ours[0].clone(), m.get("length").cloned().unwrap_or(Value::Null));
            } else {
                p.insert(ours[0].clone(), m.get("x").cloned().unwrap_or(Value::Null));
                p.insert(ours[1].clone(), m.get("y").cloned().unwrap_or(Value::Null));
            }
            json!({ "g": f.get("g").cloned().unwrap_or(Value::Null), "p": Value::Object(p) })
        })
        .collect();
    json!({ "name": layer.get("name"), "geom": layer.get("geom"), "fields": fields, "features": features, "notes": [] })
}
pub fn statistics(layer: &Value, field: Option<&str>, by: Option<&str>) -> Value {
    let fields = arr(layer.get("fields"));
    let fd = field.and_then(|f| fields.iter().find(|x| x.get("name").and_then(Value::as_str) == Some(f)));
    if field.is_some() && fd.is_none() {
        return json!({ "error": { "code": "field", "name": field } });
    }
    if let Some(by) = by
        && !fields.iter().any(|x| x.get("name").and_then(Value::as_str) == Some(by))
    {
        return json!({ "error": { "code": "field", "name": by } });
    }
    if let Some(f) = fd
        && f.get("type").and_then(Value::as_str) != Some("number")
    {
        return json!({ "error": { "code": "notnumber", "name": field } });
    }
    struct S {
        key: String,
        count: u64,
        n: u64,
        sum: f64,
        min: f64,
        max: f64,
    }
    let mut groups: Vec<S> = Vec::new();
    for f in arr(layer.get("features")) {
        let key = by.map_or(String::new(), |b| {
            let v = f.get("p").and_then(|p| p.get(b));
            match v {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) if s.is_empty() => String::new(),
                Some(v) => crate::js::to_js_string(v),
            }
        });
        let idx = match groups.iter().position(|s| s.key == key) {
            Some(i) => i,
            None => {
                groups.push(S { key, count: 0, n: 0, sum: 0.0, min: f64::INFINITY, max: f64::NEG_INFINITY });
                groups.len() - 1
            }
        };
        if let Some(s) = groups.get_mut(idx) {
            s.count += 1;
            if let Some(field) = field {
                if let Some(v) = f.get("p").and_then(|p| p.get(field)).and_then(Value::as_f64).filter(|x| x.is_finite()) {
                    s.n += 1;
                    s.sum += v;
                    s.min = s.min.min(v);
                    s.max = s.max.max(v);
                }
            }
        }
    }
    let fin = |s: &S| -> Value {
        json!({
            "key": s.key, "count": s.count, "n": s.n,
            "sum": if field.is_some() { crate::js::jnum(s.sum) } else { Value::Null },
            "mean": if field.is_some() && s.n > 0 { crate::js::jnum(s.sum / s.n as f64) } else { Value::Null },
            "min": if field.is_some() && s.n > 0 { crate::js::jnum(s.min) } else { Value::Null },
            "max": if field.is_some() && s.n > 0 { crate::js::jnum(s.max) } else { Value::Null },
        })
    };
    groups.sort_by(|a, b| a.key.cmp(&b.key));
    let rows: Vec<Value> = groups.iter().map(fin).collect();
    let mut all = S { key: String::new(), count: 0, n: 0, sum: 0.0, min: f64::INFINITY, max: f64::NEG_INFINITY };
    for s in &groups {
        all.count = arr(layer.get("features")).len() as u64;
        all.n += s.n;
        all.sum += s.sum;
        all.min = all.min.min(s.min);
        all.max = all.max.max(s.max);
    }
    all.count = arr(layer.get("features")).len() as u64;
    json!({ "rows": rows, "total": fin(&all) })
}

// ---------------------------------------------------------------------------------------------------- query language
#[derive(Clone, Debug)]
enum Tok {
    Num(f64, usize),
    Str(String, usize),
    Id(String, usize),
    Word(String, usize),
    Op(String, usize),
}
#[derive(Clone, Debug)]
enum Expr {
    Lit(Value),
    Field(String),
    Geo(&'static str),
    Or(Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Cmp(String, Box<Expr>, Box<Expr>),
    Arith(char, Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    IsNull(Box<Expr>, bool),
    In(Box<Expr>, Vec<Expr>, bool),
    Between(Box<Expr>, Box<Expr>, Box<Expr>, bool),
    Like(String, Box<Expr>, Box<Expr>, bool),
    Call(String, Vec<Expr>),
}

pub struct Query {
    expr: Option<Expr>,
    error: Option<Value>,
    fields: Vec<(String, String)>,
}
impl Query {
    pub fn error(&self) -> Option<Value> {
        self.error.clone()
    }
    pub fn test(&self, f: &Value) -> bool {
        self.expr.as_ref().is_some_and(|e| truthy(&eval(e, f, &self.fields)))
    }
    pub fn value(&self, f: &Value) -> Value {
        self.expr.as_ref().map(|e| eval(e, f, &self.fields)).map(|v| if v.is_null() { Value::Null } else { v }).unwrap_or(Value::Null)
    }
}
fn is_nullv(v: &Value) -> bool {
    matches!(v, Value::Null) || v.as_str() == Some("")
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Null => false,
        _ => true,
    }
}
fn num_of(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) if !s.trim().is_empty() => crate::js::str_to_number(s),
        _ => f64::NAN,
    }
}
fn text_of(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(0.0);
            let s = format!("{:.10}", x);
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        v => crate::js::to_js_string(v),
    }
}
fn arith(a: &Value, b: &Value, f: impl Fn(f64, f64) -> f64) -> Value {
    let (x, y) = (num_of(a), num_of(b));
    if !x.is_finite() || !y.is_finite() {
        return Value::Null;
    }
    let r = f(x, y);
    if r.is_finite() { crate::js::jnum(r) } else { Value::Null }
}
fn compare(op: &str, a: &Value, b: &Value) -> bool {
    if is_nullv(a) || is_nullv(b) {
        return match op {
            "=" | "==" => is_nullv(a) && is_nullv(b),
            "!=" | "<>" => !(is_nullv(a) && is_nullv(b)),
            _ => false,
        };
    }
    let c = if matches!(a, Value::Bool(_)) || matches!(b, Value::Bool(_)) {
        (if truthy(a) { 1 } else { 0 }) - (if truthy(b) { 1 } else { 0 })
    } else if num_of(a).is_finite() && num_of(b).is_finite() {
        let (x, y) = (num_of(a), num_of(b));
        if x < y {
            -1
        } else if x > y {
            1
        } else {
            0
        }
    } else {
        let (s, t) = (text_of(a), text_of(b));
        if s < t {
            -1
        } else if s > t {
            1
        } else {
            0
        }
    };
    match op {
        "=" | "==" => c == 0,
        "!=" | "<>" => c != 0,
        "<" => c < 0,
        "<=" => c <= 0,
        ">" => c > 0,
        ">=" => c >= 0,
        _ => false,
    }
}
fn like_pattern(pat: &str, s: &str) -> bool {
    let mut re = String::from("^");
    let mut esc = false;
    for ch in pat.chars() {
        if esc {
            re.push_str(&regex_escape(ch));
            esc = false;
            continue;
        }
        match ch {
            '%' => re.push_str(".*"),
            '_' => re.push('.'),
            '\\' => esc = true,
            c => re.push_str(&regex_escape(c)),
        }
    }
    re.push('$');
    crate::js::test(crate::re!(&re), s)
}
fn regex_escape(c: char) -> String {
    if ".+*?()[]{}^$|\\".contains(c) { format!("\\{c}") } else { c.to_string() }
}
fn date_part(a: &Value, k: usize) -> Value {
    let s = text_of(a);
    let b = s.as_bytes();
    if b.len() >= 10 && b[4] == b'-' && b[7] == b'-' {
        if let Ok(v) = s.get(0..4).unwrap_or("").parse::<f64>() {
            if k == 1 {
                return crate::js::jnum(v);
            }
        }
        if let Ok(v) = s.get(5..7).unwrap_or("").parse::<f64>() {
            if k == 2 {
                return crate::js::jnum(v);
            }
        }
        if let Ok(v) = s.get(8..10).unwrap_or("").parse::<f64>() {
            if k == 3 {
                return crate::js::jnum(v);
            }
        }
    }
    Value::Null
}
fn call_fn(name: &str, args: &[Value]) -> Value {
    let n1 = |f: fn(f64) -> f64| -> Value {
        let x = args.first().map_or(f64::NAN, num_of);
        if !x.is_finite() {
            return Value::Null;
        }
        let r = f(x);
        if r.is_finite() { crate::js::jnum(r) } else { Value::Null }
    };
    let s1 = |f: fn(String) -> String| -> Value {
        args.first().map_or(Value::Null, |a| if is_nullv(a) { Value::Null } else { Value::String(f(text_of(a))) })
    };
    match name {
        "abs" => n1(f64::abs),
        "floor" => n1(f64::floor),
        "ceil" => n1(f64::ceil),
        "sqrt" => n1(f64::sqrt),
        "round" => {
            let x = args.first().map_or(f64::NAN, num_of);
            let d = args.get(1).map_or(0.0, num_of);
            if !x.is_finite() || !d.is_finite() || d < 0.0 || d > 12.0 {
                return Value::Null;
            }
            let m = 10f64.powf(d.trunc());
            crate::js::jnum(((x + f64::EPSILON * x.signum()) * m).round() / m)
        }
        "pow" => args.first().zip(args.get(1)).map_or(Value::Null, |(a, b)| arith(a, b, f64::powf)),
        "min" => {
            let ns: Vec<f64> = args.iter().map(num_of).collect();
            if ns.iter().any(|x| !x.is_finite()) {
                Value::Null
            } else {
                ns.iter().copied().reduce(f64::min).map(crate::js::jnum).unwrap_or(Value::Null)
            }
        }
        "max" => {
            let ns: Vec<f64> = args.iter().map(num_of).collect();
            if ns.iter().any(|x| !x.is_finite()) {
                Value::Null
            } else {
                ns.iter().copied().reduce(f64::max).map(crate::js::jnum).unwrap_or(Value::Null)
            }
        }
        "upper" => s1(|s| s.to_uppercase()),
        "lower" => s1(|s| s.to_lowercase()),
        "trim" => s1(|s| s.trim().to_string()),
        "len" => args.first().map_or(Value::Null, |a| if is_nullv(a) { json!(0) } else { json!(text_of(a).chars().count()) }),
        "substr" => {
            let a = args.first().cloned().unwrap_or(Value::Null);
            if is_nullv(&a) {
                return Value::Null;
            }
            let s0 = args.get(1).map_or(f64::NAN, num_of);
            let k = args.get(2).map_or(f64::INFINITY, num_of);
            if !s0.is_finite() || k.is_nan() || k < 0.0 {
                return Value::Null;
            }
            let from = (s0.trunc() - 1.0).max(0.0) as usize;
            let chars: Vec<char> = text_of(&a).chars().collect();
            let end = if k.is_finite() { (from + k.trunc() as usize).min(chars.len()) } else { chars.len() };
            Value::String(chars.get(from..end.max(from)).unwrap_or(&[]).iter().collect())
        }
        "left" => {
            let a = args.first().cloned().unwrap_or(Value::Null);
            let k = args.get(1).map_or(f64::NAN, num_of);
            if is_nullv(&a) || !k.is_finite() || k < 0.0 {
                return Value::Null;
            }
            Value::String(text_of(&a).chars().take(k.trunc() as usize).collect())
        }
        "right" => {
            let a = args.first().cloned().unwrap_or(Value::Null);
            let k = args.get(1).map_or(f64::NAN, num_of);
            if is_nullv(&a) || !k.is_finite() || k < 0.0 {
                return Value::Null;
            }
            let s: Vec<char> = text_of(&a).chars().collect();
            let n = k.trunc() as usize;
            if n == 0 {
                return Value::String(String::new());
            }
            Value::String(s.iter().rev().take(n).collect::<Vec<_>>().into_iter().rev().collect())
        }
        "replace" => {
            let (a, x, y) = (
                args.first().cloned().unwrap_or(Value::Null),
                args.get(1).cloned().unwrap_or(Value::Null),
                args.get(2).cloned().unwrap_or(Value::Null),
            );
            if is_nullv(&a) || is_nullv(&x) {
                return Value::Null;
            }
            Value::String(text_of(&a).replace(&text_of(&x), &text_of(&y)).chars().take(10000).collect())
        }
        "concat" => Value::String(args.iter().map(|a| text_of(a)).collect::<String>().chars().take(10000).collect()),
        "coalesce" => args.iter().find(|a| !is_nullv(a)).cloned().unwrap_or(Value::Null),
        "if" => {
            let c = args.first().map_or(false, truthy);
            if c { args.get(1).cloned().unwrap_or(Value::Null) } else { args.get(2).cloned().unwrap_or(Value::Null) }
        }
        "str" => args.first().map_or(Value::Null, |a| if is_nullv(a) { Value::Null } else { Value::String(text_of(a)) }),
        "num" => args.first().map_or(Value::Null, |a| {
            let x = num_of(a);
            if x.is_finite() { crate::js::jnum(x) } else { Value::Null }
        }),
        "year" => date_part(args.first().unwrap_or(&Value::Null), 1),
        "month" => date_part(args.first().unwrap_or(&Value::Null), 2),
        "day" => date_part(args.first().unwrap_or(&Value::Null), 3),
        _ => Value::Null,
    }
}
fn geo_value(kind: &str, f: &Value) -> Value {
    let g = f.get("g").cloned().unwrap_or(Value::Null);
    if kind == "vertices" {
        return json!(verts(if g.is_null() { None } else { Some(&g) }));
    }
    if g.is_null() {
        return Value::Null;
    }
    let m = measure_feature(&g);
    match kind {
        "area" => m.get("area").cloned().unwrap_or(Value::Null),
        "perimeter" => m.get("perimeter").cloned().unwrap_or(Value::Null),
        "length" => m.get("length").cloned().unwrap_or(Value::Null),
        "x" => m.get("x").cloned().unwrap_or_else(|| {
            let b = bbox(Some(&g));
            if b.min_x.is_finite() { crate::js::jnum((b.min_x + b.max_x) / 2.0) } else { Value::Null }
        }),
        "y" => m.get("y").cloned().unwrap_or_else(|| {
            let b = bbox(Some(&g));
            if b.min_y.is_finite() { crate::js::jnum((b.min_y + b.max_y) / 2.0) } else { Value::Null }
        }),
        _ => Value::Null,
    }
}
fn eval(e: &Expr, f: &Value, fields: &[(String, String)]) -> Value {
    match e {
        Expr::Lit(v) => v.clone(),
        Expr::Field(n) => f.get("p").and_then(|p| p.get(n)).cloned().unwrap_or(Value::Null),
        Expr::Geo(k) => geo_value(k, f),
        Expr::Or(a, b) => Value::Bool(truthy(&eval(a, f, fields)) || truthy(&eval(b, f, fields))),
        Expr::And(a, b) => Value::Bool(truthy(&eval(a, f, fields)) && truthy(&eval(b, f, fields))),
        Expr::Not(a) => Value::Bool(!truthy(&eval(a, f, fields))),
        Expr::Cmp(op, a, b) => Value::Bool(compare(op, &eval(a, f, fields), &eval(b, f, fields))),
        Expr::Arith(op, a, b) => {
            let (x, y) = (eval(a, f, fields), eval(b, f, fields));
            match op {
                '+' => arith(&x, &y, |a, b| a + b),
                '-' => arith(&x, &y, |a, b| a - b),
                '*' => arith(&x, &y, |a, b| a * b),
                _ => arith(&x, &y, |a, b| if b == 0.0 { f64::NAN } else { a / b }),
            }
        }
        Expr::Neg(a) => arith(&json!(0), &eval(a, f, fields), |a, b| a - b),
        Expr::IsNull(a, neg) => Value::Bool(is_nullv(&eval(a, f, fields)) != *neg),
        Expr::In(a, list, neg) => {
            let v = eval(a, f, fields);
            if is_nullv(&v) {
                return Value::Bool(false);
            }
            let some = list.iter().any(|x| compare("=", &v, &eval(x, f, fields)));
            Value::Bool(some != *neg)
        }
        Expr::Between(a, lo, hi, neg) => {
            let v = eval(a, f, fields);
            if is_nullv(&v) {
                return Value::Bool(false);
            }
            let ok = compare(">=", &v, &eval(lo, f, fields)) && compare("<=", &v, &eval(hi, f, fields));
            Value::Bool(ok != *neg)
        }
        Expr::Like(op, a, b, neg) => {
            let (x, y) = (eval(a, f, fields), eval(b, f, fields));
            if is_nullv(&x) || is_nullv(&y) {
                return Value::Bool(false);
            }
            let s = text_of(&x).to_lowercase();
            let q = text_of(&y).to_lowercase();
            let ok = match op.as_str() {
                "contains" => s.contains(&q),
                "startswith" => s.starts_with(&q),
                "endswith" => s.ends_with(&q),
                _ => like_pattern(&q, &s),
            };
            Value::Bool(ok != *neg)
        }
        Expr::Call(name, args) => {
            let vals: Vec<Value> = args.iter().map(|a| eval(a, f, fields)).collect();
            call_fn(name, &vals)
        }
    }
}

struct Parser<'a> {
    toks: Vec<Tok>,
    i: usize,
    fields: &'a [(String, String)],
    src_len: usize,
    err: Option<Value>,
}
impl<'a> Parser<'a> {
    fn at(&self) -> Option<&Tok> {
        self.toks.get(self.i)
    }
    fn pos(&self) -> usize {
        match self.at() {
            Some(Tok::Num(_, p) | Tok::Str(_, p) | Tok::Id(_, p) | Tok::Word(_, p) | Tok::Op(_, p)) => *p,
            None => self.src_len,
        }
    }
    fn fail(&mut self, code: &str, extra: Option<(&str, String)>) {
        if self.err.is_none() {
            let mut m = Map::new();
            m.insert("code".into(), Value::String(code.into()));
            m.insert("pos".into(), json!(self.pos()));
            if let Some((k, v)) = extra {
                m.insert(k.into(), Value::String(v));
            }
            self.err = Some(Value::Object(m));
        }
    }
    fn eat_word(&mut self, w: &str) -> bool {
        if let Some(Tok::Word(v, _)) = self.at() {
            if v.to_lowercase() == w {
                self.i += 1;
                return true;
            }
        }
        false
    }
    fn eat_op(&mut self, o: &str) -> bool {
        if let Some(Tok::Op(v, _)) = self.at() {
            if v == o {
                self.i += 1;
                return true;
            }
        }
        false
    }
    fn or_e(&mut self) -> Option<Expr> {
        let mut a = self.and_e()?;
        while self.eat_word("or") {
            let r = self.and_e()?;
            a = Expr::Or(Box::new(a), Box::new(r));
        }
        Some(a)
    }
    fn and_e(&mut self) -> Option<Expr> {
        let mut a = self.not_e()?;
        while self.eat_word("and") {
            let r = self.not_e()?;
            a = Expr::And(Box::new(a), Box::new(r));
        }
        Some(a)
    }
    fn not_e(&mut self) -> Option<Expr> {
        if self.eat_word("not") {
            let e = self.not_e()?;
            return Some(Expr::Not(Box::new(e)));
        }
        self.cmp_e()
    }
    fn cmp_e(&mut self) -> Option<Expr> {
        let l = self.sum_e()?;
        let t = self.at().cloned();
        let Some(t) = t else { return Some(l) };
        if let Tok::Op(op, _) = &t {
            if ["=", "==", "!=", "<>", "<", "<=", ">", ">="].contains(&op.as_str()) {
                let op = op.clone();
                self.i += 1;
                let r = self.sum_e()?;
                return Some(Expr::Cmp(op, Box::new(l), Box::new(r)));
            }
        }
        if let Tok::Word(w, _) = &t {
            let wl = w.to_lowercase();
            if wl == "is" {
                self.i += 1;
                let neg = self.eat_word("not");
                if !self.eat_word("null") {
                    self.fail("syntax", None);
                    return None;
                }
                return Some(Expr::IsNull(Box::new(l), neg));
            }
            let mut neg = false;
            if wl == "not" {
                let nx = match self.toks.get(self.i + 1) {
                    Some(Tok::Word(x, _)) => x.to_lowercase(),
                    _ => String::new(),
                };
                if ["in", "like", "ilike", "contains", "startswith", "endswith", "between"].contains(&nx.as_str()) {
                    self.i += 1;
                    neg = true;
                } else {
                    return Some(l);
                }
            }
            let w2 = match self.at() {
                Some(Tok::Word(x, _)) => x.to_lowercase(),
                _ => return Some(l),
            };
            if w2 == "in" {
                self.i += 1;
                if !self.eat_op("(") {
                    self.fail("syntax", None);
                    return None;
                }
                let mut list = vec![self.sum_e()?];
                while self.eat_op(",") {
                    list.push(self.sum_e()?);
                }
                if !self.eat_op(")") {
                    self.fail("syntax", None);
                    return None;
                }
                return Some(Expr::In(Box::new(l), list, neg));
            }
            if w2 == "between" {
                self.i += 1;
                let a = self.sum_e()?;
                if !self.eat_word("and") {
                    self.fail("syntax", None);
                    return None;
                }
                let b = self.sum_e()?;
                return Some(Expr::Between(Box::new(l), Box::new(a), Box::new(b), neg));
            }
            if ["contains", "startswith", "endswith", "like", "ilike"].contains(&w2.as_str()) {
                self.i += 1;
                let r = self.sum_e()?;
                let op = if w2 == "ilike" { "like".to_string() } else { w2 };
                return Some(Expr::Like(op, Box::new(l), Box::new(r), neg));
            }
        }
        Some(l)
    }
    fn sum_e(&mut self) -> Option<Expr> {
        let mut a = self.prod_e()?;
        loop {
            if self.eat_op("+") {
                let r = self.prod_e()?;
                a = Expr::Arith('+', Box::new(a), Box::new(r));
            } else if self.eat_op("-") {
                let r = self.prod_e()?;
                a = Expr::Arith('-', Box::new(a), Box::new(r));
            } else {
                return Some(a);
            }
        }
    }
    fn prod_e(&mut self) -> Option<Expr> {
        let mut a = self.un_e()?;
        loop {
            if self.eat_op("*") {
                let r = self.un_e()?;
                a = Expr::Arith('*', Box::new(a), Box::new(r));
            } else if self.eat_op("/") {
                let r = self.un_e()?;
                a = Expr::Arith('/', Box::new(a), Box::new(r));
            } else {
                return Some(a);
            }
        }
    }
    fn un_e(&mut self) -> Option<Expr> {
        if self.eat_op("-") {
            let e = self.un_e()?;
            return Some(Expr::Neg(Box::new(e)));
        }
        self.atom()
    }
    fn atom(&mut self) -> Option<Expr> {
        let t = self.at().cloned();
        let Some(t) = t else {
            self.fail("syntax", None);
            return None;
        };
        match t {
            Tok::Op(op, _) if op == "(" => {
                self.i += 1;
                let e = self.or_e()?;
                if !self.eat_op(")") {
                    self.fail("syntax", None);
                    return None;
                }
                Some(e)
            }
            Tok::Num(v, _) => {
                self.i += 1;
                Some(Expr::Lit(crate::js::jnum(v)))
            }
            Tok::Str(v, _) => {
                self.i += 1;
                Some(Expr::Lit(Value::String(v)))
            }
            Tok::Word(w, _) => {
                let wl = w.to_lowercase();
                match wl.as_str() {
                    "true" => {
                        self.i += 1;
                        return Some(Expr::Lit(Value::Bool(true)));
                    }
                    "false" => {
                        self.i += 1;
                        return Some(Expr::Lit(Value::Bool(false)));
                    }
                    "null" => {
                        self.i += 1;
                        return Some(Expr::Lit(Value::Null));
                    }
                    _ => {}
                }
                if let Some(key) = wl.strip_prefix('$') {
                    let k: &'static str = match key {
                        "area" => "area",
                        "perimeter" => "perimeter",
                        "length" => "length",
                        "x" => "x",
                        "y" => "y",
                        "vertices" => "vertices",
                        _ => {
                            self.fail("geometry", Some(("name", w.clone())));
                            return None;
                        }
                    };
                    self.i += 1;
                    return Some(Expr::Geo(k));
                }
                // function call
                if let Some(Tok::Op(op, _)) = self.toks.get(self.i + 1)
                    && op == "("
                    && FUNCS.contains(&wl.as_str())
                {
                    self.i += 2;
                    let mut args: Vec<Expr> = Vec::new();
                    if !self.eat_op(")") {
                        args.push(self.or_e()?);
                        while self.eat_op(",") {
                            args.push(self.or_e()?);
                        }
                        if !self.eat_op(")") {
                            self.fail("syntax", None);
                            return None;
                        }
                    }
                    return Some(Expr::Call(wl, args));
                }
                if WORDOPS.contains(&wl.as_str()) && !self.fields.iter().any(|(l, _)| *l == wl) {
                    self.fail("syntax", None);
                    return None;
                }
                let found = self.fields.iter().find(|(l, _)| *l == wl).map(|(_, o)| o.clone());
                match found {
                    Some(nm) => {
                        self.i += 1;
                        Some(Expr::Field(nm))
                    }
                    None => {
                        self.fail("field", Some(("name", w.clone())));
                        None
                    }
                }
            }
            Tok::Id(v, _) => {
                let found = self.fields.iter().find(|(l, _)| *l == v.to_lowercase()).map(|(_, o)| o.clone());
                match found {
                    Some(nm) => {
                        self.i += 1;
                        Some(Expr::Field(nm))
                    }
                    None => {
                        self.fail("field", Some(("name", v)));
                        None
                    }
                }
            }
            _ => {
                self.fail("syntax", None);
                None
            }
        }
    }
}
const WORDOPS: [&str; 12] = ["contains", "startswith", "endswith", "like", "ilike", "is", "in", "not", "between", "and", "or", "null"];
const FUNCS: [&str; 24] = [
    "abs", "floor", "ceil", "sqrt", "round", "pow", "min", "max", "upper", "lower", "trim", "len", "substr", "left", "right", "replace",
    "concat", "coalesce", "if", "str", "num", "year", "month", "day",
];
fn tokenize(src: &str) -> Result<Vec<Tok>, usize> {
    let b: Vec<char> = src.chars().collect();
    let n = b.len();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < n {
        while i < n && b[i].is_whitespace() {
            i += 1;
        }
        if i >= n {
            break;
        }
        let at = i;
        let c = b[i];
        if c.is_ascii_digit() || (c == '.' && b.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let st = i;
            if c == '.' {
                i += 1;
            }
            while i < n && b[i].is_ascii_digit() {
                i += 1;
            }
            if i < n && b[i] == '.' {
                i += 1;
                while i < n && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < n && (b[i] == 'e' || b[i] == 'E') {
                let save = i;
                i += 1;
                if i < n && (b[i] == '+' || b[i] == '-') {
                    i += 1;
                }
                if i < n && b[i].is_ascii_digit() {
                    while i < n && b[i].is_ascii_digit() {
                        i += 1;
                    }
                } else {
                    i = save;
                }
            }
            let s: String = b[st..i].iter().collect();
            out.push(Tok::Num(s.parse::<f64>().unwrap_or(f64::NAN), at));
        } else if c == '\'' {
            i += 1;
            let mut s = String::new();
            loop {
                if i >= n {
                    return Err(at);
                }
                if b[i] == '\'' {
                    if b.get(i + 1) == Some(&'\'') {
                        s.push('\'');
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    s.push(b[i]);
                    i += 1;
                }
            }
            out.push(Tok::Str(s, at));
        } else if c == '"' {
            i += 1;
            let mut s = String::new();
            loop {
                if i >= n {
                    return Err(at);
                }
                if b[i] == '"' {
                    if b.get(i + 1) == Some(&'"') {
                        s.push('"');
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    s.push(b[i]);
                    i += 1;
                }
            }
            out.push(Tok::Id(s, at));
        } else if c == '[' {
            i += 1;
            let mut s = String::new();
            while i < n && b[i] != ']' {
                s.push(b[i]);
                i += 1;
            }
            if i >= n {
                return Err(at);
            }
            i += 1;
            out.push(Tok::Id(s, at));
        } else if c == '$' || c.is_ascii_alphabetic() || c == '_' {
            let st = i;
            if c == '$' {
                i += 1;
            }
            if i < n && (b[i].is_ascii_alphanumeric() || b[i] == '_' || b[i] == '$') {
                while i < n && (b[i].is_ascii_alphanumeric() || b[i] == '_' || b[i] == '.' || b[i] == '$') {
                    i += 1;
                }
            }
            let s: String = b[st..i].iter().collect();
            out.push(Tok::Word(s, at));
        } else {
            let two: String = b[i..(i + 2).min(n)].iter().collect();
            if ["<=", ">=", "<>", "!=", "=="].contains(&two.as_str()) {
                out.push(Tok::Op(two, at));
                i += 2;
            } else if "=<>+-*/(),".contains(c) {
                out.push(Tok::Op(c.to_string(), at));
                i += 1;
            } else {
                return Err(at);
            }
        }
    }
    Ok(out)
}
/// `parseQuery(text, fields)`: the expression test / value and its error.
pub fn parse_query(text: &str, fields: &Value) -> Query {
    let fv: Vec<(String, String)> = arr(Some(fields))
        .iter()
        .filter_map(|f| {
            let name = f.get("name").and_then(Value::as_str)?;
            Some((name.to_lowercase(), name.to_string()))
        })
        .collect();
    let err = |e: Value| Query { expr: None, error: Some(e), fields: fv.clone() };
    let toks = match tokenize(text) {
        Ok(t) => t,
        Err(pos) => return err(json!({ "code": "syntax", "pos": pos })),
    };
    if toks.is_empty() {
        return err(json!({ "code": "empty" }));
    }
    let mut p = Parser { toks, i: 0, fields: &fv, src_len: text.chars().count(), err: None };
    let e = p.or_e();
    if p.err.is_none() && p.i < p.toks.len() {
        p.fail("syntax", None);
    }
    if let Some(e) = p.err {
        return Query { expr: None, error: Some(e), fields: fv };
    }
    Query { expr: e, error: None, fields: fv }
}
pub fn select_where(layer: &Value, text: &str) -> Value {
    let q = parse_query(text, layer.get("fields").unwrap_or(&Value::Null));
    if let Some(e) = q.error() {
        return json!({ "error": e });
    }
    let mut indices = Vec::new();
    for (i, f) in arr(layer.get("features")).iter().enumerate() {
        if q.test(f) {
            indices.push(i);
        }
    }
    json!({ "indices": indices })
}
pub fn subset(layer: &Value, indices: &[usize], name: Option<&str>) -> Value {
    let features: Vec<Value> = indices
        .iter()
        .filter_map(|i| arr(layer.get("features")).get(*i))
        .map(|f| json!({ "g": f.get("g").cloned().unwrap_or(Value::Null), "p": Value::Object(plain(f.get("p"))) }))
        .collect();
    json!({ "name": name.unwrap_or_else(|| layer.get("name").and_then(Value::as_str).unwrap_or("")), "geom": layer.get("geom"), "fields": layer.get("fields").cloned().unwrap_or(Value::Array(Vec::new())), "features": features, "notes": [] })
}
pub fn buffer_geometry(g: &Value, dist: f64, quarter: usize) -> gp::Multi {
    match g.get("t").and_then(Value::as_str).unwrap_or("") {
        "pt" => {
            if dist > 0.0 {
                gp::buffer_point(&pos(&g["c"]), dist, quarter)
            } else {
                Vec::new()
            }
        }
        "ln" => {
            if dist > 0.0 {
                let parts: Vec<Vec<GPos>> = arr(g.get("c")).iter().map(|r| arr(Some(r)).iter().map(pos).collect()).collect();
                gp::buffer_line(&parts, dist, quarter)
            } else {
                Vec::new()
            }
        }
        _ => gp::buffer_multi(&to_multi(g), dist, quarter),
    }
}
pub fn buffer_layer(layer: &Value, dist: f64, quarter: usize, dissolve: bool, field: Option<&str>) -> Value {
    let fields = arr(layer.get("fields"));
    let fd = field.and_then(|f| fields.iter().find(|x| x.get("name").and_then(Value::as_str) == Some(f)));
    if field.is_some() && fd.is_none_or(|f| f.get("type").and_then(Value::as_str) != Some("number")) {
        return json!({ "error": { "code": "distfield", "name": field } });
    }
    if field.is_none() && !(dist.is_finite() && dist != 0.0) {
        return json!({ "error": { "code": "dist" } });
    }
    if field.is_none() && dist < 0.0 && layer.get("geom").and_then(Value::as_str) != Some("pg") {
        return json!({ "error": { "code": "negative" } });
    }
    let q = quarter.clamp(1, 32);
    let geom = layer.get("geom").and_then(Value::as_str).unwrap_or("").to_string();
    let mut skipped = 0u64;
    let mut empty = 0u64;
    let mut out_features: Vec<Value> = Vec::new();
    let mut cache: Vec<(gp::Multi, Map<String, Value>, f64)> = Vec::new();
    for f in arr(layer.get("features")) {
        let d = match field {
            Some(fld) => f.get("p").and_then(|p| p.get(fld)).and_then(Value::as_f64),
            None => Some(dist),
        };
        let Some(d) = d.filter(|x| x.is_finite() && *x != 0.0 && !(*x < 0.0 && geom != "pg")) else {
            skipped += 1;
            continue;
        };
        let g = f.get("g").cloned().unwrap_or(Value::Null);
        if verts(Some(&g)) > MAX_VERTS {
            skipped += 1;
            continue;
        }
        let m = buffer_geometry(&g, d, q);
        if m.is_empty() {
            empty += 1;
            continue;
        }
        cache.push((m, plain(f.get("p")), d));
        if !dissolve {
            out_features.push(Value::Null);
        }
    }
    let mut notes: Vec<Value> = Vec::new();
    if skipped > 0 {
        notes.push(json!({ "code": "skipped", "n": skipped }));
    }
    if empty > 0 {
        notes.push(json!({ "code": "vanished", "n": empty }));
    }
    if dissolve {
        let all: Vec<gp::Multi> = cache.iter().map(|(m, _, _)| m.clone()).collect();
        let m = gp::union_all(&all);
        let mut p = Map::new();
        p.insert("COUNT".into(), json!(cache.len() as u64));
        let features =
            if m.is_empty() { Vec::new() } else { vec![json!({ "g": { "t": "pg", "c": multi_json(&m) }, "p": Value::Object(p) })] };
        return json!({ "name": layer.get("name"), "geom": "pg", "fields": [{ "name": "COUNT", "type": "number" }], "features": features, "notes": notes });
    }
    let mut fields_out: Vec<Value> = fields.to_vec();
    let dn = fresh_name(&fields_out, "BUFF_DIST");
    fields_out.push(json!({ "name": dn, "type": "number" }));
    let features: Vec<Value> = cache
        .into_iter()
        .map(|(m, mut p, d)| {
            p.insert(dn.clone(), crate::js::jnum(d));
            json!({ "g": { "t": "pg", "c": multi_json(&m) }, "p": Value::Object(p) })
        })
        .collect();
    json!({ "name": layer.get("name"), "geom": "pg", "fields": fields_out, "features": features, "notes": notes })
}
fn merged_fields(a_fields: &[Value], b_fields: &[Value]) -> (Vec<Value>, Vec<(String, String)>) {
    let mut fields: Vec<Value> = a_fields.to_vec();
    let mut map = Vec::new();
    for f in b_fields {
        let n = fresh_name(&fields, f.get("name").and_then(Value::as_str).unwrap_or(""));
        fields.push(json!({ "name": n, "type": f.get("type").cloned().unwrap_or(Value::Null) }));
        map.push((f.get("name").and_then(Value::as_str).unwrap_or("").to_string(), n));
    }
    (fields, map)
}
pub fn overlay(a: &Value, b: &Value, op: &str, keep_all: bool) -> Value {
    if !["intersect", "union", "erase"].contains(&op) {
        return json!({ "error": { "code": "op" } });
    }
    let bgeom = b.get("geom").and_then(Value::as_str).unwrap_or("");
    let ageom = a.get("geom").and_then(Value::as_str).unwrap_or("");
    if bgeom != "pg" {
        return json!({ "error": { "code": "needpoly", "which": "b" } });
    }
    if op != "intersect" && ageom != "pg" {
        return json!({ "error": { "code": "needpoly", "which": "a" } });
    }
    let a_feats = arr(a.get("features")).to_vec();
    let b_feats = arr(b.get("features")).to_vec();
    if (a_feats.len() * b_feats.len()) as f64 > MAX_PAIRS * 25.0 {
        return json!({ "error": { "code": "toobig" } });
    }
    let (fields, map) = merged_fields(arr(a.get("fields")), arr(b.get("fields")));
    let min_area = 1e-9;
    let mut out: Vec<(Value, Map<String, Value>)> = Vec::new();
    let mut dropped = 0u64;
    let b_boxes: Vec<BB> = b_feats.iter().map(|f| bbox(f.get("g"))).collect();
    let b_multi: Vec<gp::Multi> = b_feats.iter().map(|f| to_multi(f.get("g").unwrap_or(&Value::Null))).collect();
    for af in &a_feats {
        let Some(ag) = af.get("g").filter(|g| !g.is_null()) else { continue };
        let bb = bbox(Some(ag));
        let cand: Vec<usize> = (0..b_feats.len()).filter(|j| near(b_boxes[*j], bb, 0.0)).collect();
        if op == "erase" {
            let mut m = to_multi(ag);
            if !cand.is_empty() {
                let all = gp::union_all(&cand.iter().map(|j| b_multi[*j].clone()).collect::<Vec<_>>());
                m = gp::difference(&m, &all);
            }
            if m.is_empty() || gp::area(&m) <= min_area {
                dropped += 1;
                continue;
            }
            out.push((json!({ "t": "pg", "c": multi_json(&m) }), plain(af.get("p"))));
            continue;
        }
        let atype = ag.get("t").and_then(Value::as_str).unwrap_or("");
        let mut rest: Option<gp::Multi> = if atype == "pg" { Some(to_multi(ag)) } else { None };
        for &j in &cand {
            let bg = b_feats[j].get("g").cloned().unwrap_or(Value::Null);
            let piece: Option<Value> = if atype == "pg" {
                let m = gp::intersect(&to_multi(ag), &b_multi[j]);
                if !m.is_empty() && gp::area(&m) > min_area { Some(json!({ "t": "pg", "c": multi_json(&m) })) } else { None }
            } else if atype == "pt" {
                if geom_within(ag, &bg) { Some(ag.clone()) } else { None }
            } else {
                let parts: Vec<Vec<GPos>> = arr(ag.get("c")).iter().map(|r| arr(Some(r)).iter().map(pos).collect()).collect();
                let r = gp::clip_line(&parts, &b_multi[j]);
                if !r.inside.is_empty() {
                    Some(
                        json!({ "t": "ln", "c": Value::Array(r.inside.iter().map(|q| Value::Array(q.iter().map(|v| json!(v)).collect())).collect()) }),
                    )
                } else {
                    None
                }
            };
            if let Some(piece) = piece {
                let mut p = plain(af.get("p"));
                for (orig, renamed) in &map {
                    p.insert(renamed.clone(), b_feats[j].get("p").and_then(|bp| bp.get(orig)).cloned().unwrap_or(Value::Null));
                }
                out.push((piece, p));
            }
        }
        if op == "union"
            && let Some(rm) = rest.take()
        {
            let rest = if cand.is_empty() {
                rm
            } else {
                let all = gp::union_all(&cand.iter().map(|j| b_multi[*j].clone()).collect::<Vec<_>>());
                gp::difference(&rm, &all)
            };
            if !rest.is_empty() && gp::area(&rest) > min_area {
                out.push((json!({ "t": "pg", "c": multi_json(&rest) }), plain(af.get("p"))));
            }
        }
    }
    if op == "union" {
        let a_boxes: Vec<BB> = a_feats.iter().map(|f| bbox(f.get("g"))).collect();
        let a_multi: Vec<gp::Multi> = a_feats.iter().map(|f| to_multi(f.get("g").unwrap_or(&Value::Null))).collect();
        for bf in &b_feats {
            let Some(bg) = bf.get("g").filter(|g| !g.is_null()) else { continue };
            let bb = bbox(Some(bg));
            let cand: Vec<usize> = (0..a_feats.len()).filter(|j| near(a_boxes[*j], bb, 0.0)).collect();
            let joined = merge_b_props(bf, &map, &fields);
            let rest = if cand.is_empty() {
                to_multi(bg)
            } else {
                let all = gp::union_all(&cand.iter().map(|j| a_multi[*j].clone()).collect::<Vec<_>>());
                gp::difference(&to_multi(bg), &all)
            };
            if !rest.is_empty() && gp::area(&rest) > min_area {
                out.push((json!({ "t": "pg", "c": multi_json(&rest) }), joined));
            }
        }
    }
    let mut notes: Vec<Value> = Vec::new();
    if dropped > 0 {
        notes.push(json!({ "code": "erased", "n": dropped }));
    }
    let fields_out = if op == "erase" { arr(a.get("fields")).to_vec() } else { fields };
    let feats: Vec<Value> = out
        .into_iter()
        .map(|(g, mut p)| {
            if op != "erase" {
                for f in &fields_out {
                    let n = f.get("name").and_then(Value::as_str).unwrap_or("");
                    if !p.contains_key(n) {
                        p.insert(n.to_string(), Value::Null);
                    }
                }
            }
            json!({ "g": g, "p": Value::Object(p) })
        })
        .collect();
    let _ = keep_all;
    json!({ "name": a.get("name"), "geom": if op == "intersect" { a.get("geom").cloned().unwrap_or(Value::Null) } else { json!("pg") }, "fields": fields_out, "features": feats, "notes": notes })
}
fn merge_b_props(bf: &Value, map: &[(String, String)], fields: &[Value]) -> Map<String, Value> {
    let mut p = Map::new();
    for f in fields {
        if let Some(n) = f.get("name").and_then(Value::as_str) {
            p.insert(n.to_string(), Value::Null);
        }
    }
    for (orig, renamed) in map {
        p.insert(renamed.clone(), bf.get("p").and_then(|bp| bp.get(orig)).cloned().unwrap_or(Value::Null));
    }
    p
}
pub fn dissolve(layer: &Value, field: Option<&str>) -> Value {
    if layer.get("geom").and_then(Value::as_str) != Some("pg") {
        return json!({ "error": { "code": "needpoly", "which": "a" } });
    }
    let fields = arr(layer.get("fields"));
    let fd = field.and_then(|f| fields.iter().find(|x| x.get("name").and_then(Value::as_str) == Some(f)));
    if field.is_some() && fd.is_none() {
        return json!({ "error": { "code": "field", "name": field } });
    }
    let mut groups: Vec<(String, Vec<gp::Multi>)> = Vec::new();
    for f in arr(layer.get("features")) {
        let Some(g) = f.get("g").filter(|g| !g.is_null()) else { continue };
        let key = match field {
            Some(fld) => match f.get("p").and_then(|p| p.get(fld)) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) if s.is_empty() => String::new(),
                Some(v) => crate::js::to_js_string(v),
            },
            None => String::new(),
        };
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, l)) => l.push(to_multi(g)),
            None => groups.push((key, vec![to_multi(g)])),
        }
    }
    let mut out_fields: Vec<Value> = Vec::new();
    if let Some(f) = fd {
        out_fields.push(f.clone());
    }
    out_fields.push(json!({ "name": "COUNT", "type": "number" }));
    out_fields.push(json!({ "name": "AREA", "type": "number" }));
    let mut features: Vec<Value> = Vec::new();
    for (key, list) in &groups {
        let m = gp::union_all(list);
        let mut p = Map::new();
        if let Some(f) = fd {
            let n = f.get("name").and_then(Value::as_str).unwrap_or("");
            p.insert(n.to_string(), if key.is_empty() { Value::Null } else { Value::String(key.clone()) });
        }
        p.insert("COUNT".into(), json!(list.len() as u64));
        p.insert("AREA".into(), crate::js::jnum(gp::area(&m)));
        features.push(json!({ "g": { "t": "pg", "c": multi_json(&m) }, "p": Value::Object(p) }));
    }
    json!({ "name": layer.get("name"), "geom": "pg", "fields": out_fields, "features": features, "notes": [] })
}
pub fn spatial_join(
    target: &Value,
    source: &Value,
    relation: &str,
    distance: f64,
    mode: &str,
    pick: Option<&[String]>,
    keep: bool,
) -> Value {
    if !["intersects", "within", "contains", "nearest", "within-distance"].contains(&relation) {
        return json!({ "error": { "code": "relation" } });
    }
    if relation == "within" && source.get("geom").and_then(Value::as_str) != Some("pg") {
        return json!({ "error": { "code": "needpoly", "which": "b" } });
    }
    if relation == "contains" && target.get("geom").and_then(Value::as_str) != Some("pg") {
        return json!({ "error": { "code": "needpoly", "which": "a" } });
    }
    if (relation == "within-distance" || (relation == "nearest" && distance != 0.0)) && !(distance >= 0.0) {
        return json!({ "error": { "code": "dist" } });
    }
    if relation == "within-distance" && !(distance > 0.0) {
        return json!({ "error": { "code": "dist" } });
    }
    let tf_feats = arr(target.get("features")).to_vec();
    let sf_feats = arr(source.get("features")).to_vec();
    if (tf_feats.len() * sf_feats.len()) as f64 > MAX_PAIRS {
        return json!({ "error": { "code": "toobig" } });
    }
    let src_fields: Vec<Value> = arr(source.get("fields"))
        .iter()
        .filter(|f| pick.is_none_or(|p| f.get("name").and_then(Value::as_str).is_some_and(|n| p.iter().any(|x| x == n))))
        .cloned()
        .collect();
    let mut out_fields: Vec<Value> = arr(target.get("fields")).to_vec();
    let reach = if relation == "nearest" {
        if distance != 0.0 { distance } else { f64::INFINITY }
    } else if relation == "within-distance" {
        distance
    } else {
        1e-9
    };
    let s_boxes: Vec<BB> = sf_feats.iter().map(|f| bbox(f.get("g"))).collect();
    let mut matches: Vec<Vec<(usize, f64)>> = Vec::new();
    for tf in &tf_feats {
        let Some(tg) = tf.get("g").filter(|g| !g.is_null()) else {
            matches.push(Vec::new());
            continue;
        };
        let bb = bbox(Some(tg));
        let cand: Vec<usize> = if reach.is_infinite() {
            (0..sf_feats.len()).collect()
        } else {
            (0..sf_feats.len()).filter(|j| near(s_boxes[*j], bb, reach)).collect()
        };
        let mut hits: Vec<(usize, f64)> = Vec::new();
        for j in cand {
            let Some(sg) = sf_feats.get(j).and_then(|f| f.get("g")).filter(|g| !g.is_null()) else { continue };
            let d = match relation {
                "intersects" => {
                    if geom_distance(tg, sg) <= 1e-9 {
                        Some(0.0)
                    } else {
                        None
                    }
                }
                "within" => {
                    if geom_within(tg, sg) {
                        Some(0.0)
                    } else {
                        None
                    }
                }
                "contains" => {
                    if geom_within(sg, tg) {
                        Some(0.0)
                    } else {
                        None
                    }
                }
                _ => {
                    let d = geom_distance(tg, sg);
                    if relation == "nearest" {
                        if d <= reach { Some(d) } else { None }
                    } else if d <= distance {
                        Some(d)
                    } else {
                        None
                    }
                }
            };
            if let Some(d) = d {
                hits.push((j, d));
            }
        }
        hits.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&b.0)));
        if relation == "nearest" {
            hits.truncate(1);
        }
        matches.push(hits);
    }
    let mut joined_fields_plan: Vec<(String, String, usize)> = Vec::new(); // (orig, new, index in out_fields)
    let mut stat_plan: Vec<(String, Vec<String>)> = Vec::new();
    let count_name;
    let mut dist_name: Option<String> = None;
    if mode == "summary" {
        count_name = fresh_name(&out_fields, "COUNT");
        out_fields.push(json!({ "name": count_name, "type": "number" }));
        for f in &src_fields {
            if f.get("type").and_then(Value::as_str) != Some("number") {
                continue;
            }
            let orig = f.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let mut names = Vec::new();
            for s in ["SUM", "MEAN", "MIN", "MAX"] {
                let n = fresh_name(&out_fields, &format!("{s}_{orig}"));
                out_fields.push(json!({ "name": n, "type": "number" }));
                names.push(n);
            }
            stat_plan.push((orig, names));
        }
        if relation == "nearest" {
            let n = fresh_name(&out_fields, "DISTANCE");
            out_fields.push(json!({ "name": n, "type": "number" }));
            dist_name = Some(n);
        }
    } else {
        for f in &src_fields {
            let n = fresh_name(&out_fields, f.get("name").and_then(Value::as_str).unwrap_or(""));
            out_fields.push(json!({ "name": n, "type": f.get("type").cloned().unwrap_or(Value::Null) }));
            joined_fields_plan.push((f.get("name").and_then(Value::as_str).unwrap_or("").to_string(), n, 0));
        }
        if relation == "nearest" {
            let n = fresh_name(&out_fields, "DISTANCE");
            out_fields.push(json!({ "name": n, "type": "number" }));
            dist_name = Some(n);
        }
        count_name = fresh_name(&out_fields, "JOIN_COUNT");
        out_fields.push(json!({ "name": count_name, "type": "number" }));
    }
    let mut features: Vec<Value> = Vec::new();
    let mut unmatched = 0u64;
    for (i, tf) in tf_feats.iter().enumerate() {
        let hits = matches.get(i).cloned().unwrap_or_default();
        if hits.is_empty() {
            unmatched += 1;
        }
        if hits.is_empty() && !keep {
            continue;
        }
        let mut p = plain(tf.get("p"));
        if mode == "summary" {
            p.insert(count_name.clone(), json!(hits.len() as u64));
            for (orig, names) in &stat_plan {
                let vals: Vec<f64> = hits
                    .iter()
                    .filter_map(|(j, _)| {
                        sf_feats
                            .get(*j)
                            .and_then(|f| f.get("p"))
                            .and_then(|p| p.get(orig))
                            .and_then(Value::as_f64)
                            .filter(|x| x.is_finite())
                    })
                    .collect();
                if let Some(chunk) = names.chunks(4).next() {
                    let (s, m, lo, hi) = (&chunk[0], &chunk[1], &chunk[2], &chunk[3]);
                    p.insert(s.clone(), if vals.is_empty() { Value::Null } else { crate::js::jnum(vals.iter().sum()) });
                    p.insert(
                        m.clone(),
                        if vals.is_empty() { Value::Null } else { crate::js::jnum(vals.iter().sum::<f64>() / vals.len() as f64) },
                    );
                    p.insert(
                        lo.clone(),
                        if vals.is_empty() { Value::Null } else { crate::js::jnum(vals.iter().copied().fold(f64::INFINITY, f64::min)) },
                    );
                    p.insert(
                        hi.clone(),
                        if vals.is_empty() { Value::Null } else { crate::js::jnum(vals.iter().copied().fold(f64::NEG_INFINITY, f64::max)) },
                    );
                }
            }
            if let Some(dn) = &dist_name {
                p.insert(dn.clone(), hits.first().map(|(_, d)| crate::js::jnum(*d)).unwrap_or(Value::Null));
            }
        } else {
            for (_, n, _) in &joined_fields_plan {
                p.insert(n.clone(), Value::Null);
            }
            if let Some(dn) = &dist_name {
                p.insert(dn.clone(), Value::Null);
            }
            p.insert(count_name.clone(), json!(hits.len() as u64));
            if let Some((j, d)) = hits.first() {
                for (orig, n, _) in &joined_fields_plan {
                    let v = sf_feats.get(*j).and_then(|f| f.get("p")).and_then(|p| p.get(orig)).cloned().unwrap_or(Value::Null);
                    p.insert(n.clone(), v);
                }
                if let Some(dn) = &dist_name {
                    p.insert(dn.clone(), crate::js::jnum(*d));
                }
            }
        }
        features.push(json!({ "g": tf.get("g").cloned().unwrap_or(Value::Null), "p": Value::Object(p) }));
    }
    let mut notes: Vec<Value> = Vec::new();
    if unmatched > 0 {
        notes.push(json!({ "code": if keep { "unmatched" } else { "dropped" }, "n": unmatched }));
    }
    if relation == "nearest" && distance == 0.0 && sf_feats.is_empty() {
        notes.push(json!({ "code": "emptysource" }));
    }
    json!({ "name": target.get("name"), "geom": target.get("geom"), "fields": out_fields, "features": features, "notes": notes })
}
