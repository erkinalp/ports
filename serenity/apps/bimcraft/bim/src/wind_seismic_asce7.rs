//! frame/wind-asce7.js and frame/seismic-asce7.js (the JavaScript 0.14.0 modules): wind loads on an enclosed rigid
//! building (ASCE 7-10 / 7-16 directional procedure, storey forces) and the seismic design values before the ELF
//! (Fa/Fv tables, SMS/SM1/SDS/SD1, the common systems' R/Omega0/Cd, USGS lookup URL/parse). An aid until an engineer
//! reviews it; not a code check. The printed constants are converted with the exact foot/mph/psf definitions.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::BTreeMap;

use serde_json::Value as J;

use crate::frame_asce7::{FloorCase, FloorCaseOpts, FrameModel, floor_case};

pub const EDITIONS: [&str; 2] = ["7-16", "7-10"];
pub const SEISMIC_EDITIONS: [&str; 2] = ["7-16", "7-22"];
pub const FT: f64 = 0.3048;
pub const MPH: f64 = 0.44704;
pub const PSF: f64 = 4.4482216152605 / (FT * FT);
pub const KD_BUILDING: f64 = 0.85;
pub const G_RIGID: f64 = 0.85;
pub const MIN_WALL_PSF: f64 = 16.0;
pub const CP_WINDWARD: f64 = 0.8;
pub const CP_SIDE: f64 = -0.7;
pub const CP_LEEWARD: f64 = -0.5;

/// Exposure α and zg (ft).
pub fn exposure(key: &str) -> Option<(f64, f64)> {
    Some(match key {
        "B" => (7.0, 1200.0),
        "C" => (9.5, 900.0),
        "D" => (11.5, 700.0),
        _ => return None,
    })
}

/// Enclosure internal pressure coefficient GCpi.
pub fn enclosure(key: &str) -> f64 {
    match key {
        "partial" => 0.55,
        "open" => 0.0,
        _ => 0.18,
    }
}

/// `kz(z_mm, exposure)`: below 15 ft the 15 ft value.
pub fn kz(z_mm: f64, exposure_key: &str) -> Result<f64, String> {
    let Some((alpha, zg)) = exposure(exposure_key) else { return Err(format!("exposure {exposure_key}")) };
    let zft = (z_mm / 1000.0 / FT).max(15.0);
    Ok(2.01 * (zft / zg).powf(2.0 / alpha))
}

/// `ke(ze_m)`: the 7-16 elevation factor.
pub fn ke(ze_m: f64) -> f64 {
    (-0.0000362 * (ze_m / FT)).exp()
}

/// `kzt(K1, K2, K3)`.
pub fn kzt(k1: f64, k2: f64, k3: f64) -> f64 {
    (1.0 + k1 * k2 * k3).powi(2)
}

/// `velocityPressure(...)` in Pa (z mm, V m/s).
pub fn velocity_pressure(v_mps: f64, exposure_key: &str, z_mm: f64, kzt_v: f64, kd: f64, ke_v: f64, edition: &str) -> Result<f64, String> {
    let mph = v_mps / MPH;
    let kz_v = kz(z_mm, exposure_key)?;
    let ke_use = if edition == "7-10" { 1.0 } else { ke_v };
    Ok(0.00256 * kz_v * kzt_v * kd * ke_use * mph * mph * PSF)
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindFloor {
    pub id: String,
    pub z: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindStoriesOpts {
    pub v: f64,
    pub exposure: String,
    pub edition: String,
    pub kzt: f64,
    pub kd: f64,
    pub ke: f64,
    pub g: f64,
    pub enclosure: String,
    pub base: f64,
    pub h: Option<f64>,
    pub b: f64,
    pub l: f64,
    pub cp_lee: Option<f64>,
    pub floors: Vec<WindFloor>,
}

impl WindStoriesOpts {
    pub fn new(v: f64, b: f64, l: f64) -> WindStoriesOpts {
        WindStoriesOpts {
            v,
            exposure: "C".into(),
            edition: "7-16".into(),
            kzt: 1.0,
            kd: KD_BUILDING,
            ke: 1.0,
            g: G_RIGID,
            enclosure: "enclosed".into(),
            base: 0.0,
            h: None,
            b,
            l,
            cp_lee: None,
            floors: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindWarning {
    pub code: &'static str,
    pub lb: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindRow {
    pub id: String,
    pub z: f64,
    pub band: [f64; 2],
    pub qz: f64,
    pub p_wind: f64,
    pub p_lee: f64,
    pub p_side: f64,
    pub f: f64,
    pub minimum: bool,
    pub p_in_plus: f64,
    pub p_in_minus: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindStories {
    pub qh: f64,
    pub cpl: f64,
    pub gcpi: f64,
    pub rows: Vec<WindRow>,
    pub total: f64,
    pub warnings: Vec<WindWarning>,
    pub h: f64,
    pub lb: f64,
}

/// `windStories(p)`: storey wind forces (N) by the directional procedure, lowest floor first.
pub fn wind_stories(p: &WindStoriesOpts) -> Result<WindStories, String> {
    let mut warnings: Vec<WindWarning> = Vec::new();
    let mut floors = p.floors.clone();
    floors.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal));
    if floors.is_empty() {
        return Ok(WindStories {
            qh: 0.0,
            cpl: CP_LEEWARD,
            gcpi: enclosure(&p.enclosure),
            rows: Vec::new(),
            total: 0.0,
            warnings: vec![WindWarning { code: "no-floors", lb: None }],
            h: p.base + 1.0,
            lb: 0.0,
        });
    }
    let top = floors.last().map(|f| f.z).unwrap_or(0.0);
    let h = p.h.unwrap_or(top).max(p.base + 1.0);
    let q = |z: f64| velocity_pressure(p.v, &p.exposure, z, p.kzt, p.kd, p.ke, &p.edition);
    let qh = q(h)?;
    let lb = p.l / p.b;
    let typed = p.cp_lee.is_some();
    let cpl = p.cp_lee.unwrap_or(CP_LEEWARD);
    if !typed && lb > 1.0 {
        warnings.push(WindWarning { code: "leeward-cp", lb: Some(lb) });
    }
    if p.g != G_RIGID {
        warnings.push(WindWarning { code: "gust-changed", lb: None });
    }
    let min_pa = MIN_WALL_PSF * PSF;
    let mut rows: Vec<WindRow> = Vec::new();
    for (i, f) in floors.iter().enumerate() {
        let lo = if i == 0 { (p.base + f.z) / 2.0 } else { (floors[i - 1].z + f.z) / 2.0 };
        let hi_raw = if i == floors.len() - 1 { h } else { (f.z + floors[i + 1].z) / 2.0 };
        let hi = hi_raw.min(h);
        let band = (hi - lo).max(0.0);
        let n = ((band / 250.0).ceil()).max(8.0);
        let n = n as usize;
        let mut wind = 0.0;
        for k in 0..n {
            let zc = lo + (k as f64 + 0.5) * band / n as f64;
            wind += q(zc)? * p.g * CP_WINDWARD * (band / n as f64);
        }
        let lee = qh * p.g * cpl.abs() * band;
        let mut f_force = (wind + lee) * p.b / 1e6;
        let f_min = min_pa * band * p.b / 1e6;
        let mut minimum = false;
        if f_force < f_min {
            f_force = f_min;
            minimum = true;
        }
        rows.push(WindRow {
            id: f.id.clone(),
            z: f.z,
            band: [lo, hi],
            qz: q(f.z)?,
            p_wind: q(f.z)? * p.g * CP_WINDWARD,
            p_lee: qh * p.g * cpl,
            p_side: qh * p.g * CP_SIDE,
            f: f_force,
            minimum,
            p_in_plus: 0.0,
            p_in_minus: 0.0,
        });
    }
    let gcpi = enclosure(&p.enclosure);
    for r in &mut rows {
        r.p_in_plus = r.p_wind - qh * gcpi;
        r.p_in_minus = r.p_wind + qh * gcpi;
    }
    if rows.iter().any(|r| r.minimum) {
        warnings.push(WindWarning { code: "minimum", lb: None });
    }
    if h < top - 1.0 {
        warnings.push(WindWarning { code: "roof-below-top", lb: None });
    }
    let total = rows.iter().map(|r| r.f).sum();
    Ok(WindStories { qh, cpl, gcpi, rows, total, warnings, h, lb })
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindCaseOpts {
    pub id: String,
    pub name: String,
    pub dir: String,
    pub sign: f64,
    pub forces: BTreeMap<String, f64>,
    pub ecc: f64,
    pub torsion: f64,
}

/// `windCase(model, { id, name, dir, sign, forces, ecc, torsion })`: a floor load case with signed forces.
pub fn wind_case(model: &FrameModel, o: &WindCaseOpts) -> FloorCase {
    let forces: BTreeMap<String, f64> = o.forces.iter().map(|(k, v)| (k.clone(), o.sign * v)).collect();
    floor_case(
        model,
        &FloorCaseOpts {
            id: o.id.clone(),
            name: o.name.clone(),
            kind: "wind".into(),
            dir: o.dir.clone(),
            forces,
            ecc: o.ecc,
            sign: o.torsion,
        },
    )
}

// ---------------------------------------------------------------------------------------------------- seismic

pub const SS_COLS: [f64; 6] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5];
pub const S1_COLS: [f64; 6] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6];
pub const FA_A: [f64; 6] = [0.8, 0.8, 0.8, 0.8, 0.8, 0.8];
pub const FA_B: [f64; 6] = [0.9, 0.9, 0.9, 0.9, 0.9, 0.9];
pub const FA_C: [f64; 6] = [1.3, 1.3, 1.2, 1.2, 1.2, 1.2];
pub const FA_D: [f64; 6] = [1.6, 1.4, 1.2, 1.1, 1.0, 1.0];
pub const FV_A: [f64; 6] = [0.8, 0.8, 0.8, 0.8, 0.8, 0.8];
pub const FV_B: [f64; 6] = [0.8, 0.8, 0.8, 0.8, 0.8, 0.8];
pub const FV_C: [f64; 6] = [1.5, 1.5, 1.5, 1.5, 1.5, 1.4];
pub const FV_D: [f64; 6] = [2.4, 2.2, 2.0, 1.9, 1.8, 1.7];
pub const SITE_CLASSES: [&str; 4] = ["A", "B", "C", "D"];

fn row_of<'a>(site_class: &str, fa: bool) -> Option<&'a [f64; 6]> {
    Some(match (site_class, fa) {
        ("A", true) => &FA_A,
        ("B", true) => &FA_B,
        ("C", true) => &FA_C,
        ("D", true) => &FA_D,
        ("A", false) => &FV_A,
        ("B", false) => &FV_B,
        ("C", false) => &FV_C,
        ("D", false) => &FV_D,
        _ => return None,
    })
}

fn lerp(cols: &[f64; 6], row: &[f64; 6], x: f64) -> f64 {
    if x <= cols[0] {
        return row[0];
    }
    if x >= cols[5] {
        return row[5];
    }
    for k in 1..6 {
        if x <= cols[k] {
            return row[k - 1] + (row[k] - row[k - 1]) * (x - cols[k - 1]) / (cols[k] - cols[k - 1]);
        }
    }
    row[5]
}

/// `faOf(Ss, siteClass)`.
pub fn fa_of(ss: f64, site_class: &str) -> Result<f64, String> {
    let Some(r) = row_of(site_class, true) else { return Err(format!("site class {site_class}")) };
    Ok(lerp(&SS_COLS, r, ss))
}

/// `fvOf(S1, siteClass)`.
pub fn fv_of(s1: f64, site_class: &str) -> Result<f64, String> {
    let Some(r) = row_of(site_class, false) else { return Err(format!("site class {site_class}")) };
    Ok(lerp(&S1_COLS, r, s1))
}

pub const IE_II: f64 = 1.0;
pub const IE_IV: f64 = 1.5;

/// `IE` / importance factor: II 1.0, IV 1.5; I and III use Ie (1.0).
pub fn importance_factor(risk: &str) -> f64 {
    match risk {
        "IV" => IE_IV,
        "II" | "I" | "III" => IE_II,
        _ => IE_II,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DesignWarning {
    pub code: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DesignValues {
    pub error: Option<&'static str>,
    pub fa: Option<f64>,
    pub fv: Option<f64>,
    pub sms: Option<f64>,
    pub sm1: Option<f64>,
    pub sds: Option<f64>,
    pub sd1: Option<f64>,
    pub warnings: Vec<DesignWarning>,
}

/// `designValues(p)`: `edition` "7-22" takes SMS/SM1; otherwise Ss/S1/siteClass (default D), with the site-class D S1 ≥ 0.2
/// site-specific refusal unless `d1exception` raises SM1 by 50%.
pub fn design_values(
    edition: &str,
    ss: Option<f64>,
    s1: Option<f64>,
    site_class: &str,
    sms_in: Option<f64>,
    sm1_in: Option<f64>,
    d1exception: bool,
) -> DesignValues {
    if edition == "7-22" {
        let sms = sms_in.unwrap_or(f64::NAN);
        let sm1 = sm1_in.unwrap_or(f64::NAN);
        if !(sms > 0.0) || !(sm1 >= 0.0) {
            return DesignValues { error: Some("values"), ..DesignValues::default() };
        }
        return DesignValues {
            sms: Some(sms),
            sm1: Some(sm1),
            sds: Some(2.0 / 3.0 * sms),
            sd1: Some(2.0 / 3.0 * sm1),
            ..DesignValues::default()
        };
    }
    if !SITE_CLASSES.contains(&site_class) {
        return DesignValues { error: Some("site-class"), ..DesignValues::default() };
    }
    let ss = ss.unwrap_or(f64::NAN);
    let s1 = s1.unwrap_or(f64::NAN);
    if !(ss >= 0.0) || !(s1 >= 0.0) {
        return DesignValues { error: Some("values"), ..DesignValues::default() };
    }
    let Ok(fa) = fa_of(ss, site_class) else { return DesignValues { error: Some("site-class"), ..DesignValues::default() } };
    let Ok(fv) = fv_of(s1, site_class) else { return DesignValues { error: Some("site-class"), ..DesignValues::default() } };
    let sms = fa * ss;
    let mut sm1 = fv * s1;
    let mut warnings: Vec<DesignWarning> = Vec::new();
    if site_class == "D" && s1 >= 0.2 {
        if !d1exception {
            return DesignValues { error: Some("site-specific"), fa: Some(fa), fv: Some(fv), sms: Some(sms), ..DesignValues::default() };
        }
        sm1 *= 1.5;
        warnings.push(DesignWarning { code: "d-exception" });
    }
    DesignValues {
        fa: Some(fa),
        fv: Some(fv),
        sms: Some(sms),
        sm1: Some(sm1),
        sds: Some(2.0 / 3.0 * sms),
        sd1: Some(2.0 / 3.0 * sm1),
        warnings,
        ..DesignValues::default()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeismicSystem {
    pub id: &'static str,
    pub label: &'static str,
    pub period: &'static str,
    pub r: f64,
    pub omega0: f64,
    pub cd: f64,
    pub edition: &'static str,
}

/// The Table 12.2-1 systems with two pages for R, Ω0, Cd (loads-asce7.js keeps `period` for Ct).
pub fn systems() -> [SeismicSystem; 7] {
    [
        SeismicSystem {
            id: "steel-smf",
            label: "Steel special moment frame",
            period: "steel-mf",
            r: 8.0,
            omega0: 3.0,
            cd: 5.5,
            edition: "7-16",
        },
        SeismicSystem {
            id: "steel-omf",
            label: "Steel ordinary moment frame",
            period: "steel-mf",
            r: 3.5,
            omega0: 3.0,
            cd: 3.0,
            edition: "7-16",
        },
        SeismicSystem {
            id: "steel-scbf",
            label: "Steel special concentrically braced frame (building frame)",
            period: "other",
            r: 6.0,
            omega0: 2.0,
            cd: 5.0,
            edition: "7-16",
        },
        SeismicSystem {
            id: "steel-ocbf",
            label: "Steel ordinary concentrically braced frame",
            period: "other",
            r: 3.25,
            omega0: 2.0,
            cd: 3.25,
            edition: "7-16",
        },
        SeismicSystem {
            id: "steel-nd",
            label: "Steel systems not specifically detailed for seismic",
            period: "other",
            r: 3.0,
            omega0: 3.0,
            cd: 3.0,
            edition: "7-16",
        },
        SeismicSystem {
            id: "rc-smf",
            label: "Reinforced concrete special moment frame",
            period: "concrete-mf",
            r: 8.0,
            omega0: 3.0,
            cd: 5.5,
            edition: "7-16",
        },
        SeismicSystem {
            id: "rc-coupled-walls",
            label: "Ductile coupled reinforced concrete walls",
            period: "other",
            r: 8.0,
            omega0: 2.5,
            cd: 8.0,
            edition: "7-22",
        },
    ]
}

pub fn system_by_id(id: &str) -> Option<SeismicSystem> {
    systems().into_iter().find(|s| s.id == id)
}

fn q_enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// `usgsUrl(...)`: the USGS design-maps GET address (parameter order as URLSearchParams inserts them).
pub fn usgs_url(edition: &str, latitude: f64, longitude: f64, risk_category: &str, site_class: &str, title: &str) -> String {
    let path = if edition == "7-22" { "22" } else { "16" };
    format!(
        "https://earthquake.usgs.gov/ws/building-codes/asce7-{path}/calculate?latitude={}&longitude={}&riskCategory={}&siteClass={}&title={}",
        q_enc(&latitude.to_string()),
        q_enc(&longitude.to_string()),
        q_enc(risk_category),
        q_enc(site_class),
        q_enc(title)
    )
}

fn numv(v: Option<&J>) -> Option<f64> {
    v.and_then(J::as_f64).filter(|x| x.is_finite())
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UsgsValues {
    pub ss: Option<f64>,
    pub s1: Option<f64>,
    pub sms: Option<f64>,
    pub sm1: Option<f64>,
    pub sds: Option<f64>,
    pub sd1: Option<f64>,
    pub tl: Option<f64>,
    pub periods: Option<Vec<f64>>,
    pub ordinates: Option<Vec<f64>>,
}

/// `parseUsgs(json)`: the service's `{ response: { data } }` values, or Err("usgs") when missing/not numbers.
pub fn parse_usgs(json: &J) -> Result<UsgsValues, &'static str> {
    let Some(d) = json.get("response").and_then(|r| r.get("data")).filter(|d| d.is_object()) else { return Err("usgs") };
    let out = UsgsValues {
        ss: numv(d.get("ss")),
        s1: numv(d.get("s1")),
        sms: numv(d.get("sms")),
        sm1: numv(d.get("sm1")),
        sds: numv(d.get("sds")),
        sd1: numv(d.get("sd1")),
        tl: numv(d.get("tl")),
        periods: None,
        ordinates: None,
    };
    if out.ss.is_none() || out.s1.is_none() {
        return Err("usgs");
    }
    let mut out = out;
    if let Some(mp) = d.get("multiPeriodDesignSpectrum") {
        let p = mp.get("periods").and_then(J::as_array);
        let o = mp.get("ordinates").and_then(J::as_array);
        if let (Some(p), Some(o)) = (p, o)
            && p.len() == o.len()
            && !p.is_empty()
            && p.iter().all(|v| v.as_f64().is_some_and(f64::is_finite))
            && o.iter().all(|v| v.as_f64().is_some_and(f64::is_finite))
        {
            out.periods = Some(p.iter().filter_map(J::as_f64).collect());
            out.ordinates = Some(o.iter().filter_map(J::as_f64).collect());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{a} vs {b}");
    }

    #[test]
    fn wind_and_seismic_values() {
        close(kz(5000.0, "C").unwrap(), 0.8650282179175907);
        close(kz(3000.0, "B").unwrap(), 0.5747196698076604);
        close(kz(12000.0, "D").unwrap(), 1.218474995755936);
        assert!(kz(1000.0, "Z").is_err());
        close(ke(10.0), 0.9988130409518173);
        close(kzt(0.5, 0.4, 0.6), 1.2544000000000002);
        close(velocity_pressure(45.0, "C", 10000.0, 1.0, 0.85, 1.0, "7-16").unwrap(), 1056.702296279562);
        close(velocity_pressure(45.0, "C", 10000.0, 1.0, 0.85, 0.8, "7-10").unwrap(), 1056.702296279562);

        let mut o = WindStoriesOpts::new(45.0, 15000.0, 30000.0);
        o.floors = vec![WindFloor { id: "L1".into(), z: 3000.0 }, WindFloor { id: "L2".into(), z: 6000.0 }];
        o.h = Some(6000.0);
        let w = wind_stories(&o).unwrap();
        close(w.qh, 948.9594418584983);
        close(w.cpl, -0.5);
        close(w.gcpi, 0.18);
        close(w.lb, 2.0);
        close(w.h, 6000.0);
        assert_eq!(w.rows.len(), 2);
        close(w.rows[0].band[0], 1500.0);
        close(w.rows[0].band[1], 4500.0);
        close(w.rows[0].qz, 896.1816894427986);
        close(w.rows[0].p_wind, 609.4035488211031);
        close(w.rows[0].p_lee, -403.3077627898618);
        close(w.rows[0].p_side, -564.6308679058064);
        close(w.rows[0].f, 45572.00902249342);
        assert!(!w.rows[0].minimum);
        close(w.rows[0].p_in_plus, 438.5908492865734);
        close(w.rows[0].p_in_minus, 780.2162483556327);
        close(w.rows[1].f, 23183.13465682551);
        close(w.total, 68755.14367931892);
        assert!(w.warnings.iter().any(|x| x.code == "leeward-cp" && x.lb == Some(2.0)));
        let empty = wind_stories(&WindStoriesOpts::new(45.0, 10000.0, 10000.0)).unwrap();
        assert_eq!(empty.rows.len(), 0);
        assert_eq!(empty.total, 0.0);
        assert_eq!(empty.warnings[0].code, "no-floors");

        close(fa_of(1.0, "D").unwrap(), 1.1);
        close(fv_of(0.3, "D").unwrap(), 2.0);
        assert!(fa_of(1.0, "Z").is_err());
        let d = design_values("7-16", Some(1.0), Some(0.3), "D", None, None, false);
        assert_eq!(d.error, Some("site-specific"));
        close(d.fa.unwrap(), 1.1);
        close(d.fv.unwrap(), 2.0);
        close(d.sms.unwrap(), 1.1);
        let d = design_values("7-16", Some(1.0), Some(0.3), "D", None, None, true);
        assert_eq!(d.error, None);
        close(d.sm1.unwrap(), 0.9);
        close(d.sds.unwrap(), 0.7333333333333334);
        close(d.sd1.unwrap(), 0.6);
        assert_eq!(d.warnings[0].code, "d-exception");
        let d = design_values("7-22", None, None, "D", Some(1.2), Some(0.5), false);
        close(d.sds.unwrap(), 0.8);
        close(d.sd1.unwrap(), 0.3333333333333333);
        assert_eq!(design_values("7-16", Some(-1.0), Some(0.3), "D", None, None, false).error, Some("values"));
        assert_eq!(design_values("7-16", Some(1.0), Some(0.3), "Z", None, None, false).error, Some("site-class"));
        assert_eq!(design_values("7-22", None, None, "D", Some(0.0), Some(0.5), false).error, Some("values"));
        assert_eq!(importance_factor("IV"), 1.5);
        assert_eq!(importance_factor("II"), 1.0);
        let s = system_by_id("steel-smf").unwrap();
        assert_eq!((s.label, s.period, s.r, s.omega0, s.cd, s.edition), ("Steel special moment frame", "steel-mf", 8.0, 3.0, 5.5, "7-16"));
        assert!(system_by_id("nope").is_none());
        assert_eq!(
            usgs_url("7-16", 34.0, -118.0, "II", "D", "CadCraft"),
            "https://earthquake.usgs.gov/ws/building-codes/asce7-16/calculate?latitude=34&longitude=-118&riskCategory=II&siteClass=D&title=CadCraft"
        );
        assert!(usgs_url("7-22", 34.0, -118.0, "II", "D", "CadCraft").contains("/asce7-22/calculate?latitude=34"));
        let j = serde_json::json!({"response":{"data":{"ss":1.0,"s1":0.3,"sms":1.6,"sm1":0.4,"sds":1.07,"sd1":0.27,"tl":8}}});
        let u = parse_usgs(&j).unwrap();
        assert_eq!(
            (u.ss, u.s1, u.sms, u.sm1, u.sds, u.sd1, u.tl),
            (Some(1.0), Some(0.3), Some(1.6), Some(0.4), Some(1.07), Some(0.27), Some(8.0))
        );
        assert_eq!(parse_usgs(&serde_json::json!({})), Err("usgs"));
    }
}
