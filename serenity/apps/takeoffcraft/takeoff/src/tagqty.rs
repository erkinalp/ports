//! `tagqty.js` — a tag schedule from the building model as quantities in the takeoff (TakeoffCraft 0.8 SU.915).
//! BimCraft's tag schedule leaves as a CSV; this reads such a CSV (or any CSV with a header row), lets the person pick
//! which column names the line and which holds the number, and turns each distinct name into a typed quantity (the
//! `cadcraft-quantities` file, so it joins the takeoff exactly as CivilCraft's cut and fill do). A file is untrusted.
//!
//! `parse_num`, `read_schedule` → { ok, head, rows } | { ok: false, error }; `guess` → { nameCol, qtyCol, unit, mult };
//! `build` → { ok, skipped, groups, dropped, file } | { ok: false, error }.

use crate::fixedqty::{QTY_FORMAT, QTY_MAX_ITEMS, QTY_VERSION};
use crate::jv::{self, n, s};
use crate::prices::clean;
use serde_json::{Map, Value, json};

pub const MAX_ROWS: usize = 100_000;

/// "1,234.5" · "12.5 m²" · "-3" → a number; anything else None.
pub fn parse_num(v: &str) -> Option<f64> {
    let chars: Vec<char> = v.chars().collect();
    let mut i = 0usize;
    while chars.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    let mut num = String::new();
    if matches!(chars.get(i), Some('+') | Some('-')) {
        num.push(chars.get(i).copied().unwrap_or('+'));
        i += 1;
    }
    let first = chars.get(i).copied();
    if first.is_some_and(|c| c.is_ascii_digit()) {
        while let Some(c) = chars.get(i) {
            if c.is_ascii_digit() || *c == ',' {
                if *c != ',' {
                    num.push(*c);
                }
                i += 1;
            } else {
                break;
            }
        }
        if chars.get(i) == Some(&'.') && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
            num.push('.');
            i += 1;
            while chars.get(i).is_some_and(|c| c.is_ascii_digit()) {
                num.push(chars.get(i).copied().unwrap_or('0'));
                i += 1;
            }
        }
    } else if first == Some('.') && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
        num.push('0');
        num.push('.');
        i += 1;
        while chars.get(i).is_some_and(|c| c.is_ascii_digit()) {
            num.push(chars.get(i).copied().unwrap_or('0'));
            i += 1;
        }
    } else {
        return None;
    }
    while chars.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    // the trailing unit words: [a-zA-Zµ²³/%°"' ]*
    while let Some(c) = chars.get(i) {
        if c.is_ascii_alphabetic() || matches!(c, 'µ' | '²' | '³' | '/' | '%' | '°' | '"' | '\'' | ' ') {
            i += 1;
        } else {
            return None;
        }
    }
    let x = num.parse::<f64>().ok()?;
    if x.is_finite() { Some(x) } else { None }
}

fn err(code: &str) -> Value {
    json!({ "ok": false, "error": code })
}

/// `readSchedule(text)` → { ok, head, rows } | { ok: false, error }.
pub fn read_schedule(text: &str) -> Value {
    let all = crate::library::parse_csv(text);
    let all: Vec<Vec<String>> = all.into_iter().take(MAX_ROWS.saturating_add(1)).collect();
    if all.len() < 2 {
        return err("empty");
    }
    let head: Vec<String> = all.first().map(|h| h.iter().map(|x| clean(x, 80)).collect()).unwrap_or_default();
    if head.iter().filter(|h| !h.is_empty()).count() < 1 {
        return err("header");
    }
    let width = head.len();
    let rows: Vec<Value> = all
        .iter()
        .skip(1)
        .map(|r| Value::Array((0..width).map(|i| Value::String(r.get(i).cloned().unwrap_or_default())).collect()))
        .collect();
    json!({ "ok": true, "head": Value::Array(head.into_iter().map(Value::String).collect()), "rows": Value::Array(rows) })
}

fn rows_of(sched: &Value) -> Vec<Vec<String>> {
    jv::arr(sched.get("rows"))
        .map(|l| {
            l.iter()
                .map(|r| {
                    jv::arr(Some(r)).map(|c| c.iter().map(|x| jv::str(Some(x)).unwrap_or("").to_string()).collect()).unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default()
}
fn head_of(sched: &Value) -> Vec<String> {
    jv::arr(sched.get("head")).map(|l| l.iter().map(|x| jv::str(Some(x)).unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn numeric_share(rows: &[Vec<String>], c: usize) -> f64 {
    let mut n = 0usize;
    let mut k = 0usize;
    for r in rows.iter().take(500) {
        let cell = r.get(c).map(String::as_str).unwrap_or("");
        if !cell.trim().is_empty() {
            k += 1;
            if parse_num(cell).is_some() {
                n += 1;
            }
        }
    }
    if k == 0 { 0.0 } else { n as f64 / k as f64 }
}

fn words_of(h: &str) -> Vec<String> {
    h.split(|c: char| !c.is_ascii_lowercase()).filter(|x| !x.is_empty()).map(str::to_string).collect()
}

/// A first choice the person can change: a column that says tag/mark/type names the line; a mostly numeric column
/// with area, length, volume or qty in its header is the number.
pub fn guess(sched: &Value) -> Value {
    let head = head_of(sched);
    let rows = rows_of(sched);
    let h: Vec<String> = head.iter().map(|x| x.to_lowercase()).collect();
    let is_num: Vec<bool> = (0..head.len()).map(|c| numeric_share(&rows, c) >= 0.9).collect();
    let name_words = ["tag", "mark", "type", "group", "assembly", "class", "name"];
    let mut name_col: Option<usize> = h
        .iter()
        .enumerate()
        .find(|(c, x)| words_of(x).iter().any(|w| name_words.contains(&w.as_str())) && !is_num.get(*c).copied().unwrap_or(false))
        .map(|(c, _)| c);
    if name_col.is_none() {
        name_col = is_num.iter().position(|n| !n);
    }
    let name_col = name_col.unwrap_or(0);
    let qty_words = ["area", "length", "volume", "qty", "quantity", "count", "width", "height", "perimeter", "m2", "m²", "m3", "m³"];
    let qty_col: Option<usize> = h
        .iter()
        .enumerate()
        .find(|(c, x)| *c != name_col && is_num.get(*c).copied().unwrap_or(false) && qty_words.iter().any(|w| x.contains(w)))
        .map(|(c, _)| c);
    let q = qty_col.and_then(|i| h.get(i)).cloned().unwrap_or_default();
    let has_word = |x: &str, w: &str| words_of(x).iter().any(|t| t == w);
    let has_mm = has_word(&q, "mm");
    let unit = if ["volume", "m3", "m³", "cy"].iter().any(|w| q.contains(w)) {
        "m³"
    } else if ["area", "m2", "m²"].iter().any(|w| q.contains(w)) {
        "m²"
    } else if ["length", "width", "height", "perimeter"].iter().any(|w| q.contains(w)) || has_word(&q, "mm") || has_word(&q, "m") {
        "m"
    } else {
        "EA"
    };
    let mult = if has_mm || (["length", "width", "height"].iter().any(|w| q.contains(w)) && unit == "m") { 0.001 } else { 1.0 };
    json!({ "nameCol": name_col, "qtyCol": qty_col.map_or(Value::Null, |c| n(c as f64)), "unit": unit, "mult": n(mult) })
}

/// The Tag schedule dialog's state (`tagqty-ui.js`'s `sched`, `name` and `pick`): the file read, the columns, unit and
/// multiplier the person picked, and the quantities file they make. The words and the window are the UI's.
#[derive(Debug, Clone)]
pub struct Picker {
    pub file: String,
    pub sched: Option<Value>,
    pub name_col: usize,
    pub qty_col: Option<usize>,
    pub unit: String,
    pub mult: f64,
}
impl Default for Picker {
    fn default() -> Self {
        Picker { file: String::new(), sched: None, name_col: 0, qty_col: None, unit: "EA".into(), mult: 1.0 }
    }
}
impl Picker {
    /// `load(file)`: read the schedule and take the guessed columns. On a refusal the old schedule is kept; Err is the
    /// read_schedule error code (`empty` | `header`).
    pub fn load(&mut self, name: &str, text: &str) -> Result<(), String> {
        let s = read_schedule(text);
        if s.get("ok") != Some(&Value::Bool(true)) {
            return Err(s.get("error").and_then(Value::as_str).unwrap_or("empty").to_string());
        }
        let g = guess(&s);
        self.name_col = idx_of(g.get("nameCol")).unwrap_or(0);
        self.qty_col = idx_of(g.get("qtyCol"));
        self.unit = g.get("unit").and_then(Value::as_str).unwrap_or("EA").to_string();
        self.mult = g.get("mult").and_then(Value::as_f64).unwrap_or(1.0);
        self.file = name.to_string();
        self.sched = Some(s);
        Ok(())
    }
    /// `preview()`: the quantities file the current pick would make (None without a schedule).
    pub fn preview(&self, project: &str, made: &str) -> Option<Value> {
        let sched = self.sched.as_ref()?;
        Some(build(sched, self.name_col, self.qty_col, &self.unit, self.mult, project, "", made))
    }
    /// `addNow()`'s reset once the quantities file was imported.
    pub fn clear(&mut self) {
        self.sched = None;
        self.file.clear();
    }
}

/// A column index in `guess`'s JSON (a JS number, so usually a float): a whole, non-negative number → usize.
fn idx_of(v: Option<&Value>) -> Option<usize> {
    let x = jv::num(v)?;
    if !(x >= 0.0 && x.fract() == 0.0 && x <= 9_007_199_254_740_991.0) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let u = x as usize;
    Some(u)
}

/// `name.replace(/\.[^.]+$/, '')`: the file name without its extension (the quantities file's `project`).
pub fn project_of(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if name.get(i.saturating_add(1)..).is_some_and(|rest| !rest.is_empty() && !rest.contains('.')) => {
            name.get(..i).unwrap_or("").to_string()
        }
        _ => name.to_string(),
    }
}

fn slug(v: &str) -> String {
    let k = crate::prices::key_of(v).replace(' ', "-");
    let cut = cc_m3d::js::slice16(&k, 50);
    if cut.is_empty() { "none".to_string() } else { cut }
}

/// `build(sched, { nameCol, qtyCol, unit, mult, project, label })`: the quantities file a schedule makes. `made` is the
/// time written into the file (ISO).
pub fn build(
    sched: &Value,
    name_col: usize,
    qty_col: Option<usize>,
    unit: &str,
    mult: f64,
    project: &str,
    label: &str,
    made: &str,
) -> Value {
    if sched.get("ok") != Some(&Value::Bool(true)) && sched.get("rows").is_none() {
        return err("empty");
    }
    if !crate::units::units_for("fixed").contains(&unit) {
        return err("unit");
    }
    if !(mult.is_finite() && mult > 0.0 && mult < 1e9) {
        return err("mult");
    }
    let head = head_of(sched);
    let rows = rows_of(sched);
    if name_col >= head.len() || qty_col.is_some_and(|q| q >= head.len()) {
        return err("column");
    }
    let mut order: Vec<String> = Vec::new();
    let mut groups: Vec<(String, String, f64, usize)> = Vec::new(); // slug, name, qty, n
    let mut skipped = 0usize;
    for r in &rows {
        let name = clean(r.get(name_col).map(String::as_str).unwrap_or(""), 120);
        let mut q = 1.0f64;
        if let Some(qc) = qty_col {
            let cell = r.get(qc).map(String::as_str).unwrap_or("");
            match parse_num(cell) {
                Some(x) if x >= 0.0 => q = x * mult,
                _ => {
                    if !cell.trim().is_empty() {
                        skipped = skipped.saturating_add(1);
                    }
                    continue;
                }
            }
        }
        let k = slug(&name);
        if let Some(g) = groups.iter_mut().find(|(ks, _, _, _)| *ks == k) {
            g.2 += q;
            g.3 = g.3.saturating_add(1);
        } else {
            order.push(k.clone());
            groups.push((k, name, q, 1));
        }
    }
    let _ = order;
    if groups.is_empty() {
        return err("none");
    }
    let total_groups = groups.len();
    groups.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    groups.truncate(QTY_MAX_ITEMS);
    let label_prefix = if label.is_empty() { String::new() } else { format!("{label}: ") };
    let items: Vec<Value> = groups
        .iter()
        .map(|(k, name, qty, cnt)| {
            let nm = if name.is_empty() { "—".to_string() } else { name.clone() };
            let note = format!("{cnt} {}", if *cnt == 1 { "row" } else { "rows" });
            let mut m = Map::new();
            m.insert("key".into(), s(format!("tags:{k}")));
            m.insert("name".into(), s(format!("{label_prefix}{nm}")));
            m.insert("unit".into(), s(unit));
            m.insert("qty".into(), n(cc_m3d::js::round(*qty * 1e6) / 1e6));
            m.insert("note".into(), s(note));
            Value::Object(m)
        })
        .collect();
    let mut file = Map::new();
    file.insert("format".into(), s(QTY_FORMAT));
    file.insert("version".into(), n(QTY_VERSION));
    file.insert("app".into(), s("Tag schedule"));
    file.insert("project".into(), s(clean(project, 200)));
    file.insert("made".into(), s(made));
    file.insert("items".into(), Value::Array(items));
    json!({ "ok": true, "skipped": n(skipped as f64), "groups": n(groups.len() as f64),
            "dropped": n(total_groups.saturating_sub(QTY_MAX_ITEMS) as f64), "file": Value::Object(file) })
}
