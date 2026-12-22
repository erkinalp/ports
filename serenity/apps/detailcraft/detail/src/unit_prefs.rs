//! unit-prefs.js (0.7 UNITS): which units the dropdowns offer and which one is the default — the "cc-units" preference
//! (on lists per kind and a starred unit per kind), unitsOn/isOn/starOf, setOn/setStar/resetUnits, choices,
//! defaultUnit and optionText. The DOM helpers (fillSelect, limitSelect, onUnitsChange) are host wiring and wait for UI.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::needless_range_loop,
    clippy::collapsible_if
)]

use crate::unit_table::{unit, unit_name, units_of};
use serde_json::{Map, Value, json};

pub const PREFS_KEY: &str = "cc-units";
pub const CHANGE_EVENT: &str = "cc-units-change";

/// The stored preferences: ordered `on` lists per kind and `star` per kind.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct UnitPrefs {
    pub on: Vec<(String, Vec<String>)>,
    pub star: Vec<(String, String)>,
}
fn on_get<'a>(prefs: &'a UnitPrefs, kind: &str) -> Option<&'a Vec<String>> {
    prefs.on.iter().find(|(k, _)| k == kind).map(|(_, v)| v)
}
fn on_set(prefs: &mut UnitPrefs, kind: &str, ids: Vec<String>) {
    if let Some(e) = prefs.on.iter_mut().find(|(k, _)| k == kind) {
        e.1 = ids;
    } else {
        prefs.on.push((kind.to_string(), ids));
    }
}
fn on_remove(prefs: &mut UnitPrefs, kind: &str) {
    prefs.on.retain(|(k, _)| k != kind);
}
fn star_remove(prefs: &mut UnitPrefs, kind: &str) {
    prefs.star.retain(|(k, _)| k != kind);
}
fn star_set(prefs: &mut UnitPrefs, kind: &str, id: &str) {
    if let Some(e) = prefs.star.iter_mut().find(|(k, _)| k == kind) {
        e.1 = id.to_string();
    } else {
        prefs.star.push((kind.to_string(), id.to_string()));
    }
}
/// `starOf(kind)`: the starred unit, or null.
pub fn star_of<'a>(prefs: &'a UnitPrefs, kind: &str) -> Option<&'a str> {
    prefs.star.iter().find(|(k, _)| k == kind).map(|(_, id)| id.as_str())
}
/// `unitsOn(kind)`: the ids turned on in a kind, in table order (the star is always on).
pub fn units_on(prefs: &UnitPrefs, kind: &str) -> Vec<String> {
    let list = on_get(prefs, kind);
    let mut on: Vec<String> = match list {
        Some(v) => v.clone(),
        None => units_of(kind).iter().filter(|u| u.on).map(|u| u.id.clone()).collect(),
    };
    if let Some(s) = star_of(prefs, kind) {
        if !on.iter().any(|x| x == s) {
            on.push(s.to_string());
        }
    }
    units_of(kind).iter().filter(|u| on.iter().any(|x| *x == u.id)).map(|u| u.id.clone()).collect()
}
/// `isOn(id)`.
pub fn is_on(prefs: &UnitPrefs, id: &str) -> bool {
    let Some(u) = unit(id) else { return false };
    units_on(prefs, &u.kind).iter().any(|x| x == id)
}
/// `setOn(id, on)`: a starred unit turned off loses its star.
pub fn set_on(prefs: &mut UnitPrefs, id: &str, on: bool) {
    let Some(u) = unit(id) else { return };
    let kind = u.kind.clone();
    let mut now: Vec<String> = units_on(prefs, &kind);
    if on {
        if !now.iter().any(|x| x == id) {
            now.push(id.to_string());
        }
    } else {
        now.retain(|x| x != id);
    }
    let ordered: Vec<String> = units_of(&kind).iter().filter(|x| now.iter().any(|y| *y == x.id)).map(|x| x.id.clone()).collect();
    on_set(prefs, &kind, ordered);
    if !on && star_of(prefs, &kind) == Some(id) {
        star_remove(prefs, &kind);
    }
}
/// `setStar(kind, id | null)`.
pub fn set_star(prefs: &mut UnitPrefs, kind: &str, id: Option<&str>) {
    match id {
        Some(x) if unit(x).map(|u| u.kind == kind).unwrap_or(false) => {
            star_set(prefs, kind, x);
            let now = units_on(prefs, kind);
            if !now.iter().any(|y| y == x) {
                let mut list = now;
                list.push(x.to_string());
                on_set(prefs, kind, list);
            }
        }
        _ => star_remove(prefs, kind),
    }
}
/// `resetUnits(kind)`: back to the table's own lists and no star (one kind, or all).
pub fn reset_units(prefs: &mut UnitPrefs, kind: Option<&str>) {
    match kind {
        Some(k) => {
            on_remove(prefs, k);
            star_remove(prefs, k);
        }
        None => {
            prefs.on.clear();
            prefs.star.clear();
        }
    }
}
/// `choices(kind, { offer, keep })`: table order, on, in `offer` when given, plus `keep`.
pub fn choices(prefs: &UnitPrefs, kind: &str, offer: Option<&[String]>, keep: &[String]) -> Vec<String> {
    let on = units_on(prefs, kind);
    let out: Vec<String> = units_of(kind)
        .iter()
        .filter(|u| {
            let in_on = on.iter().any(|x| *x == u.id);
            let in_offer = offer.is_none_or(|o| o.iter().any(|x| *x == u.id));
            let in_keep = keep.iter().any(|x| x.is_empty() == false && x == &u.id);
            (in_on && in_offer) || in_keep
        })
        .map(|u| u.id.clone())
        .collect();
    if out.is_empty() {
        if let Some(o) = offer {
            if let Some(first) = o.first() {
                return vec![first.clone()];
            }
        }
    }
    out
}
/// `defaultUnit(kind, { offer, fallback })`: the star when the app offers it, else `fallback`.
pub fn default_unit(prefs: &UnitPrefs, kind: &str, offer: Option<&[String]>, fallback: Option<&str>) -> Option<String> {
    if let Some(s) = star_of(prefs, kind) {
        if offer.is_none_or(|o| o.iter().any(|x| x == s)) {
            return Some(s.to_string());
        }
    }
    fallback.map(ToString::to_string)
}
/// `optionText(id)`: the unit's name and, when it says something more, the mark in brackets.
pub fn option_text(id: &str, tr: Option<&dyn Fn(&str) -> String>) -> String {
    let Some(u) = unit(id) else { return unit_name(id, tr) };
    let name = unit_name(id, tr);
    if name != u.mark && !name.contains(&u.mark) { format!("{name} ({})", u.mark) } else { name }
}
/// The stored text of `read()`: untrusted "cc-units" JSON → validated prefs (invalid ids and kinds dropped).
pub fn from_stored(raw: Option<&str>) -> UnitPrefs {
    let mut prefs = UnitPrefs::default();
    let Some(text) = raw else { return prefs };
    let Ok(v) = serde_json::from_str::<Value>(text) else { return prefs };
    let Some(obj) = v.as_object() else { return prefs };
    if let Some(on) = obj.get("on").and_then(Value::as_object) {
        for (kind, ids) in on {
            if let Some(arr) = ids.as_array() {
                let filtered: Vec<String> = arr
                    .iter()
                    .filter_map(|x| x.as_str())
                    .filter(|id| unit(id).map(|u| u.kind.as_str() == kind.as_str()).unwrap_or(false))
                    .map(ToString::to_string)
                    .collect();
                if !prefs.on.iter().any(|(k, _)| k == kind) {
                    prefs.on.push((kind.clone(), filtered));
                }
            }
        }
    }
    if let Some(star) = obj.get("star").and_then(Value::as_object) {
        for (kind, idv) in star {
            if let Some(id) = idv.as_str() {
                if unit(id).map(|u| u.kind.as_str() == kind.as_str()).unwrap_or(false) {
                    star_set(&mut prefs, kind, id);
                }
            }
        }
    }
    prefs
}
/// The `write()` payload: `{v:1,on,star}` compact JSON, or None when both are empty (the key is removed).
pub fn to_stored(prefs: &UnitPrefs) -> Option<String> {
    if prefs.on.is_empty() && prefs.star.is_empty() {
        return None;
    }
    let mut on = Map::new();
    for (k, ids) in &prefs.on {
        on.insert(k.clone(), json!(ids));
    }
    let mut star = Map::new();
    for (k, id) in &prefs.star {
        star.insert(k.clone(), json!(id));
    }
    let mut root = Map::new();
    root.insert("v".into(), json!(1));
    root.insert("on".into(), Value::Object(on));
    root.insert("star".into(), Value::Object(star));
    serde_json::to_string(&Value::Object(root)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn unit_prefs_oracle() {
        // oracle: node on app/unit-prefs.js with a localStorage stub
        assert_eq!(PREFS_KEY, "cc-units");
        assert_eq!(CHANGE_EVENT, "cc-units-change");
        let mut p = UnitPrefs::default();
        let len = units_on(&p, "length");
        assert_eq!(len, s(&["um", "mm", "cm", "m", "km", "mil", "in", "ft", "ft-in", "usft", "yd", "mi"]));
        assert_eq!(units_on(&p, "area"), s(&["m2", "ha", "ft2", "yd2", "square", "acre"]));
        assert!(is_on(&p, "mm"));
        assert!(!is_on(&p, "nm"));
        assert!(!is_on(&p, "zzz"));
        assert_eq!(star_of(&p, "length"), None);
        assert_eq!(default_unit(&p, "length", None, None), None);
        assert_eq!(default_unit(&p, "length", None, Some("mm")), Some("mm".into()));
        assert_eq!(choices(&p, "length", None, &[]), len);
        assert_eq!(choices(&p, "length", Some(&s(&["in", "ft", "mm"])), &[]), s(&["mm", "in", "ft"]));
        assert_eq!(choices(&p, "length", Some(&s(&["in", "ft"])), &s(&["km"])), s(&["km", "in", "ft"]));
        set_on(&mut p, "nm", false);
        assert!(!units_on(&p, "length").iter().any(|x| x == "nm"));
        assert_eq!(
            to_stored(&p).unwrap_or_default(),
            "{\"v\":1,\"on\":{\"length\":[\"um\",\"mm\",\"cm\",\"m\",\"km\",\"mil\",\"in\",\"ft\",\"ft-in\",\"usft\",\"yd\",\"mi\"]},\"star\":{}}"
        );
        set_star(&mut p, "length", Some("in"));
        assert_eq!(star_of(&p, "length"), Some("in"));
        assert_eq!(
            to_stored(&p).unwrap_or_default(),
            "{\"v\":1,\"on\":{\"length\":[\"um\",\"mm\",\"cm\",\"m\",\"km\",\"mil\",\"in\",\"ft\",\"ft-in\",\"usft\",\"yd\",\"mi\"]},\"star\":{\"length\":\"in\"}}"
        );
        assert_eq!(default_unit(&p, "length", Some(&s(&["in", "ft"])), None), Some("in".into()));
        assert_eq!(default_unit(&p, "length", Some(&s(&["ft"])), None), None);
        assert_eq!(default_unit(&p, "length", Some(&s(&["ft"])), Some("mm")), Some("mm".into()));
        set_on(&mut p, "in", false);
        assert_eq!(star_of(&p, "length"), None);
        assert_eq!(
            to_stored(&p).unwrap_or_default(),
            "{\"v\":1,\"on\":{\"length\":[\"um\",\"mm\",\"cm\",\"m\",\"km\",\"mil\",\"ft\",\"ft-in\",\"usft\",\"yd\",\"mi\"]},\"star\":{}}"
        );
        set_on(&mut p, "nm", true);
        set_star(&mut p, "length", Some("nm"));
        assert_eq!(
            to_stored(&p).unwrap_or_default(),
            "{\"v\":1,\"on\":{\"length\":[\"nm\",\"um\",\"mm\",\"cm\",\"m\",\"km\",\"mil\",\"ft\",\"ft-in\",\"usft\",\"yd\",\"mi\"]},\"star\":{\"length\":\"nm\"}}"
        );
        set_star(&mut p, "length", None);
        assert_eq!(
            to_stored(&p).unwrap_or_default(),
            "{\"v\":1,\"on\":{\"length\":[\"nm\",\"um\",\"mm\",\"cm\",\"m\",\"km\",\"mil\",\"ft\",\"ft-in\",\"usft\",\"yd\",\"mi\"]},\"star\":{}}"
        );
        set_on(&mut p, "mm", false);
        set_on(&mut p, "cm", false);
        assert_eq!(choices(&p, "length", Some(&s(&["mm", "cm", "m"])), &[]), s(&["m"]));
        assert_eq!(choices(&p, "length", Some(&s(&["mm", "cm"])), &s(&["mm"])), s(&["mm"]));
        set_star(&mut p, "length", Some("km"));
        assert_eq!(star_of(&p, "length"), Some("km"));
        assert!(units_on(&p, "length").iter().any(|x| x == "km"));
        assert_eq!(
            to_stored(&p).unwrap_or_default(),
            "{\"v\":1,\"on\":{\"length\":[\"nm\",\"um\",\"m\",\"km\",\"mil\",\"ft\",\"ft-in\",\"usft\",\"yd\",\"mi\"]},\"star\":{\"length\":\"km\"}}"
        );
        reset_units(&mut p, Some("length"));
        assert_eq!(star_of(&p, "length"), None);
        assert!(units_on(&p, "length").iter().any(|x| x == "mm"));
        set_on(&mut p, "ft", false);
        set_star(&mut p, "length", Some("ft"));
        reset_units(&mut p, None);
        assert_eq!(star_of(&p, "length"), None);
        assert_eq!(to_stored(&p), None);
        set_on(&mut p, "zzz", false);
        set_star(&mut p, "length", Some("zzz"));
        assert_eq!(to_stored(&p), None);
        // junk stored text
        let loaded = from_stored(Some(
            "{\"v\":1,\"on\":{\"length\":[\"mm\",\"zzz\",\"ft\"],\"area\":[\"mm\",\"m2\"],\"bad\":[1]},\"star\":{\"length\":\"in\",\"area\":\"mm\",\"mass\":\"ft\"}}",
        ));
        assert_eq!(units_on(&loaded, "length"), s(&["mm", "in", "ft"]));
        assert!(!units_on(&loaded, "length").iter().any(|x| x == "nm"));
        assert_eq!(star_of(&loaded, "length"), Some("in"));
        assert_eq!(star_of(&loaded, "area"), None);
        assert_eq!(units_on(&loaded, "area"), s(&["m2"]));
        assert_eq!(
            units_on(&from_stored(Some("{broken")), "length").iter().filter(|x| *x == "nm" || *x == "mm").cloned().collect::<Vec<_>>(),
            s(&["mm"])
        );
        assert_eq!(option_text("mm", None), "mm");
        assert_eq!(option_text("ft", None), "ft");
        assert_eq!(option_text("zzz", None), "zzz");
        let tr = |k: &str| if k == "shell.units.mm" { "millimetre".to_string() } else { k.to_string() };
        assert_eq!(option_text("mm", Some(&tr)), "millimetre (mm)");
    }
}
