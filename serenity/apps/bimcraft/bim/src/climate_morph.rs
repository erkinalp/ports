//! morph.js — a present-day EPW weather file "morphed" into a future one (0.9 EG.46). DOM-free. The published method:
//! Belcher, Hacker & Powell 2005, "Constructing design weather data for future climates", BSERT 26(1) 49–61; as used
//! by Jentsch et al. 2008/2013 (CCWorldWeatherGen). For each month m of the file:
//!
//!   dry bulb (shift + stretch)  T' = T + ΔTmean_m + α_m · (T − <T>_m),   α_m = (ΔTmax_m − ΔTmin_m) / (<Tmax>_m − <Tmin>_m)
//!       <T>_m = the file's monthly mean, <Tmax>_m / <Tmin>_m = the monthly means of its daily maxima / minima.
//!   relative humidity (shift)   RH' = clamp(RH + ΔRH_m, 0, 100)          in percentage points (CCWorldWeatherGen's shift form)
//!   dew point                   recomputed from T' and RH' (Magnus form, Alduchov & Eskridge 1996: a = 17.625,
//!                               b = 243.04 °C), never above T'
//!   sunshine (stretch, optional) GHI, DNI, DHI × (1 + ΔGHI_m / 100)       only when the pack gives dGhiPct; else unchanged
//!   horizontal infrared         set to 9999 ("missing"), so EnergyPlus works it out again from the new dry bulb and
//!                               dew point (its documented rule)
//!   unchanged, and said so      pressure, wind, cloud cover, snow, the DESIGN CONDITIONS header line (it describes the
//!                               present file)
//!
//!   epwColumns(text)                          → { lines, nl, header, rows: [{ line, month, day, hour, cells }] }
//!   monthlyStats(rows)                         → [12 × { n, mean, meanMax, meanMin }]   from column 7 (dry bulb)
//!   morphEpw(text, deltas, { label })          → { text, stats, alpha: [12], changed, notes }   deltas = pack.futureAt(...).d
//!   dewPoint(T, rh)                            the Magnus dew point (°C)

use std::collections::BTreeMap;

use crate::api::JsErr;
use crate::js::{max, min, num_str, round};

const A: f64 = 17.625;
const B: f64 = 243.04;

/// The Magnus dew point (°C) for temperature `t` and relative humidity `rh` (%).
pub fn dew_point(t: f64, rh: f64) -> f64 {
    let g = (max(1.0, rh) / 100.0).ln() + (A * t) / (B + t);
    (B * g) / (A - g)
}

fn miss(v: f64, big: f64) -> bool {
    !v.is_finite() || v.abs() >= big
}

/// `Number(s)`: a JS numeric conversion (trim; the empty string is 0; anything unparsable is NaN).
fn js_number(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.0;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// One data row of the EPW: its line index, its date and its cells.
#[derive(Debug, Clone, PartialEq)]
pub struct EpwRow {
    pub line: usize,
    pub month: usize,
    pub day: usize,
    pub hour: f64,
    pub cells: Vec<String>,
}

/// `epwColumns`' answer: the lines, the file's newline, the first data line index and the data rows.
#[derive(Debug, Clone, PartialEq)]
pub struct EpwCols {
    pub lines: Vec<String>,
    pub nl: &'static str,
    pub header: usize,
    pub rows: Vec<EpwRow>,
}

fn starts_with_ci(l: &str, p: &str) -> bool {
    l.len() >= p.len() && l[..p.len()].eq_ignore_ascii_case(p)
}

/// `epwColumns(text)`: splits an EPW into its lines and its data rows (throws `epw_not` / `epw_short` as the JS does).
pub fn epw_columns(text: &str) -> Result<EpwCols, JsErr> {
    let nl: &'static str = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = Vec::new();
    for part in text.split('\n') {
        lines.push(part.strip_suffix('\r').unwrap_or(part).to_string());
    }
    let dp = lines.iter().position(|l| starts_with_ci(l, "DATA PERIODS"));
    let has_loc = lines.iter().any(|l| starts_with_ci(l, "LOCATION,"));
    let Some(dp) = dp else { return Err(JsErr("epw_not".into())) };
    if !has_loc {
        return Err(JsErr("epw_not".into()));
    }
    let mut rows: Vec<EpwRow> = Vec::new();
    for i in (dp + 1)..lines.len() {
        let c: Vec<String> = lines[i].split(',').map(|s| s.to_string()).collect();
        if c.len() < 22 {
            continue;
        }
        let month = js_number(&c[1]);
        let day = js_number(&c[2]);
        let hour = js_number(&c[3]);
        if !(month >= 1.0 && month <= 12.0 && day >= 1.0 && day <= 31.0 && hour >= 1.0 && hour <= 24.0) {
            continue;
        }
        rows.push(EpwRow { line: i, month: month as usize, day: day as usize, hour, cells: c });
    }
    if rows.len() < 24 * 28 {
        return Err(JsErr("epw_short".into()));
    }
    Ok(EpwCols { lines, nl, header: dp + 1, rows })
}

/// A month's dry-bulb statistics: the count, the mean and the means of the daily maxima / minima (none when empty).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MonthStat {
    pub n: usize,
    pub mean: Option<f64>,
    pub mean_max: Option<f64>,
    pub mean_min: Option<f64>,
}

/// `monthlyStats(rows)`: the twelve months' dry-bulb statistics from column 7.
pub fn monthly_stats(rows: &[EpwRow]) -> Vec<MonthStat> {
    struct M {
        n: usize,
        sum: f64,
        days: BTreeMap<usize, (f64, f64)>,
    }
    let mut out: Vec<M> = (0..12).map(|_| M { n: 0, sum: 0.0, days: BTreeMap::new() }).collect();
    for r in rows {
        let t = js_number(r.cells.get(6).map(|s| s.as_str()).unwrap_or(""));
        if miss(t, 90.0) {
            continue;
        }
        let Some(m) = out.get_mut(r.month.saturating_sub(1)) else { continue };
        m.n += 1;
        m.sum += t;
        let d = m.days.entry(r.day).or_insert((f64::NEG_INFINITY, f64::INFINITY));
        d.0 = max(d.0, t);
        d.1 = min(d.1, t);
    }
    out.into_iter()
        .map(|m| {
            let ds: Vec<(f64, f64)> = m.days.values().copied().collect();
            MonthStat {
                n: m.n,
                mean: if m.n > 0 { Some(m.sum / m.n as f64) } else { None },
                mean_max: if !ds.is_empty() { Some(ds.iter().map(|d| d.0).sum::<f64>() / ds.len() as f64) } else { None },
                mean_min: if !ds.is_empty() { Some(ds.iter().map(|d| d.1).sum::<f64>() / ds.len() as f64) } else { None },
            }
        })
        .collect()
}

/// `f1(v)`: one decimal, as a string (`(Math.round(v*10)/10).toFixed(1)`).
fn f1(v: f64) -> String {
    let r = round(v * 10.0) / 10.0;
    let r = if r == 0.0 { 0.0 } else { r };
    format!("{r:.1}")
}

/// The monthly deltas a climate-futures pack gives (`futureAt(...).d`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MorphDeltas {
    pub d_t_mean: [f64; 12],
    pub d_t_max: [f64; 12],
    pub d_t_min: [f64; 12],
    pub d_rh: [f64; 12],
    pub d_ghi_pct: Option<[f64; 12]>,
}

/// `morphEpw`'s answer: the future file, the present file's stats, the stretch alphas, the rows changed and the notes.
#[derive(Debug, Clone, PartialEq)]
pub struct MorphOut {
    pub text: String,
    pub stats: Vec<MonthStat>,
    pub alpha: Vec<f64>,
    pub changed: usize,
    pub notes: Vec<&'static str>,
}

/// `morphEpw(text, deltas, { label })`: the file morphed into a future climate, with the COMMENTS 2 line saying so.
pub fn morph_epw(text: &str, d: &MorphDeltas, label: &str) -> Result<MorphOut, JsErr> {
    let EpwCols { mut lines, nl, rows, .. } = epw_columns(text)?;
    let stats = monthly_stats(&rows);
    let mut notes: Vec<&'static str> = Vec::new();
    let mut alpha: Vec<f64> = Vec::with_capacity(12);
    for (m, s) in stats.iter().enumerate() {
        let range = s.mean_max.unwrap_or(0.0) - s.mean_min.unwrap_or(0.0);
        if !(range > 0.5) {
            if s.n > 0 {
                notes.push("norange");
            }
            alpha.push(0.0);
        } else {
            alpha.push((d.d_t_max[m] - d.d_t_min[m]) / range);
        }
    }
    let mut changed = 0usize;
    let sun = d.d_ghi_pct.as_ref().is_some_and(|g| g.iter().any(|v| *v != 0.0 && !v.is_nan()));
    for r in &rows {
        let Some(m) = r.month.checked_sub(1).filter(|m| *m < 12) else { continue };
        let Some(s) = stats.get(m) else { continue };
        let c0 = r.cells.clone();
        let t = js_number(c0.get(6).map(|s| s.as_str()).unwrap_or(""));
        let Some(mean) = s.mean else { continue };
        if miss(t, 90.0) {
            continue;
        }
        let t2 = t + d.d_t_mean[m] + alpha[m] * (t - mean);
        let mut c = c0;
        c[6] = f1(t2);
        let rh = js_number(c.get(8).map(|s| s.as_str()).unwrap_or(""));
        let mut rh2 = rh;
        if !miss(rh, 999.0) {
            let drh = if d.d_rh[m].is_finite() && d.d_rh[m] != 0.0 { d.d_rh[m] } else { 0.0 };
            rh2 = max(0.0, min(100.0, rh + drh));
            c[8] = num_str(round(rh2));
        }
        if !miss(rh2, 999.0) {
            c[7] = f1(min(t2, dew_point(t2, rh2)));
        }
        c[12] = "9999".to_string();
        let ghi = d.d_ghi_pct.as_ref().map(|g| g[m]).filter(|v| *v != 0.0 && !v.is_nan());
        if sun && let Some(pct) = ghi {
            for k in [13usize, 14, 15] {
                let v = js_number(c.get(k).map(|s| s.as_str()).unwrap_or(""));
                if !miss(v, 9999.0) {
                    let val = max(0.0, round(v * (1.0 + pct / 100.0)));
                    c[k] = num_str(val);
                }
            }
        }
        lines[r.line] = c.join(",");
        changed += 1;
    }
    let clean: String =
        label.chars().map(|ch| if ch == '"' || ch == '\r' || ch == '\n' || ch == ',' { ' ' } else { ch }).take(200).collect();
    let note = format!(
        "COMMENTS 2,\"Morphed for {clean} (Belcher et al. 2005 shift and stretch on dry bulb; RH shifted; dew point recalculated; horizontal IR left for EnergyPlus to recalculate; pressure and wind unchanged; DESIGN CONDITIONS describe the original file)\""
    );
    if let Some(ci) = lines.iter().position(|l| starts_with_ci(l, "COMMENTS 2,")) {
        lines[ci] = note;
    }
    let mut uniq: Vec<&'static str> = Vec::new();
    for n in notes {
        if !uniq.contains(&n) {
            uniq.push(n);
        }
    }
    Ok(MorphOut { text: lines.join(nl), stats, alpha, changed, notes: uniq })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * max(1.0, max(a.abs(), b.abs()))
    }

    fn cell(row: &[&str]) -> Vec<String> {
        row.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn climate_morph_as_the_js_oracle() {
        // dew point (Magnus): Node oracle (app/climate/morph.js)
        assert!(close(dew_point(20.0, 50.0), 9.261106630534236));
        assert_eq!(dew_point(0.0, 100.0), 0.0);
        assert!(close(dew_point(30.0, 10.0), -4.945021911726939));

        // case A: two months of 28 days × 24 hours, a LOCATION line, a DESIGN CONDITIONS line, DATA PERIODS, COMMENTS 2
        let mut text = String::from(
            "LOCATION,Test,XX,US,0,0,0,0,0,100\nDESIGN CONDITIONS,1,Heating,0,0,0,0\nDATA PERIODS,1,1,Data,Sunday,1/1,12/31\n",
        );
        for m in 1..=2 {
            for d in 1..=28 {
                for h in 1..=24 {
                    let t = if m == 1 { -5.0 + d as f64 * 0.5 + h as f64 * 0.3 } else { 10.0 + d as f64 * 0.4 + h as f64 * 0.2 };
                    let rh = 60 + (h % 12) * 2;
                    let row = [
                        "2020".to_string(),
                        m.to_string(),
                        d.to_string(),
                        h.to_string(),
                        "60".into(),
                        "60".into(),
                        format!("{t:.1}"),
                        "5.0".into(),
                        rh.to_string(),
                        "101325".into(),
                        "0".into(),
                        "0".into(),
                        "9999".into(),
                        (100 + h).to_string(),
                        (200 + h).to_string(),
                        (80 + h).to_string(),
                        "0".into(),
                        "0".into(),
                        "0".into(),
                        "0".into(),
                        "0".into(),
                        "0".into(),
                    ]
                    .join(",");
                    text.push_str(&row);
                    text.push('\n');
                }
            }
        }
        text.push_str("COMMENTS 2,\"original comment\"");
        let cols = epw_columns(&text).expect("columns");
        assert_eq!((cols.header, cols.rows.len(), cols.nl), (3, 1344, "\n"));
        let st = monthly_stats(&cols.rows);
        assert_eq!(st.len(), 12);
        assert_eq!((st[0].n, st[1].n), (672, 672));
        assert!(close(st[0].mean.unwrap(), 6.0));
        assert!(close(st[0].mean_max.unwrap(), 9.449999999999998));
        assert!(close(st[0].mean_min.unwrap(), 2.5500000000000003));
        assert!(close(st[1].mean.unwrap(), 18.3));
        assert!(close(st[1].mean_max.unwrap(), 20.6));
        assert!(close(st[1].mean_min.unwrap(), 16.0));
        assert_eq!((st[2].n, st[2].mean, st[2].mean_max, st[2].mean_min), (0, None, None, None));
        let deltas =
            MorphDeltas { d_t_mean: [1.5; 12], d_t_max: [3.0; 12], d_t_min: [1.0; 12], d_rh: [-2.0; 12], d_ghi_pct: Some([5.0; 12]) };
        let out = morph_epw(&text, &deltas, "SSP2-4.5 2050, test \"x\"").expect("morph");
        assert!(close(out.alpha[0], 0.28985507246376824));
        assert!(close(out.alpha[1], 0.43478260869565205));
        assert_eq!(&out.alpha[2..], &vec![0.0; 10][..]);
        assert_eq!((out.changed, out.notes.len()), (1344, 0));
        let ol: Vec<&str> = out.text.split('\n').collect();
        assert_eq!(ol[3], "2020,1,1,1,60,60,-5.7,-12.2,60,101325,0,0,9999,106,211,85,0,0,0,0,0,0");
        assert_eq!(ol[13], "2020,1,1,11,60,60,-1.8,-4.8,80,101325,0,0,9999,117,222,96,0,0,0,0,0,0");
        assert_eq!(ol[303], "2020,1,13,13,60,60,6.7,-0.5,60,101325,0,0,9999,119,224,98,0,0,0,0,0,0");
        assert_eq!(
            ol[ol.len() - 1],
            "COMMENTS 2,\"Morphed for SSP2-4.5 2050  test  x  (Belcher et al. 2005 shift and stretch on dry bulb; RH shifted; dew point recalculated; horizontal IR left for EnergyPlus to recalculate; pressure and wind unchanged; DESIGN CONDITIONS describe the original file)\""
        );
        assert!(ol[0].starts_with("LOCATION,Test,XX,US,0,0,0,0,0,100"));
        assert!(ol[2].starts_with("DATA PERIODS,1,1,Data,Sunday,1/1,12/31"));
        // a second morph: no GHI delta, an empty label
        let d2 = MorphDeltas { d_t_mean: [0.5; 12], d_t_max: [0.9; 12], d_t_min: [0.2; 12], d_rh: [0.0; 12], d_ghi_pct: None };
        let out2 = morph_epw(&text, &d2, "").expect("morph 2");
        assert_eq!(out2.changed, 1344);
        assert!(close(out2.alpha[0], 0.10144927536231887));
        let ol2: Vec<&str> = out2.text.split('\n').collect();
        assert_eq!(ol2[3], "2020,1,1,1,60,60,-4.7,-10.9,62,101325,0,0,9999,101,201,81,0,0,0,0,0,0");

        // case B: CRLF file, one month of constant 10.0 °C (no range: alpha 0 and the 'norange' note), one missing-T row
        let mut t2 = String::from("LOCATION,T,XX,US,0,0,0,0,0,100\r\nDATA PERIODS,1,1,Data,Sunday,1/1,1/28\r\n");
        let mut k = 0;
        for d in 1..=28 {
            for h in 1..=24 {
                k += 1;
                let tv = if k == 5 { "99.0" } else { "10.0" };
                let row = [
                    "2020".to_string(),
                    "1".to_string(),
                    d.to_string(),
                    h.to_string(),
                    "60".into(),
                    "60".into(),
                    tv.into(),
                    "5.0".into(),
                    "50".into(),
                    "101325".into(),
                    "0".into(),
                    "0".into(),
                    "9999".into(),
                    "100".into(),
                    "200".into(),
                    "80".into(),
                    "0".into(),
                    "0".into(),
                    "0".into(),
                    "0".into(),
                    "0".into(),
                    "0".into(),
                ]
                .join(",");
                t2.push_str(&row);
                t2.push_str("\r\n");
            }
        }
        t2.push_str("COMMENTS 2,\"c\"");
        let c2 = epw_columns(&t2).expect("columns 2");
        assert_eq!((c2.nl, c2.rows.len()), ("\r\n", 672));
        let s2 = monthly_stats(&c2.rows);
        assert_eq!((s2[0].n, s2[0].mean, s2[0].mean_max, s2[0].mean_min), (671, Some(10.0), Some(10.0), Some(10.0)));
        assert_eq!((s2[1].n, s2[1].mean), (0, None));
        let deltas_b = MorphDeltas { d_t_mean: [1.5; 12], d_t_max: [3.0; 12], d_t_min: [1.0; 12], d_rh: [0.0; 12], d_ghi_pct: None };
        let out3 = morph_epw(&t2, &deltas_b, "L").expect("morph 3");
        assert_eq!(out3.alpha[0], 0.0);
        assert_eq!((out3.changed, out3.notes.clone()), (671, vec!["norange"]));
        let ol3: Vec<&str> = out3.text.split("\r\n").collect();
        assert_eq!(ol3[2], "2020,1,1,1,60,60,11.5,1.4,50,101325,0,0,9999,100,200,80,0,0,0,0,0,0");
        assert_eq!(ol3[6], "2020,1,1,5,60,60,99.0,5.0,50,101325,0,0,9999,100,200,80,0,0,0,0,0,0");
        assert_eq!(ol3[7], "2020,1,1,6,60,60,11.5,1.4,50,101325,0,0,9999,100,200,80,0,0,0,0,0,0");
        assert!(ol3[ol3.len() - 1].starts_with("COMMENTS 2,\"Morphed for L (Belcher et al. 2005"));
        // the two refusals
        let short = format!(
            "LOCATION,x\nDATA PERIODS,1,1,D,S,1/1,12/31\n{}",
            vec!["2020,1,1,1,60,60,10,5,50,101325,0,0,9999,100,200,80,0,0,0,0,0,0"; 10].join("\n")
        );
        assert_eq!(epw_columns(&short).err().map(|e| e.0), Some("epw_short".to_string()));
        let noloc = "DATA PERIODS,1,1,D,S,1/1,12/31\n2020,1,1,1,60,60,10,5,50,101325,0,0,9999,100,200,80,0,0,0,0,0,0";
        assert_eq!(epw_columns(noloc).err().map(|e| e.0), Some("epw_not".to_string()));
        let _ = cell(&["a"]);
    }
}
