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

    // drain hole layout
    let floor: Vec<[f64; 2]> = (0..96)
        .map(|i| {
            let a = core::f64::consts::TAU * i as f64 / 96.0;
            [45.0 * a.cos(), 45.0 * a.sin()]
        })
        .collect();
    let ang = |x: f64, y: f64| -> i64 { ((y.atan2(x) * 180.0 / core::f64::consts::PI + 360.0) % 360.0).round() as i64 };
    let r1 = plan_holes(&json!({"mid": true, "midDia": 12, "count": 6, "dia": 6, "circle": 70, "start": 0}), &floor).unwrap().unwrap();
    let ring1: Vec<&MadeHole> = r1.made.iter().filter(|h| h.x != 0.0 || h.y != 0.0).collect();
    assert!(r1.made.len() == 7 && r1.left.is_empty() && r1.made[0].dia == 12.0, "middle 12 mm + 6 x 6 mm = seven");
    assert!(
        ring1.iter().all(|h| (h.x.hypot(h.y) - 35.0).abs() < 1e-6)
            && ring1.iter().map(|h| ang(h.x, h.y)).collect::<Vec<_>>() == vec![0, 60, 120, 180, 240, 300],
        "ring at 35 mm every 60 from 0"
    );
    let r2 = plan_holes(&json!({"mid": true, "midDia": 12, "count": 6, "dia": 6, "circle": 70, "start": 30}), &floor).unwrap().unwrap();
    assert!(
        r2.made.iter().filter(|h| h.x != 0.0 || h.y != 0.0).map(|h| ang(h.x, h.y)).collect::<Vec<_>>() == vec![30, 90, 150, 210, 270, 330],
        "start angle 30 turns the ring by 30"
    );
    let r3 = plan_holes(&json!({"mid": false, "midDia": 0, "count": 25, "dia": 10, "circle": 40, "start": 0}), &floor).unwrap().unwrap();
    assert!(
        r3.made.len() + r3.left.len() == 25 && !r3.left.is_empty() && r3.made.len() > 1 && r3.left.iter().all(|x| x.why == "neighbour"),
        "25 x 10 on 40: made with fewer, left out for neighbour"
    );
    let r4 = plan_holes(&json!({"mid": true, "midDia": 30, "count": 6, "dia": 10, "circle": 40, "start": 0}), &floor).unwrap().unwrap();
    assert!(
        r4.left.len() == 6 && r4.left.iter().all(|x| x.why == "middle") && r4.made.len() == 1,
        "ring holes too near a big middle hole left out (middle)"
    );
    let r6 = plan_holes(&json!({"mid": false, "count": 3, "dia": 6, "circle": 130, "start": 0}), &floor).unwrap().unwrap();
    assert!(r6.made.is_empty() && r6.left.iter().all(|x| x.why == "edge"), "a circle beyond the floor leaves every hole out (edge)");
    assert!(plan_holes(&json!({"mid": false, "count": 26, "dia": 2}), &floor).is_err(), "more than 25 refused");
    let old3 = normalize_holes(&json!({"count": 3, "dia": 8})).unwrap().unwrap();
    assert!(!old3.mid && old3.count == 3 && old3.circle == 0.0);
    let old1 = normalize_holes(&json!({"count": 1, "dia": 8})).unwrap().unwrap();
    assert!(old1.mid && old1.count == 0 && old1.mid_dia == 8.0);
    assert!(normalize_holes(&json!({})).unwrap().is_none());
    assert!(
        plan_holes(&json!({"mid": false, "count": 9, "dia": 60}), &floor).is_ok(),
        "planning itself reports left-outs; the vase refuses when nothing fits"
    );
}

fn base_opts() -> VaseOpts {
    VaseOpts::default()
}
fn closed(tris: &[[[f64; 3]; 3]], prec: f64) -> usize {
    let mut e: std::collections::HashMap<(String, String), i32> = std::collections::HashMap::new();
    let key = |p: [f64; 3]| format!("{},{},{}", (p[0] * prec).round(), (p[1] * prec).round(), (p[2] * prec).round());
    for [a, b, c] in tris {
        let (ka, kb, kc) = (key(*a), key(*b), key(*c));
        if ka != kb && kb != kc && ka != kc {
            for (p, q) in [(ka.clone(), kb.clone()), (kb, kc.clone()), (kc, ka.clone())] {
                *e.entry((p, q)).or_insert(0) += 1;
            }
        }
    }
    e.iter().filter(|((p, q), n)| **n != 1 || e.get(&(q.clone(), p.clone())).copied() != Some(1)).count()
}

#[test]
fn vase_solid_base_meshes() {
    let cases: [(&str, VaseOpts); 6] = [
        ("belly round hollow", base_opts()),
        ("straight", VaseOpts { body: "straight".into(), ..base_opts() }),
        ("ribs", VaseOpts { pattern: "ribs".into(), pat_count: 24.0, pat_depth: 2.0, ..base_opts() }),
        ("diamond", VaseOpts { pattern: "diamond".into(), pat_count: 12.0, pat_depth: 1.5, ..base_opts() }),
        ("foot", VaseOpts { foot_height: 5.0, foot_inset: 3.0, ..base_opts() }),
        ("solid", VaseOpts { hollow: false, ..base_opts() }),
    ];
    let mut res = std::collections::HashMap::new();
    for (name, o) in &cases {
        let r = vase_solid(o, None).unwrap();
        assert!(closed(&r.tris, 1e5) == 0 && volume_tris(&r.tris) > 0.0, "vase {name}: closed, outward");
        assert!(r.tris.len() <= MAX_TRIS && r.stats.triangles == r.tris.len());
        res.insert(*name, r);
    }
    let st = &res["belly round hollow"].stats;
    assert!(close(st.height, 120.0, 0.1) && close(st.width, 90.0, 0.1) && close(st.depth, 90.0, 0.1), "belly: 120 high, 90 wide");
    let sv = &res["straight"].stats;
    let (rr, w, f, hh, nn) = (45.0, 2.0, 2.0, 120.0, 96.0);
    let area = |r: f64| (nn / 2.0) * r * r * (core::f64::consts::PI * 2.0 / nn).sin();
    let want = (area(rr) * hh - area(rr - w / (core::f64::consts::PI / nn).cos()) * (hh - f)) / 1000.0;
    assert!((sv.volume - want).abs() / want < 0.005, "straight round hollow: volume {} against formula {want}", sv.volume);
    assert!(close(sv.thinnest.unwrap_or(f64::NAN), 2.0, 0.05), "straight round: thinnest wall near 2");
    assert!(res["ribs"].stats.thinnest.unwrap_or(0.0) >= 2.0 - 0.1, "ribs thinnest not under wall - 0.1");
    assert!(res["solid"].stats.thinnest.is_none(), "solid: one skin with a flat top, no wall measured");
    assert!(!res["solid"].rings.hollow);
    assert!(close(res["foot"].stats.height, 120.0, 0.1), "foot 5: still 120 high");
    // refusals
    let bad = |o: VaseOpts| vase_solid(&o, None).unwrap_err().to_string();
    assert!(bad(VaseOpts { wall: 0.3, ..base_opts() }).starts_with("wall"));
    assert!(bad(VaseOpts { mouth_w: Some(3.0), body: "tulip".into(), ..base_opts() }).starts_with("mouth"));
    assert!(bad(VaseOpts { twist: 721.0, ..base_opts() }).starts_with("twist"));
    assert!(vase_solid(&VaseOpts { twist: 720.0, ..base_opts() }, None).is_ok());
    let cap = max_rows(96, true);
    assert!(
        cap > 100 && bad(VaseOpts { rows: 20.0 * ((cap + 1 + 19) / 20) as f64, ..base_opts() }).starts_with("size"),
        "more levels than the triangle limit allows refused"
    );
    assert!(vase_solid(&VaseOpts { rows: 100.0, n: 96.0, ..base_opts() }, None).unwrap().tris.len() <= MAX_TRIS);

    // the remaining option cases of the JS test
    let tw = vase_solid(
        &VaseOpts {
            section: "polygon".into(),
            section_opt: json!({"sides": 8}),
            top: "round".into(),
            top_opt: json!({}),
            twist: 90.0,
            ..base_opts()
        },
        None,
    )
    .unwrap();
    assert!(closed(&tw.tris, 1e5) == 0 && tw.stats.volume > 0.0, "polygon 8 to round, twist 90: closed");
    assert!(
        tw.rings.top.len() == 96 && (tw.rings.top[0][0].hypot(tw.rings.top[0][1]) - 35.0).abs() < 1.2,
        "twist: a ring of 96 points at the mouth, radius ~35"
    );
    assert!(
        (tw.rings.top[0][1].atan2(tw.rings.top[0][0]) - core::f64::consts::FRAC_PI_2).abs() < 0.05,
        "twist 90: the mouth ring is turned a quarter (first point at 90 deg)"
    );
    let st = vase_solid(
        &VaseOpts {
            section: "star".into(),
            section_opt: json!({"points": 8, "depth": 0.6}),
            top: "star".into(),
            top_opt: json!({"points": 8, "depth": 0.6}),
            ..base_opts()
        },
        None,
    )
    .unwrap();
    assert!(closed(&st.tris, 1e5) == 0, "star: closed, outward");
    let thin = st.stats.thinnest.unwrap_or(f64::NAN);
    assert!(thin < 1.97 && thin > 0.3, "star: the real thinnest wall is measured ({thin}), under the wall at the tips");
    let spread = st.rings.inner_top.as_ref().unwrap().iter().map(|p| p[0].hypot(p[1])).fold(f64::NEG_INFINITY, f64::max)
        - st.rings.inner_top.as_ref().unwrap().iter().map(|p| p[0].hypot(p[1])).fold(f64::INFINITY, f64::min);
    assert!(spread > 5.0, "star vase: the mouth is a star (the lip follows it)");
    for (name, o) in [
        ("ribs 24", VaseOpts { pattern: "ribs".into(), pat_count: 24.0, pat_depth: 2.0, ..base_opts() }),
        ("rings", VaseOpts { pattern: "rings".into(), pat_count: 6.0, pat_depth: 1.5, ..base_opts() }),
        ("diamond", VaseOpts { pattern: "diamond".into(), pat_count: 12.0, pat_depth: 1.5, ..base_opts() }),
    ] {
        let r = vase_solid(&o, None).unwrap();
        assert!(closed(&r.tris, 1e5) == 0 && r.stats.volume > 0.0, "vase {name}: closed, outward");
        if name == "ribs 24" {
            assert!(r.stats.thinnest.unwrap_or(0.0) >= 2.0 - 0.1, "ribs 24 depth 2 on a round section: thinnest not under wall - 0.1");
        }
    }
    // a star lid: the lip follows the star mouth
    let sl = lid_solid(&st, &LidOpts { gap: 0.4, lip_depth: 8.0, cap: 2.4, knob: true, knob_dia: 16.0, knob_height: 10.0 }).unwrap();
    assert!(closed(&sl.tris, 1e5) == 0 && volume_tris(&sl.tris) > 0.0, "lid with knob on a star vase: closed, outward");
    let ln = lid_solid(&res["belly round hollow"], &LidOpts::default()).unwrap();
    assert!(closed(&ln.tris, 1e5) == 0 && volume_tris(&ln.tris) > 0.0, "lid without a knob: closed, outward");
}

#[test]
fn vase_saucer_and_lid() {
    let fo = vase_solid(&VaseOpts { foot_height: 5.0, foot_inset: 3.0, ..base_opts() }, None).unwrap();
    let sa = saucer_solid(&fo, &SaucerOpts { gap: 3.0, rim: 12.0, wall: 2.0, floor: 2.0, flare: None }).unwrap();
    assert!(closed(&sa.tris, 1e5) == 0 && volume_tris(&sa.tris) > 0.0, "saucer: closed, outward");
    let fw = &fo.rings.foot_wide;
    let fl = &sa.rings.0;
    let mut gap_min = f64::INFINITY;
    for j in 0..fw.len() {
        gap_min = gap_min.min(fl[j][0].hypot(fl[j][1]) - fw[j][0].hypot(fw[j][1]));
    }
    assert!((gap_min - 3.0).abs() < 0.15, "saucer floor is the typed gap (3 mm) wider than the foot all round: {gap_min}");
    for knob in [false, true] {
        let o = LidOpts { gap: 0.4, lip_depth: 8.0, cap: 2.4, knob, knob_dia: 16.0, knob_height: 10.0 };
        let lid = lid_solid(&fo, &o).unwrap();
        assert!(closed(&lid.tris, 1e5) == 0 && volume_tris(&lid.tris) > 0.0, "lid knob={knob}: closed, outward");
    }
    let solid = vase_solid(&VaseOpts { hollow: false, ..base_opts() }, None).unwrap();
    assert!(lid_solid(&solid, &LidOpts::default()).is_err(), "a lid on a solid vase refused");
}
