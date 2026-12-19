//! `viewports-markupcraft.js` (0.12 FX.306; the Multi-view interface style): the four panes' start views. Pane 1 is the
//! whole sheet fitted; panes 2–4 are close-ups at twice the fitted zoom around the top-right, bottom-left and
//! bottom-right of the sheet (`PRESET`). Each is `{ z, ox, oy }` in CSS px, as View keeps them.

/// [fx, fy of the sheet, zoom × fitted]; pane 0 = whole sheet.
pub const PRESET: [Option<[f64; 3]>; 4] = [None, Some([0.75, 0.25, 2.0]), Some([0.25, 0.75, 2.0]), Some([0.75, 0.75, 2.0])];

/// Where pane `i` starts for the open sheet: `view.vpw`/`vph` are the sheet's size at zoom 1, `w`/`h` the pane's box.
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

/// The inactive panes' saved views for a new sheet (`reseed` leaves the active pane alone).
pub fn reseed(active: usize, w: f64, h: f64, vpw: f64, vph: f64) -> [Option<[f64; 3]>; 4] {
    let mut out = [None; 4];
    for (i, slot) in out.iter_mut().enumerate() {
        if i != active {
            *slot = Some(seed(i, w, h, vpw, vph));
        }
    }
    out
}

/// The split-view state machine (`createViewports`: layout single|four, the active pane and the saved views of the
/// other panes). The stage DOM and crisp painting stay in the view.
#[derive(Clone, Debug)]
pub struct Split {
    /// `"single"` or `"four"`
    pub layout: &'static str,
    /// 0..3
    pub active: usize,
    pub saved: [Option<[f64; 3]>; 4],
}

impl Default for Split {
    fn default() -> Self {
        Split { layout: "single", active: 0, saved: [None; 4] }
    }
}

impl Split {
    /// How many views are on screen: 1 or 4.
    pub fn count(&self) -> usize {
        if self.layout == "four" { 4 } else { 1 }
    }

    /// `set('four' | 'single')`: entering four seeds the other panes (pane 0 fitted, 1–3 close-ups); leaving returns to
    /// one view (the active pane's view is the one kept).
    pub fn set(&mut self, layout: &str, w: f64, h: f64, vpw: f64, vph: f64) {
        if layout == "four" {
            self.layout = "four";
            self.saved = reseed(self.active, w, h, vpw, vph);
        } else {
            self.layout = "single";
            self.active = 0;
            self.saved = [None; 4];
        }
    }

    /// A click on a pane: save the current pane's view and return the view the chosen pane had.
    pub fn activate(&mut self, i: usize, current: [f64; 3]) -> Option<[f64; 3]> {
        if self.layout != "four" || i >= 4 || i == self.active {
            return None;
        }
        self.saved[self.active] = Some(current);
        self.active = i;
        self.saved[i]
    }
}
