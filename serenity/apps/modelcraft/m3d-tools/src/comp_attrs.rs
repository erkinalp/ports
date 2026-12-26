//! comp-attrs.js (0.16) — components with attributes and formulas. Ported from `modelcraft-v0.16.0/app/comp-attrs.js`.
//!
//! The original component definition keeps `def.attrs = {list, rules}` (stored by `cc_m3d::attrs`):
//!   list  [{name, kind: 'length' | 'number' | 'choice', text, choices?, axis?, label?, min?, max?}]
//!         `text` is the usual value: a length, a number, a calculation that may name other attributes (and the
//!         model's variables), or one of the choices. An attribute with an `axis` is the component's size along red,
//!         green or blue. `min` and `max` (formulas) are the limits of a length or a number.
//!   rules [{part: placement id in the definition, prop: 'pos' | 'size' | 'copies' | 'spacing' | 'hidden' | 'material',
//!           axis: 'x' | 'y' | 'z' (not for hidden and material), text}]
//! A placement with its own values points at a copy of the original made from them: `dyn = {src, size, values}`
//! (values: name → typed text, only those that differ from the usual ones). The parts' definitions stay shared.
//!
//! - [`evaluator`] / [`Evaluator`]: the values of the attributes (the placement's own `values` over the usual ones)
//!   and of any formula naming them: `value`, `number`, `length`, `truth`, `paint`; a ternary `a ? b : c` and one
//!   comparison (`= == != <> < > <= >=`, and ≤ ≥ ≠) on top of `lencalc`.
//! - [`clean_attrs`], [`clean_values`], [`attr_name_problem`]: checked data from a file or a dialog (re-exported
//!   from `cc_m3d::attrs` for the table and the values).
//! - [`origin_of`], [`has_attrs`]: the original a definition with attributes was made from.
//! - [`build_param`] (`buildParam`): a new definition: `src` as the values say (parts placed by the rules).
//! - [`rebuild_copies`] (`rebuildCopies`): make every copy of `src` again after its attributes or rules changed.
//! - [`length_text`], [`own_text`]: a length as text that reads back to the same number; a typed value kept with
//!   its unit (a bare number for a length gets the unit of the model it was typed in).
//! - [`size_values`] (`sizeValues`): a copy's values with the size attributes set for a size `[x, y, z]`.
//! - [`scale_by_attrs`] (`scaleByAttrs`): the Scale tool on one placement of a component with size attributes: the
//!   pull changes the attributes and the component is made again, so nothing is distorted.
//!
//! Too many copies are refused with `at most 500 copies.`; every other refusal is the JS's message (an `AttrError`
//! there). Errors are `Result<_, cc_m3d::Error>`: `Error::Msg` is the JS `Error` with its message, `Error::Type` a
//! V8 TypeError the JS would raise on the same input (calling `value` with an unknown name, or `fill` on a
//! definition without a table).
//!
//! Spec gaps: `partMatrices`' repeat makes at most `dynamic::MAX_REPEAT` offsets (the JS has none); a hand-built
//! rule without an axis on a property that needs one is skipped (the JS reads `undefined`); a hand-built attribute
//! table may name the same attribute twice (the JS map keeps the last; here `by_key` does too).

use std::collections::{HashMap, HashSet};

pub use cc_m3d::attrs::{
    AXES, Attr, AttrRule, Attrs, KINDS, MAX_ATTRS, MAX_COPIES, MAX_RULES, NEEDS_AXIS, PROPS, attrs_to_value, clean_attrs, clean_values,
    values_to_value,
};
use cc_m3d::def::{Def, Dyn, Inst};
use cc_m3d::error::{Error, Res};
use cc_m3d::file::{Fail, def_from_json, def_value};
use cc_m3d::js;
use cc_m3d::lencalc::{CalcResult, NameValue, calc, names_in};
use cc_m3d::model::{Model, place};
use cc_m3d::omap::OMap;
use cc_m3d::ops::Sel;
use cc_m3d::paint::is_paint;
use cc_m3d::units::format_length;
use cc_m3d::variables::{Lookup, lookup_of, name_key, name_problem};
use cc_m3d::vec::{BBox, IDENT, M4, P3, mmul, translation};

use crate::dynamic::parts_of;
use crate::i18n::t;
use crate::units::{length_atom_value, parse_length, taken_name, unit_scale};

const EPS: f64 = 1e-6;

fn bad(where_: &str, why: &str) -> Error {
    Error::Msg(t("m3d.attrs.err.at", &[("where", where_), ("why", why)]))
}

fn axis_index(a: Option<&str>) -> Option<usize> {
    let a = a?;
    AXES.iter().position(|x| *x == a)
}

/// `attrNameProblem(name)`: why a name cannot be an attribute's (the message), or None.
pub fn attr_name_problem(name: &str) -> Option<String> {
    let p = name_problem(name, &|n| taken_name(n));
    if p.is_some() { Some(t("m3d.attrs.err.name", &[("name", &cc_m3d::attrs::clean(name, 64))])) } else { None }
}

/// `originOf(model, def)`: the original a definition with attributes was made from (itself when it is the original).
pub fn origin_of<'a>(model: &'a Model, def: &'a Def) -> &'a Def {
    if let Some(dy) = &def.dyn_
        && let Some(src) = model.def(&dy.src)
    {
        return src;
    }
    def
}

/// `hasAttrs(model, def)`.
pub fn has_attrs(model: &Model, def: &Def) -> bool {
    origin_of(model, def).attrs.is_some()
}

/// A length as text that reads back to the same number.
pub fn length_text(v: f64, units: &str) -> String {
    let s = format_length(v, units);
    match parse_length(&s, units) {
        Some(back) if (back - v).abs() < 1e-6 => s,
        _ => format!("{} m", js::num_str(js::str_num(&js::to_precision(v, 12)))),
    }
}

/// Is the trimmed text a bare number of a length (`^-?[\d.\s/]+$`)?
fn bare_length_text(s: &str) -> bool {
    let mut it = s.chars();
    let first = it.next();
    let rest: Box<dyn Iterator<Item = char>> = match first {
        Some('-') => Box::new(it),
        Some(c) => Box::new(std::iter::once(c).chain(it)),
        None => return false,
    };
    let mut any = false;
    for c in rest {
        any = true;
        if !(c.is_ascii_digit() || c == '.' || c == '/' || js::is_ws(c)) {
            return false;
        }
    }
    any
}

/// What is kept of a typed value: a bare number for a length gets the unit of the model it was typed in.
pub fn own_text(kind: &str, text: &str, units: &str) -> String {
    let s = js::trim(text);
    if kind != "length" || !bare_length_text(s) {
        return s.to_string();
    }
    match parse_length(s, units) {
        Some(v) => length_text(v, units),
        None => s.to_string(),
    }
}

/// The value of one attribute.
#[derive(Clone, Debug, PartialEq)]
pub enum AttrValue {
    Length(f64),
    Number(f64),
    Choice(String),
}

impl AttrValue {
    /// Its number (NaN for a choice, as the JS's `.value` is undefined there).
    pub fn value(&self) -> f64 {
        match self {
            AttrValue::Length(v) | AttrValue::Number(v) => *v,
            AttrValue::Choice(_) => f64::NAN,
        }
    }
    pub fn is_length(&self) -> bool {
        matches!(self, AttrValue::Length(_))
    }
    pub fn word(&self) -> Option<&str> {
        match self {
            AttrValue::Choice(c) => Some(c),
            _ => None,
        }
    }
}

struct CalcOk {
    value: f64,
    unit: bool,
    number: Option<f64>,
}

/// The evaluator of one component: values of the attributes (the placement's own `values` over the usual ones) and
/// of any formula naming them.
pub struct Evaluator {
    units: String,
    plain: f64,
    model_units: String,
    list: Vec<Attr>,
    by_key: HashMap<String, usize>,
    own: HashMap<String, String>,
    outer: Option<Lookup>,
    done: HashMap<String, AttrValue>,
    path: HashSet<String>,
}

impl core::fmt::Debug for Evaluator {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Evaluator({} attributes, {} done)", self.list.len(), self.done.len())
    }
}

/// `evaluator(model, src, values)`.
pub fn evaluator(model: &Model, src: &Def, values: Option<&OMap<String, String>>) -> Evaluator {
    let units = src.attrs.as_ref().and_then(|a| a.units.clone()).unwrap_or_else(|| model.units.clone());
    let plain = unit_scale(&units);
    let outer = if model.variables.is_empty() {
        None
    } else {
        let mut atom = |x: &str| length_atom_value(x, &units);
        Some(lookup_of(&model.variables, &mut atom, plain))
    };
    let list = src.attrs.as_ref().map(|a| a.list.clone()).unwrap_or_default();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (i, a) in list.iter().enumerate() {
        by_key.insert(name_key(&a.name), i);
    }
    let mut own: HashMap<String, String> = HashMap::new();
    if let Some(vs) = values {
        for (k, v) in vs.iter() {
            own.insert(name_key(k), v.clone());
        }
    }
    Evaluator { units, plain, model_units: model.units.clone(), list, by_key, own, outer, done: HashMap::new(), path: HashSet::new() }
}

impl Evaluator {
    /// `value(name)` → the attribute's value.
    pub fn value(&mut self, name: &str) -> Res<AttrValue> {
        let k = name_key(name);
        self.value_key(&k)
    }
    fn value_key(&mut self, key: &str) -> Res<AttrValue> {
        let Some(&idx) = self.by_key.get(key) else { return Err(Error::Type) };
        if let Some(v) = self.done.get(key) {
            return Ok(v.clone());
        }
        let a = self.list[idx].clone();
        if self.path.contains(key) {
            return Err(bad(&a.name, &t("m3d.attrs.err.loop", &[])));
        }
        self.path.insert(key.to_string());
        let text = self.own.get(key).cloned().unwrap_or_else(|| a.text.clone());
        let v = if a.kind == "choice" {
            let at = cc_m3d::attrs::word(&text);
            let found = a.choices.as_deref().unwrap_or(&[]).iter().find(|c| cc_m3d::attrs::word(c) == at).cloned();
            match found {
                Some(at) => AttrValue::Choice(at),
                None => {
                    let choices = a.choices.as_deref().unwrap_or(&[]).join(", ");
                    let ctext = cc_m3d::attrs::clean(&text, 64);
                    return Err(bad(&a.name, &t("m3d.attrs.err.choice", &[("text", &ctext), ("choices", &choices)])));
                }
            }
        } else if a.kind == "number" {
            AttrValue::Number(self.number(&text, &a.name)?)
        } else {
            AttrValue::Length(self.length(&text, &a.name)?)
        };
        self.path.remove(key);
        self.done.insert(key.to_string(), v.clone());
        // the limits are read after the value is known, so they may name other attributes
        for lim in ["min", "max"] {
            if a.kind == "choice" {
                continue;
            }
            let limtext = match lim {
                "min" => a.min.clone(),
                _ => a.max.clone(),
            };
            let Some(limtext) = limtext else { continue };
            let at = if a.kind == "number" { self.number(&limtext, &a.name)? } else { self.length(&limtext, &a.name)? };
            let tol = 1e-9 * js::max(1.0, at.abs());
            let over = if lim == "min" { v.value() < at - tol } else { v.value() > at + tol };
            if over {
                self.done.remove(key);
                let limit = if a.kind == "number" {
                    js::num_str(js::str_num(&js::to_precision(at, 12)))
                } else {
                    format_length(at, &self.model_units)
                };
                let where_ = a.label.clone().unwrap_or_else(|| a.name.clone());
                return Err(bad(&where_, &t(&format!("m3d.attrs.err.{lim}"), &[("limit", &limit)])));
            }
        }
        Ok(v)
    }
    /// lencalc's result for a plain formula (no ? and no comparison).
    fn run(&mut self, text: &str, where_: &str) -> Res<CalcOk> {
        let mut names: HashMap<String, NameValue> = HashMap::new();
        for id in names_in(text) {
            let k = name_key(&id);
            let is_numeric = self.by_key.get(&k).map(|&i| self.list.get(i).is_some_and(|a| a.kind != "choice")).unwrap_or(false);
            if is_numeric {
                let v = self.value_key(&k)?;
                names.insert(k, NameValue::Value { value: v.value(), unit: v.is_length() });
            }
        }
        let plain = self.plain;
        let units = self.units.clone();
        let mut atom = |x: &str| length_atom_value(x, &units);
        let outer = self.outer.as_ref();
        let mut name = |id: &str| -> Option<NameValue> {
            let k = name_key(id);
            match names.get(&k) {
                Some(v) => Some(v.clone()),
                None => outer.and_then(|l| l.get(id)),
            }
        };
        match calc(text, &mut atom, cc_m3d::attrs::MAX_TEXT, 50, plain, Some(&mut name)) {
            CalcResult::Ok { value, unit, number, .. } => Ok(CalcOk { value, unit, number }),
            CalcResult::Err { code, pos, text: ttext } => {
                let why = if code == "name" {
                    t("m3d.attrs.err.unknown", &[("text", &ttext)])
                } else {
                    let p = (pos.saturating_add(1)).to_string();
                    if code == "broken" {
                        t("m3d.vars.err.broken", &[("text", &ttext), ("pos", &p)])
                    } else {
                        t(&format!("calc.err.{code}"), &[("text", &ttext), ("pos", &p)])
                    }
                };
                Err(bad(where_, &why))
            }
        }
    }
    /// The branch of `a ? b : c` that holds.
    fn branch(&mut self, text: &str, where_: &str, depth: usize) -> Res<String> {
        let s = cc_m3d::attrs::strip_eq(&cc_m3d::attrs::clean(text, cc_m3d::attrs::MAX_TEXT)).to_string();
        let Some((cond, yes, no)) = ternary(&s) else { return Ok(s) };
        if depth > 20 {
            return Err(bad(where_, &t("calc.err.deep", &[("pos", "1")])));
        }
        let pick = if self.truth(&cond, where_)? { yes } else { no };
        self.branch(&pick, where_, depth.saturating_add(1))
    }
    /// A plain number.
    pub fn number(&mut self, text: &str, where_: &str) -> Res<f64> {
        let s = self.branch(text, where_, 0)?;
        let r = self.run(&s, where_)?;
        if r.unit {
            return Err(bad(where_, &t("m3d.attrs.err.need_number", &[])));
        }
        Ok(r.number.unwrap_or(r.value))
    }
    /// A length (metres).
    pub fn length(&mut self, text: &str, where_: &str) -> Res<f64> {
        let s = self.branch(text, where_, 0)?;
        Ok(self.run(&s, where_)?.value)
    }
    fn choice_of(&mut self, x: &str) -> Res<Option<String>> {
        let w = cc_m3d::attrs::word(x);
        let Some(&idx) = self.by_key.get(&w) else { return Ok(None) };
        if self.list[idx].kind != "choice" {
            return Ok(None);
        }
        match self.value_key(&w)? {
            AttrValue::Choice(c) => Ok(Some(c)),
            _ => Ok(None),
        }
    }
    /// A condition: a comparison, yes/no/true/false, or a non-zero number.
    pub fn truth(&mut self, text: &str, where_: &str) -> Res<bool> {
        let s = self.branch(text, where_, 0)?;
        let Some((l, op, r)) = compare_parts(&s) else {
            let k = cc_m3d::attrs::word(&s);
            if k == "yes" || k == "true" {
                return Ok(true);
            }
            if k == "no" || k == "false" {
                return Ok(false);
            }
            return Ok(self.run(&s, where_)?.value.abs() > 1e-12);
        };
        let cl = self.choice_of(&l)?;
        let cr = self.choice_of(&r)?;
        if cl.is_some() || cr.is_some() {
            if !["=", "==", "!=", "<>", "≠"].contains(&op.as_str()) {
                return Err(bad(where_, &t("m3d.attrs.err.choice_compare", &[])));
            }
            let lw = cl.unwrap_or_else(|| cc_m3d::attrs::word(&l));
            let rw = cr.unwrap_or_else(|| cc_m3d::attrs::word(&r));
            let same = lw == rw;
            return Ok(if op == "=" || op == "==" { same } else { !same });
        }
        let a = self.run(&l, where_)?;
        let b = self.run(&r, where_)?;
        // a bare number beside a length is a length in the model's unit
        let av = if a.unit {
            a.value
        } else if b.unit {
            a.number.unwrap_or(f64::NAN) * self.plain
        } else {
            a.number.unwrap_or(f64::NAN)
        };
        let bv = if b.unit {
            b.value
        } else if a.unit {
            b.number.unwrap_or(f64::NAN) * self.plain
        } else {
            b.number.unwrap_or(f64::NAN)
        };
        let tol = 1e-9 * js::max(js::max(1.0, av.abs()), bv.abs());
        let d = av - bv;
        Ok(match op.as_str() {
            "=" | "==" => d.abs() <= tol,
            "!=" | "<>" | "≠" => d.abs() > tol,
            "<" => d < -tol,
            ">" => d > tol,
            "<=" | "≤" => d <= tol,
            _ => d >= -tol,
        })
    }
    /// A paint (`#rrggbb`, `mat:…` or `img:…`).
    pub fn paint(&mut self, text: &str, where_: &str) -> Res<String> {
        let s = self.branch(text, where_, 0)?;
        let w = cc_m3d::attrs::word(&s);
        let raw = if let Some(&idx) = self.by_key.get(&w) {
            let a = self.list[idx].clone();
            if a.kind == "choice" {
                self.value_key(&w)?.word().unwrap_or("").to_string()
            } else {
                self.own.get(&w).cloned().unwrap_or(a.text)
            }
        } else {
            s
        };
        let c = cc_m3d::attrs::clean(&raw, 200);
        let lower = c.to_lowercase();
        if !is_paint(&lower) && !is_paint(&c) {
            return Err(bad(where_, &t("m3d.attrs.err.paint", &[("text", &c)])));
        }
        Ok(if is_paint(&c) { c } else { lower })
    }
}

/// Split at the first `?` and its `:` (nested ones stay with their branch), or None.
fn ternary(s: &str) -> Option<(String, String, String)> {
    let chars: Vec<char> = s.chars().collect();
    let q = chars.iter().position(|c| *c == '?')?;
    let mut depth = 0usize;
    let mut i = q.saturating_add(1);
    while i < chars.len() {
        if chars.get(i) == Some(&'?') {
            depth = depth.saturating_add(1);
        } else if chars.get(i) == Some(&':') {
            if depth == 0 {
                let cond: String = chars.get(..q).unwrap_or(&[]).iter().collect();
                let yes: String = chars.get(q.saturating_add(1)..i).unwrap_or(&[]).iter().collect();
                let no: String = chars.get(i.saturating_add(1)..).unwrap_or(&[]).iter().collect();
                return Some((cond, yes, no));
            }
            depth = depth.saturating_sub(1);
        }
        i = i.saturating_add(1);
    }
    None
}

/// The JS regex `^(.*?)(<=|>=|!=|<>|==|=|<|>|≤|≥|≠)(.*)$` with the `s` flag.
fn compare_parts(s: &str) -> Option<(String, String, String)> {
    let chars: Vec<char> = s.chars().collect();
    let two = ["<=", ">=", "!=", "<>", "=="];
    let one = ["=", "<", ">", "≤", "≥", "≠"];
    for i in 0..chars.len() {
        if let Some(c2) = chars.get(i.saturating_add(1)) {
            let pair: String = [chars.get(i).copied().unwrap_or(' '), *c2].iter().collect();
            if two.contains(&pair.as_str()) {
                let l: String = chars.get(..i).unwrap_or(&[]).iter().collect();
                let r: String = chars.get(i.saturating_add(2)..).unwrap_or(&[]).iter().collect();
                return Some((l, pair, r));
            }
        }
        let single = chars.get(i).copied().unwrap_or(' ').to_string();
        if one.contains(&single.as_str()) {
            let l: String = chars.get(..i).unwrap_or(&[]).iter().collect();
            let r: String = chars.get(i.saturating_add(1)..).unwrap_or(&[]).iter().collect();
            return Some((l, single, r));
        }
    }
    None
}

/// The component's size [x, y, z]: its box, with the size attributes over it.
fn size_from(e: &mut Evaluator, src: &Def, b: &BBox) -> Res<[f64; 3]> {
    let list = src.attrs.as_ref().map(|a| a.list.as_slice()).unwrap_or(&[]);
    let mut out = [0.0f64; 3];
    for k in 0..3 {
        let a = list.iter().find(|x| x.axis.as_deref() == Some(AXES[k]));
        match a {
            None => out[k] = b.max[k] - b.min[k],
            Some(a) => {
                let v = e.value(&a.name)?.value();
                if !(v > EPS) {
                    return Err(bad(&a.name, &t("m3d.attrs.err.positive", &[])));
                }
                out[k] = v;
            }
        }
    }
    Ok(out)
}

/// Scale about point o along axis k by f.
pub fn scale_axis(k: usize, f: f64, o: P3) -> M4 {
    let s = [if k == 0 { f } else { 1.0 }, if k == 1 { f } else { 1.0 }, if k == 2 { f } else { 1.0 }];
    mmul(
        &translation(o),
        &mmul(&[s[0], 0.0, 0.0, 0.0, 0.0, s[1], 0.0, 0.0, 0.0, 0.0, s[2], 0.0, 0.0, 0.0, 0.0, 1.0], &translation([-o[0], -o[1], -o[2]])),
    )
}

struct Placed {
    from: Inst,
    m: M4,
    hidden: Option<bool>,
    color: Option<String>,
}

fn place_copy(out: &mut Def, from: &Inst, m: &M4) -> f64 {
    let iid = place(out, &from.def, m);
    if let Some(ni) = out.insts.get_mut(iid) {
        ni.name = from.name.clone();
        ni.color = from.color.clone();
        ni.hidden = from.hidden;
        ni.tag = from.tag.clone();
        ni.rule = from.rule.clone();
    }
    iid
}

/// Fill `out` with the parts of `src` as its attributes and formulas say. Errors carry the message for the person.
fn fill(model: &Model, src: &Def, out: &mut Def, values: Option<&OMap<String, String>>) -> Res<()> {
    let Some(attrs) = src.attrs.as_ref() else { return Err(Error::Type) };
    let Some(b) = model.bbox(&src.id, &IDENT) else { return Err(Error::Msg(t("m3d.attrs.err.empty", &[]))) };
    let mut e = evaluator(model, src, values);
    for a in &attrs.list {
        e.value(&a.name)?; // a broken attribute is said even when no rule uses it
    }
    let s = size_from(&mut e, src, &b)?;
    let mut j = def_value(src);
    if let Some(o) = j.as_object_mut() {
        o.insert("insts".into(), serde_json::Value::Array(Vec::new()));
    }
    def_from_json(out, &j, Fail::Plain)?;
    out.starter = None;
    out.insts.clear();
    out.dyn_ = Some(Dyn { src: src.id.clone(), size: s.to_vec(), values: values.filter(|v| !v.is_empty()).cloned() });
    let mut placed: Vec<Placed> = Vec::new();
    for part in parts_of(model, &src.id) {
        let rules: Vec<AttrRule> = attrs.rules.iter().filter(|r| r.part == part.iid).cloned().collect();
        let pname = part
            .inst
            .name
            .as_deref()
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .or_else(|| model.def(&part.inst.def).map(|d| d.name.clone()).filter(|n| !n.is_empty()))
            .unwrap_or_else(|| js::num_str(part.iid));
        let label = |r: &AttrRule| -> String {
            match &r.axis {
                Some(ax) => format!("{} {} {}", pname, r.prop, ax),
                None => format!("{} {}", pname, r.prop),
            }
        };
        let of_prop = |prop: &str| -> Vec<&AttrRule> { rules.iter().filter(|r| r.prop == prop).collect() };
        // along an axis where a formula gives the size or the copies, the stretch rules leave the part where it starts
        let starts: Vec<&AttrRule> = of_prop("size").into_iter().chain(of_prop("copies")).chain(of_prop("spacing")).collect();
        let mut base = part.clone();
        if !starts.is_empty() {
            let mut rule = part.inst.rule.clone().unwrap_or_default();
            for r in starts {
                if let Some(ax) = r.axis.as_deref() {
                    rule.set(ax, Some("start".into()), None);
                }
            }
            base.inst.rule = Some(rule);
        }
        let mut mats = crate::dynamic::part_matrices(&base, &b, &s);
        let box_at = |mats: &[M4]| -> Res<BBox> {
            let m = mats.first().unwrap_or(&IDENT);
            model.bbox(&part.inst.def, m).ok_or(Error::Type)
        };
        for r in of_prop("size") {
            let Some(k) = axis_index(r.axis.as_deref()) else { continue };
            let lbl = label(r);
            let v = e.length(&r.text, &lbl)?;
            let bb = box_at(&mats)?;
            let w = bb.max[k] - bb.min[k];
            if !(v > EPS) {
                return Err(bad(&lbl, &t("m3d.attrs.err.positive", &[])));
            }
            if w > EPS {
                let m = scale_axis(k, v / w, bb.min);
                mats = mats.iter().map(|x| mmul(&m, x)).collect();
            }
        }
        for r in of_prop("pos") {
            let Some(k) = axis_index(r.axis.as_deref()) else { continue };
            let lbl = label(r);
            let v = e.length(&r.text, &lbl)?;
            let mut mv = [0.0f64; 3];
            mv[k] = v - box_at(&mats)?.min[k];
            let tm = translation(mv);
            mats = mats.iter().map(|x| mmul(&tm, x)).collect();
        }
        let copies_lbl = |max: usize| t("m3d.attrs.err.copies", &[("max", &max.to_string())]);
        for r in of_prop("copies") {
            let Some(k) = axis_index(r.axis.as_deref()) else { continue };
            let lbl = label(r);
            let n = (e.number(&r.text, &lbl)? + 1e-9).floor();
            if n > MAX_COPIES as f64 {
                return Err(bad(&lbl, &copies_lbl(MAX_COPIES)));
            }
            let sp = of_prop("spacing").into_iter().find(|x| x.axis == r.axis).cloned();
            let bb = box_at(&mats)?;
            let step = match &sp {
                Some(sp) => e.length(&sp.text, &label(sp))?,
                None => bb.max[k] - bb.min[k],
            };
            let count = if n.is_finite() && n > 0.0 { n as usize } else { 0 };
            if count > 0 && mats.len().saturating_mul(count) > MAX_COPIES * 4 {
                return Err(bad(&lbl, &copies_lbl(MAX_COPIES)));
            }
            let mut more: Vec<M4> = Vec::with_capacity(mats.len().saturating_mul(count));
            for i in 0..count {
                let mut o = [0.0f64; 3];
                o[k] = i as f64 * step;
                let tm = translation(o);
                for m in &mats {
                    more.push(mmul(&tm, m));
                }
            }
            mats = more;
            if mats.is_empty() {
                break;
            }
        }
        // a spacing with no count: as many as fit from where the part starts to the far side
        for r in of_prop("spacing") {
            if of_prop("copies").iter().any(|c| c.axis == r.axis) || mats.is_empty() {
                continue;
            }
            let Some(k) = axis_index(r.axis.as_deref()) else { continue };
            let lbl = label(r);
            let step = e.length(&r.text, &lbl)?;
            let bb = box_at(&mats)?;
            let far = b.min[k] + s[k];
            if !(step > EPS) {
                return Err(bad(&lbl, &t("m3d.attrs.err.positive", &[])));
            }
            let n = js::max(1.0, ((far - bb.max[k]) / step + 1e-9).floor() + 1.0);
            if n > MAX_COPIES as f64 / mats.len() as f64 {
                return Err(bad(&lbl, &copies_lbl(MAX_COPIES)));
            }
            let count = if n.is_finite() && n > 0.0 { n as usize } else { 0 };
            let mut more: Vec<M4> = Vec::with_capacity(mats.len().saturating_mul(count));
            for i in 0..count {
                let mut o = [0.0f64; 3];
                o[k] = i as f64 * step;
                let tm = translation(o);
                for m in &mats {
                    more.push(mmul(&tm, m));
                }
            }
            mats = more;
        }
        let mut hidden: Option<bool> = None;
        for r in of_prop("hidden") {
            hidden = Some(e.truth(&r.text, &label(r))?);
        }
        let mut color: Option<String> = None;
        for r in of_prop("material") {
            color = Some(e.paint(&r.text, &label(r))?);
        }
        for m in &mats {
            placed.push(Placed { from: part.inst.clone(), m: *m, hidden, color: color.clone() });
        }
    }
    for p in placed {
        let iid = place_copy(out, &p.from, &p.m);
        if let Some(ni) = out.insts.get_mut(iid) {
            match p.hidden {
                Some(true) => ni.hidden = true,
                Some(false) => ni.hidden = false,
                None => {}
            }
            if let Some(c) = &p.color {
                ni.color = Some(c.clone());
            }
        }
    }
    Ok(())
}

/// → a new definition: `src` as the values say. Call inside `model.change`.
pub fn build_param(model: &mut Model, src: &Def, values: Option<&OMap<String, String>>, name: &str) -> Res<String> {
    if cc_m3d::model_extra::is_stacked(src) {
        return Err(Error::Msg(t("m3d.model.mods_bake_first", &[])));
    }
    let out_id = model.new_def("component", Some(name));
    let out_name = model.def(&out_id).map(|d| d.name.clone()).unwrap_or_default();
    let mut out = Def::new(&out_id, "component", &out_name);
    fill(model, src, &mut out, values)?;
    model.defs.set(out_id.clone(), out);
    Ok(out_id)
}

/// A copy's own values that the table still has (and that are still among a choice's words).
fn kept_values(src: &Def, values: Option<&OMap<String, String>>) -> OMap<String, String> {
    let mut out: OMap<String, String> = OMap::new();
    let (Some(attrs), Some(vals)) = (src.attrs.as_ref(), values) else { return out };
    for a in &attrs.list {
        let Some(v) = vals.get(&a.name) else { continue };
        let ok =
            a.kind != "choice" || a.choices.as_ref().is_some_and(|cs| cs.iter().any(|c| cc_m3d::attrs::word(c) == cc_m3d::attrs::word(v)));
        if ok {
            out.set(a.name.clone(), v.clone());
        }
    }
    out
}

/// Make every copy of `src` again (after its attributes or rules changed). Call inside `model.change`. → how many
/// copies were made again.
pub fn rebuild_copies(model: &mut Model, src_id: &str) -> Res<usize> {
    let Some(src) = model.def(src_id).cloned() else { return Err(Error::Type) };
    let ids: Vec<String> = model.defs.keys().cloned().collect();
    let mut n = 0usize;
    for id in ids {
        if id == src_id {
            continue;
        }
        let keep = match model.def(&id) {
            Some(d) => match &d.dyn_ {
                Some(dy) if dy.src == src.id && src.attrs.is_some() => Some(kept_values(&src, dy.values.as_ref())),
                _ => None,
            },
            None => None,
        };
        let Some(kept) = keep else { continue };
        let Some(mut out) = model.def(&id).cloned() else { continue };
        fill(model, &src, &mut out, if kept.is_empty() { None } else { Some(&kept) })?;
        model.defs.set(id, out);
        n = n.saturating_add(1);
    }
    Ok(n)
}

/// A copy's values with the size attributes set for size [x, y, z] (an axis whose size does not change keeps its
/// text). `def` is the placement's definition now (its own values stay); None = `src`.
pub fn size_values(model: &Model, src: &Def, size: [f64; 3], def: Option<&Def>) -> Res<OMap<String, String>> {
    let def = def.unwrap_or(src);
    let mut values: OMap<String, String> = def.dyn_.as_ref().and_then(|d| d.values.clone()).unwrap_or_default();
    let b = model.bbox(&src.id, &IDENT);
    let now: [f64; 3] = match def.dyn_.as_ref().map(|d| d.size.as_slice()) {
        Some([x, y, z, ..]) => [*x, *y, *z],
        Some(other) => {
            let mut a = [0.0f64; 3];
            for (i, x) in other.iter().take(3).enumerate() {
                a[i] = *x;
            }
            a
        }
        None => match &b {
            Some(b) => [b.max[0] - b.min[0], b.max[1] - b.min[1], b.max[2] - b.min[2]],
            None => [0.0; 3],
        },
    };
    let list = src.attrs.as_ref().map(|a| a.list.clone()).unwrap_or_default();
    for a in &list {
        let Some(k) = axis_index(a.axis.as_deref()) else { continue };
        let mut e = evaluator(model, src, def.dyn_.as_ref().and_then(|d| d.values.as_ref()));
        let v = e.value(&a.name)?.value();
        if (v - size[k]).abs() < 1e-9 || (now[k] - size[k]).abs() < 1e-9 {
            continue;
        }
        values.set(a.name.clone(), length_text(size[k], &model.units));
    }
    Ok(values)
}

/// `name.replace(/#\d+$/, '')`.
fn strip_hash(s: &str) -> String {
    let b = s.as_bytes();
    let mut i = b.len();
    while i > 0 && b.get(i.saturating_sub(1)).is_some_and(u8::is_ascii_digit) {
        i = i.saturating_sub(1);
    }
    if i < b.len() && i > 0 && b.get(i.saturating_sub(1)) == Some(&b'#') {
        s.get(..i.saturating_sub(1)).unwrap_or(s).to_string()
    } else {
        s.to_string()
    }
}

/// The Scale tool on one placement of a component with size attributes: the pull changes the attributes and the
/// component is made again, so nothing is distorted. `m4` is the scale in the open context. → true when done that
/// way (else the caller scales as usual). Call inside `model.change` or a preview.
pub fn scale_by_attrs(model: &mut Model, ctx_def_id: &str, sel: &[Sel], m4: &M4) -> Res<bool> {
    if sel.len() != 1 || sel.first().is_none_or(|s| s.t != "i") {
        return Ok(false);
    }
    let Some(sid) = sel.first().map(|s| s.id) else { return Ok(false) };
    let Some(inst) = model.def(ctx_def_id).and_then(|d| d.insts.get(sid)).cloned() else { return Ok(false) };
    let Some(def) = model.def(&inst.def).cloned() else { return Ok(false) };
    let src = origin_of(model, &def).clone();
    if !src.attrs.as_ref().is_some_and(|a| a.list.iter().any(|x| x.axis.is_some())) {
        return Ok(false);
    }
    let m = inst.m;
    let factor = [m4[0], m4[5], m4[10]];
    let fixed = [12usize, 13, 14];
    let mut e = evaluator(model, &src, def.dyn_.as_ref().and_then(|d| d.values.as_ref()));
    let Some(b) = model.bbox(&src.id, &IDENT) else { return Err(Error::Type) };
    let base_size = size_from(&mut e, &src, &b)?;
    let size = [0usize, 1, 2].map(|j| {
        let c = [m[4 * j], m[4 * j + 1], m[4 * j + 2]];
        let n = js::hypot3(c[0], c[1], c[2]);
        let f = if n > 0.0 {
            let sc = [c[0] * factor[0], c[1] * factor[1], c[2] * factor[2]];
            js::hypot3(sc[0], sc[1], sc[2]) / n
        } else {
            1.0
        };
        if src.attrs.as_ref().is_some_and(|a| a.list.iter().any(|x| x.axis.as_deref() == Some(AXES[j]))) {
            base_size[j] * f
        } else {
            base_size[j]
        }
    });
    let values = size_values(model, &src, size, Some(&def))?;
    let before = model.bbox(&def.id, &m);
    let uname = model.unique_name(&strip_hash(&src.name));
    let nd = build_param(model, &src, Some(&values), &uname)?;
    let after = model.bbox(&nd, &m);
    let mut mv = [0.0f64; 3];
    for i in 0..3 {
        if before.is_none() || after.is_none() || (factor[i] - 1.0).abs() < 1e-12 {
            continue;
        }
        let (Some(bf), Some(af)) = (&before, &after) else { continue };
        let a = m4[fixed[i]] / (1.0 - factor[i]);
        let was = bf.max[i] - bf.min[i];
        if !(was > EPS) {
            continue;
        }
        mv[i] = a + (bf.min[i] - a) * ((af.max[i] - af.min[i]) / was) - af.min[i];
    }
    let new_m = mmul(&translation(mv), &m);
    if let Some(ctx) = model.def_mut(ctx_def_id)
        && let Some(inst) = ctx.insts.get_mut(sid)
    {
        inst.def = nd;
        inst.m = new_m;
    }
    Ok(true)
}
