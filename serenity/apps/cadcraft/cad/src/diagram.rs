//! diagram.js (0.8 SU.883): text to diagram, DOM-free. Mermaid (flowchart / graph and sequenceDiagram), D2 (basics), PlantUML
//! (component and sequence subsets), CSV, draw.io XML; a layered layout with orthogonal connectors; the drawing's own objects.
//!
//! The JavaScript reads its text with regular expressions; this port has none (no regex crate in the tree), so each pattern is
//! a small hand matcher that keeps the pattern's backtracking order (the first success wins, as in the engine). The oracle
//! test (`tests/diagram_oracle.rs`) compares them with the JavaScript on many lines, hostile ones included.
//!
//! Names follow the JavaScript: `parse_diagram`, `detect_format`, `layout_graph`, `node_size`, `diagram_entities`,
//! `inflate_drawio`, `resolve_symbol`. Not ported: `drawDiagramInto` / `drawDiagramFrom` (they write into a `Doc`; the
//! entities they add are what [`diagram_entities`] returns) and the P&ID / Electrical symbol shapes (they come from the
//! add-ons through the registry; with those off, which is the registry's default, every symbol name is unknown and is counted
//! or reported in `needs` / `maybe` exactly as the JavaScript does). Differences: lengths are counted in characters, not UTF-16
//! units; a numeric entity naming a lone surrogate becomes U+FFFD; the inflated draw.io text is limited to 32 MiB.
// Indices are into arrays built to the same length in the same function (the layout's node / layer tables) or checked first; the
// float-to-index casts are on small counts.
#![allow(clippy::indexing_slicing, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_possible_wrap)]

use crate::js::{self, hypot, is_ws, trim, trim_start};
use std::collections::HashMap;

pub const MAX_NODES: usize = 400;
pub const MAX_EDGES: usize = 1200;
pub const MAX_NAME: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct BoxR {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub shape: String,
    pub group: Option<String>,
    pub sym: Option<String>,
    pub bx: Option<BoxR>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: String,
    pub arrow: String,
    pub dashed: bool,
    pub via: Vec<(f64, f64)>,
    pub ortho: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: String,
    pub label: String,
    pub parent: Option<String>,
    pub bx: Option<BoxR>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    pub dir: String,
    pub drawio: bool,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
    pub sequence: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagError {
    TooMany,
    Compressed,
    /// the JavaScript throws a TypeError here (a PlantUML name that cleans to nothing)
    Internal,
}
impl DiagError {
    pub fn code(self) -> &'static str {
        match self {
            DiagError::TooMany => "too_many",
            DiagError::Compressed => "compressed",
            DiagError::Internal => "internal",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Parsed {
    Ok { format: String, graph: Graph, skipped: usize, needs: Vec<String>, maybe: bool },
    Fail { error: String, format: Option<String> },
}

fn slice_name(s: &str) -> String {
    js::slice16(s, MAX_NAME)
}

/// The text a name or label is made of: `<br>` and `\n` become line breaks, one quote at each end goes, trimmed, 200 long.
pub fn clean(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut a = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '<' && i + 2 < c.len() && c[i + 1].eq_ignore_ascii_case(&'b') && c[i + 2].eq_ignore_ascii_case(&'r') {
            let mut j = i + 3;
            while j < c.len() && is_ws(c[j]) {
                j += 1;
            }
            if j < c.len() && c[j] == '/' {
                j += 1;
            }
            if j < c.len() && c[j] == '>' {
                a.push('\n');
                i = j + 1;
                continue;
            }
        }
        a.push(c[i]);
        i += 1;
    }
    let a = a.replace("\\n", "\n");
    let mut chars: Vec<char> = a.chars().collect();
    let q = |c: char| c == '"' || c == '\'' || c == '`';
    if chars.first().is_some_and(|c| q(*c)) {
        chars.remove(0);
    }
    if chars.last().is_some_and(|c| q(*c)) {
        chars.pop();
    }
    let s: String = chars.into_iter().collect();
    slice_name(trim(&s))
}

struct Builder {
    needs: Vec<String>,
    maybe: bool,
    nodes: Vec<Node>,
    index: HashMap<String, usize>,
    edges: Vec<Edge>,
    dir: String,
    groups: Vec<Group>,
    stack: Vec<String>,
    sequence: bool,
    drawio: bool,
}
struct EdgeOpts<'a> {
    label: Option<&'a str>,
    arrow: &'a str,
    dashed: bool,
}
impl Builder {
    fn new() -> Self {
        Builder {
            needs: Vec::new(),
            maybe: false,
            nodes: Vec::new(),
            index: HashMap::new(),
            edges: Vec::new(),
            dir: "TB".into(),
            groups: Vec::new(),
            stack: Vec::new(),
            sequence: false,
            drawio: false,
        }
    }
    /// `node(id, label, shape)`: the node's index (None when the id is empty).
    fn node(&mut self, id: &str, label: Option<&str>, shape: Option<&str>) -> Result<Option<usize>, DiagError> {
        let id = slice_name(trim(id));
        if id.is_empty() {
            return Ok(None);
        }
        let at = if let Some(i) = self.index.get(&id) {
            *i
        } else {
            if self.nodes.len() >= MAX_NODES {
                return Err(DiagError::TooMany);
            }
            self.nodes.push(Node { id: id.clone(), label: id.clone(), shape: "rect".into(), group: None, sym: None, bx: None });
            self.index.insert(id, self.nodes.len() - 1);
            self.nodes.len() - 1
        };
        let top = self.stack.last().cloned();
        let n = &mut self.nodes[at];
        if let Some(l) = label
            && !l.is_empty()
        {
            let c = clean(l);
            if !c.is_empty() {
                n.label = c;
            }
        }
        if let Some(s) = shape
            && !s.is_empty()
        {
            n.shape = s.into();
        }
        if top.is_some() && n.group.is_none() {
            n.group = top;
        }
        Ok(Some(at))
    }
    fn group(&mut self, id: Option<&str>, label: Option<&str>) -> Result<(), DiagError> {
        let id = slice_name(trim(id.unwrap_or("undefined")));
        let id = if id.is_empty() { format!("group{}", self.groups.len() + 1) } else { id };
        if self.groups.len() >= MAX_NODES {
            return Err(DiagError::TooMany);
        }
        let l = label.filter(|l| !l.is_empty()).unwrap_or(&id);
        let l = clean(l);
        let label = if l.is_empty() { id.clone() } else { l };
        self.groups.push(Group { id: id.clone(), label, parent: self.stack.last().cloned(), bx: None });
        self.stack.push(id);
        Ok(())
    }
    /// With no symbol set on (the add-ons off), no name resolves: a `pid:` / `el:` prefix is reported in `needs`, a bare name sets `maybe`.
    fn symbol(&mut self, _id: &str, name: &str) -> bool {
        let lower = trim(name).to_lowercase();
        let pre = if lower.starts_with("pid:") {
            Some("pid")
        } else if lower.starts_with("el:") {
            Some("el")
        } else {
            None
        };
        if let Some(p) = pre {
            if !self.needs.iter().any(|x| x == p) {
                self.needs.push(p.into());
            }
        } else if !trim(name).is_empty() {
            self.maybe = true;
        }
        false
    }
    fn edge(&mut self, from: &str, to: &str, o: EdgeOpts) -> Result<(), DiagError> {
        if self.edges.len() >= MAX_EDGES {
            return Err(DiagError::TooMany);
        }
        self.edges.push(Edge {
            from: from.into(),
            to: to.into(),
            label: o.label.filter(|l| !l.is_empty()).map_or_else(String::new, clean),
            arrow: o.arrow.into(),
            dashed: o.dashed,
            via: Vec::new(),
            ortho: false,
        });
        Ok(())
    }
    fn graph(self) -> Graph {
        Graph { dir: self.dir, drawio: self.drawio, nodes: self.nodes, edges: self.edges, groups: self.groups, sequence: self.sequence }
    }
}

/// `resolveSymbol`: with the add-ons off (the registry's default) nothing resolves.
pub fn resolve_symbol(_name: &str) -> Option<String> {
    None
}

// ---- small matching helpers ----

fn is_w(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
/// JS `\b` after a keyword that ends in a word character: the next character is not a word character.
fn word_end(c: &[char], at: usize) -> bool {
    at >= c.len() || !is_w(c[at])
}
/// Does `c` start with `kw` (any case) followed by a word boundary? -> the keyword's length.
fn kw_at(c: &[char], kw: &str) -> Option<usize> {
    let k: Vec<char> = kw.chars().collect();
    if c.len() < k.len() || !c.iter().zip(&k).all(|(a, b)| a.eq_ignore_ascii_case(b)) {
        return None;
    }
    if word_end(c, k.len()) { Some(k.len()) } else { None }
}
fn starts_ci(c: &[char], p: &str) -> bool {
    let k: Vec<char> = p.chars().collect();
    c.len() >= k.len() && c.iter().zip(&k).all(|(a, b)| a.eq_ignore_ascii_case(b))
}
fn skip_ws(c: &[char], mut i: usize) -> usize {
    while i < c.len() && is_ws(c[i]) {
        i += 1;
    }
    i
}
fn collect(c: &[char]) -> String {
    c.iter().collect()
}
/// `text.split(/\r?\n/)`
fn split_nl(text: &str) -> Vec<&str> {
    let parts: Vec<&str> = text.split('\n').collect();
    let n = parts.len();
    parts.into_iter().enumerate().map(|(i, p)| if i + 1 < n { p.strip_suffix('\r').unwrap_or(p) } else { p }).collect()
}
fn is_id_char(c: char) -> bool {
    is_w(c) || ('\u{C0}'..='\u{FFFF}').contains(&c)
}
fn is_sym_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-')
}
fn is_line_term(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

// ---- Mermaid ----

/// The first `needle` at or after `from` (char indices).
fn find_seq(c: &[char], from: usize, needle: &str) -> Option<usize> {
    let n: Vec<char> = needle.chars().collect();
    if c.len() < n.len() {
        return None;
    }
    (from..=c.len() - n.len()).find(|&i| c[i..i + n.len()] == n[..])
}

/// `M_NODE`: id, then an optional bracketed text, then an optional `:::symbol`. -> (id, bracket, symbol, length consumed)
fn m_node(c: &[char]) -> Option<(String, Option<String>, Option<String>, usize)> {
    let mut i = skip_ws(c, 0);
    let s = i;
    while i < c.len() && is_id_char(c[i]) {
        i += 1;
    }
    if i == s {
        return None;
    }
    let id = collect(&c[s..i]);
    i = skip_ws(c, i);
    let alts: [(&str, &str, usize); 9] = [
        ("((", "))", 2),
        ("([", "])", 2),
        ("[[", "]]", 2),
        ("[(", ")]", 2),
        ("{{", "}}", 2),
        ("[", "]", 1),
        ("(", ")", 1),
        ("{", "}", 1),
        (">", "]", 1),
    ];
    let mut open = None;
    for (o, cl, ol) in alts {
        if starts_ci(&c[i..], o)
            && let Some(e) = find_seq(c, i + ol, cl)
        {
            open = Some(collect(&c[i..e + cl.chars().count()]));
            i = e + cl.chars().count();
            break;
        }
    }
    let mut sym = None;
    if c.len() >= i + 3 && c[i..i + 3] == [':', ':', ':'] {
        let mut j = i + 3;
        while j < c.len() && is_sym_char(c[j]) {
            j += 1;
        }
        if j > i + 3 {
            sym = Some(collect(&c[i + 3..j]));
            i = j;
        }
    }
    Some((id, open, sym, i))
}
fn m_shape(open: Option<&str>) -> (String, &'static str) {
    let Some(open) = open else { return (String::new(), "rect") };
    let o = trim(open);
    let c: Vec<char> = o.chars().collect();
    let strip = |a: usize, b: usize| -> String { if c.len() >= a + b { collect(&c[a..c.len() - b]) } else { String::new() } };
    if o.starts_with("((") || o.starts_with("([") {
        return (strip(2, 2), "round");
    }
    if o.starts_with("[(") || o.starts_with("[[") || o.starts_with("{{") {
        return (strip(2, 2), "rect");
    }
    if o.starts_with('{') {
        return (strip(1, 1), "diamond");
    }
    if o.starts_with('(') {
        return (strip(1, 1), "round");
    }
    (strip(1, 1), "rect")
}

struct ArrowM {
    len: usize,
    lt: bool,
    g2: Option<String>,
    g3: Option<String>,
    g4: String,
    g5: Option<String>,
}
/// `M_ARROW`'s end token at `p`: the longest alternative that matches (the order of the alternatives decides).
fn m_arrow_end(c: &[char], p: usize) -> Option<usize> {
    let run = |ch: char, from: usize| -> usize {
        let mut i = from;
        while i < c.len() && c[i] == ch {
            i += 1;
        }
        i
    };
    // -{2,}>
    let d = run('-', p);
    if d - p >= 2 && d < c.len() && c[d] == '>' {
        return Some(d + 1);
    }
    let e = run('=', p);
    if e - p >= 2 && e < c.len() && c[e] == '>' {
        return Some(e + 1);
    }
    // -\.+->
    if p < c.len() && c[p] == '-' {
        let dots = run('.', p + 1);
        if dots > p + 1 && dots + 1 < c.len() && c[dots] == '-' && c[dots + 1] == '>' {
            return Some(dots + 2);
        }
    }
    // -{2,}[xo]
    if d - p >= 2 && d < c.len() && (c[d] == 'x' || c[d] == 'o') {
        return Some(d + 1);
    }
    if d - p >= 3 {
        return Some(d);
    }
    if e - p >= 3 {
        return Some(e);
    }
    if p < c.len() && c[p] == '-' {
        let dots = run('.', p + 1);
        if dots > p + 1 && dots < c.len() && c[dots] == '-' {
            return Some(dots + 1);
        }
    }
    if c.len() >= p + 3 && c[p..p + 3] == ['~', '~', '~'] {
        return Some(p + 3);
    }
    None
}
fn m_arrow(c: &[char]) -> Option<ArrowM> {
    let mut p = skip_ws(c, 0);
    let lt = p < c.len() && c[p] == '<';
    if lt {
        p += 1;
    }
    let tail = |q: usize| -> (usize, Option<String>) {
        // (?:\|([^|]*)\|)?
        if q < c.len()
            && c[q] == '|'
            && let Some(e) = (q + 1..c.len()).find(|&i| c[i] == '|')
        {
            return (e + 1, Some(collect(&c[q + 1..e])));
        }
        (q, None)
    };
    // with the start token
    let run = |ch: char, from: usize| -> usize {
        let mut i = from;
        while i < c.len() && c[i] == ch {
            i += 1;
        }
        i
    };
    let mut g2s: Vec<usize> = Vec::new();
    let d = run('-', p);
    for n in (2..=d - p).rev() {
        g2s.push(p + n);
    }
    let e = run('=', p);
    for n in (2..=e - p).rev() {
        g2s.push(p + n);
    }
    if p < c.len() && c[p] == '-' {
        let dots = run('.', p + 1);
        for k in (p + 2..=dots).rev() {
            if k < c.len() && c[k] == '-' {
                g2s.push(k + 1);
            }
            g2s.push(k);
        }
    }
    if p < c.len() && c[p] == '.' {
        let m = run('-', p + 1);
        for k in (p + 2..=m).rev() {
            g2s.push(k);
        }
    }
    for g2e in g2s {
        let tok = collect(&c[p..g2e]);
        // text: \s*([^-=.<>|][^|]*?)\s*
        let ws0 = skip_ws(c, g2e);
        let mut wslens: Vec<usize> = (g2e..=ws0).rev().collect();
        wslens.dedup();
        for t0 in wslens {
            if t0 < c.len() && !matches!(c[t0], '-' | '=' | '.' | '<' | '>' | '|') {
                let mut te = t0 + 1;
                loop {
                    // the text is c[t0..te]; then \s* greedy (backtracking), then the end token
                    let wsend = skip_ws(c, te);
                    for q in (te..=wsend).rev() {
                        if let Some(end) = m_arrow_end(c, q) {
                            let (len, g5) = tail(end);
                            return Some(ArrowM { len, lt, g2: Some(tok), g3: Some(collect(&c[t0..te])), g4: collect(&c[q..end]), g5 });
                        }
                    }
                    if te >= c.len() || c[te] == '|' {
                        break;
                    }
                    te += 1;
                }
            }
        }
        if let Some(end) = m_arrow_end(c, g2e) {
            let (len, g5) = tail(end);
            return Some(ArrowM { len, lt, g2: Some(tok), g3: None, g4: collect(&c[g2e..end]), g5 });
        }
    }
    let end = m_arrow_end(c, p)?;
    let (len, g5) = tail(end);
    Some(ArrowM { len, lt, g2: None, g3: None, g4: collect(&c[p..end]), g5 })
}

fn mermaid_head(raw: &[char]) -> Option<String> {
    let name = if starts_ci(raw, "flowchart") {
        9
    } else if starts_ci(raw, "graph") {
        5
    } else {
        return None;
    };
    let mut bases = Vec::new();
    if starts_ci(&raw[name..], "-elk") {
        bases.push(name + 4);
    }
    bases.push(name);
    for base in bases {
        let ws = skip_ws(raw, base);
        for w in (base..=ws).rev() {
            if w + 2 <= raw.len() {
                let d = collect(&raw[w..w + 2]).to_uppercase();
                if matches!(d.as_str(), "TD" | "TB" | "BT" | "LR" | "RL") && word_end(raw, w + 2) {
                    return Some(d);
                }
            }
            let before = if w > 0 { is_w(raw[w - 1]) } else { false };
            let after = w < raw.len() && is_w(raw[w]);
            if before != after {
                return Some(String::new());
            }
        }
    }
    None
}

fn subgraph_parts(raw: &str) -> Option<(Option<String>, Option<String>)> {
    // /^subgraph\s+(?:([^\s\[]+)\s*)?(?:\[\s*"?(.*?)"?\s*\])?\s*$/i
    let c: Vec<char> = raw.chars().collect();
    let k = 8;
    if !starts_ci(&c, "subgraph") || k >= c.len() || !is_ws(c[k]) {
        return None;
    }
    let mut i = skip_ws(&c, k);
    let s = i;
    while i < c.len() && !is_ws(c[i]) && c[i] != '[' {
        i += 1;
    }
    let g1 = if i > s { Some(collect(&c[s..i])) } else { None };
    i = skip_ws(&c, i);
    if i >= c.len() {
        return Some((g1, None));
    }
    if c[i] != '[' || *c.last()? != ']' || c.len() < i + 2 {
        return None;
    }
    let inner = &c[i + 1..c.len() - 1];
    let mut a = skip_ws(inner, 0);
    if a < inner.len() && inner[a] == '"' {
        a += 1;
    }
    let body = &inner[a.min(inner.len())..];
    let mut end = body.len();
    while end > 0 && is_ws(body[end - 1]) {
        end -= 1;
    }
    if end > 0 && body[end - 1] == '"' {
        end -= 1;
    }
    Some((g1, Some(collect(&body[..end]))))
}

fn parse_mermaid(text: &str, b: &mut Builder) -> Result<usize, DiagError> {
    let mut notes = 0;
    let text = text.replace("\r\n", "\n");
    let mut started = false;
    for line in text.split(['\n', ';']) {
        let mut raw_s = line.to_string();
        // raw.replace(/%%.*$/, '')
        {
            let cs: Vec<char> = raw_s.chars().collect();
            let mut i = 0;
            while i + 1 < cs.len() {
                if cs[i] == '%' && cs[i + 1] == '%' && !cs[i + 2..].iter().any(|c| is_line_term(*c)) {
                    raw_s = collect(&cs[..i]);
                    break;
                }
                i += 1;
            }
        }
        let raw = trim(&raw_s);
        if raw.is_empty() {
            continue;
        }
        let rc: Vec<char> = raw.chars().collect();
        if let Some(d) = mermaid_head(&rc) {
            started = true;
            let d = if d.is_empty() { "TB".to_string() } else { d };
            b.dir = if d == "TD" { "TB".into() } else { d };
            continue;
        }
        if !started {
            continue;
        }
        if kw_at(&rc, "subgraph").is_some() {
            let whole = trim_start(&raw["subgraph".len()..]).to_string();
            match subgraph_parts(raw) {
                Some((g1, g2)) if g1.as_ref().is_some_and(|s| !s.is_empty()) || g2.as_ref().is_some_and(|s| !s.is_empty()) => {
                    let g1 = g1.filter(|s| !s.is_empty());
                    let g2 = g2.filter(|s| !s.is_empty());
                    let id = g1.clone().or(g2.clone());
                    let label = g2.or(g1);
                    b.group(id.as_deref(), label.as_deref())?;
                }
                _ => b.group(if whole.is_empty() { None } else { Some(&whole) }, Some(&whole))?,
            }
            continue;
        }
        if kw_at(&rc, "end").is_some() && rc.len() == 3 {
            b.stack.pop();
            continue;
        }
        if let Some(k) = kw_at(&rc, "class")
            && k < rc.len()
            && is_ws(rc[k])
        {
            let parts: Vec<&str> = raw["class".len()..].split(is_ws).filter(|s| !s.is_empty()).collect();
            if parts.len() == 2 && parts[1].chars().all(is_sym_char) {
                let mut hit = false;
                for id in parts[0].split(',') {
                    hit = b.symbol(id, parts[1]) || hit;
                }
                if !hit {
                    notes += 1;
                }
                continue;
            }
        }
        if ["classDef", "class", "style", "linkStyle", "click", "direction", "accTitle", "accDescr"].iter().any(|k| kw_at(&rc, k).is_some())
        {
            notes += 1;
            continue;
        }
        // a statement: node (arrow node)*, nodes may be groups joined by &
        let mut rest: Vec<char> = rc.clone();
        fn take(b: &mut Builder, rest: &mut Vec<char>) -> Result<Option<Vec<usize>>, DiagError> {
            let mut group = Vec::new();
            loop {
                let Some((id, open, sym, len)) = m_node(rest) else { return Ok(None) };
                let (lab, shape) = m_shape(open.as_deref());
                let n = b.node(&id, if lab.is_empty() { None } else { Some(&lab) }, if open.is_some() { Some(shape) } else { None })?;
                if let Some(s) = sym {
                    b.symbol(&id, &s);
                }
                if let Some(n) = n {
                    group.push(n);
                }
                *rest = rest[len..].to_vec();
                let w = skip_ws(rest, 0);
                if w < rest.len() && rest[w] == '&' {
                    let w2 = skip_ws(rest, w + 1);
                    *rest = rest[w2..].to_vec();
                } else {
                    return Ok(Some(group));
                }
            }
        }
        let mut prev = take(b, &mut rest)?;
        while let Some(pv) = prev.clone() {
            if trim(&collect(&rest)).is_empty() {
                break;
            }
            let Some(a) = m_arrow(&rest) else {
                notes += 1;
                break;
            };
            rest = rest[a.len..].to_vec();
            let line = a.g4.clone();
            let label = a.g5.clone().or(a.g3.clone());
            let Some(next) = take(b, &mut rest)? else {
                notes += 1;
                break;
            };
            let dashed = a.g2.as_deref().is_some_and(|g| g.contains("-.") || g.contains(".-")) || line.contains("-.");
            let lc: Vec<char> = line.chars().collect();
            let starts_arrow = {
                let mut i = 0;
                while i < lc.len() && (lc[i] == '=' || lc[i] == '-') {
                    i += 1;
                }
                i > 0 && i < lc.len() && lc[i] == '>'
            };
            let ends_dot = {
                let n = lc.len();
                n >= 4 && lc[n - 1] == '>' && lc[n - 2] == '-' && lc[n - 3] == '.' && {
                    let mut i = n - 3;
                    while i > 0 && lc[i - 1] == '.' {
                        i -= 1;
                    }
                    i > 0 && lc[i - 1] == '-'
                }
            };
            let arrow = if starts_arrow || ends_dot {
                if a.lt { "both" } else { "end" }
            } else if a.lt {
                "start"
            } else if line.ends_with('x') || line.ends_with('o') {
                "end"
            } else {
                "none"
            };
            for f in &pv {
                for t in &next {
                    let (fid, tid) = (b.nodes[*f].id.clone(), b.nodes[*t].id.clone());
                    b.edge(&fid, &tid, EdgeOpts { label: label.as_deref(), arrow, dashed })?;
                }
            }
            prev = Some(next);
        }
    }
    Ok(notes)
}

// ---- D2 ----

fn d2_split(s: &str) -> (Vec<String>, Vec<String>) {
    let c: Vec<char> = s.chars().collect();
    let (mut out, mut arrows) = (Vec::new(), Vec::new());
    let mut cur = String::new();
    let mut q: Option<char> = None;
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if let Some(qq) = q {
            cur.push(ch);
            if ch == qq {
                q = None;
            }
            i += 1;
            continue;
        }
        if ch == '"' || ch == '\'' {
            q = Some(ch);
            cur.push(ch);
            i += 1;
            continue;
        }
        let rest = &c[i..];
        let tok = if rest.starts_with(&['<', '-', '>']) {
            Some("<->")
        } else if rest.starts_with(&['-', '>']) {
            Some("->")
        } else if rest.starts_with(&['<', '-']) {
            Some("<-")
        } else if rest.starts_with(&['-', '-']) {
            Some("--")
        } else {
            None
        };
        if let Some(t) = tok {
            out.push(std::mem::take(&mut cur));
            arrows.push(t.to_string());
            i += t.len();
            continue;
        }
        cur.push(ch);
        i += 1;
    }
    out.push(cur);
    (out, arrows)
}
/// The leading name of a D2 line: ("..." | '...' | plain up to one of `excl`), tried in that order. -> (name, rest after it)
fn d2_ids<'a>(raw: &'a str, excl: &[char]) -> Vec<(String, &'a str)> {
    let mut v = Vec::new();
    for q in ['"', '\''] {
        if raw.starts_with(q)
            && let Some(e) = raw[1..].find(q)
        {
            v.push((raw[..e + 2].to_string(), &raw[e + 2..]));
        }
    }
    let end = raw.find(|c: char| excl.contains(&c)).unwrap_or(raw.len());
    let id = raw[..end].trim_end_matches(is_ws);
    if !id.is_empty() {
        v.push((id.to_string(), &raw[end..]));
    }
    v
}
fn sym_token(s: &str) -> Option<(&str, &str)> {
    let end = s.find(|c: char| !(is_w(c) || matches!(c, ':' | '.' | '-'))).unwrap_or(s.len());
    if end == 0 { None } else { Some((&s[..end], &s[end..])) }
}
/// `{ shape: x }` forms: -> (id, label, symbol)
fn d2_shape_line(raw: &str) -> Option<(String, String, String)> {
    for (id, rest) in d2_ids(raw, &[':', '.', '{']) {
        let r = trim_start(rest);
        if let Some(r) = r.strip_prefix(':') {
            let r = trim_start(r);
            if let Some(bi) = r.find('{') {
                let label = trim(r[..bi].trim_end_matches(is_ws)).to_string();
                let after = trim_start(&r[bi + 1..]);
                if let Some(a) = after.strip_prefix("shape") {
                    let a = trim_start(a);
                    if let Some(a) = a.strip_prefix(':') {
                        let a = trim_start(a);
                        if let Some((sym, tail)) = sym_token(a) {
                            let t = trim_start(tail);
                            let t = t.strip_prefix(';').unwrap_or(t);
                            let t = trim_start(t);
                            if let Some(t) = t.strip_prefix('}')
                                && trim(t).is_empty()
                            {
                                return Some((id, label, sym.to_string()));
                            }
                        }
                    }
                }
            }
        }
    }
    for (id, rest) in d2_ids(raw, &[':', '.', '{']) {
        if let Some(r) = rest.strip_prefix(".shape") {
            let r = trim_start(r);
            if let Some(r) = r.strip_prefix(':') {
                let r = trim_start(r);
                if let Some((sym, tail)) = sym_token(r)
                    && trim(tail).is_empty()
                {
                    return Some((id, String::new(), sym.to_string()));
                }
            }
        }
    }
    None
}
fn parse_d2(text: &str, b: &mut Builder) -> Result<usize, DiagError> {
    let (mut notes, mut depth) = (0usize, 0i64);
    for line in split_nl(text) {
        // raw.replace(/(^|\s)#.*$/, '')
        let cs: Vec<char> = line.chars().collect();
        let mut cut = None;
        for i in 0..cs.len() {
            if cs[i] == '#' && (i == 0 || is_ws(cs[i - 1])) {
                cut = Some(if i == 0 { 0 } else { i - 1 });
                break;
            }
        }
        let owned = match cut {
            Some(k) => collect(&cs[..k]),
            None => line.to_string(),
        };
        let mut raw = trim(&owned).to_string();
        if raw.is_empty() {
            continue;
        }
        let open = raw.matches('{').count() as i64;
        let close = raw.matches('}').count() as i64;
        if depth == 0
            && let Some((id, label, sym)) = d2_shape_line(&raw)
        {
            let id = clean(&id);
            b.node(&id, if label.is_empty() { None } else { Some(&label) }, None)?;
            if !b.symbol(&id, &sym) {
                notes += 1;
            }
            continue;
        }
        if depth > 0 || open > 0 {
            depth += open - close;
            if depth < 0 {
                depth = 0;
            }
            notes += 1;
            let head = raw.split('{').next().unwrap_or("").to_string();
            let has_arrow = head.contains("->") || head.contains("<-") || head.contains("--");
            let has_key = raw.find(':').is_some_and(|q| q > 0 && !raw[..q].contains('{'));
            if !has_arrow && !has_key {
                continue;
            }
            if depth > 0 && open == 0 {
                continue;
            }
            raw = trim(&head).to_string();
            if raw.is_empty() {
                continue;
            }
        }
        let rc: Vec<char> = raw.chars().collect();
        if let Some(k) = kw_at(&rc, "direction") {
            let r = trim_start(&raw[k..]);
            if let Some(r) = r.strip_prefix(':') {
                let r: Vec<char> = trim_start(r).chars().collect();
                let dirs = [("right", "LR"), ("left", "RL"), ("down", "TB"), ("up", "BT")];
                if let Some((_, d)) = dirs.iter().find(|(w, _)| kw_at(&r, w).is_some()) {
                    b.dir = (*d).into();
                    continue;
                }
            }
        }
        let (out, arrows) = d2_split(&raw);
        if !arrows.is_empty() {
            let mut out = out;
            let last = out.last().cloned().unwrap_or_default();
            let (label, newlast) = match last.find(':') {
                Some(q) => (trim_start(&last[q + 1..]).to_string(), last[..q].trim_end_matches(is_ws).to_string()),
                None => (String::new(), last.clone()),
            };
            if let Some(l) = out.last_mut() {
                *l = newlast;
            }
            let ids: Vec<String> = out.iter().map(|x| clean(x)).collect();
            for id in &ids {
                if !id.is_empty() {
                    b.node(id, None, None)?;
                }
            }
            for (i, a) in arrows.iter().enumerate() {
                if ids[i].is_empty() || ids[i + 1].is_empty() {
                    notes += 1;
                    continue;
                }
                let rev = a == "<-";
                let (f, t) = if rev { (&ids[i + 1], &ids[i]) } else { (&ids[i], &ids[i + 1]) };
                let arrow = if a == "--" {
                    "none"
                } else if a == "<->" {
                    "both"
                } else {
                    "end"
                };
                b.edge(f, t, EdgeOpts { label: if i == arrows.len() - 1 { Some(&label) } else { None }, arrow, dashed: false })?;
            }
            continue;
        }
        let mut done = false;
        for (id, rest) in d2_ids(&raw, &[':', '.']) {
            let r = trim_start(rest);
            if let Some(r) = r.strip_prefix(':') {
                let val = trim_start(r);
                let key = id.to_lowercase();
                if ["shape", "style", "label", "near", "icon", "link", "tooltip"].contains(&key.as_str()) {
                    notes += 1;
                } else {
                    b.node(&clean(&id), if val.is_empty() { None } else { Some(val) }, None)?;
                }
                done = true;
                break;
            }
        }
        if done {
            continue;
        }
        if !raw.contains(':') && !raw.contains('.') {
            b.node(&clean(&raw), None, None)?;
            continue;
        }
        notes += 1;
    }
    Ok(notes)
}

// ---- PlantUML ----

fn stereotype(raw: &str) -> Option<(String, String)> {
    // /\s*<<\s*([\w:.-]+)\s*>>\s*$/ : -> (name, the text before the match)
    let c: Vec<char> = raw.chars().collect();
    for i in 0..c.len().saturating_sub(1) {
        if c[i] == '<' && c[i + 1] == '<' {
            let mut j = skip_ws(&c, i + 2);
            let s = j;
            while j < c.len() && (is_w(c[j]) || matches!(c[j], ':' | '.' | '-')) {
                j += 1;
            }
            if j == s {
                continue;
            }
            let name = collect(&c[s..j]);
            j = skip_ws(&c, j);
            if j + 1 < c.len() && c[j] == '>' && c[j + 1] == '>' && skip_ws(&c, j + 2) == c.len() {
                let mut st = i;
                while st > 0 && is_ws(c[st - 1]) {
                    st -= 1;
                }
                return Some((name, collect(&c[..st])));
            }
        }
    }
    None
}
const PLANT_KW: [&str; 21] = [
    "component",
    "node",
    "database",
    "cloud",
    "actor",
    "rectangle",
    "usecase",
    "interface",
    "artifact",
    "queue",
    "storage",
    "boundary",
    "control",
    "entity",
    "file",
    "folder",
    "card",
    "agent",
    "stack",
    "person",
    "collections",
];
/// `^(kw)\s+(name)(?:\s+as\s+(alias))?\s*$` -> (kw, name, alias)
fn plant_decl(raw: &str) -> Option<(String, String, Option<String>)> {
    let c: Vec<char> = raw.chars().collect();
    let k = c.iter().position(|ch| is_ws(*ch))?;
    let kw = collect(&c[..k]);
    if !PLANT_KW.iter().any(|p| p.eq_ignore_ascii_case(&kw)) {
        return None;
    }
    let s = skip_ws(&c, k);
    let tail_ok = |from: usize| -> Option<Option<String>> {
        let t = collect(&c[from..]);
        if trim(&t).is_empty() {
            return Some(None);
        }
        let tc: Vec<char> = t.chars().collect();
        if tc.is_empty() || !is_ws(tc[0]) {
            return None;
        }
        let a = skip_ws(&tc, 0);
        if tc.len() >= a + 2
            && tc[a].eq_ignore_ascii_case(&'a')
            && tc[a + 1].eq_ignore_ascii_case(&'s')
            && a + 2 < tc.len()
            && is_ws(tc[a + 2])
        {
            let w = skip_ws(&tc, a + 2);
            let rest = collect(&tc[w..]);
            let word = trim(&rest);
            if !word.is_empty() && !word.chars().any(is_ws) {
                return Some(Some(word.to_string()));
            }
        }
        None
    };
    // "quoted"
    if s < c.len()
        && c[s] == '"'
        && let Some(e) = (s + 2..c.len()).find(|&i| c[i] == '"')
        && c[s + 1] != '"'
        && let Some(al) = tail_ok(e + 1)
    {
        return Some((kw, collect(&c[s..=e]), al));
    }
    if s < c.len()
        && c[s] == '['
        && let Some(e) = (s + 2..c.len()).find(|&i| c[i] == ']')
        && c[s + 1] != ']'
        && let Some(al) = tail_ok(e + 1)
    {
        return Some((kw, collect(&c[s..=e]), al));
    }
    let mut e = s;
    while e < c.len() && !is_ws(c[e]) {
        e += 1;
    }
    if e > s
        && let Some(al) = tail_ok(e)
    {
        return Some((kw, collect(&c[s..e]), al));
    }
    None
}
/// The arrow of a PlantUML link: every end position of `[<o*x]?[-.]+(\[[^\]]*\])?[-.]*[>ox*]?` from `j`, best first.
fn plant_arrow_ends(c: &[char], j: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let n = c.len();
    let dashdot = |ch: char| ch == '-' || ch == '.';
    let mut starts = Vec::new();
    if j < n && matches!(c[j], '<' | 'o' | '*' | 'x') {
        starts.push(j + 1);
    }
    starts.push(j);
    for s in starts {
        let mut r1 = s;
        while r1 < n && dashdot(c[r1]) {
            r1 += 1;
        }
        let mut e1 = r1;
        while e1 > s {
            let mut opts = Vec::new();
            if e1 < n && c[e1] == '[' {
                if let Some(cl) = (e1 + 1..n).find(|&i| c[i] == ']') {
                    opts.push(cl + 1);
                }
            }
            opts.push(e1);
            for p in opts {
                let mut r2 = p;
                while r2 < n && dashdot(c[r2]) {
                    r2 += 1;
                }
                let mut e2 = r2;
                loop {
                    if e2 < n && matches!(c[e2], '>' | 'o' | 'x' | '*') {
                        out.push(e2 + 1);
                    }
                    out.push(e2);
                    if e2 == p {
                        break;
                    }
                    e2 -= 1;
                }
            }
            e1 -= 1;
        }
    }
    out
}
/// `^(.+?)\s+(arrow)\s+(.+?)(?:\s*:\s*(.*))?$` -> (left, arrow, right, label)
fn plant_edge(raw: &str) -> Option<(String, String, String, Option<String>)> {
    let c: Vec<char> = raw.chars().collect();
    let n = c.len();
    for i in 1..n {
        if !is_ws(c[i]) {
            continue;
        }
        let j = skip_ws(&c, i);
        if j >= n {
            break;
        }
        for e in plant_arrow_ends(&c, j) {
            if e >= n || !is_ws(c[e]) {
                continue;
            }
            let rs = skip_ws(&c, e);
            if rs >= n {
                continue;
            }
            let rest = &c[rs..];
            let q = (1..rest.len()).find(|&q| rest[q] == ':');
            let (r, label) = match q {
                Some(q) => {
                    let mut k = q;
                    while k > 1 && is_ws(rest[k - 1]) {
                        k -= 1;
                    }
                    (collect(&rest[..k]), Some(collect(&rest[skip_ws(rest, q + 1)..])))
                }
                None => (collect(rest), None),
            };
            return Some((collect(&c[..i]), collect(&c[j..e]), r, label));
        }
    }
    None
}
fn parse_plant(text: &str, b: &mut Builder) -> Result<usize, DiagError> {
    let mut notes = 0;
    let tl: Vec<char> = text.chars().collect();
    let mut on = !(0..tl.len()).any(|i| starts_ci(&tl[i..], "@startuml"));
    let mut in_note = false;
    let mut alias: HashMap<String, String> = HashMap::new();
    fn node_id(b: &mut Builder, id: &str, label: Option<&str>, shape: &str) -> Result<String, DiagError> {
        match b.node(id, label, Some(shape))? {
            Some(i) => Ok(b.nodes[i].id.clone()),
            None => Err(DiagError::Internal),
        }
    }
    for line in split_nl(text) {
        let l = trim(line);
        // raw.replace(/^\s*'.*$/, '')
        let owned = if trim_start(l).starts_with('\'') && !l.chars().any(is_line_term) { String::new() } else { l.to_string() };
        let mut raw = trim(&owned).to_string();
        if raw.is_empty() {
            continue;
        }
        let rc: Vec<char> = raw.chars().collect();
        if starts_ci(&rc, "@startuml") {
            on = true;
            continue;
        }
        if starts_ci(&rc, "@enduml") {
            break;
        }
        if !on {
            continue;
        }
        let end_note = {
            let mut hit = false;
            if starts_ci(&rc, "end") {
                let w = skip_ws(&rc, 3);
                hit = kw_at(&rc[w..], "note").is_some() || kw_at(&rc[w..], "legend").is_some();
            }
            hit
        };
        if kw_at(&rc, "note").is_some() || kw_at(&rc, "legend").is_some() || end_note {
            in_note = if (kw_at(&rc, "note").is_some() || kw_at(&rc, "legend").is_some()) && !raw.contains(':') {
                true
            } else if starts_ci(&rc, "end") {
                false
            } else {
                in_note
            };
            notes += 1;
            continue;
        }
        if in_note {
            notes += 1;
            continue;
        }
        if starts_ci(&rc, "left to right direction") {
            b.dir = "LR".into();
            continue;
        }
        if starts_ci(&rc, "top to bottom direction") {
            b.dir = "TB".into();
            continue;
        }
        if ["skinparam", "title", "header", "footer", "hide", "show", "!", "package", "namespace", "frame", "folder", "together", "}", "{"]
            .iter()
            .any(|k| starts_ci(&rc, k))
        {
            notes += 1;
            continue;
        }
        let mut stereo = None;
        if let Some((name, before)) = stereotype(&raw) {
            stereo = Some(name);
            raw = before;
        }
        if let Some((kw, name, al)) = plant_decl(&raw) {
            let inner = {
                let mut s = name.clone();
                if s.starts_with('[') {
                    s.remove(0);
                }
                if s.ends_with(']') {
                    s.pop();
                }
                s
            };
            let label = clean(&inner);
            let id = al.as_ref().map_or_else(|| label.clone(), |a| clean(a));
            if al.is_some() {
                alias.insert(label.clone(), id.clone());
            }
            let k = kw.to_lowercase();
            b.node(
                &id,
                Some(&label),
                Some(if matches!(k.as_str(), "actor" | "usecase" | "person" | "database") { "round" } else { "rect" }),
            )?;
            if let Some(s) = &stereo
                && !b.symbol(&id, s)
            {
                notes += 1;
            }
            continue;
        }
        if let Some((l, a, r, label)) = plant_edge(&raw) {
            if !a.contains('-') && !a.contains('.') {
                notes += 1;
                continue;
            }
            let refer = |s: &str, b: &mut Builder| -> Result<String, DiagError> {
                let s = trim(s);
                let c: Vec<char> = s.chars().collect();
                if c.len() >= 3 && c[0] == '[' && c[c.len() - 1] == ']' {
                    let n = clean(&collect(&c[1..c.len() - 1]));
                    let id = alias.get(&n).cloned().unwrap_or_else(|| n.clone());
                    let lab = if alias.contains_key(&n) { None } else { Some(n.as_str()) };
                    return node_id(b, &id, lab, "rect");
                }
                if c.len() >= 3 && c[0] == '(' && c[c.len() - 1] == ')' {
                    let n = clean(&collect(&c[1..c.len() - 1]));
                    let id = alias.get(&n).cloned().unwrap_or_else(|| n.clone());
                    return node_id(b, &id, Some(&n), "round");
                }
                if c.len() >= 3 && c[0] == ':' && c[c.len() - 1] == ':' {
                    let n = clean(&collect(&c[1..c.len() - 1]));
                    let id = alias.get(&n).cloned().unwrap_or_else(|| n.clone());
                    return node_id(b, &id, Some(&n), "round");
                }
                let n = clean(s);
                let id = alias.get(&n).cloned().unwrap_or(n);
                match b.node(&id, None, None)? {
                    Some(i) => Ok(b.nodes[i].id.clone()),
                    None => Err(DiagError::Internal),
                }
            };
            let f = refer(&l, b)?;
            let t = refer(&r, b)?;
            let rev = a.starts_with('<') && !a.ends_with('>');
            let both = a.starts_with('<') && a.ends_with('>');
            let (from, to) = if rev { (&t, &f) } else { (&f, &t) };
            b.edge(
                from,
                to,
                EdgeOpts {
                    label: label.as_deref(),
                    arrow: if both {
                        "both"
                    } else if a.contains('<') || a.contains('>') {
                        "end"
                    } else {
                        "none"
                    },
                    dashed: a.contains('.'),
                },
            )?;
            continue;
        }
        notes += 1;
    }
    Ok(notes)
}

// ---- sequence diagrams ----

/// `SEQ_ARROW`: -> (from, arrow, to, label)
fn seq_arrow(raw: &str) -> Option<(String, String, String, Option<String>)> {
    let c: Vec<char> = raw.chars().collect();
    let n = c.len();
    let token = |i: usize| -> Option<usize> {
        if i < n && c[i] == '"' {
            let e = (i + 2..n).find(|&k| c[k] == '"')?;
            if c[i + 1] == '"' {
                return None;
            }
            return Some(e + 1);
        }
        let mut k = i;
        while k < n && (is_id_char(c[k]) || c[k] == '.') {
            k += 1;
        }
        if k > i { Some(k) } else { None }
    };
    let f_end = token(0)?;
    let from = collect(&c[..f_end]);
    let mut a = skip_ws(&c, f_end);
    let lt = a < n && c[a] == '<';
    if lt {
        a += 1;
    }
    for dashes in [2usize, 1] {
        if !(a + dashes <= n && c[a..a + dashes].iter().all(|ch| *ch == '-')) {
            continue;
        }
        let d_end = a + dashes;
        let mut suffixes: Vec<usize> = Vec::new();
        if d_end + 1 < n && c[d_end] == '>' && c[d_end + 1] == '>' {
            suffixes.push(d_end + 2);
        }
        if d_end < n && matches!(c[d_end], '>' | 'x' | ')') {
            suffixes.push(d_end + 1);
        }
        suffixes.push(d_end);
        for s_end in suffixes {
            let arrow = collect(&c[f_end..s_end]);
            let arrow = trim_start(&arrow).to_string();
            let mut p = skip_ws(&c, s_end);
            if p < n && (c[p] == '+' || c[p] == '-') {
                p += 1;
            }
            p = skip_ws(&c, p);
            let Some(t_end) = token(p) else { continue };
            let to = collect(&c[p..t_end]);
            let r = skip_ws(&c, t_end);
            if r == n {
                return Some((from, arrow, to, None));
            }
            if c[r] == ':' {
                return Some((from, arrow, to, Some(collect(&c[skip_ws(&c, r + 1)..]))));
            }
        }
    }
    None
}
/// `^(participant|...)\s+("[^"]+"|[^\s]+)(?:\s+as\s+(.+))?$` -> (kw, name, as)
fn seq_participant(raw: &str) -> Option<(String, String, Option<String>)> {
    const KW: [&str; 8] = ["participant", "actor", "database", "boundary", "control", "entity", "collections", "queue"];
    let c: Vec<char> = raw.chars().collect();
    let k = c.iter().position(|ch| is_ws(*ch))?;
    let kw = collect(&c[..k]);
    if !KW.iter().any(|p| p.eq_ignore_ascii_case(&kw)) {
        return None;
    }
    let s = skip_ws(&c, k);
    let n = c.len();
    let tail = |from: usize| -> Option<Option<String>> {
        if from >= n {
            return Some(None);
        }
        if !is_ws(c[from]) {
            return None;
        }
        let a = skip_ws(&c, from);
        if a + 2 < n && c[a].eq_ignore_ascii_case(&'a') && c[a + 1].eq_ignore_ascii_case(&'s') && is_ws(c[a + 2]) {
            let w = skip_ws(&c, a + 2);
            if w < n {
                return Some(Some(collect(&c[w..])));
            }
        }
        None
    };
    if s < n
        && c[s] == '"'
        && let Some(e) = (s + 2..n).find(|&i| c[i] == '"')
        && c[s + 1] != '"'
        && let Some(al) = tail(e + 1)
    {
        return Some((kw, collect(&c[s..=e]), al));
    }
    let mut e = s;
    while e < n && !is_ws(c[e]) {
        e += 1;
    }
    if e > s
        && let Some(al) = tail(e)
    {
        return Some((kw, collect(&c[s..e]), al));
    }
    None
}
fn parse_sequence(text: &str, b: &mut Builder, uml: bool) -> Result<usize, DiagError> {
    let (mut notes, mut auto, mut num, mut on) = (0usize, 0usize, false, !uml);
    let mut by_name: HashMap<String, String> = HashMap::new();
    let text = text.replace("\r\n", "\n");
    for line in text.split(['\n', ';']) {
        let l0 = trim(line);
        let owned = if uml {
            if trim_start(l0).starts_with('\'') { String::new() } else { l0.to_string() }
        } else {
            match l0.find("%%") {
                Some(i) if !l0[i..].chars().any(is_line_term) => l0[..i].to_string(),
                _ => l0.to_string(),
            }
        };
        let raw = trim(&owned);
        if raw.is_empty() {
            continue;
        }
        let rc: Vec<char> = raw.chars().collect();
        if uml && starts_ci(&rc, "@startuml") {
            on = true;
            continue;
        }
        if uml && starts_ci(&rc, "@enduml") {
            break;
        }
        if !on || kw_at(&rc, "sequenceDiagram").is_some() {
            continue;
        }
        if kw_at(&rc, "autonumber").is_some() {
            num = true;
            continue;
        }
        fn part(
            b: &mut Builder,
            by_name: &HashMap<String, String>,
            id: &str,
            label: Option<&str>,
            shape: Option<&str>,
        ) -> Result<Option<String>, DiagError> {
            let id = clean(id);
            let key = by_name.get(&id).cloned().unwrap_or(id);
            Ok(b.node(&key, label, shape)?.map(|i| b.nodes[i].id.clone()))
        }
        if let Some((kw, name, as_)) = seq_participant(raw) {
            let k = kw.to_lowercase();
            let shape = if k == "actor" || k == "database" { "round" } else { "rect" };
            if uml && let Some(a) = &as_ {
                let (lab, id) = (clean(&name), clean(a));
                by_name.insert(lab.clone(), id.clone());
                part(b, &by_name, &id, Some(&lab), Some(shape))?;
            } else {
                part(b, &by_name, &name, as_.as_deref().filter(|s| !s.is_empty()), Some(shape))?;
            }
            continue;
        }
        const FR: [&str; 19] = [
            "loop",
            "alt",
            "opt",
            "par",
            "critical",
            "break",
            "rect",
            "group",
            "else",
            "and",
            "end",
            "activate",
            "deactivate",
            "destroy",
            "create",
            "title",
            "box",
            "note",
            "ref",
        ];
        if FR.iter().any(|k| kw_at(&rc, k).is_some())
            || kw_at(&rc, "return").is_some()
            || ["...", "|||", "==", "---"].iter().any(|k| raw.starts_with(k))
        {
            notes += 1;
            continue;
        }
        let Some((from0, arrow, to0, label)) = seq_arrow(raw) else {
            notes += 1;
            continue;
        };
        let (mut from, mut to) = (trim(&from0).to_string(), {
            let t = trim(&to0);
            let t = t.strip_prefix(['+', '-']).map_or(t, trim_start);
            t.to_string()
        });
        if arrow.starts_with('<') {
            std::mem::swap(&mut from, &mut to);
        }
        let has = |s: &str| s.chars().any(|c| c.is_ascii_alphanumeric() || c == '_' || c == '"');
        if !has(&from) || !has(&to) {
            notes += 1;
            continue;
        }
        let f = part(b, &by_name, &from, None, None)?;
        let t = part(b, &by_name, &to, None, None)?;
        let (Some(f), Some(t)) = (f, t) else {
            notes += 1;
            continue;
        };
        auto += 1;
        let a2 = arrow.replacen('<', "", 1);
        b.edge(
            &f,
            &t,
            EdgeOpts {
                label: Some(&format!("{}{}", if num { format!("{auto}. ") } else { String::new() }, label.unwrap_or_default())),
                arrow: if a2.ends_with('>') || a2.ends_with('x') || a2.ends_with(')') { "end" } else { "none" },
                dashed: arrow.starts_with("--") || arrow.starts_with("<--"),
            },
        )?;
    }
    b.sequence = true;
    Ok(notes)
}

// ---- CSV ----

fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let lines = split_nl(text);
    let first = lines.first().copied().unwrap_or("");
    let delim = if text.contains('\t') {
        '\t'
    } else if first.split(';').count() > first.split(',').count() {
        ';'
    } else {
        ','
    };
    let mut rows = Vec::new();
    for line in lines {
        if trim(line).is_empty() {
            continue;
        }
        let c: Vec<char> = line.chars().collect();
        let (mut cells, mut cur, mut q) = (Vec::new(), String::new(), false);
        let mut i = 0;
        while i < c.len() {
            let ch = c[i];
            if q {
                if ch == '"' {
                    if c.get(i + 1) == Some(&'"') {
                        cur.push('"');
                        i += 1;
                    } else {
                        q = false;
                    }
                } else {
                    cur.push(ch);
                }
            } else if ch == '"' {
                q = true;
            } else if ch == delim {
                cells.push(std::mem::take(&mut cur));
            } else {
                cur.push(ch);
            }
            i += 1;
        }
        cells.push(cur);
        rows.push(cells.iter().map(|x| trim(x).to_string()).collect());
    }
    rows
}
fn parse_csv(text: &str, b: &mut Builder) -> Result<usize, DiagError> {
    let rows = csv_rows(text);
    if rows.is_empty() {
        return Ok(0);
    }
    let hd: Vec<String> = rows[0].iter().map(|c| c.to_lowercase()).collect();
    let pos = |k: &str| hd.iter().position(|x| x == k);
    let has = pos("from").is_some() && pos("to").is_some();
    let ix = |k: &str| pos(k);
    let (cf, ct, cl, cty, cfs, cts) = if has {
        (ix("from"), ix("to"), ix("label"), ix("type"), ix("from_symbol"), ix("to_symbol"))
    } else {
        (Some(0), Some(1), Some(2), Some(3), None, None)
    };
    let mut notes = 0;
    let get = |r: &Vec<String>, i: Option<usize>| -> Option<String> { i.and_then(|i| r.get(i).cloned()) };
    for r in rows.iter().skip(usize::from(has)) {
        let (f, t) = (get(r, cf).unwrap_or_default(), get(r, ct).unwrap_or_default());
        if f.is_empty() || t.is_empty() {
            notes += 1;
            continue;
        }
        b.node(&f, None, None)?;
        b.node(&t, None, None)?;
        if let Some(s) = get(r, cfs).filter(|s| !s.is_empty())
            && !b.symbol(&f, &s)
        {
            notes += 1;
        }
        if let Some(s) = get(r, cts).filter(|s| !s.is_empty())
            && !b.symbol(&t, &s)
        {
            notes += 1;
        }
        let ty = get(r, cty).unwrap_or_default().to_lowercase();
        let label = get(r, cl).unwrap_or_default();
        b.edge(
            &f,
            &t,
            EdgeOpts { label: Some(&label), arrow: "end", dashed: ty.contains("dash") || ty.contains("dot") || ty.contains("optional") },
        )?;
    }
    Ok(notes)
}

// ---- draw.io / diagrams.net XML ----

fn unent(v: &str) -> String {
    let c: Vec<char> = v.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '&' {
            // &(#x[0-9a-f]+|#\d+|[a-z]+);
            let mut j = i + 1;
            let hex = j + 1 < c.len() && c[j] == '#' && (c[j + 1] == 'x' || c[j + 1] == 'X');
            let dec = j < c.len() && c[j] == '#' && !hex;
            let mut body = String::new();
            if hex {
                j += 2;
                while j < c.len() && c[j].is_ascii_hexdigit() {
                    body.push(c[j]);
                    j += 1;
                }
            } else if dec {
                j += 1;
                while j < c.len() && c[j].is_ascii_digit() {
                    body.push(c[j]);
                    j += 1;
                }
            } else {
                while j < c.len() && c[j].is_ascii_alphabetic() {
                    body.push(c[j]);
                    j += 1;
                }
            }
            if !body.is_empty() && j < c.len() && c[j] == ';' {
                let rep = if hex || dec {
                    let n = u64::from_str_radix(&body, if hex { 16 } else { 10 }).unwrap_or(u64::MAX);
                    if n > 0 && n < 0x110000 {
                        Some(char::from_u32(n as u32).unwrap_or('\u{FFFD}').to_string())
                    } else {
                        Some(String::new())
                    }
                } else {
                    match body.to_lowercase().as_str() {
                        "lt" => Some("<".into()),
                        "gt" => Some(">".into()),
                        "amp" => Some("&".into()),
                        "quot" => Some("\"".into()),
                        "apos" => Some("'".into()),
                        "nbsp" => Some(" ".into()),
                        _ => None,
                    }
                };
                match rep {
                    Some(r) => out.push_str(&r),
                    None => out.push_str(&collect(&c[i..=j])),
                }
                i = j + 1;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}
#[derive(Default, Debug)]
struct XEl {
    tag: String,
    a: HashMap<String, String>,
    kids: Vec<usize>,
}
fn xml_tree(src: &str) -> Result<Vec<XEl>, DiagError> {
    let c: Vec<char> = src.chars().collect();
    let mut arena = vec![XEl { tag: "#".into(), ..Default::default() }];
    let mut stack = vec![0usize];
    let (mut i, mut n) = (0usize, 0usize);
    let name_ch = |ch: char| is_w(ch) || matches!(ch, ':' | '.' | '-');
    while i < c.len() {
        if c[i] != '<' {
            i += 1;
            continue;
        }
        let rest = &c[i..];
        // comment, PI, CDATA, DOCTYPE
        if rest.starts_with(&['<', '!', '-', '-']) {
            if let Some(e) = find_seq(&c, i + 4, "-->") {
                i = e + 3;
                continue;
            }
        } else if rest.starts_with(&['<', '?']) {
            if let Some(e) = find_seq(&c, i + 2, "?>") {
                i = e + 2;
                continue;
            }
        } else if starts_ci(rest, "<![CDATA[") && rest.starts_with(&['<', '!', '[', 'C']) {
            if let Some(e) = find_seq(&c, i + 9, "]]>") {
                i = e + 3;
                continue;
            }
        } else if rest.starts_with(&['<', '!', 'D', 'O', 'C', 'T', 'Y', 'P', 'E']) {
            if let Some(e) = (i + 9..c.len()).find(|&k| c[k] == '>') {
                i = e + 1;
                continue;
            }
        }
        let mut j = i + 1;
        let closing = j < c.len() && c[j] == '/';
        if closing {
            j += 1;
        }
        let ns = j;
        if !(j < c.len() && (c[j].is_ascii_alphabetic() || c[j] == '_')) {
            i += 1;
            continue;
        }
        while j < c.len() && name_ch(c[j]) {
            j += 1;
        }
        let tag = collect(&c[ns..j]);
        let mut attrs: Vec<(String, String)> = Vec::new();
        loop {
            let w = skip_ws(&c, j);
            if w == j {
                break;
            }
            let ks = w;
            let mut k = w;
            while k < c.len() && name_ch(c[k]) {
                k += 1;
            }
            if k == ks {
                break;
            }
            let eq = skip_ws(&c, k);
            if eq >= c.len() || c[eq] != '=' {
                break;
            }
            let vs = skip_ws(&c, eq + 1);
            if vs >= c.len() || (c[vs] != '"' && c[vs] != '\'') {
                break;
            }
            let Some(ve) = (vs + 1..c.len()).find(|&x| c[x] == c[vs]) else { break };
            attrs.push((collect(&c[ks..k]), unent(&collect(&c[vs + 1..ve]))));
            j = ve + 1;
        }
        j = skip_ws(&c, j);
        let selfclose = j < c.len() && c[j] == '/';
        if selfclose {
            j += 1;
        }
        if !(j < c.len() && c[j] == '>') {
            i += 1;
            continue;
        }
        i = j + 1;
        n += 1;
        if n > 60000 {
            return Err(DiagError::TooMany);
        }
        if closing {
            if stack.len() > 1 {
                stack.pop();
            }
            continue;
        }
        let mut el = XEl { tag, ..Default::default() };
        for (k, v) in attrs {
            el.a.insert(k, v);
        }
        arena.push(el);
        let id = arena.len() - 1;
        let top = *stack.last().unwrap_or(&0);
        arena[top].kids.push(id);
        if !selfclose {
            if stack.len() > 64 {
                return Err(DiagError::TooMany);
            }
            stack.push(id);
        }
    }
    Ok(arena)
}
fn walk_xml(arena: &[XEl], el: usize, f: &mut dyn FnMut(usize)) {
    for &k in &arena[el].kids {
        f(k);
        walk_xml(arena, k, f);
    }
}
fn style_of(st: &str) -> HashMap<String, String> {
    let mut o = HashMap::new();
    for part in st.split(';') {
        if part.is_empty() {
            continue;
        }
        match part.find('=') {
            None => {
                o.insert(trim(part).to_string(), "1".to_string());
            }
            Some(i) => {
                o.insert(trim(&part[..i]).to_string(), trim(&part[i + 1..]).to_string());
            }
        }
    }
    o
}
fn drawio_text(v: &str) -> String {
    // <\s*br\s*/?> and </div|p|li|tr> become line breaks, other tags go
    let c: Vec<char> = v.chars().collect();
    let mut s = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '<' {
            let mut j = skip_ws(&c, i + 1);
            if starts_ci(&c[j.min(c.len())..], "br") {
                let mut k = skip_ws(&c, j + 2);
                if k < c.len() && c[k] == '/' {
                    k += 1;
                }
                if k < c.len() && c[k] == '>' {
                    s.push('\n');
                    i = k + 1;
                    continue;
                }
            }
            if j < c.len() && c[j] == '/' && i + 1 == j {
                j += 1;
                for t in ["div", "p", "li", "tr"] {
                    if starts_ci(&c[j.min(c.len())..], t) && c.get(j + t.len()) == Some(&'>') {
                        s.push('\n');
                        i = j + t.len() + 1;
                        break;
                    }
                }
                if i > j {
                    continue;
                }
            }
            if let Some(e) = (i + 1..c.len()).find(|&k| c[k] == '>') {
                i = e + 1;
                continue;
            }
        }
        s.push(c[i]);
        i += 1;
    }
    let s = unent(&s).replace('\u{a0}', " ");
    let mut out = String::new();
    let mut nl = 0;
    for ch in s.chars() {
        if ch == '\n' {
            nl += 1;
            if nl == 1 {
                out.push('\n');
            }
        } else {
            nl = 0;
            out.push(ch);
        }
    }
    trim(&out).to_string()
}

/// `parseFloat`
fn parse_float(s: &str) -> Option<f64> {
    let t = trim_start(s);
    let b: Vec<char> = t.chars().collect();
    let mut i = 0;
    if i < b.len() && (b[i] == '+' || b[i] == '-') {
        i += 1;
    }
    let ds = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - ds;
    if i < b.len() && b[i] == '.' {
        let mut k = i + 1;
        while k < b.len() && b[k].is_ascii_digit() {
            k += 1;
        }
        if digits > 0 || k > i + 1 {
            digits += k - i - 1;
            i = k;
        }
    }
    if digits == 0 {
        return None;
    }
    if i < b.len() && (b[i] == 'e' || b[i] == 'E') {
        let mut k = i + 1;
        if k < b.len() && (b[k] == '+' || b[k] == '-') {
            k += 1;
        }
        let e0 = k;
        while k < b.len() && b[k].is_ascii_digit() {
            k += 1;
        }
        if k > e0 {
            i = k;
        }
    }
    let mut lit = collect(&b[..i]);
    if lit.ends_with('.') {
        lit.push('0');
    }
    lit.replace(".e", ".0e").replace(".E", ".0E").parse().ok()
}

fn forgiving_base64(s: &str) -> Option<Vec<u8>> {
    let mut v: Vec<u8> = s.bytes().filter(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)).collect();
    if v.len().is_multiple_of(4) {
        for _ in 0..2 {
            if v.last() == Some(&b'=') {
                v.pop();
            }
        }
    }
    if v.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for ch in v {
        let d = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(d);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// A raw (headerless) DEFLATE stream, at most `limit` bytes out.
pub fn inflate_raw(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    struct Bits<'a> {
        d: &'a [u8],
        pos: usize,
        bit: u32,
    }
    impl Bits<'_> {
        fn get(&mut self, n: u32) -> Option<u32> {
            let mut v = 0;
            for k in 0..n {
                let byte = *self.d.get(self.pos)?;
                v |= u32::from((byte >> self.bit) & 1) << k;
                self.bit += 1;
                if self.bit == 8 {
                    self.bit = 0;
                    self.pos += 1;
                }
            }
            Some(v)
        }
    }
    struct Huff {
        counts: [u16; 16],
        symbols: Vec<u16>,
    }
    fn build(lengths: &[u8]) -> Huff {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[usize::from(l)] += 1;
        }
        counts[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[usize::from(offs[usize::from(l)])] = s as u16;
                offs[usize::from(l)] += 1;
            }
        }
        Huff { counts, symbols }
    }
    fn decode(b: &mut Bits, h: &Huff) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= b.get(1)? as i32;
            let count = i32::from(h.counts[len]);
            if code - count < first {
                return h.symbols.get((index + (code - first)) as usize).copied();
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        None
    }
    const LBASE: [u16; 29] =
        [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const DBASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289,
        16385, 24577,
    ];
    const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
    let mut b = Bits { d: data, pos: 0, bit: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = b.get(1)?;
        let kind = b.get(2)?;
        match kind {
            0 => {
                if b.bit != 0 {
                    b.bit = 0;
                    b.pos += 1;
                }
                let len = usize::from(*b.d.get(b.pos)?) | (usize::from(*b.d.get(b.pos + 1)?) << 8);
                let nlen = usize::from(*b.d.get(b.pos + 2)?) | (usize::from(*b.d.get(b.pos + 3)?) << 8);
                if len != (!nlen & 0xffff) {
                    return None;
                }
                let s = b.pos + 4;
                out.extend_from_slice(b.d.get(s..s + len)?);
                b.pos = s + len;
            }
            1 | 2 => {
                let (lit, dist) = if kind == 1 {
                    let mut l = [8u8; 288];
                    for x in l.iter_mut().take(256).skip(144) {
                        *x = 9;
                    }
                    for x in l.iter_mut().take(280).skip(256) {
                        *x = 7;
                    }
                    (build(&l), build(&[5u8; 30]))
                } else {
                    let nlen = b.get(5)? as usize + 257;
                    let ndist = b.get(5)? as usize + 1;
                    let ncode = b.get(4)? as usize + 4;
                    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                    let mut cl = [0u8; 19];
                    for &o in ORDER.iter().take(ncode) {
                        cl[o] = b.get(3)? as u8;
                    }
                    let ch = build(&cl);
                    let mut lengths = vec![0u8; nlen + ndist];
                    let mut i = 0;
                    while i < nlen + ndist {
                        let sym = decode(&mut b, &ch)?;
                        if sym < 16 {
                            lengths[i] = sym as u8;
                            i += 1;
                        } else {
                            let (prev, rep) = match sym {
                                16 => (*lengths.get(i.checked_sub(1)?)?, 3 + b.get(2)? as usize),
                                17 => (0, 3 + b.get(3)? as usize),
                                _ => (0, 11 + b.get(7)? as usize),
                            };
                            if i + rep > nlen + ndist {
                                return None;
                            }
                            for _ in 0..rep {
                                lengths[i] = prev;
                                i += 1;
                            }
                        }
                    }
                    (build(&lengths[..nlen]), build(&lengths[nlen..]))
                };
                loop {
                    let sym = decode(&mut b, &lit)?;
                    if sym < 256 {
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let s = usize::from(sym) - 257;
                        let len = usize::from(*LBASE.get(s)?) + b.get(u32::from(*LEXT.get(s)?))? as usize;
                        let ds = usize::from(decode(&mut b, &dist)?);
                        let d = usize::from(*DBASE.get(ds)?) + b.get(u32::from(*DEXT.get(ds)?))? as usize;
                        if d > out.len() {
                            return None;
                        }
                        for _ in 0..len {
                            let v = out[out.len() - d];
                            out.push(v);
                        }
                    }
                    if out.len() > limit {
                        return None;
                    }
                }
            }
            _ => return None,
        }
        if out.len() > limit {
            return None;
        }
        if last == 1 {
            return Some(out);
        }
    }
}
fn decode_uri_component(bytes: &[u8]) -> Option<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let h = bytes.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    // decodeURIComponent throws on a sequence that is not UTF-8
    String::from_utf8(out).ok()
}
/// Draw.io's default save is `<diagram>` text: base64 of a raw-deflated, URL-encoded `<mxGraphModel>`. The text with that inflated
/// (any failure returns the text itself).
pub fn inflate_drawio(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut from = 0;
    while let Some(p) = find_seq(&c, from, "<diagram") {
        from = p + 1;
        if !word_end(&c, p + 8) {
            continue;
        }
        let Some(gt) = (p + 8..c.len()).find(|&i| c[i] == '>') else { break };
        let s = skip_ws(&c, gt + 1);
        let mut e = s;
        while e < c.len() && (c[e].is_ascii_alphanumeric() || matches!(c[e], '+' | '/' | '=') || is_ws(c[e])) {
            e += 1;
        }
        if e - s < 20 || !starts_ci(&c[e..], "</diagram>") {
            continue;
        }
        let m1 = collect(&c[s..e]);
        let m0 = collect(&c[p..e + 10]);
        let xml = (|| {
            let bytes = forgiving_base64(&m1)?;
            let raw = inflate_raw(&bytes, 32 << 20)?;
            decode_uri_component(&raw)
        })();
        let Some(xml) = xml else { return text.to_string() };
        let m0n = m0.replacen(&m1, &xml, 1);
        return format!("{}{}{}", collect(&c[..p]), m0n, collect(&c[e + 10..]));
    }
    text.to_string()
}

struct Cell {
    a: HashMap<String, String>,
    el: usize,
    id: String,
    value: String,
}
fn parse_drawio(src: &str, b: &mut Builder) -> Result<usize, DiagError> {
    let arena = match xml_tree(src) {
        Ok(a) => a,
        Err(DiagError::TooMany) => return Err(DiagError::TooMany),
        Err(_) => return Ok(0),
    };
    let mut skipped = 0usize;
    let (mut models, mut pages) = (Vec::new(), Vec::new());
    walk_xml(&arena, 0, &mut |e| {
        if arena[e].tag == "mxGraphModel" {
            models.push(e);
        }
        if arena[e].tag == "diagram" {
            pages.push(e);
        }
    });
    if models.is_empty() {
        if !pages.is_empty() && pages.iter().all(|p| arena[*p].kids.is_empty()) {
            return Err(DiagError::Compressed);
        }
        return Ok(0);
    }
    skipped += models.len().saturating_sub(1);
    let mut cells: Vec<Cell> = Vec::new();
    fn gather(arena: &[XEl], el: usize, cells: &mut Vec<Cell>) {
        for &k in &arena[el].kids {
            let kt = arena[k].tag.as_str();
            if kt == "mxCell" {
                let a = arena[k].a.clone();
                cells.push(Cell {
                    id: a.get("id").cloned().unwrap_or_else(|| "undefined".into()),
                    value: a.get("value").cloned().unwrap_or_default(),
                    a,
                    el: k,
                });
            } else if kt == "object" || kt == "UserObject" {
                if let Some(&c) = arena[k].kids.iter().find(|&&x| arena[x].tag == "mxCell") {
                    let mut a = arena[c].a.clone();
                    let id = arena[k].a.get("id").or(arena[c].a.get("id")).cloned();
                    match &id {
                        Some(i) => {
                            a.insert("id".into(), i.clone());
                        }
                        None => {
                            a.remove("id");
                        }
                    }
                    let value = arena[k].a.get("label").or(arena[c].a.get("value")).cloned().unwrap_or_default();
                    cells.push(Cell { id: id.unwrap_or_else(|| "undefined".into()), value, a, el: c });
                }
            } else if kt == "root" {
                gather(arena, k, cells);
            }
        }
    }
    gather(&arena, models[0], &mut cells);
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for (i, c) in cells.iter().enumerate() {
        by_id.insert(c.id.clone(), i);
    }
    let geom = |c: &Cell| -> Option<(f64, f64, f64, f64, usize)> {
        let g = *arena[c.el].kids.iter().find(|&&x| arena[x].tag == "mxGeometry")?;
        let f = |k: &str| arena[g].a.get(k).and_then(|v| parse_float(v)).filter(|v| v.is_finite()).unwrap_or(0.0);
        Some((f("x"), f("y"), f("width"), f("height"), g))
    };
    let mut kids_of: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, c) in cells.iter().enumerate() {
        kids_of.entry(c.a.get("parent").cloned().unwrap_or_default()).or_default().push(i);
    }
    let mut boxes: HashMap<String, BoxR> = HashMap::new();
    fn abs(
        ci: usize,
        depth: usize,
        cells: &[Cell],
        by_id: &HashMap<String, usize>,
        boxes: &mut HashMap<String, BoxR>,
        geom: &dyn Fn(&Cell) -> Option<(f64, f64, f64, f64, usize)>,
    ) -> Option<BoxR> {
        let c = &cells[ci];
        if let Some(b) = boxes.get(&c.id) {
            return Some(b.clone());
        }
        let g = geom(c)?;
        if depth > 40 {
            return None;
        }
        let (mut ox, mut oy) = (0.0, 0.0);
        if let Some(&pi) = by_id.get(c.a.get("parent").map_or("", String::as_str))
            && cells[pi].a.get("vertex").is_some_and(|v| v == "1")
            && let Some(pb) = abs(pi, depth + 1, cells, by_id, boxes, geom)
        {
            ox = pb.x;
            oy = pb.y;
        }
        let r = BoxR { x: g.0 + ox, y: g.1 + oy, w: g.2, h: g.3 };
        boxes.insert(c.id.clone(), r.clone());
        Some(r)
    }
    let st_of = |c: &Cell| style_of(c.a.get("style").map_or("", String::as_str));
    let is_container = |c: &Cell| -> bool {
        let st = st_of(c);
        let style = c.a.get("style").map_or("", String::as_str);
        kids_of.get(&c.id).is_some_and(|k| k.iter().any(|&x| cells[x].a.get("vertex").is_some_and(|v| v == "1")))
            && (st.contains_key("swimlane")
                || st.get("container").is_some_and(|v| v == "1")
                || st.contains_key("group")
                || st.contains_key("childLayout")
                || style.starts_with("group"))
    };
    let mut node_ids: Vec<String> = Vec::new();
    let mut group_ids: Vec<String> = Vec::new();
    let mut edges_at: Vec<String> = Vec::new();
    for c in &cells {
        if c.a.get("edge").is_some_and(|v| v == "1") {
            if let Some(s) = c.a.get("source").filter(|s| !s.is_empty()) {
                edges_at.push(s.clone());
            }
            if let Some(t) = c.a.get("target").filter(|s| !s.is_empty()) {
                edges_at.push(t.clone());
            }
        }
    }
    for ci in 0..cells.len() {
        let c = &cells[ci];
        if !c.a.get("vertex").is_some_and(|v| v == "1") {
            continue;
        }
        let bx = abs(ci, 0, &cells, &by_id, &mut boxes, &geom);
        let st = st_of(c);
        let style = c.a.get("style").map_or("", String::as_str);
        let Some(bx) = bx.filter(|_| c.a.get("visible").is_none_or(|v| v != "0")) else {
            skipped += 1;
            continue;
        };
        if is_container(c) && !edges_at.contains(&c.id) {
            b.groups.push(Group { id: c.id.clone(), label: clean(&drawio_text(&c.value)), parent: None, bx: Some(bx) });
            group_ids.push(c.id.clone());
            continue;
        }
        let truthy = |k: &str| st.get(k).is_some_and(|v| !v.is_empty());
        if st.get("shape").is_some_and(|v| v == "image") || truthy("image") || style.starts_with("image;") || style.starts_with("image=") {
            skipped += 1;
            continue;
        }
        let shape = if st.contains_key("rhombus") || st.get("shape").is_some_and(|v| v == "rhombus") || style.starts_with("rhombus") {
            "diamond"
        } else if st.contains_key("ellipse")
            || style.starts_with("ellipse")
            || st.get("shape").is_some_and(|v| v == "ellipse" || v == "doubleEllipse")
        {
            "ellipse"
        } else if st.contains_key("text") || (style.starts_with("text") && !st.contains_key("fillColor") && !st.contains_key("strokeColor"))
        {
            "text"
        } else if st.get("rounded").is_some_and(|v| v == "1") || st.get("shape").is_some_and(|v| v == "terminator") || truthy("arcSize") {
            "round"
        } else {
            "rect"
        };
        if b.nodes.len() >= MAX_NODES {
            return Err(DiagError::TooMany);
        }
        let label = clean(&drawio_text(&c.value));
        let n = Node { id: c.id.clone(), label, shape: shape.into(), group: None, sym: None, bx: Some(bx) };
        if let Some(&i) = b.index.get(&n.id) {
            b.nodes[i] = n.clone();
        } else {
            b.nodes.push(n.clone());
            b.index.insert(n.id.clone(), b.nodes.len() - 1);
        }
        node_ids.push(c.id.clone());
    }
    for c in &cells {
        if !c.a.get("edge").is_some_and(|v| v == "1") {
            continue;
        }
        let s = c.a.get("source").cloned().unwrap_or_default();
        let t = c.a.get("target").cloned().unwrap_or_default();
        if !node_ids.contains(&s) || !node_ids.contains(&t) {
            skipped += 1;
            continue;
        }
        let st = st_of(c);
        let mut via = Vec::new();
        if let Some((.., g)) = geom(c)
            && let Some(&arr) =
                arena[g].kids.iter().find(|&&x| arena[x].tag == "Array" && arena[x].a.get("as").is_some_and(|v| v == "points"))
        {
            for &p in &arena[arr].kids {
                if arena[p].tag == "mxPoint" {
                    let x = arena[p].a.get("x").and_then(|v| parse_float(v));
                    let y = arena[p].a.get("y").and_then(|v| parse_float(v));
                    if let (Some(x), Some(y)) = (x, y)
                        && x.is_finite()
                        && y.is_finite()
                    {
                        via.push((x, y));
                    }
                }
            }
        }
        let end_arrow = st.get("endArrow").map_or("classic", String::as_str);
        let start_arrow = st.get("startArrow").map_or("none", String::as_str);
        let (has_end, has_start) = (end_arrow != "none", start_arrow != "none");
        if b.edges.len() >= MAX_EDGES {
            return Err(DiagError::TooMany);
        }
        let es = st.get("edgeStyle").cloned().unwrap_or_default().to_lowercase();
        b.edges.push(Edge {
            from: s,
            to: t,
            label: clean(&drawio_text(&c.value)),
            arrow: if has_end && has_start {
                "both"
            } else if has_start {
                "start"
            } else if has_end {
                "end"
            } else {
                "none"
            }
            .into(),
            dashed: st.get("dashed").is_some_and(|v| v == "1"),
            via,
            ortho: es.contains("orthogonal") || es.contains("elbow"),
        });
    }
    for ci in 0..cells.len() {
        let c = &cells[ci];
        if c.a.get("vertex").is_some_and(|v| v == "1")
            && !node_ids.contains(&c.id)
            && !group_ids.contains(&c.id)
            && c.a.get("visible").is_none_or(|v| v != "0")
            && abs(ci, 0, &cells, &by_id, &mut boxes, &geom).is_none()
        {
            skipped += 1;
        }
    }
    b.drawio = true;
    Ok(skipped)
}

pub fn detect_format(text: &str) -> &'static str {
    let c: Vec<char> = text.chars().collect();
    let tag = |name: &str| -> bool {
        let n: Vec<char> = name.chars().collect();
        (0..c.len()).any(|i| c[i..].starts_with(&n) && word_end(&c, i + n.len()))
    };
    if tag("<mxfile") || tag("<mxGraphModel") {
        return "drawio";
    }
    if mermaid_start(&c, &["flowchart", "graph", "sequenceDiagram"]) {
        return "mermaid";
    }
    if (0..c.len()).any(|i| starts_ci(&c[i..], "@startuml")) {
        return "plantuml";
    }
    let first = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).find(|l| !trim(l).is_empty()).unwrap_or("");
    if !(text.contains("->") || text.contains("<-") || text.contains("--")) && first.chars().any(|c| matches!(c, ',' | ';' | '\t')) {
        return "csv";
    }
    "d2"
}
/// `/^\s*(%%.*\n\s*)*(kw...)\b/i`
fn mermaid_start(c: &[char], kws: &[&str]) -> bool {
    let mut i = skip_ws(c, 0);
    loop {
        if c[i.min(c.len())..].starts_with(&['%', '%']) {
            let mut j = i + 2;
            while j < c.len() && !is_line_term(c[j]) {
                j += 1;
            }
            if j < c.len() && c[j] == '\n' {
                i = skip_ws(c, j + 1);
                continue;
            }
            // `.*` stopped at a different line terminator: the pattern cannot go on
            return false;
        }
        break;
    }
    kws.iter().any(|k| kw_at(&c[i.min(c.len())..], k).is_some())
}

/// `parseDiagram(text, format)`: `format` is "auto" (or empty), "mermaid", "d2", "plantuml", "csv" or "drawio".
pub fn parse_diagram(text: &str, format: &str) -> Parsed {
    if trim(text).is_empty() {
        return Parsed::Fail { error: "empty".into(), format: None };
    }
    if text.encode_utf16().count() > 400_000 {
        return Parsed::Fail { error: "big".into(), format: None };
    }
    let fmt = if format == "auto" || format.is_empty() { detect_format(text).to_string() } else { format.to_string() };
    let mut b = Builder::new();
    let c: Vec<char> = text.chars().collect();
    let res = match fmt.as_str() {
        "mermaid" => {
            if mermaid_start(&c, &["sequenceDiagram"]) {
                parse_sequence(text, &mut b, false)
            } else {
                parse_mermaid(text, &mut b)
            }
        }
        "plantuml" => {
            let seq = split_nl(text).iter().any(|l| {
                let lc: Vec<char> = trim_start(l).chars().collect();
                ["participant", "activate", "autonumber", "alt", "loop", "opt"].iter().any(|k| kw_at(&lc, k).is_some())
            }) || text.contains("->>")
                || (0..c.len()).any(|i| kw_at(&c[i..], "participant").is_some() && (i == 0 || !is_w(c[i - 1])));
            if seq { parse_sequence(text, &mut b, true) } else { parse_plant(text, &mut b) }
        }
        "csv" => parse_csv(text, &mut b),
        "drawio" => parse_drawio(text, &mut b),
        _ => parse_d2(text, &mut b),
    };
    let skipped = match res {
        Ok(n) => n,
        Err(e) => return Parsed::Fail { error: e.code().into(), format: None },
    };
    if b.nodes.is_empty() {
        return Parsed::Fail { error: "nothing".into(), format: Some(fmt) };
    }
    let (needs, maybe) = (b.needs.clone(), b.maybe);
    Parsed::Ok { format: fmt, graph: b.graph(), skipped, needs, maybe }
}

// ---------------------------------------------------------------------------------------------- layout

#[derive(Clone, Debug, PartialEq)]
pub struct LNode {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct LLabel {
    pub x: f64,
    pub y: f64,
    pub vertical: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct LEdge {
    pub i: usize,
    pub pts: Vec<(f64, f64)>,
    pub label: Option<LLabel>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct LGroup {
    pub id: String,
    pub label: String,
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub depth: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub nodes: Vec<LNode>,
    pub edges: Vec<LEdge>,
    pub groups: Vec<LGroup>,
    /// (x, y0, y1) per lifeline, sequence diagrams only
    pub lifelines: Vec<(f64, f64, f64)>,
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

fn lines_of(label: &str) -> Vec<&str> {
    label.split('\n').collect()
}
fn max_len(label: &str) -> f64 {
    lines_of(label).iter().map(|l| l.encode_utf16().count()).max().unwrap_or(0) as f64
}
/// Block sizes from the label: a line of text is ~0.62 of its height wide per character. -> (w, h)
pub fn node_size(n: &Node, th: f64) -> (f64, f64) {
    let lines = lines_of(&n.label).len() as f64;
    let w = max_len(&n.label) * th * 0.62 + 3.0 * th;
    let h = (lines * 1.3 + 1.7) * th;
    let dia = n.shape == "diamond";
    (js::max(if dia { 10.0 * th } else { 8.0 * th }, if dia { w * 1.5 } else { w }), if dia { h * 1.6 } else { h })
}

fn label_of(pts: &[(f64, f64)], has: bool) -> Option<LLabel> {
    if !has || pts.len() < 2 {
        return None;
    }
    let (mut best, mut ix) = (0.0, 0);
    for j in 0..pts.len() - 1 {
        let len = hypot(pts[j + 1].0 - pts[j].0, pts[j + 1].1 - pts[j].1);
        if len > best {
            best = len;
            ix = j;
        }
    }
    let (p0, p1) = (pts[ix], pts[ix + 1]);
    Some(LLabel { x: (p0.0 + p1.0) / 2.0, y: (p0.1 + p1.1) / 2.0, vertical: (p0.0 - p1.0).abs() < (p0.1 - p1.1).abs() })
}
fn minmax(v: &[f64]) -> (f64, f64) {
    (v.iter().copied().fold(f64::INFINITY, js::min), v.iter().copied().fold(f64::NEG_INFINITY, js::max))
}
fn sign(x: f64) -> f64 {
    js::sign(x)
}

fn layout_drawio(graph: &Graph, th: f64) -> Layout {
    let k = th / 12.0;
    let nodes: Vec<LNode> = graph
        .nodes
        .iter()
        .map(|n| {
            let bx = n.bx.clone().unwrap_or(BoxR { x: 0.0, y: 0.0, w: 0.0, h: 0.0 });
            LNode { id: n.id.clone(), x: (bx.x + bx.w / 2.0) * k, y: (bx.y + bx.h / 2.0) * k, w: bx.w * k, h: bx.h * k }
        })
        .collect();
    let at: HashMap<&str, &LNode> = nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let edge = |a: &LNode, p: (f64, f64)| -> (f64, f64) {
        let (dx, dy) = (p.0 - a.x, p.1 - a.y);
        if dx == 0.0 && dy == 0.0 {
            return (a.x, a.y);
        }
        let t = js::min(
            a.w / 2.0 / (if dx.abs() != 0.0 { dx.abs() } else { 1e-9 }),
            a.h / 2.0 / (if dy.abs() != 0.0 { dy.abs() } else { 1e-9 }),
        );
        (a.x + dx * js::min(t, 1.0), a.y + dy * js::min(t, 1.0))
    };
    let edges: Vec<LEdge> = graph
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let (Some(a), Some(c)) = (at.get(e.from.as_str()), at.get(e.to.as_str())) else { return LEdge { i, pts: vec![], label: None } };
            let via: Vec<(f64, f64)> = e.via.iter().map(|p| (p.0 * k, p.1 * k)).collect();
            let pts: Vec<(f64, f64)>;
            if std::ptr::eq(*a, *c) {
                let (r, d) = (a.x + a.w / 2.0, th * 1.2);
                pts = vec![(r, a.y - a.h * 0.2), (r + d, a.y - a.h * 0.2), (r + d, a.y + a.h * 0.2), (r, a.y + a.h * 0.2)];
            } else if !via.is_empty() {
                let mut v = vec![edge(a, via[0])];
                v.extend(via.iter().copied());
                v.push(edge(c, via[via.len() - 1]));
                pts = v;
            } else if e.ortho
                && (c.x - a.x).abs() > 1e-6
                && (c.y - a.y).abs() > 1e-6
                && (c.x - a.x).abs() > (a.w + c.w) / 2.0 * 0.05
                && (c.y - a.y).abs() > (a.h + c.h) / 2.0 * 0.05
            {
                let horiz = (c.x - a.x).abs() - (a.w + c.w) / 2.0 >= (c.y - a.y).abs() - (a.h + c.h) / 2.0;
                if horiz {
                    let sx = a.x + sign(c.x - a.x) * a.w / 2.0;
                    let tx = c.x - sign(c.x - a.x) * c.w / 2.0;
                    let mx = (sx + tx) / 2.0;
                    pts = vec![(sx, a.y), (mx, a.y), (mx, c.y), (tx, c.y)];
                } else {
                    let sy = a.y + sign(c.y - a.y) * a.h / 2.0;
                    let ty = c.y - sign(c.y - a.y) * c.h / 2.0;
                    let my = (sy + ty) / 2.0;
                    pts = vec![(a.x, sy), (a.x, my), (c.x, my), (c.x, ty)];
                }
            } else {
                pts = vec![edge(a, (c.x, c.y)), edge(c, (a.x, a.y))];
            }
            let label = label_of(&pts, !e.label.is_empty());
            LEdge { i, pts, label }
        })
        .collect();
    let gs: Vec<LGroup> = graph
        .groups
        .iter()
        .map(|g| {
            let bx = g.bx.clone().unwrap_or(BoxR { x: 0.0, y: 0.0, w: 0.0, h: 0.0 });
            LGroup {
                id: g.id.clone(),
                label: g.label.clone(),
                x0: bx.x * k,
                x1: (bx.x + bx.w) * k,
                y0: bx.y * k,
                y1: (bx.y + bx.h) * k,
                depth: 0,
            }
        })
        .collect();
    finish(nodes, edges, gs, vec![], None)
}
fn finish(nodes: Vec<LNode>, edges: Vec<LEdge>, groups: Vec<LGroup>, lifelines: Vec<(f64, f64, f64)>, ymax: Option<f64>) -> Layout {
    let mut xs: Vec<f64> = nodes.iter().flat_map(|n| [n.x - n.w / 2.0, n.x + n.w / 2.0]).collect();
    let mut ys: Vec<f64> = nodes.iter().flat_map(|n| [n.y - n.h / 2.0, n.y + n.h / 2.0]).collect();
    for e in &edges {
        xs.extend(e.pts.iter().map(|p| p.0));
        ys.extend(e.pts.iter().map(|p| p.1));
    }
    for g in &groups {
        xs.extend([g.x0, g.x1]);
        ys.extend([g.y0, g.y1]);
    }
    let (min_x, max_x) = minmax(&xs);
    let (mut min_y, mut max_y) = minmax(&ys);
    if let Some(m) = ymax {
        min_y = 0.0;
        max_y = m;
    }
    Layout { nodes, edges, groups, lifelines, min_x, max_x, min_y, max_y }
}

struct VNode {
    real: bool,
    layer: usize,
    w: f64,
    h: f64,
}
#[derive(Clone)]
struct FEdge {
    i: usize,
    a: usize,
    b: usize,
    rev: bool,
}
/// `layoutGraph`: layered (longest-path layers, back edges reversed, barycentre ordering through virtual nodes), orthogonal connectors.
pub fn layout_graph(graph: &Graph, th: f64) -> Layout {
    if graph.drawio {
        return layout_drawio(graph, th);
    }
    if graph.sequence {
        return layout_sequence(graph, th);
    }
    let n_nodes = graph.nodes.len();
    let idx: HashMap<&str, usize> = graph.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
    let horiz = graph.dir == "LR" || graph.dir == "RL";
    let size: Vec<(f64, f64)> = graph
        .nodes
        .iter()
        .map(|n| {
            let s = node_size(n, th);
            if horiz { (s.1, s.0) } else { s }
        })
        .collect();
    let e_all: Vec<Option<FEdge>> = graph
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| Some(FEdge { i, a: *idx.get(e.from.as_str())?, b: *idx.get(e.to.as_str())?, rev: false }))
        .collect();
    let e_ok: Vec<FEdge> = e_all.iter().flatten().cloned().collect();
    // 1. break cycles
    let mut out: Vec<Vec<FEdge>> = vec![Vec::new(); n_nodes];
    for e in &e_ok {
        if e.a != e.b {
            out[e.a].push(e.clone());
        }
    }
    let mut state = vec![0u8; n_nodes];
    let mut back: Vec<usize> = Vec::new();
    fn dfs(u: usize, out: &[Vec<FEdge>], state: &mut [u8], back: &mut Vec<usize>) {
        state[u] = 1;
        for e in &out[u] {
            if state[e.b] == 1 {
                back.push(e.i);
            } else if state[e.b] == 0 {
                dfs(e.b, out, state, back);
            }
        }
        state[u] = 2;
    }
    for u in 0..n_nodes {
        if state[u] == 0 {
            dfs(u, &out, &mut state, &mut back);
        }
    }
    let f: Vec<FEdge> = e_ok
        .iter()
        .filter(|e| e.a != e.b)
        .map(|e| if back.contains(&e.i) { FEdge { i: e.i, a: e.b, b: e.a, rev: true } } else { e.clone() })
        .collect();
    // 2. longest-path layers
    let mut layer = vec![0usize; n_nodes];
    let mut inc = vec![0usize; n_nodes];
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n_nodes];
    for e in &f {
        adj[e.a].push(e.b);
        inc[e.b] += 1;
    }
    let mut q: std::collections::VecDeque<usize> = (0..n_nodes).filter(|&u| inc[u] == 0).collect();
    let mut deg = inc.clone();
    while let Some(u) = q.pop_front() {
        for &v in &adj[u] {
            layer[v] = layer[v].max(layer[u] + 1);
            deg[v] -= 1;
            if deg[v] == 0 {
                q.push_back(v);
            }
        }
    }
    // 3. virtual nodes
    let mut v: Vec<VNode> = (0..n_nodes).map(|i| VNode { real: true, layer: layer[i], w: size[i].0, h: size[i].1 }).collect();
    let mut chains: HashMap<usize, Vec<usize>> = HashMap::new();
    for e in &f {
        let mut mid = Vec::new();
        for l in layer[e.a] + 1..layer[e.b] {
            v.push(VNode { real: false, layer: l, w: th * 0.5, h: 0.0 });
            mid.push(v.len() - 1);
        }
        let mut c = vec![e.a];
        c.extend(mid);
        c.push(e.b);
        chains.insert(e.i, c);
    }
    let nl = v.iter().map(|x| x.layer + 1).max().unwrap_or(0);
    let mut lay: Vec<Vec<usize>> = vec![Vec::new(); nl];
    for (k, vn) in v.iter().enumerate() {
        lay[vn.layer].push(k);
    }
    // the JavaScript visits the chains in Map order: the order the edges were added
    let mut links_up: Vec<Vec<usize>> = vec![Vec::new(); v.len()];
    let mut links_down: Vec<Vec<usize>> = vec![Vec::new(); v.len()];
    for e in &f {
        let c = &chains[&e.i];
        for k in 0..c.len() - 1 {
            links_down[c[k]].push(c[k + 1]);
            links_up[c[k + 1]].push(c[k]);
        }
    }
    // 4. order each layer by the barycentre of its neighbours
    let mut pos = vec![0usize; v.len()];
    let set_pos = |lay: &Vec<Vec<usize>>, pos: &mut Vec<usize>| {
        for ly in lay {
            for (p, &k) in ly.iter().enumerate() {
                pos[k] = p;
            }
        }
    };
    set_pos(&lay, &mut pos);
    for sweep in 0..6 {
        let down = sweep % 2 == 0;
        let order: Vec<usize> = if down { (1..nl).collect() } else { (0..nl.saturating_sub(1)).rev().collect() };
        for li in order {
            let bary = |k: usize| -> f64 {
                let ns = if down { &links_up[k] } else { &links_down[k] };
                if ns.is_empty() { pos[k] as f64 } else { ns.iter().map(|&x| pos[x] as f64).sum::<f64>() / ns.len() as f64 }
            };
            let keys: HashMap<usize, f64> = lay[li].iter().map(|&k| (k, bary(k))).collect();
            lay[li].sort_by(|&a, &b| {
                let d = keys[&a] - keys[&b];
                let d = if d != 0.0 { d } else { pos[a] as f64 - pos[b] as f64 };
                d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
            });
            set_pos(&lay, &mut pos);
        }
    }
    // 5. coordinates
    let (gx, gy) = (2.5 * th, 4.0 * th);
    let mut x = vec![0.0f64; v.len()];
    let mut y = vec![0.0f64; nl];
    let mut cursor = 0.0;
    let layer_h: Vec<f64> = lay.iter().map(|ly| ly.iter().fold(0.0, |m, &k| js::max(m, v[k].h))).collect();
    for (li, ly) in lay.iter().enumerate() {
        let mut cx = 0.0;
        for &k in ly {
            x[k] = cx + v[k].w / 2.0;
            cx += v[k].w + gx;
        }
        y[li] = cursor;
        cursor += layer_h[li] + gy;
    }
    for it in 0..4 {
        let order: Vec<usize> = if it % 2 == 1 { (0..nl).rev().collect() } else { (0..nl).collect() };
        for li in order {
            let ly = &lay[li];
            let want: Vec<f64> = ly
                .iter()
                .map(|&k| {
                    let ns: Vec<usize> = links_up[k].iter().chain(links_down[k].iter()).copied().collect();
                    if ns.is_empty() { x[k] } else { ns.iter().map(|&n| x[n]).sum::<f64>() / ns.len() as f64 }
                })
                .collect();
            for p in 0..ly.len() {
                let k = ly[p];
                let lo = if p > 0 { x[ly[p - 1]] + (v[ly[p - 1]].w + v[k].w) / 2.0 + gx } else { f64::NEG_INFINITY };
                x[k] = js::max(lo, want[p]);
            }
            for p in (0..ly.len().saturating_sub(1)).rev() {
                let k = ly[p];
                let hi = x[ly[p + 1]] - (v[ly[p + 1]].w + v[k].w) / 2.0 - gx;
                if x[k] > hi {
                    x[k] = hi;
                }
            }
            for p in 1..ly.len() {
                let k = ly[p];
                let lo = x[ly[p - 1]] + (v[ly[p - 1]].w + v[k].w) / 2.0 + gx;
                if x[k] < lo {
                    x[k] = lo;
                }
            }
        }
    }
    let yc: Vec<f64> = y.iter().enumerate().map(|(li, t)| t + layer_h[li] / 2.0).collect();
    let min_x = v.iter().enumerate().map(|(k, vn)| x[k] - vn.w / 2.0).fold(f64::INFINITY, js::min);
    for xk in x.iter_mut() {
        *xk -= min_x;
    }
    // 6. orthogonal connectors
    let gap_top: Vec<f64> = (0..nl).map(|li| y[li] + layer_h[li]).collect();
    let mut crossing: Vec<Vec<(usize, usize)>> = vec![Vec::new(); nl]; // (edge i, k)
    for e in &f {
        let c = &chains[&e.i];
        for k in 0..c.len() - 1 {
            crossing[v[c[k]].layer].push((e.i, k));
        }
    }
    let mut track: HashMap<(usize, usize), f64> = HashMap::new();
    for (li, list) in crossing.iter_mut().enumerate() {
        list.sort_by(|p, r| (x[chains[&p.0][p.1]] - x[chains[&r.0][r.1]]).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        for (j, c) in list.iter().enumerate() {
            track.insert(*c, gap_top[li] + gy * (j as f64 + 1.0) / (list.len() as f64 + 1.0));
        }
    }
    let mut port_n: HashMap<(char, usize), usize> = HashMap::new();
    let mut port_count: HashMap<(char, usize), usize> = HashMap::new();
    for e in &f {
        *port_count.entry(('o', e.a)).or_insert(0) += 1;
        *port_count.entry(('i', e.b)).or_insert(0) += 1;
    }
    let mut routes: HashMap<usize, Vec<(f64, f64)>> = HashMap::new();
    let mut ordered = f.clone();
    ordered.sort_by(|p, r| (x[chains[&p.i][1]] - x[chains[&r.i][1]]).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
    for e in &ordered {
        let c = &chains[&e.i];
        let mut port_x = |key: char, k: usize, total: usize| -> f64 {
            let j = *port_n.get(&(key, k)).unwrap_or(&0);
            port_n.insert((key, k), j + 1);
            let w = v[k].w * 0.7;
            if total > 1 { x[k] - w / 2.0 + w * (j as f64 + 0.5) / total as f64 } else { x[k] }
        };
        let sx = port_x('o', e.a, port_count[&('o', e.a)]);
        let tx = port_x('i', e.b, port_count[&('i', e.b)]);
        let mut pts = vec![(sx, yc[v[e.a].layer] + v[e.a].h / 2.0)];
        let mut cx = sx;
        for k in 0..c.len() - 1 {
            let next = if k + 2 == c.len() { tx } else { x[c[k + 1]] };
            let ty = track[&(e.i, k)];
            pts.push((cx, ty));
            pts.push((next, ty));
            cx = next;
            if k + 2 < c.len() {
                pts.push((cx, yc[v[c[k + 1]].layer]));
            }
        }
        pts.push((tx, yc[v[e.b].layer] - v[e.b].h / 2.0));
        if e.rev {
            pts.reverse();
        }
        routes.insert(e.i, pts);
    }
    for e in &e_ok {
        if e.a == e.b {
            let k = e.a;
            let (r, yy, d) = (x[k] + v[k].w / 2.0, yc[v[k].layer], th * 1.2);
            routes
                .insert(e.i, vec![(r, yy - v[k].h * 0.2), (r + d, yy - v[k].h * 0.2), (r + d, yy + v[k].h * 0.2), (r, yy + v[k].h * 0.2)]);
        }
    }
    // turn it
    let (flip_y, flip_x) = (graph.dir == "BT", graph.dir == "RL");
    let tr = |px: f64, py: f64| -> (f64, f64) {
        let (mut xx, mut yy) = (px, py);
        if horiz {
            std::mem::swap(&mut xx, &mut yy);
        }
        if flip_y {
            yy = -yy;
        }
        if flip_x {
            xx = -xx;
        }
        (xx, yy)
    };
    let nodes: Vec<LNode> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let c = tr(x[i], yc[v[i].layer]);
            let s = node_size(n, th);
            LNode { id: n.id.clone(), x: c.0, y: c.1, w: s.0, h: s.1 }
        })
        .collect();
    let edges: Vec<LEdge> = graph
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let pts: Vec<(f64, f64)> = routes.get(&i).map(|r| r.iter().map(|p| tr(p.0, p.1)).collect()).unwrap_or_default();
            let label = label_of(&pts, !e.label.is_empty());
            LEdge { i, pts, label }
        })
        .collect();
    let groups = group_rects(graph, &nodes, th);
    let _ = v.iter().filter(|x| x.real).count();
    finish(nodes, edges, groups, vec![], None)
}

/// A box round each subgraph's blocks (and its inner subgraphs), padded; the title sits in extra room on top. y grows down.
fn group_rects(graph: &Graph, nodes: &[LNode], th: f64) -> Vec<LGroup> {
    let gs = &graph.groups;
    if gs.is_empty() {
        return vec![];
    }
    let by_id: HashMap<&str, usize> = gs.iter().enumerate().map(|(i, g)| (g.id.as_str(), i)).collect();
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); gs.len()];
    for (i, g) in gs.iter().enumerate() {
        if let Some(p) = g.parent.as_deref()
            && let Some(&pi) = by_id.get(p)
        {
            kids[pi].push(i);
        }
    }
    let mut own: Vec<Vec<usize>> = vec![Vec::new(); gs.len()];
    for (i, n) in graph.nodes.iter().enumerate() {
        if let Some(g) = n.group.as_deref()
            && let Some(&gi) = by_id.get(g)
        {
            own[gi].push(i);
        }
    }
    let mut out: Vec<Option<LGroup>> = vec![None; gs.len()];
    #[allow(clippy::too_many_arguments)]
    fn walk(
        i: usize,
        gs: &[Group],
        kids: &[Vec<usize>],
        own: &[Vec<usize>],
        nodes: &[LNode],
        th: f64,
        out: &mut Vec<Option<LGroup>>,
        order: &mut Vec<usize>,
        depthguard: usize,
    ) -> Option<(f64, f64, f64, f64, usize)> {
        if depthguard > 500 {
            return None;
        }
        let (mut x0, mut y0, mut x1, mut y1, mut depth) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, 0usize);
        for &ni in &own[i] {
            let n = &nodes[ni];
            x0 = js::min(x0, n.x - n.w / 2.0);
            x1 = js::max(x1, n.x + n.w / 2.0);
            y0 = js::min(y0, n.y - n.h / 2.0);
            y1 = js::max(y1, n.y + n.h / 2.0);
        }
        for &k in &kids[i] {
            if let Some(r) = walk(k, gs, kids, own, nodes, th, out, order, depthguard + 1) {
                x0 = js::min(x0, r.0);
                x1 = js::max(x1, r.1);
                y0 = js::min(y0, r.2);
                y1 = js::max(y1, r.3);
                depth = depth.max(r.4 + 1);
            }
        }
        if x0 == f64::INFINITY {
            return None;
        }
        let pad = th * 1.2;
        let r = (x0 - pad, x1 + pad, y0 - pad - th * 2.0, y1 + pad, depth);
        out[i] = Some(LGroup { id: gs[i].id.clone(), label: gs[i].label.clone(), x0: r.0, x1: r.1, y0: r.2, y1: r.3, depth });
        order.push(i);
        Some(r)
    }
    let mut order = Vec::new();
    for (i, g) in gs.iter().enumerate() {
        if g.parent.as_deref().is_none_or(|p| !by_id.contains_key(p)) {
            walk(i, gs, &kids, &own, nodes, th, &mut out, &mut order, 0);
        }
    }
    // a Map keeps the order of first insertion (the id), later writes keep the slot
    let mut seen: Vec<String> = Vec::new();
    let mut res: Vec<LGroup> = Vec::new();
    for i in order {
        if let Some(g) = out[i].clone() {
            if let Some(p) = seen.iter().position(|s| *s == g.id) {
                res[p] = g;
            } else {
                seen.push(g.id.clone());
                res.push(g);
            }
        }
    }
    res
}

/// Sequence diagrams: blocks across the top, a dashed lifeline under each, one message per row.
fn layout_sequence(graph: &Graph, th: f64) -> Layout {
    let p = &graph.nodes;
    let idx: HashMap<&str, usize> = p.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
    let size: Vec<(f64, f64)> = p.iter().map(|n| node_size(n, th)).collect();
    let box_h = size.iter().fold(f64::NEG_INFINITY, |m, s| js::max(m, s.1));
    let mut gap = vec![2.5 * th; p.len().saturating_sub(1)];
    for e in &graph.edges {
        if let (Some(&a), Some(&b)) = (idx.get(e.from.as_str()), idx.get(e.to.as_str())) {
            let (lo, hi) = (a.min(b), a.max(b));
            if lo == hi {
                continue;
            }
            let w = (e.label.encode_utf16().count() as f64 * th * 0.8 * 0.62 + 2.0 * th) / (hi - lo) as f64;
            for g in gap.iter_mut().take(hi).skip(lo) {
                *g = js::max(*g, w);
            }
        }
    }
    let mut cx: Vec<f64> = Vec::new();
    let mut acc = 0.0;
    for i in 0..p.len() {
        if i > 0 {
            acc = js::max(acc + gap[i - 1], cx[i - 1] + size[i - 1].0 / 2.0 + size[i].0 / 2.0 + 1.5 * th);
        }
        cx.push(if i > 0 { acc } else { size[0].0 / 2.0 });
        acc = cx[i];
    }
    let (row, top) = (3.4 * th, box_h + 2.6 * th);
    let edges: Vec<LEdge> = graph
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let (Some(&a), Some(&b)) = (idx.get(e.from.as_str()), idx.get(e.to.as_str())) else {
                return LEdge { i, pts: vec![], label: None };
            };
            let y = top + i as f64 * row;
            if a == b {
                let d = th * 1.4;
                return LEdge {
                    i,
                    pts: vec![(cx[a], y - th * 0.4), (cx[a] + d, y - th * 0.4), (cx[a] + d, y + th * 0.9), (cx[a], y + th * 0.9)],
                    label: if e.label.is_empty() { None } else { Some(LLabel { x: cx[a] + d, y: y + th * 0.25, vertical: true }) },
                };
            }
            LEdge {
                i,
                pts: vec![(cx[a], y), (cx[b], y)],
                label: if e.label.is_empty() { None } else { Some(LLabel { x: (cx[a] + cx[b]) / 2.0, y, vertical: false }) },
            }
        })
        .collect();
    let bottom = top + graph.edges.len() as f64 * row;
    let nodes: Vec<LNode> =
        p.iter().enumerate().map(|(i, n)| LNode { id: n.id.clone(), x: cx[i], y: box_h / 2.0, w: size[i].0, h: box_h }).collect();
    let lifelines: Vec<(f64, f64, f64)> = (0..p.len()).map(|i| (cx[i], box_h, bottom)).collect();
    let xs: Vec<f64> =
        nodes.iter().flat_map(|n| [n.x - n.w / 2.0, n.x + n.w / 2.0]).chain(edges.iter().flat_map(|e| e.pts.iter().map(|q| q.0))).collect();
    let (min_x, max_x) = minmax(&xs);
    Layout { nodes, edges, groups: vec![], lifelines, min_x, max_x, min_y: 0.0, max_y: bottom }
}

// ---------------------------------------------------------------------------------------------- objects

#[derive(Clone, Debug, PartialEq)]
pub enum Ent {
    /// `pts` are (x, y, bulge)
    Poly {
        layer: String,
        closed: bool,
        linetype: Option<String>,
        pts: Vec<(f64, f64, f64)>,
        diagram: Option<String>,
    },
    Text {
        layer: String,
        x: f64,
        y: f64,
        h: f64,
        rot: f64,
        s: String,
        ha: String,
        va: String,
        wf: f64,
    },
    Hatch {
        layer: String,
        solid: bool,
        loops: Vec<Vec<f64>>,
    },
}
fn arrow_head(from: (f64, f64), to: (f64, f64), s: f64) -> Vec<f64> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let d = {
        let h = hypot(dx, dy);
        if h == 0.0 || h.is_nan() { 1.0 } else { h }
    };
    let (ux, uy) = (dx / d, dy / d);
    vec![
        to.0,
        to.1,
        to.0 - ux * s - uy * s * 0.35,
        to.1 - uy * s + ux * s * 0.35,
        to.0 - ux * s + uy * s * 0.35,
        to.1 - uy * s - ux * s * 0.35,
        to.0,
        to.1,
    ]
}
/// `diagramEntities`: the drawing's objects for a laid-out diagram; its top-left sits at (x, y) and it grows down.
pub fn diagram_entities(graph: &Graph, layout: &Layout, x: f64, y: f64, th: f64, layer: &str) -> Vec<Ent> {
    let xx = |px: f64| x + px - layout.min_x;
    let yy = |py: f64| y - (py - layout.min_y);
    let l = layer.to_string();
    let mut ents = Vec::new();
    let text = |x: f64, y: f64, h: f64, s: &str, ha: &str, va: &str| Ent::Text {
        layer: l.clone(),
        x,
        y,
        h,
        rot: 0.0,
        s: s.into(),
        ha: ha.into(),
        va: va.into(),
        wf: 1.0,
    };
    for g in &layout.groups {
        let (gx0, gx1, gy0, gy1) = (xx(g.x0), xx(g.x1), yy(g.y1), yy(g.y0));
        ents.push(Ent::Poly {
            layer: l.clone(),
            closed: true,
            linetype: Some("DASHED".into()),
            pts: vec![(gx0, gy0, 0.0), (gx1, gy0, 0.0), (gx1, gy1, 0.0), (gx0, gy1, 0.0)],
            diagram: Some(format!("group:{}", g.id)),
        });
        if !g.label.is_empty() {
            ents.push(text(gx0 + th * 0.8, gy1 - th * 1.2, th * 0.9, &g.label, "left", "middle"));
        }
    }
    for ll in &layout.lifelines {
        ents.push(Ent::Poly {
            layer: l.clone(),
            closed: false,
            linetype: Some("DASHED".into()),
            pts: vec![(xx(ll.0), yy(ll.1), 0.0), (xx(ll.0), yy(ll.2), 0.0)],
            diagram: None,
        });
    }
    for (i, n) in graph.nodes.iter().enumerate() {
        let Some(p) = layout.nodes.get(i) else { continue };
        let (cx, cy) = (xx(p.x), yy(p.y));
        let (x0, x1, y0, y1) = (cx - p.w / 2.0, cx + p.w / 2.0, cy - p.h / 2.0, cy + p.h / 2.0);
        if n.shape == "text" {
            if !n.label.is_empty() {
                ents.push(text(cx, cy, th, &n.label, "center", "middle"));
            }
            continue;
        }
        let pts: Vec<(f64, f64, f64)> = match n.shape.as_str() {
            "ellipse" => {
                let nn = 36usize;
                (0..nn)
                    .map(|j| {
                        (
                            cx + (j as f64 / nn as f64 * 2.0 * std::f64::consts::PI).cos() * p.w / 2.0,
                            cy + (j as f64 / nn as f64 * 2.0 * std::f64::consts::PI).sin() * p.h / 2.0,
                            0.0,
                        )
                    })
                    .collect()
            }
            "diamond" => vec![(x0, cy, 0.0), (cx, y0, 0.0), (x1, cy, 0.0), (cx, y1, 0.0)],
            "round" => {
                let r = js::min(p.h / 2.0, p.w / 2.0);
                vec![(x0 + r, y0, 0.0), (x1 - r, y0, 1.0), (x1 - r, y1, 0.0), (x0 + r, y1, 1.0)]
            }
            _ => vec![(x0, y0, 0.0), (x1, y0, 0.0), (x1, y1, 0.0), (x0, y1, 0.0)],
        };
        ents.push(Ent::Poly { layer: l.clone(), closed: true, linetype: None, pts, diagram: Some(n.id.clone()) });
        if !n.label.is_empty() {
            ents.push(text(cx, cy, th, &n.label, "center", "middle"));
        }
    }
    for (i, e) in graph.edges.iter().enumerate() {
        let Some(r) = layout.edges.get(i) else { continue };
        if r.pts.len() < 2 {
            continue;
        }
        let pts: Vec<(f64, f64)> = r.pts.iter().map(|p| (xx(p.0), yy(p.1))).collect();
        let head = th * 0.9;
        let cut = |at_end: bool| -> (f64, f64) {
            let n = pts.len();
            let (a, bb) = if at_end { (pts[n - 1], pts[n - 2]) } else { (pts[0], pts[1]) };
            let d = {
                let h = hypot(a.0 - bb.0, a.1 - bb.1);
                if h == 0.0 || h.is_nan() { 1.0 } else { h }
            };
            (a.0 + (bb.0 - a.0) / d * js::min(head * 0.5, d), a.1 + (bb.1 - a.1) / d * js::min(head * 0.5, d))
        };
        let mut line: Vec<(f64, f64, f64)> = pts.iter().map(|p| (p.0, p.1, 0.0)).collect();
        let end = e.arrow == "end" || e.arrow == "both";
        let start = e.arrow == "start" || e.arrow == "both";
        if end {
            let c = cut(true);
            let n = line.len();
            line[n - 1] = (c.0, c.1, 0.0);
        }
        if start {
            let c = cut(false);
            line[0] = (c.0, c.1, 0.0);
        }
        ents.push(Ent::Poly {
            layer: l.clone(),
            closed: false,
            linetype: if e.dashed { Some("DASHED".into()) } else { None },
            pts: line,
            diagram: None,
        });
        let n = pts.len();
        if end {
            ents.push(Ent::Hatch { layer: l.clone(), solid: true, loops: vec![arrow_head(pts[n - 2], pts[n - 1], head)] });
        }
        if start {
            ents.push(Ent::Hatch { layer: l.clone(), solid: true, loops: vec![arrow_head(pts[1], pts[0], head)] });
        }
        if let Some(lab) = &r.label {
            let (lx, ly) = (xx(lab.x), yy(lab.y));
            ents.push(text(
                lx + if lab.vertical { th * 0.4 } else { 0.0 },
                ly + if lab.vertical { 0.0 } else { th * 0.35 },
                th * 0.8,
                &e.label,
                if lab.vertical { "left" } else { "center" },
                if lab.vertical { "middle" } else { "baseline" },
            ));
        }
    }
    ents
}
