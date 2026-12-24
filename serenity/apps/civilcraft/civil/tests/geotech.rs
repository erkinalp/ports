//! geotech.js (0.8 EG.9) against the 0.16.0 JS module run under Node (fixtures/geotech/oracle.json holds the
//! oracle's JSON and SVG output): USCS soils and typical values, boring clean-up (boring / pit / probe), rows and
//! SVGs, the soil profile between borings (sectionProfile / stackAt / projectToLine / profileSvg), the
//! investigation plan, SPT corrections, slope stability (Bishop simplified and ordinary slices, critical-circle
//! search) and settlement (stress, consolidation / immediate, time).

use cc_civil::geotech::*;
use cc_civil::js::J;
use cc_civil::project::js_stringify;
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/geotech/oracle.json")).expect("oracle fixture")
}

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{m}: {a} vs {b}");
}

fn near_same(got: &Value, want: &Value, tol: f64, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            near(x, y, tol, path);
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                near_same(x, y, tol, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let ka: Vec<&String> = a.keys().collect();
            let kb: Vec<&String> = b.keys().collect();
            assert_eq!(ka, kb, "{path}: keys / order");
            for (k, v) in a {
                near_same(v, &b[k], tol, &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

fn l2() -> Value {
    json!([{ "from": 0, "to": 1.5, "soil": "FILL" }, { "from": 1.5, "to": 3, "soil": "CL" }])
}

fn b_tp_pr(f: &Value) -> (Value, Value, Value) {
    let b = clean_boring(Some(&json!({ "id": "b1", "name": "B-1", "x": 0, "y": 0, "z": 100, "layers": l2() })), "m").expect("B");
    let tp = clean_boring(
        Some(&json!({ "id": "p1", "name": "TP-1", "kind": "pit", "x": 20, "y": 10, "z": 99, "length": 3, "width": 1, "layers": l2() })),
        "m",
    )
    .expect("TP");
    let pr = clean_boring(
        Some(&json!({ "id": "r1", "name": "P-1", "kind": "probe", "x": 10, "y": -5, "z": 99.5,
            "readings": [{ "d": 2, "v": 22 }, { "d": 0.5, "v": 4 }, { "d": 1, "v": 9 }, { "d": 1.5, "v": 15 }],
            "readingUnit": "MPa" })),
        "m",
    )
    .expect("PR");
    same(&b, &f["B"], "B");
    same(&tp, &f["TP"], "TP");
    same(&pr, &f["PR"], "PR");
    (b, tp, pr)
}

#[test]
fn soils_and_typical_values() {
    let f = fixture();
    let soils: Vec<Value> = SOILS.iter().map(J::j).collect();
    same(&Value::Array(soils), &f["soils"], "SOILS");
    assert_eq!(SOILS.len(), 17);
    assert_eq!(soil_info("FILL").map(|s| s.kind), Some("fill"));
    assert!(soil_info("zz").is_none());
    let info: Vec<Value> = ["cl", "zz", "rock"].iter().map(|c| soil_info(c).map_or(Value::Null, |s| s.j())).collect();
    same(&Value::Array(info), &f["soilInfo"], "soilInfo");
    for t in f["typical"].as_array().unwrap() {
        let code = t["c"].as_str().unwrap();
        same(&typical_soil(code).j(), &t["v"], &format!("typicalSoils {code}"));
    }
}

#[test]
fn boring_clean_up_and_rows() {
    let f = fixture();
    // the reference test's messy input: a gap, an overlap, a dropped layer and an unknown soil code
    let raw = json!({ "x": 0, "y": 0, "z": 100, "water": 3, "layers": [
        { "from": 0, "to": 2, "soil": "FILL" }, { "from": 2.5, "to": 6, "soil": "cl" }, { "from": 5, "to": 9, "soil": "SP" },
        { "from": 8, "to": 7 }, { "from": 0, "to": 1, "soil": "zz" } ] });
    let b = clean_boring(Some(&raw), "m").expect("clean");
    same(&b, &f["cleanRef"], "cleanRef");
    same(&boring_rows(&b), &f["rowsRef"], "rowsRef");
    let layers = b["layers"].as_array().unwrap();
    assert!(layers.len() >= 3, "layers kept");
    for i in 1..layers.len() {
        near(layers[i]["from"].as_f64().unwrap(), layers[i - 1]["to"].as_f64().unwrap(), 1e-9, "layers end to end");
    }
    assert!(clean_boring(Some(&json!({ "x": "a", "y": 1 })), "m").is_none(), "bad boring refused");
    assert!(clean_boring(None, "m").is_none());
    assert!(boring_svg(&b, None).starts_with("<svg"), "log svg");

    let _ = b_tp_pr(&f);
    // pits keep length, width and layers; a boring takes no pit size; a probe has no layers
    let pit_neg = clean_boring(Some(&json!({ "x": 1, "y": 1, "kind": "pit", "length": -2, "width": "x" })), "m").unwrap();
    same(&pit_neg, &f["pitNeg"], "pitNeg");
    let boring_len = clean_boring(Some(&json!({ "x": 1, "y": 1, "length": 3, "layers": l2() })), "m").unwrap();
    same(&boring_len, &f["boringLen"], "boringLen");
    let weird = clean_boring(Some(&json!({ "x": 1, "y": 1, "kind": "weird" })), "m").unwrap();
    same(&weird, &f["weirdKind"], "weirdKind");
    assert!(f["badBoring"].is_null() && clean_boring(Some(&json!({ "x": "a", "y": 1 })), "m").is_none());
    // a probe's invalid readings are dropped; at most 2,000 readings; the unit is cut to 20 characters
    let pr_bad = clean_boring(
        Some(&json!({ "x": 1, "y": 1, "kind": "probe", "readings": [{ "d": "a", "v": 1 }, { "d": -1, "v": 2 }, { "d": 1, "v": "b" }, { "d": 1, "v": 3 }] })),
        "m",
    )
    .unwrap();
    same(&pr_bad, &f["probeNoReadings"], "probeNoReadings");
    let readings: Vec<Value> = (0..2500).map(|i| json!({ "d": i as f64 / 10.0, "v": i })).collect();
    let big =
        clean_boring(Some(&json!({ "x": 1, "y": 1, "kind": "probe", "readings": readings, "readingUnit": "x".repeat(40) })), "m").unwrap();
    assert_eq!(big["readings"].as_array().unwrap().len(), 2000, "at most 2,000 readings");
    assert_eq!(big["readingUnit"].as_str().unwrap().len(), 20, "reading unit at most 20 characters");
    // clean is stable: cleaning a cleaned boring/pit returns it unchanged
    let (b_fix, _tp_fix, pr_fix) = {
        let (b1, tp1, pr1) = b_tp_pr(&f);
        (b1, tp1, pr1)
    };
    let tp_fix = clean_boring(
        Some(&json!({ "id": "p1", "name": "TP-1", "kind": "pit", "x": 20, "y": 10, "z": 99, "length": 3, "width": 1, "layers": l2() })),
        "m",
    )
    .unwrap();
    same(&clean_boring(Some(&pr_fix), "m").unwrap(), &pr_fix, "clean is stable (probe)");
    same(&clean_boring(Some(&tp_fix), "m").unwrap(), &tp_fix, "clean is stable (pit)");
    same(&clean_boring(Some(&b_fix), "m").unwrap(), &b_fix, "clean is stable (boring)");
    // units: anything other than "ft" is stored as "m"
    let ft = clean_boring(Some(&json!({ "x": 0, "y": 0 })), "ft").unwrap();
    assert_eq!(ft["units"], "ft");
    assert_eq!(point_kind(None), "boring");
    assert_eq!(point_kind(Some(&tp_fix)), "pit");
    assert_eq!(point_kind(Some(&pr_fix)), "probe");
}

#[test]
fn boring_logs_and_investigation_plan_svgs() {
    let f = fixture();
    let (b, tp, pr) = b_tp_pr(&f);
    assert_eq!(boring_svg(&b, None), f["svgB"].as_str().unwrap(), "boring log svg");
    assert_eq!(boring_svg(&tp, None), f["svgTP"].as_str().unwrap(), "pit log svg");
    assert_eq!(boring_svg(&pr, Some(&json!({ "units": "m" }))), f["svgPR"].as_str().unwrap(), "probe log svg");
    let pr_empty = clean_boring(Some(&json!({ "x": 0, "y": 0, "kind": "probe" })), "m").unwrap();
    assert_eq!(boring_svg(&pr_empty, None), f["svgBProbeEmpty"].as_str().unwrap(), "empty probe svg");
    // the reference test's shape checks
    let s_tp = boring_svg(&tp, None);
    let s_b = boring_svg(&b, None);
    let s_pr = boring_svg(&pr, Some(&json!({ "units": "m" })));
    assert!(s_tp.contains("data-pit-wall") && s_tp.contains("data-kind=\"pit\"") && s_tp.matches("<rect ").count() == 2);
    assert!(!s_b.contains("data-pit-wall") && s_b.matches("<rect ").count() == 2);
    assert!(
        s_pr.contains("data-kind=\"probe\"")
            && s_pr.matches("data-reading=").count() == 4
            && s_pr.contains("(MPa)")
            && !s_pr.contains("FILL")
            && !s_pr.contains("USCS")
    );
    let outline = json!([{ "x": -10, "y": -10 }, { "x": 40, "y": -10 }, { "x": 40, "y": 30 }, { "x": -10, "y": 30 }]);
    let plan = investigation_plan_svg(&[b.clone(), tp.clone(), pr.clone()], Some(&json!({ "units": "m", "outline": outline })));
    assert_eq!(plan, f["plan"].as_str().unwrap(), "plan svg");
    assert!(
        plan.starts_with("<svg")
            && plan.contains("data-outline")
            && plan.contains("data-north")
            && plan.contains("data-scalebar")
            && plan.contains("data-legend")
    );
    assert!(["B-1", "TP-1", "P-1"].iter().all(|n| plan.contains(&format!("data-point=\"{n}\""))));
    assert!(["boring", "pit", "probe"].iter().all(|k| plan.contains(&format!("data-kind=\"{k}\""))));
    assert!(plan.contains("<rect") && plan.contains("<circle") && plan.contains(" L"));
    assert_eq!(investigation_plan_svg(&[b.clone()], None), f["planOne"].as_str().unwrap(), "plan one");
    assert_eq!(investigation_plan_svg(&[], None), f["planNone"].as_str().unwrap(), "plan none");
    assert!(investigation_plan_svg(&[b], None).starts_with("<svg"));
    // custom labels (fallback words in the JS are overridden by the options)
    let s = boring_svg(
        &tp,
        Some(
            &json!({ "scale": 12, "units": "ft", "labels": { "depth": "Prof.", "pit": "Fosse", "soil": "Sol", "uscs": { "CL": "argile" } } }),
        ),
    );
    assert!(s.contains("Prof. (ft)"), "custom depth label");
    assert!(s.contains("Fosse 3 × 1"), "custom pit label and size");
    assert!(s.contains("argile"), "uscs description fallback");
}

#[test]
fn section_profile_stack_and_profile_svg() {
    let f = fixture();
    let b0 = clean_boring(
        Some(&json!({ "id": "b0", "name": "B0", "x": 0, "y": 0, "z": 100, "layers": [
            { "from": 0, "to": 2, "soil": "FILL" }, { "from": 2, "to": 8, "soil": "CL", "unit": "clay" }, { "from": 8, "to": 12, "soil": "SP", "unit": "sand" } ] })),
        "m",
    )
    .unwrap();
    let b20 = clean_boring(
        Some(&json!({ "id": "b20", "name": "B20", "x": 20, "y": 0, "z": 98, "layers": [
            { "from": 0, "to": 4, "soil": "CL", "unit": "clay" }, { "from": 4, "to": 12, "soil": "SP", "unit": "sand" } ] })),
        "m",
    )
    .unwrap();
    same(&b0, &f["cleanB0"], "cleanB0");
    same(&b20, &f["cleanB20"], "cleanB20");
    let line = json!([{ "x": -5, "y": 0 }, { "x": 30, "y": 0 }]);
    let pr = section_profile(&[b0.clone(), b20.clone()], &line, None);
    same(&pr, &f["profile"], "sectionProfile");
    near(pr["borings"][0]["sta"].as_f64().unwrap(), 5.0, 1e-9, "station of B0");
    near(pr["borings"][1]["sta"].as_f64().unwrap(), 25.0, 1e-9, "station of B20");
    let st15 = stack_at(&pr, 15.0);
    let clay = st15.as_array().unwrap().iter().find(|s| s["unit"] == "clay").expect("clay at 15");
    near(clay["top"].as_f64().unwrap(), 98.0, 1e-6, "clay top interpolates");
    near(clay["bottom"].as_f64().unwrap(), 93.0, 1e-6, "clay bottom interpolates");
    assert!(stack_at(&pr, 5.0).as_array().unwrap().iter().any(|s| s["unit"] == "FILL"), "fill at B0");
    assert!(!stack_at(&pr, 25.0).as_array().unwrap().iter().any(|s| s["unit"] == "FILL"), "fill pinched out at B20");
    same(&st15, &f["stack15"], "stackAt 15");
    same(&stack_at(&pr, 5.0), &f["stack5"], "stackAt 5");
    same(&stack_at(&pr, 25.0), &f["stack25"], "stackAt 25");
    same(&project_to_line(&line, &json!({ "x": 10, "y": 4 })).unwrap(), &f["project"], "projectToLine");
    assert_eq!(profile_svg(&pr, None), f["profileSvg"].as_str().unwrap(), "profile svg");
    assert!(profile_svg(&pr, None).contains("<path"));

    // MW.401: pits make columns, probes are ticks
    let (b, tp, prb) = b_tp_pr(&f);
    let pf = section_profile(&[b.clone(), tp.clone(), prb.clone()], &line, Some(&json!({ "width": 20 })));
    same(&pf, &f["pf"], "profiles with pit and probe");
    assert_eq!(pf["borings"].as_array().unwrap().len(), 2, "pit is a column");
    assert_eq!(pf["borings"][1]["kind"], "pit");
    assert_eq!(pf["probes"].as_array().unwrap().len(), 1);
    assert_eq!(pf["probes"][0]["name"], "P-1");
    near(pf["probes"][0]["sta"].as_f64().unwrap(), 15.0, 1e-9, "probe station");
    assert!(!stack_at(&pf, 15.0).as_array().unwrap().is_empty());
    assert_eq!(profile_svg(&pf, None), f["pfSvg"].as_str().unwrap(), "profile svg with pit/probe");
    assert!(profile_svg(&pf, None).contains("data-probe-tick"));
    same(&stack_at(&pf, 15.0), &f["pfStack15"], "stackAt 15 with pit/probe");
    let only_probe = section_profile(&[prb], &line, None);
    same(&only_probe, &f["pfProbeOnly"], "only a probe: no columns");
    assert_eq!(only_probe["borings"].as_array().unwrap().len(), 0);
    assert_eq!(only_probe["problems"][0]["code"], "geo.profile.none");
    // the plan's outline can be omitted; a missing profile's svg is the empty box with the title
    let empty_profile = section_profile(&[], &line, None);
    assert!(profile_svg(&empty_profile, Some(&json!({ "title": "none" }))).contains(">none</text>"));
}

#[test]
fn spt_settlement_and_time() {
    let f = fixture();
    let spt = json!([
        spt_correct(20.0, Some(&json!({ "er": 72, "sigma": 50 }))),
        spt_correct(10.0, None),
        spt_correct(10.0, Some(&json!({ "er": 45, "cb": 0.8, "cs": 0.9, "cr": 0.85, "sigma": 20 })))
    ]);
    near_same(&spt, &f["spt"], 1e-12, "sptCorrect");
    near(spt[0]["n60"].as_f64().unwrap(), 24.0, 1e-9, "N60");
    near(spt[0]["cn"].as_f64().unwrap(), (101.325f64 / 50.0).sqrt(), 1e-9, "CN");

    let influence = json!([
        influence_corner(1.0, 1.0, 1.0),
        influence_corner(1e6, 1e6, 1.0),
        influence_corner(0.5, 0.5, 1.0),
        influence_corner(2.0, 3.0, 4.0)
    ]);
    near_same(&influence, &f["influence"], 1e-12, "influenceCorner");
    near(influence[0].as_f64().unwrap(), 0.1752, 2e-4, "Newmark I(m=1,n=1)");
    near(influence_corner(1e6, 1e6, 1.0), 0.25, 1e-4, "I -> 0.25 for a huge area");
    near(influence_corner(0.5, 0.5, 1.0), 0.0840, 2e-4, "I(0.5,0.5) Das table");
    let sr = json!([
        stress_rect(100.0, 2.0, 2.0, 0.0001, "centre"),
        stress_rect(100.0, 2.0, 3.0, 5.0, "corner"),
        stress_rect(100.0, 2.0, 3.0, 5.0, "centre")
    ]);
    near_same(&sr, &f["stressRect"], 1e-12, "stressRect");
    near(sr[0].as_f64().unwrap(), 100.0, 5e-3, "centre stress at the base = q");
    near(stress_2to1(100.0, 2.0, 2.0, 2.0), 25.0, 1e-9, "2:1 spread");
    near(stress_2to1(100.0, 2.0, 2.0, 2.0), f["stress2to1"].as_f64().unwrap(), 1e-12, "2:1 spread vs oracle");
    let elastic = json!([
        elastic_corner(1.0, 1.0, 1.0, 1.0, 0.0),
        elastic_centre(1.0, 1.0, 1.0, 1.0, 0.0),
        elastic_corner(150.0, 3.0, 5.0, 5000.0, 0.3)
    ]);
    near_same(&elastic, &f["elastic"], 1e-12, "elastic settlement");
    near(elastic[0].as_f64().unwrap(), 0.5611, 2e-4, "flexible square corner Iw = 0.561");
    near(elastic[1].as_f64().unwrap(), 1.1222, 4e-4, "flexible square centre Iw = 1.122");
    let degree =
        json!([degree_of_consolidation(0.197), degree_of_consolidation(0.848), degree_of_consolidation(0.0), degree_of_consolidation(1.5)]);
    near_same(&degree, &f["degree"], 1e-12, "degreeOfConsolidation");
    near(degree[0].as_f64().unwrap(), 0.5, 2e-3, "Tv 0.197 -> 50 %");
    near(degree[1].as_f64().unwrap(), 0.9, 2e-3, "Tv 0.848 -> 90 %");
    let tf = json!([time_factor(0.5), time_factor(0.9), time_factor(0.3), time_factor(0.0)]);
    near_same(&tf, &Value::Array(f["timeFactor"].as_array().unwrap()[..4].to_vec()), 1e-9, "timeFactor");
    assert_eq!(time_factor(1.0), f64::INFINITY, "U = 1 is an infinite time factor");
    near(time_factor(0.5), 0.197, 1e-3, "U 50 % -> Tv");
    near(time_for(0.9, 2.0, 1.0), 0.848 * 4.0, 5e-3, "time for 90 %");
    near(time_for(0.9, 2.0, 1.0), f["timeFor"].as_f64().unwrap(), 1e-9, "timeFor vs oracle");
    near_same(&time_curve(0.1056, 2.0, 1.0, 4.0, Some(8.0)), &f["timeCurve"], 1e-9, "timeCurve");
    near(secondary(0.02, 3.0, 0.9, 10.0, 100.0), (0.02 * 3.0) / 1.9, 1e-9, "secondary per log cycle");
    near(secondary(0.02, 3.0, 0.9, 10.0, 100.0), f["secondary"].as_f64().unwrap(), 1e-12, "secondary vs oracle");

    let set_nc = settlement(&json!({
        "layers": [{ "top": 0, "bottom": -4, "gamma": 17, "cc": 0.3, "cs": 0.06, "e0": 1 }],
        "load": { "q": 50, "B": 1e6, "L": 1e6, "depth": 0, "method": "boussinesq" }, "ground": 0, "step": 4
    }));
    near_same(&set_nc, &f["setNC"], 1e-12, "setNC");
    let s0: f64 = 17.0 * 2.0;
    let hand = (0.3 * 4.0) / 2.0 * ((s0 + 50.0) / s0).log10();
    near(set_nc["consolidation"].as_f64().unwrap(), hand, 1e-2, "NC consolidation settlement by hand");
    near(set_nc["consolidation"].as_f64().unwrap(), f["setNC"]["consolidation"].as_f64().unwrap(), 1e-12, "NC settlement vs oracle");
    let set_oc = settlement(&json!({
        "layers": [{ "top": 0, "bottom": -2, "gamma": 18, "cc": 0.4, "cs": 0.05, "e0": 0.8, "sigmaC": 300 }],
        "load": { "q": 40, "B": 1e6, "L": 1e6, "depth": 0, "method": "boussinesq" }, "ground": 0, "step": 2
    }));
    near_same(&set_oc, &f["setOC"], 1e-12, "setOC");
    near(set_oc["consolidation"].as_f64().unwrap(), (0.05 * 2.0) / 1.8 * (58.0f64 / 18.0).log10(), 1e-9, "OC clay below sigma_c uses Cs");
    let set_mix = settlement(&json!({
        "layers": [
            { "top": 2, "bottom": -3, "gamma": 18, "gammaSat": 20, "cc": 0.35, "cs": 0.07, "e0": 0.9, "sigmaC": 80, "cv": 0.5 },
            { "top": -3, "bottom": -8, "gamma": 20, "gammaSat": 21, "es": 8000, "nu": 0.3 } ],
        "load": { "q": 80, "B": 3, "L": 4, "depth": 2, "at": "centre", "method": "boussinesq" }, "water": 0, "ground": 2, "step": 1
    }));
    near_same(&set_mix, &f["setMix"], 1e-12, "setMix");
    let set_mix21 = settlement(&json!({
        "layers": [
            { "top": 2, "bottom": -3, "gamma": 18, "gammaSat": 20, "cc": 0.35, "cs": 0.07, "e0": 0.9, "sigmaC": 80, "cv": 0.5 },
            { "top": -3, "bottom": -8, "gamma": 20, "gammaSat": 21, "es": 8000, "nu": 0.3 } ],
        "load": { "q": 80, "B": 3, "L": 4, "depth": 2, "at": "corner", "method": "2:1" }, "water": null, "ground": 2, "step": 2
    }));
    near_same(&set_mix21, &f["setMix21"], 1e-12, "setMix21");
    assert_eq!(set_mix["rows"].as_array().unwrap().len(), 10);
    assert_eq!(set_mix21["rows"].as_array().unwrap().len(), 6);
    assert!(set_mix["immediate"].as_f64().unwrap() > 0.0 && set_mix["consolidation"].as_f64().unwrap() > 0.0);
    let checks = json!([
        check_settlement(&json!({ "total": 0.03 }), None),
        check_settlement(&json!({ "total": 0.02 }), None),
        check_settlement(&json!({ "total": 0.02, "differential": 0.015 }), Some(&json!({ "total": 0, "differential": 0.01 }))),
        check_slope(1.4, None),
        check_slope(1.4, Some(&json!({ "target": 1.3 }))),
        check_slope(1.6, None)
    ]);
    same(&checks, &f["checks"], "checks");
    same(&FS_TARGETS.j(), &f["fsTargets"], "FS_TARGETS");
}

fn vcut_geom() -> Value {
    json!({ "ground": [{ "x": -60, "z": 10 }, { "x": 0, "z": 10 }, { "x": 0, "z": 0 }, { "x": 60, "z": 0 }],
        "layers": [{ "top": 10, "gamma": 18, "cu": 40, "c": 0, "phi": 0 }], "water": null, "floor": -40 })
}

fn slope_geom(beta: f64, h: f64, cu: f64, gamma: f64) -> Value {
    let run = h / (beta * std::f64::consts::PI / 180.0).tan();
    json!({ "ground": [{ "x": -60, "z": h }, { "x": 0, "z": h }, { "x": run, "z": 0 }, { "x": run + 80.0, "z": 0 }],
        "layers": [{ "top": h, "gamma": gamma, "cu": cu, "c": 0, "phi": 0 }], "water": null, "floor": -3.0 * h })
}

#[test]
fn slope_stability_bishop_and_ordinary_slices() {
    let f = fixture();
    let g = vcut_geom();
    let circle = json!({ "xc": 0, "zc": 10, "R": 10 });
    let hand = (3.0 * std::f64::consts::PI * 40.0) / (2.0 * 18.0 * 10.0);
    let r = bishop(&g, &circle, Some(&json!({ "slices": 400 })));
    near(r["fs"].as_f64().unwrap() / hand, 1.0, 0.005, "vertical cut, quarter circle");
    near(r["fs"].as_f64().unwrap(), f["vcut"]["fs"].as_f64().unwrap(), 1e-9, "vertical cut vs oracle");
    // the JS result shape and values (Bishop and ordinary)
    near_same(&bishop(&g, &circle, Some(&json!({ "slices": 20 }))), &f["bishopSmall"], 1e-11, "bishopSmall");
    near_same(&bishop(&g, &circle, Some(&json!({ "method": "ordinary", "slices": 20 }))), &f["bishopOrd"], 1e-11, "bishopOrd");
    same(&bishop(&g, &json!({ "xc": 100, "zc": 10, "R": 5 }), Some(&json!({}))), &f["bishopNoCut"], "no cut");
    same(&bishop(&g, &json!({ "xc": -60, "zc": 30, "R": 25 }), Some(&json!({}))), &f["bishopInside"], "starts inside");
    // mirrored slope gives the same answer
    let m = mirror_geom(&g);
    let mr = bishop(&m, &circle, Some(&json!({ "slices": 20 })));
    near_same(&mr, &f["bishopMirrored"], 1e-11, "bishopMirrored");
    near(
        mr["fs"].as_f64().unwrap(),
        bishop(&g, &circle, Some(&json!({ "slices": 20 })))["fs"].as_f64().unwrap_or(f64::NAN),
        1e-9,
        "mirror gives the same FS",
    );
    // the infinite slope: a shallow long circle approaches tan(phi)/tan(beta)
    let inf_g = json!({ "ground": [{ "x": -3000, "z": 1500 }, { "x": 3000, "z": -1500 }],
        "layers": [{ "top": 1500, "gamma": 19, "c": 0, "phi": 30 }], "water": null, "floor": -3000 });
    let rr = 20000.0;
    let d = 2.0;
    let nx = 0.5 / (1.0f64 + 0.5 * 0.5).sqrt();
    let nz = 1.0 / (1.0f64 + 0.5 * 0.5).sqrt();
    let c_inf = json!({ "xc": nx * (rr - d), "zc": nz * (rr - d), "R": rr });
    let r_inf = bishop(&inf_g, &c_inf, Some(&json!({ "slices": 300 })));
    let o_inf = bishop(&inf_g, &c_inf, Some(&json!({ "method": "ordinary", "slices": 300 })));
    near(r_inf["fs"].as_f64().unwrap(), (30.0f64).to_radians().tan() / 0.5, 0.06, "shallow circle on a long slope approaches tanφ/tanβ");
    near(r_inf["fs"].as_f64().unwrap(), f["infinite"]["fs"].as_f64().unwrap(), 1e-9, "infinite slope vs oracle");
    assert!(o_inf["fs"].as_f64().unwrap() <= r_inf["fs"].as_f64().unwrap() + 1e-6, "ordinary <= Bishop");
    assert!(o_inf["fs"].as_f64().unwrap() <= r_inf["fs"].as_f64().unwrap() + 1e-6);
    near(o_inf["fs"].as_f64().unwrap(), f["infinite"]["ord"].as_f64().unwrap(), 1e-9, "infinite ordinary vs oracle");
    // water lowers FS; surcharge lowers FS; pseudo-static lowers FS; ru lowers FS
    let g30 = slope_geom(30.0, 10.0, 0.0, 18.0);
    let g30 = {
        let mut gv = g30;
        gv["layers"] = json!([{ "top": 10, "gamma": 19, "c": 5, "phi": 30 }]);
        gv
    };
    let c30 = json!({ "xc": 8, "zc": 25, "R": 26 });
    let dry = bishop(&g30, &c30, Some(&json!({ "slices": 100 })))["fs"].as_f64().unwrap();
    let mut gw = g30.clone();
    gw["water"] = json!(4);
    let wet = bishop(&gw, &c30, Some(&json!({ "slices": 100 })))["fs"].as_f64().unwrap();
    assert!(wet < dry, "water lowers FS {wet} < {dry}");
    let mut gs = g30.clone();
    gs["surcharge"] = json!([{ "x0": -30, "x1": -1, "q": 40 }]);
    let sur = bishop(&gs, &c30, Some(&json!({ "slices": 100 })))["fs"].as_f64().unwrap();
    assert!(sur < dry, "surcharge lowers FS");
    let kh = bishop(&g30, &c30, Some(&json!({ "slices": 100, "kh": 0.15 })))["fs"].as_f64().unwrap();
    assert!(kh < dry, "pseudo-static lowers FS");
    let mut gru = g30.clone();
    gru["ru"] = json!(0.2);
    let ru = bishop(&gru, &c30, Some(&json!({ "slices": 100 })))["fs"].as_f64().unwrap();
    assert!(ru < dry, "ru lowers FS");
    let mir30 =
        bishop(&mirror_geom(&g30), &json!({ "xc": -8, "zc": 25, "R": 26 }), Some(&json!({ "slices": 100 })))["fs"].as_f64().unwrap();
    near(mir30, dry, 1e-9, "mirror gives the same FS");
    // against the oracle
    near(dry, f["waterCase"]["dry"].as_f64().unwrap(), 1e-9, "dry");
    near(wet, f["waterCase"]["wet"].as_f64().unwrap(), 1e-9, "wet");
    near(sur, f["waterCase"]["sur"].as_f64().unwrap(), 1e-9, "sur");
    near(kh, f["waterCase"]["kh"].as_f64().unwrap(), 1e-9, "kh");
    near(ru, f["waterCase"]["ru"].as_f64().unwrap(), 1e-9, "ru");
    near(mir30, f["waterCase"]["mir"].as_f64().unwrap(), 1e-9, "mirror vs oracle");
    // a weak lower layer lowers the critical FS
    let weak_g = json!({ "ground": [{ "x": -40, "z": 10 }, { "x": 0, "z": 10 }, { "x": 20, "z": 0 }, { "x": 80, "z": 0 }],
        "layers": [{ "top": 10, "gamma": 19, "c": 10, "phi": 30 }, { "top": 0, "gamma": 17, "cu": 15, "c": 0, "phi": 0 }], "water": null, "floor": -20 });
    let strong_g = json!({ "ground": [{ "x": -40, "z": 10 }, { "x": 0, "z": 10 }, { "x": 20, "z": 0 }, { "x": 80, "z": 0 }],
        "layers": [{ "top": 10, "gamma": 19, "c": 10, "phi": 30 }], "water": null, "floor": -20 });
    let weak_fs = search_slip(&weak_g, None)["critical"]["fs"].as_f64().unwrap();
    let strong_fs = search_slip(&strong_g, None)["critical"]["fs"].as_f64().unwrap();
    assert!(weak_fs < strong_fs, "a weak lower layer lowers the critical FS");
    near(weak_fs, f["weak"]["weakFs"].as_f64().unwrap(), 1e-9, "weak");
    near(strong_fs, f["weak"]["strongFs"].as_f64().unwrap(), 1e-9, "strong");
    // faceRight / surcharge in mirrorGeom
    assert!(face_right(&g));
    assert!(!face_right(&json!({ "ground": [{ "x": 0, "z": 0 }, { "x": 10, "z": 5 }], "layers": [] })));
    assert_eq!(f["faceRight"], json!([true, false]));
}

#[test]
fn slope_search_and_slope_svg() {
    let f = fixture();
    // Taylor's stability numbers for phi = 0 toe circles (0.191 at 60°, 0.219 at 75°, 0.261 at 90°)
    let taylor = f["taylor"].as_array().unwrap();
    for (t, hand_n) in taylor.iter().zip([0.191, 0.219, 0.261]) {
        let beta = t["beta"].as_f64().unwrap();
        let g = slope_geom(beta, 10.0, 50.0, 18.0);
        let r = search_slip(&g, Some(&json!({ "nx": 16, "nz": 12, "nr": 16, "slices": 50 })));
        let fs = r["critical"]["fs"].as_f64().unwrap();
        let fs_taylor = 50.0 / (18.0 * 10.0 * hand_n);
        near(fs / fs_taylor, 1.0, 0.015, &format!("Taylor toe circle {beta}°"));
        near(fs, t["critical"]["fs"].as_f64().unwrap(), 1e-9, &format!("Taylor {beta}° fs vs oracle"));
        assert_eq!(r["floor"].as_f64().unwrap(), t["floor"].as_f64().unwrap());
        assert_eq!(r["tried"].as_f64().unwrap(), t["tried"].as_f64().unwrap(), "tried at {beta}");
        assert_eq!(r["grid"].as_array().unwrap().len(), t["gridLen"].as_u64().unwrap() as usize, "grid length at {beta}");
        near_same(&r["critical"], &t["critical"], 1e-9, &format!("critical at {beta}"));
    }
    // slopeSvg with the critical circle and without
    let g = vcut_geom();
    let r = search_slip(&g, Some(&json!({ "nx": 8, "nz": 6, "nr": 8 })));
    let svg = slope_svg(&g, &r, Some(&json!({ "width": 700, "height": 380 })));
    assert_eq!(svg, f["slopeSvg"].as_str().unwrap(), "slope svg");
    assert!(svg.contains("stroke=\"#c0392b\"") && svg.contains("FS "));
    let nsvg = slope_svg(&g, &json!({ "critical": null }), None);
    assert_eq!(nsvg, f["slopeSvgNoCircle"].as_str().unwrap(), "slope svg without a circle");
    assert!(!nsvg.contains("FS "));
}
