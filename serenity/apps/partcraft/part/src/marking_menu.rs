//! marking-menu.js — a ring of up to eight commands that opens round the pointer (0.13 MW.22). The pure part (tested
//! in Node, no DOM):
//!
//!   sector_of(dx, dy, n, dead)      which of n directions the offset points to: 0 = up, then clockwise; -1 inside the
//!                                   dead zone (radius `dead` px). A border belongs to the sector clockwise of it.
//!   resolve_ring(context, userRings, defaults, known)
//!                                   the n slots (command id or none) of a context: the person's edits laid over the
//!                                   defaults. A slot the person set to null is empty; an id the app does not know is
//!                                   dropped, and for a person's id the default takes its place.
//!   judge_press(from, to, elapsed, …) what a right-button press and release was: 'click' (moved 4 px or less),
//!                                   'flick' (a quick move away, with its sector) or 'pan' (anything else).
//!
//! The DOM part (`openRing`, `flash`) is the UI's.

use crate::js;
use crate::jv;
use serde_json::Value;

/// Slots in the ring.
pub const RING_SLOTS: usize = 8;
/// Radius of the dead zone in pixels.
pub const DEAD_ZONE: f64 = 14.0;
/// How long a flick may take, ms.
pub const FLICK_DELAY: f64 = 180.0;
/// Movement that is still a click, px.
pub const PAN_PX: f64 = 4.0;

/// `sectorOf(dx, dy, n, dead)`: which of n directions (0 = up, clockwise), or -1 inside the dead zone.
pub fn sector_of(dx: f64, dy: f64, n: usize, dead: f64) -> i32 {
    if n == 0 || !dx.is_finite() || !dy.is_finite() {
        return -1;
    }
    if js::hypot2(dx, dy) < dead {
        return -1;
    }
    let mut a = js::atan2(dx, -dy); // 0 = up, positive clockwise
    if a < 0.0 {
        a += 2.0 * std::f64::consts::PI;
    }
    let w = 2.0 * std::f64::consts::PI / js::f(n);
    let q = ((a + w / 2.0 + 1e-12) / w).floor();
    let ni = i64::try_from(n).unwrap_or(1);
    let m = js::i64_of(q).rem_euclid(ni);
    i32::try_from(m).unwrap_or(0)
}

/// `resolveRing(context, userRings, defaults, known)`: the slots of a context: command ids (or none) for 0..n-1.
pub fn resolve_ring(
    context: &str,
    user_rings: Option<&Value>,
    defaults: Option<&Value>,
    known: Option<&dyn Fn(&str) -> bool>,
    n: usize,
) -> Vec<Option<String>> {
    let ok = |id: Option<&Value>| -> Option<String> {
        let s = id?.as_str()?;
        if s.is_empty() || known.is_some_and(|k| !k(s)) {
            return None;
        }
        Some(s.to_string())
    };
    let base: Option<&Vec<Value>> = defaults.and_then(|d| d.get(context)).and_then(Value::as_array);
    let mine: Option<&Vec<Value>> = user_rings.and_then(|r| r.get(context)).and_then(Value::as_array);
    let mut out: Vec<Option<String>> = Vec::with_capacity(n);
    for i in 0..n {
        let d = ok(base.and_then(|b| b.get(i)));
        let u = mine.and_then(|m| m.get(i));
        match u {
            Some(Value::Null) => out.push(None),    // the person emptied the slot
            Some(x) => out.push(ok(Some(x)).or(d)), // not set, or an id that is gone: the default
            None => out.push(d),
        }
    }
    out
}

/// What a right-button press and release was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    /// "click", "flick" or "pan".
    pub kind: &'static str,
    /// The sector of a flick (-1 otherwise).
    pub sector: i32,
}

/// The options of [`judge_press`] (the JS defaults).
#[derive(Clone, Copy, Debug)]
pub struct PressOpts {
    pub n: usize,
    pub pan_px: f64,
    pub flick_min: f64,
    pub delay: f64,
}

impl Default for PressOpts {
    fn default() -> Self {
        PressOpts { n: RING_SLOTS, pan_px: PAN_PX, flick_min: 24.0, delay: FLICK_DELAY }
    }
}

/// `judgePress({ from, to, elapsed, … })`: 'click' | 'flick' | 'pan'.
pub fn judge_press(from: (f64, f64), to: (f64, f64), elapsed: f64, o: &PressOpts) -> Press {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let d = js::hypot2(dx, dy);
    if d <= o.pan_px {
        return Press { kind: "click", sector: -1 };
    }
    if elapsed < o.delay && d >= o.flick_min {
        let s = sector_of(dx, dy, o.n, js::min(DEAD_ZONE, o.flick_min));
        if s >= 0 {
            return Press { kind: "flick", sector: s };
        }
    }
    Press { kind: "pan", sector: -1 }
}

/// The slot object of a ring, for callers that carry more than the id (not part of the pure JS test, here as data).
pub fn slot_json(id: Option<&str>, label: Option<&str>, icon: Option<&str>, disabled: bool) -> Value {
    jv::obj(vec![
        ("id", id.map_or(Value::Null, |s| s.into())),
        ("label", label.unwrap_or("").into()),
        ("icon", icon.unwrap_or("").into()),
        ("disabled", disabled.into()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sectors_round_the_ring() {
        // 0 = up, then clockwise
        assert_eq!(sector_of(0.0, -20.0, 8, 14.0), 0);
        assert_eq!(sector_of(20.0, 0.0, 8, 14.0), 2);
        assert_eq!(sector_of(0.0, 20.0, 8, 14.0), 4);
        assert_eq!(sector_of(-20.0, 0.0, 8, 14.0), 6);
        assert_eq!(sector_of(10.0, -10.0, 8, 14.0), 1);
        // inside the dead zone, even straight up
        assert_eq!(sector_of(0.0, -10.0, 8, 14.0), -1);
        // a border belongs to the sector clockwise of it: 45° clockwise from up is the border of sector 0 and 1
        assert_eq!(sector_of(1.0, -1.0, 8, 0.0), 1);
        // inside the dead zone, and exactly on its edge
        assert_eq!(sector_of(3.0, -4.0, 8, 14.0), -1);
        assert_eq!(sector_of(0.0, -14.0, 8, 14.0), 0);
        // guards
        assert_eq!(sector_of(f64::NAN, 0.0, 8, 14.0), -1);
        assert_eq!(sector_of(10.0, 0.0, 0, 14.0), -1);
        assert_eq!(sector_of(10.0, 0.0, 1, 0.0), 0);
        assert_eq!(sector_of(10.0, 0.0, 4, 0.0), 1);
    }

    #[test]
    fn rings_lay_the_person_s_edits_over_the_defaults() {
        let defaults = json!({"ctx": ["a", "b", null, "d"], "other": ["x"]});
        let mine = json!({"ctx": [null, "c", "", "gone"]});
        let known = |id: &str| id != "gone" && id != "b";
        let out = resolve_ring("ctx", Some(&mine), Some(&defaults), Some(&known), 5);
        // slot 0 emptied; slot 1 the person's id; slot 2 empty string asks for the default, which is none;
        // slot 3 the person's id is gone, the default is known and takes its place; slot 4 has no default
        assert_eq!(out, vec![None, Some("c".to_string()), None, Some("d".to_string()), None]);
        // the default "b" is not known: it is dropped
        let out = resolve_ring("ctx", None, Some(&defaults), Some(&known), 2);
        assert_eq!(out, vec![Some("a".to_string()), None]);
        // no rings at all
        let out = resolve_ring("none", None, None, None, 3);
        assert_eq!(out, vec![None, None, None]);
        // without `known` every non-empty string is taken
        let mine = json!({"ctx": ["any", "id"]});
        let out = resolve_ring("ctx", Some(&mine), None, None, 2);
        assert_eq!(out, vec![Some("any".to_string()), Some("id".to_string())]);
        // a default given as a non-array is none; a person's entry that is not an array is none
        let defaults = json!({"ctx": "not-an-array"});
        let mine = json!({"ctx": {"0": "a"}});
        assert_eq!(resolve_ring("ctx", Some(&mine), Some(&defaults), None, 1), vec![None]);
    }

    #[test]
    fn presses_are_clicks_flicks_or_pans() {
        let o = PressOpts::default();
        assert_eq!(judge_press((0.0, 0.0), (0.0, 0.0), 10.0, &o), Press { kind: "click", sector: -1 });
        assert_eq!(judge_press((0.0, 0.0), (4.0, 0.0), 10.0, &o), Press { kind: "click", sector: -1 });
        // too slow for a flick: a pan
        assert_eq!(judge_press((0.0, 0.0), (0.0, -30.0), 200.0, &o), Press { kind: "pan", sector: -1 });
        // a quick move away: a flick in its sector
        assert_eq!(judge_press((0.0, 0.0), (0.0, -30.0), 100.0, &o), Press { kind: "flick", sector: 0 });
        assert_eq!(judge_press((0.0, 0.0), (30.0, 0.0), 100.0, &o), Press { kind: "flick", sector: 2 });
        // not far enough for a flick, though quick
        assert_eq!(judge_press((0.0, 0.0), (10.0, 0.0), 100.0, &o), Press { kind: "pan", sector: -1 });
        // a flick exactly at the delay is not a flick
        assert_eq!(judge_press((0.0, 0.0), (0.0, -30.0), 180.0, &o), Press { kind: "pan", sector: -1 });
        // a flick in the dead zone (small flick_min) is a pan
        let small = PressOpts { flick_min: 10.0, ..PressOpts::default() };
        assert_eq!(judge_press((0.0, 0.0), (0.0, -8.0), 50.0, &small), Press { kind: "pan", sector: -1 });
        assert_eq!(judge_press((0.0, 0.0), (0.0, -10.0), 50.0, &small), Press { kind: "flick", sector: 0 });
        assert_eq!(judge_press((0.0, 0.0), (0.0, -20.0), 50.0, &small), Press { kind: "flick", sector: 0 });
        assert_eq!(RING_SLOTS, 8);
        assert_eq!((DEAD_ZONE, FLICK_DELAY, PAN_PX), (14.0, 180.0, 4.0));
        let s = slot_json(Some("extrude"), Some("Extrude"), Some("bi-box"), false);
        assert_eq!(s.get("id").and_then(Value::as_str), Some("extrude"));
    }
}
