//! The CSG half of grid-bin-solid.mjs (0.13 MW.102): binSolid and baseplateSolids through cc_m3d::gridbin's BoolOps,
//! with the app's manifold wrapper (io-m3d gridbin_bool).

use cc_io_m3d::gridbin_bool::ManifoldBool;
use cc_m3d::gridbin::*;
use serde_json::{Value, json};
use std::collections::HashMap;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}
fn key(p: [f64; 3]) -> String {
    format!("{:.6},{:.6},{:.6}", p[0], p[1], p[2])
}
fn check(tris: &[[[f64; 3]; 3]]) -> (usize, f64) {
    let mut e: HashMap<(String, String), i32> = HashMap::new();
    for [a, b, c] in tris {
        for (p, q) in [(a, b), (b, c), (c, a)] {
            *e.entry((key(*p), key(*q))).or_insert(0) += 1;
        }
    }
    let bad = e.iter().filter(|((a, b), n)| **n != 1 || e.get(&(b.clone(), a.clone())).copied() != Some(1)).count();
    (bad, volume(tris))
}
fn bin(o: Value) -> Result<BinSolid, cc_m3d::Error> {
    bin_solid(&o, Some(&mut ManifoldBool))
}
fn plate(o: Value) -> Result<Vec<PlatePiece>, cc_m3d::Error> {
    baseplate_solids(&o, Some(&mut ManifoldBool))
}
fn is_cut(e: &cc_m3d::Error) -> bool {
    e.to_string().starts_with("cut:")
}

#[test]
fn grid_bin_solids_csg() {
    let g = GRID;
    let cases: [(&str, Value); 5] = [
        ("1x1x3 lip", json!({"u": 1, "v": 1, "n": 3})),
        ("2x1x3 two compartments, magnets", json!({"u": 2, "v": 1, "n": 3, "nx": 2, "holes": "magnet"})),
        ("2x1x3 scoop and shelf", json!({"u": 2, "v": 1, "n": 3, "nx": 2, "scoop": true, "shelf": true})),
        ("3x2x4 both, scoop, shelf", json!({"u": 3, "v": 2, "n": 4, "nx": 2, "ny": 2, "holes": "both", "scoop": true, "shelf": true})),
        ("open 2x2, 30 high", json!({"kind": "open", "u": 2, "v": 2, "height": 30})),
    ];
    let mut res: HashMap<&str, BinSolid> = HashMap::new();
    for (name, o) in &cases {
        let r = bin(o.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (bad, vol) = check(&r.tris);
        assert!(bad == 0 && vol > 0.0 && close(vol / 1000.0, r.stats.volume, 1e-6), "bin {name}: one closed skin, outward");
        assert!(
            r.tris.len() <= MAX_TRIS && r.stats.triangles == r.tris.len() && close(r.stats.lo[2], 0.0, 1e-4),
            "bin {name}: triangles and bottom"
        );
        res.insert(name, r);
    }
    let st = &res["1x1x3 lip"].stats;
    assert!(close(st.width, 41.5, 0.05) && close(st.depth, 41.5, 0.05) && close(st.height, 25.4, 0.05), "1x1x3 size");
    assert!(st.volume > 0.0 && st.volume < 41.5 * 41.5 * 25.4 / 1000.0 * 0.5, "a hollow bin is under half its block");
    let st = &res["2x1x3 two compartments, magnets"].stats;
    assert!(close(st.width, 83.5, 0.05) && close(st.depth, 41.5, 0.05));
    let hv: Vec<[f64; 3]> =
        res["2x1x3 two compartments, magnets"].tris.iter().flatten().copied().filter(|p| close(p[2], 2.4, 1e-3)).collect();
    let near = |cx: f64, cy: f64| hv.iter().filter(|p| close((p[0] - cx).hypot(p[1] - cy), 3.25, 0.02)).count();
    assert!(
        [-1.0, 1.0].iter().all(|ux| [-1.0, 1.0].iter().all(|sx| [-1.0, 1.0].iter().all(|sy| near(ux * 21.0 + sx * 13.0, sy * 13.0) >= 20))),
        "two feet, eight magnet holes at 13 from each unit centre, top at 2.4"
    );
    assert!(res["2x1x3 two compartments, magnets"].stats.holes == 8 && res["3x2x4 both, scoop, shelf"].stats.holes == 24);
    let bot: Vec<[f64; 3]> = res["1x1x3 lip"].tris.iter().flatten().copied().filter(|p| close(p[2], 0.0, 1e-4)).collect();
    let span = bot.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) - bot.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
    assert!(close(span, 35.6, 0.01), "the bottom is 35.6 across");
    assert!(
        res["2x1x3 scoop and shelf"].stats.volume > bin(json!({"u": 2, "v": 1, "n": 3, "nx": 2})).unwrap().stats.volume + 1.0,
        "scoop and shelf add material"
    );
    assert!(close(res["open 2x2, 30 high"].stats.height, 30.0, 0.01) && close(res["open 2x2, 30 high"].stats.width, 83.5, 0.05));
    assert!(close(bin(json!({"u": 1, "v": 1, "n": 2, "lip": false})).unwrap().stats.height, 14.0, 0.01), "no lip: a flat rim at 14");
    assert!(
        close(bin(json!({"u": 1, "v": 1, "n": 3, "fit": {"clearance": 0.4}})).unwrap().stats.width, 41.2, 0.05),
        "clearance 0.4: 41.2 wide"
    );

    // refusals (codes are the message prefix)
    assert!(bin(json!({"u": 1, "v": 1, "n": 3, "wall": 0.3})).is_err());
    assert!(bin(json!({"u": 1, "v": 1, "n": 3, "nx": 12})).is_err());
    assert!(bin(json!({"u": 1, "v": 1, "n": 1, "scoop": true})).is_err());
    assert!(bin(json!({"u": 1, "v": 1, "n": 3, "floor": 6, "holes": "screw"})).is_err());
    assert!(bin(json!({"u": 9, "v": 1, "n": 3})).is_err());
    assert!(is_cut(&bin_solid(&json!({"u": 1, "v": 1, "n": 3}), None).unwrap_err()), "no solid library: cut");
    let big = bin(json!({"u": MAX_BIN_UNITS, "v": MAX_BIN_UNITS, "n": 6, "nx": 4, "ny": 4, "holes": "both", "scoop": true, "shelf": true}))
        .unwrap();
    assert!(big.tris.len() <= MAX_TRIS && check(&big.tris).0 == 0, "the largest bin offered is closed and within the limit");

    // baseplates
    let p = plate(json!({"u": 3, "v": 2})).unwrap();
    assert!(
        p.len() == 1
            && close(p[0].stats.width, 126.0, 0.01)
            && close(p[0].stats.depth, 84.0, 0.01)
            && close(p[0].stats.height, 4.65, 0.001)
    );
    assert!(check(&p[0].tris).0 == 0 && check(&p[0].tris).1 > 0.0, "plain plate: closed");
    let pm = plate(json!({"u": 2, "v": 2, "floor": 3.4, "holes": "magnet"})).unwrap();
    assert!(
        check(&pm[0].tris).0 == 0 && close(pm[0].stats.height, 8.05, 0.001),
        "plate with floor 3.4 and magnet holes: closed, 8.05 high"
    );
    let pb = plate(json!({"u": 2, "v": 2, "floor": 3.4, "holes": "both"})).unwrap();
    assert!(check(&pb[0].tris).0 == 0, "plate with magnet and screw holes: closed");
    let pg = plate(json!({"u": 2, "v": 2, "margin": 3})).unwrap();
    assert!(close(pg[0].stats.width, 90.0, 0.01) && check(&pg[0].tris).0 == 0, "plate with a 3 mm margin: 90 wide");
    assert!(close(g.seat, 0.1, 1e-9) && close(foot_height() - g.seat, socket_height(), 1e-9));

    let bed = json!({"w": 150, "d": 150});
    let sp = plate(json!({"u": 5, "v": 4, "floor": 3.4, "holes": "magnet", "bed": bed, "tabs": true})).unwrap();
    assert!(sp.len() == 4 && sp.iter().all(|q| q.stats.pieces == 4), "5x4 on a 150 bed: 4 pieces");
    assert!(sp.iter().all(|q| q.stats.width <= 150.0 && q.stats.depth <= 150.0 && check(&q.tris).0 == 0), "each piece fits and is closed");
    let whole = plate(json!({"u": 5, "v": 4, "floor": 3.4, "holes": "magnet"})).unwrap();
    assert!(whole.len() == 1 && close(whole[0].stats.width, 210.0, 0.01));
    let sum: f64 = sp.iter().map(|q| q.stats.volume).sum();
    assert!((sum - whole[0].stats.volume).abs() / whole[0].stats.volume < 0.01, "pieces add up to the unsplit volume within 1 %");
    let nt = plate(json!({"u": 5, "v": 4, "floor": 3.4, "holes": "magnet", "bed": bed})).unwrap();
    let sum2: f64 = nt.iter().map(|q| q.stats.volume).sum();
    assert!((sum2 - whole[0].stats.volume).abs() / whole[0].stats.volume < 0.01);
    let a0 = sp.iter().find(|q| q.index[0] == 0 && q.index[1] == 0).unwrap();
    let b0 = sp.iter().find(|q| q.index[0] == 1 && q.index[1] == 0).unwrap();
    assert!(close(a0.stats.hi[0] - a0.cells[0] as f64 * 42.0, g.tab_depth, 0.02), "the first piece carries a tab past its cut");
    assert!(close(b0.stats.lo[0], a0.cells[0] as f64 * 42.0, 1e-3), "the neighbour starts at the cut line");
    assert!(
        plate(json!({"u": 5, "v": 4, "floor": 3.4, "holes": "magnet", "bed": {"w": 220, "d": 220}, "tabs": true})).unwrap().len() == 1,
        "5x4 fits a 220 bed whole"
    );
    assert!(
        split_cells(5, 0.0, 0.0, Some(220.0), false).unwrap().len() == 1
            && split_cells(6, 0.0, 0.0, Some(220.0), false).unwrap().len() == 2
            && split_cells(10, 0.0, 0.0, Some(220.0), false).unwrap().len() == 2
    );
    assert!(plate(json!({"u": 2, "v": 2, "bed": {"w": 40, "d": 40}})).is_err());
    assert!(plate(json!({"u": 2, "v": 2, "holes": "magnet"})).is_err());
    assert!(plate(json!({"u": 2, "v": 2, "floor": 2.5, "holes": "magnet"})).is_err());
    assert!(plate(json!({"u": 2, "v": 2, "margin": -1})).is_err());
    assert!(is_cut(&baseplate_solids(&json!({"u": 2, "v": 2}), None).unwrap_err()));
    assert!(plate(json!({"u": 13, "v": 2})).is_err());
    let bigp = plate(json!({"u": 10, "v": 10, "floor": 3.4, "holes": "magnet", "bed": {"w": 220, "d": 220}, "tabs": true})).unwrap();
    assert!(bigp.iter().all(|q| q.tris.len() <= MAX_TRIS), "a 10x10 plate split to 220: each piece within the limit");
}
