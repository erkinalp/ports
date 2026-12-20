//! nest/nest-stock.js — offcut stock for the nesting engine (0.7 SU.755; DOM-free).
//! Ported so far: `STOCK_FORMAT`, `STOCK_VERSION`, `STATUSES`, `newStock`, `stockId` and `cleanStock` (with `cleanLoop`,
//! `boxOf`, `fin`, `txt`). The nesting with stock (`leftovers`, `nestWithStock`, `applyJob`, `checkRemnants`), the CSV and
//! the summary/report helpers are still open.

use crate::js;
use crate::jv;
use crate::nest;
use serde_json::Value;
use std::collections::HashSet;

pub const STOCK_FORMAT: &str = "cadcraft-stock";
pub const STOCK_VERSION: usize = 1;
pub const STATUSES: [&str; 3] = ["available", "used", "scrap"];
pub const LIMIT_ITEMS: usize = 20000;
pub const LIMIT_LOOPS: usize = 40;
pub const LIMIT_POINTS: usize = 20000;
pub const LIMIT_TEXT: usize = 80;

/// `newStock()`.
pub fn new_stock() -> Value {
    jv::obj(vec![
        ("format", STOCK_FORMAT.into()),
        ("version", jv::unum(STOCK_VERSION)),
        ("next", jv::unum(1)),
        ("items", Value::Array(Vec::new())),
    ])
}

/// `stockId(n)`: `R-` and the number padded to four digits.
pub fn stock_id(n: f64) -> String {
    let s = js::string_of(Some(&jv::num(n)));
    if s.len() < 4 { format!("R-{}{}", "0".repeat(4 - s.len()), s) } else { format!("R-{s}") }
}

fn num_any(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => js::str_num(s),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                match &a[0] {
                    Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
                    Value::String(s) => js::str_num(s),
                    Value::Bool(b) => {
                        if *b {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    _ => f64::NAN,
                }
            } else {
                f64::NAN
            }
        }
        Some(_) => f64::NAN,
    }
}

/// `fin(v, lo, hi)`: JS `Number(v)` with booleans refused (null and '' are 0), in range or null.
fn fin(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    let v = v?;
    if matches!(v, Value::Bool(_)) {
        return None;
    }
    let n = num_any(Some(v));
    if n.is_finite() && n >= lo && n <= hi { Some(n) } else { None }
}

/// `txt(s, max = 80)`: controls to spaces, trimmed, cut.
fn txt(v: Option<&Value>, max: usize) -> String {
    let s = js::str_of(v);
    let clean: String = s.chars().map(|c| if c <= '\u{1f}' || c == '\u{7f}' { ' ' } else { c }).collect();
    js::slice16(&js::trim(&clean), max)
}

fn date_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn clean_loop(l: Option<&Value>) -> Option<Vec<Value>> {
    let arr = l?.as_array()?;
    if arr.len() < 3 || arr.len() > LIMIT_POINTS {
        return None;
    }
    let mut out: Vec<Value> = Vec::new();
    for p in arr {
        let x = fin(p.get("x"), -1e9, 1e9)?;
        let y = fin(p.get("y"), -1e9, 1e9)?;
        let b = match p.get("b") {
            None => 0.0,
            Some(bv) => fin(Some(bv), -1e3, 1e3)?,
        };
        let mut o = jv::obj(vec![("x", jv::num(x)), ("y", jv::num(y))]);
        if b != 0.0 {
            jv::set(&mut o, "b", jv::num(b));
        }
        out.push(o);
    }
    Some(out)
}

fn box_of(loops: &[Vec<Value>]) -> (f64, f64, f64, f64) {
    let flat = nest::flatten(&Value::Array(loops[0].clone()), 1e-3);
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in jv::arr(Some(&flat)) {
        let x = jv::as_num(p.get("x")).unwrap_or(f64::NAN);
        let y = jv::as_num(p.get("y")).unwrap_or(f64::NAN);
        x0 = js::min(x0, x);
        y0 = js::min(y0, y);
        x1 = js::max(x1, x);
        y1 = js::max(y1, y);
    }
    (x0, y0, x1, y1)
}

/// `cleanStock(obj)`: a stock list from an untrusted file (numbers finite and in range, loops checked, areas
/// recomputed, numbers unique).
pub fn clean_stock(obj: Option<&Value>) -> Value {
    let out = new_stock();
    let Some(obj) = obj.filter(|o| (o.is_object() || o.is_array()) && o.get("format").and_then(Value::as_str) == Some(STOCK_FORMAT)) else {
        return out;
    };
    let mut seen: HashSet<i64> = HashSet::new();
    let mut max = 0.0f64;
    let mut items: Vec<Value> = Vec::new();
    for it in jv::arr(obj.get("items")).iter().take(LIMIT_ITEMS) {
        let Some(number) = fin(it.get("number"), 1.0, 9999999.0) else { continue };
        if number.fract() != 0.0 || seen.contains(&(number as i64)) {
            continue;
        }
        let raw_loops =
            it.get("loops").and_then(Value::as_array).map(|a| a.iter().take(LIMIT_LOOPS).collect::<Vec<_>>()).unwrap_or_default();
        if raw_loops.is_empty() {
            continue;
        }
        let mut loops: Vec<Vec<Value>> = Vec::new();
        let mut bad = false;
        for l in raw_loops {
            match clean_loop(Some(l)) {
                Some(cl) => loops.push(cl),
                None => {
                    bad = true;
                    break;
                }
            }
        }
        if bad || loops.is_empty() {
            continue;
        }
        let loops_val = Value::Array(loops.iter().map(|l| Value::Array(l.clone())).collect());
        let area = nest::region_area(&loops_val);
        if !(area > 0.0) {
            continue;
        }
        let (x0, y0, x1, y1) = box_of(&loops);
        let moved: Vec<Value> = if x0 != 0.0 || y0 != 0.0 {
            loops
                .iter()
                .map(|l| {
                    Value::Array(
                        l.iter()
                            .map(|p| {
                                let mut o = p.clone();
                                let px = jv::as_num(p.get("x")).unwrap_or(f64::NAN) - x0;
                                let py = jv::as_num(p.get("y")).unwrap_or(f64::NAN) - y0;
                                jv::set(&mut o, "x", jv::num(px));
                                jv::set(&mut o, "y", jv::num(py));
                                o
                            })
                            .collect(),
                    )
                })
                .collect()
        } else {
            loops.iter().map(|l| Value::Array(l.clone())).collect()
        };
        seen.insert(number as i64);
        max = js::max(max, number);
        let thickness = fin(it.get("thickness"), 0.0, 1e4);
        let created = match it.get("created").and_then(Value::as_str).filter(|s| date_ok(s)) {
            Some(s) => s.to_string(),
            None => String::new(),
        };
        let src = it.get("source");
        let src_obj: Option<&Value> = src.filter(|s| s.is_object() || s.is_array());
        let sheet_raw = fin(src_obj.and_then(|s| s.get("sheet")), 0.0, 1e6).unwrap_or(0.0);
        let sheet = js::max(0.0, sheet_raw.floor());
        let parent = src_obj.and_then(|s| s.get("parent")).and_then(Value::as_f64).filter(|x| x.is_finite() && x.fract() == 0.0);
        let mut source = jv::obj(vec![("job", txt(src_obj.and_then(|s| s.get("job")), LIMIT_TEXT).into()), ("sheet", jv::num(sheet))]);
        if let Some(par) = parent {
            jv::set(&mut source, "parent", jv::num(par));
        }
        let status = it
            .get("status")
            .and_then(Value::as_str)
            .filter(|s| STATUSES.contains(s))
            .map_or_else(|| Value::String("available".into()), |s| Value::String(s.to_string()));
        items.push(jv::obj(vec![
            ("id", stock_id(number).into()),
            ("number", jv::num(number)),
            ("kind", "remnant".into()),
            ("material", txt(it.get("material"), LIMIT_TEXT).into()),
            ("thickness", jv::num(thickness.unwrap_or(0.0))),
            ("w", jv::num(x1 - x0)),
            ("h", jv::num(y1 - y0)),
            ("loops", Value::Array(moved)),
            ("area", jv::num(area)),
            ("created", created.into()),
            ("source", source),
            ("status", status),
            ("usedIn", txt(it.get("usedIn"), LIMIT_TEXT).into()),
            ("note", txt(it.get("note"), 200).into()),
        ]));
    }
    let next_raw = fin(obj.get("next"), 1.0, 1e7).unwrap_or(1.0).floor();
    let next = js::max(max + 1.0, next_raw);
    let mut out = out;
    jv::set(&mut out, "items", Value::Array(items));
    jv::set(&mut out, "next", jv::num(next));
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
    fn merge(base: Value, extra: Value) -> Value {
        let mut m = base.as_object().unwrap().clone();
        if let Some(e) = extra.as_object() {
            for (k, v) in e {
                m.insert(k.clone(), v.clone());
            }
        }
        Value::Object(m)
    }

    #[test]
    fn stock_matches_the_js_under_node() {
        // the hashes of `node tests/asm_stock_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let consts = jv::obj(vec![
            ("STOCK_FORMAT", STOCK_FORMAT.into()),
            ("STOCK_VERSION", jv::unum(STOCK_VERSION)),
            ("STATUSES", Value::Array(STATUSES.iter().map(|s| (*s).into()).collect())),
            ("newStock", new_stock()),
            ("ids", Value::Array([0.0, 1.0, 7.0, 42.0, 999.0, 12345.0].iter().map(|n| stock_id(*n).into()).collect())),
        ]);
        check("consts", &consts, "88245d0049f63444");

        let square = json!([{"x": 0, "y": 0}, {"x": 10, "y": 0}, {"x": 10, "y": 10}, {"x": 0, "y": 10}]);
        let sq2 = json!([{"x": 4, "y": 4}, {"x": 6, "y": 4}, {"x": 6, "y": 6}, {"x": 4, "y": 6}]);
        let arc_loop = json!([{"x": 0, "y": 0, "b": 1}, {"x": 10, "y": 0, "b": 1}]);
        let mixed = json!([{"x": 0, "y": 0, "b": 0.5}, {"x": 10, "y": 0}, {"x": 10, "y": 10, "b": -0.3}, {"x": 0, "y": 10}]);
        let tri = json!([{"x": 1, "y": 2}, {"x": 5, "y": 2}, {"x": 1, "y": 6}]);
        let outset = json!([{"x": 3, "y": 4}, {"x": 13, "y": 4}, {"x": 13, "y": 14}, {"x": 3, "y": 14}]);
        let flatten = Value::Array(vec![
            nest::flatten(&square, nest::DEFAULT_SAG),
            nest::flatten(&square, 0.5),
            nest::flatten(&arc_loop, nest::DEFAULT_SAG),
            nest::flatten(&arc_loop, 0.01),
            nest::flatten(&mixed, 0.2),
            nest::flatten(&tri, nest::DEFAULT_SAG),
            nest::flatten(&json!([{"x": 0, "y": 0, "b": 1}]), nest::DEFAULT_SAG),
            nest::flatten(&json!([]), nest::DEFAULT_SAG),
            nest::flatten(&json!([{"x": 0, "y": 0, "b": 1}, {"x": 0, "y": 0, "b": 1}]), nest::DEFAULT_SAG),
        ]);
        check("flatten", &flatten, "a79253749aed9093");
        let areas = Value::Array(vec![
            jv::num(nest::loop_area(&square)),
            jv::num(nest::loop_area(&arc_loop)),
            jv::num(nest::loop_area(&mixed)),
            jv::num(nest::loop_area(&tri)),
            jv::num(nest::loop_area(&sq2)),
            jv::num(nest::region_area(&json!([square]))),
            jv::num(nest::region_area(&json!([square, sq2]))),
            jv::num(nest::region_area(&json!([arc_loop, sq2]))),
            jv::num(nest::region_area(&json!([mixed, tri]))),
        ]);
        check("areas", &areas, "a06873f69f0f2692");

        let item = |extra: Value| -> Value {
            merge(
                json!({"number": 7, "material": "Ply", "thickness": 18, "loops": [square.clone()], "created": "2026-12-07",
                    "source": {"job": "Job 1", "sheet": 2}, "status": "available", "usedIn": "Bin", "note": "n"}),
                extra,
            )
        };
        let mk = |extra: Value| -> Value {
            merge(json!({"format": "cadcraft-stock", "version": 1, "next": 1, "items": [item(json!({}))]}), extra)
        };
        let stock = Value::Array(vec![
            clean_stock(None),
            clean_stock(Some(&Value::Null)),
            clean_stock(Some(&json!({}))),
            clean_stock(Some(&json!({"format": "other", "items": [item(json!({}))]}))),
            clean_stock(Some(&json!([]))),
            clean_stock(Some(&mk(json!({})))),
            clean_stock(Some(&mk(
                json!({"items": [item(json!({"number": "8", "material": "a\u{1}b\u{7f} c", "thickness": "2.5", "usedIn": "u".repeat(100), "note": "n".repeat(250), "created": "bad", "status": "scrap", "source": {"job": "j", "sheet": "3.9", "parent": 5}}))]}),
            ))),
            clean_stock(Some(&mk(json!({"items": [
                item(json!({"number": 1.5})), item(json!({"number": 2, "loops": []})), item(json!({"number": 2, "loops": null})),
                item(json!({"number": 2, "loops": [[{"x": 0, "y": 0}, {"x": 1, "y": 0}]]})),
                item(json!({"number": 2, "loops": [[{"x": "a", "y": 0}, {"x": 1, "y": 0}, {"x": 1, "y": 1}]]})),
                item(json!({"number": 2, "loops": [[{"x": 0, "y": 0, "b": "x"}, {"x": 1, "y": 0}, {"x": 1, "y": 1}]]})),
                item(json!({"number": 2, "loops": [[{"x": 0, "y": 0, "b": 5000}, {"x": 1, "y": 0}, {"x": 1, "y": 1}]]})),
                item(json!({"number": 3, "loops": [null]})), item(json!({"number": 4, "loops": [tri.clone()]})), item(json!({"number": 4, "loops": [square.clone()]}))
            ]})))),
            clean_stock(Some(&mk(
                json!({"items": [item(json!({"number": 9, "loops": [outset.clone()], "source": null, "status": "bad", "thickness": null, "created": "2026-12-07T10:00:00Z"}))]}),
            ))),
            clean_stock(Some(&mk(
                json!({"items": [item(json!({"number": 11, "loops": [square.clone(), sq2.clone()], "source": {"job": "J", "sheet": -2, "parent": 2.5}, "status": "used", "thickness": 0}))]}),
            ))),
            clean_stock(Some(&mk(
                json!({"items": [item(json!({"number": 12, "loops": [[{"x": 0, "y": 0, "b": "0.5"}, {"x": 10, "y": 0}, {"x": 10, "y": 10}]], "source": {"job": "J", "sheet": 0, "parent": 0}}))]}),
            ))),
            clean_stock(Some(&mk(
                json!({"items": [item(json!({"number": 13, "loops": [mixed.clone(), tri.clone()]})), item(json!({"number": 13, "loops": [square.clone()]})), item(json!({"number": 14, "loops": [square.clone()]}))]}),
            ))),
            clean_stock(Some(&mk(json!({"next": 100})))),
            clean_stock(Some(&mk(json!({"next": "5.9", "items": [item(json!({"number": 7})), item(json!({"number": 9}))]})))),
            clean_stock(Some(&mk(json!({"next": 1, "items": [item(json!({"number": 7})), item(json!({"number": 3}))]})))),
            clean_stock(Some(&mk(json!({"items": [item(json!({"loops": [square.clone(), null, tri.clone()]}))]})))),
            clean_stock(Some(&mk(
                json!({"items": [item(json!({"number": 20, "thickness": 1e5})), item(json!({"number": 21, "thickness": -1})), item(json!({"number": 22, "thickness": true}))]}),
            ))),
        ]);
        check("stock", &stock, "1d719fee4ec705c9");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
