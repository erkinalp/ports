//! point-table.js (0.11): the survey points of a project as a table — the observable API over the project's points:
//! `get` / `at` / `x` / `y` / `z` / `name` / `desc`, the name views (`names`, `name_set`, `where_name`,
//! `indexes_where_name`, `index_of_name`, `count_with_z`), the project-file rows (`rows`, `block_rows_json`,
//! `block_rows_pretty`) and the edits (`append`, `set_row`, `remove_at`, `insert_at`, `truncate`, `set_xy`, `get_xy`).
//! The JS file's typed-array blocks, `BlockWriter` / `pointBlocks` Worker transfer and the `freeze` / `thaw` autosave
//! hooks are storage details of the page Worker; the blocks here are BLOCK-row slices of the same table.

use crate::js::{jnum, num_to_string, truthy};
use crate::points::Pt;
use crate::project::js_stringify;
use serde_json::{Value, json};

/// Rows a block (`BLOCK`).
pub const BLOCK: usize = 4096;
/// The most rows a builder block keeps before it is split (`MAX_BLOCK`).
pub const MAX_BLOCK: usize = 2 * BLOCK;

#[derive(Clone, Debug, Default)]
pub struct PointTable {
    points: Vec<Pt>,
    pub version: u64,
}

fn num_text(v: f64) -> String {
    if v.is_finite() { num_to_string(v) } else { "null".to_string() }
}

fn json_str(s: &str) -> String {
    js_stringify(&Value::String(s.to_string()))
}

fn blk_truthy(p: &Pt) -> Option<&Value> {
    p.blk.as_ref().filter(|b| truthy(Some(b)))
}

/// `rowOf(p)`: the project file's row `[n, x, y, z, d(, blk)]` (blk only when truthy).
pub fn row_of(p: &Pt) -> Value {
    if let Some(blk) = blk_truthy(p) {
        json!([p.n.clone(), jnum(p.x), jnum(p.y), p.z.map_or(Value::Null, jnum), p.d.clone(), blk.clone()])
    } else {
        json!([p.n.clone(), jnum(p.x), jnum(p.y), p.z.map_or(Value::Null, jnum), p.d.clone()])
    }
}

/// `JSON.stringify(v, null, 1)` (one-space indent) for the pretty block rows.
fn js_pretty(v: &Value, indent: usize) -> String {
    let pad = |n: usize| " ".repeat(n);
    match v {
        Value::Array(a) => {
            if a.is_empty() {
                return "[]".to_string();
            }
            let items: Vec<String> = a.iter().map(|x| format!("{}{}", pad(indent + 1), js_pretty(x, indent + 1))).collect();
            format!("[\n{}\n{}]", items.join(",\n"), pad(indent))
        }
        Value::Object(o) => {
            if o.is_empty() {
                return "{}".to_string();
            }
            let items: Vec<String> = o
                .iter()
                .map(|(k, x)| format!("{}{}: {}", pad(indent + 1), json_str(k), js_pretty(x, indent + 1)))
                .collect();
            format!("{{\n{}\n{}}}", items.join(",\n"), pad(indent))
        }
        _ => js_stringify(v),
    }
}

impl PointTable {
    /// `PointTable.from(points)`: a table of these point rows (version 0).
    pub fn from_points(points: Vec<Pt>) -> PointTable {
        PointTable { points, version: 0 }
    }
    /// `t.length` / `t.count`.
    pub fn count(&self) -> usize {
        self.points.len()
    }
    /// The rows as the Rust points (read-only).
    pub fn points(&self) -> &[Pt] {
        &self.points
    }
    /// `t.get(i)`: the row, or None out of range.
    pub fn get(&self, i: i64) -> Option<Pt> {
        if i < 0 { return None; }
        self.points.get(usize::try_from(i).ok()?).cloned()
    }
    /// `t.at(i)`: `Math.trunc(i) || 0`, a negative index from the end.
    pub fn at(&self, i: f64) -> Option<Pt> {
        let t = if i.is_finite() { i.trunc() } else { 0.0 };
        let t = if t == 0.0 { 0.0 } else { t };
        let mut idx = t as i64;
        if idx < 0 {
            idx = idx.saturating_add(self.points.len() as i64);
        }
        self.get(idx)
    }
    /// `t.x(i)` (NaN out of range).
    pub fn x(&self, i: usize) -> f64 {
        self.points.get(i).map_or(f64::NAN, |p| p.x)
    }
    /// `t.y(i)`.
    pub fn y(&self, i: usize) -> f64 {
        self.points.get(i).map_or(f64::NAN, |p| p.y)
    }
    /// `t.z(i)`: the elevation, None when the point has none.
    pub fn z(&self, i: usize) -> Option<f64> {
        self.points.get(i).and_then(|p| p.z)
    }
    /// `t.name(i)`.
    pub fn name(&self, i: usize) -> Option<String> {
        self.points.get(i).map(|p| p.n.clone())
    }
    /// `t.desc(i)`.
    pub fn desc(&self, i: usize) -> Option<String> {
        self.points.get(i).map(|p| p.d.clone())
    }
    /// `t.countWithZ()`: how many points have an elevation.
    pub fn count_with_z(&self) -> usize {
        self.points.iter().filter(|p| p.z.is_some()).count()
    }
    /// `*t.names()`: the names in order.
    pub fn names(&self) -> Vec<String> {
        self.points.iter().map(|p| p.n.clone()).collect()
    }
    /// `t.nameSet()`: the distinct names, in first-seen order.
    pub fn name_set(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for p in &self.points {
            if !out.contains(&p.n) {
                out.push(p.n.clone());
            }
        }
        out
    }
    /// `t.indexOfName(n)`: the first row named n, or -1.
    pub fn index_of_name(&self, n: &str) -> i64 {
        self.points.iter().position(|p| p.n == n).map_or(-1, |i| i as i64)
    }
    /// `t.whereName(fn)`: the points whose name fn says yes to, as objects.
    pub fn where_name(&self, f: &dyn Fn(&str) -> bool) -> Vec<Pt> {
        self.points.iter().filter(|p| f(&p.n)).cloned().collect()
    }
    /// `t.indexesWhereName(fn)`: the row indexes whose name fn says yes to.
    pub fn indexes_where_name(&self, f: &dyn Fn(&str) -> bool) -> Vec<usize> {
        self.points.iter().enumerate().filter(|(_, p)| f(&p.n)).map(|(i, _)| i).collect()
    }
    /// `t.toArray()` / `t.toJSON()`.
    pub fn to_array(&self) -> Vec<Pt> {
        self.points.clone()
    }
    /// `t.rows()`: every row as the project file writes it.
    pub fn rows(&self) -> Vec<Value> {
        self.points.iter().map(row_of).collect()
    }
    /// The number of blocks (BLOCK rows each, the last partial).
    pub fn block_count(&self) -> usize {
        self.points.len().div_ceil(BLOCK)
    }
    /// The row range of block `b` (`[start, end)`; end capped to the count).
    pub fn block_range(&self, b: usize) -> (usize, usize) {
        let s = (b.saturating_mul(BLOCK)).min(self.points.len());
        let e = s.saturating_add(BLOCK).min(self.points.len());
        (s, e)
    }
    /// `t.blockRowsJSON(b)`: the rows of block b as compact JSON (`JSON.stringify(rows)` text), numbers as JS writes
    /// them, non-finite as null, a truthy blk appended.
    pub fn block_rows_json(&self, b: usize) -> String {
        let (s, e) = self.block_range(b);
        let mut parts: Vec<String> = Vec::new();
        for p in self.points.get(s..e).unwrap_or(&[]) {
            let z = match p.z {
                Some(v) if v.is_finite() => num_text(v),
                _ => "null".to_string(),
            };
            let mut row = format!("[{},{},{},{},{}", json_str(&p.n), num_text(p.x), num_text(p.y), z, json_str(&p.d));
            if let Some(blk) = blk_truthy(p) {
                row.push(',');
                row.push_str(&js_stringify(blk));
            }
            row.push(']');
            parts.push(row);
        }
        format!("[{}]", parts.join(","))
    }
    /// `t.blockRowsPretty(b, fix)`: the rows of block b as the project file's pretty print writes them (one string a
    /// row), `fix` applied to the rows carrying a blk.
    pub fn block_rows_pretty(&self, b: usize, fix: Option<&dyn Fn(String) -> String>) -> Vec<String> {
        let (s, e) = self.block_range(b);
        self.points
            .get(s..e)
            .unwrap_or(&[])
            .iter()
            .map(|p| {
                if blk_truthy(p).is_some() {
                    let row = row_of(p);
                    let text = js_pretty(&row, 0).replace('\n', "\n  ");
                    fix.map_or(text.clone(), |f| f(text))
                } else {
                    let z = match p.z {
                        Some(v) if v.is_finite() => num_text(v),
                        _ => "null".to_string(),
                    };
                    format!("[\n   {},\n   {},\n   {},\n   {},\n   {}\n  ]", json_str(&p.n), num_text(p.x), num_text(p.y), z, json_str(&p.d))
                }
            })
            .collect()
    }
    /// `t.append(points)`: the rows added at the end; one version step.
    pub fn append(&mut self, points: &[Pt]) {
        self.points.extend_from_slice(points);
        self.version = self.version.saturating_add(1);
    }
    /// `t.setRow(i, p)`: the row replaced; one version step.
    pub fn set_row(&mut self, i: usize, p: Pt) {
        if let Some(slot) = self.points.get_mut(i) {
            *slot = p;
            self.version = self.version.saturating_add(1);
        }
    }
    /// `t.removeAt(idx)` (ascending, distinct): the rows removed, in order, as a table of their own (version 1).
    pub fn remove_at(&mut self, idx: &[usize]) -> PointTable {
        let mut gone: Vec<Pt> = Vec::new();
        let mut keep: Vec<Pt> = Vec::with_capacity(self.points.len().saturating_sub(idx.len()));
        let mut j = 0usize;
        for (i, p) in self.points.iter().enumerate() {
            if j < idx.len() && idx[j] == i {
                gone.push(p.clone());
                j += 1;
            } else {
                keep.push(p.clone());
            }
        }
        self.points = keep;
        self.version = self.version.saturating_add(1);
        PointTable { points: gone, version: 1 }
    }
    /// `t.insertAt(idx, rows)` (ascending final indexes): the rows put back (the inverse of `remove_at`).
    pub fn insert_at(&mut self, idx: &[usize], rows: &PointTable) {
        if idx.is_empty() {
            return;
        }
        if idx.first().is_some_and(|&i| i >= self.points.len()) {
            self.append(&rows.points);
            return;
        }
        let total = self.points.len().saturating_add(idx.len());
        let mut out: Vec<Pt> = Vec::with_capacity(total);
        let (mut j, mut ri, mut oi) = (0usize, 0usize, 0usize);
        for pos in 0..total {
            if j < idx.len() && idx[j] == pos {
                if let Some(p) = rows.points.get(ri) {
                    out.push(p.clone());
                }
                ri += 1;
                j += 1;
            } else if let Some(p) = self.points.get(oi) {
                out.push(p.clone());
                oi += 1;
            }
        }
        self.points = out;
        self.version = self.version.saturating_add(1);
    }
    /// `t.truncate(n)`: keep the first n rows; one version step when it cuts.
    pub fn truncate(&mut self, n: usize) {
        if n < self.points.len() {
            self.points.truncate(n);
            self.version = self.version.saturating_add(1);
        }
    }
    /// `t.setXY(xs, ys)`: every row's x and y; one version step.
    pub fn set_xy(&mut self, xs: &[f64], ys: &[f64]) {
        for (i, p) in self.points.iter_mut().enumerate() {
            p.x = xs.get(i).copied().unwrap_or(f64::NAN);
            p.y = ys.get(i).copied().unwrap_or(f64::NAN);
        }
        self.version = self.version.saturating_add(1);
    }
    /// `t.getXY()`: every row's x and y, copied.
    pub fn get_xy(&self) -> (Vec<f64>, Vec<f64>) {
        (self.points.iter().map(|p| p.x).collect(), self.points.iter().map(|p| p.y).collect())
    }
}
