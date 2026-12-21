//! shading/graph.js (0.7 MT.1) — a material graph as data: {format: 'cc-material', version: 1, name, nodes: [{id, type, x,
//! y, values, params}], links: [{from: [nodeId, outputId], to: [nodeId, inputId]}]}. Ported from
//! `modelcraft-v0.14.0/app/shading/graph.js`: FORMAT, VERSION, LIMITS (nodes, links, name), new_graph, output_node,
//! next_id, link_into, clean_node, would_cycle, clean_graph (the only way a graph from a file, the clipboard or the
//! library gets in) and order.

use serde_json::{Map, Value, json};

use crate::shading_nodes::{clean_stops, default_params, default_values, node_type};

pub const FORMAT: &str = "cc-material";
pub const VERSION: i64 = 1;
/// The limits cleanGraph enforces.
pub const LIMIT_NODES: usize = 256;
pub const LIMIT_LINKS: usize = 1024;
pub const LIMIT_NAME: usize = 80;

fn is_hex6(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}
fn key_ok(s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() || b.len() > 96 {
        return false;
    }
    if !b[0].is_ascii_alphanumeric() {
        return false;
    }
    b[1..].iter().all(|c| c.is_ascii_alphanumeric() || *c == b':' || *c == b'_' || *c == b'.' || *c == b'-')
}
/// `>>> 0` / `Number.isFinite` aware `Number(x)`.
fn js_number(x: Option<&Value>) -> f64 {
    match x {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => js_num_str(s),
        Some(Value::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                js_number(a.first())
            } else {
                f64::NAN
            }
        }
        Some(Value::Object(_)) => f64::NAN,
    }
}
fn js_num_str(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.0;
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return u128::from_str_radix(h, 16).map(|v| v as f64).unwrap_or(f64::NAN);
    }
    if let Some(h) = t.strip_prefix("-0x").or_else(|| t.strip_prefix("-0X")) {
        return u128::from_str_radix(h, 16).map(|v| -(v as f64)).unwrap_or(f64::NAN);
    }
    // the whole text must be a number (Rust's parse would reject trailing junk, but accepts some words)
    let ok = t.bytes().all(|b| match b {
        b'0'..=b'9' => true,
        b'.' | b'+' | b'-' => true,
        b'e' | b'E' => true,
        _ => false,
    }) || t.eq_ignore_ascii_case("nan")
        || t.eq_ignore_ascii_case("inf")
        || t.eq_ignore_ascii_case("infinity");
    if !ok {
        return f64::NAN;
    }
    if t.eq_ignore_ascii_case("nan") {
        return f64::NAN;
    }
    if t.eq_ignore_ascii_case("inf") || t.eq_ignore_ascii_case("infinity") {
        return f64::INFINITY;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}
/// `String(x)`.
fn js_string(x: Option<&Value>) -> String {
    match x {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(b)) => if *b { "true" } else { "false" }.to_string(),
        Some(Value::Number(n)) => {
            let v = n.as_f64().unwrap_or(0.0);
            if v.is_finite() && v.fract() == 0.0 && v.abs() < 1e21 { format!("{}", v as i64) } else { format!("{v}") }
        }
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|e| match e {
                Value::Null => String::new(),
                _ => js_string(Some(e)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}
/// `num(x, lo, hi, d)`: a finite number clamped to [lo, hi], else the default.
fn num(x: Option<&Value>, lo: Option<f64>, hi: Option<f64>, d: f64) -> f64 {
    let v = js_number(x);
    if v.is_finite() {
        let a = v.max(lo.unwrap_or(-1e9));
        a.min(hi.unwrap_or(1e9))
    } else {
        d
    }
}
fn def_num(def: &Value) -> f64 {
    def.as_f64().unwrap_or(0.0)
}
fn clean_value(inp: &crate::shading_nodes::InputDef, x: Option<&Value>) -> Option<Value> {
    match inp.kind {
        "c" => {
            // '#rrggbb' (sRGB, what the editor writes) or [r, g, b] linear Rec.709 (MaterialX imports, a normal map's flat colour)
            if let Some(Value::String(s)) = x
                && is_hex6(s)
            {
                return Some(json!(s.to_lowercase()));
            }
            if let Some(Value::Array(a)) = x
                && a.len() == 3
                && a.iter().all(|v| v.as_f64().is_some_and(|f| f.is_finite()))
            {
                return Some(Value::Array(a.iter().map(|k| json!(num(Some(k), Some(0.0), Some(1e6), 0.0))).collect()));
            }
            Some(inp.def.clone())
        }
        "v3" => {
            if let Some(Value::Array(a)) = x
                && a.len() == 3
                && a.iter().all(|v| v.as_f64().is_some_and(|f| f.is_finite()))
            {
                return Some(Value::Array(a.iter().map(|k| json!(num(Some(k), Some(-1e6), Some(1e6), 0.0))).collect()));
            }
            Some(inp.def.clone())
        }
        "f" => Some(json!(num(x, inp.min, inp.max, def_num(&inp.def)))),
        _ => None,
    }
}
fn clean_param(p: &crate::shading_nodes::ParamDef, x: Option<&Value>) -> Value {
    match p.kind {
        "enum" => {
            let s = js_string(x);
            if p.options.contains(&s.as_str()) { json!(s) } else { p.def.clone() }
        }
        "int" => json!(crate::js::round(num(x, p.min, p.max, def_num(&p.def)))),
        "float" => json!(num(x, p.min, p.max, def_num(&p.def))),
        "bool" => json!(x == Some(&Value::Bool(true))),
        "color" => match x {
            Some(Value::String(s)) if is_hex6(s) => json!(s.to_lowercase()),
            _ => p.def.clone(),
        },
        "image" | "library" => match x {
            Some(Value::String(s)) if s.is_empty() || key_ok(s) => json!(s),
            _ => p.def.clone(),
        },
        "stops" => clean_stops(x),
        _ => p.def.clone(),
    }
}

/// One node from untrusted data (its id is checked by the caller) | None.
pub fn clean_node(n: &Value) -> Option<Value> {
    let o = n.as_object()?;
    let ty = o.get("type").and_then(|v| v.as_str())?;
    let t = node_type(ty)?;
    let mut values = Map::new();
    let mut params = Map::new();
    let in_values = match o.get("values") {
        Some(Value::Object(v)) => Some(v),
        _ => None,
    };
    let in_params = match o.get("params") {
        Some(Value::Object(v)) => Some(v),
        _ => None,
    };
    for i in &t.inputs {
        if i.def == json!("uv") {
            continue;
        }
        let x = in_values.and_then(|v| v.get(i.id));
        if let Some(cv) = clean_value(i, x) {
            values.insert(i.id.to_string(), cv);
        }
    }
    for p in &t.params {
        let x = in_params.and_then(|v| v.get(p.id));
        params.insert(p.id.to_string(), clean_param(p, x));
    }
    Some(json!({
        "id": o.get("id").cloned().unwrap_or(Value::Null),
        "type": t.ty,
        "x": num(o.get("x"), Some(-1e5), Some(1e5), 0.0),
        "y": num(o.get("y"), Some(-1e5), Some(1e5), 0.0),
        "values": Value::Object(values),
        "params": Value::Object(params),
    }))
}

/// `newGraph(name)`: a graph with one material output (grey, roughness 0.5).
pub fn new_graph(name: &str) -> Value {
    json!({
        "format": FORMAT,
        "version": VERSION,
        "name": name.chars().take(LIMIT_NAME).collect::<String>(),
        "nodes": [{
            "id": 1, "type": "output", "x": 360, "y": 40,
            "values": default_values("output"),
            "params": default_params("output"),
        }],
        "links": [],
    })
}
/// `outputNode(graph)`: the material output node.
pub fn output_node(g: &Value) -> Option<&Value> {
    g.get("nodes").and_then(|v| v.as_array()).and_then(|a| a.iter().find(|n| n.get("type").and_then(|t| t.as_str()) == Some("output")))
}
/// `nextId(graph)`: one past the highest node id.
pub fn next_id(g: &Value) -> i64 {
    let nodes = g.get("nodes").and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);
    next_id_nodes(nodes)
}
fn next_id_nodes(nodes: &[Value]) -> i64 {
    let mut m = 0.0_f64;
    for n in nodes {
        if let Some(id) = n.get("id").and_then(|x| x.as_f64())
            && id > m
        {
            m = id;
        }
    }
    (m as i64) + 1
}
/// `linkInto(graph, nodeId, inputId)`: the link feeding that input, if any.
pub fn link_into<'a>(g: &'a Value, node_id: i64, input_id: &str) -> Option<&'a Value> {
    let links = g.get("links").and_then(|v| v.as_array())?;
    links.iter().find(|l| {
        let to = l.get("to").and_then(|v| v.as_array());
        match to {
            Some(t) => {
                let id_ok = t.first().and_then(|x| x.as_f64()).is_some_and(|x| x == node_id as f64);
                let name_ok = t.get(1).and_then(|x| x.as_str()) == Some(input_id);
                id_ok && name_ok
            }
            None => false,
        }
    })
}

fn id_of(v: Option<&Value>) -> Option<i64> {
    let x = v?.as_f64()?;
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 9e15 { Some(x as i64) } else { None }
}
fn link_from(l: &Value) -> Option<i64> {
    id_of(l.get("from").and_then(|v| v.as_array()).and_then(|a| a.first()))
}
fn link_to(l: &Value) -> Option<i64> {
    id_of(l.get("to").and_then(|v| v.as_array()).and_then(|a| a.first()))
}
fn link_into_idx(links: &[Value], to_id: i64, to_input: &Value) -> Option<usize> {
    links.iter().position(|l| {
        let to = match l.get("to").and_then(|v| v.as_array()) {
            Some(t) => t,
            None => return false,
        };
        let id_ok = to.first().and_then(|x| x.as_f64()).is_some_and(|x| x == to_id as f64);
        id_ok && to.get(1) == Some(to_input)
    })
}

/// `wouldCycle(graph, fromNode, toNode)`: is `from` reachable downstream of `to`?
fn would_cycle_links(links: &[Value], from: i64, to: i64) -> bool {
    if from == to {
        return true;
    }
    let mut seen = vec![to];
    let mut stack = vec![to];
    while let Some(a) = stack.pop() {
        for l in links {
            if link_from(l) == Some(a) {
                let t = link_to(l);
                if t == Some(from) {
                    return true;
                }
                if let Some(t) = t
                    && !seen.contains(&t)
                {
                    seen.push(t);
                    stack.push(t);
                }
            }
        }
    }
    false
}
/// `wouldCycle(graph, fromNode, toNode)`.
pub fn would_cycle(g: &Value, from: i64, to: i64) -> bool {
    let links = g.get("links").and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);
    would_cycle_links(links, from, to)
}

/// The graph cleanGraph made and what it left out.
pub struct Cleaned {
    pub graph: Value,
    pub dropped: i64,
}

/// `cleanGraph(untrusted)` → {graph, dropped}: unknown types, bad values and links, a second output, cycles and anything
/// over the limits are left out (counted in `dropped`); values are clamped to their sockets' ranges.
pub fn clean_graph(j: Option<&Value>) -> Cleaned {
    let mut dropped = 0i64;
    let name: String = match j.and_then(|v| v.as_object()).and_then(|o| o.get("name")).and_then(|v| v.as_str()) {
        Some(s) => s.chars().take(LIMIT_NAME).collect(),
        None => String::new(),
    };
    let obj = j.and_then(|v| v.as_object());
    let ok_format = obj.and_then(|o| o.get("format")).and_then(|v| v.as_str()) == Some(FORMAT);
    if !ok_format {
        return Cleaned { graph: new_graph(&name), dropped: 1 };
    }
    let o = obj.unwrap();
    let mut nodes: Vec<Value> = Vec::new();
    let mut ids: Vec<i64> = Vec::new();
    let mut have_out = false;
    if let Some(Value::Array(ns)) = o.get("nodes") {
        for n in ns {
            if nodes.len() >= LIMIT_NODES {
                dropped += 1;
                continue;
            }
            let Some(no) = n.as_object() else {
                dropped += 1;
                continue;
            };
            let Some(id) = id_of(no.get("id")).filter(|id| (1..=1_000_000).contains(id)) else {
                dropped += 1;
                continue;
            };
            if ids.contains(&id) {
                dropped += 1;
                continue;
            }
            let Some(mut c) = clean_node(n) else {
                dropped += 1;
                continue;
            };
            if c.get("type").and_then(|v| v.as_str()) == Some("output") && have_out {
                dropped += 1;
                continue;
            }
            if c.get("type").and_then(|v| v.as_str()) == Some("output") {
                have_out = true;
            }
            if let Some(m) = c.as_object_mut() {
                m.insert("id".into(), json!(id));
            }
            ids.push(id);
            nodes.push(c);
        }
    }
    if !have_out {
        let mut o2 = new_graph("").get("nodes").and_then(|v| v.as_array()).and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
        let id = next_id_nodes(&nodes);
        if let Some(m) = o2.as_object_mut() {
            m.insert("id".into(), json!(id));
        }
        nodes.push(o2);
    }
    let find_node = |id: i64, nodes: &[Value]| -> Option<Value> {
        nodes.iter().find(|n| n.get("id").and_then(|x| x.as_f64()).is_some_and(|x| x == id as f64)).cloned()
    };
    let mut links: Vec<Value> = Vec::new();
    if let Some(Value::Array(ls)) = o.get("links") {
        for l in ls {
            if links.len() >= LIMIT_LINKS {
                dropped += 1;
                continue;
            }
            let lo = l.as_object();
            let from = lo.and_then(|x| x.get("from")).and_then(|v| v.as_array());
            let to = lo.and_then(|x| x.get("to")).and_then(|v| v.as_array());
            let mut ok = from.is_some() && to.is_some();
            let mut from_id = 0i64;
            let mut to_id = 0i64;
            if ok {
                let f0 = from.unwrap().first();
                let t0 = to.unwrap().first();
                let fnode = id_of(f0).and_then(|id| find_node(id, &nodes).map(|n| (id, n)));
                let tnode = id_of(t0).and_then(|id| find_node(id, &nodes).map(|n| (id, n)));
                if let (Some((fi, fn_)), Some((ti, tn_))) = (fnode, tnode) {
                    from_id = fi;
                    to_id = ti;
                    let tf = fn_.get("type").and_then(|v| v.as_str()).and_then(node_type);
                    let tt = tn_.get("type").and_then(|v| v.as_str()).and_then(node_type);
                    let from_name = from.unwrap().get(1);
                    let to_name = to.unwrap().get(1);
                    let out_ok = tf.is_some_and(|t| t.outputs.iter().any(|o| Some(o.id) == from_name.and_then(|v| v.as_str())));
                    let in_ok = tt.is_some_and(|t| t.inputs.iter().any(|i| Some(i.id) == to_name.and_then(|v| v.as_str())));
                    if !out_ok || !in_ok || would_cycle_links(&links, from_id, to_id) {
                        ok = false;
                    }
                } else {
                    ok = false;
                }
            }
            if !ok {
                dropped += 1;
                continue;
            }
            let from_name = from.unwrap().get(1).cloned().unwrap_or(Value::Null);
            let to_name = to.unwrap().get(1).cloned().unwrap_or(Value::Null);
            if let Some(idx) = link_into_idx(&links, to_id, &to_name) {
                links.remove(idx);
                dropped += 1;
            }
            links.push(json!({"from": [from_id, from_name], "to": [to_id, to_name]}));
        }
    }
    Cleaned {
        graph: json!({
            "format": FORMAT, "version": VERSION, "name": name,
            "nodes": nodes, "links": links,
        }),
        dropped,
    }
}

/// `order(graph)`: the nodes in an order where every node comes after the nodes it reads (only those the output depends
/// on, then the rest).
pub fn order(g: &Value) -> Vec<Value> {
    let nodes = g.get("nodes").and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);
    let links = g.get("links").and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);
    let mut out: Vec<Value> = Vec::new();
    let mut state: Vec<i64> = Vec::new();
    fn visit(id: i64, nodes: &[Value], links: &[Value], state: &mut Vec<i64>, out: &mut Vec<Value>) {
        if state.contains(&id) {
            return;
        }
        state.push(id);
        for l in links {
            if link_to(l) == Some(id)
                && let Some(f) = link_from(l)
            {
                visit(f, nodes, links, state, out);
            }
        }
        if let Some(n) = nodes.iter().find(|n| n.get("id").and_then(|x| x.as_f64()).is_some_and(|x| x == id as f64)) {
            out.push(n.clone());
        }
    }
    if let Some(id) = output_node(g).and_then(|n| n.get("id")).and_then(|x| x.as_f64()) {
        visit(id as i64, nodes, links, &mut state, &mut out);
    }
    for n in nodes {
        if let Some(id) = n.get("id").and_then(|x| x.as_f64()) {
            visit(id as i64, nodes, links, &mut state, &mut out);
        }
    }
    out
}
