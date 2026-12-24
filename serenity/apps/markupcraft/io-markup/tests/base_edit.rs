//! The page-content edits against the 0.16.0 JS oracle (`base-edit.js` run under node with pdf-lib; the expected
//! JSON is `tests/data/base-edit-oracle.json`, the uploaded fixtures `base-*.pdf` and the generated
//! `base-edit-curve.pdf`).

use cc_io_markup::base_content::{Matrix, PageContent, PathSeg, read_page};
use cc_io_markup::base_edit::{
    Added, BaseState, LIMITS_PDF_CHARS, Node, ShownItem, Working, added_bytes, box_of, build_working, clean_base, clean_pasted,
    content_from_list, empty_base, flatten_d_steps, hit_test, in_rect, is_empty_base, move_node, nodes_of, object_geom, outline,
    page_edits, pasted_d, path_seg_json, shown, to_b64, with_added, with_delete, with_move, with_nodes, with_patch, with_picture,
};
use cc_io_markup::libdoc::LibDoc;
use cc_io_markup::obj::{Dict, Obj};
use cc_markup::shapes::{ImageItem, Item, PathItem, Seg, TextItem};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

fn data_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

fn oracle() -> Value {
    let bytes = std::fs::read(data_path("base-edit-oracle.json")).expect("oracle json");
    serde_json::from_slice(&bytes).expect("oracle json parses")
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(data_path(name)).expect("fixture")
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
    if s.len() > 200 { format!("{}...", s.get(..200).unwrap_or(&s)) } else { s }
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

fn nums(v: &Value) -> Vec<f64> {
    v.as_array().expect("array").iter().map(|x| x.as_f64().expect("number")).collect()
}

fn matrix6(v: &Value) -> Matrix {
    let a = nums(v);
    assert_eq!(a.len(), 6, "matrix length");
    let mut m = [0.0; 6];
    for (i, x) in a.iter().enumerate() {
        m[i] = *x;
    }
    m
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().expect("array").iter().map(|x| x.as_str().expect("string").to_string()).collect()
}

fn state_of(raw: &Value) -> BaseState {
    clean_base(raw)
}

fn seg_from_value(v: &Value) -> Option<PathSeg> {
    let a = v.as_array()?;
    let g = |i: usize| a.get(i).and_then(Value::as_f64);
    Some(match a.first()?.as_str()? {
        "M" => PathSeg::Move(g(1)?, g(2)?),
        "L" => PathSeg::Line(g(1)?, g(2)?),
        "C" => PathSeg::Curve(g(1)?, g(2)?, g(3)?, g(4)?, g(5)?, g(6)?),
        "Z" => PathSeg::Close,
        _ => return None,
    })
}

fn path_from_json(v: &Value) -> Vec<PathSeg> {
    v.as_array().expect("d array").iter().map(|c| seg_from_value(c).expect("path cmd")).collect()
}

fn nodes_from_json(v: &Value) -> BTreeMap<usize, Vec<f64>> {
    let mut m = BTreeMap::new();
    if let Some(o) = v.as_object() {
        for (k, nums_v) in o {
            m.insert(k.parse::<usize>().expect("node op index"), nums(nums_v));
        }
    }
    m
}

fn added_items(v: &Value) -> Vec<Added> {
    clean_base(&json!({ "add": v })).add
}

fn added_json(list: &[Added]) -> Value {
    Value::Array(list.iter().map(Added::to_json).collect())
}

fn path_item(v: &Value) -> Item {
    let g = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
    let d = g("d")
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|c| match seg_from_value(c).expect("seg") {
            PathSeg::Move(x, y) => Seg::M(x, y),
            PathSeg::Line(x, y) => Seg::L(x, y),
            PathSeg::Curve(a, b, c2, d, e, f) => Seg::C(a, b, c2, d, e, f),
            PathSeg::Close => Seg::Z,
        })
        .collect::<Vec<Seg>>();
    let cap = match g("cap").as_str() {
        Some("round") => "round",
        Some("square") => "square",
        _ => "butt",
    };
    let join = match g("join").as_str() {
        Some("round") => "round",
        Some("bevel") => "bevel",
        _ => "miter",
    };
    let blend = match g("blend").as_str() {
        Some("multiply") => Some("multiply"),
        _ => None,
    };
    let rule = match g("rule").as_str() {
        Some("evenodd") => Some("evenodd"),
        _ => None,
    };
    let dash = v.get("dash").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect());
    Item::Path(PathItem {
        d,
        stroke: g("stroke").as_str().map(str::to_string),
        fill: g("fill").as_str().map(str::to_string),
        w: g("w").as_f64().unwrap_or(0.0),
        alpha: g("alpha").as_f64().unwrap_or(1.0),
        falpha: g("falpha").as_f64().unwrap_or(0.0),
        cap,
        join,
        blend,
        dash,
        rule,
        nopick: false,
        badge: false,
    })
}

fn item_from_json(v: &Value) -> Item {
    match v.get("k").and_then(Value::as_str) {
        Some("path") => path_item(v),
        Some("image") => Item::Image(ImageItem { bbox: [0.0; 4], src: String::new(), rot: 0.0, alpha: 1.0 }),
        _ => Item::Text(TextItem {
            lines: Vec::new(),
            bbox: [0.0; 4],
            size: 0.0,
            bold: false,
            color: String::new(),
            rot: 0.0,
            align: "left",
            valign: "top",
            pad: 0.0,
            lh: 0.0,
            alpha: 1.0,
            badge: false,
        }),
    }
}

fn load_pc(name: &str, page: usize) -> (LibDoc, PageContent) {
    let doc = LibDoc::parse(&fixture(name)).expect("fixture parses");
    let pc = read_page(&doc, page).expect("page reads");
    (doc, pc)
}

#[test]
fn clean_base_matches_js() {
    let o = oracle();
    for case in o["cleanBase"].as_array().expect("cleanBase") {
        let input = &case["input"];
        let got = clean_base(input).to_json();
        assert_json_eq(&got, &case["out"], &format!("cleanBase {}", case["name"].as_str().unwrap_or("")));
    }
}

#[test]
fn clean_pasted_and_pasted_d_match_js() {
    let o = oracle();
    for case in o["cleanPasted"].as_array().expect("cleanPasted") {
        let n = case["n"].as_u64().unwrap_or(0) as usize;
        let got = clean_pasted(&case["input"], n).map(|p| Added::Pdf(p).to_json()).unwrap_or(Value::Null);
        assert_json_eq(&got, &case["out"], &format!("cleanPasted {}", case["name"].as_str().unwrap_or("")));
    }
    for case in o["pastedD"].as_array().expect("pastedD") {
        let p = clean_pasted(&case["input"], 0).expect("pasted input");
        let got = Value::Array(pasted_d(&p).iter().map(path_seg_json).collect());
        assert_json_eq(&got, &case["out"], &format!("pastedD {}", case["name"].as_str().unwrap_or("")));
    }
}

#[test]
fn with_operations_match_js() {
    let o = oracle();
    for case in o["withOps"].as_array().expect("withOps") {
        let name = case["name"].as_str().unwrap_or("");
        let mut st = state_of(&case["start"]);
        for (si, step) in case["steps"].as_array().expect("steps").iter().enumerate() {
            let op = step["op"].as_str().unwrap_or("");
            st = match op {
                "move" => with_move(Some(&st), &strings(&step["keys"]), &matrix6(&step["T"])),
                "patch" => with_patch(Some(&st), &strings(&step["keys"]), &step["patch"]),
                "delete" => with_delete(Some(&st), &strings(&step["keys"])),
                "added" => with_added(Some(&st), &added_items(&step["items"])),
                "nodes" => with_nodes(Some(&st), step["key"].as_str().unwrap_or(""), &nodes_from_json(&step["nodes"])),
                "picture" => with_picture(Some(&st), step["key"].as_str().unwrap_or(""), step["src"].as_str().unwrap_or("")),
                other => panic!("unknown op {other}"),
            };
            assert_json_eq(&st.to_json(), &step["state"], &format!("withOps {name} step {si} ({op})"));
        }
    }
}

#[test]
fn flatten_d_matches_js() {
    let o = oracle();
    for case in o["flattenD"].as_array().expect("flattenD") {
        let d = path_from_json(&case["d"]);
        let steps = case["steps"].as_u64().unwrap_or(8) as usize;
        let got: Vec<Value> = flatten_d_steps(&d, steps)
            .iter()
            .map(|p| json!({ "points": p.points.iter().map(|q| json!([q[0], q[1]])).collect::<Vec<_>>(), "closed": p.closed }))
            .collect();
        assert_json_eq(&Value::Array(got), &case["out"], &format!("flattenD {}", case["name"].as_str().unwrap_or("")));
    }
}

#[test]
fn object_geom_matches_js() {
    let o = oracle();
    let mut cache: HashMap<String, (LibDoc, PageContent)> = HashMap::new();
    for case in o["objectGeom"].as_array().expect("objectGeom") {
        let fix = case["fixture"].as_str().unwrap_or("").to_string();
        let page = case["page"].as_u64().unwrap_or(0) as usize;
        let (_, pc) = if let Some(v) = cache.get(&fix) {
            (v.0.clone(), v.1.clone())
        } else {
            let loaded = load_pc(&fix, page);
            let r = (loaded.0.clone(), loaded.1.clone());
            cache.insert(fix.clone(), loaded);
            r
        };
        let st = state_of(&case["state"]);
        let key = case["object"].as_str().unwrap_or("");
        let idx = *pc.by_key.get(key).expect("object key");
        let obj = &pc.objects[idx];
        let empty = Default::default();
        let e = st.o.get(key).unwrap_or(&empty);
        let got = Value::Array(object_geom(&pc, obj, e).iter().map(path_seg_json).collect());
        assert_json_eq(&got, &case["out"], &format!("objectGeom {fix} {key}"));
    }
}

#[test]
fn nodes_of_and_move_node_match_js() {
    let o = oracle();
    let mut cache: HashMap<String, PageContent> = HashMap::new();
    for case in o["nodesOf"].as_array().expect("nodesOf") {
        let fix = case["fixture"].as_str().unwrap_or("").to_string();
        let page = case["page"].as_u64().unwrap_or(0) as usize;
        if !cache.contains_key(&fix) {
            let (_, pc) = load_pc(&fix, page);
            cache.insert(fix.clone(), pc);
        }
        let pc = &cache[&fix];
        let st = state_of(&case["state"]);
        let key = case["object"].as_str().unwrap_or("");
        let idx = *pc.by_key.get(key).expect("object key");
        let obj = &pc.objects[idx];
        let empty = Default::default();
        let e = st.o.get(key).unwrap_or(&empty);
        let got = Value::Array(nodes_of(pc, obj, e).iter().map(Node::to_json).collect());
        assert_json_eq(&got, &case["out"], &format!("nodesOf {}", case["name"].as_str().unwrap_or("")));
    }
    for case in o["moveNode"].as_array().expect("moveNode") {
        let fix = case["fixture"].as_str().unwrap_or("").to_string();
        let page = case["page"].as_u64().unwrap_or(0) as usize;
        if !cache.contains_key(&fix) {
            let (_, pc) = load_pc(&fix, page);
            cache.insert(fix.clone(), pc);
        }
        let pc = &cache[&fix];
        let st = state_of(&case["state"]);
        let key = case["object"].as_str().unwrap_or("");
        let idx = *pc.by_key.get(key).expect("object key");
        let obj = &pc.objects[idx];
        let empty = Default::default();
        let e = st.o.get(key).unwrap_or(&empty);
        let all = nodes_of(pc, obj, e);
        let ni = case["nodeIndex"].as_u64().expect("nodeIndex") as usize;
        let node = all.get(ni).expect("node index");
        let to = nums(&case["to"]);
        let got = move_node(pc, obj, e, node, [to[0], to[1]]);
        let mut m = Map::new();
        for (i, v) in &got {
            m.insert(i.to_string(), Value::Array(v.iter().map(|x| json!(x)).collect()));
        }
        assert_json_eq(&Value::Object(m), &case["out"], &format!("moveNode {}", case["name"].as_str().unwrap_or("")));
    }
}

#[test]
fn content_from_list_matches_js() {
    let o = oracle();
    for case in o["contentFromList"].as_array().expect("contentFromList") {
        let list: Vec<Item> = case["list"].as_array().expect("list").iter().map(item_from_json).collect();
        let paper = case["paper"].as_str().unwrap_or("#ffffff");
        let prefix = case["idPrefix"].as_str().unwrap_or("a").to_string();
        let mut k = 0usize;
        let got = content_from_list(&list, paper, &mut |_| {
            let id = format!("{prefix}{k}");
            k += 1;
            id
        });
        let got = match got {
            Some(list) => added_json(&list),
            None => Value::Null,
        };
        assert_json_eq(&got, &case["out"], &format!("contentFromList {}", case["name"].as_str().unwrap_or("")));
    }
}

#[test]
fn added_bytes_matches_js() {
    let o = oracle();
    for case in o["addedBytes"].as_array().expect("addedBytes") {
        let list = added_items(&case["list"]);
        let mut names = HashMap::new();
        if let Some(obj) = case["names"].as_object() {
            for (k, v) in obj {
                names.insert(k.clone(), v.as_str().unwrap_or("").to_string());
            }
        }
        let got = added_bytes(&list, &names);
        let want = case["bytes"].as_str().unwrap_or("").as_bytes().to_vec();
        assert_eq!(got, want, "addedBytes {}", case["name"].as_str().unwrap_or(""));
    }
}

#[test]
fn page_edits_matches_js() {
    let o = oracle();
    for case in o["pageEdits"].as_array().expect("pageEdits") {
        let fix = case["fixture"].as_str().unwrap_or("");
        let page = case["page"].as_u64().unwrap_or(0) as usize;
        let (_, pc) = load_pc(fix, page);
        let st = state_of(&case["state"]);
        let r = page_edits(&pc, &st);
        let got = json!({
            "edits": r.edits.iter().map(|e| {
                let bytes: String = e.bytes.iter().map(|b| char::from(*b)).collect();
                json!({"key": e.key, "s": e.s, "e": e.e, "bytes": bytes, "use": e.use_id})
            }).collect::<Vec<_>>(),
            "refused": r.refused.iter().map(|x| json!({"key": x.key, "why": x.why})).collect::<Vec<_>>(),
            "missing": r.missing.iter().map(|x| json!({"key": x.key, "chars": x.chars.iter().map(|c| c.to_string()).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        });
        assert_json_eq(&got, &case["out"], &format!("pageEdits {}", case["name"].as_str().unwrap_or("")));
    }
}

#[test]
fn shown_hit_rect_box_outline_match_js() {
    let o = oracle();
    let mut cache: HashMap<String, PageContent> = HashMap::new();
    for case in o["shown"].as_array().expect("shown") {
        let name = case["name"].as_str().unwrap_or("");
        let fix = case["fixture"].as_str().unwrap_or("").to_string();
        let page = case["page"].as_u64().unwrap_or(0) as usize;
        if !cache.contains_key(&fix) {
            let (_, pc) = load_pc(&fix, page);
            cache.insert(fix.clone(), pc);
        }
        let pc = &cache[&fix];
        let st = state_of(&case["state"]);
        let kinds = strings(&case["kinds"]);
        let kind_refs: Vec<&str> = kinds.iter().map(|s| s.as_str()).collect();
        let list: Vec<ShownItem> = shown(pc, Some(&st), &kind_refs);
        let got: Vec<Value> = list.iter().map(|it| it.to_json(Some(&st))).collect();
        assert_json_eq(&Value::Array(got), &case["out"], &format!("shown {name}"));
        for hit in case["hits"].as_array().expect("hits") {
            let p = nums(&hit["p"]);
            let tol = hit["tol"].as_f64().unwrap_or(0.0);
            let got = hit_test(&list, [p[0], p[1]], tol).map(|it| it.key.clone());
            let want = hit["out"].as_str().map(str::to_string);
            assert_eq!(got, want, "hitTest {name} at {p:?} tol {tol}");
        }
        for rc in case["rects"].as_array().expect("rects") {
            let r = nums(&rc["r"]);
            let crossing = rc["crossing"].as_bool().unwrap_or(false);
            let got: Vec<Value> =
                in_rect(&list, [r[0], r[1], r[2], r[3]], crossing).iter().map(|it| Value::String(it.key.clone())).collect();
            assert_json_eq(&Value::Array(got), &rc["out"], &format!("inRect {name}"));
        }
        for bc in case["boxes"].as_array().expect("boxes") {
            let keys = strings(&bc["keys"]);
            let sel: Vec<&ShownItem> = list.iter().filter(|it| keys.contains(&it.key)).collect();
            let got = match box_of(&sel) {
                Some(b) => json!([b[0], b[1], b[2], b[3]]),
                None => Value::Null,
            };
            assert_json_eq(&got, &bc["out"], &format!("boxOf {name}"));
        }
        for oc in case["outlines"].as_array().expect("outlines") {
            let keys = strings(&oc["keys"]);
            let sel: Vec<&ShownItem> = list.iter().filter(|it| keys.contains(&it.key)).collect();
            let t = if oc["T"].is_null() { None } else { Some(matrix6(&oc["T"])) };
            let w = oc["w"].as_f64().unwrap_or(1.5);
            let got: Vec<Value> =
                outline(&sel, oc["color"].as_str().unwrap_or("#000000"), t.as_ref(), w).iter().map(|x| x.to_json()).collect();
            assert_json_eq(&Value::Array(got), &oc["out"], &format!("outline {name}"));
        }
    }
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|b| char::from(*b)).collect()
}

/// `s.replace(/McPaste-\d+/g, 'McPaste-X')`
fn norm_name(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    if let Some(i) = rest.find("McPaste-") {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        loop {
            if !rest.starts_with("McPaste-") {
                break;
            }
            let after = &rest[9..];
            let digits = after.bytes().take_while(|b| b.is_ascii_digit()).count();
            if digits > 0 {
                out.push_str("McPaste-X");
                rest = &after[digits..];
            } else {
                let next = rest.find("McPaste-").map(|i| i + 9).unwrap_or(rest.len());
                out.push_str(&rest[..next]);
                rest = &rest[next..];
            }
            if let Some(i) = rest.find("McPaste-") {
                out.push_str(&rest[..i]);
                rest = &rest[i..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn lookup_dict<'a>(doc: &'a LibDoc, v: &'a Obj) -> Option<&'a Dict> {
    doc.lookup(v).as_dict()
}

fn page_summary(doc: &LibDoc, i: usize, content_name: &str) -> Value {
    let pc = read_page(doc, i).expect("built page reads");
    let mut labels: HashMap<usize, String> = HashMap::new();
    let mut objects: Vec<Value> = Vec::new();
    for o in &pc.objects {
        let label = match o.parent {
            None => o.key.clone(),
            Some(pid) => {
                let pl = labels.get(&pid).cloned().unwrap_or_else(|| "?".into());
                let tail = o.key.rsplit('/').next().unwrap_or(&o.key).to_string();
                format!("{pl}/{tail}")
            }
        };
        labels.insert(o.id, label.clone());
        let bbox: Vec<Value> = o.bbox.iter().map(|x| if x.is_finite() { json!(x) } else { Value::Null }).collect();
        let mut item = Map::new();
        item.insert("label".into(), Value::String(label));
        item.insert("kind".into(), Value::String(o.kind.as_str().into()));
        item.insert("bbox".into(), Value::Array(bbox));
        item.insert("ctm".into(), Value::Array(o.ctm.iter().map(|x| json!(x)).collect()));
        item.insert(
            "parent".into(),
            match o.parent {
                Some(pid) => labels.get(&pid).map(|s| Value::String(s.clone())).unwrap_or(Value::Null),
                None => Value::Null,
            },
        );
        item.insert("first".into(), Value::from(o.first));
        item.insert("last".into(), Value::from(o.last));
        match o.kind {
            cc_io_markup::base_content::ObjectKind::Path | cc_io_markup::base_content::ObjectKind::Clip => {
                item.insert("d".into(), Value::Array(o.d.iter().map(path_seg_json).collect()));
                item.insert("paint".into(), o.paint.as_ref().map(|s| Value::String(s.clone())).unwrap_or(Value::Null));
                item.insert("clip".into(), o.clip.as_ref().map(|s| Value::String(s.clone())).unwrap_or(Value::Null));
                item.insert(
                    "lw".into(),
                    match o.kind {
                        cc_io_markup::base_content::ObjectKind::Clip => Value::Null,
                        _ => json!(o.lw),
                    },
                );
                item.insert("strokeRgb".into(), o.stroke_rgb.as_ref().map(|s| Value::String(s.clone())).unwrap_or(Value::Null));
                item.insert("fillRgb".into(), o.fill_rgb.as_ref().map(|s| Value::String(s.clone())).unwrap_or(Value::Null));
                item.insert("evenOdd".into(), Value::Bool(o.even_odd));
            }
            cc_io_markup::base_content::ObjectKind::Text => {
                item.insert("text".into(), Value::String(o.text.clone()));
                item.insert("font".into(), o.font.as_ref().map(|s| Value::String(s.clone())).unwrap_or(Value::Null));
                item.insert("size".into(), json!(o.size));
                item.insert("fontBase".into(), o.info.as_ref().map(|f| Value::String(f.base.clone())).unwrap_or(Value::Null));
            }
            cc_io_markup::base_content::ObjectKind::Image => {
                item.insert("name".into(), o.name.as_ref().map(|s| Value::String(norm_name(s))).unwrap_or(Value::Null));
                item.insert("inline".into(), Value::Bool(o.inline));
            }
            cc_io_markup::base_content::ObjectKind::Form => {
                item.insert("name".into(), o.name.as_ref().map(|s| Value::String(norm_name(s))).unwrap_or(Value::Null));
            }
            _ => {}
        }
        objects.push(Value::Object(item));
    }
    let page_ref = doc.pages()[i];
    let page_dict = doc.get(page_ref).and_then(Obj::as_dict).expect("page dict");
    let mut fonts: Vec<String> = Vec::new();
    let mut xobjects: Vec<Value> = Vec::new();
    if let Some(res) = page_dict.get("Resources").and_then(|v| lookup_dict(doc, v)) {
        if let Some(fd) = res.get("Font").and_then(|v| lookup_dict(doc, v)) {
            for (k, _) in &fd.0 {
                fonts.push(norm_name(k));
            }
        }
        if let Some(xd) = res.get("XObject").and_then(|v| lookup_dict(doc, v)) {
            for (k, v) in &xd.0 {
                let val = doc.lookup(v);
                let d = val.as_dict();
                let subtype = d.and_then(|sd| sd.get("Subtype")).and_then(|s| doc.lookup(s).as_name()).map(str::to_string);
                let mut item = Map::new();
                item.insert("name".into(), Value::String(norm_name(k)));
                item.insert("subtype".into(), subtype.as_ref().map(|s| Value::String(s.clone())).unwrap_or(Value::Null));
                if subtype.as_deref() == Some("Image") {
                    let dim = |key: &str| -> Value {
                        d.and_then(|sd| sd.get(key)).and_then(|v| doc.lookup(v).as_num()).map(|x| json!(x)).unwrap_or(Value::Null)
                    };
                    item.insert("width".into(), dim("Width"));
                    item.insert("height".into(), dim("Height"));
                }
                xobjects.push(Value::Object(item));
            }
        }
    }
    fonts.sort();
    xobjects.sort_by(|a, b| {
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        s(a, "name")
            .cmp(&s(b, "name"))
            .then(s(a, "subtype").cmp(&s(b, "subtype")))
            .then(n(a, "width").partial_cmp(&n(b, "width")).unwrap_or(std::cmp::Ordering::Equal))
            .then(n(a, "height").partial_cmp(&n(b, "height")).unwrap_or(std::cmp::Ordering::Equal))
    });
    let content = pc.contents.get("page").map(|c| norm_name(&latin1(&c.bytes))).unwrap_or_default();
    let _ = content_name;
    json!({
        "content": content,
        "objects": objects,
        "fonts": fonts,
        "xobjects": xobjects,
    })
}

fn working_summary(w: &Working) -> Value {
    let doc = LibDoc::parse(&w.bytes).expect("built bytes parse");
    let page_count = doc.pages().len();
    let pages: Vec<Value> = (0..page_count).map(|i| page_summary(&doc, i, &format!("page{i}"))).collect();
    json!({
        "refused": w.refused.iter().map(|x| json!({"page": x.page, "key": x.key, "why": x.why})).collect::<Vec<_>>(),
        "missing": w.missing.iter().map(|x| json!({"page": x.page, "key": x.key, "chars": x.chars.iter().map(|c| c.to_string()).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "pagesCount": w.pages,
        "pageCount": page_count,
        "pages": pages,
    })
}

#[test]
fn build_working_matches_js() {
    let o = oracle();
    for case in o["buildWorking"].as_array().expect("buildWorking") {
        let name = case["name"].as_str().unwrap_or("");
        let fix = case["fixture"].as_str().unwrap_or("");
        let mut states: Vec<(usize, BaseState)> = Vec::new();
        for s in case["states"].as_array().expect("states") {
            let page = s["page"].as_u64().expect("page") as usize;
            states.push((page, clean_base(&s["state"])));
        }
        let bytes = fixture(fix);
        let expect = &case["expect"];
        if let Some(err) = expect.get("error").and_then(Value::as_str) {
            match build_working(&bytes, &states) {
                Err(e) => assert_eq!(e.code(), err, "buildWorking {name} error"),
                Ok(_) => panic!("buildWorking {name}: expected error {err}"),
            }
            continue;
        }
        let w = match build_working(&bytes, &states) {
            Ok(w) => w,
            Err(e) => panic!("buildWorking {name}: unexpected error {:?}", e),
        };
        let got = working_summary(&w);
        assert_json_eq(&got, expect, &format!("buildWorking {name}"));
        if name == "paste-shared" {
            let doc = LibDoc::parse(&w.bytes).expect("parse");
            let page_ref = doc.pages()[0];
            let page_dict = doc.get(page_ref).and_then(Obj::as_dict).expect("page");
            let res = page_dict.get("Resources").and_then(|v| lookup_dict(&doc, v)).expect("resources");
            let xd = res.get("XObject").and_then(|v| lookup_dict(&doc, v)).expect("xobjects");
            let refs: Vec<&Obj> = xd.0.iter().map(|(_, v)| v).collect();
            assert!(refs.len() >= 2, "two pasted names");
            assert!(refs.iter().all(|v| **v == *refs[0]), "the same pasted pdf+box shares one form XObject");
        }
    }
}

#[test]
fn caps_match_js() {
    let o = oracle();
    for case in o["caps"].as_array().expect("caps") {
        let name = case["name"].as_str().unwrap_or("");
        let n = case["n"].as_u64().unwrap_or(0) as usize;
        let out = &case["out"];
        match name {
            "objects" => {
                let mut o = Map::new();
                for i in 0..n {
                    o.insert(i.to_string(), json!({"del": true}));
                }
                let st = clean_base(&json!({ "o": Value::Object(o) }));
                assert_eq!(st.o.len() as u64, out["count"].as_u64().unwrap_or(0), "objects cap");
            }
            "added" => {
                let mut add = Vec::new();
                for _ in 0..n {
                    add.push(json!({"d": [["M", 0, 0], ["L", 1, 1]], "stroke": "#000000"}));
                }
                let st = clean_base(&json!({ "add": add }));
                assert_eq!(st.add.len() as u64, out["count"].as_u64().unwrap_or(0), "added cap");
            }
            "commands-20000" | "commands-20001" => {
                let mut d = vec![json!(["M", 0, 0])];
                for _ in 1..n {
                    d.push(json!(["Z"]));
                }
                let st = clean_base(&json!({ "add": [{ "d": d, "stroke": "#000000" }] }));
                assert_eq!(st.add.len() as u64, out["count"].as_u64().unwrap_or(0), "commands cap {name}");
            }
            "pasted" => {
                let pdf = to_b64(&fixture("base-plain.pdf"));
                let add: Vec<Value> =
                    (0..n).map(|_| json!({"kind": "pdf", "pdf": pdf, "box": [0, 0, 10, 10], "T": [1, 0, 0, 1, 0, 0]})).collect();
                let st = clean_base(&json!({ "add": add }));
                assert_eq!(st.add.len() as u64, out["count"].as_u64().unwrap_or(0), "pasted cap");
            }
            "text" => {
                let st = clean_base(&json!({ "o": { "1": { "text": "x".repeat(n) } } }));
                assert_eq!(
                    st.o["1"].text.as_deref().map(|s| s.chars().count()).unwrap_or(0) as u64,
                    out["len"].as_u64().unwrap_or(0),
                    "text cap"
                );
            }
            other => panic!("unknown cap case {other}"),
        }
    }
    // pdfChars cap: a base64 payload longer than LIMITS.pdfChars is refused
    let pdf = format!("JVBERi0{}", "A".repeat(LIMITS_PDF_CHARS));
    let item = json!({"kind": "pdf", "pdf": pdf, "box": [0, 0, 10, 10], "T": [1, 0, 0, 1, 0, 0]});
    assert!(clean_pasted(&item, 0).is_none(), "over the pdfChars cap");
}

#[test]
fn empty_helpers() {
    assert!(is_empty_base(None));
    let e = empty_base();
    assert!(is_empty_base(Some(&e)));
    assert_eq!(e.to_json(), json!({"o": {}, "add": []}));
    let st = clean_base(&json!({"o": {"5": {"T": [1, 0, 0, 1, 1, 1]}}}));
    assert!(!is_empty_base(Some(&st)));
}
