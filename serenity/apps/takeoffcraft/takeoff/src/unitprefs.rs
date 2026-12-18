//! `unit-prefs.js` — which units the dropdowns offer and which one is the default (TakeoffCraft 0.7 UNITS; the shared
//! canonical module). No DOM: the
//! prefs are held by the caller in `localStorage "cc-units"`:
//!   { v: 1, on: { <kind>: [ids] }, star: { <kind>: id } }
//! a kind missing from `on` = the table's own `on` units; a kind missing from `star` = no star (each app's own default).
//! The settings never change a file: a drawing or project keeps its own unit, and the unit it uses is always offered
//! (`choices(…, keep)`).
//!
//!   `UnitPrefs::from_stored` / `stored` (the JSON text, None when empty: the item is removed)
//!   `units_on(kind)` · `is_on(id)` · `star_of(kind)`
//!   `set_on(id, on)` · `set_star(kind, id)` · `reset(kind)`
//!   `choices(kind, { offer, keep })` · `default_unit(kind, { offer, fallback })`
//! Open: `onUnitsChange` (the page's event wiring) and the DOM `fillSelect`/`limitSelect`.

use crate::unittable::{unit, units_of};
use serde_json::{Value, json};

pub const PREFS_KEY: &str = "cc-units";
pub const CHANGE_EVENT: &str = "cc-units-change";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UnitPrefs {
    /// kind → the ids turned on (a kind absent = the table's own `on` units)
    pub on: Vec<(String, Vec<String>)>,
    /// kind → the starred unit
    pub star: Vec<(String, String)>,
}

fn kind_of(id: &str) -> Option<&'static str> {
    unit(id).map(|u| u.get("kind").and_then(Value::as_str).unwrap_or("")).map(|k| match k {
        "length" => "length",
        "area" => "area",
        "volume" => "volume",
        "mass" => "mass",
        "temperature" => "temperature",
        "angle" => "angle",
        _ => "slope",
    })
}

impl UnitPrefs {
    /// `read()`: the stored text, cleaned (unknown ids and wrong-kind entries dropped; a broken entry reads as none).
    pub fn from_stored(raw: Option<&str>) -> Self {
        let mut p = Self::default();
        let Some(v) = raw.and_then(|r| serde_json::from_str::<Value>(r).ok()) else { return p };
        let Some(o) = v.as_object() else { return p };
        if let Some(Value::Object(on)) = o.get("on") {
            for (kind, ids) in on {
                if let Some(a) = ids.as_array() {
                    let list: Vec<String> =
                        a.iter().filter_map(|x| x.as_str()).filter(|id| kind_of(id) == Some(kind.as_str())).map(str::to_string).collect();
                    p.on.push((kind.clone(), list));
                }
            }
        }
        if let Some(Value::Object(star)) = o.get("star") {
            for (kind, idv) in star {
                if let Some(id) = idv.as_str() {
                    if kind_of(id) == Some(kind.as_str()) {
                        p.star.push((kind.clone(), id.to_string()));
                    }
                }
            }
        }
        p
    }

    /// `write()`: the JSON text to store, or None when nothing is kept (the item is removed).
    pub fn stored(&self) -> Option<String> {
        if self.on.is_empty() && self.star.is_empty() {
            return None;
        }
        let mut on = serde_json::Map::new();
        for (k, v) in &self.on {
            on.insert(k.clone(), json!(v));
        }
        let mut star = serde_json::Map::new();
        for (k, v) in &self.star {
            star.insert(k.clone(), json!(v));
        }
        Some(json!({ "v": 1, "on": Value::Object(on), "star": Value::Object(star) }).to_string())
    }

    fn star_list(&self, kind: &str) -> Option<&String> {
        self.star.iter().find(|(k, _)| k == kind).map(|(_, v)| v)
    }

    /// The ids turned on in a kind (table order).
    pub fn units_on(&self, kind: &str) -> Vec<String> {
        let list: Vec<String> = match self.on.iter().find(|(k, _)| k == kind) {
            Some((_, ids)) => ids.clone(),
            None => units_of(kind)
                .into_iter()
                .filter(|u| u.get("on").and_then(Value::as_bool).unwrap_or(false))
                .map(|u| u.get("id").and_then(Value::as_str).unwrap_or("").to_string())
                .collect(),
        };
        let star = self.star_list(kind).cloned();
        units_of(kind)
            .into_iter()
            .map(|u| u.get("id").and_then(Value::as_str).unwrap_or("").to_string())
            .filter(|id| list.iter().any(|x| x == id) || star.as_deref() == Some(id.as_str()))
            .collect()
    }

    pub fn is_on(&self, id: &str) -> bool {
        match kind_of(id) {
            Some(kind) => self.units_on(kind).iter().any(|x| x == id),
            None => false,
        }
    }

    /// The starred unit of a kind, or None.
    pub fn star_of(&self, kind: &str) -> Option<String> {
        self.star_list(kind).cloned()
    }

    pub fn set_on(&mut self, id: &str, on: bool) {
        let Some(kind) = kind_of(id) else { return };
        let mut now: Vec<String> = self.units_on(kind);
        if on {
            if !now.iter().any(|x| x == id) {
                now.push(id.to_string());
            }
        } else {
            now.retain(|x| x != id);
        }
        let ordered: Vec<String> = units_of(kind)
            .into_iter()
            .map(|u| u.get("id").and_then(Value::as_str).unwrap_or("").to_string())
            .filter(|x| now.iter().any(|n| n == x))
            .collect();
        if let Some(slot) = self.on.iter_mut().find(|(k, _)| k == kind) {
            slot.1 = ordered;
        } else {
            self.on.push((kind.to_string(), ordered));
        }
        if !on && self.star_list(kind) == Some(&id.to_string()) {
            self.star.retain(|(k, _)| k != kind);
        }
    }

    pub fn set_star(&mut self, kind: &str, id: Option<&str>) {
        let ok = id.filter(|x| kind_of(x) == Some(kind));
        match ok {
            Some(valid) => {
                let valid = valid.to_string();
                if let Some(slot) = self.star.iter_mut().find(|(k, _)| k == kind) {
                    slot.1 = valid.clone();
                } else {
                    self.star.push((kind.to_string(), valid.clone()));
                }
                if !self.units_on(kind).iter().any(|x| *x == valid) {
                    let mut on = self.units_on(kind);
                    on.push(valid);
                    if let Some(slot) = self.on.iter_mut().find(|(k, _)| k == kind) {
                        slot.1 = on;
                    } else {
                        self.on.push((kind.to_string(), on));
                    }
                }
            }
            None => self.star.retain(|(k, _)| k != kind),
        }
    }

    /// Back to the table's own lists and no stars (one kind, or all).
    pub fn reset(&mut self, kind: Option<&str>) {
        match kind {
            Some(k) => {
                self.on.retain(|(x, _)| x != k);
                self.star.retain(|(x, _)| x != k);
            }
            None => {
                self.on.clear();
                self.star.clear();
            }
        }
    }

    /// The ids a dropdown lists: table order, on, offered (when given), plus `keep` (a file's own unit).
    pub fn choices(&self, kind: &str, offer: Option<&[String]>, keep: &[String]) -> Vec<String> {
        let on: Vec<String> = self.units_on(kind);
        let k: Vec<String> = keep.iter().filter(|x| !x.is_empty()).cloned().collect();
        let mut out: Vec<String> = units_of(kind)
            .into_iter()
            .map(|u| u.get("id").and_then(Value::as_str).unwrap_or("").to_string())
            .filter(|id| (on.iter().any(|x| x == id) && offer.is_none_or(|o| o.iter().any(|x| x == id))) || k.iter().any(|x| x == id))
            .collect();
        if out.is_empty()
            && let Some(o) = offer
            && let Some(first) = o.first()
        {
            out.push(first.clone());
        }
        out
    }

    /// The default for something new: the star when the app offers it, else `fallback`.
    pub fn default_unit(&self, kind: &str, offer: Option<&[String]>, fallback: Option<&str>) -> Option<String> {
        let s = self.star_of(kind);
        match s {
            Some(s) if offer.is_none_or(|o| o.iter().any(|x| *x == s)) => Some(s),
            _ => fallback.map(str::to_string),
        }
    }
}
