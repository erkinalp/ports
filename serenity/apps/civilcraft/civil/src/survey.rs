//! survey.js — levels from text and block attributes, and the survey check on import (0.8 LA.3), CivilCraft's copy of
//! the shared `lib/survey` module. Input is the drawing model `cc-dwg` / `dxf-model` return (model space only) and, for
//! the check, what the linework reader made of it. Drawings are untrusted: every loop has a cap and non-finite numbers
//! are dropped.

use crate::js::{arr, fin, int32, number, replace, slice16, string_of, trim, truthy, upper};
use crate::re;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;

pub const MAX_ENTITIES: usize = 2_000_000;
pub const MAX_POINTS: usize = 200_000;
pub const MAX_VERTICES: usize = 5_000_000;

fn metres(unit: &str) -> f64 {
    if unit == "m" { 1.0 } else { 1200.0 / 3937.0 }
}

/// `String(v ?? '0')`-style default: null and absent become `d`.
fn str_or(v: Option<&Value>, d: &str) -> String {
    match v {
        None | Some(Value::Null) => d.to_string(),
        Some(_) => string_of(v),
    }
}

/// MTEXT/TEXT value → plain text: formatting codes, braces and %% codes out.
pub fn plain_text(raw: &str) -> String {
    let s = replace(re!(r"\\[Pp]"), raw, " ", true);
    let s = replace(re!(r"\\~"), &s, " ", true);
    let s = replace(re!(r"\\[fFcCHWQTAa][^;\\]{0,80};"), &s, "", true);
    let s = replace(re!(r"\\[LlOoKk]"), &s, "", true);
    let s = replace(re!(r"%%[dDpPcC]"), &s, "", true);
    let s = replace(re!(r"%%u|%%o", i), &s, "", true);
    let s = replace(re!(r"[{}]"), &s, "", true);
    let s = replace(re!(r"[\u0000-\u001f\u007f]"), &s, " ", true);
    let s = replace(re!(r"\s+"), &s, " ", true);
    slice16(trim(&s), 200)
}

/// A level written as text, or null. Without a prefix word the number needs a decimal part.
pub fn level_from_text(raw: &str, min_decimals: usize) -> Option<f64> {
    let s = plain_text(raw);
    if s.is_empty() || crate::js::len16(&s) > 40 {
        return None;
    }
    static R: OnceLock<Option<fancy_regex::Regex>> = OnceLock::new();
    let re = R.get_or_init(|| {
        crate::js::js_regex(
            r"^(?:(ELEV(?:ATION)?|EL|RL|FFL|FGL|NGL|LEVEL|LVL|Z|H|GL|FL|TW|BW|TOP|INV|FG|EG|COTA|ALT)\s*[.:=]?\s*)?([+\-−]?)\s*(\d{1,7})(?:[.,](\d{1,6}))?\s*(?:m|ft|'|’)?$",
            true,
        )
    });
    let m = crate::js::exec(re.as_ref(), &s)?;
    let prefix = m.get(1).and_then(Option::as_deref);
    let sign = m.get(2).and_then(Option::as_deref);
    let int = m.get(3).and_then(Option::as_deref)?;
    let dec = m.get(4).and_then(Option::as_deref).unwrap_or("");
    if prefix.is_none_or(str::is_empty) && dec.chars().count() < min_decimals {
        return None;
    }
    let text = if dec.is_empty() { int.to_string() } else { format!("{int}.{dec}") };
    let v = crate::js::str_to_number(&text) * if sign == Some("-") || sign == Some("−") { -1.0 } else { 1.0 };
    v.is_finite().then_some(v)
}

/// The tag argument of `surveyLevels`: missing (`undefined`), `null`, or a name.
#[derive(Clone, Debug)]
pub enum TagOpt {
    Default,
    None,
    Some(String),
}

struct Found {
    x: f64,
    y: f64,
    z: Option<f64>,
    src: &'static str,
    layer: String,
    text: String,
    handle: String,
    raw: Option<String>,
    tag: Option<String>,
    block: Option<String>,
}

/// `surveyLevels(model, { scale, layers, tag, minDecimals })` → the level points and what was seen.
pub fn survey_levels(model: &Value, scale: f64, layers: Option<&Value>, tag: &TagOpt, min_decimals: usize) -> Value {
    let k = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let mut notes: Vec<Value> = Vec::new();
    let mut capped = 0usize;
    let ms = arr(model.get("blocks")).iter().find(|b| upper(&string_of(b.get("name"))) == "*MODEL_SPACE");
    let only: Option<Vec<String>> = layers.filter(|l| truthy(Some(l))).map(|l| arr(Some(l)).iter().map(|v| string_of(Some(v))).collect());
    let ents = ms.map(|m| arr(m.get("entities"))).unwrap_or(&[]);
    let mut found: Vec<Found> = Vec::new();
    let mut tags: HashMap<String, (usize, usize)> = HashMap::new();
    let mut seen = 0usize;
    for e in ents {
        seen += 1;
        if seen > MAX_ENTITIES {
            notes.push(Value::String("entities".into()));
            break;
        }
        if !e.is_object() || truthy(e.get("invisible")) {
            continue;
        }
        let etype = e.get("type").and_then(Value::as_str).unwrap_or("");
        if etype == "TEXT" || etype == "MTEXT" {
            let val = e.get("value").map(|v| string_of(Some(v))).unwrap_or_default();
            let z = level_from_text(&val, min_decimals);
            let p = if etype == "TEXT" && (truthy(e.get("hAlign")) || truthy(e.get("vAlign"))) && truthy(e.get("align")) {
                e.get("align")
            } else {
                e.get("insert")
            };
            let (Some(z), Some(p)) = (z, p) else { continue };
            let (Some(px), Some(py)) = (fin(p.get("x")), fin(p.get("y"))) else { continue };
            found.push(Found {
                x: px * k,
                y: py * k,
                z: Some(z * k),
                src: "text",
                layer: str_or(e.get("layer"), "0"),
                text: slice16(&plain_text(&val), 40),
                handle: slice16(&str_or(e.get("handle"), ""), 32),
                raw: None,
                tag: None,
                block: None,
            });
        } else if (etype == "INSERT" || etype == "MINSERT")
            && !arr(e.get("attribs")).is_empty()
            && e.get("insert").is_some_and(|p| fin(p.get("x")).is_some() && fin(p.get("y")).is_some())
        {
            let ins = e.get("insert").cloned().unwrap_or(Value::Null);
            let (ix, iy) = (fin(ins.get("x")).unwrap_or(f64::NAN), fin(ins.get("y")).unwrap_or(f64::NAN));
            for a in arr(e.get("attribs")) {
                let tg = slice16(&upper(&str_or(a.get("tag"), "")), 255);
                if tg.is_empty() {
                    continue;
                }
                let val_v = a.get("value").filter(|v| !v.is_null()).or_else(|| a.get("text"));
                let val = val_v.map(|v| string_of(Some(v))).unwrap_or_default();
                let z = level_from_text(&val, min_decimals);
                let ent = tags.entry(tg.clone()).or_insert((0, 0));
                ent.0 += 1;
                if z.is_some() {
                    ent.1 += 1;
                }
                found.push(Found {
                    x: ix * k,
                    y: iy * k,
                    z: z.map(|z| z * k),
                    src: "attrib",
                    layer: str_or(e.get("layer"), "0"),
                    text: slice16(&plain_text(&val), 40),
                    handle: slice16(&str_or(e.get("handle"), ""), 32),
                    raw: Some(val),
                    tag: Some(tg),
                    block: Some(slice16(&str_or(e.get("block"), ""), 255)),
                });
            }
        }
    }
    let mut tag_list: Vec<(String, usize, usize)> = tags.into_iter().map(|(t, (c, n))| (t, c, n)).collect();
    tag_list.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| if crate::js::locale_compare(&a.0, &b.0) < 0.0 { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater })
    });
    let chosen: Option<String> = match tag {
        TagOpt::Default => tag_list
            .iter()
            .find(|(t, _, n)| *n > 0 && crate::js::test(re!(r"^(ELEV|ELEVATION|EL|Z|HEIGHT|ELV|LEVEL|RL|COTA|ALT|ALTITUDE|NIVEL)$"), t))
            .map(|(t, _, _)| t.clone()),
        TagOpt::None => None,
        TagOpt::Some(s) => Some(upper(s)),
    };
    // a chosen attribute is trusted as a level, so a whole number counts there
    for f in &mut found {
        if f.src == "attrib"
            && f.tag == chosen
            && f.z.is_none()
            && let Some(raw) = &f.raw
            && let Some(z) = level_from_text(raw, 0)
        {
            f.z = Some(z * k);
        }
    }
    let mut by_layer: Vec<(String, usize, usize)> = Vec::new();
    let mut layer_index: HashMap<String, usize> = HashMap::new();
    for f in &found {
        if f.src == "attrib" && (f.tag != chosen || f.z.is_none()) {
            continue;
        }
        let i = match layer_index.get(&f.layer) {
            Some(i) => *i,
            None => {
                let i = by_layer.len();
                by_layer.push((f.layer.clone(), 0, 0));
                layer_index.insert(f.layer.clone(), i);
                i
            }
        };
        if let Some(b) = by_layer.get_mut(i) {
            if f.src == "text" {
                b.1 += 1;
            } else {
                b.2 += 1;
            }
        }
    }
    let mut points: Vec<Value> = Vec::new();
    for f in &found {
        if f.src == "attrib" && (f.tag != chosen || f.z.is_none()) {
            continue;
        }
        if let Some(only) = &only
            && !only.iter().any(|l| l == &f.layer)
        {
            continue;
        }
        if points.len() >= MAX_POINTS {
            capped += 1;
            continue;
        }
        points.push(json!({
            "x": f.x, "y": f.y, "z": f.z.map_or(Value::Null, crate::js::jnum), "src": f.src, "layer": f.layer,
            "text": f.text, "handle": f.handle, "block": if f.src == "attrib" { f.block.clone().map_or(Value::Null, Value::String) } else { Value::Null },
        }));
        // drop the block key on text points (JS keeps it only on attribute points)
        if f.src == "text"
            && let Some(o) = points.last_mut().and_then(Value::as_object_mut)
        {
            o.shift_remove("block");
        }
    }
    if capped > 0 {
        notes.push(Value::String("points".into()));
    }
    by_layer.sort_by(|a, b| {
        let ca = (b.1 + b.2).cmp(&(a.1 + a.2));
        ca.then_with(|| if crate::js::locale_compare(&a.0, &b.0) < 0.0 { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater })
    });
    let layers_json: Vec<Value> = by_layer.iter().map(|(n, t, a)| json!({ "name": n, "text": t, "attrib": a })).collect();
    let tags_json: Vec<Value> = tag_list.iter().map(|(t, c, n)| json!({ "tag": t, "count": c, "numeric": n })).collect();
    json!({
        "points": points, "layers": layers_json, "tags": tags_json,
        "tag": chosen.map_or(Value::Null, Value::String),
        "skipped": { "capped": capped }, "notes": notes,
    })
}

fn median(a: &[f64]) -> f64 {
    let mut s = a.to_vec();
    s.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let n = s.len();
    if n == 0 {
        return f64::NAN;
    }
    if n % 2 == 1 {
        s.get((n - 1) / 2).copied().unwrap_or(f64::NAN)
    } else {
        (s.get(n / 2 - 1).copied().unwrap_or(f64::NAN) + s.get(n / 2).copied().unwrap_or(f64::NAN)) / 2.0
    }
}

fn sig(x: f64, digits: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    if x == 0.0 {
        return 0.0;
    }
    format!("{:.*e}", digits.saturating_sub(1), x).parse::<f64>().unwrap_or(x)
}

fn each_vertex(layers: &[Value], f: &mut dyn FnMut(f64, f64, Option<f64>)) -> usize {
    let mut n = 0usize;
    let one = |c: &Value, n: &mut usize, f: &mut dyn FnMut(f64, f64, Option<f64>)| {
        let x = c.get(0).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let y = c.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let z = if c.as_array().is_some_and(|a| a.len() > 2) { c.get(2).and_then(Value::as_f64) } else { None };
        f(x, y, z);
        *n += 1;
    };
    for l in layers {
        for feat in arr(l.get("features")) {
            let Some(g) = feat.get("g") else { continue };
            if !truthy(Some(g)) {
                continue;
            }
            match g.get("t").and_then(Value::as_str).unwrap_or("") {
                "pt" => {
                    if let Some(c) = g.get("c") {
                        one(c, &mut n, f);
                    }
                }
                "ln" => {
                    for r in arr(g.get("c")) {
                        for c in arr(Some(r)) {
                            one(c, &mut n, f);
                            if n > MAX_VERTICES {
                                return n;
                            }
                        }
                    }
                }
                "pg" => {
                    for ring in arr(g.get("c")) {
                        for r in arr(Some(ring)) {
                            for c in arr(Some(r)) {
                                one(c, &mut n, f);
                                if n > MAX_VERTICES {
                                    return n;
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    n
}

fn round_to(x: f64, d: usize) -> f64 {
    crate::js::round_fixed(x, d)
}

/// The number of linear words in `messages()` — the English source of the `survey.p.<code>` keys.
pub const MESSAGES: &[(&str, &str)] = &[
    ("units.none", "The drawing does not say what its units are; it is read as {unit}. Check a known distance."),
    ("units.scaled", "The drawing’s units are converted to {unit} (x {scale})."),
    ("units.big", "The data spans about {km} km. The drawing may be in millimeters or another unit than the one it says."),
    ("units.small", "The data spans {m} m. The drawing may be in meters but read as millimeters, or drawn tiny."),
    ("crs.none", "No coordinate system is known for this drawing."),
    ("origin.far", "The data lies about {km} km from the origin (center near {x}, {y}). Far from zero, 3D views lose precision and shake."),
    ("contours.flat", "Contour layer {layer}: {flat} of {all} lines have no height (flat at 0). A ground built from them would be flat."),
    ("z.zero", "{n} levels are exactly 0 while the typical level is {median}. They look like missing heights."),
    ("z.outlier", "{n} levels are far from the rest (typical {median}; expected between {low} and {high})."),
    ("dup.same", "{n} points sit on top of another point at the same level."),
    ("dup.level", "{n} points sit on top of another point with a different level."),
];

fn msg_text(code: &str, vars: &Map<String, Value>) -> String {
    let Some((_, template)) = MESSAGES.iter().find(|(k, _)| *k == code) else { return code.to_string() };
    let mut out = String::new();
    let mut rest = *template;
    while let Some(i) = rest.find('{') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let tail = rest.get(i..).unwrap_or("");
        let Some(end) = tail.find('}') else {
            out.push_str(tail);
            rest = "";
            break;
        };
        let name = tail.get(1..end).unwrap_or("");
        let val = vars.get(name).map(js_val_text).unwrap_or_default();
        out.push_str(&val);
        rest = tail.get(end + 1..).unwrap_or("");
    }
    out.push_str(rest);
    out
}

fn js_val_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if x.is_finite() { crate::js::num_to_string(x) } else { "null".into() }
        }
        Value::Bool(b) => b.to_string(),
        _ => string_of(Some(v)),
    }
}

/// `checkSurvey({ header, points, layers, projectUnit, scale, crs })` → { issues, stats }.
pub fn check_survey(input: &Value) -> Value {
    let header = input.get("header").cloned().unwrap_or(json!({}));
    let points = arr(input.get("points"));
    let layers = arr(input.get("layers"));
    let project_unit = if input.get("projectUnit").and_then(Value::as_str) == Some("m") { "m" } else { "ft" };
    let scale = input.get("scale").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(1.0);
    let crs = input.get("crs");
    let m_per = metres(project_unit);
    let code = int32(number(header.get("INSUNITS")));
    let pts: Vec<&Value> = points.iter().filter(|p| fin(p.get("x")).is_some() && fin(p.get("y")).is_some()).take(MAX_POINTS).collect();
    let mut issues: Vec<Value> = Vec::new();
    let add = |issues: &mut Vec<Value>, code: &str, severity: &str, vars: Value, extra: Value| {
        let mut out = Map::new();
        out.insert("code".into(), Value::String(code.into()));
        out.insert("severity".into(), Value::String(severity.into()));
        out.insert("vars".into(), vars);
        if let Value::Object(m) = extra {
            for (k, v) in m {
                out.insert(k, v);
            }
        }
        issues.push(Value::Object(out));
    };

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut max_abs = 0.0f64;
    let mut nv = 0usize;
    let mut grow = |x: f64, y: f64, _z: Option<f64>| {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        nv += 1;
        if x < min_x {
            min_x = x;
        }
        if x > max_x {
            max_x = x;
        }
        if y < min_y {
            min_y = y;
        }
        if y > max_y {
            max_y = y;
        }
        max_abs = max_abs.max(x.abs()).max(y.abs());
    };
    each_vertex(layers, &mut grow);
    for p in &pts {
        grow(fin(p.get("x")).unwrap_or(f64::NAN), fin(p.get("y")).unwrap_or(f64::NAN), None);
    }
    let span_m = if nv > 1 { crate::js::hypot(max_x - min_x, max_y - min_y) * m_per } else { 0.0 };
    let far_m = max_abs * m_per;

    // 1. units
    if code == 0.0 {
        add(&mut issues, "units.none", "warning", json!({ "unit": project_unit }), json!({}));
    } else if (scale - 1.0).abs() > 1e-9 {
        add(&mut issues, "units.scaled", "note", json!({ "scale": crate::js::jnum(sig(scale, 8)), "unit": project_unit }), json!({}));
    }
    if nv > 1 && span_m > 0.0 {
        if span_m > 200e3 {
            add(&mut issues, "units.big", "warning", json!({ "km": crate::js::round(span_m / 1000.0) }), json!({}));
        } else if span_m < 0.5 {
            add(&mut issues, "units.small", "warning", json!({ "m": crate::js::jnum(sig(span_m, 3)) }), json!({}));
        }
    }
    // 2. coordinate system
    if !truthy(crs) {
        let far = if far_m > 1e5 { 1 } else { 0 };
        add(&mut issues, "crs.none", if far_m > 1e5 { "warning" } else { "note" }, json!({ "far": far }), json!({}));
    }
    // 3. distance from the origin
    if far_m > 1e5 {
        add(
            &mut issues,
            "origin.far",
            "warning",
            json!({ "km": crate::js::round(far_m / 1000.0), "x": crate::js::round((min_x + max_x) / 2.0), "y": crate::js::round((min_y + max_y) / 2.0) }),
            json!({}),
        );
    }
    // 4. contours flattened at z 0
    let mut by_flat: Vec<(String, usize, usize)> = Vec::new();
    for l in layers {
        let key_v = l.get("cadLayer").filter(|v| truthy(Some(v))).or_else(|| l.get("name")).cloned().unwrap_or(Value::Null);
        let key = string_of(Some(&key_v));
        if l.get("geom").and_then(Value::as_str) == Some("pt") || !crate::js::test(re!(r"TOPO|CONT|CNTR|CTR|CONTOUR|HOEHEN|COTA", i), &key)
        {
            continue;
        }
        let idx = match by_flat.iter().position(|(k, _, _)| *k == key) {
            Some(i) => i,
            None => {
                by_flat.push((key.clone(), 0, 0));
                by_flat.len() - 1
            }
        };
        for f in arr(l.get("features")) {
            let Some(g) = f.get("g") else { continue };
            if let Some(slot) = by_flat.get_mut(idx) {
                slot.1 += 1;
            }
            let t = g.get("t").and_then(Value::as_str).unwrap_or("");
            let rings: Vec<&Value> = match t {
                "ln" => arr(g.get("c")).iter().collect(),
                "pg" => arr(g.get("c")).iter().flat_map(|poly| arr(Some(poly)).iter()).collect(),
                _ => Vec::new(),
            };
            let mut any_height = false;
            for r in rings {
                for q in arr(Some(r)) {
                    if q.as_array().is_some_and(|a| a.len() > 2) {
                        let z = q.get(2).and_then(Value::as_f64);
                        if !z.is_some_and(|x| x == 0.0) {
                            any_height = true;
                        }
                    }
                }
            }
            if !any_height && let Some(slot) = by_flat.get_mut(idx) {
                slot.2 += 1;
            }
        }
    }
    for (layer, all, flat) in &by_flat {
        if *flat > 0 {
            let sev = if *flat == *all { "warning" } else { "note" };
            add(
                &mut issues,
                "contours.flat",
                sev,
                json!({ "layer": layer, "flat": flat, "all": all }),
                json!({ "layer": layer, "count": flat }),
            );
        }
    }
    // 5. level outliers
    let zs: Vec<f64> = pts.iter().filter_map(|p| fin(p.get("z"))).collect();
    let mut z_min: Option<f64> = None;
    let mut z_max: Option<f64> = None;
    for z in &zs {
        z_min = Some(z_min.map_or(*z, |m| m.min(*z)));
        z_max = Some(z_max.map_or(*z, |m| m.max(*z)));
    }
    let absurd = |z: f64| z * m_per > 9000.0 || z * m_per < -11000.0;
    if zs.len() >= 8 {
        let med = median(&zs);
        let dev: Vec<f64> = zs.iter().map(|z| (z - med).abs()).collect();
        let mad = median(&dev) * 1.4826;
        let lim = (6.0 * mad).max(5.0 / m_per);
        let zero = if med.abs() * m_per > 5.0 { zs.iter().filter(|z| **z == 0.0).count() } else { 0 };
        let out = zs.iter().filter(|z| **z != 0.0 && (absurd(**z) || (**z - med).abs() > lim)).count();
        if zero > 0 {
            add(
                &mut issues,
                "z.zero",
                "warning",
                json!({ "n": zero, "median": crate::js::jnum(round_to(med, 2)) }),
                json!({ "count": zero }),
            );
        }
        if out > 0 {
            add(
                &mut issues,
                "z.outlier",
                "warning",
                json!({ "n": out, "median": crate::js::jnum(round_to(med, 2)), "low": crate::js::jnum(round_to(med - lim, 2)), "high": crate::js::jnum(round_to(med + lim, 2)) }),
                json!({ "count": out }),
            );
        }
    } else {
        let bad = zs.iter().filter(|z| absurd(**z)).count();
        if bad > 0 {
            add(
                &mut issues,
                "z.outlier",
                "warning",
                json!({ "n": bad, "median": 0, "low": -11000, "high": 9000 }),
                json!({ "count": bad }),
            );
        }
    }
    // 6. duplicates (1 mm cells)
    let cell = 1e-3 / m_per;
    let mut seen: HashMap<String, Option<f64>> = HashMap::new();
    let mut dup = 0usize;
    let mut conflict = 0usize;
    for p in &pts {
        let px = fin(p.get("x")).unwrap_or(0.0);
        let py = fin(p.get("y")).unwrap_or(0.0);
        let key = format!("{},{}", crate::js::round(px / cell), crate::js::round(py / cell));
        let z = fin(p.get("z"));
        match seen.get(&key) {
            None => {
                seen.insert(key, z);
            }
            Some(prev) => match prev {
                None => dup += 1,
                Some(pz) => match z {
                    None => dup += 1,
                    Some(zz) if (pz - zz).abs() <= cell => dup += 1,
                    Some(_) => conflict += 1,
                },
            },
        }
    }
    if dup > 0 {
        add(&mut issues, "dup.same", "warning", json!({ "n": dup }), json!({ "count": dup }));
    }
    if conflict > 0 {
        add(&mut issues, "dup.level", "warning", json!({ "n": conflict }), json!({ "count": conflict }));
    }
    let nf = |x: f64| if x.is_finite() { crate::js::jnum(x) } else { Value::Null };
    let extent_w = if nv > 0 { (max_x - min_x) * m_per } else { f64::NEG_INFINITY };
    let extent_h = if nv > 0 { (max_y - min_y) * m_per } else { f64::NEG_INFINITY };
    json!({
        "issues": issues,
        "stats": {
            "points": pts.len(), "withZ": zs.len(), "zMin": z_min.map_or(Value::Null, nf), "zMax": z_max.map_or(Value::Null, nf),
            "extentM": { "w": nf(extent_w), "h": nf(extent_h) }, "farM": nf(far_m), "vertices": nv,
        },
    })
}

/// `fileKey(name)`: the key a file's remembered tag is stored under.
pub fn file_key(name: &str) -> String {
    crate::js::lower(&slice16(trim(&crate::js::strip_controls(name, " ")), 200))
}

/// `toProblems(issues, { file })`: the shared Problems rows, kind 'import', one per kind (and layer).
pub fn to_problems(issues: &[Value], file: &str) -> Value {
    let fk = file_key(file);
    let rows: Vec<Value> = issues
        .iter()
        .map(|i| {
            let code = i.get("code").and_then(Value::as_str).unwrap_or("");
            let severity = i.get("severity").and_then(Value::as_str).unwrap_or("warning");
            let layer = i.get("layer").filter(|v| truthy(Some(v))).map(|v| string_of(Some(v)));
            let vars_in = i.get("vars").and_then(Value::as_object).cloned().unwrap_or_default();
            let mut vars = Map::new();
            for (k, v) in &vars_in {
                let out = match v {
                    Value::Number(_) | Value::String(_) => v.clone(),
                    other => Value::String(string_of(Some(other))),
                };
                vars.insert(k.clone(), out);
            }
            let id = format!("survey:{}{}:{}", code, layer.as_ref().map_or(String::new(), |l| format!(":{l}")), fk);
            let text = msg_text(code, &vars);
            let mut about = vec![json!({ "kind": "file", "id": slice16(&fk, 120), "label": slice16(file, 120) })];
            if let Some(l) = &layer {
                about.push(json!({ "kind": "layer", "id": slice16(l, 120) }));
            }
            json!({
                "id": id, "code": format!("survey.{code}"), "severity": severity,
                "msg": { "key": format!("survey.p.{code}"), "vars": vars },
                "text": text, "about": about, "source": { "kind": "import", "name": "survey" },
            })
        })
        .collect();
    Value::Array(rows)
}

/// `rememberTag(storage, name, tag)` / `recallTag` over a plain map (the host's storage adapter).
pub fn remember_tag(map: &mut Map<String, Value>, name: &str, tag: Option<&str>) {
    let key = format!("cc.survey.tag.{}", file_key(name));
    match tag.filter(|t| !t.is_empty()) {
        Some(t) => {
            map.insert(key, Value::String(slice16(t, 255)));
        }
        None => {
            map.shift_remove(&key);
        }
    }
}

/// `recallTag(storage, name)`.
pub fn recall_tag(map: &Map<String, Value>, name: &str) -> Option<String> {
    map.get(&format!("cc.survey.tag.{}", file_key(name))).and_then(Value::as_str).filter(|s| !s.is_empty()).map(|s| slice16(s, 255))
}
