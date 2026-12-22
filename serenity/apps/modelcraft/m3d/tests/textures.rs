//! Oracle from node with app/render/textures.js and app/render/materials.js at modelcraft-v0.14.0: rng, fbm/fbm2,
//! every library texture at 16 px (albedo/height/rough FNV hashes), ten at the default 256 px, pixel values, synthetic
//! specs overriding options, size clamping, unknown kind and the real-shape aspect.
use cc_m3d::materials::materials;
use cc_m3d::textures::{TexInput, fbm, fbm_gain, fbm2, fbm2_gain, hash2, make_texture, rng};
use std::collections::HashMap;

fn hash(bytes: &[u8]) -> u32 {
    let mut h: u32 = 2166136261;
    for &b in bytes {
        h = (h ^ u32::from(b)).wrapping_mul(16777619);
    }
    h
}
fn f32_hash(v: &[f32]) -> u32 {
    let mut b = Vec::with_capacity(v.len() * 4);
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    hash(&b)
}
fn hashes(t: &cc_m3d::textures::Texture) -> (usize, usize, u32, u32, u32) {
    (t.w, t.h, hash(&t.albedo), f32_hash(&t.height), f32_hash(&t.rough))
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-15 * (1.0 + b.abs())
}

#[test]
fn textures_oracle() {
    // rng(11) first six outputs
    let mut r = rng(11);
    let rng_exp = [0.5115870486479253, 0.5299464082345366, 0.6081185641232878, 0.5901576359756291, 0.8507766961120069, 0.5380222974345088];
    for (i, e) in rng_exp.iter().enumerate() {
        let v = r();
        assert!(near(v, *e), "rng[{i}]: {v} vs {e}");
    }
    // fbm / fbm2 (default gain 0.5)
    assert!(near(fbm(0.1, 0.2, 16.0, 4, 11.0), 0.5037968436449082));
    assert!(near(fbm(0.57, 0.83, 4.0, 6, 71.0), 0.473115438452425));
    assert!(near(fbm2(0.3, 0.7, 2.0, 32.0, 3, 41.0), 0.5318171598426739));
    assert!(near(fbm2(0.9, 0.1, 120.0, 32.0, 3, 91.0), 0.1710046505768383));
    assert_eq!(hash2(3.0, 4.0, 5.0), hash2(3.0, 4.0, 5.0));
    let _ = (fbm_gain(0.1, 0.2, 16.0, 4, 11.0, 0.5), fbm2_gain(0.3, 0.7, 2.0, 32.0, 3, 41.0, 0.5));
    // every library texture at 16 px: [id, w, h, albedo, height, rough]
    let exp16: &[(&str, usize, usize, u32, u32, u32)] = &[
        ("brick-red", 16, 11, 3096440977, 2652373835, 3009183877),
        ("brick-brown", 16, 11, 2362043869, 1844841480, 3009183877),
        ("brick-buff", 16, 11, 1220382234, 2886588148, 3009183877),
        ("brick-painted", 16, 11, 1778152895, 100337841, 3009183877),
        ("block-gray", 16, 16, 2046862463, 1872140620, 2068342725),
        ("siding-white", 16, 16, 1409109462, 726008261, 3378701765),
        ("siding-gray", 16, 16, 4092358985, 726008261, 3378701765),
        ("siding-blue", 16, 16, 1657690594, 726008261, 3378701765),
        ("siding-cedar", 16, 16, 784587878, 726008261, 3378701765),
        ("shingles-gray", 16, 9, 1895276075, 177201616, 3207259077),
        ("shingles-brown", 16, 9, 4147783829, 578431817, 3207259077),
        ("shingles-cedar", 16, 9, 4121974146, 1242075821, 3207259077),
        ("roof-metal", 16, 16, 960472551, 1186399685, 3077233605),
        ("tile-roof", 16, 16, 2218896525, 3911822100, 3192688069),
        ("wood-oak", 16, 6, 2088840599, 1635148013, 3190967216),
        ("wood-walnut", 16, 6, 3736394887, 1105299911, 251294176),
        ("wood-pine", 16, 6, 224065419, 4069719283, 3010915965),
        ("wood-deck", 16, 4, 1133355270, 685283612, 2475335566),
        ("stone-field", 16, 16, 2584452927, 3865855108, 1021086696),
        ("stone-limestone", 16, 16, 3177089436, 3347406203, 2978333125),
        ("stone-slate", 16, 16, 3581711672, 4062753900, 914134293),
        ("tile-white", 16, 16, 2857302350, 4154385861, 4066565061),
        ("tile-terracotta", 16, 16, 3310321117, 4154385861, 1773430725),
        ("tile-gray", 16, 16, 1454068072, 4154385861, 4274254277),
        ("concrete", 16, 16, 3013175156, 1207840429, 2068342725),
        ("concrete-ties", 16, 16, 1223754129, 658568583, 2068342725),
        ("stucco-white", 16, 16, 2505877433, 3914351818, 2157247941),
        ("stucco-sand", 16, 16, 3154512635, 1414828364, 2157247941),
        ("grass", 16, 16, 924259021, 3707813868, 1729199557),
        ("gravel", 16, 16, 654935319, 2658751865, 3766734161),
    ];
    let lib = materials();
    let by_id: HashMap<&str, TexInput> =
        lib.iter().filter_map(|m| m.tex.as_ref().map(|t| (m.id.as_str(), TexInput::from_lib(t)))).collect();
    for (id, w, h, ah, hh, rh) in exp16 {
        let t = make_texture(&by_id[id], 16).unwrap();
        assert_eq!(hashes(&t), (*w, *h, *ah, *hh, *rh), "texture {id}");
    }
    // pixels of brick-red at 16 (first four RGBA pixels, first heights and roughnesses)
    let br = make_texture(&by_id["brick-red"], 16).unwrap();
    assert_eq!(&br.albedo[0..16], &[157, 74, 53, 255, 153, 73, 52, 255, 158, 75, 54, 255, 125, 59, 42, 255]);
    assert_eq!(&br.height[0..4], &[0.9095743894577026_f32, 0.8837847113609314, 0.9204062819480896, 0.903560221195221]);
    assert_eq!(&br.rough[0..4], &[0.8500000238418579_f32; 4]);
    // default size 256 for ten library textures: id, w, h, albedo, height, rough
    let exp256: &[(&str, usize, usize, u32, u32, u32)] = &[
        ("brick-red", 256, 171, 4094294130, 3570432765, 4270499205),
        ("wood-pine", 256, 90, 1976305404, 1082212340, 1458622441),
        ("stone-slate", 256, 256, 3020525517, 3394901306, 4139864853),
        ("tile-terracotta", 256, 256, 199832014, 1142254917, 2667282501),
        ("concrete-ties", 256, 256, 2708330054, 903913020, 3706101189),
        ("siding-cedar", 256, 256, 1248104769, 3072581061, 1797561797),
        ("shingles-cedar", 256, 142, 1609525174, 1097827697, 1964901829),
        ("roof-metal", 256, 256, 2321865060, 185421253, 180547013),
        ("grass", 256, 256, 1575602723, 244089596, 1979489733),
        ("gravel", 256, 256, 3980206012, 3726926573, 2341785405),
    ];
    for (id, w, h, ah, hh, rh) in exp256 {
        let t = make_texture(&by_id[id], 256).unwrap();
        assert_eq!(hashes(&t), (*w, *h, *ah, *hh, *rh), "texture 256 {id}");
    }
    // synthetic specs overriding options at 12 px: kind, w, h, albedo, height, rough
    let specs: Vec<(TexInput, (usize, usize, u32, u32, u32))> = vec![
        (
            TexInput {
                kind: "brick".into(),
                color: "#804020".into(),
                mortar: Some("#cccccc".into()),
                size: Some([1.0, 1.0]),
                seed: 5.0,
                cols: Some(3.0),
                rows: Some(5.0),
                joint: Some(0.02),
                ..Default::default()
            },
            (16, 16, 58603638, 2848802401, 659043333),
        ),
        (
            TexInput {
                kind: "planks".into(),
                color: "#aa8866".into(),
                dark: Some("#221100".into()),
                size: Some([1.0, 2.0]),
                seed: 6.0,
                boards: Some(3.0),
                figure: Some(0.2),
                rough: Some(0.9),
                ..Default::default()
            },
            (16, 32, 142539031, 324545405, 3556956319),
        ),
        (
            TexInput {
                kind: "stone".into(),
                color: "#888888".into(),
                mortar: Some("#333333".into()),
                size: Some([1.0, 1.0]),
                seed: 7.0,
                cells: Some(4.0),
                joint: Some(0.2),
                ..Default::default()
            },
            (16, 16, 4183390416, 2277618282, 2233054921),
        ),
        (
            TexInput {
                kind: "tile".into(),
                color: "#4488aa".into(),
                grout: Some("#111111".into()),
                size: Some([1.0, 1.0]),
                seed: 8.0,
                tiles: Some(3.0),
                joint: Some(0.1),
                rough: Some(0.7),
                ..Default::default()
            },
            (16, 16, 3211569037, 2938467837, 1957140165),
        ),
        (
            TexInput {
                kind: "seam".into(),
                color: "#556677".into(),
                size: Some([1.0, 1.0]),
                seed: 9.0,
                panels: Some(2.0),
                ..Default::default()
            },
            (16, 16, 464340136, 1186399685, 3077233605),
        ),
        (
            TexInput {
                kind: "grass".into(),
                color: "#336633".into(),
                dry: Some("#aaaa55".into()),
                size: Some([1.0, 1.0]),
                seed: 10.0,
                ..Default::default()
            },
            (16, 16, 2952806816, 2721021106, 1729199557),
        ),
        (
            TexInput { kind: "stucco".into(), color: "#ddccbb".into(), size: Some([1.0, 1.0]), seed: 12.0, ..Default::default() },
            (16, 16, 4205400864, 185391665, 2157247941),
        ),
        (
            TexInput {
                kind: "concrete".into(),
                color: "#999999".into(),
                size: Some([1.0, 1.0]),
                seed: 13.0,
                ties: true,
                ..Default::default()
            },
            (16, 16, 1184308543, 1924455352, 2068342725),
        ),
        (
            TexInput {
                kind: "block".into(),
                color: "#a0a0a0".into(),
                mortar: Some("#606060".into()),
                size: Some([1.0, 1.0]),
                seed: 14.0,
                ..Default::default()
            },
            (16, 16, 2924956452, 1029280107, 2068342725),
        ),
        (
            TexInput {
                kind: "siding".into(),
                color: "#778899".into(),
                size: Some([1.0, 1.0]),
                seed: 15.0,
                boards: Some(4.0),
                grain: true,
                rough: Some(0.3),
                ..Default::default()
            },
            (16, 16, 422088732, 1174182597, 4048141253),
        ),
        (
            TexInput {
                kind: "shingles".into(),
                color: "#665544".into(),
                size: Some([1.0, 1.0]),
                seed: 16.0,
                rows: Some(3.0),
                tabs: Some(4.0),
                ..Default::default()
            },
            (16, 16, 1330879236, 1487662125, 1337232837),
        ),
        (
            TexInput { kind: "gravel".into(), color: "#777777".into(), size: Some([1.0, 1.0]), seed: 17.0, ..Default::default() },
            (16, 16, 236274051, 1145909930, 3975634652),
        ),
    ];
    for (sp, exp) in &specs {
        let t = make_texture(sp, 12).unwrap();
        assert_eq!(hashes(&t), *exp, "synthetic {}", sp.kind);
    }
    // size clamping: 1 -> 16, 5000 -> 1024; default size 256; unknown kind; real-shape aspect
    let stucco = TexInput { kind: "stucco".into(), color: "#ddccbb".into(), size: Some([1.0, 1.0]), seed: 12.0, ..Default::default() };
    let c1 = make_texture(&stucco, 1).unwrap();
    assert_eq!((c1.w, c1.h, hash(&c1.albedo)), (16, 16, 4205400864));
    let c2 = make_texture(&stucco, 5000).unwrap();
    assert_eq!((c2.w, c2.h, hash(&c2.albedo)), (1024, 1024, 480432606));
    let c0 = make_texture(&stucco, 256).unwrap();
    assert_eq!((c0.w, c0.h), (256, 256));
    let err = make_texture(&TexInput { kind: "nope".into(), ..Default::default() }, 8);
    assert_eq!(err.unwrap_err(), "unknown texture kind");
    let a1 = make_texture(
        &TexInput { kind: "stucco".into(), color: "#ddccbb".into(), size: Some([1.0, 2.0]), seed: 3.0, ..Default::default() },
        100,
    )
    .unwrap();
    assert_eq!((a1.w, a1.h), (100, 200));
    // a zero seed is kept (??, not ||); missing seed is 1
    let z = TexInput { kind: "stucco".into(), color: "#ddccbb".into(), seed: 0.0, ..Default::default() };
    let z1 = make_texture(&z, 16).unwrap();
    let d = TexInput { kind: "stucco".into(), color: "#ddccbb".into(), ..Default::default() };
    let d1 = make_texture(&d, 16).unwrap();
    assert_ne!(hash(&z1.albedo), hash(&d1.albedo));
    // a spec without size is square (aspect 1)
    assert_eq!((d1.w, d1.h), (16, 16));
}
