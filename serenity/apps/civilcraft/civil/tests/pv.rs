//! pv/pv.js's module table (0.8 EG.15): `STARTER_MODULE` and `cleanModule` (positive numbers, Vmp < Voc, Imp < Isc,
//! the temperature coefficients in range with their defaults, a missing id / name fallbacks).

use cc_civil::pv::{
    DAYS_IN_MONTH, KLEIN_DAYS, PvHour, Sky, array_kwp, basis_of, basis_of_normal, clean_module, clean_modules, clear_sky, climate_for,
    daily_extraterrestrial, day_irradiance, fit_face, frame_of, ground_layout, modules_csv, monthly_diffuse_fraction, parse_modules_csv,
    plane_normal, poa, pv_site, pv_sun_position, roof_faces, sky_of, solar_to_clock, starter_inverter, starter_module, sun_at,
    tilt_azimuth_of, winter_pitch,
};
use cc_civil::pv_shade::{Frac, Obstructions, beam_loss, blocked, obstructions, sample_points, shade_grid, table_tris};
use cc_civil::pv_yield::{
    DEFAULT_LOSSES_LABEL, DEFAULT_TAMB, cell_temperature, default_losses, module_dc, sky_year, sun_grid_of, yield_of,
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

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b}");
}

fn v3j(v: &Value) -> [f64; 3] {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap()]
}

#[test]
fn the_pv_sun_and_winter_pitch() {
    // render/sun.js's sunPosition (the one pv-sun.js uses) at 40 N, -105, tz -7 on 21 December
    let s = pv_sun_position(12, 21, 12.0, 40.0, -105.0, -7.0, 2026);
    near(s.altitude, 26.578_089_936_564_645, 1e-9, "altitude");
    near(s.azimuth, 180.556_763_913_172_63, 1e-9, "azimuth");
    near(s.declination, -23.419_890_406_297_714, 1e-9, "declination");
    near(s.eqtime, 2.170_525_948_864_805, 1e-9, "eqtime");
    near(s.dir[0], -0.008_690_348_136_302_994, 1e-9, "dir east");
    near(s.dir[1], -0.894_283_171_795_239_9, 1e-9, "dir north");
    near(s.dir[2], 0.447_417_128_073_026_97, 1e-9, "dir up");
    assert!(s.up);
    let s2 = pv_sun_position(6, 21, 12.0, -33.0, 151.0, 10.0, 2026);
    near(s2.altitude, 33.544_359_821_519_71, 1e-9, "southern winter altitude");
    near(s2.azimuth, 359.264_789_235_179_93, 1e-9, "southern winter azimuth");
    near(solar_to_clock(40.0, -105.0, 12, 21, 12.0, Some(-7.0)), 11.963_812_885_699_289, 1e-9, "solarToClock");
    near(solar_to_clock(-33.0, 151.0, 6, 21, 12.0, Some(10.0)), 11.955_463_834_274_484, 1e-9, "solarToClock south");
    let site = json!({ "lat": 40, "lon": -105, "tz": -7 });
    // slant 3444 mm = 2 x 1722 portrait stack of 2, tilt 25, facing south, solar noon
    let w = winter_pitch(3444.0, 25.0, 180.0, Some(&site), 0.0);
    near(w["shadowMm"].as_f64().unwrap(), 2909.081_005_466_407, 1e-6, "shadow");
    near(w["heightMm"].as_f64().unwrap(), 1455.497_293_434_969, 1e-6, "height");
    near(w["elevation"].as_f64().unwrap(), 26.580_124_763_983_783, 1e-9, "elevation");
    near(w["sunAzimuth"].as_f64().unwrap(), 180.000_000_058_059_2, 1e-6, "sun azimuth");
    near(w["pitchMm"].as_f64().unwrap(), 6030.405_024_020_629, 1e-6, "pitch");
    // two hours either side of noon: the lower sun is the worst
    let w2 = winter_pitch(3444.0, 25.0, 180.0, Some(&site), 2.0);
    near(w2["shadowMm"].as_f64().unwrap(), 3359.150_115_176_764, 1e-6, "shadow at 2h");
    near(w2["elevation"].as_f64().unwrap(), 20.686_922_583_168_695, 1e-9, "elevation at 2h");
    near(w2["sunAzimuth"].as_f64().unwrap(), 209.368_582_153_832, 1e-6, "sun azimuth at 2h");
    near(w2["pitchMm"].as_f64().unwrap(), 6480.474_133_730_986, 1e-6, "pitch at 2h");
    // the southern hemisphere uses 21 June; a sun behind the rows casts no shadow ahead of them
    let south = json!({ "lat": -33, "lon": 151, "tz": 10 });
    let ws = winter_pitch(2000.0, 30.0, 180.0, Some(&south), 1.0);
    near(ws["shadowMm"].as_f64().unwrap(), 0.0, 1e-9, "behind the rows: no shadow");
    near(ws["pitchMm"].as_f64().unwrap(), 1732.050_807_568_877_4, 1e-6, "the slant's projection");
    let ws0 = winter_pitch(2000.0, 30.0, 0.0, Some(&south), 2.0);
    near(ws0["shadowMm"].as_f64().unwrap(), 1705.019_980_090_712_8, 1e-6, "southern shadow");
    near(ws0["sunAzimuth"].as_f64().unwrap(), 329.102_164_208_813_63, 1e-6, "southern sun azimuth");
    near(ws0["pitchMm"].as_f64().unwrap(), 3437.070_787_659_59, 1e-6, "southern pitch");
    // polar night at the winter solstice: no answer
    let polar = winter_pitch(2000.0, 30.0, 180.0, Some(&json!({ "lat": 85, "lon": 0, "tz": 0 })), 0.0);
    assert_eq!(polar["error"], json!("pv.err.polar"));
}

#[test]
fn ground_layout_rows_manual_contains_and_errors() {
    let site = json!({ "lat": 40, "lon": -105, "tz": -7 });
    let module = starter_module();
    // the defaults: one portrait table, one module, winter-solstice pitch
    let g = ground_layout(&json!({ "site": site, "module": module }), None);
    assert_eq!(g["count"].as_u64(), Some(1));
    assert_eq!(g["tables"].as_array().unwrap().len(), 1);
    assert_eq!(g["pitchMm"].as_f64(), Some(3212.16));
    assert_eq!(g["shadowMm"].as_f64(), Some(1720.87));
    assert_eq!(g["gcr"].as_f64(), Some(0.54));
    assert_eq!(g["kwp"].as_f64(), Some(0.4));
    assert_eq!(g["tilt"].as_f64(), Some(30.0));
    assert_eq!(g["azimuth"].as_f64(), Some(180.0));
    assert_eq!(g["across"].as_f64(), Some(1134.0));
    assert_eq!(g["along"].as_f64(), Some(1722.0));
    near(g["rule"]["pitchMm"].as_f64().unwrap(), 3212.163_765_480_171_6, 1e-6, "rule pitch");
    near(g["rule"]["shadowMm"].as_f64().unwrap(), 1720.868_020_163_368_3, 1e-6, "rule shadow");
    let c0 = g["modules"][0]["corners"].as_array().unwrap();
    near3(v3j(&c0[0]), [-567.0, 0.0, 500.0], 1e-6, "lower left");
    near3(v3j(&c0[2]), [567.0, 1491.295_745_316_803_5, 1361.0], 1e-6, "upper right");
    // 3 across, 2 up the slope, 2 rows: the second row steps back along -north by the pitch
    let o = json!({
        "site": site, "module": module, "orient": "portrait", "perRow": 3, "stack": 2, "rows": 2, "tilt": 25, "azimuth": 180,
        "origin": [1000, 2000, 500], "clearance": 600, "gap": 20, "hours": 0
    });
    let g2 = ground_layout(&o, None);
    assert_eq!(g2["count"].as_u64(), Some(12));
    assert_eq!(g2["modules"].as_array().unwrap().len(), 12);
    assert_eq!(g2["tables"].as_array().unwrap().len(), 2);
    assert_eq!(g2["kwp"].as_f64(), Some(4.8));
    assert_eq!(g2["pitchMm"].as_f64(), Some(6065.42));
    assert_eq!(g2["shadowMm"].as_f64(), Some(2925.97));
    assert_eq!(g2["gcr"].as_f64(), Some(0.57));
    near(g2["rule"]["pitchMm"].as_f64().unwrap(), 6065.424_797_679_286, 1e-6, "pitch");
    let c = g2["modules"][0]["corners"].as_array().unwrap();
    near3(v3j(&c[0]), [-721.0, 2000.0, 1100.0], 1e-6, "first lower left");
    near3(v3j(&c[2]), [413.0, 3560.662_009_277_111, 1827.748_646_717_484_5], 1e-6, "first upper right");
    assert_eq!(g2["modules"][1]["col"].as_f64(), Some(1.0));
    near3(v3j(&g2["modules"][1]["c"]), [1000.0, 2780.331_004_638_555_4, 1463.874_323_358_742_2], 1e-6, "module 1 centre");
    assert_eq!(g2["modules"][3]["row"].as_f64(), Some(1.0), "the second stack row");
    near3(
        v3j(&g2["modules"][3]["c"]),
        [-154.000_000_000_000_28, 4359.119_169_656_399, 2200.075_335_311_040_4],
        1e-6,
        "second stack row centre",
    );
    assert_eq!(g2["modules"][6]["table"].as_f64(), Some(1.0), "the next table row");
    assert_eq!(g2["modules"][6]["row"].as_f64(), Some(2.0));
    near3(
        v3j(&g2["modules"][6]["c"]),
        [-154.000_000_000_000_88, 8845.755_802_317_84, 1463.874_323_358_742_2],
        1e-6,
        "second table row centre",
    );
    // landscape swaps across and along; a manual pitch skips the winter rule
    let gl = ground_layout(
        &json!({
            "site": site, "module": module, "orient": "landscape", "perRow": 2, "stack": 1, "rows": 1, "tilt": 30, "azimuth": 150,
            "origin": [0, 0, 0], "clearance": 500, "gap": 20, "pitchMm": 5000
        }),
        None,
    );
    assert_eq!(gl["count"].as_u64(), Some(2));
    assert_eq!(gl["across"].as_f64(), Some(1722.0));
    assert_eq!(gl["along"].as_f64(), Some(1134.0));
    assert_eq!(gl["pitchMm"].as_f64(), Some(5000.0));
    assert_eq!(gl["shadowMm"].as_f64(), Some(4017.93));
    assert_eq!(gl["gcr"].as_f64(), Some(0.23));
    assert_eq!(gl["rule"]["manual"], json!(true));
    near(gl["rule"]["shadowMm"].as_f64().unwrap(), 4017.927_192_108_446_4, 1e-6, "manual shadow");
    let lc = gl["modules"][0]["corners"].as_array().unwrap();
    near3(v3j(&lc[0]), [-1499.955_999_354_648, -866.0, 500.0], 1e-6, "rotated lower left");
    near3(v3j(&lc[2]), [-499.696_657_983_621_04, 845.5, 1067.0], 1e-6, "rotated upper right");
    // the contains callback keeps only the rows inside
    let keep = |_x: f64, y: f64| y > -100.0 && y < 1000.0;
    let gk = ground_layout(
        &json!({ "site": site, "module": module, "perRow": 2, "stack": 1, "rows": 3, "tilt": 20, "azimuth": 180, "origin": [0, 0, 0], "clearance": 500, "gap": 20, "pitchMm": 4000 }),
        Some(&keep),
    );
    assert_eq!(gk["count"].as_u64(), Some(2), "one table kept");
    assert_eq!(gk["tables"].as_array().unwrap().len(), 1);
    near3(v3j(&gk["modules"][0]["c"]), [-577.000_000_000_000_1, 809.075_346_496_667_1, 794.479_343_403_400_8], 1e-6, "kept table centre");
    let all_out = |x: f64, y: f64| x > -100.0 && x < 100.0 && y > -50.0;
    let gn = ground_layout(
        &json!({ "site": site, "module": module, "perRow": 2, "stack": 1, "rows": 3, "tilt": 20, "azimuth": 180, "origin": [0, 0, 0], "clearance": 500, "gap": 20, "pitchMm": 4000 }),
        Some(&all_out),
    );
    assert_eq!(gn["count"].as_u64(), Some(0), "the tables are wider than the kept band");
    assert_eq!(gn["pitchMm"].as_f64(), Some(4000.0));
    assert_eq!(gn["shadowMm"].as_f64(), Some(2381.85));
    assert_eq!(gn["gcr"].as_f64(), Some(0.43));
    // no azimuth: south in the northern hemisphere, north in the southern
    let gs = ground_layout(
        &json!({
            "site": { "lat": -33, "lon": 151, "tz": 10 }, "module": module, "perRow": 1, "stack": 1, "rows": 1, "tilt": 20,
            "origin": [0, 0, 0], "clearance": 500, "gap": 20, "pitchMm": 4000
        }),
        None,
    );
    assert_eq!(gs["azimuth"].as_f64(), Some(0.0));
    let sc = gs["modules"][0]["corners"].as_array().unwrap();
    near3(v3j(&sc[0]), [567.0, 0.0, 500.0], 1e-6, "southern lower left");
    near3(v3j(&sc[2]), [-567.0, -1618.150_692_993_334_4, 1088.958_686_806_801_6], 1e-6, "southern upper right");
    // polar night: the error passes through
    let pol = ground_layout(&json!({ "site": { "lat": 85, "lon": 0, "tz": 0 }, "module": module }), None);
    assert_eq!(pol["error"], json!("pv.err.polar"));
}

#[test]
fn the_sky_and_the_representative_days() {
    let site = pv_site(Some(&json!({ "lat": 40, "lon": -105, "tz": -7 })));
    // the winter and summer sun at solar noon
    let s = sun_at(&site, 12, 21, 12.0, Some(-7.0), 2026).unwrap();
    near(s.alt, 26.580_124_763_983_783, 1e-9, "winter altitude");
    near(s.az, 180.000_000_058_059_2, 1e-6, "winter azimuth");
    near(s.cos_z, 0.447_448_889_254_837_33, 1e-9, "winter cosZ");
    near(s.decl, -23.419_875_236_016_22, 1e-9, "winter decl");
    assert_eq!(s.omega, 0.0);
    assert_eq!(s.n, 355);
    let s2 = sun_at(&site, 6, 11, 12.0, Some(-7.0), 2026).unwrap();
    near(s2.alt, 73.037_878_499_641_02, 1e-9, "summer altitude");
    near(s2.az, 180.000_000_012_221_1, 1e-6, "summer azimuth");
    near(s2.dir[0], -6.222_760_754_489_446e-11, 1e-15, "summer dir east");
    near(s2.dir[1], -0.291_739_423_466_434_8, 1e-9, "summer dir north");
    near(s2.dir[2], 0.956_497_835_227_802_4, 1e-9, "summer dir up");
    near(s2.decl, 23.037_878_499_641_025, 1e-9, "summer decl");
    assert_eq!(s2.n, 162);
    assert_eq!((KLEIN_DAYS[5], DAYS_IN_MONTH[5]), ((6, 11), 30.0));
    near(daily_extraterrestrial(40.0, 172.0), 11.636_531_477_115_458, 1e-9, "extraterrestrial 40N Jun");
    near(daily_extraterrestrial(0.0, 80.0), 10.509_173_114_085_394, 1e-9, "extraterrestrial equator");
    near(monthly_diffuse_fraction(0.5, 70.0), 0.391_125, 1e-12, "Erbs below 81.4");
    near(monthly_diffuse_fraction(0.5, 90.0), 0.429_125_000_000_000_1, 1e-12, "Erbs above 81.4");
    // the Hottel clear sky and the climate factors
    let c = clear_sky(172.0, 0.760_872_850_843_654_9, 0.0, "midlat-summer");
    near(c.gon, 1322.623_890_048_578_7, 1e-9, "Gon");
    near(c.tau_b, 0.570_182_000_562_238_3, 1e-9, "tauB");
    near(c.gbn, 754.136_335_619_308_5, 1e-9, "Gbn");
    near(c.gbh, 573.801_863_607_450_5, 1e-9, "Gbh");
    near(c.gdh, 104.022_725_359_325_16, 1e-9, "Gdh");
    assert_eq!(climate_for(40.0, 6.0), "midlat-summer");
    assert_eq!(climate_for(40.0, 12.0), "midlat-winter");
    assert_eq!(climate_for(10.0, 1.0), "tropical");
    assert_eq!(climate_for(-40.0, 6.0), "midlat-winter");
    assert_eq!(clear_sky(1.0, -0.1, 0.0, "midlat-summer").gbn, 0.0, "a sun below the horizon carries no beam");
    // the clear year's June representative day
    let clear = day_irradiance(&site, 6, &sky_of(None), Some(-7.0));
    assert_eq!((clear.month, clear.day), (6, 11));
    near(clear.ghi_kwh, 7.595_006_710_805_639, 1e-9, "clear June GHI");
    assert_eq!(clear.notes, vec![json!({ "key": "pv.note.clear" })]);
    assert!(clear.problems.is_empty());
    let h12 = clear.hours[12];
    assert_eq!(h12.h, 12);
    let sun = h12.sun.unwrap();
    near(sun.alt, 71.892_485_563_654_42, 1e-9, "h12 sun altitude");
    near(sun.az, 202.734_940_189_396_98, 1e-9, "h12 sun azimuth");
    near(sun.dir[0], -0.120_114_847_305_569_62, 1e-9, "h12 dir east");
    near(sun.dir[1], -0.286_652_647_250_029_9, 1e-9, "h12 dir north");
    near(sun.dir[2], 0.950_474_977_724_984_3, 1e-9, "h12 dir up");
    near(sun.cos_z, 0.950_474_977_724_984_3, 1e-9, "h12 cosZ");
    near(sun.omega, 7.5, 1e-9, "h12 omega");
    near(sun.decl, 23.039_452_380_895_508, 1e-9, "h12 decl");
    assert_eq!(sun.n, 162);
    near(h12.ghi, 891.283_540_969_111_8, 1e-9, "h12 ghi");
    near(h12.dhi, 112.137_601_014_004_83, 1e-9, "h12 dhi");
    near(h12.dni, 819.743_768_342_052_2, 1e-9, "h12 dni");
    near(clear.hours[18].ghi, 85.368_491_315_099_82, 1e-9, "h18 ghi");
    near(clear.hours[5].ghi, 85.061_896_061_007_62, 1e-9, "h5 ghi");
    // the monthly means spread over the day and scaled so their sum is the typed day
    let sky = sky_of(Some(&json!({ "mode": "monthly", "ghi": [2.0, 2.9, 4.0, 5.0, 5.9, 6.5, 6.3, 5.6, 4.5, 3.2, 2.1, 1.7] })));
    assert_eq!(sky.mode(), "monthly");
    let m = day_irradiance(&site, 6, &sky, Some(-7.0));
    near(m.ghi_kwh, 6.5, 1e-9, "monthly June totals exactly");
    assert_eq!(m.notes, vec![json!({ "key": "pv.sky.spread", "vars": { "month": 6 } })]);
    assert!(m.problems.is_empty());
    near(m.hours[12].ghi, 766.982_017_904_089_8, 1e-9, "monthly h12 ghi");
    near(m.hours[12].dhi, 263.914_202_093_081_4, 1e-9, "monthly h12 dhi");
    near(m.hours[12].dni, 529.280_441_464_255_8, 1e-9, "monthly h12 dni");
    near(m.hours[16].ghi, 352.017_914_374_134_5, 1e-9, "monthly h16 ghi");
    near(m.hours[16].dhi, 144.722_390_853_568_2, 1e-9, "monthly h16 dhi");
    near(m.hours[16].dni, 397.546_058_974_619_2, 1e-9, "monthly h16 dni");
    // a monthly total above the sun's own is a problem and lays out no energy
    let bad =
        day_irradiance(&site, 6, &Sky::Monthly { ghi: vec![0.0, 0.0, 0.0, 0.0, 0.0, 20.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }, Some(-7.0));
    assert_eq!(bad.ghi_kwh, 0.0);
    assert_eq!(bad.problems, vec![json!({ "code": "sky.range", "month": 6, "value": 20.0 })]);
    // plane-of-array light: beam (with the ASHRAE incidence-angle modifier), isotropic sky and ground
    let s25 = 25.0_f64.to_radians();
    let normal = [0.0, -s25.sin(), s25.cos()];
    let p = poa(&h12, normal, 0.2, 0.05);
    near(p.beam, 805.453_599_199_872_4, 1e-9, "poa beam");
    near(p.beam_iam, 804.739_090_742_763_4, 1e-9, "poa beamIam");
    near(p.sky, 106.884_391_016_303_17, 1e-9, "poa sky");
    near(p.ground, 8.350_632_733_120_676, 1e-9, "poa ground");
    near(p.total, 919.974_114_492_187_3, 1e-9, "poa total");
    near(p.total_no_iam, 920.688_622_949_296_4, 1e-9, "poa totalNoIam");
    near(p.cos_i, 0.982_567_517_199_817_3, 1e-9, "poa cosI");
    near(p.iam, 0.999_112_911_708_608_9, 1e-9, "poa iam");
    let p2 = poa(&m.hours[12], normal, 0.3, 0.04);
    near(p2.beam, 520.053_769_271_957, 1e-9, "poa2 beam");
    near(p2.beam_iam, 519.684_702_384_265, 1e-9, "poa2 beamIam");
    near(p2.total, 782.014_588_048_147_2, 1e-9, "poa2 total");
    near(p2.total_no_iam, 782.383_654_935_839_1, 1e-9, "poa2 totalNoIam");
    near(p2.iam, 0.999_290_329_366_887_1, 1e-9, "poa2 iam");
    // a night hour has no light
    let night = poa(&PvHour { h: 0, sun: None, ghi: 0.0, dhi: 0.0, dni: 0.0 }, normal, 0.2, 0.05);
    assert_eq!((night.beam, night.total, night.cos_i), (0.0, 0.0, 0.0));
}

#[test]
fn the_year_energy_of_an_array() {
    let site_v = json!({ "lat": 40, "lon": -105, "tz": -7 });
    let site = pv_site(Some(&site_v));
    let n25 = 25.0_f64.to_radians();
    let normal = [0.0, -n25.sin(), n25.cos()];
    assert!((cell_temperature(20.0, 800.0, 45.0) - 45.0).abs() < 1e-12, "NOCT cell temperature");
    assert!((module_dc(800.0, 50.0, &starter_module()) - 292.0).abs() < 1e-9, "module DC power");
    assert_eq!(DEFAULT_TAMB, 20.0);
    assert_eq!(default_losses()["label"], json!(DEFAULT_LOSSES_LABEL));
    assert_eq!(default_losses()["inverter"].as_f64(), Some(0.97));
    // the reference year: 24 starter modules at 25° facing south, clear sky, default losses
    let arr = json!({ "id": "ground", "name": "Ground array", "module": starter_module(), "modules": 24, "tilt": 25, "azimuth": 180, "normal": normal });
    let input = json!({
        "arrays": [arr], "site": site_v, "sky": { "mode": "clear" }, "tAmb": 20, "albedo": 0.2, "losses": default_losses(),
        "inverter": null, "shade": {}, "tz": -7
    });
    let r = yield_of(&input, None);
    assert_eq!(r["problems"].as_array().unwrap().len(), 0);
    assert_eq!(
        r["notes"],
        json!([{ "key": "pv.note.clear" }, { "key": "pv.note.linear" }, { "key": "pv.note.temp" }, { "key": "pv.note.starter" }])
    );
    assert_eq!(r["inputs"]["sky"], json!("clear"));
    assert_eq!(r["inputs"]["albedo"].as_f64(), Some(0.2));
    assert_eq!(r["inputs"]["chain"].as_f64(), Some(0.904));
    assert_eq!(r["inputs"]["inverterKw"], Value::Null);
    assert_eq!(r["inputs"]["losses"]["label"], json!(DEFAULT_LOSSES_LABEL));
    assert_eq!(r["inputs"]["losses"]["inverter"].as_f64(), Some(0.97));
    let t = &r["total"];
    assert_eq!(t["kwp"].as_f64(), Some(9.6));
    assert_eq!(t["dcKwh"].as_f64(), Some(18801.0));
    assert_eq!(t["acKwh"].as_f64(), Some(16993.0));
    assert_eq!(t["specificKwhKwp"].as_f64(), Some(1770.0));
    assert_eq!(t["pr"].as_f64(), Some(0.84));
    assert_eq!(t["clippedKwh"].as_f64(), Some(0.0));
    assert_eq!(t["clippedPct"].as_f64(), Some(0.0));
    assert_eq!(t["shadeLossPct"].as_f64(), Some(0.0));
    let months = t["monthly"].as_array().unwrap();
    assert_eq!(months.len(), 12);
    assert_eq!(months[0]["month"].as_u64(), Some(1));
    assert_eq!(months[0]["acKwh"].as_f64(), Some(942.2));
    assert_eq!(months[5]["acKwh"].as_f64(), Some(1763.3), "June");
    assert_eq!(months[11]["acKwh"].as_f64(), Some(871.3), "December");
    let a = &r["arrays"][0];
    assert_eq!(a["id"], json!("ground"));
    assert_eq!(a["name"], json!("Ground array"));
    assert_eq!(a["kwp"].as_f64(), Some(9.6));
    assert_eq!(a["modules"].as_f64(), Some(24.0));
    assert_eq!(a["tilt"].as_f64(), Some(25.0));
    assert_eq!(a["azimuth"].as_f64(), Some(180.0));
    assert_eq!(a["annual"]["poaKwhM2"].as_f64(), Some(2106.7));
    assert_eq!(a["annual"]["poaFreeKwhM2"].as_f64(), Some(2106.7));
    assert_eq!(a["annual"]["dcKwh"].as_f64(), Some(18801.0));
    assert_eq!(a["annual"]["acKwh"].as_f64(), Some(16993.0));
    assert_eq!(a["annual"]["specificKwhKwp"].as_f64(), Some(1770.0));
    assert_eq!(a["annual"]["pr"].as_f64(), Some(0.84));
    assert_eq!(a["annual"]["shadeLossPct"].as_f64(), Some(0.0));
    assert_eq!(a["annual"]["beamLossPct"].as_f64(), Some(0.0));
    assert_eq!(a["monthly"][0]["poaKwhM2"].as_f64(), Some(115.1));
    assert_eq!(a["monthly"][5]["dcKwh"].as_f64(), Some(1951.0));
    // the year's own GHI total per month
    let yr = sky_year(&site, &ppv_sky(), Some(-7.0));
    near(yr[0].ghi_kwh, 2.348_580_184_297_859_3, 1e-9, "January GHI");
    near(yr[5].ghi_kwh, 7.595_006_710_805_639, 1e-9, "June GHI");
    near(yr[11].ghi_kwh, 2.092_760_076_362_770_5, 1e-9, "December GHI");
    let grid = sun_grid_of(&yr);
    assert_eq!(grid.len(), 12);
    assert_eq!(grid[5].len(), 24);
    assert!(grid[5][12].is_some(), "the June noon sun");
    // monthly air temperatures, custom losses, an inverter that clips
    let arr2 = json!({ "id": "a", "name": "A", "module": { "wp": 400, "gammaPmax": -0.0035, "noct": 45, "iamB0": 0.05 },
        "modules": 100, "tilt": 30, "azimuth": 180, "normal": [0.0, -0.5, 30.0_f64.to_radians().cos()] });
    let r2 = yield_of(
        &json!({
            "arrays": [arr2], "site": site_v, "sky": { "mode": "clear" }, "tAmb": [5, 6, 8, 12, 17, 22, 25, 24, 19, 13, 8, 5], "albedo": 0.25,
            "losses": { "soiling": 0.05, "label": "mine" }, "inverter": { "pacKw": 25, "eta": 0.96 }, "shade": {}, "tz": -7
        }),
        None,
    );
    assert_eq!(r2["inputs"]["chain"].as_f64(), Some(0.876));
    assert_eq!(r2["inputs"]["inverterKw"].as_f64(), Some(25.0));
    assert_eq!(r2["inputs"]["losses"]["soiling"].as_f64(), Some(0.05));
    assert_eq!(r2["inputs"]["losses"]["wiring"].as_f64(), Some(0.02), "the untouched default");
    assert_eq!(r2["inputs"]["losses"]["label"], json!("mine"));
    assert_eq!(r2["notes"], json!([{ "key": "pv.note.clear" }, { "key": "pv.note.linear" }, { "key": "pv.note.temp" }]), "no starter note");
    let t2 = &r2["total"];
    assert_eq!(t2["kwp"].as_f64(), Some(40.0));
    assert_eq!(t2["dcKwh"].as_f64(), Some(80755.0));
    assert_eq!(t2["acKwh"].as_f64(), Some(67656.0));
    assert_eq!(t2["specificKwhKwp"].as_f64(), Some(1691.0));
    assert_eq!(t2["pr"].as_f64(), Some(0.793));
    assert_eq!(t2["clippedKwh"].as_f64(), Some(3098.0), "the inverter clips");
    assert_eq!(t2["clippedPct"].as_f64(), Some(4.4));
    assert_eq!(t2["shadeLossPct"].as_f64(), Some(0.0));
    assert_eq!(t2["monthly"][0]["acKwh"].as_f64(), Some(4251.1));
    assert_eq!(t2["monthly"][5]["acKwh"].as_f64(), Some(6549.1));
    assert_eq!(r2["arrays"][0]["annual"]["pr"].as_f64(), Some(0.793));
    // monthly means: the diffuse note leads
    let r3 = yield_of(
        &json!({
            "arrays": [arr], "site": site_v, "sky": { "mode": "monthly", "ghi": [2.0, 2.9, 4.0, 5.0, 5.9, 6.5, 6.3, 5.6, 4.5, 3.2, 2.1, 1.7] },
            "tAmb": 20, "albedo": 0.2, "losses": default_losses(), "inverter": null, "shade": {}, "tz": -7
        }),
        None,
    );
    assert_eq!(r3["total"]["kwp"].as_f64(), Some(9.6));
    assert_eq!(r3["total"]["dcKwh"].as_f64(), Some(15204.0));
    assert_eq!(r3["total"]["acKwh"].as_f64(), Some(13742.0));
    assert_eq!(r3["total"]["specificKwhKwp"].as_f64(), Some(1431.0));
    assert_eq!(r3["total"]["pr"].as_f64(), Some(0.856));
    assert_eq!(r3["notes"][0], json!({ "key": "pv.note.diffuse" }));
    assert_eq!(r3["notes"].as_array().unwrap().len(), 4, "the diffuse note is not duplicated");
    // a half-shaded June noon: the beam lost and the energy short
    let frac: Vec<Value> =
        (0..12).map(|mi| json!((0..24).map(|h| if mi == 5 && h == 12 { json!(0.5) } else { Value::Null }).collect::<Vec<_>>())).collect();
    let r4 = yield_of(
        &json!({
            "arrays": [arr], "site": site_v, "sky": { "mode": "clear" }, "tAmb": 20, "albedo": 0.2, "losses": default_losses(),
            "inverter": null, "shade": { "ground": frac }, "tz": -7
        }),
        None,
    );
    assert_eq!(r4["total"]["dcKwh"].as_f64(), Some(18702.0));
    assert_eq!(r4["total"]["acKwh"].as_f64(), Some(16903.0));
    assert_eq!(r4["total"]["specificKwhKwp"].as_f64(), Some(1761.0));
    assert_eq!(r4["total"]["pr"].as_f64(), Some(0.836));
    assert_eq!(r4["total"]["shadeLossPct"].as_f64(), Some(0.6));
    assert_eq!(r4["total"]["monthly"][5]["acKwh"].as_f64(), Some(1673.2), "June under the shade");
    assert_eq!(r4["arrays"][0]["annual"]["beamLossPct"].as_f64(), Some(0.7));
}

fn ppv_sky() -> Sky {
    Sky::Clear { factor: None, climate: None, altitude_km: None }
}

#[test]
fn the_shadows_on_an_array() {
    // two triangles, one owned by o1 and one with no owner
    let items = vec![
        json!({ "owner": "o1", "tris": [0, 0, 0, 1000, 0, 0, 0, 1000, 500] }),
        json!({ "owner": Value::Null, "tris": [-100, 0, 100, 0, 100, 100, 0, -100, 200] }),
    ];
    let obs = obstructions(&items);
    assert_eq!(obs.count, 2);
    assert_eq!(obs.tri.len(), 18);
    assert_eq!(obs.owner, vec![json!("o1"), Value::Null]);
    assert_eq!(obs.lo, vec![0.0, 0.0, 0.0, -100.0, -100.0, 100.0]);
    assert_eq!(obs.hi, vec![1000.0, 1000.0, 500.0, 0.0, 100.0, 200.0]);
    let tt = table_tris(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 100.0], [0.0, 1000.0, 100.0]]);
    assert_eq!(tt, vec![0.0, 0.0, 0.0, 1000.0, 0.0, 0.0, 1000.0, 1000.0, 100.0, 0.0, 0.0, 0.0, 1000.0, 1000.0, 100.0, 0.0, 1000.0, 100.0]);
    // rays: up through the first triangle, down away, skipping the triangle's owner, starting on it, past tMin
    assert!(blocked(&obs, [500.0, 500.0, -100.0], [0.0, 0.0, 1.0], None, 1.0));
    assert!(!blocked(&obs, [500.0, 500.0, -100.0], [0.0, 0.0, -1.0], None, 1.0));
    assert!(!blocked(&obs, [500.0, 500.0, -100.0], [0.0, 0.0, 1.0], Some(&json!("o1")), 1.0));
    assert!(blocked(&obs, [500.0, 500.0, 0.5], [0.0, 0.0, 1.0], None, 1.0), "the hit at 249.5 mm is past tMin 1");
    assert!(!blocked(&obs, [500.0, 500.0, -100.0], [0.0, 0.0, 1.0], None, 1000.0), "tMin 1000: the hit is closer");
    // sample points of two modules at 25°, 2 x 2 points each, 20 mm lifted
    let site = json!({ "lat": 40, "lon": -105, "tz": -7 });
    let gl = ground_layout(
        &json!({ "site": site, "module": starter_module(), "perRow": 2, "stack": 1, "rows": 1, "tilt": 25, "azimuth": 180,
            "origin": [0, 0, 1000], "clearance": 500, "gap": 20, "pitchMm": 4000 }),
        None,
    );
    let mods = gl["modules"].as_array().unwrap().clone();
    let n = v3j(&gl["n"]);
    let sp = sample_points(&mods, n, 2.0, 400.0, 20.0);
    assert_eq!(sp.stride, 1.0);
    assert_eq!(sp.pts.len(), 8);
    near3(sp.pts[0], [-860.5, 381.713_137_084_463_65, 1700.063_317_420_104_3], 1e-9, "first sample");
    near3(sp.pts[7], [860.499_999_999_999_8, 1162.044_141_723_019_5, 2063.937_640_778_846_3], 1e-9, "last sample");
    let sp1 = sample_points(&mods, n, 1.0, 1.0, 20.0);
    assert_eq!(sp1.stride, 2.0, "every second module past maxModules 1");
    assert_eq!(sp1.pts.len(), 1);
    near3(sp1.pts[0], [-577.000_000_000_000_1, 771.878_639_403_741_4, 1882.000_479_099_475], 1e-9, "the strided sample");
    // the sun grid of the clear year
    let site_v = json!({ "lat": 40, "lon": -105, "tz": -7 });
    let pvs = pv_site(Some(&site_v));
    let months = sky_year(&pvs, &ppv_sky(), Some(-7.0));
    let sg = sun_grid_of(&months);
    // a copy of the table 2 m south of it shades the winter mornings
    let gl2 = ground_layout(
        &json!({ "site": site, "module": starter_module(), "perRow": 2, "stack": 1, "rows": 1, "tilt": 25, "azimuth": 180,
            "origin": [0, -2000, 1000], "clearance": 500, "gap": 20, "pitchMm": 4000 }),
        None,
    );
    let corners: Vec<[f64; 3]> = gl2["tables"][0]["corners"].as_array().unwrap().iter().map(v3j).collect();
    let tris = table_tris(&corners);
    let obs2 = obstructions(&[json!({ "owner": Value::Null, "tris": tris })]);
    let g = shade_grid(&mods, n, &sg, &obs2, None, 2.0, 400.0, 20.0);
    assert_eq!(g.samples, 8);
    assert_eq!(g.triangles, 2);
    assert_eq!(g.rays, 1088);
    let m0 = &g.frac[0];
    assert_eq!(m0[0], None);
    assert_eq!(m0[7], Some(0.0));
    assert_eq!(m0[8], Some(0.25));
    assert_eq!(m0[9], Some(0.375));
    assert_eq!(m0[10], Some(0.375));
    assert_eq!(m0[11], Some(0.5));
    assert_eq!(m0[12], Some(0.5));
    assert_eq!(m0[13], Some(0.375));
    assert_eq!(m0[14], Some(0.375));
    assert_eq!(m0[15], Some(0.25));
    assert_eq!(m0[16], Some(0.0));
    assert_eq!(m0[17], None);
    let m5 = &g.frac[5];
    assert!(m5[6..18].iter().all(|v| *v == Some(0.0)), "high June sun: no shade");
    assert!(m5[..6].iter().all(Option::is_none));
    assert_eq!(g.frac[11], g.frac[0], "December matches January");
    // no obstructions: no rays, no triangles, zero fractions where the sun faces the plane
    let g0 = shade_grid(&mods, n, &sg, &Obstructions::default(), None, 2.0, 400.0, 20.0);
    assert_eq!((g0.samples, g0.rays, g0.triangles), (8, 0, 0));
    assert_eq!(g0.frac[5][12], Some(0.0));
    // beam lost to shadows
    let frac: Frac = (0..12).map(|mi| (0..24).map(|h| if mi == 5 && h == 12 { Some(0.5) } else { None }).collect()).collect();
    let beam: Vec<Vec<f64>> = (0..12).map(|mi| (0..24).map(|h| if mi == 5 && h == 12 { 800.0 } else { 400.0 }).collect()).collect();
    near(beam_loss(&frac, &beam, None), 0.5, 1e-12, "all months");
    near(beam_loss(&frac, &beam, Some(&[5])), 0.5, 1e-12, "June only");
    near(beam_loss(&frac, &beam, Some(&[0])), 0.0, 1e-12, "January only: no beam lost");
}
