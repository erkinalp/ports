//! MarkupCraft's split-view state (`viewports.js`): `markup.split` four|single|pane:<i>. The stage painting and the
//! extra viewports' drawing are the view's; this keeps the pane state machine's state.

use crate::pdfview::PdfView;

impl PdfView {
    pub fn split_act(&mut self, name: &str) -> Result<(), String> {
        match name {
            "single" => self.split.set("single", 0.0, 0.0, 0.0, 0.0),
            "four" => {
                let (w, h) = self.view_size.map(|v| (f64::from(v.x), f64::from(v.y))).unwrap_or((1200.0, 800.0));
                self.split.set("four", w, h, w / 2.0, h / 2.0);
            }
            other => {
                let i: usize = other
                    .strip_prefix("pane:")
                    .ok_or("markup.split: single | four | pane:<0..3>")?
                    .parse()
                    .map_err(|_| "markup.split: pane:<0..3>")?;
                if i >= 4 {
                    return Err("markup.split: pane:<0..3>".into());
                }
                let current = [self.zoom, f64::from(self.pan.x), f64::from(self.pan.y)];
                let _ = self.split.activate(i, current);
            }
        }
        Ok(())
    }
}
