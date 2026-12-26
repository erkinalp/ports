//! rail-checks.js against the Node oracle: a curve of R 60 with 120 mm of cant and no transitions, a crest vertical
//! curve of 120 units, line speed 120 km/h in metres — the horizontal arc length, the grades, the vertical radius and
//! the cant ramp the vertical curve lies on; plus the no-profile note, the refusals and the limits table.

use cc_civil::alignment::{Pi, build_alignment};
use cc_civil::profile::{Pvi, build_profile};
use cc_civil::rail::{cant_plan, clean_rail};
use cc_civil::rail_checks::{check_limits, curvature_at, track_checks};
use serde_json::json;

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b}");
}

fn fixture() -> (cc_civil::alignment::Alignment, cc_civil::profile::Profile, serde_json::Value, serde_json::Value) {
    let x2 = 800.0 + 800.0 * 0.6f64.cos();
    let y2 = 800.0 * 0.6f64.sin();
    let al = build_alignment(
        &[
            Pi { x: 0.0, y: 0.0, r: 0.0, ..Default::default() },
            Pi { x: 800.0, y: 0.0, r: 60.0, cant: 120.0, ..Default::default() },
            Pi { x: x2, y: y2, r: 0.0, ..Default::default() },
        ],
        0.0,
    );
    let prof = build_profile(&[
        Pvi { sta: 0.0, z: 100.0, l: Some(0.0), k: None, r: 0.0 },
        Pvi { sta: 800.0, z: 112.0, l: Some(120.0), k: None, r: 0.0 },
        Pvi { sta: 1600.0, z: 100.0, l: Some(0.0), k: None, r: 0.0 },
    ]);
    let rail = clean_rail(Some(&json!({ "on": true })), "m");
    let plan = cant_plan(&al, &rail, Some(120.0), None, "m", "a1", "Main");
    (al, prof, rail, plan)
}

#[test]
fn the_track_checks_follow_the_node_oracle() {
    let (al, prof, rail, plan) = fixture();
    assert!(al.ok() && prof.ok());
    near(al.end, 1598.8796500468452, 1e-9, "the alignment's end");
    let chk = track_checks(&al, Some(&prof), &rail, Some(120.0), "m", "a1", "Main", Some(&plan));
    let codes: Vec<&str> = chk["warnings"].as_array().unwrap().iter().map(|w| w["code"].as_str().unwrap()).collect();
    assert_eq!(codes, vec!["rail.horiz.arc", "rail.vert.grade", "rail.vert.grade", "rail.vert.radius", "rail.vert.ontransition"]);
    // the horizontal arc and its need at line speed (120 km/h × 1.8 s)
    let els = chk["elements"].as_array().unwrap();
    assert_eq!(els.len(), 1, "one curve, no straight between two curves");
    assert_eq!(els[0]["kind"], json!("arc"));
    near(els[0]["from"].as_f64().unwrap(), 781.4398250234226, 1e-9, "arc from");
    near(els[0]["to"].as_f64().unwrap(), 817.4398250234226, 1e-9, "arc to");
    near(els[0]["len"].as_f64().unwrap(), 36.0, 1e-9, "arc len");
    near(els[0]["need"].as_f64().unwrap(), 60.00000000000001, 1e-9, "need");
    assert_eq!(els[0]["pi"], json!(2));
    let w = &chk["warnings"][0];
    assert_eq!(w["severity"], json!("warning"));
    assert_eq!(w["hard"], json!(false));
    assert_eq!(w["ref"], json!("a1"));
    assert_eq!(w["about"], json!({ "kind": "alignment", "id": "a1" }));
    assert_eq!(w["part"], json!("pi2-arc"));
    assert_eq!(w["value"], json!(36.0));
    near(w["limit"].as_f64().unwrap(), 60.00000000000001, 1e-9, "limit");
    assert_eq!(w["unit"], json!("m"));
    assert_eq!(w["text"], json!("Main: the circular arc at PI 2 is 36 m long, shorter than the 60 m needed at line speed."));
    assert_eq!(w["msg"]["vars"]["pi"], json!(2));
    assert_eq!(w["msg"]["vars"]["len"], json!("36"));
    assert_eq!(w["msg"]["vars"]["min"], json!("60"));
    assert_eq!(w["msg"]["vars"]["u"], json!("m"));
    // grades in mm/m (the signs kept)
    let gr = chk["grades"].as_array().unwrap();
    assert_eq!(gr.len(), 2);
    assert_eq!((gr[0]["from"].as_f64(), gr[0]["to"].as_f64()), (Some(0.0), Some(800.0)));
    near(gr[0]["g"].as_f64().unwrap(), 15.0, 1e-9, "grade 1 in mm/m");
    assert_eq!((gr[1]["from"].as_f64(), gr[1]["to"].as_f64()), (Some(800.0), Some(1600.0)));
    near(gr[1]["g"].as_f64().unwrap(), -15.0, 1e-9, "grade 2 in mm/m");
    let g = &chk["warnings"][1];
    assert_eq!(g["part"], json!("grade1"));
    assert_eq!(g["limit"], json!(12.5));
    near(g["value"].as_f64().unwrap(), 15.0, 1e-9, "grade value");
    assert_eq!(g["unit"], json!("mm/m"));
    assert_eq!(g["msg"]["vars"]["g"], json!("15"));
    assert_eq!(g["msg"]["vars"]["max"], json!("12.5"));
    assert_eq!(g["msg"]["vars"]["from"], json!("0"));
    assert_eq!(g["msg"]["vars"]["to"], json!("800"));
    assert!(g["text"].as_str().unwrap().contains("from station 0 to 800 is 15 mm/m"), "{}", g["text"]);
    assert_eq!(chk["warnings"][2]["part"], json!("grade2"));
    // the vertical curve: crest, radius L / |g2 − g1| = 120 / 0.03 = 4000, need 0.35 × 120² = 5040
    let vs = chk["vertical"].as_array().unwrap();
    assert_eq!(vs.len(), 1);
    assert_eq!(vs[0]["pvi"], json!(2));
    assert_eq!(vs[0]["bvc"], json!(740.0));
    assert_eq!(vs[0]["evc"], json!(860.0));
    assert_eq!(vs[0]["L"], json!(120.0));
    near(vs[0]["radius"].as_f64().unwrap(), 4000.0, 1e-9, "radius");
    near(vs[0]["need"].as_f64().unwrap(), 5040.0, 1e-9, "need");
    assert_eq!(vs[0]["kind"], json!("crest"));
    let vr = &chk["warnings"][3];
    assert_eq!(vr["part"], json!("pvi2-r"));
    assert_eq!(vr["limit"], json!(5040.0));
    near(vr["value"].as_f64().unwrap(), 4000.0, 1e-9, "value");
    assert_eq!(vr["unit"], json!("m"));
    assert_eq!(vr["msg"]["vars"]["r"], json!("4000"));
    assert_eq!(vr["msg"]["vars"]["min"], json!("5040"));
    assert_eq!(vr["msg"]["vars"]["u"], json!("m"));
    assert!(vr["text"].as_str().unwrap().contains("has a radius of 4000 m, less than the 5040 m needed"), "{}", vr["text"]);
    // the cant ramp of PI 2 lies under the vertical curve: a note
    let tr = &chk["warnings"][4];
    assert_eq!(tr["severity"], json!("note"));
    assert_eq!(tr["part"], json!("pvi2-tr"));
    assert_eq!(tr["msg"]["vars"]["pi"], json!(2));
    assert!(tr["text"].as_str().unwrap().contains("lies on the transition or cant ramp of PI 2"), "{}", tr["text"]);
}

#[test]
fn curvature_and_the_limits() {
    let (al, _prof, _rail, _plan) = fixture();
    near(curvature_at(&al, 790.0), 1.0 / 60.0, 1e-12, "on the left arc");
    near(curvature_at(&al, 0.0), 0.0, 1e-12, "on the straight");
    near(curvature_at(&al, 820.0), 0.0, 1e-12, "past the arc");
    let m = check_limits("m");
    assert_eq!(m["grade"].as_f64(), Some(12.5));
    assert_eq!(m["vRadius"].as_f64(), Some(0.35));
    assert_eq!(m["vLength"].as_f64(), Some(20.0));
    assert_eq!(m["radius"].as_f64(), Some(0.0));
    assert_eq!(m["elementTime"].as_f64(), Some(1.8));
    assert_eq!(m["defRate"].as_f64(), Some(55.0));
    let ft = check_limits("ft");
    assert_eq!(ft["grade"].as_f64(), Some(10.0));
    assert_eq!(ft["vRadius"].as_f64(), Some(0.35));
    assert_eq!(ft["vLength"].as_f64(), Some(100.0));
    assert_eq!(ft["radius"].as_f64(), Some(0.0));
    assert_eq!(ft["elementTime"].as_f64(), Some(1.8));
    assert_eq!(ft["defRate"].as_f64(), Some(55.0));
}

#[test]
fn the_refusals_and_the_no_profile_note() {
    let (al, prof, rail, plan) = fixture();
    // no profile: the horizontal checks run, then the note and the early answer with no grades or verticals
    let np = track_checks(&al, None, &rail, Some(120.0), "m", "a1", "Main", Some(&plan));
    let codes: Vec<&str> = np["warnings"].as_array().unwrap().iter().map(|w| w["code"].as_str().unwrap()).collect();
    assert_eq!(codes, vec!["rail.horiz.arc", "rail.vert.none"]);
    assert_eq!(np["warnings"][1]["severity"], json!("note"));
    assert_eq!(np["warnings"][1]["part"], json!("profile"));
    assert_eq!(np["warnings"][1]["text"], json!("Main: no design profile, so the gradient and the vertical curves are not checked."));
    assert_eq!(np["vertical"], json!([]));
    assert_eq!(np["grades"], json!([]));
    assert_eq!(np["elements"].as_array().map(Vec::len), Some(1), "the horizontal elements survive the early answer");
    // a profile with fewer than two PVIs: the same note
    let one = build_profile(&[Pvi { sta: 0.0, z: 1.0, l: None, k: None, r: 0.0 }]);
    let p1 = track_checks(&al, Some(&one), &rail, None, "m", "a1", "Main", None);
    assert_eq!(p1["warnings"][0]["code"], json!("rail.vert.none"));
    // rail off: the empty answer
    let off = clean_rail(Some(&json!({ "on": false })), "m");
    assert_eq!(
        track_checks(&al, Some(&prof), &off, Some(120.0), "m", "a1", "Main", Some(&plan)),
        json!({ "warnings": [], "vertical": [], "elements": [], "grades": [] })
    );
    // a broken alignment (one PI): the empty answer too
    let bad = build_alignment(&[Pi { x: 0.0, y: 0.0, r: 0.0, ..Default::default() }], 0.0);
    assert_eq!(
        track_checks(&bad, Some(&prof), &rail, Some(120.0), "m", "a1", "Main", None),
        json!({ "warnings": [], "vertical": [], "elements": [], "grades": [] })
    );
    // no speed: the arc / straight / radius checks are not run, cant deficiency is not checked; the grades still are
    let ns = track_checks(&al, Some(&prof), &rail, None, "m", "a1", "Main", Some(&plan));
    let ncodes: Vec<&str> = ns["warnings"].as_array().unwrap().iter().map(|w| w["code"].as_str().unwrap()).collect();
    assert_eq!(
        ncodes,
        vec!["rail.vert.grade", "rail.vert.grade", "rail.vert.ontransition"],
        "the cant ramps still lie under the vertical curve"
    );
    assert!(ns["elements"][0]["need"].is_null());
    assert!(ns["vertical"][0]["need"].is_null());
    // the rail limits override the check placeholders (a grade limit of 20 silences the 15 mm/m grades)
    let loose = clean_rail(Some(&json!({ "on": true, "limits": { "grade": 20 } })), "m");
    let ls = track_checks(&al, Some(&prof), &loose, Some(120.0), "m", "a1", "Main", Some(&plan));
    let lcodes: Vec<&str> = ls["warnings"].as_array().unwrap().iter().map(|w| w["code"].as_str().unwrap()).collect();
    assert_eq!(lcodes, vec!["rail.horiz.arc", "rail.vert.radius", "rail.vert.ontransition"]);
}
