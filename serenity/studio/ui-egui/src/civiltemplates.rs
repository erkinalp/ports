//! The template manager (`civil.templates`): the project's corridor templates listed from the file model
//! (`templates::project_templates_file`), a `.cctemplates.json` file applied to the project in one undo step
//! (`templates::apply_templates_file`), and the project's templates saved as that file through the save service.

use cc_civil::templates as tp;
use serde_json::Value;

use crate::civilview::CivilView;

/// `civil.templates`: `{}` opens the manager, "off" closes it, `{apply: <templates file>}` applies the file to the
/// project in one undo step (a bad / newer file is reported and changes nothing).
pub fn templates_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let n = name.trim();
    if n == "off" {
        cv.templates_open = false;
        return Ok(());
    }
    if n.is_empty() {
        cv.templates_open = true;
        return Ok(());
    }
    let v: Value = serde_json::from_str(n).map_err(|e| format!("civil.templates: {e}"))?;
    if let Some(file) = v.get("apply") {
        let units = cv.project.units().to_string();
        let r = tp::apply_templates_file(&mut cv.project, file, &units, "templates file");
        if r.get("ok").and_then(Value::as_bool) != Some(true) {
            cv.message = format!("templates file: {} (nothing changed)", r.get("notes").cloned().unwrap_or(Value::Null));
            return Err(cv.message.clone());
        }
        cv.message = format!(
            "templates: {} added, {} replaced",
            r.get("added").and_then(Value::as_u64).unwrap_or(0),
            r.get("replaced").and_then(Value::as_u64).unwrap_or(0)
        );
        cv.templates_open = true;
        return Ok(());
    }
    if v.get("close").is_some() {
        cv.templates_open = false;
        return Ok(());
    }
    cv.templates_open = true;
    Ok(())
}

/// The template manager window: the project's templates (id, name, kind) and the Save file action.
pub fn templates_window(cv: &mut CivilView, ctx: &egui::Context, tk: &crate::theme::Tokens, acts: &mut Vec<(&'static str, String)>) {
    if !cv.templates_open {
        return;
    }
    let f = tp::project_templates_file(&cv.project.state);
    let list = f.get("templates").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut open = true;
    egui::Window::new("Templates").open(&mut open).default_width(480.0).show(ctx, |ui| {
        ui.label(egui::RichText::new(format!("{} template(s) in the project", list.len())).small().color(tk.text_dim));
        egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
            for t in &list {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(t.get("id").and_then(Value::as_str).unwrap_or("")).monospace().color(tk.text_dim));
                    ui.label(egui::RichText::new(t.get("name").and_then(Value::as_str).unwrap_or("")).strong());
                    ui.label(egui::RichText::new(t.get("kind").and_then(Value::as_str).unwrap_or("")).small().color(tk.text_dim));
                    if let Some(src) = t.get("source").and_then(Value::as_str) {
                        ui.label(egui::RichText::new(src).small().color(tk.text_dim));
                    }
                });
            }
        });
        ui.separator();
        if ui.button("Save file").clicked() {
            acts.push(("civil.templates.save", String::new()));
        }
        if !cv.message.is_empty() {
            ui.label(egui::RichText::new(&cv.message).small().color(tk.text_dim));
        }
    });
    if !open {
        cv.templates_open = false;
    }
}
