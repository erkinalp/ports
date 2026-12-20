//! sheet-limits.js — 0.14 MW.294: the Check sheet metal limits table (part.sheetCheck) and its reader. The whole module.

use crate::js;
use crate::jv;
use serde_json::Value;

/// `DEFAULT_ROWS`: the starting rows (factors of ours × thickness, shown with "check with your shop").
pub fn default_rows() -> Value {
    Value::Array(vec![
        jv::obj(vec![("name", "Mild steel".into()), ("r", jv::num(1.0)), ("f", jv::unum(4)), ("h", jv::unum(2))]),
        jv::obj(vec![("name", "Stainless steel".into()), ("r", jv::num(1.5)), ("f", jv::unum(4)), ("h", jv::num(2.5))]),
        jv::obj(vec![("name", "Aluminium".into()), ("r", jv::num(1.0)), ("f", jv::unum(4)), ("h", jv::unum(2))]),
    ])
}

/// `defaultLimits()`: the starting table, no row chosen, no stock size.
pub fn default_limits() -> Value {
    jv::obj(vec![("rows", default_rows()), ("use", jv::unum(0)), ("stock", Value::Null)])
}

fn factor(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= lo && *x <= hi)
}

/// `cleanSheetCheck(j)`: a clean table from untrusted data, or null (the part then uses the starting values).
pub fn clean_sheet_check(j: Option<&Value>) -> Option<Value> {
    let j = j.filter(|j| v_is_obj_like(j))?;
    let mut rows: Vec<Value> = Vec::new();
    for r in jv::arr(j.get("rows")).iter().take(40) {
        if !r.is_object() {
            continue;
        }
        let (Some(_rv), Some(_fv), Some(_hv)) =
            (factor(r.get("r"), 0.0, 100.0), factor(r.get("f"), 0.0, 1000.0), factor(r.get("h"), 0.0, 1000.0))
        else {
            continue;
        };
        let name_raw = match r.get("name") {
            None | Some(Value::Null) => String::new(),
            Some(v) => js::str_of(Some(v)),
        };
        let name: String = name_raw.chars().map(|c| if c <= '\u{1f}' { ' ' } else { c }).collect();
        let name = js::slice16(&name, 60);
        rows.push(jv::obj(vec![
            ("name", name.into()),
            ("r", r.get("r").cloned().unwrap_or(Value::Null)),
            ("f", r.get("f").cloned().unwrap_or(Value::Null)),
            ("h", r.get("h").cloned().unwrap_or(Value::Null)),
        ]));
    }
    if rows.is_empty() {
        return None;
    }
    let stock = j
        .get("stock")
        .filter(|s| jv::truthy(Some(s)))
        .and_then(|s| {
            let ok = factor(s.get("w"), 0.01, 1e6).is_some() && factor(s.get("h"), 0.01, 1e6).is_some();
            if ok {
                Some(jv::obj(vec![("w", s.get("w").cloned().unwrap_or(Value::Null)), ("h", s.get("h").cloned().unwrap_or(Value::Null))]))
            } else {
                None
            }
        })
        .unwrap_or(Value::Null);
    let use_val = j
        .get("use")
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite() && x.fract() == 0.0 && *x >= 0.0 && *x < rows.len() as f64)
        .map_or_else(|| jv::unum(0), jv::num);
    Some(jv::obj(vec![("rows", Value::Array(rows)), ("use", use_val), ("stock", stock)]))
}

fn v_is_obj_like(v: &Value) -> bool {
    matches!(v, Value::Object(_) | Value::Array(_))
}

/// `limitsOf(part)`: the part's table or the starting one.
pub fn limits_of(part: &Value) -> Value {
    match part.get("sheetCheck").filter(|v| jv::truthy(Some(v))) {
        Some(sc) => sc.clone(),
        None => default_limits(),
    }
}

/// `rowOf(limits)`: the chosen row (or the first).
pub fn row_of(limits: &Value) -> Value {
    let rows = jv::arr(limits.get("rows"));
    if let Some(i) = limits.get("use").and_then(Value::as_f64).filter(|x| x.is_finite() && x.fract() == 0.0 && *x >= 0.0) {
        if let Some(r) = rows.get(i as usize) {
            return r.clone();
        }
    }
    rows.first().cloned().unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::make_rules as mr;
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
    fn sheet_limits_and_make_rules_match_the_js_under_node() {
        // the hashes of `node tests/asm_part_sheet_rules_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        check("sheetConsts", &jv::obj(vec![("DEFAULT_ROWS", default_rows()), ("defaults", default_limits())]), "5b6496400e5be7c1");
        let row = |extra: Value| -> Value { merge(json!({"name": "Mild", "r": 1, "f": 4, "h": 2}), extra) };
        let sheet_cases = vec![
            json!(null),
            json!({}),
            json!([]),
            json!("x"),
            json!({"rows": [row(json!({}))], "use": 0}),
            json!({"rows": [row(json!({})), row(json!({"name": "Al", "r": 2.5, "f": 8, "h": 1.2}))], "use": 1}),
            json!({"rows": [row(json!({"name": "  A\u{1}B  ", "r": 0.5, "f": 0, "h": 1000}))], "use": 5}),
            json!({"rows": [row(json!({"r": 0, "f": 0, "h": 0}))], "use": -1}),
            json!({"rows": [row(json!({"name": "x".repeat(80), "r": 100, "f": 1000, "h": 1000}))], "use": 1.5}),
            json!({"rows": [row(json!({"r": 0.1})), row(json!({"r": 100.1})), null, 5, row(json!({"f": 1001})), row(json!({"h": -1})), row(json!({"name": null})), {"name": 5, "r": 1, "f": 1, "h": 1}]}),
            json!({"rows": [row(json!({}))], "stock": {"w": 1000, "h": 500}}),
            json!({"rows": [row(json!({}))], "stock": {"w": 0.01, "h": 1e6}}),
            json!({"rows": [row(json!({}))], "stock": {"w": 0.009, "h": 500}}),
            json!({"rows": [row(json!({}))], "stock": {"w": 100, "h": 1000001}}),
            json!({"rows": [row(json!({}))], "stock": {"w": 100}}),
            json!({"rows": [row(json!({}))], "stock": "x"}),
            json!({"rows": [], "stock": {"w": 10, "h": 10}}),
            json!({"rows": (0..45).map(|i| row(json!({"name": format!("R{i}"), "r": i}))).collect::<Vec<_>>()}),
        ];
        check(
            "sheetClean",
            &Value::Array(sheet_cases.into_iter().map(|c| clean_sheet_check(Some(&c)).unwrap_or(Value::Null)).collect()),
            "17a51aa3b65b5208",
        );
        let lim = json!({"rows": [row(json!({})), row(json!({"name": "B"}))], "use": 1, "stock": null});
        check(
            "sheetHelpers",
            &Value::Array(vec![
                limits_of(&json!({"sheetCheck": lim})),
                limits_of(&json!({})),
                limits_of(&Value::Null),
                row_of(&lim),
                row_of(&json!({"rows": [row(json!({}))], "use": 5})),
                row_of(&default_limits()),
            ]),
            "ed4996203965905e",
        );
        check(
            "rulesConsts",
            &jv::obj(vec![
                ("DIRS", mr::dirs_json()),
                ("DIR_KEYS", Value::Array(mr::DIR_KEYS.iter().map(|k| (*k).into()).collect())),
                ("MAX_SETS", jv::unum(mr::MAX_SETS)),
                ("DEFAULT_SETS", mr::default_sets()),
            ]),
            "4825349d9bf05451",
        );
        let cl = |kind: &str, l: Option<Value>| -> Value { mr::clean_limits(kind, l.as_ref()) };
        check(
            "limits",
            &Value::Array(vec![
                cl("machining", None),
                cl("machining", Some(json!({}))),
                cl(
                    "machining",
                    Some(json!({"cutter": 25.5, "reach": -1, "wall": "x", "depthRatio": 0.05, "dirs": ["+z", "-x", "+z", "bad", 5]})),
                ),
                cl("machining", Some(json!({"cutter": 0, "reach": 20000, "wall": 2000, "depthRatio": 0, "dirs": "fewest"}))),
                cl("machining", Some(json!({"dirs": []}))),
                cl("machining", Some(json!({"dirs": "plus"}))),
                cl("machining", Some(json!({"dirs": null}))),
                cl(
                    "machining",
                    Some(
                        json!({"cutter": null, "reach": null, "wall": null, "depthRatio": null, "dirs": ["+x", "-x", "+y", "-y", "+z", "-z"]}),
                    ),
                ),
                cl("molding", None),
                cl("molding", Some(json!({}))),
                cl("molding", Some(json!({"pull": "-y", "draft": 60, "wallMin": 5, "wallMax": 2, "radius": "x"}))),
                cl("molding", Some(json!({"pull": "bad", "draft": -3, "wallMin": -1, "wallMax": 20000, "radius": 2000}))),
                cl("molding", Some(json!({"pull": null, "draft": null, "wallMin": 0, "wallMax": 1e5}))),
                cl("other", Some(json!({"cutter": 3}))),
            ]),
            "1b22fe1c07955b7e",
        );
        let set = |extra: Value| -> Value { merge(json!({"name": "A", "kind": "machining"}), extra) };
        let sets_cases = vec![
            mr::clean_sets(None),
            mr::clean_sets(Some(&json!({}))),
            mr::clean_sets(Some(&json!([set(json!({})), set(json!({})), set(json!({"name": " A "}))]))),
            mr::clean_sets(Some(&json!([set(json!({"name": "B\u{1}C  ", "limits": {"cutter": 0.5, "dirs": ["+y", "+y", "bad"]}}))]))),
            mr::clean_sets(Some(&json!([
                set(json!({"kind": "bad"})),
                set(json!({"name": ""})),
                null,
                5,
                set(json!({"kind": "molding", "name": "M", "limits": {"pull": "-x", "wallMin": 2, "wallMax": 1}})),
                set(json!({"name": "x".repeat(90)}))
            ]))),
            mr::clean_sets(Some(&json!((0..45).map(|i| set(json!({"name": format!("S{i}")}))).collect::<Vec<_>>()))),
        ];
        check("sets", &Value::Array(sets_cases.into_iter().map(Value::Array).collect()), "80f078034ac39fbe");
        check(
            "allSets",
            &Value::Array(vec![
                Value::Array(mr::all_sets(&json!({}))),
                Value::Array(mr::all_sets(&json!({"makeRules": [set(json!({}))]}))),
                Value::Array(mr::all_sets(
                    &json!({"makeRules": [set(json!({"name": "Machining, general", "limits": {"cutter": 9}})), set(json!({"kind": "molding", "name": "Mine"}))]}),
                )),
                mr::set_by_name(
                    &json!({"makeRules": [set(json!({"name": "Mine", "kind": "molding", "limits": {"pull": "-x"}}))]}),
                    "molding",
                    "Mine",
                ),
                mr::set_by_name(&json!({}), "machining", "Nope"),
                mr::set_by_name(&json!({}), "machining", "Machining, general"),
            ]),
            "2a7eb778bb0d2556",
        );
        let r = |extra: Value| -> Value {
            let mut o = json!({"format": "partcraft", "version": 2, "name": "P", "features": []});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut o, k, v.clone());
                }
            }
            read_part(&o).expect("reads")
        };
        let ps = vec![
            json!(null),
            json!({}),
            json!({"rows": [row(json!({}))]}),
            json!({"rows": [row(json!({})), row(json!({"name": "Al"}))], "use": 1, "stock": {"w": 500, "h": 300}}),
            json!({"rows": []}),
            json!("x"),
        ];
        check("partSheet", &Value::Array(ps.into_iter().map(|v| r(json!({"sheetCheck": v}))).collect()), "0dfe98b65de9a717");
        let pr = vec![
            json!(null),
            json!({}),
            json!([]),
            json!([set(json!({}))]),
            json!([
                set(json!({"name": "Mine", "limits": {"cutter": 0.25}})),
                set(json!({"kind": "molding", "name": "M", "limits": {"pull": "-z"}}))
            ]),
            json!([set(json!({"kind": "bad"}))]),
            json!("x"),
        ];
        check("partRules", &Value::Array(pr.into_iter().map(|v| r(json!({"makeRules": v}))).collect()), "278910f2880a7eac");
        let all = r(json!({
            "codePart": {"template": {"name": "T", "target": {"kind": "standard", "family": "bolt"}, "fields": [{"kind": "text", "text": "M"}]}, "code": "M"},
            "expects": [{"kind": "volume", "op": "=", "value": 100}], "sheetCheck": {"rows": [row(json!({}))]}, "makeRules": [set(json!({}))]
        }));
        check("partAll", &all, "0d8517e493be54a3");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
