//! TakeoffCraft's Supply dialog (0.8 EG.51; `supply-ui.js` plain parts): the source files, their rows and the stock/lead
//! check against the estimate. Imports and checks live in `takeoff.supply` (`pdfcmd.rs`) over `cc_takeoff::supply`.

use egui::RichText;

use cc_takeoff::i18n::{F, t, tf};
use cc_takeoff::jv;
use cc_takeoff::library::{Cell, csv_line};
use cc_takeoff::model::base_estimate;
use cc_takeoff::supply::{check, empty_supply};

/// `orderCsv()`: the short rows as the supplier order CSV (BOM, CRLF; the header uses the app's words).
pub fn order_csv(state: &serde_json::Value) -> String {
    let est = base_estimate(state).to_json();
    let supply = state.get("supply").cloned().unwrap_or_else(empty_supply);
    let res = check(&est, &supply);
    let mut lines = vec![csv_line(&[
        Cell::Str(t("eg51.col.item")),
        Cell::Str(t("eg51.col.need")),
        Cell::Str(t("eg51.col.stock")),
        Cell::Str(t("eg51.col.short")),
        Cell::Str(t("eg51.col.unit")),
        Cell::Str(t("eg51.col.supplier")),
        Cell::Str(t("eg51.col.lead")),
        Cell::Str(t("eg51.col.price")),
    ])];
    for x in jv::arr(res.get("rows")).map(Vec::as_slice).unwrap_or(&[]) {
        if jv::str(x.get("status")) != Some("short") {
            continue;
        }
        let stock = x.get("stock").and_then(|v| v.as_f64());
        let lead = x.get("lead").and_then(|v| v.as_f64());
        let price = x.get("price").and_then(|v| v.as_f64());
        lines.push(csv_line(&[
            Cell::Str(jv::to_string(x.get("name"))),
            Cell::Num(jv::num(x.get("need")).unwrap_or(0.0)),
            stock.map_or(Cell::Null, Cell::Num),
            Cell::Num(jv::num(x.get("short")).unwrap_or(0.0)),
            Cell::Str(jv::to_string(x.get("unit"))),
            Cell::Str(jv::str(x.get("supplier")).unwrap_or("").to_string()),
            lead.map_or(Cell::Null, Cell::Num),
            Cell::Str(price.map_or(String::new(), cc_takeoff::units::format_rate)),
        ]));
    }
    format!("\u{feff}{}\r\n", lines.join("\r\n"))
}

use crate::takeofftools::TakeoffMode;

/// The Supply dialog's UI state.
#[derive(Default)]
pub struct SupplyUi {
    pub open: bool,
    pub msg: String,
    /// an export requested by the dialog (`order-csv`), applied by the PdfView after the dialog closes
    pub export: Option<String>,
    /// the Add supplier file button asked for the host file picker
    pub want_import: bool,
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
        let mut want_order = false;
        let mut want_import = false;
        crate::shell::Dialog::new(t("eg51.h")).collapsible(false).show(ctx, |ui| {
            ui.set_max_width(680.0);
            let lead = supply.get("leadDays").and_then(|v| v.as_f64()).unwrap_or(14.0);
            ui.label(RichText::new(format!("{}: {}", t("eg51.lead"), cc_takeoff::units::fixed(lead, 0))).small().color(tok.text_dim));
            let sources = jv::arr(supply.get("sources")).map(Vec::as_slice).unwrap_or(&[]);
            if ui.button(t("eg51.add")).clicked() {
                want_import = true;
            }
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
                if short > 0.0 && ui.add(crate::shell::Btn::new(t("eg51.order"))).clicked() {
                    want_order = true;
                }
                if ui.add(crate::shell::Btn::primary(t("btn.close"))).clicked() {
                    open = false;
                }
            });
        });
        self.supply.open = open;
        if want_order {
            self.supply.export = Some("order-csv".into());
        }
        if want_import {
            self.supply.want_import = true;
        }
    }
}

impl crate::pdfview::PdfView {
    /// A supplier file chosen in the Supply dialog: read the CSV, join it as a source and say what happened.
    pub fn takeoff_supply_import(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let text = String::from_utf8(bytes.to_vec()).map_err(|_| "takeoff.supply: the file is not text".to_string())?;
        let parsed = cc_takeoff::supply::read_supply_csv(&text);
        let rows = jv::arr(parsed.get("rows")).cloned().unwrap_or_default();
        if rows.is_empty() {
            return Err(format!(
                "takeoff.supply: {name} has no stock rows ({})",
                parsed.get("error").and_then(|v| v.as_str()).unwrap_or("empty")
            ));
        }
        self.sync_takeoff();
        let state = self.takeoff.tk.state.clone();
        let est = cc_takeoff::model::base_estimate(&state).to_json();
        let src = serde_json::json!({"name": name, "at": cc_takeoff::bids_ui::to_iso(cc_clock::now_ms()), "rows": rows});
        let res = cc_takeoff::supply::add_source(state.get("supply"), &src, Some(&est));
        self.takeoff.tk.set_supply(&res.supply, &t("eg51.undo.add"))?;
        self.takeoff.message = format!("Supply: {} rows kept, {} dropped, {} matched.", res.kept, res.dropped, res.matched);
        Ok(())
    }
}
