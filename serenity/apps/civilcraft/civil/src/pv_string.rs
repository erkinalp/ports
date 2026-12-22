//! pv/pv-string.js (0.8 EG.15): how many modules in a string and how many strings on an inverter — `vocAt`, `vmpAt`,
//! `stringWindow` and `designStrings` (the string window from the cold Voc and the MPPT range, the longest string that
//! divides the modules evenly inside it, strings over the MPPT inputs from the current limits, DC ÷ AC, the checks and
//! the problems).

use crate::js::{jnum, max, min, round, to_number, truthy};
use serde_json::{Map, Value, json};

/// The label of `DEFAULT_STRING` (the starter values).
pub const DEFAULT_STRING_LABEL: &str = "starter values — replace with your site's record low, hot-cell temperature and the code's limits";

/// `DEFAULT_STRING`: the typed temperatures, system voltage and ratio bounds (starter values).
pub fn default_string() -> Value {
    json!({
        "tMin": jnum(-10.0), "tHot": jnum(70.0), "vSys": jnum(1000.0), "vocFactor": jnum(1.0),
        "dcacMin": jnum(1.0), "dcacMax": jnum(1.5), "label": DEFAULT_STRING_LABEL
    })
}

fn r2(x: f64) -> f64 {
    round(x * 100.0) / 100.0
}

/// `vocAt(m, T)`: Voc at T °C (`Voc · (1 + βVoc (T − 25))`).
pub fn voc_at(m: &Value, t: f64) -> f64 {
    let voc = m.get("voc").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let beta = m.get("betaVoc").and_then(Value::as_f64).unwrap_or(f64::NAN);
    voc * (1.0 + beta * (t - 25.0))
}

/// `vmpAt(m, T)`: Vmp at T °C (βVmp, else βVoc).
pub fn vmp_at(m: &Value, t: f64) -> f64 {
    let vmp = m.get("vmp").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let beta = match m.get("betaVmp") {
        None | Some(Value::Null) => m.get("betaVoc").and_then(Value::as_f64).unwrap_or(f64::NAN),
        Some(v) => v.as_f64().unwrap_or(f64::NAN),
    };
    vmp * (1.0 + beta * (t - 25.0))
}

/// `{ ...DEFAULT_STRING, ...o }`: the options with the defaults under them (unknown keys kept).
fn opts_of(o: Option<&Value>) -> Value {
    let mut m = match default_string() {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    if let Some(Value::Object(ov)) = o {
        for (k, v) in ov {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

struct Window {
    voc_cold: f64,
    vmp_cold: f64,
    vmp_hot: f64,
    v_limit: f64,
    by_voc: f64,
    by_mppt: f64,
    n_max: f64,
    n_min: f64,
    opts: Value,
}

impl Window {
    fn json(&self) -> Value {
        json!({
            "vocCold": jnum(self.voc_cold), "vmpCold": jnum(self.vmp_cold), "vmpHot": jnum(self.vmp_hot), "vLimit": jnum(self.v_limit),
            "nMax": jnum(self.n_max), "byVoc": jnum(self.by_voc), "byMppt": jnum(self.by_mppt), "nMin": jnum(self.n_min), "O": self.opts
        })
    }
}

fn window_of(module: &Value, inv: &Value, o: Option<&Value>) -> Window {
    let opts = opts_of(o);
    let op = |k: &str| to_number(opts.get(k).unwrap_or(&Value::Null));
    let (t_min, t_hot, v_sys, voc_factor) = (op("tMin"), op("tHot"), op("vSys"), op("vocFactor"));
    let voc_cold = voc_at(module, t_min);
    let vmp_cold = vmp_at(module, t_min);
    let vmp_hot = vmp_at(module, t_hot);
    let vdc_max = inv.get("vdcMax").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let v_limit = min(vdc_max, v_sys);
    let by_voc = (v_limit / (voc_cold * voc_factor) + 1e-9).floor();
    let mppt_max = inv.get("mpptMax").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let by_mppt = if mppt_max > 0.0 { (mppt_max / vmp_cold + 1e-9).floor() } else { f64::INFINITY };
    let mppt_min = inv.get("mpptMin").and_then(Value::as_f64).unwrap_or(f64::NAN);
    Window {
        voc_cold: r2(voc_cold),
        vmp_cold: r2(vmp_cold),
        vmp_hot: r2(vmp_hot),
        v_limit,
        by_voc,
        by_mppt,
        n_max: min(by_voc, by_mppt),
        n_min: (mppt_min / vmp_hot - 1e-9).ceil(),
        opts,
    }
}

/// `stringWindow(module, inverter, o)` → `{ vocCold, vmpCold, vmpHot, vLimit, nMax, byVoc, byMppt, nMin, O }`.
pub fn string_window(module: &Value, inv: &Value, o: Option<&Value>) -> Value {
    window_of(module, inv, o).json()
}

fn distribute(total: f64, bins: usize) -> Vec<f64> {
    if bins == 0 {
        return Vec::new();
    }
    let base = (total / bins as f64).floor();
    let extra = total - base * (bins as f64);
    (0..bins).map(|i| base + if (i as f64) < extra { 1.0 } else { 0.0 }).collect()
}

/// `designStrings({ modules, module, inverter, inverters, ...opts })`: the string size inside the window (the longest
/// that divides evenly, else the fewest left over), the strings spread over the MPPT inputs, the checks and problems.
pub fn design_strings(input: &Value) -> Value {
    let empty = Map::new();
    let inp = input.as_object().unwrap_or(&empty);
    let modules = match inp.get("modules") {
        Some(v) => to_number(v),
        None => f64::NAN,
    };
    let module = inp.get("module").cloned().unwrap_or_else(|| json!({}));
    let inv = inp.get("inverter").cloned().unwrap_or_else(|| json!({}));
    let inverters = match inp.get("inverters") {
        None => 1.0,
        Some(v) => to_number(v),
    };
    // the rest of the input object is the options
    let mut opts_o = Map::new();
    for (k, v) in inp {
        if !["modules", "module", "inverter", "inverters"].contains(&k.as_str()) {
            opts_o.insert(k.clone(), v.clone());
        }
    }
    let opts_json = Value::Object(opts_o);
    let w = window_of(&module, &inv, Some(&opts_json));
    let o = &w.opts;
    let ov = |k: &str| to_number(o.get(k).unwrap_or(&Value::Null));
    let (voc_factor, dcac_min, dcac_max) = (ov("vocFactor"), ov("dcacMin"), ov("dcacMax"));
    let inv_f = |k: &str| inv.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let mut problems: Vec<Value> = Vec::new();
    let mut checks: Vec<Value> = Vec::new();
    if !(w.n_max >= 1.0) {
        problems.push(json!({
            "code": "string.voc", "severity": "error",
            "vars": { "vocCold": jnum(w.voc_cold), "limit": jnum(w.v_limit) },
            "req": { "op": "<=", "value": jnum(w.v_limit), "unit": "V" },
            "found": { "value": jnum(r2(w.voc_cold * voc_factor)), "unit": "V" }
        }));
        return json!({ "ok": false, "n": jnum(0.0), "count": jnum(0.0), "leftover": jnum(modules), "window": w.json(), "checks": checks, "problems": problems });
    }
    if w.n_min > w.n_max {
        problems.push(json!({
            "code": "string.window", "severity": "error",
            "vars": { "nMin": jnum(w.n_min), "nMax": jnum(w.n_max) },
            "req": { "op": "<=", "value": jnum(w.n_max), "unit": "modules" },
            "found": { "value": jnum(w.n_min), "unit": "modules" }
        }));
    }
    let mut best: Option<(f64, f64, f64)> = None;
    let mut n = min(w.n_max, modules);
    let lower = max(1.0, w.n_min);
    let mut guard = 0usize;
    while n >= lower && guard < 2_000_000 {
        guard += 1;
        let count = (modules / n).floor();
        let left = modules - count * n;
        if count < 1.0 {
            n -= 1.0;
            continue;
        }
        if best.is_none_or(|b| left < b.2) {
            best = Some((n, count, left));
        }
        if left == 0.0 {
            break;
        }
        n -= 1.0;
    }
    let (n, count, left) = match best {
        Some(b) => b,
        None => {
            let nn = min(w.n_max, modules);
            let ll = max(0.0, modules - nn);
            problems.push(json!({
                "code": "string.mppt.low", "severity": "error",
                "vars": { "n": jnum(nn), "nMin": jnum(w.n_min) },
                "req": { "op": ">=", "value": jnum(w.n_min), "unit": "modules" },
                "found": { "value": jnum(nn), "unit": "modules" }
            }));
            (nn, 1.0, ll)
        }
    };
    let voc_string = r2(n * w.voc_cold * voc_factor);
    let vmp_hot_string = r2(n * w.vmp_hot);
    let vmp_cold_string = r2(n * w.vmp_cold);
    let mppt_max = inv_f("mpptMax");
    let mppt_min = inv_f("mpptMin");
    let ok_voc = voc_string <= w.v_limit;
    let ok_max = !(mppt_max > 0.0) || vmp_cold_string <= mppt_max;
    let ok_min = vmp_hot_string >= mppt_min;
    checks.push(json!({ "key": "voc", "value": jnum(voc_string), "limit": jnum(w.v_limit), "op": "<=", "unit": "V", "ok": ok_voc }));
    checks
        .push(json!({ "key": "mpptMax", "value": jnum(vmp_cold_string), "limit": jnum(mppt_max), "op": "<=", "unit": "V", "ok": ok_max }));
    checks.push(json!({ "key": "mpptMin", "value": jnum(vmp_hot_string), "limit": jnum(mppt_min), "op": ">=", "unit": "V", "ok": ok_min }));
    if !ok_voc {
        problems.push(json!({
            "code": "string.voc", "severity": "error", "vars": { "vocCold": jnum(voc_string), "limit": jnum(w.v_limit) },
            "req": { "op": "<=", "value": jnum(w.v_limit), "unit": "V" }, "found": { "value": jnum(voc_string), "unit": "V" }
        }));
    }
    if !ok_max {
        problems.push(json!({
            "code": "string.mppt.high", "severity": "warning", "vars": { "v": jnum(vmp_cold_string), "max": jnum(mppt_max) },
            "req": { "op": "<=", "value": jnum(mppt_max), "unit": "V" }, "found": { "value": jnum(vmp_cold_string), "unit": "V" }
        }));
    }
    if !ok_min {
        problems.push(json!({
            "code": "string.mppt.low", "severity": "warning", "vars": { "v": jnum(vmp_hot_string), "min": jnum(mppt_min) },
            "req": { "op": ">=", "value": jnum(mppt_min), "unit": "V" }, "found": { "value": jnum(vmp_hot_string), "unit": "V" }
        }));
    }
    // strings per MPPT input from the current limits; inputs available
    let mppts = max(
        1.0,
        (match inv.get("mppts") {
            Some(v) if truthy(Some(v)) => to_number(v),
            _ => 1.0,
        }) * inverters,
    );
    let idc_max = inv_f("idcMax");
    let isc_max = inv_f("iscMax");
    let imp = module.get("imp").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let isc = module.get("isc").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let per_imp = if idc_max > 0.0 { (idc_max / imp + 1e-9).floor() } else { f64::INFINITY };
    let per_isc = if isc_max > 0.0 { (isc_max / isc + 1e-9).floor() } else { f64::INFINITY };
    let per_mppt = min(per_imp, per_isc);
    let need_mppts = if per_mppt >= 1.0 { (count / per_mppt).ceil() } else { f64::INFINITY };
    checks
        .push(json!({ "key": "current", "value": jnum(r2(imp)), "limit": jnum(idc_max), "op": "<=", "unit": "A", "ok": per_mppt >= 1.0 }));
    if per_mppt < 1.0 {
        problems.push(json!({
            "code": "string.current", "severity": "error", "vars": { "imp": jnum(imp), "max": jnum(idc_max) },
            "req": { "op": "<=", "value": jnum(idc_max), "unit": "A" }, "found": { "value": jnum(imp), "unit": "A" }
        }));
    } else if need_mppts > mppts {
        problems.push(json!({
            "code": "string.inputs", "severity": "error", "vars": { "count": jnum(count), "perMppt": jnum(per_mppt), "mppts": jnum(mppts) },
            "req": { "op": "<=", "value": jnum(mppts * per_mppt), "unit": "strings" }, "found": { "value": jnum(count), "unit": "strings" }
        }));
    }
    checks.push(json!({
        "key": "inputs", "value": jnum(count), "limit": jnum(mppts * if per_mppt.is_finite() { per_mppt } else { count }),
        "op": "<=", "unit": "strings", "ok": need_mppts <= mppts
    }));
    if left > 0.0 {
        problems.push(json!({
            "code": "string.uneven", "severity": "note", "vars": { "left": jnum(left), "n": jnum(n), "count": jnum(count) },
            "found": { "value": jnum(left), "unit": "modules" }
        }));
    }
    // DC ÷ AC
    let wp = module.get("wp").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let kwp = n * count * wp / 1000.0;
    let ac = inv_f("pacKw") * inverters;
    let dcac = if ac > 0.0 { kwp / ac } else { 0.0 };
    let ok_dcac = dcac >= dcac_min && dcac <= dcac_max;
    checks.push(json!({ "key": "dcac", "value": jnum(r2(dcac)), "limit": jnum(dcac_max), "op": "<=", "unit": "", "ok": ok_dcac }));
    if ac > 0.0 && dcac > dcac_max {
        problems.push(json!({
            "code": "string.dcac.high", "severity": "warning", "vars": { "ratio": jnum(r2(dcac)), "max": jnum(dcac_max) },
            "req": { "op": "<=", "value": jnum(dcac_max) }, "found": { "value": jnum(r2(dcac)) }
        }));
    }
    if ac > 0.0 && dcac < dcac_min {
        problems.push(json!({
            "code": "string.dcac.low", "severity": "note", "vars": { "ratio": jnum(r2(dcac)), "min": jnum(dcac_min) },
            "req": { "op": ">=", "value": jnum(dcac_min) }, "found": { "value": jnum(r2(dcac)) }
        }));
    }
    let strings_per_mppt: Vec<Value> = if need_mppts.is_finite() {
        let bins_f = min(mppts, max(1.0, need_mppts));
        let bins = if bins_f.is_finite() && bins_f >= 0.0 { bins_f as usize } else { 0 };
        distribute(count, bins).into_iter().map(jnum).collect()
    } else {
        vec![jnum(count)]
    };
    let has_error = problems.iter().any(|p| p.get("severity").and_then(Value::as_str) == Some("error"));
    json!({
        "ok": !has_error, "n": jnum(n), "count": jnum(count), "leftover": jnum(left), "mppts": jnum(mppts),
        "mpptsUsed": strings_per_mppt.len(), "stringsPerMppt": strings_per_mppt,
        "perMppt": if per_mppt.is_finite() { jnum(per_mppt) } else { Value::Null },
        "kwp": jnum(r2(kwp)), "acKw": jnum(ac), "dcac": jnum(r2(dcac)),
        "vocString": jnum(voc_string), "vmpHotString": jnum(vmp_hot_string), "vmpColdString": jnum(vmp_cold_string),
        "window": w.json(), "checks": checks, "problems": problems, "inputs": o.clone()
    })
}
