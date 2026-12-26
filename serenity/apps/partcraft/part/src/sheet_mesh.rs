//! sheet-mesh.js — the sheet metal features on the mesh kernel (0.12 ORS4.3; DOM-free): slices 1, 2, 4 and 5 of 5.
//!
//! Slice 2 adds the solid builders the installers are made of: `prism` and `sweep` (a section through whole-numbered
//! stations, `Manifold.warp` moving the straight solid's vertices), `miterSolid` (the mitred strip with its square ends
//! and bounds), `attach` (one bend and its leg from a straight edge), `outlineLeg` (the leg as a sketch's outline and
//! holes), `attachArc` (a bend and leg along a circular edge), `relief` (a rectangular bend relief), `offsetRun`,
//! `needBody`, and `pickedEdge` with brep.js `findEdge` (lineage.js `lineScore`/`edgeScore`, the `alt` keys from a Merge
//! faces) and `describeName`'s wording.
//!
//! Slice 1, the foundation:
//! the flat maps (`panelLocal`, `panelPoint`, `panelFlat`, `secOf`, `secDirs`, `bendFlat`, `faceARadius`), the small
//! geometry (`signedArea`, `ccw`, `clipLoops`, `clipKeep`, `areaOf`, `nearLoops`), the section polygons (`cutSection`,
//! `sectionPoly`, `segCount`), the sheet state (`stateFor`, `edit`, `store`, `allowance`) and the edge finders
//! (`sizeOf`, `panelAt`, `straightEdge`, `arcEdge`), with the `sheetmetal.js` helpers they call (`sheetOf`, `bendOf`,
//! `ownBendOf`, `bendAllowance`, `outsideSetback`).
//!
//! Slice 4 adds the first four installers (`sheetbase` with its plate and open-chain bent paths, `sheethem`,
//! `sheetcontour` and `sheetmiter`) with the helpers they need (`openChain`, the kernel-side `stateFor`), wired into
//! `kernel.rs::build_feature`; `sheetbase` is out of `exact_only` and its state lives in `Ctx::sheetmetal` (returned
//! with the rebuild as JS `regenerate` does).
//!
//! The sheet state (`ctx.sheetmetal`: feature id → the whole sheet after that feature; never changed once stored) is the
//! JS object kept as a part value: `{ baseId, kind: 'plate'|'bent'|'converted', t, r, k, table, pieces, flanges, notes }`.
//! A piece is a `panel`, a `bend`, or a `cleg` (the flat-free leg of a flange on a curved edge); the maps and the
//! finders work on those values as the JS does. `fail` becomes `Err` with the JS's words.
//!
//! Slice 5/5 (partial) adds the edge flange (`sheet_flange`): the straight-edge path (offsets, `rect` reliefs,
//! `up_point`/`leg_length`/`leg_at` with `up_to_length`'s warnings and the flange's `info`), the curved-edge path
//! (`arc_edge` + `attach_arc`), `profiled` (the leg as a sketch's outline and holes, `crate::sheet_profile::flange_outline`),
//! `segmented` (`segment_plan`/`segment_reliefs`), and the `st.flanges`/`bend.slitEnds` bookkeeping; `sheetflange` is
//! out of `part.rs` `exact_only`.
//!
//! Open after slice PAR-011 (what remains of sheet-mesh.js): the eight other installers of `installSheetMesh`
//! (`sheetjoin`, `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetrip`, `sheetform`, `sheetconvert`) with
//! their helpers (`sheetsBefore`, `moveFlat`, `turnOver`, `slab`, `growWall`, `wallOf`, `hingeOn`, `bentFrom`,
//! `seamRelief`, `gapFor`, `keepsOne`, `stateBefore`, `ripCorner`, `ripLine`, `formPlaces`, `formAcross`,
//! `nearestBend`, `trimToBend`, `lineOnPanel`, `sheetLine`, `splitBend`, `solidFaces`, `convertSolid`, `collar`) and
//! `sheet-join.js`/`sheet-rebend.js`; they reach `build_feature` and answer `build_failed`. The shape geometry of
//! `sheet-form.js` (`simpleLoop`, `prePunch`, `formFootprint`, `formSizeProblem`, `formTools`) and `sheet-profile.js`
//! `outlineRectangle` are still open, and `splitBend`/`ripLine`/`leanSolid` wait on `cc-manifold`
//! `CrossSection`/`Manifold` `offset`/`slice`. The rest of `sheetmetal.js` is [`crate::sheetmetal`], `readSheet` for
//! all thirteen types is `crate::readers::read_sheet` and the `sheet-form.js` data checks are [`crate::sheet_form`].

#[allow(unused_imports)]
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::kernel::{self, Ctx, H, Tool};
use crate::meshfaces;
use crate::sheet_join;
use crate::sketch;
use crate::spline::P2;
use crate::vec::{self as v, V3};
use cc_manifold::{CrossSection, FillRule, Status};
use serde_json::Value;
use std::collections::HashMap;

/// `RMIN`: a radius under 2 % of the thickness is drawn as 2 % (the flat uses the bend's own radius).
pub const RMIN: f64 = 0.02;
/// `DEG`: `Math.PI / 180`.
pub const DEG: f64 = core::f64::consts::PI / 180.0;
/// `sheetmetal.js` `LIMITS.length[0]`: the narrowest rip or seam gap / smallest length.
pub const LIMITS_LENGTH_MIN: f64 = 0.01;
/// `sheetmetal.js` `SHEET_STARTS`: the features a sheet state starts at.
pub const SHEET_STARTS: [&str; 2] = ["sheetbase", "sheetconvert"];

/// `minGap(th)`: the narrowest rip or seam gap: it stays two edges in the solid, the flat and the DXF.
pub fn min_gap(th: f64) -> f64 {
    js::max(RMIN * th, LIMITS_LENGTH_MIN)
}

// ---------------------------------------------------------------- value getters

fn v3(x: Option<&Value>) -> V3 {
    let a = jv::arr(x);
    let g = |i: usize| jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    [g(0), g(1), g(2)]
}

fn v2(x: Option<&Value>) -> P2 {
    let a = jv::arr(x);
    let g = |i: usize| jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    [g(0), g(1)]
}

/// A number a value stands for in JS arithmetic (`null` → 0; anything non-numeric → NaN).
fn num_js(v: &Value) -> f64 {
    match v {
        Value::Null => 0.0,
        _ => jv::as_num(Some(v)).unwrap_or(f64::NAN),
    }
}

fn loops_of(x: Option<&Value>) -> Vec<Vec<P2>> {
    jv::arr(x).iter().map(|l| jv::arr(Some(l)).iter().map(|q| v2(Some(q))).collect()).collect()
}

// ---------------------------------------------------------------- the maps (shared with sheet-unfold.js)

/// `panelLocal(p, q)`: `[a, b, h]` of a 3D point on a panel.
pub fn panel_local(p: &Value, q: V3) -> V3 {
    let d = v::sub(q, v3(p.get("o")));
    [v::dot(d, v3(p.get("x"))), v::dot(d, v3(p.get("y"))), v::dot(d, v3(p.get("nB")))]
}

/// `panelPoint(p, a, b, h)`: `o + a·x + b·y + h·nB`.
pub fn panel_point(p: &Value, a: f64, b: f64, h: f64) -> V3 {
    v::add(v3(p.get("o")), v::add(v::mul(v3(p.get("x")), a), v::add(v::mul(v3(p.get("y")), b), v::mul(v3(p.get("nB")), h))))
}

/// `panelFlat(p, a, b)`: the flat pattern's `[x, y]` of a point at `(a, b)` on the panel.
pub fn panel_flat(p: &Value, a: f64, b: f64) -> P2 {
    let f = p.get("flat");
    let fo = v2(f.and_then(|f| f.get("fo")));
    let fx = v2(f.and_then(|f| f.get("fx")));
    let fy = v2(f.and_then(|f| f.get("fy")));
    [fo[0] + a * fx[0] + b * fy[0], fo[1] + a * fx[1] + b * fy[1]]
}

/// `flatOf(p, q)`: the flat point of a 3D point on a panel.
pub fn flat_of(p: &Value, q: V3) -> P2 {
    let l = panel_local(p, q);
    panel_flat(p, l[0], l[1])
}

/// `linOf(p, d)`: a direction on the panel, in the flat.
pub fn lin_of(p: &Value, d: V3) -> P2 {
    let a = v::dot(d, v3(p.get("x")));
    let b = v::dot(d, v3(p.get("y")));
    let f = p.get("flat");
    let fx = v2(f.and_then(|f| f.get("fx")));
    let fy = v2(f.and_then(|f| f.get("fy")));
    [a * fx[0] + b * fy[0], a * fx[1] + b * fy[1]]
}

/// `secOf(sec, q)`: `(s, u, v)` of a 3D point in a bend's section.
pub fn sec_of(sec: &Value, q: V3) -> V3 {
    if !jv::truthy(sec.get("arc")) {
        let d = v::sub(q, v3(sec.get("o")));
        return [v::dot(d, v3(sec.get("e"))), v::dot(d, v3(sec.get("u"))), v::dot(d, v3(sec.get("v")))];
    }
    let o = v3(sec.get("o"));
    let sv = v3(sec.get("v"));
    let d = v::sub(q, o);
    let vv = v::dot(d, sv);
    let rad = v::sub(d, v::mul(sv, vv));
    let rho = v::len(rad);
    let a0 = v3(sec.get("a0"));
    let mut s = js::atan2(v::dot(rad, v::cross(sv, a0)), v::dot(rad, a0));
    if s < -1e-2 {
        s += 2.0 * core::f64::consts::PI;
    }
    let sg = jv::n(sec, "sg");
    [s, sg * (rho - jv::n(sec, "R")), vv]
}

/// `secDirs(sec, s)`: the unit vectors of the section's u and v at the along-position `s`.
pub fn sec_dirs(sec: &Value, s: f64) -> (V3, V3) {
    if !jv::truthy(sec.get("arc")) {
        return (v3(sec.get("u")), v3(sec.get("v")));
    }
    let a0 = v3(sec.get("a0"));
    let sv = v3(sec.get("v"));
    let rad = v::add(v::mul(a0, js::cos(s)), v::mul(v::cross(sv, a0), js::sin(s)));
    (v::mul(rad, jv::n(sec, "sg")), sv)
}

/// `bendFlat(fm, s, d)`: `(s, d)` in the bend's flat to `[x, y]`.
pub fn bend_flat(fm: &Value, s: f64, d: f64) -> P2 {
    if !jv::truthy(fm.get("arc")) {
        let fo = v2(fm.get("fo"));
        let fs = v2(fm.get("fs"));
        let fd = v2(fm.get("fd"));
        return [fo[0] + s * fs[0] + d * fd[0], fo[1] + s * fs[1] + d * fd[1]];
    }
    let rr = jv::n(fm, "R") + jv::n(fm, "sg") * d;
    let c = js::cos(s);
    let k = js::sin(s);
    let fc = v2(fm.get("fc"));
    let fa0 = v2(fm.get("fa0"));
    let fa1 = v2(fm.get("fa1"));
    [fc[0] + rr * (c * fa0[0] + k * fa1[0]), fc[1] + rr * (c * fa0[1] + k * fa1[1])]
}

/// `faceARadius(pc, th)`: the radius of face A in a bend.
pub fn face_a_radius(pc: &Value, th: f64) -> f64 {
    let r3 = jv::n(pc, "r3");
    if jv::truthy(pc.get("aIsV")) { r3 } else { r3 + th }
}

// ---------------------------------------------------------------- small geometry

/// `rect(a0, a1, b0, b1)`: one rectangular loop.
pub fn rect(a0: f64, a1: f64, b0: f64, b1: f64) -> Vec<Vec<P2>> {
    vec![vec![[a0, b0], [a1, b0], [a1, b1], [a0, b1]]]
}

/// `signedArea(l)`: twice the area's sign (positive counter-clockwise), halved.
pub fn signed_area(l: &[P2]) -> f64 {
    let mut s = 0.0;
    let n = l.len();
    for i in 0..n {
        if let (Some(p), Some(q)) = (l.get(i), l.get((i + 1) % n)) {
            s = (s + p[0] * q[1]) - q[0] * p[1];
        }
    }
    s / 2.0
}

/// `ccw(l)`: the loop wound counter-clockwise.
pub fn ccw(l: &[P2]) -> Vec<P2> {
    if signed_area(l) < 0.0 {
        let mut r = l.to_vec();
        r.reverse();
        r
    } else {
        l.to_vec()
    }
}

/// `clipLoops(loops, na, nb, c)`: keep the part of each loop with `na·a + nb·b ≤ c` (Sutherland–Hodgman).
pub fn clip_loops(loops: &[Vec<P2>], na: f64, nb: f64, c: f64) -> Vec<Vec<P2>> {
    let mut out = Vec::new();
    for lp in loops {
        let mut res: Vec<P2> = Vec::new();
        let n = lp.len();
        for i in 0..n {
            let (Some(p), Some(q)) = (lp.get(i), lp.get((i + 1) % n)) else { continue };
            let dp = na * p[0] + nb * p[1] - c;
            let dq = na * q[0] + nb * q[1] - c;
            if dp <= 0.0 {
                res.push(*p);
            }
            if (dp < 0.0 && dq > 0.0) || (dp > 0.0 && dq < 0.0) {
                let k = dp / (dp - dq);
                res.push([p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k]);
            }
        }
        if res.len() >= 3 && signed_area(&res).abs() > 1e-9 {
            out.push(res);
        }
    }
    out
}

/// `clipKeep(loops, cl)`: a converted sharp corner's cut: the half-plane `na·a + nb·b ≤ c` is kept; a cut with a run
/// (`ta·a + tb·b` between `t0` and `t1`) and a width `w` takes away only the band `c < na·a + nb·b < c + w` along it.
pub fn clip_keep(loops: &[Vec<P2>], cl: &Value) -> Vec<Vec<P2>> {
    let na = jv::n(cl, "na");
    let nb = jv::n(cl, "nb");
    let c = jv::n(cl, "c");
    if cl.get("ta").is_none() {
        return clip_loops(loops, na, nb, c);
    }
    let w = jv::n(cl, "w");
    if !(w > 1e-9) {
        return loops.to_vec();
    }
    let beyond = clip_loops(loops, -na, -nb, -c);
    let band = clip_loops(&beyond, na, nb, c + w);
    let ta = jv::n(cl, "ta");
    let tb = jv::n(cl, "tb");
    let t0 = jv::n(cl, "t0");
    let t1 = jv::n(cl, "t1");
    let mut out = clip_loops(loops, na, nb, c);
    out.extend(clip_loops(&beyond, -na, -nb, -(c + w)));
    out.extend(clip_loops(&band, ta, tb, t0));
    out.extend(clip_loops(&band, -ta, -tb, -t1));
    out
}

/// `areaOfLoop(l)`.
pub fn area_of_loop(l: &[P2]) -> f64 {
    signed_area(l).abs()
}

/// `areaOf(loops)`: the signed area of a set of loops (a loop inside another counts negative).
pub fn area_of(loops: &[Vec<P2>]) -> f64 {
    let mut s = 0.0;
    for (i, l) in loops.iter().enumerate() {
        let rest: Vec<Vec<P2>> = loops.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, x)| x.clone()).collect();
        let p = l.first().copied().unwrap_or([f64::NAN, f64::NAN]);
        let sign = if sketch::inside_loops(&rest, p) { -1.0 } else { 1.0 };
        s = s + signed_area(l).abs() * sign;
    }
    s
}

/// `nearLoops(loops, p, tol)`: is `p` within `tol` of an edge of a loop?
pub fn near_loops(loops: &[Vec<P2>], p: P2, tol: f64) -> bool {
    for l in loops {
        let n = l.len();
        for i in 0..n {
            let (Some(a), Some(b)) = (l.get(i), l.get((i + 1) % n)) else { continue };
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let l2 = dx * dx + dy * dy;
            let k = if l2 > 0.0 { js::max(0.0, js::min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2)) } else { 0.0 };
            if js::hypot2(p[0] - a[0] - dx * k, p[1] - a[1] - dy * k) <= tol {
                return true;
            }
        }
    }
    false
}

/// `cutSection(r3, th, theta, L, nseg, d)`: the section of an edge flange grown by `d` all round (what Trim to bend
/// cuts away).
pub fn cut_section(r3: f64, th: f64, theta: f64, l: f64, nseg: usize, d: f64) -> Vec<P2> {
    let at = |rad: f64, psi: f64| -> P2 { [rad * js::sin(psi), r3 - rad * js::cos(psi)] };
    let tan = [js::cos(theta), js::sin(theta)];
    let mut pts = Vec::new();
    for i in 0..=nseg {
        pts.push(at(r3 - d, theta * (i as f64) / (nseg as f64)));
    }
    for rad in [r3 - d, r3 + th + d] {
        let p = at(rad, theta);
        pts.push([p[0] + tan[0] * (l + d), p[1] + tan[1] * (l + d)]);
    }
    for i in (0..=nseg).rev() {
        pts.push(at(r3 + th + d, theta * (i as f64) / (nseg as f64)));
    }
    pts
}

/// `sectionPoly(r, th, theta, L, nseg, eps)`: the section of an edge flange in `(u, v)`: the bend about `(0, r)` and a
/// flat leg `L` long, reaching `eps` back into the edge.
pub fn section_poly(r: f64, th: f64, theta: f64, l: f64, nseg: usize, eps: f64) -> Vec<P2> {
    let at = |rad: f64, psi: f64| -> P2 { [rad * js::sin(psi), r - rad * js::cos(psi)] };
    let tan = [js::cos(theta), js::sin(theta)];
    let mut pts = vec![[-eps, 0.0]];
    for i in 0..=nseg {
        pts.push(at(r, theta * (i as f64) / (nseg as f64)));
    }
    if l > 0.0 {
        for rad in [r, r + th] {
            let p = at(rad, theta);
            pts.push([p[0] + tan[0] * l, p[1] + tan[1] * l]);
        }
    }
    for i in (0..=nseg).rev() {
        pts.push(at(r + th, theta * (i as f64) / (nseg as f64)));
    }
    pts.push([-eps, -th]);
    pts
}

/// `segCount(theta, res)`.
pub fn seg_count(theta: f64, res: f64) -> f64 {
    js::max(6.0, (theta.abs() / (2.0 * core::f64::consts::PI) * res).ceil())
}

// ---------------------------------------------------------------- sheetmetal.js: the helpers allowance uses

/// `sheetmetal.js` `sheetOf(part, i)`: the base flange (or converted solid) a feature at index `i` builds on: the last
/// one before it (None: none).
pub fn sheet_of(part: &Value, i: Option<usize>) -> Option<Value> {
    let feats = jv::arr(part.get("features"));
    let start = match i {
        Some(idx) if idx > 0 => idx - 1,
        _ => return None,
    };
    for j in (0..=start).rev() {
        let Some(f) = feats.get(j) else { continue };
        let ty = f.get("type").and_then(Value::as_str).unwrap_or("");
        if SHEET_STARTS.contains(&ty) && !jv::truthy(f.get("suppressed")) {
            return Some(f.clone());
        }
    }
    None
}

/// `sheetmetal.js` `ownBendOf(f)`: a flange's own unfold figure `{ k } | { ba }` (None: the sheet's setting).
pub fn own_bend_of(f: &Value) -> Option<Value> {
    if !jv::is_str(f.get("type"), "sheetflange") || !jv::truthy(f.get("unfold")) {
        return None;
    }
    if jv::is_str(f.get("unfold"), "k") {
        let mut o = jv::obj(vec![]);
        if let Some(x) = f.get("ownK") {
            jv::set(&mut o, "k", x.clone());
        }
        Some(o)
    } else {
        let mut o = jv::obj(vec![]);
        if let Some(x) = f.get("ownBa") {
            jv::set(&mut o, "ba", x.clone());
        }
        Some(o)
    }
}

/// `bendAllowance(theta, r, t, k)`.
pub fn bend_allowance(theta: f64, r: f64, t: f64, k: f64) -> f64 {
    theta * (r + k * t)
}

/// `outsideSetback(theta, r, t)`: from a bend's start to the sharp corner of the outside faces.
pub fn outside_setback(theta: f64, r: f64, t: f64) -> f64 {
    js::tan(theta / 2.0) * (r + t)
}

/// `sheetmetal.js` `bendOf(sheet, theta, r, own)`: the allowance of one bend → `{ ba, from, missing, deduction }`.
pub fn bend_of(sheet: &Value, theta: f64, r: f64, own: Option<&Value>) -> Value {
    let tt = jv::n(sheet, "t");
    let deg = theta * 180.0 / core::f64::consts::PI;
    let done = |ba: f64, from: &str, missing: bool| -> Value {
        let deduction = if deg < 180.0 - 1e-9 { jv::num(2.0 * outside_setback(theta, r, tt) - ba) } else { Value::Null };
        jv::obj(vec![("ba", jv::num(ba)), ("from", from.into()), ("missing", missing.into()), ("deduction", deduction)])
    };
    if let Some(own) = own {
        if let Some(ba) = own.get("ba") {
            return done(num_js(ba), "own-ba", false);
        }
        if let Some(k) = own.get("k") {
            return done(bend_allowance(theta, r, tt, num_js(k)), "own-k", false);
        }
    }
    let sk = jv::n(sheet, "k");
    let Some(tb) = sheet.get("table").filter(|x| jv::truthy(Some(x))) else {
        return done(bend_allowance(theta, r, tt, sk), "k", false);
    };
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6;
    let cell = |x: &Value, i: usize| jv::as_num(jv::arr(Some(x)).get(i)).unwrap_or(f64::NAN);
    let mut rows: Vec<&Value> = jv::arr(tb.get("rows")).iter().filter(|x| near(cell(x, 0), tt) && near(cell(x, 1), r)).collect();
    rows.sort_by(|a, b| {
        let d = cell(a, 2) - cell(b, 2);
        if d < 0.0 {
            core::cmp::Ordering::Less
        } else if d > 0.0 {
            core::cmp::Ordering::Greater
        } else {
            core::cmp::Ordering::Equal
        }
    });
    let mut vv: Option<f64> = None;
    if let Some(hit) = rows.iter().find(|x| (cell(x, 2) - deg).abs() <= 1e-6) {
        vv = Some(cell(hit, 3));
    } else if let Some(j) = rows.iter().position(|x| cell(x, 2) > deg) {
        if j > 0 {
            if let (Some(a), Some(b)) = (rows.get(j - 1), rows.get(j)) {
                vv = Some(cell(a, 3) + (cell(b, 3) - cell(a, 3)) * (deg - cell(a, 2)) / (cell(b, 2) - cell(a, 2)));
            }
        }
    }
    if let Some(v) = vv {
        let kind = jv::s(tb, "kind");
        let ba = if kind == "allowance" {
            v
        } else if kind == "k" {
            bend_allowance(theta, r, tt, v)
        } else {
            2.0 * outside_setback(theta, r, tt) - v
        };
        if ba > 0.0 && !(kind == "deduction" && deg >= 180.0 - 1e-9) {
            return done(ba, "table", false);
        }
    }
    done(bend_allowance(theta, r, tt, sk), "k", true)
}

// ---------------------------------------------------------------- the state

/// `newState(f, kind, sheet)`: a fresh sheet state for feature `f`.
pub fn new_state(f: &Value, kind: &str, sheet: &Value) -> Value {
    let table = sheet.get("table").filter(|x| jv::truthy(Some(x))).cloned().unwrap_or(Value::Null);
    jv::obj(vec![
        ("baseId", f.get("id").cloned().unwrap_or(Value::Null)),
        ("kind", kind.into()),
        ("t", sheet.get("t").cloned().unwrap_or(Value::Null)),
        ("r", sheet.get("r").cloned().unwrap_or(Value::Null)),
        ("k", sheet.get("k").cloned().unwrap_or(Value::Null)),
        ("table", table),
        ("pieces", Value::Array(vec![])),
        ("flanges", jv::obj(vec![])),
        ("notes", Value::Array(vec![])),
    ])
}

/// `stateFor(ctx, f)`: the sheet as the features before `f` left it. `sheetmetal` is `ctx.sheetmetal` (the states by
/// feature id) and `results` is `ctx.results` (`status` `ok`).
pub fn state_for(part: &Value, sheetmetal: &HashMap<String, Value>, results: &HashMap<String, Value>, f: &Value) -> Result<Value, String> {
    let feats = jv::arr(part.get("features"));
    let i = feats.iter().position(|x| jv::strict_eq(x.get("id"), f.get("id")));
    let Some(idx) = i else { return Err(t("sheet.err.no_base", &[])) };
    let Some(base) = sheet_of(part, Some(idx)) else { return Err(t("sheet.err.no_base", &[])) };
    for j in (0..idx).rev() {
        let Some(fj) = feats.get(j) else { continue };
        let id = js::str_of(fj.get("id"));
        let Some(st) = sheetmetal.get(&id) else { continue };
        let same_base = jv::strict_eq(st.get("baseId"), base.get("id"));
        let absorbed =
            st.get("absorbed").and_then(Value::as_array).is_some_and(|a| a.iter().any(|x| jv::strict_eq(Some(x), base.get("id"))));
        if !(same_base || absorbed) {
            continue;
        }
        let ok = results.get(&id).and_then(|r| r.get("status")).is_some_and(|s| jv::is_str(Some(s), "ok"));
        if ok {
            return Ok(st.clone());
        }
    }
    Err(t("sheet.err.no_base", &[]))
}

/// A copy of the sheet state to add to (`edit(st, f)`); ids of new pieces are `<feature>:<n>`.
#[derive(Clone, Debug)]
pub struct Edit {
    /// The plain state (its `pieces`, `flanges` and `notes` are fresh copies; the JS's `add` / `note` are methods).
    pub st: Value,
    fid: String,
    n: usize,
}

/// `edit(st, f)`: a copy of the state to add to; `add` numbers the pieces `<f.id>:<n>`.
pub fn edit(st: &Value, f: &Value) -> Edit {
    let mut next = Value::Object(serde_json::Map::new());
    if let Value::Object(m) = st {
        for (k, v) in m {
            let nv = match k.as_str() {
                "pieces" | "notes" => Value::Array(jv::arr(Some(v)).to_vec()),
                _ => v.clone(),
            };
            jv::set(&mut next, k, nv);
        }
    }
    Edit { st: next, fid: jv::s(f, "id").to_string(), n: 0 }
}

impl Edit {
    /// `next.add(pc)`: append a piece `{ id, feat, ...pc }` to the state and return it.
    pub fn add(&mut self, pc: &Value) -> Value {
        let id = format!("{}:{}", self.fid, self.n);
        self.n += 1;
        let mut piece = jv::obj(vec![("id", id.into()), ("feat", self.fid.clone().into())]);
        if let Value::Object(m) = pc {
            for (k, v) in m {
                jv::set(&mut piece, k, v.clone());
            }
        }
        if let Some(Value::Array(a)) = self.st.get_mut("pieces") {
            a.push(piece.clone());
        }
        piece
    }
    /// `next.note(k)`: add a note once.
    pub fn note(&mut self, k: &str) {
        if let Some(Value::Array(a)) = self.st.get_mut("notes") {
            if !a.iter().any(|x| jv::is_str(Some(x), k)) {
                a.push(k.into());
            }
        }
    }
    /// The plain state without `add` / `note` (what `store` keeps).
    pub fn plain(&self) -> Value {
        self.st.clone()
    }
    /// Change one field of a piece already added (`a.bend.shaped = true` in the JS mutates the stored object).
    pub fn amend(&mut self, id: &str, key: &str, val: Value) {
        if let Some(Value::Array(a)) = self.st.get_mut("pieces")
            && let Some(p) = a.iter_mut().find(|p| jv::is_str(p.get("id"), id))
        {
            jv::set(p, key, val);
        }
    }
}

/// `store(ctx, f, st, warnings)`: keep the state under `f.id`; the warnings joined once (`None` when there are none).
pub fn store(sheetmetal: &mut HashMap<String, Value>, f: &Value, ed: &Edit, warnings: &[String]) -> Option<String> {
    sheetmetal.insert(jv::s(f, "id").to_string(), ed.plain());
    join_warnings(warnings)
}

/// The warnings of one feature, each said once and joined by a space (`undefined` when there are none).
pub fn join_warnings(warnings: &[String]) -> Option<String> {
    if warnings.is_empty() {
        return None;
    }
    let mut uniq: Vec<&str> = Vec::new();
    for w in warnings {
        if !uniq.contains(&w.as_str()) {
            uniq.push(w.as_str());
        }
    }
    Some(uniq.join(" "))
}

/// `store(ctx, f, st, warnings)` into the rebuild's `ctx.sheetmetal` (JS Map: insertion order kept).
fn store_ctx(ctx: &mut Ctx, f: &Value, ed: &Edit, warnings: &[String]) -> Option<String> {
    ctx.sheetmetal.set(jv::s(f, "id"), ed.plain());
    join_warnings(warnings)
}

/// `allowance(st, theta, r, warnings, own)`: the allowance of a bend, saying it when the bend table has no row.
pub fn allowance(st: &Value, theta: f64, r: f64, warnings: &mut Vec<String>, own: Option<&Value>) -> Value {
    let b = bend_of(st, theta, r, own);
    if b.get("missing").is_some_and(|m| jv::truthy(Some(m))) {
        let msg = t(
            "sheet.warn.no_row",
            &[
                ("t", F::N(js::fixed_num(jv::n(st, "t"), 4))),
                ("r", F::N(js::fixed_num(r, 4))),
                ("angle", F::N(js::fixed_num(theta / DEG, 3))),
                ("k", F::N(jv::n(st, "k"))),
            ],
        );
        warnings.push(msg);
    }
    b
}

// ---------------------------------------------------------------- edges

/// `sizeOf(st)`: the largest flat extent of the sheet (kept to the sheet's own metal when picking).
pub fn size_of(st: &Value) -> f64 {
    let mut m = 1.0;
    for p in jv::arr(st.get("pieces")) {
        if !jv::is_str(p.get("k"), "panel") {
            continue;
        }
        for lp in jv::arr(p.get("region")) {
            for q in jv::arr(Some(lp)) {
                let a = v2(Some(q));
                m = js::max(m, js::hypot2(a[0], a[1]));
            }
        }
    }
    m
}

/// `panelAt(st, A, B, v, u)`: the panel that has the straight edge A–B on one of its faces, with `v` that face's
/// outward normal and `u` out of the edge.
pub fn panel_at(st: &Value, a: V3, b: V3, vv: V3, uu: V3) -> Option<Value> {
    let tol = 2e-4 * js::max(1.0, size_of(st) / 100.0);
    let mid = v::mul(v::add(a, b), 0.5);
    for p in jv::arr(st.get("pieces")) {
        if !jv::is_str(p.get("k"), "panel") {
            continue;
        }
        let n_b = v3(p.get("nB"));
        if (v::dot(n_b, vv).abs() - 1.0).abs() > 1e-5 || v::dot(n_b, uu).abs() > 1e-5 {
            continue;
        }
        let h = if v::dot(vv, n_b) > 0.0 { jv::n(st, "t") } else { 0.0 };
        let la = panel_local(p, a);
        let lb = panel_local(p, b);
        let lm = panel_local(p, mid);
        if (la[2] - h).abs() > tol || (lb[2] - h).abs() > tol {
            continue;
        }
        let du = [v::dot(uu, v3(p.get("x"))), v::dot(uu, v3(p.get("y")))];
        let step = js::max(10.0 * tol, 1e-3);
        let region = loops_of(p.get("region"));
        let inside = sketch::inside_loops(&region, [lm[0] - du[0] * step, lm[1] - du[1] * step]);
        let outside = !sketch::inside_loops(&region, [lm[0] + du[0] * step, lm[1] + du[1] * step]);
        if inside && outside && near_loops(&region, [lm[0], lm[1]], 20.0 * tol) {
            return Some(p.clone());
        }
    }
    None
}

/// `straightEdge(ctx, st, B, er, flip)`: a straight edge of the sheet → `{ panel, A, B, e, u, v, len }`.
pub fn straight_edge(st: &Value, b: &Value, er: &Value, flip: bool) -> Result<Value, String> {
    let tol = 1e-3 * js::max(1.0, size_of(st) / 100.0);
    let er_a = v3(er.get("a"));
    let er_b = v3(er.get("b"));
    let er_faces = jv::arr(er.get("faces"));
    let on = |fc: &Value, q: V3| v::dot(v::sub(q, v3(fc.get("o"))), v3(fc.get("n"))).abs() <= tol;
    let cands: Vec<&Value> = jv::arr(b.get("faces"))
        .iter()
        .filter(|fc| {
            jv::is_str(fc.get("type"), "plane")
                && er_faces.iter().any(|n| jv::strict_eq(Some(n), fc.get("name")))
                && on(fc, er_a)
                && on(fc, er_b)
        })
        .collect();
    for (i, big) in cands.iter().enumerate() {
        for (j, side) in cands.iter().enumerate() {
            if i == j || v::dot(v3(big.get("n")), v3(side.get("n"))).abs() > 1e-4 {
                continue;
            }
            let mut vv = v::norm(v3(big.get("n")));
            let e = v::norm(v::sub(er_b, er_a));
            let u0 = v::norm(v::cross(vv, e));
            let uu = if v::dot(u0, v3(side.get("n"))) < 0.0 { v::mul(u0, -1.0) } else { u0 };
            let Some(panel) = panel_at(st, er_a, er_b, vv, uu) else { continue };
            let mut aa = er_a;
            let mut bb = er_b;
            if flip {
                vv = v::mul(vv, -1.0);
                let tt = jv::n(st, "t");
                aa = v::add(aa, v::mul(vv, tt));
                bb = v::add(bb, v::mul(vv, tt));
            }
            return Ok(jv::obj(vec![
                ("panel", panel),
                ("A", jv::pt3(aa)),
                ("B", jv::pt3(bb)),
                ("e", jv::pt3(e)),
                ("u", jv::pt3(uu)),
                ("v", jv::pt3(vv)),
                ("len", jv::num(v::len(v::sub(er_b, er_a)))),
            ]));
        }
    }
    Err(t("sheet.err.not_sheet", &[("t", F::N(js::fixed_num(jv::n(st, "t"), 4)))]))
}

/// `arcEdge(ctx, st, B, er, flip)`: a curved (circular) edge of the sheet → `{ panel, c, a0, v, R, sg, phi }`.
pub fn arc_edge(st: &Value, er: &Value, flip: bool) -> Result<Value, String> {
    let circ = er.get("circ").cloned().unwrap_or(Value::Null);
    let circ_c = v3(circ.get("c"));
    let circ_n = v3(circ.get("n"));
    let circ_r = jv::n(&circ, "r");
    let tol = 2e-3 * js::max(1.0, size_of(st) / 100.0);
    let radial = |q: V3, vv: V3| -> V3 {
        let d = v::sub(q, circ_c);
        let dj = v::dot(d, vv);
        v::norm(v::sub(d, v::mul(vv, dj)))
    };
    let er_a = v3(er.get("a"));
    let er_b = v3(er.get("b"));
    let er_at = v3(er.get("at"));
    for p in jv::arr(st.get("pieces")) {
        if !jv::is_str(p.get("k"), "panel") {
            continue;
        }
        let n_b = v3(p.get("nB"));
        if (v::dot(n_b, circ_n).abs() - 1.0).abs() > 1e-5 {
            continue;
        }
        let h = panel_local(p, circ_c)[2];
        let on_a = h.abs() <= tol;
        let on_b = (h - jv::n(st, "t")).abs() <= tol;
        if !on_a && !on_b {
            continue;
        }
        let mut vv = v::mul(n_b, if on_a { -1.0 } else { 1.0 });
        let rm = radial(er_at, vv);
        let probe = js::max(10.0 * tol, circ_r * 2e-3);
        let region = loops_of(p.get("region"));
        let at = |rr: f64| -> bool {
            let l = panel_local(p, v::add(circ_c, v::mul(rm, rr)));
            sketch::inside_loops(&region, [l[0], l[1]])
        };
        let inner = at(circ_r - probe);
        let outer = at(circ_r + probe);
        if inner == outer {
            continue;
        }
        let sg = if inner { 1.0 } else { -1.0 };
        let mut c = circ_c;
        if flip {
            vv = v::mul(vv, -1.0);
            c = v::add(c, v::mul(vv, jv::n(st, "t")));
        }
        let closed = v::len(v::sub(er_a, er_b)) <= tol;
        let mut a0 = radial(er_a, vv);
        let mut phi = 2.0 * core::f64::consts::PI;
        if !closed {
            let ang = |q: V3, from: V3, vv: V3| -> f64 {
                let r = radial(q, vv);
                let mut x = js::atan2(v::dot(r, v::cross(vv, from)), v::dot(r, from));
                if x <= 0.0 {
                    x += 2.0 * core::f64::consts::PI;
                }
                x
            };
            if ang(er_at, a0, vv) < ang(er_b, a0, vv) {
                phi = ang(er_b, a0, vv);
            } else {
                a0 = radial(er_b, vv);
                phi = ang(er_a, a0, vv);
            }
        }
        return Ok(jv::obj(vec![
            ("panel", p.clone()),
            ("c", jv::pt3(c)),
            ("a0", jv::pt3(a0)),
            ("v", jv::pt3(vv)),
            ("R", jv::num(circ_r)),
            ("sg", jv::num(sg)),
            ("phi", jv::num(phi)),
        ]));
    }
    Err(t("sheet.err.not_sheet", &[("t", F::N(js::fixed_num(jv::n(st, "t"), 4)))]))
}

// ---------------------------------------------------------------- solids

/// `Sizes`: a bend's section and flat figure (`{ r3, th, theta, L, nseg, eps, ba }` of `miterSolid`).
#[derive(Clone, Copy, Debug)]
pub struct Sizes {
    pub r3: f64,
    pub th: f64,
    pub theta: f64,
    pub l: f64,
    pub nseg: usize,
    pub eps: f64,
    pub ba: f64,
}

/// One end of a mitre (`{ tan, off }`).
#[derive(Clone, Copy, Debug)]
pub struct MiterEnd {
    pub tan: f64,
    pub off: f64,
}
/// A flange's mitre at both ends (`[start, end]`, each `null` for a square end).
pub type Miter = [Option<MiterEnd>; 2];

fn num_field(x: &Value, k: &str) -> f64 {
    match x.get(k) {
        Some(v) => num_js(v),
        None => f64::NAN,
    }
}

/// `miter` of an edge flange's options (`f.miter`): `[{ tan, off } | null, …]` or `None`.
pub fn miter_of(v: Option<&Value>) -> Option<Miter> {
    let v = v.filter(|x| jv::truthy(Some(x)))?;
    let arr = jv::arr(Some(v));
    let one = |i: usize| -> Option<MiterEnd> {
        let x = arr.get(i)?;
        if !jv::truthy(Some(x)) {
            return None;
        }
        Some(MiterEnd { tan: num_field(x, "tan"), off: num_field(x, "off") })
    };
    Some([one(0), one(1)])
}

/// `prism(ctx, poly, X, Y, w, o, z0, z1)`: the polygon (in the plane X, Y at o) extruded from z0 to z1 along w (a unit
/// vector square to both, either way).
pub fn prism(ctx: &mut Ctx, poly: &[P2], x: V3, y: V3, w: V3, o: V3, z0: f64, z1: f64) -> H {
    let z = v::cross(x, y);
    let same = v::dot(z, w) > 0.0;
    let lp = ccw(poly);
    let cs = CrossSection::new(&[lp], FillRule::Positive);
    let origin = v::add(o, v::mul(w, if same { z0 } else { z1 }));
    let straight = ctx.t(kernel::cs_extrude(&cs, z1 - z0, 0, 0.0, [1.0, 1.0]));
    let m = kernel::xf(&straight, &v::basis_matrix(x, y, z, origin));
    ctx.t(m)
}

/// `sweep(ctx, section, steps, map, flip)`: a section swept through whole-numbered stations 0 … steps; `map` places a
/// section point at `(x, y, station)` (the vertices of the straight extrusion are moved in manifold's own 64-bit, so they
/// meet the faces they join). A map that mirrors the section (`flip`) has the section's winding turned first.
pub fn sweep(ctx: &mut Ctx, section: &[P2], steps: f64, map: &dyn Fn(f64, f64, f64) -> V3, flip: bool) -> Result<H, String> {
    let turned: Vec<P2> = if flip { section.iter().map(|q| [-q[0], q[1]]).collect() } else { section.to_vec() };
    let poly = ccw(&turned);
    let cs = CrossSection::new(&[poly], FillRule::Positive);
    let straight = ctx.t(kernel::cs_extrude(&cs, steps, kernel::js_int(steps - 1.0), 0.0, [1.0, 1.0]));
    let warped = straight.warp(&|p: [f64; 3]| map(if flip { -p[0] } else { p[0] }, p[1], js::round(p[2])));
    let solid = ctx.t(warped);
    if solid.status() != Status::NoError || solid.is_empty() {
        return Err(t("sheet.err.build", &[]));
    }
    Ok(solid)
}

/// The solid of a mitred flange and its bounds along the strip.
pub struct MiterSolid {
    pub solid: H,
    pub bounds: Vec<[f64; 2]>,
}

/// `miterSolid(ctx, edge, { r3, th, theta, L, nseg, eps, ba }, miter)`: the solid of a mitred flange. Its ends are cut
/// square to the sheet, as the flat blank is cut: at each distance along the strip the end sits where the layer of the
/// sheet that reaches least far meets the miter, so two mitred flanges close on their inner faces and never run into
/// each other. `miter` is `[start, end]`, each `null` for a square end.
pub fn miter_solid(ctx: &mut Ctx, edge: &Value, sizes: &Sizes, miter: Option<&Miter>) -> Result<MiterSolid, String> {
    let s0 = v3(edge.get("S0"));
    let e = v3(edge.get("e"));
    let u = v3(edge.get("u"));
    let vv = v3(edge.get("v"));
    let run = jv::n(edge, "run");
    let Sizes { r3, th, theta, l, nseg, eps, ba } = *sizes;
    let tan = [js::cos(theta), js::sin(theta)];
    struct Station {
        at: [[f64; 2]; 2],
        reach: [f64; 2],
        d: Option<f64>,
    }
    let mut stations: Vec<Station> = vec![Station { at: [[-eps, 0.0], [-eps, -th]], reach: [0.0, 0.0], d: None }];
    let push = |stations: &mut Vec<Station>, psi: f64, w: f64| {
        let mk = |rad: f64| [rad * js::sin(psi) + tan[0] * w, r3 - rad * js::cos(psi) + tan[1] * w];
        let pts = [mk(r3), mk(r3 + th)];
        stations.push(Station { at: pts, reach: [pts[0][0], pts[1][0]], d: Some(ba * psi / theta + w) });
    };
    for i in 0..=nseg {
        push(&mut stations, theta * (i as f64) / (nseg as f64), 0.0);
    }
    if l > 0.0 {
        push(&mut stations, theta, l);
    }
    let ends = |st: &Station| -> [f64; 2] {
        let mut out = [0.0; 2];
        for (k, slot) in out.iter_mut().enumerate() {
            let mt = miter.and_then(|m| m[k]);
            let mut reach = vec![st.reach[0], st.reach[1]];
            if let Some(m) = mt
                && m.tan < 0.0
            {
                let d = st.d.unwrap_or(0.0);
                reach.push(if d == 0.0 || d.is_nan() { 0.0 } else { d });
            }
            let over = match mt {
                Some(m) => reach.iter().map(|x| x * m.tan).fold(f64::INFINITY, js::min) - m.off,
                None => 0.0,
            };
            *slot = if k == 0 { -over } else { run + over };
        }
        out
    };
    let mut bounds: Vec<[f64; 2]> = Vec::with_capacity(stations.len());
    for st in &stations {
        let [lo, hi] = ends(st);
        if !(hi - lo > 1e-6) {
            return Err(t("sheet.miter.err.short", &[]));
        }
        bounds.push([lo, hi]);
    }
    let place = |x: f64, y: f64, station: f64| -> V3 {
        let i = station as usize;
        let b = bounds.get(i).copied().unwrap_or([f64::NAN, f64::NAN]);
        let st = stations.get(i);
        let a = st.map_or([f64::NAN; 2], |s| s.at[0]);
        let bb = st.map_or([f64::NAN; 2], |s| s.at[1]);
        let s = b[0] + (b[1] - b[0]) * x;
        v::add(s0, v::add(v::mul(e, s), v::add(v::mul(u, a[0] + (bb[0] - a[0]) * y), v::mul(vv, a[1] + (bb[1] - a[1]) * y))))
    };
    let flip = v::dot(v::cross(e, v::mul(vv, -1.0)), u) < 0.0;
    let unit_sq: [P2; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let steps = (stations.len().saturating_sub(1)) as f64;
    let solid = sweep(ctx, &unit_sq, steps, &|x, y, i| place(x, y, i), flip)?;
    Ok(MiterSolid { solid, bounds: bounds.into_iter().skip(1).collect() })
}

/// `attach` options: `{ theta, r, L, miter = null, tag = '', name = f.name, outline = null }`.
pub struct AttachOpts<'a> {
    pub theta: f64,
    pub r: f64,
    pub l: f64,
    pub miter: Option<Miter>,
    pub tag: &'a str,
    /// `None` = `f.name`.
    pub name: Option<String>,
    pub outline: Option<&'a Value>,
}
impl<'a> AttachOpts<'a> {
    /// The plain options of a bend at `theta`, radius `r` and leg length `l`.
    pub fn new(theta: f64, r: f64, l: f64) -> AttachOpts<'a> {
        AttachOpts { theta, r, l, miter: None, tag: "", name: None, outline: None }
    }
}

/// What `attach` makes: the tool, the outlined leg's tool (when `outline`), the bend and leg pieces, the tip and the
/// bend allowance.
pub struct Attached {
    pub tool: Tool,
    pub leg_tool: Option<Tool>,
    pub bend: Value,
    pub leg: Option<Value>,
    pub tip: Value,
    pub ba: f64,
}

/// `attach(ctx, f, st, edge, opts, warnings)`: one bend and its leg from a straight edge: the building block of the edge
/// flange, the hem, the contour and miter flanges. `edge` is `{ panel, S0 (the edge's start on face v), e, u, v, run }`.
pub fn attach(
    ctx: &mut Ctx,
    f: &Value,
    ed: &mut Edit,
    edge: &Value,
    opts: &AttachOpts,
    warnings: &mut Vec<String>,
) -> Result<Attached, String> {
    let panel = edge.get("panel").cloned().unwrap_or(Value::Null);
    let s0 = v3(edge.get("S0"));
    let e = v3(edge.get("e"));
    let u = v3(edge.get("u"));
    let vv = v3(edge.get("v"));
    let run = jv::n(edge, "run");
    let th = jv::n(&ed.st, "t");
    let theta = opts.theta;
    let r = opts.r;
    let l = opts.l;
    let r3 = js::max(r, RMIN * th);
    let res = ctx.resolution_or64();
    let nseg_f = seg_count(theta, res);
    let eps = 2e-5 * js::max(1.0, th);
    let own = own_bend_of(f);
    let al = allowance(&ed.st, theta, r, warnings, own.as_ref());
    let al_ba = jv::n(&al, "ba");
    let a_is_v = v::dot(vv, v3(panel.get("nB"))) < 0.0;
    let sa = if a_is_v { s0 } else { v::sub(s0, v::mul(vv, th)) };
    let sec = jv::obj(vec![("o", jv::pt3(s0)), ("e", jv::pt3(e)), ("u", jv::pt3(u)), ("v", jv::pt3(vv))]);
    let fm_fo = flat_of(&panel, sa);
    let fm_fs = lin_of(&panel, e);
    let fm_fd = lin_of(&panel, u);
    let fm = jv::obj(vec![("fo", jv::pt2(fm_fo)), ("fs", jv::pt2(fm_fs)), ("fd", jv::pt2(fm_fd))]);
    let sizes = Sizes { r3, th, theta, l: js::max(0.0, l), nseg: nseg_f as usize, eps, ba: al_ba };
    let cut = if opts.miter.as_ref().is_some_and(|m| m[0].is_some() || m[1].is_some()) {
        Some(miter_solid(ctx, edge, &sizes, opts.miter.as_ref())?)
    } else {
        None
    };
    let mid1 = cut.as_ref().map_or([0.0, run], |c| c.bounds.get(sizes.nseg).copied().unwrap_or([0.0, run]));
    let last = cut.as_ref().map_or([0.0, run], |c| c.bounds.last().copied().unwrap_or([0.0, run]));
    let (s0_bound, s1_bound) = match &cut {
        Some(c) => {
            (c.bounds.iter().map(|b| b[0]).fold(f64::INFINITY, js::min), c.bounds.iter().map(|b| b[1]).fold(f64::NEG_INFINITY, js::max))
        }
        None => (0.0, run),
    };
    let centre: Value = match &cut {
        Some(c) => {
            let x = nseg_f / 2.0;
            let fi = x.floor() as usize;
            let ci = x.ceil() as usize;
            let mut arr = Vec::with_capacity(2);
            for k in 0..2 {
                let a = c.bounds.get(fi).map_or(f64::NAN, |b| b[k]);
                let b = c.bounds.get(ci).map_or(f64::NAN, |b| b[k]);
                arr.push(jv::num((a + b) / 2.0));
            }
            Value::Array(arr)
        }
        None => Value::Null,
    };
    let panel_a_up = panel.get("aUp").and_then(Value::as_bool);
    let up = Some(a_is_v) == panel_a_up;
    let up_v = panel.get("aUp").cloned().unwrap_or(Value::Null);
    let name_v: Option<Value> = match &opts.name {
        Some(n) => Some(Value::String(n.clone())),
        None => f.get("name").cloned(),
    };
    let mid = v::add(s0, v::mul(e, run / 2.0));
    let mut bend_pc = jv::obj(vec![
        ("k", "bend".into()),
        ("parent", panel.get("id").cloned().unwrap_or(Value::Null)),
        ("j", jv::pt3(mid)),
        ("sec", sec),
        ("r3", jv::num(r3)),
        ("r", jv::num(r)),
        ("theta", jv::num(theta)),
        ("aIsV", a_is_v.into()),
        ("ba", jv::num(al_ba)),
        ("deduction", al.get("deduction").cloned().unwrap_or(Value::Null)),
        ("from", al.get("from").cloned().unwrap_or(Value::Null)),
    ]);
    if let Some(ownv) = &own
        && let Some(k) = ownv.get("k")
    {
        jv::set(&mut bend_pc, "ownK", k.clone());
    }
    for (k, val) in [
        ("s0", jv::num(s0_bound)),
        ("s1", jv::num(s1_bound)),
        ("centre", centre),
        ("fm", fm.clone()),
        ("nseg", jv::num(nseg_f)),
        ("up", up.into()),
    ] {
        jv::set(&mut bend_pc, k, val);
    }
    if let Some(n) = &name_v {
        jv::set(&mut bend_pc, "bendName", n.clone());
    }
    if let Some(id) = f.get("id") {
        jv::set(&mut bend_pc, "fid", id.clone());
    }
    let mut bend = ed.add(&bend_pc);
    let c = v::add(s0, v::mul(vv, r3));
    let radial = v::sub(v::mul(u, js::sin(theta)), v::mul(vv, js::cos(theta)));
    let tan = v::add(v::mul(u, js::cos(theta)), v::mul(vv, js::sin(theta)));
    let ra = if a_is_v { r3 } else { r3 + th };
    let leg_o = v::add(c, v::mul(radial, ra));
    let nb = v::mul(radial, if a_is_v { 1.0 } else { -1.0 });
    let flat_leg = jv::obj(vec![
        ("fo", jv::pt2([fm_fo[0] + fm_fd[0] * al_ba, fm_fo[1] + fm_fd[1] * al_ba])),
        ("fx", jv::pt2(fm_fs)),
        ("fy", jv::pt2(fm_fd)),
    ]);
    let mut leg: Option<Value> = None;
    if l > 1e-9 {
        let pc = jv::obj(vec![
            ("k", "panel".into()),
            ("parent", bend.get("id").cloned().unwrap_or(Value::Null)),
            ("j", jv::pt3(v::add(leg_o, v::mul(e, run / 2.0)))),
            ("o", jv::pt3(leg_o)),
            ("x", jv::pt3(e)),
            ("y", jv::pt3(tan)),
            ("nB", jv::pt3(nb)),
            (
                "region",
                Value::Array(vec![Value::Array(vec![
                    jv::pt2([mid1[0], 0.0]),
                    jv::pt2([mid1[1], 0.0]),
                    jv::pt2([last[1], l]),
                    jv::pt2([last[0], l]),
                ])]),
            ),
            ("flat", flat_leg.clone()),
            ("aUp", up_v.clone()),
        ]);
        leg = Some(ed.add(&pc));
    }
    let mut leg_tool: Option<Tool> = None;
    if let Some(outline) = opts.outline {
        // the leg is the sketch's outline and holes, not a rectangle (L is 0: the solid above is the bend alone)
        jv::set(&mut bend, "shaped", true.into());
        ed.amend(jv::s(&bend, "id"), "shaped", true.into());
        let x0 = jv::n(outline, "x0");
        let region: Vec<Value> = jv::arr(outline.get("loops"))
            .iter()
            .map(|lp| {
                Value::Array(
                    jv::arr(Some(lp))
                        .iter()
                        .map(|q| {
                            let a = v2(Some(q));
                            jv::pt2([a[0] - x0, a[1]])
                        })
                        .collect(),
                )
            })
            .collect();
        let pc = jv::obj(vec![
            ("k", "panel".into()),
            ("parent", bend.get("id").cloned().unwrap_or(Value::Null)),
            ("j", jv::pt3(v::add(leg_o, v::mul(e, run / 2.0)))),
            ("o", jv::pt3(leg_o)),
            ("x", jv::pt3(e)),
            ("y", jv::pt3(tan)),
            ("nB", jv::pt3(nb)),
            ("region", Value::Array(region)),
            ("flat", flat_leg),
            ("aUp", up_v),
        ]);
        leg = Some(ed.add(&pc));
        let at =
            jv::obj(vec![("o", jv::pt3(v::add(c, v::mul(radial, r3)))), ("x", jv::pt3(e)), ("y", jv::pt3(tan)), ("out", jv::pt3(radial))]);
        leg_tool = Some(outline_leg(ctx, f, &ed.st, outline, &at, eps)?);
    }
    let xs = v::cross(u, vv);
    let solid: H = match &cut {
        Some(c) => c.solid.clone(),
        None => {
            let poly = section_poly(r3, th, theta, l, sizes.nseg, eps);
            let along = v::dot(xs, e) > 0.0;
            prism(ctx, &poly, u, vv, xs, s0, if along { 0.0 } else { -run }, if along { run } else { -0.0 })
        }
    };
    let ie = v::add(c, v::mul(radial, r3));
    let oe = v::add(c, v::mul(radial, r3 + th));
    let fid = jv::s(f, "id").to_string();
    let nm = |k: &str| format!("{fid}.side:{k}{}", opts.tag);
    let named = |k: &str| if opts.tag.is_empty() { format!("{fid}.{k}") } else { nm(k) };
    let mut surfs = vec![
        kernel::surf_plane(&nm("leg"), radial, ie),
        kernel::surf_plane(&nm("oleg"), radial, oe),
        kernel::surf_plane(&nm("tip"), tan, v::add(ie, v::mul(tan, l))),
        kernel::surf_plane(&nm("base"), u, v::sub(s0, v::mul(u, eps))),
        kernel::surf_plane(&named("start"), e, v::add(s0, v::mul(e, s0_bound))),
        kernel::surf_plane(&named("end"), e, v::add(s0, v::mul(e, s1_bound))),
        kernel::surf_cylinder(&nm("iarc"), c, e, r3),
        kernel::surf_cylinder(&nm("oarc"), c, e, r3 + th),
    ];
    if opts.outline.is_some() {
        let dropped = [nm("leg"), nm("oleg"), nm("tip")];
        surfs.retain(|s| !dropped.iter().any(|n| jv::is_str(s.get("name"), n)));
    }
    let tool = Tool { m: solid, op: "add".into(), surfs: Some(Value::Array(surfs)) };
    let tip_panel = match &leg {
        Some(lg) => lg.clone(),
        None => panel.clone(),
    };
    let tip = jv::obj(vec![
        ("panel", tip_panel),
        ("S0", jv::pt3(v::add(ie, v::mul(tan, l)))),
        ("e", jv::pt3(e)),
        ("u", jv::pt3(tan)),
        ("v", jv::pt3(v::mul(radial, -1.0))),
        ("run", jv::num(run)),
    ]);
    Ok(Attached { tool, leg_tool, bend, leg, tip, ba: al_ba })
}

/// `outlineLeg(ctx, f, st, outline, at, eps)`: the flat leg as a sketch draws it: its outline and holes, through the
/// sheet. `at = { o (the inner face's corner where the bend's run starts), x (along the edge), y (out from the bend), out
/// (to the other face) }`. The side on Y = 0 reaches `eps` into the bend, so the two join.
pub fn outline_leg(ctx: &mut Ctx, f: &Value, st: &Value, outline: &Value, at: &Value, eps: f64) -> Result<Tool, String> {
    let th = jv::n(st, "t");
    let sk = outline.get("sk").cloned().unwrap_or(Value::Null);
    let x0 = jv::n(outline, "x0");
    let height = jv::n(outline, "height");
    let tol = 1e-6 * js::max(js::max(1.0, size_of(st)), height);
    let ao = v3(at.get("o"));
    let ax = v3(at.get("x"));
    let ay = v3(at.get("y"));
    let aout = v3(at.get("out"));
    let z = v::cross(ax, ay);
    let same = v::dot(z, aout) > 0.0;
    let loops: Vec<Vec<P2>> = loops_of(outline.get("loops"))
        .iter()
        .map(|l| l.iter().map(|q| [q[0] - x0, if q[1].abs() <= tol { -eps } else { q[1] }]).collect())
        .collect();
    let cs = CrossSection::new(&loops, FillRule::EvenOdd);
    let origin = if same { ao } else { v::add(ao, v::mul(aout, th)) };
    let straight = ctx.t(kernel::cs_extrude(&cs, th, 0, 0.0, [1.0, 1.0]));
    let m = ctx.t(kernel::xf(&straight, &v::basis_matrix(ax, ay, z, origin)));
    if m.status() != Status::NoError || m.is_empty() {
        return Err(t("sheet.err.build", &[]));
    }
    let fid = jv::s(f, "id").to_string();
    let to3 = |p: P2| v::add(ao, v::add(v::mul(ax, p[0] - x0), v::mul(ay, p[1])));
    let mut surfs = vec![
        kernel::surf_plane(&format!("{fid}.side:leg"), aout, ao),
        kernel::surf_plane(&format!("{fid}.side:oleg"), aout, v::add(ao, v::mul(aout, th))),
    ];
    for cv in jv::arr(outline.get("curves")) {
        let id = js::str_of(cv.get("id"));
        let nm = format!("{fid}.side:{id}");
        let ent = jv::arr(sk.get("entities")).iter().find(|x| jv::is_str(x.get("id"), &id));
        let Some(ent) = ent else {
            surfs.push(kernel::surf_other(&nm));
            continue;
        };
        let ty = jv::s(ent, "type");
        if ty == "line" {
            let a = to3(sketch::pxy(&sk, jv::s(ent, "p1")));
            let b = to3(sketch::pxy(&sk, jv::s(ent, "p2")));
            surfs.push(kernel::surf_span(kernel::surf_plane(&nm, v::cross(v::sub(b, a), aout), a), a, b));
        } else if ty == "circle" || ty == "arc" {
            let cpt = sketch::pxy(&sk, jv::s(ent, "c"));
            let s = if ty == "arc" { Some(sketch::pxy(&sk, jv::s(ent, "s"))) } else { None };
            let rr = match s {
                Some(s) => js::hypot2(s[0] - cpt[0], s[1] - cpt[1]),
                None => jv::n(ent, "r"),
            };
            surfs.push(kernel::surf_cylinder(&nm, to3(cpt), aout, rr));
        } else {
            surfs.push(kernel::surf_other(&nm));
        }
    }
    Ok(Tool { m, op: "add".into(), surfs: Some(Value::Array(surfs)) })
}

/// What `attachArc` makes: the tool and the bend piece.
pub struct AttachArc {
    pub tool: Tool,
    pub bend: Value,
}

/// `attachArc(ctx, f, st, edge, { theta, r, L }, warnings)`: a bend and leg along a circular edge. The leg stretches or
/// shrinks the metal: its flat is measured radially.
#[allow(clippy::too_many_arguments)]
pub fn attach_arc(
    ctx: &mut Ctx,
    f: &Value,
    ed: &mut Edit,
    edge: &Value,
    theta: f64,
    r: f64,
    l: f64,
    warnings: &mut Vec<String>,
) -> Result<AttachArc, String> {
    let panel = edge.get("panel").cloned().unwrap_or(Value::Null);
    let c = v3(edge.get("c"));
    let a0 = v3(edge.get("a0"));
    let vv = v3(edge.get("v"));
    let big_r = jv::n(edge, "R");
    let sg = jv::n(edge, "sg");
    let phi = jv::n(edge, "phi");
    let th = jv::n(&ed.st, "t");
    let r3 = js::max(r, RMIN * th);
    let res = ctx.resolution_or64();
    let nseg_f = seg_count(theta, res);
    let nseg = nseg_f as usize;
    let eps = 2e-5 * js::max(1.0, th);
    let own = own_bend_of(f);
    let al = allowance(&ed.st, theta, r, warnings, own.as_ref());
    let al_ba = jv::n(&al, "ba");
    let a_is_v = v::dot(vv, v3(panel.get("nB"))) < 0.0;
    let poly: Vec<P2> = section_poly(r3, th, theta, l, nseg, eps).iter().map(|q| [big_r + sg * q[0], q[1]]).collect();
    let rho_min = poly.iter().map(|q| q[0]).fold(f64::INFINITY, js::min);
    let rho_max = poly.iter().map(|q| q[0]).fold(f64::NEG_INFINITY, js::max);
    let arc_fit = || t("sheet.err.arc_fit", &[("r", F::N(js::fixed_num(big_r, 4)))]);
    if !(rho_min > 1e-6) {
        return Err(arc_fit());
    }
    let a1 = v::cross(vv, a0);
    let sa = v::add(v::add(c, v::mul(a0, big_r)), v::mul(vv, if a_is_v { 0.0 } else { -th }));
    let ca = v::sub(sa, v::mul(a0, big_r));
    let fc = flat_of(&panel, ca);
    let sec = jv::obj(vec![
        ("arc", true.into()),
        ("o", jv::pt3(c)),
        ("v", jv::pt3(vv)),
        ("a0", jv::pt3(a0)),
        ("R", jv::num(big_r)),
        ("sg", jv::num(sg)),
    ]);
    let fm = jv::obj(vec![
        ("arc", true.into()),
        ("fc", jv::pt2(fc)),
        ("fa0", jv::pt2(lin_of(&panel, a0))),
        ("fa1", jv::pt2(lin_of(&panel, a1))),
        ("R", jv::num(big_r)),
        ("sg", jv::num(sg)),
    ]);
    let flat_inner = big_r + sg * (al_ba + l);
    if !(flat_inner > 1e-6) {
        return Err(arc_fit());
    }
    let up = Some(a_is_v) == panel.get("aUp").and_then(Value::as_bool);
    let am = phi / 2.0;
    let jm = v::add(c, v::mul(v::add(v::mul(a0, js::cos(am)), v::mul(a1, js::sin(am))), big_r));
    let n_arc = js::min(720.0, js::max(res, (core::f64::consts::PI / js::acos(js::max(0.0, 1.0 - th / (10.0 * rho_max)))).ceil()));
    let common: Vec<(&str, Value)> = vec![
        ("sec", sec),
        ("r3", jv::num(r3)),
        ("theta", jv::num(theta)),
        ("aIsV", a_is_v.into()),
        ("ba", jv::num(al_ba)),
        ("s0", jv::num(0.0)),
        ("s1", jv::num(phi)),
        ("fm", fm),
        ("nseg", jv::num(nseg_f)),
        ("nArc", jv::num(n_arc)),
        ("up", up.into()),
        ("r", jv::num(r)),
    ];
    let mut bend_pc = jv::obj(vec![("k", "bend".into()), ("parent", panel.get("id").cloned().unwrap_or(Value::Null)), ("j", jv::pt3(jm))]);
    for (k, val) in &common {
        jv::set(&mut bend_pc, k, val.clone());
    }
    jv::set(&mut bend_pc, "deduction", al.get("deduction").cloned().unwrap_or(Value::Null));
    jv::set(&mut bend_pc, "from", al.get("from").cloned().unwrap_or(Value::Null));
    if let Some(ownv) = &own
        && let Some(k) = ownv.get("k")
    {
        jv::set(&mut bend_pc, "ownK", k.clone());
    }
    if let Some(n) = f.get("name") {
        jv::set(&mut bend_pc, "bendName", n.clone());
    }
    if let Some(id) = f.get("id") {
        jv::set(&mut bend_pc, "fid", id.clone());
    }
    let bend = ed.add(&bend_pc);
    if l > 1e-9 {
        let mut cleg = jv::obj(vec![("k", "cleg".into()), ("parent", bend.get("id").cloned().unwrap_or(Value::Null)), ("j", jv::pt3(jm))]);
        for (k, val) in &common {
            jv::set(&mut cleg, k, val.clone());
        }
        jv::set(&mut cleg, "length", jv::num(l));
        ed.add(&cleg);
    }
    let full = phi >= 2.0 * core::f64::consts::PI - 1e-9;
    let steps = js::max(2.0, (n_arc * phi / (2.0 * core::f64::consts::PI) - 1e-9).ceil());
    let round = |ctx: &mut Ctx, from: f64, to: f64| -> Result<H, String> {
        sweep(
            ctx,
            &poly,
            to - from,
            &|rho, h, i| {
                let al2 = if (from + i) == steps && full { 0.0 } else { phi * (from + i) / steps };
                v::add(v::add(c, v::mul(vv, h)), v::add(v::mul(a0, rho * js::cos(al2)), v::mul(a1, rho * js::sin(al2))))
            },
            true,
        )
    };
    let half = (steps / 2.0).floor();
    let solid: H = if full {
        let first = round(ctx, 0.0, half)?;
        let second = round(ctx, half, steps)?;
        ctx.t(first.add(&second))
    } else {
        round(ctx, 0.0, steps)?
    };
    let fid = jv::s(f, "id").to_string();
    let nm = |k: &str| format!("{fid}.side:{k}");
    let at = |rad: f64, psi: f64, w: f64| -> [f64; 2] {
        [big_r + sg * (rad * js::sin(psi) + w * js::cos(theta)), r3 - rad * js::cos(psi) + w * js::sin(theta)]
    };
    let swept = |name: &str, p: [f64; 2], q: [f64; 2]| -> Value {
        if (q[1] - p[1]).abs() <= 1e-9 {
            return kernel::surf_plane(name, vv, v::add(c, v::mul(vv, p[1])));
        }
        if (q[0] - p[0]).abs() <= 1e-9 {
            return kernel::surf_cylinder(name, c, vv, p[0]);
        }
        let slope = (q[0] - p[0]) / (q[1] - p[1]);
        let za = p[1] - p[0] / slope;
        kernel::surf_cone(name, v::add(c, v::mul(vv, za)), if slope > 0.0 { vv } else { v::mul(vv, -1.0) }, slope.abs())
    };
    let mut surfs: Vec<Value> = Vec::new();
    if l > 1e-9 {
        surfs.push(swept(&nm("leg"), at(r3, theta, 0.0), at(r3, theta, l)));
        surfs.push(swept(&nm("oleg"), at(r3 + th, theta, 0.0), at(r3 + th, theta, l)));
    }
    surfs.push(swept(&nm("tip"), at(r3, theta, l), at(r3 + th, theta, l)));
    surfs.push(swept(&nm("base"), [big_r - sg * eps, 0.0], [big_r - sg * eps, -th]));
    surfs.push(kernel::surf_torus(&nm("iarc"), v::add(c, v::mul(vv, r3)), vv, big_r, r3));
    surfs.push(kernel::surf_torus(&nm("oarc"), v::add(c, v::mul(vv, r3)), vv, big_r, r3 + th));
    if !full {
        surfs.push(kernel::surf_plane(&format!("{fid}.start"), a1, c));
        surfs.push(kernel::surf_plane(&format!("{fid}.end"), v::add(v::mul(a0, -js::sin(phi)), v::mul(a1, js::cos(phi))), c));
    }
    ed.note("curved");
    warnings.push(t("sheet.warn.curved", &[]));
    Ok(AttachArc { tool: Tool { m: solid, op: "add".into(), surfs: Some(Value::Array(surfs)) }, bend })
}

/// `relief(ctx, f, st, ed, s0, s1, r, i)`: a rectangular bend relief beside an offset end: through the sheet, `r + t`
/// deep into it. `ed` is `{ A, e, u, v }`.
pub fn relief(ctx: &mut Ctx, f: &Value, st: &Value, ed: &Value, s0: f64, s1: f64, r: f64, i: usize) -> Option<Tool> {
    if !(s1 - s0 > 1e-6) {
        return None;
    }
    let th = jv::n(st, "t");
    let deep = r + th;
    let over = 1e-3 * js::max(1.0, deep);
    let a = v3(ed.get("A"));
    let e = v3(ed.get("e"));
    let u = v3(ed.get("u"));
    let vv = v3(ed.get("v"));
    let z = v::cross(u, vv);
    let poly: [P2; 4] = [[-deep, -th * 1.5], [over, -th * 1.5], [over, th * 0.5], [-deep, th * 0.5]];
    let along = v::dot(z, e) > 0.0;
    let m = prism(ctx, &poly, u, vv, z, a, if along { s0 } else { -s1 }, if along { s1 } else { -s0 });
    let nm = format!("{}.relief:{}", jv::s(f, "id"), i);
    let surfs = vec![
        kernel::surf_plane(&nm, u, v::sub(a, v::mul(u, deep))),
        kernel::surf_plane(&nm, e, v::add(a, v::mul(e, s0))),
        kernel::surf_plane(&nm, e, v::add(a, v::mul(e, s1))),
    ];
    Some(Tool { m, op: "cut".into(), surfs: Some(Value::Array(surfs)) })
}

/// `offsetRun(f, len)`: a flange's offsets from the ends of the edge and the run left between them.
#[derive(Clone, Copy, Debug)]
pub struct OffsetRun {
    pub o0: f64,
    pub o1: f64,
    pub run: f64,
}
/// `offsetRun(f, len)`: the run of the edge left after `f.offsets`; an error when nothing is left.
pub fn offset_run(f: &Value, len: f64) -> Result<OffsetRun, String> {
    let offs = jv::arr(f.get("offsets"));
    let o0 = offs.first().map(num_js).unwrap_or(f64::NAN);
    let o1 = offs.get(1).map(num_js).unwrap_or(f64::NAN);
    let run = len - o0 - o1;
    if !(run > 1e-6) {
        return Err(t("sheet.err.offsets", &[("len", F::N(js::fixed_num(len, 4)))]));
    }
    Ok(OffsetRun { o0, o1, run })
}

/// `needBody(ctx)`: the body's named faces and edges, or the sheet's no-body error.
pub fn need_body(ctx: &Ctx) -> Result<kernel::BodyFaces, String> {
    if ctx.body.is_none() {
        return Err(t("sheet.err.no_body", &[]));
    }
    kernel::body_faces(ctx).ok_or_else(|| t("sheet.err.no_body", &[]))
}

// ---------------------------------------------------------------- picked edges (brep.js findEdge and describeName)

fn parse_lines(v: Option<&Value>) -> Option<[Option<String>; 2]> {
    let v = v.filter(|x| jv::truthy(Some(x)))?;
    let arr = jv::arr(Some(v));
    let one = |i: usize| -> Option<String> { arr.get(i).filter(|x| jv::truthy(Some(x))).map(|x| js::string_of(Some(x))) };
    Some([one(0), one(1)])
}

/// brep.js `findEdge(edges, ref)`: the edge with the same two face names (or one of its `alt` keys), scored by
/// lineage.js `edgeScore` and nearest the reference's point; `None` when gone.
pub fn find_edge(edges: &[meshfaces::EdgeRec], r: &Value) -> Option<usize> {
    let ref_faces: Vec<String> = jv::arr(r.get("faces")).iter().map(|x| js::str_of(Some(x))).collect();
    let mut sorted = ref_faces.clone();
    sorted.sort_by(|a, b| js::cmp16(a, b));
    let key = sorted.join("|");
    let ref_lines = parse_lines(r.get("lines"));
    let at = r.get("at").filter(|a| jv::truthy(Some(a))).map(|a| v3(Some(a)));
    let mut best: Option<usize> = None;
    let mut bd = f64::INFINITY;
    let mut bs = 0.0f64;
    for (i, e) in edges.iter().enumerate() {
        let e_key = e.faces.join("|");
        if e_key != key && !e.alt.as_ref().is_some_and(|a| a.iter().any(|k| *k == key)) {
            continue;
        }
        let s = crate::lineage::edge_score(&ref_faces, ref_lines.as_ref(), e.lines.as_ref());
        let d = match at {
            Some(a) => v::len(v::sub(e.at, a)),
            None => 0.0,
        };
        if s != 0.0 && (s > bs || (s == bs && d < bd)) {
            bs = s;
            bd = d;
            best = Some(i);
        }
    }
    best
}

/// brep.js `describeName(part, name)`: the feature a face name belongs to, as a noun phrase ("a face of Extrude1"), or
/// "a face of a deleted feature".
pub fn describe_name(part: &Value, name: Option<&Value>) -> String {
    let nm = match name {
        Some(v) if jv::truthy(Some(v)) => js::string_of(Some(v)),
        _ => String::new(),
    };
    let ids = crate::topo_refs::features_of(&nm);
    let g = match ids.first() {
        Some(fid) => jv::arr(part.get("features")).iter().find(|x| jv::is_str(x.get("id"), fid)),
        None => None,
    };
    match g {
        Some(g) => t("model.brep.face_of", &[("name", F::S(js::str_of(g.get("name"))))]),
        None => t("model.brep.face_of_deleted", &[]),
    }
}

/// `pickedEdge(ctx, B, ref)`: the edge of the body's named edges the reference picks (brep.js `findEdge`), or the
/// feature's words: no edge picked, or the edge is gone (between the faces of the features named).
pub fn picked_edge(part: &Value, edges: &[meshfaces::EdgeRec], r: Option<&Value>) -> Result<meshfaces::EdgeRec, String> {
    let Some(r) = r.filter(|x| jv::truthy(Some(x))) else {
        return Err(t("sheet.err.pick_edge", &[]));
    };
    let Some(i) = find_edge(edges, r) else {
        let fs = jv::arr(r.get("faces"));
        let a = describe_name(part, fs.first());
        let b = describe_name(part, fs.get(1));
        return Err(t("sheet.err.edge_gone", &[("a", F::S(a)), ("b", F::S(b))]));
    };
    edges.get(i).cloned().ok_or_else(|| t("sheet.err.pick_edge", &[]))
}

// ---------------------------------------------------------------- installers (slice 4/5)

/// `sheetsBefore(ctx, f)`: every sheet as it stands before `f` — the last state of each, without the ones an earlier
/// join took in — in the order their base features appear.
pub fn sheets_before(ctx: &Ctx, f: &Value) -> Vec<Value> {
    let list = jv::arr(ctx.part.get("features"));
    let at = list.iter().position(|x| jv::is_str(x.get("id"), jv::s(f, "id"))).unwrap_or(0);
    let mut found: Vec<(String, Value)> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    for j in (0..at).rev() {
        let Some(fj) = list.get(j) else { continue };
        let id = js::str_of(fj.get("id"));
        let Some(st) = ctx.sheetmetal.get(&id) else { continue };
        let ok = ctx.results.get(&id).and_then(|r| r.get("status")).is_some_and(|s| jv::is_str(Some(s), "ok"));
        if !ok {
            continue;
        }
        let base = jv::s(st, "baseId").to_string();
        if found.iter().any(|(b, _)| *b == base) || taken.contains(&base) {
            continue;
        }
        for b in jv::arr(st.get("absorbed")) {
            taken.push(js::string_of(Some(b)));
        }
        found.push((base, st.clone()));
    }
    // the order of the base features in the list
    found.sort_by_key(|(b, _)| list.iter().position(|x| jv::is_str(x.get("id"), b)).unwrap_or(usize::MAX));
    found.into_iter().map(|(_, st)| st).collect()
}

/// `turnOver(p, th)`: a sheet seen from its other face — face A and face B change places; the flat coordinates stay.
pub fn turn_over(p: &Value, th: f64) -> Value {
    let mut q = p.clone();
    if jv::is_str(p.get("k"), "panel") {
        let o = v3(p.get("o"));
        let nb = v3(p.get("nB"));
        jv::set(&mut q, "o", jv::pt3(v::add(o, v::mul(nb, th))));
        jv::set(&mut q, "nB", jv::pt3(v::mul(nb, -1.0)));
    } else {
        let a = jv::truthy(q.get("aIsV"));
        jv::set(&mut q, "aIsV", (!a).into());
    }
    q
}

/// `moveFlat(pieces, at, lin, aUp)`: the pieces of a sheet moved rigidly in the flat (turned or mirrored by `lin`,
/// then shifted by `at`). `lin` is linear (no shift).
pub fn move_flat(pieces: &[Value], at: [f64; 2], lin: &dyn Fn(f64, f64) -> (f64, f64), a_up: bool) -> Vec<Value> {
    let pt = |q: [f64; 2]| -> [f64; 2] {
        let r = lin(q[0], q[1]);
        [at[0] + r.0, at[1] + r.1]
    };
    let out: Vec<Value> = pieces
        .iter()
        .map(|p| {
            let mut q = p.clone();
            if jv::is_str(p.get("k"), "panel") {
                jv::set(&mut q, "aUp", a_up.into());
                let mut flat = p.get("flat").cloned().unwrap_or(Value::Null);
                let fo = pt(v2(flat.get("fo")));
                let fxy = lin(v2(flat.get("fx"))[0], v2(flat.get("fx"))[1]);
                let fyy = lin(v2(flat.get("fy"))[0], v2(flat.get("fy"))[1]);
                jv::set(&mut flat, "fo", jv::pt2(fo));
                jv::set(&mut flat, "fx", jv::pt2([fxy.0, fxy.1]));
                jv::set(&mut flat, "fy", jv::pt2([fyy.0, fyy.1]));
                jv::set(&mut q, "flat", flat);
            } else {
                let mut fm = p.get("fm").cloned().unwrap_or(Value::Null);
                if jv::truthy(fm.get("arc")) {
                    let fc = pt(v2(fm.get("fc")));
                    let a0 = v2(fm.get("fa0"));
                    let a1 = v2(fm.get("fa1"));
                    let l0 = lin(a0[0], a0[1]);
                    let l1 = lin(a1[0], a1[1]);
                    jv::set(&mut fm, "fc", jv::pt2(fc));
                    jv::set(&mut fm, "fa0", jv::pt2([l0.0, l0.1]));
                    jv::set(&mut fm, "fa1", jv::pt2([l1.0, l1.1]));
                } else {
                    let fo = pt(v2(fm.get("fo")));
                    let fs = v2(fm.get("fs"));
                    let fd = v2(fm.get("fd"));
                    let ls = lin(fs[0], fs[1]);
                    let ld = lin(fd[0], fd[1]);
                    jv::set(&mut fm, "fo", jv::pt2(fo));
                    jv::set(&mut fm, "fs", jv::pt2([ls.0, ls.1]));
                    jv::set(&mut fm, "fd", jv::pt2([ld.0, ld.1]));
                }
                jv::set(&mut q, "fm", fm);
            }
            q
        })
        .collect();
    out.into_iter()
        .map(|mut p| {
            if jv::is_str(p.get("k"), "panel") {
                return p;
            }
            let up = jv::truthy(p.get("aIsV")) == a_up;
            jv::set(&mut p, "up", up.into());
            p
        })
        .collect()
}

/// `openChain(sk)`: one open chain through the sketch's lines (construction and point entities left out), or `None`
/// (no lines, a closed loop, a branch, or anything but lines).
pub fn open_chain(sk: &Value) -> Option<Vec<P2>> {
    let lines: Vec<&Value> =
        jv::arr(sk.get("entities")).iter().filter(|x| !jv::truthy(x.get("construction")) && !jv::is_str(x.get("type"), "point")).collect();
    if lines.is_empty() || lines.iter().any(|x| !jv::is_str(x.get("type"), "line")) {
        return None;
    }
    let segs: Vec<[[f64; 2]; 2]> = lines.iter().map(|x| [sketch::pxy(sk, jv::s(x, "p1")), sketch::pxy(sk, jv::s(x, "p2"))]).collect();
    crate::sheetmetal::line_chain(&segs)
}

/// `stateFor(ctx, f)` as the kernel calls it: `sheetmetal` is `ctx.sheetmetal` (feature id → the sheet after that
/// feature) and `results` is `ctx.results` (`status` `ok`).
pub fn state_for_ctx(ctx: &Ctx, f: &Value) -> Result<Value, String> {
    let sheetmetal: HashMap<String, Value> = ctx.sheetmetal.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    let results: HashMap<String, Value> = ctx.results.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    state_for(ctx.part, &sheetmetal, &results, f)
}

fn loops_json(loops: &[Vec<P2>]) -> Value {
    Value::Array(loops.iter().map(|l| Value::Array(l.iter().map(|q| jv::pt2(*q)).collect())).collect())
}

/// `bodyFaces(ctx)` in the shape brep.js and sheet-mesh.js read it: `{ faces, edges }` as namedFaces gives them.
fn body_json(b: &kernel::BodyFaces) -> Value {
    jv::obj(vec![
        ("faces", Value::Array(b.named.faces.iter().map(meshfaces::FaceRec::to_json).collect())),
        ("edges", Value::Array(b.named.edges.iter().map(meshfaces::EdgeRec::to_json).collect())),
    ])
}

/// `FEATURES.sheetbase`: the plate of a closed sketch profile (the extrude's own solid and names), or the bent sheet
/// of an open chain through its lines (`bentProfile`), with the flat state stored under the feature.
pub fn sheet_base(f: &Value, ctx: &mut Ctx) -> kernel::FR<kernel::Out> {
    let (_, sk, frame) = kernel::sketch_of(ctx, jv::s(f, "sketch"))?;
    let res = ctx.resolution_or64();
    let pr = sketch::profile(&sk, res);
    let dir = if jv::truthy(f.get("reverse")) { -1.0 } else { 1.0 };
    let st = new_state(f, "plate", f);
    let mut ed = edit(&st, f);
    if let Ok(pr) = &pr
        && !pr.loops.is_empty()
    {
        // a plate: the extrude's own solid, names and sketch faces
        let mut f2 = f.clone();
        for (k, v) in [
            ("op", Value::from("add")),
            ("end", Value::from("blind")),
            ("two", Value::Bool(false)),
            ("taper", jv::num(0.0)),
            ("regions", Value::Null),
        ] {
            jv::set(&mut f2, k, v);
        }
        jv::set(&mut f2, "depth", f.get("t").cloned().unwrap_or(Value::Null));
        let out = kernel::feat_extrude(&f2, ctx)?;
        ed.add(&jv::obj(vec![
            ("k", "panel".into()),
            ("parent", Value::Null),
            ("o", jv::pt3(frame.o)),
            ("x", jv::pt3(frame.x)),
            ("y", jv::pt3(frame.y)),
            ("nB", jv::pt3(v::mul(frame.n, dir))),
            ("region", loops_json(&pr.loops)),
            ("flat", jv::obj(vec![("fo", jv::pt2([0.0, 0.0])), ("fx", jv::pt2([1.0, 0.0])), ("fy", jv::pt2([0.0, 1.0]))])),
            ("aUp", jv::truthy(f.get("reverse")).into()),
        ]));
        store_ctx(ctx, f, &ed, &[]);
        return Ok(out);
    }
    let pts = match open_chain(&sk) {
        Some(p) => p,
        None => {
            let msg = match &pr {
                Err(e) if !e.error.contains("open") => e.error.clone(),
                _ => t("sheet.err.profile", &[]),
            };
            return Err(msg);
        }
    };
    jv::set(&mut ed.st, "kind", Value::from("bent"));
    let th = jv::n(f, "t");
    let mut warnings: Vec<String> = Vec::new();
    // the thickness goes inside the first bend (reverse: outside), whichever end the chain is walked from
    let turn = if pts.len() > 2 {
        js::sign((pts[1][0] - pts[0][0]) * (pts[2][1] - pts[1][1]) - (pts[1][1] - pts[0][1]) * (pts[2][0] - pts[1][0]))
    } else {
        0.0
    };
    let side = dir * if turn == 0.0 || turn.is_nan() { 1.0 } else { turn };
    let r3 = js::max(jv::n(f, "r"), RMIN * th);
    let bp = crate::sheetmetal::bent_profile(&pts, th, r3, side)?;
    let d2: Vec<P2> = pts
        .windows(2)
        .map(|w| {
            let l = js::hypot2(w[1][0] - w[0][0], w[1][1] - w[0][1]);
            [(w[1][0] - w[0][0]) / l, (w[1][1] - w[0][1]) / l]
        })
        .collect();
    let to3 = |p: P2| v::to_world(&frame, p[0], p[1]);
    let vec3 = |d: P2| v::add(v::mul(frame.x, d[0]), v::mul(frame.y, d[1]));
    let depth = jv::n(f, "depth");
    let bends = jv::arr(bp.get("bends"));
    let straights = jv::arr(bp.get("straights"));
    let setback = |b: Option<&Value>, r: f64| -> f64 {
        match b {
            Some(b) => {
                let tb = jv::n(b, "theta");
                let rr = if side * js::sign(tb) > 0.0 { r + th } else { r };
                rr * js::tan(tb.abs() / 2.0)
            }
            None => 0.0,
        }
    };
    let parent_id = |p: &Option<Value>| -> Value { p.as_ref().and_then(|x| x.get("id")).cloned().unwrap_or(Value::Null) };
    let mut x = 0.0f64;
    let mut parent: Option<Value> = None;
    for (j, s3v) in straights.iter().enumerate() {
        let s3 = num_js(s3v);
        let len = js::hypot2(pts[j + 1][0] - pts[j][0], pts[j + 1][1] - pts[j][1]);
        let s_t = len - setback(if j > 0 { bends.get(j - 1) } else { None }, jv::n(f, "r")) - setback(bends.get(j), jv::n(f, "r"));
        let from = if j > 0 { setback(bends.get(j - 1), r3) } else { 0.0 };
        let o = to3([pts[j][0] + d2[j][0] * from, pts[j][1] + d2[j][1] * from]);
        let nb = vec3([-d2[j][1] * side, d2[j][0] * side]);
        if s3 > 1e-9 {
            parent = Some(ed.add(&jv::obj(vec![
                ("k", "panel".into()),
                ("parent", parent_id(&parent)),
                ("j", jv::pt3(v::add(o, v::mul(frame.n, depth / 2.0)))),
                ("o", jv::pt3(o)),
                ("x", jv::pt3(vec3(d2[j]))),
                ("y", jv::pt3(frame.n)),
                ("nB", jv::pt3(nb)),
                ("region", loops_json(&rect(0.0, s3, 0.0, depth))),
                ("flat", jv::obj(vec![("fo", jv::pt2([x, 0.0])), ("fx", jv::pt2([s_t / s3, 0.0])), ("fy", jv::pt2([0.0, 1.0]))])),
                ("aUp", true.into()),
            ])));
        }
        x += s_t;
        let Some(b) = bends.get(j) else { continue };
        let theta = jv::n(b, "theta").abs();
        let al = allowance(&ed.st, theta, jv::n(f, "r"), &mut warnings, None);
        let start = v::add(o, v::mul(vec3(d2[j]), s3));
        let c = to3(v2(b.get("c")));
        let vdir = v::norm(v::sub(c, start));
        let a_is_v = side * js::sign(jv::n(b, "theta")) <= 0.0;
        let on_v = v::sub(c, v::mul(vdir, r3));
        let ba = jv::n(&al, "ba");
        let mut pairs: Vec<(&str, Value)> = vec![
            ("k", "bend".into()),
            ("parent", parent_id(&parent)),
            ("j", jv::pt3(v::add(start, v::mul(frame.n, depth / 2.0)))),
            ("sec", jv::obj(vec![("o", jv::pt3(on_v)), ("e", jv::pt3(frame.n)), ("u", jv::pt3(vec3(d2[j]))), ("v", jv::pt3(vdir))])),
            ("r3", jv::num(r3)),
        ];
        if let Some(rv) = f.get("r") {
            pairs.push(("r", rv.clone()));
        }
        pairs.extend([
            ("theta", jv::num(theta)),
            ("aIsV", a_is_v.into()),
            ("ba", jv::num(ba)),
            ("deduction", al.get("deduction").cloned().unwrap_or(Value::Null)),
            ("from", al.get("from").cloned().unwrap_or(Value::Null)),
            ("s0", jv::num(0.0)),
            ("s1", jv::num(depth)),
            ("fm", jv::obj(vec![("fo", jv::pt2([x, 0.0])), ("fs", jv::pt2([0.0, 1.0])), ("fd", jv::pt2([1.0, 0.0]))])),
            ("nseg", jv::num(seg_count(theta, res))),
            ("up", a_is_v.into()),
            ("bendName", Value::String(format!("{} {}", js::string_of(f.get("name")), j + 1))),
        ]);
        if let Some(idv) = f.get("id") {
            pairs.push(("fid", idv.clone()));
        }
        let pc = jv::obj(pairs);
        parent = Some(ed.add(&pc));
        x += ba;
    }
    jv::set(&mut ed.st, "length", jv::num(x));
    // the solid: the profile with its arcs faceted, extruded along the sketch's normal
    let mut lp: Vec<P2> = Vec::new();
    let mut surfs: Vec<Value> = Vec::new();
    let fid = js::str_of(f.get("id"));
    for sg in jv::arr(bp.get("loop").and_then(|l| l.get("segs"))) {
        let nm = format!("{fid}.side:{}", js::str_of(sg.get("id")));
        if jv::is_str(sg.get("type"), "line") {
            lp.push(v2(sg.get("a")));
            let a = to3(v2(sg.get("a")));
            let b = to3(v2(sg.get("b")));
            if v::len(v::sub(b, a)) > 1e-9 {
                surfs.push(kernel::surf_span(kernel::surf_plane(&nm, v::cross(v::sub(b, a), frame.n), a), a, b));
            }
        } else {
            let c = v2(sg.get("c"));
            let r = jv::n(sg, "r");
            let ang = |p: P2| js::atan2(p[1] - c[1], p[0] - c[0]);
            let wrap = |x: f64| ((x % (2.0 * core::f64::consts::PI)) + 2.0 * core::f64::consts::PI) % (2.0 * core::f64::consts::PI);
            let a0 = ang(v2(sg.get("a")));
            let full = wrap(ang(v2(sg.get("b"))) - a0);
            let left = wrap(ang(v2(sg.get("mid"))) - a0) < full;
            let sw = if left { full } else { full - 2.0 * core::f64::consts::PI };
            let n = seg_count(sw, res);
            let ni = if n.is_finite() && n > 0.0 { n as usize } else { 0 };
            for i in 0..ni {
                let xx = a0 + sw * i as f64 / n;
                lp.push(if i > 0 { [c[0] + r * js::cos(xx), c[1] + r * js::sin(xx)] } else { v2(sg.get("a")) });
            }
            surfs.push(kernel::surf_cylinder(&nm, to3(c), frame.n, r));
        }
    }
    let cs = CrossSection::new(&[ccw(&lp)], FillRule::Positive);
    let e = ctx.t(kernel::cs_extrude(&cs, depth, 0, 0.0, [1.0, 1.0]));
    let tool = ctx.t(kernel::xf(&e, &v::frame_matrix(&frame)));
    let far = v::add(frame.o, v::mul(frame.n, depth));
    surfs.push(kernel::surf_plane(&format!("{fid}.start"), frame.n, frame.o));
    surfs.push(kernel::surf_plane(&format!("{fid}.end"), frame.n, far));
    ctx.candidates.set(
        &fid,
        vec![
            kernel::Cand { face: "start".into(), entity: None, frame: v::frame_for(v::mul(frame.n, -1.0), frame.o) },
            kernel::Cand { face: "end".into(), entity: None, frame: v::frame_for(frame.n, far) },
        ],
    );
    let warning = store_ctx(ctx, f, &ed, &warnings);
    Ok(kernel::Out {
        tools: Some(vec![Tool { m: tool, op: "add".into(), surfs: Some(Value::Array(surfs)) }]),
        warning,
        ..kernel::Out::default()
    })
}

// ---------------------------------------------------------------- the edge flange (straight, curved, profiled, segmented)

/// `upPoint(ctx, ref)`: the picked point in part coordinates; a point that cannot be found fails with words.
fn up_point(ctx: &Ctx, r: &Value) -> Result<V3, String> {
    let kind = jv::s(r, "kind");
    let src: Option<String> = if kind == "sketch" {
        Some(js::str_of(r.get("sketch")))
    } else if kind == "ref" {
        Some(js::str_of(r.get("feature")))
    } else {
        None
    };
    if let Some(src) = &src {
        let g = jv::arr(ctx.part.get("features")).iter().find(|x| jv::is_str(x.get("id"), src));
        let Some(g) = g else {
            return Err(t(if kind == "sketch" { "sheet.upto.why.sketch_gone" } else { "sheet.upto.why.feature_gone" }, &[]));
        };
        let ok = ctx.results.get(src).and_then(|x| x.get("status")).is_some_and(|s| jv::is_str(Some(s), "ok"));
        if !ok {
            return Err(t("sheet.upto.why.not_built", &[("name", F::S(js::str_of(g.get("name"))))]));
        }
        if kind == "sketch"
            && !jv::is_str(r.get("entity"), "O")
            && sketch::point_xy(g.get("sketch").unwrap_or(&Value::Null), jv::s(r, "entity")).is_none()
        {
            return Err(t("sheet.upto.why.point_gone", &[("name", F::S(js::str_of(g.get("name"))))]));
        }
    }
    kernel::resolve_point(r, ctx)
}

/// `legLength(ctx, f, from)`: the leg length of `f`: typed, or worked out from its point. `from(point, ctx)` → the leg's
/// start, its direction and the point, all in part coordinates.
fn leg_length<Fm>(ctx: &Ctx, f: &Value, from: Fm) -> crate::sheetmetal::UpTo
where
    Fm: FnOnce(&Ctx, V3) -> ([f64; 3], [f64; 3], [f64; 3]),
{
    crate::sheetmetal::up_to_length(f, || {
        let p = up_point(ctx, f.get("upTo").unwrap_or(&Value::Null))?;
        let (start, dir, point) = from(ctx, p);
        let off = if jv::truthy(f.get("upOffset")) { jv::n(f, "upOffset") } else { 0.0 };
        Ok(crate::sheetmetal::flange_length_to(start, dir, point, off))
    })
}

/// Where the leg starts (on the inner face at the end of the bend) and runs, in `(u, v)` of the bend's section.
struct LegAt {
    start: [f64; 2],
    dir: [f64; 2],
}

fn leg_at(r3: f64, theta: f64) -> LegAt {
    LegAt { start: [r3 * js::sin(theta), r3 - r3 * js::cos(theta)], dir: [js::cos(theta), js::sin(theta)] }
}

/// `st.flanges[f.id] = [bend ids]`: the walls of an edge flange, for the corner closure.
fn set_flange(ed: &mut Edit, id: &str, bends: Vec<String>) {
    let arr = Value::Array(bends.into_iter().map(Value::String).collect());
    if let Some(fl) = ed.st.get_mut("flanges") {
        jv::set(fl, id, arr);
    }
}

/// The tool list of a flange: the reliefs first (cuts), then what adds metal; `None` entries (a relief too narrow to
/// cut) are dropped as the JS filters them.
fn push_tool(tools: &mut Vec<Tool>, t: Option<Tool>) {
    if let Some(t) = t {
        tools.push(t);
    }
}

/// `profiled(ctx, f, st, ed, theta, warnings)`: an edge flange whose leg is a sketch's outline and holes
/// (`sheet-profile.js`). The outline's side on `Y = 0` is the bend's run; the offsets, the length and Up to are not used.
fn profiled(ctx: &mut Ctx, f: &Value, ed: &mut Edit, edg: &Value, theta: f64, mut warnings: Vec<String>) -> Result<kernel::Out, String> {
    if jv::truthy(f.get("segments")) {
        return Err(t("sheet.prof.err.segments", &[]));
    }
    let (_, sk, _) = kernel::sketch_of(ctx, jv::s(f, "profile"))?;
    let mut e = v3(edg.get("e"));
    let mut a_pt = v3(edg.get("A"));
    if v::dot(v::cross(v3(edg.get("u")), v3(edg.get("v"))), e) < 0.0 {
        e = v::mul(e, -1.0);
        a_pt = v3(edg.get("B"));
    }
    let ed_len = jv::n(edg, "len");
    let mut outline = crate::sheet_profile::flange_outline(&sk, ctx.resolution_or64(), ed_len)?;
    jv::set(&mut outline, "sk", sk);
    let x0 = jv::n(&outline, "x0");
    let x1 = jv::n(&outline, "x1");
    let eps = 1e-6 * js::max(1.0, ed_len);
    let o0 = if x0 > eps { x0 } else { 0.0 };
    let o1 = if ed_len - x1 > eps { ed_len - x1 } else { 0.0 };
    let mut edge = edg.clone();
    jv::set(&mut edge, "A", jv::pt3(a_pt));
    jv::set(&mut edge, "e", jv::pt3(e));
    let mut tools: Vec<Tool> = Vec::new();
    let r = jv::n(&ed.st, "r");
    if jv::is_str(f.get("relief"), "rect") {
        let w = jv::n(f, "reliefWidth");
        if o0 != 0.0 {
            push_tool(&mut tools, relief(ctx, f, &ed.st, &edge, js::max(0.0, o0 - w), o0, r, 0));
        }
        if o1 != 0.0 {
            push_tool(&mut tools, relief(ctx, f, &ed.st, &edge, ed_len - o1, js::min(ed_len, ed_len - o1 + w), r, 1));
        }
    }
    let s0 = v::add(a_pt, v::mul(e, x0));
    let mut run_edge = edge.clone();
    jv::set(&mut run_edge, "S0", jv::pt3(s0));
    jv::set(&mut run_edge, "run", jv::num(x1 - x0));
    let opts = AttachOpts { theta, r, l: 0.0, miter: None, tag: "", name: None, outline: Some(&outline) };
    let a = attach(ctx, f, ed, &run_edge, &opts, &mut warnings)?;
    let bend_id = js::str_of(a.bend.get("id"));
    set_flange(ed, jv::s(f, "id"), vec![bend_id.clone()]);
    ed.amend(&bend_id, "slitEnds", Value::Array(vec![(o0 != 0.0).into(), (o1 != 0.0).into()]));
    tools.push(a.tool);
    if let Some(lt) = a.leg_tool {
        tools.push(lt);
    }
    let info = jv::obj(vec![("edgeLen", jv::num(ed_len)), ("run", jv::num(x1 - x0)), ("lengthUsed", jv::num(jv::n(&outline, "height")))]);
    let warning = store_ctx(ctx, f, ed, &warnings);
    Ok(kernel::Out { tools: Some(tools), warning, info: Some(info), ..kernel::Out::default() })
}

/// `segmented(ctx, f, st, ed, warnings)`: an edge flange in segments, each with its own place, width, length and angle,
/// reliefs between them.
fn segmented(ctx: &mut Ctx, f: &Value, ed: &mut Edit, edg: &Value, mut warnings: Vec<String>) -> Result<kernel::Out, String> {
    let ed_len = jv::n(edg, "len");
    let segs = jv::arr(f.get("segments"));
    let th = jv::n(&ed.st, "t");
    let order = crate::sheetmetal::segment_plan(segs, ed_len, min_gap(th))?;
    let first_angle = segs.first().map_or(f64::NAN, |s| jv::n(s, "angle"));
    if jv::is_str(f.get("unfold"), "allowance") && segs.iter().any(|s| (jv::n(s, "angle") - first_angle).abs() > 1e-9) {
        // one length cannot fit two angles
        return Err(t("sheet.ownbend.err.angles", &[]));
    }
    let mut tools: Vec<Tool> = Vec::new();
    let eps = 1e-6 * js::max(1.0, ed_len);
    let r = jv::n(&ed.st, "r");
    if jv::is_str(f.get("relief"), "rect") {
        let rels = crate::sheetmetal::segment_reliefs(segs, &order, ed_len, jv::n(f, "reliefWidth"));
        for (i, rel) in rels.iter().enumerate() {
            push_tool(&mut tools, relief(ctx, f, &ed.st, edg, rel[0], rel[1], r, i));
        }
    }
    let mut bends: Vec<String> = Vec::new();
    for &i in &order {
        let s = &segs[i];
        let start = jv::n(s, "start");
        let run = js::min(jv::n(s, "width"), ed_len - start);
        let mut edge = edg.clone();
        let s0 = v::add(v3(edg.get("A")), v::mul(v3(edg.get("e")), start));
        jv::set(&mut edge, "S0", jv::pt3(s0));
        jv::set(&mut edge, "run", jv::num(run));
        let tag = if i != 0 { (i + 1).to_string() } else { String::new() };
        let name = if order.len() > 1 { Some(format!("{} {}", js::string_of(f.get("name")), i + 1)) } else { None };
        let opts = AttachOpts { theta: jv::n(s, "angle") * DEG, r, l: jv::n(s, "length"), miter: None, tag: &tag, name, outline: None };
        let a = attach(ctx, f, ed, &edge, &opts, &mut warnings)?;
        let bend_id = js::str_of(a.bend.get("id"));
        ed.amend(&bend_id, "slitEnds", Value::Array(vec![(start > eps).into(), (ed_len - (start + run) > eps).into()]));
        bends.push(bend_id);
        tools.push(a.tool);
    }
    set_flange(ed, jv::s(f, "id"), bends);
    let info = jv::obj(vec![("edgeLen", jv::num(ed_len))]);
    let warning = store_ctx(ctx, f, ed, &warnings);
    Ok(kernel::Out { tools: Some(tools), warning, info: Some(info), ..kernel::Out::default() })
}

/// `FEATURES.sheetflange`: an edge flange on a straight or curved edge: one bend and its leg (offsets and their
/// rectangular reliefs, Up to), or a profiled leg (a sketch's outline and holes), or segments (each its own angle,
/// length and place).
pub fn sheet_flange(f: &Value, ctx: &mut Ctx) -> kernel::FR<kernel::Out> {
    let st = state_for_ctx(ctx, f)?;
    let mut ed = edit(&st, f);
    let b = need_body(ctx)?;
    let er = picked_edge(ctx.part, &b.named.edges, f.get("edge"))?;
    let bj = body_json(&b);
    let mut warnings: Vec<String> = Vec::new();
    let theta = jv::n(f, "angle") * DEG;
    if er.ty == "circle" {
        if jv::truthy(f.get("profile")) {
            return Err(t("sheet.prof.err.curved", &[]));
        }
        if jv::truthy(f.get("segments")) {
            return Err(t("sheet.seg.err.curved", &[]));
        }
        let offs = jv::arr(f.get("offsets"));
        if num_js(offs.first().unwrap_or(&Value::Null)) > 1e-9 || num_js(offs.get(1).unwrap_or(&Value::Null)) > 1e-9 {
            return Err(t("sheet.err.arc_offsets", &[]));
        }
        let flip = jv::truthy(f.get("flip"));
        let edge = arc_edge(&ed.st, &er.to_json(), flip)?;
        let th = jv::n(&ed.st, "t");
        let sr = jv::n(&ed.st, "r");
        let at = leg_at(js::max(sr, RMIN * th), theta);
        // the section through the point: (out from the edge's circle, up from face v)
        let up = leg_length(ctx, f, |_, p| {
            let d = v::sub(p, v3(edge.get("c")));
            let vv = v3(edge.get("v"));
            let h = v::dot(d, vv);
            let rho = v::len(v::sub(d, v::mul(vv, h)));
            let sg = jv::n(&edge, "sg");
            let big_r = jv::n(&edge, "R");
            ([at.start[0], at.start[1], 0.0], [at.dir[0], at.dir[1], 0.0], [sg * (rho - big_r), h, 0.0])
        });
        if let Some(note) = &up.note {
            warnings.push(note.clone());
        }
        let a = attach_arc(ctx, f, &mut ed, &edge, theta, sr, up.l, &mut warnings)?;
        let warning = store_ctx(ctx, f, &ed, &warnings);
        return Ok(kernel::Out { tools: Some(vec![a.tool]), warning, info: up.info, ..kernel::Out::default() });
    }
    if er.ty != "line" {
        return Err(t("sheet.err.straight_or_arc", &[]));
    }
    let flip = jv::truthy(f.get("flip"));
    let edg = straight_edge(&ed.st, &bj, &er.to_json(), flip)?;
    if jv::truthy(f.get("profile")) {
        return profiled(ctx, f, &mut ed, &edg, theta, warnings);
    }
    if jv::truthy(f.get("segments")) {
        return segmented(ctx, f, &mut ed, &edg, warnings);
    }
    let ed_len = jv::n(&edg, "len");
    let OffsetRun { o0, o1, run } = offset_run(f, ed_len)?;
    let sr = jv::n(&ed.st, "r");
    let mut tools: Vec<Tool> = Vec::new();
    if jv::is_str(f.get("relief"), "rect") {
        // 'slit' and 'none' cut nothing: a slit has no width (the flat draws it, sheet-unfold.js)
        let w = jv::n(f, "reliefWidth");
        if o0 > 1e-9 {
            push_tool(&mut tools, relief(ctx, f, &ed.st, &edg, js::max(0.0, o0 - w), o0, sr, 0));
        }
        if o1 > 1e-9 {
            push_tool(&mut tools, relief(ctx, f, &ed.st, &edg, ed_len - o1, js::min(ed_len, ed_len - o1 + w), sr, 1));
        }
    }
    let s0 = v::add(v3(edg.get("A")), v::mul(v3(edg.get("e")), o0));
    let at = leg_at(js::max(sr, RMIN * jv::n(&ed.st, "t")), theta);
    let up = leg_length(ctx, f, |_, p| {
        let uu = v3(edg.get("u"));
        let vv = v3(edg.get("v"));
        let w = |a: f64, b: f64| v::add(v::mul(uu, a), v::mul(vv, b));
        (v::add(s0, w(at.start[0], at.start[1])), w(at.dir[0], at.dir[1]), p)
    });
    if let Some(note) = &up.note {
        warnings.push(note.clone());
    }
    let mut edge = edg.clone();
    jv::set(&mut edge, "S0", jv::pt3(s0));
    jv::set(&mut edge, "run", jv::num(run));
    let opts = AttachOpts { theta, r: sr, l: up.l, miter: None, tag: "", name: None, outline: None };
    let a = attach(ctx, f, &mut ed, &edge, &opts, &mut warnings)?;
    let bend_id = js::str_of(a.bend.get("id"));
    set_flange(&mut ed, jv::s(f, "id"), vec![bend_id.clone()]);
    ed.amend(&bend_id, "slitEnds", Value::Array(vec![(o0 > 1e-9).into(), (o1 > 1e-9).into()]));
    tools.push(a.tool);
    let mut info = match &up.info {
        Some(Value::Object(m)) => m.clone(),
        _ => serde_json::Map::new(),
    };
    info.insert("edgeLen".into(), jv::num(ed_len));
    let warning = store_ctx(ctx, f, &ed, &warnings);
    Ok(kernel::Out { tools: Some(tools), warning, info: Some(Value::Object(info)), ..kernel::Out::default() })
}

/// `FEATURES.sheethem`: a hem on a straight edge: closed under the sheet, open (a gap), teardrop (a radius and
/// angle) or rolled (a full turn, no leg).
pub fn sheet_hem(f: &Value, ctx: &mut Ctx) -> kernel::FR<kernel::Out> {
    let st = state_for_ctx(ctx, f)?;
    let mut ed = edit(&st, f);
    let b = need_body(ctx)?;
    let er = picked_edge(ctx.part, &b.named.edges, f.get("edge"))?;
    if er.ty != "line" {
        return Err(t("sheet.err.straight", &[]));
    }
    let bj = body_json(&b);
    let edg = straight_edge(&ed.st, &bj, &er.to_json(), jv::truthy(f.get("flip")))?;
    let OffsetRun { o0, run, .. } = offset_run(f, jv::n(&edg, "len"))?;
    let mut theta = core::f64::consts::PI;
    let mut r = 0.0f64;
    let mut l = jv::n(f, "length");
    let hem = jv::s(f, "hem");
    if hem == "open" {
        let gap = jv::n(f, "gap");
        if !(gap > 1e-9) {
            return Err(t("sheet.hem.err.gap", &[]));
        }
        r = gap / 2.0;
    }
    if hem == "teardrop" || hem == "rolled" {
        let rr = jv::n(f, "r");
        if !(rr > 1e-9) {
            return Err(t("sheet.hem.err.radius", &[]));
        }
        r = rr;
        theta = jv::n(f, "angle") * DEG;
    }
    if hem == "rolled" {
        l = 0.0;
    }
    if hem == "teardrop" && js::sin(theta) < 0.0 {
        // the return runs back down towards the sheet: it must stop before it reaches it
        let th = jv::n(&ed.st, "t");
        let max = (js::max(r, RMIN * th) * (1.0 - js::cos(theta)) - RMIN * th) / -js::sin(theta);
        if l > max + 1e-9 {
            return Err(t("sheet.hem.err.too_long", &[("max", F::N(js::fixed_num(js::max(0.0, max), 3)))]));
        }
    }
    let mut warnings: Vec<String> = Vec::new();
    let a0 = v3(edg.get("A"));
    let ae = v3(edg.get("e"));
    let mut edge = edg.clone();
    jv::set(&mut edge, "S0", jv::pt3(v::add(a0, v::mul(ae, o0))));
    jv::set(&mut edge, "run", jv::num(run));
    let opts = AttachOpts::new(theta, r, l);
    let a = attach(ctx, f, &mut ed, &edge, &opts, &mut warnings)?;
    let warning = store_ctx(ctx, f, &ed, &warnings);
    Ok(kernel::Out { tools: Some(vec![a.tool]), warning, ..kernel::Out::default() })
}

/// `FEATURES.sheetcontour`: a contour flange: the folded chain of a sketch walked along a straight edge, one bend
/// per chain line.
pub fn sheet_contour(f: &Value, ctx: &mut Ctx) -> kernel::FR<kernel::Out> {
    let st = state_for_ctx(ctx, f)?;
    let mut ed = edit(&st, f);
    let (_, sk, _frame) = kernel::sketch_of(ctx, jv::s(f, "sketch"))?;
    let mut pts = open_chain(&sk).ok_or_else(|| t("sheet.contour.err.chain", &[]))?;
    let first = pts[0];
    let last = pts[pts.len() - 1];
    if js::hypot2(last[0], last[1]) < js::hypot2(first[0], first[1]) {
        // it starts at the end nearer the sketch origin
        pts.reverse();
    }
    let b = need_body(ctx)?;
    let er = picked_edge(ctx.part, &b.named.edges, f.get("edge"))?;
    if er.ty != "line" {
        return Err(t("sheet.err.straight", &[]));
    }
    let bj = body_json(&b);
    let edg = straight_edge(&ed.st, &bj, &er.to_json(), jv::truthy(f.get("flip")))?;
    let len = jv::n(&edg, "len");
    let OffsetRun { o0, run, .. } = offset_run(f, len)?;
    struct Line {
        len: f64,
        a: f64,
    }
    let lines: Vec<Line> = (1..pts.len())
        .map(|i| {
            let dx = pts[i][0] - pts[i - 1][0];
            let dy = pts[i][1] - pts[i - 1][1];
            Line { len: js::hypot2(dx, dy), a: js::atan2(dy, dx) }
        })
        .collect();
    let norm = |mut x: f64| -> f64 {
        while x > core::f64::consts::PI {
            x -= 2.0 * core::f64::consts::PI;
        }
        while x <= -core::f64::consts::PI {
            x += 2.0 * core::f64::consts::PI;
        }
        x
    };
    let turns: Vec<f64> = lines.iter().enumerate().map(|(i, l)| norm(if i > 0 { l.a - lines[i - 1].a } else { l.a })).collect();
    for (i, x) in turns.iter().enumerate() {
        if x.abs() < 1e-6 || (x.abs() - core::f64::consts::PI).abs() < 1e-6 {
            return Err(t(if i > 0 { "sheet.contour.err.straight_on" } else { "sheet.contour.err.first" }, &[]));
        }
    }
    let mut warnings: Vec<String> = Vec::new();
    let mut tools: Vec<Tool> = Vec::new();
    let a0 = v3(edg.get("A"));
    let ae = v3(edg.get("e"));
    // the drawn face starts as face v of the picked edge and stays the same side of the metal; `n` is its outward normal
    let mut path = v::add(a0, v::mul(ae, o0));
    let mut nrm = v3(edg.get("v"));
    let mut u = v3(edg.get("u"));
    let mut panel = edg.get("panel").cloned().unwrap_or(Value::Null);
    let r_path = |x: f64, r: f64, th: f64| if x > 0.0 { r } else { r + th };
    for (i, l) in lines.iter().enumerate() {
        let th = jv::n(&ed.st, "t");
        let r = jv::n(&ed.st, "r");
        let next = turns.get(i + 1).copied();
        let own = if i > 0 { r_path(turns[i], r, th) * js::tan(turns[i].abs() / 2.0) } else { 0.0 };
        let end = match next {
            Some(x) => r_path(x, r, th) * js::tan(x.abs() / 2.0),
            None => 0.0,
        };
        let l_len = l.len - own - end;
        if l_len < -1e-9 {
            return Err(t(
                "sheet.err.short_leg",
                &[("n", F::from(i + 1)), ("len", F::N(js::fixed_num(l.len, 4))), ("need", F::N(js::fixed_num(own + end, 4)))],
            ));
        }
        let toward = turns[i] > 0.0;
        let vv = if toward { nrm } else { v::mul(nrm, -1.0) };
        let s0 = if toward { path } else { v::sub(path, v::mul(nrm, th)) };
        let edge = jv::obj(vec![
            ("panel", panel.clone()),
            ("S0", jv::pt3(s0)),
            ("e", jv::pt3(ae)),
            ("u", jv::pt3(u)),
            ("v", jv::pt3(vv)),
            ("run", jv::num(run)),
        ]);
        let tag = if i > 0 { (i + 1).to_string() } else { String::new() };
        let name = if lines.len() > 1 { Some(format!("{} {}", js::string_of(f.get("name")), i + 1)) } else { None };
        let opts = AttachOpts { theta: turns[i].abs(), r, l: js::max(0.0, l_len), miter: None, tag: &tag, name, outline: None };
        let a = attach(ctx, f, &mut ed, &edge, &opts, &mut warnings)?;
        tools.push(a.tool);
        panel = a.tip.get("panel").cloned().unwrap_or(Value::Null);
        u = v3(a.tip.get("u"));
        let tip_v = v3(a.tip.get("v"));
        nrm = if toward { tip_v } else { v::mul(tip_v, -1.0) };
        let tip_s0 = v3(a.tip.get("S0"));
        path = if toward { tip_s0 } else { v::sub(tip_s0, v::mul(tip_v, th)) };
    }
    let warning = store_ctx(ctx, f, &ed, &warnings);
    Ok(kernel::Out { tools: Some(tools), warning, ..kernel::Out::default() })
}

/// `FEATURES.sheetmiter`: a miter flange: one bend per picked edge of the same face, the ends mitred where two
/// picked edges meet.
pub fn sheet_miter(f: &Value, ctx: &mut Ctx) -> kernel::FR<kernel::Out> {
    let st = state_for_ctx(ctx, f)?;
    let mut ed = edit(&st, f);
    let refs = jv::arr(f.get("edges"));
    if refs.is_empty() {
        return Err(t("sheet.miter.err.pick", &[]));
    }
    let b = need_body(ctx)?;
    let bj = body_json(&b);
    let flip = jv::truthy(f.get("flip"));
    let mut edges: Vec<Value> = Vec::with_capacity(refs.len());
    for r in refs {
        let er = picked_edge(ctx.part, &b.named.edges, Some(r))?;
        if er.ty != "line" {
            return Err(t("sheet.err.straight", &[]));
        }
        edges.push(straight_edge(&ed.st, &bj, &er.to_json(), flip)?);
    }
    let first = edges[0].clone();
    let first_panel_id = first.get("panel").and_then(|p| p.get("id")).cloned().unwrap_or(Value::Null);
    let first_v = v3(first.get("v"));
    let tol = 1e-3 * js::max(1.0, size_of(&ed.st) / 100.0);
    for x in &edges {
        let pid = x.get("panel").and_then(|p| p.get("id")).cloned().unwrap_or(Value::Null);
        if !jv::strict_eq(Some(&pid), Some(&first_panel_id)) || v::dot(v3(x.get("v")), first_v) < 0.9999 {
            return Err(t("sheet.miter.err.one_face", &[]));
        }
    }
    let theta = jv::n(f, "angle") * DEG;
    let ends: Vec<[V3; 2]> = edges.iter().map(|x| [v3(x.get("A")), v3(x.get("B"))]).collect();
    let mut warnings: Vec<String> = Vec::new();
    let mut tools: Vec<Tool> = Vec::new();
    for (i, edg) in edges.iter().enumerate() {
        let mut miter: Miter = [None, None];
        for end in 0..2 {
            let p = ends[i][end];
            let mut others: Vec<(usize, usize)> = Vec::new();
            for (j, o) in ends.iter().enumerate() {
                if j == i {
                    continue;
                }
                for k in 0..2 {
                    if v::len(v::sub(o[k], p)) <= tol {
                        others.push((j, k));
                    }
                }
            }
            if others.len() > 1 {
                return Err(t("sheet.miter.err.branch", &[]));
            }
            let Some(&(j, k)) = others.first() else { continue };
            let di = v::norm(v::sub(ends[i][1 - end], p));
            let dj = v::norm(v::sub(ends[j][1 - k], p));
            let turn = core::f64::consts::PI - js::acos(js::max(-1.0, js::min(1.0, v::dot(di, dj))));
            if turn > 150.0 * DEG {
                return Err(t("sheet.miter.err.sharp", &[]));
            }
            if turn < 1e-6 {
                continue;
            }
            // convex (the outline turns away from the side the flanges stand on) or an inside corner, where the
            // flanges shorten
            let sense = if v::dot(dj, v3(edg.get("u"))) < 0.0 { 1.0 } else { -1.0 };
            miter[end] = Some(MiterEnd { tan: sense * js::tan(turn / 2.0), off: jv::n(f, "gap") / (2.0 * js::cos(turn / 2.0)) });
        }
        // an edge's A end is the start of the run when e points from A to B
        let a_pt = v3(edg.get("A"));
        let b_pt = v3(edg.get("B"));
        let along = v::dot(v::sub(b_pt, a_pt), v3(edg.get("e"))) > 0.0;
        let mut edge = edg.clone();
        jv::set(&mut edge, "S0", jv::pt3(if along { a_pt } else { b_pt }));
        jv::set(&mut edge, "run", edg.get("len").cloned().unwrap_or(Value::Null));
        let miter_opt = if along { miter } else { [miter[1], miter[0]] };
        let tag = if i > 0 { (i + 1).to_string() } else { String::new() };
        let name = if edges.len() > 1 { Some(format!("{} {}", js::string_of(f.get("name")), i + 1)) } else { None };
        let opts =
            AttachOpts { theta, r: jv::n(&ed.st, "r"), l: jv::n(f, "length"), miter: Some(miter_opt), tag: &tag, name, outline: None };
        let a = attach(ctx, f, &mut ed, &edge, &opts, &mut warnings)?;
        tools.push(a.tool);
    }
    let warning = store_ctx(ctx, f, &ed, &warnings);
    Ok(kernel::Out { tools: Some(tools), warning, ..kernel::Out::default() })
}

// ---------------------------------------------------------------- walls (corner closure; 0.14 MW.277 corner seam and rip)

/// `slab(ctx, p, section, h0, h1)`: loops in a panel's own coordinates, extruded from height h0 to h1 along its nB.
pub fn slab(ctx: &mut Ctx, p: &Value, section: &CrossSection, h0: f64, h1: f64) -> H {
    let x = v3(p.get("x"));
    let y = v3(p.get("y"));
    let z = v::cross(x, y);
    let nb = v3(p.get("nB"));
    let same = v::dot(z, nb) > 0.0;
    let o = v3(p.get("o"));
    let origin = v::add(o, v::mul(nb, if same { h0 } else { h1 }));
    let straight = ctx.t(kernel::cs_extrude(section, h1 - h0, 0, 0.0, [1.0, 1.0]));
    let m = kernel::xf(&straight, &v::basis_matrix(x, y, z, origin));
    ctx.t(m)
}

fn set_pieces(st: &mut Value, pieces: &[Value]) {
    jv::set(st, "pieces", Value::Array(pieces.to_vec()));
}

/// `growWall(ctx, f, st, panel, p0, p1, u2, ext, i)`: move the end of a wall. The end runs from p0 to p1 (the panel's
/// coordinates), `u2` points out of it. `ext > 0` adds that much metal (and a piece of sheet for the flat), `ext < 0`
/// takes it off. `None` when nothing moves.
pub fn grow_wall(
    ctx: &mut Ctx,
    f: &Value,
    ed: &mut Edit,
    panel: &Value,
    p0: [f64; 2],
    p1: [f64; 2],
    u2: [f64; 2],
    ext: f64,
    i: usize,
) -> Option<Tool> {
    if ext.abs() <= 1e-9 {
        return None;
    }
    let th = jv::n(&ed.st, "t");
    let eps = 2e-5 * js::max(1.0, th);
    let at = |p: [f64; 2], d: f64| -> [f64; 2] { [p[0] + u2[0] * d, p[1] + u2[1] * d] };
    let el = js::hypot2(p1[0] - p0[0], p1[1] - p0[1]);
    let e2 = [(p1[0] - p0[0]) / el, (p1[1] - p0[1]) / el];
    let cut = ext < 0.0;
    let along = |p: [f64; 2], d: f64| -> [f64; 2] { [p[0] + e2[0] * d, p[1] + e2[1] * d] };
    let a = if cut { along(p0, -eps) } else { p0 };
    let b = if cut { along(p1, eps) } else { p1 };
    let lo = if cut { ext } else { -eps };
    let hi = if cut { eps } else { ext };
    let section = CrossSection::new(&[ccw(&[at(a, lo), at(a, hi), at(b, hi), at(b, lo)])], FillRule::Positive);
    let m = if cut { slab(ctx, panel, &section, -eps, th + eps) } else { slab(ctx, panel, &section, 0.0, th) };
    let to3 = |p: [f64; 2]| -> V3 { panel_point(panel, p[0], p[1], 0.0) };
    let px = v3(panel.get("x"));
    let py = v3(panel.get("y"));
    let dir3 = |d: [f64; 2]| -> V3 { v::add(v::mul(px, d[0]), v::mul(py, d[1])) };
    if cut {
        // the wall's own outline ends where the metal now does, so its new end edge can be picked
        let c = u2[0] * p0[0] + u2[1] * p0[1];
        let inside = jv::arr(panel.get("region")).iter().all(|l| {
            jv::arr(Some(l)).iter().all(|q| {
                let q = v2(Some(q));
                u2[0] * q[0] + u2[1] * q[1] <= c + 1e-6
            })
        });
        if inside {
            let pid = panel.get("id").cloned().unwrap_or(Value::Null);
            let pieces: Vec<Value> = jv::arr(ed.st.get("pieces"))
                .iter()
                .map(|p| {
                    let mut q = p.clone();
                    if jv::strict_eq(q.get("id"), Some(&pid)) {
                        let reg = clip_loops(&loops_of(q.get("region")), u2[0], u2[1], c + ext);
                        jv::set(&mut q, "region", loops_json(&reg));
                    }
                    q
                })
                .collect();
            set_pieces(&mut ed.st, &pieces);
        }
    } else {
        let mut pc = jv::obj(vec![
            ("k", "panel".into()),
            ("parent", panel.get("id").cloned().unwrap_or(Value::Null)),
            ("j", jv::pt3(to3([(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0]))),
            ("o", panel.get("o").cloned().unwrap_or(Value::Null)),
            ("x", panel.get("x").cloned().unwrap_or(Value::Null)),
            ("y", panel.get("y").cloned().unwrap_or(Value::Null)),
            ("nB", panel.get("nB").cloned().unwrap_or(Value::Null)),
            ("region", loops_json(&[ccw(&[p0, at(p0, ext), at(p1, ext), p1])])),
            ("flat", panel.get("flat").cloned().unwrap_or(Value::Null)),
            ("aUp", panel.get("aUp").cloned().unwrap_or(Value::Null)),
        ]);
        if let Some(cl) = panel.get("clips") {
            jv::set(&mut pc, "clips", cl.clone());
        }
        ed.add(&pc);
    }
    let fid = jv::s(f, "id").to_string();
    let nm = |k: &str| format!("{fid}.side:{k}{i}");
    let nb = v3(panel.get("nB"));
    let o = v3(panel.get("o"));
    let surfs = vec![
        kernel::surf_plane(&nm("leg"), nb, o),
        kernel::surf_plane(&nm("oleg"), nb, v::add(o, v::mul(nb, th))),
        kernel::surf_plane(&nm("end"), dir3(u2), to3(at(p0, ext))),
        kernel::surf_plane(&nm("tip"), dir3(e2), to3(p1)),
        kernel::surf_plane(&nm("root"), dir3(e2), to3(p0)),
    ];
    Some(Tool { m, op: if cut { "cut".into() } else { "add".into() }, surfs: Some(Value::Array(surfs)) })
}

/// `wallOf(st, p)`: the panel a wall hangs from; a piece added by a closure or a seam stands for the wall it was added to.
pub fn wall_of(st: &Value, p: &Value) -> Value {
    let mut w = p.clone();
    for _ in 0..jv::arr(st.get("pieces")).len() + 1 {
        let parent = w.get("parent").cloned().unwrap_or(Value::Null);
        let up = jv::arr(st.get("pieces")).iter().find(|q| jv::strict_eq(q.get("id"), Some(&parent))).cloned();
        match up {
            Some(up) if jv::is_str(up.get("k"), "panel") && !jv::strict_eq(up.get("id"), w.get("id")) => w = up,
            _ => break,
        }
    }
    w
}

/// `hingeOn(bend, P)`: where a bend leaves the flat part P: `{ p (the panel's coordinates), d (unit) }`, or `None`
/// for a curved edge.
pub fn hinge_on(bend: &Value, p: &Value) -> Option<([f64; 2], [f64; 2])> {
    let sec = bend.get("sec")?;
    if jv::truthy(sec.get("arc")) {
        return None;
    }
    let r3 = jv::n(bend, "r3");
    let theta = jv::n(bend, "theta");
    let mut at = v3(sec.get("o"));
    let pid = p.get("id").cloned().unwrap_or(Value::Null);
    if !jv::strict_eq(bend.get("parent"), Some(&pid)) {
        let su = v3(sec.get("u"));
        let sv = v3(sec.get("v"));
        // the bend's far end
        let turn = v::sub(v::mul(su, js::sin(theta)), v::mul(sv, js::cos(theta)));
        at = v::add(v::add(at, v::mul(sv, r3)), v::mul(turn, r3));
    }
    let l = panel_local(p, at);
    let px = v3(p.get("x"));
    let py = v3(p.get("y"));
    let e = v3(sec.get("e"));
    let d = [v::dot(e, px), v::dot(e, py)];
    let n = js::hypot2(d[0], d[1]);
    Some(([l[0], l[1]], [d[0] / n, d[1] / n]))
}

/// `bentFrom(st, wall)`: the flat parts a wall is bent from: `[(bend, panel)]`.
pub fn bent_from(st: &Value, wall: &Value) -> Vec<(Value, Value)> {
    let pieces = jv::arr(st.get("pieces"));
    let mut out: Vec<(Value, Value)> = Vec::new();
    for b in pieces {
        if !jv::is_str(b.get("k"), "bend") {
            continue;
        }
        if jv::strict_eq(b.get("id"), wall.get("parent")) {
            if let Some(p) = pieces.iter().find(|p| jv::strict_eq(p.get("id"), b.get("parent")))
                && jv::is_str(p.get("k"), "panel")
            {
                out.push((b.clone(), p.clone()));
            }
        } else if jv::strict_eq(b.get("parent"), wall.get("id")) {
            if let Some(p) = pieces.iter().find(|p| jv::strict_eq(p.get("parent"), b.get("id")) && jv::is_str(p.get("k"), "panel")) {
                out.push((b.clone(), p.clone()));
            }
        }
    }
    out
}

/// `seamRelief(ctx, f, st, a, b)`: the relief where the bends of two walls end — a hole or a square cut through the
/// flat part they leave, centred where their bend lines cross.
pub fn seam_relief(ctx: &mut Ctx, f: &Value, st: &Value, a: &Value, b: &Value) -> Result<Tool, String> {
    let aa = bent_from(st, a);
    let bb = bent_from(st, b);
    let mut hit: Option<(Value, Option<([f64; 2], [f64; 2])>, Option<([f64; 2], [f64; 2])>, f64)> = None;
    for x in &aa {
        for y in &bb {
            if hit.is_some() {
                continue;
            }
            let (xb, xp) = x;
            let (yb, yp) = y;
            if jv::strict_eq(xp.get("id"), yp.get("id")) {
                hit = Some((xp.clone(), hinge_on(xb, xp), hinge_on(yb, yp), js::max(jv::n(xb, "r3"), jv::n(yb, "r3"))));
            }
        }
    }
    let Some((p, Some(g), Some(h), r3)) = hit else {
        return Err(t("sheet.seam.err.relief", &[]));
    };
    let den = g.1[0] * h.1[1] - g.1[1] * h.1[0];
    if den.abs() < 1e-6 {
        return Err(t("sheet.seam.err.relief", &[]));
    }
    let k = ((h.0[0] - g.0[0]) * h.1[1] - (h.0[1] - g.0[1]) * h.1[0]) / den;
    let c = [g.0[0] + g.1[0] * k, g.0[1] + g.1[1] * k];
    let half = jv::n(f, "size") / 2.0;
    let n = js::max(16.0, ctx.resolution_or64());
    let side = [-g.1[1], g.1[0]];
    let poly: Vec<P2> = if jv::is_str(f.get("relief"), "round") {
        (0..n as usize)
            .map(|i| {
                let a = 2.0 * core::f64::consts::PI * i as f64 / n;
                [c[0] + half * js::cos(a), c[1] + half * js::sin(a)]
            })
            .collect()
    } else {
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .iter()
            .map(|[i, j]| [c[0] + half * (i * g.1[0] + j * side[0]), c[1] + half * (i * g.1[1] + j * side[1])])
            .collect()
    };
    let th = jv::n(st, "t");
    let high = r3 + 2.0 * th; // through the flat part and the start of both bends
    let section = CrossSection::new(&[ccw(&poly)], FillRule::Positive);
    let m = slab(ctx, &p, &section, -high, high);
    let fid = jv::s(f, "id");
    let nm = format!("{fid}.relief:0");
    let c3 = panel_point(&p, c[0], c[1], 0.0);
    let px = v3(p.get("x"));
    let py = v3(p.get("y"));
    let dir3 = |d: [f64; 2]| -> V3 { v::add(v::mul(px, d[0]), v::mul(py, d[1])) };
    let surfs: Vec<Value> = if jv::is_str(f.get("relief"), "round") {
        vec![kernel::surf_cylinder(&nm, c3, v3(p.get("nB")), half)]
    } else {
        let mut v = Vec::new();
        for d in [g.1, side] {
            let dd = dir3(d);
            v.push(kernel::surf_plane(&nm, dd, v::add(c3, v::mul(dd, half))));
            v.push(kernel::surf_plane(&nm, dd, v::sub(c3, v::mul(dd, half))));
        }
        v
    };
    Ok(Tool { m, op: "cut".into(), surfs: Some(Value::Array(surfs)) })
}

/// The gap a rip or seam is built with: never under the narrowest, and it says so. `None` = not given.
pub fn gap_for(st_t: f64, gap: Option<f64>, warnings: &mut Vec<String>) -> (f64, Option<[f64; 2]>) {
    let min = min_gap(st_t);
    let Some(gap) = gap else { return (min, None) };
    if gap >= min - 1e-12 {
        return (gap, None);
    }
    let under = [js::fixed_num(gap, 4), js::fixed_num(min, 4)];
    warnings.push(t("sheet.gap.warn.under", &[("gap", F::N(under[0])), ("min", F::N(under[1]))]));
    (min, Some(under))
}

/// The `gap` of a feature as `gapFor` sees it (`null` / missing: the narrowest).
fn gap_field(f: &Value) -> Option<f64> {
    match f.get("gap") {
        None | Some(Value::Null) => None,
        Some(v) => Some(jv::as_num(Some(v)).unwrap_or(f64::NAN)),
    }
}

// ---------------------------------------------------------------- join two separate walls by a bend

/// `FEATURES.sheetseam`: corner seam between two walls of one sheet (sheet-mesh.js `sheetseam`, 0.14 MW.277): each
/// wall is lengthened or cut back to suit the seam (the bends are not changed); a relief is a hole or square cut
/// where the two bend lines cross.
pub fn sheet_seam(f: &Value, ctx: &mut Ctx) -> kernel::FR<kernel::Out> {
    let st = state_for_ctx(ctx, f)?;
    let mut ed = edit(&st, f);
    let refs = jv::arr(f.get("edges"));
    if refs.len() != 2 {
        return Err(t("sheet.seam.err.pick", &[]));
    }
    let b = need_body(ctx)?;
    let bj = body_json(&b);
    let mut warnings: Vec<String> = Vec::new();
    let th = jv::n(&ed.st, "t");
    let (g, under) = gap_for(th, gap_field(f), &mut warnings);
    let mut ends: Vec<Value> = Vec::new();
    for r in refs {
        let er = picked_edge(ctx.part, &b.named.edges, Some(r))?;
        if er.ty != "line" {
            return Err(t("sheet.err.straight", &[]));
        }
        let e2 = straight_edge(&ed.st, &bj, &er.to_json(), false)?;
        let wall = wall_of(&ed.st, e2.get("panel").unwrap_or(&Value::Null));
        let mut obj = e2;
        jv::set(&mut obj, "wall", wall);
        ends.push(obj);
    }
    let (a, bb) = (ends[0].clone(), ends[1].clone());
    let a_wall_id = a.get("wall").and_then(|w| w.get("id")).cloned().unwrap_or(Value::Null);
    let b_wall_id = bb.get("wall").and_then(|w| w.get("id")).cloned().unwrap_or(Value::Null);
    if jv::strict_eq(Some(&a_wall_id), Some(&b_wall_id)) {
        return Err(t("sheet.seam.err.same", &[]));
    }
    let pa = a.get("panel").cloned().unwrap_or(Value::Null);
    let pb = bb.get("panel").cloned().unwrap_or(Value::Null);
    let corner = v::cross(v3(pa.get("nB")), v3(pb.get("nB")));
    if !(v::len(corner) > 0.1) {
        return Err(t("sheet.seam.err.apart", &[]));
    }
    let d = v::norm(corner);
    let span = |x: &Value| -> [f64; 2] {
        let s0 = v::dot(v3(x.get("A")), d);
        let s1 = v::dot(v3(x.get("B")), d);
        if s0 <= s1 { [s0, s1] } else { [s1, s0] }
    };
    let sa = span(&a);
    let sb = span(&bb);
    if ends.iter().any(|x| v::dot(v3(x.get("e")), d).abs() < 0.999) || !(js::min(sa[1], sb[1]) - js::max(sa[0], sb[0]) > 1e-3) {
        return Err(t("sheet.seam.err.apart", &[]));
    }
    // from each end, along the wall and out of it: how far to the near and to the far face of the other wall
    let reach = |x: &Value, y: &Value| -> Result<[f64; 2], String> {
        let ux = v3(x.get("u"));
        let yp = y.get("panel").cloned().unwrap_or(Value::Null);
        let nby = v3(yp.get("nB"));
        let den = v::dot(ux, nby);
        if den.abs() < 0.1 {
            return Err(t("sheet.seam.err.apart", &[]));
        }
        let ya = v3(x.get("A"));
        let mut r = [0.0f64; 2];
        for (idx, h) in [0.0, th].iter().enumerate() {
            let p = v::add(v3(yp.get("o")), v::mul(nby, *h));
            r[idx] = v::dot(v::sub(p, ya), nby) / den;
        }
        r.sort_by(|p, q| p.total_cmp(q));
        Ok(r)
    };
    let r = [reach(&a, &bb)?, reach(&bb, &a)?];
    let far = 10.0 * (th + jv::n(&ed.st, "r")) + g;
    if r.iter().any(|x| x[0].abs() > far) {
        return Err(t("sheet.seam.err.apart", &[]));
    }
    let ext = if jv::is_str(f.get("seam"), "first") {
        [r[0][1], r[1][0] - g]
    } else if jv::is_str(f.get("seam"), "second") {
        [r[0][0] - g, r[1][1]]
    } else {
        [r[0][0] - g / js::sqrt(2.0), r[1][0] - g / js::sqrt(2.0)]
    };
    let mut tools: Vec<Option<Tool>> = Vec::new();
    if !jv::is_str(f.get("relief"), "none") {
        let a_wall = a.get("wall").cloned().unwrap_or(Value::Null);
        let b_wall = bb.get("wall").cloned().unwrap_or(Value::Null);
        tools.push(Some(seam_relief(ctx, f, &ed.st, &a_wall, &b_wall)?));
    }
    // what is cut back goes first, so it cannot take metal the other wall was just given
    let mut order = [0usize, 1];
    order.sort_by(|&p, &q| ext[p].total_cmp(&ext[q]));
    for i in order {
        let x = ends[i].clone();
        let p = x.get("panel").cloned().unwrap_or(Value::Null);
        let l0 = panel_local(&p, v3(x.get("A")));
        let l1 = panel_local(&p, v3(x.get("B")));
        let ux = v3(x.get("u"));
        let u2 = [v::dot(ux, v3(p.get("x"))), v::dot(ux, v3(p.get("y")))];
        if ext[i] < 0.0 {
            let mut any = false;
            for l in jv::arr(p.get("region")) {
                for q in jv::arr(Some(l)) {
                    let q = v2(Some(q));
                    if u2[0] * (q[0] - l0[0]) + u2[1] * (q[1] - l0[1]) < ext[i] - 1e-6 {
                        any = true;
                    }
                }
            }
            if !any {
                return Err(t("sheet.seam.err.short", &[]));
            }
        }
        tools.push(grow_wall(ctx, f, &mut ed, &p, [l0[0], l0[1]], [l1[0], l1[1]], u2, ext[i], i));
    }
    let tools: Vec<Tool> = tools.into_iter().flatten().collect();
    let warning = store_ctx(ctx, f, &ed, &warnings);
    let mut info = jv::obj(vec![("gap", jv::num(g))]);
    if let Some(u) = under {
        jv::set(&mut info, "gapUnder", jv::obj(vec![("gap", jv::num(u[0])), ("min", jv::num(u[1]))]));
    }
    Ok(kernel::Out { tools: Some(tools), warning, info: Some(info), ..kernel::Out::default() })
}

/// A wall as `sheetjoin` reads it for `joinByBend`: `{ p (the edge's point on face A), dir, nB, edge, t, len }` and the
/// flat-direction data a trim needs (`n`, `edgeAt`).
struct JoinWallInfo {
    w: sheet_join::JoinWall,
    n: [f64; 2],
    edge_at: f64,
}

fn join_wall(st: &Value, ed: &Value) -> JoinWallInfo {
    let p = ed.get("panel").cloned().unwrap_or(Value::Null);
    let u = v3(ed.get("u"));
    let px = v3(p.get("x"));
    let py = v3(p.get("y"));
    let nb = v3(p.get("nB"));
    let n = [v::dot(u, px), v::dot(u, py)];
    let ea = v3(ed.get("A"));
    let at = panel_local(&p, ea);
    let edge_at = n[0] * at[0] + n[1] * at[1];
    let mut lo = f64::INFINITY;
    for loop_ in jv::arr(p.get("region")) {
        for q in jv::arr(Some(loop_)) {
            let q = v2(Some(q));
            lo = js::min(lo, n[0] * q[0] + n[1] * q[1]);
        }
    }
    let t = jv::n(st, "t");
    let wp = if v::dot(v3(ed.get("v")), nb) > 0.0 { v::sub(ea, v::mul(nb, t)) } else { ea };
    JoinWallInfo { w: sheet_join::JoinWall { p: wp, dir: u, nb, edge: v3(ed.get("e")), t, len: Some(edge_at - lo) }, n, edge_at }
}

/// `n3(v)`: `+v.toFixed(3)`.
fn n3(v: f64) -> f64 {
    js::fixed_num(v, 3)
}

/// `FEATURES.sheetjoin`: join two separate walls by a bend between a straight end edge of each (sheet-mesh.js
/// `sheetjoin`, with sheet-join.js `joinByBend`). Each wall is trimmed or extended to the bend's tangent line, a
/// bend is attached from the first wall's new end and the second wall's flat is laid against the far side of it.
pub fn sheet_join(f: &Value, ctx: &mut Ctx) -> kernel::FR<kernel::Out> {
    let sheets = sheets_before(ctx, f);
    if sheets.len() < 2 {
        return Err(t("sheet.join.err.one_sheet", &[]));
    }
    let refs = jv::arr(f.get("edges"));
    if refs.len() < 2 {
        return Err(t("sheet.join.err.pick", &[]));
    }
    let b = need_body(ctx)?;
    let bj = body_json(&b);
    let mut sides: Vec<(Value, Value)> = Vec::with_capacity(refs.len());
    for r in refs {
        let er = picked_edge(ctx.part, &b.named.edges, Some(r))?;
        if er.ty != "line" {
            return Err(t("sheet.join.err.straight", &[]));
        }
        let mut hit: Option<(Value, Value)> = None;
        for st in &sheets {
            if let Ok(ed) = straight_edge(st, &bj, &er.to_json(), false) {
                hit = Some((st.clone(), ed));
                break;
            }
        }
        let Some(one) = hit else { return Err(t("sheet.join.err.not_sheet", &[])) };
        sides.push(one);
    }
    if sides[0].0.get("baseId").and_then(Value::as_str) == sides[1].0.get("baseId").and_then(Value::as_str) {
        return Err(t("sheet.join.err.same_sheet", &[]));
    }
    // the earlier sheet stays where it is in the flat
    sides.sort_by_key(|(st, _)| sheets.iter().position(|s| jv::strict_eq(s.get("baseId"), st.get("baseId"))).unwrap_or(usize::MAX));
    let (one_st, one_ed) = sides[0].clone();
    let (mut two_st, mut two_ed) = sides[1].clone();
    let th = jv::n(&one_st, "t");
    let r = f.get("r").and_then(|x| jv::as_num(Some(x))).unwrap_or_else(|| jv::n(&one_st, "r"));
    let mut warnings: Vec<String> = Vec::new();
    let e = v3(one_ed.get("e"));
    let along = |p: V3| v::dot(p, e);
    let span: Vec<[f64; 2]> = sides
        .iter()
        .map(|(_, ed)| {
            let a = along(v3(ed.get("A")));
            let bb = along(v3(ed.get("B")));
            if a <= bb { [a, bb] } else { [bb, a] }
        })
        .collect();
    let lo = js::max(span[0][0], span[1][0]);
    let hi = js::min(span[0][1], span[1][1]);
    let mut w1 = join_wall(&one_st, &one_ed);
    let mut w2 = join_wall(&two_st, &two_ed);
    let mut turned = false;
    // the sheet the bend is bent with: the first wall's, at the bend's own radius
    let sheet = {
        let mut s = jv::obj(vec![
            ("t", jv::num(th)),
            ("r", jv::num(js::max(r, RMIN * th))),
            ("k", one_st.get("k").cloned().unwrap_or(Value::Null)),
        ]);
        if let Some(tb) = one_st.get("table") {
            jv::set(&mut s, "table", tb.clone());
        }
        s
    };
    let mut g = sheet_join::join_by_bend(&w1.w, &w2.w, &sheet);
    if let Err(no) = &g
        && no.code == "sides"
    {
        // the second wall's face A is on the other side of the joined sheet
        turned = true;
        let t2 = jv::n(&two_st, "t");
        let pieces: Vec<Value> = jv::arr(two_st.get("pieces")).iter().map(|p| turn_over(p, t2)).collect();
        jv::set(&mut two_st, "pieces", Value::Array(pieces));
        let panel = two_ed.get("panel").cloned().unwrap_or(Value::Null);
        jv::set(&mut two_ed, "panel", turn_over(&panel, t2));
        w2 = join_wall(&two_st, &two_ed);
        g = sheet_join::join_by_bend(&w1.w, &w2.w, &sheet);
    }
    let g = match g {
        Ok(g) => g,
        Err(no) => {
            let key = format!("sheet.join.err.{}", no.code);
            let vars: Vec<(&str, F)> = match no.code {
                "thickness" => vec![("a", F::N(n3(jv::n(&no.params, "a")))), ("b", F::N(n3(jv::n(&no.params, "b"))))],
                "too_short" => vec![
                    ("wall", F::from(jv::n(&no.params, "wall"))),
                    ("need", F::N(n3(jv::n(&no.params, "need")))),
                    ("have", F::N(n3(jv::n(&no.params, "have")))),
                ],
                _ => Vec::new(),
            };
            return Err(t(&key, &vars));
        }
    };
    if !(hi - lo > 1e-6) {
        return Err(t("sheet.join.err.no_overlap", &[]));
    }
    let fid = jv::s(f, "id").to_string();
    let eps = 2e-5 * js::max(1.0, th);
    let mut cuts: Vec<Tool> = Vec::new();
    let mut adds: Vec<Tool> = Vec::new();
    let edge_at = |ed: &Value| along(v3(ed.get("A")));
    // a box beside a wall's edge: from x0 to x1 out from the edge, from s0 to s1 along the shared axis, through the wall
    let box_solid = |ctx: &mut Ctx, ed: &Value, x0: f64, x1: f64, s0: f64, s1: f64, over: f64| -> H {
        let u = v3(ed.get("u"));
        let vv = v3(ed.get("v"));
        let z = v::cross(u, vv);
        let aa = v3(ed.get("A"));
        let a0 = s0 - along(aa);
        let a1 = s1 - along(aa);
        let sg = if v::dot(z, e) > 0.0 { 1.0 } else { -1.0 };
        let poly: Vec<P2> = vec![[x0, -th - over], [x1, -th - over], [x1, over], [x0, over]];
        prism(ctx, &poly, u, vv, z, aa, js::min(sg * a0, sg * a1), js::max(sg * a0, sg * a1))
    };
    // trim or extend one wall to its tangent line -> its pieces and the panel that now ends there
    let mut fit = |ctx: &mut Ctx, mut pieces: Vec<Value>, ed: &Value, wi: &JoinWallInfo, change: f64, i: usize| -> (Vec<Value>, Value) {
        let panel = ed.get("panel").cloned().unwrap_or(Value::Null);
        let pid = jv::s(&panel, "id").to_string();
        let from = pieces.iter().position(|p| jv::is_str(p.get("id"), &pid)).unwrap_or(0);
        let mut end = panel.clone();
        if change < -1e-9 {
            let (s0, s1) = (span[i][0], span[i][1]);
            let over = 1e-3 * js::max(1.0, -change);
            let m = box_solid(ctx, ed, change, over, s0 - 1e-4, s1 + 1e-4, over);
            cuts.push(Tool {
                m,
                op: "cut".into(),
                surfs: Some(Value::Array(vec![kernel::surf_plane(
                    &format!("{fid}.trim:{i}"),
                    v3(ed.get("u")),
                    v::add(v3(ed.get("A")), v::mul(v3(ed.get("u")), change)),
                )])),
            });
            let px = v3(panel.get("x"));
            let py = v3(panel.get("y"));
            let t2 = [v::dot(e, px), v::dot(e, py)];
            let o2 = along(v3(panel.get("o")));
            let cl = jv::obj(vec![
                ("na", jv::num(wi.n[0])),
                ("nb", jv::num(wi.n[1])),
                ("c", jv::num(wi.edge_at + change)),
                ("w", jv::num(-change + 1e-6)),
                ("ta", jv::num(t2[0])),
                ("tb", jv::num(t2[1])),
                ("t0", jv::num(s0 - o2 - 1e-4)),
                ("t1", jv::num(s1 - o2 + 1e-4)),
            ]);
            let region = clip_keep(&loops_of(panel.get("region")), &cl);
            jv::set(&mut end, "region", loops_json(&region));
            if let Some(slot) = pieces.get_mut(from) {
                *slot = end.clone();
            }
        } else if change > 1e-9 {
            let u = v3(ed.get("u"));
            let ea = v3(ed.get("A"));
            let corner = |s: f64, x: f64| -> P2 {
                let l = panel_local(&panel, v::add(v::add(ea, v::mul(e, s - along(ea))), v::mul(u, x)));
                [l[0], l[1]]
            };
            let q = v::add(ea, v::mul(e, (lo + hi) / 2.0 - along(ea)));
            let m = box_solid(ctx, ed, -eps, change, lo, hi, 0.0);
            let vv = v3(ed.get("v"));
            let surfs = vec![
                kernel::surf_plane(&format!("{fid}.side:ext{i}"), vv, ea),
                kernel::surf_plane(&format!("{fid}.side:oext{i}"), vv, v::sub(ea, v::mul(vv, th))),
                kernel::surf_plane(&format!("{fid}.side:exts{i}"), e, v::add(ea, v::mul(e, lo - along(ea)))),
                kernel::surf_plane(&format!("{fid}.side:exte{i}"), e, v::add(ea, v::mul(e, hi - along(ea)))),
            ];
            adds.push(Tool { m, op: "add".into(), surfs: Some(Value::Array(surfs)) });
            let mut np = jv::obj(vec![
                ("id", format!("{fid}:e{i}").into()),
                ("feat", fid.clone().into()),
                ("k", "panel".into()),
                ("parent", panel.get("id").cloned().unwrap_or(Value::Null)),
                ("j", jv::pt3(q)),
                ("o", panel.get("o").cloned().unwrap_or(Value::Null)),
                ("x", panel.get("x").cloned().unwrap_or(Value::Null)),
                ("y", panel.get("y").cloned().unwrap_or(Value::Null)),
                ("nB", panel.get("nB").cloned().unwrap_or(Value::Null)),
                ("region", loops_json(&[ccw(&[corner(lo, 0.0), corner(hi, 0.0), corner(hi, change), corner(lo, change)])])),
                ("flat", panel.get("flat").cloned().unwrap_or(Value::Null)),
                ("aUp", panel.get("aUp").cloned().unwrap_or(Value::Null)),
            ]);
            if let Some(cl) = panel.get("clips") {
                jv::set(&mut np, "clips", cl.clone());
            }
            end = np.clone();
            pieces.push(np);
        }
        (pieces, end)
    };
    let a_pieces = jv::arr(one_st.get("pieces")).to_vec();
    let b_pieces = jv::arr(two_st.get("pieces")).to_vec();
    let (a_pieces, a_end) = fit(ctx, a_pieces, &one_ed, &w1, g.changes[0], 0);
    let (b_pieces, b_end) = fit(ctx, b_pieces, &two_ed, &w2, g.changes[1], 1);
    // the merged sheet
    let mut merged = one_st.clone();
    let kind =
        if jv::is_str(one_st.get("kind"), "bent") || jv::is_str(two_st.get("kind"), "bent") { "bent" } else { jv::s(&one_st, "kind") };
    jv::set(&mut merged, "kind", kind.into());
    jv::set(&mut merged, "pieces", Value::Array(a_pieces));
    let mut flanges = one_st.get("flanges").cloned().unwrap_or_else(|| jv::obj(vec![]));
    if let Some(Value::Object(two)) = two_st.get("flanges") {
        for (k, val) in two {
            jv::set(&mut flanges, k, val.clone());
        }
    }
    jv::set(&mut merged, "flanges", flanges);
    let mut notes: Vec<Value> = Vec::new();
    for src in [one_st.get("notes"), two_st.get("notes")] {
        for n in jv::arr(src) {
            if !notes.iter().any(|x| jv::strict_eq(Some(x), Some(n))) {
                notes.push(n.clone());
            }
        }
    }
    jv::set(&mut merged, "notes", Value::Array(notes));
    let mut absorbed: Vec<Value> = jv::arr(one_st.get("absorbed")).to_vec();
    absorbed.push(two_st.get("baseId").cloned().unwrap_or(Value::Null));
    absorbed.extend(jv::arr(two_st.get("absorbed")).iter().cloned());
    jv::set(&mut merged, "absorbed", Value::Array(absorbed));
    let mut ed = edit(&merged, f);
    let at_lo = |p: V3| v::add(p, v::mul(e, lo - along(p)));
    let vv = if g.up { v::mul(w1.w.nb, -1.0) } else { w1.w.nb };
    let s0 = at_lo(if g.up { g.tangents[0] } else { v::add(g.tangents[0], v::mul(w1.w.nb, th)) });
    let attach_edge = jv::obj(vec![
        ("panel", a_end.clone()),
        ("S0", jv::pt3(s0)),
        ("e", jv::pt3(e)),
        ("u", one_ed.get("u").cloned().unwrap_or(Value::Null)),
        ("v", jv::pt3(vv)),
        ("run", jv::num(hi - lo)),
    ]);
    let made = attach(
        ctx,
        f,
        &mut ed,
        &attach_edge,
        &AttachOpts { theta: g.theta, r, l: 0.0, miter: None, tag: "", name: None, outline: None },
        &mut warnings,
    )?;
    // a hair of wall two reaching into the bend, so the two solids are one
    let m = box_solid(ctx, &two_ed, g.changes[1] - eps, g.changes[1] + eps, lo, hi, 0.0);
    adds.push(Tool { m, op: "add".into(), surfs: Some(Value::Array(Vec::new())) });
    // wall two's flat, laid against the far side of the bend
    let q2 = at_lo(g.tangents[1]);
    let flat2 = flat_of(&b_end, q2);
    let ax = lin_of(&b_end, e);
    let ux = lin_of(&b_end, v3(two_ed.get("u")));
    let fm = made.bend.get("fm").cloned().unwrap_or(Value::Null);
    let f_fs = v2(fm.get("fs"));
    let f_fd = v2(fm.get("fd"));
    let f_fo = v2(fm.get("fo"));
    let lin = move |d0: f64, d1: f64| -> (f64, f64) {
        let s = d0 * ax[0] + d1 * ax[1];
        let x = d0 * ux[0] + d1 * ux[1];
        (f_fs[0] * s - f_fd[0] * x, f_fs[1] * s - f_fd[1] * x)
    };
    let moved = lin(flat2[0], flat2[1]);
    let target = [f_fo[0] + f_fd[0] * made.ba - moved.0, f_fo[1] + f_fd[1] * made.ba - moved.1];
    let a_up = jv::truthy(a_end.get("aUp"));
    let moved_pieces = move_flat(&b_pieces, target, &lin, a_up);
    if let Some(Value::Array(arr)) = ed.st.get_mut("pieces") {
        arr.extend(moved_pieces);
    }
    let warning = store_ctx(ctx, f, &ed, &warnings);
    let mut tools = cuts;
    tools.extend(adds);
    tools.push(made.tool);
    let info = jv::obj(vec![(
        "join",
        jv::obj(vec![
            ("angle", jv::num(g.angle)),
            ("r", jv::num(r)),
            ("changes", Value::Array(g.changes.iter().map(|c| jv::num(*c)).collect())),
            ("turned", turned.into()),
        ]),
    )]);
    Ok(kernel::Out { tools: Some(tools), warning, info: Some(info), ..kernel::Out::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn min_gap_and_maps_smoke() {
        assert_eq!(min_gap(0.5), 0.01);
        assert_eq!(min_gap(2.0), 0.04);
        assert_eq!(DEG * 180.0, core::f64::consts::PI);
        let p = json!({"o": [1,2,3], "x": [1,0,0], "y": [0,1,0], "nB": [0,0,1], "flat": {"fo": [0.5, -1], "fx": [1,0], "fy": [0,1]}});
        assert_eq!(panel_local(&p, [2.0, 4.0, 5.0]), [1.0, 2.0, 2.0]);
        assert_eq!(panel_point(&p, 1.5, -2.5, 0.0), [2.5, -0.5, 3.0]);
        assert_eq!(panel_flat(&p, 1.5, -2.5), [2.0, -3.5]);
    }

    #[test]
    fn open_chain_walks_the_sketch_lines_only() {
        let closed = json!({"entities": [
            {"id":"p1","type":"point","x":0,"y":0},{"id":"p2","type":"point","x":10,"y":0},{"id":"p3","type":"point","x":10,"y":10},
            {"id":"l1","type":"line","p1":"p1","p2":"p2"},{"id":"l2","type":"line","p1":"p2","p2":"p3"},{"id":"l3","type":"line","p1":"p3","p2":"p1"}]});
        assert_eq!(open_chain(&closed), None);
        let open = json!({"entities": [
            {"id":"p1","type":"point","x":0,"y":0},{"id":"p2","type":"point","x":10,"y":0},{"id":"p3","type":"point","x":10,"y":10},
            {"id":"l1","type":"line","p1":"p1","p2":"p2"},{"id":"l2","type":"line","p1":"p2","p2":"p3"},
            {"id":"c","type":"line","p1":"p1","p2":"p2","construction":true}]});
        assert_eq!(open_chain(&open), Some(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]));
        let arc = json!({"entities": [{"id":"p1","type":"point","x":0,"y":0},{"id":"a1","type":"arc","c":"p1","s":"p1","e":"p1"}]});
        assert_eq!(open_chain(&arc), None);
        let empty = json!({"entities": [{"id":"p1","type":"point","x":1,"y":2}]});
        assert_eq!(open_chain(&empty), None);
    }
}
