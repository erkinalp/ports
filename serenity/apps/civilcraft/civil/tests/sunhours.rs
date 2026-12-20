//! sunhours.js core (0.7 LC.1 M4, test-civilcraft-massing.mjs): the sun samples, the time offset, the terrain raster
//! and its bilinear sample, and `isLit` — the closed-form wall shadow, the concave footprint and the shading terrain.

use cc_civil::drive;
use cc_civil::sunhours::{Raster, SunSamples, is_lit, make_world, sample_raster, sun_samples, terrain_raster, utc_offset_for};
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn wall() -> Value {
    json!({ "id": "m1", "name": "W", "pts": [{ "x": -500, "y": 0 }, { "x": 500, "y": 0 }, { "x": 500, "y": 0.5 }, { "x": -500, "y": 0.5 }],
        "z0": 0, "zBottom": 0, "floors": 3, "floorHeight": 12 })
}

#[test]
fn the_sun_samples_and_the_typed_offset() {
    let s: SunSamples = sun_samples("2026-12-21", -7.0, 40.0, -105.0, 15.0).expect("the day");
    near(s.day, 9.25, 1e-12, "December 21 at 40 N with -7: 37 steps x 0.25 h");
    near(s.hours, 0.25, 1e-12, "the step in hours");
    assert_eq!(s.dirs.len(), 37, "37 above-horizon steps");
    assert_eq!(s.alt.len(), 37);
    assert_eq!(s.az.len(), 37);
    near(s.alt[0], 0.349_130_240_842_625_45, 1e-9, "the first step's altitude");
    near(s.alt[36], 2.004_801_832_086_238_6, 1e-9, "the last step's altitude");
    near(s.dirs[0][0], 0.856_004_217_791_286_3, 1e-9, "first direction east");
    near(s.dirs[0][1], -0.516_932_925_222_773_5, 1e-9, "first direction north");
    near(s.dirs[0][2], 0.006_093_434_512_207_345, 1e-9, "first direction up");
    near(s.dirs[36][0], -0.838_332_904_586_680_4, 1e-9, "last direction east");
    near(s.dirs[36][1], -0.544_035_029_272_341_4, 1e-9, "last direction north");
    near(s.dirs[36][2], 0.034_983_253_306_437_94, 1e-9, "last direction up");
    assert_eq!(sun_samples("nope", -7.0, 40.0, -105.0, 15.0).unwrap_err(), "bad_date");
    // the typed offset is used as typed; out of range, empty and named zones are refused (named lookup not ported)
    let off = |z: Value| utc_offset_for("2026-07-15", Some(&z));
    assert_eq!(off(json!(-6)), Some(-6.0));
    assert_eq!(off(json!("-6")), Some(-6.0));
    assert_eq!(off(json!("5.5")), Some(5.5));
    assert_eq!(off(json!(15)), None, "15 is out of range");
    assert_eq!(off(json!("")), None);
    assert_eq!(off(Value::Null), None);
}

#[test]
fn the_terrain_raster_and_its_sample() {
    let r = terrain_raster(|x, y| x + y, 0.0, 0.0, 10.0, 10.0, 3.0);
    assert_eq!((r.nx, r.ny), (5, 5), "ceil(10/3)+1 = 5 each way");
    assert_eq!(r.z.len(), 25);
    assert_eq!(r.z[0], 0.0);
    assert_eq!(r.z[1], 3.0);
    assert_eq!(r.z[24], 24.0);
    near(sample_raster(&r, 5.0, 5.0), 10.0, 1e-12, "bilinear at the middle");
    near(sample_raster(&r, 0.0, 0.0), 0.0, 1e-12, "bilinear at the origin");
    assert!(sample_raster(&r, 20.0, 5.0).is_nan(), "off the raster: NaN");
    // a sample exactly on the last row/column clamps to the last cell
    near(sample_raster(&r, 12.0, 12.0), 24.0, 1e-12, "bilinear at the far corner");
    let nan = terrain_raster(|_, _| f64::NAN, 0.0, 0.0, 4.0, 4.0, 2.0);
    assert_eq!(nan.z.len(), 9);
    assert!(nan.z.iter().all(|v| v.is_nan()), "off-surface cells are NaN");
}

#[test]
fn the_closed_form_wall_shadow_and_the_lit_points() {
    // a wall 36 ft high on flat ground, the sun due south at 47: its shadow runs 36 / tan 47 north of it
    let world = make_world(&[wall()], None, 0.0, 0.0);
    let dir = drive::sun_vector(180.0, 47.0);
    let (mut lo, mut hi) = (0.0f64, 100.0f64);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if is_lit(&world, 0.0, 0.5 + mid, 0.0, dir) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    near(hi, 36.0 / (47.0_f64.to_radians()).tan(), 1e-6, "shadow length 36 / tan 47 = 33.57 ft found by bisection");
    assert!(is_lit(&world, 0.0, -20.0, 0.0, dir), "south of the wall the ground is in the sun");
    assert!(is_lit(&world, 0.0, 10.5, 26.0, dir), "10 ft north of the wall: lit at 26 ft up");
    assert!(!is_lit(&world, 0.0, 10.5, 24.0, dir), "in the shadow at 24 ft");
    assert!(!is_lit(&world, 0.0, 10.5, 5.0, dir), "in the shadow at 5 ft");
    // the sun below the horizon never lights
    assert!(!is_lit(&world, 0.0, -20.0, 0.0, [0.0, 0.0, -0.1]), "below the horizon");
}

#[test]
fn concave_footprints_and_terrain_shading() {
    let lm = json!({ "id": "m2", "name": "L", "pts": [{ "x": 0, "y": 0 }, { "x": 40, "y": 0 }, { "x": 40, "y": 10 }, { "x": 10, "y": 10 },
        { "x": 10, "y": 40 }, { "x": 0, "y": 40 }], "z0": 0, "zBottom": 0, "floors": 1, "floorHeight": 100 });
    let wl = make_world(&[lm], None, 0.0, 0.0);
    let nw = [-0.5, 0.5, std::f64::consts::FRAC_1_SQRT_2];
    assert!(is_lit(&wl, 45.0, 10.0, 0.0, nw), "the line from (45, 10) to the north-west runs through the notch: lit");
    assert!(!is_lit(&wl, 35.0, -5.0, 0.0, nw), "from (35, -5) the same direction crosses the south arm: shade");
    // the ground shades itself: a plateau 10 ft high up to y = -20, flat 0 beyond; the sun due south at 20
    let mut z = vec![0.0; 401 * 401];
    for j in 0..401usize {
        for i in 0..401usize {
            z[j * 401 + i] = if (j as f64) - 200.0 <= -20.0 { 10.0 } else { 0.0 };
        }
    }
    let t = Raster { x0: -200.0, y0: -200.0, cell: 1.0, nx: 401, ny: 401, z };
    let wt = make_world(&[], Some(&t), 0.0, 0.0);
    let d20 = drive::sun_vector(180.0, 20.0);
    assert!(!is_lit(&wt, 0.0, 0.0, 0.01, d20), "the plateau shades y = 0");
    assert!(is_lit(&wt, 0.0, 10.0, 0.01, d20), "and not y = 10");
}
