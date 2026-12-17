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
