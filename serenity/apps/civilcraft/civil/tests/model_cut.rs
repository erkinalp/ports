//! cc-civil's `model-cut.js` pure helpers against the frozen 0.14.0 test `tests/bin/test-civilcraft-modelcut.mjs`
//! § "A layer across a stretch of a surface" (template bands, band segments, line crossings), plus the element words
//! and the model-cut CSV. `modelCut` itself (the project objects cut by the line, the SVG) awaits its modules.

use cc_civil::geo::P2;
use cc_civil::model_cut as mc;
use cc_civil::sections::OZ;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b}");
}
fn shoelace(poly: &Value) -> f64 {
    let p = poly.as_array().cloned().unwrap_or_default();
    let mut s = 0.0;
    for i in 0..p.len() {
        let a = p.get(i).cloned().unwrap_or(Value::Null);
        let b = p.get((i + 1) % p.len()).cloned().unwrap_or(Value::Null);
        s += a["o"].as_f64().unwrap_or(0.0) * b["z"].as_f64().unwrap_or(0.0)
            - b["o"].as_f64().unwrap_or(0.0) * a["z"].as_f64().unwrap_or(0.0);
        let _ = a;
    }
    (s / 2.0).abs()
}

#[test]
fn a_layer_across_a_stretch_of_a_surface() {
    // the surface climbs from 100 at 0 to 101 at 10 (0.1 per unit); the layer is the 0.5 below it, between 2 and 6
    let runs = vec![vec![OZ { o: 0.0, z: 100.0 }, OZ { o: 10.0, z: 101.0 }]];
    let layers = vec![json!({ "k": 0, "name": "Topsoil", "kind": "topsoil", "top": 0.0, "bottom": -0.5, "t": 0.5 })];
    let b = mc::template_bands(&runs, &[[2.0, 6.0]], &layers);
    assert_eq!(b.len(), 1, "one layer");
    let polys = b[0]["polys"].as_array().cloned().unwrap_or_default();
    assert_eq!(polys.len(), 1, "one piece");
    let poly = &polys[0];
    assert_eq!(poly.as_array().map(Vec::len), Some(4), "one four-cornered piece");
    near(poly[0]["o"].as_f64().unwrap_or(0.0), 2.0, 1e-9, "top starts at o 2");
    near(poly[0]["z"].as_f64().unwrap_or(0.0), 100.2, 1e-9, "top z 100.2");
    near(poly[1]["o"].as_f64().unwrap_or(0.0), 6.0, 1e-9, "top ends at o 6");
    near(poly[1]["z"].as_f64().unwrap_or(0.0), 100.6, 1e-9, "top z 100.6");
    near(poly[2]["z"].as_f64().unwrap_or(0.0), 100.1, 1e-9, "bottom 100.1");
    near(poly[3]["z"].as_f64().unwrap_or(0.0), 99.7, 1e-9, "bottom 99.7");
    near(shoelace(poly), 2.0, 1e-9, "area in the section: 4 long x 0.5 thick = 2");
    let seg = mc::band_segments(&b, "tt1");
    assert_eq!(seg.len(), 4, "top, bottom and the two ends");
    assert!(seg.iter().all(|s| s["tt"] == json!(true) && s["code"] == json!("TT:tt1")), "as section layer lines");
    let l = vec![P2 { x: 0.0, y: 0.0 }, P2 { x: 10.0, y: 0.0 }];
    let p = vec![P2 { x: 5.0, y: -1.0 }, P2 { x: 5.0, y: 3.0 }];
    let x = mc::line_crossings(&l, &p, false);
    assert_eq!(x.len(), 1, "one crossing");
    near(x[0]["o"].as_f64().unwrap_or(0.0), 5.0, 1e-9, "5 along the section line");
    near(x[0]["u"].as_f64().unwrap_or(0.0), 0.25, 1e-9, "a quarter of the way along the other line");
    // a closed polyline counts its closing segment; a segment ending at the point counts once (u < 1)
    let sq = vec![P2 { x: 2.0, y: -1.0 }, P2 { x: 8.0, y: -1.0 }, P2 { x: 8.0, y: 1.0 }, P2 { x: 2.0, y: 1.0 }];
    let xc = mc::line_crossings(&l, &sq, true);
    assert_eq!(xc.len(), 2, "two crossings of the square");
    near(xc[0]["o"].as_f64().unwrap_or(0.0), 2.0, 1e-9, "first at 2");
    near(xc[1]["o"].as_f64().unwrap_or(0.0), 8.0, 1e-9, "second at 8");
}

#[test]
fn element_words_and_the_csv() {
    let pipe = json!({ "kind": "pipe", "size": 12, "z": null });
    let d = mc::element_detail(&pipe, "ft");
    assert!(d.contains("12") && d.contains("in"), "pipe with no invert: {d}");
    let pipe = json!({ "kind": "pipe", "size": 12, "z": 95.5, "crown": 96.5 });
    let d = mc::element_detail(&pipe, "ft");
    assert!(d.contains("96.5") && d.contains("12"), "pipe: {d}");
    let st = json!({ "kind": "structure", "z0": 99.5, "z": 100.5 });
    let d = mc::element_detail(&st, "ft");
    assert!(d.contains("99.5") && d.contains("1") && d.contains("ft"), "structure: {d}");
    let al = json!({ "kind": "alignment", "sta": 60.5 });
    let d = mc::element_detail(&al, "ft");
    assert!(d.contains("60.5"), "alignment: {d}");
    let mass = json!({ "kind": "mass", "o": 10.0, "o1": 25.0, "floors": 2.0 });
    let d = mc::element_detail(&mass, "ft");
    assert!(d.contains("15") && d.contains("2"), "mass: {d}");
    assert_eq!(mc::element_detail(&json!({ "kind": "parcel", "z": null }), "ft"), "", "a parcel has no words");

    let sec = json!({
        "length": 10.0,
        "ground": [[{ "o": 0, "z": 100 }, { "o": 10, "z": 101 }]],
        "design": [[{ "o": 2, "z": 102 }, { "o": 6, "z": 102 }]],
        "cut": 0.0, "fill": 0.0, "parts": [], "marks": [],
        "bands": [{ "id": "tt1", "name": "Topsoil on the pad", "bands": [{ "name": "Topsoil", "kind": "topsoil", "t": 0.5,
            "polys": [[{ "o": 2, "z": 100.2 }, { "o": 6, "z": 100.6 }, { "o": 6, "z": 100.1 }, { "o": 2, "z": 99.7 }]] }] }],
        "elements": [{ "n": 1, "kind": "pad", "name": "=HYPERLINK(\"x\")", "o": 20.0, "z": 102.0 }]
    });
    let csv = mc::model_cut_csv(&sec, "ft");
    let rows: Vec<&str> = csv.split("\r\n").collect();
    assert_eq!(rows[0], "Distance (ft),Ground,Design", "the free section's table first");
    assert!(rows.contains(&"Terrain template layers"), "the layers heading");
    assert!(rows.iter().any(|r| r.starts_with("Topsoil on the pad,Topsoil,2,6,0.5")), "the layer row: {csv}");
    assert!(rows.contains(&"Model elements cut by the line"), "the elements heading");
    assert!(csv.replace('"', "").contains(",'=HYPERLINK"), "a name starting with = is written with a leading quote");
    assert!(rows.iter().any(|r| r.starts_with("1,Pad") && r.contains("HYPERLINK")), "the element row with its kind word: {csv}");
    assert!(csv.ends_with("\r\n"));
}
