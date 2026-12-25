//! classes.js (CadCraft 0.16.0, from 0.8 SU.912): classes, a second way to organise a drawing next to layers.
//!
//! A class is `{ name, color, lt, lw, fill, textStyle, visible, auto }`; the table is `doc.meta.classes` (sorted by name,
//! "None" first and always there). An object's class lives in its extended data under `CADCRAFT_CLASS`:
//! `[[1000, name], [1070, byClass flags]]`. Resolution order: object, class, layer ([`resolve_style`]); a viewport's class
//! overrides come last. Function names are the reference's in snake_case.
//!
//! Not ported (they need the session, not the model): `setActive` / `activeClass` / `stampActiveClass` /
//! `installClassHook` (they stand on `doc.current.cls` and `Doc.editHooks`, which `cc-cad`'s `Doc` does not have;
//! [`stamped`] is the pure part of the stamp) and the `doc.current.cls` follow-up inside `renameClass` / `deleteClass`.
//! One deliberate difference: `classList` in the reference hands back an already sorted table as it is, without cleaning
//! each record; here the table is always cleaned (a record with a bad colour is dropped to null, not kept).

use std::string::{String, ToString};
use std::vec::Vec;

use serde_json::{Map, Value};

use crate::doc::{Block, Doc, DocError, MODEL, SpaceId};
use crate::entity::{Color, Entity, Geo};
use crate::js;

pub const NONE: &str = "None";
pub const SEP: char = '-';
pub const APP: &str = "CADCRAFT_CLASS";
/// `BY`: which attributes come from the class.
pub const BY_COLOR: i64 = 1;
pub const BY_LT: i64 = 2;
pub const BY_LW: i64 = 4;
pub const BY_FILL: i64 = 8;
pub const BY_TEXT_STYLE: i64 = 16;
pub const BY_ALL: i64 = 31;
const MAX_NAME: usize = 255;
const MAX_CLASSES: usize = 5000;

fn is_ctrl(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}')
}
fn strip_ctrl(s: &str) -> String {
    s.chars().filter(|c| !is_ctrl(*c)).collect()
}
fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}
/// `a < b` as JS compares strings: by UTF-16 code unit.
fn cmp16(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

// ---------------------------------------------------------------------------- names

/// `cleanName` for a string: a usable class name ("Walls - Ext" -> "Walls-Ext"), or None. "none" in any case is None.
pub fn clean_name(s: &str) -> Option<String> {
    let stripped = strip_ctrl(s);
    let mut parts: Vec<String> = Vec::new();
    for p in stripped.split(SEP) {
        let words: Vec<&str> = js::trim(p).split(js::is_ws).filter(|w| !w.is_empty()).collect();
        let one = words.join(" ");
        if one.is_empty() {
            return None;
        }
        parts.push(one);
    }
    let n = parts.join("-");
    if len16(&n) > MAX_NAME {
        return None;
    }
    Some(if n.to_lowercase() == "none" { NONE.to_string() } else { n })
}
/// `cleanName` for any JSON value (only a string or a number is a name).
pub fn clean_name_value(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => clean_name(s),
        Value::Number(_) => clean_name(&js::to_js_string(v)),
        _ => None,
    }
}
pub fn parent_of(n: &str) -> Option<String> {
    match n.rfind(SEP) {
        Some(i) if i > 0 => Some(n[..i].to_string()),
        _ => None,
    }
}
pub fn depth(n: &str) -> usize {
    n.split(SEP).count().saturating_sub(1)
}
/// name is parent or under it (case-insensitive).
pub fn is_under(name: &str, parent: &str) -> bool {
    let a = name.to_lowercase();
    let p = parent.to_lowercase();
    a == p || a.starts_with(&format!("{p}{SEP}"))
}
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

// ---------------------------------------------------------------------------- an object's class

fn xd_items(e: &Entity) -> Option<&Vec<Value>> {
    e.extra.get("xd")?.as_object()?.get(APP)?.as_array()
}
fn item_with_code(items: &[Value], code: f64) -> Option<&Value> {
    items.iter().find_map(|it| {
        let a = it.as_array()?;
        (js::to_number(a.first()?) == code).then_some(it)
    })
}
fn unescape_dxf(s: &str) -> String {
    if !s.contains("\\U+") {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        if c == '\\' && chars.get(i + 1) == Some(&'U') && chars.get(i + 2) == Some(&'+') {
            let hex: String = chars.iter().skip(i + 3).take(4).collect();
            if hex.chars().count() == 4 && hex.chars().all(|h| h.is_ascii_hexdigit()) {
                if let Some(u) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(u);
                } else {
                    // a lone surrogate (String.fromCharCode) has no char here: U+FFFD
                    out.push('\u{FFFD}');
                }
                i += 7;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}
/// The object's class name (None when it has none).
pub fn class_of(e: &Entity) -> String {
    xd_items(e)
        .and_then(|x| item_with_code(x, 1000.0))
        .and_then(|it| {
            // String(s[1]): a missing second item is "undefined"
            let text = it.as_array()?.get(1).map_or_else(|| "undefined".to_string(), js::to_js_string);
            clean_name(&unescape_dxf(&text))
        })
        .unwrap_or_else(|| NONE.to_string())
}
/// Which attributes the object takes from its class (BY bits).
pub fn by_class_of(e: &Entity) -> i64 {
    let Some(f) = xd_items(e).and_then(|x| item_with_code(x, 1070.0)).and_then(|it| it.as_array()?.get(1)) else {
        return 0;
    };
    let n = js::to_number(f);
    js_int32(n) & BY_ALL
}
#[allow(clippy::cast_possible_truncation)]
fn js_int32(n: f64) -> i64 {
    js::int32(n) as i64
}
/// A copy of the object in class `name` with ByClass `flags` (None = keep the object's). None with no flags drops the xdata.
pub fn with_class(e: &Entity, name: &str, flags: Option<i64>) -> Entity {
    let n = clean_name(name).unwrap_or_else(|| NONE.to_string());
    let flags = flags.unwrap_or_else(|| by_class_of(e)) & BY_ALL;
    let mut xd: Map<String, Value> = e.extra.get("xd").and_then(Value::as_object).cloned().unwrap_or_default();
    xd.remove(APP);
    if n != NONE || flags != 0 {
        let mut items = vec![Value::Array(vec![Value::from(1000), Value::String(n)])];
        if flags != 0 {
            items.push(Value::Array(vec![Value::from(1070), Value::from(flags)]));
        }
        xd.insert(APP.to_string(), Value::Array(items));
    }
    let mut out = e.clone();
    if xd.is_empty() {
        out.extra.remove("xd");
    } else {
        out.extra.insert("xd".to_string(), Value::Object(xd));
    }
    out
}
/// The pure part of `stampActiveClass`: a new object joins the active class (every attribute ByClass when the class is
/// "use at creation"). None when it already has a class, is a viewport, or the class is None.
pub fn stamped(doc: &Doc, e: &Entity, cls: &str) -> Option<Entity> {
    if cls == NONE || matches!(e.geo, Geo::Viewport(_)) || e.extra.get("xd").and_then(Value::as_object).is_some_and(|m| m.contains_key(APP))
    {
        return None;
    }
    let auto = get_class(doc, cls).is_some_and(|r| r.auto);
    Some(with_class(e, cls, Some(if auto { BY_ALL } else { 0 })))
}

// ---------------------------------------------------------------------------- the table

/// A class colour: an ACI number 1-255 or '#rrggbb'.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassColor {
    Aci(i64),
    Hex(String),
}
impl ClassColor {
    pub fn to_value(&self) -> Value {
        match self {
            ClassColor::Aci(n) => Value::from(*n),
            ClassColor::Hex(s) => Value::String(s.clone()),
        }
    }
}
/// `colorOk` as a parse: an integer 1-255 or '#rrggbb' (any case).
#[allow(clippy::cast_possible_truncation)]
fn color_ok(v: &Value) -> Option<ClassColor> {
    match v {
        Value::Number(n) => {
            let x = n.as_f64()?;
            (x.fract() == 0.0 && (1.0..=255.0).contains(&x)).then_some(ClassColor::Aci(x as i64))
        }
        Value::String(s) => {
            let b = s.as_bytes();
            (b.len() == 7 && b.first() == Some(&b'#') && b.iter().skip(1).all(u8::is_ascii_hexdigit)).then(|| ClassColor::Hex(s.clone()))
        }
        _ => None,
    }
}
fn str_ok(v: Option<&Value>, max: usize) -> Option<String> {
    let s = v?.as_str()?;
    (!js::trim(s).is_empty() && len16(s) <= max).then(|| js::trim(&strip_ctrl(s)).to_string())
}

/// One class record.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassRec {
    pub name: String,
    pub color: Option<ClassColor>,
    pub lt: Option<String>,
    pub lw: Option<f64>,
    pub fill: Option<ClassColor>,
    pub text_style: Option<String>,
    pub visible: bool,
    pub auto: bool,
}
impl ClassRec {
    pub fn new(name: &str) -> ClassRec {
        ClassRec { name: name.to_string(), color: None, lt: None, lw: None, fill: None, text_style: None, visible: true, auto: false }
    }
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("name".into(), Value::String(self.name.clone()));
        m.insert("color".into(), self.color.as_ref().map_or(Value::Null, ClassColor::to_value));
        m.insert("lt".into(), self.lt.clone().map_or(Value::Null, Value::String));
        m.insert("lw".into(), self.lw.map_or(Value::Null, crate::entity::num));
        m.insert("fill".into(), self.fill.as_ref().map_or(Value::Null, ClassColor::to_value));
        m.insert("textStyle".into(), self.text_style.clone().map_or(Value::Null, Value::String));
        m.insert("visible".into(), Value::Bool(self.visible));
        m.insert("auto".into(), Value::Bool(self.auto));
        Value::Object(m)
    }
}

/// `cleanClass`: a class record from anything (a file is untrusted) -> the clean record, or None.
pub fn clean_class(r: &Value) -> Option<ClassRec> {
    let o = r.as_object()?;
    let name = clean_name_value(o.get("name")?)?;
    let lower = |v: Option<&Value>| match v {
        Some(Value::String(s)) => Value::String(s.to_lowercase()),
        Some(x) => x.clone(),
        None => Value::Null,
    };
    let lw =
        o.get("lw").and_then(Value::as_f64).filter(|w| w.is_finite() && (0.0..=2.11).contains(w)).map(|w| js::round(w * 100.0) / 100.0);
    Some(ClassRec {
        name,
        color: color_ok(&lower(o.get("color"))),
        lt: str_ok(o.get("lt"), 255),
        lw,
        fill: color_ok(&lower(o.get("fill"))),
        text_style: str_ok(o.get("textStyle"), 255),
        visible: o.get("visible") != Some(&Value::Bool(false)),
        auto: o.get("auto") == Some(&Value::Bool(true)),
    })
}
pub fn by_name(a: &ClassRec, b: &ClassRec) -> std::cmp::Ordering {
    cmp16(&a.name.to_lowercase(), &b.name.to_lowercase())
}
fn sort_none_first(out: &mut [ClassRec]) {
    out.sort_by(|a, b| match (a.name == NONE, b.name == NONE) {
        (true, true) => std::cmp::Ordering::Equal,
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => by_name(a, b),
    });
}
/// `cleanClasses`: a list of class records (untrusted) -> clean, unique by name (first wins), sorted, None first, at most 5000.
pub fn clean_classes(list: &[Value]) -> Vec<ClassRec> {
    let mut out: Vec<ClassRec> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for r in list {
        let Some(c) = clean_class(r) else { continue };
        if !seen.insert(c.name.to_lowercase()) {
            continue;
        }
        out.push(c);
        if out.len() >= MAX_CLASSES {
            break;
        }
    }
    if !seen.contains("none") {
        out.push(ClassRec::new(NONE));
    }
    sort_none_first(&mut out);
    out
}
fn raw_list(doc: &Doc) -> Vec<Value> {
    doc.meta.get("classes").and_then(Value::as_array).cloned().unwrap_or_default()
}
/// The drawing's classes (None first).
pub fn class_list(doc: &Doc) -> Vec<ClassRec> {
    clean_classes(&raw_list(doc))
}
/// `classMap`: lower-case name -> record.
pub fn class_map(doc: &Doc) -> std::collections::HashMap<String, ClassRec> {
    class_list(doc).into_iter().map(|c| (c.name.to_lowercase(), c)).collect()
}
pub fn get_class(doc: &Doc, name: &str) -> Option<ClassRec> {
    class_list(doc).into_iter().find(|c| same(&c.name, name))
}
fn ovr_of<'a>(ov: Option<&'a Value>, name: &str) -> Option<&'a Value> {
    let m = ov?.as_object()?;
    if let Some(v) = m.get(name).filter(|v| js::truthy(Some(v))) {
        return Some(v);
    }
    m.iter().find(|(k, _)| same(k, name)).map(|(_, v)| v)
}
fn vis_in(map: &std::collections::HashMap<String, ClassRec>, name: &str, ov: Option<&Value>) -> bool {
    let mut n = Some(name.to_string());
    while let Some(cur) = n {
        if map.get(&cur.to_lowercase()).is_some_and(|c| !c.visible) {
            return false;
        }
        if ov.is_some() && js::truthy(ovr_of(ov, &cur).and_then(|o| o.get("hidden"))) {
            return false;
        }
        n = parent_of(&cur);
    }
    true
}
/// Shown: the class and every class above it visible, and no hidden override on any of them.
pub fn is_visible(doc: &Doc, name: &str, vp_overrides: Option<&Value>) -> bool {
    vis_in(&class_map(doc), name, vp_overrides)
}
/// `shownByClass`: false for an object whose class (or a class above it) is hidden.
pub fn shown_by_class(doc: &Doc, e: &Entity) -> bool {
    if !doc.meta.contains_key("classes") || !e.extra.get("xd").and_then(Value::as_object).is_some_and(|m| m.contains_key(APP)) {
        return true;
    }
    is_visible(doc, &class_of(e), None)
}

/// `eachObject`: every object of the drawing (model, sheets, block definitions).
pub fn each_object(doc: &Doc, mut f: impl FnMut(&Entity)) {
    for e in doc.space_entities(MODEL) {
        f(e);
    }
    for l in &doc.layouts {
        for e in doc.space_entities(l.space) {
            f(e);
        }
    }
    for b in doc.blocks.values() {
        for e in b.entities.iter() {
            f(e);
        }
    }
}
/// `classUses`: (class name as the table spells it, how many objects), in first-seen order.
pub fn class_uses(doc: &Doc) -> Vec<(String, usize)> {
    let m = class_map(doc);
    let mut out: Vec<(String, usize)> = Vec::new();
    each_object(doc, |e| {
        let n = class_of(e);
        let k = m.get(&n.to_lowercase()).map_or(n, |r| r.name.clone());
        if let Some(slot) = out.iter_mut().find(|(x, _)| *x == k) {
            slot.1 += 1;
        } else {
            out.push((k, 1));
        }
    });
    out
}
/// `ensureUsed`: the table plus every class an object names that the table lacks (and their parents), as a new clean list.
pub fn ensure_used(doc: &Doc) -> Vec<ClassRec> {
    let list = raw_list(doc);
    let mut have: std::collections::HashSet<String> =
        list.iter().map(|c| c.get("name").map_or("undefined".to_string(), js::to_js_string).to_lowercase()).collect();
    let mut add: Vec<Value> = Vec::new();
    each_object(doc, |e| {
        let mut n = Some(class_of(e));
        while let Some(cur) = n {
            if cur == NONE {
                break;
            }
            if have.insert(cur.to_lowercase()) {
                let mut m = Map::new();
                m.insert("name".into(), Value::String(cur.clone()));
                add.push(Value::Object(m));
            }
            n = parent_of(&cur);
        }
    });
    let mut all = list;
    all.extend(add);
    clean_classes(&all)
}

// ---------------------------------------------------------------------------- edits

/// `ClassError`: `code` is 'name' | 'exists' | 'missing' | 'none'.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassError {
    Class { code: &'static str, name: String },
    Doc(DocError),
}
impl From<DocError> for ClassError {
    fn from(e: DocError) -> Self {
        ClassError::Doc(e)
    }
}
fn cerr(code: &'static str, name: &str) -> ClassError {
    ClassError::Class { code, name: name.to_string() }
}
fn set_list(doc: &mut Doc, list: &[Value]) -> Result<(), DocError> {
    let cleaned: Vec<Value> = clean_classes(list).iter().map(ClassRec::to_value).collect();
    let mut patch = Map::new();
    patch.insert("classes".into(), Value::Array(cleaned));
    doc.set_meta(&patch)
}
fn name_only(n: &str) -> Value {
    let mut m = Map::new();
    m.insert("name".into(), Value::String(n.to_string()));
    Value::Object(m)
}
fn meta_lists(doc: &Doc, name: &str) -> bool {
    raw_list(doc).iter().any(|x| same(&x.get("name").map_or("undefined".to_string(), js::to_js_string), name))
}

/// Add a class (and any missing parents). `rec` is a name string or a record. Errors 'name' | 'exists'.
pub fn add_class(doc: &mut Doc, rec: &Value, label: &str) -> Result<ClassRec, ClassError> {
    let as_rec = match rec {
        Value::String(_) => {
            let mut m = Map::new();
            m.insert("name".into(), rec.clone());
            Value::Object(m)
        }
        v => v.clone(),
    };
    let shown = rec.get("name").unwrap_or(rec);
    let c = match clean_class(&as_rec) {
        Some(c) if c.name != NONE => c,
        _ => return Err(cerr("name", &js::to_js_string(shown))),
    };
    if meta_lists(doc, &c.name) {
        return Err(cerr("exists", &c.name));
    }
    let name = c.name.clone();
    doc.change(label, |d| {
        let mut list: Vec<Value> = class_list(d).iter().filter(|x| !same(&x.name, &name)).map(ClassRec::to_value).collect();
        list.push(c.to_value());
        let mut p = parent_of(&name);
        while let Some(pn) = p {
            if !list.iter().any(|x| same(&x.get("name").map_or(String::new(), js::to_js_string), &pn)) {
                list.push(name_only(&pn));
            }
            p = parent_of(&pn);
        }
        set_list(d, &list)
    })?;
    get_class(doc, &name).ok_or_else(|| cerr("missing", &name))
}
/// Change a class's attributes (`patch` is an object: color, lt, lw, fill, textStyle, visible, auto).
pub fn update_class(doc: &mut Doc, name: &str, patch: &Value, label: &str) -> Result<ClassRec, ClassError> {
    let cur = get_class(doc, name).ok_or_else(|| cerr("missing", name))?;
    let mut m = cur.to_value().as_object().cloned().unwrap_or_default();
    if let Some(p) = patch.as_object() {
        for (k, v) in p {
            m.insert(k.clone(), v.clone());
        }
    }
    m.insert("name".into(), Value::String(cur.name.clone()));
    let next = clean_class(&Value::Object(m)).ok_or_else(|| cerr("name", name))?;
    let cname = cur.name.clone();
    doc.change(label, |d| {
        let list: Vec<Value> = class_list(d).iter().map(|x| if x.name == cname { next.to_value() } else { x.to_value() }).collect();
        set_list(d, &list)
    })?;
    get_class(doc, &cname).ok_or_else(|| cerr("missing", &cname))
}
pub fn set_visible(doc: &mut Doc, name: &str, visible: bool, label: &str) -> Result<ClassRec, ClassError> {
    update_class(doc, name, &serde_json::json!({ "visible": visible }), label)
}

/// `n.slice(len)` in UTF-16 units.
fn slice_from16(n: &str, len: usize) -> String {
    let u: Vec<u16> = n.encode_utf16().skip(len).collect();
    String::from_utf16_lossy(&u)
}

/// Re-class every object whose class `map` sends to another name, and the keys of viewport overrides (`vp_map`, None drops
/// the key). Returns the number of objects changed.
fn reclass(doc: &mut Doc, map: &dyn Fn(&str) -> String, vp_map: &dyn Fn(&str) -> Option<String>) -> Result<usize, DocError> {
    let vp_fix = |e: &Entity| -> Option<Entity> {
        if !matches!(e.geo, Geo::Viewport(_)) {
            return None;
        }
        let vpc = e.extra.get("vpc")?.as_object()?;
        let mut out = Map::new();
        let mut changed = false;
        for (k, v) in vpc {
            let to = vp_map(k);
            if to.as_deref() != Some(k.as_str()) {
                changed = true;
            }
            if let Some(t) = to {
                out.insert(t, v.clone());
            }
        }
        if !changed {
            return None;
        }
        let mut o = e.clone();
        if out.is_empty() {
            o.extra.remove("vpc");
        } else {
            o.extra.insert("vpc".to_string(), Value::Object(out));
        }
        Some(o)
    };
    let fix = |e: &Entity| -> Option<Entity> {
        let c = class_of(e);
        let to = map(&c);
        let first = if to != c { Some(with_class(e, &to, None)) } else { None };
        match vp_fix(first.as_ref().unwrap_or(e)) {
            Some(o) => Some(o),
            None => first,
        }
    };
    let mut n = 0usize;
    let mut spaces: Vec<SpaceId> = vec![MODEL];
    spaces.extend(doc.layouts.iter().map(|l| l.space));
    for s in spaces {
        let todo: Vec<(u64, Entity)> = doc.space_entities(s).filter_map(|e| Some((e.id?, fix(e)?))).collect();
        for (id, o) in todo {
            doc.update_in(id, o, s)?;
            n += 1;
        }
    }
    let names: Vec<String> = doc.blocks.keys().cloned().collect();
    for bn in names {
        let Some(b) = doc.blocks.get(&bn).cloned() else { continue };
        let mut changed = false;
        let ents: Vec<Entity> = b
            .entities
            .iter()
            .map(|e| match fix(e) {
                Some(o) => {
                    changed = true;
                    n += 1;
                    o
                }
                None => e.clone(),
            })
            .collect();
        if changed {
            doc.define_block_owned(Block { entities: ents.into(), ..b })?;
        }
    }
    Ok(n)
}

/// Rename a class; every class under it follows ("A-B" -> "C" makes "A-B-x" "C-x"), and so do its objects. Returns objects moved.
pub fn rename_class(doc: &mut Doc, from: &str, to: &str, label: &str) -> Result<usize, ClassError> {
    let cur = get_class(doc, from);
    let name = clean_name(to);
    let cur = match cur {
        Some(c) if c.name != NONE => c,
        _ => return Err(cerr("missing", from)),
    };
    let name = match name {
        Some(n) if n != NONE => n,
        _ => return Err(cerr("name", to)),
    };
    if same(&name, &cur.name) {
        if name == cur.name {
            return Ok(0);
        }
    } else if get_class(doc, &name).is_some() || is_under(&name, &cur.name) {
        return Err(cerr("exists", &name));
    }
    let cname = cur.name.clone();
    let cl = len16(&cname);
    let move_name = {
        let (cname, name) = (cname.clone(), name.clone());
        move |n: &str| if is_under(n, &cname) { format!("{name}{}", slice_from16(n, cl)) } else { n.to_string() }
    };
    let r = doc.change(label, |d| {
        let mut list: Vec<Value> = class_list(d)
            .into_iter()
            .map(|mut c| {
                if is_under(&c.name, &cname) {
                    c.name = move_name(&c.name);
                }
                c.to_value()
            })
            .collect();
        let mut p = parent_of(&name);
        while let Some(pn) = p {
            if !list.iter().any(|x| same(&x.get("name").map_or(String::new(), js::to_js_string), &pn)) {
                list.push(name_only(&pn));
            }
            p = parent_of(&pn);
        }
        set_list(d, &list)?;
        reclass(d, &|n| move_name(n), &|n| Some(move_name(n)))
    })?;
    Ok(r)
}

/// Delete a class and every class under it; their objects go to `to` (None = None). Returns objects moved.
pub fn delete_class(doc: &mut Doc, name: &str, to: Option<&str>, label: &str) -> Result<usize, ClassError> {
    let cur = get_class(doc, name).ok_or_else(|| cerr("missing", name))?;
    if cur.name == NONE {
        return Err(cerr("none", name));
    }
    let dest = to.and_then(clean_name).unwrap_or_else(|| NONE.to_string());
    if dest != NONE && (get_class(doc, &dest).is_none() || is_under(&dest, &cur.name)) {
        return Err(cerr("missing", to.unwrap_or("")));
    }
    let cname = cur.name.clone();
    let r = doc.change(label, |d| {
        let list: Vec<Value> = class_list(d).iter().filter(|c| !is_under(&c.name, &cname)).map(ClassRec::to_value).collect();
        set_list(d, &list)?;
        reclass(d, &|n| if is_under(n, &cname) { dest.clone() } else { n.to_string() }, &|n| {
            if is_under(n, &cname) { None } else { Some(n.to_string()) }
        })
    })?;
    Ok(r)
}

/// Put objects (ids in `space`) in a class; `flags` None = keep each one's ByClass flags. Adds the class if new. Returns how many changed.
pub fn set_class_of(doc: &mut Doc, ids: &[u64], name: &str, flags: Option<i64>, space: SpaceId, label: &str) -> Result<usize, ClassError> {
    let n = clean_name(name).ok_or_else(|| cerr("name", name))?;
    let r = doc.change(label, |d| {
        if n != NONE && !meta_lists(d, &n) {
            // add_class cannot fail here: the name is clean and not in the table
            let mut m = Map::new();
            m.insert("name".into(), Value::String(n.clone()));
            let c = clean_class(&Value::Object(m)).ok_or(DocError::NotInChange)?;
            let mut list: Vec<Value> = class_list(d).iter().map(ClassRec::to_value).collect();
            list.push(c.to_value());
            let mut p = parent_of(&n);
            while let Some(pn) = p {
                if !list.iter().any(|x| same(&x.get("name").map_or(String::new(), js::to_js_string), &pn)) {
                    list.push(name_only(&pn));
                }
                p = parent_of(&pn);
            }
            set_list(d, &list)?;
        }
        let spelled = get_class(d, &n).map_or_else(|| n.clone(), |c| c.name);
        let mut k = 0usize;
        for id in ids {
            let Some(e) = d.space_map(space).and_then(|m| m.get(id)).cloned() else { continue };
            if matches!(e.geo, Geo::Viewport(_)) {
                continue;
            }
            let o = with_class(&e, &spelled, Some(flags.unwrap_or_else(|| by_class_of(&e))));
            if class_of(&o) == class_of(&e) && by_class_of(&o) == by_class_of(&e) {
                continue;
            }
            d.update_in(*id, o, space)?;
            k += 1;
        }
        Ok(k)
    })?;
    Ok(r)
}

// ---------------------------------------------------------------------------- styles

fn texty(t: &str) -> bool {
    matches!(t, "text" | "mtext" | "attdef")
}

/// Where a resolved value came from: "object" | "class" | "layer" | "override" | "block".
#[derive(Clone, Debug, PartialEq)]
pub struct StyleSrc {
    pub color: &'static str,
    pub lt: &'static str,
    pub lw: &'static str,
    pub fill: Option<&'static str>,
    pub text_style: Option<&'static str>,
}
/// `resolveStyle`'s answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub cls: String,
    pub visible: bool,
    pub color: Value,
    pub lt: String,
    pub lw: f64,
    pub fill: Option<Value>,
    pub text_style: Option<String>,
    pub src: StyleSrc,
}

fn ov_color(ov: Option<&Value>, key: &str) -> Option<Value> {
    let v = ov?.get(key)?;
    color_ok(v).map(|_| v.clone())
}
fn ov_lw(ov: Option<&Value>) -> Option<f64> {
    js::finite(ov?.get("lw")).filter(|w| *w >= 0.0)
}

/// How an object draws: object, class, layer, then the viewport's class overrides.
pub fn resolve_style(e: &Entity, doc: &Doc, vp_overrides: Option<&Value>, parent_layer: Option<&str>) -> Resolved {
    let cls = class_of(e);
    let rec = get_class(doc, &cls);
    let by = by_class_of(e);
    let ov = ovr_of(vp_overrides, &cls);
    let lname = if e.layer_str() == "0" && parent_layer.is_some() { parent_layer.unwrap_or("0") } else { e.layer_str() };
    let layer = doc.layers.get(lname);
    // colour
    let (mut color, mut sc): (Value, &'static str);
    match (&rec, &e.color) {
        (Some(r), _) if by & BY_COLOR != 0 && r.color.is_some() => {
            color = r.color.as_ref().map_or(Value::Null, ClassColor::to_value);
            sc = "class";
        }
        (_, Some(Color::Num(n))) if *n == 0.0 => {
            color = Value::from(0);
            sc = "block";
        }
        (_, None | Some(Color::Null)) | (_, Some(Color::Num(256.0))) => {
            color = match layer.map(|l| &l.color) {
                Some(Color::Null) | None => Value::from(7),
                Some(c) => c.to_value(),
            };
            sc = "layer";
        }
        (_, Some(c)) => {
            color = c.to_value();
            sc = "object";
        }
    }
    if let Some(c) = ov_color(ov, "color") {
        if sc == "class" || sc == "layer" {
            color = c;
            sc = "override";
        }
    }
    // linetype
    let (lt, slt): (String, &'static str) = match (&rec, &e.lt) {
        (Some(r), _) if by & BY_LT != 0 && r.lt.as_deref().is_some_and(|s| !s.is_empty()) => (r.lt.clone().unwrap_or_default(), "class"),
        (_, Some(Some(s))) if s.to_uppercase() == "BYBLOCK" => ("ByBlock".to_string(), "block"),
        (_, None | Some(None)) => {
            (layer.and_then(|l| l.linetype.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Continuous".to_string()), "layer")
        }
        (_, Some(Some(s))) if s.is_empty() || s.to_uppercase() == "BYLAYER" => {
            (layer.and_then(|l| l.linetype.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Continuous".to_string()), "layer")
        }
        (_, Some(Some(s))) => (s.clone(), "object"),
    };
    // lineweight
    let (mut lw, mut slw): (f64, &'static str) = match (&rec, &e.lw) {
        (Some(r), _) if by & BY_LW != 0 && r.lw.is_some() => (r.lw.unwrap_or(0.0), "class"),
        (_, Some(Some(w))) if *w == -2.0 => (-2.0, "block"),
        (_, None | Some(None)) => (layer.and_then(|l| l.lineweight).filter(|w| w.is_finite()).unwrap_or(-3.0), "layer"),
        (_, Some(Some(w))) if *w == -1.0 => (layer.and_then(|l| l.lineweight).filter(|w| w.is_finite()).unwrap_or(-3.0), "layer"),
        (_, Some(Some(w))) => (*w, "object"),
    };
    if let Some(w) = ov_lw(ov) {
        if slw == "class" || slw == "layer" {
            lw = w;
            slw = "override";
        }
    }
    // fill (hatches)
    let mut fill: Option<Value> = None;
    let mut sfill: Option<&'static str> = None;
    if e.typ() == "hatch" {
        let (mut f, mut s): (Value, &'static str) = match &rec {
            Some(r) if by & BY_FILL != 0 && r.fill.is_some() => (r.fill.as_ref().map_or(Value::Null, ClassColor::to_value), "class"),
            _ => (color.clone(), sc),
        };
        if let Some(c) = ov_color(ov, "fill") {
            if s == "class" || s == "layer" || s == "override" {
                f = c;
                s = "override";
            }
        }
        fill = Some(f);
        sfill = Some(s);
    }
    // text style
    let mut text_style = None;
    let mut sts = None;
    if texty(e.typ()) {
        match &rec {
            Some(r) if by & BY_TEXT_STYLE != 0 && r.text_style.as_deref().is_some_and(|s| !s.is_empty()) => {
                text_style = r.text_style.clone();
                sts = Some("class");
            }
            _ => {
                text_style = Some(e.get("style").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("Standard").to_string());
                sts = Some("object");
            }
        }
    }
    Resolved {
        visible: is_visible(doc, &cls, vp_overrides),
        cls,
        color,
        lt,
        lw,
        fill,
        text_style,
        src: StyleSrc { color: sc, lt: slt, lw: slw, fill: sfill, text_style: sts },
    }
}

/// What `classView`'s function answers for one object.
#[derive(Clone, Debug, PartialEq)]
pub enum ViewOut {
    /// the object's class (or one above it) is hidden
    Hidden,
    /// unchanged
    Same,
    /// a copy with the ByClass / overridden values written in
    Changed(Box<Entity>),
}
/// `classView`: what walk runs on every object it draws.
#[derive(Clone, Debug)]
pub struct ClassView {
    map: std::collections::HashMap<String, ClassRec>,
    ov: Option<Value>,
}
/// None when the drawing has no classes (beyond None, visible) and no overrides, else the view.
pub fn class_view(doc: &Doc, vp_overrides: Option<&Value>) -> Option<ClassView> {
    let list = class_list(doc);
    let ov = vp_overrides.filter(|v| v.as_object().is_some_and(|m| !m.is_empty())).cloned();
    if list.len() <= 1 && list.first().is_none_or(|c| c.visible) && ov.is_none() {
        return None;
    }
    Some(ClassView { map: list.into_iter().map(|c| (c.name.to_lowercase(), c)).collect(), ov })
}
impl ClassView {
    pub fn apply(&self, e: &Entity) -> ViewOut {
        if matches!(e.geo, Geo::Viewport(_)) {
            return ViewOut::Same;
        }
        let cls = class_of(e);
        let ov = self.ov.as_ref();
        if !vis_in(&self.map, &cls, ov) {
            return ViewOut::Hidden;
        }
        let by = by_class_of(e);
        let rec = if by != 0 || ov.is_some() { self.map.get(&cls.to_lowercase()) } else { None };
        let o = if ov.is_some() { ovr_of(ov, &cls) } else { None };
        if by == 0 && o.is_none() {
            return ViewOut::Same;
        }
        let mut v = e.to_value();
        let Some(obj) = v.as_object_mut() else { return ViewOut::Same };
        let mut changed = false;
        let mut put = |k: &str, val: Value| {
            obj.insert(k.to_string(), val);
            changed = true;
        };
        let color_from_class = by & BY_COLOR != 0 && rec.is_some_and(|r| r.color.is_some());
        let color_free = color_from_class || matches!(e.color, None | Some(Color::Null)) || e.color == Some(Color::Num(256.0));
        if color_from_class {
            put("color", rec.and_then(|r| r.color.as_ref()).map_or(Value::Null, ClassColor::to_value));
        }
        if let Some(c) = ov_color(o, "color") {
            if color_free {
                put("color", c);
            }
        }
        if e.typ() == "hatch" {
            let fill_from_class = by & BY_FILL != 0 && rec.is_some_and(|r| r.fill.is_some());
            if fill_from_class {
                put("color", rec.and_then(|r| r.fill.as_ref()).map_or(Value::Null, ClassColor::to_value));
            }
            if let Some(c) = ov_color(o, "fill") {
                if fill_from_class || color_free {
                    put("color", c);
                }
            }
        }
        if by & BY_LT != 0 {
            if let Some(lt) = rec.and_then(|r| r.lt.clone()).filter(|s| !s.is_empty()) {
                put("lt", Value::String(lt));
            }
        }
        let lw_from_class = by & BY_LW != 0 && rec.is_some_and(|r| r.lw.is_some());
        if lw_from_class {
            put("lw", rec.and_then(|r| r.lw).map_or(Value::Null, crate::entity::num));
        }
        if let Some(w) = ov_lw(o) {
            if lw_from_class || matches!(e.lw, None | Some(None)) || e.lw == Some(Some(-1.0)) {
                put("lw", crate::entity::num(w));
            }
        }
        if texty(e.typ()) && by & BY_TEXT_STYLE != 0 {
            if let Some(s) = rec.and_then(|r| r.text_style.clone()).filter(|s| !s.is_empty()) {
                put("style", Value::String(s));
            }
        }
        if changed { ViewOut::Changed(Box::new(Entity::from_value(&v))) } else { ViewOut::Same }
    }
}
