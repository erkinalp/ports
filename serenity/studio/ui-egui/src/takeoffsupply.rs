//! TakeoffCraft's Supply dialog (0.8 EG.51; `supply-ui.js` plain parts): the source files, their rows and the stock/lead
//! check against the estimate. Imports and checks live in `takeoff.supply` (`pdfcmd.rs`) over `cc_takeoff::supply`.

use egui::RichText;

use cc_takeoff::i18n::{F, t, tf};
use cc_takeoff::jv;
use cc_takeoff::model::base_estimate;
use cc_takeoff::supply::{check, empty_supply};

use crate::takeofftools::TakeoffMode;

/// The Supply dialog's UI state.
#[derive(Default)]
pub struct SupplyUi {
    pub open: bool,
    pub msg: String,
}

impl TakeoffMode {
    pub fn supply_dialog(&mut self, ctx: &egui::Context, tok: &crate::theme::Tokens) {
        if !self.supply.open {
            return;
        }
        let state = self.tk.state.clone();
        let supply = state.get("supply").cloned().unwrap_or_else(empty_supply);
        let est = base_estimate(&state).to_json();
        let res = check(&est, &supply);
        let mut open = true;
        crate::shell::Dialog::new(t("eg51.h")).collapsible(false).show(ctx, |ui| {
            ui.set_max_width(680.0);
            let lead = supply.get("leadDays").and_then(|v| v.as_f64()).unwrap_or(14.0);
            ui.label(RichText::new(format!("{}: {}", t("eg51.lead"), cc_takeoff::units::fixed(lead, 0))).small().color(tok.text_dim));
            let sources = jv::arr(supply.get("sources")).map(Vec::as_slice).unwrap_or(&[]);
            if sources.is_empty() {
                ui.label(RichText::new(t("eg51.none")).small().color(tok.text_dim));
            }
            for s in sources {
                let name = jv::str(s.get("name")).unwrap_or("");
                let rows = jv::arr(s.get("rows")).map_or(0, Vec::len);
                let date = jv::str(s.get("at")).unwrap_or("");
                ui.label(format!("{name} — {}", tf("eg51.source.sub", &[("n", F::N(rows as f64)), ("date", F::S(date.into()))])));
            }
            let rows = jv::arr(res.get("rows")).map(Vec::as_slice).unwrap_or(&[]);
            let (mut short, mut late, mut ok, mut unit, mut unknown) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for r in rows {
                match jv::str(r.get("status")).unwrap_or("") {
                    "short" => short += 1.0,
                    "late" => late += 1.0,
                    "ok" => ok += 1.0,
                    "unit" => unit += 1.0,
                    _ => unknown += 1.0,
                }
            }
            let un = jv::arr(res.get("unmatched")).map_or(0, Vec::len) as f64;
            ui.separator();
            ui.label(tf("eg51.summary", &[("short", F::N(short)), ("late", F::N(late)), ("ok", F::N(ok)), ("un", F::N(un))]));
            if unit + unknown > 0.0 {
                ui.label(RichText::new(format!("{} unit, {} unknown", unit, unknown)).small().color(tok.text_dim));
            }
            for p in jv::arr(res.get("problems")).map(Vec::as_slice).unwrap_or(&[]) {
                ui.label(RichText::new(jv::to_string(p.get("text"))).small().color(tok.text_dim));
            }
            ui.label(RichText::new(&self.supply.msg).small().color(tok.text_dim));
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::primary(t("btn.close"))).clicked() {
                    open = false;
                }
            });
        });
        self.supply.open = open;
    }
}
