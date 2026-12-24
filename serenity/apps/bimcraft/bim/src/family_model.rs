//! family-model.js — families on top of IFC types (0.6 DC.114, session bim-families_PART_2; the JavaScript 0.16.0
//! `app/family-model.js`). No DOM.
//!
//! A family is BimCraft's idea; the file holds only plain IFC that other programs read as ordinary types:
//!   family  IfcGroup (ObjectType "Family") + IfcRelAssignsToGroup → its sizes' types; pset CadCraft_Family on the group
//!           (Key, Category, Version, Recipe = the recipe as JSON in one IfcText)
//!   size    one IfcDoorType / IfcWindowType / IfcFurnitureType / … per size, its RepresentationMaps = the size's solids;
//!           pset CadCraft_FamilySize in HasPropertySets (Family, Size, Values JSON)
//!   element IfcRelDefinesByType → its size's type
//!
//! The recipe ("cadcraft-family" version 1, read with readFamily as untrusted data):
//!   { format, version, key, name, kind: door | window | furniture | fixture | generic, host: wall | none, base, ifc: { class,
//!     predefined }, params: [{ key, label?, kind: length | angle | number | integer | yesno | pen | text | material | fill,
//!     value, formula? }], solids: [{ id, name?, op: box | extrude | revolve | sweep, style, visible?, …fields }],
//!     booleans: [{ id, op: difference | union, a, b }], connectors?, fixture?, planes?, sizes?, notes?, license?, parts?,
//!     hotspots?, symbol?, script? }
//!
//! Ported in this slice (BIM-001, 1/2): the recipe model and its JSON read (`readFamily`), the parameter / size helpers
//! (`sizeValues`, `instanceValues`, `fullValues`, `sizeKey`, `defaultSizeName`, `cleanValue`), and the evaluator
//! (`evaluateFamily`: driven parameters, reference planes, box / extrude / revolve / sweep solids, arrays, nested parts,
//! booleans, connectors, hotspots, the 2D symbol and script builds) with the small dependency halves it needs —
//! `family-categories` (the read side), `family-symbol` (read / evaluate / geometry) and `family-script` (comment
//! declarations, `clampInput`, `stampOf`).
//! Left for slice 2/2: the IFC writing half — `typePset` / `setTypePset`, `familyIndex` / `familyFor` / `storeFamily`,
//! `sizeTypeFor`, `sizeRows`, `makeType`, `writeSizeMaps` / `bodyItems` / `solidItem` / `nodeItem` / `profileCurve` /
//! `planeFrame` / `angleK`, `familyShape`, `footprint`, `planBounds`, `planeTo3`, `familyDetail` / `detailForScale`,
//! `projectMaterial`, `readInstance` / `writeInstance`, `dropMap` / `keepBuild` / `forgetFamilyIndex`, the script
//! preludes / `sourceFor` / starter scripts, and `family-starters` (`starterRecipe`, used by `familyFor`).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use cc_cad::expr;
use serde_json::{Map, Value as J};

use crate::draw::openings::opening_type;
use crate::family_categories as cats;
use crate::family_script as fscript;
use crate::family_symbol as sym;
use crate::family_symbol::Symbol;
use crate::js;
use crate::mep_fixtures;

/// `FAMILY_FORMAT`
pub const FAMILY_FORMAT: &str = "cadcraft-family";
/// `FAMILY_PSET`
pub const FAMILY_PSET: &str = "CadCraft_Family";
/// `SIZE_PSET`
pub const SIZE_PSET: &str = "CadCraft_FamilySize";
/// `FAMILY_OBJECT_TYPE`
pub const FAMILY_OBJECT_TYPE: &str = "Family";
/// `NOMINAL_WALL` (mm)
pub const NOMINAL_WALL: f64 = 140.0;
/// `CONTEXT_NAMES`
pub const CONTEXT_NAMES: [&str; 2] = ["WallThickness", "Face"];
/// `KINDS`
pub const KINDS: [&str; 5] = ["door", "window", "furniture", "fixture", "generic"];
/// `PARAM_KINDS`
pub const PARAM_KINDS: [&str; 9] = ["length", "angle", "number", "integer", "yesno", "pen", "text", "material", "fill"];
/// `TEXT_KINDS`
pub const TEXT_KINDS: [&str; 3] = ["text", "material", "fill"];
/// `isWordKind(kind)`
pub fn is_word_kind(kind: &str) -> bool {
    TEXT_KINDS.contains(&kind)
}
/// `SOLID_OPS`
pub const SOLID_OPS: [&str; 4] = ["box", "extrude", "revolve", "sweep"];
/// `PLANES`
pub const PLANES: [&str; 3] = ["xy", "xz", "yz"];
/// `PLANE_AXIS_KEYS`
pub const PLANE_AXIS_KEYS: [&str; 3] = ["x", "y", "z"];
/// `INSTANCE_PSET`
pub const INSTANCE_PSET: &str = "CadCraft_FamilyInstance";
/// `CONNECTOR_DOMAINS`
pub const CONNECTOR_DOMAINS: [&str; 2] = ["pipe", "duct"];
/// `CONNECTOR_DIRS`
pub fn connector_dir(dir: &str) -> Option<[f64; 3]> {
    Some(match dir {
        "+x" => [1.0, 0.0, 0.0],
        "-x" => [-1.0, 0.0, 0.0],
        "+y" => [0.0, 1.0, 0.0],
        "-y" => [0.0, -1.0, 0.0],
        "+z" => [0.0, 0.0, 1.0],
        "-z" => [0.0, 0.0, -1.0],
        _ => return None,
    })
}
/// `CONNECTOR_PSET`
pub const CONNECTOR_PSET: &str = "CadCraft_Connector";
/// `CONNECTOR_FIELDS`
pub const CONNECTOR_FIELDS: [&str; 4] = ["x", "y", "z", "size"];
/// `LIMITS`
pub const LIMIT_PARAMS: usize = 60;
pub const LIMIT_SOLIDS: usize = 200;
pub const LIMIT_BOOLEANS: usize = 100;
pub const LIMIT_POINTS: usize = 400;
pub const LIMIT_EXPR: usize = 300;
pub const LIMIT_SIZES: usize = 200;
pub const LIMIT_NAME: usize = 80;
pub const LIMIT_NOTES: usize = 2000;
pub const LIMIT_VALUE: f64 = 1e7;
pub const LIMIT_ARRAY: usize = 200;
pub const LIMIT_INSTANCES: usize = 1000;
pub const LIMIT_PARTS: usize = 50;
pub const LIMIT_NEST_DEPTH: usize = 4;
pub const LIMIT_PART_VALUES: usize = 40;
pub const LIMIT_HOTSPOTS: usize = 40;
pub const LIMIT_CONNECTORS: usize = 24;
pub const LIMIT_PLANES: usize = 40;

/// `STYLES[key]` — a name key, an RGB (0–1) and a transparency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub key: &'static str,
    pub name: &'static str,
    pub rgb: [f64; 3],
    pub tr: f64,
}
/// `STYLES` (in the JS table's order).
pub const STYLES: [Style; 9] = [
    Style { key: "frame", name: "model.style.frame", rgb: [0.93, 0.92, 0.89], tr: 0.0 },
    Style { key: "leaf", name: "model.style.leaf", rgb: [0.72, 0.56, 0.38], tr: 0.0 },
    Style { key: "glass", name: "model.style.glass", rgb: [0.62, 0.79, 0.89], tr: 0.6 },
    Style { key: "garage", name: "model.style.garage", rgb: [0.86, 0.86, 0.84], tr: 0.0 },
    Style { key: "wood", name: "fam.style.wood", rgb: [0.78, 0.64, 0.45], tr: 0.0 },
    Style { key: "metal", name: "fam.style.metal", rgb: [0.62, 0.64, 0.67], tr: 0.0 },
    Style { key: "stone", name: "fam.style.stone", rgb: [0.82, 0.8, 0.76], tr: 0.0 },
    Style { key: "solid", name: "fam.style.solid", rgb: [0.8, 0.8, 0.8], tr: 0.0 },
    Style { key: "ceramic", name: "fam.style.ceramic", rgb: [0.96, 0.96, 0.94], tr: 0.0 },
];
/// `STYLES[key]` or None.
pub fn style_of(key: &str) -> Option<&'static Style> {
    STYLES.iter().find(|s| s.key == key)
}
/// `IFC_CLASSES` (DC.123: the fixed list plus every class the category list names, first occurrence order).
pub fn ifc_classes() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for c in [
        "IfcDoor",
        "IfcWindow",
        "IfcFurniture",
        "IfcFurnishingElement",
        "IfcBuildingElementProxy",
        "IfcSanitaryTerminal",
        "IfcLightFixture",
    ] {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    for c in cats::category_classes() {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// The regex checks the reader uses, as small predicates.
fn key_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 48
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}
fn id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 24
        && b[0].is_ascii_lowercase()
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}
fn material_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && b[0].is_ascii_alphanumeric()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':' | b'-'))
}
fn system_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 24
        && b[0].is_ascii_lowercase()
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}
fn predef_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 40 && b.iter().all(|c| c.is_ascii_uppercase() || *c == b'_')
}
fn conn_mat_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 64 && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b':' | b'_' | b'-'))
}
fn stamp_ok(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('s') else { return false };
    let Some((a, b)) = rest.split_once('-') else { return false };
    !a.is_empty()
        && !b.is_empty()
        && a.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && b.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

/// `cleanText(s, max)`: control characters to spaces, runs of white space to one space, trimmed, cut to `max`
/// UTF-16 units.
fn clean_text(v: Option<&J>, max: usize) -> String {
    let raw = match v {
        None | Some(J::Null) => String::new(),
        Some(x) => cc_cad::js::to_js_string(x),
    };
    let mut out = String::new();
    let mut last_space = false;
    for c in raw.chars() {
        let ch = if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c };
        if is_js_ws(ch) {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    js::slice16(js::trim(&out), max)
}
fn is_js_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\u{0b}'
            | '\u{0c}'
            | '\r'
            | ' '
            | '\u{a0}'
            | '\u{feff}'
            | '\u{1680}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    ) || ('\u{2000}'..='\u{200a}').contains(&c)
}

/// A recipe error (`{ key, fill }`).
#[derive(Clone, Debug, PartialEq)]
pub struct FamErr {
    pub key: String,
    pub fill: J,
}
impl FamErr {
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("key".into(), J::String(self.key.clone()));
        m.insert("fill".into(), self.fill.clone());
        J::Object(m)
    }
}
fn e(key: &str) -> FamErr {
    FamErr { key: key.into(), fill: J::Object(Map::new()) }
}
fn ef(key: &str, kv: &[(&str, J)]) -> FamErr {
    let mut m = Map::new();
    for (k, v) in kv {
        m.insert((*k).into(), v.clone());
    }
    FamErr { key: key.into(), fill: J::Object(m) }
}
fn fill_obj(kv: &[(&str, J)]) -> J {
    let mut m = Map::new();
    for (k, v) in kv {
        m.insert((*k).into(), v.clone());
    }
    J::Object(m)
}
fn js_str(s: &str) -> J {
    J::String(s.to_string())
}
fn js_int(n: i64) -> J {
    J::from(n)
}
fn js_u(n: usize) -> J {
    js::ju(n)
}

fn is_obj(v: Option<&J>) -> bool {
    matches!(v, Some(J::Object(_)))
}
fn some_str(v: Option<&J>) -> Option<&str> {
    match v {
        Some(J::String(s)) => Some(s),
        _ => None,
    }
}
/// `String(v ?? '')`
fn js_string(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(x) => cc_cad::js::to_js_string(x),
    }
}
/// `String(v?.field ?? '')`: a property the value may not have (a non-object or a missing key reads as '').
fn prop_string(v: &J, field: &str) -> String {
    match v.get(field) {
        None | Some(J::Null) => String::new(),
        Some(x) => cc_cad::js::to_js_string(x),
    }
}
/// `Number(v)` (`undefined` → NaN)
fn js_number(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(x) => cc_cad::js::to_number(x),
    }
}
fn is_obj_ref(v: &J) -> bool {
    v.is_object()
}
/// `exprField(v)`: a finite number in the value bound, or text the parser takes (trimmed).
fn expr_field(v: Option<&J>) -> Option<String> {
    match v {
        Some(J::Number(n)) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if x.is_finite() && x.abs() <= LIMIT_VALUE { Some(js::num_str(x)) } else { None }
        }
        Some(J::String(s)) => {
            let t = js::trim(s);
            if t.is_empty() || js::len16(t) > LIMIT_EXPR {
                None
            } else if expr::parses(t) {
                Some(t.to_string())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// A parameter's value: a number (the numeric kinds) or a word (text, material, fill).
#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    Num(f64),
    Word(String),
}
impl ParamValue {
    pub fn to_json(&self) -> J {
        match self {
            ParamValue::Num(n) => js::jn(*n),
            ParamValue::Word(s) => J::String(s.clone()),
        }
    }
}
fn script_val(v: &ParamValue) -> fscript::ScriptVal {
    match v {
        ParamValue::Num(n) => fscript::ScriptVal::Num(*n),
        ParamValue::Word(s) => fscript::ScriptVal::Str(s.clone()),
    }
}
fn param_val(v: &fscript::ScriptVal) -> ParamValue {
    match v {
        fscript::ScriptVal::Num(n) => ParamValue::Num(*n),
        fscript::ScriptVal::Str(s) => ParamValue::Word(s.clone()),
    }
}

/// One recipe parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub key: String,
    pub kind: String,
    pub value: ParamValue,
    pub instance: bool,
    pub label: Option<String>,
    pub formula: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub choices: Option<Vec<String>>,
}
impl Param {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("key".into(), J::String(self.key.clone()));
        m.insert("kind".into(), J::String(self.kind.clone()));
        m.insert("value".into(), self.value.to_json());
        if self.instance {
            m.insert("instance".into(), J::Bool(true));
        }
        if let Some(l) = &self.label {
            m.insert("label".into(), J::String(l.clone()));
        }
        if let Some(f) = &self.formula {
            m.insert("formula".into(), J::String(f.clone()));
        }
        if let Some(n) = self.min {
            m.insert("min".into(), js::jn(n));
        }
        if let Some(n) = self.max {
            m.insert("max".into(), js::jn(n));
        }
        if let Some(c) = &self.choices {
            m.insert("choices".into(), J::Array(c.iter().map(|x| J::String(x.clone())).collect()));
        }
        J::Object(m)
    }
}

/// A reference plane.
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    pub name: String,
    pub axis: String,
    pub offset: String,
}
impl Plane {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("name".into(), J::String(self.name.clone()));
        m.insert("axis".into(), J::String(self.axis.clone()));
        m.insert("offset".into(), J::String(self.offset.clone()));
        J::Object(m)
    }
}

/// A profile point: two expressions and a bulge (`round(b, 12)`; 0 when none).
#[derive(Clone, Debug, PartialEq)]
pub struct ProfilePt {
    pub u: String,
    pub v: String,
    pub bulge: f64,
}
impl ProfilePt {
    fn to_json(&self) -> J {
        let mut a = vec![J::String(self.u.clone()), J::String(self.v.clone())];
        if self.bulge != 0.0 {
            a.push(js::jn(self.bulge));
        }
        J::Array(a)
    }
}

/// A solid's array: count and step, as expressions.
#[derive(Clone, Debug, PartialEq)]
pub struct SolidArray {
    pub count: String,
    pub dx: String,
    pub dy: String,
    pub dz: String,
}
impl SolidArray {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("count".into(), J::String(self.count.clone()));
        m.insert("dx".into(), J::String(self.dx.clone()));
        m.insert("dy".into(), J::String(self.dy.clone()));
        m.insert("dz".into(), J::String(self.dz.clone()));
        J::Object(m)
    }
}

/// One recipe solid (fields are expressions; a field that failed validation is empty and the family is refused).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Solid {
    pub id: String,
    pub op: String,
    pub style: String,
    pub name: Option<String>,
    pub material: Option<String>,
    pub detail: Option<String>,
    pub visible: Option<String>,
    pub array: Option<SolidArray>,
    pub box_: Option<[String; 6]>,
    pub plane: Option<String>,
    pub at: Option<String>,
    pub profile: Option<Vec<ProfilePt>>,
    pub depth: Option<String>,
    pub axis: Option<[String; 4]>,
    pub angle: Option<String>,
    pub path: Option<Vec<[String; 3]>>,
    pub radius: Option<String>,
}
impl Solid {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), J::String(self.id.clone()));
        m.insert("op".into(), J::String(self.op.clone()));
        m.insert("style".into(), J::String(self.style.clone()));
        if let Some(n) = &self.name {
            m.insert("name".into(), J::String(n.clone()));
        }
        if let Some(n) = &self.material {
            m.insert("material".into(), J::String(n.clone()));
        }
        if let Some(d) = &self.detail {
            m.insert("detail".into(), J::String(d.clone()));
        }
        if let Some(v) = &self.visible {
            m.insert("visible".into(), J::String(v.clone()));
        }
        if let Some(a) = &self.array {
            m.insert("array".into(), a.to_json());
        }
        if self.op == "box" {
            if let Some(b) = &self.box_ {
                for (k, v) in ["x0", "y0", "z0", "x1", "y1", "z1"].iter().zip(b.iter()) {
                    m.insert((*k).into(), J::String(v.clone()));
                }
            }
        } else if self.op == "extrude" || self.op == "revolve" {
            if let Some(p) = &self.plane {
                m.insert("plane".into(), J::String(p.clone()));
            }
            if let Some(a) = &self.at {
                m.insert("at".into(), J::String(a.clone()));
            }
            if let Some(pr) = &self.profile {
                m.insert("profile".into(), J::Array(pr.iter().map(ProfilePt::to_json).collect()));
            }
            if self.op == "extrude" {
                if let Some(d) = &self.depth {
                    m.insert("depth".into(), J::String(d.clone()));
                }
            } else {
                if let Some(ax) = &self.axis {
                    m.insert("axis".into(), J::Array(ax.iter().map(|x| J::String(x.clone())).collect()));
                }
                if let Some(a) = &self.angle {
                    m.insert("angle".into(), J::String(a.clone()));
                }
            }
        } else {
            if let Some(p) = &self.path {
                m.insert("path".into(), J::Array(p.iter().map(|x| J::Array(x.iter().map(|s| J::String(s.clone())).collect())).collect()));
            }
            if let Some(r) = &self.radius {
                m.insert("radius".into(), J::String(r.clone()));
            }
        }
        J::Object(m)
    }
}

/// A boolean of two earlier solids (or booleans).
#[derive(Clone, Debug, PartialEq)]
pub struct BoolOp {
    pub id: String,
    pub op: String,
    pub a: String,
    pub b: String,
}
impl BoolOp {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), J::String(self.id.clone()));
        m.insert("op".into(), J::String(self.op.clone()));
        m.insert("a".into(), J::String(self.a.clone()));
        m.insert("b".into(), J::String(self.b.clone()));
        J::Object(m)
    }
}

/// A nested family (0.7 BIM-FAM-MORE 6).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Part {
    pub id: String,
    pub family: String,
    pub at: [String; 3],
    pub rot: Option<String>,
    pub visible: Option<String>,
    pub values: Option<Vec<(String, String)>>,
}
impl Part {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), J::String(self.id.clone()));
        m.insert("family".into(), J::String(self.family.clone()));
        m.insert("at".into(), J::Array(self.at.iter().map(|s| J::String(s.clone())).collect()));
        if let Some(r) = &self.rot {
            m.insert("rot".into(), J::String(r.clone()));
        }
        if let Some(v) = &self.visible {
            m.insert("visible".into(), J::String(v.clone()));
        }
        if let Some(vs) = &self.values {
            let mut vm = Map::new();
            for (k, v) in vs {
                vm.insert(k.clone(), J::String(v.clone()));
            }
            m.insert("values".into(), J::Object(vm));
        }
        J::Object(m)
    }
}

/// A connector on an unhosted family.
#[derive(Clone, Debug, PartialEq)]
pub struct Connector {
    pub id: String,
    pub domain: String,
    pub name: Option<String>,
    pub system: String,
    pub x: String,
    pub y: String,
    pub z: String,
    pub size: String,
    pub dir: String,
    pub flow: String,
    pub mat: Option<String>,
}
impl Connector {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), J::String(self.id.clone()));
        m.insert("domain".into(), J::String(self.domain.clone()));
        if let Some(n) = &self.name {
            m.insert("name".into(), J::String(n.clone()));
        }
        m.insert("system".into(), J::String(self.system.clone()));
        for (k, v) in [("x", &self.x), ("y", &self.y), ("z", &self.z), ("size", &self.size)] {
            m.insert(k.into(), J::String(v.clone()));
        }
        m.insert("dir".into(), J::String(self.dir.clone()));
        m.insert("flow".into(), J::String(self.flow.clone()));
        if let Some(mt) = &self.mat {
            m.insert("mat".into(), J::String(mt.clone()));
        }
        J::Object(m)
    }
}

/// A drag hotspot (0.7 BIM-FAM-MORE 3).
#[derive(Clone, Debug, PartialEq)]
pub struct Hotspot {
    pub id: String,
    pub kind: String,
    pub axis: String,
    pub drives: String,
    pub name: Option<String>,
    pub at: [String; 3],
    pub to: Option<[String; 3]>,
}
impl Hotspot {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), J::String(self.id.clone()));
        m.insert("kind".into(), J::String(self.kind.clone()));
        m.insert("axis".into(), J::String(self.axis.clone()));
        m.insert("drives".into(), J::String(self.drives.clone()));
        if let Some(n) = &self.name {
            m.insert("name".into(), J::String(n.clone()));
        }
        m.insert("at".into(), J::Array(self.at.iter().map(|s| J::String(s.clone())).collect()));
        if let Some(t) = &self.to {
            m.insert("to".into(), J::Array(t.iter().map(|s| J::String(s.clone())).collect()));
        }
        J::Object(m)
    }
}

/// A size kept in a family file.
#[derive(Clone, Debug, PartialEq)]
pub struct FamSize {
    pub name: String,
    pub values: Vec<(String, f64)>,
}
impl FamSize {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("name".into(), J::String(self.name.clone()));
        let mut vm = Map::new();
        for (k, v) in &self.values {
            vm.insert(k.clone(), js::jn(*v));
        }
        m.insert("values".into(), J::Object(vm));
        J::Object(m)
    }
}

/// The license field.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct License {
    pub id: Option<String>,
    pub holder: Option<String>,
}
impl License {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        if let Some(i) = &self.id {
            m.insert("id".into(), J::String(i.clone()));
        }
        if let Some(h) = &self.holder {
            m.insert("holder".into(), J::String(h.clone()));
        }
        J::Object(m)
    }
}

/// What a script built at one stamp: solids, booleans and (optionally) parts.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ScriptBuild {
    pub solids: Vec<Solid>,
    pub booleans: Vec<BoolOp>,
    pub parts: Option<Vec<Part>>,
}
impl ScriptBuild {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("solids".into(), J::Array(self.solids.iter().map(Solid::to_json).collect()));
        m.insert("booleans".into(), J::Array(self.booleans.iter().map(BoolOp::to_json).collect()));
        if let Some(p) = &self.parts {
            m.insert("parts".into(), J::Array(p.iter().map(Part::to_json).collect()));
        }
        J::Object(m)
    }
}

/// The script of a script family (MW.968).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ScriptData {
    pub lang: String,
    pub text: String,
    pub builds: Vec<(String, ScriptBuild)>,
}
impl ScriptData {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("lang".into(), J::String(self.lang.clone()));
        m.insert("text".into(), J::String(self.text.clone()));
        if !self.builds.is_empty() {
            let mut bm = Map::new();
            for (k, b) in &self.builds {
                bm.insert(k.clone(), b.to_json());
            }
            m.insert("builds".into(), J::Object(bm));
        }
        J::Object(m)
    }
}

/// The family's IFC class and predefined type.
#[derive(Clone, Debug, PartialEq)]
pub struct IfcSpec {
    pub class: String,
    pub predefined: Option<String>,
}
impl Default for IfcSpec {
    fn default() -> Self {
        IfcSpec { class: "IfcBuildingElementProxy".into(), predefined: None }
    }
}
impl IfcSpec {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("class".into(), J::String(self.class.clone()));
        if let Some(p) = &self.predefined {
            m.insert("predefined".into(), J::String(p.clone()));
        }
        J::Object(m)
    }
}

/// A family recipe, as read.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Family {
    pub format: String,
    pub version: i64,
    pub revision: Option<i64>,
    pub key: String,
    pub name: String,
    pub kind: String,
    pub host: String,
    pub category: Option<String>,
    pub hosting: Option<String>,
    pub ifc: IfcSpec,
    pub base: String,
    pub starter: bool,
    pub fixture: Option<String>,
    pub script: Option<ScriptData>,
    pub params: Vec<Param>,
    pub planes: Vec<Plane>,
    pub solids: Vec<Solid>,
    pub booleans: Vec<BoolOp>,
    pub parts: Vec<Part>,
    pub connectors: Vec<Connector>,
    pub hotspots: Vec<Hotspot>,
    pub symbol: Option<Symbol>,
    pub sizes: Option<Vec<FamSize>>,
    pub notes: Option<String>,
    pub license: Option<License>,
}

impl Family {
    /// The recipe as the JS `f` object (`JSON.stringify` key order).
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("format".into(), J::String(self.format.clone()));
        m.insert("version".into(), js_int(self.version));
        if let Some(r) = self.revision {
            m.insert("revision".into(), js_int(r));
        }
        m.insert("key".into(), J::String(self.key.clone()));
        m.insert("name".into(), J::String(self.name.clone()));
        m.insert("kind".into(), J::String(self.kind.clone()));
        m.insert("host".into(), J::String(self.host.clone()));
        if let Some(c) = &self.category {
            m.insert("category".into(), J::String(c.clone()));
        }
        if let Some(h) = &self.hosting {
            m.insert("hosting".into(), J::String(h.clone()));
        }
        m.insert("ifc".into(), self.ifc.to_json());
        m.insert("base".into(), J::String(self.base.clone()));
        if self.starter {
            m.insert("starter".into(), J::Bool(true));
        }
        if let Some(f) = &self.fixture {
            m.insert("fixture".into(), J::String(f.clone()));
        }
        if let Some(s) = &self.script {
            m.insert("script".into(), s.to_json());
        }
        m.insert("params".into(), J::Array(self.params.iter().map(Param::to_json).collect()));
        if !self.planes.is_empty() {
            m.insert("planes".into(), J::Array(self.planes.iter().map(Plane::to_json).collect()));
        }
        m.insert("solids".into(), J::Array(self.solids.iter().map(Solid::to_json).collect()));
        m.insert("booleans".into(), J::Array(self.booleans.iter().map(BoolOp::to_json).collect()));
        if !self.parts.is_empty() {
            m.insert("parts".into(), J::Array(self.parts.iter().map(Part::to_json).collect()));
        }
        if !self.connectors.is_empty() {
            m.insert("connectors".into(), J::Array(self.connectors.iter().map(Connector::to_json).collect()));
        }
        if !self.hotspots.is_empty() {
            m.insert("hotspots".into(), J::Array(self.hotspots.iter().map(Hotspot::to_json).collect()));
        }
        if let Some(s) = &self.symbol {
            m.insert("symbol".into(), s.to_json());
        }
        if let Some(sz) = &self.sizes {
            m.insert("sizes".into(), J::Array(sz.iter().map(FamSize::to_json).collect()));
        }
        if let Some(n) = &self.notes {
            m.insert("notes".into(), J::String(n.clone()));
        }
        if let Some(l) = &self.license {
            m.insert("license".into(), l.to_json());
        }
        J::Object(m)
    }
}

/// The result of `readFamily`: ok, the family when there were no errors, and every error in order.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadResult {
    pub ok: bool,
    pub family: Option<Family>,
    pub errors: Vec<FamErr>,
}
impl ReadResult {
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("ok".into(), J::Bool(self.ok));
        m.insert(
            "family".into(),
            match &self.family {
                Some(f) => f.to_json(),
                None => J::Null,
            },
        );
        m.insert("errors".into(), J::Array(self.errors.iter().map(FamErr::to_json).collect()));
        J::Object(m)
    }
}

/// `fieldAxis(s, field)`: the axis a plane must be on for this field of this solid to name it.
pub fn field_axis(s: &Solid, field: &str) -> Option<char> {
    if s.op == "box" {
        let b = field.as_bytes();
        return if b.len() == 2 && matches!(b[0], b'x' | b'y' | b'z') && matches!(b[1], b'0' | b'1') { Some(b[0] as char) } else { None };
    }
    if (s.op == "extrude" || s.op == "revolve") && field == "at" {
        return match s.plane.as_deref() {
            Some("xy") => Some('z'),
            Some("xz") => Some('y'),
            Some("yz") => Some('x'),
            _ => None,
        };
    }
    None
}

/// `planeNames(fam, axis)`: the names of the reference planes on one axis.
pub fn plane_names(fam: &Family, axis: Option<char>) -> Vec<String> {
    match axis {
        Some(a) => fam.planes.iter().filter(|p| p.axis.len() == 1 && p.axis.as_bytes()[0] as char == a).map(|p| p.name.clone()).collect(),
        None => Vec::new(),
    }
}

/// `cleanValue(kind, value)`: a parameter's value as its kind keeps it (untrusted).
pub fn clean_value(kind: &str, value: Option<&J>) -> ParamValue {
    if kind == "text" {
        return ParamValue::Word(clean_text(value, 120));
    }
    if kind == "material" {
        let s = js::trim(&js_string(value)).to_string();
        return ParamValue::Word(if material_ok(&s) { s } else { String::new() });
    }
    if kind == "fill" {
        return ParamValue::Word(match value {
            Some(J::String(s)) if sym::FILL_KEYS.contains(&s.as_str()) => s.clone(),
            _ => "none".into(),
        });
    }
    let v = js_number(value);
    if !v.is_finite() || v.abs() > LIMIT_VALUE {
        return ParamValue::Num(if kind == "pen" { 1.0 } else { 0.0 });
    }
    if kind == "yesno" {
        return ParamValue::Num(if v != 0.0 { 1.0 } else { 0.0 });
    }
    if kind == "integer" {
        return ParamValue::Num(js::round(v));
    }
    if kind == "pen" {
        return ParamValue::Num(js::min(16.0, js::max(1.0, js::round(v))));
    }
    ParamValue::Num(v)
}

/// `newFamilyKey(rand)`: "fam-" + 8 letters / digits drawn from `rand()`.
pub fn new_family_key(rand: &mut dyn FnMut() -> f64) -> String {
    const ALPHA: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut s = String::from("fam-");
    for _ in 0..8 {
        let r = rand();
        let idx = ((r * 36.0).floor() as i64) % 36;
        s.push(ALPHA[((idx + 36) % 36) as usize] as char);
    }
    s
}

/// `fieldAxis` of a box/plane field; `fieldsOf(solid)`: every expression of a solid as `[field, text]`.
pub fn fields_of(s: &Solid) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    if let Some(v) = &s.visible {
        out.push(("visible".into(), v.clone()));
    }
    if let Some(a) = &s.array {
        for (k, v) in [("count", &a.count), ("dx", &a.dx), ("dy", &a.dy), ("dz", &a.dz)] {
            out.push((format!("array {k}"), v.clone()));
        }
    }
    if s.op == "box" {
        if let Some(b) = &s.box_ {
            for (k, v) in ["x0", "y0", "z0", "x1", "y1", "z1"].iter().zip(b.iter()) {
                out.push(((*k).to_string(), v.clone()));
            }
        }
    } else if s.op == "extrude" || s.op == "revolve" {
        if let Some(a) = &s.at {
            out.push(("at".into(), a.clone()));
        }
        if let Some(pr) = &s.profile {
            for (i, p) in pr.iter().enumerate() {
                out.push((format!("profile {} u", i + 1), p.u.clone()));
                out.push((format!("profile {} v", i + 1), p.v.clone()));
            }
        }
        if s.op == "extrude" {
            if let Some(d) = &s.depth {
                out.push(("depth".into(), d.clone()));
            }
        } else {
            if let Some(ax) = &s.axis {
                for (i, a) in ax.iter().enumerate() {
                    out.push((format!("axis {}", i + 1), a.clone()));
                }
            }
            if let Some(a) = &s.angle {
                out.push(("angle".into(), a.clone()));
            }
        }
    } else {
        if let Some(pa) = &s.path {
            for (i, p) in pa.iter().enumerate() {
                for (j, x) in p.iter().enumerate() {
                    out.push((format!("path {} {}", i + 1, b"xyz"[j] as char), x.clone()));
                }
            }
        }
        if let Some(r) = &s.radius {
            out.push(("radius".into(), r.clone()));
        }
    }
    out
}

/// `hotspotExprs(h)`: every expression of a hotspot as `[field, text]`.
pub fn hotspot_exprs(h: &Hotspot) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = ["x", "y", "z"].iter().enumerate().map(|(i, k)| (format!("at {k}"), h.at[i].clone())).collect();
    if let Some(t) = &h.to {
        for (i, k) in ["x", "y", "z"].iter().enumerate() {
            out.push((format!("to {k}"), t[i].clone()));
        }
    }
    out
}

/// `partExprs(p)`: every parent-side expression of a nested part as `[field, text]`.
pub fn part_exprs(p: &Part) -> Vec<(String, String)> {
    let mut out = vec![("at x".to_string(), p.at[0].clone()), ("at y".to_string(), p.at[1].clone()), ("at z".to_string(), p.at[2].clone())];
    if let Some(r) = &p.rot {
        out.push(("rot".into(), r.clone()));
    }
    if let Some(v) = &p.visible {
        out.push(("visible".into(), v.clone()));
    }
    out
}

/// The opening type kind of a starter key: `openingType(key)?.kind` ('door' | 'window').
fn opening_kind(key: &str) -> Option<&'static str> {
    // The roof window (0.14 MW.221) is a window starter in opening-types.js but is not in the Rust opening table yet.
    if key == "win-roof" {
        return Some("window");
    }
    opening_type(key).map(|t| if t.door { "door" } else { "window" })
}

/// `readFamily(obj)`: read an untrusted recipe.
pub fn read_family(obj: &J) -> ReadResult {
    let fail = |key: &str| ReadResult { ok: false, family: None, errors: vec![e(key)] };
    if !is_obj_ref(obj) {
        return fail("fam.err.notfamily");
    }
    if some_str(obj.get("format")) != Some(FAMILY_FORMAT) {
        return fail("fam.err.notfamily");
    }
    if obj.get("version").and_then(J::as_f64) != Some(1.0) {
        let v = js::slice16(&js_string(obj.get("version")), 12);
        return ReadResult { ok: false, family: None, errors: vec![ef("fam.err.version", &[("v", js_str(&v))])] };
    }
    let mut errors: Vec<FamErr> = Vec::new();
    let mut m: Map<String, J> = obj.as_object().cloned().unwrap_or_default();
    let mut declared: Option<fscript::Declared> = None;
    let mut script: Option<ScriptData> = None;
    // MW.968: a script family's parameters and hotspots are what its comment lines declare; its solids come from running it
    if let Some(J::Object(s)) = m.get("script") {
        let s = s.clone();
        let lang = s.get("lang").and_then(J::as_str).unwrap_or("").to_string();
        let lang = lang.as_str();
        let text = match s.get("text") {
            Some(J::String(t)) => Some(t.clone()),
            _ => None,
        };
        let bad_text = text.as_ref().is_none_or(|t| js::len16(t) > fscript::MAX_SCRIPT);
        if !fscript::SCRIPT_LANGS.contains(&lang) || bad_text {
            return fail("fam.err.script.text");
        }
        if m.get("host") == Some(&J::String("wall".into())) {
            return fail("fam.err.script.hosted");
        }
        let text = text.unwrap_or_default();
        let decl = match fscript::parse_declared(&text) {
            Ok(d) => d,
            Err(er) => {
                return ReadResult {
                    ok: false,
                    family: None,
                    errors: vec![ef("fam.err.script.declare", &[("line", js_int(er.line as i64)), ("name", js_str(&er.name))])],
                };
            }
        };
        // labels from the params the recipe carried before the declaration replaced them
        let mut labels: Vec<(String, J)> = Vec::new();
        if let Some(J::Array(ps)) = m.get("params") {
            for p in ps {
                if let Some(J::Object(po)) = Some(p)
                    && let Some(J::String(k)) = po.get("key")
                {
                    labels.push((k.clone(), po.get("label").cloned().unwrap_or(J::Null)));
                }
            }
        }
        let is_truthy = |v: &J| -> bool {
            match v {
                J::Null => false,
                J::Bool(b) => *b,
                J::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
                J::String(s) => !s.is_empty(),
                _ => true,
            }
        };
        let params: Vec<J> = decl
            .inputs
            .iter()
            .map(|p| {
                let mut pm = Map::new();
                pm.insert("key".into(), J::String(p.key.clone()));
                pm.insert("kind".into(), J::String(p.kind.clone()));
                pm.insert(
                    "value".into(),
                    match &p.value {
                        fscript::ScriptVal::Num(n) => js::jn(*n),
                        fscript::ScriptVal::Str(s) => J::String(s.clone()),
                    },
                );
                if let Some((_, l)) = labels.iter().find(|(k, _)| *k == p.key)
                    && is_truthy(l)
                {
                    pm.insert("label".into(), l.clone());
                }
                J::Object(pm)
            })
            .collect();
        let hotspots: Vec<J> = decl
            .handles
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let mut hm = Map::new();
                hm.insert("id".into(), J::String(format!("h{}", i + 1)));
                hm.insert("kind".into(), J::String("point".into()));
                hm.insert("axis".into(), J::String(h.axis.clone()));
                hm.insert("drives".into(), J::String(h.input.clone()));
                hm.insert("at".into(), J::Array(h.at.iter().map(|s| J::String(s.clone())).collect()));
                J::Object(hm)
            })
            .collect();
        let connectors: Vec<J> = decl
            .connectors
            .iter()
            .map(|c| {
                let mut cm = Map::new();
                cm.insert("id".into(), J::String(c.id.clone()));
                cm.insert("domain".into(), J::String(c.domain.clone()));
                cm.insert("system".into(), J::String(c.system.clone()));
                cm.insert("x".into(), J::String(c.x.clone()));
                cm.insert("y".into(), J::String(c.y.clone()));
                cm.insert("z".into(), J::String(c.z.clone()));
                cm.insert("dir".into(), J::String(c.dir.clone()));
                cm.insert("size".into(), J::String(c.size.clone()));
                cm.insert("flow".into(), J::String(c.flow.clone()));
                if let Some(n) = &c.name {
                    cm.insert("name".into(), J::String(n.clone()));
                }
                J::Object(cm)
            })
            .collect();
        m.insert("params".into(), J::Array(params));
        m.insert("hotspots".into(), J::Array(hotspots));
        m.insert("solids".into(), J::Array(Vec::new()));
        m.insert("booleans".into(), J::Array(Vec::new()));
        m.insert("parts".into(), J::Array(Vec::new()));
        m.insert("planes".into(), J::Array(Vec::new()));
        m.insert("connectors".into(), J::Array(connectors));
        m.remove("symbol");
        m.insert("script".into(), J::Object(s));
        script = Some(ScriptData { lang: lang.to_string(), text, builds: Vec::new() });
        declared = Some(decl);
    }
    let get = |k: &str| m.get(k);
    let mut f = Family {
        format: FAMILY_FORMAT.into(),
        version: 1,
        key: String::new(),
        name: String::new(),
        kind: "generic".into(),
        host: "none".into(),
        ifc: IfcSpec::default(),
        ..Family::default()
    };
    if let Some(J::Number(n)) = get("revision")
        && let Some(x) = n.as_f64()
        && x.is_finite()
        && x.fract() == 0.0
        && x >= 0.0
        && x < 1e9
    {
        f.revision = Some(x as i64);
    }
    // keys and names
    match some_str(get("key")) {
        Some(k) if key_ok(k) => f.key = k.to_string(),
        _ => errors.push(e("fam.err.key")),
    }
    let name = clean_text(get("name"), LIMIT_NAME);
    if name.is_empty() {
        errors.push(e("fam.err.name"));
    } else {
        f.name = name;
    }
    if let Some(J::String(k)) = get("kind")
        && KINDS.contains(&k.as_str())
    {
        f.kind = k.clone();
    }
    if some_str(get("host")) == Some("wall") {
        f.host = "wall".into();
    }
    // DC.123: the category and how a family is hosted when it is not in a wall
    if let Some(c) = get("category")
        && !matches!(c, J::Null)
    {
        f.category = Some(match some_str(Some(c)) {
            Some(k) if cats::is_category(k) => k.to_string(),
            _ => cats::GENERIC.to_string(),
        });
    }
    if let Some(J::String(h)) = get("hosting")
        && cats::HOSTINGS.contains(&h.as_str())
        && h != "wall"
    {
        f.hosting = Some(h.clone());
    }
    let ifc: Option<&Map<String, J>> = match get("ifc") {
        Some(J::Object(o)) => Some(o),
        _ => None,
    };
    let (ifc_class, ifc_pre): (Option<&str>, Option<&str>) = match ifc {
        Some(o) => (some_str(o.get("class")), some_str(o.get("predefined"))),
        None => {
            if let Some(c) = &f.category {
                let row = cats::category_of(c);
                (Some(row.ifc_class), row.ifc_predefined)
            } else {
                (None, None)
            }
        }
    };
    let classes = ifc_classes();
    f.ifc = IfcSpec {
        class: match ifc_class {
            Some(c) if classes.contains(&c) => c.to_string(),
            _ => "IfcBuildingElementProxy".into(),
        },
        predefined: match ifc_pre {
            Some(p) if predef_ok(p) => Some(p.to_string()),
            _ => None,
        },
    };
    f.base = String::new();
    if f.host == "wall" {
        let ot = some_str(get("base")).and_then(opening_kind);
        if ot.is_none() || (f.kind != "door" && f.kind != "window") || ot != Some(f.kind.as_str()) {
            errors.push(e("fam.err.base"));
        } else {
            f.base = some_str(get("base")).unwrap_or_default().to_string();
        }
        f.ifc.class = if f.kind == "door" { "IfcDoor".into() } else { "IfcWindow".into() };
    } else if f.ifc.class == "IfcDoor" || f.ifc.class == "IfcWindow" {
        f.ifc.class = "IfcBuildingElementProxy".into();
    }
    if get("starter") == Some(&J::Bool(true)) {
        f.starter = true;
    }
    if let Some(fx) = get("fixture")
        && !matches!(fx, J::Null)
        && !matches!(fx, J::String(s) if s.is_empty())
    {
        let kinds = mep_fixtures::fixture_kinds();
        let ok = f.host != "wall" && some_str(Some(fx)).is_some_and(|k| kinds.contains(&k));
        if ok {
            f.fixture = some_str(Some(fx)).map(str::to_string);
        } else {
            errors.push(e("fam.err.fixture"));
        }
    }
    if script.is_some() {
        f.script = script.clone();
    }
    // parameters
    let params_in: Vec<J> = match get("params") {
        Some(J::Array(a)) => a.iter().take(LIMIT_PARAMS + 1).cloned().collect(),
        _ => Vec::new(),
    };
    if params_in.len() > LIMIT_PARAMS {
        errors.push(ef("fam.err.toomany", &[("what", js_str("params")), ("n", js_u(LIMIT_PARAMS))]));
    }
    let mut seen: Vec<String> = CONTEXT_NAMES.iter().map(|s| (*s).to_string()).collect();
    for p in params_in.iter().take(LIMIT_PARAMS) {
        let key = match p.get("key") {
            Some(J::String(k)) => Some(k.clone()),
            _ => None,
        };
        let key_ok2 = key.as_deref().is_some_and(|k| expr::name_ok(k) && !expr::reserved(k) && !seen.contains(&k.to_string()));
        if !is_obj_ref(p) || !key_ok2 {
            let nm = js::slice16(&prop_string(p, "key"), 40);
            errors.push(ef("fam.err.param", &[("name", js_str(&nm))]));
            continue;
        }
        let key = key.unwrap_or_default();
        seen.push(key.clone());
        let kind = match p.get("kind") {
            Some(J::String(k)) if PARAM_KINDS.contains(&k.as_str()) => k.clone(),
            _ => "number".into(),
        };
        let mut q = Param {
            key: key.clone(),
            kind: kind.clone(),
            value: clean_value(&kind, p.get("value")),
            instance: false,
            label: None,
            formula: None,
            min: None,
            max: None,
            choices: None,
        };
        let formula_present = match p.get("formula") {
            None | Some(J::Null) => false,
            Some(J::String(s)) => !s.is_empty(),
            Some(_) => true,
        };
        if p.get("instance") == Some(&J::Bool(true)) && !formula_present {
            q.instance = true;
        }
        if let Some(l) = p.get("label")
            && !matches!(l, J::Null)
        {
            let l = clean_text(Some(l), LIMIT_NAME);
            if !l.is_empty() {
                q.label = Some(l);
            }
        }
        if formula_present && !is_word_kind(&kind) {
            match expr_field(p.get("formula")) {
                None => errors.push(ef("fam.err.formula", &[("name", js_str(&key))])),
                Some(fx) => q.formula = Some(fx),
            }
        }
        f.params.push(q);
    }
    if let Some(decl) = &declared {
        for q in &mut f.params {
            if let Some(d) = decl.inputs.iter().find(|p| p.key == q.key) {
                if let Some(mn) = d.min {
                    q.min = Some(mn);
                    q.max = d.max;
                }
                if let Some(ch) = &d.choices {
                    q.choices = Some(ch.clone());
                }
            }
        }
    }
    if f.host == "wall" {
        for k in ["Width", "Height"] {
            let p = f.params.iter().find(|x| x.key == k);
            let ok = p.is_some_and(|p| p.kind == "length" && p.formula.is_none() && !p.instance);
            if !ok {
                errors.push(ef("fam.err.needs", &[("name", js_str(k))]));
            }
        }
    }
    // reference planes
    let planes_in: Vec<J> = match get("planes") {
        Some(J::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    if planes_in.len() > LIMIT_PLANES {
        errors.push(ef("fam.err.toomany", &[("what", js_str("planes")), ("n", js_u(LIMIT_PLANES))]));
    }
    for p in planes_in.iter().take(LIMIT_PLANES) {
        let offset = if is_obj_ref(p) { expr_field(p.get("offset")) } else { None };
        let pname = some_str(p.get("name"));
        let ok = is_obj_ref(p)
            && pname.is_some_and(|n| expr::name_ok(n) && js::len16(n) <= 40 && !expr::reserved(n) && !seen.contains(&n.to_string()))
            && some_str(p.get("axis")).is_some_and(|a| PLANE_AXIS_KEYS.contains(&a))
            && offset.is_some();
        if !ok {
            let raw = js_string(p.get("name"));
            errors.push(ef("fam.err.plane", &[("name", js_str(&js::slice16(&raw, 40)))]));
            continue;
        }
        let pname = pname.unwrap_or_default().to_string();
        seen.push(pname.clone());
        f.planes.push(Plane { name: pname, axis: some_str(p.get("axis")).unwrap_or("x").to_string(), offset: offset.unwrap_or_default() });
    }
    // solids
    let solids_in: Vec<J> = match get("solids") {
        Some(J::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    if solids_in.len() > LIMIT_SOLIDS {
        errors.push(ef("fam.err.toomany", &[("what", js_str("solids")), ("n", js_u(LIMIT_SOLIDS))]));
    }
    let mut id_seen: Vec<String> = Vec::new();
    let pts = |s: &J, k: &str, dim: usize, min: usize, errors: &mut Vec<FamErr>, id: &str| -> Vec<Vec<String>> {
        let arr: Option<&Vec<J>> = match s.get(k) {
            Some(J::Array(a)) => Some(a),
            _ => None,
        };
        let Some(arr) = arr else {
            errors.push(ef("fam.err.points", &[("id", js_str(id))]));
            return Vec::new();
        };
        if arr.len() < min || arr.len() > LIMIT_POINTS {
            errors.push(ef("fam.err.points", &[("id", js_str(id))]));
            return Vec::new();
        }
        let mut out: Vec<Vec<String>> = Vec::new();
        for p in arr {
            let Some(pa) = p.as_array() else {
                errors.push(ef("fam.err.points", &[("id", js_str(id))]));
                continue;
            };
            if pa.len() < dim {
                errors.push(ef("fam.err.points", &[("id", js_str(id))]));
                continue;
            }
            let mut coords: Vec<Option<String>> = Vec::new();
            for x in pa.iter().take(dim) {
                coords.push(expr_field(Some(x)));
            }
            if coords.iter().any(Option::is_none) {
                errors.push(ef("fam.err.points", &[("id", js_str(id))]));
                continue;
            }
            let mut v: Vec<String> = coords.into_iter().map(Option::unwrap_or_default).collect();
            if dim == 2 && pa.len() > 2 {
                let b = js_number(pa.get(2));
                if b.is_finite() && b.abs() <= 10.0 && b != 0.0 {
                    v.push(js::num_str(round_d(b, 12)));
                }
            }
            out.push(v);
        }
        out
    };
    for s in solids_in.iter().take(LIMIT_SOLIDS) {
        let sid = some_str(s.get("id"));
        let op = some_str(s.get("op"));
        let ok = is_obj_ref(s)
            && sid.is_some_and(|id| id_ok(id) && !id_seen.contains(&id.to_string()))
            && op.is_some_and(|o| SOLID_OPS.contains(&o));
        if !ok {
            let raw = js_string(s.get("id"));
            errors.push(ef("fam.err.solid", &[("id", js_str(&js::slice16(&raw, 24)))]));
            continue;
        }
        let id = sid.unwrap_or_default().to_string();
        let op = op.unwrap_or_default().to_string();
        id_seen.push(id.clone());
        let style = some_str(s.get("style")).filter(|x| style_of(x).is_some()).unwrap_or("solid").to_string();
        let mut q = Solid { id: id.clone(), op: op.clone(), style, ..Solid::default() };
        let nm = clean_text(s.get("name"), 60);
        if !nm.is_empty() {
            q.name = Some(nm);
        }
        if let Some(mt) = s.get("material")
            && !matches!(mt, J::Null)
            && !matches!(mt, J::String(x) if x.is_empty())
        {
            if some_str(Some(mt)).is_some_and(material_ok) {
                q.material = some_str(Some(mt)).map(str::to_string);
            } else {
                errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str("material"))]));
            }
        }
        if let Some(J::String(d)) = s.get("detail")
            && sym::DETAIL_LEVELS.contains(&d.as_str())
            && d != "coarse"
        {
            q.detail = Some(d.clone());
        }
        if let Some(v) = s.get("visible")
            && !matches!(v, J::Null)
            && !matches!(v, J::String(x) if x.is_empty())
        {
            match expr_field(Some(v)) {
                None => errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str("visible"))])),
                Some(x) => q.visible = Some(x),
            }
        }
        let mut need = |errors: &mut Vec<FamErr>, k: &str| -> String {
            match expr_field(s.get(k)) {
                None => {
                    errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str(k))]));
                    String::new()
                }
                Some(x) => x,
            }
        };
        if let Some(a) = s.get("array")
            && !matches!(a, J::Null)
        {
            let a_obj: Option<&J> = if is_obj_ref(a) { Some(a) } else { None };
            let cnt = a_obj.and_then(|a| expr_field(a.get("count")));
            match cnt {
                None => errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str("array-count"))])),
                Some(cnt) => {
                    let mut q2 = SolidArray { count: cnt, dx: "0".into(), dy: "0".into(), dz: "0".into() };
                    for k in ["dx", "dy", "dz"] {
                        let raw = a_obj.and_then(|a| a.get(k));
                        let defaulted = matches!(raw, None | Some(J::Null)) || matches!(raw, Some(J::String(x)) if x.is_empty());
                        let v = if defaulted { Some("0".to_string()) } else { expr_field(raw) };
                        match v {
                            None => errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str(&format!("array {k}")))])),
                            Some(x) => match k {
                                "dx" => q2.dx = x,
                                "dy" => q2.dy = x,
                                _ => q2.dz = x,
                            },
                        }
                    }
                    q.array = Some(q2);
                }
            }
        }
        if op == "box" {
            let mut b: [String; 6] = Default::default();
            for (i, k) in ["x0", "y0", "z0", "x1", "y1", "z1"].iter().enumerate() {
                b[i] = need(&mut errors, k);
            }
            q.box_ = Some(b);
        } else if op == "extrude" || op == "revolve" {
            q.plane = Some(some_str(s.get("plane")).filter(|x| PLANES.contains(x)).unwrap_or("xy").to_string());
            q.at = Some(if s.get("at").is_none() { "0".to_string() } else { need(&mut errors, "at") });
            let raw_profile = pts(s, "profile", 2, 2, &mut errors, &id);
            let profile: Vec<ProfilePt> = raw_profile
                .iter()
                .map(|p| ProfilePt { u: p[0].clone(), v: p[1].clone(), bulge: p.get(2).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) })
                .collect();
            if profile.len() < 3 && !(profile.len() == 2 && profile.iter().any(|p| p.bulge != 0.0)) {
                errors.push(ef("fam.err.points", &[("id", js_str(&id))]));
            }
            q.profile = Some(profile);
            if op == "extrude" {
                q.depth = Some(need(&mut errors, "depth"));
            } else {
                let ax: Option<Vec<Option<String>>> = match s.get("axis") {
                    Some(J::Array(a)) if a.len() == 4 => Some(a.iter().map(|x| expr_field(Some(x))).collect()),
                    _ => None,
                };
                match ax {
                    Some(a) if !a.iter().any(Option::is_none) => {
                        let arr: [String; 4] = [
                            a[0].clone().unwrap_or_default(),
                            a[1].clone().unwrap_or_default(),
                            a[2].clone().unwrap_or_default(),
                            a[3].clone().unwrap_or_default(),
                        ];
                        q.axis = Some(arr);
                    }
                    _ => errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str("axis"))])),
                }
                q.angle = Some(need(&mut errors, "angle"));
            }
        } else {
            let raw_path = pts(s, "path", 3, 2, &mut errors, &id);
            q.path = Some(raw_path.iter().map(|p| [p[0].clone(), p[1].clone(), p[2].clone()]).collect());
            q.radius = Some(need(&mut errors, "radius"));
        }
        f.solids.push(q);
    }
    // booleans
    let bools_in: Vec<J> = match get("booleans") {
        Some(J::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    if bools_in.len() > LIMIT_BOOLEANS {
        errors.push(ef("fam.err.toomany", &[("what", js_str("booleans")), ("n", js_u(LIMIT_BOOLEANS))]));
    }
    let mut used: Vec<String> = Vec::new();
    for b in bools_in.iter().take(LIMIT_BOOLEANS) {
        let bid = some_str(b.get("id"));
        let bop = some_str(b.get("op"));
        let ok = is_obj_ref(b)
            && bid.is_some_and(|id| id_ok(id) && !id_seen.contains(&id.to_string()))
            && bop.is_some_and(|o| o == "difference" || o == "union");
        if !ok {
            let raw = js_string(b.get("id"));
            errors.push(ef("fam.err.boolean", &[("id", js_str(&js::slice16(&raw, 24)))]));
            continue;
        }
        let id = bid.unwrap_or_default().to_string();
        let a = some_str(b.get("a"));
        let bb = some_str(b.get("b"));
        let refs_ok = match (a, bb) {
            (Some(a), Some(bb)) => {
                a != bb
                    && id_seen.contains(&a.to_string())
                    && id_seen.contains(&bb.to_string())
                    && !used.contains(&a.to_string())
                    && !used.contains(&bb.to_string())
            }
            _ => false,
        };
        if !refs_ok {
            errors.push(ef("fam.err.boolean", &[("id", js_str(&id))]));
            continue;
        }
        id_seen.push(id.clone());
        used.push(a.unwrap_or_default().to_string());
        used.push(bb.unwrap_or_default().to_string());
        f.booleans.push(BoolOp {
            id,
            op: bop.unwrap_or_default().to_string(),
            a: a.unwrap_or_default().to_string(),
            b: bb.unwrap_or_default().to_string(),
        });
    }
    // 0.7 BIM-FAM-MORE (6): families inside this one
    let parts_in: Vec<J> = match get("parts") {
        Some(J::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    if parts_in.len() > LIMIT_PARTS {
        errors.push(ef("fam.err.toomany", &[("what", js_str("parts")), ("n", js_u(LIMIT_PARTS))]));
    }
    for p in parts_in.iter().take(LIMIT_PARTS) {
        let pid = some_str(p.get("id"));
        let fam_key = some_str(p.get("family"));
        let ok = is_obj_ref(p) && pid.is_some_and(|id| id_ok(id) && !id_seen.contains(&id.to_string())) && fam_key.is_some_and(key_ok);
        if !ok {
            let raw = js_string(p.get("id"));
            errors.push(ef("fam.err.part", &[("id", js_str(&js::slice16(&raw, 24)))]));
            continue;
        }
        let id = pid.unwrap_or_default().to_string();
        let fam_key = fam_key.unwrap_or_default().to_string();
        if fam_key == f.key {
            errors.push(ef("fam.err.nestcycle", &[("name", js_str(&id))]));
            continue;
        }
        id_seen.push(id.clone());
        let mut q =
            Part { id: id.clone(), family: fam_key, at: ["0".into(), "0".into(), "0".into()], rot: None, visible: None, values: None };
        match p.get("at") {
            Some(J::Array(a)) if a.len() >= 3 => {
                let vals: Vec<Option<String>> = a.iter().take(3).map(|x| expr_field(Some(x))).collect();
                if vals.iter().any(Option::is_none) {
                    errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str("at"))]));
                } else {
                    q.at = [vals[0].clone().unwrap_or_default(), vals[1].clone().unwrap_or_default(), vals[2].clone().unwrap_or_default()];
                }
            }
            Some(_) => errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str("at"))])),
            None => {}
        }
        if let Some(r) = p.get("rot")
            && !matches!(r, J::Null)
            && !matches!(r, J::String(x) if x.is_empty())
        {
            match expr_field(Some(r)) {
                None => errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str("rot"))])),
                Some(x) => q.rot = Some(x),
            }
        }
        if let Some(v) = p.get("visible")
            && !matches!(v, J::Null)
            && !matches!(v, J::String(x) if x.is_empty())
        {
            match expr_field(Some(v)) {
                None => errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str("visible"))])),
                Some(x) => q.visible = Some(x),
            }
        }
        if let Some(J::Object(vs)) = p.get("values") {
            let mut out: Vec<(String, String)> = Vec::new();
            for (k, v) in vs.iter().take(LIMIT_PART_VALUES) {
                if !expr::name_ok(k) || expr::reserved(k) {
                    errors.push(ef("fam.err.param", &[("name", js_str(&js::slice16(k, 40)))]));
                    continue;
                }
                match v {
                    J::Number(n) => {
                        let x = n.as_f64().unwrap_or(f64::NAN);
                        if x.is_finite() && x.abs() <= LIMIT_VALUE {
                            out.push((k.clone(), js::num_str(x)));
                        } else {
                            errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str(k))]));
                        }
                    }
                    J::String(s) => {
                        let t = js::trim(s);
                        if !t.is_empty() && js::len16(s) <= LIMIT_EXPR {
                            out.push((k.clone(), t.to_string()));
                        } else {
                            errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str(k))]));
                        }
                    }
                    _ => errors.push(ef("fam.err.field", &[("id", js_str(&id)), ("field", js_str(k))])),
                }
            }
            q.values = Some(out);
        }
        f.parts.push(q);
    }
    if script.is_none() && f.solids.is_empty() && f.parts.is_empty() && !cats::is_paper_category(f.category.as_deref()) {
        errors.push(e("fam.err.nosolids"));
    }
    // connectors
    let conns_in: Vec<J> = match get("connectors") {
        Some(J::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    if !conns_in.is_empty() && f.host == "wall" {
        errors.push(e("fam.err.connhosted"));
    } else if !conns_in.is_empty() {
        if conns_in.len() > LIMIT_CONNECTORS {
            errors.push(ef("fam.err.toomany", &[("what", js_str("connectors")), ("n", js_u(LIMIT_CONNECTORS))]));
        }
        let mut c_seen: Vec<String> = Vec::new();
        for c in conns_in.iter().take(LIMIT_CONNECTORS) {
            let cid = some_str(c.get("id"));
            let dom = some_str(c.get("domain"));
            let ok = is_obj_ref(c)
                && cid.is_some_and(|id| id_ok(id) && !c_seen.contains(&id.to_string()))
                && dom.is_some_and(|d| CONNECTOR_DOMAINS.contains(&d));
            if !ok {
                let raw = js_string(c.get("id"));
                errors.push(ef("fam.err.connector", &[("id", js_str(&js::slice16(&raw, 24)))]));
                continue;
            }
            let id = cid.unwrap_or_default().to_string();
            let domain = dom.unwrap_or_default().to_string();
            c_seen.push(id.clone());
            let mut q = Connector {
                id: id.clone(),
                domain,
                name: None,
                system: String::new(),
                x: String::new(),
                y: String::new(),
                z: String::new(),
                size: String::new(),
                dir: String::new(),
                flow: "in".into(),
                mat: None,
            };
            let nm = clean_text(c.get("name"), 60);
            if !nm.is_empty() {
                q.name = Some(nm);
            }
            match some_str(c.get("system")) {
                Some(sy) if system_ok(sy) => q.system = sy.to_string(),
                _ => errors.push(ef("fam.err.connfield", &[("id", js_str(&id)), ("field", js_str("system"))])),
            }
            for k in ["x", "y", "z", "size"] {
                match expr_field(c.get(k)) {
                    None => errors.push(ef("fam.err.connfield", &[("id", js_str(&id)), ("field", js_str(k))])),
                    Some(x) => match k {
                        "x" => q.x = x,
                        "y" => q.y = x,
                        "z" => q.z = x,
                        _ => q.size = x,
                    },
                }
            }
            match some_str(c.get("dir")) {
                Some(d) if connector_dir(d).is_some() => q.dir = d.to_string(),
                _ => errors.push(ef("fam.err.connfield", &[("id", js_str(&id)), ("field", js_str("dir"))])),
            }
            if some_str(c.get("flow")) == Some("out") {
                q.flow = "out".into();
            }
            if q.domain == "pipe"
                && let Some(J::String(mt)) = c.get("mat")
                && conn_mat_ok(mt)
            {
                q.mat = Some(mt.clone());
            }
            f.connectors.push(q);
        }
    }
    // 0.7 BIM-FAM-MORE (3): hotspots
    let hots_in: Vec<J> = match get("hotspots") {
        Some(J::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    if hots_in.len() > LIMIT_HOTSPOTS {
        errors.push(ef("fam.err.toomany", &[("what", js_str("hotspots")), ("n", js_u(LIMIT_HOTSPOTS))]));
    }
    for h in hots_in.iter().take(LIMIT_HOTSPOTS) {
        let hid = some_str(h.get("id"));
        let kind = some_str(h.get("kind"));
        let axis = some_str(h.get("axis"));
        let drives = some_str(h.get("drives"));
        let ok = is_obj_ref(h)
            && hid.is_some_and(|id| id_ok(id) && !id_seen.contains(&id.to_string()))
            && kind.is_some_and(|k| k == "point" || k == "edge")
            && axis.is_some_and(|a| PLANE_AXIS_KEYS.contains(&a))
            && drives.is_some();
        if !ok {
            let raw = js_string(h.get("id"));
            errors.push(ef("fam.err.hotspot", &[("id", js_str(&js::slice16(&raw, 24)))]));
            continue;
        }
        let id = hid.unwrap_or_default().to_string();
        let kind = kind.unwrap_or_default().to_string();
        id_seen.push(id.clone());
        let mut q = Hotspot {
            id: id.clone(),
            kind: kind.clone(),
            axis: axis.unwrap_or_default().to_string(),
            drives: drives.unwrap_or_default().to_string(),
            name: None,
            at: Default::default(),
            to: None,
        };
        let nm = clean_text(h.get("name"), 60);
        if !nm.is_empty() {
            q.name = Some(nm);
        }
        let three = |k: &str, errors: &mut Vec<FamErr>| -> Option<[String; 3]> {
            let a: Option<Vec<Option<String>>> = match h.get(k) {
                Some(J::Array(a)) if a.len() >= 3 => Some(a.iter().take(3).map(|x| expr_field(Some(x))).collect()),
                _ => None,
            };
            match a {
                Some(v) if !v.iter().any(Option::is_none) => {
                    Some([v[0].clone().unwrap_or_default(), v[1].clone().unwrap_or_default(), v[2].clone().unwrap_or_default()])
                }
                _ => {
                    errors.push(ef("fam.err.hotspot", &[("id", js_str(&id))]));
                    None
                }
            }
        };
        let at = three("at", &mut errors);
        let to = if kind == "edge" { three("to", &mut errors) } else { None };
        if let Some(a) = &at
            && (kind == "point" || to.is_some())
        {
            q.at = a.clone();
            q.to = to;
            f.hotspots.push(q);
        }
    }
    let hotspots_snapshot = f.hotspots.clone();
    for h in &hotspots_snapshot {
        let p = f.params.iter().find(|x| x.key == h.drives);
        let ok = p.is_some_and(|p| p.formula.is_none() && !is_word_kind(&p.kind) && p.kind != "yesno" && !p.instance);
        if !ok {
            errors.push(ef("fam.err.hotspot", &[("id", js_str(&h.id))]));
        }
    }
    // 0.7 BIM-FAM-MORE (2): the family's own 2D symbol
    {
        let hosted = f.host == "wall";
        let mut err_sink: Vec<FamErr> = Vec::new();
        {
            let mut bad_cb = |k: &str, f2: J| err_sink.push(FamErr { key: k.to_string(), fill: f2 });
            let symbol = sym::read_symbol(m.get("symbol"), hosted, &mut bad_cb);
            if let Some(s) = symbol {
                f.symbol = Some(s);
            }
        }
        errors.extend(err_sink);
    }
    // MW.968: what the script built at each size, kept so the family still draws without the add-on
    if let Some(sd) = script.clone()
        && let Some(J::Object(builds_in)) = m.get("script").and_then(|s| s.get("builds"))
    {
        let entries: Vec<(&String, &J)> = builds_in.iter().collect();
        let start = entries.len().saturating_sub(fscript::MAX_BUILDS);
        let mut builds: Vec<(String, ScriptBuild)> = Vec::new();
        for (stamp, b) in entries.iter().skip(start) {
            if !stamp_ok(stamp) || !is_obj_ref(b) {
                continue;
            }
            let mut sub = Map::new();
            sub.insert("format".into(), J::String(FAMILY_FORMAT.into()));
            sub.insert("version".into(), js_int(1));
            sub.insert("key".into(), J::String(f.key.clone()));
            sub.insert("name".into(), J::String(if f.name.is_empty() { "Script".into() } else { f.name.clone() }));
            sub.insert("kind".into(), J::String(f.kind.clone()));
            sub.insert("host".into(), J::String("none".into()));
            if let Some(c) = &f.category {
                sub.insert("category".into(), J::String(c.clone()));
            }
            sub.insert("params".into(), J::Array(Vec::new()));
            for k in ["solids", "booleans", "parts"] {
                if let Some(v) = b.get(k) {
                    sub.insert(k.into(), v.clone());
                }
            }
            let r = read_family(&J::Object(sub));
            if r.ok
                && let Some(rf) = &r.family
            {
                builds.push((
                    (*stamp).clone(),
                    ScriptBuild {
                        solids: rf.solids.clone(),
                        booleans: rf.booleans.clone(),
                        parts: if rf.parts.is_empty() { None } else { Some(rf.parts.clone()) },
                    },
                ));
            }
        }
        if !builds.is_empty() {
            let mut sd2 = sd;
            sd2.builds = builds;
            f.script = Some(sd2);
        } else if let Some(s) = f.script.as_mut() {
            let _ = s;
        }
    }
    // sizes kept in a family file
    if let Some(J::Array(zs)) = get("sizes") {
        let mut sizes: Vec<FamSize> = Vec::new();
        for z in zs.iter().take(LIMIT_SIZES) {
            let Some(J::Object(zo)) = Some(z) else { continue };
            let Some(J::Object(zv)) = zo.get("values") else { continue };
            let mut values: Vec<(String, f64)> = Vec::new();
            for p in &f.params {
                if p.formula.is_some() {
                    continue;
                }
                let n = js_number(zv.get(&p.key));
                if n.is_finite() && n.abs() <= LIMIT_VALUE {
                    values.push((p.key.clone(), n));
                }
            }
            let zname = clean_text(zo.get("name"), LIMIT_NAME);
            let name = if zname.is_empty() { default_size_name(&f, &size_values_map(&f, &values)) } else { zname };
            sizes.push(FamSize { name, values });
        }
        f.sizes = Some(sizes);
    }
    if let Some(notes) = get("notes") {
        let raw = if matches!(notes, J::Null) { String::new() } else { cc_cad::js::to_js_string(notes) };
        let cleaned: String = raw.chars().filter(|c| !matches!(*c as u32, 0x00..=0x08 | 0x0b | 0x0c | 0x0e..=0x1f | 0x7f)).collect();
        let n = js::trim(&js::slice16(&cleaned, LIMIT_NOTES)).to_string();
        if !n.is_empty() {
            f.notes = Some(n);
        }
    }
    if let Some(J::Object(lic)) = get("license") {
        let id = clean_text(lic.get("id"), 40);
        let holder = clean_text(lic.get("holder"), 120);
        if !id.is_empty() || !holder.is_empty() {
            f.license = Some(License {
                id: if id.is_empty() { None } else { Some(id) },
                holder: if holder.is_empty() { None } else { Some(holder) },
            });
        }
    }
    // every expression names only known parameters
    if errors.is_empty() {
        let mut names: Vec<String> = f.params.iter().filter(|p| !is_word_kind(&p.kind)).map(|p| p.key.clone()).collect();
        if f.host == "wall" {
            for c in CONTEXT_NAMES {
                names.push(c.to_string());
            }
        }
        let mut check = |src: &str, where_: &str, more: &[String], errors: &mut Vec<FamErr>| {
            let allowed: Vec<String> = if more.is_empty() { names.clone() } else { names.iter().chain(more.iter()).cloned().collect() };
            if let Err(er) = expr::parse(src, Some(&allowed)) {
                errors.push(ef("fam.err.unknown", &[("where", js_str(where_)), ("why", js_str(&er.message))]));
            }
        };
        for p in &f.planes {
            check(&p.offset, &p.name, &[], &mut errors);
        }
        for p in &f.params {
            if let Some(fx) = &p.formula {
                check(fx, &p.key, &[], &mut errors);
            }
        }
        let planes_snapshot = f.planes.clone();
        for s in &f.solids {
            for (k, v) in fields_of(s) {
                let here = plane_names(&f, field_axis(s, &k));
                let where_ = format!("{} {}", s.name.clone().unwrap_or_else(|| s.id.clone()), k);
                let used: Vec<String> =
                    if !planes_snapshot.is_empty() { expr::parse(&v, None).map(|p| p.uses).unwrap_or_default() } else { Vec::new() };
                let wrong: Option<String> = used.into_iter().find(|u| !here.contains(u) && planes_snapshot.iter().any(|p| &p.name == u));
                if let Some(wrong) = wrong {
                    let axis = planes_snapshot.iter().find(|p| p.name == wrong).map(|p| p.axis.clone()).unwrap_or_default();
                    errors.push(ef("fam.err.planeaxis", &[("where", js_str(&where_)), ("name", js_str(&wrong)), ("axis", js_str(&axis))]));
                } else {
                    check(&v, &where_, &here, &mut errors);
                }
            }
        }
        for (label, src) in sym::symbol_exprs(f.symbol.as_ref()) {
            check(&src, &label, &[], &mut errors);
        }
        for p in &f.parts {
            for (k, v) in part_exprs(p) {
                check(&v, &format!("part {} {k}", p.id), &[], &mut errors);
            }
        }
        for h in &f.hotspots {
            for (k, v) in hotspot_exprs(h) {
                check(&v, &format!("hotspot {} {k}", h.id), &[], &mut errors);
            }
        }
        for c in &f.connectors {
            let where_ = c.name.clone().unwrap_or_else(|| c.id.clone());
            for k in CONNECTOR_FIELDS {
                let v = match k {
                    "x" => &c.x,
                    "y" => &c.y,
                    "z" => &c.z,
                    _ => &c.size,
                };
                check(v, &format!("{where_} {k}"), &[], &mut errors);
            }
        }
    }
    let ok = errors.is_empty();
    ReadResult { ok, family: if ok { Some(f) } else { None }, errors }
}

fn round_d(v: f64, d: i32) -> f64 {
    let p = 10f64.powi(d);
    let r = js::round(v * p) / p;
    if r == 0.0 { 0.0 } else { r }
}

// ======================================================================================================== sizes and instances
/// `inputParams(fam)`: every parameter that is not driven.
pub fn input_params(fam: &Family) -> Vec<&Param> {
    fam.params.iter().filter(|p| p.formula.is_none()).collect()
}
/// `instanceParams(fam)`: parameters set per placed element (not part of a size).
pub fn instance_params(fam: &Family) -> Vec<&Param> {
    fam.params.iter().filter(|p| p.formula.is_none() && p.instance).collect()
}
/// `sizeParams(fam)`: the parameters a size is made of.
pub fn size_params(fam: &Family) -> Vec<&Param> {
    fam.params.iter().filter(|p| p.formula.is_none() && !p.instance).collect()
}
/// `instanceValues(fam, values)`: from `values`, else each default.
pub fn instance_values(fam: &Family, values: Option<&Map<String, J>>) -> Vec<(String, ParamValue)> {
    let mut out = Vec::new();
    for p in instance_params(fam) {
        let given = values.and_then(|m| m.get(&p.key));
        if is_word_kind(&p.kind) {
            let v = match given {
                None | Some(J::Null) => p.value.clone(),
                Some(x) => clean_value(&p.kind, Some(x)),
            };
            out.push((p.key.clone(), v));
            continue;
        }
        let v = js_number(given);
        out.push((p.key.clone(), if v.is_finite() { clean_value(&p.kind, Some(&js::jn(v))) } else { p.value.clone() }));
    }
    out
}
/// `sizeValues(fam, values)`: every input parameter that is not an instance one.
pub fn size_values(fam: &Family, values: Option<&Map<String, J>>) -> Vec<(String, ParamValue)> {
    let mut out = Vec::new();
    for p in size_params(fam) {
        let given = values.and_then(|m| m.get(&p.key));
        if is_word_kind(&p.kind) {
            let mut v = match given {
                None | Some(J::Null) => p.value.clone(),
                Some(x) => clean_value(&p.kind, Some(x)),
            };
            if let Some(ch) = &p.choices {
                let clamped = fscript::clamp_input(&p.kind, Some(ch), &script_val(&p.value), p.min, p.max, &script_val(&v));
                v = param_val(&clamped);
            }
            out.push((p.key.clone(), v));
            continue;
        }
        let x = js_number(given);
        let mut v = if x.is_finite() { clean_value(&p.kind, Some(&js::jn(x))) } else { p.value.clone() };
        if p.min.is_some() {
            let clamped = fscript::clamp_input(&p.kind, None, &script_val(&p.value), p.min, p.max, &script_val(&v));
            v = param_val(&clamped);
        }
        out.push((p.key.clone(), v));
    }
    out
}
/// `fullValues(fam, values)`: size values and instance values together.
pub fn full_values(fam: &Family, values: Option<&Map<String, J>>) -> Vec<(String, ParamValue)> {
    let mut out = size_values(fam, values);
    out.extend(instance_values(fam, values));
    out
}
/// `hasInstance(fam, values)`: does `values` set any instance parameter to other than its default?
pub fn has_instance(fam: &Family, values: Option<&Map<String, J>>) -> bool {
    let iv = instance_values(fam, values);
    instance_params(fam).iter().any(|p| iv.iter().any(|(k, v)| k == &p.key && *v != p.value))
}
/// `sizeKey(fam, values)`: what makes two sizes the same (their input values to 0.001).
pub fn size_key(fam: &Family, values: Option<&Map<String, J>>) -> String {
    let v = size_values(fam, values);
    let mut entries: Vec<(String, ParamValue)> = v;
    entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    entries
        .iter()
        .map(|(k, val)| {
            let shown = match val {
                ParamValue::Word(s) => json_quote(s),
                ParamValue::Num(n) => js::num_str(round_d(*n, 3)),
            };
            format!("{k}={shown}")
        })
        .collect::<Vec<_>>()
        .join(";")
}
fn json_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
/// The values of a size as a JSON object (`sizeValues`), for `defaultSizeName`.
pub fn size_values_map(fam: &Family, values: &[(String, f64)]) -> Map<String, J> {
    let mut vmap = Map::new();
    for (k, v) in values {
        vmap.insert(k.clone(), js::jn(*v));
    }
    let mut out = Map::new();
    for (k, v) in size_values(fam, Some(&vmap)) {
        out.insert(k, v.to_json());
    }
    out
}
/// `defaultSizeName(fam, values, fmt)`: "915 × 2032" (mm, whole) for a family with Width and Height; else the first
/// two lengths; else the family's name.
pub fn default_size_name(fam: &Family, values: &Map<String, J>) -> String {
    default_size_name_fmt(fam, values, &|v: &J| match v {
        J::Number(n) => js::num_str(js::round(n.as_f64().unwrap_or(f64::NAN))),
        J::String(s) => js::num_str(js::round(js::str_num(s))),
        _ => "NaN".into(),
    })
}
/// `defaultSizeName(fam, values, fmt)` with a caller's formatter.
pub fn default_size_name_fmt(fam: &Family, values: &Map<String, J>, fmt: &dyn Fn(&J) -> String) -> String {
    let sv = size_values(fam, Some(values));
    let size_ps = size_params(fam);
    let lens: Vec<String> = size_ps.iter().filter(|p| p.kind == "length").map(|p| p.key.clone()).collect();
    let keys: Vec<String> = if fam.script.is_some() {
        size_ps.iter().map(|p| p.key.clone()).take(6).collect()
    } else if sv.iter().any(|(k, _)| k == "Width") && sv.iter().any(|(k, _)| k == "Height") {
        vec!["Width".into(), "Height".into()]
    } else {
        lens.into_iter().take(3).collect()
    };
    if keys.is_empty() {
        return fam.name.clone();
    }
    keys.iter()
        .map(|k| {
            let v = sv.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.to_json()).unwrap_or(J::Null);
            fmt(&v)
        })
        .collect::<Vec<_>>()
        .join(" × ")
}

// ======================================================================================================== evaluating
/// The detail level a family evaluates at: a number (0 coarse, 1 medium, 2 fine) or a name ('auto' reads as fine).
#[derive(Clone, Debug, PartialEq)]
pub enum Detail {
    Named(String),
    Int(i64),
}
/// What evaluating a family needs (the JS `ctx`).
pub struct EvalCtx<'a> {
    pub detail: Option<Detail>,
    pub wall_thickness: Option<f64>,
    pub face: Option<f64>,
    pub stack: Vec<String>,
    pub resolve: Option<&'a dyn Fn(&str) -> Option<Family>>,
}
impl Default for EvalCtx<'_> {
    fn default() -> Self {
        EvalCtx { detail: None, wall_thickness: None, face: None, stack: Vec::new(), resolve: None }
    }
}

fn detail_rank_of(detail: &Option<Detail>) -> i64 {
    match detail {
        None => 2,
        Some(Detail::Int(i)) => (*i).clamp(0, 2),
        Some(Detail::Named(s)) => {
            if s == "auto" {
                2
            } else {
                sym::detail_rank(s) as i64
            }
        }
    }
}

/// An evaluated solid.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ESolid {
    pub id: String,
    pub op: String,
    pub style: String,
    pub visible: bool,
    pub name: String,
    pub material: Option<String>,
    pub box_: Option<[f64; 6]>,
    pub plane: Option<String>,
    pub at: Option<f64>,
    pub profile: Option<Vec<[f64; 3]>>,
    pub depth: Option<f64>,
    pub axis: Option<[f64; 4]>,
    pub angle: Option<f64>,
    pub path: Option<Vec<[f64; 3]>>,
    pub radius: Option<f64>,
}
impl ESolid {
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), J::String(self.id.clone()));
        m.insert("op".into(), J::String(self.op.clone()));
        m.insert("style".into(), J::String(self.style.clone()));
        m.insert("visible".into(), J::Bool(self.visible));
        m.insert("name".into(), J::String(self.name.clone()));
        if let Some(mt) = &self.material {
            m.insert("material".into(), J::String(mt.clone()));
        }
        if self.op == "box" {
            if let Some(b) = &self.box_ {
                m.insert("box".into(), J::Array(b.iter().map(|x| js::jn(*x)).collect()));
            }
        } else if self.op == "extrude" || self.op == "revolve" {
            if let Some(p) = &self.plane {
                m.insert("plane".into(), J::String(p.clone()));
            }
            if let Some(a) = &self.at {
                m.insert("at".into(), js::jn(*a));
            }
            if let Some(pr) = &self.profile {
                m.insert("profile".into(), J::Array(pr.iter().map(|p| J::Array(vec![js::jn(p[0]), js::jn(p[1]), js::jn(p[2])])).collect()));
            }
            if self.op == "extrude" {
                if let Some(d) = &self.depth {
                    m.insert("depth".into(), js::jn(*d));
                }
            } else {
                if let Some(ax) = &self.axis {
                    m.insert("axis".into(), J::Array(ax.iter().map(|x| js::jn(*x)).collect()));
                }
                if let Some(a) = &self.angle {
                    m.insert("angle".into(), js::jn(*a));
                }
            }
        } else {
            if let Some(p) = &self.path {
                m.insert("path".into(), J::Array(p.iter().map(|x| J::Array(x.iter().map(|s| js::jn(*s)).collect())).collect()));
            }
            if let Some(r) = &self.radius {
                m.insert("radius".into(), js::jn(*r));
            }
        }
        J::Object(m)
    }
}

/// The Boolean tree of an evaluated family.
#[derive(Clone, Debug, PartialEq)]
pub enum Root {
    Solid { id: String, style: String, material: String },
    Bool { id: String, op: String, a: Box<Root>, b: Box<Root>, style: String, material: String },
}
impl Root {
    fn id(&self) -> &str {
        match self {
            Root::Solid { id, .. } | Root::Bool { id, .. } => id,
        }
    }
    fn style(&self) -> &str {
        match self {
            Root::Solid { style, .. } | Root::Bool { style, .. } => style,
        }
    }
    fn material(&self) -> &str {
        match self {
            Root::Solid { material, .. } | Root::Bool { material, .. } => material,
        }
    }
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        match self {
            Root::Solid { id, style, material } => {
                m.insert("kind".into(), J::String("solid".into()));
                m.insert("id".into(), J::String(id.clone()));
                m.insert("style".into(), J::String(style.clone()));
                m.insert("material".into(), J::String(material.clone()));
            }
            Root::Bool { id, op, a, b, style, material } => {
                m.insert("kind".into(), J::String("bool".into()));
                m.insert("id".into(), J::String(id.clone()));
                m.insert("op".into(), J::String(op.clone()));
                m.insert("a".into(), a.to_json());
                m.insert("b".into(), b.to_json());
                m.insert("style".into(), J::String(style.clone()));
                m.insert("material".into(), J::String(material.clone()));
            }
        }
        J::Object(m)
    }
}

/// An evaluated reference plane.
#[derive(Clone, Debug, PartialEq)]
pub struct EPlane {
    pub name: String,
    pub axis: String,
    pub at: f64,
}
/// An evaluated connector.
#[derive(Clone, Debug, PartialEq)]
pub struct EConnector {
    pub id: String,
    pub name: String,
    pub domain: String,
    pub system: String,
    pub p: [f64; 3],
    pub dir: [f64; 3],
    pub size: f64,
    pub flow: String,
    pub mat: Option<String>,
}
/// An evaluated hotspot.
#[derive(Clone, Debug, PartialEq)]
pub struct EHotspot {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub axis: String,
    pub drives: String,
    pub p: [f64; 3],
    pub q: Option<[f64; 3]>,
}

/// What `evaluateFamily` returns when it succeeds.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Eval {
    pub values: HashMap<String, f64>,
    pub texts: HashMap<String, String>,
    pub solids: Vec<(String, ESolid)>,
    pub roots: Vec<Root>,
    pub symbol: Option<Vec<sym::SymEval>>,
    pub instances: Vec<(String, Vec<String>)>,
    pub hotspots: Vec<EHotspot>,
    pub connectors: Vec<EConnector>,
    pub planes: Vec<EPlane>,
}
impl Eval {
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("ok".into(), J::Bool(true));
        let mut vm = Map::new();
        let mut vkeys: Vec<&String> = self.values.keys().collect();
        vkeys.sort();
        for k in vkeys {
            vm.insert(k.clone(), js::jn(self.values[k]));
        }
        m.insert("values".into(), J::Object(vm));
        let mut tm = Map::new();
        let mut tkeys: Vec<&String> = self.texts.keys().collect();
        tkeys.sort();
        for k in tkeys {
            tm.insert(k.clone(), J::String(self.texts[k].clone()));
        }
        m.insert("texts".into(), J::Object(tm));
        m.insert("solids".into(), J::Array(self.solids.iter().map(|(k, s)| J::Array(vec![J::String(k.clone()), s.to_json()])).collect()));
        m.insert("roots".into(), J::Array(self.roots.iter().map(Root::to_json).collect()));
        m.insert(
            "symbol".into(),
            match &self.symbol {
                Some(s) => J::Array(s.iter().map(sym::SymEval::to_json).collect()),
                None => J::Null,
            },
        );
        m.insert(
            "instances".into(),
            J::Array(
                self.instances
                    .iter()
                    .map(|(k, ids)| J::Array(vec![J::String(k.clone()), J::Array(ids.iter().map(|x| J::String(x.clone())).collect())]))
                    .collect(),
            ),
        );
        m.insert(
            "hotspots".into(),
            J::Array(
                self.hotspots
                    .iter()
                    .map(|h| {
                        let mut hm = Map::new();
                        hm.insert("id".into(), J::String(h.id.clone()));
                        hm.insert("name".into(), J::String(h.name.clone()));
                        hm.insert("kind".into(), J::String(h.kind.clone()));
                        hm.insert("axis".into(), J::String(h.axis.clone()));
                        hm.insert("drives".into(), J::String(h.drives.clone()));
                        hm.insert("p".into(), J::Array(h.p.iter().map(|x| js::jn(*x)).collect()));
                        if let Some(q) = &h.q {
                            hm.insert("q".into(), J::Array(q.iter().map(|x| js::jn(*x)).collect()));
                        }
                        J::Object(hm)
                    })
                    .collect(),
            ),
        );
        m.insert(
            "connectors".into(),
            J::Array(
                self.connectors
                    .iter()
                    .map(|c| {
                        let mut cm = Map::new();
                        cm.insert("id".into(), J::String(c.id.clone()));
                        cm.insert("name".into(), J::String(c.name.clone()));
                        cm.insert("domain".into(), J::String(c.domain.clone()));
                        cm.insert("system".into(), J::String(c.system.clone()));
                        cm.insert("p".into(), J::Array(c.p.iter().map(|x| js::jn(*x)).collect()));
                        cm.insert("dir".into(), J::Array(c.dir.iter().map(|x| js::jn(*x)).collect()));
                        cm.insert("size".into(), js::jn(c.size));
                        cm.insert("flow".into(), J::String(c.flow.clone()));
                        if let Some(mt) = &c.mat {
                            cm.insert("mat".into(), J::String(mt.clone()));
                        }
                        J::Object(cm)
                    })
                    .collect(),
            ),
        );
        m.insert(
            "planes".into(),
            J::Array(
                self.planes
                    .iter()
                    .map(|p| {
                        let mut pm = Map::new();
                        pm.insert("name".into(), J::String(p.name.clone()));
                        pm.insert("axis".into(), J::String(p.axis.clone()));
                        pm.insert("at".into(), js::jn(p.at));
                        J::Object(pm)
                    })
                    .collect(),
            ),
        );
        J::Object(m)
    }
}

/// The evaluation result JSON: `{ ok: true, … }` or `{ ok: false, error: { key, fill } }`.
pub fn eval_result_json(r: &Result<Eval, FamErr>) -> J {
    match r {
        Ok(ev) => ev.to_json(),
        Err(err) => {
            let mut m = Map::new();
            m.insert("ok".into(), J::Bool(false));
            m.insert("error".into(), err.to_json());
            J::Object(m)
        }
    }
}

/// `cachedBuild(fam, stamp)`: the recipe's build at this stamp, else the session's memory.
pub fn cached_build(fam: &Family, stamp: &str) -> Option<ScriptBuild> {
    if let Some(sc) = &fam.script
        && let Some((_, b)) = sc.builds.iter().find(|(k, _)| k == stamp)
    {
        return Some(b.clone());
    }
    let mem = MEMORY.lock().ok()?;
    mem.iter().find(|(k, _)| k == stamp).map(|(_, b)| b.clone())
}
static MEMORY: LazyLock<Mutex<Vec<(String, ScriptBuild)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// `rememberBuild(stamp, built)`: remember a script's build this session (at most 600, oldest dropped).
pub fn remember_build(stamp: &str, built: ScriptBuild) {
    if let Ok(mut mem) = MEMORY.lock() {
        mem.retain(|(k, _)| k != stamp);
        mem.push((stamp.to_string(), built));
        while mem.len() > 600 {
            mem.remove(0);
        }
    }
}
/// Forget the session's remembered builds (tests / a fresh session).
pub fn forget_builds() {
    if let Ok(mut mem) = MEMORY.lock() {
        mem.clear();
    }
}

/// `evaluateFamily(fam, values, ctx)`: the family's values, solids, Boolean tree, symbol, connectors and planes.
pub fn evaluate_family(fam_in: &Family, values: Option<&Map<String, J>>, ctx: &EvalCtx) -> Result<Eval, FamErr> {
    let fam_store: Option<Family> = if let Some(sc) = &fam_in.script {
        // MW.968: the solids the script built at these values, then evaluated like any family's
        let sv = size_values(fam_in, values);
        let stamps: Vec<(String, fscript::ScriptVal)> = sv.iter().map(|(k, v)| (k.clone(), script_val(v))).collect();
        let stamp = fscript::stamp_of(&sc.text, &stamps);
        let built = cached_build(fam_in, &stamp).ok_or_else(|| e("fam.err.script.notbuilt"))?;
        let mut f2 = fam_in.clone();
        f2.script = None;
        f2.solids = built.solids;
        f2.booleans = built.booleans;
        f2.parts = built.parts.unwrap_or_default();
        Some(f2)
    } else {
        None
    };
    let fam: &Family = fam_store.as_ref().unwrap_or(fam_in);
    let rank = detail_rank_of(&ctx.detail);
    let mut env: HashMap<String, f64> = HashMap::new();
    let mut texts: HashMap<String, String> = HashMap::new();
    if fam.host == "wall" {
        let wt = match ctx.wall_thickness {
            Some(x) if x.is_finite() && x > 0.0 => x,
            _ => NOMINAL_WALL,
        };
        env.insert("WallThickness".into(), wt);
        env.insert("Face".into(), if ctx.face == Some(-1.0) { -1.0 } else { 1.0 });
    }
    let fv = full_values(fam, values);
    for (k, v) in fv {
        match v {
            ParamValue::Word(s) => {
                texts.insert(k, s);
            }
            ParamValue::Num(n) => {
                env.insert(k, n);
            }
        }
    }
    // driven parameters in the order their inputs become known
    let mut pending: Vec<&Param> = fam.params.iter().filter(|p| p.formula.is_some()).collect();
    let mut names: Vec<String> = fam.params.iter().filter(|p| !is_word_kind(&p.kind)).map(|p| p.key.clone()).collect();
    names.extend(env.keys().cloned());
    while !pending.is_empty() {
        let mut next: Vec<&Param> = Vec::new();
        for p in &pending {
            let src = p.formula.as_deref().unwrap_or("");
            let ps = expr::parse(src, Some(&names))
                .map_err(|er| ef("fam.err.expr", &[("where", js_str(&p.key)), ("why", js_str(&er.message))]))?;
            if ps.uses.iter().any(|u| !env.contains_key(u)) {
                next.push(*p);
                continue;
            }
            let val =
                expr::evaluate(&ps.ast, &env).map_err(|er| ef("fam.err.expr", &[("where", js_str("")), ("why", js_str(&er.message))]))?;
            env.insert(p.key.clone(), val);
        }
        if next.len() == pending.len() {
            return Err(ef("fam.err.cycle", &[("name", js_str(&next[0].key))]));
        }
        pending = next;
    }
    let num = |src: &str, where_: &str, scope: &HashMap<String, f64>| -> Result<f64, FamErr> {
        let p = expr::parse(src, None).map_err(|er| ef("fam.err.expr", &[("where", js_str(where_)), ("why", js_str(&er.message))]))?;
        expr::evaluate(&p.ast, scope).map_err(|er| ef("fam.err.expr", &[("where", js_str(where_)), ("why", js_str(&er.message))]))
    };
    // reference planes: each one's offset from the parameters; a box face or a start may name one
    let mut planes: Vec<EPlane> = Vec::new();
    let mut plane_env = env.clone();
    for p in &fam.planes {
        let at = num(&p.offset, &p.name, &env)?;
        planes.push(EPlane { name: p.name.clone(), axis: p.axis.clone(), at });
        plane_env.insert(p.name.clone(), at);
    }
    let mut solids: Vec<(String, ESolid)> = Vec::new();
    let mut instances: Vec<(String, Vec<String>)> = Vec::new();
    for s in &fam.solids {
        let where_ = s.name.clone().unwrap_or_else(|| s.id.clone());
        let detail_ok = !s.detail.as_ref().is_some_and(|d| sym::detail_rank(d) as i64 > rank);
        let visible = if !detail_ok {
            false
        } else {
            match &s.visible {
                Some(v) => num(v, &format!("{where_} visible"), &env)? != 0.0,
                None => true,
            }
        };
        let mut es = ESolid {
            id: s.id.clone(),
            op: s.op.clone(),
            style: s.style.clone(),
            visible,
            name: s.name.clone().unwrap_or_default(),
            ..ESolid::default()
        };
        if let Some(mt) = &s.material {
            let mp = fam.params.iter().find(|x| x.key == *mt && (x.kind == "material" || x.kind == "text"));
            es.material = Some(match mp {
                Some(mp) => texts.get(&mp.key).cloned().unwrap_or_default(),
                None => mt.clone(),
            });
        }
        if s.op == "box" {
            let b = s.box_.clone().unwrap_or_default();
            let mut v = [0.0f64; 6];
            for (i, k) in ["x0", "y0", "z0", "x1", "y1", "z1"].iter().enumerate() {
                v[i] = num(&b[i], &format!("{where_} {k}"), &plane_env)?;
            }
            let bx = [
                js::min(v[0], v[3]),
                js::min(v[1], v[4]),
                js::min(v[2], v[5]),
                js::max(v[0], v[3]),
                js::max(v[1], v[4]),
                js::max(v[2], v[5]),
            ];
            es.box_ = Some(bx);
            if visible && (bx[3] - bx[0] < 0.01 || bx[4] - bx[1] < 0.01 || bx[5] - bx[2] < 0.01) {
                return Err(ef("fam.err.flat", &[("name", js_str(&where_))]));
            }
        } else if s.op == "extrude" || s.op == "revolve" {
            es.plane = s.plane.clone();
            es.at = Some(num(s.at.as_deref().unwrap_or("0"), &format!("{where_} at"), &plane_env)?);
            let pr = s.profile.clone().unwrap_or_default();
            let mut epr: Vec<[f64; 3]> = Vec::new();
            for (i, p) in pr.iter().enumerate() {
                let u = num(&p.u, &format!("{where_} {}", i + 1), &env)?;
                let v = num(&p.v, &format!("{where_} {}", i + 1), &env)?;
                epr.push([u, v, p.bulge]);
            }
            es.profile = Some(epr.clone());
            if visible && poly_area(&epr).abs() < 1.0 {
                return Err(ef("fam.err.flat", &[("name", js_str(&where_))]));
            }
            if s.op == "extrude" {
                let mut depth = num(s.depth.as_deref().unwrap_or("0"), &format!("{where_} depth"), &env)?;
                if depth < 0.0 {
                    if let Some(at) = es.at {
                        es.at = Some(at + depth);
                    }
                    depth = -depth;
                }
                es.depth = Some(depth);
                if visible && depth < 0.01 {
                    return Err(ef("fam.err.flat", &[("name", js_str(&where_))]));
                }
            } else {
                let ax = s.axis.clone().unwrap_or_default();
                let mut eax = [0.0f64; 4];
                for (i, a) in ax.iter().enumerate() {
                    eax[i] = num(a, &format!("{where_} axis {}", i + 1), &env)?;
                }
                es.axis = Some(eax);
                let angle = num(s.angle.as_deref().unwrap_or("0"), &format!("{where_} angle"), &env)?;
                es.angle = Some(angle);
                if visible && !(angle > 0.01 && angle <= 360.0) {
                    return Err(ef("fam.err.angle", &[("name", js_str(&where_))]));
                }
                if visible && !one_side(&epr, &eax) {
                    return Err(ef("fam.err.axis", &[("name", js_str(&where_))]));
                }
            }
        } else {
            let pa = s.path.clone().unwrap_or_default();
            let mut epath: Vec<[f64; 3]> = Vec::new();
            for (i, p) in pa.iter().enumerate() {
                let w = format!("{where_} {}", i + 1);
                epath.push([num(&p[0], &w, &env)?, num(&p[1], &w, &env)?, num(&p[2], &w, &env)?]);
            }
            es.path = Some(epath.clone());
            let radius = num(s.radius.as_deref().unwrap_or("0"), &format!("{where_} radius"), &env)?;
            es.radius = Some(radius);
            if visible && !(radius > 0.01) {
                return Err(ef("fam.err.flat", &[("name", js_str(&where_))]));
            }
            if visible
                && epath
                    .iter()
                    .enumerate()
                    .any(|(i, p)| i > 0 && js::hypot3(p[0] - epath[i - 1][0], p[1] - epath[i - 1][1], p[2] - epath[i - 1][2]) < 0.01)
            {
                return Err(ef("fam.err.flat", &[("name", js_str(&where_))]));
            }
        }
        let base_e = es.clone();
        solids.push((s.id.clone(), es));
        if let Some(arr) = &s.array {
            let n = js::round(num(&arr.count, &format!("{where_} array-count"), &env)?);
            if !(n >= 1.0 && n <= LIMIT_ARRAY as f64) {
                return Err(ef("fam.err.arraycount", &[("name", js_str(&where_)), ("max", js_u(LIMIT_ARRAY))]));
            }
            let d0 = num(&arr.dx, &format!("{where_} array dx"), &env)?;
            let d1 = num(&arr.dy, &format!("{where_} array dy"), &env)?;
            let d2 = num(&arr.dz, &format!("{where_} array dz"), &env)?;
            if solids.len() as i64 + n as i64 - 1 > LIMIT_INSTANCES as i64 {
                return Err(ef("fam.err.toomany", &[("what", js_str("solids")), ("n", js_u(LIMIT_INSTANCES))]));
            }
            let mut ids = vec![s.id.clone()];
            for i in 1..(n as i64) {
                let id = format!("{}~{}", s.id, i);
                solids.push((id.clone(), shifted(&base_e, &id, d0 * i as f64, d1 * i as f64, d2 * i as f64)));
                ids.push(id);
            }
            instances.push((s.id.clone(), ids));
        }
    }
    // families inside this one: each evaluated at the values this one gives it, turned in quarter turns, moved
    let mut nested_roots: Vec<Root> = Vec::new();
    let mut nested_solids: Vec<(String, ESolid)> = Vec::new();
    for p in &fam.parts {
        let where_ = format!("part {}", p.id);
        let go = match &p.visible {
            Some(v) => num(v, &format!("{where_} visible"), &env)? != 0.0,
            None => true,
        };
        if !go {
            continue;
        }
        let stack = ctx.stack.clone();
        if p.family == fam.key || stack.iter().any(|s| *s == p.family) {
            return Err(ef("fam.err.nestcycle", &[("name", js_str(&where_))]));
        }
        if stack.len() >= LIMIT_NEST_DEPTH {
            return Err(ef("fam.err.nestdeep", &[("name", js_str(&where_)), ("n", js_u(LIMIT_NEST_DEPTH))]));
        }
        let child = ctx
            .resolve
            .and_then(|r| r(&p.family))
            .ok_or_else(|| ef("fam.err.nestmissing", &[("name", js_str(&where_)), ("family", js_str(&p.family))]))?;
        let mut cv = Map::new();
        if let Some(vals) = &p.values {
            for (name, src) in vals {
                let cp = child.params.iter().find(|x| x.key == *name && x.formula.is_none());
                let Some(cp) = cp else {
                    return Err(ef("fam.err.nestparam", &[("name", js_str(&where_)), ("param", js_str(name))]));
                };
                if is_word_kind(&cp.kind) {
                    let v = match texts.get(src) {
                        Some(t) => J::String(t.clone()),
                        None => J::String(src.clone()),
                    };
                    cv.insert(name.clone(), v);
                } else {
                    let v = num(src, &format!("{where_} {name}"), &env)?;
                    cv.insert(name.clone(), js::jn(v));
                }
            }
        }
        let at = [
            num(&p.at[0], &format!("{where_} at x"), &env)?,
            num(&p.at[1], &format!("{where_} at y"), &env)?,
            num(&p.at[2], &format!("{where_} at z"), &env)?,
        ];
        let turns = match &p.rot {
            Some(r) => num(r, &format!("{where_} rot"), &env)? / 90.0,
            None => 0.0,
        };
        let t6 = js::round(turns * 1e6) / 1e6;
        if t6.fract() != 0.0 {
            return Err(ef("fam.err.nestrot", &[("name", js_str(&where_))]));
        }
        let k = ((js::round(turns) as i64 % 4) + 4) % 4;
        let mut child_stack = stack.clone();
        child_stack.push(fam.key.clone());
        let child_ctx = EvalCtx {
            detail: Some(Detail::Int(rank)),
            wall_thickness: ctx.wall_thickness,
            face: ctx.face,
            stack: child_stack,
            resolve: ctx.resolve,
        };
        let cev = evaluate_family(&child, Some(&cv), &child_ctx).map_err(|e2| {
            let mut fill = match &e2.fill {
                J::Object(m) => m.clone(),
                _ => Map::new(),
            };
            let inner = fill.get("where").and_then(J::as_str).unwrap_or("").to_string();
            let joined = js::trim(&format!("{where_} {inner}")).to_string();
            fill.insert("where".into(), J::String(joined));
            FamErr { key: e2.key, fill: J::Object(fill) }
        })?;
        let prefix = format!("{}/", p.id);
        for (cid, ce) in &cev.solids {
            let mut t = ce.clone();
            for _ in 0..k {
                t = rot90(&t).ok_or_else(|| ef("fam.err.nestrot", &[("name", js_str(&where_))]))?;
            }
            let nid = format!("{prefix}{cid}");
            nested_solids.push((nid.clone(), shifted(&t, &nid, at[0], at[1], at[2])));
        }
        for n in &cev.roots {
            nested_roots.push(map_node(n, &prefix));
        }
    }
    let symbol = match &fam.symbol {
        Some(s) => Some(
            sym::eval_symbol(s, &env, &texts, rank)
                .map_err(|er| ef("fam.err.expr", &[("where", js_str(&er.where_)), ("why", js_str(&er.message))]))?,
        ),
        None => None,
    };
    let mut connectors: Vec<EConnector> = Vec::new();
    for c in &fam.connectors {
        let where_ = c.name.clone().unwrap_or_else(|| c.id.clone());
        let size = num(&c.size, &format!("{where_} size"), &env)?;
        if !(size > 0.0) {
            return Err(ef("fam.err.connsize", &[("name", js_str(&where_))]));
        }
        let pnt =
            [num(&c.x, &format!("{where_} x"), &env)?, num(&c.y, &format!("{where_} y"), &env)?, num(&c.z, &format!("{where_} z"), &env)?];
        let dir = connector_dir(&c.dir).unwrap_or([0.0, 0.0, 0.0]);
        connectors.push(EConnector {
            id: c.id.clone(),
            name: c.name.clone().unwrap_or_default(),
            domain: c.domain.clone(),
            system: c.system.clone(),
            p: pnt,
            dir,
            size,
            flow: c.flow.clone(),
            mat: c.mat.clone(),
        });
    }
    // the Boolean tree: a hidden first operand hides the result; a hidden second one leaves the first as it is
    let mut nodes: Vec<(String, Option<Root>)> = Vec::new();
    for (id, s) in &solids {
        nodes.push((
            id.clone(),
            if s.visible {
                Some(Root::Solid { id: id.clone(), style: s.style.clone(), material: s.material.clone().unwrap_or_default() })
            } else {
                None
            },
        ));
    }
    let joined = |nodes: &[(String, Option<Root>)], instances: &[(String, Vec<String>)], id: &str| -> Option<Root> {
        if let Some((_, list)) = instances.iter().find(|(k, _)| k == id) {
            let mut acc: Option<Root> = None;
            for x in list {
                let n = nodes.iter().find(|(k, _)| k == x).and_then(|(_, v)| v.clone());
                if let Some(n) = n {
                    acc = match acc {
                        Some(a) => {
                            let st = a.style().to_string();
                            let mat = a.material().to_string();
                            Some(Root::Bool {
                                id: format!("{}+", n.id()),
                                op: "union".into(),
                                a: Box::new(a),
                                b: Box::new(n),
                                style: st,
                                material: mat,
                            })
                        }
                        None => Some(n),
                    };
                }
            }
            return acc;
        }
        nodes.iter().find(|(k, _)| k == id).and_then(|(_, v)| v.clone())
    };
    let mut operand: Vec<String> = Vec::new();
    for b in &fam.booleans {
        for x in [&b.a, &b.b] {
            operand.push(x.clone());
            if let Some((_, list)) = instances.iter().find(|(k, _)| k == x) {
                for y in list {
                    operand.push(y.clone());
                }
            }
        }
        let a = joined(&nodes, &instances, &b.a);
        let bb = joined(&nodes, &instances, &b.b);
        let val = match a {
            None => None,
            Some(a) => match bb {
                None => Some(a),
                Some(bb) => {
                    let st = a.style().to_string();
                    let mat = a.material().to_string();
                    Some(Root::Bool { id: b.id.clone(), op: b.op.clone(), a: Box::new(a), b: Box::new(bb), style: st, material: mat })
                }
            },
        };
        nodes.push((b.id.clone(), val));
    }
    let mut roots: Vec<Root> = Vec::new();
    let ids: Vec<String> = solids.iter().map(|(k, _)| k.clone()).chain(fam.booleans.iter().map(|b| b.id.clone())).collect();
    for id in ids {
        if !operand.contains(&id)
            && let Some(n) = nodes.iter().find(|(k, _)| *k == id).and_then(|(_, v)| v.clone())
        {
            roots.push(n);
        }
    }
    roots.extend(nested_roots);
    for (k, v) in nested_solids {
        solids.push((k, v));
    }
    let mut hotspots: Vec<EHotspot> = Vec::new();
    for h in &fam.hotspots {
        let pnt = [
            num(&h.at[0], &format!("hotspot {} at x", h.id), &env)?,
            num(&h.at[1], &format!("hotspot {} at y", h.id), &env)?,
            num(&h.at[2], &format!("hotspot {} at z", h.id), &env)?,
        ];
        let q = match &h.to {
            Some(t) => Some([
                num(&t[0], &format!("hotspot {} to x", h.id), &env)?,
                num(&t[1], &format!("hotspot {} to y", h.id), &env)?,
                num(&t[2], &format!("hotspot {} to z", h.id), &env)?,
            ]),
            None => None,
        };
        hotspots.push(EHotspot {
            id: h.id.clone(),
            name: h.name.clone().unwrap_or_default(),
            kind: h.kind.clone(),
            axis: h.axis.clone(),
            drives: h.drives.clone(),
            p: pnt,
            q,
        });
    }
    Ok(Eval { values: env, texts, solids, roots, symbol, instances, hotspots, connectors, planes })
}

/// `mapNode(n)`: the nested family's Boolean tree with the part's prefix.
fn map_node(n: &Root, prefix: &str) -> Root {
    match n {
        Root::Solid { id, style, material } => {
            Root::Solid { id: format!("{prefix}{id}"), style: style.clone(), material: material.clone() }
        }
        Root::Bool { id, op, a, b, style, material } => Root::Bool {
            id: format!("{prefix}{id}"),
            op: op.clone(),
            a: Box::new(map_node(a, prefix)),
            b: Box::new(map_node(b, prefix)),
            style: style.clone(),
            material: material.clone(),
        },
    }
}

/// An evaluated solid turned a quarter turn about z ((x, y) → (−y, x)); None for a revolve on a vertical plane.
fn rot90(e: &ESolid) -> Option<ESolid> {
    let mut c = e.clone();
    if e.op == "box" {
        let b = e.box_?;
        c.box_ = Some([-b[4], b[0], b[2], -b[1], b[3], b[5]]);
        return Some(c);
    }
    if e.op == "sweep" {
        c.path = e.path.as_ref().map(|ps| ps.iter().map(|p| [-p[1], p[0], p[2]]).collect());
        return Some(c);
    }
    if e.plane.as_deref() == Some("xy") {
        c.profile = e.profile.as_ref().map(|ps| ps.iter().map(|p| [-p[1], p[0], p[2]]).collect());
        if e.op == "revolve"
            && let Some(a) = e.axis
        {
            c.axis = Some([-a[1], a[0], -a[3], a[2]]);
        }
        return Some(c);
    }
    if e.op == "revolve" {
        return None;
    }
    if e.plane.as_deref() == Some("xz") {
        c.plane = Some("yz".into());
        c.at = Some(-(e.at.unwrap_or(0.0) + e.depth.unwrap_or(0.0)));
        return Some(c);
    }
    c.plane = Some("xz".into());
    c.profile = e.profile.as_ref().map(|ps| ps.iter().map(|p| [-p[0], p[1], -p[2]]).collect());
    Some(c)
}

/// An evaluated solid moved by (dx, dy, dz) in the family's axes (a copy, under a new id).
fn shifted(e: &ESolid, id: &str, dx: f64, dy: f64, dz: f64) -> ESolid {
    let mut c = e.clone();
    c.id = id.to_string();
    if e.op == "box" {
        if let Some(b) = e.box_ {
            c.box_ = Some([b[0] + dx, b[1] + dy, b[2] + dz, b[3] + dx, b[4] + dy, b[5] + dz]);
        }
        return c;
    }
    if e.op == "sweep" {
        c.path = e.path.as_ref().map(|ps| ps.iter().map(|p| [p[0] + dx, p[1] + dy, p[2] + dz]).collect());
        return c;
    }
    // extrusions and revolves: the plane's own axes and what is normal to it
    let (du, dv, dn) = match e.plane.as_deref() {
        Some("xy") => (dx, dy, dz),
        Some("xz") => (dx, dz, dy),
        _ => (dy, dz, dx),
    };
    c.at = Some(e.at.unwrap_or(0.0) + dn);
    c.profile = e.profile.as_ref().map(|ps| ps.iter().map(|p| [p[0] + du, p[1] + dv, p[2]]).collect());
    if e.op == "revolve"
        && let Some(a) = e.axis
    {
        c.axis = Some([a[0] + du, a[1] + dv, a[2] + du, a[3] + dv]);
    }
    c
}

/// The arc's middle point: the chord's middle pushed out by the sagitta (bulge = tan(θ / 4)).
pub fn arc_mid(a: [f64; 2], b: [f64; 2], bulge: f64) -> [f64; 2] {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let c = dx.hypot(dy);
    let s = bulge * c / 2.0;
    [(a[0] + b[0]) / 2.0 + dy / c * s, (a[1] + b[1]) / 2.0 - dx / c * s]
}

/// Points strictly inside an arc from a to b (chords for a polyline).
pub fn arc_points(a: [f64; 2], b: [f64; 2], bulge: f64) -> Vec<[f64; 2]> {
    let th = 4.0 * bulge.atan();
    let n = js::max(2.0, (th.abs() / (std::f64::consts::PI / 12.0)).ceil());
    let m = arc_mid(a, b, bulge);
    let (ax, ay) = (a[0], a[1]);
    let (bx, by) = (m[0], m[1]);
    let (cx, cy) = (b[0], b[1]);
    let d = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
    if d.abs() < 1e-9 {
        return Vec::new();
    }
    let ux = ((ax * ax + ay * ay) * (by - cy) + (bx * bx + by * by) * (cy - ay) + (cx * cx + cy * cy) * (ay - by)) / d;
    let uy = ((ax * ax + ay * ay) * (cx - bx) + (bx * bx + by * by) * (ax - cx) + (cx * cx + cy * cy) * (bx - ax)) / d;
    let r = (ax - ux).hypot(ay - uy);
    let a0 = (ay - uy).atan2(ax - ux);
    let mut out = Vec::new();
    let n = n as i64;
    for i in 1..n {
        let t = a0 + th * i as f64 / n as f64;
        out.push([ux + r * t.cos(), uy + r * t.sin()]);
    }
    out
}

/// A profile's area with its arcs (each arc flattened to chords).
pub fn poly_area(pts: &[[f64; 3]]) -> f64 {
    let mut flat: Vec<[f64; 2]> = Vec::new();
    for (i, p) in pts.iter().enumerate() {
        flat.push([p[0], p[1]]);
        if p[2] != 0.0 {
            let q = pts[(i + 1) % pts.len()];
            flat.extend(arc_points([p[0], p[1]], [q[0], q[1]], p[2]));
        }
    }
    let mut a = 0.0;
    let len = flat.len();
    for i in 0..len {
        let p = flat[i];
        let q = flat[(i + 1) % len];
        a += p[0] * q[1] - q[0] * p[1];
    }
    a / 2.0
}

/// Every profile point on one side of the revolve axis (or on it).
pub fn one_side(pts: &[[f64; 3]], ax: &[f64; 4]) -> bool {
    let dx = ax[2] - ax[0];
    let dy = ax[3] - ax[1];
    let l = dx.hypot(dy);
    if l < 1e-6 {
        return false;
    }
    let mut pos = 0i32;
    let mut negs = 0i32;
    for p in pts {
        let s = (dx * (p[1] - ax[1]) - dy * (p[0] - ax[0])) / l;
        if s > 0.01 {
            pos += 1;
        } else if s < -0.01 {
            negs += 1;
        }
    }
    !(pos > 0 && negs > 0) && (pos > 0 || negs > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Equality with a float tolerance (V8's Math.hypot/atan2 vs Rust's libm may differ in the last place).
    fn same(a: &J, b: &J) -> bool {
        match (a, b) {
            (J::Null, J::Null) => true,
            (J::Bool(x), J::Bool(y)) => x == y,
            (J::Number(x), J::Number(y)) => {
                let x = x.as_f64().unwrap_or(f64::NAN);
                let y = y.as_f64().unwrap_or(f64::NAN);
                x == y || (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
            }
            (J::String(x), J::String(y)) => x == y,
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (J::Object(x), J::Object(y)) => {
                x.len() == y.len()
                    && x.iter().all(|(k, v)| {
                        y.get(k).is_some_and(|w| {
                            // the Node oracle leaves i18n keys in messages (`expr.…`, no space); the Rust
                            // expression engine gives its English text, checked by cc-cad's own tests
                            if k == "why" && matches!(w, J::String(sw) if !sw.contains(' ') && sw.contains('.')) {
                                matches!(v, J::String(gv) if !gv.is_empty())
                            } else {
                                same(v, w)
                            }
                        })
                    })
            }
            _ => false,
        }
    }
    fn check(name: &str, got: &J, want: &J) {
        if !same(got, want) {
            let g = got.to_string();
            let w = want.to_string();
            panic!("{name}\n got: {}\nwant: {}", &g[..g.len().min(900)], &w[..w.len().min(900)]);
        }
    }
    fn oracle() -> J {
        serde_json::from_str(include_str!("family_model_oracle.json")).expect("oracle json")
    }

    #[test]
    fn family_model_read_clean_keys_arcs_and_exprs_match_the_js_oracle() {
        let o = oracle();
        // cleanValue
        for c in o["clean"].as_array().unwrap() {
            let got = clean_value(c["kind"].as_str().unwrap(), Some(&c["v"])).to_json();
            check(&format!("clean {:?}", c["v"]), &got, &c["out"]);
        }
        // newFamilyKey
        let keys = o["newKey"].as_array().unwrap();
        for (i, r) in [0.0, 0.5, 0.999999, 0.25, 0.1].iter().enumerate() {
            let mut rng = || *r;
            check("newFamilyKey", &J::String(new_family_key(&mut rng)), &keys[i]);
        }
        // fieldAxis
        for c in o["fieldAxis"].as_array().unwrap() {
            let s = Solid {
                op: c["op"].as_str().unwrap().into(),
                plane: c.get("plane").and_then(|p| p.as_str()).map(str::to_string),
                ..Solid::default()
            };
            let got = field_axis(&s, c["field"].as_str().unwrap()).map_or(J::Null, |ch| J::String(ch.to_string()));
            check(&format!("fieldAxis {}", c["name"]), &got, &c["axis"]);
        }
        // arcMid / arcPoints
        let f2 = |v: &J| [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()];
        for c in o["arc"].as_array().unwrap() {
            let a = f2(&c["a"]);
            let b = f2(&c["b"]);
            let bulge = c["bulge"].as_f64().unwrap();
            let mid = arc_mid(a, b, bulge);
            check("arcMid", &json!(mid), &c["mid"]);
            let pts: Vec<Vec<f64>> = arc_points(a, b, bulge).into_iter().map(|p| p.to_vec()).collect();
            check("arcPoints", &json!(pts), &c["pts"]);
        }
        // partExprs / hotspotExprs
        for c in o["exprs"].as_array().unwrap() {
            let got: Vec<(String, String)> = match c["name"].as_str().unwrap() {
                "part_exprs" => part_exprs(&Part {
                    id: "p".into(),
                    family: "f".into(),
                    at: ["a".into(), "b".into(), "c".into()],
                    rot: Some("90".into()),
                    visible: Some("v".into()),
                    values: None,
                }),
                _ => hotspot_exprs(&Hotspot {
                    id: "h".into(),
                    kind: "edge".into(),
                    axis: "x".into(),
                    drives: "d".into(),
                    name: None,
                    at: ["a".into(), "b".into(), "c".into()],
                    to: Some(["d".into(), "e".into(), "f".into()]),
                }),
            };
            let want: Vec<(String, String)> = c["out"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_str().unwrap().to_string(), p[1].as_str().unwrap().to_string()))
                .collect();
            assert_eq!(got, want, "{}", c["name"]);
        }
        // STYLES / IFC_CLASSES / connector dirs
        assert_eq!(style_of("glass").unwrap().rgb, [0.62, 0.79, 0.89]);
        assert_eq!(style_of("glass").unwrap().tr, 0.6);
        assert_eq!(style_of("nope"), None);
        assert_eq!(
            ifc_classes(),
            [
                "IfcDoor",
                "IfcWindow",
                "IfcFurniture",
                "IfcFurnishingElement",
                "IfcBuildingElementProxy",
                "IfcSanitaryTerminal",
                "IfcLightFixture",
                "IfcElectricAppliance",
                "IfcPump",
                "IfcElectricDistributionBoard",
                "IfcOutlet",
                "IfcAlarm",
                "IfcFireSuppressionTerminal",
                "IfcAirTerminal",
                "IfcUnitaryEquipment",
                "IfcColumn",
                "IfcBeam",
                "IfcMember",
                "IfcFooting",
                "IfcSign",
                "IfcGeographicElement"
            ]
        );
        assert_eq!(connector_dir("-z"), Some([0.0, 0.0, -1.0]));
        assert_eq!(connector_dir("up"), None);
        assert_eq!(NOMINAL_WALL, 140.0);
    }

    #[test]
    fn family_model_read_family_matches_the_js_oracle() {
        let o = oracle();
        for c in o["read"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let got = read_family(&c["input"]).to_json();
            check(&format!("read {name}"), &got, &c["out"]);
        }
    }

    #[test]
    fn family_model_size_helpers_match_the_js_oracle() {
        let o = oracle();
        let recipe = |name: &str| -> Family {
            let c = o["read"].as_array().unwrap().iter().find(|c| c["name"] == name).expect("read case");
            read_family(&c["input"]).family.expect("ok family")
        };
        let fams: Vec<(&str, Family)> = vec![("base", recipe("base")), ("hosted", recipe("hosted")), ("script", recipe("scriptFam"))];
        let to_obj = |v: &[(String, ParamValue)]| -> J {
            let mut m = Map::new();
            for (k, x) in v {
                m.insert(k.clone(), x.to_json());
            }
            J::Object(m)
        };
        for c in o["sizes"].as_array().unwrap() {
            let fname = c["fam"].as_str().unwrap();
            let fam = &fams.iter().find(|(n, _)| *n == fname).unwrap().1;
            let vals: Option<Map<String, J>> = match &c["values"] {
                J::Object(m) => Some(m.clone()),
                _ => None,
            };
            let vref = vals.as_ref();
            check(&format!("{fname} sizeValues"), &to_obj(&size_values(fam, vref)), &c["sizeValues"]);
            check(&format!("{fname} instanceValues"), &to_obj(&instance_values(fam, vref)), &c["instanceValues"]);
            check(&format!("{fname} fullValues"), &to_obj(&full_values(fam, vref)), &c["fullValues"]);
            check(&format!("{fname} hasInstance"), &J::Bool(has_instance(fam, vref)), &c["hasInstance"]);
            check(&format!("{fname} sizeKey"), &J::String(size_key(fam, vref)), &c["sizeKey"]);
            let svmap = size_values_map(fam, &[]);
            let _ = svmap;
            // defaultSizeName takes the values as JSON (as the oracle passes them)
            let mut vm = Map::new();
            if let J::Object(m) = &c["values"] {
                for (k, v) in m {
                    vm.insert(k.clone(), v.clone());
                }
            }
            check(&format!("{fname} defaultName"), &J::String(default_size_name(fam, &vm)), &c["defaultName"]);
            let keys = |ps: Vec<&Param>| -> J { J::Array(ps.iter().map(|p| J::String(p.key.clone())).collect()) };
            check(&format!("{fname} inputParams"), &keys(input_params(fam)), &c["inputParams"]);
            check(&format!("{fname} instanceParams"), &keys(instance_params(fam)), &c["instanceParams"]);
            check(&format!("{fname} sizeParams"), &keys(size_params(fam)), &c["sizeParams"]);
        }
    }

    #[test]
    fn family_model_evaluate_family_matches_the_js_oracle() {
        let o = oracle();
        for c in o["eval"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            if c.get("error").is_some() {
                // the JS readFamily refused it before evaluation (the oracle kept only the errors)
                if c.get("input").is_none() {
                    assert!(c["read"].as_array().is_some_and(|a| !a.is_empty()), "{name}: read errors recorded");
                    continue;
                }
                let got = read_family(&c["input"]).to_json()["errors"].clone();
                check(&format!("eval-read {name}"), &got, &c["read"]);
                continue;
            }
            let fam = match read_family(&c["input"]).family {
                Some(f) => f,
                None => {
                    let r = read_family(&c["input"]);
                    panic!("eval case {name}: read failed: {}", r.to_json()["errors"]);
                }
            };
            let values: Option<Map<String, J>> = match &c["values"] {
                J::Object(m) => Some(m.clone()),
                _ => None,
            };
            let ctx_in = &c["ctx"];
            let detail = ctx_in.get("detail").map(|d| match d {
                J::String(s) => Detail::Named(s.clone()),
                J::Number(n) => Detail::Int(n.as_i64().unwrap_or(0)),
                _ => Detail::Named("auto".into()),
            });
            let mut stack: Vec<String> = Vec::new();
            if let Some(J::Array(a)) = ctx_in.get("stack") {
                for x in a {
                    if let Some(s) = x.as_str() {
                        stack.push(s.to_string());
                    }
                }
            }
            let mut resolved: HashMap<String, Family> = HashMap::new();
            let resolve_in = c.get("resolve").or_else(|| ctx_in.get("resolve"));
            if let Some(J::Object(rm)) = resolve_in {
                for (k, v) in rm {
                    if let Some(f) = read_family(v).family {
                        resolved.insert(k.clone(), f);
                    }
                }
            }
            let resolver = |k: &str| resolved.get(k).cloned();
            let ctx = EvalCtx {
                detail,
                wall_thickness: ctx_in.get("wallThickness").and_then(J::as_f64),
                face: ctx_in.get("face").and_then(J::as_f64),
                stack,
                resolve: if resolve_in.is_some() { Some(&resolver as &dyn Fn(&str) -> Option<Family>) } else { None },
            };
            let got = eval_result_json(&evaluate_family(&fam, values.as_ref(), &ctx));
            check(&format!("eval {name}"), &got, &c["out"]);
        }
    }

    #[test]
    fn family_model_round_trip_and_script_memory() {
        // readFamily then to_json keeps the recipe's own fields; a script build kept in memory draws it.
        let o = oracle();
        let c = o["read"].as_array().unwrap().iter().find(|c| c["name"] == "base").unwrap();
        let fam = read_family(&c["input"]).family.unwrap();
        let again = read_family(&fam.to_json()).family.unwrap();
        check("round trip", &again.to_json(), &fam.to_json());
        assert_eq!(fam.sizes.as_ref().unwrap()[0].name, "600 × 300");
        assert_eq!(fam.sizes.as_ref().unwrap()[0].values.len(), 4);
        assert_eq!(fam.notes.as_deref(), Some("A  shelf\nwith notes."));
        assert_eq!(fam.license.as_ref().unwrap().id.as_deref(), Some("CC0-1.0"));
        assert_eq!(fam.license.as_ref().unwrap().holder.as_deref(), Some("CadCraft"));
        assert_eq!(fam.hotspots.len(), 2);
        assert_eq!(fam.hotspots[0].name.as_deref(), Some("Top"));
        // script family without a build: notbuilt; with a build kept in memory: it draws
        let sc = o["read"].as_array().unwrap().iter().find(|c| c["name"] == "scriptFam").unwrap();
        let sf = read_family(&sc["input"]).family.unwrap();
        forget_builds();
        assert_eq!(eval_result_json(&evaluate_family(&sf, None, &EvalCtx::default()))["error"]["key"], "fam.err.script.notbuilt");
        let built = ScriptBuild {
            solids: vec![Solid {
                id: "s1".into(),
                op: "box".into(),
                style: "wood".into(),
                box_: Some(["0".into(), "0".into(), "0".into(), "900".into(), "300".into(), "1800".into()]),
                ..Solid::default()
            }],
            booleans: vec![],
            parts: None,
        };
        let sv = size_values(&sf, None);
        let stamp =
            fscript::stamp_of(&sf.script.as_ref().unwrap().text, &sv.iter().map(|(k, v)| (k.clone(), script_val(v))).collect::<Vec<_>>());
        remember_build(&stamp, built);
        let ev = evaluate_family(&sf, None, &EvalCtx::default()).unwrap();
        assert_eq!(ev.solids.len(), 1);
        assert_eq!(ev.solids[0].1.box_, Some([0.0, 0.0, 0.0, 900.0, 300.0, 1800.0]));
        forget_builds();
    }
}
