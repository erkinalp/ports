//! hatch-gradient.js (1.0 ORS.7, VX.4): gradient fills. A gradient fill is a solid hatch that also carries the gradient as
//! extended data `CADCRAFT_GRAD` (JSON in 1000 strings); its own colour is the first colour. The model code here is pure:
//! the data, its cleaning, the picture (`gradient_fill`, `gradient_bands`), the DWG record and the DXF groups.
//! Not ported: `paintGradient` (a canvas context) and `askGradient` (the command-line questions, a command).
//! The JSON key order of `JSON.stringify` is kept (n, a, c, o, t, c1, c2, s, f, ax, rad) so stored data is byte-equal.

// Indices below are into arrays whose length the code has just fixed (3 colour channels, stop lists checked non-empty, `chunks_exact(2)`).
#![allow(clippy::indexing_slicing)]

use crate::jsmath::JsMath;
use cc_cad::i18n::Catalog;
use cc_cad::js::{self, num_to_string, to_js_string, truthy};
use serde_json::{Map, Value, json};

pub const GRAD_APP: &str = "CADCRAFT_GRAD";
pub const GRAD_NAMES: [&str; 9] =
    ["LINEAR", "CYLINDER", "INVCYLINDER", "SPHERICAL", "INVSPHERICAL", "HEMISPHERICAL", "INVHEMISPHERICAL", "CURVED", "INVCURVED"];
pub const MAX_STOPS: usize = 16;

/// One colour stop; `opacity` `None` is 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub at: f64,
    pub color: String,
    pub opacity: Option<f64>,
}
/// Radial centre, focus (fractions of the box) and radius (fraction of the half-diagonal).
#[derive(Clone, Debug, PartialEq)]
pub struct Rad {
    pub cx: f64,
    pub cy: f64,
    pub fx: f64,
    pub fy: f64,
    pub r: f64,
}
/// The stored gradient (`cleanGradient` form).
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub n: String,
    pub a: f64,
    pub c: u8,
    pub o: u8,
    pub t: f64,
    pub c1: String,
    pub c2: String,
    pub s: Option<Vec<Stop>>,
    pub f: Option<String>,
    pub ax: Option<[f64; 4]>,
    pub rad: Option<Rad>,
}
impl Default for Gradient {
    /// `DEFAULT_GRADIENT`.
    fn default() -> Self {
        Gradient {
            n: "LINEAR".into(),
            a: 0.0,
            c: 1,
            o: 0,
            t: 1.0,
            c1: "#0000ff".into(),
            c2: "#ffff00".into(),
            s: None,
            f: None,
            ax: None,
            rad: None,
        }
    }
}
/// What Properties and the gradient questions change (`patchGradient`'s patch).
#[derive(Clone, Debug, Default)]
pub struct GradPatch {
    pub n: Option<String>,
    pub a: Option<f64>,
    pub c: Option<u8>,
    pub o: Option<u8>,
    pub t: Option<f64>,
    pub c1: Option<String>,
    pub c2: Option<String>,
}

fn fin(v: Option<&Value>) -> Option<f64> {
    js::finite(v)
}
fn is_hex(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
}
fn r4(v: f64) -> f64 {
    js::round(v * 1e4) / 1e4
}
fn clamp01(v: f64) -> f64 {
    js::max(0.0, js::min(1.0, v))
}

// ---------------------------------------------------------------------------
// colours

/// A colour index (1-255) as '#rrggbb'.
pub fn aci_hex(i: i64) -> String {
    let base = match i {
        1 => Some("#ff0000"),
        2 => Some("#ffff00"),
        3 => Some("#00ff00"),
        4 => Some("#00ffff"),
        5 => Some("#0000ff"),
        6 => Some("#ff00ff"),
        7 => Some("#ffffff"),
        8 => Some("#808080"),
        9 => Some("#c0c0c0"),
        _ => None,
    };
    if let Some(b) = base {
        return b.into();
    }
    if (250..=255).contains(&i) {
        return ["#333333", "#505050", "#696969", "#828282", "#bebebe", "#ffffff"][(i - 250) as usize % 6].into();
    }
    if !(10..=249).contains(&i) {
        return "#ffffff".into();
    }
    let h = (((i - 10) / 10) * 15) as f64;
    let j = ((i - 10) % 10) as usize;
    let shade = [255.0, 165.0, 127.0, 76.0, 38.0][(j >> 1) % 5];
    let sat = if j.is_multiple_of(2) { 1.0 } else { 0.5 };
    let f = |n: f64| {
        let k = (n + h / 60.0) % 6.0;
        1.0 - sat * js::max(0.0, js::min(js::min(k, 4.0 - k), 1.0))
    };
    let mut out = String::from("#");
    for x in [f(5.0), f(3.0), f(1.0)] {
        let c = (x * 255.0 + 1e-9).floor();
        let v = if shade == 255.0 { c } else { js::round(c * shade / 255.0) };
        out.push_str(&format!("{:02x}", v as i64));
    }
    out
}
fn rgb_of(hex: &str) -> [f64; 3] {
    let p = |a: usize| hex.get(a..a + 2).and_then(|s| u8::from_str_radix(s, 16).ok()).map_or(f64::NAN, f64::from);
    [p(1), p(3), p(5)]
}
fn hex_of(r: f64, g: f64, b: f64) -> String {
    let mut out = String::from("#");
    for v in [r, g, b] {
        let x = js::max(0.0, js::min(255.0, js::round(v)));
        out.push_str(&format!("{:02x}", if x.is_nan() { 0 } else { x as i64 }));
    }
    out
}
fn mix_hex(a: &str, b: &str, k: f64) -> String {
    let (p, q) = (rgb_of(a), rgb_of(b));
    hex_of(p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k, p[2] + (q[2] - p[2]) * k)
}

/// What a person may type for a colour: 1-255 (the colour index), r,g,b (0-255 each), #rrggbb, or a name.
pub fn parse_grad_color(text: &str) -> Option<String> {
    let s = js::trim(text).to_lowercase();
    if is_hex(&s) {
        return Some(s);
    }
    match s.as_str() {
        "red" => return parse_grad_color("1"),
        "yellow" => return parse_grad_color("2"),
        "green" => return parse_grad_color("3"),
        "cyan" => return parse_grad_color("4"),
        "blue" => return parse_grad_color("5"),
        "magenta" => return parse_grad_color("6"),
        "white" => return parse_grad_color("7"),
        "black" => return Some("#000000".into()),
        "gray" | "grey" => return parse_grad_color("8"),
        _ => {}
    }
    let digits = |p: &str| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = s.split(',').map(js::trim).collect();
    if parts.len() == 3 && parts.iter().all(|p| digits(p)) {
        let v: Vec<f64> = parts.iter().filter_map(|p| p.parse::<f64>().ok()).collect();
        if v.len() == 3 && v.iter().all(|x| *x <= 255.0) {
            return Some(hex_of(v[0], v[1], v[2]));
        }
    }
    if digits(&s) {
        let n: i64 = s.parse().ok()?;
        if (1..=255).contains(&n) {
            return Some(aci_hex(n));
        }
    }
    None
}

/// The two colours a gradient runs between.
pub fn gradient_colors(g: &Gradient) -> [String; 2] {
    if g.o == 0 {
        return [g.c1.clone(), g.c2.clone()];
    }
    let k = clamp01(if g.t.is_finite() { g.t } else { 1.0 });
    let second = if k <= 0.5 { mix_hex("#000000", &g.c1, k * 2.0) } else { mix_hex(&g.c1, "#ffffff", (k - 0.5) * 2.0) };
    [g.c1.clone(), second]
}

// ---------------------------------------------------------------------------
// the data on the hatch

fn hex6(c: Option<&Value>) -> Option<String> {
    let s = match c {
        None | Some(Value::Null) => String::new(),
        Some(v) => js::trim(&to_js_string(v)).to_lowercase(),
    };
    if is_hex(&s) {
        return Some(s);
    }
    let b: Vec<char> = s.chars().collect();
    if b.len() == 4 && b[0] == '#' && b[1..].iter().all(char::is_ascii_hexdigit) {
        return Some(format!("#{0}{0}{1}{1}{2}{2}", b[1], b[2], b[3]));
    }
    None
}

/// Color stops, as [{ at, color, opacity? }] or [[at, color, opacity?]] -> ascending, 2 to 16 of them; else None.
pub fn clean_stops(list: Option<&Value>) -> Option<Vec<Stop>> {
    let arr = list?.as_array()?;
    if arr.len() < 2 || arr.len() > MAX_STOPS {
        return None;
    }
    let mut out: Vec<Stop> = Vec::new();
    for x in arr {
        let (at, color, op) = match x {
            Value::Array(a) => (a.first(), a.get(1), a.get(2)),
            Value::Object(m) => (m.get("at"), m.get("color"), m.get("opacity")),
            _ => (None, None, None),
        };
        let at = fin(at)?;
        let color = hex6(color)?;
        let op = match op {
            None | Some(Value::Null) => None,
            Some(v) => Some(fin(Some(v))?),
        };
        let o = op.map_or(1.0, clamp01);
        let at = r4(clamp01(at));
        out.push(Stop { at, color, opacity: if o >= 1.0 { None } else { Some(r4(o)) } });
    }
    out.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap_or(std::cmp::Ordering::Equal)); // stable
    Some(out)
}
/// The stops as the API gives them: [{ at, color, opacity }].
pub fn stops_of(g: &Gradient) -> Option<Value> {
    g.s.as_ref()
        .map(|s| Value::Array(s.iter().map(|x| json!({"at": x.at, "color": x.color, "opacity": x.opacity.unwrap_or(1.0)})).collect()))
}
fn unit(v: Option<&Value>, d: f64) -> f64 {
    fin(v).map_or(d, r4)
}
fn first_defined<'a>(m: &'a Map<String, Value>, a: &str, b: &str) -> Option<&'a Value> {
    match m.get(a) {
        None | Some(Value::Null) => m.get(b),
        v => v,
    }
}

/// `cleanGradient`: any JSON object -> the stored gradient, or None.
pub fn clean_gradient(o: &Value) -> Option<Gradient> {
    let m = o.as_object()?;
    let s = if truthy(m.get("o")) { None } else { clean_stops(first_defined(m, "s", "stops")) };
    if let Some(s) = s {
        let radial = first_defined(m, "f", "form").and_then(Value::as_str) == Some("radial");
        let (first, last) = (s[0].color.clone(), s[s.len() - 1].color.clone());
        let mut g = Gradient {
            n: if radial { "SPHERICAL" } else { "LINEAR" }.into(),
            a: fin(m.get("a")).unwrap_or(0.0),
            c: 1,
            o: 0,
            t: 1.0,
            c1: if radial { last.clone() } else { first.clone() },
            c2: if radial { first } else { last },
            s: Some(s),
            f: Some(if radial { "radial" } else { "linear" }.into()),
            ax: None,
            rad: None,
        };
        if let Some(Value::Array(ax)) = m.get("ax")
            && ax.len() == 4
        {
            let v: Vec<f64> = ax.iter().filter_map(|x| fin(Some(x))).collect();
            if v.len() == 4 && ((v[2] - v[0]).abs() > 1e-9 || (v[3] - v[1]).abs() > 1e-9) {
                g.ax = Some([r4(v[0]), r4(v[1]), r4(v[2]), r4(v[3])]);
            }
        }
        if radial && let Some(Value::Object(r)) = m.get("rad") {
            let cx = unit(r.get("cx"), 0.5);
            let cy = unit(r.get("cy"), 0.5);
            let rr = fin(r.get("r")).filter(|x| *x > 0.0).map_or(1.0, r4);
            g.rad = Some(Rad { cx, cy, fx: unit(r.get("fx"), cx), fy: unit(r.get("fy"), cy), r: rr });
        }
        return Some(g);
    }
    let n = match m.get("n") {
        Some(v) if truthy(Some(v)) => to_js_string(v).to_uppercase(),
        _ => String::new(),
    };
    let c1s = match m.get("c1") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    if !GRAD_NAMES.contains(&n.as_str()) || !is_hex(&c1s) {
        return None;
    }
    let c2s = match m.get("c2") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    let c2 = if is_hex(&c2s) { c2s.to_lowercase() } else { "#ffffff".into() };
    let c0 = matches!(m.get("c"), Some(Value::Bool(false))) || matches!(m.get("c"), Some(Value::Number(x)) if x.as_f64() == Some(0.0));
    Some(Gradient {
        n,
        a: fin(m.get("a")).unwrap_or(0.0),
        c: if c0 { 0 } else { 1 },
        o: u8::from(truthy(m.get("o"))),
        t: fin(m.get("t")).map_or(1.0, clamp01),
        c1: c1s.to_lowercase(),
        c2,
        s: None,
        f: None,
        ax: None,
        rad: None,
    })
}

/// The gradient as a JSON value, keys in `JSON.stringify` order.
pub fn to_value(g: &Gradient) -> Value {
    let mut m = Map::new();
    m.insert("n".into(), json!(g.n));
    m.insert("a".into(), json!(g.a));
    m.insert("c".into(), json!(g.c));
    m.insert("o".into(), json!(g.o));
    m.insert("t".into(), json!(g.t));
    m.insert("c1".into(), json!(g.c1));
    m.insert("c2".into(), json!(g.c2));
    if let Some(s) = &g.s {
        let rows = s.iter().map(|x| if let Some(op) = x.opacity { json!([x.at, x.color, op]) } else { json!([x.at, x.color]) });
        m.insert("s".into(), Value::Array(rows.collect()));
    }
    if let Some(f) = &g.f {
        m.insert("f".into(), json!(f));
    }
    if let Some(ax) = &g.ax {
        m.insert("ax".into(), json!(ax));
    }
    if let Some(r) = &g.rad {
        m.insert("rad".into(), json!({"cx": r.cx, "cy": r.cy, "fx": r.fx, "fy": r.fy, "r": r.r}));
    }
    Value::Object(m)
}
fn json_num(out: &mut String, x: f64) {
    out.push_str(&if x.is_finite() { num_to_string(x) } else { "null".into() });
}
/// `JSON.stringify(g)` (numbers as JavaScript prints them).
pub fn to_json(g: &Gradient) -> String {
    let mut o = String::from("{");
    o.push_str(&format!("\"n\":\"{}\",\"a\":", g.n));
    json_num(&mut o, g.a);
    o.push_str(&format!(",\"c\":{},\"o\":{},\"t\":", g.c, g.o));
    json_num(&mut o, g.t);
    o.push_str(&format!(",\"c1\":\"{}\",\"c2\":\"{}\"", g.c1, g.c2));
    if let Some(s) = &g.s {
        o.push_str(",\"s\":[");
        for (i, x) in s.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            o.push('[');
            json_num(&mut o, x.at);
            o.push_str(&format!(",\"{}\"", x.color));
            if let Some(op) = x.opacity {
                o.push(',');
                json_num(&mut o, op);
            }
            o.push(']');
        }
        o.push(']');
    }
    if let Some(f) = &g.f {
        o.push_str(&format!(",\"f\":\"{f}\""));
    }
    if let Some(ax) = &g.ax {
        o.push_str(",\"ax\":[");
        for (i, v) in ax.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            json_num(&mut o, *v);
        }
        o.push(']');
    }
    if let Some(r) = &g.rad {
        o.push_str(",\"rad\":{");
        for (i, (k, v)) in [("cx", r.cx), ("cy", r.cy), ("fx", r.fx), ("fy", r.fy), ("r", r.r)].iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            o.push_str(&format!("\"{k}\":"));
            json_num(&mut o, *v);
        }
        o.push('}');
    }
    o.push('}');
    o
}

/// A patch applied to a gradient (`patchGradient`). With stops it keeps them (c1 / c2 edit the first / last stop; radial the other way).
pub fn patch_gradient(g: &Gradient, patch: &GradPatch) -> Gradient {
    let spread = |mut base: Gradient, p: &GradPatch| {
        if let Some(v) = &p.n {
            base.n = v.clone();
        }
        if let Some(v) = p.a {
            base.a = v;
        }
        if let Some(v) = p.c {
            base.c = v;
        }
        if let Some(v) = p.o {
            base.o = v;
        }
        if let Some(v) = p.t {
            base.t = v;
        }
        if let Some(v) = &p.c1 {
            base.c1 = v.clone();
        }
        if let Some(v) = &p.c2 {
            base.c2 = v.clone();
        }
        base
    };
    let Some(stops) = &g.s else { return spread(g.clone(), patch) };
    let radial = g.f.as_deref() == Some("radial");
    if (patch.o.is_some_and(|v| v != 0) && g.o == 0) || patch.n.as_ref().is_some_and(|n| *n != g.n) {
        let two = Gradient { s: None, f: None, ax: None, rad: None, ..g.clone() };
        return spread(two, patch);
    }
    let mut s = stops.clone();
    let (i_first, i_last) = (0, s.len() - 1);
    if let Some(c) = &patch.c1
        && let Some(c) = hex6(Some(&json!(c)))
    {
        s[if radial { i_last } else { i_first }].color = c;
    }
    if let Some(c) = &patch.c2
        && let Some(c) = hex6(Some(&json!(c)))
    {
        s[if radial { i_first } else { i_last }].color = c;
    }
    let mut out = g.clone();
    if let Some(v) = patch.a {
        out.a = v;
    }
    out.s = Some(s);
    out
}

/// The gradient in the 1000-string rows of extended data `CADCRAFT_GRAD` (code, text), or None. (`gradOf` for a hatch.)
pub fn grad_of(rows: Option<&[(i64, String)]>) -> Option<Gradient> {
    let rows = rows.filter(|r| !r.is_empty())?;
    let text: String = rows.iter().map(|r| r.1.as_str()).collect();
    clean_gradient(&serde_json::from_str::<Value>(&text).ok()?)
}
/// `isGradient`.
pub fn is_gradient(rows: Option<&[(i64, String)]>) -> bool {
    grad_of(rows).is_some()
}
/// The rows `withGradient` stores: the JSON cut in pieces of 200 characters (UTF-16 units; the JSON is ASCII).
pub fn gradient_rows(g: &Gradient) -> Vec<(i64, String)> {
    let chars: Vec<char> = to_json(g).chars().collect();
    chars.chunks(200).map(|c| (1000, c.iter().collect())).collect()
}
/// `withGradient` on a hatch's extended data and fields: with a usable gradient the hatch becomes solid in the first colour
/// and the rows are stored (the new colour is returned); with None (or an unusable one) the rows are removed.
pub fn with_gradient(xd: &mut Vec<(String, Vec<(i64, String)>)>, g: Option<&Value>) -> Option<String> {
    let clean = g.and_then(clean_gradient);
    xd.retain(|(k, _)| k != GRAD_APP);
    let g = clean?;
    xd.push((GRAD_APP.into(), gradient_rows(&g)));
    Some(g.s.as_ref().map_or_else(|| g.c1.clone(), |s| s[0].color.clone()))
}

// ---------------------------------------------------------------------------
// the add-on API's form (VX.4)

/// The extent of flat loops, (x0, x1, y0, y1).
pub fn box_of(loops: &[Vec<f64>]) -> Option<(f64, f64, f64, f64)> {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for l in loops {
        for p in l.chunks_exact(2) {
            x0 = if p[0] < x0 { p[0] } else { x0 };
            x1 = if p[0] > x1 { p[0] } else { x1 };
            y0 = if p[1] < y0 { p[1] } else { y0 };
            y1 = if p[1] > y1 { p[1] } else { y1 };
        }
    }
    if x1 >= x0 && y1 >= y0 { Some((x0, x1, y0, y1)) } else { None }
}
fn pt(v: Option<&Value>) -> Option<(f64, f64)> {
    let m = v?.as_object()?;
    Some((fin(m.get("x"))?, fin(m.get("y"))?))
}
/// A spec -> the stored gradient. `loops` are needed only for start / end. Err carries the reason (the JavaScript's Error text).
pub fn spec_to_gradient(spec: &Value, loops: Option<&[Vec<f64>]>) -> Result<Gradient, String> {
    let Some(sp) = spec.as_object() else { return Err("gradient: a spec { type, stops }".into()) };
    let typ = match sp.get("type") {
        Some(Value::String(s)) if s == "radial" => "radial",
        None | Some(Value::String(_)) if sp.get("type").is_none_or(|v| v.as_str() == Some("linear")) => "linear",
        _ => return Err("gradient: type is \"linear\" or \"radial\"".into()),
    };
    let own = |k: &str| sp.get(k).filter(|v| !v.is_null());
    let stops_val = if let Some(v) = own("stops") {
        Some(v.clone())
    } else if is_hex(&sp.get("c1").map(to_js_string).filter(|_| truthy(sp.get("c1"))).unwrap_or_default())
        && is_hex(&sp.get("c2").map(to_js_string).filter(|_| truthy(sp.get("c2"))).unwrap_or_default())
    {
        Some(json!([{"at": 0, "color": sp["c1"]}, {"at": 1, "color": sp["c2"]}]))
    } else {
        None
    };
    let Some(s) = clean_stops(stops_val.as_ref()) else {
        return Err(format!("gradient: stops is 2 to {MAX_STOPS} of {{ at: 0..1, color: \"#rrggbb\", opacity?: 0..1 }}"));
    };
    let stops_json = to_value(&Gradient { s: Some(s), ..Gradient::default() })["s"].clone();
    let a = match sp.get("angle") {
        None => 0.0,
        Some(v) => fin(Some(v)).ok_or("gradient: angle is a number (radians)")?,
    };
    let mut g = Map::new();
    g.insert("f".into(), json!(typ));
    g.insert("s".into(), stops_json);
    g.insert("a".into(), json!(a));
    if sp.contains_key("start") || sp.contains_key("end") {
        let (Some(st), Some(en)) = (pt(sp.get("start")), pt(sp.get("end"))) else {
            return Err("gradient: start and end are both { x, y }".into());
        };
        let b = loops.and_then(box_of);
        let Some((x0, x1, y0, y1)) = b.filter(|b| b.1 > b.0 && b.3 > b.2) else {
            return Err("gradient: start / end need a filled shape with an area".into());
        };
        g.insert("ax".into(), json!([(st.0 - x0) / (x1 - x0), (st.1 - y0) / (y1 - y0), (en.0 - x0) / (x1 - x0), (en.1 - y0) / (y1 - y0)]));
        if js::hypot(en.0 - st.0, en.1 - st.1) < 1e-12 {
            return Err("gradient: start and end are the same point".into());
        }
    }
    if typ == "radial" && (truthy(sp.get("center")) || truthy(sp.get("focus")) || sp.contains_key("radius")) {
        let default_c = json!({"x": 0.5, "y": 0.5});
        let cv = if truthy(sp.get("center")) { &sp["center"] } else { &default_c };
        let fv = if truthy(sp.get("focus")) { &sp["focus"] } else { cv };
        let radius_ok = match sp.get("radius") {
            None => true,
            Some(v) => fin(Some(v)).is_some_and(|r| r > 0.0),
        };
        let (Some(c), Some(f)) = (pt(Some(cv)), pt(Some(fv))) else { return Err(CF.into()) };
        if !radius_ok {
            return Err(CF.into());
        }
        let r = sp.get("radius").and_then(Value::as_f64).unwrap_or(1.0);
        g.insert("rad".into(), json!({"cx": c.0, "cy": c.1, "fx": f.0, "fy": f.1, "r": r}));
    }
    clean_gradient(&Value::Object(g)).ok_or_else(|| "gradient: not a usable gradient".into())
}
const CF: &str = "gradient: center and focus are { x, y } (0..1 of the box), radius a positive number";

/// The stored gradient -> its spec (the shape `spec_to_gradient` takes).
pub fn gradient_to_spec(g: &Gradient, loops: Option<&[Vec<f64>]>) -> Value {
    let radial = g.f.as_deref() == Some("radial") || g.n.contains("SPHERICAL");
    let mut spec = Map::new();
    spec.insert("type".into(), json!(if radial { "radial" } else { "linear" }));
    spec.insert("angle".into(), json!(g.a));
    let stops = if let Some(s) = stops_of(g) {
        s
    } else {
        let [a, b] = gradient_colors(g);
        let inv = if g.n.starts_with("INV") { [b, a] } else { [a, b] };
        if radial {
            json!([{"at": 0, "color": inv[1], "opacity": 1}, {"at": 1, "color": inv[0], "opacity": 1}])
        } else {
            json!([{"at": 0, "color": inv[0], "opacity": 1}, {"at": 1, "color": inv[1], "opacity": 1}])
        }
    };
    spec.insert("stops".into(), stops);
    if let Some(ax) = &g.ax
        && let Some((x0, x1, y0, y1)) = loops.and_then(box_of)
    {
        spec.insert("start".into(), json!({"x": x0 + ax[0] * (x1 - x0), "y": y0 + ax[1] * (y1 - y0)}));
        spec.insert("end".into(), json!({"x": x0 + ax[2] * (x1 - x0), "y": y0 + ax[3] * (y1 - y0)}));
    }
    if let Some(r) = &g.rad {
        spec.insert("center".into(), json!({"x": r.cx, "y": r.cy}));
        spec.insert("focus".into(), json!({"x": r.fx, "y": r.fy}));
        spec.insert("radius".into(), json!(r.r));
    }
    spec.insert("named".into(), if g.s.is_some() { Value::Null } else { json!(g.n) });
    Value::Object(spec)
}

/// Hatch `e` carries color stops and the hatch `rec` (from the file's gradient record) has the same two colors: the stops stay.
pub fn keeps_stops(own: Option<&Gradient>, rec: Option<&Gradient>) -> bool {
    matches!((own, rec), (Some(o), Some(r)) if o.s.is_some() && o.c1 == r.c1 && o.c2 == r.c2)
}
/// What a file reader adds to the hatch it made for a gradient it found: (the first colour, the extended-data rows).
pub fn grad_fields(g: &Value) -> Option<(String, Vec<(i64, String)>)> {
    let clean = clean_gradient(g)?;
    let color = clean.s.as_ref().map_or_else(|| clean.c1.clone(), |s| s[0].color.clone());
    Some((color, gradient_rows(&clean)))
}
/// After the hatch is turned by `rot` (and mirrored when `flip`): its gradient turns with it.
pub fn turn_gradient(g: &Gradient, rot: f64, flip: bool) -> Gradient {
    if (rot == 0.0 || rot.is_nan()) && !flip {
        return g.clone();
    }
    let mut v = to_value(g);
    let a = (if flip { -g.a } else { g.a }) + if rot.is_nan() { 0.0 } else { rot };
    v["a"] = json!(a);
    clean_gradient(&v).unwrap_or_else(|| g.clone())
}

// ---------------------------------------------------------------------------
// the picture

#[derive(Clone, Debug, PartialEq)]
pub enum FillKind {
    Linear {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
    },
    /// `fx` / `fy` are present for stop gradients only.
    Radial {
        cx: f64,
        cy: f64,
        fx: Option<f64>,
        fy: Option<f64>,
        r0: f64,
        r1: f64,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub loops: Vec<Vec<f64>>,
    pub kind: FillKind,
    pub stops: Vec<Stop>,
}
fn st(at: f64, color: &str) -> Stop {
    Stop { at, color: color.into(), opacity: None }
}

/// Where the colours go for these loops (see the JavaScript header for each name). `m` is a 2D matrix [a, b, c, d, e, f].
pub fn gradient_fill(loops: &[Vec<f64>], g: &Gradient, m: Option<[f64; 6]>) -> Option<Fill> {
    let l: Vec<Vec<f64>> = match m {
        Some(m) => loops
            .iter()
            .map(|l| {
                let mut o = vec![0.0; l.len()];
                for i in (0..l.len().saturating_sub(1)).step_by(2) {
                    o[i] = m[0] * l[i] + m[2] * l[i + 1] + m[4];
                    o[i + 1] = m[1] * l[i] + m[3] * l[i + 1] + m[5];
                }
                o
            })
            .collect(),
        None => loops.to_vec(),
    };
    let mut ang = g.a;
    if let Some(m) = m {
        let flip = m[0] * m[3] - m[1] * m[2] < 0.0;
        ang = (if flip { -ang } else { ang }) + m[1].jatan2(m[0]);
    }
    let (ux, uy) = (ang.jcos(), ang.jsin());
    let (vx, vy) = (-uy, ux);
    let (mut u0, mut u1, mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for lp in &l {
        for p in lp.chunks_exact(2) {
            let (u, v) = (p[0] * ux + p[1] * uy, p[0] * vx + p[1] * vy);
            u0 = if u < u0 { u } else { u0 };
            u1 = if u > u1 { u } else { u1 };
            v0 = if v < v0 { v } else { v0 };
            v1 = if v > v1 { v } else { v1 };
        }
    }
    if !(u1 > u0) || !(v1 > v0) {
        return None;
    }
    let w = move |u: f64, v: f64| (u * ux + v * vx, u * uy + v * vy);
    let (uc, vc, hu, hv) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0, (u1 - u0) / 2.0, (v1 - v0) / 2.0);
    if let Some(s) = &g.s {
        return stops_fill(l, g, s, (u0, u1, v0, v1), &w);
    }
    let inv = g.n.starts_with("INV");
    let base = if inv { &g.n[3..] } else { g.n.as_str() };
    let [mut a, mut b] = gradient_colors(g);
    if inv {
        std::mem::swap(&mut a, &mut b);
    }
    let far = |cu: f64, cv: f64| {
        js::max(
            js::max(js::hypot(u0 - cu, v0 - cv), js::hypot(u1 - cu, v0 - cv)),
            js::max(js::hypot(u0 - cu, v1 - cv), js::hypot(u1 - cu, v1 - cv)),
        )
    };
    if base == "LINEAR" || base == "CYLINDER" {
        let (p0, p1) = (w(u0, vc), w(u1, vc));
        let stops = if base == "LINEAR" {
            if g.c != 0 { vec![st(0.0, &a), st(1.0, &b)] } else { vec![st(0.0, &a), st(0.5, &b), st(1.0, &b)] }
        } else {
            vec![st(0.0, &a), st(if g.c != 0 { 0.5 } else { 0.25 }, &b), st(1.0, &a)]
        };
        return Some(Fill { loops: l, kind: FillKind::Linear { x0: p0.0, y0: p0.1, x1: p1.0, y1: p1.1 }, stops });
    }
    let (mut cu, mut cv, mut r0) = (uc, vc, 0.0);
    if base == "SPHERICAL" {
        if g.c == 0 {
            cu = uc - hu / 2.0;
            cv = vc + hv / 2.0;
        }
    } else if base == "HEMISPHERICAL" {
        cv = v0;
        if g.c == 0 {
            cu = uc - hu / 2.0;
        }
    } else {
        cv = v0 - 2.0 * hv;
        r0 = 2.0 * hv;
        if g.c == 0 {
            cu = uc - hu / 2.0;
        }
    }
    let c = w(cu, cv);
    let r1 = js::max(far(cu, cv), r0 + 1e-9);
    Some(Fill { loops: l, kind: FillKind::Radial { cx: c.0, cy: c.1, fx: None, fy: None, r0, r1 }, stops: vec![st(0.0, &b), st(1.0, &a)] })
}

fn stops_fill(l: Vec<Vec<f64>>, g: &Gradient, s: &[Stop], uv: (f64, f64, f64, f64), w: &dyn Fn(f64, f64) -> (f64, f64)) -> Option<Fill> {
    let (u0, u1, v0, v1) = uv;
    let stops = s.to_vec();
    let (x0, x1, y0, y1) = box_of(&l).unwrap_or((f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY));
    let at = |fx: f64, fy: f64| (x0 + fx * (x1 - x0), y0 + fy * (y1 - y0));
    if g.f.as_deref() != Some("radial") {
        if let Some(ax) = &g.ax {
            let (p, q) = (at(ax[0], ax[1]), at(ax[2], ax[3]));
            if js::hypot(q.0 - p.0, q.1 - p.1) < 1e-12 {
                return None;
            }
            return Some(Fill { loops: l, kind: FillKind::Linear { x0: p.0, y0: p.1, x1: q.0, y1: q.1 }, stops });
        }
        let vc = (v0 + v1) / 2.0;
        let (p, q) = (w(u0, vc), w(u1, vc));
        return Some(Fill { loops: l, kind: FillKind::Linear { x0: p.0, y0: p.1, x1: q.0, y1: q.1 }, stops });
    }
    let rad = g.rad.clone().unwrap_or(Rad { cx: 0.5, cy: 0.5, fx: 0.5, fy: 0.5, r: 1.0 });
    let (c, fo, r);
    if let Some(ax) = &g.ax {
        c = at(ax[0], ax[1]);
        let q = at(ax[2], ax[3]);
        r = js::hypot(q.0 - c.0, q.1 - c.1);
        fo = c;
    } else {
        let hd = js::hypot(u1 - u0, v1 - v0) / 2.0;
        let pt = |a: f64, b: f64| w(u0 + a * (u1 - u0), v0 + b * (v1 - v0));
        c = pt(rad.cx, rad.cy);
        fo = pt(rad.fx, rad.fy);
        r = rad.r * hd;
    }
    if !(r > 1e-12) {
        return None;
    }
    let (mut dx, mut dy) = (fo.0 - c.0, fo.1 - c.1);
    let d = js::hypot(dx, dy);
    if d > 0.98 * r {
        dx *= 0.98 * r / d;
        dy *= 0.98 * r / d;
    }
    Some(Fill { loops: l, kind: FillKind::Radial { cx: c.0, cy: c.1, fx: Some(c.0 + dx), fy: Some(c.1 + dy), r0: 0.0, r1: r }, stops })
}

/// The colour at t (0-1) along the stops.
pub fn color_at(stops: &[Stop], t: f64) -> String {
    let Some(first) = stops.first() else { return String::new() };
    if t <= first.at {
        return first.color.clone();
    }
    for i in 1..stops.len() {
        if t <= stops[i].at {
            let (a, b) = (&stops[i - 1], &stops[i]);
            return if b.at > a.at { mix_hex(&a.color, &b.color, (t - a.at) / (b.at - a.at)) } else { b.color.clone() };
        }
    }
    stops[stops.len() - 1].color.clone()
}

/// Keep the part of a flat loop on the inner side of the line through (px, py) with inward normal (nx, ny).
pub fn clip_half(l: &[f64], px: f64, py: f64, nx: f64, ny: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let n = l.len() >> 1;
    for i in 0..n {
        let (ax, ay) = (l[2 * i], l[2 * i + 1]);
        let j = (i + 1) % n;
        let (bx, by) = (l[2 * j], l[2 * j + 1]);
        let da = (ax - px) * nx + (ay - py) * ny;
        let db = (bx - px) * nx + (by - py) * ny;
        if da >= 0.0 {
            out.push(ax);
            out.push(ay);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let k = da / (da - db);
            out.push(ax + (bx - ax) * k);
            out.push(ay + (by - ay) * k);
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub color: String,
    pub loops: Vec<Vec<f64>>,
}
/// The gradient as flat bands to paint one over the other, first to last. `n` bands (the JavaScript's default is 48).
pub fn gradient_bands(fill: &Fill, n: usize) -> Vec<Band> {
    let pts: usize = fill.loops.iter().map(|l| l.len() >> 1).sum();
    let mut n = n as f64;
    if pts > 4000 {
        n = js::max(8.0, js::round(n * 4000.0 / pts as f64));
    }
    let n = n as usize;
    let mut out = Vec::new();
    if let FillKind::Linear { x0, y0, x1, y1 } = fill.kind {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = {
            let h = js::hypot(dx, dy);
            if h == 0.0 || h.is_nan() { 1.0 } else { h }
        };
        let (nx, ny) = (dx / len, dy / len);
        for k in 0..n {
            let color = color_at(&fill.stops, (k as f64 + 0.5) / n as f64);
            let loops: Vec<Vec<f64>> = if k == 0 {
                fill.loops.clone()
            } else {
                fill.loops
                    .iter()
                    .map(|l| clip_half(l, x0 + dx * k as f64 / n as f64, y0 + dy * k as f64 / n as f64, nx, ny))
                    .filter(|l| l.len() >= 6)
                    .collect()
            };
            if !loops.is_empty() {
                out.push(Band { color, loops });
            }
        }
        return out;
    }
    let FillKind::Radial { cx: fcx, cy: fcy, r0, r1, .. } = fill.kind else { return out };
    const SIDES: usize = 64;
    for k in (0..n).rev() {
        let color = color_at(&fill.stops, (k as f64 + 0.5) / n as f64);
        let mut loops = fill.loops.clone();
        if k + 1 < n {
            let r = r0 + (r1 - r0) * (k as f64 + 1.0) / n as f64;
            let mut s = 0;
            while s < SIDES && !loops.is_empty() {
                let a = (s as f64 + 0.5) * 2.0 * std::f64::consts::PI / SIDES as f64;
                let (cx, cy) = (a.jcos(), a.jsin());
                loops = loops.iter().map(|l| clip_half(l, fcx + cx * r, fcy + cy * r, -cx, -cy)).filter(|l| l.len() >= 6).collect();
                s += 1;
            }
        }
        if !loops.is_empty() {
            out.push(Band { color, loops });
        }
    }
    out
}

/// The fill with every coordinate moved by (-ox, -oy), without its loops.
pub fn shift_fill(f: &Fill, ox: f64, oy: f64) -> Fill {
    let kind = match f.kind {
        FillKind::Linear { x0, y0, x1, y1 } => FillKind::Linear { x0: x0 - ox, y0: y0 - oy, x1: x1 - ox, y1: y1 - oy },
        FillKind::Radial { cx, cy, fx, fy, r0, r1 } => {
            FillKind::Radial { cx: cx - ox, cy: cy - oy, fx: fx.map(|v| v - ox), fy: fy.map(|v| v - oy), r0, r1 }
        }
    };
    Fill { loops: Vec::new(), kind, stops: f.stops.clone() }
}
/// '#rrggbb' + an opacity 0-1 -> 'rgba(r, g, b, a)' (another color form is returned as it is).
pub fn with_alpha(color: &str, op: f64) -> String {
    if !is_hex(color) {
        return color.into();
    }
    let [r, g, b] = rgb_of(color);
    format!("rgba({}, {}, {}, {})", num_to_string(r), num_to_string(g), num_to_string(b), num_to_string(clamp01(op)))
}

// ---------------------------------------------------------------------------
// files: the DWG record (2004 and later) and a DXF's groups

/// What cc-dwg's HATCH writer takes as `gradient`.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub name: String,
    pub angle: f64,
    pub shift: f64,
    pub single: bool,
    pub tint: f64,
    /// (value, rgb word)
    pub colors: [(f64, u32); 2],
}
fn word_of(hex: &str) -> u32 {
    hex.get(1..).and_then(|s| u32::from_str_radix(s, 16).ok()).unwrap_or(0)
}
pub fn to_record(g: &Gradient) -> Record {
    let b = if g.o != 0 { gradient_colors(g)[1].clone() } else { g.c2.clone() };
    Record {
        name: g.n.clone(),
        angle: g.a,
        shift: if g.c != 0 { 0.0 } else { 1.0 },
        single: g.o != 0,
        tint: if g.o != 0 { g.t } else { 0.0 },
        colors: [(0.0, word_of(&g.c1)), (1.0, word_of(&b))],
    }
}
fn u24(x: f64) -> String {
    format!("#{:06x}", (x.rem_euclid(4294967296.0) as u64) & 0xffffff)
}
/// A file's gradient record ({ name, angle, shift, singleColor | single, tint, colors: [{ value, rgb }] }) -> Gradient.
pub fn from_record(r: &Value) -> Option<Gradient> {
    let m = r.as_object()?;
    let cols: Vec<String> = m
        .get("colors")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter_map(|c| fin(c.get("rgb")).map(u24))
        .collect();
    if cols.is_empty() {
        return None;
    }
    let one = truthy(match m.get("singleColor") {
        None | Some(Value::Null) => m.get("single"),
        v => v,
    });
    let name = if truthy(m.get("name")) { to_js_string(&m["name"]).to_uppercase() } else { "LINEAR".into() };
    clean_gradient(&json!({
        "n": name,
        "a": fin(m.get("angle")).unwrap_or(0.0),
        "c": if fin(m.get("shift")).is_some_and(|s| s.abs() > 0.5) { 0 } else { 1 },
        "o": u8::from(one),
        "t": fin(m.get("tint")).unwrap_or(1.0),
        "c1": cols[0],
        "c2": cols.get(1).cloned().unwrap_or_else(|| "#ffffff".into()),
    }))
}

/// `parseInt(s, 10)`.
fn parse_int(s: &str) -> Option<f64> {
    let t = js::trim_start(s);
    let (neg, rest) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let d: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if d.is_empty() {
        return None;
    }
    let v: f64 = d.parse().ok()?;
    Some(if neg { -v } else { v })
}
/// `parseFloat(s)`.
fn parse_float(s: &str) -> Option<f64> {
    let t = js::trim_start(s);
    let b: Vec<char> = t.chars().collect();
    let mut i = 0;
    if i < b.len() && (b[i] == '+' || b[i] == '-') {
        i += 1;
    }
    let rest: String = b[i..].iter().collect();
    if rest.starts_with("Infinity") {
        return Some(if b.first() == Some(&'-') { f64::NEG_INFINITY } else { f64::INFINITY });
    }
    let ds = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - ds;
    if i < b.len() && b[i] == '.' {
        let j = i + 1;
        let mut k = j;
        while k < b.len() && b[k].is_ascii_digit() {
            k += 1;
        }
        if digits > 0 || k > j {
            digits += k - j;
            i = k;
        }
    }
    if digits == 0 {
        return None;
    }
    if i < b.len() && (b[i] == 'e' || b[i] == 'E') {
        let mut k = i + 1;
        if k < b.len() && (b[k] == '+' || b[k] == '-') {
            k += 1;
        }
        let e0 = k;
        while k < b.len() && b[k].is_ascii_digit() {
            k += 1;
        }
        if k > e0 {
            i = k;
        }
    }
    let lit: String = b[..i].iter().collect();
    let lit = if lit.ends_with('.') { format!("{lit}0") } else { lit };
    lit.replace(".e", ".0e").replace(".E", ".0E").parse().ok()
}

/// A DXF HATCH's groups ([(code, value)], in file order) -> Gradient. Group 450 = 1 marks a gradient; 460 angle, 461 shift, 452
/// one colour, 462 tint, then per colour 463, 63 (colour index) and 421 (true colour); 470 the name.
pub fn from_dxf_groups(pairs: &[(i64, String)]) -> Option<Gradient> {
    let at = pairs.iter().position(|(c, v)| *c == 450 && parse_int(v) == Some(1.0))?;
    let rest = &pairs[at + 1..];
    let first = |code: i64| rest.iter().find(|(c, _)| *c == code).map(|(_, v)| v.as_str());
    let mut cols: Vec<(Option<f64>, Option<f64>)> = Vec::new();
    for (c, v) in rest {
        if *c == 463 {
            cols.push((None, None));
        } else if *c == 421 && !cols.is_empty() {
            let n = cols.len();
            cols[n - 1].0 = parse_int(v);
        } else if *c == 63 && !cols.is_empty() {
            let n = cols.len();
            cols[n - 1].1 = parse_int(v);
        } else if *c == 470 {
            break;
        }
    }
    let hex: Vec<String> = cols
        .iter()
        .filter_map(|(rgb, aci)| match (rgb, aci) {
            (Some(r), _) if r.is_finite() => Some(u24(*r)),
            (_, Some(a)) if *a >= 1.0 && *a <= 255.0 => Some(aci_hex(*a as i64)),
            _ => None,
        })
        .collect();
    if hex.is_empty() {
        return None;
    }
    let num = |code: i64, d: f64| first(code).and_then(parse_float).filter(|v| v.is_finite()).unwrap_or(d);
    let name = match first(470) {
        Some(s) if !s.is_empty() => js::trim(s).to_uppercase(),
        _ => "LINEAR".into(),
    };
    clean_gradient(&json!({
        "n": name,
        "a": num(460, 0.0),
        "c": if num(461, 0.0).abs() > 0.5 { 0 } else { 1 },
        "o": u8::from(first(452).and_then(parse_int).is_some_and(|v| v != 0.0)),
        "t": num(462, 1.0),
        "c1": hex[0],
        "c2": hex.get(1).cloned().unwrap_or_else(|| "#ffffff".into()),
    }))
}

// ---------------------------------------------------------------------------
// the questions' status line

fn fmt(n: f64) -> String {
    if n.abs() < 1e-10 { "0".into() } else { num_to_string(js::str_to_number(&js::to_fixed(n, 4))) }
}
/// `gradientLine`: "what the gradient is now", from the language catalog.
pub fn gradient_line(cat: &Catalog, g: &Gradient) -> String {
    cat.t(
        if g.o != 0 { "gradient.now.one" } else { "gradient.now.two" },
        &[
            ("name", g.n.clone()),
            ("angle", fmt(g.a * 180.0 / std::f64::consts::PI)),
            ("centered", cat.s(if g.c != 0 { "opt.yes" } else { "opt.no" })),
            ("c1", g.c1.clone()),
            ("c2", g.c2.clone()),
            ("tint", fmt(g.t)),
        ],
    )
}
