//! mleaderstyle.js (CadCraft 0.16.0, MW.1204): named multileader styles. No dialog: [`list_styles`] is what the
//! MLEADERSTYLE command prints (`cc-engine/src/cmd/leader.rs`); the other functions are the model the dialog of the
//! reference calls, each one undo step.
//!
//! A drawing keeps its styles in `doc.meta.mleaderStyles` = `{ cur?: name, list: { name: fields } }`. "Standard" is never
//! stored: it is today's multileader, whose sizes come from the current dimension style. A multileader that uses a named
//! style carries its name (`mls`) and the style's sizes as it draws them (`st`, `h`, `tst`); `ov` lists the fields changed
//! on that one multileader by hand, which a style change leaves alone. Those three keys are kept in the object's extra keys.
//!
//! ```text
//! Style, clean_style(v, base)            the 13 fields (arrow, asz, land, dogleg, gap, tstyle, h, content, block, maxpts, color, lt, lw)
//! Table, clean_table(v)                  the whole table worth keeping (a file is untrusted); None when it holds nothing
//! names, current_name, find_name, standard_fields, fields_of, scaled, bake, style_of
//! list_styles(doc) / uses_of(doc, name)  the rows MLEADERSTYLE prints
//! save_style, new_from, set_current, modify_style, rename_style, delete_style, apply_style
//! mark_override(before, after)           which keys a hand change touched
//! ```
//!
//! **Not ported:** the file's copy (`payload`, `fromPayload`, `assignOf`, `applyAssign`: a block of points in DXF and DWG;
//! this port keeps the table in `meta`, which a native save carries), `putStyle` and `modifyStyleIn` (Content from a
//! drawing, the dialog's), `newDefaults` (the reference's MLEADER takes the current style when it is made; this port's
//! MLEADER does not read a style yet) and the text style `tst` on a drawn note (this port's text carries no style).
//!
//! **Differences from the reference**, each for a stated reason: names are sorted by a natural, case-insensitive
//! comparison (the reference's `localeCompare` with numeric collation is the browser's; digits are compared as numbers
//! here, letters as lower case, upper case after lower on a tie); a style whose field is the wrong type takes the base
//! value, as the reference's `cleanStyle` does; "no table" is written as `null` in `meta` (the reference's `undefined`).

use std::cmp::Ordering;

use cc_cad::entity::{Color, Entity, Geo, Mleader};
use cc_cad::{Doc, DocError, SpaceId, js};
use serde_json::{Map, Value, json};

use crate::dimstyle::ARROWS;

/// The name of today's multileader.
pub const STANDARD: &str = "Standard";
/// Styles kept at most (`MAX_STYLES`).
pub const MAX_STYLES: usize = 500;
/// What `content` can be (`CONTENTS`).
pub const CONTENTS: [&str; 3] = ["text", "block", "none"];
/// The fields of a style, in order (`FIELDS`).
pub const FIELDS: [&str; 13] = ["arrow", "asz", "land", "dogleg", "gap", "tstyle", "h", "content", "block", "maxpts", "color", "lt", "lw"];

/// `isStandard(n)`: `/^standard$/i`
pub fn is_standard(n: &str) -> bool {
    n.eq_ignore_ascii_case(STANDARD)
}

/// A style's fields (`BASE` when nothing is said).
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub arrow: String,
    pub asz: f64,
    pub land: bool,
    pub dogleg: f64,
    pub gap: f64,
    pub tstyle: String,
    pub h: f64,
    pub content: String,
    pub block: String,
    pub maxpts: u32,
    pub color: Option<u32>,
    pub lt: Option<String>,
    pub lw: Option<f64>,
}

impl Default for Style {
    /// `BASE`
    fn default() -> Self {
        Style {
            arrow: String::new(),
            asz: 2.5,
            land: true,
            dogleg: 2.5,
            gap: 1.0,
            tstyle: STANDARD.into(),
            h: 2.5,
            content: "text".into(),
            block: String::new(),
            maxpts: 0,
            color: None,
            lt: None,
            lw: None,
        }
    }
}

impl Style {
    /// The fields as the file keeps them.
    pub fn to_value(&self) -> Value {
        json!({
            "arrow": self.arrow, "asz": self.asz, "land": self.land, "dogleg": self.dogleg, "gap": self.gap,
            "tstyle": self.tstyle, "h": self.h, "content": self.content, "block": self.block, "maxpts": self.maxpts,
            "color": self.color, "lt": self.lt, "lw": self.lw,
        })
    }
}

fn fin(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}
/// `str(v)`: a string of at most 255 characters with no control character.
fn short(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.encode_utf16().count() <= 255 && !s.chars().any(|c| (c as u32) < 0x20))
}

/// `cleanStyle(v, base)`: one style's fields from untrusted input: known keys, valid values, the rest from `base`.
pub fn clean_style(v: &Value, base: &Style) -> Style {
    let mut o = base.clone();
    let Some(m) = v.as_object() else { return o };
    if let Some(a) = m.get("arrow").and_then(Value::as_str).filter(|a| ARROWS.contains(a)) {
        o.arrow = a.to_string();
    }
    if let Some(n) = m.get("asz").and_then(fin).filter(|n| *n >= 0.0 && *n < 1e9) {
        o.asz = n;
    }
    if let Some(b) = m.get("land").and_then(Value::as_bool) {
        o.land = b;
    }
    if let Some(n) = m.get("dogleg").and_then(fin).filter(|n| *n >= 0.0 && *n < 1e9) {
        o.dogleg = n;
    }
    if let Some(n) = m.get("gap").and_then(fin).filter(|n| *n >= 0.0 && *n < 1e9) {
        o.gap = n;
    }
    if let Some(s) = m.get("tstyle").and_then(short).map(js::trim).filter(|s| !s.is_empty()) {
        o.tstyle = s.to_string();
    }
    if let Some(n) = m.get("h").and_then(fin).filter(|n| *n > 0.0 && *n < 1e9) {
        o.h = n;
    }
    if let Some(c) = m.get("content").and_then(Value::as_str).filter(|c| CONTENTS.contains(c)) {
        o.content = c.to_string();
    }
    if let Some(s) = m.get("block").and_then(short) {
        o.block = s.to_string();
    }
    if let Some(n) = m.get("maxpts").and_then(whole).filter(|n| *n == 0 || (2..=10).contains(n)) {
        o.maxpts = u32::try_from(n).unwrap_or(0);
    }
    match m.get("color") {
        Some(Value::Null) => o.color = None,
        Some(v) => {
            if let Some(n) = whole(v).filter(|n| (0..=257).contains(n)) {
                o.color = u32::try_from(n).ok();
            }
        }
        None => {}
    }
    match m.get("lt") {
        Some(Value::Null) => o.lt = None,
        Some(v) => {
            if let Some(s) = short(v).filter(|s| !s.is_empty()) {
                o.lt = Some(s.to_string());
            }
        }
        None => {}
    }
    match m.get("lw") {
        Some(Value::Null) => o.lw = None,
        Some(v) => {
            if let Some(n) = fin(v).filter(|n| *n >= 0.0 && *n < 1000.0) {
                o.lw = Some(n);
            }
        }
        None => {}
    }
    o
}

/// `Number.isInteger`
fn whole(v: &Value) -> Option<i64> {
    let n = v.as_f64()?;
    (n.is_finite() && n.fract() == 0.0 && n.abs() < 9e15).then_some(n as i64)
}

/// `NAME_RE`: 1 to 255 characters, none of `< > / \ " : ; ? * | = `` ` and no control character.
pub fn name_ok(n: &str) -> bool {
    let len = n.encode_utf16().count();
    (1..=255).contains(&len) && !n.chars().any(|c| "<>/\\\":;?*|=`".contains(c) || (c as u32) < 0x20)
}

/// The styles kept and the current one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub cur: Option<String>,
    pub list: Vec<(String, Style)>,
}

impl Table {
    pub fn get(&self, name: &str) -> Option<&Style> {
        self.list.iter().find(|(n, _)| n == name).map(|(_, s)| s)
    }
    /// The table as `meta.mleaderStyles` keeps it.
    pub fn to_value(&self) -> Value {
        let mut list = Map::new();
        for (n, s) in &self.list {
            list.insert(n.clone(), s.to_value());
        }
        let mut o = Map::new();
        if let Some(c) = &self.cur {
            o.insert("cur".into(), Value::String(c.clone()));
        }
        o.insert("list".into(), Value::Object(list));
        Value::Object(o)
    }
}

/// `cleanTable(t)`: the whole table worth keeping; None when it holds nothing.
pub fn clean_table(t: &Value) -> Option<Table> {
    let m = t.as_object()?;
    let mut table = Table::default();
    if let Some(list) = m.get("list").and_then(Value::as_object) {
        for (name, v) in list {
            if table.list.len() >= MAX_STYLES {
                break;
            }
            if !name_ok(name) || is_standard(name) || name == "__proto__" {
                continue;
            }
            table.list.push((name.clone(), clean_style(v, &Style::default())));
        }
    }
    table.cur = m.get("cur").and_then(Value::as_str).filter(|c| table.get(c).is_some()).map(str::to_string);
    if table.list.is_empty() && table.cur.is_none() { None } else { Some(table) }
}

fn table_of(doc: &Doc) -> Table {
    doc.meta.get("mleaderStyles").and_then(clean_table).unwrap_or_default()
}

/// The natural order of two names: digit runs as numbers, letters as lower case, upper after lower on a tie.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => break,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut s = String::new();
                    while let Some(c) = it.next_if(char::is_ascii_digit) {
                        s.push(c);
                    }
                    s.trim_start_matches('0').to_string()
                };
                let (u, v) = (take(&mut x), take(&mut y));
                let o = u.len().cmp(&v.len()).then_with(|| u.cmp(&v));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(p), Some(q)) => {
                let o = p.to_lowercase().cmp(q.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
    // equal but for case: lower case first
    for (p, q) in a.chars().zip(b.chars()) {
        if p != q {
            return if p.is_lowercase() { Ordering::Less } else { Ordering::Greater };
        }
    }
    Ordering::Equal
}

/// `names(doc)`: Standard, then the styles in natural order.
pub fn names(doc: &Doc) -> Vec<String> {
    let mut n: Vec<String> = table_of(doc).list.into_iter().map(|(n, _)| n).collect();
    n.sort_by(|a, b| natural(a, b));
    let mut out = vec![STANDARD.to_string()];
    out.extend(n);
    out
}

/// `currentName(doc)`
pub fn current_name(doc: &Doc) -> String {
    table_of(doc).cur.unwrap_or_else(|| STANDARD.into())
}

/// `findName(doc, name)`: the style's own spelling, found without regard to case; None when there is none.
pub fn find_name(doc: &Doc, name: &str) -> Option<String> {
    let low = js::trim(name).to_lowercase();
    if low == STANDARD.to_lowercase() {
        return Some(STANDARD.into());
    }
    table_of(doc).list.into_iter().map(|(n, _)| n).find(|n| n.to_lowercase() == low)
}

fn dim_num(doc: &Doc, k: &str) -> Option<f64> {
    doc.current.dim.get(k).and_then(fin)
}
/// `dim.scale || 1`
fn dim_scale(doc: &Doc) -> f64 {
    js::or(doc.current.dim.get("scale").and_then(Value::as_f64), 1.0)
}

/// `standardFields(doc)`: today's sizes, from the current dimension style.
pub fn standard_fields(doc: &Doc) -> Style {
    let k = dim_scale(doc);
    let asz = dim_num(doc, "asz").unwrap_or(2.5) * k;
    Style { asz, dogleg: asz, gap: dim_num(doc, "gap").unwrap_or(0.625) * k, h: dim_num(doc, "txt").unwrap_or(2.5) * k, ..Style::default() }
}

/// `fieldsOf(doc, name)`; None when there is no such style.
pub fn fields_of(doc: &Doc, name: &str) -> Option<Style> {
    let n = find_name(doc, name)?;
    if n == STANDARD { Some(standard_fields(doc)) } else { table_of(doc).get(&n).cloned() }
}

/// `scaled(doc, F, name)`: a named style's sizes are paper sizes times the dimension scale.
pub fn scaled(doc: &Doc, f: &Style, name: &str) -> Style {
    let k = dim_scale(doc);
    if k == 1.0 || is_standard(name) {
        return f.clone();
    }
    Style { asz: f.asz * k, dogleg: f.dogleg * k, gap: f.gap * k, h: f.h * k, ..f.clone() }
}

fn ov_of(e: &Entity) -> Vec<String> {
    e.extra
        .get("ov")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// `bake(e, F)`: the fields written onto a multileader as it draws them; the keys in its `ov` stay as it has them. A
/// style colour, line type or weight left empty (by layer) leaves the object's own. Anything but a multileader comes back as it was.
pub fn bake(e: &Entity, f: &Style) -> Entity {
    let Geo::Mleader(l) = &e.geo else { return e.clone() };
    let ov = ov_of(e);
    let has = |p: &str| ov.iter().any(|x| x == p);
    let mut n = e.clone();
    let mut st = l.st.clone().unwrap_or_default();
    if !has("st.arrow") {
        if f.arrow.is_empty() {
            st.remove("arrow");
        } else {
            st.insert("arrow".into(), Value::String(f.arrow.clone()));
        }
    }
    let mut put = |k: &str, v: f64| {
        if !has(&format!("st.{k}")) {
            st.insert(k.into(), cc_cad::num(v));
        }
    };
    put("asz", f.asz);
    put("dogleg", if f.land { f.dogleg } else { 0.0 });
    put("gap", f.gap);
    let h = if has("h") { l.h } else { Some(f.h) };
    if !has("tst") {
        if is_standard(&f.tstyle) || f.tstyle.is_empty() {
            n.extra.remove("tst");
        } else {
            n.extra.insert("tst".into(), Value::String(f.tstyle.clone()));
        }
    }
    if !has("color")
        && let Some(c) = f.color
    {
        n.color = Some(Color::Num(f64::from(c)));
    }
    if !has("lt")
        && let Some(s) = &f.lt
    {
        n.lt = Some(Some(s.clone()));
    }
    if !has("lw")
        && let Some(w) = f.lw
    {
        n.lw = Some(Some(w));
    }
    n.geo = Geo::Mleader(Mleader { st: Some(st), h, ..l.clone() });
    n
}

/// A multileader's effective sizes (`styleOf`).
#[derive(Clone, Debug, PartialEq)]
pub struct Effective {
    pub asz: f64,
    pub dogleg: f64,
    pub gap: f64,
    pub arrow: String,
    pub h: f64,
    pub style: String,
}

/// `styleOf(doc, e)`: its style's fields under its own overrides (no style = Standard, the entity's own sizes).
pub fn style_of(doc: &Doc, e: &Entity) -> Option<Effective> {
    if !matches!(e.geo, Geo::Mleader(_)) {
        return None;
    }
    let mls = e.extra.get("mls").and_then(Value::as_str).filter(|s| !s.is_empty());
    let f = mls.map(|n| scaled(doc, &fields_of(doc, n).unwrap_or_else(|| standard_fields(doc)), n));
    let b = f.as_ref().map_or_else(|| e.clone(), |f| bake(e, f));
    let Geo::Mleader(l) = &b.geo else { return None };
    let st = l.st.clone().unwrap_or_default();
    let num = |k: &str, d: f64| st.get(k).map_or(d, js::to_number);
    let (asz, dogleg, gap) = (num("asz", 2.5), num("dogleg", 2.5), num("gap", 1.0));
    let arrow = st.get("arrow").and_then(Value::as_str).unwrap_or("").to_string();
    let h = match l.h {
        Some(h) if h > 0.0 => h,
        _ => asz,
    };
    let style = mls.and_then(|n| fields_of(doc, n).and_then(|_| find_name(doc, n))).unwrap_or_else(|| STANDARD.into());
    Some(Effective { asz, dogleg, gap, arrow, h, style })
}

/// The multileaders (space, object) that use a style; Standard is every one with no `mls`.
fn users(doc: &Doc, name: &str) -> Vec<(SpaceId, Entity)> {
    let mut out = Vec::new();
    let mut spaces = vec![cc_cad::MODEL];
    spaces.extend(doc.layouts.iter().map(|l| l.space));
    for s in spaces {
        for e in doc.space_entities(s) {
            if !matches!(e.geo, Geo::Mleader(_)) {
                continue;
            }
            let mls = e.extra.get("mls").and_then(Value::as_str).filter(|m| !m.is_empty());
            let uses = if is_standard(name) { mls.is_none_or(is_standard) } else { mls == Some(name) };
            if uses {
                out.push((s, e.clone()));
            }
        }
    }
    out
}

/// `usesOf(doc, name)`
pub fn uses_of(doc: &Doc, name: &str) -> usize {
    users(doc, name).len()
}

/// One row of the list: the style, whether it is the current one, and how many multileaders use it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub current: bool,
    pub uses: usize,
}

/// `listStyles(doc)`
pub fn list_styles(doc: &Doc) -> Vec<Row> {
    let cur = current_name(doc);
    names(doc).into_iter().map(|name| Row { current: name == cur, uses: uses_of(doc, &name), name }).collect()
}

/// Why a change was refused (the words are `mls.err.*`).
#[derive(Clone, Debug, PartialEq)]
pub enum MlsError {
    Name,
    Dup,
    Missing,
    Standard,
    InUse(usize),
    Current,
    Doc(String),
}

impl MlsError {
    /// The catalog key of its sentence.
    pub fn key(&self) -> &'static str {
        match self {
            MlsError::Name => "mls.err.name",
            MlsError::Dup => "mls.err.dup",
            MlsError::Missing => "mls.err.missing",
            MlsError::Standard => "mls.err.standard",
            MlsError::InUse(_) => "mls.err.inuse",
            MlsError::Current => "mls.err.current",
            MlsError::Doc(_) => "mls.err.name",
        }
    }
}

impl From<DocError> for MlsError {
    fn from(e: DocError) -> Self {
        MlsError::Doc(e.to_string())
    }
}

/// `put(doc, table)`: inside a change.
fn put(doc: &mut Doc, table: &Table) -> Result<(), DocError> {
    let v = clean_table(&table.to_value()).map_or(Value::Null, |t| t.to_value());
    let mut patch = Map::new();
    patch.insert("mleaderStyles".into(), v);
    doc.set_meta(&patch)
}

/// `problem(doc, name, except)`: why a name cannot be used.
pub fn problem(doc: &Doc, name: &str, except: Option<&str>) -> Option<MlsError> {
    let n = js::trim(name);
    if !name_ok(n) {
        return Some(MlsError::Name);
    }
    match find_name(doc, n) {
        Some(have) if Some(have.as_str()) != except => Some(MlsError::Dup),
        _ => None,
    }
}

/// `saveStyle(doc, name, fields, { from })`: one undo step → the name as kept.
pub fn save_style(doc: &mut Doc, name: &str, fields: &Value, from: Option<&str>) -> Result<String, MlsError> {
    if let Some(e) = problem(doc, name, None) {
        return Err(e);
    }
    let n = js::trim(name).to_string();
    let base = from.and_then(|f| fields_of(doc, f)).unwrap_or_else(|| standard_fields(doc));
    let style = clean_style(fields, &base);
    doc.change("MLEADERSTYLE", |d| {
        let mut t = table_of(d);
        t.list.push((n.clone(), style));
        put(d, &t)
    })?;
    Ok(n)
}

/// `newFrom(doc, name, from)`: a style that starts as another (the current one when none is named).
pub fn new_from(doc: &mut Doc, name: &str, from: Option<&str>) -> Result<String, MlsError> {
    let from = from.map_or_else(|| current_name(doc), str::to_string);
    save_style(doc, name, &Value::Null, Some(&from))
}

/// `setCurrent(doc, name)`: one undo step (none when it is the current one) → the name.
pub fn set_current(doc: &mut Doc, name: &str) -> Result<String, MlsError> {
    let n = find_name(doc, name).ok_or(MlsError::Missing)?;
    if n == current_name(doc) {
        return Ok(n);
    }
    doc.change("MLEADERSTYLE", |d| {
        let mut t = table_of(d);
        t.cur = if n == STANDARD { None } else { Some(n.clone()) };
        put(d, &t)
    })?;
    Ok(n)
}

/// `updateEnt`
fn update(doc: &mut Doc, space: SpaceId, id: Option<u64>, e: Entity) -> Result<(), DocError> {
    if let Some(id) = id {
        doc.replace_in(id, e, space)?;
    }
    Ok(())
}

/// `modifyStyle(doc, name, patch)`: change a style; every multileader that uses it follows, field by field, except the
/// ones changed by hand (one undo step) → how many followed (0 when nothing changed).
pub fn modify_style(doc: &mut Doc, name: &str, patch: &Value) -> Result<usize, MlsError> {
    let n = find_name(doc, name).ok_or(MlsError::Missing)?;
    if n == STANDARD {
        return Err(MlsError::Standard);
    }
    let before = fields_of(doc, &n).ok_or(MlsError::Missing)?;
    let mut merged = before.to_value();
    if let (Some(m), Some(p)) = (merged.as_object_mut(), patch.as_object()) {
        for (k, v) in p {
            m.insert(k.clone(), v.clone());
        }
    }
    let after = clean_style(&merged, &before);
    if after == before {
        return Ok(0);
    }
    let mut count = 0;
    doc.change("MLEADERSTYLE", |d| {
        let mut t = table_of(d);
        if let Some(slot) = t.list.iter_mut().find(|(k, _)| *k == n) {
            slot.1 = after.clone();
        }
        put(d, &t)?;
        let f = scaled(d, &after, &n);
        for (s, e) in users(d, &n) {
            let id = e.id;
            update(d, s, id, bake(&e, &f))?;
            count += 1;
        }
        Ok(())
    })?;
    Ok(count)
}

/// `renameStyle(doc, from, to)`: the multileaders that use it follow (one undo step) → the new name.
pub fn rename_style(doc: &mut Doc, from: &str, to: &str) -> Result<String, MlsError> {
    let n = find_name(doc, from).ok_or(MlsError::Missing)?;
    if n == STANDARD {
        return Err(MlsError::Standard);
    }
    if let Some(e) = problem(doc, to, Some(&n)) {
        return Err(e);
    }
    let nn = js::trim(to).to_string();
    doc.change("MLEADERSTYLE", |d| {
        let mut t = table_of(d);
        for slot in t.list.iter_mut().filter(|(k, _)| *k == n) {
            slot.0 = nn.clone();
        }
        if t.cur.as_deref() == Some(n.as_str()) {
            t.cur = Some(nn.clone());
        }
        put(d, &t)?;
        for (s, mut x) in users(d, &n) {
            let id = x.id;
            x.extra.insert("mls".into(), Value::String(nn.clone()));
            update(d, s, id, x)?;
        }
        Ok(())
    })?;
    Ok(nn)
}

/// `deleteStyle(doc, name)`: refused for Standard, a style in use and the current one (one undo step).
pub fn delete_style(doc: &mut Doc, name: &str) -> Result<(), MlsError> {
    let n = find_name(doc, name).ok_or(MlsError::Missing)?;
    if n == STANDARD {
        return Err(MlsError::Standard);
    }
    let uses = uses_of(doc, &n);
    if uses > 0 {
        return Err(MlsError::InUse(uses));
    }
    if current_name(doc) == n {
        return Err(MlsError::Current);
    }
    doc.change("MLEADERSTYLE", |d| {
        let mut t = table_of(d);
        t.list.retain(|(k, _)| *k != n);
        put(d, &t)
    })?;
    Ok(())
}

/// `applyStyle(doc, ids, name)`: put a style on multileaders of the open space, hand changes forgotten (one undo step)
/// → how many were changed. Anything that is not a multileader is skipped.
pub fn apply_style(doc: &mut Doc, ids: &[u64], name: &str) -> Result<usize, MlsError> {
    let n = find_name(doc, name).ok_or(MlsError::Missing)?;
    let f = scaled(doc, &fields_of(doc, &n).ok_or(MlsError::Missing)?, &n);
    let mut count = 0;
    doc.change("MLEADERSTYLE", |d| {
        let space = d.space;
        for id in ids {
            let Some(e) = d.get(*id).cloned() else { continue };
            if !matches!(e.geo, Geo::Mleader(_)) {
                continue;
            }
            let mut plain = e.clone();
            plain.extra.remove("ov");
            let mut x = bake(&plain, &f);
            x.extra.remove("ov");
            if n == STANDARD {
                x.extra.remove("mls");
            } else {
                x.extra.insert("mls".into(), Value::String(n.clone()));
            }
            update(d, space, e.id, x)?;
            count += 1;
        }
        Ok(())
    })?;
    Ok(count)
}

/// `markOverride(before, after)`: note which keys a hand change touched (`ov`) on a multileader that has a style.
pub fn mark_override(before: &Entity, after: &Entity) -> Entity {
    let (Geo::Mleader(b), Geo::Mleader(a)) = (&before.geo, &after.geo) else { return after.clone() };
    if after.extra.get("mls").and_then(Value::as_str).is_none_or(str::is_empty) {
        return after.clone();
    }
    let mut ov = ov_of(after);
    let mut add = |k: &str| {
        if !ov.iter().any(|x| x == k) {
            ov.push(k.to_string());
        }
    };
    if b.h != a.h {
        add("h");
    }
    let sp = |l: &Mleader, k: &str| l.st.as_ref().and_then(|s| s.get(k)).cloned();
    for k in ["asz", "dogleg", "gap", "arrow"] {
        if sp(b, k) != sp(a, k) {
            add(&format!("st.{k}"));
        }
    }
    if before.extra.get("tst") != after.extra.get("tst") {
        add("tst");
    }
    if ov.is_empty() {
        return after.clone();
    }
    let mut out = after.clone();
    out.extra.insert("ov".into(), Value::Array(ov.into_iter().map(Value::String).collect()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ml(id: u64, mls: Option<&str>) -> Value {
        let mut v = json!({ "id": id, "type": "mleader", "layer": "0", "pts": [{ "x": 0, "y": 0 }, { "x": 5, "y": 5 }], "dir": 1, "s": "N", "h": 2.5,
            "st": { "asz": 2.5, "dogleg": 2.5, "gap": 0.625 } });
        if let Some(m) = mls {
            v["mls"] = json!(m);
        }
        v
    }
    fn doc() -> Doc {
        let mut d = Doc::new();
        d.load(&json!({ "layers": [{ "name": "0" }], "entities": [ml(1, None), ml(2, None)] }));
        d
    }

    #[test]
    fn clean_style_takes_only_valid_fields() {
        let base = Style::default();
        let s = clean_style(
            &json!({ "arrow": "DOT", "asz": 3, "land": false, "dogleg": -1, "gap": "x", "tstyle": " Note ", "h": 0, "content": "block",
                     "block": "B", "maxpts": 5, "color": 300, "lt": "", "lw": 0.5, "extra": 1 }),
            &base,
        );
        assert_eq!((s.arrow.as_str(), s.asz, s.land, s.dogleg, s.gap), ("DOT", 3.0, false, 2.5, 1.0));
        assert_eq!((s.tstyle.as_str(), s.h, s.content.as_str(), s.block.as_str(), s.maxpts), ("Note", 2.5, "block", "B", 5));
        assert_eq!((s.color, s.lt, s.lw), (None, None, Some(0.5)));
        // nothing but an object is read; an arrow that is not one is kept out; maxpts 1 and 11 are refused
        assert_eq!(clean_style(&json!(7), &base), base);
        assert_eq!(clean_style(&json!({ "arrow": "NOPE", "maxpts": 1 }), &base), base);
        assert_eq!(clean_style(&json!({ "maxpts": 11 }), &base).maxpts, 0);
        assert_eq!(clean_style(&json!({ "maxpts": 2.5, "asz": 1e12, "h": null }), &base), base);
        assert_eq!(clean_style(&json!({ "color": 7, "lt": "DASHED" }), &base).color, Some(7));
    }

    #[test]
    fn clean_table_refuses_standard_bad_names_and_proto() {
        let t = clean_table(&json!({ "cur": "B", "list": { "standard": {}, "A/B": {}, "__proto__": {}, "B": { "asz": 4 }, "": {} } }))
            .expect("a table");
        assert_eq!(t.list.len(), 1);
        assert_eq!(t.cur.as_deref(), Some("B"));
        assert!(clean_table(&json!({ "cur": "none", "list": {} })).is_none());
        assert!(clean_table(&json!([1])).is_none());
        assert!(clean_table(&Value::Null).is_none());
    }

    #[test]
    fn the_list_and_the_one_undo_step() {
        let mut d = doc();
        let n0 = d.undo_stack.len();
        assert_eq!(list_styles(&d), [Row { name: "Standard".into(), current: true, uses: 2 }]);
        assert_eq!(save_style(&mut d, "Beta", &json!({ "asz": 4 }), None), Ok("Beta".to_string()));
        assert_eq!(save_style(&mut d, "alpha 10", &Value::Null, None), Ok("alpha 10".to_string()));
        assert_eq!(save_style(&mut d, "alpha 9", &Value::Null, None), Ok("alpha 9".to_string()));
        assert_eq!(d.undo_stack.len(), n0 + 3);
        assert_eq!(names(&d), ["Standard", "alpha 9", "alpha 10", "Beta"]);
        assert_eq!(save_style(&mut d, "BETA", &Value::Null, None), Err(MlsError::Dup));
        assert_eq!(save_style(&mut d, "a:b", &Value::Null, None), Err(MlsError::Name));
        assert_eq!(save_style(&mut d, "standard", &Value::Null, None), Err(MlsError::Dup));
        assert_eq!(set_current(&mut d, "beta"), Ok("Beta".to_string()));
        assert_eq!(current_name(&d), "Beta");
        let depth = d.undo_stack.len();
        assert_eq!(set_current(&mut d, "Beta"), Ok("Beta".to_string()));
        assert_eq!(d.undo_stack.len(), depth);
        assert_eq!(set_current(&mut d, "none"), Err(MlsError::Missing));
        d.undo();
        assert_eq!(current_name(&d), "Standard");
    }

    #[test]
    fn modify_follows_except_hand_changes_and_rename_delete_rules() {
        let mut d = doc();
        save_style(&mut d, "Big", &json!({ "asz": 4, "dogleg": 6, "h": 5, "arrow": "DOT" }), None).expect("saved");
        assert_eq!(apply_style(&mut d, &[1, 2], "big"), Ok(2));
        let e = d.get(1).cloned().expect("one");
        let eff = style_of(&d, &e).expect("sizes");
        assert_eq!((eff.asz, eff.dogleg, eff.h, eff.arrow.as_str(), eff.style.as_str()), (4.0, 6.0, 5.0, "DOT", "Big"));
        assert_eq!(uses_of(&d, "Big"), 2);
        assert_eq!(uses_of(&d, "Standard"), 0);
        // a hand change on one multileader is marked and stays through a style change
        let mut hand = e.clone();
        if let Geo::Mleader(l) = &mut hand.geo {
            l.h = Some(9.0);
        }
        let marked = mark_override(&e, &hand);
        assert_eq!(marked.extra.get("ov"), Some(&json!(["h"])));
        d.change("hand", |x| x.replace_in(1, marked, 0)).expect("changed");
        assert_eq!(modify_style(&mut d, "Big", &json!({ "h": 7, "asz": 8 })), Ok(2));
        let a = style_of(&d, &d.get(1).cloned().expect("one")).expect("sizes");
        let b = style_of(&d, &d.get(2).cloned().expect("two")).expect("sizes");
        assert_eq!((a.h, a.asz, b.h, b.asz), (9.0, 8.0, 7.0, 8.0));
        assert_eq!(modify_style(&mut d, "Big", &json!({ "h": 7 })), Ok(0));
        assert_eq!(modify_style(&mut d, "Standard", &json!({})), Err(MlsError::Standard));
        // rename: the users follow; delete: refused in use, then allowed when none
        assert_eq!(rename_style(&mut d, "Big", "Huge"), Ok("Huge".to_string()));
        assert_eq!(d.get(2).and_then(|e| e.extra.get("mls")).cloned(), Some(json!("Huge")));
        assert_eq!(delete_style(&mut d, "Huge"), Err(MlsError::InUse(2)));
        assert_eq!(apply_style(&mut d, &[1, 2, 99], "Standard"), Ok(2));
        assert!(d.get(1).is_some_and(|e| e.extra.get("mls").is_none() && e.extra.get("ov").is_none()));
        assert_eq!(set_current(&mut d, "Huge"), Ok("Huge".to_string()));
        assert_eq!(delete_style(&mut d, "Huge"), Err(MlsError::Current));
        set_current(&mut d, "Standard").expect("back");
        assert_eq!(delete_style(&mut d, "huge"), Ok(()));
        assert_eq!(names(&d), ["Standard"]);
        assert_eq!(delete_style(&mut d, "Standard"), Err(MlsError::Standard));
        assert_eq!(rename_style(&mut d, "x", "y"), Err(MlsError::Missing));
    }

    #[test]
    fn named_style_sizes_are_scaled_standard_is_not() {
        let mut d = doc();
        d.current.dim.insert("scale".into(), json!(2));
        assert_eq!(standard_fields(&d).asz, 5.0);
        save_style(&mut d, "S", &json!({ "asz": 3, "gap": 1 }), None).expect("saved");
        let f = fields_of(&d, "S").expect("fields");
        assert_eq!(scaled(&d, &f, "S").asz, 6.0);
        assert_eq!(scaled(&d, &f, "Standard").asz, 3.0);
    }

    #[test]
    fn hostile_meta_and_a_landing_off() {
        let mut d = doc();
        let mut patch = Map::new();
        patch.insert("mleaderStyles".into(), json!({ "list": { "ok": { "asz": "x" }, "bad<": {} }, "cur": 5 }));
        d.change("meta", |x| x.set_meta(&patch)).expect("set");
        assert_eq!(names(&d), ["Standard", "ok"]);
        assert_eq!(fields_of(&d, "OK").map(|s| s.asz), Some(2.5));
        modify_style(&mut d, "ok", &json!({ "land": false })).expect("modified");
        apply_style(&mut d, &[1], "ok").expect("applied");
        let sz = style_of(&d, &d.get(1).cloned().expect("one")).expect("sizes");
        assert_eq!(sz.dogleg, 0.0);
    }
}
