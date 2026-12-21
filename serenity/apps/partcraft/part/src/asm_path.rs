//! asm-path.js — the path of a component pattern along a path (0.14 MW.232; DOM-free): one unbroken run of a sketch's
//! non-construction curves in a part of the assembly. Lengths are along the true curves: lines and arcs in closed form,
//! splines, ellipses and conics by five-point Gauss quadrature on 64 pieces of each knot span with Newton's method back
//! to a parameter. Ported: `curveOf`, `worldPath`, `pathChoices`, `fitCount`, `turnBetween`.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::sketch;
use crate::spline as sp;
use crate::thin_region::{self as tr, Seg};
use crate::vec::{self as v, Frame, M4, V3};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const TAU: f64 = 2.0 * core::f64::consts::PI;
const PIECES: usize = 64;
const GX: [f64; 5] = [-0.906179845938664, -0.5384693101056831, 0.0, 0.5384693101056831, 0.906179845938664];
const GW: [f64; 5] = [0.23692688505618908, 0.47862867049936647, 0.5688888888888889, 0.47862867049936647, 0.23692688505618908];

fn wrap(x: f64) -> f64 {
    x - TAU * (x / TAU).floor()
}

fn unit2(d: [f64; 2]) -> [f64; 2] {
    let l = js::hypot2(d[0], d[1]);
    if l > 0.0 { [d[0] / l, d[1] / l] } else { [1.0, 0.0] }
}

/// One curve of a path with its own length and `at(x)` point / unit tangent, in sketch coordinates.
#[derive(Clone)]
enum PathSeg {
    Line { a: [f64; 2], tg: [f64; 2], l: f64 },
    Arc { c: [f64; 2], r: f64, a0: f64, sg: f64, l: f64 },
    Spline { bs: sp::Curve, table: Vec<(f64, f64, f64)>, l: f64 },
}

fn line_seg(s: &Seg) -> PathSeg {
    let d = [s.b[0] - s.a[0], s.b[1] - s.a[1]];
    let l = js::hypot2(d[0], d[1]);
    PathSeg::Line { a: s.a, tg: unit2(d), l }
}

fn arc_seg(s: &Seg) -> PathSeg {
    let ty = s.ty.as_str();
    let c = s.c();
    let r = s.r();
    let a0 = if ty == "circle" { 0.0 } else { js::atan2(s.a[1] - c[1], s.a[0] - c[0]) };
    let a1 = if ty == "circle" { 0.0 } else { js::atan2(s.b[1] - c[1], s.b[0] - c[0]) };
    let sg = if s.ccw { 1.0 } else { -1.0 };
    let sweep = if ty == "circle" {
        TAU
    } else {
        let w = wrap(sg * (a1 - a0));
        if w == 0.0 || w.is_nan() { TAU } else { w }
    };
    PathSeg::Arc { c, r, a0, sg, l: r * sweep }
}

fn spline_speed(bs: &sp::Curve, u: f64) -> f64 {
    let d = sp::derivs_at(bs, u, 1);
    let vv = d.get(1).copied().unwrap_or([f64::NAN, f64::NAN]);
    js::hypot2(vv[0], vv[1])
}

fn spline_gauss(bs: &sp::Curve, u0: f64, u1: f64) -> f64 {
    let h = (u1 - u0) / 2.0;
    let m = (u0 + u1) / 2.0;
    let mut sum = 0.0;
    for k in 0..5 {
        sum += GW[k] * spline_speed(bs, m + h * GX[k]);
    }
    sum * h
}

fn spline_seg(s: &Seg) -> PathSeg {
    let Some(bs) = s.bs.clone() else {
        return PathSeg::Line { a: [0.0, 0.0], tg: [1.0, 0.0], l: 0.0 };
    };
    let mut table: Vec<(f64, f64, f64)> = Vec::new();
    let mut l = 0.0;
    for [a, b] in sp::spans(&bs) {
        for k in 0..PIECES {
            let u0 = a + (b - a) * k as f64 / PIECES as f64;
            let u1 = if k + 1 == PIECES { b } else { a + (b - a) * (k + 1) as f64 / PIECES as f64 };
            table.push((u0, u1, l));
            l += spline_gauss(&bs, u0, u1);
        }
    }
    PathSeg::Spline { bs, table, l }
}

impl PathSeg {
    fn length(&self) -> f64 {
        match self {
            PathSeg::Line { l, .. } | PathSeg::Arc { l, .. } | PathSeg::Spline { l, .. } => *l,
        }
    }
    fn at(&self, x: f64) -> ([f64; 2], [f64; 2]) {
        match self {
            PathSeg::Line { a, tg, .. } => ([a[0] + tg[0] * x, a[1] + tg[1] * x], *tg),
            PathSeg::Arc { c, r, a0, sg, .. } => {
                let a = a0 + sg * x / r;
                let cc = js::cos(a);
                let sn = js::sin(a);
                ([c[0] + r * cc, c[1] + r * sn], [-sg * sn, sg * cc])
            }
            PathSeg::Spline { bs, table, l } => {
                let Some(&(u0, u1, s0)) = table.first() else { return ([0.0, 0.0], [1.0, 0.0]) };
                let mut lo = 0usize;
                let mut hi = table.len().saturating_sub(1);
                while lo < hi {
                    let m = (lo + hi + 1) >> 1;
                    if table[m].2 <= x {
                        lo = m
                    } else {
                        hi = m.saturating_sub(1);
                    }
                }
                let (u0, u1, s0) = table.get(lo).copied().unwrap_or((u0, u1, s0));
                let next = if lo + 1 < table.len() { table[lo + 1].2 } else { *l };
                let mut u = u0 + (u1 - u0) * if next > s0 { (x - s0) / (next - s0) } else { 0.0 };
                for _ in 0..8 {
                    let vv = spline_speed(bs, u);
                    if !(vv > 0.0) {
                        break;
                    }
                    let du = (s0 + spline_gauss(bs, u0, u) - x) / vv;
                    u = js::min(u1, js::max(u0, u - du));
                    if du.abs() <= 1e-15 * js::max(1.0, u.abs()) {
                        break;
                    }
                }
                let d1 = sp::derivs_at(bs, u, 1);
                let p = d1.first().copied().unwrap_or([f64::NAN, f64::NAN]);
                let mut d = d1.get(1).copied().unwrap_or([f64::NAN, f64::NAN]);
                if !(js::hypot2(d[0], d[1]) > 1e-12) {
                    let off = if u < (u0 + u1) / 2.0 { 1.0 } else { -1.0 } * (u1 - u0) * 1e-6;
                    let d2 = sp::derivs_at(bs, js::min(u1, js::max(u0, u + off)), 1);
                    d = d2.get(1).copied().unwrap_or([f64::NAN, f64::NAN]);
                }
                (p, unit2(d))
            }
        }
    }
}

/// `curveOf(sk)` → the curve of one unbroken run, or the error words.
#[derive(Clone)]
pub struct CurvePath {
    pub l: f64,
    pub closed: bool,
    segs: Vec<PathSeg>,
    starts: Vec<f64>,
}

impl CurvePath {
    /// `at(s)` → the point and unit tangent in sketch coordinates.
    pub fn at(&self, s: f64) -> ([f64; 2], [f64; 2]) {
        let x = if self.closed {
            let r = s % self.l;
            (r + self.l) % self.l
        } else {
            js::min(self.l, js::max(0.0, s))
        };
        let mut k = self.segs.len().saturating_sub(1);
        while k > 0 && self.starts.get(k).copied().unwrap_or(0.0) > x {
            k -= 1;
        }
        let seg = &self.segs[k];
        let start = self.starts.get(k).copied().unwrap_or(0.0);
        seg.at(js::min(seg.length(), x - start))
    }
}

/// `curveOf(sk)`: the sketch's one run of non-construction curves, or the error words.
pub fn curve_of(sk: &Value) -> Result<CurvePath, String> {
    let chains = tr::chains_of(sk, false)?;
    if chains.is_empty() {
        return Err(t("mw232.path.err_empty", &[]));
    }
    if chains.len() > 1 {
        return Err(t("mw232.path.err_several", &[("n", F::from(chains.len()))]));
    }
    let chain = &chains[0];
    let mut segs: Vec<PathSeg> = Vec::new();
    for s in &chain.segs {
        segs.push(match s.ty.as_str() {
            "line" => line_seg(s),
            "arc" | "circle" => arc_seg(s),
            _ => spline_seg(s),
        });
    }
    let mut starts = Vec::with_capacity(segs.len());
    let mut l = 0.0;
    for s in &segs {
        starts.push(l);
        l += s.length();
    }
    if !(l > 1e-9) {
        return Err(t("mw232.path.err_empty", &[]));
    }
    Ok(CurvePath { l, closed: chain.closed, segs, starts })
}

/// `worldPath(asm, builds, world, ref)`: the sketch's path in assembly coordinates (sketch's normal, world).
pub struct WorldPath {
    pub l: f64,
    pub closed: bool,
    pub n: V3,
    w: M4,
    frame: Frame,
    curve: CurvePath,
}

impl WorldPath {
    /// `at(s)` → the world point and unit tangent.
    pub fn at(&self, s: f64) -> (V3, V3) {
        let (p, tg) = self.curve.at(s);
        let pw = v::apply_mat(&self.w, v::to_world(&self.frame, p[0], p[1]));
        let tw = v::norm(v::apply_dir(&self.w, v::add(v::mul(self.frame.x, tg[0]), v::mul(self.frame.y, tg[1]))));
        (pw, tw)
    }
}

fn m4_of(place: Option<&Value>) -> M4 {
    let a = jv::arr(place);
    let mut m = [f64::NAN; 16];
    for (i, x) in m.iter_mut().enumerate() {
        *x = jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    }
    m
}

fn frame_of(builds: &Value, pid: &str, fid: &str) -> Option<Frame> {
    let f = builds.get(pid)?.get("frames")?.get(fid)?;
    if !jv::truthy(Some(f)) {
        return None;
    }
    Some(Frame::from_json(f))
}

/// `worldPath` with the world matrix supplied by the caller (the `world` map of `placeAll`).
pub fn world_path_lookup(asm: &Value, builds: &Value, get_world: &dyn Fn(&str) -> Option<M4>, r: Option<&Value>) -> Option<WorldPath> {
    let r = r?;
    let inst_id = r.get("inst").and_then(Value::as_str)?;
    let inst = jv::arr(asm.get("instances")).iter().find(|i| i.get("id").and_then(Value::as_str) == Some(inst_id))?;
    let pid = js::str_of(inst.get("part"));
    let pid_str = pid.as_str();
    let part = asm.get("parts")?.get(pid_str)?.get("part")?;
    let sketch_id = r.get("sketch").and_then(Value::as_str)?;
    let f = jv::arr(part.get("features"))
        .iter()
        .find(|x| x.get("id").and_then(Value::as_str) == Some(sketch_id) && jv::is_str(x.get("type"), "sketch"))?;
    let frame = frame_of(builds, pid_str, f.get("id").and_then(Value::as_str)?)?;
    let w = get_world(inst_id).unwrap_or_else(|| m4_of(inst.get("place")));
    let curve = curve_of(f.get("sketch").unwrap_or(&Value::Null)).ok()?;
    let n = v::norm(v::apply_dir(&w, v::cross(frame.x, frame.y)));
    Some(WorldPath { l: curve.l, closed: curve.closed, n, w, frame, curve })
}

/// `worldPath(asm, builds, world, ref)`: null when the sketch, its frame or its curve is missing.
pub fn world_path(asm: &Value, builds: &Value, world: Option<&HashMap<String, M4>>, r: Option<&Value>) -> Option<WorldPath> {
    world_path_lookup(asm, builds, &|id| world.and_then(|m| m.get(id).copied()), r)
}

/// `pathChoices(asm, builds, skip)`: the sketches a path can be, unused ones first.
pub fn path_choices(asm: &Value, builds: &Value, skip: Option<&HashSet<String>>) -> Vec<Value> {
    let empty: HashSet<String> = HashSet::new();
    let skip = skip.unwrap_or(&empty);
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashMap<String, Vec<(String, String, bool)>> = HashMap::new();
    for inst in jv::arr(asm.get("instances")) {
        let iid = js::str_of(inst.get("id"));
        if skip.contains(&iid) || jv::truthy(inst.get("pat")) || jv::truthy(inst.get("mir")) || jv::truthy(inst.get("hs")) {
            continue;
        }
        let pid = js::str_of(inst.get("part"));
        let list: Vec<(String, String, bool)> = match seen.get(&pid) {
            Some(l) => l.clone(),
            None => {
                let mut l: Vec<(String, String, bool)> = Vec::new();
                let part = asm.get("parts").and_then(|p| p.get(&pid)).and_then(|e| e.get("part"));
                if let Some(part) = part {
                    let feats = jv::arr(part.get("features"));
                    for (idx, f) in feats.iter().enumerate() {
                        if !jv::is_str(f.get("type"), "sketch") || jv::truthy(f.get("suppressed")) {
                            continue;
                        }
                        let fid = js::str_of(f.get("id"));
                        let has_frame =
                            builds.get(&pid).and_then(|b| b.get("frames")).and_then(|fr| fr.get(&fid)).is_some_and(|x| jv::truthy(Some(x)));
                        if !has_frame || curve_of(f.get("sketch").unwrap_or(&Value::Null)).is_err() {
                            continue;
                        }
                        let used = feats.iter().enumerate().any(|(j, g)| {
                            j != idx && (jv::strict_eq(g.get("sketch"), f.get("id")) || jv::strict_eq(g.get("profile"), f.get("id")))
                        });
                        l.push((fid, js::string_of(f.get("name")), used));
                    }
                }
                seen.insert(pid.clone(), l.clone());
                l
            }
        };
        for (sketch_id, name, used) in list {
            out.push(jv::obj(vec![
                ("inst", iid.as_str().into()),
                ("sketch", sketch_id.into()),
                ("name", format!("{} · {}", js::string_of(inst.get("name")), name).into()),
                ("used", used.into()),
            ]));
        }
    }
    out.sort_by_key(|v| if jv::truthy(v.get("used")) { 1 } else { 0 });
    out
}

/// `fitCount(L, spacing, closed)`: how many parts fit from the start at that spacing (the one on the start counted).
pub fn fit_count(l: f64, spacing: f64, closed: bool) -> f64 {
    if closed { js::max(1.0, (l / spacing * (1.0 - 1e-12) - 1e-9).ceil()) } else { (l / spacing * (1.0 + 1e-12) + 1e-9).floor() + 1.0 }
}

/// `turnBetween(n, t0, t1)`: the angle in degrees about n that takes tangent t0 to t1.
pub fn turn_between(n: V3, t0: V3, t1: V3) -> f64 {
    js::atan2(v::dot(v::cross(t0, t1), n), v::dot(t0, t1)) * 180.0 / core::f64::consts::PI
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    fn sk_line() -> Value {
        json!({"entities": [{"id": "p1", "type": "point", "x": 0, "y": 0}, {"id": "p2", "type": "point", "x": 10, "y": 0}, {"id": "l1", "type": "line", "p1": "p1", "p2": "p2"}]})
    }
    fn sk_poly() -> Value {
        json!({"entities": [
            {"id": "p1", "type": "point", "x": 0, "y": 0}, {"id": "p2", "type": "point", "x": 10, "y": 0}, {"id": "p3", "type": "point", "x": 10, "y": 5},
            {"id": "l1", "type": "line", "p1": "p1", "p2": "p2"}, {"id": "l2", "type": "line", "p1": "p2", "p2": "p3"}
        ]})
    }
    fn sk_square() -> Value {
        json!({"entities": [
            {"id": "p1", "type": "point", "x": 0, "y": 0}, {"id": "p2", "type": "point", "x": 10, "y": 0},
            {"id": "p3", "type": "point", "x": 10, "y": 10}, {"id": "p4", "type": "point", "x": 0, "y": 10},
            {"id": "l1", "type": "line", "p1": "p1", "p2": "p2"}, {"id": "l2", "type": "line", "p1": "p2", "p2": "p3"},
            {"id": "l3", "type": "line", "p1": "p3", "p2": "p4"}, {"id": "l4", "type": "line", "p1": "p4", "p2": "p1"}
        ]})
    }
    fn sk_circle() -> Value {
        json!({"entities": [{"id": "c", "type": "point", "x": 2, "y": 3}, {"id": "c1", "type": "circle", "c": "c", "r": 4}]})
    }
    fn sk_arc() -> Value {
        json!({"entities": [
            {"id": "c", "type": "point", "x": 0, "y": 0}, {"id": "s", "type": "point", "x": 5, "y": 0}, {"id": "e", "type": "point", "x": 0, "y": 5},
            {"id": "a1", "type": "arc", "c": "c", "s": "s", "e": "e"}
        ]})
    }
    fn sk_arc_line() -> Value {
        json!({"entities": [
            {"id": "c", "type": "point", "x": 0, "y": 0}, {"id": "s", "type": "point", "x": 5, "y": 0}, {"id": "e", "type": "point", "x": 0, "y": 5},
            {"id": "a1", "type": "arc", "c": "c", "s": "s", "e": "e"}, {"id": "l1", "type": "line", "p1": "e", "p2": "s"}
        ]})
    }
    fn sk_spline() -> Value {
        json!({"entities": [
            {"id": "p1", "type": "point", "x": 0, "y": 0}, {"id": "p2", "type": "point", "x": 2, "y": 5},
            {"id": "p3", "type": "point", "x": 8, "y": 5}, {"id": "p4", "type": "point", "x": 10, "y": 0},
            {"id": "s1", "type": "spline", "kind": "control", "deg": 3, "pts": ["p1", "p2", "p3", "p4"], "closed": false}
        ]})
    }
    fn sk_empty() -> Value {
        json!({"entities": [{"id": "p1", "type": "point", "x": 0, "y": 0}]})
    }
    fn sk_two_runs() -> Value {
        json!({"entities": [
            {"id": "p1", "type": "point", "x": 0, "y": 0}, {"id": "p2", "type": "point", "x": 5, "y": 0},
            {"id": "p3", "type": "point", "x": 0, "y": 5}, {"id": "p4", "type": "point", "x": 5, "y": 5},
            {"id": "l1", "type": "line", "p1": "p1", "p2": "p2"}, {"id": "l2", "type": "line", "p1": "p3", "p2": "p4"}
        ]})
    }
    fn sk_zero() -> Value {
        json!({"entities": [{"id": "p1", "type": "point", "x": 1, "y": 1}, {"id": "p2", "type": "point", "x": 1, "y": 1}, {"id": "l1", "type": "line", "p1": "p1", "p2": "p2"}]})
    }

    fn sample_curve(sk: &Value, ss: &[f64]) -> Value {
        match curve_of(sk) {
            Err(e) => jv::obj(vec![("error", e.into())]),
            Ok(c) => {
                let samples: Vec<Value> = ss
                    .iter()
                    .map(|&s| {
                        let (p, tg) = c.at(s);
                        jv::obj(vec![("s", jv::num(s)), ("p", jv::nums(&p)), ("t", jv::nums(&tg))])
                    })
                    .collect();
                jv::obj(vec![("L", jv::num(c.l)), ("closed", c.closed.into()), ("samples", Value::Array(samples))])
            }
        }
    }

    const IDENT: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    fn tr(x: f64, y: f64, z: f64) -> M4 {
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
    }
    fn rot_z90(x: f64, y: f64, z: f64) -> M4 {
        [0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
    }
    fn frame(o: [f64; 3]) -> Value {
        json!({"o": o, "x": [1, 0, 0], "y": [0, 1, 0], "n": [0, 0, 1]})
    }

    #[test]
    fn path_matches_the_js_under_node() {
        // the hashes of `node tests/asm_path_oracle.mjs <js-apps>/partcraft/app/asm-path.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let samples = [-2.0, 0.0, 0.5, 3.5, 10.0, 15.0, 20.0];
        let curves = Value::Array(vec![
            sample_curve(&sk_line(), &samples),
            sample_curve(&sk_poly(), &samples),
            sample_curve(&sk_square(), &samples),
            sample_curve(&sk_circle(), &samples),
            sample_curve(&sk_arc(), &samples),
            sample_curve(&sk_arc_line(), &samples),
            sample_curve(&sk_spline(), &[-1.0, 0.0, 0.25, 0.5, 0.75, 1.0, 1.5]),
        ]);
        check("curves", &curves, "9b5a0e57c1895be9");
        let errors = Value::Array(vec![
            curve_of(&sk_empty()).err().unwrap_or_default().into(),
            curve_of(&sk_two_runs()).err().unwrap_or_default().into(),
            curve_of(&sk_zero()).err().unwrap_or_default().into(),
        ]);
        check("errors", &errors, "811e8958b68361c2");

        let asm_wp = json!({
            "parts": {
                "p1": {"name": "Bracket", "part": {"features": [{"id": "f1", "name": "Sketch1", "type": "sketch", "sketch": sk_poly()}] }},
                "p2": {"name": "Plain", "part": {"features": [{"id": "f2", "name": "Sketch2", "type": "sketch", "sketch": sk_circle()}] }}
            },
            "instances": [
                {"id": "i1", "part": "p1", "name": "Bracket<1>", "place": jv::nums(&IDENT)},
                {"id": "i2", "part": "p2", "name": "Plain<1>", "place": jv::nums(&tr(20.0, 0.0, 0.0))}
            ]
        });
        let builds_wp = json!({
            "p1": {"frames": {"f1": frame([1.0, 2.0, 3.0])}},
            "p2": {"frames": {"f2": frame([0.0, 0.0, 0.0])}}
        });
        let builds_empty = json!({});
        let world_wp: HashMap<String, M4> = HashMap::from([("i1".to_string(), rot_z90(5.0, 6.0, 7.0))]);
        let sample_wp = |asm: &Value, builds: &Value, world: Option<&HashMap<String, M4>>, r: Option<Value>, ss: &[f64]| -> Value {
            match world_path(asm, builds, world, r.as_ref()) {
                None => Value::Null,
                Some(w) => {
                    let samples: Vec<Value> = ss
                        .iter()
                        .map(|&s| {
                            let (p, tg) = w.at(s);
                            jv::obj(vec![("s", jv::num(s)), ("p", jv::nums(&p)), ("t", jv::nums(&tg))])
                        })
                        .collect();
                    jv::obj(vec![
                        ("L", jv::num(w.l)),
                        ("closed", w.closed.into()),
                        ("n", jv::nums(&w.n)),
                        ("samples", Value::Array(samples)),
                    ])
                }
            }
        };
        let wp_cases = Value::Array(vec![
            sample_wp(
                &asm_wp,
                &builds_wp,
                Some(&world_wp),
                Some(json!({"inst": "i1", "sketch": "f1"})),
                &[-1.0, 0.0, 2.5, 7.0, 15.0, 20.0],
            ),
            sample_wp(
                &asm_wp,
                &builds_wp,
                None,
                Some(json!({"inst": "i2", "sketch": "f2"})),
                &[0.0, std::f64::consts::PI, 2.0 * std::f64::consts::PI, 25.0],
            ),
            sample_wp(&asm_wp, &builds_wp, Some(&world_wp), Some(json!({"inst": "i2", "sketch": "f2"})), &[0.0, 3.0]),
            sample_wp(&asm_wp, &builds_wp, Some(&world_wp), Some(json!({"inst": "i1", "sketch": "f2"})), &[0.0]),
            sample_wp(&asm_wp, &builds_wp, Some(&world_wp), Some(json!({"inst": "i9", "sketch": "f1"})), &[0.0]),
            sample_wp(&asm_wp, &builds_empty, Some(&world_wp), Some(json!({"inst": "i1", "sketch": "f1"})), &[0.0]),
            sample_wp(&asm_wp, &builds_wp, Some(&world_wp), None, &[0.0]),
        ]);
        check("worldPath", &wp_cases, "52c4f7c34df7a095");
        let nulls = Value::Array(vec![
            sample_wp(&asm_wp, &builds_empty, Some(&world_wp), Some(json!({"inst": "i1", "sketch": "f1"})), &[0.0]),
            sample_wp(&asm_wp, &builds_wp, Some(&world_wp), Some(json!({"inst": "i9", "sketch": "f1"})), &[0.0]),
            sample_wp(&asm_wp, &builds_wp, Some(&world_wp), None, &[0.0]),
        ]);
        check("worldPathNulls", &nulls, "e4b23d23384a3e78");

        let asm_pc = json!({
            "parts": {
                "p1": {"name": "Bracket", "part": {"features": [
                    {"id": "f1", "name": "Sketch1", "type": "sketch", "sketch": sk_poly()},
                    {"id": "f2", "name": "Sketch2", "type": "sketch", "sketch": sk_square()},
                    {"id": "f3", "name": "Sketch3", "type": "sketch", "sketch": sk_circle()},
                    {"id": "f4", "name": "Sketch4", "type": "sketch", "sketch": sk_line(), "suppressed": true},
                    {"id": "f5", "name": "Sketch5", "type": "sketch", "sketch": sk_two_runs()},
                    {"id": "f6", "name": "Sketch6", "type": "sketch", "sketch": sk_line()},
                    {"id": "g1", "name": "Extrude1", "type": "extrude", "profile": "f1"}
                ]}},
                "p2": {"name": "Plain", "part": {"features": [{"id": "f7", "name": "Sketch7", "type": "sketch", "sketch": sk_arc()}] }}
            },
            "instances": [
                {"id": "i1", "part": "p1", "name": "Bracket<1>", "place": jv::nums(&IDENT)},
                {"id": "i2", "part": "p2", "name": "Plain<1>", "place": jv::nums(&IDENT), "pat": "a1"},
                {"id": "i3", "part": "p2", "name": "Plain<2>", "place": jv::nums(&IDENT)}
            ]
        });
        let builds_pc = json!({
            "p1": {"frames": {"f1": frame([0.0, 0.0, 0.0]), "f2": frame([0.0, 0.0, 0.0]), "f3": frame([0.0, 0.0, 0.0]), "f4": frame([0.0, 0.0, 0.0]), "f5": frame([0.0, 0.0, 0.0])}},
            "p2": {"frames": {"f7": frame([0.0, 0.0, 0.0])}}
        });
        check("pathChoices", &Value::Array(path_choices(&asm_pc, &builds_pc, None)), "090cbb9fe5efc171");
        let skip: HashSet<String> = HashSet::from(["i3".to_string()]);
        check("pathChoicesSkip", &Value::Array(path_choices(&asm_pc, &builds_pc, Some(&skip))), "b4cfa9980028b017");
        check("pathChoicesNullBuild", &Value::Array(path_choices(&asm_pc, &Value::Null, None)), "09612b07b5ecb5a5");

        let fits = Value::Array(vec![
            jv::num(fit_count(100.0, 10.0, false)),
            jv::num(fit_count(100.0, 10.0, true)),
            jv::num(fit_count(100.0, 7.0, false)),
            jv::num(fit_count(100.0, 7.0, true)),
            jv::num(fit_count(0.0, 5.0, false)),
            jv::num(fit_count(0.0, 5.0, true)),
            jv::num(fit_count(50.0, 50.0, false)),
            jv::num(fit_count(50.0, 50.0, true)),
        ]);
        check("fitCount", &fits, "55f89874ec6e4f9b");
        let turns = Value::Array(vec![
            jv::num(turn_between([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0])),
            jv::num(turn_between([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0])),
            jv::num(turn_between([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0])),
            jv::num(turn_between([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0])),
            jv::num(turn_between([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0])),
        ]);
        check("turnBetween", &turns, "960045dd4cb58253");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
