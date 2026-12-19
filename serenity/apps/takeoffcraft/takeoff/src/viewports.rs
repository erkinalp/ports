//! `viewports-takeoffcraft.js` (0.12 FX.306; the Multi-view interface style for the takeoff sheet): the 2×2 pane
//! geometry, the start views (pane 0 fitted, 1–3 close-ups) and the layout/active/saved state. The stage DOM, canvases
//! and painting are the view's.

pub const GAP: f64 = 4.0;
pub const PRESET: [Option<[f64; 3]>; 4] = [None, Some([0.75, 0.25, 2.0]), Some([0.25, 0.75, 2.0]), Some([0.75, 0.75, 2.0])];

/// `size()`: each pane's width and height, from the stage's size and the GAP.
pub fn pane_size(w: f64, h: f64) -> (f64, f64) {
    let w = ((w.max(2.0) - GAP) / 2.0).floor().max(1.0);
    let h = ((h.max(2.0) - GAP) / 2.0).floor().max(1.0);
    (w, h)
}

/// `size().R`: each pane's box in the stage.
pub fn pane_rects(w: f64, h: f64) -> [(f64, f64, f64, f64); 4] {
    let (pw, ph) = pane_size(w, h);
    let mut out = [(0.0, 0.0, pw, ph); 4];
    for (i, slot) in out.iter_mut().enumerate() {
        let x = (i % 2) as f64 * (pw + GAP);
        let y = (i / 2) as f64 * (ph + GAP);
        *slot = (x, y, pw, ph);
    }
    out
}

/// `seed(i, w, h)`: pane 0 fits the sheet; 1–3 are close-ups at twice the fitted zoom.
pub fn seed(i: usize, w: f64, h: f64, vpw: f64, vph: f64) -> [f64; 3] {
    let fz = ((w - 32.0) / vpw).min((h - 32.0) / vph).max(0.01);
    match PRESET.get(i).copied().flatten() {
        None => [fz, (w - vpw * fz) / 2.0, (h - vph * fz) / 2.0],
        Some(p) => {
            let z = fz * p[2];
            [z, w / 2.0 - p[0] * vpw * z, h / 2.0 - p[1] * vph * z]
        }
    }
}

/// `createViewports`'s layout/active/saved state (the active pane's view lives in the real view).
#[derive(Clone, Debug)]
pub struct Split {
    pub layout: &'static str,
    pub active: usize,
    pub saved: [Option<[f64; 3]>; 4],
}

impl Default for Split {
    fn default() -> Self {
        Split { layout: "single", active: 0, saved: [None; 4] }
    }
}

impl Split {
    /// Views on screen: 1 or 4.
    pub fn count(&self) -> usize {
        if self.layout == "four" { 4 } else { 1 }
    }

    /// `set('four' | 'single')`: entering four reseeds the other panes; leaving returns to one view.
    pub fn set(&mut self, layout: &str, w: f64, h: f64, vpw: f64, vph: f64) {
        if layout == "four" {
            self.layout = "four";
            for i in 0..4 {
                self.saved[i] = if i == self.active { None } else { Some(seed(i, w, h, vpw, vph)) };
            }
        } else {
            self.layout = "single";
            self.active = 0;
            self.saved = [None; 4];
        }
    }

    /// `activate(i)`: save the current pane's view, make `i` active and return its view.
    pub fn activate(&mut self, i: usize, current: [f64; 3]) -> Option<[f64; 3]> {
        if self.layout != "four" || i >= 4 || i == self.active {
            return None;
        }
        self.saved[self.active] = Some(current);
        self.active = i;
        self.saved[i]
    }
}
