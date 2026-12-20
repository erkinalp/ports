//! expect.js — what a part must stay true to (0.13 MW.52; DOM-free).
//! Ported so far: the constants and `cleanExpects(list)` (the clean list; the warnings are UI words and are not kept on the
//! part). Measuring (`measureFor`), checking (`checkExpects`, `evaluateExpects`), `shown` and `describe` are still open.

use crate::expr;
use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::HashSet;

pub const EXPECT_KINDS: [&str; 8] = ["volume", "area", "size x", "size y", "size z", "mass", "bodies", "wall"];
pub const EXPECT_OPS: [&str; 6] = ["<", "<=", ">", ">=", "=", "between"];
pub const MAX_EXPECTS: usize = 100;
pub const MAX_NOTE: usize = 200;
pub const DEFAULT_TOL: f64 = 1e-6;
const BIG: f64 = 1e12;
const EXPR_MAX: usize = 1000;

fn finite(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && x.abs() <= BIG)
}

fn clean1(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(v) => js::str_of(Some(v)),
    };
    let clean: String = s.chars().map(|c| if c <= '\u{1f}' || c == '\u{7f}' { ' ' } else { c }).collect();
    js::slice16(&js::trim(&clean), max)
}

enum Side {
    Expr(String),
    Val(Value),
}

fn side(value: Option<&Value>, expr_v: Option<&Value>) -> Option<Side> {
    if let Some(s) = expr_v.and_then(Value::as_str) {
        let e = js::trim(s);
        if !e.is_empty() {
            if js::len16(&e) > EXPR_MAX {
                return None;
            }
            return if expr::parse(&e, None).is_ok() { Some(Side::Expr(e.to_string())) } else { None };
        }
    }
    if let Some(v) = value.filter(|v| finite(Some(v)).is_some()) {
        return Some(Side::Val(v.clone()));
    }
    None
}

fn id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    (1..=24).contains(&b.len()) && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
}

/// `cleanExpects(raw)`: the clean list of expectations (at most `MAX_EXPECTS`, a bad one dropped; ids made unique).
pub fn clean_expects(raw: Option<&Value>) -> Vec<Value> {
    let Some(arr) = raw.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    let mut ids: HashSet<String> = HashSet::new();
    for r in arr {
        if out.len() >= MAX_EXPECTS {
            break;
        }
        if !r.is_object() {
            continue;
        }
        let Some(kind) = r.get("kind").and_then(Value::as_str).filter(|k| EXPECT_KINDS.contains(k)) else { continue };
        let Some(op) = r.get("op").and_then(Value::as_str).filter(|o| EXPECT_OPS.contains(o)) else { continue };
        let Some(a) = side(r.get("value"), r.get("expr")) else { continue };
        let b = if op == "between" {
            match side(r.get("value2"), r.get("expr2")) {
                Some(b) => Some(b),
                None => continue,
            }
        } else {
            None
        };
        let mut e = jv::obj(vec![("id", "".into()), ("kind", kind.into()), ("op", op.into())]);
        match &a {
            Side::Expr(s) => jv::set(&mut e, "expr", s.clone().into()),
            Side::Val(v) => jv::set(&mut e, "value", v.clone()),
        }
        if let Some(b) = &b {
            match b {
                Side::Expr(s) => jv::set(&mut e, "expr2", s.clone().into()),
                Side::Val(v) => jv::set(&mut e, "value2", v.clone()),
            }
        }
        let tol_present = r.get("tol").is_some_and(|t| !t.is_null());
        if tol_present && op == "=" {
            let ok = r.get("tol").and_then(Value::as_f64).filter(|t| t.is_finite() && t.abs() <= BIG && *t >= 0.0);
            match ok {
                Some(_) => jv::set(&mut e, "tol", r.get("tol").cloned().unwrap_or(Value::Null)),
                None => continue,
            }
        }
        let note = clean1(r.get("note"), MAX_NOTE);
        if !note.is_empty() {
            jv::set(&mut e, "note", note.into());
        }
        let id_okv = r.get("id").and_then(Value::as_str).filter(|s| id_ok(s) && !ids.contains(*s));
        if let Some(id) = id_okv {
            ids.insert(id.to_string());
            jv::set(&mut e, "id", id.into());
        }
        out.push(e);
    }
    let mut n = 1usize;
    for e in out.iter_mut() {
        if e.get("id").and_then(Value::as_str) == Some("") {
            while ids.contains(&format!("e{n}")) {
                n += 1;
            }
            let id = format!("e{n}");
            ids.insert(id.clone());
            jv::set(e, "id", id.into());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part::read_part;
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
    fn part_expects_match_the_js_under_node() {
        // the hashes of `node tests/asm_part_expects_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let r = |expects: Value| -> Value {
            let mut o = json!({"format": "partcraft", "version": 2, "name": "P", "features": []});
            jv::set(&mut o, "expects", expects);
            read_part(&o).expect("reads")
        };
        check(
            "basic",
            &Value::Array(vec![
                r(json!(null)),
                r(Value::Null),
                r(json!({})),
                r(json!("x")),
                r(json!([])),
                r(json!([{"kind": "volume", "op": "=", "value": 100}])),
            ]),
            "59b2c4e37f07a43e",
        );
        check(
            "valid",
            &r(json!([
                {"kind": "volume", "op": "=", "value": 100}, {"kind": "area", "op": "<", "value": 50.5}, {"kind": "size x", "op": "<=", "value": 10},
                {"kind": "size y", "op": ">", "value": 0}, {"kind": "size z", "op": ">=", "value": -1}, {"kind": "mass", "op": "=", "expr": "density * volume", "tol": 0.001},
                {"kind": "bodies", "op": "between", "value": 1, "value2": 3, "id": "bodies_ok"}, {"kind": "wall", "op": "between", "expr": "x + 1", "expr2": "x * 2", "tol": 5, "note": "hi"},
                {"kind": "mass", "op": "=", "value": 1, "tol": 0, "id": "e1"}, {"kind": "mass", "op": "=", "value": 2, "id": "e1"}, {"kind": "wall", "op": "=", "value": 3}
            ])),
            "63b868f19aaa8f65",
        );
        check(
            "dropped",
            &r(json!([
                {"kind": "bad", "op": "=", "value": 1}, {"kind": "volume", "op": "==", "value": 1}, {"kind": "volume", "op": "between", "value": 1},
                {"kind": "volume", "op": "between", "value2": 2}, {"kind": "volume", "op": "between", "expr": "x"}, {"kind": "volume", "op": "between", "expr": "x", "expr2": "y +"},
                {"kind": "volume", "op": "=", "value": "5"}, {"kind": "volume", "op": "=", "value": 1000000000001i64}, {"kind": "volume", "op": "=", "value": 1000000000000i64},
                {"kind": "volume", "op": "=", "value": 1, "tol": -1}, {"kind": "volume", "op": "=", "value": 1, "tol": "x"}, {"kind": "volume", "op": "=", "value": 1, "tol": null, "note": null},
                {"kind": "volume", "op": "=", "value": 1, "id": "bad id"}, {"kind": "volume", "op": "=", "value": 1, "id": "a".repeat(25)}, {"kind": "volume", "op": "=", "value": 1, "id": "good_id-1"},
                {"kind": "volume", "op": "=", "value": 1, "id": "x".repeat(24)}, null, 5, "x", []
            ])),
            "5a409475eb15f2e4",
        );
        check(
            "exprs",
            &r(json!([
                {"kind": "volume", "op": "=", "expr": "x + 1"}, {"kind": "volume", "op": "=", "expr": "   ", "value": 4}, {"kind": "volume", "op": "=", "expr": "1 +", "value": 4},
                {"kind": "volume", "op": "=", "expr": "  2 * 3  "}, {"kind": "volume", "op": "=", "expr": "y".repeat(1000)}, {"kind": "volume", "op": "=", "expr": "y".repeat(1001)},
                {"kind": "volume", "op": "=", "expr": format!("  {}  ", "y".repeat(1000))}, {"kind": "volume", "op": "=", "expr": "x", "value": 1},
                {"kind": "volume", "op": "=", "expr": 5}, {"kind": "volume", "op": "=", "value": 1, "expr": ""}, {"kind": "volume", "op": "=", "value": 1, "expr": null}
            ])),
            "08112fe30dc5a404",
        );
        check(
            "notes",
            &r(json!([
                {"kind": "volume", "op": "=", "value": 1, "note": "  a\u{1}b  "}, {"kind": "volume", "op": "=", "value": 1, "note": "n".repeat(250)},
                {"kind": "volume", "op": "=", "value": 1, "note": ""}, {"kind": "volume", "op": "=", "value": 1, "note": 5}, {"kind": "volume", "op": "=", "value": 1, "note": "x".repeat(200)}
            ])),
            "317f74bc40dfed90",
        );
        let many: Vec<Value> = (0..105).map(|i| json!({"kind": "volume", "op": "=", "value": i})).collect();
        check("many", &r(Value::Array(many)), "aa711af592e8e85c");
        check(
            "ids",
            &r(json!([
                {"kind": "volume", "op": "=", "value": 1, "id": "e2"}, {"kind": "volume", "op": "=", "value": 2}, {"kind": "volume", "op": "=", "value": 3, "id": "e1"},
                {"kind": "volume", "op": "=", "value": 4}, {"kind": "volume", "op": "=", "value": 5, "id": "e3"}, {"kind": "volume", "op": "=", "value": 6},
                {"kind": "volume", "op": "=", "value": 7, "id": "f1"}, {"kind": "volume", "op": "=", "value": 8, "id": "f1"}, {"kind": "volume", "op": "=", "value": 9}
            ])),
            "6f6d3b69631a8065",
        );
        check(
            "partial",
            &r(
                json!([{"kind": "volume", "op": "=", "value": 1}, {"kind": "bad", "op": "=", "value": 1}, {"kind": "mass", "op": "between", "expr": "x", "expr2": "y"}]),
            ),
            "b1d5cfaa88294dac",
        );
        check("none", &r(json!([{"kind": "bad", "op": "=", "value": 1}])), "5344f5b06c6e9ea7");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
