//! Oracle from node with app/mesh/modifiers.js at modelcraft-v0.14.0: noise3, latticeDisplace, curveFrames.

use std::collections::HashMap;

use cc_m3d::mesh_modifiers::{DecimateOpts, Lattice, NearestOnTris, curve_frames, decimate_tris, lattice_displace, noise3};

#[test]
fn modifiers_geometry_oracle() {
    assert!((noise3(0.3, 0.4, 0.5, 7) + 0.233469494569).abs() < 1e-9, "JS noise -0.233469494569, got {}", noise3(0.3, 0.4, 0.5, 7));
    assert!((noise3(1.7, 2.2, 3.9, 1) + 0.353120029644).abs() < 1e-9, "JS noise -0.353120029644, got {}", noise3(1.7, 2.2, 3.9, 1));
    // lattice cage res [2,2,2], 0..2, disp = (i*0.1, j*0.2, k*0.3): p (0.5,1,1.5) -> JS (0.025, 0.1, 0.225)
    let mut disp = HashMap::new();
    for i in 0..2 {
        for j in 0..2 {
            for k in 0..2 {
                disp.insert((i, j, k), [i as f64 * 0.1, j as f64 * 0.2, k as f64 * 0.3]);
            }
        }
    }
    let cage = Lattice { res: [2, 2, 2], min: [0.0; 3], max: [2.0; 3], disp: &disp };
    let q = lattice_displace([0.5, 1.0, 1.5], &cage);
    assert!(
        (q[0] - 0.025).abs() < 1e-9 && (q[1] - 0.1).abs() < 1e-9 && (q[2] - 0.225).abs() < 1e-9,
        "JS lattice (0.025,0.1,0.225), got {q:?}"
    );
    // curve frames: (0,0,0)-(1,0,0)-(1,1,0), length 2
    let cf = curve_frames(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]);
    assert!((cf.length - 2.0).abs() < 1e-12);
    let a = cf.at(0.5);
    assert_eq!(a.p, [0.5, 0.0, 0.0]);
    assert_eq!(a.t, [1.0, 0.0, 0.0]);
    assert_eq!(a.n, [0.0, 0.0, 1.0]);
    assert_eq!(a.b, [0.0, -1.0, 0.0]);
    let b = cf.at(1.5);
    assert_eq!(b.p, [1.0, 0.5, 0.0]);
    assert_eq!(b.t, [0.0, 1.0, 0.0]);
    assert_eq!(b.n, [0.0, 0.0, 1.0]);
    assert_eq!(b.b, [1.0, 0.0, 0.0]);
}

#[test]
fn nearest_on_tris_oracle() {
    // node oracle (app/mesh/modifiers.js at the tag): two triangles (xy plane and xz plane)
    let pos = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let tri = [0i32, 1, 2, 0, 1, 3];
    let nr = NearestOnTris::new(&pos, &tri);
    let r = nr.nearest([0.2, 0.2, 0.1]).unwrap();
    assert!((r.q[0] - 0.2).abs() < 1e-9 && (r.q[1] - 0.2).abs() < 1e-9 && r.q[2].abs() < 1e-9, "JS q [0.2,0.2,0], got {:?}", r.q);
    assert!((r.d - 0.1).abs() < 1e-9 && r.t == 0, "JS d 0.1 t 0");
    let r2 = nr.nearest([2.0, 2.0, 2.0]).unwrap();
    assert!((r2.q[0] - 0.5).abs() < 1e-6 && (r2.q[1] - 0.5).abs() < 1e-6 && r2.q[2].abs() < 1e-6, "JS q [0.5,0.5,0]");
    assert!((r2.d - 2.915476).abs() < 1e-5 && r2.t == 0, "JS d 2.915476 t 0");
    let r3 = nr.nearest([0.0, 0.0, 0.5]).unwrap();
    assert!(r3.d < 1e-9 && r3.t == 1, "JS on the second triangle d 0 t 1, got d {} t {}", r3.d, r3.t);
}

#[test]
fn decimate_tris_oracle() {
    let pos = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let tri = [0i32, 1, 2, 0, 1, 3, 0, 2, 3, 1, 2, 3, 1, 2, 4];
    let r = decimate_tris(&pos, &tri, 3, &DecimateOpts::default());
    assert_eq!(r.keep, vec![0, 3, 4], "JS target 3 keep [0,3,4]");
    assert_eq!(r.vsrc, vec![0, 1, 2, 4], "JS target 3 vsrc [0,1,2,4]");
    assert_eq!(r.tri, vec![0, 1, 2, 1, 2, 0, 1, 2, 3], "JS target 3 tri");
    let want = [0.0, 0.0, 0.5, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0];
    for k in 0..want.len() {
        assert!((r.pos[k] - want[k]).abs() < 1e-6, "JS target 3 pos at {k}: {} vs {}", r.pos[k], want[k]);
    }
    let r2 = decimate_tris(&pos, &tri, 2, &DecimateOpts::default());
    assert_eq!(r2.keep, vec![4], "JS target 2 keep [4]");
    assert_eq!(r2.vsrc, vec![1, 2, 4], "JS target 2 vsrc [1,2,4]");
    assert_eq!(r2.tri, vec![0, 1, 2], "JS target 2 tri [0,1,2]");
    let want2 = [0.5, 0.0, 0.25, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0];
    for k in 0..want2.len() {
        assert!((r2.pos[k] - want2[k]).abs() < 1e-6, "JS target 2 pos at {k}: {} vs {}", r2.pos[k], want2[k]);
    }
    // locked first vertex (lock[0]=1): target 2 keeps triangles 0 and 3, vsrc [0,1,2], triangle (0,1,2),(1,2,0)
    let lock = vec![1u8, 0, 0, 0, 0];
    let rl = decimate_tris(&pos, &tri, 2, &DecimateOpts { lock: Some(lock), manifold: false });
    assert_eq!(rl.keep, vec![0, 3], "JS locked target 2 keep [0,3]");
    assert_eq!(rl.vsrc, vec![0, 1, 2], "JS locked target 2 vsrc [0,1,2]");
    assert_eq!(rl.tri, vec![0, 1, 2, 1, 2, 0], "JS locked target 2 tri");
    let wantl = [0.0, 0.0, 0.0, 1.0, 0.5, 0.5, 0.0, 1.0, 0.0];
    for k in 0..wantl.len() {
        assert!((rl.pos[k] - wantl[k]).abs() < 1e-6, "JS locked pos at {k}: {} vs {}", rl.pos[k], wantl[k]);
    }
}
