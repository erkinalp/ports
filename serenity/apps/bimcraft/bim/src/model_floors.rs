//! model-floors.js (read half) — floors and slabs of any shape (0.6 DF.18, session `bim-draw`): an outline drawn by hand,
//! with openings cut in it. A drawn floor is an IfcSlab (.FLOOR., .LANDING. or .ROOF.) contained in its level, placed at
//! the level; its `CadCraft_DrawnFloor` pset carries `Points` "x,y;…" (file units), `Kind` wood | concrete, `Use`
//! floor | landing | roof, `Thickness`, `Offset` and optional `TypeKey`. Each opening is an IfcOpeningElement voiding the
//! slab (`IfcRelVoidsElement`) with `CadCraft_FloorOpening.Points`. Ported: `polyProblem`, `inside`, `readDrawnFloors`
//! (the frame and raised/sunk-area halves wait with floor-frame.js and floor-areas.js). No DOM (the JavaScript 0.14.0
//! `app/model-floors.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use cc_io_ifc::model::{Id, id_key};

use crate::api::R;
use crate::arch_rooms::area;
use crate::draw::writer::W;
use crate::js::str_num;

pub const DRAWN_PSET: &str = "CadCraft_DrawnFloor";
pub const OPENING_PSET: &str = "CadCraft_FloorOpening";
pub const AREA_PSET: &str = "CadCraft_FloorArea";
pub const MAX_OPENINGS: usize = 2000;

/// A drawn floor's opening (an IfcOpeningElement voiding the slab).
#[derive(Debug, Clone, PartialEq)]
pub struct FloorOpening {
    pub id: Id,
    pub guid: String,
    pub points: Vec<[f64; 2]>,
}

/// A drawn floor as read from the file (mm in the storey's axes).
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnFloor {
    pub id: Id,
    pub guid: String,
    pub storey: Option<Id>,
    pub points: Vec<[f64; 2]>,
    pub kind: String,
    pub use_: String,
    pub thickness: f64,
    pub offset: f64,
    pub area: f64,
    pub openings: Vec<FloorOpening>,
    pub type_key: String,
}

fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

fn crosses(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| sign((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]));
    o(a, b, c) * o(a, b, d) < 0.0 && o(c, d, a) * o(c, d, b) < 0.0
}

fn self_crossing(p: &[[f64; 2]]) -> bool {
    let n = p.len();
    for i in 0..n {
        for j in (i + 1)..n {
            if j - i <= 1 || (i == 0 && j == n - 1) {
                continue;
            }
            if crosses(p[i], p[(i + 1) % n], p[j], p[(j + 1) % n]) {
                return true;
            }
        }
    }
    false
}

/// `polyProblem(points)`: a catalog key when the outline is not usable (`model.err.fl.shape`), else None.
pub fn poly_problem(points: Option<&[[f64; 2]]>) -> Option<&'static str> {
    let Some(p) = points else { return Some("model.err.fl.shape") };
    if p.len() < 3 || self_crossing(p) || area(p).abs() < 10000.0 {
        return Some("model.err.fl.shape");
    }
    None
}

fn in_poly(p: [f64; 2], poly: &[[f64; 2]]) -> bool {
    let mut c = false;
    let mut j = poly.len().saturating_sub(1);
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[j];
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

/// `inside(poly, hole)`: every corner of `hole` inside `poly` and no edges crossing.
pub fn inside(poly: &[[f64; 2]], hole: &[[f64; 2]]) -> bool {
    if hole.len() < 3 || poly.len() < 3 {
        return false;
    }
    if !hole.iter().all(|q| in_poly(*q, poly)) {
        return false;
    }
    for i in 0..hole.len() {
        for j in 0..poly.len() {
            if crosses(hole[i], hole[(i + 1) % hole.len()], poly[j], poly[(j + 1) % poly.len()]) {
                return false;
            }
        }
    }
    true
}

/// `ptsOf(s)`: "x,y;x,y;…" → [[x, y]] (file units; non-finite or malformed pairs dropped).
pub fn pts_of(s: Option<&str>) -> Vec<[f64; 2]> {
    let text = s.unwrap_or("");
    let mut out = Vec::new();
    for part in text.split(';') {
        let v: Vec<f64> = part.split(',').map(str_num).collect();
        if v.len() == 2 && v.iter().all(|x| x.is_finite()) {
            out.push([v[0], v[1]]);
        }
    }
    out
}

/// `ptsText(p)`: [[x, y]] → "x,y;…" (`round(v, 3)`).
pub fn pts_text(p: &[[f64; 2]]) -> String {
    p.iter()
        .map(|q| {
            format!(
                "{},{}",
                crate::js::num_str(crate::draw::writer::round_d(q[0], 3)),
                crate::js::num_str(crate::draw::writer::round_d(q[1], 3))
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// `useOf(u)`: floor | landing | roof (anything else is floor).
pub fn use_of(u: Option<&str>) -> String {
    match u {
        Some("landing") => "landing".into(),
        Some("roof") => "roof".into(),
        _ => "floor".into(),
    }
}

fn pnum(ps: &std::collections::HashMap<String, crate::wapi::P>, k: &str) -> f64 {
    ps.get(k).map(|p| p.number()).unwrap_or(f64::NAN)
}

/// `readDrawnFloors(w, storey?)`: the drawn floors (optionally of one storey), with their openings.
pub fn read_drawn_floors(w: &mut W<'_>, storey: Option<Id>) -> R<Vec<DrawnFloor>> {
    let list = w.ids("IFCSLAB");
    let so = w.storey_of()?;
    let hi = w.host_index()?;
    let unit = w.unit_mm;
    let mut out = Vec::new();
    for id in list {
        let Some(ps) = w.read_pset(id, DRAWN_PSET)? else { continue };
        let st = so.get(&id_key(id)).copied();
        if let Some(storey) = storey {
            if st != Some(storey) {
                continue;
            }
        }
        let guid = w.line(id)?.map(|l| l.a("GlobalId").text_or_empty()).unwrap_or_default();
        let points: Vec<[f64; 2]> =
            pts_of(ps.get("Points").map(|p| p.string()).as_deref()).into_iter().map(|q| [q[0] * unit, q[1] * unit]).collect();
        let mut openings = Vec::new();
        if let Some(voids) = hi.voids.get(&id_key(id)) {
            for &oid in voids {
                if openings.len() >= MAX_OPENINGS {
                    break;
                }
                let ops = w.read_pset(oid, OPENING_PSET)?;
                let opt = ops.and_then(|m| m.get("Points").map(|p| p.string()));
                let pts: Vec<[f64; 2]> = pts_of(opt.as_deref()).into_iter().map(|q| [q[0] * unit, q[1] * unit]).collect();
                if pts.len() < 3 {
                    continue;
                }
                let og = w.line(oid)?.map(|l| l.a("GlobalId").text_or_empty()).unwrap_or_default();
                openings.push(FloorOpening { id: oid, guid: og, points: pts });
            }
        }
        let kind = match ps.get("Kind").map(|p| p.string()) {
            Some(k) if k == "concrete" => "concrete".to_string(),
            _ => "wood".to_string(),
        };
        let use_ = use_of(ps.get("Use").map(|p| p.string()).as_deref());
        let thickness = pnum(&ps, "Thickness") * unit;
        let offset = match ps.get("Offset").map(|p| p.number()) {
            Some(n) if n != 0.0 && !n.is_nan() => n * unit,
            _ => 0.0,
        };
        let type_key = ps.get("TypeKey").map(|p| if p.truthy() { p.string() } else { String::new() }).unwrap_or_default();
        let floor_area = area(&points).abs();
        out.push(DrawnFloor { id, guid, storey: st, points, kind, use_, thickness, offset, area: floor_area, openings, type_key });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poly_problem_inside_and_points_match_the_js() {
        let sq = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]];
        let hole = [[1000.0, 1000.0], [2000.0, 1000.0], [2000.0, 2000.0], [1000.0, 2000.0]];
        // Node oracle values from app/model-floors.js (2026-12-21).
        assert_eq!(poly_problem(Some(&[[0.0, 0.0], [1000.0, 0.0], [0.0, 1000.0]])), None);
        assert_eq!(poly_problem(Some(&[[0.0, 0.0], [1000.0, 0.0]])), Some("model.err.fl.shape"));
        assert_eq!(poly_problem(Some(&[[0.0, 0.0], [1000.0, 1000.0], [1000.0, 0.0], [0.0, 1000.0]])), Some("model.err.fl.shape"));
        assert_eq!(poly_problem(Some(&[[0.0, 0.0], [50.0, 0.0], [0.0, 50.0]])), Some("model.err.fl.shape"));
        assert_eq!(poly_problem(Some(&sq)), None);
        assert_eq!(poly_problem(None), Some("model.err.fl.shape"));
        assert!(inside(&sq, &hole));
        assert!(!inside(&sq, &[[3000.0, 1000.0], [4500.0, 1000.0], [4500.0, 2000.0], [3000.0, 2000.0]]));
        assert!(!inside(&sq, &[[3500.0, 1000.0], [4500.0, 1000.0], [4500.0, 2000.0], [3500.0, 2000.0]]));
        assert!(!inside(&sq, &[[3800.0, 500.0], [4200.0, 500.0], [4200.0, 2500.0], [3800.0, 2500.0]]));
        assert!(!inside(&hole, &sq));
        // point text: file units in, file units out (2 coordinates, malformed dropped)
        let pts = pts_of(Some("0,0;10.5,20;bad,1;1,2,3;"));
        assert_eq!(pts, vec![[0.0, 0.0], [10.5, 20.0]]);
        assert_eq!(pts_text(&pts), "0,0;10.5,20");
        assert_eq!(use_of(Some("landing")), "landing");
        assert_eq!(use_of(Some("roof")), "roof");
        assert_eq!(use_of(Some("other")), "floor");
    }
}
