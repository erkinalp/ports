//! variables.js (0.14 MW.274): the model's variables — sizes with a name, used in typed lengths (`=width/2`).
//! Ported from `modelcraft-v0.14.0/app/variables.js`: naming rules (Unicode words, clean text, a name that reads as a
//! unit or function refused), evaluation with dependency order and loop detection (without recursion), closest
//! spelling, variables named in a text, add / set / rename / remove / import rows, CSV out and in.

use std::collections::{HashMap, HashSet};

use serde_json::Value;
use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::UnicodeNormalization;

use crate::lencalc::{AtomValue, CalcResult, NameValue, calc, name_key as key_of, names_in};
use crate::omap::OMap;

pub const MAX_VARIABLES: usize = 2000;
pub const MAX_NAME: usize = 64;
pub const MAX_TEXT: usize = 500;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Variable {
    pub name: String,
    pub text: String,
}

/// `nameKey(s)`: Unicode-normalized, without case.
pub fn name_key(s: &str) -> String {
    key_of(s)
}

fn is_letter(c: char) -> bool {
    matches!(
        get_general_category(c),
        GeneralCategory::UppercaseLetter
            | GeneralCategory::LowercaseLetter
            | GeneralCategory::TitlecaseLetter
            | GeneralCategory::ModifierLetter
            | GeneralCategory::OtherLetter
    )
}
fn is_mark(c: char) -> bool {
    matches!(get_general_category(c), GeneralCategory::NonspacingMark | GeneralCategory::SpacingMark | GeneralCategory::EnclosingMark)
}
fn is_number(c: char) -> bool {
    matches!(get_general_category(c), GeneralCategory::DecimalNumber | GeneralCategory::LetterNumber | GeneralCategory::OtherNumber)
}
fn is_name_char(c: char) -> bool {
    is_letter(c) || is_mark(c) || is_number(c) || c == '_'
}

fn clean_name(s: &str) -> String {
    s.nfc().collect::<String>().trim().to_string()
}

fn clean_text(s: &str) -> String {
    let replaced: String = s.chars().map(|c| if c <= '\u{1f}' || c == '\u{7f}' { ' ' } else { c }).collect();
    let t = replaced.trim();
    let t = t.strip_prefix('=').map_or(t.to_string(), |r| r.trim_start().to_string());
    t.chars().take(MAX_TEXT).collect()
}

/// → None when the name can be used, else 'empty' | 'chars' | 'long' | 'unit'.
pub fn name_problem(name: &str, is_unit: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    let n = clean_name(name);
    if n.is_empty() {
        return Some("empty");
    }
    if n.encode_utf16().count() > MAX_NAME {
        return Some("long");
    }
    let mut chars = n.chars();
    let Some(first) = chars.next() else { return Some("empty") };
    if !(is_letter(first) || first == '_') || !chars.all(|c| is_name_char(c)) {
        return Some("chars");
    }
    if is_unit(&n) { Some("unit") } else { None }
}

/// `cleanVariables(raw)`: a checked list (a file is untrusted).
pub fn clean_variables(raw: Option<&Value>) -> Vec<Variable> {
    let mut out: Vec<Variable> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let Some(arr) = raw.and_then(Value::as_array) else { return out };
    for v in arr.iter().take(MAX_VARIABLES) {
        let Some(name) = v.get("name").and_then(Value::as_str) else { continue };
        let Some(text) = v.get("text").and_then(Value::as_str) else { continue };
        let name = clean_name(name);
        let key = name_key(&name);
        if name_problem(&name, &|_| false).is_some() || seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        out.push(Variable { name, text: clean_text(text) });
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct EvalValue {
    pub value: f64,
    pub unit: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VarError {
    pub code: String,
    pub chain: Vec<String>,
    pub text: String,
    pub pos: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct EvalAll {
    pub values: OMap<String, EvalValue>,
    pub errors: OMap<String, VarError>,
}

fn unique_keys(names: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let k = name_key(&n);
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// `evalAll(vars, atom, {plain})`.
pub fn eval_all(vars: &[Variable], atom: &mut dyn FnMut(&str) -> Option<AtomValue>, plain: f64) -> EvalAll {
    let mut by_key: OMap<String, Variable> = OMap::new();
    let mut order: Vec<String> = Vec::new();
    for v in vars {
        let k = name_key(&v.name);
        if !by_key.has(&k) {
            by_key.set(k.clone(), v.clone());
            order.push(k);
        }
    }
    let mut deps: HashMap<String, Vec<String>> = HashMap::new();
    for k in &order {
        if let Some(v) = by_key.get(k) {
            deps.insert(k.clone(), unique_keys(names_in(&v.text)));
        }
    }
    let mut values: OMap<String, EvalValue> = OMap::new();
    let mut errors: OMap<String, VarError> = OMap::new();
    let mut state: HashMap<String, u8> = HashMap::new();
    let finish = |key: &str,
                  by_key: &OMap<String, Variable>,
                  values: &mut OMap<String, EvalValue>,
                  errors: &mut OMap<String, VarError>,
                  atom: &mut dyn FnMut(&str) -> Option<AtomValue>| {
        if errors.has(key) {
            return;
        }
        let Some(v) = by_key.get(key) else { return };
        let mut missing: Option<String> = None;
        let mut broken: Option<String> = None;
        let r = {
            let mut name_fn = |id: &str| -> Option<NameValue> {
                let k = name_key(id);
                if let Some(got) = values.get(&k) {
                    return Some(NameValue::Value { value: got.value, unit: got.unit });
                }
                if let Some(bv) = by_key.get(&k) {
                    if broken.is_none() {
                        broken = Some(bv.name.clone());
                    }
                    return Some(NameValue::Broken);
                }
                if missing.is_none() {
                    missing = Some(id.to_string());
                }
                None
            };
            calc(&v.text, atom, 500, 50, plain, Some(&mut name_fn))
        };
        match r {
            CalcResult::Ok { value, unit, number, .. } => {
                values.set(key.to_string(), EvalValue { value: if unit { value } else { number.unwrap_or(value) }, unit });
            }
            CalcResult::Err { code, pos, text } => {
                let e = if let Some(m) = missing {
                    VarError { code: "name".into(), text: m, ..VarError::default() }
                } else if let Some(b) = broken {
                    VarError { code: "broken".into(), text: b, ..VarError::default() }
                } else {
                    VarError { code: code.to_string(), text, pos: Some(pos), ..VarError::default() }
                };
                errors.set(key.to_string(), e);
            }
        }
    };
    for start in &order {
        if state.get(start).copied() == Some(2) {
            continue;
        }
        let mut stack: Vec<(String, usize)> = vec![(start.clone(), 0)];
        state.insert(start.clone(), 1);
        while !stack.is_empty() {
            let top_key = stack.last().map(|x| x.0.clone()).unwrap_or_default();
            let top_i = stack.last().map(|x| x.1).unwrap_or(0);
            let list = deps.get(&top_key).cloned().unwrap_or_default();
            if top_i < list.len() {
                if let Some(top) = stack.last_mut() {
                    top.1 = top.1.saturating_add(1);
                }
                let d = list.get(top_i).cloned().unwrap_or_default();
                if !by_key.has(&d) || state.get(&d).copied() == Some(2) {
                    continue;
                }
                if state.get(&d).copied() == Some(1) {
                    let pos = stack.iter().position(|s| s.0 == d).unwrap_or(0);
                    let chain_keys: Vec<String> = stack.iter().skip(pos).map(|s| s.0.clone()).collect();
                    for k in &chain_keys {
                        if by_key.has(k) {
                            let mut chain: Vec<String> = chain_keys.iter().filter_map(|x| by_key.get(x).map(|v| v.name.clone())).collect();
                            if let Some(first) = chain.first().cloned() {
                                chain.push(first);
                            }
                            errors.set(k.clone(), VarError { code: "loop".into(), chain, text: String::new(), pos: None });
                        }
                    }
                    continue;
                }
                state.insert(d.clone(), 1);
                stack.push((d, 0));
                continue;
            }
            stack.pop();
            state.insert(top_key.clone(), 2);
            finish(&top_key, &by_key, &mut values, &mut errors, atom);
        }
    }
    EvalAll { values, errors }
}

/// The lookup for a variable list in a model of one unit: `lookupOf`.
#[derive(Clone)]
pub struct Lookup {
    pub eval: EvalAll,
    pub names: Vec<String>,
}

impl Lookup {
    pub fn get(&self, id: &str) -> Option<NameValue> {
        let k = name_key(id);
        if let Some(v) = self.eval.values.get(&k) {
            return Some(NameValue::Value { value: v.value, unit: v.unit });
        }
        if self.eval.errors.has(&k) { Some(NameValue::Broken) } else { None }
    }
}

pub fn lookup_of(vars: &[Variable], atom: &mut dyn FnMut(&str) -> Option<AtomValue>, plain: f64) -> Lookup {
    let eval = eval_all(vars, atom, plain);
    Lookup { eval, names: vars.iter().map(|v| v.name.clone()).collect() }
}

fn distance(a: &[char], b: &[char]) -> usize {
    let mut before: Option<Vec<usize>> = None;
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row: Vec<usize> = vec![i];
        for j in 1..=b.len() {
            let x = a.get(i.saturating_sub(1)).copied().unwrap_or(' ');
            let y = b.get(j.saturating_sub(1)).copied().unwrap_or(' ');
            let sub = if x == y { 0 } else { 1 };
            let d1 = prev.get(j).copied().unwrap_or(usize::MAX).saturating_add(1);
            let d2 = row.get(j.saturating_sub(1)).copied().unwrap_or(usize::MAX).saturating_add(1);
            let d3 = prev.get(j.saturating_sub(1)).copied().unwrap_or(usize::MAX).saturating_add(sub);
            let mut d = d1.min(d2).min(d3);
            if let Some(bf) = &before
                && j > 1
            {
                let x2 = a.get(i.saturating_sub(2)).copied().unwrap_or(' ');
                let y2 = b.get(j.saturating_sub(2)).copied().unwrap_or(' ');
                if x == y2 && x2 == y {
                    d = d.min(bf.get(j.saturating_sub(2)).copied().unwrap_or(usize::MAX).saturating_add(1));
                }
            }
            row.push(d);
        }
        before = Some(prev);
        prev = row;
    }
    prev.get(b.len()).copied().unwrap_or(0)
}

/// The nearest spelling, or None.
pub fn closest(name: &str, names: &[String]) -> Option<String> {
    let k = name_key(name);
    if k.encode_utf16().count() > MAX_NAME {
        return None;
    }
    let kc: Vec<char> = k.chars().collect();
    let mut best: Option<String> = None;
    let mut at = (kc.len() / 3).max(1).saturating_add(1);
    for n in names {
        let nc: Vec<char> = name_key(n).chars().collect();
        let d = distance(&kc, &nc);
        if d < at && d < kc.len() {
            best = Some(n.clone());
            at = d;
        }
    }
    best
}

/// Variables named in the text.
pub fn used_in(text: &str, vars: &[Variable]) -> Vec<String> {
    let have: HashSet<String> = vars.iter().map(|v| name_key(&v.name)).collect();
    let mut out: Vec<String> = Vec::new();
    for part in text.split(|c| matches!(c, ',' | ';' | '[' | ']' | '<' | '>')) {
        for n in names_in(part) {
            let k = name_key(&n);
            if have.contains(&k) && !out.contains(&k) {
                out.push(k);
            }
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpResult {
    pub ok: bool,
    pub vars: Vec<Variable>,
    pub code: String,
    pub text: String,
    pub chain: Vec<String>,
    pub pos: Option<usize>,
}

fn from_err(vars: Vec<Variable>, e: VarError) -> OpResult {
    OpResult { ok: false, vars, code: e.code, text: e.text, chain: e.chain, pos: e.pos }
}
fn from_code(vars: Vec<Variable>, code: &str, text: String) -> OpResult {
    OpResult { ok: false, vars, code: code.to_string(), text, ..OpResult::default() }
}
fn find_idx(vars: &[Variable], name: &str) -> Option<usize> {
    let k = name_key(name);
    vars.iter().position(|v| name_key(&v.name) == k)
}

fn check(vars: Vec<Variable>, key: &str, atom: &mut dyn FnMut(&str) -> Option<AtomValue>, plain: f64) -> OpResult {
    let eval = eval_all(&vars, atom, plain);
    if let Some(err) = eval.errors.get(key) {
        return from_err(vars, err.clone());
    }
    OpResult { ok: true, vars, ..OpResult::default() }
}

pub fn add_variable(
    vars: &[Variable],
    name: &str,
    text: &str,
    atom: &mut dyn FnMut(&str) -> Option<AtomValue>,
    plain: f64,
    is_unit: &dyn Fn(&str) -> bool,
) -> OpResult {
    let n = clean_name(name);
    if let Some(bad) = name_problem(&n, is_unit) {
        return from_code(vars.to_vec(), &format!("badname_{bad}"), n);
    }
    if find_idx(vars, &n).is_some() {
        return from_code(vars.to_vec(), "exists", n);
    }
    if vars.len() >= MAX_VARIABLES {
        return from_code(vars.to_vec(), "full", n);
    }
    let v = clean_text(text);
    if v.is_empty() {
        return from_code(vars.to_vec(), "novalue", n);
    }
    let mut next = vars.to_vec();
    next.push(Variable { name: n.clone(), text: v });
    check(next, &name_key(&n), atom, plain)
}

pub fn set_text(vars: &[Variable], name: &str, text: &str, atom: &mut dyn FnMut(&str) -> Option<AtomValue>, plain: f64) -> OpResult {
    let Some(i) = find_idx(vars, name) else { return from_code(vars.to_vec(), "name", name.to_string()) };
    let v = clean_text(text);
    if v.is_empty() {
        let nm = vars.get(i).map(|x| x.name.clone()).unwrap_or_default();
        return from_code(vars.to_vec(), "novalue", nm);
    }
    let mut next = vars.to_vec();
    if let Some(slot) = next.get_mut(i) {
        slot.text = v;
    }
    check(next, &name_key(name), atom, plain)
}

fn rewrite(text: &str, from: &str, to: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let is_word = |c: char| is_name_char(c) && c != '.';
    let mut out = String::new();
    let mut i = 0usize;
    while i < n {
        let c = chars.get(i).copied().unwrap_or(' ');
        let starts_word = is_letter(c) || c == '_';
        let prev_ok = if i == 0 {
            true
        } else {
            let p = chars.get(i - 1).copied().unwrap_or(' ');
            !is_word(p) && p != '.'
        };
        if starts_word && prev_ok {
            let mut j = i + 1;
            while chars.get(j).copied().is_some_and(is_name_char) {
                j += 1;
            }
            let w: String = chars.get(i..j).map(|s| s.iter().collect()).unwrap_or_default();
            let suffix: String = chars.get(j..).map(|s| s.iter().collect()).unwrap_or_default();
            let prefix: String = chars.get(..i).map(|s| s.iter().collect()).unwrap_or_default();
            let before_digit_space = {
                let p: Vec<char> = prefix.chars().collect();
                let mut k = p.len();
                while k > 0 && p.get(k - 1).copied().is_some_and(char::is_whitespace) {
                    k -= 1;
                }
                k > 0 && p.get(k - 1).copied().is_some_and(|x| x.is_ascii_digit()) && k < p.len()
            };
            let followed_paren = {
                let sf = suffix.trim_start();
                sf.starts_with('(')
            };
            if name_key(&w) == from && !followed_paren && !before_digit_space {
                out.push_str(to);
            } else {
                out.push_str(&w);
            }
            i = j;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

pub fn rename_variable(vars: &[Variable], name: &str, to: &str, is_unit: &dyn Fn(&str) -> bool) -> OpResult {
    let Some(i) = find_idx(vars, name) else { return from_code(vars.to_vec(), "name", name.to_string()) };
    let n = clean_name(to);
    if let Some(bad) = name_problem(&n, is_unit) {
        return from_code(vars.to_vec(), &format!("badname_{bad}"), n);
    }
    if let Some(j) = find_idx(vars, &n)
        && j != i
    {
        return from_code(vars.to_vec(), "exists", n);
    }
    let from = vars.get(i).map(|v| name_key(&v.name)).unwrap_or_default();
    let out: Vec<Variable> = vars
        .iter()
        .enumerate()
        .map(|(k, v)| Variable {
            name: if k == i { n.clone() } else { v.name.clone() },
            text: rewrite(&v.text, &from, &n).chars().take(MAX_TEXT).collect(),
        })
        .collect();
    OpResult { ok: true, vars: out, ..OpResult::default() }
}

pub fn remove_variable(vars: &[Variable], name: &str) -> OpResult {
    let key = name_key(name);
    OpResult { ok: true, vars: vars.iter().filter(|v| name_key(&v.name) != key).cloned().collect(), ..OpResult::default() }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportResult {
    pub vars: Vec<Variable>,
    pub added: usize,
    pub changed: usize,
    pub skipped: Vec<SkippedRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkippedRow {
    pub name: String,
    pub code: String,
    pub text: String,
    pub chain: Vec<String>,
    pub pos: Option<usize>,
}

/// `importRows(vars, rows, ctx)`.
pub fn import_rows(
    vars: &[Variable],
    rows: &[Variable],
    atom: &mut dyn FnMut(&str) -> Option<AtomValue>,
    plain: f64,
    is_unit: &dyn Fn(&str) -> bool,
) -> ImportResult {
    let mut next: Vec<Variable> = vars.to_vec();
    let old: HashMap<String, String> = vars.iter().map(|v| (name_key(&v.name), v.text.clone())).collect();
    let mut touched: OMap<String, String> = OMap::new();
    let mut skipped: Vec<SkippedRow> = Vec::new();
    for r in rows {
        let n = clean_name(&r.name);
        let text = clean_text(&r.text);
        if let Some(bad) = name_problem(&n, is_unit) {
            skipped.push(SkippedRow { name: n.clone(), code: format!("badname_{bad}"), text: n, ..SkippedRow::default() });
            continue;
        }
        if text.is_empty() {
            skipped.push(SkippedRow { name: n.clone(), code: "novalue".into(), text: n, ..SkippedRow::default() });
            continue;
        }
        if let Some(i) = find_idx(&next, &n) {
            if let Some(slot) = next.get_mut(i) {
                slot.text = text;
            }
        } else if next.len() < MAX_VARIABLES {
            next.push(Variable { name: n.clone(), text });
        } else {
            skipped.push(SkippedRow { name: n.clone(), code: "full".into(), text: n, ..SkippedRow::default() });
            continue;
        }
        touched.set(name_key(&n), n);
    }
    loop {
        let eval = eval_all(&next, atom, plain);
        let keys: Vec<String> = touched.keys().cloned().filter(|k| eval.errors.has(k.as_str())).collect();
        if keys.is_empty() {
            break;
        }
        let key = keys
            .iter()
            .find(|k| eval.errors.get(*k).is_some_and(|e| e.code != "broken"))
            .cloned()
            .unwrap_or_else(|| keys.first().cloned().unwrap_or_default());
        let Some(e) = eval.errors.get(&key) else { break };
        let name = touched.get(&key).cloned().unwrap_or_default();
        skipped.push(SkippedRow { name, code: e.code.clone(), text: e.text.clone(), chain: e.chain.clone(), pos: e.pos });
        if let Some(old_text) = old.get(&key) {
            for v in next.iter_mut() {
                if name_key(&v.name) == key {
                    v.text = old_text.clone();
                }
            }
        } else {
            next.retain(|v| name_key(&v.name) != key);
        }
        touched.delete(&key);
    }
    let added = touched.keys().filter(|k| !old.contains_key(*k)).count();
    let changed = touched.len().saturating_sub(added);
    ImportResult { vars: next, added, changed, skipped }
}

fn quote(s: &str) -> String {
    if s.chars().any(|c| matches!(c, '"' | ',' | ';' | '\t' | '\r' | '\n')) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// `toCsv(vars)`.
pub fn to_csv(vars: &[Variable]) -> String {
    vars.iter().map(|v| format!("{},{}", quote(&v.name), quote(&v.text))).collect::<Vec<_>>().join("\n")
}

fn bare(s: &str) -> String {
    let q = s.trim();
    let chars: Vec<char> = q.chars().collect();
    if chars.len() > 1 && chars.first() == Some(&'"') && chars.last() == Some(&'"') {
        let inner: String = chars.get(1..chars.len().saturating_sub(1)).map(|s| s.iter().collect()).unwrap_or_default();
        inner.replace("\"\"", "\"")
    } else {
        q.to_string()
    }
}

/// `parseCsv(text)`: name,value lines (comma, semicolon or tab; quoted values; a header is skipped).
pub fn parse_csv(text: &str) -> Vec<Variable> {
    let mut out: Vec<Variable> = Vec::new();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for line in text.split(|c| c == '\n' || c == '\r') {
        if out.len() >= MAX_VARIABLES {
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        let trimmed = line.trim_start();
        let (name_s, text_s) = if trimmed.starts_with('"') {
            // quoted first field
            let chars: Vec<char> = trimmed.chars().collect();
            let mut i = 1usize;
            let mut nm = String::new();
            let mut closed = false;
            while i < chars.len() {
                let c = chars.get(i).copied().unwrap_or(' ');
                if c == '"' {
                    if chars.get(i + 1) == Some(&'"') {
                        nm.push('"');
                        i += 2;
                        continue;
                    }
                    closed = true;
                    i += 1;
                    break;
                }
                nm.push(c);
                i += 1;
            }
            if closed {
                let rest: String = chars.get(i..).map(|s| s.iter().collect()).unwrap_or_default();
                let rest = rest.trim_start();
                if let Some(r) = rest.strip_prefix([',', ';', '\t']) { (nm, r.to_string()) } else { (bare(line), String::new()) }
            } else {
                (bare(line), String::new())
            }
        } else if let Some(pos) = line.find([',', ';', '\t']) {
            (line.get(..pos).unwrap_or("").to_string(), line.get(pos + 1..).unwrap_or("").to_string())
        } else {
            (line.to_string(), String::new())
        };
        let row = Variable { name: bare(&name_s), text: bare(&text_s) };
        if out.is_empty() && name_key(&row.name) == "name" && name_key(&row.text) == "value" {
            continue;
        }
        out.push(row);
    }
    out
}
