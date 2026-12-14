//! frame/combos-asce7.js — ASCE 7 chapter 2 load combinations, LRFD (2.3) and ASD (2.4), with the wind and seismic
//! cases of the panel (0.9 SU.1056b). DOM-free, imports nothing. An aid until an engineer has reviewed it.

use crate::js::{round, string_of, truthy};
use serde_json::{Value, json};

fn r6(v: f64) -> f64 {
    round(v * 1e6) / 1e6
}

#[derive(Clone)]
struct Case {
    id: String,
    name: String,
    kind: String,
}
fn cases_of(v: &Value) -> Vec<Case> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|c| Case {
            id: string_of(c.get("id")),
            name: string_of(c.get("name")),
            kind: c.get("kind").and_then(Value::as_str).unwrap_or("").to_string(),
        })
        .collect()
}
fn by_kind(cases: &[Case], kind: &str) -> Vec<Case> {
    cases.iter().filter(|c| c.kind == kind).cloned().collect()
}

struct Row {
    clause: String,
    limit: Option<&'static str>,
    terms: Vec<(String, f64)>,
    names: Vec<String>,
}

fn push(
    rows: &mut Vec<Row>,
    seen: &mut Vec<String>,
    clause: &str,
    limit: Option<&'static str>,
    terms: Vec<(String, f64)>,
    names: Vec<String>,
) {
    let mut t = Vec::new();
    for (c, f) in terms {
        let v = r6(f);
        if v != 0.0 {
            t.push((c, v));
        }
    }
    if t.is_empty() {
        return;
    }
    let mut sorted: Vec<String> = t.iter().map(|(c, f)| format!("{}*{}", c, crate::js::num_to_string(*f))).collect();
    sorted.sort();
    let key = format!("{}|{}|{}", limit.unwrap_or("null"), clause, sorted.join("+"));
    if seen.contains(&key) {
        return;
    }
    seen.push(key);
    rows.push(Row { clause: clause.to_string(), limit, terms: t, names });
}
fn dead(d: &[Case], f: f64) -> Vec<(String, f64)> {
    d.iter().map(|c| (c.id.clone(), f)).collect()
}
fn live(l: &[Case], f: f64) -> Vec<(String, f64)> {
    l.iter().map(|c| (c.id.clone(), f)).collect()
}
fn lrs(c: &Case, f: f64) -> Vec<(String, f64)> {
    vec![(c.id.clone(), f)]
}
fn extend(a: &mut Vec<(String, f64)>, b: Vec<(String, f64)>) {
    a.extend(b);
}

fn clause_step(clause: &str) -> Option<String> {
    let open = clause.find('(')?;
    let rest = clause.get(open + 1..)?;
    let mut out = String::new();
    for ch in rest.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            break;
        }
    }
    if out.is_empty() { None } else { Some(format!("({out})")) }
}

/// `asce7Combos(cases, { method, SDS, rho, Omega0, vertical, prefix })`.
pub fn asce7_combos(cases: &Value, opts: &Value) -> Value {
    let cases = cases_of(cases);
    let method = opts.get("method").and_then(Value::as_str).unwrap_or("lrfd");
    let method = if method == "asd" { "asd" } else { "lrfd" };
    let sds = opts.get("SDS").and_then(Value::as_f64).unwrap_or(0.0);
    let rho = opts.get("rho").and_then(Value::as_f64).unwrap_or(1.0);
    let omega = opts.get("Omega0").and_then(Value::as_f64).filter(|v| truthy(Some(&json!(v))));
    let vertical = match opts.get("vertical") {
        Some(v) => truthy(Some(v)),
        None => true,
    };
    let prefix = opts.get("prefix").and_then(Value::as_str).unwrap_or("A7-");
    let mut warnings: Vec<Value> = Vec::new();
    let d = by_kind(&cases, "dead");
    let l = by_kind(&cases, "live");
    let mut lrs_all = by_kind(&cases, "roof");
    lrs_all.extend(by_kind(&cases, "snow"));
    let s = by_kind(&cases, "snow");
    let w = by_kind(&cases, "wind");
    let e = by_kind(&cases, "seismic");
    if cases.iter().any(|c| c.kind == "other") {
        warnings.push(json!({ "code": "other-skipped" }));
    }
    if d.is_empty() {
        warnings.push(json!({ "code": "no-dead" }));
    }
    if !e.is_empty() && !(sds > 0.0) && vertical {
        warnings.push(json!({ "code": "no-sds" }));
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let ev = if vertical { 0.2 * sds } else { 0.0 };
    let std_name = if method == "lrfd" { "ASCE 7 2.3.1" } else { "ASCE 7 2.4.1" };
    let seismic = |rows: &mut Vec<Row>,
                   seen: &mut Vec<String>,
                   dfac: f64,
                   efac: f64,
                   extra: Vec<(String, f64)>,
                   lim: Option<&'static str>,
                   clause: &str| {
        for c in &e {
            for sg in [1.0, -1.0] {
                let mut terms = dead(&d, dfac);
                terms.push((c.id.clone(), sg * efac));
                terms.extend(extra.clone());
                let name = format!("{} {}", c.name, if sg > 0.0 { "+" } else { "−" });
                push(rows, seen, clause, lim, terms, vec![name]);
            }
        }
    };
    if method == "lrfd" {
        push(&mut rows, &mut seen, &format!("{std_name} (1)"), Some("strength"), dead(&d, 1.4), Vec::new());
        let mut t = dead(&d, 1.2);
        extend(&mut t, live(&l, 1.6));
        push(&mut rows, &mut seen, &format!("{std_name} (2)"), Some("strength"), t, Vec::new());
        let lrs_pick: Vec<Option<&Case>> = if lrs_all.is_empty() { vec![None] } else { lrs_all.iter().map(Some).collect() };
        for x in &lrs_pick {
            let mut t = dead(&d, 1.2);
            extend(&mut t, live(&l, 1.6));
            if let Some(x) = x {
                extend(&mut t, lrs(x, 0.5));
            }
            push(
                &mut rows,
                &mut seen,
                &format!("{std_name} (2)"),
                Some("strength"),
                t,
                x.map(|c| vec![c.name.clone()]).unwrap_or_default(),
            );
            if let Some(x) = x {
                let mut t = dead(&d, 1.2);
                extend(&mut t, lrs(x, 1.6));
                extend(&mut t, live(&l, 1.0));
                push(&mut rows, &mut seen, &format!("{std_name} (3)"), Some("strength"), t, vec![x.name.clone()]);
                for ww in &w {
                    let mut t = dead(&d, 1.2);
                    extend(&mut t, lrs(x, 1.6));
                    t.push((ww.id.clone(), 0.5));
                    push(&mut rows, &mut seen, &format!("{std_name} (3)"), Some("strength"), t, vec![x.name.clone(), ww.name.clone()]);
                }
                for ww in &w {
                    let mut t = dead(&d, 1.2);
                    t.push((ww.id.clone(), 1.0));
                    extend(&mut t, live(&l, 1.0));
                    extend(&mut t, lrs(x, 0.5));
                    push(&mut rows, &mut seen, &format!("{std_name} (4)"), Some("strength"), t, vec![ww.name.clone(), x.name.clone()]);
                }
            }
        }
        for ww in &w {
            let mut t = dead(&d, 1.2);
            t.push((ww.id.clone(), 1.0));
            extend(&mut t, live(&l, 1.0));
            push(&mut rows, &mut seen, &format!("{std_name} (4)"), Some("strength"), t, vec![ww.name.clone()]);
            let mut t = dead(&d, 0.9);
            t.push((ww.id.clone(), 1.0));
            push(&mut rows, &mut seen, &format!("{std_name} (6)"), Some("strength"), t, vec![ww.name.clone()]);
        }
        let snow_pick: Vec<Option<&Case>> = if s.is_empty() { vec![None] } else { s.iter().map(Some).collect() };
        for ss in snow_pick {
            let mut ex = live(&l, 1.0);
            if let Some(ss) = ss {
                ex.push((ss.id.clone(), 0.2));
            }
            seismic(&mut rows, &mut seen, 1.2 + ev, rho, ex.clone(), Some("strength"), "ASCE 7 2.3.6 (5) 1.2D + Ev + Eh + L + 0.2S");
            if let Some(o) = omega {
                seismic(&mut rows, &mut seen, 1.2 + ev, o, ex.clone(), None, "ASCE 7 overstrength (5) 1.2D + Ev + Em + L + 0.2S");
            }
        }
        seismic(&mut rows, &mut seen, 0.9 - ev, rho, Vec::new(), Some("strength"), "ASCE 7 2.3.6 (7) 0.9D − Ev + Eh");
        if let Some(o) = omega {
            seismic(&mut rows, &mut seen, 0.9 - ev, o, Vec::new(), None, "ASCE 7 overstrength (7) 0.9D − Ev + Em");
        }
    } else {
        push(&mut rows, &mut seen, &format!("{std_name} (1)"), None, dead(&d, 1.0), Vec::new());
        let mut t = dead(&d, 1.0);
        extend(&mut t, live(&l, 1.0));
        push(&mut rows, &mut seen, &format!("{std_name} (2)"), None, t, Vec::new());
        for x in &lrs_all {
            let mut t = dead(&d, 1.0);
            extend(&mut t, lrs(x, 1.0));
            push(&mut rows, &mut seen, &format!("{std_name} (3)"), None, t, vec![x.name.clone()]);
            let mut t = dead(&d, 1.0);
            extend(&mut t, live(&l, 0.75));
            extend(&mut t, lrs(x, 0.75));
            push(&mut rows, &mut seen, &format!("{std_name} (4)"), None, t, vec![x.name.clone()]);
            for ww in &w {
                let mut t = dead(&d, 1.0);
                extend(&mut t, live(&l, 0.75));
                t.push((ww.id.clone(), 0.75 * 0.6));
                extend(&mut t, lrs(x, 0.75));
                push(&mut rows, &mut seen, &format!("{std_name} (6a)"), None, t, vec![ww.name.clone(), x.name.clone()]);
            }
        }
        let mut t = dead(&d, 1.0);
        extend(&mut t, live(&l, 0.75));
        push(&mut rows, &mut seen, &format!("{std_name} (4)"), None, t, Vec::new());
        for ww in &w {
            let mut t = dead(&d, 1.0);
            t.push((ww.id.clone(), 0.6));
            push(&mut rows, &mut seen, &format!("{std_name} (5)"), None, t, vec![ww.name.clone()]);
            let mut t = dead(&d, 1.0);
            extend(&mut t, live(&l, 0.75));
            t.push((ww.id.clone(), 0.75 * 0.6));
            push(&mut rows, &mut seen, &format!("{std_name} (6a)"), None, t, vec![ww.name.clone()]);
            let mut t = dead(&d, 0.6);
            t.push((ww.id.clone(), 0.6));
            push(&mut rows, &mut seen, &format!("{std_name} (7)"), None, t, vec![ww.name.clone()]);
        }
        seismic(&mut rows, &mut seen, 1.0 + 0.7 * ev, 0.7 * rho, Vec::new(), None, "ASCE 7 2.4.5 (5) D + 0.7 Ev + 0.7 Eh");
        let snow_pick: Vec<Option<&Case>> = if s.is_empty() { vec![None] } else { s.iter().map(Some).collect() };
        for ss in snow_pick {
            let mut ex = live(&l, 0.75);
            if let Some(ss) = ss {
                ex.push((ss.id.clone(), 0.75));
            }
            seismic(
                &mut rows,
                &mut seen,
                1.0 + 0.75 * 0.7 * ev,
                0.75 * 0.7 * rho,
                ex,
                None,
                "ASCE 7 2.4.5 (6b) D + 0.75 L + 0.75 (0.7 E) + 0.75 S",
            );
        }
        seismic(&mut rows, &mut seen, 0.6 - 0.7 * ev, 0.7 * rho, Vec::new(), None, "ASCE 7 2.4.5 (8) 0.6D − 0.7 Ev + 0.7 Eh");
        if let Some(o) = omega {
            seismic(&mut rows, &mut seen, 1.0 + 0.7 * ev, 0.7 * o, Vec::new(), None, "ASCE 7 overstrength D + 0.7 Ev + 0.7 Em");
            seismic(&mut rows, &mut seen, 0.6 - 0.7 * ev, 0.7 * o, Vec::new(), None, "ASCE 7 overstrength 0.6D − 0.7 Ev + 0.7 Em");
        }
    }
    let tag = if method == "lrfd" { "LRFD" } else { "ASD" };
    let mut combos = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let step = clause_step(&r.clause);
        let mut name = format!(
            "{}{}{}{}",
            tag,
            if r.clause.contains("overstrength") { " Ω0" } else { "" },
            step.map(|s| format!(" {s}")).unwrap_or_default(),
            if r.names.is_empty() { String::new() } else { format!(" · {}", r.names.join(" + ")) }
        );
        if r.names.is_empty() {
            name = name.trim_end().to_string();
        }
        let factors: Vec<Value> = r.terms.iter().map(|(c, f)| json!({ "case": c, "f": f })).collect();
        let mut cb = serde_json::Map::new();
        cb.insert("id".into(), json!(format!("{prefix}{}", i + 1)));
        cb.insert("name".into(), json!(name));
        cb.insert("factors".into(), Value::Array(factors));
        cb.insert("clause".into(), json!(r.clause));
        if let Some(lim) = r.limit {
            cb.insert("limit".into(), json!(lim));
        }
        combos.push(Value::Object(cb));
    }
    json!({ "combos": combos, "warnings": warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn has(r: &Value, f: &[(&str, f64)]) -> bool {
        r.get("combos").and_then(Value::as_array).is_some_and(|a| {
            a.iter().any(|c| {
                let m: Vec<(String, f64)> = c
                    .get("factors")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|x| Some((x.get("case")?.as_str()?.to_string(), x.get("f")?.as_f64()?)))
                    .collect();
                m.len() == f.len() && f.iter().all(|(k, v)| m.iter().any(|(mk, mv)| mk == k && (mv - v).abs() < 1e-9))
            })
        })
    }
    #[test]
    fn lrfd_and_asd_combinations() {
        let cases = json!([
            { "id": "D", "name": "Dead", "kind": "dead" }, { "id": "L", "name": "Live", "kind": "live" },
            { "id": "S", "name": "Snow", "kind": "snow" }, { "id": "W1", "name": "W+X", "kind": "wind" },
            { "id": "E1", "name": "EX1", "kind": "seismic" }
        ]);
        let lr = asce7_combos(&cases, &json!({ "method": "lrfd", "SDS": 1, "rho": 1, "Omega0": 3 }));
        assert!(has(&lr, &[("D", 1.4)]));
        assert!(has(&lr, &[("D", 1.2), ("L", 1.6), ("S", 0.5)]));
        assert!(has(&lr, &[("D", 1.2), ("S", 1.6), ("L", 1.0)]));
        assert!(has(&lr, &[("D", 1.2), ("S", 1.6), ("W1", 0.5)]));
        assert!(has(&lr, &[("D", 1.2), ("W1", 1.0), ("L", 1.0), ("S", 0.5)]));
        assert!(has(&lr, &[("D", 0.9), ("W1", 1.0)]));
        assert!(has(&lr, &[("D", 1.4), ("E1", 1.0), ("L", 1.0), ("S", 0.2)]));
        assert!(has(&lr, &[("D", 0.7), ("E1", 1.0)]));
        assert!(has(&lr, &[("D", 0.7), ("E1", -1.0)]));
        assert!(has(&lr, &[("D", 1.4), ("E1", 3.0), ("L", 1.0), ("S", 0.2)]));
        assert!(has(&lr, &[("D", 0.7), ("E1", 3.0)]));
        assert!(
            lr["combos"].as_array().is_some_and(|a| a
                .iter()
                .all(|c| c.get("limit").is_none() || !c["clause"].as_str().unwrap_or("").contains("overstrength")))
        );
        let lr13 = asce7_combos(&cases, &json!({ "method": "lrfd", "SDS": 0.8, "rho": 1.3 }));
        assert!(has(&lr13, &[("D", 1.36), ("E1", 1.3), ("L", 1.0), ("S", 0.2)]));
        assert!(has(&lr13, &[("D", 0.74), ("E1", 1.3)]));
        let ad = asce7_combos(&cases, &json!({ "method": "asd", "SDS": 1, "rho": 1, "Omega0": 3 }));
        assert!(has(&ad, &[("D", 1.0)]));
        assert!(has(&ad, &[("D", 1.0), ("L", 1.0)]));
        assert!(has(&ad, &[("D", 1.0), ("S", 1.0)]));
        assert!(has(&ad, &[("D", 1.0), ("L", 0.75), ("S", 0.75)]));
        assert!(has(&ad, &[("D", 1.0), ("W1", 0.6)]));
        assert!(has(&ad, &[("D", 0.6), ("W1", 0.6)]));
        assert!(has(&ad, &[("D", 1.14), ("E1", 0.7)]));
        assert!(has(&ad, &[("D", 0.46), ("E1", 0.7)]));
        assert!(has(&ad, &[("D", 1.105), ("E1", 0.525), ("L", 0.75), ("S", 0.75)]));
        assert!(has(&ad, &[("D", 1.0), ("L", 0.75), ("W1", 0.45), ("S", 0.75)]));
        assert!(
            ad["combos"]
                .as_array()
                .is_some_and(|a| a.iter().all(|c| c.get("limit").is_none() && c["id"].as_str().is_some_and(|s| s.starts_with("A7-"))))
        );
        let w = asce7_combos(&json!([{ "id": "D", "name": "D", "kind": "dead" }, { "id": "X", "name": "X", "kind": "other" }]), &json!({}));
        assert!(w["warnings"].as_array().is_some_and(|a| a.iter().any(|x| x["code"] == json!("other-skipped"))));
        let z = asce7_combos(&cases, &json!({ "method": "lrfd", "SDS": 1, "vertical": false }));
        assert!(has(&z, &[("D", 1.2), ("E1", 1.0), ("L", 1.0), ("S", 0.2)]));
        assert!(has(&z, &[("D", 0.9), ("E1", 1.0)]));
        assert!(lr["combos"].as_array().is_some_and(|a| a.len() > 10));
    }
}
