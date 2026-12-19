//! platform.js — house platforms on sloped sites (0.8 SU.914): the cut and fill map, free sections through the graded
//! ground, and sloped pads (a plane, a driveway or ramp).

use crate::geo::P2;
use crate::i18n::{F, t};
use crate::js::{J, JsMath, hypot, num_to_string, pow, round};
use crate::sections::{self, OZ, Run};
use crate::terrain_section as ts;
use crate::tin::Surface;
use serde_json::{Value, json};

fn ev_at(s: &Surface, x: f64, y: f64) -> Option<f64> {
    s.elevation_at(x, y, 1e-9)
}

/// `depthMap(ground, design, { cell, region, bounds, maxCells })`: the grid method's cells one by one.
/// `region`: polygons of `{x, y}`; `bounds`: `[minX, minY, maxX, maxY]`.
pub fn depth_map(
    ground: &Surface,
    design: &Surface,
    cell: f64,
    region: Option<&[Vec<P2>]>,
    bounds: Option<[f64; 4]>,
    max_cells: f64,
) -> Value {
    let ba = ground.stats().bounds;
    let bb = design.stats().bounds;
    let mut b = bounds.unwrap_or([ba.min_x.max(bb.min_x), ba.min_y.max(bb.min_y), ba.max_x.min(bb.max_x), ba.max_y.min(bb.max_y)]);
    let regions = region.filter(|r| !r.is_empty());
    if let Some(regs) = regions {
        let mut r = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for poly in regs {
            for p in poly {
                r[0] = r[0].min(p.x);
                r[1] = r[1].min(p.y);
                r[2] = r[2].max(p.x);
                r[3] = r[3].max(p.y);
            }
        }
        b = [b[0].max(r[0]), b[1].max(r[1]), b[2].min(r[2]), b[3].min(r[3])];
    }
    let w = b[2] - b[0];
    let h = b[3] - b[1];
    let mut out_cells: Vec<Value> = Vec::new();
    let mut cut = 0.0;
    let mut fill = 0.0;
    let mut max_cut: f64 = 0.0;
    let mut max_fill: f64 = 0.0;
    let mut min_dz: f64 = 0.0;
    let mut max_dz: f64 = 0.0;
    let mut used_cell = if cell > 0.0 { cell } else { 0.0 };
    if !(w > 0.0 && h > 0.0) {
        return json!({ "cell": used_cell, "cells": out_cells, "cut": 0.0, "fill": 0.0, "maxCut": 0.0, "maxFill": 0.0, "minDz": 0.0, "maxDz": 0.0 });
    }
    let mut c = if cell > 0.0 { cell } else { (w * h / 40000.0).sqrt() };
    while (w / c) * (h / c) > max_cells {
        c *= 2.0;
    }
    used_cell = c;
    let a = c * c;
    let i0 = (b[0] / c).floor();
    let i1 = (b[2] / c).ceil();
    let j0 = (b[1] / c).floor();
    let j1 = (b[3] / c).ceil();
    let mut j = j0;
    while j < j1 {
        let mut i = i0;
        while i < i1 {
            let x = (i + 0.5) * c;
            let y = (j + 0.5) * c;
            if let Some(regs) = regions {
                let inside = regs.iter().any(|poly| crate::massing::in_poly(x, y, poly));
                if !inside {
                    i += 1.0;
                    continue;
                }
            }
            if let (Some(z0), Some(z1)) = (ev_at(ground, x, y), ev_at(design, x, y)) {
                let dz = z1 - z0;
                out_cells.push(json!({ "x": x, "y": y, "dz": dz }));
                if dz > 0.0 {
                    fill += dz * a;
                    if dz > max_fill {
                        max_fill = dz;
                    }
                } else {
                    cut -= dz * a;
                    if -dz > max_cut {
                        max_cut = -dz;
                    }
                }
                if dz < min_dz {
                    min_dz = dz;
                }
                if dz > max_dz {
                    max_dz = dz;
                }
            }
            i += 1.0;
        }
        j += 1.0;
    }
    json!({ "cell": used_cell, "cells": out_cells, "cut": cut, "fill": fill, "maxCut": max_cut, "maxFill": max_fill, "minDz": min_dz, "maxDz": max_dz })
}

/// `niceStep(v)`.
pub fn nice_step(v: f64) -> f64 {
    if !(v > 0.0) {
        return 1.0;
    }
    let p = pow(10.0, crate::js::log10(v).floor());
    let m = v / p;
    (if m <= 1.0 {
        1.0
    } else if m <= 2.0 {
        2.0
    } else if m <= 5.0 {
        5.0
    } else {
        10.0
    }) * p
}

/// The classes of a depth map.
#[derive(Clone, Debug)]
pub struct DepthClasses {
    pub step: f64,
    pub levels: Vec<f64>,
    pub legend: Vec<Value>,
    pub n_cut: usize,
    pub n_fill: usize,
}
impl DepthClasses {
    /// `classOf(dz)`: 0 … nCut-1 cut (deepest first), nCut = level, nCut+1 … fill (shallowest first).
    pub fn class_of(&self, dz: f64) -> usize {
        let eps = self.step / 20.0;
        if dz.abs() < eps {
            return self.n_cut;
        }
        if dz < 0.0 {
            let k = (-dz / self.step - 1e-9).ceil();
            let k = if k.is_finite() && k > 0.0 { crate::js::i64_of(k).unwrap_or(0) } else { 0 };
            let v = i64::try_from(self.n_cut).unwrap_or(0) - k;
            usize::try_from(v.max(0)).unwrap_or(0)
        } else {
            let k = (dz / self.step - 1e-9).ceil();
            let k = if k.is_finite() && k > 0.0 { crate::js::usize_of(k).unwrap_or(self.n_fill) } else { 0 };
            self.n_cut + k.min(self.n_fill)
        }
    }
    pub fn j(&self) -> Value {
        json!({ "step": self.step, "levels": self.levels, "legend": self.legend, "nCut": self.n_cut, "nFill": self.n_fill })
    }
}

/// `depthClasses(map, { step })`.
pub fn depth_classes(map: &Value, step: f64) -> DepthClasses {
    let max_cut = map.get("maxCut").and_then(Value::as_f64).unwrap_or(0.0);
    let max_fill = map.get("maxFill").and_then(Value::as_f64).unwrap_or(0.0);
    let span = max_cut.max(max_fill);
    let s = if step > 0.0 {
        step
    } else {
        let x = span / 5.0;
        nice_step(if x == 0.0 || x.is_nan() { 1.0 } else { x })
    };
    let n_cut = ((max_cut / s - 1e-9).ceil()).max(1.0);
    let n_fill = ((max_fill / s - 1e-9).ceil()).max(1.0);
    let n_cut = crate::js::usize_of(n_cut).unwrap_or(1);
    let n_fill = crate::js::usize_of(n_fill).unwrap_or(1);
    let mut levels: Vec<f64> = Vec::new();
    for k in (1..=n_cut).rev() {
        levels.push(-(k as f64) * s);
    }
    levels.push(0.0);
    for k in 1..=n_fill {
        levels.push(k as f64 * s);
    }
    let eps = s / 20.0;
    let mut legend: Vec<Value> = Vec::new();
    for k in (1..=n_cut).rev() {
        legend.push(json!({ "lo": -(k as f64) * s, "hi": -((k - 1) as f64) * s, "kind": "cut" }));
    }
    legend.push(json!({ "lo": -eps, "hi": eps, "kind": "level" }));
    for k in 1..=n_fill {
        legend.push(json!({ "lo": (k - 1) as f64 * s, "hi": k as f64 * s, "kind": "fill" }));
    }
    DepthClasses { step: s, levels, legend, n_cut, n_fill }
}

/// `spotLevels(ground, design, { spacing, region, bounds })`.
pub fn spot_levels(ground: &Surface, design: &Surface, spacing: f64, region: Option<&[Vec<P2>]>, bounds: Option<[f64; 4]>) -> Vec<Value> {
    if !(spacing > 0.0) {
        return Vec::new();
    }
    let m = depth_map(ground, design, spacing, region, bounds, 4e6);
    let mut spots: Vec<Value> = Vec::new();
    for c in crate::js::arr(m.get("cells")) {
        let (x, y) = (c.get("x").and_then(Value::as_f64).unwrap_or(0.0), c.get("y").and_then(Value::as_f64).unwrap_or(0.0));
        let dz = c.get("dz").and_then(Value::as_f64).unwrap_or(0.0);
        let zg = ev_at(ground, x, y);
        let zd = ev_at(design, x, y);
        let kind = if dz.abs() < spacing * 1e-3 {
            "level"
        } else if dz < 0.0 {
            "cut"
        } else {
            "fill"
        };
        spots.push(json!({ "x": x, "y": y, "zg": zg.map_or(Value::Null, crate::js::jnum), "zd": zd.map_or(Value::Null, crate::js::jnum),
            "dz": dz, "kind": kind, "extreme": false }));
    }
    let mut lo: Option<usize> = None;
    let mut hi: Option<usize> = None;
    for (i, s) in spots.iter().enumerate() {
        let dz = s.get("dz").and_then(Value::as_f64).unwrap_or(0.0);
        if lo.is_none_or(|j| dz < spots.get(j).and_then(|x| x.get("dz")).and_then(Value::as_f64).unwrap_or(f64::INFINITY)) {
            lo = Some(i);
        }
        if hi.is_none_or(|j| dz > spots.get(j).and_then(|x| x.get("dz")).and_then(Value::as_f64).unwrap_or(f64::NEG_INFINITY)) {
            hi = Some(i);
        }
    }
    if let Some(i) = lo
        && spots.get(i).and_then(|s| s.get("dz")).and_then(Value::as_f64).unwrap_or(0.0) < 0.0
        && let Some(o) = spots.get_mut(i).and_then(Value::as_object_mut)
    {
        o.insert("extreme".into(), Value::Bool(true));
    }
    if let Some(i) = hi
        && spots.get(i).and_then(|s| s.get("dz")).and_then(Value::as_f64).unwrap_or(0.0) > 0.0
        && let Some(o) = spots.get_mut(i).and_then(Value::as_object_mut)
    {
        o.insert("extreme".into(), Value::Bool(true));
    }
    spots
}

/// `planePad(pts, { at, z, dir, grade })`: the points with the plane's z.
pub fn plane_pad(pts: &[Value], at: P2, z: f64, dir: f64, grade: f64) -> Vec<Value> {
    let ux = dir.jcos();
    let uy = dir.jsin();
    pts.iter()
        .map(|p| {
            let mut m = p.as_object().cloned().unwrap_or_default();
            let x = p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let y = p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
            m.insert("z".into(), crate::js::jnum(z + grade * ((x - at.x) * ux + (y - at.y) * uy)));
            Value::Object(m)
        })
        .collect()
}

/// `rampPad(a, b, za, zb, width)`.
pub fn ramp_pad(a: P2, b: P2, za: f64, zb: f64, width: f64) -> Value {
    let l = hypot(b.x - a.x, b.y - a.y);
    if !(l > 0.0) || !(width > 0.0) {
        return json!({ "pts": [], "length": l, "grade": 0.0, "ok": false });
    }
    let ux = (b.x - a.x) / l;
    let uy = (b.y - a.y) / l;
    let nx = -uy * width / 2.0;
    let ny = ux * width / 2.0;
    json!({
        "pts": [
            { "x": a.x + nx, "y": a.y + ny, "z": za },
            { "x": b.x + nx, "y": b.y + ny, "z": zb },
            { "x": b.x - nx, "y": b.y - ny, "z": zb },
            { "x": a.x - nx, "y": a.y - ny, "z": za }
        ],
        "length": l, "grade": (zb - za) / l, "ok": true
    })
}

/// `cleanSectionLines(list, id)`: saved free-section lines (untrusted).
pub fn clean_section_lines(list: Option<&Value>, mut next_id: impl FnMut() -> String) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for l in crate::js::arr(list).iter().take(200) {
        let line: Vec<P2> = crate::js::arr(l.get("line"))
            .iter()
            .take(2000)
            .filter_map(|p| {
                let x = p.get("x").and_then(Value::as_f64).filter(|v| v.is_finite() && v.abs() < 1e9)?;
                let y = p.get("y").and_then(Value::as_f64).filter(|v| v.is_finite() && v.abs() < 1e9)?;
                Some(P2 { x, y })
            })
            .collect();
        if line.len() < 2 {
            continue;
        }
        if let Some(first) = line.first()
            && line.iter().all(|p| p.x == first.x && p.y == first.y)
        {
            continue;
        }
        let id_s = crate::js::string_of(l.get("id"));
        let id = if crate::js::test(crate::re!(r"^sl\d{1,16}$"), &id_s) { id_s } else { next_id() };
        let name = {
            let raw = l.get("name").map(|x| crate::js::string_of(Some(x))).unwrap_or_default();
            let s = crate::js::slice16(crate::js::trim(&crate::js::strip_controls(&raw, " ")), 80);
            if s.is_empty() { "Section".to_string() } else { s }
        };
        out.push(json!({ "id": id, "name": name, "line": line.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect::<Vec<_>>() }));
    }
    out
}

/// `polylineSpans(line, regions)`: distances along the polyline where it is inside any of the polygons.
pub fn polyline_spans(line: &[P2], regions: &[Vec<P2>]) -> Vec<[f64; 2]> {
    let inside = |x: f64, y: f64| -> bool {
        regions.iter().any(|r| {
            let mut c = false;
            let n = r.len();
            if n == 0 {
                return false;
            }
            let mut j = n - 1;
            for i in 0..n {
                let a = r.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
                let b = r.get(j).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
                if (a.y > y) != (b.y > y) && x < ((b.x - a.x) * (y - a.y)) / (b.y - a.y) + a.x {
                    c = !c;
                }
                j = i;
            }
            c
        })
    };
    let mut out: Vec<[f64; 2]> = Vec::new();
    let mut acc = 0.0;
    for k in 1..line.len() {
        let (Some(a), Some(b)) = (line.get(k - 1), line.get(k)) else { continue };
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let l = hypot(dx, dy);
        if !(l > 0.0) {
            continue;
        }
        let mut tests: Vec<f64> = vec![0.0, 1.0];
        for r in regions {
            let n = r.len();
            if n == 0 {
                continue;
            }
            for i in 0..n {
                let p = r.get(i).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
                let q = r.get((i + 1) % n).copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
                let ex = q.x - p.x;
                let ey = q.y - p.y;
                let d = dx * ey - dy * ex;
                if d.abs() < 1e-14 {
                    continue;
                }
                let tt = ((p.x - a.x) * ey - (p.y - a.y) * ex) / d;
                let u = ((p.x - a.x) * dy - (p.y - a.y) * dx) / d;
                if tt > 0.0 && tt < 1.0 && (0.0..=1.0).contains(&u) {
                    tests.push(tt);
                }
            }
        }
        tests.sort_by(|m, n| m.partial_cmp(n).unwrap_or(std::cmp::Ordering::Equal));
        for i in 1..tests.len() {
            let (Some(&t0), Some(&t1)) = (tests.get(i - 1), tests.get(i)) else { continue };
            let tm = (t0 + t1) / 2.0;
            if t1 - t0 < 1e-12 || !inside(a.x + dx * tm, a.y + dy * tm) {
                continue;
            }
            let o0 = acc + l * t0;
            let o1 = acc + l * t1;
            if let Some(last) = out.last_mut()
                && (last[1] - o0).abs() < 1e-9
            {
                last[1] = o1;
            } else {
                out.push([o0, o1]);
            }
        }
        acc += l;
    }
    out
}

/// `freeSection(ground, design, line, { regions })`.
pub fn free_section(ground: &Surface, design: Option<&Surface>, line: &[P2], regions: Option<&[Vec<P2>]>) -> Value {
    let length = ts::line_length(line);
    let g = ts::cut_section(ground, line, 0.0);
    let runs_g: Vec<Run> = g.runs.iter().map(|r| r.iter().map(|p| OZ { o: p.o, z: p.z }).collect()).collect();
    let mut runs_d: Vec<Run> = Vec::new();
    if let Some(d) = design {
        let cut = ts::cut_section(d, line, 0.0);
        runs_d = cut.runs.iter().map(|r| r.iter().map(|p| OZ { o: p.o, z: p.z }).collect()).collect();
        if let Some(regs) = regions {
            let spans = polyline_spans(line, regs);
            runs_d = sections::clip_runs(&runs_d, &spans);
        }
    }
    let (cut, fill, parts) = if design.is_some() { sections::cut_fill(&runs_g, &runs_d) } else { (0.0, 0.0, Vec::new()) };
    let mut acc = 0.0;
    let marks: Vec<Value> = line
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i > 0
                && let Some(prev) = line.get(i - 1)
            {
                acc += hypot(p.x - prev.x, p.y - prev.y);
            }
            json!({ "o": acc, "x": p.x, "y": p.y })
        })
        .collect();
    json!({
        "length": length, "ground": runs_g.j(), "design": runs_d.j(), "cut": cut, "fill": fill, "parts": parts.j(), "marks": marks,
    })
}

fn f2(v: f64) -> String {
    if v.is_finite() { num_to_string(round(v * 100.0) / 100.0) } else { String::new() }
}

fn z_at_val(runs: &[Value], o: f64) -> Option<f64> {
    for r in runs {
        let pts = crate::js::arr(Some(r));
        let (Some(first), Some(last)) = (pts.first(), pts.last()) else { continue };
        let fo = first.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let lo = last.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN);
        if o < fo - 1e-9 || o > lo + 1e-9 {
            continue;
        }
        for w in pts.windows(2) {
            let [p, q] = w else { continue };
            let qo = q.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN);
            if o <= qo + 1e-9 {
                let po = p.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let pz = p.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let qz = q.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let wd = qo - po;
                return Some(if wd > 0.0 { pz + (qz - pz) * (o - po) / wd } else { qz });
            }
        }
        return first.get("z").and_then(Value::as_f64);
    }
    None
}

/// `freeSectionCsv(sec, { units })`.
pub fn free_section_csv(sec: &Value, units: &str) -> String {
    let mut rows: Vec<String> =
        vec![[t("sx.su914.csv.dist", &[("unit", F::from(units))]), t("sx.su914.csv.ground", &[]), t("sx.su914.csv.design", &[])].join(",")];
    let mut os: Vec<f64> = Vec::new();
    for key in ["ground", "design"] {
        for r in crate::js::arr(sec.get(key)) {
            for p in crate::js::arr(Some(r)) {
                if let Some(o) = p.get("o").and_then(Value::as_f64)
                    && !os.iter().any(|x| (*x - o).abs() < 1e-12)
                {
                    os.push(o);
                }
            }
        }
    }
    os.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let g = crate::js::arr(sec.get("ground"));
    let d = crate::js::arr(sec.get("design"));
    for o in os {
        let gz = z_at_val(g, o);
        let dz = z_at_val(d, o);
        rows.push([f2(o), gz.map_or(String::new(), f2), dz.map_or(String::new(), f2)].join(","));
    }
    rows.push(String::new());
    rows.push(format!(
        "{},{}",
        t("sx.su914.csv.cut", &[("unit", F::from(format!("{units}²")))]),
        f2(sec.get("cut").and_then(Value::as_f64).unwrap_or(0.0))
    ));
    rows.push(format!(
        "{},{}",
        t("sx.su914.csv.fill", &[("unit", F::from(format!("{units}²")))]),
        f2(sec.get("fill").and_then(Value::as_f64).unwrap_or(0.0))
    ));
    format!("{}\r\n", rows.join("\r\n"))
}

/// `freeSectionSvg(sec, { units, vexag, width, height })`: a section drawing.
pub fn free_section_svg(sec: &Value, units: &str, vexag: f64, width: f64, height: f64) -> String {
    free_section_svg_extra(sec, units, vexag, width, height, &[], None)
}

/// `freeSectionSvg` with extra points kept in view (`also`) and a drawing hook (`extra`) in the same axes.
#[allow(clippy::too_many_arguments)]
pub fn free_section_svg_extra(
    sec: &Value,
    units: &str,
    vexag: f64,
    width: f64,
    height: f64,
    also: &[Value],
    extra: Option<&dyn Fn(f64, f64, f64, f64) -> String>,
) -> String {
    let mut pts: Vec<f64> = Vec::new();
    for key in ["ground", "design"] {
        for r in crate::js::arr(sec.get(key)) {
            for p in crate::js::arr(Some(r)) {
                if let Some(z) = p.get("z").and_then(Value::as_f64) {
                    pts.push(z);
                }
            }
        }
    }
    for p in also {
        if let Some(z) = p.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()) {
            pts.push(z);
        }
    }
    if pts.is_empty() {
        return String::new();
    }
    let ml = 56.0;
    let mr = 16.0;
    let mt = 30.0;
    let mb = 34.0;
    let zmin = pts.iter().cloned().fold(f64::INFINITY, f64::min);
    let zmax = pts.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let length = sec.get("length").and_then(Value::as_f64).unwrap_or(0.0);
    let l = if length != 0.0 { length } else { 1.0 };
    let zs = (zmax - zmin).max(1e-6);
    let kx = (width - ml - mr) / l;
    let ky = if vexag > 0.0 { kx * vexag } else { ((height - mt - mb) / (zs * 1.1)).min(kx * 10.0) };
    let x = |o: f64| ml + o * kx;
    let y = |z: f64| height - mb - (z - zmin) * ky - ((height - mt - mb) - zs * ky) / 2.0;
    let path = |runs: &[Value]| -> String {
        let mut s = String::new();
        for r in runs {
            for (i, p) in crate::js::arr(Some(r)).iter().enumerate() {
                let o = p.get("o").and_then(Value::as_f64).unwrap_or(0.0);
                let z = p.get("z").and_then(Value::as_f64).unwrap_or(0.0);
                s.push_str(&format!("{}{} {}", if i > 0 { "L" } else { "M" }, to_fixed1(x(o)), to_fixed1(y(z))));
            }
        }
        s
    };
    let parts = crate::js::arr(sec.get("parts"));
    let g = crate::js::arr(sec.get("ground"));
    let d = crate::js::arr(sec.get("design"));
    let shade: String = parts
        .iter()
        .filter_map(|p| {
            let o0 = p.get("o0").and_then(Value::as_f64)?;
            let o1 = p.get("o1").and_then(Value::as_f64)?;
            let kind = p.get("kind").and_then(Value::as_str).unwrap_or("");
            let mut os: Vec<f64> = vec![o0, o1];
            for runs in [g, d] {
                for r in runs {
                    for q in crate::js::arr(Some(r)) {
                        if let Some(o) = q.get("o").and_then(Value::as_f64)
                            && o > o0
                            && o < o1
                        {
                            os.push(o);
                        }
                    }
                }
            }
            os.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mut dd = String::new();
            for (i, o) in os.iter().enumerate() {
                let z = z_at_val(g, *o).unwrap_or(0.0);
                dd.push_str(&format!("{}{} {}", if i > 0 { "L" } else { "M" }, to_fixed1(x(*o)), to_fixed1(y(z))));
            }
            for (k, o) in os.iter().enumerate().rev() {
                let z = z_at_val(d, *o).unwrap_or(0.0);
                dd.push_str(&format!("{}L{} {}", "", to_fixed1(x(*o)), to_fixed1(y(z))));
                let _ = k;
            }
            dd.push('Z');
            Some(format!(
                "<path d=\"{}\" fill=\"{}\" fill-opacity=\"0.35\" stroke=\"none\" data-kind=\"{}\"/>",
                dd,
                if kind == "cut" { "#c0392b" } else { "#2e6fb0" },
                kind
            ))
        })
        .collect();
    let nice = nice_step(l / 6.0);
    let mut ticks = String::new();
    let mut o = 0.0;
    while o <= l + 1e-9 {
        ticks.push_str(&format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"currentColor\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"11\" fill=\"currentColor\">{}</text>",
            to_fixed1(x(o)),
            to_fixed1(height - mb),
            to_fixed1(x(o)),
            to_fixed1(height - mb + 4.0),
            to_fixed1(x(o)),
            to_fixed1(height - mb + 16.0),
            f2(o)
        ));
        o += nice;
    }
    let zt = nice_step(zs / 4.0);
    let mut zticks = String::new();
    let mut z = (zmin / zt).ceil() * zt;
    while z <= zmax + 1e-9 {
        zticks.push_str(&format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"currentColor\"/><text x=\"{}\" y=\"{}\" text-anchor=\"end\" font-size=\"11\" fill=\"currentColor\">{}</text>",
            to_fixed1(ml - 4.0),
            to_fixed1(y(z)),
            to_fixed1(ml),
            to_fixed1(y(z)),
            to_fixed1(ml - 7.0),
            to_fixed1(y(z) + 4.0),
            f2(z)
        ));
        z += zt;
    }
    let esc = |s: String| s.replace('&', "&amp;").replace('<', "&lt;");
    let title = esc(t("sx.su914.sec.title", &[("len", F::from(f2(l))), ("unit", F::from(units))]));
    let sub = esc(t(
        "sx.su914.sec.areas",
        &[
            ("cut", F::from(f2(sec.get("cut").and_then(Value::as_f64).unwrap_or(0.0)))),
            ("fill", F::from(f2(sec.get("fill").and_then(Value::as_f64).unwrap_or(0.0)))),
            ("unit", F::from(format!("{units}²"))),
        ],
    ));
    let mut marks = String::new();
    let mks = crate::js::arr(sec.get("marks"));
    if mks.len() > 2 {
        for p in mks.iter().skip(1).take(mks.len() - 2) {
            let o = p.get("o").and_then(Value::as_f64).unwrap_or(0.0);
            marks.push_str(&format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#999\" stroke-dasharray=\"2 3\"/>",
                to_fixed1(x(o)),
                to_fixed1(mt),
                to_fixed1(x(o)),
                to_fixed1(height - mb)
            ));
        }
    }
    let extra_svg = extra.map(|f| f(kx, ky, zmin, zmax)).unwrap_or_default();
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\" style=\"max-width:100%;height:auto\" font-family=\"sans-serif\" color=\"#222\" data-free-section><rect width=\"{width}\" height=\"{height}\" fill=\"#fff\"/><text x=\"{ml}\" y=\"14\" font-size=\"13\" font-weight=\"600\" fill=\"currentColor\">{title}</text><text x=\"{ml}\" y=\"27\" font-size=\"11\" fill=\"currentColor\">{sub}</text><line x1=\"{ml}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"currentColor\"/><line x1=\"{ml}\" y1=\"{mt}\" x2=\"{ml}\" y2=\"{}\" stroke=\"currentColor\"/>{ticks}{zticks}{shade}<path d=\"{}\" fill=\"none\" stroke=\"#222\" stroke-width=\"1.6\"/>{}<path d=\"{}\" fill=\"none\" stroke=\"#2e6fb0\" stroke-width=\"1.6\" stroke-dasharray=\"6 3\"/>{marks}{extra_svg}</svg>",
        to_fixed1(height - mb),
        to_fixed1(width - mr),
        to_fixed1(height - mb),
        to_fixed1(height - mb),
        path(g),
        "",
        path(d),
    )
}

fn to_fixed1(v: f64) -> String {
    crate::js::to_fixed(v, 1)
}
