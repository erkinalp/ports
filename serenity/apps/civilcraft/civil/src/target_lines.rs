//! target-lines.js (0.13.2 #2598): alignments and offset alignments as corridor targets — a target's 3D line (its plan
//! from the alignment, its elevation from the design profile; z = `$NaN` where it has none), the chord length and the
//! ids a corridor's targets name.

use crate::alignment::Alignment;
use crate::offset_alignment::OffsetAlignment;
use crate::profile::Profile;
use serde_json::{Value, json};

/// The longest chord of a drawn alignment line: 10 ft / 3 m, and never more than ~4000 points.
pub fn seg_of(len: f64, units: &str) -> f64 {
    let base = if units == "m" { 3.0 } else { 10.0 };
    crate::js::max(base, len / 4000.0)
}

/// `alignmentLine(al, prof, units)` → `[{x, y, z}]`, z = NaN (`$NaN`) where the profile has no elevation or there is
/// none. `None` when the alignment is not ok.
pub fn alignment_line(al: &Alignment, prof: Option<&Profile>, units: &str) -> Option<Vec<Value>> {
    if !al.ok() {
        return None;
    }
    let pl = al.polyline(seg_of(al.end - al.start, units), std::f64::consts::PI / 360.0);
    let pr = prof.filter(|p| p.ok());
    Some(
        pl.iter()
            .map(|(x, y, sta)| {
                let z = pr.and_then(|p| p.elevation_at(*sta)).unwrap_or(f64::NAN);
                json!({ "x": crate::js::jnum(*x), "y": crate::js::jnum(*y), "z": crate::js::jnum(z) })
            })
            .collect(),
    )
}

/// `offsetLine(oa, units)` → `[{x, y, z}]` from the offset alignment's own line and elevation (z = NaN where none).
pub fn offset_line(oa: &OffsetAlignment, units: &str) -> Option<Vec<Value>> {
    if !oa.ok() {
        return None;
    }
    let pl = oa.polyline(seg_of(oa.end - oa.start, units), std::f64::consts::PI / 360.0);
    Some(
        pl.iter()
            .map(|p| {
                let x = p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let y = p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let sta = p.get("sta").and_then(Value::as_f64).unwrap_or(f64::NAN);
                let z = oa.elevation_at(sta).unwrap_or(f64::NAN);
                json!({ "x": crate::js::jnum(x), "y": crate::js::jnum(y), "z": crate::js::jnum(z) })
            })
            .collect(),
    )
}

/// `targetIds(c)`: the alignment and offset alignment ids a corridor's targets (its WL.25 list and its templates' point
/// targets) name, in first-seen order.
pub fn target_ids(c: Option<&Value>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let mut see = |f: Option<&Value>| {
        let Some(f) = f else { return };
        let kind = f.get("kind").and_then(Value::as_str).unwrap_or("");
        if (kind == "alignment" || kind == "offset")
            && let Some(id) = f.get("id").and_then(Value::as_str)
            && !ids.iter().any(|x| x == id)
        {
            ids.push(id.to_string());
        }
    };
    for g in crate::js::arr(c.and_then(|x| x.get("targets"))) {
        see(g.get("from"));
    }
    for r in crate::js::arr(c.and_then(|x| x.get("regions"))) {
        for side in ["L", "R"] {
            let sd = r.get(side);
            let uses = crate::js::arr(sd.and_then(|x| x.get("uses")))
                .iter()
                .chain(sd.and_then(|x| x.get("end")).filter(|e| e.is_object()).into_iter());
            for u in uses {
                if let Some(ts) = u.get("targets").and_then(Value::as_object) {
                    for f in ts.values() {
                        see(Some(f));
                    }
                }
            }
        }
    }
    ids
}

/// target-lines.js `segDist(pts, p)`: the smallest distance from the point `(px, py)` to the plan polyline `pts`.
pub fn seg_dist(pts: &[(f64, f64)], px: f64, py: f64) -> f64 {
    let mut d = f64::INFINITY;
    for i in 1..pts.len() {
        let (Some(a), Some(b)) = (pts.get(i - 1), pts.get(i)) else { continue };
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx * dx + dy * dy;
        let u = if l != 0.0 { crate::js::max(0.0, crate::js::min(1.0, ((px - a.0) * dx + (py - a.1) * dy) / l)) } else { 0.0 };
        let dd = (px - a.0 - dx * u).hypot(py - a.1 - dy * u);
        d = crate::js::min(d, dd);
    }
    d
}

/// `take(d, rec)`: the nearer record within `tol` (`{ ...rec, d }`).
fn take(d: f64, rec: Value, tol: f64, best: &mut Option<(f64, Value)>) {
    if d <= tol && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
        let mut o = rec.as_object().cloned().unwrap_or_default();
        o.insert("d".into(), crate::js::jnum(d));
        *best = Some((d, Value::Object(o)));
    }
}

/// `targetNear(project, w, tol, { kinds })`: the nearest feature line, alignment or offset alignment within `tol` of the
/// world point `(wx, wy)` (the one a click meant) → `{ from, name, what, d } | null`.
pub fn target_near(project: &mut crate::project::Project, wx: f64, wy: f64, tol: f64, kinds: Option<&[&str]>) -> Option<Value> {
    if !wx.is_finite() || !wy.is_finite() || !(tol > 0.0) {
        return None;
    }
    let kinds = kinds.unwrap_or(&["feature", "alignment", "offset"]);
    let mut best: Option<(f64, Value)> = None;
    if kinds.contains(&"feature") {
        let fvals = crate::js::arr(project.state.get("features")).to_vec();
        let feats = project.features();
        for (fv, f) in fvals.iter().zip(feats.iter()) {
            if f.pts.is_empty() {
                continue;
            }
            let pts: Vec<(f64, f64)> = if f.pts.len() > 1 {
                crate::featureline::flatten_feature(f).into_iter().map(|q| (q.x, q.y)).collect()
            } else {
                vec![(f.pts[0].x, f.pts[0].y), (f.pts[0].x, f.pts[0].y)]
            };
            let d = seg_dist(&pts, wx, wy);
            let rec = json!({ "from": { "kind": "feature", "id": crate::js::string_or_empty(fv.get("id")) },
                "name": crate::js::string_or_empty(fv.get("name")), "what": "feature" });
            take(d, rec, tol, &mut best);
        }
    }
    if kinds.contains(&"alignment") {
        let vals = crate::js::arr(project.state.get("alignments")).to_vec();
        for a in &vals {
            let al = project.alignment(a);
            if !al.ok() {
                continue;
            }
            let pl = al.polyline(f64::INFINITY, std::f64::consts::PI / 90.0);
            let pts: Vec<(f64, f64)> = pl.iter().map(|(x, y, _)| (*x, *y)).collect();
            let d = seg_dist(&pts, wx, wy);
            let rec = json!({ "from": { "kind": "alignment", "id": crate::js::string_or_empty(a.get("id")) },
                "name": crate::js::string_or_empty(a.get("name")), "what": "alignment" });
            take(d, rec, tol, &mut best);
        }
    }
    if kinds.contains(&"offset") {
        let recs = crate::js::arr(project.state.get("offsetAlignments")).to_vec();
        let als = crate::js::arr(project.state.get("alignments")).to_vec();
        let parents: Vec<(String, std::sync::Arc<Alignment>, std::sync::Arc<Profile>)> =
            als.iter().map(|a| (crate::js::string_of(a.get("id")), project.alignment(a), project.design_profile(a))).collect();
        for o in &recs {
            let parent_id = o.get("parent").and_then(Value::as_str).unwrap_or("");
            let Some((_, al, pr)) = parents.iter().find(|(id, _, _)| id == parent_id) else { continue };
            let oa = crate::offset_alignment::build_offset_alignment(o, Some(al), Some(pr.as_ref()));
            if !oa.ok() {
                continue;
            }
            let pl = oa.polyline(f64::INFINITY, std::f64::consts::PI / 90.0);
            let pts: Vec<(f64, f64)> = pl.iter().filter_map(|p| Some((p.get("x")?.as_f64()?, p.get("y")?.as_f64()?))).collect();
            let d = seg_dist(&pts, wx, wy);
            let rec = json!({ "from": { "kind": "offset", "id": crate::js::string_or_empty(o.get("id")) },
                "name": crate::js::string_or_empty(o.get("name")), "what": "offset" });
            take(d, rec, tol, &mut best);
        }
    }
    best.map(|(_, v)| v)
}
