//! display-units.js — one display unit everywhere (0.8 GH.3-A / 0.14 MW.256; the JavaScript 0.14.0 `app/display-units.js`).
//! No DOM, no imports: millimetres (or SI for calculations) turned into text in the pick `ftin | in | ftdec | mm | cm | m`,
//! quantities localized inside a sentence, paper labels, CRS notes, small numbers and shop-drawing figures.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]

use regex::Regex;

use crate::js::{num_str, str_num, to_fixed};

pub const UNITS: [&str; 6] = ["ftin", "in", "ftdec", "mm", "cm", "m"];
pub const INCH: f64 = 25.4;

pub fn table_id(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "ftin" => "ft-in",
        "in" => "in",
        "ftdec" => "ft",
        "mm" => "mm",
        "cm" => "cm",
        "m" => "m",
        _ => return None,
    })
}

fn factor(units: &str) -> Option<f64> {
    Some(match units {
        "mm" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        "in" => INCH,
        "ftdec" => 12.0 * INCH,
        _ => return None,
    })
}

pub fn is_metric(unit: &str) -> bool {
    matches!(unit, "mm" | "cm" | "m")
}

fn nz(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x }
}

/// `fmtLen(mm, units, { unit })`
pub fn fmt_len(mm: f64, units: &str, with_unit: bool) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    if units != "ftin"
        && let Some(f) = factor(units)
    {
        let value = mm / f;
        let digits: usize = if units == "mm" {
            if value.abs() < 10.0 { 1 } else { 0 }
        } else if units == "in" {
            3
        } else {
            2
        };
        let rounded = nz(str_num(&to_fixed(value, digits)));
        let mut out = num_str(rounded);
        if with_unit {
            out.push(' ');
            out.push_str(if units == "ftdec" { "ft" } else { units });
        }
        return out;
    }
    let neg = mm < 0.0;
    let mut sixteenths = crate::js::round(mm.abs() / INCH * 16.0);
    let ft = (sixteenths / 192.0).floor();
    sixteenths -= ft * 192.0;
    let inch = (sixteenths / 16.0).floor();
    let mut frac = sixteenths - inch * 16.0;
    let mut den = 16.0;
    while frac != 0.0 && frac % 2.0 == 0.0 {
        frac /= 2.0;
        den /= 2.0;
    }
    let whole = ft != 0.0 || inch != 0.0 || frac == 0.0;
    let mut in_text = if whole { num_str(inch) } else { String::new() };
    if frac != 0.0 {
        if whole {
            in_text.push(' ');
        }
        in_text.push_str(&format!("{}/{}", num_str(frac), num_str(den)));
    }
    in_text.push('"');
    let s = if ft != 0.0 { format!("{}'-{in_text}", num_str(ft)) } else { in_text };
    if neg && (ft != 0.0 || inch != 0.0 || frac != 0.0) { format!("-{s}") } else { s }
}

/// `unitMark(units)`
pub fn unit_mark(units: &str) -> &'static str {
    if units == "ftin" {
        ""
    } else if units == "ftdec" {
        "ft"
    } else {
        match units {
            "in" => "in",
            "mm" => "mm",
            "cm" => "cm",
            "m" => "m",
            _ => "",
        }
    }
}

/// `lenMark(mm, units)`
pub fn len_mark(mm: f64, units: &str) -> String {
    fmt_len(mm, units, units != "ftin")
}

fn group_fixed(s: &str, grouping: bool) -> String {
    if !grouping {
        return s.to_string();
    }
    let (sign, body) = match s.strip_prefix('-') {
        Some(b) => ("-", b),
        None => ("", s),
    };
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    let chars: Vec<char> = int.chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && (chars.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*c);
    }
    if frac.is_empty() { format!("{sign}{out}") } else { format!("{sign}{out}.{frac}") }
}

/// `coordNumber(mm, units)` (decimal feet for feet-inches; no grouping).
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
    let v = mm / factor(u).unwrap_or(1.0);
    let rounded = nz(str_num(&to_fixed(v, digits)));
    to_fixed(rounded, digits)
}

/// `fmtCoord(mm, units)`
pub fn fmt_coord(mm: f64, units: &str) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    format!("{} {}", coord_number(mm, units), unit_mark(if units == "ftin" { "ftdec" } else { units }))
}

pub fn small_mark(units: &str) -> &'static str {
    if units == "ftin" || units == "ftdec" {
        "in"
    } else if factor(units).is_some() {
        match units {
            "mm" => "mm",
            "cm" => "cm",
            "m" => "m",
            "in" => "in",
            _ => "mm",
        }
    } else {
        "mm"
    }
}

/// `smallNumber(mm, units)`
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
        _ => 2,
    };
    let t = if v.abs() < 0.5 * 10f64.powi(-i32::try_from(digits).unwrap_or(0)) { 0.0 } else { v };
    to_fixed(t, digits)
}

/// `pointText([x, y, z], units)`
pub fn point_text(p: [f64; 3], units: &str) -> String {
    format!(
        "({}, {}, {}) {}",
        coord_number(p[0], units),
        coord_number(p[1], units),
        coord_number(p[2], units),
        unit_mark(if units == "ftin" { "ftdec" } else { units })
    )
}

/// `fmtFine(mm, units)`
pub fn fmt_fine(mm: f64, units: &str) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    let u = if units == "ftin" { "in" } else { units };
    let v = str_num(&cc_m3d::js::to_precision(mm / factor(u).unwrap_or(1.0), 3));
    format!("{} {}", num_str(nz(v)), unit_mark(u))
}

fn area_params(units: &str) -> (&'static str, f64, usize) {
    let base = if units == "ftin" { "ftdec" } else { units };
    match base {
        "cm" => ("cm²", 100.0, 1),
        "m" => ("m²", 1e6, 2),
        "in" => ("in²", INCH * INCH, 1),
        "ftdec" => ("ft²", (12.0 * INCH) * (12.0 * INCH), 1),
        _ => ("mm²", 1.0, 0),
    }
}

fn vol_params(units: &str) -> (&'static str, f64, usize) {
    let base = if units == "ftin" { "ftdec" } else { units };
    match base {
        "cm" => ("cm³", 1000.0, 0),
        "m" => ("m³", 1e9, 2),
        "in" => ("in³", INCH * INCH * INCH, 0),
        "ftdec" => ("ft³", (12.0 * INCH) * (12.0 * INCH) * (12.0 * INCH), 1),
        _ => ("mm³", 1.0, 0),
    }
}

pub fn area_mark(units: &str) -> &'static str {
    area_params(units).0
}
pub fn vol_mark(units: &str) -> &'static str {
    vol_params(units).0
}

fn fmt_pow(params: (&'static str, f64, usize), v: f64, with_unit: Option<bool>) -> String {
    if !v.is_finite() {
        return String::new();
    }
    let (mark, f, digits) = params;
    let r = nz(str_num(&to_fixed(v / f, digits)));
    let fixed = to_fixed(r, digits);
    let out = group_fixed(&fixed, r.abs() >= 10000.0);
    if with_unit == Some(false) { out } else { format!("{out} {mark}") }
}

/// `fmtAreaMm2(mm2, units, unit)`
pub fn fmt_area_mm2(mm2: f64, units: &str, with_unit: Option<bool>) -> String {
    fmt_pow(area_params(units), mm2, with_unit)
}
/// `fmtVolMm3(mm3, units, unit)`
pub fn fmt_vol_mm3(mm3: f64, units: &str, with_unit: Option<bool>) -> String {
    fmt_pow(vol_params(units), mm3, with_unit)
}
/// `fmtM(m, units)`
pub fn fmt_m(m: f64, units: &str) -> String {
    len_mark(m * 1000.0, units)
}
/// `fmtM2(m2, units, unit)`
pub fn fmt_m2(m2: f64, units: &str, with_unit: Option<bool>) -> String {
    fmt_area_mm2(m2 * 1e6, units, with_unit)
}
/// `fmtM3(m3, units, unit)`
pub fn fmt_m3(m3: f64, units: &str, with_unit: Option<bool>) -> String {
    fmt_vol_mm3(m3 * 1e9, units, with_unit)
}

fn replace_caps(text: &str, rx: &Regex, mut f: impl FnMut(&regex::Captures, &str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    for cap in rx.captures_iter(text) {
        let Some(m) = cap.get(0) else { continue };
        if let Some(seg) = text.get(last..m.start()) {
            out.push_str(seg);
        }
        if let Some(rep) = f(&cap, text) {
            out.push_str(&rep);
        } else {
            out.push_str(m.as_str());
        }
        last = m.end();
    }
    if let Some(seg) = text.get(last..) {
        out.push_str(seg);
    }
    out
}

fn has_ft_mark(s: &str) -> bool {
    Regex::new(r#"\d\s?['"]"#).is_ok_and(|rx| rx.is_match(s))
}

/// `localizeLengths(text, units)`
pub fn localize_lengths(text: &str, units: &str) -> String {
    if has_ft_mark(text) {
        return text.to_string();
    }
    let Ok(rx) = Regex::new(r"(\d+(?:\.\d+)?) ?(mm|m)\b") else { return text.to_string() };
    replace_caps(text, &rx, |c, whole| {
        let m = c.get(0)?;
        let next = whole.get(m.end()..).and_then(|r| r.chars().next());
        if matches!(next, Some('²' | '³' | '/')) {
            return None;
        }
        let n = c.get(1).and_then(|x| x.as_str().parse::<f64>().ok())?;
        let u = c.get(2)?.as_str();
        Some(len_mark(n * if u == "m" { 1000.0 } else { 1.0 }, units))
    })
}

/// `localizeQuantities(text, units)`
pub fn localize_quantities(text: &str, units: &str) -> String {
    if has_ft_mark(text) {
        return text.to_string();
    }
    let Ok(rx) = Regex::new(r"(-?\d+(?:\.\d+)?) ?(mm|m)(²|³)?") else { return text.to_string() };
    replace_caps(text, &rx, |c, whole| {
        let m = c.get(0)?;
        let next = whole.get(m.end()..).and_then(|r| r.chars().next());
        if next.is_some_and(|ch| ch.is_ascii_alphabetic() || matches!(ch, '/' | '²' | '³')) {
            return None;
        }
        let n = c.get(1).and_then(|x| x.as_str().parse::<f64>().ok())?;
        let u = c.get(2)?.as_str();
        let pow = c.get(3).map(|x| x.as_str());
        if pow.is_none() {
            return Some(len_mark(n * if u == "m" { 1000.0 } else { 1.0 }, units));
        }
        if u == "mm" {
            return None;
        }
        Some(if pow == Some("²") { fmt_m2(n, units, None) } else { fmt_m3(n, units, None) })
    })
}

/// A paper size (portrait, mm): `PAPER_MM` of display-units.js.
pub fn paper_mm(key: &str) -> Option<[f64; 2]> {
    Some(match key {
        "letter" => [215.9, 279.4],
        "a4" => [210.0, 297.0],
        "tabloid" => [279.4, 431.8],
        "archd" => [609.6, 914.4],
        "a3" => [297.0, 420.0],
        "a1" => [594.0, 841.0],
        "a2" => [420.0, 594.0],
        "a0" => [841.0, 1189.0],
        "archc" => [457.2, 609.6],
        "arche" => [914.4, 1219.2],
        "ansic" => [431.8, 558.8],
        "ansid" => [558.8, 863.6],
        "ansie" => [863.6, 1117.6],
        _ => return None,
    })
}

/// `fmtPaper(wMm, hMm, units)`
pub fn fmt_paper(w_mm: f64, h_mm: f64, units: &str) -> String {
    if !w_mm.is_finite() || !h_mm.is_finite() {
        return String::new();
    }
    let u = if units == "ftin" { "in" } else { units };
    let digits: usize = match u {
        "mm" => 1,
        "cm" => 1,
        "m" => 3,
        "in" => 2,
        "ftdec" => 3,
        _ => 1,
    };
    let f = factor(u).unwrap_or(1.0);
    let n = |v: f64| num_str(nz(str_num(&to_fixed(v / f, digits))));
    format!("{} × {} {}", n(w_mm), n(h_mm), unit_mark(u))
}

/// `paperLabel(name, key, units)`
pub fn paper_label(name: &str, key: &str, units: &str) -> String {
    match paper_mm(key) {
        Some([w, h]) => format!("{name} · {}", fmt_paper(w, h, units)),
        None => name.to_string(),
    }
}

/// `crsUnitNote(units, crsUnit)`
pub fn crs_unit_note(units: &str, crs_unit: Option<&str>) -> Option<String> {
    let crs = crs_unit?;
    if crs.is_empty() {
        return None;
    }
    let lower = crs.to_lowercase();
    let c = if lower.contains("us") {
        "us-ft".to_string()
    } else if lower.starts_with("ft") || lower.starts_with("foot") || lower.starts_with("feet") {
        "ft".to_string()
    } else if lower.starts_with('m') {
        "m".to_string()
    } else {
        crs.to_string()
    };
    let mine = if units == "m" {
        "m"
    } else if units == "ftin" || units == "ftdec" {
        "ft"
    } else {
        units
    };
    if c == mine { None } else { Some(c) }
}

pub const FRACTION_STEPS: [u32; 6] = [2, 4, 8, 16, 32, 64];

fn steps_in(mm: f64, step: f64) -> f64 {
    mm.abs() / INCH * step
}

fn slack(mm: f64) -> f64 {
    5e-5 + mm.abs() * 2e-7
}

/// `onStep(mm, step)`: is this length a whole number of 1/step inch?
pub fn on_step(mm: f64, step: u32) -> bool {
    let st = f64::from(step);
    let s = steps_in(mm, st);
    (s - crate::js::round(s)).abs() <= steps_in(slack(mm), st)
}

fn unsigned(s: &str) -> String {
    if let Some(rest) = s.strip_prefix('-')
        && !rest.is_empty()
        && rest.chars().all(|c| c == '0' || c == '.')
    {
        return rest.to_string();
    }
    s.to_string()
}

/// Options of `fmtShop`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShopOpts {
    /// "mm", "in" or "ftin"
    pub unit: String,
    /// "decimal" or "fraction" (inches only)
    pub style: String,
    /// fraction steps 2, 4, 8, 16, 32 or 64
    pub step: u32,
    pub dec: Option<u8>,
}

impl Default for ShopOpts {
    fn default() -> Self {
        ShopOpts { unit: "mm".into(), style: "decimal".into(), step: 16, dec: None }
    }
}

/// `fmtShop(mm, { unit, style, step, dec })` (0.14 MW.256).
pub fn fmt_shop(mm: f64, o: &ShopOpts) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    if o.unit != "in" && o.unit != "ftin" {
        return match o.dec {
            Some(d) => unsigned(&to_fixed(mm, usize::from(d))),
            None => {
                let r = nz(str_num(&to_fixed(mm, 2)));
                num_str(r)
            }
        };
    }
    if o.style != "fraction" {
        let d = usize::from(o.dec.unwrap_or(3));
        if o.unit == "in" {
            return unsigned(&to_fixed(mm / INCH, d));
        }
        let total = nz(str_num(&to_fixed(mm.abs() / INCH, d)));
        let ft = (total / 12.0).floor();
        let sign = if mm < 0.0 && total != 0.0 { "-" } else { "" };
        let ft_part = if ft != 0.0 { format!("{}'-", num_str(ft)) } else { String::new() };
        return format!("{sign}{ft_part}{}\"", to_fixed(total - ft * 12.0, d));
    }
    let den0 = if FRACTION_STEPS.contains(&o.step) { f64::from(o.step) } else { 16.0 };
    let mut n = (steps_in(mm, den0) + 0.5 + steps_in(slack(mm), den0)).floor();
    let sign = if mm < 0.0 && n != 0.0 { "-" } else { "" };
    let ft = if o.unit == "ftin" { (n / (12.0 * den0)).floor() } else { 0.0 };
    n -= ft * 12.0 * den0;
    let whole = (n / den0).floor();
    let mut num = n - whole * den0;
    let mut den = den0;
    while num != 0.0 && num % 2.0 == 0.0 {
        num /= 2.0;
        den /= 2.0;
    }
    let show_whole = ft != 0.0 || whole != 0.0 || num == 0.0;
    let mut inches = if show_whole { num_str(whole) } else { String::new() };
    if num != 0.0 {
        if show_whole {
            inches.push(' ');
        }
        inches.push_str(&format!("{}/{}", num_str(num), num_str(den)));
    }
    inches.push('"');
    let ft_part = if ft != 0.0 { format!("{}'-", num_str(ft)) } else { String::new() };
    format!("{sign}{ft_part}{inches}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lengths_and_quantities_as_the_js() {
        assert_eq!(fmt_len(100.0, "mm", false), "100");
        assert_eq!(len_mark(100.0, "mm"), "100 mm");
        assert_eq!(len_mark(100.0, "cm"), "10 cm");
        assert_eq!(len_mark(1000.0, "m"), "1 m");
        assert_eq!(fmt_len(1000.0, "ftin", false), "3'-3 3/8\"");
        assert_eq!(len_mark(1000.0, "ftin"), "3'-3 3/8\"");
        assert_eq!(len_mark(25.4, "in"), "1 in");
        assert_eq!(len_mark(304.8, "ftdec"), "1 ft");
        assert_eq!(len_mark(-304.8, "ftin"), "-1'-0\"");
        assert_eq!(len_mark(123.4, "mm"), "123 mm");
        assert_eq!(len_mark(5.0, "mm"), "5 mm");
        assert_eq!(fmt_area_mm2(1e6, "m", None), "1.00 m²");
        assert_eq!(fmt_area_mm2(1e6, "ftin", None), "10.8 ft²");
        assert_eq!(fmt_vol_mm3(1e9, "m", None), "1.00 m³");
        assert_eq!(fmt_m(1.5, "m"), "1.5 m");
        assert_eq!(fmt_m2(2.0, "ftin", None), "21.5 ft²");
        assert_eq!(fmt_m3(3.0, "m", None), "3.00 m³");
        assert_eq!(coord_number(1000.0, "ftin"), "3.281");
        assert_eq!(fmt_coord(1000.0, "ftin"), "3.281 ft");
        assert_eq!(small_number(5.0, "ftin"), "0.197");
        assert_eq!(point_text([100.0, 200.0, 300.0], "m"), "(0.100, 0.200, 0.300) m");
        assert_eq!(fmt_fine(0.1234, "ftin"), "0.00486 in");
        assert_eq!(localize_lengths("at least 10 mm thick", "ftin"), "at least 3/8\" thick");
        assert_eq!(localize_lengths("up to 12 m", "mm"), "up to 12000 mm");
        assert_eq!(
            localize_quantities("room 4.2 m wall 300 mm area 24 m² vol 60 m³ rate 5 W/m²", "ftin"),
            "room 13'-9 3/8\" wall 11 13/16\" area 258.3 ft² vol 2118.9 ft³ rate 5 W/m²"
        );
        assert_eq!(paper_label("Letter", "letter", "in"), "Letter · 8.5 × 11 in");
        assert_eq!(crs_unit_note("m", Some("ft")), Some("ft".into()));
        assert_eq!(crs_unit_note("ftin", Some("ft")), None);
    }

    #[test]
    fn shop_figures_as_the_js() {
        let f =
            |v: f64, u: &str, st: &str, step: u32, dec: Option<u8>| fmt_shop(v, &ShopOpts { unit: u.into(), style: st.into(), step, dec });
        assert_eq!(f(50.8, "mm", "decimal", 16, None), "50.8");
        assert_eq!(f(50.8, "in", "fraction", 16, None), "2\"");
        assert_eq!(f(12.7, "in", "fraction", 16, None), "1/2\"");
        assert_eq!(f(304.8, "ftin", "fraction", 16, None), "1'-0\"");
        assert_eq!(f(-12.7, "in", "fraction", 16, None), "-1/2\"");
        assert_eq!(f(10.0, "in", "decimal", 16, Some(3)), "0.394");
        assert_eq!(f(100.0, "ftin", "decimal", 16, Some(2)), "3.94\"");
        assert!(on_step(12.7, 16));
        assert!(!on_step(12.75, 16));
    }
}
