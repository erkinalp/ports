//! ucsicon.js (CadCraft 0.16.0, MW.1203): the UCS icon, where it sits and what a pointer is over. No screen: a view is
//! given as numbers. Ported function for function.
//!
//! ```text
//! IconState, clean_icon_state(v)       the settings (on, origin, selectable); untrusted input is cleaned
//! icon_place(view, ucs, state, cube)   screen px of the icon origin and the screen directions of X and Y
//! grip_points(place)                   the three grips
//! icon_hit(p, place, grips, r, body)   what a screen point is over: origin, x, y, body or nothing
//! drag_ucs(kind, ucs, w)               the UCS after a grip is dragged to the world point w
//! ```
//!
//! Not ported: the paint (`paintUcsIcon`) and the click handling (`ucsicon-ui.js`), which need a window.

use cc_geom::P2;
use serde_json::Value;

use crate::geom::norm_angle;
use crate::jsmath::JsMath;

/// Length of an arm, px.
pub const ICON_L: f64 = 34.0;
/// Room for the arm letter beyond its end.
pub const LABEL: f64 = 14.0;
pub const MARGIN: f64 = ICON_L + LABEL;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconState {
    pub on: bool,
    pub origin: bool,
    pub selectable: bool,
}

impl Default for IconState {
    fn default() -> Self {
        IconState { on: true, origin: false, selectable: true }
    }
}

/// `cleanIconState(v)`: `on` and `selectable` unless exactly false, `origin` only when exactly true.
pub fn clean_icon_state(v: Option<&Value>) -> IconState {
    let get = |k: &str| v.and_then(|v| v.get(k));
    IconState {
        on: get("on") != Some(&Value::Bool(false)),
        origin: get("origin") == Some(&Value::Bool(true)),
        selectable: get("selectable") != Some(&Value::Bool(false)),
    }
}

/// The three settings behind UCSICON (`ctl.setOn`, `ctl.setOrigin`, `ctl.setSelectable`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSetting {
    On,
    Origin,
    Selectable,
}

/// A UCS as the icon needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconUcs {
    pub x: f64,
    pub y: f64,
    pub ang: f64,
}

/// The pane: its size in px, the view turn, and the world to pane map.
pub struct IconView<'a> {
    pub w: f64,
    pub h: f64,
    pub tw: f64,
    pub to_screen: &'a dyn Fn(f64, f64) -> P2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub ux: f64,
    pub uy: f64,
    pub vx: f64,
    pub vy: f64,
    pub at_origin: bool,
}

/// `iconPlace(v, ucs, state, { cube })`.
pub fn icon_place(v: &IconView, ucs: Option<IconUcs>, state: IconState, cube: bool) -> Place {
    let phi = ucs.map_or(0.0, |u| u.ang) - v.tw;
    let (ux, uy, vx, vy) = (phi.jcos(), -phi.jsin(), -phi.jsin(), -phi.jcos());
    let corner = Place {
        x: 18.0 + ICON_L * 0f64.max(-ux).max(-vx),
        y: v.h - 18.0 - ICON_L * 0f64.max(uy).max(vy),
        ux,
        uy,
        vx,
        vy,
        at_origin: false,
    };
    if !state.origin || cube {
        return corner;
    }
    let o = (v.to_screen)(ucs.map_or(0.0, |u| u.x), ucs.map_or(0.0, |u| u.y));
    let r = ICON_L + LABEL;
    let ends = [(0.0, 0.0), (ux * r, uy * r), (vx * r, vy * r)];
    let fits = ends.iter().all(|(dx, dy)| o.x + dx >= 4.0 && o.x + dx <= v.w - 4.0 && o.y + dy >= 4.0 && o.y + dy <= v.h - 4.0);
    if fits { Place { x: o.x, y: o.y, at_origin: true, ..corner } } else { corner }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grips {
    pub origin: P2,
    pub x: P2,
    pub y: P2,
}

pub fn grip_points(pl: &Place) -> Grips {
    Grips {
        origin: P2::new(pl.x, pl.y),
        x: P2::new(pl.x + pl.ux * ICON_L, pl.y + pl.uy * ICON_L),
        y: P2::new(pl.x + pl.vx * ICON_L, pl.y + pl.vy * ICON_L),
    }
}

fn dseg(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 != 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Origin,
    X,
    Y,
    Body,
}

/// `iconHit(p, place, { grips, r, body })`: the grips count only when `grips` (the icon is selected). The reference's
/// defaults are r 8 and body 6 (finger size: r 14).
pub fn icon_hit(p: P2, pl: Option<&Place>, grips: bool, r: f64, body: f64) -> Option<Hit> {
    let pl = pl?;
    let g = grip_points(pl);
    if grips {
        for (k, q) in [(Hit::Origin, g.origin), (Hit::X, g.x), (Hit::Y, g.y)] {
            if (p.x - q.x).hypot(p.y - q.y) <= r {
                return Some(k);
            }
        }
    }
    if dseg(p, g.origin, g.x) <= body || dseg(p, g.origin, g.y) <= body {
        return Some(Hit::Body);
    }
    if (p.x - pl.x).hypot(p.y - pl.y) <= body + 2.0 {
        return Some(Hit::Body);
    }
    None
}

/// `dragUcs(kind, ucs, w)`: Origin moves the UCS (angle kept), X points X at w, Y points Y at w (Body acts as X, as
/// any kind but origin and y does in the reference).
pub fn drag_ucs(kind: Hit, ucs: Option<IconUcs>, w: P2) -> IconUcs {
    let o = ucs.unwrap_or(IconUcs { x: 0.0, y: 0.0, ang: 0.0 });
    if kind == Hit::Origin {
        return IconUcs { x: w.x, y: w.y, ..o };
    }
    let d = (w.x - o.x).hypot(w.y - o.y);
    if d < 1e-12 {
        return o;
    }
    let a = (w.y - o.y).jatan2(w.x - o.x);
    IconUcs { ang: norm_angle(if kind == Hit::Y { a - core::f64::consts::FRAC_PI_2 } else { a }), ..o }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PI: f64 = core::f64::consts::PI;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }
    fn flip(x: f64, y: f64) -> P2 {
        P2::new(x, 600.0 - y)
    }
    fn view(tw: f64) -> IconView<'static> {
        IconView { w: 800.0, h: 600.0, tw, to_screen: &flip }
    }
    fn st(origin: bool) -> IconState {
        IconState { origin, ..IconState::default() }
    }
    fn at(x: f64, y: f64, ang: f64) -> Option<IconUcs> {
        Some(IconUcs { x, y, ang })
    }

    // The cases and numbers are those of the reference's test (tests/bin/test-cadcraft-ucsicon.mjs).
    #[test]
    fn the_state_is_cleaned() {
        assert_eq!(clean_icon_state(None), IconState { on: true, origin: false, selectable: true });
        let s = clean_icon_state(Some(&json!({ "origin": 1, "selectable": false })));
        assert!(!s.origin && !s.selectable && s.on);
        assert!(!clean_icon_state(Some(&json!("junk"))).origin);
        assert!(!clean_icon_state(Some(&json!({ "on": false }))).on);
        assert!(clean_icon_state(Some(&json!({ "origin": true }))).origin);
    }

    #[test]
    fn the_icon_sits_in_the_corner_or_at_the_origin() {
        let pl = icon_place(&view(0.0), None, st(false), false);
        assert!(!pl.at_origin && pl.x == 18.0 && near(pl.y, 582.0));
        assert!(near(pl.ux, 1.0) && near(pl.uy, 0.0) && near(pl.vx, 0.0) && near(pl.vy, -1.0));
        let pl = icon_place(&view(0.0), at(300.0, 200.0, 0.0), st(true), false);
        assert!(pl.at_origin && near(pl.x, 300.0) && near(pl.y, 400.0));
        let pl = icon_place(&view(0.0), at(300.0, 200.0, PI / 6.0), st(true), false);
        assert!(pl.at_origin && near(pl.ux, (PI / 6.0).cos()) && near(pl.uy, -(PI / 6.0).sin()));
        assert!(!icon_place(&view(0.0), at(5000.0, 200.0, 0.0), st(true), false).at_origin);
        assert!(!icon_place(&view(0.0), at(790.0, 300.0, 0.0), st(true), false).at_origin);
        assert!(!icon_place(&view(0.0), at(300.0, 200.0, 0.0), st(false), false).at_origin);
        assert!(!icon_place(&view(0.0), at(300.0, 200.0, 0.0), st(true), true).at_origin, "the cube holds the corner");
        assert!(!icon_place(&view(0.0), None, st(true), false).at_origin, "the world origin is at the pane corner");
        let pl = icon_place(&view(1.0), None, st(false), false);
        assert!(pl.x.is_finite() && pl.y.is_finite());
    }

    #[test]
    fn a_pointer_is_over_the_right_part() {
        let pl = icon_place(&view(0.0), at(300.0, 200.0, 0.0), st(true), false);
        let g = grip_points(&pl);
        assert!(near(g.x.x, 334.0) && near(g.x.y, 400.0) && near(g.y.x, 300.0) && near(g.y.y, 366.0));
        let hit = |x: f64, y: f64, grips: bool, r: f64| icon_hit(P2::new(x, y), Some(&pl), grips, r, 6.0);
        assert_eq!(hit(300.0, 400.0, true, 8.0), Some(Hit::Origin));
        assert_eq!(hit(334.0, 401.0, true, 8.0), Some(Hit::X));
        assert_eq!(hit(300.0, 367.0, true, 8.0), Some(Hit::Y));
        assert_eq!(hit(317.0, 400.0, true, 8.0), Some(Hit::Body));
        assert_eq!(hit(334.0, 401.0, false, 8.0), Some(Hit::Body));
        assert_eq!(hit(500.0, 100.0, true, 8.0), None);
        assert_eq!(hit(334.0, 412.0, true, 8.0), None);
        assert_eq!(hit(334.0, 412.0, true, 14.0), Some(Hit::X));
        assert_eq!(icon_hit(P2::new(0.0, 0.0), None, true, 8.0, 6.0), None);
        assert_eq!(hit(f64::NAN, f64::NAN, true, 8.0), None, "not a number is over nothing");
    }

    #[test]
    fn a_grip_drag_gives_the_new_ucs() {
        let o = at(1.0, 2.0, 0.5);
        let u = drag_ucs(Hit::Origin, o, P2::new(10.0, 20.0));
        assert!(u.x == 10.0 && u.y == 20.0 && u.ang == 0.5);
        let u = drag_ucs(Hit::X, o, P2::new(1.0, 12.0));
        assert!(near(u.ang, PI / 2.0) && u.x == 1.0);
        let u = drag_ucs(Hit::Y, o, P2::new(1.0, 12.0));
        assert!(near(u.ang, 0.0), "{}", u.ang);
        assert!(near(drag_ucs(Hit::X, None, P2::new(0.0, 5.0)).ang, PI / 2.0));
        assert_eq!(drag_ucs(Hit::X, o, P2::new(1.0, 2.0)), IconUcs { x: 1.0, y: 2.0, ang: 0.5 }, "at the origin itself nothing changes");
    }
}
