//! symbol-sets.js (0.8 round 3, GH.3-F/G) — the registry of plan symbol sets: a set is read as untrusted data (bounds,
//! ids, geometry); bad symbols are dropped and reported; search is accent- and case-blind; symbols are drawn in the plan
//! (rotated, scaled, moved) and as an `<svg>` picture; placed symbols that are missing or lost their wall are listed in
//! the shared Problems shape. No DOM, no imports (the JavaScript 0.14.0 `app/symbol-sets.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value as J};

use crate::js::{self, num_str};

pub const LIMIT_SETS: usize = 40;
pub const LIMIT_SYMBOLS: usize = 400;
pub const LIMIT_ENTS: usize = 300;
pub const LIMIT_POINTS: usize = 400;
pub const LIMIT_TEXT: usize = 120;
pub const LIMIT_COORD: f64 = 1000.0;

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn obj(pairs: Vec<(&str, J)>) -> J {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    J::Object(m)
}
fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}
fn s_truthy(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => {
            let x = n.as_f64().unwrap_or(0.0);
            if x == 0.0 { String::new() } else { num_str(x) }
        }
        Some(J::Bool(b)) => {
            if *b {
                "true".to_string()
            } else {
                String::new()
            }
        }
        Some(other) => other.to_string(),
    }
}

fn is_ctrl_clean(c: char) -> bool {
    let u = c as u32;
    u <= 0x1f || u == 0x7f || (0x202a..=0x202e).contains(&u) || (0x2066..=0x2069).contains(&u)
}

/// `clean(s, n)`: control and direction marks removed, trimmed, cut to n.
pub fn clean(s: &str, n: usize) -> String {
    s.chars().filter(|c| !is_ctrl_clean(*c)).collect::<String>().trim().chars().take(n).collect()
}
pub fn clean_opt(v: Option<&J>, n: usize) -> String {
    clean(&sval(v), n)
}

fn valid_id_re(s: &str) -> bool {
    let cs: Vec<char> = s.chars().collect();
    if cs.is_empty() || cs.len() > 48 {
        return false;
    }
    if !cs[0].is_ascii_lowercase() {
        return false;
    }
    cs.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '.' || *c == '_' || *c == '-')
}
fn fin(v: Option<&J>) -> Option<f64> {
    match v {
        Some(J::Number(n)) => {
            let x = n.as_f64()?;
            if x.is_finite() && x.abs() <= LIMIT_COORD { Some(x) } else { None }
        }
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ent {
    Line { x1: f64, y1: f64, x2: f64, y2: f64 },
    Circle { cx: f64, cy: f64, r: f64 },
    Arc { cx: f64, cy: f64, r: f64, a0: f64, a1: f64 },
    Poly { closed: bool, pts: Vec<[f64; 2]> },
    Hatch { solid: bool, loops: Vec<Vec<f64>> },
    Text { x: f64, y: f64, h: f64, s: String, rot: f64 },
}

impl Ent {
    pub fn json(&self) -> J {
        match self {
            Ent::Line { x1, y1, x2, y2 } => {
                obj(vec![("type", jstr("line")), ("x1", jnum(*x1)), ("y1", jnum(*y1)), ("x2", jnum(*x2)), ("y2", jnum(*y2))])
            }
            Ent::Circle { cx, cy, r } => obj(vec![("type", jstr("circle")), ("cx", jnum(*cx)), ("cy", jnum(*cy)), ("r", jnum(*r))]),
            Ent::Arc { cx, cy, r, a0, a1 } => obj(vec![
                ("type", jstr("arc")),
                ("cx", jnum(*cx)),
                ("cy", jnum(*cy)),
                ("r", jnum(*r)),
                ("a0", jnum(*a0)),
                ("a1", jnum(*a1)),
            ]),
            Ent::Poly { closed, pts } => obj(vec![
                ("type", jstr("poly")),
                ("closed", J::Bool(*closed)),
                ("pts", J::Array(pts.iter().map(|p| obj(vec![("x", jnum(p[0])), ("y", jnum(p[1]))])).collect())),
            ]),
            Ent::Hatch { solid, loops } => obj(vec![
                ("type", jstr("hatch")),
                ("solid", J::Bool(*solid)),
                ("loops", J::Array(loops.iter().map(|l| J::Array(l.iter().map(|x| jnum(*x)).collect())).collect())),
            ]),
            Ent::Text { x, y, h, s, rot } => {
                obj(vec![("type", jstr("text")), ("x", jnum(*x)), ("y", jnum(*y)), ("h", jnum(*h)), ("s", jstr(s)), ("rot", jnum(*rot))])
            }
        }
    }
}

fn read_ent(e: &J) -> Option<Ent> {
    if !e.is_object() {
        return None;
    }
    let ok = |keys: &[&str]| keys.iter().all(|k| fin(e.get(*k)).is_some());
    let num = |k: &str| fin(e.get(k)).unwrap_or(0.0);
    match e.get("type").and_then(J::as_str) {
        Some("line") => ok(&["x1", "y1", "x2", "y2"]).then(|| Ent::Line { x1: num("x1"), y1: num("y1"), x2: num("x2"), y2: num("y2") }),
        Some("circle") => {
            let r = num("r");
            (ok(&["cx", "cy", "r"]) && r > 0.0).then(|| Ent::Circle { cx: num("cx"), cy: num("cy"), r })
        }
        Some("arc") => {
            let r = num("r");
            (ok(&["cx", "cy", "r", "a0", "a1"]) && r > 0.0).then(|| Ent::Arc {
                cx: num("cx"),
                cy: num("cy"),
                r,
                a0: num("a0"),
                a1: num("a1"),
            })
        }
        Some("poly") => {
            let pts = e.get("pts").and_then(J::as_array)?;
            if pts.len() < 2 || pts.len() > LIMIT_POINTS {
                return None;
            }
            let mut out: Vec<[f64; 2]> = Vec::new();
            for p in pts {
                if !p.is_object() {
                    return None;
                }
                let (x, y) = (fin(p.get("x"))?, fin(p.get("y"))?);
                out.push([x, y]);
            }
            Some(Ent::Poly { closed: e.get("closed").and_then(J::as_bool) == Some(true), pts: out })
        }
        Some("hatch") => {
            let loops = e.get("loops").and_then(J::as_array)?;
            if loops.len() > 20 {
                return None;
            }
            let mut out: Vec<Vec<f64>> = Vec::new();
            for l in loops {
                let arr = l.as_array()?;
                if arr.len() < 6 || arr.len() > LIMIT_POINTS * 2 || arr.len() % 2 != 0 {
                    return None;
                }
                let mut nums: Vec<f64> = Vec::new();
                for x in arr {
                    nums.push(fin(Some(x))?);
                }
                out.push(nums);
            }
            Some(Ent::Hatch { solid: e.get("solid").and_then(J::as_bool) != Some(false), loops: out })
        }
        Some("text") => {
            let h = num("h");
            if !ok(&["x", "y", "h"]) || !(h > 0.0) {
                return None;
            }
            let s = e.get("s").and_then(J::as_str)?;
            let rot = fin(e.get("rot")).unwrap_or(0.0);
            Some(Ent::Text { x: num("x"), y: num("y"), h, s: clean(s, 12), rot })
        }
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub name_key: Option<String>,
}
impl Category {
    fn json(&self) -> J {
        obj(vec![
            ("id", jstr(&self.id)),
            ("name", jstr(&self.name)),
            (
                "nameKey",
                match &self.name_key {
                    Some(k) => jstr(k),
                    None => J::Null,
                },
            ),
        ])
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    pub key: String,
    pub category: String,
    pub name: String,
    pub name_key: Option<String>,
    pub abbr: String,
    pub kind: String,
    pub wall: bool,
    pub ents: Vec<Ent>,
    pub load: Option<f64>,
}
impl Symbol {
    fn json(&self) -> J {
        let mut m = Map::new();
        m.insert("key".into(), jstr(&self.key));
        m.insert("category".into(), jstr(&self.category));
        m.insert("name".into(), jstr(&self.name));
        m.insert(
            "nameKey".into(),
            match &self.name_key {
                Some(k) => jstr(k),
                None => J::Null,
            },
        );
        m.insert("abbr".into(), jstr(&self.abbr));
        m.insert("kind".into(), jstr(&self.kind));
        if self.wall {
            m.insert("wall".into(), J::Bool(true));
        }
        m.insert("ents".into(), J::Array(self.ents.iter().map(Ent::json).collect()));
        if let Some(l) = self.load {
            m.insert("load".into(), jnum(l));
        }
        J::Object(m)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SymbolSet {
    pub id: String,
    pub version: f64,
    pub name: String,
    pub name_key: Option<String>,
    pub license: String,
    pub source: String,
    pub scale: String,
    pub categories: Vec<Category>,
    pub symbols: Vec<Symbol>,
}
impl SymbolSet {
    pub fn json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), jstr(&self.id));
        m.insert("version".into(), jnum(self.version));
        m.insert("name".into(), jstr(&self.name));
        m.insert(
            "nameKey".into(),
            match &self.name_key {
                Some(k) => jstr(k),
                None => J::Null,
            },
        );
        m.insert("license".into(), jstr(&self.license));
        m.insert("source".into(), jstr(&self.source));
        m.insert("scale".into(), jstr(&self.scale));
        m.insert("categories".into(), J::Array(self.categories.iter().map(Category::json).collect()));
        m.insert("symbols".into(), J::Array(self.symbols.iter().map(Symbol::json).collect()));
        J::Object(m)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Problem {
    pub code: String,
    pub severity: String,
    pub text: String,
    pub set: Option<String>,
    pub key: Option<String>,
}
impl Problem {
    fn new(code: &str, text: String) -> Problem {
        Problem { code: code.to_string(), severity: "warning".into(), text, set: None, key: None }
    }
    pub fn json(&self) -> J {
        let mut m = Map::new();
        m.insert("code".into(), jstr(&self.code));
        m.insert("severity".into(), jstr(&self.severity));
        m.insert("text".into(), jstr(&self.text));
        if let Some(s) = &self.set {
            m.insert("set".into(), jstr(s));
        }
        if let Some(k) = &self.key {
            m.insert("key".into(), jstr(k));
        }
        J::Object(m)
    }
}

/// `readSet(obj)`: an untrusted set → a clean one (None when it has no id or no usable symbols) and its problems.
pub fn read_set(obj: &J) -> (Option<SymbolSet>, Vec<Problem>) {
    let mut problems: Vec<Problem> = Vec::new();
    if !obj.is_object() || !valid_id_re(&sval(obj.get("id"))) {
        problems.push(Problem::new(
            "symbols.set.id",
            "A symbol set needs an id of lower case letters, digits and dots."
                .replace(" and dots", " dots and dashes")
                .replace("letters, digits dots", "letters, digits, dots"),
        ));
        // exact JS text
        if let Some(p) = problems.last_mut() {
            p.text = "A symbol set needs an id of lower case letters, digits, dots and dashes.".into();
        }
        return (None, problems);
    }
    let id = sval(obj.get("id"));
    let version = match obj.get("version") {
        Some(J::Number(n)) => n.as_f64().filter(|x| x.is_finite()).unwrap_or(1.0),
        _ => 1.0,
    };
    let name_raw = clean_opt(obj.get("name"), LIMIT_TEXT);
    let nk = clean_opt(obj.get("nameKey"), 80);
    let mut set = SymbolSet {
        id: id.clone(),
        version,
        name: if name_raw.is_empty() { id.clone() } else { name_raw },
        name_key: if nk.is_empty() { None } else { Some(nk) },
        license: clean_opt(obj.get("license"), 40),
        source: clean_opt(obj.get("source"), 400),
        scale: "paper".into(),
        categories: Vec::new(),
        symbols: Vec::new(),
    };
    let mut seen_cat: HashSet<String> = HashSet::new();
    if let Some(cats) = obj.get("categories").and_then(J::as_array) {
        for c in cats.iter().take(40) {
            let cid = sval(c.get("id"));
            if !c.is_object() || !valid_id_re(&cid) || seen_cat.contains(&cid) {
                let mut p = Problem::new("symbols.cat.bad", format!("Set {id}: a category was dropped (missing or repeated id)."));
                p.set = Some(id.clone());
                problems.push(p);
                continue;
            }
            seen_cat.insert(cid.clone());
            let cn = clean_opt(c.get("name"), LIMIT_TEXT);
            let cnk = clean_opt(c.get("nameKey"), 80);
            set.categories.push(Category {
                id: cid.clone(),
                name: if cn.is_empty() { cid } else { cn },
                name_key: if cnk.is_empty() { None } else { Some(cnk) },
            });
        }
    }
    let list = obj.get("symbols").and_then(J::as_array).cloned().unwrap_or_default();
    if list.len() > LIMIT_SYMBOLS {
        let mut p = Problem::new("symbols.set.big", format!("Set {id}: only the first {LIMIT_SYMBOLS} symbols are read."));
        p.set = Some(id.clone());
        problems.push(p);
    }
    let mut seen: HashSet<String> = HashSet::new();
    for s in list.iter().take(LIMIT_SYMBOLS) {
        let key = s_truthy(s.get("key"));
        if !valid_id_re(&key) || seen.contains(&key) {
            let mut p = Problem::new(
                "symbols.sym.key",
                format!("Set {id}: a symbol was dropped (missing or repeated key \"{}\").", clean(&key, 30)),
            );
            p.set = Some(id.clone());
            p.key = Some(key.clone());
            problems.push(p);
            continue;
        }
        let ents: Vec<Ent> =
            s.get("ents").and_then(J::as_array).map(|a| a.iter().take(LIMIT_ENTS).filter_map(read_ent).collect()).unwrap_or_default();
        if ents.is_empty() {
            let mut p = Problem::new("symbols.sym.empty", format!("Set {id}: symbol {key} has no usable drawing and was dropped."));
            p.set = Some(id.clone());
            p.key = Some(key.clone());
            problems.push(p);
            continue;
        }
        let cat_raw = sval(s.get("category"));
        let category = if seen_cat.contains(&cat_raw) { Some(cat_raw.clone()) } else { None };
        if category.is_none() {
            let mut p = Problem::new(
                "symbols.sym.cat",
                format!("Set {id}: symbol {key} names a category the set does not have; it is listed under Other."),
            );
            p.set = Some(id.clone());
            p.key = Some(key.clone());
            problems.push(p);
            if !seen_cat.contains("other") {
                seen_cat.insert("other".into());
                set.categories.push(Category { id: "other".into(), name: "Other".into(), name_key: None });
            }
        }
        seen.insert(key.clone());
        let nm = clean_opt(s.get("name"), LIMIT_TEXT);
        let snk = clean_opt(s.get("nameKey"), 80);
        let kind_raw = sval(s.get("kind"));
        let kind = if matches!(kind_raw.as_str(), "symbol" | "line" | "valve") { kind_raw } else { "symbol".into() };
        let load = match s.get("load") {
            Some(J::Number(n)) => n.as_f64().filter(|x| x.is_finite()),
            _ => None,
        };
        set.symbols.push(Symbol {
            key: key.clone(),
            category: category.unwrap_or_else(|| "other".into()),
            name: if nm.is_empty() { key } else { nm },
            name_key: if snk.is_empty() { None } else { Some(snk) },
            abbr: clean_opt(s.get("abbr"), 12),
            kind,
            wall: s.get("wall").and_then(J::as_bool) == Some(true),
            ents,
            load,
        });
    }
    if set.symbols.is_empty() {
        let mut p = Problem::new("symbols.set.empty", format!("Set {id} has no usable symbols."));
        p.set = Some(id);
        problems.push(p);
        return (None, problems);
    }
    (Some(set), problems)
}

/// `createSymbolSets()`: the registry of sets (register replaces by id, keeping order).
#[derive(Debug, Clone, Default)]
pub struct SymbolSets {
    sets: Vec<SymbolSet>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegisterResult {
    pub ok: bool,
    pub set: Option<SymbolSet>,
    pub problems: Vec<Problem>,
}
impl RegisterResult {
    pub fn json(&self) -> J {
        obj(vec![
            ("ok", J::Bool(self.ok)),
            (
                "set",
                match &self.set {
                    Some(s) => s.json(),
                    None => J::Null,
                },
            ),
            ("problems", J::Array(self.problems.iter().map(Problem::json).collect())),
        ])
    }
}

impl SymbolSets {
    pub fn new() -> SymbolSets {
        SymbolSets { sets: Vec::new() }
    }
    pub fn register(&mut self, obj: &J) -> RegisterResult {
        let (set, problems) = read_set(obj);
        let Some(set) = set else {
            return RegisterResult { ok: false, set: None, problems };
        };
        if !self.has(&set.id) && self.sets.len() >= LIMIT_SETS {
            return RegisterResult {
                ok: false,
                set: None,
                problems: vec![Problem::new("symbols.set.many", "Too many symbol sets.".into())],
            };
        }
        if let Some(slot) = self.sets.iter_mut().find(|s| s.id == set.id) {
            *slot = set.clone();
        } else {
            self.sets.push(set.clone());
        }
        RegisterResult { ok: true, set: Some(set), problems }
    }
    pub fn unregister(&mut self, id: &str) -> bool {
        let before = self.sets.len();
        self.sets.retain(|s| s.id != id);
        self.sets.len() != before
    }
    pub fn has(&self, id: &str) -> bool {
        self.sets.iter().any(|s| s.id == id)
    }
    pub fn get(&self, id: &str) -> Option<&SymbolSet> {
        self.sets.iter().find(|s| s.id == id)
    }
    pub fn list(&self) -> Vec<&SymbolSet> {
        self.sets.iter().collect()
    }
    pub fn find(&self, id: &str, key: &str) -> Option<&Symbol> {
        self.get(id).and_then(|s| s.symbols.iter().find(|x| x.key == key))
    }
    pub fn label(&self, sym: &Symbol, t: Option<&dyn Fn(&str) -> String>) -> String {
        match (t, &sym.name_key) {
            (Some(f), Some(k)) => f(k),
            _ => sym.name.clone(),
        }
    }
    pub fn cat_label(&self, cat: Option<&Category>, t: Option<&dyn Fn(&str) -> String>) -> String {
        match cat {
            None => String::new(),
            Some(c) => match (t, &c.name_key) {
                (Some(f), Some(k)) => f(k),
                _ => c.name.clone(),
            },
        }
    }
    /// `search(query, { set, category, keys, t })`: every word must match the label, name, abbr, key or category.
    pub fn search(
        &self,
        query: &str,
        set: Option<&str>,
        category: Option<&str>,
        keys: Option<&HashSet<String>>,
        t: Option<&dyn Fn(&str) -> String>,
    ) -> Vec<SearchHit> {
        let words: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();
        let mut out: Vec<SearchHit> = Vec::new();
        for st in &self.sets {
            if set.is_some_and(|s| st.id != s) {
                continue;
            }
            for sym in &st.symbols {
                if category.is_some_and(|c| sym.category != c) {
                    continue;
                }
                if let Some(ks) = keys {
                    if !ks.contains(&format!("{}/{}", st.id, sym.key)) {
                        continue;
                    }
                }
                let label = self.label(sym, t);
                let cat = st.categories.iter().find(|c| c.id == sym.category);
                let key_words = sym.key.replace(['.', '_', '-'], " ");
                let hay = fold(&[label.clone(), sym.name.clone(), sym.abbr.clone(), key_words, self.cat_label(cat, t)].join(" "));
                if words.iter().all(|w| hay.contains(w.as_str())) {
                    out.push(SearchHit { set: st.id.clone(), symbol: sym.clone(), category: sym.category.clone(), label });
                }
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub set: String,
    pub symbol: Symbol,
    pub category: String,
    pub label: String,
}
impl SearchHit {
    pub fn json(&self) -> J {
        obj(vec![
            ("set", jstr(&self.set)),
            ("symbol", self.symbol.json()),
            ("category", jstr(&self.category)),
            ("label", jstr(&self.label)),
        ])
    }
}

/// `fold(s)`: accents folded (Latin-1 / common Latin letters; combining marks dropped) and lower-cased.
pub fn fold(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let u = c as u32;
        if (0x0300..=0x036f).contains(&u) {
            continue;
        }
        let base = match u {
            0xc0..=0xc5 | 0xe0..=0xe5 => 'a',
            0xc7 | 0xe7 => 'c',
            0xc8..=0xcb | 0xe8..=0xeb => 'e',
            0xcc..=0xcf | 0xec..=0xef => 'i',
            0xd1 | 0xf1 => 'n',
            0xd2..=0xd5 | 0xf2..=0xf5 => 'o',
            0xd9..=0xdc | 0xf9..=0xfc => 'u',
            0xdd | 0xfd | 0xff => 'y',
            0x152 | 0x153 => 'o',
            _ => c,
        };
        for lc in base.to_lowercase() {
            out.push(lc);
        }
    }
    out
}

/// `setProblems(setId, problems)`: the set's problems in the shared shape (source kind 'import').
pub fn set_problems(set_id: &str, problems: &[Problem]) -> Vec<J> {
    problems
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let id = format!(
                "symbols.sets:{}:{}{}",
                p.code,
                set_id,
                match &p.key {
                    Some(k) => format!(".{k}"),
                    None => format!("#{i}"),
                }
            );
            obj(vec![
                ("code", jstr(&p.code)),
                ("severity", jstr(if p.severity.is_empty() { "warning" } else { &p.severity })),
                ("msg", obj(vec![("key", jstr(&format!("sym.problem.{}", p.code))), ("vars", J::Object(Map::new()))])),
                ("text", jstr(&p.text)),
                ("about", J::Array(vec![obj(vec![("kind", jstr("symbolset")), ("id", jstr(set_id))])])),
                ("source", obj(vec![("kind", jstr("import")), ("name", jstr("symbols.sets"))])),
                ("id", jstr(&id)),
            ])
        })
        .collect()
}

/// `placedProblems(placed, registry)`: placed symbols whose set or symbol is not in the registry.
pub fn placed_problems(placed: &[J], registry: &SymbolSets) -> Vec<J> {
    let mut out: Vec<J> = Vec::new();
    for p in placed {
        let set = sval(p.get("set"));
        let key = sval(p.get("key"));
        if registry.find(&set, &key).is_some() {
            continue;
        }
        let tag_raw = sval(p.get("tag"));
        let tag = if tag_raw.is_empty() { key.clone() } else { tag_raw };
        let guid = sval(p.get("guid"));
        out.push(obj(vec![
            ("code", jstr("symbols.placed.missing")),
            ("severity", jstr("warning")),
            (
                "msg",
                obj(vec![
                    ("key", jstr("sym.problem.symbols.placed.missing")),
                    ("vars", obj(vec![("set", jstr(&set)), ("key", jstr(&key))])),
                ]),
            ),
            (
                "text",
                jstr(&format!(
                    "The symbol \"{}\" of the set \"{}\" is not available here; the plan shows a box in its place.",
                    clean(&key, 40),
                    clean(&set, 40)
                )),
            ),
            ("about", J::Array(vec![obj(vec![("kind", jstr("element")), ("id", jstr(&guid)), ("label", jstr(&clean(&tag, 40)))])])),
            ("source", obj(vec![("kind", jstr("check")), ("name", jstr("symbols.placed"))])),
            ("id", jstr(&format!("symbols.placed:{guid}"))),
        ]));
    }
    out
}

/// `lostWallProblems(placed)`: placed symbols fixed to a wall that is gone.
pub fn lost_wall_problems(placed: &[J]) -> Vec<J> {
    let mut out: Vec<J> = Vec::new();
    for p in placed {
        let lost = match p.get("lostWall") {
            Some(J::Bool(b)) => *b,
            Some(J::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
            Some(J::String(s)) => !s.is_empty(),
            _ => false,
        };
        if !lost {
            continue;
        }
        let key = sval(p.get("key"));
        let tag_raw = sval(p.get("tag"));
        let tag = if tag_raw.is_empty() { key.clone() } else { tag_raw };
        let label = clean(&tag, 40);
        let guid = sval(p.get("guid"));
        out.push(obj(vec![
            ("code", jstr("symbols.placed.nowall")),
            ("severity", jstr("warning")),
            ("msg", obj(vec![("key", jstr("sym.problem.symbols.placed.nowall")), ("vars", obj(vec![("tag", jstr(&label))]))])),
            ("text", jstr(&format!("The symbol \"{label}\" lost its wall: it stays where it was and no longer follows a wall."))),
            ("about", J::Array(vec![obj(vec![("kind", jstr("element")), ("id", jstr(&guid)), ("label", jstr(&label))])])),
            ("source", obj(vec![("kind", jstr("check")), ("name", jstr("symbols.placed"))])),
            ("id", jstr(&format!("symbols.nowall:{guid}"))),
        ]));
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}
impl Bounds {
    pub fn json(&self) -> J {
        obj(vec![("x0", jnum(self.x0)), ("y0", jnum(self.y0)), ("x1", jnum(self.x1)), ("y1", jnum(self.y1))])
    }
}

/// `symbolBounds(sym)`: the outline's box in paper mm.
pub fn symbol_bounds(sym: &Symbol) -> Bounds {
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    let mut g = |x: f64, y: f64, r: f64| {
        if x - r < x0 {
            x0 = x - r;
        }
        if y - r < y0 {
            y0 = y - r;
        }
        if x + r > x1 {
            x1 = x + r;
        }
        if y + r > y1 {
            y1 = y + r;
        }
    };
    for e in &sym.ents {
        match e {
            Ent::Line { x1: a, y1: b, x2: c, y2: d } => {
                g(*a, *b, 0.0);
                g(*c, *d, 0.0);
            }
            Ent::Circle { cx, cy, r } | Ent::Arc { cx, cy, r, .. } => g(*cx, *cy, *r),
            Ent::Poly { pts, .. } => {
                for p in pts {
                    g(p[0], p[1], 0.0);
                }
            }
            Ent::Hatch { loops, .. } => {
                for l in loops {
                    let mut i = 0usize;
                    while i + 1 < l.len() {
                        g(l[i], l[i + 1], 0.0);
                        i += 2;
                    }
                }
            }
            Ent::Text { x, y, h, s, .. } => {
                let len = s.chars().count().max(1) as f64;
                g(*x, *y, h * len * 0.3);
            }
        }
    }
    if x0.is_finite() { Bounds { x0, y0, x1, y1 } } else { Bounds { x0: -1.0, y0: -1.0, x1: 1.0, y1: 1.0 } }
}

/// `symbolPlan(sym, at, angle, scale)`: the symbol in the plan (plan mm): +y turned along `angle`, scaled, at `at`.
pub fn symbol_plan(sym: &Symbol, at: [f64; 2], angle: f64, scale: f64) -> J {
    let fx = angle.cos();
    let fy = angle.sin();
    let rx = fy;
    let ry = -fx;
    let p = |x: f64, y: f64| [at[0] + (x * rx + y * fx) * scale, at[1] + (x * ry + y * fy) * scale];
    let rot = ry.atan2(rx);
    let mut lines: Vec<[f64; 4]> = Vec::new();
    let mut arcs: Vec<J> = Vec::new();
    let mut thin: Vec<[f64; 4]> = Vec::new();
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    let mut grow = |q: [f64; 2], r: f64| {
        x0 = x0.min(q[0] - r);
        y0 = y0.min(q[1] - r);
        x1 = x1.max(q[0] + r);
        y1 = y1.max(q[1] + r);
    };
    let seg = |list: &mut Vec<[f64; 4]>, a: [f64; 2], b: [f64; 2], grow: &mut dyn FnMut([f64; 2], f64)| {
        list.push([a[0], a[1], b[0], b[1]]);
        grow(a, 0.0);
        grow(b, 0.0);
    };
    for e in &sym.ents {
        match e {
            Ent::Line { x1: a, y1: b, x2: c, y2: d } => seg(&mut lines, p(*a, *b), p(*c, *d), &mut grow),
            Ent::Circle { cx, cy, r } => {
                let c = p(*cx, *cy);
                arcs.push(obj(vec![
                    ("c", J::Array(vec![jnum(c[0]), jnum(c[1])])),
                    ("r", jnum(r * scale)),
                    ("a0", jnum(0.0)),
                    ("a1", jnum(std::f64::consts::PI * 2.0)),
                ]));
                grow(c, r * scale);
            }
            Ent::Arc { cx, cy, r, a0, a1 } => {
                let c = p(*cx, *cy);
                let mirror = rx * fy - ry * fx < 0.0;
                let na0 = if mirror { rot - a1 } else { rot + a0 };
                let na1 = if mirror { rot - a0 } else { rot + a1 };
                arcs.push(obj(vec![
                    ("c", J::Array(vec![jnum(c[0]), jnum(c[1])])),
                    ("r", jnum(r * scale)),
                    ("a0", jnum(na0)),
                    ("a1", jnum(na1)),
                ]));
                grow(c, r * scale);
            }
            Ent::Poly { closed, pts } => {
                let mapped: Vec<[f64; 2]> = pts.iter().map(|q| p(q[0], q[1])).collect();
                for i in 0..mapped.len().saturating_sub(1) {
                    seg(&mut lines, mapped[i], mapped[i + 1], &mut grow);
                }
                if *closed && mapped.len() > 2 {
                    if let (Some(last), Some(first)) = (mapped.last(), mapped.first()) {
                        seg(&mut lines, *last, *first, &mut grow);
                    }
                }
            }
            Ent::Hatch { loops, .. } => {
                for l in loops {
                    let mut pts: Vec<[f64; 2]> = Vec::new();
                    let mut i = 0usize;
                    while i + 1 < l.len() {
                        pts.push(p(l[i], l[i + 1]));
                        i += 2;
                    }
                    for i in 0..pts.len() {
                        let a = pts[i];
                        let b = pts[(i + 1) % pts.len()];
                        seg(&mut thin, a, b, &mut grow);
                    }
                }
            }
            Ent::Text { .. } => {}
        }
    }
    if !x0.is_finite() {
        return J::Null;
    }
    let pad = scale * 0.8;
    let poly = vec![[x0 - pad, y0 - pad], [x1 + pad, y0 - pad], [x1 + pad, y1 + pad], [x0 - pad, y1 + pad]];
    let text = sym.ents.iter().find_map(|e| match e {
        Ent::Text { s, .. } if !s.is_empty() => Some(s.clone()),
        _ => None,
    });
    obj(vec![
        ("lines", J::Array(lines.iter().map(|l| J::Array(l.iter().map(|x| jnum(*x)).collect())).collect())),
        ("arcs", J::Array(arcs)),
        ("thin", J::Array(thin.iter().map(|l| J::Array(l.iter().map(|x| jnum(*x)).collect())).collect())),
        ("poly", J::Array(poly.iter().map(|q| J::Array(vec![jnum(q[0]), jnum(q[1])])).collect())),
        (
            "text",
            match text {
                Some(t) => jstr(&t),
                None => J::Null,
            },
        ),
    ])
}

fn f2(n: f64) -> f64 {
    js::round(n * 100.0) / 100.0
}
fn esc(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// `symbolSvg(sym, { size, pad })`: the picture (only numbers in the markup; text escaped).
pub fn symbol_svg(sym: &Symbol, size: f64, pad: f64) -> String {
    let b = symbol_bounds(sym);
    let w = (b.x1 - b.x0).max(0.5);
    let h = (b.y1 - b.y0).max(0.5);
    let k = (size - pad * 2.0) / w.max(h);
    let ox = (size - w * k) / 2.0 - b.x0 * k;
    let oy = (size + h * k) / 2.0 + b.y0 * k;
    let x_of = |x: f64| f2(ox + x * k);
    let y_of = |y: f64| f2(oy - y * k);
    let sw = f2((0.1 * k).clamp(0.9, 1.6));
    let mut parts: Vec<String> = Vec::new();
    for e in &sym.ents {
        match e {
            Ent::Line { x1, y1, x2, y2 } => parts.push(format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                num_str(x_of(*x1)),
                num_str(y_of(*y1)),
                num_str(x_of(*x2)),
                num_str(y_of(*y2))
            )),
            Ent::Circle { cx, cy, r } => parts.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"/>",
                num_str(x_of(*cx)),
                num_str(y_of(*cy)),
                num_str(f2(r * k))
            )),
            Ent::Arc { cx, cy, r, a0, a1 } => {
                let mut a1v = *a1;
                while a1v < *a0 {
                    a1v += std::f64::consts::PI * 2.0;
                }
                let sweep = a1v - a0;
                let big = if sweep > std::f64::consts::PI { 1 } else { 0 };
                parts.push(format!(
                    "<path d=\"M{} {}A{} {} 0 {} 0 {} {}\"/>",
                    num_str(x_of(cx + r * a0.cos())),
                    num_str(y_of(cy + r * a0.sin())),
                    num_str(f2(r * k)),
                    num_str(f2(r * k)),
                    big,
                    num_str(x_of(cx + r * a1v.cos())),
                    num_str(y_of(cy + r * a1v.sin()))
                ));
            }
            Ent::Poly { closed, pts } => {
                let pts_s = pts
                    .iter()
                    .map(|p| format!("{},{}", num_str(x_of(p[0])), num_str(y_of(p[1]))))
                    .collect::<Vec<_>>()
                    .join(" ");
                parts.push(format!("<{} points=\"{}\"/>", if *closed { "polygon" } else { "polyline" }, pts_s));
            }
            Ent::Hatch { loops, .. } => {
                for l in loops {
                    let mut pts: Vec<String> = Vec::new();
                    let mut i = 0usize;
                    while i + 1 < l.len() {
                        pts.push(format!("{},{}", num_str(x_of(l[i])), num_str(y_of(l[i + 1]))));
                        i += 2;
                    }
                    parts.push(format!("<polygon points=\"{}\" fill=\"currentColor\"/>", pts.join(" ")));
                }
            }
            Ent::Text { x, y, h, s, .. } => parts.push(format!(
                "<text x=\"{}\" y=\"{}\" font-size=\"{}\" text-anchor=\"middle\" dominant-baseline=\"central\" fill=\"currentColor\" stroke=\"none\" font-family=\"sans-serif\">{}</text>",
                num_str(x_of(*x)),
                num_str(y_of(*y)),
                num_str(f2(h * k)),
                esc(s)
            )),
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {s} {s}\" width=\"{s}\" height=\"{s}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\" focusable=\"false\">{}</svg>",
        num_str(sw),
        parts.join(""),
        s = num_str(size)
    )
}

/// Favourites kept per browser: load from the stored JSON text, toggle and save text (storage itself is the UI's).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Favourites {
    set: Vec<String>,
}
impl Favourites {
    pub fn load(text: Option<&str>) -> Favourites {
        let mut set: Vec<String> = Vec::new();
        if let Some(t) = text {
            if let Ok(J::Array(a)) = serde_json::from_str::<J>(t) {
                for x in a {
                    if let J::String(s) = x {
                        if s.chars().count() < 120 && set.len() < 500 && !set.contains(&s) {
                            set.push(s);
                        }
                    }
                }
            }
        }
        Favourites { set }
    }
    fn id(set: &str, key: &str) -> String {
        format!("{set}/{key}")
    }
    pub fn has(&self, set: &str, key: &str) -> bool {
        self.set.contains(&Self::id(set, key))
    }
    pub fn toggle(&mut self, set: &str, key: &str) -> bool {
        let id = Self::id(set, key);
        if let Some(i) = self.set.iter().position(|x| *x == id) {
            self.set.remove(i);
        } else {
            self.set.push(id);
        }
        self.has(set, key)
    }
    pub fn list(&self) -> Vec<String> {
        self.set.clone()
    }
    pub fn clear(&mut self) {
        self.set.clear();
    }
    pub fn save_text(&self) -> String {
        let mut m: HashMap<usize, &str> = HashMap::new();
        let _ = &mut m;
        J::Array(self.set.iter().map(|s| jstr(s)).collect()).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }

    fn set_json() -> J {
        j(r##"{"id":"elec-th","version":2,"name":"Electrical (test)","license":"Apache-2.0","source":"drawn for the test","scale":"paper",
            "categories":[{"id":"power","name":"Power"},{"id":"light","name":"Lighting","nameKey":"sym.light"},{"id":"power","name":"Dup"},{"id":"BAD","name":"bad"}],
            "symbols":[
              {"key":"socket","category":"power","name":"Socket outlet","abbr":"SO","kind":"symbol","wall":true,
               "ents":[{"type":"line","x1":-2,"y1":0,"x2":2,"y2":0},{"type":"circle","cx":0,"cy":1.5,"r":1.2},{"type":"arc","cx":-1,"cy":2,"r":2,"a0":0.5,"a1":2.5},
                 {"type":"poly","pts":[{"x":-1,"y":-1},{"x":1,"y":-1},{"x":0,"y":1}],"closed":true},{"type":"hatch","solid":true,"loops":[[0,0,2,0,2,2]]},
                 {"type":"text","x":0,"y":0.5,"h":2.5,"s":"S<&\"","rot":0.5},{"type":"line","x1":"bad","y1":0,"x2":1,"y2":1},{"type":"circle","cx":0,"cy":0,"r":0},null]},
              {"key":"switch","category":"light","name":"Switch","kind":"valve","load":12.5,"ents":[{"type":"line","x1":0,"y1":0,"x2":0,"y2":3}]},
              {"key":"nosuchcat","category":"other-missing","name":"Other cat","ents":[{"type":"line","x1":0,"y1":0,"x2":1,"y2":1}]},
              {"key":"socket","category":"power","name":"Dup key","ents":[{"type":"line","x1":0,"y1":0,"x2":1,"y2":1}]},
              {"key":"empty","category":"power","name":"No ents","ents":[]},
              {"key":"BAD KEY","category":"power","name":"Bad key","ents":[{"type":"line","x1":0,"y1":0,"x2":1,"y2":1}]},
              {"key":"nameless","category":"power","name":"","nameKey":"sym.x","abbr":"NM","kind":"weird","ents":[{"type":"text","x":0,"y":0,"h":2,"s":"A very long label that is cut to twelve"},{"type":"poly","pts":[{"x":0,"y":0},{"x":1,"y":0},{"x":1,"y":1}]}]}
            ]}"##)
    }

    fn read_out(input: &J) -> J {
        let (set, problems) = read_set(input);
        obj(vec![
            (
                "set",
                match set {
                    Some(s) => s.json(),
                    None => J::Null,
                },
            ),
            ("problems", J::Array(problems.iter().map(Problem::json).collect())),
        ])
    }

    #[test]
    fn symbol_sets_read_check_search_plan_and_svg_match_the_js_oracle() {
        let o = j(include_str!("arch_symbol_sets_oracle.json"));
        assert_eq!(
            json!({"sets": LIMIT_SETS, "symbols": LIMIT_SYMBOLS, "ents": LIMIT_ENTS, "points": LIMIT_POINTS, "text": LIMIT_TEXT, "coord": jnum(LIMIT_COORD)}),
            o["limits"]
        );
        let setj = set_json();
        let ro = read_out(&setj);
        assert_eq!(ro, o["readSet"]);
        let badj = json!([read_out(&J::Null), read_out(&json!({"id": "BAD"})), read_out(&json!({"id": "noid", "symbols": []}))]);
        assert_eq!(badj, o["readBad"]);
        let big = json!({
            "id": "big",
            "symbols": (0..405).map(|i| json!({"key": format!("s{i}"), "category": "c", "name": format!("n{i}"), "ents": [{"type": "line", "x1": 0, "y1": 0, "x2": 1, "y2": 1}]})).collect::<Vec<_>>(),
            "categories": [{"id": "c", "name": "C"}]
        });
        let (bset, bprob) = read_set(&big);
        assert_eq!(bprob.len(), 1);
        assert_eq!(bprob[0].json(), o["readBig"]["first"]);
        assert_eq!(bset.map(|s| s.symbols.len()), Some(400));

        let (set, problems) = read_set(&setj);
        let set = set.expect("set");
        let mut reg = SymbolSets::new();
        let r1 = reg.register(&setj).json();
        let r2 = reg.register(&setj).json();
        assert_eq!(J::Array(vec![r1, r2]), o["register"]);
        assert_eq!(J::Array(reg.list().iter().map(|s| jstr(&s.id)).collect()), o["list"]);
        assert_eq!(json!([reg.has("elec-th"), reg.has("nope")]), o["has"]);
        assert_eq!(jstr(reg.get("elec-th").map(|s| s.name.as_str()).unwrap_or("")), o["get"]);
        assert_eq!(
            json!([
                match reg.find("elec-th", "socket") {
                    Some(s) => jstr(&s.key),
                    None => J::Null,
                },
                match reg.find("elec-th", "zzz") {
                    Some(s) => jstr(&s.key),
                    None => J::Null,
                }
            ]),
            o["find"]
        );
        let search_json =
            |hits: Vec<SearchHit>| -> J { J::Array(hits.iter().map(|h| json!([h.set, h.symbol.key, h.category, h.label])).collect()) };
        assert_eq!(search_json(reg.search("sock", None, None, None, None)), o["search"]);
        assert_eq!(search_json(reg.search("éléc", None, None, None, None)), o["searchAcc"]);
        let keys: HashSet<String> = ["elec-th/socket".to_string()].into_iter().collect();
        let s2: Vec<J> =
            reg.search("sock so", Some("elec-th"), Some("power"), Some(&keys), None).iter().map(|h| jstr(&h.symbol.key)).collect();
        assert_eq!(J::Array(s2), o["search2"]);
        let tr = |k: &str| format!("TR:{k}");
        let st: Vec<J> = reg.search("nameless", None, None, None, Some(&tr)).iter().map(|h| json!([h.symbol.key, h.label])).collect();
        assert_eq!(J::Array(st), o["searchT"]);
        let sct: Vec<J> = reg.search("lighting", None, None, None, Some(&tr)).iter().map(|h| json!([h.symbol.key, h.label])).collect();
        assert_eq!(J::Array(sct), o["searchCatT"]);
        assert_eq!(J::Bool(reg.unregister("elec-th")), o["unreg"]);
        assert_eq!(J::Array(reg.list().iter().map(|s| jstr(&s.id)).collect()), o["listAfter"]);

        let sp: Vec<J> = set_problems("elec-th", &problems[..2.min(problems.len())]);
        assert_eq!(J::Array(sp), o["setProblems"]);
        let placed = json!([{"set": "elec-th", "key": "socket", "guid": "g1", "tag": "T1"}, {"set": "nope", "key": "x<", "guid": "g2"}]);
        assert_eq!(J::Array(placed_problems(placed.as_array().map(Vec::as_slice).unwrap_or(&[]), &SymbolSets::new())), o["placedProblems"]);
        let lost = json!([{"key": "socket", "guid": "g3", "tag": "T2", "lostWall": true}, {"key": "x", "guid": "g4"}]);
        assert_eq!(J::Array(lost_wall_problems(lost.as_array().map(Vec::as_slice).unwrap_or(&[]))), o["lostWall"]);

        let sym = set.symbols[0].clone();
        assert_eq!(symbol_bounds(&sym).json(), o["bounds"]);
        assert_eq!(symbol_plan(&sym, [10.0, 20.0], 0.5, 2.0), o["plan"]);
        assert_eq!(J::Null, o["planNull"]);
        let sym2 = set.symbols[1].clone();
        assert_eq!(symbol_plan(&sym2, [0.0, 0.0], std::f64::consts::FRAC_PI_2, 1.0), o["plan2"]);
        assert_eq!(symbol_svg(&sym, 56.0, 2.0), o["svg"].as_str().unwrap_or(""));
        assert_eq!(symbol_svg(&sym2, 56.0, 2.0), o["svg2"].as_str().unwrap_or(""));

        let mut fav = Favourites::load(None);
        assert!(!fav.has("a", "b"));
        assert!(fav.toggle("a", "b"));
        assert_eq!(fav.save_text(), r#"["a/b"]"#);
        assert!(!fav.toggle("a", "b"));
        assert_eq!(fav.save_text(), "[]");
        let mut fav2 = Favourites::load(Some(r#"["a/b","x/y"]"#));
        assert!(fav2.has("a", "b") && fav2.has("x", "y"));
        assert_eq!(fav2.list().len(), 2);
        fav2.clear();
        assert!(fav2.list().is_empty());
    }
}
