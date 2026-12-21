//! app/fem/frame-fem.js (0.9 SU.908 / SU.1056): what the Analysis panels call — a cleaned frame model as a modal
//! FEM result (natural frequencies, periods, effective modal masses in X/Y/Z, cumulative sums, total mass, warnings,
//! the assembled system and the modal result) and one mode as a frame result set for the panel's drawing.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::too_many_lines, clippy::cast_possible_truncation)]

use crate::fem_bim::{FemConv, from_frame};
use crate::fem_model::{Modal, ModalOpts, Sys, beam_ends, build, modal};
use serde_json::{Map, Value, json};

pub const MODAL_NOTE: &str = crate::fem_model::NOTE;

/// Result of `modalOfFrame`: rows/total/mass/dofs/warnings and the assembled model for `modeSolution`.
pub struct ModalFrameOut {
    pub ok: bool,
    pub error: Option<Value>,
    pub rows: Vec<Value>,
    pub total: [f64; 3],
    pub mass: f64,
    pub dofs: usize,
    pub warnings: Vec<Value>,
    pub sys: Option<Sys>,
    pub modal: Option<Modal>,
    pub conv: Option<FemConv>,
}

fn bad(error: Value, warnings: Vec<Value>) -> ModalFrameOut {
    ModalFrameOut {
        ok: false,
        error: Some(error),
        rows: Vec::new(),
        total: [0.0, 0.0, 0.0],
        mass: 0.0,
        dofs: 0,
        warnings,
        sys: None,
        modal: None,
        conv: None,
    }
}
fn num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

/// `modalOfFrame(model, { n = 6, bending = 'mitc4', masses = null })`.
pub fn modal_of_frame(model: &Value, n: f64, bending: &str, masses: Option<&Value>) -> ModalFrameOut {
    let mut warnings: Vec<Value> = Vec::new();
    let mut conv = from_frame(model);
    let bend = if bending == "dkq" { "dkq" } else { "mitc4" };
    if let Some(shs) = conv.model.get_mut("shells").and_then(Value::as_array_mut) {
        for s in shs {
            if let Some(o) = s.as_object_mut() {
                o.insert("bending".into(), json!(bend));
            }
        }
    }
    let has_masses = masses.and_then(Value::as_array).is_some_and(|a| !a.is_empty());
    if has_masses {
        if let Some(o) = conv.model.as_object_mut() {
            o.insert("masses".into(), masses.cloned().unwrap_or(Value::Array(Vec::new())));
        }
    }
    let beam_mass = conv.model.get("beams").and_then(Value::as_array).into_iter().flatten().any(|b| num(b.get("rho")) != 0.0);
    let shell_mass = conv.model.get("shells").and_then(Value::as_array).into_iter().flatten().any(|s| num(s.get("rho")) != 0.0);
    if !(beam_mass || shell_mass || has_masses) {
        return bad(json!({ "code": "no-mass" }), warnings);
    }
    let sys = match build(&conv.model, true) {
        Ok(s) => s,
        Err(e) => return bad(json!({ "code": "internal", "message": e }), warnings),
    };
    if sys.ndof == 0 {
        return bad(json!({ "code": "no-dofs" }), warnings);
    }
    let floor = n.floor();
    let flo = if floor != 0.0 && floor.is_finite() { floor } else { 1.0 };
    let want = (1.0f64.max(60.0f64.min(flo))) as usize;
    let res = match modal(&sys, want.min(sys.ndof), &ModalOpts { max_iter: 80, ..ModalOpts::default() }) {
        Ok(r) => r,
        Err(e) => return bad(json!({ "code": "internal", "message": e }), warnings),
    };
    if !res.ok {
        warnings.push(json!({ "code": "not-converged" }));
    }
    if res.freq_hz.len() < want {
        warnings.push(json!({ "code": "few-modes", "n": res.freq_hz.len() }));
    }
    let mut dir_of = vec![-1i8; sys.ndof];
    for d in 0..sys.red.len() {
        if sys.red[d] >= 0 {
            dir_of[sys.red[d] as usize] = (d % 6) as i8;
        }
    }
    let m = sys.m.as_ref();
    let mut mr: Vec<(Vec<f64>, Vec<f64>)> = Vec::new();
    for a in 0..3usize {
        let mut r = vec![0.0f64; sys.ndof];
        for i in 0..sys.ndof {
            if dir_of[i] as usize == a && dir_of[i] >= 0 {
                r[i] = 1.0;
            }
        }
        let mut y = vec![0.0f64; sys.ndof];
        if let Some(mm) = m {
            for i in 0..sys.ndof {
                let mut s = 0.0;
                for p in mm.ptr[i] as usize..mm.ptr[i + 1] as usize {
                    s += mm.val[p] * r[mm.col[p] as usize];
                }
                y[i] = s;
            }
        }
        mr.push((r, y));
    }
    let mut total = [0.0f64; 3];
    for (a, (r, y)) in mr.iter().enumerate() {
        let mut s = 0.0;
        for i in 0..r.len() {
            s += r[i] * y[i];
        }
        total[a] = s * 1000.0;
    }
    let mut cum = [0.0f64; 3];
    let mut rows = Vec::new();
    for (k, full) in res.modes.iter().enumerate() {
        let mut mass = [0.0f64; 3];
        for a in 0..3 {
            let y = &mr[a].1;
            let mut g = 0.0;
            for d in 0..sys.red.len() {
                if sys.red[d] >= 0 {
                    let idx = sys.red[d] as usize;
                    if idx < full.len() && idx < y.len() {
                        g += full[d] * y[idx];
                    }
                }
            }
            mass[a] = g * g * 1000.0;
        }
        for a in 0..3 {
            cum[a] += mass[a];
        }
        let hz = res.freq_hz[k];
        let omega = res.omega[k];
        let period = if hz > 0.0 { 1.0 / hz } else { f64::INFINITY };
        let pv = if period.is_finite() { json!(period) } else { Value::Null };
        rows.push(json!({
            "n": k + 1, "hz": hz, "omega": omega, "period": pv,
            "mass": mass, "cum": cum
        }));
    }
    let mut mass = 0.0;
    for e in &sys.el {
        if let Some(mm) = &e.m {
            let nn = e.dofs.len();
            for a in 0..nn {
                if e.dofs[a] % 6 == 0 {
                    for b in 0..nn {
                        if e.dofs[b] % 6 == 0 {
                            mass += mm[a * nn + b];
                        }
                    }
                }
            }
        }
    }
    for q in conv.model.get("masses").and_then(Value::as_array).into_iter().flatten() {
        let node = q.get("node").and_then(Value::as_u64).unwrap_or(0) as usize;
        let d = 6 * node;
        if d < sys.red.len() && (sys.red[d] >= 0 || sys.slave[d].is_some()) {
            let m0 = q.get("m").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0);
            mass += m0;
        }
    }
    ModalFrameOut {
        ok: true,
        error: None,
        rows,
        total,
        mass: mass * 1000.0,
        dofs: sys.ndof,
        warnings,
        sys: Some(sys),
        modal: Some(res),
        conv: Some(conv),
    }
}

/// `modeSolution(sol, out, k)`: a copy of the frame solution holding mode k (0-based) as the result set `mode:k+1`.
pub fn mode_solution(sol: &Value, out: &ModalFrameOut, k: usize) -> Value {
    let Some(modal) = &out.modal else { return json!({ "sol": sol, "key": Value::Null }) };
    let Some(sys) = &out.sys else { return json!({ "sol": sol, "key": Value::Null }) };
    let Some(conv) = &out.conv else { return json!({ "sol": sol, "key": Value::Null }) };
    let full = modal.modes.get(k).cloned().unwrap_or_default();
    let key = format!("mode:{}", k + 1);
    let nodes = conv.model.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let nn = nodes.len();
    let mut u = vec![0.0f64; 6 * nn];
    for d in 0..u.len() {
        u[d] = full.get(d).copied().unwrap_or(0.0);
    }
    let beams = conv.model.get("beams").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut ends = vec![0.0f64; 12 * beams.len()];
    for (m, _) in beams.iter().enumerate() {
        if let Some(e) = beam_ends(sys, &full, m) {
            for (i, v) in e.iter().enumerate() {
                if 12 * m + i < ends.len() {
                    ends[12 * m + i] = *v;
                }
            }
        }
    }
    let mut base = sol
        .get("results")
        .and_then(Value::as_object)
        .and_then(|o| o.values().next())
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    base.insert("id".into(), json!(key));
    base.insert("kind".into(), json!("mode"));
    base.insert("name".into(), json!(format!("Mode {}", k + 1)));
    base.insert("u".into(), json!(u));
    base.insert("ends".into(), json!(ends));
    base.insert("loads".into(), json!(beams.iter().map(|_| json!([])).collect::<Vec<_>>()));
    base.insert("reactions".into(), json!(vec![0.0f64; 6 * nn]));
    base.insert("second".into(), Value::Null);
    let r = Value::Object(base);
    let mut results = Map::new();
    results.insert(key.clone(), r);
    let mut sol2 = sol.as_object().cloned().unwrap_or_default();
    sol2.insert("results".into(), Value::Object(results));
    json!({ "sol": Value::Object(sol2), "key": key })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fem_bim::{frame_loads, from_frame, resolve_area_loads};
    use crate::fem_shell::shell_axes;
    use serde_json::json;

    fn near(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }

    #[test]
    fn frame_fem_oracle() {
        // oracle: node on app/fem/bim.js + frame-fem.js
        let frame = json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [{ "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 0, "y": 0, "z": 3000 }],
            "materials": [{ "id": "m1", "E": 210000, "G": 80769.23076923077, "rho": 7850 }],
            "sections": [{ "id": "s1", "A": 2500, "Iy": 1e6, "Iz": 1.2e6, "J": 1e6 }],
            "members": [{ "id": "e1", "i": "n1", "j": "n2", "section": "s1", "material": "m1", "roll": 0 }],
            "supports": [{ "node": "n1", "fix": [true, true, true, true, true, true] }],
            "plates": [], "diaphragms": [],
            "cases": [
                { "id": "c1", "loads": [
                    { "type": "node", "node": "n2", "F": [1000, 0, -500, 0, 0, 0] },
                    { "type": "udl", "member": "e1", "dir": "Z", "w": -10 }
                ], "selfWeight": 1 },
                { "id": "c2", "loads": [] }
            ], "combos": []
        });
        let conv = from_frame(&frame);
        assert_eq!(conv.ids.get("n1"), Some(&0));
        assert_eq!(conv.ids.get("n2"), Some(&1));
        let m = &conv.model;
        assert_eq!(m["nodes"], json!([[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]));
        assert_eq!(m["beams"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(m["beams"][0]["i"], json!(0));
        assert_eq!(m["beams"][0]["E"], json!(210000.0));
        assert_eq!(m["beams"][0]["rho"], json!(7850.0));
        assert_eq!(m["beams"][0]["id"], json!("e1"));
        assert_eq!(m["fix"], json!([{ "node": 0, "dofs": [0, 1, 2, 3, 4, 5] }]));
        assert_eq!(m["shells"], json!([]));
        assert_eq!(m["springs"], json!([]));
        assert!(m.get("diaphragms").is_none());
        let fl = frame_loads(&frame, &conv.ids, "c1");
        assert_eq!(fl["loads"]["nodal"], json!([{ "node": 1, "F": [1000, 0, -500, 0, 0, 0] }]));
        assert_eq!(fl["loads"]["area"], json!([]));
        assert_eq!(fl["loads"]["gravity"], json!([0.0, 0.0, -9.80665]));
        assert_eq!(fl["warnings"], json!([{ "code": "member-loads" }]));
        let fln = frame_loads(&frame, &conv.ids, "zz");
        assert_eq!(fln["loads"], json!({ "nodal": [], "area": [] }));
        assert_eq!(fln["warnings"], json!([{ "code": "no-case", "id": "zz" }]));
        let fem = json!({
            "nodes": [[0,0,0],[1000,0,0],[1000,1000,0],[0,1000,0]],
            "shells": [{ "n": [0,1,2,3] }]
        });
        let loads = json!({ "nodal": [], "area": [
            { "shell": 0, "dir": "Z", "p": -5 }, { "shell": 0, "dir": "n", "p": 2 }
        ] });
        let rl = resolve_area_loads(&fem, &loads);
        assert_eq!(rl["area"], json!([{ "shell": 0, "q": [0.0, 0.0, -5.0] }, { "shell": 0, "q": [0.0, 0.0, 2.0] }]));
        assert_eq!(rl["nodal"], json!([]));
        let _ = shell_axes(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]]);
        // modalOfFrame
        let out = modal_of_frame(&frame, 2.0, "mitc4", None);
        assert!(out.ok);
        assert_eq!(out.dofs, 6);
        assert_eq!(out.rows.len(), 2);
        near(out.rows[0]["hz"].as_f64().unwrap_or(0.0), 6.462388647775486, 1e-6);
        near(out.rows[0]["omega"].as_f64().unwrap_or(0.0), 40.60438540098709, 1e-6);
        near(out.rows[0]["period"].as_f64().unwrap_or(0.0), 0.15474154442014637, 1e-9);
        near(out.rows[0]["mass"][0].as_f64().unwrap_or(0.0), 21.506246954693314, 1e-6);
        near(out.rows[0]["mass"][1].as_f64().unwrap_or(0.0), 0.0, 1e-9);
        near(out.rows[0]["cum"][0].as_f64().unwrap_or(0.0), 21.506246954693314, 1e-6);
        near(out.rows[1]["hz"].as_f64().unwrap_or(0.0), 7.079192075640613, 1e-6);
        near(out.rows[1]["mass"][0].as_f64().unwrap_or(0.0), 0.0, 1e-9);
        near(out.rows[1]["mass"][1].as_f64().unwrap_or(0.0), 21.506246954535367, 1e-6);
        near(out.rows[1]["cum"][1].as_f64().unwrap_or(0.0), 21.506246954535367, 1e-6);
        near(out.total[0], 21.867857142857144, 1e-6);
        near(out.total[1], 21.867857142857144, 1e-6);
        near(out.total[2], 19.625, 1e-6);
        near(out.mass, 58.875, 1e-6);
        assert_eq!(json!(out.warnings), json!([]));
        let md = out.modal.as_ref().expect("modal");
        assert_eq!(md.iter, 5);
        near(md.omega[0], 40.60438540098709, 1e-6);
        near(md.freq_hz[1], 7.079192075640613, 1e-6);
        // modeSolution
        let sol = json!({ "results": { "case:c1": {
            "id": "case:c1", "kind": "case", "name": "Case 1",
            "u": vec![0.0; 12], "ends": vec![0.0; 12], "loads": [[]],
            "reactions": vec![0.0; 12], "applied": vec![0.0; 6]
        } } });
        let ms = mode_solution(&sol, &out, 0);
        assert_eq!(ms["key"], json!("mode:1"));
        let keys: Vec<&String> = ms["sol"]["results"].as_object().map(|o| o.keys().collect()).unwrap_or_default();
        assert_eq!(keys, vec!["mode:1"]);
        let r = &ms["sol"]["results"]["mode:1"];
        assert_eq!(r["id"], json!("mode:1"));
        assert_eq!(r["kind"], json!("mode"));
        assert_eq!(r["name"], json!("Mode 1"));
        for (i, want) in [
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            8.32305488037526,
            2.023927692107463e-9,
            5.940276923096131e-7,
            -7.724701954481271e-14,
            0.0038216721431287713,
            2.5346384255477108e-12,
        ]
        .iter()
        .enumerate()
        {
            near(r["u"][i].as_f64().unwrap_or(0.0), *want, 1e-6);
        }
        for (i, want) in [
            -0.1039548461541823,
            2.137024022325073e-7,
            -241.7843554636629,
            -0.0000682402653032076,
            630193.5832145085,
            0.00032704235299052525,
            0.1039548461541823,
            -2.137024022325073e-7,
            241.7843554636629,
            0.0000682402653032076,
            95159.48317648051,
            0.0003140648537069967,
        ]
        .iter()
        .enumerate()
        {
            near(r["ends"][i].as_f64().unwrap_or(0.0), *want, 1e-2);
        }
        assert_eq!(r["loads"], json!([[]]));
        assert_eq!(r["reactions"], json!(vec![0.0; 12]));
        assert_eq!(r["second"], Value::Null);
        assert_eq!(r["applied"], json!([0.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
        // no mass
        let mut f0 = frame.clone();
        f0["materials"][0]["rho"] = json!(0);
        let out0 = modal_of_frame(&f0, 1.0, "mitc4", None);
        assert!(!out0.ok);
        assert_eq!(out0.error.clone().unwrap_or(Value::Null), json!({ "code": "no-mass" }));
        assert_eq!(json!(out0.warnings), json!([]));
        assert_eq!(out0.total, [0.0, 0.0, 0.0]);
        assert_eq!(out0.mass, 0.0);
        assert_eq!(out0.dofs, 0);
        // few modes
        let out3 = modal_of_frame(&frame, 10.0, "mitc4", None);
        assert!(out3.ok);
        assert_eq!(out3.rows.len(), 5);
        assert_eq!(json!(out3.warnings), json!([{ "code": "not-converged" }, { "code": "few-modes", "n": 5 }]));
        // plates, springs and diaphragms carried
        let frame2 = json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [
                { "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 0, "y": 0, "z": 3000 },
                { "id": "n3", "x": 1000, "y": 0, "z": 3000 }, { "id": "n4", "x": 1000, "y": 1000, "z": 3000 },
                { "id": "n5", "x": 0, "y": 1000, "z": 3000 }
            ],
            "materials": [{ "id": "m1", "E": 210000, "G": 80769.23076923077, "rho": 7850 }],
            "sections": [{ "id": "s1", "A": 2500, "Iy": 1e6, "Iz": 1e6, "J": 1e6 }],
            "members": [
                { "id": "e1", "i": "n1", "j": "n2", "section": "s1", "material": "m1", "roll": 0 },
                { "id": "e2", "i": "n1", "j": "n3", "section": "s1", "material": "m1" },
                { "id": "e3", "i": "n1", "j": "n4", "section": "s1", "material": "m1" },
                { "id": "e4", "i": "n1", "j": "n5", "section": "s1", "material": "m1" }
            ],
            "supports": [{ "node": "n1", "fix": [true, true, true, true, true, true], "k": [0, 0, 0, 0, 0, 1000] }],
            "plates": [{ "id": "p1", "nodes": ["n2", "n3", "n4", "n5"], "t": 150, "material": "m1" }],
            "diaphragms": [{ "id": "d1", "nodes": ["n2", "n3", "n4", "n5"] }],
            "cases": [], "combos": []
        });
        let c2 = from_frame(&frame2);
        assert_eq!(c2.model["shells"][0]["n"], json!([1, 2, 3, 4]));
        near(c2.model["shells"][0]["nu"].as_f64().unwrap_or(0.0), 0.3, 1e-12);
        assert_eq!(c2.model["shells"][0]["bending"], json!("mitc4"));
        assert_eq!(c2.model["diaphragms"], json!([{ "id": "d1", "nodes": [1, 2, 3, 4] }]));
        assert_eq!(c2.model["springs"], json!([]));
        assert_eq!(c2.model["fix"], json!([{ "node": 0, "dofs": [0, 1, 2, 3, 4, 5] }]));
    }
}
