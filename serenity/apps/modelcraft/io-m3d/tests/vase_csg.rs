//! The CSG part of `vase-solid.mjs` (0.13 MW.101): drain holes cut through the floor with the manifold wrapper.

use cc_io_m3d::gridbin_bool::ManifoldBool;
use cc_m3d::vase::*;
use serde_json::json;

fn close(a: f64, b: f64, e: f64) -> bool {
    (a - b).abs() <= e
}
fn base() -> VaseOpts {
    VaseOpts::default()
}
fn pot() -> VaseOpts {
    VaseOpts { width: 150.0, foot_w: Some(120.0), mouth_w: Some(140.0), ..VaseOpts::default() }
}
fn with_holes(mut o: VaseOpts, h: serde_json::Value) -> VaseOpts {
    o.holes = h;
    o
}
fn cut(o: &VaseOpts) -> Result<VaseSolid, String> {
    let mut mb = ManifoldBool;
    vase_solid(o, Some(&mut mb)).map_err(|e| e.to_string())
}

#[test]
fn vase_holes_cut_and_old_forms() {
    let hole0 = vase_solid(&base(), None).unwrap();
    let hz = cut(&with_holes(base(), json!({"count": 3, "dia": 8}))).unwrap();
    assert!(hz.tris.len() > hole0.tris.len(), "holes 3 x 8 mm: more triangles");
    assert!(
        hz.stats.volume < hole0.stats.volume - 3.0 * core::f64::consts::PI * 16.0 * 2.0 / 1000.0 * 0.9,
        "holes 3 x 8 mm: the volume drops by the three plugs"
    );

    let ang = |h: &MadeHole| -> i64 { ((h.y.atan2(h.x) * 180.0 / core::f64::consts::PI + 360.0) % 360.0).round() as i64 };
    let r1 = cut(&with_holes(pot(), json!({"mid": true, "midDia": 12, "count": 6, "dia": 6, "circle": 70, "start": 0}))).unwrap();
    let hp = r1.holes.as_ref().unwrap();
    let ring1: Vec<&MadeHole> = hp.made.iter().filter(|h| h.x != 0.0 || h.y != 0.0).collect();
    assert!(hp.made.len() == 7 && hp.left.is_empty() && hp.made[0].dia == 12.0, "holes: middle 12 mm + 6 x 6 mm = seven");
    assert!(
        ring1.iter().all(|h| (h.x.hypot(h.y) - 35.0).abs() < 1e-6)
            && ring1.iter().map(|h| ang(h)).collect::<Vec<_>>() == vec![0, 60, 120, 180, 240, 300],
        "ring at 35 mm from the centre, every 60 from 0"
    );
    let r2 = cut(&with_holes(pot(), json!({"mid": true, "midDia": 12, "count": 6, "dia": 6, "circle": 70, "start": 30}))).unwrap();
    let hp2 = r2.holes.as_ref().unwrap();
    assert!(
        hp2.made.iter().filter(|h| h.x != 0.0 || h.y != 0.0).map(ang).collect::<Vec<_>>() == vec![30, 90, 150, 210, 270, 330],
        "start angle 30 turns the ring by 30"
    );
    let r3 = cut(&with_holes(pot(), json!({"mid": false, "midDia": 0, "count": 25, "dia": 10, "circle": 40, "start": 0}))).unwrap();
    let hp3 = r3.holes.as_ref().unwrap();
    assert!(
        hp3.made.len() + hp3.left.len() == 25
            && !hp3.left.is_empty()
            && hp3.made.len() > 1
            && hp3.left.iter().all(|x| x.why == "neighbour"),
        "holes: 25 x 10 on 40 made with fewer, left out for neighbour"
    );
    let r4 = cut(&with_holes(pot(), json!({"mid": true, "midDia": 30, "count": 6, "dia": 10, "circle": 40, "start": 0}))).unwrap();
    let hp4 = r4.holes.as_ref().unwrap();
    assert!(
        hp4.left.len() == 6 && hp4.left.iter().all(|x| x.why == "middle") && hp4.made.len() == 1,
        "holes: ring holes too near a big middle hole left out (middle)"
    );
    let r6 = plan_holes(&json!({"mid": false, "count": 3, "dia": 6, "circle": 130, "start": 0}), r1.rings.floor.as_ref().unwrap())
        .unwrap()
        .unwrap();
    assert!(r6.made.is_empty() && r6.left.iter().all(|x| x.why == "edge"), "holes: a circle beyond the floor leaves every hole out (edge)");
    assert!(
        cut(&with_holes(pot(), json!({"mid": false, "count": 3, "dia": 6, "circle": 130}))).is_err(),
        "holes: nothing fits at all is refused"
    );
    assert!(vase_solid(&with_holes(pot(), json!({"mid": false, "count": 26, "dia": 2})), None).is_err(), "holes: more than 25 refused");

    // the old forms: count 3 = three ring holes, count 1 = the middle hole only
    let ol3 = cut(&with_holes(base(), json!({"count": 3, "dia": 8}))).unwrap();
    let nw3 = cut(&with_holes(base(), json!({"mid": false, "midDia": 8, "count": 3, "dia": 8, "circle": 0, "start": 0}))).unwrap();
    assert!(
        close(ol3.stats.volume, nw3.stats.volume, 1e-9) && ol3.holes.as_ref().is_some_and(|h| h.made.len() == 3),
        "old form count 3 = the same three holes (volume equal)"
    );
    let ol1 = cut(&with_holes(base(), json!({"count": 1, "dia": 8}))).unwrap();
    let nw1 = cut(&with_holes(base(), json!({"mid": true, "midDia": 8, "count": 0, "dia": 8}))).unwrap();
    assert!(
        close(ol1.stats.volume, nw1.stats.volume, 1e-9) && ol1.holes.as_ref().is_some_and(|h| h.made.len() == 1),
        "old form count 1 = the middle hole only (volume equal)"
    );

    // plan only: the holes are reported, nothing is cut
    let po = vase_solid(&with_holes(pot(), json!({"mid": true, "midDia": 12, "count": 6, "dia": 6, "circle": 70})).clone(), None);
    // no ops and holes asked → cut refusal unless holes_plan_only
    assert!(po.as_ref().is_err_and(|e| e.to_string().starts_with("cut")));
    let mut plan = pot();
    plan.holes = json!({"mid": true, "midDia": 12, "count": 6, "dia": 6, "circle": 70});
    plan.holes_plan_only = true;
    let pp = vase_solid(&plan, None).unwrap();
    let plain = vase_solid(&pot(), None).unwrap();
    assert!(pp.tris.len() == plain.tris.len() && pp.holes.is_some_and(|h| h.made.len() == 7), "plan only: plan reported, skin unchanged");
}
