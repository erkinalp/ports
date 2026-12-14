//! House platforms and free sections (`platform.js`, `terrain-section.js`; 0.8 SU.914) as the `civil.platform` command:
//!
//! `civil.platform` {name: JSON `{depth?: {cell?, maxCells?, classes?: step}}` | `{free?: {line: [{x, y}], csv?: true, svg?: true}}`
//!   | `{plane?: {pts, at: {x, y}, z, dir, grade}}` | `{ramp?: {a, b, za, zb, width}}`} → the cut and fill map of the
//!   graded ground (its classes when asked), a free section along a line with its cut / fill areas (CSV / SVG in the
//!   report when asked), a sloped pad's heights, or a ramp pad.

use cc_civil::geo::{P2, read_p2, read_p2s};
use cc_civil::js::num_to_string;
use cc_civil::platform as pf;
use serde_json::{Map, Value};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.platform: {e}"))
}

/// `civil.platform`.
pub fn platform_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(d) = v.get("depth") {
        let eg = cv.project.eg();
        let Some(g) = eg.surface.as_ref() else { return Err("civil.platform: the project has no existing ground".into()) };
        let graded = cv.project.graded();
        let Some(design) = graded.surface.as_ref() else { return Err("civil.platform: grade a pad first (no proposed surface)".into()) };
        let cell = d.get("cell").and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(0.0);
        let max_cells = d.get("maxCells").and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(4e6);
        let regions: Vec<Vec<P2>> =
            graded.regions.iter().filter_map(|r| r.as_ref()).map(|poly| poly.iter().map(|p| P2 { x: p.x, y: p.y }).collect()).collect();
        let reg = if regions.is_empty() { None } else { Some(regions.as_slice()) };
        let m = pf::depth_map(g, design, cell, reg, None, max_cells);
        let gets = |k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let mut msg = format!(
            "cut {} · fill {} · {} cell(s) of {} · deepest cut {} · highest fill {} · dz {} … {}",
            num_to_string(gets("cut")),
            num_to_string(gets("fill")),
            m.get("cells").and_then(Value::as_array).map_or(0, Vec::len),
            num_to_string(gets("cell")),
            num_to_string(gets("maxCut")),
            num_to_string(gets("maxFill")),
            num_to_string(gets("minDz")),
            num_to_string(gets("maxDz")),
        );
        if let Some(step) = d.get("classes").and_then(Value::as_f64) {
            let cl = pf::depth_classes(&m, step);
            msg.push_str(&format!(" · {} cut / {} fill classes of {}", cl.n_cut, cl.n_fill, num_to_string(cl.step)));
        }
        cv.message = msg;
        cv.report = Vec::new();
        return Ok(());
    }
    if let Some(f) = v.get("free") {
        let eg = cv.project.eg();
        let Some(g) = eg.surface.as_ref() else { return Err("civil.platform: the project has no existing ground".into()) };
        let line: Vec<P2> = read_p2s(f.get("line")).iter().map(|p| P2 { x: p.x, y: p.y }).collect();
        if line.len() < 2 {
            return Err("civil.platform: free.line needs two or more points".into());
        }
        let graded = cv.project.graded();
        let regions: Vec<Vec<P2>> =
            graded.regions.iter().filter_map(|r| r.as_ref()).map(|poly| poly.iter().map(|p| P2 { x: p.x, y: p.y }).collect()).collect();
        let reg = if regions.is_empty() { None } else { Some(regions.as_slice()) };
        let sec = pf::free_section(g, graded.surface.as_deref(), &line, reg);
        let cut = sec.get("cut").and_then(Value::as_f64).unwrap_or(0.0);
        let fill = sec.get("fill").and_then(Value::as_f64).unwrap_or(0.0);
        let len = sec.get("length").and_then(Value::as_f64).unwrap_or(0.0);
        cv.message =
            format!("free section: length {} · cut area {} · fill area {}", num_to_string(len), num_to_string(cut), num_to_string(fill));
        let mut report: Vec<String> = Vec::new();
        if f.get("csv").and_then(Value::as_bool).unwrap_or(false) {
            report.push(pf::free_section_csv(&sec, cv.project.units()));
        }
        if f.get("svg").and_then(Value::as_bool).unwrap_or(false) {
            let vexag = f.get("vexag").and_then(Value::as_f64).unwrap_or(0.0);
            report.push(pf::free_section_svg(&sec, cv.project.units(), vexag, 900.0, 360.0));
        }
        cv.report = report;
        return Ok(());
    }
    if let Some(p) = v.get("plane") {
        let pts = crate::civilview::arr(p.get("pts")).to_vec();
        let at = read_p2(p.get("at").unwrap_or(&Value::Null));
        let z = p.get("z").and_then(Value::as_f64).ok_or("civil.platform: plane.z is required")?;
        let dir = p.get("dir").and_then(Value::as_f64).unwrap_or(0.0);
        let grade = p.get("grade").and_then(Value::as_f64).unwrap_or(0.0);
        let out = pf::plane_pad(&pts, at, z, dir, grade);
        let b = serde_json::json!(out);
        let zs: Vec<f64> = b.as_array().cloned().unwrap_or_default().iter().filter_map(|q| q.get("z").and_then(Value::as_f64)).collect();
        let lo = zs.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = zs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        cv.message = format!("plane pad: {} point(s), z {} … {}", out.len(), num_to_string(lo), num_to_string(hi));
        return Ok(());
    }
    if let Some(r) = v.get("ramp") {
        let a = read_p2(r.get("a").unwrap_or(&Value::Null));
        let b = read_p2(r.get("b").unwrap_or(&Value::Null));
        let za = r.get("za").and_then(Value::as_f64).unwrap_or(0.0);
        let zb = r.get("zb").and_then(Value::as_f64).unwrap_or(0.0);
        let width = r.get("width").and_then(Value::as_f64).unwrap_or(0.0);
        let out = pf::ramp_pad(a, b, za, zb, width);
        cv.message = if out.get("ok") == Some(&Value::Bool(true)) {
            format!(
                "ramp pad: length {} · grade {} · {} corners",
                num_to_string(out.get("length").and_then(Value::as_f64).unwrap_or(0.0)),
                num_to_string(out.get("grade").and_then(Value::as_f64).unwrap_or(0.0)),
                out.get("pts").and_then(Value::as_array).map_or(0, Vec::len)
            )
        } else {
            "ramp pad: no length or no width".to_string()
        };
        return Ok(());
    }
    cv.message = "civil.platform: {depth, free, plane, ramp}".to_string();
    Ok(())
}
