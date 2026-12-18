//! asm-sub.js — the bill of materials with sub-assemblies (`bomTree` / `bomTreeCsv`). `top`: one level — the top
//! assembly's own parts and one line per different sub-assembly with its quantity. `indented`: each sub-assembly
//! followed by what ONE of it holds (items 2.1, 2.2 …). Two sub-assemblies are the same line when they come from the
//! same source name and hold the same parts and inner sub-assemblies.

use crate::asm_sub::{base_name, hash_of, stable, sub_by_id, sub_path};
use crate::bom::csv_cell;
use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::HashMap;

pub const BOM_TREE_HEADER: [&str; 12] = [
    "Item",
    "Level",
    "Type",
    "Quantity",
    "Total quantity",
    "Part number",
    "Name",
    "Description",
    "Supplier",
    "Material",
    "Mass each (g)",
    "Mass of the total (g)",
];

struct Line {
    sig: String,
    qty: f64,
    kind: &'static str,
    pid: String,
    node: Option<usize>,
    groups: Vec<String>,
}
struct Node {
    sig: String,
    lines: Vec<Line>,
    name: String,
}

fn node_of(asm: &Value, flat: &HashMap<String, Value>, gid: Option<&str>, arena: &mut Vec<Node>) -> usize {
    let mut lines: Vec<Line> = Vec::new();
    let mut order: Vec<usize> = Vec::new();
    let mut done: Vec<String> = Vec::new();
    let find_line = |lines: &Vec<Line>, sig: &str| lines.iter().position(|l| l.sig == sig);
    for i in jv::arr(asm.get("instances")) {
        let path = sub_path(asm, jv::s(i, "sub"));
        let at = gid.and_then(|g| path.iter().position(|x| jv::s(x, "id") == g));
        if gid.is_some() && at.is_none() {
            continue;
        }
        let child = at.map_or(path.first(), |a| path.get(a + 1));
        if let Some(child) = child {
            let cid = jv::s(child, "id").to_string();
            if done.contains(&cid) {
                continue;
            }
            done.push(cid.clone());
            let ci = node_of(asm, flat, Some(&cid), arena);
            let csig = arena.get(ci).map(|n| n.sig.clone()).unwrap_or_default();
            let key = format!("g:{csig}");
            if let Some(li) = find_line(&lines, &key) {
                lines[li].qty += 1.0;
                lines[li].groups.push(cid);
            } else {
                let li = lines.len();
                lines.push(Line { sig: key, qty: 1.0, kind: "sub", pid: String::new(), node: Some(ci), groups: vec![cid] });
                order.push(li);
            }
            continue;
        }
        let pid = jv::s(i, "part").to_string();
        let key = format!("p:{pid}");
        if let Some(li) = find_line(&lines, &key) {
            lines[li].qty += 1.0;
        } else {
            let li = lines.len();
            lines.push(Line { sig: key, qty: 1.0, kind: "part", pid, node: None, groups: Vec::new() });
            order.push(li);
        }
    }
    let g = gid.and_then(|id| sub_by_id(asm, id));
    let name = match g {
        Some(g) => {
            let src = jv::s(g.get("source").unwrap_or(&Value::Null), "name").to_string();
            if src.is_empty() { base_name(jv::s(g, "name")) } else { src }
        }
        None => jv::s(asm, "name").to_string(),
    };
    let mut pairs: Vec<(String, f64)> = order.iter().map(|li| (lines[*li].sig.clone(), lines[*li].qty)).collect();
    pairs.sort_by(|a, b| format!("{},{}", a.0, js::num_str(a.1)).cmp(&format!("{},{}", b.0, js::num_str(b.1))));
    let arr: Vec<Value> = pairs.iter().map(|(sig, qty)| Value::Array(vec![Value::String(sig.clone()), jv::num(*qty)])).collect();
    let sig = hash_of(&Value::Array(vec![Value::String(name.clone()), Value::Array(arr)]));
    arena.push(Node { sig, lines, name });
    let _ = flat;
    arena.len() - 1
}

fn mass_of(arena: &[Node], flat: &HashMap<String, Value>, i: usize, li: usize) -> Option<f64> {
    let l = arena.get(i)?.lines.get(li)?;
    if l.kind == "part" {
        return jv::as_num(flat.get(&l.pid).and_then(|r| r.get("massEach")));
    }
    let child = l.node?;
    let mut sum = 0.0;
    for (k, cl) in arena.get(child)?.lines.iter().enumerate() {
        let m = mass_of(arena, flat, child, k)?;
        sum += m * cl.qty;
    }
    Some(sum)
}

/// `bomTree(asm, builds, mode)`: the rows (`volume_of` is `bomRows`' builds lookup).
pub fn bom_tree(asm: &Value, volume_of: &dyn Fn(&str) -> Option<(f64, bool)>, mode: &str) -> Vec<Value> {
    let rows = crate::bom::bom_rows(asm, volume_of);
    let flat: HashMap<String, Value> = rows.iter().map(|r| (jv::s(r, "pid").to_string(), r.clone())).collect();
    let mut arena: Vec<Node> = Vec::new();
    let root = node_of(asm, &flat, None, &mut arena);
    let mut out: Vec<Value> = Vec::new();
    fn put(
        arena: &[Node],
        flat: &HashMap<String, Value>,
        node: usize,
        prefix: &str,
        level: f64,
        times: f64,
        mode: &str,
        out: &mut Vec<Value>,
    ) {
        let lines = arena.get(node).map(|n| n.lines.as_slice()).unwrap_or(&[]);
        for (k, l) in lines.iter().enumerate() {
            let item = format!("{prefix}{}", k + 1);
            let total = l.qty * times;
            let each = mass_of(arena, flat, node, k);
            let opt = |x: Option<f64>| x.map_or(Value::Null, jv::num);
            let mass_total = each.map_or(Value::Null, |m| jv::num(m * total));
            if l.kind == "part" {
                let r = flat.get(&l.pid).cloned().unwrap_or(Value::Null);
                out.push(jv::obj(vec![
                    ("item", item.clone().into()),
                    ("level", jv::num(level)),
                    ("kind", "part".into()),
                    ("pid", l.pid.as_str().into()),
                    ("qty", jv::num(l.qty)),
                    ("total", jv::num(total)),
                    ("number", r.get("number").cloned().unwrap_or_else(|| "".into())),
                    ("name", r.get("name").cloned().unwrap_or(Value::Null)),
                    ("description", r.get("description").cloned().unwrap_or_else(|| "".into())),
                    ("supplier", r.get("supplier").cloned().unwrap_or_else(|| "".into())),
                    ("material", r.get("material").cloned().unwrap_or_else(|| "".into())),
                    ("density", r.get("density").cloned().unwrap_or(Value::Null)),
                    ("volume", r.get("volume").cloned().unwrap_or(Value::Null)),
                    ("massEach", opt(each)),
                    ("massTotal", mass_total),
                    ("exact", jv::truthy(r.get("exact")).into()),
                ]));
            } else {
                let child = l.node.unwrap_or(0);
                let name = arena.get(child).map(|n| n.name.clone()).unwrap_or_default();
                out.push(jv::obj(vec![
                    ("item", item.clone().into()),
                    ("level", jv::num(level)),
                    ("kind", "sub".into()),
                    ("subs", jv::strs(&l.groups)),
                    ("qty", jv::num(l.qty)),
                    ("total", jv::num(total)),
                    ("number", "".into()),
                    ("name", name.into()),
                    ("description", "".into()),
                    ("supplier", "".into()),
                    ("material", "".into()),
                    ("density", Value::Null),
                    ("volume", Value::Null),
                    ("massEach", opt(each)),
                    ("massTotal", mass_total),
                    ("exact", false.into()),
                ]));
                if mode == "indented" {
                    put(arena, flat, child, &format!("{item}."), level + 1.0, total, mode, out);
                }
            }
        }
    }
    put(&arena, &flat, root, "", 0.0, 1.0, mode, &mut out);
    out
}

fn n3(v: Option<f64>) -> String {
    match v {
        None => String::new(),
        Some(x) => js::num_str(js::round(x * 1000.0) / 1000.0),
    }
}

/// `bomTreeCsv(rows)`: the CSV text (UTF-8 BOM, CRLF), numbers never through the formula quoting.
pub fn bom_tree_csv(rows: &[Value]) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(BOM_TREE_HEADER.iter().map(|h| csv_cell(&Value::String((*h).into()), true)).collect::<Vec<_>>().join(","));
    for r in rows {
        let num = |v: &Value| csv_cell(v, false);
        let text = |k: &str| csv_cell(r.get(k).unwrap_or(&Value::Null), true);
        let kind = if jv::s(r, "kind") == "sub" { "Sub-assembly" } else { "Part" };
        lines.push(
            [
                text("item"),
                num(r.get("level").unwrap_or(&Value::Null)),
                csv_cell(&Value::String(kind.into()), true),
                num(r.get("qty").unwrap_or(&Value::Null)),
                num(r.get("total").unwrap_or(&Value::Null)),
                text("number"),
                text("name"),
                text("description"),
                text("supplier"),
                text("material"),
                csv_cell(&Value::String(n3(jv::as_num(r.get("massEach"))).into()), false),
                csv_cell(&Value::String(n3(jv::as_num(r.get("massTotal"))).into()), false),
            ]
            .join(","),
        );
    }
    format!("\u{feff}{}\r\n", lines.join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bom_tree_top_indented_and_csv_like_the_js() {
        let ident = jv::nums(&crate::vec::translation([0.0, 0.0, 0.0]));
        let asm = json!({
            "name": "Top",
            "parts": {
                "p1": {"name": "Bolt", "part": {}, "number": "B-1", "description": "M6", "material": {"name": "Steel", "density": 0.00785}},
                "p2": {"name": "Plate", "part": {}, "number": "P-1", "description": "", "material": {"name": "Alu", "density": 0.0027}}
            },
            "instances": [
                {"id":"i1","part":"p2","name":"Plate","place": ident},
                {"id":"i2","part":"p1","name":"Gear / Bolt","place": ident,"sub":"g1"},
                {"id":"i3","part":"p1","name":"Gear / Bolt","place": ident,"sub":"g1"}
            ],
            "joints": [],
            "subs": [{"id":"g1","name":"Gear","parent":null,"root":"i2","ties":{},"source":{"name":"Gear file"},"map":{"insts":{},"joints":{},"subs":{}}}]
        });
        let vol = |pid: &str| -> Option<(f64, bool)> { Some((if pid == "p1" { 10.0 } else { 100.0 }, true)) };
        let top = bom_tree(&asm, &vol, "top");
        assert_eq!(top.len(), 2);
        assert_eq!((jv::s(&top[0], "kind"), jv::s(&top[0], "name"), jv::n(&top[0], "total")), ("part", "Plate", 1.0));
        assert_eq!((jv::s(&top[1], "kind"), jv::s(&top[1], "name"), jv::n(&top[1], "qty")), ("sub", "Gear file", 1.0));
        assert_eq!(jv::arr(top[1].get("subs")).len(), 1);
        let m = jv::n(&top[1], "massEach");
        assert!((m - 2.0 * 10.0 * 0.00785 / 1000.0).abs() < 1e-12, "massEach {m}");
        let ind = bom_tree(&asm, &vol, "indented");
        assert_eq!(ind.len(), 3);
        assert_eq!((jv::s(&ind[2], "item"), jv::s(&ind[2], "kind"), jv::n(&ind[2], "level")), ("2.1", "part", 1.0));
        assert_eq!(jv::n(&ind[2], "qty"), 2.0);
        assert_eq!(jv::n(&ind[2], "total"), 2.0);
        let csv = bom_tree_csv(&top);
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains(
            "Item,Level,Type,Quantity,Total quantity,Part number,Name,Description,Supplier,Material,Mass each (g),Mass of the total (g)"
        ));
        assert!(csv.contains("2,0,Sub-assembly,1,1,,Gear file,,,,0,0"), "{csv}");
        assert!(csv.contains("1,0,Part,1,1,P-1,Plate,,,Alu,0,0"), "{csv}");
    }
}
