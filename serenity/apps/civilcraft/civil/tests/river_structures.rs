//! river-structures.js (0.16.0) against the 0.16.0 JS module run under Node (`fixtures/river_structures/scenario.json`
//! holds the inputs, `fixtures/river_structures/oracle.json` the oracle's output): the structure defaults, culvert
//! headwater (inlet and outlet control, road overtopping, flags), the bridge opening section, the bridge upstream
//! answer (energy method, pressure and weir flow, choking), the structures in the standard-step profiles, and the
//! junction network (`solveNetwork`, `networkOf`).
//!
//! Plus known answers worked out here independently of the module: the culvert's inlet and outlet control formulas
//! by hand, critical depth in a box / circular barrel against `Q²T = gA³`, the road's weir share, the opening's
//! clipping to the abutments and piers, the bridge's flow split and choked critical depth, the carried-up water
//! surface through a structure and the network's added flows.

use cc_civil::js::J;
use cc_civil::river::*;
use cc_civil::river_solve::{Geo, critical_ws, geometry, hydraulics};
use cc_civil::river_structures::*;
use cc_civil::sections::OZ;
use serde_json::{Value, json};

fn fixture() -> (Value, Value) {
    let sc: Value = serde_json::from_str(include_str!("fixtures/river_structures/scenario.json")).expect("scenario fixture");
    let or: Value = serde_json::from_str(include_str!("fixtures/river_structures/oracle.json")).expect("oracle fixture");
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

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (tol {tol})");
}

fn culvert_of(v: &Value, units: &str) -> Culvert {
    match clean_structures(Some(&json!([v.clone()])), units).into_iter().next().expect("culvert") {
        Structure::Culvert(c) => c,
        _ => panic!("not a culvert"),
    }
}

fn bridge_of(v: &Value, units: &str) -> Bridge {
    match clean_structures(Some(&json!([v.clone()])), units).into_iter().next().expect("bridge") {
        Structure::Bridge(b) => b,
        _ => panic!("not a bridge"),
    }
}

fn section_of(v: &Value, units: &str) -> Section {
    clean_river(Some(&json!({ "units": units, "sections": [v.clone()] })))
        .expect("cleaned model")
        .sections
        .into_iter()
        .next()
        .expect("one section")
}

fn model_of(v: &Value) -> River {
    clean_river(Some(v)).expect("cleaned model")
}

#[test]
fn struct_defaults_match_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "structDefaults") {
        let name = s["name"].as_str().unwrap_or("");
        let units = s["units"].as_str().unwrap_or("m");
        let got = struct_defaults(units);
        same(&got.j(), &o["out"], &format!("structDefaults/{name}"));
        n += 1;
    }
    assert!(n >= 3, "defaults cases: {n}");
    assert_eq!(struct_defaults("m").culvert.shape, "box");
    assert_eq!(struct_defaults("m").culvert.barrels, 1);
    assert_eq!(struct_defaults("m").bridge.deck_width, 9.0);
    assert_eq!(struct_defaults("ft").bridge.deck_width, 30.0);
}

#[test]
fn culvert_headwater_matches_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "culvertHeadwater") {
        let name = s["name"].as_str().unwrap_or("");
        let units = s["units"].as_str().unwrap_or("m");
        let c = culvert_of(&s["c"], units);
        let q = s["q"].as_f64().unwrap_or(f64::NAN);
        let tw = s["tw"].as_f64().unwrap_or(f64::NAN);
        let got = culvert_headwater(&c, q, tw, units);
        same(&got.j(), &o["out"], &format!("culvertHeadwater/{name}"));
        n += 1;
    }
    assert!(n >= 12, "culvert cases: {n}");
}

#[test]
fn opening_section_and_bridge_upstream_match_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "openingSection") {
        let name = s["name"].as_str().unwrap_or("");
        let units = s["units"].as_str().unwrap_or("m");
        let sec = section_of(&s["sec"], units);
        let b = bridge_of(&s["b"], units);
        let got = opening_section(&sec, &b);
        same(&got.j(), &o["out"], &format!("openingSection/{name}"));
        n += 1;
    }
    assert!(n >= 6, "opening cases: {n}");
    let mut m = 0;
    for (s, o) in pairs(&sc, &or, "bridgeUpstream") {
        let name = s["name"].as_str().unwrap_or("");
        let units = s["units"].as_str().unwrap_or("m");
        let sec_d = section_of(&s["secD"], units);
        let sec_u = section_of(&s["secU"], units);
        let b = bridge_of(&s["b"], units);
        let q = s["q"].as_f64().unwrap_or(f64::NAN);
        let ws_d = s["wsD"].as_f64().unwrap_or(f64::NAN);
        let got = bridge_upstream(&b, &sec_d, &sec_u, q, ws_d, units);
        same(&got.j(), &o["out"], &format!("bridgeUpstream/{name}"));
        m += 1;
    }
    assert!(m >= 10, "bridge cases: {m}");
}

#[test]
fn solve_structures_matches_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "solveStructures") {
        let name = s["name"].as_str().unwrap_or("");
        let model = model_of(&s["model"]);
        let got = solve_structures(&model);
        same(&got.j(), &o["out"], &format!("solveStructures/{name}"));
        n += 1;
    }
    assert!(n >= 15, "structures cases: {n}");
}

#[test]
fn solve_network_and_network_of_match_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "solveNetwork") {
        let name = s["name"].as_str().unwrap_or("");
        let reaches_in = s["net"]["reaches"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let reaches: Vec<NetworkReach> = reaches_in
            .iter()
            .map(|r| NetworkReach {
                id: r["id"].as_str().unwrap_or("").to_string(),
                model: model_of(&r["model"]),
                to: r["to"].as_str().map(str::to_string),
            })
            .collect();
        let got = solve_network(&Network { reaches });
        same(&got.j(), &o["out"], &format!("solveNetwork/{name}"));
        n += 1;
    }
    assert!(n >= 6, "network cases: {n}");
    let mut m = 0;
    for (s, o) in pairs(&sc, &or, "networkOf") {
        let name = s["name"].as_str().unwrap_or("");
        let rivers: Vec<River> = s["rivers"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().map(model_of).collect();
        let id = s["id"].as_str().unwrap_or("");
        let got = network_of(&rivers, id);
        let gv = got.as_ref().map_or(Value::Null, J::j);
        same(&gv, &o["out"], &format!("networkOf/{name}"));
        m += 1;
    }
    assert!(m >= 7, "networkOf cases: {m}");
}

// ---------------------------------------------------------------------------------------------------------------
// Known answers, independent of the module

/// The barrel geometry by hand: (D, B, full area, full-barrel hydraulic radius).
fn barrel_by_hand(c: &Culvert) -> (f64, f64, f64, f64) {
    let d = c.rise;
    if c.shape == "circle" {
        let r = d / 2.0;
        (d, d, std::f64::consts::PI * r * r, d / 4.0)
    } else {
        let b = c.span;
        (d, b, b * d, (b * d) / (2.0 * (b + d)))
    }
}

#[test]
fn culvert_controls_and_flags_by_hand() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, _) in pairs(&sc, &or, "culvertHeadwater") {
        let name = s["name"].as_str().unwrap_or("");
        let units = s["units"].as_str().unwrap_or("m");
        let c = culvert_of(&s["c"], units);
        let q = s["q"].as_f64().unwrap_or(f64::NAN);
        let tw = s["tw"].as_f64().unwrap_or(f64::NAN);
        let r = culvert_headwater(&c, q, tw, units);
        let g = unit_const(units).g;
        let k = unit_const(units).k;
        let nb = c.barrels.max(1) as f64;
        let (d, b, full, r_h) = barrel_by_hand(&c);
        // the flow split: the barrels' + the road's = q
        near(r.q_culvert + r.q_road, q, 1e-7 * q.max(1.0), &format!("{name}: flow split"));
        assert!(r.q_culvert >= 0.0 && r.q_road >= 0.0, "{name}: negative split");
        // inlet control: weir / orifice blend by hand
        let qb = r.q_culvert / nb;
        let hw_w = cc_civil::js::pow(qb / (c.cw * b), 2.0 / 3.0);
        let hw_o = (qb * qb) / (c.cd * c.cd * full * full * 2.0 * g) + d / 2.0;
        let phi = ((hw_o / d - 1.0) / 0.5).clamp(0.0, 1.0);
        let hw_in = (1.0 - phi) * hw_w + phi * hw_o;
        near(r.hw_in, hw_in, 1e-7 * hw_in.max(1.0), &format!("{name}: hwIn"));
        // outlet control: the energy balance by hand
        let s0 = (c.inv_up - c.inv_down) / c.length;
        let ho = tw.max((r.dc + d) / 2.0);
        let v = qb / full;
        let kf = (2.0 * g * c.n * c.n * c.length) / (k * k * cc_civil::js::pow(r_h, 4.0 / 3.0));
        let hw_out = (1.0 + c.ke + kf) * (v * v) / (2.0 * g) + ho - c.length * s0;
        near(r.hw_out, hw_out, 1e-7 * hw_out.abs().max(1.0), &format!("{name}: hwOut"));
        near(r.v, v, 1e-9 * v.max(1.0), &format!("{name}: barrel velocity"));
        // the control is the larger of the two
        near(r.hw, r.hw_in.max(r.hw_out), 1e-9 * r.hw.abs().max(1.0), &format!("{name}: hw max"));
        assert_eq!(r.control, if r.hw_in >= r.hw_out { "inlet" } else { "outlet" }, "{name}: control");
        // the road's weir share and its flag
        let overtop = r.q_road > 1e-9;
        assert_eq!(r.flags.contains(&"overtop"), overtop, "{name}: overtop flag");
        if let Some(crest) = c.road_crest {
            if overtop {
                let want = c.road_cw * c.road_length * cc_civil::js::pow(c.inv_up + r.hw - crest, 1.5);
                near(r.q_road, want, 1e-7 * want.max(1.0), &format!("{name}: road weir"));
            }
        } else {
            assert_eq!(r.q_road, 0.0, "{name}: no road crest");
        }
        // the other flags
        assert_eq!(r.flags.contains(&"submerged"), r.hw > 1.5 * d, "{name}: submerged flag");
        let limit = if units == "ft" { 15.0 } else { 4.5 };
        assert_eq!(r.flags.contains(&"fast"), r.v > limit, "{name}: fast flag");
        n += 1;
    }
    assert!(n >= 12, "cases: {n}");
}

#[test]
fn barrel_critical_depth_solves_the_critical_equation() {
    // a box barrel: critical depth is the rectangular textbook value (q²/(g·b²))^(1/3)
    let c = culvert_of(
        &json!({
            "id": "cv", "rs": 100, "kind": "culvert", "shape": "box", "rise": 1.5, "span": 2.0,
            "barrels": 1, "length": 20, "invUp": 6.5, "invDown": 6.2, "n": 0.013, "ke": 0.5,
            "cd": 0.6, "cw": 1.7, "roadCrest": null, "roadLength": 30, "roadCw": 1.7
        }),
        "m",
    );
    let q = 8.0;
    let r = culvert_headwater(&c, q, 1.0, "m");
    assert_eq!(r.q_road, 0.0, "no road");
    assert_eq!(r.q_culvert, q);
    let g = unit_const("m").g;
    let want = (q * q / (g * 2.0 * 2.0)).cbrt();
    assert!(want < c.rise, "critical depth inside the box");
    near(r.dc, want, 1e-7 * want, "box critical depth");

    // a circular barrel: at the returned critical depth Q²T = gA³ (or the barrel runs full)
    let cc = culvert_of(
        &json!({
            "id": "cv2", "rs": 100, "kind": "culvert", "shape": "circle", "rise": 2.0, "barrels": 2,
            "length": 25, "invUp": 6.0, "invDown": 5.8, "n": 0.012, "ke": 0.4, "cd": 0.62,
            "cw": 1.7, "roadCrest": null, "roadLength": 35, "roadCw": 1.7
        }),
        "m",
    );
    let q2 = 6.0;
    let r2 = culvert_headwater(&cc, q2, 0.5, "m");
    let qb = r2.q_culvert / 2.0;
    let d = cc.rise;
    let rr = d / 2.0;
    let th = 2.0 * ((rr - r2.dc) / rr).acos();
    let area = rr * rr * (th - th.sin()) / 2.0;
    let top = 2.0 * (r2.dc * (d - r2.dc)).max(0.0).sqrt();
    if r2.dc < d * 0.9999 {
        near(qb * qb * top, g * area * area * area, 1e-6 * (g * area * area * area).max(1e-9), "circle critical equation");
    } else {
        // the barrel runs full: still supercritical at the crown
        assert!(qb * qb * top > g * area * area * area, "full barrel at the crown");
    }
}

#[test]
fn opening_section_clips_to_the_abutments() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, _) in pairs(&sc, &or, "openingSection") {
        let name = s["name"].as_str().unwrap_or("");
        let units = s["units"].as_str().unwrap_or("m");
        let sec = section_of(&s["sec"], units);
        let b = bridge_of(&s["b"], units);
        let o = opening_section(&sec, &b);
        let lo = sec.pts[0].o.max(b.abut_l);
        let hi = sec.pts.last().unwrap().o.min(b.abut_r);
        assert_eq!(o.id, format!("{}-bridge", sec.id), "{name}: id");
        let first = o.pts.first().expect("first point");
        let last = o.pts.last().expect("last point");
        near(first.o, lo, 1e-12, &format!("{name}: lo"));
        near(last.o, hi, 1e-12, &format!("{name}: hi"));
        assert!(o.pts.windows(2).all(|w| w[0].o <= w[1].o), "{name}: offsets never go back");
        // the interior points are the section's own, strictly between the abutments
        let inside: Vec<OZ> = sec.pts.iter().copied().filter(|p| p.o > lo + 1e-9 && p.o < hi - 1e-9).collect();
        assert_eq!(o.pts.len(), inside.len() + 2, "{name}: point count");
        for (p, q) in o.pts[1..o.pts.len() - 1].iter().zip(&inside) {
            assert_eq!(p, q, "{name}: interior point");
        }
        // endpoints interpolated on the section
        let z_at = |off: f64| -> f64 {
            let p = &sec.pts;
            for i in 1..p.len() {
                if off <= p[i].o + 1e-12 && p[i].o > p[i - 1].o {
                    let f = (off - p[i - 1].o) / (p[i].o - p[i - 1].o);
                    return p[i - 1].z + f * (p[i].z - p[i - 1].z);
                }
            }
            p.last().unwrap().z
        };
        near(first.z, z_at(lo), 1e-12, &format!("{name}: lo z"));
        near(last.z, z_at(hi), 1e-12, &format!("{name}: hi z"));
        // banks clamped, or the full clip when they cross
        let bl = lo.max(hi.min(sec.banks[0]));
        let br = lo.max(hi.min(sec.banks[1]));
        let banks = if br > bl { [bl, br] } else { [lo, hi] };
        assert_eq!(o.banks, banks, "{name}: banks");
        // piers as ineffective areas, clipped and only the non-empty ones
        let want_ineff: Vec<(f64, f64)> =
            b.piers.iter().map(|p| (lo.max(p.o - p.w / 2.0), hi.min(p.o + p.w / 2.0))).filter(|(a, z)| z > a).collect();
        assert_eq!(o.ineff.len(), want_ineff.len(), "{name}: pier count");
        for (r, (a, z)) in o.ineff.iter().zip(&want_ineff) {
            near(r.o0, *a, 1e-12, &format!("{name}: pier o0"));
            near(r.o1, *z, 1e-12, &format!("{name}: pier o1"));
            assert_eq!(r.trigger, None, "{name}: pier trigger");
        }
        // n zones shifted to start at the clip and only those that reach inside
        assert!(!o.n.is_empty(), "{name}: at least one n zone");
        assert!(o.n.iter().all(|z| z.o < hi && z.o >= lo), "{name}: n zones inside");
        // the rest of the section is kept, the levee and fixed alpha dropped
        assert_eq!(o.rs, sec.rs, "{name}: rs");
        assert_eq!(o.name, sec.name, "{name}: name");
        assert_eq!(o.reach, sec.reach, "{name}: reach");
        assert_eq!((o.cc, o.ce), (sec.cc, sec.ce), "{name}: cc/ce");
        assert_eq!(o.gaps, sec.gaps, "{name}: gaps");
        assert_eq!(o.line, sec.line, "{name}: line");
        assert_eq!(o.line_at0, sec.line_at0, "{name}: lineAt0");
        assert!(o.levees.is_none(), "{name}: levees cleared");
        assert_eq!(o.alpha, None, "{name}: alpha cleared");
        let j = o.j();
        assert_eq!(j["levees"], Value::Null, "{name}: levees key");
        assert_eq!(j["alpha"], Value::Null, "{name}: alpha key");
        n += 1;
    }
    assert!(n >= 6, "cases: {n}");
}

/// `stateAt(geo, ws, q, units)` by hand for the bridge checks: (hydraulics, velocity head).
fn state_by_hand(geo: &Geo, ws: f64, q: f64, units: &str) -> (cc_civil::river_solve::Hyd, f64) {
    let h = hydraulics(geo, ws, units);
    let g = unit_const(units).g;
    let vh = if h.a > 0.0 { (h.alpha * q * q) / (2.0 * g * h.a * h.a) } else { f64::INFINITY };
    (h, vh)
}

#[test]
fn bridge_modes_and_flow_split_by_hand() {
    let (sc, or) = fixture();
    let mut n = 0;
    let mut modes = std::collections::HashSet::new();
    for (s, _) in pairs(&sc, &or, "bridgeUpstream") {
        let name = s["name"].as_str().unwrap_or("");
        let units = s["units"].as_str().unwrap_or("m");
        let sec_d = section_of(&s["secD"], units);
        let sec_u = section_of(&s["secU"], units);
        let b = bridge_of(&s["b"], units);
        let q = s["q"].as_f64().unwrap_or(f64::NAN);
        let ws_d = s["wsD"].as_f64().unwrap_or(f64::NAN);
        let g = unit_const(units).g;
        let r = bridge_upstream(&b, &sec_d, &sec_u, q, ws_d, units);
        let geo_b = geometry(&opening_section(&sec_d, &b));
        let crit_b = critical_ws(&geo_b, q, units);
        modes.insert(r.mode);
        // choked: the opening runs at critical depth
        if r.choked {
            assert!(r.flags.contains(&"choked"), "{name}: choked flag");
            near(r.ws_b, crit_b, 1e-12 * crit_b.abs().max(1.0), &format!("{name}: choked wsB = critical"));
        } else {
            assert!(!r.flags.contains(&"choked"), "{name}: no choked flag");
            assert!(r.ws_b >= crit_b - 1e-9, "{name}: opening above critical");
        }
        // the pressure / weir formula by hand at the returned EGL
        let an = hydraulics(&geo_b, b.low_chord, units).a;
        let zb = geo_b.min_z;
        let z = b.low_chord - zb;
        let lw = match b.weir_length {
            Some(l) => l,
            None => sec_u.pts.last().unwrap().o - sec_u.pts.first().unwrap().o,
        };
        match r.mode {
            "low" => {
                assert_eq!(r.q_press, q, "{name}: low mode presses all the flow");
                assert_eq!(r.q_weir, 0.0, "{name}: low mode has no weir flow");
                assert!(!r.flags.contains(&"pressure") && !r.flags.contains(&"overtop"), "{name}: low flags");
            }
            "pressure" => {
                assert!(r.flags.contains(&"pressure"), "{name}: pressure flag");
                let head = if ws_d >= b.low_chord { r.egl - ws_d } else { r.egl - (zb + z / 2.0) };
                let want = if head > 0.0 { b.cd * an * (2.0 * g * head).sqrt() } else { 0.0 };
                near(r.q_press, want, 1e-7 * want.max(1.0), &format!("{name}: pressure flow"));
                assert_eq!(r.q_weir, 0.0, "{name}: no weir below the deck");
                // the upstream surface is never lower than the energy answer, so the sum is at least q
                assert!(r.q_press + r.q_weir >= q - 1e-6 * q.max(1.0), "{name}: pressure split >= q");
            }
            "weir" => {
                assert!(r.flags.contains(&"overtop"), "{name}: overtop flag");
                let want_w = if r.egl > b.deck_top { b.cw * lw * cc_civil::js::pow(r.egl - b.deck_top, 1.5) } else { 0.0 };
                near(r.q_weir, want_w, 1e-7 * want_w.max(1.0), &format!("{name}: weir flow"));
                assert!(r.q_weir > 1e-9, "{name}: a weir mode has weir flow");
                assert!(r.q_press + r.q_weir >= q - 1e-6 * q.max(1.0), "{name}: weir split >= q");
            }
            other => panic!("{name}: unexpected mode {other}"),
        }
        // the opening area at min(wsB, lowChord)
        let want_area = hydraulics(&geo_b, r.ws_b.min(b.low_chord), units).a;
        near(r.opening_area, want_area, 1e-9 * want_area.max(1.0), &format!("{name}: opening area"));
        n += 1;
    }
    assert!(n >= 10, "cases: {n}");
    assert!(modes.contains("low") && modes.contains("pressure") && modes.contains("weir"), "modes: {modes:?}");
}

#[test]
fn bridge_energy_balance_closes_on_a_low_flow() {
    let (sc, _) = fixture();
    let s = sc["bridgeUpstream"]
        .as_array()
        .and_then(|a| a.iter().find(|c| c["name"].as_str() == Some("low-more-flow")))
        .expect("low-more-flow case");
    let sec_d = section_of(&s["secD"], "m");
    let sec_u = section_of(&s["secU"], "m");
    let b = bridge_of(&s["b"], "m");
    let q = s["q"].as_f64().unwrap_or(f64::NAN);
    let ws_d = s["wsD"].as_f64().unwrap_or(f64::NAN);
    let r = bridge_upstream(&b, &sec_d, &sec_u, q, ws_d, "m");
    assert_eq!(r.mode, "low");
    let geo_u = geometry(&sec_u);
    let geo_b = geometry(&opening_section(&sec_d, &b));
    let (sb, vhb) = state_by_hand(&geo_b, r.ws_b, q, "m");
    let e_b = r.ws_b + vhb;
    let lu = (sec_u.rs - b.rs).max(1e-6);
    let crit_u = critical_ws(&geo_u, q, "m");
    if r.ws_u > crit_u + 1e-6 {
        let (s_u, vh_u) = state_by_hand(&geo_u, r.ws_u, q, "m");
        let sf = cc_civil::js::pow(q / (0.5 * (s_u.k + sb.k)), 2.0);
        let residual = r.ws_u + vh_u - (e_b + lu * sf + b.cc * (vhb - vh_u).max(0.0));
        assert!(residual.abs() < 1e-4, "low-more-flow: upstream energy residual {residual}");
    }
    let (s_u, vh_u) = state_by_hand(&geo_u, r.ws_u, q, "m");
    near(r.egl, r.ws_u + vh_u, 1e-9, "egl");
}

#[test]
fn structures_carry_the_water_surface_up() {
    let (sc, or) = fixture();
    let mut n = 0;
    let mut two = 0;
    for (s, _) in pairs(&sc, &or, "solveStructures") {
        let name = s["name"].as_str().unwrap_or("");
        let m = model_of(&s["model"]);
        let res = solve_structures(&m);
        let sorted: Vec<&Structure> = {
            let mut v: Vec<&Structure> = m.structures.iter().collect();
            v.sort_by(|a, b| {
                let rs = |x: &Structure| match x {
                    Structure::Culvert(c) => c.rs,
                    Structure::Bridge(b) => b.rs,
                };
                rs(a).partial_cmp(&rs(b)).unwrap_or(std::cmp::Ordering::Equal)
            });
            v
        };
        if name == "place-low" || name == "place-high" || name == "place-eq" || name == "place-and-valid" {
            assert!(res.issues.iter().any(|i| i.code == "structplace"), "{name}: structplace issue");
        }
        if name == "reach" || name == "adjacent" {
            assert!(res.issues.iter().any(|i| i.code == "structreach"), "{name}: structreach issue");
            assert!(res.profiles.is_empty(), "{name}: no profiles after a bad reach");
            continue;
        }
        if name == "super-issue" || name == "mixed-issue" {
            assert!(res.issues.iter().any(|i| i.code == "structsub"), "{name}: structsub issue");
        }
        if !res.issues.is_empty() {
            continue;
        }
        assert_eq!(res.profiles.len(), m.profiles.len(), "{name}: a profile each");
        assert_eq!(res.units, if m.units == "ft" { "ft" } else { "m" }, "{name}: units");
        let secs = ordered(&m);
        for (pi, p) in res.profiles.iter().enumerate() {
            assert_eq!(p.name, m.profiles[pi].name, "{name}: profile name");
            assert_eq!(p.regime, "sub", "{name}: regime");
            assert_eq!(p.rows.len(), secs.len(), "{name}: every section solved once");
            assert_eq!(p.structures.len(), sorted.len(), "{name}: a structure record each");
            for (info, st) in p.structures.iter().zip(&sorted) {
                match st {
                    Structure::Culvert(c) => {
                        assert_eq!(info.kind, "culvert", "{name}: kind");
                        assert_eq!(info.id, c.id, "{name}: id");
                        near(info.rs, c.rs, 1e-12, &format!("{name}: rs"));
                        let tw = (info.tw - c.inv_down).max(0.0);
                        let r = culvert_headwater(c, info.q, tw, res.units);
                        near(info.hw_wse, c.inv_up + r.hw, 1e-9 * info.hw_wse.abs().max(1.0), &format!("{name}: culvert hwWse"));
                        assert_eq!(info.control, r.control, "{name}: culvert control");
                        near(info.q_culvert, r.q_culvert, 1e-7 * r.q_culvert.max(1.0), &format!("{name}: qCulvert"));
                        near(info.q_road, r.q_road, 1e-7 * r.q_road.max(1.0), &format!("{name}: qRoad"));
                        near(info.v, r.v, 1e-7 * r.v.max(1.0), &format!("{name}: v"));
                        near(info.dc, r.dc, 1e-7 * r.dc.max(1.0), &format!("{name}: dc"));
                        assert_eq!(info.flags, r.flags, "{name}: flags");
                    }
                    Structure::Bridge(b) => {
                        assert_eq!(info.kind, "bridge", "{name}: kind");
                        assert_eq!(info.id, b.id, "{name}: id");
                        // the sections just below and above the structure
                        let mut d: Option<usize> = None;
                        for (i, sec) in secs.iter().enumerate() {
                            if sec.rs < b.rs {
                                d = Some(i);
                            }
                        }
                        let d = d.expect("below section");
                        let r = bridge_upstream(b, secs[d], secs[d + 1], info.q, info.tw, res.units);
                        near(info.hw_wse, r.ws_u, 1e-9 * info.hw_wse.abs().max(1.0), &format!("{name}: bridge wsU"));
                        assert_eq!(info.control, r.mode, "{name}: bridge mode");
                        near(info.q_culvert, r.q_press, 1e-7 * r.q_press.max(1.0), &format!("{name}: qPress"));
                        near(info.q_road, r.q_weir, 1e-7 * r.q_weir.max(1.0), &format!("{name}: qWeir"));
                        assert_eq!(info.v, 0.0, "{name}: bridge v");
                        near(info.dc, r.ws_b, 1e-7 * r.ws_b.max(1.0), &format!("{name}: wsB"));
                        assert_eq!(info.flags, r.flags, "{name}: flags");
                    }
                }
            }
            if p.structures.len() == 2 {
                two += 1;
                assert_eq!(p.structures[0].id, "c1", "{name}: sorted first");
                assert_eq!(p.structures[1].id, "b1", "{name}: sorted second");
            }
        }
        if name == "culvert-inlet" {
            let p = &res.profiles[0];
            assert_eq!(p.structures.len(), 1);
            assert_eq!(p.structures[0].control, "inlet");
            near(p.rows[2].wse, p.structures[0].hw_wse, 1e-12, "culvert-inlet: upstream row carries hwWse");
            // the downstream reach starts from the profile's downstream boundary
            near(p.rows[0].wse, 10.5, 1e-12, "culvert-inlet: downstream boundary");
        }
        n += 1;
    }
    assert!(n >= 10, "valid cases: {n}");
    assert!(two >= 2, "two-structure profiles: {two}");
}

#[test]
fn network_flows_add_and_surfaces_carry_up() {
    let (sc, or) = fixture();
    let get = |key: &str, name: &str| -> Value {
        let ss = sc[key].as_array().unwrap();
        let oo = or[key].as_array().unwrap();
        let i = ss.iter().position(|c| c["name"].as_str() == Some(name)).expect("case");
        oo[i]["out"].clone()
    };
    // Y junction: the root carries the sum of the reaches that join it
    let o = get("solveNetwork", "y-junction");
    let mut reaches = Vec::new();
    let s = sc["solveNetwork"].as_array().unwrap().iter().find(|c| c["name"].as_str() == Some("y-junction")).unwrap();
    for r in s["net"]["reaches"].as_array().unwrap() {
        reaches.push(NetworkReach {
            id: r["id"].as_str().unwrap().to_string(),
            model: model_of(&r["model"]),
            to: r["to"].as_str().map(str::to_string),
        });
    }
    let solved = solve_network(&Network { reaches });
    assert_eq!(solved.order, vec!["rR", "rA", "rB"], "root first, then the joining reaches");
    assert_eq!(solved.junctions.len(), 1);
    let j = &solved.junctions[0];
    assert_eq!(j.into, "rR");
    assert_eq!(j.ups, vec!["rA", "rB"]);
    let jp = &j.profiles[0];
    assert_eq!(jp.q, 25.0, "10 + 15");
    assert_eq!(jp.parts, vec![10.0, 15.0], "each joining reach's flow");
    assert!((jp.parts.iter().sum::<f64>() - jp.q).abs() < 1e-12, "parts add to q");
    let root = solved.reach("rR").expect("root solved");
    assert!(root.profiles[0].rows.iter().all(|r| r.q == 25.0), "root rows carry the summed flow");
    near(jp.wse, root.profiles[0].rows.last().unwrap().wse, 1e-12, "junction wse is the root's head");
    assert_eq!(solved.reach("rA").expect("rA").profiles[0].rows[0].q, 10.0);
    assert_eq!(solved.reach("rB").expect("rB").profiles[0].rows[0].q, 15.0);
    // the oracle agrees
    same(&solved.j(), &o, "y-junction independent");

    // chain: each reach passes its head to the one below it
    let chain = get("solveNetwork", "chain");
    assert_eq!(chain["order"], json!(["rR", "rB", "rA"]));
    assert_eq!(chain["junctions"].as_array().unwrap().len(), 2);
    assert_eq!(chain["junctions"][0]["into"], "rR");
    assert_eq!(chain["junctions"][0]["ups"], json!(["rB"]));
    assert_eq!(chain["junctions"][1]["into"], "rB");
    assert_eq!(chain["junctions"][1]["ups"], json!(["rA"]));
    for id in ["rR", "rB", "rA"] {
        let rows = chain["reaches"][id]["profiles"][0]["rows"].as_array().unwrap();
        assert!(rows.iter().all(|r| r["q"].as_f64() == Some(10.0)), "chain/{id}: all carry 10");
    }

    // changes: a reach that joins others drops its own changes; a leaf keeps them
    let changes = get("solveNetwork", "changes");
    let root_rows = changes["reaches"]["rR"]["profiles"][0]["rows"].as_array().unwrap();
    assert!(root_rows.iter().all(|r| r["q"].as_f64() == Some(10.0)), "root changes cleared, q = head sum");
    let leaf_rows = changes["reaches"]["rA"]["profiles"][0]["rows"].as_array().unwrap();
    let qs: Vec<f64> = leaf_rows.iter().map(|r| r["q"].as_f64().unwrap()).collect();
    assert_eq!(qs, vec![4.0, 4.0, 10.0], "leaf keeps its change downstream of rs 120");

    // networkOf: a tree group, ids in the set's insertion order, to = null at the outlet
    let nf_s = sc["networkOf"].as_array().unwrap().iter().find(|c| c["name"].as_str() == Some("group-root")).unwrap();
    let rivers: Vec<River> = nf_s["rivers"].as_array().unwrap().iter().map(model_of).collect();
    let nf = network_of(&rivers, "rR").expect("group");
    assert_eq!(nf.ids, vec!["rR", "rA", "rB", "rC"]);
    let to: Vec<(&str, Option<&str>)> = nf.reaches.iter().map(|r| (r.id.as_str(), r.to.as_deref())).collect();
    assert_eq!(to, vec![("rR", None), ("rA", Some("rR")), ("rB", Some("rR")), ("rC", Some("rA"))]);
    assert!(nf.issues.is_empty());
    let leaf_nf = network_of(&rivers, "rC").expect("group from a leaf");
    assert_eq!(leaf_nf.ids, vec!["rC", "rA", "rR", "rB"], "set insertion order from a leaf");
    // flows add through the tree: rA has rC joining it, so rA carries rC's 8 (not its own 10)
    let solved = solve_network(&nf.network());
    assert_eq!(solved.order.len(), 4);
    let root = solved.reach("rR").expect("root");
    let jq = &solved.junctions[0];
    assert_eq!(jq.into, "rR");
    assert_eq!(jq.ups, vec!["rA", "rB"]);
    assert_eq!(jq.profiles[0].parts, vec![8.0, 15.0], "rA carries rC's flow");
    assert_eq!(jq.profiles[0].q, 23.0);
    assert!(root.profiles[0].rows.iter().all(|r| r.q == 23.0), "root carries 8 + 15");
    let a = solved.reach("rA").expect("rA");
    assert!(a.profiles[0].rows.iter().all(|r| r.q == 8.0), "rA carries rC's flow");
}

#[test]
fn network_issues_are_reported() {
    let (sc, or) = fixture();
    let run = |name: &str| -> NetworkSolved {
        let s = sc["solveNetwork"].as_array().unwrap().iter().find(|c| c["name"].as_str() == Some(name)).unwrap();
        let mut reaches = Vec::new();
        for r in s["net"]["reaches"].as_array().unwrap() {
            reaches.push(NetworkReach {
                id: r["id"].as_str().unwrap().to_string(),
                model: model_of(&r["model"]),
                to: r["to"].as_str().map(str::to_string),
            });
        }
        solve_network(&Network { reaches })
    };
    let two = run("two-outlets");
    assert!(two.order.is_empty() && two.reaches.is_empty() && two.junctions.is_empty());
    assert_eq!(two.issues.len(), 1);
    assert_eq!(two.issues[0].code, "oneoutlet");
    assert_eq!(two.issues[0].id, None);

    let missing = run("join-missing");
    assert!(missing.order.is_empty());
    assert_eq!(missing.issues.len(), 1);
    assert_eq!(missing.issues[0].code, "joinmissing");
    assert_eq!(missing.issues[0].id.as_deref(), Some("rA"));

    let cycle = run("cycle");
    assert!(cycle.order.is_empty());
    let codes: Vec<&str> = cycle.issues.iter().map(|i| i.code).collect();
    assert_eq!(codes, vec!["oneoutlet", "joincycle"]);
    assert_eq!(cycle.issues[1].id.as_deref(), Some("rA"));

    // the oracle agrees on the issues
    let list = sc["solveNetwork"].as_array().unwrap();
    for name in ["two-outlets", "join-missing", "cycle"] {
        let i = list.iter().position(|c| c["name"].as_str() == Some(name)).unwrap();
        let want = &or["solveNetwork"][i]["out"];
        same(&run(name).j(), want, &format!("issues/{name}"));
    }
}
