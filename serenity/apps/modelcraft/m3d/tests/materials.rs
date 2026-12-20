//! Oracle from node with app/render/materials.js at modelcraft-v0.14.0: the material library table, material()/
//! isMaterialId() over library and document entries, document materials/layers/decals and listeners, planarUV/planarUVs.
use cc_m3d::materials::{
    CATEGORIES, MaterialEntry, MaterialLayers, document_decals, document_materials, is_material_id, material, material_layers, materials,
    off_materials_changed, on_materials_changed, planar_uv, planar_uvs, set_document_decals, set_document_materials,
};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    let ok = |x: f64, y: f64| (x - y).abs() <= 1e-9 * (1.0 + y.abs());
    ok(a[0], b[0]) && ok(a[1], b[1])
}

#[test]
fn materials_oracle() {
    assert_eq!(
        CATEGORIES.to_vec(),
        vec!["brick", "siding", "roofing", "wood", "stone", "tile", "concrete", "finish", "ground", "glass", "metal"]
    );
    let ids: Vec<&str> = materials().iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "brick-red",
            "brick-brown",
            "brick-buff",
            "brick-painted",
            "block-gray",
            "siding-white",
            "siding-gray",
            "siding-blue",
            "siding-cedar",
            "shingles-gray",
            "shingles-brown",
            "shingles-cedar",
            "roof-metal",
            "tile-roof",
            "wood-oak",
            "wood-walnut",
            "wood-pine",
            "wood-deck",
            "stone-field",
            "stone-limestone",
            "stone-slate",
            "tile-white",
            "tile-terracotta",
            "tile-gray",
            "concrete",
            "concrete-ties",
            "stucco-white",
            "stucco-sand",
            "grass",
            "gravel",
            "glass-clear",
            "glass-tinted",
            "gem-diamond",
            "metal-steel",
            "metal-dark"
        ]
    );
    assert_eq!(materials().len(), 35);
    // [id, cat, color, rough, metal, glass, bump, ior, disp] exactly as JS
    let expect: &[(&str, &str, &str, f64, f64, f64, f64, Option<f64>, Option<f64>)] = &[
        ("brick-red", "brick", "#94503c", 0.85, 0.0, 0.0, 0.6, None, None),
        ("brick-brown", "brick", "#6f4a38", 0.85, 0.0, 0.0, 0.6, None, None),
        ("brick-buff", "brick", "#c1a47c", 0.85, 0.0, 0.0, 0.6, None, None),
        ("brick-painted", "brick", "#e3dfd6", 0.75, 0.0, 0.0, 0.4, None, None),
        ("block-gray", "brick", "#a4a19b", 0.9, 0.0, 0.0, 0.6, None, None),
        ("siding-white", "siding", "#e8e4dc", 0.55, 0.0, 0.0, 0.8, None, None),
        ("siding-gray", "siding", "#949ca0", 0.55, 0.0, 0.0, 0.8, None, None),
        ("siding-blue", "siding", "#6f8597", 0.55, 0.0, 0.0, 0.8, None, None),
        ("siding-cedar", "siding", "#9a6542", 0.7, 0.0, 0.0, 0.8, None, None),
        ("shingles-gray", "roofing", "#5c5e61", 0.92, 0.0, 0.0, 0.6, None, None),
        ("shingles-brown", "roofing", "#584536", 0.92, 0.0, 0.0, 0.6, None, None),
        ("shingles-cedar", "roofing", "#86593c", 0.85, 0.0, 0.0, 0.6, None, None),
        ("roof-metal", "roofing", "#4b5a63", 0.4, 0.6, 0.0, 0.5, None, None),
        ("tile-roof", "roofing", "#a3583a", 0.7, 0.0, 0.0, 0.6, None, None),
        ("wood-oak", "wood", "#a97c4f", 0.55, 0.0, 0.0, 0.3, None, None),
        ("wood-walnut", "wood", "#644633", 0.5, 0.0, 0.0, 0.3, None, None),
        ("wood-pine", "wood", "#c9a675", 0.6, 0.0, 0.0, 0.3, None, None),
        ("wood-deck", "wood", "#938776", 0.8, 0.0, 0.0, 0.6, None, None),
        ("stone-field", "stone", "#8b867c", 0.85, 0.0, 0.0, 0.9, None, None),
        ("stone-limestone", "stone", "#c8bb9f", 0.8, 0.0, 0.0, 0.6, None, None),
        ("stone-slate", "stone", "#53585d", 0.6, 0.0, 0.0, 0.5, None, None),
        ("tile-white", "tile", "#e6e3dc", 0.2, 0.0, 0.0, 0.3, None, None),
        ("tile-terracotta", "tile", "#b2633f", 0.6, 0.0, 0.0, 0.4, None, None),
        ("tile-gray", "tile", "#7e8185", 0.35, 0.0, 0.0, 0.3, None, None),
        ("concrete", "concrete", "#aeaaa3", 0.85, 0.0, 0.0, 0.4, None, None),
        ("concrete-ties", "concrete", "#a5a29c", 0.85, 0.0, 0.0, 0.5, None, None),
        ("stucco-white", "finish", "#e3ddd1", 0.9, 0.0, 0.0, 0.5, None, None),
        ("stucco-sand", "finish", "#d0bd9b", 0.9, 0.0, 0.0, 0.5, None, None),
        ("grass", "ground", "#5a7a39", 0.95, 0.0, 0.0, 0.4, None, None),
        ("gravel", "ground", "#968f84", 0.95, 0.0, 0.0, 1.0, None, None),
        ("glass-clear", "glass", "#c9dbe6", 0.04, 0.0, 0.85, 0.6, None, None),
        ("glass-tinted", "glass", "#6f8796", 0.04, 0.0, 0.7, 0.6, None, None),
        ("gem-diamond", "glass", "#f4f8ff", 0.02, 0.0, 0.95, 0.6, Some(2.417), Some(55.0)),
        ("metal-steel", "metal", "#9aa0a6", 0.35, 1.0, 0.0, 0.6, None, None),
        ("metal-dark", "metal", "#3d4247", 0.45, 1.0, 0.0, 0.6, None, None),
    ];
    for (i, (id, cat, color, rough, metal, glass, bump, ior, disp)) in expect.iter().enumerate() {
        let e = &materials()[i];
        assert_eq!(&e.id, id);
        assert_eq!(&e.cat, cat);
        assert_eq!(&e.color, color);
        assert_eq!((e.rough, e.metal, e.glass, e.bump), (*rough, *metal, *glass, *bump), "m {id}");
        assert_eq!((e.ior, e.disp), (*ior, *disp), "gem {id}");
    }
    assert_eq!(materials().iter().filter(|m| m.tex.is_some()).count(), 30);
    // textures: kind, colour, real size [w,h] m, seed and options
    let t = |id: &str| material(id).unwrap().tex.unwrap();
    let br = t("brick-red");
    assert_eq!(
        (br.kind.as_str(), br.color.as_str(), br.mortar.as_deref(), br.size, br.seed),
        ("brick", "#9c4a35", Some("#bdb5a8"), [0.9, 0.6], 11)
    );
    let bp = t("brick-painted");
    assert_eq!((bp.color.as_str(), bp.mortar.as_deref(), bp.seed), ("#e8e4dc", Some("#d6d0c5"), 14));
    let bg = t("block-gray");
    assert_eq!((bg.kind.as_str(), bg.color.as_str(), bg.size, bg.seed), ("block", "#a7a49e", [0.8, 0.8], 15));
    let sc = t("siding-cedar");
    assert_eq!(
        (sc.kind.as_str(), sc.color.as_str(), sc.boards, sc.grain, sc.size, sc.seed),
        ("siding", "#a0673f", Some(8), true, [1.2, 1.2], 24)
    );
    let sg = t("shingles-gray");
    assert_eq!(
        (sg.kind.as_str(), sg.color.as_str(), sg.rows, sg.tabs, sg.size, sg.seed),
        ("shingles", "#5f6164", Some(8), Some(6), [2.0, 1.14], 31)
    );
    let sced = t("shingles-cedar");
    assert_eq!((sced.rows, sced.tabs, sced.size, sced.seed), (Some(8), Some(12), [1.8, 1.0], 33));
    let rm = t("roof-metal");
    assert_eq!((rm.kind.as_str(), rm.color.as_str(), rm.panels, rm.size, rm.seed), ("seam", "#4b5a63", Some(4), [1.6, 1.6], 34));
    let tr = t("tile-roof");
    assert_eq!((tr.color.as_str(), tr.rows, tr.tabs, tr.size, tr.seed), ("#b0603e", Some(6), Some(5), [1.5, 1.5], 35));
    let wo = t("wood-oak");
    assert_eq!((wo.kind.as_str(), wo.color.as_str(), wo.boards, wo.size, wo.seed), ("planks", "#b58552", Some(6), [2.4, 0.84], 41));
    let wp = t("wood-pine");
    assert_eq!((wp.color.as_str(), wp.boards, wp.figure, wp.size, wp.seed), ("#d4b07a", Some(6), Some(0.8), [2.4, 0.84], 43));
    let wd = t("wood-deck");
    assert_eq!((wd.color.as_str(), wd.boards, wd.rough, wd.size, wd.seed), ("#9b8f7f", Some(4), Some(0.8), [2.4, 0.56], 44));
    let sf = t("stone-field");
    assert_eq!((sf.kind.as_str(), sf.color.as_str(), sf.cells, sf.size, sf.seed), ("stone", "#8f8a80", Some(7), [1.2, 1.2], 51));
    let sl = t("stone-limestone");
    assert_eq!(
        (sl.kind.as_str(), sl.ashlar, sl.color.as_str(), sl.rows, sl.size, sl.seed),
        ("stone", true, "#cdbfa3", Some(5), [1.5, 1.5], 52)
    );
    let ss = t("stone-slate");
    assert_eq!(
        (ss.ashlar, ss.color.as_str(), ss.mortar.as_deref(), ss.rows, ss.size, ss.seed),
        (true, "#555a60", Some("#3f4246"), Some(6), [1.2, 1.2], 53)
    );
    let tw = t("tile-white");
    assert_eq!(
        (tw.kind.as_str(), tw.color.as_str(), tw.tiles, tw.size, tw.rough, tw.seed),
        ("tile", "#eceae4", Some(4), [1.2, 1.2], Some(0.2), 61)
    );
    let tt = t("tile-terracotta");
    assert_eq!((tt.color.as_str(), tt.grout.as_deref(), tt.tiles, tt.rough, tt.seed), ("#b8653f", Some("#c9bfae"), Some(4), Some(0.6), 62));
    let tg = t("tile-gray");
    assert_eq!(
        (tg.color.as_str(), tg.grout.as_deref(), tg.tiles, tg.rough, tg.seed),
        ("#83868a", Some("#a5a39e"), Some(2), Some(0.35), 63)
    );
    let cc = t("concrete");
    assert_eq!((cc.kind.as_str(), cc.color.as_str(), cc.size, cc.seed), ("concrete", "#b3afa8", [2.0, 2.0], 71));
    let ct = t("concrete-ties");
    assert_eq!((ct.color.as_str(), ct.ties, ct.size, ct.seed), ("#aaa7a1", true, [1.2, 1.2], 72));
    let stw = t("stucco-white");
    assert_eq!((stw.kind.as_str(), stw.color.as_str(), stw.size, stw.seed), ("stucco", "#e7e1d5", [1.0, 1.0], 81));
    let gr = t("grass");
    assert_eq!((gr.kind.as_str(), gr.color.as_str(), gr.size, gr.seed), ("grass", "#5d7f3a", [2.0, 2.0], 91));
    let gv = t("gravel");
    assert_eq!((gv.kind.as_str(), gv.color.as_str(), gv.size, gv.seed), ("gravel", "#9a948a", [1.0, 1.0], 92));
    // gem is a solid with its own index and Abbe number, no texture
    let gem = material("gem-diamond").unwrap();
    assert!(gem.tex.is_none());
    assert_eq!((gem.ior, gem.disp), (Some(2.417), Some(55.0)));
    // material() / isMaterialId() over the library
    assert_eq!(material("brick-red").unwrap().color, "#94503c");
    assert!(material("nope").is_none());
    for id in ["brick-red", "gem-diamond", "glass-tinted", "metal-dark"] {
        assert!(is_material_id(id), "{id}");
    }
    assert!(!is_material_id("nope"));
    // document materials: library ids are never replaced; empty id is kept like the JS Map key
    let calls = Arc::new(AtomicUsize::new(0));
    let c2 = calls.clone();
    let tok = on_materials_changed(Arc::new(move || {
        c2.fetch_add(1, Ordering::SeqCst);
    }));
    let mk = |id: &str, cat: &str, name: &str, color: &str, rough: f64| MaterialEntry {
        id: id.into(),
        cat: cat.into(),
        name: name.into(),
        color: color.into(),
        rough,
        metal: 0.0,
        glass: 0.0,
        tex: None,
        bump: 0.0,
        ior: None,
        disp: None,
        node: false,
        pbr: None,
        mapping: None,
        size: None,
        rev: None,
        layers: None,
    };
    let mut wood = mk("my-wood", "mine", "My Wood", "#123456", 0.4);
    wood.pbr = Some(json!({"base_color": "#123456"}));
    wood.layers = Some(Arc::new(|_size| {
        Some(MaterialLayers {
            base: None,
            data: None,
            emit: None,
            size: [1.0, 2.0],
            rough: true,
            normal: false,
            metal: true,
            opacity: false,
            mapping: 1,
            sharpness: 8.0,
            normal_strength: 0.5,
        })
    }));
    set_document_materials(&[
        mk("brick-red", "brick", "", "#000000", 0.0),
        wood,
        mk("no-layers", "mine", "No Layers", "#abcdef", 0.5),
        mk("", "mine", "", "#ffffff", 0.0),
    ]);
    assert_eq!(calls.load(Ordering::SeqCst), 1, "listener called on set");
    let doc: Vec<(String, String, f64, bool)> =
        document_materials().iter().map(|e| (e.id.clone(), e.color.clone(), e.rough, e.layers.is_some())).collect();
    assert_eq!(
        doc,
        vec![
            ("my-wood".to_string(), "#123456".to_string(), 0.4, true),
            ("no-layers".to_string(), "#abcdef".to_string(), 0.5, false),
            ("".to_string(), "#ffffff".to_string(), 0.0, false),
        ]
    );
    assert_eq!(material("my-wood").unwrap().name, "My Wood");
    assert_eq!(material("brick-red").unwrap().color, "#94503c", "library wins");
    assert!(is_material_id("my-wood") && is_material_id("no-layers") && is_material_id(""));
    // materialLayers: size passes through; null for no layers or library ids
    let l = material_layers("my-wood", 512).unwrap();
    assert_eq!(
        (l.size, l.rough, l.normal, l.metal, l.opacity, l.mapping, l.sharpness, l.normal_strength),
        ([1.0, 2.0], true, false, true, false, 1, 8.0, 0.5)
    );
    assert!(l.base.is_none() && l.data.is_none() && l.emit.is_none());
    assert!(material_layers("no-layers", 512).is_none());
    assert!(material_layers("brick-red", 512).is_none());
    off_materials_changed(tok);
    set_document_materials(&[]);
    assert_eq!(calls.load(Ordering::SeqCst), 1, "unsubscribed listener not called");
    assert!(document_materials().is_empty());
    assert!(!is_material_id("my-wood"));
    assert!(material_layers("my-wood", 512).is_none());
    // decals: stored and listeners told
    let c3 = Arc::new(AtomicUsize::new(0));
    let c4 = c3.clone();
    let _tok2 = on_materials_changed(Arc::new(move || {
        c4.fetch_add(1, Ordering::SeqCst);
    }));
    set_document_decals(&[json!({"name": "d", "x": 1})]);
    assert_eq!(document_decals(), vec![json!({"name": "d", "x": 1})]);
    assert_eq!(c3.load(Ordering::SeqCst), 1);
    // planarUV / planarUVs (JS values)
    assert!(near(planar_uv([1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]), [1.0, 2.0]));
    assert!(near(planar_uv([1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]), [1.0, 2.0]));
    assert!(near(planar_uv([1.0, 2.0, 3.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [2.0, 3.0]));
    assert!(near(planar_uv([1.0, 2.0, 3.0], [1.0, 1.0, 0.0], [0.0, 0.0, 1.0]), [0.7071067811865475, 2.999999999999999]));
    assert!(near(planar_uv([1.0, 2.0, 3.0], [0.3, -0.5, 0.8], [0.0, 0.0, 1.0]), [1.8864844365675977, 2.7371877682671863]));
    assert!(near(planar_uv([1.0, 2.0, 3.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]), [2.0, 1.0]));
    let zero = planar_uv([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
    assert!(zero[0].is_nan() && zero[1].is_nan(), "degenerate normal -> NaN as JS");
    let uvs = planar_uvs(&[1.0, 2.0, 3.0, -4.0, 5.0, 6.0], &[0.0, 0.0, 1.0, 1.0, 1.0, 0.0], [0.0, 0.0, 1.0], [2.0, 0.5]);
    let exp = [0.5_f32, 4.0, 3.1819806, 12.0];
    for (i, (a, b)) in uvs.iter().zip(exp.iter()).enumerate() {
        assert!((a - b).abs() <= 1e-5 * (1.0 + b.abs()), "uvs[{i}]: {a} vs {b}");
    }
}
