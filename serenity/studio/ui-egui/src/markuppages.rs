//! MarkupCraft's Pages dialog (`pages-ui.js`'s size label): every open page with its paper size name and dimensions,
//! grouped by size with the odd groups marked, from the pure `pagesize` model. Commands: `markup.pages` open|close|toggle.

use cc_markup::i18n::{t, t0};
use egui::RichText;

use crate::pdfview::PdfView;

impl PdfView {
    pub fn pages_size_act(&mut self, name: &str) -> Result<(), String> {
        match name {
            "open" => self.tools.pages_open = true,
            "close" => self.tools.pages_open = false,
            "toggle" => self.tools.pages_open = !self.tools.pages_open,
            other => return Err(format!("markup.pagesizes: unknown action {other} (open, close, toggle)")),
        }
        Ok(())
    }

    /// `pagesUI`: the pages by size, the most common size first, others marked odd.
    pub fn pages_dialog(&mut self, ctx: &egui::Context) {
        if !self.tools.pages_open {
            return;
        }
        let sheets = self.sheet_list();
        let items: Vec<(String, Option<cc_markup::pagesize::PageSize>)> = sheets
            .iter()
            .map(|s| (s.key.clone(), Some(crate::pdfview::page_size_of(&s.file.pages[s.index]))))
            .collect();
        let groups = cc_markup::pagesize::group_by_size(&items);
        let mut open = true;
        crate::shell::Dialog::new("Page sizes").collapsible(false).show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                for (gi, g) in groups.iter().enumerate() {
                    let odd = gi > 0 || g.odd;
                    let custom_h = t0("psize.custom");
                    let mut heading = g.name.unwrap_or(&custom_h).to_string();
                    if odd {
                        heading.push_str(" — ");
                        heading.push_str(&t0("psize.odd"));
                    }
                    ui.label(RichText::new(heading).strong());
                    for key in &g.keys {
                        if let Some(s) = sheets.iter().find(|s| s.key == *key) {
                            let z = crate::pdfview::page_size_of(&s.file.pages[s.index]);
                            let custom = t0("psize.custom");
                            let name = z.name.unwrap_or(&custom);
                            let orient = t(&format!("psize.orient.{}", z.orient), &[]);
                            ui.label(format!(
                                "  {} — {} ({})",
                                s.file.title(&self.store, s.index),
                                t("psize.named", &[("name", name.to_string().into()), ("orient", orient.into())]),
                                cc_markup::pagesize::size_text(&z)
                            ));
                        }
                    }
                }
            });
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::primary(t0("dlg.cancel"))).clicked() {
                    open = false;
                }
            });
        });
        self.tools.pages_open = open;
    }
}
