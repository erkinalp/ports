//! MarkupCraft's Forms panel (`form-ui.js`'s field list): the AcroForm fields read from the current file by
//! `cc_io_markup::forms_read::read_form_bytes`, showing each field's name, type, value and widget count. Commands:
//! `markup.forms` open|close|toggle. Editing the fields (fill_form) is the next slice.

use cc_markup::i18n::t0;
use egui::RichText;

use crate::pdfview::PdfView;

impl PdfView {
    pub fn forms_act(&mut self, name: &str) -> Result<(), String> {
        match name {
            "open" => self.tools.forms_open = true,
            "close" => self.tools.forms_open = false,
            "toggle" => self.tools.forms_open = !self.tools.forms_open,
            other => return Err(format!("markup.forms: unknown action {other} (open, close, toggle)")),
        }
        Ok(())
    }

    pub fn forms_dialog(&mut self, ctx: &egui::Context) {
        if !self.tools.forms_open {
            return;
        }
        let forms = cc_io_markup::forms_read::read_form_bytes(&self.cur.bytes);
        let mut open = true;
        crate::shell::Dialog::new("Form fields").collapsible(false).show(ctx, |ui| {
            let Some(form) = forms.as_ref() else {
                ui.label("This file has no fillable form fields on its pages.");
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::primary(t0("dlg.cancel"))).clicked() {
                        open = false;
                    }
                });
                return;
            };
            egui::ScrollArea::vertical().max_height(480.0).show(ui, |ui| {
                for f in form.get("fields").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                    let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let ty = f.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    let value = match f.get("value") {
                        Some(serde_json::Value::String(s)) => s.clone(),
                        Some(serde_json::Value::Bool(b)) => b.to_string(),
                        Some(serde_json::Value::Array(a)) => a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join(", "),
                        Some(serde_json::Value::Null) | None => String::new(),
                        Some(v) => v.to_string(),
                    };
                    let n = f.get("widgets").and_then(|v| v.as_array()).map_or(0, Vec::len);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).strong());
                        ui.label(format!("{ty}: {value} ({n} widget{})", if n == 1 { "" } else { "s" }));
                    });
                }
            });
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::primary(t0("dlg.cancel"))).clicked() {
                    open = false;
                }
            });
        });
        self.tools.forms_open = open;
    }
}
