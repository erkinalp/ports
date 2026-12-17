//! Edit › Clean up pen (`clipboard-ui.js`'s `cleanPenMarkups`): the selected pen markups — or every pen markup on the open
//! sheet when no selected markup is a pen — become precise markups in one undo step (`Store::clean_pen_markups`).

use cc_markup::i18n::t0;

use crate::pdfview::PdfView;

impl PdfView {
    /// `markup.penclean`: clean the selected pens (or the open sheet's pens).
    pub fn pen_clean_act(&mut self) -> Result<(), String> {
        let key = self.sheet_key();
        let selected: Vec<cc_markup::model::Markup> = self.tools.sel.iter().filter_map(|id| self.store.get(id).cloned()).collect();
        let pool: Vec<cc_markup::model::Markup> = if selected.iter().any(|m| m.kind == "pen") {
            selected
        } else {
            self.store.on_sheet(&key).into_iter().cloned().collect()
        };
        let made = self
            .store
            .clean_pen_markups(&pool, &cc_markup::sketch::Opt::default(), "Clean up pen")
            .map_err(|e| format!("markup.penclean: {e:?}"))?;
        if made.is_empty() {
            self.tools.message = t0("pen.clean.none");
            return Ok(());
        }
        self.tools.sel = made.clone();
        self.tools.message = cc_markup::i18n::t("pen.clean.done", &[("n", cc_markup::i18n::Fill::N(made.len() as f64))]);
        Ok(())
    }
}
