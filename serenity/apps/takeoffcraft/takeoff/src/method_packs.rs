//! `quantities/method-packs.js` — the measurement-method packs (0.14 MW.?): the stated rules of the default method and
//! four published standards (RICS NRM 2 2021, AAQS 2015, IS 1200:1976, US BIA TN 10-2009). Host-free, data only; the
//! engine that resolves a pack into a `rule` for `rules.rs` (`methods.js`) is ported separately.
//!
//! Each pack: { format: 'cadcraft-measurement-method', version: 1, id, name, region, source: { title, publisher,
//! edition, url, read, note }, review: { state }, quantities: { 'wall.side'|'floor'|'finish.wall'|'finish.ceiling':
//! { openings?: { state, clause, minArea, unit, inclusive }, junctions?: { state, clause, mode }, reveals?: { state,
//! clause, measured } } }, masonry: { measure?, waste?, mortar? } }. Entries not confirmed from the primary source are
//! marked 'not-confirmed' / 'not-stated' / 'unchecked' and carry no figures.

use serde_json::Value;

const PACKS_JSON: &str = include_str!("method_packs.json");

/// `PACKS`: the method packs as data, in the JS order.
pub fn packs() -> Vec<Value> {
    let v: Value = serde_json::from_str(PACKS_JSON).unwrap_or(Value::Null);
    v.get("packs").and_then(Value::as_array).cloned().unwrap_or_default()
}

/// The pack ids in order.
pub fn pack_ids() -> Vec<String> {
    packs().iter().filter_map(|p| p.get("id").and_then(Value::as_str).map(|s| s.to_string())).collect()
}
