//! mep/tables.js — pipe and tube sizes from the public standards (the JavaScript 0.14.0 US table module): ASME B36.10M
//! steel (NPS 1/8–24), ASTM B88 copper (K/L/M), ASTM D1785 PVC, ASTM F876 PEX SDR9, ASME B16.9 long-radius elbows, and the
//! International Plumbing Code drain slopes. Dimensions in inches, converted at 25.4 where a metric figure is asked.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::indexing_slicing,
    clippy::approx_constant,
    clippy::collapsible_if
)]

pub const MATERIALS: [&str; 4] = ["steel", "copper", "pvc", "pex"];
pub const PEX_SIZES: [&str; 7] = ["3/8", "1/2", "3/4", "1", "1-1/4", "1-1/2", "2"];

/// steel: NPS → [OD in, Sch 40 wall, Sch 80 wall, DN]
pub const STEEL: [(&str, [f64; 4]); 23] = [
    ("1/8", [0.405, 0.068, 0.095, 6.0]),
    ("1/4", [0.54, 0.088, 0.119, 8.0]),
    ("3/8", [0.675, 0.091, 0.126, 10.0]),
    ("1/2", [0.84, 0.109, 0.147, 15.0]),
    ("3/4", [1.05, 0.113, 0.154, 20.0]),
    ("1", [1.315, 0.133, 0.179, 25.0]),
    ("1-1/4", [1.66, 0.14, 0.191, 32.0]),
    ("1-1/2", [1.9, 0.145, 0.2, 40.0]),
    ("2", [2.375, 0.154, 0.218, 50.0]),
    ("2-1/2", [2.875, 0.203, 0.276, 65.0]),
    ("3", [3.5, 0.216, 0.3, 80.0]),
    ("3-1/2", [4.0, 0.226, 0.318, 90.0]),
    ("4", [4.5, 0.237, 0.337, 100.0]),
    ("5", [5.563, 0.258, 0.375, 125.0]),
    ("6", [6.625, 0.28, 0.432, 150.0]),
    ("8", [8.625, 0.322, 0.5, 200.0]),
    ("10", [10.75, 0.365, 0.594, 250.0]),
    ("12", [12.75, 0.406, 0.688, 300.0]),
    ("14", [14.0, 0.438, 0.75, 350.0]),
    ("16", [16.0, 0.5, 0.844, 400.0]),
    ("18", [18.0, 0.562, 0.938, 450.0]),
    ("20", [20.0, 0.594, 1.031, 500.0]),
    ("24", [24.0, 0.688, 1.219, 600.0]),
];

/// copper: nominal → [OD in, K, L, M] (M is not made in every size; None)
pub const COPPER: [(&str, [f64; 4]); 12] = [
    ("1/4", [0.375, 0.035, 0.03, f64::NAN]),
    ("3/8", [0.5, 0.049, 0.035, 0.025]),
    ("1/2", [0.625, 0.049, 0.04, 0.028]),
    ("5/8", [0.75, 0.049, 0.042, f64::NAN]),
    ("3/4", [0.875, 0.065, 0.045, 0.032]),
    ("1", [1.125, 0.065, 0.05, 0.035]),
    ("1-1/4", [1.375, 0.065, 0.055, 0.042]),
    ("1-1/2", [1.625, 0.072, 0.06, 0.049]),
    ("2", [2.125, 0.083, 0.07, 0.058]),
    ("2-1/2", [2.625, 0.095, 0.08, 0.065]),
    ("3", [3.125, 0.109, 0.09, 0.072]),
    ("4", [4.125, 0.134, 0.11, 0.095]),
];
/// copper class names in table-column order (K = column 1, L = 2, M = 3)
pub const COPPER_CLASSES: [&str; 3] = ["K", "L", "M"];

/// PVC: NPS → [Sch 40 min wall, Sch 80 min wall] (outside diameters as STEEL)
pub const PVC: [(&str, [f64; 2]); 15] = [
    ("1/2", [0.109, 0.147]),
    ("3/4", [0.113, 0.154]),
    ("1", [0.133, 0.179]),
    ("1-1/4", [0.14, 0.191]),
    ("1-1/2", [0.145, 0.2]),
    ("2", [0.154, 0.218]),
    ("2-1/2", [0.203, 0.276]),
    ("3", [0.216, 0.3]),
    ("3-1/2", [0.226, 0.318]),
    ("4", [0.237, 0.337]),
    ("5", [0.258, 0.375]),
    ("6", [0.28, 0.432]),
    ("8", [0.322, 0.5]),
    ("10", [0.365, 0.593]),
    ("12", [0.406, 0.687]),
];

/// LR90 elbow center-to-end A (inches) by NPS — ASME B16.9
pub const LR90: [(&str, f64); 20] = [
    ("1/2", 1.5),
    ("3/4", 1.12),
    ("1", 1.5),
    ("1-1/4", 1.88),
    ("1-1/2", 2.25),
    ("2", 3.0),
    ("2-1/2", 3.75),
    ("3", 4.5),
    ("3-1/2", 5.25),
    ("4", 6.0),
    ("5", 7.5),
    ("6", 9.0),
    ("8", 12.0),
    ("10", 15.0),
    ("12", 18.0),
    ("14", 21.0),
    ("16", 24.0),
    ("18", 27.0),
    ("20", 30.0),
    ("24", 36.0),
];

/// the usual NPS ↔ DN pairing for copper/PEX named in a metric drawing
pub const DN: [(&str, f64); 14] = [
    ("1/8", 6.0),
    ("1/4", 8.0),
    ("3/8", 10.0),
    ("1/2", 15.0),
    ("5/8", 18.0),
    ("3/4", 20.0),
    ("1", 25.0),
    ("1-1/4", 32.0),
    ("1-1/2", 40.0),
    ("2", 50.0),
    ("2-1/2", 65.0),
    ("3", 80.0),
    ("3-1/2", 90.0),
    ("4", 100.0),
];

#[derive(Debug, Clone, PartialEq)]
pub struct PipeSize {
    pub mat: String,
    pub cls: String,
    pub size: String,
    pub od: f64,
    pub wall: f64,
    pub id: f64,
    /// steel uses its NPS↔DN table; others the usual pairing, None when size has no DN
    pub dn: Option<f64>,
    pub nps: f64,
}

fn steel_row(size: &str) -> Option<[f64; 4]> {
    STEEL.iter().find(|(k, _)| *k == size).map(|(_, v)| *v)
}
fn copper_row(size: &str) -> Option<[f64; 4]> {
    COPPER.iter().find(|(k, _)| *k == size).map(|(_, v)| *v)
}
fn pvc_row(size: &str) -> Option<[f64; 2]> {
    PVC.iter().find(|(k, _)| *k == size).map(|(_, v)| *v)
}

/// `sizesFor(mat, cls)`: the sizes made in a material/class, smallest first (table order).
pub fn sizes_for(mat: &str, cls: &str) -> Vec<String> {
    if mat == "steel" {
        return STEEL.iter().map(|(k, _)| (*k).to_string()).collect();
    }
    if mat == "pvc" {
        return PVC.iter().map(|(k, _)| (*k).to_string()).collect();
    }
    if mat == "pex" {
        return PEX_SIZES.iter().map(|k| (*k).to_string()).collect();
    }
    if mat == "copper" {
        let i = COPPER_CLASSES.iter().position(|c| *c == cls).map(|x| x + 1);
        return COPPER.iter().filter(|(_, r)| i.is_some_and(|x| r[x].is_finite())).map(|(k, _)| (*k).to_string()).collect();
    }
    Vec::new()
}

/// `nominal(size)`: inches of a size name ("1-1/4" → 1.25, "3/8" → 0.375, "2" → 2); None when not a size name.
pub fn nominal(size: &str) -> Option<f64> {
    let s = size.trim();
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '-' || c == '/') {
        if let Some((whole, frac)) = s.split_once('-') {
            let (a, b) = frac.split_once('/')?;
            let a: f64 = a.parse().ok()?;
            let b: f64 = b.parse().ok()?;
            if b == 0.0 {
                return None;
            }
            let w: f64 = whole.parse().ok()?;
            return Some(w + a / b);
        }
        if let Some((a, b)) = s.split_once('/') {
            let a: f64 = a.parse().ok()?;
            let b: f64 = b.parse().ok()?;
            if b == 0.0 {
                return None;
            }
            return Some(a / b);
        }
        return s.parse::<f64>().ok();
    }
    None
}

/// `pipeSize(mat, cls, size)`: one size {od, wall, id, dn, nps} (inches), or None when that size is not made in that class.
pub fn pipe_size(mat: &str, cls: &str, size: &str) -> Option<PipeSize> {
    let (od, wall) = match mat {
        "steel" => {
            let r = steel_row(size)?;
            let w = if cls == "80" {
                r[2]
            } else if cls == "40" {
                r[1]
            } else {
                f64::NAN
            };
            (r[0], w)
        }
        "pvc" => {
            let r = pvc_row(size)?;
            let s = steel_row(size)?;
            let w = if cls == "80" {
                r[1]
            } else if cls == "40" {
                r[0]
            } else {
                f64::NAN
            };
            (s[0], w)
        }
        "copper" => {
            let r = copper_row(size)?;
            let i = COPPER_CLASSES.iter().position(|c| *c == cls).map(|x| x + 1)?;
            (r[0], r[i])
        }
        "pex" => {
            if !PEX_SIZES.contains(&size) || cls != "SDR9" {
                return None;
            }
            let o = nominal(size)? + 0.125;
            (o, (o / 9.0).max(0.07))
        }
        _ => return None,
    };
    if !wall.is_finite() {
        return None;
    }
    let dn = if mat == "steel" { steel_row(size).map(|r| r[3]) } else { DN.iter().find(|(k, _)| *k == size).map(|(_, v)| *v) };
    let nps = nominal(size)?;
    Some(PipeSize { mat: mat.to_string(), cls: cls.to_string(), size: size.to_string(), od, wall, id: od - 2.0 * wall, dn, nps })
}

/// Plain-end weight of steel pipe — lb/ft from inches.
pub fn steel_weight_lb_ft(od: f64, t: f64) -> f64 {
    10.69 * (od - t) * t
}

/// Plain-end weight of steel pipe — kg/m from millimetres.
pub fn steel_weight_kg_m(od_mm: f64, t_mm: f64) -> f64 {
    0.0246615 * (od_mm - t_mm) * t_mm
}

/// `bendRadius(p)`: ASME B16.9 long radius for steel, else one OD (inches).
pub fn bend_radius(p: &PipeSize) -> f64 {
    if p.mat == "steel" {
        if let Some((_, a)) = LR90.iter().find(|(k, _)| *k == p.size) {
            return *a;
        }
    }
    p.od
}

/// `minDrainSlope(nps)`: IPC Table 704.1 rise per run (1/4 in/ft ≤ 2-1/2, 1/8 in/ft ≤ 6, 1/16 in/ft above).
pub fn min_drain_slope(nps: f64) -> Option<f64> {
    if !(nps > 0.0) {
        return None;
    }
    if nps <= 2.5 {
        Some(0.25 / 12.0)
    } else if nps <= 6.0 {
        Some(0.125 / 12.0)
    } else {
        Some(0.0625 / 12.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipe_and_tube_tables() {
        assert_eq!(MATERIALS, ["steel", "copper", "pvc", "pex"]);
        assert_eq!(sizes_for("steel", "40").len(), 23);
        assert_eq!(sizes_for("pvc", "40").len(), 15);
        assert_eq!(sizes_for("pex", "SDR9"), ["3/8", "1/2", "3/4", "1", "1-1/4", "1-1/2", "2"]);
        assert_eq!(sizes_for("copper", "L").len(), 12);
        assert_eq!(sizes_for("copper", "M").len(), 10);
        assert!(sizes_for("copper", "Z").is_empty());
        assert_eq!(nominal("1-1/4"), Some(1.25));
        assert_eq!(nominal("3/8"), Some(0.375));
        assert_eq!(nominal("2"), Some(2.0));
        assert_eq!(nominal("1/0"), None);
        assert_eq!(nominal("nope"), None);

        let s = pipe_size("steel", "40", "2").unwrap();
        assert_eq!((s.od, s.wall, s.id, s.dn, s.nps), (2.375, 0.154, 2.375 - 2.0 * 0.154, Some(50.0), 2.0));
        assert_eq!(pipe_size("steel", "40", "3/8").unwrap().dn, Some(10.0));
        let s = pipe_size("copper", "L", "1/2").unwrap();
        assert_eq!((s.od, s.wall, s.dn), (0.625, 0.04, Some(15.0)));
        assert_eq!(pipe_size("copper", "M", "1/4"), None);
        let s = pipe_size("pvc", "40", "2").unwrap();
        assert_eq!((s.od, s.wall, s.dn), (2.375, 0.154, Some(50.0)));
        assert!(pipe_size("pvc", "120", "2").is_none());
        let s = pipe_size("pex", "SDR9", "1").unwrap();
        assert_eq!((s.od, s.wall, s.dn), (1.125, 0.125, Some(25.0)));
        assert!(pipe_size("pex", "SDR9", "1/4").is_none());
        assert!(pipe_size("steel", "80", "nope").is_none());

        assert!((steel_weight_lb_ft(2.375, 0.154) - 10.69 * (2.375 - 0.154) * 0.154).abs() < 1e-12);
        assert!((steel_weight_kg_m(60.325, 3.9116) - 0.0246615 * (60.325 - 3.9116) * 3.9116).abs() < 1e-12);
        let steel2 = pipe_size("steel", "40", "2").unwrap();
        assert_eq!(bend_radius(&steel2), 3.0);
        let cop = pipe_size("copper", "L", "1/2").unwrap();
        assert_eq!(bend_radius(&cop), 0.625);
        assert_eq!(min_drain_slope(2.0), Some(0.25 / 12.0));
        assert_eq!(min_drain_slope(2.5), Some(0.25 / 12.0));
        assert_eq!(min_drain_slope(3.0), Some(0.125 / 12.0));
        assert_eq!(min_drain_slope(6.0), Some(0.125 / 12.0));
        assert_eq!(min_drain_slope(8.0), Some(0.0625 / 12.0));
        assert_eq!(min_drain_slope(0.0), None);
    }
}
