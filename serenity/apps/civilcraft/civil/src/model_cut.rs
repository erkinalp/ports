//! model-cut.js — what a section line cuts through beyond the two ground lines (0.12, suggestion #2116). The pure
//! helpers here: template bands across a stretch of a surface, their section layer lines, line crossings, the words of an
//! element at the cut, and the CSV of a model cut. `modelCut` itself (the elements the project's objects add to a free
//! section) and the SVG await their modules; see docs/gaps.md.

use crate::geo::{P2, P3};
use crate::i18n::t;
use crate::js::{J, hypot, num_to_string, round};
use crate::sections::{OZ, Run, clip_runs};
use serde_json::{Value, json};

pub const BAND_COLORS: [&str; 6] = ["#7a5a2e", "#9a9a9a", "#c2a35c", "#5a5a5a", "#a0704a", "#7f8c6b"];

/// `templateBands(runs, spans, layers)` → `[{ k, name, material, kind, top, bottom, t, polys: [[{ o, z }]] }]`.
pub fn template_bands(runs: &[Vec<OZ>], spans: &[[f64; 2]], layers: &[Value]) -> Vec<Value> {
    let kept: Vec<Run> = runs.iter().filter(|r| r.len() >= 2).cloned().collect();
    let parts: Vec<Run> = clip_runs(&kept, spans);
    layers
        .iter()
        .map(|l| {
            let top = l.get("top").and_then(Value::as_f64).unwrap_or(0.0);
            let bottom = l.get("bottom").and_then(Value::as_f64).unwrap_or(0.0);
            let polys: Vec<Value> = parts
                .iter()
                .filter(|r| r.len() >= 2)
                .map(|r| {
                    let mut poly: Vec<Value> = r.iter().map(|p| json!({ "o": p.o, "z": p.z + top })).collect();
                    poly.extend(r.iter().rev().map(|p| json!({ "o": p.o, "z": p.z + bottom })));
                    Value::Array(poly)
                })
                .collect();
            json!({
                "k": l.get("k").cloned().unwrap_or(Value::Null),
                "name": l.get("name").cloned().unwrap_or(Value::Null),
                "material": l.get("material").cloned().unwrap_or(Value::Null),
                "kind": l.get("kind").cloned().unwrap_or(Value::Null),
                "top": l.get("top").cloned().unwrap_or(Value::Null),
                "bottom": l.get("bottom").cloned().unwrap_or(Value::Null),
                "t": l.get("t").cloned().unwrap_or(Value::Null),
                "polys": polys,
            })
        })
        .collect()
}

/// `bandSegments(bands, tag)` → the bands as section layer lines (top, bottom and ends of every piece).
pub fn band_segments(bands: &[Value], tag: &str) -> Vec<Value> {
    let code = if tag.is_empty() { "TT".to_string() } else { format!("TT:{tag}") };
    let mut out: Vec<Value> = Vec::new();
    for b in bands {
        for poly in crate::js::arr(b.get("polys")) {
            let pts = crate::js::arr(Some(poly));
            let n = pts.len();
            for (i, q) in pts.iter().enumerate() {
                let r = pts.get((i + 1) % n.max(1)).unwrap_or(&Value::Null);
                out.push(json!({
                    "side": "", "code": code, "k": b.get("k").cloned().unwrap_or(Value::Null),
                    "name": b.get("name").cloned().unwrap_or(Value::Null), "tt": true,
                    "a": { "o": q.get("o").cloned().unwrap_or(Value::Null), "z": q.get("z").cloned().unwrap_or(Value::Null) },
                    "b": { "o": r.get("o").cloned().unwrap_or(Value::Null), "z": r.get("z").cloned().unwrap_or(Value::Null) },
                }));
            }
        }
    }
    out
}

/// `lineCrossings(line, pts, closed)`: where the section line crosses a polyline (`i` = its segment, `u` = how far
/// along that segment), sorted by distance `o` along the section line.
pub fn line_crossings(line: &[P2], pts: &[P2], closed: bool) -> Vec<Value> {
    let mut p: Vec<P2> = pts.to_vec();
    if closed
        && pts.len() > 2
        && let Some(first) = pts.first().copied()
    {
        p.push(first);
    }
    let mut out: Vec<(f64, Value)> = Vec::new();
    let mut acc = 0.0;
    for k in 1..line.len() {
        let (Some(a), Some(b)) = (line.get(k - 1).copied(), line.get(k).copied()) else { continue };
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let l = hypot(dx, dy);
        if !(l > 0.0) {
            continue;
        }
        for i in 1..p.len() {
            let (Some(c), Some(d)) = (p.get(i - 1).copied(), p.get(i).copied()) else { continue };
            let ex = d.x - c.x;
            let ey = d.y - c.y;
            let den = dx * ey - dy * ex;
            if den.abs() < 1e-14 {
                continue;
            }
            let s = ((c.x - a.x) * ey - (c.y - a.y) * ex) / den;
            let u = ((c.x - a.x) * dy - (c.y - a.y) * dx) / den;
            if s < -1e-12 || s > 1.0 + 1e-12 || u < 0.0 || u >= 1.0 {
                continue;
            }
            let o = acc + l * s.clamp(0.0, 1.0);
            let v = json!({ "o": o, "i": i - 1, "u": u, "x": c.x + ex * u, "y": c.y + ey * u });
            out.push((o, v));
        }
        acc += l;
    }
    out.sort_by(|m, n| m.0.partial_cmp(&n.0).unwrap_or(std::cmp::Ordering::Equal));
    out.into_iter().map(|(_, v)| v).collect()
}

fn f2(v: f64) -> String {
    if v.is_finite() { num_to_string(round(v * 100.0) / 100.0) } else { String::new() }
}
fn num_or(e: &Value, k: &str) -> Option<f64> {
    e.get(k).and_then(Value::as_f64).filter(|v| v.is_finite())
}

/// The few words that say what an element is at the cut (the table and the CSV).
pub fn element_detail(e: &Value, units: &str) -> String {
    let du = if units == "m" { "mm" } else { "in" };
    match e.get("kind").and_then(Value::as_str).unwrap_or("") {
        "pipe" => match num_or(e, "z") {
            None => t("mc.d.pipe.noinv", &[("size", num_or(e, "size").unwrap_or(0.0).into()), ("du", du.into())]),
            Some(_) => t(
                "mc.d.pipe",
                &[
                    ("size", num_or(e, "size").unwrap_or(0.0).into()),
                    ("du", du.into()),
                    ("crown", f2(num_or(e, "crown").unwrap_or(0.0)).into()),
                ],
            ),
        },
        "structure" => match (num_or(e, "z0"), num_or(e, "z")) {
            (Some(z0), Some(z)) => t("mc.d.structure", &[("sump", f2(z0).into()), ("depth", f2(z - z0).into()), ("unit", units.into())]),
            _ => String::new(),
        },
        "alignment" => match num_or(e, "sta") {
            Some(sta) => t("mc.d.alignment", &[("sta", f2(sta).into())]),
            None => String::new(),
        },
        "mass" => t(
            "mc.d.mass",
            &[
                ("len", f2(num_or(e, "o1").unwrap_or(0.0) - num_or(e, "o").unwrap_or(0.0)).into()),
                ("floors", num_or(e, "floors").unwrap_or(0.0).into()),
                ("unit", units.into()),
            ],
        ),
        _ => String::new(),
    }
}

fn csv_cell(v: &Value) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        _ => crate::js::to_js_string(v),
    };
    let leading = s.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let number_like = {
        let n = s.trim_start_matches(['-', '+']);
        let mut parts = n.split(['.', 'e', 'E']);
        let a = parts.next().unwrap_or("");
        let b = parts.next().unwrap_or("");
        !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && (b.is_empty() || b.chars().all(|c| c.is_ascii_digit()))
    };
    let q = if leading && !number_like { format!("'{s}") } else { s };
    if q.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", q.replace('"', "\"\"")) } else { q }
}

/// `modelCutCsv(sec, { units })`: the free section's table, then the layers and the elements (CRLF).
pub fn model_cut_csv(sec: &Value, units: &str) -> String {
    let mut rows: Vec<Vec<Value>> = Vec::new();
    if let Some(bands) = sec.get("bands").and_then(Value::as_array).filter(|b| !b.is_empty()) {
        rows.push(Vec::new());
        rows.push(vec![Value::String(t("mc.csv.layers", &[]))]);
        rows.push(vec![
            Value::String(t("mc.csv.template", &[])),
            Value::String(t("mc.csv.layer", &[])),
            Value::String(t("mc.csv.from", &[("unit", units.into())])),
            Value::String(t("mc.csv.to", &[("unit", units.into())])),
            Value::String(t("mc.csv.thick", &[("unit", units.into())])),
        ]);
        for tm in bands {
            for b in crate::js::arr(tm.get("bands")) {
                let name = tm.get("name").cloned().unwrap_or(Value::Null);
                let bname = b.get("name").cloned().or_else(|| b.get("kind").cloned()).unwrap_or(Value::Null);
                let thick = b.get("t").cloned().unwrap_or(Value::Null);
                for poly in crate::js::arr(b.get("polys")) {
                    let os: Vec<f64> = crate::js::arr(Some(poly)).iter().filter_map(|p| p.get("o").and_then(Value::as_f64)).collect();
                    if let (Some(lo), Some(hi)) = (os.iter().copied().reduce(f64::min), os.iter().copied().reduce(f64::max)) {
                        rows.push(vec![name.clone(), bname.clone(), Value::String(f2(lo)), Value::String(f2(hi)), thick.clone()]);
                    }
                }
            }
        }
    }
    if let Some(elements) = sec.get("elements").and_then(Value::as_array).filter(|e| !e.is_empty()) {
        rows.push(Vec::new());
        rows.push(vec![Value::String(t("mc.csv.elements", &[]))]);
        rows.push(vec![
            Value::String("#".into()),
            Value::String(t("mc.csv.kind", &[])),
            Value::String(t("mc.csv.name", &[])),
            Value::String(t("sx.su914.csv.dist", &[("unit", units.into())])),
            Value::String(t("mc.csv.elev", &[])),
            Value::String(t("mc.csv.detail", &[])),
        ]);
        for e in elements {
            let kind = e.get("kind").and_then(Value::as_str).unwrap_or("");
            rows.push(vec![
                e.get("n").cloned().unwrap_or(Value::Null),
                Value::String(t(&format!("mc.kind.{kind}"), &[])),
                e.get("name").cloned().unwrap_or(Value::Null),
                Value::String(f2(num_or(e, "o").unwrap_or(f64::NAN))),
                Value::String(f2(num_or(e, "z").unwrap_or(f64::NAN))),
                Value::String(element_detail(e, units)),
            ]);
        }
    }
    let mut out = crate::platform::free_section_csv(sec, units);
    for r in &rows {
        out.push_str(&r.iter().map(csv_cell).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

#[allow(dead_code)]
fn _unused(p: P3) -> bool {
    p.x.is_finite() && p.j().is_null()
}
