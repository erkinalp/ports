//! asm-tree.js — the rows of the assembly's Parts tree (DOM-free): on top of the sub-assembly rows
//! (`asm_sub::tree_rows`) copies that share a name fold into a family, a pattern's source and copies become one row, a
//! rigid group's parts become one row, search keeps only matching rows and the groups above them, and
//! `reveal_flips` opens every group above an instance. Nothing here changes the assembly or its file.

use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// JS `\s`.
fn js_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{000b}' | '\u{000c}' | '\r' | ' ' | '\u{00a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// `familyName(name)`: a copy's name without its number ("Injector bolt (12)" and "Injector bolt<2>" → "Injector bolt").
pub fn family_name(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut end = chars.len();
    while end > 0 && js_ws(chars[end - 1]) {
        end -= 1;
    }
    let token_open = if end >= 2 && chars[end - 1] == ')' {
        let mut k = end - 1;
        let d_end = k;
        while k > 0 && chars[k - 1].is_ascii_digit() {
            k -= 1;
        }
        let digits = d_end - k;
        if (1..=6).contains(&digits) && k > 0 && chars[k - 1] == '(' { Some(k - 1) } else { None }
    } else if end >= 2 && chars[end - 1] == '>' {
        let mut k = end - 1;
        let d_end = k;
        while k > 0 && chars[k - 1].is_ascii_digit() {
            k -= 1;
        }
        let digits = d_end - k;
        if (1..=6).contains(&digits) && k > 0 && chars[k - 1] == '<' { Some(k - 1) } else { None }
    } else {
        None
    };
    let trimmed = match token_open {
        Some(open) => {
            let mut s = open;
            while s > 0 && js_ws(chars[s - 1]) {
                s -= 1;
            }
            let kept: String = chars[..s].iter().collect();
            js::trim(&kept).to_string()
        }
        None => js::trim(name).to_string(),
    };
    if trimmed.is_empty() { name.to_string() } else { trimmed }
}

#[derive(Clone)]
struct Node {
    kind: String,
    id: String,
    name: Value,
    kids: Vec<Node>,
    all: Option<Vec<String>>,
}

struct Rec {
    kind: String,
    id: String,
    name: Value,
    kids: Vec<usize>,
}

fn build_rec(i: usize, recs: &[Rec]) -> Node {
    let r = &recs[i];
    Node {
        kind: r.kind.clone(),
        id: r.id.clone(),
        name: r.name.clone(),
        kids: r.kids.iter().map(|&k| build_rec(k, recs)).collect(),
        all: None,
    }
}

/// `nest(flat, names)`: flat rows (depth) → nodes with kids.
fn nest(flat: &[Value], names: &dyn Fn(&str, &str) -> String) -> Vec<Node> {
    let mut recs: Vec<Rec> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    let mut stack: Vec<Option<usize>> = vec![None];
    for r in flat {
        let kind = jv::s(r, "kind").to_string();
        let id = js::string_of(r.get("id"));
        let name = Value::String(names(&kind, &id));
        let depth = jv::as_num(r.get("depth")).filter(|d| *d >= 0.0).unwrap_or(0.0) as usize;
        let idx = recs.len();
        recs.push(Rec { kind, id, name, kids: Vec::new() });
        if stack.len() <= depth {
            stack.resize(depth + 1, None);
        }
        stack.truncate(depth + 1);
        match stack[depth] {
            Some(p) => recs[p].kids.push(idx),
            None => roots.push(idx),
        }
        stack.push(Some(idx));
    }
    roots.iter().map(|&i| build_rec(i, &recs)).collect()
}

fn find_inst(nodes: &[Node], id: &str) -> Option<usize> {
    nodes.iter().position(|n| n.kind == "inst" && n.id == id)
}

/// A pattern's source and its copies become one row ('pattern') with the copies under it, where the source stood.
fn gather_patterns(nodes: Vec<Node>, patterns: &[Value]) -> Vec<Node> {
    if patterns.is_empty() {
        return nodes;
    }
    let mut gone: HashSet<usize> = HashSet::new();
    let mut made: HashMap<usize, Node> = HashMap::new();
    for p in patterns {
        let Some(src) = p.get("source").and_then(Value::as_str).and_then(|s| find_inst(&nodes, s)) else { continue };
        let mut idx = vec![src];
        for c in jv::arr(p.get("copies")) {
            if let Some(id) = c.as_str()
                && let Some(i) = find_inst(&nodes, id)
            {
                idx.push(i);
            }
        }
        for &k in &idx[1..] {
            gone.insert(k);
        }
        let kids = idx.iter().map(|&i| nodes[i].clone()).collect();
        made.insert(
            src,
            Node {
                kind: "pattern".into(),
                id: js::string_of(p.get("id")),
                name: p.get("name").cloned().unwrap_or(Value::Null),
                kids,
                all: None,
            },
        );
    }
    let mut out = Vec::new();
    for (i, n) in nodes.into_iter().enumerate() {
        if gone.contains(&i) {
            continue;
        }
        out.push(made.remove(&i).unwrap_or(n));
    }
    out
}

/// A rigid group's parts become one row ('rigid') with the parts under it, where its first part stood (only when all
/// its parts are on this level).
fn gather_groups(nodes: Vec<Node>, groups: &[Value]) -> Vec<Node> {
    if groups.is_empty() {
        return nodes;
    }
    let mut gone: HashSet<usize> = HashSet::new();
    let mut made: HashMap<usize, Node> = HashMap::new();
    for g in groups {
        let mut idx: Vec<usize> = Vec::new();
        let mut ok = true;
        for id in jv::arr(g.get("parts")) {
            match id.as_str().and_then(|s| find_inst(&nodes, s)) {
                Some(i) => idx.push(i),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok || idx.is_empty() {
            continue;
        }
        for &k in &idx[1..] {
            gone.insert(k);
        }
        let kids = idx.iter().map(|&i| nodes[i].clone()).collect();
        made.insert(
            idx[0],
            Node {
                kind: "rigid".into(),
                id: js::string_of(g.get("id")),
                name: g.get("name").cloned().unwrap_or(Value::Null),
                kids,
                all: None,
            },
        );
    }
    let mut out = Vec::new();
    for (i, n) in nodes.into_iter().enumerate() {
        if gone.contains(&i) {
            continue;
        }
        out.push(made.remove(&i).unwrap_or(n));
    }
    out
}

/// The nodes a search keeps (q = trimmed, lowercased query).
fn find(nodes: Vec<Node>, q: &str) -> Vec<Node> {
    let mut out = Vec::new();
    for n in nodes {
        if js::lower(&js::string_of(Some(&n.name))).contains(q) {
            out.push(n);
            continue;
        }
        let kids = find(n.kids.clone(), q);
        if !kids.is_empty() {
            let all = members(&n);
            out.push(Node { kind: n.kind, id: n.id, name: n.name, kids, all: Some(all) });
        }
    }
    out
}

fn members(n: &Node) -> Vec<String> {
    if n.kind == "inst" { vec![n.id.clone()] } else { n.kids.iter().flat_map(members).collect() }
}

fn fold(mut nodes: Vec<Node>, parent: &str, patterns: &[Value], groups: &[Value]) -> Vec<Node> {
    for n in nodes.iter_mut() {
        if n.kind == "sub" {
            let kids = std::mem::take(&mut n.kids);
            let id = n.id.clone();
            n.kids = fold(kids, &id, patterns, groups);
        }
    }
    let nodes = gather_groups(gather_patterns(nodes, patterns), groups);
    let mut by: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        if n.kind == "inst" {
            let k = family_name(&js::string_of(Some(&n.name)));
            by.entry(k).or_default().push(i);
        }
    }
    let mut out = Vec::new();
    let mut done: HashSet<String> = HashSet::new();
    for (i, n) in nodes.iter().enumerate() {
        if n.kind != "inst" {
            out.push(n.clone());
            continue;
        }
        let k = family_name(&js::string_of(Some(&n.name)));
        let fam = by.get(&k).map(Vec::as_slice).unwrap_or(&[]);
        if fam.len() < 2 || fam.len() == nodes.len() {
            out.push(n.clone());
            continue;
        }
        if done.insert(k.clone()) {
            let kids = fam.iter().map(|&j| nodes[j].clone()).collect();
            out.push(Node { kind: "family".into(), id: format!("fam:{parent}:{k}"), name: Value::String(k.clone()), kids, all: None });
        }
    }
    out
}

/// The options of `asmRows`: flipped group ids, search text, patterns, groups.
#[derive(Default)]
pub struct RowsOpts<'a> {
    pub flipped: Option<&'a HashSet<String>>,
    pub query: &'a str,
    pub patterns: Option<&'a [Value]>,
    pub groups: Option<&'a [Value]>,
}

/// `asmRows(flat, names, { flipped, query, patterns, groups })` → `[{ kind, id, name, depth, path, insts, open? }]`.
pub fn asm_rows(flat: &[Value], names: &dyn Fn(&str, &str) -> String, opts: &RowsOpts) -> Vec<Value> {
    let q = js::trim(opts.query).to_lowercase();
    let patterns = opts.patterns.unwrap_or(&[]);
    let groups = opts.groups.unwrap_or(&[]);
    let mut nodes = fold(nest(flat, names), "", patterns, groups);
    if !q.is_empty() {
        nodes = find(nodes, &q);
    }
    fn walk(list: &[Node], depth: usize, path: &[String], q: &str, flipped: Option<&HashSet<String>>, out: &mut Vec<Value>) {
        for n in list {
            let group = n.kind != "inst";
            let default_open = matches!(n.kind.as_str(), "sub" | "pattern" | "rigid");
            let in_flipped = flipped.is_some_and(|f| f.contains(&n.id));
            let open = group && (!q.is_empty() || default_open != in_flipped);
            let insts: Vec<Value> = n.all.clone().unwrap_or_else(|| members(n)).into_iter().map(Value::String).collect();
            let path_v: Vec<Value> = path.iter().map(|s| Value::String(s.clone())).collect();
            let mut fields: Vec<(&str, Value)> = vec![
                ("kind", Value::String(n.kind.clone())),
                ("id", Value::String(n.id.clone())),
                ("name", n.name.clone()),
                ("depth", jv::unum(depth)),
                ("path", Value::Array(path_v)),
                ("insts", Value::Array(insts)),
            ];
            if group {
                fields.push(("open", open.into()));
            }
            out.push(jv::obj(fields));
            if open {
                let mut np = path.to_vec();
                np.push(n.id.clone());
                walk(&n.kids, depth + 1, &np, q, flipped, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&nodes, 0, &[], &q, opts.flipped, &mut out);
    out
}

/// `revealFlips(flat, names, instId, flipped, patterns, groups)`: the flips that open every group above an instance.
pub fn reveal_flips(
    flat: &[Value],
    names: &dyn Fn(&str, &str) -> String,
    inst_id: &str,
    flipped: &HashSet<String>,
    patterns: Option<&[Value]>,
    groups: Option<&[Value]>,
) -> HashSet<String> {
    let mut next = flipped.clone();
    fn walk(list: &[Node], above: &mut Vec<(String, String)>, inst_id: &str, next: &mut HashSet<String>) -> bool {
        for n in list {
            if n.kind == "inst" && n.id == inst_id {
                for (k, id) in above.iter() {
                    if matches!(k.as_str(), "sub" | "pattern" | "rigid") {
                        next.remove(id);
                    } else {
                        next.insert(id.clone());
                    }
                }
                return true;
            }
            above.push((n.kind.clone(), n.id.clone()));
            if walk(&n.kids, above, inst_id, next) {
                above.pop();
                return true;
            }
            above.pop();
        }
        false
    }
    let nodes = fold(nest(flat, names), "", patterns.unwrap_or(&[]), groups.unwrap_or(&[]));
    let mut above = Vec::new();
    walk(&nodes, &mut above, inst_id, &mut next);
    next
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

    fn names(kind: &str, id: &str) -> String {
        match (kind, id) {
            ("sub", "s1") => "Base".into(),
            ("sub", "s2") => "Bracket".into(),
            ("inst", "i1") => "Bolt (1)".into(),
            ("inst", "i2") => "Bolt (2)".into(),
            ("inst", "i3") => "Nut".into(),
            ("inst", "i4") => "Injector bolt (1)".into(),
            ("inst", "i5") => "Injector bolt (2)".into(),
            ("inst", "i6") => "Bolt (3)".into(),
            ("inst", "i7") => "Washer".into(),
            ("inst", "i8") => "Pin".into(),
            _ => id.to_string(),
        }
    }

    fn flat1() -> Vec<Value> {
        json!([
            {"kind": "sub", "id": "s1", "depth": 0},
            {"kind": "inst", "id": "i4", "depth": 1},
            {"kind": "inst", "id": "i5", "depth": 1},
            {"kind": "inst", "id": "i3", "depth": 1},
            {"kind": "sub", "id": "s2", "depth": 1},
            {"kind": "inst", "id": "i1", "depth": 2},
            {"kind": "inst", "id": "i2", "depth": 2},
            {"kind": "inst", "id": "i6", "depth": 0},
            {"kind": "inst", "id": "i7", "depth": 0},
            {"kind": "inst", "id": "i8", "depth": 0}
        ])
        .as_array()
        .unwrap()
        .clone()
    }

    fn flat2() -> Vec<Value> {
        json!([
            {"kind": "inst", "id": "i1", "depth": 0},
            {"kind": "inst", "id": "i2", "depth": 0},
            {"kind": "inst", "id": "i3", "depth": 0},
            {"kind": "inst", "id": "i7", "depth": 0}
        ])
        .as_array()
        .unwrap()
        .clone()
    }

    fn flat3() -> Vec<Value> {
        json!([
            {"kind": "inst", "id": "i1", "depth": 0},
            {"kind": "inst", "id": "i2", "depth": 0},
            {"kind": "inst", "id": "i3", "depth": 0},
            {"kind": "inst", "id": "i7", "depth": 0},
            {"kind": "inst", "id": "i8", "depth": 0}
        ])
        .as_array()
        .unwrap()
        .clone()
    }

    fn set(v: &[&str]) -> HashSet<String> {
        v.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn tree_matches_the_js_under_node() {
        // the hashes of `node tests/asm_tree_oracle.mjs <js-apps>/partcraft/app/asm-tree.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let f1 = flat1();
        let f2 = flat2();
        let f3 = flat3();
        let pats = json!([
            {"id": "a1", "source": "i1", "copies": ["i2", "i3"], "name": "Pattern A"},
            {"id": "a2", "source": "i99", "copies": ["i1"], "name": "Missing"}
        ]);
        let pats_arr = pats.as_array().unwrap();
        let pats_mc = json!([{"id": "a1", "source": "i1", "copies": ["i2", "i99"], "name": "Pattern A"}]);
        let pats_mc_arr = pats_mc.as_array().unwrap();
        let groups = json!([
            {"id": "g1", "parts": ["i1", "i2"], "name": "Rigid A"},
            {"id": "g2", "parts": ["i3", "i99"], "name": "Bad"},
            {"id": "g3", "parts": [], "name": "Empty"}
        ]);
        let groups_arr = groups.as_array().unwrap();
        let group_one = json!([{"id": "g4", "parts": ["i8"], "name": "One"}]);
        let group_one_arr = group_one.as_array().unwrap();

        let fam_cases = json!([
            "Injector bolt (12)",
            "Injector bolt<2>",
            "Injector bolt (12) ",
            "M8 x 20",
            "  (3)",
            "A (1234567)",
            "A (123456)",
            "A <1>",
            "A(2)  x",
            "",
            "   ",
            "Bolt (2) (3)",
            "Bolt\u{00a0}<2>",
            "Bolt\t(2)\n",
            "Bolt (0)",
            "Bolt (000000)",
            "Bolt (0000000)",
            "Bolt <>",
            "Bolt ( 2 )"
        ]);
        let fam_out: Vec<Value> = fam_cases.as_array().unwrap().iter().map(|s| Value::String(family_name(s.as_str().unwrap()))).collect();
        check("familyName", &Value::Array(fam_out), "43aa481ce472b46a");

        let rows = |flat: &[Value], opts: &RowsOpts| Value::Array(asm_rows(flat, &names, opts));
        check("rows1", &rows(&f1, &RowsOpts::default()), "497694ce24401b82");
        let s1 = set(&["s1"]);
        let fam_open = set(&["fam:s1:Injector bolt"]);
        let both = set(&["s1", "fam:s1:Injector bolt"]);
        check("rows1SubClosed", &rows(&f1, &RowsOpts { flipped: Some(&s1), ..Default::default() }), "f8853a1e0209fc79");
        check("rows1FamilyOpen", &rows(&f1, &RowsOpts { flipped: Some(&fam_open), ..Default::default() }), "e67cb45619bec05e");
        check("rows1BothFlips", &rows(&f1, &RowsOpts { flipped: Some(&both), ..Default::default() }), "f8853a1e0209fc79");
        check("rows1QueryInjector", &rows(&f1, &RowsOpts { query: " injector ", ..Default::default() }), "c2cc9caaa9f59d95");
        check("rows1QueryBolt", &rows(&f1, &RowsOpts { query: "BOLT", ..Default::default() }), "a4335ce7797b4b5e");
        check("rows1QueryNone", &rows(&f1, &RowsOpts { query: "zzz", ..Default::default() }), "09612b07b5ecb5a5");
        check("rows1QueryNut", &rows(&f1, &RowsOpts { query: "nut", flipped: Some(&s1), ..Default::default() }), "5dae949b2c2abe9c");

        check("rows2", &rows(&f2, &RowsOpts { patterns: Some(pats_arr), ..Default::default() }), "209a34c3032c3e65");
        let a1_flip = set(&["a1"]);
        check(
            "rows2Closed",
            &rows(&f2, &RowsOpts { patterns: Some(pats_arr), flipped: Some(&a1_flip), ..Default::default() }),
            "f3894890f26a3a52",
        );
        check(
            "rows2QueryWasher",
            &rows(&f2, &RowsOpts { patterns: Some(pats_arr), query: "wash", ..Default::default() }),
            "185c3ce26da4ddc8",
        );
        check(
            "rows2QueryBolt",
            &rows(&f2, &RowsOpts { patterns: Some(pats_arr), query: "bolt", ..Default::default() }),
            "9f839c445b97d3b1",
        );
        check("rows2PatternMissingCopy", &rows(&f2, &RowsOpts { patterns: Some(pats_mc_arr), ..Default::default() }), "36ee604bdf63f89a");

        check("rows3", &rows(&f3, &RowsOpts { groups: Some(groups_arr), ..Default::default() }), "bb71b7e2b3ad1104");
        let g1_flip = set(&["g1"]);
        check(
            "rows3Closed",
            &rows(&f3, &RowsOpts { groups: Some(groups_arr), flipped: Some(&g1_flip), ..Default::default() }),
            "59ce945c422ca30a",
        );
        check(
            "rows3QueryBolt",
            &rows(&f3, &RowsOpts { groups: Some(groups_arr), query: "bolt", ..Default::default() }),
            "e19b2314e6e4e4e7",
        );
        check("rows3One", &rows(&f3, &RowsOpts { groups: Some(group_one_arr), ..Default::default() }), "09fb7f163100af43");
        check(
            "rows3Both",
            &rows(&f3, &RowsOpts { patterns: Some(pats_arr), groups: Some(groups_arr), ..Default::default() }),
            "f0a178303b7f965f",
        );
        let empty: Vec<Value> = Vec::new();
        check("empty", &rows(&empty, &RowsOpts::default()), "09612b07b5ecb5a5");

        let rv = |flat: &[Value], inst: &str, fl: &HashSet<String>, p: Option<&[Value]>, g: Option<&[Value]>| -> Value {
            let mut v: Vec<String> = reveal_flips(flat, &names, inst, fl, p, g).into_iter().collect();
            v.sort();
            Value::Array(v.into_iter().map(Value::String).collect())
        };
        let reveal_cases = Value::Array(vec![
            rv(&f1, "i4", &set(&["s1"]), None, None),
            rv(&f1, "i4", &set(&["s1", "fam:s1:Injector bolt"]), None, None),
            rv(&f1, "i1", &set(&["s1", "s2"]), None, None),
            rv(&f1, "i1", &set(&["s1", "s2", "x"]), None, None),
            rv(&f1, "nope", &set(&["s1"]), None, None),
            rv(&f2, "i2", &set(&["a1"]), Some(pats_arr), None),
            rv(&f2, "i2", &set(&["a1", "keep"]), Some(pats_arr), None),
            rv(&f3, "i2", &set(&["g1", "x"]), None, Some(groups_arr)),
            rv(&f3, "i8", &HashSet::new(), None, Some(groups_arr)),
            rv(&f3, "i8", &HashSet::new(), None, Some(group_one_arr)),
            rv(&[], "i1", &set(&["s1"]), None, None),
        ]);
        check("reveal", &reveal_cases, "a7a5f595effeb0c6");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
