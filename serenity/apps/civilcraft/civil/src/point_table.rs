//! point-table.js (0.11): the survey points of a project as a table — the observable API over the project's points:
//! `get` / `at` / `x` / `y` / `z` / `name` / `desc`, the name views (`names`, `name_set`, `where_name`,
//! `indexes_where_name`, `index_of_name`, `count_with_z`), the project-file rows (`rows`, `block_rows_json`,
//! `block_rows_pretty`) and the edits (`append`, `set_row`, `remove_at`, `insert_at`, `truncate`, `set_xy`, `get_xy`).
//! The JS file's typed-array blocks, `BlockWriter` / `pointBlocks` Worker transfer and the `freeze` / `thaw` autosave
//! hooks are storage details of the page Worker; the blocks here are BLOCK-row slices of the same table.

use crate::js::{jnum, len16, num_to_string, truthy};
use crate::points::Pt;
use crate::project::js_stringify;
use serde_json::{Value, json};
use std::collections::BTreeMap;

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
            let items: Vec<String> =
                o.iter().map(|(k, x)| format!("{}{}: {}", pad(indent + 1), json_str(k), js_pretty(x, indent + 1))).collect();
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
        if i < 0 {
            return None;
        }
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
                    format!(
                        "[\n   {},\n   {},\n   {},\n   {},\n   {}\n  ]",
                        json_str(&p.n),
                        num_text(p.x),
                        num_text(p.y),
                        z,
                        json_str(&p.d)
                    )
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
    /// `freeze()`: hold the rows as they are now — the autosave writes its blocks a few at a time while other work goes
    /// on, so an edit after a freeze must not change what the token holds. In the JS the blocks are marked frozen and a
    /// row edit copies the block it changes; here the token is a copy of the table.
    pub fn freeze(&self) -> PointTable {
        self.clone()
    }
    /// `thaw(token)`: the JS marks the frozen blocks mutable again, so the next edit changes them in place (the token
    /// is no longer a snapshot). Here tokens are copies, so nothing is released and the token stays as it was.
    pub fn thaw(&mut self, _token: &PointTable) {}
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

// --------------------------------------------------------------------- the open Worker's blocks (BlockWriter / pointBlocks)
/// A block the `BlockWriter` closed: `n` rows; `x`, `y`, `z` (z NaN = no elevation); `d` codes into the writer's
/// dict; the names joined in `nj` with their UTF-16 offsets `no` (`no[n]` is the end); the block references
/// (row index, value) in `bk`.
#[derive(Clone, Debug, Default)]
pub struct Block {
    pub n: usize,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
    pub d: Vec<u32>,
    pub nj: String,
    pub no: Vec<u32>,
    pub bk: Vec<(usize, Value)>,
}

/// The open Worker's blocks as `pointBlocks` sends them: `{ dict, blocks, count }` (`PointTable.fromParts` takes them
/// over).
#[derive(Clone, Debug, Default)]
pub struct Parts {
    pub dict: Vec<String>,
    pub blocks: Vec<Block>,
    pub count: usize,
}

impl Parts {
    /// The buffers `transferList` hands to `postMessage` — here their byte lengths, block by block: x, y and z
    /// (8 bytes a row), d (4) and no (4 a row plus one).
    pub fn transfer_lengths(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for b in &self.blocks {
            out.push(b.n * 8);
            out.push(b.n * 8);
            out.push(b.n * 8);
            out.push(b.n * 4);
            out.push((b.n + 1) * 4);
        }
        out
    }
    /// The parts as JSON (`z` NaN as null, the arrays as number arrays, `bk` as a flat `[index, value, …]` list).
    pub fn to_json(&self) -> Value {
        let nums = |v: &[f64]| Value::Array(v.iter().map(|x| if x.is_nan() { Value::Null } else { jnum(*x) }).collect());
        let blocks: Vec<Value> = self
            .blocks
            .iter()
            .map(|b| {
                let mut bk: Vec<Value> = Vec::new();
                for (k, v) in &b.bk {
                    bk.push(jnum(*k as f64));
                    bk.push(v.clone());
                }
                json!({
                    "n": jnum(b.n as f64), "x": nums(&b.x), "y": nums(&b.y), "z": nums(&b.z),
                    "d": b.d.iter().map(|c| jnum(f64::from(*c))).collect::<Vec<_>>(),
                    "nj": b.nj,
                    "no": b.no.iter().map(|o| jnum(f64::from(*o))).collect::<Vec<_>>(),
                    "bk": bk
                })
            })
            .collect();
        json!({ "dict": self.dict.iter().map(|s| Value::String(s.clone())).collect::<Vec<_>>(), "blocks": blocks, "count": jnum(self.count as f64) })
    }
}

/// `BlockWriter`: rows written one at a time into blocks of BLOCK rows for `PointTable::from_parts` (the open Worker).
/// Descriptions go into one dictionary (`dict`), the names of a block are joined (`nj` with `no` offsets).
pub struct BlockWriter {
    dict: Vec<String>,
    dmap: BTreeMap<String, u32>,
    blocks: Vec<Block>,
    count: usize,
    n: usize,
    x: Vec<f64>,
    y: Vec<f64>,
    z: Vec<f64>,
    d: Vec<u32>,
    nm: Vec<String>,
    bk: Vec<(usize, Value)>,
}

impl Default for BlockWriter {
    fn default() -> Self {
        BlockWriter::new()
    }
}

impl BlockWriter {
    pub fn new() -> BlockWriter {
        let mut w = BlockWriter {
            dict: Vec::new(),
            dmap: BTreeMap::new(),
            blocks: Vec::new(),
            count: 0,
            n: 0,
            x: Vec::new(),
            y: Vec::new(),
            z: Vec::new(),
            d: Vec::new(),
            nm: Vec::new(),
            bk: Vec::new(),
        };
        w.open();
        w
    }
    fn open(&mut self) {
        self.n = 0;
        self.x = vec![0.0; BLOCK];
        self.y = vec![0.0; BLOCK];
        self.z = vec![0.0; BLOCK];
        self.d = vec![0u32; BLOCK];
        self.nm = vec![String::new(); BLOCK];
        self.bk = Vec::new();
    }
    /// `add(x, y, z, name, desc, blk)`: z NaN = no elevation, blk the raw block reference (None = undefined); a full
    /// block closes at once.
    pub fn add(&mut self, x: f64, y: f64, z: f64, name: &str, desc: &str, blk: Option<&Value>) {
        let k = self.n;
        if k < BLOCK {
            self.x[k] = x;
            self.y[k] = y;
            self.z[k] = z;
            self.nm[k] = name.to_string();
        }
        let c = match self.dmap.get(desc) {
            Some(c) => *c,
            None => {
                let c = self.dict.len() as u32;
                self.dict.push(desc.to_string());
                self.dmap.insert(desc.to_string(), c);
                c
            }
        };
        if k < BLOCK {
            self.d[k] = c;
        }
        if let Some(b) = blk {
            self.bk.push((k, b.clone()));
        }
        self.count += 1;
        self.n += 1;
        if self.n == BLOCK {
            self.close();
        }
    }
    /// `close()`: the open rows become a block (nothing when empty) and a new open block starts.
    pub fn close(&mut self) {
        let n = self.n.min(BLOCK);
        if n == 0 {
            return;
        }
        let mut no: Vec<u32> = vec![0; n + 1];
        let mut off: u32 = 0;
        for k in 0..n {
            no[k] = off;
            off = off.saturating_add(u32::try_from(len16(&self.nm[k])).unwrap_or(u32::MAX));
        }
        no[n] = off;
        let nj: String = self.nm[..n].concat();
        self.blocks.push(Block {
            n,
            x: self.x[..n].to_vec(),
            y: self.y[..n].to_vec(),
            z: self.z[..n].to_vec(),
            d: self.d[..n].to_vec(),
            nj,
            no,
            bk: std::mem::take(&mut self.bk),
        });
        self.open();
    }
    /// `done()`: the open block closed; `{ dict, blocks, count }`.
    pub fn done(mut self) -> Parts {
        self.close();
        Parts { dict: self.dict, blocks: self.blocks, count: self.count }
    }
}

/// `pointBlocks(cols)`: the Worker's point columns (`count`, `x`, `y`, `z`, `names` and `descs` as arrays or joined by
/// NUL, `blk` as flat `[index, value, …]` pairs) written into blocks — the rows kept as they were read.
pub fn point_blocks(cols: &Value) -> Parts {
    let nums = |k: &str| -> Vec<f64> {
        cols.get(k).and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default()
    };
    let strs = |k: &str| -> Vec<String> {
        match cols.get(k) {
            Some(Value::Array(a)) => a.iter().map(|v| crate::js::to_js_string(v)).collect(),
            Some(Value::String(s)) => s.split('\u{0}').map(|s| s.to_string()).collect(),
            _ => Vec::new(),
        }
    };
    let x = nums("x");
    let y = nums("y");
    let z = nums("z");
    let names = strs("names");
    let descs = strs("descs");
    let mut blk_map: BTreeMap<usize, Value> = BTreeMap::new();
    let blk_arr = cols.get("blk").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut i = 0usize;
    while i + 1 < blk_arr.len() {
        if let Some(k) = blk_arr[i].as_f64()
            && k.is_finite()
            && k >= 0.0
        {
            blk_map.insert(k as usize, blk_arr[i + 1].clone());
        }
        i += 2;
    }
    let count = cols.get("count").and_then(Value::as_f64).unwrap_or(0.0);
    let count = if count.is_finite() && count > 0.0 { count as usize } else { 0 };
    let mut w = BlockWriter::new();
    for i in 0..count {
        let name = if count > 0 { names.get(i).map(|s| s.as_str()).unwrap_or("") } else { "" };
        let desc = if count > 0 { descs.get(i).map(|s| s.as_str()).unwrap_or("") } else { "" };
        w.add(
            x.get(i).copied().unwrap_or(f64::NAN),
            y.get(i).copied().unwrap_or(f64::NAN),
            z.get(i).copied().unwrap_or(f64::NAN),
            name,
            desc,
            blk_map.get(&i),
        );
    }
    w.done()
}

impl PointTable {
    /// `PointTable.fromParts({ dict, blocks })`: the Worker's blocks as a table.
    pub fn from_parts(parts: &Parts) -> PointTable {
        let mut pts: Vec<Pt> = Vec::with_capacity(parts.count);
        for b in &parts.blocks {
            let bk: BTreeMap<usize, Value> = b.bk.iter().cloned().collect();
            for k in 0..b.n {
                let s = b.no.get(k).copied().unwrap_or(0) as i64;
                let e = b.no.get(k + 1).copied().unwrap_or(0) as i64;
                let n = crate::js::slice16_range(&b.nj, s, Some(e));
                let d = parts.dict.get(b.d.get(k).copied().unwrap_or(u32::MAX) as usize).cloned().unwrap_or_default();
                let z = b.z.get(k).copied().filter(|v| !v.is_nan());
                pts.push(Pt {
                    n,
                    x: b.x.get(k).copied().unwrap_or(f64::NAN),
                    y: b.y.get(k).copied().unwrap_or(f64::NAN),
                    z,
                    d,
                    blk: bk.get(&k).cloned(),
                });
            }
        }
        PointTable::from_points(pts)
    }
}
