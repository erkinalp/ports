//! swept-solid-dialog.js `SweptPointsTool`: two points picked with ModelCraft's own snapping, for a slide distance or
//! an axis. Click the first and the second point; Esc cancels. The dialog reads Tools::swept_pick_pts/_done.

use super::{Base, Ev, Res, ToolArg, ToolImpl, Tools};
use crate::i18n::t0;
use crate::overlay::{Marker, Overlay};

#[derive(Debug)]
pub struct SweptPointsTool {
    pub b: Base,
}
impl SweptPointsTool {
    pub fn new(name: &str) -> SweptPointsTool {
        SweptPointsTool { b: Base::new(name) }
    }
}
impl ToolImpl for SweptPointsTool {
    fn base(&self) -> &Base {
        &self.b
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.b
    }
    fn hint(&self, t: &Tools) -> String {
        if t.swept_pick_pts.is_empty() { t0("sw.pick.first") } else { t0("sw.pick.second") }
    }
    fn mv(&mut self, t: &mut Tools, ev: &Ev) -> Res<()> {
        let r = t.snap(ev, super::SnapOpts::default());
        t.host.overlay(Some(Overlay {
            marker: Some(Some(Marker { p: r.p, kind: r.kind.clone() })),
            tip: Some(self.hint(t)),
            ..Overlay::default()
        }));
        self.b.cur = Some(r);
        Ok(())
    }
    fn down(&mut self, t: &mut Tools, ev: &Ev) -> Res<()> {
        let r = t.snap(ev, super::SnapOpts::default());
        t.swept_pick_pts.push(r.p);
        self.b.busy = true;
        if t.swept_pick_pts.len() >= 2 {
            t.swept_pick_done = true;
            t.swept_pick_pts.truncate(2);
            let _ = t.set("select", ToolArg::None);
        }
        Ok(())
    }
    fn cancel(&mut self, t: &mut Tools) -> Res<()> {
        // after the second point the tool hands back to Select: keep the two points for the dialog to read
        if !t.swept_pick_done {
            t.swept_pick_pts.clear();
        }
        self.b.busy = false;
        Ok(())
    }
    fn reset(&mut self, _t: &mut Tools) -> bool {
        self.b.busy = false;
        true
    }
    fn state(&self) -> serde_json::Value {
        serde_json::Value::Null
    }
}
