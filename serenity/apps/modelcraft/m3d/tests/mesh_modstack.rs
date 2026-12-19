//! Oracle from node with app/mesh/modifiers.js at modelcraft-v0.14.0: cleanMods, refsOf, MOD_TYPES and combine.

use cc_m3d::mesh_modifiers::{CombinePart, MOD_TYPES, clean_mods, combine, refs_of};
use cc_m3d::mesh_ws::{AttrType, Domain, Mesh};

#[test]
fn modstack_oracle() {
    assert_eq!(
        MOD_TYPES.to_vec(),
        vec![
            "scale",
            "mirror",
            "array",
            "subsurf",
            "bevel",
            "solidify",
            "boolean",
            "displace",
            "weld",
            "decimate",
            "smooth",
            "lattice",
            "curve",
            "deform",
            "shrinkwrap",
            "relief",
            "pattern"
        ]
    );
    let input = serde_json::json!([
        {"type":"scale","on":false,"view":1,"render":0,"name":"a\u{1}b","params":{"factors":[2,3,4]}},
        {"type":"array","params":{"count":99999,"mode":"curve","rel":[1,0,0],"axis":"x","angle":0,"curve":"d12/curve:3"}},
        {"type":"boolean","params":{"op":"union","target":"d2"}},
        {"type":"deform","params":{"kind":"stretch","factor":-5,"lo":0.8,"hi":0.2}},
        {"type":"nope"},
        {"type":"smooth","params":{"factor":9}}
    ]);
    let mods = clean_mods(&input);
    assert_eq!(mods.len(), 5, "JS cleanMods keeps 5");
    assert_eq!((mods[0].ty.as_str(), mods[0].on, mods[0].view, mods[0].render, mods[0].name.as_str()), ("scale", false, true, true, "a b"));
    let factors: Vec<f64> = mods[0].params["factors"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    assert_eq!(factors, vec![2.0, 3.0, 4.0]);
    assert_eq!(mods[1].params["count"].as_f64(), Some(1000.0));
    assert_eq!(mods[1].params["mode"], "curve");
    assert_eq!(mods[1].params["curve"], "d12/curve:3");
    assert_eq!(mods[2].params["op"], "union");
    assert_eq!(mods[2].params["target"], "d2");
    assert_eq!(mods[3].params["kind"], "stretch");
    assert_eq!(mods[3].params["factor"].as_f64(), Some(-0.95));
    assert_eq!((mods[3].params["lo"].as_f64(), mods[3].params["hi"].as_f64()), (Some(0.2), Some(0.8)), "JS lo/hi swapped");
    assert_eq!(mods[4].params["factor"].as_f64(), Some(2.0), "JS smooth factor 9 clamped to 2");
    let r = refs_of(&mods);
    assert_eq!(r.len(), 2, "JS refs 2");
    assert_eq!((r[0].index, r[0].kind, r[0].reference.as_str()), (1, "curve", "d12/curve:3"));
    assert_eq!((r[1].index, r[1].kind, r[1].reference.as_str()), (2, "object", "d2"));
    // combine: square + (map +2, flip) triangle -> 7 verts, 2 faces, area 1.5, 3 tris, uv [0,0.5] and [0,0.2], fm -1
    let mut a = Mesh::new();
    let ids: Vec<i32> =
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]].iter().map(|p| a.add_vertex(p[0], p[1], p[2])).collect();
    a.add_face(&ids, -1).unwrap();
    a.add_attr("uv", Domain::Corner, 2, AttrType::F32, 0.0).unwrap();
    for c in 0..4 {
        a.set_uv(c, c as f64 / 4.0, 0.5).unwrap();
    }
    let mut b = Mesh::new();
    let idb: Vec<i32> = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]].iter().map(|p| b.add_vertex(p[0], p[1], p[2])).collect();
    b.add_face(&idb, -1).unwrap();
    b.add_attr("uv", Domain::Corner, 2, AttrType::F32, 0.0).unwrap();
    for c in 0..3 {
        b.set_uv(c, 0.1 * c as f64, 0.2).unwrap();
    }
    let map = |p: [f64; 3]| [p[0] + 2.0, p[1], p[2]];
    let parts = [CombinePart { mesh: &a, map: None, flip: false }, CombinePart { mesh: &b, map: Some(&map), flip: true }];
    let c = combine(&parts).unwrap();
    let inf = c.info();
    assert_eq!((inf.verts, inf.faces, inf.tris), (7, 2, 3), "JS combine counts");
    assert!((inf.area - 1.5).abs() < 1e-6, "JS combine area 1.5, got {}", inf.area);
    assert_eq!(c.uv(0), Some([0.0, 0.5]), "JS apply uv0 [0,0.5]");
    let uv4 = c.uv(4).unwrap();
    assert!((uv4[0]).abs() < 1e-6 && (uv4[1] - 0.2).abs() < 1e-5, "JS apply uv4 [0,0.2], got {uv4:?}");
    assert_eq!(c.to_arrays().fm, vec![-1, -1], "JS fm [-1,-1]");
    assert_eq!(c.to_arrays().ff, vec![0, 0], "JS ff [0,0]");
}
