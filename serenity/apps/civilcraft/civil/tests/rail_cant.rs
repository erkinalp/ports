//! rail.js's cant plan (cantPlan / cantAt) against the Node oracle: a left-hand curve of R 600 with 90 mm of cant and no
//! transitions (the 0.5 Rust alignment builds circular curves only) — the ramps on the straights, the segments, the
//! heights, the warnings and their Problems shape.

use cc_civil::alignment::{Pi, build_alignment, read_pi};
use cc_civil::js::J;
use cc_civil::rail::{cant_at, cant_plan, clean_rail};
use serde_json::json;

fn al_with(cant: f64) -> cc_civil::alignment::Alignment {
    let x2 = 800.0 + 800.0 * 0.5f64.cos();
    let y2 = 800.0 * 0.5f64.sin();
    build_alignment(
        &[
            Pi { x: 0.0, y: 0.0, r: 0.0, ..Default::default() },
            Pi { x: 800.0, y: 0.0, r: 600.0, cant, ..Default::default() },
            Pi { x: x2, y: y2, r: 0.0, ..Default::default() },
        ],
        0.0,
    )
}

fn rail() -> serde_json::Value {
    clean_rail(Some(&json!({ "on": true, "limits": { "gradient": 1.5, "cant": 100, "deficiency": 130, "excess": 50, "rate": 20 } })), "m")
}

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b}");
}

#[test]
fn the_cant_plan_follows_the_node_oracle() {
    let al = al_with(90.0);
    let plan = cant_plan(&al, &rail(), Some(80.0), Some(30.0), "m", "a1", "Main");
    let c = &plan["curves"][0];
    assert_eq!(c["i"], json!(1));
    assert_eq!(c["piIndex"], json!(1));
    assert_eq!(c["R"], json!(600.0));
    assert_eq!(c["dir"], json!("left"), "a left-hand curve");
    assert_eq!(c["high"], json!("R"), "the outer (right) rail is high");
    assert_eq!(c["cant"], json!(90.0));
    assert_eq!(c["tr"], json!("clothoid"), "the no-spiral record reads clothoid");
    // equilibrium cant from the line speed (base = gauge + the 60E1 head = 1507)
    near(c["eq"].as_f64().unwrap(), 126.43519042884769, 1e-9, "eq");
    near(c["deficiency"].as_f64().unwrap(), 36.43519042884769, 1e-9, "deficiency");
    near(c["excess"].as_f64().unwrap(), 72.22005134594329, 1e-9, "excess");
    // the curve stations and the ramps on the straights: 90 mm / 1.5 mm/m = 60 m, ending at the PC
    near(c["ts"].as_f64().unwrap(), 646.7948472673781, 1e-9, "ts");
    near(c["sc"].as_f64().unwrap(), 646.7948472673781, 1e-9, "sc");
    near(c["cs"].as_f64().unwrap(), 946.7948472673781, 1e-9, "cs");
    near(c["st"].as_f64().unwrap(), 946.7948472673781, 1e-9, "st");
    let ri = &c["rampIn"];
    near(ri["from"].as_f64().unwrap(), 586.7948472673781, 1e-9, "rampIn.from");
    near(ri["to"].as_f64().unwrap(), 646.7948472673781, 1e-9, "rampIn.to");
    assert_eq!(ri["len"], json!(60.0));
    assert_eq!(ri["shape"], json!("linear"));
    assert_eq!(ri["onTransition"], json!(false));
    near(ri["gradient"].as_f64().unwrap(), 1.5, 1e-9, "gradient");
    near(ri["rate"].as_f64().unwrap(), 33.33333333333333, 1e-9, "rate = gradient × speed");
    let ro = &c["rampOut"];
    near(ro["from"].as_f64().unwrap(), 946.7948472673781, 1e-9, "rampOut.from = st");
    near(ro["to"].as_f64().unwrap(), 1006.7948472673781, 1e-9, "rampOut.to");
    // the segments: straight, ramp, full cant, ramp, straight
    let segs = plan["segments"].as_array().unwrap();
    let types: Vec<&str> = segs.iter().map(|s| s["type"].as_str().unwrap()).collect();
    assert_eq!(types, vec!["CONSTANTCANT", "LINEARTRANSITION", "CONSTANTCANT", "LINEARTRANSITION", "CONSTANTCANT"]);
    assert_eq!(segs.len(), 5);
    near(segs[1]["start"].as_f64().unwrap(), 586.7948472673781, 1e-9, "ramp start");
    assert_eq!(segs[1]["startCant"], json!(0.0));
    assert_eq!(segs[1]["endCant"], json!(90.0));
    assert_eq!(segs[1]["startRight"], json!(0.0));
    assert_eq!(segs[1]["endRight"], json!(90.0));
    assert_eq!(segs[1]["endLeft"], json!(0.0));
    for k in 1..segs.len() {
        near(
            segs[k - 1]["start"].as_f64().unwrap() + segs[k - 1]["length"].as_f64().unwrap(),
            segs[k]["start"].as_f64().unwrap(),
            1e-9,
            "contiguous",
        );
    }
    near(
        segs[4]["start"].as_f64().unwrap() + segs[4]["length"].as_f64().unwrap(),
        plan["end"].as_f64().unwrap(),
        1e-9,
        "covers the alignment",
    );
    // the warnings: the two ends without a transition, the rate over 20 mm/s at both, the excess over 50
    let codes: Vec<&str> = plan["warnings"].as_array().unwrap().iter().map(|w| w["code"].as_str().unwrap()).collect();
    assert_eq!(codes, vec!["rail.cant.notransition", "rail.cant.rate", "rail.cant.notransition", "rail.cant.rate", "rail.cant.excess"]);
    let w = &plan["warnings"][0];
    assert_eq!(w["severity"], json!("warning"));
    assert_eq!(w["hard"], json!(false));
    assert_eq!(w["ref"], json!("a1"));
    assert_eq!(w["about"], json!({ "kind": "alignment", "id": "a1" }));
    assert_eq!(w["part"], json!("pi2-in"));
    assert!(w["text"].as_str().unwrap().starts_with("Main: PI 2 has 90 mm of cant but no transition at its TS"), "{}", w["text"]);
    assert!(w["text"].as_str().unwrap().contains("(60 m)"), "{}", w["text"]);
    let x = &plan["warnings"][4];
    assert_eq!(x["limit"], json!(50.0));
    assert_eq!(x["value"], json!(72.22005134594329));
    assert_eq!(x["unit"], json!("mm"));
    assert!(x["text"].as_str().unwrap().contains("72.2 mm"), "{}", x["text"]);
    // stations: the ramps' ends, in the order pushed
    assert_eq!(plan["stations"], json!([586.7948472673781, 646.7948472673781, 946.7948472673781, 1006.7948472673781]));
    assert_eq!(plan["pivot"], json!("low"));
    assert_eq!(plan["start"], json!(0.0));
    near(plan["end"].as_f64().unwrap(), 1593.5896945347563, 1e-9, "end");
}

#[test]
fn cant_at_reads_the_ramps_and_the_pivots() {
    let al = al_with(90.0);
    let plan = cant_plan(&al, &rail(), Some(80.0), Some(30.0), "m", "a1", "Main");
    assert_eq!(cant_at(&plan, 100.0), json!({ "E": 0.0, "L": 0.0, "R": 0.0 }));
    assert_eq!(cant_at(&plan, 616.7948472673781), json!({ "E": 45.0, "L": 0.0, "R": 45.0 }), "half-way up the ramp");
    assert_eq!(cant_at(&plan, 646.7948472673781), json!({ "E": 90.0, "L": 0.0, "R": 90.0 }), "at the PC");
    assert_eq!(cant_at(&plan, 646.7948472673781f64 + 60.0), json!({ "E": 90.0, "L": 0.0, "R": 90.0 }), "on the curve");
    assert_eq!(cant_at(&plan, 976.7948472673781), json!({ "E": 45.0, "L": 0.0, "R": 45.0 }), "half-way down");
    assert_eq!(cant_at(&plan, 1500.0), json!({ "E": 0.0, "L": 0.0, "R": 0.0 }));
    // centre pivot: the rails half up and half down the cant
    let mut r2 = rail();
    r2["pivot"] = json!("centre");
    let pc = cant_plan(&al, &r2, Some(80.0), Some(30.0), "m", "a1", "Main");
    assert_eq!(cant_at(&pc, 796.7948472673781), json!({ "E": 90.0, "L": -45.0, "R": 45.0 }));
    // inner pivot: the inner rail stays, the outer goes up
    let mut r3 = rail();
    r3["pivot"] = json!("inner");
    let pi = cant_plan(&al, &r3, Some(80.0), Some(30.0), "m", "a1", "Main");
    assert_eq!(cant_at(&pi, 796.7948472673781), json!({ "E": 90.0, "L": 0.0, "R": 90.0 }));
    // no speed: the notransition warnings and the speed.none note; no rate / deficiency / excess
    let ns = cant_plan(&al, &rail(), None, None, "m", "a1", "Main");
    let codes: Vec<&str> = ns["warnings"].as_array().unwrap().iter().map(|w| w["code"].as_str().unwrap()).collect();
    assert_eq!(codes, vec!["rail.cant.notransition", "rail.cant.notransition", "rail.speed.none"]);
    assert_eq!(ns["warnings"][2]["severity"], json!("note"));
    assert!(ns["curves"][0]["eq"].is_null() && ns["curves"][0]["deficiency"].is_null() && ns["curves"][0]["excess"].is_null());
    assert!(ns["curves"][0]["rampIn"]["rate"].is_null());
}

#[test]
fn the_cant_limits_and_the_refusals() {
    // a cant over 100 warns rail.cant.max with the Problems shape's limit / value / unit
    let al = al_with(150.0);
    let plan = cant_plan(&al, &rail(), None, None, "m", "a1", "Main");
    let w = plan["warnings"].as_array().unwrap().iter().find(|w| w["code"] == json!("rail.cant.max")).expect("rail.cant.max");
    assert_eq!(w["part"], json!("pi2"));
    assert_eq!(w["severity"], json!("warning"));
    assert_eq!(w["hard"], json!(false));
    assert_eq!(w["ref"], json!("a1"));
    assert_eq!(w["about"]["kind"], json!("alignment"));
    assert_eq!(w["limit"], json!(100.0));
    assert_eq!(w["value"], json!(150.0));
    assert_eq!(w["unit"], json!("mm"));
    assert!(w["text"].as_str().unwrap().contains("150 mm"), "{}", w["text"]);
    // a curve with no cant: no ramps, no warnings at line speed; segments are one constant 0
    let a0 = al_with(0.0);
    let p0 = cant_plan(&a0, &rail(), Some(80.0), Some(30.0), "m", "a1", "Main");
    assert!(p0["curves"][0]["rampIn"].is_null() && p0["curves"][0]["rampOut"].is_null());
    assert_eq!(p0["warnings"], json!([]));
    assert_eq!(p0["segments"].as_array().map(Vec::len), Some(1));
    assert_eq!(p0["segments"][0]["type"], json!("CONSTANTCANT"));
    assert_eq!(p0["segments"][0]["startCant"], json!(0.0));
    // rail off or a broken alignment: the empty plan (four arrays, no pivot / start / end)
    let off = clean_rail(Some(&json!({ "on": false })), "m");
    assert_eq!(
        cant_plan(&al, &off, Some(80.0), None, "m", "a1", "Main"),
        json!({ "curves": [], "segments": [], "warnings": [], "stations": [] })
    );
    let broken = build_alignment(&[Pi { x: 0.0, y: 0.0, r: 0.0, ..Default::default() }], 0.0);
    assert_eq!(
        cant_plan(&broken, &rail(), Some(80.0), None, "m", "a1", "Main"),
        json!({ "curves": [], "segments": [], "warnings": [], "stations": [] })
    );
    // cantAt with no segment there: zeros
    assert_eq!(cant_at(&json!({}), 10.0), json!({ "E": 0.0, "L": 0.0, "R": 0.0 }));
}

#[test]
fn the_pi_keeps_its_cant_and_transition_and_the_curves_record_is_read() {
    // readPi: tr through trOf (default clothoid), a finite cant; Pi::j writes them only when set
    let p = read_pi(&json!({ "x": 1.0, "y": 2.0, "r": 600.0, "tr": "bloss", "cant": 90.0 }));
    assert_eq!(p.tr, "bloss");
    assert_eq!(p.cant, 90.0);
    assert_eq!(p.j(), json!({ "x": 1.0, "y": 2.0, "r": 600.0, "tr": "bloss", "cant": 90.0 }));
    let d = read_pi(&json!({ "x": 1.0, "y": 2.0, "r": 3.0, "tr": "nope", "cant": "90" }));
    assert_eq!(d.tr, "clothoid");
    assert_eq!(d.cant, 0.0, "a string cant is not a finite number");
    assert_eq!(d.j(), json!({ "x": 1.0, "y": 2.0, "r": 3.0 }));
    // the curve record from the arcs: no spirals, ts = sc, cs = st, tr clothoid (the PI's tr is kept on the PI)
    let al = al_with(90.0);
    let cs = al.curves();
    assert_eq!(cs.len(), 1);
    let c = cs[0];
    assert_eq!(c.pi_index, 1);
    assert_eq!(c.r, 600.0);
    assert!(c.ccw);
    assert_eq!(c.tr, "clothoid");
    assert_eq!(c.ts, c.sc);
    assert_eq!(c.cs, c.st);
    assert_eq!(c.ls1, 0.0);
    assert!(al.pis[1].tr == "clothoid" && al.pis[1].cant == 90.0);
}
