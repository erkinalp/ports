//! `learn-ui.js` — the page side of "what TakeoffCraft learned" (0.8 SU.811, `sx-learn`): the toolbar's Learned
//! button and its dialog, the offer bar on a sheet where something learned can be used, finding a learned symbol
//! (through the page's own Auto count review: the person still accepts every mark), "Same as last job…", saving and
//! adding condition sets, assembly suggestions and "Repeat on every page".
//!
//! The data and the edits are `cc_takeoff::learn` / `learn_apply` (DOM-free): `empty_learn`, `learned_count`,
//! `unpack_template`, `learn_symbol`, `symbol_used`, `search_scales`, `save_set`, `rank_assemblies`, `forget`,
//! `forget_all`, `merge_learn`, `set_item`, `set_plan`, `save_repeat`, `repeat_plan`, `repeat_on_sheets`,
//! `pattern_clip`, `apply_set`, `apply_assembly`, `change_learn`. This module is the JS `mountLearn` session and its
//! `api`; the panel/dialog rendering is [`TakeoffMode::learn_dialog`] / [`TakeoffMode::learn_offer_bar`] (called from
//! `pdfview.rs` and `takeofftools.rs`), the boxed-symbol search is `cc_io_takeoff::learn_page::find_run` and the view
//! glue (rasterizing the open sheets, the Auto count review's drawing for several sheets) is `pdfview.rs` /
//! `takeofftools.rs`.
//!
//! No trained model, no network: classic template matching on the person's own sheets; what it keeps is in the
//! takeoff's project file (key `learn`).

use std::collections::BTreeSet;

use cc_takeoff::i18n::{F, t, tf, tn};
use cc_takeoff::jv;
use cc_takeoff::learn::{self, asm_id, empty_learn, learned_count, rank_assemblies, set_item, set_plan};
use cc_takeoff::learn_apply::{self, RepeatOpts, apply_assembly, apply_set, change_learn, pattern_clip, repeat_on_sheets, repeat_plan};
use cc_takeoff::model::{Ch, Takeoff, limits, next_id, normal_item};
use serde_json::{Map, Value, json};

use crate::takeofftools::TakeoffMode;

use crate::autocount::{AutoCount, LearnedFind, Match};

/// The Learned button's state, offer bar and dialog (the JS `mountLearn`'s locals: `offered`, `dlg`, `asmQ`).
#[derive(Default)]
pub struct LearnUi {
    /// the "What it learned" dialog is open
    pub open: bool,
    /// the assembly search field (`asmQ`)
    pub asm_q: String,
    /// the sheets the offer bar was shown on this session (`offered`)
    pub offered: BTreeSet<String>,
    /// the small ask dialog open over the Learned dialog, if any (`ask` in the JS)
    pub ask: Option<LearnAsk>,
    /// a learned symbol's search the window should start next: (symbol id, every sheet) (`find` from the dialog/bar)
    pub find_want: Option<(String, bool)>,
    /// the "Same as last job…" button asked for the host file picker
    pub want_pick: bool,
}

/// The ask dialogs learn-ui.js opens over the Learned dialog.
#[derive(Debug, Clone)]
pub enum LearnAsk {
    /// "Save the conditions as a set": the name typed and the error it shows
    SaveSet { name: String, error: String },
    /// "Repeat on every page": the name typed, the clip as copied (`wire`), its validated `clip`, the `repeat_plan`
    /// and the skipped pages line; the error an empty name shows
    Repeat { name: String, wire: Value, clip: Value, plan: Value, skipped: String, error: String },
    /// "Same as last job": the other takeoff's name and file, its items' plan, its items and what it learned, and
    /// the two checkboxes
    LastJob { file: String, job: String, plan: Value, other_items: Vec<Value>, other_learn: Value, items: bool, learn: bool },
    /// "Clear everything it learned?"
    ClearAll,
}

fn same_name(a: &str, b: &str) -> bool {
    cc_m3d::js::trim(a).to_lowercase() == cc_m3d::js::trim(b).to_lowercase()
}

/// `day(iso)`: the first ten characters of an ISO timestamp (empty when there is none).
fn day(iso: &str) -> String {
    iso.chars().take(10).collect()
}

/// `new Date().toISOString()`: the clock the engine takes as an argument.
fn now_at() -> String {
    cc_takeoff::bids_ui::to_iso(cc_clock::now_ms())
}

/// The random source the JS takes from `Math.random` (a deterministic counter here, as `pdfcmd.rs` does).
fn rng() -> impl FnMut() -> f64 {
    let mut seed = cc_clock::now_ms().to_bits() ^ 0x9E37_79B9_7F4A_7C15;
    move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        #[allow(clippy::cast_precision_loss)]
        let x = ((seed >> 11) as f64) / ((1u64 << 53) as f64);
        x
    }
}

/// `TYPE_LABELS[a.type] || a.type` for an assembly's sub line.
fn type_label(ty: &str) -> String {
    match ty {
        "count" | "linear" | "area" | "fixed" => t(&format!("type.{ty}")),
        other => other.to_string(),
    }
}

/// A learned symbol's item name for a search's status line: the item it would make, else the existing item's.
pub fn find_item_name(tk: &Takeoff, ac: &AutoCount) -> String {
    if let Some(name) = ac.learned.as_ref().and_then(|l| l.create.as_ref()).and_then(|c| c.get("name")).map(|v| jv::to_string(Some(v))) {
        return name;
    }
    tk.item(&ac.item).and_then(|it| it.get("name")).map(|v| jv::to_string(Some(v))).unwrap_or_default()
}

/// The JS `target(s)`: a sheet as [`repeat_plan`] takes it.
fn target_json(page_info: Option<&([f64; 4], f64)>, scale: Option<&Value>, key: &str) -> Value {
    let (view, uu) = page_info.map_or((Value::Null, Value::Null), |(v, u)| (json!(v), json!(u)));
    let fpu = scale.and_then(|s| s.get("ftPerUnit")).filter(|v| jv::truthy(Some(v))).cloned().unwrap_or(Value::Null);
    let label = scale.and_then(|s| s.get("label")).filter(|v| jv::truthy(Some(v))).cloned().unwrap_or(Value::from(""));
    json!({ "key": key, "view": view, "userUnit": uu, "ftPerUnit": fpu, "label": label })
}

impl TakeoffMode {
    /// `ensure()`: every takeoff carries a learn section (not an undo step, like opening a PDF).
    pub fn learn_ensure(&mut self) {
        if self.tk.state.get("learn").is_some_and(Value::is_object) {
            return;
        }
        if let Some(o) = self.tk.state.as_object_mut() {
            o.insert("learn".into(), empty_learn());
        }
    }

    /// `L()`: the learn section (an empty one when the state has none yet).
    pub fn learn_state(&self) -> Value {
        self.tk.state.get("learn").filter(|l| l.is_object()).cloned().unwrap_or_else(empty_learn)
    }

    /// `learnedCount(L())`.
    pub fn learn_count(&self) -> f64 {
        learned_count(&self.learn_state())
    }

    /// The offer bar's badge line: `sx.su811.tool.title` + the count, as the Learned button's title.
    pub fn learn_tool_tip(&self) -> String {
        let n = self.learn_count();
        let mut s = t("sx.su811.tool.title");
        if n > 0.0 {
            s = format!("{s} {}", tn("sx.su811.tool.count", n));
        }
        s
    }

    /// `renderDialog`'s toggle: learning on (remove `off`) or off (`off: true`), one undo step.
    pub fn learn_toggle(&mut self, on: bool) {
        let label = t(if on { "sx.su811.on.undo" } else { "sx.su811.off.undo" });
        match change_learn(&mut self.tk, &label, |l| {
            if on {
                if let Some(o) = l.as_object_mut() {
                    o.shift_remove("off");
                }
            } else if let Some(o) = l.as_object_mut() {
                o.insert("off".into(), Value::Bool(true));
            }
            true
        }) {
            Ok(_) => {}
            Err(e) => self.message = e,
        }
    }

    /// `del(kind, id, name)`: forget one learned thing, one undo step.
    pub fn learn_forget(&mut self, kind: &str, id: &str, name: &str) {
        let label = tf("sx.su811.del.undo", &[("name", F::S(name.into()))]);
        match change_learn(&mut self.tk, &label, |l| learn::forget(l, kind, id)) {
            Ok(true) => self.message = tf("sx.su811.del.done", &[("name", F::S(name.into()))]),
            Ok(false) => {}
            Err(e) => self.message = e,
        }
    }

    /// `clearAll()` confirmed: forget everything (the off switch stays), one undo step.
    pub fn learn_clear_all(&mut self) {
        let n = self.learn_count();
        let label = t("sx.su811.clear.undo");
        match change_learn(&mut self.tk, &label, |l| {
            learn::forget_all(l);
            true
        }) {
            Ok(true) => self.message = tn("sx.su811.clear.done", n),
            Ok(false) => {}
            Err(e) => self.message = e,
        }
    }

    /// `saveSetAsk()` confirmed: the takeoff's conditions as a named set (a set of the same name is replaced).
    pub fn learn_save_set(&mut self, name: &str) {
        let items = self.tk.state.get("items").cloned().unwrap_or_else(|| json!([]));
        let n = jv::arr(Some(&items)).map_or(0, Vec::len);
        let at = now_at();
        let mut rnd = rng();
        let label = tf("sx.su811.set.saved.undo", &[("name", F::S(name.into()))]);
        match change_learn(&mut self.tk, &label, |l| {
            let saved = learn::save_set(l, &Value::from(name), &items, &at, &mut rnd);
            jv::truthy(Some(&saved))
        }) {
            Ok(true) => self.message = tf("sx.su811.set.saved", &[("name", F::S(name.into())), ("n", F::N(n as f64))]),
            Ok(false) => {}
            Err(e) => self.message = e,
        }
    }

    /// `applySet`: add the set's conditions this takeoff does not have yet, one undo step; the first new item active.
    pub fn learn_apply_set(&mut self, id: &str) {
        let l = self.learn_state();
        let Some(set) = jv::arr(l.get("sets")).and_then(|s| s.iter().find(|x| jv::str(x.get("id")) == Some(id)).cloned()) else {
            return;
        };
        let name = jv::to_string(set.get("name"));
        match apply_set(&mut self.tk, &set, None) {
            Ok(r) => {
                let ids = jv::arr(r.get("ids")).cloned().unwrap_or_default();
                let n = ids.len();
                if let Some(first) = ids.first().and_then(Value::as_str) {
                    self.item = Some(first.to_string());
                }
                self.message = tf("sx.su811.set.done", &[("n", F::N(n as f64)), ("name", F::S(name))]);
            }
            Err(e) => self.message = e,
        }
    }

    /// `applyAssembly`: add the suggested assembly's item, one undo step; it becomes active.
    pub fn learn_apply_asm(&mut self, a: &Value) {
        let name = jv::to_string(a.get("name"));
        match apply_assembly(&mut self.tk, a) {
            Ok(Some(id)) => {
                self.item = Some(id);
                self.message = tf("sx.su811.asm.done", &[("name", F::S(name))]);
            }
            Ok(None) => {}
            Err(e) => self.message = e,
        }
    }

    /// `rankAssemblies(l, { q: asmQ, state })`: the assemblies this takeoff does not have, most used first.
    pub fn learn_ranked(&self, q: &str) -> Vec<Value> {
        let l = self.learn_state();
        let at = now_at();
        let opts = json!({ "q": q, "state": self.tk.state });
        rank_assemblies(&l, &opts, &at)
    }

    /// `target(s)`: a sheet as [`repeat_plan`] takes it.
    pub fn sheet_target(&self, key: &str) -> Value {
        target_json(self.page_info.get(key), self.tk.scale_of(key), key)
    }

    /// `repeatLearned(rep, keys)`: put a learned pattern on the open pages that fit (`keys` limits the pages), in
    /// one undo step; `{ id }` counts the pattern used again.
    pub fn learn_repeat_learned(&mut self, id: &str, keys: Option<&[String]>) {
        let l = self.learn_state();
        let Some(rep) = jv::arr(l.get("repeats")).and_then(|rs| rs.iter().find(|r| jv::str(r.get("id")) == Some(id)).cloned()) else {
            return;
        };
        let name = jv::to_string(rep.get("name"));
        let c = pattern_clip(&rep);
        if c.get("ok") != Some(&Value::Bool(true)) {
            self.message = jv::to_string(c.get("error"));
            return;
        }
        let clip = c.get("clip").cloned().unwrap_or(Value::Null);
        let open = self.sheet_order();
        let list: Vec<String> = match keys {
            Some(k) => open.into_iter().filter(|s| k.iter().any(|x| x == s)).collect(),
            None => open,
        };
        let targets: Vec<Value> = list.iter().map(|k| self.sheet_target(k)).collect();
        let plan = repeat_plan(&clip, &targets, &self.tk.state);
        let sheets: Vec<String> =
            jv::arr(plan.get("sheets")).map(|a| a.iter().map(|v| jv::to_string(Some(v))).collect()).unwrap_or_default();
        if sheets.is_empty() {
            self.message = tf("sx.su811.rep.none", &[("name", F::S(name))]);
            return;
        }
        let at = now_at();
        let mut rnd = rng();
        let o = RepeatOpts { learn: Some(json!({ "id": id })), ..Default::default() };
        match repeat_on_sheets(&mut self.tk, &clip, &sheets, &o, &at, &mut rnd) {
            Ok(Some(out)) => {
                let n = out.get("marks").and_then(Value::as_f64).unwrap_or(0.0);
                let pages = out.get("sheets").and_then(Value::as_f64).unwrap_or(0.0);
                self.message = tf("sx.su811.rep.done", &[("n", F::N(n)), ("pages", F::N(pages))]);
            }
            Ok(None) => {}
            Err(e) => self.message = e,
        }
    }

    /// `repeatSelected()`: the selected marks (one sheet, Shift+click and Select all) as a clip, planned over the
    /// other open pages; the ask dialog opens with the default name and what the plan says.
    pub fn learn_repeat_selected(&mut self) {
        let ids = self.sel_ids();
        if ids.is_empty() {
            self.message = t("sx.su811.rep.nosel");
            return;
        }
        let Some(src_key) =
            ids.first().and_then(|id| self.tk.mark(id)).and_then(|m| m.get("sheet")).and_then(Value::as_str).map(str::to_string)
        else {
            return;
        };
        let open = self.sheet_order();
        if !open.iter().any(|k| *k == src_key) {
            return;
        }
        let ctx = {
            let (view, uu) = self.page_info.get(&src_key).copied().map_or((None, None), |(v, u)| (Some(json!(v)), Some(json!(u))));
            cc_takeoff::clipboard::CopyCtx { view, user_unit: uu, source: "rust".into(), now: 0.0 }
        };
        let Some(wire) = cc_takeoff::clipboard::copy_marks(&self.tk.state, &ids, &ctx) else {
            self.message = t("sx.su811.rep.nosel");
            return;
        };
        let r = match cc_takeoff::clipboard::read_clip(&wire) {
            Ok(rc) => json!({ "ok": true, "clip": rc.clip, "warnings": rc.warnings }),
            Err(e) => json!({ "ok": false, "error": e }),
        };
        if r.get("ok") != Some(&Value::Bool(true)) {
            self.message = jv::str(r.get("error")).map_or_else(|| t("sx.su811.rep.nosel"), str::to_string);
            return;
        }
        let clip = r.get("clip").cloned().unwrap_or(Value::Null);
        let default_name = {
            let names: Vec<String> =
                jv::arr(wire.get("items")).map(|l| l.iter().map(|i| jv::to_string(i.get("name"))).collect()).unwrap_or_default();
            cc_m3d::js::slice16(&names.join(", "), 80).to_string()
        };
        let targets: Vec<Value> = open.iter().filter(|k| **k != src_key).map(|k| self.sheet_target(k)).collect();
        let plan = repeat_plan(&clip, &targets, &self.tk.state);
        let skipped = {
            let list = jv::arr(plan.get("skipped")).cloned().unwrap_or_default();
            if list.is_empty() {
                String::new()
            } else {
                let mut why: Vec<String> = Vec::new();
                for s in &list {
                    let w = jv::to_string(s.get("why"));
                    if !why.contains(&w) {
                        why.push(w);
                    }
                }
                tf("sx.su811.rep.skipped", &[("n", F::N(list.len() as f64)), ("why", F::S(why.join(" ")))])
            }
        };
        self.learn.ask = Some(LearnAsk::Repeat { name: default_name, wire, clip, plan, skipped, error: String::new() });
    }

    /// The Repeat ask confirmed: when no other page fits, the pattern is kept (no use counted); otherwise it goes on
    /// the pages in one undo step, with the pattern saved (or the learned one counted) unless learning is off.
    pub fn learn_repeat_apply(&mut self, name: &str, wire: &Value, clip: &Value, plan: &Value) {
        let name = cc_m3d::js::trim(name).to_string();
        let sheets: Vec<String> =
            jv::arr(plan.get("sheets")).map(|a| a.iter().map(|v| jv::to_string(Some(v))).collect()).unwrap_or_default();
        let learn_off = self.learn_state().get("off") == Some(&Value::Bool(true));
        let at = now_at();
        let mut rnd = rng();
        if sheets.is_empty() {
            // `saveRepeatOnly`: kept so pages opened later can get it (no use counted)
            let label = t("sx.su811.rep.saved.undo");
            let n = name.clone();
            match change_learn(&mut self.tk, &label, |l| {
                if l.get("off") == Some(&Value::Bool(true)) {
                    return false;
                }
                let before = jv::arr(l.get("repeats"))
                    .and_then(|rs| rs.iter().find(|x| same_name(&jv::to_string(x.get("name")), &n)).and_then(|x| x.get("uses")))
                    .and_then(Value::as_f64);
                let saved = learn::save_repeat(l, &Value::from(n.as_str()), wire, &at, &mut rnd);
                if !jv::truthy(Some(&saved)) {
                    return false;
                }
                if let Some(Value::Array(rs)) = l.get_mut("repeats")
                    && let Some(r) = rs.iter_mut().find(|x| same_name(&jv::to_string(x.get("name")), &n))
                    && let Some(o) = r.as_object_mut()
                {
                    o.insert("uses".into(), Value::from(before.unwrap_or(0.0)));
                }
                true
            }) {
                Ok(true) => self.message = tf("sx.su811.rep.saved", &[("name", F::S(name))]),
                Ok(false) => {}
                Err(e) => self.message = e,
            }
            return;
        }
        let o = RepeatOpts {
            wire: if learn_off { None } else { Some(wire.clone()) },
            learn: if learn_off { None } else { Some(json!({ "name": name })) },
            ..Default::default()
        };
        match repeat_on_sheets(&mut self.tk, clip, &sheets, &o, &at, &mut rnd) {
            Ok(Some(out)) => {
                let n = out.get("marks").and_then(Value::as_f64).unwrap_or(0.0);
                let pages = out.get("sheets").and_then(Value::as_f64).unwrap_or(0.0);
                self.message = tf("sx.su811.rep.done", &[("n", F::N(n)), ("pages", F::N(pages))]);
            }
            Ok(None) => {}
            Err(e) => self.message = e,
        }
    }

    /// `sameAsLastJob()`'s file: another takeoff's project file read (`readProject`), its conditions planned against
    /// this takeoff's items and what it learned; the ask dialog shows the two checkboxes.
    pub fn takeoff_learn_project(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let json: Value = match serde_json::from_slice(bytes) {
            Ok(v) => v,
            Err(_) => {
                self.message = tf("open.notjson", &[("file", F::S(name.into()))]);
                return Ok(());
            }
        };
        let r = match cc_takeoff::model::read_project(&json) {
            Ok(r) => r,
            Err(e) => {
                self.message = e;
                return Ok(());
            }
        };
        let other = r.state;
        let ol = other.get("learn").filter(|l| l.is_object()).cloned().unwrap_or(Value::Null);
        let other_items: Vec<Value> = jv::arr(other.get("items")).cloned().unwrap_or_default();
        let as_set = json!({ "items": other_items.iter().map(set_item).collect::<Vec<_>>() });
        let plan = set_plan(&as_set, self.tk.state.get("items").unwrap_or(&json!([])));
        let add_n = jv::arr(plan.get("add")).map_or(0, Vec::len);
        let lc = learned_count(&ol);
        let job = jv::to_string(other.get("name"));
        self.learn.ask =
            Some(LearnAsk::LastJob { file: name.to_string(), job, plan, other_items, other_learn: ol, items: add_n > 0, learn: lc > 0.0 });
        Ok(())
    }

    /// `sameAsLastJob()` confirmed: the ticked items, the other's learned things merged and its conditions kept as a
    /// set, all ONE undo step (`changeLearn` + `addItemsInStep`).
    pub fn learn_last_job_apply(
        &mut self,
        items_on: bool,
        learn_on: bool,
        job: &str,
        plan: &Value,
        other_items: &[Value],
        other_learn: &Value,
    ) {
        let set_name = tf("sx.su811.last.setname", &[("job", F::S(job.into()))]);
        let label = tf("sx.su811.last.undo", &[("job", F::S(job.into()))]);
        let add: Vec<Value> = jv::arr(plan.get("add")).cloned().unwrap_or_default();
        let at = now_at();
        let mut rnd = rng();
        let ol = other_learn.clone();
        let list = other_items.to_vec();
        let res = self.tk.change(&label, |s| {
            if s.get("learn").map_or(true, |l| !l.is_object())
                && let Some(o) = s.as_object_mut()
            {
                o.insert("learn".into(), empty_learn());
            }
            let mut merged = Value::Null;
            let mut added: usize = 0;
            if learn_on
                && jv::truthy(Some(&ol))
                && let Some(l) = s.get_mut("learn")
            {
                merged = learn::merge_learn(l, &ol);
            }
            if !list.is_empty()
                && let Some(l) = s.get_mut("learn")
            {
                let items_v = Value::Array(list.clone());
                learn::save_set(l, &Value::from(set_name.as_str()), &items_v, &at, &mut rnd);
            }
            if items_on {
                for f in &add {
                    let len = jv::arr(s.get("items")).map_or(0, Vec::len);
                    if len >= limits::ITEMS {
                        break;
                    }
                    let id = next_id(s, "i");
                    let comps: Vec<Value> = jv::arr(f.get("components"))
                        .map(|l| {
                            l.iter()
                                .map(|c| {
                                    let mut co = jv::obj(Some(c)).cloned().unwrap_or_default();
                                    co.insert("id".into(), Value::from(next_id(s, "c")));
                                    Value::Object(co)
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let mut ff = jv::obj(Some(f)).cloned().unwrap_or_default();
                    ff.insert("id".into(), Value::from(id));
                    ff.insert("components".into(), Value::Array(comps));
                    let it = normal_item(&ff);
                    if let Some(Value::Array(items)) = s.get_mut("items") {
                        items.push(Value::Object(it));
                    }
                    added = added.saturating_add(1);
                }
            }
            Ok(Ch::Commit(json!({ "added": added, "merged": merged })))
        });
        match res {
            Ok(Some(out)) => {
                let added = out.get("added").and_then(Value::as_f64).unwrap_or(0.0);
                let m = out.get("merged").cloned().unwrap_or_else(|| json!({}));
                let num = |k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                self.message = tf(
                    "sx.su811.last.done",
                    &[
                        ("items", F::N(added)),
                        ("symbols", F::N(num("symbols"))),
                        ("asm", F::N(num("asm"))),
                        ("repeats", F::N(num("repeats"))),
                        ("job", F::S(job.into())),
                    ],
                );
                self.learn.offered.clear();
            }
            Ok(None) => {}
            Err(e) => self.message = e,
        }
    }

    /// `confirmed(ac, n, it)`: remember the symbol the person just accepted (count everything's Add, Auto count's
    /// Add). `run` is `{ item: {name, color, unit}, tpl, px, ft, th, n }`. Mutates the learn section in place (no
    /// undo step, as the JS does) and appends the `sym.learned` / `sym.again` line to the status.
    pub fn learn_confirmed_run(&mut self, run: &Value) -> Option<Value> {
        let off = self.tk.state.get("learn").is_none_or(|l| !l.is_object() || l.get("off") == Some(&Value::Bool(true)));
        if off {
            return None;
        }
        let at = now_at();
        let mut rnd = rng();
        let name = jv::to_string(run.get("item").and_then(|i| i.get("name")));
        let r = {
            let l = self.tk.state.get_mut("learn")?;
            learn::learn_symbol(l, run, &at, &mut rnd)
        };
        if !jv::truthy(Some(&r)) {
            return None;
        }
        let text = tf(
            if r.get("merged") == Some(&Value::Bool(true)) { "sx.su811.sym.again" } else { "sx.su811.sym.learned" },
            &[("item", F::S(name))],
        );
        self.message = if self.message.is_empty() { text } else { format!("{} {text}", self.message) };
        Some(r)
    }

    /// `confirmed(ac, n, it)` after Auto count's Add: the boxed symbol the person accepted is remembered.
    pub fn learn_confirmed(&mut self, ac: &AutoCount, n: usize) {
        if n == 0 || ac.learned.is_some() {
            return;
        }
        let Some(it) = self.tk.item(&ac.item) else { return };
        let item = json!({ "name": it.get("name"), "color": it.get("color"), "unit": it.get("unit") });
        let ft = self.ft_per_unit(&ac.sheet);
        let run = json!({
            "item": item,
            "tpl": ac.tpl,
            "px": ac.px,
            "ft": ft.map_or(Value::Null, |f| json!(f)),
            "th": ac.threshold,
            "n": n as f64,
        });
        let _ = self.learn_confirmed_run(&run);
    }

    /// Count everything's `ctx.learn(...)` after Add: each accepted group's legend symbol is remembered (`runs`:
    /// `[{ tpl, px, n, item, th }]` from [`crate::countall_ui::CountAllUi::accept`]).
    pub fn learn_from_countall(&mut self, runs: &Value, ft: Option<f64>) {
        for run in jv::arr(Some(runs)).map_or(&[][..], Vec::as_slice) {
            let n = run.get("n").and_then(Value::as_f64).unwrap_or(0.0);
            if !(n > 0.0) {
                continue;
            }
            let item_id = jv::to_string(run.get("item"));
            let Some(it) = self.tk.item(&item_id) else { continue };
            let item = json!({ "name": it.get("name"), "color": it.get("color"), "unit": it.get("unit") });
            let runv = json!({
                "item": item,
                "tpl": run.get("tpl").cloned().unwrap_or(Value::Null),
                "px": run.get("px").cloned().unwrap_or(Value::from(1)),
                "ft": ft.map_or(Value::Null, |f| json!(f)),
                "th": run.get("th").cloned().unwrap_or(Value::from(0.75)),
                "n": n,
            });
            let _ = self.learn_confirmed_run(&runv);
        }
    }

    /// `acceptLearned(ac, on)`: a learned symbol's search accepted — its marks (and its item when this takeoff has no
    /// count item of that name) in ONE undo step, the symbol counted used, the item active.
    pub fn learn_accept_learned(&mut self, ac: &AutoCount) -> bool {
        let Some(lf) = ac.learned.clone() else { return false };
        let on: Vec<&Match> = ac.adding().iter().filter_map(|&i| ac.matches.get(i)).collect();
        if on.is_empty() {
            return true;
        }
        let sym_name = lf.create.as_ref().and_then(|c| c.get("name")).map(|v| jv::to_string(Some(v)));
        let item_name = self.tk.item(&ac.item).and_then(|it| it.get("name")).map(|v| jv::to_string(Some(v)));
        let name = sym_name.or(item_name).unwrap_or_default();
        let in_area = self.cur_area.clone().filter(|a| self.tk.area(a).is_some());
        let list: Vec<Value> = on
            .iter()
            .map(|m| {
                let mut o = json!({ "sheet": m.sheet, "pts": [{ "x": m.center[0], "y": m.center[1] }] });
                if let (Some(a), Some(oo)) = (in_area.as_deref(), o.as_object_mut()) {
                    oo.insert("area".into(), Value::from(a));
                }
                o
            })
            .collect();
        let n = on.len();
        let label = tf("undo.ac", &[("n", F::N(n as f64)), ("item", F::S(name.clone()))]);
        let existing = self.tk.item(&ac.item).is_some();
        let out: Result<String, String> = if lf.create.is_some() && !existing {
            let mut create = Map::new();
            create.insert("name".into(), Value::from(name.as_str()));
            create.insert("type".into(), Value::from("count"));
            if let Some(c) = lf.create.as_ref() {
                for k in ["color", "unit"] {
                    if let Some(v) = c.get(k) {
                        create.insert(k.into(), v.clone());
                    }
                }
            }
            match self.tk.add_counted(None, Some(&create), &list, &label) {
                Ok(v) => Ok(jv::to_string(v.get("item"))),
                Err(e) => Err(e),
            }
        } else if existing {
            match self.tk.add_marks(&ac.item, &list, Some(&label), Some("count")) {
                Ok(_) => Ok(ac.item.clone()),
                Err(e) => Err(e),
            }
        } else {
            Err(t("err.item.none"))
        };
        let item_id = match out {
            Ok(id) => id,
            Err(e) => {
                self.message = e;
                return true;
            }
        };
        let at = now_at();
        if let Some(l) = self.tk.state.get_mut("learn") {
            learn::symbol_used(l, &lf.id, n as f64, &json!(ac.threshold), None, &at);
        }
        self.item = Some(item_id);
        self.message = tf("sx.su811.find.added", &[("n", F::N(n as f64)), ("item", F::S(name))]);
        true
    }

    /// `sheetShown(key)`'s candidates for the offer bar: the learned symbols this sheet has no count of (most accepted
    /// first, at most 3) and the repeats that fit on this sheet (at most 2).
    pub fn learn_offer_candidates(&self, sheet: &str) -> (Vec<Value>, Vec<Value>) {
        let l = self.learn_state();
        let item_name = |id: &str| self.tk.item(id).and_then(|it| it.get("name")).map(|v| jv::to_string(Some(v))).unwrap_or_default();
        let mut syms: Vec<Value> = jv::arr(l.get("symbols"))
            .map(|list| {
                list.iter()
                    .filter(|sy| {
                        let name = jv::to_string(sy.get("item").and_then(|i| i.get("name")));
                        !self.tk.marks().iter().any(|m| {
                            jv::str(m.get("sheet")) == Some(sheet)
                                && jv::str(m.get("kind")) == Some("count")
                                && same_name(&item_name(&jv::to_string(m.get("item"))), &name)
                        })
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        syms.sort_by(|a, b| {
            let fa = a.get("found").and_then(Value::as_f64).unwrap_or(0.0);
            let fb = b.get("found").and_then(Value::as_f64).unwrap_or(0.0);
            fb.partial_cmp(&fa).unwrap_or(std::cmp::Ordering::Equal)
        });
        syms.truncate(3);
        let target = self.sheet_target(sheet);
        let mut reps: Vec<Value> = Vec::new();
        for r in jv::arr(l.get("repeats")).map_or(&[][..], Vec::as_slice) {
            let c = pattern_clip(r);
            if c.get("ok") != Some(&Value::Bool(true)) {
                continue;
            }
            let clip = c.get("clip").cloned().unwrap_or(Value::Null);
            let plan = repeat_plan(&clip, std::slice::from_ref(&target), &self.tk.state);
            if jv::arr(plan.get("sheets")).is_some_and(|s| !s.is_empty()) {
                reps.push(r.clone());
            }
            if reps.len() >= 2 {
                break;
            }
        }
        (syms, reps)
    }

    /// `sheetShown(key)`'s bar on the TakeoffCraft panel: "Learned before:" with the symbols to find here and the
    /// patterns that repeat here, and "Not now". Shown once per sheet per session.
    pub fn learn_offer_bar(&mut self, ui: &mut egui::Ui, tok: &crate::theme::Tokens, sheet: &str) {
        if self.learn.offered.contains(sheet) || self.ac.is_some() || self.autocount_running() {
            return;
        }
        if !self.page_info.contains_key(sheet) && !self.sheet_order().iter().any(|k| k == sheet) {
            return;
        }
        if self.learn_count() <= 0.0 {
            return;
        }
        let (syms, reps) = self.learn_offer_candidates(sheet);
        if syms.is_empty() && reps.is_empty() {
            return;
        }
        ui.separator();
        let mut clicked: Option<(u8, String)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(t("sx.su811.bar.text")).small().color(tok.text_dim));
            for sy in &syms {
                let name = jv::to_string(sy.get("item").and_then(|i| i.get("name")));
                let label = tf("sx.su811.bar.find", &[("item", F::S(name))]);
                if ui.add(crate::shell::Btn::new(label)).clicked() {
                    clicked = Some((0, jv::to_string(sy.get("id"))));
                }
            }
            for r in &reps {
                let name = jv::to_string(r.get("name"));
                let label = tf("sx.su811.bar.repeat", &[("name", F::S(name))]);
                if ui.add(crate::shell::Btn::new(label)).clicked() {
                    clicked = Some((1, jv::to_string(r.get("id"))));
                }
            }
            if ui.add(crate::shell::Btn::new(t("sx.su811.bar.later"))).clicked() {
                clicked = Some((2, String::new()));
            }
        });
        if let Some((kind, id)) = clicked {
            self.learn.offered.insert(sheet.to_string());
            match kind {
                0 => self.learn.find_want = Some((id, false)),
                1 => self.learn_repeat_learned(&id, Some(&[sheet.to_string()])),
                _ => {}
            }
        }
    }

    /// The Learned dialog ("What it learned") and the ask dialog over it, as `learn-ui.js` `open`/`renderDialog`.
    pub fn learn_dialog(&mut self, ctx: &egui::Context, tok: &crate::theme::Tokens) {
        self.learn_ask_dialog(ctx, tok);
        if !self.learn.open {
            return;
        }
        let l = self.learn_state();
        let l_off = l.get("off") == Some(&Value::Bool(true));
        let mut st = std::mem::take(&mut self.learn);
        let mut open = st.open;
        let has_sheet = !self.cur_sheet.is_empty();
        let any_sheets = !self.sheet_order().is_empty();
        let ac_running = self.autocount_running();
        let items_n = jv::arr(self.tk.state.get("items")).map_or(0, Vec::len);
        let items_v = self.tk.state.get("items").cloned().unwrap_or_else(|| json!([]));
        let sel = self.sel_ids().len();
        let learned = learned_count(&l);
        let mut acts: Vec<LearnAct> = Vec::new();
        let ranked = self.learn_ranked(&st.asm_q);
        crate::shell::Dialog::new(t("sx.su811.h")).collapsible(false).resizable(true).open(&mut open).show(ctx, |ui| {
            ui.set_max_width(680.0);
            ui.label(egui::RichText::new(t("sx.su811.lead")).small().color(tok.text_dim));
            ui.horizontal(|ui| {
                if ui.add(crate::shell::Btn::new(t("sx.su811.last"))).clicked() {
                    acts.push(LearnAct::SameLast);
                }
                let mut on = !l_off;
                if ui.checkbox(&mut on, t("sx.su811.on")).changed() {
                    acts.push(LearnAct::Toggle(on));
                }
            });
            if l_off {
                ui.label(egui::RichText::new(t("sx.su811.off.note")).small().color(tok.text_dim));
            }
            // ---- symbols
            section_head(ui, tok, t("sx.su811.sym.h"), t("sx.su811.sym.intro"));
            let syms = jv::arr(l.get("symbols")).cloned().unwrap_or_default();
            if syms.is_empty() {
                empty_line(ui, tok, t("sx.su811.sym.empty"));
            } else {
                for s in &syms {
                    let id = jv::to_string(s.get("id"));
                    let name = jv::to_string(s.get("item").and_then(|i| i.get("name")));
                    let found = s.get("found").and_then(Value::as_f64).unwrap_or(0.0);
                    let th = s.get("th").and_then(Value::as_f64).unwrap_or(0.75);
                    let last = day(jv::str(s.get("last")).unwrap_or(""));
                    let sub = tf("sx.su811.sym.sub", &[("n", F::N(found)), ("th", F::N((th * 100.0).round())), ("day", F::S(last))]);
                    ui.horizontal(|ui| {
                        let raw = learn::unpack_template(s.get("tpl").unwrap_or(&Value::Null));
                        if raw.is_object() {
                            crate::takeofftools::ca_thumb(ui, tok, &raw);
                        }
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&name).strong());
                            ui.label(egui::RichText::new(sub).small().color(tok.text_dim));
                        });
                        if ui.add_enabled(has_sheet && !ac_running, crate::shell::Btn::new(t("sx.su811.sym.here"))).clicked() {
                            acts.push(LearnAct::Find(id.clone(), false));
                        }
                        if ui.add_enabled(any_sheets && !ac_running, crate::shell::Btn::new(t("sx.su811.sym.all"))).clicked() {
                            acts.push(LearnAct::Find(id.clone(), true));
                        }
                        if delete_btn(ui, &name) {
                            acts.push(LearnAct::Forget("symbols", id.clone(), name.clone()));
                        }
                    });
                }
            }
            // ---- condition sets
            section_head(ui, tok, t("sx.su811.set.h"), t("sx.su811.set.intro"));
            ui.horizontal(|ui| {
                if ui.add_enabled(items_n > 0 && !l_off, crate::shell::Btn::new(t("sx.su811.set.save"))).clicked() {
                    acts.push(LearnAct::SaveSetAsk);
                }
            });
            let sets = jv::arr(l.get("sets")).cloned().unwrap_or_default();
            if sets.is_empty() {
                empty_line(ui, tok, t("sx.su811.set.empty"));
            } else {
                for s in &sets {
                    let id = jv::to_string(s.get("id"));
                    let name = jv::to_string(s.get("name"));
                    let p = set_plan(s, &items_v);
                    let add = jv::arr(p.get("add")).map_or(0, Vec::len);
                    let n_items = jv::arr(s.get("items")).map_or(0, Vec::len);
                    let at = day(jv::str(s.get("at")).unwrap_or(""));
                    let sub = tf("sx.su811.set.sub", &[("n", F::N(n_items as f64)), ("missing", F::N(add as f64)), ("day", F::S(at))]);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&name).strong());
                            ui.label(egui::RichText::new(sub).small().color(tok.text_dim));
                        });
                        let label = tf("sx.su811.set.add", &[("n", F::N(add as f64))]);
                        if ui.add_enabled(add > 0, crate::shell::Btn::new(label)).clicked() {
                            acts.push(LearnAct::ApplySet(id.clone()));
                        }
                        if delete_btn(ui, &name) {
                            acts.push(LearnAct::Forget("sets", id.clone(), name.clone()));
                        }
                    });
                }
            }
            // ---- assemblies
            section_head(ui, tok, t("sx.su811.asm.h"), t("sx.su811.asm.intro"));
            if jv::arr(l.get("asm")).is_some_and(|a| !a.is_empty()) {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut st.asm_q).hint_text(t("sx.su811.asm.q")).desired_width(180.0));
                });
            }
            let any_asm = jv::arr(l.get("asm")).is_some_and(|a| !a.is_empty());
            if ranked.is_empty() {
                empty_line(ui, tok, if any_asm { t("sx.su811.asm.allhere") } else { t("sx.su811.asm.empty") });
            } else {
                for a in &ranked {
                    let name = jv::to_string(a.get("name"));
                    let ty = jv::to_string(a.get("type"));
                    let uses = a.get("uses").and_then(Value::as_f64).unwrap_or(0.0);
                    let parts = a.get("item").and_then(|i| i.get("components")).and_then(Value::as_array).map_or(0, Vec::len);
                    let sub =
                        tf("sx.su811.asm.sub", &[("type", F::S(type_label(&ty))), ("uses", F::N(uses)), ("parts", F::N(parts as f64))]);
                    let id = asm_id(a);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&name).strong());
                            ui.label(egui::RichText::new(sub).small().color(tok.text_dim));
                        });
                        if ui.add(crate::shell::Btn::new(t("sx.su811.asm.add"))).clicked() {
                            acts.push(LearnAct::ApplyAsm(a.clone()));
                        }
                        if delete_btn(ui, &name) {
                            acts.push(LearnAct::Forget("asm", id.clone(), name.clone()));
                        }
                    });
                }
            }
            // ---- repeats
            section_head(ui, tok, t("sx.su811.rep.h2"), t("sx.su811.rep.intro"));
            let sel_label = if sel > 0 { tf("sx.su811.rep.sel", &[("n", F::N(sel as f64))]) } else { t("sx.su811.rep.sel.none") };
            ui.horizontal(|ui| {
                if ui.add_enabled(sel > 0 && !l_off, crate::shell::Btn::new(sel_label)).clicked() {
                    acts.push(LearnAct::RepeatSelected);
                }
            });
            let reps = jv::arr(l.get("repeats")).cloned().unwrap_or_default();
            if reps.is_empty() {
                empty_line(ui, tok, t("sx.su811.rep.empty"));
            } else {
                for r in &reps {
                    let id = jv::to_string(r.get("id"));
                    let name = jv::to_string(r.get("name"));
                    let marks = r.get("clip").and_then(|c| c.get("marks")).and_then(Value::as_array).map_or(0, Vec::len);
                    let uses = r.get("uses").and_then(Value::as_f64).unwrap_or(0.0);
                    let sub = tf("sx.su811.rep.sub", &[("n", F::N(marks as f64)), ("uses", F::N(uses))]);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&name).strong());
                            ui.label(egui::RichText::new(sub).small().color(tok.text_dim));
                        });
                        if ui.add_enabled(any_sheets, crate::shell::Btn::new(t("sx.su811.rep.every"))).clicked() {
                            acts.push(LearnAct::RepeatAll(id.clone()));
                        }
                        if delete_btn(ui, &name) {
                            acts.push(LearnAct::Forget("repeats", id.clone(), name.clone()));
                        }
                    });
                }
            }
            crate::shell::foot(ui, |ui| {
                if ui.add_enabled(learned > 0.0, crate::shell::Btn::new(t("sx.su811.clear"))).clicked() {
                    acts.push(LearnAct::ClearAsk);
                }
                if ui.add(crate::shell::Btn::primary(t("btn.close"))).clicked() {
                    acts.push(LearnAct::Close);
                }
            });
        });
        st.open = open;
        self.learn = st;
        for a in acts {
            match a {
                LearnAct::Toggle(on) => self.learn_toggle(on),
                LearnAct::Find(id, all) => self.learn.find_want = Some((id, all)),
                LearnAct::Forget(kind, id, name) => self.learn_forget(kind, &id, &name),
                LearnAct::ApplySet(id) => self.learn_apply_set(&id),
                LearnAct::SaveSetAsk => {
                    let default = self.tk.state.get("name").map(|v| jv::to_string(Some(v))).unwrap_or_default();
                    self.learn.ask = Some(LearnAsk::SaveSet { name: default, error: String::new() });
                }
                LearnAct::ApplyAsm(a) => self.learn_apply_asm(&a),
                LearnAct::RepeatAll(id) => self.learn_repeat_learned(&id, None),
                LearnAct::RepeatSelected => self.learn_repeat_selected(),
                LearnAct::SameLast => self.learn.want_pick = true,
                LearnAct::ClearAsk => self.learn.ask = Some(LearnAsk::ClearAll),
                LearnAct::Close => self.learn.open = false,
            }
        }
    }

    /// The small ask dialog over the Learned dialog (`ask` in learn-ui.js): the name fields, "Same as last job"'s two
    /// checkboxes and the Clear all confirmation.
    fn learn_ask_dialog(&mut self, ctx: &egui::Context, tok: &crate::theme::Tokens) {
        let Some(mut ask) = self.learn.ask.take() else { return };
        let items_n = jv::arr(self.tk.state.get("items")).map_or(0, Vec::len);
        // what the dialog decided (applied after it closes so the ask's data can still be read)
        let mut save_set: Option<String> = None;
        let mut repeat_ok = false;
        let mut last_ok: Option<(bool, bool)> = None;
        let mut clear_ok = false;
        let mut cancelled = false;
        let mut keep = true;
        match &mut ask {
            LearnAsk::SaveSet { name, error } => {
                let text = tf("sx.su811.set.save.text", &[("n", F::N(items_n as f64))]);
                crate::shell::Dialog::new(t("sx.su811.set.save.h")).collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.set_max_width(520.0);
                    ui.label(egui::RichText::new(text).small().color(tok.text_dim));
                    ui.label(t("sx.su811.set.name"));
                    ui.add(crate::shell::field(name).desired_width(320.0).char_limit(200));
                    if !error.is_empty() {
                        ui.label(egui::RichText::new(error.as_str()).small().color(tok.text_dim));
                    }
                    crate::shell::foot(ui, |ui| {
                        if ui.add(crate::shell::Btn::new(t("btn.cancel"))).clicked() {
                            cancelled = true;
                            keep = false;
                        }
                        if ui.add(crate::shell::Btn::primary(t("sx.su811.set.save.go"))).clicked() {
                            let n = cc_m3d::js::trim(name).to_string();
                            if n.is_empty() {
                                *error = t("sx.su811.name.empty");
                            } else {
                                save_set = Some(n);
                                keep = false;
                            }
                        }
                    });
                });
            }
            LearnAsk::Repeat { name, clip, plan, skipped, error, .. } => {
                let sheets = jv::arr(plan.get("sheets")).map_or(0, Vec::len);
                let marks = clip.get("marks").and_then(Value::as_array).map_or(0, Vec::len);
                let mut text = if sheets > 0 {
                    tf("sx.su811.rep.text", &[("n", F::N(marks as f64)), ("pages", F::N(sheets as f64))])
                } else {
                    t("sx.su811.rep.nopages")
                };
                if !skipped.is_empty() {
                    text = format!("{text} {skipped}");
                }
                let go = if sheets > 0 { tf("sx.su811.rep.go", &[("pages", F::N(sheets as f64))]) } else { t("sx.su811.rep.keep") };
                crate::shell::Dialog::new(t("sx.su811.rep.h")).collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.set_max_width(520.0);
                    ui.label(egui::RichText::new(text).small().color(tok.text_dim));
                    ui.label(t("sx.su811.rep.name"));
                    ui.add(crate::shell::field(name).desired_width(320.0).char_limit(200));
                    if !error.is_empty() {
                        ui.label(egui::RichText::new(error.as_str()).small().color(tok.text_dim));
                    }
                    crate::shell::foot(ui, |ui| {
                        if ui.add(crate::shell::Btn::new(t("btn.cancel"))).clicked() {
                            cancelled = true;
                            keep = false;
                        }
                        if ui.add(crate::shell::Btn::primary(go.clone())).clicked() {
                            if cc_m3d::js::trim(name).is_empty() {
                                *error = t("sx.su811.name.empty");
                            } else {
                                repeat_ok = true;
                                keep = false;
                            }
                        }
                    });
                });
            }
            LearnAsk::LastJob { file, job, plan, other_items, other_learn, items, learn } => {
                let _ = other_items;
                let text = tf("sx.su811.last.text", &[("job", F::S(job.clone())), ("file", F::S(file.clone()))]);
                let add_n = jv::arr(plan.get("add")).map_or(0, Vec::len);
                let have_n = jv::arr(plan.get("have")).map_or(0, Vec::len);
                let items_label = if add_n > 0 {
                    tf("sx.su811.last.items", &[("n", F::N(add_n as f64)), ("have", F::N(have_n as f64))])
                } else {
                    t("sx.su811.last.items.none")
                };
                let lc = learned_count(other_learn);
                let learned_label = if lc > 0.0 {
                    let n_of = |k: &str| jv::arr(other_learn.get(k)).map_or(0, Vec::len) as f64;
                    tf(
                        "sx.su811.last.learned",
                        &[
                            ("symbols", F::N(n_of("symbols"))),
                            ("sets", F::N(n_of("sets"))),
                            ("asm", F::N(n_of("asm"))),
                            ("repeats", F::N(n_of("repeats"))),
                        ],
                    )
                } else {
                    t("sx.su811.last.learned.none")
                };
                crate::shell::Dialog::new(t("sx.su811.last.h")).collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.set_max_width(560.0);
                    ui.label(egui::RichText::new(text).small().color(tok.text_dim));
                    ui.add_enabled(add_n > 0, egui::Checkbox::new(items, items_label));
                    ui.add_enabled(lc > 0.0, egui::Checkbox::new(learn, learned_label));
                    crate::shell::foot(ui, |ui| {
                        if ui.add(crate::shell::Btn::new(t("btn.cancel"))).clicked() {
                            cancelled = true;
                            keep = false;
                        }
                        if ui.add(crate::shell::Btn::primary(t("sx.su811.last.go"))).clicked() {
                            if *items || *learn {
                                last_ok = Some((*items, *learn));
                            }
                            keep = false;
                        }
                    });
                });
            }
            LearnAsk::ClearAll => {
                let n = self.learn_count();
                let text = tf("sx.su811.clear.text", &[("n", F::N(n))]);
                crate::shell::Dialog::new(t("sx.su811.clear.h")).collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.set_max_width(520.0);
                    ui.label(egui::RichText::new(text).small().color(tok.text_dim));
                    crate::shell::foot(ui, |ui| {
                        if ui.add(crate::shell::Btn::new(t("btn.cancel"))).clicked() {
                            cancelled = true;
                            keep = false;
                        }
                        if ui.add(crate::shell::Btn::primary(t("sx.su811.clear.go"))).clicked() {
                            clear_ok = true;
                            keep = false;
                        }
                    });
                });
            }
        }
        let _ = cancelled;
        if let Some(n) = save_set {
            self.learn_save_set(&n);
        }
        if repeat_ok && let LearnAsk::Repeat { name, wire, clip, plan, .. } = &ask {
            self.learn_repeat_apply(name, wire, clip, plan);
        }
        if let Some((items_on, learn_on)) = last_ok
            && let LearnAsk::LastJob { job, plan, other_items, other_learn, .. } = &ask
        {
            self.learn_last_job_apply(items_on, learn_on, job, plan, other_items, other_learn);
        }
        if clear_ok {
            self.learn_clear_all();
        }
        if keep {
            self.learn.ask = Some(ask);
        }
    }
}

/// What the Learned dialog's widgets asked for (applied once the dialog's borrow ends).
enum LearnAct {
    Toggle(bool),
    Find(String, bool),
    Forget(&'static str, String, String),
    ApplySet(String),
    SaveSetAsk,
    ApplyAsm(Value),
    RepeatAll(String),
    RepeatSelected,
    SameLast,
    ClearAsk,
    Close,
}

fn section_head(ui: &mut egui::Ui, tok: &crate::theme::Tokens, title: String, intro: String) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new(title).strong().family(crate::theme::bold_family()));
    ui.label(egui::RichText::new(intro).small().color(tok.text_dim));
}

fn empty_line(ui: &mut egui::Ui, tok: &crate::theme::Tokens, text: String) {
    ui.label(egui::RichText::new(text).small().color(tok.text_dim));
}

/// The row's delete button: `sx.su811.del` as its hover text.
fn delete_btn(ui: &mut egui::Ui, name: &str) -> bool {
    let tip = tf("sx.su811.del", &[("name", F::S(name.into()))]);
    ui.add(crate::shell::Btn::new("✕")).on_hover_text(tip).clicked()
}

/// The `AutoCount` of a learned symbol's search from the page side's `find_run` result.
pub fn find_ac(sym: &Value, item: Option<&str>, all: bool, out: &Value) -> AutoCount {
    let tpl_v = learn::unpack_template(sym.get("tpl").unwrap_or(&Value::Null));
    let mut ac = AutoCount {
        item: item.unwrap_or("").into(),
        sheet: String::new(),
        threshold: sym.get("th").and_then(Value::as_f64).unwrap_or(0.75),
        matches: Vec::new(),
        skipped: out.get("skipped").and_then(Value::as_u64).unwrap_or(0) as usize,
        ms: out.get("ms").and_then(Value::as_f64).unwrap_or(0.0),
        tpl: tpl_v,
        px: sym.get("px").and_then(Value::as_f64).unwrap_or(1.0),
        all,
        learned: Some(LearnedFind {
            id: jv::to_string(sym.get("id")),
            create: if item.is_some() { None } else { sym.get("item").cloned() },
        }),
    };
    for m in jv::arr(out.get("matches")).map_or(&[][..], Vec::as_slice) {
        // the page side keeps a corner as `[x, y]` (`find_run`'s `corners`)
        let corners: Vec<[f64; 2]> = jv::arr(m.get("corners"))
            .map(|l| {
                l.iter()
                    .filter_map(|c| {
                        let a = c.as_array()?;
                        Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
                    })
                    .collect()
            })
            .unwrap_or_default();
        if corners.len() != 4 {
            continue;
        }
        let bx = jv::arr(m.get("bx")).map(|l| l.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect::<Vec<_>>()).unwrap_or_default();
        if bx.len() != 4 {
            continue;
        }
        let center = m.get("center").and_then(Value::as_array).filter(|c| c.len() == 2);
        let Some(center) = center else { continue };
        let dup = m.get("dup") == Some(&Value::Bool(true));
        if ac.sheet.is_empty() {
            ac.sheet = jv::to_string(m.get("sheet"));
        }
        ac.matches.push(Match {
            score: m.get("score").and_then(Value::as_f64).unwrap_or(0.0),
            sheet: jv::to_string(m.get("sheet")),
            bx: [bx[0], bx[1], bx[2], bx[3]],
            center: [center[0].as_f64().unwrap_or(0.0), center[1].as_f64().unwrap_or(0.0)],
            corners: [corners[0], corners[1], corners[2], corners[3]],
            dup,
            rejected: dup,
        });
    }
    ac
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::takeofftools::TakeoffMode;
    use cc_takeoff::learn::{empty_learn, learn_symbol, save_set, write_learn};

    fn raw_tpl() -> Value {
        json!({"w": 4, "h": 4, "data": [
            0.0, 1.0, 1.0, 0.0,
            1.0, 0.0, 0.0, 1.0,
            1.0, 0.0, 0.0, 1.0,
            0.0, 1.0, 1.0, 0.0
        ]})
    }

    fn set_state(m: &mut TakeoffMode, k: &str, v: Value) {
        if let Some(o) = m.tk.state.as_object_mut() {
            o.insert(k.to_string(), v);
        }
    }

    fn set_learn(m: &mut TakeoffMode, l: Value) {
        set_state(m, "learn", l);
    }

    /// A learn section with one learned symbol; → (learn, its id).
    fn one_symbol(name: &str, color: &str, unit: &str, n: f64, th: f64) -> (Value, String) {
        let mut l = empty_learn();
        let mut rnd = || 0.25;
        let run = json!({
            "item": { "name": name, "color": color, "unit": unit },
            "tpl": raw_tpl(), "px": 1.0, "ft": null, "th": th, "n": n,
        });
        let out = learn_symbol(&mut l, &run, "2026-12-05T00:00:00.000Z", &mut rnd);
        (l, jv::to_string(out.get("id")))
    }

    fn match_at(sheet: &str, x: f64, y: f64, dup: bool) -> Match {
        let corners = [[x - 5.0, y - 5.0], [x + 5.0, y - 5.0], [x + 5.0, y + 5.0], [x - 5.0, y + 5.0]];
        Match { score: 0.9, sheet: sheet.into(), bx: [x - 5.0, y - 5.0, 10.0, 10.0], center: [x, y], corners, dup, rejected: dup }
    }

    fn learned_ac(sym_id: &str, create: Option<Value>, item: &str, th: f64, matches: Vec<Match>) -> AutoCount {
        AutoCount {
            item: item.into(),
            sheet: String::new(),
            threshold: th,
            matches,
            skipped: 0,
            ms: 0.0,
            tpl: raw_tpl(),
            px: 1.0,
            all: false,
            learned: Some(LearnedFind { id: sym_id.into(), create }),
        }
    }

    fn count_item(name: &str, color: &str, unit: &str) -> Value {
        json!({"id": "i1", "name": name, "type": "count", "color": color, "unit": unit})
    }

    fn sym_of(learn: &Value, id: &str) -> Value {
        jv::arr(learn.get("symbols")).and_then(|s| s.iter().find(|x| jv::str(x.get("id")) == Some(id)).cloned()).unwrap_or(Value::Null)
    }

    #[test]
    fn accept_learned_adds_the_marks_and_makes_the_item_once_and_counts_the_symbol_used() {
        let (l, sid) = one_symbol("Door", "#123456", "EA", 2.0, 0.75);
        let m = {
            let mut m = TakeoffMode::new("h");
            set_learn(&mut m, l);
            m
        };
        let sym_item = sym_of(&m.learn_state(), &sid).get("item").cloned().unwrap_or(Value::Null);
        let ac = learned_ac(
            &sid,
            Some(sym_item),
            "",
            0.75,
            vec![match_at("h:0", 10.0, 10.0, false), match_at("h:1", 50.0, 20.0, false), match_at("h:1", 30.0, 60.0, true)],
        );
        let mut m = m;
        assert!(m.learn_accept_learned(&ac));
        let mk: Vec<Value> = m.tk.marks().to_vec();
        assert_eq!(mk.len(), 2, "the rejected spot is not added: {mk:?}");
        assert_eq!(mk.first().and_then(|x| jv::str(x.get("sheet"))), Some("h:0"));
        assert_eq!(mk.get(1).and_then(|x| jv::str(x.get("sheet"))), Some("h:1"));
        let items: Vec<Value> = m.tk.items().to_vec();
        assert_eq!(items.len(), 1);
        let it = items.first().cloned().unwrap_or(Value::Null);
        assert_eq!(jv::str(it.get("name")), Some("Door"));
        assert_eq!(jv::str(it.get("type")), Some("count"));
        assert_eq!(jv::str(it.get("color")), Some("#123456"));
        assert_eq!(jv::str(it.get("unit")), Some("EA"));
        let item_id = jv::to_string(it.get("id"));
        assert_eq!(m.item.as_deref(), Some(item_id.as_str()));
        assert_eq!(m.message, tf("sx.su811.find.added", &[("n", F::N(2.0)), ("item", F::S("Door".into()))]));
        let sym = sym_of(&m.learn_state(), &sid);
        assert_eq!(sym.get("found").and_then(Value::as_f64), Some(4.0), "the symbol counts the accepted marks ({sym})");
        assert_eq!(sym.get("runs").and_then(Value::as_f64), Some(2.0));
        // ONE undo step: the marks and the item go back. The JS undo restores the state snapshot taken before the Add,
        // so the symbol-used count made after the step goes back with it too (the JS does the same).
        assert_eq!(m.tk.undo().as_deref(), Some("Auto count: 2 Door"));
        assert!(m.tk.marks().is_empty());
        assert!(m.tk.items().is_empty());
        assert_eq!(sym_of(&m.learn_state(), &sid).get("found").and_then(Value::as_f64), Some(2.0));

        // an existing count item of the symbol's name takes the marks (no second item)
        let mut m2 = TakeoffMode::new("h");
        set_learn(&mut m2, one_symbol("Door", "#123456", "EA", 1.0, 0.75).0);
        set_state(&mut m2, "items", json!([count_item("Door", "#123456", "EA")]));
        let ac2 = learned_ac(&sid, None, "i1", 0.8, vec![match_at("h:0", 10.0, 10.0, false)]);
        assert!(m2.learn_accept_learned(&ac2));
        assert_eq!(m2.tk.items().len(), 1, "the existing item is reused");
        assert_eq!(m2.tk.marks().len(), 1);
        assert_eq!(m2.tk.marks().first().and_then(|x| jv::str(x.get("item"))), Some("i1"));
        assert_eq!(m2.item.as_deref(), Some("i1"));
        assert_eq!(m2.message, tf("sx.su811.find.added", &[("n", F::N(1.0)), ("item", F::S("Door".into()))]));
    }

    #[test]
    fn confirmed_learns_a_new_symbol_merges_the_same_one_and_ignores_learning_off() {
        let mut m = TakeoffMode::new("h");
        set_state(&mut m, "items", json!([count_item("Outlets", "#1F77B4", "EA")]));
        set_state(&mut m, "sheets", json!({}));
        let ac = AutoCount {
            item: "i1".into(),
            sheet: "h:0".into(),
            threshold: 0.8,
            matches: vec![],
            skipped: 0,
            ms: 0.0,
            tpl: raw_tpl(),
            px: 1.5,
            all: false,
            learned: None,
        };
        m.learn_confirmed(&ac, 3);
        let syms = jv::arr(m.learn_state().get("symbols")).cloned().unwrap_or_default();
        assert_eq!(syms.len(), 1);
        let s = syms.first().cloned().unwrap_or(Value::Null);
        assert_eq!(s.get("found").and_then(Value::as_f64), Some(3.0));
        assert_eq!(s.get("th").and_then(Value::as_f64), Some(0.8));
        assert_eq!(s.get("px").and_then(Value::as_f64), Some(1.5));
        assert_eq!(s.get("item").and_then(|i| jv::str(i.get("name"))), Some("Outlets"));
        assert!(m.message.contains("Learned the symbol for Outlets"), "{}", m.message);
        assert!(!m.tk.dirty(), "learning the symbol is not an undo step (no change was made)");
        // the same template again merges (counted toward the symbol it knows)
        m.learn_confirmed(&ac, 2);
        let syms = jv::arr(m.learn_state().get("symbols")).cloned().unwrap_or_default();
        assert_eq!(syms.len(), 1, "the same template merged: {syms:?}");
        assert_eq!(syms.first().and_then(|x| x.get("found")).and_then(Value::as_f64), Some(5.0));
        assert!(m.message.contains("Counted toward the symbol it already knows for Outlets"), "{}", m.message);
        // a template that is not that symbol is a new one
        let other = json!({"w": 4, "h": 4, "data": [1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0]});
        let ac2 = AutoCount { tpl: other, ..ac.clone() };
        m.learn_confirmed(&ac2, 1);
        assert_eq!(jv::arr(m.learn_state().get("symbols")).map_or(0, Vec::len), 2);
        // learning off: nothing new is learned
        m.learn_toggle(false);
        assert_eq!(m.learn_state().get("off"), Some(&Value::Bool(true)));
        m.learn_confirmed(&ac, 4);
        assert_eq!(jv::arr(m.learn_state().get("symbols")).map_or(0, Vec::len), 2, "learning is off");
        m.learn_toggle(true);
        assert!(m.learn_state().get("off").is_none());
    }

    #[test]
    fn countall_add_teaches_each_accepted_group() {
        let mut m = TakeoffMode::new("h");
        let mut window_item = count_item("Window", "#654321", "EA");
        window_item["id"] = json!("i2");
        set_state(&mut m, "items", json!([count_item("Door", "#123456", "EA"), window_item]));
        set_state(&mut m, "learn", empty_learn());
        let other_tpl = json!({"w": 4, "h": 4, "data": [1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0]});
        let runs = json!([
            {"tpl": raw_tpl(), "px": 1.5, "n": 2, "item": "i1", "th": 0.8},
            {"tpl": raw_tpl(), "px": 1.5, "n": 1, "item": "i1", "th": 0.75},
            {"tpl": other_tpl, "px": 2.0, "n": 1, "item": "i2", "th": 0.75},
            {"tpl": raw_tpl(), "px": 1.5, "n": 0, "item": "i1", "th": 0.75},
        ]);
        m.learn_from_countall(&runs, Some(2.5));
        let syms = jv::arr(m.learn_state().get("symbols")).cloned().unwrap_or_default();
        assert_eq!(syms.len(), 2, "Door (merged) and Window; the empty group teaches nothing: {syms:?}");
        let door = syms.iter().find(|s| s.get("item").and_then(|i| jv::str(i.get("name"))) == Some("Door")).cloned().unwrap_or(Value::Null);
        assert_eq!(door.get("found").and_then(Value::as_f64), Some(3.0), "the two groups for Door merged: {door}");
        assert_eq!(door.get("px").and_then(Value::as_f64), Some(1.5));
        assert_eq!(door.get("ft").and_then(Value::as_f64), Some(2.5));
        let window =
            syms.iter().find(|s| s.get("item").and_then(|i| jv::str(i.get("name"))) == Some("Window")).cloned().unwrap_or(Value::Null);
        assert_eq!(window.get("found").and_then(Value::as_f64), Some(1.0));
        assert_eq!(window.get("px").and_then(Value::as_f64), Some(2.0));
        assert!(m.message.contains("Learned the symbol for Door"), "{}", m.message);
        assert!(m.message.contains("Learned the symbol for Window"), "the other item's template says so too: {}", m.message);
    }

    #[test]
    fn condition_sets_save_and_add_in_one_step() {
        let mut m = TakeoffMode::new("h");
        set_state(
            &mut m,
            "items",
            json!([
                {"id": "i1", "name": "Door", "type": "count", "color": "#123456", "unit": "EA"},
                {"id": "i2", "name": "Wall", "type": "linear", "color": "#654321", "unit": "LF", "heightFt": 9.0},
            ]),
        );
        m.learn_save_set("Base");
        let sets = jv::arr(m.learn_state().get("sets")).cloned().unwrap_or_default();
        assert_eq!(sets.len(), 1);
        let s = sets.first().cloned().unwrap_or(Value::Null);
        assert_eq!(jv::str(s.get("name")), Some("Base"));
        assert_eq!(jv::arr(s.get("items")).map_or(0, Vec::len), 2);
        assert_eq!(m.message, tf("sx.su811.set.saved", &[("name", F::S("Base".into())), ("n", F::N(2.0))]));
        // a set with the same name is replaced
        m.learn_save_set("Base");
        assert_eq!(jv::arr(m.learn_state().get("sets")).map_or(0, Vec::len), 1);
        let set_id = jv::to_string(s.get("id"));
        // empty this takeoff's conditions; adding the set puts them back and the first is active
        let _ = m.tk.remove_item("i1");
        let _ = m.tk.remove_item("i2");
        assert!(m.tk.items().is_empty());
        m.learn_apply_set(&set_id);
        assert_eq!(m.tk.items().len(), 2);
        assert_eq!(m.message, tf("sx.su811.set.done", &[("n", F::N(2.0)), ("name", F::S("Base".into()))]));
        let first = m.tk.items().first().cloned().unwrap_or(Value::Null);
        assert_eq!(m.item.as_deref(), jv::str(first.get("id")));
        assert_eq!(m.tk.undo().as_deref(), Some("Add the set Base"));
        assert!(m.tk.items().is_empty());
        assert_eq!(jv::arr(m.learn_state().get("sets")).map_or(0, Vec::len), 1, "the set stays after undoing the add");
    }

    #[test]
    fn an_assembly_is_suggested_and_added_once() {
        let mut m = TakeoffMode::new("h");
        set_state(&mut m, "learn", empty_learn());
        let other = json!({"asm": [{
            "name": "Door with frame", "type": "count", "uses": 3.0, "jobs": [], "last": "2026-12-05T00:00:00.000Z",
            "item": {
                "name": "Door with frame", "type": "count", "color": "#123456", "unit": "EA",
                "heightFt": 0.0, "waste": 0.0, "mat": 0.0, "lab": 0.0,
                "components": [{"id": "c1", "name": "Frame", "unit": "EA", "formula": "", "waste": 0.0, "mat": 0.0, "lab": 0.0}],
            },
        }]});
        if let Some(l) = m.tk.state.get_mut("learn") {
            let merged = learn::merge_learn(l, &other);
            assert_eq!(merged.get("asm").and_then(Value::as_f64), Some(1.0));
        }
        let ranked = m.learn_ranked("");
        assert_eq!(ranked.len(), 1, "the assembly is suggested: {ranked:?}");
        let a = ranked.first().cloned().unwrap_or(Value::Null);
        assert_eq!(jv::str(a.get("name")), Some("Door with frame"));
        m.learn_apply_asm(&a);
        assert_eq!(m.tk.items().len(), 1);
        let it = m.tk.items().first().cloned().unwrap_or(Value::Null);
        assert_eq!(jv::str(it.get("name")), Some("Door with frame"));
        assert_eq!(jv::arr(it.get("components")).map_or(0, Vec::len), 1, "its parts come with it");
        let id = jv::to_string(it.get("id"));
        assert_eq!(m.item.as_deref(), Some(id.as_str()));
        assert_eq!(m.message, tf("sx.su811.asm.done", &[("name", F::S("Door with frame".into()))]));
        assert!(m.learn_ranked("").is_empty(), "a takeoff that has it is not offered it again");
        assert_eq!(m.tk.undo().as_deref(), Some("Add the assembly Door with frame"));
        assert!(m.tk.items().is_empty());
    }

    #[test]
    fn same_as_last_job_brings_conditions_and_what_it_learned_in_one_step() {
        let (l_other, _) = one_symbol("Door", "#123456", "EA", 2.0, 0.75);
        let other_items = json!([
            {"id": "i1", "name": "Door", "type": "count", "color": "#123456", "unit": "EA"},
            {"id": "i2", "name": "Wall", "type": "linear", "color": "#654321", "unit": "LF"},
        ]);
        let other_state = json!({"name": "Job 2", "files": [], "sheets": {}, "items": other_items, "marks": []});
        let learn_json = write_learn(&l_other, &other_state, "2026-12-06T00:00:00.000Z");
        let project = json!({
            "format": "takeoffcraft-project", "version": 1, "name": "Job 2",
            "files": [], "sheets": {}, "items": other_items, "marks": [],
            "learn": learn_json,
        });
        let bytes = serde_json::to_vec(&project).unwrap_or_default();
        let mut m = TakeoffMode::new("h");
        m.learn_offer_candidates("x"); // nothing; just to keep the borrow clear
        if let Ok(()) = m.takeoff_learn_project("job2.takeoff.json", &bytes) {
            let ask = m.learn.ask.clone();
            let Some(LearnAsk::LastJob { job, plan, other_items, other_learn, items, learn: learn_on, .. }) = ask else {
                panic!("the ask is Same as last job");
            };
            assert_eq!(job, "Job 2");
            assert_eq!(jv::arr(plan.get("add")).map_or(0, Vec::len), 2, "both conditions are new here: {plan}");
            assert!(items && learn_on, "both boxes start ticked");
            assert_eq!(learned_count(&other_learn), 1.0, "the other takeoff learned one symbol");
            m.learn_last_job_apply(items, learn_on, &job, &plan, &other_items, &other_learn);
            assert_eq!(m.tk.items().len(), 2);
            let l = m.learn_state();
            assert_eq!(jv::arr(l.get("symbols")).map_or(0, Vec::len), 1, "its learned symbol came over");
            let sets = jv::arr(l.get("sets")).cloned().unwrap_or_default();
            assert_eq!(sets.len(), 1, "its conditions are kept as a set");
            assert_eq!(jv::str(sets.first().and_then(|s| s.get("name"))), Some("Conditions of Job 2"));
            assert_eq!(jv::arr(sets.first().and_then(|s| s.get("items"))).map_or(0, Vec::len), 2);
            assert!(m.message.contains("From \"Job 2\": conditions added: 2"), "{}", m.message);
            assert!(m.message.contains("Learned: symbols 1, assemblies 0, patterns 0"), "{}", m.message);
            assert_eq!(m.tk.undo().as_deref(), Some("Same as Job 2"));
            assert!(m.tk.items().is_empty());
            let l = m.learn_state();
            assert_eq!(jv::arr(l.get("symbols")).map_or(0, Vec::len), 0, "undo takes the learned symbols back too");
            assert_eq!(jv::arr(l.get("sets")).map_or(0, Vec::len), 0);
        } else {
            panic!("the project read");
        }
        // a file that is not JSON is refused in the message line
        let mut m = TakeoffMode::new("h");
        let _ = m.takeoff_learn_project("bad.json", b"not json");
        assert_eq!(m.message, tf("open.notjson", &[("file", F::S("bad.json".into()))]));
        assert!(m.learn.ask.is_none());
    }

    fn two_sheet_mode() -> (TakeoffMode, String, String) {
        let mut m = TakeoffMode::new("h");
        let hash = "a".repeat(64);
        let k0 = format!("{hash}:0");
        let k1 = format!("{hash}:1");
        set_state(&mut m, "files", json!([{ "hash": hash, "name": "a.pdf", "size": 1, "pages": 2 }]));
        set_state(&mut m, "items", json!([count_item("Door", "#123456", "EA")]));
        set_state(
            &mut m,
            "marks",
            json!([
                {"id": "m1", "item": "i1", "sheet": k0, "kind": "count", "pts": [{"x": 10.0, "y": 10.0}]},
                {"id": "m2", "item": "i1", "sheet": k0, "kind": "count", "pts": [{"x": 40.0, "y": 10.0}]},
            ]),
        );
        m.page_info.insert(k0.clone(), ([0.0, 0.0, 300.0, 200.0], 1.0));
        m.page_info.insert(k1.clone(), ([0.0, 0.0, 300.0, 200.0], 1.0));
        (m, k0, k1)
    }

    #[test]
    fn repeat_selected_plans_the_other_page_asks_the_name_and_repeats_in_one_step() {
        let (mut m, k0, k1) = two_sheet_mode();
        m.sel = Some("m1".into());
        m.sel_more = vec!["m2".into()];
        set_learn(&mut m, empty_learn());
        m.learn_repeat_selected();
        let ask = m.learn.ask.clone();
        let Some(LearnAsk::Repeat { name, wire, clip, plan, skipped, .. }) = ask else {
            panic!("the repeat ask is open");
        };
        assert_eq!(name, "Door", "the default name joins the copied items' names");
        assert_eq!(skipped, "", "page 1 fits");
        let sheets = jv::arr(plan.get("sheets")).cloned().unwrap_or_default();
        assert_eq!(sheets, vec![Value::from(k1.as_str())], "page 0 is the source and already has them; page 1 fits");
        assert_eq!(jv::arr(clip.get("marks")).map_or(0, Vec::len), 2);
        let _ = k0;
        m.learn_repeat_apply("Pattern", &wire, &clip, &plan);
        let marks = m.tk.marks().to_vec();
        assert_eq!(marks.len(), 4, "two more marks on page 1");
        assert_eq!(marks.iter().filter(|x| jv::str(x.get("sheet")) == Some(k1.as_str())).count(), 2);
        let reps = jv::arr(m.learn_state().get("repeats")).cloned().unwrap_or_default();
        assert_eq!(reps.len(), 1);
        let r = reps.first().cloned().unwrap_or(Value::Null);
        assert_eq!(jv::str(r.get("name")), Some("Pattern"));
        assert_eq!(r.get("uses").and_then(Value::as_f64), Some(1.0));
        assert_eq!(m.message, tf("sx.su811.rep.done", &[("n", F::N(2.0)), ("pages", F::N(1.0))]));
        assert_eq!(m.tk.undo().as_deref(), Some("Repeat on 1 page"));
        assert_eq!(m.tk.marks().len(), 2);
        assert_eq!(jv::arr(m.learn_state().get("repeats")).map_or(0, Vec::len), 0, "the pattern and the marks are one step");
    }

    #[test]
    fn repeat_selected_with_no_other_page_keeps_the_pattern_with_no_use_counted() {
        let mut m = TakeoffMode::new("h");
        let hash = "b".repeat(64);
        let k0 = format!("{hash}:0");
        set_state(&mut m, "files", json!([{ "hash": hash, "name": "b.pdf", "size": 1, "pages": 1 }]));
        set_state(&mut m, "items", json!([count_item("Door", "#123456", "EA")]));
        set_state(&mut m, "marks", json!([{"id": "m1", "item": "i1", "sheet": k0, "kind": "count", "pts": [{"x": 10.0, "y": 10.0}]}]));
        m.page_info.insert(k0.clone(), ([0.0, 0.0, 300.0, 200.0], 1.0));
        set_learn(&mut m, empty_learn());
        m.sel = Some("m1".into());
        m.learn_repeat_selected();
        let ask = m.learn.ask.clone();
        let Some(LearnAsk::Repeat { wire, clip, plan, .. }) = ask else {
            panic!("the repeat ask is open");
        };
        assert!(jv::arr(plan.get("sheets")).is_some_and(|s| s.is_empty()), "no other page fits");
        m.learn_repeat_apply("Pattern", &wire, &clip, &plan);
        assert_eq!(m.tk.marks().len(), 1, "no marks were repeated");
        let reps = jv::arr(m.learn_state().get("repeats")).cloned().unwrap_or_default();
        assert_eq!(reps.len(), 1);
        assert_eq!(reps.first().and_then(|r| r.get("uses")).and_then(Value::as_f64), Some(0.0), "kept, no use counted");
        assert_eq!(m.message, tf("sx.su811.rep.saved", &[("name", F::S("Pattern".into()))]));
        assert_eq!(m.tk.undo().as_deref(), Some("Keep a pattern"));
    }

    #[test]
    fn repeat_learned_uses_the_pattern_on_the_pages_given_and_counts_it() {
        let (mut m, _k0, _k1) = two_sheet_mode();
        set_learn(&mut m, empty_learn());
        m.sel = Some("m1".into());
        m.sel_more = vec!["m2".into()];
        m.learn_repeat_selected();
        let Some(LearnAsk::Repeat { wire, clip, plan, .. }) = m.learn.ask.clone() else {
            panic!("the repeat ask is open");
        };
        m.learn_repeat_apply("Pattern", &wire, &clip, &plan);
        let id = jv::to_string(jv::arr(m.learn_state().get("repeats")).and_then(|r| r.first()).and_then(|r| r.get("id")));
        // a fresh takeoff with the same two sheets and the pattern learned
        let (mut m2, _k02, k12) = two_sheet_mode();
        let l = m.learn_state();
        set_learn(&mut m2, l);
        set_state(
            &mut m2,
            "marks",
            json!([{"id": "m1", "item": "i1", "sheet": format!("{}", "a".repeat(64) + ":0"), "kind": "count", "pts": [{"x": 10.0, "y": 10.0}]}]),
        );
        m2.learn_repeat_learned(&id, Some(std::slice::from_ref(&k12)));
        let on1 = m2.tk.marks().iter().filter(|x| jv::str(x.get("sheet")) == Some(k12.as_str())).count();
        assert_eq!(on1, 2, "the pattern's two marks went on page 1 only: {:?}", m2.tk.marks());
        let r = jv::arr(m2.learn_state().get("repeats")).and_then(|rs| rs.first()).cloned().unwrap_or(Value::Null);
        assert_eq!(r.get("uses").and_then(Value::as_f64), Some(2.0), "the pattern counts its use (1 before, 1 now): {r}");
        // a page that does not fit: no message change beyond the "no open page" line
        let mut m3 = TakeoffMode::new("h");
        set_state(&mut m3, "files", json!([{ "hash": "c".repeat(64), "name": "c.pdf", "size": 1, "pages": 1 }]));
        m3.page_info.insert(format!("{}:0", "c".repeat(64)), ([0.0, 0.0, 400.0, 400.0], 1.0));
        set_learn(&mut m3, m2.learn_state());
        m3.learn_repeat_learned(&id, None);
        assert!(m3.tk.marks().is_empty(), "a page of another size takes no repeat");
        assert!(m3.message.contains("No open page can take"), "{}", m3.message);
    }

    #[test]
    fn offer_candidates_leave_out_symbols_counted_here_and_take_the_most_accepted_three() {
        let mut m = TakeoffMode::new("h");
        let hash = "a".repeat(64);
        let k0 = format!("{hash}:0");
        let k1 = format!("{hash}:1");
        set_state(&mut m, "files", json!([{ "hash": hash, "name": "a.pdf", "size": 1, "pages": 2 }]));
        set_state(
            &mut m,
            "items",
            json!([
                {"id": "i1", "name": "Door", "type": "count", "color": "#123456", "unit": "EA"},
                {"id": "i2", "name": "Window", "type": "count", "color": "#123456", "unit": "EA"},
                {"id": "i3", "name": "Outlet", "type": "count", "color": "#123456", "unit": "EA"},
                {"id": "i4", "name": "Light", "type": "count", "color": "#123456", "unit": "EA"},
            ]),
        );
        m.page_info.insert(k0.clone(), ([0.0, 0.0, 300.0, 200.0], 1.0));
        m.page_info.insert(k1.clone(), ([0.0, 0.0, 300.0, 200.0], 1.0));
        // Door is already counted on page 0; the other three are learned with different acceptance counts
        set_state(&mut m, "marks", json!([{"id": "m1", "item": "i1", "sheet": k0, "kind": "count", "pts": [{"x": 10.0, "y": 10.0}]}]));
        let mut l = empty_learn();
        let mut rnd = || 0.25;
        for (name, n) in [("Door", 50.0), ("Window", 5.0), ("Outlet", 3.0), ("Light", 9.0)] {
            let run = json!({"item": {"name": name, "color": "#123456", "unit": "EA"}, "tpl": raw_tpl(), "px": 1.0, "ft": null, "th": 0.75, "n": n});
            // different templates so the symbols do not merge
            let mut tpl = raw_tpl();
            let key = name.len() as f64;
            if let Some(d) = tpl.get_mut("data").and_then(Value::as_array_mut) {
                for (i, v) in d.iter_mut().enumerate() {
                    *v = Value::from((i as f64 + key) % 2.0);
                }
            }
            let mut run = run;
            run["tpl"] = tpl;
            learn_symbol(&mut l, &run, "2026-12-05T00:00:00.000Z", &mut rnd);
        }
        assert_eq!(jv::arr(l.get("symbols")).map_or(0, Vec::len), 4, "four learned symbols");
        set_learn(&mut m, l);
        let (syms, reps) = m.learn_offer_candidates(&k0);
        let names: Vec<String> = syms.iter().map(|s| jv::to_string(s.get("item").and_then(|i| i.get("name")))).collect();
        assert_eq!(
            names,
            vec!["Light".to_string(), "Window".to_string(), "Outlet".to_string()],
            "most accepted first, Door left out here, at most three"
        );
        assert!(reps.is_empty(), "nothing repeated yet");
        // page 1 has no counts: Door is offered there too, and still only three
        let (syms1, _) = m.learn_offer_candidates(&k1);
        assert_eq!(syms1.len(), 3);
        assert_eq!(jv::to_string(syms1.first().and_then(|s| s.get("found"))), "50", "Door (50 accepted) comes first on a page without it");
    }

    #[test]
    fn forget_clear_all_and_the_off_switch_are_undoable() {
        let (l, sid) = one_symbol("Door", "#123456", "EA", 2.0, 0.75);
        let mut m = TakeoffMode::new("h");
        set_learn(&mut m, l);
        m.learn_forget("symbols", &sid, "Door");
        assert!(jv::arr(m.learn_state().get("symbols")).is_some_and(|s| s.is_empty()));
        assert_eq!(m.message, tf("sx.su811.del.done", &[("name", F::S("Door".into()))]));
        assert_eq!(m.tk.undo().as_deref(), Some("Forget Door"));
        assert_eq!(jv::arr(m.learn_state().get("symbols")).map_or(0, Vec::len), 1);
        // clear all: everything gone, the off switch stays
        m.learn_toggle(false);
        m.learn_clear_all();
        assert_eq!(m.learn_count(), 0.0);
        assert_eq!(m.message, tn("sx.su811.clear.done", 1.0));
        assert_eq!(m.learn_state().get("off"), Some(&Value::Bool(true)), "the off switch stays across Clear all");
        assert_eq!(m.tk.undo().as_deref(), Some("Clear what it learned"));
        assert_eq!(jv::arr(m.learn_state().get("symbols")).map_or(0, Vec::len), 1, "undo brings them back");
    }

    #[test]
    fn find_ac_is_the_auto_count_review_of_the_page_sides_result() {
        let (l, sid) = one_symbol("Door", "#123456", "EA", 2.0, 0.75);
        let mut m = TakeoffMode::new("h");
        set_learn(&mut m, l);
        let sym = sym_of(&m.learn_state(), &sid);
        let out = json!({
            "matches": [
                {"score": 0.92, "sheet": "h:0", "bx": [10.0, 10.0, 20.0, 20.0], "center": [20.0, 20.0],
                 "corners": [[10.0, 10.0], [30.0, 10.0], [30.0, 30.0], [10.0, 30.0]], "dup": false},
                {"score": 0.85, "sheet": "h:1", "bx": [100.0, 50.0, 20.0, 20.0], "center": [110.0, 60.0],
                 "corners": [[100.0, 50.0], [120.0, 50.0], [120.0, 70.0], [100.0, 70.0]], "dup": true},
            ],
            "skipped": 2, "ms": 42.5,
        });
        let ac = find_ac(&sym, None, true, &out);
        assert_eq!(ac.learned.as_ref().map(|l| l.id.clone()), Some(sid.clone()));
        assert!(ac.learned.as_ref().is_some_and(|l| l.create.is_some()), "the symbol's item is made on Add when the takeoff has none");
        assert_eq!(ac.item, "");
        assert_eq!(ac.threshold, 0.75);
        assert_eq!(ac.all, true);
        assert_eq!(ac.skipped, 2);
        assert_eq!(ac.ms, 42.5);
        assert_eq!(ac.matches.len(), 2);
        assert_eq!(ac.matches.first().map(|x| x.sheet.clone()), Some("h:0".into()));
        assert_eq!(ac.matches.get(1).map(|x| x.rejected), Some(true), "an already-counted spot starts rejected (dup)");
        assert_eq!(ac.adding().len(), 1);
        assert_eq!(find_item_name(&m.tk, &ac), "Door");
        assert!(ac.summary().contains("2 matches on 2 sheets"), "{}", ac.summary());
        // an existing count item: no item is made on Add
        set_state(&mut m, "items", json!([count_item("Door", "#123456", "EA")]));
        let ac2 = find_ac(&sym, Some("i1"), false, &out);
        assert_eq!(ac2.item, "i1");
        assert!(ac2.learned.as_ref().is_some_and(|l| l.create.is_none()));
        assert_eq!(find_item_name(&m.tk, &ac2), "Door");
        assert!(!ac2.all);
        assert!(!ac2.summary().contains("on 2 sheets"), "{}", ac2.summary());
    }
}
