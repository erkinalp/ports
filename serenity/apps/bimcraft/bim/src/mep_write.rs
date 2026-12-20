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

use std::collections::HashMap;

use cc_io_ifc::model::Id;

use crate::api::R;
use crate::draw::writer::{W, round_d, round6};
use crate::mep_inline::inline_of;
use crate::mep_layout::{LayoutPart, PortPoint};
use crate::mep_model::{OEM_KIND, RunValve, Section};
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

/// A spec's size row's `pn`/`weight` as written by `specRows` (None when the spec is not a pipe spec).
pub fn spec_size_row(reg: Option<&SpecRegistry>, mat: &str, size: &str) -> Option<(String, Option<f64>)> {
    let spec = reg?.spec_of_material(mat)?;
    let row = spec.sizes.iter().find(|z| z.name == size)?;
    Some((row.pn.clone(), row.weight))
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
}
