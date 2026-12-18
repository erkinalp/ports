//! TakeoffCraft's recovery dialog (`autosave.offer` / `recoverCopy` of takeoffcraft.js): on start the journal copies
//! another session left in the store are offered ("Recover your work?"); Recover loads a copy's journal (its base and
//! segments), recovers the takeoff state and loads it, unsaved; Discard removes one; "Not now" keeps them. The words
//! are the shell's (the same dialog CadCraft draws in recoverdlg.rs); this is the takeoff's own store and document.

use cc_takeoff::autosave::{Recovery, data_key, del_record, get_big, live_sessions, orphans, public_rec, seg_key};
use cc_takeoff::jv;
use serde_json::{Value, json};

use crate::takeofftools::TakeoffMode;

fn record_of(store: &dyn cc_takeoff::autosave::Store, key: &str) -> Option<Value> {
    for app in ["takeoffcraft~j", "takeoffcraft"] {
        if let Some(r) = store.index(app).into_iter().find(|r| jv::str(r.get("key")) == Some(key)) {
            return Some(r);
        }
    }
    None
}

impl TakeoffMode {
    /// `autosave.offer()`: the copies in the store whose sessions are not running now (heartbeats: a session that beat
    /// within 45 s is alive), newest first, keeping the newest 20 within 30 days; the rest (and the heartbeats of
    /// stopped sessions) are removed. Checked once, the first frame the store exists.
    pub fn autosave_offer(&mut self, now: f64) {
        if self.recovery_checked {
            return;
        }
        self.recovery_checked = true;
        let me = self.autosave.as_ref().map(|d| d.session.clone()).unwrap_or_default();
        let Some(store) = self.autosave_store.as_deref_mut() else { return };
        let beats = store.beats("takeoffcraft");
        let live = cc_takeoff::autosave::live_sessions(&beats, now, 45000.0, &me);
        let stopped: Vec<String> =
            beats.iter().filter_map(|b| jv::str(b.get("session")).map(str::to_string)).filter(|s| !live.iter().any(|l| l == s)).collect();
        for s in stopped {
            cc_takeoff::autosave::Store::del_beat(store, "takeoffcraft", &s);
        }
        let mut records: Vec<Value> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for app in ["takeoffcraft", "takeoffcraft~j"] {
            for r in store.index(app) {
                let key = jv::str(r.get("key")).unwrap_or("").to_string();
                if key.is_empty() || seen.iter().any(|k| *k == key) {
                    continue;
                }
                seen.push(key);
                records.push(r);
            }
        }
        let (keep, drop) = cc_takeoff::autosave::orphans(&records, &live, now, 30.0, 20);
        for d in &drop {
            cc_takeoff::autosave::del_record(store, d);
        }
        let rows: Vec<Value> = keep.iter().map(public_rec).collect();
        if !rows.is_empty() {
            self.recovery = Some(Recovery::new(&rows));
        }
    }

    /// `recoverCopy(rec)`: the copy's journal folded back to the state (`recoverState`) and loaded (project_json),
    /// unsaved; the copy goes once it opened. A fresh journal follows the recovered state.
    pub fn recovery_recover(&mut self, key: &str) {
        let Some(store) = self.autosave_store.as_deref_mut() else { return };
        let Some(rec) = record_of(store, key) else {
            self.message = crate::recover::st("shell.autosave.gone", &[]);
            return;
        };
        let data = if rec.get("journal").is_some_and(|v| jv::truthy(Some(v))) {
            get_big(store, &data_key(&rec))
        } else {
            cc_takeoff::autosave::Store::get_data(store, &data_key(&rec))
        };
        let Some(base) = data else {
            self.message = crate::recover::st("shell.autosave.gone", &[]);
            return;
        };
        let segs = jv::num(rec.get("segs")).unwrap_or(0.0).max(0.0) as usize;
        let mut segments: Vec<Value> = Vec::new();
        for i in 0..segs {
            match get_big(store, &seg_key(&rec, i)) {
                Some(s) => segments.push(s),
                None => break,
            }
        }
        let recovered = json!({ "data": base, "segments": segments });
        let spec = json!({ "autoArrays": "id" });
        let state = match cc_takeoff::journal::recover_state(&recovered, &spec) {
            Ok(s) => s,
            Err(e) => {
                self.message = crate::recover::st("shell.autosave.failed", &[("reason", e)]);
                return;
            }
        };
        let project = cc_takeoff::model::project_json(&state, &cc_takeoff::bids_ui::to_iso(cc_clock::now_ms()));
        match self.tk.load(&project) {
            Ok(_) => {
                del_record(store, &rec);
                if let Some(r) = self.recovery.as_mut() {
                    r.recover(key);
                }
                let name = state.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                self.message = cc_takeoff::i18n::tf("autosave.recovered", &[("name", cc_takeoff::i18n::F::S(name))]);
                self.autosave = None;
                self.item = None;
                self.sel = None;
            }
            Err(e) => self.message = crate::recover::st("shell.autosave.failed", &[("reason", e)]),
        }
    }

    /// `Discard`: the copy (its record and data) goes.
    pub fn recovery_discard(&mut self, key: &str) {
        let Some(store) = self.autosave_store.as_deref_mut() else { return };
        if let Some(rec) = record_of(store, key) {
            del_record(store, &rec);
        }
        if let Some(r) = self.recovery.as_mut() {
            r.discard(key);
        }
    }

    /// `Discard all`: every copy offered goes; the dialog closes.
    pub fn recovery_discard_all(&mut self) {
        let keys: Vec<String> = self
            .recovery
            .as_ref()
            .map(|r| r.rows.iter().filter_map(|x| jv::str(x.get("key")).map(str::to_string)).collect())
            .unwrap_or_default();
        if let Some(store) = self.autosave_store.as_deref_mut() {
            for k in &keys {
                if let Some(rec) = record_of(store, k) {
                    del_record(store, &rec);
                }
            }
        }
        if let Some(r) = self.recovery.as_mut() {
            r.discard_all();
        }
    }

    /// The recovery dialog ("Recover your work?"), drawn over the takeoff panel while it is open.
    pub fn recovery_window(&mut self, ui: &mut egui::Ui, _tok: &crate::theme::Tokens) {
        let Some(rec) = self.recovery.clone() else { return };
        if rec.closed {
            self.recovery = None;
            return;
        }
        let mut act: Option<(u8, String)> = None;
        let mut later = false;
        let ctx = ui.ctx().clone();
        egui::Window::new(crate::recover::st("shell.autosave.title", &[]))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(&ctx, |ui| {
                ui.label(crate::recover::st(
                    "shell.autosave.lede",
                    &[("app", "TakeoffCraft".to_string()), ("n", rec.rows_left().to_string())],
                ));
                for row in &rec.rows {
                    let key = jv::str(row.get("key")).unwrap_or("").to_string();
                    let name = jv::str(row.get("name")).filter(|s| !s.is_empty()).unwrap_or("").to_string();
                    ui.horizontal(|ui| {
                        ui.label(if name.is_empty() { crate::recover::st("shell.autosave.untitled", &[]) } else { name });
                        if ui.button(crate::recover::st("shell.autosave.recover", &[])).clicked() {
                            act = Some((0, key.clone()));
                        }
                        if ui.button(crate::recover::st("shell.autosave.discard", &[])).clicked() {
                            act = Some((1, key.clone()));
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button(crate::recover::st("shell.autosave.discard_all", &[])).clicked() {
                        act = Some((2, String::new()));
                    }
                    if ui.button(crate::recover::st("shell.autosave.later", &[])).clicked() {
                        later = true;
                    }
                });
            });
        if later {
            if let Some(r) = self.recovery.as_mut() {
                r.later();
            }
            self.recovery = None;
            return;
        }
        if let Some((kind, key)) = act {
            match kind {
                0 => self.recovery_recover(&key),
                1 => self.recovery_discard(&key),
                _ => self.recovery_discard_all(),
            }
        }
    }
}
