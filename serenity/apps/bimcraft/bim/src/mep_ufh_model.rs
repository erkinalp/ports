//! Underfloor heating loops in the model (`app/mep/ufh-model.js`, FX.889) — the reading half and the sizes: the
//! `CadCraft_UfhLoop` property set a loop carries (its points in plan mm, its manifold and outlet, its settings and
//! figures), the pipe sizes offered, their marks and the defaults the manifold's Properties start from.
//!
//! A loop is one element, never a run of segments and elbows: IfcPipeSegment .FLEXIBLESEGMENT. (IFC2X3 IfcFlowSegment),
//! ObjectType "Underfloor heating loop", its body one IfcSweptDiskSolid along the whole pipe, two ports connected to the
//! manifold's flow-n and return-n. The planning and placing half (`ufhAreas`, `planUnderfloor`, `placeLoops`,
//! `removeLoops`, `loopSchedule`) waits on the model helpers `ufh-model.js` imports (model-slabs `storeyLoops`,
//! model-rooms `loopAt`, model-walls `wallOutlines`, model-openings, model-columns, model-levels, slab-openings,
//! room-bounds), none of which are ported yet.
//!
//! No heat output, flow, pressure drop or balancing is worked out, and no standard is checked: the settings are the
//! person's own.

use std::collections::HashMap;

use serde_json::Value as J;

use crate::api::R;
use crate::wapi::P;
use crate::draw::writer::W;
use crate::js::round;

/// The property set a loop carries (`UFH_PSET`).
pub const UFH_PSET: &str = "CadCraft_UfhLoop";

/// Pipe sizes offered: plain outside diameter × wall in mm, and the PEX (copper tube sizes, SDR 9) rows of `mep_pipes`.
pub const UFH_SIZES: [&str; 6] = ["16x2", "17x2", "20x2", "pex-3/8", "pex-1/2", "pex-3/4"];

/// `pipeOfSize(key)`: the outside diameter and wall (mm) of a size key; None when the key is not one.
pub fn pipe_of_size(key: &str) -> Option<(f64, f64)> {
    // /^(\d+)x(\d+(?:\.\d+)?)$/
    if let Some((a, b)) = key.split_once('x') {
        let da = !a.is_empty() && a.chars().all(|c| c.is_ascii_digit());
        let mut parts = b.split('.');
        let b1 = parts.next().unwrap_or("");
        let b2 = parts.next();
        let ok_b = !b1.is_empty()
            && b1.chars().all(|c| c.is_ascii_digit())
            && parts.next().is_none()
            && match b2 {
                None => true,
                Some(f) => !f.is_empty() && f.chars().all(|c| c.is_ascii_digit()),
            };
        if da && ok_b {
            let od = a.parse::<f64>().unwrap_or(f64::NAN);
            let wall = b.parse::<f64>().unwrap_or(f64::NAN);
            return Some((od, wall));
        }
    }
    if let Some(rest) = key.strip_prefix("pex-") {
        return crate::mep_pipes::pipe_size("pex", "SDR9", rest, None).map(|p| (p.od * 25.4, p.wall * 25.4));
    }
    None
}

/// `sizeText(key)`: a size's mark — `PEX 1/2"` for the PEX rows, `16 × 2 mm` for the plain ones.
pub fn size_text(key: &str) -> String {
    if let Some(rest) = key.strip_prefix("pex-") {
        return format!("PEX {rest}\"");
    }
    format!("{} mm", key.replacen('x', " × ", 1))
}

/// The defaults, editable in the manifold's Properties: bend radius 5 × the outside diameter.
#[derive(Debug, Clone, PartialEq)]
pub struct UfhDefaults {
    pub size: &'static str,
    pub spacing: f64,
    pub clearance: f64,
    pub radius: f64,
    pub max_length: f64,
    pub z: f64,
    pub pattern: &'static str,
}

/// `ufhDefaults(units)`: the defaults of a project (an inch project takes the PEX half-inch and inch figures).
pub fn ufh_defaults(units: &str) -> UfhDefaults {
    let imperial = !matches!(units, "mm" | "m" | "cm");
    let size = if imperial { "pex-1/2" } else { "16x2" };
    let od = pipe_of_size(size).map(|(od, _)| od).unwrap_or(0.0);
    UfhDefaults {
        size,
        spacing: if imperial { 203.2 } else { 200.0 },
        clearance: if imperial { 101.6 } else { 100.0 },
        radius: round(od * 5.0 * 10.0) / 10.0,
        max_length: if imperial { 91440.0 } else { 100000.0 },
        z: if imperial { 38.1 } else { 40.0 },
        pattern: "meander",
    }
}

fn read_json(s: &str) -> Option<J> {
    serde_json::from_str::<J>(s).ok()
}

fn ok_points(p: &J) -> Option<Vec<[f64; 3]>> {
    let arr = p.as_array()?;
    if arr.len() < 2 || arr.len() > 20000 {
        return None;
    }
    let mut out: Vec<[f64; 3]> = Vec::with_capacity(arr.len());
    for q in arr {
        let a = q.as_array()?;
        if a.len() != 3 {
            return None;
        }
        let mut v = [0.0_f64; 3];
        for (i, x) in a.iter().enumerate() {
            let n = x.as_f64()?;
            if !n.is_finite() || n.abs() >= 1e8 {
                return None;
            }
            v[i] = n;
        }
        out.push(v);
    }
    Some(out)
}

/// A loop read from the model (`readLoops`'s row).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UfhLoop {
    pub id: cc_io_ifc::model::Id,
    pub guid: String,
    pub storey: Option<cc_io_ifc::model::Id>,
    /// plan mm
    pub points: Vec<[f64; 3]>,
    pub manifold: String,
    pub outlet: f64,
    pub number: f64,
    pub room: String,
    pub room_name: String,
    pub area: f64,
    pub spacing: f64,
    pub size: String,
    pub radius: f64,
    pub length: f64,
    pub clearance: f64,
    pub max_length: f64,
    pub pattern: String,
    pub covered: f64,
}

fn pnum(ps: &HashMap<String, P>, k: &str) -> f64 {
    let v = ps.get(k).map(|p| p.number()).unwrap_or(f64::NAN);
    if v.is_finite() && v != 0.0 { v } else { 0.0 }
}

fn pstr(ps: &HashMap<String, P>, k: &str) -> String {
    ps.get(k).map(|p| p.string()).unwrap_or_default()
}

/// `readLoops(w)`: every loop in the model (the elements carrying `CadCraft_UfhLoop` with a valid PointsMm), sorted by
/// manifold then outlet.
pub fn read_loops(w: &mut W) -> R<Vec<UfhLoop>> {
    let list = if w.v4 { w.ids("IFCPIPESEGMENT") } else { w.ids("IFCFLOWSEGMENT") };
    let mut out: Vec<UfhLoop> = Vec::new();
    let mut so: Option<HashMap<u64, cc_io_ifc::model::Id>> = None;
    for id in list {
        let Some(ps) = w.read_pset(id, UFH_PSET)? else { continue };
        let Some(points) = read_json(&pstr(&ps, "PointsMm")).and_then(|p| ok_points(&p)) else { continue };
        if so.is_none() {
            so = Some(w.storey_of()?);
        }
        let storey = so.as_ref().and_then(|m| m.get(&cc_io_ifc::model::id_key(id)).copied());
        let guid =
            w.line(id)?.map(|l| if l.a("GlobalId").truthy() { l.a("GlobalId").val().string() } else { String::new() }).unwrap_or_default();
        out.push(UfhLoop {
            id,
            guid,
            storey,
            points,
            manifold: pstr(&ps, "Manifold"),
            outlet: pnum(&ps, "Outlet"),
            number: pnum(&ps, "Number"),
            room: pstr(&ps, "Room"),
            room_name: pstr(&ps, "RoomName"),
            area: pnum(&ps, "AreaM2"),
            spacing: pnum(&ps, "SpacingMm"),
            size: pstr(&ps, "PipeSize"),
            radius: pnum(&ps, "BendRadiusMm"),
            length: pnum(&ps, "LengthMm"),
            clearance: pnum(&ps, "ClearanceMm"),
            max_length: pnum(&ps, "MaxLengthMm"),
            pattern: pstr(&ps, "Pattern"),
            covered: pnum(&ps, "CoveredShare"),
        });
    }
    out.sort_by(|a, b| {
        crate::js::locale_cmp(&a.manifold, &b.manifold).then(a.outlet.partial_cmp(&b.outlet).unwrap_or(std::cmp::Ordering::Equal))
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    #[test]
    fn ufh_sizes_defaults_and_read_loops_as_the_js() {
        // pipeOfSize: plain OD×wall and the PEX rows (inches × 25.4)
        assert_eq!(pipe_of_size("16x2"), Some((16.0, 2.0)));
        assert_eq!(pipe_of_size("17x2"), Some((17.0, 2.0)));
        assert_eq!(pipe_of_size("20x2.5"), Some((20.0, 2.5)));
        let pex = crate::mep_pipes::pipe_size("pex", "SDR9", "1/2", None).unwrap();
        let (od, wall) = pipe_of_size("pex-1/2").unwrap();
        close(od, pex.od * 25.4);
        close(wall, pex.wall * 25.4);
        assert_eq!(pipe_of_size("pex-9"), None);
        assert_eq!(pipe_of_size("bogus"), None);
        assert_eq!(pipe_of_size("16x"), None);
        assert_eq!(UFH_SIZES, ["16x2", "17x2", "20x2", "pex-3/8", "pex-1/2", "pex-3/4"]);
        // sizeText
        assert_eq!(size_text("16x2"), "16 × 2 mm");
        assert_eq!(size_text("pex-1/2"), "PEX 1/2\"");
        // the defaults: metric and an inch project
        let m = ufh_defaults("mm");
        assert_eq!(
            (m.size, m.spacing, m.clearance, m.radius, m.max_length, m.z, m.pattern),
            ("16x2", 200.0, 100.0, 80.0, 100000.0, 40.0, "meander")
        );
        let i = ufh_defaults("in");
        assert_eq!((i.size, i.spacing, i.clearance, i.max_length, i.z, i.pattern), ("pex-1/2", 203.2, 101.6, 91440.0, 38.1, "meander"));
        close(i.radius, round(pex.od * 25.4 * 5.0 * 10.0) / 10.0);
        assert_eq!(ufh_defaults("m").size, "16x2");
        assert_eq!(ufh_defaults("cm").spacing, 200.0);

        // readLoops on the sample model: loops carrying CadCraft_UfhLoop, sorted by manifold then outlet; a loop whose
        // points do not parse is skipped
        use crate::draw::editor::Editor;
        use crate::wapi::JV;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let st_lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href();
        let mk_loop = |w: &mut W, points: &str, manifold: &str, outlet: f64, number: f64, room_name: &str| -> u64 {
            let lp = w.place_at(st_lp, 1000.0, 2000.0, 0.0, 0.0).unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            let nm = w.l("UFH loop");
            let id = w
                .make("IFCPIPESEGMENT", vec![g, oh, nm, JV::Null, JV::Null, JV::H(lp), JV::Null, JV::Null, JV::e("FLEXIBLESEGMENT")])
                .unwrap();
            let rows: Vec<(String, String, P)> = vec![
                ("PointsMm".into(), "IFCTEXT".into(), P::s(points)),
                ("Manifold".into(), "IFCLABEL".into(), P::s(manifold)),
                ("Outlet".into(), "IFCINTEGER".into(), P::Num(outlet)),
                ("Number".into(), "IFCINTEGER".into(), P::Num(number)),
                ("Room".into(), "IFCLABEL".into(), P::s("r1")),
                ("RoomName".into(), "IFCLABEL".into(), P::s(room_name)),
                ("AreaM2".into(), "IFCREAL".into(), P::Num(12.5)),
                ("SpacingMm".into(), "IFCREAL".into(), P::Num(200.0)),
                ("PipeSize".into(), "IFCLABEL".into(), P::s("16x2")),
                ("BendRadiusMm".into(), "IFCREAL".into(), P::Num(800.0)),
                ("LengthMm".into(), "IFCREAL".into(), P::Num(5400.0)),
                ("ClearanceMm".into(), "IFCREAL".into(), P::Num(100.0)),
                ("MaxLengthMm".into(), "IFCREAL".into(), P::Num(100000.0)),
                ("Pattern".into(), "IFCLABEL".into(), P::s("meander")),
                ("CoveredShare".into(), "IFCREAL".into(), P::Num(0.95)),
            ];
            w.upsert_pset(id, UFH_PSET, &rows).unwrap();
            w.contain(id, storey).unwrap();
            id as u64
        };
        let a = mk_loop(&mut w, "[[0,0,0],[1000,0,0],[1000,500,0]]", "ZZ", 1.0, 3.0, "Hall");
        let b = mk_loop(&mut w, "[[0,0,0],[500,0,0]]", "AA", 2.0, 2.0, "Kitchen");
        let c = mk_loop(&mut w, "[[0,0,0],[200,0,0]]", "AA", 1.0, 1.0, "Bath");
        let _bad = mk_loop(&mut w, "[[0,0]]", "AA", 3.0, 9.0, "Bad");
        let loops = read_loops(&mut w).unwrap();
        assert_eq!(loops.len(), 3, "{:?}", loops.iter().map(|l| l.number).collect::<Vec<_>>());
        let nums: Vec<f64> = loops.iter().map(|l| l.number).collect();
        assert_eq!(nums, vec![1.0, 2.0, 3.0], "sorted by manifold then outlet (AA/1, AA/2, ZZ/1)");
        let first = &loops[0];
        assert_eq!(first.id as u64, c);
        assert_eq!((first.manifold.as_str(), first.outlet, first.room_name.as_str()), ("AA", 1.0, "Bath"));
        assert_eq!(first.storey, Some(storey));
        assert_eq!(first.points, vec![[0.0, 0.0, 0.0], [200.0, 0.0, 0.0]]);
        let guid = w.line(first.id).unwrap().unwrap().a("GlobalId").val().string();
        assert_eq!(first.guid, guid);
        close(first.area, 12.5);
        close(first.length, 5400.0);
        assert_eq!((first.size.as_str(), first.pattern.as_str(), first.room.as_str()), ("16x2", "meander", "r1"));
        close(first.radius, 800.0);
        close(first.covered, 0.95);
        close(first.max_length, 100000.0);
        let last = &loops[2];
        assert_eq!(last.id as u64, a);
        assert_eq!(last.points.len(), 3);
        let _ = b;
    }
}
