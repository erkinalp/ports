//! MarkupCraft's Notes panel (`notes-ui.js`, the pure/UI part the port can show): the open set's note and private-note
//! markups, the Notes shown switch and the open/close commands. The private-note keychain and sealing remain in
//! `cc_markup::private_notes`/`notes` and the host store; this panel is read-only about them.

use cc_markup::i18n::t0;
use egui::RichText;

use crate::pdfview::PdfView;

impl PdfView {
    /// `markup.notes`: open | close | toggle | shown:on|off.
    pub fn notes_act(&mut self, name: &str) -> Result<(), String> {
        match name {
            "open" => self.tools.notes_open = true,
            "close" => self.tools.notes_open = false,
            "toggle" => self.tools.notes_open = !self.tools.notes_open,
            "shown:on" => self.tools.notes_shown = true,
            "shown:off" => self.tools.notes_shown = false,
            other => return Err(format!("markup.notes: unknown action {other} (open, close, toggle, shown:on|off)")),
        }
        Ok(())
    }

    /// The Notes panel (`mountNotes`'s list): every note/private-note of the open set, with its sheet and scope.
    pub fn notes_dialog(&mut self, ctx: &egui::Context) {
        if !self.tools.notes_open {
            return;
        }
        let mut open = true;
        let mut shown = self.tools.notes_shown;
        let notes: Vec<_> = self.store.markups.values().filter(|m| cc_markup::notes::is_note_markup(m)).cloned().collect();
        crate::shell::Dialog::new(t0("pnotes.list.h")).collapsible(false).show(ctx, |ui| {
            ui.label(RichText::new(t0("pnotes.about")).small());
            ui.checkbox(&mut shown, "Show notes");
            ui.separator();
            if notes.is_empty() {
                ui.label(RichText::new(t0("pnotes.list.empty")).small());
            }
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for m in &notes {
                    let scope = match cc_markup::notes::scope_value(m) {
                        "private" => t0("pnotes.scope.private"),
                        _ => t0("pnotes.scope.note"),
                    };
                    let text = if m.text.is_empty() { m.label.clone() } else { m.text.clone() };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(scope).strong());
                        ui.label(text);
                    });
                    ui.label(RichText::new(format!("Sheet: {}", m.sheet())).small());
                }
            });
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::primary(t0("dlg.cancel"))).clicked() {
                    open = false;
                }
            });
        });
        self.tools.notes_shown = shown;
        self.tools.notes_open = open;
    }
}
