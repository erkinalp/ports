//! The page-content writer half against the 0.16.0 JS oracle (`base-content.js` `objectRange`/`transformEdits`/
//! `recolorEdits`/`deleteEdits`/`runAdvance`/`textEdits`/`objectEdits`/`applyEdits`/`appendContent`/`pathOpBytes`/
//! `nameToken` run under node with pdf-lib; the expected JSON is `tests/data/base-writer-oracle.json`).

use cc_io_markup::base_content::{
    ContentObject, Edit, EditResult, ObjEdit, PageContent, Recolor, append_content, apply_edits, delete_edits, name_token, object_edits,
    object_range, path_op_bytes, read_page, recolor_edits, run_advance, text_edits, transform_edits,
};
use cc_io_markup::libdoc::{LibDoc, decode_stream};
use cc_io_markup::obj::{Dict, Obj};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

fn data_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

fn oracle() -> Value {
    let bytes = std::fs::read(data_path("base-writer-oracle.json")).expect("oracle json");
    serde_json::from_slice(&bytes).expect("oracle json parses")
}

fn doc(name: &str) -> LibDoc {
    let bytes = std::fs::read(data_path(name)).expect("fixture");
    LibDoc::parse(&bytes).expect("fixture parses")
}

fn norm(v: &Value) -> Value {
    match v {
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            match serde_json::Number::from_f64(x) {
                Some(n) => Value::Number(n),
                None => Value::Null,
            }
        }
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
        x => x.clone(),
    }
}

fn short(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 160 { format!("{}...", s.get(..160).unwrap_or(&s)) } else { s }
}

fn diff(a: &Value, b: &Value, path: &str, out: &mut Option<String>) {
    if out.is_some() {
        return;
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (k, v) in x {
                match y.get(k) {
                    Some(w) => diff(v, w, &format!("{path}.{k}"), out),
                    None => *out = Some(format!("{path}.{k}: missing on the right; left={}", short(v))),
                }
                if out.is_some() {
                    return;
                }
            }
            for (k, w) in y {
                if !x.contains_key(k) {
                    *out = Some(format!("{path}.{k}: missing on the left; right={}", short(w)));
                    return;
                }
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                *out = Some(format!("{path}: length {} vs {}", x.len(), y.len()));
                return;
            }
            for (i, (v, w)) in x.iter().zip(y).enumerate() {
                diff(v, w, &format!("{path}[{i}]"), out);
                if out.is_some() {
                    return;
                }
            }
        }
        _ => {
            if a != b {
                *out = Some(format!("{path}: left={} right={}", short(a), short(b)));
            }
        }
    }
}

fn assert_json_eq(got: &Value, want: &Value, what: &str) {
    let mut out = None;
    diff(&norm(got), &norm(want), "$", &mut out);
    if let Some(d) = out {
        panic!("{what}: {d}");
    }
}

fn find_object<'a>(pc: &'a PageContent, key: &str) -> &'a ContentObject {
    let idx = *pc.by_key.get(key).unwrap_or_else(|| panic!("object {key} missing"));
    pc.objects.get(idx).unwrap_or_else(|| panic!("object {key} out of range"))
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|b| char::from(*b)).collect()
}

fn latin1_bytes(v: &Value) -> Vec<u8> {
    v.as_str().unwrap_or_default().chars().map(|ch| u8::try_from(u32::from(ch)).unwrap_or(0)).collect()
}

fn matrix(v: &Value) -> [f64; 6] {
    let a = v.as_array().expect("matrix array");
    let mut m = [0.0; 6];
    for (i, x) in a.iter().take(6).enumerate() {
        m[i] = x.as_f64().expect("matrix number");
    }
    m
}

fn obj_edit(arg: &Value) -> ObjEdit {
    let t = arg.get("t").filter(|v| !v.is_null()).map(matrix);
    let mut nodes: HashMap<usize, Vec<f64>> = HashMap::new();
    if let Some(m) = arg.get("nodes").and_then(Value::as_object) {
        for (k, v) in m {
            let i = k.parse::<usize>().expect("node index");
            let vals = v.as_array().expect("node values").iter().map(|x| x.as_f64().expect("node number")).collect();
            nodes.insert(i, vals);
        }
    }
    ObjEdit {
        t,
        nodes,
        stroke: arg.get("stroke").and_then(Value::as_str).map(String::from),
        fill: arg.get("fill").and_then(Value::as_str).map(String::from),
        lw: arg.get("lw").and_then(Value::as_f64),
        del: arg.get("del").and_then(Value::as_bool).unwrap_or(false),
        text: arg.get("text").and_then(Value::as_str).map(String::from),
        fb_name: arg.get("fbName").and_then(Value::as_str).map(String::from),
        img_name: arg.get("imgName").and_then(Value::as_str).map(String::from),
        img_w: arg.get("imgW").and_then(Value::as_f64),
        img_h: arg.get("imgH").and_then(Value::as_f64),
    }
}

fn build(pc: &PageContent, obj: &ContentObject, op: &str, arg: &Value) -> EditResult {
    match op {
        "transform" => transform_edits(pc, obj, &matrix(&arg["t"])),
        "recolor" => {
            let r = Recolor {
                stroke: arg.get("stroke").and_then(Value::as_str).map(String::from),
                fill: arg.get("fill").and_then(Value::as_str).map(String::from),
                lw: arg.get("lw").and_then(Value::as_f64),
            };
            recolor_edits(pc, obj, &r)
        }
        "delete" => delete_edits(pc, obj),
        "text" => text_edits(pc, obj, arg["str"].as_str().expect("str")),
        "object" => object_edits(pc, obj, &obj_edit(arg)),
        _ => panic!("unknown edit op {op}"),
    }
}

fn edit_json(e: &Edit) -> Value {
    json!({"key": e.key, "s": e.s, "e": e.e, "bytes": latin1(&e.bytes), "use": e.use_id})
}

fn result_json(r: &EditResult) -> Value {
    let edits: Vec<Value> = r.edits.iter().map(edit_json).collect();
    let runs = match &r.runs {
        None => Value::Null,
        Some(rs) => Value::Array(rs.iter().map(|x| json!({"text": x.text, "have": x.have})).collect()),
    };
    let missing: String = r.missing.iter().collect();
    json!({
        "edits": edits,
        "refused": r.refused,
        "missing": missing,
        "runs": runs,
    })
}

fn xobj_snap(doc: &LibDoc, res: Option<&Dict>, depth: usize) -> Value {
    if depth > 12 {
        return Value::Null;
    }
    let mut map: BTreeMap<String, Value> = BTreeMap::new();
    let Some(xd) = res.and_then(|r| r.get("XObject")).map(|o| doc.lookup(o)).and_then(Obj::as_dict) else {
        return Value::Object(Map::new());
    };
    for (name, v) in &xd.0 {
        let Obj::Stream(st) = doc.lookup(v) else { continue };
        let sub = match st.dict.get("Subtype").map(|o| doc.lookup(o)) {
            Some(Obj::Name(n)) => n.as_str(),
            _ => "",
        };
        if sub == "Form" {
            let b = match decode_stream(st) {
                Some(b) => Value::String(latin1(&b)),
                None => Value::Null,
            };
            let own = match st.dict.get("Resources").map(|o| doc.lookup(o)) {
                Some(Obj::Dict(d)) => Some(d),
                _ => None,
            };
            let nested = xobj_snap(doc, own.or(res), depth + 1);
            map.insert(name.clone(), json!({"subtype": "Form", "bytes": b, "xobjects": nested}));
        } else {
            let subname = if sub.is_empty() { "other" } else { sub };
            map.insert(name.clone(), json!({"subtype": subname}));
        }
    }
    let mut out = Map::new();
    for (k, v) in map {
        out.insert(k, v);
    }
    Value::Object(out)
}

fn snapshot(doc: &LibDoc, page_index: usize) -> Value {
    let pages = doc.pages();
    let Some(page_ref) = pages.get(page_index).copied() else {
        return json!({"pageContents": [], "xobjects": {}});
    };
    let Some(page_dict) = doc.get(page_ref).and_then(Obj::as_dict) else {
        return json!({"pageContents": [], "xobjects": {}});
    };
    let parts = cc_io_markup::base_content::content_streams(doc, page_dict);
    let mut page_contents: Vec<Value> = Vec::new();
    for p in parts {
        let bytes = match &p.stream {
            Obj::Stream(s) => decode_stream(s),
            _ => None,
        };
        page_contents.push(match bytes {
            Some(b) => Value::String(latin1(&b)),
            None => Value::Null,
        });
    }
    let res = doc.inherited(page_dict, "Resources").and_then(Obj::as_dict);
    let xobjects = xobj_snap(doc, res, 0);
    json!({"pageContents": page_contents, "xobjects": xobjects})
}

fn apply_steps(pc: &PageContent, steps: &[Value]) -> Vec<Edit> {
    let mut edits: Vec<Edit> = Vec::new();
    for step in steps {
        if let Some(raw) = step.get("raw") {
            edits.push(Edit {
                key: raw["key"].as_str().expect("key").to_string(),
                s: raw["s"].as_u64().expect("s") as usize,
                e: raw["e"].as_u64().expect("e") as usize,
                bytes: latin1_bytes(&raw["bytes"]),
                use_id: raw.get("use").and_then(Value::as_u64).map(|x| x as usize),
            });
        } else {
            let object = step["object"].as_str().expect("object");
            let obj = find_object(pc, object);
            let op = step["op"].as_str().expect("op");
            let arg = step.get("arg").unwrap_or(&Value::Null);
            edits.extend(build(pc, obj, op, arg).edits);
        }
    }
    edits
}

#[test]
fn object_ranges_match_js() {
    let o = oracle();
    let d = doc("base-content-1.pdf");
    let pc = read_page(&d, 0).expect("page");
    let ranges = o["ranges"].as_object().expect("ranges");
    assert!(!ranges.is_empty());
    for (key, want) in ranges {
        let obj = find_object(&pc, key);
        let rg = object_range(&pc, obj).unwrap_or_else(|| panic!("range {key}"));
        let got = json!({"key": rg.content.key, "s": rg.s, "e": rg.e});
        assert_json_eq(&got, want, &format!("range {key}"));
    }
}

#[test]
fn run_advance_matches_js() {
    let o = oracle();
    let d = doc("base-content-1.pdf");
    let pc = read_page(&d, 0).expect("page");
    for c in o["runAdvance"].as_array().expect("runAdvance") {
        let obj = find_object(&pc, c["object"].as_str().expect("object"));
        let bytes = latin1_bytes(&c["bytes"]);
        let got = run_advance(obj, &bytes);
        let want = c["adv"].as_f64().expect("adv");
        assert!((got - want).abs() < 1e-9, "runAdvance {}: {got} vs {want}", c["object"]);
    }
}

#[test]
fn name_token_matches_js() {
    let o = oracle();
    for c in o["nameToken"].as_array().expect("nameToken") {
        let name = c["name"].as_str().expect("name");
        let want = c["token"].as_str().expect("token");
        assert_eq!(name_token(name), want, "nameToken {name:?}");
    }
}

#[test]
fn path_op_bytes_match_js() {
    let o = oracle();
    for c in o["pathOpBytes"].as_array().expect("pathOpBytes") {
        let op = c["op"].as_str().expect("op");
        let v: Vec<f64> = c["v"].as_array().expect("v").iter().map(|x| x.as_f64().expect("v num")).collect();
        let u = matrix(&c["U"]);
        let got = latin1(&path_op_bytes(op, &v, &u));
        let want = c["bytes"].as_str().expect("bytes");
        assert_eq!(got, want, "pathOpBytes {op} {v:?}");
    }
}

#[test]
fn edit_builders_match_js() {
    let o = oracle();
    let d = doc("base-content-1.pdf");
    let pc = read_page(&d, 0).expect("page");
    let cases = o["edits"].as_array().expect("edits");
    assert!(!cases.is_empty());
    for c in cases {
        let id = c["id"].as_str().expect("id");
        let obj = find_object(&pc, c["object"].as_str().expect("object"));
        let op = c["op"].as_str().expect("op");
        let arg = c.get("arg").unwrap_or(&Value::Null);
        let got = result_json(&build(&pc, obj, op, arg));
        assert_json_eq(&got, &c["result"], id);
    }
}

#[test]
fn apply_edits_matches_js() {
    let o = oracle();
    for entry in o["apply"].as_array().expect("apply") {
        let id = entry["id"].as_str().expect("id");
        let fixture = entry.get("fixture").and_then(Value::as_str).unwrap_or("base-content-1.pdf");
        let page = entry.get("page").and_then(Value::as_u64).unwrap_or(0) as usize;
        let mut d = doc(fixture);
        let pc = read_page(&d, page).expect("page");
        let steps = entry["steps"].as_array().expect("steps");
        let edits = apply_steps(&pc, steps);
        let res = apply_edits(&mut d, &pc, &edits);
        if let Some(err) = entry.get("error").and_then(Value::as_str) {
            // the JS splice throws on overlapping edits; the Rust splice refuses with the same words
            assert!(err.contains("overlapping"), "{id}: unexpected JS error {err}");
            assert_eq!(res.refused.as_deref(), Some("overlapping edits"), "{id} overlap refusal");
            continue;
        }
        let want_changed: Vec<String> =
            entry["changed"].as_array().expect("changed").iter().map(|v| v.as_str().expect("changed str").to_string()).collect();
        assert_eq!(res.changed, want_changed, "{id} changed");
        let want_refused = entry["refused"].as_str().map(str::to_string);
        assert_eq!(res.refused, want_refused, "{id} refused");
        let saved = d.save();
        let d2 = LibDoc::parse(&saved).unwrap_or_else(|e| panic!("{id}: saved PDF parses: {e}"));
        let got = snapshot(&d2, page);
        assert_json_eq(&got, &entry["snapshot"], &format!("{id} snapshot"));
        if let Some(extra) = entry.get("extra").and_then(Value::as_array) {
            let extra_pages = entry["extraPages"].as_array().expect("extraPages");
            for (i, want) in extra.iter().enumerate() {
                let p = extra_pages.get(i).and_then(Value::as_u64).unwrap_or(1) as usize;
                let got = snapshot(&d2, p);
                assert_json_eq(&got, want, &format!("{id} page {p} snapshot"));
            }
        }
    }
}

#[test]
fn append_content_matches_js() {
    let o = oracle();
    for c in o["append"].as_array().expect("append") {
        let id = c["id"].as_str().expect("id");
        let fixture = c["fixture"].as_str().expect("fixture");
        let page = c["page"].as_u64().expect("page") as usize;
        let bytes = latin1_bytes(&c["bytes"]);
        let mut d = doc(fixture);
        append_content(&mut d, page, &bytes).unwrap_or_else(|e| panic!("{id}: append: {e}"));
        let saved = d.save();
        let d2 = LibDoc::parse(&saved).unwrap_or_else(|e| panic!("{id}: saved PDF parses: {e}"));
        let got = snapshot(&d2, page);
        assert_json_eq(&got, &c["snapshot"], &format!("{id} snapshot"));
    }
    let mut d = doc("base-plain.pdf");
    assert!(append_content(&mut d, 9, b"x").is_err(), "append on a missing page is an error");
}
