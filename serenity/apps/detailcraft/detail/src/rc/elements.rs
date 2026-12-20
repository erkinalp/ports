//! rc/elements.js — reinforced concrete beams, columns, slabs and walls and the bars in them (cc-rc, 0.9 RC.1,
//! 0.14 MW.501/MW.586). This first slice ports the untrusted-input cleaning (`cleanSettings`, `cleanElement` with the
//! 0.14 set-out rules, lap plans and mesh layers) and the placing helpers (`layout`, `stations`, `stationsByRule`,
//! `trueSpacing`, `pieces`, `codeOpts`, `beamFrame`, `columnFrame`, `panelFrame`, `aciCover`, `bodyOf`); `elementBars`,
//! `panelBars`, `checkElement` and `startersBelow` follow.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::js::{cos, hypot3, max, num, round, sin, slice16, trim};
use serde_json::{Map, Value, json};

/// `KINDS`.
pub const KINDS: [&str; 4] = ["beam", "column", "slab", "wall"];

/// `SETTINGS_DEFAULTS`.
pub fn settings_defaults() -> Value {
    json!({ "code": "aci", "fc": 28, "fy": 420, "lambda": 1, "coating": "none", "exposure": "interior", "stock": 12000, "lapClass": "B", "colLap": "compression", "gammaC": 1.5, "gammaS": 1.15, "alphaCt": 1.0 })
}

/// `DEFAULTS`: the starting section and bar layout of each element kind.
pub fn defaults() -> Value {
    json!({
        "beam": { "w": 300, "h": 600, "cover": 40, "top": { "bar": "#6", "n": 2 }, "bot": { "bar": "#7", "n": 3 }, "skin": { "bar": "#4", "n": 0 }, "stir": { "bar": "#3", "hook": 135, "s": 250, "ends": { "len": 1200, "s": 125 }, "first": 50 }, "ends": { "top": "hook", "bot": "straight" }, "sup": [0, 0], "lap": { "top": 0, "bot": 0 } },
        "column": { "w": 400, "d": 400, "rot": 0, "cover": 40, "long": { "bar": "#8", "nw": 3, "nd": 3 }, "ties": { "bar": "#3", "hook": 135, "s": 300, "ends": { "len": 600, "s": 150 }, "first": 50 }, "top": "splice", "lap": 0 },
        "slab": { "rot": 0, "t": 200, "cover": { "bot": 20, "top": 20 }, "bot": { "u": { "bar": "#4", "s": 200 }, "v": { "bar": "#4", "s": 200 } }, "top": { "on": true, "u": { "bar": "#4", "s": 300 }, "v": { "bar": "#4", "s": 300 } }, "edges": { "on": false, "bar": "#4", "s": 300 }, "open": [], "trim": { "bar": "#5" }, "lap": 0 },
        "wall": { "t": 250, "cover": 25, "faces": 2, "u": { "bar": "#4", "s": 300 }, "v": { "bar": "#5", "s": 300 }, "open": [], "ends": { "on": true, "bar": "#4" }, "top": "straight", "trim": { "bar": "#5" }, "lap": 0 }
    })
}

fn numr(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    let n = num(v);
    (n.is_finite() && n >= lo && n <= hi).then_some(n)
}

/// `v ?? d` (null and absent fall to the default; 0 and "" stay).
fn nn<'a>(v: Option<&'a Value>, d: &'a Value) -> &'a Value {
    match v {
        Some(x) if !x.is_null() => x,
        _ => d,
    }
}

/// `String(v)` of a present value, "" of an absent or null one.
fn sval(v: Option<&Value>) -> String {
    match v {
        Some(Value::Null) | None => String::new(),
        Some(x) => crate::js::string_of(Some(x)),
    }
}

/// `String(v ?? '').replace(/[C0, DEL and bidi controls]/g, '').trim().slice(0, max)`.
fn text_of(v: Option<&Value>, max_len: usize) -> String {
    let s = sval(v);
    let stripped: String = s
        .chars()
        .filter(|c| {
            let u = *c as u32;
            !(u < 0x20 || u == 0x7f || (0x202a..=0x202e).contains(&u) || (0x2066..=0x2069).contains(&u))
        })
        .collect();
    slice16(trim(&stripped), max_len)
}

fn bad(code: &str, vars: Value) -> Value {
    json!({ "ok": false, "code": code, "vars": vars })
}

/// `vec(v, n)`: n finite numbers each within ±1e7, else None.
fn vec_of(v: Option<&Value>, n: usize) -> Option<Vec<f64>> {
    let a = v?.as_array()?;
    if a.len() != n {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for x in a {
        let f = num(Some(x));
        if !f.is_finite() || f.abs() > 1e7 {
            return None;
        }
        out.push(f);
    }
    Some(out)
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul3(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len3(a: [f64; 3]) -> f64 {
    hypot3(a[0], a[1], a[2])
}
fn norm3(a: [f64; 3]) -> [f64; 3] {
    let l = len3(a);
    let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}
fn j3(a: [f64; 3]) -> Value {
    json!([a[0], a[1], a[2]])
}
fn j2(a: [f64; 2]) -> Value {
    json!([a[0], a[1]])
}
fn a3(v: &Value) -> [f64; 3] {
    let g = |i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    [g(0), g(1), g(2)]
}
fn a2(v: &Value) -> [f64; 2] {
    let g = |i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    [g(0), g(1)]
}

/// `cleanSettings(s)`: the design code, materials, exposure, stock length and lap rules of a structure.
pub fn clean_settings(s: Option<&Value>) -> Value {
    let mut o = settings_defaults();
    let Some(so) = s.and_then(Value::as_object) else { return o };
    let sv = |k: &str| so.get(k);
    if let Some(c) = sv("code").and_then(Value::as_str)
        && (c == "aci" || c == "ec2")
    {
        o["code"] = json!(c);
    }
    for (k, lo, hi) in [
        ("fc", 10.0, 120.0),
        ("fy", 200.0, 700.0),
        ("lambda", 0.75, 1.0),
        ("stock", 3000.0, 24000.0),
        ("gammaC", 1.0, 2.0),
        ("gammaS", 1.0, 1.5),
        ("alphaCt", 0.8, 1.0),
    ] {
        if let Some(v) = numr(sv(k), lo, hi) {
            o[k] = json!(v);
        }
    }
    for (k, allowed) in [
        ("coating", &["none", "epoxy", "galvanized"][..]),
        ("exposure", &["interior", "exposed", "earth"][..]),
        ("lapClass", &["A", "B"][..]),
        ("colLap", &["compression", "tension"][..]),
    ] {
        if let Some(c) = sv(k).and_then(Value::as_str)
            && allowed.contains(&c)
        {
            o[k] = json!(c);
        }
    }
    o
}

/// A bar spec `{ bar, s }` or `{ bar, n }` (`barSpec`).
fn bar_spec(x: Option<&Value>, has_bar: &dyn Fn(&str) -> bool, keys: &[(&str, f64, f64)], def: &Value) -> Option<Value> {
    let null = Value::Null;
    let xv = x.unwrap_or(&null);
    let xo = xv.as_object();
    let bar = match xo.and_then(|o| o.get("bar")).filter(|v| !v.is_null()) {
        Some(v) => crate::js::string_of(Some(v)),
        None => sval(def.get("bar")),
    };
    if !has_bar(&bar) {
        return None;
    }
    let mut o = Map::new();
    o.insert("bar".into(), json!(bar));
    for (k, lo, hi) in keys {
        let raw = nn(xo.and_then(|o| o.get(*k)), def.get(*k).unwrap_or(&Value::Null));
        let v = numr(Some(raw), *lo, *hi)?;
        let v = if matches!(*k, "n" | "nw" | "nd") { round(v) } else { v };
        o.insert((*k).to_string(), json!(v));
    }
    if keys.iter().any(|(k, _, _)| *k == "s") {
        let rule = crate::rc::setout::clean_rule(xo.and_then(|o| o.get("rule")).unwrap_or(&Value::Null));
        if let Some(r) = rule {
            o.insert("rule".into(), crate::rc::setout::rule_value(r));
        }
    }
    Some(Value::Object(o))
}

/// A stirrup/tie zone spec (`zones`): bar, hook (90 or 135), middle spacing, end zone, first stirrup and set-out rules.
fn zones(x: Option<&Value>, def: &Value) -> Option<Value> {
    let null = Value::Null;
    let xv = x.unwrap_or(&null);
    let xo = xv.as_object();
    let bar = match xo.and_then(|o| o.get("bar")).filter(|v| !v.is_null()) {
        Some(v) => crate::js::string_of(Some(v)),
        None => sval(def.get("bar")),
    };
    let hook_raw = nn(xo.and_then(|o| o.get("hook")), def.get("hook").unwrap_or(&Value::Null)).clone();
    let hook = if num(Some(&hook_raw)) == 90.0 { 90.0 } else { 135.0 };
    let ends_d = def.get("ends").unwrap_or(&Value::Null);
    let x_ends = xo.and_then(|o| o.get("ends"));
    let s_v = nn(xo.and_then(|o| o.get("s")), def.get("s").unwrap_or(&Value::Null)).clone();
    let es_v = nn(x_ends.and_then(|v| v.get("s")), ends_d.get("s").unwrap_or(&Value::Null)).clone();
    let el_v = nn(x_ends.and_then(|v| v.get("len")), ends_d.get("len").unwrap_or(&Value::Null)).clone();
    let f_v = nn(xo.and_then(|o| o.get("first")), def.get("first").unwrap_or(&Value::Null)).clone();
    let s = numr(Some(&s_v), 40.0, 1000.0)?;
    let es = numr(Some(&es_v), 40.0, 1000.0)?;
    let el = numr(Some(&el_v), 0.0, 1e5)?;
    let f = numr(Some(&f_v), 10.0, 500.0)?;
    let mut out = Map::new();
    out.insert("bar".into(), json!(bar));
    out.insert("hook".into(), json!(hook));
    out.insert("s".into(), json!(s));
    let mut eo = Map::new();
    eo.insert("len".into(), json!(el));
    eo.insert("s".into(), json!(es));
    let r = crate::rc::setout::clean_rule(xo.and_then(|o| o.get("rule")).unwrap_or(&Value::Null));
    let re = crate::rc::setout::clean_rule(x_ends.and_then(|v| v.get("rule")).unwrap_or(&Value::Null));
    if let Some(re) = re {
        eo.insert("rule".into(), crate::rc::setout::rule_value(re));
    }
    out.insert("ends".into(), Value::Object(eo));
    out.insert("first".into(), json!(f));
    if let Some(r) = r {
        out.insert("rule".into(), crate::rc::setout::rule_value(r));
    }
    Some(Value::Object(out))
}

/// `cleanElement(e, bars)`: an untrusted element, field by field → `{ ok, element }` or `{ ok: false, code, vars }`.
pub fn clean_element(e: &Value, has_bar: &dyn Fn(&str) -> bool) -> Value {
    let kind = e.get("kind").and_then(Value::as_str).unwrap_or("");
    if !e.is_object() || !KINDS.contains(&kind) {
        return bad("kind", json!({}));
    }
    let defs = defaults();
    let d = defs.get(kind).cloned().unwrap_or(Value::Null);
    let mut out = Map::new();
    out.insert("kind".into(), json!(kind));
    out.insert("name".into(), json!(text_of(e.get("name"), 40)));
    if e.get("bars").and_then(Value::as_str) == Some("imported") {
        out.insert("bars".into(), json!("imported"));
    }
    let s_two: &[(&str, f64, f64)] = &[("s", 50.0, 1000.0)];
    match kind {
        "beam" => {
            let (Some(a), Some(b)) = (vec_of(e.get("a"), 3), vec_of(e.get("b"), 3)) else { return bad("position", json!({})) };
            let dir = sub3(a3(&json!(b)), a3(&json!(a)));
            if len3(dir) < 300.0 {
                return bad("short", json!({ "min": 300 }));
            }
            if norm3(dir)[2].abs() > 0.95 {
                return bad("vertical-beam", json!({}));
            }
            let w = numr(e.get("w").filter(|v| !v.is_null()).or(Some(&d["w"])), 100.0, 3000.0);
            let h = numr(e.get("h").filter(|v| !v.is_null()).or(Some(&d["h"])), 100.0, 5000.0);
            let c = numr(e.get("cover").filter(|v| !v.is_null()).or(Some(&d["cover"])), 10.0, 150.0);
            if w.is_none() || h.is_none() {
                return bad("size", json!({}));
            }
            if c.is_none() {
                return bad("cover", json!({}));
            }
            let top = bar_spec(e.get("top"), has_bar, &[("n", 2.0, 30.0)], &d["top"]);
            let bot = bar_spec(e.get("bot"), has_bar, &[("n", 2.0, 30.0)], &d["bot"]);
            let skin = bar_spec(e.get("skin"), has_bar, &[("n", 0.0, 12.0)], &d["skin"]);
            let stir = zones(e.get("stir"), &d["stir"]);
            let (Some(top), Some(bot), Some(skin)) = (top, bot, skin) else { return bad("bars", json!({})) };
            let Some(stir) = stir else { return bad("stirrups", json!({})) };
            if !has_bar(stir["bar"].as_str().unwrap_or("")) {
                return bad("stirrups", json!({}));
            }
            let epick = |k: &str, dflt: &Value| -> String {
                match e.get("ends").and_then(|x| x.get(k)).and_then(Value::as_str) {
                    Some(v @ ("hook" | "straight")) => v.to_string(),
                    _ => dflt.as_str().unwrap_or("").to_string(),
                }
            };
            let ends = json!({ "top": epick("top", &d["ends"]["top"]), "bot": epick("bot", &d["ends"]["bot"]) });
            let sup = {
                let g = |i: usize| -> f64 {
                    let raw = e.get("sup").and_then(|s| s.get(i)).filter(|v| !v.is_null()).cloned().unwrap_or(json!(0));
                    numr(Some(&raw), 0.0, 5000.0).unwrap_or(0.0)
                };
                json!([g(0), g(1)])
            };
            let lp = {
                let g = |k: &str| -> f64 {
                    let raw = e.get("lap").and_then(|l| l.get(k)).filter(|v| !v.is_null()).cloned().unwrap_or(json!(0));
                    numr(Some(&raw), 0.0, 20000.0).unwrap_or(0.0)
                };
                json!({ "top": g("top"), "bot": g("bot") })
            };
            out.insert("a".into(), j3(a3(&json!(a))));
            out.insert("b".into(), j3(a3(&json!(b))));
            out.insert("w".into(), json!(w.unwrap_or(0.0)));
            out.insert("h".into(), json!(h.unwrap_or(0.0)));
            out.insert("cover".into(), json!(c.unwrap_or(0.0)));
            out.insert("top".into(), top);
            out.insert("bot".into(), bot);
            out.insert("skin".into(), skin);
            out.insert("stir".into(), stir);
            out.insert("ends".into(), ends);
            out.insert("sup".into(), sup);
            out.insert("lap".into(), lp);
        }
        "column" => {
            let x = numr(e.get("x"), -1e7, 1e7);
            let y = numr(e.get("y"), -1e7, 1e7);
            let z0 = numr(e.get("z0"), -1e6, 1e6);
            let z1 = numr(e.get("z1"), -1e6, 1e6);
            let (Some(x), Some(y), Some(z0), Some(z1)) = (x, y, z0, z1) else { return bad("position", json!({})) };
            if z1 - z0 < 300.0 {
                return bad("short", json!({ "min": 300 }));
            }
            let w = numr(e.get("w").filter(|v| !v.is_null()).or(Some(&d["w"])), 150.0, 3000.0);
            let dd = numr(e.get("d").filter(|v| !v.is_null()).or(Some(&d["d"])), 150.0, 3000.0);
            let c = numr(e.get("cover").filter(|v| !v.is_null()).or(Some(&d["cover"])), 10.0, 150.0);
            let rot = numr(e.get("rot").filter(|v| !v.is_null()).or(Some(&json!(0))), -360.0, 360.0);
            if w.is_none() || dd.is_none() {
                return bad("size", json!({}));
            }
            if c.is_none() {
                return bad("cover", json!({}));
            }
            let Some(rot) = rot else { return bad("position", json!({})) };
            let long = bar_spec(e.get("long"), has_bar, &[("nw", 2.0, 20.0), ("nd", 2.0, 20.0)], &d["long"]);
            let ties = zones(e.get("ties"), &d["ties"]);
            let Some(long) = long else { return bad("bars", json!({})) };
            let Some(ties) = ties else { return bad("stirrups", json!({})) };
            if !has_bar(ties["bar"].as_str().unwrap_or("")) {
                return bad("stirrups", json!({}));
            }
            let top = match e.get("top").and_then(Value::as_str) {
                Some(v @ ("splice" | "hook" | "straight")) => v.to_string(),
                _ => d["top"].as_str().unwrap_or("").to_string(),
            };
            let lap_raw = e.get("lap").filter(|v| !v.is_null()).cloned().unwrap_or(json!(0));
            let lap = numr(Some(&lap_raw), 0.0, 20000.0).unwrap_or(0.0);
            out.insert("x".into(), json!(x));
            out.insert("y".into(), json!(y));
            out.insert("z0".into(), json!(z0));
            out.insert("z1".into(), json!(z1));
            out.insert("w".into(), json!(w.unwrap_or(0.0)));
            out.insert("d".into(), json!(dd.unwrap_or(0.0)));
            out.insert("rot".into(), json!(rot));
            out.insert("cover".into(), json!(c.unwrap_or(0.0)));
            out.insert("long".into(), long);
            out.insert("ties".into(), ties);
            out.insert("top".into(), json!(top));
            out.insert("lap".into(), json!(lap));
        }
        "slab" => {
            let x = numr(e.get("x"), -1e7, 1e7);
            let y = numr(e.get("y"), -1e7, 1e7);
            let z = numr(e.get("z"), -1e6, 1e6);
            let l = numr(e.get("L"), 300.0, 1e5);
            let b = numr(e.get("B"), 300.0, 1e5);
            let t = numr(e.get("t").filter(|v| !v.is_null()).or(Some(&d["t"])), 80.0, 3000.0);
            let rot = numr(e.get("rot").filter(|v| !v.is_null()).or(Some(&json!(0))), -360.0, 360.0);
            if x.is_none() || y.is_none() || z.is_none() || rot.is_none() {
                return bad("position", json!({}));
            }
            if l.is_none() || b.is_none() || t.is_none() {
                return bad("size", json!({}));
            }
            let (Some(x), Some(y), Some(z), Some(l), Some(b), Some(t), Some(rot)) = (x, y, z, l, b, t, rot) else {
                return bad("position", json!({}));
            };
            let cb_raw = nn(e.get("cover").and_then(|c| c.get("bot")), &d["cover"]["bot"]).clone();
            let ct_raw = nn(e.get("cover").and_then(|c| c.get("top")), &d["cover"]["top"]).clone();
            let cb = numr(Some(&cb_raw), 5.0, 150.0);
            let ct = numr(Some(&ct_raw), 5.0, 150.0);
            let (Some(cb), Some(ct)) = (cb, ct) else { return bad("cover", json!({})) };
            let bot_u = bar_spec(e.get("bot").and_then(|v| v.get("u")), has_bar, s_two, &d["bot"]["u"]);
            let bot_v = bar_spec(e.get("bot").and_then(|v| v.get("v")), has_bar, s_two, &d["bot"]["v"]);
            let top_on = match e.get("top").and_then(|v| v.get("on")) {
                None => crate::js::truthy(Some(&d["top"]["on"])),
                Some(v) => crate::js::truthy(Some(v)),
            };
            let top_u = bar_spec(e.get("top").and_then(|v| v.get("u")), has_bar, s_two, &d["top"]["u"]);
            let top_v = bar_spec(e.get("top").and_then(|v| v.get("v")), has_bar, s_two, &d["top"]["v"]);
            let edges_on = crate::js::truthy(e.get("edges").and_then(|v| v.get("on")));
            let mut edges = Map::new();
            edges.insert("on".into(), json!(edges_on));
            if let Some(bs) = bar_spec(e.get("edges"), has_bar, s_two, &d["edges"]) {
                if let Some(o) = bs.as_object() {
                    for (k, v) in o {
                        edges.insert(k.clone(), v.clone());
                    }
                }
            }
            let trim_bar = match e.get("trim").and_then(|v| v.get("bar")) {
                Some(Value::String(s)) if has_bar(s) => s.clone(),
                _ => d["trim"]["bar"].as_str().unwrap_or("#5").to_string(),
            };
            let (Some(bot_u), Some(bot_v), Some(top_u), Some(top_v)) = (bot_u, bot_v, top_u, top_v) else { return bad("bars", json!({})) };
            if !edges.contains_key("bar") {
                return bad("bars", json!({}));
            }
            let mut open = Vec::new();
            for o in e.get("open").and_then(Value::as_array).into_iter().flatten().take(50) {
                let ox = numr(o.get("x"), -1e5, 1e5);
                let oy = numr(o.get("y"), -1e5, 1e5);
                let ow = numr(o.get("w"), 50.0, 1e5);
                let oh = numr(o.get("h"), 50.0, 1e5);
                let (Some(ox), Some(oy), Some(ow), Some(oh)) = (ox, oy, ow, oh) else { return bad("opening", json!({})) };
                if ox.abs() + ow / 2.0 > l / 2.0 - cb || oy.abs() + oh / 2.0 > b / 2.0 - cb {
                    return bad("opening-fit", json!({}));
                }
                open.push(json!({ "x": ox, "y": oy, "w": ow, "h": oh }));
            }
            let lap_raw = e.get("lap").filter(|v| !v.is_null()).cloned().unwrap_or(json!(0));
            let lap = numr(Some(&lap_raw), 0.0, 20000.0).unwrap_or(0.0);
            out.insert("x".into(), json!(x));
            out.insert("y".into(), json!(y));
            out.insert("z".into(), json!(z));
            out.insert("L".into(), json!(l));
            out.insert("B".into(), json!(b));
            out.insert("t".into(), json!(t));
            out.insert("rot".into(), json!(rot));
            out.insert("cover".into(), json!({ "bot": cb, "top": ct }));
            out.insert("bot".into(), json!({ "u": bot_u, "v": bot_v }));
            out.insert("top".into(), json!({ "on": top_on, "u": top_u, "v": top_v }));
            out.insert("edges".into(), Value::Object(edges));
            out.insert("open".into(), Value::Array(open));
            out.insert("trim".into(), json!({ "bar": trim_bar }));
            out.insert("lap".into(), json!(lap));
            let mm = crate::rc::mesh::clean_mesh_layers("slab", e.get("mesh").unwrap_or(&Value::Null));
            if !mm["mesh"].is_null() {
                out.insert("mesh".into(), mm["mesh"].clone());
            }
            if mm["dropped"].as_array().is_some_and(|a| !a.is_empty()) {
                out.insert("meshDropped".into(), mm["dropped"].clone());
            }
        }
        _ => {
            let a = vec_of(e.get("a"), 2);
            let b = vec_of(e.get("b"), 2);
            let z0 = numr(e.get("z0"), -1e6, 1e6);
            let z1 = numr(e.get("z1"), -1e6, 1e6);
            let (Some(a), Some(b), Some(z0), Some(z1)) = (a, b, z0, z1) else { return bad("position", json!({})) };
            let aw = a2(&json!(a));
            let bw = a2(&json!(b));
            if crate::js::hypot(bw[0] - aw[0], bw[1] - aw[1]) < 300.0 || z1 - z0 < 300.0 {
                return bad("short", json!({ "min": 300 }));
            }
            let t = numr(e.get("t").filter(|v| !v.is_null()).or(Some(&d["t"])), 100.0, 3000.0);
            let c = numr(e.get("cover").filter(|v| !v.is_null()).or(Some(&d["cover"])), 5.0, 150.0);
            let Some(t) = t else { return bad("size", json!({})) };
            let Some(c) = c else { return bad("cover", json!({})) };
            let u = bar_spec(e.get("u"), has_bar, s_two, &d["u"]);
            let v = bar_spec(e.get("v"), has_bar, s_two, &d["v"]);
            let (Some(u), Some(v)) = (u, v) else { return bad("bars", json!({})) };
            let lw = crate::js::hypot(bw[0] - aw[0], bw[1] - aw[1]);
            let hh = z1 - z0;
            let mut open = Vec::new();
            for o in e.get("open").and_then(Value::as_array).into_iter().flatten().take(50) {
                let at = numr(o.get("at"), 0.0, 1e5);
                let sill = numr(o.get("sill"), 0.0, 1e5);
                let ow = numr(o.get("w"), 50.0, 1e5);
                let oh = numr(o.get("h"), 50.0, 1e5);
                let (Some(at), Some(sill), Some(ow), Some(oh)) = (at, sill, ow, oh) else { return bad("opening", json!({})) };
                if at < c || at + ow > lw - c || sill + oh > hh - c {
                    return bad("opening-fit", json!({}));
                }
                open.push(json!({ "at": at, "sill": sill, "w": ow, "h": oh }));
            }
            let ends_on = match e.get("ends").and_then(|v| v.get("on")) {
                None => crate::js::truthy(Some(&d["ends"]["on"])),
                Some(v) => crate::js::truthy(Some(v)),
            };
            let ends_bar = match e.get("ends").and_then(|v| v.get("bar")) {
                Some(Value::String(s)) if has_bar(s) => s.clone(),
                _ => d["ends"]["bar"].as_str().unwrap_or("#4").to_string(),
            };
            let faces = if num(e.get("faces")) == 1.0 { 1.0 } else { 2.0 };
            let top = if e.get("top").and_then(Value::as_str) == Some("splice") { "splice" } else { "straight" };
            let trim_bar = match e.get("trim").and_then(|v| v.get("bar")) {
                Some(Value::String(s)) if has_bar(s) => s.clone(),
                _ => d["trim"]["bar"].as_str().unwrap_or("#5").to_string(),
            };
            let lap_raw = e.get("lap").filter(|v| !v.is_null()).cloned().unwrap_or(json!(0));
            let lap = numr(Some(&lap_raw), 0.0, 20000.0).unwrap_or(0.0);
            out.insert("a".into(), j2(aw));
            out.insert("b".into(), j2(bw));
            out.insert("z0".into(), json!(z0));
            out.insert("z1".into(), json!(z1));
            out.insert("t".into(), json!(t));
            out.insert("cover".into(), json!(c));
            out.insert("faces".into(), json!(faces));
            out.insert("u".into(), u);
            out.insert("v".into(), v);
            out.insert("open".into(), Value::Array(open));
            out.insert("ends".into(), json!({ "on": ends_on, "bar": ends_bar }));
            out.insert("top".into(), json!(top));
            out.insert("trim".into(), json!({ "bar": trim_bar }));
            out.insert("lap".into(), json!(lap));
            let mm = crate::rc::mesh::clean_mesh_layers("wall", e.get("mesh").unwrap_or(&Value::Null));
            if !mm["mesh"].is_null() {
                out.insert("mesh".into(), mm["mesh"].clone());
            }
            if mm["dropped"].as_array().is_some_and(|a| !a.is_empty()) {
                out.insert("meshDropped".into(), mm["dropped"].clone());
            }
        }
    }
    let lp = crate::rc::laps::clean_lap_plan(e.get("lapPlan").unwrap_or(&Value::Null));
    let default_plan = lp.get("mode").and_then(Value::as_str) == Some("equal")
        && lp.get("at").and_then(Value::as_array).is_none_or(Vec::is_empty)
        && lp.get("free").and_then(Value::as_array).is_none_or(Vec::is_empty)
        && lp.get("draw").and_then(Value::as_str) == Some("side");
    if !default_plan {
        out.insert("lapPlan".into(), lp);
    }
    json!({ "ok": true, "element": Value::Object(out) })
}

// ---- placing bars ----

/// `layout(w, s)`: bar centres evenly over a width, spacing no more than s (at least 2).
pub fn layout(w: f64, s: f64) -> Value {
    let n = max(2.0, (w / s - 1e-9).ceil() + 1.0);
    json!({ "n": n, "spacing": w / (n - 1.0) })
}

/// `spread(a, b, n)`: n positions evenly from a to b (n ≤ 1: the middle).
pub fn spread(a: f64, b: f64, n: f64) -> Vec<f64> {
    if n <= 1.0 {
        return vec![(a + b) / 2.0];
    }
    let mut out = Vec::new();
    let mut i = 0.0;
    while i < n {
        out.push(a + (b - a) * i / (n - 1.0));
        i += 1.0;
    }
    out
}

fn pos_of(v: &Value) -> Vec<f64> {
    v.get("pos").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}

fn by_rule(rule: Option<&Value>, length: f64, sp: f64, db: f64, mn: f64, where_: &str, issues: &mut Option<&mut Vec<Value>>) -> Value {
    let r = crate::rc::setout::set_out(rule, length, sp, db, mn);
    if r.get("ok").and_then(Value::as_bool) == Some(true) {
        return r;
    }
    if let Some(h) = issues.as_deref_mut() {
        h.push(json!({ "where": where_, "code": r.get("code").cloned().unwrap_or(Value::Null), "vars": r.get("vars").cloned().unwrap_or(json!({})) }));
    }
    crate::rc::setout::set_out(None, length, sp, db, mn)
}

fn stations_by_rule(x0: f64, x1: f64, zl: f64, es: f64, s: f64, rules: &Value, db: f64, mut issues: Option<&mut Vec<Value>>) -> Vec<f64> {
    let span = x1 - x0;
    if span <= 2.0 * zl {
        let r = by_rule(rules.get("ends"), span, es, db, 2.0, "ends", &mut issues);
        return pos_of(&r).iter().map(|p| x0 + p).collect();
    }
    let ep: Vec<f64> = if rules.get("ends").is_some_and(|v| crate::js::truthy(Some(v))) {
        let r = by_rule(rules.get("ends"), zl, es, db, 1.0, "ends", &mut issues);
        pos_of(&r)
    } else {
        let ne = max(1.0, (zl / es + 1e-9).floor());
        let mut v = Vec::new();
        let mut i = 0.0;
        while i <= ne {
            v.push(i * es);
            i += 1.0;
        }
        v
    };
    let a: Vec<f64> = ep.iter().map(|p| x0 + p).collect();
    let b: Vec<f64> = ep.iter().map(|p| x1 - p).collect();
    let m0 = a.last().copied().unwrap_or(x0);
    let m1 = b.last().copied().unwrap_or(x1);
    let gap = m1 - m0;
    let mut mid = Vec::new();
    if rules.get("mid").is_some_and(|v| crate::js::truthy(Some(v))) {
        let r = by_rule(rules.get("mid"), gap, s, db, 2.0, "middle", &mut issues);
        let pos = pos_of(&r);
        let n = r.get("n").and_then(Value::as_f64).unwrap_or(0.0);
        let mut i = 1.0;
        while i < n - 1.0 {
            if let Some(p) = pos.get(i as usize) {
                mid.push(m0 + p);
            }
            i += 1.0;
        }
    } else {
        let nm = (gap / s - 1e-9).ceil();
        let mut i = 1.0;
        while i < nm {
            mid.push(m0 + gap * i / nm);
            i += 1.0;
        }
    }
    let mut out = a;
    out.extend(mid);
    let mut br = b;
    br.reverse();
    out.extend(br);
    out
}

/// `stations(x0, x1, zl, es, s, rules, db, issues)`: stirrup / tie stations between x0 and x1 — end zones at es over zl,
/// the middle at s or less (or by a set-out rule; a refused rule falls back to the typed spacing and is noted).
pub fn stations(x0: f64, x1: f64, zl: f64, es: f64, s: f64, rules: Option<&Value>, db: f64, issues: Option<&mut Vec<Value>>) -> Vec<f64> {
    if x1 < x0 {
        return Vec::new();
    }
    let ruled = |k: &str| rules.and_then(|r| r.get(k)).is_some_and(|v| crate::js::truthy(Some(v)));
    if ruled("ends") || ruled("mid") {
        return stations_by_rule(x0, x1, zl, es, s, rules.unwrap_or(&Value::Null), db, issues);
    }
    let span = x1 - x0;
    if span <= 2.0 * zl {
        let n = max(2.0, (span / es - 1e-9).ceil() + 1.0);
        return spread(x0, x1, n);
    }
    let n_end = max(1.0, (zl / es + 1e-9).floor());
    let mut a = Vec::new();
    let mut b = Vec::new();
    let mut i = 0.0;
    while i <= n_end {
        a.push(x0 + i * es);
        b.push(x1 - i * es);
        i += 1.0;
    }
    let m0 = a.last().copied().unwrap_or(x0);
    let m1 = b.last().copied().unwrap_or(x1);
    let gap = m1 - m0;
    let nm = (gap / s - 1e-9).ceil();
    let mut mid = Vec::new();
    let mut j = 1.0;
    while j < nm {
        mid.push(m0 + gap * j / nm);
        j += 1.0;
    }
    let mut out = a;
    out.extend(mid);
    b.reverse();
    out.extend(b);
    out
}

/// `trueSpacing(xs, x0, x1, zl)`: the widest gap between stations in the end zones and in the middle.
pub fn true_spacing(xs: &[f64], x0: f64, x1: f64, zl: f64) -> Value {
    let mut ends = 0.0f64;
    let mut mid = 0.0f64;
    if xs.len() < 2 {
        return json!({ "ends": 0, "mid": 0 });
    }
    let whole = x1 - x0 <= 2.0 * zl;
    for i in 1..xs.len() {
        let a = xs[i - 1];
        let b = xs[i];
        let g = b - a;
        let m = (b + a) / 2.0;
        let is_ends = whole || m < x0 + zl || m > x1 - zl;
        if is_ends {
            if g > ends {
                ends = g;
            }
        } else if g > mid {
            mid = g;
        }
    }
    json!({ "ends": ends, "mid": mid })
}

/// `pieces(x0, x1, stock, lapL, h0, h1)`: splits a run into pieces no longer than stock, lapped by lapL.
pub fn pieces(x0: f64, x1: f64, stock: f64, lap_l: f64, h0: f64, h1: f64) -> Vec<Value> {
    let run = x1 - x0;
    let total = run + h0 + h1;
    if total <= stock + 1e-6 || lap_l >= stock - 1.0 {
        return vec![json!({ "s": x0, "e": x1, "first": true, "last": true })];
    }
    let mut k = 2.0;
    while k < 200.0 && (total + (k - 1.0) * lap_l) / k > stock + 1e-6 {
        k += 1.0;
    }
    let step = (run + (k - 1.0) * lap_l) / k;
    let mut out = Vec::new();
    let mut i = 0.0;
    while i < k {
        let s = x0 + i * (step - lap_l);
        let e = if i == k - 1.0 { x1 } else { s + step };
        out.push(json!({ "s": s, "e": e, "first": i == 0.0, "last": i == k - 1.0 }));
        i += 1.0;
    }
    out
}

/// `codeOpts(settings, extra)`: the design-code options of a bar in a situation (anchorage.js `o`).
pub fn code_opts(settings: &Value, extra: Option<&Value>) -> Value {
    let mut m = Map::new();
    for k in ["code", "fc", "fy", "lambda", "coating", "gammaC", "gammaS", "alphaCt", "lapClass"] {
        m.insert(k.to_string(), settings.get(k).cloned().unwrap_or(Value::Null));
    }
    if let Some(e) = extra.and_then(Value::as_object) {
        for (k, v) in e {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

/// `beamFrame(el)`: ex along the beam, ey across (horizontal), ez up-ish.
pub fn beam_frame(el: &Value) -> Value {
    let a = a3(&el["a"]);
    let b = a3(&el["b"]);
    let ex = norm3(sub3(b, a));
    let ey = norm3(cross3([0.0, 0.0, 1.0], ex));
    let ez = cross3(ex, ey);
    json!({ "o": j3(a), "ex": j3(ex), "ey": j3(ey), "ez": j3(ez), "L": len3(sub3(b, a)) })
}

/// `columnFrame(el)`: the column's local axes and height.
pub fn column_frame(el: &Value) -> Value {
    let f = |k: &str| el.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let r = f("rot") * std::f64::consts::PI / 180.0;
    json!({
        "o": [f("x"), f("y"), f("z0")], "ex": [cos(r), sin(r), 0.0], "ey": [-sin(r), cos(r), 0.0], "ez": [0.0, 0.0, 1.0], "H": f("z1") - f("z0")
    })
}

/// `panelFrame(el)`: the panel frame of a slab or a wall — O the corner on face 0, eu/ev in the plane, en through the
/// thickness, U × V × t and the openings as rectangles in the panel's (u, v).
pub fn panel_frame(el: &Value) -> Value {
    let kind = el.get("kind").and_then(Value::as_str).unwrap_or("");
    let opens = el.get("open").and_then(Value::as_array).cloned().unwrap_or_default();
    let f = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    if kind == "slab" {
        let r = f(el, "rot") * std::f64::consts::PI / 180.0;
        let eu = [cos(r), sin(r), 0.0];
        let ev = [-sin(r), cos(r), 0.0];
        let l = f(el, "L");
        let b = f(el, "B");
        let t = f(el, "t");
        let o = add3(add3([f(el, "x"), f(el, "y"), f(el, "z") - t], mul3(eu, -l / 2.0)), mul3(ev, -b / 2.0));
        let openings: Vec<Value> = opens
            .iter()
            .map(|o| {
                json!([
                    l / 2.0 + f(o, "x") - f(o, "w") / 2.0,
                    b / 2.0 + f(o, "y") - f(o, "h") / 2.0,
                    l / 2.0 + f(o, "x") + f(o, "w") / 2.0,
                    b / 2.0 + f(o, "y") + f(o, "h") / 2.0
                ])
            })
            .collect();
        return json!({
            "O": j3(o), "eu": j3(eu), "ev": j3(ev), "en": [0.0, 0.0, 1.0], "U": l, "V": b, "t": t, "openings": openings
        });
    }
    let a = el["a"].as_array().cloned().unwrap_or_default();
    let b = el["b"].as_array().cloned().unwrap_or_default();
    let aw = a3(&Value::Array(a));
    let bw = a3(&Value::Array(b));
    let ea = [aw[0], aw[1], 0.0];
    let eb = [bw[0], bw[1], 0.0];
    let eu = norm3(sub3(eb, ea));
    let ev = [0.0, 0.0, 1.0];
    let en = cross3(eu, ev);
    let z0 = f(el, "z0");
    let t = f(el, "t");
    let o = add3([aw[0], aw[1], z0], mul3(en, -t / 2.0));
    let openings: Vec<Value> =
        opens.iter().map(|o| json!([f(o, "at"), f(o, "sill"), f(o, "at") + f(o, "w"), f(o, "sill") + f(o, "h")])).collect();
    json!({
        "O": j3(o), "eu": j3(eu), "ev": j3(ev), "en": j3(en), "U": len3(sub3(eb, ea)), "V": f(el, "z1") - z0, "t": t, "openings": openings
    })
}

/// ACI 318-19 Table 20.5.1.3.1 specified cover (cast-in-place, nonprestressed), mm.
pub fn aci_cover(kind: &str, exposure: &str, db: f64) -> f64 {
    if exposure == "earth" {
        return 75.0;
    }
    if exposure == "exposed" {
        return if db >= 19.0 { 50.0 } else { 40.0 };
    }
    if kind == "slab" || kind == "wall" {
        return if db > 36.0 { 40.0 } else { 20.0 };
    }
    40.0
}

fn arr3(v: &Value) -> [f64; 3] {
    let g = |i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    [g(0), g(1), g(2)]
}

/// `bodyOf(el)`: the concrete body — a box (o = a corner, ex, ey, ez, size) and, for slabs and walls, the openings in
/// panel coordinates.
pub fn body_of(el: &Value) -> Value {
    let kind = el.get("kind").and_then(Value::as_str).unwrap_or("");
    let f = |k: &str| el.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    if kind == "beam" {
        let fr = beam_frame(el);
        let ey = arr3(&fr["ey"]);
        let ez = arr3(&fr["ez"]);
        let o = add3(add3(arr3(&el["a"]), mul3(ey, -f("w") / 2.0)), mul3(ez, -f("h")));
        return json!({ "o": j3(o), "ex": fr["ex"], "ey": fr["ey"], "ez": fr["ez"], "size": [fr["L"], f("w"), f("h")] });
    }
    if kind == "column" {
        let fr = column_frame(el);
        let ex = arr3(&fr["ex"]);
        let ey = arr3(&fr["ey"]);
        let o = add3(add3(arr3(&fr["o"]), mul3(ex, -f("w") / 2.0)), mul3(ey, -f("d") / 2.0));
        return json!({ "o": j3(o), "ex": fr["ex"], "ey": fr["ey"], "ez": fr["ez"], "size": [f("w"), f("d"), fr["H"]] });
    }
    let fr = panel_frame(el);
    json!({ "o": fr["O"], "ex": fr["eu"], "ey": fr["ev"], "ez": fr["en"], "size": [fr["U"], fr["V"], fr["t"]], "openings": fr["openings"] })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rc_detail::bar_of;
    use serde_json::{Value, json};

    fn has_bar(name: &str) -> bool {
        !bar_of(name).is_null()
    }
    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }

    #[test]
    fn rc_elements_helpers_oracle() {
        // oracle: node on app/rc/elements.js cleanSettings/cleanElement/layout/stations/trueSpacing/pieces/codeOpts/frames/aciCover
        let o: Value = serde_json::from_str(include_str!("../../tests/data/rc_elements_oracle.json")).unwrap_or(Value::Null);
        assert_eq!(norm(&settings_defaults()), norm(&o["settingsDefaults"]));
        assert_eq!(norm(&defaults()), norm(&o["defaults"]));
        let settings_in = [
            None,
            Some(json!(null)),
            Some(
                json!({ "code": "ec2", "fc": 35, "fy": 500, "lambda": 0.8, "coating": "epoxy", "exposure": "exposed", "stock": 9000, "lapClass": "A", "colLap": "tension", "gammaC": 1.4, "gammaS": 1.15, "alphaCt": 0.9 }),
            ),
            Some(
                json!({ "code": "x", "fc": 5, "fy": 900, "lambda": 2, "coating": "gold", "exposure": "space", "lapClass": "C", "stock": 1000, "gammaC": 9, "alphaCt": 0.5 }),
            ),
        ];
        let got_s: Vec<Value> = settings_in.iter().map(|s| clean_settings(s.as_ref())).collect();
        assert_eq!(norm(&Value::Array(got_s)), norm(&o["settings"]));
        let beam = json!({ "kind": "beam", "name": "B1", "a": [0, 0, 3000], "b": [6000, 0, 3000], "w": 300, "h": 600, "cover": 40, "top": { "bar": "#6", "n": 2 }, "bot": { "bar": "#7", "n": 3 }, "skin": { "bar": "#4", "n": 2 }, "stir": { "bar": "#3", "hook": 90, "s": 250, "ends": { "len": 1200, "s": 125 }, "first": 50, "rule": { "k": "nAt", "n": 5 } }, "ends": { "top": "hook", "bot": "straight" }, "sup": [500, 500], "lap": { "top": 1200, "bot": 0 } });
        let col = json!({ "kind": "column", "name": "C1", "x": 100, "y": 200, "z0": 0, "z1": 3000, "w": 400, "d": 450, "rot": 30, "cover": 40, "long": { "bar": "#8", "nw": 3, "nd": 2 }, "ties": { "bar": "#3", "hook": 135, "s": 300, "ends": { "len": 600, "s": 150 }, "first": 50, "ends": { "rule": { "k": "fixed", "n": 4 } } }, "top": "hook", "lap": 1500 });
        let slab = json!({ "kind": "slab", "name": "S1", "x": 0, "y": 0, "z": 3200, "L": 6000, "B": 4500, "t": 200, "rot": 0, "cover": { "bot": 20, "top": 25 }, "bot": { "u": { "bar": "#4", "s": 200, "rule": { "k": "fixed", "n": 7 } }, "v": { "bar": "#4", "s": 250 } }, "top": { "on": true, "u": { "bar": "#4", "s": 300 }, "v": { "bar": "#5", "s": 300 } }, "edges": { "on": true, "bar": "#4", "s": 400 }, "open": [{ "x": 500, "y": -300, "w": 900, "h": 900 }], "trim": { "bar": "#5" }, "lap": 900, "lapPlan": { "mode": "stagger", "at": [1000, 2000], "free": [{ "s": 3000, "e": 4000 }], "draw": "stack" }, "mesh": { "bottom": [{ "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200 }], "top": [] } });
        let wall = json!({ "kind": "wall", "name": "W1", "a": [0, 0], "b": [8000, 0], "z0": 0, "z1": 3000, "t": 250, "cover": 25, "faces": 2, "u": { "bar": "#4", "s": 300 }, "v": { "bar": "#5", "s": 300 }, "open": [{ "at": 1000, "sill": 900, "w": 1200, "h": 1500 }], "ends": { "on": false, "bar": "#4" }, "top": "splice", "trim": { "bar": "Ø12.5" }, "lap": 0, "mesh": { "near": [{ "name": "M2", "dL": 6, "dC": 6, "pL": 200, "pC": 200 }] } });
        let cb = clean_element(&beam, &has_bar);
        let cc = clean_element(&col, &has_bar);
        let cs = clean_element(&slab, &has_bar);
        let cw = clean_element(&wall, &has_bar);
        assert_eq!(norm(&cb), norm(&o["cleaned"]["beam"]));
        assert_eq!(norm(&cc), norm(&o["cleaned"]["col"]));
        assert_eq!(norm(&cs), norm(&o["cleaned"]["slab"]));
        assert_eq!(norm(&cw), norm(&o["cleaned"]["wall"]));
        assert_eq!(
            norm(&clean_element(
                &json!({ "kind": "beam", "name": "  Imp\u{0007}ort ", "a": [0, 0, 0], "b": [2000, 0, 0], "bars": "imported" }),
                &has_bar
            )),
            norm(&o["imported"])
        );
        let refusals = vec![
            clean_element(&Value::Null, &has_bar),
            clean_element(&json!({ "kind": "footing" }), &has_bar),
            clean_element(&json!({ "kind": "beam" }), &has_bar),
            clean_element(&json!({ "kind": "beam", "a": [0, 0, 0], "b": [200, 0, 0] }), &has_bar),
            clean_element(&json!({ "kind": "beam", "a": [0, 0, 0], "b": [1000, 0, 2000] }), &has_bar),
            clean_element(&json!({ "kind": "beam", "a": [0, 0, 0], "b": [2000, 0, 0], "w": 50 }), &has_bar),
            clean_element(&json!({ "kind": "beam", "a": [0, 0, 0], "b": [2000, 0, 0], "cover": 5 }), &has_bar),
            clean_element(&json!({ "kind": "beam", "a": [0, 0, 0], "b": [2000, 0, 0], "top": { "bar": "nope" } }), &has_bar),
            clean_element(&json!({ "kind": "beam", "a": [0, 0, 0], "b": [2000, 0, 0], "stir": { "bar": "nope" } }), &has_bar),
            clean_element(&json!({ "kind": "column", "x": 0, "y": 0, "z0": 0, "z1": 200 }), &has_bar),
            clean_element(&json!({ "kind": "column", "x": 0, "y": 0, "z0": 0, "z1": 3000, "rot": 900 }), &has_bar),
            clean_element(
                &json!({ "kind": "slab", "x": 0, "y": 0, "z": 0, "L": 6000, "B": 4000, "open": [{ "x": 2900, "y": 0, "w": 500, "h": 500 }] }),
                &has_bar,
            ),
            clean_element(
                &json!({ "kind": "slab", "x": 0, "y": 0, "z": 0, "L": 6000, "B": 4000, "open": [{ "x": 10, "y": 0, "w": 500, "h": 500 }] }),
                &has_bar,
            ),
            clean_element(&json!({ "kind": "wall", "a": [0, 0], "b": [0, 0], "z0": 0, "z1": 3000 }), &has_bar),
            clean_element(
                &json!({ "kind": "wall", "a": [0, 0], "b": [4000, 0], "z0": 0, "z1": 3000, "open": [{ "at": 3800, "sill": 0, "w": 500, "h": 500 }] }),
                &has_bar,
            ),
            clean_element(&json!({ "kind": "wall", "a": [0, 0], "b": [4000, 0], "z0": 0, "z1": 3000, "t": 50 }), &has_bar),
        ];
        assert_eq!(norm(&Value::Array(refusals)), norm(&o["refusals"]));
        // layout
        let lays = vec![layout(300.0, 100.0), layout(1000.0, 300.0), layout(250.0, 400.0), layout(90.0, 1000.0)];
        assert_eq!(norm(&Value::Array(lays)), norm(&o["layout"]));
        // stations: plain, short, exact, ruled, short with one rule, refused rules with issues
        let r2 = |v: &[f64]| Value::Array(v.iter().map(|x| json!(round(x * 100.0) / 100.0)).collect());
        assert_eq!(norm(&r2(&stations(0.0, 6000.0, 1200.0, 125.0, 250.0, None, 0.0, None))), norm(&o["stations"]["plain"]));
        assert_eq!(norm(&r2(&stations(0.0, 1500.0, 1200.0, 125.0, 250.0, None, 0.0, None))), norm(&o["stations"]["short"]));
        assert_eq!(norm(&r2(&stations(0.0, 2400.0, 1200.0, 125.0, 250.0, None, 0.0, None))), norm(&o["stations"]["exact"]));
        let rules = json!({ "ends": { "k": "fixed", "n": 4 }, "mid": { "k": "fixed", "n": 5 } });
        assert_eq!(norm(&r2(&stations(0.0, 6400.0, 1200.0, 125.0, 250.0, Some(&rules), 0.0, None))), norm(&o["stations"]["ruled"]));
        let short_rule = json!({ "ends": { "k": "fixed", "n": 3 } });
        assert_eq!(
            norm(&r2(&stations(0.0, 1800.0, 1200.0, 125.0, 250.0, Some(&short_rule), 0.0, None))),
            norm(&o["stations"]["shortRule"])
        );
        let bad_rules = json!({ "ends": { "k": "fixed", "n": 1 }, "mid": { "k": "nAt", "n": 99 } });
        let mut issues: Vec<Value> = Vec::new();
        let xs_bad = stations(0.0, 6400.0, 1200.0, 125.0, 250.0, Some(&bad_rules), 20.0, Some(&mut issues));
        assert_eq!(norm(&json!({ "xs": r2(&xs_bad), "issues": issues })), norm(&o["stations"]["badRule"]));
        // trueSpacing
        let xs_p = stations(0.0, 6000.0, 1200.0, 125.0, 250.0, None, 0.0, None);
        let ts = json!([
            true_spacing(&xs_p, 0.0, 6000.0, 1200.0),
            true_spacing(&stations(0.0, 1500.0, 1200.0, 125.0, 250.0, None, 0.0, None), 0.0, 1500.0, 1200.0),
            true_spacing(&[5.0], 0.0, 100.0, 10.0)
        ]);
        assert_eq!(norm(&ts), norm(&o["trueSpacing"]));
        // pieces
        let ps = json!([
            pieces(0.0, 9000.0, 12000.0, 0.0, 0.0, 0.0),
            pieces(0.0, 15000.0, 12000.0, 700.0, 0.0, 0.0),
            pieces(0.0, 26000.0, 12000.0, 700.0, 300.0, 400.0)
        ]);
        assert_eq!(norm(&ps), norm(&o["pieces"]));
        assert_eq!(
            norm(&code_opts(&clean_settings(Some(&json!({ "code": "ec2", "fc": 35 }))), Some(&json!({ "role": "top" })))),
            norm(&o["codeOpts"])
        );
        // frames and cover
        let frames = json!({ "beam": beam_frame(&cb["element"]), "col": column_frame(&cc["element"]), "slab": panel_frame(&cs["element"]), "wall": panel_frame(&cw["element"]) });
        assert_eq!(norm(&frames), norm(&o["frames"]));
        let cov: Vec<Value> = [
            ("slab", "interior", 20.0),
            ("slab", "interior", 40.0),
            ("beam", "exposed", 16.0),
            ("beam", "exposed", 20.0),
            ("column", "earth", 40.0),
            ("wall", "interior", 25.0),
        ]
        .iter()
        .map(|(k, e, d)| json!(aci_cover(k, e, *d)))
        .collect();
        assert_eq!(norm(&Value::Array(cov)), norm(&o["aciCover"]));
    }
}
