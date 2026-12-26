//! geotech.js — geotechnical tools (0.8 EG.9): USCS soils, boring logs, the soil profile between borings,
//! slope stability (Bishop simplified and the ordinary method of slices, with a search for the critical
//! circle) and settlement (immediate and consolidation, with time). SI throughout: metres, kPa, kN/m³,
//! degrees. The reference is CivilCraft 0.16.0's `app/geotech.js`; the JS object shapes are kept as JSON
//! values so the node oracle's results compare directly.
//!
//! Published maths: Fellenius 1936 (ordinary slices), Bishop 1955 (simplified), Taylor 1937/1948
//! (stability number), Terzaghi 1943 (consolidation), Mesri 1973 (secondary), Newmark 1935 / Fadum 1948
//! (stress under a rectangle), Timoshenko and Goodier 1951 (elastic settlement), Liao and Whitman 1986 /
//! NCEER (SPT corrections).

use crate::js::{
    J, JsMath, fixed_num, hypot, int32, log10, max, min, num_to_string, pow, slice16, str_to_number, to_exponential, to_fixed,
    to_js_string, to_number, truthy,
};
use serde_json::{Map, Value};
use std::f64::consts::PI;

const G_W: f64 = 9.81; // kN/m³, unit weight of water
const RAD: f64 = PI / 180.0;

fn prop<'a>(o: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    o.and_then(Value::as_object).and_then(|m| m.get(k))
}
/// `Number(v)` (absent = NaN).
fn jn(v: Option<&Value>) -> f64 {
    v.map_or(f64::NAN, to_number)
}
/// `num(v, d)`: `fin(Number(v)) && v !== '' && v !== null ? Number(v) : d`.
fn js_num(v: Option<&Value>, d: f64) -> f64 {
    let Some(x) = v else { return d };
    if matches!(x, Value::Null) || matches!(x, Value::String(s) if s.is_empty()) {
        return d;
    }
    let n = to_number(x);
    if n.is_finite() { n } else { d }
}
/// `str(v, n)`: `String(v ?? '').slice(0, n)`.
fn js_str(v: Option<&Value>, n: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    };
    slice16(&s, n)
}
fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    min(hi, max(lo, v))
}
/// A destructuring default: absent (undefined) → the default, present (null included) → its number.
fn opt_num(o: Option<&Value>, k: &str, d: f64) -> f64 {
    match prop(o, k) {
        None => d,
        Some(v) => to_number(v),
    }
}
/// A destructuring default for a string field.
fn opt_str(o: Option<&Value>, k: &str, d: &str) -> String {
    match prop(o, k) {
        None => d.to_string(),
        Some(v) => to_js_string(v),
    }
}
/// `o.k ?? d`: absent or null → `d`, else `Number(o.k)`.
fn nullish_num(o: Option<&Value>, k: &str) -> Option<f64> {
    match prop(o, k) {
        None | Some(Value::Null) => None,
        Some(v) => Some(to_number(v)),
    }
}
fn min_all(xs: &[f64]) -> f64 {
    xs.iter().fold(f64::INFINITY, |a, &b| min(a, b))
}
fn max_all(xs: &[f64]) -> f64 {
    xs.iter().fold(f64::NEG_INFINITY, |a, &b| max(a, b))
}
fn or1(v: f64) -> f64 {
    if v == 0.0 || v.is_nan() { 1.0 } else { v }
}

// ---------------------------------------------------------------------------------------------------------------------------------- soils

/// A USCS group symbol: `{ code, kind, hatch }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Soil {
    pub code: &'static str,
    pub kind: &'static str,
    pub hatch: &'static str,
}
impl J for Soil {
    fn j(&self) -> Value {
        crate::jo! { "code" => self.code, "kind" => self.kind, "hatch" => self.hatch }
    }
}

/// `SOILS`: the USCS group symbols.
pub const SOILS: &[Soil] = &[
    Soil { code: "GW", kind: "coarse", hatch: "gravel" },
    Soil { code: "GP", kind: "coarse", hatch: "gravel" },
    Soil { code: "GM", kind: "coarse", hatch: "gravel" },
    Soil { code: "GC", kind: "coarse", hatch: "gravel" },
    Soil { code: "SW", kind: "coarse", hatch: "sand" },
    Soil { code: "SP", kind: "coarse", hatch: "sand" },
    Soil { code: "SM", kind: "coarse", hatch: "sand" },
    Soil { code: "SC", kind: "coarse", hatch: "sand" },
    Soil { code: "ML", kind: "fine", hatch: "silt" },
    Soil { code: "CL", kind: "fine", hatch: "clay" },
    Soil { code: "OL", kind: "organic", hatch: "organic" },
    Soil { code: "MH", kind: "fine", hatch: "silt" },
    Soil { code: "CH", kind: "fine", hatch: "clay" },
    Soil { code: "OH", kind: "organic", hatch: "organic" },
    Soil { code: "PT", kind: "organic", hatch: "organic" },
    Soil { code: "FILL", kind: "fill", hatch: "fill" },
    Soil { code: "ROCK", kind: "rock", hatch: "rock" },
];

/// `soilInfo(code)`.
pub fn soil_info(code: &str) -> Option<&'static Soil> {
    let up = code.to_uppercase();
    SOILS.iter().find(|s| s.code == up)
}

/// Rough starting values by group (kN/m³, kPa, degrees): `{ gamma, phi, c(, su) }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typical {
    pub gamma: f64,
    pub phi: f64,
    pub c: f64,
    pub su: Option<f64>,
}
impl J for Typical {
    fn j(&self) -> Value {
        let mut m = Map::new();
        m.insert("gamma".into(), self.gamma.j());
        m.insert("phi".into(), self.phi.j());
        m.insert("c".into(), self.c.j());
        if let Some(su) = self.su {
            m.insert("su".into(), su.j());
        }
        Value::Object(m)
    }
}
fn typ(gamma: f64, phi: f64, c: f64, su: Option<f64>) -> Typical {
    Typical { gamma, phi, c, su }
}
/// `typicalSoil(code)`: placeholders to be replaced from the site's tests.
pub fn typical_soil(code: &str) -> Typical {
    let up = code.to_uppercase();
    match up.as_str() {
        "GW" => typ(21.0, 38.0, 0.0, None),
        "GP" => typ(20.0, 36.0, 0.0, None),
        "GM" => typ(20.0, 33.0, 0.0, None),
        "GC" => typ(20.0, 31.0, 2.0, None),
        "SW" => typ(20.0, 34.0, 0.0, None),
        "SP" => typ(19.0, 32.0, 0.0, None),
        "SM" => typ(19.0, 30.0, 0.0, None),
        "SC" => typ(19.0, 28.0, 3.0, None),
        "ML" => typ(18.0, 28.0, 3.0, None),
        "CL" => typ(18.0, 24.0, 8.0, Some(50.0)),
        "OL" => typ(16.0, 20.0, 3.0, Some(25.0)),
        "MH" => typ(17.0, 25.0, 5.0, None),
        "CH" => typ(17.0, 20.0, 10.0, Some(50.0)),
        "OH" => typ(15.0, 18.0, 3.0, Some(20.0)),
        "PT" => typ(11.0, 15.0, 2.0, Some(10.0)),
        "FILL" => typ(19.0, 30.0, 0.0, None),
        "ROCK" => typ(25.0, 45.0, 100.0, None),
        _ => typ(18.0, 28.0, 0.0, None),
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------- borings

const EXTRA_KEYS: &[&str] = &["su", "cc", "cs", "e0", "cv", "es", "nu", "sigmaC", "gammaSat"];

fn layer_of(l: &Value) -> Option<Value> {
    let from = js_num(prop(Some(l), "from"), f64::NAN);
    let to = js_num(prop(Some(l), "to"), f64::NAN);
    if !from.is_finite() || !to.is_finite() || to <= from || from < 0.0 {
        return None;
    }
    let soil_raw = js_str(prop(Some(l), "soil"), 8);
    let soil = if soil_info(&soil_raw).is_some() { soil_raw.to_uppercase() } else { "CL".to_string() };
    let t = typical_soil(&soil);
    let unit_raw = match prop(Some(l), "unit") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => soil.clone(),
    };
    let mut m = Map::new();
    m.insert("from".into(), from.j());
    m.insert("to".into(), to.j());
    m.insert("soil".into(), soil.j());
    m.insert("unit".into(), slice16(&unit_raw, 40).j());
    m.insert("desc".into(), js_str(prop(Some(l), "desc"), 300).j());
    m.insert("gamma".into(), clamp(js_num(prop(Some(l), "gamma"), t.gamma), 5.0, 35.0).j());
    m.insert("c".into(), clamp(js_num(prop(Some(l), "c"), t.c), 0.0, 5000.0).j());
    m.insert("phi".into(), clamp(js_num(prop(Some(l), "phi"), t.phi), 0.0, 60.0).j());
    for k in EXTRA_KEYS {
        if let Some(v) = prop(Some(l), k) {
            if matches!(v, Value::Null) || matches!(v, Value::String(s) if s.is_empty()) {
                continue;
            }
            let n = to_number(v);
            if n.is_finite() {
                m.insert((*k).to_string(), n.j());
            }
        }
    }
    if m.get("su").and_then(Value::as_f64).is_some_and(|su| su < 0.0) {
        m.remove("su");
    }
    let mut spt: Vec<Value> = Vec::new();
    if let Some(arr) = prop(Some(l), "spt").and_then(Value::as_array) {
        for s in arr.iter().take(40) {
            let d = js_num(prop(Some(s), "d"), f64::NAN);
            let n = js_num(prop(Some(s), "n"), f64::NAN);
            if d.is_finite() && n.is_finite() && d >= from - 1e-9 && d <= to + 1e-9 && n >= 0.0 && n <= 200.0 {
                spt.push(crate::jo! { "d" => d, "n" => n });
            }
        }
    }
    if !spt.is_empty() {
        m.insert("spt".into(), Value::Array(spt));
    }
    Some(Value::Object(m))
}

/// `cleanBoring(o, units)`: a boring, pit or probe from untrusted input (`None` = the JS `null`).
pub fn clean_boring(o: Option<&Value>, units: &str) -> Option<Value> {
    let o = o.filter(|v| matches!(v, Value::Object(_) | Value::Array(_)))?;
    let x = js_num(prop(Some(o), "x"), f64::NAN);
    let y = js_num(prop(Some(o), "y"), f64::NAN);
    let z = js_num(prop(Some(o), "z"), 0.0);
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let layers_arr = prop(Some(o), "layers").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let mut layers: Vec<Value> = layers_arr.iter().take(80).filter_map(layer_of).collect();
    crate::js::sort_by(&mut layers, |a, b| jn(prop(Some(a), "from")) - jn(prop(Some(b), "from")));
    // layers must be end to end: a gap is closed by stretching the layer above; an overlap is cut at the layer below's top
    for i in 1..layers.len() {
        let fi = jn(prop(layers.get(i), "from"));
        let prev_to = jn(prop(layers.get(i.saturating_sub(1)), "to"));
        // `from` and `to` are finite (layer_of drops the rest), so "greater or less" is simply "not equal"
        if fi != prev_to {
            if let Some(Value::Object(m)) = layers.get_mut(i.saturating_sub(1)) {
                m.insert("to".into(), fi.j());
            }
        }
    }
    let kept: Vec<Value> = layers.into_iter().filter(|l| jn(prop(Some(l), "to")) > jn(prop(Some(l), "from"))).collect();
    let last_to = kept.last().map_or(0.0, |l| jn(prop(Some(l), "to")));
    let depth = max(js_num(prop(Some(o), "depth"), 0.0), if kept.is_empty() { 0.0 } else { last_to });
    let water = match prop(Some(o), "water") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.is_empty() => None,
        Some(_) => js_num(prop(Some(o), "water"), f64::NAN).into(),
    }
    .filter(|w: &f64| w.is_finite() && *w >= 0.0);
    let kind = match prop(Some(o), "kind").and_then(Value::as_str) {
        Some("pit") => "pit",
        Some("probe") => "probe",
        _ => "boring",
    };
    let name = match prop(Some(o), "name") {
        Some(v) if truthy(Some(v)) => slice16(&to_js_string(v), 60),
        _ => "B".to_string(),
    };
    let mut m = Map::new();
    m.insert("id".into(), js_str(prop(Some(o), "id"), 20).j());
    m.insert("name".into(), name.j());
    if kind != "boring" {
        m.insert("kind".into(), kind.j());
    }
    m.insert("x".into(), x.j());
    m.insert("y".into(), y.j());
    m.insert("z".into(), z.j());
    m.insert("units".into(), (if units == "ft" { "ft" } else { "m" }).j());
    m.insert("depth".into(), depth.j());
    m.insert("water".into(), water.j());
    m.insert("date".into(), js_str(prop(Some(o), "date"), 20).j());
    m.insert("driller".into(), js_str(prop(Some(o), "driller"), 80).j());
    m.insert("layers".into(), if kind == "probe" { Vec::<Value>::new().j() } else { kept.j() });
    if kind == "pit" {
        let len = js_num(prop(Some(o), "length"), f64::NAN);
        let wid = js_num(prop(Some(o), "width"), f64::NAN);
        if len.is_finite() && len > 0.0 {
            m.insert("length".into(), len.j());
        }
        if wid.is_finite() && wid > 0.0 {
            m.insert("width".into(), wid.j());
        }
    }
    if kind == "probe" {
        let rd_arr = prop(Some(o), "readings").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let mut rd: Vec<(f64, f64)> = rd_arr
            .iter()
            .take(2000)
            .filter_map(|r| {
                let d = js_num(prop(Some(r), "d"), f64::NAN);
                let v = js_num(prop(Some(r), "v"), f64::NAN);
                if d.is_finite() && v.is_finite() && d >= 0.0 { Some((d, v)) } else { None }
            })
            .collect();
        crate::js::sort_by(&mut rd, |a, b| a.0 - b.0);
        let readings: Vec<Value> = rd.iter().map(|&(d, v)| crate::jo! { "d" => d, "v" => v }).collect();
        m.insert("readings".into(), readings.j());
        m.insert("readingUnit".into(), js_str(prop(Some(o), "readingUnit"), 20).j());
        if let Some(&(d_last, _)) = rd.last() {
            let d2 = max(depth, d_last);
            m.insert("depth".into(), d2.j());
        }
    }
    Some(Value::Object(m))
}

/// `pointKind(b)`.
pub fn point_kind(b: Option<&Value>) -> &'static str {
    if truthy(b) {
        match prop(b, "kind").and_then(Value::as_str) {
            Some("pit") => "pit",
            Some("probe") => "probe",
            _ => "boring",
        }
    } else {
        "boring"
    }
}

/// `boringRows(b)`: the layers with `top`, `bottom` and `thickness`.
pub fn boring_rows(b: &Value) -> Value {
    let z = jn(prop(Some(b), "z"));
    let mut rows: Vec<Value> = Vec::new();
    for l in prop(Some(b), "layers").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
        let mut m = l.as_object().cloned().unwrap_or_default();
        let from = jn(m.get("from"));
        let to = jn(m.get("to"));
        m.insert("top".into(), (z - from).j());
        m.insert("bottom".into(), (z - to).j());
        m.insert("thickness".into(), (to - from).j());
        rows.push(Value::Object(m));
    }
    Value::Array(rows)
}

/// `sptCorrect(n, { er, cb, cs, cr, sigma })`: N60, CN and (N1)60, Pa = 101.325 kPa.
pub fn spt_correct(n: f64, opts: Option<&Value>) -> Value {
    let er = opt_num(opts, "er", 60.0);
    let cb = opt_num(opts, "cb", 1.0);
    let cs = opt_num(opts, "cs", 1.0);
    let cr = opt_num(opts, "cr", 1.0);
    let sigma = opt_num(opts, "sigma", 100.0);
    let n60 = n * (er / 60.0) * cb * cs * cr;
    let cn = min(1.7, (101.325 / max(sigma, 1.0)).sqrt());
    crate::jo! { "n60" => n60, "cn" => cn, "n160" => n60 * cn }
}

// ---------------------------------------------------------------------------------------------------------------------------------- the log as a picture

const FILL: &[(&str, &str)] = &[
    ("gravel", "#c9b79c"),
    ("sand", "#f0e0a8"),
    ("silt", "#d8d2c0"),
    ("clay", "#b9a58f"),
    ("organic", "#6e6a4a"),
    ("fill", "#cfcfcf"),
    ("rock", "#9aa3ad"),
];
fn fill_for_hatch(hatch: &str) -> &'static str {
    FILL.iter().find(|(h, _)| *h == hatch).map_or("#ddd", |(_, c)| c)
}
fn fill_for_soil(soil: &str) -> &'static str {
    match soil_info(soil) {
        Some(s) => fill_for_hatch(s.hatch),
        None => "#ddd",
    }
}
fn fill_for_soil_val(v: Option<&Value>) -> &'static str {
    match v {
        None | Some(Value::Null) => "#ddd",
        Some(x) => fill_for_soil(&to_js_string(x)),
    }
}
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}
fn nice_step(span: f64, n: f64) -> f64 {
    let raw = max(span, 1e-9) / n;
    let m = pow(10.0, log10(raw).floor());
    let f = raw / m;
    let k = if f <= 1.0 {
        1.0
    } else if f <= 2.0 {
        2.0
    } else if f <= 5.0 {
        5.0
    } else {
        10.0
    };
    k * m
}
/// `Number(x.toPrecision(p))`.
fn to_precision(x: f64, p: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    str_to_number(&to_exponential(x, p.saturating_sub(1)))
}
fn label(labels: Option<&Value>, key: &str, default: &str) -> String {
    match prop(labels, key) {
        Some(v) => to_js_string(v),
        None => default.to_string(),
    }
}
fn name_of(v: &Value) -> String {
    match prop(Some(v), "name") {
        Some(x) => to_js_string(x),
        None => "undefined".to_string(),
    }
}
fn depth_step(depth: f64) -> f64 {
    if depth > 40.0 {
        10.0
    } else if depth > 15.0 {
        5.0
    } else if depth > 6.0 {
        2.0
    } else {
        1.0
    }
}

/// A probe's log: the typed value against depth (nothing worked out from it), with the depth scale and the reading unit.
fn probe_svg(b: &Value, opts: Option<&Value>) -> String {
    let scale = opt_num(opts, "scale", 24.0);
    let units = opt_str(opts, "units", "m");
    let labels = prop(opts, "labels");
    let top = 56.0;
    let depth = max(jn(prop(Some(b), "depth")), 1.0);
    let h = depth * scale;
    let w = 640.0;
    let x0 = 70.0;
    let x1 = 420.0;
    let rd = prop(Some(b), "readings").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let vmax = rd.iter().fold(0.0, |a, r| max(a, jn(prop(Some(r), "v"))));
    let vmin = rd.iter().fold(0.0, |a, r| min(a, jn(prop(Some(r), "v"))));
    let span = max(vmax - vmin, 1e-9);
    let vstep = nice_step(span, 5.0);
    let lo = (vmin / vstep).floor() * vstep;
    let hi = max((vmax / vstep).ceil() * vstep, lo + vstep);
    let x = |v: f64| x0 + ((v - lo) / (hi - lo)) * (x1 - x0);
    let y = |d: f64| top + d * scale;
    let unit = match prop(Some(b), "readingUnit") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    let mut out: Vec<String> = Vec::new();
    out.push(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {vh}\" width=\"{w}\" height=\"{vh}\" role=\"img\" font-family=\"sans-serif\" font-size=\"11\" data-kind=\"probe\">",
        vh = num_to_string(top + h + 40.0)
    ));
    out.push(format!(
        "<text x=\"8\" y=\"18\" font-size=\"14\" font-weight=\"bold\">{}</text><text x=\"8\" y=\"34\">{}</text>",
        esc(&name_of(b)),
        esc(&format!(
            "{}  x {}  y {}  z {}",
            label(labels, "probe", "Probe"),
            to_fixed(jn(prop(Some(b), "x")), 2),
            to_fixed(jn(prop(Some(b), "y")), 2),
            to_fixed(jn(prop(Some(b), "z")), 2)
        ))
    ));
    let unit_suffix = if unit.is_empty() { String::new() } else { format!(" ({})", esc(&unit)) };
    out.push(format!(
        "<text x=\"{}\" y=\"{}\" text-anchor=\"end\">{} ({})</text><text x=\"{}\" y=\"{}\">{}{}</text>",
        num_to_string(x0 - 6.0),
        num_to_string(top - 6.0),
        esc(&label(labels, "depth", "Depth")),
        esc(&units),
        num_to_string(x0 + 4.0),
        num_to_string(top - 18.0),
        esc(&label(labels, "value", "Value")),
        unit_suffix
    ));
    out.push(format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#333\"/>",
        num_to_string(x0),
        num_to_string(top),
        num_to_string(x1 - x0),
        num_to_string(h)
    ));
    let step = depth_step(depth);
    let mut d = 0.0;
    while d <= depth + 1e-9 {
        let yd = y(d);
        out.push(format!(
            "<line x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\" stroke=\"#555\"/><text x=\"{}\" y=\"{}\" text-anchor=\"end\">{}</text><line x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\" stroke=\"#ddd\"/>",
            num_to_string(x0 - 4.0),
            num_to_string(x0),
            num_to_string(yd),
            num_to_string(yd),
            num_to_string(x0 - 7.0),
            num_to_string(yd + 4.0),
            num_to_string(d),
            num_to_string(x0),
            num_to_string(x1),
            num_to_string(yd),
            num_to_string(yd)
        ));
        d += step;
    }
    let mut v = lo;
    while v <= hi + vstep * 1e-6 {
        let xv = x(v);
        out.push(format!(
            "<line x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\" stroke=\"#ddd\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"10\">{}</text>",
            num_to_string(xv),
            num_to_string(xv),
            num_to_string(top),
            num_to_string(top + h),
            num_to_string(xv),
            num_to_string(top - 6.0),
            esc(&num_to_string(to_precision(v, 6)))
        ));
        v += vstep;
    }
    if !rd.is_empty() {
        let pts: Vec<String> =
            rd.iter().map(|r| format!("{} {}", to_fixed(x(jn(prop(Some(r), "v"))), 1), to_fixed(y(jn(prop(Some(r), "d"))), 1))).collect();
        out.push(format!("<path d=\"M{}\" fill=\"none\" stroke=\"#b3122e\" stroke-width=\"1.5\"/>", pts.join(" L")));
        for r in rd {
            out.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"#b3122e\" data-reading=\"\"/>",
                to_fixed(x(jn(prop(Some(r), "v"))), 1),
                to_fixed(y(jn(prop(Some(r), "d"))), 1)
            ));
        }
    }
    if let Some(wv) = prop(Some(b), "water") {
        if !wv.is_null() && to_number(wv) <= depth {
            out.push(format!(
                "<path d=\"M{} {} h10\" stroke=\"#1f6fb2\" stroke-width=\"2\"/>",
                num_to_string(x0 - 10.0),
                num_to_string(y(to_number(wv)))
            ));
        }
    }
    out.push("</svg>".to_string());
    out.join("")
}

/// `boringSvg(b, { scale, units, labels })`: the log (depth, graphic, USCS, description, blow counts, water).
pub fn boring_svg(b: &Value, opts: Option<&Value>) -> String {
    if prop(Some(b), "kind").and_then(Value::as_str) == Some("probe") {
        return probe_svg(b, opts);
    }
    let pit = prop(Some(b), "kind").and_then(Value::as_str) == Some("pit");
    let scale = opt_num(opts, "scale", 24.0);
    let units = opt_str(opts, "units", "m");
    let labels = prop(opts, "labels");
    let top = 56.0;
    let depth = max(jn(prop(Some(b), "depth")), 1.0);
    let h = depth * scale;
    let w = 640.0;
    let x0 = 70.0;
    let length = jn(prop(Some(b), "length"));
    let width = jn(prop(Some(b), "width"));
    let x1 = x0 + if pit && length > 0.0 { min(260.0, max(40.0, length * scale)) } else { 80.0 };
    let mut out: Vec<String> = Vec::new();
    out.push(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {vh}\" width=\"{w}\" height=\"{vh}\" role=\"img\" font-family=\"sans-serif\" font-size=\"11\"{}>",
        if pit { " data-kind=\"pit\"" } else { "" },
        vh = num_to_string(top + h + 40.0)
    ));
    let pit_part = if pit {
        let mut s = label(labels, "pit", "Trial pit");
        if length > 0.0 {
            s.push(' ');
            s.push_str(&num_to_string(length));
            if width > 0.0 {
                s.push_str(" × ");
                s.push_str(&num_to_string(width));
            }
        }
        s.push_str("  ");
        s
    } else {
        String::new()
    };
    let subtitle = format!(
        "{}x {}  y {}  z {}",
        pit_part,
        to_fixed(jn(prop(Some(b), "x")), 2),
        to_fixed(jn(prop(Some(b), "y")), 2),
        to_fixed(jn(prop(Some(b), "z")), 2)
    );
    out.push(format!(
        "<text x=\"8\" y=\"18\" font-size=\"14\" font-weight=\"bold\">{}</text><text x=\"8\" y=\"34\">{}</text>",
        esc(&name_of(b)),
        esc(&subtitle)
    ));
    out.push(format!(
        "<text x=\"{}\" y=\"{}\" text-anchor=\"end\">{} ({})</text><text x=\"{}\" y=\"{}\">{}</text><text x=\"{}\" y=\"{}\">{}</text><text x=\"{}\" y=\"{}\">{}</text>",
        num_to_string(x0 - 6.0),
        num_to_string(top - 6.0),
        esc(&label(labels, "depth", "Depth")),
        esc(&units),
        num_to_string(x0 + 4.0),
        num_to_string(top - 6.0),
        esc(&label(labels, "soil", "USCS")),
        num_to_string(x1 + 10.0),
        num_to_string(top - 6.0),
        esc(&label(labels, "desc", "Description")),
        num_to_string(w - 40.0),
        num_to_string(top - 6.0),
        esc(&label(labels, "spt", "N"))
    ));
    let step = depth_step(depth);
    let mut d = 0.0;
    while d <= depth + 1e-9 {
        let yd = top + d * scale;
        out.push(format!(
            "<line x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\" stroke=\"#555\"/><text x=\"{}\" y=\"{}\" text-anchor=\"end\">{}</text>",
            num_to_string(x0 - 4.0),
            num_to_string(x0),
            num_to_string(yd),
            num_to_string(yd),
            num_to_string(x0 - 7.0),
            num_to_string(yd + 4.0),
            num_to_string(d)
        ));
        d += step;
    }
    for l in prop(Some(b), "layers").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
        let from = jn(prop(Some(l), "from"));
        let to = jn(prop(Some(l), "to"));
        let y = top + from * scale;
        let hh = (to - from) * scale;
        let soil_s = match prop(Some(l), "soil") {
            Some(v) => to_js_string(v),
            None => "undefined".to_string(),
        };
        let fill = fill_for_soil(&soil_s);
        let ty = y + min(hh - 3.0, 14.0);
        out.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"#333\"/>",
            num_to_string(x0),
            num_to_string(y),
            num_to_string(x1 - x0),
            num_to_string(hh),
            fill
        ));
        out.push(format!("<text x=\"{}\" y=\"{}\">{}</text>", num_to_string(x0 + 4.0), num_to_string(ty), esc(&soil_s)));
        let desc_text = match prop(Some(l), "desc") {
            Some(v) if truthy(Some(v)) => to_js_string(v),
            _ => match prop(labels, "uscs").and_then(|u| u.get(&soil_s)) {
                Some(v) if truthy(Some(v)) => to_js_string(v),
                _ => String::new(),
            },
        };
        out.push(format!("<text x=\"{}\" y=\"{}\">{}</text>", num_to_string(x1 + 10.0), num_to_string(ty), esc(&desc_text)));
        for p in prop(Some(l), "spt").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
            let pd = jn(prop(Some(p), "d"));
            let n_text = match prop(Some(p), "n") {
                Some(v) => to_js_string(v),
                None => "undefined".to_string(),
            };
            out.push(format!(
                "<text x=\"{}\" y=\"{}\">{}</text>",
                num_to_string(w - 40.0),
                num_to_string(top + pd * scale + 4.0),
                esc(&n_text)
            ));
        }
    }
    if let Some(wv) = prop(Some(b), "water") {
        if !wv.is_null() {
            let wd = to_number(wv);
            if wd <= depth {
                let yw = top + wd * scale;
                out.push(format!(
                    "<path d=\"M{} {} h10\" stroke=\"#1f6fb2\" stroke-width=\"2\"/><path d=\"M{} {} l10 -6 l10 6z\" fill=\"#1f6fb2\"/><text x=\"{}\" y=\"{}\" fill=\"#1f6fb2\">{} {}</text>",
                    num_to_string(x0 - 10.0),
                    num_to_string(yw),
                    num_to_string(x0 - 20.0),
                    num_to_string(yw + 6.0),
                    num_to_string(x1 + 10.0),
                    num_to_string(yw - 3.0),
                    esc(&label(labels, "water", "Water")),
                    to_fixed(wd, 1)
                ));
            }
        }
    }
    if pit {
        out.push(format!(
            "<path d=\"M{} {} V{} M{} {} V{}\" stroke=\"#333\" stroke-width=\"3\" fill=\"none\" data-pit-wall=\"\"/>",
            num_to_string(x0),
            num_to_string(top - 10.0),
            num_to_string(top + h),
            num_to_string(x1),
            num_to_string(top - 10.0),
            num_to_string(top + h)
        ));
    }
    out.push("</svg>".to_string());
    out.join("")
}

// ---------------------------------------------------------------------------------------------------------------------------------- soil profile between borings

#[derive(Clone, Copy, Debug)]
struct LinePt {
    x: f64,
    y: f64,
}
fn read_line(line: &Value) -> Vec<LinePt> {
    line.as_array().map_or(Vec::new(), |a| a.iter().map(|p| LinePt { x: jn(prop(Some(p), "x")), y: jn(prop(Some(p), "y")) }).collect())
}
#[derive(Clone, Copy, Debug)]
struct Proj {
    sta: f64,
    off: f64,
}
fn project_line(line: &[LinePt], px: f64, py: f64) -> Option<Proj> {
    let mut best: Option<Proj> = None;
    let mut run = 0.0;
    let mut i = 0;
    while i + 1 < line.len() {
        let Some(a) = line.get(i) else { break };
        let Some(b) = line.get(i + 1) else { break };
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let l2 = dx * dx + dy * dy;
        let l = l2.sqrt();
        if l2 != 0.0 {
            let t = clamp(((px - a.x) * dx + (py - a.y) * dy) / l2, 0.0, 1.0);
            let qx = a.x + t * dx;
            let qy = a.y + t * dy;
            let off = hypot(px - qx, py - qy);
            if best.as_ref().is_none_or(|q| off < q.off) {
                best = Some(Proj { sta: run + t * l, off });
            }
            run += l;
        }
        i += 1;
    }
    best
}
/// `projectToLine(line, p)`: station along and offset across a polyline.
pub fn project_to_line(line: &Value, p: &Value) -> Option<Value> {
    let lp = read_line(line);
    project_line(&lp, jn(prop(Some(p), "x")), jn(prop(Some(p), "y"))).map(|q| crate::jo! { "sta" => q.sta, "off" => q.off })
}

fn pt_val(sta: f64, z: f64) -> Value {
    crate::jo! { "sta" => sta, "z" => z }
}
#[derive(Clone, Debug)]
struct LayerTop {
    top: f64,
    bottom: f64,
    soil: String,
}
fn layer_top(b: &Value, unit: &str) -> Option<LayerTop> {
    let z = jn(prop(Some(b), "z"));
    for l in prop(Some(b), "layers").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
        let u = match prop(Some(l), "unit") {
            Some(v) => to_js_string(v),
            None => continue,
        };
        if u == unit {
            let from = jn(prop(Some(l), "from"));
            let to = jn(prop(Some(l), "to"));
            let soil = match prop(Some(l), "soil") {
                Some(v) => to_js_string(v),
                None => String::new(),
            };
            return Some(LayerTop { top: z - from, bottom: z - to, soil });
        }
    }
    None
}

/// `sectionProfile(borings, line, { width })`: the layers between borings along a line.
pub fn section_profile(borings: &[Value], line: &Value, opts: Option<&Value>) -> Value {
    let lp = read_line(line);
    let width = opt_num(opts, "width", f64::INFINITY);
    let mut pts: Vec<(&Value, Proj)> = Vec::new();
    let mut ticks: Vec<(&Value, Proj)> = Vec::new();
    for b in borings {
        let px = jn(prop(Some(b), "x"));
        let py = jn(prop(Some(b), "y"));
        if let Some(q) = project_line(&lp, px, py) {
            if q.off <= width {
                let is_probe = prop(Some(b), "kind").and_then(Value::as_str) == Some("probe");
                if is_probe {
                    ticks.push((b, q));
                } else {
                    pts.push((b, q));
                }
            }
        }
    }
    crate::js::sort_by(&mut ticks, |p, q| p.1.sta - q.1.sta);
    let mut probes: Vec<Value> = Vec::new();
    for (b, q) in &ticks {
        let mut m = Map::new();
        if let Some(v) = prop(Some(b), "id") {
            m.insert("id".into(), v.clone());
        }
        if let Some(v) = prop(Some(b), "name") {
            m.insert("name".into(), v.clone());
        }
        m.insert("sta".into(), q.sta.j());
        m.insert("off".into(), q.off.j());
        m.insert("depth".into(), jn(prop(Some(b), "depth")).j());
        m.insert("z".into(), jn(prop(Some(b), "z")).j());
        probes.push(Value::Object(m));
    }
    crate::js::sort_by(&mut pts, |p, q| p.1.sta - q.1.sta);
    let mut length = 0.0;
    for i in 0..lp.len().saturating_sub(1) {
        if let (Some(a), Some(b)) = (lp.get(i), lp.get(i + 1)) {
            length += hypot(b.x - a.x, b.y - a.y);
        }
    }
    if pts.is_empty() {
        return crate::jo! {
            "length" => length,
            "borings" => Vec::<Value>::new(),
            "probes" => probes,
            "strata" => Vec::<Value>::new(),
            "ground" => Vec::<Value>::new(),
            "problems" => vec![crate::jo! { "code" => "geo.profile.none" }],
        };
    }
    // the order of the units, top to bottom, over all borings: first appearance fixes the position
    let mut order: Vec<String> = Vec::new();
    for (b, _) in &pts {
        for l in prop(Some(b), "layers").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
            if let Some(v) = prop(Some(l), "unit") {
                let u = to_js_string(v);
                if !order.contains(&u) {
                    order.push(u);
                }
            }
        }
    }
    let mut strata: Vec<Value> = Vec::new();
    for unit in &order {
        let at: Vec<Option<LayerTop>> = pts.iter().map(|(b, _)| layer_top(b, unit)).collect();
        let soil: Option<String> = at.iter().find_map(|x| x.as_ref()).map(|t| t.soil.clone()).filter(|s| !s.is_empty());
        let mut polygons: Vec<Value> = Vec::new();
        for i in 0..pts.len() {
            if i + 1 < pts.len() {
                let sa = pts.get(i).map_or(f64::NAN, |p| p.1.sta);
                let sb = pts.get(i + 1).map_or(f64::NAN, |p| p.1.sta);
                let mid = (sa + sb) / 2.0;
                match (at.get(i).and_then(|x| x.as_ref()), at.get(i + 1).and_then(|x| x.as_ref())) {
                    (Some(a), Some(c)) => {
                        polygons.push(Value::Array(vec![pt_val(sa, a.top), pt_val(sb, c.top), pt_val(sb, c.bottom), pt_val(sa, a.bottom)]))
                    }
                    (Some(a), None) => {
                        polygons.push(Value::Array(vec![pt_val(sa, a.top), pt_val(mid, (a.top + a.bottom) / 2.0), pt_val(sa, a.bottom)]))
                    }
                    (None, Some(c)) => {
                        polygons.push(Value::Array(vec![pt_val(sb, c.top), pt_val(mid, (c.top + c.bottom) / 2.0), pt_val(sb, c.bottom)]))
                    }
                    (None, None) => {}
                }
            }
        }
        let mut s = Map::new();
        s.insert("unit".into(), unit.j());
        s.insert("soil".into(), soil.j());
        s.insert("polygons".into(), Value::Array(polygons));
        strata.push(Value::Object(s));
    }
    let ground: Vec<Value> = pts.iter().map(|(b, p)| crate::jo! { "sta" => p.sta, "z" => jn(prop(Some(b), "z")) }).collect();
    let water: Vec<Value> = pts
        .iter()
        .filter_map(|(b, p)| match prop(Some(b), "water") {
            Some(Value::Null) => None,
            w => Some(crate::jo! { "sta" => p.sta, "z" => jn(prop(Some(b), "z")) - jn(w) }),
        })
        .collect();
    let b_out: Vec<Value> = pts
        .iter()
        .map(|(b, p)| {
            let mut m = Map::new();
            if let Some(v) = prop(Some(b), "id") {
                m.insert("id".into(), v.clone());
            }
            if let Some(v) = prop(Some(b), "name") {
                m.insert("name".into(), v.clone());
            }
            m.insert("kind".into(), point_kind(Some(b)).j());
            m.insert("sta".into(), p.sta.j());
            m.insert("off".into(), p.off.j());
            m.insert("depth".into(), jn(prop(Some(b), "depth")).j());
            m.insert("z".into(), jn(prop(Some(b), "z")).j());
            Value::Object(m)
        })
        .collect();
    crate::jo! {
        "length" => length,
        "probes" => probes,
        "borings" => b_out,
        "strata" => strata,
        "ground" => ground,
        "water" => water,
        "problems" => Vec::<Value>::new(),
    }
}

/// `stackAt(profile, sta)`: the elevation of the top of every unit at one station, top to bottom.
pub fn stack_at(profile: &Value, sta: f64) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let strata = prop(Some(profile), "strata").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    for s in strata {
        let unit = prop(Some(s), "unit").cloned().unwrap_or(Value::Null);
        let soil = prop(Some(s), "soil").cloned().unwrap_or(Value::Null);
        for poly in prop(Some(s), "polygons").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
            let arr = poly.as_array().map_or(&[][..], Vec::as_slice);
            if arr.is_empty() {
                continue;
            }
            let xs: Vec<f64> = arr.iter().map(|q| jn(prop(Some(q), "sta"))).collect();
            let lo = min_all(&xs);
            let hi = max_all(&xs);
            if sta < lo - 1e-9 || sta > hi + 1e-9 {
                continue;
            }
            let mut cuts: Vec<f64> = Vec::new();
            let n = arr.len();
            for i in 0..n {
                let Some(a) = arr.get(i) else { continue };
                let Some(c) = arr.get((i + 1) % n) else { continue };
                let a_sta = jn(prop(Some(a), "sta"));
                let c_sta = jn(prop(Some(c), "sta"));
                if (a_sta - c_sta).abs() < 1e-12 {
                    continue;
                }
                let t = (sta - a_sta) / (c_sta - a_sta);
                if (-1e-9..=1.0 + 1e-9).contains(&t) {
                    let a_z = jn(prop(Some(a), "z"));
                    let c_z = jn(prop(Some(c), "z"));
                    cuts.push(a_z + t * (c_z - a_z));
                }
            }
            if cuts.len() >= 2 {
                let top = max_all(&cuts);
                let bottom = min_all(&cuts);
                let mut m = Map::new();
                m.insert("unit".into(), unit.clone());
                m.insert("soil".into(), soil.clone());
                m.insert("top".into(), top.j());
                m.insert("bottom".into(), bottom.j());
                out.push(Value::Object(m));
                break;
            }
        }
    }
    crate::js::sort_by(&mut out, |p, q| jn(prop(Some(q), "top")) - jn(prop(Some(p), "top")));
    Value::Array(out)
}

/// `profileSvg(profile, { width, height, title })`: the soil profile as a picture.
pub fn profile_svg(profile: &Value, opts: Option<&Value>) -> String {
    let width = opt_num(opts, "width", 700.0);
    let height = opt_num(opts, "height", 300.0);
    let title = opt_str(opts, "title", "");
    let strata = prop(Some(profile), "strata").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let mut zs: Vec<f64> = Vec::new();
    for s in strata {
        for poly in prop(Some(s), "polygons").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
            for q in poly.as_array().map_or(&[][..], Vec::as_slice) {
                zs.push(jn(prop(Some(q), "z")));
            }
        }
    }
    if zs.is_empty() {
        return format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} 40\"><text x=\"8\" y=\"24\">{}</text></svg>",
            num_to_string(width),
            esc(&title)
        );
    }
    let probes_opt = prop(Some(profile), "probes").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let mut tz: Vec<f64> = Vec::new();
    for p in probes_opt {
        let z = jn(prop(Some(p), "z"));
        tz.push(z);
        tz.push(z - jn(prop(Some(p), "depth")));
    }
    let mut all_z = zs.clone();
    all_z.extend(tz.iter().cloned());
    let zmin = min_all(&all_z);
    let zmax = max_all(&all_z);
    let l = max(jn(prop(Some(profile), "length")), 1e-6);
    let m = 30.0;
    let x = |s: f64| m + (s / l) * (width - 2.0 * m);
    let y = |z: f64| m + ((zmax - z) / max(zmax - zmin, 1e-6)) * (height - 2.0 * m);
    let mut out: Vec<String> = Vec::new();
    out.push(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" role=\"img\" font-family=\"sans-serif\" font-size=\"11\">",
        num_to_string(width),
        num_to_string(height),
        num_to_string(width),
        num_to_string(height)
    ));
    out.push(format!("<text x=\"8\" y=\"16\" font-weight=\"bold\">{}</text>", esc(&title)));
    for s in strata {
        let fill = fill_for_soil_val(prop(Some(s), "soil"));
        for poly in prop(Some(s), "polygons").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
            let pts: Vec<String> = poly
                .as_array()
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(|q| format!("{} {}", to_fixed(x(jn(prop(Some(q), "sta"))), 1), to_fixed(y(jn(prop(Some(q), "z"))), 1)))
                .collect();
            out.push(format!("<path d=\"M{}Z\" fill=\"{}\" stroke=\"#444\" stroke-width=\"0.7\"/>", pts.join(" L"), fill));
        }
    }
    if let Some(w) = prop(Some(profile), "water").and_then(Value::as_array) {
        if w.len() > 1 {
            let pts: Vec<String> = w
                .iter()
                .map(|q| format!("{} {}", to_fixed(x(jn(prop(Some(q), "sta"))), 1), to_fixed(y(jn(prop(Some(q), "z"))), 1)))
                .collect();
            out.push(format!(
                "<path d=\"M{}\" fill=\"none\" stroke=\"#1f6fb2\" stroke-width=\"1.5\" stroke-dasharray=\"5 3\"/>",
                pts.join(" L")
            ));
        }
    }
    for b in prop(Some(profile), "borings").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
        let sta = jn(prop(Some(b), "sta"));
        let z = jn(prop(Some(b), "z"));
        let depth = jn(prop(Some(b), "depth"));
        out.push(format!(
            "<line x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\" stroke=\"#222\" stroke-width=\"2\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
            num_to_string(x(sta)),
            num_to_string(x(sta)),
            num_to_string(y(z)),
            num_to_string(y(z - depth)),
            num_to_string(x(sta)),
            num_to_string(y(z) - 4.0),
            esc(&name_of(b))
        ));
    }
    for p in probes_opt {
        let sta = jn(prop(Some(p), "sta"));
        let z = jn(prop(Some(p), "z"));
        let depth = jn(prop(Some(p), "depth"));
        out.push(format!(
            "<line x1=\"{}\" x2=\"{}\" y1=\"{}\" y2=\"{}\" stroke=\"#b3122e\" stroke-width=\"1.5\" stroke-dasharray=\"3 2\" data-probe-tick=\"\"/><path d=\"M{} {} h8\" stroke=\"#b3122e\" stroke-width=\"1.5\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" fill=\"#b3122e\">{} {}</text>",
            num_to_string(x(sta)),
            num_to_string(x(sta)),
            num_to_string(y(z)),
            num_to_string(y(z - depth)),
            num_to_string(x(sta) - 4.0),
            num_to_string(y(z - depth)),
            num_to_string(x(sta)),
            num_to_string(y(z) - 4.0),
            esc(&name_of(p)),
            esc(&num_to_string(fixed_num(jn(prop(Some(p), "depth")), 2)))
        ));
    }
    out.push("</svg>".to_string());
    out.join("")
}

// ---------------------------------------------------------------------------------------------------------------------------------- the investigation plan

fn fin_prop(o: &Value, k: &str) -> Option<f64> {
    prop(Some(o), k).and_then(Value::as_f64).filter(|x| x.is_finite())
}
fn plan_sym(kind: &str, cx: f64, cy: f64) -> String {
    match kind {
        "pit" => format!(
            "<rect x=\"{}\" y=\"{}\" width=\"16\" height=\"10\" fill=\"#fff\" stroke=\"#222\" stroke-width=\"1.5\"/>",
            num_to_string(cx - 8.0),
            num_to_string(cy - 5.0)
        ),
        "probe" => format!(
            "<path d=\"M{} {} L{} {} L{} {}Z\" fill=\"#fff\" stroke=\"#222\" stroke-width=\"1.5\"/>",
            num_to_string(cx),
            num_to_string(cy - 7.0),
            num_to_string(cx + 7.0),
            num_to_string(cy + 5.0),
            num_to_string(cx - 7.0),
            num_to_string(cy + 5.0)
        ),
        _ => format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"6\" fill=\"#fff\" stroke=\"#222\" stroke-width=\"1.5\"/><path d=\"M{} {} h12 M{} {} v12\" stroke=\"#222\"/>",
            num_to_string(cx),
            num_to_string(cy),
            num_to_string(cx - 6.0),
            num_to_string(cy),
            num_to_string(cx),
            num_to_string(cy - 6.0)
        ),
    }
}
/// `investigationPlanSvg(points, { outline, units, labels })`: the investigation points on a plan.
pub fn investigation_plan_svg(points: &[Value], opts: Option<&Value>) -> String {
    let labels = prop(opts, "labels");
    let units = opt_str(opts, "units", "m");
    let pts: Vec<&Value> = points.iter().filter(|p| fin_prop(p, "x").is_some() && fin_prop(p, "y").is_some()).collect();
    let ol: Vec<&Value> = prop(opts, "outline")
        .and_then(Value::as_array)
        .map_or(Vec::new(), |a| a.iter().filter(|p| fin_prop(p, "x").is_some() && fin_prop(p, "y").is_some()).collect());
    let w = 640.0;
    let hgt = 480.0;
    let mx = 60.0;
    let top = 40.0;
    let bottom = 70.0;
    let pw = w - 2.0 * mx - 120.0;
    let ph = hgt - top - bottom;
    let mut xs: Vec<f64> = Vec::new();
    let mut ys: Vec<f64> = Vec::new();
    for p in pts.iter().chain(ol.iter()) {
        xs.push(fin_prop(p, "x").unwrap_or(f64::NAN));
        ys.push(fin_prop(p, "y").unwrap_or(f64::NAN));
    }
    let x0 = if xs.is_empty() { 0.0 } else { min_all(&xs) };
    let x1 = if xs.is_empty() { 1.0 } else { max_all(&xs) };
    let y0 = if ys.is_empty() { 0.0 } else { min_all(&ys) };
    let y1 = if ys.is_empty() { 1.0 } else { max_all(&ys) };
    let sc = min(min(pw / max(x1 - x0, 1e-6), ph / max(y1 - y0, 1e-6)), 1e6);
    let ox = mx + (pw - (x1 - x0) * sc) / 2.0;
    let oy = top + (ph + (y1 - y0) * sc) / 2.0;
    let x = |v: f64| ox + (v - x0) * sc;
    let y = |v: f64| oy - (v - y0) * sc;
    let f = |v: f64| num_to_string(fixed_num(v, 2));
    let mut out: Vec<String> = Vec::new();
    out.push(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" role=\"img\" font-family=\"sans-serif\" font-size=\"11\" data-plan=\"\">",
        num_to_string(w),
        num_to_string(hgt),
        num_to_string(w),
        num_to_string(hgt)
    ));
    if ol.len() > 2 {
        let pts_str: Vec<String> = ol
            .iter()
            .map(|p| {
                format!("{} {}", to_fixed(x(fin_prop(p, "x").unwrap_or(f64::NAN)), 1), to_fixed(y(fin_prop(p, "y").unwrap_or(f64::NAN)), 1))
            })
            .collect();
        out.push(format!(
            "<path d=\"M{}Z\" fill=\"#f4f1ea\" stroke=\"#999\" stroke-dasharray=\"6 3\" data-outline=\"\"/>",
            pts_str.join(" L")
        ));
    }
    for p in &pts {
        let k = point_kind(Some(p));
        let name = name_of(p);
        let cx = fixed_num(x(fin_prop(p, "x").unwrap_or(f64::NAN)), 1);
        let cy = fixed_num(y(fin_prop(p, "y").unwrap_or(f64::NAN)), 1);
        out.push(format!(
            "<g data-point=\"{}\" data-kind=\"{}\">{}<text x=\"{}\" y=\"{}\" font-weight=\"bold\">{}</text><text x=\"{}\" y=\"{}\" font-size=\"10\">{} {} · {} {}</text></g>",
            esc(&name),
            k,
            plan_sym(k, cx, cy),
            num_to_string(cx + 11.0),
            num_to_string(cy - 2.0),
            esc(&name),
            num_to_string(cx + 11.0),
            num_to_string(cy + 10.0),
            esc(&label(labels, "level", "level")),
            f(jn(prop(Some(p), "z"))),
            esc(&label(labels, "depth", "depth")),
            f(jn(prop(Some(p), "depth")))
        ));
    }
    out.push(format!(
        "<g data-north=\"\"><path d=\"M{} {} V{} M{} {} l-5 12 l10 0z\" stroke=\"#222\" fill=\"#222\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-weight=\"bold\">{}</text></g>",
        num_to_string(w - 40.0),
        num_to_string(top + 30.0),
        num_to_string(top),
        num_to_string(w - 40.0),
        num_to_string(top - 4.0),
        num_to_string(w - 40.0),
        num_to_string(top + 44.0),
        esc(&label(labels, "north", "N"))
    ));
    let bar = nice_step((pw / sc) / 5.0, 1.0);
    let bw = bar * sc;
    out.push(format!(
        "<g data-scalebar=\"\"><path d=\"M{} {} h{} M{} {} v8 M{} {} v8\" stroke=\"#222\" stroke-width=\"1.5\" fill=\"none\"/><text x=\"{}\" y=\"{}\">0</text><text x=\"{}\" y=\"{}\" text-anchor=\"middle\">{} {}</text></g>",
        num_to_string(mx),
        num_to_string(hgt - 30.0),
        to_fixed(bw, 1),
        num_to_string(mx),
        num_to_string(hgt - 34.0),
        num_to_string(mx + bw),
        num_to_string(hgt - 34.0),
        num_to_string(mx),
        num_to_string(hgt - 14.0),
        to_fixed(mx + bw, 1),
        num_to_string(hgt - 14.0),
        esc(&num_to_string(to_precision(bar, 6))),
        esc(&units)
    ));
    let lx = w - 150.0;
    let ly = hgt - 110.0;
    let mut legend = format!(
        "<g data-legend=\"\"><text x=\"{}\" y=\"{}\" font-weight=\"bold\">{}</text>",
        num_to_string(lx),
        num_to_string(ly),
        esc(&label(labels, "legend", "Legend"))
    );
    for (i, k) in ["boring", "pit", "probe"].iter().enumerate() {
        let i = i as f64;
        legend.push_str(&plan_sym(k, lx + 10.0, ly + 20.0 + i * 20.0));
        legend.push_str(&format!(
            "<text x=\"{}\" y=\"{}\">{}</text>",
            num_to_string(lx + 26.0),
            num_to_string(ly + 24.0 + i * 20.0),
            esc(&label(
                labels,
                k,
                match *k {
                    "pit" => "Trial pit",
                    "probe" => "Probe",
                    _ => "Boring",
                }
            ))
        ));
    }
    legend.push_str("</g>");
    out.push(legend);
    out.push("</svg>".to_string());
    out.join("")
}

// ---------------------------------------------------------------------------------------------------------------------------------- slope stability

#[derive(Clone, Copy, Debug, Default)]
pub struct Pt {
    pub x: f64,
    pub z: f64,
}
#[derive(Clone, Debug)]
enum Poly {
    Level(f64),
    Pts(Vec<Pt>),
}
fn interp_pts(p: &[Pt], x: f64) -> f64 {
    let n = p.len();
    if n == 0 {
        return f64::NAN;
    }
    let Some(first) = p.first() else { return f64::NAN };
    let Some(last) = p.last() else { return f64::NAN };
    if x <= first.x {
        return first.z;
    }
    if x >= last.x {
        return last.z;
    }
    let mut lo = 0usize;
    let mut hi = n - 1;
    while hi - lo > 1 {
        let m = (lo + hi) / 2;
        if p.get(m).map_or(f64::NAN, |q| q.x) <= x {
            lo = m;
        } else {
            hi = m;
        }
    }
    let a = p.get(lo).copied().unwrap_or_default();
    let b = p.get(hi).copied().unwrap_or_default();
    if b.x == a.x { b.z } else { a.z + ((x - a.x) / (b.x - a.x)) * (b.z - a.z) }
}
impl Poly {
    fn at(&self, x: f64) -> f64 {
        match self {
            Poly::Level(v) => *v,
            Poly::Pts(p) => interp_pts(p, x),
        }
    }
}
fn read_pt(v: &Value) -> Pt {
    Pt { x: jn(prop(Some(v), "x")), z: jn(prop(Some(v), "z")) }
}
fn read_poly(v: Option<&Value>) -> Poly {
    match v {
        Some(Value::Number(n)) => Poly::Level(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Array(a)) => Poly::Pts(a.iter().map(read_pt).collect()),
        _ => Poly::Level(f64::NAN),
    }
}
#[derive(Clone, Debug)]
struct LayerG {
    top: Poly,
    gamma: f64,
    c: f64,
    phi: f64,
    cu: Option<f64>,
}
#[derive(Clone, Copy, Debug)]
struct Surcharge {
    x0: f64,
    x1: f64,
    q: f64,
}
#[derive(Clone, Debug)]
struct Geom {
    ground: Vec<Pt>,
    layers: Vec<LayerG>,
    water: Option<Poly>,
    ru: Option<f64>,
    surcharge: Vec<Surcharge>,
    floor: f64,
    floor_nullish: Option<f64>,
    mirrored: bool,
}
fn parse_geom(v: &Value) -> Geom {
    let ground = prop(Some(v), "ground").and_then(Value::as_array).map_or(Vec::new(), |a| a.iter().map(read_pt).collect());
    let layers = prop(Some(v), "layers").and_then(Value::as_array).map_or(Vec::new(), |a| {
        a.iter()
            .map(|l| LayerG {
                top: read_poly(prop(Some(l), "top")),
                gamma: jn(prop(Some(l), "gamma")),
                c: jn(prop(Some(l), "c")),
                phi: jn(prop(Some(l), "phi")),
                cu: if prop(Some(l), "cu").is_some() { Some(jn(prop(Some(l), "cu"))) } else { None },
            })
            .collect()
    });
    let water = match prop(Some(v), "water") {
        None | Some(Value::Null) => None,
        Some(w) => Some(read_poly(Some(w))),
    };
    let ru = match prop(Some(v), "ru") {
        Some(r) if truthy(Some(r)) => Some(to_number(r)),
        _ => None,
    };
    let surcharge = prop(Some(v), "surcharge").and_then(Value::as_array).map_or(Vec::new(), |a| {
        a.iter().map(|s| Surcharge { x0: jn(prop(Some(s), "x0")), x1: jn(prop(Some(s), "x1")), q: jn(prop(Some(s), "q")) }).collect()
    });
    let fv = prop(Some(v), "floor");
    let floor_nullish = match fv {
        None | Some(Value::Null) => None,
        Some(x) => Some(to_number(x)),
    };
    Geom { ground, layers, water, ru, surcharge, floor: jn(fv), floor_nullish, mirrored: truthy(prop(Some(v), "mirrored")) }
}
fn flip_poly_val(p: Option<&Value>) -> Value {
    match p {
        None => Value::Null,
        Some(v) => match v {
            Value::Array(a) => {
                let mut out: Vec<Value> = Vec::new();
                for q in a.iter().rev() {
                    out.push(crate::jo! { "x" => -jn(prop(Some(q), "x")), "z" => jn(prop(Some(q), "z")) });
                }
                Value::Array(out)
            }
            other => other.clone(),
        },
    }
}
/// `mirrorGeom(geom)`.
pub fn mirror_geom(geom: &Value) -> Value {
    let mut out = geom.as_object().cloned().unwrap_or_default();
    let ground = flip_poly_val(out.get("ground"));
    out.insert("ground".into(), ground);
    let layers: Vec<Value> = out.get("layers").and_then(Value::as_array).map_or(Vec::new(), |a| {
        a.iter()
            .map(|l| {
                let mut m = l.as_object().cloned().unwrap_or_default();
                let top = flip_poly_val(m.get("top"));
                m.insert("top".into(), top);
                Value::Object(m)
            })
            .collect()
    });
    out.insert("layers".into(), Value::Array(layers));
    let water = flip_poly_val(out.get("water"));
    if out.contains_key("water") {
        out.insert("water".into(), water);
    }
    let surcharge: Vec<Value> = out.get("surcharge").and_then(Value::as_array).map_or(Vec::new(), |a| {
        a.iter()
            .map(|s| {
                let x0 = jn(prop(Some(s), "x0"));
                let x1 = jn(prop(Some(s), "x1"));
                let q = prop(Some(s), "q").cloned().unwrap_or(Value::Null);
                let mut m = s.as_object().cloned().unwrap_or_default();
                m.insert("x0".into(), (-x1).j());
                m.insert("x1".into(), (-x0).j());
                m.insert("q".into(), q);
                Value::Object(m)
            })
            .collect()
    });
    out.insert("surcharge".into(), Value::Array(surcharge));
    let mirrored = !truthy(out.get("mirrored"));
    out.insert("mirrored".into(), Value::Bool(mirrored));
    Value::Object(out)
}
/// `faceRight(geom)`: the ground falls toward +x.
pub fn face_right(geom: &Value) -> bool {
    let g: Vec<&Value> = prop(Some(geom), "ground").and_then(Value::as_array).map_or(Vec::new(), |a| a.iter().collect());
    let z0 = g.first().map_or(f64::NAN, |p| jn(prop(Some(p), "z")));
    let z1 = g.last().map_or(f64::NAN, |p| jn(prop(Some(p), "z")));
    z0 >= z1
}

#[derive(Clone, Copy, Debug)]
struct Circle {
    xc: f64,
    zc: f64,
    r: f64,
}
#[derive(Clone, Copy, Debug)]
struct SlipOpts {
    ordinary: bool,
    slices: f64,
    kh: f64,
    tol: f64,
}
fn parse_slip_opts(opts: Option<&Value>) -> SlipOpts {
    let ordinary = prop(opts, "method").and_then(Value::as_str) == Some("ordinary");
    SlipOpts { ordinary, slices: opt_num(opts, "slices", 50.0), kh: opt_num(opts, "kh", 0.0), tol: opt_num(opts, "tol", 1e-5) }
}
#[derive(Clone, Copy, Debug)]
struct Slice {
    x: f64,
    b: f64,
    zb: f64,
    zg: f64,
    w: f64,
    sin_a: f64,
    cos_a: f64,
    c: f64,
    phi: f64,
    u: f64,
    zcg: f64,
}
fn slice_value(s: &Slice) -> Value {
    crate::jo! {
        "x" => s.x, "b" => s.b, "zb" => s.zb, "zg" => s.zg, "W" => s.w,
        "sinA" => s.sin_a, "cosA" => s.cos_a, "c" => s.c, "phi" => s.phi, "u" => s.u, "zcg" => s.zcg,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    NoCutNoSlices,
    NoCutSlices,
    NoDrive,
    Full,
}
#[derive(Clone, Debug)]
struct BishopResult {
    fs: f64,
    ok: bool,
    slices: Vec<Slice>,
    moment: Option<f64>,
    problems: Vec<&'static str>,
    xl: Option<f64>,
    xr: Option<f64>,
    mirrored: bool,
    shape: Shape,
}
fn problems_value(p: &[&'static str]) -> Value {
    Value::Array(p.iter().map(|c| crate::jo! { "code" => *c }).collect())
}
fn bishop_value(r: &BishopResult) -> Value {
    let mut m = Map::new();
    m.insert("fs".into(), r.fs.j());
    m.insert("ok".into(), r.ok.j());
    m.insert("slices".into(), Value::Array(r.slices.iter().map(slice_value).collect()));
    match r.shape {
        Shape::NoCutNoSlices | Shape::NoCutSlices => {
            m.insert("problems".into(), problems_value(&r.problems));
        }
        Shape::NoDrive => {
            m.insert("moment".into(), r.moment.unwrap_or(f64::NAN).j());
            m.insert("problems".into(), problems_value(&r.problems));
            m.insert("xl".into(), r.xl.unwrap_or(f64::NAN).j());
            m.insert("xr".into(), r.xr.unwrap_or(f64::NAN).j());
        }
        Shape::Full => {
            m.insert("moment".into(), r.moment.unwrap_or(f64::NAN).j());
            m.insert("problems".into(), problems_value(&r.problems));
            m.insert("xl".into(), r.xl.unwrap_or(f64::NAN).j());
            m.insert("xr".into(), r.xr.unwrap_or(f64::NAN).j());
            m.insert("mirrored".into(), r.mirrored.j());
        }
    }
    Value::Object(m)
}
struct Root {
    x: f64,
    into: bool,
}
struct Cg {
    roots: Vec<Root>,
    inside0: bool,
}
fn circle_ground(geom: &Geom, c: &Circle) -> Cg {
    let xa = max(geom.ground.first().map_or(f64::NAN, |p| p.x), c.xc - c.r);
    let xb = min(geom.ground.last().map_or(f64::NAN, |p| p.x), c.xc + c.r);
    let n = 400.0;
    let f = |x: f64| -> f64 {
        let d = x - c.xc;
        interp_pts(&geom.ground, x) - (c.zc - max(0.0, c.r * c.r - d * d).sqrt())
    };
    let mut roots: Vec<Root> = Vec::new();
    let mut px = xa;
    let mut pf = f(xa);
    let mut i = 1.0;
    while i <= n {
        let x = xa + ((xb - xa) * i) / n;
        let v = f(x);
        if (pf > 0.0) != (v > 0.0) {
            let mut lo = px;
            let mut hi = x;
            for _ in 0..40 {
                let m = (lo + hi) / 2.0;
                if (f(lo) > 0.0) == (f(m) > 0.0) {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            roots.push(Root { x: (lo + hi) / 2.0, into: v > 0.0 });
        }
        px = x;
        pf = v;
        i += 1.0;
    }
    let inside0 = f(xa) > 0.0;
    Cg { roots, inside0 }
}

fn no_cut(slices: Vec<Slice>) -> BishopResult {
    let shape = if slices.is_empty() { Shape::NoCutNoSlices } else { Shape::NoCutSlices };
    BishopResult {
        fs: f64::NAN,
        ok: false,
        slices,
        moment: None,
        problems: vec!["geo.slope.nocut"],
        xl: None,
        xr: None,
        mirrored: false,
        shape,
    }
}

fn bishop_geom(geom: &Geom, c: &Circle, o: &SlipOpts) -> BishopResult {
    let r = circle_ground(geom, c);
    if r.inside0 {
        return no_cut(Vec::new());
    }
    // the slip surface is the arc between the first crossing into the soil and the next crossing out of it
    let a = r.roots.iter().position(|q| q.into);
    let e = a.and_then(|a| r.roots.iter().enumerate().skip(a + 1).find(|(_, q)| !q.into).map(|(i, _)| i));
    let (xl, xr) = match (a, e) {
        (Some(a), Some(e)) if e > a => {
            let xl = r.roots.get(a).map_or(f64::NAN, |q| q.x);
            let xr = r.roots.get(e).map_or(f64::NAN, |q| q.x);
            (Some(xl), Some(xr))
        }
        _ => (None, None),
    };
    let (Some(xl_v), Some(xr_v)) = (xl, xr) else { return no_cut(Vec::new()) };
    if xr_v - xl_v < 1e-6 {
        return no_cut(Vec::new());
    }
    let mut problems: Vec<&'static str> = Vec::new();
    // slices of equal arc angle (not equal width)
    let n = max(10.0, min(400.0, int32(o.slices)));
    let mut slices: Vec<Slice> = Vec::new();
    let th0 = clamp((xl_v - c.xc) / c.r, -1.0, 1.0).asin();
    let th1 = clamp((xr_v - c.xc) / c.r, -1.0, 1.0).asin();
    let x_at = |i: f64| c.xc + c.r * (th0 + ((th1 - th0) * i) / n).jsin();
    let layer_at = |x: f64, z: f64| -> Option<&LayerG> {
        let mut i = geom.layers.len();
        while i > 0 {
            i -= 1;
            let l = geom.layers.get(i)?;
            if z <= l.top.at(x) + 1e-12 || i == 0 {
                return Some(l);
            }
        }
        None
    };
    let tops = |x: f64| -> Vec<f64> {
        let gz = interp_pts(&geom.ground, x);
        geom.layers.iter().map(|l| min(l.top.at(x), gz)).collect()
    };
    let n_usize = n as usize;
    for i in 0..n_usize {
        let xa = x_at(i as f64);
        let b = x_at(i as f64 + 1.0) - xa;
        let x = xa + b / 2.0;
        let zg = interp_pts(&geom.ground, x);
        let dxc = x - c.xc;
        let h = c.r * c.r - dxc * dxc;
        if h < 0.0 {
            continue;
        }
        let zb = c.zc - max(0.0, h).sqrt();
        if zb >= zg - 1e-9 {
            continue;
        }
        if zb < geom.floor - 1e-9 {
            problems.push("geo.slope.floor");
        }
        // weight: the thickness of each layer between the base and the ground
        let t = tops(x);
        let mut wsum = 0.0;
        let mut zsum = 0.0;
        let nlay = geom.layers.len();
        for k in 0..nlay {
            let hi = min(t.get(k).copied().unwrap_or(f64::NAN), zg);
            let lo = if k + 1 < nlay { min(t.get(k + 1).copied().unwrap_or(f64::NAN), zg) } else { f64::NEG_INFINITY };
            let a = max(lo, zb);
            let top = hi;
            if top > a {
                let gamma = geom.layers.get(k).map_or(f64::NAN, |l| l.gamma);
                let w = gamma * (top - a) * b;
                wsum += w;
                zsum += w * (top + a) / 2.0;
            }
        }
        let mut q = 0.0;
        for s in &geom.surcharge {
            if x >= s.x0 && x <= s.x1 {
                q += s.q * b;
            }
        }
        let wt = wsum + q;
        let zcg = if wt > 0.0 { (zsum + q * zg) / wt } else { zb };
        let (cc, ph) = match layer_at(x, zb + 1e-9) {
            Some(l) => match l.cu {
                Some(cu) => (cu, 0.0),
                None => (l.c, l.phi),
            },
            None => (f64::NAN, f64::NAN),
        };
        let sin_a = -dxc / c.r;
        let cos_a = (max(0.0, 1.0 - sin_a * sin_a)).sqrt();
        let mut u = 0.0;
        if let Some(w) = &geom.water {
            let zw = w.at(x);
            if zw > zb {
                u = G_W * (zw - zb);
            }
        } else if let Some(ru) = geom.ru {
            u = ru * (wsum / b);
        }
        slices.push(Slice { x, b, zb, zg, w: wt, sin_a, cos_a, c: cc, phi: ph, u, zcg });
    }
    if slices.len() < 3 {
        return no_cut(slices);
    }
    let kh_on = o.kh != 0.0 && !o.kh.is_nan();
    let mut drive = 0.0;
    for s in &slices {
        drive += s.w * s.sin_a;
        if kh_on {
            drive += (o.kh * s.w * (c.zc - s.zcg)) / c.r;
        }
    }
    if drive <= 1e-9 {
        return BishopResult {
            fs: f64::INFINITY,
            ok: true,
            slices,
            moment: Some(drive),
            problems: vec!["geo.slope.nodrive"],
            xl: Some(xl_v),
            xr: Some(xr_v),
            mirrored: false,
            shape: Shape::NoDrive,
        };
    }
    let fs_v = if o.ordinary {
        let mut res = 0.0;
        for s in &slices {
            res += (s.c * s.b) / s.cos_a + max(0.0, s.w * s.cos_a - (s.u * s.b) / s.cos_a) * (s.phi * RAD).jtan();
        }
        res / drive
    } else {
        let mut fs = 1.5;
        for _ in 0..200 {
            let mut res = 0.0;
            let mut bad = false;
            for s in &slices {
                let m = s.cos_a + (s.sin_a * (s.phi * RAD).jtan()) / fs;
                if m < 0.2 {
                    bad = true;
                }
                res += (s.c * s.b + max(0.0, s.w - s.u * s.b) * (s.phi * RAD).jtan()) / max(m, 1e-6);
            }
            let next = res / drive;
            if bad && !problems.contains(&"geo.slope.ma") {
                problems.push("geo.slope.ma");
            }
            if (next - fs).abs() < o.tol {
                fs = next;
                break;
            }
            fs = next;
        }
        fs
    };
    BishopResult {
        fs: fs_v,
        ok: fs_v.is_finite(),
        slices,
        moment: Some(drive),
        problems,
        xl: Some(xl_v),
        xr: Some(xr_v),
        mirrored: geom.mirrored,
        shape: Shape::Full,
    }
}

/// `bishop(geom, circle, { method, slices, kh, tol })`: the factor of safety of one circle.
pub fn bishop(geom: &Value, circle: &Value, opts: Option<&Value>) -> Value {
    let c0 = Circle { xc: jn(prop(Some(circle), "xc")), zc: jn(prop(Some(circle), "zc")), r: jn(prop(Some(circle), "R")) };
    let (g, c) = if face_right(geom) {
        (parse_geom(geom), c0)
    } else {
        let m = mirror_geom(geom);
        (parse_geom(&m), Circle { xc: -c0.xc, zc: c0.zc, r: c0.r })
    };
    let o = parse_slip_opts(opts);
    let out = bishop_geom(&g, &c, &o);
    bishop_value(&out)
}

#[derive(Clone, Copy, Debug)]
struct Best {
    xc: f64,
    zc: f64,
    r: f64,
    fs: f64,
    xl: f64,
    xr: f64,
}

#[allow(clippy::too_many_arguments)]
fn scan_cells(
    g: &Geom,
    floor: f64,
    zmax: f64,
    h: f64,
    kx: f64,
    kz: f64,
    nr: f64,
    slices: f64,
    kh: f64,
    ordinary: bool,
    entry: Option<(f64, f64)>,
    x0: f64,
    x1: f64,
    z0: f64,
    z1: f64,
    record: bool,
    best: &mut Option<Best>,
    grid: &mut Vec<(f64, f64, f64)>,
    tried: &mut f64,
) {
    let o = SlipOpts { ordinary, slices, kh, tol: 1e-5 };
    let mut i = 0.0;
    while i <= kx {
        let mut j = 0.0;
        while j <= kz {
            let xc = x0 + ((x1 - x0) * i) / kx;
            let zc = z0 + ((z1 - z0) * j) / kz;
            let mut cell_best: Option<Best> = None;
            // radii from the one that just reaches the floor down to the smallest that cuts the ground
            let r_max = zc - floor;
            let r_min = max(zc - zmax, 0.05 * h) + 1e-3;
            if r_max > r_min {
                let mut radii: Vec<f64> = Vec::new();
                let mut k = 0.0;
                while k < nr {
                    radii.push(r_min + ((r_max - r_min) * (k + 0.5)) / nr);
                    k += 1.0;
                }
                // circles through the face's corners (the toe)
                for p in &g.ground {
                    let d = hypot(p.x - xc, p.z - zc);
                    for f in [0.999, 1.001] {
                        if d * f > r_min && d * f < r_max {
                            radii.push(d * f);
                        }
                    }
                }
                radii.push(r_max * 0.999);
                for rv in radii {
                    *tried += 1.0;
                    let circle = Circle { xc, zc, r: rv };
                    let res = bishop_geom(g, &circle, &o);
                    if !res.ok || !res.fs.is_finite() || res.fs <= 0.0 {
                        continue;
                    }
                    let xl = res.xl.unwrap_or(f64::NAN);
                    let xr = res.xr.unwrap_or(f64::NAN);
                    if let Some((ea, eb)) = entry {
                        if xl < ea || xr > eb {
                            continue;
                        }
                    }
                    if res.problems.contains(&"geo.slope.floor") {
                        continue;
                    }
                    if cell_best.as_ref().is_none_or(|b| res.fs < b.fs) {
                        cell_best = Some(Best { xc, zc, r: rv, fs: res.fs, xl, xr });
                    }
                }
            }
            if let Some(cb) = cell_best {
                if record {
                    grid.push((xc, zc, cb.fs));
                }
                if best.as_ref().is_none_or(|b| cb.fs < b.fs) {
                    *best = Some(cb);
                }
            }
            j += 1.0;
        }
        i += 1.0;
    }
}

/// `searchSlip(geom, { x0, x1, z0, z1, nx, nz, nr, method, slices, kh, entry })`: the critical circle.
pub fn search_slip(geom0: &Value, opts: Option<&Value>) -> Value {
    let mirrored = !face_right(geom0);
    let geom_v = if mirrored { mirror_geom(geom0) } else { geom0.clone() };
    let mut g = parse_geom(&geom_v);
    let xs: Vec<f64> = g.ground.iter().map(|p| p.x).collect();
    let zs: Vec<f64> = g.ground.iter().map(|p| p.z).collect();
    let xmin = min_all(&xs);
    let xmax = max_all(&xs);
    let zmax = max_all(&zs);
    let zmin = min_all(&zs);
    let h = or1(zmax - zmin);
    let floor = g.floor_nullish.unwrap_or(zmin - h);
    let o = opts;
    let mut bx0 = nullish_num(o, "x0").unwrap_or(xmin);
    let mut bx1 = nullish_num(o, "x1").unwrap_or(xmax);
    let mut bz0 = nullish_num(o, "z0").unwrap_or(zmax);
    let mut bz1 = nullish_num(o, "z1").unwrap_or(zmax + 2.5 * h);
    if mirrored && prop(o, "x0").is_some() {
        bx0 = -jn(prop(o, "x1"));
        bx1 = -jn(prop(o, "x0"));
    }
    let nx = nullish_num(o, "nx").unwrap_or(14.0);
    let nz = nullish_num(o, "nz").unwrap_or(10.0);
    let nr = nullish_num(o, "nr").unwrap_or(14.0);
    let slices = nullish_num(o, "slices").unwrap_or(40.0);
    let kh = match prop(o, "kh") {
        Some(v) if truthy(Some(v)) => to_number(v),
        _ => 0.0,
    };
    let ordinary = prop(o, "method").and_then(Value::as_str) == Some("ordinary");
    let entry = match prop(o, "entry") {
        Some(v) if truthy(Some(v)) => match v {
            Value::Array(a) => Some((a.first().map_or(f64::NAN, |x| to_number(x)), a.get(1).map_or(f64::NAN, |x| to_number(x)))),
            _ => Some((f64::NAN, f64::NAN)),
        },
        _ => None,
    };
    g.floor = floor;
    let mut grid: Vec<(f64, f64, f64)> = Vec::new();
    let mut best: Option<Best> = None;
    let mut tried = 0.0;
    scan_cells(&g, floor, zmax, h, nx, nz, nr, slices, kh, ordinary, entry, bx0, bx1, bz0, bz1, true, &mut best, &mut grid, &mut tried);
    let mut round = 0;
    while round < 4 {
        let Some(b) = best else { break };
        let sx = (bx1 - bx0) / nx;
        let sz = (bz1 - bz0) / nz;
        let cx = b.xc;
        let cz = b.zc;
        bx0 = cx - sx;
        bx1 = cx + sx;
        bz0 = max(cz - sz, zmax + 0.01 * h);
        bz1 = cz + sz;
        scan_cells(
            &g, floor, zmax, h, 8.0, 8.0, nr, slices, kh, ordinary, entry, bx0, bx1, bz0, bz1, false, &mut best, &mut grid, &mut tried,
        );
        // refine the radius around the best too
        let mut k = -6.0;
        while k <= 6.0 {
            let Some(b) = best else { break };
            let r = b.r + k * 0.01 * b.r;
            let circle = Circle { xc: b.xc, zc: b.zc, r };
            let res = bishop_geom(&g, &circle, &SlipOpts { ordinary, slices, kh, tol: 1e-5 });
            tried += 1.0;
            if res.ok && res.fs.is_finite() && res.fs > 0.0 && !res.problems.contains(&"geo.slope.floor") && res.fs < b.fs {
                best = Some(Best { xc: b.xc, zc: b.zc, r, fs: res.fs, xl: res.xl.unwrap_or(f64::NAN), xr: res.xr.unwrap_or(f64::NAN) });
            }
            k += 1.0;
        }
        round += 1;
    }
    let grid_values: Vec<Value> = grid
        .iter()
        .map(|&(xc, zc, fs)| {
            let xc = if mirrored { -xc } else { xc };
            crate::jo! { "xc" => xc, "zc" => zc, "fs" => fs }
        })
        .collect();
    let Some(b) = best else {
        return crate::jo! {
            "critical" => Value::Null,
            "grid" => grid_values,
            "tried" => tried,
            "problems" => vec![crate::jo! { "code" => "geo.slope.nocircle" }],
        };
    };
    let final_res =
        bishop_geom(&g, &Circle { xc: b.xc, zc: b.zc, r: b.r }, &SlipOpts { ordinary, slices: max(slices, 80.0), kh, tol: 1e-5 });
    let (xc_out, xl_out, xr_out) = if mirrored { (-b.xc, -b.xr, -b.xl) } else { (b.xc, b.xl, b.xr) };
    let critical = crate::jo! {
        "circle" => crate::jo! { "xc" => xc_out, "zc" => b.zc, "R" => b.r },
        "fs" => final_res.fs,
        "xl" => xl_out,
        "xr" => xr_out,
        "problems" => problems_value(&final_res.problems),
    };
    crate::jo! {
        "critical" => critical,
        "grid" => grid_values,
        "tried" => tried,
        "floor" => floor,
    }
}

/// `FS_TARGETS`: safety-factor ratings the user can change (a placeholder list).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FsTargets {
    pub long: f64,
    pub short: f64,
    pub seismic: f64,
}
impl J for FsTargets {
    fn j(&self) -> Value {
        crate::jo! { "long" => self.long, "short" => self.short, "seismic" => self.seismic }
    }
}
pub const FS_TARGETS: FsTargets = FsTargets { long: 1.5, short: 1.3, seismic: 1.1 };

fn interp_ground_val(geom: &Value, x: f64) -> f64 {
    let pts: Vec<Pt> = prop(Some(geom), "ground").and_then(Value::as_array).map_or(Vec::new(), |a| a.iter().map(read_pt).collect());
    interp_pts(&pts, x)
}

/// `slopeSvg(geom, result, { width, height })`: the slope as a picture.
pub fn slope_svg(geom: &Value, result: &Value, opts: Option<&Value>) -> String {
    let width = opt_num(opts, "width", 700.0);
    let height = opt_num(opts, "height", 380.0);
    let ground: Vec<&Value> = prop(Some(geom), "ground").and_then(Value::as_array).map_or(Vec::new(), |a| a.iter().collect());
    let xs: Vec<f64> = ground.iter().map(|p| jn(prop(Some(p), "x"))).collect();
    let zs: Vec<f64> = ground.iter().map(|p| jn(prop(Some(p), "z"))).collect();
    let floor = match prop(Some(geom), "floor") {
        None | Some(Value::Null) => min_all(&zs) - 5.0,
        Some(v) => to_number(v),
    };
    let crit = prop(Some(result), "critical");
    let circle_v = prop(crit, "circle").filter(|c| truthy(Some(c)));
    let circle = circle_v.map(|c| (jn(prop(Some(c), "xc")), jn(prop(Some(c), "zc")), jn(prop(Some(c), "R"))));
    let (mut x0, mut x1, mut z1) = (min_all(&xs), max_all(&xs), max_all(&zs));
    if let Some((xc, zc, r)) = circle {
        x0 = min(x0, xc - r);
        x1 = max(x1, xc + r);
        z1 = max(z1, zc);
    }
    let z0 = floor;
    let m = 24.0;
    let sc = min((width - 2.0 * m) / or1(x1 - x0), (height - 2.0 * m) / or1(z1 - z0));
    let x = |v: f64| m + (v - x0) * sc;
    let y = |v: f64| m + (z1 - v) * sc;
    let mut out: Vec<String> = Vec::new();
    out.push(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" role=\"img\" font-family=\"sans-serif\" font-size=\"11\">",
        num_to_string(width),
        num_to_string(height),
        num_to_string(width),
        num_to_string(height)
    ));
    let ground_str: Vec<String> =
        ground.iter().map(|p| format!("{} {}", to_fixed(x(jn(prop(Some(p), "x"))), 1), to_fixed(y(jn(prop(Some(p), "z"))), 1))).collect();
    let nx = ground.len();
    if let (Some(first), Some(last)) = (ground.first(), ground.last()) {
        out.push(format!(
            "<path d=\"M{} L{} {} L{} {}Z\" fill=\"#e8e0cf\" stroke=\"#333\"/>",
            ground_str.join(" L"),
            to_fixed(x(jn(prop(Some(last), "x"))), 1),
            to_fixed(y(floor), 1),
            to_fixed(x(jn(prop(Some(first), "x"))), 1),
            to_fixed(y(floor), 1),
        ));
    }
    let _ = nx;
    for l in prop(Some(geom), "layers").and_then(Value::as_array).map_or(&[][..], Vec::as_slice).iter().skip(1) {
        let top = prop(Some(l), "top");
        if !matches!(top, Some(Value::Number(_))) {
            if let Some(arr) = top.and_then(Value::as_array) {
                let pts: Vec<String> = arr
                    .iter()
                    .map(|p| format!("{} {}", to_fixed(x(jn(prop(Some(p), "x"))), 1), to_fixed(y(jn(prop(Some(p), "z"))), 1)))
                    .collect();
                out.push(format!("<path d=\"M{}\" fill=\"none\" stroke=\"#8a7d62\" stroke-dasharray=\"4 3\"/>", pts.join(" L")));
            }
        }
    }
    if let Some(w) = prop(Some(geom), "water") {
        if truthy(Some(w)) && !matches!(w, Value::Number(_)) {
            if let Some(arr) = w.as_array() {
                let pts: Vec<String> = arr
                    .iter()
                    .map(|p| format!("{} {}", to_fixed(x(jn(prop(Some(p), "x"))), 1), to_fixed(y(jn(prop(Some(p), "z"))), 1)))
                    .collect();
                out.push(format!("<path d=\"M{}\" fill=\"none\" stroke=\"#1f6fb2\" stroke-width=\"1.5\"/>", pts.join(" L")));
            }
        }
    }
    if let Some((xc, zc, r)) = circle {
        let xl = jn(prop(crit, "xl"));
        let xr = jn(prop(crit, "xr"));
        let fs = jn(prop(crit, "fs"));
        let a0 = (xl - xc).jatan2(zc - interp_ground_val(geom, xl));
        let a1 = (xr - xc).jatan2(zc - interp_ground_val(geom, xr));
        let mut pts: Vec<String> = Vec::new();
        for i in 0..=60 {
            let i = i as f64;
            let a = a0 + ((a1 - a0) * i) / 60.0;
            let px = xc + r * a.jsin();
            let pz = zc - r * a.jcos();
            pts.push(format!("{} {}", to_fixed(x(px), 1), to_fixed(y(pz), 1)));
        }
        out.push(format!(
            "<path d=\"M{}\" fill=\"none\" stroke=\"#c0392b\" stroke-width=\"2\"/><circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"#c0392b\"/>",
            pts.join(" L"),
            num_to_string(x(xc)),
            num_to_string(y(zc))
        ));
        out.push(format!("<text x=\"{}\" y=\"16\" font-weight=\"bold\">FS {}</text>", num_to_string(m), to_fixed(fs, 2)));
    }
    out.push("</svg>".to_string());
    out.join("")
}

// ---------------------------------------------------------------------------------------------------------------------------------- settlement

/// `influenceCorner(a, b, z)`: vertical stress influence I under the corner of a loaded rectangle (Newmark 1935).
pub fn influence_corner(a: f64, b: f64, z: f64) -> f64 {
    if z <= 0.0 {
        return 0.25;
    }
    let m = a / z;
    let n = b / z;
    let m2 = m * m;
    let n2 = n * n;
    let v = m2 + n2 + 1.0;
    let v1 = m2 * n2;
    let den = v - v1;
    let ang = (2.0 * m * n * v.sqrt()).jatan2(den);
    ((2.0 * m * n * v.sqrt()) / (v + v1) * ((v + 1.0) / v) + if den > 0.0 { ang } else { ang + PI * 0.0 }) / (4.0 * PI)
}
fn stress_rect_at(q: f64, b: f64, l: f64, z: f64, corner: bool) -> f64 {
    if corner { q * influence_corner(b, l, z) } else { 4.0 * q * influence_corner(b / 2.0, l / 2.0, z) }
}
/// `stressRect(q, B, L, z, at)`: under the centre (`at = "centre"`) or a corner.
pub fn stress_rect(q: f64, b: f64, l: f64, z: f64, at: &str) -> f64 {
    stress_rect_at(q, b, l, z, at == "corner")
}
/// `stress2to1(q, B, L, z)`: 2:1 spread.
pub fn stress_2to1(q: f64, b: f64, l: f64, z: f64) -> f64 {
    (q * b * l) / ((b + z) * (l + z))
}
/// `elasticCorner(q, a, b, E, nu)`: elastic settlement of the corner of a flexible rectangle.
pub fn elastic_corner(q: f64, a: f64, b: f64, e: f64, nu: f64) -> f64 {
    let d = hypot(a, b);
    ((q * (1.0 - nu * nu)) / (PI * e)) * (a * ((b + d) / a).ln() + b * ((a + d) / b).ln())
}
/// `elasticCentre(q, B, L, E, nu)`: centre settlement of a flexible B × L footing.
pub fn elastic_centre(q: f64, b: f64, l: f64, e: f64, nu: f64) -> f64 {
    4.0 * elastic_corner(q, b / 2.0, l / 2.0, e, nu)
}

/// `settlement({ layers, load, water, ground, step })`: one-dimensional settlement of a stack of layers under a footing.
pub fn settlement(input: &Value) -> Value {
    let layers = prop(Some(input), "layers").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let load = prop(Some(input), "load");
    let water: Option<f64> = match prop(Some(input), "water") {
        None | Some(Value::Null) => None,
        Some(v) => Some(to_number(v)),
    };
    let ground: Option<f64> = match prop(Some(input), "ground") {
        None | Some(Value::Null) => None,
        Some(v) => Some(to_number(v)),
    };
    let step = opt_num(Some(input), "step", 1.0);
    let first_top = layers.first().map_or(f64::NAN, |l| jn(prop(Some(l), "top")));
    let base = match prop(load, "depth") {
        Some(v) if !v.is_null() => to_number(v),
        _ => ground.unwrap_or(first_top),
    };
    let zt_top = ground.unwrap_or(first_top);
    let sigma_at = |z: f64| -> f64 {
        let mut s = 0.0;
        for l in layers {
            let ltop = jn(prop(Some(l), "top"));
            let lbot = jn(prop(Some(l), "bottom"));
            let hi = min(zt_top, ltop);
            let lo = max(z, lbot);
            if hi > lo {
                let dry = match water {
                    None => hi - lo,
                    Some(w) => max(0.0, hi - max(lo, w)),
                };
                let wet = hi - lo - dry;
                let gamma = jn(prop(Some(l), "gamma"));
                let gsat = nullish_num(Some(l), "gammaSat").unwrap_or(gamma);
                s += dry * gamma + wet * (gsat - G_W);
            }
            if lbot <= z {
                break;
            }
        }
        s
    };
    let mut rows: Vec<Value> = Vec::new();
    let mut sc = 0.0;
    let mut si = 0.0;
    for (li, l) in layers.iter().enumerate() {
        let top = min(jn(prop(Some(l), "top")), base);
        let bot = jn(prop(Some(l), "bottom"));
        if top <= bot {
            continue;
        }
        let n = max(1.0, ((top - bot) / step).ceil());
        let dz = (top - bot) / n;
        let mut i = 0.0;
        while i < n {
            let zm = top - (i + 0.5) * dz;
            let depth = base - zm;
            let q = jn(prop(load, "q"));
            let lbq = jn(prop(load, "B"));
            let ll = jn(prop(load, "L"));
            let dsig = if prop(load, "method").and_then(Value::as_str) == Some("2:1") {
                stress_2to1(q, lbq, ll, depth)
            } else {
                stress_rect_at(q, lbq, ll, depth, prop(load, "at").and_then(Value::as_str) == Some("corner"))
            };
            if prop(Some(l), "cc").is_some() && prop(Some(l), "e0").is_some() {
                let cc = jn(prop(Some(l), "cc"));
                let e0 = jn(prop(Some(l), "e0"));
                let s0 = max(sigma_at(zm), 0.1);
                let sf = s0 + dsig;
                let sc0 = nullish_num(Some(l), "sigmaC").unwrap_or(s0);
                let cs = nullish_num(Some(l), "cs").unwrap_or(cc / 5.0);
                let s = if sc0 <= s0 * 1.0001 {
                    (cc * dz) / (1.0 + e0) * log10(sf / s0)
                } else if sf <= sc0 {
                    (cs * dz) / (1.0 + e0) * log10(sf / s0)
                } else {
                    ((cs * dz) / (1.0 + e0)) * log10(sc0 / s0) + ((cc * dz) / (1.0 + e0)) * log10(sf / sc0)
                };
                rows.push(crate::jo! {
                    "layer" => li, "z" => zm, "depth" => depth, "sigma0" => s0, "dsigma" => dsig,
                    "s" => s, "kind" => "consolidation",
                });
                sc += s;
            } else if let Some(es_v) = prop(Some(l), "es").filter(|v| truthy(Some(v))) {
                let es = to_number(es_v);
                let nu = nullish_num(Some(l), "nu").unwrap_or(0.0);
                let s = (dsig / es) * dz * (1.0 - nu * 0.0);
                rows.push(crate::jo! {
                    "layer" => li, "z" => zm, "depth" => depth, "sigma0" => max(sigma_at(zm), 0.0),
                    "dsigma" => dsig, "s" => s, "kind" => "immediate",
                });
                si += s;
            }
            i += 1.0;
        }
    }
    crate::jo! { "consolidation" => sc, "immediate" => si, "total" => sc + si, "rows" => rows }
}

/// `degreeOfConsolidation(Tv)`: Terzaghi's series.
pub fn degree_of_consolidation(tv: f64) -> f64 {
    if tv <= 0.0 {
        return 0.0;
    }
    let mut s = 0.0;
    for m in 0..200 {
        let m = m as f64;
        let mm = (PI * (2.0 * m + 1.0)) / 2.0;
        s += (2.0 / (mm * mm)) * (-(mm * mm * tv)).exp();
        if mm * mm * tv > 60.0 {
            break;
        }
    }
    1.0 - s
}
/// `timeFactor(U)`: time factor for a degree of consolidation (bisection).
pub fn time_factor(u: f64) -> f64 {
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return f64::INFINITY;
    }
    let mut lo = 0.0;
    let mut hi = 10.0;
    for _ in 0..80 {
        let mid = (lo + hi) / 2.0;
        if degree_of_consolidation(mid) < u {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}
/// `timeFor(U, Hdr, cv)`.
pub fn time_for(u: f64, hdr: f64, cv: f64) -> f64 {
    (time_factor(u) * hdr * hdr) / cv
}
/// `timeCurve(sFinal, Hdr, cv, tMax, n)`: `[{ t, U, s }]`.
pub fn time_curve(s_final: f64, hdr: f64, cv: f64, t_max: f64, n: Option<f64>) -> Value {
    let n = n.unwrap_or(40.0);
    let mut out: Vec<Value> = Vec::new();
    let mut i = 0.0;
    while i <= n {
        let t = (t_max * i) / n;
        let u = degree_of_consolidation((cv * t) / (hdr * hdr));
        out.push(crate::jo! { "t" => t, "U" => u, "s" => s_final * u });
        i += 1.0;
    }
    Value::Array(out)
}
/// `secondary(Calpha, H, ep, t1, t2)`: secondary compression between t1 and t2.
pub fn secondary(calpha: f64, h: f64, ep: f64, t1: f64, t2: f64) -> f64 {
    ((calpha * h) / (1.0 + ep)) * log10(t2 / t1)
}
/// `checkSettlement(res, { total, differential })`: the reviewer checks.
pub fn check_settlement(res: &Value, opts: Option<&Value>) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let total_opt = match prop(opts, "total") {
        None => Some(0.025),
        Some(Value::Null) => None,
        Some(v) => {
            if truthy(Some(v)) {
                Some(to_number(v))
            } else {
                None
            }
        }
    };
    if let Some(total) = total_opt {
        let rt = jn(prop(Some(res), "total"));
        if rt > total {
            out.push(crate::jo! { "code" => "geo.settle.total", "value" => rt, "limit" => total });
        }
    }
    let diff_opt = match prop(opts, "differential") {
        None | Some(Value::Null) => None,
        Some(v) => {
            if truthy(Some(v)) {
                Some(to_number(v))
            } else {
                None
            }
        }
    };
    if let Some(d) = diff_opt {
        let rd = jn(prop(Some(res), "differential"));
        if rd > d {
            out.push(crate::jo! { "code" => "geo.settle.diff", "value" => rd, "limit" => d });
        }
    }
    Value::Array(out)
}
/// `checkSlope(fs, { target })`: the factor-of-safety check.
pub fn check_slope(fs: f64, opts: Option<&Value>) -> Value {
    let target = opt_num(opts, "target", FS_TARGETS.long);
    if fs < target {
        Value::Array(vec![crate::jo! { "code" => "geo.slope.low", "value" => fs, "limit" => target }])
    } else {
        Value::Array(Vec::new())
    }
}
