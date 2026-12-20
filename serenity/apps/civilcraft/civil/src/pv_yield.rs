//! pv/pv-yield.js (0.8 EG.15): the energy a PV array gives in a year — `DEFAULT_LOSSES`, `cellTemperature`,
//! `moduleDc`, `skyYear`, `sunGridOf` and `yieldOf` (plane-of-array light, cell temperature, DC power, losses,
//! inverter clipping, the monthly and annual energy, the performance ratio, the notes and problems).

use crate::js::{arr, jnum, max, round, to_number, truthy};
use crate::pv::{day_irradiance, poa, DayIrradiance, PvSite, Sky, SunAt, DAYS_IN_MONTH};
use serde_json::{Map, Value, json};

/// `DEFAULT_TAMB`: the default air temperature (°C).
pub const DEFAULT_TAMB: f64 = 20.0;
/// The label of `DEFAULT_LOSSES` (the starter values).
pub const DEFAULT_LOSSES_LABEL: &str = "starter values — replace with your project's losses";

/// `DEFAULT_LOSSES`: the starter loss chain, labelled as starter values.
pub fn default_losses() -> Value {
    json!({ "soiling": 0.02, "wiring": 0.02, "mismatch": 0.02, "availability": 0.01, "inverter": 0.97, "label": DEFAULT_LOSSES_LABEL })
}

/// The loss chain `{ ...DEFAULT_LOSSES, ...losses }`; `inverter: None` is a null inverter efficiency (falls back to the
/// inverter's own eta, then 0.97).
#[derive(Clone, Debug, PartialEq)]
pub struct Losses {
    pub soiling: f64,
    pub wiring: f64,
    pub mismatch: f64,
    pub availability: f64,
    pub inverter: Option<f64>,
    pub label: Value,
}

impl Default for Losses {
    fn default() -> Self {
        Losses {
            soiling: 0.02,
            wiring: 0.02,
            mismatch: 0.02,
            availability: 0.01,
            inverter: Some(0.97),
            label: json!(DEFAULT_LOSSES_LABEL),
        }
    }
}

impl Losses {
    /// The losses as JSON (`inputs.losses`).
    pub fn json(&self) -> Value {
        json!({
            "soiling": jnum(self.soiling), "wiring": jnum(self.wiring), "mismatch": jnum(self.mismatch),
            "availability": jnum(self.availability), "inverter": self.inverter.map_or(Value::Null, jnum), "label": self.label
        })
    }
}

/// `{ ...DEFAULT_LOSSES, ...losses }`: a missing field keeps the default, a null `inverter` clears it.
pub fn losses_of(v: Option<&Value>) -> Losses {
    let d = Losses::default();
    let Some(o) = v.filter(|x| x.is_object()) else { return d };
    let num = |k: &str, def: f64| match o.get(k) {
        None => def,
        Some(x) => to_number(x),
    };
    let inverter = match o.get("inverter") {
        None => d.inverter,
        Some(Value::Null) => None,
        Some(x) => Some(to_number(x)),
    };
    Losses {
        soiling: num("soiling", d.soiling),
        wiring: num("wiring", d.wiring),
        mismatch: num("mismatch", d.mismatch),
        availability: num("availability", d.availability),
        inverter,
        label: o.get("label").cloned().unwrap_or(d.label),
    }
}

/// `cellTemperature(tAmb, g, noct)`: the NOCT cell temperature (°C), g in W/m².
pub fn cell_temperature(t_amb: f64, g: f64, noct: f64) -> f64 {
    t_amb + (noct - 20.0) / 800.0 * g
}

/// `moduleDc(g, tCell, module)`: the module's DC power (W) at g W/m² and tCell °C.
pub fn module_dc(g: f64, t_cell: f64, module: &Value) -> f64 {
    let wp = module.get("wp").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let gamma = module.get("gammaPmax").and_then(Value::as_f64).unwrap_or(f64::NAN);
    wp * (g / 1000.0) * (1.0 + gamma * (t_cell - 25.0))
}

/// `skyYear(site, sky, { tz })`: the sun and light of every month once (months 1..12).
pub fn sky_year(site: &PvSite, sky: &Sky, tz: Option<f64>) -> Vec<DayIrradiance> {
    (1..=12).map(|m| day_irradiance(site, m, sky, tz)).collect()
}

/// `sunGridOf(months)`: the sun of every hour of every month (`null` when it is down).
pub fn sun_grid_of(months: &[DayIrradiance]) -> Vec<Vec<Option<SunAt>>> {
    months.iter().map(|d| d.hours.iter().map(|x| x.sun).collect()).collect()
}

fn r1(x: f64) -> f64 {
    round(x * 10.0) / 10.0
}
fn r3(x: f64) -> f64 {
    round(x * 1000.0) / 1000.0
}

struct ArrOut {
    id: Value,
    name: Value,
    kwp: f64,
    modules: Value,
    tilt: Value,
    azimuth: Value,
    monthly: Vec<Value>,
    dc_y: f64,
    poa_y: f64,
    poa_free: f64,
    eff_free: f64,
    beam_y: f64,
    beam_lost: f64,
}

/// `yieldOf({ arrays, site, sky, tAmb, albedo, losses, inverter, shade, tz })` (pv-yield.js): the energy of the arrays in
/// a year. `arrays` are `{ id, name, module, modules, tilt, azimuth, normal }`, `shade` maps an array id to its
/// `[12][24]` beam-shading fractions (`null` where the sun is down or behind the plane). `months` is `sky_year`'s
/// output when the caller already has it; otherwise it is computed from `site` and `sky`.
pub fn yield_of(input: &Value, months: Option<&[DayIrradiance]>) -> Value {
    let empty = Map::new();
    let inp = input.as_object().unwrap_or(&empty);
    let arrays = arr(inp.get("arrays"));
    let site = crate::pv::pv_site(inp.get("site"));
    let sky = crate::pv::sky_of(inp.get("sky"));
    let t_amb = inp.get("tAmb").cloned().unwrap_or_else(|| json!(DEFAULT_TAMB));
    let albedo = match inp.get("albedo") {
        None | Some(Value::Null) => 0.2,
        Some(v) => to_number(v),
    };
    let losses_v = inp.get("losses");
    let losses = losses_of(losses_v);
    let inverter = inp.get("inverter").filter(|v| !v.is_null() && truthy(Some(v)));
    let eta_inv = inverter.and_then(|i| i.get("eta")).filter(|v| !v.is_null()).map(to_number);
    let inverter_eta = losses.inverter.or(eta_inv).unwrap_or(0.97);
    let chain = (1.0 - losses.soiling) * (1.0 - losses.mismatch) * (1.0 - losses.wiring) * (1.0 - losses.availability) * inverter_eta;
    let computed: Vec<DayIrradiance>;
    let days: &[DayIrradiance] = match months {
        Some(m) => m,
        None => {
            computed = sky_year(&site, &sky, inp.get("tz").and_then(Value::as_f64));
            &computed
        }
    };
    let mut problems: Vec<Value> = Vec::new();
    for d in days {
        problems.extend(d.problems.iter().cloned());
    }
    let shade = inp.get("shade").filter(|v| v.is_object());
    let mut hourly: Vec<Vec<[f64; 24]>> = vec![vec![[0.0; 24]; days.len()]; arrays.len()];
    let mut outs: Vec<ArrOut> = Vec::new();
    for (ai, a) in arrays.iter().enumerate() {
        let n = to_number(a.get("modules").unwrap_or(&Value::Null));
        let module = a.get("module").cloned().unwrap_or_else(|| json!({}));
        let wp = module.get("wp").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let kwp = r3(n * wp / 1000.0);
        let id_val = a.get("id").cloned().unwrap_or(Value::Null);
        let id_key = match &id_val {
            Value::String(s) => s.clone(),
            v => crate::js::to_js_string(v),
        };
        let sh = shade.and_then(|s| s.get(&id_key));
        let noct = module.get("noct").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let b0 = module.get("iamB0").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let normal = a
            .get("normal")
            .and_then(Value::as_array)
            .map(|v| [0, 1, 2].map(|k| v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)))
            .unwrap_or([f64::NAN; 3]);
        let mut mo: Vec<Value> = Vec::new();
        let (mut dc_y, mut poa_y, mut poa_free, mut eff_free, mut beam_y, mut beam_lost) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for (mi, d) in days.iter().enumerate() {
            let t = match &t_amb {
                Value::Array(v) => v.get(mi).map(to_number).unwrap_or(f64::NAN),
                v => to_number(v),
            };
            let (mut dc_day, mut eff_day, mut eff_free_day, mut irr_day, mut beam_day, mut lost_day) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            for x in &d.hours {
                if x.sun.is_none() {
                    continue;
                }
                let p = poa(x, normal, albedo, b0);
                let f = match sh.and_then(|s| s.get(mi)).and_then(|m| m.get(x.h as usize)) {
                    None | Some(Value::Null) => 0.0,
                    Some(v) => to_number(v),
                };
                let g = if p.beam > 0.0 { p.beam_iam * (1.0 - f) + p.sky + p.ground } else { p.sky + p.ground };
                let tc = cell_temperature(t, g, noct);
                let w = n * max(0.0, module_dc(g, tc, &module));
                dc_day += w / 1000.0;
                if let Some(hv) = hourly.get_mut(ai).and_then(|hm| hm.get_mut(mi)) {
                    hv[x.h as usize] = w / 1000.0 * chain;
                }
                eff_day += g / 1000.0;
                eff_free_day += p.total / 1000.0;
                irr_day += p.total_no_iam / 1000.0;
                beam_day += p.beam_iam / 1000.0;
                lost_day += p.beam_iam * f / 1000.0;
            }
            let k = DAYS_IN_MONTH.get(mi).copied().unwrap_or(f64::NAN);
            mo.push(json!({
                "month": mi + 1, "poaKwhM2": r1(irr_day * k),
                "shadeLossPct": r1(if eff_free_day > 0.0 { (eff_free_day - eff_day) / eff_free_day * 100.0 } else { 0.0 }),
                "beamLossPct": r1(if beam_day > 0.0 { lost_day / beam_day * 100.0 } else { 0.0 }),
                "dcKwh": r1(dc_day * k), "acKwh": jnum(0.0)
            }));
            dc_y += dc_day * k;
            poa_y += eff_day * k;
            poa_free += irr_day * k;
            eff_free += eff_free_day * k;
            beam_y += beam_day * k;
            beam_lost += lost_day * k;
        }
        outs.push(ArrOut {
            id: id_val,
            name: a.get("name").cloned().unwrap_or(Value::Null),
            kwp,
            modules: a.get("modules").cloned().unwrap_or(Value::Null),
            tilt: a.get("tilt").cloned().unwrap_or(Value::Null),
            azimuth: a.get("azimuth").cloned().unwrap_or(Value::Null),
            monthly: mo,
            dc_y,
            poa_y,
            poa_free,
            eff_free,
            beam_y,
            beam_lost,
        });
    }
    // clip at the inverters' rating, then month by month
    let pac = match inverter.and_then(|i| i.get("pacKw")) {
        Some(v) if to_number(v) > 0.0 && to_number(v).is_finite() => to_number(v),
        _ => f64::INFINITY,
    };
    let (mut clipped_kwh, mut unclipped_kwh) = (0.0, 0.0);
    for (mi, _d) in days.iter().enumerate() {
        let k = DAYS_IN_MONTH.get(mi).copied().unwrap_or(f64::NAN);
        let mut scale = [1.0f64; 24];
        for h in 0..24 {
            let mut tot = 0.0;
            for ai in 0..arrays.len() {
                tot += hourly.get(ai).and_then(|hm| hm.get(mi)).map_or(0.0, |hv| hv[h]);
            }
            if tot > pac {
                scale[h] = pac / tot;
                clipped_kwh += (tot - pac) * k;
            }
            unclipped_kwh += tot * k;
        }
        for ai in 0..arrays.len() {
            let mut sum = 0.0;
            for h in 0..24 {
                sum += hourly.get(ai).and_then(|hm| hm.get(mi)).map_or(0.0, |hv| hv[h]) * scale[h];
            }
            let ac_m = r1(sum * k);
            if let Some(m) = outs.get_mut(ai).and_then(|o| o.monthly.get_mut(mi))
                && let Some(obj) = m.as_object_mut()
            {
                obj.insert("acKwh".into(), jnum(ac_m));
            }
        }
    }
    let (mut sum_dc, mut sum_ac, mut sum_kwp, mut sum_poa) = (0.0, 0.0, 0.0, 0.0);
    let mut annuals: Vec<Value> = Vec::new();
    for o in &outs {
        let mut ac = 0.0;
        for m in &o.monthly {
            ac += m.get("acKwh").and_then(Value::as_f64).unwrap_or(f64::NAN);
        }
        let dc = o.dc_y;
        annuals.push(json!({
            "poaKwhM2": r1(o.poa_free),
            "poaFreeKwhM2": r1(o.poa_free),
            "dcKwh": jnum(round(dc)),
            "acKwh": jnum(round(ac)),
            "specificKwhKwp": if o.kwp > 0.0 { jnum(round(ac / o.kwp)) } else { jnum(0.0) },
            "pr": if o.kwp > 0.0 && o.poa_free > 0.0 { jnum(r3(ac / (o.kwp * o.poa_free))) } else { jnum(0.0) },
            "shadeLossPct": r1(if o.eff_free > 0.0 { (o.eff_free - o.poa_y) / o.eff_free * 100.0 } else { 0.0 }),
            "beamLossPct": r1(if o.beam_y > 0.0 { o.beam_lost / o.beam_y * 100.0 } else { 0.0 })
        }));
        sum_dc += dc;
        sum_ac += ac;
        sum_kwp += o.kwp;
        sum_poa += o.poa_free * o.kwp;
    }
    let monthly_total: Vec<Value> = (0..days.len())
        .map(|mi| {
            let mut s = 0.0;
            for o in &outs {
                s += o.monthly.get(mi).and_then(|m| m.get("acKwh")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            }
            json!({ "month": mi + 1, "acKwh": r1(s) })
        })
        .collect();
    let shade_loss_total = if sum_poa > 0.0 {
        let mut s = 0.0;
        for (i, o) in outs.iter().enumerate() {
            let sl = annuals.get(i).and_then(|a| a.get("shadeLossPct")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let pf = annuals.get(i).and_then(|a| a.get("poaFreeKwhM2")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            s += sl * o.kwp * pf;
        }
        r1(s / sum_poa)
    } else {
        0.0
    };
    let total = json!({
        "kwp": r3(sum_kwp), "dcKwh": jnum(round(sum_dc)), "acKwh": jnum(round(sum_ac)),
        "specificKwhKwp": if sum_kwp > 0.0 { jnum(round(sum_ac / sum_kwp)) } else { jnum(0.0) },
        "pr": if sum_poa > 0.0 { jnum(r3(sum_ac / sum_poa)) } else { jnum(0.0) },
        "clippedKwh": jnum(round(clipped_kwh)),
        "clippedPct": if unclipped_kwh > 0.0 { r1(clipped_kwh / unclipped_kwh * 100.0) } else { 0.0 },
        "monthly": monthly_total,
        "shadeLossPct": shade_loss_total
    });
    let mode = sky.mode();
    let mut notes: Vec<Value> =
        vec![json!({ "key": if mode == "monthly" { "pv.note.diffuse" } else { "pv.note.clear" } }), json!({ "key": "pv.note.linear" }), json!({ "key": "pv.note.temp" })];
    if mode == "monthly" {
        notes.insert(0, json!({ "key": "pv.note.diffuse" }));
    }
    let losses_default_label = match losses_v {
        None => true,
        Some(Value::Null) => false,
        Some(v) => v.get("label") == Some(&json!(DEFAULT_LOSSES_LABEL)),
    };
    let inv_starter = inverter.is_some_and(|i| i.get("starter").is_some_and(|v| truthy(Some(v))));
    let arr_starter = arrays.iter().any(|a| a.get("module").and_then(|m| m.get("starter")).is_some_and(|v| truthy(Some(v))));
    if arr_starter || losses_default_label || inv_starter {
        notes.push(json!({ "key": "pv.note.starter" }));
    }
    let mut seen: Vec<String> = Vec::new();
    let notes: Vec<Value> = notes
        .into_iter()
        .filter(|n| {
            let k = n.get("key").and_then(Value::as_str).unwrap_or("").to_string();
            if seen.contains(&k) {
                false
            } else {
                seen.push(k);
                true
            }
        })
        .collect();
    let out_json: Vec<Value> = outs
        .iter()
        .enumerate()
        .map(|(i, o)| {
            json!({
                "id": o.id, "name": o.name, "kwp": jnum(o.kwp), "modules": o.modules, "tilt": o.tilt, "azimuth": o.azimuth,
                "monthly": o.monthly, "annual": annuals.get(i).cloned().unwrap_or(Value::Null)
            })
        })
        .collect();
    let inputs = json!({
        "sky": mode, "albedo": jnum(albedo), "tAmb": t_amb, "losses": losses.json(),
        "chain": jnum(r3(chain)), "inverterKw": if pac.is_finite() { jnum(pac) } else { Value::Null }
    });
    json!({ "arrays": out_json, "total": total, "inputs": inputs, "notes": notes, "problems": problems })
}
