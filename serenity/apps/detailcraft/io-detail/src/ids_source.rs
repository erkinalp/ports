//! ids/ids.js's `IfcFile` surface as the IDS checker's `IfcSource`: the STEP model from cc-io-ifc read through
//! `type`/`params`/`attr`/`ofType`/`inverse` with raw values in the reference's JSON shapes (`{ref}`, `{enum}`,
//! `{typed, value}`, `{derived: true}`, `{bin}`).

use cc_detail::ids_access::IfcSource;
use cc_detail::ifc_schema::{self, Schema};
use cc_io_ifc::model::{IfcFile, id_key};
use serde_json::Value;

/// One raw STEP value as the IDS access model reads it.
pub fn raw_json(v: &cc_io_ifc::value::Value) -> Value {
    let mut s = String::new();
    v.push_json(&mut s);
    serde_json::from_str(&s).unwrap_or(Value::Null)
}

/// `IfcFile` (cc-io-ifc) viewed as the IDS checker's `IfcSource`.
pub struct IfcSourceFile<'a, 'f> {
    pub file: &'f IfcFile<'a>,
}
impl<'a, 'f> IfcSourceFile<'a, 'f> {
    pub fn new(file: &'f IfcFile<'a>) -> Self {
        IfcSourceFile { file }
    }
}
impl IfcSource for IfcSourceFile<'_, '_> {
    fn schema(&self) -> Schema {
        ifc_schema::schema_for(self.file.schema_name)
    }
    fn schema_name(&self) -> Option<String> {
        Some(self.file.schema_name.to_string())
    }
    fn ty(&self, id: i64) -> Option<String> {
        self.file.ty(id as f64).filter(|t| !t.is_empty()).map(ToString::to_string)
    }
    fn params(&self, id: i64) -> Vec<Value> {
        self.file.params(id as f64).ok().flatten().map(|ps| ps.iter().map(raw_json).collect()).unwrap_or_default()
    }
    fn attr_raw(&self, id: i64, name: &str) -> Value {
        self.file.attr(id as f64, name).ok().flatten().map(raw_json).unwrap_or(Value::Null)
    }
    fn of_type(&self, up: &str, inherited: bool) -> Vec<i64> {
        self.file.of_type(up, inherited).into_iter().map(|x| x as i64).collect()
    }
    fn inverse(&self, up: &str, attr: &str, id: i64) -> Vec<i64> {
        self.file
            .inverse(up, attr)
            .ok()
            .and_then(|m| m.get(&id_key(id as f64)).cloned())
            .unwrap_or_default()
            .into_iter()
            .map(|x| x as i64)
            .collect()
    }
    fn types_present(&self) -> Option<Vec<String>> {
        let ix = &self.file.ix;
        let mut present: Vec<String> = Vec::new();
        for &t in &ix.types {
            if let Some(n) = ix.names.get(usize::from(t)) {
                let s = n.to_string();
                if !s.is_empty() && !present.contains(&s) {
                    present.push(s);
                }
            }
        }
        Some(present)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_detail::ids_access::Model;
    use cc_detail::ids_check::check_ids;
    use cc_detail::ids_ids::read_ids;
    use serde_json::{Value, json};

    const IFC: &str = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('x.ifc','2026-01-01T00:00:00',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n#1=IFCWALL('g1',$,'W1',$,$,$,$,$,.SOLIDWALL.);\n#2=IFCPROPERTYSINGLEVALUE('FireRating',$,IFCLABEL('2HR'),$);\n#3=IFCPROPERTYSET('g3',$,'Pset_Common',$,(#2));\n#4=IFCRELDEFINESBYPROPERTIES('g4',$,$,$,(#1),#3);\n#5=IFCWALL('g2',$,'W2',$,$,$,$,$,.SOLIDWALL.);\n#6=IFCRELCONTAINEDINSPATIALSTRUCTURE('g6',$,$,$,(#1),#7);\n#7=IFCBUILDINGSTOREY('g7',$,'L1',$,$,$,$,$,.ELEMENT.,$);\nENDSEC;\nEND-ISO-10303-21;\n";
    const IDS: &str = r#"<ids><info><title>Adapter</title></info><specifications>
<specification name="Walls" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements>
<property dataType="IFCLABEL"><propertySet><simpleValue>Pset_Common</simpleValue></propertySet><baseName><simpleValue>FireRating</simpleValue></baseName><value><xs:restriction base="xs:string"><xs:enumeration value="2HR"/></xs:restriction></value></property>
<attribute><name><simpleValue>Name</simpleValue></name><value><xs:restriction base="xs:string"><xs:pattern value="[A-Z][0-9]"/></xs:restriction></value></attribute>
<partOf relation="IFCRELCONTAINEDINSPATIALSTRUCTURE"><entity><name><simpleValue>IFCBUILDINGSTOREY</simpleValue></name></entity></partOf>
</requirements></specification>
</specifications></ids>"#;

    #[test]
    fn ids_source_oracle() {
        let f = IfcFile::open(IFC.as_bytes()).expect("open ifc");
        let src = IfcSourceFile::new(&f);
        assert_eq!(src.schema_name(), Some("IFC4".to_string()));
        assert_eq!(src.schema().name(), "IFC4");
        assert_eq!(src.ty(1), Some("IFCWALL".to_string()));
        assert_eq!(src.ty(99), None);
        assert_eq!(src.params(1).len(), 9);
        assert_eq!(src.attr_raw(1, "Name"), json!("W1"));
        assert_eq!(src.attr_raw(1, "PredefinedType"), json!({ "enum": "SOLIDWALL" }));
        assert_eq!(src.attr_raw(1, "Description"), Value::Null);
        assert_eq!(src.attr_raw(1, "Nope"), Value::Null);
        assert_eq!(src.of_type("IFCWALL", false), vec![1, 5]);
        let roots = src.of_type("IFCROOT", true);
        assert!(roots.contains(&1) && roots.contains(&5) && roots.contains(&7));
        assert_eq!(src.inverse("IFCRELDEFINESBYPROPERTIES", "RelatedObjects", 1), vec![4]);
        assert_eq!(src.inverse("IFCRELCONTAINEDINSPATIALSTRUCTURE", "RelatedElements", 1), vec![6]);
        assert!(src.types_present().unwrap_or_default().contains(&"IFCWALL".to_string()));
        // the access model and the checker over the adapter
        let m = Model::new(&src);
        assert_eq!(m.type_of(1), Some("IFCWALL".to_string()));
        assert_eq!(m.predefined(1), json!({ "value": "SOLIDWALL", "user": null }));
        let ps = m.psets(1);
        assert_eq!(ps.len(), 1);
        assert_eq!(ps[0].1.name, "Pset_Common");
        assert_eq!(ps[0].1.props[0].1.name, "FireRating");
        assert_eq!(ps[0].1.props[0].1.values, vec![json!({ "kind": "string", "v": "2HR", "type": "IFCLABEL" })]);
        assert_eq!(m.parent(1, ""), Some(7));
        assert_eq!(m.label(1), json!({ "guid": "g1", "name": "W1", "type": "IFCWALL", "cls": "IfcWall" }));
        let ids = read_ids(IDS).expect("ids");
        let res = check_ids(&ids, &src, 20000, &|| 0.0);
        assert_eq!(res["schema"], json!("IFC4"));
        assert_eq!(res["counts"], json!({ "specs": 1, "pass": 0, "fail": 1, "applicable": 2, "failedElements": 1 }));
        assert_eq!(
            res["specs"][0]["failures"],
            json!([{
                "id": 5, "guid": "g2", "name": "W2", "type": "IFCWALL", "cls": "IfcWall",
                "facets": [
                    { "index": 0, "kind": "property", "cardinality": "required", "text": "Pset_Common.FireRating (IFCLABEL) = 2HR", "code": "novalue", "found": [] },
                    { "index": 2, "kind": "partOf", "cardinality": "required", "text": "IFCRELCONTAINEDINSPATIALSTRUCTURE IFCBUILDINGSTOREY", "code": "novalue", "found": [] }
                ]
            }])
        );
        assert_eq!(res["specs"][0]["applicable"], json!(2));
        assert_eq!(res["specs"][0]["passed"], json!(1));
        assert_eq!(res["specs"][0]["failed"], json!(1));
        assert_eq!(res["specs"][0]["status"], json!("fail"));
    }
}
