//! Ported from the body/section/offset part of `vase-solid-test.mjs` (0.13 MW.101 vase-solid.js): the body profiles,
//! drawn profiles, sections and plan offsets. The mesh builder (vaseSolid, holes, saucer, lid) is left OPEN.

use cc_m3d::vase::*;
use serde_json::json;

fn close(a: f64, b: f64, e: f64) -> bool {
    (a - b).abs() <= e
}

#[test]
fn vase_body_profiles_and_sections() {
    let base = BodyOpts::default();
    for b in BODIES.iter().filter(|x| **x != "drawn") {
        let p = body_profile(&BodyOpts { body: (*b).into(), ..base.clone() }).unwrap();
        assert!(p.r.iter().copied().fold(f64::INFINITY, f64::min) >= 3.0 - 1e-9, "{b}: radius never under wall + 1");
        assert!(close(p.r.iter().copied().fold(f64::NEG_INFINITY, f64::max), 45.0, 1e-6), "{b}: widest 45 mm");
    }
    let dr =
        body_profile(&BodyOpts { body: "drawn".into(), points: vec![[0.0, 0.6], [0.3, 1.0], [0.55, 0.4], [1.0, 0.8]], ..base.clone() })
            .unwrap();
    assert!(
        close(dr.r.iter().copied().fold(f64::NEG_INFINITY, f64::max), 45.0, 1e-6)
            && dr.r.iter().copied().fold(f64::INFINITY, f64::min) >= 3.0 - 1e-9,
        "drawn profile with a waist: widest 45, no overshoot"
    );
    let dz = body_profile(&BodyOpts { body: "drawn".into(), points: vec![[0.0, 0.6], [0.5, 1.0], [0.6, 0.0], [1.0, 0.8]], ..base.clone() })
        .unwrap();
    assert!(
        dz.held && dz.r.iter().copied().fold(f64::INFINITY, f64::min) >= 3.0 - 1e-9,
        "a point dragged to radius 0 is held at wall + 1 and said so"
    );
    assert!(
        body_profile(&BodyOpts { body: "drawn".into(), points: vec![[0.0, 1.0], [1.0, 1.0]], ..base.clone() })
            .unwrap_err()
            .to_string()
            .starts_with("profile"),
        "drawn: under 3 points refused"
    );

    let n = 96;
    for (k, o) in [
        ("round", json!({})),
        ("polygon", json!({"sides": 8, "rounding": 0.3})),
        ("star", json!({"points": 5, "depth": 0.4})),
        ("wave", json!({"count": 6, "depth": 0.2})),
        ("outline", json!({"points": [[0, 0], [4, 0], [4, 2], [0, 2]]})),
    ] {
        let s = section(k, n, &o).unwrap();
        assert!(
            s.len() == n
                && close(s.iter().copied().fold(f64::NEG_INFINITY, f64::max), 1.0, 1e-9)
                && s.iter().copied().fold(f64::INFINITY, f64::min) > 0.0,
            "section {k}: n radii, largest 1"
        );
    }
    let sq = section("polygon", n, &json!({"sides": 4, "rounding": 0})).unwrap();
    assert!(
        close(sq.iter().copied().fold(f64::INFINITY, f64::min), core::f64::consts::FRAC_1_SQRT_2, 1e-6),
        "polygon 4 sides: flat sides at 0.707"
    );
    let sw = section("outline", n, &json!({"points": [[0, 0], [4, 0], [4, 4], [3, 4], [3, 1], [2, 1], [2, 4], [0, 4]]}));
    assert!(sw.is_err(), "an outline a ray crosses twice is refused");
    // plan ring offset: a square moves out, a tiny ring caps at 3 x the offset
    let ring = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let out = offset_ring(&ring, 0.1);
    assert!(out.len() == 4 && close(out[0][0], -0.1, 1e-9) && close(out[0][1], -0.1, 1e-9));
    assert!(max_rows(96, true) > 100);
}
