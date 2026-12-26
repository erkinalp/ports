//! JS-oracle tests for `cc_m3d::lamp_solid` (lamp-solid.js at tag modelcraft-v0.16.0, run under Node v26 with
//! manifold-3d 3.5.4 wasm): `lampRows`, `shadeSolid` (vase body, fitter ring, spokes, sections, twist, pattern,
//! straight pieces and every refusal), `nightSolids` (base, lip, pocket, notch, measured gap and every refusal),
//! `bulbShape` and `bulbGap` (on the shade's inside surface and on synthetic triangles). Expected values are the
//! Node output (`data/lamp_oracle.json`); the kernel's triangulation may differ slightly, so volumes, areas, bounds
//! and closure are compared, plus the triangle count against the reference's.

use std::collections::{HashMap, HashSet};

use cc_io_m3d::gridbin_bool::ManifoldBool;
use cc_m3d::lamp_solid::*;
use serde_json::{Value, json};

const ORACLE: &str = include_str!("data/lamp_oracle.json");

type Tri = [[f64; 3]; 3];

fn oracle() -> Value {
    serde_json::from_str(ORACLE).unwrap()
}

fn p2(v: &Value) -> [f64; 2] {
    let a = v.as_array().unwrap();
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap()]
}

fn p3(v: &Value) -> [f64; 3] {
    let a = v.as_array().unwrap();
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]
}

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

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * (1.0 + a.abs().max(b.abs()))
}

fn code_of(e: &cc_m3d::Error) -> String {
    e.to_string().split(':').next().unwrap_or("").to_string()
}

fn body_from_json(v: &Value) -> LampBody {
    let mut b = LampBody::default();
    if let Some(x) = v.get("body").and_then(Value::as_str) {
        b.body = x.into();
    }
    if let Some(x) = v.get("width").and_then(Value::as_f64) {
        b.width = x;
    }
    if let Some(x) = v.get("height").and_then(Value::as_f64) {
        b.height = x;
    }
    if let Some(x) = v.get("footW") {
        b.foot_w = x.as_f64();
    }
    if let Some(x) = v.get("mouthW") {
        b.mouth_w = x.as_f64();
    }
    if let Some(x) = v.get("wall").and_then(Value::as_f64) {
        b.wall = x;
    }
    if let Some(x) = v.get("rows") {
        b.rows = x.as_f64();
    }
    if let Some(x) = v.get("n") {
        b.n = x.as_f64();
    }
    if let Some(x) = v.get("section").and_then(Value::as_str) {
        b.section = x.into();
    }
    if let Some(x) = v.get("sectionOpt") {
        b.section_opt = x.clone();
    }
    if let Some(x) = v.get("top").and_then(Value::as_str) {
        b.top = x.into();
    }
    if let Some(x) = v.get("topOpt") {
        b.top_opt = x.clone();
    }
    if let Some(x) = v.get("twist").and_then(Value::as_f64) {
        b.twist = x;
    }
    if let Some(x) = v.get("pattern").and_then(Value::as_str) {
        b.pattern = x.into();
    }
    if let Some(x) = v.get("patCount").and_then(Value::as_f64) {
        b.pat_count = x;
    }
    if let Some(x) = v.get("patDepth").and_then(Value::as_f64) {
        b.pat_depth = x;
    }
    if let Some(x) = v.get("footStraight").and_then(Value::as_f64) {
        b.foot_straight = x;
    }
    if let Some(x) = v.get("mouthStraight").and_then(Value::as_f64) {
        b.mouth_straight = x;
    }
    if let Some(x) = v.get("points").and_then(Value::as_array) {
        b.points = x.iter().map(p2).collect();
    }
    b
}

fn shade_from_json(v: &Value) -> ShadeOpts {
    let mut o = ShadeOpts { body: body_from_json(v), ..ShadeOpts::default() };
    if let Some(r) = v.get("ring") {
        if let Some(x) = r.get("at").and_then(Value::as_str) {
            o.ring.at = x.into();
        }
        if let Some(x) = r.get("hole") {
            o.ring.hole = x.as_f64();
        }
        if let Some(x) = r.get("width").and_then(Value::as_f64) {
            o.ring.width = x;
        }
        if let Some(x) = r.get("thick").and_then(Value::as_f64) {
            o.ring.thick = x;
        }
    }
    if let Some(sp) = v.get("spokes") {
        if let Some(x) = sp.get("count").and_then(Value::as_f64) {
            o.spokes.count = x;
        }
        if let Some(x) = sp.get("width").and_then(Value::as_f64) {
            o.spokes.width = x;
        }
    }
    o
}

fn night_from_json(v: &Value) -> NightOpts {
    let mut o = NightOpts { body: body_from_json(v), ..NightOpts::default() };
    if let Some(b) = v.get("base") {
        if let Some(x) = b.get("height").and_then(Value::as_f64) {
            o.base.height = x;
        }
        if let Some(x) = b.get("lip").and_then(Value::as_f64) {
            o.base.lip = x;
        }
        if let Some(x) = b.get("gap").and_then(Value::as_f64) {
            o.base.gap = x;
        }
        if let Some(x) = b.get("pocket").and_then(Value::as_f64) {
            o.base.pocket = x;
        }
        if let Some(x) = b.get("depth").and_then(Value::as_f64) {
            o.base.depth = x;
        }
        if let Some(x) = b.get("notchW").and_then(Value::as_f64) {
            o.base.notch_w = x;
        }
        if let Some(x) = b.get("notchH").and_then(Value::as_f64) {
            o.base.notch_h = x;
        }
    }
    o
}

fn bulb_from_json(v: &Value) -> Bulb {
    let mut b = Bulb::default();
    if let Some(x) = v.get("dia").and_then(Value::as_f64) {
        b.dia = x;
    }
    if let Some(x) = v.get("length").and_then(Value::as_f64) {
        b.length = x;
    }
    if let Some(x) = v.get("z0").and_then(Value::as_f64) {
        b.z0 = x;
    }
    if let Some(x) = v.get("dir").and_then(Value::as_f64) {
        b.dir = x;
    }
    b
}

/// The triangle-soup summary the oracle records: directed-edge closure, signed volume about the origin, area, bounds.
fn tri_summary(tris: &[Tri]) -> Value {
    let key = |p: [f64; 3]| -> (i64, i64, i64) {
        (cc_m3d::js::round(p[0] * 1e6) as i64, cc_m3d::js::round(p[1] * 1e6) as i64, cc_m3d::js::round(p[2] * 1e6) as i64)
    };
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let mut id: HashMap<(i64, i64, i64), usize> = HashMap::new();
    let mut edges: HashSet<(usize, usize)> = HashSet::new();
    let mut closed = !tris.is_empty();
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut area = 0.0;
    let mut volume = 0.0;
    for t in tris {
        let mut v = [0usize; 3];
        for i in 0..3 {
            let k = key(t[i]);
            v[i] = match id.get(&k) {
                Some(&x) => x,
                None => {
                    let x = id.len();
                    id.insert(k, x);
                    x
                }
            };
        }
        for i in 0..3 {
            let (a, b) = (v[i], v[(i + 1) % 3]);
            if a == b || edges.contains(&(a, b)) {
                closed = false;
            }
            edges.insert((a, b));
        }
        for p in t {
            for (k, x) in p.iter().enumerate() {
                if *x < lo[k] {
                    lo[k] = *x;
                }
                if *x > hi[k] {
                    hi[k] = *x;
                }
            }
        }
        let c = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        area += cc_m3d::js::hypot3(c[0], c[1], c[2]) / 2.0;
        let bc = cross(t[1], t[2]);
        volume += (t[0][0] * bc[0] + t[0][1] * bc[1] + t[0][2] * bc[2]) / 6.0;
    }
    if closed && !edges.iter().all(|&(a, b)| edges.contains(&(b, a))) {
        closed = false;
    }
    let bbox = if tris.is_empty() { vec![0.0; 6] } else { vec![lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]] };
    json!({"tris": tris.len(), "closed": closed, "volume": volume, "area": area, "bbox": bbox})
}

fn check_summary(got: &Value, want: &Value, label: &str) {
    assert_eq!(got["closed"], want["closed"], "{label}: closed");
    for k in ["volume", "area"] {
        let g = got[k].as_f64().unwrap();
        let w = want[k].as_f64().unwrap();
        assert!(close(g, w, 1e-6), "{label}: {k} {g} vs {w}");
    }
    let ga = got["bbox"].as_array().unwrap();
    let wa = want["bbox"].as_array().unwrap();
    assert_eq!(ga.len(), wa.len(), "{label}: bbox length");
    for (i, (a, b)) in ga.iter().zip(wa).enumerate() {
        let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
        assert!((a - b).abs() <= 1e-7 + 1e-6 * b.abs(), "{label}: bbox[{i}] {a} vs {b}");
    }
    let gt = got["tris"].as_u64().unwrap();
    let wt = want["tris"].as_u64().unwrap();
    if gt != wt {
        // the kernel's triangulation may split a face the reference kept in one piece
        assert!(gt >= wt / 2 && gt <= wt * 2, "{label}: {gt} triangles against the reference's {wt}");
    }
}

fn check_tris_count(got: usize, want: &Value, label: &str) {
    let wt = want.as_u64().unwrap();
    let gt = got as u64;
    if gt != wt {
        assert!(gt >= wt / 2 && gt <= wt * 2, "{label}: triangles {gt} against the reference's {wt}");
    }
}

fn check_shade_stats(got: &ShadeStats, want: &Value, label: &str, shade_extra: bool) {
    for (name, g) in [
        ("width", got.width),
        ("depth", got.depth),
        ("height", got.height),
        ("volume", got.volume),
        ("thinnest", got.thinnest),
        ("overhang", got.overhang),
    ] {
        let w = want[name].as_f64().unwrap();
        assert!(close(g, w, 1e-6), "{label}: {name} {g} vs {w}");
    }
    assert_eq!(got.held, want["held"].as_bool().unwrap(), "{label}: held");
    assert_eq!(got.mesh, want["mesh"].as_bool().unwrap(), "{label}: mesh");
    assert!(close(got.rows, want["rows"].as_f64().unwrap(), 1e-12), "{label}: rows {} vs {}", got.rows, want["rows"]);
    assert_eq!(got.n, want["n"].as_u64().unwrap() as usize, "{label}: n");
    check_tris_count(got.triangles, &want["triangles"], label);
    if shade_extra {
        assert!(close(got.inner.unwrap(), want["inner"].as_f64().unwrap(), 1e-6), "{label}: inner");
        assert_eq!(got.ring_at.as_deref(), want["ringAt"].as_str(), "{label}: ringAt");
        let rz = got.ring_z.unwrap();
        let wr = want["ringZ"].as_array().unwrap();
        assert!(close(rz[0], wr[0].as_f64().unwrap(), 1e-12) && close(rz[1], wr[1].as_f64().unwrap(), 1e-12), "{label}: ringZ {rz:?}");
        assert!(close(got.spokes.unwrap(), want["spokes"].as_f64().unwrap(), 1e-12), "{label}: spokes");
    } else {
        assert!(
            got.inner.is_none() && got.ring_at.is_none() && got.ring_z.is_none() && got.spokes.is_none(),
            "{label}: the night shade carries none of the shade's extra stats"
        );
    }
}

#[test]
fn lamp_rows_match_oracle() {
    let o = oracle();
    for (h, want) in o["lampRows"].as_object().unwrap() {
        let h: f64 = h.parse().unwrap();
        let got = lamp_rows(h);
        assert!(close(got, want.as_f64().unwrap(), 1e-12), "lampRows({h}) = {got} vs {want}");
    }
    // the JS says Math.max(20, Math.min(80, …)): -30 and 0 stay at 20, 1000 stops at 80
    assert_eq!(lamp_rows(-30.0), 20.0);
    assert_eq!(lamp_rows(1000.0), 80.0);
}

#[test]
fn shade_solid_matches_oracle() {
    let o = oracle();
    for (name, want) in o["shade"].as_object().unwrap() {
        let opts = shade_from_json(&want["opts"]);
        let mut mb = ManifoldBool;
        match (shade_solid(&opts, Some(&mut mb)), want["ok"].as_bool().unwrap()) {
            (Ok(r), true) => {
                check_shade_stats(&r.stats, &want["stats"], name, true);
                check_summary(&tri_summary(&r.tris), &want["summary"], &format!("shade {name} tris"));
                check_summary(&tri_summary(&r.inside), &want["inside"], &format!("shade {name} inside"));
                assert_eq!(r.parts.wall.len() as u64, want["parts"]["wall"].as_u64().unwrap(), "shade {name}: wall tris");
                assert_eq!(r.parts.ring.len() as u64, want["parts"]["ring"].as_u64().unwrap(), "shade {name}: ring tris");
                let ws: Vec<u64> = want["parts"]["spokes"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
                let gs: Vec<u64> = r.parts.spokes.iter().map(|s| s.len() as u64).collect();
                assert_eq!(gs, ws, "shade {name}: spoke tris");
            }
            (Err(e), false) => assert_eq!(code_of(&e), want["code"].as_str().unwrap(), "shade {name}: code ({e})"),
            (Ok(_), false) => panic!("shade {name}: expected refusal {}", want["code"]),
            (Err(e), true) => panic!("shade {name}: unexpected refusal {e}"),
        }
    }
}

#[test]
fn shade_refusals_match_oracle() {
    let o = oracle();
    for (name, want) in o["shadeRefuse"].as_object().unwrap() {
        let opts = shade_from_json(&want["opts"]);
        let r = if name == "no_union" {
            shade_solid(&opts, None).map(|_| ())
        } else {
            let mut mb = ManifoldBool;
            shade_solid(&opts, Some(&mut mb)).map(|_| ())
        };
        match r {
            Ok(()) => panic!("shade {name}: expected refusal {}, got ok", want["code"]),
            Err(e) => assert_eq!(code_of(&e), want["code"].as_str().unwrap(), "shade {name}: {e}"),
        }
    }
}

#[test]
fn night_solids_matches_oracle() {
    let o = oracle();
    for (name, want) in o["night"].as_object().unwrap() {
        let opts = night_from_json(&want["opts"]);
        let mut mb = ManifoldBool;
        match (night_solids(&opts, Some(&mut mb)), want["ok"].as_bool().unwrap()) {
            (Ok(r), true) => {
                check_shade_stats(&r.shade.stats, &want["shade"]["stats"], &format!("night {name} shade"), false);
                check_summary(&tri_summary(&r.shade.tris), &want["shade"]["summary"], &format!("night {name} shade tris"));
                let bs = &r.base.stats;
                let wb = &want["base"]["stats"];
                for (k, g) in [
                    ("width", bs.width),
                    ("depth", bs.depth),
                    ("height", bs.height),
                    ("volume", bs.volume),
                    ("seat", bs.seat),
                    ("pocket", bs.pocket),
                    ("pocketDepth", bs.pocket_depth),
                    ("wall", bs.wall),
                    ("gap", bs.gap),
                    ("notchW", bs.notch_w),
                    ("notchH", bs.notch_h),
                ] {
                    let w = wb[k].as_f64().unwrap();
                    assert!(close(g, w, 1e-6), "night {name} base: {k} {g} vs {w}");
                }
                assert_eq!(bs.mesh, wb["mesh"].as_bool().unwrap(), "night {name}: base mesh");
                check_tris_count(bs.triangles, &wb["triangles"], &format!("night {name} base"));
                check_summary(&tri_summary(&r.base.tris), &want["base"]["summary"], &format!("night {name} base tris"));
            }
            (Err(e), false) => assert_eq!(code_of(&e), want["code"].as_str().unwrap(), "night {name}: code ({e})"),
            (Ok(_), false) => panic!("night {name}: expected refusal {}", want["code"]),
            (Err(e), true) => panic!("night {name}: unexpected refusal {e}"),
        }
    }
}

#[test]
fn night_refusals_match_oracle() {
    let o = oracle();
    for (name, want) in o["nightRefuse"].as_object().unwrap() {
        let opts = night_from_json(&want["opts"]);
        let r = if name == "no_cut" {
            night_solids(&opts, None).map(|_| ())
        } else {
            let mut mb = ManifoldBool;
            night_solids(&opts, Some(&mut mb)).map(|_| ())
        };
        match r {
            Ok(()) => panic!("night {name}: expected refusal {}, got ok", want["code"]),
            Err(e) => assert_eq!(code_of(&e), want["code"].as_str().unwrap(), "night {name}: {e}"),
        }
    }
}

#[test]
fn bulb_shape_matches_oracle() {
    let o = oracle();
    for (name, want) in o["bulbs"].as_object().unwrap() {
        let b = bulb_from_json(&want["bulb"]);
        let got = bulb_shape(&b).unwrap_or_else(|e| panic!("bulb {name}: {e}"));
        let ws = want["shape"].as_array().unwrap();
        assert_eq!(got.len(), ws.len(), "bulb {name}: point count");
        for (i, (g, w)) in got.iter().zip(ws).enumerate() {
            let w = p2(w);
            assert!(close(g[0], w[0], 1e-12) && close(g[1], w[1], 1e-12), "bulb {name}: point {i} {g:?} vs {w:?}");
        }
        // the first point sits on the base's axis, the last at the tip's radius 0
        assert_eq!(got[0][0], 0.0, "bulb {name}: starts on the axis");
        assert_eq!(got.last().unwrap()[0], 0.0, "bulb {name}: ends on the axis");
    }
    for (name, want) in o["bulbRefuse"].as_object().unwrap() {
        let b = bulb_from_json(&want["bulb"]);
        let e = bulb_shape(&b).expect_err("bulb refusal");
        assert_eq!(code_of(&e), want["code"].as_str().unwrap(), "bulb {name}: {e}");
    }
}

#[test]
fn bulb_gap_matches_oracle() {
    let o = oracle();
    // on the shade's inside surface, as the dialog measures it
    for (name, want) in o["gapOnShade"].as_object().unwrap() {
        let shade_name = want["shade"].as_str().unwrap();
        let opts = shade_from_json(&o["shade"][shade_name]["opts"]);
        let mut mb = ManifoldBool;
        let shade = shade_solid(&opts, Some(&mut mb)).unwrap_or_else(|e| panic!("gap {name}: shade {e}"));
        let b = bulb_from_json(&want["bulb"]);
        let got = bulb_gap(&shade.inside, &b).unwrap_or_else(|e| panic!("gap {name}: {e}"));
        let w = want["gap"].as_f64().unwrap();
        assert!(close(got, w, 1e-9) || (got - w).abs() <= 1e-9, "gap {name}: {got} vs {w}");
    }
    // on synthetic triangles (the adaptive subdivision and the signed inside)
    let synth = o["gapSynthTris"].as_object().unwrap();
    for (tn, bulbs) in o["gapSynth"].as_object().unwrap() {
        let tris = tris_of_json(&synth[tn]);
        for (bn, want) in bulbs.as_object().unwrap() {
            let b = bulb_from_json(&want["bulb"]);
            let got = bulb_gap(&tris, &b).unwrap_or_else(|e| panic!("gap {tn}/{bn}: {e}"));
            match want["gap"].as_f64() {
                Some(w) => assert!(close(got, w, 1e-9) || (got - w).abs() <= 1e-9, "gap {tn}/{bn}: {got} vs {w}"),
                None => assert!(got.is_infinite(), "gap {tn}/{bn}: an empty surface has no gap, got {got}"),
            }
        }
    }
}
