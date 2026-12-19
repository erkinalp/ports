//! Length arithmetic (`lencalc.js`, 0.6 DF.3) against the JS module's own answers (run under node with the same atom
//! and name lookup): the mixed lengths, units and operators, the error codes and positions, name lookup, namesIn and
//! hasArithmetic.

use cc_markup::json::stringify;
use cc_markup::lencalc::{Atom, NameRes, Opt, calc, has_arithmetic, names_in};
use serde_json::{Value, json};

fn is_num(t: &str) -> bool {
    let s = t.trim();
    !s.is_empty() && s.parse::<f64>().is_ok() && s.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
}
fn atom(t: &str) -> Option<Atom> {
    let t = t.trim();
    // feet [inches]
    if let Some(apos) = t.find('\'') {
        let feet_s = &t[..apos];
        let mut rest = t[apos + 1..].trim();
        if let Some(r) = rest.strip_suffix('"') {
            rest = r.trim();
        }
        if rest.starts_with('-') {
            return None;
        }
        let feet: f64 = feet_s.parse().ok()?;
        let inches: f64 = if rest.is_empty() { 0.0 } else { rest.parse().ok()? };
        return Some(Atom { value: feet + inches / 12.0, unit: true });
    }
    if let Some(num) = t.strip_suffix('"') {
        let n: f64 = num.trim().parse().ok()?;
        return Some(Atom { value: n / 12.0, unit: true });
    }
    for (suf, mul) in [("mm", 0.001), ("cm", 0.01), ("m", 1.0), ("in", 0.0254), ("ft", 0.3048), ("foot", 0.3048), ("feet", 0.3048)] {
        if let Some(num) = t.strip_suffix(suf) {
            if let Ok(n) = num.trim().parse::<f64>() {
                return Some(Atom { value: n * mul, unit: true });
            }
        }
    }
    // a mixed number: "4 7/16" or "4-7/16"
    if let Some((w, fr)) = t.split_once(' ').or_else(|| t.split_once('-')) {
        if let (Ok(wh), Some((a, b))) = (w.trim().parse::<f64>(), fr.trim().split_once('/')) {
            if let (Ok(a), Ok(b)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
                if b != 0.0 {
                    return Some(Atom { value: wh + a / b, unit: false });
                }
            }
        }
    }
    if let Some((a, b)) = t.split_once('/') {
        let a: f64 = a.trim().parse().ok()?;
        let b: f64 = b.trim().parse().ok()?;
        if b == 0.0 {
            return None;
        }
        return Some(Atom { value: a / b, unit: false });
    }
    if is_num(t) {
        return Some(Atom { value: t.parse().ok()?, unit: false });
    }
    None
}
fn name(id: &str) -> Option<NameRes> {
    match id {
        "LEN" => Some(NameRes { value: 10.0, unit: true, broken: false }),
        "BROKEN" => Some(NameRes { value: 0.0, unit: false, broken: true }),
        _ => None,
    }
}
fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
fn c(src: &str, plain: f64) -> Value {
    calc(src, &atom, &Opt { plain, ..Opt::default() })
}
fn cn(src: &str) -> Value {
    let f = |id: &str| name(id);
    calc(src, &atom, &Opt { name: Some(&f), ..Opt::default() })
}

#[test]
fn arithmetic_and_units() {
    assert!(same(&c("4+7/16", 1.0), &json!({ "ok": true, "value": 4.4375, "unit": 0, "plain": false })));
    assert!(same(&c("4-7/16", 1.0), &json!({ "ok": true, "value": 4.4375, "unit": 0, "plain": true })));
    assert!(same(&c("4 7/16", 1.0), &json!({ "ok": true, "value": 4.4375, "unit": 0, "plain": true })));
    assert!(same(&c("12'6\" + 3", 1.0), &json!({ "ok": true, "value": 15.5, "unit": 1, "plain": false })));
    assert!(same(&c("2*450mm", 1.0), &json!({ "ok": true, "value": 0.9, "unit": 1, "plain": false })));
    assert!(same(&c("abs(-2')", 1.0), &json!({ "ok": true, "value": 2, "unit": 1, "plain": false })));
    assert!(same(&c("1.5e-3*1000", 1.0), &json!({ "ok": true, "value": 1.5, "unit": 0, "plain": false })));
    assert!(same(&c("2m/3m", 1.0), &json!({ "ok": true, "value": 2.0 / 3.0, "unit": 0, "plain": false })));
    assert!(same(&c("2+3*4", 1.0), &json!({ "ok": true, "value": 14, "unit": 0, "plain": false })));
    assert!(same(&c("12'6\"", 1.0), &json!({ "ok": true, "value": 12.5, "unit": 1, "plain": true })));
}

#[test]
fn errors_say_where() {
    let e = |src: &str| c(src, 1.0);
    assert!(same(&e("(24'-0\")/3"), &json!({ "ok": false, "code": "length", "pos": 1, "text": "24'-0\"" })));
    assert!(same(&e("3/4\""), &json!({ "ok": false, "code": "length", "pos": 0, "text": "3/4\"" })));
    assert!(same(&e("2/0"), &json!({ "ok": false, "code": "divide", "pos": 1, "text": "" })));
    assert!(same(&e("(2"), &json!({ "ok": false, "code": "paren", "pos": 2, "text": "" })));
    assert!(same(&e("2)"), &json!({ "ok": false, "code": "extra", "pos": 1, "text": ")" })));
    assert!(same(&e("foo(2)"), &json!({ "ok": false, "code": "function", "pos": 0, "text": "foo" })));
    assert!(same(&e("*"), &json!({ "ok": false, "code": "char", "pos": 0, "text": "*" })));
    assert!(same(&e("2+"), &json!({ "ok": false, "code": "end", "pos": 2, "text": "" })));
    assert!(same(&e("2m*3m"), &json!({ "ok": false, "code": "area", "pos": 2, "text": "" })));
    assert!(same(&e(""), &json!({ "ok": false, "code": "end", "pos": 0, "text": "" })));
}

#[test]
fn names_and_helpers() {
    assert!(same(&cn("=LEN*2"), &json!({ "ok": true, "value": 20, "unit": 1, "plain": false })));
    assert!(same(&cn("BROKEN"), &json!({ "ok": false, "code": "broken", "pos": 0, "text": "BROKEN" })));
    assert!(same(&cn("NOPE"), &json!({ "ok": false, "code": "name", "pos": 0, "text": "NOPE" })));
    assert!(same(&cn("5"), &json!({ "ok": true, "value": 5, "unit": 0, "plain": true, "number": 5 })));
    let f = |id: &str| name(id);
    let r = calc("5", &atom, &Opt { plain: 2.0, name: Some(&f), ..Opt::default() });
    assert!(same(&r, &json!({ "ok": true, "value": 10, "unit": 0, "plain": true, "number": 5 })));
    assert_eq!(names_in("=LEN + W"), vec!["LEN".to_string(), "W".to_string()]);
    assert!(names_in("2+3").is_empty());
    assert!(names_in("LEN(").is_empty());
    for (s, want) in [("4+7/16", true), ("4 7/16", false), ("12'6\"", false), ("2*450mm", true), ("-5", false), ("(3)", true)] {
        assert_eq!(has_arithmetic(s), want, "hasArithmetic({s})");
    }
}
