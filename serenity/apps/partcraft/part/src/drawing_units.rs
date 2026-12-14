//! drawing-units.js (0.14 MW.256): the unit a drawing and Measure show lengths in. DOM-free. Everything stays
//! millimeters; only the words change (`display-units.js` `fmtShop`).
//!
//!   units = { unit: 'mm' | 'in' | 'ftin', style?: 'fraction', step?: 2..64, dual?: true }
//!
//! `drawing.units` is the choice for every sheet of a drawing (absent = millimeters); a dimension's own `units`
//! replaces it for that dimension. part.measureUnits / assembly.measureUnits is Measure's choice. `dual` adds the
//! other unit in square brackets (inches beside millimeters, millimeters beside inches).

use crate::display_units::{FRACTION_STEPS, INCH, fmt_shop, on_step};
use crate::js;
use serde_json::Value;

pub use crate::display_units::FRACTION_STEPS as STEPS;

/// The choices a person is offered.
pub const CHOICES: [&str; 4] = ["mm", "in", "infrac", "ftin"];

/// A saved units object (checked and tidied by [`read_units`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Units {
    pub unit: String,
    pub style: Option<String>,
    pub step: Option<u32>,
    pub dual: bool,
}

impl Units {
    /// Plain millimeters.
    pub fn mm() -> Units {
        Units { unit: "mm".into(), style: None, step: None, dual: false }
    }
    /// The object as the JS holds it: `{ unit, style?, step?, dual? }`.
    pub fn to_json(&self) -> Value {
        let mut o = crate::jv::obj(vec![("unit", self.unit.as_str().into())]);
        if let Some(s) = &self.style {
            crate::jv::set(&mut o, "style", s.as_str().into());
        }
        if let Some(s) = self.step {
            crate::jv::set(&mut o, "step", Value::from(s));
        }
        if self.dual {
            crate::jv::set(&mut o, "dual", true.into());
        }
        o
    }
}

/// `readUnits(v)`: a saved units object checked and tidied → a new object, or none when it is not one.
pub fn read_units(v: Option<&Value>) -> Option<Units> {
    let v = v?;
    let o = v.as_object()?;
    let unit = o.get("unit").and_then(Value::as_str)?;
    if !matches!(unit, "mm" | "in" | "ftin") {
        return None;
    }
    if let Some(style) = o.get("style")
        && !matches!(style.as_str(), Some("decimal" | "fraction"))
    {
        return None;
    }
    let mut step_out: Option<u32> = None;
    if let Some(step) = o.get("step") {
        let n = step.as_f64()?;
        if !n.is_finite() || n.fract() != 0.0 {
            return None;
        }
        let n = js::idx(n)?;
        let n = u32::try_from(n).ok()?;
        if !FRACTION_STEPS.contains(&n) {
            return None;
        }
        step_out = Some(n);
    }
    let mut out = Units { unit: unit.to_string(), style: None, step: None, dual: false };
    if unit != "mm" && o.get("style").and_then(Value::as_str) == Some("fraction") {
        out.style = Some("fraction".into());
        out.step = Some(step_out.unwrap_or(16));
    }
    if o.get("dual") == Some(&Value::Bool(true)) {
        out.dual = true;
    }
    Some(out)
}

/// `isInch(u)`.
pub fn is_inch(u: Option<&Units>) -> bool {
    u.is_some_and(|u| u.unit == "in" || u.unit == "ftin")
}

fn is_fraction(u: Option<&Units>) -> bool {
    is_inch(u) && u.is_some_and(|u| u.style.as_deref() == Some("fraction"))
}

/// `choiceOf(u)`.
pub fn choice_of(u: Option<&Units>) -> &'static str {
    match u {
        None => "mm",
        Some(u) if u.unit == "mm" => "mm",
        Some(u) if u.unit == "ftin" => "ftin",
        Some(u) if u.style.as_deref() == Some("fraction") => "infrac",
        Some(_) => "in",
    }
}

/// `unitsFor(choice, step, dual)`.
pub fn units_for(choice: &str, step: u32, dual: bool) -> Units {
    let mut u = match choice {
        "in" => Units { unit: "in".into(), style: None, step: None, dual: false },
        "infrac" => Units { unit: "in".into(), style: Some("fraction".into()), step: Some(step), dual: false },
        "ftin" => Units { unit: "ftin".into(), style: Some("fraction".into()), step: Some(step), dual: false },
        _ => Units::mm(),
    };
    if dual {
        u.dual = true;
    }
    u
}

/// `plain(u)`: plain millimeters, as every drawing was before: none; else the units.
pub fn plain(u: Option<&Units>) -> Option<Units> {
    match u {
        Some(u) if u.unit != "mm" || u.dual => Some(u.clone()),
        _ => None,
    }
}

/// Is a raw units value something other than plain millimeters? (The JS `plain` on a stored object.)
fn plain_value(v: Option<&Value>) -> bool {
    let Some(Value::Object(o)) = v else { return false };
    let unit = o.get("unit").and_then(Value::as_str).unwrap_or("mm");
    unit != "mm" || o.get("dual") == Some(&Value::Bool(true))
}

/// `drawingUsesUnits(d)`: does this drawing show anything other than plain millimeters?
pub fn drawing_uses_units(d: Option<&Value>) -> bool {
    let Some(d) = d else { return false };
    if plain_value(d.get("units")) {
        return true;
    }
    d.get("dims").and_then(Value::as_array).is_some_and(|dims| dims.iter().any(|m| plain_value(m.get("units"))))
}

/// The result of [`units_of_dim`].
#[derive(Clone, Debug)]
pub struct DimUnits {
    /// The units to draw with; none = plain millimeters.
    pub units: Option<Units>,
    /// Its unit is not the sheet's family: say which.
    pub mark: bool,
}

/// `unitsOfDim(drawing, m)`: a dimension's units → { units (none = plain millimeters), mark }.
pub fn units_of_dim(drawing: Option<&Value>, m: Option<&Value>) -> DimUnits {
    let sheet = drawing.and_then(|d| read_units(d.get("units")));
    let own = m.and_then(|x| read_units(x.get("units")));
    let u = own.clone().or_else(|| sheet.clone());
    let mark = own.is_some() && is_inch(own.as_ref()) != is_inch(sheet.as_ref());
    if mark { DimUnits { units: u, mark: true } } else { DimUnits { units: plain(u.as_ref()), mark: false } }
}

fn mm_words(mm: f64, dec: Option<u32>) -> String {
    fmt_shop(mm, "mm", "decimal", None, dec)
}
fn in_words(mm: f64, u: &Units, dec: Option<u32>) -> String {
    fmt_shop(mm, &u.unit, u.style.as_deref().unwrap_or("decimal"), u.step, dec)
}

/// The options of [`figure`].
#[derive(Clone, Copy, Debug, Default)]
pub struct FigureOpts<'a> {
    /// The dimension's own decimals.
    pub dec: Option<u32>,
    /// A sign in front: 'R', 'Ø'.
    pub sym: &'a str,
    /// Say the unit of a bare number.
    pub mark: bool,
    /// A fraction may not round it (used under a tolerance).
    pub exact: bool,
}

/// `figure(mm, u, opts)`: one length as a figure, e.g. "Ø0.500 [Ø12.7]".
pub fn figure(mm: f64, u: Option<&Units>, o: FigureOpts) -> String {
    let sym = o.sym;
    if !is_inch(u) {
        let mut main = format!("{sym}{}", mm_words(mm, o.dec));
        if o.mark {
            main.push_str(" mm");
        }
        if u.is_some_and(|x| x.dual) {
            return format!("{main} [{sym}{}]", fmt_shop(mm, "in", "decimal", None, None));
        }
        return main;
    }
    let mut words = if is_fraction(u) && o.exact && !on_step(mm, u.and_then(|x| x.step).unwrap_or(16)) {
        let unit = u.map(|x| x.unit.as_str()).unwrap_or("in");
        format!("{}{}", fmt_shop(mm, unit, "decimal", None, Some(4)), if unit == "in" { "\"" } else { "" })
    } else if let Some(x) = u {
        in_words(mm, x, o.dec)
    } else {
        String::new()
    };
    if o.mark && !is_fraction(u) {
        words.push('"');
    }
    if u.is_some_and(|x| x.dual) { format!("{sym}{words} [{sym}{}]", mm_words(mm, None)) } else { format!("{sym}{words}") }
}

fn is_zero(s: &str) -> bool {
    !s.chars().any(|c| ('1'..='9').contains(&c))
}

/// `tolInch(mm)`: a tolerance or a limit in inches: four decimals, three when the fourth is a zero, more when it
/// would read zero.
fn tol_inch(mm: f64) -> String {
    let v = mm / INCH;
    let mut s = js::to_fixed(v, 4);
    if mm.abs() > 1e-9 && is_zero(&s) {
        s = js::to_fixed(v, 6);
    }
    // /\.\d{3}0$/
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    if n >= 5
        && chars.get(n.saturating_sub(5)) == Some(&'.')
        && chars.get(n.saturating_sub(1)) == Some(&'0')
        && chars.get(n.saturating_sub(2)).is_some_and(|c| c.is_ascii_digit())
        && chars.get(n.saturating_sub(3)).is_some_and(|c| c.is_ascii_digit())
        && chars.get(n.saturating_sub(4)).is_some_and(|c| c.is_ascii_digit())
    {
        s = chars.get(..n.saturating_sub(1)).unwrap_or(&[]).iter().collect();
    }
    s
}

fn trim4(v: f64) -> String {
    js::num_str(js::fixed_num(v, 4) + 0.0)
}

/// `tolWords(mm, u, { signed })`: a size tolerance (always decimal, also beside fractions) → [primary words, words
/// of the other unit or none].
pub fn tol_words(mm: f64, u: Option<&Units>, signed: bool) -> (String, Option<String>) {
    let sign = if signed && mm > 5e-7 { "+" } else { "" };
    let zero = mm.abs() < 5e-7;
    let inch = if zero { "0".to_string() } else { format!("{sign}{}{}", tol_inch(mm), if is_fraction(u) { "\"" } else { "" }) };
    let metric = if zero { "0".to_string() } else { format!("{sign}{}", trim4(mm)) };
    let dual = u.is_some_and(|x| x.dual);
    if is_inch(u) { (inch, if dual { Some(metric) } else { None }) } else { (metric, if dual { Some(inch) } else { None }) }
}

/// `limitWords(hi, lo, u, sym)`: the two limits of a toleranced size → [upper, lower], each with the other unit in
/// brackets when dual.
pub fn limit_words(hi: f64, lo: f64, u: Option<&Units>, sym: &str) -> Vec<String> {
    let mut a = tol_inch(hi);
    let mut b = tol_inch(lo);
    let decs = |s: &str| s.split_once('.').map(|(_, f)| f.chars().count()).unwrap_or(0);
    let n = decs(&a).max(decs(&b));
    a = format!("{}{}", js::to_fixed(hi / INCH, n), if is_fraction(u) { "\"" } else { "" });
    b = format!("{}{}", js::to_fixed(lo / INCH, n), if is_fraction(u) { "\"" } else { "" });
    let inch = [a, b];
    let metric = [trim4(hi), trim4(lo)];
    let (main, other) = if is_inch(u) { (inch, metric) } else { (metric, inch) };
    let dual = u.is_some_and(|x| x.dual);
    main.iter()
        .enumerate()
        .map(|(i, w)| {
            let o = other.get(i).map(String::as_str).unwrap_or("");
            if dual { format!("{sym}{w} [{sym}{o}]") } else { format!("{sym}{w}") }
        })
        .collect()
}

/// `roundedFrom(mm, u)`: what a fraction rounded away: the length in decimal inches and millimeters, or none when
/// the figure states it exactly.
pub fn rounded_from(mm: f64, u: Option<&Units>) -> Option<(String, String)> {
    if !is_fraction(u) || on_step(mm, u.and_then(|x| x.step).unwrap_or(16)) {
        return None;
    }
    Some((js::num_str(js::fixed_num(mm / INCH, 5)), js::num_str(js::fixed_num(mm, 4))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frac() -> Units {
        Units { unit: "in".into(), style: Some("fraction".into()), step: Some(16), dual: false }
    }
    fn dec() -> Units {
        Units { unit: "in".into(), style: None, step: None, dual: false }
    }

    #[test]
    fn reading_and_choices() {
        assert_eq!(read_units(Some(&serde_json::json!({"unit":"in","style":"fraction","step":16}))), Some(frac()));
        assert_eq!(read_units(Some(&serde_json::json!({"unit":"in"}))), Some(dec()));
        assert_eq!(read_units(Some(&serde_json::json!({"unit":"in","style":"decimal"}))), Some(dec()));
        assert_eq!(read_units(Some(&serde_json::json!({"unit":"ftin","style":"fraction"}))).and_then(|u| u.step), Some(16));
        assert_eq!(read_units(Some(&serde_json::json!({"unit":"mm","style":"fraction","step":16}))), Some(Units::mm()));
        assert_eq!(read_units(Some(&serde_json::json!({"unit":"mm","dual":true}))).map(|u| u.dual), Some(true));
        assert_eq!(read_units(Some(&serde_json::json!({"unit":"zz"}))), None);
        assert_eq!(read_units(Some(&serde_json::json!({"unit":"in","style":"weird"}))), None);
        assert_eq!(read_units(Some(&serde_json::json!({"unit":"in","step":15}))), None);
        assert_eq!(read_units(Some(&serde_json::json!({"unit":"in","step":0}))), None);
        assert_eq!(read_units(None), None);
        assert_eq!(read_units(Some(&serde_json::json!("in"))), None);
        assert_eq!(choice_of(None), "mm");
        assert_eq!(choice_of(Some(&Units::mm())), "mm");
        assert_eq!(choice_of(Some(&dec())), "in");
        assert_eq!(choice_of(Some(&frac())), "infrac");
        assert_eq!(choice_of(Some(&units_for("ftin", 16, false))), "ftin");
        assert_eq!(units_for("mm", 16, false), Units::mm());
        assert!(units_for("in", 16, true).dual);
        assert!(plain(Some(&Units::mm())).is_none());
        assert!(plain(Some(&dec())).is_some());
        assert!(plain(Some(&units_for("mm", 16, true))).is_some());
        assert!(drawing_uses_units(Some(&serde_json::json!({"units":{"unit":"in"}}))));
        assert!(!drawing_uses_units(Some(&serde_json::json!({"units":{"unit":"mm"}}))));
        assert!(drawing_uses_units(Some(&serde_json::json!({"dims":[{"units":{"unit":"in"}}]}))));
        assert!(!drawing_uses_units(None));
        // a dimension's own units, and the mark when its family differs from the sheet's
        let d = serde_json::json!({"units":{"unit":"in"}});
        let m = serde_json::json!({"units":{"unit":"in","style":"fraction","step":16}});
        let r = units_of_dim(Some(&d), Some(&m));
        assert!(!r.mark);
        assert_eq!(r.units, Some(frac()));
        let m2 = serde_json::json!({"units":{"unit":"mm"}});
        let r = units_of_dim(Some(&d), Some(&m2));
        assert!(r.mark);
        assert_eq!(r.units, Some(Units::mm()));
        let r = units_of_dim(Some(&d), None);
        assert!(!r.mark);
        assert_eq!(r.units, Some(dec()));
    }

    #[test]
    fn figures_tolerances_and_rounding() {
        assert_eq!(figure(25.4, Some(&dec()), FigureOpts::default()), "1.000");
        assert_eq!(figure(25.4, None, FigureOpts::default()), "25.4");
        assert_eq!(figure(25.4, Some(&Units::mm()), FigureOpts { mark: true, ..FigureOpts::default() }), "25.4 mm");
        assert_eq!(figure(25.4, Some(&frac()), FigureOpts { sym: "Ø", ..FigureOpts::default() }), "Ø1\"");
        let dual = Units { unit: "in".into(), style: Some("fraction".into()), step: Some(16), dual: true };
        assert_eq!(figure(12.7, Some(&dual), FigureOpts::default()), "1/2\" [12.7]");
        assert_eq!(figure(10.0, Some(&frac()), FigureOpts::default()), "3/8\"");
        assert_eq!(figure(10.0, Some(&frac()), FigureOpts { exact: true, ..FigureOpts::default() }), "0.3937\"");
        assert_eq!(figure(10.0, Some(&dec()), FigureOpts { mark: true, ..FigureOpts::default() }), "0.394\"");
        let mm = Units::mm();
        assert_eq!(tol_words(0.05, Some(&dec()), false), ("0.002".into(), None));
        assert_eq!(tol_words(0.05, Some(&frac()), false), ("0.002\"".into(), None));
        assert_eq!(tol_words(0.0254, Some(&frac()), true), ("+0.001\"".into(), None));
        assert_eq!(tol_words(0.0, Some(&frac()), false), ("0".into(), None));
        assert_eq!(tol_words(0.05, Some(&mm), false), ("0.05".into(), None));
        let dualmm = Units { unit: "mm".into(), style: None, step: None, dual: true };
        assert_eq!(tol_words(0.05, Some(&dualmm), false), ("0.05".into(), Some("0.002".into())));
        assert_eq!(limit_words(25.4, 24.4, Some(&dec()), ""), ["1.0000", "0.9606"]);
        assert_eq!(limit_words(25.4, 24.4, Some(&dec()), "Ø"), ["Ø1.0000", "Ø0.9606"]);
        assert_eq!(limit_words(12.7, 12.5, Some(&frac()), ""), ["0.5000\"", "0.4921\""]);
        assert_eq!(rounded_from(10.0, Some(&frac())), Some(("0.3937".into(), "10".into())));
        assert_eq!(rounded_from(25.4, Some(&frac())), None);
        assert_eq!(rounded_from(10.0, Some(&dec())), None);
        assert_eq!(STEPS, FRACTION_STEPS);
        assert_eq!(CHOICES, ["mm", "in", "infrac", "ftin"]);
    }
}
