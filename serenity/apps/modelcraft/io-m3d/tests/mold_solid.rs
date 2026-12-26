//! JS-oracle tests for `cc_io_m3d::mold_solid` (mold-solid.js at tag modelcraft-v0.16.0, run under Node v26 with
//! manifold-3d 3.5.4 wasm): `MOLD_DEFAULTS`/`SHRINK_MATERIALS`, `pullFrame`, `undercuts` on boxes, the overhang shapes
//! (T, L) and round solids, `sectionArea`, `bestPlane` (a frustum picks the widest ring near its base), `makeMold`
//! (box with every key/pour/vent/layout option, thick walls, split, cylinder, frustum, L and T shapes, direction x,
//! every refusal), `pouringFrame` (box, frame options, cylinder, frustum, refusals) and `keepSolid` (cube, pyramid at
//! two sharp angles, open, empty, and a mold half). Expected values are the Node output (`data/mold_oracle.json`);
//! the kernel's triangulation may differ, so the volumes, areas, bounds and closure are compared, plus the triangle
//! count reported against the reference's.

use cc_io_m3d::mold_solid::*;
use cc_m3d::model::Model;
use serde_json::{Value, json};

const ORACLE: &str = include_str!("data/mold_oracle.json");

fn oracle() -> Value {
    serde_json::from_str(ORACLE).unwrap()
}

fn p3(v: &Value) -> [f64; 3] {
    let a = v.as_array().unwrap();
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]
}

type Tri = [[f64; 3]; 3];

fn tris_of_json(v: &Value) -> Vec<Tri> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let t = t.as_array().unwrap();
            [p3(&t[0]), p3(&t[1]), p3(&t[2])]
        })
        .collect()
}

fn input(o: &Value, name: &str) -> Vec<Tri> {
    tris_of_json(&o["inputs"][name])
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * (1.0 + a.abs().max(b.abs()))
}

fn p3_close(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    (0..3).all(|k| close(a[k], b[k], tol))
}

fn opts_from_json(v: &Value) -> MoldOpts {
    let mut o = MoldOpts::default();
    if let Some(x) = v.get("dir") {
        o.dir = p3(x);
    }
    if let Some(x) = v.get("wall").and_then(Value::as_f64) {
        o.wall = x;
    }
    if let Some(x) = v.get("shrink").and_then(Value::as_f64) {
        o.shrink = x;
    }
    if let Some(x) = v.get("key").and_then(Value::as_str) {
        o.key = x.into();
    }
    if let Some(x) = v.get("keyR").and_then(Value::as_f64) {
        o.key_r = x;
    }
    if let Some(x) = v.get("keyH").and_then(Value::as_f64) {
        o.key_h = x;
    }
    if let Some(x) = v.get("gap").and_then(Value::as_f64) {
        o.gap = x;
    }
    if let Some(x) = v.get("pourD").and_then(Value::as_f64) {
        o.pour_d = x;
    }
    if let Some(x) = v.get("ventD").and_then(Value::as_f64) {
        o.vent_d = x;
    }
    if let Some(x) = v.get("vent") {
        o.vent = match x {
            Value::String(s) => match s.as_str() {
                "top" => Vent::Top,
                "local" => Vent::Local,
                "none" => Vent::None,
                _ => Vent::Top,
            },
            Value::Array(a) => Vent::Points(a.iter().map(p3).collect()),
            _ => o.vent.clone(),
        };
    }
    if let Some(x) = v.get("pour").and_then(Value::as_str) {
        o.pour = x.into();
    }
    if let Some(x) = v.get("layout").and_then(Value::as_str) {
        o.layout = x.into();
    }
    if let Some(x) = v.get("floor").and_then(Value::as_f64) {
        o.floor = x;
    }
    if let Some(x) = v.get("clearance").and_then(Value::as_f64) {
        o.clearance = x;
    }
    if let Some(x) = v.get("segments").and_then(Value::as_f64) {
        o.segments = x as i32;
    }
    if let Some(x) = v.get("s").and_then(Value::as_f64) {
        o.s = Some(x);
    }
    o
}

fn tri_summary(tris: &[Tri]) -> Value {
    let mut edges: std::collections::HashMap<(Vec<i64>, Vec<i64>), usize> = std::collections::HashMap::new();
    let key = |p: [f64; 3]| -> Vec<i64> {
        vec![cc_m3d::js::round(p[0] * 1e6) as i64, cc_m3d::js::round(p[1] * 1e6) as i64, cc_m3d::js::round(p[2] * 1e6) as i64]
    };
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut area = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    let mut cz = 0.0;
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    for t in tris {
        for i in 0..3 {
            let a = key(t[i]);
            let b = key(t[(i + 1) % 3]);
            let (p, q) = if a <= b { (a, b) } else { (b, a) };
            *edges.entry((p, q)).or_insert(0) += 1;
            for k in 0..3 {
                lo[k] = lo[k].min(t[i][k]);
                hi[k] = hi[k].max(t[i][k]);
            }
        }
        let c = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        let a = cc_m3d::js::hypot3(c[0], c[1], c[2]) / 2.0;
        area += a;
        cx += a * (t[0][0] + t[1][0] + t[2][0]) / 3.0;
        cy += a * (t[0][1] + t[1][1] + t[2][1]) / 3.0;
        cz += a * (t[0][2] + t[1][2] + t[2][2]) / 3.0;
    }
    let closed = !tris.is_empty() && edges.values().all(|&n| n == 2);
    let volume = if let Some(first) = tris.first() {
        let o = first[0];
        let mut v = 0.0;
        for t in tris {
            let a = sub(t[0], o);
            let b = sub(t[1], o);
            let c = sub(t[2], o);
            let cr = cross(b, c);
            v += a[0] * cr[0] + a[1] * cr[1] + a[2] * cr[2];
        }
        v / 6.0
    } else {
        0.0
    };
    let centroid = if area > 0.0 { [cx / area, cy / area, cz / area] } else { [0.0, 0.0, 0.0] };
    let bbox = if tris.is_empty() { vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0] } else { vec![lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]] };
    json!({"tris": tris.len(), "closed": closed, "volume": volume, "area": area, "bbox": bbox, "centroid": centroid})
}

/// Compare a triangle-soup summary: closure exact, volumes/areas/centroids close, bounds on the kernel's grid, and
/// the triangle count within the reference's range (the kernel may split faces differently).
fn check_summary(got: &Value, want: &Value, label: &str) {
    assert_eq!(got["closed"], want["closed"], "{label}: closed");
    for k in ["volume", "area"] {
        let g = got[k].as_f64().unwrap();
        let w = want[k].as_f64().unwrap();
        assert!(close(g, w, 1e-6), "{label}: {k} {g} vs {w}");
    }
    for k in ["bbox", "centroid"] {
        let ga = got[k].as_array().unwrap();
        let wa = want[k].as_array().unwrap();
        assert_eq!(ga.len(), wa.len(), "{label}: {k} length");
        for (i, (a, b)) in ga.iter().zip(wa).enumerate() {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            assert!((a - b).abs() <= 1e-7 + 1e-6 * b.abs(), "{label}: {k}[{i}] {a} vs {b}");
        }
    }
    let gt = got["tris"].as_u64().unwrap();
    let wt = want["tris"].as_u64().unwrap();
    if gt != wt {
        // the kernel's triangulation may split a face the reference kept in one piece
        assert!(gt >= wt / 2 && gt <= wt * 2, "{label}: {gt} triangles against the reference's {wt}");
    }
}

fn check_stats(stats: &MoldStats, want: &Value, label: &str) {
    assert_eq!(stats.keys, want["keys"].as_u64().unwrap() as usize, "{label}: keys");
    assert_eq!(stats.keys_wanted, want["keysWanted"].as_u64().unwrap() as usize, "{label}: keysWanted");
    for (name, got) in [
        ("block", stats.block),
        ("cavity", stats.cavity),
        ("lowerVolume", stats.lower_volume),
        ("upperVolume", stats.upper_volume),
        ("holes", stats.holes),
        ("channelsInBlock", stats.channels_in_block),
    ] {
        let w = want[name].as_f64().unwrap();
        assert!(close(got, w, 1e-6), "{label}: {name} {got} vs {w}");
    }
    let plane = want["plane"].as_f64().unwrap();
    assert!(close(stats.plane, plane, 1e-9), "{label}: plane {} vs {plane}", stats.plane);
    assert!(close(stats.shrink, want["shrink"].as_f64().unwrap(), 1e-12), "{label}: shrink");
    let size = p3(&want["size"]);
    assert!(p3_close(stats.size, size, 1e-9), "{label}: size {:?} vs {size:?}", stats.size);
}

#[test]
fn constants_and_pull_frame_match_oracle() {
    let o = oracle();
    let d = &o["constants"]["MOLD_DEFAULTS"];
    let m = MoldOpts::default();
    assert_eq!(m.dir, p3(&d["dir"]));
    assert_eq!(m.wall, d["wall"].as_f64().unwrap());
    assert_eq!(m.shrink, d["shrink"].as_f64().unwrap());
    assert_eq!(m.key, d["key"].as_str().unwrap());
    assert_eq!(m.key_r, d["keyR"].as_f64().unwrap());
    assert_eq!(m.key_h, d["keyH"].as_f64().unwrap());
    assert_eq!(m.gap, d["gap"].as_f64().unwrap());
    assert_eq!(m.pour_d, d["pourD"].as_f64().unwrap());
    assert_eq!(m.vent_d, d["ventD"].as_f64().unwrap());
    assert_eq!(m.vent, Vent::Top);
    assert_eq!(m.pour, d["pour"].as_str().unwrap());
    assert_eq!(m.layout, d["layout"].as_str().unwrap());
    assert_eq!(m.floor, d["floor"].as_f64().unwrap());
    assert_eq!(m.clearance, d["clearance"].as_f64().unwrap());
    assert_eq!(m.segments, d["segments"].as_i64().unwrap() as i32);
    assert_eq!(m.s, None);
    let sm = o["constants"]["SHRINK_MATERIALS"].as_array().unwrap();
    assert_eq!(SHRINK_MATERIALS.len(), sm.len());
    for (got, want) in SHRINK_MATERIALS.iter().zip(sm) {
        assert_eq!(got.id, want["id"].as_str().unwrap());
        assert_eq!(got.percent, want["percent"].as_f64().unwrap());
        assert_eq!(got.source, want["source"].as_str().unwrap());
    }
    for (name, want) in o["pull"].as_object().unwrap() {
        let dir = p3(&want["dir"]);
        let c = p3(&want["c"]);
        let f = pull_frame(dir, c);
        for (k, got) in [("u", f.u), ("v", f.v), ("w", f.w), ("rc", f.c)] {
            let w = p3(&want[k]);
            assert!(p3_close(got, w, 1e-12), "pull {name}: {k} {got:?} vs {w:?}");
        }
    }
}

#[test]
fn geometry_matches_oracle() {
    let o = oracle();
    // undercuts
    let und = o["undercuts"].as_object().unwrap();
    let cases: [(&str, &str, [f64; 3], f64); 12] = [
        ("box_mid", "box50", [0.0, 0.0, 1.0], 0.025),
        ("box_low", "box50", [0.0, 0.0, 1.0], 0.01),
        ("box_off", "box50", [0.0, 0.0, 1.0], 0.0),
        ("box_x", "box50", [1.0, 0.0, 0.0], 0.03),
        ("box_diag", "box50", [1.0, 2.0, 3.0], 0.1),
        ("tshape_mid", "tshape", [0.0, 0.0, 1.0], 0.04),
        ("tshape_down", "tshape", [0.0, 0.0, -1.0], 0.04),
        ("tshape_x", "tshape", [1.0, 0.0, 0.0], 0.05),
        ("lshape_mid", "lshape", [0.0, 0.0, 1.0], 0.05),
        ("sphere_mid", "sphere", [0.0, 0.0, 1.0], 0.0),
        ("frustum_mid", "frustum", [0.0, 0.0, 1.0], 0.05),
        ("empty", "single", [0.0, 0.0, 1.0], 0.0),
    ];
    for (name, solid, dir, s) in cases {
        let tris = if name == "empty" { Vec::new() } else { input(&o, solid) };
        let r = undercuts(&tris, dir, s);
        let want = &und[name];
        for (k, got) in [("area", r.area), ("upper", r.upper), ("lower", r.lower)] {
            let w = want[k].as_f64().unwrap();
            assert!(close(got, w, 1e-9), "undercuts {name}: {k} {got} vs {w}");
        }
        assert_eq!(r.pieces.len() as u64, want["n"].as_u64().unwrap(), "undercuts {name}: piece count");
        assert_eq!(r.pieces.iter().filter(|p| p.red).count() as u64, want["red"].as_u64().unwrap(), "undercuts {name}: red");
        if let Some(ps) = want["pieces"].as_array() {
            assert_eq!(r.pieces.len(), ps.len(), "undercuts {name}: pieces length");
            for (i, (get, wp)) in r.pieces.iter().zip(ps).enumerate() {
                assert_eq!(get.red, wp["red"].as_bool().unwrap(), "undercuts {name}: piece {i} red");
                assert_eq!(get.side as i64, wp["side"].as_i64().unwrap(), "undercuts {name}: piece {i} side");
                let wt = wp["tri"].as_array().unwrap();
                for (v, wv) in wt.iter().enumerate() {
                    let wp3 = p3(wv);
                    assert!(p3_close(get.tri[v], wp3, 1e-9), "undercuts {name}: piece {i} corner {v} {:?} vs {wp3:?}", get.tri[v]);
                }
            }
        }
    }
    // sectionArea
    let sec = o["section"].as_object().unwrap();
    let scases: [(&str, &str, [f64; 3], f64); 15] = [
        ("box_mid", "box50", [0.0, 0.0, 1.0], 0.025),
        ("box_quarter", "box50", [0.0, 0.0, 1.0], 0.0125),
        ("box_x", "box50", [1.0, 0.0, 0.0], 0.03),
        ("box_diag", "box50", [1.0, 2.0, 3.0], 0.1),
        ("box_edge", "box50", [0.0, 0.0, 1.0], 0.0),
        ("box_out", "box50", [0.0, 0.0, 1.0], 0.1),
        ("cyl_mid", "cyl", [0.0, 0.0, 1.0], 0.05),
        ("cyl_x", "cyl", [1.0, 0.0, 0.0], 0.0),
        ("frustum_mid", "frustum", [0.0, 0.0, 1.0], 0.05),
        ("frustum_low", "frustum", [0.0, 0.0, 1.0], 0.01),
        ("sphere_mid", "sphere", [0.0, 0.0, 1.0], 0.0),
        ("sphere_x", "sphere", [1.0, 0.0, 0.0], 0.02),
        ("tshape_mid", "tshape", [0.0, 0.0, 1.0], 0.04),
        ("lshape_mid", "lshape", [0.0, 0.0, 1.0], 0.05),
        ("lshape_x", "lshape", [1.0, 0.0, 0.0], 0.02),
    ];
    for (name, solid, dir, s) in scases {
        let got = section_area(&input(&o, solid), dir, s);
        let want = sec[name].as_f64().unwrap();
        assert!(close(got, want, 1e-9), "section {name}: {got} vs {want}");
    }
    // bestPlane
    let best = o["best"].as_object().unwrap();
    let bcases: [(&str, &str, [f64; 3], PlaneOpts); 12] = [
        ("box_z", "box50", [0.0, 0.0, 1.0], PlaneOpts::default()),
        ("box_x", "box50", [1.0, 0.0, 0.0], PlaneOpts::default()),
        ("box_coarse", "box50", [0.0, 0.0, 1.0], PlaneOpts { samples: 7, vertex_cap: 300 }),
        ("cyl_z", "cyl", [0.0, 0.0, 1.0], PlaneOpts::default()),
        ("cyl_z_coarse", "cyl", [0.0, 0.0, 1.0], PlaneOpts { samples: 9, vertex_cap: 300 }),
        ("frustum_z", "frustum", [0.0, 0.0, 1.0], PlaneOpts::default()),
        ("frustum_z_vcap", "frustum", [0.0, 0.0, 1.0], PlaneOpts { samples: 41, vertex_cap: 2 }),
        ("sphere_z", "sphere", [0.0, 0.0, 1.0], PlaneOpts::default()),
        ("tshape_z", "tshape", [0.0, 0.0, 1.0], PlaneOpts::default()),
        ("lshape_z", "lshape", [0.0, 0.0, 1.0], PlaneOpts::default()),
        ("lshape_x", "lshape", [1.0, 0.0, 0.0], PlaneOpts::default()),
        ("empty", "single", [0.0, 0.0, 1.0], PlaneOpts::default()),
    ];
    for (name, solid, dir, po) in bcases {
        let tris = if name == "empty" { Vec::new() } else { input(&o, solid) };
        let got = best_plane(&tris, dir, po);
        match best[name].as_f64() {
            Some(want) => assert!(close(got, want, 1e-9), "bestPlane {name}: {got} vs {want}"),
            None => assert!(got.is_nan() || got.is_infinite(), "bestPlane {name}: expected an infinite plane, got {got}"),
        }
    }
}

#[test]
fn make_mold_matches_oracle() {
    let o = oracle();
    for (name, case) in o["makeMold"].as_object().unwrap() {
        let tris = match case["input"].as_str() {
            Some(s) => input(&o, s),
            None => Vec::new(),
        };
        let opts = opts_from_json(&case["opts"]);
        let want = &case["out"];
        let got = make_mold(&tris, &opts);
        match got {
            MoldResult::Err { code } => {
                assert_eq!(want["ok"].as_bool(), Some(false), "makeMold {name}: expected ok, got refusal {code}");
                assert_eq!(want["code"].as_str(), Some(code), "makeMold {name}: code");
            }
            MoldResult::Ok { lower, upper, lower_frame, upper_frame, stats, notes, frame } => {
                assert_eq!(want["ok"].as_bool(), Some(true), "makeMold {name}: unexpected ok (oracle {})", want["code"]);
                check_stats(&stats, &want["stats"], name);
                let wn: Vec<&str> = want["notes"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
                assert_eq!(notes, wn, "makeMold {name}: notes");
                for (k, tris) in [("lower", &lower), ("upper", &upper), ("lowerFrame", &lower_frame), ("upperFrame", &upper_frame)] {
                    let got = tri_summary(tris);
                    check_summary(&got, &want[k], &format!("makeMold {name}: {k}"));
                }
                for (k, got) in [("u", frame.u), ("v", frame.v), ("w", frame.w), ("c", frame.c)] {
                    let w = p3(&want["frame"][k]);
                    assert!(p3_close(got, w, 1e-9), "makeMold {name}: frame {k} {got:?} vs {w:?}");
                }
                // every corner is on the 1 µm grid, as the JS puts it
                for t in lower.iter().chain(upper.iter()) {
                    for p in t {
                        for &x in p {
                            assert!((x * 1e6 - (x * 1e6).round()).abs() < 1e-6, "makeMold {name}: corner {x} off the 1 µm grid");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn pouring_frame_matches_oracle() {
    let o = oracle();
    for (name, case) in o["pouring"].as_object().unwrap() {
        let tris = match case["input"].as_str() {
            Some(s) => input(&o, s),
            None => Vec::new(),
        };
        let opts = opts_from_json(&case["opts"]);
        let want = &case["out"];
        match pouring_frame(&tris, &opts) {
            PouringResult::Err { code } => {
                assert_eq!(want["ok"].as_bool(), Some(false), "pouring {name}: expected ok, got refusal {code}");
                assert_eq!(want["code"].as_str(), Some(code), "pouring {name}: code");
            }
            PouringResult::Ok { tris, stats } => {
                assert_eq!(want["ok"].as_bool(), Some(true), "pouring {name}: unexpected ok");
                for (k, got) in [("inner", stats.inner), ("outer", stats.outer)] {
                    let w = p3(&want["stats"][k]);
                    assert!(p3_close(got, w, 1e-9), "pouring {name}: {k} {got:?} vs {w:?}");
                }
                for (k, got) in [
                    ("volume", stats.volume),
                    ("solid", stats.solid),
                    ("innerVolume", stats.inner_volume),
                    ("frameVolume", stats.frame_volume),
                ] {
                    let w = want["stats"][k].as_f64().unwrap();
                    assert!(close(got, w, 1e-6), "pouring {name}: {k} {got} vs {w}");
                }
                check_summary(&tri_summary(&tris), &want["tris"], &format!("pouring {name}"));
            }
        }
    }
}

fn pyramid_tris() -> Vec<Tri> {
    let b = 0.1;
    let h = 0.05;
    let c = [[0.0, 0.0, 0.0], [b, 0.0, 0.0], [b, b, 0.0], [0.0, b, 0.0]];
    let apex = [b / 2.0, b / 2.0, h];
    let mut tris = vec![[c[0], c[2], c[1]], [c[0], c[3], c[2]]];
    for i in 0..4 {
        tris.push([c[i], c[(i + 1) % 4], apex]);
    }
    tris
}

#[test]
fn keep_solid_matches_oracle() {
    let o = oracle();
    for (name, case) in o["keep"].as_object().unwrap() {
        let tris: Vec<Tri> = match case["kind"].as_str() {
            Some("tri") => input(&o, case["input"].as_str().unwrap()),
            Some("pyramid") => pyramid_tris(),
            Some("empty") => Vec::new(),
            Some("mold_lower") => {
                let opts = opts_from_json(&case["moldOpts"]);
                match make_mold(&input(&o, case["input"].as_str().unwrap()), &opts) {
                    MoldResult::Ok { lower, .. } => lower,
                    other => panic!("keep {name}: make_mold refused: {other:?}"),
                }
            }
            other => panic!("keep {name}: unknown kind {other:?}"),
        };
        let sharp = case["sharpDeg"].as_f64().unwrap();
        let mut m = Model::new();
        let got_id = keep_solid(&mut m, &tris, "Test", sharp);
        let want = &case["out"];
        let kept = want["kept"].as_bool().unwrap();
        assert_eq!(got_id.is_some(), kept, "keep {name}: kept");
        if let Some(id) = got_id {
            let def = m.def(&id).expect("the kept definition exists");
            let info = cc_m3d::solids::solid_info(def);
            assert_eq!(info.closed, want["closed"].as_bool().unwrap(), "keep {name}: closed");
            let want_vol = want["volume"].as_f64().unwrap();
            let got_vol = info.volume.unwrap_or(f64::NAN);
            assert!(close(got_vol, want_vol, 1e-6), "keep {name}: volume {got_vol} vs {want_vol}");
            let soft = def.edges.iter().filter(|(_, e)| e.soft).count() as u64;
            // the face/edge/vertex/soft counts follow the kernel's triangulation; the mold half may differ
            if case["kind"] == "mold_lower" {
                assert!(def.faces.len() as u64 >= 1 && soft >= 1, "keep {name}: a face group with softened edges");
            } else {
                assert_eq!(def.faces.len() as u64, want["faces"].as_u64().unwrap(), "keep {name}: faces");
                assert_eq!(def.edges.len() as u64, want["edges"].as_u64().unwrap(), "keep {name}: edges");
                assert_eq!(def.verts.len() as u64, want["verts"].as_u64().unwrap(), "keep {name}: verts");
                assert_eq!(soft, want["soft"].as_u64().unwrap(), "keep {name}: soft edges");
            }
        }
    }
}
