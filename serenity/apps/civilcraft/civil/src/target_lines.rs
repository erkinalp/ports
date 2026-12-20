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
