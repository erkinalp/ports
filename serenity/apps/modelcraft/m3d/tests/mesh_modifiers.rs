//! Oracle from node with app/mesh/modifiers.js at modelcraft-v0.14.0: noise3, latticeDisplace, curveFrames.

use std::collections::HashMap;

use cc_m3d::mesh_modifiers::{Lattice, curve_frames, lattice_displace, noise3};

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
