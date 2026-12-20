//! rc/loose.js — bars read from a file, kept as their geometry (cc-rc, 0.9 RC.1): the geometry helpers, shape
//! classification and the untrusted loose-bar clean; the IFC `readRebar` reader itself waits for the IFC call surface.

use crate::geom::{V3, add, cross, dot, len, mul, norm, sub};
use crate::js::{acos, cos, round, to_number, truthy};
use serde_json::{Map, Value, json};

/// A bar size from the table (`{ name, db }` in table order).
#[derive(Clone, Debug, PartialEq)]
pub struct BarSize {
    pub name: String,
    pub db: f64,
}
fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0 + 0.0
}
fn p3(v: &Value) -> Option<V3> {
    let a = v.as_array()?;
    if a.len() != 3 {
        return None;
    }
    let x = to_number(a.first()?);
    let y = to_number(a.get(1)?);
    let z = to_number(a.get(2)?);
    if ![x, y, z].iter().all(|v| v.is_finite() && v.abs() <= 1e7) {
        return None;
    }
    Some([x, y, z])
}
/// `barFor(db, bars)`: the bar size of the table within 0.6 mm of a diameter.
pub fn bar_for(db: f64, bars: &[BarSize]) -> Option<BarSize> {
    let mut best: Option<BarSize> = None;
    let mut d = 0.6;
    for b in bars {
        let e = (b.db - db).abs();
        if e <= d {
            best = Some(b.clone());
            d = e;
        }
    }
    best
}
/// The angle (degrees) of each bend of a vertex polyline.
pub fn bends(pts: &[V3]) -> Vec<f64> {
    let mut o = Vec::new();
    for i in 1..pts.len().saturating_sub(1) {
        let (Some(&prev), Some(&cur), Some(&next)) = (pts.get(i - 1), pts.get(i), pts.get(i + 1)) else { continue };
        let a = norm(sub(cur, prev));
        let b = norm(sub(next, cur));
        o.push(acos(dot(a, b).clamp(-1.0, 1.0)) * 180.0 / std::f64::consts::PI);
    }
    o
}
/// `classify(pts)` → S | L | U | T | K.
pub fn classify(pts: &[V3]) -> &'static str {
    let bd = bends(pts);
    if bd.is_empty() {
        return "S";
    }
    let near = |v: f64, w: f64| (v - w).abs() < 3.0;
    if bd.len() == 1 && near(bd.first().copied().unwrap_or(0.0), 90.0) {
        return "L";
    }
    if bd.len() == 2
        && near(bd.first().copied().unwrap_or(0.0), 90.0)
        && near(bd.get(1).copied().unwrap_or(0.0), 90.0)
        && let (Some(&p0), Some(&p1), Some(&p2), Some(&p3)) = (pts.first(), pts.get(1), pts.get(2), pts.get(3))
    {
        let n1 = cross(sub(p1, p0), sub(p2, p1));
        let n2 = cross(sub(p2, p1), sub(p3, p2));
        if dot(norm(n1), norm(n2)) > 0.99 {
            return "U";
        }
    }
    if bd.len() == 5
        && near(bd.first().copied().unwrap_or(0.0), 135.0)
        && near(bd.get(4).copied().unwrap_or(0.0), 135.0)
        && bd.get(1..4).is_some_and(|s| s.iter().all(|v| near(*v, 90.0)))
    {
        return "T";
    }
    "K"
}
/// `tidy(pts)`: drops vertices where the polyline goes straight on (within 0.5°) and points closer than 0.01 mm.
pub fn tidy(pts: &[V3]) -> Vec<V3> {
    let mut p: Vec<V3> = Vec::new();
    for q in pts {
        if p.last().is_none_or(|last| len(sub(*q, *last)) > 0.01) {
            p.push(*q);
        }
    }
    let mut i = p.len().saturating_sub(2);
    while i >= 1 {
        let (Some(&a0), Some(&a1), Some(&a2)) = (p.get(i - 1), p.get(i), p.get(i + 1)) else {
            i -= 1;
            continue;
        };
        let a = norm(sub(a1, a0));
        let b = norm(sub(a2, a1));
        if dot(a, b) > cos(0.5 * std::f64::consts::PI / 180.0) {
            p.remove(i);
        }
        i -= 1;
    }
    p
}
/// `arcVertex(a, m, b)` → `{ v, r }` for an arc as the vertex where the end tangents meet and its radius, or None.
pub fn arc_vertex(a: V3, m: V3, b: V3) -> Option<Value> {
    let ab = sub(b, a);
    let am = sub(m, a);
    let n = cross(ab, am);
    if len(n) < 1e-9 {
        return None;
    }
    let a2 = dot(ab, ab);
    let m2 = dot(am, am);
    let nn = dot(n, n);
    let c = add(a, mul(add(mul(cross(n, ab), m2), mul(cross(am, n), a2)), 1.0 / (2.0 * nn)));
    let r = len(sub(a, c));
    let t1 = norm(cross(n, sub(a, c)));
    let t2 = norm(cross(n, sub(b, c)));
    let w = sub(b, a);
    let d = dot(t1, t2);
    let den = 1.0 - d * d;
    if den < 1e-12 {
        return None;
    }
    let s = (dot(w, t1) - d * dot(w, t2)) / den;
    let v = add(a, mul(t1, s));
    Some(json!({ "v": [r3(v[0]), r3(v[1]), r3(v[2])], "r": r }))
}
fn text(v: Option<&Value>, max_n: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(v) => crate::js::to_js_string(v),
    };
    let cleaned: String = s
        .chars()
        .filter(|c| {
            let u = *c as u32;
            !(u <= 0x1f || (0x7f..=0x9f).contains(&u) || (0x202a..=0x202e).contains(&u) || (0x2066..=0x2069).contains(&u))
        })
        .collect();
    crate::js::slice16(cleaned.trim(), max_n)
}
/// `cleanLoose(b, bars)`: a loose bar from a saved model (untrusted), or None.
pub fn clean_loose(b: &Value, bars: &[BarSize]) -> Option<Value> {
    if !b.is_object() {
        return None;
    }
    let pts_in = b.get("pts")?.as_array()?;
    if pts_in.len() < 2 || pts_in.len() > 64 {
        return None;
    }
    let mut pts: Vec<V3> = Vec::new();
    for p in pts_in {
        pts.push(p3(p)?);
    }
    let db = to_number(b.get("db").unwrap_or(&Value::Null));
    let rc_in = to_number(b.get("rc").unwrap_or(&Value::Null));
    let rc = if rc_in == 0.0 || rc_in.is_nan() { 0.0 } else { rc_in };
    if !(db > 3.0 && db < 80.0) || !(0.0..=2000.0).contains(&rc) {
        return None;
    }
    let bar_name = match b.get("bar") {
        Some(v) => crate::js::to_js_string(v),
        None => String::new(),
    };
    let size = if bars.iter().any(|x| x.name == bar_name) { Some(bar_name.clone()) } else { bar_for(db, bars).map(|x| x.name) };
    let mut out = Map::new();
    out.insert("pts".into(), Value::Array(pts.iter().map(|p| json!(p)).collect()));
    out.insert("db".into(), json!(db));
    out.insert("rc".into(), json!(rc));
    out.insert("bar".into(), size.map_or(Value::Null, Value::from));
    out.insert("mark".into(), json!(text(b.get("mark"), 20)));
    if let Some(h) = b.get("host").filter(|h| h.is_object()) {
        out.insert(
            "host".into(),
            json!({ "guid": text(h.get("guid"), 22), "cls": text(h.get("cls"), 40), "name": text(h.get("name"), 60) }),
        );
    }
    let fl = to_number(b.get("fileLength").unwrap_or(&Value::Null));
    if fl.is_finite() && fl > 0.0 {
        out.insert("fileLength".into(), json!(fl));
    }
    let ph = to_number(b.get("phase").unwrap_or(&Value::Null));
    if ph.is_finite() && ph.fract() == 0.0 && (1.0..=999.0).contains(&ph) {
        out.insert("phase".into(), json!(ph));
    }
    let _ = truthy(Some(&json!(true)));
    Some(Value::Object(out))
}

/// `barOf(name)` for the bar engine: a table bar or a custom `Ø<d>` size read from a file.
pub fn bar_of(name: &str) -> Option<crate::rebar::Bar> {
    if let Some(b) = crate::rebar::bar(name) {
        return Some(b.clone());
    }
    let db: f64 = name.strip_prefix('Ø')?.parse().ok()?;
    if !db.is_finite() || db <= 0.0 {
        return None;
    }
    let area = std::f64::consts::PI * db * db / 4.0;
    Some(crate::rebar::Bar {
        name: name.to_string(),
        num: db,
        db,
        mass: area * 7850.0 * 1e-6,
        area,
        bend_d: 4.0 * db,
        set: "other",
        mark_pre: format!("D{}", round(db)),
        metric: name.to_string(),
        r: 0.0,
        pp: 0.0,
        pub_: None,
    })
}

/// The bar sizes of the table, in table order (`BARS` names and diameters), for `cleanLoose(b, BARS)`.
pub fn table_sizes() -> Vec<BarSize> {
    crate::rebar::bars().iter().map(|b| BarSize { name: b.name.clone(), db: b.db }).collect()
}
/// `looseGroups(list)` (rc-detail.js): identical loose bars of one host together, for the schedule/view/IFC writer.
pub fn loose_groups(list: &[Value]) -> Vec<Value> {
    let mut groups: Vec<Map<String, Value>> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for b in list {
        let Some(bar) = bar_of(&crate::js::string_of(b.get("bar"))) else { continue };
        let pts_v = b.get("pts").and_then(Value::as_array).cloned().unwrap_or_default();
        let pts: Vec<V3> = pts_v.iter().filter_map(p3).collect();
        let shape = classify(&pts);
        let dims = crate::rc::bars::out_dims(shape, &pts, &bar, crate::js::num(b.get("rc")));
        let length = crate::rc::bars::center_length(&pts, crate::js::num(b.get("rc")));
        let mark = crate::js::string_of(b.get("mark"));
        let guid = crate::js::string_of(b.pointer("/host/guid"));
        let host_name = crate::js::string_of(b.pointer("/host/name"));
        let dims_vals: Vec<String> =
            dims.as_object().into_iter().flatten().map(|(_, v)| crate::js::num_to_string(round(crate::js::num(Some(v))))).collect();
        let key = format!(
            "{}|{}|{}|{}|{}|{}",
            crate::js::string_of(b.get("bar")),
            shape,
            mark,
            guid,
            dims_vals.join(","),
            crate::js::num_to_string(round(length))
        );
        let idx = match keys.iter().position(|k| *k == key) {
            Some(i) => i,
            None => {
                let mut g = Map::new();
                g.insert("role".into(), json!("loose"));
                g.insert("bar".into(), b.get("bar").cloned().unwrap_or(Value::Null));
                g.insert("shape".into(), json!(shape));
                g.insert("dims".into(), dims.clone());
                g.insert("length".into(), json!(length));
                g.insert("rc".into(), b.get("rc").cloned().unwrap_or(json!(0)));
                g.insert("polys".into(), json!([]));
                g.insert("ids".into(), json!([]));
                g.insert("count".into(), json!(0));
                g.insert("mark".into(), json!(mark));
                g.insert("hostName".into(), json!(host_name));
                g.insert("host".into(), b.get("host").cloned().unwrap_or(Value::Null));
                keys.push(key);
                groups.push(g);
                groups.len().saturating_sub(1)
            }
        };
        if let Some(g) = groups.get_mut(idx) {
            if let Some(polys) = g.get_mut("polys").and_then(Value::as_array_mut) {
                polys.push(json!(pts.iter().map(|p| json!([p[0], p[1], p[2]])).collect::<Vec<_>>()));
            }
            if let Some(ids) = g.get_mut("ids").and_then(Value::as_array_mut) {
                ids.push(b.get("id").cloned().unwrap_or(Value::Null));
            }
            let count = g.get("count").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
            g.insert("count".into(), json!(count));
        }
    }
    groups.into_iter().map(Value::Object).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loose_bar_helpers() {
        let bars = vec![BarSize { name: "#5".into(), db: 15.875 }, BarSize { name: "#8".into(), db: 25.4 }];
        assert_eq!(bar_for(25.0, &bars).map(|b| b.name), Some("#8".into()));
        assert_eq!(bar_for(15.875, &bars).map(|b| b.name), Some("#5".into()));
        assert_eq!(bar_for(20.0, &bars), None);
        assert_eq!(bends(&[[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 100.0, 0.0]]), vec![90.0]);
        assert_eq!(classify(&[[0.0, 0.0, 0.0], [100.0, 0.0, 0.0]]), "S");
        assert_eq!(classify(&[[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 100.0, 0.0]]), "L");
        assert_eq!(classify(&[[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 100.0, 0.0], [0.0, 100.0, 0.0]]), "U");
        let t = tidy(&[[0.0, 0.0, 0.0], [50.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 100.0, 0.0], [100.0, 100.0, 0.0], [0.0, 100.0, 0.0]]);
        assert_eq!(t.len(), 4);
        let a = arc_vertex([0.0, 0.0, 0.0], [50.0, 0.0, 0.0], [100.0, 100.0, 0.0]).expect("arc");
        assert_eq!(a["v"], json!([150.0, -50.0, 0.0]));
        assert!((a["r"].as_f64().unwrap_or(0.0) - 79.05694150420949).abs() < 1e-9);
        let c = clean_loose(
            &json!({ "bar": "#5", "db": 15.875, "pts": [[0, 0, 0], [100, 0, 0], [100, 100, 0]], "rc": 25, "mark": "5" }),
            &bars,
        )
        .expect("clean");
        assert_eq!(c["bar"], json!("#5"));
        assert_eq!(c["mark"], json!("5"));
        assert_eq!(c["pts"].as_array().map_or(0, Vec::len), 3);
        assert!(clean_loose(&json!({ "bar": "#5", "db": 90, "pts": [[0, 0, 0], [100, 0, 0]] }), &bars).is_none());
        assert!(clean_loose(&json!({ "pts": [[0, 0, 0]] }), &bars).is_none());
        let list = vec![
            json!({ "id": "x1", "bar": "#5", "db": 15.875, "rc": 25, "mark": "1", "pts": [[0, 0, 0], [1000, 0, 0]] }),
            json!({ "id": "x2", "bar": "#5", "db": 15.875, "rc": 25, "mark": "1", "pts": [[0, 100, 0], [1000, 100, 0]] }),
            json!({ "id": "x3", "bar": "Ø20", "db": 20, "rc": 0, "mark": "", "pts": [[0, 0, 0], [300, 0, 0], [300, 400, 0]] }),
        ];
        let g = loose_groups(&list);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0]["mark"], json!("1"));
        assert_eq!(g[0]["shape"], json!("S"));
        assert_eq!(g[0]["dims"], json!({ "A": 1000.0 }));
        assert_eq!(g[0]["length"].as_f64(), Some(1000.0));
        assert_eq!(g[0]["count"].as_f64(), Some(2.0));
        assert_eq!(g[0]["ids"], json!(["x1", "x2"]));
        assert_eq!(g[1]["shape"], json!("L"));
        assert_eq!(g[1]["dims"], json!({ "A": 310.0, "B": 410.0 }));
        assert_eq!(g[1]["length"].as_f64(), Some(700.0));
        assert_eq!(g[1]["count"].as_f64(), Some(1.0));
    }
}
