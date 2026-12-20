//! pv/pv.js's module table (0.8 EG.15): `STARTER_MODULE` and `cleanModule` (positive numbers, Vmp < Voc, Imp < Isc,
//! the temperature coefficients in range with their defaults, a missing id / name fallbacks).

use cc_civil::pv::{
    array_kwp, basis_of, basis_of_normal, clean_module, clean_modules, fit_face, frame_of, modules_csv, parse_modules_csv, plane_normal,
    roof_faces, starter_inverter, starter_module, tilt_azimuth_of,
};
use serde_json::{Value, json};

fn errs(v: &Value) -> Vec<String> {
    v["errors"].as_array().unwrap().iter().filter_map(|e| e.as_str().map(str::to_string)).collect()
}

#[test]
fn the_module_csv_round_trips_and_the_array_kwp() {
    let s = starter_module();
    let cleaned = clean_module(Some(&s))["module"].clone();
    let csv = modules_csv(&[cleaned.clone()]);
    let mut lines = csv.split('\n');
    assert_eq!(
        lines.next().unwrap(),
        "id,name,wp,voc,vmp,isc,imp,beta_voc_pct,beta_vmp_pct,gamma_pmax_pct,alpha_isc_pct,noct,length_mm,width_mm,thickness_mm"
    );
    assert_eq!(lines.count(), 1, "one module row");
    let back = parse_modules_csv(&csv);
    assert!(back["errors"].as_array().unwrap().is_empty(), "{back}");
    let ms = back["modules"].as_array().unwrap();
    assert_eq!(ms.len(), 1);
    assert_eq!(ms[0]["id"], json!("starter-400"));
    assert_eq!(ms[0]["wp"].as_f64(), Some(400.0));
    assert!((ms[0]["betaVoc"].as_f64().unwrap() + 0.0028).abs() < 1e-9, "the percent column parses back");
    assert!((ms[0]["alphaIsc"].as_f64().unwrap() - 0.0005).abs() < 1e-9);
    let bad = parse_modules_csv("id,wp\nm1,400\n");
    assert_eq!(bad["errors"][0]["keys"], json!(["columns"]), "a header without the needed columns");
    assert!(bad["modules"].as_array().unwrap().is_empty());
    assert_eq!(parse_modules_csv("")["errors"][0]["keys"], json!(["columns"]), "no rows → columns error");
    assert_eq!(array_kwp(&[cleaned.clone(), cleaned.clone()], &cleaned), 0.8, "two 400 Wp modules = 0.8 kWp");
    let three = vec![cleaned.clone(), cleaned.clone(), cleaned.clone()];
    assert_eq!(array_kwp(&three, &cleaned), 1.2);
    assert_eq!(array_kwp(&[], &cleaned), 0.0);
}

fn v3(v: &serde_json::Value) -> [f64; 3] {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap()]
}
fn near3(a: [f64; 3], b: [f64; 3], tol: f64, m: &str) {
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= tol, "{m}: {a:?} vs {b:?}");
    }
}

#[test]
fn the_site_frame_and_plane_geometry() {
    let f = frame_of(None);
    assert_eq!(f.north, [0.0, 1.0]);
    assert_eq!(f.east, [1.0, 0.0]);
    let rot = json!({ "north": [1, 0] });
    let f2 = frame_of(Some(&rot));
    assert_eq!(f2.north, [1.0, 0.0]);
    assert_eq!(f2.east, [0.0, -1.0], "east is north turned right");
    let s25 = 25.0_f64.to_radians().sin();
    let c25 = 25.0_f64.to_radians().cos();
    let n = plane_normal(25.0, 180.0, None);
    near3(n, [0.0, -s25, c25], 1e-12, "a plane facing south (az 180) tilted 25");
    let t = tilt_azimuth_of(n, None);
    assert!((t["tilt"].as_f64().unwrap() - 25.0).abs() < 1e-9);
    assert!((t["azimuth"].as_f64().unwrap() - 180.0).abs() < 1e-9);
    assert_eq!(t["flat"], json!(false));
    let flat = tilt_azimuth_of([0.0, 0.0, 1.0], None);
    assert_eq!(flat["flat"], json!(true));
    assert_eq!(flat["azimuth"], serde_json::Value::Null);
    // the basis is orthonormal and u is the horizontal edge
    let b = basis_of(25.0, 180.0, None);
    let (bn, bu, bv) = (v3(&b["n"]), v3(&b["u"]), v3(&b["v"]));
    let dot = |a: [f64; 3], c: [f64; 3]| a[0] * c[0] + a[1] * c[1] + a[2] * c[2];
    assert!(dot(bn, bu).abs() < 1e-12 && dot(bn, bv).abs() < 1e-12 && dot(bu, bv).abs() < 1e-12, "orthonormal");
    assert!((dot(bn, bn) - 1.0).abs() < 1e-12 && (dot(bv, bv) - 1.0).abs() < 1e-12);
    assert_eq!(bu[2], 0.0, "u lies in the horizontal plane");
    assert!(bv[2] > 0.0, "v climbs the slope");
    let flat_b = basis_of(0.0, 180.0, None);
    assert_eq!(v3(&flat_b["u"]), [1.0, 0.0, 0.0], "flat: u east");
    assert_eq!(v3(&flat_b["v"]), [0.0, 1.0, 0.0], "flat: v north");
    let from_n = basis_of_normal(n, None);
    near3(v3(&from_n["n"]), n, 1e-12, "n kept");
    assert!(dot(v3(&from_n["u"]), n).abs() < 1e-12 && dot(v3(&from_n["v"]), n).abs() < 1e-12, "u, v perpendicular to n");
    let flat_n = basis_of_normal([0.0, 0.001, 1.0], None);
    assert_eq!(v3(&flat_n["u"]), [1.0, 0.0, 0.0], "a nearly flat normal gives the flat basis");
}

#[test]
fn the_module_list_and_the_starter_inverter() {
    let inv = starter_inverter();
    assert_eq!(inv["id"], json!("starter-5k"));
    assert_eq!(inv["pacKw"].as_f64(), Some(5.0));
    assert_eq!(inv["mppts"].as_f64(), Some(2.0));
    let list = clean_modules(Some(&json!([
        starter_module(),
        { "id": "m1", "wp": 300, "voc": 40, "vmp": 33, "isc": 9, "imp": 8, "noct": 45, "lengthMm": 1600, "widthMm": 1000 },
        { "id": "starter-400", "wp": 400, "voc": 49.5, "vmp": 41, "isc": 10.3, "imp": 9.76, "noct": 45, "lengthMm": 1722, "widthMm": 1134 },
        { "id": "bad", "wp": -1 }
    ])));
    assert_eq!(list["modules"].as_array().unwrap().len(), 2, "the good rows kept");
    let errs = list["errors"].as_array().unwrap();
    assert_eq!(errs.len(), 2, "a duplicate and a bad row");
    assert_eq!(errs[0]["index"], json!(2));
    assert_eq!(errs[0]["id"], json!("starter-400"));
    assert_eq!(errs[0]["keys"], json!(["duplicate"]));
    assert_eq!(errs[1]["index"], json!(3));
    assert_eq!(errs[1]["id"], json!("bad"));
    assert!(errs[1]["keys"].as_array().unwrap().contains(&json!("wp")));
    assert!(clean_modules(None)["modules"].as_array().unwrap().is_empty());
    assert!(clean_modules(Some(&json!("x")))["errors"].as_array().unwrap().is_empty());
}

#[test]
fn the_starter_module_and_the_module_cleaner() {
    let s = starter_module();
    assert_eq!(s["wp"].as_f64(), Some(400.0));
    assert_eq!(s["id"], json!("starter-400"));
    let c = clean_module(Some(&s));
    assert_eq!(c["ok"], json!(true), "{c}");
    assert!(errs(&c).is_empty());
    assert_eq!(c["module"]["name"], s["name"], "the name kept");
    assert_eq!(c["module"]["starter"], json!(true));
    assert_eq!(c["module"]["thicknessMm"].as_f64(), Some(30.0));
    // a complete row with a missing name takes the id; a blank coefficient takes its default
    let row = clean_module(Some(&json!({ "id": "m1", "wp": 300, "voc": 40, "vmp": 33, "isc": 9, "imp": 8, "noct": 45,
        "lengthMm": 1600, "widthMm": 1000, "betaVoc": "", "gammaPmax": -0.004, "alphaIsc": 0.0004, "iamB0": 0 })));
    assert_eq!(row["ok"], json!(true), "{row}");
    assert_eq!(row["module"]["name"], json!("m1"), "the name falls back to the id");
    assert_eq!(row["module"]["thicknessMm"].as_f64(), Some(30.0), "no thickness → 30 mm");
    assert_eq!(row["module"]["betaVoc"].as_f64(), Some(-0.0028), "a blank betaVoc → its default");
    assert_eq!(row["module"]["betaVmp"].as_f64(), Some(-0.0028), "betaVmp defaults to betaVoc's default");
    // bad rows: missing positives, Vmp >= Voc, Imp >= Isc, a coefficient out of range, no id
    let bad = clean_module(Some(&json!({ "id": "", "wp": -1, "voc": 40, "vmp": 41, "isc": 9, "imp": 9, "noct": 45,
        "lengthMm": 1600, "widthMm": 1000, "iamB0": 0.5 })));
    assert_eq!(bad["ok"], json!(false));
    let e = errs(&bad);
    for k in ["wp", "iamB0", "id", "vmp", "imp"] {
        assert!(e.contains(&k.to_string()), "error {k} in {e:?}");
    }
    let none = clean_module(None);
    assert_eq!(none["ok"], json!(false), "no row is not ok");
    assert!(errs(&none).contains(&"wp".to_string()));
    assert!(errs(&none).contains(&"id".to_string()));
}

#[test]
fn roof_faces_cluster_upward_triangles() {
    // a flat 10 m x 10 m triangle at z = 0 (mm): 50 m2, normal up, flat
    let tris = [0.0, 0.0, 0.0, 10000.0, 0.0, 0.0, 0.0, 10000.0, 0.0];
    let f = roof_faces(&tris, None, None, None, None, None);
    assert_eq!(f.len(), 1, "one face");
    assert_eq!(f[0]["id"], json!("F1"));
    assert_eq!(f[0]["normal"], json!([0.0, 0.0, 1.0]));
    assert_eq!(f[0]["flat"], json!(true));
    assert_eq!(f[0]["azimuth"], serde_json::Value::Null);
    assert_eq!(f[0]["tilt"].as_f64(), Some(0.0));
    assert_eq!(f[0]["areaM2"].as_f64(), Some(50.0));
    let c = f[0]["centroid"].as_array().unwrap();
    assert!((c[0].as_f64().unwrap() - 3333.33).abs() < 0.01 && (c[1].as_f64().unwrap() - 3333.33).abs() < 0.01, "the centroid");
    assert_eq!(f[0]["tris"].as_array().unwrap().len(), 9);
    // two coplanar triangles merge into one cluster
    let two = [0.0, 0.0, 0.0, 10000.0, 0.0, 0.0, 0.0, 10000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 10000.0, 0.0, -10000.0, 5000.0, 0.0];
    assert_eq!(roof_faces(&two, None, None, None, None, None).len(), 1, "coplanar triangles are one face");
    // a vertical wall is skipped (tilt > 80); a tiny face is under the 0.5 m2 minimum
    let wall = [0.0, 0.0, 0.0, 0.0, 10000.0, 0.0, 0.0, 0.0, 10000.0];
    assert!(roof_faces(&wall, None, None, None, None, None).is_empty(), "a vertical triangle is no roof face");
    let tiny = [0.0, 0.0, 0.0, 100.0, 0.0, 0.0, 0.0, 100.0, 0.0];
    assert!(roof_faces(&tiny, None, None, None, None, None).is_empty(), "0.005 m2 is under 0.5");
    assert_eq!(roof_faces(&tiny, None, Some(0.001), None, None, None).len(), 1, "with a lower minimum it is a face");
    // a south-facing 30 degree plane has tilt 30, azimuth 180
    let s30 = 30.0_f64.to_radians().sin();
    let c30 = 30.0_f64.to_radians().cos();
    // build a tilted triangle via two edge vectors in the plane: e1 east, e2 = south uphill (0, -cos30, sin30)
    let e1 = [10000.0, 0.0, 0.0];
    let e2 = [0.0, 10000.0 * c30, 10000.0 * s30];
    let tilted = [0.0, 0.0, 0.0, e1[0], e1[1], e1[2], e2[0], e2[1], e2[2]];
    let ft = roof_faces(&tilted, None, None, None, None, None);
    assert_eq!(ft.len(), 1);
    assert!((ft[0]["tilt"].as_f64().unwrap() - 30.0).abs() < 0.01, "tilt 30: {}", ft[0]["tilt"]);
    assert!((ft[0]["azimuth"].as_f64().unwrap() - 180.0).abs() < 0.01, "azimuth 180: {}", ft[0]["azimuth"]);
    assert_eq!(ft[0]["flat"], json!(false));
}

#[test]
fn fit_face_packs_modules_inside_a_roof() {
    let face = json!({
        "basis": { "n": [0, 0, 1], "u": [1, 0, 0], "v": [0, 1, 0] },
        "centroid": [0, 0, 0],
        "tris": [0, 0, 0, 10000, 0, 0, 10000, 10000, 0, 0, 0, 0, 10000, 10000, 0, 0, 10000, 0]
    });
    let module = clean_module(Some(&starter_module()))["module"].clone();
    let r = fit_face(&face, &module, None, Some(300.0), Some(20.0), None);
    let n = r["count"].as_u64().unwrap();
    assert!((30..=40).contains(&n), "modules in a 10 x 10 m flat face at 300 mm setback: {n}");
    assert_eq!(r["modules"].as_array().unwrap().len() as u64, n);
    assert_eq!(r["across"].as_f64(), Some(1134.0), "portrait across = module width");
    assert_eq!(r["along"].as_f64(), Some(1722.0), "portrait along = module length");
    assert_eq!(r["setbackMm"].as_f64(), Some(300.0));
    let kwp = r["kwp"].as_f64().unwrap();
    let exp = ((n as f64) * 400.0 / 1000.0 * 100.0).round() / 100.0;
    assert!((kwp - exp).abs() < 1e-9, "kwp = count x wp / 1000: {kwp} vs {exp}");
    for m in r["modules"].as_array().unwrap() {
        let c = m["corners"].as_array().unwrap();
        assert_eq!(c.len(), 4);
        for k in 0..3 {
            let v = c[0][k].as_f64().unwrap();
            assert!((-1.0..=10001.0).contains(&v), "a module corner inside the face: {v}");
        }
    }
    // max caps the modules; landscape swaps across and along
    let capped = fit_face(&face, &module, Some("landscape"), Some(300.0), Some(20.0), Some(5));
    assert_eq!(capped["count"].as_u64(), Some(5));
    assert_eq!(capped["across"].as_f64(), Some(1722.0), "landscape across = module length");
    assert_eq!(capped["along"].as_f64(), Some(1134.0));
    assert_eq!(capped["modules"].as_array().unwrap().len(), 5);
    // a face smaller than the module with setback fits none
    let small = json!({ "basis": { "n": [0, 0, 1], "u": [1, 0, 0], "v": [0, 1, 0] }, "centroid": [0, 0, 0],
        "tris": [0, 0, 0, 1000, 0, 0, 0, 1000, 0] });
    let none = fit_face(&small, &module, None, None, None, None);
    assert_eq!(none["count"].as_u64(), Some(0));
    assert!(none["modules"].as_array().unwrap().is_empty());
}
