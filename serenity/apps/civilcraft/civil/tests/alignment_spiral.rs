//! alignment.js's transition/spiral model against the values the 0.16.0 JS module returns under `node`
//! (oracle scripts kept out of the repo): clothoid / cubic / bloss / helmert / sinehalf / sine constants and
//! points, the tangent–spiral–curve–spiral–tangent alignment, its elements, records, point/station queries
//! and the compound block (`lsc`).

use cc_civil::alignment::{Pi, build_alignment, cubic_param_for, spiral_at, spiral_constants, transition_at, transition_length};

fn close(a: f64, b: f64, eps: f64) {
    assert!((a - b).abs() <= eps, "{a} != {b}");
}

fn spiral_al() -> cc_civil::alignment::Alignment {
    build_alignment(
        &[
            Pi { x: 0.0, y: 0.0, ..Default::default() },
            Pi { x: 500.0, y: 0.0, r: 200.0, ls1: 60.0, ls2: 40.0, ..Default::default() },
            Pi { x: 900.0, y: 300.0, ..Default::default() },
        ],
        100.0,
    )
}

#[test]
fn clothoid_spiral_alignment_matches_the_node_oracle() {
    let al = spiral_al();
    assert!(al.ok(), "{:?}", al.errors);
    close(al.length, 995.035_168_543, 1e-8);
    close(al.end, 1095.035_168_543, 1e-8);
    let kinds: Vec<(&str, &str)> = al.elements.iter().map(|e| (e.kind(), e.spiral().map_or("", |s| s.io))).collect();
    assert_eq!(kinds, vec![("line", ""), ("spiral", "in"), ("arc", ""), ("spiral", "out"), ("line", "")]);
    let lens: Vec<f64> = al.elements.iter().map(cc_civil::alignment::Element::len).collect();
    for (got, want) in lens.iter().zip([403.799_658_903, 60.0, 78.700_221_759, 40.0, 412.535_287_881]) {
        close(*got, want, 1e-8);
    }
    let stas: Vec<f64> = al.elements.iter().map(cc_civil::alignment::Element::sta).collect();
    for (got, want) in stas.iter().zip([100.0, 503.799_658_903, 563.799_658_903, 642.499_880_662, 682.499_880_662]) {
        close(*got, want, 1e-8);
    }
    // the spiral-in element: its end, heading, offsets, tangent lengths and PI
    let sp = al.elements[1].spiral().expect("spiral");
    close(sp.p0.x, 403.799_658_903, 1e-8);
    close(sp.p0.y, 0.0, 1e-9);
    close(sp.p1.x, 463.664_799_455, 1e-8);
    close(sp.p1.y, 2.995_182_022, 1e-8);
    close(sp.dir0, 0.0, 1e-12);
    close(sp.xc, 59.865_140_552_006, 1e-11);
    close(sp.yc, 2.995_182_021_777, 1e-11);
    close(sp.tan_long, 40.047_244_629_017, 1e-11);
    close(sp.tan_short, 20.042_956_721_95, 1e-11);
    close(sp.pi.x, 443.846_903_532, 1e-8);
    close(sp.pi.y, 0.0, 1e-8);
    let so = al.elements[3].spiral().expect("spiral out");
    close(so.p1.x, 569.971_769_695, 1e-8);
    close(so.p1.y, 52.478_827_271, 1e-8);
    close(so.dir0, 0.543_501_108_793, 1e-11);
    close(so.xc, 39.960_018_514_246, 1e-11);
    close(so.yc, 1.332_381_255_358, 1e-11);
    close(so.tan_long, 26.680_648_305_873, 1e-11);
    close(so.tan_short, 13.346_044_842_598, 1e-11);
    close(so.pi.x, 548.627_251_05, 1e-8);
    close(so.pi.y, 36.470_438_288, 1e-8);
    // the curve record (al.curves)
    let c = al.curves()[0];
    close(c.r, 200.0, 0.0);
    assert!(c.ccw);
    close(c.ls1, 60.0, 0.0);
    close(c.ls2, 40.0, 0.0);
    close(c.lp1, 60.0, 0.0);
    close(c.lp2, 40.0, 0.0);
    close(c.theta1, 0.15, 1e-12);
    close(c.theta2, 0.1, 1e-12);
    close(c.t1, 96.200_341_096_91, 1e-10);
    close(c.t2, 87.464_712_118_572, 1e-10);
    close(c.es, 11.390_121_485_113, 1e-10);
    close(c.lc, 78.700_221_758_657, 1e-9);
    close(c.ts, 503.799_658_903_09, 1e-8);
    close(c.sc, 563.799_658_903_09, 1e-8);
    close(c.cs, 642.499_880_661_746, 1e-8);
    close(c.st, 682.499_880_661_746, 1e-8);
    // pointAt, stationOffset, keyStations
    let q = al.point_at(520.0).expect("point");
    close(q.x, 419.999_806_27, 1e-8);
    close(q.y, 0.059_052_226, 1e-8);
    close(q.dir, 0.010_935_460_486, 1e-11);
    let s = al.station_offset(520.0, 20.0).expect("station offset");
    close(s.sta, 622.820_272_663, 1e-8);
    close(s.off, 0.261_630_471, 1e-8);
    close(s.x, 519.887_354_763, 1e-8);
    close(s.y, 20.236_138_844, 1e-8);
    assert!(!s.outside);
    let keys = al.key_stations();
    let want = [
        (100.0, "Start"),
        (503.799_658_903, "TS"),
        (563.799_658_903, "SC"),
        (642.499_880_662, "CS"),
        (682.499_880_662, "ST"),
        (1095.035_168_543, "End"),
    ];
    assert_eq!(keys.len(), want.len());
    for ((got_sta, got_kind), (w_sta, w_kind)) in keys.iter().zip(want) {
        close(*got_sta, w_sta, 1e-8);
        assert_eq!(*got_kind, w_kind);
    }
}

#[test]
fn transition_kinds_match_the_node_oracle() {
    let k = spiral_constants(200.0, 60.0, "clothoid");
    close(k.th, 0.15, 1e-12);
    close(k.xc, 59.865_140_552_006, 1e-11);
    close(k.yc, 2.995_182_021_777, 1e-11);
    close(k.p, 0.749_397_608_986, 1e-11);
    close(k.k, 29.977_514_057_286, 1e-11);
    close(k.len, 60.0, 0.0);
    // cubic: point at l = 20, its true length and constants
    let (x, y, th) = transition_at("cubic", 20.0, 200.0, 60.0);
    close(x, 19.999_444_543_013, 1e-11);
    close(y, 0.111_101_853_752, 1e-11);
    close(th, 0.016_664_198_222, 1e-11);
    close(transition_length("cubic", 200.0, 60.0), 60.134_581_375_867, 1e-11);
    let c = spiral_constants(200.0, 60.0, "cubic");
    close(c.th, 0.148_889_947_609, 1e-11);
    close(c.xc, 60.0, 1e-10);
    close(c.yc, 3.0, 1e-10);
    close(c.p, 0.787_270_573_66, 1e-10);
    close(c.k, 30.331_909_413_951, 1e-10);
    close(c.len, 60.134_581_375_867, 1e-11);
    for (kind, ax, ay, ath, xc, yc, p, kk) in [
        (
            "bloss",
            19.999_871_263_591,
            0.048_147_868_616,
            0.009_259_259_259,
            59.876_917_116_246,
            2.695_542_587_53,
            0.449_758_174_738,
            29.989_290_621_526,
        ),
        (
            "helmert",
            19.999_921_614_929,
            0.037_036_901_557,
            0.007_407_407_407,
            59.879_326_535_816,
            2.620_603_115_987,
            0.374_818_703_196,
            29.991_700_041_096,
        ),
        (
            "sinehalf",
            19.999_890_439_405,
            0.044_054_451_776,
            0.008_650_332_843,
            59.877_718_615_025,
            2.671_782_760_572,
            0.425_998_347_781,
            29.990_092_120_305,
        ),
        (
            "sine",
            19.999_967_465_864,
            0.021_973_254_168,
            0.005_268_033_507,
            59.881_862_408_364,
            2.539_727_314_157,
            0.293_942_901_365,
            29.994_235_913_644,
        ),
    ] {
        let (x, y, th) = transition_at(kind, 20.0, 200.0, 60.0);
        close(x, ax, 1e-11);
        close(y, ay, 1e-11);
        close(th, ath, 1e-11);
        close(transition_length(kind, 200.0, 60.0), 60.0, 0.0);
        let s = spiral_constants(200.0, 60.0, kind);
        close(s.th, 0.15, 1e-12);
        close(s.xc, xc, 1e-10);
        close(s.yc, yc, 1e-10);
        close(s.p, p, 1e-10);
        close(s.k, kk, 1e-10);
    }
    close(cubic_param_for(200.0, 60.0), 59.866_314_364_36, 1e-10);
    // a cubic transition element along the alignment
    let al = build_alignment(
        &[
            Pi { x: 0.0, y: 0.0, ..Default::default() },
            Pi { x: 500.0, y: 0.0, r: 200.0, ls1: 60.0, ls2: 40.0, tr: "cubic", ..Default::default() },
            Pi { x: 900.0, y: 300.0, ..Default::default() },
        ],
        100.0,
    );
    assert!(al.ok(), "{:?}", al.errors);
    let sp = al.elements[1].spiral().expect("spiral");
    assert_eq!(sp.tr, "cubic");
    assert_eq!(sp.io, "in");
    close(sp.len, 60.134_581_375_867, 1e-11);
    // pointAt 12 along the cubic spiral: the transition's point (x, y) from its start along its heading
    let q = spiral_at(sp, 12.0);
    let (cx, cy, _) = transition_at("cubic", 12.0, 200.0, 60.0);
    close(q.x - sp.p0.x, cx, 1e-11);
    close(q.y - sp.p0.y, cy, 1e-11);
}

#[test]
fn compound_block_with_lsc_matches_the_node_oracle() {
    let al = build_alignment(
        &[
            Pi { x: 0.0, y: 0.0, ..Default::default() },
            Pi { x: 600.0, y: 0.0, r: 200.0, ls1: 30.0, lsc: 20.0, ..Default::default() },
            Pi { x: 900.0, y: 300.0, r: 200.0, ls2: 30.0, lsc: 20.0, ..Default::default() },
            Pi { x: 1400.0, y: 600.0, ..Default::default() },
        ],
        0.0,
    );
    assert!(al.ok(), "{:?}", al.errors);
    close(al.length, 1608.277_082_84, 1e-8);
    let kinds: Vec<(&str, &str, f64)> = al.elements.iter().map(|e| (e.kind(), e.spiral().map_or("", |s| s.io), e.len())).collect();
    let want = [
        ("line", "", 502.347_561_923),
        ("spiral", "in", 30.0),
        ("arc", "", 218.835_181_998),
        ("spiral", "cs", 20.0),
        ("arc", "", 110.751_281_944),
        ("spiral", "out", 30.0),
        ("line", "", 696.343_056_974),
    ];
    assert_eq!(kinds.len(), want.len());
    for ((k, io, l), (wk, wio, wl)) in kinds.iter().zip(want) {
        assert_eq!((*k, *io), (wk, wio));
        close(*l, wl, 1e-8);
    }
    let cs = al.elements[3].spiral().expect("cs spiral");
    assert_eq!(cs.io, "cs");
    close(cs.k1, 1.0 / 200.0, 1e-15);
    close(cs.k2, -1.0 / 200.0, 1e-15);
    let c = al.curves();
    assert_eq!(c.len(), 2);
    close(c[0].ts, 502.347_561_923, 1e-8);
    close(c[0].sc, 532.347_561_923, 1e-8);
    close(c[0].cs, 751.182_743_921, 1e-8);
    close(c[0].st, 751.182_743_921, 1e-8);
    close(c[0].lsc, 20.0, 0.0);
    assert_eq!(c[0].compound_with, None);
    close(c[0].es, 0.0, 0.0); // the compound records carry Es 0 (the JS BuiltCurve has no Es)
    close(c[1].ts, 771.182_743_921, 1e-8);
    close(c[1].st, 911.934_025_866, 1e-8);
    assert_eq!(c[1].compound_with, Some(1));
    close(c[1].r, 200.0, 0.0);
}
