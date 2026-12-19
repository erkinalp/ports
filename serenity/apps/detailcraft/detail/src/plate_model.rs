//! plate-model.js (0.8 SU.1056 / 0.10): raw plate, diaphragm and area-load cleaning for the frame model.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::too_many_lines)]
use serde_json::{Value, json};

pub const PLATE_LIMIT: usize = 50000;
pub const AREA_DIRS: [&str; 4] = ["X", "Y", "Z", "n"];
fn id(v: Option<&Value>) -> String {
    let s = match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().chars().take(40).collect()
}
fn txt(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().chars().take(max).collect()
}
fn fin(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    let n = crate::js::num(v);
    if n.is_finite() && n >= lo && n <= hi { Some(n) } else { None }
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cr(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// `convexQuad(P)`: the four corners make a strictly convex quadrilateral seen along its own normal.
pub fn convex_quad(p: &[[f64; 3]; 4]) -> bool {
    let n = cr(sub(p[2], p[0]), sub(p[3], p[1]));
    let ln = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if !(ln > 0.0) {
        return false;
    }
    for i in 0..4 {
        let e0 = sub(p[(i + 1) % 4], p[i]);
        let e1 = sub(p[(i + 2) % 4], p[(i + 1) % 4]);
        let c = cr(e0, e1);
        let s = (c[0] * n[0] + c[1] * n[1] + c[2] * n[2]) / ln;
        let (e1l, e2l) = (crate::js::hypot3(e0[0], e0[1], e0[2]), crate::js::hypot3(e1[0], e1[1], e1[2]));
        if !(s > 1e-3 * e1l * e2l) {
            return false;
        }
    }
    true
}
/// `cleanPlates(list, ctx, warn)`.
pub fn clean_plates(
    list: &Value,
    node_ids: &[String],
    mat_ids: &[String],
    at: &dyn Fn(&str) -> Option<[f64; 3]>,
    warnings: &mut Vec<Value>,
) -> Vec<Value> {
    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for p in list.as_array().into_iter().flatten().take(PLATE_LIMIT) {
        let pid = id(p.get("id"));
        let nodes: Option<Vec<String>> =
            p.get("nodes").and_then(Value::as_array).filter(|a| a.len() == 4).map(|a| a.iter().map(|x| id(Some(x))).collect());
        let t = fin(p.get("t"), 1e-6, 1e5);
        let material = id(p.get("material"));
        let unique = nodes.as_ref().is_some_and(|n| {
            let mut u = n.clone();
            u.sort();
            u.dedup();
            u.len() == 4
        });
        let bad = pid.is_empty()
            || nodes.as_ref().is_none_or(|n| n.iter().any(|n| !node_ids.contains(n)))
            || !unique
            || t.is_none()
            || !mat_ids.contains(&material);
        if bad {
            warnings.push(json!({ "code": "bad-plate", "id": pid }));
            continue;
        }
        if seen.contains(&pid) {
            warnings.push(json!({ "code": "duplicate", "kind": "plate", "id": pid }));
            continue;
        }
        let ns = nodes.unwrap_or_default();
        let pts: Vec<[f64; 3]> = ns.iter().filter_map(|n| at(n)).collect();
        let quad = if pts.len() == 4 { Some([pts[0], pts[1], pts[2], pts[3]]) } else { None };
        if quad.is_none_or(|q| !convex_quad(&q)) {
            warnings.push(json!({ "code": "plate-shape", "id": pid }));
            continue;
        }
        seen.push(pid.clone());
        let mut o = json!({ "id": pid, "nodes": ns, "t": t, "material": material });
        if let Some(fr) = p.get("from")
            && fr.is_object()
        {
            o["from"] = json!({ "app": txt(fr.get("app"), 20), "ref": txt(fr.get("ref"), 60) });
        }
        out.push(o);
    }
    out
}
/// `cleanDiaphragms(list, ctx, warn)`; `nodes` is the cleaned node list (id, z).
pub fn clean_diaphragms(list: &Value, node_ids: &[String], nodes: &[(String, f64)], warnings: &mut Vec<Value>) -> Vec<Value> {
    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    for d in list.as_array().into_iter().flatten().take(1000) {
        let did = id(d.get("id"));
        if did.is_empty() || seen.contains(&did) {
            warnings.push(json!({ "code": if did.is_empty() { "bad-diaphragm" } else { "duplicate" }, "kind": "diaphragm", "id": did }));
            continue;
        }
        let z = fin(d.get("z"), -1e12, 1e12);
        let mut nodes_v: Option<Vec<String>> = None;
        if let Some(arr) = d.get("nodes").and_then(Value::as_array) {
            let mut ns: Vec<String> = arr.iter().map(|n| id(Some(n))).filter(|n| node_ids.contains(n)).collect();
            ns.sort();
            ns.dedup();
            nodes_v = Some(ns);
        } else if let Some(z) = z {
            let tol = fin(d.get("tol"), 0.0, 1e4).unwrap_or(1.0);
            nodes_v = Some(nodes.iter().filter(|(_, nz)| (nz - z).abs() <= tol).map(|(n, _)| n.clone()).collect());
        }
        let Some(ns) = nodes_v else {
            warnings.push(json!({ "code": "bad-diaphragm", "id": did }));
            continue;
        };
        let free: Vec<String> = ns.iter().filter(|n| !taken.contains(n)).cloned().collect();
        if free.len() < ns.len() {
            warnings.push(json!({ "code": "diaphragm-shared", "id": did, "n": ns.len() - free.len() }));
        }
        if free.len() < 2 {
            warnings.push(json!({ "code": "bad-diaphragm", "id": did }));
            continue;
        }
        seen.push(did.clone());
        for n in &free {
            taken.push(n.clone());
        }
        let zz = z.unwrap_or_else(|| nodes.iter().filter(|(n, _)| free.contains(n)).map(|(_, z)| *z).sum::<f64>() / free.len() as f64);
        let nm = txt(d.get("name"), 80);
        let name = if nm.is_empty() { did.clone() } else { nm };
        let mut o = json!({ "id": did, "name": name, "z": zz, "nodes": free });
        if let (Some(mx), Some(my)) = (fin(d.pointer("/master/x"), -1e12, 1e12), fin(d.pointer("/master/y"), -1e12, 1e12)) {
            o["master"] = json!({ "x": mx, "y": my });
        }
        out.push(o);
    }
    out
}
/// `cleanAreaLoad(l, plateIds)`.
pub fn clean_area_load(l: &Value, plate_ids: &[String]) -> Option<Value> {
    if l.get("type").and_then(Value::as_str) != Some("area") || plate_ids.is_empty() {
        return None;
    }
    let plate = id(l.get("plate"));
    let p = fin(l.get("p"), -1e12, 1e12)?;
    let dir = l.get("dir").and_then(Value::as_str)?;
    if !plate_ids.contains(&plate) || !AREA_DIRS.contains(&dir) {
        return None;
    }
    Some(json!({ "type": "area", "plate": plate, "dir": dir, "p": p }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn plate_and_diaphragm_cleaning() {
        let ns = vec!["n1".to_string(), "n2".to_string(), "n3".to_string(), "n4".to_string()];
        let ms = vec!["m1".to_string()];
        let at = |n: &str| -> Option<[f64; 3]> {
            match n {
                "n1" => Some([0.0, 0.0, 0.0]),
                "n2" => Some([1000.0, 0.0, 0.0]),
                "n3" => Some([1000.0, 1000.0, 0.0]),
                "n4" => Some([0.0, 1000.0, 0.0]),
                _ => None,
            }
        };
        let mut w = Vec::new();
        let plates = clean_plates(
            &json!([{ "id": "p1", "nodes": ["n1", "n2", "n3", "n4"], "t": 150, "material": "m1", "from": { "app": "x", "ref": "p1" } }]),
            &ns,
            &ms,
            &at,
            &mut w,
        );
        assert!(w.is_empty());
        assert_eq!(plates.len(), 1);
        assert_eq!(plates[0]["id"], json!("p1"));
        assert_eq!(plates[0]["from"]["app"], json!("x"));
        let nd = vec![("n1".to_string(), 0.0), ("n2".to_string(), 0.0), ("n3".to_string(), 0.0), ("n4".to_string(), 0.0)];
        let di = clean_diaphragms(&json!([{ "id": "d1", "name": "Floor", "z": 0 }]), &ns, &nd, &mut w);
        assert_eq!(di.len(), 1);
        assert_eq!(di[0]["name"], json!("Floor"));
        assert_eq!(di[0]["z"].as_f64(), Some(0.0));
        assert_eq!(di[0]["nodes"].as_array().map_or(0, Vec::len), 4);
        let area = clean_area_load(&json!({ "type": "area", "plate": "p1", "dir": "Z", "p": -5 }), &["p1".to_string()]);
        assert_eq!(area, Some(json!({ "type": "area", "plate": "p1", "dir": "Z", "p": -5.0 })));
    }
}
