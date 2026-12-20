//! fwi.js — the Canadian Forest Fire Weather Index System, daily (0.9 EG.46). DOM-free, no imports. Written from the
//! published equations: Van Wagner, C.E. 1987, "Development and structure of the Canadian Forest Fire Weather Index
//! System", Forestry Technical Report 35, and Van Wagner & Pickett 1985 (the FORTRAN program and its test day);
//! day-length factors outside 46° N from Lawson & Armitage 2008 (as the cffdrs package uses them).
//!
//!   fwiDay(prev, { T, rh, ws, rain, month, lat })  → { ffmc, dmc, dc, isi, bui, fwi }
//!        T noon °C, rh noon %, ws noon 10 m wind km/h, rain 24 h mm; prev = yesterday's { ffmc, dmc, dc } (START when
//!        none; the caller passes `None`)
//!   fwiSeries(days, lat)                          → [{ ...indices }] one per day, started from START on the first day
//!   START = { ffmc: 85, dmc: 6, dc: 15 }           the standard spring start-up values

use crate::js::{max, min};

/// The standard spring start-up values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FwiStart {
    pub ffmc: f64,
    pub dmc: f64,
    pub dc: f64,
}

pub const START: FwiStart = FwiStart { ffmc: 85.0, dmc: 6.0, dc: 15.0 };

/// Yesterday's three moisture codes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prev {
    pub ffmc: f64,
    pub dmc: f64,
    pub dc: f64,
}

impl From<FwiStart> for Prev {
    fn from(s: FwiStart) -> Prev {
        Prev { ffmc: s.ffmc, dmc: s.dmc, dc: s.dc }
    }
}

impl From<Fwi> for Prev {
    fn from(f: Fwi) -> Prev {
        Prev { ffmc: f.ffmc, dmc: f.dmc, dc: f.dc }
    }
}

/// One day's six indices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fwi {
    pub ffmc: f64,
    pub dmc: f64,
    pub dc: f64,
    pub isi: f64,
    pub bui: f64,
    pub fwi: f64,
}

/// Noon weather: temperature (°C), relative humidity (%), 10 m wind (km/h), 24 h rain (mm), month (1–12) and latitude.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FwiDay {
    pub t: f64,
    pub rh: f64,
    pub ws: f64,
    pub rain: f64,
    pub month: usize,
    pub lat: f64,
}

/// DMC effective day length by month and latitude band.
const EL_N46: [f64; 12] = [6.5, 7.5, 9.0, 12.8, 13.9, 13.9, 12.4, 10.9, 9.4, 8.0, 7.0, 6.0];
const EL_N20: [f64; 12] = [7.9, 8.4, 8.9, 9.5, 9.9, 10.2, 10.1, 9.7, 9.1, 8.6, 8.1, 7.8];
const EL_S20: [f64; 12] = [10.1, 9.6, 9.1, 8.5, 8.1, 7.8, 7.9, 8.3, 8.9, 9.4, 9.9, 10.2];
const EL_S40: [f64; 12] = [11.5, 10.5, 9.2, 7.9, 6.8, 6.2, 6.5, 7.4, 8.7, 10.0, 11.2, 11.8];
const FL_N: [f64; 12] = [-1.6, -1.6, -1.6, 0.9, 3.8, 5.8, 6.4, 5.0, 2.4, 0.4, -1.6, -1.6];
const FL_S: [f64; 12] = [6.4, 5.0, 2.4, 0.4, -1.6, -1.6, -1.6, -1.6, -1.6, 0.9, 3.8, 5.8];

fn at(t: &[f64; 12], m: usize) -> f64 {
    t.get(m.saturating_sub(1)).copied().unwrap_or(f64::NAN)
}

fn day_length(lat: f64, m: usize) -> f64 {
    let table = if lat > 33.0 {
        &EL_N46
    } else if lat > 0.0 {
        &EL_N20
    } else if lat > -30.0 {
        &EL_S20
    } else {
        &EL_S40
    };
    at(table, m)
}

fn day_factor(lat: f64, m: usize) -> f64 {
    if lat > 20.0 {
        at(&FL_N, m)
    } else if lat <= -20.0 {
        at(&FL_S, m)
    } else {
        1.4
    }
}

fn ffmc_calc(f0: f64, t: f64, h: f64, w: f64, ro: f64) -> f64 {
    let mut mo = (147.2 * (101.0 - f0)) / (59.5 + f0);
    if ro > 0.5 {
        let rf = ro - 0.5;
        let mut mr = mo + 42.5 * rf * (-100.0 / (251.0 - mo)).exp() * (1.0 - (-6.93 / rf).exp());
        if mo > 150.0 {
            mr += 0.0015 * (mo - 150.0).powi(2) * rf.sqrt();
        }
        mo = min(mr, 250.0);
    }
    let ed = 0.942 * h.powf(0.679) + 11.0 * ((h - 100.0) / 10.0).exp() + 0.18 * (21.1 - t) * (1.0 - (-0.115 * h).exp());
    let m;
    if mo > ed {
        let ko = 0.424 * (1.0 - (h / 100.0).powf(1.7)) + 0.0694 * w.sqrt() * (1.0 - (h / 100.0).powf(8.0));
        m = ed + (mo - ed) * 10f64.powf(-(ko * 0.581 * (0.0365 * t).exp()));
    } else {
        let ew = 0.618 * h.powf(0.753) + 10.0 * ((h - 100.0) / 10.0).exp() + 0.18 * (21.1 - t) * (1.0 - (-0.115 * h).exp());
        if mo < ew {
            let kl = 0.424 * (1.0 - ((100.0 - h) / 100.0).powf(1.7)) + 0.0694 * w.sqrt() * (1.0 - ((100.0 - h) / 100.0).powf(8.0));
            m = ew - (ew - mo) * 10f64.powf(-(kl * 0.581 * (0.0365 * t).exp()));
        } else {
            m = mo;
        }
    }
    max(0.0, min(101.0, (59.5 * (250.0 - m)) / (147.2 + m)))
}

fn dmc_calc(p0: f64, t: f64, h: f64, ro: f64, mon: usize, lat: f64) -> f64 {
    let t = max(t, -1.1);
    let rk = 1.894 * (t + 1.1) * (100.0 - h) * day_length(lat, mon) * 1e-4;
    let mut pr = p0;
    if ro > 1.5 {
        let re = 0.92 * ro - 1.27;
        let mo = 20.0 + 280.0 / (0.023 * p0).exp();
        let b = if p0 <= 33.0 {
            100.0 / (0.5 + 0.3 * p0)
        } else if p0 <= 65.0 {
            14.0 - 1.3 * p0.ln()
        } else {
            6.2 * p0.ln() - 17.2
        };
        let mr = mo + (1000.0 * re) / (48.77 + b * re);
        pr = 43.43 * (5.6348 - (mr - 20.0).ln());
    }
    max(0.0, max(pr, 0.0) + rk)
}

fn dc_calc(d0: f64, t: f64, ro: f64, mon: usize, lat: f64) -> f64 {
    let t = max(t, -2.8);
    let pe = max(0.0, (0.36 * (t + 2.8) + day_factor(lat, mon)) / 2.0);
    let mut dr = d0;
    if ro > 2.8 {
        let rd = 0.83 * ro - 1.27;
        let qo = 800.0 * (-d0 / 400.0).exp();
        dr = max(0.0, d0 - 400.0 * (1.0 + (3.937 * rd) / qo).ln());
    }
    dr + pe
}

fn isi_calc(ffmc: f64, w: f64) -> f64 {
    let fm = (147.2 * (101.0 - ffmc)) / (59.5 + ffmc);
    let sf = 19.115 * (-0.1386 * fm).exp() * (1.0 + fm.powf(5.31) / 4.93e7);
    sf * (0.05039 * w).exp()
}

fn bui_calc(dmc: f64, dc: f64) -> f64 {
    if dmc == 0.0 && dc == 0.0 {
        return 0.0;
    }
    let b = if dmc <= 0.4 * dc {
        (0.8 * dc * dmc) / (dmc + 0.4 * dc)
    } else {
        dmc - (1.0 - (0.8 * dc) / (dmc + 0.4 * dc)) * (0.92 + (0.0114 * dmc).powf(1.7))
    };
    max(0.0, b)
}

fn fwi_calc(isi: f64, bui: f64) -> f64 {
    let bb = if bui <= 80.0 {
        0.1 * isi * (0.626 * bui.powf(0.809) + 2.0)
    } else {
        0.1 * isi * (1000.0 / (25.0 + 108.64 * (-0.023 * bui).exp()))
    };
    if bb <= 1.0 { bb } else { (2.72 * (0.434 * bb.ln()).powf(0.647)).exp() }
}

/// `fwiDay(prev, { T, rh, ws, rain, month, lat })`: the day's six indices from yesterday's three codes (or START).
pub fn fwi_day(prev: Option<Prev>, o: &FwiDay) -> Fwi {
    let p = prev.unwrap_or_else(|| START.into());
    let h = max(0.0, min(100.0, o.rh));
    let w = max(0.0, o.ws);
    let ro = max(0.0, o.rain);
    let ffmc = ffmc_calc(p.ffmc, o.t, h, w, ro);
    let dmc = dmc_calc(p.dmc, o.t, h, ro, o.month, o.lat);
    let dc = dc_calc(p.dc, o.t, ro, o.month, o.lat);
    let isi = isi_calc(ffmc, w);
    let bui = bui_calc(dmc, dc);
    Fwi { ffmc, dmc, dc, isi, bui, fwi: fwi_calc(isi, bui) }
}

/// `fwiSeries(days, lat)`: one day after another, started from START on the first day; `lat` overrides each day's.
pub fn fwi_series(days: &[FwiDay], lat: f64) -> Vec<Fwi> {
    let mut out: Vec<Fwi> = Vec::new();
    let mut prev: Option<Prev> = None;
    for d in days {
        let f = fwi_day(prev, &FwiDay { lat, ..*d });
        out.push(f);
        prev = Some(f.into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * max(1.0, max(a.abs(), b.abs()))
    }

    fn eq6(got: Fwi, want: [f64; 6], what: &str) {
        let g = [got.ffmc, got.dmc, got.dc, got.isi, got.bui, got.fwi];
        for i in 0..6 {
            assert!(close(g[i], want[i]), "{what}: index {i} got {} want {}", g[i], want[i]);
        }
    }

    #[test]
    fn fwi_as_the_js_oracle() {
        // Node oracle (app/climate/fwi.js on the same inputs). The transcendental functions may differ from V8's
        // fdlibm port in the last ulp, so the numbers are compared to 1e-9 relative.
        assert_eq!((START.ffmc, START.dmc, START.dc), (85.0, 6.0, 15.0));
        let days = [
            FwiDay { t: 17.9, rh: 42.0, ws: 25.0, rain: 0.0, month: 5, lat: 46.0 },
            FwiDay { t: 19.5, rh: 40.0, ws: 30.0, rain: 0.0, month: 5, lat: 46.0 },
            FwiDay { t: 21.0, rh: 35.0, ws: 20.0, rain: 3.0, month: 5, lat: 46.0 },
            FwiDay { t: 16.0, rh: 60.0, ws: 15.0, rain: 12.5, month: 6, lat: 46.0 },
            FwiDay { t: 22.0, rh: 30.0, ws: 35.0, rain: 0.4, month: 7, lat: 46.0 },
            FwiDay { t: 25.0, rh: 25.0, ws: 40.0, rain: 0.0, month: 8, lat: 46.0 },
            FwiDay { t: 12.0, rh: 80.0, ws: 10.0, rain: 25.0, month: 9, lat: 46.0 },
        ];
        let series = fwi_series(&days, 46.0);
        let want: [[f64; 6]; 7] = [
            [87.84815578059604, 8.901191319999999, 20.625999999999998, 11.097312403757893, 8.865507169320002, 10.478170562641784],
            [88.92521396791282, 12.155159079999999, 26.54, 16.662323472320253, 12.090625828810095, 16.484638274815005],
            [81.43678931579001, 12.457487884151556, 30.16587815821498, 3.651977739615371, 12.442236872179878, 4.4488684798616855],
            [54.482153250360426, 7.512763598371193, 17.5751469792319, 0.5664680185332043, 7.481718095475413, 0.2939348051912839],
            [86.85424869354611, 11.310385118371194, 25.239146979231897, 15.938982601273453, 11.256433801354506, 15.463057164417076],
            [92.63663958575623, 15.351565568371194, 32.743146979231895, 46.79936583410846, 15.274570071825718, 37.2864229708634],
            [35.04369160337739, 6.7096979061828685, 3.864, 0.020312189601243584, 6.126278337315204, 0.009572712302917523],
        ];
        for (i, w) in want.iter().enumerate() {
            eq6(series[i], *w, &format!("day {i}"));
        }
        // the first day from no previous day is the START day
        eq6(fwi_day(None, &days[0]), want[0], "first day");

        // other latitudes: the day-length bands (lat > 33, > 0, > −30, else) and the day-factor bands (> 20, <= −20)
        let want_lat: [(f64, [f64; 6]); 6] = [
            (50.0, [73.2962933392932, 5.937979718074972, 12.04276446202285, 1.931153329389001, 5.841027929992268, 0.8902891398445402]),
            (25.0, [73.2962933392932, 5.146704398074972, 12.04276446202285, 1.931153329389001, 5.116004565272005, 0.8390408723255203]),
            (10.0, [73.2962933392932, 5.146704398074972, 12.29276446202285, 1.931153329389001, 5.125531373399178, 0.8397229032096566]),
            (-10.0, [73.2962933392932, 4.906923998074972, 12.29276446202285, 1.931153329389001, 4.912009615156083, 0.8243776128728502]),
            (-25.0, [73.2962933392932, 4.906923998074972, 11.79276446202285, 1.931153329389001, 4.88863191913772, 0.8226898612602409]),
            (-40.0, [73.2962933392932, 4.763055758074971, 11.79276446202285, 1.931153329389001, 4.758562307675517, 0.813271082794485]),
        ];
        for (lat, w) in want_lat {
            let r = fwi_day(Some(START.into()), &FwiDay { t: 20.0, rh: 40.0, ws: 20.0, rain: 6.0, month: 4, lat });
            eq6(r, w, &format!("lat {lat}"));
        }

        // rain thresholds: 0.5 (no FFMC rain), 1.5 (no DMC rain), 2.8 (no DC rain)
        let want_rain: [(f64, [f64; 6]); 8] = [
            (0.0, [87.35488001440382, 8.76560933, 20.644, 8.03833765127851, 8.73755984295316, 7.899289108291434]),
            (0.5, [87.35488001440382, 8.76560933, 20.644, 8.03833765127851, 8.73755984295316, 7.899289108291434]),
            (0.6, [86.85146416068457, 8.76560933, 20.644, 7.4821652939649255, 8.73755984295316, 7.4083808063938665]),
            (1.4, [82.94700822754868, 8.76560933, 20.644, 4.3937267146137415, 8.73755984295316, 4.409872598561245]),
            (1.6, [82.01031494120613, 8.138896818529062, 20.644, 3.9100507172466337, 8.197818730734804, 3.7428786952322612]),
            (2.7, [77.43628670934474, 6.681329839419769, 20.644, 2.465664771035749, 7.386305428171898, 1.8768387138655147]),
            (2.9, [76.73470316394804, 6.544633429545675, 18.32701350904653, 2.3400468638225167, 6.915447458907534, 1.6085577050698507]),
            (100.0, [59.868546616227505, 4.891518546577945, 5.644, 1.1121747799189692, 4.549843367446208, 0.459608640583114]),
        ];
        for (rain, w) in want_rain {
            let r = fwi_day(Some(START.into()), &FwiDay { t: 18.0, rh: 45.0, ws: 20.0, rain, month: 5, lat: 46.0 });
            eq6(r, w, &format!("rain {rain}"));
        }

        // the dry extreme (DMC > 65 for the log branch, BUI > 80 for the exponential branch) and the wet corner, and
        // no rain at all with dmc = dc = 0 on the previous day: BUI 0 then
        eq6(
            fwi_day(
                Some(Prev { ffmc: 95.0, dmc: 300.0, dc: 800.0 }),
                &FwiDay { t: 30.0, rh: 15.0, ws: 30.0, rain: 0.0, month: 7, lat: 46.0 },
            ),
            [96.129094145796, 306.20841836, 809.104, 45.77317421178219, 314.6837487106548, 100.42993261793761],
            "dry",
        );
        eq6(
            fwi_day(Some(Prev { ffmc: 40.0, dmc: 2.0, dc: 5.0 }), &FwiDay { t: 5.0, rh: 95.0, ws: 5.0, rain: 0.0, month: 10, lat: 46.0 }),
            [43.443288963191435, 2.0462136, 6.604, 0.08245668286519654, 2.3060975998533735, 0.026639051048587003],
            "wet",
        );
        eq6(
            fwi_day(Some(Prev { ffmc: 85.0, dmc: 0.0, dc: 0.0 }), &FwiDay { t: 20.0, rh: 40.0, ws: 20.0, rain: 0.0, month: 5, lat: 46.0 }),
            [88.47459315384728, 3.3329475600000005, 6.004, 9.436319746932636, 3.1829050075786447, 6.0777967255015035],
            "bui0",
        );
        // the series' lat overrides the days' own latitude
        let with_lat = fwi_series(&[days[0]], 50.0);
        eq6(
            with_lat[0],
            [87.84815578059604, 8.901191319999999, 20.625999999999998, 11.097312403757893, 8.865507169320002, 10.478170562641784],
            "lat override",
        );
    }
}
