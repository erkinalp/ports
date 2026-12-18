//! Ported from the split part of `picture-frame-solid.mjs` (0.14 MW.463): four pieces with pegs and sockets through the
//! manifold wrapper.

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
fn picture_frame_split_pieces_and_keys() {
    for outline in OUTLINES {
        let o = FrameOpts { outline: outline.to_string(), profile: "flat".into(), edge: "square".into(), ..base() };
        let fr = frame_solid(&o).unwrap();
        let mut ops = ManifoldBool;
        let pcs = split_frame(&fr, &mut ops, None).unwrap();
        let sum: f64 = pcs.iter().map(|p| p.stats.volume).sum();
        assert_eq!(pcs.len(), 4, "{outline} split: four pieces");
        assert!(pcs.iter().all(|p| closed(&p.tris, 1e3) == 0 && p.stats.volume > 1.0), "{outline} split: four closed pieces with keys");
        assert!(
            close(sum / fr.stats.volume, 1.0, 0.03) || (sum - fr.stats.volume).abs() / fr.stats.volume < 0.03,
            "{outline} split: pieces add up to the frame within 3 %"
        );
        assert!(pcs.iter().all(|p| (p.dx * p.dx + p.dy * p.dy).sqrt() > 14.0), "{outline} split: each piece laid apart");
        assert!(pcs.iter().all(|p| p.stats.triangles > 0));
    }
}
