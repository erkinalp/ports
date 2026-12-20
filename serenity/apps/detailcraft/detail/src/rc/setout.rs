//! rc/setout.js — bars set out over a length by a rule (cc-rc, 0.14 MW.586). No DOM, no words: refusals are codes.

use crate::js::{num_to_string, round, to_number};
use serde_json::{Value, json};

const EPS: f64 = 1e-9;

/// A setout rule (`{k:'fixed'|'nAt', n}` or `{k:'clear', g}`; max is the default).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    Max,
    Fixed(f64),
    NAt(f64),
    Clear(f64),
}
/// `cleanRule(x)` (None = today's way: `max`).
pub fn clean_rule(x: &Value) -> Option<Rule> {
    if !x.is_object() {
        return None;
    }
    let k = x.get("k").and_then(Value::as_str)?;
    if !["fixed", "max", "nAt", "clear"].contains(&k) || k == "max" {
        return None;
    }
    if k == "clear" {
        let g = x.get("g").map(to_number)?;
        return (g.is_finite() && (0.0..=500.0).contains(&g)).then_some(Rule::Clear(g));
    }
    let n = round(x.get("n").map(to_number).unwrap_or(f64::NAN));
    (n.is_finite() && (1.0..=500.0).contains(&n)).then_some(if k == "fixed" { Rule::Fixed(n) } else { Rule::NAt(n) })
}
/// A cleaned [`Rule`] as the JSON a caller hands back to [`set_out`].
pub fn rule_value(r: Rule) -> Value {
    rule_json(r)
}
fn rule_json(r: Rule) -> Value {
    match r {
        Rule::Max => json!({ "k": "max" }),
        Rule::Fixed(n) => json!({ "k": "fixed", "n": n }),
        Rule::NAt(n) => json!({ "k": "nAt", "n": n }),
        Rule::Clear(g) => json!({ "k": "clear", "g": g }),
    }
}
fn even(n: f64, length: f64) -> Vec<f64> {
    if n == 1.0 {
        return vec![length / 2.0];
    }
    let count = usize::try_from(cc_civil::js::i64_of(n).unwrap_or(0)).unwrap_or(0);
    (0..count).map(|i| length * (i as f64) / (n - 1.0)).collect()
}
/// `setOut(rule, { length, s, db, min })`.
pub fn set_out(rule: Option<&Value>, length: f64, s: f64, db: f64, min: f64) -> Value {
    let r = rule.and_then(clean_rule).unwrap_or(Rule::Max);
    if !length.is_finite() || length < 0.0 {
        return json!({ "ok": false, "code": "length", "vars": { "length": length } });
    }
    let n;
    match r {
        Rule::Max => {
            if !(s > 0.0) {
                return json!({ "ok": false, "code": "rule", "vars": {} });
            }
            n = f64::max(f64::max(min, 2.0), (length / s - EPS).ceil() + 1.0);
        }
        Rule::Fixed(k) => n = k,
        Rule::NAt(k) => {
            if !(s > 0.0) {
                return json!({ "ok": false, "code": "rule", "vars": {} });
            }
            if (k - 1.0) * s > length + 1e-6 {
                return json!({
                    "ok": false, "code": "no-fit",
                    "vars": { "n": k, "s": s, "length": length, "fit": (length / s + 1e-9).floor() + 1.0 }
                });
            }
            if k < min {
                return json!({ "ok": false, "code": "few", "vars": { "n": k, "min": min } });
            }
            let count = usize::try_from(cc_civil::js::i64_of(k).unwrap_or(0)).unwrap_or(0);
            let pos: Vec<f64> = (0..count).map(|i| (i as f64) * s).collect();
            return json!({
                "ok": true, "n": k, "spacing": if k > 1.0 { s } else { 0.0 }, "pos": pos, "rule": rule_json(r)
            });
        }
        Rule::Clear(g) => {
            let pitch = g + db;
            n = if pitch > 0.0 { (length / pitch + 1e-9).floor() + 1.0 } else { 2.0 };
            if n < 2.0 && min >= 2.0 {
                return json!({ "ok": false, "code": "no-gap", "vars": { "g": g, "db": db, "length": length } });
            }
        }
    }
    if n < min {
        return json!({ "ok": false, "code": "few", "vars": { "n": n, "min": min } });
    }
    json!({
        "ok": true, "n": n, "spacing": if n > 1.0 { length / (n - 1.0) } else { 0.0 },
        "pos": even(n, length), "rule": rule_json(r)
    })
}
/// A number as the JS would write it inside a refusal/placement message (kept for callers).
pub fn fmt_n(v: f64) -> String {
    num_to_string(v)
}
