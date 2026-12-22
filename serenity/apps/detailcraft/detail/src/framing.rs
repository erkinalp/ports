//! framing.js — timber and light-gauge steel framing panels with cut lists (0.8 round 2, EG.6, the DetailCraft side).
//! Panel generation, cut lists, nesting, problems and the model file's cleaning; the SVG/PDF shop sheet and placed
//! members wait for their app-facing pieces. Millimetres.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]

use crate::js::{Res, max, min, num_to_string, round, truthy};
use serde_json::{Map, Value, json};

/// `MATERIALS = ['timber', 'lgs']`.
pub fn materials() -> Vec<&'static str> {
    vec!["timber", "lgs"]
}
/// `TIMBER_DENSITY = 500` (kg/m³).
pub fn timber_density() -> f64 {
    500.0
}
pub fn timber() -> Value {
    json!({ "2x3": [38, 64], "2x4": [38, 89], "2x6": [38, 140], "2x8": [38, 184], "2x10": [38, 235], "2x12": [38, 286], "4x4": [89, 89], "4x6": [89, 140] })
}
pub fn steel() -> Value {
    json!({ "C63-0.9": [41, 63, 0.9], "C92-1.2": [41, 92, 1.2], "C150-1.2": [41, 150, 1.2], "C150-1.5": [41, 150, 1.5], "C200-1.5": [41, 200, 1.5] })
}
pub fn wall_defaults() -> Value {
    json!({ "kind": "wall", "material": "timber", "length": 3600, "height": 2400, "size": "2x4", "spacing": 400, "topPlates": 2, "headerSize": "2x10", "headerPlies": 2, "openings": [] })
}
pub fn floor_defaults() -> Value {
    json!({ "kind": "floor", "material": "timber", "width": 3600, "span": 4200, "size": "2x10", "spacing": 400, "rim": true, "blocking": false })
}
pub fn roof_defaults() -> Value {
    json!({ "kind": "roof", "material": "timber", "length": 4800, "run": 3000, "rise": 1500, "overhang": 400, "size": "2x6", "spacing": 600, "ridge": "2x8" })
}
fn r1(v: f64) -> f64 {
    round(v * 10.0) / 10.0
}
/// `sizeOf(material, size)` → `{ face, depth, t, steel? }` or null.
pub fn size_of(material: &str, size: &str) -> Option<Value> {
    if material == "lgs" {
        let s = steel();
        let a = s.get(size)?.as_array()?;
        return Some(json!({ "face": a.first()?.as_f64()?, "depth": a.get(1)?.as_f64()?, "t": a.get(2)?.as_f64()?, "steel": true }));
    }
    let t = timber();
    let a = t.get(size)?.as_array()?;
    let face = a.first()?.as_f64()?;
    Some(json!({ "face": face, "depth": a.get(1)?.as_f64()?, "t": face }))
}
fn clamp_n(v: Option<&Value>, lo: f64, hi: f64, d: f64) -> f64 {
    let n = crate::js::num(v);
    if n.is_finite() && n >= lo && n <= hi { n } else { d }
}
fn spec_merge(defaults: Value, spec: Option<&Value>) -> Value {
    let mut base = defaults.as_object().cloned().unwrap_or_default();
    if let Some(o) = spec.and_then(Value::as_object) {
        for (k, v) in o {
            base.insert(k.clone(), v.clone());
        }
    }
    Value::Object(base)
}
fn add_piece(list: &mut Vec<Value>, kind: &str, size: &str, length: f64, x: f64, y: f64, w: f64, h: f64) {
    let n = list.len().saturating_add(1);
    list.push(json!({
        "id": format!("{kind}{n}"), "kind": kind, "size": size, "length": r1(length),
        "x": r1(x), "y": r1(y), "w": r1(w), "h": r1(h)
    }));
}
fn summary(pieces: &[Value], counts: Option<&Value>) -> Value {
    let n = counts.map_or(pieces.len() as f64, |c| c.as_object().into_iter().flatten().filter_map(|(_, v)| v.as_f64()).sum());
    let metres = if let Some(c) = counts {
        let mut total = 0.0;
        for p in pieces {
            let Some(kind) = p.get("kind").and_then(Value::as_str) else { continue };
            let cnt = c.get(kind).and_then(Value::as_f64).unwrap_or(0.0);
            let same = pieces.iter().filter(|q| q.get("kind").and_then(Value::as_str) == Some(kind)).count().max(1);
            total += p.get("length").and_then(Value::as_f64).unwrap_or(0.0) * (cnt / same as f64);
        }
        total / 1000.0
    } else {
        pieces.iter().filter_map(|p| p.get("length").and_then(Value::as_f64)).sum::<f64>() / 1000.0
    };
    json!({ "pieces": n, "metres": (metres * 100.0).round() / 100.0 })
}
fn finish(mut p: Map<String, Value>) -> Value {
    let prefix = |k: &str| match k {
        "stud" => "S",
        "king" => "K",
        "jack" => "J",
        "header" => "H",
        "cripple" => "C",
        "sill" => "W",
        "plate" => "P",
        "joist" => "J",
        "rim" => "R",
        "blocking" => "B",
        "rafter" => "R",
        "ridge" => "G",
        _ => "X",
    };
    let mut pieces = p.get("pieces").and_then(Value::as_array).cloned().unwrap_or_default();
    let counts = p.get("counts").and_then(Value::as_object).cloned();
    let mut marks: Vec<(String, String)> = Vec::new();
    let mut counters: Map<String, Value> = Map::new();
    for pc in pieces.iter_mut() {
        let kind = pc.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
        let size = pc.get("size").and_then(Value::as_str).unwrap_or("").to_string();
        let length = pc.get("length").and_then(Value::as_f64).unwrap_or(0.0);
        let key = format!("{kind}|{size}|{}", crate::js::num_to_string(length));
        let mark = if let Some((_, m)) = marks.iter().find(|(k, _)| *k == key) {
            m.clone()
        } else {
            let n = counters.get(&kind).and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
            counters.insert(kind.clone(), json!(n));
            let m = format!("{}{}", prefix(&kind), crate::js::num_to_string(n));
            marks.push((key, m.clone()));
            m
        };
        if let Some(o) = pc.as_object_mut() {
            o.insert("mark".into(), json!(mark));
        }
    }
    let sum = summary(&pieces, counts.as_ref().map(|c| Value::Object(c.clone())).as_ref());
    p.insert("pieces".into(), Value::Array(pieces));
    p.insert("summary".into(), sum);
    Value::Object(p)
}
/// A panel as the JS returns it: `{ spec, pieces, issues, … }` (the spec nested, not flattened).
fn panel_map(spec: &Value, pieces: Vec<Value>, issues: Value) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("spec".into(), spec.clone());
    m.insert("pieces".into(), Value::Array(pieces));
    m.insert("issues".into(), issues);
    m
}
/// `wallPanel(spec)`.
pub fn wall_panel(spec_in: Option<&Value>) -> Value {
    let spec = spec_merge(wall_defaults(), spec_in);
    let material = spec.get("material").and_then(Value::as_str).unwrap_or("timber");
    let size = spec.get("size").and_then(Value::as_str).unwrap_or("2x4");
    let header_size = spec.get("headerSize").and_then(Value::as_str).unwrap_or("2x10");
    let sz = size_of(material, size);
    let hd = size_of(material, header_size);
    let mut pieces: Vec<Value> = Vec::new();
    let mut issues: Vec<Value> = Vec::new();
    let Some(sz) = sz else {
        let mut m = panel_map(&spec, Vec::new(), json!([{ "code": "size", "size": size }]));
        m.insert("summary".into(), summary(&[], None));
        return Value::Object(m);
    };
    let lgs = sz.get("steel").and_then(Value::as_bool) == Some(true);
    let tp = if lgs { sz.get("t").and_then(Value::as_f64).unwrap_or(0.0) } else { sz.get("face").and_then(Value::as_f64).unwrap_or(0.0) };
    let n_top_in = spec.get("topPlates").and_then(Value::as_f64).unwrap_or(2.0).trunc();
    let n_top = if lgs { 1.0 } else { max(1.0, min(3.0, n_top_in)) };
    let l = spec.get("length").and_then(Value::as_f64).unwrap_or(3600.0);
    let h = spec.get("height").and_then(Value::as_f64).unwrap_or(2400.0);
    let plate_stack = (n_top + 1.0) * tp;
    let stud_len = h - plate_stack;
    let stud_y = tp;
    if !(stud_len > 0.0) {
        let mut m = panel_map(&spec, Vec::new(), json!([{ "code": "height" }]));
        m.insert("summary".into(), summary(&[], None));
        return Value::Object(m);
    }
    let face = sz.get("face").and_then(Value::as_f64).unwrap_or(0.0);
    add_piece(&mut pieces, "plate", size, l, 0.0, 0.0, l, tp);
    let mut i = 0;
    while (i as f64) < n_top {
        add_piece(&mut pieces, "plate", size, l, 0.0, h - (i as f64 + 1.0) * tp, l, tp);
        i += 1;
    }
    let mut ops: Vec<(f64, f64, f64, f64)> = spec
        .get("openings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|o| {
            (
                o.get("x").and_then(Value::as_f64).unwrap_or(0.0),
                o.get("width").and_then(Value::as_f64).unwrap_or(0.0),
                o.get("height").and_then(Value::as_f64).unwrap_or(0.0),
                o.get("sill").and_then(Value::as_f64).unwrap_or(0.0),
            )
        })
        .collect();
    ops.sort_by(|a, b| crate::js::ord(a.0 - b.0));
    let mut bands: Vec<(f64, f64, f64, f64, f64, f64)> = Vec::new();
    for (ox, ow, oh, sill) in &ops {
        let j0 = ox - face;
        let j1 = ox + ow + face;
        if *ox < 2.0 * face || ox + ow > l - 2.0 * face {
            issues.push(json!({ "code": "edge", "at": ox }));
        }
        if let Some(last) = bands.last()
            && j0 - face < last.1
        {
            issues.push(json!({ "code": "overlap", "at": ox }));
        }
        bands.push((j0 - face, j1 + face, *ox, *ow, *oh, *sill));
    }
    add_piece(&mut pieces, "stud", size, stud_len, 0.0, stud_y, face, stud_len);
    add_piece(&mut pieces, "stud", size, stud_len, l - face, stud_y, face, stud_len);
    let spacing = spec.get("spacing").and_then(Value::as_f64).unwrap_or(400.0);
    let in_band = |x0: f64, x1: f64| bands.iter().any(|b| x1 > b.0 + 1e-6 && x0 < b.1 - 1e-6);
    let mut grid: Vec<f64> = Vec::new();
    let mut c = spacing;
    while c < l - face {
        let x0 = c - face / 2.0;
        grid.push(x0);
        if x0 >= face + 1e-6 && x0 + face <= l - face - 1e-6 && !in_band(x0, x0 + face) {
            add_piece(&mut pieces, "stud", size, stud_len, x0, stud_y, face, stud_len);
        }
        c += spacing;
    }
    let header_plies = spec.get("headerPlies").and_then(Value::as_f64).unwrap_or(2.0).max(1.0);
    for (b0, b1, ox, ow, oh, sill) in &bands {
        add_piece(&mut pieces, "king", size, stud_len, *b0, stud_y, face, stud_len);
        add_piece(&mut pieces, "king", size, stud_len, b1 - face, stud_y, face, stud_len);
        let header_bottom = sill + oh;
        let hdr_depth = hd.as_ref().and_then(|z| z.get("depth").and_then(Value::as_f64)).unwrap_or(face);
        let header_top = header_bottom + hdr_depth;
        if header_top > h - n_top * tp + 1e-6 {
            issues.push(json!({ "code": "tall", "at": ox }));
        }
        let jack = header_bottom - stud_y;
        if jack > 1.0 {
            add_piece(&mut pieces, "jack", size, jack, b0 + face, stud_y, face, jack);
            add_piece(&mut pieces, "jack", size, jack, b1 - 2.0 * face, stud_y, face, jack);
        }
        let h_len = ow + 2.0 * face;
        let plies = if hd.is_some() { header_plies } else { 1.0 };
        let mut p = 0;
        while (p as f64) < plies {
            add_piece(
                &mut pieces,
                "header",
                if hd.is_some() { header_size } else { size },
                h_len,
                b0 + face,
                header_bottom,
                h_len,
                hdr_depth,
            );
            p += 1;
        }
        let above = h - n_top * tp - header_top;
        let below = sill - tp - stud_y;
        for x0 in &grid {
            if *x0 < b0 + face - 1e-6 || *x0 + face > b1 - face + 1e-6 {
                continue;
            }
            if above > 1.0 {
                add_piece(&mut pieces, "cripple", size, above, *x0, header_top, face, above);
            }
            if *sill > 0.0 && below > 1.0 {
                add_piece(&mut pieces, "cripple", size, below, *x0, stud_y, face, below);
            }
        }
        if *sill > 0.0 {
            add_piece(&mut pieces, "sill", size, *ow, b0 + 2.0 * face, *sill - tp, *ow, tp);
        }
    }
    let mut m = panel_map(&spec, pieces, Value::Array(issues));
    m.insert("width".into(), json!(l));
    m.insert("height".into(), json!(h));
    finish(m)
}
/// `floorPanel(spec)`.
pub fn floor_panel(spec_in: Option<&Value>) -> Value {
    let spec = spec_merge(floor_defaults(), spec_in);
    let material = spec.get("material").and_then(Value::as_str).unwrap_or("timber");
    let size = spec.get("size").and_then(Value::as_str).unwrap_or("2x10");
    let Some(sz) = size_of(material, size) else {
        let mut m = panel_map(&spec, Vec::new(), json!([{ "code": "size", "size": size }]));
        m.insert("summary".into(), summary(&[], None));
        return Value::Object(m);
    };
    let face = sz.get("face").and_then(Value::as_f64).unwrap_or(0.0);
    let w = spec.get("width").and_then(Value::as_f64).unwrap_or(3600.0);
    let s = spec.get("span").and_then(Value::as_f64).unwrap_or(4200.0);
    let rim = spec.get("rim").is_none_or(|v| truthy(Some(v)));
    let rim_t = if rim { face } else { 0.0 };
    let joist_len = s - 2.0 * rim_t;
    let spacing = spec.get("spacing").and_then(Value::as_f64).unwrap_or(400.0);
    let mut xs = vec![0.0];
    let mut c = spacing;
    while c < w - face {
        xs.push(c - face / 2.0);
        c += spacing;
    }
    xs.push(w - face);
    let mut pieces: Vec<Value> = Vec::new();
    let mut seen: Vec<f64> = Vec::new();
    for x in xs {
        let x = r1(x);
        if seen.iter().any(|v| (*v - x).abs() < 1e-9) {
            continue;
        }
        seen.push(x);
        add_piece(&mut pieces, "joist", size, joist_len, x, rim_t, face, joist_len);
    }
    if rim {
        add_piece(&mut pieces, "rim", size, w, 0.0, 0.0, w, face);
        add_piece(&mut pieces, "rim", size, w, 0.0, s - face, w, face);
    }
    if spec.get("blocking").is_some_and(|v| truthy(Some(v))) {
        let ys = s / 2.0 - face / 2.0;
        let mut js: Vec<Value> = pieces.iter().filter(|p| p["kind"] == json!("joist")).cloned().collect();
        js.sort_by(|a, b| crate::js::ord(a["x"].as_f64().unwrap_or(0.0) - b["x"].as_f64().unwrap_or(0.0)));
        for i in 1..js.len() {
            let gap = js[i]["x"].as_f64().unwrap_or(0.0) - (js[i - 1]["x"].as_f64().unwrap_or(0.0) + face);
            if gap > 1.0 {
                add_piece(&mut pieces, "blocking", size, gap, js[i - 1]["x"].as_f64().unwrap_or(0.0) + face, ys, gap, face);
            }
        }
    }
    let mut m = panel_map(&spec, pieces, json!([]));
    m.insert("width".into(), json!(w));
    m.insert("height".into(), json!(s));
    finish(m)
}
/// `roofPanel(spec)`.
pub fn roof_panel(spec_in: Option<&Value>) -> Value {
    let spec = spec_merge(roof_defaults(), spec_in);
    let material = spec.get("material").and_then(Value::as_str).unwrap_or("timber");
    let size = spec.get("size").and_then(Value::as_str).unwrap_or("2x6");
    let ridge = spec.get("ridge").and_then(Value::as_str).unwrap_or("2x8");
    let sz = size_of(material, size);
    let rg = size_of(material, ridge);
    let Some(sz) = sz else {
        let mut m = panel_map(&spec, Vec::new(), json!([{ "code": "size", "size": size }]));
        m.insert("summary".into(), summary(&[], None));
        return Value::Object(m);
    };
    let run = spec.get("run").and_then(Value::as_f64).unwrap_or(3000.0);
    let rise = spec.get("rise").and_then(Value::as_f64).unwrap_or(1500.0);
    let slope = (run * run + rise * rise).sqrt();
    let overhang = spec.get("overhang").and_then(Value::as_f64).unwrap_or(400.0);
    let len = slope + overhang * slope / run;
    let face = sz.get("face").and_then(Value::as_f64).unwrap_or(0.0);
    let spacing = spec.get("spacing").and_then(Value::as_f64).unwrap_or(600.0);
    let length = spec.get("length").and_then(Value::as_f64).unwrap_or(4800.0);
    let mut pairs = vec![0.0];
    let mut c = spacing;
    while c < length - face {
        pairs.push(c - face / 2.0);
        c += spacing;
    }
    pairs.push(length - face);
    let mut pair_at: Vec<f64> = Vec::new();
    for p in pairs {
        let p = r1(p);
        if !pair_at.iter().any(|v| (*v - p).abs() < 1e-9) {
            pair_at.push(p);
        }
    }
    let n_pairs = pair_at.len() as f64;
    let ridge_t = rg.as_ref().and_then(|z| z.get("face").and_then(Value::as_f64)).unwrap_or(face);
    let total = 2.0 * (run + overhang);
    let mut pieces: Vec<Value> = Vec::new();
    let right_h = rise * (run + overhang) / run;
    add_piece(&mut pieces, "rafter", size, len, 0.0, 0.0, run + overhang, right_h);
    add_piece(&mut pieces, "rafter", size, len, run + overhang, 0.0, run + overhang, right_h);
    let ridge_depth =
        rg.as_ref().and_then(|z| z.get("depth").and_then(Value::as_f64)).unwrap_or(sz.get("depth").and_then(Value::as_f64).unwrap_or(0.0));
    add_piece(&mut pieces, "ridge", ridge, length, run + overhang - ridge_t / 2.0, right_h - ridge_depth / 2.0, ridge_t, ridge_depth);
    let mut m = panel_map(&spec, pieces, json!([]));
    m.insert("width".into(), json!(total));
    m.insert("height".into(), json!(right_h + 100.0));
    m.insert("counts".into(), json!({ "rafter": 2.0 * n_pairs, "ridge": 1 }));
    m.insert("pairAt".into(), json!(pair_at));
    m.insert("pitch".into(), json!(rise.atan2(run) * 180.0 / std::f64::consts::PI));
    finish(m)
}
/// `panelOf(spec)` by `spec.kind`.
pub fn panel_of(spec: &Value) -> Value {
    match spec.get("kind").and_then(Value::as_str) {
        Some("floor") => floor_panel(Some(spec)),
        Some("roof") => roof_panel(Some(spec)),
        _ => wall_panel(Some(spec)),
    }
}
/// `cutList(panel)`.
pub fn cut_list(panel: &Value) -> Vec<Value> {
    let pieces = panel.get("pieces").and_then(Value::as_array).cloned().unwrap_or_default();
    let counts = panel.get("counts").and_then(Value::as_object).cloned();
    let mut rows: Vec<Map<String, Value>> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for pc in &pieces {
        let mark = pc.get("mark").and_then(Value::as_str).unwrap_or("").to_string();
        if keys.contains(&mark) {
            continue;
        }
        keys.push(mark.clone());
        rows.push(
            json!({
                "mark": mark, "kind": pc.get("kind").cloned().unwrap_or(json!("")), "size": pc.get("size").cloned().unwrap_or(json!("")),
                "length": pc.get("length").cloned().unwrap_or(json!(0)), "count": pieces.iter().filter(|q| q["mark"] == json!(mark)).count()
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
        );
    }
    if let Some(c) = counts {
        for r in rows.iter_mut() {
            let Some(kind) = r.get("kind").and_then(Value::as_str).map(str::to_string) else { continue };
            let same = pieces.iter().filter(|p| p.get("kind").and_then(Value::as_str) == Some(kind.as_str())).count().max(1);
            let cnt = r.get("count").and_then(Value::as_f64).unwrap_or(0.0);
            let mult = c.get(&kind).and_then(Value::as_f64).unwrap_or(0.0);
            r.insert("count".into(), json!((cnt * mult / same as f64).round()));
        }
    }
    let mut out: Vec<Value> = rows
        .into_iter()
        .map(|mut r| {
            let len = r.get("length").and_then(Value::as_f64).unwrap_or(0.0);
            let cnt = r.get("count").and_then(Value::as_f64).unwrap_or(0.0);
            r.insert("total".into(), json!((len * cnt).round() / 1000.0));
            Value::Object(r)
        })
        .collect();
    out.sort_by(|a, b| {
        let sa = a.get("size").and_then(Value::as_str).unwrap_or("");
        let sb = b.get("size").and_then(Value::as_str).unwrap_or("");
        crate::js::locale_compare(sa, sb)
            .total_cmp(&0.0)
            .then(b.get("length").and_then(Value::as_f64).unwrap_or(0.0).total_cmp(&a.get("length").and_then(Value::as_f64).unwrap_or(0.0)))
    });
    out
}
/// `nestPanels(panels, { stock, kerf, trim, keep })`.
pub fn nest_panels(panels: &[Value], opts: Option<&Value>) -> Value {
    let stock: Vec<f64> = opts
        .and_then(|o| o.get("stock"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_else(|| vec![2400.0, 3000.0, 3600.0, 4800.0, 6000.0]);
    let kerf = opts.and_then(|o| o.get("kerf")).and_then(Value::as_f64).unwrap_or(3.0);
    let trim = opts.and_then(|o| o.get("trim")).and_then(Value::as_f64).unwrap_or(0.0);
    let keep = opts.and_then(|o| o.get("keep")).and_then(Value::as_f64).unwrap_or(600.0);
    let mut pieces: Vec<crate::nest::Piece> = Vec::new();
    for p in panels {
        let material = p.pointer("/spec/material").and_then(Value::as_str).unwrap_or("timber").to_string();
        for r in cut_list(p) {
            pieces.push(crate::nest::Piece {
                mark: r.get("mark").and_then(Value::as_str).unwrap_or("").to_string(),
                profile: r.get("size").and_then(Value::as_str).unwrap_or("").to_string(),
                material: material.clone(),
                length: r.get("length").and_then(Value::as_f64).unwrap_or(0.0),
                count: r.get("count").and_then(Value::as_f64).unwrap_or(0.0),
            });
        }
    }
    crate::nest::nest_json(&crate::nest::nest_bars(&pieces, &crate::nest::Stock::All(stock), kerf, trim, keep))
}
/// `panelProblems(panel, stock, { name })`.
pub fn panel_problems(panel: &Value, stock: Option<&[f64]>, name: &str) -> Vec<Value> {
    let stock = stock.unwrap_or(&[2400.0, 3000.0, 3600.0, 4800.0, 6000.0]);
    let max = stock.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut out = Vec::new();
    let mut push = |code: &str, severity: &str, vars: Value, id_extra: Value| {
        let mut v = Map::new();
        v.insert("name".into(), json!(name));
        if let Some(o) = vars.as_object() {
            for (k, x) in o {
                v.insert(k.clone(), x.clone());
            }
        }
        out.push(json!({
            "id": format!("frm:{code}:{name}:{}", crate::js::string_of(Some(&id_extra))),
            "code": format!("frm.{code}"), "severity": severity, "msg": { "key": format!("frm.prob.{code}"), "vars": Value::Object(v) },
            "about": [], "source": { "kind": "engine", "name": "detailcraft.framing" }, "panel": name
        }));
    };
    for i in panel.get("issues").and_then(Value::as_array).into_iter().flatten() {
        let id_extra = i.get("at").or_else(|| i.get("size")).or_else(|| i.get("mark")).cloned().unwrap_or(Value::Null);
        push(i.get("code").and_then(Value::as_str).unwrap_or(""), "error", i.clone(), id_extra);
    }
    for r in cut_list(panel) {
        let len = r.get("length").and_then(Value::as_f64).unwrap_or(0.0);
        if len > max {
            push(
                "long",
                "warning",
                json!({ "mark": r.get("mark").cloned().unwrap_or(json!("")), "length": round(len), "max": max }),
                r.get("mark").cloned().unwrap_or(Value::Null),
            );
        }
    }
    if panel.pointer("/spec/kind").and_then(Value::as_str) == Some("wall")
        && panel.pointer("/spec/spacing").and_then(Value::as_f64).unwrap_or(0.0) > 610.0
    {
        push("spacing", "warning", json!({ "spacing": panel.pointer("/spec/spacing").cloned().unwrap_or(json!(0)) }), Value::Null);
    }
    out
}
/// `cleanPanelSpec(j)`.
pub fn clean_panel_spec(j: &Value) -> Option<Value> {
    if !j.is_object() {
        return None;
    }
    let kind = j.get("kind").and_then(Value::as_str).filter(|k| ["wall", "floor", "roof"].contains(k))?;
    let material = j.get("material").and_then(Value::as_str).filter(|m| ["timber", "lgs"].contains(m)).unwrap_or("timber");
    let sizes = if material == "lgs" { steel() } else { timber() };
    let size = |v: Option<&Value>, d: &str| -> String {
        match v.and_then(Value::as_str) {
            Some(s) if sizes.get(s).is_some() => s.to_string(),
            _ => d.to_string(),
        }
    };
    let def = if material == "lgs" {
        match kind {
            "wall" => "C92-1.2",
            "floor" => "C200-1.5",
            _ => "C150-1.2",
        }
    } else {
        match kind {
            "wall" => "2x4",
            "floor" => "2x10",
            _ => "2x6",
        }
    };
    let place = j.get("place").filter(|v| v.is_object()).map(|p| {
        json!({
            "x": clamp_n(p.get("x"), -1e6, 1e6, 0.0), "y": clamp_n(p.get("y"), -1e6, 1e6, 0.0),
            "z": clamp_n(p.get("z"), -1e5, 1e5, 0.0), "angle": clamp_n(p.get("angle"), -360.0, 360.0, 0.0)
        })
    });
    let id: String =
        crate::js::string_of(j.get("id")).chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').take(20).collect();
    let name: String = crate::js::string_of(j.get("name")).chars().filter(|c| !(*c <= '\u{1f}' || *c == '\u{7f}')).take(60).collect();
    let mut out = Map::new();
    out.insert("id".into(), json!(id));
    out.insert("name".into(), json!(name));
    out.insert("kind".into(), json!(kind));
    out.insert("material".into(), json!(material));
    out.insert("size".into(), json!(size(j.get("size"), def)));
    if kind == "wall" {
        out.insert("length".into(), json!(clamp_n(j.get("length"), 300.0, 30000.0, 3600.0)));
        out.insert("height".into(), json!(clamp_n(j.get("height"), 600.0, 8000.0, 2400.0)));
        out.insert("spacing".into(), json!(clamp_n(j.get("spacing"), 200.0, 900.0, 400.0)));
        out.insert("topPlates".into(), json!(clamp_n(j.get("topPlates"), 1.0, 3.0, 2.0)));
        out.insert("headerSize".into(), json!(size(j.get("headerSize"), if material == "lgs" { "C200-1.5" } else { "2x10" })));
        out.insert("headerPlies".into(), json!(clamp_n(j.get("headerPlies"), 1.0, 4.0, 2.0)));
        let ops: Vec<Value> = j
            .get("openings")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(40)
            .map(|o| {
                json!({
                    "x": clamp_n(o.get("x"), 0.0, 30000.0, 0.0), "width": clamp_n(o.get("width"), 200.0, 10000.0, 900.0),
                    "height": clamp_n(o.get("height"), 200.0, 6000.0, 2100.0), "sill": clamp_n(o.get("sill"), 0.0, 6000.0, 0.0)
                })
            })
            .collect();
        out.insert("openings".into(), Value::Array(ops));
    } else if kind == "floor" {
        out.insert("width".into(), json!(clamp_n(j.get("width"), 300.0, 30000.0, 3600.0)));
        out.insert("span".into(), json!(clamp_n(j.get("span"), 600.0, 12000.0, 4200.0)));
        out.insert("spacing".into(), json!(clamp_n(j.get("spacing"), 200.0, 900.0, 400.0)));
        out.insert("rim".into(), json!(j.get("rim").is_none_or(|v| truthy(Some(v)))));
        out.insert("blocking".into(), json!(j.get("blocking").is_some_and(|v| truthy(Some(v)))));
    } else {
        out.insert("length".into(), json!(clamp_n(j.get("length"), 600.0, 30000.0, 4800.0)));
        out.insert("run".into(), json!(clamp_n(j.get("run"), 600.0, 12000.0, 3000.0)));
        out.insert("rise".into(), json!(clamp_n(j.get("rise"), 100.0, 12000.0, 1500.0)));
        out.insert("overhang".into(), json!(clamp_n(j.get("overhang"), 0.0, 2000.0, 400.0)));
        out.insert("spacing".into(), json!(clamp_n(j.get("spacing"), 200.0, 1200.0, 600.0)));
        out.insert("ridge".into(), json!(size(j.get("ridge"), if material == "lgs" { "C200-1.5" } else { "2x8" })));
    }
    if let Some(p) = place {
        out.insert("place".into(), p);
    }
    Some(Value::Object(out))
}
/// `cleanFraming(j)`: what a model file keeps.
pub fn clean_framing(j: &Value) -> Option<Value> {
    if !j.is_object() {
        return None;
    }
    let mut panels: Vec<Value> =
        j.get("panels").and_then(Value::as_array).into_iter().flatten().take(200).filter_map(clean_panel_spec).collect();
    let mut seen: Vec<String> = Vec::new();
    for (i, p) in panels.iter_mut().enumerate() {
        let id = p.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        if id.is_empty() || seen.contains(&id) {
            let mut base = format!("p{}", i + 1);
            if seen.contains(&base) {
                base.push('x');
            }
            if let Some(o) = p.as_object_mut() {
                o.insert("id".into(), json!(base.clone()));
            }
            seen.push(base);
        } else {
            seen.push(id);
        }
    }
    if panels.is_empty() { None } else { Some(json!({ "panels": panels })) }
}
pub fn _keep(_: Res<()>) {}

fn esc(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            _ => o.push(c),
        }
    }
    o
}
fn nf(v: f64) -> String {
    crate::js::num_to_string(r1(v))
}
/// `panelSvg(panel, { words, title })`: the shop drawing as SVG text.
pub fn panel_svg(panel: &Value, words: Option<&Value>, title: &str) -> String {
    let w_panel = panel.get("width").and_then(Value::as_f64).unwrap_or(1000.0);
    let h_panel = panel.get("height").and_then(Value::as_f64).unwrap_or(1000.0);
    let w_panel = if w_panel == 0.0 { 1000.0 } else { w_panel };
    let h_panel = if h_panel == 0.0 { 1000.0 } else { h_panel };
    let margin = max(w_panel, h_panel) * 0.12;
    let vw = w_panel + 2.0 * margin;
    let vh = h_panel + 2.0 * margin;
    let fs = max(w_panel, h_panel) / 60.0;
    let kind = panel.pointer("/spec/kind").and_then(Value::as_str).unwrap_or("wall");
    let roof = kind == "roof";
    let lgs = panel.pointer("/spec/material").and_then(Value::as_str) == Some("lgs");
    let yy = |y: f64, h: f64| if kind == "wall" || kind == "roof" { margin + h_panel - y - h } else { margin + y };
    let color = |k: &str| match k {
        "stud" => "#8a6a3a",
        "king" => "#6b4f27",
        "jack" => "#6b4f27",
        "header" => "#a0522d",
        "cripple" => "#a58b5a",
        "sill" => "#a58b5a",
        "plate" => "#5c4a2e",
        "joist" => "#8a6a3a",
        "rim" => "#5c4a2e",
        "blocking" => "#a58b5a",
        "rafter" => "#8a6a3a",
        "ridge" => "#5c4a2e",
        _ => "#999",
    };
    let label = if !title.is_empty() {
        title.to_string()
    } else if let Some(w) = words.and_then(|w| w.get("drawing")).and_then(Value::as_str) {
        w.to_string()
    } else {
        "Framing panel".into()
    };
    let mut parts: Vec<String> = Vec::new();
    parts.push(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" role=\"img\" aria-label=\"{}\" font-family=\"sans-serif\" font-size=\"{}\">",
        nf(vw), nf(vh), esc(&label), nf(fs)
    ));
    parts.push(format!("<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#fff\"/>", nf(vw), nf(vh)));
    for p in panel.get("pieces").and_then(Value::as_array).into_iter().flatten() {
        let pk = p.get("kind").and_then(Value::as_str).unwrap_or("");
        let x = margin + p.get("x").and_then(Value::as_f64).unwrap_or(0.0);
        let py = p.get("y").and_then(Value::as_f64).unwrap_or(0.0);
        let pw = p.get("w").and_then(Value::as_f64).unwrap_or(0.0);
        let ph = p.get("h").and_then(Value::as_f64).unwrap_or(0.0);
        let mark = p.get("mark").and_then(Value::as_str).unwrap_or("");
        let id = p.get("id").and_then(Value::as_str).unwrap_or("");
        let min_t = max(ph, fs * 0.25);
        if roof && pk == "rafter" {
            let rise = ph;
            let run = pw;
            let left = p.get("x").and_then(Value::as_f64).unwrap_or(0.0) == 0.0;
            let pts = if left { [[x, yy(0.0, 0.0)], [x + run, yy(rise, 0.0)]] } else { [[x, yy(rise, 0.0)], [x + run, yy(0.0, 0.0)]] };
            parts.push(format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" data-piece=\"{}\"/>",
                nf(pts[0][0]),
                nf(pts[0][1]),
                nf(pts[1][0]),
                nf(pts[1][1]),
                color("rafter"),
                nf(max(fs * 0.5, 40.0)),
                esc(id)
            ));
            continue;
        }
        let h = if pk == "plate" || pk == "sill" { min_t } else { ph };
        parts.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" fill-opacity=\"0.55\" stroke=\"#222\" stroke-width=\"{}\" data-piece=\"{}\" data-mark=\"{}\"/>",
            nf(x), nf(yy(py, h)), nf(pw), nf(h), if lgs { String::from("#b8c2cc") } else { String::from(color(pk)) }, nf(fs / 14.0), esc(id), esc(mark)
        ));
        if pk != "plate" && pk != "sill" && pw >= fs * 0.8 && ph >= fs * 1.2 && pk != "cripple" {
            let cx = x + pw / 2.0;
            let cy = yy(py, h) + h / 2.0;
            parts.push(format!(
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" dominant-baseline=\"middle\" transform=\"rotate(-90 {} {})\">{}</text>",
                nf(cx),
                nf(cy),
                nf(cx),
                nf(cy),
                esc(mark)
            ));
        } else if pk == "plate" {
            parts.push(format!(
                "<text x=\"{}\" y=\"{}\" font-size=\"{}\">{}</text>",
                nf(x + 40.0),
                nf(yy(py, h) - fs * 0.2),
                nf(fs * 0.8),
                esc(mark)
            ));
        }
    }
    if kind == "wall" {
        let base = panel
            .get("pieces")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|q| q["kind"] == json!("plate"))
            .and_then(|q| q["h"].as_f64())
            .unwrap_or(38.0);
        for o in panel.pointer("/spec/openings").and_then(Value::as_array).into_iter().flatten() {
            let ox = margin + o.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let oh = o.get("height").and_then(Value::as_f64).unwrap_or(0.0);
            let sill = o.get("sill").and_then(Value::as_f64).unwrap_or(0.0);
            let oy = yy(base + sill, oh);
            parts.push(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#2a6\" stroke-width=\"{}\" stroke-dasharray=\"{} {}\"/>",
                nf(ox), nf(oy), nf(o.get("width").and_then(Value::as_f64).unwrap_or(0.0)), nf(oh), nf(fs / 10.0), nf(fs), nf(fs / 2.0)
            ));
        }
    }
    let dim = |x1: f64, y1: f64, x2: f64, y2: f64, text: String| -> String {
        format!(
            "<g stroke=\"#c0392b\" fill=\"#c0392b\" stroke-width=\"{}\"><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" stroke=\"none\">{}</text></g>",
            nf(fs / 14.0),
            nf(x1),
            nf(y1),
            nf(x2),
            nf(y2),
            nf((x1 + x2) / 2.0),
            nf((y1 + y2) / 2.0 - fs * 0.4),
            esc(&text)
        )
    };
    parts.push(dim(
        margin,
        margin + h_panel + margin * 0.5,
        margin + w_panel,
        margin + h_panel + margin * 0.5,
        crate::js::num_to_string(round(w_panel)),
    ));
    parts.push(format!(
        "<g stroke=\"#c0392b\" fill=\"#c0392b\" stroke-width=\"{}\"><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" stroke=\"none\" transform=\"rotate(-90 {} {})\">{}</text></g>",
        nf(fs / 14.0), nf(margin * 0.5), nf(margin), nf(margin * 0.5), nf(margin + h_panel), nf(margin * 0.5 - fs * 0.4), nf(margin + h_panel / 2.0), nf(margin * 0.5 - fs * 0.4), nf(margin + h_panel / 2.0), crate::js::num_to_string(round(h_panel))
    ));
    if !title.is_empty() {
        parts.push(format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" font-weight=\"bold\">{}</text>",
            nf(margin),
            nf(margin * 0.6),
            nf(fs * 1.3),
            esc(title)
        ));
    }
    parts.push("</svg>".into());
    parts.join("")
}

/// `placePanel(panel, place)`: the members and custom profiles a panel makes in the model.
pub fn place_panel(panel: &Value, place: Option<&Value>) -> Value {
    let spec = panel.get("spec").cloned().unwrap_or(json!({}));
    let kind = spec.get("kind").and_then(Value::as_str).unwrap_or("wall");
    let material_s = spec.get("material").and_then(Value::as_str).unwrap_or("timber");
    let lgs = material_s == "lgs";
    let angle = place.and_then(|p| p.get("angle")).and_then(Value::as_f64).unwrap_or(0.0);
    let a = angle * std::f64::consts::PI / 180.0;
    let (ux, uy) = (a.cos(), a.sin());
    let (nx, ny) = (-a.sin(), a.cos());
    let ox = place.and_then(|p| p.get("x")).and_then(Value::as_f64).unwrap_or(0.0);
    let oy = place.and_then(|p| p.get("y")).and_then(Value::as_f64).unwrap_or(0.0);
    let oz = place.and_then(|p| p.get("z")).and_then(Value::as_f64).unwrap_or(0.0);
    let at = |u: f64, n: f64, z: f64| -> Value { json!([r1(ox + ux * u + nx * n), r1(oy + uy * u + ny * n), r1(oz + z)]) };
    let mut profiles: Vec<Value> = Vec::new();
    let mut members: Vec<Value> = Vec::new();
    let profile_for = |profiles: &mut Vec<Value>, size: &str, across: f64, up: f64| -> String {
        if lgs {
            let name = format!("LGS {size}");
            if !profiles.iter().any(|p| p["name"] == json!(name))
                && let Some(lum) = size_of("lgs", size)
            {
                profiles.push(json!({
                    "name": name, "kind": "C", "d": lum["depth"], "bf": lum["face"], "tw": lum["t"], "tf": lum["t"]
                }));
            }
            name
        } else {
            let name = format!("TIM {}x{}", nf(across), nf(up));
            if !profiles.iter().any(|p| p["name"] == json!(name)) {
                profiles.push(json!({ "name": name, "kind": "FLAT", "b": r1(across), "t": r1(up), "density": 500.0 }));
            }
            name
        }
    };
    let material = if lgs { "S235" } else { "timber" };
    let push = |members: &mut Vec<Value>, ty: &str, profile: &str, start: Value, end: Value, mark: &str, panel_id: &str, rotation: f64| {
        members.push(json!({
            "type": ty, "profile": profile, "material": material, "position": "middle", "rotation": rotation,
            "start": start, "end": end, "name": mark, "panel": panel_id
        }));
    };
    let pid = spec.get("id").and_then(Value::as_str).unwrap_or("");
    let mut plies: Vec<(String, usize)> = Vec::new();
    for pc in panel.get("pieces").and_then(Value::as_array).into_iter().flatten() {
        let pk = pc.get("kind").and_then(Value::as_str).unwrap_or("");
        let size = pc.get("size").and_then(Value::as_str).unwrap_or("");
        let Some(lum) = size_of(material_s, size) else { continue };
        let px = pc.get("x").and_then(Value::as_f64).unwrap_or(0.0);
        let py = pc.get("y").and_then(Value::as_f64).unwrap_or(0.0);
        let pw = pc.get("w").and_then(Value::as_f64).unwrap_or(0.0);
        let ph = pc.get("h").and_then(Value::as_f64).unwrap_or(0.0);
        let mark = pc.get("mark").and_then(Value::as_str).unwrap_or("");
        if kind == "wall" {
            let vertical = ["stud", "king", "jack", "cripple"].contains(&pk);
            let in_plane = if vertical { pw } else { ph };
            let face = lum["face"].as_f64().unwrap_or(0.0);
            let depth = lum["depth"].as_f64().unwrap_or(0.0);
            let normal = if (in_plane - face).abs() < 1.0 { depth } else { face };
            let mut off = 0.0;
            if pk == "header" {
                let key = format!("{}|{}", nf(px), nf(py));
                let k = plies.iter().find(|(kk, _)| *kk == key).map_or(0, |(_, k)| *k);
                if let Some(e) = plies.iter_mut().find(|(kk, _)| *kk == key) {
                    e.1 += 1;
                } else {
                    plies.push((key, 1));
                }
                off = k as f64 * normal;
            }
            let prof = profile_for(&mut profiles, size, normal, in_plane);
            let rot = if lgs { 90.0 } else { 0.0 };
            if vertical {
                push(&mut members, "column", &prof, at(px + pw / 2.0, off, py), at(px + pw / 2.0, off, py + ph), mark, pid, rot);
            } else {
                push(&mut members, "beam", &prof, at(px, off, py + ph / 2.0), at(px + pw, off, py + ph / 2.0), mark, pid, rot);
            }
        } else if kind == "floor" {
            let face = lum["face"].as_f64().unwrap_or(0.0);
            let depth = lum["depth"].as_f64().unwrap_or(0.0);
            let prof = profile_for(&mut profiles, size, face, depth);
            let z = depth / 2.0;
            if pk == "joist" {
                push(&mut members, "beam", &prof, at(px + pw / 2.0, py, z), at(px + pw / 2.0, py + ph, z), mark, pid, 0.0);
            } else {
                push(&mut members, "beam", &prof, at(px, py + ph / 2.0, z), at(px + pw, py + ph / 2.0, z), mark, pid, 0.0);
            }
        }
    }
    if kind == "roof" {
        let sz = size_of(material_s, spec.get("size").and_then(Value::as_str).unwrap_or("2x6"));
        let rg = size_of(material_s, spec.get("ridge").and_then(Value::as_str).unwrap_or("2x8")).or_else(|| sz.clone());
        if let (Some(sz), Some(rg)) = (sz, rg) {
            let prof = profile_for(
                &mut profiles,
                spec.get("size").and_then(Value::as_str).unwrap_or("2x6"),
                sz["face"].as_f64().unwrap_or(0.0),
                sz["depth"].as_f64().unwrap_or(0.0),
            );
            let rprof = profile_for(
                &mut profiles,
                spec.get("ridge").and_then(Value::as_str).unwrap_or("2x8"),
                rg["face"].as_f64().unwrap_or(0.0),
                rg["depth"].as_f64().unwrap_or(0.0),
            );
            let face = sz["face"].as_f64().unwrap_or(0.0);
            let pairs = panel.get("pairAt").and_then(Value::as_array).cloned().unwrap_or_else(|| vec![json!(0.0)]);
            let p_len = spec.get("length").and_then(Value::as_f64).unwrap_or(4800.0);
            for pc in panel.get("pieces").and_then(Value::as_array).into_iter().flatten() {
                let pk = pc.get("kind").and_then(Value::as_str).unwrap_or("");
                let px = pc.get("x").and_then(Value::as_f64).unwrap_or(0.0);
                let py = pc.get("y").and_then(Value::as_f64).unwrap_or(0.0);
                let pw = pc.get("w").and_then(Value::as_f64).unwrap_or(0.0);
                let ph = pc.get("h").and_then(Value::as_f64).unwrap_or(0.0);
                let mark = pc.get("mark").and_then(Value::as_str).unwrap_or("");
                if pk == "rafter" {
                    let left = px == 0.0;
                    for c in &pairs {
                        let n = c.as_f64().unwrap_or(0.0) + face / 2.0;
                        push(
                            &mut members,
                            "beam",
                            &prof,
                            at(if left { px } else { px + pw }, n, 0.0),
                            at(if left { px + pw } else { px }, n, ph),
                            mark,
                            pid,
                            0.0,
                        );
                    }
                } else if pk == "ridge" {
                    push(
                        &mut members,
                        "beam",
                        &rprof,
                        at(px + pw / 2.0, 0.0, py + ph / 2.0),
                        at(px + pw / 2.0, p_len, py + ph / 2.0),
                        mark,
                        pid,
                        0.0,
                    );
                }
            }
        }
    }
    json!({ "profiles": profiles, "members": members })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn count(p: &Value, kind: &str) -> usize {
        p["pieces"].as_array().into_iter().flatten().filter(|x| x["kind"] == json!(kind)).count()
    }
    #[test]
    fn timber_and_steel_panels() {
        let w = wall_panel(None);
        assert_eq!(count(&w, "plate"), 3);
        assert_eq!(w["pieces"][0]["length"].as_f64(), Some(3600.0));
        assert_eq!(
            w["pieces"].as_array().into_iter().flatten().find(|p| p["kind"] == json!("stud")).map(|p| p["length"].as_f64().unwrap_or(0.0)),
            Some(2286.0)
        );
        assert_eq!(count(&w, "stud"), 10);
        let w = wall_panel(Some(
            &json!({ "length": 3600, "height": 2700, "openings": [{ "x": 1200, "width": 900, "height": 2100, "sill": 0 }] }),
        ));
        assert_eq!(count(&w, "stud"), 7);
        assert_eq!(count(&w, "king"), 2);
        assert_eq!(count(&w, "jack"), 2);
        assert_eq!(
            w["pieces"].as_array().into_iter().flatten().find(|p| p["kind"] == json!("jack")).map(|p| p["length"].as_f64().unwrap_or(0.0)),
            Some(2062.0)
        );
        assert_eq!(count(&w, "header"), 2);
        assert_eq!(
            w["pieces"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|p| p["kind"] == json!("header"))
                .map(|p| p["length"].as_f64().unwrap_or(0.0)),
            Some(976.0)
        );
        let hdr = w["pieces"].as_array().into_iter().flatten().find(|p| p["kind"] == json!("header")).cloned().unwrap_or(Value::Null);
        assert_eq!(hdr["y"].as_f64(), Some(2100.0));
        assert_eq!(hdr["h"].as_f64(), Some(235.0));
        assert_eq!(count(&w, "cripple"), 3);
        assert_eq!(w["pieces"][0].as_object().map_or(0, |o| o.len()) > 0, true);
        let cr = w["pieces"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["kind"] == json!("cripple"))
            .map(|p| p["length"].as_f64().unwrap_or(0.0))
            .unwrap_or(0.0);
        assert_eq!(cr, 289.0);
        assert_eq!(count(&w, "sill"), 0);
        assert_eq!(w["issues"].as_array().map_or(0, Vec::len), 0);
        assert_eq!(w["pieces"].as_array().map_or(0, Vec::len), 19);
        let win = wall_panel(Some(
            &json!({ "length": 3600, "height": 2700, "openings": [{ "x": 1200, "width": 1200, "height": 1200, "sill": 900 }] }),
        ));
        assert_eq!(count(&win, "sill"), 1);
        assert_eq!(
            win["pieces"].as_array().into_iter().flatten().find(|p| p["kind"] == json!("sill")).map(|p| p["y"].as_f64().unwrap_or(0.0)),
            Some(862.0)
        );
        assert_eq!(
            wall_panel(Some(
                &json!({ "length": 3600, "height": 2400, "openings": [{ "x": 1200, "width": 900, "height": 2100, "sill": 0 }] })
            ))["issues"][0]["code"],
            json!("tall")
        );
        assert_eq!(
            wall_panel(Some(&json!({ "length": 3600, "height": 2700, "openings": [{ "x": 10, "width": 900, "height": 2100 }] })))["issues"]
                [0]["code"],
            json!("edge")
        );
        let ov = wall_panel(Some(
            &json!({ "length": 3600, "height": 2700, "openings": [{ "x": 1200, "width": 900, "height": 2100 }, { "x": 1700, "width": 900, "height": 2100 }] }),
        ));
        assert!(ov["issues"].as_array().into_iter().flatten().any(|i| i["code"] == json!("overlap")));
        assert_eq!(wall_panel(Some(&json!({ "size": "9x9" })))["issues"][0]["code"], json!("size"));
        let s = wall_panel(Some(
            &json!({ "material": "lgs", "size": "C92-1.2", "headerSize": "C200-1.5", "length": 3000, "height": 2700, "spacing": 600, "openings": [] }),
        ));
        assert_eq!(count(&s, "plate"), 2);
        assert_eq!(
            s["pieces"].as_array().into_iter().flatten().find(|p| p["kind"] == json!("stud")).map(|p| p["length"].as_f64().unwrap_or(0.0)),
            Some(2697.6)
        );
        let cl = cut_list(&w);
        assert_eq!(cl.iter().filter_map(|r| r["count"].as_f64()).sum::<f64>(), 19.0);
        assert_eq!(cl.iter().find(|r| r["kind"] == json!("stud")).map(|r| r["count"].as_f64().unwrap_or(0.0)), Some(7.0));
        assert!(cl.iter().all(|r| {
            (r["total"].as_f64().unwrap_or(0.0) - r["length"].as_f64().unwrap_or(0.0) * r["count"].as_f64().unwrap_or(0.0) / 1000.0).abs()
                < 0.001
        }));
        let w2 = wall_panel(Some(&json!({ "length": 3600, "height": 2700 })));
        let nest = nest_panels(&[w2], None);
        let g = nest["groups"].as_array().into_iter().flatten().find(|q| q["profile"] == json!("2x4")).cloned().unwrap_or(Value::Null);
        assert!(g["bars"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(g["tooLong"].as_array().is_some_and(Vec::is_empty));
        let p9000 = panel_problems(&wall_panel(Some(&json!({ "length": 9000, "height": 2700 }))), Some(&[2400.0, 3000.0, 3600.0]), "");
        assert!(p9000.iter().any(|p| p["code"] == json!("frm.long")));
        let fl = floor_panel(None);
        assert_eq!(count(&fl, "joist"), 10);
        assert_eq!(
            fl["pieces"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|p| p["kind"] == json!("joist"))
                .map(|p| p["length"].as_f64().unwrap_or(0.0)),
            Some(4124.0)
        );
        assert_eq!(count(&fl, "rim"), 2);
        let fb = floor_panel(Some(&json!({ "blocking": true })));
        assert_eq!(count(&fb, "blocking"), 9);
        let lens: Vec<String> = fb["pieces"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["kind"] == json!("blocking"))
            .map(|p| crate::js::num_to_string(p["length"].as_f64().unwrap_or(0.0)))
            .collect();
        assert_eq!(lens.join(","), "343,362,362,362,362,362,362,362,343");
        let rf = roof_panel(None);
        let rlen = rf["pieces"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["kind"] == json!("rafter"))
            .map(|p| p["length"].as_f64().unwrap_or(0.0))
            .unwrap_or(0.0);
        let exp = (3000.0f64.powi(2) + 1500.0f64.powi(2)).sqrt() + 400.0 * (3000.0f64.powi(2) + 1500.0f64.powi(2)).sqrt() / 3000.0;
        assert!((rlen - exp).abs() < 0.2);
        assert!((rf["pitch"].as_f64().unwrap_or(0.0) - 26.565).abs() < 0.01);
        let rl = cut_list(&rf);
        assert_eq!(rl.iter().find(|r| r["kind"] == json!("rafter")).map(|r| r["count"].as_f64().unwrap_or(0.0)), Some(18.0));
        assert_eq!(rl.iter().find(|r| r["kind"] == json!("ridge")).map(|r| r["count"].as_f64().unwrap_or(0.0)), Some(1.0));
        let clean = clean_framing(&json!({ "panels": [{ "kind": "wall", "length": "x", "height": 99999, "spacing": 5, "size": "9x9", "openings": [{ "x": -4, "width": 5 }], "id": "a b" }, { "kind": "door" }, { "kind": "roof", "rise": 800 }] })).expect("clean");
        let panels = clean["panels"].as_array().cloned().unwrap_or_default();
        assert_eq!(panels.len(), 2);
        assert_eq!(panels[0]["length"].as_f64(), Some(3600.0));
        assert_eq!(panels[0]["height"].as_f64(), Some(2400.0));
        assert_eq!(panels[0]["spacing"].as_f64(), Some(400.0));
        assert_eq!(panels[0]["size"], json!("2x4"));
        assert_eq!(panels[0]["id"], json!("ab"));
        assert_eq!(panels[0]["openings"][0]["x"].as_f64(), Some(0.0));
        assert_eq!(panels[0]["openings"][0]["width"].as_f64(), Some(900.0));
        assert!(clean_framing(&json!({ "panels": [] })).is_none());
        assert!(clean_framing(&Value::Null).is_none());
        assert_eq!(
            clean_panel_spec(&json!({ "kind": "wall", "material": "lgs", "size": "2x4" })).map(|p| p["size"].clone()),
            Some(json!("C92-1.2"))
        );
    }
}

#[cfg(test)]
mod const_tests {
    use super::*;
    #[test]
    fn framing_constants_oracle() {
        // oracle: node on app/framing.js MATERIALS / TIMBER_DENSITY
        assert_eq!(materials(), vec!["timber", "lgs"]);
        assert_eq!(timber_density(), 500.0);
    }
}

// ---- PDF panel sheets (framing.js panelPage / panelsPdf) ----

fn fnum(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

fn page_rect(items: &mut Vec<crate::display::Item>, x: f64, y: f64, rw: f64, rh: f64, w: f64, dash: Option<Vec<f64>>) {
    items.push(crate::display::Item::Path {
        pts: vec![[x, y], [x + rw, y], [x + rw, y + rh], [x, y + rh]],
        w,
        dash,
        closed: true,
        fill: false,
    });
}

fn page_text(items: &mut Vec<crate::display::Item>, s: String, x: f64, y: f64, h: f64, align: &'static str, rot: f64, bold: bool) {
    items.push(crate::display::Item::Text { s, x, y, h, align, rot, bold });
}

/// `panelPage(panel, { title, project, words, date })`: the shop sheet of one panel as a page for pdf.js — the panel
/// to scale with every piece marked, the overall dimensions, the cut list and the title block, A3 landscape.
pub fn panel_page(panel: &Value, opts: Option<&Value>) -> crate::display::List {
    let opt = |k: &str| opts.and_then(|o| o.get(k)).and_then(Value::as_str).unwrap_or("").to_string();
    let title = opt("title");
    let project = opt("project");
    let date = opt("date");
    let words = opts.and_then(|o| o.get("words")).and_then(Value::as_object).cloned().unwrap_or_default();
    let wd = |k: &str, d: &str| words.get(k).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| d.to_string());
    let kinds = words.get("kinds").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut items: Vec<crate::display::Item> = Vec::new();
    let (big_w, big_h, m) = (420.0f64, 297.0f64, 12.0f64);
    let draw_w = big_w - 2.0 * m;
    let draw_h = big_h - 70.0 - 34.0;
    let truthy_num = |v: Option<&Value>, d: f64| v.and_then(Value::as_f64).filter(|x| x.is_finite() && *x != 0.0).unwrap_or(d);
    let pw = truthy_num(panel.get("width"), 1000.0);
    let ph = truthy_num(panel.get("height"), 1000.0);
    let k = min(draw_w / pw, draw_h / ph);
    let ox = m + (draw_w - pw * k) / 2.0;
    let oy = 70.0 + (draw_h - ph * k) / 2.0;
    let spec = panel.get("spec");
    let kind = spec.and_then(|s| s.get("kind")).and_then(Value::as_str).unwrap_or("");
    let wall = kind == "wall" || kind == "roof";
    let roof = kind == "roof";
    let x_of = |x: f64| ox + x * k;
    let y_of = |y: f64, h: f64| if wall { oy + y * k } else { oy + (ph - y - h) * k };
    items.push(crate::display::Item::Path {
        pts: vec![[m, m], [big_w - m, m], [big_w - m, big_h - m], [m, big_h - m]],
        w: 0.5,
        dash: None,
        closed: true,
        fill: false,
    });
    let pieces = panel.get("pieces").and_then(Value::as_array).cloned().unwrap_or_default();
    for pc in &pieces {
        let pkind = pc.get("kind").and_then(Value::as_str).unwrap_or("");
        let (px, py, pwid, phei) = (fnum(pc, "x"), fnum(pc, "y"), fnum(pc, "w"), fnum(pc, "h"));
        let mark = pc.get("mark").map(|v| crate::js::string_of(Some(v))).unwrap_or_default();
        if roof && pkind == "rafter" {
            let left = px == 0.0;
            let pts = if left {
                vec![[x_of(px), y_of(0.0, 0.0)], [x_of(px + pwid), y_of(phei, 0.0)]]
            } else {
                vec![[x_of(px), y_of(phei, 0.0)], [x_of(px + pwid), y_of(0.0, 0.0)]]
            };
            items.push(crate::display::Item::Path { pts, w: max(0.5, 38.0 * k), dash: None, closed: false, fill: false });
            continue;
        }
        let hh = max(phei, 1.2 / k);
        page_rect(&mut items, x_of(px), y_of(py, hh), pwid * k, hh * k, 0.2, None);
        if pwid * k >= 3.5 && phei * k >= 6.0 && pkind != "cripple" {
            page_text(
                &mut items,
                mark,
                x_of(px) + pwid * k / 2.0,
                y_of(py, hh) + hh * k / 2.0,
                min(3.2, pwid * k * 0.9),
                "center",
                std::f64::consts::FRAC_PI_2,
                false,
            );
        } else if pkind == "plate" {
            page_text(&mut items, mark, x_of(px) + 2.0, y_of(py, hh) + hh * k + 1.0, 2.8, "left", 0.0, false);
        }
    }
    if kind == "wall" {
        let base = pieces
            .iter()
            .find(|q| q.get("kind").and_then(Value::as_str) == Some("plate"))
            .and_then(|q| q.get("h").and_then(Value::as_f64))
            .unwrap_or(38.0);
        for o in spec.and_then(|s| s.get("openings")).and_then(Value::as_array).into_iter().flatten() {
            let (o_x, o_w, o_h) = (fnum(o, "x"), fnum(o, "width"), fnum(o, "height"));
            let sill = o.get("sill").and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0);
            page_rect(&mut items, x_of(o_x), y_of(base + sill, o_h), o_w * k, o_h * k, 0.2, Some(vec![2.0, 1.0]));
        }
    }
    // overall dimensions
    items.push(crate::display::Item::Path {
        pts: vec![[x_of(0.0), oy - 8.0], [x_of(pw), oy - 8.0]],
        w: 0.2,
        dash: None,
        closed: false,
        fill: false,
    });
    page_text(&mut items, num_to_string(round(pw)), x_of(pw / 2.0), oy - 12.0, 3.2, "center", 0.0, false);
    items.push(crate::display::Item::Path {
        pts: vec![[ox - 8.0, oy], [ox - 8.0, oy + ph * k]],
        w: 0.2,
        dash: None,
        closed: false,
        fill: false,
    });
    page_text(&mut items, num_to_string(round(ph)), ox - 11.0, oy + ph * k / 2.0, 3.2, "center", std::f64::consts::FRAC_PI_2, false);
    // title and cut list (top band), title block (bottom)
    let head = if title.is_empty() { wd("sheet", "Framing panel") } else { title.clone() };
    page_text(&mut items, head, m + 3.0, big_h - m - 9.0, 6.0, "left", 0.0, true);
    let rows = cut_list(panel);
    let cols: Vec<(String, f64)> = vec![
        (wd("mark", "Mark"), 14.0),
        (wd("piece", "Piece"), 30.0),
        (wd("size", "Size"), 20.0),
        (wd("length", "Length (mm)"), 24.0),
        (wd("count", "Count"), 14.0),
        (wd("total", "Total (m)"), 18.0),
    ];
    let cells_of = |r: &Value| -> Vec<String> {
        let rkind = r.get("kind").and_then(Value::as_str).unwrap_or("");
        let kind_word = kinds.get(rkind).and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(rkind).to_string();
        let s = |v: Option<&Value>| v.map(|x| crate::js::string_of(Some(x))).unwrap_or_default();
        vec![
            s(r.get("mark")),
            kind_word,
            s(r.get("size")),
            num_to_string(round(fnum(r, "length") * 10.0) / 10.0),
            num_to_string(round(fnum(r, "count"))),
            s(r.get("total")),
        ]
    };
    let mut y = big_h - m - 20.0;
    let row = |items: &mut Vec<crate::display::Item>, y: &mut f64, cells: &[String], bold: bool| {
        let mut x = m + 3.0;
        for (i, c) in cells.iter().enumerate() {
            page_text(items, c.clone(), x, *y, 3.2, "left", 0.0, bold);
            x += cols.get(i).map_or(0.0, |c| c.1);
        }
        *y -= 4.4;
    };
    let head_cells: Vec<String> = cols.iter().map(|c| c.0.clone()).collect();
    row(&mut items, &mut y, &head_cells, true);
    let per_col = 8usize;
    for r in rows.iter().take(per_col) {
        let cells = cells_of(r);
        row(&mut items, &mut y, &cells, false);
    }
    if rows.len() > per_col {
        y = big_h - m - 20.0;
        let shift = 125.0;
        let x0 = m + 3.0 + shift;
        page_text(&mut items, head_cells.join("  "), x0, y, 3.2, "left", 0.0, true);
        y -= 4.4;
        for r in rows.iter().skip(per_col).take(per_col) {
            let cells = cells_of(r);
            let mut x = x0;
            for (i, c) in cells.iter().enumerate() {
                page_text(&mut items, c.clone(), x, y, 3.2, "left", 0.0, false);
                x += cols.get(i).map_or(0.0, |c| c.1);
            }
            y -= 4.4;
        }
    }
    items.push(crate::display::Item::Path {
        pts: vec![[m, m + 12.0], [big_w - m, m + 12.0]],
        w: 0.25,
        dash: None,
        closed: false,
        fill: false,
    });
    let n_pieces = panel.get("summary").and_then(|s| s.get("pieces")).map_or_else(|| num_to_string(0.0), |v| crate::js::string_of(Some(v)));
    let foot_parts = [
        project,
        format!("{} 1:{}", wd("scale", "Scale"), max(1.0, round(1.0 / k))),
        format!("{n_pieces} {}", wd("pieces", "pieces")),
        date,
    ];
    let foot = foot_parts.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<String>>().join("   ");
    page_text(&mut items, foot, m + 3.0, m + 6.0, 3.4, "left", 0.0, false);
    page_text(
        &mut items,
        wd("note", "Dressed sizes; check against the code tables and the engineer."),
        m + 3.0,
        m + 2.0,
        2.6,
        "left",
        0.0,
        false,
    );
    crate::display::List { w: big_w, h: big_h, items }
}

/// `panelsPdf(panels, o)`: one page for each panel (its title from `o.names[i]`), as a PDF; `now` is the moment the
/// JS's `new Date()` would stamp.
pub fn panels_pdf(panels: &[Value], o: Option<&Value>, now: crate::pdf::Utc) -> (Vec<u8>, usize) {
    let names: Vec<String> = o
        .and_then(|o| o.get("names"))
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|n| if truthy(Some(n)) { crate::js::string_of(Some(n)) } else { String::new() }).collect())
        .unwrap_or_default();
    let lists: Vec<crate::display::List> = panels
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut opts = o.and_then(Value::as_object).cloned().unwrap_or_default();
            opts.insert("title".into(), Value::from(names.get(i).cloned().unwrap_or_default()));
            panel_page(p, Some(&Value::Object(opts)))
        })
        .collect();
    let title = o
        .and_then(|o| o.get("title"))
        .filter(|t| truthy(Some(t)))
        .map(|t| crate::js::string_of(Some(t)))
        .unwrap_or_else(|| "Framing panels".to_string());
    crate::pdf::to_pdf(&lists, &title, true, now)
}

#[cfg(test)]
mod page_tests {
    use super::*;
    use serde_json::{Value, json};

    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }
    fn items_json(l: &crate::display::List) -> Value {
        Value::Array(l.items.iter().map(crate::display::Item::j).collect())
    }
    /// Each page's content stream of a PDF written by `to_pdf(compress = true)`, inflated back to text.
    fn inflate_streams(pdf: &[u8]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut i = 0usize;
        while let Some(pos) = (i..pdf.len()).find(|&k| pdf[k..].starts_with(b">>\nstream\n")) {
            let start = pos + 10;
            let Some(end) = (start..pdf.len()).find(|&k| pdf[k..].starts_with(b"\nendstream")) else { break };
            let raw = &pdf[start..end];
            let text = miniz_oxide::inflate::decompress_to_vec_zlib(raw).unwrap_or_else(|_| raw.to_vec());
            out.push(String::from_utf8_lossy(&text).to_string());
            i = end + 1;
        }
        out
    }

    #[test]
    fn framing_page_oracle() {
        // oracle: node on app/framing.js panelPage / panelsPdf with wall (timber, lgs + opening + words), floor and roof panels
        let o: Value = serde_json::from_str(include_str!("../tests/data/framing_page_oracle.json")).unwrap_or(Value::Null);
        let wall = wall_panel(Some(&json!({})));
        let lgs = wall_panel(Some(
            &json!({ "material": "lgs", "length": 4800, "height": 2700, "size": "C150-1.2", "spacing": 600, "openings": [{ "x": 800, "width": 1000, "height": 1200, "sill": 900 }] }),
        ));
        let floor = floor_panel(Some(&json!({})));
        let roof = roof_panel(Some(&json!({})));
        let p1 = panel_page(&wall, Some(&json!({ "project": "P", "date": "2026-01-02" })));
        assert_eq!(p1.items.len(), 43);
        assert_eq!(p1.w, 420.0);
        assert_eq!(p1.h, 297.0);
        assert_eq!(norm(&items_json(&p1)), norm(&o["pages"]["wall"]["items"]));
        assert!(
            p1.items.iter().any(
                |i| matches!(i, crate::display::Item::Text { s, h, .. } if s == "P   Scale 1:12   13 pieces   2026-01-02" && *h == 3.4)
            ),
            "title block"
        );
        let p2 = panel_page(
            &lgs,
            Some(
                &json!({ "title": "W-2", "project": "Job 7", "date": "2026-03-04", "words": { "sheet": "Panel sheet", "mark": "Mk", "kind": "Kind", "kinds": { "stud": "Stud", "plate": "Plate" }, "note": "Custom note" } }),
            ),
        );
        assert_eq!(norm(&items_json(&p2)), norm(&o["pages"]["wall2"]["items"]));
        let p3 = panel_page(&floor, Some(&json!({ "project": "F", "date": "2026-01-02" })));
        assert_eq!(norm(&items_json(&p3)), norm(&o["pages"]["floor"]["items"]));
        let p4 = panel_page(&roof, Some(&json!({ "project": "R", "date": "2026-01-02" })));
        assert_eq!(p4.items.len(), 30);
        assert_eq!(norm(&items_json(&p4)), norm(&o["pages"]["roof"]["items"]));
        // the page's content stream text, as pdf.js writes it (what panelsPdf compresses)
        let now = crate::pdf::Utc { year: 2026, month: 1, day: 2, hour: 3, minute: 4, second: 5 };
        let (b1, m1) = panels_pdf(
            &[wall.clone(), roof.clone()],
            Some(&json!({ "title": "Framing set", "names": ["Wall W1", "Roof R1"], "project": "P", "date": "2026-01-02" })),
            now,
        );
        assert_eq!(m1, 0);
        let head = String::from_utf8_lossy(&b1[..8.min(b1.len())]).to_string();
        assert_eq!(head, "%PDF-1.4");
        let texts = inflate_streams(&b1);
        assert_eq!(texts.len(), 2, "two pages");
        assert_eq!(texts.first().map(String::as_str), o["contents"][0].as_str());
        assert_eq!(texts.get(1).map(String::as_str), o["contents"][1].as_str());
        // the title (the PDF's Info) and the page count; the compressed bytes themselves depend on the deflater
        let raw = String::from_utf8_lossy(&b1).to_string();
        assert!(raw.contains("(Framing set)"), "pdf title");
        assert!(raw.contains("/Count 2"), "page count");
        let (b2, m2) = panels_pdf(&[wall.clone()], Some(&json!({ "names": ["Wall W1"] })), now);
        assert_eq!(m2, 0);
        assert_eq!(inflate_streams(&b2).first().map(String::as_str), o["contents"][2].as_str());
        assert!(String::from_utf8_lossy(&b2).contains("(Framing panels)"), "default title");
        // the uncompressed content of a page's list, straight from pdf.js's contentStream
        let (cs, miss) =
            crate::pdf::content_stream(&panel_page(&wall, Some(&json!({ "title": "Wall W1", "project": "P", "date": "2026-01-02" }))));
        assert_eq!(miss, 0);
        assert_eq!(cs, o["contents"][0].as_str().unwrap_or(""));
        let (cs2, _) =
            crate::pdf::content_stream(&panel_page(&roof, Some(&json!({ "title": "Roof R1", "project": "P", "date": "2026-01-02" }))));
        assert_eq!(cs2, o["contents"][1].as_str().unwrap_or(""));
    }
}
