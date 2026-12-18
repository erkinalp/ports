//! part-units.js — the unit a part shows and takes sizes in (0.14 MW.358). DOM-free. Everything stays millimeters
//! inside; this is the one funnel the size boxes, the sketch dimension box and its labels, and the parameter list go
//! through.
//!
//!   part.sizeUnits = { unit: 'mm' | 'in' | 'ftin', style?: 'fraction', step?: 2..64 }  (absent = millimeters; no file
//!   version: it changes no geometry, an older reader ignores the key and shows millimeters)
//!
//!   [`show`] / [`read`] / [`label`] with the part's units; [`PartUnits`] is the JS module's active unit (the unit
//!   the boxes follow now) as a value the caller keeps; [`last_units`] / [`remember_text`] / [`start_in`] the
//!   last unit picked for a new part (the caller keeps the text in its settings).

use crate::display_units::{INCH, fmt_shop};
use crate::drawing_units::{Units, choice_of as du_choice_of, plain, read_units};
use crate::js;
use crate::jv;
use crate::typed_size::{SizeValue, read_size};
use serde_json::Value;

/// The storage key the JS keeps the last unit under.
pub const LAST_UNITS_KEY: &str = "partcraft.lastUnits";

/// The JS module's `active`: the unit the boxes follow now.
#[derive(Clone, Debug, Default)]
pub struct PartUnits {
    pub active: Option<Units>,
}

impl PartUnits {
    /// `useUnits(u)`: a raw units value → the plain units now in effect (none = millimeters).
    pub fn use_units(&mut self, raw: Option<&Value>) -> Option<Units> {
        self.active = plain(read_units(raw).as_ref());
        self.active.clone()
    }
    /// `use(part)`.
    pub fn use_part(&mut self, part: &Value) -> Option<Units> {
        self.use_units(part.get("sizeUnits"))
    }
    /// `current()`.
    pub fn current(&self) -> Option<&Units> {
        self.active.as_ref()
    }
    /// `show(mm, kind)` in the active unit.
    pub fn show(&self, mm: f64, kind: &str) -> String {
        show(mm, kind, self.active.as_ref())
    }
    /// `read(text, kind)` in the active unit.
    pub fn read(&self, text: &str, kind: &str) -> Result<SizeValue, String> {
        read(text, kind, self.active.as_ref())
    }
    /// `label(mm)` in the active unit.
    pub fn label(&self, mm: f64) -> Option<String> {
        label(mm, self.active.as_ref())
    }
}

/// `show(mm, kind, u)`: a number for a size box. A length in inches is decimal (up to 4 places, trailing zeros
/// trimmed) or a fraction; other kinds as they are.
pub fn show(mm: f64, kind: &str, u: Option<&Units>) -> String {
    if !mm.is_finite() {
        return String::new();
    }
    let Some(u) = u else {
        return js::num_str(js::fixed_num(mm, 6));
    };
    if kind != "length" {
        return js::num_str(js::fixed_num(mm, 6));
    }
    // a fraction is the nearest step; the part keeps its exact size until the box is edited
    if u.style.as_deref() == Some("fraction") {
        return fmt_shop(mm, &u.unit, "fraction", u.step, None);
    }
    if u.unit == "ftin" {
        return fmt_shop(mm, "ftin", "decimal", u.step, Some(3));
    }
    js::num_str(js::fixed_num(mm / INCH, 4))
}

/// `read(text, kind, u)`: [`read_size`] with a bare number taken in the part's unit; a number with a unit is taken as
/// typed.
pub fn read(text: &str, kind: &str, u: Option<&Units>) -> Result<SizeValue, String> {
    let t = js::trim(text);
    match u {
        Some(_) if kind == "length" => read_size(t, kind, INCH),
        _ => read_size(t, kind, 1.0),
    }
}

/// `label(mm, u)`: a length drawn on a sketch — inches carry ", millimeters stay as the number alone; none with
/// no units.
pub fn label(mm: f64, u: Option<&Units>) -> Option<String> {
    let u = u?;
    let s = show(mm, "length", Some(u));
    if u.style.as_deref() == Some("fraction") || u.unit == "ftin" { Some(s) } else { Some(format!("{s}\"")) }
}

/// `unitsFor(choice, step)`: the unit's choices for the Part units box → a units object (none = millimeters).
pub fn units_for(choice: &str, step: u32) -> Option<Units> {
    match choice {
        "in" => Some(Units { unit: "in".into(), style: None, step: None, dual: false }),
        "infrac" => Some(Units { unit: "in".into(), style: Some("fraction".into()), step: Some(step), dual: false }),
        "ftin" => Some(Units { unit: "ftin".into(), style: Some("fraction".into()), step: Some(step), dual: false }),
        _ => None,
    }
}

/// `choiceOf(u)`.
pub fn choice_of(u: Option<&Units>) -> &'static str {
    du_choice_of(u)
}

/// `lastUnits()`: the stored text → the unit picked last (none = millimeters).
pub fn last_units(saved: Option<&str>) -> Option<Units> {
    let saved = saved?;
    let v = serde_json::from_str::<Value>(saved).ok()?;
    let u = read_units(Some(&v))?;
    if u.unit == "mm" { None } else { Some(u) }
}

/// `rememberUnits(u)`: the JSON text to store for a unit picked last (millimeters is `{"unit":"mm"}`).
pub fn remember_text(u: Option<&Units>) -> String {
    let v = match u {
        Some(x) if x.unit != "mm" => x.to_json(),
        _ => jv::obj(vec![("unit", "mm".into())]),
    };
    serde_json::to_string(&v).unwrap_or_else(|_| "{\"unit\":\"mm\"}".to_string())
}

/// `startIn(part)`: a new part starts in the unit picked last.
pub fn start_in(part: &mut Value, saved: Option<&str>) {
    match last_units(saved) {
        Some(u) => jv::set(part, "sizeUnits", u.to_json()),
        None => {
            if let Some(o) = part.as_object_mut() {
                o.remove("sizeUnits");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing_units::read_units;

    fn frac() -> Units {
        read_units(Some(&serde_json::json!({"unit":"in","style":"fraction","step":16}))).unwrap_or_else(Units::mm)
    }
    fn dec() -> Units {
        read_units(Some(&serde_json::json!({"unit":"in"}))).unwrap_or_else(Units::mm)
    }
    fn ftin() -> Units {
        read_units(Some(&serde_json::json!({"unit":"ftin","style":"fraction","step":16}))).unwrap_or_else(Units::mm)
    }
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn show_and_read_round_trip_in_every_unit() {
        for (u, name) in [(frac(), "fraction"), (dec(), "decimal"), (ftin(), "ftin")] {
            for mm in [0.0, 25.4, 38.1, 50.8, 12.7, 6.35, 304.8, 914.4] {
                let text = show(mm, "length", Some(&u));
                let back = read(&text, "length", Some(&u));
                assert!(back.as_ref().is_ok_and(|b| near(b.value, mm)), "{name}: {mm} → {text} → {back:?}");
            }
            assert!(read("2", "length", Some(&u)).is_ok_and(|v| v.value == 50.8), "{name}: bare 2 is two inches");
            assert!(read("1 1/2", "length", Some(&u)).is_ok_and(|v| v.value == 38.1), "{name}: 1 1/2");
            assert!(read("0.5", "length", Some(&u)).is_ok_and(|v| v.value == 12.7), "{name}: 0.5");
            assert!(read("10mm", "length", Some(&u)).is_ok_and(|v| v.value == 10.0), "{name}: 10mm is exact");
            assert!(read("3/8in", "length", Some(&u)).is_ok_and(|v| v.value == 9.525), "{name}: 3/8in");
            assert!(read("1in + 2", "length", Some(&u)).is_ok_and(|v| v.value == 76.2), "{name}: 1in + 2");
            assert!(read("2*3", "length", Some(&u)).is_ok_and(|v| v.value == 152.4), "{name}: 2*3");
            assert!(read("90", "angle", Some(&u)).is_ok_and(|v| v.value == 90.0), "{name}: angles are not scaled");
            assert!(read("4", "count", Some(&u)).is_ok_and(|v| v.value == 4.0), "{name}: counts are not scaled");
        }
        assert!(read("2", "length", None).is_ok_and(|v| v.value == 2.0));
        assert!(read("2in", "length", None).is_ok_and(|v| v.value == 50.8));
        let step64 = Units { unit: "in".into(), style: Some("fraction".into()), step: Some(64), dual: false };
        assert_eq!(show(10.0, "length", Some(&step64)), "25/64\"");
        assert_eq!(show(10.0, "length", Some(&dec())), "0.3937");
        assert_eq!(show(25.4, "angle", Some(&dec())), "25.4");
        assert_eq!(label(50.8, Some(&frac())).as_deref(), Some("2\""));
        assert_eq!(label(50.8, Some(&dec())).as_deref(), Some("2\""));
        assert_eq!(label(5.0, None), None);
        assert!(read("2\"", "length", Some(&frac())).is_ok_and(|v| v.value == 50.8));
        assert_eq!(choice_of(Some(&frac())), "infrac");
        assert!(units_for("mm", 16).is_none());
        assert_eq!(units_for("in", 16), Some(dec()));
        assert_eq!(units_for("infrac", 16), Some(frac()));
        assert_eq!(units_for("ftin", 16), Some(ftin()));
    }

    #[test]
    fn active_unit_and_the_last_unit() {
        let mut pu = PartUnits::default();
        let part = serde_json::json!({"sizeUnits":{"unit":"in","style":"fraction","step":16}});
        assert_eq!(pu.use_part(&part), Some(frac()));
        assert_eq!(pu.current(), Some(&frac()));
        assert_eq!(pu.show(25.4, "length"), "1\"");
        assert_eq!(pu.label(25.4).as_deref(), Some("1\""));
        assert!(pu.read("1", "length").is_ok_and(|v| v.value == 25.4));
        let mm_part = serde_json::json!({});
        assert_eq!(pu.use_part(&mm_part), None);
        assert_eq!(pu.show(25.4, "length"), "25.4");
        // the last unit
        assert_eq!(last_units(None), None);
        assert_eq!(last_units(Some("{\"unit\":\"mm\"}")), None);
        assert_eq!(last_units(Some("{bad")), None);
        assert_eq!(last_units(Some("{\"unit\":\"in\",\"style\":\"fraction\",\"step\":16}")), Some(frac()));
        let text = remember_text(Some(&frac()));
        assert_eq!(text, "{\"unit\":\"in\",\"style\":\"fraction\",\"step\":16}");
        assert_eq!(remember_text(None), "{\"unit\":\"mm\"}");
        let mut part = serde_json::json!({"name":"P"});
        start_in(&mut part, Some(&remember_text(Some(&frac()))));
        assert_eq!(part.get("sizeUnits").and_then(|u| u.get("unit")).and_then(Value::as_str), Some("in"));
        start_in(&mut part, None);
        assert!(part.get("sizeUnits").is_none());
        assert_eq!(LAST_UNITS_KEY, "partcraft.lastUnits");
    }

    #[test]
    fn the_part_file_keeps_size_units_without_a_version_bump() {
        let mut part = crate::part::new_part("P");
        let plain = crate::part::to_json(&part);
        assert!(!plain.contains("sizeUnits"));
        let frac = frac();
        jv::set(&mut part, "sizeUnits", frac.to_json());
        let json = crate::part::to_json(&part);
        assert!(json.contains("\"sizeUnits\""));
        let back = crate::part::read_part(&Value::String(json.clone())).expect("read back");
        assert_eq!(back.get("sizeUnits").cloned().unwrap_or(Value::Null), frac.to_json());
        let j1 = serde_json::from_str::<Value>(&json).unwrap_or(Value::Null);
        let j2 = serde_json::from_str::<Value>(&plain).unwrap_or(Value::Null);
        assert_eq!(jv::int(j1.get("version")), jv::int(j2.get("version")));
        // a millimetre unit is not stored; a file without the key is millimeters
        let mut part = crate::part::new_part("P");
        jv::set(&mut part, "sizeUnits", serde_json::json!({"unit":"mm"}));
        let back = crate::part::read_part(&Value::String(crate::part::to_json(&part))).expect("read");
        assert!(back.get("sizeUnits").is_none());
    }
}
