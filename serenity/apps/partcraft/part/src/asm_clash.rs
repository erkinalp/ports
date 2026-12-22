//! asm-clearance.js — the Clash check's geometry (0.14 MW.174; DOM-free): `closestPoints` (the two closest points of
//! two placed parts, by the BVH of bvh.js, manifold-3d's minGap distance), `checkClearance` (interference with
//! touching faces, then each pair nearer than its gap), `viewClearance` (the clash filter), `clashPoints` (where each
//! result is) and the CSV `csvText`.

use crate::i18n::t;
use crate::js;
use crate::jv;
use crate::kernel_asm::{SolidBuild, interference};
use crate::measure::{point_tri, seg_seg};
use crate::vec::{self as v, M4, V3};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

pub const TOUCH_TOL: f64 = 1e-3;

fn pair_key(a: &str, b: &str) -> String {
    if js::cmp16(a, b) == Ordering::Less { format!("{a}|{b}") } else { format!("{b}|{a}") }
}

// ---------------------------------------------------------------- bvh.js (PortCraft's BoxTree, the walk it takes)

const LEAF: usize = 6;

pub(crate) struct BTree {
    n: usize,
    boxes: Vec<f64>,
    idx: Vec<usize>,
    nb: Vec<[f64; 6]>,
    kid: Vec<(i64, i64)>,
    min: Option<[f64; 3]>,
    max: Option<[f64; 3]>,
}

fn bvh_select(idx: &mut [usize], cen: &[f64], ax: usize, lo: isize, hi: isize, k: isize) {
    let key = |i: isize, idx: &[usize]| -> f64 {
        let ii = idx.get(i as usize).copied().unwrap_or(0);
        cen.get(ii * 3 + ax).copied().unwrap_or(f64::NAN)
    };
    let (mut lo, mut hi) = (lo, hi);
    while hi > lo {
        let pv = key((lo + hi) >> 1, idx);
        let mut i = lo;
        let mut j = hi;
        while i <= j {
            while key(i, idx) < pv {
                i += 1;
            }
            while key(j, idx) > pv {
                j -= 1;
            }
            if i <= j {
                idx.swap(i as usize, j as usize);
                i += 1;
                j -= 1;
            }
        }
        if k <= j {
            hi = j;
        } else if k >= i {
            lo = i;
        } else {
            return;
        }
    }
}

fn bvh_build(bt: &mut BTree, lo: usize, hi: usize, cen: &[f64]) -> usize {
    let id = bt.node();
    let (mut x0, mut y0, mut z0) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let (mut x1, mut y1, mut z1) = (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for k in lo..hi {
        let o = bt.idx.get(k).copied().unwrap_or(0) * 6;
        let g = |i: usize| bt.boxes.get(i).copied().unwrap_or(f64::NAN);
        if g(o) < x0 {
            x0 = g(o);
        }
        if g(o + 1) < y0 {
            y0 = g(o + 1);
        }
        if g(o + 2) < z0 {
            z0 = g(o + 2);
        }
        if g(o + 3) > x1 {
            x1 = g(o + 3);
        }
        if g(o + 4) > y1 {
            y1 = g(o + 4);
        }
        if g(o + 5) > z1 {
            z1 = g(o + 5);
        }
    }
    bt.nb[id] = [x0, y0, z0, x1, y1, z1];
    if hi - lo <= LEAF {
        bt.kid[id] = (-1 - lo as i64, (hi - lo) as i64);
        return id;
    }
    let mut c0 = [f64::INFINITY; 3];
    let mut c1 = [f64::NEG_INFINITY; 3];
    for k in lo..hi {
        let base = bt.idx.get(k).copied().unwrap_or(0) * 3;
        for a in 0..3 {
            let x = cen.get(base + a).copied().unwrap_or(f64::NAN);
            if x < c0[a] {
                c0[a] = x;
            }
            if x > c1[a] {
                c1[a] = x;
            }
        }
    }
    let d0 = c1[0] - c0[0];
    let d1 = c1[1] - c0[1];
    let d2 = c1[2] - c0[2];
    let ax = if d0 >= d1 && d0 >= d2 {
        0
    } else if d1 >= d2 {
        1
    } else {
        2
    };
    let mid = (lo + hi) >> 1;
    bvh_select(&mut bt.idx, cen, ax, lo as isize, (hi - 1) as isize, mid as isize);
    let l = bvh_build(bt, lo, mid, cen);
    let r = bvh_build(bt, mid, hi, cen);
    bt.kid[id] = (l as i64, r as i64);
    id
}

impl BTree {
    pub(crate) fn new(boxes: Vec<f64>) -> BTree {
        let n = boxes.len() / 6;
        let idx: Vec<usize> = (0..n).collect();
        let mut cen = vec![0.0; n * 3];
        for i in 0..n {
            for k in 0..3 {
                let lo = boxes.get(i * 6 + k).copied().unwrap_or(f64::NAN);
                let hi = boxes.get(i * 6 + 3 + k).copied().unwrap_or(f64::NAN);
                cen[i * 3 + k] = (lo + hi) / 2.0;
            }
        }
        let mut bt = BTree { n, boxes, idx, nb: Vec::new(), kid: Vec::new(), min: None, max: None };
        if n > 0 {
            bvh_build(&mut bt, 0, n, &cen);
            let b = bt.nb[0];
            bt.min = Some([b[0], b[1], b[2]]);
            bt.max = Some([b[3], b[4], b[5]]);
        } else {
            bt.node();
        }
        bt
    }
    fn node(&mut self) -> usize {
        self.nb.push([0.0; 6]);
        self.kid.push((0, 0));
        self.nb.len() - 1
    }
    fn walk(&self, mut test: impl FnMut(&[f64; 3], &[f64; 3]) -> bool, mut cb: impl FnMut(usize) -> bool) -> bool {
        if self.n == 0 {
            return false;
        }
        let mut stack: Vec<usize> = vec![0];
        while let Some(id) = stack.pop() {
            let b = self.nb.get(id).copied().unwrap_or([0.0; 6]);
            let lo = [b[0], b[1], b[2]];
            let hi = [b[3], b[4], b[5]];
            if !test(&lo, &hi) {
                continue;
            }
            let (a, c) = self.kid.get(id).copied().unwrap_or((0, 0));
            if a < 0 {
                let s = usize::try_from(-1 - a).unwrap_or(0);
                let cnt = usize::try_from(c).unwrap_or(0);
                for k in s..s.saturating_add(cnt) {
                    let Some(&i) = self.idx.get(k) else { continue };
                    let q = i * 6;
                    let g = |x: usize| self.boxes.get(x).copied().unwrap_or(f64::NAN);
                    let lo = [g(q), g(q + 1), g(q + 2)];
                    let hi = [g(q + 3), g(q + 4), g(q + 5)];
                    if test(&lo, &hi) && cb(i) {
                        return true;
                    }
                }
            } else {
                stack.push(usize::try_from(c).unwrap_or(0));
                stack.push(usize::try_from(a).unwrap_or(0));
            }
        }
        false
    }
    pub(crate) fn find_box(&self, min: [f64; 3], max: [f64; 3], cb: impl FnMut(usize) -> bool) -> bool {
        self.walk(
            |lo, hi| lo[0] <= max[0] && hi[0] >= min[0] && lo[1] <= max[1] && hi[1] >= min[1] && lo[2] <= max[2] && hi[2] >= min[2],
            cb,
        )
    }
}

// ---------------------------------------------------------------- closest points

struct Facets {
    tris: Vec<[V3; 3]>,
    boxes: Vec<f64>,
}

fn facets(build: &Value, w: &M4) -> Option<Facets> {
    let mesh = build.get("mesh").filter(|m| jv::truthy(Some(*m)))?;
    let p: Vec<f64> = jv::arr(mesh.get("positions")).iter().map(|x| jv::as_num(Some(x)).unwrap_or(f64::NAN)).collect();
    let ind: Vec<usize> = jv::arr(mesh.get("indices")).iter().map(|x| jv::as_num(Some(x)).unwrap_or(0.0) as usize).collect();
    let nv = p.len() / 3;
    let mut cache: Vec<Option<V3>> = vec![None; nv];
    let mut tris: Vec<[V3; 3]> = Vec::new();
    let mut boxes: Vec<f64> = Vec::with_capacity(ind.len() * 2);
    let mut k = 0usize;
    while k * 3 + 2 < ind.len() {
        let mut tri = [[0.0f64; 3]; 3];
        for t in 0..3 {
            let vi = ind[k * 3 + t];
            let pt = match cache.get(vi).copied().flatten() {
                Some(pt) => pt,
                None => {
                    let g = |i: usize| p.get(i).copied().unwrap_or(f64::NAN);
                    // fround: what the solid was made from
                    let q = [(g(3 * vi) as f32) as f64, (g(3 * vi + 1) as f32) as f64, (g(3 * vi + 2) as f32) as f64];
                    let pt = v::apply_mat(w, q);
                    if vi < cache.len() {
                        cache[vi] = Some(pt);
                    }
                    pt
                }
            };
            tri[t] = pt;
        }
        tris.push(tri);
        for c in 0..3 {
            boxes.push(js::min_of([tri[0][c], tri[1][c], tri[2][c]]));
        }
        for c in 0..3 {
            boxes.push(js::max_of([tri[0][c], tri[1][c], tri[2][c]]));
        }
        k += 1;
    }
    Some(Facets { tris, boxes })
}

/// `closestPoints(buildA, WA, buildB, WB, d)`: the two closest points (within `d` expected), or null.
pub fn closest_points(build_a: &Value, wa: &M4, build_b: &Value, wb: &M4, d: f64) -> Value {
    let (Some(a1), Some(b1)) = (facets(build_a, wa), facets(build_b, wb)) else { return Value::Null };
    let slack = 1e-5 + d * 1e-6;
    let tree_b = BTree::new(b1.boxes.clone());
    let (Some(tmin), Some(tmax)) = (tree_b.min, tree_b.max) else { return Value::Null };
    if a1.tris.is_empty() {
        return Value::Null;
    }
    let mut best = f64::INFINITY;
    let mut pa: Option<V3> = None;
    let mut pb: Option<V3> = None;
    let thresh = (d + 1e-7) * (d + 1e-7);
    let mut reach = d + slack;
    while pa.is_none() && reach < 1e9 {
        for i in 0..a1.tris.len() {
            if best <= thresh {
                break;
            }
            let o = 6 * i;
            let lo = [a1.boxes[o] - reach, a1.boxes[o + 1] - reach, a1.boxes[o + 2] - reach];
            let hi = [a1.boxes[o + 3] + reach, a1.boxes[o + 4] + reach, a1.boxes[o + 5] + reach];
            if (0..3).any(|c| hi[c] < tmin[c] || lo[c] > tmax[c]) {
                continue;
            }
            let ta = a1.tris[i];
            tree_b.find_box(lo, hi, |j| {
                let tb = b1.tris[j];
                let mut take = |p: V3, q: V3| {
                    let x = p[0] - q[0];
                    let y = p[1] - q[1];
                    let z = p[2] - q[2];
                    let vv = x * x + y * y + z * z;
                    if vv < best {
                        best = vv;
                        pa = Some(p);
                        pb = Some(q);
                    }
                };
                for k in 0..3 {
                    take(ta[k], point_tri(ta[k], &tb));
                    take(point_tri(tb[k], &ta), tb[k]);
                }
                for k in 0..3 {
                    for m in 0..3 {
                        let [p, q] = seg_seg(&[ta[k], ta[(k + 1) % 3]], &[tb[m], tb[(m + 1) % 3]]);
                        take(p, q);
                    }
                }
                best <= thresh
            });
        }
        reach = reach * 4.0 + 0.01;
    }
    match (pa, pb) {
        (Some(pa), Some(pb)) => jv::obj(vec![("distance", jv::num(best.sqrt())), ("pointA", jv::nums(&pa)), ("pointB", jv::nums(&pb))]),
        _ => Value::Null,
    }
}

// ---------------------------------------------------------------- solids

fn manifold_of(build: &Value, w: &M4) -> Option<cc_manifold::Manifold> {
    let mesh = build.get("mesh").filter(|m| jv::truthy(Some(*m)))?;
    let positions: Vec<f32> = jv::arr(mesh.get("positions")).iter().map(|x| jv::as_num(Some(x)).unwrap_or(0.0) as f32).collect();
    let tri_verts: Vec<u32> = jv::arr(mesh.get("indices")).iter().map(|x| jv::as_num(Some(x)).unwrap_or(0.0) as u32).collect();
    let mut m = cc_manifold::Mesh::new(3, positions, tri_verts);
    m.merge();
    cc_manifold::Manifold::from_mesh(&m).ok().map(|man| man.transform_mat4(w))
}

fn box_gap(a: ([f64; 3], [f64; 3]), b: ([f64; 3], [f64; 3])) -> f64 {
    let c = |k: usize| js::max_of([0.0, a.0[k] - b.1[k], b.0[k] - a.1[k]]);
    js::hypot3(c(0), c(1), c(2))
}

fn wget(world: &[(String, M4)], id: &str) -> Option<M4> {
    world.iter().find(|(k, _)| k == id).map(|(_, m)| *m)
}

fn instances_by_id(asm: &Value) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for i in jv::arr(asm.get("instances")) {
        out.insert(js::str_of(i.get("id")), js::str_of(i.get("part")));
    }
    out
}

fn build_solids(asm: &Value, builds: &Value, world: &[(String, M4)], ids: &HashSet<String>) -> HashMap<String, cc_manifold::Manifold> {
    let mut solids: HashMap<String, cc_manifold::Manifold> = HashMap::new();
    for i in jv::arr(asm.get("instances")) {
        let id = js::str_of(i.get("id"));
        if !ids.contains(&id) {
            continue;
        }
        let pid = js::str_of(i.get("part"));
        let Some(b) = builds.get(&pid) else { continue };
        let Some(w) = wget(world, &id) else { continue };
        if let Some(m) = manifold_of(b, &w) {
            solids.insert(id, m);
        }
    }
    solids
}

// ---------------------------------------------------------------- the check

/// `checkClearance(asm, builds, world, M, { gap, pairs, boxCheck, only })` → `{ rows, touching, checked, skipped }`.
/// `builds` is the JSON object `{ <pid>: build }` (each with its `mesh`); `world` is the placement map.
pub fn check_clearance(asm: &Value, builds: &Value, world: &[(String, M4)], opts: Option<&Value>) -> Result<Value, String> {
    let opts = opts.filter(|o| o.is_object());
    let get = |k: &str| opts.and_then(|o| o.get(k));
    let pairs_v = get("pairs").filter(|p| jv::truthy(Some(*p)));
    let mut want: Vec<(String, String, f64)> = Vec::new();
    if let Some(pairs) = pairs_v {
        for p in jv::arr(Some(pairs)) {
            want.push((js::str_of(p.get("a")), js::str_of(p.get("b")), jv::as_num(p.get("gap")).unwrap_or(f64::NAN)));
        }
    } else {
        let gap = jv::as_num(get("gap")).unwrap_or(f64::NAN);
        let only: Option<HashSet<String>> =
            get("only").filter(|v| jv::truthy(Some(*v))).map(|v| jv::arr(Some(v)).iter().map(|x| js::string_of(Some(x))).collect());
        let insts = jv::arr(asm.get("instances"));
        for x in 0..insts.len() {
            for y in x.saturating_add(1)..insts.len() {
                if let Some(only) = &only {
                    let ix = js::str_of(insts[x].get("id"));
                    let iy = js::str_of(insts[y].get("id"));
                    if !(only.contains(&ix) && only.contains(&iy)) {
                        continue;
                    }
                }
                want.push((js::str_of(insts[x].get("id")), js::str_of(insts[y].get("id")), gap));
            }
        }
    }
    let mut ids_order: Vec<String> = Vec::new();
    let mut ids: HashSet<String> = HashSet::new();
    for (a, b, _) in &want {
        for id in [a, b] {
            if ids.insert(id.clone()) {
                ids_order.push(id.clone());
            }
        }
    }
    let by_id = instances_by_id(asm);
    let solid = |id: &str| -> bool {
        let Some(pid) = by_id.get(id) else { return false };
        let has_mesh = builds.get(pid).and_then(|b| b.get("mesh")).is_some_and(|m| jv::truthy(Some(m)));
        has_mesh && wget(world, id).is_some()
    };
    let skipped: Vec<Value> = ids_order.iter().filter(|id| !solid(id)).map(|id| Value::String(id.clone())).collect();
    let asked: HashSet<String> = want.iter().map(|(a, b, _)| pair_key(a, b)).collect();

    // the touching faces: interference with its touch tolerance, over the instances asked about that are solids
    let mut filtered = asm.clone();
    if let Some(o) = filtered.as_object_mut()
        && asm.get("instances").is_some()
    {
        let f: Vec<Value> = jv::arr(asm.get("instances"))
            .iter()
            .filter(|i| {
                let id = js::str_of(i.get("id"));
                ids.contains(&id) && solid(&id)
            })
            .cloned()
            .collect();
        o.insert("instances".into(), Value::Array(f));
    }
    let sbuilds: Vec<(String, SolidBuild)> =
        builds.as_object().map(|o| o.iter().map(|(k, b)| (k.clone(), SolidBuild::from_json(b))).collect()).unwrap_or_default();
    let touching: Vec<Value> = interference(&filtered, &sbuilds, world, 1e-6, true, TOUCH_TOL)?
        .into_iter()
        .filter(|c| asked.contains(&pair_key(&js::str_of(c.get("a")), &js::str_of(c.get("b")))))
        .collect();
    let clash: HashSet<String> = touching.iter().map(|c| pair_key(&js::str_of(c.get("a")), &js::str_of(c.get("b")))).collect();
    let solids = build_solids(asm, builds, world, &ids);
    let box_check = get("boxCheck").map_or(true, |v| jv::truthy(Some(v)));
    let mut boxes: HashMap<String, ([f64; 3], [f64; 3])> = HashMap::new();
    for (id, m) in &solids {
        boxes.insert(id.clone(), m.bounding_box());
    }
    let mut checked = 0usize;
    let mut rows: Vec<Value> = Vec::new();
    for (a, b, g) in &want {
        let (Some(sa), Some(sb)) = (solids.get(a), solids.get(b)) else { continue };
        checked += 1;
        if clash.contains(&pair_key(a, b)) {
            continue;
        }
        if box_check
            && let (Some(ba), Some(bb)) = (boxes.get(a), boxes.get(b))
            && box_gap(*ba, *bb) >= *g
        {
            continue;
        }
        let d = sa.min_gap(sb, *g); // answers g when nothing is nearer
        if !(d > TOUCH_TOL && d < *g - 1e-9) {
            continue;
        }
        let (Some(wa), Some(wb)) = (wget(world, a), wget(world, b)) else { continue };
        let pa = by_id.get(a).and_then(|p| builds.get(p));
        let pb = by_id.get(b).and_then(|p| builds.get(p));
        let c = match (pa, pb) {
            (Some(pa), Some(pb)) => closest_points(pa, &wa, pb, &wb, d),
            _ => Value::Null,
        };
        let pt = |k: &str| c.get(k).filter(|x| jv::truthy(Some(*x))).cloned().unwrap_or(Value::Null);
        rows.push(jv::obj(vec![
            ("a", a.clone().into()),
            ("b", b.clone().into()),
            ("distance", jv::num(d)),
            ("pointA", pt("pointA")),
            ("pointB", pt("pointB")),
            ("gap", jv::num(*g)),
        ]));
    }
    rows.sort_by(|p, q| {
        let pd = jv::n(p, "distance");
        let qd = jv::n(q, "distance");
        pd.partial_cmp(&qd).unwrap_or(Ordering::Equal)
    });
    Ok(jv::obj(vec![
        ("rows", Value::Array(rows)),
        ("touching", Value::Array(touching)),
        ("checked", jv::unum(checked)),
        ("skipped", Value::Array(skipped)),
    ]))
}

/// `viewClearance(asm, result)`: the rows and clashes the clash filter shows; `hidden` counts what it left out.
pub fn view_clearance(asm: &Value, result: &Value) -> Value {
    let mut hidden_pairs: HashSet<String> = HashSet::new();
    if let Some(f) = asm.get("clashFilter").filter(|x| jv::truthy(Some(*x))) {
        for p in jv::arr(f.get("pairs")) {
            let a = js::str_of(p.get(0));
            let b = js::str_of(p.get(1));
            hidden_pairs.insert(pair_key(&a, &b));
        }
    }
    let all_rows = jv::arr(result.get("rows"));
    let rows: Vec<Value> =
        all_rows.iter().filter(|r| !hidden_pairs.contains(&pair_key(&js::str_of(r.get("a")), &js::str_of(r.get("b"))))).cloned().collect();
    let touching_all: Vec<Value> = jv::arr(result.get("touching")).to_vec();
    let (shown, hidden) = crate::asm::filter_clashes(asm, &touching_all);
    let hidden_count = all_rows.len().saturating_sub(rows.len()) + hidden.len();
    jv::obj(vec![("rows", Value::Array(rows)), ("touching", Value::Array(shown)), ("hidden", jv::unum(hidden_count))])
}

/// `clashPoints(asm, builds, world, M, list)`: where each Clash result is (the middle of the shared box, or for a
/// touching pair a point where the faces touch) → the list with `at`.
pub fn clash_points(asm: &Value, builds: &Value, world: &[(String, M4)], list: &[Value]) -> Value {
    let by_id = instances_by_id(asm);
    let ids: HashSet<String> = list.iter().flat_map(|c| [js::str_of(c.get("a")), js::str_of(c.get("b"))]).collect();
    let solids = build_solids(asm, builds, world, &ids);
    let mut out: Vec<Value> = Vec::new();
    for c in list {
        let a = js::str_of(c.get("a"));
        let b = js::str_of(c.get("b"));
        let kind = js::str_of(c.get("kind"));
        let at: Value = match (solids.get(&a), solids.get(&b)) {
            (Some(sa), Some(sb)) => {
                if kind == "touch" {
                    let gap = sa.min_gap(sb, 2.0 * TOUCH_TOL);
                    let (Some(wa), Some(wb)) = (wget(world, &a), wget(world, &b)) else {
                        let mut item = c.clone();
                        if let Some(o) = item.as_object_mut() {
                            o.insert("at".into(), Value::Null);
                        }
                        out.push(item);
                        continue;
                    };
                    let pa = by_id.get(&a).and_then(|p| builds.get(p)).cloned().unwrap_or(Value::Null);
                    let pb = by_id.get(&b).and_then(|p| builds.get(p)).cloned().unwrap_or(Value::Null);
                    let cp = closest_points(&pa, &wa, &pb, &wb, gap);
                    cp.get("pointA").cloned().unwrap_or(Value::Null)
                } else {
                    let inter = sa.intersect(sb);
                    let (lo, hi) = inter.bounding_box();
                    Value::Array(vec![jv::num((lo[0] + hi[0]) / 2.0), jv::num((lo[1] + hi[1]) / 2.0), jv::num((lo[2] + hi[2]) / 2.0)])
                }
            }
            _ => Value::Null,
        };
        let mut item = c.clone();
        if let Some(o) = item.as_object_mut() {
            o.insert("at".into(), at);
        }
        out.push(item);
    }
    Value::Array(out)
}

// ---------------------------------------------------------------- files

fn csv_cell_str(s: &str) -> String {
    let mut out = s.to_string();
    if out.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        out.insert(0, '\'');
    }
    if out.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", out.replace('"', "\"\"")) } else { out }
}

fn n6(v: Option<&Value>) -> String {
    let Some(x) = jv::as_num(v).filter(|x| x.is_finite()) else { return String::new() };
    let fixed = js::to_fixed(x, 6);
    let n = cc_cad::js::str_to_number(&fixed);
    let out = if n.is_nan() || n == 0.0 { 0.0 } else { n };
    js::num_str(out)
}

/// `csvText(rows, instName)`: the clearance / clash CSV (UTF-8 BOM, CRLF); numbers plain and never through a cell.
pub fn csv_text(rows: &Value, inst_name: Option<&dyn Fn(&str) -> String>) -> String {
    let cell = |s: &str| csv_cell_str(s);
    let head: Vec<String> =
        ["a", "b", "kind", "value", "x", "y", "z"].iter().map(|k| cell(&t(&format!("asm.clear.csv.{k}"), &[]))).collect();
    let mut lines: Vec<String> = vec![head.join(",")];
    let name = |id: Value| -> String {
        let s = js::string_of(Some(&id));
        match inst_name {
            Some(f) => f(&s),
            None => s,
        }
    };
    for r in jv::arr(Some(rows)) {
        let kind = js::str_of(r.get("kind"));
        let kind_text =
            if kind == "clearance" { t("asm.clear.csv.kind_clearance", &[]) } else { t(&format!("asm.clash.kind.{kind}"), &[]) };
        let at = r.get("at");
        let cells = vec![
            cell(&name(r.get("a").cloned().unwrap_or(Value::Null))),
            cell(&name(r.get("b").cloned().unwrap_or(Value::Null))),
            cell(&kind_text),
            n6(r.get("value")),
            n6(at.and_then(|a| a.get(0))),
            n6(at.and_then(|a| a.get(1))),
            n6(at.and_then(|a| a.get(2))),
        ];
        lines.push(cells.join(","));
    }
    format!("\u{feff}{}\r\n", lines.join("\r\n"))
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

    const CUBE_POS: [f64; 24] =
        [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0];
    const CUBE_IDX: [f64; 36] = [
        0.0, 2.0, 1.0, 0.0, 3.0, 2.0, 4.0, 5.0, 6.0, 4.0, 6.0, 7.0, 0.0, 1.0, 5.0, 0.0, 5.0, 4.0, 1.0, 2.0, 6.0, 1.0, 6.0, 5.0, 2.0, 3.0,
        7.0, 2.0, 7.0, 6.0, 3.0, 0.0, 4.0, 3.0, 4.0, 7.0,
    ];
    const IDENT: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

    fn cube(w: f64, d: f64, h: f64, x: f64, y: f64, z: f64) -> Value {
        let pos: Vec<f64> = CUBE_POS
            .iter()
            .enumerate()
            .map(|(i, v)| match i % 3 {
                0 => v * w + x,
                1 => v * d + y,
                _ => v * h + z,
            })
            .collect();
        let idx: Vec<Value> = CUBE_IDX.iter().map(|x| jv::unum(*x as usize)).collect();
        jv::obj(vec![("mesh", jv::obj(vec![("positions", jv::nums(&pos)), ("indices", Value::Array(idx))]))])
    }

    fn tetra() -> Value {
        json!({"mesh": {"positions": [0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0, 2], "indices": [0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3]}})
    }
    fn tr(x: f64, y: f64, z: f64) -> M4 {
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
    }
    fn rot_z90(x: f64, y: f64, z: f64) -> M4 {
        [0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
    }
    fn inst(id: &str, part: &str, m: M4) -> Value {
        jv::obj(vec![("id", id.into()), ("part", part.into()), ("name", id.into()), ("place", jv::nums(&m))])
    }

    #[test]
    fn clash_matches_the_js_under_node() {
        // the hashes of `node tests/asm_clash_oracle.mjs <js-apps>/partcraft/app/asm-clearance.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        check("touchTol", &jv::num(TOUCH_TOL), "bb3272b0e73bb6ae");

        let a = cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0);
        let b = cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0);
        let c = cube(10.0, 10.0, 10.0, 0.1, 0.2, 0.3);
        let closest = Value::Array(vec![
            closest_points(&a, &IDENT, &b, &tr(15.0, 0.0, 0.0), 0.0),
            closest_points(&a, &IDENT, &b, &tr(14.5, 3.0, 2.0), 0.0),
            closest_points(&a, &IDENT, &b, &tr(12.0, 0.0, 0.0), 2.0),
            closest_points(&a, &IDENT, &tetra(), &tr(0.0, 0.0, 6.0), 0.0),
            closest_points(&a, &IDENT, &b, &rot_z90(15.0, 0.0, 0.0), 0.0),
            closest_points(&c, &tr(1.0, 2.0, 3.0), &b, &tr(20.0, 2.0, 3.0), 0.0),
            closest_points(&a, &IDENT, &b, &tr(5.0, 0.0, 0.0), 0.0),
            closest_points(&json!({}), &IDENT, &b, &IDENT, 0.0),
            closest_points(&a, &IDENT, &json!({"mesh": null}), &IDENT, 0.0),
        ]);
        check("closest", &closest, "792a77fa178f1aeb");

        let asm_view = json!({"clashFilter": {"hide": ["touch"], "pairs": [["i1", "i3"]]}, "instances": []});
        let result = json!({
            "rows": [
                {"a": "i1", "b": "i2", "distance": 0.5, "pointA": [1, 2, 3], "pointB": [1.5, 2, 3], "gap": 1},
                {"a": "i1", "b": "i3", "distance": 0.2, "pointA": [0, 0, 0], "pointB": [0.2, 0, 0], "gap": 1},
                {"a": "i2", "b": "i4", "distance": 0.1, "pointA": [0, 0, 0], "pointB": [0, 0, 0.1], "gap": 1}
            ],
            "touching": [
                {"a": "i1", "b": "i5", "volume": 1, "kind": "overlap"},
                {"a": "i1", "b": "i6", "volume": 0, "kind": "touch"},
                {"a": "i2", "b": "i7", "volume": 0, "kind": "thread"},
                {"a": "i3", "b": "i1", "volume": 2, "kind": "overlap"}
            ],
            "checked": 5,
            "skipped": []
        });
        check("viewClearance", &view_clearance(&asm_view, &result), "0e16cc5340e72bdc");

        let rows = json!([
            {"a": "i1", "b": "i2", "kind": "clearance", "value": 0.123456789, "at": [-1.2345678, 0, -0]},
            {"a": "i2", "b": "i4", "kind": "touch", "value": 0, "at": null},
            {"a": "i3", "b": "i5", "kind": "overlap", "value": 12.5, "at": [1, 2, 3]},
            {"a": "i4", "b": "i6", "kind": "thread-depth", "value": null, "at": [null, null, 1e-9]},
            {"a": "i5", "b": "i7", "kind": "thread", "value": -5.1234567, "at": [-0.0000004, 2.0000009, 3]}
        ]);
        check("csvPlain", &Value::String(csv_text(&rows, None)), "f030638913f1ff9d");
        let names = |id: &str| match id {
            "i1" => "Bolt, M8".to_string(),
            "i2" => "Nut \"big\"".to_string(),
            "i3" => "=1+1".to_string(),
            "i4" => "-4".to_string(),
            "i5" => "a,b".to_string(),
            _ => id.to_string(),
        };
        check("csvNames", &Value::String(csv_text(&rows, Some(&names))), "51ca785c776e70a0");

        // checkClearance / clashPoints through cc-manifold (the JS takes manifold-3d as its M argument).
        let builds = json!({"p1": cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0), "p2": cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0), "p3": cube(10.0, 10.0, 10.0, 0.0, 0.0, 0.0)});
        let asm_gap = {
            let mut o =
                json!({"parts": {"p1": {"name": "A", "part": {}}, "p2": {"name": "B", "part": {}}, "p3": {"name": "C", "part": {}}}});
            jv::set(&mut o, "instances", Value::Array(vec![inst("i1", "p1", IDENT), inst("i2", "p2", tr(10.5, 0.0, 0.0))]));
            o
        };
        let world = vec![("i1".to_string(), IDENT), ("i2".to_string(), tr(10.5, 0.0, 0.0))];
        let r1 = check_clearance(&asm_gap, &builds, &world, Some(&json!({"gap": 1}))).unwrap();
        assert_eq!(r1.get("checked"), Some(&json!(1)), "gap check: {r1}");
        let rows = jv::arr(r1.get("rows"));
        assert_eq!(rows.len(), 1, "gap check rows: {r1}");
        assert!((jv::n(&rows[0], "distance") - 0.5).abs() < 1e-6, "distance: {r1}");
        assert_eq!(jv::arr(r1.get("skipped")).len(), 0, "skipped: {r1}");
        let r_gap_small = check_clearance(&asm_gap, &builds, &world, Some(&json!({"gap": 0.4}))).unwrap();
        assert_eq!(jv::arr(r_gap_small.get("rows")).len(), 0, "gap 0.4: {r_gap_small}");

        // touching faces: interference touch, no clearance row for that pair
        let asm_touch = {
            let mut o = asm_gap.clone();
            jv::set(&mut o, "instances", Value::Array(vec![inst("i1", "p1", IDENT), inst("i2", "p2", tr(10.0, 0.0, 0.0))]));
            o
        };
        let world_touch = vec![("i1".to_string(), IDENT), ("i2".to_string(), tr(10.0, 0.0, 0.0))];
        let r2 = check_clearance(&asm_touch, &builds, &world_touch, Some(&json!({"gap": 1}))).unwrap();
        assert_eq!(jv::arr(r2.get("rows")).len(), 0, "touching rows: {r2}");
        let touching = jv::arr(r2.get("touching"));
        assert_eq!(touching.len(), 1, "touching: {r2}");
        assert_eq!(touching[0].get("kind"), Some(&json!("touch")), "touch kind: {r2}");
        let pts = clash_points(&asm_touch, &builds, &world_touch, touching);
        let at = pts.get(0).and_then(|c| c.get("at")).cloned().unwrap_or(Value::Null);
        assert!(at.as_array().is_some_and(|a| a.len() == 3), "touch point: {pts}");

        // overlapping cubes: touch kind overlap, clashPoints at the middle of the shared box
        let asm_over = {
            let mut o = asm_gap.clone();
            jv::set(&mut o, "instances", Value::Array(vec![inst("i1", "p1", IDENT), inst("i2", "p2", tr(5.0, 0.0, 0.0))]));
            o
        };
        let world_over = vec![("i1".to_string(), IDENT), ("i2".to_string(), tr(5.0, 0.0, 0.0))];
        let r3 = check_clearance(&asm_over, &builds, &world_over, Some(&json!({"gap": 1}))).unwrap();
        let touching3 = jv::arr(r3.get("touching"));
        assert_eq!(touching3.len(), 1, "overlap: {r3}");
        assert_eq!(touching3[0].get("kind"), Some(&json!("overlap")), "kind: {r3}");
        let pts3 = clash_points(&asm_over, &builds, &world_over, touching3);
        let at3 = jv::arr(pts3.get(0).and_then(|c| c.get("at")));
        let got3: Vec<f64> = at3.iter().map(|x| jv::as_num(Some(x)).unwrap_or(f64::NAN)).collect();
        assert_eq!(got3.len(), 3, "overlap point: {pts3}");
        assert!((got3[0] - 7.5).abs() < 1e-9 && (got3[1] - 5.0).abs() < 1e-9 && (got3[2] - 5.0).abs() < 1e-9, "overlap point: {pts3}");

        // missing solid is skipped; pairs option and only filter
        let asm_missing = {
            let mut o = asm_gap.clone();
            jv::set(
                &mut o,
                "instances",
                Value::Array(vec![inst("i1", "p1", IDENT), inst("i2", "p2", tr(10.5, 0.0, 0.0)), inst("i3", "p3", IDENT)]),
            );
            o
        };
        let world_missing = vec![("i1".to_string(), IDENT), ("i2".to_string(), tr(10.5, 0.0, 0.0))];
        let r4 = check_clearance(&asm_missing, &builds, &world_missing, Some(&json!({"gap": 1}))).unwrap();
        assert_eq!(jv::arr(r4.get("skipped")), &[json!("i3")], "skipped: {r4}");
        let r5 = check_clearance(&asm_gap, &builds, &world, Some(&json!({"pairs": [{"a": "i1", "b": "i2", "gap": 2}], "only": ["i9"]})))
            .unwrap();
        assert_eq!(jv::arr(r5.get("rows")).len(), 1, "pairs option: {r5}");

        // viewClearance on a real result
        let vs = view_clearance(&json!({"clashFilter": {"hide": [], "pairs": []}}), &r1);
        assert_eq!(jv::arr(vs.get("rows")).len(), 1, "view rows: {vs}");
        assert_eq!(vs.get("hidden"), Some(&json!(0)), "view hidden: {vs}");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
