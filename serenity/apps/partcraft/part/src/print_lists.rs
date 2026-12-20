//! print-lists.js — printers and materials of the print settings. Ported so far: `MAX`, `KINDS`, `cleanPrinter`,
//! `cleanMaterial`, `cleanChoice` and `choiceNozzle` (what a part file keeps as `printChoice`). The lists file, weights,
//! bed fitting and costs are still open.

use crate::js;
use crate::jv;
use serde_json::Value;

pub const MAX: usize = 200;
pub const KINDS: [&str; 8] = ["PLA", "PETG", "ABS", "ASA", "TPU", "nylon", "resin", "other"];

fn clean_s(v: Option<&Value>) -> String {
    let raw = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js::str_of(Some(x)),
    };
    let mapped: String = raw.chars().map(|c| if c <= '\u{1f}' || c == '\u{7f}' { ' ' } else { c }).collect();
    js::slice16(&js::trim(&mapped), 60)
}

fn num(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= lo && *x <= hi)
}

/// `cleanPrinter(e)`: an untrusted printer entry → the cleaned entry, or null.
pub fn clean_printer(e: Option<&Value>) -> Value {
    let Some(e) = e.filter(|e| e.is_object()) else { return Value::Null };
    let name = clean_s(e.get("name"));
    let bed_ok =
        e.get("bed").and_then(Value::as_array).is_some_and(|b| b.len() == 3 && b.iter().all(|n| num(Some(n), 10.0, 5000.0).is_some()));
    if name.is_empty() || !bed_ok {
        return Value::Null;
    }
    let kind = if e.get("kind").and_then(Value::as_str) == Some("resin") { "resin" } else { "filament" };
    let filtered: Vec<Value> = jv::arr(e.get("nozzles")).iter().filter(|n| num(Some(n), 0.1, 2.0).is_some()).take(8).cloned().collect();
    let mut nozzles: Vec<Value> = Vec::new();
    for n in filtered {
        let x = n.as_f64().unwrap_or(f64::NAN);
        if !nozzles.iter().any(|y| y.as_f64() == Some(x)) {
            nozzles.push(n);
        }
    }
    let def: Option<Value> = match e.get("nozzle").filter(|n| n.is_number()) {
        Some(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if nozzles.iter().any(|y| y.as_f64() == Some(x)) { Some(n.clone()) } else { nozzles.first().cloned() }
        }
        None => nozzles.first().cloned(),
    };
    let mut o = jv::obj(vec![
        ("name", name.into()),
        ("bed", Value::Array(jv::arr(e.get("bed")).to_vec())),
        ("shape", if e.get("shape").and_then(Value::as_str) == Some("round") { "round" } else { "rect" }.into()),
        ("origin", if e.get("origin").and_then(Value::as_str) == Some("centre") { "centre" } else { "frontleft" }.into()),
        ("nozzles", Value::Array(nozzles)),
    ]);
    if let Some(d) = def {
        jv::set(&mut o, "nozzle", d);
    }
    jv::set(&mut o, "kind", kind.into());
    o
}

/// `cleanMaterial(e)`: an untrusted material entry → the cleaned entry, or null.
pub fn clean_material(e: Option<&Value>) -> Value {
    let Some(e) = e.filter(|e| e.is_object()) else { return Value::Null };
    let name = clean_s(e.get("name"));
    let Some(density) = num(e.get("density"), 100.0, 30000.0) else { return Value::Null };
    if name.is_empty() {
        return Value::Null;
    }
    let kind = e.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k)).unwrap_or("other");
    let pick = |k: &str, lo: f64, hi: f64, default: Value| -> Value {
        if num(e.get(k), lo, hi).is_some() { e.get(k).cloned().unwrap_or(default) } else { default }
    };
    jv::obj(vec![
        ("name", name.into()),
        ("kind", kind.into()),
        ("density", e.get("density").cloned().unwrap_or_else(|| jv::num(density))),
        ("price", pick("price", 0.0, 100000.0, jv::unum(0))),
        ("shrink", pick("shrink", 0.0, 20.0, jv::unum(0))),
        ("wall", pick("wall", 0.1, 10.0, jv::num(0.8))),
    ])
}

fn body_id_ok(id: &str) -> bool {
    let b = id.as_bytes();
    (1..=40).contains(&b.len()) && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'.' | b':' | b'-'))
}

/// `cleanChoice(raw)`: what a part file keeps — printer, nozzle, material, bodies `{ id: material }`.
pub fn clean_choice(raw: Option<&Value>) -> Value {
    let Some(raw) = raw.filter(|r| r.is_object() && !r.is_array()) else { return Value::Null };
    let mut out = jv::Obj::new();
    let p = clean_printer(raw.get("printer"));
    if !p.is_null() {
        let mut rest = p.clone();
        jv::del(&mut rest, "nozzle");
        out.insert("printer".into(), rest);
        if num(raw.get("nozzle"), 0.1, 2.0).is_some() {
            out.insert("nozzle".into(), raw.get("nozzle").cloned().unwrap_or(Value::Null));
        } else if let Some(d) = p.get("nozzle") {
            out.insert("nozzle".into(), d.clone());
        }
    }
    let m = clean_material(raw.get("material"));
    if !m.is_null() {
        out.insert("material".into(), m);
    }
    if let Some(bodies) = raw.get("bodies").filter(|b| jv::truthy(Some(b)) && b.is_object()) {
        let mut b = jv::Obj::new();
        if let Some(map) = bodies.as_object() {
            for (id, v) in map.iter().take(2000) {
                if id_ok_body(id) {
                    let c = clean_material(Some(v));
                    if !c.is_null() {
                        b.insert(id.clone(), c);
                    }
                }
            }
        }
        if !b.is_empty() {
            out.insert("bodies".into(), Value::Object(b));
        }
    }
    if out.is_empty() { Value::Null } else { Value::Object(out) }
}

fn id_ok_body(id: &str) -> bool {
    body_id_ok(id)
}

/// `choiceNozzle(kept)`: the nozzle the part is meant for — its own choice, else the printer's default.
pub fn choice_nozzle(kept: Option<&Value>) -> Value {
    fn nn(v: Option<&Value>) -> Option<&Value> {
        v.filter(|x| !x.is_null())
    }
    let n =
        nn(kept.and_then(|k| k.get("nozzle"))).or_else(|| nn(kept.and_then(|k| k.get("printer")).and_then(|p| p.get("nozzle")))).or_else(
            || nn(kept.and_then(|k| k.get("printer")).and_then(|p| p.get("nozzles")).and_then(Value::as_array).and_then(|a| a.first())),
        );
    n.cloned().unwrap_or(Value::Null)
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
    fn part_print_choice_matches_the_js_under_node() {
        // the hashes of `node tests/asm_part_print_choice_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        check(
            "consts",
            &jv::obj(vec![("MAX", jv::unum(MAX)), ("KINDS", Value::Array(KINDS.iter().map(|k| (*k).into()).collect()))]),
            "0d21feea68c6a3ce",
        );
        let pr = |extra: Value| -> Value {
            merge(
                json!({"name": "P1", "bed": [220, 220, 250], "nozzles": [0.4, 0.6, 0.4, 0.8], "nozzle": 0.6, "kind": "filament", "shape": "rect", "origin": "frontleft"}),
                extra,
            )
        };
        let printers = vec![
            json!(null),
            json!({}),
            json!([]),
            json!("x"),
            pr(json!({})),
            pr(json!({"kind": "resin", "shape": "round", "origin": "centre"})),
            pr(json!({"kind": "bad", "shape": "x", "origin": "y"})),
            pr(json!({"name": "  a\u{1}b\u{7f} "})),
            pr(json!({"name": ""})),
            pr(json!({"name": null})),
            pr(json!({"name": 5})),
            pr(json!({"name": "n".repeat(80)})),
            pr(json!({"bed": [220, 220]})),
            pr(json!({"bed": [220, 220, "250"]})),
            pr(json!({"bed": [9.9, 220, 250]})),
            pr(json!({"bed": [220, 2000, 5000]})),
            pr(json!({"bed": [220, 220, 5000.1]})),
            pr(json!({"bed": null})),
            pr(json!({"bed": "220"})),
            pr(json!({"bed": [10, 10, 10]})),
            pr(json!({"nozzles": "x"})),
            pr(json!({"nozzles": null})),
            pr(json!({"nozzles": []})),
            pr(json!({"nozzles": [], "nozzle": 0.4})),
            pr(json!({"nozzles": [0.4, "0.6", 2, 2.1, 0.05, 0.1, 0.2, 0.3, 0.5, 0.7, 0.9, 1.1], "nozzle": 0.5})),
            pr(json!({"nozzles": [0.4, 0.6], "nozzle": 0.8})),
            pr(json!({"nozzles": [0.4, 0.6], "nozzle": "0.6"})),
            pr(json!({"nozzles": [0.4, 0.4, 0.4]})),
            pr(json!({"nozzles": [0.4, 0.6, 0.4]})),
        ];
        check("printers", &Value::Array(printers.iter().map(|p| clean_printer(Some(p))).collect()), "bb108c429a19f2fa");
        let materials = vec![
            json!(null),
            json!({}),
            json!([]),
            json!("x"),
            pr(json!({})),
            json!({"name": "PLA", "kind": "PLA", "density": 1240, "price": 25, "shrink": 0.5, "wall": 0.4}),
            json!({"name": "PetG", "kind": "PETG", "density": 1270}),
            json!({"name": "X", "kind": "unknown", "density": 1500, "price": 0, "shrink": 0, "wall": 0.8}),
            json!({"name": "Min", "kind": "other", "density": 100, "price": 0, "shrink": 0, "wall": 0.1}),
            json!({"name": "Max", "kind": "resin", "density": 30000, "price": 100000, "shrink": 20, "wall": 10}),
            json!({"name": "BadD", "density": 99.9}),
            json!({"name": "BadD2", "density": 30000.1}),
            json!({"name": "D1", "density": "1240"}),
            json!({"name": "M", "density": 1200, "price": -1, "shrink": -1, "wall": 0.05}),
            json!({"name": "M2", "density": 1200, "price": 100001, "shrink": 21, "wall": 11}),
            json!({"name": "  a\u{1}b\u{7f} ", "density": 1200}),
            json!({"name": "  ", "density": 1200}),
            json!({"name": null, "density": 1200}),
            json!({"name": "n".repeat(80), "density": 1200}),
        ];
        check("materials", &Value::Array(materials.iter().map(|m| clean_material(Some(m))).collect()), "e985bc55c30d6296");
        let printer = pr(json!({}));
        let material = json!({"name": "PLA", "kind": "PLA", "density": 1240});
        let choices = vec![
            json!(null),
            json!([]),
            json!("x"),
            json!({}),
            json!({"printer": printer}),
            json!({"printer": printer, "nozzle": 0.5}),
            json!({"printer": printer, "nozzle": 0.05}),
            json!({"printer": pr(json!({"nozzles": [], "nozzle": 0.4})), "nozzle": 0.05}),
            json!({"material": material}),
            json!({"printer": printer, "material": material}),
            json!({"printer": printer, "material": material, "nozzle": 0.4}),
            json!({"bodies": {"b1": material, "bad id!": material, "a.b:c-d_e": material, "x": null, "y": {"name": "PETG", "density": 1270}, "z": {"name": "Bad", "density": 5}}}),
            json!({"bodies": [material]}),
            json!({"bodies": null}),
            json!({"printer": null, "material": null}),
            json!({"nozzle": 0.5}),
            json!({"printer": printer, "bodies": {"f1": material, "f2": {"name": "PETG", "density": 1270, "kind": "PETG"}}}),
        ];
        check("choices", &Value::Array(choices.iter().map(|c| clean_choice(Some(c))).collect()), "1506e82fb3876cd3");
        let cn_cases = vec![
            json!(null),
            json!({}),
            json!({"nozzle": 0.5}),
            json!({"printer": {"nozzle": 0.4}}),
            json!({"printer": {"nozzles": [0.6, 0.8]}}),
            json!({"nozzle": 0, "printer": {"nozzle": 0.4}}),
            json!({"nozzle": null, "printer": {"nozzle": 0.4, "nozzles": [0.6]}}),
            json!({"printer": {"nozzles": []}}),
        ];
        check("choiceNozzle", &Value::Array(cn_cases.iter().map(|k| choice_nozzle(Some(k))).collect()), "a25050b0fcd47489");
        let r = |extra: Value| -> Value {
            let mut o = json!({"format": "partcraft", "version": 2, "name": "P", "features": []});
            if let Some(e) = extra.as_object() {
                for (k, v) in e {
                    jv::set(&mut o, k, v.clone());
                }
            }
            read_part(&o).expect("reads")
        };
        let pc_cases = vec![
            json!(null),
            json!({}),
            json!("x"),
            json!([]),
            json!({"printer": printer}),
            json!({"printer": printer, "material": material, "nozzle": 0.5}),
            json!({"material": {"name": "PLA", "density": 1240}, "bodies": {"b1": material}}),
        ];
        check("partChoice", &Value::Array(pc_cases.into_iter().map(|v| r(json!({"printChoice": v}))).collect()), "dd1c982121c57618");
        let all = r(json!({
            "features": [
                {"id": "f1", "type": "sketch", "name": "S", "plane": {"kind": "base", "name": "top"}, "sketch": {"entities": [], "constraints": []}},
                {"id": "f2", "type": "thread", "name": "T", "form": "iso", "size": "M6", "faces": [], "clearance": 0.15, "followClearance": true}
            ],
            "nozzle": 0.4, "printChoice": {"printer": printer, "material": material, "nozzle": 0.4}, "printClearance": 0.3
        }));
        check("partAll", &all, "b3a881fb56de8390");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
