//! unit-prefs.js — which units the dropdowns offer and which one is the default (0.7 UNITS; canonical in
//! lib/units/, copied into each app's dev/). The DOM part of the JS (`fillSelect`, `limitSelect`) is the UI's; this
//! module is the stored preference and the pure functions over it, function for function.
//!
//! The stored text (the JS keeps it in `localStorage` under `cc-units`) is
//! `{ v: 1, on: { <kind>: [ids] }, star: { <kind>: id } }`: a kind missing from `on` means the table's own `on`
//! units; a kind missing from `star` means no star (each app's own default). The settings never change a file: the
//! unit a drawing or project uses is always offered (`choices(..., keep)`).

use crate::unit_table::{Kind, unit, unit_name, units_of};
use serde_json::{Map, Value};
use std::collections::HashSet;

/// The storage key the JS keeps the preferences under.
pub const PREFS_KEY: &str = "cc-units";
/// The event the JS fires after a change.
pub const CHANGE_EVENT: &str = "cc-units-change";

/// The parsed preference: `on` and `star` in the JS object's insertion order (so the written text is byte-identical).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    pub on: Vec<(String, Vec<String>)>,
    pub star: Vec<(String, String)>,
}

fn on_get<'a>(p: &'a Prefs, kind: &str) -> Option<&'a [String]> {
    p.on.iter().find(|(k, _)| k == kind).map(|(_, ids)| ids.as_slice())
}

/// `p.on[kind] = ids`: an existing key keeps its place, a new one is appended.
fn on_set(p: &mut Prefs, kind: &str, ids: Vec<String>) {
    if let Some((_, slot)) = p.on.iter_mut().find(|(k, _)| k == kind) {
        *slot = ids;
    } else {
        p.on.push((kind.to_string(), ids));
    }
}

fn star_get<'a>(p: &'a Prefs, kind: &str) -> Option<&'a str> {
    p.star.iter().find(|(k, _)| k == kind).map(|(_, v)| v.as_str())
}

fn star_set(p: &mut Prefs, kind: &str, id: &str) {
    if let Some((_, slot)) = p.star.iter_mut().find(|(k, _)| k == kind) {
        *slot = id.to_string();
    } else {
        p.star.push((kind.to_string(), id.to_string()));
    }
}

fn star_del(p: &mut Prefs, kind: &str) {
    p.star.retain(|(k, _)| k != kind);
}

/// `read(raw)`: the stored text → the preferences. A broken entry reads as none; ids of another kind are dropped.
pub fn read(raw: Option<&str>) -> Prefs {
    let mut prefs = Prefs::default();
    let Some(raw) = raw else { return prefs };
    let Ok(v) = serde_json::from_str::<Value>(raw) else { return prefs };
    if !v.is_object() {
        return prefs;
    }
    // JS: for (const [kind, ids] of Object.entries(v.on || {})) if (Array.isArray(ids)) prefs.on[kind] = ids.filter(...)
    if let Some(on) = v.get("on") {
        let entries: Vec<(String, &Value)> = match on {
            Value::Object(map) => map.iter().map(|(k, x)| (k.clone(), x)).collect(),
            Value::Array(arr) => arr.iter().enumerate().map(|(i, x)| (i.to_string(), x)).collect(),
            _ => Vec::new(),
        };
        for (kind, ids) in entries {
            if let Some(arr) = ids.as_array() {
                let list: Vec<String> = arr
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|id| unit(id).is_some_and(|u| u.kind.as_str() == kind.as_str()))
                    .map(str::to_string)
                    .collect();
                prefs.on.push((kind, list));
            }
        }
    }
    // JS: for (const [kind, id] of Object.entries(v.star || {})) if (unit(id)?.kind === kind) prefs.star[kind] = id
    if let Some(star) = v.get("star") {
        let entries: Vec<(String, &Value)> = match star {
            Value::Object(map) => map.iter().map(|(k, x)| (k.clone(), x)).collect(),
            Value::Array(arr) => arr.iter().enumerate().map(|(i, x)| (i.to_string(), x)).collect(),
            _ => Vec::new(),
        };
        for (kind, id) in entries {
            if let Some(id) = id.as_str()
                && unit(id).is_some_and(|u| u.kind.as_str() == kind.as_str())
            {
                star_set(&mut prefs, &kind, id);
            }
        }
    }
    prefs
}

/// `write(prefs)`: the text to store, or none when there is nothing to keep (the JS removes the key then).
pub fn write(p: &Prefs) -> Option<String> {
    if p.on.is_empty() && p.star.is_empty() {
        return None;
    }
    let mut root = Map::new();
    root.insert("v".to_string(), Value::from(1));
    let mut on = Map::new();
    for (kind, ids) in &p.on {
        on.insert(kind.clone(), Value::Array(ids.iter().map(|s| Value::String(s.clone())).collect()));
    }
    root.insert("on".to_string(), Value::Object(on));
    let mut star = Map::new();
    for (kind, id) in &p.star {
        star.insert(kind.clone(), Value::String(id.clone()));
    }
    root.insert("star".to_string(), Value::Object(star));
    serde_json::to_string(&Value::Object(root)).ok()
}

/// `unitsOn(kind)`: the ids turned on in a kind (table order).
pub fn units_on(p: &Prefs, kind: Kind) -> Vec<&'static str> {
    let list: Vec<&str> = match on_get(p, kind.as_str()) {
        Some(ids) => ids.iter().map(String::as_str).collect(),
        None => units_of(kind).iter().filter(|u| u.on).map(|u| u.id).collect(),
    };
    let mut set: HashSet<&str> = list.into_iter().collect();
    if let Some(s) = star_get(p, kind.as_str())
        && !s.is_empty()
    {
        set.insert(s);
    }
    units_of(kind).iter().filter(|u| set.contains(u.id)).map(|u| u.id).collect()
}

/// `isOn(id)`.
pub fn is_on(p: &Prefs, id: &str) -> bool {
    let Some(u) = unit(id) else { return false };
    units_on(p, u.kind).contains(&id)
}

/// `starOf(kind)`: the starred unit of a kind, or none.
pub fn star_of(p: &Prefs, kind: Kind) -> Option<&str> {
    star_get(p, kind.as_str())
}

/// `setOn(id, on)`: turn a unit on or off in its kind's list (a starred unit that is turned off is un-starred).
pub fn set_on(p: &mut Prefs, id: &str, on: bool) {
    let Some(u) = unit(id) else { return };
    let kind = u.kind;
    let mut now: HashSet<&'static str> = units_on(p, kind).into_iter().collect();
    if on {
        now.insert(u.id);
    } else {
        now.remove(u.id);
    }
    let ids: Vec<String> = units_of(kind).iter().filter(|x| now.contains(x.id)).map(|x| x.id.to_string()).collect();
    on_set(p, kind.as_str(), ids);
    if !on && star_get(p, kind.as_str()) == Some(id) {
        star_del(p, kind.as_str());
    }
}

/// `setStar(kind, id)`: star a unit of that kind (it is turned on too), or clear the star.
pub fn set_star(p: &mut Prefs, kind: Kind, id: Option<&str>) {
    if let Some(id) = id
        && unit(id).is_some_and(|u| u.kind == kind)
    {
        // `unitsOn(kind)` in the JS reads the stored preference (the star is written after), so the list before the star
        let before = units_on(p, kind);
        star_set(p, kind.as_str(), id);
        if !before.contains(&id) {
            let mut ids: Vec<String> = before.iter().map(|x| x.to_string()).collect();
            ids.push(id.to_string());
            on_set(p, kind.as_str(), ids);
        }
    } else {
        star_del(p, kind.as_str());
    }
}

/// `resetUnits(kind)`: back to the table's own lists and no stars (one kind, or all).
pub fn reset_units(p: &mut Prefs, kind: Option<Kind>) {
    match kind {
        Some(k) => {
            let key = k.as_str();
            p.on.retain(|(x, _)| x != key);
            star_del(p, key);
        }
        None => {
            p.on.clear();
            p.star.clear();
        }
    }
}

/// `choices(kind, { offer, keep })`: the ids a dropdown lists — table order, turned on, offered by the app (when
/// `offer` is given), plus `keep` (a file's own unit). When nothing is on that the app offers, the app's first one.
pub fn choices(p: &Prefs, kind: Kind, offer: Option<&[&str]>, keep: &[&str]) -> Vec<String> {
    let on: HashSet<&str> = units_on(p, kind).into_iter().collect();
    let off: Option<HashSet<&str>> = offer.map(|o| o.iter().copied().collect());
    let k: HashSet<&str> = keep.iter().copied().filter(|s| !s.is_empty()).collect();
    let mut out: Vec<String> = units_of(kind)
        .iter()
        .filter(|u| (on.contains(u.id) && off.as_ref().is_none_or(|o| o.contains(u.id))) || k.contains(u.id))
        .map(|u| u.id.to_string())
        .collect();
    if out.is_empty()
        && let Some(o) = offer
        && let Some(first) = o.first()
    {
        out.push((*first).to_string());
    }
    out
}

/// `defaultUnit(kind, { offer, fallback })`: the star when the app offers it, else `fallback`.
pub fn default_unit(p: &Prefs, kind: Kind, offer: Option<&[&str]>, fallback: Option<&str>) -> Option<String> {
    if let Some(s) = star_of(p, kind)
        && offer.is_none_or(|o| o.contains(&s))
    {
        return Some(s.to_string());
    }
    fallback.map(str::to_string)
}

/// `optionText(id)`: "Feet (ft)" — the name and, when it says something more, the mark.
pub fn option_text(id: &str, tr: Option<&dyn Fn(&str) -> Option<String>>) -> String {
    let u = unit(id);
    let name = unit_name(id, tr);
    match u {
        Some(u) if name != u.mark && !name.contains(u.mark) => format!("{name} ({})", u.mark),
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_come_from_the_table() {
        let p = read(None);
        assert_eq!(units_on(&p, Kind::Length), ["um", "mm", "cm", "m", "km", "mil", "in", "ft", "ft-in", "usft", "yd", "mi"]);
        assert_eq!(units_on(&p, Kind::Angle), ["deg", "dms", "rad"]);
        assert_eq!(units_on(&p, Kind::Area), ["m2", "ha", "ft2", "yd2", "square", "acre"]);
        assert!(is_on(&p, "mm"));
        assert!(!is_on(&p, "nm"));
        assert!(!is_on(&p, "zz"));
        assert_eq!(star_of(&p, Kind::Length), None);
        assert!(write(&p).is_none());
    }

    #[test]
    fn turning_units_on_and_off_writes_the_stored_text() {
        let mut p = read(None);
        set_on(&mut p, "mi", true);
        assert_eq!(
            write(&p).as_deref(),
            Some(
                "{\"v\":1,\"on\":{\"length\":[\"um\",\"mm\",\"cm\",\"m\",\"km\",\"mil\",\"in\",\"ft\",\"ft-in\",\"usft\",\"yd\",\"mi\"]},\"star\":{}}"
            )
        );
        set_star(&mut p, Kind::Length, Some("in"));
        assert_eq!(star_of(&p, Kind::Length), Some("in"));
        assert_eq!(
            write(&p).as_deref(),
            Some(
                "{\"v\":1,\"on\":{\"length\":[\"um\",\"mm\",\"cm\",\"m\",\"km\",\"mil\",\"in\",\"ft\",\"ft-in\",\"usft\",\"yd\",\"mi\"]},\"star\":{\"length\":\"in\"}}"
            )
        );
        // turning a starred unit off un-stars it
        set_on(&mut p, "in", false);
        assert_eq!(star_of(&p, Kind::Length), None);
        assert_eq!(units_on(&p, Kind::Length), ["um", "mm", "cm", "m", "km", "mil", "ft", "ft-in", "usft", "yd", "mi"]);
        // a star of another kind is refused
        set_star(&mut p, Kind::Length, Some("acre"));
        assert_eq!(star_of(&p, Kind::Length), None);
        // a star turned on that was off joins the list
        set_star(&mut p, Kind::Length, Some("nm"));
        assert_eq!(star_of(&p, Kind::Length), Some("nm"));
        assert_eq!(units_on(&p, Kind::Length), ["nm", "um", "mm", "cm", "m", "km", "mil", "ft", "ft-in", "usft", "yd", "mi"]);
        set_star(&mut p, Kind::Area, Some("acre"));
        assert_eq!(star_of(&p, Kind::Area), Some("acre"));
        assert_eq!(units_on(&p, Kind::Area), ["m2", "ha", "ft2", "yd2", "square", "acre"]);
        assert_eq!(
            write(&p).as_deref(),
            Some(
                "{\"v\":1,\"on\":{\"length\":[\"um\",\"mm\",\"cm\",\"m\",\"km\",\"mil\",\"ft\",\"ft-in\",\"usft\",\"yd\",\"mi\",\"nm\"]},\"star\":{\"length\":\"nm\",\"area\":\"acre\"}}"
            )
        );
        // one kind reset, then all
        reset_units(&mut p, Some(Kind::Length));
        assert_eq!(star_of(&p, Kind::Length), None);
        assert_eq!(units_on(&p, Kind::Length)[0], "um");
        assert_eq!(star_of(&p, Kind::Area), Some("acre"));
        reset_units(&mut p, None);
        assert!(write(&p).is_none());
        assert_eq!(units_on(&p, Kind::Area), ["m2", "ha", "ft2", "yd2", "square", "acre"]);
        // a unit no kind has changes nothing
        let before = p.clone();
        set_on(&mut p, "zz", true);
        assert_eq!(p, before);
    }

    #[test]
    fn choices_and_defaults() {
        let mut p = read(None);
        assert_eq!(choices(&p, Kind::Length, None, &[]), units_on(&p, Kind::Length));
        assert_eq!(choices(&p, Kind::Length, Some(&["mm", "in", "ft"]), &["km"]), ["mm", "km", "in", "ft"]);
        assert_eq!(choices(&p, Kind::Length, Some(&["kg"]), &[]), ["kg"]);
        assert_eq!(choices(&p, Kind::Length, Some(&[]), &[]), Vec::<String>::new());
        set_star(&mut p, Kind::Length, Some("nm"));
        assert_eq!(default_unit(&p, Kind::Length, None, Some("mm")), Some("nm".to_string()));
        assert_eq!(default_unit(&p, Kind::Length, Some(&["mm"]), Some("mm")), Some("mm".to_string()));
        assert_eq!(default_unit(&p, Kind::Angle, None, Some("deg")), Some("deg".to_string()));
        assert_eq!(default_unit(&p, Kind::Angle, None, None), None);
        // nothing on the app offers: it still lists the first
        let mut q = read(Some("{\"v\":1,\"on\":{\"angle\":[]},\"star\":{}}"));
        assert_eq!(units_on(&q, Kind::Angle), Vec::<&str>::new());
        assert_eq!(choices(&q, Kind::Angle, None, &[]), Vec::<String>::new());
        assert_eq!(choices(&q, Kind::Angle, Some(&["deg", "rad"]), &[]), ["deg"]);
        set_on(&mut q, "rad", true);
        assert_eq!(units_on(&q, Kind::Angle), ["rad"]);
    }

    #[test]
    fn a_broken_or_hostile_entry_reads_safely() {
        let p = read(Some("{bad"));
        assert_eq!(p, Prefs::default());
        let p = read(Some("null"));
        assert_eq!(p, Prefs::default());
        let p = read(Some("[]"));
        assert_eq!(p, Prefs::default());
        let p = read(Some(
            "{\"v\":1,\"on\":{\"length\":[\"nm\",\"zz\",\"in\",5],\"foo\":[\"mm\"]},\"star\":{\"length\":\"zz\",\"angle\":\"deg\",\"bar\":\"mm\"}}",
        ));
        assert_eq!(units_on(&p, Kind::Length), ["nm", "in"]);
        assert_eq!(star_of(&p, Kind::Length), None);
        assert_eq!(star_of(&p, Kind::Angle), Some("deg"));
        let mut p = p;
        set_on(&mut p, "ft", true);
        // the unknown kinds are kept as the JS keeps them (the one with no valid id is an empty list)
        assert_eq!(
            write(&p).as_deref(),
            Some("{\"v\":1,\"on\":{\"length\":[\"nm\",\"in\",\"ft\"],\"foo\":[]},\"star\":{\"angle\":\"deg\"}}")
        );
        // entries of an array-valued on map
        let p = read(Some("{\"on\":[[\"mm\"]],\"star\":[\"mm\"]}"));
        assert_eq!(p.on, vec![("0".to_string(), Vec::<String>::new())]);
        assert_eq!(p.star, Vec::<(String, String)>::new());
        // very long text that is not JSON reads as none
        let p = read(Some(&"x".repeat(100_000)));
        assert_eq!(p, Prefs::default());
    }

    #[test]
    fn option_text_adds_the_mark_when_the_name_says_more() {
        assert_eq!(option_text("mm", None), "mm");
        assert_eq!(option_text("ft-in", None), "ft-in");
        assert_eq!(option_text("zz", None), "zz");
        let tr = |k: &str| if k == "shell.units.mm" { Some("Millimetres".to_string()) } else { None };
        assert_eq!(option_text("mm", Some(&tr)), "Millimetres (mm)");
        let tr2 = |k: &str| if k == "shell.units.mm" { Some("Millimetres (mm)".to_string()) } else { None };
        assert_eq!(option_text("mm", Some(&tr2)), "Millimetres (mm)");
    }
}
