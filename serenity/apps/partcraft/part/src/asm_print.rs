//! asm-print-plate.js — how an assembly's parts lie for printing (`asm.print`; no file version change), with the
//! `print-lists.js` choices a part keeps: printer / nozzle / material and per-body materials.

use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::HashSet;

pub const KINDS: [&str; 8] = ["PLA", "PETG", "ABS", "ASA", "TPU", "nylon", "resin", "other"];
fn clean(s: &str) -> String {
    let t: String = s.chars().map(|c| if (c as u32) < 0x20 || c as u32 == 0x7f { ' ' } else { c }).collect();
    js::slice16(&js::trim(&t), 60)
}
fn finite(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    jv::as_num(v).filter(|x| x.is_finite() && *x >= lo && *x <= hi)
}

/// `cleanPrinter(e)`: a checked printer entry, or none.
pub fn clean_printer(e: Option<&Value>) -> Option<Value> {
    let e = e.filter(|e| e.is_object())?;
    let name = clean(e.get("name").and_then(Value::as_str).unwrap_or(""));
    let bed =
        e.get("bed").and_then(Value::as_array).filter(|a| a.len() == 3 && a.iter().all(|x| finite(Some(x), 10.0, 5000.0).is_some()))?;
    if name.is_empty() {
        return None;
    }
    let kind = if e.get("kind").and_then(Value::as_str) == Some("resin") { "resin" } else { "filament" };
    let mut nozzles: Vec<f64> = Vec::new();
    for n in jv::arr(e.get("nozzles")).iter().filter_map(|n| finite(Some(n), 0.1, 2.0)) {
        if nozzles.len() >= 8 {
            break;
        }
        if !nozzles.iter().any(|x| *x == n) {
            nozzles.push(n);
        }
    }
    let def = e.get("nozzle").and_then(|x| finite(Some(x), 0.1, 2.0)).filter(|x| nozzles.contains(x)).or_else(|| nozzles.first().copied());
    let mut out = jv::obj(vec![
        ("name", name.into()),
        ("bed", Value::Array(bed.clone())),
        ("shape", if e.get("shape").and_then(Value::as_str) == Some("round") { "round" } else { "rect" }.into()),
        ("origin", if e.get("origin").and_then(Value::as_str) == Some("centre") { "centre" } else { "frontleft" }.into()),
        ("nozzles", jv::nums(&nozzles)),
    ]);
    if let Some(d) = def {
        jv::set(&mut out, "nozzle", jv::num(d));
    }
    jv::set(&mut out, "kind", kind.into());
    Some(out)
}

/// `cleanMaterial(e)`: a checked material entry, or none.
pub fn clean_material(e: Option<&Value>) -> Option<Value> {
    let e = e.filter(|e| e.is_object())?;
    let name = clean(e.get("name").and_then(Value::as_str).unwrap_or(""));
    let density = finite(e.get("density"), 100.0, 30000.0)?;
    if name.is_empty() {
        return None;
    }
    let kind = e.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k)).unwrap_or("other");
    Some(jv::obj(vec![
        ("name", name.into()),
        ("kind", kind.into()),
        ("density", jv::num(density)),
        ("price", jv::num(finite(e.get("price"), 0.0, 100000.0).unwrap_or(0.0))),
        ("shrink", jv::num(finite(e.get("shrink"), 0.0, 20.0).unwrap_or(0.0))),
        ("wall", jv::num(finite(e.get("wall"), 0.1, 10.0).unwrap_or(0.8))),
    ]))
}

/// `cleanChoice(raw)`: what a part keeps — printer (without its default nozzle), nozzle, material, bodies.
pub fn clean_choice(raw: Option<&Value>) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let mut out = jv::obj(vec![]);
    if let Some(mut p) = clean_printer(raw.get("printer")) {
        let def = p.get("nozzle").and_then(|x| finite(Some(x), 0.1, 2.0));
        jv::del(&mut p, "nozzle");
        jv::set(&mut out, "printer", p);
        if let Some(n) = finite(raw.get("nozzle"), 0.1, 2.0) {
            jv::set(&mut out, "nozzle", jv::num(n));
        } else if let Some(d) = def {
            jv::set(&mut out, "nozzle", jv::num(d));
        }
    }
    if let Some(m) = clean_material(raw.get("material")) {
        jv::set(&mut out, "material", m);
    }
    if let Some(bodies) = raw.get("bodies").and_then(Value::as_object) {
        let mut b = jv::Obj::new();
        for (id, v) in bodies.iter().take(2000) {
            let ok = (1..=40).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-'));
            if ok && let Some(c) = clean_material(Some(v)) {
                b.insert(id.clone(), c);
            }
        }
        if !b.is_empty() {
            jv::set(&mut out, "bodies", Value::Object(b));
        }
    }
    out.as_object().is_some_and(|o| !o.is_empty()).then_some(out)
}

fn round_dir(v: &[f64; 3]) -> Option<[f64; 3]> {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l <= 0.0 {
        return None;
    }
    Some([v[0] / l, v[1] / l, v[2] / l])
}

/// `readPrint(raw, partIds)`: the assembly print settings, cleaned; defaults when nothing is given.
pub fn read_print(raw: Option<&Value>, part_ids: Option<&HashSet<String>>) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let mut o =
        jv::obj(vec![("bed", jv::nums(&[220.0, 220.0])), ("gap", jv::num(5.0)), ("copies", "placed".into()), ("parts", jv::obj(vec![]))]);
    if let Some(bed) = raw.get("bed").and_then(Value::as_array)
        && bed.len() == 2
        && bed.iter().all(|v| finite(Some(v), 1.0, 5000.0).is_some())
    {
        jv::set(&mut o, "bed", Value::Array(bed.clone()));
    }
    if let Some(g) = finite(raw.get("gap"), 0.0, 500.0) {
        jv::set(&mut o, "gap", jv::num(g));
    }
    if raw.get("copies").and_then(Value::as_str) == Some("one") {
        jv::set(&mut o, "copies", "one".into());
    }
    if let Some(c) = clean_choice(raw.get("choice")) {
        jv::set(&mut o, "choice", c);
    }
    if let Some(parts) = raw.get("parts").and_then(Value::as_object) {
        let mut out = jv::Obj::new();
        for (k, v) in parts.iter().take(2000) {
            let pid_ok = k.strip_prefix('p').is_some_and(|n| (1..=9).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()));
            if !pid_ok || part_ids.is_some_and(|ids| !ids.contains(k)) || !v.is_object() {
                continue;
            }
            let mut e = jv::obj(vec![]);
            if let Some(d) = v
                .get("down")
                .and_then(Value::as_array)
                .filter(|a| a.len() == 3 && a.iter().all(|x| finite(Some(x), -1.0000001, 1.0000001).is_some()))
                && let (Some(x), Some(y), Some(z)) = (d[0].as_f64(), d[1].as_f64(), d[2].as_f64())
                && x * x + y * y + z * z > 0.25
            {
                jv::set(&mut e, "down", jv::nums(&round_dir(&[x, y, z]).unwrap_or([0.0, 0.0, 0.0])));
            }
            if let Some(t) = v.get("turns").and_then(Value::as_f64).filter(|t| t.fract() == 0.0 && (t % 4.0) != 0.0) {
                let turns = ((t % 4.0) + 4.0) % 4.0;
                jv::set(&mut e, "turns", jv::num(turns));
            }
            if matches!(v.get("skip"), Some(Value::Bool(true))) {
                jv::set(&mut e, "skip", true.into());
            }
            if let Some(m) = clean_material(v.get("material")) {
                jv::set(&mut e, "material", m);
            }
            if e.as_object().is_some_and(|x| !x.is_empty()) {
                out.insert(k.clone(), e);
            }
        }
        jv::set(&mut o, "parts", Value::Object(out));
    }
    Some(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn print_settings_and_choices_clean_like_the_js() {
        let p = clean_printer(Some(&json!({"name":" P ","bed":[220,220,250],"nozzles":[0.4,0.4,0.8],"nozzle":0.6,"kind":"resin"})))
            .unwrap_or(Value::Null);
        assert_eq!(jv::s(&p, "name"), "P");
        assert_eq!(jv::s(&p, "kind"), "resin");
        assert_eq!(jv::n(&p, "nozzle"), 0.4);
        assert_eq!(jv::arr(p.get("nozzles")).len(), 2);
        assert_eq!(clean_printer(Some(&json!({"name":"P","bed":[1,2,3]}))), None);
        let m = clean_material(Some(&json!({"name":"PLA+","kind":"PLA","density":1240,"price":25}))).unwrap_or(Value::Null);
        assert_eq!((jv::s(&m, "kind"), jv::n(&m, "density"), jv::n(&m, "wall")), ("PLA", 1240.0, 0.8));
        let mut ids: HashSet<String> = HashSet::new();
        ids.insert("p1".into());
        let raw = json!({"bed":[200,200],"gap":3,"copies":"one","choice":{"printer":{"name":"P","bed":[220,220,250],"nozzles":[0.4,0.8],"nozzle":0.8},"nozzle":0.4,"material":{"name":"PLA","density":1240}},"parts":{
            "p1":{"down":[0,0,0.8],"turns":6,"skip":true,"material":{"name":"PLA","density":1240}},
            "p9":{"down":[0,0,1]},
            "x1":{"down":[0,0,1]}
        }});
        let got = read_print(Some(&raw), Some(&ids)).unwrap_or(Value::Null);
        assert_eq!(jv::arr(got.get("bed")).first().and_then(Value::as_f64), Some(200.0));
        assert_eq!(jv::s(&got, "copies"), "one");
        assert_eq!(got.get("choice").and_then(|c| c.get("nozzle")).and_then(Value::as_f64), Some(0.4));
        let p1 = got.get("parts").and_then(|p| p.get("p1")).cloned().unwrap_or(Value::Null);
        assert_eq!(jv::arr(p1.get("down")).get(2).and_then(Value::as_f64), Some(1.0));
        assert_eq!(jv::n(&p1, "turns"), 2.0);
        assert!(jv::truthy(p1.get("skip")));
        assert!(got.get("parts").and_then(|p| p.get("p9")).is_none());
        assert!(read_print(Some(&json!("x")), None).is_none());
    }
}
