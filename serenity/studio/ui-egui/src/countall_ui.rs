//! `countall-ui.js` — the page side of "Count everything" (0.8 EG.67): box a symbol legend on a sheet, read the
//! symbols and their names from it (rasterized ink + the page's positioned text), count every symbol on every open
//! sheet, review the finds (a match level, a click on a box turns one off) and add them in ONE undo step.
//!
//! The reading and counting are `cc_takeoff::legend` (`group_labels`, `read_legend`, `run_scale`, `search_sheet`),
//! `cc_takeoff::countall` (`decide`, `without`, `plan_items`, `sheet_links`, `run_count_all`, `blank`) and
//! `cc_takeoff::matchbox` (the ink rasters). This module is the JS `mountCountAll` session (`st`) and its `drive`/`api`
//! — the panel is `takeofftools.rs`, the view glue (drag a box, click a find) is `pdfview.rs`.
//!
//! The JS runs its searches in a worker pool (`countall-worker.js`); here `run_job` is synchronous over the sheets and
//! the desktop window runs it on one thread (`spawn_run`) as `runCountAll` does. Not ported from the page side: the
//! `ctx.learn(...)` call after Add (Auto count's local memory, `learn-ui.js`, has no egui counterpart) and the
//! "Same as last job" suggestion (0.8 EG.67's condition sets in `learn-ui.js`, not in this module).

pub use cc_io_takeoff::countall_page::{ReadBox, SheetInput, read_box, run_job, text_pieces};
use cc_takeoff::countall::{self, decide, plan_items, sheet_links, without};
use cc_takeoff::i18n::{F, tf, tn};
use cc_takeoff::jv;
use cc_takeoff::legend::tally;
use cc_takeoff::matchbox::Raster;
use cc_takeoff::model::Takeoff;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// The match-level floor (countall.js `FLOOR`).
pub const FLOOR: f64 = countall::FLOOR;

fn text(v: Option<&Value>) -> String {
    jv::to_string(v)
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// A stable identity of a hit across threshold changes (the JS `off` Set holds the hit objects themselves).
pub fn hit_key(h: &Value) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}",
        text(h.get("entry")),
        text(h.get("sheet")),
        jv::to_string(Some(&json!(num(h, "x")))),
        jv::to_string(Some(&json!(num(h, "y")))),
        jv::to_string(Some(&json!(num(h, "w")))),
        jv::to_string(Some(&json!(num(h, "h")))),
    )
}

/// Where the Count everything session is (the JS `st.phase`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Review,
    Run,
    Results,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Review => "review",
            Phase::Run => "run",
            Phase::Results => "results",
        }
    }
}

/// One Count everything run: its legend, its symbols, and its finds while they are reviewed.
#[derive(Debug, Clone)]
pub struct CountAllUi {
    pub legend_sheet: String,
    pub w: f64,
    pub box_: Value,
    pub entries: Vec<Value>,
    pub phase: Phase,
    pub hits: Vec<Value>,
    pub kept: Vec<Value>,
    /// look-alike symbols: `[ "a|b", n ]`
    pub mixed: Value,
    /// the kept finds a person turned off (by [`hit_key`])
    pub off: BTreeSet<String>,
    pub th: f64,
    pub any_angle: bool,
    pub progress: f64,
    pub at: String,
    pub skipped: usize,
    pub ms: f64,
    /// the live finds' tally: `{ total, bySheet, sheets, all }`
    pub tal: Value,
}

impl CountAllUi {
    /// A new session from a legend read (the JS `open`'s `st` before any run).
    pub fn new(legend_sheet: &str, read: &ReadBox, th: f64) -> CountAllUi {
        CountAllUi {
            legend_sheet: legend_sheet.to_string(),
            w: read.w,
            box_: read.box_.clone(),
            entries: read.entries.clone(),
            phase: Phase::Review,
            hits: Vec::new(),
            kept: Vec::new(),
            mixed: json!([]),
            off: BTreeSet::new(),
            th,
            any_angle: false,
            progress: 0.0,
            at: String::new(),
            skipped: 0,
            ms: 0.0,
            tal: json!({"total": {}, "bySheet": {}, "sheets": [], "all": 0}),
        }
    }

    /// `decideNow()`: the kept finds at this level (mixed-up spots settled by `legend::keep_best`), then the tally of
    /// the ones not turned off.
    pub fn decide_now(&mut self) {
        let th = self.th;
        let f = |_e: &str| th;
        let d = decide(&self.hits, &f);
        self.kept = d.get("kept").and_then(Value::as_array).cloned().unwrap_or_default();
        self.mixed = d.get("mixed").cloned().unwrap_or_else(|| json!([]));
        let live = self.live();
        self.tal = tally(&live);
    }

    /// The kept finds not turned off (`st.live`).
    pub fn live(&self) -> Vec<Value> {
        self.kept.iter().filter(|h| !self.off.contains(&hit_key(h))).cloned().collect()
    }

    /// `level(v)`: a new match level; the finds re-decided (no new search).
    pub fn set_level(&mut self, v: f64) {
        self.th = v.clamp(FLOOR, 1.0);
        if self.phase == Phase::Results {
            self.decide_now();
        }
    }

    /// `choose(list)`: rename or untick the symbols read from the legend.
    pub fn choose(&mut self, list: &[Value]) {
        for c in list {
            let id = c.get("id").and_then(Value::as_str).unwrap_or("");
            let Some(e) = self.entries.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id)) else { continue };
            let problem = e.get("problem").cloned().unwrap_or(Value::Null);
            if !(problem.is_null() || problem == Value::Bool(false)) {
                continue;
            }
            if let Some(name) = c.get("name").and_then(Value::as_str).map(cc_m3d::js::trim).filter(|s| !s.is_empty()) {
                let name = cc_m3d::js::slice16(name, 80).to_string();
                e["name"] = Value::String(name);
            }
            if let Some(on) = c.get("on").and_then(Value::as_bool) {
                e["on"] = Value::Bool(on);
            }
        }
    }

    /// `data.symbols`: the rows of the review (a name, whether it can be searched, why not).
    pub fn symbols(&self) -> Vec<Value> {
        self.entries
            .iter()
            .map(|e| {
                let problem = e.get("problem").cloned().unwrap_or(Value::Null);
                let searchable = problem.is_null() || problem == Value::Bool(false);
                let mut o = Map::new();
                o.insert("id".into(), e.get("id").cloned().unwrap_or(Value::Null));
                o.insert("name".into(), e.get("name").cloned().unwrap_or(Value::Null));
                o.insert("searchable".into(), Value::Bool(searchable));
                if !searchable {
                    o.insert("problem".into(), problem);
                }
                Value::Object(o)
            })
            .collect()
    }

    /// `nameOf(id)`.
    pub fn name_of(&self, id: &str) -> String {
        self.entries
            .iter()
            .find(|e| e.get("id").and_then(Value::as_str) == Some(id))
            .and_then(|e| e.get("name").and_then(Value::as_str))
            .map_or_else(|| id.to_string(), str::to_string)
    }

    /// The symbols that will be counted (on and searchable).
    fn active(&self) -> impl Iterator<Item = &Value> {
        self.entries
            .iter()
            .filter(|e| e.get("on").is_some_and(|v| jv::truthy(Some(v))) && !e.get("problem").is_some_and(|p| jv::truthy(Some(p))))
    }

    /// `runCountAll` finished: the finds, the sheets too large, the duration → the review.
    pub fn apply_run(&mut self, r: &Value) {
        self.hits = r.get("hits").and_then(Value::as_array).cloned().unwrap_or_default();
        self.skipped = r.get("skipped").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
        self.ms = r.get("ms").and_then(Value::as_f64).unwrap_or(0.0);
        self.phase = Phase::Results;
        self.decide_now();
    }

    /// `start()`'s progress callback: the fraction done and the sheet at it.
    pub fn progress(&mut self, f: f64, key: &str) {
        self.progress = f;
        self.at = key.to_string();
    }

    /// `planNow`: the marks a click on Add would make — `[{ entry, name, item, marks, already }]`.
    pub fn plan_now(&self, existing: &[Value], marks: &[Value]) -> Vec<Value> {
        let live = self.live();
        plan_items(&self.entries, &live, existing, marks, 1.0)
    }

    /// `toggleAt(p)`: a click on a find turns it off (or on again). `kept` is searched, as the JS does.
    pub fn toggle_at(&mut self, sheet: &str, p: [f64; 2]) -> bool {
        if self.phase != Phase::Results {
            return false;
        }
        let hit = self.kept.iter().find(|h| {
            text(h.get("sheet")) == sheet
                && p[0] >= num(h, "x")
                && p[0] <= num(h, "x") + num(h, "w")
                && p[1] >= num(h, "y")
                && p[1] <= num(h, "y") + num(h, "h")
        });
        let Some(h) = hit else { return false };
        let k = hit_key(h);
        if !self.off.remove(&k) {
            self.off.insert(k);
        }
        self.decide_now();
        true
    }

    /// `drive.status()`: `{ phase, progress, sheets }` (the window's own shape, before agents.js maps it).
    pub fn status(&self, sheets: usize) -> Value {
        json!({ "phase": self.phase.as_str(), "progress": self.progress, "sheets": sheets })
    }

    /// `drive.summary()`: the counts, per symbol with its sheet links, the look-alikes, the duration, the skipped
    /// sheets. `order` is the open sheets' keys, `title_of` a sheet's title.
    pub fn summary(&self, order: &[String], title_of: &dyn Fn(&str) -> String) -> Option<Value> {
        if self.phase != Phase::Results {
            return None;
        }
        let total = self.tal.get("total").cloned().unwrap_or_else(|| json!({}));
        let sheets = self.tal.get("sheets").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
        let symbols: Vec<Value> = self
            .active()
            .map(|e| {
                let id = text(e.get("id"));
                let links: Vec<Value> = sheet_links(&id, &self.tal, order, title_of)
                    .into_iter()
                    .map(|l| json!({"sheet": l.get("title"), "count": l.get("n")}))
                    .collect();
                json!({
                    "id": id,
                    "name": e.get("name").cloned().unwrap_or(Value::Null),
                    "total": total.get(&id).cloned().unwrap_or_else(|| json!(0)),
                    "sheets": links,
                })
            })
            .collect();
        let mixed: Vec<Value> = self
            .mixed
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .map(|m| {
                let key = m.get(0).and_then(Value::as_str).unwrap_or("");
                let mut parts = key.split('|');
                let a = parts.next().unwrap_or("");
                let b = parts.next().unwrap_or("");
                json!({"a": self.name_of(a), "b": self.name_of(b), "spots": m.get(1).cloned().unwrap_or_else(|| json!(0))})
            })
            .collect();
        Some(json!({
            "level": self.th,
            "total": self.tal.get("all").and_then(Value::as_u64).unwrap_or(0),
            "sheetsWithCounts": sheets,
            "seconds": (self.ms / 100.0).round() / 10.0,
            "skippedLarge": self.skipped,
            "symbols": symbols,
            "lookAlike": mixed,
        }))
    }

    /// `accept(label)`: the kept finds become count marks in ONE undo step (a count item per symbol, an existing
    /// count item of the same name reused, hand marks near a find not doubled). `area` is the current bid area
    /// (`inArea()`). → `{ n, items, out }` (`n` marks, `items` groups), or `None` when the plan is empty (the caller
    /// closes the session).
    pub fn accept(&mut self, tk: &mut Takeoff, label: Option<&str>, area: Option<&str>) -> Result<Option<Value>, String> {
        if self.phase != Phase::Results {
            return Ok(None);
        }
        let existing: Vec<Value> = tk.items().to_vec();
        let marks: Vec<Value> = tk.marks().iter().filter(|m| m.get("kind").and_then(Value::as_str) == Some("count")).cloned().collect();
        let plan = self.plan_now(&existing, &marks);
        if plan.is_empty() {
            return Ok(None);
        }
        let in_area: Option<String> = area.filter(|a| tk.area(a).is_some()).map(str::to_string);
        let mut groups: Vec<Value> = Vec::new();
        let mut n = 0usize;
        for p in &plan {
            let mut list: Vec<Value> = Vec::new();
            for m in p.get("marks").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
                let mut mm = m.clone();
                if let (Some(a), Some(o)) = (in_area.as_deref(), mm.as_object_mut()) {
                    o.insert("area".into(), Value::String(a.to_string()));
                }
                list.push(mm);
            }
            n += list.len();
            let mut g = Map::new();
            match p.get("item").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                Some(id) => {
                    g.insert("item".into(), Value::String(id.to_string()));
                }
                None => {
                    g.insert("create".into(), json!({"name": p.get("name").cloned().unwrap_or(Value::Null)}));
                }
            }
            g.insert("list".into(), Value::Array(list));
            groups.push(Value::Object(g));
        }
        let items = groups.len();
        let label = label.map_or_else(|| tf("eg67.undo", &[("n", F::N(n as f64)), ("items", F::N(items as f64))]), str::to_string);
        let out = tk.add_counted_many(&groups, &label)?;
        // 0.8 SU.811 `ctx.learn(...)`: what the person confirmed teaches Auto count's local memory — each group's
        // legend symbol, its template at the read's working scale, the match level and the marks added
        let runs: Vec<Value> = plan
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let o = out.get(i)?;
                let ids = o.get("ids").and_then(Value::as_array).map_or(0, Vec::len);
                let entry = text(p.get("entry"));
                let e = self.entries.iter().find(|x| text(x.get("id")) == entry)?;
                if ids == 0 || e.get("tpl").is_none() {
                    return None;
                }
                Some(json!({
                    "tpl": e.get("tpl"),
                    "px": self.w,
                    "n": ids,
                    "item": o.get("item"),
                    "th": self.th,
                    "entry": entry,
                }))
            })
            .collect();
        Ok(Some(json!({"n": n, "items": items, "out": out, "runs": runs})))
    }

    /// The one-line status after a run (the JS `eg67.done`).
    pub fn done_line(&self, sheets: usize) -> String {
        tf("eg67.done", &[("n", F::N(self.tal.get("all").and_then(Value::as_u64).unwrap_or(0) as f64)), ("sheets", F::N(sheets as f64))])
    }

    /// The one-line status after reading a legend (`eg67.read`).
    pub fn read_line(&self) -> String {
        let n = self.active().count();
        tn("eg67.read", n as f64)
    }
}

/// A message from the background run to the window.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub enum JobMsg {
    Progress(f64, String),
    Done(Result<Value, String>),
}

/// A running Count everything search (desktop): its messages, polled by the window.
#[cfg(not(target_arch = "wasm32"))]
pub struct Job {
    pub rx: std::sync::mpsc::Receiver<JobMsg>,
    pub sheets: usize,
}

/// Run [`run_job`] on its own thread (as countall-ui.js runs the searches in workers): progress and the result
/// arrive on [`Job::rx`].
#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_run(entries: Vec<Value>, w: f64, legend: Value, any_angle: bool, sheets: Vec<SheetInput>) -> Result<Job, String> {
    let n = sheets.len();
    let (tx, rx) = std::sync::mpsc::channel();
    let tx2 = tx.clone();
    let spawned = std::thread::Builder::new().name("countall".into()).spawn(move || {
        let r = run_job(&entries, w, &legend, any_angle, &sheets, &|f, k| {
            let _ = tx2.send(JobMsg::Progress(f, k.to_string()));
        });
        let _ = tx.send(JobMsg::Done(r));
    });
    match spawned {
        Ok(_) => Ok(Job { rx, sheets: n }),
        Err(e) => Err(e.to_string()),
    }
}

/// The sheet links under a symbol for the review list (`sheetLinks`, in the order the sheets are open), max 40 as
/// the panel shows them.
pub fn links_for(entry_id: &str, tal: &Value, order: &[String], title_of: &dyn Fn(&str) -> String) -> Vec<Value> {
    sheet_links(entry_id, tal, order, title_of).into_iter().take(40).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str) -> Value {
        json!({"id": id, "name": name, "label": name, "tpl": {"w": 2, "h": 2, "data": [0.0, 1.0, 1.0, 0.0]}, "box": {"x": 0, "y": 0, "w": 2, "h": 2}, "problem": null, "on": true})
    }

    fn hit(entry: &str, sheet: &str, x: f64, score: f64) -> Value {
        json!({"entry": entry, "sheet": sheet, "x": x, "y": 0.0, "w": 10.0, "h": 10.0, "score": score, "rot": 0.0, "center": [x + 5.0, 5.0]})
    }

    fn session() -> CountAllUi {
        let read = ReadBox {
            w: 2.0,
            box_: json!({"x": 0, "y": 0, "w": 40, "h": 40}),
            entries: vec![entry("s1", "Door"), entry("s2", "Window")],
            side: "left".into(),
            sheet: "h:0".into(),
        };
        CountAllUi::new("h:0", &read, 0.75)
    }

    #[test]
    fn the_level_and_a_click_turn_finds_off_and_the_tally_follows() {
        let mut st = session();
        st.apply_run(&json!({
            "hits": [hit("s1", "h:0", 0.0, 0.9), hit("s1", "h:1", 50.0, 0.8), hit("s2", "h:0", 100.0, 0.7)],
            "skipped": [], "ms": 1200.0,
        }));
        assert_eq!(st.phase, Phase::Results);
        assert_eq!(st.tal.get("all").and_then(Value::as_u64), Some(2));
        // 0.7 is under the level (0.75): only the two Door finds count
        assert_eq!(st.tal.get("total").and_then(|t| t.get("s1")).and_then(Value::as_f64), Some(2.0));
        // a click on the second find turns it off, a click on the first turns it off and back on
        assert!(st.toggle_at("h:0", [5.0, 5.0]));
        assert_eq!(st.tal.get("all").and_then(Value::as_u64), Some(1));
        assert!(st.toggle_at("h:0", [5.0, 5.0]));
        assert_eq!(st.tal.get("all").and_then(Value::as_u64), Some(2));
        assert!(!st.toggle_at("h:9", [5.0, 5.0]));
        // lowering the level finds the Window; the Door find turned off stays off
        st.toggle_at("h:1", [55.0, 5.0]);
        st.set_level(0.6);
        assert_eq!(st.tal.get("all").and_then(Value::as_u64), Some(2));
        assert_eq!(st.tal.get("total").and_then(|t| t.get("s1")).and_then(Value::as_f64), Some(1.0));
        assert_eq!(st.tal.get("total").and_then(|t| t.get("s2")).and_then(Value::as_f64), Some(1.0));
        let order = vec!["h:0".to_string(), "h:1".to_string()];
        let titled = |k: &str| format!("T-{k}");
        let sum = st.summary(&order, &titled).unwrap_or(Value::Null);
        assert_eq!(sum.get("level"), Some(&json!(0.6)));
        assert_eq!(sum.get("total"), Some(&json!(2)));
        assert_eq!(sum.get("sheetsWithCounts"), Some(&json!(1)), "the only Door find left is on h:0, so one sheet has counts");
        assert_eq!(sum.get("seconds"), Some(&json!(1.2)));
        assert_eq!(sum.get("skippedLarge"), Some(&json!(0)));
        let syms = sum.get("symbols").and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(syms.len(), 2);
        assert_eq!(syms[0].get("name"), Some(&json!("Door")));
        assert_eq!(syms[0].get("total").and_then(Value::as_f64), Some(1.0));
        assert_eq!(syms[0].get("sheets"), Some(&json!([{"sheet": "T-h:0", "count": 1.0}])));
    }

    #[test]
    fn choose_renames_and_untick_and_accept_adds_every_symbol_in_one_undo_step() {
        let mut st = session();
        st.apply_run(&json!({
            "hits": [hit("s1", "h:0", 0.0, 0.9), hit("s1", "h:1", 50.0, 0.8), hit("s2", "h:0", 100.0, 0.9)],
            "skipped": [], "ms": 0.0,
        }));
        st.choose(&[json!({"id": "s1", "name": "  Fire door  "}), json!({"id": "s2", "on": false})]);
        assert_eq!(st.entries[0].get("name"), Some(&json!("Fire door")));
        assert_eq!(st.entries[1].get("on"), Some(&json!(false)));
        let mut tk = Takeoff::default();
        let door = tk.add_item(&serde_json::from_value(json!({"name": "Fire door", "type": "count"})).unwrap()).unwrap().unwrap();
        // the existing count item of the same name is reused; the unticked Window is not counted
        let r = st.accept(&mut tk, None, None).unwrap().unwrap_or(Value::Null);
        assert_eq!(r.get("n"), Some(&json!(2)));
        assert_eq!(r.get("items"), Some(&json!(1)));
        assert_eq!(tk.marks().len(), 2);
        assert!(tk.marks().iter().all(|m| m.get("item").and_then(Value::as_str) == Some(door.as_str())));
        assert_eq!(tk.undo().as_deref(), Some("Count everything: 2 marks on 1 items"), "eg67.undo's literal wording");
        assert!(tk.marks().is_empty());
        // the takeoff's marks keep `{x, y}` points, which is what the JS panel hands planItems too (`model.state.marks`):
        // countall.js reads `m.pts[0][0]`, so from the panel the near-hand-mark check reads undefined in 0.16 as well
        // and a second Add would put the same marks down again; the array-point form is the engine's own tested path
        st.phase = Phase::Results;
        let plan = st.plan_now(tk.items(), tk.marks());
        assert_eq!(plan.len(), 1, "the Door symbol again, its hand-mark check inert on object points");
        assert_eq!(plan[0].get("marks").and_then(Value::as_array).map(Vec::len), Some(2));
    }

    #[test]
    fn a_new_symbol_makes_a_count_item_and_plan_items_dedups_array_points() {
        let mut st = session();
        st.apply_run(&json!({
            "hits": [hit("s1", "h:0", 0.0, 0.9), hit("s2", "h:0", 100.0, 0.9)],
            "skipped": [], "ms": 0.0,
        }));
        let mut tk = Takeoff::default();
        let door = tk.add_item(&serde_json::from_value(json!({"name": "Door", "type": "count"})).unwrap()).unwrap().unwrap();
        // a hand mark of Door at (5, 5) sits inside the first find (hull 0..10, 0..10)
        tk.add_marks(&door, &[json!({"sheet": "h:0", "pts": [[5.0, 5.0]]})], None, Some("count")).unwrap();
        // plan_items reads points as arrays (countall.js `m.pts[0][0]`); the takeoff's marks keep `{x, y}`, which is
        // what the JS panel passes too (`model.state.marks`), so from the panel the near-hand-mark check reads
        // undefined in 0.16 and both finds are added; the array form is the engine's own oracle-tested path
        let plan = st.plan_now(tk.items(), tk.marks());
        assert_eq!(plan.len(), 2);
        assert_eq!(plan[0].get("already").and_then(Value::as_f64), Some(0.0));
        let as_arrays = vec![json!({"item": door, "sheet": "h:0", "pts": [[5.0, 5.0]]})];
        let plan2 = st.plan_now(tk.items(), &as_arrays);
        assert_eq!(plan2[0].get("already").and_then(Value::as_f64), Some(1.0), "the hand mark near a find is not doubled");
        assert_eq!(plan2[0].get("marks").and_then(Value::as_array).map(Vec::len), Some(0));
        let r = st.accept(&mut tk, Some("Assistant: count everything (legend)"), None).unwrap().unwrap_or(Value::Null);
        assert_eq!(r.get("n"), Some(&json!(2)));
        assert_eq!(r.get("items"), Some(&json!(2)));
        let window = tk.items().iter().find(|i| i.get("name").and_then(Value::as_str) == Some("Window")).cloned().unwrap_or(Value::Null);
        assert_eq!(window.get("type").and_then(Value::as_str), Some("count"));
        assert_eq!(tk.marks().len(), 3);
        // undo the Count everything step only: the hand mark is back and the Window item is gone
        assert_eq!(tk.undo().as_deref(), Some("Assistant: count everything (legend)"));
        assert_eq!(tk.marks().len(), 1);
        assert!(tk.items().iter().all(|i| i.get("name").and_then(Value::as_str) != Some("Window")));
    }
}
