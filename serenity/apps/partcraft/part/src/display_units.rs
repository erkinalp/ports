//! display-units.js — one display unit everywhere (0.8 GH.3-A): everything inside an app is millimetres; these
//! helpers only turn a number into text in the unit a person picked: 'ftin' (feet-inches), 'in', 'ftdec' (decimal
//! feet), 'mm', 'cm', 'm'.
//!
//! The pure formatters of `display-units.js`: lengths, coordinates, small lengths, areas and volumes, paper sizes, the
//! CRS unit note, and the shop-drawing figures of 0.14 MW.256 (`fmtShop`, `onStep`). The two sentence rewriters
//! (`localizeLengths`, `localizeQuantities`) are not ported yet (they need the regex-free scanner; see docs/gaps.md).

use crate::js;

/// Millimetres in an inch.
pub const INCH: f64 = 25.4;
/// The unit picks.
pub const UNITS: [&str; 6] = ["ftin", "in", "ftdec", "mm", "cm", "m"];
/// A host's unit → the shared table's id (`unit-table.js`).
pub fn table_id(unit: &str) -> &'static str {
    match unit {
        "ftin" => "ft-in",
        "in" => "in",
        "ftdec" => "ft",
        "mm" => "mm",
        "cm" => "cm",
        "m" => "m",
        _ => "",
    }
}
/// Millimetres in one of the units (`FACTOR`).
pub fn factor(unit: &str) -> Option<f64> {
    Some(match unit {
        "mm" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        "in" => INCH,
        "ftdec" => 12.0 * INCH,
        _ => return None,
    })
}
/// `isMetric`.
pub fn is_metric(unit: &str) -> bool {
    matches!(unit, "mm" | "cm" | "m")
}

/// `fmtLen(mm, units, { unit })`: millimetres as text. `ftin`: feet-inches to 1/16" (fractions reduced); `mm`:
/// whole millimetres (0.1 below 10).
pub fn fmt_len(mm: f64, units: &str, with_unit: bool) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    if units != "ftin"
        && let Some(f) = factor(units)
    {
        let value = mm / f;
        let digits: u32 = if units == "mm" {
            if value.abs() < 10.0 { 1 } else { 0 }
        } else if units == "in" {
            3
        } else {
            2
        };
        let rounded = js::fixed_num(value, digits as usize);
        let mut out = js::num_str(rounded);
        if with_unit {
            out.push(' ');
            out.push_str(if units == "ftdec" { "ft" } else { units });
        }
        return out;
    }
    let neg = mm < 0.0;
    let mut sixteenths = js::round(mm.abs() / INCH * 16.0);
    let ft = (sixteenths / 192.0).floor();
    sixteenths -= ft * 192.0;
    let inch = (sixteenths / 16.0).floor();
    let mut frac = sixteenths - inch * 16.0;
    let mut den = 16.0;
    while frac != 0.0 && frac % 2.0 == 0.0 {
        frac /= 2.0;
        den /= 2.0;
    }
    let whole = ft != 0.0 || inch != 0.0 || frac == 0.0; // 10'-0 1/4", but 1/4" alone
    let mut body = String::new();
    if whole {
        body.push_str(&js::num_str(inch));
    }
    if frac != 0.0 {
        if whole {
            body.push(' ');
        }
        body.push_str(&js::num_str(frac));
        body.push('/');
        body.push_str(&js::num_str(den));
    }
    body.push('"');
    let joined = if ft != 0.0 { format!("{}'-{body}", js::num_str(ft)) } else { body };
    if neg && sixteenths + ft != 0.0 { format!("-{joined}") } else { joined }
}

/// `unitMark(units)`: the unit beside a number ('mm', 'ft'…); feet-inches has none.
pub fn unit_mark(units: &str) -> &str {
    match units {
        "ftin" => "",
        "ftdec" => "ft",
        other => other,
    }
}

/// `lenMark(mm, units)`: a length with its unit mark.
pub fn len_mark(mm: f64, units: &str) -> String {
    fmt_len(mm, units, units != "ftin")
}

/// `coordNumber(mm, units)`: the number of `fmtCoord` alone (decimal feet for feet-inches), with its fixed decimals.
pub fn coord_number(mm: f64, units: &str) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    let u = if units == "ftin" { "ftdec" } else { units };
    let digits: usize = match u {
        "mm" => 1,
        "cm" => 2,
        "m" => 3,
        "in" => 2,
        "ftdec" => 3,
        _ => 3,
    };
    let f = factor(u).unwrap_or(1.0);
    let rounded = js::fixed_num(mm / f, digits);
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    js::to_fixed(rounded, digits)
}

/// `fmtCoord(mm, units)`: a coordinate with its unit.
pub fn fmt_coord(mm: f64, units: &str) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    let u = if units == "ftin" { "ftdec" } else { units };
    format!("{} {}", coord_number(mm, units), unit_mark(u))
}

/// `smallMark(units)`: a deflection or drift's unit (feet-inches and decimal feet → decimal inches).
pub fn small_mark(units: &str) -> &str {
    if units == "ftin" || units == "ftdec" {
        "in"
    } else if factor(units).is_some() {
        units
    } else {
        "mm"
    }
}

/// `smallNumber(mm, units)`: a small length as a number alone.
pub fn small_number(mm: f64, units: &str) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    let u = small_mark(units);
    let v = mm / factor(u).unwrap_or(1.0);
    let digits: usize = match u {
        "mm" => 2,
        "cm" => 3,
        "m" => 5,
        "in" => 3,
        _ => 0,
    };
    let tiny = 0.5 * 10f64.powf(-(digits as f64));
    let x = if v.abs() < tiny { 0.0 } else { v };
    js::to_fixed(x, digits)
}

/// `pointText([x, y, z], units)`: "(x, y, z) unit", each number as `coordNumber`.
pub fn point_text(p: &[f64], units: &str) -> String {
    let u = if units == "ftin" { "ftdec" } else { units };
    format!("({}) {}", p.iter().map(|v| coord_number(*v, units)).collect::<Vec<_>>().join(", "), unit_mark(u))
}

/// `fmtFine(mm, units)`: a small length with three significant figures and its unit.
pub fn fmt_fine(mm: f64, units: &str) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    let u = if units == "ftin" { "in" } else { units };
    let v = js::prec_num(mm / factor(u).unwrap_or(1.0), 3);
    let v = if v == 0.0 { 0.0 } else { v };
    format!("{} {}", js::num_str(v), unit_mark(u))
}

fn area_row(base: &str) -> (&'static str, f64, usize) {
    match base {
        "cm" => ("cm²", 100.0, 1),
        "m" => ("m²", 1e6, 2),
        "in" => ("in²", INCH * INCH, 1),
        "ftdec" => ("ft²", (12.0 * INCH) * (12.0 * INCH), 1),
        _ => ("mm²", 1.0, 0),
    }
}
fn vol_row(base: &str) -> (&'static str, f64, usize) {
    match base {
        "cm" => ("cm³", 1000.0, 0),
        "m" => ("m³", 1e9, 2),
        "in" => ("in³", INCH * INCH * INCH, 0),
        "ftdec" => ("ft³", (12.0 * INCH) * (12.0 * INCH) * (12.0 * INCH), 1),
        _ => ("mm³", 1.0, 0),
    }
}
fn base_of(units: &str) -> &str {
    if units == "ftin" {
        return "ftdec";
    }
    match units {
        "mm" | "cm" | "m" | "in" | "ftdec" => units,
        _ => "mm",
    }
}
/// `areaMark(units)`.
pub fn area_mark(units: &str) -> &'static str {
    area_row(base_of(units)).0
}
/// `volMark(units)`.
pub fn vol_mark(units: &str) -> &'static str {
    vol_row(base_of(units)).0
}
fn group(v: f64, digits: usize, grouping: bool) -> String {
    let s = js::to_fixed(v, digits);
    if !grouping {
        return s;
    }
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s.as_str()),
    };
    let (int, frac) = match rest.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    let mut out = String::new();
    let n = int.chars().count();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (n.saturating_sub(i)) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    format!("{sign}{out}")
}
fn fmt_pow(area: bool, v: f64, units: &str, with_unit: Option<bool>) -> String {
    if !v.is_finite() {
        return String::new();
    }
    let (mark, f, digits) = if area { area_row(base_of(units)) } else { vol_row(base_of(units)) };
    let r = js::fixed_num(v / f, digits);
    let r = if r == 0.0 { 0.0 } else { r };
    let g = group(r, digits, r.abs() >= 10000.0);
    if with_unit == Some(false) { g } else { format!("{g} {mark}") }
}

/// `fmtAreaMm2(mm2, units, unit)`.
pub fn fmt_area_mm2(mm2: f64, units: &str, with_unit: Option<bool>) -> String {
    fmt_pow(true, mm2, units, with_unit)
}
/// `fmtVolMm3(mm3, units, unit)`.
pub fn fmt_vol_mm3(mm3: f64, units: &str, with_unit: Option<bool>) -> String {
    fmt_pow(false, mm3, units, with_unit)
}
/// `fmtM(m, units)`.
pub fn fmt_m(m: f64, units: &str) -> String {
    len_mark(m * 1000.0, units)
}
/// `fmtM2(m2, units, unit)`.
pub fn fmt_m2(m2: f64, units: &str, with_unit: Option<bool>) -> String {
    fmt_area_mm2(m2 * 1e6, units, with_unit)
}
/// `fmtM3(m3, units, unit)`.
pub fn fmt_m3(m3: f64, units: &str, with_unit: Option<bool>) -> String {
    fmt_vol_mm3(m3 * 1e9, units, with_unit)
}

/// `fmtPaper(wMm, hMm, units)`: a paper size's dimensions in the pick.
pub fn fmt_paper(w_mm: f64, h_mm: f64, units: &str) -> String {
    if !w_mm.is_finite() || !h_mm.is_finite() {
        return String::new();
    }
    let u = if units == "ftin" { "in" } else { units };
    let d: usize = match u {
        "mm" => 1,
        "cm" => 1,
        "m" => 3,
        "in" => 2,
        "ftdec" => 3,
        _ => 1,
    };
    let f = factor(u).unwrap_or(1.0);
    let n = |v: f64| js::num_str(js::fixed_num(v / f, d));
    format!("{} × {} {}", n(w_mm), n(h_mm), unit_mark(u))
}

/// `PAPER_MM`: the standard papers, portrait, width × height in millimetres.
pub fn paper_mm(key: &str) -> Option<(f64, f64)> {
    Some(match key {
        "letter" => (215.9, 279.4),
        "a4" => (210.0, 297.0),
        "tabloid" => (279.4, 431.8),
        "archd" => (609.6, 914.4),
        "a3" => (297.0, 420.0),
        "a1" => (594.0, 841.0),
        "a2" => (420.0, 594.0),
        "a0" => (841.0, 1189.0),
        "archc" => (457.2, 609.6),
        "arche" => (914.4, 1219.2),
        "ansic" => (431.8, 558.8),
        "ansid" => (558.8, 863.6),
        "ansie" => (863.6, 1117.6),
        _ => return None,
    })
}
/// `paperLabel(name, key, units)`: "Letter · 8.5 × 11 in"; an unknown paper is just its name.
pub fn paper_label(name: &str, key: &str, units: &str) -> String {
    match paper_mm(key) {
        Some((w, h)) => format!("{name} · {}", fmt_paper(w, h, units)),
        None => name.to_string(),
    }
}

/// `crsUnitNote(units, crsUnit)`: none when the pick's family is the CRS's, else the CRS unit id.
pub fn crs_unit_note(units: &str, crs_unit: Option<&str>) -> Option<String> {
    let crs = crs_unit?;
    if crs.is_empty() {
        return None;
    }
    let low = crs.to_lowercase();
    let c: String = if low.contains("us") {
        "us-ft".into()
    } else if low.starts_with("ft") || low.starts_with("foot") || low.starts_with("feet") {
        "ft".into()
    } else if low.starts_with('m') && (low.starts_with("m") && !low.starts_with("mm")) {
        // `^(m|metre|meter)` — any string starting with m
        "m".into()
    } else {
        crs.to_string()
    };
    let mine = match units {
        "m" => "m",
        "ftin" | "ftdec" => "ft",
        other => other,
    };
    if c == mine { None } else { Some(c) }
}

/// `FRACTION_STEPS`: the fraction denominators a shop drawing offers.
pub const FRACTION_STEPS: [u32; 6] = [2, 4, 8, 16, 32, 64];

fn steps_in(mm: f64, step: f64) -> f64 {
    mm.abs() / INCH * step
}

/// `slack(mm)`: within this many millimetres a length is the step (sizes read from a mesh are 32-bit numbers).
fn slack(mm: f64) -> f64 {
    5e-5 + mm.abs() * 2e-7
}

/// `onStep(mm, step)`: is this length a whole number of 1/step inch?
pub fn on_step(mm: f64, step: u32) -> bool {
    let s = f64::from(step);
    let v = steps_in(mm, s);
    (v - js::round(v)).abs() <= steps_in(slack(mm), s)
}

fn unsigned(s: &str) -> String {
    if s.chars().all(|c| c == '-' || c == '.' || c == '0') && s.starts_with('-') { s.chars().skip(1).collect() } else { s.to_string() }
}

/// `fmtShop(mm, { unit, style, step, dec })`: a shop-drawing figure. `unit` "mm" | "in" | "ftin"; `style` "decimal"
/// | "fraction" (inches only); `step` 2..64; `dec` decimals of a decimal figure (absent: mm up to two, inches
/// three). Fractions and feet-inches carry their marks; decimals carry none.
pub fn fmt_shop(mm: f64, unit: &str, style: &str, step: Option<u32>, dec: Option<u32>) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    if unit != "in" && unit != "ftin" {
        return match dec {
            Some(d) => unsigned(&js::to_fixed(mm, d as usize)),
            None => js::num_str(js::fixed_num(mm, 2) + 0.0),
        };
    }
    if style != "fraction" {
        let d = dec.unwrap_or(3) as usize;
        if unit == "in" {
            return unsigned(&js::to_fixed(mm / INCH, d));
        }
        let total = js::fixed_num(mm.abs() / INCH, d);
        let ft = (total / 12.0).floor();
        let mut out = String::new();
        if mm < 0.0 && total != 0.0 {
            out.push('-');
        }
        if ft != 0.0 {
            out.push_str(&js::num_str(ft));
            out.push_str("'-");
        }
        out.push_str(&js::to_fixed(total - ft * 12.0, d));
        out.push('"');
        return out;
    }
    let den0 = if FRACTION_STEPS.contains(&step.unwrap_or(0)) { step.unwrap_or(16) } else { 16 };
    let den = f64::from(den0);
    let mut n = (steps_in(mm, den) + 0.5 + steps_in(slack(mm), den)).floor();
    let sign = if mm < 0.0 && n != 0.0 { "-" } else { "" };
    let ft = if unit == "ftin" { (n / (12.0 * den)).floor() } else { 0.0 };
    n -= ft * 12.0 * den;
    let whole = (n / den).floor();
    let mut num = n - whole * den;
    let mut d = den;
    while num != 0.0 && num % 2.0 == 0.0 {
        num /= 2.0;
        d /= 2.0;
    }
    let show_whole = ft != 0.0 || whole != 0.0 || num == 0.0;
    let mut inches = String::new();
    if show_whole {
        inches.push_str(&js::num_str(whole));
    }
    if num != 0.0 {
        if show_whole {
            inches.push(' ');
        }
        inches.push_str(&js::num_str(num));
        inches.push('/');
        inches.push_str(&js::num_str(d));
    }
    inches.push('"');
    let mut out = String::from(sign);
    if ft != 0.0 {
        out.push_str(&js::num_str(ft));
        out.push_str("'-");
    }
    out.push_str(&inches);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_and_coordinates() {
        assert_eq!(fmt_len(25.4, "in", false), "1");
        assert_eq!(fmt_len(25.4, "in", true), "1 in");
        assert_eq!(fmt_len(304.8, "ftdec", true), "1 ft");
        assert_eq!(fmt_len(304.8, "ftin", false), "1'-0\"");
        assert_eq!(fmt_len(6.35, "ftin", false), "1/4\"");
        assert_eq!(fmt_len(304.8 + 6.35, "ftin", false), "1'-0 1/4\"");
        assert_eq!(fmt_len(12.7, "mm", false), "13");
        assert_eq!(fmt_len(6.35, "mm", false), "6.3");
        assert_eq!(fmt_len(6.35, "mm", true), "6.3 mm");
        assert_eq!(fmt_len(254.0, "mm", false), "254");
        assert_eq!(fmt_len(f64::NAN, "mm", false), "");
        assert_eq!(fmt_len(25.4, "zz", false), "1\""); // an unknown unit falls to ft-in
        assert_eq!(unit_mark("ftin"), "");
        assert_eq!(unit_mark("ftdec"), "ft");
        assert_eq!(len_mark(25.4, "in"), "1 in");
        assert_eq!(coord_number(25.4, "in"), "1.00");
        assert_eq!(fmt_coord(25.4, "in"), "1.00 in");
        assert_eq!(coord_number(304.8, "ftin"), "1.000");
        assert_eq!(fmt_coord(304.8, "ftin"), "1.000 ft");
        assert_eq!(small_mark("ftin"), "in");
        assert_eq!(small_number(25.4, "ftin"), "1.000");
        assert_eq!(point_text(&[0.0, 25.4, 304.8], "in"), "(0.00, 1.00, 12.00) in");
        assert_eq!(fmt_fine(25.4, "in"), "1 in");
        assert_eq!(fmt_fine(1.2345, "mm"), "1.23 mm");
    }

    #[test]
    fn areas_volumes_and_paper() {
        assert_eq!(fmt_area_mm2(1e6, "m", None), "1.00 m²");
        assert_eq!(fmt_area_mm2(1e6, "m", Some(false)), "1.00");
        assert_eq!(fmt_area_mm2(0.00064516 * 1e6, "in", None), "1.0 in²");
        assert_eq!(area_mark("ftin"), "ft²");
        assert_eq!(vol_mark("ftdec"), "ft³");
        assert_eq!(fmt_vol_mm3(1e9, "m", None), "1.00 m³");
        assert_eq!(fmt_m(4.2, "m"), "4.2 m");
        assert_eq!(fmt_m2(24.0, "m", None), "24.00 m²");
        assert_eq!(fmt_m3(60.0, "m", None), "60.00 m³");
        assert_eq!(fmt_area_mm2(1e11, "mm", None), "100,000,000,000 mm²");
        assert_eq!(fmt_paper(210.0, 297.0, "mm"), "210 × 297 mm");
        assert_eq!(fmt_paper(215.9, 279.4, "ftin"), "8.5 × 11 in");
        assert_eq!(paper_label("Letter", "letter", "in"), "Letter · 8.5 × 11 in");
        assert_eq!(paper_label("Nope", "nope", "in"), "Nope");
        assert_eq!(crs_unit_note("m", Some("ft")).as_deref(), Some("ft"));
        assert_eq!(crs_unit_note("m", Some("m")), None);
        assert_eq!(crs_unit_note("ftin", Some("ft")).as_deref(), None);
        assert_eq!(crs_unit_note("m", Some("us-ft")).as_deref(), Some("us-ft"));
        assert_eq!(crs_unit_note("m", None), None);
    }

    #[test]
    fn shop_figures() {
        assert_eq!(fmt_shop(10.0, "mm", "decimal", None, None), "10");
        assert_eq!(fmt_shop(10.005, "mm", "decimal", None, None), "10.01");
        assert_eq!(fmt_shop(10.0, "mm", "decimal", None, Some(2)), "10.00");
        assert_eq!(fmt_shop(25.4, "in", "decimal", None, None), "1.000");
        assert_eq!(fmt_shop(10.0, "in", "decimal", None, None), "0.394");
        assert_eq!(fmt_shop(10.0, "in", "decimal", None, Some(4)), "0.3937");
        assert_eq!(fmt_shop(304.8, "ftin", "decimal", None, None), "1'-0.000\"");
        assert_eq!(fmt_shop(25.4, "in", "fraction", Some(16), None), "1\"");
        assert_eq!(fmt_shop(10.0, "in", "fraction", Some(64), None), "25/64\"");
        assert_eq!(fmt_shop(10.0, "in", "fraction", Some(16), None), "3/8\"");
        assert_eq!(fmt_shop(304.8, "ftin", "fraction", Some(16), None), "1'-0\"");
        assert_eq!(fmt_shop(-10.0, "mm", "decimal", None, None), "-10");
        assert_eq!(fmt_shop(-0.001, "mm", "decimal", None, Some(2)), "0.00");
        assert_eq!(fmt_shop(25.4, "in", "fraction", Some(17), None), "1\"");
        assert_eq!(fmt_shop(f64::NAN, "mm", "decimal", None, None), "");
        assert!(on_step(25.4, 16));
        assert!(!on_step(10.0, 16));
        assert!(!on_step(10.0, 64));
        assert_eq!(FRACTION_STEPS, [2, 4, 8, 16, 32, 64]);
        assert_eq!(table_id("ftin"), "ft-in");
        assert!(is_metric("cm"));
    }
}
