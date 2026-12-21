//! asm-mirror.js — mirrored components in an assembly (0.14 MW.232; 0.14 MW.557 sub-assembly sets; DOM-free):
//! `asm.mirrors = [{ id, source, copy, plane, mode, sym?, set?, sub? }]`; the copy's place is R · W · S (R the
//! reflection in the chosen plane, W where the source sits, S the part's own mirror or x → −x for the opposite hand).
//! Ported: `mirrorOf`, `det3`, `symmetryPlane`, `syncMirrors`, `addMirror`, `mirrorSetOf`, `addMirrorSub`,
//! `breakMirrorSet`, `deleteMirrorSet`, `breakMirror`, `deleteMirror`, `mirrorDrop`, `worldPlane`, `mirrorPlace`,
//! `placeMirrors` and `readMirrors`.

use crate::asm;
use crate::asm_clash::BTree;
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::readers::{self, Ctx};
use crate::vec::{self as v, M4, V3};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const MAX_MIRRORS: usize = 500;
pub const SYM_TOL: f64 = 1e-3;
const SYM_SAMPLES: usize = 4000;
pub const FLIP_X: M4 = [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

fn by_id<'a>(asm: &'a Value, id: &str) -> Option<&'a Value> {
    jv::arr(asm.get("instances")).iter().find(|i| i.get("id").and_then(Value::as_str) == Some(id))
}

fn m4_from(v: Option<&Value>) -> M4 {
    let a = jv::arr(v);
    let mut m = [f64::NAN; 16];
    for (i, x) in m.iter_mut().enumerate() {
        *x = jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    }
    m
}

fn as_vec3(v: Option<&Value>) -> V3 {
    let a = jv::arr(v);
    let g = |i: usize| jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    [g(0), g(1), g(2)]
}

fn next_seq(asm: &mut Value) -> f64 {
    let n = jv::as_num(asm.get("seq")).unwrap_or(f64::NAN);
    jv::set(asm, "seq", jv::num(n + 1.0));
    n
}

fn world_get(world: &[(String, M4)], id: &str) -> Option<M4> {
    world.iter().find(|(k, _)| k == id).map(|(_, m)| *m)
}

fn world_set(world: &mut Vec<(String, M4)>, id: &str, m: M4) {
    if let Some(e) = world.iter_mut().find(|(k, _)| k == id) {
        e.1 = m;
    } else {
        world.push((id.to_string(), m));
    }
}

fn clean_num_zero(x: f64, tol: f64) -> f64 {
    if x.abs() < tol { 0.0 } else { x }
}

/// `mirrorOf(asm, instId)`: the mirror record whose copy is this instance, or null.
pub fn mirror_of(asm: &Value, inst_id: &str) -> Value {
    jv::arr(asm.get("mirrors")).iter().find(|m| m.get("copy").and_then(Value::as_str) == Some(inst_id)).cloned().unwrap_or(Value::Null)
}

/// `det3(m)`: the determinant of the upper 3×3 of a column-major 4×4.
pub fn det3(m: &[f64]) -> f64 {
    let g = |i: usize| m.get(i).copied().unwrap_or(f64::NAN);
    g(0) * (g(5) * g(10) - g(6) * g(9)) - g(4) * (g(1) * g(10) - g(2) * g(9)) + g(8) * (g(1) * g(6) - g(2) * g(5))
}

fn sub3(a: V3, b: V3) -> V3 {
    v::sub(a, b)
}

/// Squared distance from p to the triangle (a, b, c) (Ericson, Real-Time Collision Detection 5.1.5).
fn dist_tri(p: V3, a: V3, b: V3, c: V3) -> f64 {
    let ab = sub3(b, a);
    let ac = sub3(c, a);
    let ap = sub3(p, a);
    let d1 = v::dot(ab, ap);
    let d2 = v::dot(ac, ap);
    let to = |q: V3| {
        let w = sub3(p, q);
        v::dot(w, w)
    };
    if d1 <= 0.0 && d2 <= 0.0 {
        return to(a);
    }
    let bp = sub3(p, b);
    let d3 = v::dot(ab, bp);
    let d4 = v::dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return to(b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return to(v::add(a, v::mul(ab, d1 / (d1 - d3))));
    }
    let cp = sub3(p, c);
    let d5 = v::dot(ab, cp);
    let d6 = v::dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return to(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return to(v::add(a, v::mul(ac, d2 / (d2 - d6))));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return to(v::add(b, v::mul(sub3(c, b), (d4 - d3) / (d4 - d3 + d5 - d6))));
    }
    let den = 1.0 / (va + vb + vc);
    to(v::add(a, v::add(v::mul(ab, vb * den), v::mul(ac, vc * den))))
}

/// Eigenvectors of a symmetric 3×3 (Jacobi turns), returned as columns.
fn eigen(m: [[f64; 3]; 3]) -> [V3; 3] {
    let mut a = m;
    let mut e = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..30 {
        for (p, q) in [(0usize, 1usize), (0, 2), (1, 2)] {
            if a[p][q].abs() < 1e-300 {
                continue;
            }
            let th = 0.5 * js::atan2(2.0 * a[p][q], a[q][q] - a[p][p]);
            let c = js::cos(th);
            let s = js::sin(th);
            for k in 0..3 {
                let (x, y) = (a[k][p], a[k][q]);
                a[k][p] = c * x - s * y;
                a[k][q] = s * x + c * y;
            }
            for k in 0..3 {
                let (x, y) = (a[p][k], a[q][k]);
                a[p][k] = c * x - s * y;
                a[q][k] = s * x + c * y;
            }
            for k in 0..3 {
                let (x, y) = (e[k][p], e[k][q]);
                e[k][p] = c * x - s * y;
                e[k][q] = s * x + c * y;
            }
        }
    }
    [[e[0][0], e[1][0], e[2][0]], [e[0][1], e[1][1], e[2][1]], [e[0][2], e[1][2], e[2][2]]]
}

fn offer(cands: &mut Vec<V3>, n: V3) {
    if v::len(n) > 0.5 && cands.len() < 40 && !cands.iter().any(|m| v::dot(*m, n).abs() > 1.0 - 1e-8) {
        cands.push(v::norm(n));
    }
}

/// `symmetryPlane(build)`: the part's own mirror plane within the tolerance, or null.
pub fn symmetry_plane(build: &Value) -> Value {
    let Some(mesh) = build.get("mesh").filter(|m| jv::truthy(Some(m))) else { return Value::Null };
    let ind_raw = jv::arr(mesh.get("indices"));
    if ind_raw.is_empty() {
        return Value::Null;
    }
    let p: Vec<f64> = jv::arr(mesh.get("positions")).iter().map(|x| jv::as_num(Some(x)).unwrap_or(f64::NAN)).collect();
    let ind: Vec<usize> = ind_raw.iter().map(|x| jv::as_num(Some(x)).unwrap_or(0.0) as usize).collect();
    let nt = ind.len() / 3;
    let pt = |i: usize| {
        [
            p.get(i * 3).copied().unwrap_or(f64::NAN),
            p.get(i * 3 + 1).copied().unwrap_or(f64::NAN),
            p.get(i * 3 + 2).copied().unwrap_or(f64::NAN),
        ]
    };
    struct Tri {
        v: [V3; 3],
        n: V3,
        a: f64,
        cen: V3,
    }
    let mut boxes: Vec<f64> = vec![0.0; nt * 6];
    let mut tris: Vec<Tri> = Vec::with_capacity(nt);
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut area = 0.0f64;
    let mut c = [0.0f64; 3];
    for k in 0..nt {
        let vv = [pt(ind[k * 3]), pt(ind[k * 3 + 1]), pt(ind[k * 3 + 2])];
        let n = v::cross(v::sub(vv[1], vv[0]), v::sub(vv[2], vv[0]));
        let a = v::len(n) / 2.0;
        let cen = v::mul(v::add(v::add(vv[0], vv[1]), vv[2]), 1.0 / 3.0);
        tris.push(Tri { v: vv, n: v::norm(n), a, cen });
        area += a;
        for j in 0..3 {
            c[j] += cen[j] * a;
            let mn = js::min_of([vv[0][j], vv[1][j], vv[2][j]]);
            let mx = js::max_of([vv[0][j], vv[1][j], vv[2][j]]);
            boxes[k * 6 + j] = mn;
            boxes[k * 6 + 3 + j] = mx;
            lo[j] = js::min(lo[j], mn);
            hi[j] = js::max(hi[j], mx);
        }
    }
    let o = v::mul(c, 1.0 / area);
    let tol = js::max(1e-3, SYM_TOL * v::len(v::sub(hi, lo)));
    let mut s = [[0.0f64; 3]; 3];
    for q in &tris {
        let w = [v::sub(q.v[0], o), v::sub(q.v[1], o), v::sub(q.v[2], o)];
        let sum = v::add(v::add(w[0], w[1]), w[2]);
        for a in 0..3 {
            for b in 0..3 {
                s[a][b] += q.a / 12.0 * (sum[a] * sum[b] + w[0][a] * w[0][b] + w[1][a] * w[1][b] + w[2][a] * w[2][b]);
            }
        }
    }
    let mut cands: Vec<V3> = vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for e in eigen(s) {
        offer(&mut cands, e);
    }
    for f in jv::arr(build.get("faces")) {
        if jv::is_str(f.get("type"), "plane") && jv::truthy(f.get("n")) {
            offer(&mut cands, as_vec3(f.get("n")));
        }
        if let Some(axis) = f.get("axis").filter(|x| jv::truthy(Some(x))) {
            let d = axis.get("d").cloned();
            if jv::truthy(d.as_ref()) {
                offer(&mut cands, as_vec3(d.as_ref()));
            }
        }
    }
    let tree = BTree::new(boxes);
    let step = std::cmp::max(1, nt / SYM_SAMPLES);
    let on = |p: V3, nd: Option<V3>| -> bool {
        let mut found = false;
        tree.find_box([p[0] - tol, p[1] - tol, p[2] - tol], [p[0] + tol, p[1] + tol, p[2] + tol], |k| {
            let q = &tris[k];
            if let Some(nd) = nd
                && v::dot(q.n, nd) < 0.7
            {
                return false;
            }
            if dist_tri(p, q.v[0], q.v[1], q.v[2]) > tol * tol {
                return false;
            }
            found = true;
            true
        });
        found
    };
    for n in &cands {
        let n = *n;
        let refl = |p: V3| -> V3 { v::sub(p, v::mul(n, 2.0 * v::dot(v::sub(p, o), n))) };
        let mut ok = true;
        let mut k = 0usize;
        while ok && k < nt {
            let q = &tris[k];
            if q.a > 1e-12 {
                ok = on(refl(q.cen), Some(v::sub(q.n, v::mul(n, 2.0 * v::dot(q.n, n)))))
                    && on(refl(q.v[0]), None)
                    && on(refl(q.v[1]), None)
                    && on(refl(q.v[2]), None);
            }
            k += step;
        }
        if ok {
            let oo: Vec<f64> = o.iter().map(|x| clean_num_zero(*x, 1e-9)).collect();
            let nn: Vec<f64> = n.iter().map(|x| clean_num_zero(*x, 1e-12)).collect();
            return jv::obj(vec![("o", jv::nums(&oo)), ("n", jv::nums(&nn))]);
        }
    }
    Value::Null
}

fn hand_name(src_entry: &Value) -> String {
    js::slice16(&t("mw232.mirror.name", &[("name", F::S(js::string_of(src_entry.get("name"))))]), 120)
}

fn hand_part(src_entry: &Value) -> Value {
    let mut part = src_entry.get("part").cloned().unwrap_or(Value::Null);
    jv::set(&mut part, "name", hand_name(src_entry).into());
    jv::set(&mut part, "mirrored", true.into());
    jv::del(&mut part, "mate");
    part
}

fn hand_pid(asm: &mut Value, src_pid: &str) -> String {
    if let Some(o) = asm.get("parts").and_then(Value::as_object)
        && let Some((k, _)) = o.iter().find(|(_, e)| e.get("handedOf").and_then(Value::as_str) == Some(src_pid))
    {
        return k.clone();
    }
    let src = asm.get("parts").and_then(|p| p.get(src_pid)).cloned().unwrap_or(Value::Null);
    let pid = format!("p{}", js::num_str(next_seq(asm)));
    let mut entry = jv::obj(vec![("name", hand_name(&src).into()), ("part", hand_part(&src)), ("handedOf", src_pid.into())]);
    if jv::truthy(src.get("material")) {
        jv::set(&mut entry, "material", src.get("material").cloned().unwrap_or(Value::Null));
    }
    if let Some(ps) = asm.get_mut("parts") {
        jv::set(ps, &pid, entry);
    }
    pid
}

fn without_keys(v: &Value, keys: &[&str]) -> Value {
    let Some(o) = v.as_object() else { return v.clone() };
    let mut out = jv::Obj::new();
    for (k, x) in o {
        if !keys.contains(&k.as_str()) {
            out.insert(k.clone(), x.clone());
        }
    }
    Value::Object(out)
}

fn bare(part: &Value) -> String {
    jv::stringify(&without_keys(part, &["mirrored", "name"]))
}

fn material_json(v: Option<&Value>) -> String {
    match v.filter(|x| jv::truthy(Some(x))) {
        Some(m) => jv::stringify(m),
        None => "null".into(),
    }
}

/// `syncMirrors(asm)`: true when a part was remade (the source changed or was replaced).
pub fn sync_mirrors(asm: &mut Value) -> bool {
    let mut changed = false;
    let mirrors: Vec<Value> = jv::arr(asm.get("mirrors")).to_vec();
    for m in &mirrors {
        if !jv::is_str(m.get("mode"), "hand") {
            continue;
        }
        let source = by_id(asm, jv::s(m, "source")).cloned();
        let copy = by_id(asm, jv::s(m, "copy")).cloned();
        let (Some(source), Some(copy)) = (source, copy) else { continue };
        let copy_id = js::str_of(copy.get("id"));
        let copy_part = js::str_of(copy.get("part"));
        let src_part = js::str_of(source.get("part"));
        let handed =
            asm.get("parts").and_then(|p| p.get(&copy_part)).and_then(|e| e.get("handedOf")).and_then(Value::as_str).map(str::to_string);
        if handed.as_deref() != Some(src_part.as_str()) {
            let was = copy_part.clone();
            let new_pid = hand_pid(asm, &src_part);
            if let Some(inst) = asm
                .get_mut("instances")
                .and_then(Value::as_array_mut)
                .and_then(|a| a.iter_mut().find(|i| i.get("id").and_then(Value::as_str) == Some(copy_id.as_str())))
            {
                jv::set(inst, "part", new_pid.into());
            }
            let still_used = jv::arr(asm.get("instances")).iter().any(|i| i.get("part").and_then(Value::as_str) == Some(was.as_str()));
            if !still_used && let Some(ps) = asm.get_mut("parts").and_then(Value::as_object_mut) {
                ps.remove(&was);
            }
            changed = true;
        }
    }
    let keys: Vec<String> = asm.get("parts").and_then(Value::as_object).map(|o| o.keys().cloned().collect()).unwrap_or_default();
    for k in keys {
        let rec = asm.get("parts").and_then(|p| p.get(&k)).cloned().unwrap_or(Value::Null);
        let Some(handed) = rec.get("handedOf").and_then(Value::as_str) else { continue };
        let Some(src) = asm.get("parts").and_then(|p| p.get(handed)).cloned() else { continue };
        let src_mat = material_json(src.get("material"));
        let rec_mat = material_json(rec.get("material"));
        let mut rec = rec;
        if src_mat != rec_mat {
            if jv::truthy(src.get("material")) {
                jv::set(&mut rec, "material", src.get("material").cloned().unwrap_or(Value::Null));
            } else {
                jv::del(&mut rec, "material");
            }
            changed = true;
        }
        let src_part = src.get("part").cloned().unwrap_or(Value::Null);
        let plain = without_keys(&src_part, &["mate"]);
        let rec_part = rec.get("part").cloned().unwrap_or(Value::Null);
        let hn = hand_name(&src);
        let name_now = rec_part.get("name").and_then(Value::as_str).map(str::to_string);
        if bare(&rec_part) != bare(&plain) || name_now.as_deref() != Some(hn.as_str()) {
            let hp = hand_part(&src);
            let nm = hp.get("name").cloned().unwrap_or(Value::Null);
            jv::set(&mut rec, "part", hp);
            jv::set(&mut rec, "name", nm);
            changed = true;
        }
        if let Some(ps) = asm.get_mut("parts") {
            jv::set(ps, &k, rec);
        }
    }
    changed
}

fn check_plane(asm: &Value, plane: &Value, copy: Option<&str>) -> Result<(), String> {
    let err = || t("mw232.mirror.err_plane", &[]);
    if jv::is_str(plane.get("kind"), "base") {
        let axis_ok = matches!(plane.get("axis").and_then(Value::as_str), Some("x" | "y" | "z"));
        let off_ok = jv::finite(plane.get("offset")).is_some_and(|x| x.abs() < 1e9);
        if !axis_ok || !off_ok {
            return Err(err());
        }
        return Ok(());
    }
    if jv::is_str(plane.get("kind"), "face") {
        let inst = plane.get("inst").and_then(Value::as_str);
        let on = inst.and_then(|id| by_id(asm, id));
        let bad = on.is_none()
            || !jv::truthy(plane.get("plane"))
            || on.is_some_and(|o| jv::truthy(o.get("mir")))
            || (copy.is_some() && inst == copy);
        if bad {
            return Err(err());
        }
        return Ok(());
    }
    Err(err())
}

/// `addMirror(asm, sourceId, { plane, mode, sym, set })` → the mirror record.
pub fn add_mirror(asm: &mut Value, source_id: &str, opts: Option<&Value>) -> Result<Value, String> {
    let o = opts.unwrap_or(&Value::Null);
    let plane = o.get("plane").cloned().unwrap_or(Value::Null);
    let mode_v = match o.get("mode") {
        None => Value::String("hand".into()),
        Some(m) => m.clone(),
    };
    let sym_v = o.get("sym").cloned().unwrap_or(Value::Null);
    let set_v = o.get("set").cloned().unwrap_or(Value::Null);
    let source = by_id(asm, source_id).cloned().ok_or_else(|| t("mw9.err_source", &[]))?;
    let sname = || F::S(js::string_of(source.get("name")));
    if jv::truthy(source.get("pat")) || jv::truthy(source.get("mir")) || jv::truthy(source.get("hs")) {
        return Err(t("mw232.mirror.err_source_derived", &[("name", sname())]));
    }
    if jv::truthy(source.get("sub")) && !jv::truthy(Some(&set_v)) {
        return Err(t("mw232.mirror.err_source_sub", &[("name", sname())]));
    }
    let src_pid = js::str_of(source.get("part"));
    let mirrored = asm
        .get("parts")
        .and_then(|p| p.get(&src_pid))
        .and_then(|e| e.get("part"))
        .and_then(|p| p.get("mirrored"))
        .is_some_and(|x| jv::truthy(Some(x)));
    if mirrored {
        return Err(t("mw232.mirror.err_source_mirrored", &[("name", sname())]));
    }
    if jv::arr(asm.get("mirrors")).len() >= MAX_MIRRORS {
        return Err(t("mw232.mirror.err_too_many", &[("max", F::N(MAX_MIRRORS as f64))]));
    }
    let mode_same = mode_v.as_str() == Some("same");
    let mode_hand = mode_v.as_str() == Some("hand");
    if !mode_same && !mode_hand {
        return Err(t("mw232.mirror.err_mode", &[]));
    }
    if mode_same && !jv::truthy(Some(&sym_v)) {
        return Err(t("mw232.mirror.err_not_symmetric", &[("name", sname())]));
    }
    check_plane(asm, &plane, None)?;
    let pid = if mode_hand { hand_pid(asm, &src_pid) } else { src_pid };
    let copy = asm::insert_part(asm, None, source.get("place"), Some(&pid))?;
    let id = format!("m{}", js::num_str(next_seq(asm)));
    let copy_id = js::str_of(copy.get("id"));
    if let Some(inst) = asm
        .get_mut("instances")
        .and_then(Value::as_array_mut)
        .and_then(|a| a.iter_mut().find(|i| i.get("id").and_then(Value::as_str) == Some(copy_id.as_str())))
    {
        jv::set(inst, "mir", id.clone().into());
        if jv::truthy(source.get("color")) {
            jv::set(inst, "color", source.get("color").cloned().unwrap_or(Value::Null));
        }
    }
    let mut m =
        jv::obj(vec![("id", id.into()), ("source", source_id.into()), ("copy", copy_id.into()), ("plane", plane), ("mode", mode_v)]);
    if mode_same {
        let sym =
            jv::obj(vec![("o", Value::Array(jv::arr(sym_v.get("o")).to_vec())), ("n", Value::Array(jv::arr(sym_v.get("n")).to_vec()))]);
        jv::set(&mut m, "sym", sym);
    }
    if jv::truthy(Some(&set_v)) {
        jv::set(&mut m, "set", set_v.get("id").cloned().unwrap_or(Value::Null));
        jv::set(&mut m, "sub", set_v.get("sub").cloned().unwrap_or(Value::Null));
    }
    if let Some(a) = asm.get_mut("mirrors").and_then(Value::as_array_mut) {
        a.push(m.clone());
    } else {
        jv::set(asm, "mirrors", Value::Array(vec![m.clone()]));
    }
    Ok(m)
}

/// `mirrorSetOf(asm, setId)`: the mirrors of one sub-assembly set.
pub fn mirror_set_of(asm: &Value, set_id: &str) -> Vec<Value> {
    jv::arr(asm.get("mirrors")).iter().filter(|m| m.get("set").and_then(Value::as_str) == Some(set_id)).cloned().collect()
}

/// `addMirrorSub(asm, subId, { plane, mode, builds })`: mirror a whole sub-assembly.
pub fn add_mirror_sub(asm: &mut Value, sub_id: &str, opts: Option<&Value>) -> Result<Value, String> {
    let o = opts.unwrap_or(&Value::Null);
    let plane = o.get("plane").cloned().unwrap_or(Value::Null);
    let mode_v = match o.get("mode") {
        None => Value::String("hand".into()),
        Some(m) => m.clone(),
    };
    let builds = o.get("builds").cloned().unwrap_or(Value::Null);
    let mode_hand = mode_v.as_str() == Some("hand");
    let mode_auto = mode_v.as_str() == Some("auto");
    if !mode_hand && !mode_auto {
        return Err(t("mw232.mirror.err_mode", &[]));
    }
    let sub = crate::asm_sub::sub_by_id(asm, sub_id).cloned().ok_or_else(|| t("mw557.mirror.err_sub", &[]))?;
    check_plane(asm, &plane, None)?;
    let members: Vec<Value> = crate::asm_sub::sub_members(asm, sub_id).into_iter().cloned().collect();
    let mut left: Vec<Value> = Vec::new();
    let mut todo: Vec<Value> = Vec::new();
    for i in members {
        let pid = js::str_of(i.get("part"));
        let part_mirrored = asm
            .get("parts")
            .and_then(|p| p.get(&pid))
            .and_then(|e| e.get("part"))
            .and_then(|p| p.get("mirrored"))
            .is_some_and(|x| jv::truthy(Some(x)));
        let iid = js::str_of(i.get("id"));
        let already_source = jv::arr(asm.get("mirrors")).iter().any(|m| m.get("source").and_then(Value::as_str) == Some(iid.as_str()));
        let bad = jv::truthy(i.get("pat")) || jv::truthy(i.get("mir")) || jv::truthy(i.get("hs")) || part_mirrored || already_source;
        if bad {
            left.push(i.get("name").cloned().unwrap_or(Value::Null));
        } else {
            todo.push(i);
        }
    }
    if todo.is_empty() {
        return Err(t("mw557.mirror.err_none", &[("name", F::S(js::string_of(sub.get("name"))))]));
    }
    if jv::arr(asm.get("mirrors")).len() + todo.len() > MAX_MIRRORS {
        return Err(t("mw232.mirror.err_too_many", &[("max", F::N(MAX_MIRRORS as f64))]));
    }
    let set_id = format!("ms{}", js::num_str(next_seq(asm)));
    let set_obj = jv::obj(vec![("id", set_id.clone().into()), ("sub", sub_id.into())]);
    let mut mirrors_out: Vec<Value> = Vec::new();
    for i in todo {
        let iid = js::str_of(i.get("id"));
        let pid = js::str_of(i.get("part"));
        let sym_val = if mode_auto && builds.get(&pid).is_some_and(|b| jv::truthy(Some(b))) {
            symmetry_plane(builds.get(&pid).unwrap_or(&Value::Null))
        } else {
            Value::Null
        };
        let use_same = sym_val.is_object();
        let opts2 = jv::obj(vec![
            ("plane", plane.clone()),
            ("mode", if use_same { "same".into() } else { "hand".into() }),
            ("sym", sym_val),
            ("set", set_obj.clone()),
        ]);
        let m = add_mirror(asm, &iid, Some(&opts2))?;
        mirrors_out.push(m);
    }
    Ok(jv::obj(vec![("id", set_id.into()), ("mirrors", Value::Array(mirrors_out)), ("left", Value::Array(left))]))
}

/// `breakMirrorSet(asm, setId)`: every mirror of a set becomes a plain part.
pub fn break_mirror_set(asm: &mut Value, set_id: &str) -> Result<Value, String> {
    let ms = mirror_set_of(asm, set_id);
    if ms.is_empty() {
        return Err(t("mw232.mirror.err_missing", &[]));
    }
    let mut out: Vec<Value> = Vec::new();
    for m in ms {
        out.push(break_mirror(asm, jv::s(&m, "id"))?);
    }
    Ok(Value::Array(out))
}

/// `deleteMirrorSet(asm, setId)`: every mirror of a set with its copy.
pub fn delete_mirror_set(asm: &mut Value, set_id: &str) -> Result<(), String> {
    let ms = mirror_set_of(asm, set_id);
    if ms.is_empty() {
        return Err(t("mw232.mirror.err_missing", &[]));
    }
    for m in ms {
        delete_mirror(asm, jv::s(&m, "id"))?;
    }
    Ok(())
}

fn forget_mirror(asm: &mut Value, m: &Value) {
    let mid = js::str_of(m.get("id"));
    let copy_id = js::str_of(m.get("copy"));
    let empty = if let Some(a) = asm.get_mut("mirrors").and_then(Value::as_array_mut) {
        a.retain(|x| x.get("id").and_then(Value::as_str) != Some(mid.as_str()));
        a.is_empty()
    } else {
        false
    };
    if empty {
        jv::del(asm, "mirrors");
    }
    if let Some(inst) = asm
        .get_mut("instances")
        .and_then(Value::as_array_mut)
        .and_then(|a| a.iter_mut().find(|i| i.get("id").and_then(Value::as_str) == Some(copy_id.as_str())))
    {
        jv::del(inst, "mir");
    }
}

/// `breakMirror(asm, id)`: the copy stays as a plain part.
pub fn break_mirror(asm: &mut Value, id: &str) -> Result<Value, String> {
    let m = jv::arr(asm.get("mirrors"))
        .iter()
        .find(|x| x.get("id").and_then(Value::as_str) == Some(id))
        .cloned()
        .ok_or_else(|| t("mw232.mirror.err_missing", &[]))?;
    let copy_id = js::str_of(m.get("copy"));
    forget_mirror(asm, &m);
    let copy = by_id(asm, &copy_id).cloned();
    if let Some(c) = &copy {
        let cpid = js::str_of(c.get("part"));
        let used = jv::arr(asm.get("mirrors"))
            .iter()
            .any(|x| by_id(asm, jv::s(x, "copy")).and_then(|i| i.get("part")).and_then(Value::as_str).is_some_and(|p| p == cpid.as_str()));
        if !used && let Some(entry) = asm.get_mut("parts").and_then(|p| p.get_mut(&cpid)) {
            jv::del(entry, "handedOf");
        }
    }
    Ok(copy.unwrap_or(Value::Null))
}

/// `deleteMirror(asm, id)`: the mirror and its copy are removed.
pub fn delete_mirror(asm: &mut Value, id: &str) -> Result<(), String> {
    let m = jv::arr(asm.get("mirrors"))
        .iter()
        .find(|x| x.get("id").and_then(Value::as_str) == Some(id))
        .cloned()
        .ok_or_else(|| t("mw232.mirror.err_missing", &[]))?;
    let copy_id = js::str_of(m.get("copy"));
    forget_mirror(asm, &m);
    asm::remove_instance(asm, &copy_id);
    Ok(())
}

/// `mirrorDrop(asm, instId)`: called by removeInstance — the source takes its mirrored copy with it; a face that held
/// a plane being removed freezes the copy.
pub fn mirror_drop(asm: &mut Value, inst_id: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mirrors: Vec<Value> = jv::arr(asm.get("mirrors")).to_vec();
    for m in mirrors {
        let copy_id = m.get("copy").and_then(Value::as_str).map(str::to_string).unwrap_or_default();
        let source_id = m.get("source").and_then(Value::as_str).map(str::to_string).unwrap_or_default();
        if copy_id == inst_id {
            forget_mirror(asm, &m);
        } else if source_id == inst_id {
            let c = copy_id.clone();
            forget_mirror(asm, &m);
            out.push(c);
        } else if m
            .get("plane")
            .is_some_and(|p| jv::is_str(p.get("kind"), "face") && p.get("inst").and_then(Value::as_str) == Some(inst_id))
        {
            forget_mirror(asm, &m);
        }
    }
    out
}

/// `worldPlane(asm, plane, world, builds)`: the chosen plane in assembly coordinates → `{ o, n }` or null.
pub fn world_plane(asm: &Value, plane: &Value, world: &[(String, M4)], builds: &Value) -> Value {
    if jv::is_str(plane.get("kind"), "base") {
        let axis = plane.get("axis").and_then(Value::as_str).unwrap_or("");
        let n = [if axis == "x" { 1.0 } else { 0.0 }, if axis == "y" { 1.0 } else { 0.0 }, if axis == "z" { 1.0 } else { 0.0 }];
        let offset = jv::as_num(plane.get("offset")).unwrap_or(f64::NAN);
        let o = v::mul(n, offset);
        return jv::obj(vec![("o", jv::nums(&o)), ("n", jv::nums(&n))]);
    }
    let Some(on) = plane.get("inst").and_then(Value::as_str).and_then(|id| by_id(asm, id)) else { return Value::Null };
    let pid = js::str_of(on.get("part"));
    let Some(build) = builds.get(&pid).filter(|b| jv::truthy(Some(b))) else { return Value::Null };
    let bstruct = asm::Build::from_json(build);
    let part_val = asm.get("parts").and_then(|p| p.get(&pid)).and_then(|e| e.get("part")).cloned().unwrap_or(Value::Null);
    let f = asm::plane_frame(plane.get("plane").unwrap_or(&Value::Null), Some(&bstruct), &part_val).ok().flatten();
    let Some(frame) = f else { return Value::Null };
    let on_id = js::str_of(on.get("id"));
    let w = world_get(world, &on_id).unwrap_or_else(|| m4_from(on.get("place")));
    let o = v::apply_mat(&w, frame.o);
    let n = v::norm(v::apply_dir(&w, frame.n));
    jv::obj(vec![("o", jv::nums(&o)), ("n", jv::nums(&n))])
}

/// `mirrorPlace(m, W, pl)`: the copy's world matrix R · W · S.
pub fn mirror_place(m: &Value, w: &M4, pl: &Value) -> M4 {
    let s = if jv::is_str(m.get("mode"), "same") {
        let sym = m.get("sym").unwrap_or(&Value::Null);
        v::reflection(as_vec3(sym.get("o")), as_vec3(sym.get("n")))
    } else {
        FLIP_X
    };
    let r = v::reflection(as_vec3(pl.get("o")), as_vec3(pl.get("n")));
    v::mat_mul(&r, &v::mat_mul(w, &s))
}

/// `placeMirrors(asm, world, builds, problems)`: every copy sits at R · W · S of its source.
pub fn place_mirrors(asm: &mut Value, world: &mut Vec<(String, M4)>, builds: &Value, mut problems: Option<&mut Vec<Value>>) {
    let n = jv::arr(asm.get("mirrors")).len();
    for idx in 0..n {
        let m = jv::arr(asm.get("mirrors")).get(idx).cloned().unwrap_or(Value::Null);
        let source = by_id(asm, jv::s(&m, "source")).cloned();
        let copy = by_id(asm, jv::s(&m, "copy")).cloned();
        let (Some(source), Some(copy)) = (source, copy) else { continue };
        let copy_id = js::str_of(copy.get("id"));
        let source_id = js::str_of(source.get("id"));
        let pl = world_plane(asm, m.get("plane").unwrap_or(&Value::Null), world, builds);
        if !pl.is_object() {
            world_set(world, &copy_id, m4_from(copy.get("place")));
            if let Some(p) = problems.as_mut() {
                let msg = t("mw232.mirror.plane_gone", &[("name", F::S(js::string_of(copy.get("name"))))]);
                p.push(jv::obj(vec![("inst", copy_id.as_str().into()), ("message", msg.into())]));
            }
            continue;
        }
        let mut m_cur = m.clone();
        if jv::is_str(m.get("mode"), "same") {
            let src_pid = js::str_of(source.get("part"));
            if let Some(build) = builds.get(&src_pid).filter(|b| b.get("mesh").is_some_and(|mesh| jv::truthy(Some(mesh)))) {
                let sym = symmetry_plane(build);
                if sym.is_object() {
                    jv::set(&mut m_cur, "sym", sym.clone());
                    if let Some(mm) = asm.get_mut("mirrors").and_then(Value::as_array_mut).and_then(|a| a.get_mut(idx)) {
                        jv::set(mm, "sym", sym);
                    }
                } else if let Some(p) = problems.as_mut() {
                    let msg = t("mw232.mirror.lost_symmetry", &[("name", F::S(js::string_of(source.get("name"))))]);
                    p.push(jv::obj(vec![("inst", copy_id.as_str().into()), ("message", msg.into())]));
                }
            }
        }
        let w = world_get(world, &source_id).unwrap_or_else(|| m4_from(source.get("place")));
        let wx = mirror_place(&m_cur, &w, &pl);
        world_set(world, &copy_id, wx);
        if let Some(inst) = asm
            .get_mut("instances")
            .and_then(Value::as_array_mut)
            .and_then(|a| a.iter_mut().find(|i| i.get("id").and_then(Value::as_str) == Some(copy_id.as_str())))
        {
            jv::set(inst, "place", jv::nums(&wx));
        }
    }
}

fn num3(v: Option<&Value>) -> bool {
    v.and_then(Value::as_array).is_some_and(|a| a.len() == 3 && a.iter().all(|x| jv::finite(Some(x)).is_some_and(|n| n.abs() < 1e9)))
}

fn ms_id(s: &str) -> bool {
    s.strip_prefix("ms").is_some_and(|r| (1..=9).contains(&r.len()) && r.bytes().all(|c| c.is_ascii_digit()))
}

/// `readMirrors(raw, asm, take, notes)`: the mirrors of an untrusted file; bad records are left out and counted;
/// copies are marked `mir`.
pub fn read_mirrors(
    raw: Option<&Value>,
    asm: &mut Value,
    take: &mut dyn FnMut(Option<&Value>, char) -> Result<String, String>,
    mut notes: Option<&mut usize>,
) -> Vec<Value> {
    let arr = match raw {
        Some(Value::Array(a)) => a,
        _ => return Vec::new(),
    };
    let snapshot: Vec<Value> = jv::arr(asm.get("instances")).to_vec();
    let mut index: HashMap<String, usize> = HashMap::new();
    for (i, inst) in snapshot.iter().enumerate() {
        index.insert(js::str_of(inst.get("id")), i);
    }
    let mut used: HashSet<String> = HashSet::new();
    let mut out: Vec<Value> = Vec::new();
    let empty_ids: HashSet<String> = HashSet::new();
    let empty_types: HashMap<String, String> = HashMap::new();
    let ctx = Ctx { ids: &empty_ids, types: &empty_types, any_id: true };
    for r in arr.iter().take(MAX_MIRRORS) {
        let step = (|| -> Result<Value, String> {
            let bad = || "bad".to_string();
            if !r.is_object() {
                return Err(bad());
            }
            let source_id = r.get("source").and_then(Value::as_str).ok_or_else(bad)?;
            let copy_id = r.get("copy").and_then(Value::as_str).ok_or_else(bad)?;
            let Some(&si) = index.get(source_id) else { return Err(bad()) };
            let Some(&ci) = index.get(copy_id) else { return Err(bad()) };
            let source = &snapshot[si];
            let copy = &snapshot[ci];
            if source_id == copy_id
                || jv::truthy(source.get("pat"))
                || jv::truthy(copy.get("pat"))
                || used.contains(copy_id)
                || used.contains(source_id)
            {
                return Err(bad());
            }
            let mode = r.get("mode").and_then(Value::as_str).filter(|m| *m == "same" || *m == "hand").ok_or_else(bad)?;
            let rp = r.get("plane").unwrap_or(&Value::Null);
            let plane = match rp.get("kind").and_then(Value::as_str) {
                Some("base") => jv::obj(vec![
                    ("kind", "base".into()),
                    ("axis", rp.get("axis").cloned().unwrap_or(Value::Null)),
                    ("offset", rp.get("offset").cloned().unwrap_or(Value::Null)),
                ]),
                Some("face") => {
                    let cleaned = readers::read_plane(rp.get("plane"), &ctx, false).map_err(|_| bad())?;
                    jv::obj(vec![("kind", "face".into()), ("inst", rp.get("inst").cloned().unwrap_or(Value::Null)), ("plane", cleaned)])
                }
                _ => return Err(bad()),
            };
            check_plane(asm, &plane, Some(copy_id)).map_err(|_| bad())?;
            if mode == "same" {
                let ok_sym = r.get("sym").is_some_and(|s| num3(s.get("o")) && num3(s.get("n")) && v::len(as_vec3(s.get("n"))) > 0.5);
                if !ok_sym {
                    return Err(bad());
                }
                if !jv::strict_eq(copy.get("part"), source.get("part")) {
                    return Err(bad());
                }
            } else {
                let cp = js::str_of(copy.get("part"));
                let mirrored = asm
                    .get("parts")
                    .and_then(|p| p.get(&cp))
                    .and_then(|e| e.get("part"))
                    .and_then(|p| p.get("mirrored"))
                    .is_some_and(|x| jv::truthy(Some(x)));
                if !mirrored {
                    return Err(bad());
                }
            }
            let in_set = r.get("set").and_then(Value::as_str).is_some_and(ms_id)
                && r.get("sub").and_then(Value::as_str).is_some_and(|s| crate::re::prefixed_id(s, 'g'));
            let mid = take(r.get("id"), 'm')?;
            let mut m = jv::obj(vec![
                ("id", mid.into()),
                ("source", r.get("source").cloned().unwrap_or(Value::Null)),
                ("copy", r.get("copy").cloned().unwrap_or(Value::Null)),
                ("plane", plane),
                ("mode", mode.into()),
            ]);
            if mode == "same" {
                let sym = r.get("sym").unwrap_or(&Value::Null);
                let sym_out =
                    jv::obj(vec![("o", Value::Array(jv::arr(sym.get("o")).to_vec())), ("n", jv::nums(&v::norm(as_vec3(sym.get("n")))))]);
                jv::set(&mut m, "sym", sym_out);
            }
            if in_set {
                jv::set(&mut m, "set", r.get("set").cloned().unwrap_or(Value::Null));
                jv::set(&mut m, "sub", r.get("sub").cloned().unwrap_or(Value::Null));
            }
            used.insert(copy_id.to_string());
            Ok(m)
        })();
        match step {
            Ok(m) => {
                let mid = m.get("id").and_then(Value::as_str).map(str::to_string).unwrap_or_default();
                let cid = m.get("copy").and_then(Value::as_str).map(str::to_string).unwrap_or_default();
                if let Some(inst) = asm
                    .get_mut("instances")
                    .and_then(Value::as_array_mut)
                    .and_then(|a| a.iter_mut().find(|i| i.get("id").and_then(Value::as_str) == Some(cid.as_str())))
                {
                    jv::set(inst, "mir", mid.into());
                }
                out.push(m);
            }
            Err(_) => {
                if let Some(n) = notes.as_mut() {
                    **n += 1;
                }
            }
        }
    }
    out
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
    fn ident() -> M4 {
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
    }
    fn tr(x: f64, y: f64, z: f64) -> M4 {
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
    }
    fn rot_z90(x: f64, y: f64, z: f64) -> M4 {
        [0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
    }
    fn cube(w: f64, d: f64, h: f64) -> Value {
        let pos: Vec<f64> = CUBE_POS
            .iter()
            .enumerate()
            .map(|(i, x)| match i % 3 {
                0 => x * w,
                1 => x * d,
                _ => x * h,
            })
            .collect();
        let idx: Vec<Value> = CUBE_IDX.iter().map(|x| jv::unum(*x as usize)).collect();
        jv::obj(vec![("mesh", jv::obj(vec![("positions", jv::nums(&pos)), ("indices", Value::Array(idx))]))])
    }
    fn tetra() -> Value {
        json!({"mesh": {"positions": [0, 0, 0, 5, 0, 0, 0, 3, 0, 0, 0, 2], "indices": [0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3]}})
    }
    fn asm_base() -> Value {
        json!({
            "seq": 10,
            "parts": {
                "p1": {"name": "Bolt", "part": {"name": "Bolt", "features": [{"id": "f1", "name": "Sketch1", "type": "sketch"}]}, "material": {"kind": "steel"}},
                "p2": {"name": "Base", "part": {"name": "Base", "features": []}}
            },
            "instances": [
                {"id": "i1", "part": "p1", "name": "Bolt<1>", "place": jv::nums(&tr(5.0, 6.0, 7.0)), "color": "#ff0000"},
                {"id": "i2", "part": "p2", "name": "Base<1>", "place": jv::nums(&tr(20.0, 0.0, 0.0))}
            ],
            "mirrors": [],
            "joints": []
        })
    }
    fn world_norm(asm: &Value, world: &[(String, M4)]) -> Value {
        let mut entries: Vec<(String, M4)> = world.to_vec();
        entries.sort_by(|a, b| js::cmp16(&a.0, &b.0));
        let w: Vec<Value> = entries.iter().map(|(k, m)| Value::Array(vec![Value::String(k.clone()), jv::nums(m)])).collect();
        jv::obj(vec![("world", Value::Array(w)), ("instances", asm.get("instances").cloned().unwrap_or(Value::Null))])
    }
    fn try_ok(r: Result<Value, String>) -> Value {
        match r {
            Ok(v) => jv::obj(vec![("ok", v)]),
            Err(e) => jv::obj(vec![("err", e.into())]),
        }
    }
    fn try_err<T>(r: Result<T, String>) -> Value {
        match r {
            Ok(_) => Value::String("ok".into()),
            Err(e) => Value::String(e),
        }
    }

    #[test]
    fn mirror_matches_the_js_under_node() {
        // the hashes of `node tests/asm_mirror_oracle.mjs <js-apps>/partcraft/app/asm-mirror.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check_h = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let helpers = jv::obj(vec![
            ("det", Value::Array(vec![jv::num(det3(&ident())), jv::num(det3(&FLIP_X))])),
            (
                "mirrorPlace",
                Value::Array(vec![
                    jv::nums(&mirror_place(&json!({"mode": "hand"}), &tr(10.0, 0.0, 0.0), &json!({"o": [0, 0, 0], "n": [1, 0, 0]}))),
                    jv::nums(&mirror_place(&json!({"mode": "hand"}), &rot_z90(5.0, 6.0, 7.0), &json!({"o": [1, 0, 0], "n": [1, 0, 0]}))),
                    jv::nums(&mirror_place(
                        &json!({"mode": "same", "sym": {"o": [0, 2, 0], "n": [0, 1, 0]}}),
                        &tr(10.0, 0.0, 0.0),
                        &json!({"o": [0, 0, 0], "n": [1, 0, 0]}),
                    )),
                ]),
            ),
        ]);
        check_h("helpers", &helpers, "46665929ac49dcf5");

        let sym = Value::Array(vec![
            symmetry_plane(&cube(10.0, 20.0, 30.0)),
            symmetry_plane(&cube(10.0, 10.0, 10.0)),
            symmetry_plane(&tetra()),
            symmetry_plane(&json!({"mesh": {"positions": [], "indices": []}})),
            symmetry_plane(&{
                let mut b = cube(10.0, 20.0, 30.0);
                jv::set(&mut b, "faces", json!([{"type": "plane", "n": [0, 1, 0]}]));
                b
            }),
        ]);
        check_h("symmetryPlane", &sym, "36dd51b02144d218");

        let mut a = asm_base();
        let m = add_mirror(&mut a, "i1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))).unwrap();
        check_h("addHand", &jv::obj(vec![("m", m), ("asm", a.clone())]), "bbf931b7ba91208e");

        let mut a = asm_base();
        let m = add_mirror(
            &mut a,
            "i2",
            Some(&json!({"plane": {"kind": "base", "axis": "z", "offset": 5}, "mode": "same", "sym": {"o": [0, 0, 0], "n": [1, 0, 0]}})),
        )
        .unwrap();
        check_h("addSame", &jv::obj(vec![("m", m), ("asm", a.clone())]), "b745f4f249a337e3");

        let add_errs = Value::Array(vec![
            try_err(add_mirror(&mut asm_base(), "i9", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"})))),
            {
                let mut a = asm_base();
                jv::set(a.get_mut("instances").and_then(Value::as_array_mut).unwrap().get_mut(0).unwrap(), "pat", "a1".into());
                try_err(add_mirror(&mut a, "i1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))))
            },
            {
                let mut a = asm_base();
                jv::set(a.get_mut("instances").and_then(Value::as_array_mut).unwrap().get_mut(1).unwrap(), "sub", "g1".into());
                try_err(add_mirror(&mut a, "i2", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))))
            },
            {
                let mut a = asm_base();
                jv::set(a.get_mut("parts").and_then(|p| p.get_mut("p1")).and_then(|e| e.get_mut("part")).unwrap(), "mirrored", true.into());
                try_err(add_mirror(&mut a, "i1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))))
            },
            {
                let mut a = asm_base();
                let ms: Vec<Value> = (0..500).map(|n| json!({"id": format!("m{n}")})).collect();
                jv::set(&mut a, "mirrors", Value::Array(ms));
                try_err(add_mirror(&mut a, "i1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))))
            },
            try_err(add_mirror(&mut asm_base(), "i1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "odd"})))),
            try_err(add_mirror(
                &mut asm_base(),
                "i1",
                Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "same", "sym": null})),
            )),
            try_err(add_mirror(&mut asm_base(), "i1", Some(&json!({"plane": {"kind": "base", "axis": "q", "offset": 0}, "mode": "hand"})))),
            try_err(add_mirror(
                &mut asm_base(),
                "i1",
                Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 1e10}, "mode": "hand"})),
            )),
            try_err(add_mirror(&mut asm_base(), "i1", Some(&json!({"plane": {"kind": "face", "inst": "i2"}, "mode": "hand"})))),
            try_err(add_mirror(&mut asm_base(), "i1", Some(&json!({"plane": {"kind": "other"}, "mode": "hand"})))),
            {
                let mut a = asm_base();
                add_mirror(&mut a, "i1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))).unwrap();
                let cid = js::str_of(Some(a.get("instances").and_then(|i| i.get(2)).and_then(|i| i.get("id")).unwrap()));
                try_err(add_mirror(&mut a, &cid, Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))))
            },
        ]);
        check_h("addErrors", &add_errs, "8e43cd99f5e81931");

        // breakDelete
        let mut a = asm_base();
        let m = add_mirror(&mut a, "i1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))).unwrap();
        let copy_id = js::str_of(Some(m.get("copy").unwrap()));
        let part_id = js::str_of(Some(
            a.get("instances")
                .and_then(Value::as_array)
                .and_then(|x| x.iter().find(|i| i.get("id").and_then(Value::as_str) == Some(copy_id.as_str())))
                .and_then(|i| i.get("part"))
                .unwrap(),
        ));
        let br = break_mirror(&mut a, jv::s(&m, "id")).unwrap();
        let mut a2 = asm_base();
        let m2 = add_mirror(
            &mut a2,
            "i2",
            Some(&json!({"plane": {"kind": "base", "axis": "y", "offset": 0}, "mode": "same", "sym": {"o": [0, 0, 0], "n": [1, 0, 0]}})),
        )
        .unwrap();
        delete_mirror(&mut a2, jv::s(&m2, "id")).unwrap();
        let mut a3 = asm_base();
        let m3 = add_mirror(&mut a3, "i1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))).unwrap();
        let drop_source: Vec<Value> = mirror_drop(&mut a3, "i1").into_iter().map(Value::String).collect();
        let mut a4 = asm_base();
        let m4 = add_mirror(
            &mut a4,
            "i2",
            Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "same", "sym": {"o": [0, 0, 0], "n": [1, 0, 0]}})),
        )
        .unwrap();
        let drop_copy: Vec<Value> = mirror_drop(&mut a4, jv::s(&m4, "copy")).into_iter().map(Value::String).collect();
        check_h(
            "breakDelete",
            &jv::obj(vec![
                ("br", br),
                ("partId", part_id.into()),
                ("a", a.clone()),
                ("a2", a2.clone()),
                ("a3", a3.clone()),
                ("dropSource", Value::Array(drop_source)),
                ("a4", a4.clone()),
                ("dropCopy", Value::Array(drop_copy)),
                ("m", m),
                ("m2", m2),
                ("m3", m3),
                ("m4", m4),
            ]),
            "2ffdab3b8d94f988",
        );

        // sets
        let asm_sets = || {
            let mut a = asm_base();
            jv::set(&mut a, "subs", json!([{"id": "g1", "name": "Pair", "parent": "", "ties": {}, "root": "i1", "map": {}}]));
            jv::set(a.get_mut("instances").and_then(Value::as_array_mut).unwrap().get_mut(0).unwrap(), "sub", "g1".into());
            jv::set(a.get_mut("instances").and_then(Value::as_array_mut).unwrap().get_mut(1).unwrap(), "sub", "g1".into());
            a.get_mut("instances").and_then(Value::as_array_mut).unwrap().push(
                json!({"id": "i3", "part": "p1", "name": "Bolt<2>", "place": jv::nums(&tr(1.0, 0.0, 0.0)), "pat": "a1", "sub": "g1"}),
            );
            a
        };
        let mut asm1 = asm_sets();
        let builds1 = json!({"p1": cube(10.0, 10.0, 10.0)});
        let res = add_mirror_sub(
            &mut asm1,
            "g1",
            Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "auto", "builds": builds1})),
        )
        .unwrap();
        let br = break_mirror_set(&mut asm1, jv::s(&res, "id")).unwrap();
        let mut asm2 = asm_base();
        jv::set(&mut asm2, "subs", json!([{"id": "g1", "name": "Pair", "parent": "", "ties": {}, "root": "i1", "map": {}}]));
        jv::set(asm2.get_mut("instances").and_then(Value::as_array_mut).unwrap().get_mut(0).unwrap(), "sub", "g1".into());
        let res2 =
            add_mirror_sub(&mut asm2, "g1", Some(&json!({"plane": {"kind": "base", "axis": "y", "offset": 0}, "mode": "hand"}))).unwrap();
        delete_mirror_set(&mut asm2, jv::s(&res2, "id")).unwrap();
        let set_errs = Value::Array(vec![
            try_err(add_mirror_sub(&mut asm_base(), "g9", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}})))),
            {
                let mut a = asm_base();
                jv::set(&mut a, "subs", json!([{"id": "g1", "name": "Empty", "parent": "", "ties": {}, "root": "", "map": {}}]));
                try_err(add_mirror_sub(&mut a, "g1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}}))))
            },
            try_err(break_mirror_set(&mut asm_base(), "ms99")),
            try_err(delete_mirror_set(&mut asm_base(), "ms99")),
        ]);
        check_h(
            "sets",
            &jv::obj(vec![("res", res), ("br", br), ("asm", asm1.clone()), ("asm2", asm2.clone()), ("res2", res2), ("errs", set_errs)]),
            "1a8f446e8f2e8d45",
        );

        // place
        let mut a = asm_base();
        add_mirror(&mut a, "i1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))).unwrap();
        add_mirror(
            &mut a,
            "i2",
            Some(&json!({"plane": {"kind": "base", "axis": "y", "offset": 0}, "mode": "same", "sym": {"o": [0, 0, 0], "n": [1, 0, 0]}})),
        )
        .unwrap();
        let mut world = vec![("i1".to_string(), tr(5.0, 6.0, 7.0)), ("i2".to_string(), tr(20.0, 0.0, 0.0))];
        let mut problems: Vec<Value> = Vec::new();
        place_mirrors(&mut a, &mut world, &Value::Null, Some(&mut problems));
        check_h("place", &jv::obj(vec![("norm", world_norm(&a, &world)), ("problems", Value::Array(problems))]), "d40f6a20d9b734cf");

        // placeSame
        let mut a = asm_base();
        add_mirror(
            &mut a,
            "i2",
            Some(&json!({"plane": {"kind": "base", "axis": "y", "offset": 3}, "mode": "same", "sym": {"o": [9, 9, 9], "n": [0, 0, 1]}})),
        )
        .unwrap();
        let mut world = vec![("i2".to_string(), tr(20.0, 0.0, 0.0))];
        let mut problems: Vec<Value> = Vec::new();
        place_mirrors(&mut a, &mut world, &json!({"p2": cube(10.0, 20.0, 30.0)}), Some(&mut problems));
        check_h(
            "placeSame",
            &jv::obj(vec![
                ("norm", world_norm(&a, &world)),
                ("problems", Value::Array(problems)),
                ("mirrors", a.get("mirrors").cloned().unwrap_or(Value::Null)),
            ]),
            "d2de92658c8e6eee",
        );

        // placeFace
        let mut a = asm_base();
        add_mirror(
            &mut a,
            "i1",
            Some(&json!({"plane": {"kind": "face", "inst": "i2", "plane": {"kind": "base", "name": "top"}}, "mode": "hand"})),
        )
        .unwrap();
        let mut world = vec![("i1".to_string(), tr(5.0, 6.0, 7.0)), ("i2".to_string(), rot_z90(20.0, 0.0, 0.0))];
        let mut problems: Vec<Value> = Vec::new();
        place_mirrors(&mut a, &mut world, &json!({"p2": {}}), Some(&mut problems));
        check_h("placeFace", &jv::obj(vec![("norm", world_norm(&a, &world)), ("problems", Value::Array(problems))]), "d7e38a3566a97e4b");

        // placeGone
        let mut a = asm_base();
        add_mirror(
            &mut a,
            "i1",
            Some(&json!({"plane": {"kind": "face", "inst": "i2", "plane": {"kind": "base", "name": "top"}}, "mode": "hand"})),
        )
        .unwrap();
        jv::set(
            a.get_mut("mirrors").and_then(Value::as_array_mut).unwrap().get_mut(0).unwrap().get_mut("plane").unwrap(),
            "inst",
            "i9".into(),
        );
        let mut world = vec![("i1".to_string(), tr(5.0, 6.0, 7.0))];
        let mut problems: Vec<Value> = Vec::new();
        place_mirrors(&mut a, &mut world, &json!({"p2": {}}), Some(&mut problems));
        check_h("placeGone", &jv::obj(vec![("norm", world_norm(&a, &world)), ("problems", Value::Array(problems))]), "796252cd70c04547");

        // sync
        let mut a = asm_base();
        let m = add_mirror(&mut a, "i1", Some(&json!({"plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}))).unwrap();
        let cid = js::str_of(Some(m.get("copy").unwrap()));
        let hand_pid = js::str_of(Some(
            a.get("instances")
                .and_then(Value::as_array)
                .and_then(|x| x.iter().find(|i| i.get("id").and_then(Value::as_str) == Some(cid.as_str())))
                .and_then(|i| i.get("part"))
                .unwrap(),
        ));
        let c1 = sync_mirrors(&mut a);
        let c2 = sync_mirrors(&mut a);
        a.get_mut("parts")
            .and_then(|p| p.get_mut("p1"))
            .and_then(|e| e.get_mut("part"))
            .and_then(|p| p.get_mut("features"))
            .and_then(Value::as_array_mut)
            .unwrap()
            .push(json!({"id": "f2", "name": "Extrude1", "type": "extrude"}));
        jv::set(a.get_mut("parts").and_then(|p| p.get_mut("p1")).unwrap(), "name", "BoltNew".into());
        let c3 = sync_mirrors(&mut a);
        jv::set(a.get_mut("parts").and_then(|p| p.get_mut("p1")).unwrap(), "material", json!({"kind": "brass"}));
        let c4 = sync_mirrors(&mut a);
        check_h(
            "sync",
            &jv::obj(vec![
                ("c1", c1.into()),
                ("c2", c2.into()),
                ("c3", c3.into()),
                ("c4", c4.into()),
                ("handPid", hand_pid.into()),
                ("asm", a.clone()),
            ]),
            "fbcf05229474b919",
        );

        // read
        let mk_asm = || {
            json!({
                "seq": 30,
                "parts": {
                    "p1": {"name": "Bolt", "part": {"name": "Bolt", "features": []}},
                    "p2": {"name": "Bolt (mirrored)", "part": {"name": "Bolt (mirrored)", "features": [], "mirrored": true}, "handedOf": "p1"},
                    "p3": {"name": "Base", "part": {"name": "Base", "features": []}}
                },
                "instances": [
                    {"id": "i1", "part": "p1", "name": "Bolt<1>", "place": jv::nums(&ident())}, {"id": "i2", "part": "p2", "name": "BoltM<1>", "place": jv::nums(&ident())},
                    {"id": "i3", "part": "p1", "name": "Bolt<2>", "place": jv::nums(&ident())}, {"id": "i4", "part": "p1", "name": "Bolt<3>", "place": jv::nums(&ident())},
                    {"id": "i5", "part": "p1", "name": "Bolt<4>", "place": jv::nums(&ident())}, {"id": "i6", "part": "p2", "name": "BoltM<2>", "place": jv::nums(&ident())},
                    {"id": "i7", "part": "p3", "name": "Base<1>", "place": jv::nums(&ident())}, {"id": "i8", "part": "p1", "name": "Bolt<5>", "place": jv::nums(&ident()), "pat": "a1"},
                    {"id": "i9", "part": "p2", "name": "BoltM<3>", "place": jv::nums(&ident())}
                ]
            })
        };
        let mut asm_r = mk_asm();
        let mut ids: HashSet<String> = HashSet::new();
        let mut take = |id: Option<&Value>, re: char| -> Result<String, String> {
            let Some(s) = id.and_then(Value::as_str) else { return Err("bad id".into()) };
            if !crate::re::prefixed_id(s, re) || ids.contains(s) {
                return Err("bad id".into());
            }
            ids.insert(s.to_string());
            Ok(s.to_string())
        };
        let raw = json!([
            {"id": "m1", "source": "i1", "copy": "i2", "plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"},
            {"id": "m2", "source": "i3", "copy": "i4", "plane": {"kind": "base", "axis": "y", "offset": 2}, "mode": "same", "sym": {"o": [0, 0, 0], "n": [0, 2, 0]}},
            {"id": "m3", "source": "i5", "copy": "i6", "plane": {"kind": "face", "inst": "i7", "plane": {"kind": "base", "name": "top"}}, "mode": "hand", "set": "ms5", "sub": "g5"},
            {"id": "m4", "source": "i1", "copy": "i9", "plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"},
            {"id": "m5", "source": "i8", "copy": "i9", "plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"},
            {"id": "m6", "source": "i9", "copy": "i9", "plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"},
            {"id": "m7", "source": "i1", "copy": "i2", "plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "odd"},
            {"id": "m8", "source": "i1", "copy": "i2", "plane": {"kind": "bad"}, "mode": "hand"},
            {"id": "m9", "source": "i1", "copy": "i2", "plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "same"},
            {"id": "m10", "source": "i1", "copy": "i4", "plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"},
            {"id": "x1", "source": "i1", "copy": "i2", "plane": {"kind": "base", "axis": "x", "offset": 0}, "mode": "hand"}
        ]);
        let mut notes = 0usize;
        let ms = read_mirrors(Some(&raw), &mut asm_r, &mut take, Some(&mut notes));
        let mut asm2 = mk_asm();
        let nulls = Value::Array(vec![
            Value::Array(read_mirrors(None, &mut asm2, &mut take, None)),
            Value::Array(read_mirrors(Some(&json!({})), &mut asm2, &mut take, None)),
        ]);
        let of = Value::Array(vec![mirror_of(&asm_r, "i2"), mirror_of(&asm_r, "i1"), mirror_of(&asm_r, "i9")]);
        check_h(
            "read",
            &jv::obj(vec![
                ("ms", Value::Array(ms)),
                ("notes", jv::obj(vec![("dropped", jv::unum(notes))])),
                ("asm", asm_r.clone()),
                ("nulls", nulls),
                ("of", of),
                ("set", Value::Array(mirror_set_of(&asm_r, "ms5"))),
            ]),
            "1acae58937fb4f8d",
        );
        assert!(bad.is_empty(), "{bad:?}");
    }
}
