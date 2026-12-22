//! pv-yield.js — the energy a PV array gives in a year (0.8 EG.15). No DOM, no model. Every input is shown in the
//! result and every default is labelled: this is an early-design estimate, not a bankable yield report.
//!
//!   DEFAULT_LOSSES                          { soiling, wiring, mismatch, availability, inverter } — starter values
//!   cellTemperature(tAmb, g, noct) → °C     T_cell = T_amb + (NOCT − 20) / 800 · G    (the NOCT model, Duffie &
//!                                           Beckman §23.3; G in W/m²)
//!   moduleDc(g, tCell, module) → W          P = Wp · G/1000 · (1 + γ (T_cell − 25))   (the module's rating at
//!                                           1000 W/m², 25 °C, linear in temperature)
//!   yieldOf({ arrays, site, sky, tAmb, albedo, losses, inverter, shade, tz }) → result
//!       arrays   [{ id, name, module, modules (count), tilt, azimuth, normal }]
//!       shade    { [arrayId]: frac[12][24] } from pv-shade.js (beam shading), or none
//!       tAmb     a number (°C) or twelve numbers, the daytime air temperature of each month
//!       inverter { pacKw (total AC rating, clips the sum), eta } — optional
//!   Per hour of each month's representative day: plane-of-array light (pv-sun poa, with the incidence-angle
//!   modifier), the beam times (1 − shade), cell temperature, DC power; the losses multiply (soiling, mismatch,
//!   wiring, inverter efficiency, availability); the AC sum is clipped at the inverter rating; a day's energy times
//!   the days in the month. The performance ratio is AC energy ÷ (kWp × the year's unshaded plane-of-array kWh/m²),
//!   IEC 61724 style.

use std::collections::BTreeMap;

use crate::js::{max, min, round};
use crate::pv_sun::{DAYS_IN_MONTH, DayIrradiance, Hour, Site, SkyInput, SkyProblem, SunAt, day_irradiance, poa};

/// The starter loss values, labelled.
pub const DEFAULT_TAMB: f64 = 20.0;
/// `DEFAULT_LOSSES.label`.
pub const DEFAULT_LOSSES_LABEL: &str = "starter values — replace with your project's losses";

#[derive(Debug, Clone, PartialEq)]
pub struct PvLosses {
    pub soiling: f64,
    pub wiring: f64,
    pub mismatch: f64,
    pub availability: f64,
    pub inverter: f64,
    pub label: String,
}

pub fn default_losses() -> PvLosses {
    PvLosses { soiling: 0.02, wiring: 0.02, mismatch: 0.02, availability: 0.01, inverter: 0.97, label: DEFAULT_LOSSES_LABEL.to_string() }
}

/// A caller's partial losses. `inverter_null` is the JS `{ inverter: null }`: the field is present but empty, so the
/// inverter's `eta` (or 0.97) stands in for it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PvLossOverride {
    pub soiling: Option<f64>,
    pub wiring: Option<f64>,
    pub mismatch: Option<f64>,
    pub availability: Option<f64>,
    pub inverter: Option<f64>,
    pub inverter_null: bool,
    pub label: Option<String>,
}

/// One module's rating (Wp at 1000 W/m², 25 °C), temperature coefficient and NOCT.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PvModule {
    pub wp: f64,
    pub gamma_pmax: f64,
    pub noct: f64,
    pub iam_b0: f64,
    pub starter: bool,
}

/// One array: its module, count, tilt/azimuth and the unit normal of its plane.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PvArray {
    pub id: String,
    pub name: String,
    pub module: PvModule,
    pub modules: f64,
    pub tilt: f64,
    pub azimuth: f64,
    pub normal: [f64; 3],
}

/// The inverter: its total AC rating (kW) and efficiency.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PvInverter {
    pub pac_kw: f64,
    pub eta: Option<f64>,
    pub starter: bool,
}

/// `tAmb`: one temperature for the year, or twelve (one per month).
#[derive(Debug, Clone, PartialEq)]
pub enum Tamb {
    Num(f64),
    Months(Vec<f64>),
}

impl Default for Tamb {
    fn default() -> Self {
        Tamb::Num(DEFAULT_TAMB)
    }
}

impl Tamb {
    fn at(&self, m: usize) -> f64 {
        match self {
            Tamb::Num(v) => *v,
            Tamb::Months(v) => v.get(m).copied().unwrap_or(f64::NAN),
        }
    }
    fn sky_mode(&self) -> &'static str {
        "clear"
    }
}

/// `yieldOf`'s options.
#[derive(Debug, Clone, PartialEq)]
pub struct PvYieldOpt {
    pub arrays: Vec<PvArray>,
    pub site: Site,
    pub sky: SkyInput,
    pub t_amb: Tamb,
    pub albedo: f64,
    pub losses: Option<PvLossOverride>,
    pub inverter: Option<PvInverter>,
    pub shade: BTreeMap<String, Vec<Vec<f64>>>,
    pub tz: Option<f64>,
    pub months: Option<Vec<DayIrradiance>>,
}

impl Default for PvYieldOpt {
    fn default() -> Self {
        PvYieldOpt {
            arrays: Vec::new(),
            site: Site { lat: 0.0, lon: 0.0, north: None, tz: None, elevation: None },
            sky: SkyInput::Clear,
            t_amb: Tamb::default(),
            albedo: 0.2,
            losses: None,
            inverter: None,
            shade: BTreeMap::new(),
            tz: None,
            months: None,
        }
    }
}

/// One array's month row: what the plane saw, what shading took, and its DC/AC energy.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PvMonth {
    pub month: u32,
    pub poa_kwh_m2: f64,
    pub shade_loss_pct: f64,
    pub beam_loss_pct: f64,
    pub dc_kwh: f64,
    pub ac_kwh: f64,
}

/// One array's year.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PvAnnual {
    pub poa_kwh_m2: f64,
    pub poa_free_kwh_m2: f64,
    pub dc_kwh: f64,
    pub ac_kwh: f64,
    pub specific_kwh_kwp: f64,
    pub pr: f64,
    pub shade_loss_pct: f64,
    pub beam_loss_pct: f64,
}

/// One array's result.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PvArrayOut {
    pub id: String,
    pub name: String,
    pub kwp: f64,
    pub modules: f64,
    pub tilt: f64,
    pub azimuth: f64,
    pub monthly: Vec<PvMonth>,
    pub annual: PvAnnual,
}

/// A month's AC energy over all arrays.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PvMonthTotal {
    pub month: u32,
    pub ac_kwh: f64,
}

/// The whole plant's year.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PvTotal {
    pub kwp: f64,
    pub dc_kwh: f64,
    pub ac_kwh: f64,
    pub specific_kwh_kwp: f64,
    pub pr: f64,
    pub clipped_kwh: f64,
    pub clipped_pct: f64,
    pub monthly: Vec<PvMonthTotal>,
    pub shade_loss_pct: f64,
}

/// A note on what the estimate assumed: the language key.
#[derive(Debug, Clone, PartialEq)]
pub struct PvNote {
    pub key: &'static str,
}

/// The inputs the result was made from (what the page shows beside the answer).
#[derive(Debug, Clone, PartialEq)]
pub struct PvInputs {
    pub sky: &'static str,
    pub albedo: f64,
    pub t_amb: Tamb,
    pub losses: PvLosses,
    pub chain: f64,
    pub inverter_kw: Option<f64>,
}

/// `yieldOf`'s answer.
#[derive(Debug, Clone, PartialEq)]
pub struct PvYield {
    pub arrays: Vec<PvArrayOut>,
    pub total: PvTotal,
    pub inputs: PvInputs,
    pub notes: Vec<PvNote>,
    pub problems: Vec<SkyProblem>,
}

/// `cellTemperature(tAmb, g, noct)`: the NOCT model.
pub fn cell_temperature(t_amb: f64, g: f64, noct: f64) -> f64 {
    t_amb + (noct - 20.0) / 800.0 * g
}

/// `moduleDc(g, tCell, m)`: the module's DC power at G W/m² and the cell temperature.
pub fn module_dc(g: f64, t_cell: f64, m: &PvModule) -> f64 {
    m.wp * (g / 1000.0) * (1.0 + m.gamma_pmax * (t_cell - 25.0))
}

const fn r1(x: f64) -> f64 {
    // Math.round(x * 10) / 10 (the JS rounding helper; `round` is V8's)
    x
}

/// `skyYear(site, sky, { tz })`: the sun and light of every month once (they do not depend on the array).
pub fn sky_year(site: &Site, sky: &SkyInput, tz: Option<f64>) -> Vec<DayIrradiance> {
    (1..=12).map(|m| day_irradiance(site, m, sky, tz)).collect()
}

/// `sunGridOf(months)`: each month's hours' sun, for anything that wants the sun grid.
pub fn sun_grid_of(months: &[DayIrradiance]) -> Vec<Vec<Option<SunAt>>> {
    months.iter().map(|d| d.hours.iter().map(|x| x.sun).collect()).collect()
}

fn one(x: f64) -> f64 {
    round(x * 10.0) / 10.0
}

fn three(x: f64) -> f64 {
    round(x * 1000.0) / 1000.0
}

fn dedupe_notes(notes: Vec<PvNote>) -> Vec<PvNote> {
    let mut out: Vec<PvNote> = Vec::new();
    for n in notes {
        if !out.iter().any(|x| x.key == n.key) {
            out.push(n);
        }
    }
    out
}

fn hour_at(day: &DayIrradiance, h: i32) -> Option<&Hour> {
    day.hours.iter().find(|x| x.h == h)
}

/// `yieldOf(o)`: the year of energy from the arrays.
pub fn yield_of(o: &PvYieldOpt) -> PvYield {
    let d = default_losses();
    let ov = o.losses.clone().unwrap_or_default();
    let l = PvLosses {
        soiling: ov.soiling.unwrap_or(d.soiling),
        wiring: ov.wiring.unwrap_or(d.wiring),
        mismatch: ov.mismatch.unwrap_or(d.mismatch),
        availability: ov.availability.unwrap_or(d.availability),
        inverter: match (ov.inverter, ov.inverter_null, &o.inverter) {
            (Some(v), _, _) => v,
            (None, true, Some(inv)) => inv.eta.unwrap_or(0.97),
            (None, true, None) => 0.97,
            (None, false, _) => d.inverter,
        },
        label: ov.label.clone().unwrap_or_else(|| d.label.clone()),
    };
    let days = match &o.months {
        Some(m) => m.clone(),
        None => sky_year(&o.site, &o.sky, o.tz),
    };
    let problems: Vec<SkyProblem> = days.iter().flat_map(|d| d.problems.iter().cloned()).collect();
    let chain = (1.0 - l.soiling) * (1.0 - l.mismatch) * (1.0 - l.wiring) * (1.0 - l.availability) * l.inverter;
    let mut hourly: Vec<Vec<Vec<f64>>> = o.arrays.iter().map(|_| days.iter().map(|_| vec![0.0; 24]).collect()).collect();
    struct Raw {
        id: String,
        name: String,
        kwp: f64,
        kwp_raw: f64,
        modules: f64,
        tilt: f64,
        azimuth: f64,
        monthly: Vec<PvMonth>,
        dc_y: f64,
        poa_y: f64,
        poa_free: f64,
        eff_free: f64,
        beam_y: f64,
        beam_lost: f64,
    }
    let mut raws: Vec<Raw> = Vec::new();
    for (ai, a) in o.arrays.iter().enumerate() {
        let n = a.modules;
        let kwp = three(n * a.module.wp / 1000.0);
        let sh: Option<&Vec<Vec<f64>>> = o.shade.get(&a.id);
        let mut mo: Vec<PvMonth> = Vec::new();
        let mut dc_y = 0.0_f64;
        let mut poa_y = 0.0_f64;
        let mut poa_free = 0.0_f64;
        let mut eff_free = 0.0_f64;
        let mut beam_y = 0.0_f64;
        let mut beam_lost = 0.0_f64;
        for (mi, day) in days.iter().enumerate() {
            let t = o.t_amb.at(mi);
            let mut dc_day = 0.0_f64;
            let mut eff_day = 0.0_f64;
            let mut eff_free_day = 0.0_f64;
            let mut irr_day = 0.0_f64;
            let mut beam_day = 0.0_f64;
            let mut lost_day = 0.0_f64;
            for x in &day.hours {
                if x.sun.is_none() {
                    continue;
                }
                let p = poa(x, a.normal, o.albedo, a.module.iam_b0);
                let f = sh.and_then(|m| m.get(mi)).and_then(|h| h.get(x.h as usize)).copied().unwrap_or(0.0);
                let g = if p.beam > 0.0 { p.beam_iam * (1.0 - f) + p.sky + p.ground } else { p.sky + p.ground };
                let tc = cell_temperature(t, g, a.module.noct);
                let w = n * max(0.0, module_dc(g, tc, &a.module));
                dc_day += w / 1000.0;
                if let Some(row) = hourly.get_mut(ai).and_then(|m| m.get_mut(mi)).and_then(|h| h.get_mut(x.h as usize)) {
                    *row = w / 1000.0 * chain;
                }
                eff_day += g / 1000.0;
                eff_free_day += p.total / 1000.0;
                irr_day += p.total_no_iam / 1000.0;
                beam_day += p.beam_iam / 1000.0;
                lost_day += p.beam_iam * f / 1000.0;
            }
            let k = DAYS_IN_MONTH.get(mi).copied().unwrap_or(30.0);
            mo.push(PvMonth {
                month: (mi + 1) as u32,
                poa_kwh_m2: one(irr_day * k),
                shade_loss_pct: one(if eff_free_day > 0.0 { (eff_free_day - eff_day) / eff_free_day * 100.0 } else { 0.0 }),
                beam_loss_pct: one(if beam_day > 0.0 { lost_day / beam_day * 100.0 } else { 0.0 }),
                dc_kwh: one(dc_day * k),
                ac_kwh: 0.0,
            });
            dc_y += dc_day * k;
            poa_y += eff_day * k;
            poa_free += irr_day * k;
            eff_free += eff_free_day * k;
            beam_y += beam_day * k;
            beam_lost += lost_day * k;
        }
        raws.push(Raw {
            id: a.id.clone(),
            name: a.name.clone(),
            kwp,
            kwp_raw: n * a.module.wp / 1000.0,
            modules: n,
            tilt: a.tilt,
            azimuth: a.azimuth,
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
    let pac = match &o.inverter {
        Some(inv) if inv.pac_kw > 0.0 => inv.pac_kw,
        _ => f64::INFINITY,
    };
    let mut clipped_kwh = 0.0_f64;
    let mut unclipped_kwh = 0.0_f64;
    for (mi, _day) in days.iter().enumerate() {
        let k = DAYS_IN_MONTH.get(mi).copied().unwrap_or(30.0);
        let mut scale = [1.0_f64; 24];
        for h in 0..24usize {
            let tot: f64 = (0..o.arrays.len()).map(|ai| hourly[ai][mi][h]).sum();
            if tot > pac {
                scale[h] = pac / tot;
                clipped_kwh += (tot - pac) * k;
            }
            unclipped_kwh += tot * k;
        }
        for ai in 0..o.arrays.len() {
            let sum: f64 = (0..24).map(|h| hourly[ai][mi][h] * scale[h]).sum();
            raws[ai].monthly[mi].ac_kwh = one(sum * k);
        }
    }
    let mut sum_dc = 0.0_f64;
    let mut sum_ac = 0.0_f64;
    let mut sum_kwp = 0.0_f64;
    let mut sum_poa = 0.0_f64;
    let mut arrays: Vec<PvArrayOut> = Vec::new();
    for r in &raws {
        let ac: f64 = r.monthly.iter().map(|m| m.ac_kwh).sum();
        let annual = PvAnnual {
            poa_kwh_m2: one(r.poa_free),
            poa_free_kwh_m2: one(r.poa_free),
            dc_kwh: round(r.dc_y),
            ac_kwh: round(ac),
            specific_kwh_kwp: if r.kwp > 0.0 { round(ac / r.kwp) } else { 0.0 },
            pr: if r.kwp > 0.0 && r.poa_free > 0.0 { three(ac / (r.kwp * r.poa_free)) } else { 0.0 },
            shade_loss_pct: one(if r.eff_free > 0.0 { (r.eff_free - r.poa_y) / r.eff_free * 100.0 } else { 0.0 }),
            beam_loss_pct: one(if r.beam_y > 0.0 { r.beam_lost / r.beam_y * 100.0 } else { 0.0 }),
        };
        sum_dc += r.dc_y;
        sum_ac += ac;
        sum_kwp += r.kwp;
        sum_poa += r.poa_free * r.kwp;
        arrays.push(PvArrayOut {
            id: r.id.clone(),
            name: r.name.clone(),
            kwp: r.kwp,
            modules: r.modules,
            tilt: r.tilt,
            azimuth: r.azimuth,
            monthly: r.monthly.clone(),
            annual,
        });
        let _ = r.kwp_raw;
    }
    let shade_loss_pct = if sum_poa > 0.0 {
        one(arrays.iter().map(|a| a.annual.shade_loss_pct * a.kwp * a.annual.poa_free_kwh_m2).sum::<f64>() / sum_poa)
    } else {
        0.0
    };
    let total = PvTotal {
        kwp: three(sum_kwp),
        dc_kwh: round(sum_dc),
        ac_kwh: round(sum_ac),
        specific_kwh_kwp: if sum_kwp > 0.0 { round(sum_ac / sum_kwp) } else { 0.0 },
        pr: if sum_poa > 0.0 { three(sum_ac / sum_poa) } else { 0.0 },
        clipped_kwh: round(clipped_kwh),
        clipped_pct: if unclipped_kwh > 0.0 { one(clipped_kwh / unclipped_kwh * 100.0) } else { 0.0 },
        monthly: days
            .iter()
            .enumerate()
            .map(|(mi, _)| PvMonthTotal { month: (mi + 1) as u32, ac_kwh: one(arrays.iter().map(|a| a.monthly[mi].ac_kwh).sum::<f64>()) })
            .collect(),
        shade_loss_pct,
    };
    let monthly_mode = matches!(o.sky, SkyInput::Monthly(_));
    let mut notes: Vec<PvNote> = vec![
        PvNote { key: if monthly_mode { "pv.note.diffuse" } else { "pv.note.clear" } },
        PvNote { key: "pv.note.linear" },
        PvNote { key: "pv.note.temp" },
    ];
    if monthly_mode {
        notes.insert(0, PvNote { key: "pv.note.diffuse" });
    }
    let starter = o.arrays.iter().any(|a| a.module.starter)
        || ov.label.as_deref() == Some(DEFAULT_LOSSES_LABEL)
        || o.inverter.as_ref().is_some_and(|i| i.starter);
    if starter {
        notes.push(PvNote { key: "pv.note.starter" });
    }
    let inputs = PvInputs {
        sky: if monthly_mode { "monthly" } else { "clear" },
        albedo: o.albedo,
        t_amb: o.t_amb.clone(),
        losses: l,
        chain: three(chain),
        inverter_kw: if pac.is_finite() { Some(pac) } else { None },
    };
    PvYield { arrays, total, inputs, notes: dedupe_notes(notes), problems }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pv_sun::Site;
    use std::collections::BTreeMap;

    fn site() -> Site {
        Site { lat: 40.0, lon: -105.0, north: Some([0.0, 1.0]), tz: Some(-7.0), elevation: None }
    }

    fn module(starter: bool) -> PvModule {
        PvModule { wp: 450.0, gamma_pmax: -0.0034, noct: 45.0, iam_b0: 0.05, starter }
    }

    fn array(id: &str, name: &str, module: PvModule, modules: f64, tilt: f64, azimuth: f64, normal: [f64; 3]) -> PvArray {
        PvArray { id: id.to_string(), name: name.to_string(), module, modules, tilt, azimuth, normal }
    }

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * max(1.0, max(a.abs(), b.abs()))
    }

    #[test]
    fn pv_yield_as_the_js_oracle() {
        // the helpers
        assert_eq!(cell_temperature(20.0, 800.0, 45.0), 45.0);
        let m = module(false);
        assert!(approx(module_dc(900.0, 40.0, &m), 384.345), "{}", module_dc(900.0, 40.0, &m));
        assert_eq!(DEFAULT_TAMB, 20.0);
        let d = default_losses();
        assert_eq!((d.soiling, d.wiring, d.mismatch, d.availability, d.inverter), (0.02, 0.02, 0.02, 0.01, 0.97));
        assert_eq!(d.label, DEFAULT_LOSSES_LABEL);

        // case 1: one south array, clear sky, twelve monthly temperatures, the starter losses given explicitly.
        // Node oracle (app/pv-yield.js yieldOf on the same input):
        let south = [0.0, -0.5, 0.8660254037844386];
        let a1 = array("A1", "South roof", m.clone(), 20.0, 30.0, 180.0, south);
        let mut opt = PvYieldOpt {
            arrays: vec![a1.clone()],
            site: site(),
            sky: SkyInput::Clear,
            t_amb: Tamb::Months(vec![3.0, 5.0, 9.0, 14.0, 19.0, 24.0, 27.0, 26.0, 21.0, 15.0, 9.0, 4.0]),
            albedo: 0.2,
            losses: Some(PvLossOverride { label: Some(DEFAULT_LOSSES_LABEL.to_string()), ..PvLossOverride::default() }),
            inverter: None,
            shade: BTreeMap::new(),
            tz: Some(-7.0),
            months: None,
        };
        let r = yield_of(&opt);
        let o = &r.arrays[0];
        assert_eq!((o.id.as_str(), o.name.as_str(), o.kwp, o.modules, o.tilt, o.azimuth), ("A1", "South roof", 9.0, 20.0, 30.0, 180.0));
        assert_eq!(o.monthly.len(), 12);
        // month rows: [month, poaKwhM2, shadeLossPct, beamLossPct, dcKwh, acKwh]
        let want1: [(u32, f64, f64, f64, f64, f64); 12] = [
            (1, 121.6, 0.0, 0.0, 1096.5, 991.0),
            (2, 141.2, 0.0, 0.0, 1255.8, 1135.0),
            (3, 190.4, 0.0, 0.0, 1655.2, 1496.0),
            (4, 202.9, 0.0, 0.0, 1728.3, 1562.1),
            (5, 220.2, 0.0, 0.0, 1841.1, 1664.0),
            (6, 214.6, 0.0, 0.0, 1761.7, 1592.3),
            (7, 220.4, 0.0, 0.0, 1790.6, 1618.4),
            (8, 214.1, 0.0, 0.0, 1746.9, 1578.9),
            (9, 190.0, 0.0, 0.0, 1584.2, 1431.8),
            (10, 169.8, 0.0, 0.0, 1450.8, 1311.3),
            (11, 128.6, 0.0, 0.0, 1134.0, 1025.0),
            (12, 112.7, 0.0, 0.0, 1015.1, 917.5),
        ];
        for (i, w) in want1.iter().enumerate() {
            let x = &o.monthly[i];
            assert_eq!((x.month, x.poa_kwh_m2, x.shade_loss_pct, x.beam_loss_pct, x.dc_kwh, x.ac_kwh), *w, "month {i}");
        }
        assert_eq!(
            (
                o.annual.poa_kwh_m2,
                o.annual.poa_free_kwh_m2,
                o.annual.dc_kwh,
                o.annual.ac_kwh,
                o.annual.specific_kwh_kwp,
                o.annual.pr,
                o.annual.shade_loss_pct,
                o.annual.beam_loss_pct
            ),
            (2126.6, 2126.6, 18060.0, 16323.0, 1814.0, 0.853, 0.0, 0.0)
        );
        assert_eq!(
            (
                r.total.kwp,
                r.total.dc_kwh,
                r.total.ac_kwh,
                r.total.specific_kwh_kwp,
                r.total.pr,
                r.total.clipped_kwh,
                r.total.clipped_pct,
                r.total.shade_loss_pct
            ),
            (9.0, 18060.0, 16323.0, 1814.0, 0.853, 0.0, 0.0, 0.0)
        );
        let want_months: [(u32, f64); 12] = [
            (1, 991.0),
            (2, 1135.0),
            (3, 1496.0),
            (4, 1562.1),
            (5, 1664.0),
            (6, 1592.3),
            (7, 1618.4),
            (8, 1578.9),
            (9, 1431.8),
            (10, 1311.3),
            (11, 1025.0),
            (12, 917.5),
        ];
        assert_eq!(r.total.monthly.iter().map(|x| (x.month, x.ac_kwh)).collect::<Vec<_>>(), want_months.to_vec());
        assert_eq!((r.inputs.sky, r.inputs.albedo, r.inputs.chain, r.inputs.inverter_kw), ("clear", 0.2, 0.904, None));
        assert_eq!(r.inputs.t_amb, Tamb::Months(vec![3.0, 5.0, 9.0, 14.0, 19.0, 24.0, 27.0, 26.0, 21.0, 15.0, 9.0, 4.0]));
        assert_eq!(
            r.notes.iter().map(|n| n.key).collect::<Vec<_>>(),
            vec!["pv.note.clear", "pv.note.linear", "pv.note.temp", "pv.note.starter"]
        );
        assert!(r.problems.is_empty());

        // case 2: monthly sky (4.5 kWh/m²/day every month), a shaded array, a starter module and a starter inverter
        // (5 kW clips the sum), default tAmb 20
        let shade: Vec<Vec<f64>> = (0..12).map(|_| (0..24).map(|h| if (9..=11).contains(&h) { 0.4 } else { 0.0 }).collect()).collect();
        opt = PvYieldOpt {
            arrays: vec![array("A1", "South roof", module(true), 20.0, 30.0, 180.0, south)],
            sky: SkyInput::Monthly(vec![4.5; 12]),
            t_amb: Tamb::default(),
            shade: BTreeMap::from([("A1".to_string(), shade.clone())]),
            inverter: Some(PvInverter { pac_kw: 5.0, eta: Some(0.96), starter: true }),
            losses: None,
            ..opt
        };
        let r2 = yield_of(&opt);
        let o2 = &r2.arrays[0];
        assert_eq!(
            (
                o2.annual.poa_kwh_m2,
                o2.annual.dc_kwh,
                o2.annual.ac_kwh,
                o2.annual.specific_kwh_kwp,
                o2.annual.pr,
                o2.annual.shade_loss_pct,
                o2.annual.beam_loss_pct
            ),
            (2012.6, 15079.0, 12846.0, 1427.0, 0.709, 11.6, 15.8)
        );
        assert_eq!(
            o2.monthly[0],
            PvMonth { month: 1, poa_kwh_m2: 208.3, shade_loss_pct: 15.6, beam_loss_pct: 16.6, dc_kwh: 1455.7, ac_kwh: 1148.5 }
        );
        assert_eq!(
            o2.monthly[5],
            PvMonth { month: 6, poa_kwh_m2: 127.4, shade_loss_pct: 6.6, beam_loss_pct: 15.1, dc_kwh: 1037.2, ac_kwh: 937.5 }
        );
        assert_eq!(
            (
                r2.total.kwp,
                r2.total.dc_kwh,
                r2.total.ac_kwh,
                r2.total.specific_kwh_kwp,
                r2.total.pr,
                r2.total.clipped_kwh,
                r2.total.clipped_pct,
                r2.total.shade_loss_pct
            ),
            (9.0, 15079.0, 12846.0, 1427.0, 0.709, 783.0, 5.7, 11.6)
        );
        assert_eq!((r2.inputs.sky, r2.inputs.inverter_kw, r2.inputs.chain), ("monthly", Some(5.0), 0.904));
        assert_eq!(r2.inputs.t_amb, Tamb::Num(20.0));
        assert_eq!(
            r2.notes.iter().map(|n| n.key).collect::<Vec<_>>(),
            vec!["pv.note.diffuse", "pv.note.linear", "pv.note.temp", "pv.note.starter"]
        );
        // the typed 4.5 kWh/m²/day is above the sun for these months: the sky says so
        assert_eq!(r2.problems.iter().map(|p| (p.code, p.month)).collect::<Vec<_>>(), vec![("sky.kt", 1), ("sky.kt", 11), ("sky.kt", 12)]);

        // case 3: two arrays (the second unshaded, a west plane), a scalar tAmb 15, a partial losses override (wiring
        // 0.05 → chain 0.876)
        opt = PvYieldOpt {
            arrays: vec![
                array("A1", "South roof", m.clone(), 20.0, 30.0, 180.0, south),
                array("A2", "West", m, 10.0, 20.0, 270.0, [-0.98, 0.0, 0.2]),
            ],
            sky: SkyInput::Clear,
            t_amb: Tamb::Num(15.0),
            shade: BTreeMap::from([("A1".to_string(), shade)]),
            losses: Some(PvLossOverride { wiring: Some(0.05), ..PvLossOverride::default() }),
            inverter: None,
            ..opt
        };
        let r3 = yield_of(&opt);
        assert_eq!(
            (
                r3.total.kwp,
                r3.total.dc_kwh,
                r3.total.ac_kwh,
                r3.total.specific_kwh_kwp,
                r3.total.pr,
                r3.total.clipped_kwh,
                r3.total.clipped_pct,
                r3.total.shade_loss_pct
            ),
            (13.5, 21041.0, 18436.0, 1366.0, 0.754, 0.0, 0.0, 10.3)
        );
        let a0 = &r3.arrays[0];
        assert_eq!(
            (
                a0.kwp,
                a0.monthly[0].ac_kwh,
                a0.annual.poa_kwh_m2,
                a0.annual.dc_kwh,
                a0.annual.ac_kwh,
                a0.annual.specific_kwh_kwp,
                a0.annual.pr,
                a0.annual.shade_loss_pct,
                a0.annual.beam_loss_pct
            ),
            (9.0, 795.0, 2126.6, 15921.0, 13949.0, 1550.0, 0.729, 13.1, 15.8)
        );
        let a1 = &r3.arrays[1];
        assert_eq!(
            (
                a1.kwp,
                a1.annual.poa_kwh_m2,
                a1.annual.dc_kwh,
                a1.annual.ac_kwh,
                a1.annual.specific_kwh_kwp,
                a1.annual.pr,
                a1.annual.shade_loss_pct,
                a1.annual.beam_loss_pct
            ),
            (4.5, 1182.7, 5121.0, 4487.0, 997.0, 0.843, 0.0, 0.0)
        );
        assert_eq!((r3.inputs.chain, r3.inputs.t_amb.clone(), r3.inputs.losses.wiring), (0.876, Tamb::Num(15.0), 0.05));
        assert_eq!(
            r3.total.monthly.iter().map(|x| x.ac_kwh).collect::<Vec<_>>(),
            vec![1003.4, 1175.3, 1624.5, 1785.2, 1966.8, 1932.5, 1979.2, 1898.0, 1640.0, 1438.1, 1063.4, 929.1]
        );

        // the sky year and its sun grid: twelve months, 24 hours each
        let months = sky_year(&site(), &SkyInput::Clear, Some(-7.0));
        assert_eq!(months.len(), 12);
        assert!(months.iter().all(|d| d.hours.len() == 24));
        let grid = sun_grid_of(&months);
        assert_eq!(grid.len(), 12);
        assert!(grid[5].len() == 24 && grid[5][12].is_some());
        let _ = hour_at(&months[0], 0);
        let _ = (r1(0.0), min(1.0, 2.0));
    }
}
