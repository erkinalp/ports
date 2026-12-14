//! Terrain from contours (`ground-surface.js`, 0.8 SU.911) as the `civil.ground` command:
//!
//! `civil.ground` {name: JSON `{level?: line}` | `{check?: lines, interval?, base?, tol?}` | `{contours?: lines,
//!   interval?, base?, simplify?, dropCrossing?, fixFlat?, maxEdge?, build?}` | `{simplify?: pts, tol?}` |
//!   `{place?: {a, b, a2, b2}}`} → reads a contour's level, lists the contour problems, builds a ground TIN from contour
//!   lines (and keeps it in the project's surface when `build` is true, one undo step), simplifies a line or gives the
//!   two-point placement.

use cc_civil::geo::{P2, P3, read_p2};
use cc_civil::ground_surface::{self as gs, ContourOpts};
use cc_civil::js::{J, arr, num_to_string, string_of, string_or_empty};
use cc_civil::tin::ZPt;
use serde_json::Value;

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(serde_json::Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.ground: {e}"))
}
fn f_of(o: Option<&Value>, k: &str, d: f64) -> f64 {
    o.and_then(|o| o.get(k)).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

/// `civil.ground`.
pub fn ground_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(line) = v.get("level") {
        cv.message = match gs::level_of(line) {
            Some(z) => format!("level {}", num_to_string(z)),
            None => "no level".to_string(),
        };
        return Ok(());
    }
    if let Some(lines) = v.get("check") {
        let lines = arr(Some(lines)).to_vec();
        let interval = f_of(Some(&v), "interval", 0.0);
        let base = f_of(Some(&v), "base", 0.0);
        let tol = f_of(Some(&v), "tol", 1e-6);
        let issues = gs::check_contours(&lines, interval, base, tol, 500);
        let mut counts: Vec<(String, usize)> = Vec::new();
        let mut lines_out: Vec<String> = Vec::new();
        for i in &issues {
            let code = string_or_empty(i.get("code"));
            match counts.iter_mut().find(|(k, _)| *k == code) {
                Some((_, n)) => *n += 1,
                None => counts.push((code.clone(), 1)),
            }
            if lines_out.len() < 20
                && let Some(o) = i.as_object()
            {
                let mut parts: Vec<String> = Vec::new();
                for (k, val) in o {
                    if k == "code" {
                        continue;
                    }
                    parts.push(format!("{k}={}", string_of(Some(val))));
                }
                lines_out.push(format!("{code}: {}", parts.join(" ")));
            }
        }
        cv.report = lines_out;
        cv.message = if counts.is_empty() {
            "contours: no problems".to_string()
        } else {
            counts.iter().map(|(c, n)| format!("{c} {n}")).collect::<Vec<_>>().join(" · ")
        };
        return Ok(());
    }
    if let Some(lines) = v.get("contours") {
        let lines = arr(Some(lines)).to_vec();
        let interval = f_of(Some(&v), "interval", 0.0);
        let base = f_of(Some(&v), "base", 0.0);
        let simplify = f_of(Some(&v), "simplify", 0.0);
        let drop_crossing = v.get("dropCrossing").and_then(Value::as_bool).unwrap_or(false);
        let fix_flat = v.get("fixFlat").and_then(Value::as_bool).unwrap_or(interval > 0.0);
        let max_edge = f_of(Some(&v), "maxEdge", 0.0);
        let boundary: Option<Vec<P2>> = v.get("boundary").filter(|b| b.is_array()).map(|b| cc_civil::geo::read_p2s(Some(b)));
        let extra_points: Vec<ZPt> = arr(v.get("extraPoints")).iter().filter_map(gs::read_zpt).collect();
        let opts = ContourOpts { interval, base, simplify, drop_crossing, fix_flat, boundary, max_edge, extra_points };
        let g = gs::ground_from_contours(&lines, &opts)?;
        let tris = g.ground.built.surface.as_ref().map_or(0, |s| s.n_t);
        let pts = g.ground.built.surface.as_ref().map_or(0, |s| s.x.len());
        cv.report = g.issues.iter().take(20).map(|i| format!("{}: a={}", string_or_empty(i.get("code")), string_of(i.get("a")))).collect();
        if v.get("build").and_then(Value::as_bool).unwrap_or(false)
            && let Some(surf) = g.ground.built.surface.as_ref()
        {
            let (tp, tf) = surf.to_faces();
            let tin = serde_json::json!({
                "pts": tp.j(),
                "faces": tf.iter().map(|f| serde_json::json!([f[0], f[1], f[2]])).collect::<Vec<_>>(),
            });
            cv.project.set_tin("Terrain from contours", tin, None);
            cv.message = format!(
                "terrain from contours: {} contour(s), {} dropped, {} issue(s), {} triangles ({pts} points) kept in the project",
                g.used.len(),
                g.dropped.len(),
                g.issues.len(),
                tris
            );
        } else {
            cv.message = format!(
                "terrain from contours: {} contour(s), {} dropped, {} issue(s), {} triangles",
                g.used.len(),
                g.dropped.len(),
                g.issues.len(),
                tris
            );
        }
        return Ok(());
    }
    if let Some(pts) = v.get("simplify") {
        let pts: Vec<P3> = arr(Some(pts)).iter().map(|p| cc_civil::geo::read_p3(p)).collect();
        let tol = f_of(Some(&v), "tol", 0.0);
        let out = gs::simplify_line(&pts, tol);
        cv.message = format!("{} point(s) → {} point(s)", pts.len(), out.len());
        return Ok(());
    }
    if let Some(p) = v.get("place") {
        let a = read_p2(p.get("a").unwrap_or(&Value::Null));
        let b = read_p2(p.get("b").unwrap_or(&Value::Null));
        let a2 = read_p2(p.get("a2").unwrap_or(&Value::Null));
        let b2 = read_p2(p.get("b2").unwrap_or(&Value::Null));
        cv.message = match gs::place_by_two_points(a, b, a2, b2) {
            Some(pl) => {
                format!("k={} rot={} tx={} ty={}", num_to_string(pl.k), num_to_string(pl.rot), num_to_string(pl.tx), num_to_string(pl.ty))
            }
            None => "civil.ground: the picked points are the same".to_string(),
        };
        return Ok(());
    }
    cv.message = "civil.ground: {level, check, contours, simplify, place}".to_string();
    Ok(())
}
