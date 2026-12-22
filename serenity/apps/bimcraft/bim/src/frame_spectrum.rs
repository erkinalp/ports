//! frame/spectrum-asce7.js (0.9 SU.1056b) — the ASCE 7 design response spectrum: the two-period shape of
//! ASCE 7-16 11.4.6 (ASCE 7-22 11.4.5.2 where no multi-period spectrum exists) and the multi-period spectrum of
//! ASCE 7-22 11.4.5.1 (periods and ordinates as the USGS service returns them, straight lines between the points,
//! the last ordinate held beyond the last period), with the table or plot points. DOM-free, imports nothing
//! (the JavaScript 0.14.0 `app/frame/spectrum-asce7.js`).

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::too_many_arguments)]

use crate::js;

pub const EDITION: &str = "ASCE/SEI 7-16 11.4.6; ASCE/SEI 7-22 11.4.5";

/// The spectrum as `designSpectrum` returns its function: `at(T)` gives Sa(T) in g.
#[derive(Debug, Clone, PartialEq)]
pub struct Spectrum {
    pub sds: f64,
    pub sd1: f64,
    pub tl: f64,
    pub t0: f64,
    pub ts: f64,
    /// "two-period" | "multi-period"
    pub kind: &'static str,
    periods: Vec<f64>,
    ordinates: Vec<f64>,
}

impl Spectrum {
    /// `Sa(T)` in g.
    pub fn at(&self, t: f64) -> f64 {
        if self.kind == "multi-period" {
            if !(t >= 0.0) {
                return f64::NAN;
            }
            let Some(&first_p) = self.periods.first() else { return f64::NAN };
            let Some(&first_o) = self.ordinates.first() else { return f64::NAN };
            if t <= first_p {
                return first_o;
            }
            for k in 1..self.periods.len() {
                let b = self.periods[k];
                if t <= b {
                    let a = self.periods[k - 1];
                    let oa = self.ordinates[k - 1];
                    let ob = self.ordinates[k];
                    return oa + (ob - oa) * (t - a) / (b - a);
                }
            }
            return self.ordinates.last().copied().unwrap_or(f64::NAN);
        }
        if !(t >= 0.0) {
            return f64::NAN;
        }
        if t < self.t0 {
            return self.sds * (0.4 + 0.6 * t / self.t0);
        }
        if t <= self.ts {
            return self.sds;
        }
        if t <= self.tl {
            return self.sd1 / t;
        }
        self.sd1 * self.tl / (t * t)
    }

    /// `spectrumPoints(spectrum, periods)`: `[T, Sa]` at the periods given, else the usual set.
    pub fn points(&self, periods: Option<&[f64]>) -> Vec<[f64; 2]> {
        spectrum_points(self, periods)
    }
}

/// `designSpectrum({ SDS, SD1, TL = 8, periods, ordinates })`: the spectrum, or the refusal's message.
pub fn design_spectrum(sds: f64, sd1: f64, tl: f64, periods: Option<&[f64]>, ordinates: Option<&[f64]>) -> Result<Spectrum, &'static str> {
    if !(sds > 0.0) || !(sd1 >= 0.0) {
        return Err("designSpectrum: SDS must be above 0 and SD1 not negative");
    }
    let t0 = if sd1 > 0.0 { 0.2 * sd1 / sds } else { 0.0 };
    let ts = sd1 / sds;
    let multi = match (periods, ordinates) {
        (Some(p), Some(o)) => {
            p.len() == o.len()
                && p.len() >= 2
                && p.iter().enumerate().all(|(k, &v)| v.is_finite() && o[k].is_finite() && (k == 0 || v > p[k - 1]))
        }
        _ => false,
    };
    Ok(Spectrum {
        sds,
        sd1,
        tl,
        t0,
        ts,
        kind: if multi { "multi-period" } else { "two-period" },
        periods: if multi { periods.unwrap_or(&[]).to_vec() } else { Vec::new() },
        ordinates: if multi { ordinates.unwrap_or(&[]).to_vec() } else { Vec::new() },
    })
}

/// `spectrumPoints(spectrum, periods)`.
pub fn spectrum_points(spectrum: &Spectrum, periods: Option<&[f64]>) -> Vec<[f64; 2]> {
    let list: Vec<f64> = match periods {
        Some(p) => p.to_vec(),
        None => {
            let raw = [0.0, spectrum.t0, spectrum.ts, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, spectrum.tl, spectrum.tl + 2.0];
            let mut uniq: Vec<f64> = Vec::new();
            for v in raw {
                let r = js::round(v * 1e4) / 1e4;
                if !uniq.contains(&r) {
                    uniq.push(r);
                }
            }
            let mut filtered: Vec<f64> = uniq.into_iter().filter(|v| *v >= 0.0).collect();
            filtered.sort_by(|a, b| js::num_cmp(*a, *b));
            filtered
        }
    };
    list.into_iter().map(|t| [t, spectrum.at(t)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value as J, json};

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }
    fn jnum(x: f64) -> J {
        if x.is_nan() || x.is_infinite() {
            J::Null
        } else if x == x.trunc() && x.abs() < 9e15 {
            J::from(x as i64)
        } else {
            serde_json::Number::from_f64(x).map(J::Number).unwrap_or(J::Null)
        }
    }
    fn sa_json(v: Vec<[f64; 2]>) -> J {
        J::Array(v.into_iter().map(|p| J::Array(vec![jnum(p[0]), jnum(p[1])])).collect())
    }

    #[test]
    fn spectrum_matches_the_js_oracle() {
        let o = j(include_str!("frame_spectrum_oracle.json"));
        assert_eq!(EDITION, o["edition"].as_str().unwrap_or(""));
        let sp = design_spectrum(0.55, 0.34, 8.0, None, None).expect("spectrum");
        assert_eq!(
            json!({"T0": jnum(sp.t0), "Ts": jnum(sp.ts), "TL": jnum(sp.tl), "SDS": jnum(sp.sds), "SD1": jnum(sp.sd1), "kind": sp.kind, "atSame": sp.at(1.0) == sp.at(1.0)}),
            o["meta"]
        );
        let tests = [0.0, 0.05, 0.12, 0.2, 0.62, 0.63, 1.0, 2.0, 7.9, 8.0, 9.0, 20.0, -1.0, f64::NAN];
        let labels = ["0", "0.05", "0.12", "0.2", "0.62", "0.63", "1", "2", "7.9", "8", "9", "20", "-1", "NaN"];
        if let Some(rows) = o["sa"].as_array() {
            for (i, row) in rows.iter().enumerate() {
                assert_eq!(row.get(0).and_then(J::as_str), Some(labels[i]));
                let got = sp.at(tests[i]);
                match row.get(1).and_then(J::as_f64) {
                    Some(want) => assert_eq!(got, want, "Sa({})", labels[i]),
                    None => assert!(got.is_nan(), "Sa({}) should be NaN", labels[i]),
                }
            }
        }
        assert_eq!(sa_json(sp.points(None)), o["pointsDefault"]);
        assert_eq!(sa_json(sp.points(Some(&[2.0, 0.0, 1.0, 0.12, -3.0]))), o["pointsGiven"]);
        assert_eq!(sa_json(sp.points(Some(&[1.0, 1.0, 2.0]))), o["pointsDup"]);

        let sp2 = design_spectrum(1.45, 1.13, 12.0, None, None).expect("spectrum");
        assert_eq!(json!({"T0": jnum(sp2.t0), "Ts": jnum(sp2.ts), "TL": jnum(sp2.tl), "kind": sp2.kind}), o["meta2"]);
        let sa2: Vec<[f64; 2]> =
            [0.0, 0.15586206896551725, 0.7793103448275862, 1.0, 2.0, 9.0, 12.0, 13.0].iter().map(|t| [*t, sp2.at(*t)]).collect();
        assert_eq!(sa_json(sa2), o["sa2"]);

        let sp0 = design_spectrum(1.0, 0.0, 8.0, None, None).expect("spectrum");
        assert_eq!(json!({"T0": jnum(sp0.t0), "Ts": jnum(sp0.ts), "TL": jnum(sp0.tl), "kind": sp0.kind}), o["meta0"]);
        let sa0: Vec<[f64; 2]> = [0.0, 0.1, 1.0, 9.0].iter().map(|t| [*t, sp0.at(*t)]).collect();
        assert_eq!(sa_json(sa0), o["sa0"]);
        assert_eq!(sa_json(sp0.points(None)), o["points0"]);

        let mp = design_spectrum(1.0, 0.5, 8.0, Some(&[0.0, 0.5, 1.0, 2.0, 5.0, 10.0]), Some(&[0.5, 1.0, 0.8, 0.5, 0.2, 0.1]))
            .expect("spectrum");
        assert_eq!(json!({"T0": jnum(mp.t0), "Ts": jnum(mp.ts), "TL": jnum(mp.tl), "kind": mp.kind}), o["metaMulti"]);
        let sa_multi: Vec<[f64; 2]> =
            [0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 5.0, 7.5, 10.0, 12.0, 20.0, -1.0].iter().map(|t| [*t, mp.at(*t)]).collect();
        assert_eq!(sa_json(sa_multi), o["saMulti"]);
        assert_eq!(sa_json(mp.points(Some(&[0.0, 0.3, 6.5, 11.0]))), o["pointsMulti"]);

        // multi-period inputs that do not qualify fall back to the two-period shape
        let fallback = |p: Option<&[f64]>, ord: Option<&[f64]>| -> J {
            let s = design_spectrum(1.0, 0.5, 8.0, p, ord).expect("spectrum");
            json!({"kind": s.kind, "at": jnum(s.at(0.5)), "T0": jnum(s.t0)})
        };
        assert_eq!(fallback(None, None), o["multi_notArray"]);
        assert_eq!(fallback(Some(&[0.0, 1.0]), Some(&[1.0])), o["multi_mismatch"]);
        assert_eq!(fallback(Some(&[0.5, 0.5]), Some(&[1.0, 1.0])), o["multi_unsorted"]);
        assert_eq!(fallback(Some(&[0.0, 1.0]), Some(&[1.0, f64::NAN])), o["multi_nan"]);
        assert_eq!(fallback(Some(&[1.0]), Some(&[1.0])), o["multi_onePoint"]);

        let errs = [
            design_spectrum(0.0, 0.5, 8.0, None, None).err(),
            design_spectrum(-1.0, 0.5, 8.0, None, None).err(),
            design_spectrum(1.0, -0.1, 8.0, None, None).err(),
            design_spectrum(1.0, f64::NAN, 8.0, None, None).err(),
            design_spectrum(f64::NAN, f64::NAN, 8.0, None, None).err(),
        ];
        assert_eq!(J::Array(errs.iter().map(|e| jstr_or_null(*e)).collect()), o["errors"]);
    }

    fn jstr_or_null(e: Option<&'static str>) -> J {
        match e {
            Some(s) => J::String(s.to_string()),
            None => J::Null,
        }
    }
}
