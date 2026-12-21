//! asm-print-plate.js — 0.13 MW.62: the parts of an assembly laid on the print bed, each in its print orientation. This
//! slice is the orientation and plate core: `downRot`, `suggestDown`, `orientMesh`, `boxOf`, `layPlates`,
//! `meshVolumeOf`. The 3MF / zip writers, `printParts` and `partsZip` stay open.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::HashMap;

const IDENT: [f64; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

fn norm(v: [f64; 3]) -> [f64; 3] {
    let l = js::hypot3(v[0], v[1], v[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [v[0] / l, v[1] / l, v[2] / l]
}

fn mul_m(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    let mut o = [0.0f64; 9];
    for r in 0..3 {
        for c in 0..3 {
            o[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
    }
    o
}

fn mul_v(r: &[f64; 9], v: [f64; 3]) -> [f64; 3] {
    [r[0] * v[0] + r[1] * v[1] + r[2] * v[2], r[3] * v[0] + r[4] * v[1] + r[5] * v[2], r[6] * v[0] + r[7] * v[1] + r[8] * v[2]]
}

fn rot_to_down(n: [f64; 3]) -> [f64; 9] {
    let n = norm(n);
    let to = [0.0, 0.0, -1.0];
    let c = n[0] * to[0] + n[1] * to[1] + n[2] * to[2];
    if c > 1.0 - 1e-12 {
        return IDENT;
    }
    if c < -1.0 + 1e-12 {
        return [1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, -1.0];
    }
    let a = [n[1] * to[2] - n[2] * to[1], n[2] * to[0] - n[0] * to[2], n[0] * to[1] - n[1] * to[0]];
    let s = js::hypot3(a[0], a[1], a[2]);
    let k = norm(a);
    let kmat = [0.0, -k[2], k[1], k[2], 0.0, -k[0], -k[1], k[0], 0.0];
    let k2 = mul_m(&kmat, &kmat);
    let mut o = [0.0f64; 9];
    for i in 0..9 {
        o[i] = IDENT[i] + s * kmat[i] + (1.0 - c) * k2[i];
    }
    o
}

fn rot_z(q: f64) -> [f64; 9] {
    let a = ((q % 4.0) + 4.0) % 4.0;
    let idx = a.trunc() as i64;
    let idx = ((idx % 4) + 4) % 4;
    let (c, s) = match idx {
        0 => (1.0, 0.0),
        1 => (0.0, 1.0),
        2 => (-1.0, 0.0),
        _ => (0.0, -1.0),
    };
    [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]
}

/// `downRot(down, turns)`: part axes (Y up) → print axes (Z up) with `down` pointing to −Z, turned about Z.
pub fn down_rot(down: [f64; 3], turns: f64) -> [f64; 9] {
    mul_m(&rot_z(turns), &rot_to_down(down))
}

fn extent_along(p: &[f64], n: [f64; 3]) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for i in (0..p.len()).step_by(3) {
        let d = p[i] * n[0] + p[i + 1] * n[1] + p[i + 2] * n[2];
        if d < lo {
            lo = d;
        }
        if d > hi {
            hi = d;
        }
    }
    (lo, hi)
}

struct Cluster {
    n: [f64; 3],
    d: f64,
    area: f64,
}

/// `suggestDown(mesh)`: the direction (part axes) of the face that goes on the bed.
pub fn suggest_down(p: &[f64], i: &[u32]) -> Value {
    let nt = i.len() / 3;
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for ch in p.chunks_exact(3) {
        for k in 0..3 {
            lo[k] = js::min(lo[k], ch[k]);
            hi[k] = js::max(hi[k], ch[k]);
        }
    }
    let diag = js::hypot3(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
    let tol = js::max(diag * 1e-4, 1e-5);
    let cos1 = js::cos(std::f64::consts::PI / 180.0);
    const CELL: f64 = 60.0;
    let mut cells: HashMap<String, Vec<usize>> = HashMap::new();
    let mut clusters: Vec<Cluster> = Vec::new();
    for f in 0..nt {
        let (Some(&ia), Some(&ib), Some(&ic)) = (i.get(f * 3), i.get(f * 3 + 1), i.get(f * 3 + 2)) else { continue };
        let a = ia as usize * 3;
        let b = ib as usize * 3;
        let c = ic as usize * 3;
        let (Some(pa), Some(pb), Some(pc)) = (p.get(a..a + 3), p.get(b..b + 3), p.get(c..c + 3)) else { continue };
        let (ux, uy, uz) = (pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]);
        let (vx, vy, vz) = (pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]);
        let nx = uy * vz - uz * vy;
        let ny = uz * vx - ux * vz;
        let nz = ux * vy - uy * vx;
        let l = js::hypot3(nx, ny, nz);
        if l < 1e-12 {
            continue;
        }
        let n = [nx / l, ny / l, nz / l];
        let area = l / 2.0;
        let d = n[0] * pa[0] + n[1] * pa[1] + n[2] * pa[2];
        let kx = js::round(n[0] * CELL);
        let ky = js::round(n[1] * CELL);
        let kz = js::round(n[2] * CELL);
        let mut hit: Option<usize> = None;
        'search: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let key = format!(
                        "{},{},{}",
                        js::num_str(kx + f64::from(dx)),
                        js::num_str(ky + f64::from(dy)),
                        js::num_str(kz + f64::from(dz))
                    );
                    if let Some(list) = cells.get(&key) {
                        for ci in list {
                            let cl = &clusters[*ci];
                            if n[0] * cl.n[0] + n[1] * cl.n[1] + n[2] * cl.n[2] >= cos1 && (d - cl.d).abs() <= tol {
                                hit = Some(*ci);
                                break 'search;
                            }
                        }
                    }
                }
            }
        }
        if let Some(h) = hit {
            if let Some(cl) = clusters.get_mut(h) {
                cl.area += area;
            }
        } else {
            let idx = clusters.len();
            clusters.push(Cluster { n, d, area });
            let key = format!("{},{},{}", js::num_str(kx), js::num_str(ky), js::num_str(kz));
            cells.entry(key).or_default().push(idx);
        }
    }
    clusters.sort_by(|p, q| q.area.partial_cmp(&p.area).unwrap_or(Ordering::Equal));
    let mut best: Option<(Cluster, f64)> = None;
    let mut tried = 0usize;
    for cl in &clusters {
        if tried >= 400 {
            break;
        }
        if let Some((b, _)) = &best
            && cl.area < b.area * (1.0 - 1e-6)
        {
            break;
        }
        tried += 1;
        let (lo2, hi2) = extent_along(p, cl.n);
        if hi2 - cl.d > tol {
            continue;
        }
        let h = hi2 - lo2;
        if best.as_ref().map_or(true, |(_, bh)| h < *bh - 1e-9) {
            best = Some((Cluster { n: cl.n, d: cl.d, area: cl.area }, h));
        }
    }
    if let Some((b, _)) = best {
        return jv::obj(vec![
            ("down", jv::nums(&[b.n[0] + 0.0, b.n[1] + 0.0, b.n[2] + 0.0])),
            ("area", jv::num(b.area)),
            ("kind", "flat".into()),
            ("reason", t("mw62.reason.flat", &[("area", F::N(js::round(b.area * 10.0) / 10.0))]).into()),
        ]);
    }
    let dirs = [[0.0, -1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
    let mut pick: Option<([f64; 3], f64)> = None;
    for n in dirs {
        let (lo2, hi2) = extent_along(p, n);
        let h = hi2 - lo2;
        if pick.map_or(true, |(_, ph)| h < ph - 1e-9) {
            pick = Some((n, h));
        }
    }
    let (n, h) = pick.unwrap_or(([0.0, -1.0, 0.0], 0.0));
    jv::obj(vec![
        ("down", jv::nums(&n)),
        ("area", jv::num(0.0)),
        ("kind", "box".into()),
        ("reason", t("mw62.reason.box", &[("h", F::N(js::round(h * 100.0) / 100.0))]).into()),
    ])
}

/// `orientMesh(mesh, rot, extraTurns)`: Z up, lowest point at Z 0, box starting at 0,0; positions are f32 as in the JS.
pub fn orient_mesh(p: &[f64], indices: &[u32], rot: &[f64; 9], extra_turns: f64) -> Value {
    let r = mul_m(&rot_z(extra_turns), rot);
    let n = p.len() / 3;
    let mut tmp = vec![0.0f64; p.len()];
    let mut lo = [f64::INFINITY; 3];
    for i in 0..n {
        let (Some(x), Some(y), Some(z)) = (p.get(i * 3), p.get(i * 3 + 1), p.get(i * 3 + 2)) else { continue };
        let v = mul_v(&r, [*x, *y, *z]);
        for k in 0..3 {
            tmp[i * 3 + k] = v[k];
            if v[k] < lo[k] {
                lo[k] = v[k];
            }
        }
    }
    let pos: Vec<Value> = (0..p.len())
        .map(|j| {
            let k = j % 3;
            jv::num(f64::from((tmp[j] - lo[k]) as f32))
        })
        .collect();
    let idx: Vec<Value> = indices.iter().map(|x| jv::num(f64::from(*x))).collect();
    jv::obj(vec![("positions", Value::Array(pos)), ("indices", Value::Array(idx))])
}

/// `boxOf(mesh)`: width, depth, height of a mesh as it lies.
pub fn box_of(p: &[f64]) -> Value {
    let mut hi = [f64::NEG_INFINITY; 3];
    for ch in p.chunks_exact(3) {
        for k in 0..3 {
            if ch[k] > hi[k] {
                hi[k] = ch[k];
            }
        }
    }
    jv::obj(vec![("w", jv::num(hi[0])), ("d", jv::num(hi[1])), ("h", jv::num(hi[2]))])
}

struct LayItem {
    id: Value,
    copy: i64,
    w: f64,
    d: f64,
    turned: bool,
}
struct Shelf {
    y: f64,
    d: f64,
    x: f64,
}
struct Plate {
    shelves: Vec<Shelf>,
    items: Vec<Value>,
}

fn item_json(id: &Value, copy: i64, x: f64, y: f64, turned: bool) -> Value {
    jv::obj(vec![("id", id.clone()), ("copy", jv::num(copy as f64)), ("x", jv::num(x)), ("y", jv::num(y)), ("turned", turned.into())])
}

/// `layPlates(items, { bedW, bedD, gap, edge })`: shelves on plates, the biggest depth first.
pub fn lay_plates(items: &[Value], bed_w: f64, bed_d: f64, gap: f64, edge: f64) -> Value {
    let w = bed_w - 2.0 * edge;
    let d = bed_d - 2.0 * edge;
    let eps = 1e-9;
    let mut too_big: Vec<Value> = Vec::new();
    let mut list: Vec<LayItem> = Vec::new();
    for it in items {
        let iw = jv::as_num(it.get("w")).unwrap_or(0.0);
        let id_ = jv::as_num(it.get("d")).unwrap_or(0.0);
        let fits = iw <= w + eps && id_ <= d + eps;
        let fits_t = id_ <= w + eps && iw <= d + eps;
        if !fits && !fits_t {
            too_big.push(it.get("id").cloned().unwrap_or(Value::Null));
            continue;
        }
        let cnt_f = jv::as_num(it.get("count")).unwrap_or(0.0);
        let ci = if cnt_f.is_finite() {
            let t = cnt_f.trunc();
            if t <= f64::from(i32::MIN) {
                i32::MIN
            } else if t >= f64::from(i32::MAX) {
                i32::MAX
            } else {
                t as i32
            }
        } else {
            0
        };
        let count = i64::from(ci.max(1));
        let idv = it.get("id").cloned().unwrap_or(Value::Null);
        for c in 1..=count {
            list.push(LayItem { id: idv.clone(), copy: c, w: if fits { iw } else { id_ }, d: if fits { id_ } else { iw }, turned: !fits });
        }
    }
    list.sort_by(|p, q| {
        q.d.partial_cmp(&p.d)
            .unwrap_or(Ordering::Equal)
            .then_with(|| q.w.partial_cmp(&p.w).unwrap_or(Ordering::Equal))
            .then_with(|| js::string_of(Some(&p.id)).cmp(&js::string_of(Some(&q.id))))
            .then_with(|| p.copy.cmp(&q.copy))
    });
    let mut plates: Vec<Plate> = Vec::new();
    for it in &list {
        let mut done = false;
        for pl in plates.iter_mut() {
            for sh in pl.shelves.iter_mut() {
                if it.d <= sh.d + eps && sh.x + it.w <= w + eps {
                    pl.items.push(item_json(&it.id, it.copy, edge + sh.x, edge + sh.y, it.turned));
                    sh.x += it.w + gap;
                    done = true;
                    break;
                }
            }
            if done {
                break;
            }
            let y = match pl.shelves.last() {
                Some(last) => last.y + last.d + gap,
                None => 0.0,
            };
            if y + it.d <= d + eps {
                pl.shelves.push(Shelf { y, d: it.d, x: it.w + gap });
                pl.items.push(item_json(&it.id, it.copy, edge, edge + y, it.turned));
                done = true;
                break;
            }
        }
        if !done {
            plates.push(Plate {
                shelves: vec![Shelf { y: 0.0, d: it.d, x: it.w + gap }],
                items: vec![item_json(&it.id, it.copy, edge, edge, it.turned)],
            });
        }
    }
    let plates_v: Vec<Value> = plates.into_iter().map(|p| Value::Array(p.items)).collect();
    jv::obj(vec![("plates", Value::Array(plates_v)), ("tooBig", Value::Array(too_big))])
}

/// `meshVolumeOf(mesh)`: volume of a closed mesh in mm³ (signed tetrahedra, 64-bit).
pub fn mesh_volume_of(p: &[f64], indices: &[u32]) -> f64 {
    let mut v = 0.0f64;
    for k in (0..indices.len()).step_by(3) {
        let (Some(&ia), Some(&ib), Some(&ic)) = (indices.get(k), indices.get(k + 1), indices.get(k + 2)) else { continue };
        let a = ia as usize * 3;
        let b = ib as usize * 3;
        let c = ic as usize * 3;
        let (Some(pa), Some(pb), Some(pc)) = (p.get(a..a + 3), p.get(b..b + 3), p.get(c..c + 3)) else { continue };
        v += pa[0] * (pb[1] * pc[2] - pb[2] * pc[1]) - pa[1] * (pb[0] * pc[2] - pb[2] * pc[0]) + pa[2] * (pb[0] * pc[1] - pb[1] * pc[0]);
    }
    (v / 6.0).abs()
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
    fn cube(w: f64, d: f64, h: f64) -> (Vec<f64>, Vec<u32>) {
        (
            vec![0.0, 0.0, 0.0, w, 0.0, 0.0, w, d, 0.0, 0.0, d, 0.0, 0.0, 0.0, h, w, 0.0, h, w, d, h, 0.0, d, h],
            vec![0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7],
        )
    }
    fn prism(pts: &[[f64; 2]], h: f64) -> (Vec<f64>, Vec<u32>) {
        let n = pts.len();
        let mut pos: Vec<f64> = Vec::new();
        for z in [0.0, h] {
            for q in pts {
                pos.extend_from_slice(&[q[0], q[1], z]);
            }
        }
        let mut idx: Vec<u32> = Vec::new();
        for i in 1..n.saturating_sub(1) {
            idx.push(0);
            idx.push(i as u32 + 1);
            idx.push(i as u32);
        }
        for i in 1..n.saturating_sub(1) {
            idx.push(n as u32);
            idx.push(n as u32 + i as u32);
            idx.push(n as u32 + i as u32 + 1);
        }
        for i in 0..n {
            let j = (i + 1) % n;
            idx.extend_from_slice(&[i as u32, j as u32, (n + j) as u32, i as u32, (n + j) as u32, (n + i) as u32]);
        }
        (pos, idx)
    }
    fn wedge() -> (Vec<f64>, Vec<u32>) {
        (
            vec![
                0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 10.0, 10.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 6.0, 10.0, 0.0, 3.0, 10.0, 10.0, 3.0, 0.0, 10.0,
                6.0,
            ],
            vec![0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7],
        )
    }
    fn flat_sheet() -> (Vec<f64>, Vec<u32>) {
        (vec![0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 10.0, 5.0, 0.0, 0.0, 5.0, 0.0], vec![0, 1, 2, 0, 2, 3])
    }
    fn rounded_positions(o: &Value) -> Vec<f64> {
        jv::arr(o.get("positions")).iter().filter_map(Value::as_f64).collect()
    }

    #[test]
    fn print_plate_core_matches_the_js_under_node() {
        // the hashes of `node tests/asm_print_plate_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let dirs = [
            [0.0, -1.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            [0.5, 0.5, 0.7071067811865476],
            [0.0, 0.0, 0.0],
        ];
        let mut dr: Vec<Value> = Vec::new();
        for d in dirs {
            for t in [0.0, 1.0, 2.0, 3.0, 4.0, -1.0, 5.0] {
                dr.push(jv::nums(&down_rot(d, t)));
            }
        }
        check("downRot", &Value::Array(dr), "fde14a0be6ac26fd");
        let c10 = cube(10.0, 10.0, 10.0);
        let slab = cube(20.0, 10.0, 5.0);
        let tall = cube(5.0, 30.0, 12.0);
        let lshape = prism(&[[0.0, 0.0], [10.0, 0.0], [10.0, 2.0], [2.0, 2.0], [2.0, 8.0], [0.0, 8.0]], 3.0);
        let tri = prism(&[[0.0, 0.0], [12.0, 0.0], [0.0, 9.0]], 4.0);
        let wd = wedge();
        let fs = flat_sheet();
        let suggests: Vec<Value> = [&c10, &slab, &tall, &lshape, &tri, &wd, &fs].iter().map(|(p, i)| suggest_down(p, i)).collect();
        check("suggest", &Value::Array(suggests), "2300604f98d82575");
        let r1 = down_rot([0.0, 0.0, 1.0], 1.0);
        let r2 = down_rot([0.0, -1.0, 0.0], 0.0);
        let r3 = down_rot([1.0, 0.0, 0.0], 0.0);
        let r4 = down_rot([0.0, 1.0, 0.0], 2.0);
        let orient_cases: [(&(Vec<f64>, Vec<u32>), [f64; 9], f64); 5] =
            [(&c10, r1, 0.0), (&c10, r1, 1.0), (&c10, r2, 2.0), (&slab, r3, 3.0), (&wd, r4, -1.0)];
        let mut orients: Vec<Value> = Vec::new();
        for ((p, idx), rot, extra) in orient_cases {
            let o = orient_mesh(p, idx, &rot, extra);
            let rp = rounded_positions(&o);
            orients.push(json!({
                "positions": o.get("positions").cloned().unwrap_or(Value::Null),
                "indices": o.get("indices").cloned().unwrap_or(Value::Null),
                "box": box_of(&rp)
            }));
        }
        check("orient", &Value::Array(orients), "762197f858daa3df");
        let lays = json!([
            lay_plates(
                &[
                    json!({"id": "a", "w": 50, "d": 30, "count": 2}),
                    json!({"id": "b", "w": 30, "d": 50, "count": 1}),
                    json!({"id": "c", "w": 100, "d": 100, "count": 3})
                ],
                220.0,
                220.0,
                5.0,
                0.0
            ),
            lay_plates(
                &[
                    json!({"id": "a", "w": 50, "d": 30, "count": 2}),
                    json!({"id": "b", "w": 30, "d": 50, "count": 1}),
                    json!({"id": "tall", "w": 10, "d": 400, "count": 1})
                ],
                220.0,
                220.0,
                5.0,
                10.0
            ),
            lay_plates(
                &[
                    json!({"id": "x", "w": 30, "d": 40, "count": 0}),
                    json!({"id": "y", "w": 30, "d": 40, "count": -3}),
                    json!({"id": "z", "w": 60, "d": 60, "count": 10})
                ],
                120.0,
                120.0,
                2.0,
                5.0
            ),
            lay_plates(
                &[json!({"id": "big", "w": 500, "d": 10, "count": 1}), json!({"id": "ok", "w": 10, "d": 500, "count": 1})],
                220.0,
                220.0,
                5.0,
                0.0
            ),
            lay_plates(
                &[json!({"id": "a", "w": 10, "d": 10, "count": 1}), json!({"id": "a", "w": 10, "d": 10, "count": 1})],
                220.0,
                220.0,
                5.0,
                0.0
            ),
            lay_plates(&[], 220.0, 220.0, 5.0, 0.0),
            lay_plates(
                &[
                    json!({"id": "b", "w": 20, "d": 20, "count": 1}),
                    json!({"id": "a", "w": 20, "d": 20, "count": 2}),
                    json!({"id": "c", "w": 20, "d": 20, "count": 1})
                ],
                70.0,
                200.0,
                0.0,
                0.0
            )
        ]);
        check("lay", &lays, "b542ddc4e91bf504");
        let sheet = {
            let (mut p, i) = flat_sheet();
            p[7] = 10.0;
            p[10] = 10.0;
            (p, i)
        };
        let vol = json!([
            mesh_volume_of(&c10.0, &c10.1),
            mesh_volume_of(&slab.0, &slab.1),
            mesh_volume_of(&tri.0, &tri.1),
            mesh_volume_of(&wd.0, &wd.1),
            mesh_volume_of(&lshape.0, &lshape.1),
            mesh_volume_of(&sheet.0, &sheet.1)
        ]);
        check("volume", &vol, "711408a832ec545a");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
