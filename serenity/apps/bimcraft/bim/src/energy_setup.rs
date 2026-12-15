//! energy-bim-ui.js — the pure setup/command half of the Heating and cooling section (the JavaScript 0.14.0
//! `app/energy-bim-ui.js`): input limits and saved-state validation (`bimcraft.energy`), handing in a weather station's
//! figures (`setEnergyInputs`), the R-value display unit, and the command that runs the landed chain — gatherEnergy →
//! uValues → loads — on the gathered daylight geometry. The egui panel itself is outside cc-bim.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::{BTreeMap, HashMap};

use serde_json::Value as J;

use crate::api::R;
use crate::daylight_ifc::GatherResult;
use crate::draw::writer::W;
use crate::energy::{LoadedRoom, LoadsInputs, SolarRoom, UEntry, loads};
use crate::energy_bim::{UValue, u_values_ifc};
use crate::energy_gather::{GatherEnergyResult, gather_energy};
use crate::js::{num_str, round, str_num};

/// The section's input limits (`LIM` of energy-bim-ui.js).
pub fn limit_of(key: &str) -> Option<(f64, f64)> {
    Some(match key {
        "ti" => (5.0, 35.0),
        "te" => (-50.0, 25.0),
        "tg" => (-10.0, 25.0),
        "ach" => (0.0, 20.0),
        "dd" => (0.0, 15000.0),
        "teSummer" => (10.0, 55.0),
        "tiCool" => (15.0, 35.0),
        "perPerson" => (0.0, 500.0),
        "wPerson" => (0.0, 300.0),
        "wLights" => (0.0, 50.0),
        "wEquip" => (0.0, 200.0),
        _ => return None,
    })
}

pub const KEYS: [&str; 11] = ["ti", "te", "tg", "ach", "dd", "teSummer", "tiCool", "perPerson", "wPerson", "wLights", "wEquip"];

fn set_field(i: &mut LoadsInputs, key: &str, v: f64) {
    match key {
        "ti" => i.ti = v,
        "te" => i.te = v,
        "tg" => i.tg = v,
        "ach" => i.ach = v,
        "dd" => i.dd = v,
        "teSummer" => i.te_summer = v,
        "tiCool" => i.ti_cool = v,
        "perPerson" => i.per_person = v,
        "wPerson" => i.w_person = v,
        "wLights" => i.w_lights = v,
        "wEquip" => i.w_equip = v,
        _ => {}
    }
}

fn num(v: &J) -> f64 {
    match v {
        J::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        J::String(s) => str_num(s),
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

/// The section's saved state: inputs, typed conductivities (`lambdas`) and the weather source words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnergySettings {
    pub inputs: LoadsInputs,
    pub lambdas: BTreeMap<String, f64>,
    pub from: String,
}

/// `load()` of energy-bim-ui.js: a different/broken stored shape falls back to the published defaults; an input outside
/// its limit is the default; a typed lambda is kept only when 0 < λ < 500 and the name is under 120 characters.
pub fn load_settings(saved: Option<&J>) -> EnergySettings {
    let mut out = EnergySettings::default();
    if let Some(o) = saved {
        if let Some(inp) = o.get("inputs")
            && let Some(obj) = inp.as_object()
        {
            for k in KEYS {
                if let Some(v) = obj.get(k) {
                    let x = num(v);
                    if let Some((lo, hi)) = limit_of(k)
                        && x.is_finite()
                        && x >= lo
                        && x <= hi
                    {
                        set_field(&mut out.inputs, k, x);
                    }
                }
            }
        }
        if let Some(obj) = o.get("lambdas").and_then(J::as_object) {
            for (k, v) in obj {
                let x = num(v);
                if x > 0.0 && x < 500.0 && k.chars().count() < 120 {
                    out.lambdas.insert(k.clone(), x);
                }
            }
        }
        if let Some(f) = o.get("from").and_then(J::as_str) {
            out.from = f.chars().take(300).collect();
        }
    }
    out
}

/// `setEnergyInputs(values, from)`: only the keys present, numeric and inside their limits are taken, rounded to one
/// decimal; when any is taken the from-line is replaced (300 characters); returns the keys taken.
pub fn set_energy_inputs(settings: &mut EnergySettings, values: &J, from: &str) -> Vec<&'static str> {
    let mut took: Vec<&'static str> = Vec::new();
    let Some(obj) = values.as_object() else { return took };
    for k in KEYS {
        let Some(v) = obj.get(k) else { continue };
        if v.is_null() {
            continue;
        }
        let Some((lo, hi)) = limit_of(k) else { continue };
        let x = num(v);
        if x.is_finite() && x >= lo && x <= hi {
            set_field(&mut settings.inputs, k, round(x * 10.0) / 10.0);
            took.push(k);
        }
    }
    if !took.is_empty() {
        settings.from = from.chars().take(300).collect();
    }
    took
}

/// R is held in m²K/W; shown in h·ft²·°F/Btu for an inch/foot display. Returns (factor, unit mark).
pub fn r_unit(metric: bool) -> (f64, &'static str) {
    if metric { (1.0, "m²K/W") } else { (crate::energy::R_IP, "h·ft²·°F/Btu") }
}

/// `U.text(r)` — the R working text with three decimals (the i18n mark is the caller's; this returns the number text).
pub fn r_text(r: f64, metric: bool) -> String {
    let (f, _) = r_unit(metric);
    crate::js::to_fixed(r * f, 3)
}

/// `U.thick(m)` — a layer thickness in mm (metric) or inches (imperial), trailing zeros dropped.
pub fn thick_text(m: f64, metric: bool) -> String {
    if metric {
        format!("{} mm", num_str(str_num(&crate::js::to_fixed(m * 1000.0, 1))))
    } else {
        format!("{} in", num_str(str_num(&crate::js::to_fixed(m / 0.0254, 3))))
    }
}

/// The result of the panel's Run command: gathered energy, U-values, the loads and the U map for the Envelope schedule.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnergyComputed {
    pub energy: GatherEnergyResult,
    pub u_values: Vec<UValue>,
    pub u_map: HashMap<String, UEntry>,
    pub rooms: Vec<LoadedRoom>,
}

/// The panel's Run command on the landed engines: `gatherEnergy` over the gathered daylight geometry, the U-values of
/// the bounding ids, then the steady-state `loads` with the typed inputs (and optional solar peaks).
pub fn compute_energy_ifc(
    w: &mut W,
    g: &GatherResult,
    inputs: &LoadsInputs,
    lambdas: &HashMap<String, f64>,
    spacing: f64,
    solar: Option<&[SolarRoom]>,
) -> R<EnergyComputed> {
    let energy = gather_energy(w, g, spacing)?;
    let ids: Vec<f64> = energy.ids.iter().map(|id| *id as f64).collect();
    let u_values = u_values_ifc(w, &ids, lambdas)?;
    let mut u_map: HashMap<String, UEntry> = HashMap::new();
    for v in &u_values {
        let (k, e) = v.to_entry();
        u_map.insert(k, e);
    }
    let e_rooms: Vec<crate::energy::EnergyRoom> = energy.rooms.iter().map(|r| r.to_energy_room()).collect();
    let rooms = loads(&e_rooms, &u_map, inputs, solar);
    Ok(EnergyComputed { energy, u_values, u_map, rooms })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daylight_ifc::gather_rooms_ifc;
    use crate::draw::editor::Editor;
    use crate::wapi::Api;
    use std::sync::Arc;

    #[test]
    fn settings_and_panel_command() {
        assert_eq!(limit_of("ti"), Some((5.0, 35.0)));
        assert_eq!(limit_of("nope"), None);
        let s = load_settings(None);
        assert_eq!(s.inputs, LoadsInputs::default());
        let saved =
            serde_json::json!({"inputs":{"ti":25,"te":-100,"dd":3000,"ach":"1.5"},"lambdas":{"brick":0.8,"bad":900},"from":"A station"});
        let s = load_settings(Some(&saved));
        assert_eq!((s.inputs.ti, s.inputs.dd, s.inputs.ach), (25.0, 3000.0, 1.5));
        assert_eq!(s.inputs.te, LoadsInputs::default().te);
        assert_eq!(s.lambdas.get("brick"), Some(&0.8));
        assert!(!s.lambdas.contains_key("bad"));
        assert_eq!(s.from, "A station");
        let mut s = load_settings(None);
        let took = set_energy_inputs(&mut s, &serde_json::json!({"ti":40,"te":-5,"dd":2500,"teSummer":"35"}), "Weather");
        assert_eq!(took, vec!["te", "dd", "teSummer"]);
        assert_eq!((s.inputs.ti, s.inputs.te, s.inputs.dd, s.inputs.te_summer), (LoadsInputs::default().ti, -5.0, 2500.0, 35.0));
        assert_eq!(s.from, "Weather");
        let took = set_energy_inputs(&mut s, &serde_json::json!({}), "Other");
        assert!(took.is_empty());
        assert_eq!(s.from, "Weather");
        assert_eq!(r_unit(true), (1.0, "m²K/W"));
        assert_eq!(r_unit(false).1, "h·ft²·°F/Btu");
        assert_eq!(r_text(1.0, true), "1.000");
        assert!(r_text(1.0, false).starts_with("5.678"));
        assert_eq!(thick_text(0.1, true), "100 mm");
        assert_eq!(thick_text(0.1, false), "3.937 in");

        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        let g = gather_rooms_ifc(&mut w).unwrap();
        let c = compute_energy_ifc(&mut w, &g, &LoadsInputs::default(), &HashMap::new(), 1.0, None).unwrap();
        assert_eq!(c.energy.rooms.len(), 5);
        assert_eq!(c.rooms.len(), 5);
        assert_eq!(c.u_values.len(), c.energy.ids.len());
        assert!(!c.u_map.is_empty());
        assert!(c.rooms.iter().all(|r| r.volume > 0.0 && r.floor_area > 0.0));
        assert!(c.rooms.iter().any(|r| r.heat.total > 0.0));
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}
