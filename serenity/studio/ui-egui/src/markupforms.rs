//! MarkupCraft's Forms panel (`form-ui.js`'s field list): the AcroForm fields read from the current file by
//! `cc_io_markup::forms_read::read_form_bytes`, showing each field's name, type, value and widget count. Commands:
//! `markup.forms` open|close|toggle. Editing the fields (fill_form) is the next slice.

use cc_markup::i18n::t0;
use egui::RichText;

use crate::pdfview::PdfView;

impl PdfView {
    pub fn forms_act(&mut self, name: &str) -> Result<(), String> {
        if let Some(rest) = name.strip_prefix("fill:") {
            let (field, raw) = rest.split_once('=').ok_or("markup.forms: fill:NAME=VALUE")?;
            let value: serde_json::Value = serde_json::from_str(raw).unwrap_or_else(|_| serde_json::Value::String(raw.to_string()));
            let (bytes, filled, failed) = cc_io_markup::forms_write::fill_form_bytes(&self.cur.bytes, &[(field.to_string(), value)])
                .ok_or("markup.forms: the current file is not a readable PDF")?;
            if !failed.is_empty() {
                return Err(format!("markup.forms: cannot fill {}", failed.join(", ")));
            }
            self.cur.bytes = std::sync::Arc::new(bytes);
            self.tools.message = format!("Filled {filled} field{}.", if filled == 1 { "" } else { "s" });
            return Ok(());
        }
        match name {
            "open" => self.tools.forms_open = true,
            "close" => self.tools.forms_open = false,
            "toggle" => self.tools.forms_open = !self.tools.forms_open,
            other => return Err(format!("markup.forms: unknown action {other} (open, close, toggle, fill:NAME=VALUE)")),
        }
        Ok(())
    }

    pub fn forms_dialog(&mut self, ctx: &egui::Context) {
        if !self.tools.forms_open {
            return;
        }
        let forms = cc_io_markup::forms_read::read_form_bytes(&self.cur.bytes);
        let mut open = true;
        let mut pending: Option<(String, String)> = None;
        let edit = &mut self.tools.form_edit;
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
                    let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let ty = f.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    let value = match f.get("value") {
                        Some(serde_json::Value::String(s)) => s.clone(),
                        Some(serde_json::Value::Bool(b)) => b.to_string(),
                        Some(serde_json::Value::Array(a)) => {
                            a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join(", ")
                        }
                        Some(serde_json::Value::Null) | None => String::new(),
                        Some(v) => v.to_string(),
                    };
                    let n = f.get("widgets").and_then(|v| v.as_array()).map_or(0, Vec::len);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&name).strong());
                        let field = edit.entry(name.clone()).or_insert(value);
                        if ui.text_edit_singleline(field).changed() {
                            // the typing itself is enough; Fill commits it below
                        }
                        if ui.button("Fill").clicked() {
                            pending = Some((name.clone(), field.clone()));
                        }
                        ui.label(RichText::new(format!("{ty} · {n} widget{}", if n == 1 { "" } else { "s" })).small());
                    });
                }
            });
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::primary(t0("dlg.cancel"))).clicked() {
                    open = false;
                }
            });
        });
        if let Some((name, raw)) = pending {
            let value: serde_json::Value = serde_json::from_str(&raw).unwrap_or_else(|_| serde_json::Value::String(raw));
            if let Some((bytes, filled, failed)) = cc_io_markup::forms_write::fill_form_bytes(&self.cur.bytes, &[(name.clone(), value)]) {
                if failed.is_empty() {
                    self.cur.bytes = std::sync::Arc::new(bytes);
                    self.tools.message = format!("Filled {filled} field{}.", if filled == 1 { "" } else { "s" });
                    self.tools.form_edit.remove(&name);
                } else {
                    self.tools.message = format!("Could not fill {}.", failed.join(", "));
                }
            }
        }
        self.tools.forms_open = open;
    }
}
