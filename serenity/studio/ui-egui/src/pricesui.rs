//! `prices-ui.js` — the page side of price memory (0.8 EG.68, session takeoff_PART_2): the toolbar's Prices button and
//! its dialog. The list and the maths are `cc_takeoff::prices` (DOM-free): `key_of`, `empty_store` / `read_store` /
//! `write_store`, `used_priced`, `record_job`, `stats_of`, `find`, `plan`, `forget`, `clear` and `count`. This module is
//! the JS `mountPrices` session: where the memory is kept, `saved()` (a saved takeoff's priced, used items become the
//! job's observations), opening the dialog, Use last / Use typical / "Price N unpriced items from memory", Learn from a
//! past takeoff, the off switch, forget one and clear all, and the rendering of the dialog.
//!
//! The memory is the rates of the person's past takeoffs, kept on this computer beside the price Library and never in a
//! takeoff file, never sent anywhere; no trained model. In the page the JS keeps it in `localStorage` under
//! `takeoffcraft.prices`; here it is the window's [`crate::SharedStore`] under the same key (desktop: a file per key in
//! `storage/` in the config folder, shared by this user's windows; web: the browser's localStorage). Without a store
//! (tests, a host that has none) the memory is the in-window `TakeoffMode::prices` and is not persisted.
//!
//! What the page exposes as `drive` (the assistant's tools) is `cc_mcp::takeoff`: `prices_list` is `drive.list()`,
//! `prices_apply` is `drive.plan` + `drive.apply` over the engine's `plan`, and `count` is `prices::count`. The window
//! hands it the same store (`TakeoffMode::prices`), which this module loads from the shared store at the start and
//! writes back on every change, so the assistant sees the saved jobs.

use cc_takeoff::i18n::{F, t, tf, tn};
use cc_takeoff::jv;
use cc_takeoff::prices;
use cc_takeoff::units::format_rate;
use serde_json::Value;

use crate::takeofftools::TakeoffMode;

/// `KEY`: the page's `localStorage` key, and here the shared store's key.
pub const PRICES_KEY: &str = "takeoffcraft.prices";

/// The Prices button's dialog and its pick (`mountPrices`'s locals: `dlg`).
#[derive(Default)]
pub struct PricesUi {
    /// the "Price memory" dialog is open
    pub open: bool,
    /// the "Clear all prices" confirmation is showing over it
    pub ask_clear: bool,
    /// "Learn from a past takeoff…" asked for the host file picker
    pub want_pick: bool,
}

/// What the dialog's widgets asked for (applied once the dialog's borrow ends).
enum PriceAct {
    Toggle(bool),
    LearnPick,
    Use { item: Value, mode: &'static str, similar: bool },
    All,
    Forget(String),
    ClearAsk,
    Close,
}

/// `rates(r)`: "{mat} material + {lab} labor" with the two unit rates as `formatRate` writes them.
fn rates(r: Option<&Value>) -> String {
    let one = |k: &str| format_rate(r.and_then(|x| x.get(k)).and_then(Value::as_f64).unwrap_or(0.0));
    tf("eg68.rates", &[("mat", F::S(one("mat"))), ("lab", F::S(one("lab")))])
}

/// `now_at()`: the time of a save (ISO), for `recordJob`'s `at`.
fn now_at() -> String {
    cc_takeoff::bids_ui::to_iso(cc_clock::now_ms())
}

/// `jobKey(state) || ('j' + FNV-1a 32 of keyOf(name + file) as 8 hex + '00000000')`: the fallback key `learnFrom`
/// gives a project whose plan files are not known (the FNV step is `Math.imul(h ^ c, 16777619) >>> 0`).
fn project_job_key(state: &Value, file: &str) -> String {
    let key = cc_takeoff::learn::job_key(state);
    if !key.is_empty() {
        return key;
    }
    let text = format!("{}{}", jv::to_string(state.get("name")), file);
    let mut h: u32 = 2_166_136_261;
    for c in prices::key_of(&text).encode_utf16() {
        h = (h ^ u32::from(c)).wrapping_mul(16_777_619);
    }
    format!("j{h:08x}00000000")
}

/// `render()`'s "This takeoff" rows: the item, its remembered price's figures and the two buttons' states.
#[derive(Debug)]
struct HereRow {
    item: Value,
    name: String,
    sub: String,
    exact: bool,
    unit_diff: bool,
    same_last: bool,
    same_median: bool,
    jobs: f64,
}

/// `render()`'s "Everything remembered" rows: one record per remembered name, with its trash key.
#[derive(Debug)]
struct MemRow {
    key: String,
    name: String,
    sub: String,
}

impl TakeoffMode {
    /// `load()`: the memory from the shared store (missing or damaged → an empty store, validated by `readStore`), or
    /// the in-window one when this host has no store.
    pub fn prices_load(&self) -> Value {
        let Some(store) = self.prices_store.as_ref() else { return self.prices.clone() };
        let Some(text) = store.get(PRICES_KEY) else { return prices::empty_store() };
        let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        prices::read_store(&json)
    }

    /// `save(s)`: the memory to the shared store (nothing without one). A refusal (the store is full or busy) leaves the
    /// in-window memory as it is, as the JS `save` returning false leaves `store` in memory.
    pub fn prices_save(&self) {
        if let Some(store) = self.prices_store.as_ref() {
            let _ = store.set(PRICES_KEY, &self.prices.to_string());
        }
    }

    /// The memory takes the shared store and loads it once, as `mountPrices` does at page load.
    pub fn prices_attach(&mut self, store: Option<crate::SharedStore>) {
        self.prices_store = store;
        self.prices = self.prices_load();
    }

    /// `badge()`: the toolbar button's tip — `eg68.tool.title`, then the remembered count when there is one.
    pub fn prices_tool_tip(&self) -> String {
        let n = prices::count(&self.prices);
        let mut s = t("eg68.tool.title");
        if n > 0 {
            s = format!("{s} {}", tn("eg68.tool.count", n as f64));
        }
        s
    }

    /// `open()`: reload the memory from the store and show the dialog.
    pub fn prices_open(&mut self) {
        self.prices = self.prices_load();
        self.prices_ui.open = true;
    }

    /// `saved()`: a takeoff was saved — its priced, used items are this job's prices. Returns how many observations
    /// changed (0 when the memory is off or nothing changed, as `recordJob`'s `changed`).
    pub fn prices_saved(&mut self) -> usize {
        let key = cc_takeoff::learn::job_key(&self.tk.state);
        let at = now_at();
        let r = prices::record_job(&self.prices, &self.tk.state, &key, &at);
        if r.changed == 0 {
            return 0;
        }
        self.prices = r.store;
        self.prices_save();
        r.changed
    }

    /// `change(fn)`: the store comes from `load()`, goes through `fn`, is saved and becomes the in-memory memory.
    fn prices_change(&mut self, f: impl FnOnce(&Value) -> Value) {
        let s = f(&self.prices_load());
        self.prices = s;
        self.prices_save();
    }

    /// `change((s) => ({ ...s, off: !on }))`: the "Remember my prices when I save a takeoff" switch, off when `!on`.
    pub fn prices_toggle(&mut self, on: bool) {
        self.prices_change(|s| {
            let mut o = s.clone();
            if let Some(m) = o.as_object_mut() {
                m.insert("off".into(), Value::Bool(!on));
            }
            o
        });
    }

    /// `change((s) => forget(s, key))`: one remembered name forgotten.
    pub fn prices_forget(&mut self, key: &str) {
        self.prices_change(|s| prices::forget(s, key));
    }

    /// `change((s) => clear(s))`: every name forgotten; the off switch stays.
    pub fn prices_clear(&mut self) {
        self.prices_change(|s| prices::clear(s));
    }

    /// `applyPatches(p, label)`: the plan's patches on the takeoff in ONE undo step. Returns how many items the plan
    /// named (0 when nothing was applied or the takeoff refused the edit, its message shown).
    fn prices_apply_patches(&mut self, plan: &[prices::PlanEntry], label: &str) -> usize {
        let patches: Vec<(String, cc_takeoff::jv::Obj)> = plan
            .iter()
            .filter_map(|p| match &p.patch {
                Value::Object(o) => Some((p.id.clone(), o.clone())),
                _ => None,
            })
            .collect();
        if patches.is_empty() {
            return 0;
        }
        match self.tk.update_items(&patches, Some(label)) {
            Ok(_) => plan.len(),
            Err(e) => {
                self.message = e;
                0
            }
        }
    }

    /// `useOne(it, mode, similar)`: one item's rates from the memory, ONE undo step (`eg68.undo`, n = 1), then the
    /// `eg68.applied` status line. Returns how many items were priced.
    pub fn prices_use_one(&mut self, item: &Value, mode: &str, similar: bool) -> usize {
        let (plan, _) = prices::plan(&self.prices, std::slice::from_ref(item), mode, "all", similar);
        if plan.is_empty() {
            return 0;
        }
        let label = tn("eg68.undo", 1.0);
        if self.prices_apply_patches(&plan, &label) == 0 {
            return 0;
        }
        self.message = tf("eg68.applied", &[("n", F::N(1.0)), ("mod", F::S("Ctrl".into()))]);
        plan.len()
    }

    /// `priceAll()`: the unpriced items priced from the memory's last job, ONE undo step (`eg68.undo`, n = the plan's
    /// length), then the `eg68.applied` status line.
    pub fn prices_all(&mut self) -> usize {
        let items: Vec<Value> = self.tk.items().to_vec();
        let (plan, _) = prices::plan(&self.prices, &items, "last", "unpriced", false);
        if plan.is_empty() {
            return 0;
        }
        let label = tn("eg68.undo", plan.len() as f64);
        if self.prices_apply_patches(&plan, &label) == 0 {
            return 0;
        }
        self.message = tf("eg68.applied", &[("n", F::N(plan.len() as f64)), ("mod", F::S("Ctrl".into()))]);
        plan.len()
    }

    /// `learnFrom()`'s file: another takeoff's project file read (`read_project`) and its priced, used items
    /// remembered. The file picker is the window's `prices-project` pick.
    pub fn takeoff_prices_project(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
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
        let state = r.state;
        let key = project_job_key(&state, name);
        let was = prices::count(&self.prices);
        let at = now_at();
        let out = prices::record_job(&self.prices_load(), &state, &key, &at);
        let job = jv::to_string(state.get("name"));
        if out.seen == 0 {
            self.message = tf("eg68.learn.none", &[("job", F::S(job))]);
            return Ok(());
        }
        self.prices = out.store;
        self.prices_save();
        let fresh = prices::count(&self.prices).saturating_sub(was) as f64;
        self.message = tf("eg68.learn.done", &[("n", F::N(out.seen as f64)), ("job", F::S(job)), ("fresh", F::N(fresh))]);
        Ok(())
    }

    /// `render()`'s "This takeoff" rows: the non-fixed items with an exact or a similar remembered price.
    fn prices_here_rows(&self, store: &Value, items: &[Value]) -> Vec<HereRow> {
        let mut out = Vec::new();
        for it in items {
            if jv::str(it.get("type")) == Some("fixed") {
                continue;
            }
            let f = prices::find(store, it);
            let exact = f.exact.is_some();
            let Some(rec) = f.exact.clone().or_else(|| f.similar.first().cloned()) else { continue };
            let st = prices::stats_of(&rec);
            let last = st.get("last");
            let mat = it.get("mat").and_then(Value::as_f64).unwrap_or(0.0);
            let lab = it.get("lab").and_then(Value::as_f64).unwrap_or(0.0);
            let unit = jv::to_string(it.get("unit"));
            let last_unit = jv::to_string(last.and_then(|l| l.get("unit")));
            let unit_diff = !last_unit.is_empty() && last_unit != unit;
            let jobs = st.get("jobs").and_then(Value::as_f64).unwrap_or(0.0);
            let same = |m: &str| {
                let x = if m == "median" { st.get("median") } else { last };
                x.and_then(|v| v.get("mat")) == it.get("mat") && x.and_then(|v| v.get("lab")) == it.get("lab")
            };
            let mut parts: Vec<String> = Vec::new();
            if mat != 0.0 || lab != 0.0 {
                parts.push(tf("eg68.now", &[("rates", F::S(rates(Some(it))))]));
            } else {
                parts.push(t("eg68.noprice"));
            }
            let row = if jobs == 1.0 {
                tf("eg68.row.one", &[("last", F::S(rates(last)))])
            } else {
                let min = st.get("min").and_then(Value::as_f64).unwrap_or(0.0);
                let max = st.get("max").and_then(Value::as_f64).unwrap_or(0.0);
                tf(
                    "eg68.row",
                    &[
                        ("last", F::S(rates(last))),
                        ("median", F::S(rates(st.get("median")))),
                        ("n", F::N(jobs)),
                        ("min", F::S(format_rate(min))),
                        ("max", F::S(format_rate(max))),
                    ],
                )
            };
            parts.push(row);
            if !exact {
                parts.push(tf("eg68.similar", &[("name", F::S(jv::to_string(rec.get("name"))))]));
            }
            if unit_diff {
                parts.push(tf("eg68.unit", &[("was", F::S(last_unit)), ("is", F::S(unit))]));
            }
            out.push(HereRow {
                item: it.clone(),
                name: jv::to_string(it.get("name")),
                sub: parts.join(" "),
                exact,
                unit_diff,
                same_last: same("last"),
                same_median: same("median"),
                jobs,
            });
        }
        out
    }

    /// `render()`'s "Everything remembered" rows: the records by name as `localeCompare` orders them.
    fn prices_mem_rows(store: &Value) -> Vec<MemRow> {
        let mut names: Vec<(String, Value)> = store
            .get("names")
            .and_then(Value::as_object)
            .map(|m| m.iter().map(|(k, r)| (k.clone(), r.clone())).collect())
            .unwrap_or_default();
        names.sort_by(|a, b| {
            let an = jv::to_string(a.1.get("name"));
            let bn = jv::to_string(b.1.get("name"));
            cc_takeoff::collate::locale_compare(&an, &bn).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        });
        names
            .into_iter()
            .map(|(key, r)| {
                let name = jv::to_string(r.get("name"));
                let st = prices::stats_of(&r);
                let last = st.get("last");
                let jobs = st.get("jobs").and_then(Value::as_f64).unwrap_or(0.0);
                let row = if jobs == 1.0 {
                    tf("eg68.row.one", &[("last", F::S(rates(last)))])
                } else {
                    let min = st.get("min").and_then(Value::as_f64).unwrap_or(0.0);
                    let max = st.get("max").and_then(Value::as_f64).unwrap_or(0.0);
                    tf(
                        "eg68.row",
                        &[
                            ("last", F::S(rates(last))),
                            ("median", F::S(rates(st.get("median")))),
                            ("n", F::N(jobs)),
                            ("min", F::S(format_rate(min))),
                            ("max", F::S(format_rate(max))),
                        ],
                    )
                };
                let unit = jv::to_string(r.get("unit"));
                let sub = format!("{row} {}", tf("eg68.per", &[("unit", F::S(unit))]));
                MemRow { key, name, sub }
            })
            .collect()
    }

    /// The Prices dialog ("Price memory") and the "Clear all prices" confirmation over it, as `prices-ui.js`
    /// `open`/`render`/`change` draw them.
    pub fn prices_dialog(&mut self, ctx: &egui::Context, tok: &crate::theme::Tokens) {
        if self.prices_ui.ask_clear {
            let mut ok = false;
            let mut cancel = false;
            let text = t("eg68.clear.text");
            crate::shell::Dialog::new(t("eg68.clear")).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.set_max_width(520.0);
                ui.label(egui::RichText::new(text).small().color(tok.text_dim));
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(t("btn.cancel"))).clicked() {
                        cancel = true;
                    }
                    if ui.add(crate::shell::Btn::primary(t("eg68.clear"))).clicked() {
                        ok = true;
                    }
                });
            });
            if ok {
                self.prices_ui.ask_clear = false;
                self.prices_clear();
            } else if cancel {
                self.prices_ui.ask_clear = false;
            }
        }
        if !self.prices_ui.open {
            return;
        }
        let store = self.prices.clone();
        let off = store.get("off") == Some(&Value::Bool(true));
        let names_n = prices::count(&store);
        let items: Vec<Value> = self.tk.items().to_vec();
        let unpriced = prices::plan(&store, &items, "last", "unpriced", false).0.len();
        let here = self.prices_here_rows(&store, &items);
        let mem = Self::prices_mem_rows(&store);
        let mut st = std::mem::take(&mut self.prices_ui);
        let mut open = st.open;
        let mut acts: Vec<PriceAct> = Vec::new();
        crate::shell::Dialog::new(t("eg68.h")).collapsible(false).resizable(true).open(&mut open).show(ctx, |ui| {
            ui.set_max_width(680.0);
            ui.label(egui::RichText::new(t("eg68.lead")).small().color(tok.text_dim));
            ui.horizontal(|ui| {
                if ui.add(crate::shell::Btn::new(t("eg68.learn"))).clicked() {
                    acts.push(PriceAct::LearnPick);
                }
                let mut on = !off;
                if ui.checkbox(&mut on, t("eg68.on")).changed() {
                    acts.push(PriceAct::Toggle(on));
                }
            });
            if off {
                ui.label(egui::RichText::new(t("eg68.off.note")).small().color(tok.text_dim));
            }
            // ---- this takeoff
            ui.add_space(8.0);
            ui.label(egui::RichText::new(t("eg68.here.h")).strong().family(crate::theme::bold_family()));
            ui.label(egui::RichText::new(t("eg68.here.intro")).small().color(tok.text_dim));
            ui.horizontal(|ui| {
                let label = tn("eg68.all", unpriced as f64);
                if ui.add_enabled(unpriced > 0, crate::shell::Btn::new(label)).clicked() {
                    acts.push(PriceAct::All);
                }
            });
            if here.is_empty() {
                ui.label(egui::RichText::new(t("eg68.here.empty")).small().color(tok.text_dim));
            } else {
                for r in &here {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&r.name).strong());
                            ui.label(egui::RichText::new(&r.sub).small().color(tok.text_dim));
                        });
                        let similar = !r.exact;
                        if ui.add_enabled(!(r.unit_diff || r.same_last), crate::shell::Btn::new(t("eg68.use.last"))).clicked() {
                            acts.push(PriceAct::Use { item: r.item.clone(), mode: "last", similar });
                        }
                        if r.jobs > 1.0
                            && ui.add_enabled(!(r.unit_diff || r.same_median), crate::shell::Btn::new(t("eg68.use.median"))).clicked()
                        {
                            acts.push(PriceAct::Use { item: r.item.clone(), mode: "median", similar });
                        }
                    });
                }
            }
            // ---- everything remembered
            ui.add_space(8.0);
            ui.label(egui::RichText::new(t("eg68.all.h")).strong().family(crate::theme::bold_family()));
            ui.label(egui::RichText::new(t("eg68.all.intro")).small().color(tok.text_dim));
            if mem.is_empty() {
                ui.label(egui::RichText::new(t("eg68.all.empty")).small().color(tok.text_dim));
            } else {
                for r in &mem {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&r.name).strong());
                            ui.label(egui::RichText::new(&r.sub).small().color(tok.text_dim));
                        });
                        let tip = tf("eg68.forget", &[("name", F::S(r.name.clone()))]);
                        if ui.add(crate::shell::Btn::new("✕")).on_hover_text(tip).clicked() {
                            acts.push(PriceAct::Forget(r.key.clone()));
                        }
                    });
                }
            }
            crate::shell::foot(ui, |ui| {
                if ui.add_enabled(names_n > 0, crate::shell::Btn::new(t("eg68.clear"))).clicked() {
                    acts.push(PriceAct::ClearAsk);
                }
                if ui.add(crate::shell::Btn::primary(t("btn.close"))).clicked() {
                    acts.push(PriceAct::Close);
                }
            });
        });
        st.open = open;
        self.prices_ui = st;
        for a in acts {
            match a {
                PriceAct::Toggle(on) => self.prices_toggle(on),
                PriceAct::LearnPick => self.prices_ui.want_pick = true,
                PriceAct::Use { item, mode, similar } => {
                    self.prices_use_one(&item, mode, similar);
                }
                PriceAct::All => {
                    self.prices_all();
                }
                PriceAct::Forget(k) => self.prices_forget(&k),
                PriceAct::ClearAsk => self.prices_ui.ask_clear = true,
                PriceAct::Close => self.prices_ui.open = false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::takeofftools::TakeoffMode;
    use serde_json::json;

    fn set_state(m: &mut TakeoffMode, k: &str, v: Value) {
        if let Some(o) = m.tk.state.as_object_mut() {
            o.insert(k.to_string(), v);
        }
    }

    fn item(id: &str, name: &str, ty: &str, unit: &str, mat: f64, lab: f64) -> Value {
        json!({
            "id": id, "name": name, "type": ty, "color": "#123456", "unit": unit,
            "heightFt": 0.0, "waste": 0.0, "mat": mat, "lab": lab,
        })
    }

    fn obs(job: &str, at: &str, mat: f64, lab: f64, unit: &str) -> Value {
        json!({"job": job, "at": at, "mat": mat, "lab": lab, "waste": 0.0, "unit": unit})
    }

    /// A store with the records given as (key, name, type, unit, obs).
    fn store_of(recs: Vec<(&str, &str, &str, &str, Vec<Value>)>) -> Value {
        let mut names = serde_json::Map::new();
        for (k, name, ty, unit, o) in recs {
            names.insert(k.into(), json!({"name": name, "type": ty, "unit": unit, "obs": o}));
        }
        prices::read_store(&json!({"v": 1, "off": false, "names": Value::Object(names)}))
    }

    /// A takeoff with one marked, priced item (and nothing else): the save's job.
    fn one_saved_item(mat: f64, lab: f64) -> TakeoffMode {
        let mut m = TakeoffMode::new("h");
        set_state(&mut m, "files", json!([{ "hash": "a".repeat(64), "name": "a.pdf", "size": 1, "pages": 1 }]));
        set_state(&mut m, "items", json!([item("i1", "Door", "count", "EA", mat, lab)]));
        set_state(
            &mut m,
            "marks",
            json!([{"id": "m1", "item": "i1", "sheet": format!("{}:0", "a".repeat(64)), "kind": "count", "pts": [{"x": 10.0, "y": 10.0}]}]),
        );
        m
    }

    #[test]
    fn saved_records_the_priced_used_items_and_persists_them() {
        let (svc, _mem) = cc_recovery::memory();
        let store = crate::SharedStore::new(svc);
        let mut m = one_saved_item(100_000.0, 50_000.0);
        m.prices_attach(Some(store.clone()));
        assert_eq!(prices::count(&m.prices), 0);
        // saving the takeoff remembers Door's rates as this job's observation (model.state.files' jobKey)
        assert_eq!(m.prices_saved(), 1);
        let key = cc_takeoff::learn::job_key(&m.tk.state);
        assert!(key.starts_with('j') && key.len() == 17, "{key}");
        let rec = m.prices.get("names").and_then(|n| n.get("door")).cloned().unwrap_or(Value::Null);
        assert_eq!(jv::str(rec.get("name")), Some("Door"));
        assert_eq!(jv::str(rec.get("type")), Some("count"));
        let o = rec.get("obs").and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(o.len(), 1);
        assert_eq!(jv::str(o.first().and_then(|x| x.get("job"))), Some(key.as_str()));
        assert_eq!(o.first().and_then(|x| x.get("mat")).and_then(Value::as_f64), Some(100_000.0));
        assert_eq!(o.first().and_then(|x| x.get("lab")).and_then(Value::as_f64), Some(50_000.0));
        // it is written to the shared store under the page's localStorage key
        let text = store.get(PRICES_KEY).expect("the memory is saved");
        assert_eq!(prices::read_store(&serde_json::from_str::<Value>(&text).unwrap_or(Value::Null)), m.prices);
        // saving again with the same rates changes nothing
        assert_eq!(m.prices_saved(), 0);
        // a changed rate replaces the job's own observation (still one job, one observation)
        set_state(&mut m, "items", json!([item("i1", "Door", "count", "EA", 120_000.0, 50_000.0)]));
        assert_eq!(m.prices_saved(), 1);
        let rec = m.prices.get("names").and_then(|n| n.get("door")).cloned().unwrap_or(Value::Null);
        let o = rec.get("obs").and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(o.len(), 1, "saving again replaces its own observation");
        assert_eq!(o.first().and_then(|x| x.get("mat")).and_then(Value::as_f64), Some(120_000.0));
        // the memory off: saving does not remember; what is remembered stays
        m.prices_toggle(false);
        assert_eq!(m.prices.get("off"), Some(&Value::Bool(true)));
        set_state(&mut m, "items", json!([item("i1", "Door", "count", "EA", 999_000.0, 50_000.0)]));
        assert_eq!(m.prices_saved(), 0);
        assert_eq!(
            m.prices
                .get("names")
                .and_then(|n| n.get("door"))
                .and_then(|r| r.get("obs"))
                .and_then(Value::as_array)
                .and_then(|o| o.first())
                .and_then(|x| x.get("mat"))
                .and_then(Value::as_f64),
            Some(120_000.0),
            "the off switch keeps what was remembered"
        );
        // the tip shows the title and the remembered count
        let tip = m.prices_tool_tip();
        assert!(tip.starts_with(&t("eg68.tool.title")), "{tip}");
        assert!(tip.contains(&tn("eg68.tool.count", 1.0)), "{tip}");
    }

    #[test]
    fn an_unused_or_unpriced_item_is_not_remembered() {
        let mut m = TakeoffMode::new("h");
        set_state(&mut m, "files", json!([{ "hash": "b".repeat(64), "name": "b.pdf", "size": 1, "pages": 1 }]));
        // priced but not marked; marked but not priced; a fixed item with a typed quantity and no price
        set_state(
            &mut m,
            "items",
            json!([
                item("i1", "Door", "count", "EA", 100_000.0, 0.0),
                item("i2", "Window", "count", "EA", 0.0, 0.0),
                item("i3", "Lump", "fixed", "LS", 0.0, 0.0),
            ]),
        );
        set_state(
            &mut m,
            "marks",
            json!([
                {"id": "m1", "item": "i2", "sheet": "x:0", "kind": "count", "pts": [{"x": 0.0, "y": 0.0}]},
                {"id": "m2", "item": "i3", "sheet": "x:0", "kind": "count", "pts": [{"x": 0.0, "y": 0.0}]},
            ]),
        );
        assert_eq!(m.prices_saved(), 0);
        assert_eq!(prices::count(&m.prices), 0);
    }

    #[test]
    fn the_dialog_rows_find_exact_and_similar_prices_and_their_figures() {
        let store = store_of(vec![
            (
                "door",
                "Door",
                "count",
                "EA",
                vec![
                    obs("j0000000000000001", "2026-01-01T00:00:00.000Z", 100_000.0, 50_000.0, "EA"),
                    obs("j0000000000000002", "2026-02-01T00:00:00.000Z", 200_000.0, 60_000.0, "EA"),
                ],
            ),
            ("window", "Window", "count", "EA", vec![obs("j0000000000000003", "2026-03-01T00:00:00.000Z", 80_000.0, 10_000.0, "EA")]),
        ]);
        let mut m = TakeoffMode::new("h");
        let items = json!([
            item("i1", "Door", "count", "EA", 0.0, 0.0),
            item("i2", "Door frame", "count", "EA", 0.0, 0.0),
            item("i3", "Wall", "linear", "LF", 500_000.0, 100_000.0),
            item("i4", "Lump", "fixed", "LS", 0.0, 0.0),
            item("i5", "Window", "count", "EA", 0.0, 0.0),
        ]);
        set_state(&mut m, "items", items.clone());
        let list = items.as_array().cloned().unwrap_or_default();
        let rows = m.prices_here_rows(&store, &list);
        // Wall has no remembered price at all and a fixed item is never here: Door, Door frame and Window
        assert_eq!(rows.len(), 3, "{:?}", rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>());
        let door = rows.first().expect("Door");
        assert_eq!(door.name, "Door");
        assert!(door.exact, "Door is an exact match");
        assert_eq!(door.jobs, 2.0);
        let want = format!(
            "{} {}",
            t("eg68.noprice"),
            tf(
                "eg68.row",
                &[
                    ("last", F::S(tf("eg68.rates", &[("mat", F::S(format_rate(200_000.0))), ("lab", F::S(format_rate(60_000.0)))]))),
                    ("median", F::S(tf("eg68.rates", &[("mat", F::S(format_rate(150_000.0))), ("lab", F::S(format_rate(55_000.0)))]))),
                    ("n", F::N(2.0)),
                    ("min", F::S(format_rate(150_000.0))),
                    ("max", F::S(format_rate(260_000.0))),
                ],
            )
        );
        assert_eq!(door.sub, want, "the unpriced item's sub line");
        // a priced item says what it has now, then the remembered figures
        let row_lf = item("i6", "Door", "count", "EA", 120_000.0, 30_000.0);
        let rows_lf = m.prices_here_rows(&store, &[row_lf]);
        let r = rows_lf.first().expect("Door");
        let now = tf(
            "eg68.now",
            &[("rates", F::S(tf("eg68.rates", &[("mat", F::S(format_rate(120_000.0))), ("lab", F::S(format_rate(30_000.0)))])))],
        );
        assert!(r.sub.starts_with(&now), "{}", r.sub);
        assert!(!door.same_last && !door.same_median);
        // Door frame has no exact record: it borrows the similar "door", named in the line
        let frame = rows.get(1).expect("Door frame");
        assert_eq!(frame.name, "Door frame");
        assert!(!frame.exact, "Door frame is a similar match");
        assert!(frame.sub.contains(&tf("eg68.similar", &[("name", F::S("Door".into()))])), "{}", frame.sub);
        assert_eq!(frame.jobs, 2.0);
        // Window has one job: the one-job wording, no Use typical (only one job)
        let window = rows.get(2).expect("Window");
        assert!(window.exact);
        assert_eq!(window.jobs, 1.0);
        assert!(window.sub.starts_with(&t("eg68.noprice")), "{}", window.sub);
        assert!(
            window.sub.contains(&tf(
                "eg68.row.one",
                &[("last", F::S(tf("eg68.rates", &[("mat", F::S(format_rate(80_000.0))), ("lab", F::S(format_rate(10_000.0)))])))]
            )),
            "{}",
            window.sub
        );
        // the remembered list is by name (localeCompare): Door then Window, with the one-job wording on Window
        let mem = TakeoffMode::prices_mem_rows(&store);
        let names: Vec<&str> = mem.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Door", "Window"]);
        let two_job = tf(
            "eg68.row",
            &[
                ("last", F::S(tf("eg68.rates", &[("mat", F::S(format_rate(200_000.0))), ("lab", F::S(format_rate(60_000.0)))]))),
                ("median", F::S(tf("eg68.rates", &[("mat", F::S(format_rate(150_000.0))), ("lab", F::S(format_rate(55_000.0)))]))),
                ("n", F::N(2.0)),
                ("min", F::S(format_rate(150_000.0))),
                ("max", F::S(format_rate(260_000.0))),
            ],
        );
        assert!(mem.first().is_some_and(|r| r.sub.contains(&two_job)), "Door remembers two jobs: {mem:?}");
        let one_job = tf(
            "eg68.row.one",
            &[("last", F::S(tf("eg68.rates", &[("mat", F::S(format_rate(80_000.0))), ("lab", F::S(format_rate(10_000.0)))])))],
        );
        assert!(mem.get(1).is_some_and(|r| r.sub.starts_with(&one_job)), "Window remembers one job: {mem:?}");
        assert!(mem.iter().all(|r| r.sub.ends_with(&tf("eg68.per", &[("unit", F::S("EA".into()))]))));
        // a remembered unit of another kind skips the item and says why: Door remembered per EA, this item is per LF
        let mut door_lf = item("i7", "Door", "count", "LF", 0.0, 0.0);
        door_lf["unit"] = json!("LF");
        let rows = m.prices_here_rows(&store, &[door_lf]);
        let r = rows.first().expect("still listed");
        assert!(r.unit_diff, "the units differ");
        assert!(r.sub.contains(&tf("eg68.unit", &[("was", F::S("EA".into())), ("is", F::S("LF".into()))])), "{}", r.sub);
        // Use last on an item already at its remembered rates is disabled (Use typical is not, it differs)
        let at_last = item("i8", "Door", "count", "EA", 200_000.0, 60_000.0);
        let rows = m.prices_here_rows(&store, &[at_last]);
        assert!(rows.first().is_some_and(|r| r.same_last && !r.same_median));
    }

    #[test]
    fn use_last_use_typical_and_price_all_are_one_undo_step_each() {
        let store = store_of(vec![(
            "door",
            "Door",
            "count",
            "EA",
            vec![
                obs("j0000000000000001", "2026-01-01T00:00:00.000Z", 100_000.0, 50_000.0, "EA"),
                obs("j0000000000000002", "2026-02-01T00:00:00.000Z", 200_000.0, 60_000.0, "EA"),
            ],
        )]);
        let mut m = TakeoffMode::new("h");
        m.prices = store.clone();
        let door = item("i1", "Door", "count", "EA", 0.0, 0.0);
        set_state(&mut m, "items", json!([door.clone(), item("i2", "Wall", "linear", "LF", 0.0, 0.0)]));
        // Use last: the newest job's rates, one undo step named eg68.undo
        assert_eq!(m.prices_use_one(&door, "last", false), 1);
        let now = m.tk.item("i1").cloned().unwrap_or(Value::Null);
        assert_eq!(now.get("mat").and_then(Value::as_f64), Some(200_000.0));
        assert_eq!(now.get("lab").and_then(Value::as_f64), Some(60_000.0));
        assert_eq!(m.message, tf("eg68.applied", &[("n", F::N(1.0)), ("mod", F::S("Ctrl".into()))]));
        // one undo takes the remembered rates back, with the eg68.undo label
        assert_eq!(m.tk.undo().as_deref(), Some(tf("eg68.undo", &[("n", F::N(1.0))]).as_str()));
        let back = m.tk.item("i1").cloned().unwrap_or(Value::Null);
        assert_eq!((back.get("mat").and_then(Value::as_f64), back.get("lab").and_then(Value::as_f64)), (Some(0.0), Some(0.0)));
        // Use typical (median): the middle of the two jobs' rates (the row's item is the takeoff's current one)
        let door_now = m.tk.item("i1").cloned().unwrap_or(Value::Null);
        assert_eq!(m.prices_use_one(&door_now, "median", false), 1);
        let now = m.tk.item("i1").cloned().unwrap_or(Value::Null);
        assert_eq!(now.get("mat").and_then(Value::as_f64), Some(150_000.0));
        assert_eq!(now.get("lab").and_then(Value::as_f64), Some(55_000.0));
        // at the remembered last rates already: nothing to do (after applying last once)
        let door_now = m.tk.item("i1").cloned().unwrap_or(Value::Null);
        assert_eq!(m.prices_use_one(&door_now, "last", true), 1, "last differs (200000/60000)");
        let door_now = m.tk.item("i1").cloned().unwrap_or(Value::Null);
        assert_eq!(m.prices_use_one(&door_now, "last", false), 0, "Door is at its last rates now");
        // an item of another unit is skipped and reported, not set
        let mut door_lf = door.clone();
        door_lf["unit"] = json!("LF");
        assert_eq!(m.prices_use_one(&door_lf, "last", false), 0);
        // Price N unpriced items from memory: only unpriced items (Wall has no remembered price, so a second
        // Door-type item with the exact name on another id is the only one priced)
        set_state(
            &mut m,
            "items",
            json!([
                item("i1", "Door", "count", "EA", 100_000.0, 50_000.0),
                item("i3", "Door", "count", "EA", 0.0, 0.0),
                item("i4", "Wall", "linear", "LF", 0.0, 0.0),
            ]),
        );
        assert_eq!(m.prices_all(), 1, "only the unpriced Door is priced");
        let now = m.tk.item("i3").cloned().unwrap_or(Value::Null);
        assert_eq!(now.get("mat").and_then(Value::as_f64), Some(200_000.0));
        assert_eq!(now.get("lab").and_then(Value::as_f64), Some(60_000.0));
        let priced = m.tk.item("i1").cloned().unwrap_or(Value::Null);
        assert_eq!(priced.get("mat").and_then(Value::as_f64), Some(100_000.0), "a priced item is left alone");
        let wall = m.tk.item("i4").cloned().unwrap_or(Value::Null);
        assert_eq!(wall.get("mat").and_then(Value::as_f64), Some(0.0));
        assert_eq!(m.message, tf("eg68.applied", &[("n", F::N(1.0)), ("mod", F::S("Ctrl".into()))]));
        // one undo takes that price back, named eg68.undo
        assert_eq!(m.tk.undo().as_deref(), Some(tf("eg68.undo", &[("n", F::N(1.0))]).as_str()));
        let back = m.tk.item("i3").cloned().unwrap_or(Value::Null);
        assert_eq!(back.get("mat").and_then(Value::as_f64), Some(0.0), "one undo takes the priced rates back");
        // price it again: then nothing unpriced is left with a remembered price
        assert_eq!(m.prices_all(), 1);
        assert_eq!(m.prices_all(), 0);
    }

    #[test]
    fn learn_from_a_past_takeoff_remembers_its_priced_used_items() {
        // a project with no plan files: its priced Door is in use by a typed count (`given`), so it is remembered
        // under the fallback job key; Window is priced at zero, so it is not
        let other_items = json!([
            {"id": "i1", "name": "Door", "type": "count", "color": "#123456", "unit": "EA", "heightFt": 0.0,
             "waste": 0.0, "mat": 100_000.0, "lab": 50_000.0, "given": 2},
            item("i2", "Window", "count", "EA", 0.0, 0.0),
        ]);
        let project = json!({
            "format": "takeoffcraft-project", "version": 1, "name": "Job X",
            "files": [], "sheets": {}, "items": other_items, "marks": [],
        });
        let bytes = serde_json::to_vec(&project).unwrap_or_default();
        let (svc, _mem) = cc_recovery::memory();
        let store = crate::SharedStore::new(svc);
        let mut m = TakeoffMode::new("h");
        m.prices_attach(Some(store.clone()));
        assert!(m.prices_learn_project_is_noop());
        // the fallback job key (no plan files): the JS expression, pinned against prices.js under Node
        assert_eq!(project_job_key(&project, "job.takeoff.json"), "j57d2283700000000");
        assert_eq!(m.takeoff_prices_project("job.takeoff.json", &bytes), Ok(()));
        assert_eq!(m.message, tf("eg68.learn.done", &[("n", F::N(1.0)), ("job", F::S("Job X".into())), ("fresh", F::N(1.0))]));
        let rec = m.prices.get("names").and_then(|n| n.get("door")).cloned().unwrap_or(Value::Null);
        let o = rec.get("obs").and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(o.len(), 1);
        assert_eq!(jv::str(o.first().and_then(|x| x.get("job"))), Some("j57d2283700000000"));
        assert_eq!(o.first().and_then(|x| x.get("mat")).and_then(Value::as_f64), Some(100_000.0));
        assert!(store.get(PRICES_KEY).is_some(), "the learned job is saved");
        // the same file again: the job's own observation is replaced, not counted twice (fresh 0)
        assert_eq!(m.takeoff_prices_project("job.takeoff.json", &bytes), Ok(()));
        assert_eq!(m.message, tf("eg68.learn.done", &[("n", F::N(1.0)), ("job", F::S("Job X".into())), ("fresh", F::N(0.0))]));
        // a job with plan files uses its own jobKey (the files' hashes)
        let with_files = json!({
            "format": "takeoffcraft-project", "version": 1, "name": "Job Y",
            "files": [{"hash": "c".repeat(64), "name": "c.pdf", "size": 1, "pages": 1}],
            "sheets": {}, "items": [item("i1", "Wall", "linear", "LF", 50_000.0, 20_000.0)],
            "marks": [{"id": "m1", "item": "i1", "sheet": format!("{}:0", "c".repeat(64)), "kind": "linear", "pts": [[0, 0], [10, 0]]}],
        });
        let bytes = serde_json::to_vec(&with_files).unwrap_or_default();
        assert_eq!(m.takeoff_prices_project("job.takeoff.json", &bytes), Ok(()));
        let wall = m.prices.get("names").and_then(|n| n.get("wall")).cloned().unwrap_or(Value::Null);
        let job = wall
            .get("obs")
            .and_then(Value::as_array)
            .and_then(|o| o.first())
            .and_then(|x| x.get("job"))
            .map(|v| jv::to_string(Some(v)))
            .unwrap_or_default();
        let st = cc_takeoff::model::read_project(&with_files).map(|r| r.state).unwrap_or(Value::Null);
        assert_eq!(job, cc_takeoff::learn::job_key(&st));
        // a file that is not JSON and one that is not a project: the message line, nothing remembered
        let before = prices::count(&m.prices);
        assert_eq!(m.takeoff_prices_project("bad.json", b"not json"), Ok(()));
        assert_eq!(m.message, tf("open.notjson", &[("file", F::S("bad.json".into()))]));
        assert_eq!(m.takeoff_prices_project("other.json", b"{\"format\":\"nope\"}"), Ok(()));
        assert!(!m.message.is_empty());
        assert_eq!(prices::count(&m.prices), before);
        // a takeoff with nothing priced and used: the eg68.learn.none line
        let empty = json!({
            "format": "takeoffcraft-project", "version": 1, "name": "Nothing",
            "files": [], "sheets": {}, "items": [item("i1", "Door", "count", "EA", 0.0, 0.0)], "marks": [],
        });
        assert_eq!(m.takeoff_prices_project("nothing.json", &serde_json::to_vec(&empty).unwrap_or_default()), Ok(()));
        assert_eq!(m.message, tf("eg68.learn.none", &[("job", F::S("Nothing".into()))]));
    }

    #[test]
    fn forget_clear_the_off_switch_and_a_damaged_store() {
        let (svc, _mem) = cc_recovery::memory();
        let store = crate::SharedStore::new(svc);
        let saved = store_of(vec![
            ("door", "Door", "count", "EA", vec![obs("j0000000000000001", "2026-01-01T00:00:00.000Z", 100_000.0, 50_000.0, "EA")]),
            ("wall", "Wall", "linear", "LF", vec![obs("j0000000000000002", "2026-01-01T00:00:00.000Z", 50_000.0, 20_000.0, "LF")]),
        ]);
        store.set(PRICES_KEY, &saved.to_string()).expect("the store writes");
        let mut m = TakeoffMode::new("h");
        m.prices_attach(Some(store.clone()));
        assert_eq!(prices::count(&m.prices), 2, "the memory is loaded at the start");
        // open reloads it from the store
        m.prices_open();
        assert!(m.prices_ui.open);
        assert_eq!(prices::count(&m.prices), 2);
        // forget one name, and the store is written back
        m.prices_forget("door");
        assert_eq!(prices::count(&m.prices), 1);
        assert!(store.get(PRICES_KEY).is_some_and(|t| !t.contains("\"door\"") && t.contains("\"wall\"")));
        // change() reloads from the store first: a change made in another window is seen
        let other = store_of(vec![(
            "door",
            "Door",
            "count",
            "EA",
            vec![obs("j0000000000000003", "2026-02-01T00:00:00.000Z", 10_000.0, 0.0, "EA")],
        )]);
        store.set(PRICES_KEY, &other.to_string()).expect("the store writes");
        m.prices_forget("wall");
        assert_eq!(prices::count(&m.prices), 1);
        assert!(m.prices.get("names").and_then(|n| n.get("door")).is_some(), "the other window's record came in");
        // the off switch: off is saved and clear keeps it
        m.prices_toggle(false);
        assert_eq!(m.prices.get("off"), Some(&Value::Bool(true)));
        m.prices_clear();
        assert_eq!(prices::count(&m.prices), 0);
        assert_eq!(m.prices.get("off"), Some(&Value::Bool(true)), "clear keeps the off switch");
        m.prices_toggle(true);
        assert_eq!(m.prices.get("off"), Some(&Value::Bool(false)));
        // a damaged stored value is an empty memory (readStore validates both ways)
        store.set(PRICES_KEY, "{not json").expect("the store writes");
        assert_eq!(prices::count(&m.prices_load()), 0);
        store
            .set(PRICES_KEY, &json!({"v": 2, "names": {"door": {"name": "Door", "type": "count", "unit": "EA", "obs": []}}}).to_string())
            .expect("the store writes");
        assert_eq!(prices::count(&m.prices_load()), 0);
        // without a store the in-window memory is used and nothing is persisted
        let mut plain = TakeoffMode::new("h");
        assert_eq!(plain.prices_load(), prices::empty_store());
        plain.prices = saved.clone();
        assert_eq!(plain.prices_load(), saved);
        plain.prices_toggle(false);
        assert_eq!(plain.prices.get("off"), Some(&Value::Bool(true)));
    }
}

impl TakeoffMode {
    /// The tests' check that a fresh window's memory starts empty without a store (keeps the helper here so the test
    /// reads as one sentence).
    #[cfg(test)]
    fn prices_learn_project_is_noop(&self) -> bool {
        prices::count(&self.prices) == 0
    }
}
