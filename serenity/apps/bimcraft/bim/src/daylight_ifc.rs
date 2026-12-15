//! daylight-bim.js — the `gatherRooms` IFC geometry walk (0.14.0 `app/daylight-bim.js`): every product's triangles via
//! `productTriangles`, IfcSpace shell areas (floor/ceiling/wall), window facing, nearest shell assignment (room →
//! window, up to NEAR away), the five-section sky angle θ through the blocking elements, roof/unassigned lists.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_arguments
)]

use std::collections::{BTreeMap, HashMap, HashSet};

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::daylight::{Areas, NEAR, SECTIONS, section_theta};
use crate::daylight_bim::{Bbox, facing, nearest_on_shell, tri_area};
use crate::draw::writer::W;
use crate::wapi::JV;

const SKIP: &str = r"^IFC(SPACE|OPENINGELEMENT|OPENINGSTANDARDCASE|ANNOTATION|GRID|VIRTUALELEMENT|SITE|BUILDINGSTOREY|BUILDING)$";
const EPS: f64 = 1e-6;

fn pstr(v: &JV) -> String {
    if v.truthy() { v.val().string() } else { String::new() }
}
fn pnum(v: &JV) -> f64 {
    if v.truthy() {
        let n = v.val().number();
        if n.is_finite() { n } else { 0.0 }
    } else {
        0.0
    }
}

/// A product's triangles in metres and its bounding box, as `gatherRooms` keeps them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Product {
    pub cls: String,
    pub tr: Vec<f64>,
    pub bbox: Bbox,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowBase {
    pub id: Id,
    pub guid: String,
    pub name: String,
    pub tag: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GatheredWindowDef {
    pub base: WindowBase,
    pub area: f64,
    /// outward horizontal unit vector [x, y]
    pub n: [f64; 2],
    /// window's outer face origin in metres
    pub origin: [f64; 3],
    /// mean sky angle θ (degrees)
    pub theta: f64,
    /// the centre section's blocked intervals (degrees)
    pub blocked: Vec<[f64; 2]>,
    pub sections: Vec<f64>,
    /// across direction [x, y]
    pub s: [f64; 2],
    pub span: [f64; 2],
    pub hz: f64,
    pub host: Option<Id>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GatheredRoomDef {
    pub id: Id,
    pub guid: String,
    pub name: String,
    pub long_name: String,
    pub storey: Option<Id>,
    /// every inside surface (floor + wall + ceiling)
    pub a: f64,
    pub areas: Areas,
    pub windows: Vec<GatheredWindowDef>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GatherResult {
    pub rooms: Vec<GatheredRoomDef>,
    pub unassigned: Vec<WindowBase>,
    pub roof: Vec<WindowBase>,
    pub skipped: usize,
    /// every product's triangles (the sky, sun, grid and energy analyses read the same geometry)
    pub prods: BTreeMap<u64, Product>,
}

impl GatherResult {
    /// The rooms in the shape `daylight()` / `daylight_csv()` take (storey id as text).
    pub fn to_gathered_rooms(&self) -> Vec<crate::daylight_bim::GatheredRoom> {
        self.rooms
            .iter()
            .map(|r| crate::daylight_bim::GatheredRoom {
                id: crate::js::num_str(r.id),
                name: r.name.clone(),
                long_name: r.long_name.clone(),
                storey: r.storey.map(crate::js::num_str).unwrap_or_default(),
                a: r.a,
                areas: r.areas,
                windows: r
                    .windows
                    .iter()
                    .map(|w| crate::daylight_bim::GatheredWindow { id: crate::js::num_str(w.base.id), area: w.area, theta: w.theta })
                    .collect(),
            })
            .collect()
    }
}

fn covered(list: &[[f64; 2]], lo: f64, hi: f64) -> (f64, Vec<[f64; 2]>) {
    let mut a: Vec<[f64; 2]> =
        list.iter().map(|iv| [iv[0].max(lo).min(iv[1]).max(lo), iv[1].min(hi).max(iv[0]).min(hi)]).filter(|iv| iv[1] > iv[0]).collect();
    a.sort_by(|p, q| p[0].partial_cmp(&q[0]).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<[f64; 2]> = Vec::new();
    for iv in a {
        if let Some(last) = out.last_mut()
            && iv[0] <= last[1] + 1e-9
        {
            last[1] = last[1].max(iv[1]);
            continue;
        }
        out.push(iv);
    }
    (out.iter().map(|iv| iv[1] - iv[0]).sum(), out)
}

fn storey_of(id: Id, inside: &HashMap<u64, Id>, parent: &HashMap<u64, Id>, storeys: &HashSet<u64>) -> Option<Id> {
    let mut s = inside.get(&(id as u64)).or_else(|| parent.get(&(id as u64))).copied();
    for _ in 0..6 {
        match s {
            Some(x) if storeys.contains(&(x as u64)) => return Some(x),
            Some(x) => s = parent.get(&(x as u64)).copied(),
            None => break,
        }
    }
    None
}

/// `gatherRooms(W, api, mid, { keep })` over the writer: rooms, unassigned, roof, skipped and the rooms in `daylight`'s shape.
pub fn gather_rooms_ifc(w: &mut W) -> R<GatherResult> {
    let unit_mm = w.unit_mm;
    let k = unit_mm / 1000.0;
    let skip_rx = regex::Regex::new(SKIP).ok();
    let storeys: HashSet<u64> = w.api.ids("IFCBUILDINGSTOREY", false).into_iter().map(|id| id as u64).collect();
    let mut inside: HashMap<u64, Id> = HashMap::new();
    for rid in w.api.ids("IFCRELCONTAINEDINSPATIALSTRUCTURE", false) {
        if let Some(r) = w.line(rid)?
            && let Some(s) = r.a("RelatingStructure").href()
        {
            for h in r.a("RelatedElements").hrefs() {
                inside.insert(h as u64, s);
            }
        }
    }
    let mut parent: HashMap<u64, Id> = HashMap::new();
    for rid in w.api.ids("IFCRELAGGREGATES", false) {
        if let Some(r) = w.line(rid)?
            && let Some(p) = r.a("RelatingObject").href()
        {
            for h in r.a("RelatedObjects").hrefs() {
                parent.insert(h as u64, p);
            }
        }
    }
    // product metadata (names, windows' overall sizes) and the ids whose triangles we read
    struct Meta {
        cls: String,
        guid: String,
        name: String,
        long_name: String,
        tag: String,
        predefined: String,
        overall_w: f64,
        overall_h: f64,
    }
    let mut meta: HashMap<u64, Meta> = HashMap::new();
    let mut prod_ids: Vec<Id> = Vec::new();
    for id in w.api.ids("IFCPRODUCT", true) {
        let Some(l) = w.line(id)? else { continue };
        let cls = l.class.to_uppercase();
        if !l.a("Representation").truthy() {
            continue;
        }
        if skip_rx.as_ref().is_some_and(|rx| rx.is_match(&cls)) && cls != "IFCSPACE" {
            continue;
        }
        meta.insert(
            id as u64,
            Meta {
                cls: cls.clone(),
                guid: pstr(l.a("GlobalId")),
                name: pstr(l.a("Name")),
                long_name: pstr(l.a("LongName")),
                tag: pstr(l.a("Tag")),
                predefined: pstr(l.a("PredefinedType")),
                overall_w: pnum(l.a("OverallWidth")),
                overall_h: pnum(l.a("OverallHeight")),
            },
        );
        prod_ids.push(id);
    }
    // every product's triangles, once
    let mut prods: BTreeMap<u64, Product> = BTreeMap::new();
    let mut skipped = 0usize;
    {
        let ops = cc_io_ifc::geo::bool_ops::ManifoldOps;
        match cc_io_ifc::geo::geometry::Geometry::new(&w.api.f, &ops) {
            Ok(mut geo) => {
                for &id in &prod_ids {
                    let (pos, idx) = crate::libitem::ifc::product_triangles(Some(&mut geo), id, unit_mm);
                    if idx.is_empty() {
                        continue;
                    }
                    let mut tr: Vec<f64> = Vec::with_capacity(idx.len() * 3);
                    for ix in idx {
                        let j = ix.max(0.0) as usize * 3;
                        let (Some(&x), Some(&y), Some(&z)) = (pos.get(j), pos.get(j + 1), pos.get(j + 2)) else { continue };
                        tr.push(x * k);
                        tr.push(y * k);
                        tr.push(z * k);
                    }
                    if tr.is_empty() {
                        continue;
                    }
                    let bbox = crate::daylight_bim::bbox_of(&tr);
                    if let Some(m) = meta.get(&(id as u64)) {
                        prods.insert(id as u64, Product { cls: m.cls.clone(), tr, bbox });
                    }
                }
            }
            Err(_) => skipped = prod_ids.len(),
        }
    }
    let spaces: Vec<(u64, &Product)> = prods.iter().filter(|(_, p)| p.cls == "IFCSPACE").map(|(id, p)| (*id, p)).collect();
    let mut rooms: Vec<GatheredRoomDef> = spaces
        .iter()
        .map(|(id, p)| {
            let Some(m) = meta.get(id) else {
                return GatheredRoomDef::default();
            };
            let mut areas = Areas::default();
            let z_mid = (p.bbox.lo[2] + p.bbox.hi[2]) / 2.0;
            let mut i = 0usize;
            while i + 8 < p.tr.len() {
                let (area, nz) = tri_area(&p.tr, i);
                if nz.abs() > 0.7 {
                    let zc = (p.tr.get(i + 2).copied().unwrap_or(0.0)
                        + p.tr.get(i + 5).copied().unwrap_or(0.0)
                        + p.tr.get(i + 8).copied().unwrap_or(0.0))
                        / 3.0;
                    if zc < z_mid {
                        areas.floor += area;
                    } else {
                        areas.ceiling += area;
                    }
                } else {
                    areas.wall += area;
                }
                i += 9;
            }
            GatheredRoomDef {
                id: *id as f64,
                guid: m.guid.clone(),
                name: m.name.clone(),
                long_name: m.long_name.clone(),
                storey: storey_of(*id as f64, &inside, &parent, &storeys),
                a: areas.floor + areas.wall + areas.ceiling,
                areas,
                windows: Vec::new(),
            }
        })
        .collect();
    let mut unassigned: Vec<WindowBase> = Vec::new();
    let mut roof: Vec<WindowBase> = Vec::new();
    let window_ids: Vec<Id> = {
        let mut seen: HashSet<u64> = HashSet::new();
        w.api.ids("IFCWINDOW", true).into_iter().filter(|id| seen.insert(*id as u64) && prods.contains_key(&(*id as u64))).collect()
    };
    let obstruct: Vec<(u64, &Product)> = prods.iter().filter(|(_, p)| p.cls != "IFCSPACE").map(|(id, p)| (*id, p)).collect();
    let hi = w.host_index()?;
    for wid in window_ids {
        let Some(p) = prods.get(&(wid as u64)) else { continue };
        let Some(m) = meta.get(&(wid as u64)) else { continue };
        let b = p.bbox;
        let c = [(b.lo[0] + b.hi[0]) / 2.0, (b.lo[1] + b.hi[1]) / 2.0, (b.lo[2] + b.hi[2]) / 2.0];
        let ext = [b.hi[0] - b.lo[0], b.hi[1] - b.lo[1], b.hi[2] - b.lo[2]];
        let base = WindowBase { id: wid, guid: m.guid.clone(), name: m.name.clone(), tag: m.tag.clone() };
        if ext[2] <= ext[0].min(ext[1]) || m.predefined == "SKYLIGHT" {
            roof.push(base);
            continue;
        }
        let face = facing(&p.tr);
        let mut best: Option<(usize, f64, f64)> = None;
        for (idx, (sid, sp)) in spaces.iter().enumerate() {
            let sb = sp.bbox;
            if c[0] < sb.lo[0] - NEAR - ext[0]
                || c[0] > sb.hi[0] + NEAR + ext[0]
                || c[1] < sb.lo[1] - NEAR - ext[1]
                || c[1] > sb.hi[1] + NEAR + ext[1]
                || c[2] < sb.lo[2] - NEAR
                || c[2] > sb.hi[2] + NEAR
            {
                continue;
            }
            let Some((d, at)) = nearest_on_shell(c, &sp.tr) else { continue };
            if d > NEAR {
                continue;
            }
            let v = [c[0] - at[0], c[1] - at[1]];
            let lv = v[0].hypot(v[1]);
            let side = if lv < 1e-4 {
                let mid = [(sb.lo[0] + sb.hi[0]) / 2.0, (sb.lo[1] + sb.hi[1]) / 2.0];
                let sgn = ((c[0] - mid[0]) * face[0] + (c[1] - mid[1]) * face[1]).signum();
                if sgn == 0.0 { 1.0 } else { sgn }
            } else {
                let cos = (v[0] * face[0] + v[1] * face[1]) / lv;
                if cos.abs() < 0.9 {
                    continue;
                }
                cos.signum()
            };
            if best.is_none_or(|(_, bd, _)| d < bd) {
                best = Some((idx, d, side));
            }
            let _ = sid;
        }
        let Some((ridx, _, side)) = best else {
            unassigned.push(base);
            continue;
        };
        let n = [face[0] * side, face[1] * side];
        let s = [n[1], -n[0]];
        let mut u_max = f64::NEG_INFINITY;
        let mut s_lo = f64::INFINITY;
        let mut s_hi = f64::NEG_INFINITY;
        let mut i = 0usize;
        while i + 2 < p.tr.len() {
            let dx = p.tr.get(i).copied().unwrap_or(0.0) - c[0];
            let dy = p.tr.get(i + 1).copied().unwrap_or(0.0) - c[1];
            u_max = u_max.max(dx * n[0] + dy * n[1]);
            let sv = dx * s[0] + dy * s[1];
            s_lo = s_lo.min(sv);
            s_hi = s_hi.max(sv);
            i += 3;
        }
        let area = if m.overall_w > 0.0 && m.overall_h > 0.0 { m.overall_w * k * m.overall_h * k } else { (s_hi - s_lo) * ext[2] };
        let origin = [c[0] + n[0] * u_max, c[1] + n[1] * u_max, c[2]];
        let host = hi.filled_by.get(&(wid as u64)).and_then(|f| hi.void_host.get(&(*f as u64))).copied();
        // what can block it: every other element (not the window, not the wall it sits in), in front of it
        let mut blocks: Vec<&Vec<f64>> = Vec::new();
        for (oid, o) in &obstruct {
            if *oid == wid as u64 || host.is_some_and(|h| h as u64 == *oid) {
                continue;
            }
            let ob = o.bbox;
            let corners = [[ob.lo[0], ob.lo[1]], [ob.hi[0], ob.lo[1]], [ob.lo[0], ob.hi[1]], [ob.hi[0], ob.hi[1]]];
            let ds: Vec<f64> = corners.iter().map(|q| (q[0] - origin[0]) * s[0] + (q[1] - origin[1]) * s[1]).collect();
            let us: Vec<f64> = corners.iter().map(|q| (q[0] - origin[0]) * n[0] + (q[1] - origin[1]) * n[1]).collect();
            let dmin = ds.iter().copied().fold(f64::INFINITY, f64::min);
            let dmax = ds.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let umax = us.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if dmin > s_hi + EPS || dmax < s_lo - EPS || umax <= EPS {
                continue;
            }
            blocks.push(&o.tr);
        }
        let mut sections: Vec<(f64, Vec<[f64; 2]>)> = Vec::new();
        for f in SECTIONS {
            let o2 = s_lo + f * (s_hi - s_lo);
            let org = [origin[0] + s[0] * o2, origin[1] + s[1] * o2, origin[2]];
            let mut all2: Vec<[f64; 2]> = Vec::new();
            for tr in &blocks {
                let st = section_theta(org, [n[0], n[1], 0.0], tr);
                all2.extend(st.blocked);
            }
            let (total, merged) = covered(&all2, 0.0, 90.0);
            sections.push(((90.0 - total).max(0.0), merged));
        }
        let theta = if sections.is_empty() { 0.0 } else { sections.iter().map(|(t, _)| *t).sum::<f64>() / sections.len() as f64 };
        let blocked = sections.get(2).map(|(_, b)| b.clone()).unwrap_or_default();
        let win = GatheredWindowDef {
            base,
            area,
            n,
            origin,
            theta,
            blocked,
            sections: sections.iter().map(|(t, _)| *t).collect(),
            s,
            span: [s_lo, s_hi],
            hz: ext[2],
            host,
        };
        if let Some(room) = rooms.get_mut(ridx) {
            room.windows.push(win);
        }
        let _ = &mut skipped;
    }
    for r in &mut rooms {
        let g: f64 = r.windows.iter().map(|w| w.area).sum();
        r.areas.glass = g.min(r.areas.wall);
        r.areas.wall -= r.areas.glass;
    }
    Ok(GatherResult { rooms, unassigned, roof, skipped, prods })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::wapi::Api;
    use std::sync::Arc;

    #[test]
    fn house_rooms_and_windows() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        let g = gather_rooms_ifc(&mut w).unwrap();
        assert_eq!(g.rooms.len(), 5);
        assert_eq!(g.skipped, 0);
        let mut wins = 0usize;
        for r in &g.rooms {
            assert!(r.a > 0.0, "{:?}", r.name);
            let sum = r.areas.floor + r.areas.wall + r.areas.ceiling + r.areas.glass;
            assert!((sum - r.a).abs() < 1e-6, "{sum} != {}", r.a);
            assert!(r.areas.glass <= r.areas.floor + r.areas.ceiling + r.areas.wall + r.areas.glass);
            for win in &r.windows {
                wins += 1;
                assert!(win.area > 0.0);
                assert!((0.0..=90.0).contains(&win.theta));
                assert_eq!(win.sections.len(), 5);
                assert!(!win.base.guid.is_empty());
            }
        }
        wins += g.unassigned.len() + g.roof.len();
        assert!(wins > 0 && wins <= 11, "{wins}");
        // a room's daylight result and CSV are usable straight from the gathered rooms
        let inputs = crate::daylight_bim::DaylightInputs::default();
        let ds = crate::daylight_bim::daylight(&g.to_gathered_rooms(), &inputs);
        assert_eq!(ds.len(), 5);
        let csv = crate::daylight_bim::daylight_csv(&ds, None, &|s| s.to_string(), "{}", &|b| b.to_string());
        assert!(csv.starts_with('\u{feff}'));
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}
