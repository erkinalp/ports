//! Oracle from node with app/render/looks.js at modelcraft-v0.14.0: the sky/look/dispersion tables, parseDispersion,
//! colorKey, lookFor, lampCandela/lampAt, halton, hemisphere, sunDisc, sizeFor, basis and farPlane.
use cc_m3d::looks::*;
use serde_json::json;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * (1.0 + b.abs())
}
fn near3(a: [f64; 3], b: [f64; 3]) -> bool {
    near(a[0], b[0]) && near(a[1], b[1]) && near(a[2], b[2])
}

#[test]
fn looks_oracle() {
    // SKIES table (six skies, exact colours and intensities)
    let exp: [(&str, &str, &str, &str, f64, f64, f64, &str, &str, bool, bool, bool); 6] = [
        ("clear", "#2f6cb3", "#c4d6e8", "#8f8a80", 3.2, 1.6, 0.45, "#fff4e5", "#dfeaff", false, false, false),
        ("overcast", "#b9c0c8", "#dfe2e5", "#8a8781", 0.35, 3.0, 0.8, "#f4f2ee", "#eef0f3", false, false, false),
        ("dusk", "#3d4f78", "#e9b48a", "#5d5650", 2.2, 0.9, 0.35, "#ffb877", "#b9c4e6", false, false, false),
        ("white", "#ffffff", "#ffffff", "#f2f2f2", 2.6, 2.0, 0.7, "#fffaf2", "#f4f7ff", true, false, false),
        ("physical", "#2f6cb3", "#c4d6e8", "#8f8a80", 3.2, 1.6, 0.45, "#fff4e5", "#dfeaff", false, true, false),
        ("hdri", "#2f6cb3", "#c4d6e8", "#8f8a80", 3.2, 1.6, 0.45, "#fff4e5", "#dfeaff", false, false, true),
    ];
    assert_eq!(SKY_KEYS.to_vec(), exp.iter().map(|e| e.0).collect::<Vec<_>>());
    for (k, zen, hor, gnd, sun, sky_i, env, tint, stint, plain, phys, hdri) in exp {
        let s = sky(k).unwrap_or_else(|| panic!("sky {k}"));
        assert_eq!(
            (s.zenith, s.horizon, s.ground, s.sun, s.sky, s.env, s.tint, s.sky_tint, s.plain, s.physical, s.hdri),
            (zen, hor, gnd, sun, sky_i, env, tint, stint, plain, phys, hdri),
            "sky {k}"
        );
    }
    assert!(sky("nope").is_none());
    assert_eq!(
        (NIGHT.zenith, NIGHT.horizon, NIGHT.ground, NIGHT.sun, NIGHT.sky, NIGHT.env, NIGHT.tint, NIGHT.sky_tint),
        ("#070b16", "#18202f", "#0c0d0f", 0.0, 0.05, 0.06, "#ffffff", "#8fa3c8")
    );
    // LOOKS table
    let exp_l: [(&str, f64, f64, f64); 7] = [
        ("matte", 0.78, 0.0, 0.0),
        ("satin", 0.5, 0.0, 0.0),
        ("glossy", 0.18, 0.0, 0.0),
        ("metal", 0.32, 1.0, 0.0),
        ("chrome", 0.04, 1.0, 0.0),
        ("glass", 0.04, 0.0, 0.82),
        ("frosted", 0.45, 0.0, 0.55),
    ];
    assert_eq!(LOOK_KEYS.to_vec(), exp_l.iter().map(|e| e.0).collect::<Vec<_>>());
    for (k, rough, metal, glass) in exp_l {
        let l = look(k).unwrap_or_else(|| panic!("look {k}"));
        assert_eq!((l.rough, l.metal, l.glass), (rough, metal, glass), "look {k}");
    }
    assert!(look("nope").is_none());
    // dispersion table
    assert_eq!(DISP_KEYS.to_vec(), vec!["none", "glass", "crystal", "diamond", "own"]);
    assert_eq!((ABBE_MIN, ABBE_MAX), (10.0, 100.0));
    let d = dispersion("glass").unwrap();
    assert_eq!((d.abbe, d.ior), (59.0, 1.52));
    let d = dispersion("crystal").unwrap();
    assert_eq!((d.abbe, d.ior), (36.0, 1.55));
    let d = dispersion("diamond").unwrap();
    assert_eq!((d.abbe, d.ior), (55.0, 2.417));
    assert!(dispersion("none").is_none());
    // constants
    assert_eq!((MAX_SIDE, LIGHT_SCALE, SHADOW_LAMPS), (4096.0, 0.02, 4));
    assert_eq!((quality("draft"), quality("good"), quality("best"), quality("x")), (Some(16), Some(64), Some(256), None));
    assert_eq!(size_def("view"), Some((0, 0, 1)));
    assert_eq!(size_def("view2"), Some((0, 0, 2)));
    assert_eq!(size_def("hd"), Some((1920, 1080, 0)));
    assert_eq!(size_def("uhd"), Some((3840, 2160, 0)));
    assert_eq!(size_def("square"), Some((2048, 2048, 0)));
    assert_eq!(size_def("x"), None);
    assert_eq!(MODES.to_vec(), vec!["fast", "hq"]);
    assert_eq!(MINUTES.to_vec(), vec![0, 1, 5, 15, 60]);
    assert_eq!(VOLUME_KINDS.to_vec(), vec!["cloud", "plume", "file"]);
    assert_eq!(VOLUME_RES.to_vec(), vec![24, 32, 48, 64, 96]);
    assert_eq!(CAM_FSTOPS.to_vec(), vec![1.4, 2.0, 2.8, 4.0, 5.6, 8.0, 11.0, 16.0, 22.0]);
    assert_eq!(CAM_ISOS.to_vec(), vec![50.0, 100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0]);
    assert_eq!(CAM_SHUTTERS.len(), 18);
    assert_eq!((CAM_SHUTTERS[0], CAM_SHUTTERS[17]), (1.0 / 4000.0, 30.0));
    assert_eq!(CAM_BLADES.to_vec(), vec![0, 5, 6, 7, 8, 9]);
    assert_eq!(PROJECTIONS.to_vec(), vec!["normal", "equirect", "stereo", "cube"]);
    assert_eq!((IES_MAX_TEXT, IES_MAX_LAMPS), (262144, 32));
    // parseDispersion
    for (v, kind, abbe, ior) in [
        (Some("glass"), Some("glass"), Some(59.0), Some(1.52)),
        (Some("crystal"), Some("crystal"), Some(36.0), Some(1.55)),
        (Some("diamond"), Some("diamond"), Some(55.0), Some(2.417)),
        (Some("own:59"), Some("own"), Some(59.0), None),
        (Some("own:9.5"), None, None, None),
        (Some("own:100"), Some("own"), Some(100.0), None),
        (Some("own:101"), None, None, None),
        (Some("none"), None, None, None),
        (Some("own:abc"), None, None, None),
        (Some("own:55.25"), Some("own"), Some(55.25), None),
        (None, None, None, None),
    ] {
        let p = parse_dispersion(v);
        match p {
            Some(p) => {
                assert_eq!((Some(p.kind.as_str()), Some(p.abbe), p.ior), (kind, abbe, ior), "parse {v:?}");
            }
            None => assert_eq!((kind, abbe), (None, None), "parse {v:?}"),
        }
    }
    // colorKey
    assert_eq!(color_key(Some("#ABC")).as_deref(), Some("#aabbcc"));
    assert_eq!(color_key(Some(" #A1B2C3 ")).as_deref(), Some("#a1b2c3"));
    assert_eq!(color_key(Some("#abcd")), None);
    assert_eq!(color_key(Some("#gggggg")), None);
    assert_eq!(color_key(Some("red")), None);
    assert_eq!(color_key(None), None);
    // lookFor
    let s1 = json!({"looks": {"#ff0000": "glossy"}, "disp": {"#ff0000": "diamond"}});
    let o = look_for("#ff0000", Some(&s1), "#e6e3dc", None);
    assert_eq!(
        (o.color.as_str(), o.rough, o.metal, o.glass, o.look.as_str(), o.dispersion, o.ior),
        ("#ff0000", 0.18, 0.0, 0.0, "glossy", None, None)
    );
    let s2 = json!({"looks": {}, "disp": {"default": "own:45"}});
    let o = look_for("default", Some(&s2), "#123456", Some("glass"));
    assert_eq!(
        (o.color.as_str(), o.rough, o.metal, o.glass, o.look.as_str(), o.dispersion, o.ior),
        ("#123456", 0.04, 0.0, 0.82, "glass", Some(45.0), None)
    );
    let s3 = json!({"looks": {}, "disp": {}});
    let o = look_for("default", Some(&s3), "#123456", Some("glass"));
    assert_eq!((o.color.as_str(), o.look.as_str(), o.dispersion, o.ior), ("#123456", "glass", None, None));
    let s4 = json!({"looks": {"#00ff00": "nope"}});
    let o = look_for("#00ff00", Some(&s4), "#e6e3dc", Some("satin"));
    assert_eq!((o.color.as_str(), o.rough, o.metal, o.glass, o.look.as_str()), ("#00ff00", 0.78, 0.0, 0.0, "nope"));
    let o = look_for("#00ff00", None, "#e6e3dc", Some("nope"));
    assert_eq!((o.color.as_str(), o.rough, o.look.as_str()), ("#00ff00", 0.78, "matte"));
    let s5 = json!({"looks": {"default": "metal"}});
    let o = look_for("default", Some(&s5), "#e6e3dc", None);
    assert_eq!((o.color.as_str(), o.rough, o.metal, o.glass, o.look.as_str()), ("#e6e3dc", 0.32, 1.0, 0.0, "metal"));
    let s6 = json!({"looks": {"#00ff00": "frosted"}, "disp": {"#00ff00": "own:20"}});
    let o = look_for("#00ff00", Some(&s6), "#e6e3dc", None);
    assert_eq!((o.rough, o.glass, o.look.as_str(), o.dispersion, o.ior), (0.45, 0.55, "frosted", Some(20.0), None));
    assert!(near(lamp_candela("point", 900.0), 1.432394487827058));
    assert!(near(lamp_candela("spot", 500.0), 0.7957747154594768));
    assert!(near(lamp_candela("area", 400.0), 2.5464790894703255));
    // lampAt
    let a0 = lamp_at("area", [0.0, 0.0, 3.0], Some(&[1.0, 0.5]), [0.0, 0.0, 1.0], 0);
    assert!(near3(a0, [0.2236842105263158, -0.4411764705882353, 3.0]), "{a0:?}");
    let a7 = lamp_at("area", [0.0, 0.0, 3.0], Some(&[1.0, 0.5]), [0.0, 0.0, 1.0], 7);
    assert!(near3(a7, [0.03947368421052633, -0.02941176470588236, 3.0]), "{a7:?}");
    let p0 = lamp_at("point", [1.0, -1.0, 3.0], Some(&[0.3]), [0.0, 0.0, 1.0], 0);
    assert!(near3(p0, [1.0234763336243957, -0.9919405644868483, 2.9534602208492258]), "{p0:?}");
    let p7 = lamp_at("point", [1.0, -1.0, 3.0], Some(&[0.3]), [0.0, 0.0, 1.0], 7);
    assert!(near3(p7, [0.9073848188385464, -0.9498791703914075, 2.99379469611323]), "{p7:?}");
    let pd = lamp_at("point", [1.0, -1.0, 3.0], None, [0.0, 0.0, 1.0], 3);
    assert!(near3(pd, [1.0034874437227652, -0.9862283961806747, 2.991134724674123]), "{pd:?}");
    // halton
    for (i, b, e) in
        [(0, 2.0, 0.0), (1, 2.0, 0.5), (5, 11.0, 0.4545454545454546), (13, 17.0, 0.7647058823529411), (100, 23.0, 0.3553875236294896)]
    {
        assert!(near(halton(i, b), e), "halton({i},{b})");
    }
    assert!(near3(hemisphere(0, [0.0, 0.0, 1.0]), [-0.14011930845936005, 0.2669750368591821, 0.9534625892455925]));
    assert!(near3(hemisphere(5, [0.0, 0.0, 1.0]), [-0.17674633159118958, -0.7170880557669349, 0.6741998624632421]));
    assert!(near3(hemisphere(3, [1.0, 1.0, 0.0]), [0.4128720429364284, 0.715280106699104, -0.5638360090682559]));
    assert!(near3(sun_disc([0.3, 0.4, 0.8], 0, 1.5), [0.32847650143971757, 0.4258003327640112, 0.8430879340970197]));
    assert!(near3(sun_disc([0.3, 0.4, 0.8], 5, 5.0), [0.3220324831696797, 0.3848790052247574, 0.8649642947086148]));
    assert!(near3(sun_disc([0.0, 1.0, 0.0], 7, 1.5), [0.01085728761185735, 0.9997806473981633, -0.01791023154017484]));
    // sizeFor
    assert_eq!(size_for(Some(&json!({"size": "view2", "mode": "fast"})), 800.0, 600.0), (1600, 1200));
    assert_eq!(size_for(Some(&json!({"size": "view", "mode": "fast"})), 800.0, 600.0), (800, 600));
    assert_eq!(size_for(Some(&json!({"size": "hd", "mode": "fast"})), 800.0, 600.0), (1920, 1080));
    assert_eq!(size_for(Some(&json!({"size": "view2", "mode": "hq", "projection": "equirect"})), 800.0, 600.0), (1600, 800));
    assert_eq!(size_for(Some(&json!({"size": "view2", "mode": "hq", "projection": "stereo"})), 800.0, 600.0), (1600, 1600));
    assert_eq!(size_for(Some(&json!({"size": "view2", "mode": "hq", "projection": "cube"})), 800.0, 600.0), (1600, 1067));
    assert_eq!(size_for(Some(&json!({"size": "view2"})), 5000.0, 10.0), (4096, 8));
    assert_eq!(size_for(Some(&json!({"size": "view2", "mode": "hq", "projection": "equirect"})), 4096.0, 100.0), (4096, 2048));
    // basis and farPlane (the shared implementations)
    let (u, e1, e2) = basis([0.0, 0.0, 1.0]);
    assert_eq!((u, e1, e2), ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]));
    let (u, e1, e2) = basis([0.0, 1.0, 0.0]);
    assert_eq!((u, e1, e2), ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]));
    let (u, e1, e2) = basis([1.0, 2.0, 3.0]);
    assert!(near3(u, [0.2672612419124244, 0.5345224838248488, 0.8017837257372733]));
    assert!(near3(e1, [0.8944271909999159, -0.4472135954999579, 0.0]));
    assert!(near3(e2, [0.35856858280031817, 0.7171371656006363, -0.5976143046671968]));
    let fp = far_plane(
        &[0.9, 0.0, 0.0, 0.0, 0.0, 1.2, 0.0, 0.0, 0.0, 0.0, -1.002002002002002, -1.0, 0.0, 0.0, -0.20020020020020018, 0.0],
        1000.0,
    );
    let fe = [0.9, 0.0, 0.0, 0.0, 0.0, 1.2, 0.0, 0.0, 0.0, 0.0, -1.0002000200020003, -1.0, 0.0, 0.0, -0.20002000200019998, 0.0];
    for (a, b) in fp.iter().zip(fe.iter()) {
        assert!(near(*a, *b));
    }
    let fp = far_plane(&[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -0.002, -0.0, 0.0, 0.0, -0.2002, 1.0], 500.0);
    let fe = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -0.002, 0.0, 0.0, 0.0, -0.20020000000000004, 1.0];
    for (a, b) in fp.iter().zip(fe.iter()) {
        assert!(near(*a, *b));
    }
}
