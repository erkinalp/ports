//! Ported from the base part of `picture-frame-solid.mjs` (0.14 MW.463 picture-frame-solid.js): every profile × outline
//! × edge closed, known volumes and sizes, rabbet, overhang flag, paper sizes, refusals. The tabs, hanging slot and
//! splitFrame need the join/cut booleans and are not tested here yet.

use cc_m3d::pictureframe::*;
use std::collections::HashMap;

fn close(a: f64, b: f64, e: f64) -> bool {
    (a - b).abs() <= e
}
fn base() -> FrameOpts {
    FrameOpts {
        pic_w: 100.0,
        pic_h: 150.0,
        mould_w: 20.0,
        mould_h: 12.0,
        glass_t: 2.0,
        mat_t: 0.0,
        back_t: 3.0,
        lip: 5.0,
        clear: 0.5,
        corner_r: 15.0,
        ..FrameOpts::default()
    }
}
fn closed(tris: &[[[f64; 3]; 3]], prec: f64) -> usize {
    let mut e: HashMap<(String, String), i32> = HashMap::new();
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
fn code(e: &cc_m3d::Error) -> String {
    e.to_string().split(':').next().unwrap_or("").to_string()
}

#[test]
fn picture_frame_sections_and_solids() {
    let base = base();
    let mut bad = 0;
    let mut n = 0;
    for outline in OUTLINES {
        for profile in PROFILES {
            for edge in EDGES {
                n += 1;
                let o = FrameOpts { outline: outline.to_string(), profile: profile.to_string(), edge: edge.to_string(), ..base.clone() };
                match frame_solid(&o) {
                    Ok(r) => {
                        let cl = closed(&r.tris, 1e5);
                        if cl != 0 || !(r.stats.volume > 0.0) || !simple_polygon(&r.rings.sec.pts) {
                            eprintln!(
                                "bad {outline}/{profile}/{edge}: closed={cl} vol={} simple={}",
                                r.stats.volume,
                                simple_polygon(&r.rings.sec.pts)
                            );
                            bad += 1;
                        }
                    }
                    Err(e) => {
                        eprintln!("{outline}/{profile}/{edge}: {e}");
                        bad += 1;
                    }
                }
            }
        }
    }
    assert!(bad == 0 && n == 4 * 9 * 5, "all {n} outline × profile × edge frames are closed, positive, simple sections");

    let flat = frame_solid(&FrameOpts { outline: "rect".into(), profile: "flat".into(), edge: "square".into(), ..base.clone() }).unwrap();
    let d = 6.0;
    let want = (130.0 * 180.0 * 12.0 - 101.0 * 151.0 * d - 90.0 * 140.0 * (12.0 - d)) / 1000.0;
    assert!(close(flat.stats.volume, want, 1e-6), "flat square rectangle volume {} vs {want}", flat.stats.volume);
    assert!(close(flat.stats.width, 130.0, 1e-9) && close(flat.stats.depth, 180.0, 1e-9) && close(flat.stats.height, 12.0, 1e-9));
    assert!(flat.stats.rabbet_depth == 6.0 && close(flat.stats.rabbet_w, 101.0, 1e-9) && close(flat.stats.rabbet_h, 151.0, 1e-9));
    let pts: Vec<[f64; 3]> = flat.tris.iter().flatten().copied().collect();
    let xs: Vec<f64> = pts.iter().filter(|p| p[2] == 0.0 && p[0].abs() < 52.0 && p[1].abs() < 77.0).map(|p| p[0]).collect();
    assert!(
        close(xs.iter().copied().fold(f64::NEG_INFINITY, f64::max), 50.5, 1e-9)
            && close(xs.iter().copied().fold(f64::INFINITY, f64::min), -50.5, 1e-9),
        "the opening in the back is 101 wide"
    );
    let zs: Vec<f64> = pts.iter().filter(|p| p[0].abs() < 46.0 && p[1].abs() < 71.0).map(|p| p[2]).collect();
    assert!(close(zs.iter().copied().fold(f64::INFINITY, f64::min), 6.0, 1e-9), "the lip underside sits 6 mm up");

    let og = frame_solid(&FrameOpts { profile: "ogee".into(), edge: "round".into(), ..base.clone() }).unwrap();
    assert!(!og.stats.flattened && og.stats.overhang == 0.0 && closed(&og.tris, 1e5) == 0, "ogee with a round edge: no undercut, no flag");
    assert!(og.stats.bridge == 5.5, "the lip bridges the rabbet by lip + clearance");
    for outline in ["oval", "arch", "rounded"] {
        let r = frame_solid(&FrameOpts { outline: outline.into(), profile: "flat".into(), edge: "square".into(), ..base.clone() }).unwrap();
        assert!(closed(&r.tris, 1e5) == 0 && r.stats.volume > 0.0, "{outline}: closed");
    }
    let ov =
        frame_solid(&FrameOpts { outline: "oval".into(), profile: "flat".into(), edge: "square".into(), n: 20, ..base.clone() }).unwrap();
    assert!(close(ov.stats.width, 130.0, 0.3) && close(ov.stats.depth, 180.0, 0.3), "oval: outside size about 130 × 180");
    let ar = frame_solid(&FrameOpts { outline: "arch".into(), profile: "flat".into(), edge: "square".into(), ..base.clone() }).unwrap();
    assert!(close(ar.stats.width, 130.0, 1e-6) && close(ar.stats.depth, 180.0, 0.2), "arch: outside size 130 × 180");
    let sc = frame_solid(&FrameOpts { profile: "scoop".into(), edge: "square".into(), ..base.clone() }).unwrap();
    assert!(sc.stats.flattened && sc.stats.overhang <= 45.0 + 1e-6, "scoop at the 45° limit: flagged flattened");
    let sc2 = frame_solid(&FrameOpts { profile: "scoop".into(), edge: "square".into(), max_overhang: 85.0, ..base.clone() }).unwrap();
    assert!(!sc2.stats.flattened && sc2.stats.overhang > 60.0, "the same scoop at 85° is left alone");

    assert_eq!(paper_size("A4"), Some([210.0, 297.0]));
    assert_eq!(paper_size("8x10"), Some([203.2, 254.0]));
    assert_eq!(paper_size("nope"), None);

    let err = |o: FrameOpts| -> String { frame_solid(&o).unwrap_err().to_string() };
    assert_eq!(code(&cc_m3d::Error::Msg(err(FrameOpts { outline: "rounded".into(), corner_r: 4.0, ..base.clone() }))), "radius");
    assert_eq!(code(&cc_m3d::Error::Msg(err(FrameOpts { outline: "rounded".into(), corner_r: 60.0, ..base.clone() }))), "radius");
    assert_eq!(
        code(&cc_m3d::Error::Msg(err(FrameOpts { outline: "oval".into(), pic_w: 200.0, pic_h: 20.0, lip: 10.0, ..base.clone() }))),
        "radius"
    );
    assert_eq!(code(&cc_m3d::Error::Msg(err(FrameOpts { mould_h: 7.0, ..base.clone() }))), "rabbet");
    assert_eq!(code(&cc_m3d::Error::Msg(err(FrameOpts { mould_w: 8.0, ..base.clone() }))), "rabbet");
    assert_eq!(code(&cc_m3d::Error::Msg(err(FrameOpts { pic_w: 5.0, ..base.clone() }))), "size");
    assert_eq!(code(&cc_m3d::Error::Msg(err(FrameOpts { outline: "arch".into(), pic_w: 200.0, pic_h: 90.0, ..base.clone() }))), "size");
    assert_eq!(code(&cc_m3d::Error::Msg(err(FrameOpts { profile: "nope".into(), ..base.clone() }))), "profile");
    assert_eq!(code(&cc_m3d::Error::Msg(err(FrameOpts { tabs: 2.0, ..base.clone() }))), "cut");
}
