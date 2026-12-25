//! JS-oracle tests for `cc_m3d::scatter_copies` (scatter-copies.js at tag modelcraft-v0.16.0, run under Node v26):
//! `frameOf`, `areaOfFaces` / `areaOfShape` (rect and circle, degenerate and empty faces, cancelling normals, every
//! `bad-shape` / `no-area`), `patternAt`, `countFor`, `scatterRandom` (count and perArea, seeded mulberry, minDist
//! grid and unplaced, thick masks kept by the pattern, every refusal), `scatterSunflower`, `scatterSpiral` (drop
//! and rise, halving the step, bad spiral, too-many), `tufts`, `vary` (size / turn / tilt / ramp / upright /
//! pattern, bad sizes and patches) and `pickWeighted` (weights, bad weights, too-many). Expected values are the Node
//! output (`data/scatter_copies_oracle.json`).

use std::collections::HashMap;
use std::sync::OnceLock;

use cc_m3d::scatter_copies::*;
use serde_json::Value;

const ORACLE: &str = include_str!("data/scatter_copies_oracle.json");

fn oracle() -> &'static Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(ORACLE).expect("oracle json"))
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * (1.0 + a.abs().max(b.abs()))
}

fn p3(v: &Value) -> Vec3 {
    let a = v.as_array().expect("vec3");
    [a[0].as_f64().expect("x"), a[1].as_f64().expect("y"), a[2].as_f64().expect("z")]
}

fn check_num(name: &str, what: &str, got: f64, want: &Value) {
    let w = want.as_f64().unwrap_or_else(|| panic!("{name}: {what}: oracle value {want}"));
    assert!(close(got, w, 1e-9), "{name}: {what}: {got} vs {w}");
}

fn check_vec3(name: &str, what: &str, got: Vec3, want: &Value) {
    let a = want.as_array().expect("vec3");
    assert_eq!(a.len(), 3, "{name}: {what}");
    for i in 0..3 {
        check_num(name, &format!("{what}[{i}]"), got[i], &a[i]);
    }
}

fn check_point(name: &str, got: &Point, want: &Value) {
    check_vec3(name, "p", got.p, &want["p"]);
    check_vec3(name, "n", got.n, &want["n"]);
    match want.get("k") {
        Some(k) => {
            let k = k.as_f64().expect("k") as u32;
            assert_eq!(got.k, Some(k), "{name}: k");
        }
        None => assert!(got.k.is_none(), "{name}: unexpected k {:?}", got.k),
    }
}

fn parse_points(v: &Value) -> Vec<Point> {
    v.as_array()
        .expect("points")
        .iter()
        .map(|q| Point { p: p3(&q["p"]), n: p3(&q["n"]), k: q.get("k").map(|k| k.as_f64().expect("k") as u32) })
        .collect()
}

fn check_points(name: &str, got: &[Point], want: &Value) {
    let pts = want.as_array().expect("points");
    assert_eq!(got.len(), pts.len(), "{name}: point count");
    for (i, (g, w)) in got.iter().zip(pts).enumerate() {
        check_point(&format!("{name}[{i}]"), g, w);
    }
}

fn check_scattered(name: &str, got: &Scattered, want: &Value) {
    check_points(name, &got.points, &want["points"]);
    let unplaced = want["unplaced"].as_f64().expect("unplaced");
    assert!(close(got.unplaced as f64, unplaced, 0.0), "{name}: unplaced {} vs {unplaced}", got.unplaced);
}

fn check_error(name: &str, got: &ScatterError, want: &Value) {
    let code = want["code"].as_str().expect("code");
    assert_eq!(got.code, code, "{name}: code");
    match want.get("count") {
        Some(c) => {
            let w = c.as_f64().expect("count");
            let g = got.count.unwrap_or_else(|| panic!("{name}: expected count {w}, got none"));
            assert!(close(g, w, 1e-12), "{name}: count {g} vs {w}");
        }
        None => assert!(got.count.is_none(), "{name}: unexpected count {:?}", got.count),
    }
    match want.get("max") {
        Some(m) => {
            let w = m.as_f64().expect("max");
            assert_eq!(got.max, Some(w), "{name}: max");
        }
        None => assert!(got.max.is_none(), "{name}: unexpected max {:?}", got.max),
    }
}

fn check_area(name: &str, got: &Area, want: &Value) {
    check_num(name, "total", got.total, &want["total"]);
    check_vec3(name, "centre", got.centre, &want["centre"]);
    check_vec3(name, "normal", got.normal, &want["normal"]);
    let frame = want["frame"].as_array().expect("frame");
    check_vec3(name, "frame.u", got.frame.0, &frame[0]);
    check_vec3(name, "frame.v", got.frame.1, &frame[1]);
    let tris = want["tris"].as_array().expect("tris");
    assert_eq!(got.tris.len(), tris.len(), "{name}: tris count");
    for (i, (g, w)) in got.tris.iter().zip(tris).enumerate() {
        let wt = w.as_array().expect("tri");
        for j in 0..3 {
            check_vec3(name, &format!("tris[{i}][{j}]"), g[j], &wt[j]);
        }
    }
    let normals = want["normals"].as_array().expect("normals");
    assert_eq!(got.normals.len(), normals.len(), "{name}: normals count");
    for (i, (g, w)) in got.normals.iter().zip(normals).enumerate() {
        check_vec3(name, &format!("normals[{i}]"), *g, w);
    }
    let areas = want["areas"].as_array().expect("areas");
    assert_eq!(got.areas.len(), areas.len(), "{name}: areas count");
    for (i, (g, w)) in got.areas.iter().zip(areas).enumerate() {
        check_num(name, &format!("areas[{i}]"), *g, w);
    }
}

fn area_from_spec(spec: &Value) -> Result<Area, ScatterError> {
    match spec["kind"].as_str().expect("kind") {
        "faces" => {
            let tris: Vec<[Vec3; 3]> = spec["tris"]
                .as_array()
                .expect("tris")
                .iter()
                .map(|t| {
                    let a = t.as_array().expect("tri");
                    [p3(&a[0]), p3(&a[1]), p3(&a[2])]
                })
                .collect();
            area_of_faces(&tris)
        }
        "circle" => {
            let mut shape = Shape::circle(spec["r"].as_f64().expect("r"));
            if let Some(o) = spec.get("origin") {
                shape = shape.with_origin(p3(o));
            }
            area_of_shape(&shape)
        }
        "rect" => {
            let mut shape = Shape::rect(spec["w"].as_f64().expect("w"), spec["h"].as_f64().expect("h"));
            if let Some(o) = spec.get("origin") {
                shape = shape.with_origin(p3(o));
            }
            area_of_shape(&shape)
        }
        other => panic!("unknown area kind {other}"),
    }
}

fn random_opts(v: &Value) -> RandomOpts {
    let mut o = RandomOpts::default();
    if let Some(x) = v.get("count") {
        o.count = Some(x.as_f64().expect("count"));
    }
    if let Some(x) = v.get("perArea") {
        o.per_area = Some(x.as_f64().expect("perArea"));
    }
    if let Some(x) = v.get("minDist") {
        o.min_dist = Some(x.as_f64().expect("minDist"));
    }
    if let Some(x) = v.get("seed") {
        o.seed = Some(x.as_f64().expect("seed"));
    }
    if let Some(x) = v.get("thick") {
        o.thick = Some(Thick { size: x["size"].as_f64().expect("thick.size"), strength: x["strength"].as_f64().expect("thick.strength") });
    }
    o
}

fn sunflower_opts(v: &Value) -> SunflowerOpts {
    let mut o = SunflowerOpts::default();
    if let Some(x) = v.get("count") {
        o.count = Some(x.as_f64().expect("count"));
    }
    if let Some(x) = v.get("spacing") {
        o.spacing = Some(x.as_f64().expect("spacing"));
    }
    o
}

fn spiral_opts(v: &Value) -> SpiralOpts {
    let mut o = SpiralOpts::default();
    if let Some(x) = v.get("turns") {
        o.turns = Some(x.as_f64().expect("turns"));
    }
    if let Some(x) = v.get("r0") {
        o.r0 = Some(x.as_f64().expect("r0"));
    }
    if let Some(x) = v.get("r1") {
        o.r1 = Some(x.as_f64().expect("r1"));
    }
    if let Some(x) = v.get("step") {
        o.step = Some(x.as_f64().expect("step"));
    }
    if let Some(x) = v.get("rise") {
        o.rise = Some(x.as_f64().expect("rise"));
    }
    o
}

fn tufts_opts(v: &Value) -> TuftsOpts {
    let mut o = TuftsOpts::default();
    if let Some(x) = v.get("tuft") {
        o.tuft = Some(x.as_f64().expect("tuft"));
    }
    if let Some(x) = v.get("radius") {
        o.radius = Some(x.as_f64().expect("radius"));
    }
    if let Some(x) = v.get("seed") {
        o.seed = Some(x.as_f64().expect("seed"));
    }
    o
}

fn vary_opts(v: &Value) -> VaryOpts {
    let mut o = VaryOpts::default();
    if let Some(x) = v.get("sizeMin") {
        o.size_min = Some(x.as_f64().expect("sizeMin"));
    }
    if let Some(x) = v.get("sizeMax") {
        o.size_max = Some(x.as_f64().expect("sizeMax"));
    }
    if let Some(x) = v.get("turnMax") {
        o.turn_max = Some(x.as_f64().expect("turnMax"));
    }
    if let Some(x) = v.get("tiltMax") {
        o.tilt_max = Some(x.as_f64().expect("tiltMax"));
    }
    if let Some(x) = v.get("ramp") {
        o.ramp = Some(x.as_f64().expect("ramp"));
    }
    if let Some(x) = v.get("upright") {
        o.upright = x.as_bool().expect("upright");
    }
    if let Some(x) = v.get("seed") {
        o.seed = Some(x.as_f64().expect("seed"));
    }
    if let Some(x) = v.get("pattern") {
        o.pattern =
            Some(Pattern { size: x["size"].as_f64().expect("pattern.size"), strength: x["strength"].as_f64().expect("pattern.strength") });
    }
    o
}

fn areas_map(o: &Value) -> HashMap<String, Area> {
    let mut out = HashMap::new();
    let entries = o["areas"].as_object().expect("areas");
    assert!(entries.len() >= 20);
    for (name, entry) in entries {
        match area_from_spec(&entry["spec"]) {
            Ok(a) => {
                assert!(entry.get("error").is_none(), "{name}: expected an area, the oracle has an error");
                check_area(name, &a, &entry["result"]);
                out.insert(name.clone(), a);
            }
            Err(e) => {
                assert!(entry.get("result").is_none(), "{name}: expected an error, the oracle has an area");
                check_error(name, &e, &entry["error"]);
            }
        }
    }
    out
}

#[test]
fn constants_and_frame_of_match_oracle() {
    let o = oracle();
    let c = &o["constants"];
    assert_eq!(MAX_POINTS, c["MAX_POINTS"].as_f64().expect("MAX_POINTS") as usize);
    assert!(close(GOLDEN_ANGLE, c["GOLDEN_ANGLE"].as_f64().expect("GOLDEN_ANGLE"), 1e-15));
    let cases = o["frameOf"].as_array().expect("frameOf");
    assert!(cases.len() >= 12);
    for c in cases {
        let n = p3(&c["n"]);
        let (u, v) = frame_of(n);
        let uv = c["uv"].as_array().expect("uv");
        check_vec3("frameOf", "u", u, &uv[0]);
        check_vec3("frameOf", "v", v, &uv[1]);
    }
}

#[test]
fn areas_match_oracle() {
    let o = oracle();
    let areas = areas_map(o);
    assert!(areas.len() >= 13, "{} valid areas", areas.len());
    let errors = o["areas"].as_object().expect("areas").values().filter(|e| e.get("error").is_some()).count();
    assert!(errors >= 5, "{errors} refused shapes");
}

#[test]
fn pattern_at_matches_oracle() {
    let o = oracle();
    let cases = o["patternAt"].as_array().expect("patternAt");
    assert!(cases.len() >= 150);
    let mut ok = 0;
    let mut refused = 0;
    for c in cases {
        let p = p3(&c["p"]);
        let size = c["size"].as_f64().expect("size");
        let seed = c["seed"].as_f64().expect("seed");
        match c.get("error") {
            Some(w) => {
                let e = pattern_at(p, size, seed).expect_err("expected bad-patch");
                check_error("patternAt", &e, w);
                refused += 1;
            }
            None => {
                let got = pattern_at(p, size, seed).unwrap_or_else(|e| panic!("patternAt: unexpected {e:?}"));
                check_num("patternAt", "value", got, &c["value"]);
                ok += 1;
            }
        }
    }
    assert!(ok >= 150 && refused >= 1);
}

#[test]
fn count_for_matches_oracle() {
    let o = oracle();
    let areas = areas_map(o);
    let cases = o["countFor"].as_array().expect("countFor");
    assert!(cases.len() >= 15);
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let area = areas.get(c["area"].as_str().expect("area")).expect("area ref");
        check_num(name, "total", area.total, &c["total"]);
        let opts_val = &c["opts"];
        let opts = CountOpts {
            count: opts_val.get("count").map(|x| x.as_f64().expect("count")),
            per_area: opts_val.get("perArea").map(|x| x.as_f64().expect("perArea")),
        };
        let got = count_for(area, &opts);
        check_num(name, "value", got, &c["value"]);
    }
}

fn scatter_case<T: std::fmt::Debug>(name: &str, got: Result<T, ScatterError>, want: &Value, check: impl Fn(&str, &T, &Value)) {
    match (want.get("result"), want.get("error")) {
        (Some(r), None) => match got {
            Ok(v) => check(name, &v, r),
            Err(e) => panic!("{name}: expected a result, got {e:?}"),
        },
        (None, Some(e)) => match got {
            Ok(v) => panic!("{name}: expected error {e}, got {v:?}"),
            Err(err) => check_error(name, &err, e),
        },
        _ => panic!("{name}: malformed oracle case"),
    }
}

#[test]
fn scatter_random_matches_oracle() {
    let o = oracle();
    let areas = areas_map(o);
    let cases = o["scatterRandom"].as_array().expect("scatterRandom");
    assert!(cases.len() >= 25);
    let mut ok = 0;
    let mut refused = 0;
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let area = areas.get(c["area"].as_str().expect("area")).expect("area ref");
        let opts = random_opts(&c["opts"]);
        let got = scatter_random(area, &opts);
        scatter_case(name, got, c, check_scattered);
        if c.get("error").is_some() {
            refused += 1;
        } else {
            ok += 1;
        }
    }
    assert!(ok >= 20 && refused >= 4, "{ok} layouts and {refused} refusals");
}

#[test]
fn scatter_sunflower_matches_oracle() {
    let o = oracle();
    let areas = areas_map(o);
    let cases = o["scatterSunflower"].as_array().expect("scatterSunflower");
    assert!(cases.len() >= 15);
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let area = areas.get(c["area"].as_str().expect("area")).expect("area ref");
        let opts = sunflower_opts(&c["opts"]);
        let got = scatter_sunflower(area, &opts);
        scatter_case(name, got, c, check_scattered);
    }
}

#[test]
fn scatter_spiral_matches_oracle() {
    let o = oracle();
    let areas = areas_map(o);
    let cases = o["scatterSpiral"].as_array().expect("scatterSpiral");
    assert!(cases.len() >= 15);
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let area = areas.get(c["area"].as_str().expect("area")).expect("area ref");
        let opts = spiral_opts(&c["opts"]);
        let got = scatter_spiral(area, &opts);
        scatter_case(name, got, c, check_scattered);
    }
}

#[test]
fn tufts_match_oracle() {
    let o = oracle();
    let cases = o["tufts"].as_array().expect("tufts");
    assert!(cases.len() >= 18);
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let pts = parse_points(&c["points"]);
        let opts = tufts_opts(&c["opts"]);
        let got = tufts(&pts, &opts);
        scatter_case(name, got, c, |name, v: &Vec<Point>, want| check_points(name, v, want));
    }
}

#[test]
fn vary_matches_oracle() {
    let o = oracle();
    let cases = o["vary"].as_array().expect("vary");
    assert!(cases.len() >= 25);
    let mut ok = 0;
    let mut refused = 0;
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let pts = parse_points(&c["points"]);
        let opts = vary_opts(&c["opts"]);
        let got = vary(&pts, &opts);
        scatter_case(name, got, c, |name, v: &Vec<[f64; 16]>, want| {
            let rows = want.as_array().expect("matrices");
            assert_eq!(v.len(), rows.len(), "{name}: matrix count");
            for (i, (g, w)) in v.iter().zip(rows).enumerate() {
                let wm = w.as_array().expect("matrix");
                assert_eq!(wm.len(), 16, "{name}[{i}]: 16 numbers");
                for j in 0..16 {
                    check_num(name, &format!("m[{i}][{j}]"), g[j], &wm[j]);
                }
            }
        });
        if c.get("error").is_some() {
            refused += 1;
        } else {
            ok += 1;
        }
    }
    assert!(ok >= 20 && refused >= 5);
}

#[test]
fn pick_weighted_matches_oracle() {
    let o = oracle();
    let cases = o["pickWeighted"].as_array().expect("pickWeighted");
    assert!(cases.len() >= 15);
    for c in cases {
        let name = c["name"].as_str().expect("name");
        let n = c["n"].as_f64().expect("n");
        let weights: Vec<f64> = c["weights"].as_array().expect("weights").iter().map(|w| w.as_f64().expect("w")).collect();
        let seed = c.get("seed").map(|s| s.as_f64().expect("seed")).unwrap_or(1.0);
        let got = pick_weighted(n, &weights, seed);
        scatter_case(name, got, c, |name, v: &Vec<usize>, want| {
            let rows = want.as_array().expect("indices");
            assert_eq!(v.len(), rows.len(), "{name}: index count");
            for (i, (g, w)) in v.iter().zip(rows).enumerate() {
                assert_eq!(*g, w.as_f64().expect("index") as usize, "{name}[{i}]");
            }
        });
    }
}

#[test]
fn max_points_boundary_and_malformed_area() {
    // 20000 copies is allowed, 20001 is refused with count / max
    let v = pick_weighted(MAX_POINTS as f64, &[1.0, 1.0], 1.0).expect("20000 copies");
    assert_eq!(v.len(), MAX_POINTS);
    let e = pick_weighted(MAX_POINTS as f64 + 1.0, &[1.0, 1.0], 1.0).expect_err("too many");
    assert_eq!(e.code, "too-many");
    assert_eq!(e.count, Some(20001.0));
    assert_eq!(e.max, Some(20000.0));
    assert_eq!(e.to_string(), "too-many");

    // a hand-built Area with empty lists is refused (the JS would throw a TypeError reading tris[lo])
    let bad = Area {
        tris: Vec::new(),
        normals: Vec::new(),
        areas: Vec::new(),
        total: 0.0,
        centre: [0.0; 3],
        normal: [0.0, 0.0, 1.0],
        frame: ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    };
    for e in [
        scatter_random(&bad, &RandomOpts::default()).expect_err("empty area random"),
        scatter_sunflower(&bad, &SunflowerOpts { count: Some(1.0), spacing: Some(0.5) }).expect_err("empty area sunflower"),
        scatter_spiral(&bad, &SpiralOpts { turns: Some(1.0), r0: Some(0.0), r1: Some(1.0), step: Some(0.2), rise: None })
            .expect_err("empty area spiral"),
    ] {
        assert_eq!(e.code, "no-area");
    }
    // a mismatched hand-built Area (one triangle, no normals) is refused too
    let mismatched = Area {
        tris: vec![[[0.0; 3]; 3]],
        normals: Vec::new(),
        areas: vec![1.0],
        total: 1.0,
        centre: [0.0; 3],
        normal: [0.0, 0.0, 1.0],
        frame: ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    };
    assert_eq!(scatter_random(&mismatched, &RandomOpts::default()).expect_err("mismatched").code, "no-area");
}
