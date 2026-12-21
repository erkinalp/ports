//! Oracle from node with app/mesh/sculpt.js, app/mesh/paint.js, app/mesh.js, app/mesh/primitives.js and app/io/ply.js
//! at modelcraft-v0.14.0: mirrorCenters, falloff, Target, Sculptor (hit, near, normals, every brush, grab, attract,
//! masks, detail, splitEdge, reduce), and the Painter (colors, fill, dab paint/blend/erase/smooth, edges, mirror, cover,
//! pick, standIn, claim, colorView).
use cc_m3d::mesh_paint::{
    ColorShow, EDGES, MODES, PaintDab, Painter, WHITE, color_to_hex, color_view, corner_color, hex_to_color, linear_to_srgb,
    paint_from_linear, srgb_to_linear, stand_in,
};
use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_sculpt::{BRUSHES, Dab, Sculptor, Target, falloff, mirror_centers, split_edge};
use cc_m3d::mesh_ws::Mesh;

fn cube() -> Mesh {
    make_primitive("cube", &PrimOpts { size: Some(1.0), ..Default::default() }).unwrap()
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-5 * (1.0 + b.abs())
}
fn positions(m: &Mesh) -> Vec<[f64; 3]> {
    (0..m.nv as i32).filter(|&v| !m.vert_dead(v)).map(|v| m.pos(v)).collect()
}
fn shape(m: &Mesh) -> (usize, usize, usize, usize) {
    let i = m.info();
    (i.verts, i.faces, i.edges, i.tris)
}
fn av(m: &Mesh) -> (f64, Option<f64>) {
    let i = m.info();
    (i.area, i.volume)
}
fn pos_near(got: [f64; 3], want: [f64; 3], what: &str) {
    assert!(near(got[0], want[0]) && near(got[1], want[1]) && near(got[2], want[2]), "{what}: got {got:?}, want {want:?}");
}

#[test]
fn sculpt_oracle() {
    assert_eq!(
        BRUSHES.to_vec(),
        vec![
            "draw", "clay", "smooth", "grab", "inflate", "crease", "pinch", "flatten", "mask", "drag", "spike", "attract", "shrink",
            "bubble", "color"
        ]
    );
    // mirrorCenters
    let m = mirror_centers([0.5, 0.0, 0.0], "xz", 1.0);
    assert_eq!(m.len(), 2, "JS mirrorCenters a count");
    assert_eq!((m[0].p, m[0].flip), ([0.5, 0.0, 0.0], [1.0, 1.0, 1.0]));
    assert_eq!((m[1].p, m[1].flip), ([-0.5, 0.0, 0.0], [-1.0, 1.0, 1.0]));
    let m = mirror_centers([0.5, 0.3, 0.4], "xyz", 1.0);
    assert_eq!(m.len(), 8, "JS mirrorCenters b count");
    assert_eq!(m[2].p, [0.5, -0.3, 0.4]);
    assert_eq!(m[2].flip, [1.0, -1.0, 1.0]);
    assert_eq!(m[7].p, [-0.5, -0.3, -0.4]);
    assert_eq!(m[7].flip, [-1.0, -1.0, -1.0]);
    let m = mirror_centers([0.01, 0.3, 0.4], "x", 1.0);
    assert_eq!(m.len(), 1, "JS mirrorCenters c: near the plane mirrors nothing");
    assert_eq!(mirror_centers([0.0, 0.0, 0.0], "x", 1.0).len(), 1, "JS mirrorCenters d");
    let m = mirror_centers([0.5, 0.3, 0.4], "XZ", 1.0);
    assert_eq!(m.len(), 4, "JS mirrorCenters e lowercases sym");
    // falloff
    let want = [1.0, 1.0, 0.84375, 0.5, 0.15625, 2.998e-06, 0.0, 0.0];
    for (x, w) in [-0.5, 0.0, 0.25, 0.5, 0.75, 0.999, 1.0, 2.0].into_iter().zip(want) {
        assert!(near(falloff(x), w), "JS falloff({x}) = {}", falloff(x));
    }
    // Target
    let target = Target::new(vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], vec![0, 1, 2]);
    for (p, want) in [
        ([0.25, 0.25, 1.0], [0.25, 0.25, 0.0]),
        ([2.0, 0.5, 0.0], [1.0, 0.0, 0.0]),
        ([0.2, 0.2, 0.1], [0.2, 0.2, 0.0]),
        ([0.5, 0.5, 0.0], [0.5, 0.5, 0.0]),
    ] {
        let q = target.nearest(p, 1.0).unwrap();
        pos_near(q, want, "JS Target.nearest");
    }
    // Sculptor on a cube: hit, near, normals
    let c = cube();
    let mut sc = Sculptor::new(&c);
    let h1 = sc.hit(&c, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0]).unwrap();
    assert_eq!(h1.f, 1, "JS hit1 face");
    assert!(near(h1.t, 4.0) && near(h1.p[2], 1.0) && near(h1.n[2], 1.0), "JS hit1 {h1:?}");
    let h2 = sc.hit(&c, [5.0, 0.0, 0.5], [-1.0, 0.0, 0.0]).unwrap();
    assert_eq!(h2.f, 3, "JS hit2 face");
    assert!(near(h2.t, 4.5) && near(h2.p[0], 0.5) && near(h2.n[0], 1.0), "JS hit2 {h2:?}");
    assert!(sc.hit(&c, [0.0, 0.0, 5.0], [0.0, 0.0, 1.0]).is_none(), "JS hit3 miss");
    let nlist = sc.near(&c, [0.0, 0.0, 1.0], 1.0);
    assert_eq!(nlist.len(), 4, "JS near count");
    let near_ids: Vec<i32> = nlist.iter().map(|(v, _)| *v).collect();
    assert_eq!(near_ids, vec![4, 7, 6, 5], "JS near order");
    assert!(nlist.iter().all(|(_, w)| near(*w, 0.207107)), "JS near weights");
    let n0 = sc.normals[0..3].to_vec();
    pos_near([n0[0], n0[1], n0[2]], [-0.333333, -0.666667, -0.666667], "JS normals v0");
    let n2 = sc.normals[6..9].to_vec();
    pos_near([n2[0], n2[1], n2[2]], [0.333333, 0.666667, -0.666667], "JS normals v2");

    // one dab of each brush on a fresh cube, brush point on the top face's middle
    let cases: [(&str, usize, (usize, usize, usize, usize), f64, f64, [[f64; 3]; 4]); 13] = [
        (
            "draw",
            4,
            (8, 6, 12, 12),
            6.041421,
            1.010355,
            [[-0.5, -0.5, 1.010355], [0.5, -0.5, 1.010355], [0.5, 0.5, 1.010355], [-0.5, 0.5, 1.010355]],
        ),
        (
            "clay",
            4,
            (8, 6, 12, 12),
            6.020711,
            1.005178,
            [[-0.5, -0.5, 1.005178], [0.5, -0.5, 1.005178], [0.5, 0.5, 1.005178], [-0.5, 0.5, 1.005178]],
        ),
        (
            "smooth",
            4,
            (8, 6, 12, 12),
            5.5977,
            0.900363,
            [
                [-0.465482, -0.465482, 0.965482],
                [0.465482, -0.465482, 0.965482],
                [0.465482, 0.465482, 0.965482],
                [-0.465482, 0.465482, 0.965482],
            ],
        ),
        (
            "inflate",
            4,
            (8, 6, 12, 12),
            6.068713,
            1.018942,
            [
                [-0.506904, -0.503452, 1.006904],
                [0.504228, -0.508455, 1.004228],
                [0.506904, 0.503452, 1.006904],
                [-0.504228, 0.508455, 1.004228],
            ],
        ),
        (
            "crease",
            4,
            (8, 6, 12, 12),
            5.852712,
            0.963233,
            [
                [-0.484467, -0.484467, 0.993787],
                [0.484467, -0.484467, 0.993787],
                [0.484467, 0.484467, 0.993787],
                [-0.484467, 0.484467, 0.993787],
            ],
        ),
        (
            "pinch",
            4,
            (8, 6, 12, 12),
            5.877176,
            0.969256,
            [[-0.484467, -0.484467, 1.0], [0.484467, -0.484467, 1.0], [0.484467, 0.484467, 1.0], [-0.484467, 0.484467, 1.0]],
        ),
        ("flatten", 4, (8, 6, 12, 12), 6.0, 1.0, [[-0.5, -0.5, 1.0], [0.5, -0.5, 1.0], [0.5, 0.5, 1.0], [-0.5, 0.5, 1.0]]),
        ("mask", 4, (8, 6, 12, 12), 6.0, 1.0, [[-0.5, -0.5, 1.0], [0.5, -0.5, 1.0], [0.5, 0.5, 1.0], [-0.5, 0.5, 1.0]]),
        (
            "drag",
            4,
            (8, 6, 12, 12),
            6.250547,
            1.062132,
            [
                [-0.479289, -0.458579, 1.062132],
                [0.520711, -0.458579, 1.062132],
                [0.520711, 0.541421, 1.062132],
                [-0.479289, 0.541421, 1.062132],
            ],
        ),
        (
            "spike",
            4,
            (8, 6, 12, 12),
            6.028371,
            1.007814,
            [[-0.50286, -0.50143, 1.00286], [0.501751, -0.503502, 1.001751], [0.50286, 0.50143, 1.00286], [-0.501751, 0.503502, 1.001751]],
        ),
        (
            "shrink",
            4,
            (8, 6, 12, 12),
            5.5977,
            0.900363,
            [
                [-0.465482, -0.465482, 0.965482],
                [0.465482, -0.465482, 0.965482],
                [0.465482, 0.465482, 0.965482],
                [-0.465482, 0.465482, 0.965482],
            ],
        ),
        (
            "bubble",
            4,
            (8, 6, 12, 12),
            5.963138,
            1.000026,
            [
                [-0.503448, -0.484465, 1.003448],
                [0.488731, -0.51198, 0.988731],
                [0.503448, 0.484465, 1.003448],
                [-0.488731, 0.51198, 0.988731],
            ],
        ),
        ("color", 12, (8, 6, 12, 12), 6.0, 1.0, [[-0.5, -0.5, 1.0], [0.5, -0.5, 1.0], [0.5, 0.5, 1.0], [-0.5, 0.5, 1.0]]),
    ];
    for (brush, want_n, want_shape, want_area, want_vol, want_pts) in cases {
        let mut m = cube();
        let mut s = Sculptor::new(&m);
        let mut d = Dab { p: [0.0, 0.0, 1.0], r: 1.0, strength: 0.5, pressure: 1.0, ..Default::default() };
        if brush == "drag" {
            d.delta = Some([0.1, 0.2, 0.3]);
        }
        if brush == "color" {
            d.color = Some([1.0, 0.0, 0.0, 1.0]);
        }
        let n = s.dab(&mut m, brush, &d, None);
        assert_eq!(n, want_n, "JS {brush} count");
        assert_eq!(shape(&m), want_shape, "JS {brush} shape");
        let (area, vol) = av(&m);
        assert!(near(area, want_area) && near(vol.unwrap_or(0.0), want_vol), "JS {brush} area/volume {area}/{:?}", vol);
        let p = positions(&m);
        for (k, want) in want_pts.iter().enumerate() {
            pos_near(p[4 + k], *want, &format!("JS {brush} v{}", 4 + k));
        }
        if brush == "mask" {
            let mk = m.attr_array("mask").unwrap();
            for v in 4..8 {
                assert!(near(mk[v], 0.103553), "JS mask layer v{v} {}", mk[v]);
            }
        } else {
            assert!(!m.has_attr("mask"), "JS {brush}: no mask layer");
        }
        if brush == "color" {
            let a = m.attr_array("color").unwrap();
            for h in [4usize, 10, 11, 14, 15, 18, 19, 22, 23] {
                let c = [a[h * 4], a[h * 4 + 1], a[h * 4 + 2], a[h * 4 + 3]];
                pos_near([c[0], c[1], c[2]], [1.0, 0.896447, 0.896447], &format!("JS color brush corner {h}"));
            }
            let changed = (0..m.nh).filter(|&h| (0..4).any(|q| !near(a[h * 4 + q], [1.0, 1.0, 1.0, 1.0][q]))).count();
            assert_eq!(changed, 12, "JS color brush touches 12 corners");
        }
    }
    // grab: grabStart then dab
    {
        let mut m = cube();
        let mut s = Sculptor::new(&m);
        s.grab_start(&m, [0.0, 0.0, 1.0], 1.0, "x");
        let n = s.dab(&mut m, "grab", &Dab { delta: Some([0.1, 0.2, 0.3]), ..Default::default() }, None);
        assert_eq!(n, 4, "JS grab count");
        let p = positions(&m);
        for (k, want) in [
            [-0.479289, -0.458579, 1.062132],
            [0.520711, -0.458579, 1.062132],
            [0.520711, 0.541421, 1.062132],
            [-0.479289, 0.541421, 1.062132],
        ]
        .iter()
        .enumerate()
        {
            pos_near(p[4 + k], *want, &format!("JS grab v{}", 4 + k));
        }
    }
    // attract with a target square at z = 0.5
    {
        let mut m = cube();
        let mut s = Sculptor::new(&m);
        let t = Target::new(vec![-1.0, -1.0, 0.5, 1.0, -1.0, 0.5, 1.0, 1.0, 0.5, -1.0, 1.0, 0.5], vec![0, 1, 2, 0, 2, 3]);
        let n = s.dab(&mut m, "attract", &Dab { p: [0.0, 0.0, 1.0], r: 1.0, strength: 0.5, ..Default::default() }, Some(&t));
        assert_eq!(n, 4, "JS attract count");
        let p = positions(&m);
        for v in 4..8 {
            pos_near(p[v], [p[v][0], p[v][1], 0.948223], "JS attract top z");
        }
    }
    // mirrored dab: sym x on an off-centre point
    {
        let mut m = cube();
        let mut s = Sculptor::new(&m);
        let n = s.dab(&mut m, "draw", &Dab { p: [0.5, 0.5, 1.0], r: 0.9, strength: 1.0, sym: "x".into(), ..Default::default() }, None);
        assert_eq!(n, 2, "JS symSculpt count");
        let p = positions(&m);
        pos_near(p[6], [0.56, 0.53, 1.06], "JS symSculpt v6");
        pos_near(p[7], [-0.536742, 0.573485, 1.036742], "JS symSculpt v7");
    }
    // mask + masked draw, maskAll/maskInvert
    {
        let mut m = cube();
        let mut s = Sculptor::new(&m);
        assert_eq!(s.mask_all(&mut m, 0.5), 8, "JS maskAll(0.5)");
        assert_eq!(s.mask_invert(&mut m), 8, "JS maskInvert");
        let before: Vec<f64> = (0..m.nv).map(|v| m.attr_array("mask").unwrap()[v]).collect();
        assert!(before.iter().all(|x| near(*x, 0.5)), "JS masked before 0.5");
        let n = s.dab(&mut m, "draw", &Dab { p: [0.0, 0.0, 1.0], r: 1.0, strength: 1.0, ..Default::default() }, None);
        assert_eq!(n, 4, "JS masked draw count");
        let p = positions(&m);
        for v in 4..8 {
            assert!(near(p[v][2], 1.010355), "JS masked v{v} z {}", p[v][2]);
        }
        let mut m2 = cube();
        let mut s2 = Sculptor::new(&m2);
        assert_eq!(s2.mask_all(&mut m2, 0.0), 0, "JS maskAll(0) creates nothing");
        assert!(!m2.has_attr("mask"), "JS maskAll(0): no layer");
        assert_eq!(s2.mask_all(&mut m2, 0.25), 8, "JS maskAll(0.25)");
        let mk = m2.attr_array("mask").unwrap();
        assert!(mk[..8].iter().all(|x| near(*x, 0.25)), "JS maskAll 0.25 values");
    }
    // splitEdge on a triangle
    {
        let mut m = Mesh::from_lists(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], &[vec![0, 1, 2]]).unwrap();
        m.add_attr("uv", cc_m3d::mesh_ws::Domain::Corner, 2, cc_m3d::mesh_ws::AttrType::F32, 0.0).unwrap();
        let hs = m.face_corners(0);
        for (i, h) in hs.iter().enumerate() {
            m.set_attr("uv", *h, &[0.1 * (i + 1) as f64, 0.2 * (i + 1) as f64]).unwrap();
        }
        let h = m.outgoing_ro(0).into_iter().find(|&x| m.head(x) == 1).unwrap();
        let mid = split_edge(&mut m, h);
        assert_eq!(mid, 3, "JS split1 mid");
        assert_eq!(shape(&m), (4, 2, 5, 2), "JS split1 shape");
        assert!(near(av(&m).0, 0.5), "JS split1 area");
        let p = positions(&m);
        pos_near(p[3], [0.5, 0.0, 0.0], "JS split1 new vertex");
        let uv = |h: i32| m.uv(h).unwrap();
        let c1 = m.face_corners(1);
        assert_eq!(c1.len(), 3);
        let w1 = [uv(c1[0]), uv(c1[1]), uv(c1[2])];
        let want1 = [[0.1, 0.2], [0.15, 0.3], [0.3, 0.6]];
        for i in 0..3 {
            assert!(near(w1[i][0], want1[i][0]) && near(w1[i][1], want1[i][1]), "JS split1 face1 uv {i} {:?}", w1[i]);
        }
        let c2 = m.face_corners(2);
        let w2 = [uv(c2[0]), uv(c2[1]), uv(c2[2])];
        let want2 = [[0.15, 0.3], [0.2, 0.4], [0.3, 0.6]];
        for i in 0..3 {
            assert!(near(w2[i][0], want2[i][0]) && near(w2[i][1], want2[i][1]), "JS split1 face2 uv {i} {:?}", w2[i]);
        }
        // two triangles sharing an edge: the twin is split too
        let mut m2 =
            Mesh::from_lists(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]], &[vec![0, 1, 2], vec![2, 1, 3]])
                .unwrap();
        let h2 = m2.outgoing_ro(1).into_iter().find(|&x| m2.head(x) == 2).unwrap();
        let mid2 = split_edge(&mut m2, h2);
        assert_eq!(mid2, 4, "JS split2 mid");
        assert_eq!(shape(&m2), (5, 4, 8, 4), "JS split2 shape");
        assert!(near(av(&m2).0, 1.0), "JS split2 area");
        pos_near(positions(&m2)[4], [0.5, 0.5, 0.0], "JS split2 new vertex");
    }
    // detail on a two-triangle quad: split edges > 0.8 under the brush
    {
        let mut m =
            Mesh::from_lists(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]], &[vec![0, 1, 2], vec![0, 2, 3]])
                .unwrap();
        let mut s = Sculptor::new(&m);
        let n = s.dab(&mut m, "draw", &Dab { p: [0.5, 0.5, 0.0], r: 2.0, strength: 0.0, detail: 0.8, ..Default::default() }, None);
        assert_eq!(n, 5, "JS detail splits");
        assert_eq!(shape(&m), (5, 4, 8, 4), "JS detail shape");
        assert_eq!((m.nv, m.nf), (5, 6), "JS detail slots");
    }
    // reduce on an icosphere
    {
        let mut m = make_primitive("icosphere", &PrimOpts { r: Some(1.0), subdiv: Some(1.0), ..Default::default() }).unwrap();
        assert_eq!(shape(&m), (42, 80, 120, 80), "JS icosphere base shape");
        assert!(near(av(&m).0, 11.665931) && near(av(&m).1.unwrap_or(0.0), 3.658712), "JS icosphere base area/volume");
        let mut s = Sculptor::new(&m);
        let n = s.dab(&mut m, "draw", &Dab { p: [0.0, 0.0, 0.0], r: 5.0, strength: 0.0, reduce: 0.9, ..Default::default() }, None);
        assert_eq!(n, 48, "JS reduce collapses");
        assert_eq!(shape(&m), (36, 68, 102, 68), "JS reduce shape");
        assert!(near(av(&m).0, 11.310855) && near(av(&m).1.unwrap_or(0.0), 3.435896), "JS reduce area/volume");
        assert_eq!((m.nv, m.nf), (42, 99), "JS reduce slots");
    }
}

fn paint_setup() -> (Mesh, Painter) {
    let mut m = cube();
    let mut pt = Painter::new(&m);
    pt.fill(&mut m, None, [0.5, 0.5, 0.5, 1.0]);
    (m, pt)
}
fn colors_n(m: &Mesh, n: usize) -> Vec<f64> {
    let a = m.attr_array("color").unwrap();
    (0..n).map(|i| a[i]).collect()
}
fn check_colors(got: &[f64], want: &[f64], what: &str) {
    assert_eq!(got.len(), want.len(), "{what} length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(near(*g, *w), "{what} #{i}: got {g}, want {w}");
    }
}

#[test]
fn paint_oracle() {
    assert_eq!(MODES.to_vec(), vec!["paint", "blend", "smooth", "erase"]);
    assert_eq!(EDGES.to_vec(), vec!["soft", "even", "hard"]);
    assert_eq!(WHITE, [1.0, 1.0, 1.0, 1.0]);
    // conversions
    for (x, w) in [0.0, 0.04045, 0.5, 1.0].iter().zip([0.0, 0.003131, 0.214041, 1.0]) {
        assert!(near(srgb_to_linear(*x), w), "JS srgbToLinear({x}) = {}", srgb_to_linear(*x));
    }
    for (x, w) in [0.0, 0.0031308, 0.2, 1.0].iter().zip([0.0, 0.04045, 0.484529, 1.0]) {
        assert!(near(linear_to_srgb(*x), w), "JS linearToSrgb({x}) = {}", linear_to_srgb(*x));
    }
    let h = hex_to_color("#ff8800");
    for (i, w) in [1.0, 0.246201, 0.0, 1.0].iter().enumerate() {
        assert!(near(h[i], *w), "JS hexToColor #ff8800 #{i}: {} vs {w}", h[i]);
    }
    let h2 = hex_to_color("#336699");
    for (i, w) in [0.033105, 0.132868, 0.318547, 1.0].iter().enumerate() {
        assert!(near(h2[i], *w), "JS hexToColor #336699 #{i}: {} vs {w}", h2[i]);
    }
    assert_eq!(color_to_hex([1.0, 0.5, 0.25, 1.0]), "#ffbc89", "JS colorToHex warm");
    assert_eq!(color_to_hex([0.2, 0.4, 0.6, 1.0]), "#7caacb", "JS colorToHex mid");
    let mut out = [0.0_f64; 4];
    corner_color(&[0.0; 8], 0, &mut out);
    assert_eq!(out, [1.0, 1.0, 1.0, 1.0], "JS cornerColor zero is white");
    corner_color(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8], 1, &mut out);
    for (i, w) in [0.5, 0.6, 0.7, 0.8].iter().enumerate() {
        assert!(near(out[i], *w), "JS cornerColor values #{i}");
    }
    assert_eq!(paint_from_linear(0.2, 0.4, 0.6), "#77aacc", "JS paintFromLinear");
    // fill, pick, hit
    {
        let mut m = cube();
        let mut pt = Painter::new(&m);
        let hit = pt.hit(&m, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0]).unwrap();
        assert_eq!(hit.f, 1, "JS paintHit face");
        pos_near(hit.p, [0.0, 0.0, 1.0], "JS paintHit p");
        let n0 = pt.fill(&mut m, None, [0.5, 0.25, 0.1, 1.0]);
        assert_eq!(n0, 24, "JS fill all");
        assert!(m.has_attr("color"), "JS fill added the color layer");
        let info = m.attr_info("color").unwrap();
        assert_eq!((info.domain, info.size), (cc_m3d::mesh_ws::Domain::Corner, 4), "JS fill color attr info");
        check_colors(
            &colors_n(&m, 16),
            &[0.5, 0.25, 0.1, 1.0, 0.5, 0.25, 0.1, 1.0, 0.5, 0.25, 0.1, 1.0, 0.5, 0.25, 0.1, 1.0],
            "JS fill first corners",
        );
        let n1 = pt.fill(&mut m, Some(&[0]), [0.2, 0.4, 0.6, 1.0]);
        assert_eq!(n1, 4, "JS fill face 0");
        let cs = m.face_corners(0);
        assert_eq!(cs, vec![0, 1, 2, 3], "JS fill face 0 corners");
        for h in &cs {
            let c = pt.read(&m, *h);
            for (i, w) in [0.2, 0.4, 0.6, 1.0].iter().enumerate() {
                assert!(near(c[i], *w), "JS fill face 0 corner value");
            }
        }
        assert_eq!(pt.fill(&mut m, Some(&[0]), [0.2, 0.4, 0.6, 1.0]), 0, "JS fill again changes nothing");
        let p0 = pt.pick(&m, 0, [0.2, 0.2, 0.0]);
        for (i, w) in [0.2, 0.4, 0.6, 1.0].iter().enumerate() {
            assert!(near(p0[i], *w), "JS pick face 0 #{i}");
        }
        let ptop = pt.pick(&m, hit.f, hit.p);
        for (i, w) in [0.5, 0.25, 0.1, 1.0].iter().enumerate() {
            assert!(near(ptop[i], *w), "JS pick top #{i}");
        }
    }
    // dabs: soft, even, hard, blend, erase, smooth
    {
        let (mut m, mut pt) = paint_setup();
        let n = pt.dab(
            &mut m,
            &PaintDab {
                p: [0.0, 0.0, 1.0],
                r: 0.9,
                strength: 0.5,
                mode: "paint".into(),
                color: Some([1.0, 0.0, 0.0, 1.0]),
                edge: "soft".into(),
                ..Default::default()
            },
        );
        assert_eq!(n, 12, "JS soft n");
        check_colors(
            &colors_n(&m, 24),
            &[
                0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.529529, 0.470471, 0.470471, 1.0,
                0.529529, 0.470471, 0.470471, 1.0,
            ],
            "JS soft colors",
        );
    }
    {
        let (mut m, mut pt) = paint_setup();
        let n = pt.dab(
            &mut m,
            &PaintDab {
                p: [0.0, 0.0, 1.0],
                r: 0.9,
                strength: 0.5,
                mode: "paint".into(),
                color: Some([1.0, 0.0, 0.0, 1.0]),
                edge: "even".into(),
                ..Default::default()
            },
        );
        assert_eq!(n, 12, "JS even n");
        check_colors(
            &colors_n(&m, 24),
            &[0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.75, 0.25, 0.25, 1.0, 0.75, 0.25, 0.25, 1.0],
            "JS even colors",
        );
    }
    {
        let (mut m, mut pt) = paint_setup();
        let n = pt.dab(
            &mut m,
            &PaintDab {
                p: [0.0, 0.0, 1.0],
                r: 0.9,
                strength: 0.5,
                mode: "paint".into(),
                color: Some([1.0, 0.0, 0.0, 1.0]),
                edge: "hard".into(),
                face: Some(4),
                n: Some([0.0, 0.0, 1.0]),
                ..Default::default()
            },
        );
        assert_eq!(n, 20, "JS hard n");
        check_colors(
            &colors_n(&m, 24),
            &[0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.75, 0.25, 0.25, 1.0, 0.75, 0.25, 0.25, 1.0],
            "JS hard colors",
        );
        assert_eq!(m.to_arrays().fm, vec![0, 0, 0, 0, 0, 0], "JS hard fm");
    }
    {
        let (mut m, mut pt) = paint_setup();
        let n = pt.dab(
            &mut m,
            &PaintDab {
                p: [0.0, 0.0, 1.0],
                r: 0.9,
                strength: 0.5,
                mode: "blend".into(),
                color: Some([0.0, 0.0, 1.0, 1.0]),
                edge: "soft".into(),
                ..Default::default()
            },
        );
        assert_eq!(n, 12, "JS blend n");
        check_colors(
            &colors_n(&m, 24),
            &[
                0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.470471, 0.470471, 0.529529, 1.0,
                0.470471, 0.470471, 0.529529, 1.0,
            ],
            "JS blend colors",
        );
    }
    {
        let (mut m, mut pt) = paint_setup();
        let n = pt.dab(
            &mut m,
            &PaintDab { p: [0.0, 0.0, 1.0], r: 0.9, strength: 1.0, mode: "erase".into(), edge: "soft".into(), ..Default::default() },
        );
        assert_eq!(n, 12, "JS erase n");
        check_colors(
            &colors_n(&m, 24),
            &[
                0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.559058, 0.559058, 0.559058, 1.0,
                0.559058, 0.559058, 0.559058, 1.0,
            ],
            "JS erase colors",
        );
    }
    {
        let (mut m, mut pt) = paint_setup();
        let hc = m.face_corners(4)[0];
        m.set_attr("color", hc, &[1.0, 0.0, 0.0, 1.0]).unwrap();
        let n = pt.dab(
            &mut m,
            &PaintDab { p: [0.0, 0.0, 1.0], r: 1.5, strength: 1.0, mode: "smooth".into(), edge: "soft".into(), ..Default::default() },
        );
        assert_eq!(n, 21, "JS smooth n");
        check_colors(
            &colors_n(&m, 24),
            &[
                0.500236, 0.499764, 0.499764, 1.0, 0.508159, 0.491841, 0.491841, 1.0, 0.641483, 0.358517, 0.358517, 1.0, 0.508159,
                0.491841, 0.491841, 1.0, 0.5, 0.5, 0.5, 1.0, 0.50084, 0.49916, 0.49916, 1.0,
            ],
            "JS smooth colors",
        );
    }
    // cover: one even coat per stroke
    {
        let (mut m, mut pt) = paint_setup();
        pt.stroke_start();
        let d = |st: f64, color: [f64; 4]| PaintDab {
            p: [0.0, 0.0, 1.0],
            r: 0.9,
            strength: st,
            mode: "paint".into(),
            color: Some(color),
            edge: "soft".into(),
            ..Default::default()
        };
        let n1 = pt.dab(&mut m, &d(0.3, [1.0, 0.0, 0.0, 1.0]));
        let c1 = colors_n(&m, 24);
        let n2 = pt.dab(&mut m, &d(0.6, [1.0, 0.0, 0.0, 1.0]));
        let c2 = colors_n(&m, 24);
        let n3 = pt.dab(&mut m, &d(0.4, [1.0, 0.0, 0.0, 1.0]));
        let c3 = colors_n(&m, 24);
        pt.stroke_start();
        let n4 = pt.dab(&mut m, &d(0.5, [0.0, 1.0, 0.0, 1.0]));
        let c4 = colors_n(&m, 24);
        assert_eq!((n1, n2, n3, n4), (12, 12, 0, 12), "JS cover counts");
        assert!(near(c1[16], 0.517717) && near(c1[17], 0.482283), "JS cover c1: {:?}", &c1[16..20]);
        assert!(near(c2[16], 0.535435) && near(c2[17], 0.464565), "JS cover c2: {:?}", &c2[16..20]);
        assert!(near(c3[16], 0.535435) && near(c3[17], 0.464565), "JS cover c3: {:?}", &c3[16..20]);
        assert!(near(c4[16], 0.503813) && near(c4[17], 0.496187) && near(c4[18], 0.437129), "JS cover c4: {:?}", &c4[16..20]);
    }
    // mirror X (soft and hard)
    {
        let (mut m, mut pt) = paint_setup();
        let n = pt.dab(
            &mut m,
            &PaintDab {
                p: [0.5, 0.5, 1.0],
                r: 0.9,
                strength: 1.0,
                mode: "paint".into(),
                color: Some([0.0, 1.0, 0.0, 1.0]),
                edge: "soft".into(),
                sym: "x".into(),
                ..Default::default()
            },
        );
        assert_eq!(n, 6, "JS symx n");
        let a = m.attr_array("color").unwrap();
        let green = (0..m.nh).filter(|&h| near(a[h * 4], 0.0) && near(a[h * 4 + 1], 1.0) && near(a[h * 4 + 2], 0.0)).count();
        assert_eq!(green, 6, "JS symx six green corners");
        let (mut m, mut pt) = paint_setup();
        let n = pt.dab(
            &mut m,
            &PaintDab {
                p: [0.5, 0.5, 1.0],
                r: 0.9,
                strength: 1.0,
                mode: "paint".into(),
                color: Some([0.0, 1.0, 0.0, 1.0]),
                edge: "hard".into(),
                sym: "x".into(),
                face: Some(4),
                n: Some([0.0, 0.0, 1.0]),
                ..Default::default()
            },
        );
        assert_eq!(n, 16, "JS hitSym n");
        check_colors(
            &colors_n(&m, 24),
            &[0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0],
            "JS hitSym colors",
        );
        assert_eq!(m.to_arrays().fm, vec![0, 0, 0, 0, 0, 0], "JS hitSym fm");
    }
    // standIn, claim, colorView
    {
        let mut m = cube();
        m.add_attr("color", cc_m3d::mesh_ws::Domain::Corner, 4, cc_m3d::mesh_ws::AttrType::F32, 1.0).unwrap();
        for h in 0..m.nh as i32 {
            m.set_attr("color", h, &[0.2, 0.4, 0.6, 1.0]).unwrap();
        }
        let p = paint_from_linear(0.2, 0.4, 0.6);
        assert_eq!(p, "#77aacc", "JS standIn paint");
        let pi = m.paint_index(&p).unwrap();
        m.set_face_mat(0, pi);
        assert!(stand_in(&m, 0), "JS standIn face 0");
        assert!(!stand_in(&cube(), 0), "JS standIn without a color layer");
        assert!(stand_in(&m, 1), "JS standIn face 1 (default fMat 0 indexes the new paint)");
        let mut pt = Painter::new(&m);
        let n = pt.fill(&mut m, Some(&[0]), [0.9, 0.1, 0.1, 1.0]);
        assert_eq!(n, 4, "JS claim fill n");
        assert!(!stand_in(&m, 0), "JS claim standIn cleared");
        assert_eq!(m.face_paint(0), None, "JS claim face 0 paint cleared");
        assert_eq!(m.to_arrays().fm, vec![-1, 0, 0, 0, 0, 0], "JS claim fm");
        let cv = color_view(&m, ColorShow::Over).unwrap();
        assert!(!cv.alone, "JS colorView over not alone");
        assert!(!cv.white(0), "JS colorView over white0");
        assert!(cv.white(1), "JS colorView over white1");
        let c0 = cv.at(0);
        for (i, w) in [0.9, 0.1, 0.1, 1.0].iter().enumerate() {
            assert!(near(c0[i], *w), "JS colorView at0 #{i}");
        }
        assert!(color_view(&m, ColorShow::Alone).unwrap().alone, "JS colorView alone");
        assert!(color_view(&m, ColorShow::Off).is_none(), "JS colorView off");
        assert!(color_view(&cube(), ColorShow::Over).is_none(), "JS colorView without color layer");
    }
}
