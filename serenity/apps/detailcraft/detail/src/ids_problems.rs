//! ids/problems.js (cc-ids): an IDS check result as shared Problems (source kind check, app source `<app>.ids`) — one
//! problem per element and failed requirement with a stable id and a found hash — and the check report's summary.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::too_many_lines)]

use crate::ids_record::ids_hash;
use serde_json::{Map, Value, json};

/// The default text: the key and, when vars is given, its JSON.
pub fn default_text(k: &str, vars: Option<&Value>) -> String {
    let truthy = vars.is_some_and(|v| match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        Value::String(s) => !s.is_empty(),
        _ => true,
    });
    if truthy { format!("{k} {}", vars.map(Value::to_string).unwrap_or_default()) } else { k.to_string() }
}
fn fnv(s: &str) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for u in s.encode_utf16() {
        h ^= u as u32;
        h = h.wrapping_mul(16_777_619);
    }
    h
}
fn base36(mut n: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut out: Vec<u8> = Vec::new();
    while n > 0 {
        let d = (n % 36) as u8;
        out.push(if d < 10 { b'0' + d } else { b'a' + d - 10 });
        n /= 36;
    }
    out.reverse();
    String::from_utf8_lossy(&out).to_string()
}
/// `s.identifier` (sanitized, 40 chars) or `s<index>-<fnv(name) base36>`.
fn spec_key(s: &Value) -> String {
    let ident = s.get("identifier").and_then(Value::as_str).unwrap_or("");
    if !ident.is_empty() {
        let cleaned: String =
            ident.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-' { c } else { '_' }).take(40).collect();
        return cleaned;
    }
    let index = s.get("index").and_then(Value::as_i64).unwrap_or(0);
    let name = s.get("name").and_then(Value::as_str).unwrap_or("");
    format!("s{index}-{}", base36(fnv(name)))
}
/// Clip to `n` UTF-16 units, with an ellipsis when cut.
fn clip(s: &str, n: usize) -> String {
    let u: Vec<u16> = s.encode_utf16().collect();
    if u.len() > n {
        let mut v = u[..n - 1].to_vec();
        v.extend("…".encode_utf16());
        String::from_utf16_lossy(&v)
    } else {
        s.to_string()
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
fn gs(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn gs_opt<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
fn name_or_index(v: &Value) -> String {
    let name = gs(v, "name");
    if !name.is_empty() { name } else { format!("#{}", v.get("index").and_then(Value::as_i64).unwrap_or(0) + 1) }
}

/// `idsProblems(result, { t, severity, perSpec, total, setKey })`.
#[allow(clippy::too_many_arguments)]
pub fn ids_problems(
    result: &Value,
    t: &dyn Fn(&str, Option<&Value>) -> String,
    severity: &str,
    per_spec: usize,
    total: usize,
    set_key: &str,
) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    if !result.is_object() {
        return out;
    }
    let specs = result.get("specs").and_then(Value::as_array).cloned().unwrap_or_default();
    for s in &specs {
        let sk = format!("{set_key}:{}", spec_key(s));
        let name = clip(&name_or_index(s), 80);
        let about_spec = json!([{ "kind": "ids", "id": sk, "label": name }]);
        if s.get("specFailure").is_some_and(truthy) {
            let mut vars = Map::new();
            vars.insert("spec".into(), json!(name));
            vars.insert("req".into(), json!(clip(&gs(s, "applicabilityText"), 200)));
            let vars = Value::Object(vars);
            let sf_obj = s.get("specFailure").cloned().unwrap_or(Value::Null);
            let code = format!("ids.{}", gs(&sf_obj, "code"));
            out.push(json!({
                "id": format!("{sk}:none"), "code": code, "severity": severity,
                "msg": { "key": "ids.p.spec.none", "vars": vars },
                "text": t("ids.p.spec.none", Some(&vars)),
                "about": about_spec, "source": { "name": name }
            }));
        }
        let mut listed = 0usize;
        let mut rows = 0usize;
        let failures = s.get("failures").and_then(Value::as_array).cloned().unwrap_or_default();
        for f in &failures {
            if rows >= per_spec || out.len() >= total {
                break;
            }
            let fname = gs(f, "name");
            let cls = gs(f, "cls");
            let ty = gs(f, "type");
            let base = if !cls.is_empty() { cls } else { ty };
            let el = if !fname.is_empty() { format!("{base} “{}”", clip(&fname, 60)) } else { base };
            let fid = f.get("id").and_then(Value::as_i64).unwrap_or(0);
            let guid = gs(f, "guid");
            let idref = if !guid.is_empty() { guid.clone() } else { format!("#{fid}") };
            let about = json!([{ "kind": "element", "id": idref, "label": if el.is_empty() { format!("#{fid}") } else { el.clone() } }]);
            listed += 1;
            let facets = f.get("facets").and_then(Value::as_array).cloned().unwrap_or_default();
            for fc in &facets {
                let found_raw: Vec<String> = fc
                    .get("found")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|x| match x {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    })
                    .collect();
                let found_joined = found_raw.join(", ");
                let found = clip(&found_joined, 200);
                let code = gs(fc, "code");
                let kind = gs(fc, "kind").to_lowercase();
                let facet_word = t(&format!("ids.facet.{kind}"), None);
                let mut vars = Map::new();
                vars.insert("spec".into(), json!(name));
                vars.insert("facet".into(), json!(facet_word));
                vars.insert("req".into(), json!(clip(&gs(fc, "text"), 200)));
                vars.insert("found".into(), json!(if found.is_empty() { "–".to_string() } else { found.clone() }));
                vars.insert("el".into(), json!(if el.is_empty() { format!("#{fid}") } else { el.clone() }));
                vars.insert("fh".into(), json!(fnv(&found) % 1_000_003));
                let vars = Value::Object(vars);
                let idx = fc.get("index").and_then(Value::as_i64).unwrap_or(0);
                let idxs = if idx < 0 { "x".to_string() } else { idx.to_string() };
                out.push(json!({
                    "id": format!("{sk}:{idxs}:{idref}"), "code": format!("ids.{code}"), "severity": severity,
                    "msg": { "key": format!("ids.p.{code}"), "vars": vars },
                    "text": t(&format!("ids.p.{code}"), Some(&vars)),
                    "about": about, "source": { "name": name }
                }));
                rows += 1;
            }
        }
        let failed = s.get("failed").and_then(Value::as_i64).unwrap_or(0);
        if failed > listed as i64 {
            let mut vars = Map::new();
            vars.insert("spec".into(), json!(name));
            vars.insert("n".into(), json!(failed - listed as i64));
            let vars = Value::Object(vars);
            out.push(json!({
                "id": format!("{sk}:more"), "code": "ids.more", "severity": "note",
                "msg": { "key": "ids.p.more", "vars": vars },
                "text": t("ids.p.more", Some(&vars)),
                "about": about_spec, "source": { "name": name }
            }));
        }
    }
    out
}

/// `idsSummary(result, { title, version, author, date, file, text })`: the report's check set.
#[allow(clippy::too_many_arguments)]
pub fn ids_summary(
    result: Option<&Value>,
    title: Option<&str>,
    version: Option<&str>,
    author: Option<&str>,
    date: Option<&str>,
    file: Option<&str>,
    text: Option<&str>,
) -> Value {
    let Some(result) = result.filter(|v| truthy(v)) else { return Value::Null };
    let info = result.get("info").filter(|v| truthy(v)).cloned().unwrap_or_else(|| json!({}));
    let pick = |a: Option<&str>, b: &str, c: &str| -> String {
        if let Some(x) = a.filter(|x| !x.is_empty()) {
            x.to_string()
        } else if !b.is_empty() {
            b.to_string()
        } else {
            c.to_string()
        }
    };
    let file_s = file.unwrap_or("");
    let inf = |k: &str| gs(&info, k);
    let title_v = pick(title, &inf("title"), file_s);
    let version_v = pick(version, &inf("version"), "");
    let author_v = pick(author, &inf("author"), "");
    let date_v = pick(date, &inf("date"), "");
    let hash = if text.is_some_and(|s| !s.is_empty()) { ids_hash(text.unwrap_or("")) } else { String::new() };
    let specs: Vec<Value> = result
        .get("specs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|s| {
            json!({
                "name": name_or_index(s), "status": s.get("status").cloned().unwrap_or(json!("")),
                "applicable": s.get("applicable").cloned().unwrap_or(json!(0)),
                "passed": s.get("passed").cloned().unwrap_or(json!(0)),
                "failed": s.get("failed").cloned().unwrap_or(json!(0))
            })
        })
        .collect();
    let _ = gs_opt(result, "schema");
    json!({
        "kind": "ids", "title": title_v, "version": version_v, "author": author_v, "date": date_v,
        "file": file_s, "schema": gs(result, "schema"), "hash": hash, "specs": specs
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids_access::IfcSource;
    use crate::ids_check::check_ids;
    use crate::ids_ids::read_ids;
    use crate::ifc_schema::{Schema, schema_for};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    #[derive(Clone)]
    struct Fake {
        schema: Schema,
        inst: BTreeMap<i64, (String, Vec<(String, Value)>)>,
    }
    impl Fake {
        fn new() -> Self {
            Fake { schema: schema_for("IFC4"), inst: BTreeMap::new() }
        }
        fn add(&mut self, id: i64, ty: &str, attrs: Value) {
            self.inst.insert(id, (ty.to_string(), attrs.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())).collect()));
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
        fn types_present(&self) -> Option<Vec<String>> {
            let mut v: Vec<String> = self.inst.values().map(|(t, _)| t.clone()).collect();
            v.sort();
            v.dedup();
            Some(v)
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
        f.add(1, "IFCWALL", json!({ "GlobalId": "g1", "Name": lbl("W1"), "PredefinedType": ev("SOLIDWALL") }));
        f.add(2, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("FireRating"), "NominalValue": lbl("2HR") }));
        f.add(3, "IFCPROPERTYSET", json!({ "GlobalId": "g3", "Name": "Pset_Common", "HasProperties": [r(2)] }));
        f.add(4, "IFCRELDEFINESBYPROPERTIES", json!({ "GlobalId": "g4", "RelatedObjects": [r(1)], "RelatingPropertyDefinition": r(3) }));
        f.add(
            5,
            "IFCWALLTYPE",
            json!({ "GlobalId": "g5", "Name": "WT", "PredefinedType": ev("USERDEFINED"), "ElementType": lbl("LOADBEARING") }),
        );
        f.add(6, "IFCRELDEFINESBYTYPE", json!({ "GlobalId": "g6", "RelatedObjects": [r(1)], "RelatingType": r(5) }));
        f.add(
            16,
            "IFCWALL",
            json!({ "GlobalId": "g16", "Name": lbl("W2"), "PredefinedType": ev("USERDEFINED"), "ObjectType": lbl("WALLOBJ") }),
        );
        f.add(60, "IFCWALL", json!({ "GlobalId": "g60", "Name": lbl("W3"), "PredefinedType": ev("NOTDEFINED") }));
        f.add(61, "IFCWALLTYPE", json!({ "GlobalId": "g61", "Name": "WT2", "PredefinedType": ev("SOLIDWALL") }));
        f.add(62, "IFCRELDEFINESBYTYPE", json!({ "GlobalId": "g62", "RelatedObjects": [r(60)], "RelatingType": r(61) }));
        f.add(70, "IFCWALL", json!({ "GlobalId": "g70", "Name": lbl("W4"), "PredefinedType": ev("SOLIDWALL") }));
        f.add(72, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("FireRating"), "NominalValue": lbl("2HR") }));
        f.add(71, "IFCPROPERTYSET", json!({ "GlobalId": "g71", "Name": "Pset_Common", "HasProperties": [r(72)] }));
        f.add(
            73,
            "IFCRELDEFINESBYPROPERTIES",
            json!({ "GlobalId": "g73", "RelatedObjects": [r(70)], "RelatingPropertyDefinition": r(71) }),
        );
        f
    }
    const IDS: &str = r#"<ids><info><title>Check</title><version>1.0</version><author>me</author><date>2026-01-02</date></info><specifications>
<specification name="Walls" identifier="WALLS-1" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements>
<property dataType="IFCLABEL"><propertySet><simpleValue>Pset_Common</simpleValue></propertySet><baseName><simpleValue>FireRating</simpleValue></baseName><value><xs:restriction base="xs:string"><xs:enumeration value="2HR"/></xs:restriction></value></property>
<entity><name><simpleValue>IFCWALL</simpleValue></name><predefinedType><simpleValue>SOLIDWALL</simpleValue></predefinedType></entity>
</requirements></specification>
<specification name="NoSlab" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCSLAB</simpleValue></name></entity></applicability><requirements><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></requirements></specification>
<specification name="BadName" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements><material><value><simpleValue>Concrete</simpleValue></value></material></requirements></specification>
</specifications></ids>"#;

    #[test]
    fn ids_problems_session_oracle() {
        // oracle: node on app/ids/problems.js + session.js with the fake file and IDS above
        let ids = read_ids(IDS).expect("ids");
        let f = fake();
        let res = check_ids(&ids, &f, 20000, &|| 1234.0);
        let t = |k: &str, v: Option<&Value>| default_text(k, v);
        let probs = ids_problems(&res, &t, "warning", 1000, 4800, "ids");
        assert_eq!(probs.len(), 9);
        assert_eq!(
            probs[0],
            json!({
                "id": "ids:WALLS-1:1:g1", "code": "ids.predefined", "severity": "warning",
                "msg": { "key": "ids.p.predefined", "vars": { "spec": "Walls", "facet": "ids.facet.entity", "req": "IFCWALL [SOLIDWALL]", "found": "IFCWALL [LOADBEARING]", "el": "IfcWall “W1”", "fh": 341260 } },
                "text": "ids.p.predefined {\"spec\":\"Walls\",\"facet\":\"ids.facet.entity\",\"req\":\"IFCWALL [SOLIDWALL]\",\"found\":\"IFCWALL [LOADBEARING]\",\"el\":\"IfcWall “W1”\",\"fh\":341260}",
                "about": [{ "kind": "element", "id": "g1", "label": "IfcWall “W1”" }], "source": { "name": "Walls" }
            })
        );
        assert_eq!(probs[1]["id"], json!("ids:WALLS-1:0:g16"));
        assert_eq!(probs[1]["code"], json!("ids.novalue"));
        assert_eq!(probs[1]["msg"]["vars"]["found"], json!("–"));
        assert_eq!(probs[1]["msg"]["vars"]["fh"], json!(129763));
        assert_eq!(probs[2]["id"], json!("ids:WALLS-1:1:g16"));
        assert_eq!(probs[2]["msg"]["vars"]["found"], json!("IFCWALL [WALLOBJ]"));
        assert_eq!(probs[2]["msg"]["vars"]["fh"], json!(911933));
        assert_eq!(probs[8]["id"], json!("ids:s2-1nhr3q3:0:g70"));
        assert_eq!(probs[8]["code"], json!("ids.novalue"));
        assert_eq!(
            probs[8]["msg"]["vars"],
            json!({ "spec": "BadName", "facet": "ids.facet.material", "req": "Concrete", "found": "–", "el": "IfcWall “W4”", "fh": 129763 })
        );
        assert_eq!(probs[8]["about"], json!([{ "kind": "element", "id": "g70", "label": "IfcWall “W4”" }]));
        let p2 = ids_problems(&res, &t, "warning", 1, 5, "x");
        assert_eq!(p2.len(), 5);
        assert_eq!(p2[0]["id"], json!("x:WALLS-1:1:g1"));
        assert_eq!(
            p2[1],
            json!({
                "id": "x:WALLS-1:more", "code": "ids.more", "severity": "note",
                "msg": { "key": "ids.p.more", "vars": { "spec": "Walls", "n": 2 } },
                "text": "ids.p.more {\"spec\":\"Walls\",\"n\":2}",
                "about": [{ "kind": "ids", "id": "x:WALLS-1", "label": "Walls" }], "source": { "name": "Walls" }
            })
        );
        assert_eq!(p2[2]["id"], json!("x:s1-1wy69vu:none"));
        assert_eq!(p2[2]["code"], json!("ids.spec.none"));
        assert_eq!(p2[2]["msg"], json!({ "key": "ids.p.spec.none", "vars": { "spec": "NoSlab", "req": "IFCSLAB" } }));
        assert_eq!(p2[3]["id"], json!("x:s2-1nhr3q3:0:g1"));
        assert_eq!(p2[4]["id"], json!("x:s2-1nhr3q3:more"));
        assert_eq!(p2[4]["msg"]["vars"], json!({ "spec": "BadName", "n": 3 }));
        // summary
        let sum = ids_summary(Some(&res), None, None, None, None, Some("m.ifc"), Some(IDS));
        assert_eq!(
            sum,
            json!({
                "kind": "ids", "title": "Check", "version": "1.0", "author": "me", "date": "2026-01-02", "file": "m.ifc",
                "schema": "IFC4", "hash": "cc53-168127411a0295",
                "specs": [
                    { "name": "Walls", "status": "fail", "applicable": 4, "passed": 1, "failed": 3 },
                    { "name": "NoSlab", "status": "fail", "applicable": 0, "passed": 0, "failed": 0 },
                    { "name": "BadName", "status": "fail", "applicable": 4, "passed": 0, "failed": 4 }
                ]
            })
        );
        assert_eq!(ids_summary(None, None, None, None, None, None, None), Value::Null);
        // session
        use crate::ids_session::IdsSession;
        let tbox: Box<dyn Fn(&str, Option<&Value>) -> String> = Box::new(|k, v| default_text(k, v));
        let mut s = IdsSession::new(tbox, "ids", "warning");
        let rec = s.use_record(&json!({ "name": "m.ifc", "hash": crate::ids_record::ids_hash(IDS), "text": IDS }));
        assert_eq!(rec["name"], json!("m.ifc"));
        let f2 = fake();
        let run = s.run(&|| Ok(Some(Box::new(f2.clone()) as Box<dyn IfcSource>)));
        assert_eq!(run.len(), 9);
        assert_eq!(run[0]["id"], json!("ids:WALLS-1:1:g1"));
        assert!(!s.changed);
        assert_eq!(s.error, "");
        assert_eq!(s.ifc_error, "");
        assert_eq!(s.summary(), sum);
        let view = s.view();
        assert_eq!(view["title"], json!("ids.file {\"title\":\"Check\",\"file\":\"m.ifc\"}"));
        assert_eq!(
            view["meta"],
            json!(["ids.meta.version {\"v\":\"1.0\"}", "ids.meta.author {\"who\":\"me\"}", "ids.meta.date {\"date\":\"2026-01-02\"}"])
        );
        assert_eq!(view["error"], json!(""));
        assert_eq!(view["ifcError"], json!(""));
        assert_eq!(view["issues"], json!([]));
        assert_eq!(view["sum"], json!("ids.sum {\"pass\":0,\"n\":3,\"failed\":7}"));
        assert_eq!(view["changed"], json!(""));
        assert_eq!(
            view["specs"],
            json!([
                { "name": "Walls", "status": "fail", "line": "ids.spec.counts {\"applicable\":4,\"failed\":3}", "mismatch": "" },
                { "name": "NoSlab", "status": "fail", "line": "ids.spec.none", "mismatch": "" },
                { "name": "BadName", "status": "fail", "line": "ids.spec.counts {\"applicable\":4,\"failed\":4}", "mismatch": "" }
            ])
        );
        // changed hash
        let mut s2 = IdsSession::new(Box::new(|k, v| default_text(k, v)), "ids", "warning");
        s2.use_record(&json!({ "name": "m.ifc", "hash": "cc53-00000000000000", "text": IDS }));
        let f3 = fake();
        let run2 = s2.run(&|| Ok(Some(Box::new(f3.clone()) as Box<dyn IfcSource>)));
        assert_eq!(run2.len(), 9);
        assert!(s2.changed);
        assert_eq!(s2.view()["changed"], json!("ids.changed {\"hash\":\"cc53-00000000000000\"}"));
        // load errors, empty IDS, no IFC, throwing ifc
        let mut s3 = IdsSession::new(Box::new(|k, v| default_text(k, v)), "ids", "warning");
        let err = s3.load("<x/>", "bad").err().map(|e| e.message()).unwrap_or_default();
        assert_eq!(err, "This is not an IDS file (its root element is <x>, not <ids>)");
        s3.use_record(&json!({ "name": "x", "hash": "", "text": "<ids><info><title>T</title></info><specifications/></ids>" }));
        assert_eq!(s3.run(&|| Ok(None)), Vec::<Value>::new());
        assert_eq!(s3.error, "");
        let v3 = s3.view();
        assert_eq!(v3["title"], json!("ids.file {\"title\":\"T\",\"file\":\"x\"}"));
        assert_eq!(v3["meta"], json!([]));
        assert_eq!(v3["issues"], json!(["ids.issue.specs {}"]));
        assert_eq!(v3["sum"], json!(""));
        assert_eq!(v3["specs"], json!([]));
        let mut s4 = IdsSession::new(Box::new(|k, v| default_text(k, v)), "ids", "warning");
        s4.use_record(&json!({ "name": "m.ifc", "hash": "", "text": IDS }));
        let run4 = s4.run(&|| Err("no ifc".to_string()));
        assert_eq!(run4, Vec::<Value>::new());
        assert_eq!(s4.ifc_error, "no ifc");
    }
}
