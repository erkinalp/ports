//! JS-oracle tests for `cc_m3d::photo_match` (photo-match.js at tag modelcraft-v0.16.0, run under Node v26):
//! `fovFromFocal35` / `focal35FromFov` (landscape, portrait and square pictures), `solvePhotoMatch` (three and two
//! pairs; auto, typed `fov`, `focalMm35`, `flip`, `distance`, `parallelTolDeg` and `scale` on each axis; the ModelCraft
//! page's default marks; quality figures; every refusal code; the scale probe's TypeError) and `projectSolved`
//! (points in front and behind the eye). Expected values are the Node output (`data/photo_match_oracle.json`).

use std::sync::OnceLock;

use cc_m3d::photo_match::*;
use serde_json::Value;

const ORACLE: &str = include_str!("data/photo_match_oracle.json");

fn oracle() -> &'static Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(ORACLE).expect("oracle json"))
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * (1.0 + a.abs().max(b.abs()))
}

fn p2(v: &Value) -> [f64; 2] {
    let a = v.as_array().expect("point");
    [a[0].as_f64().expect("x"), a[1].as_f64().expect("y")]
}

fn p3(v: &Value) -> [f64; 3] {
    let a = v.as_array().expect("point");
    [a[0].as_f64().expect("x"), a[1].as_f64().expect("y"), a[2].as_f64().expect("z")]
}

fn line_from_json(v: &Value) -> Line {
    let a = v.as_array().expect("line");
    [p2(&a[0]), p2(&a[1])]
}

fn pair_from_json(v: &Value) -> Pair {
    let a = v.as_array().expect("pair");
    [line_from_json(&a[0]), line_from_json(&a[1])]
}

fn pairs_from_json(v: &Value) -> Pairs {
    let mut p = Pairs::default();
    if let Some(x) = v.get("x") {
        p.x = Some(pair_from_json(x));
    }
    if let Some(x) = v.get("y") {
        p.y = Some(pair_from_json(x));
    }
    if let Some(x) = v.get("z") {
        p.z = Some(pair_from_json(x));
    }
    p
}

fn input_from_json(v: &Value) -> PhotoMatchInput {
    let mut inp = PhotoMatchInput::default();
    if let Some(x) = v.get("width") {
        inp.width = x.as_f64().expect("width");
    }
    if let Some(x) = v.get("height") {
        inp.height = x.as_f64().expect("height");
    }
    if let Some(x) = v.get("pairs") {
        inp.pairs = pairs_from_json(x);
    }
    if let Some(x) = v.get("origin") {
        inp.origin = Some(p2(x));
    }
    if let Some(x) = v.get("fov") {
        inp.fov = x.as_f64();
    }
    if let Some(x) = v.get("focalMm35") {
        inp.focal_mm35 = x.as_f64();
    }
    if let Some(x) = v.get("scale") {
        inp.scale = Some(ScaleSeg {
            a: p2(&x["a"]),
            b: p2(&x["b"]),
            axis: x["axis"].as_str().expect("axis").to_string(),
            length: x["length"].as_f64().expect("length"),
        });
    }
    if let Some(x) = v.get("distance") {
        inp.distance = x.as_f64();
    }
    if let Some(x) = v.get("flip") {
        inp.flip = x.as_bool().expect("flip");
    }
    if let Some(x) = v.get("parallelTolDeg") {
        inp.parallel_tol_deg = x.as_f64();
    }
    inp
}

fn check_num(name: &str, what: &str, got: f64, want: &Value) {
    let w = want.as_f64().unwrap_or_else(|| panic!("{name}: {what}: oracle value {want}"));
    assert!(close(got, w, 1e-9), "{name}: {what}: {got} vs {w}");
}

fn check_vec3(name: &str, what: &str, got: [f64; 3], want: &Value) {
    let a = want.as_array().expect("vec3");
    assert_eq!(a.len(), 3, "{name}: {what}");
    for i in 0..3 {
        check_num(name, &format!("{what}[{i}]"), got[i], &a[i]);
    }
}

fn check_vec2(name: &str, what: &str, got: [f64; 2], want: &Value) {
    let a = want.as_array().expect("vec2");
    assert_eq!(a.len(), 2, "{name}: {what}");
    for i in 0..2 {
        check_num(name, &format!("{what}[{i}]"), got[i], &a[i]);
    }
}

fn check_axis_map(name: &str, what: &str, got: AxisValue, want: &Value) {
    let obj = want.as_object().expect("axis map");
    for (k, g) in [("x", got.x), ("y", got.y), ("z", got.z)] {
        match obj.get(k) {
            Some(w) => {
                let g = g.unwrap_or_else(|| panic!("{name}: {what}.{k}: expected {w}, got none"));
                check_num(name, &format!("{what}.{k}"), g, w);
            }
            None => assert!(g.is_none(), "{name}: {what}.{k}: expected absent, got {g:?}"),
        }
    }
}

fn check_photo(name: &str, got: &PhotoMatch, want: &Value) {
    check_vec3(name, "eye", got.eye, &want["eye"]);
    check_vec3(name, "target", got.target, &want["target"]);
    check_vec3(name, "up", got.up, &want["up"]);
    check_vec2(name, "principal", got.principal, &want["principal"]);
    check_num(name, "fov", got.fov, &want["fov"]);
    check_num(name, "roll", got.roll, &want["roll"]);
    check_num(name, "distance", got.distance, &want["distance"]);
    check_num(name, "focalPx", got.focal_px, &want["focalPx"]);
    check_num(name, "focalMm35", got.focal_mm35, &want["focalMm35"]);
    check_num(name, "error", got.error, &want["error"]);
    assert_eq!(got.persp, want["persp"].as_bool().expect("persp"), "{name}: persp");
    assert_eq!(got.scaled, want["scaled"].as_bool().expect("scaled"), "{name}: scaled");
    assert_eq!(got.solved_fov, want["solvedFov"].as_bool().expect("solvedFov"), "{name}: solvedFov");
    assert_eq!(got.good, want["good"].as_bool().expect("good"), "{name}: good");
    check_vec3(name, "axes.x", got.axes.x, &want["axes"]["x"]);
    check_vec3(name, "axes.y", got.axes.y, &want["axes"]["y"]);
    check_vec3(name, "axes.z", got.axes.z, &want["axes"]["z"]);
    let q = &want["quality"];
    check_num(name, "quality.rms", got.quality.rms, &q["rms"]);
    check_num(name, "quality.worst", got.quality.worst, &q["worst"]);
    check_num(name, "quality.principalOffset", got.quality.principal_offset, &q["principalOffset"]);
    check_num(name, "quality.minAngle", got.quality.min_angle, &q["minAngle"]);
    check_axis_map(name, "quality.angles", got.quality.angles, &q["angles"]);
    check_axis_map(name, "quality.pixels", got.quality.pixels, &q["pixels"]);
}

fn check_result(name: &str, got: PhotoMatchResult, want: &Value) {
    if let Some(t) = want.get("threw") {
        assert_eq!(t.as_str(), Some("TypeError"), "{name}: oracle threw");
        assert!(matches!(got, PhotoMatchResult::TypeError), "{name}: expected the JS TypeError, got {got:?}");
        return;
    }
    let ok = want["ok"].as_bool().expect("ok");
    match got {
        PhotoMatchResult::Ok(sol) => {
            assert!(ok, "{name}: expected refusal {} ", want["code"]);
            check_photo(name, &sol, want);
        }
        PhotoMatchResult::Err { code, message } => {
            assert!(!ok, "{name}: expected ok, got refusal {code}: {message}");
            assert_eq!(code, want["code"].as_str().expect("code"), "{name}: code ({message})");
            assert_eq!(message, want["message"].as_str().expect("message"), "{name}: message");
        }
        PhotoMatchResult::TypeError => panic!("{name}: unexpected TypeError"),
    }
}

#[test]
fn fov_from_focal35_matches_oracle() {
    let o = oracle();
    let cases = o["fovFromFocal35"].as_array().expect("fovFromFocal35");
    assert!(cases.len() >= 10);
    for c in cases {
        let (mm, w, h) = (c["mm"].as_f64().unwrap(), c["w"].as_f64().unwrap(), c["h"].as_f64().unwrap());
        let got = fov_from_focal35(mm, w, h);
        let label = format!("fovFromFocal35({mm}, {w}, {h})");
        check_num(&label, "fov", got, &c["fov"]);
    }
}

#[test]
fn focal35_from_fov_matches_oracle() {
    let o = oracle();
    let cases = o["focal35FromFov"].as_array().expect("focal35FromFov");
    assert!(cases.len() >= 10);
    for c in cases {
        let (fov, w, h) = (c["fov"].as_f64().unwrap(), c["w"].as_f64().unwrap(), c["h"].as_f64().unwrap());
        let got = focal35_from_fov(fov, w, h);
        let label = format!("focal35FromFov({fov}, {w}, {h})");
        check_num(&label, "mm", got, &c["mm"]);
    }
    // the two are inverses of each other on the same picture shape
    for (mm, w, h) in [(24.0, 1200.0, 800.0), (50.0, 800.0, 1200.0), (35.0, 1000.0, 1000.0)] {
        let back = focal35_from_fov(fov_from_focal35(mm, w, h), w, h);
        assert!(close(back, mm, 1e-9), "round trip {mm} on {w} x {h}: {back}");
    }
}

#[test]
fn solves_match_oracle() {
    let o = oracle();
    let cases = o["solves"].as_object().expect("solves");
    assert!(cases.len() >= 40, "the oracle covers every branch and refusal");
    let mut ok = 0;
    let mut refused = 0;
    for (name, c) in cases {
        let inp = input_from_json(&c["input"]);
        let got = solve_photo_match(&inp);
        check_result(name, got, &c["result"]);
        if c["result"]["ok"].as_bool().unwrap_or(false) {
            ok += 1;
        } else {
            refused += 1;
        }
    }
    assert!(ok >= 20 && refused >= 15, "covered {ok} fits and {refused} refusals");
}

#[test]
fn project_solved_matches_oracle() {
    let o = oracle();
    let cases = o["solves"].as_object().expect("solves");
    let projections = o["projects"].as_array().expect("projects");
    let mut in_front = 0;
    let mut behind = 0;
    for pr in projections {
        let name = pr["case"].as_str().expect("case");
        let inp = input_from_json(&cases[name]["input"]);
        let sol = match solve_photo_match(&inp) {
            PhotoMatchResult::Ok(sol) => sol,
            other => panic!("{name}: expected a solved camera, got {other:?}"),
        };
        let p = p3(&pr["p"]);
        let got = project_solved(&sol, inp.width, inp.height, p);
        match &pr["px"] {
            Value::Null => {
                assert!(got.is_none(), "{name}: point {p:?} is behind the eye, got {got:?}");
                behind += 1;
            }
            v => {
                let want = p2(v);
                let g = got.unwrap_or_else(|| panic!("{name}: point {p:?} expected {want:?}, got none"));
                assert!(close(g[0], want[0], 1e-9) && close(g[1], want[1], 1e-9), "{name}: point {p:?}: {g:?} vs {want:?}");
                in_front += 1;
            }
        }
    }
    assert_eq!(in_front + behind, projections.len());
    assert!(in_front >= 150 && behind >= 20, "{in_front} in front, {behind} behind the eye");
}
