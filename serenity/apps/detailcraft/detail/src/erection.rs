//! erection.js — the erection plan behind the erection movie (0.8 round 2, EG.72): the crane setup and capacity
//! rules (`emptySetup`, `cleanChart`, `capacityAt`, `cleanCrane`, `cleanSetup`), the picks, supports, sequence and
//! crane plan (`picks`, `supports`, `sequence`, `plan`, `summaryOf`), the problems list and the movie data.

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

// ---- picks / sequence / plan (what the crane lifts, in erection order, and its times) ----
use std::collections::{HashMap, HashSet};

/// `TYPE_RANK`: the order picks of the same tier are erected in.
fn type_rank(t: &str) -> f64 {
    match t {
        "column" => 0.0,
        "stringer" => 3.0,
        "beam" => 1.0,
        "brace" => 2.0,
        "plate" => 4.0,
        _ => 5.0,
    }
}

/// A point as JSON (`JSON.stringify` number forms).
fn ep3(p: [f64; 3]) -> Value {
    Value::Array(p.iter().map(|&x| er_jn(x)).collect())
}

/// `boxOf(p)`: a part's centre line, its section's width and depth and the section's turn (mm).
fn box_of(p: &crate::build::Part) -> ([f64; 3], [f64; 3], Value) {
    let f = &p.frame;
    let w = p.profile.width;
    let d = p.profile.depth;
    let a = f.o;
    let b = [a[0] + f.x[0] * f.len, a[1] + f.x[1] * f.len, a[2] + f.x[2] * f.len];
    let voff = if p.voff.is_finite() && p.voff != 0.0 { p.voff } else { 0.0 };
    let val = json!({
        "a": ep3(a), "b": ep3(b), "u": ep3(f.u), "v": ep3(f.v),
        "w": er_jn(w), "d": er_jn(d), "voff": er_jn(voff), "type": p.kind.as_str()
    });
    (a, b, val)
}

/// `picks(state, built, marks)`: what the crane lifts, one pick per assembly (weight, cg, boxes).
pub fn picks(built: &crate::build::Built, marks: &crate::marks::Marks) -> Vec<Value> {
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, p) in built.parts.iter().enumerate() {
        let main = marks.asm_of(&p.id).unwrap_or(p.id.as_str()).to_string();
        match index.get(&main) {
            Some(&g) => {
                if let Some(g) = groups.get_mut(g) {
                    g.1.push(i);
                }
            }
            None => {
                index.insert(main.clone(), groups.len());
                groups.push((main, vec![i]));
            }
        }
    }
    let mut out: Vec<Value> = Vec::with_capacity(groups.len());
    for (main_id, idxs) in groups {
        let Some(first) = idxs.first().and_then(|&i| built.parts.get(i)) else { continue };
        let main = built.get(&main_id).unwrap_or(first);
        let mut boxes: Vec<Value> = Vec::with_capacity(idxs.len());
        let mut ab: Vec<([f64; 3], [f64; 3])> = Vec::with_capacity(idxs.len());
        for &i in &idxs {
            if let Some(p) = built.parts.get(i) {
                let (a, b, v) = box_of(p);
                ab.push((a, b));
                boxes.push(v);
            }
        }
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for (a, b) in &ab {
            for k in 0..3 {
                lo[k] = crate::js::min(lo[k], crate::js::min(a[k], b[k]));
                hi[k] = crate::js::max(hi[k], crate::js::max(a[k], b[k]));
            }
        }
        let weight: f64 = idxs.iter().filter_map(|&i| built.parts.get(i)).map(|p| p.weight).sum();
        let wdiv = if weight.is_finite() && weight != 0.0 { weight } else { 1.0 };
        let mut cg = [0.0f64; 3];
        for (j, &i) in idxs.iter().enumerate() {
            if let (Some(p), Some((a, b))) = (built.parts.get(i), ab.get(j)) {
                for k in 0..3 {
                    cg[k] += p.weight * (a[k] + b[k]) / 2.0;
                }
            }
        }
        for k in &mut cg {
            *k /= wdiv;
        }
        let mark = marks.asm_mark(&main_id).or_else(|| marks.part_mark(&main_id)).unwrap_or(&main_id);
        let member = main.member.as_deref().filter(|s| !s.is_empty());
        let stair = main.stair.as_deref().filter(|s| !s.is_empty());
        let parts: Vec<Value> = idxs.iter().filter_map(|&i| built.parts.get(i)).map(|p| Value::from(p.id.clone())).collect();
        out.push(json!({
            "id": main_id, "mark": mark, "type": main.kind.as_str(),
            "member": member, "stair": stair, "profile": main.profile_name,
            "phase": er_jn(crate::js::or(main.phase, 1.0)),
            "parts": parts, "weight": er_jn(weight), "cg": ep3(cg), "lo": ep3(lo), "hi": ep3(hi), "boxes": boxes
        }));
    }
    out
}

/// The dependency sets of a sequence: pick id → the picks it has to wait for (insertion order kept, as the JS Sets).
#[derive(Clone, Debug, Default)]
pub struct Deps {
    order: Vec<String>,
    sets: HashMap<String, Vec<String>>,
}
impl Deps {
    /// `[...deps.get(id)]`.
    pub fn get(&self, id: &str) -> &[String] {
        self.sets.get(id).map_or(&[], Vec::as_slice)
    }
    /// The pick ids in the JS Map's order.
    pub fn ids(&self) -> &[String] {
        &self.order
    }
    fn add(&mut self, k: &str, s: &str) {
        if k == s {
            return;
        }
        if let Some(set) = self.sets.get_mut(k) {
            if !set.iter().any(|x| x == s) {
                set.push(s.to_string());
            }
        }
    }
    /// `Object.fromEntries([...deps].map(([k, v]) => [k, [...v]]))`.
    pub fn to_json(&self) -> Value {
        let mut m = serde_json::Map::new();
        for id in &self.order {
            m.insert(id.clone(), Value::Array(self.get(id).iter().map(|d| Value::from(d.clone())).collect()));
        }
        Value::Object(m)
    }
}

/// What each pick has to wait for (pick ids): the member that carries it.
fn supports(state: &crate::store::State, ps: &[Value]) -> Deps {
    let mut pick_of_member: HashMap<String, String> = HashMap::new();
    for k in ps {
        let id = k["id"].as_str().unwrap_or("");
        for pid in k["parts"].as_array().into_iter().flatten() {
            if let Some(p) = pid.as_str() {
                pick_of_member.insert(p.to_string(), id.to_string());
            }
        }
    }
    let member_pick = |mid: &str| -> Option<String> { pick_of_member.get(mid).cloned() };
    let mut deps = Deps::default();
    for k in ps {
        let id = k["id"].as_str().unwrap_or("").to_string();
        deps.order.push(id.clone());
        deps.sets.insert(id, Vec::new());
    }
    let members = crate::state::members(state);
    let by_id: HashMap<&str, &crate::state::Mem> = members.iter().map(|m| (m.id.as_str(), m)).collect();
    for v in &state.connections {
        let c = crate::state::Conn::from_value(v);
        let Some(main) = c.main_of().and_then(member_pick) else { continue };
        match c.kind.as_str() {
            "endplate" | "sheartab" => {
                if let Some(col) = c.column.as_deref().and_then(member_pick) {
                    deps.add(&main, &col);
                }
            }
            "gusset" => {
                if let (Some(brace), Some(sup)) = (c.brace.as_deref(), c.support.as_deref()) {
                    if let Some(k) = member_pick(brace) {
                        if let Some(s) = member_pick(sup) {
                            deps.add(&k, &s);
                        }
                    }
                }
            }
            "splice" | "mitre" => {
                if let (Some(a), Some(b)) = (c.a.as_deref(), c.b.as_deref()) {
                    if let (Some(ma), Some(mb)) = (by_id.get(a), by_id.get(b)) {
                        let za = crate::js::min(ma.start[2], ma.end[2]);
                        let zb = crate::js::min(mb.start[2], mb.end[2]);
                        if zb > za + 1.0 {
                            if let (Some(k), Some(s)) = (member_pick(&mb.id), member_pick(&ma.id)) {
                                deps.add(&k, &s);
                            }
                        } else if za > zb + 1.0 {
                            if let (Some(k), Some(s)) = (member_pick(&ma.id), member_pick(&mb.id)) {
                                deps.add(&k, &s);
                            }
                        } else if let (Some(k), Some(s)) = (member_pick(&mb.id), member_pick(&ma.id)) {
                            deps.add(&k, &s);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    deps
}

/// The picks in erection order with their dependencies (the JS array's `.deps` and `.byId`).
#[derive(Clone, Debug, Default)]
pub struct Sequence {
    pub picks: Vec<Value>,
    pub deps: Deps,
}

/// `sequence(state, built, marks, ps)`: phases first, then tier by tier (columns, beams, braces, plates), never a
/// part before what carries it.
pub fn sequence(state: &crate::store::State, built: &crate::build::Built, marks: &crate::marks::Marks) -> Sequence {
    let ps = picks(built, marks);
    let deps = supports(state, &ps);
    sequence_of(state, &ps, deps)
}

/// [`sequence`] over picks already made.
pub fn sequence_of(state: &crate::store::State, ps: &[Value], deps: Deps) -> Sequence {
    let mut levels: Vec<f64> =
        crate::js::arr(state.get("levels")).iter().map(|l| l.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN)).collect();
    levels.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let tol = 50.0f64;
    let fnum = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let tier_of = |k: &Value| -> f64 {
        if k["type"].as_str() == Some("column") {
            let lo2 = k["lo"][2].as_f64().unwrap_or(0.0);
            let n = levels.iter().filter(|&&z| z <= lo2 + tol).count() as f64;
            crate::js::max(0.0, n - 1.0)
        } else {
            let cg2 = k["cg"][2].as_f64().unwrap_or(0.0);
            let n = levels.iter().filter(|&&z| z < cg2 - tol).count() as f64;
            crate::js::max(0.0, n - 1.0)
        }
    };
    let keys: Vec<[f64; 5]> = ps
        .iter()
        .map(|k| {
            let kind = k["type"].as_str().unwrap_or("");
            [fnum(k, "phase"), tier_of(k), type_rank(kind), k["cg"][0].as_f64().unwrap_or(0.0), k["cg"][1].as_f64().unwrap_or(0.0)]
        })
        .collect();
    let mut idx: Vec<usize> = (0..ps.len()).collect();
    idx.sort_by(|&a, &b| {
        use std::cmp::Ordering;
        let (x, y) = (&keys[a], &keys[b]);
        for i in 0..5 {
            if x[i] != y[i] {
                return if x[i] < y[i] { Ordering::Less } else { Ordering::Greater };
            }
        }
        crate::js::utf16_cmp(ps[a]["id"].as_str().unwrap_or(""), ps[b]["id"].as_str().unwrap_or(""))
    });
    let mut done: HashSet<String> = HashSet::new();
    let mut out: Vec<Value> = Vec::with_capacity(ps.len());
    while out.len() < ps.len() {
        let ready = idx.iter().copied().find(|&i| {
            let id = ps[i]["id"].as_str().unwrap_or("");
            !done.contains(id) && deps.get(id).iter().all(|d| done.contains(d.as_str()))
        });
        let next = ready.or_else(|| idx.iter().copied().find(|&i| !done.contains(ps[i]["id"].as_str().unwrap_or(""))));
        let Some(n) = next else { break };
        if let Some(p) = ps.get(n) {
            done.insert(p["id"].as_str().unwrap_or("").to_string());
            out.push(p.clone());
        } else {
            break;
        }
    }
    Sequence { picks: out, deps }
}

struct Check {
    crane: String,
    r_pick: f64,
    r_set: f64,
    radius: f64,
    cap: f64,
    load: f64,
    util: f64,
    hook_need: f64,
    hook_ok: bool,
    reach: bool,
    ld: [f64; 2],
    hook_min: f64,
    speed: f64,
    set_min: f64,
    release_min: f64,
}

struct PickRec {
    id: String,
    mark: String,
    weight: f64,
    util: f64,
    status: String,
    end: f64,
}

fn summary_of(list: &[PickRec], n_cranes: usize) -> Value {
    let mut heavy: Option<&PickRec> = None;
    let mut tight: Option<&PickRec> = None;
    for p in list {
        if heavy.is_none_or(|a| p.weight > a.weight) {
            heavy = Some(p);
        }
        if tight.is_none_or(|a| p.util > a.util) {
            tight = Some(p);
        }
    }
    let minutes = list.iter().fold(0.0f64, |t, p| crate::js::max(t, p.end));
    let total: f64 = list.iter().map(|p| p.weight).sum();
    let over = list.iter().filter(|p| matches!(p.status.as_str(), "over" | "out" | "hook")).count();
    let high = list.iter().filter(|p| p.status == "high").count();
    json!({
        "picks": list.len(), "cranes": n_cranes, "minutes": er_jn(minutes), "totalKg": er_jn(total),
        "heaviest": heavy.map(|h| json!({ "id": h.id, "mark": h.mark, "kg": er_jn(h.weight) })),
        "tightest": tight.filter(|t| t.util.is_finite()).map(|t| json!({ "id": t.id, "mark": t.mark, "util": er_jn(t.util) })),
        "over": over, "high": high
    })
}

/// `plan(state, built, marks, setup)`: the picks in order with their crane, radius, load, share of the chart, hook
/// height and times; the issues, assumptions and summary.
pub fn plan(state: &crate::store::State, built: &crate::build::Built, marks: &crate::marks::Marks, setup_in: Option<&Value>) -> Value {
    let setup = clean_setup(setup_in);
    let seq = sequence(state, built, marks);
    let deps = seq.deps;
    let mut issues: Vec<Value> = Vec::new();
    let all_cranes: Vec<Value> = setup.get("cranes").and_then(Value::as_array).cloned().unwrap_or_default();
    let cranes: Vec<&Value> =
        all_cranes.iter().filter(|c| c.get("chart").and_then(Value::as_array).is_some_and(|a| !a.is_empty())).collect();
    let mut picks_out: Vec<Value> = Vec::new();
    if cranes.is_empty() {
        issues.push(json!({ "code": "erect.nocrane" }));
        let summary = summary_of(&[], 0);
        return json!({
            "setup": setup, "cranes": all_cranes, "picks": picks_out, "issues": issues,
            "assumptions": Vec::<Value>::new(), "summary": summary
        });
    }
    let f = |k: &str| setup.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let (rigging_pct, headroom, clearance, limit, laydown_gap) =
        (f("riggingPct"), f("headroom"), f("clearance"), f("limit"), f("laydownGap"));
    let laydown = setup
        .get("laydown")
        .and_then(Value::as_array)
        .filter(|a| a.len() >= 2)
        .map(|a| [a.first().and_then(Value::as_f64).unwrap_or(0.0), a.get(1).and_then(Value::as_f64).unwrap_or(0.0)]);
    let mut free: HashMap<String, f64> =
        cranes.iter().filter_map(|c| c.get("id").and_then(Value::as_str).map(|s| (s.to_string(), 0.0))).collect();
    let mut finish: HashMap<String, f64> = HashMap::new();
    let order: HashMap<String, usize> =
        seq.picks.iter().enumerate().map(|(i, k)| (k["id"].as_str().unwrap_or("").to_string(), i)).collect();
    let mut recs: Vec<PickRec> = Vec::with_capacity(seq.picks.len());
    for k in &seq.picks {
        let id = k["id"].as_str().unwrap_or("");
        let set_at = [k["cg"][0].as_f64().unwrap_or(0.0), k["cg"][1].as_f64().unwrap_or(0.0)];
        let weight = k["weight"].as_f64().unwrap_or(0.0);
        let load0 = weight * (1.0 + rigging_pct / 100.0);
        let phase = k["phase"].as_f64().unwrap_or(0.0);
        let hi2 = k["hi"][2].as_f64().unwrap_or(0.0);
        let mut checks: Vec<Check> = Vec::with_capacity(cranes.len());
        for c in &cranes {
            let num = |key: &str| c.get(key).and_then(Value::as_f64).unwrap_or(0.0);
            let at = c
                .get("at")
                .and_then(Value::as_array)
                .map(|a| [a.first().and_then(Value::as_f64).unwrap_or(0.0), a.get(1).and_then(Value::as_f64).unwrap_or(0.0)])
                .unwrap_or([0.0, 0.0]);
            let ld = laydown.unwrap_or([at[0] + laydown_gap, at[1]]);
            let chart: &[Value] = c.get("chart").and_then(Value::as_array).map_or(&[], Vec::as_slice);
            let r_pick = crate::js::hypot(at[0] - ld[0], at[1] - ld[1]) / 1000.0;
            let r_set = crate::js::hypot(at[0] - set_at[0], at[1] - set_at[1]) / 1000.0;
            let radius = crate::js::max(r_pick, r_set);
            let cap = capacity_at(chart, radius);
            let load = load0 + num("deductKg");
            let hook_need = hi2 + headroom + clearance;
            let hook_height = num("hookHeight");
            checks.push(Check {
                crane: c.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                r_pick,
                r_set,
                radius,
                cap,
                load,
                util: if cap > 0.0 { load / cap } else { f64::INFINITY },
                hook_need,
                hook_ok: hook_height == 0.0 || hook_need <= hook_height,
                reach: chart.last().and_then(|r| r.get("radius")).and_then(Value::as_f64).is_some_and(|last| radius <= last + 1e-9),
                ld,
                hook_min: if c.get("hookMin").and_then(Value::as_f64).is_some() { num("hookMin") } else { 4.0 },
                speed: if c.get("speed").and_then(Value::as_f64).is_some() { num("speed") } else { 20.0 },
                set_min: if c.get("setMin").and_then(Value::as_f64).is_some() { num("setMin") } else { 8.0 },
                release_min: if c.get("releaseMin").and_then(Value::as_f64).is_some() { num("releaseMin") } else { 2.0 },
            });
        }
        let chosen = checks.iter().position(|x| x.cap > 0.0 && x.util <= limit && x.hook_ok).unwrap_or_else(|| {
            let mut best = 0usize;
            for (i, x) in checks.iter().enumerate().skip(1) {
                if let Some(b) = checks.get(best) {
                    let ord = if x.reach == b.reach {
                        let d = x.util - b.util;
                        if d.is_nan() { 0.0 } else { d }
                    } else if x.reach {
                        -1.0
                    } else {
                        1.0
                    };
                    if ord < 0.0 {
                        best = i;
                    }
                }
            }
            best
        });
        let Some(pick) = checks.get(chosen) else { continue };
        let travel = (crate::js::hypot3(pick.ld[0] - set_at[0], pick.ld[1] - set_at[1], 0.0) + crate::js::max(0.0, hi2)) / 1000.0;
        let minutes = pick.hook_min + travel / pick.speed + pick.set_min + pick.release_min;
        let mut ready = 0.0f64;
        for d in deps.get(id) {
            ready = crate::js::max(ready, finish.get(d).copied().unwrap_or(0.0));
        }
        let start = crate::js::max(free.get(&pick.crane).copied().unwrap_or(0.0), ready);
        let end = start + minutes;
        free.insert(pick.crane.clone(), end);
        finish.insert(id.to_string(), end);
        let status = if !pick.reach || pick.cap <= 0.0 {
            "out"
        } else if pick.util > 1.0 {
            "over"
        } else if pick.util > limit {
            "high"
        } else if !pick.hook_ok {
            "hook"
        } else {
            "ok"
        };
        let early = deps.get(id).iter().any(|d| {
            let od = order.get(d).copied();
            let k_order = order.get(id).copied();
            let after = match (od, k_order) {
                (Some(o), Some(k)) => o > k,
                _ => false,
            };
            let d_phase = od.and_then(|i| seq.picks.get(i)).and_then(|p| p.get("phase")).and_then(Value::as_f64).unwrap_or(0.0);
            after || d_phase > phase
        });
        let kind = k["type"].as_str().unwrap_or("");
        let member = k.get("member").and_then(Value::as_str);
        let loose = (kind == "beam" || kind == "brace")
            && !state.connections.iter().any(|cn| {
                let conn = crate::state::Conn::from_value(cn);
                conn.members_of().iter().any(|m| *m == member)
            });
        let wait: Vec<Value> = deps.get(id).iter().map(|d| Value::from(d.clone())).collect();
        picks_out.push(json!({
            "n": er_jn((picks_out.len() + 1) as f64), "id": id, "mark": k["mark"], "type": k["type"], "profile": k["profile"], "phase": k["phase"],
            "weight": k["weight"], "load": er_jn(pick.load), "crane": pick.crane,
            "pickAt": [er_jn(pick.ld[0]), er_jn(pick.ld[1])], "setAt": [er_jn(set_at[0]), er_jn(set_at[1])],
            "cg": k["cg"], "top": k["hi"][2],
            "rPick": er_jn(pick.r_pick), "rSet": er_jn(pick.r_set), "radius": er_jn(pick.radius),
            "capacity": er_jn(pick.cap), "util": er_jn(pick.util), "hookNeed": er_jn(pick.hook_need),
            "boxes": k["boxes"], "hookMin": er_jn(pick.hook_min), "travelMin": er_jn(travel / pick.speed),
            "status": status, "start": er_jn(start), "end": er_jn(end), "minutes": er_jn(minutes),
            "wait": wait, "early": early
        }));
        if loose {
            issues.push(json!({ "code": "erect.loose", "pick": id }));
        }
        recs.push(PickRec {
            id: id.to_string(),
            mark: k["mark"].as_str().unwrap_or("").to_string(),
            weight,
            util: pick.util,
            status: status.to_string(),
            end,
        });
    }
    for p in &picks_out {
        let st = p["status"].as_str().unwrap_or("");
        if st != "ok" {
            issues.push(json!({ "code": format!("erect.{st}"), "pick": p["id"].clone() }));
        }
    }
    let summary = summary_of(&recs, cranes.len());
    json!({
        "setup": setup, "cranes": all_cranes, "picks": picks_out, "issues": issues,
        "assumptions": ["weights-gross", "chart-conservative", "radius-larger", "not-a-lift-plan"],
        "summary": summary
    })
}

#[cfg(test)]
mod plan_tests {
    use super::*;
    use crate::build::build;
    use crate::connections::defaults_of;
    use crate::marks::mark_parts;
    use crate::store::State;
    use serde_json::{Value, json};

    fn state() -> State {
        let mem = |id: &str, kind: &str, profile: &str, start: [f64; 3], end: [f64; 3], position: &str, name: &str, phase: f64| json!({ "id": id, "type": kind, "profile": profile, "material": "A992", "start": start, "end": end, "rotation": 0, "position": position, "name": name, "cuts": [], "holes": [], "phase": phase });
        let conn = |id: &str, kind: &str, field: &str, mid: &str| -> Value {
            let mut m = serde_json::Map::new();
            m.insert("id".into(), json!(id));
            m.insert("type".into(), json!(kind));
            m.insert(field.into(), json!(mid));
            m.insert("params".into(), defaults_of(kind).unwrap_or(Value::Null));
            Value::Object(m)
        };
        let mut ep1 = match conn("ep1", "endplate", "column", "c1") {
            Value::Object(m) => m,
            _ => serde_json::Map::new(),
        };
        ep1.insert("beam".into(), json!("b1"));
        ep1.insert("end".into(), json!("start"));
        let mut ep2 = ep1.clone();
        ep2.insert("id".into(), json!("ep2"));
        ep2.insert("end".into(), json!("end"));
        ep2.insert("column".into(), json!("c2"));
        let mut ep3 = ep1.clone();
        ep3.insert("id".into(), json!("ep3"));
        ep3.insert("column".into(), json!("c3"));
        ep3.insert("beam".into(), json!("b3"));
        State::from_value(json!({
            "profiles": [], "levels": [{ "name": "L1", "z": 0 }, { "name": "L2", "z": 3000 }],
            "members": [
                mem("c1", "column", "W12x50", [0.0, 0.0, 0.0], [0.0, 0.0, 3000.0], "middle", "C1", 1.0),
                mem("c2", "column", "W12x50", [4000.0, 0.0, 0.0], [4000.0, 0.0, 3000.0], "middle", "C2", 1.0),
                mem("b1", "beam", "W16x26", [0.0, 0.0, 3000.0], [4000.0, 0.0, 3000.0], "top", "B1", 1.0),
                mem("b2", "beam", "W16x26", [0.0, 0.0, 3000.0], [0.0, 30000.0, 3000.0], "top", "B2", 1.0),
                mem("c3", "column", "W12x50", [8000.0, 0.0, 0.0], [8000.0, 0.0, 3000.0], "middle", "C3", 2.0),
                mem("b3", "beam", "W16x26", [8000.0, 0.0, 3000.0], [8000.0, 3000.0, 3000.0], "top", "B3", 1.0)
            ],
            "connections": [
                conn("bp1", "baseplate", "column", "c1"),
                Value::Object(ep1), Value::Object(ep2), Value::Object(ep3)
            ],
            "footings": [], "stairs": [], "bolts": []
        }))
    }

    /// Whole-valued numbers written as integers on both sides (the cleaned setup keeps its numbers as f64).
    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }

    #[test]
    fn erection_plan_oracle() {
        // oracle: node on app/build.js + app/marks.js + app/erection.js (picks, sequence, plan) with this state
        let o: Value = serde_json::from_str(include_str!("../tests/data/erection_plan_oracle.json")).unwrap_or(Value::Null);
        let state = state();
        let built = build(&state).expect("build");
        let marks = mark_parts(&built, 1.0, false);
        // picks: one per assembly (column with its base plate; beam with its end plate), weight, cg, boxes
        assert_eq!(Value::Array(picks(&built, &marks)), o["picks"]);
        // sequence: order and the supports each pick waits for
        let seq = sequence(&state, &built, &marks);
        let ids: Vec<Value> = seq.picks.iter().map(|k| k["id"].clone()).collect();
        assert_eq!(Value::Array(ids), o["order"]);
        assert_eq!(seq.deps.to_json(), o["deps"]);
        // plan: two cranes; statuses ok/over, the loose beam's note, the early beam in phase 1 on a phase-2 column
        let c1 = json!({ "id": "cr1", "name": "Crane 1", "at": [2000, -6000], "chart": [{ "radius": 10, "kg": 5000 }, { "radius": 20, "kg": 3000 }, { "radius": 30, "kg": 1200 }], "hookHeight": 12000, "deductKg": 150, "speed": 15, "hookMin": 5, "setMin": 9, "releaseMin": 3 });
        let c2 = json!({ "id": "cr2", "name": "Crane 2", "at": [6000, 0], "chart": [{ "radius": 8, "kg": 3000 }, { "radius": 16, "kg": 1000 }], "hookHeight": 6000, "deductKg": 0 });
        let setup = json!({ "cranes": [c1, c2], "laydown": null, "laydownGap": 6000, "riggingPct": 5, "headroom": 1500, "limit": 0.85, "clearance": 500 });
        let pl = plan(&state, &built, &marks, Some(&setup));
        assert_eq!(norm(&pl), norm(&o["plan"]));
        // stressed: one small crane, low limit: over, out (past the chart), high and a null tightest (util Infinity)
        let stressed = json!({ "cranes": [{ "id": "cr2", "name": "Crane 2", "at": [6000, 0], "chart": [{ "radius": 8, "kg": 200 }, { "radius": 16, "kg": 100 }], "hookHeight": 4000, "deductKg": 0 }], "laydown": null, "limit": 0.5 });
        assert_eq!(norm(&plan(&state, &built, &marks, Some(&stressed))), norm(&o["stressed"]));
        // hook: a tall chart but a low hook height: every pick is 'hook'
        let hook = json!({ "cranes": [{ "id": "cr2", "name": "Crane 2", "at": [6000, 0], "chart": [{ "radius": 10, "kg": 5000 }, { "radius": 50, "kg": 4000 }], "hookHeight": 4000, "deductKg": 0 }], "laydown": null });
        assert_eq!(norm(&plan(&state, &built, &marks, Some(&hook))), norm(&o["hook"]));
        // no crane with a chart: the nocrane note and an empty summary
        assert_eq!(norm(&plan(&state, &built, &marks, Some(&json!({})))), norm(&o["nocrane"]));
    }
}
