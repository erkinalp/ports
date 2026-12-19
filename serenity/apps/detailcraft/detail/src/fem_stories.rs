//! app/fem/stories.js (0.9 SU.1056): the floors of a lib/fem frame model and their drifts — masses from cases,
//! stories (rigid diaphragms or free-node levels), rigid floor motion, drift vector/rows. Shared by spectrum, time
//! history and pushover code.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::collapsible_if
)]
use serde_json::{Value, json};

pub const G_MM: f64 = 9806.65;
fn g(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
fn p3(n: &Value) -> [f64; 3] {
    [g(n, "x"), g(n, "y"), g(n, "z")]
}
fn node_index(ids: &Value, id: &str) -> Option<usize> {
    if let Some(v) = ids.get(id).and_then(Value::as_u64) {
        return Some(v as usize);
    }
    ids.as_array().and_then(|a| a.iter().position(|x| x.as_str() == Some(id)))
}
/// `massesFromCases(frame, ids, list)`: downward vertical loads as lumped mass (t) per node, from node/area/member loads.
pub fn masses_from_cases(frame: &Value, ids: &Value, list: &Value) -> Vec<Value> {
    let nodes = frame.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let p: Vec<[f64; 3]> = nodes.iter().map(p3).collect();
    let members = frame.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    let plates = frame.get("plates").and_then(Value::as_array).cloned().unwrap_or_default();
    let cases = frame.get("cases").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut acc: Vec<(usize, f64)> = Vec::new();
    let mut add = |node: usize, force: f64| {
        if !(force < 0.0) {
            return;
        }
        let m = -force / G_MM;
        if let Some(slot) = acc.iter_mut().find(|(n, _)| *n == node) {
            slot.1 += m;
        } else {
            acc.push((node, m));
        }
    };
    for e in list.as_array().into_iter().flatten() {
        let cid = e.get("case").and_then(Value::as_str).unwrap_or("");
        let f = e.get("f").and_then(Value::as_f64).unwrap_or(0.0);
        if !(f > 0.0) {
            continue;
        }
        let Some(c) = cases.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(cid)) else { continue };
        for l in c.get("loads").and_then(Value::as_array).into_iter().flatten() {
            let ty = l.get("type").and_then(Value::as_str).unwrap_or("");
            if ty == "node" {
                if let Some(n) = l.get("node").and_then(Value::as_str).and_then(|id| node_index(ids, id)) {
                    add(n, l.get("F").and_then(Value::as_array).and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0) * f);
                }
                continue;
            }
            if ty == "area" {
                let pid = l.get("plate").and_then(Value::as_str).unwrap_or("");
                let Some(pl) = plates.iter().find(|q| q.get("id").and_then(Value::as_str) == Some(pid)) else { continue };
                let ns: Vec<usize> =
                    pl.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(|n| node_index(ids, n.as_str()?)).collect();
                if ns.len() != 4 {
                    continue;
                }
                let q = [p[ns[0]], p[ns[1]], p[ns[2]], p[ns[3]]];
                let d1 = [q[2][0] - q[0][0], q[2][1] - q[0][1], q[2][2] - q[0][2]];
                let d2 = [q[3][0] - q[1][0], q[3][1] - q[1][1], q[3][2] - q[1][2]];
                let cr = [d1[1] * d2[2] - d1[2] * d2[1], d1[2] * d2[0] - d1[0] * d2[2], d1[0] * d2[1] - d1[1] * d2[0]];
                let ln = (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
                let area = 0.5 * ln;
                let nz = if ln != 0.0 { cr[2] / ln } else { 0.0 };
                let dir = l.get("dir").and_then(Value::as_str).unwrap_or("");
                let cz = if dir == "Z" {
                    1.0
                } else if dir == "n" {
                    nz
                } else {
                    0.0
                };
                for nd in ns {
                    add(nd, g(l, "p") * f * cz * area / 4.0);
                }
                continue;
            }
            let mid = l.get("member").and_then(Value::as_str).unwrap_or("");
            let Some(m) = members.iter().find(|q| q.get("id").and_then(Value::as_str) == Some(mid)) else { continue };
            let i = m.get("i").and_then(Value::as_str).and_then(|n| node_index(ids, n)).unwrap_or(0);
            let j = m.get("j").and_then(Value::as_str).and_then(|n| node_index(ids, n)).unwrap_or(0);
            let ax = crate::frame_model::axes_of(p[i], p[j], m.get("roll").and_then(Value::as_f64).unwrap_or(0.0));
            let l_full = g(&ax, "L");
            let dir = l.get("dir").and_then(Value::as_str).unwrap_or("");
            let cz = if dir == "Z" {
                1.0
            } else if dir == "X" || dir == "Y" {
                0.0
            } else if dir == "x" {
                ax.pointer("/ex/2").and_then(Value::as_f64).unwrap_or(0.0)
            } else if dir == "y" {
                ax.pointer("/ey/2").and_then(Value::as_f64).unwrap_or(0.0)
            } else {
                ax.pointer("/ez/2").and_then(Value::as_f64).unwrap_or(0.0)
            };
            if cz == 0.0 {
                continue;
            }
            if ty == "point" {
                let a = (g(l, "a") / l_full).clamp(0.0, 1.0);
                let ff = g(l, "P") * f * cz;
                add(i, ff * (1.0 - a));
                add(j, ff * a);
                continue;
            }
            let a = l.get("a").and_then(Value::as_f64).unwrap_or(0.0);
            let b = l.get("b").and_then(Value::as_f64).unwrap_or(l_full).min(l_full);
            let w1 = g(l, "w");
            let w2 = l.get("w2").and_then(Value::as_f64).unwrap_or(w1);
            let len = b - a;
            if !(len > 0.0) {
                continue;
            }
            let ff = (w1 + w2) / 2.0 * len * f * cz;
            let xc = if w1 + w2 != 0.0 { a + len * (w1 + 2.0 * w2) / (3.0 * (w1 + w2)) } else { a + len / 2.0 };
            let t = (xc / l_full).clamp(0.0, 1.0);
            add(i, ff * (1.0 - t));
            add(j, ff * t);
        }
    }
    acc.into_iter().map(|(node, m)| json!({ "node": node, "m": [m, m, m] })).collect()
}
/// `storiesOf(fem, frame)`: rigid floors (diaphragms) or levels with ≥2 free nodes; probes at x/y/diagonal extremes.
pub fn stories_of(fem: &Value, frame: &Value) -> Value {
    let p: Vec<[f64; 3]> = fem
        .get("nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|n| {
            let a = n.as_array();
            [
                a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
            ]
        })
        .collect();
    let fixes = fem.get("fix").and_then(Value::as_array).cloned().unwrap_or_default();
    let held: Vec<usize> = fixes
        .iter()
        .filter(|f| {
            let dofs: Vec<i64> = f.get("dofs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect();
            [0, 1, 2].iter().all(|d| dofs.contains(d))
        })
        .filter_map(|f| f.get("node").and_then(Value::as_u64).map(|v| v as usize))
        .collect();
    let base_z = if !held.is_empty() {
        held.iter().filter_map(|n| p.get(*n)).map(|q| q[2]).fold(f64::INFINITY, f64::min)
    } else {
        p.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min)
    };
    let dias = fem.get("diaphragms").and_then(Value::as_array).cloned().unwrap_or_default();
    let frame_dias = frame.get("diaphragms").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut floors: Vec<(String, Vec<usize>)> = Vec::new();
    if !dias.is_empty() {
        for (k, d) in dias.iter().enumerate() {
            let name = frame_dias
                .get(k)
                .and_then(|f| f.get("name").or_else(|| f.get("id")))
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("Level {}", k + 1));
            let ns: Vec<usize> =
                d.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
            floors.push((name, ns));
        }
    } else {
        let mut by: Vec<(i64, Vec<usize>)> = Vec::new();
        for (n, q) in p.iter().enumerate() {
            if held.contains(&n) || q[2] - base_z < 1.0 {
                continue;
            }
            let key = q[2].round() as i64;
            if let Some(slot) = by.iter_mut().find(|(k, _)| *k == key) {
                slot.1.push(n);
            } else {
                by.push((key, vec![n]));
            }
        }
        for (k, (_, ns)) in by.into_iter().filter(|(_, ns)| ns.len() >= 2).enumerate() {
            floors.push((format!("Level {}", k + 1), ns));
        }
    }
    let mut stories: Vec<Value> = Vec::new();
    for (name, ns) in floors {
        if ns.is_empty() {
            continue;
        }
        let z = ns.iter().map(|n| p[*n][2]).sum::<f64>() / ns.len() as f64;
        let pick = |key: &dyn Fn([f64; 3]) -> f64, sign: f64| -> usize {
            ns.iter().copied().reduce(|b, n| if sign * key(p[n]) > sign * key(p[b]) { n } else { b }).unwrap_or(0)
        };
        let mut set: Vec<usize> = Vec::new();
        for n in [
            pick(&|q| q[0], 1.0),
            pick(&|q| q[0], -1.0),
            pick(&|q| q[1], 1.0),
            pick(&|q| q[1], -1.0),
            pick(&|q| q[0] + q[1], 1.0),
            pick(&|q| q[0] + q[1], -1.0),
            pick(&|q| q[0] - q[1], 1.0),
            pick(&|q| q[0] - q[1], -1.0),
        ] {
            if !set.contains(&n) {
                set.push(n);
            }
        }
        let probes: Vec<Value> = set.iter().map(|n| json!({ "node": n, "x": p[*n][0], "y": p[*n][1] })).collect();
        let xc = ns.iter().map(|n| p[*n][0]).sum::<f64>() / ns.len() as f64;
        let yc = ns.iter().map(|n| p[*n][1]).sum::<f64>() / ns.len() as f64;
        stories.push(json!({ "name": name, "z": z, "nodes": ns, "probes": probes, "xc": xc, "yc": yc }));
    }
    stories.sort_by(|a, b| g(a, "z").total_cmp(&g(b, "z")));
    for k in 0..stories.len() {
        let prev = if k > 0 { g(&stories[k - 1], "z") } else { base_z };
        stories[k]["h"] = json!(g(&stories[k], "z") - prev);
    }
    json!({ "stories": stories, "baseZ": base_z })
}
/// `floorMotion(fem, st, full)`: rigid in-plane motion [Ux,Uy,Rz] of a floor by least squares.
pub fn floor_motion(fem: &Value, st: &Value, full: &[f64]) -> [f64; 3] {
    let p: Vec<[f64; 3]> = fem
        .get("nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|n| {
            let a = n.as_array();
            [
                a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
            ]
        })
        .collect();
    let ns: Vec<usize> =
        st.get("nodes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
    if ns.is_empty() {
        return [0.0, 0.0, 0.0];
    }
    let n = ns.len() as f64;
    let mut ux = 0.0;
    let mut uy = 0.0;
    for &q in &ns {
        ux += full.get(6 * q).copied().unwrap_or(0.0);
        uy += full.get(6 * q + 1).copied().unwrap_or(0.0);
    }
    ux /= n;
    uy /= n;
    let xc = g(st, "xc");
    let yc = g(st, "yc");
    let mut num = 0.0;
    let mut den = 0.0;
    for &q in &ns {
        let dx = p.get(q).map(|v| v[0]).unwrap_or(0.0) - xc;
        let dy = p.get(q).map(|v| v[1]).unwrap_or(0.0) - yc;
        num += dx * (full.get(6 * q + 1).copied().unwrap_or(0.0) - uy) - dy * (full.get(6 * q).copied().unwrap_or(0.0) - ux);
        den += dx * dx + dy * dy;
    }
    [ux, uy, if den > 1e-9 { num / den } else { full.get(6 * ns[0] + 5).copied().unwrap_or(0.0) }]
}
/// `driftVector(fem, stories, full)`: signed drift of every probe, X then Y, story by story.
pub fn drift_vector(fem: &Value, stories: &Value, full: &[f64]) -> Vec<f64> {
    let ss = stories.as_array().cloned().unwrap_or_default();
    let mot: Vec<[f64; 3]> = ss.iter().map(|st| floor_motion(fem, st, full)).collect();
    let mut out = Vec::new();
    for k in 0..ss.len() {
        let a = mot[k];
        let b = if k > 0 { mot[k - 1] } else { [0.0, 0.0, 0.0] };
        let sb = if k > 0 { ss.get(k - 1) } else { None };
        let st = &ss[k];
        let (xc, yc) = (g(st, "xc"), g(st, "yc"));
        let (sxc, syc) = (sb.map(|q| g(q, "xc")).unwrap_or(0.0), sb.map(|q| g(q, "yc")).unwrap_or(0.0));
        for p in st.get("probes").and_then(Value::as_array).into_iter().flatten() {
            let (x, y) = (g(p, "x"), g(p, "y"));
            let ax = a[0] - (y - yc) * a[2];
            let ay = a[1] + (x - xc) * a[2];
            let bx = if sb.is_some() { b[0] - (y - syc) * b[2] } else { 0.0 };
            let by = if sb.is_some() { b[1] + (x - sxc) * b[2] } else { 0.0 };
            out.push(ax - bx);
            out.push(ay - by);
        }
    }
    out
}
/// `probeCount(stories)`.
pub fn probe_count(stories: &Value) -> usize {
    stories.as_array().into_iter().flatten().map(|st| st.get("probes").and_then(Value::as_array).map_or(0, Vec::len)).sum()
}
/// `driftRows(fem, stories, vec)`: per story the worst probe drift in X and Y.
pub fn drift_rows(stories: &Value, vec: &[f64]) -> Vec<Value> {
    let ss = stories.as_array().cloned().unwrap_or_default();
    let mut at = 0usize;
    let mut out = Vec::new();
    for st in &ss {
        let mut mx = (0.0f64, Value::Null);
        let mut my = (0.0f64, Value::Null);
        let probes = st.get("probes").and_then(Value::as_array).cloned().unwrap_or_default();
        for p in &probes {
            let dx = vec.get(at).copied().unwrap_or(0.0);
            at += 1;
            let dy = vec.get(at).copied().unwrap_or(0.0);
            at += 1;
            if dx.abs() > mx.0.abs() {
                mx = (dx, p.get("node").cloned().unwrap_or(Value::Null));
            }
            if dy.abs() > my.0.abs() {
                my = (dy, p.get("node").cloned().unwrap_or(Value::Null));
            }
        }
        let h = g(st, "h");
        out.push(json!({
            "name": st.get("name"), "z": st.get("z"), "h": h, "dx": mx.0, "dy": my.0, "nodeX": mx.1, "nodeY": my.1,
            "ratioX": if h > 0.0 { Some(mx.0.abs() / h) } else { None }, "ratioY": if h > 0.0 { Some(my.0.abs() / h) } else { None }
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn stories_and_drifts() {
        let nodes = json!([
            [0, 0, 0],
            [1000, 0, 0],
            [0, 1000, 0],
            [1000, 1000, 0],
            [0, 0, 3000],
            [1000, 0, 3000],
            [0, 1000, 3000],
            [1000, 1000, 3000]
        ]);
        let frame = json!({
            "nodes": nodes.as_array().unwrap().iter().enumerate().map(|(i, p)| json!({ "id": format!("n{i}"), "x": p[0], "y": p[1], "z": p[2] })).collect::<Vec<_>>(),
            "members": [], "cases": [], "diaphragms": []
        });
        let fem = json!({ "nodes": nodes, "fix": [
            { "node": 0, "dofs": [0,1,2] }, { "node": 1, "dofs": [0,1,2] }, { "node": 2, "dofs": [0,1,2] }, { "node": 3, "dofs": [0,2] }
        ] });
        let r = stories_of(&fem, &frame);
        assert_eq!(r["baseZ"].as_f64(), Some(0.0));
        let s = &r["stories"][0];
        assert_eq!(s["name"], json!("Level 1"));
        assert_eq!(s["z"].as_f64(), Some(3000.0));
        assert_eq!(s["h"].as_f64(), Some(3000.0));
        assert_eq!(s["nodes"], json!([4, 5, 6, 7]));
        assert_eq!(s["probes"].as_array().map_or(0, Vec::len), 4);
        assert_eq!(s["probes"][0]["node"], json!(5));
        assert_eq!(s["probes"][1]["node"], json!(4));
        assert_eq!(s["xc"].as_f64(), Some(500.0));
        let mut full = vec![0.0f64; 48];
        for q in 4..8 {
            full[6 * q] = 0.001;
        }
        let m = floor_motion(&fem, s, &full);
        assert!((m[0] - 0.001).abs() < 1e-12);
        let dv = drift_vector(&fem, &r["stories"], &full);
        assert_eq!(dv.len(), 8);
        assert!((dv[0] - 0.001).abs() < 1e-12);
        assert_eq!(probe_count(&r["stories"]), 4);
        let rows = drift_rows(&r["stories"], &dv);
        assert_eq!(rows[0]["nodeX"], json!(5));
        assert!(rows[0]["nodeY"].is_null());
        assert!((rows[0]["ratioX"].as_f64().unwrap_or(0.0) - 3.3333333333333335e-7).abs() < 1e-15);
        let ids = json!({ "n0": 0, "n1": 1 });
        let fr2 = json!({
            "nodes": [{ "id": "n0", "x": 0, "y": 0, "z": 0 }, { "id": "n1", "x": 1000, "y": 0, "z": 0 }],
            "members": [{ "id": "e1", "i": "n0", "j": "n1", "roll": 0 }],
            "cases": [{ "id": "c1", "loads": [
                { "type": "node", "node": "n0", "F": [0,0,-1000,0,0,0] },
                { "type": "udl", "member": "e1", "dir": "Z", "w": -10, "a": 0, "b": 1000 }
            ] }], "plates": []
        });
        let ms = masses_from_cases(&fr2, &ids, &json!([{ "case": "c1", "f": 1 }]));
        assert_eq!(ms.len(), 2);
        assert_eq!(ms[0]["node"], json!(0));
        assert!((ms[0]["m"][0].as_f64().unwrap_or(0.0) - 0.6118297277867569).abs() < 1e-12);
        assert!((ms[1]["m"][0].as_f64().unwrap_or(0.0) - 0.5098581064889641).abs() < 1e-12);
    }
}
