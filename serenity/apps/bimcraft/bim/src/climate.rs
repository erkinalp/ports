//! climate.js — climate-future scenarios as DATA the person brings (0.8 EG.46; the JavaScript 0.14.0 `app/climate.js`).
//! No DOM, no climate data shipped: only the file format (JSON `cadcraft-climate-scenario` or CSV), the reader and the
//! arithmetic (linear between rows, held at the ends, never extrapolated).

#![allow(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;

use serde_json::Value as J;

pub const FORMAT: &str = "cadcraft-climate-scenario";
const COLS: [(&str, f64, f64); 2] = [("seaLevelRiseM", 0.0, 20.0), ("floodFactor", 0.1, 10.0)];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScenarioRow {
    pub year: f64,
    pub sea_level_rise_m: Option<f64>,
    pub flood_factor: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scenario {
    pub name: String,
    pub source: String,
    pub licence: String,
    pub rows: Vec<ScenarioRow>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScenarioParse {
    pub ok: bool,
    pub scenario: Option<Scenario>,
    pub errors: Vec<String>,
}

fn char_slice(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn to_num(v: &J) -> f64 {
    match v {
        J::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        J::String(s) => crate::js::str_num(s),
        J::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        J::Null => 0.0,
        _ => f64::NAN,
    }
}

/// `parseScenario(text)`: JSON object or CSV (header `year,...`; `,` `;` or tab; a decimal comma is a decimal point).
pub fn parse_scenario(text: &str) -> ScenarioParse {
    let s = text.trim();
    if s.is_empty() {
        return ScenarioParse { ok: false, scenario: None, errors: vec!["empty".into()] };
    }
    let mut name = String::new();
    let mut source = String::new();
    let mut licence = String::new();
    let mut raw: Vec<BTreeMap<String, Option<f64>>> = Vec::new();
    if s.starts_with('{') {
        let Ok(j) = serde_json::from_str::<J>(s) else {
            return ScenarioParse { ok: false, scenario: None, errors: vec!["json".into()] };
        };
        if j.get("format").and_then(J::as_str) != Some(FORMAT) {
            return ScenarioParse { ok: false, scenario: None, errors: vec!["format".into()] };
        }
        name = char_slice(j.get("name").and_then(J::as_str).unwrap_or(""), 120);
        source = char_slice(j.get("source").and_then(J::as_str).unwrap_or(""), 300);
        licence = char_slice(j.get("licence").and_then(J::as_str).unwrap_or(""), 200);
        if let Some(rows) = j.get("rows").and_then(J::as_array) {
            for r in rows.iter().take(500) {
                let mut m: BTreeMap<String, Option<f64>> = BTreeMap::new();
                if let Some(o) = r.as_object() {
                    for key in ["year", "seaLevelRiseM", "floodFactor"] {
                        match o.get(key) {
                            None | Some(J::Null) => {}
                            Some(v) => {
                                m.insert(key.to_string(), Some(to_num(v)));
                            }
                        }
                    }
                }
                raw.push(m);
            }
        }
    } else {
        let lines: Vec<&str> = s
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .filter(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
            .collect();
        let head: Vec<String> = lines.first().copied().unwrap_or("").split([',', ';', '\t']).map(|h| h.trim().to_string()).collect();
        if !head.iter().any(|h| h == "year") {
            return ScenarioParse { ok: false, scenario: None, errors: vec!["header".into()] };
        }
        for line in lines.iter().skip(1).take(500) {
            let cells: Vec<&str> = line.split([',', ';', '\t']).collect();
            let mut m: BTreeMap<String, Option<f64>> = BTreeMap::new();
            for (i, h) in head.iter().enumerate() {
                let cell = cells.get(i).map(|c| c.trim()).unwrap_or("");
                if !cell.is_empty() {
                    m.insert(h.clone(), Some(crate::js::str_num(&cell.replace(',', "."))));
                }
            }
            raw.push(m);
        }
    }
    let mut errors: Vec<String> = Vec::new();
    let mut rows: Vec<ScenarioRow> = Vec::new();
    for (i, r) in raw.iter().enumerate() {
        let Some(&year) = r.get("year") else {
            errors.push(format!("row {}: year", i + 1));
            continue;
        };
        let Some(year) = year else {
            errors.push(format!("row {}: year", i + 1));
            continue;
        };
        if !year.is_finite() || !(1900.0..=2400.0).contains(&year) {
            errors.push(format!("row {}: year", i + 1));
            continue;
        }
        let mut row = ScenarioRow { year, ..ScenarioRow::default() };
        let mut bad = false;
        for (k, lo, hi) in COLS {
            let Some(v) = r.get(k) else { continue };
            let v = v.unwrap_or(f64::NAN);
            if !v.is_finite() || v < lo || v > hi {
                errors.push(format!("row {}: {k} must be between {} and {}", i + 1, crate::js::num_str(lo), crate::js::num_str(hi)));
                bad = true;
                break;
            }
            match k {
                "seaLevelRiseM" => row.sea_level_rise_m = Some(v),
                _ => row.flood_factor = Some(v),
            }
        }
        if !bad {
            rows.push(row);
        }
    }
    rows.sort_by(|a, b| a.year.partial_cmp(&b.year).unwrap_or(std::cmp::Ordering::Equal));
    if rows.is_empty() {
        return ScenarioParse { ok: false, scenario: None, errors: if errors.is_empty() { vec!["norows".into()] } else { errors } };
    }
    for i in 1..rows.len() {
        let (Some(a), Some(b)) = (rows.get(i - 1), rows.get(i)) else { continue };
        if a.year == b.year {
            errors.push("two rows for one year".into());
            break;
        }
    }
    let ok = errors.is_empty();
    ScenarioParse { ok, scenario: Some(Scenario { name, source, licence, rows }), errors }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScenarioAt {
    pub year: f64,
    pub sea_level_rise_m: f64,
    pub flood_factor: f64,
    pub exact: bool,
}

fn interp(rows: &[ScenarioRow], year: f64, pick: fn(&ScenarioRow) -> Option<f64>) -> Option<f64> {
    let pts: Vec<&ScenarioRow> = rows.iter().filter(|r| pick(r).is_some()).collect();
    let first = pts.first()?;
    if year <= first.year {
        return pick(first);
    }
    let last = pts.last()?;
    if year >= last.year {
        return pick(last);
    }
    let mut i = 1usize;
    while i < pts.len() && pts.get(i).is_some_and(|r| r.year < year) {
        i += 1;
    }
    let (Some(a), Some(b)) = (pts.get(i.saturating_sub(1)), pts.get(i)) else { return None };
    let f = (year - a.year) / (b.year - a.year);
    Some(pick(a).unwrap_or(0.0) + f * (pick(b).unwrap_or(0.0) - pick(a).unwrap_or(0.0)))
}

/// `scenarioAt(sc, year)`: linear between rows, held at the ends; `exact` false when outside the rows' years.
pub fn scenario_at(sc: &Scenario, year: f64) -> ScenarioAt {
    let rows = &sc.rows;
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return ScenarioAt { year, sea_level_rise_m: 0.0, flood_factor: 1.0, exact: false };
    };
    ScenarioAt {
        year,
        sea_level_rise_m: interp(rows, year, |r| r.sea_level_rise_m).unwrap_or(0.0),
        flood_factor: interp(rows, year, |r| r.flood_factor).unwrap_or(1.0),
        exact: year >= first.year && year <= last.year,
    }
}

/// `futureFlood(peakM, sc, year)`: peak × floodFactor + seaLevelRiseM.
pub fn future_flood(peak_m: f64, sc: &Scenario, year: f64) -> f64 {
    let a = scenario_at(sc, year);
    peak_m * a.flood_factor + a.sea_level_rise_m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_parse_and_interpolation_as_the_js() {
        let txt = format!(
            r#"{{"format":"{FORMAT}","name":"UKCP","source":"x","licence":"OGL","rows":[{{"year":2080,"seaLevelRiseM":0.6}},{{"year":2050,"seaLevelRiseM":0.3,"floodFactor":1.1}}]}}"#
        );
        let p = parse_scenario(&txt);
        assert!(p.ok && p.errors.is_empty());
        let s = p.scenario.unwrap();
        assert_eq!((s.name.as_str(), s.source.as_str(), s.licence.as_str()), ("UKCP", "x", "OGL"));
        assert_eq!(s.rows.len(), 2);
        assert_eq!((s.rows[0].year, s.rows[0].sea_level_rise_m, s.rows[0].flood_factor), (2050.0, Some(0.3), Some(1.1)));
        assert_eq!((s.rows[1].year, s.rows[1].sea_level_rise_m, s.rows[1].flood_factor), (2080.0, Some(0.6), None));
        let p = parse_scenario(
            r#"{"format":"cadcraft-climate-scenario","rows":[{"year":2050,"floodFactor":1.3},{"year":2050,"seaLevelRiseM":0.3}]}"#,
        );
        assert!(!p.ok);
        assert_eq!(p.errors, vec!["two rows for one year"]);
        assert_eq!(p.scenario.unwrap().rows.len(), 2);
        let csv = parse_scenario("year, seaLevelRiseM, floodFactor\n# c\n2050, 0.3, 1.1\n2080, 0.6,\n");
        assert!(csv.ok);
        let sc = csv.scenario.unwrap();
        assert_eq!(sc.rows[1].flood_factor, None);
        let a = scenario_at(&sc, 2050.0);
        assert_eq!((a.year, a.sea_level_rise_m, a.flood_factor, a.exact), (2050.0, 0.3, 1.1, true));
        let a = scenario_at(&sc, 2065.0);
        assert!((a.sea_level_rise_m - 0.44999999999999996).abs() < 1e-12);
        assert!(a.exact);
        assert_eq!((a.flood_factor, a.exact), (1.1, true));
        let a = scenario_at(&sc, 2100.0);
        assert_eq!((a.sea_level_rise_m, a.flood_factor, a.exact), (0.6, 1.1, false));
        let a = scenario_at(&sc, 2000.0);
        assert_eq!((a.sea_level_rise_m, a.flood_factor, a.exact), (0.3, 1.1, false));
        assert!((future_flood(2.0, &sc, 2065.0) - 2.6500000000000004).abs() < 1e-12);
        assert!((future_flood(2.0, &sc, 2100.0) - 2.8000000000000003).abs() < 1e-12);
        assert_eq!(parse_scenario("a,b\n2050,1\n").errors, vec!["header"]);
        assert_eq!(parse_scenario("").errors, vec!["empty"]);
        let p = parse_scenario(r#"{"format":"cadcraft-climate-scenario","rows":[{"year":1900}]}"#);
        assert!(p.ok);
        assert_eq!(p.scenario.unwrap().rows[0].year, 1900.0);
    }
}
