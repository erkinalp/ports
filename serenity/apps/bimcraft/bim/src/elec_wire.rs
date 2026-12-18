//! elec-wire.js — conductor resistance, voltage drop and wire size from physics (0.12 FX.480; the JavaScript 0.14.0
//! `app/elec-wire.js`). No DOM, no model: plain numbers in and out. Current-carrying capacity is the person's own
//! table (ampacity); with no table a size is chosen on voltage drop alone and the result says capacity was not checked.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use crate::js::{max, min, num_str, str_num};

pub const MATERIALS_CU_RHO20: f64 = 1.7241e-8;
pub const MATERIALS_CU_ALPHA: f64 = 0.00393;
pub const MATERIALS_AL_RHO20: f64 = 2.8264e-8;
pub const MATERIALS_AL_ALPHA: f64 = 0.00403;
pub const METRIC_MM2: [f64; 22] =
    [0.5, 0.75, 1.0, 1.5, 2.5, 4.0, 6.0, 10.0, 16.0, 25.0, 35.0, 50.0, 70.0, 95.0, 120.0, 150.0, 185.0, 240.0, 300.0, 400.0, 500.0, 630.0];
pub const KCMIL_MM2: f64 = 0.5067075;
pub const BREAKERS_IEC: [f64; 13] = [6.0, 10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0];
pub const BREAKERS_US: [f64; 18] =
    [15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 125.0, 150.0, 175.0, 200.0];

#[derive(Debug, Clone, PartialEq)]
pub struct SizeOwned {
    pub label: String,
    pub mm2: f64,
}

fn awg_name(n: i32) -> String {
    if n > 0 { format!("{n} AWG") } else { format!("{}/0", 1 - n) }
}

fn awg_area(n: i32) -> f64 {
    let d = 0.127 * 92f64.powf((f64::from(36 - n)) / 39.0);
    std::f64::consts::PI * d * d / 4.0
}

pub fn awg_sizes() -> Vec<SizeOwned> {
    let mut out = Vec::new();
    for n in [18, 16, 14, 12, 10, 8, 6, 4, 3, 2, 1, 0, -1, -2, -3] {
        out.push(SizeOwned { label: awg_name(n), mm2: awg_area(n) });
    }
    for k in [250, 300, 350, 400, 500, 600, 750, 1000] {
        out.push(SizeOwned { label: format!("{k} kcmil"), mm2: f64::from(k) * KCMIL_MM2 });
    }
    out
}

fn tidy(s: &str) -> String {
    let lower = s.trim().to_lowercase();
    let re = regex::Regex::new(r"mm²|mm\^2|sq\.?\s*mm|mm2").ok();
    let stripped = re.map_or_else(|| lower.clone(), |rx| rx.replace_all(&lower, "").to_string());
    let stripped = stripped.trim_start_matches('#');
    let mut out = String::new();
    let mut ws = false;
    for c in stripped.chars() {
        if c.is_whitespace() {
            if !ws {
                out.push(' ');
                ws = true;
            }
        } else {
            ws = false;
            out.push(c);
        }
    }
    out.trim().to_string()
}

/// A size label → its tidy label and mm², or None.
pub fn parse_size(label: &str) -> Option<SizeOwned> {
    let mut s = tidy(label);
    if s.is_empty() {
        return None;
    }
    if label.trim().starts_with('#') && s.chars().all(|c| c.is_ascii_digit()) {
        s.push_str(" awg");
    }
    if let Some(c) = regex::Regex::new(r"^(\d+)\s*/\s*0(\s*awg)?$").ok().and_then(|rx| rx.captures(&s)) {
        let n = c.get(1).and_then(|m| m.as_str().parse::<i32>().ok()).unwrap_or(0);
        if (1..=4).contains(&n) {
            let nn = 1 - n;
            return Some(SizeOwned { label: awg_name(nn), mm2: awg_area(nn) });
        }
    }
    if let Some(c) = regex::Regex::new(r"^(\d+)\s*(awg|ga|gauge)$").ok().and_then(|rx| rx.captures(&s)) {
        let n = c.get(1).and_then(|m| m.as_str().parse::<i32>().ok()).unwrap_or(0);
        if (1..=40).contains(&n) {
            return Some(SizeOwned { label: awg_name(n), mm2: awg_area(n) });
        }
    }
    if let Some(c) = regex::Regex::new(r"^(\d+(?:\.\d+)?)\s*(kcmil|mcm)$").ok().and_then(|rx| rx.captures(&s)) {
        let n = c.get(1).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
        if n > 0.0 {
            return Some(SizeOwned { label: format!("{} kcmil", num_str(n)), mm2: n * KCMIL_MM2 });
        }
    }
    if let Some(c) = regex::Regex::new(r"^(\d+(?:\.\d+)?)$").ok().and_then(|rx| rx.captures(&s)) {
        let n = c.get(1).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
        if n > 0.0 && n <= 2000.0 {
            return Some(SizeOwned { label: num_str(n), mm2: n });
        }
    }
    None
}

/// `sizeArea(label)`
pub fn size_area(label: &str) -> Option<f64> {
    parse_size(label).map(|s| s.mm2)
}

/// `sizeLabel(label)`
pub fn size_label(label: &str) -> String {
    parse_size(label).map(|s| s.label).unwrap_or_default()
}

/// `sizeList(system)`: 'awg' or metric, small to large.
pub fn size_list(system: &str) -> Vec<SizeOwned> {
    if system == "awg" { awg_sizes() } else { METRIC_MM2.iter().map(|a| SizeOwned { label: num_str(*a), mm2: *a }).collect() }
}

/// `resistancePerM(material, mm2, tempC, factor)` in Ω/m of one conductor.
pub fn resistance_per_m(material: &str, mm2: f64, temp_c: f64, factor: f64) -> f64 {
    let (rho20, alpha) = if material == "al" { (MATERIALS_AL_RHO20, MATERIALS_AL_ALPHA) } else { (MATERIALS_CU_RHO20, MATERIALS_CU_ALPHA) };
    if !(mm2 > 0.0) {
        return f64::NAN;
    }
    rho20 * (1.0 + alpha * (temp_c - 20.0)) / (mm2 * 1e-6) * if factor > 0.0 { factor } else { 1.0 }
}

/// `current({ watts, volts, phases, pf })` in A.
pub fn current(watts: f64, volts: f64, phases: i32, pf: f64) -> f64 {
    if !(volts > 0.0) || !(pf > 0.0) {
        return f64::NAN;
    }
    watts / ((if phases == 3 { 3f64.sqrt() } else { 1.0 }) * volts * pf)
}

fn drop_k(phases: i32) -> f64 {
    if phases == 3 { 3f64.sqrt() } else { 2.0 }
}

fn z_per_m(r_per_m: f64, x_per_m: f64, pf: f64) -> f64 {
    let c = min(1.0, max(0.0, pf));
    r_per_m * c + x_per_m * (1.0 - c * c).sqrt()
}

/// `voltageDrop({ amps, lengthM, phases, rPerM, xPerM, pf })` in volts.
pub fn voltage_drop(amps: f64, length_m: f64, phases: i32, r_per_m: f64, x_per_m: f64, pf: f64) -> f64 {
    drop_k(phases) * amps * length_m * z_per_m(r_per_m, x_per_m, pf)
}

/// One load along a cable: `at_m` metres from the breaker, `amps` leaving there.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tap {
    pub at_m: f64,
    pub amps: f64,
}

/// `chainDrop({ taps, phases, rPerM, xPerM, pf })`: volts at the last tap.
pub fn chain_drop(taps: &[Tap], phases: i32, r_per_m: f64, x_per_m: f64, pf: f64) -> f64 {
    let mut list: Vec<Tap> = taps.iter().copied().filter(|t| t.amps > 0.0 && t.at_m >= 0.0).collect();
    list.sort_by(|a, b| a.at_m.partial_cmp(&b.at_m).unwrap_or(std::cmp::Ordering::Equal));
    let mut rest: f64 = list.iter().map(|t| t.amps).sum();
    let mut at = 0.0;
    let mut moment = 0.0;
    for t in &list {
        moment += rest * (t.at_m - at);
        at = t.at_m;
        rest -= t.amps;
    }
    drop_k(phases) * moment * z_per_m(r_per_m, x_per_m, pf)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmpacityError {
    pub line: usize,
    pub key: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ampacity {
    pub ok: bool,
    /// table rows in insertion order (a repeated label replaces its value in place)
    pub rows: Vec<(String, f64)>,
    pub errors: Vec<AmpacityError>,
}

impl Ampacity {
    pub fn get(&self, label: &str) -> Option<f64> {
        self.rows.iter().find(|(l, _)| l == label).map(|(_, a)| *a)
    }
}

/// `parseAmpacity(text)`: lines "size, amps" (a header line and # comments are skipped).
pub fn parse_ampacity(text: &str) -> Ampacity {
    let mut out = Ampacity::default();
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    for (i, raw) in lines.iter().enumerate() {
        let mut line = raw.to_string();
        if let Some(pos) = line.find('#') {
            line.truncate(pos);
        }
        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }
        let cells: Vec<String> = line.split([',', ';', '\t']).map(|c| c.trim().to_string()).collect();
        if cells.len() < 2 {
            out.errors.push(AmpacityError { line: i + 1, key: "cells" });
            continue;
        }
        let sz = parse_size(cells.first().map_or("", String::as_str));
        let a = str_num(cells.get(1).map_or("", String::as_str));
        if sz.is_none() || !(a > 0.0) {
            let second = cells.get(1).map_or("", String::as_str);
            if i == 0 && out.rows.is_empty() && !second.chars().any(|c| c.is_ascii_digit()) {
                continue;
            }
            out.errors.push(AmpacityError { line: i + 1, key: if sz.is_some() { "amps" } else { "size" } });
            continue;
        }
        let sz = sz.unwrap_or(SizeOwned { label: String::new(), mm2: 0.0 });
        if let Some(row) = out.rows.iter_mut().find(|(l, _)| *l == sz.label) {
            row.1 = a;
        } else {
            out.rows.push((sz.label, a));
        }
    }
    out.ok = !out.rows.is_empty();
    out
}

/// Options of `pickSize`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PickOpts {
    pub amps: f64,
    pub min_amps: Option<f64>,
    pub taps: Option<Vec<Tap>>,
    pub length_m: f64,
    pub volts: f64,
    pub phases: i32,
    pub material: String,
    pub temp_c: Option<f64>,
    pub factor: Option<f64>,
    pub x_per_m: Option<f64>,
    pub pf: Option<f64>,
    pub max_drop_pct: f64,
    pub system: String,
    pub ampacity: Option<Vec<(String, f64)>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickResult {
    pub size: String,
    pub mm2: f64,
    pub drop_v: f64,
    pub drop_pct: f64,
    pub ampacity: Option<f64>,
    pub ampacity_checked: bool,
}

/// `pickSize(o)`: the smallest size that meets the drop and (when a capacity table is given) carries `minAmps`.
pub fn pick_size(o: &PickOpts) -> Option<PickResult> {
    let amp: Option<Vec<(String, f64)>> = o.ampacity.clone().filter(|a| !a.is_empty());
    let mut list = size_list(&o.system);
    if let Some(amp) = &amp {
        let mut own: Vec<SizeOwned> = amp.iter().filter_map(|(l, _)| parse_size(l)).collect();
        own.sort_by(|a, b| a.mm2.partial_cmp(&b.mm2).unwrap_or(std::cmp::Ordering::Equal));
        if !own.is_empty() {
            list = own;
        }
    }
    let need = max(o.min_amps.unwrap_or(0.0), 0.0);
    for s in &list {
        let cap = amp.as_ref().and_then(|a| a.iter().find(|(l, _)| *l == s.label).map(|(_, v)| *v));
        if amp.is_some() && !(cap.unwrap_or(f64::NAN) >= need) {
            continue;
        }
        let r_per_m = resistance_per_m(&o.material, s.mm2, o.temp_c.unwrap_or(75.0), o.factor.unwrap_or(1.0));
        let drop_v = if let Some(taps) = &o.taps {
            chain_drop(taps, o.phases, r_per_m, o.x_per_m.unwrap_or(0.0), o.pf.unwrap_or(1.0))
        } else {
            voltage_drop(o.amps, o.length_m, o.phases, r_per_m, o.x_per_m.unwrap_or(0.0), o.pf.unwrap_or(1.0))
        };
        let drop_pct = drop_v / o.volts * 100.0;
        if o.max_drop_pct > 0.0 && drop_pct > o.max_drop_pct {
            continue;
        }
        return Some(PickResult { size: s.label.clone(), mm2: s.mm2, drop_v, drop_pct, ampacity: cap, ampacity_checked: amp.is_some() });
    }
    None
}

/// A helper used by the panel schedule: breaker list by system.
pub fn breakers(system: &str) -> &'static [f64] {
    if system == "us" { &BREAKERS_US } else { &BREAKERS_IEC }
}

/// A helper for tests/formatting of mm² (not exported by the JS module; keeps the tables reachable).
pub fn table_labels(system: &str) -> Vec<String> {
    size_list(system).into_iter().map(|s| s.label).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9, "{a} != {b}");
    }

    #[test]
    fn sizes_resistance_current_and_drop() {
        near(size_area("12 AWG").unwrap(), 3.3087728761114765);
        assert_eq!(size_label("#12"), "12 AWG");
        near(size_area("1/0").unwrap(), 53.47512073211765);
        assert_eq!(size_label("2/0"), "2/0");
        near(size_area("250 kcmil").unwrap(), 126.676875);
        near(size_area("2.5 mm2").unwrap(), 2.5);
        assert_eq!(size_label("2.5 mm2"), "2.5");
        assert_eq!(size_area("bad"), None);
        assert_eq!(size_label("bad"), "");
        near(size_list("awg")[0].mm2, 0.8230468337313146);
        assert_eq!(size_list("awg")[0].label, "18 AWG");
        assert_eq!(size_list("metric")[0].label, "0.5");
        assert_eq!(size_list("metric")[0].mm2, 0.5);
        near(resistance_per_m("cu", 2.5, 75.0, 1.0), 0.00838705686);
        near(resistance_per_m("al", 10.0, 75.0, 1.0), 0.00345287156);
        near(resistance_per_m("cu", 2.5, 20.0, 1.0), 0.0068964000000000004);
        near(resistance_per_m("cu", 2.5, 75.0, 1.0), 0.00838705686);
        assert_eq!(current(2300.0, 230.0, 1, 1.0), 10.0);
        near(current(10000.0, 400.0, 3, 0.9), 16.037507477489605);
        near(voltage_drop(10.0, 20.0, 1, 0.00741, 0.0, 1.0), 2.964);
        near(voltage_drop(16.0, 30.0, 3, 0.00183, 0.00008, 0.9), 1.3982814506630912);
        near(chain_drop(&[Tap { at_m: 10.0, amps: 10.0 }, Tap { at_m: 15.0, amps: 5.0 }], 1, 0.00741, 0.0, 1.0), 2.5935);
    }

    #[test]
    fn ampacity_and_pick_size_as_the_js() {
        let amp = parse_ampacity("size, amps\n# comment\n2.5, 20\n4, 25\n12 AWG, 30\nbad,1\n");
        assert!(amp.ok);
        assert_eq!(amp.rows, vec![("2.5".into(), 20.0), ("4".into(), 25.0), ("12 AWG".into(), 30.0)]);
        assert_eq!(amp.errors, vec![AmpacityError { line: 6, key: "size" }]);
        assert!(!parse_ampacity("10").ok);
        assert_eq!(parse_ampacity("10").errors, vec![AmpacityError { line: 1, key: "cells" }]);
        let picked = pick_size(&PickOpts {
            amps: 16.0,
            length_m: 30.0,
            max_drop_pct: 3.0,
            volts: 230.0,
            phases: 1,
            material: "cu".into(),
            system: "metric".into(),
            temp_c: Some(75.0),
            factor: Some(1.0),
            x_per_m: Some(0.0),
            pf: Some(1.0),
            min_amps: Some(16.0),
            ampacity: Some(amp.rows.clone()),
            ..PickOpts::default()
        })
        .unwrap();
        assert_eq!((picked.size.as_str(), picked.ampacity, picked.ampacity_checked), ("12 AWG", Some(30.0), true));
        near(picked.mm2, 3.3087728761114765);
        near(picked.drop_v, 6.083505038779166);
        near(picked.drop_pct, 2.6450021907735506);
        let picked = pick_size(&PickOpts {
            amps: 10.0,
            length_m: 20.0,
            max_drop_pct: 3.0,
            volts: 230.0,
            phases: 1,
            material: "cu".into(),
            system: "metric".into(),
            min_amps: Some(10.0),
            ..PickOpts::default()
        })
        .unwrap();
        assert_eq!((picked.size.as_str(), picked.mm2, picked.ampacity, picked.ampacity_checked), ("1.5", 1.5, None, false));
        near(picked.drop_v, 5.59137124);
        near(picked.drop_pct, 2.431030973913044);
        assert!(
            pick_size(&PickOpts {
                amps: 10.0,
                length_m: 20.0,
                volts: 230.0,
                phases: 1,
                material: "cu".into(),
                system: "metric".into(),
                max_drop_pct: 0.001,
                ..PickOpts::default()
            })
            .is_none()
        );
        assert_eq!(breakers("us").len(), 18);
        assert_eq!(table_labels("metric")[1], "0.75");
    }
}
