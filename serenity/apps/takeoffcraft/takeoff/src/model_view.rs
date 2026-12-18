//! `modeltakeoff/view3d.js`: the model 3D view's camera and picking math (0.11 MT.3), without WebGL or a DOM.
//!
//! The JS view draws the read model's drawable elements (those with a mesh that are not a room), one colour per takeoff
//! row, and lets a person orbit, pan, zoom, Fit, Reset and click a part. Everything numeric it does lives here:
//!
//!   vec ops: sub, cross, norm, dot             the same order of operations as the JS
//!   look_at / perspective / mul                column-major 4×4 matrices, as the JS builds them
//!   bounds / centre / diag / home_camera       the box round the drawable elements and the camera's start round it
//!   Camera, eye_of                             yaw / pitch / dist / target round the model's middle, Y up
//!   View::new(elements)                        the JS mount's camera for a read model (None: nothing drawable)
//!   View::ray_at(cx, cy, rect)                 client coordinates + canvas viewport → [eye, direction]
//!   View::pick_at / pick_hit_at                the click: ray_at + model_pick::pick_element (what a click does)
//!   View::orbit / pan / zoom                   pointer drag, Shift/right-button drag and wheel
//!   View::fit / reset / focus                  the two buttons and a row's elements brought into the middle
//!   View::view_projection(w, h) / drawn / summary  the matrix drawn with, and state()'s summary
//!   FOV, pointer_click                         the field of view (0.8 rad) and a click vs a drag (4 px)
//!
//! Math functions are V8's ([`crate::jsmath`] and `cc_m3d::js::hypot3` / `max` / `min`); `Math.exp` in the wheel zoom
//! is `libm::exp` (fdlibm, as V8). `colour` and `element` ids are so the view can skip what the panel hid.

use serde_json::Value;

use crate::jsmath::{cos, sin, tan};
use crate::model_pick::pick_element;

/// The vertical field of view, in radians.
pub const FOV: f64 = 0.8;

pub type V3 = [f64; 3];
pub type M4 = [f64; 16];

/// The canvas viewport a click is measured in (the JS `canvas.getBoundingClientRect()`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// `sub(a, b)`.
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `cross(a, b)`.
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `dot(a, b)`.
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `norm(a)`: `Math.hypot(...a) || 1`, so a zero or NaN length divides by 1.
pub fn norm(a: V3) -> V3 {
    let l0 = cc_m3d::js::hypot3(a[0], a[1], a[2]);
    let l = if l0 == 0.0 || l0.is_nan() { 1.0 } else { l0 };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// `lookAt(eye, tgt, up)`, column-major.
pub fn look_at(eye: V3, tgt: V3, up: V3) -> M4 {
    let f = norm(sub(tgt, eye));
    let r = norm(cross(f, up));
    let u = cross(r, f);
    [r[0], u[0], -f[0], 0.0, r[1], u[1], -f[1], 0.0, r[2], u[2], -f[2], 0.0, -dot(r, eye), -dot(u, eye), dot(f, eye), 1.0]
}

/// `perspective(fovy, aspect, near, far)`, column-major.
pub fn perspective(fovy: f64, aspect: f64, near: f64, far: f64) -> M4 {
    let f = 1.0 / tan(fovy / 2.0);
    let nf = 1.0 / (near - far);
    [f / aspect, 0.0, 0.0, 0.0, 0.0, f, 0.0, 0.0, 0.0, 0.0, (far + near) * nf, -1.0, 0.0, 0.0, 2.0 * far * near * nf, 0.0]
}

/// `mul(a, b)`: column-major 4×4 product, the JS loop's order.
pub fn mul(a: &M4, b: &M4) -> M4 {
    let mut o = [0.0f64; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
        }
    }
    o
}

/// The view's camera: orbit round `target`, Y up.
#[derive(Debug, Clone, PartialEq)]
pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
    pub dist: f64,
    pub target: V3,
}

/// `eyeOf()`: where the camera is.
pub fn eye_of(cam: &Camera) -> V3 {
    [
        cam.target[0] + cam.dist * cos(cam.pitch) * sin(cam.yaw),
        cam.target[1] + cam.dist * sin(cam.pitch),
        cam.target[2] + cam.dist * cos(cam.pitch) * cos(cam.yaw),
    ]
}

/// The drawable elements of a read model: a mesh, and not a room (`IfcSpace`).
pub fn drawable(elements: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for e in elements.as_array().cloned().unwrap_or_default() {
        let has_mesh = crate::jv::truthy(e.get("mesh"));
        let is_space = e.get("cls").and_then(Value::as_str) == Some("IfcSpace");
        if has_mesh && !is_space {
            out.push(e);
        }
    }
    out
}

/// The box round the elements' `bbox`es: `[min.x, min.y, min.z, max.x, max.y, max.z]` (infinities when empty).
pub fn bounds(elements: &[Value]) -> [f64; 6] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for e in elements {
        let Some(bb) = e.get("bbox").and_then(Value::as_array) else { continue };
        for k in 0..3 {
            if let Some(x) = bb.get(k).and_then(Value::as_f64) {
                if x < b[k] {
                    b[k] = x;
                }
            }
            if let Some(x) = bb.get(k + 3).and_then(Value::as_f64) {
                if x > b[k + 3] {
                    b[k + 3] = x;
                }
            }
        }
    }
    b
}

/// The middle of a box.
pub fn centre(b: &[f64; 6]) -> V3 {
    [(b[0] + b[3]) / 2.0, (b[1] + b[4]) / 2.0, (b[2] + b[5]) / 2.0]
}

/// The box's diagonal, at least 0.5.
pub fn diag(b: &[f64; 6]) -> f64 {
    cc_m3d::js::max(0.5, cc_m3d::js::hypot3(b[3] - b[0], b[4] - b[1], b[5] - b[2]))
}

/// `home`: the camera the view starts with and Reset returns to.
pub fn home_camera(centre: V3, diag: f64) -> Camera {
    Camera { yaw: -0.7, pitch: 0.5, dist: diag * 1.15, target: centre }
}

/// What the view draws: colours per element id, hidden ids, and the lit row's ids (None: all coloured).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub colors: Vec<(Value, V3)>,
    pub hidden: Vec<Value>,
    pub lit: Option<Vec<Value>>,
}

/// `view.state()`'s summary.
#[derive(Debug, Clone, PartialEq)]
pub struct StateSummary {
    pub drawn: usize,
    pub hidden: usize,
    pub lit: Option<usize>,
    pub eye: V3,
    pub target: V3,
    pub elements: usize,
}

/// The view's camera state round a read model's drawable elements.
#[derive(Debug, Clone)]
pub struct View {
    pub centre: V3,
    pub diag: f64,
    pub home: Camera,
    pub cam: Camera,
    pub drawable: Vec<Value>,
}

impl View {
    /// `mountModelView`'s camera for a read model; None when nothing is drawable (the JS says "empty").
    pub fn new(elements: &Value) -> Option<View> {
        let drawable = drawable(elements);
        if drawable.is_empty() {
            return None;
        }
        let b = bounds(&drawable);
        let centre = centre(&b);
        let diag = diag(&b);
        let home = home_camera(centre, diag);
        let cam = Camera { yaw: home.yaw, pitch: home.pitch, dist: home.dist, target: centre };
        Some(View { centre, diag, home, cam, drawable })
    }

    /// The camera's eye now.
    pub fn eye(&self) -> V3 {
        eye_of(&self.cam)
    }

    /// `mul(perspective(FOV, w / h, diag * 0.01, diag * 8), lookAt(eye, cam.target, [0, 1, 0]))`.
    pub fn view_projection(&self, width: f64, height: f64) -> M4 {
        let p = perspective(FOV, width / height, self.diag * 0.01, self.diag * 8.0);
        let l = look_at(self.eye(), self.cam.target, [0.0, 1.0, 0.0]);
        mul(&p, &l)
    }

    /// `rayAt(clientX, clientY)`: the eye and the unit direction through a client point of the canvas viewport.
    pub fn ray_at(&self, cx: f64, cy: f64, rect: Rect) -> (V3, V3) {
        let nx = ((cx - rect.left) / rect.width) * 2.0 - 1.0;
        let ny = 1.0 - ((cy - rect.top) / rect.height) * 2.0;
        let eye = self.eye();
        let f = norm(sub(self.cam.target, eye));
        let right = norm(cross(f, [0.0, 1.0, 0.0]));
        let up = cross(right, f);
        let k = tan(FOV / 2.0);
        let asp = rect.width / rect.height;
        let d = norm([
            f[0] + right[0] * nx * k * asp + up[0] * ny * k,
            f[1] + right[1] * nx * k * asp + up[1] * ny * k,
            f[2] + right[2] * nx * k * asp + up[2] * ny * k,
        ]);
        (eye, d)
    }

    /// The nearest element hit by the client point, `{ id, t, point }` (the hidden ones in `scene` skipped), or null.
    pub fn pick_hit_at(&self, cx: f64, cy: f64, rect: Rect, scene: &Scene) -> Value {
        let (o, d) = self.ray_at(cx, cy, rect);
        let els = Value::Array(self.drawable.clone());
        let skip = |e: &Value| {
            let id = e.get("id").cloned().unwrap_or(Value::Null);
            scene.hidden.iter().any(|h| *h == id)
        };
        pick_element(&els, o, d, Some(&skip))
    }

    /// `pickAt(clientX, clientY)`: the hit element's id, or null.
    pub fn pick_at(&self, cx: f64, cy: f64, rect: Rect, scene: &Scene) -> Value {
        let hit = self.pick_hit_at(cx, cy, rect, scene);
        if hit.is_null() { Value::Null } else { hit.get("id").cloned().unwrap_or(Value::Null) }
    }

    /// Pointer drag with no pan: orbit (pitch clamped to ±1.5).
    pub fn orbit(&mut self, dx: f64, dy: f64) {
        self.cam.yaw -= dx * 0.01;
        self.cam.pitch = cc_m3d::js::max(-1.5, cc_m3d::js::min(1.5, self.cam.pitch + dy * 0.01));
    }

    /// Shift / right-button drag: pan the target in the view plane (the canvas's client height sets the scale).
    pub fn pan(&mut self, dx: f64, dy: f64, client_height: f64) {
        let eye = self.eye();
        let f = norm(sub(self.cam.target, eye));
        let right = norm(cross(f, [0.0, 1.0, 0.0]));
        let up = cross(right, f);
        let k = self.cam.dist * tan(FOV / 2.0) * 2.0 / client_height;
        for i in 0..3 {
            self.cam.target[i] += (-right[i] * dx + up[i] * dy) * k;
        }
    }

    /// Wheel zoom: distance times exp(deltaY * 0.001), clamped to [diag * 0.05, diag * 6].
    pub fn zoom(&mut self, delta_y: f64) {
        self.cam.dist = cc_m3d::js::max(self.diag * 0.05, cc_m3d::js::min(self.diag * 6.0, self.cam.dist * libm::exp(delta_y * 0.001)));
    }

    /// Fit: the home distance and the model's middle, keeping the orbit direction.
    pub fn fit(&mut self) {
        self.cam.dist = self.home.dist;
        self.cam.target = self.centre;
    }

    /// Reset: the whole home camera.
    pub fn reset(&mut self) {
        self.cam = Camera { yaw: self.home.yaw, pitch: self.home.pitch, dist: self.home.dist, target: self.centre };
    }

    /// `focus(ids)`: bring the ids' elements into the middle of the view. Returns false when none of them is drawable.
    pub fn focus(&mut self, ids: &[Value]) -> bool {
        let chosen: Vec<Value> =
            self.drawable.iter().filter(|e| ids.iter().any(|id| *id == e.get("id").cloned().unwrap_or(Value::Null))).cloned().collect();
        let b = bounds(&chosen);
        if !b[0].is_finite() {
            return false;
        }
        self.cam.target = centre(&b);
        self.cam.dist = cc_m3d::js::max(
            self.diag * 0.2,
            cc_m3d::js::min(self.home.dist, cc_m3d::js::hypot3(b[3] - b[0], b[4] - b[1], b[5] - b[2]) * 2.2),
        );
        true
    }

    /// How many elements `draw()` draws fully coloured (not hidden, not dimmed by the lit set).
    pub fn drawn(&self, scene: &Scene) -> usize {
        self.drawable
            .iter()
            .filter(|e| {
                let id = e.get("id").cloned().unwrap_or(Value::Null);
                if scene.hidden.iter().any(|h| *h == id) {
                    return false;
                }
                match &scene.lit {
                    None => true,
                    Some(l) => l.iter().any(|x| *x == id),
                }
            })
            .count()
    }

    /// `state()`: what the JS returns from the view.
    pub fn summary(&self, scene: &Scene) -> StateSummary {
        StateSummary {
            drawn: self.drawn(scene),
            hidden: scene.hidden.len(),
            lit: scene.lit.as_ref().map(Vec::len),
            eye: self.eye(),
            target: self.cam.target,
            elements: self.drawable.len(),
        }
    }
}

/// A pointerup is a click when it moved less than 4 px and was not a pan.
pub fn pointer_click(sx: f64, sy: f64, x: f64, y: f64, pan: bool) -> bool {
    cc_m3d::js::hypot2(x - sx, y - sy) < 4.0 && !pan
}
