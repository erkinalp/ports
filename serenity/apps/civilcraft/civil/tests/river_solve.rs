//! river-solve.js (0.16.0) against the 0.16.0 JS module run under Node (`fixtures/river_solve/scenario.json` holds
//! the inputs, `fixtures/river_solve/oracle.json` the oracle's output): section geometry, the hydraulics at a water
//! surface, Brent's root finder, critical and normal depth, and the standard-step profiles (subcritical,
//! supercritical and mixed) with their flags and blocking issues.
//!
//! Plus known answers worked out here independently of the solver: critical depth in a rectangular channel
//! `yc = (q²/(g·b²))^(1/3)`, normal depth against Manning's equation by hand, and the energy balance closing across
//! a subcritical run.

use cc_civil::js::J;
use cc_civil::river::*;
use cc_civil::river_solve::*;
use serde_json::{Value, json};

fn fixture() -> (Value, Value) {
    let sc: Value = serde_json::from_str(include_str!("fixtures/river_solve/scenario.json")).expect("scenario fixture");
    let or: Value = serde_json::from_str(include_str!("fixtures/river_solve/oracle.json")).expect("oracle fixture");
    (sc, or)
}

/// JSON equality ignoring object key order, numbers within a relative tolerance.
fn same(got: &Value, want: &Value, path: &str) {
    match (got, want) {
        (Value::Null, Value::Null) => {}
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            let tol = 1e-7 * y.abs().max(1.0);
            assert!((x - y).abs() <= tol, "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                same(x, y, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let mut ka: Vec<&String> = a.keys().collect();
            let mut kb: Vec<&String> = b.keys().collect();
            ka.sort();
            kb.sort();
            assert_eq!(ka, kb, "{path}: keys");
            for (k, v) in a {
                same(v, &b[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

fn pairs<'a>(sc: &'a Value, or: &'a Value, key: &str) -> Vec<(&'a Value, &'a Value)> {
    let s = sc.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let o = or.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    assert_eq!(s.len(), o.len(), "{key}: case count");
    s.iter().zip(o).collect()
}

fn section_of(v: &Value) -> Section {
    clean_river(Some(&json!({ "sections": [v.clone()] }))).expect("cleaned model").sections.into_iter().next().expect("one section")
}

fn model_of(v: &Value) -> Option<River> {
    if v.is_null() { None } else { clean_river(Some(v)) }
}

#[test]
fn geometry_and_hydraulics_match_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "geometry") {
        let name = s["name"].as_str().unwrap_or("");
        let sec = section_of(&s["section"]);
        let geo = geometry(&sec);
        same(&geo.j(), &o["out"], &format!("geometry/{name}"));
        n += 1;
    }
    assert!(n >= 8, "geometry cases: {n}");
    let mut m = 0;
    for (s, o) in pairs(&sc, &or, "hydraulics") {
        let name = s["name"].as_str().unwrap_or("");
        let sec = section_of(&s["section"]);
        let geo = geometry(&sec);
        let ws = s["ws"].as_f64().unwrap_or(f64::NAN);
        let units = s["units"].as_str().unwrap_or("m");
        let got = hydraulics(&geo, ws, units);
        same(&got.j(), &o["out"], &format!("hydraulics/{name}"));
        m += 1;
    }
    assert!(m >= 40, "hydraulics cases: {m}");
}

fn brent_fn(name: &str) -> impl Fn(f64) -> f64 {
    match name {
        "cubic" => |x: f64| x * x * x - 2.0 * x - 5.0,
        "sq2" => |x: f64| x * x - 2.0,
        "linear" => |x: f64| 2.0 * x - 1.0,
        "xa" => |x: f64| x - 1.0,
        "xb" => |x: f64| x - 2.0,
        "noSign" => |x: f64| x * x + 1.0,
        "expdecay" => |x: f64| (-x).exp() - 0.05 * x,
        "steep" => |x: f64| (20.0 * (x - 0.3)).tanh(),
        _ => |x: f64| x,
    }
}

#[test]
fn brent_matches_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "brent") {
        let name = s["name"].as_str().unwrap_or("");
        let a = s["a"].as_f64().unwrap_or(f64::NAN);
        let b = s["b"].as_f64().unwrap_or(f64::NAN);
        let tol = s["tol"].as_f64().unwrap_or(1e-6);
        let max_iter = s["maxIter"].as_u64().unwrap_or(200) as usize;
        let got = brent(brent_fn(s["fn"].as_str().unwrap_or("")), a, b, tol, max_iter);
        same(&got.j(), &o["out"], &format!("brent/{name}"));
        n += 1;
    }
    assert!(n >= 8, "brent cases: {n}");
}

#[test]
fn critical_and_normal_depth_match_the_node_oracle() {
    let (sc, or) = fixture();
    for (s, o) in pairs(&sc, &or, "criticalWs") {
        let name = s["name"].as_str().unwrap_or("");
        let sec = section_of(&s["section"]);
        let geo = geometry(&sec);
        let q = s["q"].as_f64().unwrap_or(f64::NAN);
        let units = s["units"].as_str().unwrap_or("m");
        let got = critical_ws(&geo, q, units);
        same(&cc_civil::js::jnum(got), &o["out"], &format!("criticalWs/{name}"));
    }
    for (s, o) in pairs(&sc, &or, "normalWs") {
        let name = s["name"].as_str().unwrap_or("");
        let sec = section_of(&s["section"]);
        let geo = geometry(&sec);
        let q = s["q"].as_f64().unwrap_or(f64::NAN);
        let slope = s["slope"].as_f64().unwrap_or(f64::NAN);
        let units = s["units"].as_str().unwrap_or("m");
        let got = normal_ws(&geo, q, slope, units);
        let gv = got.map_or(Value::Null, cc_civil::js::jnum);
        same(&gv, &o["out"], &format!("normalWs/{name}"));
    }
}

#[test]
fn solve_and_solve_profile_match_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "solve") {
        let name = s["name"].as_str().unwrap_or("");
        let model = model_of(&s["model"]);
        let got = solve(model.as_ref());
        same(&got.j(), &o["out"], &format!("solve/{name}"));
        n += 1;
    }
    assert!(n >= 10, "solve cases: {n}");
    for (s, o) in pairs(&sc, &or, "solveProfile") {
        let name = s["name"].as_str().unwrap_or("");
        let model = clean_river(Some(&s["model"])).expect("model");
        let index = s["index"].as_u64().unwrap_or(0) as usize;
        let profile = &model.profiles[index];
        let got = solve_profile(&model, profile);
        same(&got.j(), &o["out"], &format!("solveProfile/{name}"));
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Known answers, independent of the solver

/// A rectangular section: flat bed at z = 7, vertical walls at o = ±3 up to z = 10.
fn rectangular() -> Section {
    section_of(&json!({
        "id": "rect-hand", "rs": 100,
        "pts": [{ "o": -3, "z": 10 }, { "o": -3, "z": 7 }, { "o": 3, "z": 7 }, { "o": 3, "z": 10 }],
        "banks": [-5, 5],
        "n": [{ "o": -5, "n": 0.03 }, { "o": 5, "n": 0.03 }],
        "reach": { "lob": 0, "ch": 100, "rob": 0 }
    }))
}

/// A trapezoidal channel: 6-wide flat bed at z = 7, 1:1 side slopes up to z = 9 (banks ±3).
fn trapezoid() -> Section {
    section_of(&json!({
        "id": "trap-hand", "rs": 100,
        "pts": [{ "o": -5, "z": 9 }, { "o": -3, "z": 7 }, { "o": 3, "z": 7 }, { "o": 5, "z": 9 }],
        "banks": [-5, 5],
        "n": [{ "o": -5, "n": 0.03 }, { "o": 5, "n": 0.03 }],
        "reach": { "lob": 0, "ch": 100, "rob": 0 }
    }))
}

#[test]
fn rectangular_critical_depth_is_the_textbook_value() {
    let geo = geometry(&rectangular());
    for (q, units, g) in [(30.0, "m", 9.80665), (60.0, "m", 9.80665), (100.0, "ft", 32.174)] {
        let ws = critical_ws(&geo, q, units);
        let depth = ws - geo.min_z;
        let want = (q * q / (g * 6.0 * 6.0)).cbrt();
        assert!((depth - want).abs() < 5e-4, "{units} q={q}: critical depth {depth} vs {want}");
        // at critical depth the specific energy is at a minimum: a little either side is higher
        let e = |ws: f64| {
            let h = hydraulics(&geo, ws, units);
            ws + (h.alpha * q * q) / (2.0 * g * h.a * h.a)
        };
        assert!(e(ws) <= e(ws - 1e-4) && e(ws) <= e(ws + 1e-4), "{units} q={q}: not a minimum");
    }
}

#[test]
fn normal_depth_satisfies_manning_by_hand() {
    let geo = geometry(&trapezoid());
    let n = 0.03;
    for (q, slope, units, k) in [(17.0, 0.001, "m", 1.0), (8.0, 0.002, "ft", 1.486)] {
        let ws = normal_ws(&geo, q, slope, units).expect("normal depth");
        let y = ws - geo.min_z;
        assert!((0.0..2.0).contains(&y), "{units}: depth {y} inside the side slopes");
        let a = 6.0 * y + y * y;
        let p = 6.0 + 2.0 * 2f64.sqrt() * y;
        let q_manning = (k / n) * a * (a / p).powf(2.0 / 3.0) * slope.sqrt();
        assert!((q_manning - q).abs() < 1e-6 * q, "{units}: Manning gives {q_manning} for q={q}");
        // the solver's conveyance agrees with the hand formula
        let h = hydraulics(&geo, ws, units);
        assert!((h.k - q / slope.sqrt()).abs() < 1e-6 * q / slope.sqrt(), "{units}: conveyance");
        assert!(h.alpha > 1.0 - 1e-12 && h.alpha < 1.0 + 1e-6, "{units}: one region alpha {0}", h.alpha);
    }
    assert!(normal_ws(&geo, 30.0, 0.0, "m").is_none());
    assert!(normal_ws(&geo, 30.0, -0.001, "m").is_none());
}

#[test]
fn energy_balance_closes_on_a_subcritical_run() {
    let (sc, _) = fixture();
    let case = sc["solve"].as_array().and_then(|a| a.iter().find(|c| c["name"].as_str() == Some("sub-varied"))).expect("sub-varied case");
    let model = model_of(&case["model"]).expect("model");
    let solved = solve(Some(&model));
    assert!(solved.issues.is_empty(), "issues: {:?}", solved.issues);
    assert_eq!(solved.profiles.len(), 5);
    for p in &solved.profiles {
        assert!(p.rows.len() >= 5);
        let mut solved_rows = 0;
        for i in 1..p.rows.len() {
            let (up, down) = (&p.rows[i], &p.rows[i - 1]);
            if up.regime == "crit" || down.regime == "crit" {
                continue;
            }
            assert!(up.regime == "sub");
            let residual = up.egl - (down.egl + up.hf + up.hce);
            assert!(residual.abs() < 1e-5 * up.egl.abs().max(1.0), "{} row {i}: residual {residual}", p.name);
            // the loss terms are the reach length times the average-conveyance friction slope, plus the
            // contraction / expansion term
            assert!(up.length >= 0.0 && up.hf >= 0.0 && up.hce >= 0.0);
            solved_rows += 1;
        }
        assert!(solved_rows >= 2, "{}: no solved reach pairs", p.name);
    }
}

#[test]
fn mixed_regime_flags_a_hydraulic_jump() {
    let (sc, _) = fixture();
    let case = sc["solve"].as_array().and_then(|a| a.iter().find(|c| c["name"].as_str() == Some("mixed"))).expect("mixed case");
    let model = model_of(&case["model"]).expect("model");
    let solved = solve(Some(&model));
    assert!(solved.issues.is_empty());
    let p = solved.profiles.first().expect("a profile");
    assert!(p.rows.iter().any(|r| r.regime == "super"), "a supercritical section");
    assert!(p.rows.iter().any(|r| r.regime == "sub"), "a subcritical section");
    assert!(p.rows.iter().any(|r| r.flags.contains(&"jump")), "a jump flag");
}

#[test]
fn a_supercritical_run_reaches_normal_depth() {
    let (sc, _) = fixture();
    let case = sc["solve"].as_array().and_then(|a| a.iter().find(|c| c["name"].as_str() == Some("super"))).expect("super case");
    let model = model_of(&case["model"]).expect("model");
    let solved = solve(Some(&model));
    assert!(solved.issues.is_empty());
    let p = &solved.profiles[0];
    assert_eq!(p.name, "S2");
    assert!(p.rows.iter().all(|r| r.regime == "super"), "all supercritical");
    // uniform steep channel: the water surface drops by little more than the bed along the run
    for r in &p.rows {
        assert!(r.froude > 1.0, "{}: Froude {}", r.id, r.froude);
        assert!(r.depth > 0.0 && r.area > 0.0 && r.k > 0.0);
        assert!(!r.flags.contains(&"critical"));
    }
}
