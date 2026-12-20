//! ids/ids.js (cc-ids): reads a buildingSMART IDS 1.0 file into plain data (info, specifications, facets, issues),
//! audits names against the IFC schema tables (class, attribute, data type, partOf relation, property names/data types,
//! cardinality), and facetText — the notation of what a facet asks for.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::needless_range_loop,
    clippy::collapsible_if
)]

use crate::ids_values::{param_text, parse_double, parse_integer};
use crate::ids_xml::{XmlEl, kid, kids, parse_xml};
use crate::ids_xsd_regex;
use crate::ifc_schema::{Schema, schema_for};
use serde_json::{Map, Value, json};

pub use crate::ids_record::ids_hash;
pub const IFC_VERSIONS: [&str; 3] = ["IFC2X3", "IFC4", "IFC4X3_ADD2"];
pub const RELATIONS: [&str; 5] = [
    "IFCRELAGGREGATES",
    "IFCRELASSIGNSTOGROUP",
    "IFCRELCONTAINEDINSPATIALSTRUCTURE",
    "IFCRELNESTS",
    "IFCRELVOIDSELEMENT IFCRELFILLSELEMENT",
];

/// An IdsError: the text is not an IDS file at all.
#[derive(Clone, Debug)]
pub struct IdsError(pub String);
impl IdsError {
    pub fn message(&self) -> String {
        self.0.clone()
    }
}
fn base_of(b: &str) -> String {
    match b {
        "string" | "normalizedString" | "token" | "anyURI" => "string",
        "boolean" => "boolean",
        "double" | "decimal" | "float" => "double",
        "integer" | "int" | "long" | "nonNegativeInteger" | "positiveInteger" => "integer",
        "date" => "date",
        "dateTime" => "dateTime",
        "time" => "time",
        "duration" => "duration",
        _ => "string",
    }
    .to_string()
}
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn gs(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn issue(code: &str, spec: i64, vars: Option<Value>, text: String) -> Value {
    let mut m = Map::new();
    m.insert("code".into(), json!(code));
    m.insert("spec".into(), json!(spec));
    if let Some(v) = vars {
        m.insert("vars".into(), v);
    }
    m.insert("text".into(), json!(text));
    Value::Object(m)
}
fn text_of(el: Option<&XmlEl>) -> String {
    el.map(|e| e.text.trim().to_string()).unwrap_or_default()
}

/// `readParam(el, issues, spec)`: a parameter from `<simpleValue>` or `<xs:restriction>`, or null when absent.
pub fn read_param(el: Option<&XmlEl>, issues: &mut Vec<Value>, spec: i64) -> Value {
    let Some(el) = el else { return Value::Null };
    let sv = kid(Some(el), "simpleValue");
    let rs = kids(Some(el), "restriction");
    if sv.is_some() && rs.is_empty() {
        return json!({ "simple": sv.map(|e| e.text.clone()).unwrap_or_default() });
    }
    if rs.is_empty() {
        if el.children.is_empty() && !el.text.trim().is_empty() {
            return json!({ "simple": el.text });
        }
        issues.push(issue(
            "param.empty",
            spec,
            Some(json!({ "el": el.local })),
            format!("<{}> has no simpleValue or restriction", el.local),
        ));
        return json!({ "error": "empty" });
    }
    let mut p = Map::new();
    p.insert("base".into(), json!("string"));
    p.insert("enumeration".into(), json!([]));
    p.insert("patterns".into(), json!([]));
    for r in rs {
        let mut b = r.attr("base").unwrap_or("xs:string").to_string();
        if let Some(pos) = b.find(':') {
            if !b[..pos].is_empty() && b[..pos].chars().all(|c| c.is_ascii_alphabetic()) {
                b = b[pos + 1..].to_string();
            }
        }
        let base = base_of(&b);
        p.insert("base".into(), json!(base));
        for c in &r.children {
            let Some(v) = c.attr("value") else { continue };
            let v = v.to_string();
            match c.local.as_str() {
                "enumeration" => {
                    if let Some(arr) = p.get_mut("enumeration").and_then(Value::as_array_mut) {
                        arr.push(json!(v));
                    }
                }
                "pattern" => {
                    let mut err = String::new();
                    if let Err(e) = ids_xsd_regex::compile(&v) {
                        err = e.message();
                        p.insert("error".into(), json!("pattern"));
                        issues.push(issue(
                            "pattern",
                            spec,
                            Some(json!({ "p": v, "why": err })),
                            format!("The pattern \"{v}\" is not a valid XSD pattern: {err}"),
                        ));
                    }
                    if let Some(arr) = p.get_mut("patterns").and_then(Value::as_array_mut) {
                        arr.push(json!({ "source": v, "error": err }));
                    }
                }
                "minInclusive" | "maxInclusive" | "minExclusive" | "maxExclusive" => {
                    let bas = p.get("base").and_then(Value::as_str).unwrap_or("string").to_string();
                    if parse_double(&v).is_none() && !matches!(bas.as_str(), "date" | "dateTime" | "time" | "duration") {
                        issues.push(issue(
                            "bound",
                            spec,
                            Some(json!({ "k": c.local, "v": v })),
                            format!("The bound {}=\"{v}\" is not a number", c.local),
                        ));
                    }
                    p.insert(c.local.clone(), json!(v));
                }
                "length" | "minLength" | "maxLength" => {
                    let n = parse_integer(&v);
                    if !n.is_some_and(|x| x >= 0.0) {
                        issues.push(issue(
                            "length",
                            spec,
                            Some(json!({ "k": c.local, "v": v })),
                            format!("{}=\"{v}\" is not a whole number", c.local),
                        ));
                        p.insert("error".into(), json!("length"));
                    } else {
                        p.insert(c.local.clone(), json!(n.unwrap_or(0.0) as i64));
                    }
                }
                "annotation" => {}
                _ => {
                    issues.push(issue(
                        "restriction",
                        spec,
                        Some(json!({ "k": c.local })),
                        format!("xs:{} is not supported in IDS", c.local),
                    ));
                }
            }
        }
    }
    Value::Object(p)
}

fn cardinality_of(el: &XmlEl) -> String {
    if let Some(c) = el.attr("cardinality") {
        if c == "required" || c == "optional" || c == "prohibited" {
            return c.to_string();
        }
    }
    if let Some(u) = el.attr("use") {
        return if u == "prohibited" {
            "prohibited".to_string()
        } else if u == "optional" {
            "optional".to_string()
        } else {
            "required".to_string()
        };
    }
    if el.attr("maxOccurs") == Some("0") {
        return "prohibited".to_string();
    }
    if el.attr("minOccurs") == Some("0") {
        return "optional".to_string();
    }
    "required".to_string()
}

fn read_facet(el: &XmlEl, issues: &mut Vec<Value>, spec: i64, in_requirements: bool) -> Option<Value> {
    let mut base = Map::new();
    base.insert("kind".into(), json!(el.local));
    base.insert("cardinality".into(), json!(if in_requirements { cardinality_of(el) } else { "required".to_string() }));
    base.insert("instructions".into(), json!(el.attr("instructions").unwrap_or("")));
    match el.local.as_str() {
        "entity" => {
            base.insert("cardinality".into(), json!("required"));
            base.insert("name".into(), read_param(kid(Some(el), "name"), issues, spec));
            base.insert("predefinedType".into(), read_param(kid(Some(el), "predefinedType"), issues, spec));
        }
        "attribute" => {
            base.insert("name".into(), read_param(kid(Some(el), "name"), issues, spec));
            base.insert("value".into(), read_param(kid(Some(el), "value"), issues, spec));
        }
        "property" => {
            base.insert("propertySet".into(), read_param(kid(Some(el), "propertySet"), issues, spec));
            let bname = kid(Some(el), "baseName").or_else(|| kid(Some(el), "name"));
            base.insert("baseName".into(), read_param(bname, issues, spec));
            base.insert("value".into(), read_param(kid(Some(el), "value"), issues, spec));
            let dt = el.attr("dataType").or_else(|| el.attr("datatype")).unwrap_or("");
            base.insert("dataType".into(), json!(dt));
            base.insert("uri".into(), json!(el.attr("uri").unwrap_or("")));
        }
        "classification" => {
            base.insert("system".into(), read_param(kid(Some(el), "system"), issues, spec));
            base.insert("value".into(), read_param(kid(Some(el), "value"), issues, spec));
            base.insert("uri".into(), json!(el.attr("uri").unwrap_or("")));
        }
        "material" => {
            base.insert("value".into(), read_param(kid(Some(el), "value"), issues, spec));
            base.insert("uri".into(), json!(el.attr("uri").unwrap_or("")));
        }
        "partOf" => {
            base.insert("relation".into(), json!(el.attr("relation").unwrap_or("")));
            let e = kid(Some(el), "entity");
            let entv = match e {
                Some(e) => json!({
                    "name": read_param(kid(Some(e), "name"), issues, spec),
                    "predefinedType": read_param(kid(Some(e), "predefinedType"), issues, spec)
                }),
                None => Value::Null,
            };
            base.insert("entity".into(), entv);
        }
        _ => {
            issues.push(issue("facet", spec, Some(json!({ "k": el.local })), format!("Unknown facet <{}>", el.local)));
            return None;
        }
    }
    Some(Value::Object(base))
}

/// `readIds(text)`: the IDS file's text → `{ info, specs, issues }`; IdsError when it is not an IDS file at all.
pub fn read_ids(text: &str) -> Result<Value, IdsError> {
    let root = match parse_xml(text) {
        Ok(r) => r,
        Err(e) => return Err(IdsError(format!("This is not an XML file: {}", e.text()))),
    };
    if root.local != "ids" {
        return Err(IdsError(format!("This is not an IDS file (its root element is <{}>, not <ids>)", root.name)));
    }
    let mut issues: Vec<Value> = Vec::new();
    let info_el = kid(Some(&root), "info");
    let mut info = Map::new();
    for k in ["title", "copyright", "version", "description", "author", "date", "purpose", "milestone"] {
        info.insert(k.into(), json!(text_of(kid(info_el, k))));
    }
    if info.get("title").and_then(Value::as_str).unwrap_or("").is_empty() {
        issues.push(issue("info.title", -1, None, "The IDS has no title".to_string()));
    }
    let mut specs: Vec<Value> = Vec::new();
    let specs_el = kid(Some(&root), "specifications");
    for s_el in kids(specs_el, "specification") {
        let index = specs.len() as i64;
        let app = kid(Some(s_el), "applicability");
        let req = kid(Some(s_el), "requirements");
        let holder = match app {
            Some(a) if a.attr("minOccurs").is_some() || a.attr("maxOccurs").is_some() => a,
            _ => s_el,
        };
        let use_attr = s_el.attr("use");
        let min = holder.attr("minOccurs").map(ToString::to_string).unwrap_or_else(|| {
            if use_attr == Some("optional") || use_attr == Some("prohibited") { "0".to_string() } else { "1".to_string() }
        });
        let max = holder
            .attr("maxOccurs")
            .map(ToString::to_string)
            .unwrap_or_else(|| if use_attr == Some("prohibited") { "0".to_string() } else { "unbounded".to_string() });
        let cardinality = if max == "0" {
            "prohibited"
        } else if min == "0" {
            "optional"
        } else {
            "required"
        };
        if !(min == "0" || min == "1") || !(max == "0" || max == "unbounded") || (min == "1" && max == "0") {
            issues.push(issue(
                "occurs",
                index,
                Some(json!({ "min": min, "max": max })),
                format!("minOccurs=\"{min}\" maxOccurs=\"{max}\" is not one of the three allowed pairs"),
            ));
        }
        let ifc_version: Vec<String> = s_el.attr("ifcVersion").unwrap_or("").split_whitespace().map(|v| v.to_uppercase()).collect();
        let applicability: Vec<Value> =
            app.map(|a| a.children.iter().filter_map(|f| read_facet(f, &mut issues, index, false)).collect()).unwrap_or_default();
        let requirements: Vec<Value> =
            req.map(|r| r.children.iter().filter_map(|f| read_facet(f, &mut issues, index, true)).collect()).unwrap_or_default();
        let spec = json!({
            "index": index,
            "name": s_el.attr("name").unwrap_or(""), "identifier": s_el.attr("identifier").unwrap_or(""),
            "description": s_el.attr("description").unwrap_or(""), "instructions": s_el.attr("instructions").unwrap_or(""),
            "ifcVersion": ifc_version, "cardinality": cardinality,
            "applicability": applicability, "requirements": requirements,
            "requirementsDescription": req.map(|r| r.attr("description").unwrap_or("")).unwrap_or("")
        });
        audit(&spec, &mut issues);
        specs.push(spec);
    }
    if specs.is_empty() {
        issues.push(issue("specs", -1, None, "The IDS has no specifications".to_string()));
    }
    Ok(json!({ "info": Value::Object(info), "specs": specs, "issues": issues }))
}

fn check_entity(e: Option<&Value>, schemas: &[Schema], spec: &Value, i: i64, issues: &mut Vec<Value>) {
    let Some(e) = e.filter(|v| truthy(Some(v))) else {
        issues.push(issue("entity.name", i, None, "An entity facet has no name".to_string()));
        return;
    };
    let name = e.get("name").filter(|v| truthy(Some(v)));
    let Some(name) = name else {
        issues.push(issue("entity.name", i, None, "An entity facet has no name".to_string()));
        return;
    };
    if let Some(Value::String(n)) = name.get("simple") {
        let known = |n: &str| schemas.iter().any(|s| s.has(n) || s.has(&format!("{n}TYPE")) || s.has(&format!("{n}STYLE")));
        if *n != n.to_uppercase() {
            issues.push(issue("entity.case", i, Some(json!({ "n": n })), format!("IFC classes are written in upper case: {n}")));
        } else if !known(n) {
            let v = spec.get("ifcVersion").cloned().unwrap_or(json!([]));
            let joined = v.as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
            issues.push(issue("entity.unknown", i, Some(json!({ "n": n, "v": joined })), format!("{n} is not an IFC class in {joined}")));
        }
    }
}

fn audit(spec: &Value, issues: &mut Vec<Value>) {
    let i = spec.get("index").and_then(Value::as_i64).unwrap_or(-1);
    let versions: Vec<String> =
        spec.get("ifcVersion").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(ToString::to_string).collect();
    let vers_join = versions.join(", ");
    if versions.is_empty() {
        issues.push(issue("version", i, None, "The specification names no IFC version".to_string()));
    }
    for v in &versions {
        if !IFC_VERSIONS.contains(&v.as_str()) && v != "IFC4X3" {
            issues.push(issue("version.unknown", i, Some(json!({ "v": v })), format!("Unknown IFC version {v}")));
        }
    }
    let applicability: Vec<Value> = spec.get("applicability").and_then(Value::as_array).cloned().unwrap_or_default();
    let requirements: Vec<Value> = spec.get("requirements").and_then(Value::as_array).cloned().unwrap_or_default();
    if applicability.is_empty() {
        issues.push(issue("applicability", i, None, "The specification has no applicability".to_string()));
    }
    if gs(spec, "cardinality") == "prohibited" && !requirements.is_empty() {
        issues.push(issue("prohibited.requirements", i, None, "A prohibited specification cannot have requirements".to_string()));
    }
    let keys: Vec<String> = if versions.is_empty() { vec!["IFC4".to_string()] } else { versions.clone() };
    let schemas: Vec<Schema> = keys.iter().map(|v| schema_for(v)).collect();
    let known = |n: &str| schemas.iter().any(|s| s.has(n) || s.has(&format!("{n}TYPE")) || s.has(&format!("{n}STYLE")));
    let ent = applicability.iter().find(|f| f.get("kind").and_then(Value::as_str) == Some("entity"));
    for f in applicability.iter().chain(requirements.iter()) {
        match f.get("kind").and_then(Value::as_str).unwrap_or("") {
            "entity" => check_entity(Some(f), &schemas, spec, i, issues),
            "partOf" => {
                let rel = gs(f, "relation");
                if !rel.is_empty() && !RELATIONS.contains(&rel.as_str()) {
                    issues.push(issue("partof.relation", i, Some(json!({ "n": rel })), format!("Unknown partOf relation {rel}")));
                }
                check_entity(f.get("entity"), &schemas, spec, i, issues);
            }
            "property" => {
                if !truthy(f.get("propertySet")) || !truthy(f.get("baseName")) {
                    issues.push(issue("property.names", i, None, "A property facet needs a propertySet and a baseName".to_string()));
                }
                if truthy(f.get("value")) && !truthy(f.get("dataType")) {
                    issues.push(issue("property.datatype.missing", i, None, "A property value needs a dataType".to_string()));
                }
                let dt = gs(f, "dataType");
                if !dt.is_empty() && !schemas.iter().any(|s| s.type_code(&dt).is_some() || s.has(&dt)) {
                    issues.push(issue(
                        "property.datatype",
                        i,
                        Some(json!({ "n": dt, "v": vers_join })),
                        format!("{dt} is not an IFC data type in {vers_join}"),
                    ));
                }
            }
            "attribute" => {
                let name = f.get("name").filter(|v| truthy(Some(v)));
                if name.is_none() {
                    issues.push(issue("attribute.name", i, None, "An attribute facet has no name".to_string()));
                } else {
                    let name = name.unwrap_or(&Value::Null);
                    if let (Some(Value::String(att)), Some(Value::String(cls))) =
                        (name.get("simple"), ent.and_then(|e| e.get("name")).and_then(|n| n.get("simple")))
                    {
                        let has = schemas.iter().any(|s| {
                            let e = s.entity(cls).or_else(|| s.entity(&format!("{cls}TYPE")));
                            e.map(|e| e.index_of(att).is_some() && !e.derived.iter().any(|d| d == att)).unwrap_or(false)
                        });
                        if !has && known(cls) {
                            issues.push(issue(
                                "attribute.unknown",
                                i,
                                Some(json!({ "n": att, "cls": cls })),
                                format!("{att} is not an attribute of {cls}"),
                            ));
                        }
                    }
                }
            }
            "classification" => {
                if gs(f, "cardinality") == "optional" && !truthy(f.get("value")) && !truthy(f.get("system")) {
                    issues.push(issue("facet.optional", i, None, "An optional classification facet needs a value".to_string()));
                }
            }
            _ => {}
        }
    }
}

/// `facetText(f)`: what a facet asks for, in notation.
pub fn facet_text(f: &Value) -> String {
    if !truthy(Some(f)) {
        return String::new();
    }
    let pt = |v: Option<&Value>| param_text(v);
    match f.get("kind").and_then(Value::as_str).unwrap_or("") {
        "entity" => {
            let mut s = pt(f.get("name"));
            if truthy(f.get("predefinedType")) {
                s.push_str(" [");
                s.push_str(&pt(f.get("predefinedType")));
                s.push(']');
            }
            s
        }
        "attribute" => {
            let mut s = pt(f.get("name"));
            if truthy(f.get("value")) {
                s.push_str(" = ");
                s.push_str(&pt(f.get("value")));
            }
            s
        }
        "property" => {
            let mut s = format!("{}.{}", pt(f.get("propertySet")), pt(f.get("baseName")));
            let dt = gs(f, "dataType");
            if !dt.is_empty() {
                s.push_str(&format!(" ({dt})"));
            }
            if truthy(f.get("value")) {
                s.push_str(" = ");
                s.push_str(&pt(f.get("value")));
            }
            s
        }
        "classification" => {
            let mut s = if truthy(f.get("system")) { pt(f.get("system")) } else { "*".to_string() };
            if truthy(f.get("value")) {
                s.push(' ');
                s.push_str(&pt(f.get("value")));
            }
            s
        }
        "material" => {
            if truthy(f.get("value")) {
                pt(f.get("value"))
            } else {
                "*".to_string()
            }
        }
        "partOf" => {
            let mut s = String::new();
            let rel = gs(f, "relation");
            if !rel.is_empty() {
                s.push_str(&rel);
                s.push(' ');
            }
            if let Some(e) = f.get("entity").filter(|v| truthy(Some(v))) {
                let mut ent = e.as_object().cloned().unwrap_or_default();
                ent.insert("kind".into(), json!("entity"));
                s.push_str(&facet_text(&Value::Object(ent)));
            }
            s
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0"?>
<ids xmlns="http://standards.buildingsmart.org/IDS">
 <info><title>Test IDS</title><version>1.0</version><author>me</author></info>
 <specifications>
  <specification name="Walls" identifier="S1" ifcVersion="IFC4 IFC2X3" instructions="do">
   <applicability minOccurs="1" maxOccurs="1">
    <entity><name><simpleValue>IFCWALL</simpleValue></name><predefinedType><simpleValue>SOLIDWALL</simpleValue></predefinedType></entity>
   </applicability>
   <requirements>
    <property cardinality="required" dataType="IFCLABEL">
     <propertySet><simpleValue>Pset_WallCommon</simpleValue></propertySet>
     <baseName><simpleValue>FireRating</simpleValue></baseName>
     <value><xs:restriction base="xs:string"><xs:enumeration value="2HR"/><xs:enumeration value="3HR"/></xs:restriction></value>
    </property>
    <attribute>
     <name><simpleValue>Name</simpleValue></name>
     <value><xs:restriction base="xs:string"><xs:pattern value="[A-Z]{2}[0-9]+"/></xs:restriction></value>
    </attribute>
   </requirements>
  </specification>
  <specification name="Slabs" ifcVersion="IFC4">
   <applicability><entity><name><simpleValue>IFCSLAB</simpleValue></name></entity></applicability>
   <requirements>
    <partOf relation="IFCRELCONTAINEDINSPATIALSTRUCTURE"><entity><name><simpleValue>IFCBUILDINGSTOREY</simpleValue></name></entity></partOf>
    <classification cardinality="optional"><system><simpleValue>Uniclass</simpleValue></system><value><simpleValue>EF_25</simpleValue></value></classification>
    <material><value><simpleValue>Concrete</simpleValue></value></material>
    <entity><name><simpleValue>IFCWALL</simpleValue></name></entity>
   </requirements>
  </specification>
  <specification name="Empty" ifcVersion="IFC4" minOccurs="0" maxOccurs="0">
   <applicability></applicability>
   <requirements><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></requirements>
  </specification>
  <specification name="Bad" ifcVersion="IFC9">
   <applicability><entity><name><simpleValue>IFCNOPE</simpleValue></name></entity><entity><name><simpleValue>IfcWall</simpleValue></name></entity><property><propertySet/><value><simpleValue>x</simpleValue></value></property><attribute><name><simpleValue>Bogus</simpleValue></name></attribute></applicability>
   <requirements>
    <property cardinality="optional" dataType="IFCNOTATYPE"><propertySet><simpleValue>P</simpleValue></propertySet><baseName><simpleValue>B</simpleValue></baseName></property>
    <entity><name><simpleValue>IFCWALL</simpleValue></name></entity>
   </requirements>
  </specification>
  <specification name="Params" ifcVersion="IFC4">
   <applicability>
    <entity><name><simpleValue>IFCWALL</simpleValue></name></entity>
   </applicability>
   <requirements>
    <attribute><name/></attribute>
    <property><propertySet><simpleValue>P</simpleValue></propertySet><baseName><simpleValue>N</simpleValue></baseName><value><xs:restriction base="xs:integer"><xs:pattern value="["/><xs:minInclusive value="x"/><xs:maxInclusive value="5"/><xs:length value="abc"/><xs:minLength value="-1"/><xs:maxLength value="4"/><xs:facet value="q"/></xs:restriction></value></property>
    <classification cardinality="optional"/>
    <partOf relation="IFCBADREL"><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></partOf>
   </requirements>
  </specification>
 </specifications>
</ids>"#;

    #[test]
    fn ids_ids_oracle() {
        // oracle: node on app/ids/ids.js with SAMPLE
        let ids = read_ids(SAMPLE).expect("ids");
        assert_eq!(
            ids["info"],
            json!({ "title": "Test IDS", "copyright": "", "version": "1.0", "description": "", "author": "me", "date": "", "purpose": "", "milestone": "" })
        );
        let specs = ids["specs"].as_array().cloned().unwrap_or_default();
        assert_eq!(specs.len(), 5);
        assert_eq!(specs[0]["index"], json!(0));
        assert_eq!(specs[0]["name"], json!("Walls"));
        assert_eq!(specs[0]["identifier"], json!("S1"));
        assert_eq!(specs[0]["instructions"], json!("do"));
        assert_eq!(specs[0]["ifcVersion"], json!(["IFC4", "IFC2X3"]));
        assert_eq!(specs[0]["cardinality"], json!("required"));
        assert_eq!(specs[0]["requirementsDescription"], json!(""));
        assert_eq!(
            specs[0]["applicability"][0],
            json!({ "kind": "entity", "cardinality": "required", "instructions": "", "name": { "simple": "IFCWALL" }, "predefinedType": { "simple": "SOLIDWALL" } })
        );
        assert_eq!(specs[0]["requirements"][0]["kind"], json!("property"));
        assert_eq!(specs[0]["requirements"][0]["propertySet"], json!({ "simple": "Pset_WallCommon" }));
        assert_eq!(specs[0]["requirements"][0]["baseName"], json!({ "simple": "FireRating" }));
        assert_eq!(specs[0]["requirements"][0]["dataType"], json!("IFCLABEL"));
        assert_eq!(specs[0]["requirements"][0]["uri"], json!(""));
        assert_eq!(specs[0]["requirements"][0]["value"], json!({ "base": "string", "enumeration": ["2HR", "3HR"], "patterns": [] }));
        assert_eq!(
            specs[0]["requirements"][1]["value"],
            json!({ "base": "string", "enumeration": [], "patterns": [{ "source": "[A-Z]{2}[0-9]+", "error": "" }] })
        );
        // Slabs
        assert_eq!(specs[1]["requirements"][0]["kind"], json!("partOf"));
        assert_eq!(specs[1]["requirements"][0]["relation"], json!("IFCRELCONTAINEDINSPATIALSTRUCTURE"));
        assert_eq!(specs[1]["requirements"][0]["entity"], json!({ "name": { "simple": "IFCBUILDINGSTOREY" }, "predefinedType": null }));
        assert_eq!(specs[1]["requirements"][1]["cardinality"], json!("optional"));
        assert_eq!(specs[1]["requirements"][1]["system"], json!({ "simple": "Uniclass" }));
        assert_eq!(specs[1]["requirements"][1]["value"], json!({ "simple": "EF_25" }));
        assert_eq!(specs[1]["requirements"][1]["uri"], json!(""));
        assert_eq!(specs[1]["requirements"][2]["kind"], json!("material"));
        assert_eq!(specs[1]["requirements"][2]["value"], json!({ "simple": "Concrete" }));
        // Empty
        assert_eq!(specs[2]["cardinality"], json!("prohibited"));
        assert_eq!(specs[2]["applicability"], json!([]));
        // Bad
        assert_eq!(specs[3]["applicability"][2]["propertySet"], json!({ "error": "empty" }));
        assert_eq!(specs[3]["applicability"][2]["baseName"], Value::Null);
        assert_eq!(specs[3]["applicability"][2]["value"], json!({ "simple": "x" }));
        assert_eq!(specs[3]["requirements"][0]["cardinality"], json!("optional"));
        assert_eq!(specs[3]["requirements"][0]["dataType"], json!("IFCNOTATYPE"));
        // Params
        let pv = &specs[4]["requirements"][1]["value"];
        assert_eq!(pv["base"], json!("integer"));
        assert_eq!(pv["enumeration"], json!([]));
        assert_eq!(pv["patterns"], json!([{ "source": "[", "error": "A character class is not closed" }]));
        assert_eq!(pv["error"], json!("length"));
        assert_eq!(pv["minInclusive"], json!("x"));
        assert_eq!(pv["maxInclusive"], json!("5"));
        assert_eq!(pv["maxLength"], json!(4));
        assert!(pv.get("length").is_none() && pv.get("minLength").is_none() && pv.get("minExclusive").is_none());
        assert_eq!(specs[4]["requirements"][0]["name"], json!({ "error": "empty" }));
        // facetText
        let ft_a: Vec<Vec<String>> =
            specs.iter().map(|s| s["applicability"].as_array().into_iter().flatten().map(facet_text).collect()).collect();
        let ft_r: Vec<Vec<String>> =
            specs.iter().map(|s| s["requirements"].as_array().into_iter().flatten().map(facet_text).collect()).collect();
        assert_eq!(ft_a[0], vec!["IFCWALL [SOLIDWALL]"]);
        assert_eq!(ft_r[0], vec!["Pset_WallCommon.FireRating (IFCLABEL) = 2HR | 3HR", "Name = /[A-Z]{2}[0-9]+/"]);
        assert_eq!(ft_r[1], vec!["IFCRELCONTAINEDINSPATIALSTRUCTURE IFCBUILDINGSTOREY", "Uniclass EF_25", "Concrete", "IFCWALL"]);
        assert_eq!(ft_r[2], vec!["IFCWALL"]);
        assert_eq!(ft_a[3], vec!["IFCNOPE", "IfcWall", ". = x", "Bogus"]);
        assert_eq!(ft_r[3], vec!["P.B (IFCNOTATYPE)", "IFCWALL"]);
        assert_eq!(ft_r[4], vec!["", "P.N = /[/; ≥ x, ≤ 5; |x| ≤ 4", "*", "IFCBADREL IFCWALL"]);
        // issues in order
        let want = json!([
            { "code": "occurs", "spec": 0, "vars": { "min": "1", "max": "1" }, "text": "minOccurs=\"1\" maxOccurs=\"1\" is not one of the three allowed pairs" },
            { "code": "applicability", "spec": 2, "text": "The specification has no applicability" },
            { "code": "prohibited.requirements", "spec": 2, "text": "A prohibited specification cannot have requirements" },
            { "code": "param.empty", "spec": 3, "vars": { "el": "propertySet" }, "text": "<propertySet> has no simpleValue or restriction" },
            { "code": "version.unknown", "spec": 3, "vars": { "v": "IFC9" }, "text": "Unknown IFC version IFC9" },
            { "code": "entity.unknown", "spec": 3, "vars": { "n": "IFCNOPE", "v": "IFC9" }, "text": "IFCNOPE is not an IFC class in IFC9" },
            { "code": "entity.case", "spec": 3, "vars": { "n": "IfcWall" }, "text": "IFC classes are written in upper case: IfcWall" },
            { "code": "property.names", "spec": 3, "text": "A property facet needs a propertySet and a baseName" },
            { "code": "property.datatype.missing", "spec": 3, "text": "A property value needs a dataType" },
            { "code": "property.datatype", "spec": 3, "vars": { "n": "IFCNOTATYPE", "v": "IFC9" }, "text": "IFCNOTATYPE is not an IFC data type in IFC9" },
            { "code": "param.empty", "spec": 4, "vars": { "el": "name" }, "text": "<name> has no simpleValue or restriction" },
            { "code": "pattern", "spec": 4, "vars": { "p": "[", "why": "A character class is not closed" }, "text": "The pattern \"[\" is not a valid XSD pattern: A character class is not closed" },
            { "code": "bound", "spec": 4, "vars": { "k": "minInclusive", "v": "x" }, "text": "The bound minInclusive=\"x\" is not a number" },
            { "code": "length", "spec": 4, "vars": { "k": "length", "v": "abc" }, "text": "length=\"abc\" is not a whole number" },
            { "code": "length", "spec": 4, "vars": { "k": "minLength", "v": "-1" }, "text": "minLength=\"-1\" is not a whole number" },
            { "code": "restriction", "spec": 4, "vars": { "k": "facet" }, "text": "xs:facet is not supported in IDS" },
            { "code": "property.datatype.missing", "spec": 4, "text": "A property value needs a dataType" },
            { "code": "facet.optional", "spec": 4, "text": "An optional classification facet needs a value" },
            { "code": "partof.relation", "spec": 4, "vars": { "n": "IFCBADREL" }, "text": "Unknown partOf relation IFCBADREL" }
        ]);
        assert_eq!(ids["issues"], want);
        // errors
        let e1 = read_ids("<notxml").err().map(|e| e.message()).unwrap_or_default();
        assert_eq!(e1, "This is not an XML file: The tag <notxml> is not closed (at character 7)");
        let e2 = read_ids("<x/>").err().map(|e| e.message()).unwrap_or_default();
        assert_eq!(e2, "This is not an IDS file (its root element is <x>, not <ids>)");
        // IDS 0.9 use= handling and empty requirements
        let old = read_ids(
            r#"<ids><info><title>T</title></info><specifications>
<specification name="Old" ifcVersion="IFC4" use="optional"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements><property use="prohibited"><propertySet><simpleValue>P</simpleValue></propertySet><baseName><simpleValue>B</simpleValue></baseName></property></requirements></specification>
<specification name="P" ifcVersion="IFC4X3"><applicability minOccurs="1" maxOccurs="unbounded"><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements/></specification>
</specifications></ids>"#,
        )
        .expect("old ids");
        assert_eq!(old["specs"][0]["cardinality"], json!("optional"));
        assert_eq!(old["specs"][0]["requirements"][0]["cardinality"], json!("prohibited"));
        assert_eq!(old["specs"][1]["cardinality"], json!("required"));
        assert_eq!(old["specs"][1]["ifcVersion"], json!(["IFC4X3"]));
        assert_eq!(old["specs"][1]["requirements"], json!([]));
        assert_eq!(old["issues"], json!([]));
        assert_eq!(IFC_VERSIONS, ["IFC2X3", "IFC4", "IFC4X3_ADD2"]);
        assert_eq!(RELATIONS[4], "IFCRELVOIDSELEMENT IFCRELFILLSELEMENT");
        assert_eq!(ids_hash("abc"), "cc53-11f9f91ac18c8d");
    }
}
