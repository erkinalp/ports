//! Oracle from node with app/mesh/bake-maps.js, app/mesh.js, app/mesh/paint.js and app/mesh/primitives.js at
//! modelcraft-v0.14.0: BAKE, bakeError and bakeMaps.
use cc_m3d::mesh_bake::{
    BAKE_DEF_AODIST, BAKE_DEF_MARGIN, BAKE_DEF_RAYS, BAKE_DEF_REACH, BAKE_DEF_SIZE, BAKE_MARGIN, BAKE_RAYS, BAKE_SIZE, BakeOpts,
    bake_error, bake_maps,
};
use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_ws::{AttrType, Domain, Mesh};

fn prim(name: &str, size: f64) -> Mesh {
    make_primitive(name, &PrimOpts { size: Some(size), ..Default::default() }).unwrap()
}
fn sum(a: &[u8]) -> u64 {
    a.iter().map(|x| *x as u64).sum()
}
fn hash(a: &[u8]) -> u64 {
    let mut s = 0u64;
    for (i, x) in a.iter().enumerate() {
        s = (s + *x as u64 * (i as u64 + 1)) % 1_000_000_007;
    }
    s
}
fn paint_all(p: &str) -> Option<String> {
    if p.starts_with("mat:") { Some("#c8c4bc".into()) } else { Some(p.to_string()) }
}

#[test]
fn bake_oracle() {
    assert_eq!(BAKE_SIZE, (64, 4096), "JS BAKE.size");
    assert_eq!(BAKE_RAYS, (1, 256), "JS BAKE.rays");
    assert_eq!(BAKE_MARGIN, (0, 64), "JS BAKE.margin");
    assert_eq!((BAKE_DEF_SIZE, BAKE_DEF_RAYS, BAKE_DEF_MARGIN, BAKE_DEF_REACH, BAKE_DEF_AODIST), (1024, 16, 8, 0.1, 0.1), "JS BAKE.def");

    let same = prim("cube", 1.0);
    assert_eq!(bake_error(&same, &same, "uv"), Some("same"), "JS errSame");
    let mut no_uv = prim("cube", 1.0);
    no_uv.remove_attr("uv");
    assert_eq!(bake_error(&no_uv, &same, "uv"), Some("no-uv"), "JS errNoUv");
    let other = prim("cube", 2.0);
    assert_eq!(bake_error(&same, &other, "uv"), None, "JS errOk");
    let noface = Mesh::from_lists(&[[0.0, 0.0, 0.0]], &[]).unwrap();
    assert_eq!(bake_error(&same, &noface, "uv"), Some("no-faces"), "JS no-faces");
    let opts = BakeOpts::default();
    assert_eq!(bake_maps(&same, &same, &opts, &paint_all, None, None).err(), Some("bake:same"), "JS same error");
    assert_eq!(bake_maps(&no_uv, &same, &opts, &paint_all, None, None).err(), Some("bake:no-uv"), "JS no-uv error");

    // low: a 1.6 cube with UVs and paints; high: a coloured icosphere inside it
    let mut low = prim("cube", 1.6);
    let pi = low.paint_index("#ff0000").unwrap();
    low.set_face_mat(0, pi);
    let pi = low.paint_index("#0000ff").unwrap();
    low.set_face_mat(2, pi);
    let mut high = make_primitive("icosphere", &PrimOpts { r: Some(0.6), subdiv: Some(1.0), ..Default::default() }).unwrap();
    high.add_attr("color", Domain::Corner, 4, AttrType::F32, 0.0).unwrap();
    for h in 0..high.nh {
        let x = ((h as f64 / high.nh as f64) as f32) as f64;
        high.set_attr("color", h as i32, &[x, 0.25, 0.5, 1.0]).unwrap();
    }
    let o = BakeOpts { size: Some(64.0), rays: Some(8.0), margin: Some(2.0), reach: Some(0.6), ao_dist: Some(0.3), ..Default::default() };
    let r = bake_maps(&low, &high, &o, &paint_all, None, None).unwrap();
    assert_eq!((r.size, r.hits, r.texels, r.cancelled), (64, 2088, 4096, false), "JS full counts");
    let covered = r.covered.clone();
    assert_eq!(covered.iter().filter(|x| **x != 0).count(), 4096, "JS coveredCount");
    let filled = r.filled.as_ref().unwrap().clone();
    assert_eq!(filled.iter().filter(|x| **x != 0).count(), 4096, "JS filledCount");
    let normal = r.normal.as_ref().unwrap();
    let ao = r.ao.as_ref().unwrap();
    let color = r.color.as_ref().unwrap();
    assert_eq!(sum(normal), 3059394, "JS normalSum");
    assert_eq!(sum(ao), 4174464, "JS aoSum");
    assert_eq!(sum(color), 2462895, "JS colorSum");
    assert_eq!(hash(&covered), 8390656, "JS covHash");
    assert_eq!(hash(&filled), 8390656, "JS filledHash");
    let samples: [(usize, [u8; 7]); 9] = [
        (100, [128, 128, 255, 255, 255, 0, 0]),
        (500, [128, 128, 255, 255, 255, 0, 0]),
        (900, [128, 128, 255, 255, 255, 0, 0]),
        (1300, [64, 235, 151, 255, 46, 137, 188]),
        (1700, [153, 203, 227, 255, 235, 137, 188]),
        (2100, [242, 169, 166, 255, 201, 137, 188]),
        (2500, [128, 128, 255, 255, 255, 0, 0]),
        (3000, [128, 128, 255, 255, 255, 0, 0]),
        (3500, [198, 45, 195, 255, 243, 137, 188]),
    ];
    for (i, w) in samples {
        let got = [normal[i * 4], normal[i * 4 + 1], normal[i * 4 + 2], ao[i * 4], color[i * 4], color[i * 4 + 1], color[i * 4 + 2]];
        assert_eq!(got, w, "JS sample texel {i}");
    }
    let mut hist = std::collections::BTreeMap::new();
    for i in 0..64 * 64 {
        *hist.entry(ao[i * 4]).or_insert(0usize) += 1;
    }
    let hist: Vec<(u8, usize)> = hist.into_iter().collect();
    assert_eq!(hist, vec![(223, 36), (255, 4060)], "JS aoHist");

    // color only, margin 0
    let o2 = BakeOpts {
        size: Some(64.0),
        rays: Some(4.0),
        margin: Some(0.0),
        reach: Some(0.6),
        ao_dist: Some(0.3),
        normal: Some(false),
        ao: Some(false),
        ..Default::default()
    };
    let r2 = bake_maps(&low, &high, &o2, &paint_all, None, None).unwrap();
    assert_eq!((r2.hits, r2.texels), (2088, 4096), "JS colorOnly counts");
    assert!(r2.normal.is_none() && r2.ao.is_none(), "JS colorOnly maps off");
    assert_eq!(sum(r2.color.as_ref().unwrap()), 2462895, "JS colorOnly colorSum");
    assert_eq!(r2.filled.as_ref().unwrap().iter().filter(|x| **x != 0).count(), 4096, "JS colorOnly filledCount");

    // only normal, a short reach: some texels miss
    let o3 = BakeOpts {
        size: Some(64.0),
        rays: Some(4.0),
        margin: Some(0.0),
        reach: Some(0.05),
        normal: Some(true),
        ao: Some(false),
        color: Some(false),
        ..Default::default()
    };
    let r3 = bake_maps(&low, &high, &o3, &paint_all, None, None).unwrap();
    assert_eq!((r3.hits, r3.texels), (448, 4096), "JS normalShort counts");
    assert_eq!(sum(r3.normal.as_ref().unwrap()), 3132976, "JS normalShort normalSum");
    assert!(r3.ao.is_none() && r3.color.is_none(), "JS normalShort maps off");

    // cancelled before starting
    let cancelled = || true;
    let o4 = BakeOpts { size: Some(64.0), rays: Some(4.0), margin: Some(1.0), ..Default::default() };
    let r4 = bake_maps(&low, &high, &o4, &paint_all, Some(&cancelled), None).unwrap();
    assert_eq!((r4.size, r4.hits, r4.texels, r4.cancelled), (64, 0, 0, true), "JS cancel");
    assert!(r4.filled.is_none(), "JS cancel has no filled");
}
