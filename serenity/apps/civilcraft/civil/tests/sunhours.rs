//! sunhours.js core (0.7 LC.1 M4, test-civilcraft-massing.mjs): the sun samples, the time offset, the terrain raster
//! and its bilinear sample, and `isLit` — the closed-form wall shadow, the concave footprint and the shading terrain.

use cc_civil::drive;
use cc_civil::sunhours::{
    Facade, Raster, SunResult, SunSamples, facade_csv, facade_summary, ground_csv, is_lit, make_world, merge_results, run_sun_hours,
    sample_raster, sun_hours, sun_samples, terrain_raster, utc_offset_for,
};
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
    // the typed offset is used as typed; out of range and empty zones are refused
    let off = |z: Value| utc_offset_for("2026-07-15", Some(&z));
    assert_eq!(off(json!(-6)), Some(-6.0));
    assert_eq!(off(json!("-6")), Some(-6.0));
    assert_eq!(off(json!("5.5")), Some(5.5));
    assert_eq!(off(json!(15)), None, "15 is out of range");
    assert_eq!(off(json!("")), None);
    assert_eq!(off(Value::Null), None);
    // named IANA zones are looked up for the date (Node 26 Intl longOffset values)
    let named = |d: &str, z: Value| utc_offset_for(d, Some(&z));
    assert_eq!(named("2026-07-15", json!("America/Denver")), Some(-6.0), "MDT");
    assert_eq!(named("2026-01-15", json!("America/Denver")), Some(-7.0), "MST");
    assert_eq!(named("2026-07-15", json!("Asia/Kolkata")), Some(5.5), "the half-hour zone");
    assert_eq!(named("2026-10-12", json!("Pacific/Chatham")), Some(13.75), "the 45-minute zone in October");
    assert_eq!(named("2026-07-01", json!("Pacific/Chatham")), Some(12.75), "and in July");
    assert_eq!(named("2026-01-15", json!("Australia/Adelaide")), Some(10.5), "southern summer");
    assert_eq!(named("2026-01-15", json!("America/St_Johns")), Some(-3.5), "Newfoundland");
    assert_eq!(named("2026-07-15", json!("Pacific/Kiritimati")), Some(14.0), "UTC+14");
    assert_eq!(named("2026-07-15", json!("UTC")), Some(0.0));
    assert_eq!(named("2026-07-15", json!("Etc/GMT+5")), Some(-5.0), "the reversed Etc sign");
    assert_eq!(named("2026-07-15", json!("Nowhere/Atlantis")), None, "an unknown zone");
    assert_eq!(named("2026-7-5", json!("America/Denver")), None, "the date must be YYYY-MM-DD");
    assert_eq!(named("2026-07-15", json!("")), None, "an empty zone");
    assert_eq!(named("1880-01-01", json!("America/Denver")), None, "local mean time has seconds: no GMT±HH:MM match");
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

fn block() -> Value {
    json!({ "id": "m1", "name": "Block", "pts": [{ "x": 1000, "y": 2000 }, { "x": 1030, "y": 2000 }, { "x": 1030, "y": 2020 }, { "x": 1000, "y": 2020 }],
        "z0": 0, "zBottom": 0, "floors": 3, "floorHeight": 12 })
}
fn facing(f: &cc_civil::sunhours::Facade) -> f64 {
    (((90.0 - (f.normal * 180.0) / std::f64::consts::PI) % 360.0) + 360.0) % 360.0
}

#[test]
fn a_site_and_a_day() {
    let m = block();
    let day = vec![("2026-12-21".to_string(), -7.0)];
    let winter = sun_hours(&[m.clone()], None, 40.0, -105.0, &day, 15.0, Some(4.0), Some(90.0), None).expect("the site");
    near(winter.daylight, 9.16, 0.4, "December 21 at 40 N: about 9.16 h above the horizon");
    let sums = facade_summary(&winter);
    assert_eq!(sums.len(), 1, "one mass");
    assert_eq!(sums[0]["min"].as_f64(), Some(0.0), "the worst wall 0 h");
    assert!(sums[0]["max"].as_f64().unwrap() > 8.0, "the best wall over 8 h");
    let by = |deg: f64| winter.facades.iter().find(|f| (facing(f) - deg).abs() < 1.0).expect("a wall at that facing");
    let south = by(180.0);
    let north = by(0.0);
    let east = by(90.0);
    let west = by(270.0);
    near(south.mean, winter.daylight, 0.35, "the south wall faces the sun all day");
    near(north.mean, 0.0, 1e-9, "the north wall gets no sun in December at 40 N");
    assert!(
        east.mean > 3.5 && east.mean < 5.5 && west.mean > 3.5 && west.mean < 5.5,
        "east / west: about half a day each: {} {}",
        east.mean,
        west.mean
    );
    assert!((east.mean - west.mean).abs() < 0.6, "east and west differ a little");
    let g = &winter.ground;
    let at = |x: f64, y: f64| -> f64 {
        let i = ((x - g.x0) / g.cell).floor() as usize;
        let j = ((y - g.y0) / g.cell).floor() as usize;
        g.hours[j * g.nx + i]
    };
    assert_eq!(at(1015.0, 2010.0), -1.0, "a cell under the mass is masked");
    assert!(at(1015.0, 2060.0) < winter.daylight - 1.0, "north of the block 40 ft off: in its shadow");
    near(at(1015.0, 1950.0), winter.daylight, 0.01, "south of it, in the open: the whole day");
    near(g.max, winter.daylight, 0.01, "no cell has more than the day");
    // a season: the mean of two days is the mean of their results
    let day2 = vec![("2026-03-20".to_string(), -7.0)];
    let d2 = sun_hours(&[m.clone()], None, 40.0, -105.0, &day2, 15.0, Some(4.0), Some(90.0), None).expect("the second day");
    let both_days = vec![("2026-12-21".to_string(), -7.0), ("2026-03-20".to_string(), -7.0)];
    let both = sun_hours(&[m.clone()], None, 40.0, -105.0, &both_days, 15.0, Some(4.0), Some(90.0), None).expect("the season");
    let mut worst = 0.0f64;
    for k in 0..both.ground.hours.len() {
        let mean = (winter.ground.hours[k] + d2.ground.hours[k]) / 2.0;
        worst = worst.max((both.ground.hours[k] - mean).abs());
    }
    assert!(worst < 1e-5, "a two-day season is the mean of the two single days: {worst}");
    near(both.daylight, (winter.daylight + d2.daylight) / 2.0, 1e-9, "the mean day length");
    // mergeResults: the same weighting
    let merged = merge_results(&[winter.clone(), d2.clone()]).expect("merged");
    assert_eq!(merged.days, 2);
    let mut worst = 0.0f64;
    for k in 0..merged.ground.hours.len() {
        worst = worst.max((merged.ground.hours[k] - both.ground.hours[k]).abs());
    }
    assert!(worst < 1e-9, "merge equals the two-day run: {worst}");
    near(merged.daylight, both.daylight, 1e-9, "and its day length");
    // the equator at an equinox: twelve hours and a little
    let mut eq_mass = m.clone();
    eq_mass["floors"] = json!(1);
    let eq_days = vec![("2026-03-20".to_string(), -5.0)];
    let eq = sun_hours(&[eq_mass], None, 0.0, -78.0, &eq_days, 15.0, Some(8.0), Some(60.0), None).expect("the equator");
    near(eq.daylight, 12.1, 0.3, "the equator at the March equinox: 12 and a little");
    // sloping ground: a south-facing rise shades the south wall
    let t = terrain_raster(|_x, y| if y < 1990.0 { (1990.0 - y) * 0.6 } else { 0.0 }, 900.0, 1800.0, 1150.0, 2200.0, 4.0);
    let hill = sun_hours(&[m.clone()], Some(&t), 40.0, -105.0, &day, 15.0, Some(4.0), Some(60.0), None).expect("the hill");
    let south_h = hill.facades.iter().find(|f| (facing(f) - 180.0).abs() < 1.0).expect("the south wall");
    assert!(south_h.mean < south.mean - 1.0, "the hill takes hours off the south wall: {} vs {}", south_h.mean, south.mean);
    // the CSVs
    let csv = facade_csv(&winter);
    assert_eq!(csv.split('\n').next().unwrap(), "mass,wall,facing_deg,floor,sun_hours_per_day");
    assert_eq!(csv.trim().split('\n').count(), 1 + 4 * 3, "header + 4 walls x 3 floors");
    let gcsv = ground_csv(&winter);
    assert_eq!(gcsv.split('\n').next().unwrap(), "x,y,sun_hours_per_day");
    assert!(gcsv.trim().split('\n').count() > 100, "header and a row per cell outside the mass");
    let fake = SunResult {
        facades: vec![Facade {
            mass: "m".into(),
            name: "=cmd()".into(),
            edge: 0,
            normal: 0.0,
            nx: 0.0,
            ny: 0.0,
            length: 1.0,
            floors: vec![1.0],
            mean: 1.0,
            points: vec![],
        }],
        ..SunResult::default()
    };
    assert!(facade_csv(&fake).contains("'=cmd()"), "a CSV cell starting with = is escaped");
    // no masses is the no_masses error
    assert_eq!(sun_hours(&[], None, 0.0, 0.0, &day, 15.0, None, None, None).unwrap_err(), "no_masses");
}

#[test]
fn the_worker_split_matches_the_whole_run() {
    let m = block();
    let both_days = vec![("2026-12-21".to_string(), -7.0), ("2026-03-20".to_string(), -7.0), ("2026-06-21".to_string(), -7.0)];
    let whole = sun_hours(&[m.clone()], None, 40.0, -105.0, &both_days, 15.0, Some(8.0), Some(60.0), None).expect("the whole run");
    let split =
        run_sun_hours(&[m.clone()], None, 40.0, -105.0, &both_days, 15.0, Some(8.0), Some(60.0), None, Some(2)).expect("the split run");
    assert_eq!(split.days, whole.days, "all days counted");
    near(split.daylight, whole.daylight, 1e-9, "the same mean day length");
    let mut worst = 0.0f64;
    for k in 0..whole.ground.hours.len() {
        worst = worst.max((split.ground.hours[k] - whole.ground.hours[k]).abs());
    }
    assert_eq!(worst, 0.0, "every cell equal (the means are exact)");
    for (a, b) in split.facades.iter().zip(whole.facades.iter()) {
        assert!((a.mean - b.mean).abs() < 1e-9, "the same wall means");
        for (p, q) in a.points.iter().zip(b.points.iter()) {
            assert!((p.hours - q.hours).abs() < 1e-9, "the same wall points");
        }
    }
    // one day or no workers runs whole; an error is the same error
    let one = vec![("2026-12-21".to_string(), -7.0)];
    let a = sun_hours(&[m.clone()], None, 40.0, -105.0, &one, 15.0, Some(8.0), Some(60.0), None).expect("one day");
    let b = run_sun_hours(&[m.clone()], None, 40.0, -105.0, &one, 15.0, Some(8.0), Some(60.0), None, Some(4)).expect("one day split");
    near(a.daylight, b.daylight, 1e-12, "one day is one job");
    let bad = vec![("nope".to_string(), -7.0), ("2026-03-20".to_string(), -7.0)];
    assert_eq!(run_sun_hours(&[m], None, 40.0, -105.0, &bad, 15.0, Some(8.0), Some(60.0), None, Some(2)).unwrap_err(), "bad_date");
}
