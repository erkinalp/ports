//! topo-refs.js — stable references to faces, edges and vertices of a rebuild (0.13 MW.13; DOM-free).
//! Ported: `MAX_REFS`, `KINDS`, `cleanRef(kind, raw)`, `kindOfRef(ref)`, `featuresOf(name)` (through `re::name_features`),
//! the rebuild tables (`tables` with the face / edge records and the vertex table), `refOf`, `find`, `nearest`,
//! `describe` and `resolveList` — the whole of topo-refs.js.

use crate::js;
use crate::jv;
use serde_json::Value;

pub const MAX_REFS: usize = 20;
pub const KINDS: [&str; 3] = ["face", "edge", "vertex"];

fn name_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 400
        && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':' | b'@' | b'~' | b'#' | b'|' | b'?' | b'-'))
}

fn pt3(p: Option<&Value>) -> Option<[f64; 3]> {
    let a = p.and_then(Value::as_array)?;
    if a.len() != 3 {
        return None;
    }
    let mut out = [0.0; 3];
    for (i, x) in a.iter().enumerate() {
        let n = x.as_f64().filter(|n| n.is_finite() && n.abs() <= 1e7)?;
        out[i] = n;
    }
    Some(out)
}

fn r6(v: f64) -> f64 {
    let x = crate::js::round(v * 1e6) / 1e6;
    if x == 0.0 { 0.0 } else { x }
}

/// `featuresOf(name)`: the feature ids a name depends on.
pub fn features_of(name: &str) -> Vec<String> {
    crate::re::name_features(name)
}

/// `cleanRef(kind, raw)`: a reference an add-on or a file gave → the clean one, or null.
pub fn clean_ref(kind: &str, raw: Option<&Value>) -> Value {
    if !KINDS.contains(&kind) {
        return Value::Null;
    }
    let Some(raw) = raw.filter(|r| r.is_object()) else { return Value::Null };
    let Some(name) = raw.get("name").and_then(Value::as_str).filter(|s| name_ok(s)) else { return Value::Null };
    let Some(at) = pt3(raw.get("at")) else { return Value::Null };
    if let Some(k) = raw.get("kind") {
        if k.as_str() != Some(kind) {
            return Value::Null;
        }
    }
    let at_v = jv::nums(&at.map(r6));
    if kind == "face" {
        return jv::obj(vec![("name", name.into()), ("at", at_v)]);
    }
    if kind == "vertex" {
        return jv::obj(vec![("kind", kind.into()), ("name", name.into()), ("at", at_v)]);
    }
    let faces_ok = raw.get("faces").and_then(Value::as_array).filter(|a| a.len() == 2 && a.iter().all(|n| n.as_str().is_some_and(name_ok)));
    let Some(faces) = faces_ok else { return Value::Null };
    let mut faces: Vec<String> = faces.iter().filter_map(|n| n.as_str().map(str::to_string)).collect();
    faces.sort();
    if faces.join("|") != name {
        return Value::Null;
    }
    jv::obj(vec![
        ("kind", kind.into()),
        ("name", name.into()),
        ("faces", Value::Array(faces.into_iter().map(Into::into).collect())),
        ("at", at_v),
    ])
}

/// `kindOfRef(ref)`: a face has no `kind`.
pub fn kind_of_ref(r: &Value) -> &'static str {
    if r.get("kind").and_then(Value::as_str) == Some("edge") {
        "edge"
    } else if r.get("kind").and_then(Value::as_str) == Some("vertex") {
        "vertex"
    } else {
        "face"
    }
}

// ---------------------------------------------------------------- the tables of a rebuild

const POINT_Q: f64 = 1e-4;

fn as_v3(v: Option<&Value>) -> [f64; 3] {
    let a = jv::arr(v);
    let g = |i: usize| jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    [g(0), g(1), g(2)]
}

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    js::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2])
}

fn js_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn arr_r6(v: Option<&Value>) -> Value {
    let a = jv::arr(v);
    Value::Array(a.iter().map(|x| jv::num(r6(jv::as_num(Some(x)).unwrap_or(f64::NAN)))).collect())
}

fn arr_clone(v: Option<&Value>) -> Value {
    Value::Array(jv::arr(v).to_vec())
}

fn js_strict_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(Value::String(x)), Some(Value::String(y))) => x == y,
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        (Some(Value::Null), Some(Value::Null)) => true,
        (None, None) => true,
        _ => false,
    }
}

fn empty_tables() -> Value {
    jv::obj(vec![("faces", Value::Array(Vec::new())), ("edges", Value::Array(Vec::new())), ("vertices", Value::Array(Vec::new()))])
}

struct Vert {
    at: [f64; 3],
    names: Vec<String>,
    edges: Vec<Value>,
}

/// `tables(regen)`: the faces, edges and vertices of a rebuild (`regen = { faces, edges }`).
pub fn tables(regen: Option<&Value>) -> Value {
    let Some(regen) = regen.filter(|r| jv::truthy(Some(r)) && r.get("faces").is_some_and(|f| jv::truthy(Some(f)))) else {
        return empty_tables();
    };
    let mut faces: Vec<Value> = Vec::new();
    for (index, f) in jv::arr(regen.get("faces")).iter().enumerate() {
        let ok = jv::truthy(Some(f))
            && f.get("name").is_some_and(|n| jv::truthy(Some(n)) && n.as_str() != Some("?"))
            && f.get("at").is_some_and(|a| jv::truthy(Some(a)));
        if !ok {
            continue;
        }
        let mut o = jv::obj(vec![
            ("index", jv::unum(index)),
            ("kind", "face".into()),
            ("name", f.get("name").cloned().unwrap_or(Value::Null)),
            ("at", arr_r6(f.get("at"))),
        ]);
        if let Some(v) = f.get("type") {
            jv::set(&mut o, "type", v.clone());
        }
        if let Some(v) = f.get("area") {
            jv::set(&mut o, "area", v.clone());
        }
        if let Some(n) = f.get("n").filter(|n| jv::truthy(Some(n))) {
            jv::set(&mut o, "n", arr_clone(Some(n)));
        }
        if let Some(ax) = f.get("axis").filter(|a| jv::truthy(Some(a))) {
            jv::set(&mut o, "axis", jv::obj(vec![("o", arr_clone(ax.get("o"))), ("d", arr_clone(ax.get("d")))]));
        }
        if let Some(r) = f.get("r").filter(|r| r.is_number()) {
            jv::set(&mut o, "r", r.clone());
        }
        faces.push(o);
    }
    let mut edges: Vec<Value> = Vec::new();
    for (index, e) in jv::arr(regen.get("edges")).iter().enumerate() {
        let ok = jv::truthy(Some(e))
            && e.get("at").is_some_and(|v| jv::truthy(Some(v)))
            && e.get("a").is_some_and(|v| jv::truthy(Some(v)))
            && e.get("b").is_some_and(|v| jv::truthy(Some(v)))
            && e.get("faces").and_then(Value::as_array).is_some_and(|a| a.len() == 2 && !a.iter().any(|n| n.as_str() == Some("?")));
        if !ok {
            continue;
        }
        let mut names: Vec<Value> = jv::arr(e.get("faces")).to_vec();
        names.sort_by(|a, b| js_cmp(&js::str_of(Some(a)), &js::str_of(Some(b))));
        let joined = names.iter().map(|n| js::str_of(Some(n))).collect::<Vec<_>>().join("|");
        let mut o = jv::obj(vec![
            ("index", jv::unum(index)),
            ("kind", "edge".into()),
            ("name", joined.into()),
            ("faces", Value::Array(names)),
            ("at", arr_r6(e.get("at"))),
            ("a", arr_r6(e.get("a"))),
            ("b", arr_r6(e.get("b"))),
        ]);
        if let Some(v) = e.get("len") {
            jv::set(&mut o, "len", v.clone());
        }
        if let Some(v) = e.get("type") {
            jv::set(&mut o, "type", v.clone());
        }
        if let Some(c) = e.get("circ").filter(|c| jv::truthy(Some(c))) {
            jv::set(
                &mut o,
                "circ",
                jv::obj(vec![
                    ("c", arr_clone(c.get("c"))),
                    ("n", arr_clone(c.get("n"))),
                    ("r", c.get("r").cloned().unwrap_or(Value::Null)),
                ]),
            );
        }
        edges.push(o);
    }
    // the vertex table: one vertex per place where edge ends meet (within POINT_Q), named by the faces around it
    let mut verts: Vec<(String, Vert)> = Vec::new();
    let key_of = |p: [f64; 3]| -> String {
        format!(
            "{},{},{}",
            js::string_of(Some(&jv::num(js::round(p[0] / POINT_Q)))),
            js::string_of(Some(&jv::num(js::round(p[1] / POINT_Q)))),
            js::string_of(Some(&jv::num(js::round(p[2] / POINT_Q))))
        )
    };
    let mut add = |p: [f64; 3], e: &Value| {
        let k = key_of(p);
        let idx = match verts.iter().position(|(kk, _)| *kk == k) {
            Some(i) => i,
            None => {
                verts.push((k, Vert { at: p, names: Vec::new(), edges: Vec::new() }));
                verts.len() - 1
            }
        };
        let v = &mut verts[idx].1;
        for n in jv::arr(e.get("faces")) {
            let s = js::str_of(Some(n));
            if !v.names.contains(&s) {
                v.names.push(s);
            }
        }
        v.edges.push(e.get("index").cloned().unwrap_or(Value::Null));
    };
    for e in &edges {
        let a = as_v3(e.get("a"));
        let b = as_v3(e.get("b"));
        add(a, e);
        if dist3(a, b) > POINT_Q {
            add(b, e);
        }
    }
    let vertices: Vec<Value> = verts
        .iter()
        .enumerate()
        .map(|(index, (_, v))| {
            let mut names = v.names.clone();
            names.sort_by(|a, b| js_cmp(a, b));
            let at = jv::nums(&v.at.map(r6));
            jv::obj(vec![
                ("index", jv::unum(index)),
                ("kind", "vertex".into()),
                ("name", names.join("|").into()),
                ("faces", Value::Array(names.into_iter().map(Into::into).collect())),
                ("at", at),
                ("edges", Value::Array(v.edges.clone())),
            ])
        })
        .collect();
    jv::obj(vec![("faces", Value::Array(faces)), ("edges", Value::Array(edges)), ("vertices", Value::Array(vertices))])
}

/// `refOf(kind, rec)`: a reference to one record of tables().
pub fn ref_of(kind: &str, rec: &Value) -> Result<Value, String> {
    let at = arr_clone(rec.get("at"));
    let name = rec.get("name").cloned().unwrap_or(Value::Null);
    match kind {
        "face" => Ok(jv::obj(vec![("name", name), ("at", at)])),
        "edge" => Ok(jv::obj(vec![("kind", "edge".into()), ("name", name), ("faces", arr_clone(rec.get("faces"))), ("at", at)])),
        "vertex" => Ok(jv::obj(vec![("kind", "vertex".into()), ("name", name), ("at", at)])),
        _ => Err("topo-refs: kind is face, edge or vertex".into()),
    }
}

fn plural(kind: &str) -> &'static str {
    match kind {
        "face" => "faces",
        "edge" => "edges",
        "vertex" => "vertices",
        _ => "",
    }
}

/// `find(kind, tbl, ref)`: the record of the same name nearest the reference's `at` (or null — gone).
pub fn find(kind: &str, tbl: &Value, rf: &Value) -> Value {
    let key = plural(kind);
    let list = if key.is_empty() { &[][..] } else { jv::arr(tbl.get(key)) };
    let r_at = as_v3(rf.get("at"));
    let mut best = Value::Null;
    let mut bd = f64::INFINITY;
    for r in list {
        if !js_strict_eq(r.get("name"), rf.get("name")) {
            continue;
        }
        let d = dist3(as_v3(r.get("at")), r_at);
        if d < bd {
            bd = d;
            best = r.clone();
        }
    }
    best
}

/// `nearest(kind, tbl, p, within)`: the record of a kind nearest a point, within `within` mm.
pub fn nearest(kind: &str, tbl: &Value, p: Option<&Value>, within: f64) -> Value {
    let key = plural(kind);
    let list = if key.is_empty() { &[][..] } else { jv::arr(tbl.get(key)) };
    let pp = as_v3(p);
    let mut best = Value::Null;
    let mut bd = within;
    for r in list {
        let d = dist3(as_v3(r.get("at")), pp);
        if d <= bd {
            bd = d;
            best = r.clone();
        }
    }
    best
}

/// `describe(kind, rec)`: what an add-on's build() is told of one record.
pub fn describe(kind: &str, rec: &Value) -> Value {
    if kind == "face" {
        let mut o = jv::Obj::new();
        if let Some(v) = rec.get("type") {
            o.insert("type".into(), v.clone());
        }
        o.insert("at".into(), arr_clone(rec.get("at")));
        if let Some(v) = rec.get("area") {
            o.insert("area".into(), v.clone());
        }
        if let Some(n) = rec.get("n").filter(|n| jv::truthy(Some(n))) {
            o.insert("n".into(), arr_clone(Some(n)));
        }
        if let Some(ax) = rec.get("axis").filter(|a| jv::truthy(Some(a))) {
            o.insert("axis".into(), jv::obj(vec![("o", arr_clone(ax.get("o"))), ("d", arr_clone(ax.get("d")))]));
        }
        if let Some(r) = rec.get("r") {
            o.insert("r".into(), r.clone());
        }
        return Value::Object(o);
    }
    if kind == "edge" {
        let mut o = jv::Obj::new();
        if let Some(v) = rec.get("type") {
            o.insert("type".into(), v.clone());
        }
        o.insert("at".into(), arr_clone(rec.get("at")));
        o.insert("a".into(), arr_clone(rec.get("a")));
        o.insert("b".into(), arr_clone(rec.get("b")));
        if let Some(v) = rec.get("len") {
            o.insert("len".into(), v.clone());
        }
        o.insert("faces".into(), arr_clone(rec.get("faces")));
        if let Some(c) = rec.get("circ").filter(|c| jv::truthy(Some(c))) {
            o.insert(
                "circ".into(),
                jv::obj(vec![
                    ("c", arr_clone(c.get("c"))),
                    ("n", arr_clone(c.get("n"))),
                    ("r", c.get("r").cloned().unwrap_or(Value::Null)),
                ]),
            );
        }
        return Value::Object(o);
    }
    jv::obj(vec![("at", arr_clone(rec.get("at"))), ("faces", arr_clone(rec.get("faces")))])
}

/// `resolveList(kind, list, tbl, part, ownIndex)`: resolve references against a rebuild's tables for feature `ownIndex`.
pub fn resolve_list(kind: &str, list: &Value, tbl: &Value, part: &Value, own_index: f64) -> Vec<Value> {
    let mut idx: Vec<(String, usize)> = Vec::new();
    for (i, g) in jv::arr(part.get("features")).iter().enumerate() {
        let id = js::str_of(g.get("id"));
        if let Some(e) = idx.iter_mut().find(|(k, _)| *k == id) {
            e.1 = i;
        } else {
            idx.push((id, i));
        }
    }
    let mut out: Vec<Value> = Vec::new();
    for rf in jv::arr(Some(list)) {
        let name_v = rf.get("name");
        let name = if jv::truthy(name_v) { js::str_of(name_v) } else { String::new() };
        let feats = features_of(&name);
        let early = feats.iter().all(|id| idx.iter().find(|(k, _)| k == id).is_some_and(|(_, i)| (*i as f64) < own_index));
        let rec = if early { find(kind, tbl, rf) } else { Value::Null };
        if !rec.is_null() {
            let mut o = jv::obj(vec![("ref", rf.clone()), ("found", true.into())]);
            if let Some(d) = describe(kind, &rec).as_object() {
                for (k, v) in d {
                    jv::set(&mut o, k, v.clone());
                }
            }
            out.push(o);
        } else {
            let mut o = jv::obj(vec![("ref", rf.clone()), ("found", false.into())]);
            if !early {
                jv::set(&mut o, "later", true.into());
            }
            out.push(o);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    #[test]
    fn topo_ref_tables_match_the_js_under_node() {
        // the hashes of `node tests/asm_topo_refs_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let regen = json!({
            "faces": [
                {"name": "f1.side", "at": [0, 1.23456789, 0], "type": "plane", "area": 100, "n": [0, 0, 1]},
                {"name": "f2.axis", "at": [1, 2, 3], "type": "cyl", "area": 50.5, "axis": {"o": [1, 2, 3], "d": [0, 0, 1]}, "r": 4},
                {"name": "f3.radius", "at": [0, 0, 0], "type": "cyl", "area": 1, "r": 0},
                {"name": "?", "at": [0, 0, 0], "type": "plane", "area": 1},
                {"at": [0, 0, 0], "type": "plane", "area": 1},
                {"name": "f4.none", "type": "plane", "area": 1},
                null
            ],
            "edges": [
                {"faces": ["F2", "F1"], "at": [5, 0, 0], "a": [0, 0, 0], "b": [10, 0, 0], "len": 10, "type": "line"},
                {"faces": ["F3", "F2"], "at": [10, 2.5, 0], "a": [10, 0, 0], "b": [10, 5, 0], "len": 5, "type": "line"},
                {"faces": ["F1", "F4"], "at": [0, 0.00005, 0], "a": [0.00005, 0, 0], "b": [0, 5, 0], "len": 5, "type": "arc", "circ": {"c": [0, 1, 0], "n": [1, 0, 0], "r": 2}},
                {"faces": ["?", "F1"], "at": [0, 0, 0], "a": [0, 0, 0], "b": [1, 0, 0], "len": 1, "type": "line"},
                {"faces": ["F1"], "at": [0, 0, 0], "a": [0, 0, 0], "b": [1, 0, 0], "len": 1, "type": "line"},
                {"faces": ["F1", "F5"], "at": [0, 0, 0], "a": [0, 0, 0], "len": 1, "type": "line"},
                null
            ]
        });
        let t = tables(Some(&regen));
        check("tables", &t, "c8e1531668a50024");
        check(
            "empty",
            &Value::Array(vec![tables(None), tables(Some(&json!({}))), tables(Some(&json!({"faces": [], "edges": []})))]),
            "e746beef72fc671e",
        );
        let faces = jv::arr(t.get("faces"));
        let edges = jv::arr(t.get("edges"));
        let verts = jv::arr(t.get("vertices"));
        let ref_of_cases = Value::Array(vec![
            ref_of("face", &faces[0]).unwrap_or(Value::Null),
            ref_of("edge", &edges[0]).unwrap_or(Value::Null),
            ref_of("vertex", &verts[0]).unwrap_or(Value::Null),
            match ref_of("bad", &faces[0]) {
                Ok(_) => json!("ok"),
                Err(e) => json!(e),
            },
        ]);
        check("refOf", &ref_of_cases, "5711c770f1dcd17f");
        let v0name = verts.first().and_then(|v| v.get("name")).cloned().unwrap_or(json!("x"));
        let find_cases = Value::Array(vec![
            find("face", &t, &json!({"name": "f1.side", "at": [0, 1, 0]})),
            find("face", &t, &json!({"name": "f2.axis", "at": [1, 2, 3]})),
            find("face", &t, &json!({"name": "none", "at": [0, 0, 0]})),
            find("edge", &t, &json!({"name": "F1|F2", "at": [0, 4, 0]})),
            find("vertex", &t, &json!({"name": v0name, "at": [0, 100, 0]})),
            nearest("face", &t, Some(&json!([0, 1, 0])), 10.0),
            nearest("face", &t, Some(&json!([0, 1, 0])), 0.5),
            nearest("edge", &t, Some(&json!([9, 1, 0])), f64::INFINITY),
            nearest("vertex", &t, Some(&json!([10, 0, 0])), f64::INFINITY),
            nearest("face", &t, Some(&json!([0, 0, 0])), 1.0),
        ]);
        check("find", &find_cases, "76e51f59e53e3789");
        check(
            "describe",
            &Value::Array(vec![
                describe("face", &faces[0]),
                describe("face", &faces[1]),
                describe("face", &faces[2]),
                describe("edge", &edges[0]),
                describe("edge", &edges[2]),
                describe("vertex", &verts[0]),
            ]),
            "cd50a220d0613259",
        );
        let part = json!({"features": [{"id": "f1"}, {"id": "f2"}, {"id": "f3"}]});
        let list = json!([
            {"name": "f1.side", "at": [0, 1, 0]},
            {"name": "f2.axis", "at": [1, 2, 3]},
            {"name": "f9.side", "at": [0, 0, 0]},
            {"name": "f1.other@f2#1", "at": [0, 0, 0]}
        ]);
        let resolve = Value::Array(vec![
            Value::Array(resolve_list("face", &list, &t, &part, 2.0)),
            Value::Array(resolve_list("face", &list, &t, &part, 3.0)),
            Value::Array(resolve_list("face", &list, &t, &part, 1.0)),
            Value::Array(resolve_list("edge", &json!([{"name": "F1|F2", "at": [0, 4, 0]}]), &t, &part, 2.0)),
            Value::Array(resolve_list("face", &json!([]), &t, &part, 2.0)),
            Value::Array(resolve_list("face", &list, &t, &json!({"features": [{"id": "f1"}]}), 5.0)),
        ]);
        check("resolve", &resolve, "12a85012bbf5c17e");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
