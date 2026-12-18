//! TakeoffCraft's estimate sign-off bar and dialogs (0.10 BK.62; MW.446), over `cc_takeoff::estimate_signoff`
//! (`estimateTsv`/`signOff`/`signoffHolds`/`handoverJSON`/`makeWorkingCopy`): the no-rate count, signed line, sign-off
//! dialog and hand-over/working-copy buttons.

use egui::RichText;
use serde_json::Value;

use cc_takeoff::estimate_signoff::{estimate_lines, missing_rates, review_counts};
use cc_takeoff::i18n::{F, t, tf};
use cc_takeoff::jv;
use cc_takeoff::model::base_estimate;
use cc_takeoff::units::format_cents;

use crate::pdfview::PdfView;

/// The sign-off row and dialog's own state (per open takeoff).
#[derive(Default)]
pub struct SignoffUi {
    pub open: bool,
    pub by: String,
    pub role: String,
    pub msg: String,
}

fn now_iso() -> String {
    cc_takeoff::bids_ui::to_iso(cc_clock::now_ms())
}

impl PdfView {
    /// The sign-off / hand-over row in the Takeoff panel.
    pub fn signoff_row(&mut self, ui: &mut egui::Ui, tok: &crate::theme::Tokens) {
        let has = jv::arr(self.takeoff.tk.state.get("items")).is_some_and(|a| !a.is_empty());
        if !has {
            return;
        }
        let est = base_estimate(&self.takeoff.tk.state).to_json();
        let miss = missing_rates(&est).len();
        let so = self.takeoff.tk.state.get("signoff").cloned().filter(|v| jv::truthy(Some(v)));
        let hand = self.takeoff.tk.state.get("handover").cloned().filter(|v| jv::truthy(Some(v)));
        let mut act: Option<String> = None;
        ui.separator();
        if miss > 0 {
            ui.label(RichText::new(tf("signoff.norate.count", &[("n", F::N(miss as f64))])).small().color(tok.text_dim));
        }
        if let Some(h) = &hand {
            let h = h.to_string();
            let _ = h;
            ui.label(RichText::new(t("handover.bar")).small().color(tok.text_dim));
            ui.horizontal_wrapped(|ui| {
                if ui.button(t("handover.copy")).clicked() {
                    act = Some("workingcopy".into());
                }
            });
        } else if let Some(so) = &so {
            let by = so.get("by").and_then(|v| v.as_str()).map(str::to_string).unwrap_or_default();
            let role = so.get("role").and_then(|v| v.as_str()).unwrap_or("");
            let when = so.get("at").and_then(|v| v.as_str()).unwrap_or("");
            let total = so.get("total").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let who = if role.is_empty() { by } else { format!("{by}, {role}") };
            ui.label(
                RichText::new(tf("signoff.line", &[("by", F::S(who)), ("when", F::S(when.into())), ("total", F::S(format_cents(total)))]))
                    .small()
                    .color(tok.text_dim),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button(t("signoff.remove")).clicked() {
                    act = Some("clear".into());
                }
                if ui.button(t("handover.open")).clicked() {
                    act = Some("handover".into());
                }
                if ui.button(t("x.sheets.copy")).clicked() {
                    act = Some("tsv".into());
                }
            });
        } else {
            ui.label(RichText::new(t("signoff.none")).small().color(tok.text_dim));
            ui.horizontal_wrapped(|ui| {
                if ui.button(t("signoff.open")).clicked() {
                    act = Some("open".into());
                }
                if ui.button(t("x.sheets.copy")).clicked() {
                    act = Some("tsv".into());
                }
            });
        }
        if !self.takeoff.signoff.msg.is_empty() {
            ui.label(RichText::new(&self.takeoff.signoff.msg).small().color(tok.text_dim));
        }
        if let Some(a) = act {
            let _ = self.signoff_act(&a);
        }
    }

    /// The sign-off dialog.
    pub fn signoff_windows(&mut self, ctx: &egui::Context, tok: &crate::theme::Tokens) {
        if !self.takeoff.signoff.open {
            return;
        }
        let open = self.takeoff.signoff.open;
        let mut act: Option<String> = None;
        let mut close = false;
        crate::shell::Dialog::new(t("signoff.h")).collapsible(false).show(ctx, |ui| {
            ui.label(RichText::new(t("signoff.lead")).small().color(tok.text_dim));
            ui.label(RichText::new(t("signoff.name")).small());
            ui.add(egui::TextEdit::singleline(&mut self.takeoff.signoff.by).desired_width(260.0));
            ui.label(RichText::new(t("signoff.role")).small());
            ui.add(egui::TextEdit::singleline(&mut self.takeoff.signoff.role).desired_width(260.0));
            ui.label(RichText::new(t("signoff.note")).small().color(tok.text_dim));
            crate::shell::foot(ui, |ui| {
                if ui.button(t("btn.cancel")).clicked() {
                    close = true;
                }
                if ui.add(crate::shell::Btn::primary(t("signoff.sign"))).clicked() {
                    act = Some(format!("sign:{}|{}", self.takeoff.signoff.by.trim(), self.takeoff.signoff.role.trim()));
                }
            });
        });
        self.takeoff.signoff.open = open && !close;
        if let Some(a) = act {
            let _ = self.signoff_act(&a);
            self.takeoff.signoff.open = false;
        }
    }

    /// One `takeoff.signoff` action (headless or a button).
    pub fn signoff_act(&mut self, name: &str) -> Result<(), String> {
        let (k, rest) = name.split_once(':').unwrap_or((name, ""));
        match k {
            "open" => {
                self.takeoff.signoff.open = true;
                self.takeoff.signoff.msg.clear();
            }
            "close" => self.takeoff.signoff.open = false,
            "sign" => {
                let (by, role) = rest.split_once('|').unwrap_or((rest, ""));
                let r = self.takeoff.tk.sign_off(by, role, &now_iso())?;
                if r.get("ok").and_then(Value::as_bool) == Some(true) {
                    self.takeoff.signoff.msg = t("signoff.done");
                } else {
                    let e = r.get("error").and_then(|v| v.as_str()).unwrap_or("name");
                    self.takeoff.signoff.msg = t(&format!("signoff.err.{e}"));
                }
            }
            "clear" => {
                self.takeoff.tk.clear_signoff()?;
                self.takeoff.signoff.msg = t("signoff.cleared");
            }
            "handover" => {
                let h = self.takeoff.tk.handover_json(&now_iso());
                if h.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                    let text = jv::stringify(h.get("json").unwrap_or(&Value::Null));
                    self.outbox.push(("takeoff-handover.json".into(), text.into_bytes()));
                    self.takeoff.signoff.msg = t("handover.saved");
                } else {
                    self.takeoff.signoff.msg = t("handover.save.refused");
                }
            }
            "workingcopy" => {
                if self.takeoff.tk.make_working_copy() {
                    self.takeoff.signoff.msg = t("handover.copy.done");
                } else {
                    self.takeoff.signoff.msg = t("handover.refused");
                }
            }
            "tsv" => {
                let state = self.takeoff.tk.state.clone();
                let est = base_estimate(&state);
                let csv = cc_io_takeoff::export::estimate_csv(&state, &est);
                let lines: Vec<String> = cc_takeoff::library::parse_csv(&csv)
                    .into_iter()
                    .map(|row| row.iter().map(|c| c.replace(['\t', '\r', '\n'], " ")).collect::<Vec<_>>().join("\t"))
                    .collect();
                let text = format!("{}\n", lines.join("\n"));
                self.outbox.push((format!("{}-estimate.tsv", cc_takeoff::i18n::t("x.sheets.file")), text.into_bytes()));
                self.takeoff.signoff.msg = t("x.sheets.copied");
            }
            "review" => {
                let _ = review_counts(&self.takeoff.tk.state);
            }
            other => return Err(format!("takeoff.signoff: unknown action {other}")),
        }
        let _ = estimate_lines;
        Ok(())
    }
}
