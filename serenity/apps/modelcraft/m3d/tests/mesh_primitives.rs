//! Oracle from node with app/mesh/primitives.js at modelcraft-v0.14.0: counts, area, volume, tris, bounds, first uv
//! and sharp-edge count for each primitive.

use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_ws::FL_SHARP;

fn check(
    name: &str,
    o: PrimOpts,
    verts: usize,
    faces: usize,
    edges: usize,
    area: f64,
    volume: Option<f64>,
    tris: usize,
    bmin: [f64; 3],
    bmax: [f64; 3],
    uv: [f64; 2],
    sharp: usize,
) {
    let m = make_primitive(name, &o).unwrap();
    let inf = m.info();
    let b = m.bounds().unwrap();
    let mut nsharp = 0;
    for h in 0..m.nh {
        if m.half_edge_flag(h as i32) & FL_SHARP != 0 {
            nsharp += 1;
        }
    }
    assert_eq!((inf.verts, inf.faces, inf.edges, inf.tris), (verts, faces, edges, tris), "{name} counts (JS oracle)");
    assert!((inf.area - area).abs() < 1e-3, "{name} area JS {area}, got {}", inf.area);
    assert_eq!(inf.volume.is_some(), volume.is_some(), "{name} volume presence");
    if let Some(v) = volume {
        assert!((inf.volume.unwrap_or(0.0) - v).abs() < 1e-3, "{name} volume JS {v}, got {:?}", inf.volume);
    }
    for k in 0..3 {
        assert!(
            (b.min[k] - bmin[k]).abs() < 1e-3 && (b.max[k] - bmax[k]).abs() < 1e-3,
            "{name} bounds JS {bmin:?}..{bmax:?}, got {:?}..{:?}",
            b.min,
            b.max
        );
    }
    let got = m.uv(0).unwrap_or([0.0, 0.0]);
    assert!((got[0] - uv[0]).abs() < 1e-3 && (got[1] - uv[1]).abs() < 1e-3, "{name} first uv JS {uv:?}, got {got:?}");
    assert_eq!(nsharp, sharp, "{name} sharp count JS {sharp}");
}

#[test]
fn primitives_oracle() {
    check("plane", PrimOpts::default(), 4, 1, 4, 4.0, None, 2, [-1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [0.0, 0.0], 0);
    check(
        "grid",
        PrimOpts { size: Some(2.0), x: Some(2.0), y: Some(1.0), ..Default::default() },
        6,
        2,
        7,
        4.0,
        None,
        4,
        [-1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 0.0],
        0,
    );
    check(
        "cube",
        PrimOpts { size: Some(2.0), ..Default::default() },
        8,
        6,
        12,
        24.0,
        Some(8.0),
        12,
        [-1.0, -1.0, 0.0],
        [1.0, 1.0, 2.0],
        [0.0, 0.0],
        24,
    );
    check("circle", PrimOpts::default(), 32, 1, 32, 3.1214, None, 30, [-1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.5], 0);
    check(
        "circle",
        PrimOpts { segs: Some(5.0), fill_fan: true, ..Default::default() },
        6,
        5,
        10,
        2.3776,
        None,
        5,
        [-0.809, -0.9511, 0.0],
        [1.0, 0.9511, 0.0],
        [0.5, 0.5],
        0,
    );
    check(
        "cylinder",
        PrimOpts { segs: Some(6.0), ..Default::default() },
        12,
        8,
        18,
        17.1962,
        Some(5.1962),
        20,
        [-1.0, -0.866, 0.0],
        [1.0, 0.866, 2.0],
        [0.75, 0.067],
        24,
    );
    check(
        "cone",
        PrimOpts { segs: Some(4.0), ..Default::default() },
        5,
        5,
        8,
        8.0,
        Some(1.3333),
        6,
        [-1.0, -1.0, 0.0],
        [1.0, 1.0, 2.0],
        [0.5, 0.0],
        8,
    );
    check(
        "uvsphere",
        PrimOpts { segs: Some(8.0), rings: Some(4.0), ..Default::default() },
        26,
        32,
        56,
        11.0134,
        Some(3.219),
        48,
        [-1.0, -1.0, 0.0],
        [1.0, 1.0, 2.0],
        [0.0625, 0.0],
        0,
    );
    check(
        "icosphere",
        PrimOpts { subdiv: Some(1.0), ..Default::default() },
        42,
        80,
        120,
        11.6659,
        Some(3.6587),
        80,
        [-1.0, -1.0, 0.0],
        [1.0, 1.0, 2.0],
        [0.8381, 0.5],
        0,
    );
    check(
        "torus",
        PrimOpts { segs: Some(6.0), ring: Some(4.0), ..Default::default() },
        24,
        24,
        48,
        7.9373,
        Some(0.6495),
        48,
        [-1.25, -1.0825, 0.0],
        [1.25, 1.0825, 0.5],
        [0.0, 0.0],
        0,
    );
    assert_eq!(make_primitive("nope", &PrimOpts::default()).err(), Some("makePrimitive: unknown"));
}
