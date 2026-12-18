//! pv-string.js — how many modules in a string and how many strings on an inverter (0.8 EG.15; the JavaScript 0.14.0
//! `app/pv-string.js`). No DOM, no model. The module and inverter are the person's rows; temperatures and safety
//! factors are typed parameters, not code compliance.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use serde_json::{Value as J, json};

use crate::js::{max, min, round};

pub const DEFAULT_LABEL: &str = "starter values — replace with your site's record low, hot-cell temperature and the code's limits";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Module {
    pub voc: f64,
    pub vmp: f64,
    pub isc: f64,
    pub imp: f64,
    pub beta_voc: f64,
    pub beta_vmp: Option<f64>,
    pub wp: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inverter {
    pub pac_kw: f64,
    pub vdc_max: f64,
    pub mppt_min: f64,
    pub mppt_max: f64,
    pub mppts: f64,
    pub idc_max: f64,
    pub isc_max: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StringOpts {
    pub t_min: f64,
    pub t_hot: f64,
    pub v_sys: f64,
    pub voc_factor: f64,
    pub dcac_min: f64,
    pub dcac_max: f64,
}

impl Default for StringOpts {
    fn default() -> Self {
        StringOpts { t_min: -10.0, t_hot: 70.0, v_sys: 1000.0, voc_factor: 1.0, dcac_min: 1.0, dcac_max: 1.5 }
    }
}

fn r2(x: f64) -> f64 {
    round(x * 100.0) / 100.0
}

pub fn voc_at(m: &Module, t: f64) -> f64 {
    m.voc * (1.0 + m.beta_voc * (t - 25.0))
}

pub fn vmp_at(m: &Module, t: f64) -> f64 {
    m.vmp * (1.0 + m.beta_vmp.unwrap_or(m.beta_voc) * (t - 25.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct StringWindow {
    pub voc_cold: f64,
    pub vmp_cold: f64,
    pub vmp_hot: f64,
    pub v_limit: f64,
    pub n_max: f64,
    pub by_voc: f64,
    pub by_mppt: f64,
    pub n_min: f64,
    pub opts: StringOpts,
}

fn opts_json(o: &StringOpts) -> J {
    json!({
        "tMin": o.t_min, "tHot": o.t_hot, "vSys": o.v_sys, "vocFactor": o.voc_factor,
        "dcacMin": o.dcac_min, "dcacMax": o.dcac_max, "label": DEFAULT_LABEL,
    })
}

fn window_json(w: &StringWindow) -> J {
    let num = |x: f64| if x.is_finite() { json!(x) } else { J::Null };
    json!({
        "vocCold": w.voc_cold, "vmpCold": w.vmp_cold, "vmpHot": w.vmp_hot, "vLimit": w.v_limit,
        "nMax": num(w.n_max), "byVoc": num(w.by_voc), "byMppt": num(w.by_mppt), "nMin": num(w.n_min),
        "O": opts_json(&w.opts),
    })
}

/// `stringWindow(module, inv, opts)`
pub fn string_window(m: &Module, inv: &Inverter, o: &StringOpts) -> StringWindow {
    let voc_cold = voc_at(m, o.t_min);
    let vmp_cold = vmp_at(m, o.t_min);
    let vmp_hot = vmp_at(m, o.t_hot);
    let v_limit = min(inv.vdc_max, o.v_sys);
    let by_voc = (v_limit / (voc_cold * o.voc_factor) + 1e-9).floor();
    let by_mppt = if inv.mppt_max > 0.0 { (inv.mppt_max / vmp_cold + 1e-9).floor() } else { f64::INFINITY };
    StringWindow {
        voc_cold: r2(voc_cold),
        vmp_cold: r2(vmp_cold),
        vmp_hot: r2(vmp_hot),
        v_limit,
        n_max: min(by_voc, by_mppt),
        by_voc,
        by_mppt,
        n_min: (inv.mppt_min / vmp_hot - 1e-9).ceil(),
        opts: o.clone(),
    }
}

fn distribute(total: i64, bins: i64) -> Vec<i64> {
    let bins = bins.max(1);
    let base = total / bins;
    let extra = total - base * bins;
    (0..bins).map(|i| base + if i < extra { 1 } else { 0 }).collect()
}

/// `designStrings({ modules, module, inverter, inverters, ...opts })` as the JS result object.
pub fn design_strings(modules: i64, m: &Module, inv: &Inverter, inverters: i64, opts: &StringOpts) -> J {
    let w = string_window(m, inv, opts);
    let o = &w.opts;
    let inverters_f = inverters as f64;
    let mut problems: Vec<J> = Vec::new();
    let mut checks: Vec<J> = Vec::new();
    if !(w.n_max >= 1.0) {
        problems.push(json!({
            "code": "string.voc", "severity": "error",
            "vars": { "vocCold": w.voc_cold, "limit": w.v_limit },
            "req": { "op": "<=", "value": w.v_limit, "unit": "V" },
            "found": { "value": r2(w.voc_cold * o.voc_factor), "unit": "V" },
        }));
        return json!({
            "ok": false, "n": 0, "count": 0, "leftover": modules, "window": window_json(&w),
            "checks": checks, "problems": problems,
        });
    }
    if w.n_min > w.n_max {
        problems.push(json!({
            "code": "string.window", "severity": "error",
            "vars": { "nMin": w.n_min, "nMax": w.n_max },
            "req": { "op": "<=", "value": w.n_max, "unit": "modules" },
            "found": { "value": w.n_min, "unit": "modules" },
        }));
    }
    let n_max_i = if w.n_max.is_finite() { w.n_max as i64 } else { modules };
    let n_min_i = if w.n_min.is_finite() { w.n_min as i64 } else { 1 };
    let start = n_max_i.min(modules);
    let end = 1.max(n_min_i);
    let mut best: Option<(i64, i64, i64)> = None;
    let mut n = start;
    while n >= end {
        let count = modules.div_euclid(n);
        let left = modules - count * n;
        if count < 1 {
            n -= 1;
            continue;
        }
        if best.is_none_or(|(_, _, bl)| left < bl) {
            best = Some((n, count, left));
        }
        if left == 0 {
            break;
        }
        n -= 1;
    }
    let (n, count, left) = match best {
        Some(b) => b,
        None => {
            let nn = if w.n_max.is_finite() { (w.n_max as i64).min(modules) } else { modules };
            let ll = 0.max(modules - nn);
            problems.push(json!({
                "code": "string.mppt.low", "severity": "error",
                "vars": { "n": nn, "nMin": w.n_min },
                "req": { "op": ">=", "value": w.n_min, "unit": "modules" },
                "found": { "value": nn, "unit": "modules" },
            }));
            (nn, 1, ll)
        }
    };
    let nf = n as f64;
    let voc_string = r2(nf * w.voc_cold * o.voc_factor);
    let vmp_hot_string = r2(nf * w.vmp_hot);
    let vmp_cold_string = r2(nf * w.vmp_cold);
    checks.push(json!({ "key": "voc", "value": voc_string, "limit": w.v_limit, "op": "<=", "unit": "V", "ok": voc_string <= w.v_limit }));
    checks.push(json!({ "key": "mpptMax", "value": vmp_cold_string, "limit": inv.mppt_max, "op": "<=", "unit": "V", "ok": !(inv.mppt_max > 0.0) || vmp_cold_string <= inv.mppt_max }));
    checks.push(json!({ "key": "mpptMin", "value": vmp_hot_string, "limit": inv.mppt_min, "op": ">=", "unit": "V", "ok": vmp_hot_string >= inv.mppt_min }));
    if voc_string > w.v_limit {
        problems.push(json!({
            "code": "string.voc", "severity": "error",
            "vars": { "vocCold": voc_string, "limit": w.v_limit },
            "req": { "op": "<=", "value": w.v_limit, "unit": "V" },
            "found": { "value": voc_string, "unit": "V" },
        }));
    }
    if inv.mppt_max > 0.0 && vmp_cold_string > inv.mppt_max {
        problems.push(json!({
            "code": "string.mppt.high", "severity": "warning",
            "vars": { "v": vmp_cold_string, "max": inv.mppt_max },
            "req": { "op": "<=", "value": inv.mppt_max, "unit": "V" },
            "found": { "value": vmp_cold_string, "unit": "V" },
        }));
    }
    if vmp_hot_string < inv.mppt_min {
        problems.push(json!({
            "code": "string.mppt.low", "severity": "warning",
            "vars": { "v": vmp_hot_string, "min": inv.mppt_min },
            "req": { "op": ">=", "value": inv.mppt_min, "unit": "V" },
            "found": { "value": vmp_hot_string, "unit": "V" },
        }));
    }
    let mppts = max(1.0, (if inv.mppts.is_finite() && inv.mppts != 0.0 { inv.mppts } else { 1.0 }) * inverters_f);
    let per_mppt_imp = if inv.idc_max > 0.0 { (inv.idc_max / m.imp + 1e-9).floor() } else { f64::INFINITY };
    let per_mppt_isc = if inv.isc_max > 0.0 { (inv.isc_max / m.isc + 1e-9).floor() } else { f64::INFINITY };
    let per_mppt = min(per_mppt_imp, per_mppt_isc);
    let need_mppts = if per_mppt >= 1.0 { (count as f64 / per_mppt).ceil() } else { f64::INFINITY };
    checks.push(json!({ "key": "current", "value": r2(m.imp), "limit": inv.idc_max, "op": "<=", "unit": "A", "ok": per_mppt >= 1.0 }));
    if per_mppt < 1.0 {
        problems.push(json!({
            "code": "string.current", "severity": "error",
            "vars": { "imp": m.imp, "max": inv.idc_max },
            "req": { "op": "<=", "value": inv.idc_max, "unit": "A" },
            "found": { "value": m.imp, "unit": "A" },
        }));
    } else if need_mppts > mppts {
        problems.push(json!({
            "code": "string.inputs", "severity": "error",
            "vars": { "count": count, "perMppt": per_mppt, "mppts": mppts },
            "req": { "op": "<=", "value": mppts * per_mppt, "unit": "strings" },
            "found": { "value": count, "unit": "strings" },
        }));
    }
    let lim = mppts * if per_mppt.is_finite() { per_mppt } else { count as f64 };
    checks.push(json!({ "key": "inputs", "value": count, "limit": lim, "op": "<=", "unit": "strings", "ok": need_mppts <= mppts }));
    if left > 0 {
        problems.push(json!({
            "code": "string.uneven", "severity": "note",
            "vars": { "left": left, "n": n, "count": count },
            "found": { "value": left, "unit": "modules" },
        }));
    }
    let kwp = nf * count as f64 * m.wp / 1000.0;
    let ac = inv.pac_kw * inverters_f;
    let dcac = if ac > 0.0 { kwp / ac } else { 0.0 };
    checks.push(json!({ "key": "dcac", "value": r2(dcac), "limit": o.dcac_max, "op": "<=", "unit": "", "ok": dcac >= o.dcac_min && dcac <= o.dcac_max }));
    if ac > 0.0 && dcac > o.dcac_max {
        problems.push(json!({
            "code": "string.dcac.high", "severity": "warning",
            "vars": { "ratio": r2(dcac), "max": o.dcac_max },
            "req": { "op": "<=", "value": o.dcac_max },
            "found": { "value": r2(dcac) },
        }));
    }
    if ac > 0.0 && dcac < o.dcac_min {
        problems.push(json!({
            "code": "string.dcac.low", "severity": "note",
            "vars": { "ratio": r2(dcac), "min": o.dcac_min },
            "req": { "op": ">=", "value": o.dcac_min },
            "found": { "value": r2(dcac) },
        }));
    }
    let strings_per: Vec<i64> =
        if need_mppts.is_finite() { distribute(count, min(mppts, max(1.0, need_mppts)) as i64) } else { vec![count] };
    let ok = !problems.iter().any(|p| p.get("severity").and_then(J::as_str) == Some("error"));
    let per_mppt_json = if per_mppt.is_finite() { json!(per_mppt) } else { J::Null };
    json!({
        "ok": ok, "n": n, "count": count, "leftover": left, "mppts": mppts,
        "mpptsUsed": strings_per.len(), "stringsPerMppt": strings_per, "perMppt": per_mppt_json,
        "kwp": r2(kwp), "acKw": ac, "dcac": r2(dcac),
        "vocString": voc_string, "vmpHotString": vmp_hot_string, "vmpColdString": vmp_cold_string,
        "window": window_json(&w), "checks": checks, "problems": problems, "inputs": opts_json(o),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m() -> Module {
        Module { voc: 49.5, vmp: 41.0, isc: 10.3, imp: 9.76, beta_voc: -0.0028, beta_vmp: Some(-0.003), wp: 400.0 }
    }
    fn inv() -> Inverter {
        Inverter { pac_kw: 5.0, vdc_max: 600.0, mppt_min: 120.0, mppt_max: 500.0, mppts: 2.0, idc_max: 13.0, isc_max: 18.0 }
    }
    #[test]
    fn strings_as_the_js() {
        let mo = m();
        let io = inv();
        let o = StringOpts::default();
        assert!((voc_at(&mo, -10.0) - 54.351000000000006).abs() < 1e-12);
        let w = string_window(&mo, &io, &o);
        assert_eq!(
            (w.voc_cold, w.vmp_cold, w.vmp_hot, w.v_limit, w.n_max, w.by_voc, w.by_mppt, w.n_min),
            (54.35, 45.31, 35.46, 600.0, 11.0, 11.0, 11.0, 4.0)
        );
        let d20 = design_strings(20, &mo, &io, 1, &o);
        assert_eq!(d20.get("ok"), Some(&json!(true)));
        assert_eq!(d20.get("n"), Some(&json!(10)));
        assert_eq!(d20.get("count"), Some(&json!(2)));
        assert_eq!(d20.get("leftover"), Some(&json!(0)));
        assert_eq!((d20.get("mppts"), d20.get("mpptsUsed")), (Some(&json!(2.0)), Some(&json!(2))));
        assert_eq!(d20.get("stringsPerMppt"), Some(&json!([1, 1])));
        assert_eq!(d20.get("kwp"), Some(&json!(8.0)));
        assert_eq!(d20.get("acKw"), Some(&json!(5.0)));
        assert_eq!(d20.get("dcac"), Some(&json!(1.6)));
        assert_eq!(d20.get("vocString"), Some(&json!(543.5)));
        assert_eq!(d20.get("vmpHotString"), Some(&json!(354.6)));
        assert_eq!(d20.get("vmpColdString"), Some(&json!(453.1)));
        let probs = d20.get("problems").and_then(J::as_array).unwrap();
        assert_eq!(probs.first().and_then(|p| p.get("code")).and_then(J::as_str), Some("string.dcac.high"));
        let checks = d20.get("checks").and_then(J::as_array).unwrap();
        assert_eq!(checks.len(), 6);
        assert_eq!(checks.get(5).and_then(|c| c.get("key")).and_then(J::as_str), Some("dcac"));
        assert_eq!(checks.get(5).and_then(|c| c.get("ok")), Some(&json!(false)));
        let d13 = design_strings(13, &mo, &io, 1, &o);
        assert_eq!((d13.get("n"), d13.get("count"), d13.get("leftover")), (Some(&json!(6)), Some(&json!(2)), Some(&json!(1))));
        let p13 = d13.get("problems").and_then(J::as_array).unwrap();
        assert_eq!(p13.first().and_then(|p| p.get("code")).and_then(J::as_str), Some("string.uneven"));
        assert_eq!(p13.get(1).and_then(|p| p.get("code")).and_then(J::as_str), Some("string.dcac.low"));
        let bad = design_strings(20, &Module { voc: 700.0, ..mo.clone() }, &io, 1, &o);
        assert_eq!(bad.get("ok"), Some(&json!(false)));
        assert_eq!(bad.get("n"), Some(&json!(0)));
        assert_eq!(bad.get("leftover"), Some(&json!(20)));
    }
}
