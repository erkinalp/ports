//! expect.js — what a part must stay true to (0.13 MW.52; DOM-free).
//! Ported: the constants, `cleanExpects(list)` (the warnings are UI words and are not kept on the part), `shown`,
//! `describe`, `checkExpects`, `failed` and `sideFromText`. Measuring (`measureFor`, `wallOf`) and `evaluateExpects` wait on
//! the solid's stats and the wall thickness code (print-walls.js).

use crate::expr;
use crate::i18n::{F, t};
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

// ---------------------------------------------------------------- checking

/// `shown(v)`: a measured value as shown (8 or 10 significant digits when close).
pub fn shown(v: f64) -> f64 {
    let r = js::prec_num(v, 8);
    if (r - v).abs() <= 1e-9 * js::max(1.0, v.abs()) { r } else { js::prec_num(v, 10) }
}

fn expect_num(v: f64) -> String {
    expr::format_number(js::prec_num(v, 10))
}

#[derive(Clone, Debug)]
enum SideV {
    E(String),
    V(f64),
}

fn side_of(e: &Value, second: bool) -> SideV {
    if second {
        if e.get("expr2").is_some() {
            SideV::E(e.get("expr2").and_then(Value::as_str).unwrap_or("").to_string())
        } else {
            SideV::V(e.get("value2").and_then(Value::as_f64).unwrap_or(f64::NAN))
        }
    } else if e.get("expr").is_some() {
        SideV::E(e.get("expr").and_then(Value::as_str).unwrap_or("").to_string())
    } else {
        SideV::V(e.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN))
    }
}

fn resolve(sd: &SideV, vars: Option<&[(String, f64)]>) -> Result<f64, String> {
    match sd {
        SideV::V(v) => Ok(*v),
        SideV::E(s) => {
            let vv: Vec<(String, f64)> = vars.map(|x| x.to_vec()).unwrap_or_default();
            expr::compute(s, &vv).map(|(v, _)| v).map_err(|e| e.message)
        }
    }
}

fn side_text(sd: &SideV, v: Option<f64>) -> String {
    match sd {
        SideV::E(s) => format!("{} ({})", s, v.map_or_else(|| "?".to_string(), expect_num)),
        SideV::V(x) => expect_num(*x),
    }
}

fn describe_val(sd: &SideV, vars: Option<&[(String, f64)]>) -> String {
    if vars.is_none() {
        return side_text(sd, None);
    }
    match resolve(sd, vars) {
        Ok(r) => side_text(sd, Some(r)),
        Err(_) => side_text(sd, None),
    }
}

/// `describe(e, vars)`: "size x <= 120" (an expression shown as typed, with its value when known).
pub fn describe(e: &Value, vars: Option<&[(String, f64)]>) -> String {
    let kind = e.get("kind").and_then(Value::as_str).unwrap_or("");
    let op = e.get("op").and_then(Value::as_str).unwrap_or("");
    let a = describe_val(&side_of(e, false), vars);
    if op == "between" {
        let b = describe_val(&side_of(e, true), vars);
        return t("expect.between", &[("kind", F::S(kind.into())), ("a", F::S(a)), ("b", F::S(b))]);
    }
    let mut s = format!("{kind} {op} {a}");
    if op == "=" && e.get("tol").is_some() {
        let tol = e.get("tol").and_then(Value::as_f64).unwrap_or(f64::NAN);
        s.push(' ');
        s.push_str(&t("expect.within", &[("tol", F::S(expect_num(tol)))]));
    }
    s
}

fn result_obj(e: &Value, value: Value, ok: Value, what: &str, text: &str) -> Value {
    jv::obj(vec![("expect", e.clone()), ("value", value), ("ok", ok), ("what", what.into()), ("text", text.into())])
}

/// `checkExpects(expects, values, vars)`: expectations against measured values and the part's parameter values.
pub fn check_expects(expects: Option<&Value>, values: Option<&Value>, vars: Option<&[(String, f64)]>) -> Vec<Value> {
    let list: &[Value] = expects.filter(|e| jv::truthy(Some(e))).map(|e| jv::arr(Some(e))).unwrap_or(&[]);
    let mut out: Vec<Value> = Vec::new();
    for e in list {
        let what = describe(e, vars);
        let kind = e.get("kind").and_then(Value::as_str).unwrap_or("");
        let value_opt = values.filter(|v| jv::truthy(Some(v))).and_then(|v| v.get(kind)).cloned();
        let measured = !matches!(value_opt, None | Some(Value::Null));
        if !measured {
            let why_key = match kind {
                "mass" => "expect.nm.mass",
                "wall" => "expect.nm.wall",
                _ => "expect.nm.solid",
            };
            let text = t("expect.text.not_measured", &[("what", F::S(what.clone())), ("why", F::S(t(why_key, &[])))]);
            out.push(result_obj(e, Value::Null, Value::Null, &what, &text));
            continue;
        }
        let value_raw = value_opt.unwrap_or(Value::Null);
        let value = value_raw.as_f64().unwrap_or(f64::NAN);
        let a_r = resolve(&side_of(e, false), vars);
        let op = e.get("op").and_then(Value::as_str).unwrap_or("");
        let b_r = if op == "between" { Some(resolve(&side_of(e, true), vars)) } else { None };
        let bad: Option<String> = match &a_r {
            Err(m) => Some(m.clone()),
            Ok(_) => match &b_r {
                Some(Err(m)) => Some(m.clone()),
                _ => None,
            },
        };
        if let Some(err) = bad {
            let text = t("expect.text.cannot", &[("what", F::S(what.clone())), ("error", F::S(err))]);
            out.push(result_obj(e, value_raw, false.into(), &what, &text));
            continue;
        }
        let a = a_r.unwrap_or(f64::NAN);
        let tol = 1e-9 * js::max(1.0, a.abs());
        let ok = match op {
            "<" => value < a,
            "<=" => value <= a + tol,
            ">" => value > a,
            ">=" => value >= a - tol,
            "=" => {
                let t_lim = if e.get("tol").is_some() {
                    e.get("tol").and_then(Value::as_f64).unwrap_or(f64::NAN)
                } else {
                    js::max(DEFAULT_TOL, DEFAULT_TOL * a.abs())
                };
                (value - a).abs() <= t_lim
            }
            _ => {
                let b = match &b_r {
                    Some(Ok(b)) => *b,
                    _ => f64::NAN,
                };
                let lo = js::min(a, b);
                let hi = js::max(a, b);
                let tb = 1e-9 * js::max(js::max(1.0, lo.abs()), hi.abs());
                value >= lo - tb && value <= hi + tb
            }
        };
        let shown_text = expr::format_number(shown(value));
        let text = t(if ok { "expect.text.ok" } else { "expect.text.fail" }, &[("what", F::S(what.clone())), ("value", F::S(shown_text))]);
        out.push(result_obj(e, value_raw, ok.into(), &what, &text));
    }
    out
}

/// `failed(results)`: only the failed ones (`ok === false`).
pub fn failed(results: &[Value]) -> Vec<Value> {
    results.iter().filter(|r| r.get("ok") == Some(&Value::Bool(false))).cloned().collect()
}

/// `sideFromText(text, names)`: the literal of a typed right side, or an expression: `{ value }` | `{ expr }` | `{ error }`.
pub fn side_from_text(text: Option<&Value>, names: Option<&[String]>) -> Value {
    let raw = match text {
        None | Some(Value::Null) => String::new(),
        Some(v) => js::str_of(Some(v)),
    };
    let s = js::trim(&raw).to_string();
    if s.is_empty() {
        return jv::obj(vec![("error", t("expect.err.empty", &[]).into())]);
    }
    if let Some(n) = expr::literal(&s) {
        return if n.is_finite() && n.abs() <= BIG {
            jv::obj(vec![("value", jv::num(n))])
        } else {
            jv::obj(vec![("error", t("expect.err.big", &[]).into())])
        };
    }
    match expr::parse(&s, names) {
        Ok(_) => jv::obj(vec![("expr", s.into())]),
        Err(e) => jv::obj(vec![("error", e.message.into())]),
    }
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
    #[test]
    fn expect_checking_matches_the_js_under_node() {
        // the hashes of `node tests/asm_expect_check_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let sh: Vec<Value> = [
            100.0,
            99.99999999,
            99.9999999,
            123.456789123,
            0.0,
            0.0,
            1000000000000.5,
            0.000123456789,
            1e-12,
            123456789012345.0,
            -99.99999999,
            3.141592653589793,
        ]
        .iter()
        .map(|v| jv::num(shown(*v)))
        .collect();
        check("shown", &Value::Array(sh), "60d5e2758d5ad747");
        let exps_v = json!([
            {"kind": "volume", "op": "=", "value": 120},
            {"kind": "size x", "op": "<", "expr": "x + 1"},
            {"kind": "mass", "op": "=", "expr": "x", "tol": 0.5},
            {"kind": "wall", "op": "between", "expr": "x", "value2": 20},
            {"kind": "bodies", "op": "between", "value": 1, "value2": 3},
            {"kind": "area", "op": "=", "expr": "bad +"},
            {"kind": "volume", "op": ">=", "value": 0.001},
            {"kind": "size y", "op": "=", "value": 2, "tol": 0}
        ]);
        let exps = Value::Array(clean_expects(Some(&exps_v)));
        let list = jv::arr(Some(&exps)).to_vec();
        let vars: Vec<(String, f64)> = vec![("x".into(), 10.0), ("y".into(), 2.5)];
        let empty: Vec<(String, f64)> = Vec::new();
        check(
            "describe",
            &Value::Array(vec![
                Value::Array(list.iter().map(|e| describe(e, None).into()).collect()),
                Value::Array(list.iter().map(|e| describe(e, Some(&vars)).into()).collect()),
                Value::Array(list.iter().map(|e| describe(e, Some(&empty)).into()).collect()),
            ]),
            "18e9cb52f7599d32",
        );
        let values = json!({"volume": 120, "area": 50, "size x": 10, "size y": 5, "size z": 0, "mass": null, "bodies": 2, "wall": 1.2});
        check(
            "check",
            &Value::Array(vec![
                Value::Array(check_expects(Some(&exps), Some(&values), Some(&vars))),
                Value::Array(check_expects(Some(&exps), Some(&values), Some(&vars))),
                Value::Array(check_expects(Some(&exps), Some(&values), None)),
                Value::Array(check_expects(
                    Some(&exps),
                    Some(&json!({"volume": 119.999999, "size x": 11.0000000001, "size y": 5, "size z": 0, "bodies": 2, "wall": 1.2})),
                    Some(&vars),
                )),
                Value::Array(check_expects(Some(&exps), Some(&json!({})), Some(&vars))),
                Value::Array(check_expects(None, Some(&values), Some(&vars))),
                Value::Array(check_expects(Some(&json!([])), Some(&values), None)),
            ]),
            "f9aab520ad0a7a0d",
        );
        let more_v = json!([
            {"kind": "volume", "op": "<", "value": 120}, {"kind": "volume", "op": "<=", "value": 120.0000000001}, {"kind": "volume", "op": ">", "value": 119.999},
            {"kind": "volume", "op": ">=", "value": 120.0000000001}, {"kind": "volume", "op": "=", "value": 120.000001}, {"kind": "volume", "op": "=", "value": 120.001},
            {"kind": "volume", "op": "=", "value": 120.000001, "tol": 0}, {"kind": "bodies", "op": "between", "value": 3, "value2": 1}, {"kind": "bodies", "op": "between", "expr": "x", "expr2": "x - 1"},
            {"kind": "volume", "op": "=", "value": 120, "note": "n"}, {"kind": "size x", "op": "<", "expr": "nope + 1"}
        ]);
        let more = Value::Array(clean_expects(Some(&more_v)));
        let mvals = json!({"volume": 120, "bodies": 2, "size x": 10});
        let mvals2 = json!({"volume": 119, "bodies": 2, "size x": 10});
        check(
            "checkMore",
            &Value::Array(vec![
                Value::Array(check_expects(Some(&more), Some(&mvals), Some(&vars))),
                Value::Array(check_expects(Some(&more), Some(&mvals2), Some(&vars))),
                Value::Array(check_expects(Some(&more), Some(&mvals), None)),
            ]),
            "46da687f7b66aeb6",
        );
        let res = check_expects(Some(&more), Some(&mvals2), Some(&vars));
        check("failed", &Value::Array(failed(&res)), "2068ee402d616bb4");
        let names: Vec<String> = vec!["x".into(), "y".into()];
        let sf = Value::Array(vec![
            side_from_text(Some(&json!("")), None),
            side_from_text(Some(&json!("   ")), None),
            side_from_text(Some(&json!("5")), None),
            side_from_text(Some(&json!("1e3")), None),
            side_from_text(Some(&json!("1e13")), None),
            side_from_text(Some(&json!("x + 1")), None),
            side_from_text(Some(&json!("1 +")), None),
            side_from_text(Some(&json!("10 mm")), None),
            side_from_text(Some(&json!(5)), None),
            side_from_text(Some(&Value::Null), None),
            side_from_text(Some(&json!("abc")), None),
            side_from_text(Some(&json!("-2.5")), None),
            side_from_text(Some(&json!("x + y")), Some(&names)),
            side_from_text(Some(&json!("x + z")), Some(&names)),
            side_from_text(Some(&json!("1e12")), None),
            side_from_text(Some(&json!("-1e13")), None),
            side_from_text(Some(&json!("2 * 3")), None),
        ]);
        check("sideFromText", &sf, "f85f32e93a4d48b9");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
