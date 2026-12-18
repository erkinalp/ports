//! feature-templates.js + templates.js against the frozen 0.14.0 tests: a curb / ditch / wall template swept along a
//! feature line (the curb example's elevations, one side only, follows the line, the arc length, the problems, the file,
//! the group's own surface, the component volumes) and where its sections fall (grid, the line's stroke, corners, arcs,
//! the cap).

use cc_civil::feature_templates as ft;
use cc_civil::js::J;
use cc_civil::project::{Project, js_stringify};
use cc_civil::templates as tp;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!(a.is_finite() && b.is_finite() && (a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn tpl(id: &str, nid: &str) -> Value {
    let mut t = tp::example_templates("ft")
        .into_iter()
        .find(|x| x.get("id").and_then(Value::as_str) == Some(&format!("ex-{id}")))
        .expect("example");
    if let Some(o) = t.as_object_mut() {
        o.insert("id".into(), json!(nid));
        o.insert("name".into(), json!(nid));
        o.insert("source".into(), json!("project"));
    }
    t
}
fn site() -> Project {
    let mut p = Project::new();
    let mut pts = Vec::new();
    let mut n = 1usize;
    let mut x = 0.0;
    while x <= 200.0 {
        let mut y = 0.0;
        while y <= 160.0 {
            pts.push(cc_civil::points::Pt { n: n.to_string(), x, y, z: Some(100.0), d: "G".into(), blk: None });
            n += 1;
            y += 10.0;
        }
        x += 10.0;
    }
    p.set_points(pts, "ground");
    p.change("pad", &mut |s: &mut Value| {
        if let Some(a) = s["pads"].as_array_mut() {
            a.push(json!({ "id": "pd1", "name": "Pad A", "pts": [{ "x": 40, "y": 40, "z": 110 }, { "x": 80, "y": 40, "z": 110 }, { "x": 80, "y": 80, "z": 110 }, { "x": 40, "y": 80, "z": 110 }], "z": 110, "cut": 2, "fill": 3 }));
        }
        s["templates"] = json!([tpl("gravel", "tp1"), tpl("topsoil", "tp2")]);
    });
    p
}
fn z_at(p: &mut Project, x: f64, y: f64) -> f64 {
    p.graded().surface.as_ref().and_then(|s| s.z_at(x, y)).unwrap_or(f64::NAN)
}
fn item(p: &mut Project, id: &str) -> Value {
    let g = p.graded();
    g.items.iter().find(|x| x.id.as_str() == Some(id)).map(|x| x.j()).unwrap_or(Value::Null)
}
fn stas(p: &mut Project) -> Vec<f64> {
    let g = p.graded();
    g.items
        .iter()
        .find(|x| x.id.as_str() == Some("ft1"))
        .map(|it| {
            it.info
                .get("sections")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|s| s.get("sta").and_then(Value::as_f64).unwrap_or(f64::NAN)).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}
fn same(a: &[f64], b: &[f64], tol: f64) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}

#[test]
fn the_template_engine_and_its_examples() {
    let ex = tp::example_templates("ft");
    let curb = ex.iter().find(|x| x.get("id").and_then(Value::as_str) == Some("ex-curb")).expect("curb");
    assert_eq!(curb.get("kind").and_then(Value::as_str), Some("pavement"));
    assert!(tp::template_problems(Some(curb)).is_empty(), "the curb has no problem: {:?}", tp::template_problems(Some(curb)));
    let r = tp::eval_template(curb, None, 0.0, 100.0, None, None, None, None);
    assert_eq!(r.problems.len(), 0, "{:?}", r.problems);
    let fl = r.pts.get("FL").cloned().unwrap_or(Value::Null);
    near(fl.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN), 2.0, 1e-12, "flow line 2 ft out");
    near(fl.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN), 99.84, 1e-12, "8% down");
    let tc = r.pts.get("TC").cloned().unwrap_or(Value::Null);
    near(tc.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN), 100.34, 1e-12, "face 0.5 ft up");
    assert_eq!(r.top.len(), 3, "FL, TC, BC are the top");
    assert!(!r.end, "a pavement template does not end on the ground");
    assert_eq!(r.comps.len(), 1, "its body component");
    let area = r.comps[0].get("area").and_then(Value::as_f64).unwrap_or(0.0);
    let body = [[0.0, 0.0], [2.0, -0.16], [2.01, 0.34], [2.51, 0.34], [2.51, -0.83], [0.0, -0.67]];
    let mut a: f64 = 0.0;
    for i in 0..body.len() {
        let p = body[i];
        let q = body[(i + 1) % body.len()];
        a += p[0] * q[1] - q[0] * p[1];
    }
    near(area, (a / 2.0).abs(), 1e-9, "the body's section area");
    // the end templates end on the ground; the wall is a wall component
    let wall = ex.iter().find(|x| x.get("id").and_then(Value::as_str) == Some("ex-wall")).expect("wall");
    assert_eq!(tp::end_kind(wall), Some("wall"));
    let rw = tp::eval_template(wall, None, 0.0, 100.0, Some(&|o: f64| Some(if o > 0.5 { 102.0 } else { 100.0 })), None, None, None);
    assert_eq!(rw.comps.len(), 1, "the wall's own component");
    assert_eq!(rw.comps[0].get("kind").and_then(Value::as_str), Some("wall"));
    near(rw.comps[0].get("h").and_then(Value::as_f64).unwrap_or(0.0), 2.0, 1e-9, "wall height 2 ft");
    // terrain layers
    let topsoil = ex.iter().find(|x| x.get("id").and_then(Value::as_str) == Some("ex-topsoil")).expect("topsoil");
    let layers = tp::terrain_layers(topsoil, None);
    assert_eq!(layers.len(), 1);
    near(layers[0].get("t").and_then(Value::as_f64).unwrap_or(0.0), 0.5, 1e-12, "0.5 ft thick");
    assert!(
        layers[0].get("top").and_then(Value::as_f64).unwrap_or(1.0) <= 1e-9
            && layers[0].get("bottom").and_then(Value::as_f64).unwrap_or(0.0) < 0.0,
        "under the surface"
    );
    // cleaning
    assert!(tp::clean_template(Some(&json!({ "points": [] })), "ft").is_none(), "a template with no point places nothing");
    let c = tp::clean_template(Some(&json!({ "id": "Bad!", "name": "x\u{1}y", "kind": "weird", "params": [{ "key": "w", "value": 2 }], "points": [{ "code": "A", "from": "0", "kind": "slope", "dx": "w", "slope": 0.1, "top": true }] })), "ft").expect("clean");
    assert_eq!(c.get("kind").and_then(Value::as_str), Some("pavement"));
    assert_eq!(c.get("name").and_then(Value::as_str), Some("x y"));
    assert!(c.get("id").is_none(), "a bad id is left out");
    // regions
    let regs = tp::clean_regions(
        Some(&json!([{ "from": 0, "L": { "uses": [{ "tpl": "tp3" }], "end": null }, "R": { "uses": [], "end": { "tpl": "tp3" } } }])),
        &["tp3".to_string()],
    )
    .expect("regions");
    assert_eq!(regs[0]["L"]["uses"][0]["tpl"], json!("tp3"));
    assert_eq!(tp::region_at(regs.as_array().map(Vec::as_slice).unwrap_or(&[]), 0.0), 0);
    assert_eq!(tp::region_at(regs.as_array().map(Vec::as_slice).unwrap_or(&[]), -1.0), -1);
}

#[test]
fn a_curb_along_a_feature_line() {
    let mut p = site();
    p.change("line", &mut |s: &mut Value| {
        s["pads"] = json!([]);
        if let Some(a) = s["templates"].as_array_mut() {
            a.push(tpl("curb", "tp3"));
            a.push(tpl("wall", "tp4"));
            a.push(tpl("ditch", "tp5"));
        }
        if let Some(a) = s["features"].as_array_mut() {
            a.push(json!({ "id": "f1", "name": "Island", "pts": [{ "x": 20, "y": 80, "z": 101 }, { "x": 100, "y": 80, "z": 101 }], "closed": false, "use": "off" }));
        }
    });
    p.change("ft", &mut |s: &mut Value| {
        s["featureTemplates"] = json!([{ "id": "ft1", "name": "Curb of Island", "line": "f1", "tpl": "tp3", "side": "both", "on": true }]);
    });
    let ft0 = p.state["featureTemplates"][0].clone();
    let rig = p.feature_template_rig(&ft0);
    assert!(rig.ok, "{:?}", rig.problems);
    near(rig.length, 80.0, 1e-9, "the line plays the alignment: 80 ft long");
    let it = item(&mut p, "ft1");
    assert_eq!(it["kind"], json!("ftemplate"));
    assert!(it["problems"].as_array().is_some_and(|a| a.is_empty()));
    assert!(it["sections"].as_array().is_some_and(|a| a.len() >= 9), "swept like a corridor: {:?}", it["sections"]);
    near(z_at(&mut p, 60.0, 82.0), 100.84, 0.02, "flow line 2 ft each side at 100.84");
    near(z_at(&mut p, 60.0, 78.0), 100.84, 0.02, "flow line on the other side");
    near(z_at(&mut p, 60.0, 82.3), 101.34, 0.02, "top of the curb 101.34");
    near(z_at(&mut p, 60.0, 84.52), 100.67, 0.04, "fill 3:1 from the back of the curb");
    near(z_at(&mut p, 60.0, 95.0), 100.0, 1e-6, "ground untouched beyond the template");
    near(z_at(&mut p, 10.0, 80.0), 100.0, 1e-6, "ground untouched past the line ends");
    let body = [[0.0, 0.0], [2.0, -0.16], [2.01, 0.34], [2.51, 0.34], [2.51, -0.83], [0.0, -0.67]];
    let mut a: f64 = 0.0;
    for i in 0..body.len() {
        let q = body[i];
        let r = body[(i + 1) % body.len()];
        a += q[0] * r[1] - r[0] * q[1];
    }
    let area = (a / 2.0).abs();
    let mats = p.materials();
    let vol: f64 = mats
        .iter()
        .filter(|x| x["source"] == json!("corridor") && x["id"] == json!("ft1"))
        .map(|x| x["volume"].as_f64().unwrap_or(0.0))
        .sum();
    near(vol, 2.0 * area * 80.0, 0.02 * 2.0 * area * 80.0, "concrete: both sides by average end areas");
    // one side only
    p.change("side", &mut |s: &mut Value| {
        s["featureTemplates"][0]["side"] = json!("L");
    });
    near(z_at(&mut p, 60.0, 82.3), 101.34, 0.02, "left only: the +y side");
    near(z_at(&mut p, 60.0, 78.0), 100.0, 0.01, "left only: the other side stays ground");
    p.change("side", &mut |s: &mut Value| {
        s["featureTemplates"][0]["side"] = json!("R");
    });
    near(z_at(&mut p, 60.0, 77.7), 101.34, 0.02, "right only: the curb");
    near(z_at(&mut p, 60.0, 82.0), 100.0, 0.01, "right only: the other side stays ground");
    // several on one line
    p.change("ft2", &mut |s: &mut Value| {
        if let Some(a) = s["featureTemplates"].as_array_mut() {
            a.push(json!({ "id": "ft2", "name": "Ditch of Island", "line": "f1", "tpl": "tp5", "side": "L", "on": true }));
        }
    });
    {
        let g = p.graded();
        assert_eq!(g.items.iter().filter(|x| x.kind == "ftemplate").count(), 2, "two templates on one line");
    }
    assert_eq!(p.state["features"].as_array().map(Vec::len), Some(1), "the line is its own object");
    // follows the line
    p.change("move", &mut |s: &mut Value| {
        s["features"][0]["pts"][0]["z"] = json!(102);
        s["features"][0]["pts"][1]["z"] = json!(102);
    });
    near(z_at(&mut p, 60.0, 77.7), 102.34, 0.02, "follows the line's elevations");
    p.undo();
    near(z_at(&mut p, 60.0, 77.7), 101.34, 0.02, "one undo step takes it back");
    // an arc
    p.change("arc", &mut |s: &mut Value| {
        s["featureTemplates"] = json!([s["featureTemplates"][0].clone()]);
        s["features"][0]["pts"] = json!([{ "x": 20, "y": 80, "z": 101, "b": 0.5 }, { "x": 100, "y": 80, "z": 101 }]);
        s["featureTemplates"][0]["side"] = json!("both");
    });
    let ft_arc = p.state["featureTemplates"][0].clone();
    let arc_rig = p.feature_template_rig(&ft_arc);
    assert!(arc_rig.ok && arc_rig.length > 80.5, "a line with an arc: the length follows the curve ({})", arc_rig.length);
    // problems say so
    p.change("gone", &mut |s: &mut Value| {
        s["features"] = json!([]);
    });
    let gone = item(&mut p, "ft1");
    assert_eq!(gone["problems"].as_array().map(Vec::len), Some(1), "the line deleted: the template says so");
    let _ = p.volumes(1.0);
    // save and reopen, untrusted
    p.change("back", &mut |s: &mut Value| { s["features"] = json!([{ "id": "f1", "name": "Island", "pts": [{ "x": 20, "y": 80, "z": 101 }, { "x": 100, "y": 80, "z": 101 }], "closed": false, "use": "off" }]); });
    let saved = p.to_json();
    let (q, _) = Project::from_json(&saved).expect("opens");
    let pick = |st: &Value| -> Value {
        st["featureTemplates"]
            .as_array()
            .map(|a| a.iter().map(|x| json!([x["id"], x["line"], x["tpl"], x["side"]])).collect())
            .unwrap_or_default()
    };
    assert_eq!(js_stringify(&pick(&q.state)), js_stringify(&pick(&p.state)), "feature templates survive Save and reopen");
    let old = site();
    assert!(old.to_json().get("featureTemplates").is_none(), "an older project writes no new key");
    let c = ft::clean_feature_template(Some(
        &json!({ "id": "ft<9", "name": "x\u{1}y", "line": "f1", "tpl": "tp3", "side": "up", "cut": -3, "fill": "x", "from": 5 }),
    ))
    .expect("clean");
    assert!(
        c["id"].is_null() && c["side"] == json!("both") && c.get("cut").is_none() && c.get("fill").is_none() && c["from"] == json!(5.0),
        "untrusted data is cleaned: {c}"
    );
    assert!(ft::clean_feature_template(Some(&json!({ "line": "<b>", "tpl": "tp3" }))).is_none());
    assert!(ft::clean_feature_template(Some(&json!(5))).is_none());
}

#[test]
fn a_template_in_a_feature_group() {
    let mut p = site();
    p.change("line", &mut |s: &mut Value| {
        s["pads"] = json!([]);
        if let Some(a) = s["templates"].as_array_mut() {
            a.push(tpl("curb", "tp3"));
        }
        if let Some(a) = s["features"].as_array_mut() {
            a.push(json!({ "id": "f1", "name": "Island", "pts": [{ "x": 20, "y": 80, "z": 101 }, { "x": 100, "y": 80, "z": 101 }], "closed": false, "use": "off" }));
        }
        s["featureTemplates"] = json!([{ "id": "ft1", "name": "Curb", "line": "f1", "tpl": "tp3", "side": "both", "on": true }]);
        s["featureGroups"] = json!([{ "id": "fg1", "name": "Island group", "on": true, "members": [{ "kind": "template", "id": "ft1" }], "boundary": null }]);
    });
    let g = p.state["featureGroups"][0].clone();
    let b = p.group_built(&g);
    assert!(b.surface.is_some() && b.problems.is_empty(), "the group has a surface made of the template's lines: {:?}", b.problems);
    let s = b.surface.as_ref().expect("surface");
    near(s.z_at(60.0, 82.3).unwrap_or(f64::NAN), 101.34, 0.02, "curb top is in it");
    near(s.z_at(60.0, 82.0).unwrap_or(f64::NAN), 100.84, 0.02, "flow line is in it");
    let (q, _) = Project::from_json(&p.to_json()).expect("opens");
    assert_eq!(q.state["featureGroups"][0]["members"][0]["kind"], json!("template"));
    assert_eq!(q.state["featureGroups"][0]["members"][0]["id"], json!("ft1"), "the template member survives Save and reopen");
    let ftg = p.state["featureTemplates"][0].clone();
    let lines = p.feature_template_lines(&ftg);
    assert!(
        lines.len() >= 5,
        "the template makes its design lines (CL, flow line, top, daylight): {:?}",
        lines.iter().map(|l| l["name"].clone()).collect::<Vec<_>>()
    );
}

#[test]
fn where_the_sections_fall() {
    let base = |pts2: Value, extra: Value, size: f64| -> Project {
        let mut p = Project::new();
        let mut pts = Vec::new();
        let mut n = 1usize;
        let mut x = -20.0;
        while x <= size {
            let mut y = 0.0;
            while y <= 200.0 {
                pts.push(cc_civil::points::Pt { n: n.to_string(), x, y, z: Some(100.0), d: "G".into(), blk: None });
                n += 1;
                y += 10.0;
            }
            x += 10.0;
        }
        p.set_points(pts, "ground");
        p.change("ft", &mut |s: &mut Value| {
            s["templates"] = json!([tpl("curb", "tp3")]);
            let mut f = json!({ "id": "f1", "name": "Island", "pts": pts2, "closed": false, "use": "off" });
            if let (Some(o), Some(e)) = (f.as_object_mut(), extra.as_object()) {
                for (k, v) in e {
                    o.insert(k.clone(), v.clone());
                }
            }
            s["features"] = json!([f]);
            s["featureTemplates"] = json!([{ "id": "ft1", "name": "Curb", "line": "f1", "tpl": "tp3", "side": "both", "on": true }]);
        });
        p
    };
    let line = json!([{ "x": 20, "y": 80, "z": 101 }, { "x": 100, "y": 80, "z": 101 }]);
    let mut p = base(line.clone(), json!({}), 200.0);
    assert!(same(&stas(&mut p), &[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0], 1e-6), "a section every 10 ft: {:?}", stas(&mut p));
    // the line's own stroking interval
    let mut q = base(line.clone(), json!({ "stroke": 4 }), 200.0);
    let expect: Vec<f64> = (0..=20).map(|i| i as f64 * 4.0).collect();
    assert!(same(&stas(&mut q), &expect, 1e-6), "interval 4: {:?}", stas(&mut q));
    let mut z0 = base(line.clone(), json!({ "stroke": 0 }), 200.0);
    assert!(same(&stas(&mut z0), &[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0], 1e-6), "interval 0 (off) keeps 10 ft");
    let mut z25 = base(line.clone(), json!({ "stroke": 25 }), 200.0);
    assert!(same(&stas(&mut z25), &[0.0, 25.0, 50.0, 75.0, 80.0], 1e-6), "interval 25: {:?}", stas(&mut z25));
    near(z_at(&mut q, 60.0, 82.3), 101.34, 0.02, "the curb is built the same");
    let (back, _) = Project::from_json(&q.to_json()).expect("opens");
    let mut back = back;
    assert!(same(&stas(&mut back), &stas(&mut q), 1e-6), "the interval is the line's own key: it survives Save and reopen");
    // a section at every corner
    let l = json!([{ "x": 20, "y": 80, "z": 101 }, { "x": 53, "y": 80, "z": 101 }, { "x": 53, "y": 120, "z": 101 }]);
    let mut lp = base(l.clone(), json!({}), 200.0);
    assert!(same(&stas(&mut lp), &[0.0, 10.0, 20.0, 30.0, 33.0, 40.0, 50.0, 60.0, 70.0, 73.0], 1e-6), "corner at 33: {:?}", stas(&mut lp));
    let l2 = json!([{ "x": 20, "y": 80, "z": 101 }, { "x": 60.004, "y": 80, "z": 101 }, { "x": 60.004, "y": 119.996, "z": 101 }]);
    let mut l2p = base(l2, json!({}), 200.0);
    let s2 = stas(&mut l2p);
    assert_eq!(
        s2.iter().filter(|v| (**v - 40.0).abs() < 0.01).count(),
        1,
        "a corner 0.004 ft from a grid station: one section there: {s2:?}"
    );
    assert!(s2.windows(2).all(|w| w[1] - w[0] >= 0.01 - 1e-9), "no two sections closer than 0.01 ft: {s2:?}");
    let l3 = json!([{ "x": 20, "y": 80, "z": 101 }, { "x": 40, "y": 80, "z": 101 }, { "x": 60, "y": 80, "z": 102 }, { "x": 100, "y": 80, "z": 102 }]);
    let mut l3p = base(l3, json!({}), 200.0);
    assert!(
        same(&stas(&mut l3p), &[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0], 1e-6),
        "a vertex on the grid is one section: {:?}",
        stas(&mut l3p)
    );
    let mut l4 = base(l, json!({ "stroke": 12 }), 200.0);
    assert!(
        same(&stas(&mut l4), &[0.0, 12.0, 24.0, 33.0, 36.0, 48.0, 60.0, 72.0, 73.0], 1e-6),
        "corner plus the 12 ft interval: {:?}",
        stas(&mut l4)
    );
    // the start and end of a curve
    let arc_len = std::f64::consts::FRAC_PI_2 * 30.0;
    let arc = json!([{ "x": 20, "y": 80, "z": 101, "b": (std::f64::consts::PI / 8.0).tan() }, { "x": 50, "y": 110, "z": 101 }, { "x": 80, "y": 110, "z": 101 }]);
    let mut ap = base(arc, json!({}), 200.0);
    let s = stas(&mut ap);
    let pt = s.iter().copied().find(|v| (*v - arc_len).abs() <= 0.01);
    assert!(
        pt.is_some() && s.iter().filter(|v| (**v - arc_len).abs() < 0.5).count() == 1,
        "the end of the arc (PT) has a section at its station: {s:?}"
    );
    assert!(
        s.first().is_some_and(|v| *v == 0.0) && s.last().is_some_and(|v| (*v - (arc_len + 30.0)).abs() <= 0.01),
        "the start and end of the line are there: {s:?}"
    );
    assert!(s.windows(2).all(|w| w[1] - w[0] > 0.0099), "no duplicates: {s:?}");
    // a cap on the number of sections
    let long = json!([{ "x": 0, "y": 80, "z": 101 }, { "x": 30000, "y": 80, "z": 101 }]);
    let mut longp = base(long, json!({ "stroke": 0.5 }), 200.0);
    let ftl = longp.state["featureTemplates"][0].clone();
    let rig = longp.feature_template_rig(&ftl);
    let step = rig.asm.as_ref().and_then(|a| a.station_step).unwrap_or(0.0);
    assert!(
        rig.ok && step >= 30000.0 / 4000.0 - 1e-9,
        "an interval of 0.5 ft on a 30,000 ft line is held to length / 4000 = 7.5 ft ({step})"
    );
}
