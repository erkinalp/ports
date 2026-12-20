//! erection.js — the erection plan behind the erection movie (0.8 round 2, EG.72). This first slice ports the crane
//! setup and capacity rules (`emptySetup`, `cleanChart`, `capacityAt`, `cleanCrane`, `cleanSetup`); picks/sequence/plan,
//! problems and the movie data follow.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]

use crate::js::num as jsnum;
use serde_json::{Value, json};

/// `SETUP_DEFAULTS`.
pub fn setup_defaults() -> Value {
    json!({ "laydownGap": 6000, "riggingPct": 5, "headroom": 1500, "limit": 0.85, "clearance": 500 })
}
/// `CRANE_DEFAULTS`.
pub fn crane_defaults() -> Value {
    json!({ "speed": 20, "hookMin": 4, "setMin": 8, "releaseMin": 2, "deductKg": 0 })
}
/// `emptySetup()`.
pub fn empty_setup() -> Value {
    let mut m = setup_defaults().as_object().cloned().unwrap_or_default();
    m.insert("cranes".into(), json!([]));
    m.insert("laydown".into(), Value::Null);
    Value::Object(m)
}
/// `cleanChart(rows)`: numbers only, sorted by radius, capacity not rising with radius, at most 200.
pub fn clean_chart(rows: &Value) -> Vec<Value> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for r in rows.as_array().into_iter().flatten() {
        let radius = jsnum(r.get("radius"));
        let kg = jsnum(r.get("kg"));
        if radius.is_finite() && kg.is_finite() && radius > 0.0 && radius <= 500.0 && (0.0..=5e6).contains(&kg) {
            out.push((radius, kg));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    for i in 1..out.len() {
        if out[i].1 > out[i - 1].1 {
            out[i].1 = out[i - 1].1;
        }
    }
    out.truncate(200);
    out.into_iter().map(|(radius, kg)| json!({ "radius": radius, "kg": kg })).collect()
}
/// `capacityAt(chart, radiusM)`: the chart's capacity at a radius (farther row, never interpolated up; 0 past the end).
pub fn capacity_at(chart: &[Value], radius_m: f64) -> f64 {
    if chart.is_empty() || !(radius_m >= 0.0) {
        return 0.0;
    }
    let last = chart.last().and_then(|r| r.get("radius")).and_then(Value::as_f64).unwrap_or(0.0);
    if radius_m > last + 1e-9 {
        return 0.0;
    }
    for row in chart {
        let radius = row.get("radius").and_then(Value::as_f64).unwrap_or(0.0);
        if radius_m <= radius + 1e-9 {
            return row.get("kg").and_then(Value::as_f64).unwrap_or(0.0);
        }
    }
    0.0
}
/// `cleanCrane(c, i)`.
pub fn clean_crane(c: &Value, i: usize) -> Value {
    let numd = |v: Option<&Value>, d: f64, lo: f64, hi: f64| -> f64 {
        let n = jsnum(v);
        if n.is_finite() && n >= lo && n <= hi { n } else { d }
    };
    let at = match c.get("at").and_then(Value::as_array).filter(|a| a.len() >= 2 && a.iter().take(2).all(|v| jsnum(Some(v)).is_finite())) {
        Some(a) => [jsnum(a.first()), jsnum(a.get(1))],
        None => [0.0, 0.0],
    };
    let id_raw = c.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("c{}", i + 1));
    let name = c.get("name").and_then(Value::as_str).unwrap_or("");
    let cran = crane_defaults();
    let g = |k: &str| cran.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    json!({
        "id": id_raw.chars().take(40).collect::<String>(),
        "name": name.chars().take(80).collect::<String>(),
        "at": at,
        "chart": clean_chart(c.get("chart").unwrap_or(&Value::Null)),
        "hookHeight": numd(c.get("hookHeight"), 0.0, 0.0, 500000.0),
        "deductKg": numd(c.get("deductKg"), g("deductKg"), 0.0, 5e6),
        "speed": numd(c.get("speed"), g("speed"), 0.5, 600.0),
        "hookMin": numd(c.get("hookMin"), g("hookMin"), 0.0, 600.0),
        "setMin": numd(c.get("setMin"), g("setMin"), 0.0, 6000.0),
        "releaseMin": numd(c.get("releaseMin"), g("releaseMin"), 0.0, 600.0)
    })
}
/// `cleanSetup(s)`: cranes (at most 8), laydown, rigging and limit clean.
pub fn clean_setup(s: Option<&Value>) -> Value {
    let s = s.unwrap_or(&Value::Null);
    let numd = |v: Option<&Value>, d: f64, lo: f64, hi: f64| -> f64 {
        let n = jsnum(v);
        if n.is_finite() && n >= lo && n <= hi { n } else { d }
    };
    let ld =
        match s.get("laydown").and_then(Value::as_array).filter(|a| a.len() >= 2 && a.iter().take(2).all(|v| jsnum(Some(v)).is_finite())) {
            Some(a) => json!([jsnum(a.first()), jsnum(a.get(1))]),
            None => Value::Null,
        };
    let d = setup_defaults();
    let g = |k: &str| d.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let cranes: Vec<Value> =
        s.get("cranes").and_then(Value::as_array).into_iter().flatten().take(8).enumerate().map(|(i, c)| clean_crane(c, i)).collect();
    json!({
        "cranes": cranes,
        "laydown": ld,
        "laydownGap": numd(s.get("laydownGap"), g("laydownGap"), 0.0, 200000.0),
        "riggingPct": numd(s.get("riggingPct"), g("riggingPct"), 0.0, 100.0),
        "headroom": numd(s.get("headroom"), g("headroom"), 0.0, 50000.0),
        "limit": numd(s.get("limit"), g("limit"), 0.1, 1.0),
        "clearance": numd(s.get("clearance"), g("clearance"), 0.0, 50000.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn erection_setup_and_capacity() {
        let chart = clean_chart(&json!([
            { "radius": 30, "kg": 1000 }, { "radius": 10, "kg": 500 }, { "radius": 20, "kg": 2000 },
            { "radius": 600, "kg": 1 }, { "radius": 0, "kg": 5 }
        ]));
        assert_eq!(
            chart,
            vec![json!({ "radius": 10.0, "kg": 500.0 }), json!({ "radius": 20.0, "kg": 500.0 }), json!({ "radius": 30.0, "kg": 500.0 })]
        );
        assert_eq!(capacity_at(&chart, 5.0), 500.0);
        assert_eq!(capacity_at(&chart, 15.0), 500.0);
        assert_eq!(capacity_at(&chart, 30.0), 500.0);
        assert_eq!(capacity_at(&chart, 31.0), 0.0);
        assert_eq!(capacity_at(&chart, 0.0), 500.0);
        let setup = clean_setup(Some(&json!({
            "cranes": [{ "id": "a", "name": "Crane A", "at": [0, 0], "chart": [{ "radius": 10, "kg": 5000 }, { "radius": 30, "kg": 1000 }], "hookHeight": 20000 }],
            "laydown": [5000, 0], "lead": 1, "limit": 2, "riggingPct": 5
        })));
        assert_eq!(setup["cranes"][0]["id"], json!("a"));
        assert_eq!(setup["cranes"][0]["name"], json!("Crane A"));
        assert_eq!(setup["cranes"][0]["hookHeight"].as_f64(), Some(20000.0));
        assert_eq!(setup["cranes"][0]["deductKg"].as_f64(), Some(0.0));
        assert_eq!(setup["cranes"][0]["speed"].as_f64(), Some(20.0));
        assert_eq!(setup["cranes"][0]["hookMin"].as_f64(), Some(4.0));
        assert_eq!(setup["cranes"][0]["setMin"].as_f64(), Some(8.0));
        assert_eq!(setup["cranes"][0]["releaseMin"].as_f64(), Some(2.0));
        assert_eq!(setup["laydown"], json!([5000.0, 0.0]));
        assert_eq!(setup["laydownGap"].as_f64(), Some(6000.0));
        assert_eq!(setup["riggingPct"].as_f64(), Some(5.0));
        assert_eq!(setup["headroom"].as_f64(), Some(1500.0));
        assert_eq!(setup["limit"].as_f64(), Some(0.85));
        assert_eq!(setup["clearance"].as_f64(), Some(500.0));
        assert_eq!(empty_setup()["cranes"], json!([]));
    }
}

// ---- erectionProblems / movieData (the problems list and the movie player's data) ----
fn er_round(v: f64) -> f64 {
    crate::js::round(v)
}
fn er_r1(v: f64) -> f64 {
    er_round(v * 10.0) / 10.0
}
fn er_r2(v: f64) -> f64 {
    er_round(v * 100.0) / 100.0
}
fn er_jn(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 { serde_json::json!(v as i64) } else { serde_json::json!(v) }
}
fn er_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{v}") }
}
fn er_round_map(v: Option<&Value>) -> Value {
    Value::Array(v.and_then(Value::as_array).into_iter().flatten().map(|x| er_jn(er_round(x.as_f64().unwrap_or(0.0)))).collect())
}

/// `erectionProblems(pl, { labelOf, t })`: the plan's problems (out/over/high/hook/order/loose/nocrane).
pub fn erection_problems(
    pl: &Value,
    label_of: Option<&dyn Fn(&str) -> String>,
    t: Option<&dyn Fn(&str, Option<&Value>) -> String>,
) -> Vec<Value> {
    use serde_json::{Map, Value, json};
    let mut out: Vec<Value> = Vec::new();
    let source = json!({ "kind": "engine", "name": "detailcraft.erection" });
    let say = |key: &str, vars: &Value, fallback: String| -> String {
        match t {
            Some(f) => f(key, Some(vars)),
            None => fallback,
        }
    };
    let picks = pl.get("picks").and_then(Value::as_array).cloned().unwrap_or_default();
    let issues = pl.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    if issues.iter().any(|i| i.get("code").and_then(Value::as_str) == Some("erect.nocrane")) {
        out.push(json!({
            "id": "erect:nocrane", "code": "erect.nocrane", "severity": "note",
            "msg": { "key": "erect.prob.nocrane", "vars": {} },
            "text": say("erect.prob.nocrane", &json!({}), "No crane with a load chart is entered.".to_string()),
            "about": [], "source": source
        }));
        return out;
    }
    let label = |id: &str| -> String {
        match label_of {
            Some(f) => f(id),
            None => picks
                .iter()
                .find(|p| p.get("id").and_then(Value::as_str) == Some(id))
                .and_then(|p| p.get("mark"))
                .and_then(Value::as_str)
                .map(|s| if s.is_empty() { id.to_string() } else { s.to_string() })
                .unwrap_or_else(|| id.to_string()),
        }
    };
    let cranes = pl.get("cranes").and_then(Value::as_array).cloned().unwrap_or_default();
    let crane_of = |p: &Value| -> Option<Value> {
        let cid = p.get("crane").and_then(Value::as_str)?;
        cranes.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(cid)).cloned()
    };
    let limit = pl.pointer("/setup/limit").and_then(Value::as_f64).unwrap_or(0.0);
    for p in &picks {
        let id = p.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let mark = label(&id);
        let about = json!([{ "kind": "member", "id": id, "label": mark }]);
        let vars = json!({
            "mark": mark,
            "kg": er_jn(er_round(p.get("weight").and_then(Value::as_f64).unwrap_or(f64::NAN))),
            "load": er_round(p.get("load").and_then(Value::as_f64).unwrap_or(f64::NAN)) as i64,
            "r": er_r1(p.get("radius").and_then(Value::as_f64).unwrap_or(0.0)),
            "cap": er_round(p.get("capacity").and_then(Value::as_f64).unwrap_or(0.0)) as i64,
            "pct": er_round(p.get("util").and_then(Value::as_f64).unwrap_or(0.0) * 100.0) as i64,
            "limit": er_round(limit * 100.0) as i64,
            "hook": er_round(p.get("hookNeed").and_then(Value::as_f64).unwrap_or(0.0) / 10.0) / 100.0
        });
        let mk = |code: &str, severity: &str, key: &str, text: String, req: Option<Value>, found: Option<Value>| -> Value {
            let mut o = Map::new();
            o.insert("id".into(), json!(format!("erect:{code}:{id}")));
            o.insert("code".into(), json!(format!("erect.{code}")));
            o.insert("severity".into(), json!(severity));
            o.insert("msg".into(), json!({ "key": key, "vars": vars }));
            o.insert("text".into(), json!(text));
            o.insert("about".into(), about.clone());
            o.insert("source".into(), source.clone());
            if let Some(r) = req {
                o.insert("req".into(), r);
            }
            if let Some(f) = found {
                o.insert("found".into(), f);
            }
            Value::Object(o)
        };
        let status = p.get("status").and_then(Value::as_str).unwrap_or("");
        match status {
            "out" => {
                let end_radius = crane_of(p)
                    .and_then(|c| {
                        c.get("chart")
                            .and_then(Value::as_array)
                            .and_then(|a| a.last())
                            .and_then(|r| r.get("radius"))
                            .and_then(Value::as_f64)
                    })
                    .unwrap_or(0.0);
                let fallback = format!(
                    "{} is at {} m: past the end of the crane's chart.",
                    mark,
                    er_num(er_r1(p.get("radius").and_then(Value::as_f64).unwrap_or(0.0)))
                );
                out.push(mk(
                    "out",
                    "error",
                    "erect.prob.out",
                    say("erect.prob.out", &vars, fallback),
                    Some(json!({ "op": "<=", "value": er_jn(end_radius), "unit": "m" })),
                    Some(json!({ "value": er_r1(p.get("radius").and_then(Value::as_f64).unwrap_or(0.0)), "unit": "m" })),
                ));
            }
            "over" => {
                let load = er_round(p.get("load").and_then(Value::as_f64).unwrap_or(0.0));
                let cap = er_round(p.get("capacity").and_then(Value::as_f64).unwrap_or(0.0));
                let fallback = format!(
                    "{}: {} kg at {} m is over the chart's {} kg.",
                    mark,
                    er_num(load),
                    er_num(er_r1(p.get("radius").and_then(Value::as_f64).unwrap_or(0.0))),
                    er_num(cap)
                );
                out.push(mk(
                    "over",
                    "error",
                    "erect.prob.over",
                    say("erect.prob.over", &vars, fallback),
                    Some(json!({ "op": "<=", "value": er_round(cap) as i64, "unit": "kg" })),
                    Some(json!({ "value": load as i64, "unit": "kg" })),
                ));
            }
            "high" => {
                let pct = er_round(p.get("util").and_then(Value::as_f64).unwrap_or(0.0) * 100.0);
                let lim = er_round(limit * 100.0);
                let fallback = format!("{} uses {}% of the chart (limit {}%).", mark, er_num(pct), er_num(lim));
                out.push(mk(
                    "high",
                    "warning",
                    "erect.prob.high",
                    say("erect.prob.high", &vars, fallback),
                    Some(json!({ "op": "<=", "value": lim as i64, "unit": "pct" })),
                    Some(json!({ "value": pct as i64, "unit": "pct" })),
                ));
            }
            "hook" => {
                let hook = er_round(p.get("hookNeed").and_then(Value::as_f64).unwrap_or(0.0) / 10.0) / 100.0;
                let hh = crane_of(p).and_then(|c| c.get("hookHeight").and_then(Value::as_f64)).map(|h| h / 1000.0).unwrap_or(f64::NAN);
                let fallback = format!("{} needs the hook {} m up: higher than the crane's.", mark, er_num(hook));
                out.push(mk(
                    "hook",
                    "error",
                    "erect.prob.hook",
                    say("erect.prob.hook", &vars, fallback),
                    Some(json!({ "op": "<=", "value": er_jn(hh), "unit": "m" })),
                    Some(json!({ "value": hook, "unit": "m" })),
                ));
            }
            _ => {}
        }
        if p.get("early").and_then(Value::as_bool).unwrap_or(false) {
            let fallback = format!("{mark} is set before what carries it.");
            out.push(mk("order", "warning", "erect.prob.order", say("erect.prob.order", &vars, fallback), None, None));
        }
    }
    for i in &issues {
        if i.get("code").and_then(Value::as_str) == Some("erect.loose") {
            let pick = i.get("pick").and_then(Value::as_str).unwrap_or("").to_string();
            let mark = label(&pick);
            let vars = json!({ "mark": mark });
            let fallback = format!("{mark} has no connection to carry it: it needs temporary support.");
            out.push(json!({
                "id": format!("erect:loose:{pick}"), "code": "erect.loose", "severity": "note",
                "msg": { "key": "erect.prob.loose", "vars": vars },
                "text": say("erect.prob.loose", &vars, fallback),
                "about": [{ "kind": "member", "id": pick, "label": mark }], "source": source
            }));
        }
    }
    out
}

/// `movieData(pl, { title })`: the movie player's data (phases' picks with routes and boxes, cranes, minutes).
pub fn movie_data(pl: &Value, title: &str) -> Value {
    use serde_json::{Map, Value, json};
    let picks = pl.get("picks").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut members: Vec<Value> = Vec::new();
    for p in &picks {
        for b in p.get("boxes").and_then(Value::as_array).into_iter().flatten() {
            let g = |k: &str| b.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            members.push(json!({
                "pick": p.get("n"), "type": b.get("type"), "a": er_round_map(b.get("a")), "b": er_round_map(b.get("b")),
                "u": b.get("u"), "v": b.get("v"), "w": er_round(g("w")) as i64, "d": er_round(g("d")) as i64, "voff": er_round(g("voff")) as i64
            }));
        }
    }
    let cranes: Vec<Value> = pl
        .get("cranes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|c| json!({ "id": c.get("id"), "name": c.get("name"), "at": c.get("at"), "hookHeight": c.get("hookHeight"), "chart": c.get("chart") }))
        .collect();
    let mp: Vec<Value> = picks
        .iter()
        .map(|p| {
            let g = |k: &str| p.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let mut o = Map::new();
            o.insert("n".into(), p.get("n").cloned().unwrap_or(Value::Null));
            o.insert("mark".into(), p.get("mark").cloned().unwrap_or(Value::Null));
            o.insert("type".into(), p.get("type").cloned().unwrap_or(Value::Null));
            o.insert("profile".into(), p.get("profile").cloned().unwrap_or(Value::Null));
            o.insert("phase".into(), p.get("phase").cloned().unwrap_or(Value::Null));
            o.insert("kg".into(), json!(er_round(g("weight")) as i64));
            o.insert("crane".into(), p.get("crane").cloned().unwrap_or(Value::Null));
            o.insert("from".into(), er_round_map(p.get("pickAt")));
            o.insert("to".into(), er_round_map(p.get("setAt")));
            o.insert("top".into(), json!(er_round(g("top")) as i64));
            o.insert("radius".into(), json!(er_r1(g("radius"))));
            o.insert("cap".into(), json!(er_round(g("capacity")) as i64));
            let util = g("util");
            o.insert("pct".into(), if util.is_finite() { json!(er_round(util * 100.0) as i64) } else { Value::Null });
            o.insert("status".into(), p.get("status").cloned().unwrap_or(Value::Null));
            o.insert("t0".into(), json!(er_round(g("start") * 100.0) / 100.0));
            o.insert("t1".into(), json!(er_round(g("end") * 100.0) / 100.0));
            o.insert("h".into(), json!(er_r2(g("hookMin"))));
            o.insert("tr".into(), json!(er_r2(g("travelMin"))));
            o.insert("cg".into(), er_round_map(p.get("cg")));
            Value::Object(o)
        })
        .collect();
    json!({
        "format": "cadcraft-erection", "version": 1, "title": title,
        "cranes": cranes, "picks": mp, "members": members,
        "minutes": pl.pointer("/summary/minutes").cloned().unwrap_or(Value::Null)
    })
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn erection_problems_movie_oracle() {
        // oracle: node on app/erection.js erectionProblems/movieData
        let pick = |id: &str, n: i64, mark: &str, status: &str, early: bool| -> Value {
            json!({ "id": id, "n": n, "mark": mark, "type": "beam", "profile": "W16x26", "phase": 1, "weight": 1200.4, "load": 1260.4, "radius": 12.34, "capacity": 2000, "util": 0.63, "hookNeed": 1234, "status": status, "crane": "k1", "early": early, "pickAt": [1.4, 2.6, 0.0], "setAt": [1000.4, 2000.6, 3000.0], "top": 3000.4, "start": 1.234, "end": 5.678, "hookMin": 2.345, "travelMin": 4.567, "cg": [10.5, 20.5, 30.5], "boxes": [{ "type": "member", "a": [1.4, 2.6, 3.6], "b": [10.6, 20.4, 30.5], "u": "u", "v": "v", "w": 4.6, "d": 5.4, "voff": -2.5 }] })
        };
        let pl = json!({
            "setup": { "limit": 0.85 },
            "cranes": [{ "id": "k1", "name": "C1", "at": [0, 0, 0], "hookHeight": 20000, "chart": [{ "radius": 10, "capacity": 3000 }, { "radius": 20, "capacity": 1500 }] }],
            "issues": [{ "code": "erect.loose", "pick": "p7" }], "summary": { "minutes": 42.5 },
            "picks": [pick("p1", 1, "B1", "out", false), pick("p2", 2, "B2", "over", false), pick("p3", 3, "B3", "high", false), pick("p4", 4, "B4", "hook", false), pick("p5", 5, "B5", "ok", true), pick("p7", 7, "B7", "ok", false)]
        });
        let probs = erection_problems(&pl, None, None);
        assert_eq!(probs.len(), 6);
        let ids: Vec<&str> = probs.iter().filter_map(|p| p["id"].as_str()).collect();
        assert_eq!(ids, vec!["erect:out:p1", "erect:over:p2", "erect:high:p3", "erect:hook:p4", "erect:order:p5", "erect:loose:p7"]);
        assert_eq!(
            probs[0],
            json!({
                "id": "erect:out:p1", "code": "erect.out", "severity": "error",
                "msg": { "key": "erect.prob.out", "vars": { "mark": "B1", "kg": 1200, "load": 1260, "r": 12.3, "cap": 2000, "pct": 63, "limit": 85, "hook": 1.23 } },
                "text": "B1 is at 12.3 m: past the end of the crane's chart.",
                "about": [{ "kind": "member", "id": "p1", "label": "B1" }],
                "source": { "kind": "engine", "name": "detailcraft.erection" },
                "req": { "op": "<=", "value": 20, "unit": "m" }, "found": { "value": 12.3, "unit": "m" }
            })
        );
        assert_eq!(probs[1]["text"], json!("B2: 1260 kg at 12.3 m is over the chart's 2000 kg."));
        assert_eq!(probs[1]["req"], json!({ "op": "<=", "value": 2000, "unit": "kg" }));
        assert_eq!(probs[2]["text"], json!("B3 uses 63% of the chart (limit 85%)."));
        assert_eq!(probs[2]["req"], json!({ "op": "<=", "value": 85, "unit": "pct" }));
        assert_eq!(probs[3]["text"], json!("B4 needs the hook 1.23 m up: higher than the crane's."));
        assert_eq!(probs[3]["req"], json!({ "op": "<=", "value": 20, "unit": "m" }));
        assert_eq!(probs[4]["text"], json!("B5 is set before what carries it."));
        assert_eq!(probs[5]["text"], json!("B7 has no connection to carry it: it needs temporary support."));
        assert_eq!(probs[5]["msg"], json!({ "key": "erect.prob.loose", "vars": { "mark": "B7" } }));
        let noc = erection_problems(&json!({ "issues": [{ "code": "erect.nocrane" }], "picks": [] }), None, None);
        assert_eq!(
            Value::Array(noc),
            json!([{ "id": "erect:nocrane", "code": "erect.nocrane", "severity": "note", "msg": { "key": "erect.prob.nocrane", "vars": {} }, "text": "No crane with a load chart is entered.", "about": [], "source": { "kind": "engine", "name": "detailcraft.erection" } }])
        );
        let mv = movie_data(&pl, "T");
        assert_eq!(mv["format"], json!("cadcraft-erection"));
        assert_eq!(mv["version"], json!(1));
        assert_eq!(mv["title"], json!("T"));
        assert_eq!(mv["minutes"], json!(42.5));
        assert_eq!(mv["cranes"][0]["name"], json!("C1"));
        assert_eq!(
            mv["picks"][0],
            json!({ "n": 1, "mark": "B1", "type": "beam", "profile": "W16x26", "phase": 1, "kg": 1200, "crane": "k1", "from": [1, 3, 0], "to": [1000, 2001, 3000], "top": 3000, "radius": 12.3, "cap": 2000, "pct": 63, "status": "out", "t0": 1.23, "t1": 5.68, "h": 2.35, "tr": 4.57, "cg": [11, 21, 31] })
        );
        assert_eq!(mv["members"].as_array().map_or(0, Vec::len), 6);
        assert_eq!(
            mv["members"][0],
            json!({ "pick": 1, "type": "member", "a": [1, 3, 4], "b": [11, 20, 31], "u": "u", "v": "v", "w": 5, "d": 5, "voff": -2 })
        );
    }
}
