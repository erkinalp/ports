//! ifc/schema.js (cc-ifc): the IFC schemas cc-ifc knows (tables generated from buildingSMART's EXPRESS files, kept as
//! ifc_schema.json): entity → every explicit attribute in file order (supertypes first), subtype tests, defined-type
//! codes, CRC-32 type codes (the web-ifc constants values) and the CONSTANTS table.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::too_many_lines
)]

use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const DATA: &str = include_str!("ifc_schema.json");
fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(DATA).unwrap_or_else(|_| json!({})))
}
fn table(key: &str) -> &'static Value {
    data().get(key).unwrap_or(&Value::Null)
}
/// `crc32(str)`: CRC-32 over the UTF-16 code units' low bytes (the web-ifc type codes).
pub fn crc32(s: &str) -> u32 {
    static T: OnceLock<[u32; 256]> = OnceLock::new();
    let t = T.get_or_init(|| {
        let mut t = [0u32; 256];
        for n in 0..256u32 {
            let mut c = n;
            for _ in 0..8 {
                c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            t[n as usize] = c;
        }
        t
    });
    let mut c = 0xffff_ffffu32;
    for u in s.encode_utf16() {
        c = t[((c ^ u as u32) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffff_ffff
}
fn names() -> &'static Mutex<HashMap<u32, String>> {
    static N: OnceLock<Mutex<HashMap<u32, String>>> = OnceLock::new();
    N.get_or_init(|| Mutex::new(HashMap::new()))
}
fn register(code: u32, up: &str) {
    if let Ok(mut m) = names().lock() {
        m.entry(code).or_insert_with(|| up.to_string());
    }
}
/// `typeCode(name)`: CRC-32 of the upper-case name; registers the code for `nameOfCode`.
pub fn type_code(name: &str) -> u32 {
    let _ = constants();
    let up = name.to_uppercase();
    let c = crc32(&up);
    register(c, &up);
    c
}
/// `nameOfCode(code)`.
pub fn name_of_code(code: u32) -> Option<String> {
    let _ = constants();
    names().lock().ok().and_then(|m| m.get(&code).cloned())
}
/// `parseAttrCode(t)`: array levels, base code, defined type name, optional.
pub fn parse_attr_code(t: &str) -> Value {
    let cps: Vec<char> = t.chars().collect();
    let mut agg = 0usize;
    let mut i = 0usize;
    while i < cps.len() && cps[i] == '[' {
        agg += 1;
        i += 1;
    }
    let opt = t.ends_with('?');
    let end = if opt { cps.len() - 1 } else { cps.len() };
    let body: String = cps[i.min(end)..end].iter().collect();
    let k = body.find(':');
    let (base, tname) = match k {
        Some(p) => (body[..p].to_string(), Some(body[p + 1..].to_string())),
        None => (body.clone(), None),
    };
    json!({ "agg": agg, "base": base, "tname": tname, "opt": opt })
}

/// An attribute definition.
#[derive(Clone, Debug)]
pub struct Attr {
    pub name: String,
    pub t: Value,
}
/// A resolved entity: name, parent, abstract flag, attributes and derived set.
#[derive(Clone, Debug)]
pub struct Entity {
    pub name: String,
    pub upper: String,
    pub code: u32,
    pub parent: Option<String>,
    pub is_abstract: bool,
    pub attrs: Vec<Attr>,
    pub derived: Vec<String>,
}
impl Entity {
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.attrs.iter().position(|a| a.name == name)
    }
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name, "upper": self.upper, "code": self.code, "parent": self.parent,
            "abstract": self.is_abstract,
            "attrs": self.attrs.iter().map(|a| json!({ "name": a.name, "t": a.t })).collect::<Vec<_>>(),
            "derived": self.derived
        })
    }
}
/// `schemaFor(fileSchema)`: a handle to one of the three schema tables (unknown → IFC4 with `guessed`).
#[derive(Clone, Debug)]
pub struct Schema {
    pub key: String,
    pub guessed: bool,
}
fn ent_obj(key: &str) -> Option<&'static Map<String, Value>> {
    table(key).get("ent").and_then(Value::as_object)
}
fn typ_obj(key: &str) -> Option<&'static Map<String, Value>> {
    table(key).get("typ").and_then(Value::as_object)
}
impl Schema {
    pub fn name(&self) -> String {
        self.key.clone()
    }
    pub fn source(&self) -> String {
        table(&self.key).get("source").and_then(Value::as_str).unwrap_or("").to_string()
    }
    pub fn has(&self, up: &str) -> bool {
        ent_obj(&self.key).is_some_and(|e| e.contains_key(up))
    }
    pub fn entity(&self, up: &str) -> Option<Entity> {
        let row = ent_obj(&self.key)?.get(up)?.as_array()?;
        let name = row.first().and_then(Value::as_str).unwrap_or("").to_string();
        let parent = row.get(1).and_then(Value::as_str).filter(|p| !p.is_empty()).map(ToString::to_string);
        let is_abstract = row.get(2).map(|v| truthy(v)).unwrap_or(false);
        let own: Vec<Attr> = row
            .get(3)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|s| {
                s.split(';')
                    .filter_map(|part| {
                        let (n, t) = part.split_once('|')?;
                        Some(Attr { name: n.to_string(), t: parse_attr_code(t) })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let parent_ent = parent.as_deref().and_then(|p| self.entity(p));
        let mut attrs: Vec<Attr> = parent_ent.as_ref().map(|p| p.attrs.clone()).unwrap_or_default();
        attrs.extend(own);
        let mut derived: Vec<String> = parent_ent.as_ref().map(|p| p.derived.clone()).unwrap_or_default();
        if let Some(d) = row.get(4).and_then(Value::as_str).filter(|s| !s.is_empty()) {
            for x in d.split(';') {
                if !derived.iter().any(|y| y == x) {
                    derived.push(x.to_string());
                }
            }
        }
        Some(Entity { name, upper: up.to_string(), code: type_code(up), parent, is_abstract, attrs, derived })
    }
    pub fn is_a(&self, up: &str, ancestor: &str) -> bool {
        let Some(ent) = ent_obj(&self.key) else { return false };
        let mut cur = up.to_string();
        loop {
            let Some(row) = ent.get(&cur).and_then(Value::as_array) else { return false };
            if cur == ancestor {
                return true;
            }
            match row.get(1).and_then(Value::as_str).filter(|p| !p.is_empty()) {
                Some(p) => cur = p.to_string(),
                None => return false,
            }
        }
    }
    pub fn subtypes(&self, up: &str) -> Vec<String> {
        if !self.has(up) {
            return Vec::new();
        }
        let mut out = Vec::new();
        fn walk(s: &Schema, n: &str, out: &mut Vec<String>) {
            out.push(n.to_string());
            if let Some(ent) = ent_obj(&s.key) {
                for (k, row) in ent {
                    if row.get(1).and_then(Value::as_str) == Some(n) {
                        walk(s, k, out);
                    }
                }
            }
        }
        walk(self, up, &mut out);
        out
    }
    pub fn type_code(&self, up: &str) -> Option<String> {
        typ_obj(&self.key)?.get(up)?.as_array()?.get(1).and_then(Value::as_str).map(ToString::to_string)
    }
    pub fn type_name(&self, up: &str) -> Option<String> {
        typ_obj(&self.key)?.get(up)?.as_array()?.first().and_then(Value::as_str).map(ToString::to_string)
    }
    pub fn select_members(&self, up: &str) -> Vec<String> {
        typ_obj(&self.key)
            .and_then(|t| t.get(up))
            .and_then(Value::as_array)
            .filter(|row| row.get(1).and_then(Value::as_str) == Some("S"))
            .and_then(|row| row.get(2).and_then(Value::as_str))
            .map(|s| s.split(';').map(ToString::to_string).collect())
            .unwrap_or_default()
    }
    pub fn is_real_type(&self, up: &str) -> bool {
        match self.type_code(up) {
            Some(c) => {
                let body = c.trim_start_matches('[');
                body.len() == 1 && (body == "r" || body == "n")
            }
            None => false,
        }
    }
    pub fn pretty(&self, up: &str) -> Option<String> {
        if let Some(row) = ent_obj(&self.key).and_then(|e| e.get(up)).and_then(Value::as_array) {
            return row.first().and_then(Value::as_str).map(ToString::to_string);
        }
        if let Some(row) = typ_obj(&self.key).and_then(|e| e.get(up)).and_then(Value::as_array) {
            return row.first().and_then(Value::as_str).map(ToString::to_string);
        }
        None
    }
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        Value::String(s) => !s.is_empty(),
        Value::Null => false,
        _ => true,
    }
}
/// `schemaFor(fileSchema)`.
pub fn schema_for(file_schema: &str) -> Schema {
    let raw = file_schema.trim().to_uppercase();
    let (key, guessed) = if raw.starts_with("IFC2X3") {
        ("IFC2X3", false)
    } else if raw.starts_with("IFC4X3") {
        ("IFC4X3", false)
    } else if raw.starts_with("IFC4") {
        ("IFC4", false)
    } else {
        ("IFC4", true)
    };
    Schema { key: key.to_string(), guessed }
}
/// `CONSTANTS`: every entity and type name of every schema → its code, plus the header entities.
pub fn constants() -> &'static Value {
    static C: OnceLock<Value> = OnceLock::new();
    C.get_or_init(|| {
        let mut out = Map::new();
        for k in ["IFC2X3", "IFC4", "IFC4X3"] {
            let t = table(k);
            for (up, _) in t.get("ent").and_then(Value::as_object).into_iter().flatten() {
                let c = crc32(up);
                register(c, up);
                out.insert(up.clone(), json!(c));
            }
            for (up, _) in t.get("typ").and_then(Value::as_object).into_iter().flatten() {
                let c = crc32(up);
                register(c, up);
                out.insert(up.clone(), json!(c));
            }
        }
        for h in ["FILE_DESCRIPTION", "FILE_NAME", "FILE_SCHEMA"] {
            let c = crc32(h);
            register(c, h);
            out.insert(h.to_string(), json!(c));
        }
        Value::Object(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ifc_schema_oracle() {
        // oracle: node on app/ifc/schema.js (with the generated tables)
        let s = schema_for("IFC4");
        let wall = s.entity("IFCWALL").expect("wall");
        assert_eq!(wall.name, "IfcWall");
        assert_eq!(wall.upper, "IFCWALL");
        assert_eq!(wall.code, 2391406946);
        assert_eq!(wall.parent.as_deref(), Some("IFCBUILDINGELEMENT"));
        assert!(!wall.is_abstract);
        assert_eq!(wall.attrs.len(), 9);
        assert_eq!(wall.attrs[0].name, "GlobalId");
        assert_eq!(wall.attrs[0].t, json!({ "agg": 0, "base": "s", "tname": "IFCGLOBALLYUNIQUEID", "opt": false }));
        assert_eq!(wall.attrs[1].name, "OwnerHistory");
        assert_eq!(wall.attrs[1].t["opt"], json!(true));
        assert_eq!(wall.attrs[2].name, "Name");
        assert_eq!(wall.attrs[2].t["tname"], json!("IFCLABEL"));
        assert!(wall.index_of("PredefinedType").is_some());
        assert_eq!(wall.index_of("Name"), Some(2));
        assert!(s.is_a("IFCWALLSTANDARDCASE", "IFCWALL"));
        assert!(!s.is_a("IFCSLAB", "IFCWALL"));
        assert_eq!(s.subtypes("IFCWALL"), vec!["IFCWALL", "IFCWALLELEMENTEDCASE", "IFCWALLSTANDARDCASE"]);
        assert_eq!(s.type_code("IFCLABEL"), Some("s".to_string()));
        assert_eq!(s.type_name("IFCLABEL"), Some("IfcLabel".to_string()));
        assert_eq!(s.select_members("IFCVALUE"), vec!["IFCDERIVEDMEASUREVALUE", "IFCMEASUREVALUE", "IFCSIMPLEVALUE"]);
        assert!(s.is_real_type("IFCLENGTHMEASURE"));
        assert!(!s.is_real_type("IFCLABEL"));
        assert_eq!(s.pretty("IFCWALL"), Some("IfcWall".to_string()));
        assert_eq!(s.pretty("IFCLABEL"), Some("IfcLabel".to_string()));
        assert_eq!(s.pretty("NOPE"), None);
        assert_eq!(type_code("IFCWALL"), 2391406946);
        assert_eq!(name_of_code(2391406946), Some("IFCWALL".to_string()));
        assert_eq!(crc32("IFCWALL"), 2391406946);
        let tc = type_code("myThing");
        assert_eq!(tc, crc32("MYTHING"));
        assert_eq!(name_of_code(tc), Some("MYTHING".to_string()));
        let consts = constants();
        assert_eq!(consts.as_object().map_or(0, |m| m.len()), 1491);
        assert_eq!(consts["IFCWALL"], json!(2391406946u32));
        assert!(consts.get("FILE_NAME").is_some());
        let g = schema_for("x");
        assert!(g.guessed);
        assert_eq!(g.name(), "IFC4");
        assert_eq!(schema_for("IFC4X3_ADD2").name(), "IFC4X3");
        assert!(!schema_for("IFC4X3_ADD2").guessed);
        assert_eq!(schema_for("ifc2x3").name(), "IFC2X3");
        assert_eq!(parse_attr_code("e:IFCWALLTYPEENUM?"), json!({ "agg": 0, "base": "e", "tname": "IFCWALLTYPEENUM", "opt": true }));
        assert_eq!(parse_attr_code("[E?"), json!({ "agg": 1, "base": "E", "tname": null, "opt": true }));
        assert_eq!(parse_attr_code("[E"), json!({ "agg": 1, "base": "E", "tname": null, "opt": false }));
        assert_eq!(parse_attr_code("s"), json!({ "agg": 0, "base": "s", "tname": null, "opt": false }));
    }
}
