//! query.js (MW.365) — Query: one typed line about the model, answered as a table. Our own small language,
//! written from scratch; no database engine, no dependency. No DOM (the JavaScript 0.14.0 `app/query.js`).
//!
//!   select <columns> from <kind> [join <kind> on host|contains|level|type|room] [where <conditions>]
//!          [group by <columns>] [order by <column> [desc]] [limit n]
//!
//! `parse(text)` → result `{ ok, ast }` or `{ ok: false, error: { code, line, column, word, expected, candidates? } }`;
//! `describe(error)` → one English sentence; `run(text, ctx, opts)` → `{ ok, columns, rows, keys, total, truncated, ms,
//! grouped }` over the property index (`props::Index`); `completions`, `result_csv`, `clean_reports`, `reports_json`,
//! `KINDS`, `FIELD_WORDS`, `kind_of`, `MAX_ROWS`.
//!
//! Lengths, areas and volumes of quantities are given in metres, m² and m³ (file units converted by `ctx.unit_mm`);
//! every other property is as stored. `ms` is 0 here (no clock in the engine; the JS reads `performance.now`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use cc_io_ifc::model::id_key;
use serde_json::{Map, Value as J};

use crate::js::{self, PV, num_str, str_num};
use crate::props::{Field, Index, Vals};
use crate::unit_table;

pub const MAX_ROWS: f64 = 100000.0;

pub const KINDS: [&str; 24] = [
    "wall",
    "door",
    "window",
    "slab",
    "floor",
    "column",
    "beam",
    "roof",
    "stair",
    "railing",
    "covering",
    "ceiling",
    "member",
    "plate",
    "footing",
    "pile",
    "ramp",
    "curtainwall",
    "furniture",
    "opening",
    "proxy",
    "pipe",
    "duct",
    "element",
];

const KIND_PREFIXES: [(&str, &[&str]); 24] = [
    ("wall", &["ifcwall"]),
    ("door", &["ifcdoor"]),
    ("window", &["ifcwindow"]),
    ("slab", &["ifcslab"]),
    ("floor", &["ifcslab"]),
    ("column", &["ifccolumn"]),
    ("beam", &["ifcbeam"]),
    ("roof", &["ifcroof"]),
    ("stair", &["ifcstair"]),
    ("railing", &["ifcrailing"]),
    ("covering", &["ifccovering"]),
    ("ceiling", &["ifccovering"]),
    ("member", &["ifcmember"]),
    ("plate", &["ifcplate"]),
    ("footing", &["ifcfooting"]),
    ("pile", &["ifcpile"]),
    ("ramp", &["ifcramp"]),
    ("curtainwall", &["ifccurtainwall"]),
    ("furniture", &["ifcfurnishingelement", "ifcfurniture"]),
    ("opening", &["ifcopeningelement"]),
    ("proxy", &["ifcbuildingelementproxy"]),
    ("pipe", &["ifcpipesegment", "ifcpipefitting"]),
    ("duct", &["ifcductsegment", "ifcductfitting"]),
    ("element", &[""]),
];

const IRREGULAR: [(&str, &str); 7] = [
    ("stairs", "stair"),
    ("roofs", "roof"),
    ("ceilings", "ceiling"),
    ("coverings", "covering"),
    ("furnishings", "furniture"),
    ("proxies", "proxy"),
    ("opening", "opening"),
];

const BUILTIN: [(&str, &str); 12] = [
    ("name", "name"),
    ("type", "type"),
    ("level", "storey"),
    ("storey", "storey"),
    ("material", "material"),
    ("class", "cls"),
    ("tag", "tag"),
    ("id", "guid"),
    ("guid", "guid"),
    ("longname", "longname"),
    ("objecttype", "objtype"),
    ("predefined", "predefined"),
];

const QUANT: [(&str, &[&str]); 9] = [
    ("length", &["Length", "NetLength", "GrossLength"]),
    ("width", &["Width", "OverallWidth", "NominalWidth"]),
    ("height", &["Height", "OverallHeight", "NominalHeight"]),
    ("depth", &["Depth"]),
    ("thickness", &["Thickness", "Width"]),
    ("perimeter", &["Perimeter", "GrossPerimeter"]),
    ("area", &["NetSideArea", "NetArea", "NetFloorArea", "GrossSideArea", "GrossArea", "GrossFloorArea", "Area"]),
    ("volume", &["NetVolume", "GrossVolume", "Volume"]),
    ("weight", &["NetWeight", "GrossWeight", "Weight", "Mass"]),
];

pub const FIELD_WORDS: [&str; 21] = [
    "name",
    "type",
    "level",
    "storey",
    "material",
    "class",
    "tag",
    "id",
    "guid",
    "longname",
    "objecttype",
    "predefined",
    "length",
    "width",
    "height",
    "depth",
    "thickness",
    "perimeter",
    "area",
    "volume",
    "weight",
];

const AGGS: [&str; 5] = ["count", "sum", "avg", "min", "max"];
const JOINS: [&str; 5] = ["host", "contains", "level", "type", "room"];
const CLAUSES: [&str; 7] = ["select", "from", "join", "where", "group", "order", "limit"];

#[derive(Debug, Clone, PartialEq)]
pub struct Kind {
    pub word: String,
    pub prefixes: Vec<String>,
    pub exact: bool,
}

/// A kind word → `{ word, prefixes, exact }`; IFC class names (`IfcWall`, `ifcwallstandardcase`) are kinds as they are.
pub fn kind_of(word: &str) -> Option<Kind> {
    let w = word.to_lowercase();
    if w.starts_with("ifc") && w.len() > 3 && w[3..].chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) {
        return Some(Kind { word: w.clone(), prefixes: vec![w], exact: true });
    }
    let mut s = IRREGULAR.iter().find(|(k, _)| *k == w.as_str()).map(|(_, v)| (*v).to_string()).unwrap_or_else(|| w.clone());
    if !KIND_PREFIXES.iter().any(|(k, _)| *k == s) {
        if s.ends_with("ies") {
            s = format!("{}y", &s[..s.len() - 3]);
        } else if s.ends_with("es") {
            let t = &s[..s.len() - 2];
            if KIND_PREFIXES.iter().any(|(k, _)| *k == t) {
                s = t.to_string();
            }
        } else if s.ends_with('s') {
            s = s[..s.len() - 1].to_string();
        }
    }
    KIND_PREFIXES.iter().find(|(k, _)| *k == s).map(|(k, p)| Kind {
        word: (*k).to_string(),
        prefixes: p.iter().map(|x| (*x).to_string()).collect(),
        exact: false,
    })
}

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
fn round9(v: f64) -> f64 {
    js::round(v * 1e9) / 1e9
}
fn dim_of_word(w: &str) -> &'static str {
    let l = w.to_lowercase();
    if l.contains("area") {
        "area"
    } else if l.contains("volume") {
        "volume"
    } else if l.contains("weight") || l.contains("mass") {
        ""
    } else if ["length", "width", "height", "depth", "thickness", "perimeter"].iter().any(|k| l.contains(k)) {
        "length"
    } else {
        ""
    }
}
fn is_qto(group: &str) -> bool {
    group.to_lowercase().starts_with("qto_")
}

// ---------------------------------------------------------------------------------------------- errors
#[derive(Debug, Clone, PartialEq)]
pub struct QueryError {
    pub code: String,
    pub line: usize,
    pub column: usize,
    pub word: String,
    pub expected: Vec<String>,
    pub candidates: Option<Vec<String>>,
}

impl QueryError {
    fn simple(code: &str, line: usize, column: usize, word: &str, expected: &[&str]) -> QueryError {
        QueryError {
            code: code.to_string(),
            line,
            column,
            word: word.to_string(),
            expected: expected.iter().map(|s| s.to_string()).collect(),
            candidates: None,
        }
    }
    fn at(code: &str, tok: &Tok, expected: &[&str]) -> QueryError {
        QueryError::simple(code, tok.line, tok.col, &tok.text, expected)
    }
    pub fn json(&self) -> J {
        let mut m = Map::new();
        m.insert("code".into(), jstr(&self.code));
        m.insert("line".into(), jnum(self.line as f64));
        m.insert("column".into(), jnum(self.column as f64));
        m.insert("word".into(), jstr(&self.word));
        m.insert("expected".into(), J::Array(self.expected.iter().map(|s| jstr(s)).collect()));
        if let Some(c) = &self.candidates {
            m.insert("candidates".into(), J::Array(c.iter().map(|s| jstr(s)).collect()));
        }
        J::Object(m)
    }
}

// ---------------------------------------------------------------------------------------------- tokens
#[derive(Debug, Clone)]
struct Tok {
    t: &'static str,
    text: String,
    low: Option<String>,
    value: Option<f64>,
    raw: Option<String>,
    line: usize,
    col: usize,
}

impl Tok {
    fn json(&self) -> J {
        let mut m = Map::new();
        m.insert("t".into(), jstr(self.t));
        m.insert("text".into(), jstr(&self.text));
        match self.t {
            "str" => {
                m.insert("raw".into(), jstr(self.raw.as_deref().unwrap_or("")));
            }
            "num" => {
                m.insert("value".into(), jnum(self.value.unwrap_or(f64::NAN)));
            }
            "word" => {
                m.insert("low".into(), jstr(self.low.as_deref().unwrap_or("")));
            }
            _ => {}
        }
        m.insert("line".into(), jnum(self.line as f64));
        m.insert("col".into(), jnum(self.col as f64));
        J::Object(m)
    }
    fn loc(j: &J) -> (usize, usize) {
        (j.get("line").and_then(J::as_f64).unwrap_or(1.0) as usize, j.get("col").and_then(J::as_f64).unwrap_or(1.0) as usize)
    }
}

fn scan_number(cs: &[char]) -> usize {
    let n = cs.len().min(40);
    if n == 0 {
        return 0;
    }
    let mut i = 0usize;
    if cs[0] == '.' {
        i = 1;
        let st = i;
        while i < n && cs[i].is_ascii_digit() {
            i += 1;
        }
        if i == st {
            return 0;
        }
    } else if cs[0].is_ascii_digit() {
        while i < n && cs[i].is_ascii_digit() {
            i += 1;
        }
        if i < n && (cs[i] == '.' || cs[i] == ',') && i + 1 < n && cs[i + 1].is_ascii_digit() {
            i += 1;
            while i < n && cs[i].is_ascii_digit() {
                i += 1;
            }
        }
    } else {
        return 0;
    }
    if i < n && (cs[i] == 'e' || cs[i] == 'E') {
        let mut k = i + 1;
        if k < n && (cs[k] == '+' || cs[k] == '-') {
            k += 1;
        }
        if k < n && cs[k].is_ascii_digit() {
            while k < n && cs[k].is_ascii_digit() {
                k += 1;
            }
            i = k;
        }
    }
    i
}

fn word_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || (c as u32) >= 0xC0
}
fn word_cont(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.' || (c as u32) >= 0xC0
}

fn tokenize(text: &str) -> Result<Vec<Tok>, QueryError> {
    let cs: Vec<char> = text.chars().collect();
    let n = cs.len();
    let mut toks: Vec<Tok> = Vec::new();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut ls = 0usize;
    while i < n {
        let c = cs[i];
        if c == '\n' {
            line += 1;
            ls = i + 1;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        let col = i - ls + 1;
        if c == '"' || c == '\'' {
            let mut j = i + 1;
            let mut s = String::new();
            while j < n && cs[j] != c {
                s.push(cs[j]);
                j += 1;
            }
            if j >= n {
                let t = Tok { t: "str", text: format!("{c}{s}"), low: None, value: None, raw: None, line, col };
                return Err(QueryError::at("quote", &t, &[]));
            }
            let raw: String = cs[i..=j].iter().collect();
            toks.push(Tok { t: "str", text: s, low: None, value: None, raw: Some(raw), line, col });
            i = j + 1;
            continue;
        }
        if c == '.' || c.is_ascii_digit() {
            let m = scan_number(&cs[i..n.min(i + 40)]);
            if m > 0 {
                let mut s: String = cs[i..i + m].iter().collect();
                if let Some(cut) = s.find(',') {
                    s.truncate(cut);
                }
                let consumed = s.chars().count();
                let value = str_num(&s);
                toks.push(Tok { t: "num", text: s, low: None, value: Some(value), raw: None, line, col });
                i += consumed;
                continue;
            }
        }
        if word_start(c) {
            let mut j = i;
            while j < n && word_cont(cs[j]) {
                j += 1;
            }
            while j > i + 1 && cs[j - 1] == '.' {
                j -= 1;
            }
            let t: String = cs[i..j].iter().collect();
            let low = t.to_lowercase();
            toks.push(Tok { t: "word", text: t, low: Some(low), value: None, raw: None, line, col });
            i = j;
            continue;
        }
        let two: String = cs[i..n.min(i + 2)].iter().collect();
        if two == "<=" || two == ">=" || two == "!=" || two == "<>" || two == "==" {
            let norm = if two == "<>" {
                "!="
            } else if two == "==" {
                "="
            } else {
                two.as_str()
            };
            toks.push(Tok { t: "op", text: norm.to_string(), low: None, value: None, raw: None, line, col });
            i += 2;
            continue;
        }
        if c == '=' || c == '<' || c == '>' {
            toks.push(Tok { t: "op", text: c.to_string(), low: None, value: None, raw: None, line, col });
            i += 1;
            continue;
        }
        if c == ',' {
            toks.push(Tok { t: ",", text: ",".into(), low: None, value: None, raw: None, line, col });
            i += 1;
            continue;
        }
        if c == '(' || c == ')' {
            toks.push(Tok { t: if c == '(' { "(" } else { ")" }, text: c.to_string(), low: None, value: None, raw: None, line, col });
            i += 1;
            continue;
        }
        if c == '*' {
            toks.push(Tok { t: "star", text: "*".into(), low: None, value: None, raw: None, line, col });
            i += 1;
            continue;
        }
        let t = Tok { t: "char", text: c.to_string(), low: None, value: None, raw: None, line, col };
        return Err(QueryError::at("char", &t, &[]));
    }
    toks.push(Tok { t: "end", text: String::new(), low: None, value: None, raw: None, line, col: n - ls + 1 });
    Ok(toks)
}

// ---------------------------------------------------------------------------------------------- parser
struct Parser {
    toks: Vec<Tok>,
    p: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        self.toks.get(self.p).unwrap_or_else(|| self.toks.last().unwrap_or(&END))
    }
    fn is_w(&self, w: &str) -> bool {
        let k = self.peek();
        k.t == "word" && k.low.as_deref() == Some(w)
    }
    fn eat_w(&mut self, w: &str) -> bool {
        if self.is_w(w) {
            self.p += 1;
            true
        } else {
            false
        }
    }
    fn need(&mut self, w: &str) -> Result<(), QueryError> {
        if self.eat_w(w) { Ok(()) } else { Err(self.bad(&[w])) }
    }
    fn bad(&self, expected: &[&str]) -> QueryError {
        let k = self.peek();
        let code = if k.t == "end" { "end" } else { "word" };
        QueryError::simple(code, k.line, k.col, &k.text, expected)
    }
    fn col_ref(&mut self) -> Result<J, QueryError> {
        let k = self.peek().clone();
        if k.t == "str" {
            self.p += 1;
            return Ok(obj(vec![("name", jstr(&k.text)), ("tok", k.json()), ("quoted", J::Bool(true))]));
        }
        if k.t == "word" && !CLAUSES.contains(&k.low.as_deref().unwrap_or("")) {
            self.p += 1;
            return Ok(obj(vec![("name", jstr(&k.text)), ("tok", k.json())]));
        }
        Err(self.bad(&["a column"]))
    }
    fn column(&mut self) -> Result<J, QueryError> {
        let k = self.peek().clone();
        let low = k.low.clone().unwrap_or_default();
        if k.t == "word" && AGGS.contains(&low.as_str()) {
            let nx = self.toks.get(self.p + 1).cloned().unwrap_or_else(|| self.peek().clone());
            let paren = nx.t == "(";
            let after_name = if paren { self.toks.get(self.p + 2).cloned() } else { Some(nx.clone()) };
            if low == "count" && !paren {
                self.p += 1;
                return Ok(obj(vec![("agg", jstr("count")), ("tok", k.json())]));
            }
            if low == "count" && after_name.as_ref().is_some_and(|a| a.t == "star" || a.t == ")") {
                self.p += 2;
                if self.peek().t == "star" {
                    self.p += 1;
                }
                if self.peek().t != ")" {
                    return Err(self.bad(&[")"]));
                }
                self.p += 1;
                return Ok(obj(vec![("agg", jstr("count")), ("tok", k.json())]));
            }
            self.p += 1;
            if paren {
                self.p += 1;
            }
            let rf = self.col_ref()?;
            if paren {
                if self.peek().t != ")" {
                    return Err(self.bad(&[")"]));
                }
                self.p += 1;
            }
            return Ok(obj(vec![("agg", jstr(&low)), ("ref", rf), ("tok", k.json())]));
        }
        let rf = self.col_ref()?;
        Ok(obj(vec![("ref", rf), ("tok", k.json())]))
    }
    fn list(&mut self, one: fn(&mut Parser) -> Result<J, QueryError>) -> Result<Vec<J>, QueryError> {
        let mut out = vec![one(self)?];
        while self.peek().t == "," {
            self.p += 1;
            out.push(one(self)?);
        }
        Ok(out)
    }
    fn value(&mut self) -> Result<J, QueryError> {
        let k = self.peek().clone();
        if k.t == "num" {
            self.p += 1;
            let u = self.peek().clone();
            let not_unit = ["and", "or", "not", "group", "order", "limit", "desc", "asc", "join", "where"];
            if u.t == "word" && !u.low.as_deref().is_some_and(|l| not_unit.contains(&l)) && u.line == k.line {
                self.p += 1;
                let mut found: Option<(f64, &'static str, String)> = None;
                for kind in ["length", "area", "volume", "mass"] {
                    let probe = format!("{} {}", k.text, u.text);
                    if let Ok(x) = unit_table::parse(&probe, kind, None) {
                        let dim: &'static str = if kind == "mass" { "" } else { kind };
                        found = Some((x.value, dim, probe));
                        break;
                    }
                }
                match found {
                    Some((v, dim, text)) => {
                        return Ok(obj(vec![("num", jnum(v)), ("dim", jstr(dim)), ("tok", k.json()), ("text", jstr(&text))]));
                    }
                    None => return Err(QueryError::at("unit", &u, &[])),
                }
            }
            return Ok(obj(vec![("num", jnum(k.value.unwrap_or(f64::NAN))), ("dim", J::Null), ("tok", k.json()), ("text", jstr(&k.text))]));
        }
        if k.t == "str" {
            self.p += 1;
            return Ok(obj(vec![("str", jstr(&k.text)), ("tok", k.json())]));
        }
        if k.t == "word"
            && !CLAUSES.contains(&k.low.as_deref().unwrap_or(""))
            && !["and", "or", "not", "has"].contains(&k.low.as_deref().unwrap_or(""))
        {
            self.p += 1;
            return Ok(obj(vec![("str", jstr(&k.text)), ("tok", k.json())]));
        }
        Err(self.bad(&["a value"]))
    }
    fn cond(&mut self) -> Result<J, QueryError> {
        let mut l = self.and_c()?;
        while self.is_w("or") {
            self.p += 1;
            let r = self.and_c()?;
            l = obj(vec![("or", J::Array(vec![l, r]))]);
        }
        Ok(l)
    }
    fn and_c(&mut self) -> Result<J, QueryError> {
        let mut l = self.not_c()?;
        while self.is_w("and") {
            self.p += 1;
            let r = self.not_c()?;
            l = obj(vec![("and", J::Array(vec![l, r]))]);
        }
        Ok(l)
    }
    fn not_c(&mut self) -> Result<J, QueryError> {
        if self.is_w("not") {
            self.p += 1;
            let inner = self.not_c()?;
            return Ok(obj(vec![("not", inner)]));
        }
        if self.peek().t == "(" {
            self.p += 1;
            let c = self.cond()?;
            if self.peek().t != ")" {
                return Err(self.bad(&[")"]));
            }
            self.p += 1;
            return Ok(c);
        }
        self.atom()
    }
    fn atom(&mut self) -> Result<J, QueryError> {
        if self.is_w("has") {
            self.p += 1;
            let r = self.col_ref()?;
            return Ok(obj(vec![("has", r)]));
        }
        let rf = self.col_ref()?;
        let k = self.peek().clone();
        let op: String;
        if k.t == "op" {
            self.p += 1;
            op = k.text.clone();
        } else if k.t == "word" && ["is", "contains", "starts"].contains(&k.low.as_deref().unwrap_or("")) {
            let low = k.low.clone().unwrap_or_default();
            self.p += 1;
            op = if low == "is" { "=".to_string() } else { low.clone() };
            let mut op = op;
            if low == "is" && self.is_w("not") {
                self.p += 1;
                op = "!=".to_string();
            }
            if low == "starts" && self.is_w("with") {
                self.p += 1;
            }
            // stored below through `op_out`
            let val = self.value()?;
            return Ok(obj(vec![("ref", rf), ("op", J::String(op)), ("val", val)]));
        } else {
            return Err(self.bad(&["= != < <= > >=", "contains", "starts", "is"]));
        }
        let val = self.value()?;
        Ok(obj(vec![("ref", rf), ("op", J::String(op)), ("val", val)]))
    }
    fn kind_json(k: &Kind, text: &str, tok: &Tok) -> J {
        let mut m = Map::new();
        m.insert("word".into(), jstr(&k.word));
        m.insert("prefixes".into(), J::Array(k.prefixes.iter().map(|p| jstr(p)).collect()));
        if k.exact {
            m.insert("exact".into(), J::Bool(true));
        }
        m.insert("text".into(), jstr(text));
        m.insert("tok".into(), tok.json());
        J::Object(m)
    }
    fn ast(&mut self) -> Result<J, QueryError> {
        if !self.is_w("select") {
            if self.peek().t == "end" {
                let k = self.peek().clone();
                return Err(QueryError::at("empty", &k, &["select"]));
            }
            return Err(self.bad(&["select"]));
        }
        self.p += 1;
        let select = self.list(Parser::column)?;
        if !self.is_w("from") {
            return Err(self.bad(&["from"]));
        }
        self.p += 1;
        let kind_tok = self.peek().clone();
        if kind_tok.t != "word" {
            return Err(self.bad(&["a kind of element"]));
        }
        self.p += 1;
        let k0 = kind_of(&kind_tok.text)
            .ok_or_else(|| QueryError::at("kind", &kind_tok, &["walls", "doors", "windows", "slabs", "columns", "beams", "elements"]))?;
        let from = Parser::kind_json(&k0, &kind_tok.text, &kind_tok);
        let mut joins: Vec<J> = Vec::new();
        while self.is_w("join") {
            self.p += 1;
            let jt = self.peek().clone();
            if jt.t != "word" {
                return Err(self.bad(&["a kind of element"]));
            }
            self.p += 1;
            let jk = kind_of(&jt.text)
                .ok_or_else(|| QueryError::at("kind", &jt, &["walls", "doors", "windows", "slabs", "columns", "beams", "elements"]))?;
            self.need("on")?;
            let ot = self.peek().clone();
            if ot.t != "word" || !JOINS.contains(&ot.low.as_deref().unwrap_or("")) {
                if ot.t == "end" {
                    return Err(QueryError::at("end", &ot, &JOINS));
                }
                return Err(QueryError::at("word", &ot, &JOINS));
            }
            self.p += 1;
            let base = Parser::kind_json(&jk, &jt.text, &jt);
            let mut m = match base {
                J::Object(m) => m,
                _ => Map::new(),
            };
            m.insert("on".into(), jstr(ot.low.as_deref().unwrap_or("")));
            joins.push(J::Object(m));
        }
        let mut where_c: J = J::Null;
        if self.is_w("where") {
            self.p += 1;
            where_c = self.cond()?;
        }
        let mut group: Vec<J> = Vec::new();
        if self.is_w("group") {
            self.p += 1;
            self.need("by")?;
            group = self.list(Parser::col_ref)?;
        }
        let mut order: J = J::Null;
        if self.is_w("order") {
            self.p += 1;
            self.need("by")?;
            let c = self.column()?;
            let mut desc = false;
            if self.is_w("desc") {
                self.p += 1;
                desc = true;
            } else if self.is_w("asc") {
                self.p += 1;
            }
            order = obj(vec![("col", c), ("desc", J::Bool(desc))]);
        }
        let mut limit: J = J::Null;
        if self.is_w("limit") {
            self.p += 1;
            let k = self.peek().clone();
            let v = k.value.unwrap_or(f64::NAN);
            if k.t != "num" || !(v.is_finite() && v == v.trunc()) || v < 0.0 {
                return Err(QueryError::at("limit", &k, &[]));
            }
            self.p += 1;
            limit = jnum(v);
        }
        if self.peek().t != "end" {
            let mut left: Vec<&str> = Vec::new();
            let where_null = where_c.is_null();
            if where_null && group.is_empty() && order.is_null() && limit.is_null() {
                left = vec!["join", "where", "group", "order", "limit"];
            } else if group.is_empty() && order.is_null() && limit.is_null() {
                left = vec!["group", "order", "limit"];
            } else if order.is_null() && limit.is_null() {
                left = vec!["order", "limit"];
            } else if limit.is_null() {
                left = vec!["limit"];
            }
            return Err(self.bad(&left));
        }
        Ok(obj(vec![
            ("select", J::Array(select)),
            ("from", from),
            ("joins", J::Array(joins)),
            ("where", where_c),
            ("group", J::Array(group)),
            ("order", order),
            ("limit", limit),
        ]))
    }
}

static END: Tok = Tok { t: "end", text: String::new(), low: None, value: None, raw: None, line: 1, col: 1 };

/// `parse(text)` → the AST, or the error (statement of the typed query language).
pub fn parse(text: &str) -> Result<J, QueryError> {
    if text.trim().is_empty() {
        return Err(QueryError::simple("empty", 1, 1, "", &["select"]));
    }
    let toks = tokenize(text)?;
    let mut p = Parser { toks, p: 0 };
    p.ast()
}

/// `parse(text)` in the JS result shape: `{ ok: true, ast }` or `{ ok: false, error }`.
pub fn parse_result(text: &str) -> J {
    match parse(text) {
        Ok(ast) => obj(vec![("ok", J::Bool(true)), ("ast", ast)]),
        Err(e) => obj(vec![("ok", J::Bool(false)), ("error", e.json())]),
    }
}

/// `describe(error)` → one English sentence for places with no language system.
pub fn describe(e: &J) -> String {
    let line = e.get("line").and_then(J::as_f64).unwrap_or(1.0);
    let column = e.get("column").and_then(J::as_f64).unwrap_or(1.0);
    let code = e.get("code").and_then(J::as_str).unwrap_or("");
    let word = e.get("word").and_then(J::as_str).unwrap_or("");
    let expected: Vec<String> =
        e.get("expected").and_then(J::as_array).map(|a| a.iter().filter_map(J::as_str).map(str::to_string).collect()).unwrap_or_default();
    let candidates: Vec<String> =
        e.get("candidates").and_then(J::as_array).map(|a| a.iter().filter_map(J::as_str).map(str::to_string).collect()).unwrap_or_default();
    let at = format!("line {}, column {}: ", js::num_str(line), js::num_str(column));
    let exp = if expected.is_empty() { String::new() } else { format!(", expected {}", expected.join(" or ")) };
    match code {
        "empty" => format!("{at}nothing to run{exp}"),
        "word" => format!("{at}'{word}' not understood{exp}"),
        "end" => format!("{at}the line ends too soon{exp}"),
        "quote" => format!("{at}a quote is not closed"),
        "char" => format!("{at}the character '{word}' is not understood"),
        "number" => format!("{at}'{word}' is not a number{exp}"),
        "unit" => format!("{at}'{word}' is not a unit that fits"),
        "kind" => format!("{at}'{word}' is not a kind of element{exp}"),
        "column" => format!(
            "{at}no column or property '{word}' in this model{}",
            if candidates.is_empty() { String::new() } else { format!(", did you mean {}", candidates.join(", ")) }
        ),
        "ambiguous" => format!("{at}'{word}' is in more than one property set: {}", candidates.join(", ")),
        "plain" => format!("{at}'{word}' must be in group by, or sit inside count, sum, avg, min or max"),
        "agg" => format!("{at}'{word}' needs a number column"),
        "orderby" => format!("{at}order by names a column of the select; '{word}' is not one of: {}", candidates.join(", ")),
        "links" => format!("{at}this model has no '{word}' links to join on"),
        "qualifier" => format!("{at}'{word}' is not a kind in this query"),
        "limit" => format!("{at}limit needs a whole number"),
        _ => format!("{at}{code}"),
    }
}

// ---------------------------------------------------------------------------------------------- context and resolver
#[derive(Debug, Clone, Default)]
pub struct Scales {
    pub length: Option<f64>,
    pub area: Option<f64>,
    pub volume: Option<f64>,
}

/// Join link maps: keys are `id_key(id)` (the index's own key for an id).
#[derive(Debug, Clone, Default)]
pub struct QueryLinks<'a> {
    pub host: Option<&'a HashMap<u64, f64>>,
    pub contains: Option<&'a HashMap<u64, Vec<f64>>>,
    pub room: Option<&'a HashMap<u64, Vec<f64>>>,
}

pub struct QueryCtx<'a> {
    pub ix: &'a Index,
    pub unit_mm: f64,
    pub scales: Scales,
    pub links: QueryLinks<'a>,
    pub spaces: Option<&'a Index>,
    pub extra: HashMap<String, &'a Vals>,
}

impl<'a> QueryCtx<'a> {
    pub fn new(ix: &'a Index) -> QueryCtx<'a> {
        QueryCtx { ix, unit_mm: 1.0, scales: Scales::default(), links: QueryLinks::default(), spaces: None, extra: HashMap::new() }
    }
}

struct Resolver<'a> {
    ctx: &'a QueryCtx<'a>,
    scale_len: f64,
    scale_area: f64,
    scale_vol: f64,
}

enum ResolveResult<'a> {
    Ok { dim: &'static str, map: &'a Vals, k: f64 },
    Err { code: &'static str, candidates: Option<Vec<String>> },
}

fn f_group(f: &Field) -> String {
    f.group.as_ref().map(|p| p.text()).unwrap_or_default()
}
fn f_label(f: &Field) -> String {
    f.label.as_ref().map(|p| p.text()).unwrap_or_default()
}
fn norm(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}
fn leven(a: &[char], b: &[char]) -> usize {
    let m = a.len();
    let n = b.len();
    if m == 0 || n == 0 {
        return m.max(n);
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    for i in 1..=m {
        let mut cur = vec![i];
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let v = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            cur.push(v);
        }
        prev = cur;
    }
    prev[n]
}

impl<'a> Resolver<'a> {
    fn new(ctx: &'a QueryCtx<'a>) -> Resolver<'a> {
        let mm = if ctx.unit_mm > 0.0 { ctx.unit_mm } else { 1.0 };
        let met = mm / 1000.0;
        Resolver {
            ctx,
            scale_len: ctx.scales.length.unwrap_or(met),
            scale_area: ctx.scales.area.unwrap_or(met * met),
            scale_vol: ctx.scales.volume.unwrap_or(met * met * met),
        }
    }
    fn scale(&self, dim: &str) -> f64 {
        match dim {
            "length" => self.scale_len,
            "area" => self.scale_area,
            "volume" => self.scale_vol,
            _ => 1.0,
        }
    }
    fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = FIELD_WORDS.iter().map(|s| (*s).to_string()).collect();
        for f in &self.ctx.ix.fields {
            if !f_group(f).is_empty() {
                v.push(f_label(f));
            }
        }
        v
    }
    fn close(&self, low: &str) -> Vec<String> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut all: Vec<String> = Vec::new();
        for n in self.names() {
            if seen.insert(n.clone()) {
                all.push(n);
            }
        }
        let lc: Vec<char> = low.chars().collect();
        let mut pairs: Vec<(String, usize)> = all
            .iter()
            .map(|n| {
                let nc: Vec<char> = n.to_lowercase().chars().collect();
                (n.clone(), leven(&lc, &nc))
            })
            .collect();
        let limit = 2usize.max(lc.len() / 3);
        pairs.retain(|(_, d)| *d <= limit);
        pairs.sort_by(|a, b| a.1.cmp(&b.1));
        pairs.into_iter().take(4).map(|(n, _)| n).collect()
    }
    fn mk_ix(&self, fid: &str, dim: &'static str) -> ResolveResult<'a> {
        let ix: &'a Index = self.ctx.ix;
        ResolveResult::Ok { dim, map: ix.values(fid), k: self.scale(dim) }
    }
    fn resolve(&self, raw: &str, on_ids: Option<&[f64]>) -> ResolveResult<'a> {
        let low = raw.to_lowercase();
        let ix: &'a Index = self.ctx.ix;
        let fields = &ix.fields;
        if let Some(dot) = raw.find('.') {
            if dot > 0 {
                if let Some(f) =
                    fields.iter().find(|f| !f_group(f).is_empty() && format!("{}.{}", f_group(f), f_label(f)).to_lowercase() == low)
                {
                    let g = f_group(f);
                    let dim = if is_qto(&g) { dim_of_word(&f_label(f)) } else { "" };
                    return self.mk_ix(&f.id, dim);
                }
            }
        }
        if let Some((_, fid)) = BUILTIN.iter().find(|(k, _)| *k == low.as_str()) {
            return self.mk_ix(fid, "");
        }
        if let Some((_, aliases)) = QUANT.iter().find(|(k, _)| *k == low.as_str()) {
            let extra_key = format!("x:{low}");
            let has_quant_field =
                fields.iter().any(|f| !f_group(f).is_empty() && aliases.iter().any(|a| f_label(f).to_lowercase() == a.to_lowercase()));
            if let Some(map) = self.ctx.extra.get(&extra_key) {
                if !has_quant_field {
                    let dim = dim_of_word(&low);
                    return ResolveResult::Ok { dim, map, k: self.scale(dim) };
                }
            }
            for alias in *aliases {
                let hits: Vec<&Field> =
                    fields.iter().filter(|f| !f_group(f).is_empty() && f_label(f).to_lowercase() == alias.to_lowercase()).collect();
                if hits.is_empty() {
                    continue;
                }
                let q: Vec<&Field> = hits.iter().filter(|f| is_qto(&f_group(f))).copied().collect();
                let pick = if !q.is_empty() { q } else { hits };
                if pick.len() > 1 {
                    let mut sorted = pick.clone();
                    sorted.sort_by(|a, b| b.count.cmp(&a.count));
                    if sorted[0].count == sorted[1].count {
                        return ResolveResult::Err {
                            code: "ambiguous",
                            candidates: Some(pick.iter().map(|f| format!("{}.{}", f_group(f), f_label(f))).collect()),
                        };
                    }
                    return self.mk_ix(&sorted[0].id, dim_of_word(&f_label(sorted[0])));
                }
                return self.mk_ix(&pick[0].id, dim_of_word(&f_label(pick[0])));
            }
            if let Some(map) = self.ctx.extra.get(&extra_key) {
                let dim = dim_of_word(&low);
                return ResolveResult::Ok { dim, map, k: self.scale(dim) };
            }
            return ResolveResult::Err { code: "column", candidates: Some(self.close(&low)) };
        }
        let mut hits: Vec<&Field> = fields
            .iter()
            .filter(|f| !f_group(f).is_empty() && (f_label(f).to_lowercase() == low || norm(&f_label(f)) == norm(raw)))
            .collect();
        if hits.len() >= 2 {
            if let Some(ids) = on_ids {
                let m: Vec<&Field> = hits
                    .iter()
                    .filter(|f| {
                        let v = ix.values(&f.id);
                        ids.iter().any(|id| v.has(&id_key(*id)))
                    })
                    .copied()
                    .collect();
                if !m.is_empty() {
                    hits = m;
                }
            }
        }
        if hits.len() == 1 {
            let f = hits[0];
            let dim = if is_qto(&f_group(f)) { dim_of_word(&f_label(f)) } else { "" };
            return self.mk_ix(&f.id, dim);
        }
        if hits.len() > 1 {
            return ResolveResult::Err {
                code: "ambiguous",
                candidates: Some(hits.iter().map(|f| format!("{}.{}", f_group(f), f_label(f))).collect()),
            };
        }
        ResolveResult::Err { code: "column", candidates: Some(self.close(&low)) }
    }
}

// ---------------------------------------------------------------------------------------------- evaluation
#[derive(Clone)]
struct Side {
    word: String,
    text: String,
    prefixes: Vec<String>,
    on: Option<String>,
    i: usize,
    tok: J,
}

struct RefCol<'a> {
    side_idx: usize,
    label: String,
    dim: &'static str,
    map: &'a Vals,
    k: f64,
}

enum Cond<'a> {
    And(Box<Cond<'a>>, Box<Cond<'a>>),
    Or(Box<Cond<'a>>, Box<Cond<'a>>),
    Not(Box<Cond<'a>>),
    Has(RefCol<'a>),
    Cmp { col: RefCol<'a>, op: String, want_num: Option<f64>, want_str: String },
}

struct Sel<'a> {
    agg: Option<String>,
    col: Option<RefCol<'a>>,
    name: Option<String>,
    tok: J,
    ref_tok: Option<J>,
}

impl<'a> Sel<'a> {
    fn label(&self) -> String {
        match &self.agg {
            Some(agg) => {
                if agg == "count" && self.col.is_none() {
                    "count".to_string()
                } else {
                    format!("{agg} {}", self.name.clone().unwrap_or_default())
                }
            }
            None => self.name.clone().unwrap_or_default(),
        }
    }
}

struct Eval<'a> {
    ctx: &'a QueryCtx<'a>,
    res: Resolver<'a>,
    sides: Vec<Side>,
    qual: HashMap<String, usize>,
    ids_of: Vec<Vec<f64>>,
    level_idx: Vec<HashMap<js::PKey, Vec<f64>>>,
    type_idx: Vec<HashMap<js::PKey, Vec<f64>>>,
}

fn matches_prefixes(prefixes: &[String], id: f64, cls_vals: &Vals) -> bool {
    if prefixes.len() == 1 && prefixes[0].is_empty() {
        return true;
    }
    let c = cls_vals.get(&id_key(id)).map(|p| p.text().to_lowercase()).unwrap_or_default();
    prefixes.iter().any(|p| c.starts_with(p))
}

fn num_pv(v: &PV) -> Option<f64> {
    match v {
        PV::Num(x) => Some(*x),
        PV::Str(s) => {
            let t = s.trim();
            if t.is_empty() {
                return None;
            }
            let r = t.replace(',', ".");
            let x = str_num(&r);
            if x.is_finite() { Some(x) } else { None }
        }
    }
}
fn num_str_val(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let r = t.replace(',', ".");
    let x = str_num(&r);
    if x.is_finite() { Some(x) } else { None }
}
fn low_pv(v: &PV) -> String {
    match v {
        PV::Num(x) => num_str(*x).trim().to_lowercase(),
        PV::Str(s) => s.trim().to_lowercase(),
    }
}
fn low_text(v: &str) -> String {
    v.trim().to_lowercase()
}
fn j_raw(v: &PV) -> J {
    match v {
        PV::Num(x) => jnum(*x),
        PV::Str(s) => jstr(s),
    }
}
fn j_round9(v: &PV) -> J {
    match v {
        PV::Num(x) => jnum(round9(*x)),
        PV::Str(s) => jstr(s),
    }
}
fn kind_of_map(m: &Vals) -> &'static str {
    let mut n = 0usize;
    for (_, v) in m.iter() {
        if !v.is_num() {
            return "text";
        }
        n += 1;
        if n > 200 {
            break;
        }
    }
    "number"
}

impl<'a> Eval<'a> {
    fn ref_of(&self, refj: &J) -> Result<RefCol<'a>, QueryError> {
        let name = refj.get("name").and_then(J::as_str).unwrap_or("").to_string();
        let tok = refj.get("tok").cloned().unwrap_or(J::Null);
        let (line, column) = Tok::loc(&tok);
        let mut side_idx = 0usize;
        let mut nm = name.clone();
        if let Some(dot) = name.find('.') {
            if dot > 0 {
                let q = name[..dot].to_lowercase();
                if let Some(si) = self.qual.get(&q) {
                    side_idx = *si;
                    nm = name[dot + 1..].to_string();
                } else if !q.is_empty()
                    && q.chars().all(|c| c.is_ascii_lowercase())
                    && kind_of(&q).is_some()
                    && matches!(self.res.resolve(&name, None), ResolveResult::Err { .. })
                {
                    return Err(QueryError::simple("qualifier", line, column, &name[..dot], &[]));
                }
            }
        }
        let side = self.sides.get(side_idx).cloned().unwrap_or(Side {
            word: String::new(),
            text: String::new(),
            prefixes: vec![String::new()],
            on: None,
            i: 0,
            tok: J::Null,
        });
        if side.on.as_deref() == Some("room") {
            let sx = self.ctx.spaces;
            let fld = match nm.to_lowercase().as_str() {
                "name" => Some("name"),
                "longname" => Some("longname"),
                "id" => Some("guid"),
                _ => None,
            };
            let (Some(fld), Some(sx)) = (fld, sx) else {
                let mut e = QueryError::simple("column", line, column, &name, &[]);
                e.candidates = Some(vec!["name".into(), "longname".into()]);
                return Err(e);
            };
            return Ok(RefCol { side_idx, label: name, dim: "", map: sx.values(fld), k: 1.0 });
        }
        let on = if side.on.as_deref() == Some("room") { None } else { Some(self.ids_of.get(side.i).map(Vec::as_slice).unwrap_or(&[])) };
        match self.res.resolve(&nm, on) {
            ResolveResult::Ok { dim, map, k } => Ok(RefCol { side_idx, label: name, dim, map, k }),
            ResolveResult::Err { code, candidates } => {
                let mut e = QueryError::simple(code, line, column, &name, &[]);
                e.candidates = candidates;
                Err(e)
            }
        }
    }
    fn value_of(&self, c: &RefCol<'a>, row: &[f64]) -> Option<PV> {
        let id = *row.get(c.side_idx)?;
        let raw = c.map.get(&id_key(id))?;
        if c.k != 1.0 {
            if let PV::Num(x) = raw {
                return Some(PV::Num(x * c.k));
            }
            return Some(match num_pv(raw) {
                Some(x) => PV::Num(x * c.k),
                None => raw.clone(),
            });
        }
        Some(raw.clone())
    }
    fn compile(&self, c: &J) -> Result<Cond<'a>, QueryError> {
        if let Some(arr) = c.get("and").and_then(J::as_array) {
            let a = self.compile(arr.first().unwrap_or(&J::Null))?;
            let b = self.compile(arr.get(1).unwrap_or(&J::Null))?;
            return Ok(Cond::And(Box::new(a), Box::new(b)));
        }
        if let Some(arr) = c.get("or").and_then(J::as_array) {
            let a = self.compile(arr.first().unwrap_or(&J::Null))?;
            let b = self.compile(arr.get(1).unwrap_or(&J::Null))?;
            return Ok(Cond::Or(Box::new(a), Box::new(b)));
        }
        if let Some(inner) = c.get("not") {
            if !inner.is_null() {
                let a = self.compile(inner)?;
                return Ok(Cond::Not(Box::new(a)));
            }
        }
        if let Some(has) = c.get("has") {
            if !has.is_null() {
                return Ok(Cond::Has(self.ref_of(has)?));
            }
        }
        let col = self.ref_of(c.get("ref").unwrap_or(&J::Null))?;
        let op = c.get("op").and_then(J::as_str).unwrap_or("").to_string();
        let want = c.get("val").unwrap_or(&J::Null);
        let want_num: Option<f64> = match want.get("num") {
            Some(J::Number(n)) => n.as_f64(),
            Some(J::Null) | None => want.get("str").and_then(J::as_str).and_then(num_str_val),
            Some(_) => want.get("str").and_then(J::as_str).and_then(num_str_val),
        };
        let want_str = match want.get("str").and_then(J::as_str) {
            Some(s) => low_text(s),
            None => low_text(want.get("text").and_then(J::as_str).unwrap_or("")),
        };
        Ok(Cond::Cmp { col, op, want_num, want_str })
    }
    fn eval(&self, c: &Cond<'a>, row: &[f64]) -> bool {
        match c {
            Cond::And(a, b) => self.eval(a, row) && self.eval(b, row),
            Cond::Or(a, b) => self.eval(a, row) || self.eval(b, row),
            Cond::Not(a) => !self.eval(a, row),
            Cond::Has(col) => match self.value_of(col, row) {
                Some(v) => !v.is_empty_str(),
                None => false,
            },
            Cond::Cmp { col, op, want_num, want_str } => {
                let v = match self.value_of(col, row) {
                    Some(v) => v,
                    None => return op == "!=",
                };
                let a = num_pv(&v);
                let b = *want_num;
                let both = |a: Option<f64>, b: Option<f64>| -> Option<(f64, f64)> { Some((a?, b?)) };
                match op.as_str() {
                    "=" => match both(a, b) {
                        Some((x, y)) => (x - y).abs() <= 1e-9 * 1.0_f64.max(x.abs()).max(y.abs()),
                        None => low_pv(&v) == *want_str,
                    },
                    "!=" => match both(a, b) {
                        Some((x, y)) => !((x - y).abs() <= 1e-9 * 1.0_f64.max(x.abs()).max(y.abs())),
                        None => low_pv(&v) != *want_str,
                    },
                    "<" => both(a, b).is_some_and(|(x, y)| x < y),
                    "<=" => both(a, b).is_some_and(|(x, y)| x <= y + 1e-9 * 1.0_f64.max(y.abs())),
                    ">" => both(a, b).is_some_and(|(x, y)| x > y),
                    ">=" => both(a, b).is_some_and(|(x, y)| x >= y - 1e-9 * 1.0_f64.max(y.abs())),
                    "contains" => low_pv(&v).contains(want_str.as_str()),
                    "starts" => low_pv(&v).starts_with(want_str.as_str()),
                    _ => false,
                }
            }
        }
    }
}

fn fail_token(code: &str, tok: &J, word: &str, expected: &[&str]) -> QueryError {
    let (line, column) = Tok::loc(tok);
    QueryError::simple(code, line, column, word, expected)
}

fn partners(
    ev: &Eval,
    j: &Side,
    k: usize,
    left_id: f64,
    cls_vals: &Vals,
    host_map: Option<&HashMap<u64, f64>>,
    cont_map: Option<&HashMap<u64, Vec<f64>>>,
    room_map: Option<&HashMap<u64, Vec<f64>>>,
) -> Vec<f64> {
    match j.on.as_deref().unwrap_or("") {
        "host" => match host_map.and_then(|m| m.get(&id_key(left_id)).copied()) {
            Some(h) if matches_prefixes(&j.prefixes, h, cls_vals) => vec![h],
            _ => Vec::new(),
        },
        "contains" => cont_map
            .and_then(|m| m.get(&id_key(left_id)))
            .map(|v| v.iter().copied().filter(|x| matches_prefixes(&j.prefixes, *x, cls_vals)).collect())
            .unwrap_or_default(),
        "level" => {
            let lv = match ev.ctx.ix.values("storey").get(&id_key(left_id)) {
                Some(v) => v.key(),
                None => return Vec::new(),
            };
            ev.level_idx.get(k).and_then(|m| m.get(&lv)).map(|v| v.iter().copied().filter(|x| *x != left_id).collect()).unwrap_or_default()
        }
        "type" => {
            let ty = match ev.ctx.ix.values("type").get(&id_key(left_id)) {
                Some(v) => v.key(),
                None => return Vec::new(),
            };
            ev.type_idx.get(k).and_then(|m| m.get(&ty)).map(|v| v.iter().copied().filter(|x| *x != left_id).collect()).unwrap_or_default()
        }
        "room" => room_map.and_then(|m| m.get(&id_key(left_id))).cloned().unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn exec_query(ast: &J, ctx: &QueryCtx, cap_limit: Option<f64>, max_rows: f64) -> Result<J, QueryError> {
    let ix = ctx.ix;
    let res = Resolver::new(ctx);
    let from = ast.get("from").cloned().unwrap_or(J::Null);
    let from_word = from.get("word").and_then(J::as_str).unwrap_or("").to_string();
    let from_text = from.get("text").and_then(J::as_str).unwrap_or("").to_string();
    let from_prefixes: Vec<String> = from
        .get("prefixes")
        .and_then(J::as_array)
        .map(|a| a.iter().filter_map(J::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    let mut sides: Vec<Side> = vec![Side {
        word: from_word,
        text: from_text,
        prefixes: from_prefixes,
        on: None,
        i: 0,
        tok: from.get("tok").cloned().unwrap_or(J::Null),
    }];
    let mut qual: HashMap<String, usize> = HashMap::new();
    fn add_q(qual: &mut HashMap<String, usize>, si: &Side, k: usize) {
        for w in [si.word.clone(), si.text.clone(), format!("{}s", si.word)] {
            let key = w.to_lowercase();
            qual.entry(key).or_insert(k);
        }
    }
    add_q(&mut qual, &sides[0], 0);
    if let Some(joins) = ast.get("joins").and_then(J::as_array) {
        for j in joins {
            let s = Side {
                word: j.get("word").and_then(J::as_str).unwrap_or("").to_string(),
                text: j.get("text").and_then(J::as_str).unwrap_or("").to_string(),
                prefixes: j
                    .get("prefixes")
                    .and_then(J::as_array)
                    .map(|a| a.iter().filter_map(J::as_str).map(str::to_string).collect())
                    .unwrap_or_default(),
                on: j.get("on").and_then(J::as_str).map(str::to_string),
                i: sides.len(),
                tok: j.get("tok").cloned().unwrap_or(J::Null),
            };
            add_q(&mut qual, &s, sides.len());
            sides.push(s);
        }
    }
    let cls_vals = ix.values("cls");
    let ids_of: Vec<Vec<f64>> =
        sides.iter().map(|s| ix.ids.iter().copied().filter(|id| matches_prefixes(&s.prefixes, *id, cls_vals)).collect()).collect();
    let mut level_idx: Vec<HashMap<js::PKey, Vec<f64>>> = vec![HashMap::new(); sides.len()];
    let mut type_idx: Vec<HashMap<js::PKey, Vec<f64>>> = vec![HashMap::new(); sides.len()];
    let host_map = ctx.links.host;
    let cont_map = ctx.links.contains;
    let room_map = ctx.links.room;
    for k in 1..sides.len() {
        let j = &sides[k];
        let on = j.on.as_deref().unwrap_or("");
        if on == "host" && host_map.is_none() {
            return Err(fail_token("links", &j.tok, "host", &[]));
        }
        if on == "contains" && cont_map.is_none() {
            return Err(fail_token("links", &j.tok, "contains", &[]));
        }
        if on == "room" && room_map.is_none() {
            return Err(fail_token("links", &j.tok, "room", &[]));
        }
        if on == "level" {
            let v = ix.values("storey");
            let m = &mut level_idx[k];
            for id in &ids_of[k] {
                if let Some(s) = v.get(&id_key(*id)) {
                    m.entry(s.key()).or_default().push(*id);
                }
            }
        }
        if on == "type" {
            let v = ix.values("type");
            let m = &mut type_idx[k];
            for id in &ids_of[k] {
                if let Some(s) = v.get(&id_key(*id)) {
                    m.entry(s.key()).or_default().push(*id);
                }
            }
        }
    }
    let ev = Eval { ctx, res, sides, qual, ids_of, level_idx, type_idx };
    let mut rows: Vec<Vec<f64>> = ev.ids_of[0].iter().map(|id| vec![*id]).collect();
    for k in 1..ev.sides.len() {
        let j = &ev.sides[k];
        let mut out: Vec<Vec<f64>> = Vec::new();
        for r in &rows {
            let ps = partners(&ev, j, k, r[0], cls_vals, host_map, cont_map, room_map);
            for pid in ps {
                let mut nr = r.clone();
                nr.push(pid);
                out.push(nr);
            }
        }
        rows = out;
    }
    if let Some(where_c) = ast.get("where") {
        if !where_c.is_null() {
            let f = ev.compile(where_c)?;
            rows.retain(|r| ev.eval(&f, r));
        }
    }
    let sel_j = ast.get("select").and_then(J::as_array).cloned().unwrap_or_default();
    let mut sel: Vec<Sel> = Vec::new();
    for c in &sel_j {
        let agg = c.get("agg").and_then(J::as_str).map(str::to_string);
        let col = match c.get("ref") {
            Some(r) if !r.is_null() => Some(ev.ref_of(r)?),
            _ => None,
        };
        let name = c.get("ref").and_then(|r| r.get("name")).and_then(J::as_str).map(str::to_string);
        let tok = c.get("tok").cloned().unwrap_or(J::Null);
        let ref_tok = c.get("ref").and_then(|r| r.get("tok")).cloned();
        sel.push(Sel { agg, col, name, tok, ref_tok });
    }
    let any_agg = sel.iter().any(|s| s.agg.is_some());
    let group_j: Vec<J> = ast.get("group").and_then(J::as_array).cloned().unwrap_or_default();
    let grouped = any_agg || !group_j.is_empty();
    let mut group_cols: Vec<RefCol> = Vec::new();
    for g in &group_j {
        group_cols.push(ev.ref_of(g)?);
    }
    for s in &sel {
        if let Some(agg) = &s.agg {
            if agg != "count" && s.col.is_none() {
                let tok_text = s.tok.get("text").and_then(J::as_str).unwrap_or("");
                return Err(fail_token("agg", &s.tok, tok_text, &[]));
            }
        }
    }
    if grouped {
        for s in &sel {
            if s.agg.is_none() {
                let lbl = s.col.as_ref().map(|c| c.label.to_lowercase()).unwrap_or_default();
                if !group_cols.iter().any(|g| g.label.to_lowercase() == lbl) {
                    let rt = s.ref_tok.clone().unwrap_or_else(|| s.tok.clone());
                    let w = s.name.clone().unwrap_or_default();
                    return Err(fail_token("plain", &rt, &w, &[]));
                }
            }
        }
    }
    let mut cols_j: Vec<J> = Vec::new();
    for s in &sel {
        let label = s.label();
        let kind: &'static str = match &s.agg {
            Some(agg) => {
                if agg == "min" || agg == "max" {
                    let dim = s.col.as_ref().map(|c| c.dim).unwrap_or("");
                    let empty_map = s.col.as_ref().map(|c| c.map.is_empty()).unwrap_or(true);
                    if !dim.is_empty() || empty_map { "number" } else { s.col.as_ref().map(|c| kind_of_map(c.map)).unwrap_or("number") }
                } else {
                    "number"
                }
            }
            None => match &s.col {
                Some(c) => {
                    if !c.dim.is_empty() {
                        "number"
                    } else {
                        kind_of_map(c.map)
                    }
                }
                None => "text",
            },
        };
        let dim = match &s.agg {
            Some(agg) if agg == "count" => "",
            _ => s.col.as_ref().map(|c| c.dim).unwrap_or(""),
        };
        cols_j.push(obj(vec![("label", jstr(&label)), ("kind", jstr(kind)), ("dim", jstr(dim))]));
    }
    let key_base = ix.key_base;
    let mut out: Vec<Vec<J>> = Vec::new();
    let mut keys: Vec<Vec<f64>> = Vec::new();
    if !grouped {
        for r in &rows {
            let mut line: Vec<J> = Vec::new();
            for s in &sel {
                match &s.col {
                    Some(c) => match ev.value_of(c, r) {
                        Some(v) => line.push(j_round9(&v)),
                        None => line.push(J::String(String::new())),
                    },
                    None => line.push(J::String(String::new())),
                }
            }
            out.push(line);
            keys.push(vec![key_base + r[0]]);
        }
    } else {
        let mut groups: Vec<(Vec<Option<PV>>, Vec<Vec<f64>>)> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for r in &rows {
            let gv: Vec<Option<PV>> = group_cols.iter().map(|g| ev.value_of(g, r)).collect();
            let gk = gv
                .iter()
                .map(|v| match v {
                    None => "\u{0}".to_string(),
                    Some(pv) => pv.text().to_lowercase(),
                })
                .collect::<Vec<_>>()
                .join("\u{1}");
            let idx = match at.get(&gk) {
                Some(i) => *i,
                None => {
                    at.insert(gk, groups.len());
                    groups.push((gv, Vec::new()));
                    groups.len() - 1
                }
            };
            groups[idx].1.push(r.clone());
        }
        if group_j.is_empty() && groups.is_empty() {
            groups.push((Vec::new(), Vec::new()));
        }
        for (gv, grows) in &groups {
            let mut cells: Vec<J> = Vec::new();
            for s in &sel {
                let Some(agg) = s.agg.as_deref() else {
                    let lbl = s.col.as_ref().map(|c| c.label.to_lowercase()).unwrap_or_default();
                    let gi = group_cols.iter().position(|g| g.label.to_lowercase() == lbl);
                    let v = gi.and_then(|i| gv.get(i).cloned().flatten());
                    cells.push(match v {
                        Some(pv) => j_raw(&pv),
                        None => J::String(String::new()),
                    });
                    continue;
                };
                if agg == "count" {
                    match &s.col {
                        None => cells.push(jnum(grows.len() as f64)),
                        Some(c) => {
                            let n = grows
                                .iter()
                                .filter(|r| match ev.value_of(c, r) {
                                    Some(v) => !v.is_empty_str(),
                                    None => false,
                                })
                                .count();
                            cells.push(jnum(n as f64));
                        }
                    }
                    continue;
                }
                let Some(c) = &s.col else { continue };
                let mut acc: Option<f64> = None;
                let mut n = 0usize;
                let mut txt: Option<String> = None;
                for r in grows {
                    let Some(v) = ev.value_of(c, r) else { continue };
                    if v.is_empty_str() {
                        continue;
                    }
                    match num_pv(&v) {
                        None => {
                            if agg == "min" || agg == "max" {
                                let t = v.text();
                                let take = match &txt {
                                    None => true,
                                    Some(cur) => {
                                        if agg == "min" {
                                            t.as_str() < cur.as_str()
                                        } else {
                                            t.as_str() > cur.as_str()
                                        }
                                    }
                                };
                                if take {
                                    txt = Some(t);
                                }
                            }
                        }
                        Some(x) => {
                            n += 1;
                            acc = Some(match acc {
                                None => x,
                                Some(a) => {
                                    if agg == "min" {
                                        a.min(x)
                                    } else if agg == "max" {
                                        a.max(x)
                                    } else {
                                        a + x
                                    }
                                }
                            });
                        }
                    }
                }
                if agg == "avg" {
                    cells.push(if n > 0 { jnum(round9(acc.unwrap_or(0.0) / n as f64)) } else { J::String(String::new()) });
                } else if acc.is_none() {
                    cells.push(match txt {
                        Some(t) => J::String(t),
                        None => J::String(String::new()),
                    });
                } else {
                    cells.push(jnum(round9(acc.unwrap_or(0.0))));
                }
            }
            out.push(cells);
            let mut seen: HashSet<u64> = HashSet::new();
            let mut ks: Vec<f64> = Vec::new();
            for r in grows {
                let k = id_key(r[0]);
                if seen.insert(k) {
                    ks.push(key_base + r[0]);
                }
            }
            keys.push(ks);
        }
    }
    let total = out.len();
    if let Some(order) = ast.get("order") {
        if !order.is_null() {
            let o = order.get("col").cloned().unwrap_or(J::Null);
            let o_agg = o.get("agg").and_then(J::as_str);
            let o_ref_name = o.get("ref").and_then(|r| r.get("name")).and_then(J::as_str);
            let target = match o_agg {
                Some(agg) => {
                    if agg == "count" && o_ref_name.is_none() {
                        "count".to_string()
                    } else {
                        format!("{agg} {}", o_ref_name.unwrap_or(""))
                    }
                }
                None => o_ref_name.unwrap_or("").to_string(),
            };
            let mut idx = sel.iter().position(|s| s.label().to_lowercase() == target.to_lowercase());
            if idx.is_none() && o_agg.is_none() {
                if let Some(rn) = o_ref_name {
                    idx = sel
                        .iter()
                        .position(|s| s.agg.is_none() && s.col.as_ref().is_some_and(|c| c.label.to_lowercase() == rn.to_lowercase()));
                }
            }
            let Some(index) = idx else {
                let tok = o.get("ref").and_then(|r| r.get("tok")).or_else(|| o.get("tok")).cloned().unwrap_or(J::Null);
                let word = if o_ref_name.is_some() {
                    o_ref_name.unwrap_or("").to_string()
                } else {
                    o.get("tok").and_then(|t| t.get("text")).and_then(J::as_str).unwrap_or("").to_string()
                };
                let mut e = fail_token("orderby", &tok, &word, &[]);
                e.candidates = Some(sel.iter().map(|s| s.label()).collect());
                return Err(e);
            };
            let desc = order.get("desc").and_then(J::as_bool).unwrap_or(false);
            let dir = if desc { -1.0 } else { 1.0 };
            let mut ord: Vec<usize> = (0..out.len()).collect();
            ord.sort_by(|&i, &j| {
                let a = &out[i][index];
                let b = &out[j][index];
                let ea = match a {
                    J::String(s) => s.is_empty(),
                    J::Null => true,
                    _ => false,
                };
                let eb = match b {
                    J::String(s) => s.is_empty(),
                    J::Null => true,
                    _ => false,
                };
                let c = if ea || eb {
                    if ea == eb {
                        Ordering::Equal
                    } else if ea {
                        Ordering::Greater
                    } else {
                        Ordering::Less
                    }
                } else if let (J::Number(x), J::Number(y)) = (a, b) {
                    let x = x.as_f64().unwrap_or(0.0);
                    let y = y.as_f64().unwrap_or(0.0);
                    js::sign_ord((x - y) * dir)
                } else {
                    let sa = cell_text(a).to_lowercase();
                    let sb = cell_text(b).to_lowercase();
                    let r = js::locale_cmp(&sa, &sb);
                    if dir < 0.0 { r.reverse() } else { r }
                };
                c.then_with(|| i.cmp(&j))
            });
            out = ord.iter().map(|&i| out[i].clone()).collect();
            keys = ord.iter().map(|&i| keys[i].clone()).collect();
        }
    }
    let ast_limit = ast.get("limit").and_then(J::as_f64);
    let mut cap = max_rows.min(MAX_ROWS);
    if let Some(l) = ast_limit {
        cap = cap.min(l);
    }
    if let Some(cl) = cap_limit {
        cap = cap.min(cl);
    }
    let cap_usize = if cap.is_finite() && cap > 0.0 { cap.floor() as usize } else { 0 };
    let truncated = out.len() > cap_usize;
    if truncated {
        out.truncate(cap_usize);
        keys.truncate(cap_usize);
    }
    let rows_j: Vec<J> = out.into_iter().map(J::Array).collect();
    let keys_j: Vec<J> = keys.into_iter().map(|k| J::Array(k.into_iter().map(jnum).collect())).collect();
    Ok(obj(vec![
        ("ok", J::Bool(true)),
        ("columns", J::Array(cols_j)),
        ("rows", J::Array(rows_j)),
        ("keys", J::Array(keys_j)),
        ("total", jnum(total as f64)),
        ("truncated", J::Bool(truncated)),
        ("ms", jnum(0.0)),
        ("grouped", J::Bool(grouped)),
    ]))
}

fn cell_text(v: &J) -> String {
    match v {
        J::String(s) => s.clone(),
        J::Number(n) => num_str(n.as_f64().unwrap_or(0.0)),
        _ => String::new(),
    }
}

/// `run(text, ctx, { limit, maxRows })`: parse and execute one query line over the property index.
pub fn run_opts(text: &str, ctx: &QueryCtx, limit: Option<f64>, max_rows: f64) -> J {
    match parse(text) {
        Err(e) => obj(vec![("ok", J::Bool(false)), ("error", e.json())]),
        Ok(ast) => match exec_query(&ast, ctx, limit, max_rows) {
            Ok(r) => r,
            Err(e) => obj(vec![("ok", J::Bool(false)), ("error", e.json())]),
        },
    }
}

/// `run(text, ctx)` with the default caps.
pub fn run(text: &str, ctx: &QueryCtx) -> J {
    run_opts(text, ctx, None, MAX_ROWS)
}

/// `completions(ix)`: what can follow the text typed so far (kinds, fields, grammar words).
pub fn completions(fields: &[Field]) -> J {
    let mut kinds: Vec<J> = Vec::new();
    for k in KINDS {
        if k != "element" {
            let w = if k.ends_with('s') { k.to_string() } else { format!("{k}s") };
            kinds.push(jstr(&w));
        }
    }
    kinds.push(jstr("elements"));
    let mut flds: Vec<String> = Vec::new();
    for (k, _) in BUILTIN.iter() {
        if *k != "storey" && *k != "guid" {
            flds.push((*k).to_string());
        }
    }
    for (k, _) in QUANT.iter() {
        flds.push((*k).to_string());
    }
    for f in fields {
        let g = f_group(f);
        if !g.is_empty() {
            flds.push(format!("{}.{}", g, f_label(f)));
        }
    }
    let mut seen: HashSet<String> = HashSet::new();
    let flds_j: Vec<J> = flds.into_iter().filter(|s| seen.insert(s.clone())).map(|s| J::String(s)).collect();
    let mut words: Vec<String> = CLAUSES.iter().map(|s| (*s).to_string()).collect();
    for w in ["on", "by", "desc", "asc", "and", "or", "not", "has", "contains", "starts", "is"] {
        words.push(w.to_string());
    }
    for w in AGGS {
        words.push(w.to_string());
    }
    for w in JOINS {
        words.push(w.to_string());
    }
    obj(vec![("kinds", J::Array(kinds)), ("fields", J::Array(flds_j)), ("words", J::Array(words.into_iter().map(J::String).collect()))])
}

fn csv_cell(v: &J) -> String {
    let s = match v {
        J::Null => String::new(),
        J::String(x) => x.clone(),
        J::Number(n) => num_str(n.as_f64().unwrap_or(0.0)),
        other => other.to_string(),
    };
    let mut s = s;
    let first = s.chars().next();
    let is_num = matches!(v, J::Number(_));
    if !is_num && first.is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')) {
        s = format!("'{s}");
    }
    if s.contains('"') || s.contains(',') || s.contains('\n') || s.contains('\r') || s.contains(';') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// `resultCsv(res)`: the table as CSV text (a text cell starting with = + - @ is guarded; numbers stay numbers).
pub fn result_csv(res: &J) -> String {
    let cols = res.get("columns").and_then(J::as_array).cloned().unwrap_or_default();
    let head: Vec<String> = cols.iter().map(|c| csv_cell(c.get("label").unwrap_or(&J::Null))).collect();
    let mut lines: Vec<String> = vec![head.join(",")];
    if let Some(rows) = res.get("rows").and_then(J::as_array) {
        for r in rows {
            let cells: Vec<String> = r.as_array().map(|a| a.iter().map(csv_cell).collect()).unwrap_or_default();
            lines.push(cells.join(","));
        }
    }
    format!("{}\r\n", lines.join("\r\n"))
}

/// Kept reports (the file's own copy): `CadCraft_Queries`, format `cadcraft-queries 1`.
pub const REPORTS_PSET: &str = "CadCraft_Queries";
pub const REPORTS_FORMAT: &str = "cadcraft-queries 1";
pub const MAX_REPORTS: usize = 100;
pub const MAX_TEXT: usize = 1000;
pub const MAX_NAME: usize = 80;

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub name: String,
    pub text: String,
}

fn tidy(s: &str, n: usize) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let u = c as u32;
        if u <= 0x1f || u == 0x7f {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    let collapsed: Vec<String> = out.split_whitespace().map(str::to_string).collect();
    collapsed.join(" ").chars().take(n).collect()
}

fn j_str_field(r: &J, key: &str) -> String {
    match r.get(key) {
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(0.0)),
        Some(J::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn clean_reports_val(list: &J) -> Vec<Report> {
    let arr: Option<&Vec<J>> = if let Some(a) = list.as_array() {
        Some(a)
    } else if let Some(a) = list.get("reports").and_then(J::as_array) {
        Some(a)
    } else {
        None
    };
    let Some(arr) = arr else { return Vec::new() };
    let mut out: Vec<Report> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for r in arr.iter().take(MAX_REPORTS) {
        let name = tidy(&j_str_field(r, "name"), MAX_NAME);
        let text = tidy(&j_str_field(r, "text"), MAX_TEXT);
        if name.is_empty() || text.is_empty() || seen.contains(&name.to_lowercase()) {
            continue;
        }
        seen.insert(name.to_lowercase());
        out.push(Report { name, text });
    }
    out
}

/// `cleanReports(raw)`: untrusted JSON text, report array or `{ reports }` — well-formed ones only, cut to size.
pub fn clean_reports(raw: &J) -> Vec<Report> {
    if let J::String(s) = raw {
        return match serde_json::from_str::<J>(s) {
            Ok(v) => clean_reports_val(&v),
            Err(_) => Vec::new(),
        };
    }
    clean_reports_val(raw)
}

/// `cleanReports` on a JSON text (bad JSON reads as no reports).
pub fn clean_reports_text(text: &str) -> Vec<Report> {
    match serde_json::from_str::<J>(text) {
        Ok(v) => clean_reports_val(&v),
        Err(_) => Vec::new(),
    }
}

/// `reportsJson(reports)`: the kept reports as the text the file's pset stores.
pub fn reports_json(reports: &J) -> String {
    let cleaned = clean_reports(reports);
    let arr: Vec<J> = cleaned.iter().map(|r| obj(vec![("name", jstr(&r.name)), ("text", jstr(&r.text))])).collect();
    let mut m = Map::new();
    m.insert("format".into(), jstr("cadcraft-queries"));
    m.insert("version".into(), jnum(1.0));
    m.insert("reports".into(), J::Array(arr));
    serde_json::to_string(&J::Object(m)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }

    const INDEX_JSON: &str = r#"{
      "keyBase": 1000,
      "ids": [1, 2, 3, 4, 5, 6],
      "fields": [
        {"id": "cls"}, {"id": "storey"}, {"id": "name"}, {"id": "longname"}, {"id": "type"}, {"id": "tag"}, {"id": "guid"},
        {"id": "p:Pset_WallCommon.FireRating", "group": "Pset_WallCommon", "label": "FireRating"},
        {"id": "p:Pset_DoorCommon.FireRating", "group": "Pset_DoorCommon", "label": "FireRating"},
        {"id": "p:Qto_WallBaseQuantities.NetSideArea", "group": "Qto_WallBaseQuantities", "label": "NetSideArea"},
        {"id": "p:Qto_WallBaseQuantities.NetVolume", "group": "Qto_WallBaseQuantities", "label": "NetVolume"},
        {"id": "p:Qto_WallBaseQuantities.Length", "group": "Qto_WallBaseQuantities", "label": "Length"},
        {"id": "p:Qto_SlabBaseQuantities.NetSideArea", "group": "Qto_SlabBaseQuantities", "label": "NetSideArea"},
        {"id": "p:Qto_SlabBaseQuantities.NetVolume", "group": "Qto_SlabBaseQuantities", "label": "NetVolume"},
        {"id": "p:Pset_WallCommon.Width", "group": "Pset_WallCommon", "label": "Width"},
        {"id": "p:Pset_WallCommon.Comment", "group": "Pset_WallCommon", "label": "Comment"}
      ],
      "values": {
        "cls": [[1, "IfcWall"], [2, "IfcWall"], [3, "IfcWallStandardCase"], [4, "IfcDoor"], [5, "IfcSlab"], [6, "IfcSpace"]],
        "storey": [[1, "L1"], [2, "L1"], [3, "L2"], [4, "L1"], [5, "L2"], [6, "L1"]],
        "name": [[1, "Wall A"], [2, "Wall B"], [3, "Wall C"], [4, "Door 1"], [5, "Slab 1"], [6, "Room 1"]],
        "longname": [[6, "Living"]],
        "type": [[1, "WT1"], [2, "WT1"], [3, "WT2"]],
        "tag": [[4, "D1"]],
        "guid": [[1, "g1"], [2, "g2"], [3, "g3"], [4, "g4"], [5, "g5"], [6, "g6"]],
        "p:Pset_WallCommon.FireRating": [[1, "2h"], [2, "1h"]],
        "p:Pset_DoorCommon.FireRating": [[4, "1h"]],
        "p:Qto_WallBaseQuantities.NetSideArea": [[1, 20], [2, 12], [3, 30]],
        "p:Qto_WallBaseQuantities.NetVolume": [[1, 5], [2, 3], [3, 9]],
        "p:Qto_WallBaseQuantities.Length": [[1, 10], [2, 8], [3, 15]],
        "p:Qto_SlabBaseQuantities.NetSideArea": [[5, 50]],
        "p:Qto_SlabBaseQuantities.NetVolume": [[5, 12.5]],
        "p:Pset_WallCommon.Width": [[1, 300], [2, 250], [3, 400]],
        "p:Pset_WallCommon.Comment": [[1, "fire wall"], [3, "party wall"]]
      }
    }"#;

    const SPACES_JSON: &str = r#"{
      "keyBase": 2000,
      "ids": [6],
      "fields": [],
      "values": {"name": [[6, "Room 1"]], "longname": [[6, "Living"]], "guid": [[6, "g6"]]}
    }"#;

    fn oracle() -> J {
        j(include_str!("doc_query_oracle.json"))
    }

    fn ctx_fixture(ix: &Index, spaces: &Index) -> (HashMap<u64, f64>, HashMap<u64, Vec<f64>>, HashMap<u64, Vec<f64>>) {
        let host: HashMap<u64, f64> = [(id_key(4.0), 1.0)].into_iter().collect();
        let contains: HashMap<u64, Vec<f64>> = [(id_key(1.0), vec![4.0])].into_iter().collect();
        let room: HashMap<u64, Vec<f64>> = [(id_key(1.0), vec![6.0]), (id_key(4.0), vec![6.0])].into_iter().collect();
        let _ = (ix, spaces);
        (host, contains, room)
    }

    #[test]
    fn query_kinds_parse_describe_completions_and_reports() {
        let o = oracle();
        assert_eq!(J::Array(KINDS.iter().map(|k| jstr(k)).collect()), o["KINDS"]);
        assert_eq!(J::Array(FIELD_WORDS.iter().map(|k| jstr(k)).collect()), o["FIELD_WORDS"]);
        if let Some(pairs) = o["kindOf"].as_array() {
            for p in pairs {
                let word = p.get(0).and_then(J::as_str).unwrap_or("");
                let got = match kind_of(word) {
                    None => J::Null,
                    Some(k) => {
                        let mut m = Map::new();
                        m.insert("word".into(), jstr(&k.word));
                        m.insert("prefixes".into(), J::Array(k.prefixes.iter().map(|s| jstr(s)).collect()));
                        if k.exact {
                            m.insert("exact".into(), J::Bool(true));
                        }
                        J::Object(m)
                    }
                };
                assert_eq!(got, *p.get(1).unwrap_or(&J::Null), "kindOf {word}");
            }
        }
        if let Some(parses) = o["parse"].as_object() {
            for (q, expected) in parses {
                assert_eq!(parse_result(q), *expected, "parse {q}");
            }
        }
        if let Some(descs) = o["describe"].as_object() {
            for (q, expected) in descs {
                let r = parse_result(q);
                let err = r.get("error").cloned().unwrap_or(J::Null);
                assert_eq!(describe(&err), expected.as_str().unwrap_or(""), "describe {q}");
            }
        }
        let ix = Index::from_json(&j(INDEX_JSON));
        assert_eq!(completions(&ix.fields), o["completions"]);

        // kept reports
        let raw = j_str_field(
            &J::Object({
                let mut m = Map::new();
                m.insert("x".into(), J::Null);
                m
            }),
            "x",
        );
        assert_eq!(raw, "");
        let cleaned = clean_reports_text(
            "{\"reports\":[{\"name\":\"  Big   Walls \",\"text\":\"select name from walls\"},{\"name\":\"big walls\",\"text\":\"dup\"},{\"name\":\"\",\"text\":\"x\"},{\"name\":\"ok\",\"text\":\"select 1\\n\"},{\"name\":\"c\\u00011\",\"text\":\"t\"},null]}",
        );
        let cleaned_j: Vec<J> = cleaned.iter().map(|r| json!({"name": r.name, "text": r.text})).collect();
        assert_eq!(J::Array(cleaned_j), o["reports"]["cleaned"]);
        let input = j(r#"[{"name": " My  Report ", "text": " select\nname from walls "}, {"name": "my report", "text": "skip"}]"#);
        assert_eq!(reports_json(&input), o["reports"]["json"].as_str().unwrap_or(""));
        assert!(clean_reports(&j("not json")).is_empty());
        assert_eq!(o["reports"]["bad"], j("[]"));
        assert_eq!(clean_reports(&j(r#"{"reports": [{"name": "a", "text": "b"}]}"#)), vec![Report { name: "a".into(), text: "b".into() }]);
        assert_eq!(o["reports"]["nested"][0], j(r#"{"name": "a", "text": "b"}"#));
    }

    #[test]
    fn query_run_matches_the_js_oracle() {
        let o = oracle();
        let ix = Index::from_json(&j(INDEX_JSON));
        let spaces = Index::from_json(&j(SPACES_JSON));
        let (host, contains, room) = ctx_fixture(&ix, &spaces);
        let ctx = QueryCtx {
            ix: &ix,
            unit_mm: 1000.0,
            scales: Scales::default(),
            links: QueryLinks { host: Some(&host), contains: Some(&contains), room: Some(&room) },
            spaces: Some(&spaces),
            extra: HashMap::new(),
        };
        if let Some(runs) = o["run"].as_object() {
            for (q, expected) in runs {
                let mut got = run(q, &ctx);
                if let Some(objm) = got.as_object_mut() {
                    objm.remove("ms");
                }
                assert_eq!(got, *expected, "run {q}");
            }
        }
        // unit scaling: file units in mm with a custom area scale
        let ctx2 = QueryCtx {
            ix: &ix,
            unit_mm: 1.0,
            scales: Scales { length: None, area: Some(0.000001), volume: None },
            links: QueryLinks::default(),
            spaces: None,
            extra: HashMap::new(),
        };
        let mut scaled = run("select name, area from walls where area > 15 order by area", &ctx2);
        if let Some(objm) = scaled.as_object_mut() {
            objm.remove("ms");
        }
        assert_eq!(scaled, o["runScaled"]);

        let res = run("select name, area from walls order by name", &ctx);
        assert_eq!(result_csv(&res), o["csv"].as_str().unwrap_or(""));

        // an error inside the run (column lookup) comes back as the error result and has a sentence
        let bad = run("select name from walls where nope = 1", &ctx);
        assert_eq!(bad["ok"], json!(false));
        assert_eq!(bad["error"]["code"], json!("column"));
        assert_eq!(describe(&bad["error"]), "line 1, column 30: no column or property 'nope' in this model, did you mean name, type");
        // limit/maxRows truncation
        let lim = run_opts("select name from walls order by name", &ctx, Some(1.0), MAX_ROWS);
        assert_eq!(lim["total"], json!(3));
        assert_eq!(lim["truncated"], json!(true));
        assert_eq!(lim["rows"], json!([["Wall A"]]));
        // extra quantities (x:depth: a quantity word the model has no field for)
        let xv: Vals = {
            let mut m = Vals::new();
            for (id, v) in [(1.0, 7.5), (3.0, 2.5)] {
                m.set(id_key(id), PV::Num(v));
            }
            m
        };
        let mut extra: HashMap<String, &Vals> = HashMap::new();
        extra.insert("x:depth".into(), &xv);
        let ctx3 = QueryCtx { ix: &ix, unit_mm: 1000.0, scales: Scales::default(), links: QueryLinks::default(), spaces: None, extra };
        let r3 = run("select name, depth from walls where depth > 5", &ctx3);
        assert_eq!(r3["rows"], json!([["Wall A", 7.5]]));
        // no links configured: a join on host fails
        let no_links = QueryCtx::new(&ix);
        let r4 = run("select name from walls join doors on host", &no_links);
        assert_eq!(r4["ok"], json!(false));
        assert_eq!(r4["error"]["code"], json!("links"));
        assert_eq!(r4["error"]["word"], json!("host"));
    }
}
