//! Oracle from node with app/render/pt-pack.js (appLightParts) and app/render/pt-sky.js / pt-ies.js at modelcraft-v0.14.0:
//! the app sky (gradient, white, physical Preetham, HDRI with/without a picture, night fallback), sun up test, IES
//! profiles by lamp name (valid, bad text, null value), env rotation/exposure and the notes.
use cc_m3d::pt_pack::{Lamp, app_light_parts};
use cc_m3d::pt_sky::Image;
use serde_json::{Value, json};

const IES: &str = "IESNA:LM-63-2002\nTILT=NONE\n1 1000 1 2 1 1 1 0 0 0\n1 1 1\n0 90\n0\n100 50\n";
const ORACLE: &str = r###"{"clear_sun": {"env": {"zen": [0.08970062563056903, 0.1454760770921648, 0.4091173648156054], "hor": [0.6049793836734413, 0.6658006572213909, 0.786958767168039], "gnd": [0.26492169389680154, 0.25507833403384267, 0.22126875423254316], "I": 1, "rotation": 0.5235987755982988, "scale": 2.8284271247461903, "map": null}, "sun": {"dir": [0.3, 0.4, 0.8], "E": [3.0635966641047867, 2.911123692000614, 2.564070868595003]}, "lamps": [["p", "point", null], ["s", "spot", null], ["a", "area", null]], "ies": [], "up": [0, 0, 1], "R": 4, "night": false, "sky": {"zenith": "#2f6cb3", "horizon": "#c4d6e8", "ground": "#8f8a80", "sun": 3.2, "sky": 1.6, "env": 0.45, "tint": "#fff4e5", "skyTint": "#dfeaff"}, "envI": 1, "notes": []}, "white_nosun": {"env": {"zen": [0.9999994999999999, 1.0000024, 1.0000005], "hor": [0.9999994999999999, 1.0000024, 1.0000005], "gnd": [0.8879226739204074, 0.8879252488974493, 0.8879235618435252], "I": 1.2, "rotation": 0, "scale": 1, "map": null}, "sun": null, "lamps": [], "ies": [], "up": [0, 0, 1], "R": 4, "night": false, "sky": {"zenith": "#ffffff", "horizon": "#ffffff", "ground": "#f2f2f2", "sun": 2.6, "sky": 2, "env": 0.7, "tint": "#fffaf2", "skyTint": "#f4f7ff"}, "envI": 1.2, "notes": []}, "overcast_nosun": {"env": {"zen": [0.002818999813561766, 0.0033236904303248307, 0.007389175399419571], "hor": [0.011850888246756643, 0.014259259047196141, 0.026496311548778365], "gnd": [0.0038468690196507603, 0.004010403913114425, 0.004671847112667833], "I": 1, "rotation": 0, "scale": 1, "map": null}, "sun": null, "lamps": [], "ies": [], "up": [0, 0, 1], "R": 4, "night": true, "sky": {"zenith": "#070b16", "horizon": "#18202f", "ground": "#0c0d0f", "sun": 0, "sky": 0.05, "env": 0.06, "tint": "#ffffff", "skyTint": "#8fa3c8"}, "envI": 1, "notes": []}, "physical": {"env": {"zen": [0.08970062563056903, 0.1454760770921648, 0.4091173648156054], "hor": [0.6049793836734413, 0.6658006572213909, 0.786958767168039], "gnd": [0.26492169389680154, 0.25507833403384267, 0.22126875423254316], "I": 1, "rotation": 0, "scale": 1, "map": {"w": 256, "h": 128, "rgb": 1059476587}}, "sun": {"dir": [0.3, 0.4, 0.8], "E": [2.6046125745774846, 2.4137856402456843, 1.877507054916448]}, "lamps": [["p", "point", null]], "ies": [], "up": [0, 0, 1], "R": 4, "night": false, "sky": {"zenith": "#2f6cb3", "horizon": "#c4d6e8", "ground": "#8f8a80", "sun": 3.2, "sky": 1.6, "env": 0.45, "tint": "#fff4e5", "skyTint": "#dfeaff"}, "envI": 1, "notes": []}, "physical_nosun": {"env": {"zen": [0.002818999813561766, 0.0033236904303248307, 0.007389175399419571], "hor": [0.011850888246756643, 0.014259259047196141, 0.026496311548778365], "gnd": [0.0038468690196507603, 0.004010403913114425, 0.004671847112667833], "I": 1, "rotation": 0, "scale": 1, "map": null}, "sun": null, "lamps": [], "ies": [], "up": [0, 0, 1], "R": 4, "night": true, "sky": {"zenith": "#070b16", "horizon": "#18202f", "ground": "#0c0d0f", "sun": 0, "sky": 0.05, "env": 0.06, "tint": "#ffffff", "skyTint": "#8fa3c8"}, "envI": 1, "notes": []}, "hdri_img": {"env": {"zen": [0.08970062563056903, 0.1454760770921648, 0.4091173648156054], "hor": [0.6049793836734413, 0.6658006572213909, 0.786958767168039], "gnd": [0.26492169389680154, 0.25507833403384267, 0.22126875423254316], "I": 1, "rotation": 0, "scale": 1, "map": {"w": 4, "h": 2, "rgb": 4277113955}}, "sun": null, "lamps": [], "ies": [], "up": [0, 0, 1], "R": 4, "night": false, "sky": {"zenith": "#2f6cb3", "horizon": "#c4d6e8", "ground": "#8f8a80", "sun": 3.2, "sky": 1.6, "env": 0.45, "tint": "#fff4e5", "skyTint": "#dfeaff"}, "envI": 1, "notes": []}, "hdri_none": {"env": {"zen": [0.08970062563056903, 0.1454760770921648, 0.4091173648156054], "hor": [0.6049793836734413, 0.6658006572213909, 0.786958767168039], "gnd": [0.26492169389680154, 0.25507833403384267, 0.22126875423254316], "I": 1, "rotation": 0, "scale": 1, "map": null}, "sun": {"dir": [0.3, 0.4, 0.8], "E": [3.0635966641047867, 2.911123692000614, 2.564070868595003]}, "lamps": [], "ies": [], "up": [0, 0, 1], "R": 4, "night": false, "sky": {"zenith": "#2f6cb3", "horizon": "#c4d6e8", "ground": "#8f8a80", "sun": 3.2, "sky": 1.6, "env": 0.45, "tint": "#fff4e5", "skyTint": "#dfeaff"}, "envI": 1, "notes": ["no_hdri"]}, "ies": {"env": {"zen": [0.08970062563056903, 0.1454760770921648, 0.4091173648156054], "hor": [0.6049793836734413, 0.6658006572213909, 0.786958767168039], "gnd": [0.26492169389680154, 0.25507833403384267, 0.22126875423254316], "I": 1, "rotation": 0, "scale": 1, "map": null}, "sun": {"dir": [0.3, 0.4, 0.8], "E": [3.0635966641047867, 2.911123692000614, 2.564070868595003]}, "lamps": [["good", "point", 0], ["other", "point", null]], "ies": [[2048, 3004527621]], "up": [0, 0, 1], "R": 4, "night": false, "sky": {"zenith": "#2f6cb3", "horizon": "#c4d6e8", "ground": "#8f8a80", "sun": 3.2, "sky": 1.6, "env": 0.45, "tint": "#fff4e5", "skyTint": "#dfeaff"}, "envI": 1, "notes": ["ies:not_ies:bad", "ies:bad:nullv"]}, "default_nosun": {"env": {"zen": [0.002818999813561766, 0.0033236904303248307, 0.007389175399419571], "hor": [0.011850888246756643, 0.014259259047196141, 0.026496311548778365], "gnd": [0.0038468690196507603, 0.004010403913114425, 0.004671847112667833], "I": 1, "rotation": 0, "scale": 1, "map": null}, "sun": null, "lamps": [], "ies": [], "up": [0, 0, 1], "R": 4, "night": true, "sky": {"zenith": "#070b16", "horizon": "#18202f", "ground": "#0c0d0f", "sun": 0, "sky": 0.05, "env": 0.06, "tint": "#ffffff", "skyTint": "#8fa3c8"}, "envI": 1, "notes": []}, "default_sun": {"env": {"zen": [0.08970062563056903, 0.1454760770921648, 0.4091173648156054], "hor": [0.6049793836734413, 0.6658006572213909, 0.786958767168039], "gnd": [0.26492169389680154, 0.25507833403384267, 0.22126875423254316], "I": 1, "rotation": 0, "scale": 1, "map": null}, "sun": {"dir": [0, 0, 1], "E": [3.0635966641047867, 2.911123692000614, 2.564070868595003]}, "lamps": [], "ies": [], "up": [0, 0, 1], "R": 4, "night": false, "sky": {"zenith": "#2f6cb3", "horizon": "#c4d6e8", "ground": "#8f8a80", "sun": 3.2, "sky": 1.6, "env": 0.45, "tint": "#fff4e5", "skyTint": "#dfeaff"}, "envI": 1, "notes": []}, "unknown_sky": {"env": {"zen": [0.08970062563056903, 0.1454760770921648, 0.4091173648156054], "hor": [0.6049793836734413, 0.6658006572213909, 0.786958767168039], "gnd": [0.26492169389680154, 0.25507833403384267, 0.22126875423254316], "I": 1, "rotation": 0, "scale": 1, "map": null}, "sun": null, "lamps": [], "ies": [], "up": [0, 1, 0], "R": 4, "night": false, "sky": {"zenith": "#2f6cb3", "horizon": "#c4d6e8", "ground": "#8f8a80", "sun": 3.2, "sky": 1.6, "env": 0.45, "tint": "#fff4e5", "skyTint": "#dfeaff"}, "envI": 1, "notes": []}, "sun_below": {"env": {"zen": [0.08970062563056903, 0.1454760770921648, 0.4091173648156054], "hor": [0.6049793836734413, 0.6658006572213909, 0.786958767168039], "gnd": [0.26492169389680154, 0.25507833403384267, 0.22126875423254316], "I": 1, "rotation": 0, "scale": 1, "map": null}, "sun": null, "lamps": [], "ies": [], "up": [0, 0, 1], "R": 4, "night": false, "sky": {"zenith": "#2f6cb3", "horizon": "#c4d6e8", "ground": "#8f8a80", "sun": 3.2, "sky": 1.6, "env": 0.45, "tint": "#fff4e5", "skyTint": "#dfeaff"}, "envI": 1, "notes": []}, "upsidedown": {"env": {"zen": [0.08970062563056903, 0.1454760770921648, 0.4091173648156054], "hor": [0.6049793836734413, 0.6658006572213909, 0.786958767168039], "gnd": [0.26492169389680154, 0.25507833403384267, 0.22126875423254316], "I": 1, "rotation": 0, "scale": 1, "map": null}, "sun": {"dir": [0, 0, 1], "E": [3.0635966641047867, 2.911123692000614, 2.564070868595003]}, "lamps": [], "ies": [], "up": [0.2672612419124244, 0.5345224838248488, 0.8017837257372733], "R": 4, "night": false, "sky": {"zenith": "#2f6cb3", "horizon": "#c4d6e8", "ground": "#8f8a80", "sun": 3.2, "sky": 1.6, "env": 0.45, "tint": "#fff4e5", "skyTint": "#dfeaff"}, "envI": 1, "notes": []}}"###;

fn lamp(name: &str, kind: &str, p: [f64; 3], size: Option<[f64; 2]>, lumens: f64, dir: Option<[f64; 3]>, angle: f64) -> Lamp {
    Lamp { kind: kind.into(), p, size, color: Some("#ffffff".into()), lumens, dir, angle, ies: None, name: name.into(), on: true }
}
fn lamp_p() -> Lamp {
    lamp("p", "point", [1.0, -1.0, 3.0], Some([0.3, 0.3]), 900.0, Some([0.0, 0.0, -1.0]), 0.0)
}
fn lamp_s() -> Lamp {
    lamp("s", "spot", [-1.0, 1.0, 3.0], Some([0.2, 0.2]), 500.0, Some([0.2, -0.2, -1.0]), 45.0)
}
fn lamp_a() -> Lamp {
    lamp("a", "area", [0.0, 0.0, 3.0], Some([1.0, 0.5]), 400.0, Some([0.0, 0.0, -1.0]), 0.0)
}
fn lamp_good() -> Lamp {
    lamp("good", "point", [0.0, 0.0, 2.0], Some([0.1, 0.1]), 100.0, None, 0.0)
}
fn lamp_other() -> Lamp {
    lamp("other", "point", [0.0, 0.0, 2.0], Some([0.1, 0.1]), 100.0, None, 0.0)
}
fn hdri_image() -> Image {
    let mut data = vec![0.0f64; 32];
    data[0] = 1.0;
    data[3] = 1.0;
    data[5] = 2.0;
    data[11] = 0.5;
    data[17] = 0.0;
    data[23] = 1.5;
    data[29] = 0.25;
    Image { width: 4, height: 2, data }
}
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
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * (1.0 + b.abs())
}
fn near3(a: [f64; 3], b: &Value) -> bool {
    let e = b.as_array().unwrap();
    near(a[0], e[0].as_f64().unwrap()) && near(a[1], e[1].as_f64().unwrap()) && near(a[2], e[2].as_f64().unwrap())
}
fn check(parts: &cc_m3d::pt_pack::AppLightParts, exp: &Value, name: &str) {
    let e = &exp["env"];
    assert!(near3(parts.env.zen, &e["zen"]), "{name} zen");
    assert!(near3(parts.env.hor, &e["hor"]), "{name} hor");
    assert!(near3(parts.env.gnd, &e["gnd"]), "{name} gnd");
    assert!(near(parts.env.i, e["I"].as_f64().unwrap()), "{name} I");
    assert!(near(parts.env.rotation.unwrap(), e["rotation"].as_f64().unwrap()), "{name} rotation");
    assert!(near(parts.env.scale.unwrap(), e["scale"].as_f64().unwrap()), "{name} scale");
    match (&parts.env.map, &e["map"]) {
        (None, Value::Null) => {}
        (Some(m), Value::Object(_)) => {
            assert_eq!(m.w, e["map"]["w"].as_u64().unwrap() as usize, "{name} map w");
            assert_eq!(m.h, e["map"]["h"].as_u64().unwrap() as usize, "{name} map h");
            assert_eq!(u64::from(f32_hash(&m.rgb)), e["map"]["rgb"].as_u64().unwrap(), "{name} map rgb");
        }
        (a, b) => panic!("{name} map presence: {:?} vs {:?}", a.is_some(), b),
    }
    match (&parts.sun, &exp["sun"]) {
        (None, Value::Null) => {}
        (Some(s), Value::Object(_)) => {
            assert!(near3(s.dir, &exp["sun"]["dir"]), "{name} sun dir");
            assert!(near3(s.e, &exp["sun"]["E"]), "{name} sun E");
        }
        (a, b) => panic!("{name} sun presence: {:?} vs {:?}", a.is_some(), b),
    }
    let ls = exp["lamps"].as_array().unwrap();
    assert_eq!(parts.lamps.len(), ls.len(), "{name} lamps");
    for (l, el) in parts.lamps.iter().zip(ls.iter()) {
        let ea = el.as_array().unwrap();
        assert_eq!(l.name, ea[0].as_str().unwrap(), "{name} lamp name");
        assert_eq!(l.kind, ea[1].as_str().unwrap(), "{name} lamp kind");
        match (&l.ies, &ea[2]) {
            (Some(i), Value::Number(n)) => assert!(near(*i, n.as_f64().unwrap()), "{name} lamp ies"),
            (None, Value::Null) => {}
            (a, b) => panic!("{name} lamp ies: {:?} vs {:?}", a, b),
        }
    }
    let ies = exp["ies"].as_array().unwrap();
    assert_eq!(parts.ies.len(), ies.len(), "{name} ies count");
    for (g, eg) in parts.ies.iter().zip(ies.iter()) {
        let ea = eg.as_array().unwrap();
        assert_eq!(g.len(), ea[0].as_u64().unwrap() as usize, "{name} ies len");
        assert_eq!(u64::from(f32_hash(g)), ea[1].as_u64().unwrap(), "{name} ies hash");
    }
    assert!(near3(parts.up, &exp["up"]), "{name} up");
    assert!(near(parts.r, exp["R"].as_f64().unwrap()), "{name} R");
    assert_eq!(parts.night, exp["night"].as_bool().unwrap(), "{name} night");
    let sk = &exp["sky"];
    assert_eq!(
        (
            parts.sky.zenith,
            parts.sky.horizon,
            parts.sky.ground,
            parts.sky.sun,
            parts.sky.sky,
            parts.sky.env,
            parts.sky.tint,
            parts.sky.sky_tint
        ),
        (
            sk["zenith"].as_str().unwrap(),
            sk["horizon"].as_str().unwrap(),
            sk["ground"].as_str().unwrap(),
            sk["sun"].as_f64().unwrap(),
            sk["sky"].as_f64().unwrap(),
            sk["env"].as_f64().unwrap(),
            sk["tint"].as_str().unwrap(),
            sk["skyTint"].as_str().unwrap()
        ),
        "{name} sky"
    );
    assert!(near(parts.env_i, exp["envI"].as_f64().unwrap()), "{name} envI");
    let notes: Vec<String> = parts.notes.clone();
    let enotes: Vec<String> = exp["notes"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    assert_eq!(notes, enotes, "{name} notes");
}

#[test]
fn pt_pack_lights_oracle() {
    let all: Value = serde_json::from_str(ORACLE).unwrap();
    {
        let settings: Option<&Value> = Some(&json!({"sky": "clear", "envRotation": 30, "envExposure": 1.5}));
        let hdri_v: Option<Image> = None;
        let parts =
            app_light_parts(Some([0.0, 0.0, 1.0]), Some([0.3, 0.4, 0.8]), &[lamp_p(), lamp_s(), lamp_a()], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["clear_sun"], "clear_sun");
    }
    {
        let settings: Option<&Value> = Some(&json!({"sky": "white"}));
        let hdri_v: Option<Image> = None;
        let parts = app_light_parts(Some([0.0, 0.0, 1.0]), None, &[], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["white_nosun"], "white_nosun");
    }
    {
        let settings: Option<&Value> = Some(&json!({"sky": "overcast"}));
        let hdri_v: Option<Image> = None;
        let parts = app_light_parts(Some([0.0, 0.0, 1.0]), None, &[], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["overcast_nosun"], "overcast_nosun");
    }
    {
        let settings: Option<&Value> = Some(&json!({"sky": "physical", "turbidity": 5}));
        let hdri_v: Option<Image> = None;
        let parts = app_light_parts(Some([0.0, 0.0, 1.0]), Some([0.3, 0.4, 0.8]), &[lamp_p()], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["physical"], "physical");
    }
    {
        let settings: Option<&Value> = Some(&json!({"sky": "physical"}));
        let hdri_v: Option<Image> = None;
        let parts = app_light_parts(Some([0.0, 0.0, 1.0]), None, &[], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["physical_nosun"], "physical_nosun");
    }
    {
        let settings: Option<&Value> = Some(&json!({"sky": "hdri"}));
        let hdri_v: Option<Image> = Some(hdri_image());
        let parts = app_light_parts(Some([0.0, 0.0, 1.0]), Some([0.3, 0.4, 0.8]), &[], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["hdri_img"], "hdri_img");
    }
    {
        let settings: Option<&Value> = Some(&json!({"sky": "hdri"}));
        let hdri_v: Option<Image> = None;
        let parts = app_light_parts(Some([0.0, 0.0, 1.0]), Some([0.3, 0.4, 0.8]), &[], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["hdri_none"], "hdri_none");
    }
    {
        let settings: Option<&Value> = Some(
            &json!({"sky": "clear", "ies": {"good": {"file": "g.ies", "text": IES}, "bad": {"file": "b.ies", "text": "nope"}, "nullv": null}}),
        );
        let hdri_v: Option<Image> = None;
        let parts =
            app_light_parts(Some([0.0, 0.0, 1.0]), Some([0.3, 0.4, 0.8]), &[lamp_good(), lamp_other()], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["ies"], "ies");
    }
    {
        let settings: Option<&Value> = None;
        let hdri_v: Option<Image> = None;
        let parts = app_light_parts(Some([0.0, 0.0, 1.0]), None, &[], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["default_nosun"], "default_nosun");
    }
    {
        let settings: Option<&Value> = None;
        let hdri_v: Option<Image> = None;
        let parts = app_light_parts(Some([0.0, 0.0, 1.0]), Some([0.0, 0.0, 1.0]), &[], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["default_sun"], "default_sun");
    }
    {
        let settings: Option<&Value> = Some(&json!({"sky": "nope", "envRotation": 0, "envExposure": 0}));
        let hdri_v: Option<Image> = None;
        let parts = app_light_parts(Some([0.0, 1.0, 0.0]), Some([0.0, 0.0, 1.0]), &[], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["unknown_sky"], "unknown_sky");
    }
    {
        let settings: Option<&Value> = Some(&json!({"sky": "clear"}));
        let hdri_v: Option<Image> = None;
        let parts = app_light_parts(Some([0.0, 0.0, 1.0]), Some([0.0, 0.0, -1.0]), &[], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["sun_below"], "sun_below");
    }
    {
        let settings: Option<&Value> = Some(&json!({"sky": "clear"}));
        let hdri_v: Option<Image> = None;
        let parts = app_light_parts(Some([1.0, 2.0, 3.0]), Some([0.0, 0.0, 1.0]), &[], settings, 4.0, hdri_v.as_ref());
        check(&parts, &all["upsidedown"], "upsidedown");
    }
}
