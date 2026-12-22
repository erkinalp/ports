//! app/frame/plate-draw.js (0.8 SU.1056 step 2): plates' results as plain geometry for a 3D view — moment contours
//! (Mx/My/Mxy) and deflection triangles with corner colours and labels, deflected plate outlines, and the report
//! tables per plate element (slab/wall) from centre resultants and node displacements.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop
)]

use crate::plate_solve::{plate_centre, plate_node_results};
use serde_json::{Value, json};

pub const PLATE_MODES: [&str; 4] = ["plateMx", "plateMy", "plateMxy", "plateW"];

fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn qkey(ax: &Value) -> String {
    ax.pointer("/ez")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|v| {
            let x = v.as_f64().unwrap_or(0.0) * 1e6;
            format!("{}", js_round(x) as i64)
        })
        .collect::<Vec<_>>()
        .join(",")
}
fn fnum(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

/// `plateGeometry(sol, key, mode, RAMP)`: triangles, colours, lines and labels for one plate result mode.
pub fn plate_geometry(sol: &Value, key: &str, mode: &str, ramp: &dyn Fn(f64) -> [f64; 3]) -> Value {
    let unit = if mode == "plateW" { "mm" } else { "kNm/m" };
    let mut out = json!({
        "max": 0.0, "unit": unit, "tris": [], "triColors": [], "lines": [], "lineColors": [], "labels": []
    });
    let r = sol.get("results").and_then(|q| q.get(key));
    let pl = sol.pointer("/prep/shell/pl").and_then(Value::as_array).cloned().unwrap_or_default();
    if r.is_none() || pl.is_empty() || !PLATE_MODES.contains(&mode) {
        return out;
    }
    let r = r.unwrap_or(&Value::Null);
    let prep = sol.get("prep").cloned().unwrap_or(Value::Null);
    let p_arr = prep.get("P").and_then(Value::as_array).cloned().unwrap_or_default();
    let u_arr = r.get("u").and_then(Value::as_array).cloned().unwrap_or_default();
    let uf = |i: usize| u_arr.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    let disp = |nd: usize| (uf(6 * nd).powi(2) + uf(6 * nd + 1).powi(2) + uf(6 * nd + 2).powi(2)).sqrt();
    let node = if mode == "plateW" { Value::Null } else { plate_node_results(&prep, r) };
    let comp = match mode {
        "plateMx" => 3,
        "plateMy" => 4,
        "plateMxy" => 5,
        _ => 0,
    };
    let nodes_of = |k: usize| -> Vec<usize> {
        pl.get(k)
            .and_then(|pv| pv.get("nodes"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|x| x.as_u64().unwrap_or(0) as usize)
            .collect()
    };
    let corner = |k: usize, c: usize| -> f64 {
        let ns = nodes_of(k);
        let nd = ns.get(c).copied().unwrap_or(0);
        if mode == "plateW" {
            return disp(nd);
        }
        let key_ax = pl.get(k).and_then(|pv| pv.pointer("/el/ax")).map(qkey).unwrap_or_default();
        let Some(entries) = node.get(nd.to_string().as_str()).and_then(Value::as_array) else { return 0.0 };
        if let Some(e) = entries.iter().find(|q| q.get("axes").and_then(Value::as_str) == Some(key_ax.as_str())) {
            fnum(e.get("values").and_then(|v| v.get(comp))) / 1e3
        } else {
            0.0
        }
    };
    let vals: Vec<[f64; 4]> = (0..pl.len()).map(|k| [corner(k, 0), corner(k, 1), corner(k, 2), corner(k, 3)]).collect();
    let mut max = 0.0f64;
    for v in &vals {
        for x in v.iter() {
            max = max.max(x.abs());
        }
    }
    let point = |nd: usize| -> [f64; 3] {
        p_arr.get(nd).and_then(Value::as_array).map(|a| [fnum(a.first()), fnum(a.get(1)), fnum(a.get(2))]).unwrap_or([0.0; 3])
    };
    let col = |v: f64| -> [f64; 3] { ramp(if max > 0.0 { v.abs() / max } else { 0.0 }) };
    let mut tris: Vec<f64> = Vec::new();
    let mut tri_colors: Vec<f64> = Vec::new();
    let mut lines: Vec<f64> = Vec::new();
    let mut line_colors: Vec<f64> = Vec::new();
    for k in 0..pl.len() {
        let ns = nodes_of(k);
        let mut q = [[0.0f64; 3]; 4];
        for c in 0..4 {
            q[c] = point(ns.get(c).copied().unwrap_or(0));
        }
        for tri in [[0usize, 1, 2], [0, 2, 3]] {
            for c in tri {
                tris.extend_from_slice(&q[c]);
                tri_colors.extend_from_slice(&col(vals[k][c]));
            }
        }
        for c in 0..4 {
            let n1 = (c + 1) % 4;
            lines.extend_from_slice(&q[c]);
            lines.extend_from_slice(&q[n1]);
            line_colors.extend_from_slice(&[0.25, 0.25, 0.25, 0.25, 0.25, 0.25]);
        }
    }
    // groups: same normal direction and same source element reference
    let model_plates = prep.get("model").and_then(|m| m.get("plates")).and_then(Value::as_array).cloned().unwrap_or_default();
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (k, pv) in pl.iter().enumerate() {
        let ez = pv
            .pointer("/el/ax/ez")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|v| format!("{}", js_round(fnum(Some(v)) * 1e3) as i64))
            .collect::<Vec<_>>()
            .join(",");
        let from_ref = model_plates.get(k).and_then(|m| m.pointer("/from/ref")).and_then(Value::as_str).map(ToString::to_string);
        let idbase = model_plates
            .get(k)
            .and_then(|m| m.get("id"))
            .and_then(Value::as_str)
            .map(|s| s.split(".p").next().unwrap_or(s).to_string())
            .unwrap_or_default();
        let g = format!("{ez}|{}", from_ref.unwrap_or(idbase));
        if let Some(entry) = groups.iter_mut().find(|(name, _)| *name == g) {
            entry.1.push(k);
        } else {
            groups.push((g, vec![k]));
        }
    }
    let mut labels: Vec<Value> = Vec::new();
    for (_, list) in &groups {
        let mut hi: Option<(f64, usize, usize)> = None;
        let mut lo: Option<(f64, usize, usize)> = None;
        for &k in list {
            for c in 0..4 {
                let v = vals[k][c];
                if hi.is_none() || v > hi.unwrap_or((0.0, 0, 0)).0 {
                    hi = Some((v, k, c));
                }
                if lo.is_none() || v < lo.unwrap_or((0.0, 0, 0)).0 {
                    lo = Some((v, k, c));
                }
            }
        }
        let cands: Vec<Option<(f64, usize, usize)>> = if mode == "plateW" { vec![hi] } else { vec![hi, lo] };
        for b in cands.into_iter().flatten() {
            let (v, k, c) = b;
            if v.abs() >= 0.05 * max && max > 0.0 {
                let nd = nodes_of(k).get(c).copied().unwrap_or(0);
                let pv = point(nd);
                let txt = if v.abs() >= 100.0 { format!("{v:.0}") } else { format!("{v:.2}") };
                let text = if mode == "plateW" { format!("{txt} mm") } else { txt };
                labels.push(json!({ "p": pv, "value": v, "unit": unit, "text": text }));
            }
        }
    }
    out["max"] = json!(max);
    out["tris"] = json!(tris);
    out["triColors"] = json!(tri_colors);
    out["lines"] = json!(lines);
    out["lineColors"] = json!(line_colors);
    out["labels"] = json!(labels);
    out
}

/// `plateEdgesDeflected(sol, key, scale, colour)`: plate outlines moved by the displacements × scale.
pub fn plate_edges_deflected(sol: &Value, key: &str, scale: f64, colour: [f64; 3]) -> Value {
    let mut out = json!({ "lines": [], "lineColors": [] });
    let r = sol.get("results").and_then(|q| q.get(key));
    let pl = sol.pointer("/prep/shell/pl").and_then(Value::as_array).cloned().unwrap_or_default();
    let Some(r) = r.filter(|_| !pl.is_empty()) else { return out };
    let prep = sol.get("prep").cloned().unwrap_or(Value::Null);
    let p_arr = prep.get("P").and_then(Value::as_array).cloned().unwrap_or_default();
    let u_arr = r.get("u").and_then(Value::as_array).cloned().unwrap_or_default();
    let uf = |i: usize| u_arr.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    let at = |nd: usize| -> [f64; 3] {
        let base = p_arr.get(nd).and_then(Value::as_array).map(|a| [fnum(a.first()), fnum(a.get(1)), fnum(a.get(2))]).unwrap_or([0.0; 3]);
        [base[0] + scale * uf(6 * nd), base[1] + scale * uf(6 * nd + 1), base[2] + scale * uf(6 * nd + 2)]
    };
    let mut lines: Vec<f64> = Vec::new();
    let mut line_colors: Vec<f64> = Vec::new();
    for pv in &pl {
        let ns: Vec<usize> =
            pv.get("nodes").and_then(Value::as_array).into_iter().flatten().map(|x| x.as_u64().unwrap_or(0) as usize).collect();
        for c in 0..4 {
            let a = at(ns.get(c).copied().unwrap_or(0));
            let b = at(ns.get((c + 1) % 4).copied().unwrap_or(0));
            lines.extend_from_slice(&a);
            lines.extend_from_slice(&b);
            line_colors.extend_from_slice(&colour);
            line_colors.extend_from_slice(&colour);
        }
    }
    out["lines"] = json!(lines);
    out["lineColors"] = json!(line_colors);
    out
}

/// `plateTables(model, sol, key, t)`: one row per element (slab/wall) with its largest deflection and resultants.
pub fn plate_tables(model: &Value, sol: &Value, key: &str, t: &dyn Fn(&str) -> String) -> Value {
    let r = sol.get("results").and_then(|q| q.get(key));
    let pl = sol.pointer("/prep/shell/pl").and_then(Value::as_array).cloned().unwrap_or_default();
    let Some(r) = r.filter(|_| !pl.is_empty()) else { return json!([]) };
    let prep = sol.get("prep").cloned().unwrap_or(Value::Null);
    let u_arr = r.get("u").and_then(Value::as_array).cloned().unwrap_or_default();
    let uf = |i: usize| u_arr.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    let plates = model.get("plates").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (k, p) in plates.iter().enumerate() {
        let from_ref = p.pointer("/from/ref").and_then(Value::as_str).map(ToString::to_string);
        let idbase = p.get("id").and_then(Value::as_str).map(|s| s.split(".p").next().unwrap_or(s).to_string()).unwrap_or_default();
        let g = from_ref.unwrap_or(idbase);
        if let Some(entry) = groups.iter_mut().find(|(name, _)| *name == g) {
            entry.1.push(k);
        } else {
            groups.push((g, vec![k]));
        }
    }
    let knm = |v: f64| format!("{:.2}", v / 1e3);
    let mut rows: Vec<Value> = Vec::new();
    for (g, list) in &groups {
        let mut w = 0.0f64;
        let mut mx = [0.0f64, 0.0f64];
        let mut my = [0.0f64, 0.0f64];
        let mut mxy = 0.0f64;
        let mut q = 0.0f64;
        for &k in list {
            let c = plate_centre(&prep, r, k);
            mx = [mx[0].max(c[3]), mx[1].min(c[3])];
            my = [my[0].max(c[4]), my[1].min(c[4])];
            mxy = mxy.max(c[5].abs());
            q = q.max((c[6] * c[6] + c[7] * c[7]).sqrt());
            if let Some(ns) = pl.get(k).and_then(|pv| pv.get("nodes")).and_then(Value::as_array) {
                for nd in ns {
                    let n = nd.as_u64().unwrap_or(0) as usize;
                    w = w.max((uf(6 * n).powi(2) + uf(6 * n + 1).powi(2) + uf(6 * n + 2).powi(2)).sqrt());
                }
            }
        }
        let tval = plates.get(list[0]).map(|p| fnum(p.get("t"))).unwrap_or(0.0);
        rows.push(json!([
            g,
            list.len().to_string(),
            format!("{tval:.0}"),
            format!("{w:.2}"),
            knm(mx[0]),
            knm(mx[1]),
            knm(my[0]),
            knm(my[1]),
            knm(mxy),
            knm(q)
        ]));
    }
    json!([
        {
            "title": t("frame.pl.title"),
            "head": [t("frame.pl.element"), t("frame.pl.n"), "t (mm)", "w (mm)", "Mx+ (kN·m/m)", "Mx− (kN·m/m)",
                     "My+ (kN·m/m)", "My− (kN·m/m)", "|Mxy| (kN·m/m)", "Q (kN/m)"],
            "numeric": [1, 2, 3, 4, 5, 6, 7, 8, 9], "rows": rows
        },
        {
            "title": t("frame.pl.about"),
            "head": [t("frame.rep.item"), t("frame.rep.value")],
            "numeric": [],
            "rows": [[t("frame.pl.method"), t("frame.pl.method-text")], [t("frame.pl.limits"), t("frame.pl.limits-text")]]
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_solve::solve_frame;
    use serde_json::json;

    fn rel(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t * b.abs().max(1.0), "{a} vs {b}");
    }

    #[test]
    fn plate_draw_oracle() {
        // oracle: node on app/frame/plate-draw.js + solveFrame
        let fixed = json!([true, true, true, true, true, true]);
        let model = json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [
                { "id": "a", "x": 0, "y": 0, "z": 0 }, { "id": "b", "x": 2000, "y": 0, "z": 0 },
                { "id": "c", "x": 2000, "y": 2000, "z": 0 }, { "id": "d", "x": 0, "y": 2000, "z": 0 }
            ],
            "materials": [{ "id": "co", "name": "co", "E": 30000, "G": 12500, "rho": 2400 }],
            "sections": [], "members": [],
            "supports": [{ "node": "a", "fix": fixed }, { "node": "b", "fix": fixed }],
            "plates": [{ "id": "p1", "nodes": ["a", "b", "c", "d"], "t": 150, "material": "co" }],
            "cases": [{ "id": "c1", "name": "Load", "kind": "live", "selfWeight": 0, "loads": [{ "type": "area", "plate": "p1", "dir": "Z", "p": -0.01 }] }],
            "combos": []
        });
        let sol = solve_frame(&model, None, None);
        assert_eq!(sol["ok"], json!(true));
        let ramp = |u: f64| -> [f64; 3] { [u, 1.0 - u, 0.5] };
        let gx = plate_geometry(&sol, "case:c1", "plateMx", &ramp);
        rel(gx["max"].as_f64().unwrap_or(0.0), 2.056074766355087, 1e-9);
        assert_eq!(gx["unit"], json!("kNm/m"));
        assert_eq!(gx["tris"].as_array().map_or(0, Vec::len), 18);
        for (i, want) in
            [0.0, 0.0, 0.0, 2000.0, 0.0, 0.0, 2000.0, 2000.0, 0.0, 0.0, 0.0, 0.0, 2000.0, 2000.0, 0.0, 0.0, 2000.0, 0.0].iter().enumerate()
        {
            assert_eq!(gx["tris"][i].as_f64().unwrap_or(0.0), *want);
        }
        let tc = gx["triColors"].as_array().cloned().unwrap_or_default();
        for (i, want) in [1.0, 0.0, 0.5, 0.9999999999999792, 0.0, 0.5, 0.36363636363635937, 0.6363636363636407, 0.5].iter().enumerate() {
            rel(tc[i].as_f64().unwrap_or(0.0), *want, 1e-9);
        }
        assert_eq!(gx["lines"].as_array().map_or(0, Vec::len), 24);
        assert_eq!(gx["lineColors"][0], json!(0.25));
        let labels = gx["labels"].as_array().cloned().unwrap_or_default();
        assert_eq!(labels.len(), 2);
        assert_eq!(labels[0]["p"], json!([2000.0, 2000.0, 0.0]));
        rel(labels[0]["value"].as_f64().unwrap_or(0.0), 0.747663551401841, 1e-9);
        assert_eq!(labels[0]["text"], json!("0.75"));
        assert_eq!(labels[1]["text"], json!("-2.06"));
        rel(labels[1]["value"].as_f64().unwrap_or(0.0), -2.056074766355087, 1e-9);
        let gy = plate_geometry(&sol, "case:c1", "plateMy", &ramp);
        rel(gy["max"].as_f64().unwrap_or(0.0), 10.280373831775416, 1e-9);
        assert_eq!(gy["labels"][0]["p"], json!([2000.0, 2000.0, 0.0]));
        assert_eq!(gy["labels"][0]["text"], json!("-9.72"));
        assert_eq!(gy["labels"][1]["text"], json!("-10.28"));
        let gxy = plate_geometry(&sol, "case:c1", "plateMxy", &ramp);
        rel(gxy["max"].as_f64().unwrap_or(0.0), 0.5607476635515087, 1e-9);
        assert_eq!(gxy["labels"][0]["text"], json!("0.56"));
        assert_eq!(gxy["labels"][1]["text"], json!("-0.56"));
        let gw = plate_geometry(&sol, "case:c1", "plateW", &ramp);
        rel(gw["max"].as_f64().unwrap_or(0.0), 2.3521561786084533, 1e-9);
        assert_eq!(gw["unit"], json!("mm"));
        assert_eq!(gw["labels"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(gw["labels"][0]["p"], json!([0.0, 2000.0, 0.0]));
        assert_eq!(gw["labels"][0]["text"], json!("2.35 mm"));
        // deflected edges
        let ed = plate_edges_deflected(&sol, "case:c1", 10.0, [0.1, 0.2, 0.3]);
        let el = ed["lines"].as_array().cloned().unwrap_or_default();
        assert_eq!(el.len(), 24);
        rel(el[11].as_f64().unwrap_or(0.0), -23.521561786084032, 1e-9);
        rel(el[14].as_f64().unwrap_or(0.0), -23.521561786084032, 1e-9);
        rel(el[17].as_f64().unwrap_or(0.0), -23.521561786084533, 1e-9);
        assert_eq!(ed["lineColors"][0], json!(0.1));
        assert_eq!(ed["lineColors"][1], json!(0.2));
        assert_eq!(ed["lineColors"][2], json!(0.3));
        // tables
        let tt = plate_tables(&model, &sol, "case:c1", &|k| k.to_string());
        assert_eq!(tt[0]["title"], json!("frame.pl.title"));
        assert_eq!(tt[0]["head"][2], json!("t (mm)"));
        assert_eq!(tt[0]["numeric"], json!([1, 2, 3, 4, 5, 6, 7, 8, 9]));
        assert_eq!(tt[0]["rows"][0], json!(["p1", "1", "150", "2.35", "0.00", "-0.65", "0.00", "-10.00", "0.00", "0.01"]));
        assert_eq!(tt[1]["title"], json!("frame.pl.about"));
        assert_eq!(tt[1]["rows"][0], json!(["frame.pl.method", "frame.pl.method-text"]));
        // missing results give the empty shapes
        let empty = plate_geometry(&sol, "nope", "plateW", &ramp);
        assert_eq!(empty["max"], json!(0.0));
        assert_eq!(empty["tris"].as_array().map_or(0, Vec::len), 0);
        let ee = plate_edges_deflected(&sol, "nope", 1.0, [0.1, 0.2, 0.3]);
        assert_eq!(ee["lines"].as_array().map_or(0, Vec::len), 0);
        assert_eq!(plate_tables(&model, &sol, "nope", &|k| k.to_string()), json!([]));
    }
}
