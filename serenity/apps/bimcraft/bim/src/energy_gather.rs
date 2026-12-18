//! energy-bim.js — the `gatherEnergy` ray walk (0.14.0 `app/energy-bim.js`): each room's shell triangles are cut into
//! small pieces (spacing), a ray square to each piece finds the first bounding element; just past that element's far
//! face another room means adjacent, nothing means outside (or ground for the lowest level), or an open connection.
//! Windows/doors take their overall size from the wall they sit in; each part keeps its mean outward direction.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_arguments
)]

use std::collections::BTreeSet;

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::daylight_bim::Bbox;
use crate::daylight_ifc::GatherResult;
use crate::draw::writer::W;
use crate::energy::{EnergyPart, EnergyRoom};

pub const REACH: f64 = 1.5;
pub const REACH_UP: f64 = 8.0;
const BOUND: &str = r"^IFC(WALL|WALLSTANDARDCASE|WALLELEMENTEDCASE|WINDOW|WINDOWSTANDARDCASE|DOOR|DOORSTANDARDCASE|SLAB|SLABSTANDARDCASE|SLABELEMENTEDCASE|ROOF|COVERING|CURTAINWALL|PLATE|PLATESTANDARDCASE|MEMBER|MEMBERSTANDARDCASE|COLUMN|COLUMNSTANDARDCASE|BEAM|BEAMSTANDARDCASE)$";

fn pstr(v: &crate::wapi::JV) -> String {
    if v.truthy() { v.val().string() } else { String::new() }
}

fn ray_box(o: [f64; 3], d: [f64; 3], b: &Bbox, t_max: f64) -> bool {
    let mut t0: f64 = 0.0;
    let mut t1: f64 = t_max;
    for k in 0..3 {
        if d[k].abs() < 1e-12 {
            if o[k] < b.lo[k] - 1e-9 || o[k] > b.hi[k] + 1e-9 {
                return false;
            }
            continue;
        }
        let mut a = (b.lo[k] - 1e-9 - o[k]) / d[k];
        let mut c = (b.hi[k] + 1e-9 - o[k]) / d[k];
        if a > c {
            std::mem::swap(&mut a, &mut c);
        }
        t0 = t0.max(a);
        t1 = t1.min(c);
        if t1 < t0 {
            return false;
        }
    }
    true
}

/// Every t (0 < t ≤ tMax) where the ray crosses a triangle of tr (Möller–Trumbore).
pub fn ray_tris(o: [f64; 3], d: [f64; 3], tr: &[f64], t_max: f64, out: &mut Vec<f64>) {
    let mut i = 0usize;
    while i + 8 < tr.len() {
        let g = |k: usize| tr.get(i + k).copied().unwrap_or(0.0);
        let (e1x, e1y, e1z) = (g(3) - g(0), g(4) - g(1), g(5) - g(2));
        let (e2x, e2y, e2z) = (g(6) - g(0), g(7) - g(1), g(8) - g(2));
        let (px, py, pz) = (d[1] * e2z - d[2] * e2y, d[2] * e2x - d[0] * e2z, d[0] * e2y - d[1] * e2x);
        let det = e1x * px + e1y * py + e1z * pz;
        if det.abs() < 1e-14 {
            i += 9;
            continue;
        }
        let inv = 1.0 / det;
        let (tx, ty, tz) = (o[0] - g(0), o[1] - g(1), o[2] - g(2));
        let u = (tx * px + ty * py + tz * pz) * inv;
        if !(-1e-9..=1.0 + 1e-9).contains(&u) {
            i += 9;
            continue;
        }
        let (qx, qy, qz) = (ty * e1z - tz * e1y, tz * e1x - tx * e1z, tx * e1y - ty * e1x);
        let v = (d[0] * qx + d[1] * qy + d[2] * qz) * inv;
        if v < -1e-9 || u + v > 1.0 + 1e-9 {
            i += 9;
            continue;
        }
        let t = (e2x * qx + e2y * qy + e2z * qz) * inv;
        if t > 1e-7 && t <= t_max {
            out.push(t);
        }
        i += 9;
    }
}

fn inside(p: [f64; 3], tr: &[f64], b: &Bbox) -> bool {
    if p[0] < b.lo[0] || p[0] > b.hi[0] || p[1] < b.lo[1] || p[1] > b.hi[1] || p[2] < b.lo[2] || p[2] > b.hi[2] {
        return false;
    }
    let d = [0.8660254, 0.3826834, 0.3213938];
    let mut ts: Vec<f64> = Vec::new();
    ray_tris(p, d, tr, 1e9, &mut ts);
    ts.len() % 2 == 1
}

/// Volume of a closed triangle mesh in m³ (unsigned tetrahedra).
pub fn mesh_volume(tr: &[f64]) -> f64 {
    let mut v = 0.0;
    let mut i = 0usize;
    while i + 8 < tr.len() {
        let g = |k: usize| tr.get(i + k).copied().unwrap_or(0.0);
        v += (g(0) * (g(4) * g(8) - g(5) * g(7)) - g(1) * (g(3) * g(8) - g(5) * g(6)) + g(2) * (g(3) * g(7) - g(4) * g(6))) / 6.0;
        i += 9;
    }
    v.abs()
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenAt {
    pub p: [f64; 3],
    pub n: [f64; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct GatheredPart {
    pub id: Option<Id>,
    pub cls: String,
    pub name: String,
    /// "outside" | "ground" | "adjacent"
    pub exposure: &'static str,
    pub adj: Option<Id>,
    pub area: f64,
    pub ded: Option<f64>,
    pub n: Option<[f64; 3]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnergyGatheredRoom {
    pub id: Id,
    pub guid: String,
    pub name: String,
    pub long_name: String,
    pub storey: Option<Id>,
    pub floor_area: f64,
    pub volume: f64,
    pub lowest: bool,
    pub open: f64,
    pub open_at: Vec<OpenAt>,
    pub parts: Vec<GatheredPart>,
}

impl EnergyGatheredRoom {
    /// The `energy::EnergyRoom` shape `loads`/`envelopeRows` take (ids as text).
    pub fn to_energy_room(&self) -> EnergyRoom {
        EnergyRoom {
            id: crate::js::num_str(self.id),
            name: self.name.clone(),
            long_name: self.long_name.clone(),
            storey: self.storey,
            floor_area: self.floor_area,
            volume: self.volume,
            parts: self
                .parts
                .iter()
                .map(|p| EnergyPart {
                    id: p.id.map(crate::js::num_str).unwrap_or_default(),
                    cls: p.cls.clone(),
                    name: p.name.clone(),
                    exposure: p.exposure.to_string(),
                    area: p.area,
                    ded: p.ded.unwrap_or(0.0),
                    n: p.n,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GatherEnergyResult {
    pub rooms: Vec<EnergyGatheredRoom>,
    pub ids: BTreeSet<u64>,
}

struct Acc {
    id: Option<Id>,
    cls: String,
    exposure: &'static str,
    adj: Option<Id>,
    area: f64,
    ns: [f64; 3],
    ded: Option<f64>,
}

fn edge(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

/// `gatherEnergy(g, { spacing })` over the gathered product geometry.
pub fn gather_energy(w: &mut W, g: &GatherResult, spacing: f64) -> R<GatherEnergyResult> {
    let bound_rx = regex::Regex::new(BOUND).ok();
    let window_rx = regex::Regex::new(r"WINDOW|DOOR").ok();
    let wall_rx = regex::Regex::new(r"WALL|CURTAINWALL|PLATE").ok();
    let spaces: Vec<(u64, &crate::daylight_ifc::Product)> =
        g.prods.iter().filter(|(_, p)| p.cls == "IFCSPACE").map(|(id, p)| (*id, p)).collect();
    let bound: Vec<(u64, &crate::daylight_ifc::Product)> =
        g.prods.iter().filter(|(_, p)| bound_rx.as_ref().is_some_and(|rx| rx.is_match(&p.cls))).map(|(id, p)| (*id, p)).collect();
    let lowest_z = spaces.iter().map(|(_, p)| p.bbox.lo[2]).fold(f64::INFINITY, f64::min);
    let mut ids_set: BTreeSet<u64> = BTreeSet::new();
    let mut out: Vec<EnergyGatheredRoom> = Vec::new();
    let spacing = if spacing > 0.0 { spacing } else { 0.25 };
    for r in &g.rooms {
        let Some((_, sp)) = spaces.iter().find(|pair| pair.0 == r.id as u64) else { continue };
        let c = [(sp.bbox.lo[0] + sp.bbox.hi[0]) / 2.0, (sp.bbox.lo[1] + sp.bbox.hi[1]) / 2.0, (sp.bbox.lo[2] + sp.bbox.hi[2]) / 2.0];
        let lowest = sp.bbox.lo[2] <= lowest_z + 0.3;
        let near: Vec<(u64, &crate::daylight_ifc::Product)> = bound
            .iter()
            .filter(|(_, p)| {
                let b = p.bbox;
                b.hi[0] >= sp.bbox.lo[0] - 1.6
                    && b.lo[0] <= sp.bbox.hi[0] + 1.6
                    && b.hi[1] >= sp.bbox.lo[1] - 1.6
                    && b.lo[1] <= sp.bbox.hi[1] + 1.6
                    && b.hi[2] >= sp.bbox.lo[2] - 1.6
                    && b.lo[2] <= sp.bbox.hi[2] + REACH_UP + 0.1
            })
            .map(|(id, p)| (*id, *p))
            .collect();
        let others: Vec<(u64, &crate::daylight_ifc::Product)> =
            spaces.iter().filter(|(id, _)| *id != r.id as u64).map(|(id, p)| (*id, *p)).collect();
        let mut parts: Vec<(String, Acc)> = Vec::new();
        let mut open = 0.0;
        let mut floor_area = 0.0;
        let mut open_at: Vec<OpenAt> = Vec::new();
        let add = |parts: &mut Vec<(String, Acc)>,
                   ids_set: &mut BTreeSet<u64>,
                   id: Option<Id>,
                   cls: &str,
                   exposure: &'static str,
                   adj: Option<Id>,
                   a: f64,
                   nn: Option<[f64; 3]>| {
            let key = format!(
                "{}|{}|{}",
                id.map(crate::js::num_str).unwrap_or_default(),
                exposure,
                adj.map(crate::js::num_str).unwrap_or_default()
            );
            let idx = match parts.iter().position(|(k, _)| *k == key) {
                Some(i) => i,
                None => {
                    parts.push((key, Acc { id, cls: cls.to_string(), exposure, adj, area: 0.0, ns: [0.0; 3], ded: None }));
                    parts.len().saturating_sub(1)
                }
            };
            let e = &mut parts[idx].1;
            e.area += a;
            if let Some(n) = nn {
                e.ns[0] += n[0] * a;
                e.ns[1] += n[1] * a;
                e.ns[2] += n[2] * a;
            }
            if let Some(id) = id {
                ids_set.insert(id as u64);
            }
        };
        let tr = &sp.tr;
        let mut i = 0usize;
        while i + 8 < tr.len() {
            let gv = |k: usize| tr.get(i + k).copied().unwrap_or(0.0);
            let a = [gv(0), gv(1), gv(2)];
            let b = [gv(3), gv(4), gv(5)];
            let cc = [gv(6), gv(7), gv(8)];
            let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let ac = [cc[0] - a[0], cc[1] - a[1], cc[2] - a[2]];
            let mut n = [ab[1] * ac[2] - ab[2] * ac[1], ab[2] * ac[0] - ab[0] * ac[2], ab[0] * ac[1] - ab[1] * ac[0]];
            let l = n[0].hypot(n[1]).hypot(n[2]);
            if l < 1e-12 {
                i += 9;
                continue;
            }
            n = [n[0] / l, n[1] / l, n[2] / l];
            let area = l / 2.0;
            let mid0 = [(a[0] + b[0] + cc[0]) / 3.0, (a[1] + b[1] + cc[1]) / 3.0, (a[2] + b[2] + cc[2]) / 3.0];
            if (mid0[0] - c[0]) * n[0] + (mid0[1] - c[1]) * n[1] + (mid0[2] - c[2]) * n[2] < 0.0 {
                n = [-n[0], -n[1], -n[2]];
            }
            if n[2] < -0.7 {
                floor_area += area;
            }
            let max_edge = edge(a, b).max(edge(a, cc)).max(edge(b, cc));
            let k = (max_edge / spacing).ceil().max(1.0);
            let sub = area / (k * k);
            let mut aa = 0usize;
            while (aa as f64) < k {
                let mut bb = 0usize;
                while (aa as f64) + (bb as f64) < k {
                    let mut cells: Vec<(f64, f64)> = vec![(aa as f64 + 1.0 / 3.0, bb as f64 + 1.0 / 3.0)];
                    if (aa as f64) + (bb as f64) < k - 1.0 {
                        cells.push((aa as f64 + 2.0 / 3.0, bb as f64 + 2.0 / 3.0));
                    }
                    for (u, v) in cells {
                        let s = u / k;
                        let t2 = v / k;
                        let p = [
                            a[0] + ab[0] * s + ac[0] * t2 + n[0] * 1e-4,
                            a[1] + ab[1] * s + ac[1] * t2 + n[1] * 1e-4,
                            a[2] + ab[2] * s + ac[2] * t2 + n[2] * 1e-4,
                        ];
                        let reach = if n[2] > 0.7 { REACH_UP } else { REACH };
                        let mut first: Option<(u64, &crate::daylight_ifc::Product)> = None;
                        let mut t_f = f64::INFINITY;
                        for (id, q) in &near {
                            if !ray_box(p, n, &q.bbox, reach) {
                                continue;
                            }
                            let mut ts: Vec<f64> = Vec::new();
                            ray_tris(p, n, &q.tr, reach, &mut ts);
                            if let Some(m) = ts.iter().copied().fold(None, |acc: Option<f64>, x| Some(acc.map_or(x, |a| a.min(x))))
                                && m < t_f
                            {
                                t_f = m;
                                first = Some((*id, *q));
                            }
                        }
                        if let Some((fid, q)) = first {
                            let mut ts: Vec<f64> = Vec::new();
                            ray_tris(p, n, &q.tr, t_f + 1.2, &mut ts);
                            let exit_t = ts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                            let probe = [p[0] + n[0] * (exit_t + 0.25), p[1] + n[1] * (exit_t + 0.25), p[2] + n[2] * (exit_t + 0.25)];
                            let adj = others.iter().find(|(_, oq)| inside(probe, &oq.tr, &oq.bbox)).copied();
                            let exposure: &'static str = if adj.is_some() {
                                "adjacent"
                            } else if n[2] < -0.7 && lowest {
                                "ground"
                            } else {
                                "outside"
                            };
                            add(&mut parts, &mut ids_set, Some(fid as f64), &q.cls, exposure, adj.map(|(id, _)| id as f64), sub, Some(n));
                        } else {
                            let mut into: Option<(u64, &crate::daylight_ifc::Product)> = None;
                            for tt in [0.15, 0.4, 0.8, 1.4] {
                                let q = [p[0] + n[0] * tt, p[1] + n[1] * tt, p[2] + n[2] * tt];
                                if let Some(found) = others.iter().find(|(_, sq)| inside(q, &sq.tr, &sq.bbox)) {
                                    into = Some(*found);
                                    break;
                                }
                            }
                            if let Some((id, _)) = into {
                                add(&mut parts, &mut ids_set, None, "OPENING", "adjacent", Some(id as f64), sub, None);
                            } else {
                                open += sub;
                                if open_at.len() < 200 {
                                    open_at.push(OpenAt {
                                        p: p.map(|x| crate::js::round(x * 1000.0) / 1000.0),
                                        n: n.map(|x| crate::js::round(x * 1000.0) / 1000.0),
                                    });
                                }
                            }
                        }
                    }
                    bb += 1;
                }
                aa += 1;
            }
            i += 9;
        }
        // windows and doors take their overall size from the wall they sit in
        for idx in 0..parts.len() {
            if !window_rx.as_ref().is_some_and(|rx| rx.is_match(&parts[idx].1.cls)) {
                continue;
            }
            let eid = parts[idx].1.id;
            let Some(eid) = eid else { continue };
            let (ow, oh) = match w.line(eid)? {
                Some(l) => {
                    let n = |v: &crate::wapi::JV| if v.truthy() { v.val().number() } else { 0.0 };
                    (n(l.a("OverallWidth")), n(l.a("OverallHeight")))
                }
                None => (0.0, 0.0),
            };
            if !(ow > 0.0 && oh > 0.0) {
                continue;
            }
            let mm = w.unit_mm / 1000.0;
            let want = ow * mm * oh * mm;
            let e_area = parts[idx].1.area;
            let d = want - e_area;
            let wb = g.prods.get(&(eid as u64)).map(|p| p.bbox);
            let exposure = parts[idx].1.exposure;
            let mut cand: Vec<usize> = parts
                .iter()
                .enumerate()
                .filter(|(_, (_, x))| x.id.is_some() && wall_rx.as_ref().is_some_and(|rx| rx.is_match(&x.cls)) && x.exposure == exposure)
                .map(|(j, _)| j)
                .collect();
            let holds = |x: &Acc| -> bool {
                let Some(wb) = wb else { return false };
                let q = x.id.and_then(|id| g.prods.get(&(id as u64)).map(|p| p.bbox));
                let Some(q) = q else { return false };
                [0, 1, 2].iter().all(|&k| {
                    let mid = (wb.lo[k] + wb.hi[k]) / 2.0;
                    mid >= q.lo[k] - 0.05 && mid <= q.hi[k] + 0.05
                })
            };
            let held: Vec<usize> = cand.iter().copied().filter(|&j| holds(&parts[j].1)).collect();
            if !held.is_empty() {
                cand = held;
            }
            let host =
                cand.iter().copied().max_by(|&x, &y| parts[x].1.area.partial_cmp(&parts[y].1.area).unwrap_or(std::cmp::Ordering::Equal));
            if let Some(h) = host
                && parts[h].1.area - d > 0.0
            {
                parts[h].1.area -= d;
                parts[h].1.ded = Some(parts[h].1.ded.unwrap_or(0.0) + want);
                parts[idx].1.area = want;
            }
        }
        let mut list: Vec<GatheredPart> = Vec::new();
        for (_, x) in &parts {
            if !(x.area > 1e-6) {
                continue;
            }
            let l = x.ns[0].hypot(x.ns[1]).hypot(x.ns[2]);
            let name = match x.id {
                None => String::new(),
                Some(id) => match w.line(id)? {
                    Some(l3) => {
                        let n = pstr(l3.a("Name"));
                        let t = pstr(l3.a("Tag"));
                        if !n.is_empty() {
                            n
                        } else if !t.is_empty() {
                            t
                        } else {
                            format!("#{}", crate::js::num_str(id))
                        }
                    }
                    None => format!("#{}", crate::js::num_str(id)),
                },
            };
            list.push(GatheredPart {
                id: x.id,
                cls: x.cls.clone(),
                name,
                exposure: x.exposure,
                adj: x.adj,
                area: x.area,
                ded: x.ded,
                n: if l > 1e-9 { Some([x.ns[0] / l, x.ns[1] / l, x.ns[2] / l]) } else { None },
            });
        }
        list.sort_by(|a, b| b.area.partial_cmp(&a.area).unwrap_or(std::cmp::Ordering::Equal));
        out.push(EnergyGatheredRoom {
            id: r.id,
            guid: r.guid.clone(),
            name: r.name.clone(),
            long_name: r.long_name.clone(),
            storey: r.storey,
            floor_area,
            volume: mesh_volume(&sp.tr),
            lowest,
            open,
            open_at,
            parts: list,
        });
    }
    Ok(GatherEnergyResult { rooms: out, ids: ids_set })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daylight_ifc::gather_rooms_ifc;
    use crate::draw::editor::Editor;
    use crate::wapi::Api;
    use std::sync::Arc;

    #[test]
    fn house_energy_gather() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        let g = gather_rooms_ifc(&mut w).unwrap();
        let e = gather_energy(&mut w, &g, 1.0).unwrap();
        assert_eq!(e.rooms.len(), 5);
        assert!(!e.ids.is_empty());
        let mut wins = 0usize;
        for r in &e.rooms {
            assert!(r.floor_area > 0.0 && r.volume > 0.0);
            assert!(!r.parts.is_empty());
            assert!(r.parts.windows(2).all(|w| w[0].area >= w[1].area));
            for p in &r.parts {
                assert!(p.area > 0.0);
                assert!(matches!(p.exposure, "outside" | "ground" | "adjacent"));
                assert!(p.id.is_some() || p.cls == "OPENING");
                if p.cls.contains("WINDOW") || p.cls.contains("DOOR") {
                    wins += 1;
                    assert!(p.id.is_some());
                }
            }
            let er = r.to_energy_room();
            assert_eq!(er.id, crate::js::num_str(r.id));
            assert_eq!(er.parts.len(), r.parts.len());
        }
        assert!(wins > 0, "the house has windows/doors");
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}
