//! `wheel-pad.js` — tell a trackpad's two-finger swipe from a mouse wheel (0.7 D7.56). DOM-free, import-free.
//!
//! Both arrive as `wheel` events. A mouse wheel turns in steps (pixel deltas of 100 or 120, whole numbers; or lines,
//! deltaMode 1); a trackpad sends many small pixel deltas, usually with a sideways part, often fractional. A pinch on a
//! trackpad arrives with ctrlKey set and is never a swipe. Small pixel deltas that are not a wheel step count as a swipe,
//! even straight up and down.
//!
//!   PadDetector::new() · is_swipe(e) → true when this event is part of a trackpad swipe (not a pinch, not a mouse wheel)
//!
//! e: { ctrlKey?, deltaMode?, deltaX?, deltaY?, wheelDeltaY?, timeStamp? } (the fields of a wheel event the JS reads).

use serde_json::Value;

/// The detector of trackpad swipes (its `until` is the last time a swipe was seen + 400; the JS keeps it too).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadDetector {
    pub until: f64,
}

impl PadDetector {
    pub fn new() -> PadDetector {
        PadDetector { until: 0.0 }
    }

    /// `isSwipe(e)`: true when this wheel event is part of a trackpad swipe.
    pub fn is_swipe(&mut self, e: &Value) -> bool {
        let ctrl = e.get("ctrlKey") == Some(&Value::Bool(true));
        // JS: e.deltaMode !== 0 — a missing deltaMode is not 0, so the event is not a swipe
        let mode_ok = e.get("deltaMode").and_then(Value::as_f64) == Some(0.0);
        if ctrl || !mode_ok {
            return false;
        }
        let dx = e.get("deltaX").and_then(Value::as_f64).unwrap_or(0.0);
        let dy = e.get("deltaY").and_then(Value::as_f64).unwrap_or(0.0);
        let t = e.get("timeStamp").and_then(Value::as_f64).unwrap_or(0.0);
        let wdy = e.get("wheelDeltaY").and_then(Value::as_f64).filter(|v| v.is_finite());
        let dy_int = dy.is_finite() && dy.fract() == 0.0;
        let step = dx == 0.0 && (wdy.is_some_and(|w| w != 0.0 && w % 120.0 == 0.0) || (dy_int && dy.abs() >= 50.0));
        if step {
            return false;
        }
        if dx != 0.0 || !dy_int || dy.abs() < 50.0 {
            self.until = t + 400.0;
            return true;
        }
        false
    }
}
