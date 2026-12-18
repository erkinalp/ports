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
