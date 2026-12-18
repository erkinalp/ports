//! mesh-reduce.mjs (0.14 MW.149) oracle: the cube of the JS test reduced by share and by target triangles.

use cc_m3d::mesh_reduce::{ReduceInput, reduce};

fn cube() -> (Vec<f64>, Vec<u32>) {
    let pts = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
        [0.0, 1.0, 1.0],
    ];
    let faces = [
        [0u32, 3, 2],
        [0, 2, 1],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [1, 2, 6],
        [1, 6, 5],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let mut p = Vec::new();
    for q in pts {
        p.extend_from_slice(&q);
    }
    let mut i = Vec::new();
    for f in faces {
        i.extend_from_slice(&f);
    }
    (p, i)
}

#[test]
fn reduce_cube_oracle() {
    let (p, i) = cube();
    let input = ReduceInput { positions: &p, indices: &i, paints: None, uvs: None };
    // node oracle (app/mesh-reduce.js at modelcraft-v0.14.0)
    let r = reduce(&input, None, Some(8.0), true).unwrap();
    assert_eq!((r.before, r.after), (12, 8), "JS: before 12, after 8");
    assert!((r.deviation - 0.40090381368774364).abs() < 1e-9, "JS dev 0.40090381368774364, got {}", r.deviation);
    assert_eq!((r.positions.len(), r.indices.len()), (18, 24), "JS: pos 18, idx 24");
    let r4 = reduce(&input, None, Some(4.0), true).unwrap();
    assert_eq!((r4.before, r4.after), (12, 4));
    assert!((r4.deviation - 0.655369644267239).abs() < 1e-9, "JS dev 0.655369644267239, got {}", r4.deviation);
    assert_eq!((r4.positions.len(), r4.indices.len()), (12, 12), "JS: pos 12, idx 12");
    // target below 4 clamps to 4 (JS: triangles 3 also gives after 4)
    let r3 = reduce(&input, None, Some(3.0), true).unwrap();
    assert_eq!((r3.after, r3.positions.len(), r3.indices.len()), (4, 12, 12));
    assert!((r3.deviation - 0.655369644267239).abs() < 1e-9);
    // a curve through share: 0.5 of 12 rounds to 6; bad shares refused; target >= before too-small
    assert_eq!(reduce(&input, Some(0.5), None, true).unwrap().after, 6);
    assert_eq!(reduce(&input, Some(0.0), None, true).err(), Some("bad"));
    assert_eq!(reduce(&input, None, Some(12.0), true).err(), Some("too-small"));
    assert_eq!(reduce(&input, None, Some(12.0), true).err(), Some("too-small"));
    // bad input
    let bad = ReduceInput { positions: &p[..7], indices: &i, paints: None, uvs: None };
    assert_eq!(reduce(&bad, None, Some(8.0), true).err(), Some("bad"));
}
