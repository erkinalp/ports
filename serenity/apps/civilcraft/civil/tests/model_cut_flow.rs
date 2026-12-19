//! The model cut beyond the two ground lines (model-cut.js, 0.12 #2116) and the terrain templates it drapes
//! (project terrainTemplates / sections bands): terrain template on a pad, section bands and the bottom surface's fill,
//! the free section through pads / pipes / structures / feature lines / alignments / parcels / masses, the SVG and CSV.

use cc_civil::geo::P2;
use cc_civil::js::J;
use cc_civil::model_cut as mc;
use cc_civil::project::Project;
use cc_civil::templates as tp;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!(a.is_finite() && b.is_finite() && (a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Value {
    json!([{ "x": x0, "y": y0 }, { "x": x1, "y": y0 }, { "x": x1, "y": y1 }, { "x": x0, "y": y1 }])
}
fn shoelace(poly: &Value) -> f64 {
    let p = poly.as_array().cloned().unwrap_or_default();
    let mut s = 0.0;
    for i in 0..p.len() {
        let a = p.get(i).cloned().unwrap_or(Value::Null);
        let b = p.get((i + 1) % p.len()).cloned().unwrap_or(Value::Null);
        s += a["o"].as_f64().unwrap_or(0.0) * b["z"].as_f64().unwrap_or(0.0)
            - b["o"].as_f64().unwrap_or(0.0) * a["z"].as_f64().unwrap_or(0.0);
    }
    (s / 2.0).abs()
}
fn site(surface: &str) -> Project {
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
    let mut topsoil = tp::example_templates("ft")
        .into_iter()
        .find(|x| x.get("kind").and_then(Value::as_str) == Some("terrain") && x.get("id").and_then(Value::as_str) == Some("ex-topsoil"))
        .expect("topsoil");
    if let Some(o) = topsoil.as_object_mut() {
        o.insert("id".into(), json!("tp1"));
        o.insert("source".into(), json!("project"));
    }
    p.change("all", &mut |s: &mut Value| {
        if let Some(a) = s["pads"].as_array_mut() {
            a.push(json!({ "id": "p1", "name": "Pad", "pts": sq(40.0, 40.0, 80.0, 80.0), "z": 102.0, "cut": 2.0, "fill": 2.0 }));
        }
        s["templates"] = json!([topsoil]);
        s["terrainTemplates"] = json!([{ "id": "tt1", "name": "Topsoil on the pad", "tpl": "tp1", "surface": surface, "clip": { "kind": "pad", "id": "p1" } }]);
        if let Some(a) = s["alignments"].as_array_mut() {
            a.push(json!({ "id": "a1", "name": "Road", "start": 0, "pis": [{ "x": 0, "y": 60, "r": 0 }, { "x": 200, "y": 60, "r": 0 }], "pvis": [], "sampling": { "step": 20, "left": 40, "right": 40, "extra": [] }, "corridor": null }));
        }
    });
    p
}
fn line() -> Vec<P2> {
    vec![P2 { x: 20.0, y: 60.0 }, P2 { x: 160.0, y: 60.0 }]
}

#[test]
fn a_terrain_template_on_a_pad_in_the_alignment_sections() {
    let mut p = site("fg");
    let a = p.state["alignments"][0].clone();
    let r = p.terrain_results();
    let q = r[0].get("q").cloned().unwrap_or(Value::Null);
    let layers = q.get("layers").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(layers.len(), 1, "the default topsoil template: one layer");
    near(layers[0]["t"].as_f64().unwrap_or(f64::NAN), 0.5, 1e-12, "0.5 ft");
    near(layers[0]["top"].as_f64().unwrap_or(f64::NAN), 0.0, 1e-12, "just below the surface");
    assert_eq!(q["ok"], json!(true), "the q on the pad: {q}");
    let set = p.sections(&a).expect("sections");
    let s60 = set.sections.iter().find(|s| (s.sta - 60.0).abs() < 1e-6).map(J::j).unwrap_or(Value::Null);
    let bands = s60.get("bands").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(bands.len(), 1, "station 60 crosses the pad: one template");
    assert_eq!(bands[0]["id"], json!("tt1"));
    let bb = bands[0]["bands"][0].clone();
    let polys = bb["polys"].as_array().cloned().unwrap_or_default();
    assert_eq!(polys.len(), 1, "one piece");
    let os: Vec<f64> = polys[0].as_array().cloned().unwrap_or_default().iter().filter_map(|q| q["o"].as_f64()).collect();
    let zs: Vec<f64> = polys[0].as_array().cloned().unwrap_or_default().iter().filter_map(|q| q["z"].as_f64()).collect();
    near(os.iter().copied().reduce(f64::min).unwrap_or(f64::NAN), -20.0, 1e-6, "from 20 left");
    near(os.iter().copied().reduce(f64::max).unwrap_or(f64::NAN), 20.0, 1e-6, "to 20 right");
    near(zs.iter().copied().reduce(f64::max).unwrap_or(f64::NAN), 102.0, 1e-6, "top at the pad (102)");
    near(zs.iter().copied().reduce(f64::min).unwrap_or(f64::NAN), 101.5, 1e-6, "bottom 101.5");
    near(shoelace(&polys[0]), 20.0, 1e-9, "area in the section: 40 x 0.5 = 20");
    let lay = s60.get("layers").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(
        lay.iter().filter(|l| l["tt"] == json!(true)).count() >= 4,
        "drawn by the section view and the section sheets: {} / {}",
        lay.len(),
        s60
    );
    let edge = set.sections.iter().find(|s| (s.sta - 20.0).abs() < 1e-6).map(J::j).unwrap_or(Value::Null);
    assert!(edge.get("bands").is_none(), "station 20 misses the pad: no bands");
    assert!(
        !edge.get("layers").and_then(Value::as_array).cloned().unwrap_or_default().iter().any(|l| l["tt"] == json!(true)),
        "station 20 misses the pad: no layer lines"
    );
    // the layer's bottom is part of the bottom surface (default): fill is 0.5 x 40 = 20 less; to the top it is as without
    let mut q0 = site("fg");
    q0.change("none", &mut |s: &mut Value| {
        if let Some(o) = s.as_object_mut() {
            o.remove("terrainTemplates");
        }
    });
    let a0 = q0.state["alignments"][0].clone();
    let set0 = q0.sections(&a0).expect("sections");
    let s60b = set0.sections.iter().find(|s| (s.sta - 60.0).abs() < 1e-6).map(J::j).unwrap_or(Value::Null);
    let fill_top = s60["fillTop"].as_f64().unwrap_or(f64::NAN);
    let fill_low = s60["fill"].as_f64().unwrap_or(f64::NAN);
    let fill_old = s60b["fill"].as_f64().unwrap_or(f64::NAN);
    near(fill_top, fill_old, 1e-9, "to the bottom surface the fill is 20 less; the top surface's is unchanged");
    near(fill_low, fill_old - 20.0, 1e-9, "20 less");
    assert!(fill_low > 0.0, "still a fill ({fill_low})");
    // on the existing ground instead: the same stretch, at 100 and 99.5
    let mut e = site("eg");
    let ae = e.state["alignments"][0].clone();
    let sete = e.sections(&ae).expect("sections");
    let s60e = sete.sections.iter().find(|s| (s.sta - 60.0).abs() < 1e-6).map(J::j).unwrap_or(Value::Null);
    let pe = s60e["bands"][0]["bands"][0]["polys"][0].clone();
    let zs: Vec<f64> = pe.as_array().cloned().unwrap_or_default().iter().filter_map(|v| v["z"].as_f64()).collect();
    near(zs.iter().copied().reduce(f64::max).unwrap_or(f64::NAN), 100.0, 1e-6, "set on the existing ground: top 100");
    near(zs.iter().copied().reduce(f64::min).unwrap_or(f64::NAN), 99.5, 1e-6, "bottom 99.5");
    // the template changes: the sections follow
    p.change("whole", &mut |s: &mut Value| {
        s["terrainTemplates"][0]["clip"] = Value::Null;
    });
    let set2 = p.sections(&a).expect("sections");
    let s20 = set2.sections.iter().find(|s| (s.sta - 20.0).abs() < 1e-6).map(J::j).unwrap_or(Value::Null);
    let w = s20["bands"][0]["bands"][0]["polys"].clone();
    let os: Vec<f64> = w
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .flat_map(|poly| poly.as_array().cloned().unwrap_or_default())
        .filter_map(|v| v["o"].as_f64())
        .collect();
    near(
        os.iter().copied().reduce(f64::min).unwrap_or(f64::NAN),
        -40.0,
        1e-6,
        "no shape (the whole terrain): the layer runs the whole sample line",
    );
    near(os.iter().copied().reduce(f64::max).unwrap_or(f64::NAN), 40.0, 1e-6, "to the right");
}

#[test]
fn the_model_cut_through_everything() {
    let mut p = site("fg");
    p.change("more", &mut |s: &mut Value| {
        s["network"] = json!({ "name": "Storm", "type": "storm", "rules": { "minSlope": 0.005, "minCover": 2, "minDrop": 0.1 },
            "structures": [{ "id": "s1", "name": "MH-1", "x": 100, "y": 40, "rim": null, "sumpDepth": 0, "dia": 48 }, { "id": "s2", "name": "MH-2", "x": 100, "y": 80, "rim": null, "sumpDepth": 0, "dia": 48 }, { "id": "s3", "name": "MH-3", "x": 120, "y": 60, "rim": 100.5, "sumpDepth": 1, "dia": 48 }],
            "pipes": [{ "id": "pp1", "name": "P-1", "from": "s1", "to": "s2", "dia": 12, "invUp": 96, "invDn": 95 }] });
        if let Some(a) = s["features"].as_array_mut() {
            a.push(json!({ "id": "f1", "name": "Curb", "pts": [{ "x": 110, "y": 50, "z": 101 }, { "x": 110, "y": 70, "z": 103 }], "closed": false, "use": "off", "daylight": false, "cut": 2, "fill": 2 }));
        }
        if let Some(a) = s["parcels"].as_array_mut() {
            a.push(json!({ "id": "r1", "name": "Lot 1", "pts": sq(125.0, 50.0, 135.0, 70.0) }));
        }
        if let Some(a) = s["masses"].as_array_mut() {
            a.push(json!({ "id": "m1", "name": "Shed", "pts": sq(140.0, 55.0, 148.0, 65.0), "floors": 2, "floorHeight": 10, "base": "stepped", "ground": "eg", "use": "", "parcel": null }));
        }
        if let Some(a) = s["alignments"].as_array_mut() {
            a.push(json!({ "id": "a2", "name": "Cross St", "start": 0, "pis": [{ "x": 90, "y": 0, "r": 0 }, { "x": 90, "y": 160, "r": 0 }], "pvis": [{ "sta": 0, "z": 105, "L": 0 }, { "sta": 160, "z": 105, "L": 0 }], "sampling": null, "corridor": null }));
        }
    });
    let ln = line();
    let cut = mc::model_cut(&mut p, &ln);
    let length = cut["length"].as_f64().unwrap_or(f64::NAN);
    near(length, 140.0, 1e-6, "the line is 140 long");
    assert_eq!(cut["ground"].as_array().map(Vec::len), Some(1), "one run of ground");
    assert_eq!(cut["design"].as_array().map(Vec::len), Some(1), "one of design");
    let d = cut["design"][0].as_array().cloned().unwrap_or_default();
    near(d.first().and_then(|x| x["o"].as_f64()).unwrap_or(f64::NAN), 16.0, 1e-6, "the design runs from 16 (the daylight lines)");
    near(d.last().and_then(|x| x["o"].as_f64()).unwrap_or(f64::NAN), 64.0, 1e-6, "to 64");
    let band = cut["bands"][0]["bands"][0]["polys"][0].clone();
    let os: Vec<f64> = band.as_array().cloned().unwrap_or_default().iter().filter_map(|q| q["o"].as_f64()).collect();
    near(os.iter().copied().reduce(f64::min).unwrap_or(f64::NAN), 20.0, 1e-6, "the topsoil layer from 20");
    near(os.iter().copied().reduce(f64::max).unwrap_or(f64::NAN), 60.0, 1e-6, "to 60 on the pad");
    near(shoelace(&band), 20.0, 1e-9, "40 x 0.5 = 20 in the cut");
    let els = cut["elements"].as_array().cloned().unwrap_or_default();
    let ek = |kind: &str| -> Vec<Value> { els.iter().filter(|e| e["kind"] == json!(kind)).cloned().collect() };
    let pads = ek("pad");
    assert_eq!(pads.len(), 2, "pad edges at 20 and 60");
    near(pads[0]["o"].as_f64().unwrap_or(f64::NAN), 20.0, 1e-6, "first pad edge");
    near(pads[1]["o"].as_f64().unwrap_or(f64::NAN), 60.0, 1e-6, "second pad edge");
    assert!(pads.iter().all(|e| (e["z"].as_f64().unwrap_or(0.0) - 102.0).abs() < 1e-6), "pad edges at 102");
    let day = ek("daylight");
    assert_eq!(day.len(), 2, "daylight lines at 16 and 64");
    near(day[0]["o"].as_f64().unwrap_or(f64::NAN), 16.0, 1e-4, "daylight at 16");
    near(day[1]["o"].as_f64().unwrap_or(f64::NAN), 64.0, 1e-4, "daylight at 64");
    assert!(day.iter().all(|e| (e["z"].as_f64().unwrap_or(0.0) - 100.0).abs() < 1e-6), "on the ground (100)");
    let pipe = &ek("pipe")[0];
    near(pipe["o"].as_f64().unwrap_or(f64::NAN), 80.0, 1e-6, "the pipe at 80");
    near(pipe["z"].as_f64().unwrap_or(f64::NAN), 95.5, 1e-6, "invert 95.5");
    near(pipe["dia"].as_f64().unwrap_or(f64::NAN), 1.0, 1e-6, "1 ft across");
    near(pipe["crown"].as_f64().unwrap_or(f64::NAN), 96.5, 1e-6, "crown 96.5");
    let st = ek("structure");
    assert_eq!(st.len(), 1, "the structure on the line");
    assert_eq!(st[0]["name"], json!("MH-3"));
    near(st[0]["o"].as_f64().unwrap_or(f64::NAN), 100.0, 1e-6, "at 100");
    near(st[0]["z"].as_f64().unwrap_or(f64::NAN), 100.5, 1e-6, "rim 100.5");
    near(st[0]["w"].as_f64().unwrap_or(f64::NAN), 4.0, 1e-6, "48 in = 4 ft wide");
    let feat = ek("feature");
    assert_eq!(feat.len(), 1, "the feature line at 90");
    near(feat[0]["o"].as_f64().unwrap_or(f64::NAN), 90.0, 1e-6, "at 90");
    near(feat[0]["z"].as_f64().unwrap_or(f64::NAN), 102.0, 1e-6, "elevation 102");
    let al = ek("alignment");
    assert_eq!(al.len(), 1, "the crossing alignment at 70");
    assert_eq!(al[0]["id"], json!("a2"));
    near(al[0]["o"].as_f64().unwrap_or(f64::NAN), 70.0, 1e-4, "at 70");
    near(al[0]["sta"].as_f64().unwrap_or(f64::NAN), 60.0, 1e-4, "its station 60");
    near(al[0]["z"].as_f64().unwrap_or(f64::NAN), 105.0, 1e-6, "profile 105");
    let pc = ek("parcel");
    assert_eq!(pc.len(), 2, "parcel lines at 105 and 115");
    near(pc[0]["o"].as_f64().unwrap_or(f64::NAN), 105.0, 1e-6, "at 105");
    near(pc[1]["o"].as_f64().unwrap_or(f64::NAN), 115.0, 1e-6, "at 115");
    assert!(pc[0]["z"].is_null(), "parcel has no elevation of its own");
    near(pc[0]["zd"].as_f64().unwrap_or(f64::NAN), 100.0, 1e-6, "marked on the ground");
    let m = &ek("mass")[0];
    near(m["o"].as_f64().unwrap_or(f64::NAN), 120.0, 1e-6, "the mass from 120");
    near(m["o1"].as_f64().unwrap_or(f64::NAN), 128.0, 1e-6, "to 128");
    near(m["z"].as_f64().unwrap_or(f64::NAN), 120.0, 1e-3, "top 120 (ground floor 100 + 2 x 10)");
    near(m["z0"].as_f64().unwrap_or(f64::NAN), 100.0, 1e-6, "ground floor 100");
    assert!(els.iter().enumerate().all(|(i, e)| e["n"] == json!(i + 1)), "numbered in order along the line");
    assert!(els.windows(2).all(|w| w[1]["o"].as_f64().unwrap_or(0.0) >= w[0]["o"].as_f64().unwrap_or(0.0)), "ordered along the line");
    // the SVG
    let svg = mc::model_cut_svg(&cut, "ft", 0.0, true);
    for kind in ["band", "pipe", "structure", "mass", "feature", "parcel"] {
        assert!(svg.contains(&format!("data-cut=\"{kind}\"")), "the drawing has {kind}");
    }
    assert_eq!(svg.matches("data-cut-n=").count(), els.len(), "every element numbered");
    let plain = mc::model_cut_svg(&cut, "ft", 0.0, false);
    assert!(!plain.contains("data-cut="), "switched off: the plain two-line section");
    // the CSV
    let csv = mc::model_cut_csv(&cut, "ft");
    assert!(csv.contains("Terrain template layers\r\n"), "CSV lists the layers: {csv}");
    assert!(csv.contains("Topsoil on the pad,") && csv.contains(",20,60,0.5\r\n"), "the layer 20 to 60, 0.5 thick: {csv}");
    assert!(csv.contains(",Pipe,P-1,80,95.5,"), "the pipe row");
    assert!(csv.contains(",Building mass,Shed,120,120,"), "the mass row");
    // a name that a spreadsheet would run as a formula is quoted
    p.change("evil", &mut |s: &mut Value| {
        s["features"][0]["name"] = json!("=HYPERLINK(\"x\")");
    });
    let csv2 = mc::model_cut_csv(&mc::model_cut(&mut p, &ln), "ft").replace('"', "");
    assert!(csv2.contains(",'=HYPERLINK"), "a name starting with = is written with a leading quote");
    // materials: corridor components and terrain layers
    let mats = p.materials();
    assert!(
        mats.iter().any(|r| r["source"] == json!("terrain")
            && r["id"] == json!("tt1")
            && r["where"] == json!("below")
            && (r["t"].as_f64().unwrap_or(0.0) - 0.5).abs() < 1e-12),
        "the terrain layer in materials: {mats:?}"
    );
}
