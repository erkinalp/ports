//! loads-sources.js — where every wind, seismic and combination number of the frame module came from
//! (0.9 SU.1056b). Data only: DATE_READ, SOURCES (each with what/edition/urls) and UNCONFIRMED, kept exactly as the
//! JS catalogue. The standard itself is not held; only the public pages printed here are.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]
use serde_json::Value;

/// `DATE_READ`.
pub const DATE_READ: &str = "2026-11-06";
/// The JSON source of the catalogue (generated from the JS data module).
const DATA: &str = include_str!("loads_sources.json");

/// `SOURCES`: id → `{ what, edition, urls[] }`.
pub fn sources() -> Value {
    serde_json::from_str::<Value>(DATA).ok().and_then(|d| d.get("sources").cloned()).unwrap_or(Value::Null)
}
/// `UNCONFIRMED`: values left out because two public pages did not both print them.
pub fn unconfirmed() -> Vec<String> {
    serde_json::from_str::<Value>(DATA)
        .ok()
        .and_then(|d| d.get("unconfirmed").cloned())
        .and_then(|v| v.as_array().cloned())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn load_sources_catalogue() {
        assert_eq!(DATE_READ, "2026-11-06");
        let s = sources();
        assert_eq!(s.as_object().map_or(0, |o| o.len()), 31);
        assert_eq!(s["wind.qz"]["edition"], "7-10, 7-16");
        assert!(s["wind.qz"]["urls"].as_array().is_some_and(|a| a.len() >= 2));
        assert_eq!(s["seis.Fa"]["edition"], "7-16");
        assert!(s["combo.lrfd"]["what"].as_str().unwrap_or("").contains("1.4D"));
        let u = unconfirmed();
        assert_eq!(u.len(), 16);
        assert!(u.iter().any(|x| x.contains("Wind speed V by Risk Category")));
        assert!(u.iter().any(|x| x.contains("Eurocode EN 1991-1-4")));
    }
}
