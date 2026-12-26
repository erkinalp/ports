//! corbel.js — a concrete corbel (bracket) on a column, checked to ACI 318-19 16.5 (MW.1055). No DOM.
//!
//! - [`clean_corbel`] / [`clean_corbels`]: a saved corbel with every number clamped (none save as before).
//! - [`check_corbel`]: the worked checks (`scope`, `nuc-used`/`nuc-raised`, `shear-max`, `shear-friction`,
//!   `bending`, `pull`, `main-steel`, `ties`, `outer-depth`, `bearing`, `bearing-edge`, the not-checked notes) and the
//!   figures the drawing uses (`d`, `mu`, `phi`, `Nuc`, `Avf`, `Af`, `An`, `Asc`, `Ah`, `mu_kNm`, `Mu`).
//! - [`corbel_drawing`]: the section to scale (mm, y down), paths / texts / circles the way rc/sheets.js builds one.
//! - [`bending_steel`]: Af from Mu = φ·Af·fy·(d − a/2), a = Af·fy/(0.85·fc·bw), by the quadratic's smaller root.
//!
//! Units: kN, kN·m, mm, MPa (N inside the formulas), areas mm². Every line of a corbel takes φ = 0.75
//! (Table 21.2.1); bearing on the plate takes 0.65 (22.8). Not checked, and said so as notes: anchorage of the main
//! bars, the column, seismic detailing. Inputs to the checks and the drawing are the cleaned corbel's numbers (the
//! reference spreads a raw record over the defaults; raw non-numeric fields give the same NaN / null as the JS).
//!
//! Expected values in the tests are a Node run of the reference (`tests/data/corbel_oracle.json`).
//! Open: the Corbels tab (`corbel-ui.js`) is a UI slice; the model reads and saves `state.corbels` through [`clean_corbels`] (DET-022).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::manual_let_else,
    clippy::too_many_lines
)]

use crate::js::{atan2, cos, max, min, num_to_string, round, sin, slice16, to_js_string, to_number, trim};
use crate::rebar::{Bar, bar};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

/// `PHI`: every line of a corbel takes 0.75 (ACI 318-19 Table 21.2.1).
pub const PHI: f64 = 0.75;
/// `PHI_BEARING`: bearing on the plate takes 0.65 (22.8).
pub const PHI_BEARING: f64 = 0.65;

/// `CORBEL_DEFAULTS`.
pub fn corbel_defaults() -> Value {
    json!({ "bw": 400, "h": 500, "h1": 300, "proj": 300, "cover": 40, "av": 150, "Vu": 300, "Nuc": 60, "fc": 35, "fy": 420, "lambda": 1, "surface": "monolithic", "prevented": false, "bl": 150, "bb": 300, "mainN": 3, "mainBar": "#6", "tieN": 3, "tieBar": "#3" })
}

static NULL: Value = Value::Null;

/// A JSON number as JS writes it (`-0` as `0`, whole numbers without `.0`, non-finite as `null`).
fn njson(x: f64) -> Value {
    if !x.is_finite() {
        Value::Null
    } else if x.fract() == 0.0 && x.abs() < 9.0e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}
/// `r1(v) = Math.round(v * 10) / 10`.
fn r1(v: f64) -> f64 {
    round(v * 10.0) / 10.0
}
/// `r2(v) = Math.round(v * 100) / 100`.
fn r2(v: f64) -> f64 {
    round(v * 100.0) / 100.0
}
/// `ri(v) = Number.isFinite(v) ? Math.round(v) : '∞'`.
fn ri(v: f64) -> Value {
    if v.is_finite() { njson(round(v)) } else { Value::String("∞".into()) }
}
/// `Number(v)` of a JSON value.
fn jn(v: &Value) -> f64 {
    to_number(v)
}
/// `{ ...CORBEL_DEFAULTS, ...c0 }`.
fn spread(c0: &Value) -> Map<String, Value> {
    let mut m = match corbel_defaults() {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    if let Some(o) = c0.as_object() {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    m
}
fn field<'a>(m: &'a Map<String, Value>, k: &str) -> &'a Value {
    m.get(k).unwrap_or(&NULL)
}
/// `BARS.get(name) || BARS.get('#N')`.
fn bar_or(v: &Value, fallback: &str) -> Option<&'static Bar> {
    v.as_str().and_then(bar).or_else(|| bar(fallback))
}

/// `fin(v, lo, hi, d)`: `Number(v)` in range, else `d`.
fn fin(v: Option<&Value>, lo: f64, hi: f64, d: f64) -> f64 {
    let n = match v {
        Some(x) => jn(x),
        None => f64::NAN,
    };
    if n.is_finite() && n >= lo && n <= hi { n } else { d }
}
/// `idOf(v, d) = typeof v === 'string' && /^[A-Za-z0-9_-]{1,40}$/.test(v) ? v : d`.
fn id_of(v: Option<&Value>, d: &str) -> Value {
    match v {
        Some(Value::String(s)) => {
            let b = s.as_bytes();
            if !b.is_empty() && b.len() <= 40 && b.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
                Value::String(s.clone())
            } else {
                Value::String(d.into())
            }
        }
        _ => Value::String(d.into()),
    }
}

/// `cleanCorbel(c)`: the stored corbel, every number clamped, or null when the value is not a record.
pub fn clean_corbel(c: Option<&Value>) -> Option<Value> {
    let obj = match c {
        None | Some(Value::Null) | Some(Value::String(_)) | Some(Value::Number(_)) | Some(Value::Bool(_)) => return None,
        Some(v) => v,
    };
    let get = |k: &str| -> Option<&Value> {
        // arrays are objects in JS, but carry none of the named fields
        obj.as_object().and_then(|m| m.get(k))
    };
    let id = id_of(get("id"), "cb1");
    let name = match get("name") {
        Some(Value::String(s)) => {
            let replaced: String = s.chars().map(|ch| if (ch as u32) < 0x20 { ' ' } else { ch }).collect();
            let cut = slice16(trim(&replaced), 60);
            if cut.is_empty() { "Corbel".into() } else { cut }
        }
        _ => "Corbel".into(),
    };
    let num_in = |k: &str, lo: f64, hi: f64, d: f64| -> Value { njson(fin(get(k), lo, hi, d)) };
    let main_n = njson(round(fin(get("mainN"), 0.0, 50.0, 3.0)));
    let tie_n = njson(round(fin(get("tieN"), 0.0, 50.0, 3.0)));
    let main_bar = match get("mainBar") {
        Some(Value::String(s)) if bar(s).is_some() => Value::String(s.clone()),
        _ => Value::String("#6".into()),
    };
    let tie_bar = match get("tieBar") {
        Some(Value::String(s)) if bar(s).is_some() => Value::String(s.clone()),
        _ => Value::String("#3".into()),
    };
    let surface = match get("surface") {
        Some(Value::String(s)) if s == "hardened" => Value::String("hardened".into()),
        _ => Value::String("monolithic".into()),
    };
    let prevented = Value::Bool(matches!(get("prevented"), Some(Value::Bool(true))));
    Some(json!({
        "id": id,
        "name": name,
        "bw": num_in("bw", 50.0, 5000.0, 400.0),
        "h": num_in("h", 100.0, 5000.0, 500.0),
        "h1": num_in("h1", 50.0, 5000.0, 300.0),
        "proj": num_in("proj", 50.0, 5000.0, 300.0),
        "cover": num_in("cover", 0.0, 200.0, 40.0),
        "av": num_in("av", 0.0, 5000.0, 150.0),
        "Vu": num_in("Vu", 0.0, 1e6, 300.0),
        "Nuc": num_in("Nuc", 0.0, 1e6, 60.0),
        "fc": num_in("fc", 10.0, 100.0, 35.0),
        "fy": num_in("fy", 200.0, 700.0, 420.0),
        "lambda": num_in("lambda", 0.5, 1.0, 1.0),
        "surface": surface,
        "prevented": prevented,
        "bl": num_in("bl", 10.0, 5000.0, 150.0),
        "bb": num_in("bb", 10.0, 5000.0, 300.0),
        "mainN": main_n,
        "mainBar": main_bar,
        "tieN": tie_n,
        "tieBar": tie_bar,
    }))
}

/// `cleanCorbels(list)`: up to 50 cleaned corbels; a repeated id gains an `x`; non-records are skipped.
pub fn clean_corbels(list: &Value) -> Vec<Value> {
    let items: &[Value] = list.as_array().map_or(&[], Vec::as_slice);
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for c in items.iter().take(50) {
        let Some(mut k) = clean_corbel(Some(c)) else { continue };
        loop {
            let id = k.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            if seen.insert(id) {
                break;
            }
            if let Value::Object(m) = &mut k {
                if let Some(Value::String(s)) = m.get_mut("id") {
                    s.push('x');
                }
            }
        }
        out.push(k);
    }
    out
}

/// `bendingSteel(Mu, d, bw, fc, fy, phi)`: the tension steel for Mu at the face (mm²), Infinity when the section
/// cannot carry it. N, mm, MPa inside.
pub fn bending_steel(mu: f64, d: f64, bw: f64, fc: f64, fy: f64, phi: f64) -> f64 {
    if mu <= 0.0 {
        return 0.0;
    }
    let a = phi * fy * fy / (1.7 * fc * bw);
    let b = phi * fy * d;
    let disc = b * b - 4.0 * a * mu;
    if disc < 0.0 { f64::INFINITY } else { (b - disc.sqrt()) / (2.0 * a) }
}

/// A worked line with its ratio and status: `mk(id, clause, demand, capacity, unit, vars)`.
fn mk(id: &str, clause: &str, demand: &Value, dem: f64, capacity: f64, unit: &str, vars: Value) -> Value {
    let ratio = if capacity > 0.0 {
        dem / capacity
    } else if dem > 0.0 {
        f64::INFINITY
    } else {
        0.0
    };
    let status = if ratio <= 1.0 + 1e-9 { "ok" } else { "fail" };
    json!({
        "id": id,
        "clause": clause,
        "demand": demand,
        "capacity": njson(capacity),
        "unit": unit,
        "ratio": njson(ratio),
        "status": status,
        "vars": vars,
    })
}
/// A note with no pass or fail of its own: `note(id, clause, vars)`.
fn note(id: &str, clause: &str, vars: Value) -> Value {
    json!({
        "id": id,
        "clause": clause,
        "status": "note",
        "unit": "",
        "demand": 0,
        "capacity": 0,
        "ratio": 0,
        "vars": vars,
    })
}
/// A worked line with no pass or fail of its own: `calc(id, clause, unit, vars)`.
fn calc(id: &str, clause: &str, unit: &str, vars: Value) -> Value {
    json!({
        "id": id,
        "clause": clause,
        "status": "ok",
        "calc": true,
        "unit": unit,
        "demand": 0,
        "capacity": 0,
        "ratio": 0,
        "vars": vars,
    })
}

/// `checkCorbel(c)`: the checks and the figures the drawing uses. `c` may carry `d` (mm) to override the depth taken
/// from h, cover and the main bar.
pub fn check_corbel(c0: &Value) -> Value {
    let c = spread(c0);
    let Some(main) = bar_or(field(&c, "mainBar"), "#6") else { return Value::Null };
    let Some(tie) = bar_or(field(&c, "tieBar"), "#3") else { return Value::Null };
    let h = jn(field(&c, "h"));
    let cover = jn(field(&c, "cover"));
    let proj = jn(field(&c, "proj"));
    let av = jn(field(&c, "av"));
    let bl = jn(field(&c, "bl"));
    let bb = jn(field(&c, "bb"));
    let bw = jn(field(&c, "bw"));
    let fc = jn(field(&c, "fc"));
    let fy_raw = field(&c, "fy").clone();
    let fy = jn(&fy_raw);
    let lam = jn(field(&c, "lambda"));
    let vu_raw = field(&c, "Vu").clone();
    let vu_k = jn(&vu_raw);
    let nuc_raw = field(&c, "Nuc").clone();
    let h1 = jn(field(&c, "h1"));
    // c0.d > 0 (Number coercion) overrides the depth; the raw value is the figure.
    let d_override = c0.as_object().and_then(|o| o.get("d")).filter(|v| jn(v) > 0.0);
    let d = match d_override {
        Some(v) => jn(v),
        None => h - cover - main.db / 2.0,
    };
    let cb = h - d;
    let vu = vu_k * 1000.0;
    let mono = field(&c, "surface").as_str() != Some("hardened");
    let lam_is_one = field(&c, "lambda").as_f64() == Some(1.0);
    let prevented = matches!(field(&c, "prevented"), Value::Bool(true));
    let mu = (if mono { 1.4 } else { 1.0 }) * lam;

    // figures in the reference's insertion order: d, mu, phi, Nuc, Avf, Af, An, Asc, Ah; then mu_kNm, Mu.
    let mut figures = Map::new();
    figures.insert(
        "d".into(),
        match d_override {
            Some(v) => v.clone(),
            None => njson(d),
        },
    );
    figures.insert("mu".into(), json!(0));
    figures.insert("phi".into(), njson(PHI));
    figures.insert("Nuc".into(), nuc_raw.clone());
    for k in ["Avf", "Af", "An", "Asc", "Ah"] {
        figures.insert(k.into(), json!(0));
    }

    let mut checks: Vec<Value> = Vec::new();
    let ratio_av = if d > 0.0 { av / d } else { f64::INFINITY };
    let in_scope = ratio_av <= 1.0 + 1e-9 && jn(&nuc_raw) <= vu_k + 1e-9;
    let second = if vu_k > 0.0 { jn(&nuc_raw) / vu_k } else { 0.0 };
    let demand = max(ratio_av, second);
    checks.push(mk(
        "scope",
        "ACI 318-19 16.5.1",
        &njson(demand),
        demand,
        1.0,
        "",
        json!({ "av": njson(r1(av)), "d": njson(r1(d)), "ratio": njson(r2(ratio_av)), "Nuc": njson(r1(jn(&nuc_raw))), "Vu": njson(r1(vu_k)) }),
    ));
    if !in_scope {
        if let Some(Value::Object(m)) = checks.first_mut() {
            m.insert("status".into(), json!("fail"));
        }
        return json!({ "checks": checks, "figures": Value::Object(figures) });
    }

    // the horizontal force, never less than 0.2 Vu unless the bearing detail prevents tension (16.5.4.3)
    let mut nuc_val = nuc_raw.clone();
    let raised = !prevented && jn(&nuc_raw) < 0.2 * vu_k - 1e-9;
    if raised {
        nuc_val = njson(0.2 * vu_k);
    }
    figures.insert("Nuc".into(), nuc_val.clone());
    checks.push(if raised {
        note("nuc-raised", "ACI 318-19 16.5.4.3", json!({ "typed": njson(r1(jn(&nuc_raw))), "used": njson(r1(jn(&nuc_val))) }))
    } else {
        note("nuc-used", "ACI 318-19 16.5.4.3", json!({ "used": njson(r1(jn(&nuc_val))), "prevented": field(&c, "prevented").clone() }))
    });
    let nn = jn(&nuc_val) * 1000.0;

    // greatest shear (16.5.2), normal-weight concrete cast with the column only
    if mono && lam_is_one {
        let lim = min(min(0.2 * fc * bw * d, (3.3 + 0.08 * fc) * bw * d), 11.0 * bw * d);
        let cap = PHI * lim / 1000.0;
        checks.push(mk(
            "shear-max",
            "ACI 318-19 16.5.2",
            &vu_raw,
            vu_k,
            cap,
            "kN",
            json!({ "Vu": njson(r1(vu_k)), "lim": njson(r1(cap)) }),
        ));
    } else {
        checks.push(note("shear-max", "ACI 318-19 16.5.2", json!({ "why": if mono { "light" } else { "hardened" } })));
    }

    // shear friction (22.9.4)
    let avf = vu / (PHI * fy * mu);
    figures.insert("mu".into(), njson(mu));
    figures.insert("Avf".into(), njson(avf));
    checks.push(calc("shear-friction", "ACI 318-19 22.9", "mm²", json!({ "Avf": ri(avf), "mu": njson(r2(mu)), "fy": fy_raw })));

    // bending at the face, 16.5.4.3
    let mu_face = vu * av + nn * cb;
    let af = bending_steel(mu_face, d, bw, fc, fy, PHI);
    let an = nn / (PHI * fy);
    figures.insert("mu_kNm".into(), njson(mu_face / 1e6));
    figures.insert("Mu".into(), njson(mu_face / 1e6));
    figures.insert("Af".into(), njson(af));
    figures.insert("An".into(), njson(an));
    checks.push(calc("bending", "ACI 318-19 16.5.4", "mm²", json!({ "Mu": njson(r2(mu_face / 1e6)), "Af": ri(af) })));
    checks.push(calc("pull", "ACI 318-19 16.5.4", "mm²", json!({ "An": ri(an) })));

    // main tension steel (16.5.5.1 and the least amount)
    let amin = 0.04 * (fc / fy) * bw * d;
    let asc = max(max(af + an, (2.0 / 3.0) * avf + an), amin);
    figures.insert("Asc".into(), njson(asc));
    let provided = jn(field(&c, "mainN")) * main.area;
    checks.push(mk(
        "main-steel",
        "ACI 318-19 16.5.5.1",
        &njson(asc),
        asc,
        provided,
        "mm²",
        json!({
            "req": ri(asc),
            "n": field(&c, "mainN").clone(),
            "bar": field(&c, "mainBar").clone(),
            "prov": ri(provided),
            "Af": ri(af),
            "Avf23": ri(2.0 * avf / 3.0 + an),
            "Amin": ri(amin),
        }),
    ));
    // closed ties (16.5.5.2): from the REQUIRED Asc, spread over the upper two thirds of d below the main bars
    let ah = 0.5 * (asc - an);
    figures.insert("Ah".into(), njson(ah));
    let tie_prov = jn(field(&c, "tieN")) * 2.0 * tie.area;
    checks.push(mk(
        "ties",
        "ACI 318-19 16.5.5.2",
        &njson(ah),
        ah,
        tie_prov,
        "mm²",
        json!({
            "req": ri(ah),
            "n": field(&c, "tieN").clone(),
            "bar": field(&c, "tieBar").clone(),
            "prov": ri(tie_prov),
            "within": njson(round(2.0 * d / 3.0)),
        }),
    ));
    // depth at the outer edge
    checks.push(mk(
        "outer-depth",
        "ACI 318-19 16.5.1",
        &njson(0.5 * d),
        0.5 * d,
        h1 - cb,
        "mm",
        json!({ "h1": njson(r1(h1)), "eff": njson(r1(h1 - cb)), "need": njson(r1(0.5 * d)) }),
    ));
    // bearing under the plate (22.8): no increase for a larger supporting area
    let a1 = bl * bb;
    let bn = PHI_BEARING * 0.85 * fc * a1 / 1000.0;
    checks.push(mk(
        "bearing",
        "ACI 318-19 22.8",
        &vu_raw,
        vu_k,
        bn,
        "kN",
        json!({ "Vu": njson(r1(vu_k)), "cap": njson(r1(bn)), "area": njson(round(a1)), "a1": "none" }),
    ));
    let edge = av + bl / 2.0;
    if edge > proj - cover + 1e-9 || bb > bw + 1e-9 {
        checks.push(note(
            "bearing-edge",
            "ACI 318-19 16.5.1",
            json!({ "edge": njson(r1(edge)), "limit": njson(r1(proj - cover)), "bb": njson(r1(bb)), "bw": njson(r1(bw)) }),
        ));
    }
    // not checked
    for k in ["anchorage", "column", "seismic"] {
        checks.push(note(&format!("not-{k}"), "ACI 318-19 16.5.6", json!({})));
    }
    json!({ "checks": checks, "figures": Value::Object(figures) })
}

/// A path `{ k, d }`: coordinates rounded with `r1`, formatted as JS writes numbers (`NaN`, `Infinity`, `0`).
fn push_path(paths: &mut Vec<Value>, k: &str, pts: &[(f64, f64)]) {
    let mut d = String::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        if i > 0 {
            d.push(' ');
        }
        d.push(if i == 0 { 'M' } else { 'L' });
        d.push_str(&num_to_string(r1(*x)));
        d.push(' ');
        d.push_str(&num_to_string(r1(*y)));
    }
    paths.push(json!({ "k": k, "d": d }));
}
/// A text `{ x, y, s, a }`.
fn push_text(texts: &mut Vec<Value>, x: f64, y: f64, s: String, a: &str) {
    texts.push(json!({ "x": njson(r1(x)), "y": njson(r1(y)), "s": s, "a": a }));
}
/// A circle `{ cx, cy, r }`.
fn push_circle(circles: &mut Vec<Value>, cx: f64, cy: f64, r: f64) {
    circles.push(json!({ "cx": njson(r1(cx)), "cy": njson(r1(cy)), "r": njson(r1(r)) }));
}
/// `ar(x1, y1, x2, y2)`: the arrow shaft and its head.
fn push_arrow(paths: &mut Vec<Value>, x1: f64, y1: f64, x2: f64, y2: f64) {
    push_path(paths, "arrow", &[(x1, y1), (x2, y2)]);
    let a = atan2(y2 - y1, x2 - x1);
    let s = 16.0;
    let p1 = (x2 - s * cos(a - 0.4), y2 - s * sin(a - 0.4));
    let p3 = (x2 - s * cos(a + 0.4), y2 - s * sin(a + 0.4));
    push_path(paths, "arrow", &[p1, (x2, y2), p3]);
}

/// `corbelDrawing(c, result)`: the section to scale. x runs from the column face outward (the column is drawn to the
/// left), y down from the top of the plate; all in mm. It draws what was typed; it does not design anything.
pub fn corbel_drawing(c0: &Value, result: Option<&Value>) -> Value {
    let c = spread(c0);
    let Some(main) = bar_or(field(&c, "mainBar"), "#6") else { return Value::Null };
    let h = jn(field(&c, "h"));
    let h1 = jn(field(&c, "h1"));
    let proj = jn(field(&c, "proj"));
    let cover = jn(field(&c, "cover"));
    let av = jn(field(&c, "av"));
    let bl = jn(field(&c, "bl"));
    let bw = jn(field(&c, "bw"));
    let vu = jn(field(&c, "Vu"));
    // result?.figures?.d ?? c.h - c.cover - main.db / 2
    let d_val = result
        .and_then(|r| r.get("figures"))
        .and_then(|f| f.get("d"))
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| njson(h - cover - main.db / 2.0));
    let d = jn(&d_val);
    // result?.figures?.Nuc ?? c.Nuc
    let nu_val = result
        .and_then(|r| r.get("figures"))
        .and_then(|f| f.get("Nuc"))
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| field(&c, "Nuc").clone());
    let nu = jn(&nu_val);

    let top = 160.0;
    let col_w = 200.0;
    let left = col_w + 60.0;
    let mut paths: Vec<Value> = Vec::new();
    let mut texts: Vec<Value> = Vec::new();
    let mut circles: Vec<Value> = Vec::new();

    // X(x) = left + x; Y(y) = top + (c.h - y)
    let x = |v: f64| left + v;
    let y = |v: f64| top + (h - v);
    let h_out = max(h - h1, 0.0);

    // column and outline: the reference builds the outline, then unshifts the column's vertical line
    let y_ch140 = y(h + 140.0);
    let y_ch = y(h);
    let y_hout = y(h_out);
    let y_0 = y(0.0);
    let y_m200 = y(-200.0);
    let x_0 = x(0.0);
    let x_proj = x(proj);
    let x_ncolw = x(-col_w);
    {
        let mut d_out = String::new();
        for (i, (px, py)) in [(x_0, y_ch140), (x_0, y_ch), (x_proj, y_ch), (x_proj, y_hout), (x_0, y_0), (x_0, y_m200)].iter().enumerate() {
            if i > 0 {
                d_out.push(' ');
            }
            d_out.push(if i == 0 { 'M' } else { 'L' });
            d_out.push_str(&num_to_string(r1(*px)));
            d_out.push(' ');
            d_out.push_str(&num_to_string(r1(*py)));
        }
        let d_col = format!(
            "M{} {} L{} {}",
            num_to_string(r1(x_ncolw)),
            num_to_string(r1(y_ch140)),
            num_to_string(r1(x_ncolw)),
            num_to_string(r1(y_m200))
        );
        paths.push(json!({ "k": "column", "d": d_col }));
        paths.push(json!({ "k": "outline", "d": d_out }));
    }

    // plate on top, centered at av
    let x_l = x(av - bl / 2.0);
    let x_r = x(av + bl / 2.0);
    push_path(&mut paths, "plate", &[(x_l, y_ch), (x_r, y_ch), (x_r, y_ch - 20.0), (x_l, y_ch - 20.0), (x_l, y_ch)]);

    // loads
    let x_av = x(av);
    // ar(X(c.av), Y(c.h) - 130, X(c.av), Y(c.h) - 22)
    push_arrow(&mut paths, x_av, y_ch - 130.0, x_av, y_ch - 22.0);
    push_text(&mut texts, x_av, y_ch - 140.0, format!("Vu {} kN", num_to_string(r1(vu))), "middle");
    if nu > 0.0 {
        let x_ab = x(av + bl / 2.0);
        let y_nuc = y_ch - 10.0;
        push_arrow(&mut paths, x_ab + 10.0, y_nuc, x_ab + 110.0, y_nuc);
        push_text(&mut texts, x_ab + 60.0, y_ch - 30.0, format!("Nuc {} kN", num_to_string(r1(nu))), "start");
    }

    // main bars: at d from the underside at the face, into the column, forward, turned down at the front
    let yb = y(d);
    let xf = proj - cover;
    let x_xf = x(xf);
    let x_main_col = x(-col_w + 30.0);
    let turn = min(0.4 * h, 180.0);
    push_path(&mut paths, "main", &[(x_main_col, yb), (x_xf, yb), (x_xf, yb + turn)]);
    let n_dots = max(0.0, min(jn(field(&c, "mainN")), 12.0));
    let mut i = 0usize;
    while (i as f64) < n_dots {
        let cx = x_xf - main.db * 0.5 - 0.0;
        let cy = yb + 14.0 + (i as f64) * max(main.db * 1.1, 12.0) + 20.0;
        push_circle(&mut circles, cx, cy, main.db / 2.0);
        i += 1;
    }
    push_text(
        &mut texts,
        x_main_col,
        yb - 14.0,
        format!("{} {}", to_js_string(field(&c, "mainN")), to_js_string(field(&c, "mainBar"))),
        "start",
    );

    // closed ties in the upper two thirds of d below the main bars
    let n_t = max(0.0, min(jn(field(&c, "tieN")), 12.0));
    let x_cover = x(cover);
    let mut i = 0usize;
    while (i as f64) < n_t {
        let term = if n_t > 1.0 { (i as f64) * (2.0 * d / 3.0 - 25.0) / (n_t - 1.0) } else { 0.0 };
        let yt = yb + 25.0 + term;
        push_path(&mut paths, "tie", &[(x_cover, yt), (x_xf, yt)]);
        i += 1;
    }
    if n_t != 0.0 && !n_t.is_nan() {
        push_text(
            &mut texts,
            x_cover + 6.0,
            yb + 2.0 * d / 3.0 + 40.0,
            format!("{} {} ties", to_js_string(field(&c, "tieN")), to_js_string(field(&c, "tieBar"))),
            "start",
        );
    }

    // dimensions
    let x_dim_h = x(-col_w) + 20.0;
    push_path(&mut paths, "dim", &[(x_dim_h, y_ch), (x_dim_h, y_0)]);
    push_text(&mut texts, x(-col_w) + 10.0, y(h / 2.0), format!("h {}", num_to_string(r1(h))), "end");
    let x_dim_h1 = x_proj + 30.0;
    push_path(&mut paths, "dim", &[(x_dim_h1, y_ch), (x_dim_h1, y_hout)]);
    push_text(&mut texts, x_proj + 40.0, y_ch + (h - h_out) / 2.0 + 6.0, format!("h1 {}", num_to_string(r1(h1))), "start");
    let y_av_dim = y(-60.0);
    push_path(&mut paths, "dim", &[(x(0.0), y_av_dim), (x(av), y_av_dim)]);
    push_text(&mut texts, x(av / 2.0), y(-80.0), format!("av {}", num_to_string(r1(av))), "middle");
    let y_proj_dim = y(-130.0);
    push_path(&mut paths, "dim", &[(x(0.0), y_proj_dim), (x(proj), y_proj_dim)]);
    push_text(&mut texts, x(proj / 2.0), y(-150.0), num_to_string(r1(proj)), "middle");
    push_text(&mut texts, x(proj / 2.0), y(-190.0), format!("{} wide", num_to_string(r1(bw))), "middle");
    let w = left + proj + 300.0;
    let h_canvas = top + h + 260.0;
    json!({
        "w": njson(r1(w)),
        "h": njson(r1(h_canvas)),
        "paths": paths,
        "texts": texts,
        "circles": circles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn oracle() -> Value {
        serde_json::from_str(include_str!("../tests/data/corbel_oracle.json")).unwrap_or(Value::Null)
    }
    /// Numbers compare by value (JavaScript's JSON writes whole numbers without `.0`), objects by key set and order
    /// like the reference's own insertion order.
    fn close(a: &Value, b: &Value, path: &str) {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
                assert!((x - y).abs() <= 1e-9 + 1e-9 * x.abs().max(y.abs()), "{path}: {x} vs {y}");
            }
            (Value::Array(x), Value::Array(y)) => {
                assert_eq!(x.len(), y.len(), "{path}: length {} vs {}", x.len(), y.len());
                for (i, (u, v)) in x.iter().zip(y).enumerate() {
                    close(u, v, &format!("{path}[{i}]"));
                }
            }
            (Value::Object(x), Value::Object(y)) => {
                assert_eq!(
                    x.keys().collect::<Vec<_>>(),
                    y.keys().collect::<Vec<_>>(),
                    "{path}: keys {:?} vs {:?}",
                    x.keys().collect::<Vec<_>>(),
                    y.keys().collect::<Vec<_>>()
                );
                for (k, u) in x {
                    close(u, &y[k], &format!("{path}.{k}"));
                }
            }
            _ => assert_eq!(a, b, "{path}"),
        }
    }

    /// Expected values are a Node run of the reference (`tests/data/corbel_oracle.json`; corbel.js + rebar.js at
    /// detailcraft-v0.16.0).
    #[test]
    fn corbel_016_oracle() {
        let o = oracle();
        // constants and defaults
        assert_eq!(o["constants"]["phi"].as_f64(), Some(PHI));
        assert_eq!(o["constants"]["phi_bearing"].as_f64(), Some(PHI_BEARING));
        assert_eq!(corbel_defaults(), o["constants"]["defaults"]);

        // cleanCorbel: defaults, clamps, numeric strings, junk, name and id rules, arrays and non-objects
        for c in o["clean_corbel_cases"].as_array().into_iter().flatten() {
            let got = clean_corbel(Some(&c["input"]));
            match got {
                Some(g) => close(&g, &c["out"], &format!("clean/{}", c["name"])),
                None => assert!(c["out"].is_null(), "clean/{}: expected null", c["name"]),
            }
        }
        assert!(clean_corbel(None).is_none());
        for (k, v) in o["clean_corbel_null"].as_object().into_iter().flatten() {
            let got = match k.as_str() {
                "string" => clean_corbel(Some(&Value::String("x".into()))),
                "number" => clean_corbel(Some(&json!(5))),
                "bool" => clean_corbel(Some(&Value::Bool(true))),
                _ => clean_corbel(Some(&Value::Null)),
            };
            assert!(got.is_none(), "clean_null/{k}: {v}");
        }

        // cleanCorbels: list handling, the 50 cap, duplicate ids gain an x, non-records skipped
        let cc = &o["clean_corbels"];
        for (k, input) in [
            ("dup", None),
            ("not_array_null", Some(Value::Null)),
            ("not_array_obj", Some(json!({ "id": "x" }))),
            ("not_array_str", Some(json!("abc"))),
            ("empty", Some(json!([]))),
            ("cap50", Some(Value::Array((0..55).map(|i| json!({ "id": format!("c{i}") })).collect()))),
            ("cap50_dup", Some(Value::Array((0..55).map(|_| json!({})).collect()))),
        ] {
            let got: Value = Value::Array(if k == "dup" {
                // rebuild the reference input
                clean_corbels(
                    &json!([{ "id": "cb1", "name": "A" }, { "id": "cb1", "name": "B" }, { "id": "cb1", "name": "C" }, { "id": "cb1x", "name": "D" }, null, 5, { "name": "no id" }, { "id": "cb1", "name": "E" }]),
                )
            } else {
                clean_corbels(input.as_ref().unwrap_or(&Value::Null))
            });
            close(&got, cc.get(k).unwrap_or(&Value::Null), &format!("clean_corbels/{k}"));
        }

        // bendingSteel: Mu <= 0, the ordinary quadratic, a section that cannot carry Mu (Infinity), custom phi
        for b in o["bending"].as_array().into_iter().flatten() {
            let a = b["in"].as_array().cloned().unwrap_or_default();
            let n = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(0.0);
            let phi = a.get(5).and_then(Value::as_f64).unwrap_or(PHI);
            let got = njson(bending_steel(n(0), n(1), n(2), n(3), n(4), phi));
            close(&got, &b["out"], "bending");
        }

        // checkCorbel: scope, force clamp, shear max/friction, bending, pull, main steel, ties, outer depth, bearing,
        // bearing edge, notes; raw non-numeric fields keep the JS's null figures
        for c in o["check_cases"].as_array().into_iter().flatten() {
            let got = check_corbel(&c["input"]);
            close(&got, &c["out"], &format!("check/{}", c["name"]));
        }

        // corbelDrawing: paths, texts, circles, the result's figures (d and Nuc) or the falls-back
        for c in o["drawing_cases"].as_array().into_iter().flatten() {
            let got = if c.get("result").is_some() { corbel_drawing(&c["c"], Some(&c["result"])) } else { corbel_drawing(&c["c"], None) };
            close(&got, &c["out"], &format!("drawing/{}", c["name"]));
        }
    }
}
