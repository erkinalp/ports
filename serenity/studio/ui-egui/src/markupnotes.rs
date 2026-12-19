//! MarkupCraft's Notes panel (`notes-ui.js`, the pure/UI part the port can show): the open set's note and private-note
//! markups, the Notes shown switch and the open/close commands. The private-note keychain and sealing remain in
//! `cc_markup::private_notes`/`notes` and the host store; this panel is read-only about them.

use cc_markup::i18n::t0;
use cc_markup::notes::NotesHost;
use cc_markup::private_notes::{KeyStore, Keychain, Random};
use egui::RichText;

use crate::pdfview::PdfView;

struct UiKeyStore {
    rec: Option<serde_json::Value>,
}
impl KeyStore for UiKeyStore {
    fn get(&mut self) -> Option<serde_json::Value> {
        self.rec.clone()
    }
    fn set(&mut self, v: &serde_json::Value) {
        self.rec = Some(v.clone());
    }
    fn clear(&mut self) {
        self.rec = None;
    }
}
struct UiHost<'a>(&'a mut std::collections::BTreeMap<String, Vec<serde_json::Value>>);
impl NotesHost for UiHost<'_> {
    fn read(&mut self, uid: &str) -> Vec<serde_json::Value> {
        self.0.get(uid).cloned().unwrap_or_default()
    }
    fn write(&mut self, uid: &str, blobs: &[serde_json::Value]) {
        self.0.insert(uid.to_string(), blobs.to_vec());
    }
}
struct UiRng(u64);
impl Random for UiRng {
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|i| ((self.0 + i as u64) as u8).wrapping_mul(31)).collect()
    }
}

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
        let mut store = UiKeyStore { rec: self.tools.notes_key.clone() };
        let mut rng = UiRng(1);
        let mut kc = Keychain::new(&mut store, &mut rng);
        let state = kc.load();
        let mut status = self.tools.notes_status.clone();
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
            ui.separator();
            ui.label(RichText::new(format!("Private notes: {}", state)).strong());
            if state != "open" {
                ui.horizontal(|ui| {
                    ui.label("Passphrase");
                    ui.text_edit_singleline(&mut self.tools.notes_pass);
                });
                ui.checkbox(&mut self.tools.notes_remember, "Stay unlocked on this device");
                if ui.add(crate::shell::Btn::new("Unlock")).clicked() {
                    let r = kc.unlock(&self.tools.notes_pass, self.tools.notes_remember, &[]);
                    status = if r.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
                        "Private notes are on.".to_string()
                    } else {
                        "That passphrase is not right.".to_string()
                    };
                }
            } else {
                if ui.add(crate::shell::Btn::new("Lock")).clicked() {
                    kc.lock();
                    status = "Private notes locked and sealed.".to_string();
                }
                if ui.add(crate::shell::Btn::new("Seal private notes")).clicked() {
                    let all: Vec<cc_markup::model::Markup> = self.store.markups.values().cloned().collect();
                    match cc_markup::notes::pack_notes(&all, &self.tools.author, &mut kc) {
                        Ok(p) if p.blob.is_some() => {
                            self.tools.notes_blob = p.blob;
                            status = format!(
                                "Sealed {} private note{}.",
                                all.iter().filter(|m| m.is_private()).count(),
                                if all.iter().filter(|m| m.is_private()).count() == 1 { "" } else { "s" }
                            );
                        }
                        Ok(_) => status = "No private notes to seal.".to_string(),
                        Err(e) => status = e,
                    }
                }
                if ui.add_enabled(self.tools.notes_uid.is_some(), crate::shell::Btn::new("Adopt private notes")).clicked() {
                    if let Some(uid) = self.tools.notes_uid.clone() {
                        let mut host = UiHost(&mut self.tools.notes_host);
                        let (add, left) = cc_markup::notes::adopt_from_host(&kc, &mut host, &uid);
                        let n = add.len();
                        if n > 0 {
                            let _ = self.store.change("Adopt private notes", |tx| {
                                for m in add {
                                    tx.add(m)?;
                                }
                                Ok(())
                            });
                        }
                        status = if n > 0 {
                            format!("Private notes opened: {n}.")
                        } else if left.is_empty() {
                            "No private notes to open.".to_string()
                        } else {
                            format!("{} blobs could not be opened.", left.len())
                        };
                    }
                }
                if ui.add(crate::shell::Btn::new("File private notes")).clicked() {
                    let all: Vec<cc_markup::model::Markup> = self.store.markups.values().cloned().collect();
                    let stored = self.tools.notes_uid.as_ref().and_then(|u| self.tools.notes_host.get(u)).cloned().unwrap_or_default();
                    let mut seq = self.tools.notes_host_seq;
                    let mut new_uid = || {
                        seq += 1;
                        format!("{seq:032x}")
                    };
                    let mut host = UiHost(&mut self.tools.notes_host);
                    match cc_markup::notes::pack_for_host(
                        &all,
                        &self.tools.author,
                        &mut kc,
                        &[],
                        &stored,
                        &mut host,
                        self.tools.notes_uid.clone(),
                        &mut new_uid,
                    ) {
                        Ok(p) => {
                            self.tools.notes_uid = p.uid;
                            self.tools.notes_host_seq = seq;
                            status = if p.filed {
                                "Private notes filed with the host.".to_string()
                            } else {
                                "No private notes to file.".to_string()
                            };
                        }
                        Err(e) => status = e,
                    }
                }
            }
            if !status.is_empty() {
                ui.label(RichText::new(&status).small());
            }
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::primary(t0("dlg.cancel"))).clicked() {
                    open = false;
                }
            });
        });
        self.tools.notes_shown = shown;
        self.tools.notes_key = store.rec;
        self.tools.notes_status = status;
        self.tools.notes_open = open;
    }
}
