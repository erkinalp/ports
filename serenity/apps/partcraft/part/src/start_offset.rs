//! start-offset.js — 0.13 MW.6: where an Extrude, Cut or Revolve starts. From the sketch plane (the default, nothing
//! stored), an offset distance from it, or (extrude and cut) from a flat face or plane.
//!
//!   f.start        absent = the sketch plane · 'offset' · 'face'
//!   f.startOffset  mm. Extrude and cut: positive runs the way the feature runs (a cut runs into the body, Reverse
//!                  flips it). Revolve: positive is along the sketch's normal.
//!   f.startFace    a PlaneRef (design-features.js) for start 'face'; the plane must be parallel to the sketch.
//!
//! The feature then behaves exactly as if its sketch sat on the start plane: [`start_frame`] returns the sketch's
//! frame moved there, and the builders use that frame for everything after it. So every end condition (blind,
//! mid-plane, through all, up to, offset, vertex, next, two directions, taper) is measured from the start, and the
//! faces it names ('start', the sides) are where the material really begins. DOM-free.

use crate::i18n::t;
use crate::js;
use crate::jv;
use crate::refgeom::PlaneRes;
use crate::vec::{self as v, Frame};
use serde_json::Value;

/// The start modes.
pub const START_MODES: [&str; 3] = ["sketch", "offset", "face"];

/// `startMoves(f)`: does this feature start anywhere but the sketch plane?
pub fn start_moves(f: &Value) -> bool {
    match f.get("start").and_then(Value::as_str) {
        Some("offset") => {
            // `Math.abs(Number(f.startOffset || 0)) > 0`
            let raw = f.get("startOffset");
            let num = match raw {
                None | Some(Value::Null) => 0.0,
                Some(x) => {
                    if jv::truthy(Some(x)) {
                        js::str_num(&js::str_of(Some(x)))
                    } else {
                        0.0
                    }
                }
            };
            num.abs() > 0.0
        }
        Some("face") => true,
        _ => false,
    }
}

/// The sketch's frame moved to the feature's start plane. `run` = +1 or −1, the way the feature runs along the
/// sketch normal (extrude: its direction sign; revolve: +1). `resolve_plane` resolves a `startFace` to its plane.
pub fn start_frame(
    f: &Value,
    frame: &Frame,
    resolve_plane: &dyn Fn(&Value) -> Result<PlaneRes, String>,
    run: f64,
) -> Result<Frame, String> {
    let off = match f.get("start").and_then(Value::as_str) {
        Some("offset") => {
            let raw = f.get("startOffset");
            let num = match raw {
                None | Some(Value::Null) => 0.0,
                Some(x) => {
                    if jv::truthy(Some(x)) {
                        js::str_num(&js::str_of(Some(x)))
                    } else {
                        0.0
                    }
                }
            };
            // `Number(f.startOffset) || 0`
            let num = if num.is_nan() { 0.0 } else { num };
            num * run
        }
        Some("face") => {
            let Some(face) = f.get("startFace").filter(|x| jv::truthy(Some(x))) else {
                return Err(t("model.start.face_pick", &[]));
            };
            let tp = resolve_plane(face)?;
            let tn = tp.frame.n;
            if v::dot(v::norm(tn), frame.n).abs() < 1.0 - 1e-9 {
                return Err(t("model.start.face_parallel", &[]));
            }
            v::dot(v::sub(tp.frame.o, frame.o), frame.n)
        }
        _ => return Ok(*frame),
    };
    if off == 0.0 {
        return Ok(*frame);
    }
    Ok(Frame { o: v::add(frame.o, v::mul(frame.n, off)), ..*frame })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vec::V3;

    fn front() -> Frame {
        v::base_plane("front").unwrap_or(Frame { o: [0.0; 3], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], n: [0.0, 0.0, 1.0] })
    }
    fn plane(o: V3, n: V3) -> impl Fn(&Value) -> Result<PlaneRes, String> {
        move |_| Ok(PlaneRes { frame: v::frame_for(n, o), center: None })
    }

    #[test]
    fn which_features_move() {
        assert!(!start_moves(&serde_json::json!({})));
        assert!(!start_moves(&serde_json::json!({"start":"sketch"})));
        assert!(!start_moves(&serde_json::json!({"start":"offset"})));
        assert!(!start_moves(&serde_json::json!({"start":"offset","startOffset":0})));
        assert!(start_moves(&serde_json::json!({"start":"offset","startOffset":-2.5})));
        assert!(!start_moves(&serde_json::json!({"start":"offset","startOffset":"x"})));
        assert!(start_moves(&serde_json::json!({"start":"face"})));
        assert_eq!(START_MODES, ["sketch", "offset", "face"]);
    }

    #[test]
    fn the_frame_moves_to_the_start_plane() {
        let f = front();
        // from the sketch plane: the frame comes back as it was
        let same = start_frame(&serde_json::json!({}), &f, &plane([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), 1.0).expect("same");
        assert_eq!(same, f);
        let same = start_frame(&serde_json::json!({"start":"sketch"}), &f, &plane([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), -1.0).expect("same");
        assert_eq!(same, f);
        // an offset, either way the feature runs
        let up =
            start_frame(&serde_json::json!({"start":"offset","startOffset":5}), &f, &plane([0.0; 3], [0.0, 0.0, 1.0]), 1.0).expect("up");
        assert_eq!(up.o, [0.0, 0.0, 5.0]);
        let down =
            start_frame(&serde_json::json!({"start":"offset","startOffset":5}), &f, &plane([0.0; 3], [0.0, 0.0, 1.0]), -1.0).expect("down");
        assert_eq!(down.o, [0.0, 0.0, -5.0]);
        let zero =
            start_frame(&serde_json::json!({"start":"offset","startOffset":0}), &f, &plane([0.0; 3], [0.0, 0.0, 1.0]), 1.0).expect("zero");
        assert_eq!(zero, f);
        // from a parallel face: the distance from the sketch plane along its normal
        let p = plane([0.0, 0.0, 10.0], [0.0, 0.0, 1.0]);
        let face = start_frame(&serde_json::json!({"start":"face","startFace":{"kind":"face"}}), &f, &p, 1.0).expect("face");
        assert_eq!(face.o, [0.0, 0.0, 10.0]);
        // the other side of the sketch: the plane's normal is opposite, the offset follows its position
        let p = plane([0.0, 0.0, -4.0], [0.0, 0.0, -1.0]);
        let face = start_frame(&serde_json::json!({"start":"face","startFace":{"kind":"face"}}), &f, &p, 1.0).expect("face");
        assert_eq!(face.o, [0.0, 0.0, -4.0]);
        // a face that is not parallel is refused
        let p = plane([0.0, 0.0, 10.0], [1.0, 0.0, 0.0]);
        let err = start_frame(&serde_json::json!({"start":"face","startFace":{"kind":"face"}}), &f, &p, 1.0).err().unwrap_or_default();
        assert_eq!(err, t("model.start.face_parallel", &[]));
        // no face picked
        let err = start_frame(&serde_json::json!({"start":"face"}), &f, &plane([0.0; 3], [0.0, 0.0, 1.0]), 1.0).err().unwrap_or_default();
        assert_eq!(err, t("model.start.face_pick", &[]));
        // the plane's own frame axes do not change with the moved origin
        assert_eq!(up.x, f.x);
        assert_eq!(up.y, f.y);
        assert_eq!(up.n, f.n);
    }
}
