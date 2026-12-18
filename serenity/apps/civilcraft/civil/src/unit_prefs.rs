//! unit-prefs.js — which units the dropdowns offer and which one is the default (0.7 UNITS), CivilCraft's copy of
//! `lib/units/unit-prefs.js`. The shell's Settings › General › Units writes these, every app reads them:
//! `{ v: 1, on: { <kind>: [ids] }, star: { <kind>: id } }`. The settings never change a file.
//!
//! The HTML `<select>` helpers (`fillSelect`, `limitSelect`) and the page event listeners are the host's; the pure
//! model is here over the prefs JSON the host stores.

use crate::unit_table::{UNITS, unit, unit_name, units_of};
use serde_json::{Map, Value, json};

pub const PREFS_KEY: &str = "cc-units";
pub const CHANGE_EVENT: &str = "cc-units-change";

fn empty_prefs() -> Value {
    json!({ "on": {}, "star": {} })
}

/// `read()`: the stored prefs, filtered to ids the table knows in their kind (a broken entry reads as none).
pub fn clean_prefs(raw: &Value) -> Value {
    let mut on = Map::new();
    let mut star = Map::new();
    if raw.is_object() {
        if let Some(ons) = raw.get("on").and_then(Value::as_object) {
            for (kind, ids) in ons {
                if let Some(list) = ids.as_array() {
                    let kept: Vec<Value> =
                        list.iter().filter(|id| id.as_str().is_some_and(|s| unit(s).is_some_and(|u| u.kind == kind))).cloned().collect();
                    on.insert(kind.clone(), Value::Array(kept));
                }
            }
        }
        if let Some(stars) = raw.get("star").and_then(Value::as_object) {
            for (kind, id) in stars {
                if id.as_str().is_some_and(|s| unit(s).is_some_and(|u| u.kind == kind)) {
                    star.insert(kind.clone(), id.clone());
                }
            }
        }
    }
    json!({ "on": Value::Object(on), "star": Value::Object(star) })
}

fn list_of<'a>(prefs: &'a Value, key: &str, kind: &str) -> Option<&'a Vec<Value>> {
    prefs.get(key).and_then(|v| v.get(kind)).and_then(Value::as_array)
}

/// The ids turned on in a kind (table order).
pub fn units_on(prefs: &Value, kind: &str) -> Vec<String> {
    let mut on: Vec<String> = match list_of(prefs, "on", kind) {
        Some(list) => list.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        None => units_of(kind).iter().filter(|u| u.on).map(|u| u.id.to_string()).collect(),
    };
    if let Some(star) = star_of(prefs, kind)
        && !on.contains(&star)
    {
        on.push(star);
    }
    units_of(kind).iter().filter(|u| on.iter().any(|id| id == u.id)).map(|u| u.id.to_string()).collect()
}

/// `isOn(id)`.
pub fn is_on(prefs: &Value, id: &str) -> bool {
    match unit(id) {
        Some(u) => units_on(prefs, u.kind).iter().any(|x| x == id),
        None => false,
    }
}

/// The starred unit of a kind, or null.
pub fn star_of(prefs: &Value, kind: &str) -> Option<String> {
    prefs.get("star").and_then(|s| s.get(kind)).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

fn as_prefs(prefs: &mut Value) -> &mut Value {
    if !prefs.is_object() {
        *prefs = empty_prefs();
    }
    prefs
}

/// `setOn(id, on)`: a starred unit is always on; turning it off un-stars it.
pub fn set_on(prefs: &mut Value, id: &str, on: bool) -> bool {
    let Some(u) = unit(id) else { return false };
    let kind = u.kind.to_string();
    let mut now: Vec<String> = units_on(prefs, &kind);
    if on {
        if !now.iter().any(|x| x == id) {
            now.push(id.to_string());
        }
    } else {
        now.retain(|x| x != id);
    }
    let ordered: Vec<Value> =
        units_of(&kind).iter().filter(|x| now.iter().any(|n| n == x.id)).map(|x| Value::String(x.id.to_string())).collect();
    let was_star = star_of(prefs, &kind).as_deref() == Some(id);
    let p = as_prefs(prefs);
    if let Some(o) = p.as_object_mut() {
        let mut onmap = o.get("on").and_then(Value::as_object).cloned().unwrap_or_default();
        onmap.insert(kind.clone(), Value::Array(ordered));
        o.insert("on".into(), Value::Object(onmap));
        if !on && was_star {
            let mut star = o.get("star").and_then(Value::as_object).cloned().unwrap_or_default();
            star.shift_remove(&kind);
            o.insert("star".into(), Value::Object(star));
        }
    }
    true
}

/// `setStar(kind, id | null)`: a starred unit is always on.
pub fn set_star(prefs: &mut Value, kind: &str, id: Option<&str>) {
    let valid = id.filter(|i| unit(i).is_some_and(|u| u.kind == kind));
    match valid {
        Some(i) => {
            let mut on: Vec<String> = units_on(prefs, kind);
            if !on.iter().any(|x| x == i) {
                on.push(i.to_string());
                let list: Vec<Value> = on.iter().map(|x| Value::String(x.clone())).collect();
                let p = as_prefs(prefs);
                if let Some(o) = p.as_object_mut() {
                    let mut onmap = o.get("on").and_then(Value::as_object).cloned().unwrap_or_default();
                    onmap.insert(kind.to_string(), Value::Array(list));
                    o.insert("on".into(), Value::Object(onmap));
                }
            }
            let p = as_prefs(prefs);
            if let Some(o) = p.as_object_mut() {
                let mut star = o.get("star").and_then(Value::as_object).cloned().unwrap_or_default();
                star.insert(kind.to_string(), Value::String(i.to_string()));
                o.insert("star".into(), Value::Object(star));
            }
        }
        None => {
            let p = as_prefs(prefs);
            if let Some(o) = p.as_object_mut() {
                let mut star = o.get("star").and_then(Value::as_object).cloned().unwrap_or_default();
                star.shift_remove(kind);
                o.insert("star".into(), Value::Object(star));
            }
        }
    }
}

/// `resetUnits(kind?)`: back to the table's own lists and no stars.
pub fn reset_units(prefs: &mut Value, kind: Option<&str>) {
    let p = as_prefs(prefs);
    if let Some(o) = p.as_object_mut() {
        match kind {
            Some(k) => {
                let mut on = o.get("on").and_then(Value::as_object).cloned().unwrap_or_default();
                on.shift_remove(k);
                o.insert("on".into(), Value::Object(on));
                let mut star = o.get("star").and_then(Value::as_object).cloned().unwrap_or_default();
                star.shift_remove(k);
                o.insert("star".into(), Value::Object(star));
            }
            None => {
                o.insert("on".into(), Value::Object(Map::new()));
                o.insert("star".into(), Value::Object(Map::new()));
            }
        }
    }
}

/// The ids a dropdown lists: table order, on, offered by the app (when given), plus `keep`.
pub fn choices(prefs: &Value, kind: &str, offer: Option<&[String]>, keep: &[String]) -> Vec<String> {
    let on = units_on(prefs, kind);
    let out: Vec<String> = UNITS
        .iter()
        .filter(|u| u.kind == kind)
        .filter(|u| (on.iter().any(|x| x == u.id) && offer.is_none_or(|o| o.iter().any(|x| x == u.id))) || keep.iter().any(|k| k == u.id))
        .map(|u| u.id.to_string())
        .collect();
    if out.is_empty()
        && let Some(o) = offer
        && let Some(first) = o.first()
    {
        return vec![first.clone()];
    }
    out
}

/// The default for something new: the star when the app offers it, else `fallback`.
pub fn default_unit(prefs: &Value, kind: &str, offer: Option<&[String]>, fallback: Option<&str>) -> Option<String> {
    let s = star_of(prefs, kind);
    match s {
        Some(s) if offer.is_none_or(|o| o.iter().any(|x| x == &s)) => Some(s),
        _ => fallback.map(str::to_string),
    }
}

/// "Feet (ft)" — the name and, when it says something more, the mark.
pub fn option_text(id: &str) -> String {
    let u = unit(id);
    let name = unit_name(id);
    match u {
        Some(u) if name != u.mark && !name.contains(u.mark) => format!("{name} ({})", u.mark),
        _ => name,
    }
}
