//! plate-solve.js (0.8 SU.1056 / 0.10): plate and rigid-floor hybrid solve. This slice ports `storyDrifts(prep, R)`;
//! the plate finite elements, mesh and shell solve (prepareShell/runShellSet) follow.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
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
