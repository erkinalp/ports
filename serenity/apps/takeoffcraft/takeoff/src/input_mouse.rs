//! `input-mouse.js` — the mouse half of the input profile in use (0.5 part 4, track IP.1). DOM-free, import-free.
//! The shell's input engine sets it (input-bimcraft.js hooks().mouse); the views read it at each event or follow it.
//! Before any profile is set it is BimCraft's own behaviour.
//!
//!   mouse() → { wheel 1|-1, zoomSpeed 0.25–4, pan2d ['middle','right'], orbit3d { left, middle, right } | null }
//!       orbit3d null = each 3D view keeps its own buttons (the CadCraft style)
//!   set_mouse(m) · on_mouse(fn) → unsubscribe · wheel_factor() · pan_button(b) · set_drag_select(on) ·
//!   drag_select() · action_3d(b) ('orbit' | 'pan' | 'zoom' | 'none', or null = the view's own)
//!
//! The JS module keeps one current profile in module state; here it is an `InputMouse` value (the shell holds it), with
//! the same operations; `on_mouse` registers a listener called now and on every set_mouse (unsubscribed by id).

use serde_json::{Value, json};

const NAME: [&str; 3] = ["left", "middle", "right"];

/// The current input profile and the drag-select setting.
pub struct InputMouse {
    cur: Value,
    drag_sel: bool,
    subs: Vec<Option<Box<dyn Fn(&Value)>>>,
}

impl Default for InputMouse {
    fn default() -> Self {
        Self::new()
    }
}

impl InputMouse {
    pub fn new() -> InputMouse {
        InputMouse {
            cur: json!({ "wheel": 1, "zoomSpeed": 1, "pan2d": ["middle", "right"], "orbit3d": null }),
            drag_sel: false,
            subs: Vec::new(),
        }
    }

    pub fn mouse(&self) -> Value {
        self.cur.clone()
    }

    /// Replace the profile and tell every listener (the JS setMouse).
    pub fn set_mouse(&mut self, m: Value) {
        self.cur = m;
        for f in self.subs.iter().flatten() {
            f(&self.cur);
        }
    }

    /// Call fn now and whenever the settings change; returns the unsubscribe handle (the JS returns a function).
    pub fn on_mouse(&mut self, f: Box<dyn Fn(&Value)>) -> usize {
        f(&self.cur);
        self.subs.push(Some(f));
        self.subs.len() - 1
    }

    pub fn off_mouse(&mut self, handle: usize) {
        if let Some(slot) = self.subs.get_mut(handle) {
            *slot = None;
        }
    }

    fn num(&self, k: &str) -> f64 {
        self.cur.get(k).and_then(Value::as_f64).unwrap_or(0.0)
    }

    pub fn wheel_factor(&self) -> f64 {
        self.num("wheel") * self.num("zoomSpeed")
    }

    /// Does this pointer button (0 left, 1 middle, 2 right) pan the 2D views?
    pub fn pan_button(&self, b: i64) -> bool {
        let Some(name) = usize::try_from(b).ok().and_then(|i| NAME.get(i)) else { return false };
        self.cur.get("pan2d").and_then(Value::as_array).map(|a| a.iter().any(|x| x.as_str() == Some(*name))).unwrap_or(false)
    }

    pub fn set_drag_select(&mut self, on: bool) {
        self.drag_sel = on;
    }

    pub fn drag_select(&self) -> bool {
        self.drag_sel
    }

    /// 'orbit' | 'pan' | 'zoom' | 'none' for this button in the 3D views, or null = the view's own.
    pub fn action_3d(&self, b: i64) -> Value {
        let Some(o) = self.cur.get("orbit3d").filter(|v| !v.is_null()) else { return Value::Null };
        let Some(name) = usize::try_from(b).ok().and_then(|i| NAME.get(i)) else { return Value::from("none") };
        match o.get(*name) {
            Some(v) if !v.is_null() && v.as_str() != Some("") => v.clone(),
            _ => Value::from("none"),
        }
    }
}
