//! part.js — the part document: `{format:'partcraft', version, name, units:'mm', resolution, seq, rollback, features[],
//! drawing?, material?, bodyInfo?, studies?, params?, configs?}`. Adding, moving and deleting features (with the
//! dependency rules), the file version a part needs, `toJSON` (byte-identical text) and the untrusted reader `readPart`
//! (every field range-checked, every reference to an earlier feature; ≤ 2000 features).
//!
//! Studies: the Manufacture workspace's reader is registered (cam.js `readStudy` for `studies.manufacture`, slice
//! PAR-003); a key no workspace reads is still refused with the JS's "study data that this PartCraft does not read".

#[allow(unused_imports)]
use crate::bom;
use crate::config_rules;
use crate::configs;
use crate::form;
use crate::gdt;
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::params_part;
use crate::re;
use crate::readers::{self as rd, Ctx};
use crate::sketch;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const FORMAT: &str = "partcraft";
pub const VERSION: f64 = 3.0;
pub const DRAWING_VIEWS: [&str; 3] = ["front", "top", "right"];
pub const SHEET_KEYS: [&str; 10] = ["a4", "a3", "a2", "a1", "a0", "ansi-a", "ansi-b", "ansi-c", "ansi-d", "ansi-e"];
pub const TITLE_FIELDS: [(&str, usize); 10] = [
    ("title", 60),
    ("number", 40),
    ("rev", 8),
    ("company", 60),
    ("drawnBy", 40),
    ("checkedBy", 40),
    ("approvedBy", 40),
    ("date", 10),
    ("finish", 40),
    ("tolerance", 40),
];
pub const MAX_REVISIONS: usize = 20;
pub const DETAIL_SCALES: [f64; 4] = [2.0, 4.0, 5.0, 10.0];

/// Every feature type, in `FEATURE_LABELS` order.
pub const TYPES: [&str; 58] = [
    "sketch",
    "extrude",
    "revolve",
    "hole",
    "lpattern",
    "cpattern",
    "mirror",
    "fillet",
    "chamfer",
    "shell",
    "import",
    "plane",
    "axis",
    "point",
    "sweep",
    "loft",
    "draft",
    "form",
    "patch",
    "surfloft",
    "stitch",
    "thicken",
    "offsetsurf",
    "extendsurf",
    "trimsurf",
    "gordon",
    "combine",
    "movebody",
    "scalebody",
    "pathpattern",
    "sheetbase",
    "sheetflange",
    "sheetcontour",
    "sheetmiter",
    "sheethem",
    "sheetjog",
    "sheetbend",
    "sheetcorner",
    "sheetseam",
    "sheetjoin",
    "sheetrip",
    "sheetform",
    "sheetconvert",
    "rib",
    "thread",
    "helix",
    "coil",
    "cornerrelief",
    "knurl",
    "dome",
    "scaleface",
    "defeature",
    "emboss",
    "gear",
    "kerfbend",
    "deform",
    "lipgroove",
    "cutter",
];
/// `FEATURE_LABELS[type]` is truthy (a known type, or an `Object.prototype` name).
pub fn known_type(ty: &str) -> bool {
    TYPES.contains(&ty) || sketch::proto_key(ty)
}
/// `FEATURE_LABELS[type]`.
pub fn feature_label(ty: &str) -> String {
    if TYPES.contains(&ty) { t(&format!("model.feature.{ty}"), &[]) } else { "undefined".into() }
}
/// `EXACT_ONLY`.
pub fn exact_only(ty: &str) -> bool {
    matches!(
        ty,
        "fillet"
            | "chamfer"
            | "shell"
            | "import"
            | "sweep"
            | "loft"
            | "draft"
            | "form"
            | "patch"
            | "surfloft"
            | "stitch"
            | "thicken"
            | "offsetsurf"
            | "extendsurf"
            | "trimsurf"
            | "gordon"
            | "combine"
            | "movebody"
            | "scalebody"
            | "pathpattern"
            // sheetbase and sheetflange are built on the mesh kernel since PAR-010 and PAR-011
            | "rib"
    )
}

fn base_name(ty: &str) -> &'static str {
    match ty {
        "sketch" => "Sketch",
        "extrude" => "Extrude",
        "revolve" => "Revolve",
        "hole" => "Hole",
        "lpattern" => "LPattern",
        "cpattern" => "CirPattern",
        "mirror" => "Mirror",
        "fillet" => "Fillet",
        "chamfer" => "Chamfer",
        "shell" => "Shell",
        "import" => "Imported",
        "plane" => "Plane",
        "axis" => "Axis",
        "point" => "Point",
        "sweep" => "Sweep",
        "loft" => "Loft",
        "draft" => "Draft",
        "form" => "Form",
        "patch" => "Patch",
        "surfloft" => "LoftSurface",
        "stitch" => "Stitch",
        "thicken" => "Thicken",
        "offsetsurf" => "OffsetSurface",
        "extendsurf" => "Extend",
        "trimsurf" => "Trim",
        "gordon" => "Gordon",
        "combine" => "Combine",
        "movebody" => "Move",
        "scalebody" => "Scale",
        "pathpattern" => "PathPattern",
        "sheetbase" => "BaseFlange",
        "sheetflange" => "EdgeFlange",
        "sheetcontour" => "ContourFlange",
        "sheetmiter" => "MiterFlange",
        "sheethem" => "Hem",
        "sheetjog" => "Jog",
        "sheetbend" => "SketchedBend",
        "sheetcorner" => "Corner",
        "sheetseam" => "CornerSeam",
        "sheetjoin" => "JoinBend",
        "sheetrip" => "Rip",
        "sheetform" => "FormedShape",
        "sheetconvert" => "ConvertSheet",
        "rib" => "Rib",
        "thread" => "Thread",
        "helix" => "Helix",
        "coil" => "Coil",
        "cornerrelief" => "CornerRelief",
        "knurl" => "Knurl",
        "dome" => "Dome",
        "scaleface" => "ScaleFace",
        "defeature" => "Defeature",
        "emboss" => "Emboss",
        "gear" => "Gear",
        "kerfbend" => "KerfBend",
        "deform" => "Deform",
        "lipgroove" => "LipGroove",
        "cutter" => "Cutter",
        _ => "undefined",
    }
}

fn base(name: &str) -> Value {
    jv::obj(vec![("kind", "base".into()), ("name", name.into())])
}
fn world(axis: &str) -> Value {
    jv::obj(vec![("kind", "world".into()), ("axis", axis.into())])
}
fn arr0() -> Value {
    Value::Array(Vec::new())
}

/// `DEFAULTS[type]()`.
pub fn defaults(ty: &str) -> Option<Vec<(&'static str, Value)>> {
    let n = jv::num;
    Some(match ty {
        "sketch" => vec![("plane", base("front")), ("sketch", sketch::new_sketch())],
        "extrude" => {
            vec![("sketch", Value::Null), ("op", "add".into()), ("end", "blind".into()), ("depth", n(10.0)), ("reverse", false.into())]
        }
        "revolve" => vec![("sketch", Value::Null), ("op", "add".into()), ("axis", Value::Null), ("angle", n(360.0))],
        "hole" => vec![
            ("sketch", Value::Null),
            ("kind", "simple".into()),
            ("d", n(6.0)),
            ("depth", n(10.0)),
            ("through", true.into()),
            ("cboreD", n(11.0)),
            ("cboreDepth", n(6.0)),
            ("reverse", false.into()),
        ],
        "lpattern" => vec![("seeds", arr0()), ("dir", world("x")), ("count", n(3.0)), ("spacing", n(20.0)), ("reverse", false.into())],
        "cpattern" => vec![("seeds", arr0()), ("axis", world("y")), ("count", n(6.0)), ("angle", n(360.0)), ("reverse", false.into())],
        "mirror" => vec![("seeds", arr0()), ("plane", base("right"))],
        "fillet" => vec![("edges", arr0()), ("r", n(2.0))],
        "chamfer" => vec![("edges", arr0()), ("d", n(1.0))],
        "shell" => vec![("faces", arr0()), ("t", n(2.0)), ("outward", false.into())],
        "import" => vec![("file", "".into()), ("step", "".into()), ("up", "z".into())],
        "plane" => vec![
            ("mode", "offset".into()),
            ("planes", Value::Array(vec![base("top")])),
            ("d", n(20.0)),
            ("angle", n(30.0)),
            ("axis", Value::Null),
            ("points", arr0()),
            ("face", Value::Null),
            ("edge", Value::Null),
            ("flip", false.into()),
        ],
        "axis" => vec![
            ("mode", "planes".into()),
            ("planes", Value::Array(vec![base("front"), base("right")])),
            ("points", arr0()),
            ("face", Value::Null),
            ("edge", Value::Null),
        ],
        "point" => vec![("mode", "xyz".into()), ("points", arr0()), ("edge", Value::Null), ("p", jv::nums(&[0.0, 0.0, 0.0]))],
        "sweep" => vec![
            ("sketch", Value::Null),
            ("path", arr0()),
            ("op", "add".into()),
            ("orient", "corrected".into()),
            ("binormal", Value::Null),
            ("guide", Value::Null),
            ("scale", n(1.0)),
        ],
        "loft" => vec![("sections", arr0()), ("op", "add".into()), ("ruled", false.into())],
        "draft" => vec![("faces", arr0()), ("neutral", base("top")), ("pull", Value::Null), ("angle", n(3.0))],
        "form" => vec![("cage", form::box_form(2.0, 2.0, 2.0, 100.0, 100.0, 100.0)), ("op", "new".into()), ("level", Value::Null)],
        "patch" => vec![("edges", arr0()), ("sheet", Value::Null), ("at", Value::Null), ("cont", "G0".into())],
        "surfloft" => vec![("sketches", arr0())],
        "stitch" => vec![("sheets", arr0()), ("op", "new".into()), ("tol", n(0.01))],
        "thicken" => vec![("sheet", Value::Null), ("t", n(2.0)), ("side", "out".into()), ("op", "new".into())],
        "offsetsurf" => vec![("sheet", Value::Null), ("d", n(5.0))],
        "extendsurf" => vec![("sheet", Value::Null), ("d", n(10.0)), ("sides", jv::strs(&["umin", "umax", "vmin", "vmax"]))],
        "trimsurf" => vec![("sheet", Value::Null), ("tool", Value::Null), ("at", Value::Null), ("keep", "near".into())],
        "gordon" => vec![("profiles", arr0()), ("guides", arr0()), ("tol", n(0.01)), ("solid", false.into()), ("op", "new".into())],
        "combine" => vec![("op", "join".into()), ("target", Value::Null), ("tools", arr0()), ("keep", false.into())],
        "movebody" => vec![
            ("bodies", arr0()),
            ("mode", "translate".into()),
            ("dx", n(0.0)),
            ("dy", n(0.0)),
            ("dz", n(0.0)),
            ("from", Value::Null),
            ("to", Value::Null),
            ("axis", world("y")),
            ("edge", Value::Null),
            ("face", Value::Null),
            ("angle", n(90.0)),
            ("planes", arr0()),
            ("flip", false.into()),
            ("copy", false.into()),
        ],
        "scalebody" => vec![
            ("bodies", arr0()),
            ("uniform", true.into()),
            ("s", n(2.0)),
            ("sx", n(1.0)),
            ("sy", n(1.0)),
            ("sz", n(1.0)),
            ("point", Value::Null),
        ],
        "pathpattern" => vec![
            ("seeds", arr0()),
            ("bodies", arr0()),
            ("path", arr0()),
            ("count", n(4.0)),
            ("spacing", "equal".into()),
            ("d", n(20.0)),
            ("orient", "path".into()),
            ("reverse", false.into()),
        ],
        "sheetbase" => vec![("t", n(2.0)), ("r", n(2.0)), ("k", n(0.44)), ("depth", n(50.0)), ("reverse", false.into())],
        "sheetflange" => vec![
            ("edge", Value::Null),
            ("angle", n(90.0)),
            ("length", n(20.0)),
            ("flip", false.into()),
            ("offsets", jv::nums(&[0.0, 0.0])),
            ("relief", "rect".into()),
            ("reliefWidth", n(2.0)),
        ],
        "rib" => vec![("sketch", Value::Null), ("t", n(3.0)), ("side", "mid".into()), ("flip", false.into())],
        "thread" => vec![
            ("faces", arr0()),
            ("form", "iso".into()),
            ("size", "auto".into()),
            ("length", Value::Null),
            ("flip", false.into()),
            ("modelled", false.into()),
            ("clearance", n(crate::threads::DEFAULT_CLEARANCE)),
            ("hand", "right".into()),
        ],
        "helix" => crate::helix::helix_default_pairs("helix"),
        "coil" => crate::helix::helix_default_pairs("coil"),
        "kerfbend" => crate::kerfbend::kerfbend_default_pairs(),
        "deform" => crate::deform_body::deform_default_pairs(),
        "lipgroove" => crate::lipgroove::lipgroove_default_pairs(),
        "cutter" => crate::cutter::cutter_default_pairs(),
        "dome" => vec![("faces", arr0()), ("height", n(3.0)), ("shape", "round".into()), ("crown", n(0.5))],
        "knurl" => vec![
            ("faces", arr0()),
            ("style", "straight".into()),
            ("pitch", n(1.0)),
            ("depth", n(0.4)),
            ("helix", n(30.0)),
            ("chamfer", n(0.0)),
        ],
        "scaleface" => vec![("faces", arr0()), ("mode", "uniform".into()), ("factor", n(0.5)), ("factor2", n(1.0)), ("dir", "x".into())],
        "cornerrelief" => vec![
            ("faces", arr0()),
            ("from", Value::Null),
            ("dia", n(6.0)),
            ("style", "dogbone".into()),
            ("side", "long".into()),
            ("clearance", n(0.0)),
        ],
        "defeature" => vec![
            ("faces", arr0()),
            ("find", true.into()),
            ("limit", n(5.0)),
            ("holes", true.into()),
            ("bosses", true.into()),
            ("fillets", true.into()),
            ("chamfers", true.into()),
        ],
        "emboss" => vec![
            ("sketch", Value::Null),
            ("faces", arr0()),
            ("mode", "raised".into()),
            ("fillColor", "#d93025".into()),
            ("depth", n(1.0)),
            ("method", "project".into()),
            ("angle", n(0.0)),
            ("shift", n(0.0)),
            ("centre", true.into()),
            ("mirrored", false.into()),
            ("way", "tube".into()),
            ("chain", false.into()),
        ],
        "gear" => {
            let d = crate::gear::gear_defaults("spur");
            let mut kv: Vec<(&'static str, Value)> = Vec::new();
            for k in [
                "kind",
                "plane",
                "at",
                "angle",
                "op",
                "reverse",
                "module",
                "teeth",
                "pressure",
                "width",
                "bore",
                "backlash",
                "helix",
                "hand",
                "rim",
                "mate",
                "outer",
                "inner",
                "tooth",
                "crest",
                "rootflat",
                "base",
                "clearance",
                "mating",
                "boreShape",
                "flat",
                "boreClear",
            ] {
                kv.push((k, d.get(k).cloned().unwrap_or(Value::Null)));
            }
            kv
        }
        _ => return crate::sheetmetal::sheet_defaults(ty),
    })
}

/// `newPart(name)`.
pub fn new_part(name: &str) -> Value {
    jv::obj(vec![
        ("format", FORMAT.into()),
        ("version", 2.into()),
        ("name", name.into()),
        ("units", "mm".into()),
        ("resolution", 64.into()),
        ("seq", 1.into()),
        ("rollback", Value::Null),
        ("features", arr0()),
    ])
}

pub fn features(part: &Value) -> &[Value] {
    jv::arr(part.get("features"))
}
fn features_mut(part: &mut Value) -> Option<&mut Vec<Value>> {
    part.get_mut("features").and_then(Value::as_array_mut)
}
/// `featureById(part, id)`.
pub fn feature_by_id<'a>(part: &'a Value, id: &str) -> Option<&'a Value> {
    features(part).iter().find(|f| jv::is_str(f.get("id"), id))
}
/// `indexOf(part, id)`.
pub fn index_of(part: &Value, id: &str) -> Option<usize> {
    features(part).iter().position(|f| jv::is_str(f.get("id"), id))
}
/// `builtCount(part)` (NaN when `rollback` is missing, as in the JS).
pub fn built_count(part: &Value) -> f64 {
    let n = js::f(features(part).len());
    match part.get("rollback") {
        Some(Value::Null) => n,
        Some(v) => js::min(v.as_f64().unwrap_or(f64::NAN), n),
        None => f64::NAN,
    }
}
/// The rollback value as JS reads it (`null` = None).
fn rollback(part: &Value) -> Option<f64> {
    match part.get("rollback") {
        Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().unwrap_or(f64::NAN)),
        None => Some(f64::NAN),
    }
}
/// `splice(at, …)`'s start for a JS number.
fn splice_at(at: f64, len: usize) -> usize {
    if at.is_nan() {
        return 0;
    }
    let a = at.trunc();
    if a < 0.0 {
        let r = js::f(len) + a;
        if r <= 0.0 { 0 } else { js::idx(r).unwrap_or(0) }
    } else {
        js::idx(js::min(a, js::f(len))).unwrap_or(len)
    }
}

fn next_name(part: &Value, ty: &str) -> String {
    let b = base_name(ty);
    let names: HashSet<String> = features(part).iter().map(|f| js::str_of(f.get("name"))).collect();
    let mut n = 1u64;
    while names.contains(&format!("{b}{n}")) {
        n = n.saturating_add(1);
    }
    format!("{b}{n}")
}

/// `addFeature(part, type, props)` → the new feature.
pub fn add_feature(part: &mut Value, ty: &str, props: &Value) -> Result<Value, String> {
    let defs = defaults(ty).ok_or_else(|| "DEFAULTS[type] is not a function".to_string())?;
    let seq = jv::n(part, "seq");
    jv::set(part, "seq", jv::num(seq + 1.0));
    let mut f = jv::obj(vec![("id", format!("f{}", js::num_str(seq)).into()), ("type", ty.into()), ("name", next_name(part, ty).into())]);
    for (k, v) in defs {
        jv::set(&mut f, k, v);
    }
    if let Some(o) = props.as_object() {
        for (k, v) in o {
            jv::set(&mut f, k, v.clone());
        }
    }
    let at = built_count(part);
    let len = features(part).len();
    let pos = splice_at(at, len);
    if let Some(fs) = features_mut(part) {
        fs.insert(pos.min(fs.len()), f.clone());
    }
    if let Some(rb) = rollback(part) {
        let _ = rb;
        jv::set(part, "rollback", jv::num(at + 1.0));
        let n = js::f(features(part).len());
        if rollback(part).is_some_and(|r| r >= n) {
            jv::set(part, "rollback", Value::Null);
        }
    }
    Ok(f)
}

/// `dependsOn(f)`.
pub fn depends_on(f: &Value) -> Vec<String> {
    let mut d: Vec<String> = Vec::new();
    let mut add = |x: &str| {
        if !d.iter().any(|y| y == x) {
            d.push(x.to_string());
        }
    };
    if let Some(s) = f.get("sketch").and_then(Value::as_str) {
        add(s);
    }
    let ty = jv::s(f, "type");
    let plane = if ty == "sketch" || ty == "mirror" { f.get("plane") } else { None };
    if let Some(p) = plane.filter(|p| jv::truthy(Some(p)))
        && jv::is_str(p.get("kind"), "face")
    {
        add(&js::string_of(p.get("feature")));
        if let Some(n) = p.get("name").filter(|n| jv::truthy(Some(n))) {
            for x in re::name_features(&js::str_of(Some(n))) {
                add(&x);
            }
        }
    }
    if let Some(es) = jv::as_arr(f.get("edges")) {
        for e in es {
            for n in jv::arr(e.get("faces")) {
                for x in re::name_features(&js::str_of(Some(n))) {
                    add(&x);
                }
            }
        }
    }
    if let Some(fs) = jv::as_arr(f.get("faces")) {
        for r in fs {
            for x in re::name_features(&js::str_of(r.get("name"))) {
                add(&x);
            }
        }
    }
    if let Some(ss) = jv::as_arr(f.get("seeds")) {
        for s in ss {
            add(&js::string_of(Some(s)));
        }
    }
    let axis_obj = f.get("axis").filter(|a| jv::truthy(Some(a)) && jv::is_obj_like(Some(a)));
    for r in [f.get("dir").filter(|v| jv::truthy(Some(v))), axis_obj] {
        let Some(r) = r else { continue };
        if jv::is_str(r.get("kind"), "line") {
            add(&js::string_of(r.get("sketch")));
        }
        if jv::is_str(r.get("kind"), "axis") {
            add(&js::string_of(r.get("feature")));
        }
    }
    for x in rd::design_deps(f) {
        add(&x);
    }
    for x in crate::gear::gear_deps(f) {
        add(&x);
    }
    for x in crate::helix::helix_deps(f) {
        add(&x);
    }
    for x in crate::deform_body::deform_deps(f) {
        add(&x);
    }
    for x in crate::corner_relief::relief_deps(f) {
        if let Some(s) = x.as_str() {
            add(s);
        }
    }
    for x in rd::surface_deps(f) {
        add(&x);
    }
    for x in rd::bodies_deps(f) {
        add(&x);
    }
    for x in rd::sheet_deps(f) {
        add(&x);
    }
    if let Some(p) = f.get("plane").filter(|p| jv::truthy(Some(p)))
        && jv::is_str(p.get("kind"), "ref")
    {
        add(&js::string_of(p.get("feature")));
    }
    d
}

/// `buildDeps(f)`: what a feature cannot be built without: `depends_on`, less the point a flange ends at (0.14 MW.137:
/// with the point gone or not built, the flange keeps its last typed length and says so; the order rule, `can_move`,
/// still counts it).
pub fn build_deps(f: &Value) -> Vec<String> {
    let ty = jv::s(f, "type");
    if ty == "sheetflange" {
        let up = f.get("upTo");
        let stripped = up.is_some_and(|u| jv::is_str(u.get("kind"), "sketch") || jv::is_str(u.get("kind"), "ref"));
        if stripped {
            let mut g = f.clone();
            if let Some(m) = g.as_object_mut() {
                m.shift_remove("upTo");
            }
            return depends_on(&g);
        }
    }
    depends_on(f)
}

/// `dependents(part, id)`.
pub fn dependents(part: &Value, id: &str) -> Vec<Value> {
    features(part).iter().filter(|f| depends_on(f).iter().any(|d| d == id)).cloned().collect()
}

/// `canMove(part, id, to)` → Err(reason).
pub fn can_move(part: &Value, id: &str, to: f64) -> Result<(), String> {
    let n = features(part).len();
    let Some(from) = index_of(part, id) else { return Err(t("model.part.move.at_end", &[])) };
    if to < 0.0 || to >= js::f(n) || to.is_nan() {
        return Err(t("model.part.move.at_end", &[]));
    }
    if js::f(from) == to {
        return Err(t("model.part.move.there", &[]));
    }
    let fs = features(part);
    let mut order: Vec<&Value> = fs.iter().enumerate().filter(|(i, _)| *i != from).map(|(_, g)| g).collect();
    let Some(f) = fs.get(from) else { return Err(t("model.part.move.at_end", &[])) };
    let at = splice_at(to, order.len());
    order.insert(at.min(order.len()), f);
    let mut pos: HashMap<String, usize> = HashMap::new();
    for (i, g) in order.iter().enumerate() {
        pos.insert(js::str_of(g.get("id")), i);
    }
    for g in &order {
        let gid = js::str_of(g.get("id"));
        for d in depends_on(g) {
            if let (Some(pd), Some(pg)) = (pos.get(&d), pos.get(&gid))
                && pd > pg
            {
                let dep = feature_by_id(part, &d).map(|x| js::str_of(x.get("name"))).unwrap_or_default();
                return Err(t("model.part.move.uses", &[("name", F::S(js::str_of(g.get("name")))), ("dep", F::S(dep))]));
            }
        }
    }
    Ok(())
}

/// `moveFeature(part, id, to)`.
pub fn move_feature(part: &mut Value, id: &str, to: f64) -> Result<(), String> {
    can_move(part, id, to)?;
    let Some(from) = index_of(part, id) else { return Ok(()) };
    let built = built_count(part);
    if let Some(fs) = features_mut(part) {
        let f = fs.remove(from);
        let at = splice_at(to, fs.len());
        fs.insert(at.min(fs.len()), f);
    }
    if rollback(part).is_some() {
        jv::set(part, "rollback", jv::num(built));
    }
    Ok(())
}

/// `deleteFeatures(part, ids)` → the names removed.
pub fn delete_features(part: &mut Value, ids: &[String]) -> Vec<String> {
    let mut gone: HashSet<String> = ids.iter().cloned().collect();
    let mut grew = true;
    let mut guard = 0usize;
    while grew && guard <= features(part).len() {
        grew = false;
        guard = guard.saturating_add(1);
        for f in features(part) {
            let id = js::str_of(f.get("id"));
            if !gone.contains(&id) && depends_on(f).iter().any(|d| gone.contains(d)) {
                gone.insert(id);
                grew = true;
            }
        }
    }
    let built = built_count(part);
    let take = splice_at(built, features(part).len());
    let before = features(part).iter().take(take).filter(|f| gone.contains(&js::str_of(f.get("id")))).count();
    let names: Vec<String> =
        features(part).iter().filter(|f| gone.contains(&js::str_of(f.get("id")))).map(|f| js::str_of(f.get("name"))).collect();
    if let Some(fs) = features_mut(part) {
        fs.retain(|f| !gone.contains(&js::str_of(f.get("id"))));
    }
    if rollback(part).is_some() {
        let r = built - js::f(before);
        jv::set(part, "rollback", jv::num(r));
        if r >= js::f(features(part).len()) {
            jv::set(part, "rollback", Value::Null);
        }
    }
    names
}

fn has_configs(part: &Value) -> bool {
    part.get("configs")
        .filter(|c| jv::truthy(Some(c)))
        .and_then(|c| c.get("rows"))
        .filter(|r| jv::truthy(Some(r)))
        .is_some_and(|r| jv::truthy(r.get("length")) || jv::as_arr(Some(r)).is_some_and(|a| !a.is_empty()))
}
fn uses_sheet(part: &Value) -> bool {
    if jv::truthy(part.get("material")) {
        return true;
    }
    let Some(d) = part.get("drawing").filter(|d| jv::truthy(Some(d))) else { return false };
    let sheet = d.get("sheet");
    (jv::truthy(sheet) && !jv::is_str(sheet, "a3"))
        || jv::truthy(d.get("title"))
        || jv::as_arr(d.get("revisions")).is_some_and(|a| !a.is_empty())
        || jv::truthy(d.get("holeTable"))
}
fn has_params_key(part: &Value) -> bool {
    part.get("params").filter(|p| jv::truthy(Some(p))).is_some_and(|p| {
        jv::as_arr(p.get("vars")).is_some_and(|a| !a.is_empty()) || jv::as_arr(p.get("links")).is_some_and(|a| !a.is_empty())
    })
}
fn uses_rib(part: &Value) -> bool {
    features(part).iter().any(|f| jv::s(f, "type") == "rib")
}
fn uses_thread(part: &Value) -> bool {
    features(part).iter().any(|f| jv::s(f, "type") == "thread" || (jv::s(f, "type") == "hole" && jv::truthy(f.get("modelled"))))
}
fn uses_sheet_metal(part: &Value) -> bool {
    features(part).iter().any(|f| rd::is_sheet_type(jv::s(f, "type")))
}

/// `fileVersion(part)`.
pub fn file_version(part: &Value) -> f64 {
    let studies = part
        .get("studies")
        .filter(|s| jv::truthy(Some(s)))
        .is_some_and(|s| s.as_object().is_some_and(|o| !o.is_empty()) || s.as_array().is_some_and(|a| !a.is_empty()));
    if studies
        || rd::uses_design(part)
        || rd::uses_surface(part)
        || rd::uses_bodies(part)
        || has_params_key(part)
        || uses_sheet(part)
        || uses_sheet_metal(part)
        || has_configs(part)
        || uses_rib(part)
        || uses_thread(part)
        || crate::helix::uses_helix(part)
    {
        3.0
    } else {
        2.0
    }
}

/// `toJSON(part)`: `JSON.stringify(…, null, 1)` with params / configs only when they hold something.
pub fn to_json(part: &Value) -> String {
    let mut out = jv::Obj::new();
    if let Some(o) = part.as_object() {
        for (k, v) in o {
            if k != "params" && k != "configs" && k != "rules" {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    if has_params_key(part)
        && let Some(p) = part.get("params")
    {
        out.insert("params".into(), p.clone());
    }
    if has_configs(part)
        && let Some(c) = part.get("configs")
    {
        out.insert("configs".into(), c.clone());
    }
    if let Some(r) = part.get("rules").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        out.insert("rules".into(), Value::Array(r.clone()));
    }
    out.insert("version".into(), jv::num(file_version(part)));
    jv::stringify_pretty(&Value::Object(out), 1)
}

// ---------------------------------------------------------------- reading untrusted files

fn num(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}

/// `readPart(raw)`: a clean part, or the message.
// ---------------------------------------------------------------- the small kept settings

const EXPORT_FORMATS: [&str; 5] = ["step", "stl", "3mf", "pdf", "dxf"];

/// build-when.js `cleanWhen(raw)`: a string with controls as spaces, trimmed, cut to `LIMITS.expr` (1000); else ''.
fn clean_when(raw: Option<&Value>) -> String {
    match raw {
        Some(Value::String(s)) => {
            let clean: String = s.chars().map(|c| if c <= '\u{1f}' || c == '\u{7f}' { ' ' } else { c }).collect();
            js::slice16(&js::trim(&clean), 1000)
        }
        _ => String::new(),
    }
}

fn kept_fields(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "island" => Some(&["w", "d", "area"]),
        "tip" => Some(&["ratio", "width", "tall"]),
        "lift" => Some(&["length", "sharp", "share"]),
        "weak" => Some(&["area", "ratio"]),
        "bridge" => Some(&["span"]),
        _ => None,
    }
}

fn coerce_num(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => js::str_num(s),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                match &a[0] {
                    Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
                    Value::String(s) => js::str_num(s),
                    Value::Bool(b) => {
                        if *b {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    _ => f64::NAN,
                }
            } else {
                f64::NAN
            }
        }
        Some(_) => f64::NAN,
    }
}

/// print-layers.js `cleanKept(o)`: the print findings kept with the part, or none.
fn clean_kept(o: Option<&Value>) -> Option<Value> {
    let o = o.filter(|v| v.is_object())?;
    let items_raw = o.get("items").and_then(Value::as_array)?;
    let hn = coerce_num(o.get("height"));
    if !(hn > 0.0 && hn <= 1e4) {
        return None;
    }
    let num = |v: Option<&Value>| v.and_then(Value::as_f64).filter(|x| *x >= 0.0 && *x <= 1e12);
    let mut items: Vec<Value> = Vec::new();
    for f in items_raw.iter().take(100) {
        if !f.is_object() {
            continue;
        }
        let Some(kind) = f.get("kind").and_then(Value::as_str) else { continue };
        let Some(keys) = kept_fields(kind) else { continue };
        if num(f.get("z")).is_none() {
            continue;
        }
        if !keys.iter().all(|k| num(f.get(*k)).is_some()) {
            continue;
        }
        if kind == "tip" && !matches!(f.get("reason").and_then(Value::as_str), Some("tall" | "outside")) {
            continue;
        }
        let mut it = jv::obj(vec![("kind", kind.into()), ("z", f.get("z").cloned().unwrap_or(Value::Null))]);
        if kind == "tip" {
            jv::set(&mut it, "reason", f.get("reason").cloned().unwrap_or(Value::Null));
        }
        for k in keys {
            jv::set(&mut it, k, f.get(*k).cloned().unwrap_or(Value::Null));
        }
        items.push(it);
    }
    Some(jv::obj(vec![("height", o.get("height").cloned().unwrap_or(Value::Null)), ("items", Value::Array(items))]))
}

/// `cleanExportOnSave(v)`: the Export on every save setting as the file keeps it, or none.
fn clean_export_on_save(v: Option<&Value>) -> Option<Value> {
    let v = v.filter(|v| v.is_object() && !v.is_array())?;
    let want = jv::arr(v.get("formats"));
    let formats: Vec<Value> = EXPORT_FORMATS.iter().filter(|f| want.iter().any(|w| w.as_str() == Some(**f))).map(|f| (*f).into()).collect();
    let mut pattern = match v.get("pattern").and_then(Value::as_str) {
        Some(s) => {
            let cleaned: String = s.chars().filter(|c| *c != '\\' && *c != '/' && !(*c <= '\u{1f}')).collect();
            js::slice16(&js::trim(&cleaned), 120)
        }
        None => String::new(),
    };
    if pattern.is_empty() || (!pattern.contains("{name}") && !pattern.contains("{sheet}")) {
        pattern = "{name}".into();
    }
    let on = v.get("on") == Some(&Value::Bool(true)) && !formats.is_empty();
    Some(jv::obj(vec![("on", on.into()), ("formats", Value::Array(formats)), ("pattern", pattern.into())]))
}

/// `cleanWebPage(raw)`: the last choices of Save as a web page, or none.
fn clean_web_page(raw: Option<&Value>) -> Option<Value> {
    let raw = raw.filter(|v| v.is_object() || v.is_array())?;
    let text = |s: &str| -> String { js::slice16(&js::strip_ctrl(s), 80) };
    let fin = |v: Option<&Value>| v.and_then(Value::as_f64).filter(|x| x.is_finite() && x.abs() <= 1e12);
    let mut picks: Vec<Value> = Vec::new();
    for p in jv::arr(raw.get("picks")) {
        if picks.len() >= 3 {
            break;
        }
        let Some(name) = p.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()) else { continue };
        let (Some(min), Some(max)) = (fin(p.get("min")), fin(p.get("max"))) else { continue };
        let Some(steps) = p.get("steps").and_then(Value::as_f64).filter(|x| x.is_finite() && x.fract() == 0.0 && *x >= 2.0 && *x <= 12.0)
        else {
            continue;
        };
        picks.push(jv::obj(vec![
            ("name", text(name).into()),
            ("min", jv::num(min)),
            ("max", jv::num(max)),
            ("steps", jv::unum(steps as usize)),
        ]));
    }
    let configs: Vec<Value> =
        jv::arr(raw.get("configs")).iter().filter_map(|n| n.as_str().filter(|s| !s.is_empty()).map(|s| text(s).into())).take(500).collect();
    let mode = if raw.get("mode").and_then(Value::as_str) == Some("configs") { "configs" } else { "sliders" };
    if picks.is_empty() && configs.is_empty() {
        return None;
    }
    let mut o = jv::obj(vec![("mode", mode.into()), ("picks", Value::Array(picks))]);
    if !configs.is_empty() {
        jv::set(&mut o, "configs", Value::Array(configs));
    }
    Some(o)
}

/// `cleanSweep(raw)`: the last parameter sweep's settings, or none.
fn clean_param_sweep(raw: Option<&Value>) -> Option<Value> {
    let raw = raw.filter(|v| v.is_object())?;
    let arr = raw.get("specs").and_then(Value::as_array)?;
    let mut specs: Vec<Value> = Vec::new();
    for sp in arr {
        if specs.len() >= 2 {
            break;
        }
        if !sp.is_object() || !sp.get("name").and_then(Value::as_str).is_some_and(|n| !n.is_empty()) {
            continue;
        }
        let text = |k: &str, n: usize| -> Value {
            let s = match sp.get(k) {
                None | Some(Value::Null) => String::new(),
                Some(v) => js::str_of(Some(v)),
            };
            js::slice16(&js::strip_ctrl(&s), n).into()
        };
        let mode = if sp.get("mode").and_then(Value::as_str) == Some("list") { "list" } else { "range" };
        specs.push(jv::obj(vec![
            ("name", text("name", 40)),
            ("mode", mode.into()),
            ("start", text("start", 40)),
            ("end", text("end", 40)),
            ("steps", text("steps", 6)),
            ("list", text("list", 2000)),
        ]));
    }
    if specs.is_empty() {
        return None;
    }
    Some(jv::obj(vec![("specs", Value::Array(specs))]))
}

fn fid_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b.len() <= 17 && b[0] == b'f' && b[1..].iter().all(u8::is_ascii_digit)
}

fn did_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b.len() <= 10 && b[0] == b'd' && b[1..].iter().all(u8::is_ascii_digit)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

/// A JS `Date.parse` for the ISO forms the Deleted list holds (date-only, or date-time with Z or ±HH:MM).
fn iso_parse_ms(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let num = |a: usize, n: usize| -> Option<i64> {
        let part = s.get(a..a + n)?;
        if !part.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        part.parse::<i64>().ok()
    };
    let (y, mo, d) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    if !(1..=12).contains(&mo) || d < 1 || d > 31 {
        return None;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let mdays = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if d > mdays[(mo - 1) as usize] {
        return None;
    }
    let mut ms = days_from_civil(y, mo, d) as f64 * 86_400_000.0;
    if b.len() == 10 {
        return Some(ms);
    }
    if b[10] != b'T' && b[10] != b' ' {
        return None;
    }
    if b.len() < 19 || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (h, mi, se) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
    if h > 23 || mi > 59 || se > 59 {
        return None;
    }
    ms += (h * 3600 + mi * 60 + se) as f64 * 1000.0;
    let mut i = 19usize;
    if i < b.len() && b[i] == b'.' {
        let start = i + 1;
        let mut j = start;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j == start {
            return None;
        }
        let digits = &s[start..j];
        let mut frac = 0.0f64;
        for (k, c) in digits.bytes().enumerate().take(3) {
            frac += f64::from(c - b'0') * 10f64.powi(-(k as i32 + 1));
        }
        ms += (frac * 1000.0).round();
        i = j;
    }
    if i == b.len() {
        return Some(ms);
    }
    let rest = &s[i..];
    let off: f64 = if rest == "Z" || rest == "z" {
        0.0
    } else if rest.len() == 6 && (rest.starts_with('+') || rest.starts_with('-')) && rest.as_bytes()[3] == b':' {
        let hh: i64 = rest[1..3].parse().ok()?;
        let mm: i64 = rest[4..6].parse().ok()?;
        let sign = if rest.starts_with('+') { 1.0 } else { -1.0 };
        sign * f64::from((hh * 60 + mm) as i32) * 60_000.0
    } else {
        return None;
    };
    Some(ms - off)
}

fn iso_to_string(ms: f64) -> String {
    let total = ms.round() as i64;
    let days = total.div_euclid(86_400_000);
    let rem = total.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    let h = rem / 3_600_000;
    let mi = (rem / 60_000) % 60;
    let se = (rem / 1000) % 60;
    let milli = rem % 1000;
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{se:02}.{milli:03}Z")
}

/// deleted-items.js `clean(raw)`: the Deleted items list from untrusted file data.
fn clean_deleted(raw: Option<&Value>) -> Vec<Value> {
    let Some(arr) = raw.and_then(Value::as_array) else { return Vec::new() };
    let start = arr.len().saturating_sub(50);
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for e in &arr[start..] {
        if !e.is_object() {
            continue;
        }
        let Some(id) = e.get("id").and_then(Value::as_str).filter(|s| did_ok(s)) else { continue };
        if seen.contains(id) {
            continue;
        }
        let Some(items_raw) = e.get("items").and_then(Value::as_array).filter(|a| !a.is_empty() && a.len() <= 500) else { continue };
        let at = e.get("at").and_then(Value::as_str).filter(|s| js::len16(s) <= 40).and_then(iso_parse_ms).map(iso_to_string);
        let Some(at) = at else { continue };
        let mut items: Vec<Value> = Vec::new();
        let mut bad = false;
        for it in items_raw {
            let Some(f) = it.get("f").filter(|f| f.is_object()) else {
                bad = true;
                break;
            };
            let ok = f.get("id").and_then(Value::as_str).is_some_and(fid_ok)
                && f.get("type").and_then(Value::as_str).is_some()
                && f.get("name").and_then(Value::as_str).is_some();
            if !ok {
                bad = true;
                break;
            }
            let text = jv::stringify(f);
            if js::len16(&text) > 400_000 {
                bad = true;
                break;
            }
            let after = it.get("after").and_then(Value::as_str).filter(|s| fid_ok(s)).map_or(Value::Null, |s| s.into());
            let index = it
                .get("index")
                .and_then(Value::as_f64)
                .filter(|x| x.is_finite() && x.fract() == 0.0 && *x >= 0.0 && *x < 100_000.0)
                .map_or_else(|| jv::unum(0), jv::num);
            items.push(jv::obj(vec![("f", jv::parse(&text).unwrap_or(Value::Null)), ("after", after), ("index", index)]));
        }
        if bad || items.is_empty() {
            continue;
        }
        seen.insert(id.to_string());
        out.push(jv::obj(vec![("id", id.into()), ("at", at.into()), ("items", Value::Array(items))]));
    }
    out
}

pub fn read_part(raw: &Value) -> Result<Value, String> {
    let parsed;
    let j = match raw {
        Value::String(s) => {
            parsed = jv::parse(s).ok_or_else(|| t("model.part.file.not_json", &[]))?;
            &parsed
        }
        v => v,
    };
    if !jv::truthy(Some(j)) || !jv::is_str(j.get("format"), FORMAT) {
        return Err(t("model.part.file.not_partcraft", &[]));
    }
    let ver = match jv::int(j.get("version")) {
        Some(v) if v >= 1.0 => v,
        _ => return Err(t("model.part.file.no_version", &[])),
    };
    if ver > VERSION {
        return Err(t("model.part.file.newer", &[("v", F::N(ver)), ("max", F::N(VERSION))]));
    }
    let Some(feats) = jv::as_arr(j.get("features")).filter(|a| a.len() <= 2000) else { return Err(t("model.part.file.no_features", &[])) };
    let name = js::text(j.get("name"), 120);
    let mut part = new_part(if name.is_empty() { "Part1" } else { &name });
    if num(j.get("resolution"), 8.0, 512.0) {
        jv::set(&mut part, "resolution", jv::num(js::round(jv::n(j, "resolution"))));
    }
    // 0.14 MW.535: tooth length and density of every comb (no file version: an older reader ignores the key)
    if let Some(cv) = j.get("combView").filter(|v| jv::truthy(Some(v)) && (v.is_object() || v.is_array())) {
        let fin = |k: &str| cv.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
        let len = fin("len").map_or(0.1, |x| js::max(0.02, js::min(0.5, x)));
        let dens = fin("dens").map_or(64.0, |x| js::round(js::max(8.0, js::min(256.0, x))));
        jv::set(&mut part, "combView", jv::obj(vec![("len", jv::num(len)), ("dens", jv::num(dens))]));
    }
    // 0.14 MW.232: built, then mirrored
    if j.get("mirrored") == Some(&Value::Bool(true)) {
        jv::set(&mut part, "mirrored", true.into());
    }
    let mut ids: HashSet<String> = HashSet::new();
    let mut types: HashMap<String, String> = HashMap::new();
    let mut max_n: f64 = 0.0;
    let mut out_feats: Vec<Value> = Vec::new();
    for f in feats {
        let fid = f.get("id").and_then(Value::as_str);
        let ok = jv::truthy(Some(f))
            && fid.is_some_and(|i| re::feature_id(i) && !ids.contains(i))
            && f.get("type").and_then(Value::as_str).is_some_and(known_type);
        if !ok {
            return Err(t("model.part.file.feature_bad", &[]));
        }
        let fid = fid.unwrap_or("").to_string();
        let ty = jv::s(f, "type").to_string();
        let fname = {
            let n = js::text(f.get("name"), 60);
            if n.is_empty() { fid.clone() } else { n }
        };
        let mut g = jv::obj(vec![("id", fid.as_str().into()), ("type", ty.as_str().into()), ("name", fname.as_str().into())]);
        if jv::is_true(f.get("suppressed")) {
            jv::set(&mut g, "suppressed", true.into());
        }
        // 0.14 MW.227
        {
            let w = clean_when(f.get("buildWhen"));
            if !w.is_empty() {
                jv::set(&mut g, "buildWhen", w.into());
            }
        }
        let need = |cond: bool, key: &str| if cond { Ok(()) } else { Err(t(key, &[("name", F::from(fname.as_str()))])) };
        let c = Ctx { ids: &ids, types: &types, any_id: false };
        let sketch_ref = |out: &Vec<Value>| -> Result<Value, String> {
            let sk = f.get("sketch");
            let ok = c.ids.contains(jv::as_str(sk).unwrap_or("\u{0}"))
                && out.iter().find(|x| jv::strict_eq(x.get("id"), sk)).is_some_and(|x| jv::s(x, "type") == "sketch");
            need(ok, "model.file.bad.its_sketch")?;
            Ok(sk.cloned().unwrap_or(Value::Null))
        };
        let in_list = |v: Option<&Value>, l: &[&str]| v.and_then(Value::as_str).is_some_and(|s| l.contains(&s));
        let set_all = |g: &mut Value, kv: Vec<(&str, Value)>| {
            for (k, v) in kv {
                jv::set(g, k, v);
            }
        };
        let fv = |k: &str| f.get(k).cloned().unwrap_or(Value::Null);
        match ty.as_str() {
            "sketch" => {
                let pl = rd::read_plane(f.get("plane"), &c, true)?;
                jv::set(&mut g, "plane", pl);
                let sk = sketch::read_sketch(f.get("sketch"))?;
                jv::set(&mut g, "sketch", sk);
            }
            "extrude" => {
                let sk = sketch_ref(&out_feats)?;
                jv::set(&mut g, "sketch", sk);
                need(in_list(f.get("op"), &["add", "cut", "intersect", "new"]), "model.file.bad.the_operation")?;
                need(
                    in_list(f.get("end"), &["blind", "mid", "through", "upto", "next", "vertex", "offset"]),
                    "model.file.bad.the_end_condition",
                )?;
                need(num(f.get("depth"), 1e-6, 1e6), "model.file.bad.the_depth")?;
                set_all(
                    &mut g,
                    vec![("op", fv("op")), ("end", fv("end")), ("depth", fv("depth")), ("reverse", jv::is_true(f.get("reverse")).into())],
                );
                rd::read_design(f, &mut g, &c)?;
            }
            "revolve" => {
                let sk = sketch_ref(&out_feats)?;
                jv::set(&mut g, "sketch", sk);
                need(in_list(f.get("op"), &["add", "cut", "intersect", "new"]), "model.file.bad.the_operation")?;
                need(num(f.get("angle"), 1e-3, 360.0), "model.file.bad.the_angle")?;
                need(
                    matches!(f.get("axis"), None | Some(Value::Null | Value::String(_) | Value::Object(_) | Value::Array(_))),
                    "model.file.bad.the_axis",
                )?;
                let axis = match f.get("axis") {
                    Some(a @ (Value::Object(_) | Value::Array(_))) => rd::read_dir(Some(a), &c, true)?,
                    Some(Value::String(s)) => Value::String(s.clone()),
                    _ => Value::Null,
                };
                set_all(&mut g, vec![("op", fv("op")), ("angle", fv("angle")), ("axis", axis)]);
            }
            "hole" => {
                let sk = sketch_ref(&out_feats)?;
                jv::set(&mut g, "sketch", sk);
                need(in_list(f.get("kind"), &rd::HOLE_KINDS), "model.file.bad.the_hole_type")?;
                for k in ["d", "depth", "cboreD", "cboreDepth"] {
                    if !num(f.get(k), 1e-6, 1e6) {
                        return Err(t("model.file.bad.field", &[("name", F::from(fname.as_str())), ("field", F::from(k))]));
                    }
                }
                set_all(
                    &mut g,
                    vec![
                        ("kind", fv("kind")),
                        ("d", fv("d")),
                        ("depth", fv("depth")),
                        ("through", jv::is_true(f.get("through")).into()),
                        ("cboreD", fv("cboreD")),
                        ("cboreDepth", fv("cboreDepth")),
                        ("reverse", jv::is_true(f.get("reverse")).into()),
                    ],
                );
                rd::read_design(f, &mut g, &c)?;
                rd::read_hole_thread(f, &mut g)?;
                crate::threads::read_hole_gap(f, &mut g)?;
            }
            "lpattern" | "cpattern" => {
                let seeds_ok = jv::as_arr(f.get("seeds")).is_some_and(|a| a.iter().all(|s| s.as_str().is_some_and(|s| ids.contains(s))));
                need(seeds_ok, "model.file.bad.the_features_to_pattern")?;
                need(jv::int(f.get("count")).is_some_and(|n| (1.0..=1000.0).contains(&n)), "model.file.bad.the_count")?;
                if ty == "lpattern" {
                    need(num(f.get("spacing"), -1e6, 1e6), "model.file.bad.the_spacing")?;
                    let dir = rd::read_dir(f.get("dir"), &c, false)?;
                    set_all(
                        &mut g,
                        vec![
                            ("seeds", Value::Array(jv::arr(f.get("seeds")).to_vec())),
                            ("dir", dir),
                            ("count", fv("count")),
                            ("spacing", fv("spacing")),
                            ("reverse", jv::is_true(f.get("reverse")).into()),
                        ],
                    );
                } else {
                    need(num(f.get("angle"), 1e-3, 360.0), "model.file.bad.the_angle")?;
                    let axis = rd::read_dir(f.get("axis"), &c, false)?;
                    set_all(
                        &mut g,
                        vec![
                            ("seeds", Value::Array(jv::arr(f.get("seeds")).to_vec())),
                            ("axis", axis),
                            ("count", fv("count")),
                            ("angle", fv("angle")),
                            ("reverse", jv::is_true(f.get("reverse")).into()),
                        ],
                    );
                }
                rd::read_bodies(f, &mut g, &c)?;
            }
            "mirror" => {
                let body = jv::is_str(f.get("seeds"), "body");
                let ok = body || jv::as_arr(f.get("seeds")).is_some_and(|a| a.iter().all(|s| s.as_str().is_some_and(|s| ids.contains(s))));
                need(ok, "model.file.bad.what_to_mirror")?;
                let seeds = if body { "body".into() } else { Value::Array(jv::arr(f.get("seeds")).to_vec()) };
                let plane = rd::read_plane(f.get("plane"), &c, false)?;
                set_all(&mut g, vec![("seeds", seeds), ("plane", plane)]);
            }
            "fillet" | "chamfer" => {
                need(jv::as_arr(f.get("edges")).is_some_and(|a| a.len() <= 2000), "model.file.bad.its_edge_list")?;
                let mut edges = Vec::new();
                for e in jv::arr(f.get("edges")) {
                    let ok = jv::truthy(Some(e))
                        && jv::as_arr(e.get("faces")).is_some_and(|fs| {
                            fs.len() == 2
                                && fs.iter().all(|n| rd::good_name(Some(n)))
                                && fs.iter().all(|n| re::name_features(jv::as_str(Some(n)).unwrap_or("")).iter().all(|x| ids.contains(x)))
                        });
                    need(ok, "model.file.bad.an_edge_reference")?;
                    need(e.get("at").is_none() || rd::vec3(e.get("at")), "model.file.bad.an_edge_position")?;
                    let mut o = jv::obj(vec![("faces", Value::Array(jv::arr(e.get("faces")).to_vec()))]);
                    if jv::truthy(e.get("at")) {
                        jv::set(&mut o, "at", Value::Array(jv::arr(e.get("at")).to_vec()));
                    }
                    edges.push(o);
                }
                jv::set(&mut g, "edges", Value::Array(edges));
                let key = if ty == "fillet" { "r" } else { "d" };
                need(num(f.get(key), 1e-6, 1e5), if ty == "fillet" { "model.file.bad.the_radius" } else { "model.file.bad.the_distance" })?;
                jv::set(&mut g, key, fv(key));
                rd::read_design(f, &mut g, &c)?;
            }
            "form" | "patch" | "surfloft" | "stitch" | "thicken" | "offsetsurf" | "extendsurf" | "trimsurf" | "gordon" => {
                rd::read_surface(f, &mut g, &c)?
            }
            "plane" | "axis" | "point" | "sweep" | "loft" | "draft" => {
                rd::read_design(f, &mut g, &c)?;
            }
            "combine" | "movebody" | "scalebody" | "pathpattern" => {
                rd::read_bodies(f, &mut g, &c)?;
            }
            "sheetbase" | "sheetflange" | "sheetcontour" | "sheetmiter" | "sheethem" | "sheetjog" | "sheetbend" | "sheetcorner"
            | "sheetseam" | "sheetjoin" | "sheetrip" | "sheetform" | "sheetconvert" => {
                rd::read_sheet(f, &mut g, &c)?;
            }
            "rib" => {
                rd::read_rib(f, &mut g, &c)?;
            }
            "thread" => {
                rd::read_thread(f, &mut g, &c)?;
            }
            "dome" => {
                crate::dome::read_dome(f, &mut g, &c)?;
            }
            "knurl" => {
                crate::knurl::read_knurl(f, &mut g, &c)?;
            }
            "scaleface" => {
                crate::scaleface::read_scaleface(f, &mut g, &c)?;
            }
            "cornerrelief" => {
                crate::corner_relief::read_corner_relief(f, &mut g, &c)?;
            }
            "defeature" => {
                crate::defeature_model::read_defeature(f, &mut g, &c)?;
            }
            "emboss" => {
                let sk = sketch_ref(&out_feats)?;
                jv::set(&mut g, "sketch", sk);
                crate::emboss::read_emboss(f, &mut g, &c)?;
            }
            "gear" => {
                crate::gear::read_gear(f, &mut g, &c)?;
            }
            "helix" | "coil" => {
                crate::helix::read_helix(f, &mut g, &c)?;
            }
            "kerfbend" => {
                crate::kerfbend::read_kerfbend(f, &mut g, &c)?;
            }
            "deform" => {
                crate::deform_body::read_deform(f, &mut g, &c)?;
            }
            "lipgroove" => {
                crate::lipgroove::read_lipgroove(f, &mut g, &c)?;
            }
            "cutter" => {
                let sk = sketch_ref(&out_feats)?;
                jv::set(&mut g, "sketch", sk);
                crate::cutter::read_cutter(f, &mut g, &c)?;
            }
            "shell" => {
                need(jv::as_arr(f.get("faces")).is_some_and(|a| a.len() <= 500), "model.file.bad.its_face_list")?;
                let mut faces = Vec::new();
                for r in jv::arr(f.get("faces")) {
                    let ok = jv::truthy(Some(r))
                        && rd::good_name(r.get("name"))
                        && re::name_features(jv::s(r, "name")).iter().all(|x| ids.contains(x));
                    need(ok, "model.file.bad.a_face_reference")?;
                    need(r.get("at").is_none() || rd::vec3(r.get("at")), "model.file.bad.a_face_position")?;
                    let mut o = jv::obj(vec![("name", r.get("name").cloned().unwrap_or(Value::Null))]);
                    if jv::truthy(r.get("at")) {
                        jv::set(&mut o, "at", Value::Array(jv::arr(r.get("at")).to_vec()));
                    }
                    faces.push(o);
                }
                jv::set(&mut g, "faces", Value::Array(faces));
                need(num(f.get("t"), 1e-6, 1e5), "model.file.bad.the_thickness")?;
                set_all(&mut g, vec![("t", fv("t")), ("outward", jv::is_true(f.get("outward")).into())]);
            }
            "import" => {
                if let Some(mesh_v) = f.get("mesh") {
                    // a body from a mesh (D7.49): the mesh checked in full, then the small fields
                    need(!jv::truthy(f.get("step")), "model.file.bad.its_mesh")?;
                    let dm = match crate::mesh_import::decode_mesh(mesh_v) {
                        Ok(d) => d,
                        Err(_) => return Err(t("model.file.bad.its_mesh", &[("name", F::from(fname.as_str()))])),
                    };
                    let units_ok = match f.get("units") {
                        None => true,
                        Some(Value::String(u)) => matches!(u.as_str(), "um" | "mm" | "cm" | "m" | "in" | "ft"),
                        _ => false,
                    };
                    need(units_ok, "model.file.bad.its_units")?;
                    need(f.get("op").is_none() || in_list(f.get("op"), &["add", "cut", "intersect"]), "model.file.bad.the_operation")?;
                    let mut mesh_out = jv::obj(vec![
                        ("nv", mesh_v.get("nv").cloned().unwrap_or(Value::Null)),
                        ("nt", mesh_v.get("nt").cloned().unwrap_or(Value::Null)),
                        ("v", mesh_v.get("v").cloned().unwrap_or(Value::Null)),
                        ("i", mesh_v.get("i").cloned().unwrap_or(Value::Null)),
                    ]);
                    if let Some((surfs, _)) = &dm.round {
                        jv::set(&mut mesh_out, "s", Value::Array(surfs.clone()));
                        if let Some(fstr) = mesh_v.get("f") {
                            jv::set(&mut mesh_out, "f", fstr.clone());
                        }
                    }
                    let units_out = f.get("units").and_then(Value::as_str).filter(|u| !u.is_empty()).unwrap_or("mm");
                    let op_out = f.get("op").and_then(Value::as_str).filter(|o| !o.is_empty()).unwrap_or("add");
                    let mut kv: Vec<(&str, Value)> = vec![
                        ("file", js::text(f.get("file"), 200).into()),
                        ("mesh", mesh_out),
                        ("units", units_out.into()),
                        ("up", if jv::is_str(f.get("up"), "y") { "y" } else { "z" }.into()),
                        ("op", op_out.into()),
                    ];
                    if jv::is_true(f.get("reference")) {
                        kv.push(("reference", true.into()));
                    }
                    set_all(&mut g, kv);
                    if let Some(link) = f.get("link").and_then(Value::as_str)
                        && (1..=200).contains(&link.len())
                        && link.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':' | b'{' | b'}' | b'-'))
                    {
                        jv::set(&mut g, "link", link.into());
                    }
                    if let Some(rep) = crate::mesh_import::read_report(f.get("report").unwrap_or(&Value::Null)) {
                        jv::set(&mut g, "report", crate::my_objects::report_json(&rep));
                    }
                    if let Some(arr) = f.get("userText").and_then(Value::as_array) {
                        let ut: Vec<Value> = arr
                            .iter()
                            .filter(|x| {
                                x.is_object() && x.get("key").is_some_and(Value::is_string) && x.get("value").is_some_and(Value::is_string)
                            })
                            .take(500)
                            .map(|x| {
                                let name_v = x.get("name").filter(|v| v.is_string());
                                jv::obj(vec![
                                    ("name", js::text(name_v, 120).into()),
                                    ("key", js::text(x.get("key"), 200).into()),
                                    ("value", js::text(x.get("value"), 4000).into()),
                                ])
                            })
                            .collect();
                        if !ut.is_empty() {
                            jv::set(&mut g, "userText", Value::Array(ut));
                        }
                    }
                    let nt = mesh_v.get("nt").and_then(Value::as_f64).unwrap_or(0.0) as usize;
                    let sty = crate::mesh_import::read_import_styles(f, nt);
                    if let Some(v) = sty.get("solids") {
                        jv::set(&mut g, "solids", v.clone());
                    }
                    if let Some(v) = sty.get("fcol") {
                        jv::set(&mut g, "fcol", v.clone());
                    }
                    if let Some(rs) = f.get("refSolids").and_then(Value::as_array) {
                        let solids_len = g.get("solids").and_then(Value::as_array).map_or(0, Vec::len);
                        if solids_len > 0 && jv::s(&g, "op") == "add" && !jv::is_true(g.get("reference")) {
                            let mut ks: Vec<i64> = Vec::new();
                            for k in rs {
                                if let Some(n) = k.as_f64()
                                    && n.is_finite()
                                    && n.fract() == 0.0
                                    && n >= 0.0
                                    && (n as usize) < solids_len
                                {
                                    let v = n as i64;
                                    if !ks.contains(&v) {
                                        ks.push(v);
                                    }
                                }
                            }
                            ks.sort_unstable();
                            if !ks.is_empty() && ks.len() < solids_len + 1 {
                                jv::set(&mut g, "refSolids", Value::Array(ks.into_iter().map(Value::from).collect()));
                            }
                        }
                    }
                } else {
                    let ok = match f.get("step") {
                        Some(Value::String(s)) => js::len16(s) <= 60 * 1024 * 1024 && js::trim_start(s).starts_with("ISO-10303-21;"),
                        _ => false,
                    };
                    need(ok, "model.file.bad.its_step_data")?;
                    set_all(
                        &mut g,
                        vec![
                            ("file", js::text(f.get("file"), 200).into()),
                            ("step", fv("step")),
                            ("up", if jv::is_str(f.get("up"), "y") { "y" } else { "z" }.into()),
                        ],
                    );
                }
            }
            _ => {}
        }
        ids.insert(fid.clone());
        types.insert(fid.clone(), ty.clone());
        max_n = js::max(max_n, js::str_num(fid.get(1..).unwrap_or("")));
        out_feats.push(g);
    }
    jv::set(&mut part, "features", Value::Array(out_feats));
    jv::set(&mut part, "seq", jv::num(max_n + 1.0));
    if !jv::nullish(j.get("drawing")) {
        let d = read_drawing(j.get("drawing"))?;
        jv::set(&mut part, "drawing", d);
    }
    if !jv::nullish(j.get("studies")) {
        if let Some(st) = read_studies(j.get("studies"))? {
            jv::set(&mut part, "studies", st);
        }
    }
    if !jv::nullish(j.get("material")) {
        let m = bom::read_material(j.get("material"))?;
        jv::set(&mut part, "material", m.unwrap_or(Value::Null));
    }
    // ORS4.16: how it mates in an assembly, and a standard part
    if let Some(raw) = j.get("mate").filter(|v| !v.is_null()) {
        let c2 = Ctx { ids: &ids, types: &types, any_id: false };
        if let Some(mr) = crate::mate_read::read_mate(Some(raw), &c2) {
            jv::set(&mut part, "mate", mr);
        }
    }
    if let Some(raw) = j.get("stdPart").filter(|v| !v.is_null())
        && let Some(sp) = crate::mate_read::read_std_part(Some(raw))
    {
        jv::set(&mut part, "stdPart", sp);
    }
    // 0.14 MW.454: the ordering code and its template (no version bump: an older PartCraft ignores the key)
    if let Some(raw) = j.get("codePart").filter(|v| !v.is_null()) {
        let cp = crate::code_template::read_code_part(Some(raw));
        if !cp.is_null() {
            jv::set(&mut part, "codePart", cp);
        }
    }
    if j.get("codeTemplates").is_some_and(Value::is_array) {
        let ct = crate::code_template::read_templates(j.get("codeTemplates"));
        if !ct.is_empty() {
            jv::set(&mut part, "codeTemplates", Value::Array(ct));
        }
    }
    // 0.14 MW.206: reference pictures (never part of the solid)
    if let Some(raw) = j.get("refpics").filter(|v| !v.is_null()) {
        let rp = crate::refpic_file::read_ref_pics(Some(raw), j.get("refpicData"));
        let rf = rp.get("refpics").cloned().unwrap_or(Value::Null);
        if !rf.is_null() {
            jv::set(&mut part, "refpics", rf);
            jv::set(&mut part, "refpicData", rp.get("refpicData").cloned().unwrap_or(Value::Null));
        }
    }
    if let Some(bi) = j.get("bodyInfo").filter(|v| !v.is_null())
        && let Some(v) = rd::read_body_info(bi, &ids)?
    {
        jv::set(&mut part, "bodyInfo", v);
    }
    // 0.14 MW.418: the file's colours of an imported STEP are not shown
    if j.get("fileColours") == Some(&Value::Bool(false)) {
        jv::set(&mut part, "fileColours", false.into());
    }
    // 0.13 ORS4.45: exports leave hidden bodies out
    if j.get("exportVisibleOnly") == Some(&Value::Bool(true)) {
        jv::set(&mut part, "exportVisibleOnly", true.into());
    }
    if let Some(raw) = j.get("params").filter(|v| !v.is_null())
        && let Some(p) = params_part::read_part_params(raw, &part)?
    {
        jv::set(&mut part, "params", p.to_json());
    }
    if let Some(raw) = j.get("configs").filter(|v| !v.is_null()) {
        let pp = part.get("params").map(crate::params::Params::from_json);
        if let Some(cf) = configs::read_configs(Some(raw), pp.as_ref())? {
            jv::set(&mut part, "configs", cf.to_json());
        }
    }
    // 0.14 MW.145 (no version bump: an older reader ignores the key)
    if let Some(raw) = j.get("rules").filter(|v| !v.is_null())
        && let Some(rl) = config_rules::read_rules(Some(raw))?
    {
        jv::set(&mut part, "rules", config_rules::rules_to_json(&rl));
    }
    // 0.14 MW.256: the unit Measure answers in (no file version: an older reader ignores the key)
    if let Some(raw) = j.get("measureUnits").filter(|v| !v.is_null())
        && let Some(u) = crate::drawing_units::read_units(Some(raw))
    {
        jv::set(&mut part, "measureUnits", u.to_json());
    }
    // 0.14 MW.358: the unit the size boxes show and take (no file version: an older reader ignores the key)
    if let Some(raw) = j.get("sizeUnits").filter(|v| !v.is_null())
        && let Some(u) = crate::drawing_units::read_units(Some(raw))
        && u.unit != "mm"
    {
        jv::set(&mut part, "sizeUnits", u.to_json());
    }
    // 0.14 MW.157: the last choices of Save as a web page
    if let Some(raw) = j.get("webPage").filter(|v| !v.is_null())
        && let Some(wp) = clean_web_page(Some(raw))
    {
        jv::set(&mut part, "webPage", wp);
    }
    // 0.14 MW.263: the last parameter sweep's settings
    if let Some(raw) = j.get("paramSweep").filter(|v| !v.is_null())
        && let Some(ps) = clean_param_sweep(Some(raw))
    {
        jv::set(&mut part, "paramSweep", ps);
    }
    // 0.14 MW.160: views saved by name (no file version: an older reader ignores the key)
    if let Some(raw) = j.get("savedViews").filter(|v| !v.is_null()) {
        let sv = crate::named_views::read_views(Some(raw));
        if sv.get("bad") != Some(&Value::Bool(true)) {
            let views = jv::arr(sv.get("views")).to_vec();
            if !views.is_empty() {
                jv::set(&mut part, "savedViews", Value::Array(views));
                let ids_b = ids.clone();
                let body = move |id: &str| crate::re::body_features(id).iter().all(|x| ids_b.contains(x));
                let ids_s = ids.clone();
                let sketch = move |id: &str| ids_s.contains(id);
                crate::named_views::clean_views(&mut part, Some(&body), Some(&sketch));
            }
        }
    }
    // 0.14 MW.295: the Deleted items list
    if j.get("deleted").is_some() {
        let dl = clean_deleted(j.get("deleted"));
        if !dl.is_empty() {
            jv::set(&mut part, "deleted", Value::Array(dl));
        }
    }
    // 0.14 MW.590: Export on every save
    if let Some(eos) = clean_export_on_save(j.get("exportOnSave"))
        && eos.get("on") == Some(&Value::Bool(true))
    {
        jv::set(&mut part, "exportOnSave", eos);
    }
    // 0.14 MW.239: print findings kept with the part
    if let Some(raw) = j.get("printFindings").filter(|v| !v.is_null())
        && let Some(pf) = clean_kept(Some(raw))
    {
        jv::set(&mut part, "printFindings", pf);
    }
    // 0.13 MW.52: what the part must stay true to
    if let Some(raw) = j.get("expects").filter(|v| !v.is_null()) {
        let ex = crate::expect::clean_expects(Some(raw));
        if !ex.is_empty() {
            jv::set(&mut part, "expects", Value::Array(ex));
        }
    }
    // 0.14 MW.294: the Check sheet metal limits table and stock size
    if let Some(raw) = j.get("sheetCheck").filter(|v| !v.is_null())
        && let Some(sc) = crate::sheet_limits::clean_sheet_check(Some(raw))
    {
        jv::set(&mut part, "sheetCheck", sc);
    }
    // 0.14 MW.361: the part's own rule sets
    if let Some(raw) = j.get("makeRules").filter(|v| !v.is_null()) {
        let ml = crate::make_rules::clean_sets(Some(raw));
        if !ml.is_empty() {
            jv::set(&mut part, "makeRules", Value::Array(ml));
        }
    }
    if !jv::nullish(j.get("notes")) {
        let nl = crate::part_notes::clean_notes(j.get("notes"));
        if !nl.is_empty() {
            jv::set(&mut part, "notes", Value::Array(nl));
        }
    }
    if !jv::nullish(j.get("stock")) {
        let st = crate::nest_stock::clean_stock(j.get("stock"));
        if !jv::arr(st.get("items")).is_empty() {
            jv::set(&mut part, "stock", st);
        }
    }
    if !jv::nullish(j.get("laser")) {
        let lj = crate::laser::clean_job(j.get("laser"));
        if !jv::arr(lj.get("layers")).is_empty() {
            jv::set(&mut part, "laser", lj);
        }
    }
    // 0.14 MW.177: the nozzle width, mm (no file version: an older reader ignores the key)
    if let Some(n) = j.get("nozzle").and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.1 && *x <= 2.0) {
        jv::set(&mut part, "nozzle", jv::num(n));
    }
    // 0.14 MW.369: the printer, nozzle and material kept with the part
    if let Some(raw) = j.get("printChoice").filter(|v| !v.is_null()) {
        let pc = crate::print_lists::clean_choice(Some(raw));
        if !pc.is_null() {
            jv::set(&mut part, "printChoice", pc);
        }
    }
    // 0.14 MW.176 (after params: an equation keeps its thread; no file version: an older reader ignores the key)
    if crate::threads::good_print_clearance(j.get("printClearance")) {
        let pc = j.get("printClearance").and_then(Value::as_f64).unwrap_or(0.0);
        jv::set(&mut part, "printClearance", jv::num(pc));
        crate::threads::sync_clearance(&mut part, Some(pc), None);
    }
    match j.get("rollback") {
        None | Some(Value::Null) => jv::set(&mut part, "rollback", Value::Null),
        Some(v) => {
            if let Some(r) = jv::int(Some(v))
                && r >= 0.0
                && r < js::f(features(&part).len())
            {
                jv::set(&mut part, "rollback", jv::num(r));
            }
        }
    }
    Ok(part)
}

/// `readStudies(s, part, ids)` with the Manufacture workspace's reader registered (cam.js `readStudy` for the
/// `manufacture` key; a key nobody reads is refused).
fn read_studies(s: Option<&Value>) -> Result<Option<Value>, String> {
    let Some(o) = s.and_then(Value::as_object) else { return Err(t("model.part.file.studies_bad", &[])) };
    if o.is_empty() {
        return Ok(None);
    }
    if o.len() > 32 {
        return Err(t("model.part.file.too_many_studies", &[]));
    }
    let mut out = jv::obj(vec![]);
    for (k, v) in o {
        if !re::study_key(k) || k != "manufacture" {
            return Err(t("model.part.file.unknown_study", &[("key", F::S(js::slice16(&js::strip_ctrl(k), 40)))]));
        }
        let clean = crate::cam::read_study(Some(v))?;
        if !clean.is_null() {
            jv::set(&mut out, k, clean);
        }
    }
    if out.as_object().is_some_and(|m| !m.is_empty()) { Ok(Some(out)) } else { Ok(None) }
}

/// `readDrawing(d)`.
pub fn read_drawing(d: Option<&Value>) -> Result<Value, String> {
    let Some(d) = d.filter(|d| jv::truthy(Some(d)) && jv::is_obj_like(Some(d))) else { return Err(t("model.part.file.drawing_bad", &[])) };
    let mut out = jv::obj(vec![("section", Value::Null), ("detail", Value::Null), ("notes", Value::Array(Vec::new()))]);
    if let Some(s) = d.get("section").filter(|s| jv::truthy(Some(s))) {
        let of_ok = s.get("of").and_then(Value::as_str).is_some_and(|o| DRAWING_VIEWS.contains(&o));
        if !of_ok || (s.get("at").is_some() && !num(s.get("at"), -1e9, 1e9)) {
            return Err(t("model.part.file.section_bad", &[]));
        }
        let mut sec = jv::obj(vec![("of", s.get("of").cloned().unwrap_or(Value::Null))]);
        if s.get("at").is_some() {
            jv::set(&mut sec, "at", s.get("at").cloned().unwrap_or(Value::Null));
        }
        jv::set(&mut out, "section", sec);
    }
    if let Some(dt) = d.get("detail").filter(|s| jv::truthy(Some(s))) {
        let of_ok = dt.get("of").and_then(Value::as_str).is_some_and(|o| DRAWING_VIEWS.contains(&o) || o == "section");
        let at_ok = jv::as_arr(dt.get("at")).is_some_and(|a| a.len() == 2 && a.iter().all(|v| num(Some(v), -1e9, 1e9)));
        let sc_ok = jv::as_num(dt.get("scale")).is_some_and(|s| DETAIL_SCALES.contains(&s));
        if !of_ok || !at_ok || !num(dt.get("r"), 1e-3, 1e6) || !sc_ok {
            return Err(t("model.part.file.detail_bad", &[]));
        }
        jv::set(
            &mut out,
            "detail",
            jv::obj(vec![
                ("of", dt.get("of").cloned().unwrap_or(Value::Null)),
                ("at", Value::Array(jv::arr(dt.get("at")).to_vec())),
                ("r", dt.get("r").cloned().unwrap_or(Value::Null)),
                ("scale", dt.get("scale").cloned().unwrap_or(Value::Null)),
            ]),
        );
    }
    if d.get("notes").is_some() {
        let notes = gdt::read_notes(d.get("notes"))?;
        jv::set(&mut out, "notes", Value::Array(notes));
    }
    if let Some(s) = d.get("sheet").filter(|v| !v.is_null()) {
        let k = s.as_str().filter(|k| SHEET_KEYS.contains(k));
        let Some(k) = k else { return Err(t("file.drawing.sheet_bad", &[])) };
        if k != "a3" {
            jv::set(&mut out, "sheet", k.into());
        }
    }
    if let Some(tt) = d.get("title").filter(|v| !v.is_null()) {
        let Some(to) = tt.as_object() else { return Err(t("file.drawing.title_bad", &[])) };
        let mut o = jv::obj(vec![]);
        for (k, max) in TITLE_FIELDS {
            let v = to.get(k);
            match v {
                None | Some(Value::Null) => continue,
                Some(Value::String(s)) if s.is_empty() => continue,
                Some(Value::String(s)) => {
                    let c = js::trim(&js::slice16(&js::strip_ctrl(s), max)).to_string();
                    if k == "date" && !c.is_empty() && !re::ymd(&c) {
                        return Err(t("file.drawing.date_bad", &[]));
                    }
                    if !c.is_empty() {
                        jv::set(&mut o, k, c.into());
                    }
                }
                Some(_) => return Err(t("file.drawing.title_bad", &[])),
            }
        }
        if o.as_object().is_some_and(|m| !m.is_empty()) {
            jv::set(&mut out, "title", o);
        }
    }
    if let Some(h) = d.get("holeTable").filter(|v| !v.is_null()) {
        let ok = jv::is_obj_like(Some(h)) && h.get("view").and_then(Value::as_str).is_some_and(|v| DRAWING_VIEWS.contains(&v));
        if !ok {
            return Err(t("file.drawing.holes_bad", &[]));
        }
        jv::set(&mut out, "holeTable", jv::obj(vec![("view", h.get("view").cloned().unwrap_or(Value::Null))]));
    }
    if let Some(r) = d.get("revisions").filter(|v| !v.is_null()) {
        let Some(list) = r.as_array().filter(|a| a.len() <= MAX_REVISIONS) else { return Err(t("file.drawing.revisions_bad", &[])) };
        let mut rs = Vec::new();
        for x in list {
            let fields_ok = ["rev", "desc", "date", "by"].iter().all(|k| matches!(x.get(*k), None | Some(Value::String(_))));
            if !jv::truthy(Some(x)) || !jv::is_obj_like(Some(x)) || !fields_ok {
                return Err(t("file.drawing.revisions_bad", &[]));
            }
            let cl = |k: &str, m: usize| js::trim(&js::text(x.get(k), m)).to_string();
            let date = cl("date", 10);
            if !date.is_empty() && !re::ymd(&date) {
                return Err(t("file.drawing.date_bad", &[]));
            }
            rs.push(jv::obj(vec![
                ("rev", cl("rev", 8).into()),
                ("desc", cl("desc", 120).into()),
                ("date", date.into()),
                ("by", cl("by", 40).into()),
            ]));
        }
        if !rs.is_empty() {
            jv::set(&mut out, "revisions", Value::Array(rs));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_reader_reads_a_mesh_import_and_refuses_bad_ones() {
        let item = serde_json::json!({"name": "Boxy", "body": {"type": "box", "w": 10, "d": 20, "h": 5}});
        let prep = crate::my_objects::prepare_use_part(&item, "Boxy", true)
            .unwrap_or(crate::my_objects::UsePartPrepared { name: String::new(), props: Value::Null });
        let mut f = serde_json::json!({"id": "f1", "type": "import", "name": "Imported"});
        if let Some(o) = prep.props.as_object() {
            for (k, v) in o {
                jv::set(&mut f, k, v.clone());
            }
        }
        let raw = serde_json::json!({
            "format": "partcraft", "version": 2, "name": "X", "units": "mm", "resolution": 32, "seq": 2,
            "features": [f]
        });
        let part = read_part(&raw).unwrap_or(Value::Null);
        let got = features(&part).first().cloned().unwrap_or(Value::Null);
        assert_eq!(jv::s(&got, "type"), "import");
        assert_eq!(jv::s(&got, "file"), "Boxy.item.json");
        assert_eq!(jv::s(&got, "units"), "mm");
        assert_eq!(jv::s(&got, "up"), "z");
        assert_eq!(jv::s(&got, "op"), "add");
        assert_eq!(got.get("mesh").and_then(|m| m.get("nt")).and_then(Value::as_f64), Some(12.0));
        assert_eq!(got.get("report").and_then(|r| r.get("closed")), Some(&Value::Bool(true)));
        assert_eq!(got.get("report").and_then(|r| r.get("triangles")).and_then(Value::as_f64), Some(12.0));
        // bad mesh, bad units, bad op, mesh with STEP text, and bad report fields
        let err = |raw: Value| read_part(&raw).err();
        let mk = |f: Value| serde_json::json!({"format": "partcraft", "version": 2, "name": "X", "features": [f]});
        let bad_mesh = serde_json::json!({"id": "f1", "type": "import", "mesh": {"nv": 1, "nt": 1, "v": "", "i": ""}});
        assert_eq!(err(mk(bad_mesh)), Some(t("model.file.bad.its_mesh", &[("name", F::from("f1"))])));
        let mut u = f.clone();
        jv::set(&mut u, "units", "furlong".into());
        assert_eq!(err(mk(u)), Some(t("model.file.bad.its_units", &[("name", F::from("Imported"))])));
        let mut o = f.clone();
        jv::set(&mut o, "op", "new".into());
        assert_eq!(err(mk(o)), Some(t("model.file.bad.the_operation", &[("name", F::from("Imported"))])));
        let mut st = f.clone();
        jv::set(&mut st, "step", "ISO-10303-21;\n".into());
        assert_eq!(err(mk(st)), Some(t("model.file.bad.its_mesh", &[("name", F::from("Imported"))])));
        // the round surfaces, link, user text and styles check out as saved
        let mut styled = f.clone();
        jv::set(&mut styled, "link", "a/b".into());
        jv::set(&mut styled, "userText", serde_json::json!([{"name": "n", "key": "k", "value": "v"}, {"key": 1}]));
        let part = read_part(&mk(styled)).unwrap_or(Value::Null);
        let got = features(&part).first().cloned().unwrap_or(Value::Null);
        assert!(got.get("link").is_none(), "a link with / is not kept");
        assert_eq!(jv::arr(got.get("userText")).len(), 1);
        let mut styled2 = f.clone();
        jv::set(&mut styled2, "link", "abc.1:x-{y}".into());
        let part = read_part(&mk(styled2)).unwrap_or(Value::Null);
        assert_eq!(jv::s(features(&part).first().unwrap_or(&Value::Null), "link"), "abc.1:x-{y}");
    }
    #[test]
    fn part_reader_reads_code_templates_and_laser() {
        let tpl =
            serde_json::json!({"name": "Tpl", "target": {"kind": "standard", "family": "bolt"}, "fields": [{"kind": "text", "text": "M"}]});
        let tpl_bad = serde_json::json!({"name": "Bad"});
        let mut raw = serde_json::json!({"format": FORMAT, "version": 2, "name": "P", "features": []});
        jv::set(&mut raw, "codeTemplates", serde_json::json!([tpl, tpl_bad]));
        jv::set(
            &mut raw,
            "laser",
            serde_json::json!({"machine": {}, "layers": [{"name": "Cut1", "mode": "cut"}, {"name": "", "mode": "cut"}]}),
        );
        jv::set(
            &mut raw,
            "notes",
            serde_json::json!([
                {"id": "n1", "n": 1, "text": "hello", "on": {"kind": "face", "ref": {"name": "f1.side", "at": [0, 0, 0]}}, "at": [1, 2, 3]},
                {"id": "n2", "n": 2, "text": 5, "on": {"kind": "face", "ref": {"name": "f1.side", "at": [0, 0, 0]}}, "at": [1, 2, 3]}
            ]),
        );
        let part = read_part(&raw).expect("reads");
        assert_eq!(part.pointer("/codeTemplates/0/name"), Some(&serde_json::json!("Tpl")));
        assert_eq!(jv::arr(part.get("codeTemplates")).len(), 1);
        assert_eq!(part.pointer("/laser/layers/0/name"), Some(&serde_json::json!("Cut1")));
        assert_eq!(jv::arr(part.pointer("/laser/layers")).len(), 1);
        assert_eq!(jv::arr(part.get("notes")).len(), 1);
        assert_eq!(part.pointer("/notes/0/id"), Some(&serde_json::json!("n1")));
        let mut bad = serde_json::json!({"format": FORMAT, "version": 2, "name": "P", "features": []});
        jv::set(&mut bad, "codeTemplates", serde_json::json!([tpl_bad]));
        jv::set(&mut bad, "laser", serde_json::json!({"machine": {}, "layers": []}));
        jv::set(
            &mut bad,
            "notes",
            serde_json::json!([{"id": "n2", "n": 2, "text": 5, "on": {"kind": "face", "ref": {"name": "f1.side", "at": [0, 0, 0]}}, "at": [1, 2, 3]}]),
        );
        let part2 = read_part(&bad).expect("reads");
        assert!(part2.get("codeTemplates").is_none());
        assert!(part2.get("laser").is_none());
        assert!(part2.get("notes").is_none());
    }
    fn merge(base: Value, extra: Value) -> Value {
        let mut m = base.as_object().unwrap().clone();
        if let Some(e) = extra.as_object() {
            for (k, v) in e {
                m.insert(k.clone(), v.clone());
            }
        }
        Value::Object(m)
    }

    #[test]
    fn part_extra_keys_match_the_js_under_node() {
        // the hashes of `node tests/asm_part_extra_oracle.mjs <js-apps>/partcraft/app`
        use serde_json::json;
        let fnv = |s: &str| -> String {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in s.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x100_0000_01b3);
            }
            format!("{h:016x}")
        };
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let base = json!({"format": "partcraft", "version": 2, "name": "P", "features": []});
        let r = |extra: Value| -> Value {
            let mut o = base.clone();
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut o, k, v.clone());
                }
            }
            read_part(&o).expect("reads")
        };
        check("base", &r(json!({})), "5344f5b06c6e9ea7");
        check(
            "fileColours",
            &Value::Array(vec![
                r(json!({"fileColours": true})),
                r(json!({"fileColours": false})),
                r(json!({"fileColours": 0})),
                r(json!({"fileColours": "false"})),
                r(json!({"fileColours": null})),
                r(json!({"fileColours": false, "exportVisibleOnly": true})),
            ]),
            "b8cd9339118592f3",
        );
        check(
            "export",
            &Value::Array(vec![
                r(json!({"exportVisibleOnly": false})),
                r(json!({"exportVisibleOnly": true})),
                r(json!({"exportVisibleOnly": 1})),
                r(json!({"exportVisibleOnly": "true"})),
                r(json!({"exportVisibleOnly": {}})),
                r(json!({"exportVisibleOnly": null})),
            ]),
            "6dd6cc22334c5763",
        );
        check(
            "nozzle",
            &Value::Array(vec![
                r(json!({"nozzle": 0.4})),
                r(json!({"nozzle": 0.1})),
                r(json!({"nozzle": 2})),
                r(json!({"nozzle": 0.09})),
                r(json!({"nozzle": 2.01})),
                r(json!({"nozzle": "0.4"})),
                r(json!({"nozzle": null})),
                r(json!({"nozzle": true})),
                r(json!({"nozzle": 1.5})),
                r(json!({"nozzle": 0})),
            ]),
            "7d16f2a434d319ba",
        );
        check(
            "measure",
            &Value::Array(vec![
                r(json!({"measureUnits": {"unit": "in"}})),
                r(json!({"measureUnits": {"unit": "mm"}})),
                r(json!({"measureUnits": {"unit": "mm", "dual": true}})),
                r(json!({"measureUnits": {"unit": "in", "style": "fraction", "step": 8, "dual": true}})),
                r(json!({"measureUnits": {"unit": "ftin", "style": "fraction"}})),
                r(json!({"measureUnits": {"unit": "in", "style": "bad"}})),
                r(json!({"measureUnits": {"unit": "in", "step": 3}})),
                r(json!({"measureUnits": {"unit": "x"}})),
                r(json!({"measureUnits": {"unit": "in", "style": "decimal", "step": 16}})),
                r(json!({"measureUnits": {}})),
                r(json!({"measureUnits": null})),
                r(json!({"measureUnits": "in"})),
            ]),
            "db7d567a2a1fc766",
        );
        check(
            "size",
            &Value::Array(vec![
                r(json!({"measureUnits": {"unit": "in"}, "sizeUnits": {"unit": "in"}})),
                r(json!({"measureUnits": {"unit": "mm"}, "sizeUnits": {"unit": "mm"}})),
                r(json!({"measureUnits": {"unit": "mm", "dual": true}, "sizeUnits": {"unit": "mm", "dual": true}})),
                r(json!({"measureUnits": null, "sizeUnits": {"unit": "ftin", "style": "fraction", "step": 16}})),
                r(
                    json!({"measureUnits": {"unit": "in", "dual": true}, "sizeUnits": {"unit": "in", "style": "fraction", "step": 8, "dual": true}}),
                ),
            ]),
            "0a79173190270847",
        );
        check(
            "all",
            &r(
                json!({"fileColours": false, "exportVisibleOnly": true, "measureUnits": {"unit": "in", "style": "fraction", "step": 8, "dual": true}, "sizeUnits": {"unit": "in", "style": "fraction", "step": 8, "dual": true}, "nozzle": 0.4}),
            ),
            "5518aedcf786028a",
        );
        assert!(bad.is_empty(), "{bad:?}");
    }
    #[test]
    fn part_keep_keys_match_the_js_under_node() {
        // the hashes of `node tests/asm_part_keep_oracle.mjs <js-apps>/partcraft/app`
        use serde_json::json;
        let fnv = |s: &str| -> String {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in s.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x100_0000_01b3);
            }
            format!("{h:016x}")
        };
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let base = json!({"format": "partcraft", "version": 2, "name": "P", "features": []});
        let r = |extra: Value| -> Value {
            let mut o = base.clone();
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut o, k, v.clone());
                }
            }
            read_part(&o).expect("reads")
        };
        let cv: Vec<Value> = vec![
            json!(null),
            json!({}),
            json!({"len": 0.2, "dens": 32}),
            json!({"len": 1, "dens": 300}),
            json!({"len": -1, "dens": 5}),
            json!({"len": 0.123456789, "dens": 64.5}),
            json!({"len": "0.2", "dens": null}),
            json!({"len": 0.005, "dens": 10.4}),
            json!([]),
            json!("x"),
            json!(0),
            json!({"len": 0.5}),
        ];
        check("combView", &Value::Array(cv.into_iter().map(|c| r(json!({"combView": c}))).collect()), "2c7d3dd7385491b8");
        check(
            "mirrored",
            &Value::Array(
                [json!(true), json!(false), json!(1), json!("true"), json!(null)].into_iter().map(|m| r(json!({"mirrored": m}))).collect(),
            ),
            "ca4e8f4163954613",
        );
        let pick = |extra: Value| -> Value {
            let mut p = json!({"name": "a", "min": 0, "max": 10, "steps": 5});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut p, k, v.clone());
                }
            }
            p
        };
        let wp = vec![
            json!(null),
            json!({}),
            json!({"mode": "configs", "configs": ["A", "", "B", 5]}),
            json!({"mode": "sliders", "picks": [pick(json!({})), pick(json!({"name": ""})), pick(json!({"min": "0"})), pick(json!({"max": 1e13})), pick(json!({"steps": 1})), pick(json!({"steps": 13})), pick(json!({"steps": 5.5})), pick(json!({"name": format!("ba\u{1}d{}", "x".repeat(90)), "min": -5, "max": 5, "steps": 12})), pick(json!({"name": "b"})), pick(json!({"name": "c"}))]}),
            json!({"mode": "other", "picks": [pick(json!({"name": "ok"}))]}),
            json!({"configs": ["C"]}),
            json!({"picks": [pick(json!({"name": "n"}))], "configs": ["D", "E"]}),
            json!([]),
            json!("x"),
            json!(5),
        ];
        check("webPage", &Value::Array(wp.into_iter().map(|w| r(json!({"webPage": w}))).collect()), "4a68f4b06971293a");
        let sw = vec![
            json!(null),
            json!({}),
            json!({"specs": []}),
            json!({"specs": [{"name": "a", "mode": "list", "start": 1, "end": 2, "steps": 3, "list": "1,2"}, {"name": "b"}, {"name": ""}, 5, {"name": "c", "mode": "x", "start": null, "list": "x".repeat(3000)}, {"name": format!("d{}", "y".repeat(50)), "mode": "list", "start": null, "end": "e".repeat(50), "steps": 1234567, "list": "l".repeat(2010)}]}),
            json!({"specs": [{"name": "a\u{1}b"}]}),
            json!([]),
            json!("x"),
        ];
        check("sweep", &Value::Array(sw.into_iter().map(|w| r(json!({"paramSweep": w}))).collect()), "f2abaf2e1c1516a4");
        let eos = vec![
            json!(null),
            json!({}),
            json!([]),
            json!("x"),
            json!({"on": true, "formats": ["stl", "step", "stl", "bad"]}),
            json!({"on": true, "formats": ["step"], "pattern": "\\my/{name}-{sheet}\u{1}"}),
            json!({"on": true, "formats": ["pdf"], "pattern": "no placeholder"}),
            json!({"on": true, "formats": ["stl"]}),
            json!({"on": false, "formats": ["step"]}),
            json!({"on": 1, "formats": ["step"]}),
            json!({"on": true, "formats": []}),
            json!({"on": true, "formats": "step"}),
            json!({"on": true, "formats": ["3mf", "dxf"], "pattern": format!("{}{{name}}", "x".repeat(130))}),
        ];
        check("exportOnSave", &Value::Array(eos.into_iter().map(|w| r(json!({"exportOnSave": w}))).collect()), "52c8f5e57a8526f3");
        let item = |extra: Value| -> Value {
            let mut it =
                json!({"f": {"id": "f1", "type": "extrude", "name": "E1", "depth": 5, "nested": {"a": [1, 2]}}, "after": "f0", "index": 5});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut it, k, v.clone());
                }
            }
            it
        };
        let mut mk_items = |pairs: Vec<Value>| -> Value { Value::Array(pairs) };
        let del = vec![
            json!(null),
            json!({}),
            json!("x"),
            mk_items(vec![
                json!({"id": "d1", "at": "2026-12-07T10:00:00Z", "items": [item(json!({})), item(json!({"f": {"id": "f2", "type": "sketch", "name": "S"}, "after": "bad", "index": -1})), item(json!({"f": {"id": "f3", "type": "extrude", "name": "E3"}, "after": null, "index": 100000})), item(json!({"f": {"id": "f4", "type": "extrude", "name": "E4"}, "after": "f9", "index": 1.5}))]}),
            ]),
            mk_items(vec![
                json!({"id": "d2", "at": "2026-12-07T10:00:00+02:00", "items": [item(json!({}))]}),
                json!({"id": "d3", "at": "2026-12-07", "items": [item(json!({}))]}),
                json!({"id": "d4", "at": "2026-12-07T10:00:00.5Z", "items": [item(json!({}))]}),
            ]),
            mk_items(vec![
                json!({"id": "d5", "at": "2026-12-07T10:00:00.123Z", "items": [item(json!({}))]}),
                json!({"id": "d5", "at": "2026-12-07T10:00:00Z", "items": [item(json!({}))]}),
            ]),
            mk_items(vec![
                json!({"id": "bad", "at": "2026-12-07T10:00:00Z", "items": [item(json!({}))]}),
                json!({"id": "d6", "at": "not a date", "items": [item(json!({}))]}),
                json!({"id": "d7", "at": "2026-12-07T10:00:00Z", "items": []}),
                json!({"id": "d8", "at": "2026-12-07T10:00:00Z", "items": [item(json!({"f": {"id": "x1", "type": "extrude", "name": "E"}}))]}),
                json!({"id": "d9", "at": "2026-12-07T10:00:00Z", "items": [item(json!({"f": {"id": "f5", "type": 5, "name": "E"}}))]}),
                json!({"id": "d10", "at": "2026-12-07T10:00:00Z", "items": [item(json!({"f": []}))]}),
                json!({"id": "d11", "at": "2026-12-07T10:00:00Z", "items": [item(json!({})), item(json!({"f": {"id": "f6", "type": "extrude"}}))]}),
                json!({"id": "d12", "at": "2026-12-07T10:00:00Z", "items": [item(json!({"f": {"id": "f7", "type": "extrude", "name": "ok"}}))]}),
                json!(null),
                json!(5),
                json!({"id": "d13", "at": "2026-12-07T10:00:00Z", "items": [item(json!({})), item(json!({"f": {"id": "f8", "type": "extrude", "name": "ok2"}}))]}),
            ]),
        ];
        let mut del_all: Vec<Value> = del;
        let many: Vec<Value> = (0..52)
            .map(|i| json!({"id": format!("d{}", i + 1), "at": "2026-12-07T10:00:00Z", "items": [item(json!({"f": {"id": format!("f{}", i + 1), "type": "extrude", "name": format!("N{i}")}}))]}))
            .collect();
        del_all.push(Value::Array(many));
        check("deleted", &Value::Array(del_all.into_iter().map(|w| r(json!({"deleted": w}))).collect()), "d71924c985132032");
        let all = r(json!({
            "combView": {"len": 0.25, "dens": 100}, "mirrored": true, "webPage": {"mode": "configs", "picks": [pick(json!({"name": "p"}))]},
            "paramSweep": {"specs": [{"name": "a"}]}, "deleted": [{"id": "d1", "at": "2026-12-07", "items": [item(json!({}))]}],
            "exportOnSave": {"on": true, "formats": ["step"], "pattern": "{name}-{sheet}"}, "nozzle": 0.4
        }));
        check("all", &all, "a1ccb65b86283b9e");
        assert!(bad.is_empty(), "{bad:?}");
    }
    #[test]
    fn part_saved_views_match_the_js_under_node() {
        // the hashes of `node tests/asm_part_views_oracle.mjs <js-apps>/partcraft/app`
        use serde_json::json;
        let fnv = |s: &str| -> String {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in s.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x100_0000_01b3);
            }
            format!("{h:016x}")
        };
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let feats = json!([
            {"id": "f2", "type": "sketch", "name": "S", "plane": {"kind": "base", "name": "top"}, "sketch": {"entities": [], "constraints": []}},
            {"id": "f1", "type": "extrude", "name": "Base", "sketch": "f2", "op": "add", "end": "blind", "depth": 10},
            {"id": "f3", "type": "extrude", "name": "Second", "sketch": "f2", "op": "add", "end": "blind", "depth": 5}
        ]);
        let cam = |extra: Value| -> Value {
            let mut c = json!({"eye": [10, 20, 30], "target": [0, 0, 0], "up": [0, 1, 0], "half": 50, "lens": "perspective"});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut c, k, v.clone());
                }
            }
            c
        };
        let view = |extra: Value| -> Value {
            let mut v = json!({"id": "v1", "name": "Iso", "cam": cam(json!({})), "hide": {"bodies": ["f1", "f9", "x", "f1.f9", "f2", "f12", "f3.f2"], "sketches": ["f1", "f2", "bad", "f9"], "planes": true}});
            if let Some(e) = extra.as_object() {
                for (k, val) in e {
                    jv::set(&mut v, k, val.clone());
                }
            }
            v
        };
        let r = |extra: Value| -> Value {
            let mut o = json!({"format": "partcraft", "version": 2, "name": "P", "features": feats.clone()});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut o, k, v.clone());
                }
            }
            read_part(&o).expect("reads")
        };
        check("views", &r(json!({"savedViews": [view(json!({}))]})), "0c9ac7990d5253ea");
        check(
            "two",
            &r(
                json!({"savedViews": [view(json!({"id": "v1", "name": "Iso"})), view(json!({"id": "v2", "name": "Front", "cam": cam(json!({"eye": [0, 0, 100], "up": [0, 1, 0]})), "hide": {"bodies": [], "sketches": [], "planes": false}}))]}),
            ),
            "fd1cc1cf6e10375f",
        );
        check(
            "dupeName",
            &r(json!({"savedViews": [view(json!({"id": "v1", "name": "Same"})), view(json!({"id": "v2", "name": "Same"}))]})),
            "ad908f1535ee5928",
        );
        check(
            "hideAll",
            &r(json!({"savedViews": [view(json!({"hide": {"bodies": ["x", "y"], "sketches": [], "planes": true}}))]})),
            "f69bd17aef29f674",
        );
        let list_cases = vec![
            json!(null),
            json!([]),
            json!([view(json!({"id": "v1"})), view(json!({"id": "v1"}))]),
            json!([{"id": "v1", "name": "Iso"}]),
            json!([{"id": "v2", "name": "Iso", "cam": cam(json!({})), "hide": {"bodies": [], "sketches": [], "planes": true}}]),
            json!([view(json!({"hide": {"bodies": [], "sketches": [], "planes": "yes"}}))]),
            json!([view(json!({"cam": cam(json!({"half": 0}))}))]),
            json!([view(json!({"cam": cam(json!({"lens": "ortho"}))}))]),
            json!([view(json!({"name": ""}))]),
            json!("x"),
            json!({}),
        ];
        check("list", &Value::Array(list_cases.into_iter().map(|sv| r(json!({"savedViews": sv}))).collect()), "fa4dd552ac8c2096");
        check(
            "combined",
            &r(json!({
                "webPage": {"mode": "configs", "picks": [{"name": "a", "min": 0, "max": 1, "steps": 2}]}, "paramSweep": {"specs": [{"name": "a"}]},
                "savedViews": [view(json!({}))], "deleted": [{"id": "d1", "at": "2026-12-07", "items": [{"f": {"id": "f9", "type": "extrude", "name": "Gone"}, "after": null, "index": 0}]}],
                "exportOnSave": {"on": true, "formats": ["step"], "pattern": "{name}"}
            })),
            "425ab92a38d66bb8",
        );
        assert!(bad.is_empty(), "{bad:?}");
    }
    #[test]
    fn part_code_build_when_findings_match_the_js_under_node() {
        // the hashes of `node tests/asm_part_more_oracle.mjs <js-apps>/partcraft/app`
        use serde_json::json;
        let fnv = |s: &str| -> String {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in s.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x100_0000_01b3);
            }
            format!("{h:016x}")
        };
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let t1 = json!({
            "name": "T", "target": {"kind": "standard", "family": "bolt"},
            "fields": [
                {"kind": "text", "text": "M"},
                {"kind": "number", "sets": "d", "min": 1, "max": 20, "scale": 0.1, "decimals": 2, "digits": 2},
                {"kind": "text", "text": " "},
                {"kind": "choice", "sets": "len", "options": [{"code": "L", "value": 10}, {"code": "LL", "value": 20}, {"code": "s", "value": "short"}]},
                {"kind": "group", "optional": true, "fields": [{"kind": "text", "text": "-"}, {"kind": "number", "sets": "w", "min": 0, "max": 100, "step": 0.5}]}
            ]
        });
        let sketch = |id: &str, extra: Value| -> Value {
            let mut f = json!({"id": id, "type": "sketch", "name": format!("S{id}"), "plane": {"kind": "base", "name": "top"}, "sketch": {"entities": [], "constraints": []}});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut f, k, v.clone());
                }
            }
            f
        };
        let r = |extra: Value| -> Value {
            let mut o = json!({"format": "partcraft", "version": 2, "name": "P", "features": []});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut o, k, v.clone());
                }
            }
            read_part(&o).expect("reads")
        };
        let cp_cases = vec![
            json!(null),
            json!({}),
            json!([]),
            json!({"code": "M10 LL"}),
            json!({"template": t1, "code": "M10 LL"}),
            json!({"template": t1, "code": "M10 LL", "values": {"d": 12.5, "len": "x".repeat(30), "w": "bad"}}),
            json!({"template": t1, "code": "x".repeat(201)}),
            json!({"template": {"name": "bad"}, "code": "M10 LL"}),
            json!("x"),
        ];
        check("codePart", &Value::Array(cp_cases.into_iter().map(|cp| r(json!({"codePart": cp}))).collect()), "38c9a1a958a4877e");
        let bw = vec![
            sketch("f1", json!({})),
            sketch("f2", json!({"buildWhen": "x > 1"})),
            sketch("f3", json!({"buildWhen": "  a\u{1}b  "})),
            sketch("f4", json!({"buildWhen": 5})),
            sketch("f5", json!({"buildWhen": null})),
            sketch("f6", json!({"buildWhen": ""})),
            sketch("f7", json!({"buildWhen": "y".repeat(1200)})),
            sketch("f8", json!({"buildWhen": "ok", "suppressed": true})),
        ];
        check("buildWhen", &Value::Array(bw.into_iter().map(|f| r(json!({"features": [f]}))).collect()), "e25dcc2a1b705815");
        let island = json!({"kind": "island", "z": 1.5, "w": 2, "d": 3, "area": 6});
        let tip = json!({"kind": "tip", "z": 2, "ratio": 0.5, "width": 1, "tall": 4, "reason": "tall"});
        let lift = json!({"kind": "lift", "z": 0, "length": 2, "sharp": 0.1, "share": 0.5});
        let weak = json!({"kind": "weak", "z": 3, "area": 1, "ratio": 0.2});
        let bridge = json!({"kind": "bridge", "z": 4, "span": 8});
        let many: Vec<Value> = (0..105).map(|i| json!({"kind": "island", "z": i, "w": 1, "d": 1, "area": 1})).collect();
        let pf_cases = vec![
            json!(null),
            json!({}),
            json!([]),
            json!("x"),
            json!({"height": 0, "items": [island]}),
            json!({"height": 12.345, "items": []}),
            json!({"height": 1e4, "items": [island]}),
            json!({"height": 10001, "items": [island]}),
            json!({"height": 5, "items": [island, tip, lift, weak, bridge]}),
            json!({"height": 8, "items": [island, {"kind": "bad", "z": 1}, {"kind": "island", "z": -1, "w": 1, "d": 1, "area": 1}, {"kind": "island", "z": 1, "w": 1000000000001i64, "d": 1, "area": 1}, {"kind": "tip", "z": 1, "ratio": 1, "width": 1, "tall": 1, "reason": "bad"}, {"kind": "tip", "z": 1, "ratio": 1, "width": 1, "tall": 1, "reason": "outside"}, null, 5, {"kind": "bridge", "z": 1, "span": "2"}, {"kind": "lift", "z": 1, "length": 1, "sharp": 1, "share": 1}]}),
            json!({"height": 9, "items": many}),
            json!({"height": "5", "items": [island]}),
            json!({"height": 5, "items": "x"}),
        ];
        check("printFindings", &Value::Array(pf_cases.into_iter().map(|pf| r(json!({"printFindings": pf}))).collect()), "49e1b7f7dbce85b9");
        let all = r(json!({
            "features": [sketch("f2", json!({"buildWhen": "x > 1"}))], "codePart": {"template": t1, "code": "M10 LL"},
            "printFindings": {"height": 2.5, "items": [bridge, tip]}, "nozzle": 0.4
        }));
        check("all", &all, "be5857b12a9c4699");
        assert!(bad.is_empty(), "{bad:?}");
    }
    #[test]
    fn part_print_clearance_matches_the_js_under_node() {
        // the hashes of `node tests/asm_part_clearance_oracle.mjs <js-apps>/partcraft/app`
        use crate::threads as th;
        use serde_json::json;
        let fnv = |s: &str| -> String {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in s.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x100_0000_01b3);
            }
            format!("{h:016x}")
        };
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        check(
            "consts",
            &jv::obj(vec![
                ("PRINT_CLEARANCE_MAX", jv::num(th::PRINT_CLEARANCE_MAX)),
                ("DEFAULT_CLEARANCE", jv::num(th::DEFAULT_CLEARANCE)),
            ]),
            "610bcc01b17cd8af",
        );
        let good_vals = vec![
            json!(0),
            json!(0.1),
            json!(2),
            json!(2.000001),
            json!(-0.1),
            json!("0.1"),
            json!(null),
            json!(true),
            json!(1.5),
            jv::num(f64::NAN),
            jv::num(f64::INFINITY),
        ];
        check("good", &Value::Array(good_vals.iter().map(|v| th::good_print_clearance(Some(v)).into()).collect()), "5433834f100f873a");
        let f_hole = |extra: Value| -> Value {
            merge(json!({"id": "f2", "type": "hole", "kind": "simple", "d": 5, "depth": 10, "holeGap": 0.2, "followHole": true}), extra)
        };
        let hm_cases = vec![
            f_hole(json!({})),
            f_hole(json!({"cboreD": 8, "csinkD": 9, "farD": 6, "nutAF": 7})),
            f_hole(json!({"holeGap": 0})),
            f_hole(json!({"kind": "tapped"})),
            f_hole(json!({"followHole": false})),
            f_hole(json!({"followHole": "yes"})),
            f_hole(json!({"holeGap": -0.1})),
            f_hole(json!({"holeGap": 0.0000001})),
            f_hole(json!({"cboreD": "8", "nutAF": null})),
        ];
        check("holeMade", &Value::Array(hm_cases.iter().map(th::hole_made).collect()), "c3bd4db61efb8994");
        let ms_cases = vec![
            f_hole(json!({})),
            f_hole(json!({"holeGap": 0})),
            f_hole(json!({"kind": "tapped"})),
            f_hole(json!({"followHole": 1})),
            f_hole(json!({"followHole": true, "holeGap": 0.333})),
        ];
        check("madeSize", &Value::Array(ms_cases.iter().map(|f| jv::num(th::made_size(f, 5.0))).collect()), "e72ca36469fc0fe6");
        let part_f = |params: Value| -> Value {
            json!({"features": [
                {"id": "f1", "type": "block"},
                {"id": "f2", "type": "thread", "followClearance": true, "clearance": 0.3},
                {"id": "f3", "type": "thread", "followClearance": false},
                {"id": "f4", "type": "thread", "followClearance": 1},
                {"id": "f5", "type": "thread"},
                {"id": "f6", "type": "hole", "kind": "simple", "followHole": true, "holeGap": 0.1},
                {"id": "f7", "type": "hole", "kind": "tapped", "followHole": true, "holeGap": 0.1},
                {"id": "f8", "type": "hole", "kind": "simple", "followHole": 1, "holeGap": 0.1},
                {"id": "f9", "type": "hole", "kind": "simple", "followHole": true}
            ], "params": params})
        };
        let ids_at = |p: &Value, idx: Vec<usize>| -> Value {
            Value::Array(idx.into_iter().filter_map(|i| jv::arr(p.get("features")).get(i).and_then(|f| f.get("id")).cloned()).collect())
        };
        let p = part_f(Value::Null);
        check("followers", &Value::Array(vec![ids_at(&p, th::followers(&p)), ids_at(&p, th::hole_followers(&p))]), "5e86a4637193f97c");
        let pl = part_f(json!({"links": [{"target": "f2.clearance", "expr": "x"}, {"target": "f4.clearance", "expr": "y"}]}));
        let empty_p = json!({"features": []});
        check(
            "followersLink",
            &Value::Array(vec![ids_at(&pl, th::followers(&pl)), ids_at(&empty_p, th::followers(&empty_p)), {
                let v = json!({"features": [], "params": {}});
                ids_at(&v, th::followers(&v))
            }]),
            "ac331af5ddcf98c5",
        );
        let rg = |f: Value| -> Value {
            let mut g = json!({"name": "H"});
            match th::read_hole_gap(&f, &mut g) {
                Ok(()) => g,
                Err(e) => json!({"error": e}),
            }
        };
        check(
            "readHoleGap",
            &Value::Array(vec![
                rg(json!({"followHole": true, "holeGap": 0.2})),
                rg(json!({"followHole": true, "holeGap": 0})),
                rg(json!({"followHole": true, "holeGap": 2})),
                rg(json!({"followHole": true, "holeGap": 2.01})),
                rg(json!({"followHole": true, "holeGap": "0.2"})),
                rg(json!({"followHole": true})),
                rg(json!({"followHole": false, "holeGap": 5})),
                rg(json!({"holeGap": 0.2})),
            ]),
            "ff8dc491eaaf9bef",
        );
        let feats_f = part_f(Value::Null).get("features").cloned().unwrap_or(Value::Null);
        let sync_case = |mut p: Value, v: Option<f64>, hv: Option<f64>| -> Value {
            let n = th::sync_clearance(&mut p, v, hv);
            jv::obj(vec![("n", jv::unum(n)), ("p", p)])
        };
        check(
            "sync",
            &Value::Array(vec![
                sync_case(json!({"printClearance": 0.4, "features": feats_f}), None, None),
                sync_case(json!({"printClearance": 0.4, "features": feats_f}), Some(0.2), None),
                sync_case(json!({"printClearance": 0.4, "features": feats_f}), Some(0.2), Some(0.0)),
                sync_case(json!({"features": feats_f}), None, None),
                sync_case(
                    json!({"printClearance": 0.4, "features": feats_f, "params": {"links": [{"target": "f2.clearance", "expr": "x"}]}}),
                    None,
                    None,
                ),
                sync_case(
                    json!({"printClearance": 0.4, "features": [{"id": "f2", "type": "thread", "followClearance": true, "clearance": 0.4}, {"id": "f6", "type": "hole", "kind": "simple", "followHole": true, "holeGap": 0.4}]}),
                    None,
                    None,
                ),
            ]),
            "880c957e0ba045d4",
        );
        let set_case = |mut p: Value, v: Option<f64>| -> Value {
            match th::set_print_clearance(&mut p, v) {
                Ok(n) => json!({"n": n, "p": p}),
                Err(e) => json!({"error": e}),
            }
        };
        check(
            "set",
            &Value::Array(vec![
                set_case(json!({"features": feats_f}), Some(0.5)),
                set_case(json!({"printClearance": 0.4, "features": feats_f}), Some(0.0)),
                set_case(json!({"printClearance": 0.4, "features": feats_f}), Some(2.0)),
                set_case(json!({"features": feats_f}), Some(3.0)),
                set_case(json!({"features": feats_f}), Some(-0.1)),
                set_case(json!({"features": feats_f}), None),
                set_case(json!({"printClearance": 0.4, "features": feats_f}), None),
                set_case(json!({"printClearance": 0.4, "features": feats_f}), None),
            ]),
            "94481d0a4dd30b64",
        );
        let sk = json!({"id": "f1", "type": "sketch", "name": "S", "plane": {"kind": "base", "name": "top"}, "sketch": {"entities": [], "constraints": []}});
        let hole = |extra: Value| -> Value {
            merge(
                json!({"id": "f2", "type": "hole", "name": "H", "sketch": "f1", "kind": "simple", "d": 5, "depth": 10, "cboreD": 8, "cboreDepth": 2, "through": true, "reverse": false}),
                extra,
            )
        };
        let thread = |extra: Value| -> Value {
            merge(json!({"id": "f3", "type": "thread", "name": "T", "form": "iso", "size": "M6", "faces": [], "clearance": 0.15}), extra)
        };
        let pcs = vec![json!(null), json!(0), json!(2), json!(2.1), json!(-0.1), json!("0.5"), json!(0.5), json!(0.5), json!(0.5)];
        let mut pc_out: Vec<Value> = Vec::new();
        let feats_pc = vec![
            sk.clone(),
            hole(json!({"followHole": true, "holeGap": 0.2, "modelled": true, "clearance": 0.1, "followClearance": true})),
            thread(json!({"followClearance": true})),
            hole(json!({"id": "f4", "followHole": true, "holeGap": 0.1, "kind": "tapped"})),
        ];
        for pc in &pcs {
            let raw = json!({"format": "partcraft", "version": 2, "name": "P", "features": feats_pc, "printClearance": pc});
            pc_out.push(read_part(&raw).expect("reads"));
        }
        check("partClear", &Value::Array(pc_out), "5e6aa8f5a42aed2d");
        let raw_link = json!({"format": "partcraft", "version": 2, "name": "P",
            "features": [sk.clone(), hole(json!({"followHole": true, "holeGap": 0.2})), thread(json!({"followClearance": true}))], "printClearance": 0.5});
        check("partLink", &read_part(&raw_link).expect("reads"), "03bb8e8b4dbdb30c");
        let raw_bad = json!({"format": "partcraft", "version": 2, "name": "P", "features": [sk.clone(), hole(json!({"followHole": true, "holeGap": 3}))]});
        check(
            "partHoleGapBad",
            &match read_part(&raw_bad) {
                Ok(_) => json!("ok"),
                Err(e) => json!({"error": e}),
            },
            "f5697e22d6c36587",
        );
        let raw_t = json!({"format": "partcraft", "version": 2, "name": "P", "features": [sk.clone(), hole(json!({})), thread(json!({}))], "printClearance": 0.3});
        check("partThread", &read_part(&raw_t).expect("reads"), "80c285005788fe7a");
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn part_mate_and_refpics_match_the_js_under_node() {
        use crate::mate_read::{MATE_INTO, MATE_JOINTS, read_mate, read_std_part};
        use crate::readers::Ctx;
        use crate::refpic::{self};
        use crate::refpic_file as rf;
        use serde_json::json;
        // the hashes of `node tests/asm_part_mate_refpic_oracle.mjs <js-apps>/partcraft/app`
        let fnv = |s: &str| -> String {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in s.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x100_0000_01b3);
            }
            format!("{h:016x}")
        };
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        check(
            "consts",
            &jv::obj(vec![
                ("MATE_INTO", Value::Array(MATE_INTO.iter().map(|s| (*s).into()).collect())),
                ("MATE_JOINTS", Value::Array(MATE_JOINTS.iter().map(|s| (*s).into()).collect())),
            ]),
            "024964eab8857cd3",
        );
        let ids: std::collections::HashSet<String> = ["f1", "f2", "f3"].iter().map(|s| s.to_string()).collect();
        let types: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        let c = Ctx { ids: &ids, types: &types, any_id: false };
        let face = json!({"kind": "base", "name": "top"});
        let mate =
            |extra: Value| -> Value { merge(json!({"into": "hole", "face": face, "dmin": 2, "dmax": 10, "joint": "revolute"}), extra) };
        let rm = |raw: Value| -> Value { read_mate(Some(&raw), &c).unwrap_or(Value::Null) };
        let mates = vec![
            json!(null),
            json!({}),
            json!([]),
            json!("x"),
            mate(json!({})),
            mate(json!({"into": "shaft", "joint": "rigid", "angle": 45, "offset": 1.5, "thread": 3, "at": [1, 2, 3]})),
            mate(json!({"into": "bad"})),
            mate(json!({"joint": "bad"})),
            mate(json!({"dmin": 0})),
            mate(json!({"dmax": 2.1e6})),
            mate(json!({"dmin": 5, "dmax": 4})),
            mate(json!({"face": {"kind": "base", "name": "bad"}})),
            mate(json!({"face": {"kind": "ref", "feature": "f1"}})),
            mate(json!({"face": {"kind": "face", "feature": "f2", "face": "start"}})),
            mate(json!({"face": {"kind": "ref", "feature": "f9"}})),
            mate(json!({"angle": 4000, "offset": 2e6})),
            mate(json!({"angle": -3600, "offset": -1e6})),
            mate(json!({"thread": 0})),
            mate(json!({"thread": 1e5})),
            mate(json!({"axis": {"feature": "f2", "index": 3}, "at": [1, 2, 3]})),
            mate(json!({"axis": {"feature": "f2"}})),
            mate(json!({"axis": {"feature": "f2", "index": 0}})),
            mate(json!({"axis": {"feature": "f2", "index": 10000}, "at": [1, 2, 3]})),
            mate(json!({"axis": {"feature": "f2", "index": 1.5}, "at": [1, 2, 3]})),
            mate(json!({"axis": {"feature": "f2", "index": -1}, "at": [1, 2, 3]})),
            mate(json!({"axis": {"feature": "x1"}, "at": [1, 2, 3]})),
            mate(json!({"axis": {"feature": "f2"}, "at": [1, 2]})),
            mate(json!({"axis": "f2", "at": [1, 2, 3]})),
            mate(json!({"at": [1, 2, 3.0000001]})),
            mate(json!({"at": [1, 2, 1e9]})),
            mate(json!({"at": [1, 2, 1000000001.0]})),
        ];
        check("mate", &Value::Array(mates.iter().map(|m| rm(m.clone())).collect()), "064c170bc4a7da26");
        let std = |extra: Value| -> Value { merge(json!({"family": "iso4762", "size": "M6"}), extra) };
        let rs = |raw: Value| -> Value { read_std_part(Some(&raw)).unwrap_or(Value::Null) };
        let stds = vec![
            json!(null),
            json!({}),
            json!([]),
            json!("x"),
            std(json!({})),
            std(json!({"length": 20})),
            std(json!({"length": 0})),
            std(json!({"length": 1e5})),
            std(json!({"length": 100001.0})),
            std(json!({"family": "ISO4762"})),
            std(json!({"family": "bad_family"})),
            std(json!({"family": "a".repeat(31)})),
            std(json!({"size": ""})),
            std(json!({"size": "s".repeat(31)})),
            std(json!({"size": 5})),
            std(json!({"thread": "modelled", "clearance": 0.2})),
            std(json!({"thread": "modelled"})),
            std(json!({"thread": "modelled", "clearance": 5.1})),
            std(json!({"thread": "other", "clearance": 0.2})),
            std(json!({"check": {"cls": "8.8"}})),
            std(json!({"check": {"cls": "8.8", "cond": "oiled", "share": 0.75, "tap": "steel"}})),
            std(json!({"check": {"cls": "bad", "cond": "bad", "share": 1, "tap": "bad"}})),
            std(json!({"check": {}})),
            std(json!({"check": {"cls": "A2-70", "share": 0.5, "cond": "coated", "tap": "plastic"}})),
            std(json!({"check": "x"})),
            std(json!({"thread": "modelled", "clearance": 0.2, "check": {"cls": "10.9", "cond": "dry", "share": 0.9, "tap": "aluminium"}})),
        ];
        check("std", &Value::Array(stds.iter().map(|m| rs(m.clone())).collect()), "769e55a3c7fc2485");
        let pf = |o: Value, n: Value, x: Option<Value>| -> Value {
            match refpic::plane_frame(Some(&o), Some(&n), x.as_ref()) {
                Ok(v) => v,
                Err(e) => json!({"error": e}),
            }
        };
        let pf_cases = vec![
            pf(json!([0, 0, 0]), json!([0, 0, 1]), None),
            pf(json!([1, 2, 3]), json!([1, 0, 0]), None),
            pf(json!([0, 0, 0]), json!([0, 0, -1]), None),
            pf(json!([0, 0, 0]), json!([0, 1, 0]), None),
            pf(json!([0, 0, 0]), json!([0, 0, 1]), Some(json!([0, 1, 0]))),
            pf(json!([0, 0, 0]), json!([1, 1, 0]), Some(json!([1, -1, 0]))),
            pf(json!([0, 0, 0]), json!([0, 0, 0]), None),
            pf(json!([0, 0]), json!([0, 0, 1]), None),
            pf(json!([0, 0, 0]), json!([1, 0, 1]), Some(json!([0, 0, 1]))),
        ];
        check("planeFrame", &Value::Array(pf_cases), "bcfd2385ec8a03fc");
        let data = "data:image/png;base64,AAAA";
        let pl = |extra: Value| -> Value { merge(json!({"o": [0, 0, 0], "n": [0, 0, 1], "x": [1, 0, 0]}), extra) };
        let pic = |extra: Value| -> Value {
            merge(
                json!({"id": "p1", "name": "Pic", "data": data, "iw": 100, "ih": 50, "plane": pl(json!({})), "cx": 10, "cy": -5, "width": 25, "angle": 30,
                    "flipH": false, "flipV": false, "opacity": 0.6, "locked": false, "hidden": false}),
                extra,
            )
        };
        let cp_cases = vec![
            json!(null),
            json!({}),
            json!("x"),
            json!([]),
            json!([pic(json!({}))]),
            json!([pic(
                json!({"id": "p1", "name": "n".repeat(90), "flipH": true, "flipV": true, "locked": true, "hidden": true, "opacity": 2, "plane": pl(json!({"n": [1, 0, 0]}))})
            )]),
            json!([
                pic(json!({"id": "bad id"})),
                null,
                5,
                pic(json!({"id": "p2", "data": "data:image/gif;base64,AAAA"})),
                pic(json!({"id": "p3", "data": "x"})),
                pic(json!({"id": "p4", "iw": 0})),
                pic(json!({"id": "p5", "iw": 1.5})),
                pic(json!({"id": "p6", "plane": {"o": [0, 0, 0], "n": [0, 0, 1]}})),
                pic(json!({"id": "p7", "plane": {"o": [0, 0, 0], "n": [0, 0, 0], "x": [1, 0, 0]}}))
            ]),
            json!([
                pic(json!({"id": "p8", "cx": "x"})),
                pic(json!({"id": "p9", "width": 0})),
                pic(json!({"id": "p10", "width": 10000001.0})),
                pic(json!({"id": "p11", "opacity": -1, "name": 5})),
                pic(json!({"id": "p12", "opacity": 0.5, "width": 1}))
            ]),
            Value::Array((0..26).map(|i| pic(json!({"id": format!("q{i}")}))).collect()),
            json!([pic(json!({"id": "r1", "data": format!("{data}={}", "A".repeat(10)), "plane": pl(json!({"n": [0, 0, -1]}))}))]),
        ];
        check("cleanPics", &Value::Array(cp_cases.iter().map(|raw| refpic::clean_pics(Some(raw))).collect()), "7519b4cad2b53778");
        let helpers = (|| -> Value {
            let a = json!({"refpics": [{"id": "a", "img": "i1", "name": "A", "cx": 1}, {"id": "b", "img": "i2"}],
                "refpicData": [{"id": "i1", "data": data}, {"id": "i2", "data": "data:image/jpeg;base64,AA"}]});
            let pics = Value::Array(rf::pics_of(&a));
            let mut b = json!({"refpics": [{"id": "x", "img": "i5"}], "refpicData": [{"id": "i5", "data": data}]});
            rf::set_pics(&mut b, &json!([]));
            let mut c = json!({});
            rf::set_pics(
                &mut c,
                &json!([{"id": "n1", "img": "j1", "name": "N", "data": data}, {"id": "n2", "img": "j2", "name": "N2", "data": "data:image/webp;base64,BB"}]),
            );
            let mut d = json!({});
            rf::set_pics(
                &mut d,
                &json!([{"id": "n1", "img": "j1", "data": data}, {"id": "n3", "img": "j1", "name": "dup", "data": "data:image/png;base64,CC"}]),
            );
            let uses = Value::Array(vec![
                rf::uses_ref_pics(Some(&json!({"refpics": null}))).into(),
                rf::uses_ref_pics(Some(&json!({}))).into(),
                rf::uses_ref_pics(Some(&json!({"refpics": []}))).into(),
                rf::uses_ref_pics(Some(&json!({"refpics": [{}]}))).into(),
                rf::uses_ref_pics(Some(&json!({"refpics": "x"}))).into(),
                rf::uses_ref_pics(Some(&json!({"refpics": {"length": 2}}))).into(),
            ]);
            jv::obj(vec![("uses", uses), ("pics", pics), ("b", b), ("c", c), ("d", d)])
        })();
        check("refFileHelpers", &helpers, "f3bf08a2493bff2c");
        let data_arr = json!([{"id": "i1", "data": data}, {"id": "i2", "data": "data:image/jpeg;base64,AA"}, {"id": "bad id", "data": data}, {"id": "i3", "data": 5}, null, 5]);
        let base_pic = |id: &str, img: &str, extra: Value| -> Value {
            merge(
                json!({"id": id, "img": img, "iw": 10, "ih": 10, "plane": pl(json!({})), "cx": 0, "cy": 0, "width": 1, "angle": 0}),
                extra,
            )
        };
        let pics_arr = json!([
            base_pic("p1", "i1", json!({"name": "A"})), base_pic("p1", "i2", json!({"name": "dup id"})), base_pic("p2", "i9", json!({})),
            base_pic("p3", "i2", json!({})), base_pic("p4", "i1", json!({"iw": 0})), base_pic("p5", "i1", json!({})), null, 5, {"id": "bad id", "img": "i1"}
        ]);
        let many_data = Value::Array((0..50).map(|i| json!({"id": format!("d{i}"), "data": data})).collect());
        let many_pics = json!([base_pic("pd", "d48", json!({})), base_pic("pe", "d47", json!({}))]);
        let reads = vec![
            rf::read_ref_pics(None, None),
            rf::read_ref_pics(Some(&json!([])), Some(&json!([]))),
            rf::read_ref_pics(Some(&pics_arr), Some(&data_arr)),
            rf::read_ref_pics(Some(&pics_arr), None),
            rf::read_ref_pics(Some(&json!([base_pic("p1", "i1", json!({"name": "n".repeat(90)}))])), Some(&data_arr)),
            rf::read_ref_pics(Some(&many_pics), Some(&many_data)),
            rf::read_ref_pics(Some(&json!("x")), Some(&data_arr)),
            rf::read_ref_pics(Some(&pics_arr), Some(&json!("x"))),
        ];
        check("refFileRead", &jv::obj(vec![("cases", Value::Array(reads))]), "f9cf95e14b7dfe95");
        let take = Value::Array(vec![jv::unum(rf::take_dropped()), jv::unum(rf::take_dropped())]);
        check("take", &take, "b54d6ce90cdd1c90");
        let r = |extra: Value| -> Value {
            let mut o = json!({"format": "partcraft", "version": 2, "name": "P", "features": []});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut o, k, v.clone());
                }
            }
            read_part(&o).expect("reads")
        };
        let std = |extra: Value| -> Value { merge(json!({"family": "iso4762", "size": "M6"}), extra) };
        let part_mate = vec![
            r(json!({"mate": null})),
            r(json!({"mate": {}})),
            r(json!({"mate": mate(json!({}))})),
            r(json!({"mate": mate(json!({"into": "bad"}))})),
            r(json!({"stdPart": std(json!({}))})),
            r(json!({"stdPart": std(json!({"check": {"cls": "8.8"}, "thread": "modelled", "clearance": 0.2}))})),
        ];
        check("partMate", &Value::Array(part_mate), "97c30e62c2fa4bbf");
        let p1pic = json!({"id": "p1", "img": "i1", "name": "A", "iw": 10, "ih": 10, "plane": pl(json!({})), "cx": 0, "cy": 0, "width": 1, "angle": 0});
        let part_ref = vec![
            r(json!({"refpics": null, "refpicData": [{"id": "i1", "data": data}]})),
            r(json!({"refpics": {}, "refpicData": [{"id": "i1", "data": data}]})),
            r(json!({"refpics": [], "refpicData": [{"id": "i1", "data": data}]})),
            r(json!({"refpics": [p1pic], "refpicData": [{"id": "i1", "data": data}]})),
        ];
        check("partRefpics", &Value::Array(part_ref), "4f6abde7fb70c965");
        let combined = r(json!({
            "mate": mate(json!({"axis": {"feature": "f2", "index": 2}, "thread": 2.5})),
            "stdPart": std(json!({"length": 12, "check": {"cls": "8.8", "cond": "oily", "tap": "steel", "share": 0.9}})),
            "refpics": [p1pic, {"id": "p2", "img": "i9", "iw": 10, "ih": 10, "plane": pl(json!({})), "cx": 0, "cy": 0, "width": 1, "angle": 0}],
            "refpicData": [{"id": "i1", "data": data}]
        }));
        check("partCombined", &combined, "7ace8a4bbb5ba932");
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn p9_feature_readers_match_the_js_under_node() {
        use crate::corner_relief as cr;
        use crate::defeature_model as df;
        use crate::dome as dm;
        use crate::knurl as kn;
        use crate::scaleface as sf;
        use serde_json::json;
        // the hashes of `node tests/asm_part_p9_oracle.mjs <js-apps>/partcraft/app`
        let fnv = |s: &str| -> String {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in s.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x100_0000_01b3);
            }
            format!("{h:016x}")
        };
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let os = |o: Option<&'static str>| o.map(Value::from).unwrap_or(Value::Null);
        let consts = json!({
            "DOME_SHAPES": dm::DOME_SHAPES,
            "KNURL_STYLES": kn::KNURL_STYLES,
            "SCALEFACE_MODES": sf::SCALEFACE_MODES,
            "SCALEFACE_AXES": sf::SCALEFACE_AXES,
            "RELIEF_STYLES": cr::RELIEF_STYLES,
            "RELIEF_SIDES": cr::RELIEF_SIDES,
            "DEFEATURE_KINDS": df::DEFEATURE_KINDS,
            "BASE": [{"dome": "Dome"}, {"knurl": "Knurl"}, {"scaleface": "ScaleFace"}, {"cornerrelief": "CornerRelief"}, {"defeature": "Defeature"}],
            "ICONS": [{"dome": "brightness-alt-high"}, {"knurl": "border-all"}, null, {"cornerrelief": "record-circle"}, {"defeature": "eraser"}],
            "DEFAULTS": [
                {"faces": [], "height": 3, "shape": "round", "crown": 0.5},
                {"faces": [], "style": "straight", "pitch": 1, "depth": 0.4, "helix": 30, "chamfer": 0},
                {"faces": [], "mode": "uniform", "factor": 0.5, "factor2": 1, "dir": "x"},
                {"faces": [], "from": null, "dia": 6, "style": "dogbone", "side": "long", "clearance": 0},
                {"faces": [], "find": true, "limit": 5, "holes": true, "bosses": true, "fillets": true, "chamfers": true}
            ],
            "LABELS": [
                t("model.feature.dome", &[]), t("model.feature.knurl", &[]), t("model.feature.scaleface", &[]),
                t("model.feature.cornerrelief", &[]), t("model.feature.defeature", &[])
            ]
        });
        check("consts", &consts, "fd5f8a64b7fb1c1b");
        let sk = || json!({"id": "f1", "type": "sketch", "name": "Sketch1", "plane": {"kind": "base", "name": "front"}, "sketch": crate::sketch::new_sketch()});
        let read_feat = |feat: Value| -> Value {
            let raw = json!({"format": "partcraft", "version": 2, "name": "P", "features": [sk(), feat]});
            match read_part(&raw) {
                Ok(p) => features(&p).get(1).cloned().unwrap_or(Value::Null),
                Err(e) => json!({"error": e}),
            }
        };
        let f = "f1.face:top";
        let dome_problems = json!([
            os(dm::dome_problem(&json!({"shape": "round", "height": 3, "crown": 0}))),
            os(dm::dome_problem(&json!({"shape": "flat", "height": 3, "crown": 0.5}))),
            os(dm::dome_problem(&json!({"shape": "flat", "height": 3, "crown": 0.9}))),
            os(dm::dome_problem(&json!({"shape": "flat", "height": 3, "crown": 0.91}))),
            os(dm::dome_problem(&json!({"shape": "flat", "height": 3, "crown": null}))),
            os(dm::dome_problem(&json!({"shape": "cone", "height": 3}))),
            os(dm::dome_problem(&json!({"shape": "round", "height": 0}))),
            os(dm::dome_problem(&json!({"shape": "round", "height": 100001}))),
            os(dm::dome_problem(&json!({"shape": "round", "height": -1e5}))),
            os(dm::dome_problem(&json!({"shape": "round", "height": "3"}))),
            os(dm::dome_problem(&json!({"shape": "round", "height": 3, "crown": -0.1})))
        ]);
        let dome_profile = json!([0.0, 0.25, 0.5, 0.75, 1.0, -1.0, 2.0].map(dm::dome_profile));
        let dome_share = json!([
            dm::dome_share("round", Some(0.5), 0.5),
            dm::dome_share("flat", Some(0.5), 0.5),
            dm::dome_share("flat", Some(0.0), 0.25),
            dm::dome_share("flat", None, 0.25),
            dm::dome_share("round", None, 1.0),
            dm::dome_share("flat", Some(0.9), 0.5)
        ]);
        let dome_read: Vec<Value> = vec![
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": f, "at": [1, 2, 3]}], "height": 5, "shape": "round"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": f}], "height": -2, "shape": "flat", "crown": 0.5}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": f, "at": [8e8, 8e8, 0]}], "height": 5, "shape": "round", "crown": null}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": f, "at": [1e9 + 1.0, 0, 0]}], "height": 5, "shape": "round"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": f, "at": [1, 2]}], "height": 5, "shape": "round"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": f, "at": null}], "height": 5, "shape": "round"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": "x"}], "height": 5, "shape": "round"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": "f9.face:top"}], "height": 5, "shape": "round"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [null], "height": 5, "shape": "round"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": "x", "height": 5, "shape": "round"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": f}], "height": 0, "shape": "round"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": f}], "height": 200000, "shape": "round"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": f}], "height": 5, "shape": "cone"}),
            json!({"id": "f2", "type": "dome", "name": "Dome1", "faces": [{"name": f}], "height": 5, "shape": "flat", "crown": 1}),
        ]
        .into_iter()
        .map(read_feat)
        .collect();
        check(
            "dome",
            &json!({"problems": dome_problems, "profile": dome_profile, "share": dome_share, "read": dome_read}),
            "f6de8d2296eca80f",
        );

        let knurl_problems = json!([
            os(kn::knurl_problem(&json!({"style": "straight", "pitch": 1, "depth": 0.4}))),
            os(kn::knurl_problem(&json!({"style": "diamond", "pitch": 1, "depth": 0.4, "helix": 30, "chamfer": 0.2}))),
            os(kn::knurl_problem(&json!({"style": "diamond", "pitch": 1, "depth": 0.4, "helix": 5, "chamfer": 0}))),
            os(kn::knurl_problem(&json!({"style": "diamond", "pitch": 1, "depth": 0.4, "helix": 75.1}))),
            os(kn::knurl_problem(&json!({"style": "diamond", "pitch": 1, "depth": 0.4, "helix": null}))),
            os(kn::knurl_problem(&json!({"style": "spiral", "pitch": 1, "depth": 0.4}))),
            os(kn::knurl_problem(&json!({"style": "straight", "pitch": 1e-4, "depth": 0.4}))),
            os(kn::knurl_problem(&json!({"style": "straight", "pitch": 1, "depth": 1e-5}))),
            os(kn::knurl_problem(&json!({"style": "straight", "pitch": 1, "depth": 0.4, "chamfer": -1}))),
            os(kn::knurl_problem(&json!({"style": "straight", "pitch": 1001, "depth": 0.4}))),
            os(kn::knurl_problem(&json!({"style": "straight", "pitch": 1, "depth": 1001})))
        ]);
        let knurl_grooves = json!([
            kn::groove_count(10.0, 1.0),
            kn::groove_count(10.0, 2.0),
            kn::groove_count(3.0, 10.0),
            kn::groove_count(20.0, 0.5),
            kn::groove_count(12.7, 1.27)
        ]);
        let knurl_read: Vec<Value> = vec![
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": [{"name": f}], "style": "straight", "pitch": 2, "depth": 0.5}),
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": [{"name": f, "at": [1, 2, 3]}], "style": "diamond", "pitch": 1.5, "depth": 0.3, "helix": 40, "chamfer": 1}),
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": [{"name": f}], "style": "diamond", "pitch": 1, "depth": 0.4, "helix": 90}),
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": [{"name": f}], "style": "straight", "pitch": 1, "depth": 0.4, "helix": 90, "chamfer": null}),
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": [{"name": f}], "style": "spiral", "pitch": 1, "depth": 0.4}),
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": [{"name": f}], "style": "straight", "pitch": 0, "depth": 0.4}),
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": [{"name": f}], "style": "straight", "pitch": 1, "depth": 0}),
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": [{"name": f}], "style": "straight", "pitch": 1, "depth": 0.4, "chamfer": -1}),
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": [{"name": f, "at": [1, 2]}], "style": "straight", "pitch": 1, "depth": 0.4}),
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": [{"name": "x"}], "style": "straight", "pitch": 1, "depth": 0.4}),
            json!({"id": "f2", "type": "knurl", "name": "Knurl1", "faces": "x", "style": "straight", "pitch": 1, "depth": 0.4}),
        ]
        .into_iter()
        .map(read_feat)
        .collect();
        check("knurl", &json!({"problems": knurl_problems, "grooves": knurl_grooves, "read": knurl_read}), "d609d13300e643fa");

        let sf_problems = json!([
            os(sf::scaleface_problem(&json!({"mode": "uniform", "factor": 0.5}))),
            os(sf::scaleface_problem(&json!({"mode": "one", "factor": 0.5, "factor2": 0.8, "dir": "x"}))),
            os(sf::scaleface_problem(&json!({"mode": "one", "factor": 0.5, "dir": [1, 2, 0]}))),
            os(sf::scaleface_problem(&json!({"mode": "one", "factor": 0.5, "factor2": 0, "dir": "x"}))),
            os(sf::scaleface_problem(&json!({"mode": "one", "factor": 0.5, "dir": "q"}))),
            os(sf::scaleface_problem(&json!({"mode": "one", "factor": 0.5, "dir": [0, 0, 0]}))),
            os(sf::scaleface_problem(&json!({"mode": "uniform", "factor": 0, "about": [1, 2, 3]}))),
            os(sf::scaleface_problem(&json!({"mode": "uniform", "factor": 10001}))),
            os(sf::scaleface_problem(&json!({"mode": "uniform", "factor": 0.5, "about": [1, 2]}))),
            os(sf::scaleface_problem(&json!({"mode": "uniform", "factor": 0.5, "about": null}))),
            os(sf::scaleface_problem(&json!({"mode": "both", "factor": 0.5}))),
            os(sf::scaleface_problem(&json!({"mode": "uniform", "factor": 0.5, "about": [1e9 + 1.0, 0, 0]})))
        ]);
        let sf_read: Vec<Value> = vec![
            json!({"id": "f2", "type": "scaleface", "name": "ScaleFace1", "faces": [{"name": f}], "mode": "uniform", "factor": 0.5}),
            json!({"id": "f2", "type": "scaleface", "name": "ScaleFace1", "faces": [{"name": f, "at": [1, 2, 3]}], "mode": "one", "factor": 0.8, "factor2": 0.9, "dir": [1, 2, 0], "about": [1, 2, 3]}),
            json!({"id": "f2", "type": "scaleface", "name": "ScaleFace1", "faces": [{"name": f}], "mode": "one", "factor": 0.8, "dir": "z", "about": [0, 0, 0]}),
            json!({"id": "f2", "type": "scaleface", "name": "ScaleFace1", "faces": [{"name": f}], "mode": "uniform", "factor": 0.5, "about": null}),
            json!({"id": "f2", "type": "scaleface", "name": "ScaleFace1", "faces": [{"name": f}], "mode": "uniform", "factor": 0.5, "dir": null}),
            json!({"id": "f2", "type": "scaleface", "name": "ScaleFace1", "faces": [{"name": f}, {"name": f}], "mode": "uniform", "factor": 0.5}),
            json!({"id": "f2", "type": "scaleface", "name": "ScaleFace1", "faces": [{"name": f}], "mode": "one", "factor": 0.8, "factor2": 0, "dir": "x"}),
            json!({"id": "f2", "type": "scaleface", "name": "ScaleFace1", "faces": [{"name": f}], "mode": "one", "factor": 0.8, "dir": "q"}),
            json!({"id": "f2", "type": "scaleface", "name": "ScaleFace1", "faces": [{"name": f, "at": [1e9 + 1.0, 0, 0]}], "mode": "uniform", "factor": 0.5}),
            json!({"id": "f2", "type": "scaleface", "name": "ScaleFace1", "faces": [{"name": f}], "mode": "uniform", "factor": 0.5, "about": [1, 2]}),
        ]
        .into_iter()
        .map(read_feat)
        .collect();
        check("scaleface", &json!({"problems": sf_problems, "read": sf_read}), "2a9c4e136f33e20c");

        let cr_problems = json!([
            os(cr::relief_problem(&json!({"dia": 6, "style": "dogbone", "side": "long", "clearance": 0}))),
            os(cr::relief_problem(&json!({"dia": 6, "style": "tbone", "side": "short", "clearance": 2.9}))),
            os(cr::relief_problem(&json!({"dia": 6, "style": "tbone", "side": "short", "clearance": 3}))),
            os(cr::relief_problem(&json!({"dia": 0, "style": "dogbone", "side": "long", "clearance": 0}))),
            os(cr::relief_problem(&json!({"dia": 1001, "style": "dogbone", "side": "long", "clearance": 0}))),
            os(cr::relief_problem(&json!({"dia": 6, "style": "bowtie", "side": "long", "clearance": 0}))),
            os(cr::relief_problem(&json!({"dia": 6, "style": "dogbone", "side": "wide", "clearance": 0}))),
            os(cr::relief_problem(&json!({"dia": 6, "style": "dogbone", "side": "long", "clearance": -1}))),
            os(cr::relief_problem(&json!({"dia": "6", "style": "dogbone", "side": "long", "clearance": 0})))
        ]);
        let cr_deps = json!([
            cr::relief_deps(&json!({"type": "cornerrelief", "from": "f2"})),
            cr::relief_deps(&json!({"type": "cornerrelief", "from": null})),
            cr::relief_deps(&json!({"type": "dome", "from": "f2"}))
        ]);
        let cr_tools = json!([
            cr::tool_diameters(
                &json!({"studies": {"manufacture": {"tools": [{"d": 6, "kind": "flat"}, {"d": 3, "kind": "drill"}, {"d": 6, "kind": "ball"}, {"d": 4, "kind": "face"}, {"d": 2, "kind": "chamfer"}, {"d": 0.5}, {"d": 0}, {"d": "5"}]}}}),
                &[]
            ),
            cr::tool_diameters(&json!({}), &[json!({"d": 8}), json!({"d": 5}), json!({"d": 8}), json!({"kind": "drill", "d": 1})]),
            cr::tool_diameters(&json!({"studies": {"manufacture": {"tools": []}}}), &[json!({"d": 4})]),
            cr::tool_diameters(&Value::Null, &[])
        ]);
        let cr_uses = json!([
            cr::uses_corner_relief(&json!({"features": [{"type": "cornerrelief"}]})),
            cr::uses_corner_relief(&json!({"features": [{"type": "dome"}]})),
            cr::uses_corner_relief(&json!({"features": [], "studies": {"manufacture": {"ops": [{"params": {"reliefs": "dogbone"}}]}}})),
            cr::uses_corner_relief(&json!({"features": [], "studies": {"manufacture": {"ops": [{"params": {"reliefs": "tbone"}}]}}})),
            cr::uses_corner_relief(&json!({"features": [], "studies": {"manufacture": {"ops": [{"params": {"reliefs": "none"}}]}}})),
            dm::uses_dome(&json!({"features": [{"type": "dome"}]})),
            dm::uses_dome(&json!({"features": []})),
            kn::uses_knurl(&json!({"features": [{"type": "knurl"}]})),
            kn::uses_knurl(&json!({"features": []})),
            sf::uses_scaleface(&json!({"features": [{"type": "scaleface"}]})),
            sf::uses_scaleface(&json!({"features": []})),
            df::uses_defeature(&json!({"features": [{"type": "defeature"}]})),
            df::uses_defeature(&json!({"features": []}))
        ]);
        let cr_read: Vec<Value> = vec![
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": [{"name": f}], "from": null, "dia": 6, "style": "dogbone", "side": "long"}),
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": [{"name": f, "at": [1, 2, 3]}], "from": "f1", "dia": 8, "style": "tbone", "side": "short", "clearance": 1}),
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": [{"name": f, "at": [8e8, 8e8, 0]}], "dia": 8, "style": "tbone", "side": "short", "clearance": 1}),
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": [{"name": f}], "from": "f9", "dia": 6, "style": "dogbone", "side": "long"}),
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": [{"name": f}], "from": 5, "dia": 6, "style": "dogbone", "side": "long"}),
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": [{"name": f}], "from": null, "dia": 6, "style": "dogbone", "side": "long", "clearance": 3}),
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": [{"name": f}], "from": null, "dia": 6, "style": "dogbone", "side": "long", "clearance": -1}),
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": [{"name": f}], "from": null, "dia": 6, "style": "bad", "side": "long"}),
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": [{"name": f, "at": [1, 2, 1e9 + 1.0]}], "from": null, "dia": 6, "style": "dogbone", "side": "long"}),
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": "x", "from": null, "dia": 6, "style": "dogbone", "side": "long"}),
            json!({"id": "f2", "type": "cornerrelief", "name": "CornerRelief1", "faces": [{"name": f}], "from": null, "dia": 6, "style": "dogbone", "side": "long", "clearance": 0}),
        ]
        .into_iter()
        .map(read_feat)
        .collect();
        check(
            "relief",
            &json!({"problems": cr_problems, "deps": cr_deps, "tools": cr_tools, "uses": cr_uses, "read": cr_read}),
            "2e1bf0ca1501986c",
        );

        let df_read: Vec<Value> = vec![
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": [{"name": f, "at": [1, 2, 3]}], "find": true, "limit": 5}),
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": [], "find": false, "limit": 0.5, "holes": false, "bosses": false, "fillets": false, "chamfers": false}),
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": [{"name": f}], "find": 1, "limit": 5, "holes": 0, "bosses": null, "fillets": 1, "chamfers": "no"}),
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": [{"name": f, "at": [8e8, 8e8, 0]}], "find": true, "limit": 5}),
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": [{"name": f, "at": [1, 2]}], "find": true, "limit": 5}),
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": [{"name": "x"}], "find": true, "limit": 5}),
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": [null], "find": true, "limit": 5}),
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": "x", "find": true, "limit": 5}),
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": [], "find": true, "limit": 0}),
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": [], "find": true, "limit": 100001}),
            json!({"id": "f2", "type": "defeature", "name": "Defeature1", "faces": [], "find": true, "limit": 5}),
        ]
        .into_iter()
        .map(read_feat)
        .collect();
        check("defeature", &json!({"read": df_read}), "c42e054ae876fbf2");

        check(
            "read",
            &json!({"dome": dome_read, "knurl": knurl_read, "scaleface": sf_read, "relief": cr_read, "defeature": df_read}),
            "95b1d8c65030a9ed",
        );
        let defs: Vec<Value> = ["dome", "knurl", "scaleface", "cornerrelief", "defeature"]
            .into_iter()
            .map(|ty| {
                let mut p = new_part("P");
                add_feature(&mut p, ty, &json!({})).unwrap_or(Value::Null)
            })
            .collect();
        check("defaults", &Value::Array(defs), "cccd5159216e885a");
        let dep_part = read_part(&json!({"format": "partcraft", "version": 2, "name": "P", "features": [sk(),
            {"id": "f2", "type": "cornerrelief", "name": "CR", "faces": [{"name": f}], "from": "f1", "dia": 6, "style": "dogbone", "side": "long", "clearance": 0}]}))
        .unwrap_or(Value::Null);
        let dep_feat = features(&dep_part).get(1).cloned().unwrap_or(Value::Null);
        check("deps", &json!([depends_on(&dep_feat)]), "464366b28a68d626");
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn emboss_and_gear_readers_match_the_js_under_node() {
        use crate::emboss as em;
        use crate::gear as gr;
        use serde_json::json;
        use std::collections::HashMap;
        // the hashes of `node tests/asm_part_emboss_gear_oracle.mjs <js-apps>/partcraft/app`
        let fnv = |s: &str| -> String {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in s.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x100_0000_01b3);
            }
            format!("{h:016x}")
        };
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let os = |o: Option<&'static str>| o.map(Value::from).unwrap_or(Value::Null);
        let sk = || json!({"id": "f1", "type": "sketch", "name": "Sketch1", "plane": {"kind": "base", "name": "front"}, "sketch": crate::sketch::new_sketch()});
        let read_feat = |feat: Value| -> Value {
            let raw = json!({"format": "partcraft", "version": 2, "name": "P", "features": [sk(), feat]});
            match read_part(&raw) {
                Ok(p) => features(&p).get(1).cloned().unwrap_or(Value::Null),
                Err(e) => json!({"error": e}),
            }
        };
        let f = "f1.face:top";

        let ec = json!({
            "MODES": em::EMBOSS_MODES, "METHODS": em::EMBOSS_METHODS, "WAYS": em::EMBOSS_WAYS, "BASE": {"emboss": "Emboss"},
            "DEFAULTS": {"sketch": null, "faces": [], "mode": "raised", "fillColor": "#d93025", "depth": 1, "method": "project",
                "angle": 0, "shift": 0, "centre": true, "mirrored": false, "way": "tube", "chain": false},
            "LABEL": t("model.feature.emboss", &[])
        });
        check("embossConsts", &ec, "6267ee879967e4ca");
        let ep = json!([
            os(em::emboss_problem(&json!({"mode": "raised", "method": "project", "depth": 1}))),
            os(em::emboss_problem(
                &json!({"mode": "flush", "method": "wrap", "depth": 0.5, "fillColor": "#D93025", "way": "ring", "mirrored": true, "chain": false, "angle": 30, "shift": 2})
            )),
            os(em::emboss_problem(&json!({"mode": "flush", "method": "wrap", "depth": 0.5, "fillColor": "red"}))),
            os(em::emboss_problem(&json!({"mode": "bad", "method": "project", "depth": 1}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "bad", "depth": 1}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "project", "depth": 1, "way": "spiral"}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "project", "depth": 1, "way": null}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "project", "depth": 1, "mirrored": 1}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "project", "depth": 1, "chain": "no"}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "project", "depth": 0.0001}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "project", "depth": 0}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "project", "depth": 1001}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "wrap", "depth": 1, "angle": 3601}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "wrap", "depth": 1, "angle": null}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "wrap", "depth": 1, "shift": -100001}))),
            os(em::emboss_problem(&json!({"mode": "raised", "method": "wrap", "depth": 1, "shift": null})))
        ]);
        check("embossProblems", &ep, "e3b0ed68a96005dc");
        let eb = |extra: Value| -> Value {
            let mut o = json!({"id": "f2", "type": "emboss", "name": "Emboss1", "sketch": "f1", "faces": [{"name": f}], "mode": "raised", "depth": 1, "method": "project"});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut o, k, v.clone());
                }
            }
            o
        };
        let er: Vec<Value> = vec![
            eb(json!({})),
            eb(json!({"faces": [{"name": f, "at": [1, 2, 3]}], "mode": "cut", "depth": 2, "method": "wrap", "angle": 45, "shift": 1.5, "centre": false, "mirrored": true, "way": "ring", "chain": true})),
            eb(json!({"mode": "flush", "fillColor": "#D93025", "depth": 0.5})),
            eb(json!({"centre": 0})),
            eb(json!({"centre": null})),
            eb(json!({"faces": [null]})),
            eb(json!({"faces": [{"name": "x"}]})),
            eb(json!({"faces": [{"name": "f9.face:top"}]})),
            eb(json!({"faces": [{"name": f, "at": [1, 2]}]})),
            eb(json!({"faces": [{"name": f, "at": [1e9 + 1.0, 0, 0]}]})),
            eb(json!({"faces": "x"})),
            eb(json!({"mode": "bad"})),
            eb(json!({"depth": 0})),
            eb(json!({"method": "bad"})),
            eb(json!({"fillColor": "bad"})),
            eb(json!({"way": "bad"})),
            eb(json!({"mirrored": "yes"})),
            eb(json!({"chain": 1})),
            eb(json!({"angle": 4000})),
            eb(json!({"shift": 2e5})),
            eb(json!({"sketch": "f9"})),
            eb(json!({"sketch": null})),
        ]
        .into_iter()
        .map(read_feat)
        .collect();
        check("embossRead", &Value::Array(er), "9c7bfa261bb12aba");
        let ra: Vec<Value> = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.5, 0.5, 0.7071067811865476], [0.0, 0.0, -1.0]]
            .into_iter()
            .map(|d| {
                let (x0, y0) = em::ref_axes(d);
                json!({"X0": x0, "Y0": y0})
            })
            .collect();
        check("embossRefAxes", &Value::Array(ra), "d9d9dce5bb03775f");
        let cyl = json!({"type": "cylinder", "axis": {"o": [1, 2, 3], "d": [0, 0, 1]}, "r": 10});
        let cone = json!({"type": "cone", "axis": {"o": [0, 0, 0], "d": [0, 0, 1]}, "k": 0.5});
        let pts = [[0.0, 0.0, 0.0], [5.0, 2.0, 0.0], [-3.0, 4.0, 1.5], [12.0, -5.0, -2.0]];
        let mut wm: Vec<Value> = Vec::new();
        for flip in [false, true] {
            let c = em::wrap_map(&cyl, 1.0, 0.5, 2.0, flip).unwrap_or_else(|| panic!("map"));
            let k = em::wrap_map(&cone, -1.0, 0.25, 4.0, flip).unwrap_or_else(|| panic!("map"));
            let c_at: Vec<Value> = pts.iter().map(|[u, v, t]| jv::nums(&c.at(*u, *v, *t))).collect();
            let c_n: Vec<Value> = pts.iter().map(|[u, v, _]| jv::nums(&c.normal(*u, *v))).collect();
            let c_a: Vec<Value> = [0.0, 5.0, -3.0, 12.0].iter().map(|u| jv::num(c.angle_of(*u, 0.0))).collect();
            let k_at: Vec<Value> = pts.iter().map(|[u, v, t]| jv::nums(&k.at(*u, *v, *t))).collect();
            let k_n: Vec<Value> = pts.iter().map(|[u, v, _]| jv::nums(&k.normal(*u, *v))).collect();
            let k_a: Vec<Value> = pts.iter().map(|[u, v, _]| jv::num(k.angle_of(*u, *v))).collect();
            wm.push(json!({"cyl": {"at": c_at, "normal": c_n, "angle": c_a}, "cone": {"at": k_at, "normal": k_n, "angle": k_a}}));
        }
        check("embossWrap", &Value::Array(wm), "7a1162e7cff76a82");
        let up_flip: Vec<Value> = [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 0.0]]
            .into_iter()
            .map(|d| em::up_flip(d).into())
            .collect();
        let gaps: Vec<Value> =
            [vec![], vec![1.0], vec![0.1, 2.0, 4.0], vec![6.2, 0.1, 3.0], vec![5.5, 0.1, 0.2, 5.4], vec![0.0, std::f64::consts::PI]]
                .into_iter()
                .map(|a| em::angle_gap(&a))
                .collect();
        let misc = json!({
            "upFlip": up_flip,
            "placeOf": [
                em::place_of(&cyl, [11.0, 2.0, 3.0]).unwrap_or(Value::Null), em::place_of(&cyl, [1.0, 12.0, 8.0]).unwrap_or(Value::Null),
                em::place_of(&cone, [2.0, 0.0, 4.0]).unwrap_or(Value::Null), em::place_of(&cyl, [1.0, 2.0, 3.0]).unwrap_or(Value::Null)
            ],
            "angleGap": gaps
        });
        check("embossMisc", &misc, "55146097f56b48e0");
        let part_in = json!({"features": [
            {"id": "f2", "type": "emboss", "name": "E", "mode": "flush", "fillColor": "#AABBCC"}, {"id": "f3", "type": "emboss", "mode": "raised"},
            {"id": "f4", "type": "emboss", "name": "F", "mode": "flush", "fillColor": "bad"}, {"id": "f5", "type": "emboss", "mode": "flush", "fillColor": "#112233", "suppressed": true},
            {"id": "f6", "type": "emboss", "mode": "flush", "fillColor": "#112233"}
        ]});
        let mut res: HashMap<String, Value> = HashMap::new();
        res.insert("f2".into(), json!({"status": "ok", "info": {"inlays": [{"positions": [1, 2, 3], "indices": [0, 1, 2], "volume": 5}]}}));
        res.insert("f3".into(), json!({"status": "ok", "info": {"inlays": [{"positions": [], "indices": [], "volume": 1}]}}));
        res.insert("f4".into(), json!({"status": "ok", "info": {"inlays": [{"positions": [4], "indices": [0], "volume": 2}, {"positions": [5], "indices": [1], "volume": 3}]}}));
        res.insert("f6".into(), json!({"status": "failed", "info": {"inlays": []}}));
        check("embossInlays", &Value::Array(em::inlays_of(&part_in, &res)), "c89528f38e901e1e");
        check(
            "embossUses",
            &json!([em::uses_emboss(&json!({"features": [{"type": "emboss"}]})), em::uses_emboss(&json!({"features": []}))]),
            "c5ebd42cb61edce8",
        );

        let gd: Vec<Value> = gr::GEAR_KINDS.iter().map(|k| gr::gear_defaults(k)).collect();
        let gf: Vec<Value> = gr::GEAR_KINDS.iter().map(|k| json!(gr::gear_fields(k))).collect();
        let gc = json!({
            "KINDS": gr::GEAR_KINDS, "OPS": gr::GEAR_OPS, "HANDS": gr::GEAR_HANDS, "FORM_KINDS": gr::FORM_KINDS, "PAIR_KINDS": gr::PAIR_KINDS,
            "BORE_SHAPES": gr::BORE_SHAPES, "BASE": {"gear": "Gear"}, "ICONS": {"gear": "gear"}, "USUAL_SHAFTS": gr::usual_shafts(),
            "LABEL": t("model.feature.gear", &[]), "DEFAULTS": gd, "FIELDS": gf
        });
        check("gearConsts", &gc, "227c14641e0bccb2");
        let gs: Vec<Value> = [
            json!({"kind": "spur"}),
            json!({"kind": "spur", "bore": 0}),
            json!({"kind": "spur", "bore": 8, "boreShape": "d"}),
            json!({"kind": "spur", "bore": 8, "boreShape": "round"}),
            json!({"kind": "helical", "form": "cycloidal"}),
            json!({"kind": "rack", "form": "involute", "bore": 8, "boreShape": "dd"}),
            json!({"kind": "wheel", "bore": 8, "boreShape": "dd"}),
            json!({"kind": "bad", "bore": 8, "boreShape": "d"}),
        ]
        .iter()
        .map(|f| json!(gr::gear_fields_shown(f)))
        .collect();
        check("gearShown", &Value::Array(gs), "f89eb63ae5766fe8");
        let gb = |extra: Value| -> Value {
            let mut o = json!({"id": "f2", "type": "gear", "name": "Gear1", "kind": "spur", "plane": {"kind": "base", "name": "top"}, "at": [0, 0], "angle": 0, "op": "add",
                "module": 2, "teeth": 20, "pressure": 20, "width": 10, "bore": 8, "backlash": 0, "helix": 15, "hand": "right", "rim": 5, "mate": 0});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut o, k, v.clone());
                }
            }
            o
        };
        let gr_raw: Vec<Value> = vec![
            gb(json!({})),
            gb(json!({"kind": "ring", "teeth": 60, "bore": 0, "rim": 5})),
            gb(json!({"kind": "rack", "teeth": 10, "bore": 0, "rim": 6, "form": "cycloidal", "roll": 12})),
            gb(
                json!({"kind": "face", "teeth": 24, "outer": 40, "inner": 20, "tooth": 60, "crest": 1, "rootflat": 2, "base": 4, "clearance": 0.2, "mating": true, "bore": 6}),
            ),
            gb(json!({"kind": "bevel", "mate": 40, "shaft": 90, "pair": true})),
            gb(json!({"kind": "crown", "mate": 12, "base": 4})),
            gb(json!({"kind": "worm", "mate": 30, "starts": 2, "wormDia": 20})),
            gb(
                json!({"kind": "wheel", "mate": 30, "starts": 1, "wormDia": 20, "throat": 3, "boreShape": "dd", "flat": 6, "boreClear": 0.1}),
            ),
            gb(
                json!({"kind": "helical", "helix": 20, "hand": "left", "form": "involute", "roll": 0, "pair": false, "plane": {"kind": "face", "feature": "f1", "face": "start"}}),
            ),
            gb(
                json!({"at": [10, 20], "angle": 45, "op": "cut", "reverse": true, "boreShape": "d", "flat": 5, "boreClear": 0.2, "outer": 30, "margin": 1}),
            ),
            gb(json!({"kind": "bad"})),
            gb(json!({"op": "bad"})),
            gb(json!({"at": [0]})),
            gb(json!({"at": [0, 1e9 + 1.0]})),
            gb(json!({"angle": 4000})),
            gb(json!({"plane": {"kind": "base", "name": "bad"}})),
            gb(json!({"plane": {"kind": "ref", "feature": "f9"}})),
            gb(json!({"module": 0})),
            gb(json!({"teeth": 2})),
            gb(json!({"teeth": 20.5})),
            gb(json!({"pressure": 4})),
            gb(json!({"width": 0})),
            gb(json!({"bore": -1})),
            gb(json!({"backlash": 501})),
            gb(json!({"rim": 0})),
            gb(json!({"boreShape": "star"})),
            gb(json!({"flat": 0})),
            gb(json!({"boreClear": 6})),
            gb(json!({"helix": 0.1})),
            gb(json!({"hand": "up"})),
            gb(json!({"kind": "face", "teeth": 5})),
            gb(json!({"kind": "face", "teeth": 24, "outer": 0})),
            gb(json!({"kind": "face", "teeth": 24, "mating": "yes"})),
            gb(json!({"form": "other"})),
            gb(json!({"roll": -1})),
            gb(json!({"shaft": 10})),
            gb(json!({"starts": 5})),
            gb(json!({"starts": 1.5})),
            gb(json!({"wormDia": 0})),
            gb(json!({"throat": -1})),
            gb(json!({"pair": "yes"})),
            gb(json!({"mate": 2001})),
            gb(json!({"outer": -1})),
            gb(json!({"form": null})),
            gb(json!({"shaft": null})),
            gb(json!({"pair": null})),
            gb(json!({"mate": null})),
            gb(json!({"roll": null})),
            gb(json!({"kind": "worm", "starts": 3, "wormDia": 15.5})),
            gb(json!({"kind": "spur", "bore": 0, "boreShape": "d"})),
            gb(json!({"kind": "rack", "rim": 1e-2, "bore": 5})),
            json!({"id": "f2", "type": "gear", "name": "Gear1", "kind": "spur", "plane": {"kind": "base", "name": "top"}, "at": [0, 0], "angle": 0, "op": "add",
                "module": 2, "teeth": 20, "pressure": 20, "width": 10}),
            gb(json!({"kind": "spur", "outer": 1e6, "inner": 1e6, "tooth": 40, "crest": -1, "rootflat": 1e6})),
        ];
        let grr: Vec<Value> = gr_raw.into_iter().map(read_feat).collect();
        check("gearRead", &Value::Array(grr), "b7f7148581e45294");
        check(
            "gearDeps",
            &json!([
                gr::gear_deps(&json!({"type": "gear", "plane": {"kind": "base", "name": "top"}})),
                gr::gear_deps(&json!({"type": "gear", "plane": {"kind": "face", "feature": "f1", "face": "start", "name": f}})),
                gr::gear_deps(&json!({"type": "gear", "plane": null})),
                gr::gear_deps(&json!({"type": "dome", "plane": {"kind": "face", "feature": "f1"}}))
            ]),
            "254093ed4891feda",
        );
        check(
            "gearUses",
            &json!([
                gr::uses_gear(&json!({"features": [{"type": "gear"}]})),
                gr::uses_gear(&json!({"features": []})),
                gr::uses_gear_bore(&json!({"features": [{"type": "gear", "bore": 8, "boreShape": "d"}]})),
                gr::uses_gear_bore(&json!({"features": [{"type": "gear", "bore": 0, "boreShape": "d"}]})),
                gr::uses_gear_bore(&json!({"features": [{"type": "gear", "bore": 8, "boreShape": "round"}]})),
                gr::uses_gear_more(&json!({"features": [{"type": "gear", "kind": "bevel"}]})),
                gr::uses_gear_more(&json!({"features": [{"type": "gear", "kind": "spur", "form": "cycloidal"}]})),
                gr::uses_gear_more(&json!({"features": [{"type": "gear", "kind": "spur", "pair": true}]})),
                gr::uses_gear_more(&json!({"features": [{"type": "gear", "kind": "spur"}]}))
            ]),
            "8b13c703458f82b9",
        );
        assert!(bad.is_empty(), "{bad:?}");
    }
}
