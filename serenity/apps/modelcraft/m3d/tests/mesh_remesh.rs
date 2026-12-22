//! Oracle from node with app/mesh/remesh.js, app/mesh.js and app/mesh/primitives.js at modelcraft-v0.14.0: sdfGrid,
//! surfaceNear and projectVerts.
use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_remesh::{project_verts, sdf_grid, surface_near};
use cc_m3d::mesh_ws::Mesh;

fn cube() -> Mesh {
    make_primitive("cube", &PrimOpts { size: Some(1.0), ..Default::default() }).unwrap()
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-4 * (1.0 + b.abs())
}

fn check_grid(voxel: f64, want: ([f64; 3], f64, usize, usize, usize, f64, f64, f64, usize, &[(usize, f64)])) {
    let g = sdf_grid(&cube(), voxel).unwrap().unwrap();
    let (min, gg, nx, ny, nz, sum, mn, mx, neg, picks) = want;
    assert_eq!(g.min, min, "JS grid min (voxel {voxel})");
    assert_eq!(g.g, gg, "JS grid g");
    assert_eq!((g.nx, g.ny, g.nz), (nx, ny, nz), "JS grid dims");
    assert_eq!(g.d.len(), nx * ny * nz, "JS grid len");
    let (mut s, mut lo, mut hi, mut nneg) = (0.0_f64, f64::INFINITY, f64::NEG_INFINITY, 0usize);
    for &x in &g.d {
        s += x;
        if x < lo {
            lo = x;
        }
        if x > hi {
            hi = x;
        }
        if x < 0.0 {
            nneg += 1;
        }
    }
    assert!(near(s, sum), "JS grid sum (voxel {voxel}): {s} vs {sum}");
    assert!(near(lo, mn), "JS grid min value: {lo} vs {mn}");
    assert!(near(hi, mx), "JS grid max value: {hi} vs {mx}");
    assert_eq!(nneg, neg, "JS grid negatives");
    for (i, w) in picks {
        assert!(near(g.d[*i], *w), "JS grid d[{i}] = {} vs {w}", g.d[*i]);
    }
}

#[test]
fn remesh_oracle() {
    let picks05: [(usize, f64); 21] = [
        (0, 1.0),
        (1, 1.0),
        (6, 1.0),
        (7, 1.0),
        (8, 1.0),
        (12, 1.0),
        (13, 1.0),
        (14, 1.0),
        (26, 1.0),
        (27, 1.0),
        (28, 1.0),
        (244, 0.901388),
        (488, 0.901388),
        (732, 0.0),
        (976, 0.901388),
        (1220, 0.901388),
        (1464, 0.0),
        (1708, 0.901388),
        (1952, 0.901388),
        (2197, 1.0),
        (1, 1.0),
    ];
    let picks05 = &picks05[..19];
    check_grid(0.5, ([-1.5, -1.5, -1.0], 0.25, 13, 13, 13, 1665.645401, -0.5, 1.0, 27, picks05));
    let picks1: [(usize, f64); 19] = [
        (0, 2.0),
        (1, 2.0),
        (6, 2.0),
        (7, 2.0),
        (8, 2.0),
        (12, 2.0),
        (13, 2.0),
        (14, 2.0),
        (26, 2.0),
        (27, 2.0),
        (28, 2.0),
        (147, 1.802776),
        (295, 1.802776),
        (443, 0.866025),
        (591, 1.802776),
        (739, 1.802776),
        (887, 0.866025),
        (1035, 1.802776),
        (1183, 1.802776),
    ];
    check_grid(1.0, ([-2.5, -2.5, -2.0], 0.5, 11, 11, 11, 2213.785587, -0.5, 2.0, 1, &picks1));

    // an open flat grid: no negatives; the distance ramp through the middle
    let flat = make_primitive("grid", &PrimOpts { size: Some(1.0), x: Some(2.0), y: Some(2.0), ..Default::default() }).unwrap();
    let g = sdf_grid(&flat, 0.5).unwrap().unwrap();
    assert_eq!(g.min, [-1.5, -1.5, -1.0], "JS flat min");
    assert_eq!((g.g, g.nx, g.ny, g.nz), (0.25, 13, 13, 9), "JS flat grid dims");
    let mut s = 0.0_f64;
    let mut neg = 0usize;
    for &x in &g.d {
        s += x;
        if x < 0.0 {
            neg += 1;
        }
    }
    assert!(near(s, 1255.643663), "JS flat sum {s}");
    assert_eq!(neg, 0, "JS flat no negatives");
    for i in 0..10 {
        assert!(near(g.d[i], 1.0), "JS flat first #{i} = {}", g.d[i]);
    }
    let mid = g.d.len() / 2;
    for (k, w) in [0.0, 0.0, 0.0, 0.25, 0.5, 0.75].iter().enumerate() {
        assert!(near(g.d[mid + k], *w), "JS flat mid #{k} = {} vs {w}", g.d[mid + k]);
    }
    // too fine a grid is refused; a mesh with no faces gives None
    assert_eq!(sdf_grid(&cube(), 0.003).err(), Some("grid"), "JS grid limit");
    let noface = Mesh::from_lists(&[[0.0, 0.0, 0.0]], &[]).unwrap();
    assert!(sdf_grid(&noface, 0.5).unwrap().is_none(), "JS no-face mesh gives null");

    // retopology: project cube verts onto a plane at z = 2, near queries
    let mut m = cube();
    let tpos = vec![-2.0, -2.0, 2.0, 2.0, -2.0, 2.0, 2.0, 2.0, 2.0, -2.0, 2.0, 2.0];
    let ttri = vec![0, 1, 2, 0, 2, 3];
    let near_t = surface_near(&tpos, &ttri);
    let n = project_verts(&mut m, &[0, 1, 2, 3, 4, 5, 6, 7], &near_t);
    assert_eq!(n, 8, "JS proj n");
    let want = [[-0.5, -0.5, 2.0], [0.5, -0.5, 2.0], [0.5, 0.5, 2.0], [-0.5, 0.5, 2.0]];
    for v in 0..8 {
        let p = m.pos(v as i32);
        assert!(near(p[0], want[v % 4][0]) && near(p[1], want[v % 4][1]) && near(p[2], 2.0), "JS proj v{v} {p:?}");
    }
    assert_eq!(project_verts(&mut m, &[0, 99], &near_t), 1, "JS projBad skips an unknown vertex");
    let near2 = surface_near(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], &[0, 1, 2]);
    let h = near2.nearest([0.2, 0.2, 0.3]).unwrap();
    assert!(near(h.q[0], 0.2) && near(h.q[1], 0.2) && near(h.q[2], 0.0) && near(h.d, 0.3) && h.t == 0, "JS near");
    let h2 = near2.nearest([5.0, 5.0, 5.0]).unwrap();
    assert!(near(h2.q[0], 0.5) && near(h2.q[1], 0.5) && near(h2.q[2], 0.0) && near(h2.d, 8.093207), "JS nearMiss");
}
