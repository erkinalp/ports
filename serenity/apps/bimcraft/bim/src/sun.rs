//! render/sun.js — where the sun is, for shadows and solar PV (the JavaScript 0.14.0 `app/render/sun.js`). No DOM.
//! Source: NOAA Global Monitoring Laboratory, "General Solar Position Calculations" (Spencer's Fourier series for the
//! equation of time and declination, true solar time, zenith and azimuth). Model north is +Y, east is +X.

#![allow(clippy::arithmetic_side_effects)]

const RAD: f64 = std::f64::consts::PI / 180.0;
const CUM: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];

/// `dayOfYear(month, day, year)`
pub fn day_of_year(month: i32, day: i32, year: i32) -> i32 {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let idx = usize::try_from((month - 1).clamp(0, 11)).unwrap_or(0);
    CUM.get(idx).copied().unwrap_or(0) + day + if leap && month > 2 { 1 } else { 0 }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunInput {
    pub month: i32,
    pub day: i32,
    pub hour: f64,
    pub lat: f64,
    pub lon: f64,
    pub tz: f64,
    pub year: i32,
}

impl Default for SunInput {
    fn default() -> Self {
        SunInput { month: 6, day: 21, hour: 12.0, lat: 40.0, lon: -105.0, tz: -7.0, year: 2026 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunPos {
    pub altitude: f64,
    pub azimuth: f64,
    pub declination: f64,
    pub eqtime: f64,
    pub dir: [f64; 3],
    pub up: bool,
}

/// `sunPosition({ month, day, hour, lat, lon, tz, year })`
pub fn sun_position(i: &SunInput) -> SunPos {
    let leap = (i.year % 4 == 0 && i.year % 100 != 0) || i.year % 400 == 0;
    let n = day_of_year(i.month, i.day, i.year);
    let g = (2.0 * std::f64::consts::PI / if leap { 366.0 } else { 365.0 }) * (f64::from(n - 1) + (i.hour - 12.0) / 24.0);
    let eqtime = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    let offset = eqtime + 4.0 * i.lon - 60.0 * i.tz;
    let tst = i.hour * 60.0 + offset;
    let ha = (tst / 4.0 - 180.0) * RAD;
    let phi = i.lat * RAD;
    let cos_z = phi.sin() * decl.sin() + phi.cos() * decl.cos() * ha.cos();
    let zen = cos_z.clamp(-1.0, 1.0).acos();
    let altitude = 90.0 - zen / RAD;
    let az = ha.sin().atan2(ha.cos() * phi.sin() - decl.tan() * phi.cos()) / RAD + 180.0;
    let azimuth = ((az % 360.0) + 360.0) % 360.0;
    let (alt, a) = (altitude * RAD, azimuth * RAD);
    SunPos {
        altitude,
        azimuth,
        declination: decl / RAD,
        eqtime,
        dir: [a.sin() * alt.cos(), a.cos() * alt.cos(), alt.sin()],
        up: altitude > 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sun_position_matches_noaa_cases() {
        assert_eq!(day_of_year(3, 20, 2026), 79);
        assert_eq!(day_of_year(3, 20, 2024), 80);
        let s = sun_position(&SunInput { month: 3, day: 20, hour: 12.0, lat: 40.0, lon: -105.0, tz: -7.0, year: 2026 });
        assert!((s.altitude - 49.49607764247608).abs() < 1e-9);
        assert!((s.azimuth - 176.8567365930105).abs() < 1e-9);
        assert!((s.declination + 0.4610330930446514).abs() < 1e-9);
        assert!((s.eqtime + 8.164094798830481).abs() < 1e-9);
        assert!((s.dir[0] - 0.03561389718419833).abs() < 1e-9);
        assert!((s.dir[1] + 0.6485229631718182).abs() < 1e-9);
        assert!((s.dir[2] - 0.760361503869178).abs() < 1e-9);
        assert!(s.up);
    }
}
