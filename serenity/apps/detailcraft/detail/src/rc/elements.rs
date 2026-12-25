//! rc/elements.js — reinforced concrete beams, columns, slabs and walls and the bars in them (cc-rc, 0.9 RC.1,
//! 0.14 MW.501/MW.586). This first slice ports the untrusted-input cleaning (`cleanSettings`, `cleanElement` with the
//! 0.14 set-out rules, lap plans and mesh layers) and the placing helpers (`layout`, `stations`, `stationsByRule`,
//! `trueSpacing`, `pieces`, `codeOpts`, `beamFrame`, `columnFrame`, `panelFrame`, `aciCover`, `bodyOf`) and the bar
//! placement (`elementBars`, `panelBars`: beams, columns, slabs and walls with laps, anchors, mesh layers, trims and
//! edge U-bars) and the check list (`checkElement`, `startersBelow`: laps, anchorage, cover, spacing, steel, ties).

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::js::{cos, hypot3, max, min, num, round, sin, slice16, trim};
use crate::rc::anchorage::{ACI, EC2};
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

// ---- elementBars: the bars of an element, placed ----

/// The context of [`element_bars`]: the structure's settings and its elements (columns are found at beam ends).
pub struct Ctx<'a> {
    pub settings: &'a Value,
    pub elements: &'a [Value],
    pub footings: &'a [Value],
}

fn istr(v: f64) -> String {
    crate::js::num_to_string(crate::js::round(v))
}
fn r1x(v: f64) -> f64 {
    crate::js::round(v * 10.0) / 10.0
}
fn fv(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

struct Collector {
    keys: Vec<String>,
    list: Vec<Value>,
}
impl Collector {
    fn new() -> Collector {
        Collector { keys: Vec::new(), list: Vec::new() }
    }
    fn add(&mut self, role: &str, b: &crate::rebar::Bar, shape: &str, pts: &[[f64; 3]], rc: f64, meta: Option<(&str, Value)>) {
        let dims = crate::rc::bars::out_dims(shape, pts, b, rc);
        let length = crate::rc::bars::cut_length(shape, pts, b, rc);
        let mut parts: Vec<String> = vec![role.to_string(), b.name.clone(), shape.to_string()];
        if let Some(o) = dims.as_object() {
            for v in o.values() {
                parts.push(istr(v.as_f64().unwrap_or(f64::NAN)));
            }
        }
        parts.push(istr(length));
        let key = parts.join("|");
        if let Some(i) = self.keys.iter().position(|k| *k == key) {
            if let Some(g) = self.list.get_mut(i).and_then(Value::as_object_mut) {
                if let Some(polys) = g.get_mut("polys").and_then(Value::as_array_mut) {
                    polys.push(json!(pts));
                }
                let c = g.get("count").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                g.insert("count".into(), json!(c));
            }
            return;
        }
        let mut m = Map::new();
        m.insert("role".into(), json!(role));
        m.insert("bar".into(), json!(b.name));
        m.insert("shape".into(), json!(shape));
        m.insert("dims".into(), dims);
        m.insert("length".into(), json!(length));
        m.insert("rc".into(), json!(rc));
        m.insert("polys".into(), json!([pts]));
        m.insert("count".into(), json!(1));
        if let Some((k, v)) = meta {
            m.insert(k.to_string(), v);
        }
        self.keys.push(key);
        self.list.push(Value::Object(m));
    }
}

fn empty_res(body: &Value) -> Value {
    json!({ "groups": [], "laps": [], "anchors": [], "body": body, "info": {}, "marks": [], "lapIssues": [] })
}

fn column_at(p: [f64; 3], elements: &[Value]) -> Option<Value> {
    for c in elements {
        if c.get("kind").and_then(Value::as_str) != Some("column") {
            continue;
        }
        let (z0, z1) = (fv(c, "z0"), fv(c, "z1"));
        if p[2] < z0 - 1.0 || p[2] > z1 + 1.0 {
            continue;
        }
        let f = column_frame(c);
        let d = sub3(p, arr3(&f["o"]));
        if dot3(d, arr3(&f["ex"])).abs() <= fv(c, "w") / 2.0 + 1.0 && dot3(d, arr3(&f["ey"])).abs() <= fv(c, "d") / 2.0 + 1.0 {
            return Some(c.clone());
        }
    }
    None
}

fn column_span(c: &Value, p: [f64; 3], ex: [f64; 3]) -> [f64; 2] {
    let f = column_frame(c);
    let (fex, fey) = (arr3(&f["ex"]), arr3(&f["ey"]));
    let base = [fv(c, "x"), fv(c, "y"), p[2]];
    let (w2, d2) = (fv(c, "w") / 2.0, fv(c, "d") / 2.0);
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for [i, j] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
        let q = add3(add3(base, mul3(fex, i * w2)), mul3(fey, j * d2));
        let t = dot3(sub3(q, p), ex);
        lo = min(lo, t);
        hi = max(hi, t);
    }
    [lo, hi]
}

fn with_share(req: &Value, share: f64, aci: bool) -> Value {
    if share < 100.0 && aci {
        let mut o = req.as_object().cloned().unwrap_or_default();
        let mut terms = req.get("terms").and_then(Value::as_object).cloned().unwrap_or_default();
        terms.insert("% lapped".into(), json!(r1x(share)));
        o.insert("terms".into(), Value::Object(terms));
        Value::Object(o)
    } else {
        req.clone()
    }
}

/// A lap entry's base fields (`{ role, bar, req, provided, auto, clause, terms, kind, noLap?, share? }`).
fn lap_base(role: &str, bar: &str, req: &Value, provided: f64, auto: bool, kind: &str, share: Option<f64>) -> Value {
    let mut m = Map::new();
    m.insert("role".into(), json!(role));
    m.insert("bar".into(), json!(bar));
    m.insert("req".into(), req.get("value").cloned().unwrap_or(Value::Null));
    m.insert("provided".into(), json!(provided));
    m.insert("auto".into(), json!(auto));
    m.insert("clause".into(), req.get("clause").cloned().unwrap_or(Value::Null));
    m.insert("terms".into(), req.get("terms").cloned().unwrap_or(Value::Null));
    m.insert("kind".into(), json!(kind));
    if let Some(n) = req.get("noLap") {
        m.insert("noLap".into(), n.clone());
    }
    if let Some(sh) = share {
        m.insert("share".into(), json!(sh));
    }
    Value::Object(m)
}

fn note_lap(laps: &mut Vec<Value>, base: &Value, c: f64) {
    let role = base["role"].as_str().unwrap_or("");
    let bar = base["bar"].as_str().unwrap_or("");
    let pos = laps.iter().position(|l| {
        l["role"].as_str() == Some(role)
            && l["bar"].as_str() == Some(bar)
            && !crate::js::truthy(l.get("above"))
            && (l["at"].as_f64().unwrap_or(0.0) - c).abs() < 0.5
    });
    if let Some(i) = pos {
        if let Some(f) = laps.get_mut(i).and_then(Value::as_object_mut) {
            let n = f.get("n").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
            f.insert("n".into(), json!(n));
        }
    } else {
        let mut o = base.as_object().cloned().unwrap_or_default();
        o.insert("at".into(), json!(r1x(c)));
        o.insert("n".into(), json!(1));
        laps.push(Value::Object(o));
    }
}

fn note_issues(lap_issues: &mut Vec<Value>, issues: &[Value], role: &str) {
    for q in issues {
        let code = q.get("code").cloned().unwrap_or(Value::Null);
        let at = q.get("at").and_then(Value::as_f64).unwrap_or(0.0);
        let dup = lap_issues.iter().any(|x| {
            x.get("code") == Some(&code)
                && x.get("role").and_then(Value::as_str) == Some(role)
                && (x.get("at").and_then(Value::as_f64).unwrap_or(0.0) - at).abs() < 0.5
        });
        if !dup {
            let mut o = q.as_object().cloned().unwrap_or_default();
            o.insert("role".into(), json!(role));
            lap_issues.push(Value::Object(o));
        }
    }
}

fn hook_leg_out(b: &crate::rebar::Bar) -> f64 {
    crate::rebar::hook_leg(b)
}

fn hook_deg(hook: f64) -> f64 {
    if hook == 90.0 { 45.0 } else { 67.5 }
}

fn issues_of(run: &Value) -> Vec<Value> {
    run.get("issues").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn pieces_of(run: &Value) -> Vec<Value> {
    run.get("pieces").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn centres_of(run: &Value) -> Vec<f64> {
    run.get("centres").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}

/// The lap plan of an element (`el.lapPlan || cleanLapPlan(null)`).
fn plan_of(el: &Value) -> Value {
    match el.get("lapPlan").filter(|v| crate::js::truthy(Some(v))) {
        Some(p) => p.clone(),
        None => crate::rc::laps::clean_lap_plan(&Value::Null),
    }
}

/// `elementBars(el, ctx)`: every bar of the element, placed — the bar groups (with their polylines), the laps, the
/// anchorages, the concrete body, the lap marks, the set-out issues and the info the checks read.
pub fn element_bars(el: &Value, ctx: &Ctx) -> Value {
    let s = ctx.settings;
    let code = s.get("code").and_then(Value::as_str).unwrap_or("aci");
    let aci = code != "ec2";
    let stock = fv(s, "stock");
    let body = body_of(el);
    if el.get("bars").and_then(Value::as_str) == Some("imported") {
        return json!({ "groups": [], "laps": [], "anchors": [], "body": body, "info": { "imported": true }, "marks": [], "lapIssues": [] });
    }
    let kind = el.get("kind").and_then(Value::as_str).unwrap_or("");
    let lp = plan_of(el);
    let side_by_side = lp.get("draw").and_then(Value::as_str) == Some("side");
    let draw = lp.get("draw").and_then(Value::as_str).unwrap_or("none").to_string();
    let mut c = Collector::new();
    let mut laps: Vec<Value> = Vec::new();
    let mut anchors: Vec<Value> = Vec::new();
    let mut info = Map::new();
    let mut marks: Vec<Value> = Vec::new();
    let mut lap_issues: Vec<Value> = Vec::new();
    let mut set_issues: Vec<Value> = Vec::new();
    if kind == "beam" {
        let Some(st) = crate::rc::loose::bar_of(el["stir"]["bar"].as_str().unwrap_or("")) else { return empty_res(&body) };
        let Some(bb) = crate::rc::loose::bar_of(el["bot"]["bar"].as_str().unwrap_or("")) else { return empty_res(&body) };
        let Some(tb) = crate::rc::loose::bar_of(el["top"]["bar"].as_str().unwrap_or("")) else { return empty_res(&body) };
        let f = beam_frame(el);
        let (ex, ey, ez) = (arr3(&f["ex"]), arr3(&f["ey"]), arr3(&f["ez"]));
        let l = fv(&f, "L");
        let (ea, eb) = (arr3(&el["a"]), arr3(&el["b"]));
        let w = fv(el, "w");
        let h = fv(el, "h");
        let cv = fv(el, "cover");
        let p3 = |x: f64, y: f64, z: f64| -> [f64; 3] { add3(add3(add3(ea, mul3(ex, x)), mul3(ey, y)), mul3(ez, z)) };
        let mut sup_info: Vec<Value> = Vec::new();
        for i in [0usize, 1] {
            let p = if i == 1 { eb } else { ea };
            if let Some(col) = column_at(p, ctx.elements) {
                let span = column_span(&col, ea, ex);
                let cid = col.get("id").cloned().unwrap_or(Value::Null);
                let o = if i == 1 {
                    json!({ "col": cid, "near": span[0], "far": span[1], "len": span[1] - span[0] })
                } else {
                    json!({ "col": cid, "near": span[1], "far": span[0], "len": span[1] - span[0] })
                };
                sup_info.push(o);
            } else {
                let supi = el["sup"].get(i).and_then(Value::as_f64).unwrap_or(0.0);
                let o = if supi > 0.0 {
                    json!({ "near": if i == 1 { l - supi } else { supi }, "far": if i == 1 { l } else { 0.0 }, "len": supi })
                } else {
                    json!({ "near": if i == 1 { l } else { 0.0 }, "far": if i == 1 { l } else { 0.0 }, "len": 0.0 })
                };
                sup_info.push(o);
            }
        }
        info.insert("supports".into(), Value::Array(sup_info.clone()));
        let (near0, far0) = (fv(&sup_info[0], "near"), fv(&sup_info[0], "far"));
        let (near1, far1) = (fv(&sup_info[1], "near"), fv(&sup_info[1], "far"));
        let (x0, x1) = (far0 + cv + st.db, far1 - cv - st.db);
        let zc_bot = -h + cv + st.db + bb.db / 2.0;
        let zc_top = -cv - st.db - tb.db / 2.0;
        for (role, spec, zc, hook_dir) in [("bot", el["bot"].clone(), zc_bot, 1.0), ("top", el["top"].clone(), zc_top, -1.0)] {
            let Some(b) = crate::rc::loose::bar_of(spec["bar"].as_str().unwrap_or("")) else { continue };
            let n = fv(&spec, "n");
            let y_max = w / 2.0 - cv - st.db - b.db / 2.0;
            let ys = spread(-y_max, y_max, n);
            let top_bar = role == "top" && h - (cv + st.db + b.db / 2.0) > 300.0;
            let clear = if n > 1.0 { (2.0 * y_max) / (n - 1.0) - b.db } else { f64::INFINITY };
            let o = code_opts(s, Some(&json!({ "top": top_bar, "cover": cv + st.db, "clear": clear, "confined": true })));
            let share = crate::rc::laps::lap_share(&lp, n);
            let mut o_lap = o.clone();
            o_lap["lapPct"] = json!(share);
            let lap_req = with_share(&crate::rc::anchorage::lap(b.db, &o_lap), share, aci);
            let lap_el = el["lap"].get(role).and_then(Value::as_f64).unwrap_or(0.0);
            let lap_use = if lap_el > 0.0 { lap_el } else { crate::rc::anchorage::round_up(fv(&lap_req, "value"), 25.0) };
            let hk = el["ends"].get(role).and_then(Value::as_str) == Some("hook");
            let room = h - 2.0 * cv - 2.0 * st.db - b.db;
            let leg_v = if hk { min(hook_leg_out(&b), room) - b.db / 2.0 } else { 0.0 };
            let rc_b = crate::rc::bars::bend(&b, "main").rc;
            let hk_len = if hk { leg_v + b.db / 2.0 } else { 0.0 };
            let runs: Vec<Value> = ys
                .iter()
                .enumerate()
                .map(|(bi, _)| {
                    crate::rc::laps::plan_run(&json!({
                        "x0": x0, "x1": x1, "stock": stock, "lapL": lap_use, "h0": hk_len, "h1": hk_len,
                        "plan": &lp, "index": bi as f64, "n": ys.len() as f64, "role": role
                    }))
                })
                .collect();
            for r in &runs {
                note_issues(&mut lap_issues, &issues_of(r), role);
            }
            let k_max = runs.iter().map(|r| pieces_of(r).len()).max().unwrap_or(0);
            let bar_name = spec["bar"].as_str().unwrap_or("").to_string();
            for k in 0..k_max {
                for (bi, &y) in ys.iter().enumerate() {
                    let pcs = runs.get(bi).map(pieces_of).unwrap_or_default();
                    let Some(pc) = pcs.get(k) else { continue };
                    let first = pc.get("first").and_then(Value::as_bool) == Some(true);
                    let last = pc.get("last").and_then(Value::as_bool) == Some(true);
                    let shape = if hk && (first || last) { if first && last { "U" } else { "L" } } else { "S" };
                    let y_or = if y == 0.0 || y.is_nan() { 1.0 } else { y };
                    let yy = y + if side_by_side && (k % 2) == 1 { -crate::js::sign(y_or) * b.db } else { 0.0 };
                    let (ps, pe) = (fv(pc, "s"), fv(pc, "e"));
                    let mut pts: Vec<[f64; 3]> = Vec::new();
                    if hk && first {
                        pts.push(p3(ps + b.db / 2.0, yy, zc + hook_dir * leg_v));
                        pts.push(p3(ps + b.db / 2.0, yy, zc));
                    } else {
                        pts.push(p3(ps, yy, zc));
                    }
                    if hk && last {
                        pts.push(p3(pe - b.db / 2.0, yy, zc));
                        pts.push(p3(pe - b.db / 2.0, yy, zc + hook_dir * leg_v));
                    } else {
                        pts.push(p3(pe, yy, zc));
                    }
                    if shape == "L" && first {
                        pts.reverse();
                    }
                    c.add(role, &b, shape, &pts, rc_b, Some(("piece", json!(k))));
                }
            }
            for (bi, &y) in ys.iter().enumerate() {
                let base = lap_base(role, &bar_name, &lap_req, lap_use, !(lap_el > 0.0), "tension", Some(share));
                for cx in runs.get(bi).map(centres_of).unwrap_or_default() {
                    note_lap(&mut laps, &base, cx);
                    if !side_by_side {
                        let a = p3(cx - lap_use / 2.0, y, zc);
                        let b2 = p3(cx + lap_use / 2.0, y, zc);
                        marks.extend(crate::rc::laps::lap_marks(&draw, a, b2, ey, 1.5 * b.db));
                    }
                }
            }
            for i in [0usize, 1] {
                let sup = &sup_info[i];
                let req = if hk { crate::rc::anchorage::hook_develop(b.db, &o) } else { crate::rc::anchorage::develop(b.db, &o) };
                let slen = fv(sup, "len");
                let avail = if slen > 0.0 { json!(slen - cv - st.db) } else { Value::Null };
                anchors.push(json!({
                    "role": role, "end": i, "bar": spec["bar"], "req": req["value"], "provided": avail, "hooked": hk,
                    "clause": req["clause"], "terms": req["terms"], "col": sup.get("col").cloned().unwrap_or(Value::Null),
                    "legShort": hk && hook_leg_out(&b) > room + 1e-6
                }));
            }
            info.insert(role.to_string(), json!({ "ys": ys, "z": zc, "clear": clear, "bar": spec["bar"] }));
        }
        if fv(&el["skin"], "n") > 0.0 {
            if let Some(sb) = crate::rc::loose::bar_of(el["skin"]["bar"].as_str().unwrap_or("")) {
                let y = w / 2.0 - cv - st.db - sb.db / 2.0;
                let all = spread(-h + cv + st.db + bb.db, -cv - st.db - tb.db, fv(&el["skin"], "n") + 2.0);
                let zs: Vec<f64> = if all.len() > 2 { all[1..all.len() - 1].to_vec() } else { Vec::new() };
                let rc_b = crate::rc::bars::bend(&sb, "main").rc;
                for &z in &zs {
                    for yy in [-y, y] {
                        c.add("skin", &sb, "S", &[p3(x0, yy, z), p3(x1, yy, z)], rc_b, None);
                    }
                }
                info.insert("skin".into(), json!({ "zs": zs }));
            }
        }
        let rc_s = crate::rc::bars::bend(&st, "tie").rc;
        let tail = crate::rc::bars::hook_tail(&st, fv(&el["stir"], "hook"), code, "tie");
        let wc = w - 2.0 * cv - st.db;
        let hc = h - 2.0 * cv - st.db;
        let first = fv(&el["stir"], "first");
        let rules = json!({ "ends": el["stir"]["ends"].get("rule").cloned().unwrap_or(Value::Null), "mid": el["stir"].get("rule").cloned().unwrap_or(Value::Null) });
        let (ends_len, ends_s) = (fv(&el["stir"]["ends"], "len"), fv(&el["stir"]["ends"], "s"));
        let xs = stations(near0 + first, near1 - first, ends_len, ends_s, fv(&el["stir"], "s"), Some(&rules), st.db, Some(&mut set_issues));
        let tail_total = tail.value + rc_s * (hook_deg(fv(&el["stir"], "hook")) * std::f64::consts::PI / 180.0).tan();
        for &x in &xs {
            let pts = crate::rc::bars::closed_tie(p3(x, 0.0, -h / 2.0), ex, ey, ez, wc, hc, tail_total, st.db);
            c.add("stir", &st, "T", &pts, rc_s, None);
        }
        info.insert("stations".into(), json!(xs));
        info.insert("setIssues".into(), Value::Array(set_issues.clone()));
        info.insert("trueS".into(), true_spacing(&xs, near0 + first, near1 - first, ends_len));
        info.insert("tail".into(), json!({ "value": tail.value, "clause": tail.clause }));
        info.insert("d".into(), json!(h - cv - st.db - bb.db / 2.0));
    } else if kind == "column" {
        let Some(tb) = crate::rc::loose::bar_of(el["ties"]["bar"].as_str().unwrap_or("")) else { return empty_res(&body) };
        let Some(lb) = crate::rc::loose::bar_of(el["long"]["bar"].as_str().unwrap_or("")) else { return empty_res(&body) };
        let f = column_frame(el);
        let (ex, ey, ez, h_col) = (arr3(&f["ex"]), arr3(&f["ey"]), arr3(&f["ez"]), fv(&f, "H"));
        let fo = arr3(&f["o"]);
        let cv = fv(el, "cover");
        let w = fv(el, "w");
        let d = fv(el, "d");
        let p3 = |x: f64, y: f64, z: f64| -> [f64; 3] { add3(add3(add3(fo, mul3(ex, x)), mul3(ey, y)), mul3(ez, z)) };
        let xm = w / 2.0 - cv - tb.db - lb.db / 2.0;
        let ym = d / 2.0 - cv - tb.db - lb.db / 2.0;
        let nw = fv(&el["long"], "nw");
        let nd = fv(&el["long"], "nd");
        let mut pos: Vec<[f64; 2]> = Vec::new();
        for x in spread(-xm, xm, nw) {
            pos.push([x, -ym]);
            pos.push([x, ym]);
        }
        let nd_all = spread(-ym, ym, nd);
        if nd_all.len() > 2 {
            for &y in &nd_all[1..nd_all.len() - 1] {
                pos.push([-xm, y]);
                pos.push([xm, y]);
            }
        }
        let clear_w = if nw > 1.0 { 2.0 * xm / (nw - 1.0) - lb.db } else { f64::INFINITY };
        let clear_d = if nd > 1.0 { 2.0 * ym / (nd - 1.0) - lb.db } else { f64::INFINITY };
        let compression = s.get("colLap").and_then(Value::as_str) == Some("compression");
        let o = code_opts(
            s,
            Some(&json!({ "cover": cv + tb.db, "clear": min(clear_w, clear_d), "confined": true, "compression": compression })),
        );
        let share = crate::rc::laps::lap_share(&lp, pos.len() as f64);
        let mut o_lap = o.clone();
        o_lap["lapPct"] = json!(share);
        let lap_req = with_share(&crate::rc::anchorage::lap(lb.db, &o_lap), share, aci);
        let lap_el = fv(el, "lap");
        let lap_use = if lap_el > 0.0 { lap_el } else { crate::rc::anchorage::round_up(fv(&lap_req, "value"), 25.0) };
        let rc_b = crate::rc::bars::bend(&lb, "main").rc;
        let top = el.get("top").and_then(Value::as_str).unwrap_or("splice");
        let z_top = if top == "splice" { h_col + lap_use } else { h_col - cv };
        let leg_v = if top == "hook" { hook_leg_out(&lb) - lb.db / 2.0 } else { 0.0 };
        let runs: Vec<Value> = pos
            .iter()
            .enumerate()
            .map(|(bi, _)| {
                crate::rc::laps::plan_run(&json!({
                    "x0": 0.0, "x1": z_top, "stock": stock, "lapL": lap_use, "h0": 0.0, "h1": leg_v,
                    "plan": &lp, "index": bi as f64, "n": pos.len() as f64, "role": "all"
                }))
            })
            .collect();
        for r in &runs {
            note_issues(&mut lap_issues, &issues_of(r), "long");
        }
        let k_max = runs.iter().map(|r| pieces_of(r).len()).max().unwrap_or(0);
        let lap_kind = if compression { "compression" } else { "tension" };
        let long_bar = el["long"]["bar"].as_str().unwrap_or("").to_string();
        for k in 0..k_max {
            for (bi, &[x, y]) in pos.iter().enumerate() {
                let pcs = runs.get(bi).map(pieces_of).unwrap_or_default();
                let Some(pc) = pcs.get(k) else { continue };
                let inward = norm3([-(if x == 0.0 { 1e-9 } else { x }), -(if y == 0.0 { 1e-9 } else { y }), 0.0]);
                let (dx, dy) = if side_by_side && (k % 2) == 1 { (inward[0] * lb.db, inward[1] * lb.db) } else { (0.0, 0.0) };
                let (ps, pe) = (fv(pc, "s"), fv(pc, "e"));
                let last = pc.get("last").and_then(Value::as_bool) == Some(true);
                let hk = top == "hook" && last;
                let mut pts: Vec<[f64; 3]> = vec![p3(x + dx, y + dy, ps)];
                if hk {
                    let ztop = pe - lb.db / 2.0;
                    let dir = if x.abs() >= y.abs() { [-crate::js::sign(x), 0.0] } else { [0.0, -crate::js::sign(y)] };
                    pts.push(p3(x + dx, y + dy, ztop));
                    pts.push(p3(x + dx + dir[0] * leg_v, y + dy + dir[1] * leg_v, ztop));
                } else {
                    pts.push(p3(x + dx, y + dy, pe));
                }
                c.add("long", &lb, if hk { "L" } else { "S" }, &pts, rc_b, Some(("piece", json!(k))));
            }
        }
        let base = lap_base("long", &long_bar, &lap_req, lap_use, !(lap_el > 0.0), lap_kind, Some(share));
        for (bi, &[x, y]) in pos.iter().enumerate() {
            for cz in runs.get(bi).map(centres_of).unwrap_or_default() {
                note_lap(&mut laps, &base, cz);
                if !side_by_side {
                    let side = if x.abs() >= y.abs() { ey } else { ex };
                    marks.extend(crate::rc::laps::lap_marks(
                        &draw,
                        p3(x, y, cz - lap_use / 2.0),
                        p3(x, y, cz + lap_use / 2.0),
                        side,
                        1.5 * lb.db,
                    ));
                }
            }
        }
        if top == "splice" {
            let mut o =
                lap_base("long", &long_bar, &lap_req, lap_use, !(lap_el > 0.0), lap_kind, None).as_object().cloned().unwrap_or_default();
            o.insert("at".into(), json!(r1x(h_col + lap_use / 2.0)));
            o.insert("above".into(), json!(true));
            laps.push(Value::Object(o));
        }
        let rc_s = crate::rc::bars::bend(&tb, "tie").rc;
        let tail = crate::rc::bars::hook_tail(&tb, fv(&el["ties"], "hook"), code, "tie");
        let first = fv(&el["ties"], "first");
        let rules = json!({ "ends": el["ties"]["ends"].get("rule").cloned().unwrap_or(Value::Null), "mid": el["ties"].get("rule").cloned().unwrap_or(Value::Null) });
        let (ends_len, ends_s) = (fv(&el["ties"]["ends"], "len"), fv(&el["ties"]["ends"], "s"));
        let zs = stations(first, h_col - first, ends_len, ends_s, fv(&el["ties"], "s"), Some(&rules), tb.db, Some(&mut set_issues));
        let tail_total = tail.value + rc_s * (hook_deg(fv(&el["ties"], "hook")) * std::f64::consts::PI / 180.0).tan();
        for &z in &zs {
            let pts =
                crate::rc::bars::closed_tie(p3(0.0, 0.0, z), ez, ex, ey, w - 2.0 * cv - tb.db, d - 2.0 * cv - tb.db, tail_total, tb.db);
            c.add("tie", &tb, "T", &pts, rc_s, None);
        }
        info.insert("stations".into(), json!(zs));
        info.insert("setIssues".into(), Value::Array(set_issues.clone()));
        info.insert("trueS".into(), true_spacing(&zs, first, h_col - first, ends_len));
        info.insert("positions".into(), pos.iter().map(|p| json!([p[0], p[1]])).collect::<Vec<Value>>().into());
        info.insert("clear".into(), json!(min(clear_w, clear_d)));
        info.insert("lap".into(), json!({ "req": lap_req, "use": lap_use }));
        info.insert("tail".into(), json!({ "value": tail.value, "clause": tail.clause }));
    } else {
        let mut wctx = PanelW { lp: &lp, side_by_side, marks: &mut marks, lap_issues: &mut lap_issues, set_issues: &mut set_issues };
        panel_bars(el, s, &mut c, &mut laps, &mut info, &mut wctx, aci, stock);
        let si = set_issues.clone();
        info.insert("setIssues".into(), Value::Array(si));
    }
    json!({ "groups": c.list, "laps": laps, "anchors": anchors, "body": body, "info": info, "marks": marks, "lapIssues": lap_issues })
}

struct PanelW<'a> {
    lp: &'a Value,
    side_by_side: bool,
    marks: &'a mut Vec<Value>,
    lap_issues: &'a mut Vec<Value>,
    set_issues: &'a mut Vec<Value>,
}

fn role_of_layer(face: f64, dir: &str, wall: bool) -> String {
    if wall {
        format!("{}{}", if face == 1.0 { "f2-" } else { "f1-" }, if dir == "u" { "h" } else { "v" })
    } else {
        format!("{}{}", if face == 1.0 { "top-" } else { "bot-" }, dir)
    }
}

/// `matLayout(w, spec, db, issues, role)`: a mat's bars over a width by the spec's rule; a refused rule falls back to
/// the typed spacing and is noted in the issues list.
fn mat_layout(w: f64, spec: &Value, db: f64, issues: &mut Vec<Value>, role: &str) -> Value {
    let fallback = || -> Value {
        let l = layout(w, fv(spec, "s"));
        let n = fv(&l, "n");
        let sp = fv(&l, "spacing");
        let count = usize::try_from(cc_civil::js::i64_of(n).unwrap_or(0)).unwrap_or(0);
        let pos: Vec<Value> = (0..count).map(|i| json!((i as f64) * sp)).collect();
        json!({ "n": n, "spacing": sp, "pos": pos })
    };
    let Some(rule) = spec.get("rule").filter(|r| crate::js::truthy(Some(r))) else { return fallback() };
    let r = crate::rc::setout::set_out(Some(rule), w, fv(spec, "s"), db, 2.0);
    if r.get("ok").and_then(Value::as_bool) == Some(true) {
        return r;
    }
    issues.push(json!({ "where": role, "code": r.get("code").cloned().unwrap_or(Value::Null), "vars": r.get("vars").cloned().unwrap_or(json!({})) }));
    fallback()
}

#[allow(clippy::too_many_arguments)]
fn panel_bars(
    el: &Value,
    s: &Value,
    c: &mut Collector,
    laps: &mut Vec<Value>,
    info: &mut Map<String, Value>,
    wctx: &mut PanelW,
    aci: bool,
    stock: f64,
) {
    let f = panel_frame(el);
    let (oo, eu, ev, en) = (arr3(&f["O"]), arr3(&f["eu"]), arr3(&f["ev"]), arr3(&f["en"]));
    let (u_len, v_len, t) = (fv(&f, "U"), fv(&f, "V"), fv(&f, "t"));
    let wall = el.get("kind").and_then(Value::as_str) == Some("wall");
    let cover = fv(el, "cover");
    let ce = if wall { cover } else { max(fv(&el["cover"], "bot"), fv(&el["cover"], "top")) };
    let p3 = |u: f64, v: f64, n: f64| -> [f64; 3] { add3(add3(add3(oo, mul3(eu, u)), mul3(ev, v)), mul3(en, n)) };
    let mut layers: Vec<Value> = Vec::new();
    if wall {
        if el.get("faces").and_then(Value::as_f64) == Some(2.0) {
            layers.push(json!({ "face": 0, "cover": cover, "u": el["u"], "v": el["v"] }));
            layers.push(json!({ "face": 1, "cover": cover, "u": el["u"], "v": el["v"] }));
        } else {
            layers.push(json!({ "face": 0.5, "cover": cover, "u": el["u"], "v": el["v"] }));
        }
    } else {
        layers.push(json!({ "face": 0, "cover": fv(&el["cover"], "bot"), "u": el["bot"]["u"], "v": el["bot"]["v"] }));
        if crate::js::truthy(el["top"].get("on")) {
            layers.push(json!({ "face": 1, "cover": fv(&el["cover"], "top"), "u": el["top"]["u"], "v": el["top"]["v"] }));
        }
    }
    let opens: Vec<[f64; 4]> = f["openings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| {
            let g = |i: usize| o.get(i).and_then(Value::as_f64).unwrap_or(0.0);
            [g(0), g(1), g(2), g(3)]
        })
        .collect();
    let mesh_key = |face: f64| -> &'static str {
        if wall {
            if face == 1.0 { "far" } else { "near" }
        } else if face == 1.0 {
            "top"
        } else {
            "bottom"
        }
    };
    info.insert("layers".into(), json!([]));
    if crate::js::truthy(el.get("mesh")) {
        let repl: Vec<Value> = layers
            .iter()
            .filter(|ly| el["mesh"].get(mesh_key(fv(ly, "face"))).is_some_and(|v| crate::js::truthy(Some(v))))
            .map(|ly| json!(mesh_key(fv(ly, "face"))))
            .collect();
        info.insert("meshReplaces".into(), Value::Array(repl));
        let mut laids: Vec<Value> = Vec::new();
        for key in if wall { ["near", "far"].as_slice() } else { ["bottom", "top"].as_slice() } {
            let l = crate::rc::mesh::lay_mesh(&f, el, key);
            if !l.is_null() {
                laids.push(l);
            }
        }
        let marked = crate::rc::mesh::assign_marks(Value::Array(laids));
        info.insert("mesh".into(), marked);
    }
    let mut info_layers: Vec<Value> = Vec::new();
    for ly in &layers {
        let face = fv(ly, "face");
        let ly_cover = fv(ly, "cover");
        if crate::js::truthy(el.get("mesh")) && el["mesh"].get(mesh_key(face)).is_some_and(|v| crate::js::truthy(Some(v))) {
            continue;
        }
        let (bu_name, bv_name) = (ly["u"]["bar"].as_str().unwrap_or(""), ly["v"]["bar"].as_str().unwrap_or(""));
        let (Some(bu), Some(bv)) = (crate::rc::loose::bar_of(bu_name), crate::rc::loose::bar_of(bv_name)) else { continue };
        let n_of = |outer: bool, db: f64| -> f64 {
            if face == 0.5 {
                t / 2.0 + if outer { -bv.db / 2.0 } else { bu.db / 2.0 }
            } else {
                let d = if outer { ly_cover + db / 2.0 } else { ly_cover + bu.db + db / 2.0 };
                if face == 0.0 { d } else { t - d }
            }
        };
        let top = !wall && face == 1.0 && t - (ly_cover + bu.db) > 300.0;
        let mut dirs = Map::new();
        for (dir, spec) in [("u", ly["u"].clone()), ("v", ly["v"].clone())] {
            let Some(b) = crate::rc::loose::bar_of(spec["bar"].as_str().unwrap_or("")) else { continue };
            let outer = dir == "u";
            let (along, across) = if dir == "u" { (u_len, v_len) } else { (v_len, u_len) };
            let n = n_of(outer, b.db);
            let role = role_of_layer(face, dir, wall);
            let lay = mat_layout(across - 2.0 * ce - b.db, &spec, b.db, wctx.set_issues, &role);
            let lay_n = fv(&lay, "n");
            let lay_sp = fv(&lay, "spacing");
            let lay_pos: Vec<f64> = lay["pos"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
            let clear = lay_sp - b.db;
            let o = code_opts(s, Some(&json!({ "top": top, "cover": ly_cover, "clear": clear, "confined": false, "compression": false })));
            let share = crate::rc::laps::lap_share(wctx.lp, lay_n);
            let mut o_lap = o.clone();
            o_lap["lapPct"] = json!(share);
            let lap_req = with_share(&crate::rc::anchorage::lap(b.db, &o_lap), share, aci);
            let lap_el = fv(el, "lap");
            let lap_use = if lap_el > 0.0 { lap_el } else { crate::rc::anchorage::round_up(fv(&lap_req, "value"), 25.0) };
            let ld = crate::rc::anchorage::develop(b.db, &o);
            let zone_role = if wall {
                "all"
            } else if face == 1.0 {
                "top"
            } else {
                "bot"
            };
            let rc_b = crate::rc::bars::bend(&b, "main").rc;
            let ext_top = if wall && dir == "v" && el.get("top").and_then(Value::as_str) == Some("splice") { lap_use } else { 0.0 };
            let mut cut_n: Vec<(usize, f64)> = Vec::new();
            let bar_name = spec["bar"].as_str().unwrap_or("").to_string();
            let auto_lap = !(lap_el > 0.0);
            let base = lap_base(&role, &bar_name, &lap_req, lap_use, auto_lap, "tension", Some(share));
            {
                let mut segs_for = |q: f64| -> Vec<(f64, f64)> {
                    let mut runs: Vec<(f64, f64)> = vec![(ce, along - ce + ext_top)];
                    for (i, op) in opens.iter().enumerate() {
                        let (a0, b0, a1, b1) = if dir == "u" { (op[0], op[1], op[2], op[3]) } else { (op[1], op[0], op[3], op[2]) };
                        let m = ly_cover + b.db / 2.0;
                        if q <= b0 - m || q >= b1 + m {
                            continue;
                        }
                        if let Some(e) = cut_n.iter_mut().find(|(idx, _)| *idx == i) {
                            e.1 += 1.0;
                        } else {
                            cut_n.push((i, 1.0));
                        }
                        let mut next: Vec<(f64, f64)> = Vec::new();
                        for (s0, e0) in runs {
                            if e0 <= a0 - ly_cover || s0 >= a1 + ly_cover {
                                next.push((s0, e0));
                                continue;
                            }
                            if a0 - ly_cover - s0 > 100.0 {
                                next.push((s0, a0 - ly_cover));
                            }
                            if e0 - (a1 + ly_cover) > 100.0 {
                                next.push((a1 + ly_cover, e0));
                            }
                        }
                        runs = next;
                    }
                    runs
                };
                let count = usize::try_from(cc_civil::js::i64_of(lay_n).unwrap_or(0)).unwrap_or(0);
                for i in 0..count {
                    let q = ce + b.db / 2.0 + lay_pos.get(i).copied().unwrap_or(0.0);
                    for (s0, e0) in segs_for(q) {
                        let run = crate::rc::laps::plan_run(&json!({
                            "x0": s0, "x1": e0, "stock": stock, "lapL": lap_use, "h0": 0.0, "h1": 0.0,
                            "plan": wctx.lp, "index": i as f64, "n": lay_n, "role": zone_role
                        }));
                        note_issues(wctx.lap_issues, &issues_of(&run), &role);
                        for (k, pc) in pieces_of(&run).iter().enumerate() {
                            let qq = q + if wctx.side_by_side && (k % 2) == 1 { b.db } else { 0.0 };
                            let (ps, pe) = (fv(pc, "s"), fv(pc, "e"));
                            let pts = if dir == "u" { vec![p3(ps, qq, n), p3(pe, qq, n)] } else { vec![p3(qq, ps, n), p3(qq, pe, n)] };
                            c.add(&role, &b, "S", &pts, rc_b, Some(("piece", json!(k))));
                        }
                        let draw = wctx.lp.get("draw").and_then(Value::as_str).unwrap_or("none").to_string();
                        for cx in centres_of(&run) {
                            note_lap(laps, &base, cx);
                            if !wctx.side_by_side {
                                let (a0, a1) = if dir == "u" {
                                    (p3(cx - lap_use / 2.0, q, n), p3(cx + lap_use / 2.0, q, n))
                                } else {
                                    (p3(q, cx - lap_use / 2.0, n), p3(q, cx + lap_use / 2.0, n))
                                };
                                let lm = crate::rc::laps::lap_marks(&draw, a0, a1, if dir == "u" { ev } else { eu }, 1.5 * b.db);
                                wctx.marks.extend(lm);
                            }
                        }
                    }
                }
            }
            if ext_top != 0.0 {
                let mut o =
                    lap_base(&role, &bar_name, &lap_req, lap_use, auto_lap, "tension", None).as_object().cloned().unwrap_or_default();
                o.insert("at".into(), json!(r1x(v_len + lap_use / 2.0)));
                o.insert("above".into(), json!(true));
                laps.push(Value::Object(o));
            }
            let mut trims: Vec<Value> = Vec::new();
            if let Some(tb) = crate::rc::loose::bar_of(el["trim"]["bar"].as_str().unwrap_or("")) {
                let ld_t = crate::rc::anchorage::develop(
                    tb.db,
                    &code_opts(s, Some(&json!({ "top": top, "cover": ly_cover, "clear": max(25.0, tb.db), "confined": false }))),
                );
                let ld_v = fv(&ld_t, "value");
                for (i, k) in cut_n.iter().copied() {
                    let op = opens.get(i).copied().unwrap_or([0.0; 4]);
                    let (a0, b0, a1, b1) = if dir == "u" { (op[0], op[1], op[2], op[3]) } else { (op[1], op[0], op[3], op[2]) };
                    let nt = max(1.0, (k * b.area / 2.0 / tb.area - 1e-9).ceil());
                    let step = tb.db + max(25.4, tb.db);
                    let s0 = max(ce, a0 - crate::rc::anchorage::round_up(ld_v, 25.0));
                    let e0 = min(along - ce, a1 + crate::rc::anchorage::round_up(ld_v, 25.0));
                    let nt_count = usize::try_from(cc_civil::js::i64_of(nt).unwrap_or(0)).unwrap_or(0);
                    for side in [-1.0f64, 1.0] {
                        for j in 0..nt_count {
                            let q = if side < 0.0 {
                                b0 - ly_cover - tb.db / 2.0 - (j as f64) * step
                            } else {
                                b1 + ly_cover + tb.db / 2.0 + (j as f64) * step
                            };
                            if q < ce || q > across - ce {
                                continue;
                            }
                            let pts = if dir == "u" { vec![p3(s0, q, n), p3(e0, q, n)] } else { vec![p3(q, s0, n), p3(q, e0, n)] };
                            c.add(&format!("trim-{dir}"), &tb, "S", &pts, crate::rc::bars::bend(&tb, "main").rc, None);
                        }
                    }
                    trims.push(json!({ "opening": i, "cut": k, "each": nt, "bar": el["trim"]["bar"], "ld": ld_v, "clause": ld_t["clause"], "areaCut": k * b.area, "areaEach": nt * tb.area }));
                }
            }
            dirs.insert(
                dir.to_string(),
                json!({
                    "bar": spec["bar"], "s": spec["s"], "rule": spec.get("rule").filter(|r| crate::js::truthy(Some(r))).cloned().unwrap_or(Value::Null),
                    "n": lay_n, "spacing": lay_sp, "clear": clear, "nPos": n, "ld": ld["value"],
                    "lap": { "req": lap_req, "use": lap_use }, "trims": trims
                }),
            );
        }
        info_layers.push(json!({ "face": face, "dirs": Value::Object(dirs) }));
    }
    info.insert("layers".into(), Value::Array(info_layers));
    // U-bars round a slab's free edges, at a wall's two ends
    let edge_on = if wall { crate::js::truthy(el["ends"].get("on")) } else { crate::js::truthy(el["edges"].get("on")) };
    if edge_on {
        let eb_name = if wall { el["ends"]["bar"].as_str().unwrap_or("") } else { el["edges"]["bar"].as_str().unwrap_or("") };
        let es = if wall { fv(&el["v"], "s") } else { fv(&el["edges"], "s") };
        let cover_e = if wall { cover } else { min(fv(&el["cover"], "bot"), fv(&el["cover"], "top")) };
        if let Some(eb) = crate::rc::loose::bar_of(eb_name) {
            let mut o_e = code_opts(s, Some(&json!({ "cover": cover_e, "clear": es - eb.db, "confined": false })));
            o_e["lapPct"] = json!(100);
            let lap_e = crate::rc::anchorage::lap(eb.db, &o_e);
            let leg = crate::rc::anchorage::round_up(fv(&lap_e, "value"), 25.0);
            let mid = t - 2.0 * cover_e;
            let rc_e = crate::rc::bars::bend(&eb, "main").rc;
            let edges: &[&str] = if wall { &["u0", "u1"] } else { &["u0", "u1", "v0", "v1"] };
            for k in edges {
                let along_u = k.starts_with('v');
                let span = if along_u { u_len } else { v_len };
                let lay = layout(span - 2.0 * ce - eb.db, es);
                let lay_n = fv(&lay, "n");
                let lay_sp = fv(&lay, "spacing");
                let count = usize::try_from(cc_civil::js::i64_of(lay_n).unwrap_or(0)).unwrap_or(0);
                for i in 0..count {
                    let q = ce + eb.db / 2.0 + (i as f64) * lay_sp;
                    let side0 = k.ends_with('0');
                    let e0 = if side0 { ce + eb.db / 2.0 } else { (if along_u { v_len } else { u_len }) - ce - eb.db / 2.0 };
                    let inward = if side0 { 1.0 } else { -1.0 };
                    let n0 = cover_e + eb.db / 2.0;
                    let n1 = t - cover_e - eb.db / 2.0;
                    let at = |r: f64, nn: f64| -> [f64; 3] { if along_u { p3(q, r, nn) } else { p3(r, q, nn) } };
                    let tip = e0 + inward * (leg - eb.db / 2.0);
                    let pts = vec![at(tip, n0), at(e0, n0), at(e0, n1), at(tip, n1)];
                    c.add("edge", &eb, "U", &pts, rc_e, None);
                }
            }
            info.insert("edge".into(), json!({ "bar": eb_name, "leg": leg, "mid": mid, "lap": lap_e }));
        }
    }
    info.insert("frame".into(), f);
}

// ---- checkElement / startersBelow: the element's checks ----

fn num_or_null(v: f64) -> Value {
    if v.is_finite() { json!(r1x(v)) } else { Value::Null }
}

fn mkc(id: &str, code: &str, clause: &str, demand: f64, capacity: f64, op: &str, unit: &str, vars: Value) -> Value {
    let ok = if op == "<=" { demand <= capacity + 1e-6 } else { demand >= capacity - 1e-6 };
    json!({
        "id": id, "code": code, "clause": clause, "status": if ok { "ok" } else { "fail" }, "severity": "warning",
        "req": { "op": op, "value": num_or_null(capacity), "unit": unit },
        "found": { "value": num_or_null(demand), "unit": unit },
        "vars": vars
    })
}

fn bnote(id: &str, code: &str, clause: &str, vars: Value) -> Value {
    json!({ "id": id, "code": code, "clause": clause, "status": "note", "severity": "note", "vars": vars })
}

/// A bar of the table or a custom `Ø<d>` size; the table's first bar when a cleaned element names an unknown one.
fn bof(name: &str) -> crate::rebar::Bar {
    crate::rc::loose::bar_of(name).unwrap_or_else(|| crate::rebar::bars().first().cloned().unwrap_or_else(|| crate::rebar::Bar::default()))
}

/// What laps a column's bars at its base: the starters of a footing of the model under it, or the column below spliced up.
pub fn starters_below(el: &Value, ctx: &Ctx) -> Value {
    let z0 = fv(el, "z0");
    for f in ctx.footings {
        let starters = &f["starters"];
        if !crate::js::truthy(starters.get("on")) || (fv(f, "top") - z0).abs() > 1.0 {
            continue;
        }
        let r = {
            let rot = f.get("rotation").and_then(Value::as_f64).unwrap_or(0.0);
            (if rot == 0.0 || rot.is_nan() { 0.0 } else { rot }) * std::f64::consts::PI / 180.0
        };
        let (dx, dy) = (fv(el, "x") - fv(f, "x"), fv(el, "y") - fv(f, "y"));
        let lx = cos(r) * dx + sin(r) * dy;
        let ly = -sin(r) * dx + cos(r) * dy;
        if lx.abs() <= fv(f, "L") / 2.0 && ly.abs() <= fv(f, "B") / 2.0 {
            return json!({ "from": "footing", "id": f.get("id").cloned().unwrap_or(Value::Null), "bar": starters["bar"], "provided": starters["projection"] });
        }
    }
    let compression = ctx.settings.get("colLap").and_then(Value::as_str) == Some("compression");
    for c in ctx.elements {
        if c.get("kind").and_then(Value::as_str) != Some("column")
            || std::ptr::eq(c, el)
            || c.get("top").and_then(Value::as_str) != Some("splice")
            || (fv(c, "z1") - z0).abs() > 1.0
            || crate::js::hypot(fv(c, "x") - fv(el, "x"), fv(c, "y") - fv(el, "y")) > min(fv(el, "w"), fv(el, "d")) / 2.0
        {
            continue;
        }
        let bar_name = c["long"]["bar"].as_str().unwrap_or("");
        let lap_el = fv(c, "lap");
        let lap_use = if lap_el > 0.0 {
            lap_el
        } else {
            let mut o = code_opts(
                ctx.settings,
                Some(&json!({ "cover": fv(c, "cover"), "clear": 50.0, "confined": true, "compression": compression })),
            );
            o["lapPct"] = json!(100);
            crate::rc::anchorage::round_up(fv(&crate::rc::anchorage::lap(bof(bar_name).db, &o), "value"), 25.0)
        };
        return json!({ "from": "column", "id": c.get("id").cloned().unwrap_or(Value::Null), "bar": c["long"]["bar"], "provided": lap_use });
    }
    Value::Null
}

/// `checkElement(el, res, ctx)`: cover, spacing, steel, laps and anchorage of an element, as the check list the app words.
pub fn check_element(el: &Value, res: &Value, ctx: &Ctx) -> Vec<Value> {
    let s = ctx.settings;
    let aci = s.get("code").and_then(Value::as_str).unwrap_or("aci") != "ec2";
    let exposure = s.get("exposure").and_then(Value::as_str).unwrap_or("interior");
    let mut out: Vec<Value> = Vec::new();
    if el.get("bars").and_then(Value::as_str) == Some("imported") {
        return vec![bnote("imported", "imported", "", json!({}))];
    }
    let cl = |a: &str, e: &str| -> String { if aci { format!("{ACI} {a}") } else { format!("{EC2} {e}") } };
    let aci_clause = format!("{ACI} Table 20.5.1.3.1");
    let ec2_clause = format!("{EC2} 4.4.1.2 Table 4.2");
    let info = res.get("info").cloned().unwrap_or(json!({}));
    let kind = el.get("kind").and_then(Value::as_str).unwrap_or("");
    // laps and anchorage, every code
    for (i, l) in res.get("laps").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let role = l["role"].as_str().unwrap_or("");
        let id = format!("lap:{role}:{i}");
        if crate::js::truthy(l.get("noLap")) && aci {
            out.push(json!({ "id": format!("{id}:size"), "code": "lap-size", "clause": format!("{ACI} 25.5.1.1"), "status": "fail", "severity": "error", "vars": { "bar": l["bar"], "role": role } }));
        }
        out.push(mkc(
            &id,
            "lap",
            l["clause"].as_str().unwrap_or(""),
            fv(l, "provided"),
            fv(l, "req"),
            ">=",
            "mm",
            json!({ "role": role, "bar": l["bar"], "at": l["at"], "kind": l["kind"], "auto": if crate::js::truthy(l.get("auto")) { 1 } else { 0 } }),
        ));
    }
    for (i, q) in info.get("setIssues").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let wh = q["where"].as_str().unwrap_or("");
        let mut vars = Map::new();
        vars.insert("role".into(), json!(""));
        vars.insert("zone".into(), json!(""));
        if wh == "ends" || wh == "middle" {
            vars.insert("zone".into(), json!(wh));
        } else {
            vars.insert("role".into(), json!(wh));
        }
        if let Some(o) = q.get("vars").and_then(Value::as_object) {
            for (k, v) in o {
                vars.insert(k.clone(), v.clone());
            }
        }
        out.push(json!({ "id": format!("setout:{wh}:{i}"), "code": format!("setout-{}", q["code"].as_str().unwrap_or("")), "clause": "", "status": "fail", "severity": "warning", "vars": Value::Object(vars) }));
    }
    for (i, q) in res.get("lapIssues").and_then(Value::as_array).into_iter().flatten().enumerate() {
        out.push(json!({
            "id": format!("lapplan:{}:{}:{}", q["code"].as_str().unwrap_or(""), q["role"].as_str().unwrap_or(""), i), "code": q["code"], "clause": "", "status": "fail", "severity": "warning",
            "vars": { "role": q["role"], "at": q["at"], "zfrom": q["from"], "zto": q["to"], "len": q["len"], "stock": q["stock"] }
        }));
    }
    for a in res.get("anchors").and_then(Value::as_array).into_iter().flatten() {
        let id = format!("anchor:{}:{}", a["role"].as_str().unwrap_or(""), a["end"]);
        if a["provided"].is_null() {
            out.push(bnote(
                &id,
                "anchor-unknown",
                a["clause"].as_str().unwrap_or(""),
                json!({ "role": a["role"], "end": a["end"], "need": num_or_null(fv(a, "req")) }),
            ));
        } else {
            let code = if crate::js::truthy(a.get("hooked")) { "anchor-hook" } else { "anchor" };
            out.push(mkc(
                &id,
                code,
                a["clause"].as_str().unwrap_or(""),
                fv(a, "provided"),
                fv(a, "req"),
                ">=",
                "mm",
                json!({ "role": a["role"], "end": a["end"], "bar": a["bar"] }),
            ));
        }
        if crate::js::truthy(a.get("legShort")) {
            out.push(json!({ "id": format!("{id}:leg"), "code": "hook-room", "clause": format!("{ACI} Table 25.3.1"), "status": "fail", "severity": "warning", "vars": { "role": a["role"], "bar": a["bar"] } }));
        }
    }
    let n1 = |v: f64| if v.is_finite() { v } else { f64::NAN };
    if kind == "beam" {
        let st = bof(el["stir"]["bar"].as_str().unwrap_or(""));
        let d = fv(&info, "d");
        let db_main = max(bof(el["bot"]["bar"].as_str().unwrap_or("")).db, bof(el["top"]["bar"].as_str().unwrap_or("")).db);
        if aci {
            out.push(mkc(
                "cover",
                "cover",
                &aci_clause,
                fv(el, "cover"),
                aci_cover("beam", exposure, db_main),
                ">=",
                "mm",
                json!({ "exposure": exposure }),
            ));
        } else {
            out.push(mkc("cover", "cover-bond", &ec2_clause, fv(el, "cover"), st.db, ">=", "mm", json!({})));
            out.push(mkc("cover-main", "cover-bond", &ec2_clause, fv(el, "cover") + st.db, db_main, ">=", "mm", json!({})));
        }
        for role in ["bot", "top"] {
            let b = bof(el[role]["bar"].as_str().unwrap_or(""));
            let mn = if aci { max(25.0, b.db) } else { max(20.0, b.db) };
            out.push(mkc(
                &format!("clear:{role}"),
                "clear",
                &cl("25.2.1", "8.2 (2)"),
                fv(&info[role], "clear"),
                mn,
                ">=",
                "mm",
                json!({ "role": role, "bar": el[role]["bar"] }),
            ));
        }
        let smax = if aci { min(d / 2.0, 600.0) } else { 0.75 * d };
        let stir_mid = if crate::js::truthy(el["stir"].get("rule")) {
            crate::js::or(fv(&info["trueS"], "mid"), fv(&el["stir"], "s"))
        } else {
            fv(&el["stir"], "s")
        };
        out.push(mkc("stir-s", "stir-s", &cl("9.7.6.2.2", "9.2.2 (6) (9.6N)"), stir_mid, smax, "<=", "mm", json!({ "zone": "middle" })));
        let stir_end = if crate::js::truthy(el["stir"]["ends"].get("rule")) {
            crate::js::or(fv(&info["trueS"], "ends"), fv(&el["stir"]["ends"], "s"))
        } else {
            fv(&el["stir"]["ends"], "s")
        };
        out.push(mkc("stir-s-end", "stir-s", &cl("9.7.6.2.2", "9.2.2 (6) (9.6N)"), stir_end, smax, "<=", "mm", json!({ "zone": "ends" })));
        let as_bot = fv(&el["bot"], "n") * bof(el["bot"]["bar"].as_str().unwrap_or("")).area;
        let (fc, fy) = (fv(s, "fc"), fv(s, "fy"));
        let as_min = if aci {
            max(0.25 * fc.sqrt() / fy, 1.4 / fy) * fv(el, "w") * d
        } else {
            max(0.26 * crate::rc::anchorage::fctm(fc) / fy, 0.0013) * fv(el, "w") * d
        };
        out.push(mkc("as-min", "as-min", &cl("9.6.1.2", "9.2.1.1 (1) (9.1N)"), as_bot, as_min, ">=", "mm²", json!({ "role": "bot" })));
        if !aci {
            let tot = as_bot + fv(&el["top"], "n") * bof(el["top"]["bar"].as_str().unwrap_or("")).area;
            out.push(mkc("as-max", "as-max", &format!("{EC2} 9.2.1.1 (3)"), tot, 0.04 * fv(el, "w") * fv(el, "h"), "<=", "mm²", json!({})));
        }
        if aci && fv(el, "h") > 900.0 && fv(&el["skin"], "n") == 0.0 {
            out.push(json!({ "id": "skin", "code": "skin", "clause": format!("{ACI} 9.7.2.3"), "status": "fail", "severity": "warning", "vars": { "h": el["h"] } }));
        }
        out.push(bnote(
            "ties-hooks",
            "tail",
            info["tail"]["clause"].as_str().unwrap_or(""),
            json!({ "tail": num_or_null(fv(&info["tail"], "value")), "hook": el["stir"]["hook"] }),
        ));
    } else if kind == "column" {
        let lb = bof(el["long"]["bar"].as_str().unwrap_or(""));
        let tb = bof(el["ties"]["bar"].as_str().unwrap_or(""));
        let n = n1(info["positions"].as_array().map_or(0, Vec::len) as f64);
        let ag = fv(el, "w") * fv(el, "d");
        let ast = n * lb.area;
        if aci {
            out.push(mkc(
                "cover",
                "cover",
                &aci_clause,
                fv(el, "cover"),
                aci_cover("column", exposure, lb.db),
                ">=",
                "mm",
                json!({ "exposure": exposure }),
            ));
        } else {
            out.push(mkc("cover-main", "cover-bond", &ec2_clause, fv(el, "cover") + tb.db, lb.db, ">=", "mm", json!({})));
        }
        if aci {
            out.push(mkc("rho-min", "rho-min", &format!("{ACI} 10.6.1.1"), ast / ag * 100.0, 1.0, ">=", "pct", json!({})));
            out.push(mkc("rho-max", "rho-max", &format!("{ACI} 10.6.1.1"), ast / ag * 100.0, 8.0, "<=", "pct", json!({})));
            out.push(mkc("nbars", "nbars", &format!("{ACI} 10.7.3.1"), n, 4.0, ">=", "bars", json!({})));
            out.push(mkc(
                "clear",
                "clear",
                &format!("{ACI} 25.2.3"),
                fv(&info, "clear"),
                max(40.0, 1.5 * lb.db),
                ">=",
                "mm",
                json!({ "role": "long", "bar": el["long"]["bar"] }),
            ));
            let smax = min(min(16.0 * lb.db, 48.0 * tb.db), min(fv(el, "w"), fv(el, "d")));
            let tie_mid = if crate::js::truthy(el["ties"].get("rule")) {
                crate::js::or(fv(&info["trueS"], "mid"), fv(&el["ties"], "s"))
            } else {
                fv(&el["ties"], "s")
            };
            out.push(mkc("tie-s", "tie-s", &format!("{ACI} 25.7.2.1"), tie_mid, smax, "<=", "mm", json!({ "zone": "middle" })));
            let tie_end = if crate::js::truthy(el["ties"]["ends"].get("rule")) {
                crate::js::or(fv(&info["trueS"], "ends"), fv(&el["ties"]["ends"], "s"))
            } else {
                fv(&el["ties"]["ends"], "s")
            };
            out.push(mkc("tie-s-end", "tie-s", &format!("{ACI} 25.7.2.1"), tie_end, smax, "<=", "mm", json!({ "zone": "ends" })));
            out.push(mkc(
                "tie-size",
                "tie-size",
                &format!("{ACI} 25.7.2.2"),
                tb.db,
                if lb.db <= 32.3 + 1e-6 { 9.5 } else { 12.7 },
                ">=",
                "mm",
                json!({ "bar": el["ties"]["bar"] }),
            ));
            let span = |nf: f64, half: f64| -> f64 {
                if nf > 3.0 {
                    f64::INFINITY
                } else if nf == 3.0 {
                    half - lb.db
                } else {
                    0.0
                }
            };
            let c_w = fv(el, "w") / 2.0 - fv(el, "cover") - tb.db - lb.db / 2.0;
            let c_d = fv(el, "d") / 2.0 - fv(el, "cover") - tb.db - lb.db / 2.0;
            let worst = max(span(fv(&el["long"], "nw"), c_w), span(fv(&el["long"], "nd"), c_d));
            if worst > 150.0 {
                out.push(json!({
                    "id": "crossties", "code": "crossties", "clause": format!("{ACI} 25.7.2.3"), "status": "fail", "severity": "warning",
                    "req": { "op": "<=", "value": 150, "unit": "mm" }, "found": { "value": num_or_null(worst), "unit": "mm" }, "vars": {}
                }));
            }
        } else {
            out.push(mkc("rho-min", "as-min", &format!("{EC2} 9.5.2 (2)"), ast, 0.002 * ag, ">=", "mm²", json!({ "ned": 1 })));
            out.push(mkc("rho-max", "as-max", &format!("{EC2} 9.5.2 (3)"), ast, 0.04 * ag, "<=", "mm²", json!({})));
            out.push(mkc("bar-min", "bar-min", &format!("{EC2} 9.5.2 (1)"), lb.db, 8.0, ">=", "mm", json!({})));
            out.push(mkc("nbars", "nbars", &format!("{EC2} 9.5.2 (4)"), n, 4.0, ">=", "bars", json!({})));
            out.push(mkc(
                "clear",
                "clear",
                &format!("{EC2} 8.2 (2)"),
                fv(&info, "clear"),
                max(20.0, lb.db),
                ">=",
                "mm",
                json!({ "role": "long", "bar": el["long"]["bar"] }),
            ));
            let smax = min(min(20.0 * lb.db, min(fv(el, "w"), fv(el, "d"))), 400.0);
            let tie_mid = if crate::js::truthy(el["ties"].get("rule")) {
                crate::js::or(fv(&info["trueS"], "mid"), fv(&el["ties"], "s"))
            } else {
                fv(&el["ties"], "s")
            };
            out.push(mkc("tie-s", "tie-s", &format!("{EC2} 9.5.3 (3)"), tie_mid, smax, "<=", "mm", json!({ "zone": "middle" })));
            let tie_end = if crate::js::truthy(el["ties"]["ends"].get("rule")) {
                crate::js::or(fv(&info["trueS"], "ends"), fv(&el["ties"]["ends"], "s"))
            } else {
                fv(&el["ties"]["ends"], "s")
            };
            out.push(mkc("tie-s-end", "tie-s", &format!("{EC2} 9.5.3 (4)"), tie_end, 0.6 * smax, "<=", "mm", json!({ "zone": "ends" })));
            out.push(mkc(
                "tie-zone",
                "tie-zone",
                &format!("{EC2} 9.5.3 (4)"),
                fv(&el["ties"]["ends"], "len"),
                max(fv(el, "w"), fv(el, "d")),
                ">=",
                "mm",
                json!({}),
            ));
            out.push(mkc(
                "tie-size",
                "tie-size",
                &format!("{EC2} 9.5.3 (1)"),
                tb.db,
                max(6.0, lb.db / 4.0),
                ">=",
                "mm",
                json!({ "bar": el["ties"]["bar"] }),
            ));
        }
        let below = starters_below(el, ctx);
        if below.is_null() {
            out.push(bnote("lap-base", "lap-base-none", "", json!({})));
        } else {
            let sb = bof(below["bar"].as_str().unwrap_or(""));
            let compression = s.get("colLap").and_then(Value::as_str) == Some("compression");
            let mut o = code_opts(
                s,
                Some(
                    &json!({ "cover": fv(el, "cover") + tb.db, "clear": fv(&info, "clear"), "confined": true, "compression": compression }),
                ),
            );
            o["lapPct"] = json!(100);
            let req = crate::rc::anchorage::lap(sb.db, &o);
            out.push(mkc(
                "lap-base",
                "lap-base",
                req["clause"].as_str().unwrap_or(""),
                fv(&below, "provided"),
                fv(&req, "value"),
                ">=",
                "mm",
                json!({ "from": below["from"], "id": below["id"], "bar": below["bar"] }),
            ));
        }
    } else {
        let wall = kind == "wall";
        let t = fv(el, "t");
        let layers = info["layers"].as_array().cloned().unwrap_or_default();
        for l in &layers {
            let face = fv(l, "face");
            for dir in ["u", "v"] {
                let dd = l["dirs"][dir].clone();
                let b = bof(dd["bar"].as_str().unwrap_or(""));
                let tag = format!(
                    "{}-{dir}",
                    if wall {
                        if face == 1.0 { "f2" } else { "f1" }
                    } else if face == 1.0 {
                        "top"
                    } else {
                        "bot"
                    }
                );
                let cover = if wall {
                    fv(el, "cover")
                } else if face == 1.0 {
                    fv(&el["cover"], "top")
                } else {
                    fv(&el["cover"], "bot")
                };
                if dir == "u" {
                    if aci {
                        out.push(mkc(
                            &format!("cover:{tag}"),
                            "cover",
                            &aci_clause,
                            cover,
                            aci_cover(kind, exposure, b.db),
                            ">=",
                            "mm",
                            json!({ "exposure": exposure, "layer": tag }),
                        ));
                    } else {
                        out.push(mkc(&format!("cover:{tag}"), "cover-bond", &ec2_clause, cover, b.db, ">=", "mm", json!({ "layer": tag })));
                    }
                }
                out.push(mkc(
                    &format!("clear:{tag}"),
                    "clear",
                    &cl("25.2.1", "8.2 (2)"),
                    fv(&dd, "clear"),
                    if aci { max(25.0, b.db) } else { max(20.0, b.db) },
                    ">=",
                    "mm",
                    json!({ "role": tag, "bar": dd["bar"] }),
                ));
                let (smax, clause): (f64, String) = if !wall {
                    if aci {
                        (min(3.0 * t, 450.0), format!("{ACI} 7.7.2.3"))
                    } else if dir == "u" {
                        (min(3.0 * t, 400.0), format!("{EC2} 9.3.1.1 (3)"))
                    } else {
                        (min(3.5 * t, 450.0), format!("{EC2} 9.3.1.1 (3)"))
                    }
                } else if aci {
                    (min(3.0 * t, 450.0), format!("{ACI}{}", if dir == "v" { " 11.7.2.1" } else { " 11.7.3.1" }))
                } else if dir == "v" {
                    (min(3.0 * t, 400.0), format!("{EC2} 9.6.2 (3)"))
                } else {
                    (400.0, format!("{EC2} 9.6.3 (2)"))
                };
                out.push(mkc(&format!("s:{tag}"), "spacing", &clause, fv(&dd, "spacing"), smax, "<=", "mm", json!({ "role": tag })));
                for tr in dd["trims"].as_array().into_iter().flatten() {
                    let opening = fv(tr, "opening");
                    out.push(bnote(&format!("trim:{tag}:{}", opening as i64), "trim", tr["clause"].as_str().unwrap_or(""), json!({ "role": tag, "cut": tr["cut"], "each": tr["each"], "bar": tr["bar"], "ld": num_or_null(fv(tr, "ld")), "n": opening + 1.0 })));
                }
            }
        }
        let mesh_l = info["mesh"].as_array().cloned().unwrap_or_default();
        let frame = panel_frame(el);
        let (fu, fvv) = (fv(&frame, "U"), fv(&frame, "V"));
        for l in &mesh_l {
            let ty = l["type"].clone();
            let d_o = fv(&ty, if ty.get("outer").and_then(Value::as_str) == Some("L") { "dL" } else { "dC" });
            let key = l["key"].as_str().unwrap_or("").to_string();
            let tag = format!("{key}-mesh");
            let req_c = if aci { aci_cover(kind, exposure, d_o) } else { d_o };
            let clause = if aci { aci_clause.clone() } else { ec2_clause.clone() };
            out.push(mkc(
                &format!("cover:{tag}"),
                "mesh-cover",
                &clause,
                fv(l, "cover"),
                req_c,
                ">=",
                "mm",
                json!({ "layer": key, "exposure": exposure }),
            ));
            let pcs = l["pieces"].as_array().cloned().unwrap_or_default();
            if !pcs.is_empty() {
                let mut edge = f64::INFINITY;
                for p in &pcs {
                    let r = p["rect"].as_array().cloned().unwrap_or_default();
                    let g = |i: usize| r.get(i).and_then(Value::as_f64).unwrap_or(0.0);
                    edge = min(edge, min(min(g(0), g(1)), min(fu - g(2), fvv - g(3))));
                }
                out.push(mkc(
                    &format!("edge:{tag}"),
                    "mesh-edge",
                    &clause,
                    edge,
                    req_c,
                    ">=",
                    "mm",
                    json!({ "layer": key, "exposure": exposure }),
                ));
            }
            out.push(bnote(&format!("lap:{tag}"), "mesh-lap", "", json!({ "layer": key, "side": l["lapSide"], "end": l["lapEnd"] })));
            let dr = fv(l, "dropped");
            if dr.is_finite() && dr != 0.0 {
                out.push(json!({ "id": format!("dropped:{tag}"), "code": "mesh-dropped", "clause": "", "status": "fail", "severity": "warning", "vars": { "layer": key, "n": l["dropped"] } }));
            }
            if crate::js::truthy(l.get("tooMany")) {
                out.push(json!({ "id": format!("many:{tag}"), "code": "mesh-many", "clause": "", "status": "fail", "severity": "warning", "vars": { "layer": key } }));
            }
        }
        for k in info["meshReplaces"].as_array().into_iter().flatten() {
            out.push(bnote(&format!("replaces:{}", crate::js::string_of(Some(k))), "mesh-replaces", "", json!({ "layer": k })));
        }
        for d in el.get("meshDropped").and_then(Value::as_array).into_iter().flatten() {
            let layer = d["layer"].as_str().unwrap_or("");
            out.push(json!({ "id": format!("invalid:{layer}"), "code": "mesh-invalid", "clause": "", "status": "fail", "severity": "warning", "vars": { "layer": layer } }));
        }
        let mesh_as = |dir: &str, face: Option<f64>| -> f64 {
            mesh_l
                .iter()
                .filter(|l| face.is_none_or(|f| fv(l, "face") == f))
                .map(|l| {
                    let ty = &l["type"];
                    if dir == "u" {
                        std::f64::consts::PI * fv(ty, "dL").powi(2) / 4.0 * 1000.0 / fv(ty, "pL")
                    } else {
                        std::f64::consts::PI * fv(ty, "dC").powi(2) / 4.0 * 1000.0 / fv(ty, "pC")
                    }
                })
                .sum()
        };
        let (fc, fy) = (fv(s, "fc"), fv(s, "fy"));
        for dir in ["u", "v"] {
            let mut as_v = 0.0f64;
            for l in &layers {
                let dd = &l["dirs"][dir];
                as_v += bof(dd["bar"].as_str().unwrap_or("")).area * 1000.0 / fv(dd, "spacing");
            }
            as_v += mesh_as(dir, None);
            if !wall {
                if aci {
                    let rho = if fy < 420.0 { 0.0020 } else { max(0.0018 * 420.0 / fy, 0.0014) };
                    out.push(mkc(
                        &format!("rho:{dir}"),
                        "rho-min",
                        &format!("{ACI} 24.4.3.2"),
                        as_v / (1000.0 * t) * 100.0,
                        rho * 100.0,
                        ">=",
                        "pct",
                        json!({ "dir": dir }),
                    ));
                } else {
                    let l0 = layers.iter().find(|x| fv(x, "face") == 0.0).map(|x| x["dirs"][dir].clone());
                    let m0 = mesh_l.iter().find(|x| fv(x, "face") == 0.0).cloned();
                    let db0 = match (&l0, &m0) {
                        (Some(l0), _) => bof(l0["bar"].as_str().unwrap_or("")).db,
                        (None, Some(m0)) => {
                            fv(&m0["type"], if m0["type"].get("outer").and_then(Value::as_str) == Some("L") { "dL" } else { "dC" })
                        }
                        _ => 10.0,
                    };
                    let dd = t - fv(&el["cover"], "bot") - db0 / 2.0;
                    let demand = match &l0 {
                        Some(l0) => bof(l0["bar"].as_str().unwrap_or("")).area * 1000.0 / fv(l0, "spacing"),
                        None => mesh_as(dir, Some(0.0)),
                    };
                    out.push(mkc(
                        &format!("rho:{dir}"),
                        "as-min",
                        &format!("{EC2} 9.3.1.1 (1), 9.2.1.1 (9.1N)"),
                        demand,
                        max(0.26 * crate::rc::anchorage::fctm(fc) / fy, 0.0013) * 1000.0 * dd,
                        ">=",
                        "mm²",
                        json!({ "dir": dir }),
                    ));
                }
            } else if aci {
                let db_first = match layers.first() {
                    Some(l0) => bof(l0["dirs"][dir]["bar"].as_str().unwrap_or("")).db,
                    None => mesh_l.iter().map(|x| max(fv(&x["type"], "dL"), fv(&x["type"], "dC"))).fold(f64::NEG_INFINITY, max),
                };
                let small = db_first <= 16.0 + 1e-6 && fy >= 420.0;
                let rho = if dir == "v" {
                    if small { 0.0012 } else { 0.0015 }
                } else if small {
                    0.0020
                } else {
                    0.0025
                };
                out.push(mkc(
                    &format!("rho:{dir}"),
                    "rho-min",
                    &format!("{ACI} 11.6.1"),
                    as_v / (1000.0 * t) * 100.0,
                    rho * 100.0,
                    ">=",
                    "pct",
                    json!({ "dir": dir }),
                ));
            } else if dir == "v" {
                out.push(mkc(
                    "rho:v",
                    "rho-min",
                    &format!("{EC2} 9.6.2 (1)"),
                    as_v / (1000.0 * t) * 100.0,
                    0.2,
                    ">=",
                    "pct",
                    json!({ "dir": dir }),
                ));
            } else {
                let mut av = 0.0f64;
                for l in &layers {
                    let ddv = &l["dirs"]["v"];
                    av += bof(ddv["bar"].as_str().unwrap_or("")).area * 1000.0 / fv(ddv, "spacing");
                }
                av += mesh_as("v", None);
                out.push(mkc(
                    "rho:u",
                    "rho-min",
                    &format!("{EC2} 9.6.3 (1)"),
                    as_v,
                    max(0.25 * av, 0.001 * 1000.0 * t),
                    ">=",
                    "mm²",
                    json!({ "dir": dir }),
                ));
            }
        }
        if wall && aci && t > 250.0 && fv(el, "faces") == 1.0 {
            out.push(json!({ "id": "layers", "code": "layers", "clause": format!("{ACI} 11.7.2.3"), "status": "fail", "severity": "warning", "vars": { "t": el["t"] } }));
        }
        if let Some(edge) = info.get("edge").filter(|e| crate::js::truthy(Some(e))) {
            out.push(bnote(
                "edge",
                "edge",
                edge["lap"]["clause"].as_str().unwrap_or(""),
                json!({ "bar": edge["bar"], "leg": num_or_null(fv(edge, "leg")) }),
            ));
        }
    }
    out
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

    /// numbers compare to 1e-9 (relative): a different maths library (macOS) gives the last digit of a sine or a root differently
    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
                (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0),
                _ => x == y,
            },
            (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
            _ => a == b,
        }
    }
    macro_rules! assert_same {
        ($a:expr, $b:expr) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "left: {a}\n right: {b}");
        }};
        ($a:expr, $b:expr, $($m:tt)+) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "{}\n left: {a}\n right: {b}", format!($($m)+));
        }};
    }

    #[test]
    fn rc_elements_helpers_oracle() {
        // oracle: node on app/rc/elements.js cleanSettings/cleanElement/layout/stations/trueSpacing/pieces/codeOpts/frames/aciCover
        let o: Value = serde_json::from_str(include_str!("../../tests/data/rc_elements_oracle.json")).unwrap_or(Value::Null);
        assert_same!(norm(&settings_defaults()), norm(&o["settingsDefaults"]));
        assert_same!(norm(&defaults()), norm(&o["defaults"]));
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
        assert_same!(norm(&Value::Array(got_s)), norm(&o["settings"]));
        let beam = json!({ "kind": "beam", "name": "B1", "a": [0, 0, 3000], "b": [6000, 0, 3000], "w": 300, "h": 600, "cover": 40, "top": { "bar": "#6", "n": 2 }, "bot": { "bar": "#7", "n": 3 }, "skin": { "bar": "#4", "n": 2 }, "stir": { "bar": "#3", "hook": 90, "s": 250, "ends": { "len": 1200, "s": 125 }, "first": 50, "rule": { "k": "nAt", "n": 5 } }, "ends": { "top": "hook", "bot": "straight" }, "sup": [500, 500], "lap": { "top": 1200, "bot": 0 } });
        let col = json!({ "kind": "column", "name": "C1", "x": 100, "y": 200, "z0": 0, "z1": 3000, "w": 400, "d": 450, "rot": 30, "cover": 40, "long": { "bar": "#8", "nw": 3, "nd": 2 }, "ties": { "bar": "#3", "hook": 135, "s": 300, "ends": { "len": 600, "s": 150 }, "first": 50, "ends": { "rule": { "k": "fixed", "n": 4 } } }, "top": "hook", "lap": 1500 });
        let slab = json!({ "kind": "slab", "name": "S1", "x": 0, "y": 0, "z": 3200, "L": 6000, "B": 4500, "t": 200, "rot": 0, "cover": { "bot": 20, "top": 25 }, "bot": { "u": { "bar": "#4", "s": 200, "rule": { "k": "fixed", "n": 7 } }, "v": { "bar": "#4", "s": 250 } }, "top": { "on": true, "u": { "bar": "#4", "s": 300 }, "v": { "bar": "#5", "s": 300 } }, "edges": { "on": true, "bar": "#4", "s": 400 }, "open": [{ "x": 500, "y": -300, "w": 900, "h": 900 }], "trim": { "bar": "#5" }, "lap": 900, "lapPlan": { "mode": "stagger", "at": [1000, 2000], "free": [{ "s": 3000, "e": 4000 }], "draw": "stack" }, "mesh": { "bottom": [{ "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200 }], "top": [] } });
        let wall = json!({ "kind": "wall", "name": "W1", "a": [0, 0], "b": [8000, 0], "z0": 0, "z1": 3000, "t": 250, "cover": 25, "faces": 2, "u": { "bar": "#4", "s": 300 }, "v": { "bar": "#5", "s": 300 }, "open": [{ "at": 1000, "sill": 900, "w": 1200, "h": 1500 }], "ends": { "on": false, "bar": "#4" }, "top": "splice", "trim": { "bar": "Ø12.5" }, "lap": 0, "mesh": { "near": [{ "name": "M2", "dL": 6, "dC": 6, "pL": 200, "pC": 200 }] } });
        let cb = clean_element(&beam, &has_bar);
        let cc = clean_element(&col, &has_bar);
        let cs = clean_element(&slab, &has_bar);
        let cw = clean_element(&wall, &has_bar);
        assert_same!(norm(&cb), norm(&o["cleaned"]["beam"]));
        assert_same!(norm(&cc), norm(&o["cleaned"]["col"]));
        assert_same!(norm(&cs), norm(&o["cleaned"]["slab"]));
        assert_same!(norm(&cw), norm(&o["cleaned"]["wall"]));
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
        assert_same!(norm(&Value::Array(refusals)), norm(&o["refusals"]));
        // layout
        let lays = vec![layout(300.0, 100.0), layout(1000.0, 300.0), layout(250.0, 400.0), layout(90.0, 1000.0)];
        assert_same!(norm(&Value::Array(lays)), norm(&o["layout"]));
        // stations: plain, short, exact, ruled, short with one rule, refused rules with issues
        let r2 = |v: &[f64]| Value::Array(v.iter().map(|x| json!(round(x * 100.0) / 100.0)).collect());
        assert_same!(norm(&r2(&stations(0.0, 6000.0, 1200.0, 125.0, 250.0, None, 0.0, None))), norm(&o["stations"]["plain"]));
        assert_same!(norm(&r2(&stations(0.0, 1500.0, 1200.0, 125.0, 250.0, None, 0.0, None))), norm(&o["stations"]["short"]));
        assert_same!(norm(&r2(&stations(0.0, 2400.0, 1200.0, 125.0, 250.0, None, 0.0, None))), norm(&o["stations"]["exact"]));
        let rules = json!({ "ends": { "k": "fixed", "n": 4 }, "mid": { "k": "fixed", "n": 5 } });
        assert_same!(norm(&r2(&stations(0.0, 6400.0, 1200.0, 125.0, 250.0, Some(&rules), 0.0, None))), norm(&o["stations"]["ruled"]));
        let short_rule = json!({ "ends": { "k": "fixed", "n": 3 } });
        assert_eq!(
            norm(&r2(&stations(0.0, 1800.0, 1200.0, 125.0, 250.0, Some(&short_rule), 0.0, None))),
            norm(&o["stations"]["shortRule"])
        );
        let bad_rules = json!({ "ends": { "k": "fixed", "n": 1 }, "mid": { "k": "nAt", "n": 99 } });
        let mut issues: Vec<Value> = Vec::new();
        let xs_bad = stations(0.0, 6400.0, 1200.0, 125.0, 250.0, Some(&bad_rules), 20.0, Some(&mut issues));
        assert_same!(norm(&json!({ "xs": r2(&xs_bad), "issues": issues })), norm(&o["stations"]["badRule"]));
        // trueSpacing
        let xs_p = stations(0.0, 6000.0, 1200.0, 125.0, 250.0, None, 0.0, None);
        let ts = json!([
            true_spacing(&xs_p, 0.0, 6000.0, 1200.0),
            true_spacing(&stations(0.0, 1500.0, 1200.0, 125.0, 250.0, None, 0.0, None), 0.0, 1500.0, 1200.0),
            true_spacing(&[5.0], 0.0, 100.0, 10.0)
        ]);
        assert_same!(norm(&ts), norm(&o["trueSpacing"]));
        // pieces
        let ps = json!([
            pieces(0.0, 9000.0, 12000.0, 0.0, 0.0, 0.0),
            pieces(0.0, 15000.0, 12000.0, 700.0, 0.0, 0.0),
            pieces(0.0, 26000.0, 12000.0, 700.0, 300.0, 400.0)
        ]);
        assert_same!(norm(&ps), norm(&o["pieces"]));
        assert_eq!(
            norm(&code_opts(&clean_settings(Some(&json!({ "code": "ec2", "fc": 35 }))), Some(&json!({ "role": "top" })))),
            norm(&o["codeOpts"])
        );
        // frames and cover
        let frames = json!({ "beam": beam_frame(&cb["element"]), "col": column_frame(&cc["element"]), "slab": panel_frame(&cs["element"]), "wall": panel_frame(&cw["element"]) });
        assert_same!(norm(&frames), norm(&o["frames"]));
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
        assert_same!(norm(&Value::Array(cov)), norm(&o["aciCover"]));
    }
}

#[cfg(test)]
mod bars_tests {
    use super::*;
    use serde_json::{Value, json};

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

    /// numbers compare to 1e-9 (relative): a different maths library (macOS) gives the last digit of a sine or a root differently
    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
                (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0),
                _ => x == y,
            },
            (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
            _ => a == b,
        }
    }
    macro_rules! assert_same {
        ($a:expr, $b:expr) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "left: {a}\n right: {b}");
        }};
        ($a:expr, $b:expr, $($m:tt)+) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "{}\n left: {a}\n right: {b}", format!($($m)+));
        }};
    }

    #[test]
    fn rc_element_bars_oracle() {
        // oracle: node on app/rc/elements.js cleanElement + elementBars for this scene (columns at the beam ends, a
        // hooked beam with typed supports and laps, a rotated hooked column, a slab with a mesh layer, edges and an
        // opening, two walls (two faces with a set-out rule and a splice; one face without edge U-bars))
        let o: Value = serde_json::from_str(include_str!("../../tests/data/element_bars_oracle.json")).unwrap_or(Value::Null);
        let has_bar = |n: &str| !crate::rc_detail::bar_of(n).is_null();
        let scene = vec![
            json!({ "id": "c1", "kind": "column", "name": "C1", "x": 0, "y": 0, "z0": 0, "z1": 3000, "w": 400, "d": 400 }),
            json!({ "id": "c2", "kind": "column", "name": "C2", "x": 6000, "y": 0, "z0": 0, "z1": 3000, "w": 400, "d": 400 }),
            json!({ "id": "b1", "kind": "beam", "name": "B1", "a": [0, 0, 3000], "b": [6000, 0, 3000], "w": 300, "h": 600, "top": { "bar": "#6", "n": 2 }, "bot": { "bar": "#7", "n": 3 }, "skin": { "bar": "#4", "n": 2 }, "stir": { "bar": "#3", "hook": 135, "s": 250, "ends": { "len": 1200, "s": 125 }, "first": 50 } }),
            json!({ "id": "b2", "kind": "beam", "name": "B2", "a": [0, 0, 0], "b": [9000, 0, 0], "w": 350, "h": 700, "sup": [600, 600], "ends": { "top": "hook", "bot": "hook" }, "lap": { "top": 1300, "bot": 0 } }),
            json!({ "id": "c3", "kind": "column", "name": "C3", "x": 100, "y": 200, "z0": 0, "z1": 4200, "w": 400, "d": 450, "rot": 30, "top": "hook", "lap": 1400 }),
            json!({ "id": "s1", "kind": "slab", "name": "S1", "x": 0, "y": 0, "z": 3200, "L": 6000, "B": 4500, "t": 200, "top": { "on": true, "u": { "bar": "#4", "s": 300 }, "v": { "bar": "#5", "s": 300 } }, "edges": { "on": true, "bar": "#4", "s": 400 }, "open": [{ "x": 500, "y": -300, "w": 900, "h": 900 }], "mesh": { "bottom": { "type": { "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200 } } } }),
            json!({ "id": "w1", "kind": "wall", "name": "W1", "a": [0, 0], "b": [8000, 0], "z0": 0, "z1": 3000, "t": 250, "cover": 25, "faces": 2, "u": { "bar": "#4", "s": 300, "rule": { "k": "fixed", "n": 27 } }, "v": { "bar": "#5", "s": 300 }, "open": [{ "at": 1000, "sill": 900, "w": 1200, "h": 1500 }], "top": "splice", "trim": { "bar": "Ø12.5" } }),
            json!({ "id": "w2", "kind": "wall", "name": "W2", "a": [500, 500], "b": [500, 6500], "z0": 100, "z1": 3100, "t": 200, "faces": 1, "ends": { "on": false, "bar": "#4" } }),
        ];
        let mut elements: Vec<Value> = Vec::new();
        for e in &scene {
            let r = clean_element(e, &has_bar);
            assert_eq!(r["ok"], json!(true), "scene element refused: {}", r["code"]);
            let mut rec = Map::new();
            rec.insert("id".into(), e["id"].clone());
            rec.insert("phase".into(), json!(1));
            if let Some(ob) = r["element"].as_object() {
                for (k, v) in ob {
                    rec.insert(k.clone(), v.clone());
                }
            }
            elements.push(Value::Object(rec));
        }
        let settings = o["settings"].clone();
        let ctx = Ctx { settings: &settings, elements: &elements, footings: &[] };
        let mut out = Map::new();
        for el in &elements {
            out.insert(el["id"].as_str().unwrap_or("").to_string(), element_bars(el, &ctx));
        }
        assert_eq!(out.len(), 8);
        for (id, got) in &out {
            assert_same!(norm(got), norm(&o["out"][id]), "element {id}");
        }
        // the beam b1 finds its two columns as supports; its layers carry bar groups, anchors and stations
        let b1 = &out["b1"];
        assert_eq!(b1["info"]["supports"][0]["col"], json!("c1"));
        assert_eq!(b1["info"]["supports"][1]["col"], json!("c2"));
        assert_eq!(b1["anchors"].as_array().map_or(0, Vec::len), 4);
        assert!(b1["info"]["stations"].as_array().is_some_and(|a| a.len() > 10));
        // the wall w1's mesh-free bars: two faces × two directions plus trims and edge U-bars; the U-bars are off for w2
        let w1_roles: Vec<String> =
            out["w1"]["groups"].as_array().into_iter().flatten().map(|g| g["role"].as_str().unwrap_or("").to_string()).collect();
        assert!(w1_roles.iter().any(|r| r.starts_with("f1-")));
        assert!(w1_roles.iter().any(|r| r == "edge"));
        assert!(w1_roles.iter().any(|r| r == "trim-u"));
        let w2_roles: Vec<String> =
            out["w2"]["groups"].as_array().into_iter().flatten().map(|g| g["role"].as_str().unwrap_or("").to_string()).collect();
        assert!(w2_roles.iter().all(|r| !r.starts_with("f2-")));
        // the slab replaces its bottom mat with the mesh layer
        assert_eq!(out["s1"]["info"]["meshReplaces"], json!(["bottom"]));
        assert_eq!(out["s1"]["info"]["mesh"].as_array().map_or(0, Vec::len), 1);
    }
}

#[cfg(test)]
mod check_tests {
    use super::*;
    use serde_json::{Value, json};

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

    /// numbers compare to 1e-9 (relative): a different maths library (macOS) gives the last digit of a sine or a root differently
    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
                (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0),
                _ => x == y,
            },
            (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
            _ => a == b,
        }
    }
    macro_rules! assert_same {
        ($a:expr, $b:expr) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "left: {a}\n right: {b}");
        }};
        ($a:expr, $b:expr, $($m:tt)+) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "{}\n left: {a}\n right: {b}", format!($($m)+));
        }};
    }

    fn scene() -> Vec<Value> {
        vec![
            json!({ "id": "c1", "kind": "column", "name": "C1", "x": 0, "y": 0, "z0": 0, "z1": 3000, "w": 400, "d": 400 }),
            json!({ "id": "c2", "kind": "column", "name": "C2", "x": 6000, "y": 0, "z0": 0, "z1": 3000, "w": 400, "d": 400 }),
            json!({ "id": "b1", "kind": "beam", "name": "B1", "a": [0, 0, 3000], "b": [6000, 0, 3000], "w": 300, "h": 600, "top": { "bar": "#6", "n": 2 }, "bot": { "bar": "#7", "n": 3 }, "skin": { "bar": "#4", "n": 2 }, "stir": { "bar": "#3", "hook": 135, "s": 250, "ends": { "len": 1200, "s": 125 }, "first": 50 } }),
            json!({ "id": "b2", "kind": "beam", "name": "B2", "a": [0, 0, 0], "b": [9000, 0, 0], "w": 350, "h": 700, "sup": [600, 600], "ends": { "top": "hook", "bot": "hook" }, "lap": { "top": 1300, "bot": 0 } }),
            json!({ "id": "c3", "kind": "column", "name": "C3", "x": 100, "y": 200, "z0": 0, "z1": 4200, "w": 400, "d": 450, "rot": 30, "top": "hook", "lap": 1400 }),
            json!({ "id": "s1", "kind": "slab", "name": "S1", "x": 0, "y": 0, "z": 3200, "L": 6000, "B": 4500, "t": 200, "top": { "on": true, "u": { "bar": "#4", "s": 300 }, "v": { "bar": "#5", "s": 300 } }, "edges": { "on": true, "bar": "#4", "s": 400 }, "open": [{ "x": 500, "y": -300, "w": 900, "h": 900 }], "mesh": { "bottom": { "type": { "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200 } } } }),
            json!({ "id": "w1", "kind": "wall", "name": "W1", "a": [0, 0], "b": [8000, 0], "z0": 0, "z1": 3000, "t": 250, "cover": 25, "faces": 2, "u": { "bar": "#4", "s": 300, "rule": { "k": "fixed", "n": 27 } }, "v": { "bar": "#5", "s": 300 }, "open": [{ "at": 1000, "sill": 900, "w": 1200, "h": 1500 }], "top": "splice", "trim": { "bar": "Ø12.5" } }),
            json!({ "id": "w2", "kind": "wall", "name": "W2", "a": [500, 500], "b": [500, 6500], "z0": 100, "z1": 3100, "t": 200, "faces": 1, "ends": { "on": false, "bar": "#4" } }),
            json!({ "id": "c0", "kind": "column", "name": "C0", "x": 100, "y": 200, "z0": -3000, "z1": 0, "w": 400, "d": 450, "top": "splice" }),
        ]
    }

    #[test]
    fn rc_check_element_oracle() {
        // oracle: node on app/rc/elements.js cleanElement + elementBars + checkElement + startersBelow (ACI and EC2), with
        // a footing under c1 (its starters) and the column c0 below c3 spliced up
        let o: Value = serde_json::from_str(include_str!("../../tests/data/check_element_oracle.json")).unwrap_or(Value::Null);
        let has_bar = |n: &str| !crate::rc_detail::bar_of(n).is_null();
        let mut elements: Vec<Value> = Vec::new();
        for e in &scene() {
            let r = clean_element(e, &has_bar);
            assert_eq!(r["ok"], json!(true), "scene element refused: {}", r["code"]);
            let mut rec = Map::new();
            rec.insert("id".into(), e["id"].clone());
            rec.insert("phase".into(), json!(1));
            if let Some(ob) = r["element"].as_object() {
                for (k, v) in ob {
                    rec.insert(k.clone(), v.clone());
                }
            }
            elements.push(Value::Object(rec));
        }
        let footings = vec![
            json!({ "id": "f1", "x": 0, "y": 0, "top": 0, "L": 300, "B": 300, "rotation": 0, "starters": { "on": true, "bar": "#8", "projection": 600 } }),
        ];
        for code in ["aci", "ec2"] {
            let settings = clean_settings(Some(&json!({
                "code": code, "fc": if code == "ec2" { 30 } else { 28 }, "fy": 420, "stock": 12000, "lapClass": "B", "colLap": "compression", "exposure": "interior"
            })));
            let ctx = Ctx { settings: &settings, elements: &elements, footings: &footings };
            for el in elements.iter().take(8) {
                let id = el["id"].as_str().unwrap_or("");
                let res = element_bars(el, &ctx);
                let checks = check_element(el, &res, &ctx);
                assert_same!(norm(&Value::Array(checks)), norm(&o[code][id]), "{code} {id}");
            }
        }
        let settings = clean_settings(Some(
            &json!({ "code": "aci", "fc": 28, "fy": 420, "stock": 12000, "lapClass": "B", "colLap": "compression", "exposure": "interior" }),
        ));
        let ctx = Ctx { settings: &settings, elements: &elements, footings: &footings };
        let st = json!({ "c1": starters_below(&elements[0], &ctx), "c2": starters_below(&elements[1], &ctx), "c3": starters_below(&elements[4], &ctx) });
        assert_same!(norm(&st), norm(&o["starters"]));
        assert_eq!(st["c1"]["from"], json!("footing"));
        assert_eq!(st["c1"]["provided"], json!(600));
        assert!(st["c2"].is_null());
        assert_eq!(st["c3"]["from"], json!("column"));
        // the ACI beam has the anchorage failures at its supports and the hooked beam's legs; the EC2 column checks differ
        let b1 = o["aci"]["b1"].as_array().cloned().unwrap_or_default();
        assert!(b1.iter().any(|c| c["code"] == json!("anchor") && c["status"] == json!("fail")));
        assert!(b1.iter().any(|c| c["code"] == json!("tail")));
        let c1_ec2 = o["ec2"]["c1"].as_array().cloned().unwrap_or_default();
        assert!(c1_ec2.iter().any(|c| c["code"] == json!("cover-bond")));
    }
}
