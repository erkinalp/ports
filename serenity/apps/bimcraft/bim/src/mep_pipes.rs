//! mep/tables-br.js, mep/tables-acr.js and mep/pipes.js — Brazilian PVC pipe tables (NBR 5648 / 5688 / 8160), ACR copper
//! tube (ASTM B280) and the pipe wrapper every run tool draws from: the US + BR + ACR materials/classes, the project
//! plumbing standard, sizes/pipe size/bend radius/drain slope, and the model's own pipe specs (material `spec:<id>`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::approx_constant,
    clippy::collapsible_if
)]

use crate::pipe_specs::{SpecPipeSize, SpecRegistry};
use crate::pipe_tables as US;

const IN: f64 = 25.4;

pub const BR_MATERIALS: [&str; 2] = ["pvc-sold", "pvc-esg"];
pub const BR_MAX_VELOCITY: f64 = 3.0;
pub const BR_CLASSES_SOLD: [&str; 1] = ["PN750"];
pub const BR_CLASSES_ESG: [&str; 2] = ["SN", "SR"];
pub const BR_DEFAULT_CLASS_SOLD: &str = "PN750";
pub const BR_DEFAULT_CLASS_ESG: &str = "SN";

/// NBR 5648 PVC-U cold water: DN → wall (mm), outside diameter is the DN; reference inch labels.
pub const PVC_SOLD: [(f64, f64); 9] =
    [(20.0, 1.5), (25.0, 1.7), (32.0, 2.1), (40.0, 2.4), (50.0, 3.0), (60.0, 3.3), (75.0, 4.2), (85.0, 4.7), (110.0, 6.1)];
pub const PVC_SOLD_REF: [(f64, &str); 9] =
    [(20.0, "1/2"), (25.0, "3/4"), (32.0, "1"), (40.0, "1-1/4"), (50.0, "1-1/2"), (60.0, "2"), (75.0, "2-1/2"), (85.0, "3"), (110.0, "4")];
/// NBR 5688 drainage: (DN, outside diameter mm, wall mm) for Série Normal and Série Reforçada.
pub const PVC_ESG_SN: [(f64, f64, f64); 6] =
    [(40.0, 40.0, 1.2), (50.0, 50.7, 1.6), (75.0, 75.5, 1.7), (100.0, 101.6, 1.8), (150.0, 150.0, 2.6), (200.0, 200.0, 3.6)];
pub const PVC_ESG_SR: [(f64, f64, f64); 5] =
    [(40.0, 40.0, 1.8), (50.0, 50.7, 1.8), (75.0, 75.5, 2.0), (100.0, 101.6, 2.5), (150.0, 150.0, 3.6)];

pub fn is_br_material(mat: &str) -> bool {
    BR_MATERIALS.contains(&mat)
}

pub fn br_classes(mat: &str) -> Vec<&'static str> {
    match mat {
        "pvc-sold" => BR_CLASSES_SOLD.to_vec(),
        "pvc-esg" => BR_CLASSES_ESG.to_vec(),
        _ => Vec::new(),
    }
}

pub fn br_default_class(mat: &str) -> Option<&'static str> {
    match mat {
        "pvc-sold" => Some(BR_DEFAULT_CLASS_SOLD),
        "pvc-esg" => Some(BR_DEFAULT_CLASS_ESG),
        _ => None,
    }
}

/// `brSizesFor(mat, cls)`: DN as text, smallest first.
pub fn br_sizes_for(mat: &str, cls: &str) -> Vec<String> {
    if mat == "pvc-sold" && cls == "PN750" {
        return PVC_SOLD.iter().map(|(dn, _)| dn.to_string()).collect();
    }
    if mat == "pvc-esg" {
        let list = match cls {
            "SN" => &PVC_ESG_SN[..],
            "SR" => &PVC_ESG_SR[..],
            _ => return Vec::new(),
        };
        let mut v: Vec<String> = list.iter().map(|(dn, _, _)| dn.to_string()).collect();
        v.sort_by(|a, b| {
            a.parse::<f64>().unwrap_or(0.0).partial_cmp(&b.parse::<f64>().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal)
        });
        return v;
    }
    Vec::new()
}

#[derive(Debug, Clone, PartialEq)]
pub struct MepSize {
    pub mat: String,
    pub cls: String,
    pub size: String,
    pub od: f64,
    pub wall: f64,
    pub id: f64,
    pub od_mm: f64,
    pub wall_mm: f64,
    pub dn: Option<f64>,
    pub nps: f64,
    pub label: String,
    /// `ref` of the JS: the inch reference label of a BR soldável size, the inch name of an ACR tube
    pub ref_size: Option<String>,
    pub metric: bool,
    /// the spec id for a `spec:<id>` material
    pub spec: Option<String>,
}

fn dn_text(dn: f64) -> String {
    if (dn - dn.round()).abs() < 1e-9 { format!("{}", dn.round() as i64) } else { format!("{dn}") }
}

/// `brPipeSize(mat, cls, size)`: Brazilian PVC size, inches beside millimetres (`metric: true`, DN label).
pub fn br_pipe_size(mat: &str, cls: &str, size: &str) -> Option<MepSize> {
    let dn = size.trim().parse::<f64>().ok()?;
    if !dn.is_finite() || dn <= 0.0 {
        return None;
    }
    let (od, wall) = if mat == "pvc-sold" && cls == "PN750" {
        let (_, wall) = PVC_SOLD.iter().find(|(d, _)| *d == dn)?;
        (dn, *wall)
    } else if mat == "pvc-esg" {
        let list = match cls {
            "SN" => &PVC_ESG_SN[..],
            "SR" => &PVC_ESG_SR[..],
            _ => return None,
        };
        let (_, od, wall) = list.iter().find(|(d, _, _)| *d == dn)?;
        (*od, *wall)
    } else {
        return None;
    };
    let ref_size = if mat == "pvc-sold" { PVC_SOLD_REF.iter().find(|(d, _)| *d == dn).map(|(_, r)| (*r).to_string()) } else { None };
    Some(MepSize {
        mat: mat.to_string(),
        cls: cls.to_string(),
        size: dn_text(dn),
        od: od / IN,
        wall: wall / IN,
        id: (od - 2.0 * wall) / IN,
        od_mm: od,
        wall_mm: wall,
        dn: Some(dn),
        nps: dn / IN,
        label: format!("DN{}", dn_text(dn)),
        ref_size,
        metric: true,
        spec: None,
    })
}

/// `brDrainSlope(dn)`: NBR 8160 smallest slope (2 % up to DN 75, 1 % from DN 100).
pub fn br_drain_slope(dn: f64) -> Option<f64> {
    if !(dn > 0.0) {
        return None;
    }
    Some(if dn <= 75.0 { 0.02 } else { 0.01 })
}

// ---------------------------------------------------------------------------------------------------- ACR copper tube

pub const ACR_MATERIAL: &str = "acr";
pub const ACR_CLASSES: [&str; 2] = ["coil", "drawn"];
pub const ACR_DEFAULT_CLASS: &str = "coil";
/// OD (in): [OD, annealed-coil wall, drawn wall] — ASTM B280 (CDA Copper Tube Handbook); None = not made that way.
pub const ACR: [(&str, f64, Option<f64>, Option<f64>); 12] = [
    ("1/4", 0.25, Some(0.03), None),
    ("3/8", 0.375, Some(0.032), Some(0.03)),
    ("1/2", 0.5, Some(0.032), Some(0.035)),
    ("5/8", 0.625, Some(0.035), Some(0.04)),
    ("3/4", 0.75, Some(0.042), Some(0.042)),
    ("7/8", 0.875, Some(0.045), Some(0.045)),
    ("1-1/8", 1.125, Some(0.05), Some(0.05)),
    ("1-3/8", 1.375, Some(0.055), Some(0.055)),
    ("1-5/8", 1.625, Some(0.06), Some(0.06)),
    ("2-1/8", 2.125, None, Some(0.07)),
    ("2-5/8", 2.625, None, Some(0.08)),
    ("3-1/8", 3.125, None, Some(0.09)),
];
/// The metric marks makers print: OD inch name → mm text.
pub const ACR_MM: [(&str, &str); 12] = [
    ("1/4", "6.35"),
    ("3/8", "9.52"),
    ("1/2", "12.7"),
    ("5/8", "15.88"),
    ("3/4", "19.05"),
    ("7/8", "22.22"),
    ("1-1/8", "28.58"),
    ("1-3/8", "34.92"),
    ("1-5/8", "41.28"),
    ("2-1/8", "53.98"),
    ("2-5/8", "66.68"),
    ("3-1/8", "79.38"),
];

pub fn is_acr_material(mat: &str) -> bool {
    mat == ACR_MATERIAL
}

fn acr_col(cls: &str) -> Option<usize> {
    match cls {
        "coil" => Some(2),
        "drawn" => Some(3),
        _ => None,
    }
}

/// `acrSizesFor(cls)`: sizes made as annealed coil or drawn lengths, smallest first.
pub fn acr_sizes_for(cls: &str) -> Vec<String> {
    let Some(i) = acr_col(cls) else { return Vec::new() };
    ACR.iter().filter(|(_, _, c, d)| if i == 2 { c.is_some() } else { d.is_some() }).map(|(k, _, _, _)| (*k).to_string()).collect()
}

/// `acrPipeSize(cls, size)`: ACR tube (inches + metric mark; dn = OD mm, nps = OD inches).
pub fn acr_pipe_size(cls: &str, size: &str) -> Option<MepSize> {
    let i = acr_col(cls)?;
    let (_, od, c, d) = *ACR.iter().find(|(k, _, _, _)| *k == size)?;
    let wall = if i == 2 { c } else { d }?;
    let od_mm = (od * 25.4 * 1000.0).round() / 1000.0;
    let mm = ACR_MM.iter().find(|(k, _)| *k == size).map(|(_, m)| *m).unwrap_or("");
    Some(MepSize {
        mat: ACR_MATERIAL.to_string(),
        cls: cls.to_string(),
        size: size.to_string(),
        od,
        wall,
        id: od - 2.0 * wall,
        od_mm,
        wall_mm: wall * 25.4,
        dn: Some(od_mm),
        nps: od,
        label: format!("Ø{mm}"),
        ref_size: Some(size.to_string()),
        metric: true,
        spec: None,
    })
}

/// `acrSizeOfMm('9.52')` → the inch name ("3/8"), or None.
pub fn acr_size_of_mm(mm: &str) -> Option<String> {
    ACR_MM.iter().find(|(_, m)| *m == mm).map(|(k, _)| (*k).to_string())
}

// ---------------------------------------------------------------------------------------------------- pipes wrapper

pub const MATERIALS: [&str; 7] = ["steel", "copper", "pvc", "pex", "pvc-sold", "pvc-esg", "acr"];
pub const PLUMBING_STANDARDS: [&str; 2] = ["us", "br"];

/// `standardOf(mat)`: the table standard a material belongs to ('br' for the Brazilian PVC, else 'us').
pub fn standard_of(mat: &str) -> &'static str {
    if is_br_material(mat) { "br" } else { "us" }
}

/// The JS module's `PROJECT_STD` (set by the model's plumbing standard).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PipesState {
    pub project_std: Option<String>,
}

impl PipesState {
    pub fn new() -> PipesState {
        PipesState::default()
    }
    pub fn project_standard(&self) -> Option<&str> {
        self.project_std.as_deref()
    }
    /// `setProjectStandard(std)`: 'us' or 'br'; anything else clears it (a run then follows its material).
    pub fn set_project_standard(&mut self, std: &str) {
        self.project_std = if PLUMBING_STANDARDS.contains(&std) { Some(std.to_string()) } else { None };
    }
}

/// `stdFor(mat)`: the project's standard when set, else the material's.
pub fn std_for(state: &PipesState, mat: &str) -> &'static str {
    match state.project_std.as_deref() {
        Some("us") => "us",
        Some("br") => "br",
        _ => standard_of(mat),
    }
}

/// `CLASSES` of a material (US classes, BR classes, ACR classes, spec `[""]`).
pub fn classes(mat: &str) -> Vec<&'static str> {
    match mat {
        "steel" => vec!["40", "80"],
        "copper" => vec!["K", "L", "M"],
        "pvc" => vec!["40", "80"],
        "pex" => vec!["SDR9"],
        "pvc-sold" | "pvc-esg" => br_classes(mat),
        "acr" => ACR_CLASSES.to_vec(),
        m if m.starts_with("spec:") => vec![""],
        _ => Vec::new(),
    }
}

/// `DEFAULT_CLASS` of a material.
pub fn default_class(mat: &str) -> Option<&'static str> {
    match mat {
        "steel" => Some("40"),
        "copper" => Some("L"),
        "pvc" => Some("40"),
        "pex" => Some("SDR9"),
        "pvc-sold" | "pvc-esg" => br_default_class(mat),
        "acr" => Some(ACR_DEFAULT_CLASS),
        m if m.starts_with("spec:") => Some(""),
        _ => None,
    }
}

/// `SYSTEM_MATERIALS[std][system]`: the usual material of each MEP system.
pub fn system_material(std: &str, system: &str) -> Option<&'static str> {
    let us = match system {
        "cw" | "hw" | "hwr" => "copper",
        "san" | "vent" | "storm" | "cond" => "pvc",
        "chw" | "hhw" | "gas" | "fire" => "steel",
        "refl" | "refg" => "acr",
        _ => return None,
    };
    let br = match system {
        "cw" | "cond" => "pvc-sold",
        "hw" | "hwr" => "copper",
        "san" | "vent" | "storm" => "pvc-esg",
        "chw" | "hhw" | "gas" | "fire" => "steel",
        "refl" | "refg" => "acr",
        _ => return None,
    };
    match std {
        "us" => Some(us),
        "br" => Some(br),
        _ => None,
    }
}

fn spec_size_to_mep(p: &SpecPipeSize) -> MepSize {
    MepSize {
        mat: p.mat.clone(),
        cls: p.cls.clone(),
        size: p.size.clone(),
        od: p.od,
        wall: p.wall,
        id: p.id,
        od_mm: p.od_mm,
        wall_mm: p.wall_mm,
        dn: Some(p.dn),
        nps: p.nps,
        label: p.label.clone(),
        ref_size: None,
        metric: p.metric,
        spec: Some(p.spec.clone()),
    }
}

fn us_size_to_mep(p: &US::PipeSize) -> MepSize {
    MepSize {
        mat: p.mat.clone(),
        cls: p.cls.clone(),
        size: p.size.clone(),
        od: p.od,
        wall: p.wall,
        id: p.id,
        od_mm: p.od * 25.4,
        wall_mm: p.wall * 25.4,
        dn: p.dn,
        nps: p.nps,
        label: String::new(),
        ref_size: None,
        metric: false,
        spec: None,
    }
}

fn nominal_of(p: &MepSize) -> f64 {
    if p.metric { p.dn.unwrap_or(f64::INFINITY) } else { p.nps * 25.4 }
}

/// `sizesFor(mat, cls)`: smallest first (US sizes sorted by nominal mm; BR/ACR already ordered; a spec's own sizes).
pub fn sizes_for(mat: &str, cls: &str, reg: Option<&SpecRegistry>) -> Vec<String> {
    if mat.starts_with("spec:") {
        return reg.map(|r| r.spec_sizes_for(mat)).unwrap_or_default();
    }
    if is_br_material(mat) {
        return br_sizes_for(mat, cls);
    }
    if is_acr_material(mat) {
        return acr_sizes_for(cls);
    }
    let mut list = US::sizes_for(mat, cls);
    let key = |s: &str| pipe_size(mat, cls, s, None).map(|p| nominal_of(&p)).unwrap_or(f64::INFINITY);
    list.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal));
    list
}

/// `pipeSize(mat, cls, size)`: the unified size (US tables, Brazilian PVC, ACR tube, or the model's spec material).
pub fn pipe_size(mat: &str, cls: &str, size: &str, reg: Option<&SpecRegistry>) -> Option<MepSize> {
    if mat.starts_with("spec:") {
        return reg.and_then(|r| r.spec_pipe_size(mat, size)).map(|p| spec_size_to_mep(&p));
    }
    if is_acr_material(mat) {
        return acr_pipe_size(cls, size);
    }
    if is_br_material(mat) {
        return br_pipe_size(mat, cls, size);
    }
    US::pipe_size(mat, cls, size).map(|p| us_size_to_mep(&p))
}

/// `bendRadius(p)`: the spec's elbow factor × OD when it is a spec material, one OD for metric tables (BR/ACR), else the
/// US rule (ASME B16.9 long radius for steel, one OD for the rest).
pub fn bend_radius(p: &MepSize, reg: Option<&SpecRegistry>) -> f64 {
    if let Some(id) = &p.spec {
        return reg.map(|r| r.spec_bend_radius(id, p.od)).unwrap_or(1.5 * p.od);
    }
    if p.metric {
        return p.od;
    }
    if p.mat == "steel" {
        if let Some((_, a)) = US::LR90.iter().find(|(k, _)| *k == p.size) {
            return *a;
        }
    }
    p.od
}

/// `drainSlope(p)`: None for ACR or a spec (no plumbing-code minimum), NBR 8160 for metric BR sizes, IPC 2021 for US.
pub fn drain_slope(p: &MepSize) -> Option<f64> {
    if is_acr_material(&p.mat) || p.spec.is_some() {
        return None;
    }
    if p.metric { br_drain_slope(p.dn.unwrap_or(0.0)) } else { US::min_drain_slope(p.nps) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    #[test]
    fn br_acr_tables_and_pipes_wrapper() {
        assert_eq!(br_sizes_for("pvc-sold", "PN750"), ["20", "25", "32", "40", "50", "60", "75", "85", "110"]);
        assert_eq!(br_sizes_for("pvc-esg", "SN"), ["40", "50", "75", "100", "150", "200"]);
        assert_eq!(br_sizes_for("pvc-esg", "SR"), ["40", "50", "75", "100", "150"]);
        assert!(br_sizes_for("pvc-sold", "SN").is_empty());
        let p = br_pipe_size("pvc-sold", "PN750", "25").unwrap();
        close(p.od, 0.984251968503937);
        close(p.wall, 0.06692913385826772);
        close(p.id, 0.8503937007874017);
        assert_eq!(
            (p.od_mm, p.wall_mm, p.dn, p.label.as_str(), p.ref_size.as_deref(), p.metric, p.nps),
            (25.0, 1.7, Some(25.0), "DN25", Some("3/4"), true, 25.0 / 25.4)
        );
        let p = br_pipe_size("pvc-esg", "SN", "100").unwrap();
        assert_eq!(
            (p.od, p.wall, p.od_mm, p.wall_mm, p.label.as_str(), p.ref_size.as_deref()),
            (4.0, 1.8 / 25.4, 101.6, 1.8, "DN100", None)
        );
        assert!(br_pipe_size("pvc-esg", "SN", "110").is_none());
        assert_eq!(br_drain_slope(75.0), Some(0.02));
        assert_eq!(br_drain_slope(100.0), Some(0.01));
        assert_eq!(br_drain_slope(0.0), None);
        assert!(is_br_material("pvc-esg"));

        assert_eq!(acr_sizes_for("coil"), ["1/4", "3/8", "1/2", "5/8", "3/4", "7/8", "1-1/8", "1-3/8", "1-5/8"]);
        assert_eq!(acr_sizes_for("drawn"), ["3/8", "1/2", "5/8", "3/4", "7/8", "1-1/8", "1-3/8", "1-5/8", "2-1/8", "2-5/8", "3-1/8"]);
        let p = acr_pipe_size("coil", "3/8").unwrap();
        assert_eq!(
            (p.od, p.wall, p.id, p.od_mm, p.dn, p.nps, p.label.as_str(), p.ref_size.as_deref(), p.metric),
            (0.375, 0.032, 0.311, 9.525, Some(9.525), 0.375, "Ø9.52", Some("3/8"), true)
        );
        let p = acr_pipe_size("drawn", "2-1/8").unwrap();
        assert_eq!((p.od, p.wall, p.od_mm, p.wall_mm, p.label.as_str()), (2.125, 0.07, 53.975, 1.778, "Ø53.98"));
        assert!(acr_pipe_size("coil", "2-1/8").is_none());
        assert_eq!(acr_size_of_mm("9.52").as_deref(), Some("3/8"));
        assert_eq!(acr_size_of_mm("9.53"), None);
        assert_eq!(ACR_MM.iter().find(|(k, _)| *k == "1-5/8").map(|(_, m)| *m), Some("41.28"));

        assert_eq!(MATERIALS, ["steel", "copper", "pvc", "pex", "pvc-sold", "pvc-esg", "acr"]);
        assert_eq!(standard_of("pvc-esg"), "br");
        assert_eq!(standard_of("steel"), "us");
        assert_eq!(classes("steel"), ["40", "80"]);
        assert_eq!(classes("copper"), ["K", "L", "M"]);
        assert_eq!(classes("pvc-esg"), ["SN", "SR"]);
        assert_eq!(classes("acr"), ["coil", "drawn"]);
        assert_eq!(classes("spec:x"), [""]);
        assert_eq!(default_class("copper"), Some("L"));
        assert_eq!(default_class("acr"), Some("coil"));
        assert_eq!(default_class("nope"), None);
        let mut st = PipesState::new();
        assert_eq!(std_for(&st, "steel"), "us");
        assert_eq!(std_for(&st, "pvc-esg"), "br");
        st.set_project_standard("br");
        assert_eq!(std_for(&st, "steel"), "br");
        assert_eq!(st.project_standard(), Some("br"));
        st.set_project_standard("nope");
        assert_eq!(st.project_standard(), None);
        assert_eq!(system_material("us", "chw"), Some("steel"));
        assert_eq!(system_material("br", "san"), Some("pvc-esg"));
        assert_eq!(system_material("us", "refl"), Some("acr"));
        assert_eq!(system_material("xx", "cw"), None);

        assert_eq!(sizes_for("pvc-sold", "PN750", None), ["20", "25", "32", "40", "50", "60", "75", "85", "110"]);
        assert_eq!(sizes_for("acr", "coil", None), ["1/4", "3/8", "1/2", "5/8", "3/4", "7/8", "1-1/8", "1-3/8", "1-5/8"]);
        let p = pipe_size("pvc-sold", "PN750", "25", None).unwrap();
        assert_eq!((p.label.as_str(), p.ref_size.as_deref(), p.metric), ("DN25", Some("3/4"), true));
        let p = pipe_size("steel", "40", "2", None).unwrap();
        assert_eq!((p.od, p.wall, p.dn, p.metric), (2.375, 0.154, Some(50.0), false));
        assert_eq!(pipe_size("nope", "40", "2", None), None);
        let a = pipe_size("acr", "coil", "3/8", None).unwrap();
        close(bend_radius(&a, None), 0.375);
        assert_eq!(drain_slope(&a), None);
        let s = pipe_size("steel", "40", "2", None).unwrap();
        assert_eq!(bend_radius(&s, None), 3.0);
        let brp = pipe_size("pvc-esg", "SN", "100", None).unwrap();
        close(bend_radius(&brp, None), brp.od);
        assert_eq!(drain_slope(&brp), Some(0.01));
        let usp = pipe_size("pvc", "40", "2", None).unwrap();
        assert_eq!(drain_slope(&usp), Some(0.25 / 12.0));
        assert_eq!(BR_MAX_VELOCITY, 3.0);
    }
}
