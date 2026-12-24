//! sheet-mesh.js — the sheet metal features on the mesh kernel (0.12 ORS4.3; DOM-free): slice 1 of 5, the foundation:
//! the flat maps (`panelLocal`, `panelPoint`, `panelFlat`, `secOf`, `secDirs`, `bendFlat`, `faceARadius`), the small
//! geometry (`signedArea`, `ccw`, `clipLoops`, `clipKeep`, `areaOf`, `nearLoops`), the section polygons (`cutSection`,
//! `sectionPoly`, `segCount`), the sheet state (`stateFor`, `edit`, `store`, `allowance`) and the edge finders
//! (`sizeOf`, `panelAt`, `straightEdge`, `arcEdge`), with the `sheetmetal.js` helpers they call (`sheetOf`, `bendOf`,
//! `ownBendOf`, `bendAllowance`, `outsideSetback`).
//!
//! The sheet state (`ctx.sheetmetal`: feature id → the whole sheet after that feature; never changed once stored) is the
//! JS object kept as a part value: `{ baseId, kind: 'plate'|'bent'|'converted', t, r, k, table, pieces, flanges, notes }`.
//! A piece is a `panel`, a `bend`, or a `cleg` (the flat-free leg of a flange on a curved edge); the maps and the
//! finders work on those values as the JS does. `fail` becomes `Err` with the JS's words.
//!
//! Open after this slice (sheet-mesh.js 2/5..5/5): the solid builders (`prism`, `sweep`, `miterSolid`, `attach`,
//! `outlineLeg`, `attachArc`, `relief`, `offsetRun`, `needBody`, `pickedEdge` with brep.js `findEdge` and the feature
//! wording), the thirteen installers of `installSheetMesh` (`sheetbase`, `sheetflange`, `sheetcontour`, `sheetmiter`,
//! `sheethem`, `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetjoin`, `sheetrip`, `sheetform`,
//! `sheetconvert`), the rest of `sheetmetal.js` (`lineChain`, `bentProfile`, `flangeLengthTo`, `upToLength`,
//! `segmentPlan`, `segmentReliefs`, `readSheet`'s remaining types), and wiring the features into `kernel.rs`
//! (`build_feature`) and `part.rs` `TYPES` / `readers.rs` (`is_sheet_type`, `read_sheet`).

#[allow(unused_imports)]
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::sketch;
use crate::spline::P2;
use crate::vec::{self as v, V3};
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
}

/// `store(ctx, f, st, warnings)`: keep the state under `f.id`; the warnings joined once (`None` when there are none).
pub fn store(sheetmetal: &mut HashMap<String, Value>, f: &Value, ed: &Edit, warnings: &[String]) -> Option<String> {
    sheetmetal.insert(jv::s(f, "id").to_string(), ed.plain());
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
}
