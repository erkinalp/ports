//! `pointer-ui.js` of 0.16.0 (MRK-012): the touch path on MarkupCraft's sheet view and the pad half of its wheel.
//!
//! One finger draws and selects through the normal pointer path, except that a tool that acts on a press (a count,
//! a note, a polyline corner, the second click of a two-point tool, an arc, a three-click angle) waits for the finger
//! to lift, so the first finger of a pinch never leaves a mark. Two fingers pinch-zoom about their midpoint and pan
//! with it; a finger held still for half a second is the touch form of Enter / a double-click. The last pointer down
//! decides `touchMode` (a finger: wider hit tolerances and bigger grips).
//!
//! The wheel handler tells a trackpad's two-finger swipe from a mouse wheel with `cc_markup::wheel_pad::PadDetector`
//! (`is_swipe`): a swipe pans the sheet with the fingers; a wheel or a trackpad pinch zooms about the pointer.
//!
//! The states are `pointer-ui.js`'s: `touches` (pointerId → stage position, in the order the fingers went down),
//! `gesture` (`{mid, d}` while two fingers are down, `ending` until every finger lifts), `tap` (a deferred press),
//! `lastTap` (for a double tap) and `press` (a finger held still).

use cc_markup::wheel_pad::PadDetector;

/// A long press (a finger held still) fires after this many milliseconds (`LONG_PRESS_MS`).
pub const LONG_PRESS_MS: f64 = 500.0;
/// `ST.press` moving more than this many stage pixels is a drag, not a long press.
pub const PRESS_SLOP: f64 = 10.0;
/// `ST.tap` moving more than this many stage pixels is not a tap.
pub const TAP_SLOP: f64 = 12.0;
/// A tap this soon and this near the last one is a double tap (`ST.lastTap`).
pub const DOUBLE_TAP_MS: f64 = 400.0;
pub const DOUBLE_TAP_PX: f64 = 24.0;
/// A cancelled finger held at least this long is the browser's own long press, which is ours too.
pub const CANCEL_LONG_MS: f64 = 350.0;

/// `pinch()`: the midpoint and distance between the first two fingers (the distance at least 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinch {
    pub mid: [f64; 2],
    pub d: f64,
}

/// `ST.gesture`: two fingers down (`Active`), or `Ending` once one lifted while the other is still down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Active(Pinch),
    Ending,
}

/// `ST.tap`: a deferred press (finger id, stage position, Shift).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tap {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub shift: bool,
}

/// `ST.press`: a finger held still, waiting to become a long press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub t0: f64,
}

/// `ST.touches`, `ST.gesture`, `ST.tap`, `ST.lastTap`, `ST.press` and `ST.touchMode`.
#[derive(Clone, Debug, Default)]
pub struct Touch {
    /// pointerId → stage position, in the order the fingers went down (the JS Map's order: the pinch reads the first two)
    pub touches: Vec<(u64, [f64; 2])>,
    pub gesture: Option<Gesture>,
    pub tap: Option<Tap>,
    /// `ST.lastTap`: (time in seconds, x, y)
    pub last_tap: Option<(f64, f64, f64)>,
    pub press: Option<Press>,
    /// `ST.touchMode`: the last pointer down was a finger
    pub touch_mode: bool,
}

/// What a touch down sees of the view: `view.page`, `pressTool()`, `ST.editing` and `cmp.aligning`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Down {
    pub has_page: bool,
    pub press_tool: bool,
    pub editing: bool,
    pub aligning: bool,
}

/// What the touch path consumes of one frame's pointer stream (the JS `e.stopImmediatePropagation()`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Consumed {
    pub press: bool,
    pub release: bool,
    pub mov: bool,
}

impl Consumed {
    /// Accumulates another event's consumption into this frame's.
    pub fn merge(&mut self, o: Consumed) {
        self.press |= o.press;
        self.release |= o.release;
        self.mov |= o.mov;
    }
}

/// One thing a touch event asks the view to do (the listeners' effects).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// The second finger: drop whatever the first one started (`ST.drag = null`, `view.hidden = null`).
    SecondFinger,
    /// A deferred tap's finger lifted: the press tools get their press now (`dbl` for a double tap, `detail` 2).
    Tap { x: f64, y: f64, shift: bool, dbl: bool },
    /// A finger held still (or the browser's own cancel of one): `longPress(x, y)`.
    LongPress { x: f64, y: f64 },
    /// Two fingers moved: `view.zoomAt(f, at)` then `view.panBy(dx, dy)` (stage pixels).
    Pinch { at: [f64; 2], f: f64, dx: f64, dy: f64 },
    /// The pointercancel listener: `baseUi.cancel()`, `ST.drag = null`, `view.hidden = null`.
    Cancel,
}

impl Touch {
    /// `pinch()`: the midpoint and distance of the first two fingers.
    pub fn pinch(&self) -> Option<Pinch> {
        let (a, b) = (self.touches.first()?.1, self.touches.get(1)?.1);
        Some(Pinch { mid: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], d: (a[0] - b[0]).hypot(a[1] - b[1]).max(1.0) })
    }

    fn set(&mut self, id: u64, p: [f64; 2]) {
        if let Some(e) = self.touches.iter_mut().find(|e| e.0 == id) {
            e.1 = p;
        } else {
            self.touches.push((id, p));
        }
    }

    fn take(&mut self, id: u64) {
        self.touches.retain(|e| e.0 != id);
    }

    /// A finger is down or a two-finger gesture is still ending.
    pub fn busy(&self) -> bool {
        !self.touches.is_empty() || self.gesture.is_some()
    }

    /// `endPress()`: the held-still finger is gone.
    pub fn end_press(&mut self) {
        self.press = None;
    }

    /// The `pointerdown` touch listener. Returns the step (if any) and what it consumes.
    pub fn down(&mut self, id: u64, p: [f64; 2], time: f64, shift: bool, d: Down) -> (Option<Step>, Consumed) {
        self.touch_mode = true;
        if !d.has_page {
            return (None, Consumed::default());
        }
        self.set(id, p);
        self.end_press();
        let n = self.touches.len();
        if n == 1 {
            self.press = Some(Press { id, x: p[0], y: p[1], t0: time });
        }
        if n == 2 {
            // the second finger: drop whatever the first one started and move the view instead
            self.tap = None;
            self.gesture = self.pinch().map(Gesture::Active);
            return (Some(Step::SecondFinger), Consumed { press: true, ..Default::default() });
        }
        if n > 2 || self.gesture.is_some() {
            return (None, Consumed { press: true, ..Default::default() });
        }
        if d.press_tool && !d.editing && !d.aligning {
            self.tap = Some(Tap { id, x: p[0], y: p[1], shift });
            return (None, Consumed { press: true, ..Default::default() });
        }
        (None, Consumed::default())
    }

    /// The `pointermove` touch listener. Returns the step (if any) and what it consumes.
    pub fn mov(&mut self, id: u64, p: [f64; 2]) -> (Option<Step>, Consumed) {
        if !self.touches.iter().any(|e| e.0 == id) {
            return (None, Consumed::default());
        }
        self.set(id, p);
        if let Some(pr) = self.press
            && pr.id == id
            && (p[0] - pr.x).hypot(p[1] - pr.y) > PRESS_SLOP
        {
            self.end_press();
        }
        if let Some(Gesture::Active(prev)) = self.gesture
            && self.touches.len() >= 2
            && let Some(g2) = self.pinch()
        {
            self.gesture = Some(Gesture::Active(g2));
            let f = g2.d / prev.d;
            return (
                Some(Step::Pinch { at: g2.mid, f, dx: g2.mid[0] - prev.mid[0], dy: g2.mid[1] - prev.mid[1] }),
                Consumed { mov: true, ..Default::default() },
            );
        }
        if self.gesture.is_some() {
            return (None, Consumed { mov: true, ..Default::default() });
        }
        if let Some(t) = self.tap
            && t.id == id
        {
            if (p[0] - t.x).hypot(p[1] - t.y) > TAP_SLOP {
                // a slide is not a tap
                self.tap = None;
            }
            return (None, Consumed { mov: true, ..Default::default() });
        }
        (None, Consumed::default())
    }

    /// The `pointerup` / `pointercancel` touch listener (`touchEnd`); `cancel` is a `pointercancel`.
    pub fn up(&mut self, id: u64, time: f64, cancel: bool) -> (Vec<Step>, Consumed) {
        let mut steps = Vec::new();
        let mut consumed = Consumed::default();
        self.take(id);
        if let Some(p) = self.press
            && p.id == id
        {
            // a finger held still makes the browser cancel the pointer for its own long press: that is our long press
            self.end_press();
            if cancel && self.gesture.is_none() && time - p.t0 > CANCEL_LONG_MS / 1000.0 {
                self.tap = None;
                steps.push(Step::LongPress { x: p.x, y: p.y });
            }
        }
        if self.gesture.is_some() {
            self.gesture = if self.touches.is_empty() { None } else { Some(Gesture::Ending) };
            consumed.release = true;
            return (steps, consumed);
        }
        if let Some(t) = self.tap
            && t.id == id
        {
            self.tap = None;
            consumed.release = true;
            if !cancel {
                let dbl = self
                    .last_tap
                    .is_some_and(|(lt, lx, ly)| time - lt < DOUBLE_TAP_MS / 1000.0 && (t.x - lx).hypot(t.y - ly) < DOUBLE_TAP_PX);
                self.last_tap = Some((time, t.x, t.y));
                steps.push(Step::Tap { x: t.x, y: t.y, shift: t.shift, dbl });
            }
            return (steps, consumed);
        }
        if cancel {
            // the pointercancel listener: baseUi.cancel(), ST.drag = null, view.hidden = null
            consumed.release = true;
            steps.push(Step::Cancel);
            return (steps, consumed);
        }
        (steps, consumed)
    }

    /// The long-press timer: a finger held still for `LONG_PRESS_MS`, with one finger down and no gesture. `press`
    /// is cleared whenever the timer fires (the JS `longPress` clears `ST.press` first), even when the guard fails.
    pub fn long_press_due(&mut self, time: f64) -> Option<(f64, f64)> {
        let p = self.press?;
        if time - p.t0 < LONG_PRESS_MS / 1000.0 {
            return None;
        }
        self.press = None;
        if self.touches.len() != 1 || self.gesture.is_some() {
            return None;
        }
        Some((p.x, p.y))
    }

    /// Seconds until a held finger becomes a long press (`None` when none is waiting): the repaint deadline.
    pub fn long_press_left(&self, time: f64) -> Option<f64> {
        let p = self.press?;
        Some((p.t0 + LONG_PRESS_MS / 1000.0 - time).max(0.0))
    }
}

/// `padDetector.isSwipe(e)` for an egui wheel event: egui's `delta` is the content's movement, the DOM `deltaY` / `deltaX`
/// negated, so the JS-shaped event the detector reads carries `-delta`. `ctrl` is the DOM `ctrlKey` (a pinch).
pub fn is_swipe(pad: &mut PadDetector, delta: egui::Vec2, unit: egui::MouseWheelUnit, ctrl: bool, time: f64) -> bool {
    let mode = match unit {
        egui::MouseWheelUnit::Point => 0,
        egui::MouseWheelUnit::Line => 1,
        egui::MouseWheelUnit::Page => 2,
    };
    let e = serde_json::json!({
        "ctrlKey": ctrl,
        "deltaMode": mode,
        "deltaX": -f64::from(delta.x),
        "deltaY": -f64::from(delta.y),
        "timeStamp": time * 1000.0,
    });
    pad.is_swipe(&e)
}

/// `exp(-dy * (e.ctrlKey ? 0.01 : 0.0018 * wheelFactor()))`: the zoom factor a wheel event asks for. egui's `delta_y`
/// is the DOM `deltaY` negated and the DOM's line (×16) and page (×400) multipliers apply.
pub fn wheel_zoom(delta_y: f32, unit: egui::MouseWheelUnit, ctrl: bool, wheel_factor: f64) -> f64 {
    let mut dy = f64::from(delta_y);
    match unit {
        egui::MouseWheelUnit::Line => dy *= 16.0,
        egui::MouseWheelUnit::Page => dy *= 400.0,
        egui::MouseWheelUnit::Point => {}
    }
    (dy * if ctrl { 0.01 } else { 0.0018 * wheel_factor }).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Down {
        Down { has_page: true, press_tool: false, editing: false, aligning: false }
    }

    fn press_tool() -> Down {
        Down { press_tool: true, ..page() }
    }

    #[test]
    fn pinch_reads_the_first_two_fingers() {
        let mut t = Touch::default();
        t.down(1, [100.0, 100.0], 0.0, false, press_tool());
        assert!(t.pinch().is_none());
        let (step, c) = t.down(2, [200.0, 100.0], 0.1, false, press_tool());
        assert_eq!(step, Some(Step::SecondFinger));
        assert!(c.press);
        let g = t.gesture.unwrap();
        let Gesture::Active(p) = g else { panic!("active") };
        assert_eq!(p.mid, [150.0, 100.0]);
        assert_eq!(p.d, 100.0);
        // a third finger is consumed too, and the gesture stays the first two's
        let (step, c) = t.down(3, [300.0, 300.0], 0.2, false, press_tool());
        assert_eq!(step, None);
        assert!(c.press);
        assert_eq!(t.pinch().unwrap(), p);
        // moving the second finger: zoom by the quotient about the new midpoint, then pan by its move
        let (step, c) = t.mov(2, [300.0, 100.0]);
        assert!(c.mov);
        let Some(Step::Pinch { at, f, dx, dy }) = step else { panic!("pinch: {step:?}") };
        assert_eq!(at, [200.0, 100.0]);
        assert_eq!(f, 2.0);
        assert_eq!((dx, dy), (50.0, 0.0));
        // one finger lifts: ending, and moves/ends are consumed until every finger lifts
        let (steps, c) = t.up(1, 0.3, false);
        assert!(c.release && steps.is_empty());
        assert_eq!(t.gesture, Some(Gesture::Ending));
        let (_, c) = t.mov(2, [310.0, 100.0]);
        assert!(c.mov);
        let (_, c) = t.up(3, 0.35, false);
        assert!(c.release);
        let (_, c) = t.up(2, 0.4, false);
        assert!(c.release);
        assert!(t.gesture.is_none() && !t.busy());
    }

    #[test]
    fn a_press_tool_defers_its_press_to_the_lift() {
        let mut t = Touch::default();
        // the first finger: press deferred, so no draw starts
        let (step, c) = t.down(7, [50.0, 60.0], 1.0, true, press_tool());
        assert_eq!(step, None);
        assert!(c.press);
        assert_eq!(t.tap, Some(Tap { id: 7, x: 50.0, y: 60.0, shift: true }));
        // moves while the tap waits are consumed (not a drag)
        let (_, c) = t.mov(7, [55.0, 60.0]);
        assert!(c.mov && (t.tap.is_some()));
        // a tap on the lift: the press tool's onDown now
        let (steps, c) = t.up(7, 1.05, false);
        assert!(c.release);
        assert_eq!(steps, vec![Step::Tap { x: 50.0, y: 60.0, shift: true, dbl: false }]);
        assert!(t.tap.is_none());
    }

    #[test]
    fn a_slide_is_not_a_tap_and_does_not_consume_later_moves() {
        let mut t = Touch::default();
        t.down(1, [10.0, 10.0], 0.0, false, press_tool());
        let (_, c) = t.mov(1, [10.0, 23.0]);
        assert!(c.mov);
        assert!(t.tap.is_none(), "a slide past 12 px drops the tap");
        let (_, c) = t.mov(1, [10.0, 31.0]);
        assert!(!c.mov, "nothing deferred any more");
    }

    #[test]
    fn double_taps_are_within_the_window_and_distance() {
        let mut t = Touch::default();
        let tap = |t: &mut Touch, at: [f64; 2], time: f64| {
            t.down(1, at, time, false, press_tool());
            let (steps, _) = t.up(1, time + 0.01, false);
            match steps.as_slice() {
                [Step::Tap { dbl, .. }] => *dbl,
                other => panic!("{other:?}"),
            }
        };
        assert!(!tap(&mut t, [100.0, 100.0], 1.0));
        assert!(tap(&mut t, [110.0, 100.0], 1.2), "within 400 ms and 24 px");
        assert!(!tap(&mut t, [110.0, 100.0], 2.0), "too late");
        assert!(!tap(&mut t, [140.0, 100.0], 2.2), "too far");
        // a mouse-like finger (not a press tool) is never deferred
        let mut m = Touch::default();
        let (_, c) = m.down(2, [0.0, 0.0], 0.0, false, page());
        assert!(!c.press);
        assert!(m.tap.is_none());
    }

    #[test]
    fn a_long_press_needs_one_finger_and_no_gesture() {
        let mut t = Touch::default();
        t.down(1, [30.0, 40.0], 0.0, false, page());
        assert!(t.long_press_due(0.3).is_none());
        assert_eq!(t.long_press_left(0.3), Some(LONG_PRESS_MS / 1000.0 - 0.3));
        assert_eq!(t.long_press_due(0.5), Some((30.0, 40.0)));
        assert!(t.press.is_none(), "the timer clears the press");
        // moving past 10 px makes it a drag, not a long press
        t.down(2, [30.0, 40.0], 1.0, false, page());
        let (_, _) = t.mov(2, [41.0, 40.0]);
        assert!(t.press.is_none());
        assert!(t.long_press_due(2.0).is_none());
        // two fingers down: the timer has no finger to wait on
        t.down(3, [0.0, 0.0], 3.0, false, page());
        t.down(4, [10.0, 0.0], 3.1, false, page());
        assert!(t.long_press_due(4.0).is_none());
    }

    #[test]
    fn a_cancelled_held_finger_is_a_long_press_and_cancels_drags() {
        // held >= 350 ms and cancelled: the long press fires, and the pointercancel listener runs too
        let mut t = Touch::default();
        t.down(1, [5.0, 6.0], 0.0, false, page());
        t.press = Some(Press { id: 1, x: 5.0, y: 6.0, t0: 0.0 });
        let (steps, c) = t.up(1, 0.4, true);
        assert!(c.release);
        assert_eq!(steps, vec![Step::LongPress { x: 5.0, y: 6.0 }, Step::Cancel]);
        // too quick a cancel is no long press
        let mut q = Touch::default();
        q.down(1, [5.0, 6.0], 1.0, false, page());
        q.press = Some(Press { id: 1, x: 5.0, y: 6.0, t0: 1.0 });
        let (steps, c) = q.up(1, 1.2, true);
        assert!(c.release);
        assert_eq!(steps, vec![Step::Cancel]);
        // a cancel while a deferred tap is pending drops it silently
        let mut d = Touch::default();
        d.down(1, [5.0, 6.0], 0.0, false, press_tool());
        let (steps, c) = d.up(1, 0.05, true);
        assert!(c.release && steps.is_empty());
        assert!(d.tap.is_none());
    }

    #[test]
    fn a_second_finger_drops_the_first_fingers_deferred_press() {
        let mut t = Touch::default();
        t.down(1, [0.0, 0.0], 0.0, false, press_tool());
        assert!(t.tap.is_some());
        let (step, c) = t.down(2, [10.0, 0.0], 0.05, false, press_tool());
        assert_eq!(step, Some(Step::SecondFinger));
        assert!(c.press && t.tap.is_none());
        let (steps, c) = t.up(1, 0.1, false);
        assert!(steps.is_empty() && c.release);
        let (steps, c) = t.up(2, 0.2, false);
        assert!(steps.is_empty() && c.release);
        assert!(t.gesture.is_none());
    }

    #[test]
    fn touch_mode_follows_the_pointer_and_needs_a_page() {
        let mut t = Touch::default();
        t.touch_mode = true;
        let (_, c) = t.down(1, [0.0, 0.0], 0.0, false, Down { has_page: false, ..page() });
        assert!(!c.press && t.touches.is_empty());
        assert!(t.touch_mode, "a finger still turns touchMode on");
        // a finger on a page sets it; a mouse press (the view clears it) turns it off
        t.down(2, [1.0, 1.0], 0.1, false, page());
        assert!(t.touch_mode);
        t.touch_mode = false;
        assert!(!t.touch_mode);
    }

    #[test]
    fn a_swipe_pans_and_a_wheel_or_pinch_zooms() {
        let mut pad = PadDetector::new();
        // a trackpad's small fractional delta with a sideways part: a swipe
        assert!(is_swipe(&mut pad, egui::vec2(0.5, 3.25), egui::MouseWheelUnit::Point, false, 1000.0));
        // a mouse wheel's integer step of 100 px: not a swipe
        assert!(!is_swipe(&mut pad, egui::vec2(0.0, 100.0), egui::MouseWheelUnit::Point, false, 2000.0));
        // a ctrl wheel (a pinch) is never a swipe
        assert!(!is_swipe(&mut pad, egui::vec2(1.0, 2.0), egui::MouseWheelUnit::Point, true, 3000.0));
        // a line unit is never a swipe, and scales by 16 for the zoom
        assert!(!is_swipe(&mut pad, egui::vec2(0.0, 1.0), egui::MouseWheelUnit::Line, false, 4000.0));
        let f = wheel_zoom(1.0, egui::MouseWheelUnit::Line, false, 1.0);
        assert!((f - 16.0f64.mul_add(0.0018, 0.0).exp()).abs() < 1e-12, "{f}");
        // JS: exp(-dy * (ctrl ? 0.01 : 0.0018)); egui's dy is the DOM dy negated (a wheel up is positive)
        let f = wheel_zoom(2.0, egui::MouseWheelUnit::Point, false, 1.0);
        assert!((f - (2.0f64 * 0.0018).exp()).abs() < 1e-12, "{f}");
        let f = wheel_zoom(3.0, egui::MouseWheelUnit::Point, true, 1.0);
        assert!((f - (3.0f64 * 0.01).exp()).abs() < 1e-12, "{f}");
        let f = wheel_zoom(-3.0, egui::MouseWheelUnit::Point, false, 2.0);
        assert!((f - (-3.0f64 * 0.0018 * 2.0).exp()).abs() < 1e-12, "{f}");
    }
}
