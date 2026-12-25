//! tables-cad.js (CadCraft 0.16.0, ORS.1): CadCraft's side of tables, the part that stands alone. The table engine
//! (tables.js: `cleanTable`, `layout`, `pack`, `unpack`, `fromFileTable`, `toFileTable`, `display`, `toCsv`, ...) is **not in the
//! Rust tree**, so everything that needs a table record is not ported. Ported here:
//!
//! - what tells a table reference apart: [`TABLE_APP`], [`is_table_block_name`] (`BLOCK_RE`), [`strs_of`], [`pack_head`]
//!   (the one function of tables.js that `isTable` reads), [`is_table`];
//! - the block that draws a table: [`free_block`], [`table_drawn_by_us`], [`rect_loop`], [`with_piece0`], [`matrix_of`];
//! - tables other programs wrote: the ACAD_TABLE style object ([`style_object`]), the placement a DWG table or a DXF table
//!   carries ([`dwg_table_placement`] is the first half of `dwgTableFields`, [`dxf_table_placement`] the first half of
//!   `dxfTableFields`), the table style of a DWG file turned into `fromFileTable`'s `styles` ([`file_styles_for_dwg_table`], the
//!   first half of `recordFromDwg`), the DXF groups turned into the file-table model that `fromFileTable` takes
//!   ([`file_table_from_dxf`], `recordFromDxf` up to that call), [`strip_handles`], [`hk`], [`fnv`];
//!
//! Not ported (they stand on tables.js): `tableOf`, `tablesOf`, `findTable`, `tableEntities`, `writeTable`, `addTable`,
//! `setTable`, `editTable`, `refreshTables`, `tableGeo`, `cellAtPoint`, `cellCorners`, `tableCsv`, `tableShown`, the grips,
//! `tablesHook` / `installTablesHook` (they also stand on `Doc.editHooks`), `adoptFileTables`, `dwgTableEntity`, `dwgTableFields`
//! (second half), `recordFromDwg` / `recordFromDxf` (second half), `tableSummary`, `setFieldEvaluator`.

use std::collections::HashSet;

use cc_cad::Obj;
use cc_cad::doc::Block;
use cc_cad::entity::{Entity, Geo, num};
use cc_cad::js;
use serde_json::{Map, Value, json};

use crate::geom::{M, m_mul, m_rotate, m_scale, m_translate};

pub const TABLE_APP: &str = "CADCRAFT_TABLE";

/// `BLOCK_RE`, `/^\*[TU]\d+$/i`: an R12 DXF gives every unnamed block the letter U.
pub fn is_table_block_name(name: &str) -> bool {
    let mut ch = name.chars();
    ch.next() == Some('*') && matches!(ch.next(), Some('T' | 't' | 'U' | 'u')) && {
        let rest = ch.as_str();
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
    }
}

/// `strsOf(items)`: the text of every 1000 item.
pub fn strs_of(items: Option<&Value>) -> Vec<String> {
    items
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let p = x.as_array()?;
                    (js::to_number(p.first()?) == 1000.0).then(|| p.get(1).map_or_else(|| "undefined".to_string(), js::to_js_string))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What the head string of a packed record says (tables.js `packHead`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackHead {
    pub pieces: u64,
    pub length: u64,
    pub check: String,
}
/// tables.js `packHead(strings)`: `CCT1:H:<pieces>:<length>:<check>` (1-4, 1-9 digits, 1-8 of 0-9 a-z), the first string that matches.
pub fn pack_head(strings: &[String]) -> Option<PackHead> {
    strings.iter().find_map(|s| {
        let rest = s.strip_prefix("CCT1:H:")?;
        let mut it = rest.split(':');
        let (a, b, c) = (it.next()?, it.next()?, it.next()?);
        let digits = |t: &str, lo: usize, hi: usize| (lo..=hi).contains(&t.len()) && t.bytes().all(|x| x.is_ascii_digit());
        if it.next().is_some()
            || !digits(a, 1, 4)
            || !digits(b, 1, 9)
            || !(1..=8).contains(&c.len())
            || !c.bytes().all(|x| x.is_ascii_digit() || x.is_ascii_lowercase())
        {
            return None;
        }
        Some(PackHead { pieces: a.parse().ok()?, length: b.parse().ok()?, check: c.to_string() })
    })
}

/// `isTable(e)`: a reference with a record on it (`_tbl`) or with the head of a packed one in its CADCRAFT_TABLE data.
pub fn is_table(e: &Entity) -> bool {
    if !matches!(e.geo, Geo::Insert(_)) {
        return false;
    }
    if js::truthy(e.extra.get("_tbl")) {
        return true;
    }
    let items = e.extra.get("xd").and_then(|x| x.get(TABLE_APP));
    pack_head(&strs_of(items)).is_some()
}

/// `freeBlock(doc, taken)`: the first unused name `*T<n>`.
pub fn free_block(blocks: &dyn Fn(&str) -> bool, taken: Option<&HashSet<String>>) -> String {
    let mut i: u64 = 1;
    loop {
        let n = format!("*T{i}");
        if !blocks(&n) && !taken.is_some_and(|t| t.contains(&n)) {
            return n;
        }
        i = i.saturating_add(1);
    }
}

/// `tableDrawnByUs(blk)`: every object of the block is on layer 0 and a line, text, hatch or point.
pub fn table_drawn_by_us(blk: &Block) -> bool {
    blk.entities.iter().all(|x| x.layer.as_deref() == Some("0") && matches!(x.typ(), "line" | "text" | "hatch" | "point"))
}

/// `rectLoop(f)`: a fill's corners as a flat loop.
pub fn rect_loop(x0: f64, y0: f64, x1: f64, y1: f64) -> [f64; 8] {
    [x0, y0, x1, y0, x1, y1, x0, y1]
}

/// `withPiece0(e, pieces)`: the reference with piece 0 of the packed record as its CADCRAFT_TABLE data (`_tbl`, `_tblFile`,
/// `_dwg` taken off).
pub fn with_piece0(e: &Entity, pieces: &[Vec<String>]) -> Entity {
    let mut out = e.clone();
    let mut xd: Map<String, Value> = e.extra.get("xd").and_then(Value::as_object).cloned().unwrap_or_default();
    let items: Vec<Value> = pieces.first().map(|p| p.iter().map(|s| json!([1000, s])).collect()).unwrap_or_default();
    xd.insert(TABLE_APP.to_string(), Value::Array(items));
    out.extra.insert("xd".to_string(), Value::Object(xd));
    for k in ["_tbl", "_tblFile", "_dwg"] {
        out.extra.remove(k);
    }
    out
}

/// `matrixOf(e)`: translate, then rotate, then scale (a reference's own matrix, without the block base).
pub fn matrix_of(e: &Entity) -> M {
    let (x, y, rot, sx, sy) = match &e.geo {
        Geo::Insert(i) => (i.x, i.y, i.rot, i.sx, i.sy),
        _ => (f64::NAN, f64::NAN, None, None, None),
    };
    // `e.rot || 0`: 0 and NaN are 0; `e.sx ?? 1`
    let rot = rot.filter(|r| *r != 0.0 && !r.is_nan()).unwrap_or(0.0);
    m_mul(&m_translate(x, y), &m_mul(&m_rotate(rot), &m_scale(sx.unwrap_or(1.0), sy.unwrap_or(1.0))))
}

// ---------------------------------------------------------------------------- tables other programs wrote

/// `NUM_ALIGN`: an alignment name to its DWG number.
pub fn num_align(a: &str) -> Option<u8> {
    ["TL", "TC", "TR", "ML", "MC", "MR", "BL", "BC", "BR"].iter().position(|x| *x == a).and_then(|i| u8::try_from(i + 1).ok())
}
/// `ALIGN_NUM`: a DWG alignment number to its name.
pub fn align_num(n: &str) -> Option<&'static str> {
    let i: usize = n.parse().ok()?;
    if n != i.to_string() {
        return None;
    }
    ["TL", "TC", "TR", "ML", "MC", "MR", "BL", "BC", "BR"].get(i.checked_sub(1)?).copied()
}

/// `styleObject(st)`: a record's style as the table style object dwg/table-write.js writes.
pub fn style_object(st: &Value) -> Value {
    let cs = |id: i64, name: &str, k: Option<&Value>| {
        let align = k.and_then(|k| k.get("a")).and_then(Value::as_str).and_then(num_align).unwrap_or(5);
        json!({ "id": id, "name": name, "styleClass": if id == 3 { 1 } else { 2 }, "textStyle": "Standard", "textHeight": k.and_then(|k| k.get("h")).cloned().unwrap_or(Value::Null),
            "align": align, "color": { "index": 0 }, "background": { "index": 257 }, "backgroundEnabled": false })
    };
    let mut m = Map::new();
    m.insert("type".into(), json!("TABLESTYLE"));
    m.insert("name".into(), st.get("name").cloned().unwrap_or(Value::Null));
    m.insert("description".into(), json!(""));
    m.insert("flowDirection".into(), json!(0));
    m.insert("flags".into(), json!(0));
    if let Some(v) = st.get("margin") {
        m.insert("hMargin".into(), v.clone());
        m.insert("vMargin".into(), v.clone());
    }
    m.insert("titleSuppressed".into(), json!(false));
    m.insert("headerSuppressed".into(), json!(false));
    m.insert(
        "cellStyles".into(),
        Value::Array(vec![cs(3, "_DATA", st.get("data")), cs(1, "_TITLE", st.get("title")), cs(2, "_HEADER", st.get("header"))]),
    );
    Value::Object(m)
}

/// `fnv(s)`: tables-cad.js's own print of a record (32-bit FNV-1a over UTF-16 units, base 36).
pub fn fnv(s: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for c in s.encode_utf16() {
        h ^= u32::from(c);
        h = h.wrapping_mul(0x0100_0193);
    }
    let mut digits = Vec::new();
    let mut n = h;
    if n == 0 {
        digits.push(b'0');
    }
    while n > 0 {
        let d = u8::try_from(n % 36).unwrap_or(0);
        digits.push(if d < 10 { b'0' + d } else { b'a' + d - 10 });
        n /= 36;
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

/// `hk(h)`: a handle compared without case or leading zeros.
pub fn hk(h: Option<&Value>) -> String {
    match h {
        None | Some(Value::Null) => String::new(),
        Some(v) => {
            let s = js::to_js_string(v).to_uppercase();
            let t = s.trim_start_matches('0');
            if t.is_empty() && !s.is_empty() { s.chars().last().map(String::from).unwrap_or_default() } else { t.to_string() }
        }
    }
}

const FILE_KEYS: [&str; 8] = ["handle", "owner", "reactors", "extDict", "raw", "blockRecord", "objects", "damaged"];
/// `stripHandles(v)`: a file object without its handles and the reader's own `_` keys.
pub fn strip_handles(v: &Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.iter().map(strip_handles).collect()),
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| !FILE_KEYS.contains(&k.as_str()) && !k.starts_with('_'))
                .map(|(k, x)| (k.clone(), strip_handles(x)))
                .collect(),
        ),
        o => o.clone(),
    }
}

fn two_pi_wrap(rot: f64) -> f64 {
    let t = 2.0 * std::f64::consts::PI;
    ((rot % t) + t) % t
}
/// `Number.isFinite(v)` then the number.
fn fin(v: Option<&Value>) -> Option<f64> {
    js::finite(v)
}
/// The first half of `dwgTableFields(e, db)`: `{ x, y, sx, sy, rot }` to spread on the reference to the table's block.
pub fn dwg_table_placement(e: &Value) -> Obj {
    let sc = e.get("scale").filter(|s| s.is_object());
    let hd = e.get("horizDir").filter(|h| js::truthy(Some(h)));
    let by = |v: Option<&Value>| if js::truthy(v) { js::to_number_opt(v) } else { 0.0 };
    let rotation = fin(e.get("rotation")).filter(|r| r.abs() > 1e-12);
    let rot = match rotation {
        Some(r) => r,
        None => match hd {
            Some(h)
                if fin(h.get("x")).is_some() && (js::to_number_opt(h.get("y")).abs() > 1e-12 || js::to_number_opt(h.get("x")) < 0.0) =>
            {
                js::to_number_opt(h.get("y")).atan2(js::to_number_opt(h.get("x")))
            }
            _ => 0.0,
        },
    };
    let ins = e.get("insert");
    let one = |v: Option<&Value>| if js::truthy(v) { js::to_number_opt(v) } else { 1.0 };
    let mut out = Obj::new();
    out.insert("x".into(), num(by(ins.and_then(|i| i.get("x")))));
    out.insert("y".into(), num(by(ins.and_then(|i| i.get("y")))));
    out.insert("sx".into(), num(one(sc.and_then(|s| s.get("x")))));
    out.insert("sy".into(), num(one(sc.and_then(|s| s.get("y")))));
    out.insert("rot".into(), num(two_pi_wrap(rot)));
    out
}

/// The first half of `recordFromDwg(e, db)`: the table style object of the file for a table entity `e.table`, turned into the
/// `styles` argument of `fromFileTable` (`{ data, title, header, margin? }`), or None (no style, or its data height is not positive).
pub fn file_styles_for_dwg_table(e: &Value, db: &Value) -> Option<Value> {
    let t = e.get("table")?;
    let style = t.get("style");
    let objects = db.get("objects").and_then(Value::as_array);
    let so = objects?.iter().find(|o| {
        o.get("type").and_then(Value::as_str) == Some("TABLESTYLE")
            && (hk(o.get("handle")) == hk(style) || (!js::truthy(style) && o.get("name") == t.get("styleName")))
    })?;
    let cells = so.get("cellStyles")?.as_array()?;
    let pick = |id: f64, name: &str| {
        cells.iter().find(|c| {
            c.get("id").and_then(Value::as_f64) == Some(id)
                || js::to_js_string(c.get("name").unwrap_or(&Value::Null)).to_uppercase() == name
        })
    };
    let one = |c: Option<&Value>, dh: f64, da: &str| -> (f64, String) {
        match c {
            Some(c) => {
                let th = js::to_number_opt(c.get("textHeight"));
                let a = c.get("align").and_then(|a| align_num(&js::to_js_string(a))).unwrap_or(da);
                (if th > 0.0 { th } else { dh }, a.to_string())
            }
            None => (dh, da.to_string()),
        }
    };
    let (dh, da) = one(pick(3.0, "_DATA"), 0.0, "ML");
    if dh <= 0.0 || dh.is_nan() {
        return None;
    }
    let (th, ta) = one(pick(1.0, "_TITLE"), dh * 4.0 / 3.0, "MC");
    let (hh, ha) = one(pick(2.0, "_HEADER"), dh, "MC");
    let mut out = Map::new();
    out.insert("data".into(), json!({ "h": num(dh), "a": da }));
    out.insert("title".into(), json!({ "h": num(th), "a": ta }));
    out.insert("header".into(), json!({ "h": num(hh), "a": ha }));
    if let Some(m) = fin(so.get("hMargin")).filter(|m| *m >= 0.0) {
        out.insert("margin".into(), num(m));
    }
    Some(Value::Object(out))
}

/// What `dwgTableFields` keeps of the file's own table (`_dwg.src`): `{ table, style }`, handles and the reader's `_` keys taken
/// off, the style found by its handle (the print `sig` of that function is `fnv` of the record, which needs tables.js).
pub fn dwg_table_src(e: &Value, db: &Value) -> Value {
    let mut table = strip_handles(e.get("table").unwrap_or(&Value::Null));
    if let Some(o) = table.as_object_mut() {
        o.remove("style");
    }
    let style = e.get("table").and_then(|t| t.get("style"));
    let so = db
        .get("objects")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|o| o.get("type").and_then(Value::as_str) == Some("TABLESTYLE") && hk(o.get("handle")) == hk(style)));
    json!({ "table": table, "style": so.map_or(Value::Null, strip_handles) })
}

// ---------------------------------------------------------------------------- DXF

/// `Number.parseFloat(String(v))`.
fn parse_float(v: &Value) -> f64 {
    let s = js::to_js_string(v);
    let t = js::trim_start(&s);
    let b = t.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    if t.get(i..).is_some_and(|r| r.starts_with("Infinity")) {
        return if b.first() == Some(&b'-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let start = i;
    let mut seen = false;
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
        seen = true;
    }
    if b.get(i) == Some(&b'.') {
        let mut j = i + 1;
        let mut frac = false;
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
            frac = true;
        }
        if seen || frac {
            i = j;
            seen = true;
        }
    }
    if !seen {
        return f64::NAN;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let d0 = j;
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        if j > d0 {
            i = j;
        }
    }
    t.get(..i).and_then(|x| x.parse::<f64>().ok()).unwrap_or_else(|| t.get(start..i).and_then(|x| x.parse().ok()).unwrap_or(f64::NAN))
}
/// `Number.parseInt(String(v), 10)`.
fn parse_int(v: &Value) -> f64 {
    let s = js::to_js_string(v);
    let t = js::trim_start(&s);
    let (neg, rest) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    let n = digits.parse::<f64>().unwrap_or(f64::NAN);
    if neg { -n } else { n }
}
fn group(g: &Value) -> Option<(f64, &Value)> {
    let a = g.as_array()?;
    Some((a.first().and_then(Value::as_f64)?, a.get(1)?))
}

const MAX_ROWS: f64 = 2000.0;
const MAX_COLS: f64 = 200.0;

/// `recordFromDxf(groups)` up to the call of `fromFileTable`: a DXF ACAD_TABLE's groups (`[[code, value], ...]`) as the
/// file-table model `{ rows, columns, merged, cells }`, or None (not a table, no sizes, or too few cells).
pub fn file_table_from_dxf(groups: &Value) -> Option<Value> {
    let g: &[Value] = groups.as_array().map_or(&[], Vec::as_slice);
    let mut i = g.iter().position(|x| group(x).is_some_and(|(c, v)| c == 100.0 && js::trim(&js::to_js_string(v)) == "AcDbTable"))?;
    let (mut nr, mut nc) = (f64::NAN, f64::NAN);
    let (mut rows, mut cols): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    i += 1;
    while let Some(x) = g.get(i) {
        if let Some((c, v)) = group(x) {
            if c == 91.0 && (nr.is_nan() || nr == 0.0) {
                nr = parse_int(v);
            } else if c == 92.0 && (nc.is_nan() || nc == 0.0) {
                nc = parse_int(v);
            } else if c == 141.0 {
                rows.push(parse_float(v));
            } else if c == 142.0 {
                cols.push(parse_float(v));
            } else if c == 171.0 {
                break;
            }
        }
        i += 1;
    }
    if !(nr > 0.0) || !(nc > 0.0) || nr > MAX_ROWS || nc > MAX_COLS || rows.len() as f64 != nr || cols.len() as f64 != nc {
        return None;
    }
    #[derive(Default)]
    struct Cell {
        block: bool,
        parts: Vec<String>,
        value: Option<String>,
        mw: usize,
        mh: usize,
        align: Option<f64>,
        h: Option<f64>,
    }
    let mut cells: Vec<Cell> = Vec::new();
    while let Some(x) = g.get(i) {
        i += 1;
        let Some((c, v)) = group(x) else { continue };
        if c == 171.0 {
            cells.push(Cell { block: parse_int(v) == 2.0, mw: 1, mh: 1, ..Cell::default() });
            continue;
        }
        let Some(cur) = cells.last_mut() else { continue };
        let merge = |n: f64| {
            let k = if n.is_nan() || n == 0.0 { 1.0 } else { n };
            if k < 1.0 { 1 } else { k as usize }
        };
        if c == 175.0 {
            cur.mw = merge(parse_int(v));
        } else if c == 176.0 {
            cur.mh = merge(parse_int(v));
        } else if c == 2.0 || c == 3.0 {
            cur.parts.push(js::to_js_string(v));
        } else if c == 1.0 {
            cur.value = Some(format!("{}{}", cur.parts.join(""), js::to_js_string(v)));
        } else if c == 302.0 && cur.value.is_none() {
            cur.value = Some(js::to_js_string(v));
        } else if c == 170.0 && cur.align.is_none() {
            cur.align = Some(parse_int(v));
        } else if c == 140.0 && cur.h.is_none() {
            cur.h = Some(parse_float(v));
        }
    }
    let (nr, nc) = (nr as usize, nc as usize);
    if cells.len() < nr.saturating_mul(nc) {
        return None;
    }
    let mut merged: Vec<Value> = Vec::new();
    let mut grid: Vec<Value> = Vec::new();
    let mut covered: HashSet<usize> = HashSet::new();
    for r in 0..nr {
        let mut row: Vec<Value> = Vec::new();
        for c in 0..nc {
            let k = r * nc + c;
            let x = cells.get(k)?;
            if (x.mw > 1 || x.mh > 1) && !covered.contains(&k) && r + x.mh <= nr && c + x.mw <= nc {
                merged.push(json!({ "top": r, "left": c, "bottom": r + x.mh - 1, "right": c + x.mw - 1 }));
                for rr in r..r + x.mh {
                    for cc in c..c + x.mw {
                        if rr != r || cc != c {
                            covered.insert(rr * nc + cc);
                        }
                    }
                }
            }
            let cov = covered.contains(&k);
            let mut cell = Map::new();
            cell.insert("type".into(), json!(if x.block { "block" } else { "text" }));
            cell.insert("value".into(), json!(if cov { String::new() } else { x.value.clone().unwrap_or_else(|| x.parts.join("")) }));
            if cov {
                cell.insert("covered".into(), json!(true));
            }
            let align = x.align.filter(|a| (1.0..=9.0).contains(a));
            let height = x.h.filter(|h| *h > 0.0);
            if let Some(a) = align {
                let mut o = Map::new();
                o.insert("align".into(), num(a));
                if let Some(h) = height {
                    o.insert("textHeight".into(), num(h));
                }
                cell.insert("overrides".into(), Value::Object(o));
            } else if let Some(h) = height {
                cell.insert("overrides".into(), json!({ "textHeight": num(h) }));
            }
            row.push(Value::Object(cell));
        }
        grid.push(Value::Array(row));
    }
    let titled = nc > 1 && merged.iter().any(|m| m["top"] == 0 && m["bottom"] == 0 && m["left"] == 0 && m["right"] == nc - 1);
    let row_list: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(r, h)| {
            let style = if titled && r == 0 {
                "_TITLE"
            } else if titled && r == 1 && nr > 2 {
                "_HEADER"
            } else {
                "_DATA"
            };
            json!({ "height": num(*h), "style": style })
        })
        .collect();
    Some(
        json!({ "rows": row_list, "columns": cols.iter().map(|w| json!({ "width": num(*w) })).collect::<Vec<_>>(), "merged": merged, "cells": grid }),
    )
}

/// The first half of `dxfTableFields(groups)`: `{ block, x, y, sx, sy, rot }`, or None when the entity names no block.
pub fn dxf_table_placement(groups: &Value) -> Option<Obj> {
    let g: Vec<(f64, &Value)> = groups.as_array().map(|a| a.iter().filter_map(group).collect()).unwrap_or_default();
    let val = |code: f64| g.iter().find(|(c, _)| *c == code).map(|(_, v)| js::to_js_string(v));
    let numv = |code: f64, d: f64| {
        let v = val(code).map_or(f64::NAN, |s| parse_float(&Value::String(s)));
        if v.is_finite() { v } else { d }
    };
    let block = js::trim(&val(2.0).unwrap_or_default()).to_string();
    if block.is_empty() {
        return None;
    }
    let mut rot = numv(50.0, 0.0) * std::f64::consts::PI / 180.0;
    if (rot == 0.0 || rot.is_nan()) && val(11.0).is_some() {
        let (hx, hy) = (numv(11.0, 1.0), numv(21.0, 0.0));
        if hy.abs() > 1e-12 || hx < 0.0 {
            rot = hy.atan2(hx);
        }
    }
    let or1 = |v: f64| if v == 0.0 || v.is_nan() { 1.0 } else { v };
    let mut out = Obj::new();
    out.insert("block".into(), Value::String(block));
    out.insert("x".into(), num(numv(10.0, 0.0)));
    out.insert("y".into(), num(numv(20.0, 0.0)));
    out.insert("sx".into(), num(or1(numv(41.0, 1.0))));
    out.insert("sy".into(), num(or1(numv(42.0, 1.0))));
    out.insert("rot".into(), num(two_pi_wrap(rot)));
    Some(out)
}
