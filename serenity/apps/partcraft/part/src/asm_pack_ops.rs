//! asm-pack-ops.js — 0.14 MW.442: the packing run for a compute worker (`computeWorker(['asm-pack-ops.js'])`).
//! DOM-free: the `packVolume` worker op builds the pieces and options from the posted message, runs
//! `asm_pack::pack_volume_with` with a progress hook that posts `{ done, total, cell, placed }` messages (so a Cancel
//! keeps the arrangement so far) and answers `{ placed, notFitted, cell }`.

use crate::asm_pack::{Mesh, PackHooks, PackOpts, PackPiece, Packer, pack_volume_with};
use crate::js;
use crate::jv;
use serde_json::Value;

fn or_zero(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() { 0.0 } else { x }
}

/// The options a worker message carries, as `new Packer(opts)` reads them: box (default 200, 200, 200), gap,
/// wallGap (`undefined` → gap), turn, tighten (`!== false`), timeMs (`> 0`).
pub fn pack_opts(raw: Option<&Value>) -> PackOpts {
    let o = raw.filter(|v| v.is_object());
    let get = |k: &str| o.and_then(|x| x.get(k));
    let box3 = match get("box").filter(|b| jv::truthy(Some(b))) {
        Some(Value::Array(a)) => {
            let mut b = [0.0f64; 3];
            for (i, x) in b.iter_mut().enumerate() {
                *x = cc_cad::js::to_number_opt(a.get(i));
            }
            b
        }
        _ => [200.0, 200.0, 200.0],
    };
    let gap = js::max(0.0, or_zero(cc_cad::js::to_number_opt(get("gap"))));
    let wall_gap = match get("wallGap") {
        None => None,
        Some(w) => Some(js::max(0.0, or_zero(cc_cad::js::to_number_opt(Some(w))))),
    };
    let turn = get("turn").and_then(Value::as_str).unwrap_or("none").to_string();
    let tighten = !matches!(get("tighten"), Some(Value::Bool(false)));
    let t = cc_cad::js::to_number_opt(get("timeMs"));
    let time_ms = if t > 0.0 { t } else { 0.0 };
    PackOpts { box3, gap, wall_gap, turn, tighten, time_ms }
}

fn mesh_of(p: &Value) -> Mesh {
    Mesh {
        positions: jv::arr(p.get("positions")).iter().filter_map(|v| jv::as_num(Some(v))).collect(),
        indices: jv::arr(p.get("indices")).iter().map(|v| jv::as_num(Some(v)).unwrap_or(0.0) as u32).collect(),
    }
}

/// `OPS.packVolume({ pieces, opts }, ctx)` → `{ placed, notFitted, cell }`; `progress` receives each
/// `{ done, total, cell, placed: [{ id, copy, rot, pos }] }` message.
pub fn op_pack_volume(args: &Value, progress: Option<&mut dyn FnMut(&Value)>) -> Value {
    let opts = pack_opts(args.get("opts"));
    let pieces: Vec<PackPiece> = jv::arr(args.get("pieces"))
        .iter()
        .map(|p| PackPiece { id: js::string_of(p.get("id")), copy: jv::as_num(p.get("copy")).unwrap_or(f64::NAN), mesh: mesh_of(p) })
        .collect();
    let mut progress = progress;
    let mut on_progress = |done: usize, total: usize, _n: usize, pk: &Packer| {
        if let Some(cb) = progress.as_mut() {
            let placed: Vec<Value> = pk
                .placed
                .iter()
                .map(|q| {
                    jv::obj(vec![
                        ("id", q.id.as_str().into()),
                        ("copy", jv::num(q.copy)),
                        ("rot", jv::unum(q.rot)),
                        ("pos", jv::nums(&q.lo)),
                    ])
                })
                .collect();
            let msg = jv::obj(vec![
                ("done", jv::unum(done)),
                ("total", jv::unum(total)),
                ("cell", jv::num(pk.cell)),
                ("placed", Value::Array(placed)),
            ]);
            let cb: &mut dyn FnMut(&Value) = *cb;
            cb(&msg);
        }
    };
    let mut hooks = PackHooks { on_progress: Some(&mut on_progress), ..Default::default() };
    let r = pack_volume_with(&pieces, &opts, &mut hooks);
    let placed: Vec<Value> = jv::arr(r.get("placed"))
        .iter()
        .map(|q| {
            jv::obj(vec![
                ("id", q.get("id").cloned().unwrap_or(Value::Null)),
                ("copy", q.get("copy").cloned().unwrap_or(Value::Null)),
                ("rot", q.get("rot").cloned().unwrap_or(Value::Null)),
                ("pos", q.get("pos").cloned().unwrap_or(Value::Null)),
            ])
        })
        .collect();
    jv::obj(vec![
        ("placed", Value::Array(placed)),
        ("notFitted", r.get("notFitted").cloned().unwrap_or(Value::Array(Vec::new()))),
        ("cell", r.get("cell").cloned().unwrap_or(Value::Null)),
    ])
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

    fn cube(w: f64, d: f64, h: f64) -> (Vec<f64>, Vec<f64>) {
        (
            vec![0.0, 0.0, 0.0, w, 0.0, 0.0, w, d, 0.0, 0.0, d, 0.0, 0.0, 0.0, h, w, 0.0, h, w, d, h, 0.0, d, h],
            vec![
                0.0, 2.0, 1.0, 0.0, 3.0, 2.0, 4.0, 5.0, 6.0, 4.0, 6.0, 7.0, 0.0, 1.0, 5.0, 0.0, 5.0, 4.0, 1.0, 2.0, 6.0, 1.0, 6.0, 5.0,
                2.0, 3.0, 7.0, 2.0, 7.0, 6.0, 3.0, 0.0, 4.0, 3.0, 4.0, 7.0,
            ],
        )
    }

    fn lprism(h: f64) -> (Vec<f64>, Vec<f64>) {
        let lp = [[0.0, 0.0], [4.0, 0.0], [4.0, 1.0], [1.0, 1.0], [1.0, 4.0], [0.0, 4.0]];
        let mut pos = Vec::new();
        for z in [h, 0.0] {
            for [x, y] in lp {
                pos.extend_from_slice(&[x, y, z]);
            }
        }
        let top = [[0.0, 1.0, 2.0], [0.0, 2.0, 3.0], [0.0, 3.0, 4.0], [0.0, 4.0, 5.0]];
        let mut idx = Vec::new();
        for t in top {
            idx.extend_from_slice(&t);
        }
        for t in top {
            idx.extend_from_slice(&[t[0] + 6.0, t[2] + 6.0, t[1] + 6.0]);
        }
        for n in 0..6 {
            let i = n as f64;
            let j = (i + 1.0) % 6.0;
            idx.extend_from_slice(&[6.0 + i, 6.0 + j, j, 6.0 + i, j, i]);
        }
        (pos, idx)
    }

    fn tetra() -> (Vec<f64>, Vec<f64>) {
        (vec![0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 2.0], vec![0.0, 2.0, 1.0, 0.0, 1.0, 3.0, 0.0, 3.0, 2.0, 1.0, 2.0, 3.0])
    }

    fn piece(id: &str, copy: f64, (pos, idx): (Vec<f64>, Vec<f64>)) -> Value {
        jv::obj(vec![("id", id.into()), ("copy", jv::num(copy)), ("positions", jv::nums(&pos)), ("indices", jv::nums(&idx))])
    }

    #[test]
    fn pack_op_matches_the_js_under_node() {
        // the hashes of `node tests/asm_pack_ops_oracle.mjs <js-apps>/partcraft/app/asm-pack-ops.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let run = |pieces: Value, opts: Value| -> Value {
            let args = jv::obj(vec![("pieces", pieces), ("opts", opts)]);
            let mut msgs: Vec<Value> = Vec::new();
            let mut cb = |m: &Value| msgs.push(m.clone());
            let r = op_pack_volume(&args, Some(&mut cb));
            Value::Array(vec![r, Value::Array(msgs)])
        };

        let pair = vec![piece("p1", 1.0, cube(10.0, 10.0, 10.0)), piece("p2", 1.0, cube(20.0, 10.0, 10.0))];
        check("pair", &run(json!(pair), json!({"box": [60, 60, 60], "gap": 2, "turn": "up"})), "4199c51402524452");

        let shaped = vec![
            piece("p1", 1.0, cube(10.0, 10.0, 10.0)),
            piece("p1", 2.0, cube(10.0, 10.0, 10.0)),
            piece("p2", 1.0, lprism(2.0)),
            piece("p2", 2.0, lprism(2.0)),
            piece("p3", 1.0, tetra()),
        ];
        check("shaped", &run(json!(shaped), json!({"box": [30, 30, 30], "gap": 2, "turn": "up"})), "937963847a6461c6");

        let toobig = vec![piece("p1", 1.0, cube(30.0, 30.0, 30.0)), piece("p2", 1.0, cube(10.0, 10.0, 10.0))];
        check("toobig", &run(json!(toobig), json!({"box": [20, 20, 20], "gap": 1, "turn": "none"})), "eeaef5e79940a394");

        let full: Vec<Value> = (0..30).map(|i| piece("p1", f64::from(i + 1), cube(10.0, 10.0, 10.0))).collect();
        check("full", &run(Value::Array(full), json!({"box": [30, 30, 30], "gap": 2, "turn": "none"})), "02e01d86eaf227b9");

        check("empty", &run(json!([]), json!({"box": [60, 60, 60], "gap": 2, "turn": "up"})), "644390144296cfb7");
        check("defaultOpts", &run(json!(pair), json!({})), "e7f99bc9f8845472");

        let wall = vec![
            piece("p1", 1.0, cube(10.0, 10.0, 10.0)),
            piece("p1", 2.0, cube(10.0, 10.0, 10.0)),
            piece("p2", 1.0, cube(20.0, 10.0, 10.0)),
            piece("p2", 2.0, lprism(2.0)),
        ];
        check(
            "wallTighten",
            &run(json!(wall), json!({"box": [50, 50, 50], "gap": 3, "wallGap": 1, "turn": "all", "tighten": false, "timeMs": 0})),
            "5ae59cb0add9e53c",
        );

        let copies = vec![
            piece("p1", 2.0, cube(10.0, 10.0, 10.0)),
            piece("p1", 1.0, cube(10.0, 10.0, 10.0)),
            piece("p2", 3.0, cube(20.0, 10.0, 10.0)),
            piece("p2", 1.0, cube(20.0, 10.0, 10.0)),
            piece("p2", 2.0, cube(20.0, 10.0, 10.0)),
            piece("p3", 1.0, cube(5.0, 5.0, 5.0)),
        ];
        check("copySort", &run(json!(copies), json!({"box": [60, 60, 60], "gap": 2, "turn": "all"})), "16e2186a0c4a3ffa");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
