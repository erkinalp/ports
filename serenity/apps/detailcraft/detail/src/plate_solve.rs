//! plate-solve.js (0.8 SU.1056 / 0.10): plate and rigid-floor hybrid solve — `prepareShell` (shell elements, rigid floor
//! master–slave map, idle rotations, RCM numbering and skyline Cholesky), `runShellSet` (plate loads, solve, resultants,
//! rigid-floor masters), `plateCentre`, `plateNodeResults` (patch-plane smoothing) and `storyDrifts`.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::cast_possible_wrap
)]
use serde_json::{Value, json};

fn g(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
/// `storyDrifts(prep, R)`: each rigid floor's drift relative to the floor below (or the base), at the floor centre and
/// at its worst node in X and Y.
pub fn story_drifts(prep: &Value, r: &Value) -> Vec<Value> {
    let floors_in = prep.pointer("/shell/floors").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut floors = floors_in;
    floors.sort_by(|a, b| g(a, "z").total_cmp(&g(b, "z")));
    let p: Vec<[f64; 3]> = prep
        .get("P")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|q| {
            let a = q.as_array();
            [
                a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
            ]
        })
        .collect();
    let idx = |id: &str| -> Option<usize> { prep.pointer(&format!("/idx/{id}")).and_then(Value::as_u64).map(|v| v as usize) };
    let mut sup_z: Vec<f64> = Vec::new();
    for s in prep.pointer("/model/supports").and_then(Value::as_array).into_iter().flatten() {
        if let Some(n) = s.get("node").and_then(Value::as_str).and_then(idx) {
            sup_z.push(p.get(n).map(|q| q[2]).unwrap_or(0.0));
        }
    }
    let base = sup_z.iter().copied().fold(f64::INFINITY, f64::min);
    let base = if base.is_finite() { base } else { 0.0 };
    let masters: Vec<f64> = r.get("masters").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    let move_of = |f: Option<&Value>, x: f64, y: f64| -> [f64; 2] {
        let Some(f) = f else { return [0.0, 0.0] };
        let k = g(f, "k") as usize;
        let b = 3 * k;
        let ux = masters.get(b).copied().unwrap_or(0.0);
        let uy = masters.get(b + 1).copied().unwrap_or(0.0);
        let rz = masters.get(b + 2).copied().unwrap_or(0.0);
        let xm = g(f, "xm");
        let ym = g(f, "ym");
        [ux - (y - ym) * rz, uy + (x - xm) * rz]
    };
    let mut out = Vec::new();
    for (k, f) in floors.iter().enumerate() {
        let below = if k > 0 { floors.get(k - 1) } else { None };
        let h = g(f, "z") - below.map(|b| g(b, "z")).unwrap_or(base);
        let xm = g(f, "xm");
        let ym = g(f, "ym");
        let at = |x: f64, y: f64| -> [f64; 2] {
            let a = move_of(Some(f), x, y);
            let b = move_of(below, x, y);
            [a[0] - b[0], a[1] - b[1]]
        };
        let c = at(xm, ym);
        let mut max_x = (0.0f64, Value::Null);
        let mut max_y = (0.0f64, Value::Null);
        for nd in f.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64) {
            let nd = nd as usize;
            let q = p.get(nd).copied().unwrap_or([0.0; 3]);
            let d = at(q[0], q[1]);
            let id = prep.pointer(&format!("/model/nodes/{nd}/id")).cloned().unwrap_or(Value::Null);
            if d[0].abs() > max_x.0.abs() {
                max_x = (d[0], id.clone());
            }
            if d[1].abs() > max_y.0.abs() {
                max_y = (d[1], id);
            }
        }
        let b = 3 * (g(f, "k") as usize);
        let u = [
            masters.get(b).copied().unwrap_or(0.0),
            masters.get(b + 1).copied().unwrap_or(0.0),
            masters.get(b + 2).copied().unwrap_or(0.0),
        ];
        let ratio = |v: f64| if h > 0.0 { (v.abs() / h).into() } else { Value::Null };
        out.push(json!({
            "id": f.get("id"), "name": f.get("name"), "z": f.get("z"), "h": h, "below": below.and_then(|b| b.get("id")).cloned().unwrap_or(Value::Null),
            "U": u, "master": [xm, ym], "dx": c[0], "dy": c[1],
            "ratioX": ratio(c[0]), "ratioY": ratio(c[1]),
            "maxX": { "value": max_x.0, "node": max_x.1, "ratio": ratio(max_x.0) },
            "maxY": { "value": max_y.0, "node": max_y.1, "ratio": ratio(max_y.0) }
        }));
    }
    out
}

const PIVOT_TOL: f64 = 1e-11;
fn nums(v: Option<&Value>) -> Vec<f64> {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect()
}
fn pts_of(v: &Value) -> Vec<[f64; 3]> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|q| {
            let a = q.as_array();
            [
                a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
            ]
        })
        .collect()
}
fn idx_of(prep: &Value, id: &str) -> Option<usize> {
    prep.pointer(&format!("/idx/{id}")).and_then(Value::as_u64).map(|v| v as usize)
}
fn at_idx(ptr: &[usize], first: &[usize], i: usize, j: usize) -> usize {
    ptr[i] + (j - first[i])
}
fn link(adj: &mut [Vec<usize>], a: usize, b: usize) {
    if a != b && !adj[a].contains(&b) {
        adj[a].push(b);
        adj[b].push(a);
    }
}
fn tied(slave: &[Option<(usize, f64, f64)>], q: usize) -> bool {
    match slave.get(q / 6).copied().flatten() {
        Some(_) => matches!(q % 6, 0 | 1 | 5),
        None => false,
    }
}
fn add_blocks(diag: &mut [f64], rot: &mut [Vec<f64>], nodes: &[usize], kg: &[f64], size: usize) {
    for (c, &n) in nodes.iter().enumerate() {
        for a in 0..6 {
            diag[6 * n + a] += kg[(6 * c + a) * size + 6 * c + a].abs();
        }
        for a in 0..3 {
            for b in 0..3 {
                rot[n][a * 3 + b] += kg[(6 * c + 3 + a) * size + 6 * c + 3 + b];
            }
        }
    }
}
/// `prepareShell(model, X)`: the plate/floor preparation (shares the member matrices and load pieces of frame-solve).
pub fn prepare_shell(model: &Value) -> Value {
    let mut warnings: Vec<Value> = Vec::new();
    let nodes = model.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let mm = model.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    let plates_in = model.get("plates").and_then(Value::as_array).cloned().unwrap_or_default();
    let dias = model.get("diaphragms").and_then(Value::as_array).cloned().unwrap_or_default();
    let sections = model.get("sections").and_then(Value::as_array).cloned().unwrap_or_default();
    let materials = model.get("materials").and_then(Value::as_array).cloned().unwrap_or_default();
    let supports = model.get("supports").and_then(Value::as_array).cloned().unwrap_or_default();
    let nn = nodes.len();
    let mcount = mm.len();
    if mcount == 0 && plates_in.is_empty() {
        return json!({ "error": { "code": "empty" }, "warnings": warnings });
    }
    if supports.is_empty() {
        return json!({ "error": { "code": "no-supports" }, "warnings": warnings });
    }
    let mut idx = serde_json::Map::new();
    for (i, n) in nodes.iter().enumerate() {
        idx.insert(n.get("id").and_then(Value::as_str).unwrap_or("").to_string(), json!(i));
    }
    let idx_val = Value::Object(idx);
    let find_idx = |id: &str| idx_val.get(id).and_then(Value::as_u64).map(|v| v as usize);
    let p: Vec<[f64; 3]> = nodes.iter().map(|n| [g(n, "x"), g(n, "y"), g(n, "z")]).collect();
    let find_sec = |id: &str| sections.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(id)).cloned().unwrap_or(json!({}));
    let find_mat = |id: &str| materials.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(id)).cloned().unwrap_or(json!({}));
    let mut mem: Vec<Value> = Vec::new();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); nn];
    let mut has_member = vec![false; nn];
    for m in &mm {
        let Some(i) = m.get("i").and_then(Value::as_str).and_then(find_idx) else {
            return json!({ "error": { "code": "bad-member", "id": m.get("id") }, "warnings": warnings });
        };
        let Some(j) = m.get("j").and_then(Value::as_str).and_then(find_idx) else {
            return json!({ "error": { "code": "bad-member", "id": m.get("id") }, "warnings": warnings });
        };
        let s = find_sec(m.get("section").and_then(Value::as_str).unwrap_or(""));
        let mt = find_mat(m.get("material").and_then(Value::as_str).unwrap_or(""));
        let ax = crate::frame_model::axes_of(p[i], p[j], m.get("roll").and_then(Value::as_f64).unwrap_or(0.0));
        let l = g(&ax, "L");
        let k0 = crate::frame_solve::local_k(g(&mt, "E"), g(&mt, "G"), g(&s, "A"), g(&s, "Iy"), g(&s, "Iz"), g(&s, "J"), l);
        let mut rel: Vec<usize> = Vec::new();
        if let Some(ri) = m.pointer("/rel/i").and_then(Value::as_array) {
            for (d, r) in ri.iter().enumerate() {
                if r.as_bool() == Some(true) {
                    rel.push(d);
                }
            }
        }
        if let Some(rj) = m.pointer("/rel/j").and_then(Value::as_array) {
            for (d, r) in rj.iter().enumerate() {
                if r.as_bool() == Some(true) {
                    rel.push(6 + d);
                }
            }
        }
        let Some(c) = crate::frame_solve::condense(&k0, &rel) else {
            return json!({ "error": { "code": "release-unstable", "member": m.get("id") }, "warnings": warnings });
        };
        let t: Vec<f64> = ["ex", "ey", "ez"]
            .iter()
            .flat_map(|k| ax.get(*k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect::<Vec<_>>())
            .collect();
        let mut kg = vec![0.0f64; 144];
        for bi in 0..4 {
            for bj in 0..4 {
                for r in 0..3 {
                    for q in 0..3 {
                        let mut s2 = 0.0;
                        for a in 0..3 {
                            for b in 0..3 {
                                s2 += t[a * 3 + r] * c.k[(bi * 3 + a) * 12 + bj * 3 + b] * t[b * 3 + q];
                            }
                        }
                        kg[(bi * 3 + r) * 12 + bj * 3 + q] = s2;
                    }
                }
            }
        }
        mem.push(json!({
            "id": m.get("id"), "i": i, "j": j, "ax": ax, "T": t,
            "c": { "k": c.k, "rel": c.rel, "keep": c.keep, "Gm": c.gm, "r": c.r, "inv": c.inv, "kFull": c.k_full },
            "kg": kg, "E": mt.get("E"), "G": mt.get("G"), "rho": mt.get("rho"), "A": s.get("A"), "Iy": s.get("Iy"), "Iz": s.get("Iz"), "J": s.get("J")
        }));
        has_member[i] = true;
        has_member[j] = true;
        link(&mut adj, i, j);
    }
    let mut pl: Vec<Value> = Vec::new();
    for pv in &plates_in {
        let mt = find_mat(pv.get("material").and_then(Value::as_str).unwrap_or(""));
        let (e, gm) = (g(&mt, "E"), g(&mt, "G"));
        let nu = e / (2.0 * gm) - 1.0;
        if !(nu > -0.999 && nu < 0.4999) {
            return json!({ "error": { "code": "plate-material", "plate": pv.get("id") }, "warnings": warnings });
        }
        let pids: Vec<String> =
            pv.get("nodes").and_then(Value::as_array).into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect();
        let mut pts = [[0.0f64; 3]; 4];
        let mut nidx = [0usize; 4];
        let mut ok = pids.len() == 4;
        for k in 0..4 {
            if let Some(n) = pids.get(k).and_then(|s| find_idx(s)) {
                pts[k] = p[n];
                nidx[k] = n;
            } else {
                ok = false;
            }
        }
        if !ok {
            return json!({ "error": { "code": "bad-plate", "plate": pv.get("id") }, "warnings": warnings });
        }
        let t = g(pv, "t");
        let el = crate::plate_fem::plate_stiffness(&pts, e, nu, t);
        let nodes_idx: Vec<usize> = el.ax.order.iter().map(|&k| nidx[k]).collect();
        if el.ax.warp > 0.01 * el.ax.area.sqrt() {
            warnings.push(json!({ "code": "plate-warp", "plate": pv.get("id"), "warp": (el.ax.warp * 100.0).round() / 100.0 }));
        }
        let ca = crate::plate_fem::corner_areas(&el.ax).to_vec();
        pl.push(json!({ "id": pv.get("id"), "nodes": nodes_idx, "el": el.to_json(), "rho": mt.get("rho"), "t": t, "ca": ca }));
        for &a in &nodes_idx {
            for &b in &nodes_idx {
                link(&mut adj, a, b);
            }
        }
    }
    let mut held = vec![0u8; 6 * nn];
    let mut spring = vec![0.0f64; 6 * nn];
    for s in &supports {
        let Some(n) = s.get("node").and_then(Value::as_str).and_then(find_idx) else { continue };
        for d in 0..6 {
            if s.get("fix").and_then(|f| f.get(d)).is_some_and(|v| crate::js::truthy(Some(v))) {
                held[6 * n + d] = 1;
            } else if let Some(k) = s.get("k").and_then(|k| k.get(d)).and_then(Value::as_f64) {
                spring[6 * n + d] = k;
            }
        }
    }
    let mut slave: Vec<Option<(usize, f64, f64)>> = vec![None; nn];
    let mut floors: Vec<Value> = Vec::new();
    let mut floor_nodes: Vec<Vec<usize>> = Vec::new();
    for d in &dias {
        let mut fns: Vec<usize> = Vec::new();
        for id in d.get("nodes").and_then(Value::as_array).into_iter().flatten() {
            let sid = id.as_str().unwrap_or("");
            let Some(n) = find_idx(sid) else { continue };
            if [0usize, 1, 5].iter().any(|&k| held[6 * n + k] != 0 || spring[6 * n + k] != 0.0) {
                warnings.push(json!({ "code": "diaphragm-support", "diaphragm": d.get("id"), "node": id }));
                continue;
            }
            fns.push(n);
        }
        if fns.is_empty() {
            warnings.push(json!({ "code": "diaphragm-empty", "diaphragm": d.get("id") }));
            continue;
        }
        let xm = if let Some(x) = d.pointer("/master/x").and_then(Value::as_f64) {
            x
        } else {
            fns.iter().map(|&n| p[n][0]).sum::<f64>() / fns.len() as f64
        };
        let ym = if let Some(y) = d.pointer("/master/y").and_then(Value::as_f64) {
            y
        } else {
            fns.iter().map(|&n| p[n][1]).sum::<f64>() / fns.len() as f64
        };
        let fi = floors.len();
        floors.push(json!({
            "id": d.get("id"), "name": d.get("name"), "z": d.get("z"), "nodes": fns, "xm": xm, "ym": ym, "k": fi
        }));
        for &n in &fns {
            slave[n] = Some((fi, p[n][0] - xm, p[n][1] - ym));
        }
        floor_nodes.push(fns);
    }
    let mut touched = vec![false; nn];
    for e in &mem {
        touched[e["i"].as_u64().unwrap_or(0) as usize] = true;
        touched[e["j"].as_u64().unwrap_or(0) as usize] = true;
    }
    for pv in &pl {
        for nd in pv.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64) {
            touched[nd as usize] = true;
        }
    }
    let mut diag = vec![0.0f64; 6 * nn];
    let mut rot_block = vec![vec![0.0f64; 9]; nn];
    for e in &mem {
        let i = e["i"].as_u64().unwrap_or(0) as usize;
        let j = e["j"].as_u64().unwrap_or(0) as usize;
        let kg: Vec<f64> = nums(e.get("kg"));
        add_blocks(&mut diag, &mut rot_block, &[i, j], &kg, 12);
    }
    for pv in &pl {
        let nodes_idx: Vec<usize> =
            pv.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
        let kg: Vec<f64> = pv.pointer("/el/kg").map(|v| nums(Some(v))).unwrap_or_default();
        add_blocks(&mut diag, &mut rot_block, &nodes_idx, &kg, 24);
    }
    let mut idle = vec![0u8; 6 * nn];
    let (mut max_t, mut max_r) = (0.0f64, 0.0f64);
    for q in 0..6 * nn {
        if q % 6 < 3 {
            max_t = max_t.max(diag[q]);
        } else {
            max_r = max_r.max(diag[q]);
        }
    }
    let max_rot = if max_r != 0.0 { max_r } else { 1.0 };
    let mut rot_springs: Vec<Value> = Vec::new();
    for n in 0..nn {
        if !touched[n] {
            continue;
        }
        for d in 0..3 {
            let q = 6 * n + d;
            if held[q] == 0 && !tied(&slave, q) && diag[q] + spring[q] <= 1e-14 * max_t {
                idle[q] = 1;
                warnings.push(json!({ "code": "idle-dof", "node": nodes[n].get("id"), "dof": d }));
            }
        }
        let mut blk = rot_block[n].clone();
        for d in 0..3 {
            if held[6 * n + 3 + d] != 0 || tied(&slave, 6 * n + 3 + d) {
                blk[d * 4] += max_rot;
            } else {
                blk[d * 4] += spring[6 * n + 3 + d];
            }
        }
        let ev = crate::frame_solve::eig_sym3(&[blk[0], blk[1], blk[2], blk[3], blk[4], blk[5], blk[6], blk[7], blk[8]]);
        let vals = nums(ev.get("values"));
        let vecs: Vec<Vec<f64>> = ev.get("vectors").and_then(Value::as_array).into_iter().flatten().map(|v| nums(Some(v))).collect();
        for k in 0..3 {
            if vals.get(k).copied().unwrap_or(0.0) > 1e-10 * max_rot {
                continue;
            }
            let v = vecs.get(k).cloned().unwrap_or_default();
            rot_springs.push(json!({ "n": n, "v": v, "s": max_rot }));
            if has_member[n] {
                let mut dof = 0usize;
                for a in 0..3 {
                    if v.get(a).copied().unwrap_or(0.0).abs() > v.get(dof).copied().unwrap_or(0.0).abs() {
                        dof = a;
                    }
                }
                warnings.push(json!({
                    "code": "idle-rotation", "node": nodes[n].get("id"), "dof": 3 + dof,
                    "axis": v.iter().map(|x| (x * 1e6).round() / 1e6).collect::<Vec<_>>()
                }));
            }
        }
    }
    let order = crate::frame_solve::rcm(nn, &adj);
    let mut pos = vec![-1i64; nn];
    for (k, &nd) in order.iter().enumerate() {
        pos[nd] = k as i64;
    }
    let mut after: Vec<Vec<usize>> = vec![Vec::new(); nn + 1];
    for (fi, fns) in floor_nodes.iter().enumerate() {
        let mut last: i64 = -1;
        for &n in fns {
            last = last.max(pos[n]);
            for &w in &adj[n] {
                last = last.max(pos[w]);
            }
        }
        after[(last + 1) as usize].push(fi);
    }
    #[derive(Clone, Copy)]
    enum DoF {
        Q(usize),
        Floor(usize, usize),
    }
    let mut eq = vec![-1i64; 6 * nn];
    let mut meq = vec![-1i64; 3 * floors.len()];
    let mut dof_of: Vec<DoF> = Vec::new();
    let mut n = 0usize;
    let emit_masters = |key: usize, meq: &mut [i64], dof_of: &mut Vec<DoF>, n: &mut usize| {
        for &fi in &after[key] {
            for a in 0..3 {
                meq[3 * fi + a] = *n as i64;
                dof_of.push(DoF::Floor(fi, a));
                *n += 1;
            }
        }
    };
    emit_masters(0, &mut meq, &mut dof_of, &mut n);
    for (k, &nd) in order.iter().enumerate() {
        for d in 0..6 {
            let q = 6 * nd + d;
            if held[q] == 0 && idle[q] == 0 && !tied(&slave, q) {
                eq[q] = n as i64;
                dof_of.push(DoF::Q(q));
                n += 1;
            }
        }
        emit_masters(k + 1, &mut meq, &mut dof_of, &mut n);
    }
    for q in 0..nn {
        if !touched[q] && supports.iter().all(|s| s.get("node").and_then(Value::as_str).and_then(find_idx) != Some(q)) {
            warnings.push(json!({ "code": "loose-node", "node": nodes[q].get("id") }));
        }
    }
    let maps: Vec<Vec<(usize, f64)>> = (0..6 * nn)
        .map(|q| {
            if eq[q] >= 0 {
                return vec![(eq[q] as usize, 1.0)];
            }
            if !tied(&slave, q) {
                return Vec::new();
            }
            let Some((fi, dx, dy)) = slave[q / 6] else { return Vec::new() };
            let b = 3 * (g(&floors[fi], "k") as usize);
            match q % 6 {
                0 => vec![(meq[b] as usize, 1.0), (meq[b + 2] as usize, -dy)],
                1 => vec![(meq[b + 1] as usize, 1.0), (meq[b + 2] as usize, dx)],
                _ => vec![(meq[b + 2] as usize, 1.0)],
            }
        })
        .collect();
    let el_dofs = |nodes_idx: &[usize]| -> Vec<Vec<(usize, f64)>> {
        let mut out = Vec::new();
        for &nd in nodes_idx {
            for d in 0..6 {
                out.push(maps[6 * nd + d].clone());
            }
        }
        out
    };
    let mem_maps: Vec<Vec<Vec<(usize, f64)>>> =
        mem.iter().map(|e| el_dofs(&[e["i"].as_u64().unwrap_or(0) as usize, e["j"].as_u64().unwrap_or(0) as usize])).collect();
    let pl_maps: Vec<Vec<Vec<(usize, f64)>>> = pl
        .iter()
        .map(|pv| {
            let nodes_idx: Vec<usize> =
                pv.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
            el_dofs(&nodes_idx)
        })
        .collect();
    let mut first: Vec<usize> = (0..n).collect();
    let touch = |first: &mut Vec<usize>, lists: &[Vec<(usize, f64)>]| {
        let mut lo = usize::MAX;
        let mut list: Vec<usize> = Vec::new();
        for m in lists {
            for &(e, _) in m {
                list.push(e);
                if e < lo {
                    lo = e;
                }
            }
        }
        for e in list {
            if lo < first[e] {
                first[e] = lo;
            }
        }
    };
    for mmap in &mem_maps {
        touch(&mut first, mmap);
    }
    for pmap in &pl_maps {
        touch(&mut first, pmap);
    }
    for rs in &rot_springs {
        let nd = rs["n"].as_u64().unwrap_or(0) as usize;
        let lists = [maps[6 * nd + 3].clone(), maps[6 * nd + 4].clone(), maps[6 * nd + 5].clone()];
        touch(&mut first, &lists);
    }
    for q in 0..6 * nn {
        if spring[q] != 0.0 && !maps[q].is_empty() {
            touch(&mut first, std::slice::from_ref(&maps[q]));
        }
    }
    let mut ptr = vec![0usize; n + 1];
    for i in 0..n {
        let len = i - first[i] + 1;
        ptr[i + 1] = ptr[i] + len;
    }
    let mut kmat = vec![0.0f64; ptr[n]];
    let assemble = |kmat: &mut Vec<f64>, lists: &[Vec<(usize, f64)>], k: &[f64], size: usize| {
        for p in 0..size {
            let mp = &lists[p];
            if mp.is_empty() {
                continue;
            }
            for q in 0..size {
                let mq = &lists[q];
                let v = k[p * size + q];
                if mq.is_empty() || v == 0.0 {
                    continue;
                }
                for &(ea, ca) in mp {
                    for &(eb, cb) in mq {
                        if eb <= ea {
                            let ix = at_idx(&ptr, &first, ea, eb);
                            kmat[ix] += ca * cb * v;
                        }
                    }
                }
            }
        }
    };
    for (m, e) in mem.iter().enumerate() {
        let kg: Vec<f64> = nums(e.get("kg"));
        assemble(&mut kmat, &mem_maps[m], &kg, 12);
    }
    for (m, pv) in pl.iter().enumerate() {
        let kg: Vec<f64> = pv.pointer("/el/kg").map(|v| nums(Some(v))).unwrap_or_default();
        assemble(&mut kmat, &pl_maps[m], &kg, 24);
    }
    for q in 0..6 * nn {
        if spring[q] != 0.0 {
            for &(ea, ca) in &maps[q] {
                for &(eb, cb) in &maps[q] {
                    if eb <= ea {
                        let ix = at_idx(&ptr, &first, ea, eb);
                        kmat[ix] += ca * cb * spring[q];
                    }
                }
            }
        }
    }
    for rs in &rot_springs {
        let nd = rs["n"].as_u64().unwrap_or(0) as usize;
        let v: Vec<f64> = nums(rs.get("v"));
        let sv = rs["s"].as_f64().unwrap_or(1.0);
        let lists = [maps[6 * nd + 3].clone(), maps[6 * nd + 4].clone(), maps[6 * nd + 5].clone()];
        for a in 0..3 {
            for b in 0..3 {
                for &(ea, ca) in &lists[a] {
                    for &(eb, cb) in &lists[b] {
                        if eb <= ea {
                            let ix = at_idx(&ptr, &first, ea, eb);
                            kmat[ix] += ca * cb * sv * v.get(a).copied().unwrap_or(0.0) * v.get(b).copied().unwrap_or(0.0);
                        }
                    }
                }
            }
        }
    }
    for i in 0..n {
        let fi = first[i];
        for j in fi..=i {
            let fj = first[j];
            let ij = at_idx(&ptr, &first, i, j);
            let mut s = kmat[ij];
            let kii = s;
            for k in fi.max(fj)..j {
                s -= kmat[at_idx(&ptr, &first, i, k)] * kmat[at_idx(&ptr, &first, j, k)];
            }
            if j < i {
                let jj = at_idx(&ptr, &first, j, j);
                kmat[ij] = s / kmat[jj];
            } else {
                if !(s > PIVOT_TOL * kii.abs()) || !(kii > 0.0) {
                    return match dof_of[i] {
                        DoF::Q(q) => {
                            json!({ "error": { "code": "mechanism", "node": nodes[q / 6].get("id"), "dof": q % 6 }, "warnings": warnings })
                        }
                        DoF::Floor(fi, a) => json!({
                            "error": { "code": "mechanism", "node": nodes[floor_nodes[fi][0]].get("id"), "dof": ([0, 1, 5][a]), "diaphragm": floors[fi].get("id") },
                            "warnings": warnings
                        }),
                    };
                }
                kmat[ij] = s.sqrt();
            }
        }
    }
    let maps_json: Vec<Value> = maps.iter().map(|m| json!(m.iter().map(|&(e, c)| json!([e, c])).collect::<Vec<_>>())).collect();
    json!({
        "model": model, "warnings": warnings, "mem": mem, "idx": idx_val, "P": p, "nn": nn, "n": n, "band": 0, "B": 0,
        "L": kmat, "eq": eq, "held": held, "idle": idle, "spring": spring, "edofs": Value::Null, "rotSprings": rot_springs,
        "shell": { "pl": pl, "floors": floors, "maps": maps_json, "meq": meq, "first": first, "ptr": ptr, "floorNodes": floor_nodes }
    })
}

fn solve_sky(prep: &Value, f: &[f64]) -> Vec<f64> {
    let n = prep.get("n").and_then(Value::as_u64).unwrap_or(0) as usize;
    let l: Vec<f64> = nums(prep.get("L"));
    let first: Vec<usize> = prep
        .pointer("/shell/first")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .map(|v| v as usize)
        .collect();
    let ptr: Vec<usize> =
        prep.pointer("/shell/ptr").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
    let mut y = f.to_vec();
    for i in 0..n {
        let mut s = y[i];
        for k in first[i]..i {
            s -= l[at_idx(&ptr, &first, i, k)] * y[k];
        }
        y[i] = s / l[at_idx(&ptr, &first, i, i)];
    }
    for i in (0..n).rev() {
        y[i] /= l[at_idx(&ptr, &first, i, i)];
        let xi = y[i];
        for k in first[i]..i {
            y[k] -= l[at_idx(&ptr, &first, i, k)] * xi;
        }
    }
    y
}
fn plate_loads(node_f: &mut [f64], pv: &Value, vec: [f64; 3]) {
    let nodes: Vec<usize> =
        pv.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
    let ca: Vec<f64> = nums(pv.get("ca"));
    for (c, &nd) in nodes.iter().enumerate() {
        let a_c = ca.get(c).copied().unwrap_or(0.0);
        for a in 0..3 {
            node_f[6 * nd + a] += a_c * vec[a];
        }
    }
}
/// `runShellSet(prep, set, X)`: solve one load set with the shell preparation (area loads, plate self-weight, rigid floors).
pub fn run_shell_set(prep: &Value, set: &Value) -> Value {
    let mem = prep.get("mem").and_then(Value::as_array).cloned().unwrap_or_default();
    let nn = prep.get("nn").and_then(Value::as_u64).unwrap_or(0) as usize;
    let n = prep.get("n").and_then(Value::as_u64).unwrap_or(0) as usize;
    let model = prep.get("model").cloned().unwrap_or(json!({}));
    let pl = prep.pointer("/shell/pl").and_then(Value::as_array).cloned().unwrap_or_default();
    let floors = prep.pointer("/shell/floors").and_then(Value::as_array).cloned().unwrap_or_default();
    let meq: Vec<i64> = prep.pointer("/shell/meq").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect();
    let maps: Vec<Vec<(usize, f64)>> = prep
        .pointer("/shell/maps")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|m| {
            m.as_array().into_iter().flatten().filter_map(|pair| Some((pair.get(0)?.as_u64()? as usize, pair.get(1)?.as_f64()?))).collect()
        })
        .collect();
    let entries_in = set.get("entries").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut entries: Vec<Value> = Vec::new();
    for e in &entries_in {
        let mut c = e.get("c").cloned().unwrap_or(json!({}));
        if let Some(obj) = c.as_object_mut() {
            let loads: Vec<Value> = obj
                .get("loads")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|l| l.get("type").and_then(Value::as_str) != Some("area"))
                .cloned()
                .collect();
            obj.insert("loads".to_string(), Value::Array(loads));
        }
        entries.push(json!({ "c": c, "f": e.get("f").cloned().unwrap_or(json!(1.0)) }));
    }
    let ls = crate::frame_solve::load_set(prep, &Value::Array(entries));
    let mut node_f: Vec<f64> = nums(ls.get("nodeF"));
    let mem_loads: Vec<Vec<Value>> =
        ls.get("memLoads").and_then(Value::as_array).into_iter().flatten().map(|a| a.as_array().cloned().unwrap_or_default()).collect();
    let plates_model: Vec<Value> = model.get("plates").and_then(Value::as_array).cloned().unwrap_or_default();
    let p_idx = |id: &str| plates_model.iter().position(|p| p.get("id").and_then(Value::as_str) == Some(id));
    for e in &entries_in {
        let c = e.get("c").cloned().unwrap_or(json!({}));
        let f = e.get("f").and_then(Value::as_f64).unwrap_or(1.0);
        if let Some(sw) = c.get("selfWeight").and_then(Value::as_f64) {
            for pv in &pl {
                let w = -sw * f * g(pv, "rho") * 1e-9 * crate::frame_model::G_ACC * g(pv, "t");
                if w != 0.0 {
                    plate_loads(&mut node_f, pv, [0.0, 0.0, w]);
                }
            }
        }
        for l in c.get("loads").and_then(Value::as_array).into_iter().flatten() {
            if l.get("type").and_then(Value::as_str) != Some("area") {
                continue;
            }
            let Some(k) = l.get("plate").and_then(Value::as_str).and_then(p_idx) else { continue };
            let Some(pv) = pl.get(k) else { continue };
            let ez: Vec<f64> = pv.pointer("/el/ax/ez").map(|v| nums(Some(v))).unwrap_or_default();
            let dir = l.get("dir").and_then(Value::as_str).unwrap_or("");
            let gv = match dir {
                "X" => [1.0, 0.0, 0.0],
                "Y" => [0.0, 1.0, 0.0],
                "Z" => [0.0, 0.0, 1.0],
                _ => [ez.first().copied().unwrap_or(0.0), ez.get(1).copied().unwrap_or(0.0), ez.get(2).copied().unwrap_or(0.0)],
            };
            let pval = g(l, "p") * f;
            plate_loads(&mut node_f, pv, [gv[0] * pval, gv[1] * pval, gv[2] * pval]);
        }
    }
    let mut pcs: Vec<Vec<f64>> = Vec::new();
    for (k, e) in mem.iter().enumerate() {
        let l = e.pointer("/ax/L").and_then(Value::as_f64).unwrap_or(0.0);
        let mut p = vec![0.0f64; 12];
        for pz in mem_loads.get(k).map(Vec::as_slice).unwrap_or(&[]) {
            let ep = crate::frame_solve::equivalent_loads(pz, l);
            if let Some(a) = ep.as_array() {
                for i in 0..12 {
                    p[i] += a.get(i).and_then(Value::as_f64).unwrap_or(0.0);
                }
            }
        }
        let cp = crate::frame_solve::condense_loads_val(e.get("c").unwrap_or(&Value::Null), &p);
        pcs.push(cp);
    }
    let mut fg = node_f.clone();
    for (k, e) in mem.iter().enumerate() {
        let t = nums(e.get("T"));
        let i = e.get("i").and_then(Value::as_u64).unwrap_or(0) as usize;
        let j = e.get("j").and_then(Value::as_u64).unwrap_or(0) as usize;
        let cp = &pcs[k];
        for blk in 0..4 {
            for r in 0..3 {
                let mut s = 0.0;
                for a in 0..3 {
                    s += t[a * 3 + r] * cp[blk * 3 + a];
                }
                fg[6 * if blk < 2 { i } else { j } + (blk % 2) * 3 + r] += s;
            }
        }
    }
    for q in 0..6 * nn {
        if prep.get("idle").and_then(|a| a.get(q)).is_some_and(|v| v == &json!(1)) && fg[q].abs() > 1e-9 {
            return json!({ "error": { "code": "mechanism", "node": model.pointer(&format!("/nodes/{}", q / 6)).and_then(|n| n.get("id")).cloned().unwrap_or(Value::Null), "dof": q % 6 } });
        }
    }
    for rs in prep.get("rotSprings").and_then(Value::as_array).into_iter().flatten() {
        let nd = rs.get("n").and_then(Value::as_u64).unwrap_or(0) as usize;
        let v: Vec<f64> = nums(rs.get("v"));
        let m = v.first().copied().unwrap_or(0.0) * fg[6 * nd + 3]
            + v.get(1).copied().unwrap_or(0.0) * fg[6 * nd + 4]
            + v.get(2).copied().unwrap_or(0.0) * fg[6 * nd + 5];
        if m.abs() > 1e-6 {
            let mut dof = 0usize;
            for a in 0..3 {
                if v.get(a).copied().unwrap_or(0.0).abs() > v.get(dof).copied().unwrap_or(0.0).abs() {
                    dof = a;
                }
            }
            return json!({ "error": { "code": "mechanism", "node": model.pointer(&format!("/nodes/{nd}")).and_then(|n| n.get("id")).cloned().unwrap_or(Value::Null), "dof": 3 + dof } });
        }
    }
    let mut fvec = vec![0.0f64; n];
    for q in 0..6 * nn {
        if fg[q] != 0.0 {
            for &(e, c) in &maps[q] {
                fvec[e] += c * fg[q];
            }
        }
    }
    let x = solve_sky(prep, &fvec);
    let mut u = vec![0.0f64; 6 * nn];
    for q in 0..6 * nn {
        let mut s = 0.0;
        for &(e, c) in &maps[q] {
            s += c * x[e];
        }
        u[q] = s;
    }
    let mut ends = vec![0.0f64; 12 * mem.len()];
    let mut reactions = vec![0.0f64; 6 * nn];
    for (k, e) in mem.iter().enumerate() {
        let t = nums(e.get("T"));
        let i = e.get("i").and_then(Value::as_u64).unwrap_or(0) as usize;
        let j = e.get("j").and_then(Value::as_u64).unwrap_or(0) as usize;
        let mut ul = [0.0f64; 12];
        for blk in 0..4 {
            let base = 6 * if blk < 2 { i } else { j } + (blk % 2) * 3;
            for a in 0..3 {
                ul[blk * 3 + a] = t[a * 3] * u[base] + t[a * 3 + 1] * u[base + 1] + t[a * 3 + 2] * u[base + 2];
            }
        }
        let kc: Vec<f64> = e.pointer("/c/k").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let cp = &pcs[k];
        for r in 0..12 {
            let mut s = -cp[r];
            for q in 0..12 {
                s += kc[r * 12 + q] * ul[q];
            }
            ends[12 * k + r] = s;
        }
        for rr in e.pointer("/c/rel").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64) {
            ends[12 * k + rr as usize] = 0.0;
        }
        for blk in 0..4 {
            for r in 0..3 {
                let mut s = 0.0;
                for a in 0..3 {
                    s += t[a * 3 + r] * ends[12 * k + blk * 3 + a];
                }
                reactions[6 * if blk < 2 { i } else { j } + (blk % 2) * 3 + r] += s;
            }
        }
    }
    let mut plates = vec![0.0f64; 8 * pl.len()];
    let mut plate_u: Vec<Vec<f64>> = Vec::new();
    for (k, pv) in pl.iter().enumerate() {
        let nodes: Vec<usize> =
            pv.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
        let mut ug = vec![0.0f64; 24];
        for (c, &nd) in nodes.iter().enumerate() {
            for d in 0..6 {
                ug[6 * c + d] = u[6 * nd + d];
            }
        }
        let kg: Vec<f64> = pv.pointer("/el/kg").map(|v| nums(Some(v))).unwrap_or_default();
        for r in 0..24 {
            let mut s = 0.0;
            for q in 0..24 {
                s += kg[r * 24 + q] * ug[q];
            }
            if let Some(&nd) = nodes.get(r / 6) {
                reactions[6 * nd + (r % 6)] += s;
            }
        }
        let Some(el) = pv.get("el").and_then(crate::plate_fem::PlateEl::from_json) else { continue };
        let ul = crate::plate_fem::to_local(&el, &ug);
        let res = crate::plate_fem::plate_resultants(&el, &ul, 0.0, 0.0);
        for (j, v) in res.iter().enumerate() {
            plates[8 * k + j] = *v;
        }
        plate_u.push(ul);
    }
    for q in 0..6 * nn {
        reactions[q] -= node_f[q];
    }
    let supported = |q: usize| -> bool {
        model.get("supports").and_then(Value::as_array).into_iter().flatten().any(|s| {
            let nd = s.get("node").and_then(Value::as_str).and_then(|id| idx_of(prep, id));
            nd == Some(q / 6)
                && (s.get("fix").and_then(|f| f.get(q % 6)).is_some_and(|v| crate::js::truthy(Some(v)))
                    || s.get("k").and_then(|k| k.get(q % 6)).and_then(Value::as_f64).is_some_and(|v| v != 0.0))
        })
    };
    for q in 0..6 * nn {
        if !supported(q) {
            reactions[q] = 0.0;
        }
    }
    let applied = crate::frame_solve::totals(prep, &node_f, &mem_loads);
    let p: Vec<[f64; 3]> = prep.get("P").map(pts_of).unwrap_or_default();
    let mut reacted = [0.0f64; 6];
    for nd in 0..nn {
        let [x0, y0, z0] = p.get(nd).copied().unwrap_or([0.0; 3]);
        let r = &reactions[6 * nd..6 * nd + 6];
        reacted[0] += r[0];
        reacted[1] += r[1];
        reacted[2] += r[2];
        reacted[3] += r[3] + y0 * r[2] - z0 * r[1];
        reacted[4] += r[4] + z0 * r[0] - x0 * r[2];
        reacted[5] += r[5] + x0 * r[1] - y0 * r[0];
    }
    let masters: Vec<f64> = (0..3 * floors.len())
        .map(|k| meq.get(k).copied().filter(|&e| e >= 0).and_then(|e| x.get(e as usize)).copied().unwrap_or(0.0))
        .collect();
    json!({ "u": u, "ends": ends, "reactions": reactions, "loads": mem_loads, "applied": applied, "reacted": reacted,
        "plates": plates, "plateU": plate_u, "masters": masters })
}

/// `combineShell(prep, list, out)`: add plate results, plate local dofs and floor masters to a linear combination.
pub fn combine_shell(prep: &Value, list: &Value, out: &mut Value) {
    let np = prep.pointer("/shell/pl").and_then(Value::as_array).map_or(0, Vec::len);
    let nf = prep.pointer("/shell/floors").and_then(Value::as_array).map_or(0, Vec::len);
    let mut plates = vec![0.0f64; 8 * np];
    let mut plate_u = vec![vec![0.0f64; 24]; np];
    let mut masters = vec![0.0f64; 3 * nf];
    for item in list.as_array().into_iter().flatten() {
        let f = item.get("f").and_then(Value::as_f64).unwrap_or(0.0);
        let r = item.get("R").cloned().unwrap_or(Value::Null);
        let rp = nums(r.get("plates"));
        for q in 0..plates.len() {
            plates[q] += f * rp.get(q).copied().unwrap_or(0.0);
        }
        if let Some(us) = r.get("plateU").and_then(Value::as_array) {
            for (k, ul) in us.iter().enumerate() {
                if let Some(slot) = plate_u.get_mut(k) {
                    let a = nums(Some(ul));
                    for q in 0..24 {
                        slot[q] += f * a.get(q).copied().unwrap_or(0.0);
                    }
                }
            }
        }
        let rm = nums(r.get("masters"));
        for q in 0..masters.len() {
            masters[q] += f * rm.get(q).copied().unwrap_or(0.0);
        }
    }
    if let Some(obj) = out.as_object_mut() {
        obj.insert("plates".to_string(), json!(plates));
        obj.insert("plateU".to_string(), json!(plate_u));
        obj.insert("masters".to_string(), json!(masters));
    }
}
/// `plateCentre(prep, R, k)`: the 8 resultants `[Nx Ny Nxy Mx My Mxy Qx Qy]` of plate k.
pub fn plate_centre(prep: &Value, r: &Value, k: usize) -> Vec<f64> {
    let _ = prep;
    let a = nums(r.get("plates"));
    (0..8).map(|i| a.get(8 * k + i).copied().unwrap_or(0.0)).collect()
}
fn plane_fit(pts: &[[f64; 2]], vals: &[[f64; 8]]) -> [f64; 8] {
    let mut s = [0.0f64; 9];
    for p in pts {
        let row = [1.0, p[0], p[1]];
        for i in 0..3 {
            for j in 0..3 {
                s[i * 3 + j] += row[i] * row[j];
            }
        }
    }
    let det = |m: [f64; 9]| m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6]) + m[2] * (m[3] * m[7] - m[4] * m[6]);
    let d = det(s);
    let mut out = [0.0f64; 8];
    for c in 0..8 {
        let mut b = [0.0f64; 3];
        for (k, p) in pts.iter().enumerate() {
            let v = vals.get(k).and_then(|x| x.get(c)).copied().unwrap_or(0.0);
            b[0] += v;
            b[1] += p[0] * v;
            b[2] += p[1] * v;
        }
        out[c] =
            if d.abs() < 1e-300 { b[0] / pts.len().max(1) as f64 } else { det([b[0], s[1], s[2], b[1], s[4], s[5], b[2], s[7], s[8]]) / d };
    }
    out
}
/// `plateNodeResults(prep, R)`: smoothed corner values per node in each same-axes plate group (patch plane fit on edges).
pub fn plate_node_results(prep: &Value, r: &Value) -> Value {
    let pl = prep.pointer("/shell/pl").and_then(Value::as_array).cloned().unwrap_or_default();
    let p = prep.get("P").map(pts_of).unwrap_or_default();
    let plate_u: Vec<Vec<f64>> = r.get("plateU").and_then(Value::as_array).into_iter().flatten().map(|u| nums(Some(u))).collect();
    let key_of = |pv: &Value| -> String {
        pv.pointer("/el/ax/ez")
            .map(|v| nums(Some(v)).iter().map(|x| (x * 1e6).round() as i64).map(|x| x.to_string()).collect::<Vec<_>>().join(","))
            .unwrap_or_default()
    };
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (k, pv) in pl.iter().enumerate() {
        let kk = key_of(pv);
        if let Some(g) = groups.iter_mut().find(|(s, _)| *s == kk) {
            g.1.push(k);
        } else {
            groups.push((kk, vec![k]));
        }
    }
    let gauss: Vec<[[f64; 8]; 4]> = pl
        .iter()
        .enumerate()
        .map(|(k, pv)| {
            let Some(el) = pv.get("el").and_then(crate::plate_fem::PlateEl::from_json) else { return [[0.0; 8]; 4] };
            crate::plate_fem::plate_gauss_resultants(&el, plate_u.get(k).map(Vec::as_slice).unwrap_or(&[]))
        })
        .collect();
    let mut out = serde_json::Map::new();
    for (kk, list) in &groups {
        let mut at: Vec<(usize, Vec<(usize, usize)>)> = Vec::new();
        let mut edge_count: std::collections::BTreeMap<(usize, usize), usize> = std::collections::BTreeMap::new();
        for &k in list {
            let nodes: Vec<usize> =
                pl[k].get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
            for c in 0..4 {
                let nd = nodes[c];
                if let Some(e) = at.iter_mut().find(|(n, _)| *n == nd) {
                    e.1.push((k, c));
                } else {
                    at.push((nd, vec![(k, c)]));
                }
                let nx = nodes[(c + 1) % 4];
                let e = (nd.min(nx), nd.max(nx));
                *edge_count.entry(e).or_insert(0) += 1;
            }
        }
        let mut on_edge: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
        for (&(a, b), &cnt) in &edge_count {
            if cnt == 1 {
                on_edge.insert(a);
                on_edge.insert(b);
            }
        }
        for (nd, uses) in &at {
            let values: [f64; 8] = if !on_edge.contains(nd) {
                let mut v = [0.0f64; 8];
                for &(k, c) in uses {
                    let ex = crate::plate_fem::extrapolate(&gauss[k])[c];
                    for a in 0..8 {
                        v[a] += ex[a] / uses.len() as f64;
                    }
                }
                v
            } else {
                let mut ring: Vec<usize> = Vec::new();
                for &(k, _) in uses {
                    let nodes: Vec<usize> = pl[k]
                        .get("nodes")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_u64)
                        .map(|v| v as usize)
                        .collect();
                    for &n2 in &nodes {
                        if let Some((_, uses2)) = at.iter().find(|(n, _)| *n == n2) {
                            for &(k2, _) in uses2 {
                                if !ring.contains(&k2) {
                                    ring.push(k2);
                                }
                            }
                        }
                    }
                }
                let (k0, _) = uses[0];
                let ax0 = pl[k0].pointer("/el/ax").and_then(crate::plate_fem::axes_from_json);
                let p0 = p.get(*nd).copied().unwrap_or([0.0; 3]);
                let mut pts: Vec<[f64; 2]> = Vec::new();
                let mut vals: Vec<[f64; 8]> = Vec::new();
                if let Some(ax0) = ax0 {
                    for k in ring {
                        let Some(a2) = pl[k].pointer("/el/ax").and_then(crate::plate_fem::axes_from_json) else { continue };
                        let d = [a2.c[0] - p0[0], a2.c[1] - p0[1], a2.c[2] - p0[2]];
                        let ox = d[0] * ax0.ex[0] + d[1] * ax0.ex[1] + d[2] * ax0.ex[2];
                        let oy = d[0] * ax0.ey[0] + d[1] * ax0.ey[1] + d[2] * ax0.ey[2];
                        for (q, gp) in crate::plate_fem::gauss_points(&a2).iter().enumerate() {
                            pts.push([ox + gp[0], oy + gp[1]]);
                            vals.push(gauss[k][q]);
                        }
                    }
                }
                plane_fit(&pts, &vals)
            };
            let entry = json!({ "axes": kk, "values": values, "plates": uses.len(), "edge": on_edge.contains(nd) });
            if let Some(a) = out.entry(nd.to_string()).or_insert_with(|| json!([])).as_array_mut() {
                a.push(entry);
            }
        }
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn plate_only_shell_oracle() {
        let fixed = json!([true, true, true, true, true, true]);
        let model = json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [
                {"id":"a","x":0,"y":0,"z":0},{"id":"b","x":2000,"y":0,"z":0},
                {"id":"c","x":2000,"y":2000,"z":0},{"id":"d","x":0,"y":2000,"z":0}
            ],
            "materials": [{"id":"co","name":"co","E":30000,"G":12500,"rho":2400}],
            "sections": [], "members": [],
            "supports": [{"node":"a","fix":fixed},{"node":"b","fix":fixed}],
            "plates": [{"id":"p1","nodes":["a","b","c","d"],"t":150,"material":"co"}],
            "cases": [{"id":"c1","name":"Load","kind":"live","selfWeight":0,"loads":[{"type":"area","plate":"p1","dir":"Z","p":-0.01}]}],
            "combos": []
        });
        let sol = crate::frame_solve::solve_frame(&model, None, None);
        assert_eq!(sol["ok"], json!(true), "{}", sol);
        assert_eq!(sol["dofs"], json!(12));
        let r = sol.pointer("/results/case:c1").cloned().unwrap_or(Value::Null);
        let near = |a: f64, b: f64, t: f64| assert!((a - b).abs() <= t, "{a} vs {b}");
        near(r["u"][12 + 2].as_f64().unwrap_or(0.0), -2.35215617861, 1e-8);
        near(r["plates"][3].as_f64().unwrap_or(0.0), -654.205607477, 1e-6);
        near(r["plates"][4].as_f64().unwrap_or(0.0), -10000.0, 1e-6);
        near(r["plates"][7].as_f64().unwrap_or(0.0), -10.0, 1e-9);
        near(r["reactions"][2].as_f64().unwrap_or(0.0), 20000.0, 1e-6);
        near(r["applied"][2].as_f64().unwrap_or(0.0), -40000.0, 1e-6);
        let prep = &sol["prep"];
        let nr = plate_node_results(prep, &r);
        let n2 = nr.get("2").and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(n2.len(), 1);
        assert_eq!(n2[0]["axes"], json!("0,0,1000000"));
        assert_eq!(n2[0]["edge"], json!(true));
        assert_eq!(n2[0]["plates"], json!(1));
        near(n2[0]["values"][4].as_f64().unwrap_or(0.0), -9719.626168, 1e-5);
        let centre = plate_centre(prep, &r, 0);
        near(centre[4], -10000.0, 1e-6);
    }
    #[test]
    fn shell_prepare_and_solve_oracle() {
        let fixed = json!([true, true, true, true, true, true]);
        let rigid = json!([false, false, false, false, false, false]);
        let model = json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [
                {"id":"n0","x":0,"y":0,"z":0},{"id":"n1","x":3000,"y":0,"z":0},{"id":"n2","x":3000,"y":3000,"z":0},{"id":"n3","x":0,"y":3000,"z":0},
                {"id":"n4","x":0,"y":0,"z":3000},{"id":"n5","x":3000,"y":0,"z":3000},{"id":"n6","x":3000,"y":3000,"z":3000},{"id":"n7","x":0,"y":3000,"z":3000}
            ],
            "materials": [{"id":"st","name":"st","E":200000,"G":77000,"rho":7850},{"id":"co","name":"co","E":30000,"G":12500,"rho":2400}],
            "sections": [{"id":"s1","name":"s1","A":9000,"Iy":3.2e8,"Iz":2.1e7,"J":1e6}],
            "members": [
                {"id":"m0","i":"n0","j":"n4","section":"s1","material":"st","roll":0,"rel":{"i":rigid,"j":rigid}},
                {"id":"m1","i":"n1","j":"n5","section":"s1","material":"st","roll":0,"rel":{"i":rigid,"j":rigid}},
                {"id":"m2","i":"n2","j":"n6","section":"s1","material":"st","roll":0,"rel":{"i":rigid,"j":rigid}},
                {"id":"m3","i":"n3","j":"n7","section":"s1","material":"st","roll":0,"rel":{"i":rigid,"j":rigid}}
            ],
            "supports": [{"node":"n0","fix":fixed},{"node":"n1","fix":fixed},{"node":"n2","fix":fixed},{"node":"n3","fix":fixed}],
            "plates": [{"id":"p1","nodes":["n4","n5","n6","n7"],"t":150,"material":"co"}],
            "diaphragms": [{"id":"F1","name":"Floor 1","z":3000,"nodes":["n4","n5","n6","n7"]}],
            "cases": [
                {"id":"c1","name":"Dead","kind":"dead","selfWeight":0,"loads":[{"type":"area","plate":"p1","dir":"Z","p":-0.002}]},
                {"id":"c2","name":"SW","kind":"dead","selfWeight":0.01,"loads":[]}
            ],
            "combos": []
        });
        let sol = crate::frame_solve::solve_frame(&model, None, None);
        assert_eq!(sol["ok"], json!(true), "{}", sol);
        assert_eq!(sol["dofs"], json!(15));
        assert_eq!(sol["band"], json!(0));
        let c1 = &sol.pointer("/results/case:c1").cloned().unwrap_or(Value::Null);
        let near = |a: f64, b: f64, t: f64| assert!((a - b).abs() <= t, "{a} vs {b}");
        near(c1["u"][6 * 4 + 2].as_f64().unwrap_or(0.0), -0.0075, 1e-12);
        near(c1["ends"][0].as_f64().unwrap_or(0.0), 4500.0, 1e-9);
        near(c1["applied"][2].as_f64().unwrap_or(0.0), -18000.0, 1e-6);
        near(c1["reacted"][2].as_f64().unwrap_or(0.0), 18000.0, 1e-6);
        near(c1["plates"][3].as_f64().unwrap_or(0.0), 0.0, 1e-12);
        let c2 = &sol.pointer("/results/case:c2").cloned().unwrap_or(Value::Null);
        near(c2["u"][6 * 4 + 2].as_f64().unwrap_or(0.0), -0.000149710770563, 1e-13);
        near(c2["ends"][0].as_f64().unwrap_or(0.0), 100.219059675, 1e-6);
        near(c2["applied"][2].as_f64().unwrap_or(0.0), -400.8762387, 1e-4);
        let prep = &sol["prep"];
        let nr = plate_node_results(prep, c2);
        let n4 = nr.get("4").and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(n4.len(), 1);
        assert_eq!(n4[0]["axes"], json!("0,0,1000000"));
        assert_eq!(n4[0]["edge"], json!(true));
        assert_eq!(n4[0]["plates"], json!(1));
        let centre = plate_centre(prep, c1, 0);
        near(centre[3], 0.0, 1e-12);
    }
    #[test]
    fn story_drifts_oracle() {
        let prep = json!({
            "P": [[0,0,0],[0,0,4000],[0,0,8000]],
            "idx": { "n0": 0, "n1": 1, "n2": 2 },
            "model": { "supports": [{ "node": "n0" }], "nodes": [{ "id": "n0" }, { "id": "n1" }, { "id": "n2" }] },
            "shell": { "floors": [
                { "id": "F1", "name": "F1", "z": 4000, "nodes": [1], "xm": 0, "ym": 0, "k": 0 },
                { "id": "F2", "name": "F2", "z": 8000, "nodes": [2], "xm": 0, "ym": 0, "k": 1 }
            ] }
        });
        let r = json!({ "masters": [0.001, 0.0005, 0.0001, 0.002, -0.0004, -0.0002] });
        let d = story_drifts(&prep, &r);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0]["id"], json!("F1"));
        assert_eq!(d[0]["h"].as_f64(), Some(4000.0));
        assert_eq!(d[0]["dx"].as_f64(), Some(0.001));
        assert_eq!(d[0]["dy"].as_f64(), Some(0.0005));
        assert!((d[0]["maxX"]["value"].as_f64().unwrap_or(0.0) - 0.001).abs() < 1e-12);
        assert_eq!(d[0]["maxX"]["node"], json!("n1"));
        assert_eq!(d[1]["below"], json!("F1"));
        assert!((d[1]["dx"].as_f64().unwrap_or(0.0) - 0.001).abs() < 1e-12);
        assert!((d[1]["dy"].as_f64().unwrap_or(0.0) + 0.0009).abs() < 1e-12);
        assert_eq!(d[1]["maxY"]["node"], json!("n2"));
        assert!((d[1]["maxY"]["value"].as_f64().unwrap_or(0.0) + 0.0009).abs() < 1e-12);
    }
}
