//! furnish-model.js (first half) — furnishing on a BimCraft model (0.8 EG.60, session bim_PART_2): the rooms the walls
//! enclose on a level (`levelRooms`) and the room-size kind guess (`guessKind`). No DOM (the JavaScript 0.14.0
//! `app/furnish-model.js`); `roomOpenings`/`furnishPlan`/`fitCheck` wait with model-arcs, furnish.js and fit-check.js.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use crate::api::R;
use crate::draw::slabs::storey_loops;
use crate::draw::writer::W;

/// A room the walls enclose on a level (plan mm).
#[derive(Debug, Clone, PartialEq)]
pub struct RoomRow {
    pub index: usize,
    pub poly: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
    pub area: f64,
    pub centroid: [f64; 2],
}

/// `guessKind(areaM2)`: bath | office | bedroom | living (a guess only; the person says which kind).
pub fn guess_kind(area_m2: f64) -> &'static str {
    if area_m2 < 6.0 {
        "bath"
    } else if area_m2 < 10.0 {
        "office"
    } else if area_m2 < 20.0 {
        "bedroom"
    } else {
        "living"
    }
}

/// `levelRooms(ed, storey)`: the rooms the walls enclose on a level (`storeyLoops(w, sid).rooms`), by the storey's
/// GlobalId; [] when the level is not in the model.
pub fn level_rooms(w: &mut W<'_>, storey: &str) -> R<Vec<RoomRow>> {
    let Some(sid) = w.by_guid(storey)? else { return Ok(Vec::new()) };
    let loops = storey_loops(w, sid)?;
    Ok(loops
        .loops
        .rooms
        .into_iter()
        .enumerate()
        .map(|(index, r)| RoomRow { index, poly: r.poly, holes: r.holes, area: r.area, centroid: r.centroid })
        .collect())
}
