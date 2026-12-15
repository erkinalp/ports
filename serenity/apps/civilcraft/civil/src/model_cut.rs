//! model-cut.js — what a section line cuts through beyond the two ground lines (0.12, suggestion #2116). The pure
//! helpers here: template bands across a stretch of a surface, their section layer lines, line crossings, the words of an
//! element at the cut, and the CSV of a model cut. `modelCut` itself (the elements the project's objects add to a free
//! section) and the SVG await their modules; see docs/gaps.md.

use crate::geo::{P2, P3};
use crate::i18n::t;
use crate::js::{J, hypot, num_to_string, round};
use crate::project::Project;
use crate::sections::{self, OZ, Run, clip_runs};
use serde_json::{Map, Value, json};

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

fn pt_xy(p: &Value) -> Option<P2> {
    Some(P2 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()? })
}
fn z_on(runs: &Value, o: f64) -> Option<f64> {
    for r in crate::js::arr(Some(runs)) {
        let pts = crate::js::arr(Some(r));
        let first_o = pts.first().and_then(|p| p.get("o").and_then(Value::as_f64)).unwrap_or(f64::NAN);
        let last_o = pts.last().and_then(|p| p.get("o").and_then(Value::as_f64)).unwrap_or(f64::NAN);
        if pts.is_empty() || o < first_o - 1e-9 || o > last_o + 1e-9 {
            continue;
        }
        for i in 1..pts.len() {
            let p = pts.get(i - 1).unwrap_or(&Value::Null);
            let q = pts.get(i).unwrap_or(&Value::Null);
            let po = p.get("o").and_then(Value::as_f64).unwrap_or(0.0);
            let qo = q.get("o").and_then(Value::as_f64).unwrap_or(0.0);
            let pz = p.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let qz = q.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
            if o <= qo + 1e-9 {
                let w = qo - po;
                return Some(if w > 0.0 { pz + (qz - pz) * (o - po) / w } else { qz });
            }
        }
        return pts.first().and_then(|p| p.get("z").and_then(Value::as_f64));
    }
    None
}

/// `sectionBands(project, sec, eg, fg)`: every terrain template across one cross section.
pub fn section_bands(project: &mut Project, sec: &Value) -> Vec<Value> {
    let rows = project.terrain_results();
    if rows.is_empty() {
        return Vec::new();
    }
    let Some(a) = sec.get("a").and_then(pt_xy) else { return Vec::new() };
    let Some(b) = sec.get("b").and_then(pt_xy) else { return Vec::new() };
    let left = sec.get("left").and_then(Value::as_f64).unwrap_or(0.0);
    let right = sec.get("right").and_then(Value::as_f64).unwrap_or(0.0);
    let eg = project.eg();
    let g = project.graded();
    let fg = g.surface.as_deref();
    let mut terrains: std::collections::HashMap<String, crate::terrains::TerrainBuild> = std::collections::HashMap::new();
    let tns: Vec<Value> = crate::js::arr(project.state.get("terrains")).to_vec();
    for tn in &tns {
        if let Some(id) = tn.get("id").and_then(Value::as_str)
            && rows.iter().any(|x| x.get("terrain").and_then(Value::as_str) == Some(id))
        {
            terrains.insert(id.to_string(), project.terrain_built(tn));
        }
    }
    let mut out = Vec::new();
    let line = sections::Line {
        sta: 0.0,
        a,
        b,
        c: P2 { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 },
        dir: (b.y - a.y).atan2(b.x - a.x),
        left,
        right,
    };
    for r in &rows {
        if r.get("q").and_then(|q| q.get("ok")).and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let surf: Option<&crate::tin::Surface> = if let Some(tid) = r.get("terrain").and_then(Value::as_str) {
            terrains.get(tid).and_then(|b| b.surface.as_ref())
        } else if r.get("surface").and_then(Value::as_str) == Some("fg") {
            fg.or(eg.surface.as_ref())
        } else {
            eg.surface.as_ref()
        };
        let Some(surf) = surf else { continue };
        let runs = sections::surface_section(Some(surf), a, b, -left, right);
        let shape = project.tt_region(r);
        let spans: Vec<[f64; 2]> = match shape {
            None => continue,
            Some(None) => vec![[-left, right]],
            Some(Some(region)) => crate::terrain_regions::region_spans(Some(&region), vec![[-left, right]], &|polys: &[Value]| {
                let regs: Vec<Vec<P3>> = polys
                    .iter()
                    .map(|poly| {
                        crate::js::arr(Some(poly))
                            .iter()
                            .filter_map(|p| Some(P3 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()?, z: 0.0 }))
                            .collect()
                    })
                    .collect();
                sections::region_spans(&line, &regs)
            }),
        };
        let bands = template_bands(&runs, &spans, crate::js::arr(r.get("q").and_then(|q| q.get("layers"))));
        if bands.iter().any(|b| crate::js::arr(b.get("polys")).iter().any(|p| !crate::js::arr(Some(p)).is_empty())) {
            let mut o = Map::new();
            o.insert("id".into(), r.get("id").cloned().unwrap_or(Value::Null));
            o.insert("name".into(), r.get("name").cloned().unwrap_or(Value::Null));
            o.insert("surface".into(), r.get("surface").cloned().unwrap_or(json!("eg")));
            o.insert("bands".into(), Value::Array(bands));
            let _ = project.tt_strips(r);
            o.insert("strips".into(), Value::Bool(project.tt_strips(r)));
            out.push(Value::Object(o));
        }
    }
    out
}

/// `modelCut(project, line)`: a free section, the terrain template layers across it and every model element it cuts.
pub fn model_cut(project: &mut Project, line: &[P2]) -> Value {
    let units = project.units().to_string();
    let eg = project.eg();
    let g = project.graded();
    let fg = g.surface.clone();
    let regions: Option<Vec<Vec<P2>>> =
        if fg.is_some() { Some(g.all_regions().iter().map(|r| r.iter().map(|p| P2 { x: p.x, y: p.y }).collect()).collect()) } else { None };
    let Some(eg_s) = eg.surface.as_ref() else {
        return json!({ "length": crate::terrain_section::line_length(line), "ground": [], "design": [], "cut": 0.0, "fill": 0.0, "parts": [], "marks": [], "bands": [], "elements": [] });
    };
    let sec = crate::platform::free_section(eg_s, fg.as_deref(), line, regions.as_deref());
    let length = sec.get("length").and_then(Value::as_f64).unwrap_or(0.0);
    let top = |o: f64| -> Option<f64> {
        z_on(sec.get("design").unwrap_or(&Value::Null), o).or_else(|| z_on(sec.get("ground").unwrap_or(&Value::Null), o))
    };
    let mut bands: Vec<Value> = Vec::new();
    let rows = project.terrain_results();
    let mut fg_runs: Option<Vec<Vec<OZ>>> = None;
    let mut own_surfs: std::collections::HashMap<String, crate::tin::Surface> = std::collections::HashMap::new();
    let tns: Vec<Value> = crate::js::arr(project.state.get("terrains")).to_vec();
    for tn in &tns {
        if let Some(id) = tn.get("id").and_then(Value::as_str)
            && rows.iter().any(|x| x.get("terrain").and_then(Value::as_str) == Some(id))
            && let Some(s) = project.terrain_built(tn).surface
        {
            own_surfs.insert(id.to_string(), s);
        }
    }
    for r in &rows {
        if r.get("q").and_then(|q| q.get("ok")).and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let shape = project.tt_region(r);
        let Some(shape) = shape else { continue };
        let use_fg = r.get("surface").and_then(Value::as_str) == Some("fg") && fg.is_some() && r.get("terrain").is_none();
        let runs: Vec<Vec<OZ>> = if let Some(tid) = r.get("terrain").and_then(Value::as_str) {
            match own_surfs.get(tid) {
                Some(s) => crate::terrain_section::cut_section(s, line, 0.0)
                    .runs
                    .iter()
                    .map(|run| run.iter().map(|p| OZ { o: p.o, z: p.z }).collect())
                    .collect(),
                None => Vec::new(),
            }
        } else if use_fg {
            if fg_runs.is_none()
                && let Some(fs) = fg.as_deref()
            {
                fg_runs = Some(
                    crate::terrain_section::cut_section(fs, line, 0.0)
                        .runs
                        .iter()
                        .map(|run| run.iter().map(|p| OZ { o: p.o, z: p.z }).collect())
                        .collect(),
                );
            }
            fg_runs.clone().unwrap_or_default()
        } else {
            crate::js::arr(sec.get("ground"))
                .iter()
                .map(|run| {
                    crate::js::arr(Some(run))
                        .iter()
                        .map(|p| OZ {
                            o: p.get("o").and_then(Value::as_f64).unwrap_or(0.0),
                            z: p.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN),
                        })
                        .collect()
                })
                .collect()
        };
        let spans: Vec<[f64; 2]> = match shape {
            None => vec![[0.0, length]],
            Some(region) => crate::terrain_regions::region_spans(Some(&region), vec![[0.0, length]], &|polys: &[Value]| {
                let regs: Vec<Vec<P2>> = polys.iter().map(|poly| crate::js::arr(Some(poly)).iter().filter_map(pt_xy).collect()).collect();
                crate::platform::polyline_spans(line, &regs)
            }),
        };
        let b = template_bands(&runs, &spans, crate::js::arr(r.get("q").and_then(|q| q.get("layers"))));
        if b.iter().any(|x| crate::js::arr(x.get("polys")).iter().any(|p| !crate::js::arr(Some(p)).is_empty())) {
            let mut o = Map::new();
            o.insert("id".into(), r.get("id").cloned().unwrap_or(Value::Null));
            o.insert("name".into(), r.get("name").cloned().unwrap_or(Value::Null));
            o.insert("surface".into(), Value::String(if use_fg { "fg" } else { "eg" }.into()));
            o.insert("bands".into(), Value::Array(b));
            bands.push(Value::Object(o));
        }
    }
    let mut els: Vec<Value> = Vec::new();
    // pipes and structures
    let net = project.state.get("network").filter(|n| n.is_object()).cloned();
    let chk = if net.is_some() { project.network_check() } else { None };
    if let Some(net) = &net {
        let per = crate::pipes::per_unit(&units);
        let structs = crate::js::arr(net.get("structures")).to_vec();
        let by_id = |id: &str| -> Option<&Value> { structs.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(id)) };
        for p in crate::js::arr(net.get("pipes")) {
            let from = p.get("from").and_then(Value::as_str).unwrap_or("");
            let to = p.get("to").and_then(Value::as_str).unwrap_or("");
            let (Some(a), Some(b)) = (by_id(from), by_id(to)) else { continue };
            let (Some(pa), Some(pb)) = (pt_xy(a), pt_xy(b)) else { continue };
            let dia = crate::js::numf(p.get("dia")) / per;
            for c in line_crossings(line, &[pa, pb], false) {
                let u = c.get("u").and_then(Value::as_f64).unwrap_or(0.0);
                let iu = p.get("invUp").and_then(Value::as_f64);
                let idn = p.get("invDn").and_then(Value::as_f64);
                let inv = match (iu, idn) {
                    (Some(a), Some(b)) if a.is_finite() && b.is_finite() => Some(a + (b - a) * u),
                    _ => None,
                };
                let name = p
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map_or_else(|| crate::js::string_of(p.get("id")), |s| s.to_string());
                els.push(json!({ "kind": "pipe", "id": p.get("id").cloned().unwrap_or(Value::Null), "name": name,
                    "o": c.get("o").cloned().unwrap_or(Value::Null), "z": inv.map(crate::js::jnum).unwrap_or(Value::Null),
                    "dia": crate::js::jnum(dia), "crown": inv.map(|v| crate::js::jnum(v + dia)).unwrap_or(Value::Null), "size": p.get("dia").cloned().unwrap_or(Value::Null) }));
            }
        }
        for st in &structs {
            let (Some(x), Some(y)) = (st.get("x").and_then(Value::as_f64), st.get("y").and_then(Value::as_f64)) else { continue };
            let w = crate::js::numf(st.get("dia")) / per;
            let Some(at) = crate::terrain_section::locate_on(line, P2 { x, y }) else { continue };
            let off = at.get("off").and_then(Value::as_f64).unwrap_or(0.0);
            if off.abs() > (w / 2.0).max(1e-6) {
                continue;
            }
            let info = chk
                .as_ref()
                .and_then(|c| c.structs.iter().find(|(k, _)| k == st.get("id").and_then(Value::as_str).unwrap_or("")).map(|(_, v)| v));
            let rim = info.and_then(|i| i.rim);
            let sump = info.and_then(|i| i.sump);
            let name = st
                .get("name")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map_or_else(|| crate::js::string_of(st.get("id")), |s| s.to_string());
            els.push(json!({ "kind": "structure", "id": st.get("id").cloned().unwrap_or(Value::Null), "name": name,
                "o": at.get("d").cloned().unwrap_or(Value::Null), "z": rim.map(crate::js::jnum).unwrap_or(Value::Null), "z0": sump.map(crate::js::jnum).unwrap_or(Value::Null), "w": crate::js::jnum(w) }));
        }
    }
    // feature lines
    let feats: Vec<Value> = crate::js::arr(project.state.get("features")).to_vec();
    for f in &feats {
        let ff = crate::featureline::read_feature(f);
        let flat = crate::featureline::flatten_feature(&ff);
        let pts: Vec<P2> = flat.iter().map(|p| P2 { x: p.x, y: p.y }).collect();
        let closed_ring = ff.closed
            && !(flat.len() > 2
                && match (flat.first(), flat.last()) {
                    (Some(a), Some(b)) => crate::js::hypot(a.x - b.x, a.y - b.y) < 1e-9,
                    _ => false,
                });
        for c in line_crossings(line, &pts, closed_ring) {
            let i = c.get("i").and_then(Value::as_u64).and_then(|v| usize::try_from(v).ok()).unwrap_or(0);
            let u = c.get("u").and_then(Value::as_f64).unwrap_or(0.0);
            let a = flat.get(i);
            let b = flat.get((i + 1) % flat.len().max(1));
            let z = match (a, b) {
                (Some(a), Some(b)) if a.z.is_finite() && b.z.is_finite() => Some(a.z + (b.z - a.z) * u),
                _ => None,
            };
            els.push(json!({ "kind": "feature", "id": f.get("id").cloned().unwrap_or(Value::Null), "name": f.get("name").cloned().unwrap_or(Value::Null), "o": c.get("o").cloned().unwrap_or(Value::Null), "z": z.map(crate::js::jnum).unwrap_or(Value::Null) }));
        }
    }
    // alignments
    let als: Vec<Value> = crate::js::arr(project.state.get("alignments")).to_vec();
    for a in &als {
        let al = project.alignment(a);
        if !al.ok() {
            continue;
        }
        let pl = al.polyline((al.length / 400.0).max(0.5), 5.0);
        let pts: Vec<P2> = pl.iter().map(|(x, y, _)| P2 { x: *x, y: *y }).collect();
        let prof = if crate::js::arr(a.get("pvis")).len() >= 2 { Some(project.design_profile(a)) } else { None };
        for c in line_crossings(line, &pts, false) {
            let i = c.get("i").and_then(Value::as_u64).and_then(|v| usize::try_from(v).ok()).unwrap_or(0);
            let u = c.get("u").and_then(Value::as_f64).unwrap_or(0.0);
            let sta = match (pl.get(i), pl.get(i + 1)) {
                (Some(a), Some(b)) => Some(a.2 + (b.2 - a.2) * u),
                _ => None,
            };
            let z = match (&prof, sta) {
                (Some(p), Some(s)) if p.ok() => p.elevation_at(s),
                _ => None,
            };
            els.push(json!({ "kind": "alignment", "id": a.get("id").cloned().unwrap_or(Value::Null), "name": a.get("name").cloned().unwrap_or(Value::Null),
                "o": c.get("o").cloned().unwrap_or(Value::Null), "z": z.map(crate::js::jnum).unwrap_or(Value::Null), "sta": sta.map(crate::js::jnum).unwrap_or(Value::Null) }));
        }
    }
    // pads
    for p in crate::js::arr(project.state.get("pads")) {
        let pts: Vec<P2> = crate::js::arr(p.get("pts")).iter().filter_map(pt_xy).collect();
        if pts.len() < 3 {
            continue;
        }
        let pz = p.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let cz = |q: &Value| -> f64 { q.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()).unwrap_or(pz) };
        for c in line_crossings(line, &pts, true) {
            let i = c.get("i").and_then(Value::as_u64).and_then(|v| usize::try_from(v).ok()).unwrap_or(0);
            let u = c.get("u").and_then(Value::as_f64).unwrap_or(0.0);
            let q0 = crate::js::arr(p.get("pts")).get(i).cloned().unwrap_or(Value::Null);
            let q1 = crate::js::arr(p.get("pts")).get((i + 1) % pts.len()).cloned().unwrap_or(Value::Null);
            let z = cz(&q0) + (cz(&q1) - cz(&q0)) * u;
            els.push(json!({ "kind": "pad", "id": p.get("id").cloned().unwrap_or(Value::Null), "name": p.get("name").cloned().unwrap_or(Value::Null), "o": c.get("o").cloned().unwrap_or(Value::Null), "z": crate::js::jnum(z) }));
        }
    }
    // daylight lines and parcels
    for it in &g.items {
        let day = crate::js::arr(it.info.get("daylight"));
        if day.is_empty() || it.region.is_none() {
            continue;
        }
        let shown_day = it.shown.as_ref().and_then(|s| s.get("daylight")).and_then(Value::as_array).cloned();
        let runs: Vec<Vec<P2>> = match &shown_day {
            Some(list) => list.iter().map(|r| crate::js::arr(Some(r)).iter().filter_map(pt_xy).collect()).collect(),
            None => {
                let mut r: Vec<P2> = day.iter().filter_map(pt_xy).collect();
                if let Some(f) = r.first().copied() {
                    r.push(f);
                }
                vec![r]
            }
        };
        let full_pts: Vec<Value> = day.to_vec();
        for run in runs {
            if run.len() < 2 {
                continue;
            }
            for c in line_crossings(line, &run, false) {
                let i = c.get("i").and_then(Value::as_u64).and_then(|v| usize::try_from(v).ok()).unwrap_or(0);
                let u = c.get("u").and_then(Value::as_f64).unwrap_or(0.0);
                let z = if shown_day.is_none() {
                    match (full_pts.get(i), full_pts.get((i + 1) % full_pts.len().max(1))) {
                        (Some(a), Some(b)) => match (a.get("z").and_then(Value::as_f64), b.get("z").and_then(Value::as_f64)) {
                            (Some(az), Some(bz)) => Some(az + (bz - az) * u),
                            _ => None,
                        },
                        _ => None,
                    }
                } else {
                    None
                };
                els.push(json!({ "kind": "daylight", "id": it.id.clone(), "name": it.name.clone(), "o": c.get("o").cloned().unwrap_or(Value::Null), "z": z.map(crate::js::jnum).unwrap_or(Value::Null) }));
            }
        }
    }
    for pc in crate::js::arr(project.state.get("parcels")) {
        let pts: Vec<P2> = crate::js::arr(pc.get("pts")).iter().filter_map(pt_xy).collect();
        for c in line_crossings(line, &pts, true) {
            els.push(json!({ "kind": "parcel", "id": pc.get("id").cloned().unwrap_or(Value::Null), "name": pc.get("name").cloned().unwrap_or(Value::Null), "o": c.get("o").cloned().unwrap_or(Value::Null), "z": Value::Null }));
        }
    }
    // building masses
    for m in crate::js::arr(project.state.get("masses")) {
        let pts: Vec<P2> = crate::js::arr(m.get("pts")).iter().filter_map(pt_xy).collect();
        if pts.len() < 3 {
            continue;
        }
        let spans = crate::platform::polyline_spans(line, std::slice::from_ref(&pts));
        if spans.is_empty() {
            continue;
        }
        let Some(mass) = crate::massing::clean_mass(m, &units) else { continue };
        let sf: Option<&crate::tin::Surface> =
            if m.get("ground").and_then(Value::as_str) == Some("fg") && fg.is_some() { fg.as_deref() } else { eg.surface.as_ref() };
        let ground = sf.and_then(|s| crate::massing::ground_under(&mass, &|x, y| s.elevation_at(x, y, 1e-6).filter(|z| z.is_finite()), 32));
        let z0 = if ground.is_some() { crate::massing::base_level(&mass, ground.as_ref()) } else { 0.0 };
        let z_bottom = ground.as_ref().map_or(z0, |gr| gr.min.min(z0));
        let top_z = z0 + crate::massing::mass_height(&mass);
        for sp in spans {
            els.push(json!({ "kind": "mass", "id": m.get("id").cloned().unwrap_or(Value::Null), "name": m.get("name").cloned().unwrap_or(Value::Null),
                "o": crate::js::jnum(sp[0]), "o1": crate::js::jnum(sp[1]), "z0": crate::js::jnum(z_bottom), "zFloor": crate::js::jnum(z0),
                "z": crate::js::jnum(top_z), "floors": m.get("floors").cloned().unwrap_or(Value::Null) }));
        }
    }
    els.sort_by(|a, b| {
        let ao = a.get("o").and_then(Value::as_f64).unwrap_or(0.0);
        let bo = b.get("o").and_then(Value::as_f64).unwrap_or(0.0);
        ao.partial_cmp(&bo).unwrap_or(std::cmp::Ordering::Equal).then_with(|| {
            let ak = a.get("kind").and_then(Value::as_str).unwrap_or("");
            let bk = b.get("kind").and_then(Value::as_str).unwrap_or("");
            ak.cmp(bk)
        })
    });
    let mut els_out: Vec<Value> = Vec::new();
    for (i, e) in els.into_iter().enumerate() {
        let o = e.get("o").and_then(Value::as_f64).unwrap_or(0.0);
        let z = e.get("z").cloned().unwrap_or(Value::Null);
        let zd = if z.is_null() { top(o).map(crate::js::jnum).unwrap_or(Value::Null) } else { z };
        let mut m = e.as_object().cloned().unwrap_or_default();
        m.insert("n".into(), json!(i + 1));
        m.insert("zd".into(), zd);
        els_out.push(Value::Object(m));
    }
    let mut out = sec.as_object().cloned().unwrap_or_default();
    out.insert("bands".into(), Value::Array(bands));
    out.insert("elements".into(), Value::Array(els_out));
    Value::Object(out)
}

fn esc(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

/// `modelCutSvg(sec, { units, vexag, elements = true })`: the free section with the layers and the model elements drawn.
pub fn model_cut_svg(sec: &Value, units: &str, vexag: f64, elements: bool) -> String {
    if !elements {
        return crate::platform::free_section_svg(sec, units, vexag, 900.0, 360.0);
    }
    let mut also: Vec<Value> = Vec::new();
    for tm in crate::js::arr(sec.get("bands")) {
        for b in crate::js::arr(tm.get("bands")) {
            for poly in crate::js::arr(b.get("polys")) {
                for p in crate::js::arr(Some(poly)) {
                    also.push(p.clone());
                }
            }
        }
    }
    for e in crate::js::arr(sec.get("elements")) {
        let kind = e.get("kind").and_then(Value::as_str).unwrap_or("");
        let z = e.get("z").and_then(Value::as_f64);
        if kind == "pipe" && z.is_some() {
            also.push(json!({ "o": e.get("o"), "z": z }));
            also.push(json!({ "o": e.get("o"), "z": e.get("crown") }));
        } else if kind == "structure" {
            if z.is_some() {
                also.push(json!({ "o": e.get("o"), "z": z }));
            }
            if e.get("z0").and_then(Value::as_f64).is_some() {
                also.push(json!({ "o": e.get("o"), "z": e.get("z0") }));
            }
        } else if kind == "mass" {
            also.push(json!({ "o": e.get("o"), "z": e.get("z0") }));
            also.push(json!({ "o": e.get("o1"), "z": e.get("z") }));
        } else if z.is_some() {
            also.push(json!({ "o": e.get("o"), "z": z }));
        }
    }
    let width = 900.0;
    let height = 360.0;
    let extra = move |kx: f64, ky: f64, zmin: f64, zmax: f64| -> String {
        let h = height;
        let zs = (zmax - zmin).max(1e-6);
        let x_of = |o: f64| 56.0 + o * kx;
        let y_of = |z: f64| h - 34.0 - (z - zmin) * ky - ((h - 30.0 - 34.0) - zs * ky) / 2.0;
        let mut out = String::new();
        let mut ci = 0usize;
        for tm in crate::js::arr(sec.get("bands")) {
            for b in crate::js::arr(tm.get("bands")) {
                let col = BAND_COLORS.get(ci % BAND_COLORS.len()).copied().unwrap_or("#7a5a2e");
                ci += 1;
                for poly in crate::js::arr(b.get("polys")) {
                    let d: String = crate::js::arr(Some(poly))
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            format!(
                                "{}{} {}",
                                if i == 0 { "M" } else { "L" },
                                crate::js::to_fixed(x_of(p.get("o").and_then(Value::as_f64).unwrap_or(0.0)), 1),
                                crate::js::to_fixed(y_of(p.get("z").and_then(Value::as_f64).unwrap_or(0.0)), 1)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("");
                    let title = esc(&format!(
                        "{}: {}",
                        crate::js::string_of(tm.get("name")),
                        b.get("name").and_then(Value::as_str).or_else(|| b.get("kind").and_then(Value::as_str)).unwrap_or("")
                    ));
                    out.push_str(&format!(
                        "<path d=\"{}Z\" fill=\"{col}\" fill-opacity=\"0.6\" stroke=\"{col}\" stroke-width=\"0.8\" data-cut=\"band\" data-band=\"{}\"><title>{title}</title></path>",
                        d,
                        esc(&crate::js::string_of(tm.get("id")))
                    ));
                }
            }
        }
        let num = |e: &Value, x: f64, y: f64| -> String {
            format!(
                "<text x=\"{}\" y=\"{}\" font-size=\"10\" text-anchor=\"middle\" fill=\"#222\" data-cut-n=\"{}\">{}</text>",
                crate::js::to_fixed(x, 1),
                crate::js::to_fixed(y, 1),
                crate::js::num_to_string(e.get("n").and_then(Value::as_f64).unwrap_or(0.0)),
                crate::js::num_to_string(e.get("n").and_then(Value::as_f64).unwrap_or(0.0))
            )
        };
        for e in crate::js::arr(sec.get("elements")) {
            let kind = e.get("kind").and_then(Value::as_str).unwrap_or("");
            let x = x_of(e.get("o").and_then(Value::as_f64).unwrap_or(0.0));
            let title = format!(
                "<title>{}</title>",
                esc(&format!(
                    "{}. {}",
                    crate::js::num_to_string(e.get("n").and_then(Value::as_f64).unwrap_or(0.0)),
                    crate::js::string_of(e.get("name"))
                ))
            );
            if kind == "mass" {
                let y1 = y_of(e.get("z").and_then(Value::as_f64).unwrap_or(0.0));
                let y0 = y_of(e.get("z0").and_then(Value::as_f64).unwrap_or(0.0));
                let x1 = x_of(e.get("o1").and_then(Value::as_f64).unwrap_or(0.0));
                out.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#b8a98a\" fill-opacity=\"0.45\" stroke=\"#5a4f3a\" data-cut=\"mass\">{title}</rect>{}",
                    crate::js::to_fixed(x, 1),
                    crate::js::to_fixed(y1, 1),
                    crate::js::to_fixed((x1 - x).max(1.0), 1),
                    crate::js::to_fixed((y0 - y1).max(1.0), 1),
                    num(e, (x + x1) / 2.0, y1 - 4.0)
                ));
            } else if kind == "pipe" {
                let Some(z) = e.get("z").and_then(Value::as_f64) else { continue };
                let dia = e.get("dia").and_then(Value::as_f64).unwrap_or(0.0);
                let ry = ((dia / 2.0) * ky).max(2.0);
                let rx = ((dia / 2.0) * kx).max(2.0);
                let cy = y_of(z + dia / 2.0);
                out.push_str(&format!(
                    "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"#fff\" stroke=\"#1e48c8\" stroke-width=\"1.4\" data-cut=\"pipe\">{title}</ellipse>{}",
                    crate::js::to_fixed(x, 1),
                    crate::js::to_fixed(cy, 1),
                    crate::js::to_fixed(rx, 1),
                    crate::js::to_fixed(ry, 1),
                    num(e, x, cy - ry - 3.0)
                ));
            } else if kind == "structure" {
                let Some(z) = e.get("z").and_then(Value::as_f64) else { continue };
                let y1 = y_of(z);
                let y0 = y_of(e.get("z0").and_then(Value::as_f64).unwrap_or(z - 1.0));
                let w = (e.get("w").and_then(Value::as_f64).unwrap_or(0.0) * kx).max(4.0);
                out.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#fff\" fill-opacity=\"0.8\" stroke=\"#00707e\" stroke-width=\"1.4\" data-cut=\"structure\">{title}</rect>{}",
                    crate::js::to_fixed(x - w / 2.0, 1),
                    crate::js::to_fixed(y1, 1),
                    crate::js::to_fixed(w, 1),
                    crate::js::to_fixed((y0 - y1).max(2.0), 1),
                    num(e, x, y1 - 4.0)
                ));
            } else {
                let y = y_of(e.get("zd").and_then(Value::as_f64).unwrap_or(0.0));
                let c = match kind {
                    "feature" => "#17703a",
                    "alignment" => "#b3122e",
                    "pad" => "#1e48c8",
                    "daylight" => "#9a1f86",
                    "parcel" => "#6b6b6b",
                    _ => "#222",
                };
                if kind == "parcel" {
                    out.push_str(&format!(
                        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{c}\" stroke-dasharray=\"5 2 1 2\" data-cut=\"parcel\">{title}</line>{}",
                        crate::js::to_fixed(x, 1),
                        crate::js::to_fixed(y - 14.0, 1),
                        crate::js::to_fixed(x, 1),
                        crate::js::to_fixed(y + 14.0, 1),
                        num(e, x, y - 17.0)
                    ));
                } else {
                    out.push_str(&format!(
                        "<path d=\"M{} {}L{} {}L{} {}L{} {}Z\" fill=\"{c}\" data-cut=\"{kind}\">{title}</path>{}",
                        crate::js::to_fixed(x, 1),
                        crate::js::to_fixed(y - 5.0, 1),
                        crate::js::to_fixed(x + 5.0, 1),
                        crate::js::to_fixed(y, 1),
                        crate::js::to_fixed(x, 1),
                        crate::js::to_fixed(y + 5.0, 1),
                        crate::js::to_fixed(x - 5.0, 1),
                        crate::js::to_fixed(y, 1),
                        num(e, x, y - 8.0)
                    ));
                }
            }
        }
        out
    };
    crate::platform::free_section_svg_extra(sec, units, vexag, width, height, &also, Some(&extra))
}

#[allow(dead_code)]
fn _unused(p: P3) -> bool {
    p.x.is_finite() && p.j().is_null()
}
