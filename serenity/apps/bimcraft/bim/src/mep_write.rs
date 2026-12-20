//! mep-model.js writer half, part 1: the run section's profile (`profileFor`), outlines (`ovalOutline`, `outlinePts`),
//! the body of each part (`bodyOf`: swept extrusion, revolved elbow and valve, lofted transition, tee, in-line
//! components and a family's own mesh), the type and spec-type writers (`typeOf`, `specSegmentType`), `inlineDef`, the
//! parts' port lookup (`portsOfParts`) and small helpers (`sameSec`, `hexRgb`, `MAT_NAMES`). `writePart`, `writeChanged`,
//! `regenMep`, the systems assignment and the run operations follow in the next slices.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments,
    clippy::collapsible_if
)]

use std::collections::{BTreeMap, HashMap};

use cc_io_ifc::model::Id;
use serde_json::Value as J;

use crate::api::R;
use crate::draw::tr::{t, t0};
use crate::draw::writer::{W, round_d, round6};
use crate::mep_equipment::{DUCT_SYSTEMS, PIPE_SYSTEMS, system_type};
use crate::mep_inline::inline_of;
use crate::mep_layout::{LayRun, LayoutPart, PortPoint};
use crate::mep_model::{
    Instrument, OEM_KIND, RUN_PSET, Run, RunEnd, RunValve, Section, carrier_of, read_runs, relabel, section_of, system_label, write_def,
};
use crate::mep_oem::{Family, OemRegistry, place_inline};
use crate::pipe_specs::{PipeSpec, SpecRegistry};
use crate::wapi::{JV, P};

const PI: f64 = std::f64::consts::PI;

/// Writer caches the JS keeps on the writer (`w._mepTypes`, `w._mepSpecTypes`, `w._angleK`).
#[derive(Debug, Default)]
pub struct WriteCtx {
    pub types: HashMap<String, Id>,
    pub spec_types: HashMap<String, Id>,
    pub angle_k: Option<f64>,
}

/// The body of one part: the representation type ('SweptSolid' | 'Brep' | 'Tessellation' | 'SurfaceModel') and its items.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyItems {
    pub ty: &'static str,
    pub items: Vec<Id>,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn vlen(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    vlen(sub(a, b))
}
/// `norm(a)`: a zero vector is divided by 1.
fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = vlen(a);
    let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
    mul(a, 1.0 / l)
}
/// `perp(d)`: a horizontal normal of a horizontal direction, or x for a vertical one.
pub fn perp(d: [f64; 3]) -> [f64; 3] {
    if d[2].abs() < 0.9 { unit(cross([0.0, 0.0, 1.0], d)) } else { [1.0, 0.0, 0.0] }
}

/// `sameSec(a, b)`: same shape and width and height within 0.5 mm.
pub fn same_sec(a: &Section, b: &Section) -> bool {
    a.shape == b.shape && (a.w - b.w).abs() < 0.5 && (a.h - b.h).abs() < 0.5
}

/// `hexRgb(h)`: '#rrggbb' → three 0..1 channels.
pub fn hex_rgb(h: &str) -> [f64; 3] {
    let ch = |a: usize, b: usize| -> f64 {
        let s = h.get(a..b).unwrap_or("");
        let v = i64::from_str_radix(s, 16).unwrap_or(0) as f64;
        v / 255.0
    };
    [ch(1, 3), ch(3, 5), ch(5, 7)]
}

/// `MAT_NAMES[mat] || 'mep.mat.steel'` as the catalog text.
pub fn mat_name(mat: &str) -> String {
    let key = match mat {
        "steel" => "mep.mat.steel",
        "copper" => "mep.mat.copper",
        "pvc" => "mep.mat.pvc",
        "pex" => "mep.mat.pex",
        "pvc-sold" => "mep.mat.pvc-sold",
        "pvc-esg" => "mep.mat.pvc-esg",
        _ => "mep.mat.steel",
    };
    crate::draw::tr::t0(key)
}

/// `angleUnit(w)`: the plane angles in the file's own unit (radians unless the project says degrees).
pub fn angle_unit(w: &mut W, ctx: &mut WriteCtx) -> R<f64> {
    if let Some(k) = ctx.angle_k {
        return Ok(k);
    }
    let mut k = 1.0;
    for id in w.ids("IFCCONVERSIONBASEDUNIT") {
        if let Some(u) = w.line(id)? {
            let ut = u.a("UnitType").val().string();
            let name = u.a("Name").val().string();
            if ut == "PLANEANGLEUNIT" && name.to_lowercase().contains("deg") {
                k = 180.0 / PI;
            }
        }
    }
    ctx.angle_k = Some(k);
    Ok(k)
}

/// `ovalOutline(W, H, n)`: a flat oval's outline (w across, h high), semicircle ends of n pieces each.
pub fn oval_outline(w: f64, h: f64, n: usize) -> Vec<[f64; 2]> {
    let r = h / 2.0;
    let c = w / 2.0 - r;
    let mut pts = Vec::with_capacity(2 * (n + 1));
    for i in 0..=n {
        let a = -PI / 2.0 + PI * i as f64 / n as f64;
        pts.push([c + r * a.cos(), r * a.sin()]);
    }
    for i in 0..=n {
        let a = PI / 2.0 + PI * i as f64 / n as f64;
        pts.push([-c + r * a.cos(), r * a.sin()]);
    }
    pts
}

/// `outlinePts(sec, N)`: a section's outline as N points (mm, across/up), evenly spaced, starting at the right-hand middle.
pub fn outline_pts(sec: &Section, n: usize) -> Vec<[f64; 2]> {
    if sec.round {
        let r = sec.w / 2.0;
        return (0..n)
            .map(|i| {
                let a = 2.0 * PI * i as f64 / n as f64;
                [r * a.cos(), r * a.sin()]
            })
            .collect();
    }
    let ring: Vec<[f64; 2]> = if sec.shape == "oval" {
        oval_outline(sec.w, sec.h, 12)
    } else {
        vec![[sec.w / 2.0, -sec.h / 2.0], [sec.w / 2.0, sec.h / 2.0], [-sec.w / 2.0, sec.h / 2.0], [-sec.w / 2.0, -sec.h / 2.0]]
    };
    let mut p = ring.clone();
    p.push(ring[0]);
    let seg_l: Vec<f64> = (0..p.len() - 1).map(|i| (p[i + 1][0] - p[i][0]).hypot(p[i + 1][1] - p[i][1])).collect();
    let tot: f64 = seg_l.iter().sum();
    let start = if sec.shape == "oval" { 0.0 } else { 0.5 * seg_l[0] };
    let at = |s0: f64| -> [f64; 2] {
        let mut s = ((s0 % tot) + tot) % tot;
        for i in 0..seg_l.len() {
            if s <= seg_l[i] {
                let u = s / seg_l[i];
                return [p[i][0] + (p[i + 1][0] - p[i][0]) * u, p[i][1] + (p[i + 1][1] - p[i][1]) * u];
            }
            s -= seg_l[i];
        }
        p[0]
    };
    (0..n).map(|i| at(start + tot * i as f64 / n as f64)).collect()
}

fn ctr(w: &mut W) -> R<Id> {
    let pt = w.point2(0.0, 0.0)?;
    w.make("IFCAXIS2PLACEMENT2D", vec![JV::H(pt), JV::Null])
}

fn circle_profile(w: &mut W, radius: f64) -> R<Id> {
    let c = ctr(w)?;
    let r = round6(w.u(radius));
    w.make("IFCCIRCLEPROFILEDEF", vec![JV::e("AREA"), JV::Null, JV::H(c), JV::Num(r)])
}

fn rect_profile(w: &mut W, a: f64, b: f64) -> R<Id> {
    let c = ctr(w)?;
    let (x, y) = (round6(w.u(a)), round6(w.u(b)));
    w.make("IFCRECTANGLEPROFILEDEF", vec![JV::e("AREA"), JV::Null, JV::H(c), JV::Num(x), JV::Num(y)])
}

/// `profileFor(w, sec)`: profiles (mm) for a section, in a frame whose X is the width side.
pub fn profile_for(w: &mut W, sec: &Section) -> R<Id> {
    if sec.kind == "pipe" {
        let c = ctr(w)?;
        let radius = round6(w.u(sec.od.unwrap_or(sec.w) / 2.0));
        let wall = round6(w.u(sec.wall.unwrap_or(0.0)));
        return w.make("IFCCIRCLEHOLLOWPROFILEDEF", vec![JV::e("AREA"), w.l(&sec.label), JV::H(c), JV::Num(radius), JV::Num(wall)]);
    }
    if sec.shape == "round" {
        let c = ctr(w)?;
        let radius = round6(w.u(sec.w / 2.0));
        return w.make("IFCCIRCLEPROFILEDEF", vec![JV::e("AREA"), w.l(&sec.label), JV::H(c), JV::Num(radius)]);
    }
    if sec.shape == "rect" {
        let c = ctr(w)?;
        let (x, y) = (round6(w.u(sec.w)), round6(w.u(sec.h)));
        return w.make("IFCRECTANGLEPROFILEDEF", vec![JV::e("AREA"), w.l(&sec.label), JV::H(c), JV::Num(x), JV::Num(y)]);
    }
    let pts = oval_outline(sec.w, sec.h, 12);
    w.profile(&pts, Some(&sec.label))
}

fn axis1_origin(w: &mut W) -> R<Id> {
    let p = w.point3(0.0, 0.0, 0.0)?;
    let d = w.dir3(1.0, 0.0, 0.0)?;
    w.make("IFCAXIS1PLACEMENT", vec![JV::H(p), JV::H(d)])
}

/// A faceted body lofted between two outlines of N points each (a duct transition).
pub fn loft(w: &mut W, a: [f64; 3], b: [f64; 3], d: [f64; 3], wd: [f64; 3], oa: &[[f64; 2]], ob: &[[f64; 2]]) -> R<Id> {
    let y = cross(d, wd);
    let at = |o: [f64; 3], q: [f64; 2]| add(add(o, mul(wd, q[0])), mul(y, q[1]));
    let pa: Vec<[f64; 3]> = oa.iter().map(|q| at(a, *q)).collect();
    let pb: Vec<[f64; 3]> = ob.iter().map(|q| at(b, *q)).collect();
    let n = pa.len();
    fn face(w: &mut W, pts: &[[f64; 3]]) -> R<Id> {
        let mut loop_pts: Vec<JV> = Vec::with_capacity(pts.len());
        for q in pts {
            let (x, y, z) = (round6(w.u(q[0])), round6(w.u(q[1])), round6(w.u(q[2])));
            loop_pts.push(JV::H(w.point3(x, y, z)?));
        }
        let pl = w.make("IFCPOLYLOOP", vec![JV::L(loop_pts)])?;
        let b = w.t("IFCBOOLEAN", P::Bool(true));
        let bd = w.make("IFCFACEOUTERBOUND", vec![JV::H(pl), b])?;
        w.make("IFCFACE", vec![JV::L(vec![JV::H(bd)])])
    }
    let mut faces: Vec<JV> = Vec::new();
    let mut pa_rev = pa.clone();
    pa_rev.reverse();
    faces.push(JV::H(face(w, &pa_rev)?));
    faces.push(JV::H(face(w, &pb)?));
    for i in 0..n {
        let j = (i + 1) % n;
        let q = [pa[i], pa[j], pb[j], pb[i]];
        faces.push(JV::H(face(w, &q)?));
    }
    let shell = w.make("IFCCLOSEDSHELL", vec![JV::L(faces)])?;
    w.make("IFCFACETEDBREP", vec![JV::H(shell)])
}

fn is_closed(indices: &[usize]) -> bool {
    let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
    for t in indices.as_chunks::<3>().0 {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let k = if a < b { (a, b) } else { (b, a) };
            *edges.entry(k).or_insert(0) += 1;
        }
    }
    !edges.is_empty() && edges.values().all(|&c| c == 2)
}

/// `bodyItems({ type: 'mesh', positions, indices })`: a triangle mesh as IFC4 IfcTriangulatedFaceSet ('Tessellation'),
/// IFC2X3 IfcFacetedBrep ('Brep') when closed else IfcShellBasedSurfaceModel ('SurfaceModel').
pub fn mesh_body_items(w: &mut W, positions_mm: &[f64], indices: &[usize]) -> R<BodyItems> {
    let pp: Vec<f64> = positions_mm.iter().map(|v| w.u(*v)).collect();
    if w.v4 {
        let coords: Vec<JV> = pp.as_chunks::<3>().0.iter().map(|c| JV::L(vec![JV::Num(c[0]), JV::Num(c[1]), JV::Num(c[2])])).collect();
        let list = if w.x3 {
            w.make("IFCCARTESIANPOINTLIST3D", vec![JV::L(coords), JV::Null])?
        } else {
            w.make("IFCCARTESIANPOINTLIST3D", vec![JV::L(coords)])?
        };
        let idx: Vec<JV> = indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let pi = |w: &W<'_>, n: usize| w.t("IFCPOSITIVEINTEGER", P::Num(n.saturating_add(1) as f64));
                JV::L(vec![pi(w, t[0]), pi(w, t[1]), pi(w, t[2])])
            })
            .collect();
        let closed = is_closed(indices);
        let cl = w.t("IFCBOOLEAN", P::Bool(closed));
        let fs = w.make("IFCTRIANGULATEDFACESET", vec![JV::H(list), JV::Null, cl, JV::L(idx), JV::Null])?;
        return Ok(BodyItems { ty: "Tessellation", items: vec![fs] });
    }
    let mut pts: Vec<Id> = Vec::new();
    for c in pp.as_chunks::<3>().0 {
        pts.push(w.point3(c[0], c[1], c[2])?);
    }
    let mut faces: Vec<JV> = Vec::new();
    for t in indices.as_chunks::<3>().0 {
        if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
            continue;
        }
        let h = |i: usize| pts.get(i).copied().map_or(JV::Null, JV::H);
        let lp = w.make("IFCPOLYLOOP", vec![JV::L(vec![h(t[0]), h(t[1]), h(t[2])])])?;
        let tb = w.t("IFCBOOLEAN", P::Bool(true));
        let bound = w.make("IFCFACEOUTERBOUND", vec![JV::H(lp), tb])?;
        faces.push(JV::H(w.make("IFCFACE", vec![JV::L(vec![JV::H(bound)])])?));
    }
    if is_closed(indices) {
        let sh = w.make("IFCCLOSEDSHELL", vec![JV::L(faces)])?;
        return Ok(BodyItems { ty: "Brep", items: vec![w.make("IFCFACETEDBREP", vec![JV::H(sh)])?] });
    }
    let sh = w.make("IFCOPENSHELL", vec![JV::L(faces)])?;
    Ok(BodyItems { ty: "SurfaceModel", items: vec![w.make("IFCSHELLBASEDSURFACEMODEL", vec![JV::H(sh)])?] })
}

/// An in-line component's body: a schematic shape sized from the run, or a family's own mesh.
pub fn inline_body(
    w: &mut W,
    ctx: &mut WriteCtx,
    a: [f64; 3],
    b: [f64; 3],
    d: [f64; 3],
    wd: [f64; 3],
    valve: &RunValve,
    sec: &Section,
    oems: Option<&OemRegistry>,
) -> R<BodyItems> {
    let l = dist(a, b);
    let kind = valve.kind.as_str();
    let mid = add(a, mul(d, l / 2.0));
    let up = if d[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { wd };
    if kind == OEM_KIND {
        let fam: Option<&Family> = valve.fam.as_deref().and_then(|id| oems.and_then(|g| g.family_by_id(id)));
        if let Some(fam) = fam
            && let Some(pl) = place_inline(fam, a, d, up)
        {
            let p = &fam.body.positions;
            let mut out: Vec<f64> = Vec::with_capacity(p.len());
            let mut i = 0usize;
            while i + 2 < p.len() {
                let q = pl.map_point([p[i], p[i + 1], p[i + 2]]);
                out.push(q[0]);
                out.push(q[1]);
                out.push(q[2]);
                i += 3;
            }
            let idx: Vec<usize> = fam.body.indices.iter().map(|v| *v as usize).collect();
            return mesh_body_items(w, &out, &idx);
        }
    }
    if sec.kind == "duct" {
        let frame_p = if sec.round { circle_profile(w, sec.w / 2.0 + 25.0)? } else { rect_profile(w, sec.w + 50.0, sec.h + 50.0)? };
        let frame = w.axis_frame(a, d, wd)?;
        let mut items = vec![w.extrude_at(frame_p, frame, l, [0.0, 0.0, 1.0])?];
        let side = sec.w / 2.0 + 25.0;
        let bx = if kind == "damper-fire" { [l * 0.6, 120.0, 80.0] } else { [l * 0.4, 80.0, 40.0] };
        let rp = rect_profile(w, bx[0], bx[1])?;
        let fr = w.axis_frame(add(mid, mul(wd, side)), wd, d)?;
        items.push(w.extrude_at(rp, fr, bx[2], [0.0, 0.0, 1.0])?);
        return Ok(BodyItems { ty: "SweptSolid", items });
    }
    let r = sec.od.unwrap_or(sec.w) / 2.0 * 1.25;
    let pos = w.axis_frame(a, wd, d)?;
    let axis = axis1_origin(w)?;
    let prof: Vec<[f64; 2]> = if kind == "ball" {
        vec![[0.0, 0.0], [0.0, r * 0.8], [l * 0.2, r * 0.8], [l * 0.5, r * 1.15], [l * 0.8, r * 0.8], [l, r * 0.8], [l, 0.0]]
    } else if kind == "butterfly" {
        vec![[0.0, 0.0], [0.0, r * 1.3], [l, r * 1.3], [l, 0.0]]
    } else if kind == "strainer" {
        vec![[0.0, 0.0], [0.0, r], [l * 0.15, r], [l * 0.15, r * 0.85], [l * 0.85, r * 0.85], [l * 0.85, r], [l, r], [l, 0.0]]
    } else {
        vec![[0.0, 0.0], [0.0, r], [l / 2.0, r * 0.35], [l, r], [l, 0.0]]
    };
    let prof_id = w.profile(&prof, None)?;
    let k = angle_unit(w, ctx)?;
    let mut items = vec![w.make("IFCREVOLVEDAREASOLID", vec![JV::H(prof_id), JV::H(pos), JV::H(axis), JV::Num(round_d(2.0 * PI * k, 9))])?];
    if kind == "strainer" {
        let leg = unit(add(d, mul(up, -1.0)));
        let dp = circle_profile(w, r * 0.6)?;
        let leg_axis = w.axis_frame(mid, leg, perp(leg))?;
        items.push(w.extrude_at(dp, leg_axis, r * 2.4, [0.0, 0.0, 1.0])?);
        return Ok(BodyItems { ty: "SweptSolid", items });
    }
    if kind != "check" {
        let dp = circle_profile(w, r * 0.15)?;
        let f = w.axis_frame(mid, up, perp(up))?;
        items.push(w.extrude_at(dp, f, r * 1.6, [0.0, 0.0, 1.0])?);
        let top = add(mid, mul(up, r * 1.6));
        if kind == "ball" || kind == "butterfly" {
            let m = l.max(2.0 * r) * 1.1;
            let p = w.profile(&[[0.0, -r * 0.12], [m, -r * 0.12], [m, r * 0.12], [0.0, r * 0.12]], None)?;
            let f = w.axis_frame(top, up, d)?;
            items.push(w.extrude_at(p, f, r * 0.15, [0.0, 0.0, 1.0])?);
        } else if kind == "control" {
            let p = rect_profile(w, r * 1.6, r * 1.6)?;
            let f = w.axis_frame(top, up, d)?;
            items.push(w.extrude_at(p, f, r * 1.8, [0.0, 0.0, 1.0])?);
        } else if kind == "trv" {
            let p = circle_profile(w, r * 0.9)?;
            let f = w.axis_frame(top, up, perp(up))?;
            items.push(w.extrude_at(p, f, r * 2.6, [0.0, 0.0, 1.0])?);
        } else if kind == "lockshield" {
            let p = circle_profile(w, r * 0.55)?;
            let f = w.axis_frame(top, up, perp(up))?;
            items.push(w.extrude_at(p, f, r * 0.9, [0.0, 0.0, 1.0])?);
        } else {
            let p = circle_profile(w, r * if kind == "balancing" { 0.6 } else { 0.9 })?;
            let f = w.axis_frame(top, up, perp(up))?;
            items.push(w.extrude_at(p, f, 6.0_f64.max(r * 0.15), [0.0, 0.0, 1.0])?);
        }
    }
    Ok(BodyItems { ty: "SweptSolid", items })
}

/// `bodyOf(w, part, sec)`: the body items of one part (mm, storey axes), its representation type.
pub fn body_of(w: &mut W, ctx: &mut WriteCtx, part: &LayoutPart, sec: &Section, oems: Option<&OemRegistry>) -> R<BodyItems> {
    match part {
        LayoutPart::Segment { a, b, d, wd, .. } => {
            let prof = profile_for(w, sec)?;
            let frame = w.axis_frame(*a, *d, *wd)?;
            let item = w.extrude_at(prof, frame, dist(*a, *b), [0.0, 0.0, 1.0])?;
            Ok(BodyItems { ty: "SweptSolid", items: vec![item] })
        }
        LayoutPart::Bend { b, wd, .. } => {
            // revolve the section about an axis R off to the side; X of the profile = the width side
            let y = cross(b.d1, *wd);
            let loc = [dot(b.n, *wd) * b.r, dot(b.n, y) * b.r, 0.0];
            let av = cross(b.d1, b.n);
            let ax = [dot(av, *wd), dot(av, y), 0.0];
            let lx = round6(w.u(loc[0]));
            let ly = round6(w.u(loc[1]));
            let p = w.point3(lx, ly, 0.0)?;
            let dr = w.dir3(round_d(ax[0], 12), round_d(ax[1], 12), 0.0)?;
            let axis = w.make("IFCAXIS1PLACEMENT", vec![JV::H(p), JV::H(dr)])?;
            let prof = profile_for(w, sec)?;
            let frame = w.axis_frame(b.p0, b.d1, *wd)?;
            let k = angle_unit(w, ctx)?;
            let item = w.make("IFCREVOLVEDAREASOLID", vec![JV::H(prof), JV::H(frame), JV::H(axis), JV::Num(round_d(b.th * k, 9))])?;
            Ok(BodyItems { ty: "SweptSolid", items: vec![item] })
        }
        LayoutPart::Tee { at, d, bd, m, mb, wd, branch_sec, .. } => {
            let prof1 = profile_for(w, sec)?;
            let f1 = w.axis_frame(sub(*at, mul(*d, *m)), *d, *wd)?;
            let run = w.extrude_at(prof1, f1, 2.0 * *m, [0.0, 0.0, 1.0])?;
            let bwd = if bd[2].abs() < 0.9 { unit([-bd[1], bd[0], 0.0]) } else { *wd };
            let prof2 = profile_for(w, branch_sec)?;
            let f2 = w.axis_frame(*at, *bd, bwd)?;
            let br = w.extrude_at(prof2, f2, *mb, [0.0, 0.0, 1.0])?;
            Ok(BodyItems { ty: "SweptSolid", items: vec![run, br] })
        }
        LayoutPart::Reducer { a, b, d, wd, from, to, .. } => {
            let l = dist(*a, *b);
            if from.round && to.round {
                // round: a ring (or disc) of the wall revolved about the centre line
                let r1 = from.w / 2.0;
                let r2 = to.w / 2.0;
                let pts: Vec<[f64; 2]> = if sec.kind == "pipe" {
                    vec![[0.0, r1 - from.wall.unwrap_or(0.0)], [0.0, r1], [l, r2], [l, r2 - to.wall.unwrap_or(0.0)]]
                } else {
                    vec![[0.0, 0.0], [0.0, r1], [l, r2], [l, 0.0]]
                };
                let pos = w.axis_frame(*a, *wd, *d)?;
                let axis = axis1_origin(w)?;
                let prof = w.profile(&pts, None)?;
                let k = angle_unit(w, ctx)?;
                let item = w.make("IFCREVOLVEDAREASOLID", vec![JV::H(prof), JV::H(pos), JV::H(axis), JV::Num(round_d(2.0 * PI * k, 9))])?;
                return Ok(BodyItems { ty: "SweptSolid", items: vec![item] });
            }
            let oa = outline_pts(from, 24);
            let ob = outline_pts(to, 24);
            let item = loft(w, *a, *b, *d, *wd, &oa, &ob)?;
            Ok(BodyItems { ty: "Brep", items: vec![item] })
        }
        LayoutPart::Valve { a, b, d, wd, valve, .. } => inline_body(w, ctx, *a, *b, *d, *wd, valve, sec, oems),
    }
}

/// `inlineDef(v)`: the built-in kind's row of mep/inline.js, or the family's (the kind it stands for). A kind that is
/// not made falls back to the gate row; `fam` is the family when `v` is an `oem` component in the registry.
pub struct InlineDef<'a> {
    pub cls: &'static str,
    pub pre: &'static str,
    pub tcls: &'static str,
    pub x3: &'static str,
    pub fam: Option<&'a Family>,
}

pub fn inline_def<'a>(v: &RunValve, oems: Option<&'a OemRegistry>) -> InlineDef<'a> {
    let fam = if v.kind == OEM_KIND { v.fam.as_deref().and_then(|id| oems.and_then(|g| g.family_by_id(id))) } else { None };
    let key = match fam {
        Some(f) => f.base.as_str(),
        None => v.kind.as_str(),
    };
    let d = inline_of(key).or_else(|| inline_of("gate")).unwrap();
    InlineDef { cls: d.cls, pre: d.pre, tcls: d.tcls, x3: d.x3, fam }
}

/// `typeOf(w, cls, name, predefined)`: the type line of that class and name, found or made (cached in the writer).
pub fn type_of(w: &mut W, ctx: &mut WriteCtx, cls: &str, name: &str, predefined: &str) -> R<Id> {
    let k = format!("{cls}|{name}");
    if let Some(&id) = ctx.types.get(&k)
        && w.line(id)?.is_some()
    {
        return Ok(id);
    }
    let mut found: Option<Id> = None;
    for x in w.ids(cls) {
        if let Some(l) = w.line(x)?
            && l.a("Name").val_str().as_deref() == Some(name)
        {
            found = Some(x);
            break;
        }
    }
    let id = match found {
        Some(id) => id,
        None => {
            let g = w.guid();
            let oh = w.owner_history();
            let n = w.l(name);
            w.make(cls, vec![g, oh, n, JV::Null, JV::Null, JV::Null, JV::Null, JV::Null, JV::Null, JV::e(predefined)])?
        }
    };
    ctx.types.insert(k, id);
    Ok(id)
}

/// `specSegmentType(w, spec, sec, rows)`: a spec's pipe of one size as an IfcPipeSegmentType carrying the spec's
/// dimensions (its property sets), made once and brought up to date when the spec's numbers change (the `Description`
/// stamp is od|wall|standard|material|joint).
pub fn spec_segment_type(
    w: &mut W,
    ctx: &mut WriteCtx,
    spec: &PipeSpec,
    sec: &Section,
    common: &[(String, String, P)],
    spec_rows: &[(String, String, P)],
) -> R<Id> {
    let stamp = format!(
        "{}|{}|{}|{}|{}",
        crate::js::num_str(sec.od.unwrap_or(0.0)),
        crate::js::num_str(sec.wall.unwrap_or(0.0)),
        spec.standard,
        spec.material,
        spec.joint
    );
    let name = format!("{} {}", spec.name, sec.label);
    let mut id: Option<Id> = ctx.spec_types.get(&name).copied();
    if let Some(x) = id
        && w.line(x)?.is_none()
    {
        id = None;
    }
    if id.is_none() {
        for x in w.ids("IFCPIPESEGMENTTYPE") {
            if let Some(l) = w.line(x)?
                && l.a("Name").val_str().as_deref() == Some(name.as_str())
            {
                id = Some(x);
                break;
            }
        }
    }
    let make_sets = |w: &mut W| -> R<Vec<JV>> {
        let a = w.pset("Pset_PipeSegmentTypeCommon", common)?;
        let b = w.pset("CadCraft_PipeSpec", spec_rows)?;
        Ok(vec![JV::H(a), JV::H(b)])
    };
    let id = match id {
        None => {
            let g = w.guid();
            let oh = w.owner_history();
            let ln = w.l(&name);
            let desc = w.x(&stamp);
            let sets = make_sets(w)?;
            let predefined = JV::e("RIGIDSEGMENT");
            w.make("IFCPIPESEGMENTTYPE", vec![g, oh, ln, desc, JV::Null, JV::L(sets), JV::Null, JV::Null, JV::Null, predefined])?
        }
        Some(id) => {
            let cur = w.line(id)?.map(|l| l.a("Description").val()).unwrap_or(P::Null);
            if cur.string() != stamp {
                let mut l = w.touch(id)?;
                let desc = w.x(&stamp);
                let sets = make_sets(w)?;
                l.set("Description", desc);
                l.set("HasPropertySets", JV::L(sets));
                w.write(&mut l)?;
            }
            id
        }
    };
    ctx.spec_types.insert(name, id);
    Ok(id)
}

/// `portsOfParts(w, parts)`: the ports of these parts (nested, or IFC2X3's port-to-element relations).
pub fn ports_of_parts(w: &mut W, parts: &[Id]) -> R<Vec<Id>> {
    let set: std::collections::HashSet<u64> = parts.iter().map(|p| *p as u64).collect();
    let mut out: Vec<Id> = Vec::new();
    for rid in w.ids("IFCRELNESTS") {
        if let Some(r) = w.line(rid)?
            && let Some(o) = r.a("RelatingObject").href()
            && set.contains(&(o as u64))
        {
            out.extend(r.a("RelatedObjects").hrefs());
        }
    }
    for rid in w.ids("IFCRELCONNECTSPORTTOELEMENT") {
        if let Some(r) = w.line(rid)?
            && let Some(e) = r.a("RelatedElement").href()
            && set.contains(&(e as u64))
            && let Some(p) = r.a("RelatingPort").href()
        {
            out.push(p);
        }
    }
    Ok(out)
}

/// The port points of a layout part's body are the flat list the writer styles and ports (`PortPoint`).
pub fn port_list(ports: &[PortPoint]) -> Vec<[f64; 3]> {
    ports.iter().map(|p| p.p).collect()
}

/// The JSON form of a number for callers building property rows (unit conversion left to the caller).
pub fn num_row(name: &str, ty: &str, v: f64) -> (String, String, P) {
    (name.to_string(), ty.to_string(), P::Num(v))
}

/// A text row for the spec's property sets.
pub fn text_row(name: &str, ty: &str, v: &str) -> (String, String, P) {
    (name.to_string(), ty.to_string(), P::s(v))
}

fn or0(v: f64) -> f64 {
    if v.is_finite() && v != 0.0 { v } else { 0.0 }
}

/// The system's plan colour and IFC PredefinedType enum (`sysOf(r)`): an unknown system falls back to cw / supply.
fn sys_rgb(kind: &str, system: &str) -> ([f64; 3], &'static str) {
    if kind == "pipe" {
        let rgb = match system {
            "cw" => [0.10, 0.44, 0.76],
            "hw" => [0.88, 0.19, 0.19],
            "hwr" => [0.94, 0.55, 0.0],
            "san" => [0.55, 0.35, 0.17],
            "vent" => [0.53, 0.56, 0.59],
            "storm" => [0.05, 0.52, 0.60],
            "chw" => [0.23, 0.36, 0.86],
            "hhw" => [0.76, 0.15, 0.36],
            "gas" => [0.98, 0.69, 0.02],
            "fire" => [0.85, 0.28, 0.06],
            "refl" => [0.18, 0.62, 0.35],
            "refg" => [0.42, 0.75, 0.88],
            "cond" => [0.45, 0.48, 0.52],
            "cdw" => [0.90, 0.50, 0.10],
            _ => [0.10, 0.44, 0.76],
        };
        let key = if PIPE_SYSTEMS.contains(&system) { system } else { "cw" };
        (rgb, system_type("pipe", key))
    } else {
        let rgb = match system {
            "supply" => [0.11, 0.49, 0.84],
            "return" => [0.22, 0.70, 0.29],
            "exhaust" => [0.96, 0.62, 0.0],
            "outside" => [0.08, 0.67, 0.75],
            "tray" => [0.93, 0.55, 0.12],
            "conduit" => [0.80, 0.62, 0.10],
            _ => [0.11, 0.49, 0.84],
        };
        let key = if DUCT_SYSTEMS.contains(&system) { system } else { "supply" };
        (rgb, system_type("duct", key))
    }
}

/// `PART_CLASS[carrierOf(r) || r.kind][pk]`: IFC4 class, PredefinedType (None for a valve, whose row comes from
/// `inlineDef`) and type class.
fn part_class(carrier: Option<&str>, kind: &str, pk: &str) -> (&'static str, Option<&'static str>, &'static str) {
    if let Some(c) = carrier {
        let pre = match pk {
            "segment" => Some(if c == "tray" { "CABLETRAYSEGMENT" } else { "CONDUITSEGMENT" }),
            "bend" => Some("BEND"),
            "tee" => Some("JUNCTION"),
            "reducer" => Some("TRANSITION"),
            _ => None,
        };
        return match pk {
            "segment" => ("IFCCABLECARRIERSEGMENT", pre, "IFCCABLECARRIERSEGMENTTYPE"),
            _ => ("IFCCABLECARRIERFITTING", pre, "IFCCABLECARRIERFITTINGTYPE"),
        };
    }
    if kind == "pipe" {
        match pk {
            "segment" => ("IFCPIPESEGMENT", Some("RIGIDSEGMENT"), "IFCPIPESEGMENTTYPE"),
            "bend" => ("IFCPIPEFITTING", Some("BEND"), "IFCPIPEFITTINGTYPE"),
            "tee" => ("IFCPIPEFITTING", Some("JUNCTION"), "IFCPIPEFITTINGTYPE"),
            "reducer" => ("IFCPIPEFITTING", Some("TRANSITION"), "IFCPIPEFITTINGTYPE"),
            "valve" => ("IFCVALVE", None, "IFCVALVETYPE"),
            _ => ("IFCPIPESEGMENT", Some("RIGIDSEGMENT"), "IFCPIPESEGMENTTYPE"),
        }
    } else {
        match pk {
            "segment" => ("IFCDUCTSEGMENT", Some("RIGIDSEGMENT"), "IFCDUCTSEGMENTTYPE"),
            "bend" => ("IFCDUCTFITTING", Some("BEND"), "IFCDUCTFITTINGTYPE"),
            "tee" => ("IFCDUCTFITTING", Some("JUNCTION"), "IFCDUCTFITTINGTYPE"),
            "reducer" => ("IFCDUCTFITTING", Some("TRANSITION"), "IFCDUCTFITTINGTYPE"),
            _ => ("IFCDUCTSEGMENT", Some("RIGIDSEGMENT"), "IFCDUCTSEGMENTTYPE"),
        }
    }
}

/// `X3_CLASS[pk]`: the IFC2X3 class of a part.
fn x3_class(pk: &str) -> &'static str {
    match pk {
        "segment" => "IFCFLOWSEGMENT",
        "valve" => "IFCFLOWCONTROLLER",
        _ => "IFCFLOWFITTING",
    }
}

fn polyline3(w: &mut W, pts: &[[f64; 3]]) -> R<Id> {
    let mut out: Vec<JV> = Vec::with_capacity(pts.len());
    for p in pts {
        let (x, y, z) = (round6(w.u(p[0])), round6(w.u(p[1])), round6(w.u(p[2])));
        out.push(JV::H(w.point3(x, y, z)?));
    }
    w.make("IFCPOLYLINE", vec![JV::L(out)])
}

/// A port written with its part: its id, its plan-mm position and the part's id.
#[derive(Debug, Clone, PartialEq)]
pub struct MadePort {
    pub id: Id,
    pub p: [f64; 3],
    pub part: Id,
}

/// `writePart`'s result: the element line and its ports.
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenPart {
    pub id: Id,
    pub ports: Vec<MadePort>,
}

/// `writePart(w, r, sec, part, lp)`: one part — its element line (IFC4 class and PredefinedType, or IFC2X3), placed
/// under `lp`; its Body (and Axis) representation; its surface style (spec colour, kind+system colour, or the flex
/// tint); its type (a spec's IfcPipeSegmentType for a spec segment, else `typeOf`), its material, its property sets
/// and quantities (`CadCraft_Pipe`/`Duct`/`Valve`/`MepFitting`, `Pset_PipeSegmentTypeCommon`, `CadCraft_PipeSpec`,
/// the segment base quantities), and its ports (IFC4 `IfcDistributionPort` nested, IFC2X3 one with a port-to-element
/// relation), connected together for IFC4 with one `IfcRelNests`.
pub fn write_part(
    w: &mut W,
    ctx: &mut WriteCtx,
    r: &Run,
    sec: &Section,
    part: &LayoutPart,
    lp: Id,
    reg: Option<&SpecRegistry>,
    oems: Option<&OemRegistry>,
) -> R<WrittenPart> {
    let pk = part.kind();
    let carrier = carrier_of(r);
    let inl = match part {
        LayoutPart::Valve { valve, .. } => Some(inline_def(valve, oems)),
        _ => None,
    };
    let flex_seg = sec.flex && (pk == "segment" || pk == "bend");
    let pk2 = if flex_seg { "segment" } else { pk };
    let (cls4, pre0, tcls) = match &inl {
        Some(d) => (d.cls, Some(d.pre), d.tcls),
        None => part_class(carrier, &r.kind, pk2),
    };
    let predefined = if flex_seg { "FLEXIBLESEGMENT" } else { pre0.unwrap_or("NOTDEFINED") };
    let spec: Option<PipeSpec> = if r.kind == "pipe" { reg.and_then(|g| g.spec_of_material(&r.mat)).cloned() } else { None };
    let sys_name = system_label(&r.kind, &r.system);
    let size_text = match part {
        LayoutPart::Tee { branch_sec, .. } if !same_sec(sec, branch_sec) => format!("{} × {}", sec.label, branch_sec.label),
        LayoutPart::Reducer { from, to, .. } => format!("{} × {}", from.label, to.label),
        _ => sec.label.clone(),
    };
    let what: String = if flex_seg {
        t0("mep.part.flex")
    } else if pk == "segment" {
        if r.kind == "pipe" {
            t0("mep.part.pipe")
        } else if let Some(c) = carrier {
            t0(&format!("mep.part.{c}"))
        } else {
            t0("mep.part.duct")
        }
    } else if let LayoutPart::Valve { valve, .. } = part {
        match inl.as_ref().and_then(|d| d.fam) {
            Some(f) => f.name.clone(),
            None => t0(&format!("mep.valve.{}", valve.kind)),
        }
    } else {
        let form_wye = matches!(part, LayoutPart::Tee { form: Some("wye"), .. });
        let suffix = if r.kind == "duct" && pk == "reducer" { ".duct" } else { "" };
        t0(&format!("mep.fit.{}{}", if form_wye { "wye" } else { pk }, suffix))
    };
    let name = format!("{} {} {}", what, size_text, sys_name);
    let place_id = w.place_at(Some(lp), 0.0, 0.0, 0.0, 0.0)?;
    let g = w.guid();
    let oh = w.owner_history();
    let name_l = w.l(&name);
    let id = if w.v4 {
        let obj_type = if pk == "valve" { w.l(&what) } else { JV::Null };
        w.make(cls4, vec![g, oh, name_l, JV::Null, obj_type, JV::H(place_id), JV::Null, JV::Null, JV::e(predefined)])?
    } else {
        let x3c = match &inl {
            Some(d) => d.x3,
            None => x3_class(pk2),
        };
        let obj_type = w.l(&what);
        w.make(x3c, vec![g, oh, name_l, JV::Null, obj_type, JV::H(place_id), JV::Null, JV::Null])?
    };
    let body = body_of(w, ctx, part, sec, oems)?;
    let body_rep = w.rep("body", "Body", body.ty, &body.items)?;
    let mut reps = vec![body_rep];
    if pk == "segment"
        && let LayoutPart::Segment { a, b, .. } = part
    {
        let pl = polyline3(w, &[*a, *b])?;
        reps.push(w.rep("axis", "Axis", "Curve3D", &[pl])?);
    }
    w.set_shape(id, &reps)?;
    // surface style
    let style = match &spec {
        Some(sp) if !sp.colour.is_empty() => {
            let n = format!("CadCraft MEP spec {}", sp.id);
            w.surface_style(&n, hex_rgb(&sp.colour), 0.0)?
        }
        _ => {
            let n = format!("CadCraft MEP {} {}{}", r.kind, r.system, if sec.flex { " flex" } else { "" });
            let (rgb, _) = sys_rgb(&r.kind, &r.system);
            let rgb2 = if sec.flex { rgb.map(|c| 0.45 + 0.4 * c) } else { rgb };
            w.surface_style(&n, rgb2, 0.0)?
        }
    };
    for it in &body.items {
        w.style_item(*it, style)?;
    }
    // the type's name
    let tname: String = if flex_seg {
        t0("mep.type.duct.flex")
    } else if pk == "segment" {
        if r.kind == "pipe" {
            let mat_key = if matches!(r.mat.as_str(), "steel" | "copper" | "pvc" | "pex" | "pvc-sold" | "pvc-esg") {
                r.mat.clone()
            } else {
                "steel".to_string()
            };
            let cls_text = t(&format!("mep.cls.{mat_key}"), &[("c", &r.cls)]);
            t("mep.type.pipe", &[("cls", &cls_text)])
        } else if let Some(c) = carrier {
            t0(&format!("mep.part.{c}"))
        } else {
            t0(&format!("mep.type.duct.{}", sec.shape))
        }
    } else {
        what.clone()
    };
    let unit = w.unit_mm;
    let u6 = |mm: f64| round6(mm / unit);
    let lrow = |n: &str, mm: f64| (n.to_string(), "IFCLENGTHMEASURE".to_string(), P::Num(u6(mm)));
    let prow = |n: &str, mm: f64| (n.to_string(), "IFCPOSITIVELENGTHMEASURE".to_string(), P::Num(u6(mm)));
    let srow = |n: &str, v: &str| (n.to_string(), "IFCLABEL".to_string(), P::s(v));
    let run_guid: Option<String> = w.guid_of(r.id)?;
    let rrun = |n: &str| (n.to_string(), "IFCLABEL".to_string(), run_guid.as_deref().map_or(P::Null, P::s));
    let common_rows = || -> Vec<(String, String, P)> {
        vec![
            prow("NominalDiameter", sec.nps.unwrap_or(0.0) * 25.4),
            prow("InnerDiameter", sec.id.unwrap_or(0.0)),
            prow("OuterDiameter", sec.od.unwrap_or(0.0)),
        ]
    };
    let spec_rows = || -> Vec<(String, String, P)> {
        let Some(sp) = &spec else { return Vec::new() };
        let size_row = sp.sizes.iter().find(|z| z.name == r.size).or_else(|| sp.sizes.iter().find(|z| z.name == sec.label));
        let mut rows = vec![
            srow("Spec", &sp.name),
            srow("SpecId", &sp.id),
            ("Standard".into(), "IFCTEXT".into(), P::s(&sp.standard)),
            srow("Material", &sp.material),
            srow("Joint", &sp.joint),
            srow("NominalSize", &sec.label),
            lrow("OuterDiameter", sec.od.unwrap_or(0.0)),
            lrow("WallThickness", sec.wall.unwrap_or(0.0)),
            lrow("InnerDiameter", sec.id.unwrap_or(0.0)),
            srow("PressureRating", size_row.map(|z| z.pn.as_str()).unwrap_or("")),
        ];
        if let Some(v) = sp.roughness {
            rows.push(("RoughnessMm".into(), "IFCREAL".into(), P::Num(v)));
        }
        if let Some(v) = size_row.and_then(|z| z.weight) {
            rows.push(("WeightKgPerMetre".into(), "IFCREAL".into(), P::Num(v)));
        }
        rows.push(("CheckAgainstProjectStandard".into(), "IFCBOOLEAN".into(), P::Bool(sp.check)));
        rows.push(("Source".into(), "IFCTEXT".into(), P::s(&sp.source.url)));
        rows
    };
    // type, then material
    let type_id = if let Some(sp) = &spec
        && pk == "segment"
    {
        let c = common_rows();
        let sr = spec_rows();
        spec_segment_type(w, ctx, sp, sec, &c, &sr)?
    } else {
        type_of(w, ctx, tcls, &tname, predefined)?
    };
    w.relate_type(id, type_id)?;
    let mat: String = match &spec {
        Some(sp) if !sp.material.is_empty() => sp.material.clone(),
        Some(sp) => sp.name.clone(),
        None => {
            if r.kind == "pipe" {
                mat_name(&r.mat)
            } else {
                t0(if sec.flex { "mep.mat.flex" } else { "mep.mat.galv" })
            }
        }
    };
    let mat_id = w.material(&mat)?;
    w.associate_material(id, mat_id)?;
    // property sets and quantities
    if pk == "segment" || flex_seg {
        let l: f64 = match part {
            LayoutPart::Bend { b, .. } => b.th * b.r,
            LayoutPart::Segment { a, b, .. } => dist(*a, *b),
            _ => 0.0,
        };
        if r.kind == "pipe" {
            let rows = vec![
                rrun("Run"),
                srow("System", &r.system),
                srow("Material", &r.mat),
                srow("Class", &r.cls),
                srow("NominalSize", &r.size),
                lrow("OuterDiameter", sec.od.unwrap_or(0.0)),
                lrow("WallThickness", sec.wall.unwrap_or(0.0)),
                ("Slope".into(), "IFCREAL".into(), P::Num(round_d(or0(r.slope), 9))),
                lrow("Length", l),
            ];
            w.upsert_pset(id, "CadCraft_Pipe", &rows)?;
            w.upsert_pset(id, "Pset_PipeSegmentTypeCommon", &common_rows())?;
            if spec.is_some() {
                w.upsert_pset(id, "CadCraft_PipeSpec", &spec_rows())?;
            }
            w.upsert_qto(id, "Qto_PipeSegmentBaseQuantities", &[("Length".to_string(), "length", l)])?;
        } else {
            let per = if sec.round {
                PI * sec.w
            } else if sec.shape == "oval" {
                PI * sec.h + 2.0 * (sec.w - sec.h)
            } else {
                2.0 * (sec.w + sec.h)
            };
            let mut rows = vec![
                rrun("Run"),
                srow("System", &r.system),
                srow("Shape", &sec.shape),
                lrow("Width", sec.w),
                lrow("Height", sec.h),
                lrow("Length", l),
                ("Flow".into(), "IFCREAL".into(), P::Num(round_d(or0(r.flow), 6))),
            ];
            if sec.flex {
                rows.push(srow("Flexible", "1"));
            }
            w.upsert_pset(id, "CadCraft_Duct", &rows)?;
            w.upsert_qto(
                id,
                "Qto_DuctSegmentBaseQuantities",
                &[("Length".to_string(), "length", l), ("OuterSurfaceArea".to_string(), "area", per * l)],
            )?;
        }
    } else if let LayoutPart::Valve { a, b, valve, .. } = part {
        let mut rows = vec![
            rrun("Run"),
            srow("Kind", &valve.kind),
            srow("System", &r.system),
            srow("Size", &sec.label),
            ("Generic".into(), "IFCBOOLEAN".into(), P::Bool(inl.as_ref().and_then(|d| d.fam).is_none())),
            lrow("Length", dist(*a, *b)),
        ];
        if let Some(f) = inl.as_ref().and_then(|d| d.fam) {
            rows.push(srow("Family", &f.name));
            rows.push(srow("FamilyId", &f.id));
            rows.push(srow("Maker", &f.maker));
            rows.push(srow("Model", &f.model));
            rows.push(srow("StandsFor", &f.base));
        }
        if let Some(sp) = &spec {
            rows.push(srow("Spec", &sp.name));
            rows.push(srow("Joint", &sp.joint));
        }
        w.upsert_pset(id, "CadCraft_Valve", &rows)?;
    } else {
        let angle: Option<f64> = match part {
            LayoutPart::Bend { b, .. } => Some(round_d(b.th * 180.0 / PI, 3)),
            _ => None,
        };
        let rows = vec![
            rrun("Run"),
            srow("Kind", pk),
            srow("System", &r.system),
            srow("Size", &size_text),
            ("AngleDegrees".into(), "IFCREAL".into(), angle.map_or(P::Null, P::Num)),
            ("Generic".into(), "IFCBOOLEAN".into(), P::Bool(true)),
        ];
        w.upsert_pset(id, "CadCraft_MepFitting", &rows)?;
    }
    // ports
    let my_lp = w.line(id)?.and_then(|l| l.a("ObjectPlacement").href()).unwrap_or(0.0);
    let (_, sys_ifc) = sys_rgb(&r.kind, &r.system);
    let port_kind_enum: &'static str = if r.kind == "pipe" {
        "PIPE"
    } else if carrier.is_some() {
        "CABLECARRIER"
    } else {
        "DUCT"
    };
    let port_name = t0("mep.port");
    let mut made: Vec<MadePort> = Vec::new();
    for pt in part.ports() {
        let frame = w.axis_frame(pt.p, pt.out, perp(pt.out))?;
        let plp = w.make("IFCLOCALPLACEMENT", vec![JV::H(my_lp), JV::H(frame)])?;
        let g = w.guid();
        let oh = w.owner_history();
        let nm = w.l(&port_name);
        let pid = if w.v4 {
            w.make(
                "IFCDISTRIBUTIONPORT",
                vec![g, oh, nm, JV::Null, JV::Null, JV::H(plp), JV::Null, JV::e(pt.flow), JV::e(port_kind_enum), JV::e(sys_ifc)],
            )?
        } else {
            let pid = w.make("IFCDISTRIBUTIONPORT", vec![g, oh, nm, JV::Null, JV::Null, JV::H(plp), JV::Null, JV::e(pt.flow)])?;
            let g2 = w.guid();
            let oh2 = w.owner_history();
            w.make("IFCRELCONNECTSPORTTOELEMENT", vec![g2, oh2, JV::Null, JV::Null, JV::H(pid), JV::H(id)])?;
            pid
        };
        made.push(MadePort { id: pid, p: pt.p, part: id });
    }
    if w.v4 && !made.is_empty() {
        let g = w.guid();
        let oh = w.owner_history();
        let s = JV::L(made.iter().map(|m| JV::H(m.id)).collect());
        w.make("IFCRELNESTS", vec![g, oh, JV::Null, JV::Null, JV::H(id), s])?;
    }
    Ok(WrittenPart { id, ports: made })
}

/// `CONNECTOR_PSET`: the pset family-ops writes on a fixture's connection ports (mep/family-model.js).
pub const CONNECTOR_PSET: &str = "CadCraft_Connector";

/// `along(r, p)`'s result: mm along the run from its first point, mm off the line, the nearest point and the leg.
#[derive(Debug, Clone, PartialEq)]
pub struct Along {
    pub s: f64,
    pub d: f64,
    pub at: [f64; 3],
    pub leg: usize,
}

/// `along(r, p)`: where a plan point lies along the run (its nearest leg).
pub fn along(r: &Run, p: [f64; 2]) -> Option<Along> {
    let v = crate::mep_layout::run_vertices(r);
    let mut best: Option<Along> = None;
    let mut s0 = 0.0;
    for i in 0..v.len().saturating_sub(1) {
        let (a, b) = (v[i], v[i + 1]);
        let l = dist(a, b);
        let d = unit(sub(b, a));
        let raw = (p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1];
        let t = crate::js::max(0.0, crate::js::min(l, raw));
        let q = add(a, mul(d, t));
        let off = (p[0] - q[0]).hypot(p[1] - q[1]);
        if best.as_ref().is_none_or(|b| off < b.d) {
            best = Some(Along { s: s0 + t, d: off, at: q, leg: i });
        }
        s0 += l;
    }
    best
}

/// `runLength(r)`: the run's length along its corners.
pub fn run_length(r: &Run) -> f64 {
    let v = crate::mep_layout::run_vertices(r);
    let mut l = 0.0;
    for i in 1..v.len() {
        l += dist(v[i - 1], v[i]);
    }
    l
}

/// `connectedPorts(w)`: the ports already joined by an IfcRelConnectsPorts (both ends present).
pub fn connected_ports(w: &mut W) -> R<std::collections::BTreeSet<u64>> {
    let mut out = std::collections::BTreeSet::new();
    for rid in w.ids("IFCRELCONNECTSPORTS") {
        if let Some(r) = w.line(rid)?
            && let (Some(a), Some(b)) = (r.a("RelatingPort").href(), r.a("RelatedPort").href())
        {
            out.insert(a as u64);
            out.insert(b as u64);
        }
    }
    Ok(out)
}

/// `placeIn(w, lp, id)`: a port's origin and Z axis (the way out) in the axes of placement `lp` (mm).
pub fn place_in(w: &mut W, lp: Id, id: Id) -> R<([f64; 3], [f64; 3])> {
    let pl = w.line(id)?.and_then(|l| l.a("ObjectPlacement").href()).ok_or_else(|| crate::draw::writer::key_err("mep.err.none"))?;
    let m = w.rel_matrix(lp, pl)?;
    Ok(([m[12], m[13], m[14]], [m[8], m[9], m[10]]))
}

/// `portAt(w, id)`: a port's place in its storey's plan mm (its placement sits under its part's, which is the storey's own).
pub fn port_at(w: &mut W, id: Id) -> R<Option<[f64; 3]>> {
    let Some(lp) = w.line(id)?.and_then(|l| l.a("ObjectPlacement").href()) else { return Ok(None) };
    let Some(ax) = w.line(lp)?.and_then(|l| l.a("RelativePlacement").href()) else { return Ok(None) };
    let Some(pt) = w.line(ax)?.and_then(|l| l.a("Location").href()) else { return Ok(None) };
    let Some(ptl) = w.line(pt)? else { return Ok(None) };
    let unit = w.unit_mm;
    let mut out = [0.0, 0.0, 0.0];
    if let JV::L(list) = ptl.a("Coordinates") {
        for (i, c) in list.iter().take(3).enumerate() {
            let n = c.val().number();
            out[i] = (if n.is_finite() { n } else { 0.0 }) * unit;
        }
    }
    Ok(Some(out))
}

/// `portOwner(w, id)`: the part an element's port belongs to (nested, or IFC2X3's port-to-element relation).
pub fn port_owner(w: &mut W, id: Id) -> R<Option<Id>> {
    for rid in w.ids("IFCRELNESTS") {
        if let Some(r) = w.line(rid)?
            && r.a("RelatedObjects").hrefs().contains(&id)
        {
            return Ok(r.a("RelatingObject").href());
        }
    }
    for rid in w.ids("IFCRELCONNECTSPORTTOELEMENT") {
        if let Some(r) = w.line(rid)?
            && r.a("RelatingPort").href() == Some(id)
        {
            return Ok(r.a("RelatedElement").href());
        }
    }
    Ok(None)
}

/// A fixture's connection port (`readFixturePorts`): the ports families wrote on their elements (`CadCraft_Connector`).
#[derive(Debug, Clone, PartialEq)]
pub struct FixturePort {
    pub id: Id,
    pub owner: Id,
    pub storey: Option<Id>,
    pub p: [f64; 3],
    pub dir: [f64; 3],
    pub domain: String,
    pub system: String,
    pub size: f64,
    pub flow: String,
    pub key: String,
    pub fixture: String,
    pub connected: bool,
}

/// `readFixturePorts(w)`: the ports families wrote on their elements (`CadCraft_Connector`), in their storey's plan mm.
pub fn read_fixture_ports(w: &mut W) -> R<Vec<FixturePort>> {
    let mut owner: HashMap<u64, Id> = HashMap::new();
    for rid in w.ids("IFCRELNESTS") {
        if let Some(r) = w.line(rid)?
            && let Some(o) = r.a("RelatingObject").href()
        {
            for h in r.a("RelatedObjects").hrefs() {
                owner.insert(h as u64, o);
            }
        }
    }
    for rid in w.ids("IFCRELCONNECTSPORTTOELEMENT") {
        if let Some(r) = w.line(rid)?
            && let (Some(p), Some(e)) = (r.a("RelatingPort").href(), r.a("RelatedElement").href())
        {
            owner.insert(p as u64, e);
        }
    }
    let list = w.ids("IFCDISTRIBUTIONPORT");
    let so = w.storey_of()?;
    let joined = connected_ports(w)?;
    let mut out: Vec<FixturePort> = Vec::new();
    for id in list {
        let ps = w.read_pset(id, CONNECTOR_PSET)?;
        let el = owner.get(&(id as u64)).copied();
        let (Some(ps), Some(el)) = (ps, el) else { continue };
        let storey = so.get(&cc_io_ifc::model::id_key(el)).copied();
        let Some(st) = storey else { continue };
        let Some(st_lp) = w.line(st)?.and_then(|l| l.a("ObjectPlacement").href()) else { continue };
        let (p, dir) = place_in(w, st_lp, id)?;
        let g_str = |k: &str| ps.get(k).filter(|p| p.truthy()).map(P::string).unwrap_or_default();
        let domain = if ps.get("Domain").map(P::string).as_deref() == Some("duct") { "duct" } else { "pipe" };
        let size_n = ps.get("Size").map(P::number).unwrap_or(f64::NAN);
        let size = (if size_n.is_finite() { size_n } else { 0.0 }) * w.unit_mm;
        let flow = if ps.get("Flow").map(P::string).as_deref() == Some("out") { "out" } else { "in" };
        out.push(FixturePort {
            id,
            owner: el,
            storey,
            p,
            dir,
            domain: domain.to_string(),
            system: g_str("System"),
            size,
            flow: flow.to_string(),
            key: g_str("Key"),
            fixture: g_str("Fixture"),
            connected: joined.contains(&(id as u64)),
        });
    }
    Ok(out)
}

/// A port to link: its id, its plan-mm position and the element (part or equipment) it belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkPort {
    pub id: Id,
    pub p: [f64; 3],
    pub part: Option<Id>,
}

/// `linkTouching(w, fresh, others)`: connect each fresh port to a port of another part within 0.6 mm (among fresh
/// and others), each port once. Returns how many connections were made.
pub fn link_touching(w: &mut W, fresh: &[LinkPort], others: &[LinkPort]) -> R<usize> {
    let mut all: Vec<LinkPort> = Vec::new();
    all.extend_from_slice(fresh);
    all.extend_from_slice(others);
    let cell =
        |p: [f64; 3]| -> (i64, i64, i64) { (crate::js::round(p[0]) as i64, crate::js::round(p[1]) as i64, crate::js::round(p[2]) as i64) };
    let mut grid: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    for (i, p) in all.iter().enumerate() {
        grid.entry(cell(p.p)).or_default().push(i);
    }
    let mut done: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut n = 0usize;
    for p in fresh {
        if done.contains(&(p.id as u64)) {
            continue;
        }
        let (cx, cy, cz) = cell(p.p);
        let mut near: Vec<&LinkPort> = Vec::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                        for &i in list {
                            near.push(&all[i]);
                        }
                    }
                }
            }
        }
        let q = near.into_iter().find(|o| o.part != p.part && !done.contains(&(o.id as u64)) && dist(o.p, p.p) < 0.6);
        let Some(q) = q else { continue };
        let g = w.guid();
        let oh = w.owner_history();
        w.make("IFCRELCONNECTSPORTS", vec![g, oh, JV::Null, JV::Null, JV::H(p.id), JV::H(q.id), JV::Null])?;
        done.insert(p.id as u64);
        done.insert(q.id as u64);
        n += 1;
    }
    Ok(n)
}

/// `joinPorts(w, storey, portIds)`: new ports of an element (ids) connected to the free run ports and element ports of
/// their storey that they touch.
pub fn join_ports(w: &mut W, storey: Option<Id>, port_ids: &[Id]) -> R<usize> {
    if port_ids.is_empty() {
        return Ok(0);
    }
    let Some(st) = storey else { return Ok(0) };
    let lp = w.line(st)?.and_then(|l| l.a("ObjectPlacement").href()).unwrap_or(0.0);
    let mut fresh: Vec<LinkPort> = Vec::new();
    for &id in port_ids {
        let (p, _dir) = place_in(w, lp, id)?;
        fresh.push(LinkPort { id, p, part: port_owner(w, id)? });
    }
    let joined = connected_ports(w)?;
    let mine: std::collections::HashSet<u64> = port_ids.iter().map(|i| *i as u64).collect();
    let mut others: Vec<LinkPort> = Vec::new();
    let mut parts: Vec<Id> = Vec::new();
    for r in read_runs(w)? {
        if r.storey == storey {
            parts.extend(r.parts.iter().copied());
        }
    }
    for id in ports_of_parts(w, &parts)? {
        if joined.contains(&(id as u64)) {
            continue;
        }
        if let Some(p) = port_at(w, id)? {
            others.push(LinkPort { id, p, part: port_owner(w, id)? });
        }
    }
    for q in read_fixture_ports(w)? {
        if q.storey == storey && !q.connected && !mine.contains(&(q.id as u64)) {
            others.push(LinkPort { id: q.id, p: q.p, part: Some(q.owner) });
        }
    }
    link_touching(w, &fresh, &others)
}

/// `connectPorts(w, storey, runs, eqs, fresh)`: the runs' new ports and the equipment's free ports look for a free port
/// within 0.6 mm among the new ones, the kept runs' free ports, the other free equipment/fixture ports of the storey.
pub fn connect_ports(
    w: &mut W,
    storey: Option<Id>,
    runs: &[Run],
    eqs: &[crate::mep_equipment::ReadEquipment],
    fresh: &[MadePort],
    reg: Option<&SpecRegistry>,
) -> R<()> {
    let joined = connected_ports(w)?;
    let fresh_ids: std::collections::HashSet<u64> = fresh.iter().map(|p| p.id as u64).collect();
    let mut kept_parts: Vec<Id> = Vec::new();
    for r in runs {
        kept_parts.extend(r.parts.iter().copied());
    }
    let mut kept: Vec<LinkPort> = Vec::new();
    for id in ports_of_parts(w, &kept_parts)? {
        if joined.contains(&(id as u64)) || fresh_ids.contains(&(id as u64)) {
            continue;
        }
        if let Some(p) = port_at(w, id)? {
            kept.push(LinkPort { id, p, part: port_owner(w, id)? });
        }
    }
    let mut eq_free: Vec<LinkPort> = Vec::new();
    for e in eqs {
        let Ok(placed) = crate::mep_equipment::ports_at(&e.kind, &e.values, e.x, e.y, e.z, e.rot) else { continue };
        let mut at: HashMap<String, [f64; 3]> = HashMap::new();
        for p in &placed {
            at.insert(p.port.name.clone(), p.at);
        }
        for pid in crate::mep_equipment::ports_of_element(w, e.id)? {
            if joined.contains(&(pid as u64)) {
                continue;
            }
            let nm =
                w.read_pset(pid, crate::mep_equipment::PORT_PSET)?.and_then(|ps| ps.get("PortName").map(P::string)).unwrap_or_default();
            if let Some(&p) = at.get(&nm) {
                eq_free.push(LinkPort { id: pid, p, part: Some(e.id) });
            }
        }
    }
    // other elements' free ports with a CadCraft_Port set, from their placements
    let mine: std::collections::HashSet<u64> = eqs.iter().map(|e| e.id as u64).collect();
    if !fresh.is_empty() || eqs.iter().any(|e| e.kind == "manifold") {
        for p in crate::mep_ports::read_ports(w, reg)? {
            if p.role == "equipment"
                && p.connected_to.is_none()
                && p.storey == storey
                && p.owner.map_or(true, |o| !mine.contains(&(o as u64)))
                && let Some(at) = p.at
            {
                eq_free.push(LinkPort { id: p.id, p: at, part: p.owner });
            }
        }
    }
    // and the free ports of elements placed from families (a basin's drain, a fan's outlet)
    let mut fixtures: Vec<LinkPort> = Vec::new();
    for q in read_fixture_ports(w)? {
        if q.storey == storey && !q.connected {
            fixtures.push(LinkPort { id: q.id, p: q.p, part: Some(q.owner) });
        }
    }
    let mut seekers: Vec<LinkPort> = fresh.iter().map(|p| LinkPort { id: p.id, p: p.p, part: Some(p.part) }).collect();
    seekers.extend(eq_free);
    if seekers.is_empty() {
        return Ok(());
    }
    let mut others = kept;
    others.extend(fixtures);
    link_touching(w, &seekers, &others)?;
    Ok(())
}

fn jnum(x: f64) -> J {
    if !x.is_finite() {
        return J::Null;
    }
    let r = if x == 0.0 { 0.0 } else { x };
    if r.fract() == 0.0 && r.abs() < 9e15 { J::from(r as i64) } else { serde_json::Number::from_f64(r).map(J::Number).unwrap_or(J::Null) }
}

/// The spool planner's view of a run (`SpoolRun`): its definition and corners with slope applied.
pub fn spool_run(r: &Run) -> crate::mep_spools::SpoolRun {
    crate::mep_spools::SpoolRun {
        guid: r.guid.clone(),
        kind: r.kind.clone(),
        mat: r.mat.clone(),
        cls: r.cls.clone(),
        size: r.size.clone(),
        system: r.system.clone(),
        line: r.line.clone(),
        spool_max: r.spool_max,
        field_welds: r.field_welds.clone(),
        verts: crate::mep_layout::run_vertices(r),
    }
}

/// The spool planner's view of a layout's parts.
pub fn spool_parts(parts: &[LayoutPart]) -> Vec<crate::mep_spools::LayoutPart> {
    parts
        .iter()
        .map(|p| match p {
            LayoutPart::Segment { a, b, .. } => crate::mep_spools::LayoutPart::segment(*a, *b),
            LayoutPart::Bend { b, .. } => crate::mep_spools::LayoutPart::bend(b.p0, b.p1, b.r, b.th),
            LayoutPart::Tee { at, d, m, .. } => crate::mep_spools::LayoutPart::tee(*at, *d, *m),
            LayoutPart::Reducer { a, b, .. } => {
                crate::mep_spools::LayoutPart { kind: "reducer".into(), a: *a, b: *b, ..Default::default() }
            }
            LayoutPart::Valve { a, b, .. } => crate::mep_spools::LayoutPart { kind: "valve".into(), a: *a, b: *b, ..Default::default() },
        })
        .collect()
}

/// A run prepared for planning: its definition, its layout input (section + vertices, with the spool weld cuts the
/// plan sets) and the spool breaks `planLayout` found.
#[derive(Debug, Clone)]
pub struct PlannedRun {
    pub run: Run,
    pub lay: crate::mep_layout::LayRun,
    pub breaks: Vec<crate::mep_spools::SpoolBreak>,
}

/// `planLayout`'s preparation of one run: `{ ...r, sec: sectionOf(r), verts: runVertices(r) }` (weld cuts and breaks start empty).
pub fn plan_run(r: &Run, reg: Option<&SpecRegistry>) -> PlannedRun {
    PlannedRun { run: r.clone(), lay: crate::mep_layout::LayRun::from_run(r, reg), breaks: Vec::new() }
}

fn layout_of(prs: &[PlannedRun]) -> crate::mep_layout::LayoutResult {
    let ls: Vec<crate::mep_layout::LayRun> = prs.iter().map(|p| p.lay.clone()).collect();
    crate::mep_layout::mep_layout(&ls, None)
}

/// `refuseLayout(L)`'s error: a catalog key and its fills (`mep.err.short.at` names the leg, the fittings, the room
/// they need and the leg's length; any other error keeps its key), with the layout's `detail` when it was a short leg.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutRefusal {
    pub key: &'static str,
    pub fill: BTreeMap<String, String>,
    pub detail: Option<crate::mep_layout::ShortDetail>,
}

/// `refuseLayout(L)`: the refusal of a layout error, or None when the layout is fine.
pub fn refuse_layout(l: &crate::mep_layout::LayoutResult) -> Option<LayoutRefusal> {
    let key = l.error?;
    let Some(d) = &l.detail else {
        return Some(LayoutRefusal { key, fill: BTreeMap::new(), detail: None });
    };
    if key != "mep.err.short" {
        return Some(LayoutRefusal { key, fill: BTreeMap::new(), detail: None });
    }
    // the fittings counted by kind ('valve' when it is a valve, 'weld' for a weld cut)
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    for f in &d.fits {
        let k = if f.kind == "valve" && f.valve.is_some() { "valve" } else { f.kind };
        match counts.iter_mut().find(|(kk, _)| *kk == k) {
            Some((_, n)) => *n += 1,
            None => counts.push((k, 1)),
        }
    }
    let fits: Vec<String> = counts
        .iter()
        .map(|(k, n)| {
            let ns = n.to_string();
            crate::draw::tr::t(&format!("mep.fit.n.{k}"), &[("n", &ns)])
        })
        .collect();
    let mm = |x: f64| format!("{} mm", crate::js::num_str(crate::js::max(0.0, crate::js::round(x))));
    let fill = BTreeMap::from([
        ("leg".to_string(), (d.leg + 1).to_string()),
        ("fits".to_string(), fits.join(", ")),
        ("have".to_string(), mm(d.have)),
        ("need".to_string(), mm(d.need)),
        ("length".to_string(), mm(d.length)),
    ]);
    Some(LayoutRefusal { key: "mep.err.short.at", fill, detail: Some(d.clone()) })
}

/// `planLayout(runs)`: the layout of the runs; a spooled steel run's straight pipe is first cut where its spools break
/// and its welds fall (its layout input's `weld_cuts` and the run's `breaks` are set), then laid out again with the
/// cuts. Refuses on a layout error.
pub fn plan_layout(prs: &mut [PlannedRun]) -> Result<crate::mep_layout::LayoutResult, LayoutRefusal> {
    let mut l = layout_of(prs);
    if let Some(r) = refuse_layout(&l) {
        return Err(r);
    }
    if prs.iter().any(|p| crate::mep_spools::spooled(&spool_run(&p.run))) {
        for p in prs.iter_mut() {
            if !crate::mep_spools::spooled(&spool_run(&p.run)) {
                continue;
            }
            let Some(parts) = l.runs.iter().find(|(g, _)| *g == p.lay.guid).map(|(_, ps)| ps.clone()) else { continue };
            let plan = crate::mep_spools::plan_spools(&spool_run(&p.run), &spool_parts(&parts));
            p.lay.weld_cuts = plan.cuts;
            p.breaks = plan.breaks;
        }
        l = layout_of(prs);
        if let Some(r) = refuse_layout(&l) {
            return Err(r);
        }
    }
    Ok(l)
}

/// `fingerprint(r, lay)`: what a run's parts come out as (and what they are made of), as a short hash — unchanged =
/// nothing to write. The JS JSON string is rebuilt exactly (numbers as JSON.stringify prints them, valves as readRuns
/// shapes them) and hashed with FNV-1a over its UTF-16 units: `v1:<8 hex>:<UTF-16 length>`.
pub fn fingerprint(
    r: &Run,
    parts: &[LayoutPart],
    breaks: &[crate::mep_spools::SpoolBreak],
    reg: Option<&SpecRegistry>,
    oems: Option<&OemRegistry>,
) -> String {
    let r3 = |q: [f64; 3]| -> Vec<J> { q.iter().map(|x| jnum(crate::js::round(x * 10.0) / 10.0)).collect() };
    let sp: Option<PipeSpec> = if r.kind == "pipe" { reg.and_then(|g| g.spec_of_material(&r.mat)).cloned() } else { None };
    let fams: Vec<String> = r
        .valves
        .iter()
        .filter_map(|v| v.fam.as_ref())
        .filter(|f| !f.is_empty())
        .map(|fam| match oems.and_then(|g| g.family_by_id(fam)) {
            Some(f) => format!("{}@{}", f.id, f.rev),
            None => String::new(),
        })
        .collect();
    let mut a: Vec<J> = Vec::new();
    a.push(J::String(r.kind.clone()));
    a.push(J::String(r.system.clone()));
    a.push(J::String(r.mat.clone()));
    a.push(J::String(r.cls.clone()));
    a.push(J::String(r.size.clone()));
    a.push(J::String(r.shape.clone()));
    if r.flex {
        a.push(J::String("flex".into()));
    }
    a.push(jnum(crate::js::round(r.w)));
    a.push(jnum(crate::js::round(r.h)));
    a.push(jnum(round_d(or0(r.slope), 9)));
    a.push(jnum(or0(r.flow)));
    let mut vlist: Vec<J> = Vec::new();
    for v in &r.valves {
        let mut m = serde_json::Map::new();
        m.insert("s".into(), jnum(v.s));
        m.insert("kind".into(), J::String(v.kind.clone()));
        if let Some(f) = &v.fam {
            m.insert("fam".into(), J::String(f.clone()));
        } else if let Some(k) = v.kpa {
            if k > 0.0 {
                m.insert("kpa".into(), jnum(k));
            }
        }
        vlist.push(J::Object(m));
    }
    a.push(J::Array(vlist));
    if let Some(sp) = &sp {
        let stamp = reg.map(|g| g.spec_stamp(&sp.id)).unwrap_or_default();
        a.push(J::String(stamp));
        a.push(J::String(sp.standard.clone()));
        a.push(J::String(sp.joint.clone()));
        a.push(sp.roughness.map_or(J::Null, jnum));
        a.push(J::Bool(sp.check));
    }
    if !fams.is_empty() {
        a.push(J::Array(fams.into_iter().map(J::String).collect()));
    }
    if crate::mep_spools::spooled(&spool_run(r)) {
        a.push(jnum(r.spool_max));
        a.push(J::String(r.line.clone()));
        let bl: Vec<J> = breaks.iter().map(|b| J::Array(vec![jnum(crate::js::round(b.s * 10.0)), J::String(b.kind.to_string())])).collect();
        a.push(J::Array(bl));
    }
    let mut plist: Vec<J> = Vec::new();
    for p in parts {
        let mut pa: Vec<J> = Vec::new();
        pa.push(J::String(p.kind().to_string()));
        for q in p.ports() {
            pa.extend(r3(q.p));
        }
        match p {
            LayoutPart::Tee { branch_sec, .. } => pa.push(J::String(branch_sec.label.clone())),
            LayoutPart::Reducer { from, to, .. } => pa.push(J::Array(vec![J::String(from.label.clone()), J::String(to.label.clone())])),
            LayoutPart::Valve { valve, .. } => pa.push(J::String(valve.kind.clone())),
            _ => pa.push(J::String(String::new())),
        }
        plist.push(J::Array(pa));
    }
    a.push(J::Array(plist));
    let s = J::Array(a).to_string();
    let units: Vec<u16> = s.encode_utf16().collect();
    let mut h: u32 = 0x811c_9dc5;
    for u in &units {
        h ^= *u as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("v1:{h:08x}:{}", units.len())
}

/// `writeChanged(w, storey, runs, fresh)`: the runs whose parts come out differently (no stored `Layout` fingerprint,
/// or a different part count) are written again — their old parts and ports dropped, new parts written and aggregated
/// to the run, spool psets on a spooled run, `Qto_CadCraftMepRun` (length, part count), `CadCraft_MepRun.Layout`, the
/// system found/made and the parts assigned; unchanged runs keep their lines. Returns how many runs were written.
/// (A refused layout returns its catalog key as the error message; use [`plan_layout`] for the refusal's fills.)
pub fn write_changed(
    w: &mut W,
    ctx: &mut WriteCtx,
    storey: Id,
    prs: &mut [PlannedRun],
    fresh: &mut Vec<MadePort>,
    reg: Option<&SpecRegistry>,
    oems: Option<&OemRegistry>,
) -> R<usize> {
    let l = match plan_layout(prs) {
        Ok(l) => l,
        Err(r) => return Err(crate::api::JsErr(r.key.to_string())),
    };
    let mut changed: Vec<usize> = Vec::new();
    for (i, p) in prs.iter().enumerate() {
        let Some((_, parts)) = l.runs.iter().find(|(g, _)| *g == p.lay.guid) else {
            changed.push(i);
            continue;
        };
        let fp = fingerprint(&p.run, parts, &p.breaks, reg, oems);
        let stored = w.read_pset(p.run.id, RUN_PSET)?.and_then(|ps| ps.get("Layout").map(P::string));
        if stored.as_deref() != Some(fp.as_str()) || p.run.parts.len() != parts.len() {
            changed.push(i);
        }
    }
    if changed.is_empty() {
        return Ok(0);
    }
    let mut old_parts: Vec<Id> = Vec::new();
    for &i in &changed {
        old_parts.extend(prs[i].run.parts.iter().copied());
    }
    if !old_parts.is_empty() {
        let mut all = old_parts.clone();
        all.extend(ports_of_parts(w, &old_parts)?);
        w.drop_product(&all)?;
    }
    let lp = w.line(storey)?.and_then(|l| l.a("ObjectPlacement").href()).unwrap_or(0.0);
    let mut by_sys: Vec<(Id, Vec<Id>)> = Vec::new();
    for &i in &changed {
        let Some(parts) = l.runs.iter().find(|(g, _)| *g == prs[i].lay.guid).map(|(_, ps)| ps.clone()) else { continue };
        let Some(sec) = section_of(&prs[i].run, reg) else { continue };
        let mut kids: Vec<Id> = Vec::new();
        let mut length = 0.0;
        for part in &parts {
            let m = write_part(w, ctx, &prs[i].run, &sec, part, lp, reg, oems)?;
            kids.push(m.id);
            fresh.extend(m.ports);
            if let LayoutPart::Segment { a, b, .. } = part {
                length += dist(*a, *b);
            }
        }
        if !kids.is_empty() {
            let g = w.guid();
            let oh = w.owner_history();
            let related = JV::L(kids.iter().map(|k| JV::H(*k)).collect());
            w.make("IFCRELAGGREGATES", vec![g, oh, JV::Null, JV::Null, JV::H(prs[i].run.id), related])?;
        }
        if crate::mep_spools::spooled(&spool_run(&prs[i].run)) {
            let sr = spool_run(&prs[i].run);
            let sparts = spool_parts(&parts);
            for sp in crate::mep_spools::assign_spools(&sr, &sparts, &prs[i].breaks) {
                for &pi in &sp.parts {
                    let Some(kid) = kids.get(pi).copied() else { continue };
                    let pk = parts.get(pi).map(LayoutPart::kind).unwrap_or("");
                    let rows = vec![
                        ("SpoolId".to_string(), "IFCLABEL".to_string(), P::s(&sp.id)),
                        ("Run".to_string(), "IFCLABEL".to_string(), P::s(&prs[i].run.guid)),
                        ("Index".to_string(), "IFCINTEGER".to_string(), P::Num(sp.index as f64)),
                        ("StartMm".to_string(), "IFCREAL".to_string(), P::Num(round_d(sp.s0, 3))),
                        ("EndMm".to_string(), "IFCREAL".to_string(), P::Num(round_d(sp.s1, 3))),
                        ("Part".to_string(), "IFCLABEL".to_string(), P::s(pk)),
                    ];
                    w.upsert_pset(kid, crate::mep_spools::SPOOL_PSET, &rows)?;
                }
            }
        }
        w.upsert_qto(
            prs[i].run.id,
            "Qto_CadCraftMepRun",
            &[("Length".to_string(), "length", length), ("Parts".to_string(), "count", kids.len() as f64)],
        )?;
        let fp = fingerprint(&prs[i].run, &parts, &prs[i].breaks, reg, oems);
        w.upsert_pset(prs[i].run.id, RUN_PSET, &[("Layout".to_string(), "IFCLABEL".to_string(), P::s(&fp))])?;
        let sys = crate::mep_systems::system_for(w, &prs[i].run.kind, &prs[i].run.system)?;
        match by_sys.iter_mut().find(|(s, _)| *s == sys) {
            Some((_, v)) => v.extend(kids),
            None => by_sys.push((sys, kids)),
        }
    }
    for (sys, parts) in &by_sys {
        crate::mep_systems::assign_to_system(w, *sys, parts)?;
    }
    Ok(changed.len())
}

static NOTES: std::sync::Mutex<Vec<J>> = std::sync::Mutex::new(Vec::new());

/// `takeMepNotes()`: the notes of the last regen (moved network rerouted, ends left open), clearing them.
pub fn take_mep_notes() -> Vec<J> {
    match NOTES.lock() {
        Ok(mut m) => std::mem::take(&mut *m),
        Err(_) => Vec::new(),
    }
}
fn push_note(n: J) {
    if let Ok(mut m) = NOTES.lock() {
        m.push(n);
    }
}

fn default_run(guid: &str, kind: &str) -> Run {
    Run {
        id: 0.0,
        guid: guid.to_string(),
        storey: None,
        kind: kind.to_string(),
        system: if kind == "duct" { "supply".into() } else { "cw".into() },
        points: Vec::new(),
        mat: String::new(),
        cls: String::new(),
        size: String::new(),
        shape: "rect".into(),
        flex: false,
        w: 0.0,
        h: 0.0,
        slope: 0.0,
        flow: 0.0,
        role: "branch".into(),
        junction: None,
        valves: Vec::new(),
        ends: [None, None],
        instruments: Vec::new(),
        instruments_set: false,
        insulation: 0.0,
        spool_max: 0.0,
        line: String::new(),
        open_why: String::new(),
        open_why_set: false,
        field_welds: Vec::new(),
        parts: Vec::new(),
    }
}

/// A valve as `readRuns` shapes it in JSON (`{s, kind}` / `{s, kind, fam}` / `{s, kind, kpa}`), for the re-router.
fn valve_json(v: &RunValve) -> J {
    let mut m = serde_json::Map::new();
    m.insert("s".into(), jnum(v.s));
    m.insert("kind".into(), J::String(v.kind.clone()));
    if let Some(f) = &v.fam {
        m.insert("fam".into(), J::String(f.clone()));
    } else if let Some(k) = v.kpa {
        if k > 0.0 {
            m.insert("kpa".into(), jnum(k));
        }
    }
    J::Object(m)
}

fn valves_from_json(values: &[J]) -> Vec<RunValve> {
    let mut out: Vec<RunValve> = Vec::new();
    for v in values {
        let Some(o) = v.as_object() else { continue };
        let Some(s) = o.get("s").and_then(J::as_f64).filter(|x| x.is_finite()) else { continue };
        let Some(kind) = o.get("kind").and_then(J::as_str) else { continue };
        let fam = o.get("fam").and_then(J::as_str).map(str::to_string);
        let kpa = o.get("kpa").and_then(|k| k.as_f64().or_else(|| k.as_str().map(crate::js::str_num))).filter(|k| *k > 0.0);
        out.push(RunValve { s, kind: kind.to_string(), fam, kpa });
    }
    out
}

fn reroute_run(r: &Run) -> crate::mep_reroute::RerouteRun {
    let end =
        |e: &Option<crate::mep_model::RunEnd>| e.as_ref().map(|x| crate::mep_reroute::PortRef { eq: x.eq.clone(), port: x.port.clone() });
    crate::mep_reroute::RerouteRun {
        guid: r.guid.clone(),
        id: Some(r.id),
        kind: r.kind.clone(),
        points: r.points.clone(),
        ends: [end(&r.ends[0]), end(&r.ends[1])],
        flow: r.flow,
        shape: r.shape.clone(),
        w: r.w,
        h: r.h,
        valves: r.valves.iter().map(valve_json).collect(),
    }
}

/// The run a re-router candidate stands for (its own points and section from the candidate, the rest of the original
/// run with the same GlobalId).
fn run_of_reroute(x: &crate::mep_reroute::RerouteRun, originals: &[Run]) -> Run {
    let mut run = originals
        .iter()
        .find(|o| o.guid == x.guid)
        .or_else(|| x.id.and_then(|id| originals.iter().find(|o| o.id == id)))
        .cloned()
        .unwrap_or_else(|| default_run(&x.guid, &x.kind));
    run.points = x.points.clone();
    run.shape = x.shape.clone();
    run.w = x.w;
    run.h = x.h;
    run.flow = x.flow;
    run
}

/// The layout of a list of runs: the refused run's GlobalId (or the error key), or None when it lays out.
fn layout_refuses(runs: &[Run], reg: Option<&SpecRegistry>) -> Option<String> {
    let ls: Vec<LayRun> = runs.iter().map(|r| LayRun::from_run(r, reg)).collect();
    let l = crate::mep_layout::mep_layout(&ls, None);
    l.error.map(|k| l.detail.as_ref().map(|d| d.run.clone()).unwrap_or_else(|| k.to_string()))
}

/// `makeRunElement(w, storey, s)`: a new run's `IfcElementAssembly` (contained in its storey by its own relation, its
/// definition in `CadCraft_MepRun`), the GlobalId taken from `s.guid` or made. Some parts follow (`regenMep`).
pub fn make_run_element(w: &mut W, storey: Id, s: &mut Run, reg: Option<&SpecRegistry>) -> R<Id> {
    let st_lp = w.line(storey)?.and_then(|l| l.a("ObjectPlacement").href()).unwrap_or(0.0);
    let g = w.gid(if s.guid.is_empty() { None } else { Some(s.guid.as_str()) });
    s.guid = g.clone();
    let base = crate::draw::tr::t0(if s.kind == "duct" { "mep.run.duct" } else { "mep.run.pipe" });
    let sec_label = section_of(s, reg).map(|x| x.label).unwrap_or_default();
    let name = format!("{} {} {}", base, sec_label, system_label(&s.kind, &s.system));
    let obj = crate::draw::tr::t0(if s.kind == "duct" { "mep.run.duct" } else { "mep.run.pipe" });
    let gv = w.gid_jv(&g);
    let oh = w.owner_history();
    let name_l = w.l(&name);
    let ot = w.l(if s.kind == "duct" { "Duct run" } else { "Pipe run" });
    let pl = w.place_at(Some(st_lp), 0.0, 0.0, 0.0, 0.0)?;
    let id = w.make("IFCELEMENTASSEMBLY", vec![gv, oh, name_l, JV::Null, ot, JV::H(pl), JV::Null, JV::Null, JV::e("USERDEFINED")])?;
    let _ = obj;
    w.note_guid(&g, id);
    let g2 = w.guid();
    let oh2 = w.owner_history();
    w.make("IFCRELCONTAINEDINSPATIALSTRUCTURE", vec![g2, oh2, JV::Null, JV::Null, JV::L(vec![JV::H(id)]), JV::H(storey)])?;
    write_def(w, id, s, reg)?;
    Ok(id)
}

/// `regenMep(w, storey)`: the storey's runs are made again. Equipment-fixed ends first go where their ports now are and
/// the network follows square (`mep_follow`), else the network is routed again between its fixed ends (`mep_reroute`);
/// where neither works only the ends move and each end left open says which branch and why (`OpenWhy`, a note); then
/// `writeChanged` writes what changed, `connectPorts` joins touching ports, empty systems are dropped. `obstacles` is the
/// caller's obstacle hook for the re-router. A refused move returns Err with `mep.err.move.noroute|<why text>`.
pub fn regen_mep(
    w: &mut W,
    ctx: &mut WriteCtx,
    storey: Id,
    reg: Option<&SpecRegistry>,
    oems: Option<&OemRegistry>,
    obstacles: &[crate::mep_route::Box3],
) -> R<usize> {
    regen_mep_opt(w, ctx, Some(storey), reg, oems, obstacles)
}

/// `regenMep` for a storey that may not be known (`r.storey`): the runs and equipment whose storey is `storey`.
pub fn regen_mep_opt(
    w: &mut W,
    ctx: &mut WriteCtx,
    storey: Option<Id>,
    reg: Option<&SpecRegistry>,
    oems: Option<&OemRegistry>,
    obstacles: &[crate::mep_route::Box3],
) -> R<usize> {
    let mut runs: Vec<Run> = read_runs(w)?.into_iter().filter(|r| r.storey == storey).collect();
    let eqs: Vec<crate::mep_equipment::ReadEquipment> =
        crate::mep_equipment::read_equipment_ifc(w)?.into_iter().filter(|e| e.storey == storey).collect();
    let mut eq_ports: BTreeMap<String, crate::mep_equipment::PlacedPort> = BTreeMap::new();
    for e in &eqs {
        if let Ok(ps) = crate::mep_equipment::ports_at(&e.kind, &e.values, e.x, e.y, e.z, e.rot) {
            for p in ps {
                eq_ports.insert(format!("{}#{}", e.guid, p.port.name), p);
            }
        }
    }
    // FX.813: a run end fixed to a port goes where the port now is, and the rest of the network follows square
    let mut moves: Vec<(usize, usize, [f64; 3])> = Vec::new();
    for (ri, r) in runs.iter().enumerate() {
        for k in 0..2 {
            let Some(f) = &r.ends[k] else { continue };
            let Some(p) = eq_ports.get(&format!("{}#{}", f.eq, f.port)) else { continue };
            let i = if k == 1 { r.points.len().saturating_sub(1) } else { 0 };
            let Some(cur) = r.points.get(i) else { continue };
            if dist(*cur, p.at) > 0.05 {
                moves.push((ri, k, [round_d(p.at[0], 3), round_d(p.at[1], 3), round_d(p.at[2], 3)]));
            }
        }
    }
    if !moves.is_empty() {
        if let Ok(mut m) = NOTES.lock() {
            m.clear();
        }
        let before: Vec<Vec<[f64; 3]>> = runs.iter().map(|r| r.points.clone()).collect();
        let originals: Vec<Run> = runs.clone();
        let mut seeds: Vec<usize> = Vec::new();
        for (ri, _, _) in &moves {
            if !seeds.contains(ri) {
                seeds.push(*ri);
            }
        }
        let rr: Vec<crate::mep_reroute::RerouteRun> = runs.iter().map(reroute_run).collect();
        let net = crate::mep_reroute::network_of(&rr, &seeds, 2.0);
        let open_before = crate::mep_reroute::open_ends(&net, &rr, 2.0);
        // the layout check for follow and for the re-router: the refused run's GlobalId, or the error key
        let ok = |rs: &[crate::mep_reroute::RerouteRun]| -> Option<String> {
            let ls: Vec<LayRun> = rs.iter().map(|x| LayRun::from_run(&run_of_reroute(x, &originals), reg)).collect();
            let l = crate::mep_layout::mep_layout(&ls, None);
            l.error.map(|k| l.detail.as_ref().map(|d| d.run.clone()).unwrap_or_else(|| k.to_string()))
        };
        let mut fruns: Vec<crate::mep_follow::FollowRun> = runs
            .iter()
            .map(|r| crate::mep_follow::FollowRun {
                guid: r.guid.clone(),
                kind: r.kind.clone(),
                points: r.points.clone(),
                ends: [r.ends[0].is_some(), r.ends[1].is_some()],
            })
            .collect();
        let fmoves: Vec<crate::mep_follow::FollowMove> =
            moves.iter().map(|(ri, k, to)| crate::mep_follow::FollowMove { run: runs[*ri].guid.clone(), end: *k, to: *to }).collect();
        let mut check = |rs: &[crate::mep_follow::FollowRun]| -> Option<String> {
            let cand: Vec<Run> = rs
                .iter()
                .map(|f| {
                    let mut run = originals.iter().find(|o| o.guid == f.guid).cloned().unwrap_or_else(|| default_run(&f.guid, &f.kind));
                    run.points = f.points.clone();
                    run
                })
                .collect();
            layout_refuses(&cand, reg)
        };
        let mut touched = crate::mep_follow::follow(&mut fruns, &fmoves, 2.0, 50.0, Some(&mut check));
        if touched.is_some() {
            for (i, f) in fruns.iter().enumerate() {
                runs[i].points = f.points.clone();
            }
            let rr_after: Vec<crate::mep_reroute::RerouteRun> = runs.iter().map(reroute_run).collect();
            let open_after = crate::mep_reroute::open_ends(&net, &rr_after, 2.0);
            if open_after.iter().any(|k| !open_before.contains(k)) {
                touched = None;
                for (i, pts) in before.iter().enumerate() {
                    runs[i].points = pts.clone();
                }
            }
        }
        if let Some(t) = touched {
            for g in &t {
                if let Some(r) = runs.iter().find(|r| &r.guid == g) {
                    write_def(w, r.id, r, reg)?;
                }
            }
        } else {
            for (i, pts) in before.iter().enumerate() {
                runs[i].points = pts.clone();
            }
            let plan = if !open_before.is_empty() {
                crate::mep_reroute::ReroutePlan {
                    ok: false,
                    why: "unsupported".into(),
                    terminal: None,
                    items: Vec::new(),
                    drop: Vec::new(),
                }
            } else {
                let mut ports: BTreeMap<String, crate::mep_reroute::ReroutePort> = BTreeMap::new();
                for (k, p) in &eq_ports {
                    ports.insert(
                        k.clone(),
                        crate::mep_reroute::ReroutePort {
                            at: p.at,
                            axis: p.axis,
                            direction: p.port.direction.to_string(),
                            shape: p.port.shape.to_string(),
                            size: p.port.size,
                            h: p.port.h,
                            kind: p.port.kind.to_string(),
                        },
                    );
                }
                crate::mep_reroute::plan_reroute(&net, &rr, &ports, Some(&ok), obstacles, 2.0)
            };
            if plan.ok {
                let items = plan.items.clone();
                for it in &items {
                    let mut next = run_of_reroute(&it.run, &originals);
                    next.id = it.run.id.unwrap_or(0.0);
                    next.guid = it.run.guid.clone();
                    next.points = it.points.clone();
                    let end = |e: &Option<crate::mep_reroute::PortRef>| {
                        e.as_ref().map(|x| crate::mep_model::RunEnd { eq: x.eq.clone(), port: x.port.clone() })
                    };
                    next.ends = [end(&it.ends[0]), end(&it.ends[1])];
                    next.flow = it.flow;
                    next.shape = it.section.shape.to_string();
                    next.w = it.section.w;
                    next.h = it.section.h;
                    next.valves = valves_from_json(&it.valves);
                    next.open_why = String::new();
                    if it.reuse {
                        write_def(w, next.id, &next, reg)?;
                        relabel(w, next.id, &next, reg)?;
                    } else {
                        next.guid = String::new();
                        make_run_element(w, storey.unwrap_or(0.0), &mut next, reg)?;
                    }
                }
                if !plan.drop.is_empty() {
                    let drop_runs: Vec<Run> =
                        plan.drop.iter().filter_map(|dr| originals.iter().find(|o| o.guid == dr.guid).cloned()).collect();
                    let mut all: Vec<Id> = drop_runs.iter().map(|o| o.id).collect();
                    let gone: Vec<Id> = drop_runs.iter().flat_map(|o| o.parts.clone()).collect();
                    all.extend(gone.iter().copied());
                    all.extend(ports_of_parts(w, &gone)?);
                    w.drop_product(&all)?;
                }
                runs = read_runs(w)?.into_iter().filter(|r| r.storey == storey).collect();
                let src = plan.items.iter().find_map(|i| i.ends[0].as_ref());
                let tag = src.and_then(|s| eqs.iter().find(|e| e.guid == s.eq)).map(|e| e.tag.clone()).unwrap_or_default();
                push_note(serde_json::json!({"key": "mep.move.rerouted", "fill": {"n": items.len(), "tag": tag}}));
            } else {
                for (ri, k, to) in &moves {
                    let i = if *k == 1 { runs[*ri].points.len().saturating_sub(1) } else { 0 };
                    if let Some(q) = runs[*ri].points.get_mut(i) {
                        *q = *to;
                    }
                }
                // not even the ends alone can move without breaking the layout: refused, nothing changes
                if let Some(bad) = layout_refuses(&runs, reg) {
                    let _ = bad;
                    let why =
                        crate::draw::tr::t(&format!("mep.why.{}", if plan.why.is_empty() { "no-route" } else { plan.why.as_str() }), &[]);
                    return Err(crate::api::JsErr(format!("mep.err.move.noroute|{why}")));
                }
                let rr_now: Vec<crate::mep_reroute::RerouteRun> = runs.iter().map(reroute_run).collect();
                let open = crate::mep_reroute::open_ends(&net, &rr_now, 2.0);
                let mut list: Vec<String> = Vec::new();
                for &i in &net {
                    let guid = runs[i].guid.clone();
                    let bad =
                        [0usize, 1].iter().any(|k| open.contains(&format!("{guid}:{k}")) && !open_before.contains(&format!("{guid}:{k}")));
                    let why = if bad { if plan.why.is_empty() { "no-route".to_string() } else { plan.why.clone() } } else { String::new() };
                    if bad || !runs[i].open_why.is_empty() {
                        let mut next = runs[i].clone();
                        next.open_why = why.clone();
                        write_def(w, next.id, &next, reg)?;
                    }
                    if bad {
                        let f = runs[i].ends.iter().find_map(|x| x.as_ref());
                        let tag = f.and_then(|x| eqs.iter().find(|e| e.guid == x.eq)).map(|e| e.tag.clone());
                        let label = tag.unwrap_or_else(|| crate::draw::tr::t0("mep.move.abranch"));
                        list.push(format!("{} ({})", label, crate::draw::tr::t(&format!("mep.why.{why}"), &[])));
                    }
                }
                for (ri, _, _) in &moves {
                    write_def(w, runs[*ri].id, &runs[*ri], reg)?;
                }
                if !list.is_empty() {
                    push_note(serde_json::json!({"key": "mep.move.open", "fill": {"n": list.len(), "list": list.join("; ")}}));
                }
            }
        }
    }
    let mut fresh: Vec<MadePort> = Vec::new();
    let n = if !runs.is_empty() {
        let mut prs: Vec<PlannedRun> = runs.iter().map(|r| plan_run(r, reg)).collect();
        write_changed(w, ctx, storey.unwrap_or(0.0), &mut prs, &mut fresh, reg, oems)?
    } else {
        crate::mep_systems::drop_empty_systems(w)?;
        0
    };
    connect_ports(w, storey, &runs, &eqs, &fresh, reg)?;
    if !runs.is_empty() {
        crate::mep_systems::drop_empty_systems(w)?;
    }
    Ok(n)
}

fn jstr(o: &serde_json::Map<String, J>, k: &str) -> Option<String> {
    o.get(k).and_then(J::as_str).map(str::to_string)
}
fn jnum_of(o: &serde_json::Map<String, J>, k: &str) -> Option<f64> {
    o.get(k).and_then(|v| v.as_f64().or_else(|| v.as_str().map(crate::js::str_num)))
}
fn jnum_val(v: &J) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().map(crate::js::str_num))
}
fn jpoints(o: &serde_json::Map<String, J>, k: &str) -> Option<Vec<[f64; 3]>> {
    let a = o.get(k)?.as_array()?;
    Some(
        a.iter()
            .map(|q| {
                let c = q.as_array().cloned().unwrap_or_default();
                let g = |i: usize| c.get(i).and_then(jnum_val);
                let x = g(0).unwrap_or(f64::NAN);
                let y = g(1).unwrap_or(f64::NAN);
                let z = g(2).unwrap_or(0.0);
                [if x.is_finite() { x } else { 0.0 }, if y.is_finite() { y } else { 0.0 }, if z.is_finite() && z != 0.0 { z } else { 0.0 }]
            })
            .collect(),
    )
}
fn ends_from_json(v: Option<&J>) -> Option<[Option<RunEnd>; 2]> {
    let a = v?.as_array()?;
    let one = |q: Option<&J>| -> Option<RunEnd> {
        let o = q?.as_object()?;
        Some(RunEnd { eq: o.get("eq")?.as_str()?.to_string(), port: o.get("port")?.as_str()?.to_string() })
    };
    Some([one(a.first()), one(a.get(1))])
}
fn instruments_from_json(a: &[J]) -> Vec<Instrument> {
    let mut out: Vec<Instrument> = Vec::new();
    for x in a {
        let Some(o) = x.as_object() else { continue };
        let s = o.get("s").and_then(jnum_val).unwrap_or(0.0);
        out.push(Instrument {
            s: if s.is_finite() { s } else { 0.0 },
            tag: jstr(o, "tag").unwrap_or_default(),
            kind: jstr(o, "kind").unwrap_or_default(),
            loc: jstr(o, "loc").unwrap_or_default(),
        });
    }
    out
}

/// `{ ...r, ...ch }`: the run fields present in a `changeRun`'s changes (or a run spec read over defaults).
pub fn apply_run_json(r: &mut Run, ch: &J) {
    let Some(o) = ch.as_object() else { return };
    if let Some(s) = jstr(o, "guid") {
        r.guid = s;
    }
    if let Some(s) = jstr(o, "kind") {
        r.kind = s;
    }
    if let Some(s) = jstr(o, "system") {
        r.system = s;
    }
    if let Some(s) = jstr(o, "mat") {
        r.mat = s;
    }
    if let Some(s) = jstr(o, "cls") {
        r.cls = s;
    }
    if let Some(s) = jstr(o, "size") {
        r.size = s;
    }
    if let Some(s) = jstr(o, "shape") {
        r.shape = s;
    }
    if let Some(b) = o.get("flex").and_then(J::as_bool) {
        r.flex = b;
    }
    if let Some(n) = jnum_of(o, "w") {
        r.w = if n.is_finite() { n } else { 0.0 };
    }
    if let Some(n) = jnum_of(o, "h") {
        r.h = if n.is_finite() { n } else { 0.0 };
    }
    if let Some(n) = jnum_of(o, "slope") {
        r.slope = if n.is_finite() { n } else { 0.0 };
    }
    if let Some(n) = jnum_of(o, "flow") {
        r.flow = if n.is_finite() { n } else { 0.0 };
    }
    if let Some(s) = jstr(o, "role") {
        r.role = s;
    }
    if let Some(v) = o.get("junction") {
        r.junction = v.as_str().filter(|s| !s.is_empty()).map(str::to_string);
    }
    if let Some(pts) = jpoints(o, "points") {
        r.points = pts;
    }
    if let Some(a) = o.get("valves").and_then(J::as_array) {
        r.valves = valves_from_json(a);
    }
    if let Some(e) = ends_from_json(o.get("ends")) {
        r.ends = e;
    }
    if let Some(a) = o.get("instruments").and_then(J::as_array) {
        r.instruments = instruments_from_json(a);
    }
    if let Some(b) = o.get("instrumentsSet").and_then(J::as_bool) {
        r.instruments_set = b;
    }
    if let Some(n) = jnum_of(o, "insulation") {
        r.insulation = if n.is_finite() { n } else { 0.0 };
    }
    if let Some(n) = jnum_of(o, "spoolMax") {
        r.spool_max = if n.is_finite() { n } else { 0.0 };
    }
    if let Some(s) = jstr(o, "line") {
        r.line = s;
    }
    if let Some(s) = jstr(o, "openWhy") {
        r.open_why = s;
    }
    if let Some(b) = o.get("openWhySet").and_then(J::as_bool) {
        r.open_why_set = b;
    }
    if let Some(a) = o.get("fieldWelds").and_then(J::as_array) {
        r.field_welds = a.iter().filter_map(jnum_val).filter(|x| x.is_finite()).collect();
    }
}

/// A run built from its JSON spec (`placeRun`'s spec): the JS run object's fields over the defaults.
pub fn run_from_json(v: &J) -> Run {
    let empty = serde_json::Map::new();
    let o = v.as_object().unwrap_or(&empty);
    let mut r = default_run(jstr(o, "guid").as_deref().unwrap_or(""), jstr(o, "kind").as_deref().unwrap_or("pipe"));
    if jstr(o, "system").is_none() {
        r.system = if r.kind == "duct" { "supply".into() } else { "cw".into() };
    }
    apply_run_json(&mut r, v);
    r
}

/// `placeRunIn(w, spec)`'s answer: the run's first part (or the assembly when it has none), the run's parts, the
/// assembly made for it, and the run's GlobalId.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceRun {
    pub id: Id,
    pub ids: Vec<Id>,
    pub created: Id,
    pub guid: String,
}

/// `changeRun`'s answer: the run's first part (or the assembly when it has none) and the run's parts.
#[derive(Debug, Clone, PartialEq)]
pub struct RunOpResult {
    pub id: Id,
    pub ids: Vec<Id>,
}

/// `placeRunIn(w, spec)`: a new run assembly for the spec (its storey by the spec's `storey` GlobalId — `model.err.nolevel`
/// when unknown), then `regenMep` writes its parts. The spec's own `guid` keeps the assembly's GlobalId when given.
pub fn place_run_in(w: &mut W, ctx: &mut WriteCtx, spec: &J, reg: Option<&SpecRegistry>, oems: Option<&OemRegistry>) -> R<PlaceRun> {
    let mut s = run_from_json(spec);
    let storey_guid = spec.get("storey").and_then(J::as_str).unwrap_or("").to_string();
    let Some(storey) = w.by_guid(&storey_guid)? else { return Err(crate::api::JsErr("model.err.nolevel".into())) };
    let created = make_run_element(w, storey, &mut s, reg)?;
    let g = s.guid.clone();
    regen_mep(w, ctx, storey, reg, oems, &[])?;
    let runs = read_runs(w)?;
    let ids = runs.iter().find(|x| x.guid == g).map(|x| x.parts.clone()).unwrap_or_else(|| vec![created]);
    let id = ids.first().copied().unwrap_or(created);
    Ok(PlaceRun { id, ids, created, guid: g })
}

/// `changeRun(guid, ch)`: the run's definition changed by `ch`, relabelled, then `regenMep` for its storey. Answers the
/// run's parts after the change (the first part, or the run's element when it has none — `mep.err.none` when unknown).
pub fn change_run(
    w: &mut W,
    ctx: &mut WriteCtx,
    guid: &str,
    ch: &J,
    reg: Option<&SpecRegistry>,
    oems: Option<&OemRegistry>,
) -> R<RunOpResult> {
    let Some(r) = read_runs(w)?.into_iter().find(|r| r.guid == guid) else { return Err(crate::api::JsErr("mep.err.none".into())) };
    let mut next = r.clone();
    apply_run_json(&mut next, ch);
    write_def(w, r.id, &next, reg)?;
    relabel(w, r.id, &next, reg)?;
    regen_mep_opt(w, ctx, r.storey, reg, oems, &[])?;
    let r2 = read_runs(w)?.into_iter().find(|x| x.guid == guid);
    let ids = r2.as_ref().map(|x| x.parts.clone()).unwrap_or_default();
    let id = ids.first().copied().unwrap_or(r.id);
    Ok(RunOpResult { id, ids })
}

/// `removeRuns(guids)`: the runs (their elements, parts and the parts' ports) dropped, then `regenMep` for every storey
/// they were on (dropping systems left empty).
pub fn remove_runs(w: &mut W, ctx: &mut WriteCtx, guids: &[String], reg: Option<&SpecRegistry>, oems: Option<&OemRegistry>) -> R<()> {
    let rs: Vec<Run> = read_runs(w)?.into_iter().filter(|r| guids.contains(&r.guid)).collect();
    let mut storeys: Vec<Option<Id>> = Vec::new();
    for r in &rs {
        if !storeys.contains(&r.storey) {
            storeys.push(r.storey);
        }
    }
    let parts: Vec<Id> = rs.iter().flat_map(|r| r.parts.clone()).collect();
    if !rs.is_empty() {
        let mut all: Vec<Id> = rs.iter().map(|r| r.id).collect();
        all.extend(parts.iter().copied());
        all.extend(ports_of_parts(w, &parts)?);
        w.drop_product(&all)?;
    }
    for st in &storeys {
        regen_mep_opt(w, ctx, *st, reg, oems, &[])?;
    }
    Ok(())
}

fn make_valve(at: f64, kind: &str, fam: Option<&str>, kpa: Option<f64>) -> RunValve {
    if kind == OEM_KIND {
        RunValve { s: at, kind: kind.to_string(), fam: Some(fam.unwrap_or("").to_string()), kpa: None }
    } else if kind == "regulator" {
        let k = kpa.filter(|k| k.is_finite() && *k > 0.0).unwrap_or(1.75);
        RunValve { s: at, kind: kind.to_string(), fam: None, kpa: Some(k) }
    } else {
        RunValve { s: at, kind: kind.to_string(), fam: None, kpa: None }
    }
}

fn valve_refusal(run_kind: &str, kind: &str) -> &'static str {
    let on = crate::mep_inline::inline_of(kind).map(|i| i.on);
    if run_kind == "duct" && on == Some("pipe") {
        "mep.err.valve.duct"
    } else if run_kind == "pipe" && on == Some("duct") {
        "mep.err.valve.pipe"
    } else {
        "mep.err.valve"
    }
}

/// `addValve(guid, at, kind, fam, kpa)`: an in-line component `at` mm along the run (a regulator starts at 1.75 kPa when
/// no positive pressure is given; a family component takes its family id), refused when it does not fit the run's kind
/// (`mep.err.valve.pipe`/`.duct`/`mep.err.valve`), sorted in along the run, then `regenMep`.
#[allow(clippy::too_many_arguments)]
pub fn add_valve(
    w: &mut W,
    ctx: &mut WriteCtx,
    guid: &str,
    at: f64,
    kind: &str,
    fam: Option<&str>,
    kpa: Option<f64>,
    reg: Option<&SpecRegistry>,
    oems: Option<&OemRegistry>,
) -> R<()> {
    let Some(r) = read_runs(w)?.into_iter().find(|r| r.guid == guid) else { return Err(crate::api::JsErr("mep.err.none".into())) };
    if !crate::mep_model::inline_fits(&r, kind, fam, oems) {
        return Err(crate::api::JsErr(valve_refusal(&r.kind, kind).to_string()));
    }
    let v = make_valve(at, kind, fam, kpa);
    let mut next = r.clone();
    next.valves.push(v);
    next.valves.sort_by(|a, b| a.s.partial_cmp(&b.s).unwrap_or(std::cmp::Ordering::Equal));
    write_def(w, r.id, &next, reg)?;
    regen_mep_opt(w, ctx, r.storey, reg, oems, &[])?;
    Ok(())
}

/// `setRegulatorKpa(guid, index, kpa)`: a gas regulator's outlet pressure (kPa, gauge) — refused (`mep.err.none` when the
/// component is missing, `mep.err.valve` when it is not a regulator or the pressure is not positive). No regen.
pub fn set_regulator_kpa(w: &mut W, guid: &str, index: usize, kpa: f64, reg: Option<&SpecRegistry>) -> R<()> {
    let Some(r) = read_runs(w)?.into_iter().find(|r| r.guid == guid) else { return Err(crate::api::JsErr("mep.err.none".into())) };
    let Some(v) = r.valves.get(index) else { return Err(crate::api::JsErr("mep.err.none".into())) };
    if v.kind != "regulator" || !(kpa.is_finite() && kpa > 0.0) {
        return Err(crate::api::JsErr("mep.err.valve".into()));
    }
    let mut next = r.clone();
    if let Some(x) = next.valves.get_mut(index) {
        x.kpa = Some(kpa);
    }
    write_def(w, r.id, &next, reg)?;
    Ok(())
}

/// `removeValve(guid, index)`: the in-line component removed, then `regenMep`.
pub fn remove_valve(
    w: &mut W,
    ctx: &mut WriteCtx,
    guid: &str,
    index: usize,
    reg: Option<&SpecRegistry>,
    oems: Option<&OemRegistry>,
) -> R<()> {
    let Some(r) = read_runs(w)?.into_iter().find(|r| r.guid == guid) else { return Err(crate::api::JsErr("mep.err.none".into())) };
    let mut next = r.clone();
    next.valves = r.valves.iter().enumerate().filter(|(i, _)| *i != index).map(|(_, v)| v.clone()).collect();
    write_def(w, r.id, &next, reg)?;
    regen_mep_opt(w, ctx, r.storey, reg, oems, &[])?;
    Ok(())
}

/// `replaceValve(guid, index, kind, fam)`: the component at `index` replaced by another kind or a family at the same place
/// along the run (refused as `addValve` refuses), then `regenMep`.
pub fn replace_valve(
    w: &mut W,
    ctx: &mut WriteCtx,
    guid: &str,
    index: usize,
    kind: &str,
    fam: Option<&str>,
    reg: Option<&SpecRegistry>,
    oems: Option<&OemRegistry>,
) -> R<()> {
    let Some(r) = read_runs(w)?.into_iter().find(|r| r.guid == guid) else { return Err(crate::api::JsErr("mep.err.none".into())) };
    let Some(old) = r.valves.get(index) else { return Err(crate::api::JsErr("mep.err.none".into())) };
    let v = if kind == OEM_KIND {
        RunValve { s: old.s, kind: kind.to_string(), fam: Some(fam.unwrap_or("").to_string()), kpa: None }
    } else {
        RunValve { s: old.s, kind: kind.to_string(), fam: None, kpa: None }
    };
    if !crate::mep_model::inline_fits(&r, kind, fam, oems) {
        return Err(crate::api::JsErr(valve_refusal(&r.kind, kind).to_string()));
    }
    let mut next = r.clone();
    if let Some(x) = next.valves.get_mut(index) {
        *x = v;
    }
    write_def(w, r.id, &next, reg)?;
    regen_mep_opt(w, ctx, r.storey, reg, oems, &[])?;
    Ok(())
}

/// A pipe size as `pipeSize` returns it (`sec.p` in a schedule row): the US tables' object, the metric BR/ACR object, or
/// a spec's size row (`pn`, `weight`, `roughnessMm`, `idMm`, `spec`).
fn size_json(p: &crate::mep_pipes::MepSize, reg: Option<&SpecRegistry>) -> J {
    let mut m = serde_json::Map::new();
    m.insert("mat".into(), J::String(p.mat.clone()));
    m.insert("cls".into(), J::String(p.cls.clone()));
    m.insert("size".into(), J::String(p.size.clone()));
    m.insert("od".into(), jnum(p.od));
    m.insert("wall".into(), jnum(p.wall));
    m.insert("id".into(), jnum(p.id));
    if let Some(spec_id) = &p.spec {
        let sp = reg.and_then(|r| r.spec_by_id(spec_id));
        let row = sp.and_then(|s| s.sizes.iter().find(|z| z.name == p.size));
        m.insert("odMm".into(), jnum(p.od_mm));
        m.insert("wallMm".into(), jnum(p.wall_mm));
        m.insert("idMm".into(), jnum(row.map(|z| z.id).unwrap_or(p.od_mm - 2.0 * p.wall_mm)));
        m.insert("dn".into(), p.dn.map_or(J::Null, jnum));
        m.insert("nps".into(), jnum(p.nps));
        m.insert("label".into(), J::String(p.label.clone()));
        m.insert("metric".into(), J::Bool(true));
        m.insert("spec".into(), J::String(spec_id.clone()));
        m.insert("roughnessMm".into(), sp.and_then(|s| s.roughness).map_or(J::Null, jnum));
        m.insert("pn".into(), J::String(row.map(|z| z.pn.clone()).unwrap_or_default()));
        m.insert("weight".into(), row.and_then(|z| z.weight).map_or(J::Null, jnum));
    } else if p.metric {
        m.insert("odMm".into(), jnum(p.od_mm));
        m.insert("wallMm".into(), jnum(p.wall_mm));
        m.insert("dn".into(), p.dn.map_or(J::Null, jnum));
        m.insert("nps".into(), jnum(p.nps));
        m.insert("label".into(), J::String(p.label.clone()));
        m.insert("ref".into(), p.ref_size.clone().map_or(J::Null, J::String));
        m.insert("metric".into(), J::Bool(true));
    } else {
        m.insert("dn".into(), p.dn.map_or(J::Null, jnum));
        m.insert("nps".into(), jnum(p.nps));
    }
    J::Object(m)
}

fn bump_row(m: &mut serde_json::Map<String, J>, length: f64, area: f64, id: Id) {
    let n = m.get("n").and_then(J::as_f64).unwrap_or(0.0);
    m.insert("n".into(), jnum(n + 1.0));
    let l = m.get("length").and_then(J::as_f64).unwrap_or(0.0);
    m.insert("length".into(), jnum(l + length));
    let a = m.get("area").and_then(J::as_f64).unwrap_or(0.0);
    m.insert("area".into(), jnum(a + area));
    if let Some(J::Array(ids)) = m.get_mut("ids") {
        ids.push(jnum(id));
    }
}

/// `runSchedules(w)`: the runs' parts as schedule rows — pipes (system, material, class, size; the size's label, OD and
/// size record), ducts (system, shape or flexible, width and height; the size's label) and fittings and valves (run kind,
/// system, what it is, whether it is a valve or family piece, family name, size, angle and the storey it is contained
/// in). Each row counts its parts, sums the parts' lengths (mm) and a duct row their surface area (mm²), and lists the
/// part ids it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct RunSchedules {
    pub pipes: Vec<J>,
    pub ducts: Vec<J>,
    pub fittings: Vec<J>,
}

/// `runSchedules(w)`.
pub fn run_schedules(w: &mut W, reg: Option<&SpecRegistry>) -> R<RunSchedules> {
    let mut pipes: Vec<(String, serde_json::Map<String, J>)> = Vec::new();
    let mut ducts: Vec<(String, serde_json::Map<String, J>)> = Vec::new();
    let mut fits: Vec<(String, serde_json::Map<String, J>)> = Vec::new();
    let unit = w.unit_mm;
    let so = w.storey_of()?;
    let runs = read_runs(w)?;
    for r in &runs {
        let Some(sec) = section_of(r, reg) else { continue };
        for &id in &r.parts {
            let ps = w.read_pset(id, if r.kind == "pipe" { "CadCraft_Pipe" } else { "CadCraft_Duct" })?;
            if let Some(ps) = ps {
                let lv = ps.get("Length").map(P::number).unwrap_or(f64::NAN);
                let l = (if lv.is_finite() { lv } else { 0.0 }) * unit;
                if r.kind == "pipe" {
                    let key = format!("{}|{}|{}|{}", r.system, r.mat, r.cls, r.size);
                    let idx = match pipes.iter().position(|(k, _)| *k == key) {
                        Some(i) => i,
                        None => {
                            let mut m = serde_json::Map::new();
                            m.insert("system".into(), J::String(r.system.clone()));
                            m.insert("mat".into(), J::String(r.mat.clone()));
                            m.insert("cls".into(), J::String(r.cls.clone()));
                            m.insert("size".into(), J::String(r.size.clone()));
                            m.insert("label".into(), J::String(sec.label.clone()));
                            m.insert("od".into(), sec.od.map_or(J::Null, jnum));
                            let pj =
                                crate::mep_pipes::pipe_size(&r.mat, &r.cls, &r.size, reg).map(|p| size_json(&p, reg)).unwrap_or(J::Null);
                            m.insert("p".into(), pj);
                            m.insert("n".into(), jnum(0.0));
                            m.insert("length".into(), jnum(0.0));
                            m.insert("area".into(), jnum(0.0));
                            m.insert("ids".into(), J::Array(Vec::new()));
                            pipes.push((key, m));
                            pipes.len() - 1
                        }
                    };
                    bump_row(&mut pipes[idx].1, l, 0.0, id);
                } else {
                    let key = format!(
                        "{}|{}|{}|{}",
                        r.system,
                        if sec.flex { "flex".to_string() } else { sec.shape.to_string() },
                        crate::js::num_str(sec.w),
                        crate::js::num_str(sec.h)
                    );
                    let per = if sec.round {
                        PI * sec.w
                    } else if sec.shape == "oval" {
                        PI * sec.h + 2.0 * (sec.w - sec.h)
                    } else {
                        2.0 * (sec.w + sec.h)
                    };
                    let idx = match ducts.iter().position(|(k, _)| *k == key) {
                        Some(i) => i,
                        None => {
                            let mut m = serde_json::Map::new();
                            m.insert("system".into(), J::String(r.system.clone()));
                            m.insert("shape".into(), J::String(sec.shape.to_string()));
                            m.insert("flex".into(), J::Bool(sec.flex));
                            m.insert("label".into(), J::String(sec.label.clone()));
                            m.insert("w".into(), jnum(sec.w));
                            m.insert("h".into(), jnum(sec.h));
                            m.insert("n".into(), jnum(0.0));
                            m.insert("length".into(), jnum(0.0));
                            m.insert("area".into(), jnum(0.0));
                            m.insert("ids".into(), J::Array(Vec::new()));
                            ducts.push((key, m));
                            ducts.len() - 1
                        }
                    };
                    bump_row(&mut ducts[idx].1, l, per * l, id);
                }
                continue;
            }
            let f = match w.read_pset(id, "CadCraft_MepFitting")? {
                Some(f) => Some(f),
                None => w.read_pset(id, "CadCraft_Valve")?,
            };
            let Some(f) = f else { continue };
            let kind = f.get("Kind").filter(|v| v.truthy()).map(P::string).unwrap_or_default();
            let fam_name =
                if kind == OEM_KIND { f.get("Family").filter(|v| v.truthy()).map(P::string).unwrap_or_default() } else { String::new() };
            let size_s = f.get("Size").filter(|v| v.truthy()).map(P::string).unwrap_or_default();
            let ang = f.get("AngleDegrees").filter(|v| !matches!(v, P::Null));
            let ang_s = ang.as_ref().map(|v| v.string()).unwrap_or_default();
            let ang_j = match &ang {
                Some(P::Num(n)) => jnum(*n),
                Some(P::Bool(b)) => J::Bool(*b),
                Some(v) => J::String(v.string()),
                None => J::Null,
            };
            let key = format!("{}|{}|{}|{}|{}|{}", r.kind, r.system, kind, size_s, ang_s, fam_name);
            let idx = match fits.iter().position(|(k, _)| *k == key) {
                Some(i) => i,
                None => {
                    let mut m = serde_json::Map::new();
                    m.insert("kind".into(), J::String(r.kind.clone()));
                    m.insert("system".into(), J::String(r.system.clone()));
                    m.insert("what".into(), J::String(kind.clone()));
                    m.insert("valve".into(), J::Bool(crate::mep_inline::inline_of(&kind).is_some() || kind == OEM_KIND));
                    m.insert("name".into(), J::String(fam_name));
                    m.insert("size".into(), J::String(size_s));
                    m.insert("angle".into(), ang_j);
                    m.insert("storey".into(), so.get(&cc_io_ifc::model::id_key(id)).map_or(J::Null, |s| jnum(*s)));
                    m.insert("n".into(), jnum(0.0));
                    m.insert("length".into(), jnum(0.0));
                    m.insert("area".into(), jnum(0.0));
                    m.insert("ids".into(), J::Array(Vec::new()));
                    fits.push((key, m));
                    fits.len() - 1
                }
            };
            bump_row(&mut fits[idx].1, 0.0, 0.0, id);
        }
    }
    Ok(RunSchedules {
        pipes: pipes.into_iter().map(|(_, m)| J::Object(m)).collect(),
        ducts: ducts.into_iter().map(|(_, m)| J::Object(m)).collect(),
        fittings: fits.into_iter().map(|(_, m)| J::Object(m)).collect(),
    })
}

fn world_pt(m: &[f64; 16], p: [f64; 3]) -> [f64; 3] {
    [
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
    ]
}

fn nominal_of(p: Option<crate::mep_pipes::MepSize>) -> f64 {
    match p {
        Some(p) => {
            if p.metric {
                p.dn.unwrap_or(0.0)
            } else {
                p.nps
            }
        }
        None => 0.0,
    }
}

fn storey_matrix(w: &mut W, storey: Option<Id>, cache: &mut HashMap<u64, [f64; 16]>) -> R<[f64; 16]> {
    let key = storey.unwrap_or(0.0) as u64;
    if let Some(m) = cache.get(&key) {
        return Ok(*m);
    }
    let m = w.storey_world(storey.unwrap_or(0.0))?;
    cache.insert(key, m);
    Ok(m)
}

/// One run of `drainPlan`: its units (UHC under NBR 8160, DFU under the IPC), the smallest size it may not go under, its
/// present size, the size it needs (when any), whether the need is bigger than the present size, whether no size it is
/// made in carries the load, and the nominal it ends up at.
#[derive(Debug, Clone, PartialEq)]
pub struct DrainPlanRow {
    pub id: Id,
    pub guid: String,
    pub std: &'static str,
    pub units: f64,
    pub floor: f64,
    pub size: String,
    pub need: Option<String>,
    pub need_nominal: Option<f64>,
    pub grow: bool,
    pub toobig: bool,
    pub after: f64,
}

/// `drainPlan(w)`'s Map: the rows in `upstreamFirst` order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainPlan {
    pub rows: Vec<DrainPlanRow>,
}

impl DrainPlan {
    pub fn get(&self, guid: &str) -> Option<&DrainPlanRow> {
        self.rows.iter().find(|r| r.guid == guid)
    }
}

/// `drainPlan(w)`: the sanitary runs (world mm) and the plumbing fixtures' drain connectors sized by `mep_drainage`: each
/// run's units, the smallest size it may not go under (NBR: the fixtures' DN and a building drain's DN 100; IPC: the
/// fixtures' trap) lifted by what flows into it, and the smallest size of its material that carries them.
pub fn drain_plan(w: &mut W, reg: Option<&SpecRegistry>) -> R<DrainPlan> {
    let mut cache: HashMap<u64, [f64; 16]> = HashMap::new();
    let mut druns: Vec<crate::mep_drainage::DrainRun> = Vec::new();
    let mut by: Vec<Run> = Vec::new();
    for r in &read_runs(w)? {
        if !(r.kind == "pipe" && r.system == "san") {
            continue;
        }
        let Some(sec) = section_of(r, reg) else { continue };
        let m = storey_matrix(w, r.storey, &mut cache)?;
        let verts: Vec<[f64; 3]> = crate::mep_layout::run_vertices(r).iter().map(|q| world_pt(&m, *q)).collect();
        druns.push(crate::mep_drainage::DrainRun { guid: r.guid.clone(), od: sec.od.unwrap_or(0.0), verts });
        by.push(r.clone());
    }
    let mut fixtures: Vec<crate::mep_drainage::DrainFixture> = Vec::new();
    for q in read_fixture_ports(w)? {
        if q.domain == "pipe" && q.system == "san" && q.flow == "out" && !q.fixture.is_empty() {
            let m = storey_matrix(w, q.storey, &mut cache)?;
            fixtures.push(crate::mep_drainage::DrainFixture { id: q.id, p: world_pt(&m, q.p), size: q.size, kind: q.fixture.clone() });
        }
    }
    let net = crate::mep_drainage::drain_network(&druns, &fixtures);
    let mut plan: Vec<(String, DrainPlanRow)> = Vec::new();
    for g in crate::mep_drainage::upstream_first(&net) {
        let Some(r) = by.iter().find(|r| r.guid == g) else { continue };
        let Some(n) = net.get(&g) else { continue };
        let std = crate::mep_pipes::standard_of(&r.mat);
        let units = if std == "br" { n.uhc } else { n.dfu };
        let sizes: Vec<(String, f64)> = crate::mep_pipes::sizes_for(&r.mat, &r.cls, reg)
            .into_iter()
            .map(|key| {
                let nominal = nominal_of(crate::mep_pipes::pipe_size(&r.mat, &r.cls, &key, reg));
                (key, nominal)
            })
            .collect();
        let mut floor = if std == "br" {
            crate::js::max(n.min_dn, if r.role == "main" { crate::mep_drainage::MAIN_MIN_DN } else { 0.0 })
        } else {
            n.min_in
        };
        for u in &n.up {
            if let Some(q) = plan.iter().find(|(k, _)| k == u).map(|(_, q)| q)
                && q.std == std
            {
                floor = crate::js::max(floor, q.after);
            }
        }
        let now = nominal_of(crate::mep_pipes::pipe_size(&r.mat, &r.cls, &r.size, reg));
        let need =
            if units > 0.0 || floor > 0.0 { crate::mep_drainage::smallest_size(std, &sizes, units, r.slope, &r.role, floor) } else { None };
        let need_nominal = need.map(|i| sizes[i].1);
        let grow = need_nominal.is_some_and(|nn| nn > now + 1e-9);
        let toobig = (units > 0.0 || floor > 0.0) && need.is_none();
        let after = if grow { need_nominal.unwrap_or(now) } else { now };
        plan.push((
            g.clone(),
            DrainPlanRow {
                id: r.id,
                guid: g,
                std,
                units,
                floor,
                size: r.size.clone(),
                need: need.map(|i| sizes[i].0.clone()),
                need_nominal,
                grow,
                toobig,
                after,
            },
        ));
    }
    Ok(DrainPlan { rows: plan.into_iter().map(|(_, r)| r).collect() })
}

/// `sizeDrains()` (the writer given): every run that should grow takes the size the plan needs, is relabelled, and its
/// storey is made again (`regenMep`).
pub fn size_drains(w: &mut W, ctx: &mut WriteCtx, reg: Option<&SpecRegistry>, oems: Option<&OemRegistry>) -> R<()> {
    let plan = drain_plan(w, reg)?;
    let runs: Vec<Run> = read_runs(w)?;
    let mut storeys: Vec<Option<Id>> = Vec::new();
    for q in &plan.rows {
        if !q.grow {
            continue;
        }
        let Some(need) = &q.need else { continue };
        let Some(r) = runs.iter().find(|r| r.guid == q.guid) else { continue };
        let mut next = r.clone();
        next.size = need.clone();
        write_def(w, r.id, &next, reg)?;
        relabel(w, r.id, &next, reg)?;
        if !storeys.contains(&r.storey) {
            storeys.push(r.storey);
        }
    }
    for st in &storeys {
        regen_mep_opt(w, ctx, *st, reg, oems, &[])?;
    }
    Ok(())
}

/// `planReslope`'s run: the resloped run in its own storey's plan mm (the world height change put back on its local
/// corners), with its storey and its element id.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlannedReslopeRun {
    pub guid: String,
    pub slope: f64,
    pub points: Vec<[f64; 3]>,
    pub storey: Option<Id>,
    pub id: Id,
}

/// `planReslope`'s plan (when the outlet is one run): `mep_slope::reslope`'s answer with each run's storey and id.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlanReslopeOut {
    pub ok: bool,
    pub runs: Vec<PlannedReslopeRun>,
    pub changed: Vec<String>,
    pub moved: usize,
    pub count: usize,
    pub problems: Vec<crate::mep_slope::ReslopeProblem>,
}

/// `planReslope`'s answer: `{ ask, outlets }` when the outlet is not one run, else the plan.
#[derive(Debug, Clone, PartialEq)]
pub enum PlanReslopeResult {
    Ask { outlets: Vec<String> },
    Plan(PlanReslopeOut),
}

/// `planReslope(w, { outlet, useMin })`: the sanitary runs and the fixtures' drain connectors (world mm) go to
/// `mep_slope::reslope`; the resloped corners come back as their storey's plan mm (the height change added to the local
/// corners: a storey's up stays up), each run with its storey and element id. Nothing is written.
pub fn plan_reslope(w: &mut W, reg: Option<&SpecRegistry>, outlet: Option<&str>, use_min: bool) -> R<PlanReslopeResult> {
    let mut cache: HashMap<u64, [f64; 16]> = HashMap::new();
    let src: Vec<Run> = read_runs(w)?.into_iter().filter(|r| r.kind == "pipe" && r.system == "san").collect();
    let mut s_runs: Vec<crate::mep_slope::SlopeRun> = Vec::new();
    for r in &src {
        let m = storey_matrix(w, r.storey, &mut cache)?;
        let od = section_of(r, reg).and_then(|s| s.od).map_or(0.0, or0);
        let min = crate::mep_model::drain_minimum(r, reg).unwrap_or(0.0);
        s_runs.push(crate::mep_slope::SlopeRun {
            guid: r.guid.clone(),
            points: r.points.iter().map(|q| world_pt(&m, *q)).collect(),
            slope: or0(r.slope),
            min: or0(min),
            od,
        });
    }
    let mut s_fixtures: Vec<crate::mep_slope::SlopeFixture> = Vec::new();
    for q in read_fixture_ports(w)? {
        if q.domain == "pipe" && q.system == "san" && q.flow == "out" && !q.fixture.is_empty() {
            let m = storey_matrix(w, q.storey, &mut cache)?;
            s_fixtures.push(crate::mep_slope::SlopeFixture { p: world_pt(&m, q.p), size: q.size });
        }
    }
    match crate::mep_slope::reslope(&s_runs, &s_fixtures, outlet, use_min, &[]) {
        crate::mep_slope::ReslopeResult::Ask(a) => Ok(PlanReslopeResult::Ask { outlets: a.outlets }),
        crate::mep_slope::ReslopeResult::Plan(plan) => {
            let mut runs: Vec<PlannedReslopeRun> = Vec::new();
            for q in &plan.runs {
                let Some(r) = src.iter().find(|r| r.guid == q.guid) else { continue };
                let o_pts = s_runs.iter().find(|x| x.guid == q.guid).map(|x| x.points.clone()).unwrap_or_default();
                let points: Vec<[f64; 3]> = q
                    .points
                    .iter()
                    .enumerate()
                    .map(|(k, p)| {
                        let local = r.points.get(k).copied().unwrap_or([0.0; 3]);
                        let base = o_pts.get(k).map_or(0.0, |x| x[2]);
                        [local[0], local[1], local[2] + (p[2] - base)]
                    })
                    .collect();
                runs.push(PlannedReslopeRun { guid: q.guid.clone(), slope: q.slope, points, storey: r.storey, id: r.id });
            }
            Ok(PlanReslopeResult::Plan(PlanReslopeOut {
                ok: plan.ok,
                runs,
                changed: plan.changed,
                moved: plan.moved,
                count: plan.count,
                problems: plan.problems,
            }))
        }
    }
}

/// `reslopeDrains(opts)`: `planReslope` applied (the writer given) — `mep.err.reslope.outlet` when the outlet is not
/// one run, `mep.err.reslope` when the plan has problems (nothing written either way); the changed runs take the new
/// slope and corners, and each storey is made again (`regenMep`).
pub fn reslope_drains(
    w: &mut W,
    ctx: &mut WriteCtx,
    reg: Option<&SpecRegistry>,
    oems: Option<&OemRegistry>,
    outlet: Option<&str>,
    use_min: bool,
) -> R<()> {
    let res = plan_reslope(w, reg, outlet, use_min)?;
    let PlanReslopeResult::Plan(plan) = res else {
        return Err(crate::api::JsErr("mep.err.reslope.outlet".into()));
    };
    if !plan.ok {
        return Err(crate::api::JsErr("mep.err.reslope".into()));
    }
    let runs: Vec<Run> = read_runs(w)?;
    let mut storeys: Vec<Option<Id>> = Vec::new();
    for q in &plan.runs {
        if !plan.changed.iter().any(|g| g == &q.guid) {
            continue;
        }
        let Some(r) = runs.iter().find(|r| r.guid == q.guid) else { continue };
        let mut next = r.clone();
        next.slope = q.slope;
        next.points = q.points.clone();
        write_def(w, r.id, &next, reg)?;
        if !storeys.contains(&r.storey) {
            storeys.push(r.storey);
        }
    }
    for st in &storeys {
        regen_mep_opt(w, ctx, *st, reg, oems, &[])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use crate::mep_layout::{LayRun, mep_layout};
    use crate::mep_model::{Run, section_of};
    use serde_json::{Value as J, json};
    use std::sync::Arc;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    fn run(
        guid: &str,
        kind: &str,
        system: &str,
        mat: &str,
        cls: &str,
        size: &str,
        shape: &str,
        w: f64,
        h: f64,
        points: &[[f64; 3]],
    ) -> Run {
        Run {
            id: 0.0,
            guid: guid.into(),
            storey: None,
            kind: kind.into(),
            system: system.into(),
            points: points.to_vec(),
            mat: mat.into(),
            cls: cls.into(),
            size: size.into(),
            shape: shape.into(),
            flex: false,
            w,
            h,
            slope: 0.0,
            flow: 0.0,
            role: "branch".into(),
            junction: None,
            valves: Vec::new(),
            ends: [None, None],
            instruments: Vec::new(),
            instruments_set: false,
            insulation: 0.0,
            spool_max: 0.0,
            line: String::new(),
            open_why: String::new(),
            open_why_set: false,
            field_welds: Vec::new(),
            parts: Vec::new(),
        }
    }

    fn parts_of(runs: &[Run]) -> (Vec<Section>, crate::mep_layout::LayoutResult) {
        let lr: Vec<LayRun> = runs.iter().map(|r| LayRun::from_run(r, None)).collect();
        let out = mep_layout(&lr, None);
        (runs.iter().map(|r| section_of(r, None).unwrap()).collect(), out)
    }

    fn class_of(w: &W, id: Id) -> String {
        w.line(id).unwrap().unwrap().class.to_uppercase()
    }

    #[test]
    fn run_part_profiles_bodies_types_and_ports_as_the_js() {
        // pure helpers
        assert_eq!(hex_rgb("#336699"), [51.0 / 255.0, 102.0 / 255.0, 153.0 / 255.0]);
        assert_eq!(mat_name("copper"), crate::draw::tr::t0("mep.mat.copper"));
        assert_eq!(mat_name("acr"), crate::draw::tr::t0("mep.mat.steel"));
        let oval = oval_outline(400.0, 300.0, 12);
        assert_eq!(oval.len(), 26);
        close(oval[0][0], 50.0);
        close(oval[0][1], -150.0);
        close(oval[12][0], 50.0);
        close(oval[12][1], 150.0);
        close(oval[13][0], -50.0);
        close(oval[13][1], 150.0);
        close(oval[25][1], -150.0);
        let rect_sec =
            section_of(&run("X", "duct", "supply", "", "", "", "rect", 400.0, 200.0, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]), None).unwrap();
        let o = outline_pts(&rect_sec, 24);
        assert_eq!(o.len(), 24);
        close(o[0][0], 200.0);
        close(o[0][1], 0.0);
        close(o[6][0], 0.0);
        close(o[6][1], 100.0);
        assert!(same_sec(&rect_sec, &rect_sec));
        let other =
            section_of(&run("X", "duct", "supply", "", "", "", "rect", 400.3, 200.0, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]), None).unwrap();
        assert!(same_sec(&rect_sec, &other));
        let third =
            section_of(&run("X", "duct", "supply", "", "", "", "rect", 401.0, 200.0, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]), None).unwrap();
        assert!(!same_sec(&rect_sec, &third));

        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            w.begin();
            let mut ctx = WriteCtx::default();

            // pipe segment: hollow circle profile, extruded; duct rect/round/oval profiles
            let pipe = run("P", "pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
            let (secs, lay) = parts_of(&[pipe.clone()]);
            assert!(lay.ok());
            let p0 = &lay.parts_of("P")[0];
            let prof = profile_for(&mut w, &secs[0]).unwrap();
            let line = w.line(prof).unwrap().unwrap();
            assert_eq!(line.class.to_uppercase(), "IFCCIRCLEHOLLOWPROFILEDEF");
            assert_eq!(line.a("ProfileType").val().string(), "AREA");
            assert_eq!(line.a("ProfileName").val().string(), "3/4\"");
            close(line.a("Radius").val().number(), 11.1125);
            close(line.a("WallThickness").val().number(), 1.143);
            let body = body_of(&mut w, &mut ctx, p0, &secs[0], None).unwrap();
            assert_eq!(body.ty, "SweptSolid");
            assert_eq!(body.items.len(), 1);
            let ex = w.line(body.items[0]).unwrap().unwrap();
            assert_eq!(ex.class.to_uppercase(), "IFCEXTRUDEDAREASOLID");
            close(ex.a("Depth").val().number(), 1000.0);
            assert_eq!(class_of(&w, ex.a("SweptArea").href().unwrap()), "IFCCIRCLEHOLLOWPROFILEDEF");

            // duct rect 400x200: rectangle profile 400/200 (file mm)
            let drect = run("R", "duct", "supply", "", "", "", "rect", 400.0, 200.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
            let (secs, lay) = parts_of(&[drect]);
            let prof = profile_for(&mut w, &secs[0]).unwrap();
            let line = w.line(prof).unwrap().unwrap();
            assert_eq!(line.class.to_uppercase(), "IFCRECTANGLEPROFILEDEF");
            close(line.a("XDim").val().number(), 400.0);
            close(line.a("YDim").val().number(), 200.0);
            let body = body_of(&mut w, &mut ctx, &lay.parts_of("R")[0], &secs[0], None).unwrap();
            assert_eq!(class_of(&w, body.items[0]), "IFCEXTRUDEDAREASOLID");
            // duct round 300: circle profile radius 150; oval 400x300: arbitrary closed profile (26 outline points + 1)
            let dround = run("C", "duct", "supply", "", "", "", "round", 300.0, 300.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
            let (secs, _) = parts_of(&[dround]);
            let prof = profile_for(&mut w, &secs[0]).unwrap();
            let line = w.line(prof).unwrap().unwrap();
            assert_eq!(line.class.to_uppercase(), "IFCCIRCLEPROFILEDEF");
            close(line.a("Radius").val().number(), 150.0);
            let doval = run("O", "duct", "supply", "", "", "", "oval", 400.0, 300.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
            let (secs, _) = parts_of(&[doval]);
            let prof = profile_for(&mut w, &secs[0]).unwrap();
            let line = w.line(prof).unwrap().unwrap();
            assert_eq!(line.class.to_uppercase(), "IFCARBITRARYCLOSEDPROFILEDEF");
            let pl = line.a("OuterCurve").href().unwrap();
            let pline = w.line(pl).unwrap().unwrap();
            assert_eq!(pline.class.to_uppercase(), "IFCPOLYLINE");
            assert_eq!(pline.a("Points").hrefs().len(), 27);

            // duct L-turn: a revolved elbow, angle th in the file's plane-angle unit (radians here)
            let dl =
                run("L", "duct", "supply", "", "", "", "rect", 400.0, 200.0, &[[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 2000.0, 0.0]]);
            let (secs, lay) = parts_of(&[dl]);
            let bend = &lay.parts_of("L")[1];
            let body = body_of(&mut w, &mut ctx, bend, &secs[0], None).unwrap();
            assert_eq!(body.ty, "SweptSolid");
            assert_eq!(class_of(&w, body.items[0]), "IFCREVOLVEDAREASOLID");
            let rev = w.line(body.items[0]).unwrap().unwrap();
            close(rev.a("Angle").val().number(), std::f64::consts::FRAC_PI_2);
            assert_eq!(class_of(&w, rev.a("SweptArea").href().unwrap()), "IFCRECTANGLEPROFILEDEF");
            assert_eq!(class_of(&w, rev.a("Axis").href().unwrap()), "IFCAXIS1PLACEMENT");

            // tee: two extrusions (run 2*m long, branch mb)
            let host = run("H", "duct", "supply", "", "", "", "rect", 600.0, 400.0, &[[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
            let br = run("B", "duct", "supply", "", "", "", "rect", 300.0, 200.0, &[[2500.0, 2000.0, 0.0], [2500.0, 0.0, 0.0]]);
            let (secs, lay) = parts_of(&[host, br]);
            let tee = &lay.parts_of("H")[1];
            let body = body_of(&mut w, &mut ctx, tee, &secs[0], None).unwrap();
            assert_eq!(body.items.len(), 2);
            assert_eq!(class_of(&w, body.items[0]), "IFCEXTRUDEDAREASOLID");
            close(w.line(body.items[0]).unwrap().unwrap().a("Depth").val().number(), 600.0);
            close(w.line(body.items[1]).unwrap().unwrap().a("Depth").val().number(), 375.0);

            // pipe reducer (2" -> 1-1/2"): a ring revolved about the centre line (angle 2*pi)
            let r1 = run("C1", "pipe", "chw", "steel", "40", "2", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);
            let r2 = run("C2", "pipe", "chw", "steel", "40", "1-1/2", "round", 0.0, 0.0, &[[2000.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
            let (secs, lay) = parts_of(&[r1, r2]);
            let red = &lay.parts_of("C1")[1];
            let body = body_of(&mut w, &mut ctx, red, &secs[0], None).unwrap();
            assert_eq!(body.ty, "SweptSolid");
            assert_eq!(class_of(&w, body.items[0]), "IFCREVOLVEDAREASOLID");
            close(w.line(body.items[0]).unwrap().unwrap().a("Angle").val().number(), 2.0 * std::f64::consts::PI);
            // rectangular duct reducer: a lofted faceted brep (24 + 2 faces)
            let q1 = run("Q1", "duct", "supply", "", "", "", "rect", 400.0, 200.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
            let q2 = run("Q2", "duct", "supply", "", "", "", "rect", 300.0, 200.0, &[[1000.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);
            let (secs, lay) = parts_of(&[q1, q2]);
            let red = &lay.parts_of("Q1")[1];
            let body = body_of(&mut w, &mut ctx, red, &secs[0], None).unwrap();
            assert_eq!(body.ty, "Brep");
            let brep = w.line(body.items[0]).unwrap().unwrap();
            assert_eq!(brep.class.to_uppercase(), "IFCFACETEDBREP");
            let shell = w.line(brep.a("Outer").href().unwrap()).unwrap().unwrap();
            assert_eq!(shell.class.to_uppercase(), "IFCCLOSEDSHELL");
            assert_eq!(shell.a("CfsFaces").hrefs().len(), 26);

            // valves: a pipe gate is a revolved bow tie + stem + handwheel; a check valve has no stem
            let mut gate = run("V", "pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
            gate.valves = vec![RunValve { s: 500.0, kind: "gate".into(), fam: None, kpa: None }];
            let (secs, lay) = parts_of(&[gate]);
            let v = &lay.parts_of("V")[1];
            let body = body_of(&mut w, &mut ctx, v, &secs[0], None).unwrap();
            assert_eq!(body.ty, "SweptSolid");
            assert_eq!(body.items.len(), 3);
            assert_eq!(class_of(&w, body.items[0]), "IFCREVOLVEDAREASOLID");
            assert_eq!(class_of(&w, body.items[1]), "IFCEXTRUDEDAREASOLID");
            assert_eq!(class_of(&w, body.items[2]), "IFCEXTRUDEDAREASOLID");
            let mut chk = run("K", "pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
            chk.valves = vec![RunValve { s: 500.0, kind: "check".into(), fam: None, kpa: None }];
            let (secs, lay) = parts_of(&[chk]);
            let body = body_of(&mut w, &mut ctx, &lay.parts_of("K")[1], &secs[0], None).unwrap();
            assert_eq!(body.items.len(), 1);
            // a duct damper: a frame 25 mm proud all round plus its operator box
            let mut damp = run("D", "duct", "supply", "", "", "", "rect", 400.0, 200.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
            damp.valves = vec![RunValve { s: 500.0, kind: "damper-volume".into(), fam: None, kpa: None }];
            let (secs, lay) = parts_of(&[damp]);
            let body = body_of(&mut w, &mut ctx, &lay.parts_of("D")[1], &secs[0], None).unwrap();
            assert_eq!(body.items.len(), 2);
            let frame = w.line(body.items[0]).unwrap().unwrap();
            assert_eq!(frame.class.to_uppercase(), "IFCEXTRUDEDAREASOLID");
            let fprof = w.line(frame.a("SweptArea").href().unwrap()).unwrap().unwrap();
            assert_eq!(fprof.class.to_uppercase(), "IFCRECTANGLEPROFILEDEF");
            close(fprof.a("XDim").val().number(), 450.0);
            close(fprof.a("YDim").val().number(), 250.0);

            // inlineDef: built-in rows, unknown kind falls back to gate, a family's base row carries the family
            let gate_v = RunValve { s: 0.0, kind: "gate".into(), fam: None, kpa: None };
            let d = inline_def(&gate_v, None);
            assert_eq!(
                (d.cls, d.pre, d.tcls, d.x3, d.fam.is_some()),
                ("IFCVALVE", "ISOLATING", "IFCVALVETYPE", "IFCFLOWCONTROLLER", false)
            );
            let nope = RunValve { s: 0.0, kind: "nope".into(), fam: None, kpa: None };
            assert_eq!(inline_def(&nope, None).pre, "ISOLATING");
            let fam = crate::mep_oem::clean_family(&json!({"id": "fam-gate", "name": "Gate X", "role": "inline", "base": "gate", "body": {"positions": [0, 0, 0, 100, 0, 0, 0, 100, 0], "indices": [0, 1, 2]}, "ports": []})).unwrap();
            let mut reg = OemRegistry::default();
            reg.set_model_families(&[fam]);
            let oem_v = RunValve { s: 0.0, kind: "oem".into(), fam: Some("fam-gate".into()), kpa: None };
            let d = inline_def(&oem_v, Some(&reg));
            assert_eq!((d.cls, d.pre, d.fam.map(|f| f.name.as_str())), ("IFCVALVE", "ISOLATING", Some("Gate X")));
            let missing = RunValve { s: 0.0, kind: "oem".into(), fam: Some("gone".into()), kpa: None };
            let d = inline_def(&missing, Some(&reg));
            assert_eq!((d.pre, d.fam.is_some()), ("ISOLATING", false));

            // typeOf: made once, found by name afterwards
            let before = w.ids("IFCPIPESEGMENTTYPE").len();
            let t1 = type_of(&mut w, &mut ctx, "IFCPIPESEGMENTTYPE", "Copper pipe, type L", "RIGIDSEGMENT").unwrap();
            let t2 = type_of(&mut w, &mut ctx, "IFCPIPESEGMENTTYPE", "Copper pipe, type L", "RIGIDSEGMENT").unwrap();
            assert_eq!(t1, t2);
            assert_eq!(w.ids("IFCPIPESEGMENTTYPE").len(), before + 1);
            let tl = w.line(t1).unwrap().unwrap();
            assert_eq!(tl.a("Name").val().string(), "Copper pipe, type L");
            assert_eq!(tl.a("PredefinedType").val().string(), "RIGIDSEGMENT");

            // specSegmentType: stamp in Description, two property sets, updated when the stamp changes
            let mut raw = crate::pipe_specs::starter_spec("asme-bpe-tube").unwrap();
            {
                let o = raw.as_object_mut().unwrap();
                o.insert("id".into(), J::String("site-tube-a".into()));
                o.insert("name".into(), J::String("Site tube A".into()));
                o.insert("builtin".into(), J::String(String::new()));
            }
            let spec = crate::pipe_specs::clean_spec(&raw).unwrap();
            let mut sreg = SpecRegistry::new();
            sreg.set_model_specs(&[crate::pipe_specs::spec_value(&spec)]);
            let srun = run("S", "pipe", "chw", "spec:site-tube-a", "", "1\"", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
            let ssec = section_of(&srun, Some(&sreg)).unwrap();
            assert_eq!(ssec.label, "1\"");
            let common = vec![
                ("NominalDiameter".to_string(), "IFCPOSITIVELENGTHMEASURE".to_string(), P::Num(ssec.nps.unwrap_or(0.0) * 25.4)),
                ("InnerDiameter".to_string(), "IFCPOSITIVELENGTHMEASURE".to_string(), P::Num(ssec.id.unwrap_or(0.0))),
                ("OuterDiameter".to_string(), "IFCPOSITIVELENGTHMEASURE".to_string(), P::Num(ssec.od.unwrap_or(0.0))),
            ];
            let srows = vec![
                ("Spec".to_string(), "IFCLABEL".to_string(), P::s(&spec.name)),
                ("SpecId".to_string(), "IFCLABEL".to_string(), P::s(&spec.id)),
            ];
            let st1 = spec_segment_type(&mut w, &mut ctx, &spec, &ssec, &common, &srows).unwrap();
            let st2 = spec_segment_type(&mut w, &mut ctx, &spec, &ssec, &common, &srows).unwrap();
            assert_eq!(st1, st2);
            let sl = w.line(st1).unwrap().unwrap();
            assert_eq!(sl.a("Name").val().string(), "Site tube A 1\"");
            // JS String(spec od * IN) and the wall through the same inches round trip: 25.4 and 1.6499999999999997
            let prefix = format!("{}|{}|", crate::js::num_str(ssec.od.unwrap()), crate::js::num_str(ssec.wall.unwrap()));
            assert_eq!(prefix, "25.4|1.6499999999999997|");
            assert!(sl.a("Description").val().string().starts_with(&prefix));
            assert!(sl.a("HasPropertySets").hrefs().len() == 2);
            // a changed stamp updates the description and adds fresh property sets
            let mut raw2 = raw.clone();
            raw2.as_object_mut().unwrap().insert("standard".into(), J::String("Std 2".into()));
            let spec2 = crate::pipe_specs::clean_spec(&raw2).unwrap();
            assert_eq!(spec2.name, "Site tube A");
            let st3 = spec_segment_type(&mut w, &mut ctx, &spec2, &ssec, &common, &srows).unwrap();
            assert_eq!(st3, st1);
            let sl = w.line(st3).unwrap().unwrap();
            assert!(sl.a("Description").val().string().contains("|Std 2|Stainless steel|orbital"));

            // portsOfParts: nested ports (IFC4) and port-to-element relations (IFC2X3)
            let ids = w.ids("IFCWALL");
            let (part_a, part_b) = (ids[0], ids[1]);
            let (p1, p2, p3) = (ids[2], ids[3], ids[4]);
            let g = w.guid();
            let oh = w.owner_history();
            w.make("IFCRELNESTS", vec![g, oh, JV::Null, JV::Null, JV::H(part_a), JV::L(vec![JV::H(p1), JV::H(p2)])]).unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            w.make("IFCRELCONNECTSPORTTOELEMENT", vec![g, oh, JV::Null, JV::Null, JV::H(p3), JV::H(part_b)]).unwrap();
            assert_eq!(ports_of_parts(&mut w, &[part_a, part_b]).unwrap(), vec![p1, p2, p3]);
        }
    }
    #[test]
    fn write_part_lines_psets_styles_and_ports_as_the_js() {
        use crate::mep_model::RunValve;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href().unwrap();
        let elem = w.ids("IFCWALL")[0];
        let elem_guid = w.line(elem).unwrap().unwrap().a("GlobalId").val().string();
        let style_named = |w: &mut W, name: &str| -> Option<Id> {
            w.ids("IFCSURFACESTYLE").into_iter().find(|&s| w.line(s).unwrap().unwrap().a("Name").val().string() == name)
        };
        let type_of_part = |w: &mut W, id: Id| -> Option<Id> {
            w.ids("IFCRELDEFINESBYTYPE").into_iter().find_map(|x| {
                let l = w.line(x).unwrap().unwrap();
                l.a("RelatedObjects").hrefs().contains(&id).then(|| l.a("RelatingType").href()).flatten()
            })
        };
        let mat_of = |w: &mut W, id: Id| -> String {
            let assoc = w
                .ids("IFCRELASSOCIATESMATERIAL")
                .into_iter()
                .find(|&x| w.line(x).unwrap().unwrap().a("RelatedObjects").hrefs().contains(&id));
            let Some(a) = assoc else { return String::new() };
            let m = w.line(w.line(a).unwrap().unwrap().a("RelatingMaterial").href().unwrap()).unwrap().unwrap();
            m.a("Name").val().string()
        };
        // 1. pipe segment: element line, placement, Body + Axis reps, style, type, material, psets, QTO, ports
        let mut pipe = run("P", "pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        pipe.id = elem;
        let sec = section_of(&pipe, None).unwrap();
        let lr = LayRun::from_run(&pipe, None);
        let lay = mep_layout(&[lr], None);
        let seg = &lay.parts_of("P")[0];
        let out = write_part(&mut w, &mut ctx, &pipe, &sec, seg, lp, None, None).unwrap();
        let id = out.id;
        let line = w.line(id).unwrap().unwrap();
        assert_eq!(line.class.to_uppercase(), "IFCPIPESEGMENT");
        assert_eq!(line.a("Name").val().string(), "Pipe 3/4\" Domestic cold water");
        assert_eq!(line.a("PredefinedType").val().string(), "RIGIDSEGMENT");
        assert!(!line.a("ObjectType").val().truthy());
        let part_lp = line.a("ObjectPlacement").href().unwrap();
        let pl = w.line(part_lp).unwrap().unwrap();
        assert_eq!(pl.class.to_uppercase(), "IFCLOCALPLACEMENT");
        assert_eq!(pl.a("PlacementRelTo").href(), Some(lp));
        let pds = w.line(line.a("Representation").href().unwrap()).unwrap().unwrap();
        let reps = pds.a("Representations").hrefs();
        assert_eq!(reps.len(), 2);
        let r0 = w.line(reps[0]).unwrap().unwrap();
        assert_eq!(
            (r0.a("RepresentationIdentifier").val().string(), r0.a("RepresentationType").val().string()),
            ("Body".to_string(), "SweptSolid".to_string())
        );
        let r1 = w.line(reps[1]).unwrap().unwrap();
        assert_eq!(
            (r1.a("RepresentationIdentifier").val().string(), r1.a("RepresentationType").val().string()),
            ("Axis".to_string(), "Curve3D".to_string())
        );
        let axis_poly = w.line(r1.a("Items").hrefs()[0]).unwrap().unwrap();
        assert_eq!(axis_poly.class.to_uppercase(), "IFCPOLYLINE");
        assert_eq!(axis_poly.a("Points").hrefs().len(), 2);
        assert!(style_named(&mut w, "CadCraft MEP pipe cw").is_some());
        let ty_tid = type_of_part(&mut w, id).unwrap();
        let ty = w.line(ty_tid).unwrap().unwrap();
        assert_eq!(ty.class.to_uppercase(), "IFCPIPESEGMENTTYPE");
        assert_eq!(ty.a("Name").val().string(), "Pipe: Copper, type L");
        assert_eq!(ty.a("PredefinedType").val().string(), "RIGIDSEGMENT");
        assert_eq!(mat_of(&mut w, id), "Copper");
        let pp = w.read_pset(id, "CadCraft_Pipe").unwrap().unwrap();
        assert_eq!(pp.get("Run").map(P::string).unwrap_or_default(), elem_guid);
        assert_eq!(
            (
                pp.get("System").map(P::string).unwrap_or_default(),
                pp.get("Material").map(P::string).unwrap_or_default(),
                pp.get("Class").map(P::string).unwrap_or_default(),
                pp.get("NominalSize").map(P::string).unwrap_or_default()
            ),
            ("cw".to_string(), "copper".to_string(), "L".to_string(), "3/4".to_string())
        );
        close(pp.get("OuterDiameter").unwrap().number(), 22.225);
        close(pp.get("WallThickness").unwrap().number(), 1.143);
        close(pp.get("Slope").unwrap().number(), 0.0);
        close(pp.get("Length").unwrap().number(), 1000.0);
        let cm = w.read_pset(id, "Pset_PipeSegmentTypeCommon").unwrap().unwrap();
        close(cm.get("NominalDiameter").unwrap().number(), 19.05);
        close(cm.get("InnerDiameter").unwrap().number(), 19.939);
        close(cm.get("OuterDiameter").unwrap().number(), 22.225);
        // QTO: one new IFCQUANTITYLENGTH "Length" of 1000 (file units = mm here)
        assert_eq!(out.ports.len(), 2);
        assert_eq!((out.ports[0].p, out.ports[1].p), ([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]));
        let p0 = w.line(out.ports[0].id).unwrap().unwrap();
        assert_eq!(p0.class.to_uppercase(), "IFCDISTRIBUTIONPORT");
        assert_eq!(
            (
                p0.a("Name").val().string(),
                p0.a("FlowDirection").val().string(),
                p0.a("PredefinedType").val().string(),
                p0.a("SystemType").val().string()
            ),
            ("Port".to_string(), "SINK".to_string(), "PIPE".to_string(), "DOMESTICCOLDWATER".to_string())
        );
        let p1 = w.line(out.ports[1].id).unwrap().unwrap();
        assert_eq!(p1.a("FlowDirection").val().string(), "SOURCE");
        let ppl = w.line(p0.a("ObjectPlacement").href().unwrap()).unwrap().unwrap();
        assert_eq!(ppl.a("PlacementRelTo").href(), Some(part_lp));
        let nests = w.ids("IFCRELNESTS").into_iter().find(|&x| w.line(x).unwrap().unwrap().a("RelatingObject").href() == Some(id)).unwrap();
        assert_eq!(w.line(nests).unwrap().unwrap().a("RelatedObjects").hrefs(), vec![out.ports[0].id, out.ports[1].id]);

        // 2. duct rect segment (400x200)
        let ql_before: Vec<Id> = w.ids("IFCQUANTITYLENGTH");
        let qa_before: Vec<Id> = w.ids("IFCQUANTITYAREA");
        let duct = run("D", "duct", "supply", "", "", "", "rect", 400.0, 200.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        let dsec = section_of(&duct, None).unwrap();
        let dlr = LayRun::from_run(&duct, None);
        let dlay = mep_layout(&[dlr], None);
        let dout = write_part(&mut w, &mut ctx, &duct, &dsec, &dlay.parts_of("D")[0], lp, None, None).unwrap();
        let dline = w.line(dout.id).unwrap().unwrap();
        assert_eq!(dline.class.to_uppercase(), "IFCDUCTSEGMENT");
        assert_eq!(dline.a("Name").val().string(), "Duct 400×200 Supply air");
        assert_eq!(dline.a("PredefinedType").val().string(), "RIGIDSEGMENT");
        assert!(style_named(&mut w, "CadCraft MEP duct supply").is_some());
        let dty_tid = type_of_part(&mut w, dout.id).unwrap();
        let dty = w.line(dty_tid).unwrap().unwrap();
        assert_eq!(
            (dty.class.to_uppercase(), dty.a("Name").val().string()),
            ("IFCDUCTSEGMENTTYPE".to_string(), "Rectangular duct".to_string())
        );
        assert_eq!(mat_of(&mut w, dout.id), "Galvanized steel");
        let dp = w.read_pset(dout.id, "CadCraft_Duct").unwrap().unwrap();
        assert_eq!(
            (dp.get("Shape").map(P::string).unwrap_or_default(), dp.get("System").map(P::string).unwrap_or_default()),
            ("rect".to_string(), "supply".to_string())
        );
        close(dp.get("Width").unwrap().number(), 400.0);
        close(dp.get("Height").unwrap().number(), 200.0);
        close(dp.get("Length").unwrap().number(), 1000.0);
        close(dp.get("Flow").unwrap().number(), 0.0);
        assert!(!dp.contains_key("Flexible"));
        let ql_new: Vec<Id> = w.ids("IFCQUANTITYLENGTH").into_iter().filter(|q| !ql_before.contains(q)).collect();
        assert_eq!(ql_new.len(), 1);
        let ql = w.line(ql_new[0]).unwrap().unwrap();
        assert_eq!((ql.a("Name").val().string(), ql.a("LengthValue").val().number()), ("Length".to_string(), 1000.0));
        let qa_new: Vec<Id> = w.ids("IFCQUANTITYAREA").into_iter().filter(|q| !qa_before.contains(q)).collect();
        assert_eq!(qa_new.len(), 1);
        let qa = w.line(qa_new[0]).unwrap().unwrap();
        assert_eq!((qa.a("Name").val().string(), qa.a("AreaValue").val().number()), ("OuterSurfaceArea".to_string(), 1.2));
        let dp0 = w.line(dout.ports[0].id).unwrap().unwrap();
        assert_eq!(
            (dp0.a("PredefinedType").val().string(), dp0.a("SystemType").val().string()),
            ("DUCT".to_string(), "AIRCONDITIONING".to_string())
        );

        // 3. flex round duct: FLEXIBLESEGMENT, flexible material/type/style, Flexible row
        let mut flex = run("F", "duct", "supply", "", "", "", "round", 250.0, 250.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        flex.flex = true;
        let fsec = section_of(&flex, None).unwrap();
        assert!(fsec.flex);
        let flr = LayRun::from_run(&flex, None);
        let flay = mep_layout(&[flr], None);
        let fout = write_part(&mut w, &mut ctx, &flex, &fsec, &flay.parts_of("F")[0], lp, None, None).unwrap();
        let fline = w.line(fout.id).unwrap().unwrap();
        assert_eq!(fline.class.to_uppercase(), "IFCDUCTSEGMENT");
        assert_eq!(
            (fline.a("Name").val().string(), fline.a("PredefinedType").val().string()),
            ("Flexible duct Ø250 flex Supply air".to_string(), "FLEXIBLESEGMENT".to_string())
        );
        assert!(style_named(&mut w, "CadCraft MEP duct supply flex").is_some());
        assert_eq!(mat_of(&mut w, fout.id), "Flexible duct (aluminum or fabric)");
        let fty_tid = type_of_part(&mut w, fout.id).unwrap();
        let fty = w.line(fty_tid).unwrap().unwrap();
        assert_eq!(fty.a("Name").val().string(), "Flexible round duct");
        let fp = w.read_pset(fout.id, "CadCraft_Duct").unwrap().unwrap();
        assert_eq!(fp.get("Flexible").map(P::string).unwrap_or_default(), "1");

        // 4. duct elbow: IFCDUCTFITTING BEND, MepFitting pset with AngleDegrees 90, no Axis rep
        let dl =
            run("L", "duct", "supply", "", "", "", "rect", 400.0, 200.0, &[[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 2000.0, 0.0]]);
        let lsec = section_of(&dl, None).unwrap();
        let llr = LayRun::from_run(&dl, None);
        let llay = mep_layout(&[llr], None);
        let lout = write_part(&mut w, &mut ctx, &dl, &lsec, &llay.parts_of("L")[1], lp, None, None).unwrap();
        let lline = w.line(lout.id).unwrap().unwrap();
        assert_eq!(
            (lline.class.to_uppercase(), lline.a("PredefinedType").val().string()),
            ("IFCDUCTFITTING".to_string(), "BEND".to_string())
        );
        assert_eq!(lline.a("Name").val().string(), "Elbow 400×200 Supply air");
        let lpds = w.line(lline.a("Representation").href().unwrap()).unwrap().unwrap();
        assert_eq!(lpds.a("Representations").hrefs().len(), 1);
        let fp2 = w.read_pset(lout.id, "CadCraft_MepFitting").unwrap().unwrap();
        assert_eq!(
            (
                fp2.get("Kind").map(P::string).unwrap_or_default(),
                fp2.get("Size").map(P::string).unwrap_or_default(),
                fp2.get("System").map(P::string).unwrap_or_default()
            ),
            ("bend".to_string(), "400×200".to_string(), "supply".to_string())
        );
        close(fp2.get("AngleDegrees").unwrap().number(), 90.0);
        assert_eq!(fp2.get("Generic").map(P::string).unwrap_or_default(), "true");

        // 5. pipe valve (gate): IFCVALVE with ObjectType "Gate valve", PredefinedType ISOLATING, CadCraft_Valve
        let mut gate = run("V", "pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        gate.valves = vec![RunValve { s: 500.0, kind: "gate".into(), fam: None, kpa: None }];
        let gsec = section_of(&gate, None).unwrap();
        let glr = LayRun::from_run(&gate, None);
        let glay = mep_layout(&[glr], None);
        let gout = write_part(&mut w, &mut ctx, &gate, &gsec, &glay.parts_of("V")[1], lp, None, None).unwrap();
        let gline = w.line(gout.id).unwrap().unwrap();
        assert_eq!(gline.class.to_uppercase(), "IFCVALVE");
        assert_eq!(
            (gline.a("Name").val().string(), gline.a("ObjectType").val().string(), gline.a("PredefinedType").val().string()),
            ("Gate valve 3/4\" Domestic cold water".to_string(), "Gate valve".to_string(), "ISOLATING".to_string())
        );
        let vp = w.read_pset(gout.id, "CadCraft_Valve").unwrap().unwrap();
        assert_eq!(
            (
                vp.get("Kind").map(P::string).unwrap_or_default(),
                vp.get("Size").map(P::string).unwrap_or_default(),
                vp.get("Generic").map(P::string).unwrap_or_default()
            ),
            ("gate".to_string(), "3/4\"".to_string(), "true".to_string())
        );
        close(vp.get("Length").unwrap().number(), 75.0);
        let vty_tid = type_of_part(&mut w, gout.id).unwrap();
        let vty = w.line(vty_tid).unwrap().unwrap();
        assert_eq!((vty.class.to_uppercase(), vty.a("Name").val().string()), ("IFCVALVETYPE".to_string(), "Gate valve".to_string()));

        // 6. pipe reducer (2" -> 1-1/2"): IFCPIPEFITTING TRANSITION, Size '2" × 1-1/2"', no AngleDegrees row
        let c1 = run("C1", "pipe", "chw", "steel", "40", "2", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);
        let c2 = run("C2", "pipe", "chw", "steel", "40", "1-1/2", "round", 0.0, 0.0, &[[2000.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
        let csec = section_of(&c1, None).unwrap();
        let clr: Vec<LayRun> = [c1.clone(), c2.clone()].iter().map(|r| LayRun::from_run(r, None)).collect();
        let clay = mep_layout(&clr, None);
        let cout = write_part(&mut w, &mut ctx, &c1, &csec, &clay.parts_of("C1")[1], lp, None, None).unwrap();
        let cline = w.line(cout.id).unwrap().unwrap();
        assert_eq!(
            (cline.class.to_uppercase(), cline.a("PredefinedType").val().string()),
            ("IFCPIPEFITTING".to_string(), "TRANSITION".to_string())
        );
        let rp = w.read_pset(cout.id, "CadCraft_MepFitting").unwrap().unwrap();
        assert_eq!(
            (rp.get("Kind").map(P::string).unwrap_or_default(), rp.get("Size").map(P::string).unwrap_or_default()),
            ("reducer".to_string(), "2\" × 1-1/2\"".to_string())
        );
        assert!(!rp.contains_key("AngleDegrees"));

        // 7. duct tee host: IFCDUCTFITTING JUNCTION, Size '600×400 × 300×200'
        let host = run("H", "duct", "supply", "", "", "", "rect", 600.0, 400.0, &[[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        let br = run("B", "duct", "supply", "", "", "", "rect", 300.0, 200.0, &[[2500.0, 2000.0, 0.0], [2500.0, 0.0, 0.0]]);
        let hsec = section_of(&host, None).unwrap();
        let hlr: Vec<LayRun> = [host.clone(), br.clone()].iter().map(|r| LayRun::from_run(r, None)).collect();
        let hlay = mep_layout(&hlr, None);
        let hout = write_part(&mut w, &mut ctx, &host, &hsec, &hlay.parts_of("H")[1], lp, None, None).unwrap();
        let hline = w.line(hout.id).unwrap().unwrap();
        assert_eq!(
            (hline.class.to_uppercase(), hline.a("PredefinedType").val().string()),
            ("IFCDUCTFITTING".to_string(), "JUNCTION".to_string())
        );
        let tp = w.read_pset(hout.id, "CadCraft_MepFitting").unwrap().unwrap();
        assert_eq!(
            (tp.get("Kind").map(P::string).unwrap_or_default(), tp.get("Size").map(P::string).unwrap_or_default()),
            ("tee".to_string(), "600×400 × 300×200".to_string())
        );

        // 8. spec segment: IfcPipeSegmentType with stamp, CadCraft_PipeSpec psets, spec material and colour style
        let mut raw = crate::pipe_specs::starter_spec("asme-bpe-tube").unwrap();
        {
            let o = raw.as_object_mut().unwrap();
            o.insert("id".into(), J::String("site-tube-a".into()));
            o.insert("name".into(), J::String("Site tube A".into()));
            o.insert("builtin".into(), J::String(String::new()));
            o.insert("colour".into(), J::String("#336699".into()));
        }
        let spec = crate::pipe_specs::clean_spec(&raw).unwrap();
        let mut sreg = SpecRegistry::new();
        sreg.set_model_specs(&[crate::pipe_specs::spec_value(&spec)]);
        let srun = run("S", "pipe", "chw", "spec:site-tube-a", "", "1\"", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        let ssec = section_of(&srun, Some(&sreg)).unwrap();
        let slr = LayRun::from_run(&srun, Some(&sreg));
        let slay = mep_layout(&[slr], None);
        let sout = write_part(&mut w, &mut ctx, &srun, &ssec, &slay.parts_of("S")[0], lp, Some(&sreg), None).unwrap();
        assert!(style_named(&mut w, "CadCraft MEP spec site-tube-a").is_some());
        assert_eq!(mat_of(&mut w, sout.id), "Stainless steel");
        let sty_tid = type_of_part(&mut w, sout.id).unwrap();
        let sty = w.line(sty_tid).unwrap().unwrap();
        assert_eq!(sty.class.to_uppercase(), "IFCPIPESEGMENTTYPE");
        assert_eq!(sty.a("Name").val().string(), "Site tube A 1\"");
        assert!(sty.a("Description").val().string().starts_with("25.4|1.6499999999999997|"));
        let sps = w.read_pset(sout.id, "CadCraft_PipeSpec").unwrap().unwrap();
        assert_eq!(
            (sps.get("Spec").map(P::string).unwrap_or_default(), sps.get("SpecId").map(P::string).unwrap_or_default()),
            ("Site tube A".to_string(), "site-tube-a".to_string())
        );
        assert_eq!(sps.get("CheckAgainstProjectStandard").map(P::string).unwrap_or_default(), "true");
        let source = spec.source.url.clone();
        assert_eq!(sps.get("Source").map(P::string).unwrap_or_default(), source);
        let sp = w.read_pset(sout.id, "CadCraft_Pipe").unwrap().unwrap();
        assert_eq!(sp.get("NominalSize").map(P::string).unwrap_or_default(), "1\"");
        close(sp.get("OuterDiameter").unwrap().number(), 25.4);
        let scm = w.read_pset(sout.id, "Pset_PipeSegmentTypeCommon").unwrap().unwrap();
        close(scm.get("NominalDiameter").unwrap().number(), 25.4);
    }
    #[test]
    fn port_plumbing_and_along_as_the_js() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href().unwrap();
        // run A: an IfcElementAssembly contained in the storey carrying a CadCraft_MepRun pset
        let asm = {
            let g = w.guid();
            let oh = w.owner_history();
            let pl = w.place_at(Some(lp), 0.0, 0.0, 0.0, 0.0).unwrap();
            let n = w.l("Pipe run");
            let ot = w.l("Pipe run");
            let asm =
                w.make("IFCELEMENTASSEMBLY", vec![g, oh, n, JV::Null, ot, JV::H(pl), JV::Null, JV::Null, JV::e("USERDEFINED")]).unwrap();
            w.contain(asm, storey).unwrap();
            asm
        };
        let s = |n: &str, t: &str, v: &str| (n.to_string(), t.to_string(), P::s(v));
        let n0 = |n: &str, v: f64| (n.to_string(), "IFCLENGTHMEASURE".to_string(), P::Num(v));
        let r0 = |n: &str, v: f64| (n.to_string(), "IFCREAL".to_string(), P::Num(v));
        let rows = vec![
            s("Kind", "IFCLABEL", "pipe"),
            s("System", "IFCLABEL", "cw"),
            s("PointsMm", "IFCTEXT", "[[0,0,0],[1000,0,0]]"),
            s("Material", "IFCLABEL", "copper"),
            s("Class", "IFCLABEL", "L"),
            s("Size", "IFCLABEL", "3/4"),
            n0("Width", 0.0),
            n0("Height", 0.0),
            r0("Slope", 0.0),
            r0("Flow", 0.0),
            s("Valves", "IFCTEXT", "[]"),
            s("Ends", "IFCTEXT", "[null,null]"),
            n0("Insulation", 0.0),
            r0("SpoolMaxMm", 0.0),
            s("FieldWelds", "IFCTEXT", "[]"),
            s("Line", "IFCLABEL", ""),
            s("DrainRole", "IFCLABEL", "branch"),
        ];
        w.upsert_pset(asm, crate::mep_model::RUN_PSET, &rows).unwrap();
        let runs = read_runs(&mut w).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].storey, Some(storey));
        let run_a = &runs[0];
        let sec = section_of(run_a, None).unwrap();
        let lr = LayRun::from_run(run_a, None);
        let gl = run_a.guid.clone();
        let lay = mep_layout(&[lr], None);
        let seg = &lay.parts_of(&gl)[0];
        let out_a = write_part(&mut w, &mut ctx, run_a, &sec, seg, lp, None, None).unwrap();
        let part_a = out_a.id;
        let g = w.guid();
        let oh = w.owner_history();
        let related = JV::L(vec![JV::H(part_a)]);
        w.make("IFCRELAGGREGATES", vec![g, oh, JV::Null, JV::Null, JV::H(asm), related]).unwrap();
        let runs2 = read_runs(&mut w).unwrap();
        assert_eq!(runs2[0].parts, vec![part_a]);
        // run B: a second segment starting where A ends
        let run_b = run("B", "pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, &[[1000.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);
        let bsec = section_of(&run_b, None).unwrap();
        let blr = LayRun::from_run(&run_b, None);
        let blay = mep_layout(&[blr], None);
        let out_b = write_part(&mut w, &mut ctx, &run_b, &bsec, &blay.parts_of("B")[0], lp, None, None).unwrap();
        let part_b = out_b.id;
        assert_eq!((out_a.ports.len(), out_b.ports.len()), (2, 2));
        // port_at / port_owner / place_in
        assert_eq!(port_at(&mut w, out_a.ports[1].id).unwrap(), Some([1000.0, 0.0, 0.0]));
        assert_eq!(port_at(&mut w, out_b.ports[0].id).unwrap(), Some([1000.0, 0.0, 0.0]));
        assert_eq!(port_owner(&mut w, out_a.ports[0].id).unwrap(), Some(part_a));
        assert_eq!(port_owner(&mut w, out_b.ports[1].id).unwrap(), Some(part_b));
        let (pp, pdir) = place_in(&mut w, lp, out_a.ports[0].id).unwrap();
        assert_eq!((pp, pdir), ([0.0, 0.0, 0.0], [-1.0, 0.0, 0.0]));
        let (pp2, pdir2) = place_in(&mut w, lp, out_a.ports[1].id).unwrap();
        assert_eq!((pp2, pdir2), ([1000.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        // connectPorts: the touching ports of A and B (both fresh) are connected once
        let before = w.ids("IFCRELCONNECTSPORTS").len();
        let mut fresh: Vec<MadePort> = Vec::new();
        fresh.extend(out_a.ports.iter().cloned());
        fresh.extend(out_b.ports.iter().cloned());
        connect_ports(&mut w, Some(storey), &runs2, &[], &fresh, None).unwrap();
        assert_eq!(w.ids("IFCRELCONNECTSPORTS").len(), before + 1);
        let joined = connected_ports(&mut w).unwrap();
        assert!(joined.contains(&(out_a.ports[1].id as u64)) && joined.contains(&(out_b.ports[0].id as u64)));
        assert!(!joined.contains(&(out_a.ports[0].id as u64)));
        // a fixture port (CadCraft_Connector) on the assembly, read by readFixturePorts
        let fport = {
            let fr = w.axis_frame([500.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap();
            let plp = w.make("IFCLOCALPLACEMENT", vec![JV::H(lp), JV::H(fr)]).unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            let nm = w.l("Port");
            let fp = w
                .make(
                    "IFCDISTRIBUTIONPORT",
                    vec![g, oh, nm, JV::Null, JV::Null, JV::H(plp), JV::Null, JV::e("SOURCE"), JV::e("PIPE"), JV::e("DOMESTICCOLDWATER")],
                )
                .unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            w.make("IFCRELCONNECTSPORTTOELEMENT", vec![g, oh, JV::Null, JV::Null, JV::H(fp), JV::H(asm)]).unwrap();
            w.upsert_pset(
                fp,
                CONNECTOR_PSET,
                &[
                    s("Domain", "IFCLABEL", "pipe"),
                    s("System", "IFCLABEL", "cw"),
                    ("Size".into(), "IFCREAL".into(), P::Num(50.0)),
                    s("Flow", "IFCLABEL", "out"),
                    s("Key", "IFCLABEL", "k1"),
                    s("Fixture", "IFCLABEL", "basin"),
                ],
            )
            .unwrap();
            fp
        };
        let fx = read_fixture_ports(&mut w).unwrap();
        assert_eq!(fx.len(), 1);
        let f = &fx[0];
        assert_eq!((f.id, f.owner, f.storey), (fport, asm, Some(storey)));
        assert_eq!(f.p, [500.0, 0.0, 0.0]);
        assert_eq!((f.dir, f.domain.as_str(), f.system.as_str(), f.size, f.flow.as_str()), ([0.0, 0.0, 1.0], "pipe", "cw", 50.0, "out"));
        assert_eq!((f.key.as_str(), f.fixture.as_str(), f.connected), ("k1", "basin", false));
        // joinPorts: a new port at the same place as the fixture port links to it
        let f2 = {
            let fr = w.axis_frame([500.0, 0.0, 0.0], [1.0, 0.0, 0.0], perp([1.0, 0.0, 0.0])).unwrap();
            let plp = w.make("IFCLOCALPLACEMENT", vec![JV::H(lp), JV::H(fr)]).unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            let nm = w.l("Port");
            w.make(
                "IFCDISTRIBUTIONPORT",
                vec![g, oh, nm, JV::Null, JV::Null, JV::H(plp), JV::Null, JV::e("SINK"), JV::e("PIPE"), JV::e("DOMESTICCOLDWATER")],
            )
            .unwrap()
        };
        let before = w.ids("IFCRELCONNECTSPORTS").len();
        assert_eq!(join_ports(&mut w, Some(storey), &[f2]).unwrap(), 1);
        assert_eq!(w.ids("IFCRELCONNECTSPORTS").len(), before + 1);
        // along / runLength
        let straight = run("S", "pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        let al = along(&straight, [250.0, 30.0]).unwrap();
        assert_eq!((al.s, al.d, al.at, al.leg), (250.0, 30.0, [250.0, 0.0, 0.0], 0));
        close(run_length(&straight), 1000.0);
        let corner =
            run("K", "pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0]]);
        let al = along(&corner, [900.0, 100.0]).unwrap();
        assert_eq!((al.s, al.d, al.leg), (900.0, 100.0, 0));
        close(run_length(&corner), 1500.0);
        let short = run("Z", "pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0]]);
        assert!(along(&short, [0.0, 0.0]).is_none());
    }
    #[test]
    fn plan_layout_refusals_fingerprint_and_write_changed_as_the_js() {
        use crate::mep_model::RunValve;
        // a leg too short for its valve: the refusal names leg 1, the fitting, the room and the leg's length
        let mut x3 = run("X3", "pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, &[[0.0, 0.0, 0.0], [500.0, 0.0, 0.0]]);
        x3.valves = vec![RunValve { s: 10.0, kind: "gate".into(), fam: None, kpa: None }];
        let mut prs = vec![plan_run(&x3, None)];
        let err = plan_layout(&mut prs).unwrap_err();
        assert_eq!(err.key, "mep.err.short.at");
        assert_eq!(err.fill.get("leg").map(String::as_str), Some("1"));
        assert_eq!(err.fill.get("fits").map(String::as_str), Some("a valve or damper"));
        assert_eq!(err.fill.get("have").map(String::as_str), Some("10 mm"));
        assert_eq!(err.fill.get("need").map(String::as_str), Some("38 mm"));
        assert_eq!(err.fill.get("length").map(String::as_str), Some("500 mm"));
        assert!(err.detail.is_some());

        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href().unwrap();
        let s = |n: &str, t: &str, v: &str| (n.to_string(), t.to_string(), P::s(v));
        let n0 = |n: &str, v: f64| (n.to_string(), "IFCLENGTHMEASURE".to_string(), P::Num(v));
        let r0 = |n: &str, v: f64| (n.to_string(), "IFCREAL".to_string(), P::Num(v));
        let new_asm = |w: &mut W, name: &str| -> Id {
            let g = w.guid();
            let oh = w.owner_history();
            let pl = w.place_at(Some(lp), 0.0, 0.0, 0.0, 0.0).unwrap();
            let n = w.l(name);
            let ot = w.l(name);
            let asm =
                w.make("IFCELEMENTASSEMBLY", vec![g, oh, n, JV::Null, ot, JV::H(pl), JV::Null, JV::Null, JV::e("USERDEFINED")]).unwrap();
            w.contain(asm, storey).unwrap();
            asm
        };
        // 1. a copper pipe run on an assembly: first writeChanged writes the part, aggregate, QTO, Layout and system
        let asm = new_asm(&mut w, "Pipe run");
        let rows = vec![
            s("Kind", "IFCLABEL", "pipe"),
            s("System", "IFCLABEL", "cw"),
            s("PointsMm", "IFCTEXT", "[[0,0,0],[1000,0,0]]"),
            s("Material", "IFCLABEL", "copper"),
            s("Class", "IFCLABEL", "L"),
            s("Size", "IFCLABEL", "3/4"),
            n0("Width", 0.0),
            n0("Height", 0.0),
            r0("Slope", 0.0),
            r0("Flow", 0.0),
            s("Valves", "IFCTEXT", "[]"),
            s("Ends", "IFCTEXT", "[null,null]"),
            n0("Insulation", 0.0),
            r0("SpoolMaxMm", 0.0),
            s("FieldWelds", "IFCTEXT", "[]"),
            s("Line", "IFCLABEL", ""),
            s("DrainRole", "IFCLABEL", "branch"),
        ];
        w.upsert_pset(asm, RUN_PSET, &rows).unwrap();
        let ql_before: Vec<Id> = w.ids("IFCQUANTITYLENGTH");
        let qc_before: Vec<Id> = w.ids("IFCQUANTITYCOUNT");
        let seg_before = w.ids("IFCPIPESEGMENT").len();
        let runs = read_runs(&mut w).unwrap();
        let copper = runs.iter().find(|r| r.id == asm).unwrap().clone();
        let mut prs = vec![plan_run(&copper, None)];
        let mut fresh: Vec<MadePort> = Vec::new();
        assert_eq!(write_changed(&mut w, &mut ctx, storey, &mut prs, &mut fresh, None, None).unwrap(), 1);
        assert_eq!(w.ids("IFCPIPESEGMENT").len(), seg_before + 1);
        assert_eq!(fresh.len(), 2);
        let runs2 = read_runs(&mut w).unwrap();
        let r2 = runs2.iter().find(|r| r.id == asm).unwrap().clone();
        assert_eq!(r2.parts.len(), 1);
        let pl = w.read_pset(asm, RUN_PSET).unwrap().unwrap();
        let fp = pl.get("Layout").map(P::string).unwrap_or_default();
        assert!(fp.starts_with("v1:") && fp.split(':').count() == 3, "{fp}");
        // the stored fingerprint is fingerprint(run, parts); changing the slope changes it
        let lr = LayRun::from_run(&r2, None);
        let lay = mep_layout(&[lr], None);
        assert_eq!(fingerprint(&r2, lay.parts_of(&r2.guid), &[], None, None), fp);
        let mut moved = r2.clone();
        moved.slope = 0.02;
        assert_ne!(fingerprint(&moved, lay.parts_of(&r2.guid), &[], None, None), fp);
        // the part is aggregated to the run and assigned to the pipe:cw system
        let agg =
            w.ids("IFCRELAGGREGATES").into_iter().find(|&x| w.line(x).unwrap().unwrap().a("RelatingObject").href() == Some(asm)).unwrap();
        assert_eq!(w.line(agg).unwrap().unwrap().a("RelatedObjects").hrefs(), vec![r2.parts[0]]);
        let assign = w
            .ids("IFCRELASSIGNSTOGROUP")
            .into_iter()
            .find(|&x| w.line(x).unwrap().unwrap().a("RelatedObjects").hrefs().contains(&r2.parts[0]))
            .unwrap();
        let sys = w.line(assign).unwrap().unwrap().a("RelatingGroup").href().unwrap();
        let sysps = w.read_pset(sys, crate::mep_systems::SYS_PSET).unwrap().unwrap();
        assert_eq!(sysps.get("Key").map(P::string).unwrap_or_default(), "pipe:cw");
        // QTO: Length 1000 mm and Parts 1
        let ql_new: Vec<Id> = w.ids("IFCQUANTITYLENGTH").into_iter().filter(|q| !ql_before.contains(q)).collect();
        assert!(ql_new.iter().any(|&q| {
            let l = w.line(q).unwrap().unwrap();
            l.a("Name").val().string() == "Length" && (l.a("LengthValue").val().number() - 1000.0).abs() < 1e-6
        }));
        let qc_new: Vec<Id> = w.ids("IFCQUANTITYCOUNT").into_iter().filter(|q| !qc_before.contains(q)).collect();
        assert!(qc_new.iter().any(|&q| {
            let l = w.line(q).unwrap().unwrap();
            l.a("Name").val().string() == "Parts" && (l.a("CountValue").val().number() - 1.0).abs() < 1e-6
        }));
        // a second writeChanged with the same parts: nothing to do
        let mut prs2: Vec<PlannedRun> = runs2.iter().map(|r| plan_run(r, None)).collect();
        assert_eq!(write_changed(&mut w, &mut ctx, storey, &mut prs2, &mut fresh, None, None).unwrap(), 0);
        assert_eq!(w.ids("IFCPIPESEGMENT").len(), seg_before + 1);

        // 2. a spooled steel run: CadCraft_Spool psets on its parts, and a second writeChanged is a no-op
        let asm2 = new_asm(&mut w, "Pipe run 2");
        let rows2 = vec![
            s("Kind", "IFCLABEL", "pipe"),
            s("System", "IFCLABEL", "hw"),
            s("PointsMm", "IFCTEXT", "[[2000,0,0],[15000,0,0]]"),
            s("Material", "IFCLABEL", "steel"),
            s("Class", "IFCLABEL", "40"),
            s("Size", "IFCLABEL", "2"),
            n0("Width", 0.0),
            n0("Height", 0.0),
            r0("Slope", 0.0),
            r0("Flow", 0.0),
            s("Valves", "IFCTEXT", "[]"),
            s("Ends", "IFCTEXT", "[null,null]"),
            n0("Insulation", 0.0),
            r0("SpoolMaxMm", 6000.0),
            s("FieldWelds", "IFCTEXT", "[]"),
            s("Line", "IFCLABEL", "L01"),
            s("DrainRole", "IFCLABEL", "branch"),
        ];
        w.upsert_pset(asm2, RUN_PSET, &rows2).unwrap();
        let runs3 = read_runs(&mut w).unwrap();
        let steel = runs3.iter().find(|r| r.id == asm2).unwrap().clone();
        let mut prs3 = vec![plan_run(&steel, None)];
        assert_eq!(write_changed(&mut w, &mut ctx, storey, &mut prs3, &mut fresh, None, None).unwrap(), 1);
        let runs4 = read_runs(&mut w).unwrap();
        let r4 = runs4.iter().find(|r| r.id == asm2).unwrap().clone();
        assert!(r4.parts.len() >= 2);
        let mut spool_ids: Vec<String> = Vec::new();
        for &pid in &r4.parts {
            if let Some(ps) = w.read_pset(pid, crate::mep_spools::SPOOL_PSET).unwrap() {
                let sid = ps.get("SpoolId").map(P::string).unwrap_or_default();
                assert!(sid.starts_with("HW-L01-S"), "{sid}");
                assert_eq!(ps.get("Run").map(P::string).unwrap_or_default(), steel.guid);
                assert_eq!(ps.get("Part").map(P::string).unwrap_or_default(), "segment");
                assert!(ps.get("Index").map(P::number).unwrap_or(0.0) >= 1.0);
                spool_ids.push(sid);
            }
        }
        assert!(spool_ids.len() >= 2, "spool psets on the cut parts: {spool_ids:?}");
        // the stored Layout fingerprint of the spooled run includes its breaks: writing again changes nothing
        let mut prs4: Vec<PlannedRun> = runs4.iter().map(|r| plan_run(r, None)).collect();
        assert_eq!(write_changed(&mut w, &mut ctx, storey, &mut prs4, &mut fresh, None, None).unwrap(), 0);
        let _ = lp;
    }
    #[test]
    fn regen_mep_rewrites_runs_and_follows_equipment_fixed_ends() {
        use crate::draw::place::Placer;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let s = |n: &str, t: &str, v: &str| (n.to_string(), t.to_string(), P::s(v));
        let n0 = |n: &str, v: f64| (n.to_string(), "IFCLENGTHMEASURE".to_string(), P::Num(v));
        let r0 = |n: &str, v: f64| (n.to_string(), "IFCREAL".to_string(), P::Num(v));
        let storey;
        let asm;
        {
            let mut w = W::new(&mut ed.api).unwrap();
            w.begin();
            storey = w.ids("IFCBUILDINGSTOREY")[0];
            let lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href().unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            let pl = w.place_at(Some(lp), 0.0, 0.0, 0.0, 0.0).unwrap();
            let n = w.l("Pipe run");
            let ot = w.l("Pipe run");
            asm = w.make("IFCELEMENTASSEMBLY", vec![g, oh, n, JV::Null, ot, JV::H(pl), JV::Null, JV::Null, JV::e("USERDEFINED")]).unwrap();
            w.contain(asm, storey).unwrap();
            let rows = vec![
                s("Kind", "IFCLABEL", "pipe"),
                s("System", "IFCLABEL", "cw"),
                s("PointsMm", "IFCTEXT", "[[0,0,0],[1000,0,0]]"),
                s("Material", "IFCLABEL", "copper"),
                s("Class", "IFCLABEL", "L"),
                s("Size", "IFCLABEL", "3/4"),
                n0("Width", 0.0),
                n0("Height", 0.0),
                r0("Slope", 0.0),
                r0("Flow", 0.0),
                s("Valves", "IFCTEXT", "[]"),
                s("Ends", "IFCTEXT", "[null,null]"),
                n0("Insulation", 0.0),
                r0("SpoolMaxMm", 0.0),
                s("FieldWelds", "IFCTEXT", "[]"),
                s("Line", "IFCLABEL", ""),
                s("DrainRole", "IFCLABEL", "branch"),
            ];
            w.upsert_pset(asm, RUN_PSET, &rows).unwrap();
        }
        let storey_guid = ed.api.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let pump_id = {
            let mut pl = Placer::new(&mut ed.api).unwrap();
            let spec = json!({"kind": "pump", "storey": storey_guid, "x": 3000, "y": 1000, "z": 0, "rot": 0, "tag": "P1", "values": {}});
            pl.place_equipment_item(&spec).unwrap().id
        };
        let eq = {
            let mut w = W::new(&mut ed.api).unwrap();
            crate::mep_equipment::read_equipment_ifc(&mut w).unwrap().into_iter().find(|e| e.id == pump_id).unwrap()
        };
        let port = crate::mep_equipment::ports_at(&eq.kind, &eq.values, eq.x, eq.y, eq.z, eq.rot)
            .unwrap()
            .into_iter()
            .find(|p| p.port.kind == "pipe")
            .unwrap();
        // a run approaching the pump's port along its axis, its end 0.2 mm short of the port and fixed to it
        let start = [port.at[0] - port.axis[0] * 1000.0, port.at[1] - port.axis[1] * 1000.0, port.at[2] - port.axis[2] * 1000.0];
        let end0 = [port.at[0] - port.axis[0] * 0.2, port.at[1] - port.axis[1] * 0.2, port.at[2] - port.axis[2] * 0.2];
        let pts = format!(
            "[[{},{},{}],[{},{},{}]]",
            crate::js::num_str(start[0]),
            crate::js::num_str(start[1]),
            crate::js::num_str(start[2]),
            crate::js::num_str(end0[0]),
            crate::js::num_str(end0[1]),
            crate::js::num_str(end0[2])
        );
        let asm2;
        {
            let mut w = W::new(&mut ed.api).unwrap();
            w.begin();
            let lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href().unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            let pl = w.place_at(Some(lp), 0.0, 0.0, 0.0, 0.0).unwrap();
            let n = w.l("Pipe run");
            let ot = w.l("Pipe run");
            asm2 = w.make("IFCELEMENTASSEMBLY", vec![g, oh, n, JV::Null, ot, JV::H(pl), JV::Null, JV::Null, JV::e("USERDEFINED")]).unwrap();
            w.contain(asm2, storey).unwrap();
            let ends = format!("[null,{{\"eq\":\"{}\",\"port\":\"{}\"}}]", eq.guid, port.port.name);
            let rows = vec![
                s("Kind", "IFCLABEL", "pipe"),
                s("System", "IFCLABEL", "cw"),
                ("PointsMm".to_string(), "IFCTEXT".to_string(), P::s(&pts)),
                s("Material", "IFCLABEL", "copper"),
                s("Class", "IFCLABEL", "L"),
                s("Size", "IFCLABEL", "3/4"),
                n0("Width", 0.0),
                n0("Height", 0.0),
                r0("Slope", 0.0),
                r0("Flow", 0.0),
                s("Valves", "IFCTEXT", "[]"),
                ("Ends".to_string(), "IFCTEXT".to_string(), P::s(&ends)),
                n0("Insulation", 0.0),
                r0("SpoolMaxMm", 0.0),
                s("FieldWelds", "IFCTEXT", "[]"),
                s("Line", "IFCLABEL", ""),
                s("DrainRole", "IFCLABEL", "branch"),
            ];
            w.upsert_pset(asm2, RUN_PSET, &rows).unwrap();
        }
        // the end goes to the port; both runs are written, then a second regen changes nothing
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let _ = take_mep_notes();
        let n1 = regen_mep(&mut w, &mut ctx, storey, None, None, &[]).unwrap();
        assert_eq!(n1, 2);
        let runs = read_runs(&mut w).unwrap();
        let a = runs.iter().find(|r| r.id == asm).unwrap();
        assert_eq!(a.parts.len(), 1);
        let b = runs.iter().find(|r| r.id == asm2).unwrap();
        let last = *b.points.last().unwrap();
        assert!(
            (last[0] - port.at[0]).abs() < 1e-3 && (last[1] - port.at[1]).abs() < 1e-3 && (last[2] - port.at[2]).abs() < 1e-3,
            "{last:?} vs {:?}",
            port.at
        );
        let lp_ps = w.read_pset(asm2, RUN_PSET).unwrap().unwrap();
        assert!(lp_ps.get("Layout").is_some());
        let n2 = regen_mep(&mut w, &mut ctx, storey, None, None, &[]).unwrap();
        assert_eq!(n2, 0);
        let notes = take_mep_notes();
        let _ = notes;
    }
    #[test]
    fn run_operations_place_change_valves_and_remove_as_the_js() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let storey_guid = w.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let spec = json!({
            "kind": "pipe", "system": "cw", "mat": "copper", "cls": "L", "size": "3/4", "shape": "round",
            "w": 0, "h": 0, "slope": 0, "flow": 0, "role": "branch",
            "points": [[0, 0, 0], [1000, 0, 0]], "storey": storey_guid,
            "valves": [], "ends": [null, null], "spoolMax": 0, "fieldWelds": [], "line": ""
        });
        let pr = place_run_in(&mut w, &mut ctx, &spec, None, None).unwrap();
        assert_eq!(pr.ids.len(), 1);
        assert_eq!(pr.id, pr.ids[0]);
        let part0 = w.line(pr.ids[0]).unwrap().unwrap();
        assert_eq!(part0.class.to_uppercase(), "IFCPIPESEGMENT");
        let asm = w.line(pr.created).unwrap().unwrap();
        assert_eq!(asm.class.to_uppercase(), "IFCELEMENTASSEMBLY");
        assert_eq!(asm.a("Name").val().string(), "Pipe run 3/4\" Domestic cold water");
        let runs = read_runs(&mut w).unwrap();
        let r = runs.iter().find(|r| r.guid == pr.guid).unwrap();
        assert_eq!(r.parts, pr.ids);
        assert_eq!(r.storey, Some(storey));
        // an unknown storey is refused: model.err.nolevel
        let bad = json!({"kind": "pipe", "system": "cw", "mat": "copper", "cls": "L", "size": "3/4", "points": [[0, 0, 0], [500, 0, 0]], "storey": "NOPE"});
        assert_eq!(place_run_in(&mut w, &mut ctx, &bad, None, None).unwrap_err().0, "model.err.nolevel");

        // changeRun: size 3/4 -> 1: the assembly is named after its size and its parts are written again
        let res = change_run(&mut w, &mut ctx, &pr.guid, &json!({"size": "1"}), None, None).unwrap();
        assert_eq!(res.ids.len(), 1);
        assert_ne!(res.ids[0], pr.ids[0]);
        assert_eq!(w.line(pr.created).unwrap().unwrap().a("Name").val().string(), "Pipe run 1\" Domestic cold water");
        let p1 = w.read_pset(res.ids[0], "CadCraft_Pipe").unwrap().unwrap();
        assert_eq!(p1.get("NominalSize").map(P::string).unwrap_or_default(), "1");
        assert!(w.line(pr.ids[0]).unwrap().is_none());

        // addValve gate at 500: segment, valve, segment; the valve has its CadCraft_Valve set
        add_valve(&mut w, &mut ctx, &pr.guid, 500.0, "gate", None, None, None, None).unwrap();
        let runs = read_runs(&mut w).unwrap();
        let r = runs.iter().find(|r| r.guid == pr.guid).unwrap();
        assert_eq!(r.parts.len(), 3);
        let vp = r.parts.iter().find_map(|&p| w.read_pset(p, "CadCraft_Valve").unwrap()).unwrap();
        assert_eq!(vp.get("Kind").map(P::string).unwrap_or_default(), "gate");
        // addValve regulator at 250: defaults to 1.75 kPa, sorted before the gate
        add_valve(&mut w, &mut ctx, &pr.guid, 250.0, "regulator", None, None, None, None).unwrap();
        let runs = read_runs(&mut w).unwrap();
        let r = runs.iter().find(|r| r.guid == pr.guid).unwrap();
        assert_eq!(r.valves.len(), 2);
        assert_eq!((r.valves[0].kind.as_str(), r.valves[0].s, r.valves[0].kpa), ("regulator", 250.0, Some(1.75)));
        assert_eq!((r.valves[1].kind.as_str(), r.valves[1].s), ("gate", 500.0));
        // setRegulatorKpa only takes a regulator and a positive pressure
        set_regulator_kpa(&mut w, &pr.guid, 0, 2.5, None).unwrap();
        let runs = read_runs(&mut w).unwrap();
        let r2 = runs.iter().find(|r| r.guid == pr.guid).unwrap();
        assert_eq!(r2.valves[0].kpa, Some(2.5));
        assert_eq!(set_regulator_kpa(&mut w, &pr.guid, 1, 2.5, None).unwrap_err().0, "mep.err.valve");
        assert_eq!(set_regulator_kpa(&mut w, &pr.guid, 0, 0.0, None).unwrap_err().0, "mep.err.valve");
        assert_eq!(set_regulator_kpa(&mut w, &pr.guid, 5, 2.5, None).unwrap_err().0, "mep.err.none");
        // replaceValve: the gate becomes a check valve at the same place
        replace_valve(&mut w, &mut ctx, &pr.guid, 1, "check", None, None, None).unwrap();
        let runs = read_runs(&mut w).unwrap();
        let r3 = runs.iter().find(|r| r.guid == pr.guid).unwrap();
        assert_eq!((r3.valves[1].kind.as_str(), r3.valves[1].s), ("check", 500.0));
        let kinds: Vec<String> = r3
            .parts
            .iter()
            .filter_map(|&p| w.read_pset(p, "CadCraft_Valve").unwrap())
            .filter_map(|ps| ps.get("Kind").map(P::string))
            .collect();
        assert!(kinds.iter().any(|k| k == "check"), "{kinds:?}");
        assert!(!kinds.iter().any(|k| k == "gate"), "{kinds:?}");
        // a duct-only damper or an unknown kind is refused on a pipe run
        assert_eq!(
            add_valve(&mut w, &mut ctx, &pr.guid, 800.0, "damper-volume", None, None, None, None).unwrap_err().0,
            "mep.err.valve.pipe"
        );
        assert_eq!(add_valve(&mut w, &mut ctx, &pr.guid, 800.0, "zzz", None, None, None, None).unwrap_err().0, "mep.err.valve");
        // removeValve twice: back to one segment
        remove_valve(&mut w, &mut ctx, &pr.guid, 0, None, None).unwrap();
        let runs = read_runs(&mut w).unwrap();
        assert_eq!(runs.iter().find(|r| r.guid == pr.guid).unwrap().valves.len(), 1);
        remove_valve(&mut w, &mut ctx, &pr.guid, 0, None, None).unwrap();
        let runs = read_runs(&mut w).unwrap();
        let r4 = runs.iter().find(|r| r.guid == pr.guid).unwrap();
        assert!(r4.valves.is_empty());
        assert_eq!(r4.parts.len(), 1);
        let last_part = r4.parts[0];
        // removeRuns: the assembly, its part and the part's ports are gone and the run is no longer read
        remove_runs(&mut w, &mut ctx, &[pr.guid.clone()], None, None).unwrap();
        assert!(w.line(pr.created).unwrap().is_none());
        assert!(w.line(last_part).unwrap().is_none());
        assert!(read_runs(&mut w).unwrap().iter().all(|r| r.guid != pr.guid));
    }
    #[test]
    fn run_schedules_group_pipes_ducts_and_fittings_as_the_js() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let storey_guid = w.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        // a copper cw 3/4 run with a gate valve at 500
        let pipe_spec = json!({"kind": "pipe", "system": "cw", "mat": "copper", "cls": "L", "size": "3/4", "shape": "round",
            "points": [[0, 5000, 0], [1000, 5000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null], "spoolMax": 0, "fieldWelds": [], "line": ""});
        let pr = place_run_in(&mut w, &mut ctx, &pipe_spec, None, None).unwrap();
        add_valve(&mut w, &mut ctx, &pr.guid, 500.0, "gate", None, None, None, None).unwrap();
        // a straight rect duct 400x200 supply
        let duct_spec = json!({"kind": "duct", "system": "supply", "shape": "rect", "w": 400, "h": 200,
            "points": [[0, 0, 0], [1000, 0, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]});
        place_run_in(&mut w, &mut ctx, &duct_spec, None, None).unwrap();
        // an L-shaped rect duct 400x200: two segments and an elbow
        let elbow_spec = json!({"kind": "duct", "system": "supply", "shape": "rect", "w": 400, "h": 200,
            "points": [[3000, 0, 0], [5000, 0, 0], [5000, 2000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]});
        place_run_in(&mut w, &mut ctx, &elbow_spec, None, None).unwrap();
        // a spec pipe 1" chw
        let mut raw = crate::pipe_specs::starter_spec("asme-bpe-tube").unwrap();
        {
            let o = raw.as_object_mut().unwrap();
            o.insert("id".into(), J::String("site-tube-a".into()));
            o.insert("name".into(), J::String("Site tube A".into()));
            o.insert("builtin".into(), J::String(String::new()));
            o.insert("colour".into(), J::String(String::new()));
        }
        let spec = crate::pipe_specs::clean_spec(&raw).unwrap();
        let mut sreg = SpecRegistry::new();
        sreg.set_model_specs(&[crate::pipe_specs::spec_value(&spec)]);
        let sp_spec = json!({"kind": "pipe", "system": "chw", "mat": "spec:site-tube-a", "cls": "", "size": "1\"", "shape": "round",
            "points": [[0, -3000, 0], [1000, -3000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]});
        place_run_in(&mut w, &mut ctx, &sp_spec, Some(&sreg), None).unwrap();

        let sch = run_schedules(&mut w, Some(&sreg)).unwrap();
        // pipes: the copper cw 3/4 row (two segments after the gate) and the spec row
        assert_eq!(sch.pipes.len(), 2);
        let cu = sch.pipes.iter().find(|r| r.get("mat").and_then(J::as_str) == Some("copper")).unwrap();
        assert_eq!(
            (cu["system"].as_str(), cu["cls"].as_str(), cu["size"].as_str(), cu["label"].as_str()),
            (Some("cw"), Some("L"), Some("3/4"), Some("3/4\""))
        );
        assert!((cu["od"].as_f64().unwrap() - 22.225).abs() < 1e-9, "{}", cu["od"]);
        assert_eq!(cu["n"].as_f64(), Some(2.0));
        assert_eq!(cu["ids"].as_array().unwrap().len(), 2);
        let cu_len = cu["length"].as_f64().unwrap();
        assert!(cu_len > 0.0 && cu_len < 1000.0, "the gate takes its length from the straight pipe: {cu_len}");
        assert_eq!(cu["area"].as_f64(), Some(0.0));
        let cup = &cu["p"];
        let cup_s = serde_json::to_string(cup).unwrap();
        assert!(cup_s.starts_with("{\"mat\":\"copper\",\"cls\":\"L\",\"size\":\"3/4\",\"od\":0.875,"), "{cup_s}");
        assert_eq!(cup["dn"].as_f64(), Some(20.0));
        assert_eq!(cup["nps"].as_f64(), Some(0.75));
        let sp = sch.pipes.iter().find(|r| r.get("mat").and_then(J::as_str) == Some("spec:site-tube-a")).unwrap();
        assert_eq!((sp["system"].as_str(), sp["size"].as_str(), sp["label"].as_str()), (Some("chw"), Some("1\""), Some("1\"")));
        let pj = &sp["p"];
        assert_eq!(pj["spec"].as_str(), Some("site-tube-a"));
        assert_eq!(pj["odMm"].as_f64(), Some(25.4));
        assert_eq!(pj["metric"], J::Bool(true));
        assert_eq!(pj["pn"].as_str(), Some(""));
        assert_eq!(pj["weight"], J::Null);
        assert_eq!(pj["roughnessMm"], J::Null);
        assert!((pj["idMm"].as_f64().unwrap() - (pj["odMm"].as_f64().unwrap() - 2.0 * pj["wallMm"].as_f64().unwrap())).abs() < 1e-9);
        assert_eq!(pj["nps"].as_f64(), Some(1.0));
        let pj_s = serde_json::to_string(pj).unwrap();
        assert!(pj_s.starts_with("{\"mat\":\"spec:site-tube-a\",\"cls\":\"\",\"size\":\"1\\\"\","), "{pj_s}");
        assert_eq!(sp["n"].as_f64(), Some(1.0));
        assert_eq!(sp["length"].as_f64(), Some(1000.0));
        // ducts: one rect 400x200 row holding the straight run's segment and both segments of the elbow
        assert_eq!(sch.ducts.len(), 1);
        let d = &sch.ducts[0];
        assert_eq!((d["system"].as_str(), d["shape"].as_str(), d["label"].as_str()), (Some("supply"), Some("rect"), Some("400×200")));
        assert_eq!((d["w"].as_f64(), d["h"].as_f64(), d["flex"].as_bool()), (Some(400.0), Some(200.0), Some(false)));
        let d_s = serde_json::to_string(d).unwrap();
        assert!(
            d_s.starts_with("{\"system\":\"supply\",\"shape\":\"rect\",\"flex\":false,\"label\":\"400×200\",\"w\":400,\"h\":200,\"n\":"),
            "{d_s}"
        );
        assert_eq!(d["n"].as_f64(), Some(3.0));
        let dl = d["length"].as_f64().unwrap();
        assert!(dl > 1000.0 + 1e-6, "{dl}");
        assert!((d["area"].as_f64().unwrap() - 2.0 * (400.0 + 200.0) * dl).abs() < 1e-3);
        // fittings: the gate valve (pipe, a valve kind, its size label, no angle) and the duct elbow (angle 90)
        assert_eq!(sch.fittings.len(), 2);
        let gv = sch.fittings.iter().find(|r| r["what"].as_str() == Some("gate")).unwrap();
        assert_eq!(
            (gv["kind"].as_str(), gv["system"].as_str(), gv["valve"].as_bool(), gv["name"].as_str(), gv["size"].as_str()),
            (Some("pipe"), Some("cw"), Some(true), Some(""), Some("3/4\""))
        );
        assert_eq!(gv["angle"], J::Null);
        assert_eq!(gv["storey"], J::Null);
        assert_eq!(gv["n"].as_f64(), Some(1.0));
        assert_eq!(gv["length"].as_f64(), Some(0.0));
        assert_eq!(gv["ids"].as_array().unwrap().len(), 1);
        let bd = sch.fittings.iter().find(|r| r["what"].as_str() == Some("bend")).unwrap();
        assert_eq!(
            (bd["kind"].as_str(), bd["system"].as_str(), bd["valve"].as_bool(), bd["size"].as_str()),
            (Some("duct"), Some("supply"), Some(false), Some("400×200"))
        );
        assert_eq!(bd["angle"].as_f64(), Some(90.0));
    }
    #[test]
    fn drain_plan_size_drains_and_plan_reslope_as_the_js() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let mut ctx = WriteCtx::default();
        let storey = w.ids("IFCBUILDINGSTOREY")[0];
        let storey_guid = w.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let s = |n: &str, t: &str, v: &str| (n.to_string(), t.to_string(), P::s(v));
        // a pvc-esg san DN 50 run at y=0 and a copper san 2" run at y=8000
        let br_spec = json!({"kind": "pipe", "system": "san", "mat": "pvc-esg", "cls": "SN", "size": "50", "shape": "round",
            "slope": 0, "flow": 0, "points": [[0, 0, 0], [3000, 0, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]});
        let pr = place_run_in(&mut w, &mut ctx, &br_spec, None, None).unwrap();
        let cu_spec = json!({"kind": "pipe", "system": "san", "mat": "copper", "cls": "L", "size": "2", "shape": "round",
            "slope": 0, "flow": 0, "points": [[0, 8000, 0], [3000, 8000, 0]], "storey": storey_guid, "valves": [], "ends": [null, null]});
        let pc = place_run_in(&mut w, &mut ctx, &cu_spec, None, None).unwrap();
        // a wc fixture connector at (500, 0, 0) on the pvc run
        {
            let lp = w.line(storey).unwrap().unwrap().a("ObjectPlacement").href().unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            let pl = w.place_at(Some(lp), 0.0, 0.0, 0.0, 0.0).unwrap();
            let n = w.l("Fixture");
            let ot = w.l("Fixture");
            let asm =
                w.make("IFCELEMENTASSEMBLY", vec![g, oh, n, JV::Null, ot, JV::H(pl), JV::Null, JV::Null, JV::e("USERDEFINED")]).unwrap();
            w.contain(asm, storey).unwrap();
            let fr = w.axis_frame([500.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).unwrap();
            let plp = w.make("IFCLOCALPLACEMENT", vec![JV::H(lp), JV::H(fr)]).unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            let nm = w.l("Port");
            let fp = w
                .make(
                    "IFCDISTRIBUTIONPORT",
                    vec![g, oh, nm, JV::Null, JV::Null, JV::H(plp), JV::Null, JV::e("SOURCE"), JV::e("PIPE"), JV::e("DOMESTICCOLDWATER")],
                )
                .unwrap();
            let g = w.guid();
            let oh = w.owner_history();
            w.make("IFCRELCONNECTSPORTTOELEMENT", vec![g, oh, JV::Null, JV::Null, JV::H(fp), JV::H(asm)]).unwrap();
            w.upsert_pset(
                fp,
                CONNECTOR_PSET,
                &[
                    s("Domain", "IFCLABEL", "pipe"),
                    s("System", "IFCLABEL", "san"),
                    ("Size".into(), "IFCREAL".into(), P::Num(100.0)),
                    s("Flow", "IFCLABEL", "out"),
                    s("Key", "IFCLABEL", "k1"),
                    s("Fixture", "IFCLABEL", "wc"),
                ],
            )
            .unwrap();
        }
        // drainPlan: the pvc run bears the wc (6 UHC), may not go under DN 100 and grows to DN 100; the copper run is fine
        let plan = drain_plan(&mut w, None).unwrap();
        assert_eq!(plan.rows.len(), 2);
        let row = plan.get(&pr.guid).unwrap();
        assert_eq!(row.std, "br");
        assert_eq!(row.size, "50");
        assert_eq!(
            (row.need.as_deref(), row.need_nominal, row.grow, row.toobig, row.after),
            (Some("100"), Some(100.0), true, false, 100.0)
        );
        close(row.units, 6.0);
        close(row.floor, 100.0);
        assert_eq!(row.id, pr.created);
        let row = plan.get(&pc.guid).unwrap();
        assert_eq!(row.std, "us");
        assert_eq!((row.size.as_str(), row.need.as_deref(), row.grow, row.toobig, row.after), ("2", None, false, false, 2.0));
        close(row.units, 0.0);
        close(row.floor, 0.0);
        // planReslope: two outlets and none chosen asks for the outlet; chosen, the copper run falls at its code minimum
        match plan_reslope(&mut w, None, None, false).unwrap() {
            PlanReslopeResult::Ask { outlets } => assert_eq!(outlets.len(), 2),
            PlanReslopeResult::Plan(_) => panic!("expected ask"),
        }
        assert_eq!(reslope_drains(&mut w, &mut ctx, None, None, None, false).unwrap_err().0, "mep.err.reslope.outlet");
        let min = 0.25 / 12.0; // IPC 2021: 1/4 in. per foot for a 2 in. drain
        let PlanReslopeResult::Plan(p) = plan_reslope(&mut w, None, Some(&pc.guid), false).unwrap() else { panic!("expected plan") };
        assert!(p.ok);
        assert_eq!((p.count, p.moved), (1, 1));
        assert_eq!(p.changed, vec![pc.guid.clone()]);
        let r = &p.runs[0];
        assert_eq!((r.guid.as_str(), r.storey, r.id), (pc.guid.as_str(), Some(storey), pc.created));
        assert!((r.slope - min).abs() < 1e-12, "{}", r.slope);
        assert_eq!((r.points[0][0], r.points[0][1]), (0.0, 8000.0));
        // the corners are base heights: both rise by the fall the slope now draws (Hd + slope*H - zl)
        close(r.points[0][2], min * 3000.0);
        close(r.points[1][2], min * 3000.0);
        // sizeDrains: the pvc run takes DN 100 and its part is written again at the new size
        let old_part = read_runs(&mut w).unwrap().iter().find(|r| r.guid == pr.guid).unwrap().parts[0];
        size_drains(&mut w, &mut ctx, None, None).unwrap();
        let runs = read_runs(&mut w).unwrap();
        let r_br = runs.iter().find(|r| r.guid == pr.guid).unwrap();
        assert_eq!((r_br.size.as_str(), r_br.parts.len()), ("100", 1));
        let p100 = w.read_pset(r_br.parts[0], "CadCraft_Pipe").unwrap().unwrap();
        assert_eq!(p100.get("NominalSize").map(P::string).unwrap_or_default(), "100");
        assert_eq!(runs.iter().find(|r| r.guid == pc.guid).unwrap().size, "2");
        assert!(w.line(old_part).unwrap().is_none());
        // reslopeDrains: the copper run takes the minimum slope and its new corners; a second reslope changes nothing
        reslope_drains(&mut w, &mut ctx, None, None, Some(&pc.guid), false).unwrap();
        let runs = read_runs(&mut w).unwrap();
        let r_cu = runs.iter().find(|r| r.guid == pc.guid).unwrap();
        assert!((r_cu.slope - min).abs() < 1e-9, "{}", r_cu.slope); // the definition rounds the slope to 9 decimals
        close(r_cu.points[0][2], min * 3000.0);
        close(r_cu.points[1][2], min * 3000.0);
        let PlanReslopeResult::Plan(p2) = plan_reslope(&mut w, None, Some(&pc.guid), false).unwrap() else { panic!("expected plan") };
        assert!(p2.changed.is_empty());
    }
}
