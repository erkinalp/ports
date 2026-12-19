//! building-class.js (0.14 MW.313): a building class and a status on groups and components. DOM-free, ported function
//! for function from `modelcraft-v0.14.0/app/building-class.js`: the class words, their IFC4 element and property set,
//! cleaning untrusted file data, setting and counting, and the measured quantities the IFC writer puts in a quantity
//! set.

use crate::def::Def;
use crate::report::figures_of;
use crate::vec::{M4, P3, apply, det3, len, mmul};

pub const CLASSES: [&str; 13] =
    ["wall", "slab", "roof", "column", "beam", "stair", "ramp", "railing", "door", "window", "covering", "furniture", "footing"];
pub const STATUSES: [&str; 3] = ["new", "existing", "demolish"];
pub const STATUS_WORD: [(&str, &str); 3] = [("new", "NEW"), ("existing", "EXISTING"), ("demolish", "DEMOLISH")];

/// The IFC words of one class: entity, its common property set (if any), and whether its tail carries height/width.
pub fn ifc_meta(cls: &str) -> Option<(&'static str, Option<&'static str>, bool)> {
    match cls {
        "wall" => Some(("IFCWALL", Some("Pset_WallCommon"), false)),
        "slab" => Some(("IFCSLAB", Some("Pset_SlabCommon"), false)),
        "roof" => Some(("IFCROOF", Some("Pset_RoofCommon"), false)),
        "column" => Some(("IFCCOLUMN", Some("Pset_ColumnCommon"), false)),
        "beam" => Some(("IFCBEAM", Some("Pset_BeamCommon"), false)),
        "stair" => Some(("IFCSTAIR", Some("Pset_StairCommon"), false)),
        "ramp" => Some(("IFCRAMP", Some("Pset_RampCommon"), false)),
        "railing" => Some(("IFCRAILING", Some("Pset_RailingCommon"), false)),
        "door" => Some(("IFCDOOR", Some("Pset_DoorCommon"), true)),
        "window" => Some(("IFCWINDOW", Some("Pset_WindowCommon"), true)),
        "covering" => Some(("IFCCOVERING", Some("Pset_CoveringCommon"), false)),
        "furniture" => Some(("IFCFURNITURE", None, false)),
        "footing" => Some(("IFCFOOTING", Some("Pset_FootingCommon"), false)),
        _ => None,
    }
}

pub fn clean_class(v: Option<&str>) -> Option<&'static str> {
    let v = v?;
    CLASSES.iter().copied().find(|c| *c == v)
}

pub fn clean_status(v: Option<&str>) -> Option<&'static str> {
    let v = v?;
    STATUSES.iter().copied().find(|c| *c == v)
}

pub fn status_word(s: &str) -> &'static str {
    STATUS_WORD.iter().find(|(k, _)| *k == s).map_or("$", |(_, w)| *w)
}

/// `setBuildingClass(def, iids, {cls, status})`: outer None leaves the field; Some(None) clears it; Some(Some(v))
/// sets it when it is one of the words, else clears it. Returns how many placements were there.
pub fn set_building_class(def: &mut Def, iids: &[f64], cls: Option<Option<&str>>, status: Option<Option<&str>>) -> usize {
    let mut n = 0usize;
    for &id in iids {
        let Some(inst) = def.insts.get_mut(id) else { continue };
        if let Some(c) = cls {
            inst.ifc_class = clean_class(c).map(str::to_string);
        }
        if let Some(s) = status {
            inst.ifc_status = clean_status(s).map(str::to_string);
        }
        n += 1;
    }
    n
}

/// `countsByClass(model)`: class → how many placements carry it, in model definition/placement order.
pub fn counts_by_class(model: &crate::Model) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = Vec::new();
    for d in model.defs.values() {
        for i in d.insts.values() {
            if let Some(c) = clean_class(i.ifc_class.as_deref()) {
                if let Some(p) = out.iter_mut().find(|(k, _)| k == c) {
                    p.1 += 1.0;
                } else {
                    out.push((c.to_string(), 1.0));
                }
            }
        }
    }
    out
}

/// The measured quantities of a classed placement (`quantitiesOf`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quantities {
    pub area: f64,
    pub volume: Option<f64>,
    pub length: Option<f64>,
    pub thickness: Option<f64>,
    pub height: Option<f64>,
}

/// The box of the points a placement's shapes use, in its definition's own axes; None with no faces.
fn local_box(model: &crate::Model, def: &str, depth: u32) -> Option<([f64; 3], [f64; 3])> {
    fn walk(model: &crate::Model, def: &Def, m: Option<&M4>, depth: u32, b: &mut Option<([f64; 3], [f64; 3])>) {
        let grow = |b: &mut Option<([f64; 3], [f64; 3])>, p: P3| match b {
            None => *b = Some((p, p)),
            Some((mn, mx)) => {
                for k in 0..3 {
                    if p[k] < mn[k] {
                        mn[k] = p[k];
                    }
                    if p[k] > mx[k] {
                        mx[k] = p[k];
                    }
                }
            }
        };
        for f in def.faces.values() {
            for l in &f.loops {
                for &v in l {
                    let p = def.v(v);
                    let q = match m {
                        Some(mm) => apply(mm, p),
                        None => p,
                    };
                    grow(b, q);
                }
            }
        }
        if depth < 12 {
            for i in def.insts.values() {
                let Some(c) = model.defs.get(&i.def) else { continue };
                let mm = match m {
                    Some(a) => mmul(a, &i.m),
                    None => i.m,
                };
                walk(model, c, Some(&mm), depth + 1, b);
            }
        }
    }
    let d = model.defs.get(def)?;
    let mut b = None;
    walk(model, d, None, depth, &mut b);
    b
}

const SIN1: f64 = 0.01745240643728351;

/// `quantitiesOf(model, inst, cls)`.
pub fn quantities_of(model: &crate::Model, inst_def: &str, m: &M4, cls: &str) -> Option<Quantities> {
    let def = model.defs.get(inst_def)?;
    let fig = figures_of(model, inst_def, m, 0);
    let mut out = Quantities { area: fig.area, volume: fig.volume, ..Quantities::default() };
    let Some(vol) = fig.volume.filter(|v| *v > 0.0) else { return Some(out) };
    let col = |c: usize| -> P3 {
        let k = c.saturating_mul(4);
        [m.get(k).copied().unwrap_or(0.0), m.get(k + 1).copied().unwrap_or(0.0), m.get(k + 2).copied().unwrap_or(0.0)]
    };
    let c = [col(0), col(1), col(2)];
    let s = [len(c[0]), len(c[1]), len(c[2])];
    if s.iter().any(|v| !(*v > 1e-9)) {
        return Some(out);
    }
    let dotc = |a: usize, b: usize| c[a][0] * c[b][0] + c[a][1] * c[b][1] + c[a][2] * c[b][2];
    let square = [(0usize, 1usize), (0, 2), (1, 2)].iter().all(|&(a, b)| dotc(a, b).abs() <= 1e-6 * s[a] * s[b]);
    let upright = c[2][2].abs() >= s[2] * (1.0 - 1e-6) && c[0][2].abs() <= SIN1 * s[0] && c[1][2].abs() <= SIN1 * s[1];
    if !square || !upright || det3(m) == 0.0 {
        return Some(out);
    }
    let Some((bmin, bmax)) = local_box(model, def.id.as_str(), 0) else { return Some(out) };
    let l = [(bmax[0] - bmin[0]) * s[0], (bmax[1] - bmin[1]) * s[1], (bmax[2] - bmin[2]) * s[2]];
    let box_vol = l[0] * l[1] * l[2];
    if !(box_vol > 0.0) || vol / box_vol < 0.9 {
        return Some(out);
    }
    let long = l[0].max(l[1]);
    let short = l[0].min(l[1]);
    let tall = l[2];
    match cls {
        "wall" | "railing" => {
            out.length = Some(long);
            out.thickness = Some(short);
            out.height = Some(tall);
        }
        "slab" | "covering" | "roof" => {
            out.length = Some(long);
            if tall <= short {
                out.thickness = Some(tall);
            }
        }
        "footing" | "beam" => {
            out.length = Some(long);
            out.height = Some(tall);
        }
        "column" => {
            out.height = Some(tall);
        }
        "door" | "window" => {
            out.length = Some(long);
            out.thickness = Some(short);
            out.height = Some(tall);
        }
        _ => {}
    }
    Some(out)
}
