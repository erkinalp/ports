//! cam-postdef.js — PartCraft's post-processor file format (DOM-free), the parser half of the module (slice PAR-003):
//! `parsePost(text)` → def (throws [`PostError`] with `.line`), [`POST_EVENTS`] and [`POST_VARS`] (what the editor
//! lists). The runner (`renderPost` over a program) remains for a later slice.
//!
//! The file (one statement a line; blank lines and lines starting // are ignored; `end` closes `on`, `if` and `for`):
//!
//!   post fanuc                        id (letters, digits, - _)
//!   name Fanuc-style control (.nc)    shown in the Control list
//!   extension nc
//!   line-numbers 10                   N10, N20 … on every `emit` line; `off` for none. Options after the step (0.14,
//!                                     conversational controls): `from 0` the first number (default: the step), `bare`
//!                                     the number alone with no letter (0, 1, 2 …), `all` raw and comment lines are
//!                                     counted too
//!   helical-arcs lines                an arc that also changes the tool-axis position is written as short lines
//!   decimal-point yes                 10. instead of 10 (comments never carry the point)
//!   canned-cycles yes                 no = holes are written as the moves they stand for
//!   modal motion G0 G1 G2 G3          words of a group are written only when they change
//!   dwell-cycles drill peck chipbreak (0.15 MW.742) the canned cycles this post can give a wait
//!   machine lathe                     (0.11) the post writes turning programs; lathe-x diameter | radius
//!
//!   on <event>
//!     raw TEXT              a line exactly as typed (after {…} are filled in), no line number
//!     comment TEXT          (TEXT) with ASCII only and no brackets inside
//!     emit WORD WORD …      a line of words; words that come out empty are left out; no words, no line
//!     word WORD …           add words to the line being built; `emit` alone ends it
//!     if EXPR … else … end  · for tool in tools … end
//!     set NAME EXPR         · reset NAME …  (a modal group, an address letter like Z, or at.z)
//!     do rapid X Y Z        run the rapid event for a point
//!   end
//!
//! A word is typed text with {variable|filter} holes. Suffix ~ makes it modal, suffix ! forces it to be written.
//! Filters: upper lower pad:N cut:N safe int ident, and for numbers sign and dec:N. EXPR: a variable, a number,
//! yes/no/none, text, `a??b`, `a == b`, `a != b`, `not a`, `a and b`, `a or b`. A name that is not a variable is plain
//! text. Events, in the order a program runs them: start · (per operation) operation · tool-change · index · spindle ·
//! approach · coolant-on · rapid · feed · arc · cycle-start · cycle-hole · cycle-end · dwell · end.

use crate::cam_fmt::safe_comment;
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// `PostError`: a parse error with its line and language key; the message is the language catalog's text.
#[derive(Clone, Debug)]
pub struct PostError {
    pub line: usize,
    pub key: &'static str,
    pub message: String,
}

impl PostError {
    fn at(line: usize, key: &'static str, params: &[(&str, F)]) -> Self {
        let mut vars: Vec<(&str, F)> = vec![("line", F::N(line as f64))];
        vars.extend(params.iter().cloned());
        PostError { line, key, message: t(key, &vars) }
    }
    fn plain(line: usize, key: &'static str) -> Self {
        Self::at(line, key, &[])
    }
}

/// Events and the variables each one sees (names; the editor's reference list).
pub const POST_VARS: [(&str, &[&str]); 14] = [
    (
        "global",
        &[
            "name",
            "program",
            "setup.axis",
            "setup.origin",
            "setup.coolant",
            "stock.kind",
            "stock.d",
            "stock.sx",
            "stock.sy",
            "stock.sz",
            "stock.minx",
            "stock.miny",
            "stock.minz",
            "stock.maxx",
            "stock.maxy",
            "stock.maxz",
            "cool",
            "offset",
            "at.x",
            "at.y",
            "at.z",
            "at.f",
            "kin",
            "rotary",
            "tcp",
            "rot.a",
            "rot.b",
            "rot.c",
            "pivot.x",
            "pivot.y",
            "pivot.z",
        ],
    ),
    ("tool", &["tool.number", "tool.desc", "tool.kind", "tool.d", "tool.flutes", "tool.fluteLen", "tool.nose"]),
    ("operation", &["op.name", "op.type", "op.kind", "op.tilt", "op.turn"]),
    ("toolChange", &["previous"]),
    ("spindle", &["rpm", "spin.mode", "spin.css", "spin.max"]),
    ("rotary", &["rot.moved", "inverse", "invf"]),
    ("probe", &["probe.n", "probe.k", "probe.axis", "probe.kind", "probe.action", "probe.expect", "probe.cx", "probe.cy"]),
    ("thread", &["thread.lead"]),
    ("dwell", &["dwell.s", "dwell.ms"]),
    ("approach", &["first.x", "first.y", "first.z"]),
    ("coolant", &["coolant.mode"]),
    ("motion", &["x", "y", "z", "f", "moved"]),
    ("arc", &["arc.g", "arc.i", "arc.j", "arc.cx", "arc.cy"]),
    (
        "cycle",
        &[
            "cycle.kind",
            "cycle.init",
            "feed",
            "code",
            "hole.x",
            "hole.y",
            "hole.z",
            "hole.r",
            "hole.q",
            "hole.top",
            "hole.return",
            "hole.first",
            "hole.depth",
            "hole.clear",
            "hole.clear2",
            "hole.pass",
        ],
    ),
];

/// The events a post can fill, in the order a program runs them, and the variable groups each sees.
pub const POST_EVENTS: [(&str, &[&str]); 21] = [
    ("start", &["global", "tool"]),
    ("operation", &["global", "operation"]),
    ("tool-change", &["global", "tool", "toolChange"]),
    ("spindle", &["global", "spindle"]),
    ("approach", &["global", "tool", "approach"]),
    ("coolant-on", &["global", "coolant"]),
    ("rapid", &["global", "motion"]),
    ("feed", &["global", "motion"]),
    ("arc", &["global", "motion", "arc"]),
    ("cycle-start", &["global", "cycle", "dwell"]),
    ("cycle-hole", &["global", "cycle", "dwell"]),
    ("cycle-end", &["global", "cycle", "dwell"]),
    ("dwell", &["global", "dwell"]),
    ("end", &["global"]),
    ("index", &["global", "tool", "approach"]),
    ("rapid-rotary", &["global", "motion", "rotary"]),
    ("feed-rotary", &["global", "motion", "rotary"]),
    ("rotary-end", &["global"]),
    ("probe-move", &["global", "motion", "probe"]),
    ("probe-set", &["global", "probe"]),
    ("thread", &["global", "motion", "thread"]),
];

const NAMESPACES: [&str; 16] =
    ["tool", "op", "stock", "setup", "first", "hole", "arc", "at", "cycle", "coolant", "rot", "probe", "thread", "spin", "pivot", "dwell"];
const FILTERS: [&str; 5] = ["upper", "lower", "safe", "int", "ident"];
const NUM_FILTERS: [&str; 2] = ["sign", "dec"];

fn known_var(name: &str) -> bool {
    POST_VARS.iter().any(|(_, vs)| vs.contains(&name))
}

fn id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}
fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
/// `s.trim().split(/\s+/).filter(Boolean)`.
fn split_ws(s: &str) -> Vec<&str> {
    let t = js::trim(s);
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in t.char_indices() {
        if js::is_ws(c) {
            if let Some(a) = start.take() {
                out.push(&t[a..i]);
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(a) = start {
        out.push(&t[a..]);
    }
    out
}
/// `String(text).replace(/\r\n?/g, '\n')`.
fn normalize_newlines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\r' {
            if it.peek() == Some(&'\n') {
                it.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    out
}
/// `^[A-Za-z_][\w.]*$` → the identifier when it matches.
fn ident_all(s: &str, allow_dot: bool) -> bool {
    let mut it = s.chars();
    let Some(first) = it.next() else { return false };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    it.all(|c| is_word_char(c) || (allow_dot && c == '.'))
}
/// `^-?\d+(\.\d+)?$`.
fn is_number(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0usize;
    if b.first() == Some(&b'-') {
        i = 1;
    }
    let d = b.iter().skip(i).take_while(|c| c.is_ascii_digit()).count();
    if d == 0 {
        return false;
    }
    i += d;
    if i == b.len() {
        return true;
    }
    if b.get(i) != Some(&b'.') {
        return false;
    }
    i += 1;
    let f = b.iter().skip(i).take_while(|c| c.is_ascii_digit()).count();
    f > 0 && i + f == b.len()
}

struct Ctx {
    names: HashSet<String>,
    group_of: HashMap<String, String>,
}

fn lit(v: Value) -> Value {
    jv::obj(vec![("k", "lit".into()), ("v", v)])
}
fn var(name: &str) -> Value {
    jv::obj(vec![("k", "var".into()), ("name", name.into())])
}

fn parse_operand(tok: &str, ctx: &Ctx, ln: usize) -> Result<Value, PostError> {
    if let Some((a, b)) = tok.split_once("??") {
        return Ok(jv::obj(vec![("k", "co".into()), ("a", parse_operand(a, ctx, ln)?), ("b", parse_operand(b, ctx, ln)?)]));
    }
    match tok {
        "yes" | "true" => return Ok(lit(Value::Bool(true))),
        "no" | "false" => return Ok(lit(Value::Bool(false))),
        "none" | "null" => return Ok(lit(Value::Null)),
        _ => {}
    }
    if is_number(tok) {
        return Ok(lit(jv::num(js::str_num(tok))));
    }
    if tok.len() >= 2 && tok.starts_with('"') && tok.ends_with('"') && !tok[1..tok.len() - 1].contains('"') {
        return Ok(lit(tok[1..tok.len() - 1].into()));
    }
    if ident_all(tok, true) {
        if known_var(tok) || ctx.names.contains(tok) {
            return Ok(var(tok));
        }
        if let Some((ns, _)) = tok.split_once('.')
            && NAMESPACES.contains(&ns)
        {
            return Err(PostError::at(ln, "cam.post.err.unknown_var", &[("name", F::S(tok.to_string()))]));
        }
        return Ok(lit(tok.into()));
    }
    Err(PostError::at(ln, "cam.post.err.bad_expr", &[("text", F::S(tok.to_string()))]))
}

struct Toks<'a> {
    toks: Vec<&'a str>,
    i: usize,
    line: usize,
    src: &'a str,
}
impl<'a> Toks<'a> {
    fn bad(&self) -> PostError {
        PostError::at(self.line, "cam.post.err.bad_expr", &[("text", F::S(self.src.to_string()))])
    }
    fn peek(&self) -> Option<&'a str> {
        self.toks.get(self.i).copied()
    }
    fn or(&mut self, ctx: &Ctx) -> Result<Value, PostError> {
        let mut a = self.and(ctx)?;
        while self.peek() == Some("or") {
            self.i += 1;
            let b = self.and(ctx)?;
            a = jv::obj(vec![("k", "or".into()), ("a", a), ("b", b)]);
        }
        Ok(a)
    }
    fn and(&mut self, ctx: &Ctx) -> Result<Value, PostError> {
        let mut a = self.not(ctx)?;
        while self.peek() == Some("and") {
            self.i += 1;
            let b = self.not(ctx)?;
            a = jv::obj(vec![("k", "and".into()), ("a", a), ("b", b)]);
        }
        Ok(a)
    }
    fn not(&mut self, ctx: &Ctx) -> Result<Value, PostError> {
        if self.peek() == Some("not") {
            self.i += 1;
            let a = self.not(ctx)?;
            return Ok(jv::obj(vec![("k", "not".into()), ("a", a)]));
        }
        self.cmp(ctx)
    }
    fn cmp(&mut self, ctx: &Ctx) -> Result<Value, PostError> {
        let Some(tok) = self.peek() else { return Err(self.bad()) };
        self.i += 1;
        let a = parse_operand(tok, ctx, self.line)?;
        if let Some(op) = self.peek().filter(|o| *o == "==" || *o == "!=") {
            self.i += 1;
            let Some(bt) = self.peek() else { return Err(self.bad()) };
            self.i += 1;
            let b = parse_operand(bt, ctx, self.line)?;
            return Ok(jv::obj(vec![("k", "cmp".into()), ("op", op.into()), ("a", a), ("b", b)]));
        }
        Ok(a)
    }
}

fn parse_expr(s: &str, ctx: &Ctx, ln: usize) -> Result<Value, PostError> {
    let toks = split_ws(s);
    if toks.is_empty() {
        return Err(PostError::plain(ln, "cam.post.err.empty_expr"));
    }
    let mut p = Toks { toks, i: 0, line: ln, src: s };
    let e = p.or(ctx)?;
    if p.i < p.toks.len() {
        return Err(p.bad());
    }
    Ok(e)
}

/// `{expr|filter}` holes → parts `[string | {e, filters}]`.
fn parse_template(text: &str, ctx: &Ctx, ln: usize) -> Result<Vec<Value>, PostError> {
    let mut parts: Vec<Value> = Vec::new();
    let mut i = 0usize;
    while i < text.len() {
        let Some(o) = text[i..].find('{').map(|x| x + i) else {
            parts.push(text[i..].into());
            break;
        };
        if o > i {
            parts.push(text[i..o].into());
        }
        let Some(c) = text[o..].find('}').map(|x| x + o) else { return Err(PostError::plain(ln, "cam.post.err.unclosed")) };
        let inner = &text[o + 1..c];
        let mut segs = inner.split('|');
        let ex = segs.next().unwrap_or("");
        let mut filters: Vec<Value> = Vec::new();
        for f in segs {
            let (name, arg) = match f.splitn(3, ':').collect::<Vec<_>>().as_slice() {
                [n] => (*n, None),
                [n, a, ..] => (*n, Some(*a)),
                _ => (f, None),
            };
            if name == "dec" {
                let ok = arg.is_some_and(|a| a.len() == 1 && matches!(a.as_bytes()[0], b'0'..=b'6'));
                if !ok {
                    return Err(PostError::at(ln, "cam.post.err.filter_arg", &[("name", F::S(name.to_string()))]));
                }
                let n: usize = arg.and_then(|a| a.parse().ok()).unwrap_or(0);
                filters.push(jv::obj(vec![("name", name.into()), ("n", jv::num(js::f(n)))]));
                continue;
            }
            if name == "pad" || name == "cut" {
                let ok = arg.is_some_and(|a| !a.is_empty() && a.len() <= 3 && a.bytes().all(|b| b.is_ascii_digit()));
                if !ok {
                    return Err(PostError::at(ln, "cam.post.err.filter_arg", &[("name", F::S(name.to_string()))]));
                }
                let n: usize = arg.and_then(|a| a.parse().ok()).unwrap_or(0);
                filters.push(jv::obj(vec![("name", name.into()), ("n", jv::num(js::f(n)))]));
                continue;
            }
            if !FILTERS.contains(&name) && !NUM_FILTERS.contains(&name) {
                return Err(PostError::at(ln, "cam.post.err.unknown_filter", &[("name", F::S(name.to_string()))]));
            }
            filters.push(jv::obj(vec![("name", name.into())]));
        }
        let e = parse_operand(js::trim(ex), ctx, ln)?;
        parts.push(jv::obj(vec![("e", e), ("filters", Value::Array(filters))]));
        i = c + 1;
    }
    Ok(parts)
}

/// Split a words line on spaces outside { }.
fn split_words(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut d = 0i32;
    for ch in s.chars() {
        if ch == '{' {
            d += 1;
        }
        if ch == '}' {
            d = (d - 1).max(0);
        }
        if ch == ' ' && d == 0 {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The `^([A-Za-z])\{([^{}|]+)((?:\|[^{}|]+)*)\}$` match of a word: (address letter, the expression text).
fn word_head(core: &str) -> Option<(char, &str)> {
    let b = core.as_bytes();
    if b.len() < 4 || !b[0].is_ascii_alphabetic() || b[1] != b'{' || *b.last()? != b'}' {
        return None;
    }
    let inside = &core[2..core.len() - 1];
    let mut segs = inside.split('|');
    let first = segs.next()?;
    if first.is_empty() || !first.chars().all(|c| c != '{' && c != '}' && c != '|') {
        return None;
    }
    for seg in segs {
        if seg.is_empty() || !seg.chars().all(|c| c != '{' && c != '}' && c != '|') {
            return None;
        }
    }
    Some((char::from(b[0]), first))
}

fn parse_word(w: &str, ctx: &Ctx, ln: usize) -> Result<Value, PostError> {
    let mut modal = false;
    let mut force = false;
    let mut core: &str = w;
    if core.ends_with('!') {
        force = true;
        core = &core[..core.len() - 1];
    }
    if core.ends_with('~') {
        modal = true;
        core = &core[..core.len() - 1];
    }
    if force && !modal {
        return Err(PostError::at(ln, "cam.post.err.force_alone", &[("word", F::S(w.to_string()))]));
    }
    let head = word_head(core);
    let parts = parse_template(core, ctx, ln)?;
    let (addr, expr) = match head {
        Some((letter, ex)) => (Value::String(letter.to_string()), parse_operand(js::trim(ex), ctx, ln)?),
        None => (Value::Null, Value::Null),
    };
    let filters = if head.is_some() {
        let mut kept = Vec::new();
        if let Some(fs) = parts.get(1).and_then(|p| p.get("filters")).and_then(Value::as_array) {
            for f in fs {
                let name = f.get("name").and_then(Value::as_str).unwrap_or("");
                if NUM_FILTERS.contains(&name) {
                    kept.push(f.clone());
                }
            }
        }
        kept
    } else {
        Vec::new()
    };
    let has_hole = parts.iter().any(|p| !p.is_string());
    if modal && !has_hole && !ctx.group_of.contains_key(core) && head.is_none() {
        return Err(PostError::at(ln, "cam.post.err.not_in_group", &[("word", F::S(core.to_string()))]));
    }
    Ok(jv::obj(vec![
        ("parts", Value::Array(parts)),
        ("modal", Value::Bool(modal)),
        ("force", Value::Bool(force)),
        ("addr", addr),
        ("expr", expr),
        ("src", core.into()),
        ("filters", Value::Array(filters)),
    ]))
}

fn ws_prefix(s: &str) -> (usize, usize) {
    let mut count = 0usize;
    let mut bytes = 0usize;
    for c in s.chars() {
        if js::is_ws(c) {
            count += 1;
            bytes += c.len_utf8();
        } else {
            break;
        }
    }
    (count, bytes)
}

/// `^(\d{1,4})((?:\s+(?:from\s+\d{1,5}|bare|all))*)$` → (step, bare, all, from).
fn line_numbers(rest: &str) -> Option<(i64, bool, bool, Option<i64>)> {
    let b = rest.as_bytes();
    let d = b.iter().take_while(|c| c.is_ascii_digit()).count();
    if d == 0 || d > 4 {
        return None;
    }
    let step: i64 = rest[..d].parse().ok()?;
    let mut bare = false;
    let mut all = false;
    let mut from: Option<i64> = None;
    let mut rest_s = &rest[d..];
    loop {
        let (cnt, bytes) = ws_prefix(rest_s);
        if cnt == 0 {
            break;
        }
        let tail = &rest_s[bytes..];
        if let Some(t) = tail.strip_prefix("bare") {
            bare = true;
            rest_s = t;
        } else if let Some(t) = tail.strip_prefix("all") {
            all = true;
            rest_s = t;
        } else if let Some(after_from) = tail.strip_prefix("from") {
            let (cnt2, bytes2) = ws_prefix(after_from);
            if cnt2 == 0 {
                return None;
            }
            let digits = after_from[bytes2..].as_bytes().iter().take_while(|c| c.is_ascii_digit()).count();
            if digits == 0 || digits > 5 {
                return None;
            }
            from = Some(after_from[bytes2..bytes2 + digits].parse().ok()?);
            rest_s = &after_from[bytes2 + digits..];
        } else {
            return None;
        }
    }
    if !rest_s.is_empty() {
        return None;
    }
    Some((step, bare, all, from))
}

enum Frame {
    On { idx: usize, nodes: Vec<Value> },
    If { cond: Value, then: Vec<Value>, els: Vec<Value>, in_else: bool, elsed: bool },
    For { v: String, body: Vec<Value> },
}

impl Frame {
    fn nodes_mut(&mut self) -> &mut Vec<Value> {
        match self {
            Frame::On { nodes, .. } => nodes,
            Frame::If { then, els, in_else, .. } => {
                if *in_else {
                    els
                } else {
                    then
                }
            }
            Frame::For { body, .. } => body,
        }
    }
}

/// `parsePost(text)`: text → a post definition.
pub fn parse_post(text: &str) -> Result<Value, PostError> {
    let norm = normalize_newlines(text);
    let lines: Vec<&str> = norm.split('\n').collect();
    let mut def = jv::obj(vec![
        ("id", "".into()),
        ("name", "".into()),
        ("ext", "nc".into()),
        ("lineStep", jv::num(0.0)),
        ("lineFrom", Value::Null),
        ("lineBare", Value::Bool(false)),
        ("lineAll", Value::Bool(false)),
        ("helixLines", Value::Bool(false)),
        ("point", Value::Bool(false)),
        ("canned", Value::Bool(true)),
        ("dwellCycles", Value::Array(vec![])),
        ("groups", jv::obj(vec![])),
        ("events", jv::obj(vec![])),
        ("lathe", Value::Bool(false)),
        ("latheDia", Value::Bool(true)),
    ]);
    let mut ctx = Ctx { names: HashSet::new(), group_of: HashMap::new() };
    let mut pre_groups = jv::obj(vec![]);
    // pre-pass: names made by `set` and `for`, and the modal groups (so the order of lines does not matter)
    for raw in &lines {
        let s = js::trim(raw);
        if let Some(rest) = s.strip_prefix("set") {
            if rest.chars().next().is_some_and(js::is_ws) {
                let r = js::trim_start(rest);
                let ident: String = r.chars().take_while(|c| is_word_char(*c) || *c == '.').collect();
                if ident_all(&ident, true) && r[ident.len()..].chars().next().is_none_or(js::is_ws) {
                    ctx.names.insert(ident);
                }
            }
        }
        if let Some(rest) = s.strip_prefix("for")
            && rest.chars().next().is_some_and(js::is_ws)
        {
            let r = js::trim_start(rest);
            let ident: String = r.chars().take_while(|c| is_word_char(*c)).collect();
            if ident_all(&ident, false) {
                let after = &r[ident.len()..];
                let after = js::trim_start(after);
                if let Some(tail) = after.strip_prefix("in")
                    && tail.chars().next().is_some_and(js::is_ws)
                {
                    ctx.names.insert(ident);
                }
            }
        }
        if let Some(rest) = s.strip_prefix("modal")
            && rest.chars().next().is_some_and(js::is_ws)
        {
            let r = js::trim_start(rest);
            let ident: String = r.chars().take_while(|c| is_word_char(*c)).collect();
            if ident_all(&ident, false) {
                let after = &r[ident.len()..];
                let after_ws = after.chars().take_while(|c| js::is_ws(*c)).count();
                if after_ws > 0 {
                    let body = js::trim(js::trim_start(after));
                    if !body.is_empty() {
                        let words: Vec<Value> = split_ws(body).into_iter().map(Value::from).collect();
                        for w in &words {
                            if let Some(w) = w.as_str() {
                                ctx.group_of.insert(w.to_string(), ident.clone());
                            }
                        }
                        jv::set(&mut pre_groups, &ident, Value::Array(words));
                    }
                }
            }
        }
    }
    jv::set(&mut def, "groups", pre_groups);
    let mut stack: Vec<Frame> = Vec::new();
    let mut events: Vec<(String, Vec<Value>)> = Vec::new();
    for (k, raw) in lines.iter().enumerate() {
        let ln = k + 1;
        let s = js::trim(raw);
        if s.is_empty() || s.starts_with("//") {
            continue;
        }
        let sp = s.char_indices().find(|(_, c)| js::is_ws(*c));
        let (kw, rest) = match sp {
            Some((i, c)) => (&s[..i], js::trim(&s[i + c.len_utf8()..])),
            None => (s, ""),
        };
        if stack.is_empty() {
            match kw {
                "post" => {
                    if !id_ok(rest) {
                        return Err(PostError::plain(ln, "cam.post.err.id"));
                    }
                    jv::set(&mut def, "id", rest.into());
                }
                "name" => {
                    let n = js::slice16(&js::strip_ctrl(rest), 80);
                    jv::set(&mut def, "name", n.into());
                }
                "extension" => {
                    if rest.is_empty() || rest.len() > 8 || !rest.chars().all(|c| c.is_ascii_alphanumeric()) {
                        return Err(PostError::plain(ln, "cam.post.err.extension"));
                    }
                    jv::set(&mut def, "ext", rest.to_ascii_lowercase().into());
                }
                "line-numbers" => {
                    if rest == "off" {
                        jv::set(&mut def, "lineStep", jv::num(0.0));
                    } else {
                        let Some((step, bare, all, from)) = line_numbers(rest) else {
                            return Err(PostError::plain(ln, "cam.post.err.line_numbers"));
                        };
                        if step <= 0 {
                            return Err(PostError::plain(ln, "cam.post.err.line_numbers"));
                        }
                        jv::set(&mut def, "lineStep", jv::num(js::f(usize::try_from(step).unwrap_or(0))));
                        jv::set(&mut def, "lineFrom", from.map_or(Value::Null, |v| jv::num(js::f(usize::try_from(v).unwrap_or(0)))));
                        jv::set(&mut def, "lineBare", Value::Bool(bare));
                        jv::set(&mut def, "lineAll", Value::Bool(all));
                    }
                }
                "helical-arcs" => {
                    if rest != "lines" && rest != "arcs" {
                        return Err(PostError::plain(ln, "cam.post.err.helical"));
                    }
                    jv::set(&mut def, "helixLines", Value::Bool(rest == "lines"));
                }
                "decimal-point" | "canned-cycles" => {
                    if rest != "yes" && rest != "no" {
                        return Err(PostError::at(ln, "cam.post.err.yes_no", &[("name", F::S(kw.to_string()))]));
                    }
                    if kw == "decimal-point" {
                        jv::set(&mut def, "point", Value::Bool(rest == "yes"));
                    } else {
                        jv::set(&mut def, "canned", Value::Bool(rest == "yes"));
                    }
                }
                "machine" => {
                    if rest != "mill" && rest != "lathe" {
                        return Err(PostError::plain(ln, "cam.post.err.machine"));
                    }
                    jv::set(&mut def, "lathe", Value::Bool(rest == "lathe"));
                }
                "lathe-x" => {
                    if rest != "diameter" && rest != "radius" {
                        return Err(PostError::plain(ln, "cam.post.err.lathe_x"));
                    }
                    jv::set(&mut def, "latheDia", Value::Bool(rest == "diameter"));
                }
                "dwell-cycles" => {
                    let list: Vec<&str> = split_ws(rest);
                    if list.is_empty() || !list.iter().all(|k| matches!(*k, "drill" | "peck" | "chipbreak")) {
                        return Err(PostError::plain(ln, "cam.post.err.dwell_cycles"));
                    }
                    jv::set(&mut def, "dwellCycles", Value::Array(list.into_iter().map(Value::from).collect()));
                }
                "modal" => {}
                "end" => return Err(PostError::plain(ln, "cam.post.err.end")),
                "on" => {
                    if !POST_EVENTS.iter().any(|(e, _)| *e == rest) {
                        let list = POST_EVENTS.iter().map(|(e, _)| *e).collect::<Vec<_>>().join(", ");
                        return Err(PostError::at(
                            ln,
                            "cam.post.err.unknown_event",
                            &[("name", F::S(rest.to_string())), ("list", F::S(list))],
                        ));
                    }
                    if events.iter().any(|(e, _)| e == rest) {
                        return Err(PostError::at(ln, "cam.post.err.twice", &[("name", F::S(rest.to_string()))]));
                    }
                    let idx = events.len();
                    events.push((rest.to_string(), Vec::new()));
                    stack.push(Frame::On { idx, nodes: Vec::new() });
                }
                _ => return Err(PostError::at(ln, "cam.post.err.unknown_statement", &[("word", F::S(kw.to_string()))])),
            }
            continue;
        }
        match kw {
            "raw" | "comment" => {
                let parts = parse_template(rest, &ctx, ln)?;
                let node = jv::obj(vec![("t", kw.into()), ("parts", Value::Array(parts))]);
                if let Some(f) = stack.last_mut() {
                    f.nodes_mut().push(node);
                }
            }
            "emit" | "word" => {
                let mut words = Vec::new();
                for w in split_words(rest) {
                    words.push(parse_word(&w, &ctx, ln)?);
                }
                let node = jv::obj(vec![("t", kw.into()), ("words", Value::Array(words))]);
                if let Some(f) = stack.last_mut() {
                    f.nodes_mut().push(node);
                }
            }
            "set" => {
                let Some((name, expr)) = set_parts(rest) else { return Err(PostError::plain(ln, "cam.post.err.set")) };
                let e = parse_expr(expr, &ctx, ln)?;
                let node = jv::obj(vec![("t", "set".into()), ("name", name.into()), ("e", e)]);
                if let Some(f) = stack.last_mut() {
                    f.nodes_mut().push(node);
                }
            }
            "reset" => {
                if rest.is_empty() {
                    return Err(PostError::plain(ln, "cam.post.err.reset"));
                }
                let names = split_ws(rest).into_iter().map(Value::from);
                let node = jv::obj(vec![("t", "reset".into()), ("names", Value::Array(names.collect()))]);
                if let Some(f) = stack.last_mut() {
                    f.nodes_mut().push(node);
                }
            }
            "do" => {
                let a = split_ws(rest);
                if a.first() != Some(&"rapid") || a.len() != 4 {
                    return Err(PostError::plain(ln, "cam.post.err.do"));
                }
                let mut args = Vec::new();
                for x in &a[1..] {
                    args.push(parse_operand(x, &ctx, ln)?);
                }
                let node = jv::obj(vec![("t", "do".into()), ("args", Value::Array(args))]);
                if let Some(f) = stack.last_mut() {
                    f.nodes_mut().push(node);
                }
            }
            "if" => {
                let cond = parse_expr(rest, &ctx, ln)?;
                stack.push(Frame::If { cond, then: Vec::new(), els: Vec::new(), in_else: false, elsed: false });
            }
            "else" => match stack.last_mut() {
                Some(Frame::If { elsed, in_else, .. }) if !*elsed => {
                    *elsed = true;
                    *in_else = true;
                }
                _ => return Err(PostError::plain(ln, "cam.post.err.else")),
            },
            "for" => {
                let Some((v, what)) = for_parts(rest) else { return Err(PostError::plain(ln, "cam.post.err.for")) };
                if what != "tools" {
                    return Err(PostError::plain(ln, "cam.post.err.for"));
                }
                stack.push(Frame::For { v, body: Vec::new() });
            }
            "end" => {
                let Some(frame) = stack.pop() else { return Err(PostError::plain(ln, "cam.post.err.end")) };
                let node = match frame {
                    Frame::On { idx, nodes } => {
                        if let Some(slot) = events.get_mut(idx) {
                            slot.1 = nodes;
                        }
                        continue;
                    }
                    Frame::If { cond, then, els, elsed, .. } => jv::obj(vec![
                        ("t", "if".into()),
                        ("cond", cond),
                        ("then", Value::Array(then)),
                        ("else", Value::Array(if elsed { els } else { Vec::new() })),
                    ]),
                    Frame::For { v, body } => jv::obj(vec![("t", "for".into()), ("v", v.into()), ("body", Value::Array(body))]),
                };
                if let Some(f) = stack.last_mut() {
                    f.nodes_mut().push(node);
                }
            }
            _ => return Err(PostError::at(ln, "cam.post.err.unknown_statement", &[("word", F::S(kw.to_string()))])),
        }
    }
    if !stack.is_empty() {
        return Err(PostError::plain(lines.len(), "cam.post.err.unclosed_block"));
    }
    let mut ev_obj = jv::obj(vec![]);
    for (e, nodes) in events {
        jv::set(&mut ev_obj, &e, Value::Array(nodes));
    }
    jv::set(&mut def, "events", ev_obj);
    if jv::s(&def, "id").is_empty() {
        return Err(PostError::plain(1, "cam.post.err.no_id"));
    }
    if jv::s(&def, "name").is_empty() {
        let id = jv::s(&def, "id").to_string();
        jv::set(&mut def, "name", id.into());
    }
    Ok(def)
}

/// `set NAME EXPR`: the `^([A-Za-z_][\w.]*)\s+(.+)$` split.
fn set_parts(rest: &str) -> Option<(&str, &str)> {
    let ident: String = rest.chars().take_while(|c| is_word_char(*c) || *c == '.').collect();
    if !ident_all(&ident, true) {
        return None;
    }
    let after = &rest[ident.len()..];
    let ws = after.chars().take_while(|c| js::is_ws(*c)).count();
    if ws == 0 {
        return None;
    }
    let tail = js::trim_start(after);
    if tail.is_empty() {
        return None;
    }
    Some((&rest[..ident.len()], tail))
}

/// `for NAME in WHAT`: the `^([A-Za-z_]\w*)\s+in\s+(\w+)$` split.
fn for_parts(rest: &str) -> Option<(String, String)> {
    let v: String = rest.chars().take_while(|c| is_word_char(*c)).collect();
    if !ident_all(&v, false) {
        return None;
    }
    let (cnt, bytes) = ws_prefix(&rest[v.len()..]);
    if cnt == 0 {
        return None;
    }
    let after = &rest[v.len() + bytes..];
    let tail = after.strip_prefix("in")?;
    let (cnt2, bytes2) = ws_prefix(tail);
    if cnt2 == 0 {
        return None;
    }
    let what = &tail[bytes2..];
    if what.is_empty() || !what.chars().all(is_word_char) {
        return None;
    }
    Some((v, what.to_string()))
}
