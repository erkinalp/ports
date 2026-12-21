//! water-objects.js: water mains as drawn things — the placed fittings (hydrants, valves and the like), the layout
//! with ground-following depth, the fittings the layout implies (tee, cross, bend, reducer, cap), the take-off
//! schedule and CSV, the plan items, and the mains as a LandXML pipe network and back. A design aid: the fittings
//! listed are what the layout implies, not a bill of quantities a contractor can order from.

use crate::js::{
    hypot, locale_compare, max, min, num_to_string, round, slice16_range, sort_by, strip_controls, to_js_string, trim, truthy,
};
use serde_json::{Map, Value, json};
use std::f64::consts::PI;

/// `FITTING_KINDS`: the kinds a placed fitting may be.
pub const FITTING_KINDS: [&str; 5] = ["hydrant", "valve", "airvalve", "blowoff", "meter"];
/// `MAX_FITTINGS`: the placed fitting list cap.
pub const MAX_FITTINGS: usize = 5000;

/// `COVER[units]`: the cover depth the mains lie under (1.2 m / 4 ft).
pub fn cover_of(units: &str) -> f64 {
    if units == "m" { 1.2 } else { 4.0 }
}

/// `LAYER_DEFS`: the plan layers the mains are drawn on.
pub fn layer_defs() -> Value {
    json!([
        ["C-WATR-MAIN", "wm.layer.main", 5],
        ["C-WATR-HYDR", "wm.layer.hydr", 1],
        ["C-WATR-VALV", "wm.layer.valv", 3],
        ["C-WATR-FITT", "wm.layer.fitt", 6],
        ["C-WATR-TEXT", "wm.layer.text", 7]
    ])
}

fn str_of(v: Option<&Value>, n: i64) -> String {
    let raw = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    };
    let cleaned = strip_controls(&raw, " ");
    slice16_range(trim(&cleaned), 0, Some(n))
}

/// `num(v, d)`: a JSON number that is finite, else None (no string coercion, as the JS).
fn num_v(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// A computed number as JSON (a non-finite one is `null`, as `JSON.stringify` writes it).
fn nval(x: Option<f64>) -> Value {
    match x {
        Some(v) if v.is_finite() => json!(v),
        _ => Value::Null,
    }
}

fn truthy_get(v: Option<&Value>) -> bool {
    truthy(v)
}

/// An insertion-ordered map keyed by string (the JS `Map` order: an existing key keeps its place on update).
struct Ordered {
    items: Vec<(String, Value)>,
}

impl Ordered {
    fn new() -> Ordered {
        Ordered { items: Vec::new() }
    }
    fn set(&mut self, k: String, v: Value) {
        if let Some(slot) = self.items.iter_mut().find(|(a, _)| *a == k) {
            slot.1 = v;
        } else {
            self.items.push((k, v));
        }
    }
    fn get(&self, k: &str) -> Option<&Value> {
        self.items.iter().find(|(a, _)| a == k).map(|(_, v)| v)
    }
}

fn arr_of<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[])
}

/// `cleanFittings(list, water)`: the placed fittings of an untrusted file — valid `wf…` ids, a known kind, a host on a
/// node (a hydrant only) or along a pipe (its `t` clamped 0..1, default 0.5), a numeric `dia` kept when positive, the
/// name and note cleaned and bounded.
pub fn clean_fittings(list: Option<&Value>, water: &Value) -> Value {
    let nodes: Vec<&Value> = arr_of(water, "nodes").iter().filter_map(|n| n.get("id")).collect();
    let pipes: Vec<&Value> = arr_of(water, "pipes").iter().filter_map(|p| p.get("id")).collect();
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<Value> = Vec::new();
    let src: &[Value] = list.and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    let id_re = crate::re!(r"^wf\d{1,16}$");
    for f in src.iter().take(MAX_FITTINGS) {
        if !f.is_object() {
            continue;
        }
        let Some(kind) = f.get("kind").and_then(Value::as_str).filter(|k| FITTING_KINDS.contains(k)) else { continue };
        let id_s = to_js_string(f.get("id").unwrap_or(&Value::Null));
        if !crate::js::test(id_re, &id_s) || seen.iter().any(|x| x == &id_s) {
            continue;
        }
        let h = f.get("host").cloned().unwrap_or_else(|| json!({}));
        let mut host: Option<Value> = None;
        if let Some(node) = h.get("node").filter(|v| v.is_string() && nodes.iter().any(|n| *n == *v)) {
            host = Some(json!({ "node": node }));
        } else if let Some(pipe) = h.get("pipe").filter(|v| v.is_string() && pipes.iter().any(|p| *p == *v)) {
            let t = num_v(h.get("t")).unwrap_or(0.5);
            host = Some(json!({ "pipe": pipe, "t": min(1.0, max(0.0, t)) }));
        }
        let Some(host) = host else { continue };
        if kind == "hydrant" && host.get("node").is_none() {
            continue;
        }
        seen.push(id_s.clone());
        let mut o = Map::new();
        o.insert("id".into(), json!(id_s));
        o.insert("kind".into(), json!(kind));
        o.insert("host".into(), host);
        if num_v(f.get("dia")).is_some_and(|d| d > 0.0) {
            o.insert("dia".into(), f.get("dia").cloned().unwrap_or(Value::Null));
        }
        o.insert("name".into(), json!(str_of(f.get("name"), 60)));
        o.insert("note".into(), json!(str_of(f.get("note"), 200)));
        out.push(Value::Object(o));
    }
    Value::Array(out)
}

/// The position of a node's object: `{ x, y, z }` with z at its ground (a reservoir or tank at the ground, the rest
/// `cover` under it); when the node has no z the caller's `zAt` is asked.
fn node_at(n: &Value, c: f64, z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>) -> Value {
    let nx = n.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let ny = n.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let kind = n.get("kind").and_then(Value::as_str).unwrap_or("");
    let g = match n.get("z") {
        Some(Value::Null) | None => z_at.and_then(|f| f(nx, ny)).filter(|x| x.is_finite()),
        Some(Value::Number(x)) => x.as_f64(),
        // a non-null non-number stays a value in JS and the arithmetic is NaN
        Some(_) => Some(f64::NAN),
    };
    let z = match g {
        None => Value::Null,
        Some(g) if !g.is_finite() => Value::Null,
        Some(g) => json!(if kind == "reservoir" || kind == "tank" { g } else { g - c }),
    };
    json!({ "x": nval(Some(nx)), "y": nval(Some(ny)), "z": z })
}

fn node_xy(n: &Value) -> (f64, f64) {
    (n.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), n.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN))
}

/// The angle a line turns at q going p → q → r, in degrees.
fn turn_deg(p: &Value, q: &Value, r: &Value) -> f64 {
    let (px, py) = node_xy(p);
    let (qx, qy) = node_xy(q);
    let (rx, ry) = node_xy(r);
    let a = (qy - py).atan2(qx - px);
    let b = (ry - qy).atan2(rx - qx);
    let mut d = (b - a).abs();
    if d > PI {
        d = 2.0 * PI - d;
    }
    d * 180.0 / PI
}

/// `d || 0` of a pipe diameter.
fn d_or_zero(v: Option<&Value>) -> f64 {
    if truthy(v) { num_v(v).unwrap_or(f64::NAN) } else { 0.0 }
}

/// `x || null` of a diameter.
fn d_or_null(x: f64) -> Value {
    if x != 0.0 && x.is_finite() { json!(x) } else { Value::Null }
}

/// `layout(water, units, { cover, zAt })`: the mains as pipes lying `cover` under the ground (z from the node, else
/// `zAt`), the placed fittings on their nodes / along their pipes, and the fittings the layout implies at junctions:
/// a cross (four or more pipes), a tee (three), a bend (two turning ≥ 5°, with the angle), a reducer (two of
/// different size), a cap (a dead end).
pub fn layout(water: &Value, units: &str, cover: Option<f64>, z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>) -> Value {
    let c = cover.unwrap_or(cover_of(if units == "m" { "m" } else { "ft" }));
    let nodes = arr_of(water, "nodes");
    let find_node = |id: Option<&Value>| -> Option<&Value> {
        let id = id?;
        nodes.iter().rev().find(|n| n.get("id") == Some(id))
    };
    let mut pipes: Vec<Value> = Vec::new();
    let mut valid: Vec<(&Value, &Value, &Value)> = Vec::new(); // (pipe, a node, b node)
    for p in arr_of(water, "pipes") {
        let Some(a) = find_node(p.get("a")) else { continue };
        let Some(b) = find_node(p.get("b")) else { continue };
        valid.push((p, a, b));
        let name = if truthy_get(p.get("name")) {
            p.get("name").cloned().unwrap_or(Value::Null)
        } else {
            p.get("id").cloned().unwrap_or(Value::Null)
        };
        let d = match p.get("d") {
            None | Some(Value::Null) => Value::Null,
            Some(v) => v.clone(),
        };
        let len = match p.get("length") {
            None | Some(Value::Null) => {
                let (ax, ay) = node_xy(a);
                let (bx, by) = node_xy(b);
                nval(Some(hypot(ax - bx, ay - by)))
            }
            Some(v) => v.clone(),
        };
        let mut o = Map::new();
        o.insert("id".into(), p.get("id").cloned().unwrap_or(Value::Null));
        o.insert("name".into(), name);
        o.insert("a".into(), node_at(a, c, z_at));
        o.insert("b".into(), node_at(b, c, z_at));
        o.insert("d".into(), d);
        o.insert("len".into(), len);
        o.insert("kind".into(), p.get("kind").cloned().unwrap_or(Value::Null));
        o.insert("status".into(), p.get("status").cloned().unwrap_or(Value::Null));
        pipes.push(Value::Object(o));
    }
    let mut fixtures: Vec<Value> = Vec::new();
    // placed objects
    for f in arr_of(water, "fittings") {
        let Some(kind) = f.get("kind").cloned() else { continue };
        let host = f.get("host").cloned().unwrap_or_else(|| json!({}));
        let fname = if truthy_get(f.get("name")) {
            f.get("name").cloned().unwrap_or(Value::Null)
        } else {
            f.get("id").cloned().unwrap_or(Value::Null)
        };
        let label = if truthy_get(f.get("name")) { f.get("name").cloned().unwrap_or(Value::Null) } else { json!("") };
        if truthy_get(host.get("node")) {
            let Some(n) = find_node(host.get("node")) else { continue };
            let pt = node_at(n, c, z_at);
            let mut o = Map::new();
            o.insert("id".into(), f.get("id").cloned().unwrap_or(Value::Null));
            o.insert("kind".into(), kind);
            o.insert("source".into(), json!("placed"));
            o.insert("x".into(), pt.get("x").cloned().unwrap_or(Value::Null));
            o.insert("y".into(), pt.get("y").cloned().unwrap_or(Value::Null));
            o.insert("z".into(), pt.get("z").cloned().unwrap_or(Value::Null));
            o.insert(
                "dia".into(),
                match f.get("dia") {
                    None | Some(Value::Null) => Value::Null,
                    Some(v) => v.clone(),
                },
            );
            o.insert("name".into(), fname);
            o.insert("host".into(), host);
            o.insert("label".into(), label);
            fixtures.push(Value::Object(o));
        } else {
            let Some(p) = pipes.iter().find(|p| p.get("id") == host.get("pipe")) else { continue };
            let t = host.get("t").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let g = |k: &str, axis: &str| p.get(k).and_then(|q| q.get(axis)).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let (ax, ay, bx, by) = (g("a", "x"), g("a", "y"), g("b", "x"), g("b", "y"));
            let az = p.get("a").and_then(|q| q.get("z")).and_then(Value::as_f64);
            let bz = p.get("b").and_then(|q| q.get("z")).and_then(Value::as_f64);
            let x = ax + (bx - ax) * t;
            let y = ay + (by - ay) * t;
            let z = match (az, bz) {
                (Some(a), Some(b)) if a.is_finite() && b.is_finite() => json!(a + (b - a) * t),
                _ => Value::Null,
            };
            let mut o = Map::new();
            o.insert("id".into(), f.get("id").cloned().unwrap_or(Value::Null));
            o.insert("kind".into(), kind);
            o.insert("source".into(), json!("placed"));
            o.insert("x".into(), nval(Some(x)));
            o.insert("y".into(), nval(Some(y)));
            o.insert("z".into(), z);
            o.insert(
                "dia".into(),
                match f.get("dia") {
                    None | Some(Value::Null) => p.get("d").cloned().unwrap_or(Value::Null),
                    Some(v) => v.clone(),
                },
            );
            o.insert("name".into(), fname);
            o.insert("host".into(), host);
            o.insert("label".into(), label);
            fixtures.push(Value::Object(o));
        }
    }
    // derived from the layout (junctions only)
    for n in nodes {
        if n.get("kind").and_then(Value::as_str) != Some("junction") {
            continue;
        }
        let nid = n.get("id").cloned().unwrap_or(Value::Null);
        // the links at this node in pipe order: pipe where a == id, then pipe where b == id
        let mut links: Vec<(&Value, &Value)> = Vec::new();
        for (p, a, b) in &valid {
            if p.get("kind").and_then(Value::as_str) != Some("pipe") {
                continue;
            }
            if a.get("id") == Some(&nid) {
                links.push((p, b));
            }
            if b.get("id") == Some(&nid) {
                links.push((p, a));
            }
        }
        let k = links.len();
        let pt = node_at(n, c, z_at);
        let base = |o: &mut Map<String, Value>| {
            o.insert("source".into(), json!("derived"));
            o.insert("x".into(), pt.get("x").cloned().unwrap_or(Value::Null));
            o.insert("y".into(), pt.get("y").cloned().unwrap_or(Value::Null));
            o.insert("z".into(), pt.get("z").cloned().unwrap_or(Value::Null));
            o.insert("host".into(), json!({ "node": nid }));
            o.insert("name".into(), if truthy_get(n.get("name")) { n.get("name").cloned().unwrap_or(Value::Null) } else { nid.clone() });
            o.insert("label".into(), json!(""));
        };
        if k >= 4 {
            let dia = links.iter().map(|(p, _)| d_or_zero(p.get("d"))).fold(f64::NEG_INFINITY, f64::max);
            let mut o = Map::new();
            o.insert("id".into(), json!(format!("cross:{}", to_js_string(&nid))));
            o.insert("kind".into(), json!("cross"));
            o.insert("dia".into(), d_or_null(dia));
            base(&mut o);
            fixtures.push(Value::Object(o));
        } else if k == 3 {
            let dia = links.iter().map(|(p, _)| d_or_zero(p.get("d"))).fold(f64::NEG_INFINITY, f64::max);
            let mut o = Map::new();
            o.insert("id".into(), json!(format!("tee:{}", to_js_string(&nid))));
            o.insert("kind".into(), json!("tee"));
            o.insert("dia".into(), d_or_null(dia));
            base(&mut o);
            fixtures.push(Value::Object(o));
        } else if k == 2 {
            let (l1, l2) = (links[0], links[1]);
            let ang = turn_deg(l1.1, n, l2.1);
            let d1 = l1.0.get("d");
            let d2 = l2.0.get("d");
            if d_or_zero(d1) != d_or_zero(d2) && truthy_get(d1) && truthy_get(d2) {
                let a = num_v(d1).unwrap_or(f64::NAN);
                let b = num_v(d2).unwrap_or(f64::NAN);
                let mut o = Map::new();
                o.insert("id".into(), json!(format!("reducer:{}", to_js_string(&nid))));
                o.insert("kind".into(), json!("reducer"));
                o.insert("dia".into(), nval(Some(max(a, b))));
                o.insert("dia2".into(), nval(Some(min(a, b))));
                base(&mut o);
                fixtures.push(Value::Object(o));
            }
            if ang >= 5.0 {
                let dia = max(d_or_zero(d1), d_or_zero(d2));
                let mut o = Map::new();
                o.insert("id".into(), json!(format!("bend:{}", to_js_string(&nid))));
                o.insert("kind".into(), json!("bend"));
                o.insert("dia".into(), d_or_null(dia));
                o.insert("angle".into(), json!(round(ang * 10.0) / 10.0));
                base(&mut o);
                fixtures.push(Value::Object(o));
            }
        } else if k == 1 {
            let mut o = Map::new();
            o.insert("id".into(), json!(format!("cap:{}", to_js_string(&nid))));
            o.insert("kind".into(), json!("cap"));
            o.insert("dia".into(), d_or_null(d_or_zero(links[0].0.get("d"))));
            base(&mut o);
            fixtures.push(Value::Object(o));
        }
    }
    json!({ "pipes": pipes, "fixtures": fixtures, "cover": c })
}

/// `sizeText(d, units)`: a size as "200 mm" / "8 in" (10ths), or an em dash when there is none.
fn size_text(d: Option<f64>, units: &str) -> String {
    match d {
        Some(x) if x != 0.0 && x.is_finite() => {
            format!("{}{}", num_to_string(round(x * 10.0) / 10.0), if units == "m" { " mm" } else { " in" })
        }
        _ => "—".to_string(),
    }
}

fn size_of(v: Option<&Value>) -> Option<f64> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite()),
        Some(_) => None,
    }
}

/// `schedule(fixtures, pipes, units)`: the take-off list — the fittings counted by kind and size, the pipe mains
/// counted and summed by size, each sorted (fittings by kind then size, pipes by size).
pub fn schedule(fixtures: &Value, pipes: &Value, _units: &str) -> Value {
    let mut fkeys: Vec<String> = Vec::new();
    let mut f: Vec<(String, Value)> = Vec::new();
    for x in fixtures.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        let kind = x.get("kind").cloned().unwrap_or(Value::Null);
        let dia = x.get("dia").cloned().unwrap_or(Value::Null);
        let key = format!("{}|{}", to_js_string(&kind), if dia.is_null() { String::new() } else { to_js_string(&dia) });
        if let Some(slot) = f.iter_mut().find(|(k, _)| *k == key) {
            if let Some(c) = slot.1.get("count").and_then(Value::as_f64) {
                slot.1["count"] = json!(c + 1.0);
            }
        } else {
            let mut o = Map::new();
            o.insert("kind".into(), kind);
            o.insert("size".into(), dia);
            o.insert("count".into(), json!(1));
            fkeys.push(key.clone());
            f.push((key, Value::Object(o)));
        }
    }
    let mut p: Vec<(String, Value)> = Vec::new();
    for x in pipes.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if x.get("kind").and_then(Value::as_str) != Some("pipe") {
            continue;
        }
        let d = x.get("d").cloned().unwrap_or(Value::Null);
        let key = if d.is_null() { String::new() } else { to_js_string(&d) };
        let len = x.get("len").and_then(Value::as_f64).unwrap_or(f64::NAN);
        if let Some(slot) = p.iter_mut().find(|(k, _)| *k == key) {
            if let Some(c) = slot.1.get("count").and_then(Value::as_f64) {
                slot.1["count"] = json!(c + 1.0);
            }
            let l0 = slot.1.get("length").and_then(Value::as_f64).unwrap_or(0.0);
            slot.1["length"] = json!(l0 + len);
        } else {
            let mut o = Map::new();
            o.insert("size".into(), d);
            o.insert("count".into(), json!(1));
            o.insert("length".into(), json!(len));
            p.push((key, Value::Object(o)));
        }
    }
    let mut fittings: Vec<Value> = f.into_iter().map(|(_, v)| v).collect();
    let cmp_f = |a: &Value, b: &Value| -> f64 {
        let ka = a.get("kind").map(|v| if truthy(Some(v)) { to_js_string(v) } else { String::new() }).unwrap_or_default();
        let kb = b.get("kind").map(|v| if truthy(Some(v)) { to_js_string(v) } else { String::new() }).unwrap_or_default();
        let c = locale_compare(&ka, &kb);
        if c != 0.0 {
            c
        } else {
            let sa = size_of(a.get("size")).unwrap_or(0.0);
            let sb = size_of(b.get("size")).unwrap_or(0.0);
            sa - sb
        }
    };
    sort_by(&mut fittings, cmp_f);
    let mut sp: Vec<Value> = p.into_iter().map(|(_, v)| v).collect();
    let cmp_p = |a: &Value, b: &Value| -> f64 { size_of(a.get("size")).unwrap_or(0.0) - size_of(b.get("size")).unwrap_or(0.0) };
    sort_by(&mut sp, cmp_p);
    json!({ "fittings": fittings, "pipes": sp })
}

fn formula_start(s: &str) -> bool {
    matches!(s.chars().next(), Some('=' | '+' | '-' | '@' | '\t' | '\r'))
}

fn csv_cell(c: &str) -> String {
    let quote = formula_start(c) || c.contains(['"', ',', '\r', '\n']);
    if quote { format!("\"{}{}\"", if formula_start(c) { "'" } else { "" }, c.replace('"', "\"\"")) } else { c.to_string() }
}

fn csv_row(cells: &[String]) -> String {
    cells.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(",")
}

/// `scheduleCsv(sched, units, words)`: the take-off list as CSV lines (header, the pipes, then the fittings), every
/// cell quoted and formula-guarded the way the app's CSV writer does it.
pub fn schedule_csv(sched: &Value, units: &str, words: &dyn Fn(&str) -> String) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(csv_row(&[words("wm.sch.what"), words("wm.sch.size"), words("wm.sch.count"), words("wm.sch.length")]));
    for r in sched.get("pipes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]) {
        let size = size_text(size_of(r.get("size")), units);
        let count = r.get("count").map(to_js_string).unwrap_or_default();
        let len = r.get("length").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let length = num_to_string(round(len * 100.0) / 100.0);
        lines.push(csv_row(&[words("wm.sch.pipe"), size, count, length]));
    }
    for r in sched.get("fittings").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]) {
        let kind = r.get("kind").map(to_js_string).unwrap_or_default();
        let size = size_text(size_of(r.get("size")), units);
        let count = r.get("count").map(to_js_string).unwrap_or_default();
        lines.push(csv_row(&[words(&format!("wm.fit.{kind}")), size, count, String::new()]));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

fn text_item(x: f64, y: f64, mm: f64, rot: f64, align: &str, text: String) -> Value {
    let mut o = Map::new();
    o.insert("layer".into(), json!("C-WATR-TEXT"));
    o.insert("kind".into(), json!("text"));
    o.insert("x".into(), nval(Some(x)));
    o.insert("y".into(), nval(Some(y)));
    o.insert("mm".into(), json!(mm));
    o.insert("rot".into(), nval(Some(rot)));
    o.insert("align".into(), json!(align));
    o.insert("middle".into(), json!(true));
    o.insert("text".into(), json!(text));
    Value::Object(o)
}

fn poly_item(layer: &str, pts: Vec<(f64, f64)>, closed: bool) -> Value {
    let pts: Vec<Value> = pts.into_iter().map(|(x, y)| json!({ "x": nval(Some(x)), "y": nval(Some(y)) })).collect();
    json!({ "layer": layer, "kind": "poly", "pts": pts, "closed": closed })
}

fn arc_item(layer: &str, x: f64, y: f64, r: f64) -> Value {
    json!({ "layer": layer, "kind": "arc", "c": { "x": nval(Some(x)), "y": nval(Some(y)) }, "r": nval(Some(r)), "a0": 0, "a1": 2.0 * PI })
}

/// `sceneItems(water, units, { mmPerUnit, zAt, words })`: the plan and CAD items on the C-WATR-MAIN / -HYDR / -VALV /
/// -FITT / -TEXT layers — every main as a polyline with its size (and kind word) text, each hydrant as a circle with a
/// cross (and its label), each valve as the bow-tie, and the implicit fittings as their symbols.
pub fn scene_items(
    water: &Value,
    units: &str,
    mm_per_unit: f64,
    z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>,
    words: &dyn Fn(&str) -> String,
) -> Value {
    let nodes = arr_of(water, "nodes");
    if nodes.is_empty() {
        return json!([]);
    }
    let lay = layout(water, units, None, z_at);
    let u = |mm: f64| mm / mm_per_unit;
    let mut out: Vec<Value> = Vec::new();
    for p in lay.get("pipes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]) {
        let g = |k: &str, axis: &str| p.get(k).and_then(|q| q.get(axis)).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let (ax, ay, bx, by) = (g("a", "x"), g("a", "y"), g("b", "x"), g("b", "y"));
        out.push(poly_item("C-WATR-MAIN", vec![(ax, ay), (bx, by)], false));
        let d = p.get("d");
        if truthy(d) {
            let (dx, dy) = (bx - ax, by - ay);
            let l0 = hypot(dx, dy);
            let l = if l0 != 0.0 && l0.is_finite() { l0 } else { 1.0 };
            let mut rot = dy.atan2(dx);
            if rot > PI / 2.0 {
                rot -= PI;
            } else if rot < -PI / 2.0 {
                rot += PI;
            }
            let x = (ax + bx) / 2.0 - (dy / l) * u(1.6);
            let y = (ay + by) / 2.0 + (dx / l) * u(1.6);
            let kind = p.get("kind").cloned().unwrap_or(Value::Null);
            let mut txt = size_text(size_of(d), units);
            if kind.as_str() != Some("pipe") {
                txt.push(' ');
                txt.push_str(&words(&format!("wm.{}", to_js_string(&kind))));
            }
            out.push(text_item(x, y, 1.8, rot, "center", txt));
        }
    }
    for f in lay.get("fixtures").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]) {
        let kind = f.get("kind").and_then(Value::as_str).unwrap_or("");
        let r = u(if kind == "hydrant" { 1.6 } else { 1.1 });
        let x = f.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let y = f.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
        if kind == "hydrant" {
            out.push(arc_item("C-WATR-HYDR", x, y, r));
            out.push(poly_item("C-WATR-HYDR", vec![(x - r, y), (x + r, y)], false));
            out.push(poly_item("C-WATR-HYDR", vec![(x, y - r), (x, y + r)], false));
            let label = f.get("label").cloned().unwrap_or(Value::Null);
            if truthy(Some(&label)) {
                out.push(text_item(x + r * 1.5, y, 1.8, 0.0, "left", to_js_string(&label)));
            }
        } else if matches!(kind, "valve" | "airvalve" | "blowoff" | "meter") {
            out.push(poly_item(
                "C-WATR-VALV",
                vec![(x - r, y - r * 0.7), (x + r, y + r * 0.7), (x + r, y - r * 0.7), (x - r, y + r * 0.7)],
                true,
            ));
            if kind != "valve" {
                out.push(text_item(x + r * 1.5, y, 1.5, 0.0, "left", words(&format!("wm.fit.{kind}"))));
            }
        } else if kind == "tee" || kind == "cross" {
            out.push(arc_item("C-WATR-FITT", x, y, r * 0.55));
        } else if kind == "bend" {
            out.push(poly_item("C-WATR-FITT", vec![(x - r * 0.6, y - r * 0.6), (x + r * 0.6, y + r * 0.6)], false));
            let angle = f.get("angle").cloned().unwrap_or(Value::Null);
            out.push(text_item(x + r * 1.2, y - r * 1.2, 1.4, 0.0, "left", format!("{}°", to_js_string(&angle))));
        } else if kind == "cap" {
            out.push(poly_item(
                "C-WATR-FITT",
                vec![(x - r * 0.7, y - r * 0.7), (x + r * 0.7, y - r * 0.7), (x + r * 0.7, y + r * 0.7), (x - r * 0.7, y + r * 0.7)],
                true,
            ));
        } else if kind == "reducer" {
            out.push(poly_item(
                "C-WATR-FITT",
                vec![(x - r, y - r * 0.5), (x + r, y - r * 0.2), (x + r, y + r * 0.2), (x - r, y + r * 0.5)],
                true,
            ));
        }
    }
    Value::Array(out)
}

/// `waterNetwork(water, units, { cover, zAt, name })`: the mains as a pipe network the LandXML writer takes — a
/// structure at every node the mains reach (a hydrant carrying `desc`), a pipe per main with its inverts at the
/// ground less the cover (a reservoir or tank at its ground).
pub fn water_network(
    water: &Value,
    units: &str,
    cover: Option<f64>,
    z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>,
    name: Option<&str>,
) -> Value {
    let lay = layout(water, units, cover, z_at);
    let m = units == "m";
    let mut hyd: Vec<String> = Vec::new();
    for f in lay.get("fixtures").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]) {
        if f.get("kind").and_then(Value::as_str) == Some("hydrant") {
            if let Some(node) = f.get("host").and_then(|h| h.get("node")).filter(|v| truthy(Some(v))) {
                let k = to_js_string(node);
                if !hyd.contains(&k) {
                    hyd.push(k);
                }
            }
        }
    }
    let mut z = Ordered::new();
    let mut pipes: Vec<Value> = Vec::new();
    let src_pipes = arr_of(water, "pipes");
    for p in lay.get("pipes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]) {
        if p.get("kind").and_then(Value::as_str) != Some("pipe") {
            continue;
        }
        let az = p.get("a").and_then(|a| a.get("z")).cloned().unwrap_or(Value::Null);
        let bz = p.get("b").and_then(|b| b.get("z")).cloned().unwrap_or(Value::Null);
        if az.is_null() || bz.is_null() {
            continue;
        }
        let Some(src) = src_pipes.iter().find(|q| q.get("id") == p.get("id")) else { continue };
        let mut o = Map::new();
        o.insert("id".into(), p.get("id").cloned().unwrap_or(Value::Null));
        o.insert("name".into(), p.get("name").cloned().unwrap_or(Value::Null));
        o.insert("from".into(), src.get("a").cloned().unwrap_or(Value::Null));
        o.insert("to".into(), src.get("b").cloned().unwrap_or(Value::Null));
        o.insert("invUp".into(), az.clone());
        o.insert("invDn".into(), bz.clone());
        o.insert("dia".into(), json!(d_or_zero(p.get("d"))));
        pipes.push(Value::Object(o));
        if let Some(a) = src.get("a") {
            z.set(to_js_string(a), az);
        }
        if let Some(b) = src.get("b") {
            z.set(to_js_string(b), bz);
        }
    }
    let nodes = arr_of(water, "nodes");
    let mut structures: Vec<Value> = Vec::new();
    for (id, _) in &z.items {
        let Some(n) = nodes.iter().rev().find(|n| n.get("id").map(to_js_string).as_deref() == Some(id.as_str())) else { continue };
        let nid = n.get("id").cloned().unwrap_or(Value::Null);
        let mut o = Map::new();
        o.insert("id".into(), json!(id));
        o.insert("name".into(), if truthy_get(n.get("name")) { n.get("name").cloned().unwrap_or(Value::Null) } else { nid });
        o.insert("x".into(), n.get("x").cloned().unwrap_or(Value::Null));
        o.insert("y".into(), n.get("y").cloned().unwrap_or(Value::Null));
        o.insert("dia".into(), json!(if m { 150 } else { 6 }));
        o.insert(
            "rimShown".into(),
            match n.get("z") {
                None | Some(Value::Null) => Value::Null,
                Some(v) => v.clone(),
            },
        );
        o.insert("sump".into(), Value::Null);
        if hyd.iter().any(|h| h == id) {
            o.insert("desc".into(), json!("Hydrant"));
        }
        structures.push(Value::Object(o));
    }
    json!({ "name": name.unwrap_or("Water mains"), "type": "water", "structures": structures, "pipes": pipes })
}

/// `waterFromNetwork(net, units, { cover })`: a LandXML pipe network read back as water mains — a node at each
/// structure (ground = rim when finite, else the highest invert at it plus the cover), a pipe between them with its
/// size, dropping pipes whose ends are not structures or are the same.
pub fn water_from_network(net: &Value, units: &str, cover: Option<f64>) -> Value {
    let c = cover.unwrap_or(cover_of(if units == "m" { "m" } else { "ft" }));
    let in_pipes = arr_of(net, "pipes");
    let mut top = Ordered::new();
    for p in in_pipes {
        for (id, v) in [(p.get("from"), p.get("invUp")), (p.get("to"), p.get("invDn"))] {
            let Some(id) = id else { continue };
            let Some(x) = num_v(v) else { continue };
            let key = to_js_string(id);
            let cur = top.get(&key).and_then(Value::as_f64).unwrap_or(f64::NEG_INFINITY);
            top.set(key, json!(max(cur, x)));
        }
    }
    let structures = arr_of(net, "structures");
    let mut nodes: Vec<Value> = Vec::new();
    let mut src_to_id: Vec<(String, String)> = Vec::new();
    for (i, x) in structures.iter().enumerate() {
        let nid = format!("wm{}", i.saturating_add(1));
        let src = x.get("id").cloned().unwrap_or(Value::Null);
        let rim = x.get("rim");
        let z = match rim {
            Some(Value::Number(n)) if n.as_f64().is_some_and(|v| v.is_finite()) => json!(n.as_f64().unwrap_or(f64::NAN)),
            _ => match top.get(&to_js_string(&src)).and_then(Value::as_f64) {
                Some(t) => json!(t + c),
                None => Value::Null,
            },
        };
        let mut o = Map::new();
        o.insert("id".into(), json!(nid));
        o.insert("name".into(), json!(str_of(x.get("name"), 60)));
        o.insert("x".into(), x.get("x").cloned().unwrap_or(Value::Null));
        o.insert("y".into(), x.get("y").cloned().unwrap_or(Value::Null));
        o.insert("z".into(), z);
        o.insert("demand".into(), json!(0));
        o.insert("kind".into(), json!("junction"));
        nodes.push(Value::Object(o));
        let key = to_js_string(&src);
        if let Some(slot) = src_to_id.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = nid;
        } else {
            src_to_id.push((key, nid));
        }
    }
    let find = |id: Option<&Value>| -> Option<String> {
        let id = id?;
        let key = to_js_string(id);
        src_to_id.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())
    };
    let mut pipes: Vec<Value> = Vec::new();
    for (i, p) in in_pipes.iter().enumerate() {
        let Some(a) = find(p.get("from")) else { continue };
        let Some(b) = find(p.get("to")) else { continue };
        if a == b {
            continue;
        }
        let dia = match p.get("dia") {
            Some(Value::Number(n)) if n.as_f64().is_some_and(|v| v > 0.0) => p.get("dia").cloned().unwrap_or(Value::Null),
            Some(Value::Number(_)) => Value::Null,
            _ => Value::Null,
        };
        let mut o = Map::new();
        o.insert("id".into(), json!(format!("wp{}", i.saturating_add(1))));
        o.insert("name".into(), json!(str_of(p.get("name"), 60)));
        o.insert("a".into(), json!(a));
        o.insert("b".into(), json!(b));
        o.insert("kind".into(), json!("pipe"));
        o.insert("length".into(), Value::Null);
        o.insert("d".into(), dia);
        o.insert("status".into(), json!("open"));
        pipes.push(Value::Object(o));
    }
    json!({ "nodes": nodes, "pipes": pipes })
}
