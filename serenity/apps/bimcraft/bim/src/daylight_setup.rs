//! daylight-bim-ui.js — the pure setup/command half of the Daylight tab (0.14.0 `app/daylight-bim-ui.js`): saved input
//! validation (`bimcraft.daylight`), the daylight CSV command (heading/inputs/band words from the caller), the window sky
//! profile section (profile → obstruction angle → VSC through the gathered product triangles) and the room detail. The
//! tab's egui/SPA shell is outside cc-bim.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;

use serde_json::Value as J;

use crate::daylight::Reflectance;
use crate::daylight_bim::{DaylightHead, DaylightInputs, GatheredRoom, daylight, daylight_csv};
use crate::daylight_ifc::GatherResult;
use crate::daylight_sky::{BBox as SkyBBox, Profile, SkyProduct, WindowSky, front_tris, obstruction_angle, profile, vsc};
use crate::js::str_num;

/// The six input limits of the Daylight tab (`LIMITS`).
pub fn limit_of(key: &str) -> Option<(f64, f64)> {
    Some(match key {
        "T" => (0.05, 1.0),
        "glazedShare" => (0.05, 1.0),
        "M" => (0.3, 1.0),
        "floor" | "wall" | "ceiling" => (0.0, 0.95),
        _ => return None,
    })
}

/// The tab's stored inputs: transmittance, glazed share, maintenance factor and the three reflectances.
#[derive(Debug, Clone, PartialEq)]
pub struct DaylightSettings {
    pub t: f64,
    pub glazed_share: f64,
    pub m: f64,
    pub floor: f64,
    pub wall: f64,
    pub ceiling: f64,
}

impl Default for DaylightSettings {
    fn default() -> Self {
        let d = DaylightInputs::default();
        DaylightSettings { t: d.t, glazed_share: d.glazed_share, m: d.m, floor: d.refl.floor, wall: d.refl.wall, ceiling: d.refl.ceiling }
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

fn set_field(s: &mut DaylightSettings, key: &str, v: f64) {
    match key {
        "T" => s.t = v,
        "glazedShare" => s.glazed_share = v,
        "M" => s.m = v,
        "floor" => s.floor = v,
        "wall" => s.wall = v,
        _ => s.ceiling = v,
    }
}

/// `loadInputs()`: a stored value outside its limit (or missing) falls back to the default.
pub fn load_daylight_settings(saved: Option<&J>) -> DaylightSettings {
    let mut out = DaylightSettings::default();
    if let Some(o) = saved {
        for key in ["T", "glazedShare", "M", "floor", "wall", "ceiling"] {
            if let Some(v) = o.get(key) {
                let x = num(v);
                if let Some((lo, hi)) = limit_of(key)
                    && x.is_finite()
                    && x >= lo
                    && x <= hi
                {
                    set_field(&mut out, key, x);
                }
            }
        }
    }
    out
}

/// The stored JSON shape (`bimcraft.daylight`).
pub fn settings_json(s: &DaylightSettings) -> J {
    serde_json::json!({ "T": s.t, "glazedShare": s.glazed_share, "M": s.m, "floor": s.floor, "wall": s.wall, "ceiling": s.ceiling })
}

/// `opts()`: the `daylight()` inputs from the settings.
pub fn daylight_inputs(s: &DaylightSettings) -> DaylightInputs {
    DaylightInputs { t: s.t, glazed_share: s.glazed_share, m: s.m, refl: Reflectance { floor: s.floor, wall: s.wall, ceiling: s.ceiling } }
}

/// `opts()` as the CSV's inputs row JSON (`{T, glazedShare, M, refl:{floor,wall,ceiling}}`).
pub fn inputs_json(s: &DaylightSettings) -> String {
    serde_json::json!({
        "T": s.t, "glazedShare": s.glazed_share, "M": s.m,
        "refl": { "floor": s.floor, "wall": s.wall, "ceiling": s.ceiling }
    })
    .to_string()
}

/// The Daylight tab's CSV command: `daylight(gathered, inputs)` then `daylightCsv` with the caller's heading, storey
/// names, inputs JSON and band words.
pub fn daylight_csv_command(
    gathered: &[GatheredRoom],
    settings: &DaylightSettings,
    head: Option<&DaylightHead>,
    storey_name: &dyn Fn(&str) -> String,
    band_name: &dyn Fn(&str) -> String,
) -> String {
    let rooms = daylight(gathered, &daylight_inputs(settings));
    let inputs = inputs_json(settings);
    daylight_csv(&rooms, head, storey_name, &inputs, band_name)
}

/// The sky profile section's result for one window: its profile and the two summary angles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowProfile {
    pub profile: Profile,
    /// obstruction angle (degrees)
    pub alpha: f64,
    /// vertical sky component
    pub vsc: f64,
}

fn sky_products(g: &GatherResult) -> Vec<SkyProduct> {
    g.prods
        .iter()
        .map(|(id, p)| SkyProduct {
            id: crate::js::num_str(*id as f64),
            cls: p.cls.clone(),
            bbox: SkyBBox { lo: p.bbox.lo, hi: p.bbox.hi },
            tris: p.tr.clone(),
        })
        .collect()
}

/// `calculate`'s sky section: for every assigned window, `profile(window, frontTris(prods, window))` → `obstructionAngle`,
/// `vsc`; keyed by the window's express id.
pub fn window_profiles(g: &GatherResult, step: f64) -> BTreeMap<String, WindowProfile> {
    let prods = sky_products(g);
    let mut out: BTreeMap<String, WindowProfile> = BTreeMap::new();
    for r in &g.rooms {
        for w in &r.windows {
            let wid = crate::js::num_str(w.base.id);
            let host = w.host.map(crate::js::num_str).unwrap_or_default();
            let win = WindowSky { origin: w.origin, n: [w.n[0], w.n[1], 0.0], s: [w.s[0], w.s[1], 0.0] };
            let list = front_tris(&prods, &win, &wid, &host);
            let prof = profile(&win, &list, step);
            let alpha = obstruction_angle(&prof);
            let v = vsc(&prof);
            out.insert(wid.clone(), WindowProfile { profile: prof, alpha, vsc: v });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daylight_ifc::gather_rooms_ifc;
    use crate::draw::editor::Editor;
    use crate::draw::writer::W;
    use crate::wapi::Api;
    use std::sync::Arc;

    #[test]
    fn settings_csv_and_sky_profiles() {
        assert_eq!(limit_of("T"), Some((0.05, 1.0)));
        assert_eq!(limit_of("floor"), Some((0.0, 0.95)));
        assert_eq!(limit_of("nope"), None);
        let saved = serde_json::json!({"T":0.8,"glazedShare":2,"M":0.5,"floor":0.1,"ceiling":-1});
        let s = load_daylight_settings(Some(&saved));
        assert_eq!((s.t, s.m, s.floor), (0.8, 0.5, 0.1));
        assert_eq!(s.glazed_share, DaylightSettings::default().glazed_share);
        assert_eq!(s.ceiling, DaylightSettings::default().ceiling);
        let s = DaylightSettings::default();
        let j = settings_json(&s);
        assert_eq!(j.get("T").and_then(J::as_f64), Some(0.7));
        assert_eq!(load_daylight_settings(Some(&j)), s);
        assert!(inputs_json(&s).contains("\"refl\""));
        let g = vec![GatheredRoom {
            id: "r".into(),
            name: "Room".into(),
            long_name: String::new(),
            storey: String::new(),
            a: 10.0,
            areas: crate::daylight::Areas { floor: 10.0, wall: 0.0, ceiling: 0.0, glass: 0.0 },
            windows: vec![crate::daylight_bim::GatheredWindow { id: "w".into(), area: 1.0, theta: 30.0 }],
        }];
        let csv = daylight_csv_command(&g, &s, None, &|_| String::new(), &|b| b.to_string());
        assert!(csv.starts_with('\u{feff}') && csv.contains("Room"));

        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        let gr = gather_rooms_ifc(&mut w).unwrap();
        let profiles = window_profiles(&gr, 10.0);
        let wins: usize = gr.rooms.iter().map(|r| r.windows.len()).sum();
        assert_eq!(profiles.len(), wins);
        assert!(wins > 0);
        for p in profiles.values() {
            assert!((0.0..=100.0001).contains(&p.vsc));
            assert!(p.alpha >= 0.0);
            assert!(!p.profile.phi.is_empty());
        }
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
}
