//! unit-prefs.js — which units the dropdowns offer and which one is the default (0.7 UNITS; canonical in lib/units/;
//! the JavaScript 0.14.0 copy is BimCraft's `app/unit-prefs.js`), without the page's localStorage: the stored JSON is
//! `{ v: 1, on: { <kind>: [ids] }, star: { <kind>: id } }`; a kind missing from `on` is the table's own `on` units, a
//! kind missing from `star` is no star (each app keeps its own default). A starred unit is always on; turning it off
//! un-stars it. The settings never change a file: the unit the file uses is always offered (see `choices`).
//!
//! The DOM half of `unit-prefs.js` (`fillSelect`, `limitSelect`) stays in the UI; the table and the saved
//! preferences are here so BimCraft's settings and every panel share the same rules.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Map, Value as J};

use crate::unit_table::{unit, units_of};

pub const PREFS_KEY: &str = "cc-units";
pub const CHANGE_EVENT: &str = "cc-units-change";

/// The saved preferences (`read()`'s cleaned shape).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitPrefs {
    pub on: BTreeMap<String, Vec<String>>,
    pub star: BTreeMap<String, String>,
}

impl UnitPrefs {
    /// `read()` on a parsed saved value: only ids of the kind's own table rows survive; a broken entry reads as none.
    pub fn from_json(v: Option<&J>) -> UnitPrefs {
        let mut p = UnitPrefs::default();
        let Some(obj) = v.and_then(J::as_object) else { return p };
        if let Some(on) = obj.get("on").and_then(J::as_object) {
            for (kind, list) in on {
                if let Some(a) = list.as_array() {
                    let mut seen = HashSet::new();
                    let mut ids = Vec::new();
                    for x in a {
                        if let Some(id) = x.as_str()
                            && unit(id).is_some_and(|u| u.kind == *kind)
                            && seen.insert(id.to_string())
                        {
                            ids.push(id.to_string());
                        }
                    }
                    p.on.insert(kind.clone(), ids);
                }
            }
        }
        if let Some(star) = obj.get("star").and_then(J::as_object) {
            for (kind, id) in star {
                if let Some(id) = id.as_str()
                    && unit(id).is_some_and(|u| u.kind == *kind)
                {
                    p.star.insert(kind.clone(), id.to_string());
                }
            }
        }
        p
    }

    /// The value written to storage: `{ v: 1, on, star }`.
    pub fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("v".into(), J::from(1));
        let mut on = Map::new();
        for (k, ids) in &self.on {
            on.insert(k.clone(), J::Array(ids.iter().map(|s| J::String(s.clone())).collect()));
        }
        m.insert("on".into(), J::Object(on));
        let mut star = Map::new();
        for (k, id) in &self.star {
            star.insert(k.clone(), J::String(id.clone()));
        }
        m.insert("star".into(), J::Object(star));
        J::Object(m)
    }

    /// The ids turned on in a kind (table order).
    pub fn units_on(&self, kind: &str) -> Vec<String> {
        let mut set: HashSet<String> = match self.on.get(kind) {
            Some(list) => list.iter().cloned().collect(),
            None => units_of(kind).iter().filter(|u| u.on).map(|u| u.id.to_string()).collect(),
        };
        if let Some(star) = self.star.get(kind) {
            set.insert(star.clone());
        }
        units_of(kind).into_iter().filter(|u| set.contains(u.id)).map(|u| u.id.to_string()).collect()
    }

    pub fn is_on(&self, id: &str) -> bool {
        let Some(u) = unit(id) else { return false };
        self.units_on(u.kind).iter().any(|x| x == id)
    }

    pub fn star_of(&self, kind: &str) -> Option<String> {
        self.star.get(kind).cloned()
    }

    pub fn set_on(&mut self, id: &str, on: bool) {
        let Some(u) = unit(id) else { return };
        let kind = u.kind;
        let mut now: HashSet<String> = self.units_on(kind).into_iter().collect();
        if on {
            now.insert(id.to_string());
        } else {
            now.remove(id);
        }
        let ids: Vec<String> = units_of(kind).iter().filter(|x| now.contains(x.id)).map(|x| x.id.to_string()).collect();
        self.on.insert(kind.to_string(), ids);
        if !on && self.star.get(kind).is_some_and(|s| s == id) {
            self.star.remove(kind);
        }
    }

    pub fn set_star(&mut self, kind: &str, id: Option<&str>) {
        if let Some(id) = id
            && unit(id).is_some_and(|u| u.kind == kind)
        {
            let now = self.units_on(kind);
            self.star.insert(kind.to_string(), id.to_string());
            if !now.iter().any(|x| x == id) {
                let mut ids = now;
                ids.push(id.to_string());
                self.on.insert(kind.to_string(), ids);
            }
        } else {
            self.star.remove(kind);
        }
    }

    /// Back to the table's own lists and no stars (one kind, or all).
    pub fn reset_units(&mut self, kind: Option<&str>) {
        if let Some(kind) = kind {
            self.on.remove(kind);
            self.star.remove(kind);
        } else {
            self.on.clear();
            self.star.clear();
        }
    }

    /// The ids a dropdown lists: table order, on, offered by the app (when `offer` is given), plus `keep` (a file's
    /// own unit).
    pub fn choices(&self, kind: &str, offer: Option<&[String]>, keep: &[String]) -> Vec<String> {
        let on: HashSet<String> = self.units_on(kind).into_iter().collect();
        let off: Option<HashSet<&str>> = offer.map(|o| o.iter().map(String::as_str).collect());
        let k: HashSet<&str> = keep.iter().filter(|s| !s.is_empty()).map(String::as_str).collect();
        let mut out: Vec<String> = units_of(kind)
            .into_iter()
            .filter(|u| {
                (on.contains(u.id) && off.as_ref().is_none_or(|o| o.contains(u.id))) || k.contains(u.id)
            })
            .map(|u| u.id.to_string())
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
        match self.star_of(kind) {
            Some(s) if offer.is_none_or(|o| o.iter().any(|x| x == &s)) => Some(s),
            _ => fallback.map(str::to_string),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_on() {
        let p = UnitPrefs::default();
        let on: Vec<String> = p.units_on("length").iter().map(|s| s.clone()).collect();
        assert!(on.contains(&"mm".to_string()), "{on:?}");
        assert!(on.contains(&"m".to_string()));
        assert!(!on.contains(&"nm".to_string()));
        assert!(p.is_on("mm"));
        assert!(!p.is_on("nm"));
        assert_eq!(p.star_of("length"), None);
    }

    #[test]
    fn set_on_off_and_star() {
        let mut p = UnitPrefs::default();
        p.set_on("nm", true);
        assert!(p.is_on("nm"));
        p.set_star("length", Some("nm"));
        assert_eq!(p.star_of("length").as_deref(), Some("nm"));
        p.set_on("nm", false);
        assert!(!p.is_on("nm"));
        assert_eq!(p.star_of("length"), None, "turning a star off un-stars it");
        p.set_star("length", Some("ft"));
        assert_eq!(p.default_unit("length", None, Some("mm")).as_deref(), Some("ft"));
        assert_eq!(p.default_unit("length", Some(&["m".to_string()]), Some("mm")).as_deref(), Some("mm"));
        p.reset_units(Some("length"));
        assert_eq!(p.star_of("length"), None);
        assert!(p.is_on("mm"));
        assert!(!p.is_on("nm"));
    }

    #[test]
    fn choices_keep_offer_and_saved_json() {
        let mut p = UnitPrefs::default();
        p.set_on("nm", true);
        p.set_star("length", Some("nm"));
        let offer = vec!["m".to_string(), "mm".to_string()];
        let c = p.choices("length", Some(&offer), &[]);
        assert_eq!(c, vec!["mm".to_string(), "m".to_string()]);
        let c = p.choices("length", Some(&offer), &["ft".to_string()]);
        assert!(c.contains(&"ft".to_string()));
        let c = p.choices("length", Some(&[] as &[String]), &[]);
        assert!(c.is_empty());
        let offer = vec!["cm".to_string()];
        assert_eq!(p.choices("length", Some(&offer), &[]), vec!["cm".to_string()]);

        let json = p.to_json();
        assert_eq!(json.get("v").and_then(J::as_i64), Some(1));
        let back = UnitPrefs::from_json(Some(&json));
        assert_eq!(back.star_of("length").as_deref(), Some("nm"));
        assert!(back.is_on("nm"));
        let junk = UnitPrefs::from_json(Some(&serde_json::json!({ "on": { "length": ["bogus", 5, "mm"] }, "star": { "length": "kg" } })));
        assert_eq!(junk.on.get("length").map(Vec::as_slice), Some(["mm".to_string()].as_slice()));
        assert_eq!(junk.star_of("length"), None);
    }
}
