//! The CSG part of `picture-frame-solid.mjs` (0.14 MW.463): turn tabs and the keyhole hanging slot, cut through the
//! manifold wrapper (`io_m3d::gridbin_bool::ManifoldBool`). splitFrame is not ported yet.

use cc_io_m3d::gridbin_bool::ManifoldBool;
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

#[test]
fn picture_frame_tabs_and_hang() {
    let b = base();
    let flat = frame_solid(&FrameOpts { outline: "rect".into(), profile: "flat".into(), edge: "square".into(), ..b.clone() }).unwrap();
    let mut mb = ManifoldBool;
    let tabs = frame_solid_ops(
        &FrameOpts { outline: "rect".into(), profile: "flat".into(), edge: "square".into(), tabs: 2.0, ..b.clone() },
        Some(&mut mb),
    )
    .unwrap();
    assert!(closed(&tabs.tris, 1e5) == 0 && tabs.stats.volume < flat.stats.volume - 0.05, "tabs 2 per side: closed, material taken away");
    assert_eq!(tabs.spots.tabs.len(), 8, "tabs 2 per side: 8 recesses");
    let hang = frame_solid_ops(
        &FrameOpts { outline: "rect".into(), profile: "flat".into(), edge: "square".into(), hang: true, ..b.clone() },
        Some(&mut mb),
    )
    .unwrap();
    let h = hang.spots.hang.as_ref().unwrap();
    assert!(closed(&hang.tris, 1e5) == 0 && hang.stats.volume < flat.stats.volume - 0.01, "hanging slot: closed, material taken away");
    assert!(h.y > 75.0, "a keyhole at the top middle of the back (y {})", h.y);
    assert!(
        hang.tris.iter().flatten().any(|p| p[0].abs() < 0.01 && p[1] > 75.0 && p[2] > 2.9 && p[2] < 3.1),
        "the keyhole is 3 mm deep from the back"
    );
    assert!(frame_solid(&FrameOpts { tabs: 2.0, ..b.clone() }).is_err(), "tabs without the solid library refused");
    assert!(frame_solid(&FrameOpts { hang: true, ..b.clone() }).is_err(), "the hang slot without the solid library refused");
    assert!(close(24.0, 24.0, 1e-9));
}
