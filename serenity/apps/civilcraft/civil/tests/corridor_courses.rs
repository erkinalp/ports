//! corridor.js's pavement courses (0.7.1 71.24, test-civilcraft-ifc.mjs): parts carrying `layers`, the section point's
//! `part` / `layers`, `info.courses` (the part's inner and outer top edge at every section) and `courseQuantities`
//! (plan area, volume and length of every course).

use cc_civil::corridor_parts::course_quantities;
use cc_civil::points::Pt;
use cc_civil::project::Project;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn lanes() -> Value {
    json!([
        { "type": "lane", "w": 12, "slope": 0.02, "layers": [
            { "name": "Asphalt", "material": "AC", "t": 0.33, "course": "surface" },
            { "name": "Base", "material": "Agg", "t": 0.5, "course": "base" }] },
        { "type": "lane", "w": 12, "slope": 0.02, "layers": [
            { "name": "Asphalt", "material": "AC", "t": 0.33, "course": "surface" },
            { "name": "Base", "material": "Agg", "t": 0.5, "course": "base" }] },
        { "type": "walk", "w": 5, "slope": -0.02, "layers": [
            { "name": "Walk", "material": "Conc", "t": 0.25, "course": "concrete" }] }
    ])
}
fn project() -> Project {
    let mut p = Project::new();
    let mut pts: Vec<Pt> = Vec::new();
    let mut n = 1;
    for x in (-100..=1300).step_by(25) {
        for y in (-300..=300).step_by(25) {
            pts.push(Pt { n: n.to_string(), x: f64::from(x), y: f64::from(y), z: Some(100.0), d: "G".into(), blk: None });
            n += 1;
        }
    }
    p.set_points(pts, "ground");
    let parts = json!({ "L": lanes(), "R": lanes() });
    p.change("road", &mut |s| {
        s["alignments"] = json!([{
            "id": "a1", "name": "Road", "start": 0,
            "pis": [{ "x": 0, "y": 0, "r": 0 }, { "x": 1000, "y": 0, "r": 0 }],
            "pvis": [{ "sta": 0, "z": 103, "L": 0 }, { "sta": 1000, "z": 103, "L": 0 }],
            "corridor": { "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
                "parts": parts.clone() }
        }]);
    });
    p
}
fn item(p: &mut Project) -> Value {
    let g = p.graded();
    let it = g.items.iter().find(|i| i.id == json!("a1")).expect("the graded corridor");
    assert!(it.problems.is_empty(), "the corridor builds: {:?}", it.problems);
    it.info.clone()
}

#[test]
fn courses_are_recorded_in_sections_and_quantified() {
    let mut p = project();
    let info = item(&mut p);
    // the section's points carry the courses of the part that ends there
    let s = info["sections"].as_array().expect("sections").iter().find(|s| s["sta"].as_f64() == Some(500.0)).expect("a section at 500");
    let l = s["L"].as_array().expect("left det");
    let lane0 = l.iter().find(|q| q["code"] == json!("LANE")).expect("the first lane's end");
    assert_eq!(lane0["part"], json!("lane"), "the point names its part: {lane0}");
    assert_eq!(lane0["layers"].as_array().expect("layers").len(), 2, "two courses under the lane");
    assert_eq!(lane0["layers"][0]["course"], json!("surface"));
    assert_eq!(lane0["layers"][1]["course"], json!("base"));
    let eop = l.iter().find(|q| q["code"] == json!("EOP")).expect("the second lane's end");
    assert_eq!(eop["part"], json!("lane"), "the second lane's end carries its own two courses");
    assert_eq!(eop["layers"].as_array().expect("layers").len(), 2);
    let walk = l.iter().find(|q| q["code"] == json!("WALK")).expect("the walk's end");
    assert_eq!(walk["part"], json!("walk"));
    assert_eq!(walk["layers"].as_array().expect("layers").len(), 1);
    // info.courses: every part with courses, its inner and outer edge at every section
    let courses = info["courses"].as_array().expect("courses");
    assert_eq!(courses.len(), 6, "2 lanes x 2 sides + a walk each side: {}", courses.len());
    let inner = courses.iter().find(|c| c["side"] == json!("L") && c["code"] == json!("LANE")).expect("the inner left lane");
    assert_eq!(inner["part"], json!("lane"));
    assert_eq!(inner["layers"].as_array().unwrap().len(), 2);
    assert_eq!(inner["edges"].as_array().unwrap().len(), 21, "one edge per section (0..1000 by 50)");
    assert_eq!(inner["edges"][0]["sta"].as_f64(), Some(0.0));
    assert_eq!(inner["edges"][20]["sta"].as_f64(), Some(1000.0));
    // courseQuantities: the by-hand area / volume / length
    let q = course_quantities(Some(&info));
    assert_eq!(q.len(), 10, "every course of every part: 2 lanes x 2 courses x 2 sides + a walk course each side");
    assert_eq!(q.iter().filter(|x| x["part"] == json!("walk")).count(), 2);
    let len = info["to"].as_f64().unwrap() - info["from"].as_f64().unwrap();
    let asphalt =
        q.iter().find(|x| x["side"] == json!("L") && x["code"] == json!("LANE") && x["k"] == json!(0)).expect("inner left surface");
    let base = q.iter().find(|x| x["side"] == json!("L") && x["code"] == json!("LANE") && x["k"] == json!(1)).expect("inner left base");
    near(asphalt["area"].as_f64().unwrap(), 12.0 * len, 1e-6, "12 ft x 1000 ft inner left lane");
    near(asphalt["volume"].as_f64().unwrap(), 12.0 * len * 0.33, 1e-6, "asphalt 0.33 ft: area x 0.33");
    near(base["volume"].as_f64().unwrap(), 12.0 * len * 0.5, 1e-6, "base 0.5 ft: area x 0.5");
    near(asphalt["length"].as_f64().unwrap(), len, 1e-6, "the first to last station");
    near(asphalt["t"].as_f64().unwrap(), 0.33, 1e-12, "the course's thickness");
    assert_eq!(asphalt["name"], json!("Asphalt"));
    assert_eq!(asphalt["material"], json!("AC"));
    assert_eq!(asphalt["course"], json!("surface"));
    let walk = q.iter().find(|x| x["part"] == json!("walk")).expect("a walk course");
    near(walk["area"].as_f64().unwrap(), 5.0 * len, 1e-6, "the 5 ft walk");
    near(walk["volume"].as_f64().unwrap(), 5.0 * len * 0.25, 1e-6, "walk 0.25 ft: area x 0.25");
    assert!(course_quantities(None).is_empty(), "no info, no courses");
    assert!(course_quantities(Some(&json!({ "courses": [] }))).is_empty());
}
