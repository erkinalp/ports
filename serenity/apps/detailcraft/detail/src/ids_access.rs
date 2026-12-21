//! ids/access.js (cc-ids): what the IDS facets read from a model opened by cc-ifc, with the relationships the IDS
//! documentation defines — occurrence type, predefined types (USERDEFINED → ObjectType/ElementType/ProcessType; the
//! type's own value wins unless NOTDEFINED), property sets merged from the type and the occurrence, quantities,
//! predefined property sets, material and profile properties, classifications up the reference chain, materials of every
//! kind of set, the "part of" relations, and project units (values → SI).
//!
//! The source is abstracted (`IfcSource`) with the IfcFile surface the reference reads: type, params, attr, ofType,
//! inverse, schema and schemaName; cc-io-ifc's IfcFile adapts to it when the model is available.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::needless_range_loop,
    clippy::collapsible_if,
    clippy::cast_possible_truncation
)]

use crate::ifc_schema::Schema;
use serde_json::{Value, json};

/// The surface of an IFC file the IDS access reads (raw values as JSON: strings, numbers, `{ref}`, `{enum}`,
/// `{typed, value}`, arrays, `{derived: true}`).
pub trait IfcSource {
    fn schema(&self) -> Schema;
    fn schema_name(&self) -> Option<String> {
        None
    }
    fn ty(&self, id: i64) -> Option<String>;
    fn params(&self, id: i64) -> Vec<Value>;
    fn attr_raw(&self, id: i64, name: &str) -> Value;
    fn of_type(&self, up: &str, inherited: bool) -> Vec<i64>;
    fn inverse(&self, up: &str, attr: &str, id: i64) -> Vec<i64>;
    fn types_present(&self) -> Option<Vec<String>> {
        None
    }
}

const QUANTITY_MEASURE: [(&str, &str); 7] = [
    ("IFCQUANTITYLENGTH", "IFCLENGTHMEASURE"),
    ("IFCQUANTITYAREA", "IFCAREAMEASURE"),
    ("IFCQUANTITYVOLUME", "IFCVOLUMEMEASURE"),
    ("IFCQUANTITYCOUNT", "IFCCOUNTMEASURE"),
    ("IFCQUANTITYWEIGHT", "IFCMASSMEASURE"),
    ("IFCQUANTITYTIME", "IFCTIMEMEASURE"),
    ("IFCQUANTITYNUMBER", "IFCNUMERICMEASURE"),
];
const QUANTITY_VALUE: [(&str, &str); 7] = [
    ("IFCQUANTITYLENGTH", "LengthValue"),
    ("IFCQUANTITYAREA", "AreaValue"),
    ("IFCQUANTITYVOLUME", "VolumeValue"),
    ("IFCQUANTITYCOUNT", "CountValue"),
    ("IFCQUANTITYWEIGHT", "WeightValue"),
    ("IFCQUANTITYTIME", "TimeValue"),
    ("IFCQUANTITYNUMBER", "NumberValue"),
];
const UNITLESS: [&str; 13] = [
    "IFCRATIOMEASURE",
    "IFCNORMALISEDRATIOMEASURE",
    "IFCPOSITIVERATIOMEASURE",
    "IFCCOUNTMEASURE",
    "IFCNUMERICMEASURE",
    "IFCREAL",
    "IFCINTEGER",
    "IFCPHMEASURE",
    "IFCPARAMETERVALUE",
    "IFCCONTEXTDEPENDENTMEASURE",
    "IFCDESCRIPTIVEMEASURE",
    "IFCSOUNDPOWERLEVELMEASURE",
    "IFCSOUNDPRESSURELEVELMEASURE",
];
fn unit_of(up: &str) -> Option<&'static str> {
    Some(match up {
        "IFCPOSITIVELENGTHMEASURE" | "IFCNONNEGATIVELENGTHMEASURE" | "IFCLENGTHMEASURE" => "LENGTHUNIT",
        "IFCPLANEANGLEMEASURE" | "IFCPOSITIVEPLANEANGLEMEASURE" => "PLANEANGLEUNIT",
        "IFCAREAMEASURE" => "AREAUNIT",
        "IFCVOLUMEMEASURE" => "VOLUMEUNIT",
        "IFCMASSMEASURE" => "MASSUNIT",
        "IFCTIMEMEASURE" => "TIMEUNIT",
        "IFCTHERMODYNAMICTEMPERATUREMEASURE" => "THERMODYNAMICTEMPERATUREUNIT",
        "IFCELECTRICCURRENTMEASURE" => "ELECTRICCURRENTUNIT",
        "IFCAMOUNTOFSUBSTANCEMEASURE" => "AMOUNTOFSUBSTANCEUNIT",
        "IFCLUMINOUSINTENSITYMEASURE" => "LUMINOUSINTENSITYUNIT",
        "IFCSOLIDANGLEMEASURE" => "SOLIDANGLEUNIT",
        "IFCMODULUSOFELASTICITYMEASURE" => "MODULUSOFELASTICITYUNIT",
        "IFCSHEARMODULUSMEASURE" => "SHEARMODULUSUNIT",
        "IFCPLANARFORCEMEASURE" => "PLANARFORCEUNIT",
        "IFCSOUNDPRESSUREMEASURE" => "SOUNDPRESSUREUNIT",
        "IFCSOUNDPOWERMEASURE" => "SOUNDPOWERUNIT",
        _ => return None,
    })
}
fn prefix_of(p: &str) -> f64 {
    match p {
        "EXA" => 1e18,
        "PETA" => 1e15,
        "TERA" => 1e12,
        "GIGA" => 1e9,
        "MEGA" => 1e6,
        "KILO" => 1e3,
        "HECTO" => 1e2,
        "DECA" => 1e1,
        "DECI" => 1e-1,
        "CENTI" => 1e-2,
        "MILLI" => 1e-3,
        "MICRO" => 1e-6,
        "NANO" => 1e-9,
        "PICO" => 1e-12,
        "FEMTO" => 1e-15,
        "ATTO" => 1e-18,
        _ => 1.0,
    }
}
fn power_of(name: &str) -> f64 {
    match name {
        "SQUARE_METRE" => 2.0,
        "CUBIC_METRE" => 3.0,
        _ => 1.0,
    }
}

fn is_ref(v: &Value) -> Option<i64> {
    v.as_object()?.get("ref").and_then(|r| r.as_i64())
}
fn refs(v: &Value) -> Vec<i64> {
    if let Some(a) = v.as_array() {
        return a.iter().flat_map(refs).collect();
    }
    if let Some(r) = is_ref(v) {
        return vec![r];
    }
    if let Some(o) = v.as_object() {
        if o.get("typed").is_some() {
            return refs(o.get("value").unwrap_or(&Value::Null));
        }
    }
    Vec::new()
}
fn raw_enum(v: &Value) -> Option<String> {
    v.as_object()?.get("enum").and_then(Value::as_str).map(ToString::to_string)
}
fn raw_typed(v: &Value) -> bool {
    v.as_object().is_some_and(|o| o.contains_key("typed"))
}
fn raw_enum_any(v: &Value) -> Option<Value> {
    v.as_object()?.get("enum").cloned()
}
fn js_number(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) }
        }
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}
fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { format!("{f}") }
        }
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        _ => String::new(),
    }
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn num_json(x: f64) -> Value {
    if x.is_finite() { if x.fract() == 0.0 && x.abs() < 1e15 { json!(x as i64) } else { json!(x) } } else { Value::Null }
}

/// The parsed attribute code of a schema attribute (as values.js `at`).
#[derive(Clone, Debug)]
pub struct At {
    pub agg: i64,
    pub base: String,
    pub tname: Option<String>,
}
fn at_from(t: &Value) -> At {
    At {
        agg: t.get("agg").and_then(Value::as_i64).unwrap_or(0),
        base: t.get("base").and_then(Value::as_str).unwrap_or("").to_string(),
        tname: t.get("tname").and_then(Value::as_str).map(ToString::to_string),
    }
}

/// A property or quantity: name, kind, values, unit reference and bounds.
#[derive(Clone, Debug)]
pub struct Prop {
    pub name: String,
    pub kind: String,
    pub values: Vec<Value>,
    pub unit_ref: Option<i64>,
    pub bounds: Option<Value>,
}
impl Prop {
    pub fn to_json(&self) -> Value {
        let mut m = serde_json::Map::new();
        m.insert("name".into(), json!(self.name));
        m.insert("kind".into(), json!(self.kind));
        m.insert("values".into(), json!(self.values));
        m.insert(
            "unitRef".into(),
            match self.unit_ref {
                Some(u) => json!(u),
                None => Value::Null,
            },
        );
        if let Some(b) = &self.bounds {
            m.insert("bounds".into(), b.clone());
        }
        Value::Object(m)
    }
}
/// A property set / quantity set / predefined set read from a line.
#[derive(Clone, Debug)]
pub struct Pset {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub props: Vec<(String, Prop)>,
}
/// A unit conversion: value_SI = (value + offset) · factor + add.
#[derive(Clone, Copy, Debug)]
pub struct Conv {
    pub factor: f64,
    pub offset: f64,
    pub add: f64,
}

/// The access model over an IFC source.
pub struct Model<'a> {
    pub f: &'a dyn IfcSource,
    pub s: Schema,
    pub schema_name: String,
}
impl<'a> Model<'a> {
    pub fn new(f: &'a dyn IfcSource) -> Self {
        let s = f.schema();
        let schema_name = f.schema_name().unwrap_or_else(|| s.name());
        Model { f, s, schema_name }
    }
    pub fn type_of(&self, id: i64) -> Option<String> {
        self.f.ty(id)
    }
    pub fn is_a(&self, id: i64, up: &str) -> bool {
        self.f.ty(id).map(|t| self.s.is_a(&t, up)).unwrap_or(false)
    }
    pub fn has(&self, up: &str) -> bool {
        self.s.has(up)
    }
    pub fn attr(&self, id: i64, name: &str) -> Value {
        self.f.attr_raw(id, name)
    }
    /// The lines of one relation class pointing at `id` through one attribute.
    pub fn rels(&self, up: &str, attr_name: &str, id: i64) -> Vec<i64> {
        if !self.s.has(up) {
            return Vec::new();
        }
        self.f.inverse(up, attr_name, id)
    }

    // ---- values ----

    /// A raw STEP value → a values.js value (`at` = parsed attribute type when known).
    pub fn value(&self, raw: &Value, at: Option<&At>) -> Value {
        if raw.is_null() {
            return Value::Null;
        }
        if raw.as_object().is_some_and(|o| o.get("derived").is_some_and(truthy)) {
            return json!({ "kind": "derived", "v": null });
        }
        if raw.is_array() {
            let at2 = match at {
                Some(a) if a.agg > 1 => Some(At { agg: a.agg - 1, ..a.clone() }),
                Some(a) if a.agg == 1 => Some(At { agg: 0, ..a.clone() }),
                _ => None,
            };
            let vals: Vec<Value> =
                raw.as_array().into_iter().flatten().map(|x| self.value(x, at2.as_ref())).filter(|v| !v.is_null()).collect();
            return json!({ "kind": "list", "v": vals });
        }
        if let Some(r) = is_ref(raw) {
            return json!({ "kind": "ref", "v": r });
        }
        if raw_typed(raw) {
            let up = raw.get("typed").and_then(Value::as_str).unwrap_or("").to_uppercase();
            let inner = raw.get("value").cloned().unwrap_or(Value::Null);
            if at.is_some_and(|a| a.base == "S") {
                let t = self.typed(&up, &inner);
                return json!({ "kind": "select", "v": t.get("v").cloned().unwrap_or(Value::Null), "type": up, "inner": t });
            }
            return self.typed(&up, &inner);
        }
        if let Some(ev) = raw_enum_any(raw) {
            let base = at.map(|a| a.base.as_str()).unwrap_or("e");
            let tname = at.and_then(|a| a.tname.clone());
            if base == "b" {
                return json!({ "kind": "boolean", "v": ev == json!("T"), "type": tname.unwrap_or_else(|| "IFCBOOLEAN".to_string()) });
            }
            if base == "l" {
                let v = if ev == json!("U") { json!("unknown") } else { json!(ev == json!("T")) };
                return json!({ "kind": "logical", "v": v, "type": tname.unwrap_or_else(|| "IFCLOGICAL".to_string()) });
            }
            if (ev == json!("T") || ev == json!("F")) && at.is_none() {
                return json!({ "kind": "boolean", "v": ev == json!("T") });
            }
            return json!({ "kind": "enum", "v": ev, "type": match tname {
                Some(t) => json!(t),
                None => Value::Null,
            } });
        }
        if let Some(b) = raw.as_object().and_then(|o| o.get("bin")) {
            return json!({ "kind": "binary", "v": b });
        }
        if let Some(s) = raw.as_str() {
            return json!({ "kind": "string", "v": s, "type": match at.and_then(|a| a.tname.clone()) {
                Some(t) => json!(t),
                None => Value::Null,
            } });
        }
        if raw.is_number() {
            let kind = if at.is_some_and(|a| a.base == "i") { "integer" } else { "real" };
            return json!({ "kind": kind, "v": raw, "type": match at.and_then(|a| a.tname.clone()) {
                Some(t) => json!(t),
                None => Value::Null,
            } });
        }
        Value::Null
    }
    /// A value written with its defined type, `IFCLABEL('x')` → `{ kind, v, type }`.
    pub fn typed(&self, up: &str, inner: &Value) -> Value {
        let code0 = self.s.type_code(up).unwrap_or_default();
        let agg = code0.starts_with('[');
        let code = code0.trim_start_matches('[').to_string();
        if agg || inner.is_array() {
            let list: Vec<Value> = if let Some(a) = inner.as_array() { a.clone() } else { vec![inner.clone()] };
            let vals: Vec<Value> = list.iter().map(|x| self.value(x, None)).filter(|v| !v.is_null()).collect();
            return json!({ "kind": "list", "v": vals, "type": up });
        }
        match code.as_str() {
            "s" => {
                let s = if let Some(x) = inner.as_str() {
                    x.to_string()
                } else if inner.is_null() {
                    String::new()
                } else {
                    js_str(inner)
                };
                json!({ "kind": "string", "v": s, "type": up })
            }
            "r" | "n" => json!({ "kind": "real", "v": num_json(js_number(inner)), "type": up }),
            "i" => json!({ "kind": "integer", "v": num_json(js_number(inner)), "type": up }),
            "b" => {
                let v = inner.as_object().and_then(|o| o.get("enum")).is_some_and(|e| e == &json!("T"));
                json!({ "kind": "boolean", "v": v, "type": up })
            }
            "l" => {
                let v = match inner.as_object().and_then(|o| o.get("enum")) {
                    Some(e) if e == &json!("U") => json!("unknown"),
                    Some(e) => json!(e == &json!("T")),
                    None => json!(false),
                };
                json!({ "kind": "logical", "v": v, "type": up })
            }
            "e" => {
                let v = match inner.as_object().and_then(|o| o.get("enum")) {
                    Some(e) => e.clone(),
                    None => json!(js_str(inner)),
                };
                json!({ "kind": "enum", "v": v, "type": up })
            }
            _ => {
                if let Some(s) = inner.as_str() {
                    return json!({ "kind": "string", "v": s, "type": up });
                }
                if inner.is_number() {
                    return json!({ "kind": "real", "v": inner, "type": up });
                }
                if let Some(e) = inner.as_object().and_then(|o| o.get("enum")) {
                    return json!({ "kind": "enum", "v": e, "type": up });
                }
                json!({ "kind": "other", "v": null, "type": up })
            }
        }
    }
    /// "Has a value" in IDS terms.
    pub fn present(val: &Value) -> bool {
        let Some(kind) = val.get("kind").and_then(Value::as_str) else { return false };
        match kind {
            "derived" => false,
            "string" => val.get("v").and_then(Value::as_str).map(|s| !s.is_empty()).unwrap_or(false),
            "list" => val.get("v").and_then(Value::as_array).is_some_and(|a| !a.is_empty()),
            "logical" => val.get("v").and_then(Value::as_str) != Some("unknown"),
            "other" => false,
            _ => true,
        }
    }
    /// An explicit attribute's value: None when the entity has no such attribute (`undefined`), Some(null) when unset.
    pub fn attr_value(&self, id: i64, name: &str) -> Option<Value> {
        let t = self.f.ty(id)?;
        let e = self.s.entity(&t)?;
        let k = e.index_of(name)?;
        let ps = self.f.params(id);
        let raw = ps.get(k).cloned().unwrap_or(Value::Null);
        Some(self.value(&raw, Some(&at_from(&e.attrs[k].t))))
    }
    pub fn attr_names(&self, id: i64) -> Vec<String> {
        self.f.ty(id).and_then(|t| self.s.entity(&t)).map(|e| e.attrs.iter().map(|a| a.name.clone()).collect()).unwrap_or_default()
    }
    pub fn str(&self, id: i64, name: &str) -> Option<String> {
        let v = self.attr(id, name);
        if let Some(s) = v.as_str() {
            return Some(s.to_string());
        }
        if let Some(o) = v.as_object() {
            if o.get("typed").is_some() {
                if let Some(s) = o.get("value").and_then(Value::as_str) {
                    return Some(s.to_string());
                }
            }
        }
        None
    }

    // ---- types and predefined types ----

    /// The type object an occurrence is defined by (IfcRelDefinesByType), or None.
    pub fn type_of_obj(&self, id: i64) -> Option<i64> {
        for r in self.rels("IFCRELDEFINESBYTYPE", "RelatedObjects", id) {
            let x = self.attr(r, "RelatingType");
            if let Some(t) = is_ref(&x) {
                return Some(t);
            }
        }
        None
    }
    /// The predefined type `{ value, user }` or null: the type's own wins unless NOTDEFINED.
    pub fn predefined(&self, id: i64) -> Value {
        let own = |x: i64| -> Option<(String, Option<String>)> {
            let v = self.attr(x, "PredefinedType");
            let value = raw_enum(&v)?;
            if value.is_empty() {
                return None;
            }
            let mut user = None;
            if value == "USERDEFINED" {
                for n in ["ElementType", "ProcessType", "ResourceType", "ObjectType"] {
                    if let Some(s) = self.str(x, n) {
                        if !s.is_empty() {
                            user = Some(s);
                            break;
                        }
                    }
                }
            }
            Some((value, user))
        };
        let mut res: Option<(String, Option<String>)> = None;
        if let Some(t) = self.type_of_obj(id) {
            if let Some(tp) = own(t) {
                if tp.0 != "NOTDEFINED" {
                    res = Some(tp);
                }
            }
        }
        if res.is_none() {
            res = own(id);
        }
        match res {
            Some((value, user)) => json!({ "value": value, "user": user }),
            None => Value::Null,
        }
    }
    /// The class an IFC2X3 occurrence stands for through its type.
    pub fn occurrence_class_from_type(&self, id: i64) -> Option<String> {
        let t = self.type_of_obj(id)?;
        let tn = self.f.ty(t).unwrap_or_default();
        let a = tn.strip_suffix("TYPE").unwrap_or(&tn).to_string();
        Some(a.strip_suffix("STYLE").unwrap_or(&a).to_string())
    }

    // ---- property sets ----

    fn add_pset(out: &mut Vec<(String, Pset)>, p: Pset) {
        if let Some(e) = out.iter_mut().find(|(n, _)| *n == p.name) {
            for (k, v) in p.props {
                if let Some(ep) = e.1.props.iter_mut().find(|(pk, _)| *pk == k) {
                    ep.1 = v;
                } else {
                    e.1.props.push((k, v));
                }
            }
        } else {
            out.push((p.name.clone(), p));
        }
    }
    /// The property/quantity sets of an object: the type's first, then the occurrence's own, property by property.
    pub fn psets(&self, id: i64) -> Vec<(String, Pset)> {
        let mut out: Vec<(String, Pset)> = Vec::new();
        let is_type = self.is_a(id, "IFCTYPEOBJECT");
        let t = if is_type { None } else { self.type_of_obj(id) };
        if is_type || t.is_some() {
            let src = if is_type { id } else { t.unwrap_or(id) };
            for r in refs(&self.attr(src, "HasPropertySets")) {
                if let Some(p) = self.read_pset(r) {
                    Self::add_pset(&mut out, p);
                }
            }
        }
        for rel in self.rels("IFCRELDEFINESBYPROPERTIES", "RelatedObjects", id) {
            for r in refs(&self.attr(rel, "RelatingPropertyDefinition")) {
                if let Some(p) = self.read_pset(r) {
                    Self::add_pset(&mut out, p);
                }
            }
        }
        if self.is_a(id, "IFCMATERIALDEFINITION") || self.is_a(id, "IFCMATERIAL") {
            for mp in self.rels("IFCMATERIALPROPERTIES", "Material", id) {
                if let Some(p) = self.read_pset(mp) {
                    Self::add_pset(&mut out, p);
                }
            }
        }
        if self.is_a(id, "IFCPROFILEDEF") {
            for pp in self.rels("IFCPROFILEPROPERTIES", "ProfileDefinition", id) {
                if let Some(p) = self.read_pset(pp) {
                    Self::add_pset(&mut out, p);
                }
            }
        }
        out
    }
    /// One property set line → `{ id, name, kind, props }` or None.
    pub fn read_pset(&self, pset_id: i64) -> Option<Pset> {
        let t = self.f.ty(pset_id)?;
        let name = self.str(pset_id, "Name").unwrap_or_default();
        let mut props: Vec<(String, Prop)> = Vec::new();
        let add = |props: &mut Vec<(String, Prop)>, r: i64| {
            if let Some(p) = self.read_prop(r) {
                if let Some(e) = props.iter_mut().find(|(n, _)| *n == p.name) {
                    *e = (p.name.clone(), p);
                } else {
                    props.push((p.name.clone(), p));
                }
            }
        };
        if self.s.is_a(&t, "IFCPROPERTYSET") {
            for r in refs(&self.attr(pset_id, "HasProperties")) {
                add(&mut props, r);
            }
            return Some(Pset { id: pset_id, name, kind: "pset".to_string(), props });
        }
        if self.s.is_a(&t, "IFCELEMENTQUANTITY") {
            for r in refs(&self.attr(pset_id, "Quantities")) {
                add(&mut props, r);
            }
            return Some(Pset { id: pset_id, name, kind: "qto".to_string(), props });
        }
        if self.s.is_a(&t, "IFCMATERIALPROPERTIES") || self.s.is_a(&t, "IFCPROFILEPROPERTIES") || self.s.is_a(&t, "IFCEXTENDEDPROPERTIES") {
            let list = if self.s.entity(&t).map(|e| e.index_of("Properties").is_some()).unwrap_or(false) {
                Some(self.attr(pset_id, "Properties"))
            } else if self.s.entity(&t).map(|e| e.index_of("ExtendedProperties").is_some()).unwrap_or(false) {
                Some(self.attr(pset_id, "ExtendedProperties"))
            } else {
                None
            };
            let list = list?;
            for r in refs(&list) {
                add(&mut props, r);
            }
            return Some(Pset { id: pset_id, name, kind: "material".to_string(), props });
        }
        if self.s.is_a(&t, "IFCPROPERTYSETDEFINITION") {
            let e = self.s.entity(&t)?;
            let ps = self.f.params(pset_id);
            for (k, a) in e.attrs.iter().enumerate() {
                if k < 4 || a.t.get("base").and_then(Value::as_str) == Some("E") {
                    continue;
                }
                let raw = ps.get(k).cloned().unwrap_or(Value::Null);
                let val = self.value(&raw, Some(&at_from(&a.t)));
                let values = if val.is_null() { vec![] } else { vec![val] };
                props.push((
                    a.name.clone(),
                    Prop { name: a.name.clone(), kind: "predefined".to_string(), values, unit_ref: None, bounds: None },
                ));
            }
            return Some(Pset { id: pset_id, name, kind: "predefined".to_string(), props });
        }
        None
    }
    /// One property / quantity line → `{ name, kind, values, unitRef, bounds? }`.
    pub fn read_prop(&self, pid: i64) -> Option<Prop> {
        let t = self.f.ty(pid)?;
        let name = self.str(pid, "Name").unwrap_or_default();
        let v = |raw: Value| self.value(&raw, None);
        let unit = |n: &str| is_ref(&self.attr(pid, n));
        let mk = |kind: &str, values: Vec<Value>, unit_ref: Option<i64>, bounds: Option<Value>| Prop {
            name: name.clone(),
            kind: kind.to_string(),
            values,
            unit_ref,
            bounds,
        };
        match t.as_str() {
            "IFCPROPERTYSINGLEVALUE" => {
                let x = v(self.attr(pid, "NominalValue"));
                let vals = if x.is_null() { vec![] } else { vec![x] };
                Some(mk("single", vals, unit("Unit"), None))
            }
            "IFCPROPERTYENUMERATEDVALUE" => {
                let x = v(self.attr(pid, "EnumerationValues"));
                let vals = if x.get("kind").and_then(Value::as_str) == Some("list") {
                    x.get("v").and_then(Value::as_array).cloned().unwrap_or_default()
                } else if x.is_null() {
                    vec![]
                } else {
                    vec![x]
                };
                Some(mk("enumerated", vals, None, None))
            }
            "IFCPROPERTYLISTVALUE" => {
                let x = v(self.attr(pid, "ListValues"));
                let vals = if x.get("kind").and_then(Value::as_str) == Some("list") {
                    x.get("v").and_then(Value::as_array).cloned().unwrap_or_default()
                } else if x.is_null() {
                    vec![]
                } else {
                    vec![x]
                };
                Some(mk("list", vals, unit("Unit"), None))
            }
            "IFCPROPERTYBOUNDEDVALUE" => {
                let up = v(self.attr(pid, "UpperBoundValue"));
                let lo = v(self.attr(pid, "LowerBoundValue"));
                let sp = v(self.attr(pid, "SetPointValue"));
                let vals: Vec<Value> = [up.clone(), lo.clone(), sp.clone()].into_iter().filter(|x| truthy(x)).collect();
                let bounds = json!({ "upper": up, "lower": lo, "set": sp });
                Some(mk("bounded", vals, unit("Unit"), Some(bounds)))
            }
            "IFCPROPERTYTABLEVALUE" => {
                let a = v(self.attr(pid, "DefiningValues"));
                let b = v(self.attr(pid, "DefinedValues"));
                let du = unit("DefiningUnit");
                let eu = unit("DefinedUnit");
                let tag = |x: &Value, u: Option<i64>| -> Vec<Value> {
                    let list: Vec<Value> = if x.get("kind").and_then(Value::as_str) == Some("list") {
                        x.get("v").and_then(Value::as_array).cloned().unwrap_or_default()
                    } else if x.is_null() {
                        vec![]
                    } else {
                        vec![x.clone()]
                    };
                    list.into_iter()
                        .map(|y| {
                            let mut o = y.as_object().cloned().unwrap_or_default();
                            o.insert(
                                "unitRef".into(),
                                match u {
                                    Some(id) => json!(id),
                                    None => Value::Null,
                                },
                            );
                            Value::Object(o)
                        })
                        .collect()
                };
                let mut vals = tag(&a, du);
                vals.extend(tag(&b, eu));
                Some(mk("table", vals, None, None))
            }
            "IFCPROPERTYREFERENCEVALUE" => Some(mk("reference", vec![], None, None)),
            _ => {
                if let Some((_, value_attr)) = QUANTITY_VALUE.iter().find(|(k, _)| *k == t) {
                    let measure = QUANTITY_MEASURE.iter().find(|(k, _)| *k == t).map(|(_, m)| *m).unwrap_or("");
                    let raw = self.attr(pid, value_attr);
                    let x = if raw.is_null() {
                        Value::Null
                    } else {
                        let inner = if raw_typed(&raw) { raw.get("value").cloned().unwrap_or(Value::Null) } else { raw.clone() };
                        let kind = if measure == "IFCCOUNTMEASURE" && self.s.type_code("IFCCOUNTMEASURE").as_deref() == Some("i") {
                            "integer"
                        } else {
                            "real"
                        };
                        json!({ "kind": kind, "v": num_json(js_number(&inner)), "type": measure })
                    };
                    let vals = if x.is_null() { vec![] } else { vec![x] };
                    return Some(mk("quantity", vals, unit("Unit"), None));
                }
                if self.s.is_a(&t, "IFCCOMPLEXPROPERTY") || self.s.is_a(&t, "IFCPHYSICALCOMPLEXQUANTITY") {
                    return Some(mk("complex", vec![], None, None));
                }
                Some(mk("other", vec![], None, None))
            }
        }
    }

    // ---- units ----

    /// A number of measure `type` in the file's units (or the property's own unit) → the SI unit IDS compares in.
    pub fn to_si(&self, x: f64, type_name: Option<&str>, unit_ref: Option<i64>) -> f64 {
        let up = type_name.unwrap_or("").to_uppercase();
        if up.is_empty() || UNITLESS.contains(&up.as_str()) || !x.is_finite() {
            return x;
        }
        let mut conv = unit_ref.and_then(|ur| self.unit_factor(ur, 0));
        if conv.is_none() {
            let ut = unit_of(&up)
                .map(ToString::to_string)
                .unwrap_or_else(|| if up.ends_with("MEASURE") { format!("{}UNIT", &up[..up.len() - 7]) } else { String::new() });
            let key = ut.strip_prefix("IFC").unwrap_or(&ut);
            conv = self.project_units().into_iter().find(|(k, _)| k == key).map(|(_, c)| c);
        }
        match conv {
            Some(c) => (x + c.offset) * c.factor + c.add,
            None => x,
        }
    }
    /// The project's units: unit type → conversion, from IfcProject.UnitsInContext.
    pub fn project_units(&self) -> Vec<(String, Conv)> {
        let mut m: Vec<(String, Conv)> = Vec::new();
        let projects: Vec<i64> = if self.has("IFCPROJECT") { self.f.of_type("IFCPROJECT", true) } else { Vec::new() };
        for p in projects {
            let ua = self.attr(p, "UnitsInContext");
            let Some(ua) = is_ref(&ua) else { continue };
            for u in refs(&self.attr(ua, "Units")) {
                let ut = self.attr(u, "UnitType");
                let key = raw_enum(&ut);
                let Some(key) = key else { continue };
                if key.is_empty() || key == "USERDEFINED" {
                    continue;
                }
                if let Some(c) = self.unit_factor(u, 0) {
                    if !m.iter().any(|(k, _)| *k == key) {
                        m.push((key, c));
                    }
                }
            }
            break;
        }
        m
    }
    /// One unit line → `{ factor, offset, add }`; None when it cannot be worked out.
    pub fn unit_factor(&self, u: i64, depth: usize) -> Option<Conv> {
        if depth > 8 {
            return None;
        }
        let t = self.f.ty(u)?;
        if t == "IFCSIUNIT" {
            let pre = raw_enum(&self.attr(u, "Prefix"));
            let nm = raw_enum(&self.attr(u, "Name")).unwrap_or_default();
            let p = pre.map(|x| prefix_of(&x)).unwrap_or(1.0);
            let factor = p.powf(power_of(&nm)) * if nm == "GRAM" { 1e-3 } else { 1.0 };
            return Some(Conv { factor, offset: 0.0, add: if nm == "DEGREE_CELSIUS" { 273.15 } else { 0.0 } });
        }
        if self.s.is_a(&t, "IFCCONVERSIONBASEDUNIT") {
            let mw = is_ref(&self.attr(u, "ConversionFactor"))?;
            let vc = self.attr(mw, "ValueComponent");
            let uc = self.attr(mw, "UnitComponent");
            let k = js_number(if raw_typed(&vc) { vc.get("value").unwrap_or(&Value::Null) } else { &vc });
            let base =
                if let Some(ucr) = is_ref(&uc) { self.unit_factor(ucr, depth + 1)? } else { Conv { factor: 1.0, offset: 0.0, add: 0.0 } };
            if !k.is_finite() {
                return None;
            }
            let off = if t == "IFCCONVERSIONBASEDUNITWITHOFFSET" {
                let x = js_number(&self.attr(u, "ConversionOffset"));
                if x.is_finite() { x } else { 0.0 }
            } else {
                0.0
            };
            return Some(Conv { factor: k * base.factor, offset: -off, add: base.add + base.offset * base.factor });
        }
        if t == "IFCDERIVEDUNIT" {
            let mut f = 1.0f64;
            for el in refs(&self.attr(u, "Elements")) {
                let nu = self.attr(el, "Unit");
                let ex = js_number(&self.attr(el, "Exponent"));
                let c = is_ref(&nu).and_then(|n| self.unit_factor(n, depth + 1));
                let Some(c) = c else { return None };
                if !ex.is_finite() {
                    return None;
                }
                f *= c.factor.powf(ex);
            }
            return Some(Conv { factor: f, offset: 0.0, add: 0.0 });
        }
        None
    }

    // ---- classifications ----

    /// `[{ system, values }]` of one object: the occurrence's own replacing its type's per system.
    pub fn classifications(&self, id: i64) -> Vec<Value> {
        let mut own = self.own_classifications(id);
        let t = if self.is_a(id, "IFCTYPEOBJECT") { None } else { self.type_of_obj(id) };
        if let Some(t) = t {
            let systems: Vec<Option<String>> =
                own.iter().map(|c| c.get("system").and_then(Value::as_str).map(ToString::to_string)).collect();
            for c in self.own_classifications(t) {
                let sys = c.get("system").and_then(Value::as_str).map(ToString::to_string);
                if !systems.iter().any(|s| *s == sys) {
                    own.push(c);
                }
            }
        }
        own
    }
    pub fn own_classifications(&self, id: i64) -> Vec<Value> {
        let mut leaves: Vec<i64> = Vec::new();
        for rel in self.rels("IFCRELASSOCIATESCLASSIFICATION", "RelatedObjects", id) {
            for r in refs(&self.attr(rel, "RelatingClassification")) {
                leaves.push(r);
            }
        }
        for rel in self.rels("IFCEXTERNALREFERENCERELATIONSHIP", "RelatedResourceObjects", id) {
            for r in refs(&self.attr(rel, "RelatingReference")) {
                leaves.push(r);
            }
        }
        let mut out: Vec<Value> = Vec::new();
        for leaf in leaves {
            let Some(t) = self.f.ty(leaf) else { continue };
            if t == "IFCCLASSIFICATION" {
                if let Some(name) = self.str(leaf, "Name") {
                    out.push(json!({ "system": name, "values": [name] }));
                }
                continue;
            }
            if !self.s.is_a(&t, "IFCCLASSIFICATIONREFERENCE") {
                continue;
            }
            let mut values: Vec<String> = Vec::new();
            let mut system: Option<String> = None;
            let mut at: Option<i64> = Some(leaf);
            let mut guard = 0;
            while let Some(a) = at {
                if guard >= 64 {
                    break;
                }
                guard += 1;
                let tt = self.f.ty(a);
                match tt.as_deref() {
                    Some("IFCCLASSIFICATION") => {
                        system = self.str(a, "Name");
                        break;
                    }
                    Some(tt) if self.s.is_a(tt, "IFCCLASSIFICATIONREFERENCE") => {
                        let code = self.str(a, "Identification").or_else(|| self.str(a, "ItemReference"));
                        if let Some(c) = code {
                            values.push(c);
                        }
                        let src = self.attr(a, "ReferencedSource");
                        at = is_ref(&src);
                    }
                    _ => break,
                }
            }
            out.push(json!({ "system": system, "values": values }));
        }
        out
    }

    // ---- materials ----

    fn read_materials(&self, x: i64) -> Option<Value> {
        let rel = self.rels("IFCRELASSOCIATESMATERIAL", "RelatedObjects", x);
        if rel.is_empty() {
            return None;
        }
        let mut names: Vec<String> = Vec::new();
        let mut seen: Vec<i64> = Vec::new();
        for r in rel {
            for m in refs(&self.attr(r, "RelatingMaterial")) {
                walk_material(self, m, 0, &mut names, &mut seen);
            }
        }
        Some(json!({ "has": true, "names": names }))
    }
    /// `{ has, names }`: the occurrence's own materials, else its type's.
    pub fn materials(&self, id: i64) -> Value {
        let mut out = self.read_materials(id);
        if out.is_none() {
            let t = if self.is_a(id, "IFCTYPEOBJECT") { None } else { self.type_of_obj(id) };
            out = t.and_then(|t| self.read_materials(t));
        }
        out.unwrap_or_else(|| json!({ "has": false, "names": [] }))
    }

    // ---- part of ----

    fn parent_one(&self, id: i64, up: &str, attr_name: &str, whole: &str) -> Option<i64> {
        for r in self.rels(up, attr_name, id) {
            let w = self.attr(r, whole);
            if let Some(w) = is_ref(&w) {
                return Some(w);
            }
        }
        None
    }
    /// The whole an object is part of through one relation (or any of them when empty), or None.
    pub fn parent(&self, id: i64, relation: &str) -> Option<i64> {
        match relation {
            "IFCRELAGGREGATES" => self.parent_one(id, "IFCRELAGGREGATES", "RelatedObjects", "RelatingObject"),
            "IFCRELNESTS" => self.parent_one(id, "IFCRELNESTS", "RelatedObjects", "RelatingObject"),
            "IFCRELCONTAINEDINSPATIALSTRUCTURE" => {
                self.parent_one(id, "IFCRELCONTAINEDINSPATIALSTRUCTURE", "RelatedElements", "RelatingStructure")
            }
            "IFCRELASSIGNSTOGROUP" => self.parent_one(id, "IFCRELASSIGNSTOGROUP", "RelatedObjects", "RelatingGroup"),
            "IFCRELVOIDSELEMENT IFCRELFILLSELEMENT" => {
                if self.is_a(id, "IFCOPENINGELEMENT") {
                    return self.parent_one(id, "IFCRELVOIDSELEMENT", "RelatedOpeningElement", "RelatingBuildingElement");
                }
                let opening = self.parent_one(id, "IFCRELFILLSELEMENT", "RelatedBuildingElement", "RelatingOpeningElement")?;
                for r in self.rels("IFCRELVOIDSELEMENT", "RelatedOpeningElement", opening) {
                    let w = self.attr(r, "RelatingBuildingElement");
                    if let Some(w) = is_ref(&w) {
                        return Some(w);
                    }
                }
                None
            }
            _ => self
                .parent(id, "IFCRELAGGREGATES")
                .or_else(|| self.parent(id, "IFCRELNESTS"))
                .or_else(|| self.parent(id, "IFCRELCONTAINEDINSPATIALSTRUCTURE"))
                .or_else(|| self.parent(id, "IFCRELVOIDSELEMENT IFCRELFILLSELEMENT"))
                .or_else(|| self.parent(id, "IFCRELASSIGNSTOGROUP")),
        }
    }
    /// GlobalId, Name and class of a line (for the report).
    pub fn label(&self, id: i64) -> Value {
        let ty = self.f.ty(id).unwrap_or_default();
        let cls = if ty.is_empty() { ty.clone() } else { self.s.pretty(&ty).unwrap_or_else(|| ty.clone()) };
        json!({
            "guid": self.str(id, "GlobalId").unwrap_or_default(),
            "name": self.str(id, "Name").unwrap_or_default(),
            "type": ty, "cls": cls
        })
    }
}

fn push_material_name(m: &Model<'_>, x: i64, n: &str, names: &mut Vec<String>) {
    if let Some(s) = m.str(x, n) {
        if !s.is_empty() {
            names.push(s);
        }
    }
}
fn sub_materials(m: &Model<'_>, x: i64, n: &str, depth: usize, names: &mut Vec<String>, seen: &mut Vec<i64>) {
    for r in refs(&m.attr(x, n)) {
        walk_material(m, r, depth + 1, names, seen);
    }
}
fn walk_material(m: &Model<'_>, x: i64, depth: usize, names: &mut Vec<String>, seen: &mut Vec<i64>) {
    if depth > 8 || seen.contains(&x) {
        return;
    }
    seen.push(x);
    let Some(t) = m.f.ty(x) else { return };
    match t.as_str() {
        "IFCMATERIAL" => {
            push_material_name(m, x, "Name", names);
            push_material_name(m, x, "Category", names);
        }
        "IFCMATERIALLIST" => sub_materials(m, x, "Materials", depth, names, seen),
        "IFCMATERIALLAYERSETUSAGE" => sub_materials(m, x, "ForLayerSet", depth, names, seen),
        "IFCMATERIALLAYERSET" => {
            push_material_name(m, x, "LayerSetName", names);
            push_material_name(m, x, "Name", names);
            sub_materials(m, x, "MaterialLayers", depth, names, seen);
        }
        "IFCMATERIALPROFILESETUSAGE" => {
            sub_materials(m, x, "ForProfileSet", depth, names, seen);
            sub_materials(m, x, "ForProfileEndSet", depth, names, seen);
        }
        "IFCMATERIALPROFILESET" => {
            push_material_name(m, x, "Name", names);
            sub_materials(m, x, "MaterialProfiles", depth, names, seen);
        }
        "IFCMATERIALCONSTITUENTSET" => {
            push_material_name(m, x, "Name", names);
            sub_materials(m, x, "MaterialConstituents", depth, names, seen);
        }
        "IFCMATERIALCONSTITUENT" => {
            push_material_name(m, x, "Name", names);
            push_material_name(m, x, "Category", names);
            sub_materials(m, x, "Material", depth, names, seen);
        }
        _ => {
            if m.s.is_a(&t, "IFCMATERIALLAYER") {
                push_material_name(m, x, "Name", names);
                push_material_name(m, x, "Category", names);
                sub_materials(m, x, "Material", depth, names, seen);
            } else if m.s.is_a(&t, "IFCMATERIALPROFILE") {
                push_material_name(m, x, "Name", names);
                push_material_name(m, x, "Category", names);
                sub_materials(m, x, "Material", depth, names, seen);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ifc_schema::schema_for;
    use serde_json::json;
    use std::collections::BTreeMap;

    /// The oracle's fake IFC file: instances with a class and attribute values by name.
    struct Fake {
        schema: Schema,
        inst: BTreeMap<i64, (String, Vec<(String, Value)>)>,
    }
    impl Fake {
        fn new() -> Self {
            Fake { schema: schema_for("IFC4"), inst: BTreeMap::new() }
        }
        fn add(&mut self, id: i64, ty: &str, attrs: Value) {
            let mut v: Vec<(String, Value)> = attrs.as_object().into_iter().flatten().map(|(k, x)| (k.clone(), x.clone())).collect();
            v.sort_by_key(|(k, _)| k.clone());
            self.inst.insert(id, (ty.to_string(), v));
        }
        fn attr(&self, id: i64, name: &str) -> Option<&Value> {
            self.inst.get(&id).and_then(|(_, a)| a.iter().find(|(k, _)| k == name).map(|(_, v)| v))
        }
        fn raw_refs(v: &Value) -> Vec<i64> {
            if let Some(a) = v.as_array() {
                return a.iter().flat_map(Self::raw_refs).collect();
            }
            if let Some(r) = v.as_object().and_then(|o| o.get("ref")).and_then(|r| r.as_i64()) {
                return vec![r];
            }
            if let Some(o) = v.as_object() {
                if o.get("typed").is_some() {
                    return Self::raw_refs(o.get("value").unwrap_or(&Value::Null));
                }
            }
            Vec::new()
        }
    }
    impl IfcSource for Fake {
        fn schema(&self) -> Schema {
            self.schema.clone()
        }
        fn ty(&self, id: i64) -> Option<String> {
            self.inst.get(&id).map(|(t, _)| t.clone())
        }
        fn params(&self, id: i64) -> Vec<Value> {
            let Some((ty, attrs)) = self.inst.get(&id) else { return vec![] };
            let Some(e) = self.schema.entity(ty) else { return vec![] };
            e.attrs.iter().map(|a| attrs.iter().find(|(k, _)| *k == a.name).map(|(_, v)| v.clone()).unwrap_or(Value::Null)).collect()
        }
        fn attr_raw(&self, id: i64, name: &str) -> Value {
            self.inst
                .get(&id)
                .map(|(_, a)| a.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()).unwrap_or(Value::Null))
                .unwrap_or(Value::Null)
        }
        fn of_type(&self, up: &str, inherited: bool) -> Vec<i64> {
            self.inst.iter().filter(|(_, (t, _))| (inherited && self.schema.is_a(t, up)) || t == up).map(|(id, _)| *id).collect()
        }
        fn inverse(&self, up: &str, attr: &str, id: i64) -> Vec<i64> {
            let mut out = Vec::new();
            for (rid, (t, _)) in &self.inst {
                if self.schema.is_a(t, up) {
                    if let Some(v) = self.attr(*rid, attr) {
                        if Self::raw_refs(v).contains(&id) {
                            out.push(*rid);
                        }
                    }
                }
            }
            out
        }
    }
    fn r(id: i64) -> Value {
        json!({ "ref": id })
    }
    fn ev(e: &str) -> Value {
        json!({ "enum": e })
    }
    fn typed(t: &str, v: Value) -> Value {
        json!({ "typed": t, "value": v })
    }
    fn lbl(s: &str) -> Value {
        typed("IFCLABEL", json!(s))
    }
    fn fake() -> Fake {
        let mut f = Fake::new();
        f.add(1, "IFCWALL", json!({ "GlobalId": "g1", "Name": lbl("W1"), "PredefinedType": ev("SOLIDWALL"), "ObjectPlacement": r(10), "Representation": r(11) }));
        f.add(2, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("FireRating"), "NominalValue": lbl("2HR") }));
        f.add(3, "IFCPROPERTYSET", json!({ "GlobalId": "g3", "Name": "Pset_Common", "HasProperties": [r(2)] }));
        f.add(4, "IFCRELDEFINESBYPROPERTIES", json!({ "GlobalId": "g4", "RelatedObjects": [r(1)], "RelatingPropertyDefinition": r(3) }));
        f.add(
            5,
            "IFCWALLTYPE",
            json!({ "GlobalId": "g5", "Name": "WT", "PredefinedType": ev("USERDEFINED"), "ElementType": lbl("LOADBEARING") }),
        );
        f.add(6, "IFCRELDEFINESBYTYPE", json!({ "GlobalId": "g6", "RelatedObjects": [r(1)], "RelatingType": r(5) }));
        f.add(8, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("LoadBearing"), "NominalValue": lbl("T") }));
        f.add(7, "IFCPROPERTYSET", json!({ "GlobalId": "g7", "Name": "Pset_Type", "HasProperties": [r(8)] }));
        f.add(9, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("FireRating"), "NominalValue": lbl("1HR") }));
        f.add(10, "IFCPROPERTYSET", json!({ "GlobalId": "g10", "Name": "Pset_Common", "HasProperties": [r(9)] }));
        f.add(11, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("TypeOnly"), "NominalValue": lbl("x") }));
        f.add(12, "IFCPROPERTYSET", json!({ "GlobalId": "g12", "Name": "Pset_TypeCommon", "HasProperties": [r(11)] }));
        if let Some((_, a)) = f.inst.get_mut(&5) {
            a.push(("HasPropertySets".into(), json!([r(7), r(12), r(10)])));
        }
        f.add(17, "IFCELEMENTQUANTITY", json!({ "GlobalId": "g17", "Name": "Qto_WallBaseQuantities", "Quantities": [r(18), r(19)] }));
        f.add(18, "IFCQUANTITYLENGTH", json!({ "Name": "Length", "LengthValue": 2500 }));
        f.add(19, "IFCQUANTITYAREA", json!({ "Name": "NetSideArea", "AreaValue": 3000000 }));
        f.add(20, "IFCRELDEFINESBYPROPERTIES", json!({ "GlobalId": "g20", "RelatedObjects": [r(1)], "RelatingPropertyDefinition": r(17) }));
        f.add(21, "IFCPROPERTYBOUNDEDVALUE", json!({ "Name": lbl("Range"), "UpperBoundValue": typed("IFCLENGTHMEASURE", json!(3000)), "LowerBoundValue": typed("IFCLENGTHMEASURE", json!(1000)), "SetPointValue": typed("IFCLENGTHMEASURE", json!(2000)) }));
        f.add(22, "IFCPROPERTYSET", json!({ "GlobalId": "g22", "Name": "Pset_Range", "HasProperties": [r(21)] }));
        f.add(23, "IFCRELDEFINESBYPROPERTIES", json!({ "GlobalId": "g23", "RelatedObjects": [r(1)], "RelatingPropertyDefinition": r(22) }));
        f.add(30, "IFCRELASSOCIATESMATERIAL", json!({ "GlobalId": "g30", "RelatedObjects": [r(1)], "RelatingMaterial": r(31) }));
        f.add(31, "IFCMATERIAL", json!({ "Name": "Concrete", "Category": "concrete" }));
        f.add(
            32,
            "IFCRELASSOCIATESCLASSIFICATION",
            json!({ "GlobalId": "g32", "RelatedObjects": [r(1)], "RelatingClassification": r(33) }),
        );
        f.add(33, "IFCCLASSIFICATIONREFERENCE", json!({ "Identification": lbl("EF_25"), "ReferencedSource": r(34) }));
        f.add(34, "IFCCLASSIFICATIONREFERENCE", json!({ "Identification": lbl("EF"), "ReferencedSource": r(35) }));
        f.add(35, "IFCCLASSIFICATION", json!({ "Name": "Uniclass" }));
        f.add(40, "IFCRELCONTAINEDINSPATIALSTRUCTURE", json!({ "GlobalId": "g40", "RelatedElements": [r(1)], "RelatingStructure": r(41) }));
        f.add(41, "IFCBUILDINGSTOREY", json!({ "GlobalId": "g41", "Name": lbl("L1") }));
        f.add(42, "IFCRELAGGREGATES", json!({ "GlobalId": "g42", "RelatedObjects": [r(41)], "RelatingObject": r(43) }));
        f.add(43, "IFCBUILDING", json!({ "GlobalId": "g43", "Name": lbl("B1") }));
        f.add(44, "IFCRELAGGREGATES", json!({ "GlobalId": "g44", "RelatedObjects": [r(43)], "RelatingObject": r(45) }));
        f.add(45, "IFCPROJECT", json!({ "GlobalId": "g45", "Name": lbl("P1"), "UnitsInContext": r(46) }));
        f.add(46, "IFCUNITASSIGNMENT", json!({ "Units": [r(47), r(48), r(49), r(50)] }));
        f.add(47, "IFCSIUNIT", json!({ "UnitType": ev("LENGTHUNIT"), "Prefix": ev("MILLI"), "Name": ev("METRE") }));
        f.add(48, "IFCSIUNIT", json!({ "UnitType": ev("AREAUNIT"), "Prefix": ev("MILLI"), "Name": ev("SQUARE_METRE") }));
        f.add(49, "IFCSIUNIT", json!({ "UnitType": ev("THERMODYNAMICTEMPERATUREUNIT"), "Name": ev("KELVIN") }));
        f.add(50, "IFCCONVERSIONBASEDUNITWITHOFFSET", json!({ "Name": lbl("Celsius"), "UnitType": ev("THERMODYNAMICTEMPERATUREUNIT"), "ConversionFactor": r(51), "ConversionOffset": 273.15 }));
        f.add(51, "IFCMEASUREWITHUNIT", json!({ "ValueComponent": typed("IFCRATIOMEASURE", json!(1)), "UnitComponent": r(49) }));
        f.add(52, "IFCSIUNIT", json!({ "UnitType": ev("LENGTHUNIT"), "Prefix": ev("CENTI"), "Name": ev("METRE") }));
        f.add(
            53,
            "IFCPROPERTYSINGLEVALUE",
            json!({ "Name": lbl("Offset"), "NominalValue": typed("IFCLENGTHMEASURE", json!(5)), "Unit": r(52) }),
        );
        f.add(55, "IFCPROPERTYSET", json!({ "GlobalId": "g55", "Name": "Pset_Unit", "HasProperties": [r(53)] }));
        f.add(54, "IFCRELDEFINESBYPROPERTIES", json!({ "GlobalId": "g54", "RelatedObjects": [r(1)], "RelatingPropertyDefinition": r(55) }));
        f.add(
            16,
            "IFCWALL",
            json!({ "GlobalId": "g16", "Name": lbl("W2"), "PredefinedType": ev("USERDEFINED"), "ObjectType": lbl("WALLOBJ") }),
        );
        f.add(60, "IFCWALL", json!({ "GlobalId": "g60", "Name": lbl("W3"), "PredefinedType": ev("NOTDEFINED") }));
        f.add(61, "IFCWALLTYPE", json!({ "GlobalId": "g61", "Name": "WT2", "PredefinedType": ev("SOLIDWALL") }));
        f.add(62, "IFCRELDEFINESBYTYPE", json!({ "GlobalId": "g62", "RelatedObjects": [r(60)], "RelatingType": r(61) }));
        f
    }

    #[test]
    fn ids_access_oracle() {
        // oracle: node on app/ids/access.js with the same fake file (see the slice record)
        let f = fake();
        let m = Model::new(&f);
        assert_eq!(m.type_of(1), Some("IFCWALL".to_string()));
        assert_eq!(m.type_of(16), Some("IFCWALL".to_string()));
        assert_eq!(m.type_of_obj(1), Some(5));
        assert_eq!(m.type_of_obj(16), None);
        assert_eq!(m.type_of_obj(60), Some(61));
        assert_eq!(m.predefined(1), json!({ "value": "USERDEFINED", "user": "LOADBEARING" }));
        assert_eq!(m.predefined(16), json!({ "value": "USERDEFINED", "user": "WALLOBJ" }));
        assert_eq!(m.predefined(60), json!({ "value": "SOLIDWALL", "user": null }));
        assert_eq!(m.occurrence_class_from_type(1), Some("IFCWALL".to_string()));
        assert_eq!(m.occurrence_class_from_type(16), None);
        assert_eq!(
            m.attr_names(1),
            vec![
                "GlobalId",
                "OwnerHistory",
                "Name",
                "Description",
                "ObjectType",
                "ObjectPlacement",
                "Representation",
                "Tag",
                "PredefinedType"
            ]
        );
        assert_eq!(m.attr_value(1, "Name"), Some(json!({ "kind": "string", "v": "W1", "type": "IFCLABEL" })));
        assert_eq!(m.attr_value(1, "Description"), Some(Value::Null));
        assert_eq!(m.attr_value(1, "PredefinedType"), Some(json!({ "kind": "enum", "v": "SOLIDWALL", "type": "IFCWALLTYPEENUM" })));
        assert_eq!(m.attr_value(1, "GlobalId"), Some(json!({ "kind": "string", "v": "g1", "type": "IFCGLOBALLYUNIQUEID" })));
        assert_eq!(m.attr_value(1, "Nope"), None);
        assert_eq!(m.str(1, "Name"), Some("W1".to_string()));
        assert_eq!(m.str(1, "GlobalId"), Some("g1".to_string()));
        assert_eq!(m.str(1, "Description"), None);
        // psets: type first, occurrence overrides; quantities, bounded, unit
        let ps = m.psets(1);
        let names: Vec<&str> = ps.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["Pset_Type", "Pset_TypeCommon", "Pset_Common", "Qto_WallBaseQuantities", "Pset_Range", "Pset_Unit"]);
        let pcommon = &ps[2].1;
        assert_eq!(pcommon.id, 10);
        assert_eq!(pcommon.props[0].1.name, "FireRating");
        assert_eq!(pcommon.props[0].1.values, vec![json!({ "kind": "string", "v": "2HR", "type": "IFCLABEL" })]);
        let qto = &ps[3].1;
        assert_eq!(qto.kind, "qto");
        assert_eq!(qto.props[0].1.kind, "quantity");
        assert_eq!(qto.props[0].1.values, vec![json!({ "kind": "real", "v": 2500, "type": "IFCLENGTHMEASURE" })]);
        assert_eq!(qto.props[1].1.values, vec![json!({ "kind": "real", "v": 3000000, "type": "IFCAREAMEASURE" })]);
        let rng = &ps[4].1;
        assert_eq!(rng.props[0].1.kind, "bounded");
        assert_eq!(rng.props[0].1.values.len(), 3);
        assert_eq!(
            rng.props[0].1.bounds,
            Some(
                json!({ "upper": { "kind": "real", "v": 3000, "type": "IFCLENGTHMEASURE" }, "lower": { "kind": "real", "v": 1000, "type": "IFCLENGTHMEASURE" }, "set": { "kind": "real", "v": 2000, "type": "IFCLENGTHMEASURE" } })
            )
        );
        let punit = &ps[5].1;
        assert_eq!(punit.props[0].1.unit_ref, Some(52));
        // materials, classifications, parents
        assert_eq!(m.materials(1), json!({ "has": true, "names": ["Concrete", "concrete"] }));
        assert_eq!(m.materials(16), json!({ "has": false, "names": [] }));
        assert_eq!(m.classifications(1), vec![json!({ "system": "Uniclass", "values": ["EF_25", "EF"] })]);
        assert_eq!(m.classifications(16), Vec::<Value>::new());
        assert_eq!(m.parent(1, ""), Some(41));
        assert_eq!(m.parent(1, "IFCRELCONTAINEDINSPATIALSTRUCTURE"), Some(41));
        assert_eq!(m.parent(41, ""), Some(43));
        assert_eq!(m.parent(1, "IFCRELNESTS"), None);
        // units
        assert_eq!(m.to_si(2500.0, Some("IFCLENGTHMEASURE"), None), 2.5);
        assert_eq!(m.to_si(3000000.0, Some("IFCAREAMEASURE"), None), 3.0);
        assert_eq!(m.to_si(5.0, Some("IFCLENGTHMEASURE"), Some(52)), 0.05);
        assert_eq!(m.to_si(20.0, Some("IFCTHERMODYNAMICTEMPERATUREMEASURE"), Some(50)), -253.14999999999998);
        assert_eq!(m.to_si(20.0, Some("IFCTHERMODYNAMICTEMPERATUREMEASURE"), None), 20.0);
        assert_eq!(m.to_si(7.0, Some("IFCRATIOMEASURE"), None), 7.0);
        assert_eq!(m.to_si(7.0, Some("IFCSOMEMEASURE"), None), 7.0);
        let c47 = m.unit_factor(47, 0).expect("47");
        assert_eq!((c47.factor, c47.offset, c47.add), (0.001, 0.0, 0.0));
        let c50 = m.unit_factor(50, 0).expect("50");
        assert_eq!((c50.factor, c50.offset, c50.add), (1.0, -273.15, 0.0));
        let c52 = m.unit_factor(52, 0).expect("52");
        assert_eq!((c52.factor, c52.offset, c52.add), (0.01, 0.0, 0.0));
        assert!(m.unit_factor(30, 0).is_none());
        // label
        assert_eq!(m.label(1), json!({ "guid": "g1", "name": "W1", "type": "IFCWALL", "cls": "IfcWall" }));
        assert_eq!(m.label(41), json!({ "guid": "g41", "name": "L1", "type": "IFCBUILDINGSTOREY", "cls": "IfcBuildingStorey" }));
        assert_eq!(m.label(999), json!({ "guid": "", "name": "", "type": "", "cls": "" }));
        // value() raw conversions
        assert_eq!(m.value(&json!({ "derived": true }), None), json!({ "kind": "derived", "v": null }));
        assert_eq!(
            m.value(&json!([1, "x", { "ref": 3 }]), None),
            json!({ "kind": "list", "v": [{ "kind": "real", "v": 1, "type": null }, { "kind": "string", "v": "x", "type": null }, { "kind": "ref", "v": 3 }] })
        );
        assert_eq!(
            m.value(&ev("T"), Some(&At { agg: 0, base: "b".into(), tname: None })),
            json!({ "kind": "boolean", "v": true, "type": "IFCBOOLEAN" })
        );
        assert_eq!(
            m.value(&ev("U"), Some(&At { agg: 0, base: "l".into(), tname: None })),
            json!({ "kind": "logical", "v": "unknown", "type": "IFCLOGICAL" })
        );
        assert_eq!(m.value(&ev("T"), None), json!({ "kind": "boolean", "v": true }));
        assert_eq!(m.value(&ev("USERDEFINED"), None), json!({ "kind": "enum", "v": "USERDEFINED", "type": null }));
        let s = m.value(&typed("IFCLABEL", json!("hi")), Some(&At { agg: 0, base: "S".into(), tname: Some("IFCVALUE".into()) }));
        assert_eq!(
            s,
            json!({ "kind": "select", "v": "hi", "type": "IFCLABEL", "inner": { "kind": "string", "v": "hi", "type": "IFCLABEL" } })
        );
        assert_eq!(Model::present(&json!({ "kind": "string", "v": "" })), false);
        assert_eq!(Model::present(&json!({ "kind": "list", "v": [] })), false);
        assert_eq!(Model::present(&json!({ "kind": "logical", "v": "unknown" })), false);
        assert_eq!(Model::present(&json!({ "kind": "derived", "v": null })), false);
        assert_eq!(Model::present(&json!({ "kind": "real", "v": 0 })), true);
        assert_eq!(m.typed("IFCLABEL", &json!("x")), json!({ "kind": "string", "v": "x", "type": "IFCLABEL" }));
        assert_eq!(m.typed("IFCLENGTHMEASURE", &json!(1.5)), json!({ "kind": "real", "v": 1.5, "type": "IFCLENGTHMEASURE" }));
        // the PSET JSON shape
        let pjson: Vec<Value> = ps.iter().map(|(n, p)| json!({ "name": n, "id": p.id, "kind": p.kind, "props": p.props.iter().map(|(_, q)| q.to_json()).collect::<Vec<_>>() })).collect();
        assert_eq!(
            pjson[0],
            json!({ "name": "Pset_Type", "id": 7, "kind": "pset", "props": [{ "name": "LoadBearing", "kind": "single", "values": [{ "kind": "string", "v": "T", "type": "IFCLABEL" }], "unitRef": null }] })
        );
    }
}
