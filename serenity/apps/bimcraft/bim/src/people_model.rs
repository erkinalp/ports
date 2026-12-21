//! people-model.js (room half) — people-sim.js on a BimCraft model (0.8 EG.48, session bim-sim_PART_2): every level's
//! rooms named from the room tags (`namedRooms`) and the people each room holds before a run (`roomCounts`). No DOM
//! (the JavaScript 0.14.0 `app/people-model.js`); `modelLinks`/`peopleScene`/`runPeople` wait with people-sim.js,
//! model-arcs.js and res-stair.js.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::sync::OnceLock;

use serde_json::{Map, Value as J};

use crate::api::R;
use crate::arch_rooms::in_poly;
use crate::draw::levels::{Level, read_levels};
use crate::draw::slabs::read_derived;
use crate::draw::writer::W;
use crate::furnish_model::level_rooms;
use crate::js::{num_str, round, str_num};

/// `UNOCCUPIED`: names of rooms people pass through or stand in only briefly: they hold nobody unless a count is typed.
pub fn unoccupied(name: &str) -> bool {
    static RE: OnceLock<Option<regex::Regex>> = OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(r"(?i)corridor|hall(way)?\b|stair|lobby|vestibule|closet|storage|store\b|wc\b|toilet|restroom|bath|mech|elevator|lift|shaft|garage|utility|laundry|riser").ok()
    });
    re.as_ref().is_some_and(|r| r.is_match(name))
}

/// A room of a level as `namedRooms` returns it (plan mm; `area_m2` in square metres).
#[derive(Debug, Clone, PartialEq)]
pub struct NamedRoom {
    pub id: String,
    pub name: String,
    pub tagged: bool,
    pub level: String,
    pub level_name: String,
    pub poly: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
    pub area_m2: f64,
    pub occupied: bool,
    pub index0: usize,
    pub centroid: [f64; 2],
}

/// `namedRooms(ed)`: the levels and every level's rooms, named from the room tags
/// (`id = "<level GlobalId>:<n>"`, unnamed rooms "Room n").
pub fn named_rooms(w: &mut W<'_>) -> R<(Vec<Level>, Vec<NamedRoom>)> {
    let levels = read_levels(w)?;
    let spaces = read_derived(w)?.spaces;
    let mut rooms = Vec::new();
    for lv in &levels {
        let guid = lv.guid.clone().unwrap_or_default();
        for r in level_rooms(w, &guid)? {
            let sp = spaces.iter().find(|s| s.storey == Some(lv.id) && in_poly(s.seed[0], s.seed[1], &r.poly));
            let name_raw = match sp {
                Some(sp) => {
                    let mut parts = Vec::new();
                    if !sp.number.is_empty() {
                        parts.push(sp.number.clone());
                    }
                    if !sp.name.is_empty() {
                        parts.push(sp.name.clone());
                    }
                    parts.join(" ")
                }
                None => String::new(),
            };
            let tagged = !name_raw.is_empty();
            let name = if tagged { name_raw.clone() } else { format!("Room {}", r.index + 1) };
            let occupied = !(sp.is_some() && unoccupied(&name_raw));
            rooms.push(NamedRoom {
                id: format!("{guid}:{}", r.index),
                name,
                tagged,
                level: guid.clone(),
                level_name: lv.name.clone(),
                poly: r.poly,
                holes: r.holes,
                area_m2: r.area / 1e6,
                occupied,
                index0: r.index,
                centroid: r.centroid,
            });
        }
    }
    Ok((levels, rooms))
}

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { crate::js::jn(x) }
}

fn js_number(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(_) => f64::NAN,
    }
}

/// `roomCounts(ed, { m2PerPerson = 10, loads })`: the people each room holds before a run: `auto` = the count the
/// factor gives (0 for an unoccupied room), `count` = the person's number when `loads` has the room, else `auto`.
pub fn room_counts(w: &mut W<'_>, m2_per_person: f64, loads: &J) -> R<Vec<J>> {
    let (_, rooms) = named_rooms(w)?;
    let obj = loads.as_object();
    let rows = rooms
        .iter()
        .map(|r| {
            let auto = if r.occupied { (r.area_m2 / m2_per_person).floor() } else { 0.0 };
            let own = obj.and_then(|o| o.get(&r.id));
            let is_set = match own {
                None | Some(J::Null) => false,
                Some(J::String(s)) if s.is_empty() => false,
                Some(_) => true,
            };
            let count = if is_set {
                let n = js_number(own);
                let f = if n.is_finite() { n.floor() } else { f64::NAN };
                let base = if f != 0.0 && !f.is_nan() { f } else { 0.0 };
                base.max(0.0)
            } else {
                auto
            };
            let mut m = Map::new();
            m.insert("id".into(), J::String(r.id.clone()));
            m.insert("name".into(), J::String(r.name.clone()));
            m.insert("level".into(), J::String(r.level.clone()));
            m.insert("levelName".into(), J::String(r.level_name.clone()));
            m.insert("area_m2".into(), jnum(round(r.area_m2 * 10.0) / 10.0));
            m.insert("occupied".into(), J::Bool(r.occupied));
            m.insert("auto".into(), jnum(auto));
            m.insert("count".into(), jnum(count));
            J::Object(m)
        })
        .collect();
    Ok(rows)
}

/// `numStr` re-exported for tests.
pub fn fmt_num(x: f64) -> String {
    num_str(x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn unoccupied_and_kinds_match_the_js_oracle() {
        let o: J = serde_json::from_str(include_str!("people_model_oracle.json")).unwrap();
        for p in o["unoccupied"].as_array().unwrap() {
            let name = p[0].as_str().unwrap();
            assert_eq!(unoccupied(name), p[1].as_bool().unwrap(), "name {name}");
        }
        for p in o["guessKind"].as_array().unwrap() {
            let a = p[0].as_f64().unwrap();
            assert_eq!(crate::furnish_model::guess_kind(a), p[1].as_str().unwrap(), "area {a}");
        }
        assert_eq!(fmt_num(1.5), "1.5");
    }

    #[test]
    fn named_rooms_and_room_counts_on_the_house() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        let (levels, rooms) = named_rooms(&mut w).unwrap();
        assert!(!levels.is_empty());
        assert!(!rooms.is_empty(), "the house encloses rooms");
        for r in &rooms {
            assert_eq!(r.id, format!("{}:{}", r.level, r.index0));
            assert!(r.area_m2 > 0.0, "room {} has an area", r.id);
            if !r.tagged {
                assert_eq!(r.name, format!("Room {}", r.index0 + 1));
            }
            assert_eq!(r.occupied, !(r.tagged && unoccupied(&r.name)), "occupancy of {}", r.id);
        }
        // roomCounts: auto = floor(area / factor); a typed count wins ('' / null fall back to auto)
        let rooms_rows = room_counts(&mut w, 10.0, &json!({})).unwrap();
        assert_eq!(rooms_rows.len(), rooms.len());
        for (row, r) in rooms_rows.iter().zip(&rooms) {
            let auto = if r.occupied { (r.area_m2 / 10.0).floor() } else { 0.0 };
            assert_eq!(row["auto"].as_f64(), Some(auto));
            assert_eq!(row["count"].as_f64(), Some(auto));
            assert_eq!(row["occupied"], json!(r.occupied));
            assert_eq!(row["area_m2"].as_f64(), Some(round(r.area_m2 * 10.0) / 10.0));
        }
        let id0 = rooms[0].id.clone();
        let rows = room_counts(&mut w, 10.0, &json!({&id0: "7", "missing": 5})).unwrap();
        assert_eq!(rows[0]["count"].as_f64(), Some(7.0));
        let rows = room_counts(&mut w, 10.0, &json!({&id0: ""})).unwrap();
        let auto = if rooms[0].occupied { (rooms[0].area_m2 / 10.0).floor() } else { 0.0 };
        assert_eq!(rows[0]["count"].as_f64(), Some(auto));
        let rows = room_counts(&mut w, 10.0, &json!({&id0: "abc"})).unwrap();
        assert_eq!(rows[0]["count"].as_f64(), Some(0.0));
        let rows = room_counts(&mut w, 10.0, &json!({&id0: -3})).unwrap();
        assert_eq!(rows[0]["count"].as_f64(), Some(0.0));
        let rows = room_counts(&mut w, 10.0, &json!({&id0: 2.9})).unwrap();
        assert_eq!(rows[0]["count"].as_f64(), Some(2.0));
    }
}
