//! cc-usd layer model (app/usd/sdf.js): what one USD file says, before composition. Both formats read into it and
//! write from it. A layer is a JSON object `{ specs: { path: { type, fields: { name: { t, v } } } }, notes: [...] }`
//! (serde_json's `preserve_order` keeps insertion order like the JS Maps).

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::js::stringify;
use crate::usd_codec::UsdError;
use serde_json::{Map, Value, json};

/// `V(t, v)`: a typed value `{ t, v }`.
pub fn v(t: &str, val: Value) -> Value {
    json!({ "t": t, "v": val })
}

/// A base value type's definition: crate enum, components, scalar kind, matrix order, quaternion flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeDef {
    pub name: &'static str,
    pub e: i64,
    pub n: usize,
    pub k: &'static str,
    pub mat: Option<usize>,
    pub quat: bool,
}

const TYPES_LIST: &[TypeDef] = &[
    TypeDef { name: "bool", e: 1, n: 1, k: "bool", mat: None, quat: false },
    TypeDef { name: "uchar", e: 2, n: 1, k: "u8", mat: None, quat: false },
    TypeDef { name: "int", e: 3, n: 1, k: "i32", mat: None, quat: false },
    TypeDef { name: "uint", e: 4, n: 1, k: "u32", mat: None, quat: false },
    TypeDef { name: "int64", e: 5, n: 1, k: "i64", mat: None, quat: false },
    TypeDef { name: "uint64", e: 6, n: 1, k: "u64", mat: None, quat: false },
    TypeDef { name: "half", e: 7, n: 1, k: "f16", mat: None, quat: false },
    TypeDef { name: "float", e: 8, n: 1, k: "f32", mat: None, quat: false },
    TypeDef { name: "double", e: 9, n: 1, k: "f64", mat: None, quat: false },
    TypeDef { name: "string", e: 10, n: 1, k: "str", mat: None, quat: false },
    TypeDef { name: "token", e: 11, n: 1, k: "tok", mat: None, quat: false },
    TypeDef { name: "asset", e: 12, n: 1, k: "asset", mat: None, quat: false },
    TypeDef { name: "matrix2d", e: 13, n: 4, k: "f64", mat: Some(2), quat: false },
    TypeDef { name: "matrix3d", e: 14, n: 9, k: "f64", mat: Some(3), quat: false },
    TypeDef { name: "matrix4d", e: 15, n: 16, k: "f64", mat: Some(4), quat: false },
    TypeDef { name: "quatd", e: 16, n: 4, k: "f64", mat: None, quat: true },
    TypeDef { name: "quatf", e: 17, n: 4, k: "f32", mat: None, quat: true },
    TypeDef { name: "quath", e: 18, n: 4, k: "f16", mat: None, quat: true },
    TypeDef { name: "double2", e: 19, n: 2, k: "f64", mat: None, quat: false },
    TypeDef { name: "float2", e: 20, n: 2, k: "f32", mat: None, quat: false },
    TypeDef { name: "half2", e: 21, n: 2, k: "f16", mat: None, quat: false },
    TypeDef { name: "int2", e: 22, n: 2, k: "i32", mat: None, quat: false },
    TypeDef { name: "double3", e: 23, n: 3, k: "f64", mat: None, quat: false },
    TypeDef { name: "float3", e: 24, n: 3, k: "f32", mat: None, quat: false },
    TypeDef { name: "half3", e: 25, n: 3, k: "f16", mat: None, quat: false },
    TypeDef { name: "int3", e: 26, n: 3, k: "i32", mat: None, quat: false },
    TypeDef { name: "double4", e: 27, n: 4, k: "f64", mat: None, quat: false },
    TypeDef { name: "float4", e: 28, n: 4, k: "f32", mat: None, quat: false },
    TypeDef { name: "half4", e: 29, n: 4, k: "f16", mat: None, quat: false },
    TypeDef { name: "int4", e: 30, n: 4, k: "i32", mat: None, quat: false },
    TypeDef { name: "timecode", e: 56, n: 1, k: "f64", mat: None, quat: false },
    TypeDef { name: "pathExpression", e: 57, n: 1, k: "pathexpr", mat: None, quat: false },
    TypeDef { name: "opaque", e: 0, n: 1, k: "opaque", mat: None, quat: false },
];

pub fn type_defs() -> &'static [TypeDef] {
    TYPES_LIST
}

pub fn type_by_name(name: &str) -> Option<&'static TypeDef> {
    TYPES_LIST.iter().find(|t| t.name == name && t.name != "opaque")
}

pub fn type_by_enum(e: i64) -> Option<&'static TypeDef> {
    TYPES_LIST.iter().find(|t| t.e == e && t.name != "opaque")
}

fn type_json(t: &TypeDef) -> Value {
    let mut m = Map::new();
    m.insert("e".to_string(), json!(t.e));
    m.insert("n".to_string(), json!(t.n));
    m.insert("k".to_string(), json!(t.k));
    if let Some(mat) = t.mat {
        m.insert("mat".to_string(), json!(mat));
    }
    if t.quat {
        m.insert("quat".to_string(), json!(true));
    }
    Value::Object(m)
}

/// The `TYPES` table as JSON.
pub fn types() -> Value {
    let mut m = Map::new();
    for t in TYPES_LIST.iter().filter(|t| t.name != "opaque") {
        m.insert(t.name.to_string(), type_json(t));
    }
    Value::Object(m)
}

/// `ENUM_KIND` (crate enum → field kind name), 29 entries.
pub const ENUM_KIND: [(i64, &str); 29] = [
    (31, "dictionary"),
    (32, "listop:token"),
    (33, "listop:string"),
    (34, "listop:path"),
    (35, "listop:reference"),
    (36, "listop:int"),
    (37, "listop:int64"),
    (38, "listop:uint"),
    (39, "listop:uint64"),
    (40, "paths"),
    (41, "tokens"),
    (42, "specifier"),
    (43, "permission"),
    (44, "variability"),
    (45, "variantSelection"),
    (46, "timeSamples"),
    (47, "payload"),
    (48, "doubles"),
    (49, "layerOffsets"),
    (50, "strings"),
    (51, "block"),
    (52, "value"),
    (53, "unregistered"),
    (54, "listop:unregistered"),
    (55, "listop:payload"),
    (58, "relocates"),
    (59, "spline"),
    (60, "animationBlock"),
    (61, "duration"),
];

pub fn kind_of_enum(e: i64) -> Option<&'static str> {
    ENUM_KIND.iter().find(|(k, _)| *k == e).map(|(_, n)| *n)
}

pub fn kind_enum(name: &str) -> Option<i64> {
    ENUM_KIND.iter().find(|(_, n)| *n == name).map(|(e, _)| *e)
}

pub fn enum_kind_json() -> Value {
    let mut m = Map::new();
    for (e, n) in ENUM_KIND {
        m.insert(e.to_string(), json!(n));
    }
    Value::Object(m)
}

/// Role names (attribute type names) → their value type.
pub const ROLES: [(&str, &str); 24] = [
    ("point3h", "half3"),
    ("point3f", "float3"),
    ("point3d", "double3"),
    ("vector3h", "half3"),
    ("vector3f", "float3"),
    ("vector3d", "double3"),
    ("normal3h", "half3"),
    ("normal3f", "float3"),
    ("normal3d", "double3"),
    ("color3h", "half3"),
    ("color3f", "float3"),
    ("color3d", "double3"),
    ("color4h", "half4"),
    ("color4f", "float4"),
    ("color4d", "double4"),
    ("texCoord2h", "half2"),
    ("texCoord2f", "float2"),
    ("texCoord2d", "double2"),
    ("texCoord3h", "half3"),
    ("texCoord3f", "float3"),
    ("texCoord3d", "double3"),
    ("frame4d", "matrix4d"),
    ("group", "opaque"),
    ("opaque", "opaque"),
];

pub fn role_base(name: &str) -> Option<&'static str> {
    ROLES.iter().find(|(r, _)| *r == name).map(|(_, b)| *b)
}

pub fn roles_json() -> Value {
    let mut m = Map::new();
    for (r, b) in ROLES {
        m.insert(r.to_string(), json!(b));
    }
    Value::Object(m)
}

/// `typeInfo(name)`: `{ base, array, role, def }`, or null for an unknown name.
pub fn type_info(name: &str) -> Option<Value> {
    let array = name.ends_with("[]");
    let role = if array { &name[..name.len() - 2] } else { name };
    let base = role_base(role).unwrap_or(role);
    if base == "opaque" {
        return Some(json!({ "base": base, "array": array, "role": role, "def": null }));
    }
    let def = type_by_name(base)?;
    Some(json!({ "base": base, "array": array, "role": role, "def": type_json(def) }))
}

/// `^[A-Za-z_][A-Za-z0-9_]*$`.
pub fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `^[A-Za-z_][A-Za-z0-9_]*(:[A-Za-z_][A-Za-z0-9_]*)*$`.
pub fn is_property_name(s: &str) -> bool {
    s.split(':').all(is_identifier)
}

/// `identifier(s)`: a USD identifier from any name (other characters → '_', a leading digit gets '_'; '' → '_').
/// (NFC normalization is applied to ASCII only; other scripts are passed through as written.)
pub fn identifier(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if out.is_empty() {
        out.push('_');
    }
    if out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

fn last_prop_dot(p: &str) -> Option<usize> {
    let b = p.as_bytes();
    let mut depth = 0i32;
    let mut i = b.len();
    while i > 0 {
        i -= 1;
        let c = b[i];
        if c == b']' {
            depth += 1;
        } else if c == b'[' {
            depth -= 1;
        } else if depth == 0 && (c == b'/' || c == b'}') {
            return None;
        } else if depth == 0 && c == b'.' {
            return Some(i);
        }
    }
    None
}

/// `path.*`: USD text paths.
pub mod path {
    use super::last_prop_dot;

    /// Parent of a prim, property or variant path.
    pub fn parent(p: &str) -> String {
        if p == "/" {
            return String::new();
        }
        if let Some(dot) = last_prop_dot(p) {
            return p[..dot].to_string();
        }
        if p.ends_with('}') {
            if let Some(b) = p.rfind('{') {
                return p[..b].to_string();
            }
            return p[..p.len() - 1].to_string();
        }
        let i = p.rfind('/');
        let j = p.rfind('}');
        if let Some(j) = j {
            if i.is_none_or(|i| j > i) {
                return p[..j + 1].to_string();
            }
        }
        match i {
            Some(i) if i > 0 => p[..i].to_string(),
            _ => "/".to_string(),
        }
    }

    /// Last element: prim name, property name, or `{set=sel}`.
    pub fn name(p: &str) -> String {
        if p == "/" {
            return String::new();
        }
        if let Some(dot) = last_prop_dot(p) {
            return p[dot + 1..].to_string();
        }
        if p.ends_with('}') {
            if let Some(b) = p.rfind('{') {
                return p[b..].to_string();
            }
        }
        let i = p.rfind('/');
        let j = p.rfind('}');
        let at = match (i, j) {
            (Some(a), Some(b)) => a.max(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => return p.to_string(),
        };
        p[at + 1..].to_string()
    }

    pub fn child(parent: &str, name: &str) -> String {
        if name.starts_with('{') {
            return format!("{parent}{name}");
        }
        if parent == "/" {
            return format!("/{name}");
        }
        if parent.ends_with('}') {
            return format!("{parent}{name}");
        }
        format!("{parent}/{name}")
    }

    pub fn prop(prim: &str, name: &str) -> String {
        format!("{prim}.{name}")
    }

    pub fn is_prop(p: &str) -> bool {
        last_prop_dot(p).is_some()
    }

    /// '/A{v=s}B' → '/A/B' (the path a variant's contents have on the composed stage).
    pub fn strip_variants(p: &str) -> String {
        let chars: Vec<char> = p.chars().collect();
        let mut a = String::new();
        let mut i = 0usize;
        while i < chars.len() {
            if chars[i] == '{' {
                if let Some(rel) = chars[i + 1..].iter().position(|c| *c == '}') {
                    a.push('/');
                    i = i + 1 + rel + 1;
                    continue;
                }
            }
            a.push(chars[i]);
            i += 1;
        }
        let mut b = String::new();
        let mut last_slash = false;
        for c in a.chars() {
            if c == '/' {
                if last_slash {
                    continue;
                }
                last_slash = true;
            } else {
                last_slash = false;
            }
            b.push(c);
        }
        let bc: Vec<char> = b.chars().collect();
        let mut out = String::new();
        let mut removed = false;
        let mut k = 0usize;
        while k < bc.len() {
            if !removed && bc[k] == '/' && (k + 1 == bc.len() || bc[k + 1] == '.') {
                removed = true;
                k += 1;
                while k < bc.len() && bc[k] == '/' {
                    k += 1;
                }
                continue;
            }
            out.push(bc[k]);
            k += 1;
        }
        if out.is_empty() { "/".to_string() } else { out }
    }
}

/// Resolve a path written relative to an anchor ('../x', 'x', '.y') against a prim path.
pub fn absolute_path(rel: &str, anchor: &str) -> String {
    if rel.is_empty() || rel.starts_with('/') {
        return rel.to_string();
    }
    let mut base = anchor.to_string();
    let mut rest = rel.to_string();
    while rest.starts_with("../") {
        base = path::parent(&base);
        rest = rest[3..].to_string();
    }
    if rest == ".." {
        return path::parent(&base);
    }
    if rest.starts_with('.') {
        return format!("{base}{rest}");
    }
    path::child(&base, &rest)
}

pub fn bad_scene(message: &str) -> UsdError {
    UsdError { code: "bad_scene".to_string(), message: message.to_string() }
}

/// `new Layer()`: the pseudo-root spec at '/'.
pub fn new_layer() -> Value {
    let mut specs = Map::new();
    specs.insert("/".to_string(), json!({ "type": "pseudoRoot", "fields": {} }));
    json!({ "specs": specs, "notes": [] })
}

/// The spec at path `p` (`layer.spec(p)`); null when absent.
pub fn layer_spec<'a>(layer: &'a Value, p: &str) -> Option<&'a Value> {
    layer.get("specs")?.get(p)
}

/// The field `{t, v}` of spec `p`; null when absent.
pub fn layer_field<'a>(layer: &'a Value, p: &str, name: &str) -> Option<&'a Value> {
    layer_spec(layer, p)?.get("fields")?.get(name)
}

/// `layer.field(p, name)` → the field object or null.
pub fn field_or_null(layer: &Value, p: &str, name: &str) -> Value {
    layer_field(layer, p, name).cloned().unwrap_or(Value::Null)
}

/// `layer.get(p, name, dflt)` → the field's `v`, or `dflt` when the field is absent.
pub fn layer_get(layer: &Value, p: &str, name: &str, dflt: Value) -> Value {
    match layer_field(layer, p, name) {
        Some(f) => f.get("v").cloned().unwrap_or(Value::Null),
        None => dflt,
    }
}

/// `layer.set(p, name, value)`: stores a field `{t, v}`; false when the spec or fields are missing.
pub fn layer_set(layer: &mut Value, p: &str, name: &str, value: Value) -> bool {
    let Some(spec) = layer.get_mut("specs").and_then(|s| s.get_mut(p)) else { return false };
    let Some(fields) = spec.get_mut("fields") else { return false };
    if let Some(o) = fields.as_object_mut() {
        o.insert(name.to_string(), value);
        true
    } else {
        false
    }
}

/// Layer metadata (pseudo-root fields): `layer.meta(name, dflt)`.
pub fn layer_meta(layer: &Value, name: &str, dflt: Value) -> Value {
    layer_get(layer, "/", name, dflt)
}

pub fn layer_set_meta(layer: &mut Value, name: &str, value: Value) -> bool {
    layer_set(layer, "/", name, value)
}

fn names_of(layer: &Value, p: &str, field: &str) -> Vec<String> {
    layer_get(layer, p, field, json!([])).as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect()
}

/// Child prims of a prim (or of '/'), in order.
pub fn children(layer: &Value, p: &str) -> Vec<String> {
    names_of(layer, p, "primChildren").iter().map(|n| path::child(p, n)).filter(|c| layer_spec(layer, c).is_some()).collect()
}

/// Property paths of a prim, in order.
pub fn properties(layer: &Value, p: &str) -> Vec<String> {
    names_of(layer, p, "properties").iter().map(|n| path::prop(p, n)).filter(|c| layer_spec(layer, c).is_some()).collect()
}

fn append_name(layer: &mut Value, spec_path: &str, field: &str, name: &str) {
    let cur = layer_field(layer, spec_path, field).cloned();
    match cur {
        Some(mut c) => {
            if let Some(arr) = c.get_mut("v").and_then(Value::as_array_mut) {
                if !arr.iter().any(|x| x.as_str() == Some(name)) {
                    arr.push(json!(name));
                }
                let _ = layer_set(layer, spec_path, field, c);
            }
        }
        None => {
            let _ = layer_set(layer, spec_path, field, v("tokens", json!([name])));
        }
    }
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}

/// `layer.addPrim(parent, name, { specifier, typeName, fields })` → its path.
pub fn add_prim(layer: &mut Value, parent: &str, name: &str, opts: &Value) -> Result<String, UsdError> {
    if !is_identifier(name) {
        return Err(bad_scene(&format!("not an identifier: {name}")));
    }
    let p = path::child(parent, name);
    if layer_spec(layer, &p).is_some() {
        return Err(bad_scene(&format!("already exists: {p}")));
    }
    let specifier = opts.get("specifier").and_then(Value::as_str).unwrap_or("def").to_string();
    let mut f = Map::new();
    f.insert("specifier".to_string(), v("specifier", json!(specifier)));
    if let Some(tn) = opts.get("typeName").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        f.insert("typeName".to_string(), v("token", json!(tn)));
    }
    if let Some(fields) = opts.get("fields").and_then(Value::as_object) {
        for (k, val) in fields {
            f.insert(k.clone(), val.clone());
        }
    }
    if let Some(specs) = layer.get_mut("specs").and_then(Value::as_object_mut) {
        specs.insert(p.clone(), json!({ "type": "prim", "fields": Value::Object(f) }));
    }
    append_name(layer, parent, "primChildren", name);
    Ok(p)
}

/// `layer.addAttr(prim, name, typeName, value, { custom, uniform, meta, timeSamples, connect })` → its path.
pub fn add_attr(
    layer: &mut Value,
    prim: &str,
    name: &str,
    type_name: &str,
    value: Option<&Value>,
    opts: &Value,
) -> Result<String, UsdError> {
    if !is_property_name(name) {
        return Err(bad_scene(&format!("not a property name: {name}")));
    }
    let p = path::prop(prim, name);
    let custom = truthy(opts.get("custom"));
    let uniform = truthy(opts.get("uniform"));
    let mut f = Map::new();
    f.insert("custom".to_string(), v("bool", json!(custom)));
    f.insert("typeName".to_string(), v("token", json!(type_name)));
    f.insert("variability".to_string(), v("variability", json!(if uniform { "uniform" } else { "varying" })));
    if let Some(val) = value {
        if truthy(Some(val)) {
            f.insert("default".to_string(), val.clone());
        }
    }
    if let Some(ts) = opts.get("timeSamples") {
        if truthy(Some(ts)) {
            f.insert("timeSamples".to_string(), v("timeSamples", ts.clone()));
        }
    }
    if let Some(conn) = opts.get("connect").filter(|c| truthy(Some(*c))) {
        let items: Vec<Value> = match conn {
            Value::Array(a) => a.clone(),
            x => vec![x.clone()],
        };
        f.insert("connectionPaths".to_string(), v("listop:path", json!({ "explicit": true, "explicitItems": items })));
    }
    if let Some(meta) = opts.get("meta").and_then(Value::as_object) {
        for (k, val) in meta {
            f.insert(k.clone(), val.clone());
        }
    }
    if layer_spec(layer, &p).is_none() {
        append_name(layer, prim, "properties", name);
    }
    if let Some(specs) = layer.get_mut("specs").and_then(Value::as_object_mut) {
        specs.insert(p.clone(), json!({ "type": "attribute", "fields": Value::Object(f) }));
    }
    Ok(p)
}

/// `layer.addRel(prim, name, targets, { custom, meta })` → its path.
pub fn add_rel(layer: &mut Value, prim: &str, name: &str, targets: Option<&Value>, opts: &Value) -> Result<String, UsdError> {
    let p = path::prop(prim, name);
    let mut f = Map::new();
    if truthy(opts.get("custom")) {
        f.insert("custom".to_string(), v("bool", json!(true)));
    }
    f.insert("variability".to_string(), v("variability", json!("uniform")));
    let items: Option<Vec<Value>> = match targets {
        None => Some(Vec::new()),
        Some(Value::Null) => None,
        Some(Value::Array(a)) => Some(a.clone()),
        Some(x) => Some(vec![x.clone()]),
    };
    if let Some(items) = items {
        f.insert("targetPaths".to_string(), v("listop:path", json!({ "explicit": true, "explicitItems": items })));
    }
    if let Some(meta) = opts.get("meta").and_then(Value::as_object) {
        for (k, val) in meta {
            f.insert(k.clone(), val.clone());
        }
    }
    if layer_spec(layer, &p).is_none() {
        append_name(layer, prim, "properties", name);
    }
    if let Some(specs) = layer.get_mut("specs").and_then(Value::as_object_mut) {
        specs.insert(p.clone(), json!({ "type": "relationship", "fields": Value::Object(f) }));
    }
    Ok(p)
}

/// `layer.addVariantSet(prim, setName, variantNames)` → `{ set, variants: { name: path } }`.
pub fn add_variant_set(layer: &mut Value, prim: &str, set_name: &str, variant_names: &[String]) -> Value {
    let sp = format!("{prim}{{{set_name}=}}");
    if let Some(specs) = layer.get_mut("specs").and_then(Value::as_object_mut) {
        specs.insert(sp.clone(), json!({ "type": "variantSet", "fields": { "variantChildren": v("tokens", json!(variant_names)) } }));
    }
    append_name(layer, prim, "variantSetChildren", set_name);
    let names = layer_field(layer, prim, "variantSetNames").cloned();
    let mut list: Vec<Value> = names
        .as_ref()
        .and_then(|n| n.get("v"))
        .and_then(|nv| nv.get("explicitItems").or_else(|| nv.get("prependedItems")))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !list.iter().any(|x| x.as_str() == Some(set_name)) {
        list.push(json!(set_name));
    }
    let explicit = names.as_ref().and_then(|n| n.get("v")).and_then(|nv| nv.get("explicit")).is_some_and(|e| truthy(Some(e)));
    let opts = if let Some(n) = names.as_ref().filter(|_| !explicit).and_then(|n| n.get("v")).and_then(Value::as_object) {
        let mut o = n.clone();
        o.insert("prependedItems".to_string(), Value::Array(list));
        Value::Object(o)
    } else {
        json!({ "explicit": true, "explicitItems": list })
    };
    let _ = layer_set(layer, prim, "variantSetNames", v("listop:string", opts));
    let mut variants = Map::new();
    for vn in variant_names {
        let vp = format!("{prim}{{{set_name}={vn}}}");
        if let Some(specs) = layer.get_mut("specs").and_then(Value::as_object_mut) {
            specs.insert(vp.clone(), json!({ "type": "variant", "fields": {} }));
        }
        variants.insert(vn.clone(), json!(vp));
    }
    json!({ "set": sp, "variants": Value::Object(variants) })
}

fn same(a: &Value, b: &Value) -> bool {
    a == b || stringify(a) == stringify(b)
}

fn arr_of(op: &Value, key: &str) -> Vec<Value> {
    op.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

/// Items of a list op as it applies to an empty list (what a single layer says).
pub fn list_op_items(op: Option<&Value>) -> Vec<Value> {
    let Some(op) = op.filter(|o| truthy(Some(*o))) else { return Vec::new() };
    if truthy(op.get("explicit")) {
        return arr_of(op, "explicitItems");
    }
    let mut out = arr_of(op, "prependedItems");
    out.extend(arr_of(op, "addedItems"));
    out.extend(arr_of(op, "appendedItems"));
    let del = arr_of(op, "deletedItems");
    if !del.is_empty() {
        out.retain(|x| !del.iter().any(|d| same(d, x)));
    }
    out
}

/// Apply a list op on top of a weaker list (prepend/append/delete/explicit).
pub fn apply_list_op(op: Option<&Value>, weaker: &[Value]) -> Vec<Value> {
    let Some(op) = op.filter(|o| truthy(Some(*o))) else { return weaker.to_vec() };
    if truthy(op.get("explicit")) {
        return arr_of(op, "explicitItems");
    }
    let del = arr_of(op, "deletedItems");
    let pre = arr_of(op, "prependedItems");
    let mut app = arr_of(op, "addedItems");
    app.extend(arr_of(op, "appendedItems"));
    let mut out: Vec<Value> = weaker.iter().filter(|x| !del.iter().any(|d| same(d, x))).cloned().collect();
    out.retain(|x| !pre.iter().any(|p| same(p, x)) && !app.iter().any(|a| same(a, x)));
    let mut r = pre;
    r.extend(out);
    r.extend(app);
    r
}

#[cfg(test)]
mod tests {

    /// Whole-valued numbers written as integers on both sides (the oracle JSON has `4`, serde_json writes `4.0`).
    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }
    fn nj<T: serde::Serialize>(v: &T) -> Value {
        norm(&serde_json::to_value(v).unwrap_or(Value::Null))
    }
    macro_rules! eqj {
         ($a:expr, $b:expr $(, $m:expr)?) => { std::assert_eq!(nj(&$a), nj(&$b) $(, $m)?) };
    }
    use super::*;
    use serde_json::json;

    #[test]
    fn sdf_types_paths_layer_oracle() {
        eqj!(type_by_name("float3").map(|t| (t.e, t.n, t.k)), Some((24, 3, "f32")));
        eqj!(type_by_name("matrix4d").map(|t| (t.e, t.n, t.mat)), Some((15, 16, Some(4))));
        eqj!(type_by_enum(1).map(|t| t.name), Some("bool"));
        eqj!(type_by_enum(56).map(|t| t.name), Some("timecode"));
        eqj!(types().as_object().map_or(0, Map::len), 32);
        eqj!(ENUM_KIND.len(), 29);
        eqj!(kind_of_enum(31), Some("dictionary"));
        eqj!(kind_of_enum(35), Some("listop:reference"));
        eqj!(kind_enum("duration"), Some(61));
        eqj!(roles_json().as_object().map_or(0, Map::len), 24);
        eqj!(role_base("color4d"), Some("double4"));
        let ti = type_info("point3f[]").unwrap_or(Value::Null);
        eqj!(ti["base"], json!("float3"));
        eqj!(ti["array"], json!(true));
        eqj!(ti["role"], json!("point3f"));
        eqj!(ti["def"]["e"], json!(24));
        eqj!(type_info("group").map(|v| v["base"].clone()), Some(json!("opaque")));
        eqj!(type_info("group").map(|v| v["def"].clone()), Some(Value::Null));
        eqj!(type_info("matrix4d").map(|v| v["def"]["mat"].clone()), Some(json!(4)));
        assert!(type_info("bad").is_none());
        eqj!(identifier("a"), "a");
        eqj!(identifier("a b"), "a_b");
        eqj!(identifier("1abc"), "_1abc");
        eqj!(identifier(""), "_");
        eqj!(identifier("a:b"), "a_b");
        eqj!(identifier("ü"), "_");
        eqj!(identifier("ü"), "_");
        eqj!((is_identifier("a"), is_property_name("a")), (true, true));
        eqj!((is_identifier("a b"), is_property_name("a b")), (false, false));
        eqj!((is_identifier("1abc"), is_property_name("1abc")), (false, false));
        eqj!((is_identifier(""), is_property_name("")), (false, false));
        eqj!(is_property_name("a:b"), true);
        let paths = [
            ("/", "", "", false, "/"),
            ("/World", "/", "World", false, "/World"),
            ("/World/Wall.ifc:class", "/World/Wall", "ifc:class", true, "/World/Wall.ifc:class"),
            ("/Set{shape=box}Cube", "/Set{shape=box}", "Cube", false, "/Set/Cube"),
            ("/Set{shape=}", "/Set", "{shape=}", false, "/Set"),
            ("/A/B.x", "/A/B", "x", true, "/A/B.x"),
            ("/A.variants", "/A", "variants", true, "/A.variants"),
            ("/A{v=s}B", "/A{v=s}", "B", false, "/A/B"),
            ("/A{v=s}.x", "/A{v=s}", "x", true, "/A.x"),
            ("/A.rels[/B]", "/A", "rels[/B]", true, "/A.rels[/B]"),
        ];
        for (p, par, nm, isp, sv) in paths {
            eqj!(path::parent(p), par, "parent {p}");
            eqj!(path::name(p), nm, "name {p}");
            eqj!(path::is_prop(p), isp, "isProp {p}");
            eqj!(path::strip_variants(p), sv, "strip {p}");
        }
        eqj!(path::child("/", "A"), "/A");
        eqj!(path::child("/World", "Cube"), "/World/Cube");
        eqj!(path::child("/A{v=s}", "B"), "/A{v=s}B");
        eqj!(path::child("/", "{v=s}"), "/{v=s}");
        eqj!(path::prop("/World/Cube", "size"), "/World/Cube.size");
        let abs = [
            ("../x", "/A/B/C", "/A/B/x"),
            ("x", "/A", "/A/x"),
            (".y", "/A", "/A.y"),
            ("..", "/A/B", "/A"),
            ("/abs", "/A", "/abs"),
            ("../../x", "/A/B", "/x"),
            ("", "/A", ""),
        ];
        for (r, a, want) in abs {
            eqj!(absolute_path(r, a), want, "abs {r} {a}");
        }
        let mut l = new_layer();
        assert!(layer_set_meta(&mut l, "metersPerUnit", v("double", json!(1))));
        assert!(layer_set_meta(&mut l, "upAxis", v("token", json!("Z"))));
        let w = add_prim(&mut l, "/", "World", &json!({ "typeName": "Xform", "specifier": "def" })).unwrap_or_default();
        eqj!(w, "/World");
        eqj!(add_prim(&mut l, "/", "bad name", &json!({})).err().map(|e| e.message), Some("not an identifier: bad name".to_string()));
        eqj!(add_prim(&mut l, "/", "World", &json!({})).err().map(|e| e.message), Some("already exists: /World".to_string()));
        let _ = add_prim(&mut l, "/World", "Cube", &json!({ "typeName": "Cube", "fields": { "customData": v("dictionary", json!({})) } }))
            .unwrap_or_default();
        let _ = add_attr(&mut l, "/World/Cube", "size", "double", Some(&v("double", json!(3))), &json!({ "uniform": true }));
        eqj!(
            add_attr(&mut l, "/World/Cube", "bad name", "double", None, &json!({})).err().map(|e| e.message),
            Some("not a property name: bad name".to_string())
        );
        let _ = add_attr(
            &mut l,
            "/World/Cube",
            "xformOpOrder",
            "token[]",
            Some(&v("token[]", json!(["xformOp:translate", "xformOp:scale"]))),
            &json!({}),
        );
        let _ = add_attr(&mut l, "/World/Cube", "xformOp:translate", "double3", Some(&v("double3", json!([1, 2, 3]))), &json!({}));
        let _ = add_attr(&mut l, "/World/Cube", "xformOp:scale", "double3", Some(&v("double3", json!([2, 2, 2]))), &json!({}));
        let _ = add_rel(&mut l, "/World/Cube", "proxy", None, &json!({ "custom": true }));
        let vs = add_variant_set(&mut l, "/World", "shape", &["box".to_string(), "sphere".to_string()]);
        eqj!(vs["set"], json!("/World{shape=}"));
        eqj!(vs["variants"]["box"], json!("/World{shape=box}"));
        eqj!(l["specs"]["/"]["fields"]["metersPerUnit"], v("double", json!(1)));
        eqj!(l["specs"]["/"]["fields"]["primChildren"], v("tokens", json!(["World"])));
        eqj!(l["specs"]["/World"]["fields"]["typeName"], v("token", json!("Xform")));
        eqj!(l["specs"]["/World"]["fields"]["primChildren"], v("tokens", json!(["Cube"])));
        eqj!(
            l["specs"]["/World/Cube"]["fields"]["properties"],
            v("tokens", json!(["size", "xformOpOrder", "xformOp:translate", "xformOp:scale", "proxy"]))
        );
        eqj!(l["specs"]["/World/Cube.size"]["fields"]["variability"], v("variability", json!("uniform")));
        eqj!(l["specs"]["/World/Cube.size"]["fields"]["default"], v("double", json!(3)));
        eqj!(l["specs"]["/World/Cube.proxy"]["type"], json!("relationship"));
        eqj!(l["specs"]["/World/Cube.proxy"]["fields"]["custom"], v("bool", json!(true)));
        eqj!(l["specs"]["/World"]["fields"]["variantSetNames"], v("listop:string", json!({"explicit": true, "explicitItems": ["shape"]})));
        eqj!(l["specs"]["/World"]["fields"]["variantSetChildren"], v("tokens", json!(["shape"])));
        eqj!(l["specs"]["/World{shape=box}"]["type"], json!("variant"));
        eqj!(children(&l, "/"), vec!["/World"]);
        eqj!(
            properties(&l, "/World/Cube"),
            vec![
                "/World/Cube.size",
                "/World/Cube.xformOpOrder",
                "/World/Cube.xformOp:translate",
                "/World/Cube.xformOp:scale",
                "/World/Cube.proxy"
            ]
        );
        eqj!(layer_meta(&l, "upAxis", Value::Null), json!("Z"));
        eqj!(field_or_null(&l, "/World/Cube", "typeName"), v("token", json!("Cube")));
        eqj!(layer_get(&l, "/World/Cube", "size", Value::Null), Value::Null);
        let ops = vec![
            json!(null),
            json!({ "explicit": true, "explicitItems": ["a", "b"] }),
            json!({ "explicit": false, "prependedItems": ["p"], "addedItems": ["a"], "appendedItems": ["q"], "deletedItems": ["b"] }),
            json!({ "prependedItems": ["a"], "appendedItems": ["b"] }),
            json!({ "explicitItems": ["z"] }),
        ];
        let items: Vec<Vec<Value>> = ops.iter().map(|o| list_op_items(Some(o))).collect();
        eqj!(items[0], Vec::<Value>::new());
        eqj!(items[1], vec![json!("a"), json!("b")]);
        eqj!(items[2], vec![json!("p"), json!("a"), json!("q")]);
        eqj!(items[3], vec![json!("a"), json!("b")]);
        eqj!(items[4], Vec::<Value>::new());
        eqj!(apply_list_op(Some(&ops[2]), &[json!("b"), json!("c"), json!("a")]), vec![json!("p"), json!("c"), json!("a"), json!("q")]);
        eqj!(apply_list_op(Some(&ops[1]), &[json!("x")]), vec![json!("a"), json!("b")]);
        eqj!(apply_list_op(Some(&ops[3]), &[json!("a"), json!("x")]), vec![json!("a"), json!("x"), json!("b")]);
        eqj!(apply_list_op(Some(&ops[4]), &[json!("a"), json!("b")]), vec![json!("a"), json!("b")]);
        eqj!(apply_list_op(None, &[json!("a")]), vec![json!("a")]);
    }
}
