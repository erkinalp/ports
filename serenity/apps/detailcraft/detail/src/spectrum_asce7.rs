//! frame/spectrum-asce7.js — the ASCE 7 design response spectrum (0.9 SU.1056b). DOM-free, imports nothing.

use crate::js::{round, truthy};
use serde_json::Value;

pub const EDITION: &str = "ASCE/SEI 7-16 11.4.6; ASCE/SEI 7-22 11.4.5";

/// The spectrum (the JS function with its fields).
#[derive(Clone, Debug)]
pub struct Spectrum {
    pub t0: f64,
    pub ts: f64,
    pub tl: f64,
    pub sds: f64,
    pub sd1: f64,
    pub kind: &'static str,
    periods: Vec<f64>,
    ordinates: Vec<f64>,
    multi: bool,
}
impl Spectrum {
    /// `spectrum(T)`: Sa(T) in g (NaN for a negative period).
    pub fn at(&self, t: f64) -> f64 {
        if !(t >= 0.0) {
            return f64::NAN;
        }
        if self.multi {
            let p0 = self.periods.first().copied().unwrap_or(0.0);
            if t <= p0 {
                return self.ordinates.first().copied().unwrap_or(f64::NAN);
            }
            for k in 1..self.periods.len() {
                let pk = self.periods.get(k).copied().unwrap_or(p0);
                if t <= pk {
                    let a = self.periods.get(k - 1).copied().unwrap_or(p0);
                    let oa = self.ordinates.get(k - 1).copied().unwrap_or(f64::NAN);
                    let ob = self.ordinates.get(k).copied().unwrap_or(f64::NAN);
                    return oa + (ob - oa) * (t - a) / (pk - a);
                }
            }
            self.ordinates.last().copied().unwrap_or(f64::NAN)
        } else if t < self.t0 {
            self.sds * (0.4 + 0.6 * t / self.t0)
        } else if t <= self.ts {
            self.sds
        } else if t <= self.tl {
            self.sd1 / t
        } else {
            self.sd1 * self.tl / (t * t)
        }
    }
    /// The properties as JSON (the fields the JS function carries).
    pub fn fields(&self) -> Value {
        let mut o = serde_json::Map::new();
        o.insert("T0".into(), Value::from(self.t0));
        o.insert("Ts".into(), Value::from(self.ts));
        o.insert("TL".into(), Value::from(self.tl));
        o.insert("SDS".into(), Value::from(self.sds));
        o.insert("SD1".into(), Value::from(self.sd1));
        o.insert("kind".into(), Value::from(self.kind));
        Value::Object(o)
    }
}
/// `designSpectrum({ SDS, SD1, TL, periods?, ordinates? })`.
pub fn design_spectrum(p: &Value) -> Result<Spectrum, String> {
    let sds = p.get("SDS").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let sd1 = p.get("SD1").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let tl = p.get("TL").and_then(Value::as_f64).unwrap_or(8.0);
    if !(sds > 0.0) || !(sd1 >= 0.0) {
        return Err("designSpectrum: SDS must be above 0 and SD1 not negative".into());
    }
    let t0 = if sd1 > 0.0 { 0.2 * sd1 / sds } else { 0.0 };
    let ts = sd1 / sds;
    let periods_in = p.get("periods").and_then(Value::as_array);
    let ords_in = p.get("ordinates").and_then(Value::as_array);
    let mut periods: Vec<f64> = Vec::new();
    let mut ordinates: Vec<f64> = Vec::new();
    let mut multi = false;
    if let (Some(ps), Some(os)) = (periods_in, ords_in)
        && ps.len() == os.len()
        && ps.len() >= 2
    {
        let mut ok = true;
        for k in 0..ps.len() {
            let pk = ps.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let ok_ = os.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
            if !pk.is_finite() || !ok_.is_finite() {
                ok = false;
                break;
            }
            if k > 0 {
                let prev = ps.get(k - 1).and_then(Value::as_f64).unwrap_or(f64::NAN);
                if !(pk > prev) {
                    ok = false;
                    break;
                }
            }
            periods.push(pk);
            ordinates.push(ok_);
        }
        if ok {
            multi = true;
        } else {
            periods.clear();
            ordinates.clear();
        }
    }
    Ok(Spectrum { t0, ts, tl, sds, sd1, kind: if multi { "multi-period" } else { "two-period" }, periods, ordinates, multi })
}
/// `spectrumPoints(spectrum, periods?)`.
pub fn spectrum_points(sp: &Spectrum, periods: Option<&[f64]>) -> Vec<[f64; 2]> {
    let list: Vec<f64> = match periods {
        Some(ps) => ps.iter().copied().filter(|v| *v >= 0.0).collect(),
        None => {
            let raw = [0.0, sp.t0, sp.ts, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, sp.tl, sp.tl + 2.0];
            let mut u: Vec<f64> = Vec::new();
            for v in raw {
                let r = round(v * 1e4) / 1e4;
                if !u.contains(&r) {
                    u.push(r);
                }
            }
            u.retain(|v| *v >= 0.0);
            u.sort_by(|a, b| a.total_cmp(b));
            u
        }
    };
    let _ = truthy(Some(&Value::Bool(true)));
    list.into_iter().map(|t| [t, sp.at(t)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn design_spectrum_values() {
        let sp = design_spectrum(&json!({ "SDS": 0.55, "SD1": 0.34, "TL": 8 })).expect("spectrum");
        assert!((sp.t0 - 0.12).abs() < 0.004);
        assert!((sp.ts - 0.62).abs() < 0.003);
        for (t, sa) in [(0.0, 0.22), (1.0, 0.34), (2.0, 0.17), (8.0, 0.04), (0.75, 0.45), (1.5, 0.23), (4.0, 0.09), (10.0, 0.03)] {
            assert!((sp.at(t) - sa).abs() < 0.005, "T={t} got {} expect {sa}", sp.at(t));
        }
        assert!((sp.at(sp.t0) - 0.55).abs() < 1e-12);
        assert!((sp.at(sp.ts) - 0.55).abs() < 1e-12);
        assert!((sp.at(5.0) - 0.34 / 5.0).abs() < 1e-12);
        assert!((sp.at(9.0) - 0.34 * 8.0 / 81.0).abs() < 1e-12);
        let mp =
            design_spectrum(&json!({ "SDS": 1, "SD1": 0.5, "periods": [0, 0.2, 1, 10], "ordinates": [0.4, 1, 0.5, 0.05] })).expect("multi");
        assert_eq!(mp.kind, "multi-period");
        assert!((mp.at(0.1) - 0.7).abs() < 1e-12);
        assert_eq!(mp.at(20.0), 0.05);
        assert!((mp.at(1.0) - 0.5).abs() < 1e-12);
        let pts = spectrum_points(&sp, None);
        assert!(pts.len() >= 8);
        assert_eq!(pts.first().copied(), Some([0.0, sp.at(0.0)]));
        assert!(sp.fields().get("T0").is_some());
        assert!(design_spectrum(&json!({ "SDS": 0, "SD1": 1 })).is_err());
    }
}
