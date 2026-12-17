//! `modeltakeoff/panel.js` — the model takeoff panel's state and the data it shows, without a DOM (0.11 MT.1).
//!
//! The JS panel (`mountModelPanel(root, host)`) builds DOM nodes, but everything it puts in them is plain state and plain
//! numbers. This module is that half: [`PanelState`] holds the fields the JS keeps (`by`, `units`, `name`, `filter`,
//! `rows`, `pick`, `touched`, `sel`, `show3d`), and its methods do what the panel's closures do:
//!
//!   PanelState::new(model, fileName, units, view3d)   the defaults: by 'type', imperial unless 'metric', name from the file stem
//!   regroup(model)       rows = groupRows(model, { by }), every row picked, no selection
//!   shown_indices(t)     the rows `filter` keeps (category label, type and storey, case-insensitive)
//!   file(t, app, made)   the 'cadcraft-quantities' document for the picked rows (null when nothing is picked)
//!   add_file(...)        file() only when it fits MAX_ITEMS (what the Add button hands the host)
//!   hue / color_of / css the one-colour-per-row palette and its `rgb(...)` text
//!   paint(model)         the colours, hidden elements and lit elements for the 3D view (`view.update`)
//!   picked_part(id, t)   a click on a part: its rows, the next one after the selected row (a layered wall has several)
//!   select_row(id, focus, t)  pick a row; clear the filter when the row is hidden; returns whether to focus the view
//!   render_view(model, host, t)  every string, count and cell the panel draws (in the JS render order)
//!   csv_text / openings_text / csv_name / openings_name / stem  the CSV buttons
//!
//! `t(key, vars)` is the host's words function, called in the same order as the JS `render()` so a stub returning the
//! key and its vars pins the whole message sequence. Spec gaps, both in [`fmt`] (the JS `toLocaleString`): the host's
//! locale is not threaded through (en-US grouping and decimal point are used, as the JS tests run), and the JS rounds
//! the shortest decimal text of the number (ECMA-402 `halfExpand`), which is what [`fmt`] does.

use serde_json::{Value, json};

use crate::jv;
use crate::model_rows::{
    BY, MAX_ITEMS, compare, group_label, kind_units, openings_csv, openings_schedule, quantities_file, row_label, rows_csv, size_text,
};

/// The numeric columns in the table, in order.
pub const COLS: [&str; 5] = ["length", "side", "plan", "slope", "volume"];
/// The origin label every quantity gets unless the host names its app.
pub const DEFAULT_APP: &str = "Model";
/// The MIME type the panel's `download()` gives both CSV files.
pub const CSV_MIME: &str = "text/csv;charset=utf-8";

/// A value as a key under JS `Map` / `Set` SameValueZero for the primitives an element id or row id can be.
fn id_key(v: Option<&Value>) -> String {
    match v {
        None => "u".to_string(),
        Some(Value::Null) => "z".to_string(),
        Some(Value::Bool(b)) => format!("b:{b}"),
        Some(Value::Number(x)) => format!("n:{}", jv::num_str(x.as_f64().unwrap_or(f64::NAN))),
        Some(Value::String(s)) => format!("s:{s}"),
        Some(v) => format!("o:{}", jv::stringify(v)),
    }
}

fn row_id(r: &Value) -> String {
    jv::to_string(r.get("id"))
}

/// `String(fileName || '').replace(/\.[^.]+$/, '')`: the file name without its last extension.
pub fn base_name(file_name: &str) -> String {
    match file_name.rfind('.') {
        Some(p) if p + 1 < file_name.len() => file_name.get(..p).unwrap_or(file_name).to_string(),
        _ => file_name.to_string(),
    }
}

/// The drawable elements of a read model: those with a mesh that are not a room (`IfcSpace`).
pub fn drawable_elements(model: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for e in model.get("elements").and_then(Value::as_array).cloned().unwrap_or_default() {
        let has_mesh = jv::truthy(e.get("mesh"));
        let is_space = e.get("cls").and_then(Value::as_str) == Some("IfcSpace");
        if has_mesh && !is_space {
            out.push(e);
        }
    }
    out
}

/// The one-colour-per-row palette: `hue(i)` → [r, g, b] in 0..1, the golden-angle hue of row `i`.
pub fn hue(i: usize) -> [f64; 3] {
    let h = (((i as f64) * 137.508) % 360.0) / 60.0;
    let c = 0.55 * (1.0 - (2.0f64 * 0.54 - 1.0).abs());
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = 0.54 - c / 2.0;
    let table: [[f64; 3]; 6] = [[c, x, 0.0], [x, c, 0.0], [0.0, c, x], [0.0, x, c], [x, 0.0, c], [c, 0.0, x]];
    let idx = (h.floor() as usize) % 6;
    let s = table[idx];
    [s[0] + m, s[1] + m, s[2] + m]
}

/// `colorOf(rowIndex)`: the colour of a row by its position in `state.rows`.
pub fn color_of(row_index: usize) -> [f64; 3] {
    hue(row_index)
}

/// `css(c)`: `rgb(r,g,b)` with each channel `Math.round(x * 255)`.
pub fn css(c: [f64; 3]) -> String {
    format!(
        "rgb({},{},{})",
        jv::num_str(cc_m3d::js::round(c[0] * 255.0)),
        jv::num_str(cc_m3d::js::round(c[1] * 255.0)),
        jv::num_str(cc_m3d::js::round(c[2] * 255.0))
    )
}

fn group_int(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*c);
    }
    out
}

fn inc_int(int: &mut Vec<u8>, frac: &mut Vec<u8>) {
    let mut i = frac.len();
    while i > 0 {
        i -= 1;
        if frac[i] == b'9' {
            frac[i] = b'0';
        } else {
            frac[i] += 1;
            return;
        }
    }
    let mut j = int.len();
    while j > 0 {
        j -= 1;
        if int[j] == b'9' {
            int[j] = b'0';
        } else {
            int[j] += 1;
            return;
        }
    }
    int.insert(0, b'1');
}

/// `v.toLocaleString(locale, { maximumFractionDigits: v >= 100 ? 1 : 2 })` in en-US: grouping commas, at most one
/// decimal for values from 100 up and two below it, trailing zeros dropped, `halfExpand` on the shortest decimal.
pub fn fmt(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v == f64::INFINITY {
        return "∞".to_string();
    }
    if v == f64::NEG_INFINITY {
        return "-∞".to_string();
    }
    let neg = v.is_sign_negative();
    let max_digits = if v >= 100.0 { 1usize } else { 2usize };
    let s = jv::num_str(v.abs());
    let (mant, exp): (String, i32) = match s.find(['e', 'E']) {
        Some(p) => (s.get(..p).unwrap_or("0").to_string(), s.get(p + 1..).unwrap_or("0").parse().unwrap_or(0)),
        None => (s.clone(), 0),
    };
    let (int_raw, frac_raw) = match mant.find('.') {
        Some(p) => (mant.get(..p).unwrap_or("0").to_string(), mant.get(p + 1..).unwrap_or("").to_string()),
        None => (mant, String::new()),
    };
    let all: Vec<u8> = format!("{int_raw}{frac_raw}").bytes().filter(|b| b.is_ascii_digit()).collect();
    let dot_pos: i32 = int_raw.chars().count() as i32 + exp;
    let (mut int_s, frac_s): (String, String) = if dot_pos <= 0 {
        let zeros = usize::try_from(-dot_pos).unwrap_or(0);
        let mut f = "0".repeat(zeros);
        f.push_str(&String::from_utf8_lossy(&all));
        ("0".to_string(), f)
    } else {
        let d = usize::try_from(dot_pos).unwrap_or(0);
        let (i_digits, f_digits) = if all.len() >= d {
            (all.get(..d).unwrap_or(&[]).to_vec(), all.get(d..).unwrap_or(&[]).to_vec())
        } else {
            let mut i = all.clone();
            while i.len() < d {
                i.push(b'0');
            }
            (i, Vec::new())
        };
        (String::from_utf8_lossy(&i_digits).to_string(), String::from_utf8_lossy(&f_digits).to_string())
    };
    if int_s.is_empty() {
        int_s = "0".to_string();
    }
    let mut int_chars: Vec<u8> = int_s.bytes().collect();
    while int_chars.len() > 1 && int_chars.first() == Some(&b'0') {
        int_chars.remove(0);
    }
    let mut frac_chars: Vec<u8> = frac_s.bytes().collect();
    if frac_chars.len() > max_digits {
        let up = frac_chars.get(max_digits).copied().unwrap_or(b'0') >= b'5';
        frac_chars.truncate(max_digits);
        if up {
            inc_int(&mut int_chars, &mut frac_chars);
        }
    }
    while frac_chars.last() == Some(&b'0') {
        frac_chars.pop();
    }
    let int_text = String::from_utf8_lossy(&int_chars);
    let frac_text = String::from_utf8_lossy(&frac_chars);
    format!("{}{}{}{}", if neg { "-" } else { "" }, group_int(&int_text), if frac_text.is_empty() { "" } else { "." }, frac_text)
}

fn kind_unit(units: &str, k: &str) -> (&'static str, f64) {
    let table = kind_units(units);
    let arr = table.first().map(|(_, a)| *a).unwrap_or([("EA", 1.0); 6]);
    let idx = match k {
        "count" => 0,
        "length" => 1,
        "side" => 2,
        "plan" => 3,
        "slope" => 4,
        "volume" => 5,
        _ => 0,
    };
    arr[idx]
}

/// The panel's state: the fields the JS `state` object holds plus the file stem it derives from the file name.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelState {
    pub by: String,
    pub units: String,
    pub name: String,
    pub base: String,
    pub filter: String,
    pub rows: Vec<Value>,
    /// Row ids, in JS `Set` insertion order.
    pub pick: Vec<String>,
    pub touched: bool,
    pub sel: Option<String>,
    pub show3d: bool,
}

/// The fields of a `view.update({ colors, hidden, lit })` call, computed from the state.
#[derive(Debug, Clone, PartialEq)]
pub struct Paint {
    /// element id → [r, g, b] 0..1, in drawable order.
    pub colors: Vec<(Value, [f64; 3])>,
    pub hidden: Vec<Value>,
    /// The selected row's element ids, or None when no row is selected.
    pub lit: Option<Vec<Value>>,
}

/// One cell of a row: empty (the category has no such number), none (`—`), or a measured value.
#[derive(Debug, Clone, PartialEq)]
pub enum CellView {
    Empty,
    None { title: String },
    Value { kind: &'static str, text: String, title: Option<String>, shown: String, why: Vec<String> },
}

/// One line of the table: a category heading or a row.
#[derive(Debug, Clone, PartialEq)]
pub enum BodyRow {
    Head { group: String, colspan: usize },
    Row(RowView),
}

/// A row of the table (`tr[data-mt-row]`).
#[derive(Debug, Clone, PartialEq)]
pub struct RowView {
    pub id: String,
    /// Position in `state.rows` (the colour index).
    pub index: usize,
    pub selected: bool,
    pub picked: bool,
    pub aria_pick: String,
    pub label: String,
    pub size: Option<String>,
    pub storey: Option<String>,
    pub boxes_text: Option<String>,
    pub from_file: Option<String>,
    pub count: String,
    pub cells: Vec<CellView>,
}

/// The functions and values of the host the panel is shown in.
pub struct Host<'a> {
    /// The file the person opened ('Tower 60 percent.rvt').
    pub file_name: &'a str,
    /// `{ kind: 'rvt', release, boxes, fabric, elements }` when a converter stood between the file and the model.
    pub source: Option<&'a Value>,
    /// `Some(false)` when the reader could not cut openings out of walls (said in the panel).
    pub booleans: Option<bool>,
    /// The takeoff's typed quantities now.
    pub existing: &'a [Value],
    /// Model names already in the takeoff.
    pub names: &'a [String],
    /// The origin label on every quantity (default 'Model').
    pub app: Option<&'a str>,
    /// What `quantitiesFile` writes as `made`.
    pub made: &'a str,
}

/// Everything the panel's `render()` computes: strings already through `t`, counts, table lines and button states.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderView {
    pub shown: Vec<usize>,
    pub elements: f64,
    pub file: Option<Value>,
    pub n: usize,
    pub over: bool,
    pub cmp: Option<Value>,
    pub names: Vec<String>,
    pub all_on: bool,
    pub some_on: bool,
    pub boxes: f64,
    pub drawable: usize,
    pub capped: usize,
    pub body: Vec<BodyRow>,
    pub summary: String,
    pub source_note: Option<String>,
    pub boxes_note: Option<String>,
    pub booleans_note: Option<String>,
    pub name_label: String,
    pub by_label: String,
    pub by_labels: Vec<(String, String)>,
    pub units_label: String,
    pub units_options: Vec<(String, String)>,
    pub filter_label: String,
    pub name_help: String,
    pub view_show_label: Option<String>,
    pub capped_note: Option<String>,
    pub lit_note: Option<String>,
    pub how: String,
    pub compare_visible: bool,
    pub compare_text: Option<String>,
    pub compare_changes: Vec<String>,
    pub compare_more: Option<String>,
    pub compare_gone_text: Option<String>,
    pub compare_gone: Vec<String>,
    pub compare_gone_more: Option<String>,
    pub pick_all_label: String,
    pub header_label: String,
    pub count_label: String,
    pub column_labels: Vec<String>,
    pub count_text: String,
    pub count_warn: bool,
    pub csv_label: String,
    pub openings_label: Option<String>,
    pub add_label: String,
    pub close_label: String,
    pub csv_enabled: bool,
    pub openings_available: bool,
    pub add_enabled: bool,
    pub drawable_exists: bool,
    pub show3d: bool,
}

impl PanelState {
    /// `mountModelPanel`'s defaults, then the first `regroup` (the JS state's starting values).
    pub fn new(model: &Value, file_name: &str, units: &str, view3d: bool) -> PanelState {
        let base = base_name(file_name);
        let mut s = PanelState {
            by: "type".to_string(),
            units: if units == "metric" { "metric" } else { "imperial" }.to_string(),
            name: base.clone(),
            base,
            filter: String::new(),
            rows: Vec::new(),
            pick: Vec::new(),
            touched: false,
            sel: None,
            show3d: view3d,
        };
        s.regroup(model);
        s
    }

    /// `regroup()`: rows by the current `by`, every row picked, selection cleared.
    pub fn regroup(&mut self, model: &Value) {
        self.rows = crate::model_rows::group_rows(model, &self.by);
        self.pick = self.rows.iter().map(row_id).collect();
        self.sel = None;
    }

    /// `shown()`: indices of the rows `filter` keeps.
    pub fn shown_indices(&self, t: &dyn Fn(&str, &Value) -> String) -> Vec<usize> {
        let f = self.filter.trim().to_lowercase();
        let mut out: Vec<usize> = Vec::new();
        for (i, r) in self.rows.iter().enumerate() {
            if f.is_empty() {
                out.push(i);
                continue;
            }
            let text = format!("{} {} {}", group_label(r, t), jv::to_string(r.get("type")), jv::to_string(r.get("storey"))).to_lowercase();
            if text.contains(&f) {
                out.push(i);
            }
        }
        out
    }

    pub fn is_picked(&self, id: &str) -> bool {
        self.pick.iter().any(|x| x == id)
    }

    /// A row checkbox: add or remove the row from the pick, and mark the state touched.
    pub fn set_pick(&mut self, id: &str, on: bool) {
        let pos = self.pick.iter().position(|x| x == id);
        match (on, pos) {
            (true, None) => self.pick.push(id.to_string()),
            (false, Some(i)) => {
                self.pick.remove(i);
            }
            _ => {}
        }
        self.touched = true;
    }

    /// The heading checkbox: set or clear every shown row, and mark the state touched.
    pub fn pick_all(&mut self, on: bool, shown: &[usize]) {
        for &i in shown {
            if let Some(r) = self.rows.get(i) {
                let id = row_id(r);
                let pos = self.pick.iter().position(|x| *x == id);
                match (on, pos) {
                    (true, None) => self.pick.push(id),
                    (false, Some(j)) => {
                        self.pick.remove(j);
                    }
                    _ => {}
                }
            }
        }
        self.touched = true;
    }

    /// `file()`: the quantities file for the picked rows, or null when nothing is picked.
    pub fn file(&self, t: &dyn Fn(&str, &Value) -> String, app: Option<&str>, made: &str) -> Value {
        if self.pick.is_empty() {
            return Value::Null;
        }
        let trimmed = self.name.trim();
        let project = if !trimmed.is_empty() { trimmed } else { self.base.as_str() };
        let app = app.filter(|s| !s.is_empty()).unwrap_or(DEFAULT_APP);
        let pick: Vec<String> = self.pick.clone();
        let p = |id: &str| pick.iter().any(|x| x == id);
        quantities_file(&self.rows, t, &self.units, Some(&p), project, app, made)
    }

    /// The Add button: `file()` only when it fits one quantities file, else None.
    pub fn add_file(&self, t: &dyn Fn(&str, &Value) -> String, app: Option<&str>, made: &str) -> Option<Value> {
        let f = self.file(t, app, made);
        if f.is_null() {
            return None;
        }
        let n = f.get("items").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
        if n as f64 > MAX_ITEMS {
            return None;
        }
        Some(f)
    }

    /// `paint()`: the element colours, the hidden elements and the lit elements the JS sends to `view.update`.
    pub fn paint(&self, model: &Value) -> Paint {
        let drawable = drawable_elements(model);
        let mut row_of: Vec<(String, Vec<String>)> = Vec::new();
        for r in &self.rows {
            let rid = row_id(r);
            for id in r.get("ids").and_then(Value::as_array).cloned().unwrap_or_default() {
                let k = id_key(Some(&id));
                match row_of.iter_mut().find(|(kk, _)| *kk == k) {
                    Some((_, list)) => list.push(rid.clone()),
                    None => row_of.push((k, vec![rid.clone()])),
                }
            }
        }
        let sel_row = self.sel.as_ref().and_then(|sid| self.rows.iter().find(|r| row_id(r) == *sid));
        let lit: Option<Vec<Value>> = sel_row.map(|r| r.get("ids").and_then(Value::as_array).cloned().unwrap_or_default());
        let sel_id = sel_row.map(row_id);
        let mut colors: Vec<(Value, [f64; 3])> = Vec::new();
        let mut hidden: Vec<Value> = Vec::new();
        for e in &drawable {
            let key = id_key(e.get("id"));
            let ids: Vec<String> = row_of
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, l)| l.iter().filter(|id| self.is_picked(id)).cloned().collect())
                .unwrap_or_default();
            if ids.is_empty() {
                hidden.push(e.get("id").cloned().unwrap_or(Value::Null));
                continue;
            }
            let chosen = match (&sel_id, ids.iter().any(|id| sel_id.as_deref() == Some(id.as_str()))) {
                (Some(sid), true) => sid.clone(),
                _ => ids.first().cloned().unwrap_or_default(),
            };
            let idx = self.rows.iter().position(|r| row_id(r) == chosen).unwrap_or(0);
            colors.push((e.get("id").cloned().unwrap_or(Value::Null), color_of(idx)));
        }
        Paint { colors, hidden, lit }
    }

    /// Rows an element belongs to that are still picked, in row order.
    fn picked_rows_of(&self, element_id: Option<&Value>) -> Vec<String> {
        let key = id_key(element_id);
        let mut out: Vec<String> = Vec::new();
        for r in &self.rows {
            let rid = row_id(r);
            if !self.is_picked(&rid) {
                continue;
            }
            let has = r.get("ids").and_then(Value::as_array).cloned().unwrap_or_default().iter().any(|id| id_key(Some(id)) == key);
            if has {
                out.push(rid);
            }
        }
        out
    }

    /// `pickedPart(id)`: a click on a part picks the row after the selected one among its rows (wrapping).
    pub fn picked_part(&mut self, element_id: Option<&Value>, t: &dyn Fn(&str, &Value) -> String) -> Option<String> {
        if element_id.is_none_or(|v| v.is_null()) {
            self.select_row(None, false, t);
            return None;
        }
        let rows = self.picked_rows_of(element_id);
        if rows.is_empty() {
            self.select_row(None, false, t);
            return None;
        }
        let at = self.sel.as_ref().and_then(|s| rows.iter().position(|r| r == s));
        let next = match at {
            Some(i) => rows.get((i + 1) % rows.len()).cloned(),
            None => rows.first().cloned(),
        };
        self.select_row(next.as_deref(), false, t);
        self.sel.clone()
    }

    /// `select(id, { focus })`: select a row if it exists; clear the filter when it hides the row. Returns whether the
    /// caller should focus the 3D view on the row (`state.sel && focus`).
    pub fn select_row(&mut self, id: Option<&str>, focus: bool, t: &dyn Fn(&str, &Value) -> String) -> bool {
        let valid = id.filter(|i| self.rows.iter().any(|r| row_id(r) == *i));
        self.sel = valid.map(str::to_string);
        if self.sel.is_some() {
            let shown = self.shown_indices(t);
            let hidden = match &self.sel {
                Some(s) => !shown.iter().any(|&i| self.rows.get(i).map(row_id).as_deref() == Some(s.as_str())),
                None => false,
            };
            if hidden {
                self.filter.clear();
            }
        }
        self.sel.is_some() && focus
    }

    /// The ids the 3D view focuses when the selected row's line is clicked (`view.focus`).
    pub fn focus_ids(&self) -> Option<Vec<Value>> {
        let sid = self.sel.as_ref()?;
        self.rows.iter().find(|r| row_id(r) == *sid).map(|r| r.get("ids").and_then(Value::as_array).cloned().unwrap_or_default())
    }

    /// `stem()`: the file name the CSV downloads are called after.
    pub fn stem(&self) -> String {
        let trimmed = self.name.trim();
        let chosen = if !trimmed.is_empty() {
            trimmed
        } else if !self.base.is_empty() {
            self.base.as_str()
        } else {
            "model"
        };
        let cleaned: String = chosen.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-' || *c == ' ').collect();
        let collapsed = cleaned.trim().split_whitespace().collect::<Vec<_>>().join("-");
        let sliced = cc_m3d::js::slice16(&collapsed, 60);
        if sliced.is_empty() { "model".to_string() } else { sliced }
    }

    pub fn csv_name(&self) -> String {
        format!("{}-takeoff.csv", self.stem())
    }

    pub fn openings_name(&self) -> String {
        format!("{}-openings.csv", self.stem())
    }

    /// `csv()`: the picked rows as CSV text.
    pub fn csv_text(&self, t: &dyn Fn(&str, &Value) -> String) -> String {
        let picked: Vec<Value> = self.rows.iter().filter(|r| self.is_picked(&row_id(r))).cloned().collect();
        rows_csv(&picked, t, &self.units)
    }

    /// `openingsCsv()`: the door and window schedule as CSV text.
    pub fn openings_text(&self, model: &Value, t: &dyn Fn(&str, &Value) -> String) -> String {
        openings_csv(&openings_schedule(model), t, &self.units)
    }

    /// `render()`'s computed content. Calls `t` in the same order as the JS render.
    pub fn render_view(&self, model: &Value, host: &Host, t: &dyn Fn(&str, &Value) -> String) -> RenderView {
        let shown = self.shown_indices(t);
        let elements_arr = model.get("elements").and_then(Value::as_array).cloned().unwrap_or_default();
        let spaces = model.get("spaces").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let elements = elements_arr.len() as f64 - spaces;
        let file_value = self.file(t, host.app, host.made);
        let file = if file_value.is_null() { None } else { Some(file_value) };
        let n = file.as_ref().and_then(|f| f.get("items")).and_then(Value::as_array).map(Vec::len).unwrap_or(0);
        let cmp = file.as_ref().map(|f| compare(host.existing, f));
        let over = (n as f64) > MAX_ITEMS;
        let mut names: Vec<String> = Vec::new();
        for x in host.names {
            if !x.is_empty() && !names.contains(x) {
                names.push(x.clone());
            }
        }
        let all_on = !shown.is_empty() && shown.iter().all(|&i| self.rows.get(i).is_some_and(|r| self.is_picked(&row_id(r))));
        let some_on = shown.iter().any(|&i| self.rows.get(i).is_some_and(|r| self.is_picked(&row_id(r))));
        let boxes = elements_arr.iter().filter(|e| jv::truthy(e.get("box"))).count() as f64;
        let drawable = drawable_elements(model);
        let capped = drawable.iter().filter(|e| jv::truthy(e.get("capped"))).count();
        let has_drawable = !drawable.is_empty();

        // The table body: built before the heading in the JS, so the `t` calls come in that order.
        let mut body: Vec<BodyRow> = Vec::new();
        let mut last: Option<String> = None;
        for &i in &shown {
            let Some(r) = self.rows.get(i) else { continue };
            let g = group_label(r, t);
            if self.by != "class" && last.as_deref() != Some(g.as_str()) {
                body.push(BodyRow::Head { group: g.clone(), colspan: 3 + COLS.len() });
                last = Some(g.clone());
            }
            let rtype = r.get("type");
            let type_truthy = jv::truthy(rtype);
            let pick_name = if type_truthy { jv::to_string(rtype) } else { g.clone() };
            let aria_pick = t("mt.pick.row", &json!({ "name": pick_name }));
            let label = if self.by == "class" {
                g.clone()
            } else if type_truthy {
                jv::to_string(rtype)
            } else {
                t(if self.by == "material" || self.by == "layer" { "mt.material.none" } else { "mt.type.none" }, &Value::Null)
            };
            let size_val = r.get("size");
            let size = if size_val.is_some_and(|s| jv::truthy(Some(s))) {
                Some(size_text(size_val.unwrap_or(&Value::Null), &self.units))
            } else {
                None
            };
            let storey_val = r.get("storey");
            let storey = if jv::truthy(storey_val) { Some(jv::to_string(storey_val)) } else { None };
            let boxes_val = r.get("boxes");
            let boxes_text = if jv::truthy(boxes_val) {
                Some(t(
                    "mt.row.boxes",
                    &json!({
                        "n": boxes_val.and_then(Value::as_f64).unwrap_or(0.0),
                        "of": r.get("count").and_then(Value::as_f64).unwrap_or(0.0),
                    }),
                ))
            } else {
                None
            };
            let kinds: Vec<String> =
                r.get("kinds").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|k| jv::to_string(Some(k))).collect();
            let mut from = 0.0f64;
            for k in &kinds {
                from += r.get("q").and_then(|q| q.get(k.as_str())).and_then(|a| a.get("file")).and_then(Value::as_f64).unwrap_or(0.0);
            }
            let from_file = if from != 0.0 { Some(t("mt.row.file", &Value::Null)) } else { None };
            let count = r.get("count").and_then(Value::as_f64).unwrap_or(0.0);
            let mut cells: Vec<CellView> = Vec::new();
            for k in COLS {
                if !kinds.iter().any(|x| x == k) {
                    cells.push(CellView::Empty);
                    continue;
                }
                let a = r.get("q").and_then(|q| q.get(k));
                let counted = a.and_then(|a| a.get("counted")).and_then(Value::as_f64).unwrap_or(0.0);
                if !jv::truthy(Some(&jv::n(counted))) {
                    cells.push(CellView::None { title: t("mt.cell.none", &Value::Null) });
                    continue;
                }
                let sum = a.and_then(|a| a.get("sum")).and_then(Value::as_f64).unwrap_or(0.0);
                let (unit, f) = kind_unit(&self.units, k);
                let text = format!("{} {}", fmt(sum * f), unit);
                let mut why: Vec<String> = Vec::new();
                let have = counted.min(count);
                if have < count {
                    why.push(t("mt.note.some", &json!({ "n": have, "of": count })));
                }
                let rough = a.and_then(|a| a.get("rough")).and_then(Value::as_f64).unwrap_or(0.0);
                if jv::truthy(Some(&jv::n(rough))) {
                    why.push(t("mt.note.rough", &json!({ "n": rough })));
                }
                let layered = a.and_then(|a| a.get("layered")).and_then(Value::as_f64).unwrap_or(0.0);
                if jv::truthy(Some(&jv::n(layered))) {
                    why.push(t("mt.note.layer", &json!({ "n": layered })));
                }
                let open = r.get("open").and_then(Value::as_f64).unwrap_or(0.0);
                if k == "volume" && jv::truthy(Some(&jv::n(open))) {
                    why.push(t("mt.note.open", &json!({ "n": open })));
                }
                let shown_text = if why.is_empty() { text.clone() } else { format!("{text} *") };
                let title = if why.is_empty() { None } else { Some(why.join(" ")) };
                cells.push(CellView::Value { kind: k, text, title, shown: shown_text, why });
            }
            body.push(BodyRow::Row(RowView {
                id: row_id(r),
                index: i,
                selected: self.sel.as_deref() == Some(row_id(r).as_str()),
                picked: self.is_picked(&row_id(r)),
                aria_pick,
                label,
                size,
                storey,
                boxes_text,
                from_file,
                count: fmt(count),
                cells,
            }));
        }

        let pick_all_label = t("mt.pick.all", &Value::Null);
        let header_label = t(
            match self.by.as_str() {
                "class" => "mt.col.category",
                "material" | "layer" => "mt.col.material",
                _ => "mt.col.type",
            },
            &Value::Null,
        );
        let count_label = t("mt.col.count", &Value::Null);
        let mut column_labels: Vec<String> = Vec::new();
        for k in COLS {
            column_labels.push(t(&format!("mt.col.{k}"), &Value::Null));
        }

        let summary = t(
            "mt.summary",
            &json!({
                "file": host.file_name,
                "n": jv::n(elements),
                "rooms": jv::n(spaces),
                "levels": model.get("storeys").and_then(Value::as_array).map(Vec::len).unwrap_or(0),
                "schema": model.get("schema").cloned().unwrap_or(Value::Null),
            }),
        );
        let src = host.source.filter(|s| s.get("kind").and_then(Value::as_str) == Some("rvt"));
        let source_note = src.map(|s| {
            let fabric = jv::truthy(s.get("fabric"));
            let release = s.get("release").filter(|v| jv::truthy(Some(v))).cloned().unwrap_or(Value::from(""));
            t(
                if fabric { "mt.rvt.note" } else { "mt.rvt.nofabric" },
                &json!({
                    "release": release,
                    "n": s.get("elements").cloned().unwrap_or(Value::Null),
                    "boxes": s.get("boxes").cloned().unwrap_or(Value::Null),
                }),
            )
        });
        let boxes_note = if jv::truthy(Some(&jv::n(boxes))) { Some(t("mt.boxes.note", &json!({ "n": boxes }))) } else { None };
        let booleans_note = if host.booleans == Some(false) { Some(t("mt.openings.note", &Value::Null)) } else { None };

        let name_label = t("mt.name", &Value::Null);
        let by_label = t("mt.by", &Value::Null);
        let mut by_labels: Vec<(String, String)> = Vec::new();
        for b in BY {
            by_labels.push((b.to_string(), t(&format!("mt.by.{b}"), &Value::Null)));
        }
        let units_label = t("mt.units", &Value::Null);
        let units_options = vec![
            ("imperial".to_string(), t("mt.units.imperial", &Value::Null)),
            ("metric".to_string(), t("mt.units.metric", &Value::Null)),
        ];
        let filter_label = t("mt.filter", &Value::Null);
        let name_help = t("mt.name.help", &Value::Null);
        let view_show_label = if has_drawable { Some(t("mt.view.show", &Value::Null)) } else { None };
        let show_view = self.show3d && has_drawable;
        let capped_note = if show_view && capped > 0 { Some(t("mt.view.cap", &json!({ "n": capped }))) } else { None };
        let sel_row = self.sel.as_ref().and_then(|sid| self.rows.iter().find(|r| row_id(r) == *sid));
        let lit_note = if show_view && self.sel.is_some() {
            sel_row.map(|r| {
                t(
                    "mt.view.lit",
                    &json!({
                        "name": row_label(r, t, &self.units),
                        "n": r.get("ids").and_then(Value::as_array).map(Vec::len).unwrap_or(0),
                    }),
                )
            })
        } else {
            None
        };
        let how = t("mt.how", &Value::Null);

        let mut compare_visible = false;
        let mut compare_text: Option<String> = None;
        let mut compare_changes: Vec<String> = Vec::new();
        let mut compare_more: Option<String> = None;
        let mut compare_gone_text: Option<String> = None;
        let mut compare_gone: Vec<String> = Vec::new();
        let mut compare_gone_more: Option<String> = None;
        if let Some(c) = &cmp {
            let updated = c.get("updated").and_then(Value::as_f64).unwrap_or(0.0);
            let same = c.get("same").and_then(Value::as_f64).unwrap_or(0.0);
            let gone_all: Vec<String> =
                c.get("gone").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|v| jv::to_string(Some(v))).collect();
            if updated != 0.0 || same != 0.0 || !gone_all.is_empty() {
                compare_visible = true;
                compare_text = Some(t(
                    "mt.compare",
                    &json!({
                        "added": c.get("added").cloned().unwrap_or(Value::from(0)),
                        "updated": c.get("updated").cloned().unwrap_or(Value::from(0)),
                        "same": c.get("same").cloned().unwrap_or(Value::from(0)),
                    }),
                ));
                let changes = c.get("changes").and_then(Value::as_array).cloned().unwrap_or_default();
                for ch in changes.iter().take(8) {
                    let from = format!(
                        "{} {}",
                        fmt(ch.get("from").and_then(Value::as_f64).unwrap_or(f64::NAN)),
                        jv::to_string(ch.get("unitFrom"))
                    );
                    let to = format!("{} {}", fmt(ch.get("to").and_then(Value::as_f64).unwrap_or(f64::NAN)), jv::to_string(ch.get("unit")));
                    compare_changes.push(t(
                        "mt.compare.change",
                        &json!({
                            "name": ch.get("name").cloned().unwrap_or(Value::Null),
                            "from": from,
                            "to": to,
                        }),
                    ));
                }
                if changes.len() > 8 {
                    compare_more = Some(t("mt.more", &json!({ "n": changes.len() - 8 })));
                }
                if !gone_all.is_empty() {
                    compare_gone_text = Some(t("mt.compare.gone", &json!({ "n": gone_all.len() })));
                    compare_gone = gone_all.iter().take(8).cloned().collect();
                    if gone_all.len() > 8 {
                        compare_gone_more = Some(t("mt.more", &json!({ "n": gone_all.len() - 8 })));
                    }
                }
            }
        }

        let count_text = if over {
            t("mt.over", &json!({ "n": n, "max": MAX_ITEMS }))
        } else {
            t("mt.count", &json!({ "n": n, "rows": self.pick.len() }))
        };
        let csv_label = t("mt.csv", &Value::Null);
        let openings_available = !openings_schedule(model).is_empty();
        let openings_label = if openings_available { Some(t("mt.csv.openings", &Value::Null)) } else { None };
        let add_label = t("mt.add", &Value::Null);
        let close_label = t("mt.close", &Value::Null);

        RenderView {
            shown,
            elements,
            file,
            n,
            over,
            cmp,
            names,
            all_on,
            some_on,
            boxes,
            drawable: drawable.len(),
            capped,
            body,
            summary,
            source_note,
            boxes_note,
            booleans_note,
            name_label,
            by_label,
            by_labels,
            units_label,
            units_options,
            filter_label,
            name_help,
            view_show_label,
            capped_note,
            lit_note,
            how,
            compare_visible,
            compare_text,
            compare_changes,
            compare_more,
            compare_gone_text,
            compare_gone,
            compare_gone_more,
            pick_all_label,
            header_label,
            count_label,
            column_labels,
            count_text,
            count_warn: over,
            csv_label,
            openings_label,
            add_label,
            close_label,
            csv_enabled: n > 0,
            openings_available,
            add_enabled: n > 0 && !over,
            drawable_exists: has_drawable,
            show3d: self.show3d,
        }
    }
}
