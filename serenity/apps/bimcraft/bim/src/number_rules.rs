//! number-rules.js: Number by rule (MW.291; the JavaScript 0.14.0 `app/number-rules.js`). No DOM, no IFC.
//!
//! A rule is a pattern made of pieces, an order to count in, a scope (decided by the caller, who hands over the
//! elements) and options; it turns a list of elements into a list of marks, with the old mark beside each and any two
//! that would get the same one marked. Pattern text: plain text and pieces in braces; `{{` and `}}` are a literal brace.
//! `{counter} {counter start step digits}`, `{letter} {LETTER}`, `{level} {room} {roomTo} {type} {grid}` and
//! `{prop Pset.Name}`. Marks are capped at [`MARK_MAX`] characters.

#![allow(clippy::arithmetic_side_effects)]

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Value as J, json};

use crate::js::{jn, locale_cmp};

pub const MARK_MAX: usize = 60;
pub const LIMIT_PATTERN: usize = 160;
pub const LIMIT_NAME: usize = 48;
pub const LIMIT_RULES: usize = 50;
pub const LIMIT_COUNT: usize = 100_000;

/// An error as the page words it: `key` is a catalog key, `fill` its values (already strings).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleError {
    pub key: &'static str,
    pub fill: BTreeMap<String, String>,
}

fn err(key: &'static str, fill: &[(&str, String)]) -> RuleError {
    let mut m = BTreeMap::new();
    for (k, v) in fill {
        m.insert((*k).to_string(), v.clone());
    }
    RuleError { key, fill: m }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Counter { start: i64, step: i64, digits: usize },
    Letter { upper: bool, start: i64, step: i64 },
    Level,
    Room,
    RoomTo,
    Type,
    Grid,
    Prop(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    pub pieces: Vec<Piece>,
    pub errors: Vec<RuleError>,
}

const WORDS: [(&str, &str); 5] = [("level", "level"), ("room", "room"), ("roomto", "roomTo"), ("type", "type"), ("grid", "grid")];
const PROP_RE: &str = r"^[A-Za-z][A-Za-z0-9 _.-]{0,95}\.[A-Za-z][A-Za-z0-9 _.-]{0,47}$";

fn prop_ok(s: &str) -> bool {
    static RX: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    RX.get_or_init(|| regex::Regex::new(PROP_RE).ok()).as_ref().is_some_and(|rx| rx.is_match(s))
}

fn whole(v: Option<&str>, d: i64, lo: i64, hi: i64) -> i64 {
    let Some(s) = v else { return d };
    let n = crate::js::str_num(s);
    if n.is_finite() && n.fract() == 0.0 && n >= lo as f64 && n <= hi as f64 {
        // the bounds are small (<= 1e9), so a checked conversion is exact here
        #[allow(clippy::cast_possible_truncation)]
        let x = n as i64;
        x
    } else {
        d
    }
}

fn not_safe_int(v: &str) -> bool {
    let n = crate::js::str_num(v);
    !(n.is_finite() && n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
}

/// `parsePattern(text)`
pub fn parse_pattern(text: &str) -> Pattern {
    let src = text;
    let mut errors: Vec<RuleError> = Vec::new();
    let mut pieces: Vec<Piece> = Vec::new();
    if src.trim().is_empty() {
        return Pattern { pieces, errors: vec![err("nr.err.empty", &[])] };
    }
    if src.chars().count() > LIMIT_PATTERN {
        let n = LIMIT_PATTERN.to_string();
        return Pattern { pieces, errors: vec![err("nr.err.long", &[("n", n)])] };
    }
    let cs: Vec<char> = src.chars().collect();
    let mut buf = String::new();
    let flush = |buf: &mut String, pieces: &mut Vec<Piece>| {
        if !buf.is_empty() {
            pieces.push(Piece::Text(std::mem::take(buf)));
        }
    };
    let mut i = 0usize;
    while let Some(&c) = cs.get(i) {
        if c == '{' && cs.get(i.saturating_add(1)) == Some(&'{') {
            buf.push('{');
            i = i.saturating_add(2);
            continue;
        }
        if c == '}' && cs.get(i.saturating_add(1)) == Some(&'}') {
            buf.push('}');
            i = i.saturating_add(2);
            continue;
        }
        if c == '}' {
            errors.push(err("nr.err.brace", &[]));
            i = i.saturating_add(1);
            continue;
        }
        if c != '{' {
            buf.push(c);
            i = i.saturating_add(1);
            continue;
        }
        // find the closing brace
        let mut end: Option<usize> = None;
        let mut j = i.saturating_add(1);
        while let Some(&ch) = cs.get(j) {
            if ch == '}' {
                end = Some(j);
                break;
            }
            j = j.saturating_add(1);
        }
        let Some(end) = end else {
            errors.push(err("nr.err.brace", &[]));
            break;
        };
        let body: String = cs.get(i.saturating_add(1)..end).unwrap_or(&[]).iter().collect();
        let body = body.trim().to_string();
        let parts: Vec<&str> =
            body.split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | ';' | ':')).filter(|p| !p.is_empty()).collect();
        let word = parts.first().copied().unwrap_or("");
        i = end.saturating_add(1);
        flush(&mut buf, &mut pieces);
        let lw = word.to_lowercase();
        if lw == "counter" {
            let p1 = parts.get(1).copied();
            let p2 = parts.get(2).copied();
            let p3 = parts.get(3).copied();
            let start = whole(p1, 1, 0, 1_000_000_000);
            let step = whole(p2, 1, 1, 1_000_000);
            let digits = whole(p3, 1, 1, 8);
            let bad1 = p1.is_some_and(not_safe_int);
            let bad2 = p2.is_some_and(|s| crate::js::str_num(s) < 1.0);
            let bad3 = p3.is_some_and(|s| !(1.0..=8.0).contains(&crate::js::str_num(s)));
            if bad1 || bad2 || bad3 {
                errors.push(err("nr.err.counter", &[("text", body.clone())]));
            }
            pieces.push(Piece::Counter { start, step, digits: usize::try_from(digits).unwrap_or(1) });
        } else if lw == "letter" {
            let upper = word == "LETTER";
            let start = whole(parts.get(1).copied(), 1, 1, 1_000_000);
            let step = whole(parts.get(2).copied(), 1, 1, 1_000);
            pieces.push(Piece::Letter { upper, start, step });
        } else if let Some((_, kind)) = WORDS.iter().find(|(w, _)| *w == lw) {
            pieces.push(match *kind {
                "level" => Piece::Level,
                "room" => Piece::Room,
                "roomTo" => Piece::RoomTo,
                "type" => Piece::Type,
                _ => Piece::Grid,
            });
        } else if lw == "prop" {
            let after: String = body.chars().skip(word.chars().count()).collect();
            let f = after.trim().to_string();
            if !prop_ok(&f) {
                errors.push(err("nr.err.prop", &[("text", f)]));
            } else {
                pieces.push(Piece::Prop(f));
            }
        } else {
            errors.push(err("nr.err.piece", &[("piece", word.to_string())]));
        }
    }
    flush(&mut buf, &mut pieces);
    if errors.is_empty() && !pieces.iter().any(|p| !matches!(p, Piece::Text(_))) {
        errors.push(err("nr.err.nopiece", &[]));
    }
    Pattern { pieces, errors }
}

const COUNT: char = '\u{0001}';

fn letter_of_num(n: i64, upper: bool) -> String {
    if n < 1 {
        return String::new();
    }
    let mut k = n;
    let mut s = String::new();
    while k > 0 {
        let r = (k - 1).rem_euclid(26);
        if let Some(ch) = char::from_u32(97u32.saturating_add(u32::try_from(r).unwrap_or(0))) {
            s.push(ch);
        }
        k = (k - 1) / 26;
    }
    let out: String = s.chars().rev().collect();
    if upper { out.to_uppercase() } else { out }
}

/// `letterOf(n)`: 'a' for 1, 'z' for 26, 'aa' for 27; '' for n < 1.
pub fn letter_of(n: i64, upper: bool) -> String {
    letter_of_num(n, upper)
}

/// `counterOf(text)`: the number a letters string stands for.
pub fn counter_of(text: &str) -> i64 {
    let s = text.to_lowercase();
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_lowercase()) {
        return 0;
    }
    let mut n: i64 = 0;
    for ch in s.chars() {
        let d = i64::from(ch as u32).saturating_sub(96);
        n = n.saturating_mul(26).saturating_add(d);
    }
    n
}

fn value_of(piece: &Piece, el: &Element) -> String {
    match piece {
        Piece::Text(s) => s.clone(),
        Piece::Level => el.level_name.clone(),
        Piece::Room => el.room.clone(),
        Piece::RoomTo => el.room_to.clone(),
        Piece::Type => el.type_name.clone(),
        Piece::Grid => el.grid.clone(),
        Piece::Prop(f) => el.props.get(f).cloned().unwrap_or_default(),
        Piece::Counter { .. } | Piece::Letter { .. } => String::new(),
    }
}

/// The mark of `el` for counter index `i` (0, 1, 2 …); with `i` None the counters are left as a marker (the "stem").
pub fn render(pieces: &[Piece], el: &Element, i: Option<usize>) -> String {
    let mut s = String::new();
    for p in pieces {
        match p {
            Piece::Counter { start, step, digits } => match i {
                None => s.push(COUNT),
                Some(idx) => {
                    let idx = i64::try_from(idx).unwrap_or(i64::MAX);
                    let v = start.saturating_add(idx.saturating_mul(*step));
                    s.push_str(&format!("{:0>width$}", v, width = *digits));
                }
            },
            Piece::Letter { upper, start, step } => match i {
                None => s.push(COUNT),
                Some(idx) => {
                    let idx = i64::try_from(idx).unwrap_or(i64::MAX);
                    let v = start.saturating_add(idx.saturating_mul(*step));
                    s.push_str(&letter_of_num(v, *upper));
                }
            },
            other => s.push_str(&value_of(other, el)),
        }
    }
    if s.chars().count() > MARK_MAX { s.chars().take(MARK_MAX).collect() } else { s }
}

fn escape_regex(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, '.' | '*' | '+' | '?' | '^' | '$' | '{' | '}' | '(' | ')' | '|' | '[' | ']' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// The index `i` of an old mark that already fits the pattern for this element (the first counter), or None.
fn index_of_old(pieces: &[Piece], el: &Element, old: &str) -> Option<usize> {
    if old.is_empty() {
        return None;
    }
    let mut re = String::from("^");
    let mut kinds: Vec<&Piece> = Vec::new();
    for p in pieces {
        match p {
            Piece::Counter { digits, .. } => {
                re.push_str(&format!(r"(\d{{{},}})", digits));
                kinds.push(p);
            }
            Piece::Letter { upper, .. } => {
                re.push_str(if *upper { "([A-Z]+)" } else { "([a-z]+)" });
                kinds.push(p);
            }
            other => re.push_str(&escape_regex(&value_of(other, el))),
        }
    }
    re.push('$');
    let rx = regex::Regex::new(&re).ok()?;
    let c = rx.captures(old)?;
    let Some(first) = kinds.first().copied() else { return Some(0) };
    let m = c.get(1)?.as_str();
    let (v, start, step) = match first {
        Piece::Counter { start, step, .. } => (m.parse::<i64>().ok()?, *start, *step),
        Piece::Letter { start, step, .. } => (counter_of(m), *start, *step),
        _ => return None,
    };
    if step <= 0 {
        return None;
    }
    let diff = v.checked_sub(start)?;
    if diff < 0 || diff % step != 0 {
        return None;
    }
    usize::try_from(diff / step).ok()
}

/// One element passed to the rules (the caller decides the scope).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Element {
    pub guid: String,
    pub id: f64,
    pub cls: String,
    pub level_id: String,
    pub level_name: String,
    pub elevation: f64,
    pub x: f64,
    pub y: f64,
    pub type_name: String,
    pub size_key: String,
    pub tag: String,
    pub room: String,
    pub room_to: String,
    pub grid: String,
    pub props: BTreeMap<String, String>,
}

fn num_diff(a: f64, b: f64) -> Option<Ordering> {
    let d = a - b;
    if d.is_nan() || d == 0.0 {
        None
    } else if d < 0.0 {
        Some(Ordering::Less)
    } else {
        Some(Ordering::Greater)
    }
}

fn natural(a: &str, b: &str) -> Ordering {
    if a == b { Ordering::Equal } else { locale_cmp(a, b) }
}

fn xy(e: &Element, k: &str) -> f64 {
    if k == "x" {
        e.x
    } else if k == "y" {
        e.y
    } else {
        f64::NAN
    }
}

fn prop_text<'a>(e: &'a Element, prop: &str) -> &'a str {
    e.props.get(prop).map_or("", String::as_str)
}

fn lines<'a>(list: &[&'a Element], major: &str, minor: &str, tol: f64) -> Vec<&'a Element> {
    let mut s: Vec<&'a Element> = list.to_vec();
    s.sort_by(|a, b| {
        num_diff(xy(a, major), xy(b, major)).or_else(|| num_diff(xy(a, minor), xy(b, minor))).unwrap_or_else(|| natural(&a.guid, &b.guid))
    });
    let mut res: Vec<&'a Element> = Vec::new();
    let mut i = 0usize;
    while i < s.len() {
        let Some(first) = s.get(i) else { break };
        let base = xy(first, major);
        let start = i;
        while i < s.len() {
            let Some(e) = s.get(i) else { break };
            if !(xy(e, major) - base <= tol) {
                break;
            }
            i = i.saturating_add(1);
        }
        let mut row: Vec<&'a Element> = s.get(start..i).unwrap_or(&[]).to_vec();
        row.sort_by(|a, b| num_diff(xy(a, minor), xy(b, minor)).unwrap_or_else(|| natural(&a.guid, &b.guid)));
        res.extend(row);
    }
    res
}

/// `orderElements(els, { by, prop, rowTol })`: by 'reading' (level, then rows bottom to top, each left to right),
/// 'across' (level, then columns left to right, each bottom to top) or 'prop' (level, then the property's value, then
/// reading).
pub fn order_elements<'a>(els: &'a [Element], by: &str, prop: &str, row_tol: f64) -> Vec<&'a Element> {
    let tol = if row_tol > 0.0 { row_tol } else { 500.0 };
    let mut by_level: Vec<(String, Vec<&'a Element>)> = Vec::new();
    for e in els {
        let k = e.level_id.clone();
        if let Some((_, list)) = by_level.iter_mut().find(|(key, _)| *key == k) {
            list.push(e);
        } else {
            by_level.push((k, vec![e]));
        }
    }
    by_level.sort_by(|(_, la), (_, lb)| {
        let ea = la.first().map_or(0.0, |e| e.elevation);
        let eb = lb.first().map_or(0.0, |e| e.elevation);
        let sa = la.first().map_or("", |e| e.level_name.as_str());
        let sb = lb.first().map_or("", |e| e.level_name.as_str());
        num_diff(ea, eb).unwrap_or_else(|| natural(sa, sb))
    });
    let mut out: Vec<&Element> = Vec::new();
    for (_, list) in by_level {
        if by == "across" {
            out.extend(lines(&list, "x", "y", tol));
        } else if by == "prop" {
            let mut v = lines(&list, "y", "x", tol);
            v.sort_by(|a, b| natural(prop_text(a, prop), prop_text(b, prop)));
            out.extend(v);
        } else {
            out.extend(lines(&list, "y", "x", tol));
        }
    }
    out
}

/// A cleaned rule (`cleanRule`).
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub pattern: String,
    pub cls: String,
    pub scope: String,
    pub level: String,
    pub order: String,
    pub order_prop: String,
    pub row_tol: f64,
    pub restart: String,
    pub keep_existing: bool,
    pub same_for_like: bool,
}

impl Default for Rule {
    fn default() -> Self {
        Rule {
            pattern: String::new(),
            cls: "IFCDOOR".into(),
            scope: "model".into(),
            level: String::new(),
            order: "reading".into(),
            order_prop: String::new(),
            row_tol: 500.0,
            restart: "never".into(),
            keep_existing: false,
            same_for_like: false,
        }
    }
}

fn text_field(v: Option<&J>, fallback: &str) -> String {
    match v {
        None | Some(J::Null) => fallback.to_string(),
        Some(other) => cc_cad::js::to_js_string(other),
    }
}

fn slice_chars(s: &str, n: usize) -> String {
    if s.chars().count() > n { s.chars().take(n).collect() } else { s.to_string() }
}

/// A rule from untrusted data (a saved rule in a file).
pub fn clean_rule(raw: Option<&J>) -> Rule {
    let Some(r) = raw.filter(|v| v.is_object() || v.is_array()) else { return Rule::default() };
    let get = |k: &str| r.get(k);
    let pattern = slice_chars(&text_field(get("pattern"), ""), LIMIT_PATTERN);
    let cls_raw: String =
        text_field(get("cls"), "IFCDOOR").chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_uppercase();
    let cls = slice_chars(&cls_raw, 60);
    let cls = if cls.is_empty() { "IFCDOOR".to_string() } else { cls };
    let scope = match get("scope").and_then(J::as_str) {
        Some("level") => "level",
        Some("selection") => "selection",
        _ => "model",
    }
    .to_string();
    let level = slice_chars(&text_field(get("level"), ""), 80);
    let order = match get("order").and_then(J::as_str) {
        Some("across") => "across",
        Some("prop") => "prop",
        _ => "reading",
    }
    .to_string();
    let order_prop_raw = if cc_cad::js::truthy(get("orderProp")) { text_field(get("orderProp"), "") } else { String::new() };
    let order_prop = if regex::Regex::new(PROP_RE).is_ok_and(|rx| rx.is_match(&order_prop_raw)) { order_prop_raw } else { String::new() };
    let row_tol_num = cc_cad::js::to_number_opt(get("rowTol"));
    let row_tol = if row_tol_num > 0.0 && row_tol_num <= 100_000.0 { row_tol_num } else { 500.0 };
    let restart = match get("restart").and_then(J::as_str) {
        Some("level") => "level",
        Some("text") => "text",
        _ => "never",
    }
    .to_string();
    let keep_existing = get("keepExisting") == Some(&J::Bool(true));
    let same_for_like = get("sameForLike") == Some(&J::Bool(true));
    Rule { pattern, cls, scope, level, order, order_prop, row_tol, restart, keep_existing, same_for_like }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamedRule {
    pub name: String,
    pub rule: Rule,
}

/// Saved rules from untrusted data: a JSON string, a list, or `{ rules: [...] }`.
pub fn clean_rules(raw: Option<&J>) -> Vec<NamedRule> {
    let v = match raw {
        None | Some(J::Null) => return Vec::new(),
        Some(J::String(s)) => {
            let Ok(v) = serde_json::from_str::<J>(s) else { return Vec::new() };
            v
        }
        Some(v) => v.clone(),
    };
    let list = if let Some(arr) = v.as_array() {
        arr.clone()
    } else if let Some(arr) = v.get("rules").and_then(J::as_array) {
        arr.clone()
    } else {
        return Vec::new();
    };
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<NamedRule> = Vec::new();
    for x in list.iter().take(LIMIT_RULES) {
        let name_raw = match x.get("name") {
            None | Some(J::Null) => String::new(),
            Some(n) => cc_cad::js::to_js_string(n),
        };
        let name = slice_chars(name_raw.trim(), LIMIT_NAME);
        if name.is_empty() || seen.contains(&name.to_lowercase()) {
            continue;
        }
        seen.insert(name.to_lowercase());
        out.push(NamedRule { name, rule: clean_rule(Some(x)) });
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub guid: String,
    pub id: f64,
    pub old: String,
    pub mark: String,
    pub changed: bool,
    pub dup: bool,
    pub kept: bool,
    pub like: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub total: usize,
    pub changed: usize,
    pub dup: usize,
    pub kept: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub rows: Vec<Row>,
    pub dups: Vec<String>,
    pub errors: Vec<RuleError>,
    pub counts: Counts,
}

fn like_key(e: &Element, restart: &str) -> String {
    [e.cls.as_str(), e.type_name.as_str(), e.size_key.as_str(), if restart == "level" { e.level_id.as_str() } else { "" }].join("|")
}

/// `planNumbers(rule, els, { taken })`
pub fn plan_numbers(rule_in: Option<&J>, els: &[Element], taken: &HashSet<String>) -> Plan {
    let rule = clean_rule(rule_in);
    let pr = parse_pattern(&rule.pattern);
    if !pr.errors.is_empty() {
        return Plan { rows: Vec::new(), dups: Vec::new(), errors: pr.errors, counts: Counts::default() };
    }
    if els.len() > LIMIT_COUNT {
        let n = LIMIT_COUNT.to_string();
        return Plan { rows: Vec::new(), dups: Vec::new(), errors: vec![err("nr.err.many", &[("n", n)])], counts: Counts::default() };
    }
    let pieces = pr.pieces;
    let has_counter = pieces.iter().any(|p| matches!(p, Piece::Counter { .. } | Piece::Letter { .. }));
    let ordered = order_elements(els, &rule.order, &rule.order_prop, rule.row_tol);
    let group = |e: &Element| -> String {
        if rule.restart == "level" {
            e.level_id.clone()
        } else if rule.restart == "text" {
            render(&pieces, e, None)
        } else {
            String::new()
        }
    };
    let mut used: HashMap<String, HashSet<usize>> = HashMap::new();
    let mut kept_mark: HashMap<String, String> = HashMap::new();
    if rule.keep_existing && has_counter {
        for e in &ordered {
            let Some(i) = index_of_old(&pieces, e, &e.tag) else { continue };
            let g = group(e);
            used.entry(g).or_default().insert(i);
            kept_mark.insert(e.guid.clone(), e.tag.clone());
        }
    } else if rule.keep_existing {
        for e in &ordered {
            if !e.tag.is_empty() && e.tag == render(&pieces, e, None) {
                kept_mark.insert(e.guid.clone(), e.tag.clone());
            }
        }
    }
    let mut next: HashMap<String, usize> = HashMap::new();
    let mut like_mark: HashMap<String, String> = HashMap::new();
    let mut rows: Vec<Row> = Vec::new();
    for e in &ordered {
        let mut row = Row {
            guid: e.guid.clone(),
            id: e.id,
            old: e.tag.clone(),
            mark: String::new(),
            changed: false,
            dup: false,
            kept: false,
            like: false,
        };
        if let Some(m) = kept_mark.get(&e.guid) {
            row.mark = m.clone();
            row.kept = true;
            rows.push(row);
            continue;
        }
        if rule.same_for_like
            && let Some(m) = like_mark.get(&like_key(e, &rule.restart))
        {
            row.mark = m.clone();
            row.like = true;
            rows.push(row);
            continue;
        }
        if !has_counter {
            row.mark = render(&pieces, e, None);
        } else {
            let g = group(e);
            let u = used.get(&g);
            let mut i = next.get(&g).copied().unwrap_or(0);
            while u.is_some_and(|s| s.contains(&i)) {
                i = i.saturating_add(1);
            }
            next.insert(g, i.saturating_add(1));
            row.mark = render(&pieces, e, Some(i));
        }
        if rule.same_for_like {
            like_mark.insert(like_key(e, &rule.restart), row.mark.clone());
        }
        rows.push(row);
    }
    // a mark held by more than one element that is not "the same like" (or by an element outside the scope) is a clash
    let mut holders: Vec<(String, Vec<usize>)> = Vec::new();
    for (idx, r) in rows.iter().enumerate() {
        if let Some((_, list)) = holders.iter_mut().find(|(m, _)| *m == r.mark) {
            list.push(idx);
        } else {
            holders.push((r.mark.clone(), vec![idx]));
        }
    }
    let by_guid: HashMap<&str, &Element> = ordered.iter().map(|e| (e.guid.as_str(), *e)).collect();
    let mut dups: Vec<String> = Vec::new();
    for (mark, list) in &holders {
        let clash = list.len() > 1
            && (!rule.same_for_like
                || list
                    .iter()
                    .filter_map(|i| rows.get(*i))
                    .filter_map(|r| by_guid.get(r.guid.as_str()))
                    .map(|e| like_key(e, &rule.restart))
                    .collect::<HashSet<String>>()
                    .len()
                    > 1);
        let every_old = list.iter().filter_map(|i| rows.get(*i)).all(|r| r.old.as_str() == mark.as_str());
        let other = taken.contains(mark) && !every_old;
        if !mark.is_empty() && (clash || other) {
            dups.push(mark.clone());
            for i in list {
                if let Some(r) = rows.get_mut(*i) {
                    r.dup = true;
                }
            }
        }
    }
    for r in &mut rows {
        r.changed = r.mark != r.old;
    }
    let counts = Counts {
        total: rows.len(),
        changed: rows.iter().filter(|r| r.changed).count(),
        dup: rows.iter().filter(|r| r.dup).count(),
        kept: rows.iter().filter(|r| r.kept).count(),
    };
    Plan { rows, dups, errors: Vec::new(), counts }
}

/// A room of a plan for [`nearest_rooms`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Room {
    pub number: String,
    pub poly: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NearRoom {
    pub number: String,
    pub d: f64,
}

fn poly_dist(p: [f64; 2], poly: &[[f64; 2]]) -> f64 {
    let mut inside = false;
    let mut best = f64::INFINITY;
    let n = poly.len();
    if n == 0 {
        return best;
    }
    let mut j = n - 1;
    for i in 0..n {
        let a = poly.get(j).copied().unwrap_or([0.0, 0.0]);
        let b = poly.get(i).copied().unwrap_or([0.0, 0.0]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let den = b[1] - a[1];
            if den != 0.0 {
                let x = (b[0] - a[0]) * (p[1] - a[1]) / den + a[0];
                if p[0] < x {
                    inside = !inside;
                }
            }
        }
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let l2 = if dx * dx + dy * dy == 0.0 { 1.0 } else { dx * dx + dy * dy };
        let u = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
        let dist = (p[0] - a[0] - u * dx).hypot(p[1] - a[1] - u * dy);
        if dist < best {
            best = dist;
        }
        j = i;
    }
    if inside { 0.0 } else { best }
}

/// The nearest rooms of a plan point: at most two distinct numbers within `max` mm.
pub fn nearest_rooms(p: [f64; 2], rooms: &[Room], max: f64) -> Vec<NearRoom> {
    let mut list: Vec<NearRoom> = Vec::new();
    for r in rooms {
        if r.poly.len() >= 3 {
            let d = poly_dist(p, &r.poly);
            if d <= max {
                list.push(NearRoom { number: r.number.clone(), d });
            }
        }
    }
    list.sort_by(|a, b| num_diff(a.d, b.d).unwrap_or_else(|| natural(&a.number, &b.number)));
    let mut seen: HashSet<String> = HashSet::new();
    list.into_iter()
        .filter(|r| {
            if seen.contains(&r.number) {
                false
            } else {
                seen.insert(r.number.clone());
                true
            }
        })
        .take(2)
        .collect()
}

/// A grid line for [`grid_label`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GridAxis {
    pub tag: String,
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub fam: Option<String>,
}

/// The labels of the nearest grid lines of a point: a letter line and a number line, joined with a dash (B-3).
pub fn grid_label(p: [f64; 2], axes: &[GridAxis]) -> String {
    let mut best_u: Option<(f64, String)> = None;
    let mut best_v: Option<(f64, String)> = None;
    for x in axes {
        let fam_u = x.fam.as_deref() == Some("u") || x.tag.ends_with(|c: char| c.is_ascii_digit());
        let dx = x.b[0] - x.a[0];
        let dy = x.b[1] - x.a[1];
        let l2 = dx * dx + dy * dy;
        if !(l2 > 0.0) || x.tag.is_empty() {
            continue;
        }
        let d = ((p[0] - x.a[0]) * dy - (p[1] - x.a[1]) * dx).abs() / l2.sqrt();
        let slot = if fam_u { &mut best_u } else { &mut best_v };
        if slot.as_ref().is_none_or(|(bd, _)| d < *bd) {
            *slot = Some((d, x.tag.clone()));
        }
    }
    [best_v.map(|(_, t)| t), best_u.map(|(_, t)| t)].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-")
}

/// A helper for tests / harnesses: the JS row as JSON.
pub fn row_json(r: &Row) -> J {
    json!({
        "guid": r.guid,
        "id": num_json(r.id),
        "old": r.old,
        "mark": r.mark,
        "changed": r.changed,
        "dup": r.dup,
        "kept": r.kept,
        "like": r.like,
    })
}

fn num_json(x: f64) -> J {
    jn(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(g: &str, x: f64, y: f64) -> Element {
        Element {
            guid: g.into(),
            id: 1.0,
            cls: "IFCDOOR".into(),
            level_id: "L1".into(),
            level_name: "Level 1".into(),
            elevation: 0.0,
            x,
            y,
            type_name: "Single".into(),
            size_key: "900x2100".into(),
            ..Element::default()
        }
    }

    fn l2(g: &str, x: f64, y: f64) -> Element {
        Element { level_id: "L2".into(), level_name: "Level 2".into(), elevation: 3000.0, ..el(g, x, y) }
    }

    fn marks(p: &Plan) -> String {
        p.rows.iter().map(|r| r.mark.as_str()).collect::<Vec<_>>().join(",")
    }

    #[test]
    fn patterns_and_letters() {
        let p = parse_pattern("W-{counter 1 1 3}");
        assert!(p.errors.is_empty());
        assert_eq!(p.pieces.len(), 2);
        assert!(matches!(p.pieces.get(1), Some(Piece::Counter { digits: 3, .. })));
        let p = parse_pattern("{room}{letter}");
        assert_eq!(
            p.pieces
                .iter()
                .map(|x| match x {
                    Piece::Room => "room",
                    Piece::Letter { .. } => "letter",
                    _ => "?",
                })
                .collect::<Vec<_>>()
                .join(","),
            "room,letter"
        );
        assert!(matches!(parse_pattern("{LETTER}").pieces.first(), Some(Piece::Letter { upper: true, .. })));
        assert_eq!(parse_pattern("").errors.first().map(|e| e.key), Some("nr.err.empty"));
        assert_eq!(parse_pattern("abc").errors.first().map(|e| e.key), Some("nr.err.nopiece"));
        assert_eq!(parse_pattern("{nope}").errors.first().map(|e| e.key), Some("nr.err.piece"));
        assert_eq!(parse_pattern("{counter 1 0 3}").errors.first().map(|e| e.key), Some("nr.err.counter"));
        assert_eq!(parse_pattern("{counter 1 1 9}").errors.first().map(|e| e.key), Some("nr.err.counter"));
        assert!(
            matches!(parse_pattern("{prop Pset_DoorCommon.FireRating}").pieces.first(), Some(Piece::Prop(f)) if f == "Pset_DoorCommon.FireRating")
        );
        assert_eq!(parse_pattern("{prop bad}").errors.first().map(|e| e.key), Some("nr.err.prop"));
        assert!(matches!(parse_pattern("{{x}}{counter}").pieces.first(), Some(Piece::Text(t)) if t == "{x}"));
        assert_eq!(parse_pattern("{counter").errors.len(), 1);
        let long = format!("{}{{counter}}", "x".repeat(200));
        assert_eq!(parse_pattern(&long).errors.first().map(|e| e.key), Some("nr.err.long"));
        assert_eq!(letter_of(1, false), "a");
        assert_eq!(letter_of(26, false), "z");
        assert_eq!(letter_of(27, false), "aa");
        assert_eq!(letter_of(52, false), "az");
        assert_eq!(letter_of(53, false), "ba");
        assert_eq!(letter_of(0, false), "");
        assert_eq!(counter_of("aa"), 27);
        assert_eq!(counter_of("b"), 2);
        assert_eq!(counter_of("A1"), 0);
        let pieces = parse_pattern("D{counter 5 5 3}").pieces;
        assert_eq!(render(&pieces, &el("a", 0.0, 0.0), Some(2)), "D015");
    }

    #[test]
    fn ordering_and_plans() {
        let set =
            vec![l2("e", 100.0, 100.0), el("b", 5000.0, 100.0), el("a", 100.0, 150.0), el("c", 200.0, 4000.0), el("d", 100.0, 4100.0)];
        let ro: String = order_elements(&set, "reading", "", 500.0).iter().map(|e| e.guid.as_str()).collect();
        assert_eq!(ro, "abdce");
        let ra: String = order_elements(&set, "across", "", 500.0).iter().map(|e| e.guid.as_str()).collect();
        assert_eq!(ra, "acdbe");
        let mut pa = el("a", 0.0, 0.0);
        pa.props.insert("P.N".into(), "B".into());
        let mut pb = el("b", 1.0, 0.0);
        pb.props.insert("P.N".into(), "A".into());
        let rp: String = order_elements(&[pa, pb], "prop", "P.N", 500.0).iter().map(|e| e.guid.as_str()).collect();
        assert_eq!(rp, "ba");

        let doors = vec![el("d1", 0.0, 0.0), el("d2", 1000.0, 0.0), el("d3", 2000.0, 0.0)];
        let mut doors2 = doors.clone();
        for d in &mut doors2 {
            d.room = if d.guid == "d3" { "102".into() } else { "101".into() };
        }
        let r = plan_numbers(Some(&json!({ "pattern": "{room}{letter}", "restart": "text" })), &doors2, &HashSet::new());
        assert_eq!(marks(&r), "101a,101b,102a");
        let r = plan_numbers(Some(&json!({ "pattern": "D-{counter 1 1 3}" })), &doors, &HashSet::new());
        assert_eq!(marks(&r), "D-001,D-002,D-003");
        assert_eq!(r.counts.changed, 3);
        assert!(r.dups.is_empty());
        let mut with_l2 = doors.clone();
        with_l2.push(l2("x", 0.0, 0.0));
        let r = plan_numbers(Some(&json!({ "pattern": "D-{counter}", "restart": "level" })), &with_l2, &HashSet::new());
        assert_eq!(marks(&r), "D-1,D-2,D-3,D-1");
        let r = plan_numbers(Some(&json!({ "pattern": "{room}" })), &doors2, &HashSet::new());
        assert_eq!(r.dups.join(","), "101");
        assert_eq!(r.rows.iter().filter(|x| x.dup).count(), 2);
        let r = plan_numbers(Some(&json!({ "pattern": "{room}", "sameForLike": true })), &doors2, &HashSet::new());
        assert!(r.dups.is_empty() || r.dups.join(",") == "101");
    }

    #[test]
    fn keep_existing_taken_like_and_errors() {
        let mut have = vec![el("d1", 0.0, 0.0), el("d2", 1000.0, 0.0), el("d3", 2000.0, 0.0), el("d4", 3000.0, 0.0), el("d5", 4000.0, 0.0)];
        for (i, d) in have.iter_mut().enumerate() {
            d.tag = ["D-001", "D-002", "D-004", "old", ""].get(i).copied().unwrap_or("").into();
        }
        let r = plan_numbers(Some(&json!({ "pattern": "D-{counter 1 1 3}", "keepExisting": true })), &have, &HashSet::new());
        assert!(r.rows.iter().take(3).all(|x| x.kept && !x.changed));
        assert_eq!(r.rows.get(3).map(|x| x.mark.as_str()), Some("D-003"));
        assert_eq!(r.rows.get(4).map(|x| x.mark.as_str()), Some("D-005"));
        assert!(r.dups.is_empty());
        assert_eq!(r.counts.kept, 3);
        let r = plan_numbers(Some(&json!({ "pattern": "D-{counter 1 1 3}", "keepExisting": false })), &have, &HashSet::new());
        assert_eq!(marks(&r), "D-001,D-002,D-003,D-004,D-005");
        assert_eq!(r.counts.changed, 3);

        let mut taken = HashSet::new();
        taken.insert("D-1".to_string());
        let r = plan_numbers(Some(&json!({ "pattern": "D-{counter}" })), &[el("a", 0.0, 0.0)], &taken);
        assert_eq!(r.dups.join(","), "D-1");
        let mut tagged = el("a", 0.0, 0.0);
        tagged.tag = "D-1".into();
        let r = plan_numbers(Some(&json!({ "pattern": "D-{counter}" })), &[tagged], &taken);
        assert!(r.dups.is_empty());

        let mut wins = vec![el("w1", 0.0, 0.0), el("w2", 1.0, 0.0), el("w3", 2.0, 0.0)];
        for w in &mut wins {
            w.cls = "IFCWINDOW".into();
            w.size_key = "1x1".into();
        }
        if let Some(w) = wins.get_mut(0) {
            w.type_name = "A".into();
        }
        if let Some(w) = wins.get_mut(1) {
            w.type_name = "B".into();
        }
        if let Some(w) = wins.get_mut(2) {
            w.type_name = "A".into();
        }
        let r = plan_numbers(Some(&json!({ "pattern": "W{counter 1 1 2}", "sameForLike": true })), &wins, &HashSet::new());
        assert_eq!(marks(&r), "W01,W02,W01");
        assert!(r.dups.is_empty());
        assert!(r.rows.get(2).is_some_and(|x| x.like));

        let bad = plan_numbers(Some(&json!({ "pattern": "{x}" })), &have, &HashSet::new());
        assert_eq!(bad.errors.len(), 1);
        assert!(bad.rows.is_empty());
        assert!(plan_numbers(Some(&json!({ "pattern": "D{counter}" })), &[], &HashSet::new()).rows.is_empty());

        let mut a = el("a", 0.0, 0.0);
        a.grid = "B-3".into();
        a.props.insert("P.N".into(), "X".into());
        let r = plan_numbers(Some(&json!({ "pattern": "{level}-{type}-{grid}-{prop P.N}-{counter}" })), &[a], &HashSet::new());
        assert_eq!(r.rows.first().map(|x| x.mark.as_str()), Some("Level 1-Single-B-3-X-1"));
        let long = render(&parse_pattern("{counter}").pieces, &el("a", 0.0, 0.0), Some(0));
        assert!(long.chars().count() <= 60);
    }

    #[test]
    fn cleaning_and_rooms_and_grids() {
        let r = clean_rule(Some(&json!({ "cls": "ifc door!", "order": "zzz", "restart": "x", "keepExisting": "yes" })));
        assert!(!r.keep_existing);
        assert_eq!(r.order, "reading");
        assert_eq!(r.cls, "IFCDOOR");
        let raw = json!([{ "name": "A", "pattern": "x{counter}" }, { "name": "a" }, { "name": "" }, 5, { "name": "B" }]);
        assert_eq!(clean_rules(Some(&raw)).len(), 2);
        let s = J::String("not json".into());
        assert!(clean_rules(Some(&s)).is_empty());
        assert!(clean_rules(None).is_empty());
        let saved = json!({ "rules": [{ "name": "Z" }] });
        assert_eq!(clean_rules(Some(&saved)).len(), 1);

        let sq = |x: f64, y: f64, s: f64| vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]];
        let rooms =
            vec![Room { number: "101".into(), poly: sq(0.0, 0.0, 3000.0) }, Room { number: "102".into(), poly: sq(3200.0, 0.0, 3000.0) }];
        assert_eq!(nearest_rooms([1500.0, 1500.0], &rooms, 1200.0).first().map(|r| r.number.as_str()), Some("101"));
        let dn = nearest_rooms([3100.0, 1500.0], &rooms, 1200.0);
        assert_eq!(dn.len(), 2);
        let mut names: Vec<&str> = dn.iter().map(|r| r.number.as_str()).collect();
        names.sort();
        assert_eq!(names, vec!["101", "102"]);
        assert!(nearest_rooms([20000.0, 20000.0], &rooms, 1200.0).is_empty());
        let axes = vec![
            GridAxis { tag: "A".into(), fam: Some("v".into()), a: [0.0, 0.0], b: [0.0, 9000.0] },
            GridAxis { tag: "B".into(), fam: Some("v".into()), a: [4000.0, 0.0], b: [4000.0, 9000.0] },
            GridAxis { tag: "1".into(), fam: Some("u".into()), a: [0.0, 0.0], b: [9000.0, 0.0] },
            GridAxis { tag: "3".into(), fam: Some("u".into()), a: [0.0, 6000.0], b: [9000.0, 6000.0] },
        ];
        assert_eq!(grid_label([4100.0, 5800.0], &axes), "B-3");
        assert_eq!(grid_label([4100.0, 5800.0], &[]), "");
    }
}
