//! PRINT where the host has no Print dialog (SER252). PRINT is a command of its own since SER251; a host that does not
//! draw the Print dialog gets what PRINT was before, and is in the reference (`def('PLOT', ['PRINT', …])` in
//! `commands.js`): the Plot dialog when the host has one, else PLOT's own line.

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::Entity;
use cc_cad_geom::geom::Bounds;
use cc_engine::{Engine, Host, Lang};
use cc_geom::P2;
use serde_json::json;

#[derive(Default)]
struct Seen {
    lines: Vec<String>,
    plot: u32,
    printer: u32,
}

/// A host with (or without) each of the two dialogs.
struct Stub {
    seen: Rc<RefCell<Seen>>,
    has_plot: bool,
    has_printer: bool,
}

impl Host for Stub {
    fn print(&mut self, s: &str) {
        self.seen.borrow_mut().lines.push(s.into());
    }
    fn prompt(&mut self, _s: &str) {}
    fn cursor(&self) -> Option<P2> {
        Some(P2::new(0.0, 0.0))
    }
    fn selection(&self) -> Vec<u64> {
        Vec::new()
    }
    fn set_selection(&mut self, _ids: &[u64]) {}
    fn pick_at(&self, _doc: &Doc, _p: P2) -> Option<u64> {
        None
    }
    fn pick_window(&self, _doc: &Doc, _w: &Bounds, _crossing: bool) -> Vec<u64> {
        Vec::new()
    }
    fn preview(&mut self, _ents: Vec<Entity>) {}
    fn zoom_extents(&mut self) {}
    fn zoom_window(&mut self, _a: P2, _b: P2, _exact: bool) {}
    fn plot(&mut self) -> bool {
        self.seen.borrow_mut().plot += 1;
        self.has_plot
    }
    fn printer(&mut self) -> bool {
        self.seen.borrow_mut().printer += 1;
        self.has_printer
    }
}

const NEEDS: &str = "Plotting needs the app.";

/// Type one command on a new drawing → (times the host was asked for the Plot dialog, for the Print dialog, lines).
fn typed(cmd: &str, has_plot: bool, has_printer: bool) -> (u32, u32, Vec<String>) {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let host = Stub { seen: Rc::clone(&seen), has_plot, has_printer };
    let lang = Lang::new(&json!({"cmd.plot.plotting_needs_browser": NEEDS}));
    let mut eng = Engine::new(Doc::new(), Box::new(host), lang);
    eng.text(cmd);
    let s = seen.borrow();
    (s.plot, s.printer, s.lines.iter().filter(|l| l.as_str() == NEEDS).cloned().collect())
}

#[test]
fn print_opens_the_print_dialog_where_the_host_has_one() {
    assert_eq!(typed("PRINT", true, true), (0, 1, Vec::new()));
}

#[test]
fn print_without_a_print_dialog_is_plot() {
    // the CadCraft-only SerenityOS window: a Plot dialog, no Print dialog
    assert_eq!(typed("PRINT", true, false), (1, 1, Vec::new()));
    // no dialog at all: PLOT's line, once
    assert_eq!(typed("PRINT", false, false), (1, 1, vec![NEEDS.to_string()]));
}

#[test]
fn plot_and_exportpdf_never_ask_for_the_print_dialog() {
    assert_eq!(typed("PLOT", true, true), (1, 0, Vec::new()));
    assert_eq!(typed("EXPORTPDF", true, true), (1, 0, Vec::new()));
}
