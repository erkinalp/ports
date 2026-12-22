//! gear.js — 0.13 MW.18: the Gear feature's data (0.14 MW.356 adds bevel / crown / worm / wheel, the cycloidal tooth
//! form and Pair; 0.14 MW.461 adds the bore shape). The tooth maths is gear-math.js, the solid gear-mesh.js (open).

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::re;
use crate::readers::{self as rd, Ctx};
use serde_json::Value;

pub const GEAR_KINDS: [&str; 10] = ["spur", "helical", "herringbone", "ring", "rack", "face", "bevel", "crown", "worm", "wheel"];
pub const GEAR_OPS: [&str; 4] = ["add", "cut", "intersect", "new"];
pub const GEAR_HANDS: [&str; 2] = ["right", "left"];
pub const FORM_KINDS: [&str; 4] = ["spur", "helical", "herringbone", "rack"];
pub const PAIR_KINDS: [&str; 5] = ["spur", "helical", "bevel", "worm", "wheel"];
pub const BORE_SHAPES: [&str; 3] = ["round", "d", "dd"];

const SPUR: [&str; 11] = ["module", "teeth", "pressure", "width", "bore", "boreShape", "flat", "boreClear", "backlash", "form", "roll"];
const HELICAL: [&str; 13] =
    ["module", "teeth", "pressure", "width", "bore", "boreShape", "flat", "boreClear", "backlash", "helix", "hand", "form", "roll"];
const HERRINGBONE: [&str; 12] =
    ["module", "teeth", "pressure", "width", "bore", "boreShape", "flat", "boreClear", "backlash", "helix", "form", "roll"];
const RING: [&str; 6] = ["module", "teeth", "pressure", "width", "rim", "backlash"];
const RACK: [&str; 8] = ["module", "teeth", "pressure", "width", "rim", "backlash", "form", "roll"];
const FACE: [&str; 12] =
    ["teeth", "outer", "inner", "tooth", "crest", "rootflat", "base", "clearance", "bore", "boreShape", "flat", "boreClear"];
const BEVEL: [&str; 10] = ["module", "teeth", "pressure", "width", "shaft", "bore", "boreShape", "flat", "boreClear", "backlash"];
const CROWN: [&str; 10] = ["module", "teeth", "pressure", "width", "base", "bore", "boreShape", "flat", "boreClear", "backlash"];
const WORM: [&str; 11] = ["module", "starts", "wormDia", "pressure", "width", "bore", "boreShape", "flat", "boreClear", "backlash", "hand"];
const WHEEL13: [&str; 13] =
    ["module", "teeth", "starts", "wormDia", "pressure", "width", "bore", "boreShape", "flat", "boreClear", "backlash", "hand", "throat"];

/// `gearFields(kind)`: the fields Properties lists for a kind.
pub fn gear_fields(kind: &str) -> &'static [&'static str] {
    match kind {
        "spur" => &SPUR,
        "helical" => &HELICAL,
        "herringbone" => &HERRINGBONE,
        "ring" => &RING,
        "rack" => &RACK,
        "face" => &FACE,
        "bevel" => &BEVEL,
        "crown" => &CROWN,
        "worm" => &WORM,
        "wheel" => &WHEEL13,
        _ => &SPUR,
    }
}

/// `gearFieldsShown(f)`: the fields Properties shows for a gear.
pub fn gear_fields_shown(f: &Value) -> Vec<&'static str> {
    let kind = f.get("kind").and_then(Value::as_str).unwrap_or("");
    let bore = jv::as_num(f.get("bore")).unwrap_or(0.0);
    gear_fields(kind)
        .iter()
        .copied()
        .filter(|k| match *k {
            "roll" => f.get("form").and_then(Value::as_str) == Some("cycloidal"),
            "boreShape" => bore > 0.0,
            "flat" | "boreClear" => bore > 0.0 && f.get("boreShape").is_some_and(|v| jv::truthy(Some(v)) && v.as_str() != Some("round")),
            _ => true,
        })
        .collect()
}

/// `USUAL_SHAFTS`: [shape, bore, flat] (mm).
pub fn usual_shafts() -> Value {
    let rows: [[Value; 3]; 7] = [
        ["d".into(), jv::num(5.0), jv::num(4.5)],
        ["round".into(), jv::num(6.35), jv::num(0.0)],
        ["d".into(), jv::num(6.35), jv::num(5.85)],
        ["round".into(), jv::num(8.0), jv::num(0.0)],
        ["d".into(), jv::num(8.0), jv::num(7.0)],
        ["d".into(), jv::num(3.0), jv::num(2.5)],
        ["d".into(), jv::num(4.0), jv::num(3.5)],
    ];
    Value::Array(rows.into_iter().map(|r| Value::Array(r.to_vec())).collect())
}

/// `GEAR_DEFAULTS.gear(kind)`.
pub fn gear_defaults(kind: &str) -> Value {
    let k = if GEAR_KINDS.contains(&kind) { kind } else { "spur" };
    let n = jv::num;
    let mut o = jv::obj(vec![
        ("kind", k.into()),
        ("plane", jv::obj(vec![("kind", "base".into()), ("name", "top".into())])),
        ("at", jv::nums(&[0.0, 0.0])),
        ("angle", n(0.0)),
        ("op", "add".into()),
        ("reverse", false.into()),
        ("module", n(2.0)),
        (
            "teeth",
            n(match k {
                "ring" => 60.0,
                "rack" => 10.0,
                "face" => 24.0,
                "crown" => 40.0,
                "wheel" => 30.0,
                _ => 20.0,
            }),
        ),
        ("pressure", n(20.0)),
        ("width", n(if k == "worm" { 30.0 } else { 10.0 })),
        (
            "bore",
            n(match k {
                "ring" | "rack" => 0.0,
                "face" => 6.0,
                _ => 8.0,
            }),
        ),
        ("backlash", n(0.0)),
        ("helix", n(15.0)),
        ("hand", "right".into()),
        ("rim", n(if k == "rack" { 6.0 } else { 5.0 })),
        (
            "mate",
            n(match k {
                "bevel" => 40.0,
                "crown" => 12.0,
                "worm" => 30.0,
                _ => 0.0,
            }),
        ),
    ]);
    match k {
        "bevel" => jv::set(&mut o, "shaft", n(90.0)),
        "crown" => jv::set(&mut o, "base", n(4.0)),
        "worm" | "wheel" => {
            jv::set(&mut o, "starts", n(1.0));
            jv::set(&mut o, "wormDia", n(20.0));
            if k == "wheel" {
                jv::set(&mut o, "throat", n(0.0));
            }
        }
        _ => {}
    }
    for (key, v) in [
        ("outer", n(40.0)),
        ("inner", n(20.0)),
        ("tooth", n(60.0)),
        ("crest", n(0.0)),
        ("rootflat", n(0.0)),
        ("base", n(4.0)),
        ("clearance", n(0.0)),
        ("mating", false.into()),
        ("boreShape", "round".into()),
        ("flat", n(7.0)),
        ("boreClear", n(0.0)),
    ] {
        jv::set(&mut o, key, v);
    }
    o
}

fn in_list(v: Option<&Value>, l: &[&str]) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| l.contains(&s))
}
fn numv(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}
fn int_in(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::int(v).is_some_and(|x| x >= lo && x <= hi)
}
/// `fnum(k, lo, hi, dflt) ?? default`: undefined → default; out of range → null → default; else the number.
fn fnum(f: &Value, k: &str, lo: f64, hi: f64, dflt: f64) -> f64 {
    match f.get(k) {
        None => dflt,
        Some(v) => jv::finite(Some(v)).filter(|x| *x >= lo && *x <= hi).unwrap_or(dflt),
    }
}

/// `readGear(f, g, c)`.
pub fn read_gear(f: &Value, g: &mut Value, c: &Ctx) -> Result<(), String> {
    let gname = js::string_of(g.get("name"));
    let need = |ok: bool, key: &str| if ok { Ok(()) } else { Err(t(key, &[("name", F::S(gname.clone()))])) };
    need(in_list(f.get("kind"), &GEAR_KINDS), "gear.file.bad.kind")?;
    need(in_list(f.get("op"), &GEAR_OPS), "model.file.bad.the_operation")?;
    need(jv::as_arr(f.get("at")).is_some_and(|a| a.len() == 2 && a.iter().all(|v| numv(Some(v), -1e9, 1e9))), "gear.file.bad.at")?;
    need(f.get("angle").is_none() || numv(f.get("angle"), -3600.0, 3600.0), "gear.file.bad.angle")?;
    let plane = match rd::read_plane(f.get("plane"), c, false) {
        Ok(p) => p,
        Err(e) => {
            return Err(t("gear.file.bad.plane", &[("name", F::S(gname.clone())), ("problem", F::S(js::drop_final_dot(&e)))]));
        }
    };
    need(numv(f.get("module"), 1e-3, 1e3) && int_in(f.get("teeth"), 3.0, 2000.0), "gear.file.bad.size")?;
    need(numv(f.get("pressure"), 5.0, 35.0) && numv(f.get("width"), 1e-6, 1e6), "gear.file.bad.size")?;
    let bore_v = f.get("bore").filter(|v| !v.is_null());
    let backlash_v = f.get("backlash").filter(|v| !v.is_null());
    let rim_v = f.get("rim").filter(|v| !v.is_null());
    let bore_ok = bore_v.map_or(true, |v| numv(Some(v), 0.0, 1e6));
    let backlash_ok = backlash_v.map_or(true, |v| numv(Some(v), 0.0, 500.0));
    let rim_ok = match rim_v {
        None => true,
        Some(v) => numv(Some(v), 1e-3, 1e6),
    };
    need(bore_ok && backlash_ok && rim_ok, "gear.file.bad.size")?;
    let bs = f.get("boreShape").filter(|v| !v.is_null());
    let bs_ok = match f.get("boreShape") {
        None => true,
        Some(_) => bs.is_some_and(|v| in_list(Some(v), &BORE_SHAPES)),
    };
    need(bs_ok, "gear.file.bad.bore")?;
    need(f.get("flat").is_none() || numv(f.get("flat"), 1e-6, 1e6), "gear.file.bad.bore")?;
    need(f.get("boreClear").is_none() || numv(f.get("boreClear"), 0.0, 5.0), "gear.file.bad.bore")?;
    need(f.get("helix").is_none() || numv(f.get("helix"), 0.5, 45.0), "gear.file.bad.helix")?;
    need(f.get("hand").is_none() || in_list(f.get("hand"), &GEAR_HANDS), "gear.file.bad.hand")?;
    if jv::s(f, "kind") == "face" {
        need(int_in(f.get("teeth"), 6.0, 360.0), "gear.file.bad.face")?;
        let face_ok = [
            ("outer", 1e-3, 1e5),
            ("inner", 1e-3, 1e5),
            ("tooth", 40.0, 120.0),
            ("crest", 0.0, 1e5),
            ("rootflat", 0.0, 1e5),
            ("base", 1e-6, 1e5),
            ("clearance", 0.0, 1e5),
        ]
        .iter()
        .all(|(k, lo, hi)| f.get(*k).is_none() || numv(f.get(*k), *lo, *hi));
        need(face_ok, "gear.file.bad.face")?;
        need(f.get("mating").is_none() || f.get("mating").is_some_and(Value::is_boolean), "gear.file.bad.face")?;
    }
    need(
        f.get("form").is_none() || matches!(f.get("form").and_then(Value::as_str), Some("involute") | Some("cycloidal")),
        "gear.file.bad.form",
    )?;
    need(f.get("roll").is_none() || numv(f.get("roll"), 0.0, 1e6), "gear.file.bad.form")?;
    need(f.get("shaft").is_none() || numv(f.get("shaft"), 20.0, 160.0), "gear.file.bad.size")?;
    need(f.get("starts").is_none() || int_in(f.get("starts"), 1.0, 4.0), "gear.file.bad.size")?;
    need(f.get("wormDia").is_none() || numv(f.get("wormDia"), 1e-3, 1e6), "gear.file.bad.size")?;
    need(f.get("throat").is_none() || numv(f.get("throat"), 0.0, 1e6), "gear.file.bad.size")?;
    need(f.get("pair").is_none() || f.get("pair").is_some_and(Value::is_boolean), "gear.file.bad.pair")?;
    need(f.get("mate").is_none() || int_in(f.get("mate"), 0.0, 2000.0), "gear.file.bad.size")?;
    let nv = |k: &str, dflt: f64| match f.get(k) {
        None => jv::num(dflt),
        Some(v) => {
            if v.is_null() {
                jv::num(dflt)
            } else {
                jv::num(jv::as_num(Some(v)).unwrap_or(dflt))
            }
        }
    };
    let raw = |k: &str, dflt: Value| match f.get(k) {
        None => dflt,
        Some(Value::Null) => dflt,
        Some(v) => v.clone(),
    };
    let angle_v = match f.get("angle") {
        None | Some(Value::Null) => jv::num(0.0),
        Some(v) => v.clone(),
    };
    let at_arr = Value::Array(jv::arr(f.get("at")).to_vec());
    let mut assign: Vec<(&str, Value)> = vec![
        ("kind", f.get("kind").cloned().unwrap_or(Value::Null)),
        ("plane", plane),
        ("at", at_arr),
        ("angle", angle_v),
        ("op", f.get("op").cloned().unwrap_or(Value::Null)),
        ("reverse", matches!(f.get("reverse"), Some(Value::Bool(true))).into()),
        ("module", f.get("module").cloned().unwrap_or(Value::Null)),
        ("teeth", f.get("teeth").cloned().unwrap_or(Value::Null)),
        ("pressure", f.get("pressure").cloned().unwrap_or(Value::Null)),
        ("width", f.get("width").cloned().unwrap_or(Value::Null)),
        ("bore", nv("bore", 0.0)),
        ("backlash", nv("backlash", 0.0)),
        ("helix", nv("helix", 15.0)),
        ("hand", raw("hand", "right".into())),
        ("rim", nv("rim", 5.0)),
        ("mate", nv("mate", 0.0)),
        ("outer", jv::num(fnum(f, "outer", 1e-3, 1e5, 40.0))),
        ("inner", jv::num(fnum(f, "inner", 1e-3, 1e5, 20.0))),
        ("tooth", jv::num(fnum(f, "tooth", 40.0, 120.0, 60.0))),
        ("crest", jv::num(fnum(f, "crest", 0.0, 1e5, 0.0))),
        ("boreShape", raw("boreShape", "round".into())),
        ("flat", nv("flat", 7.0)),
        ("boreClear", nv("boreClear", 0.0)),
        ("rootflat", jv::num(fnum(f, "rootflat", 0.0, 1e5, 0.0))),
        ("base", jv::num(fnum(f, "base", 1e-6, 1e5, 4.0))),
        ("clearance", jv::num(fnum(f, "clearance", 0.0, 1e5, 0.0))),
        ("mating", matches!(f.get("mating"), Some(Value::Bool(true))).into()),
    ];
    for (k, v) in assign.drain(..) {
        jv::set(g, k, v);
    }
    for k in ["form", "roll", "shaft", "starts", "wormDia", "throat"] {
        if let Some(v) = f.get(k) {
            jv::set(g, k, v.clone());
        }
    }
    if matches!(f.get("pair"), Some(Value::Bool(true))) {
        jv::set(g, "pair", true.into());
    }
    Ok(())
}

/// `gearDeps(f)`: feature ids a gear depends on (the face it stands on).
pub fn gear_deps(f: &Value) -> Vec<String> {
    if jv::s(f, "type") != "gear" {
        return Vec::new();
    }
    let Some(plane) = f.get("plane").filter(|p| jv::truthy(Some(p))) else { return Vec::new() };
    let mut d: Vec<String> = Vec::new();
    if jv::is_str(plane.get("kind"), "face") {
        d.push(js::string_of(plane.get("feature")));
        if let Some(n) = plane.get("name").filter(|n| jv::truthy(Some(n))) {
            for x in re::name_features(&js::string_of(Some(n))) {
                if !d.iter().any(|y| *y == x) {
                    d.push(x);
                }
            }
        }
    }
    d
}

/// `usesGear(part)`.
pub fn uses_gear(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "gear")
}

/// `usesGearBore(part)`: a gear or face coupling with a D or double-D bore.
pub fn uses_gear_bore(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| {
        jv::s(f, "type") == "gear"
            && f.get("boreShape").is_some_and(|v| jv::truthy(Some(v)) && v.as_str() != Some("round"))
            && jv::as_num(f.get("bore")).unwrap_or(0.0) > 0.0
    })
}

/// `usesGearMore(part)`: a bevel, crown, worm or wheel gear, a cycloidal tooth form or a Pair.
pub fn uses_gear_more(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| {
        jv::s(f, "type") == "gear"
            && (matches!(jv::s(f, "kind"), "bevel" | "crown" | "worm" | "wheel")
                || jv::s(f, "form") == "cycloidal"
                || matches!(f.get("pair"), Some(Value::Bool(true))))
    })
}
