//! pv-sun.js — the sun and the light on a tilted plane for solar PV (0.8 EG.15; the JavaScript 0.14.0 `app/pv-sun.js`).
//! No DOM, no model. Sun position is `render/sun.js` (NOAA); the clear sky is `daylight_sky::clear_sky` (Hottel); the rest
//! is the published solar maths (Duffie & Beckman; Erbs et al. 1982; Collares-Pereira & Rabl 1979; Liu & Jordan; ASHRAE IAM).

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use crate::daylight_sky::{GSC, clear_sky, climate_for};
use crate::js::{max, min, round};
use crate::sun::{SunInput, day_of_year, sun_position};

const RAD: f64 = std::f64::consts::PI / 180.0;

/// Klein's representative day of each month.
pub const KLEIN_DAYS: [(i32, f64); 12] =
    [(1, 17.0), (2, 16.0), (3, 16.0), (4, 15.0), (5, 15.0), (6, 11.0), (7, 17.0), (8, 16.0), (9, 15.0), (10, 15.0), (11, 14.0), (12, 10.0)];
pub const DAYS_IN_MONTH: [f64; 12] = [31.0, 28.25, 31.0, 30.0, 31.0, 30.0, 31.0, 31.0, 30.0, 31.0, 30.0, 31.0];

/// A site: latitude and longitude (degrees), the plan's north (default +Y), time zone and elevation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Site {
    pub lat: f64,
    pub lon: f64,
    pub north: Option<[f64; 2]>,
    pub tz: Option<f64>,
    pub elevation: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub north: [f64; 2],
    pub east: [f64; 2],
}

/// The site's compass frame in the model's plan: north (unit, default +Y) and east (to the right of north).
pub fn frame_of(site: &Site) -> Frame {
    let n = site.north.filter(|n| n[0].hypot(n[1]) > 1e-9).unwrap_or([0.0, 1.0]);
    let l = n[0].hypot(n[1]);
    let north = [n[0] / l, n[1] / l];
    Frame { north, east: [north[1], -north[0]] }
}

/// The clock hour at which solar time is `solar_hour`.
pub fn solar_to_clock(site: &Site, month: i32, day: f64, solar_hour: f64, tz: Option<f64>) -> f64 {
    let tz = tz.unwrap_or_else(|| round(site.lon / 15.0));
    let mut clock = solar_hour;
    for _ in 0..2 {
        let s = sun_position(&SunInput { month, day: day as i32, hour: clock, lat: site.lat, lon: site.lon, tz, year: 2026 });
        clock = solar_hour - (s.eqtime + 4.0 * site.lon - 60.0 * tz) / 60.0;
    }
    clock
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunAt {
    pub alt: f64,
    pub az: f64,
    pub dir: [f64; 3],
    pub cos_z: f64,
    pub omega: f64,
    pub decl: f64,
    pub n: i32,
}

/// The sun at solar hour `h` of a day, in the model's axes; None when it is not up.
pub fn sun_at(site: &Site, month: i32, day: f64, solar_hour: f64, tz: Option<f64>, year: i32) -> Option<SunAt> {
    let tz = tz.unwrap_or_else(|| round(site.lon / 15.0));
    let clock = solar_to_clock(site, month, day, solar_hour, Some(tz));
    let s = sun_position(&SunInput { month, day: day as i32, hour: clock, lat: site.lat, lon: site.lon, tz, year });
    if !(s.altitude > 0.0) {
        return None;
    }
    let f = frame_of(site);
    let dir = [f.east[0] * s.dir[0] + f.north[0] * s.dir[1], f.east[1] * s.dir[0] + f.north[1] * s.dir[1], s.dir[2]];
    Some(SunAt {
        alt: s.altitude,
        az: s.azimuth,
        dir,
        cos_z: s.dir[2],
        omega: 15.0 * (solar_hour - 12.0),
        decl: s.declination,
        n: day_of_year(month, day as i32, year),
    })
}

/// Daily extraterrestrial radiation on a horizontal plane, kWh/m²/day (D&B eq. 1.10.3).
pub fn daily_extraterrestrial(lat: f64, n: f64) -> f64 {
    let phi = lat * RAD;
    let dec = 23.45 * (2.0 * std::f64::consts::PI * (284.0 + n) / 365.0).sin() * RAD;
    let ws = (-phi.tan() * dec.tan()).clamp(-1.0, 1.0).acos();
    let gon = GSC * (1.0 + 0.033 * (2.0 * std::f64::consts::PI * n / 365.0).cos());
    24.0 / std::f64::consts::PI * gon / 1000.0 * (phi.cos() * dec.cos() * ws.sin() + ws * phi.sin() * dec.sin())
}

/// Hd/H for a month's mean clearness index kt (Erbs et al. 1982, monthly form).
pub fn monthly_diffuse_fraction(kt: f64, ws_deg: f64) -> f64 {
    if ws_deg <= 81.4 {
        1.391 - 3.56 * kt + 4.189 * kt.powi(2) - 2.137 * kt.powi(3)
    } else {
        1.311 - 3.022 * kt + 3.427 * kt.powi(2) - 1.821 * kt.powi(3)
    }
}

fn cpr(omega_deg: f64, ws_deg: f64) -> (f64, f64) {
    let w = omega_deg * RAD;
    let ws = ws_deg * RAD;
    let den = ws.sin() - ws * ws.cos();
    if !(den > 1e-9) {
        return (0.0, 0.0);
    }
    let a = 0.409 + 0.5016 * (ws - 60.0 * RAD).sin();
    let b = 0.6609 - 0.4767 * (ws - 60.0 * RAD).sin();
    let top = w.cos() - ws.cos();
    if top <= 0.0 {
        return (0.0, 0.0);
    }
    (max(0.0, std::f64::consts::PI / 24.0 * (a + b * w.cos()) * top / den), std::f64::consts::PI / 24.0 * top / den)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hour {
    pub h: i32,
    pub sun: Option<SunAt>,
    pub ghi: f64,
    pub dhi: f64,
    pub dni: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkyNote {
    pub key: &'static str,
    pub month: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkyProblem {
    pub code: &'static str,
    pub month: i32,
    pub value: Option<f64>,
    pub kt: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DayIrradiance {
    pub month: i32,
    pub day: f64,
    pub hours: Vec<Hour>,
    pub ghi_kwh: f64,
    pub notes: Vec<SkyNote>,
    pub problems: Vec<SkyProblem>,
}

/// The sky input of `dayIrradiance`: clear-sky Hottel or typed monthly means.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum SkyInput {
    #[default]
    Clear,
    ClearWith {
        factor: Option<f64>,
        climate: Option<String>,
        altitude_km: Option<f64>,
    },
    Monthly(Vec<f64>),
}

/// The irradiance each hour of a month's representative day (solar-time hours 0…23 at mid-hour), W/m².
pub fn day_irradiance(site: &Site, month: i32, sky: &SkyInput, tz: Option<f64>) -> DayIrradiance {
    let day = KLEIN_DAYS.get((month - 1).clamp(0, 11) as usize).map_or(17.0, |(_, d)| *d);
    let n = day_of_year(month, day as i32, 2026);
    let tz_v = tz.unwrap_or_else(|| round(site.lon / 15.0));
    let mut hours: Vec<Hour> = (0..24)
        .map(|h| Hour { h, sun: sun_at(site, month, day, f64::from(h) + 0.5, Some(tz_v), 2026), ghi: 0.0, dhi: 0.0, dni: 0.0 })
        .collect();
    let mut notes: Vec<SkyNote> = Vec::new();
    let mut problems: Vec<SkyProblem> = Vec::new();
    match sky {
        SkyInput::Monthly(ghi) => {
            let h_val = ghi.get((month - 1).clamp(0, 11) as usize).copied();
            let Some(h) = h_val else {
                problems.push(SkyProblem { code: "sky.range", month, value: None, kt: None });
                return DayIrradiance { month, day, hours, ghi_kwh: 0.0, notes, problems };
            };
            if !(h >= 0.0) || h > 12.0 {
                problems.push(SkyProblem { code: "sky.range", month, value: Some(h), kt: None });
                return DayIrradiance { month, day, hours, ghi_kwh: 0.0, notes, problems };
            }
            let up: Vec<usize> = hours.iter().enumerate().filter(|(_, x)| x.sun.is_some()).map(|(i, _)| i).collect();
            if up.is_empty() || h == 0.0 {
                return DayIrradiance { month, day, hours, ghi_kwh: 0.0, notes, problems };
            }
            let phi = site.lat * RAD;
            let dec = up.first().and_then(|&i| hours.get(i)).and_then(|x| x.sun).map_or(0.0, |s| s.decl) * RAD;
            let ws_deg = (-phi.tan() * dec.tan()).clamp(-1.0, 1.0).acos() / RAD;
            let h0 = daily_extraterrestrial(site.lat, f64::from(n));
            let kt = h / h0;
            if kt > 0.85 {
                problems.push(SkyProblem { code: "sky.kt", month, value: None, kt: Some(round(kt * 100.0) / 100.0) });
            }
            let fd = monthly_diffuse_fraction(min(kt, 0.85), ws_deg).clamp(0.05, 1.0);
            let hd = fd * h;
            let mut parts: Vec<(f64, f64)> = Vec::new();
            let mut st = 0.0;
            let mut sd = 0.0;
            for &i in &up {
                let omega = hours.get(i).and_then(|x| x.sun).map_or(0.0, |s| s.omega);
                let c = cpr(omega, ws_deg);
                st += c.0;
                sd += c.1;
                parts.push(c);
            }
            for (j, &i) in up.iter().enumerate() {
                let (rt, rd) = parts.get(j).copied().unwrap_or((0.0, 0.0));
                let inten = if st > 0.0 { h * rt / st } else { 0.0 };
                let diff = if sd > 0.0 { min(inten, hd * rd / sd) } else { 0.0 };
                if let Some(x) = hours.get_mut(i) {
                    x.ghi = inten * 1000.0;
                    x.dhi = diff * 1000.0;
                    let cos_z = x.sun.map_or(0.0, |s| s.cos_z);
                    x.dni = if cos_z > 0.05 {
                        min((x.ghi - x.dhi) / cos_z, 0.8 * GSC * (1.0 + 0.033 * (2.0 * std::f64::consts::PI * f64::from(n) / 365.0).cos()))
                    } else {
                        0.0
                    };
                }
            }
            notes.push(SkyNote { key: "pv.sky.spread", month: Some(month) });
        }
        other => {
            let (f, climate, altitude_km) = match other {
                SkyInput::ClearWith { factor, climate, altitude_km } => (*factor, climate.clone(), *altitude_km),
                _ => (None, None, None),
            };
            let factor = if f.is_some_and(f64::is_finite) { f.unwrap_or(1.0) } else { 1.0 };
            let cl = climate.unwrap_or_else(|| climate_for(site.lat, f64::from(month)).to_string());
            for x in &mut hours {
                let Some(sun) = x.sun else { continue };
                let alt_km = altitude_km.unwrap_or_else(|| site.elevation.unwrap_or(0.0) / 1000.0);
                let c = clear_sky(f64::from(n), sun.cos_z, alt_km, &cl);
                x.dni = c.gbn * factor;
                x.dhi = c.gdh * factor;
                x.ghi = c.gbh * factor + c.gdh * factor;
            }
            notes.push(SkyNote { key: "pv.note.clear", month: None });
        }
    }
    let ghi_kwh = hours.iter().map(|x| x.ghi).sum::<f64>() / 1000.0;
    DayIrradiance { month, day, hours, ghi_kwh, notes, problems }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Poa {
    pub beam: f64,
    pub beam_iam: f64,
    pub sky: f64,
    pub ground: f64,
    pub total: f64,
    pub total_no_iam: f64,
    pub cos_i: f64,
    pub iam: f64,
}

/// The light on a plane with unit normal `normal` in an hour.
pub fn poa(irr: &Hour, normal: [f64; 3], albedo: f64, b0: f64) -> Poa {
    let Some(s) = irr.sun else {
        return Poa { beam: 0.0, beam_iam: 0.0, sky: 0.0, ground: 0.0, total: 0.0, total_no_iam: 0.0, cos_i: 0.0, iam: 0.0 };
    };
    let cos_i = s.dir[0] * normal[0] + s.dir[1] * normal[1] + s.dir[2] * normal[2];
    let cos_b = normal[2];
    let iam = if cos_i > 0.0 { max(0.0, 1.0 - b0 * (1.0 / cos_i - 1.0)) } else { 0.0 };
    let beam_raw = if cos_i > 0.0 { irr.dni * cos_i } else { 0.0 };
    let sky = irr.dhi * (1.0 + cos_b) / 2.0;
    let ground = irr.ghi * albedo * (1.0 - cos_b) / 2.0;
    Poa {
        beam: beam_raw,
        beam_iam: beam_raw * iam,
        sky,
        ground,
        total: beam_raw * iam + sky + ground,
        total_no_iam: beam_raw + sky + ground,
        cos_i: max(0.0, cos_i),
        iam,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sun_and_irradiance_as_the_js() {
        let site = Site { lat: 40.0, lon: -105.0, north: Some([0.0, 1.0]), tz: Some(-7.0), elevation: None };
        let f = frame_of(&site);
        assert_eq!((f.north, f.east), ([0.0, 1.0], [1.0, 0.0]));
        let s = sun_at(&site, 3, 20.0, 12.0, None, 2026).unwrap();
        assert!((s.alt - 49.54120702811745).abs() < 1e-9);
        assert!((s.az - 179.9999998594784).abs() < 1e-6);
        assert!((s.cos_z - 0.7608728508436549).abs() < 1e-9);
        assert_eq!(s.omega, 0.0);
        assert_eq!(s.n, 79);
        assert!((daily_extraterrestrial(0.0, 80.0) - 10.509173114085394).abs() < 1e-9);
        assert!((monthly_diffuse_fraction(0.5, 70.0) - 0.391125).abs() < 1e-12);
        assert!((monthly_diffuse_fraction(0.5, 90.0) - 0.4291250000000001).abs() < 1e-12);
        let sky = SkyInput::Monthly(vec![2.0, 2.9, 4.0, 5.0, 5.9, 6.5, 6.3, 5.6, 4.5, 3.2, 2.1, 1.7]);
        let day = day_irradiance(&site, 6, &sky, Some(-7.0));
        assert_eq!(day.day, 11.0);
        assert!((day.ghi_kwh - 6.5).abs() < 1e-9);
        assert!(day.problems.is_empty());
        assert_eq!(day.notes.first().map(|n| n.key), Some("pv.sky.spread"));
        let clear = day_irradiance(&site, 6, &SkyInput::Clear, Some(-7.0));
        assert_eq!(clear.day, 11.0);
        assert!((clear.ghi_kwh - 7.595006710805639).abs() < 1e-9);
        assert_eq!(clear.notes.first().map(|n| n.key), Some("pv.note.clear"));
        let h = Hour {
            h: 12,
            sun: Some(SunAt { alt: 90.0, az: 180.0, dir: [0.0, 0.0, 1.0], cos_z: 1.0, omega: 0.0, decl: 0.0, n: 1 }),
            ghi: 700.0,
            dhi: 100.0,
            dni: 800.0,
        };
        let p = poa(&h, [0.0, 0.0, 1.0], 0.2, 0.05);
        assert_eq!(
            (p.beam, p.beam_iam, p.sky, p.ground, p.total, p.total_no_iam, p.cos_i, p.iam),
            (800.0, 800.0, 100.0, 0.0, 900.0, 900.0, 1.0, 1.0)
        );
        let bad = day_irradiance(&site, 6, &SkyInput::Monthly(vec![0.0, 0.0, 0.0, 0.0, 0.0, 20.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), None);
        assert_eq!(bad.problems.first().map(|p| p.code), Some("sky.range"));
        assert_eq!(bad.ghi_kwh, 0.0);
    }
}
