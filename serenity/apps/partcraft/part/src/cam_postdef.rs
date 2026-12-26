//! cam-postdef.js — PartCraft's post-processor file format (DOM-free): `parsePost(text)` → def (throws [`PostError`]
//! with `.line`), [`POST_EVENTS`] and [`POST_VARS`] (what the editor lists), and the runner [`render_post`] over a
//! program → `{text, ext, post}` (the post interpreter and the program writer; the parser landed in slice PAR-003 and
//! the runner in PAR-004).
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

// ------------------------------------------------------------------------------------------------ running

use crate::cam_cycle::expand_cycle;
use crate::cam_fmt::{num, q};
use crate::cam_kin::{keeps_z, kin_message, mul_mm, mul_mv, output_transform, solve_angles};
use crate::cam_origins::origin_name;
use crate::cam_tools::describe_tool;

const NULL: Value = Value::Null;

fn nullv() -> &'static Value {
    &NULL
}
/// `v[k]` with null for a missing key.
fn vget<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or(nullv())
}
/// `Number(v)` for the slot tables (the JS coerces a string there).
fn num_of(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(x)) => x.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => js::str_num(s),
        Some(Value::Bool(true)) => 1.0,
        Some(Value::Bool(false)) | Some(Value::Null) | None => 0.0,
        Some(_) => f64::NAN,
    }
}
/// A number-as-text word value: `/^-?\d+(\.\d+)?$/`.
fn number_str(s: &str) -> bool {
    let body = s.strip_prefix('-').unwrap_or(s);
    let (a, b) = match body.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.is_none_or(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_digit()))
}
/// `Number.prototype.padStart(n, '0')`.
fn pad_start(s: &str, n: usize) -> String {
    let len = js::len16(s);
    if len >= n {
        return s.to_string();
    }
    let mut out = String::with_capacity(n - len + s.len());
    for _ in 0..(n - len) {
        out.push('0');
    }
    out.push_str(s);
    out
}
/// `/^-0(\.0*)?\.?$/`.
fn neg_zero_text(s: &str) -> bool {
    let Some(r) = s.strip_prefix("-0") else { return false };
    let ok = |x: &str| x.chars().all(|c| c == '0');
    r.is_empty() || (r.starts_with('.') && ok(&r[1..]))
}
/// `fmtNum(v, filters, point)`: a number as a word writes it, with `dec:N` decimals and `sign`.
fn fmt_num(v: f64, filters: &[Value], point: bool) -> String {
    let mut dec: Option<f64> = None;
    let mut sign = false;
    for f in filters {
        match jv::s(f, "name") {
            "dec" => dec = jv::as_num(f.get("n")),
            "sign" => sign = true,
            _ => {}
        }
    }
    let mut s = match dec {
        None => num(v, point),
        Some(d) => {
            let d = if d < 0.0 { 0 } else { d as usize };
            let x = if d > 3 { v } else { q(v) };
            let mut t = js::to_fixed(x, d);
            if t.contains('.') {
                while t.ends_with('0') {
                    t.pop();
                }
                if t.ends_with('.') && !point {
                    t.pop();
                }
            }
            if neg_zero_text(&t) {
                t = t.chars().skip(1).collect();
            }
            t
        }
    };
    if sign && !s.starts_with('-') {
        s = format!("+{s}");
    }
    s
}

fn truthy(v: &Value) -> bool {
    jv::truthy(Some(v))
}

/// `same(a, b)` in the post expressions.
fn same(a: &Value, b: &Value) -> bool {
    let an = jv::nullish(Some(a));
    let bn = jv::nullish(Some(b));
    if an || bn {
        return an && bn;
    }
    if let (Some(x), Some(y)) = (jv::as_num(Some(a)), jv::as_num(Some(b))) {
        return q(x) == q(y);
    }
    js::string_of(Some(a)) == js::string_of(Some(b))
}

/// `semicolonComments(def)`: does this post write `;` comments?
fn semicolon_comments(def: &Value) -> bool {
    fn find(list: &[Value]) -> Option<bool> {
        for s in list {
            match jv::s(s, "t") {
                "comment" => return Some(false),
                "raw" => {
                    if let Some(Value::String(p0)) = jv::arr(s.get("parts")).first() {
                        if p0.starts_with(';') {
                            return Some(true);
                        }
                    }
                }
                "if" => {
                    if let Some(r) = find(jv::arr(s.get("then"))) {
                        return Some(r);
                    }
                    if let Some(r) = find(jv::arr(s.get("else"))) {
                        return Some(r);
                    }
                }
                "for" => {
                    if let Some(r) = find(jv::arr(s.get("body"))) {
                        return Some(r);
                    }
                }
                _ => {}
            }
        }
        None
    }
    let ev = vget(def, "events");
    if let Some(r) = find(jv::arr(ev.get("operation"))) {
        return r;
    }
    if let Some(o) = ev.as_object() {
        for v in o.values() {
            if let Some(r) = find(jv::arr(Some(v))) {
                return r;
            }
        }
    }
    false
}

/// `/^G0*(0|1|2|3|10|28|30|38(\.\d)?|53|92)$/`.
fn moving_word(text: &str) -> bool {
    let Some(d) = text.strip_prefix('G') else { return false };
    if d.is_empty() || !d.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return false;
    }
    if d.chars().all(|c| c == '0') {
        return true;
    }
    let r = d.trim_start_matches('0');
    if matches!(r, "1" | "2" | "3" | "10" | "28" | "30" | "53" | "92") {
        return true;
    }
    r == "38" || r.strip_prefix("38.").is_some_and(|x| x.len() == 1 && x.chars().all(|c| c.is_ascii_digit()))
}
/// `/^G\d{1,3}(\.\d)?$/`.
fn setting_word(text: &str) -> bool {
    let Some(r) = text.strip_prefix('G') else { return false };
    let (a, b) = match r.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (r, None),
    };
    (1..=3).contains(&a.len())
        && a.chars().all(|c| c.is_ascii_digit())
        && b.is_none_or(|b| b.len() == 1 && b.chars().all(|c| c.is_ascii_digit()))
}

/// The post interpreter: the state `renderPost` keeps while it writes a program.
struct Runner {
    def: Value,
    out: Vec<String>,
    n: f64,
    assigned: Vec<String>,
    recording: Option<Vec<Vec<String>>>,
    v: serde_json::Map<String, Value>,
    slot: HashMap<String, Value>,
    group: HashMap<String, String>,
    pend: Vec<String>,
    group_of: HashMap<String, String>,
    tools: Vec<Value>,
    note: Option<String>,
    depth: usize,
}

impl Runner {
    fn new(def: &Value) -> Self {
        let mut group_of = HashMap::new();
        if let Some(gs) = def.get("groups").and_then(Value::as_object) {
            for (g, ws) in gs {
                for w in jv::arr(Some(ws)) {
                    if let Some(w) = w.as_str() {
                        group_of.insert(w.to_string(), g.clone());
                    }
                }
            }
        }
        let line_step = jv::n(def, "lineStep");
        let line_from = jv::as_num(def.get("lineFrom"));
        let n = match line_from {
            Some(f) => f - line_step,
            None => 0.0,
        };
        let mut r = Runner {
            def: def.clone(),
            out: Vec::new(),
            n,
            assigned: Vec::new(),
            recording: None,
            v: serde_json::Map::new(),
            slot: HashMap::new(),
            group: HashMap::new(),
            pend: Vec::new(),
            group_of,
            tools: Vec::new(),
            note: None,
            depth: 0,
        };
        r.v.insert("cool".into(), Value::Bool(false));
        r.v.insert("offset".into(), Value::Null);
        r
    }
    fn setv(&mut self, name: &str, v: Value) {
        self.v.insert(name.to_string(), v);
    }
    fn getv(&self, name: &str) -> Value {
        self.v.get(name).cloned().unwrap_or(Value::Null)
    }
    fn get(&self, name: &str) -> Value {
        if let Some(rest) = name.strip_prefix("at.") {
            let l = js::upper(rest);
            return self.slot.get(&l).cloned().unwrap_or(Value::Null);
        }
        self.getv(name)
    }
    fn ev(&self, n: &Value) -> Value {
        match jv::s(n, "k") {
            "lit" => vget(n, "v").clone(),
            "var" => self.get(jv::s(n, "name")),
            "co" => {
                let a = self.ev(vget(n, "a"));
                let empty = a.is_null() || matches!(&a, Value::String(s) if s.is_empty());
                if empty { self.ev(vget(n, "b")) } else { a }
            }
            "not" => Value::Bool(!truthy(&self.ev(vget(n, "a")))),
            "and" => Value::Bool(truthy(&self.ev(vget(n, "a"))) && truthy(&self.ev(vget(n, "b")))),
            "or" => Value::Bool(truthy(&self.ev(vget(n, "a"))) || truthy(&self.ev(vget(n, "b")))),
            "cmp" => {
                let e = same(&self.ev(vget(n, "a")), &self.ev(vget(n, "b")));
                Value::Bool(if jv::s(n, "op") == "==" { e } else { !e })
            }
            _ => Value::Null,
        }
    }
    fn text(&self, parts: &[Value], point: bool) -> String {
        let mut s = String::new();
        for p in parts {
            if let Some(t) = p.as_str() {
                s.push_str(t);
                continue;
            }
            let e = vget(p, "e");
            let filters = jv::arr(p.get("filters"));
            let mut v = self.ev(e);
            let nf: Vec<Value> = filters.iter().filter(|f| NUM_FILTERS.contains(&jv::s(f, "name"))).cloned().collect();
            let is_num = v.is_number();
            let is_num_text = matches!(&v, Value::String(x) if number_str(x));
            if !nf.is_empty() && (is_num || is_num_text) {
                let x = match &v {
                    Value::Number(_) => num_of(Some(&v)),
                    Value::String(t) => js::str_num(t),
                    _ => 0.0,
                };
                v = Value::String(fmt_num(x, &nf, point));
            } else if let Value::Number(_) = v {
                v = Value::String(num(num_of(Some(&v)), point));
            } else if matches!(v, Value::Bool(true)) {
                v = Value::String("yes".into());
            } else if v.is_null() || matches!(v, Value::Bool(false)) {
                v = Value::String(String::new());
            }
            let mut t = js::string_of(Some(&v));
            for f in filters {
                let name = jv::s(f, "name");
                if NUM_FILTERS.contains(&name) {
                    continue;
                }
                t = match name {
                    "pad" => pad_start(&t, jv::n(f, "n") as usize),
                    "cut" => js::slice16(&t, jv::n(f, "n") as usize),
                    "upper" => js::upper(&t),
                    "lower" => js::lower(&t),
                    "safe" => safe_comment(&t),
                    "int" => js::num_str(js::round(js::str_num(&t))),
                    "ident" => t.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect(),
                    _ => t,
                };
            }
            s.push_str(&t);
        }
        s
    }
    fn top(&mut self, s: &str) {
        let Some(note) = self.note.clone() else { return };
        let starts = s.starts_with('%')
            || s.starts_with("BEGIN PGM")
            || (s.starts_with('O') && s.chars().nth(1).is_some_and(|c| c.is_ascii_digit()));
        if !starts {
            self.note = None;
            self.plain(&note);
        }
    }
    fn line(&mut self, s: &str) {
        self.top(s);
        let step = jv::n(&self.def, "lineStep");
        if step != 0.0 {
            self.n += step;
            let prefix = if jv::truthy(self.def.get("lineBare")) { "" } else { "N" };
            let text = format!("{}{} {}", prefix, js::num_str(self.n), s);
            self.out.push(text);
        } else {
            self.out.push(s.to_string());
        }
    }
    fn plain(&mut self, s: &str) {
        self.top(s);
        if jv::truthy(self.def.get("lineAll")) {
            self.line(s);
        } else {
            self.out.push(s.to_string());
        }
    }
    fn word(&mut self, w: &Value) -> Option<String> {
        let point = jv::truthy(self.def.get("point"));
        let addr = jv::as_str(w.get("addr")).unwrap_or("").to_string();
        let modal = jv::truthy(w.get("modal"));
        let force = jv::truthy(w.get("force"));
        if modal {
            if !addr.is_empty() {
                let val = self.ev(vget(w, "expr"));
                if val.is_null() || matches!(&val, Value::String(s) if s.is_empty()) {
                    return None;
                }
                if let Value::Number(_) = val {
                    let x = num_of(Some(&val));
                    if !force {
                        if let Some(prev) = self.slot.get(&addr) {
                            if !prev.is_null() && q(num_of(Some(prev))) == q(x) {
                                return None;
                            }
                        }
                    }
                    self.slot.insert(addr.clone(), val);
                    return Some(format!("{}{}", addr, fmt_num(x, jv::arr(w.get("filters")), point)));
                }
            }
            let txt = self.text(jv::arr(w.get("parts")), point);
            if txt.is_empty() {
                return None;
            }
            let g = self.group_of.get(&txt).cloned();
            let Some(g) = g else { return Some(txt) };
            if !force && self.group.get(&g).is_some_and(|x| *x == txt) {
                return None;
            }
            self.group.insert(g, txt.clone());
            return Some(txt);
        }
        if !addr.is_empty() {
            let val = self.ev(vget(w, "expr"));
            if val.is_null() || matches!(&val, Value::String(s) if s.is_empty()) {
                return None;
            }
        }
        let txt = self.text(jv::arr(w.get("parts")), point);
        if txt.is_empty() { None } else { Some(txt) }
    }
    fn flush(&mut self) {
        let p = std::mem::take(&mut self.pend);
        if p.is_empty() {
            return;
        }
        if let Some(rec) = self.recording.as_mut() {
            if p.iter().all(|x| setting_word(x) && !moving_word(x)) {
                rec.push(p.clone());
            }
        }
        self.line(&p.join(" "));
    }
    fn exec(&mut self, list: &[Value]) -> Result<(), String> {
        for s in list {
            match jv::s(s, "t") {
                "raw" => {
                    let point = jv::truthy(self.def.get("point"));
                    let txt = self.text(jv::arr(s.get("parts")), point);
                    self.plain(&txt);
                }
                "comment" => {
                    let txt = self.text(jv::arr(s.get("parts")), false);
                    let line = format!("({})", safe_comment(&txt));
                    self.plain(&line);
                }
                "word" | "emit" => {
                    let ws: Vec<String> = jv::arr(s.get("words")).iter().filter_map(|w| self.word(w)).collect();
                    self.pend.extend(ws.clone());
                    if jv::s(s, "t") == "emit" {
                        self.flush();
                    }
                }
                "if" => {
                    let c = self.ev(vget(s, "cond"));
                    if truthy(&c) {
                        let then = jv::arr(s.get("then")).to_vec();
                        self.exec(&then)?;
                    } else {
                        let els = jv::arr(s.get("else")).to_vec();
                        self.exec(&els)?;
                    }
                }
                "for" => {
                    let tools = self.tools.clone();
                    let name = jv::s(s, "v").to_string();
                    let body = jv::arr(s.get("body")).to_vec();
                    for tl in &tools {
                        self.tool_vars(tl, &name);
                        self.exec(&body)?;
                    }
                }
                "set" => {
                    let val = self.ev(vget(s, "e"));
                    let name = jv::s(s, "name").to_string();
                    if let Some(rest) = name.strip_prefix("at.") {
                        self.slot.insert(js::upper(rest), val);
                    } else {
                        self.v.insert(name.clone(), val);
                        if !self.assigned.contains(&name) {
                            self.assigned.push(name);
                        }
                    }
                }
                "reset" => {
                    for nme in jv::arr(s.get("names")) {
                        let Some(name) = nme.as_str() else { continue };
                        if let Some(rest) = name.strip_prefix("at.") {
                            self.slot.remove(&js::upper(rest));
                        } else if self.def.get("groups").and_then(|g| g.get(name)).is_some() {
                            self.group.remove(name);
                        } else if name.len() == 1 && name.chars().all(|c| c.is_ascii_alphabetic()) {
                            self.slot.remove(name);
                        } else {
                            self.v.insert(name.to_string(), Value::Null);
                        }
                    }
                }
                "do" => {
                    let a: Vec<f64> = jv::arr(s.get("args")).iter().map(|x| num_of(Some(&self.ev(x)))).collect();
                    let p = [
                        a.first().copied().unwrap_or(f64::NAN),
                        a.get(1).copied().unwrap_or(f64::NAN),
                        a.get(2).copied().unwrap_or(f64::NAN),
                    ];
                    self.move_("rapid", p, None)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn fire(&mut self, name: &str) -> Result<(), String> {
        let ev = self.def.get("events").and_then(|e| e.get(name)).cloned();
        if let Some(ev) = ev {
            let list = jv::arr(Some(&ev)).to_vec();
            self.exec(&list)?;
            self.flush();
        }
        Ok(())
    }
    fn tool_vars(&mut self, tl: &Value, p: &str) {
        let s = |v: Option<&Value>| Value::String(js::string_of(v));
        self.setv(&format!("{p}.number"), s(tl.get("number")));
        self.setv(&format!("{p}.desc"), Value::String(describe_tool(tl)));
        self.setv(&format!("{p}.kind"), tl.get("kind").cloned().unwrap_or(Value::Null));
        self.setv(&format!("{p}.d"), tl.get("d").cloned().unwrap_or(Value::Null));
        self.setv(&format!("{p}.flutes"), s(tl.get("flutes")));
        self.setv(&format!("{p}.fluteLen"), tl.get("fluteLen").cloned().unwrap_or(Value::Null));
        self.setv(&format!("{p}.nose"), tl.get("cornerR").cloned().unwrap_or(Value::Null));
    }
    fn pt3(&self, v: &Value) -> [f64; 3] {
        let a = jv::arr(Some(v));
        let g = |i: usize| a.get(i).and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
        [g(0), g(1), g(2)]
    }
    fn move_(&mut self, kind: &str, p: [f64; 3], m: Option<&Value>) -> Result<(), String> {
        self.depth += 1;
        if self.depth > 4 {
            self.depth = 0;
            return Err(t("cam.post.err.recursion", &[]));
        }
        let r = self.move1(kind, p, m);
        if self.depth > 0 {
            self.depth -= 1;
        }
        r
    }
    fn move1(&mut self, kind: &str, p: [f64; 3], m: Option<&Value>) -> Result<(), String> {
        self.setv("x", jv::num(p[0]));
        self.setv("y", jv::num(p[1]));
        self.setv("z", jv::num(p[2]));
        let fv = match m.and_then(|x| x.get("f")) {
            Some(v) if !v.is_null() => v.clone(),
            _ => Value::Null,
        };
        self.setv("f", fv);
        let diff = |slot: &HashMap<String, Value>, l: &str, val: f64| -> bool {
            match slot.get(l) {
                None | Some(Value::Null) => true,
                Some(prev) => q(val) != q(num_of(Some(prev))),
            }
        };
        let moved = diff(&self.slot, "X", p[0]) || diff(&self.slot, "Y", p[1]) || diff(&self.slot, "Z", p[2]);
        self.setv("moved", Value::Bool(moved));
        if kind == "arc" {
            let m = m.unwrap_or(nullv());
            let x0 = q(self.slot.get("X").map_or(0.0, |v| if v.is_null() { 0.0 } else { num_of(Some(v)) }));
            let y0 = q(self.slot.get("Y").map_or(0.0, |v| if v.is_null() { 0.0 } else { num_of(Some(v)) }));
            let sw = jv::n(m, "sw");
            self.setv("arc.g", Value::String(if sw < 0.0 { "2" } else { "3" }.into()));
            let c = jv::arr(m.get("c"));
            let cx = c.first().and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
            let cy = c.get(1).and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
            self.setv("arc.cx", jv::num(cx));
            self.setv("arc.cy", jv::num(cy));
            self.setv("arc.i", jv::num(q(cx - x0)));
            self.setv("arc.j", jv::num(q(cy - y0)));
        }
        self.fire(kind)
    }
    fn dwell_vars(&mut self, sec: f64) {
        self.setv("dwell.s", if sec > 0.0 { jv::num(sec) } else { Value::Null });
        self.setv("dwell.ms", if sec > 0.0 { jv::num(js::round(sec * 1000.0)) } else { Value::Null });
    }
    fn wait(&mut self, sec: f64) -> Result<(), String> {
        self.need("dwell")?;
        self.dwell_vars(sec);
        self.fire("dwell")
    }
    fn lathe_move(&mut self, kind: &str, p: [f64; 3], m: Option<&Value>) -> Result<(), String> {
        let dia = jv::truthy(self.def.get("latheDia"));
        let x = if dia { 2.0 * p[0] } else { p[0] };
        self.setv("x", jv::num(x));
        self.setv("y", Value::Null);
        self.setv("z", jv::num(p[2]));
        let fv = match m.and_then(|x| x.get("f")) {
            Some(v) if !v.is_null() => v.clone(),
            _ => Value::Null,
        };
        self.setv("f", fv);
        let lead = if kind == "thread" { m.and_then(|x| x.get("f")).cloned().unwrap_or(Value::Null) } else { Value::Null };
        self.setv("thread.lead", lead);
        let diff = |slot: &HashMap<String, Value>, l: &str, val: f64| -> bool {
            match slot.get(l) {
                None | Some(Value::Null) => true,
                Some(prev) => q(val) != q(num_of(Some(prev))),
            }
        };
        let moved = diff(&self.slot, "X", x) || diff(&self.slot, "Z", p[2]);
        self.setv("moved", Value::Bool(moved));
        self.need(kind)?;
        self.fire(kind)
    }
    fn rotary_move(&mut self, kind: &str, p: [f64; 3], ang: &Value, extra: &Value) -> Result<(), String> {
        self.setv("x", jv::num(p[0]));
        self.setv("y", jv::num(p[1]));
        self.setv("z", jv::num(p[2]));
        for k in ["a", "b", "c"] {
            self.setv(&format!("rot.{k}"), ang.get(k).cloned().unwrap_or(Value::Null));
        }
        self.setv(
            "f",
            match extra.get("f") {
                Some(v) if !v.is_null() => v.clone(),
                _ => Value::Null,
            },
        );
        self.setv("inverse", Value::Bool(jv::truthy(extra.get("inverse"))));
        self.setv(
            "invf",
            match extra.get("invf") {
                Some(v) if !v.is_null() => v.clone(),
                _ => Value::Null,
            },
        );
        let diff = |slot: &HashMap<String, Value>, l: &str, val: Option<f64>| -> bool {
            let Some(val) = val else { return false };
            match slot.get(l) {
                None | Some(Value::Null) => true,
                Some(prev) => q(val) != q(num_of(Some(prev))),
            }
        };
        let mut rm = false;
        for k in ["A", "B", "C"] {
            let val = ang.get(k.to_ascii_lowercase()).and_then(|x| jv::as_num(Some(x)));
            rm = rm || diff(&self.slot, k, val);
        }
        self.setv("rot.moved", Value::Bool(rm));
        let mv = rm || diff(&self.slot, "X", Some(p[0])) || diff(&self.slot, "Y", Some(p[1])) || diff(&self.slot, "Z", Some(p[2]));
        self.setv("moved", Value::Bool(mv));
        self.fire(kind)
    }
    fn need(&self, name: &str) -> Result<(), String> {
        if self.def.get("events").and_then(|e| e.get(name)).is_none() {
            return Err(t(
                "cam.post.err.no_event",
                &[("post", F::S(jv::s(&self.def, "name").to_string())), ("name", F::S(name.to_string()))],
            ));
        }
        Ok(())
    }
}

/// Points along an arc move (XY plane, helical) from `from`, within tol of the arc.
fn arc_points(from: [f64; 3], m: &Value, tol: f64) -> Vec<[f64; 3]> {
    let c = jv::arr(m.get("c"));
    let cx = c.first().and_then(|x| jv::as_num(Some(x))).unwrap_or(0.0);
    let cy = c.get(1).and_then(|x| jv::as_num(Some(x))).unwrap_or(0.0);
    let p = jv::arr(m.get("p"));
    let px = p.first().and_then(|x| jv::as_num(Some(x))).unwrap_or(0.0);
    let py = p.get(1).and_then(|x| jv::as_num(Some(x))).unwrap_or(0.0);
    let pz = p.get(2).and_then(|x| jv::as_num(Some(x))).unwrap_or(0.0);
    let sw = jv::n(m, "sw");
    let r = js::hypot2(from[0] - cx, from[1] - cy);
    let a0 = js::atan2(from[1] - cy, from[0] - cx);
    let da = if r > tol { 2.0 * js::acos(js::max(-1.0, js::min(1.0, 1.0 - tol / r))) } else { std::f64::consts::PI / 4.0 };
    let n = js::max(2.0, (sw.abs() / da).ceil()) as usize;
    let mut out = Vec::new();
    for i in 1..=n {
        let i_f = i as f64;
        let a = a0 + (sw * i_f) / (n as f64);
        if i == n {
            out.push([px, py, pz]);
        } else {
            out.push([cx + r * js::cos(a), cy + r * js::sin(a), from[2] + ((pz - from[2]) * i_f) / (n as f64)]);
        }
    }
    out
}

fn arr3(v: &Value) -> Result<[f64; 3], String> {
    let a = jv::arr(Some(v));
    if a.len() != 3 {
        return Err("cam.post.err.point".to_string());
    }
    Ok([a[0].as_f64().unwrap_or(f64::NAN), a[1].as_f64().unwrap_or(f64::NAN), a[2].as_f64().unwrap_or(f64::NAN)])
}

fn same_ang(a: Option<&Value>, b: Option<&Value>) -> bool {
    let (Some(a), Some(b)) = (a.filter(|x| x.is_object()), b.filter(|x| x.is_object())) else { return false };
    ["a", "b", "c"].iter().all(|k| {
        let x = a.get(*k).unwrap_or(nullv());
        let y = b.get(*k).unwrap_or(nullv());
        let xn = x.is_null();
        let yn = y.is_null();
        if xn && yn {
            return true;
        }
        if xn || yn {
            return false;
        }
        q(num_of(Some(x))) == q(num_of(Some(y)))
    })
}

/// `renderPost(def, program, {name = 'Part', note = null})` → `{text, ext, post}`.
pub fn render_post(def: &Value, program: &Value, opts: Option<&Value>) -> Result<Value, String> {
    let mut r = Runner::new(def);
    let setup = vget(program, "setup");
    let all_paths = jv::arr(program.get("paths"));
    let paths: Vec<Value> = all_paths
        .iter()
        .filter(|p| jv::s(p, "kind") == "manual" || (jv::truthy(p.get("moves")) && !jv::arr(p.get("moves")).is_empty()))
        .cloned()
        .collect();
    let name = match opts.and_then(|o| o.get("name")) {
        Some(v) if !v.is_null() => v.clone(),
        _ => Value::String("Part".into()),
    };
    let note = opts.and_then(|o| o.get("note")).filter(|v| jv::truthy(Some(v))).map(|v| js::string_of(Some(v)));
    let s = vget(vget(program, "model"), "stock");
    r.setv("name", name);
    r.setv("program", Value::String(js::string_of(setup.get("program"))));
    r.setv("setup.axis", setup.get("axis").cloned().unwrap_or(Value::Null));
    let origin_key = jv::s(setup, "origin");
    r.setv(
        "setup.origin",
        match origin_name(origin_key) {
            Some(n) => Value::String(n.into()),
            None => setup.get("origin").cloned().unwrap_or(Value::Null),
        },
    );
    r.setv("setup.coolant", setup.get("coolant").cloned().unwrap_or(Value::Null));
    r.setv("stock.kind", s.get("kind").cloned().unwrap_or(Value::Null));
    let skind = jv::s(s, "kind");
    r.setv("stock.d", if skind == "cylinder" { jv::num(2.0 * jv::n(s, "r")) } else { Value::Null });
    let smin = jv::arr(s.get("min"));
    let smax = jv::arr(s.get("max"));
    let g = |a: &[Value], i: usize| a.get(i).and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
    r.setv("stock.sx", jv::num(g(smax, 0) - g(smin, 0)));
    r.setv("stock.sy", jv::num(g(smax, 1) - g(smin, 1)));
    r.setv("stock.sz", jv::num(g(smax, 2) - g(smin, 2)));
    r.setv("stock.minx", jv::num(g(smin, 0)));
    r.setv("stock.miny", jv::num(g(smin, 1)));
    r.setv("stock.minz", jv::num(g(smin, 2)));
    r.setv("stock.maxx", jv::num(g(smax, 0)));
    r.setv("stock.maxy", jv::num(g(smax, 1)));
    r.setv("stock.maxz", jv::num(g(smax, 2)));
    let machine = match setup.get("machine").filter(|v| jv::truthy(Some(v))) {
        Some(v) => v.clone(),
        None => jv::obj(vec![]),
    };
    let mkin = {
        let k = jv::s(&machine, "kin");
        if k.is_empty() { "none".to_string() } else { k.to_string() }
    };
    let rotary_machine = mkin != "none";
    r.setv("kin", Value::String(mkin.clone()));
    r.setv("rotary", Value::Bool(rotary_machine));
    r.setv("tcp", Value::Bool(rotary_machine && jv::truthy(machine.get("tcp"))));
    let pv = match machine.get("pivot").filter(|v| jv::truthy(Some(v))) {
        Some(v) => v.clone(),
        None => jv::nums(&[0.0, 0.0, 0.0]),
    };
    let pva = jv::arr(Some(&pv));
    for (i, k) in ["pivot.x", "pivot.y", "pivot.z"].iter().enumerate() {
        r.setv(k, jv::num(g(pva, i)));
    }
    for k in ["rot.a", "rot.b", "rot.c"] {
        r.setv(k, Value::Null);
    }
    let def_lathe = jv::truthy(def.get("lathe"));
    if paths.iter().any(|p| jv::s(p, "kind") == "lathe") && !def_lathe {
        return Err(t("cam.post.err.need_lathe", &[("post", F::S(jv::s(def, "name").to_string()))]));
    }
    if def_lathe
        && paths.iter().any(|p| {
            let k = jv::s(p, "kind");
            k != "lathe" && k != "manual"
        })
    {
        return Err(t("cam.post.err.lathe_only", &[("post", F::S(jv::s(def, "name").to_string()))]));
    }
    r.tools = Vec::new();
    for p in &paths {
        if let Some(tool) = p.get("tool").filter(|t| jv::truthy(Some(t))) {
            let id = tool.get("id").cloned().unwrap_or(Value::Null);
            let known = r.tools.iter().any(|x| jv::strict_eq(x.get("id"), Some(&id)));
            if !known {
                r.tools.push(tool.clone());
            }
        }
    }
    let semi = semicolon_comments(def);
    if let Some(note) = &note {
        {
            let text = if semi { format!("; {}", safe_comment(note)) } else { format!("({})", safe_comment(note)) };
            r.note = Some(text);
        }
    }
    r.recording = Some(Vec::new());
    r.fire("start")?;
    let settings = r.recording.take().unwrap_or_default();
    let at_start: serde_json::Map<String, Value> = r.assigned.iter().map(|n| (n.clone(), r.getv(n))).collect();
    let cool_on: Option<Value> = {
        let c = jv::s(setup, "coolant");
        if c == "mist" || c == "flood" { Some(Value::String(c.to_string())) } else { None }
    };
    let mut tool: Option<Value> = None;
    let mut rpm: Option<Value> = None;
    let mut ang: Option<Value> = None;
    let mut broke = false;
    let mut held: Option<Value> = None;
    let mut cool_left = false;
    let solve = |machine: &Value, vec: [f64; 3], ang: &Option<Value>| -> Result<Value, String> {
        solve_angles(machine, vec, ang.as_ref()).map_err(|e| kin_message(&e))
    };
    let xf_of = |machine: &Value, a: &Value| -> Result<([[f64; 3]; 3], [f64; 3]), String> {
        output_transform(machine, a).map_err(|e| kin_message(&e))
    };
    let out_pt = |tx: &Option<([[f64; 3]; 3], [f64; 3])>, pt: [f64; 3]| -> [f64; 3] {
        match tx {
            Some((m, d)) => {
                let o = mul_mv(*m, pt);
                [o[0] + d[0], o[1] + d[1], o[2] + d[2]]
            }
            None => pt,
        }
    };
    for p in &paths {
        if jv::s(p, "kind") == "manual" {
            let op = vget(p, "op");
            let words = safe_comment(jv::s(op, "name"));
            let line = if semi { format!("; {words}") } else { format!("({words})") };
            r.plain(&line);
            place_note(&mut r, semi, p);
            let lines: Vec<Value> = if p.get("lines").is_some_and(|v| jv::truthy(Some(v))) {
                jv::arr(p.get("lines")).to_vec()
            } else if op.get("lines").is_some_and(|v| jv::truthy(Some(v))) {
                jv::arr(op.get("lines")).to_vec()
            } else {
                Vec::new()
            };
            for ln in &lines {
                r.plain(&js::string_of(Some(ln)));
            }
            broke = true;
            continue;
        }
        let resumed = broke;
        if broke {
            broke = false;
            held = tool.clone();
            tool = None;
            rpm = None;
            ang = None;
            cool_left = cool_left || truthy(&r.getv("cool"));
            r.slot.clear();
            r.group.clear();
            for n in r.assigned.clone() {
                let val = at_start.get(&n).cloned().unwrap_or(Value::Null);
                r.v.insert(n, val);
            }
            r.setv("cool", Value::Bool(false));
            r.setv("offset", Value::Null);
        }
        let op = vget(p, "op");
        r.setv("op.name", op.get("name").cloned().unwrap_or(Value::Null));
        r.setv("op.type", if jv::truthy(op.get("type")) { op.get("type").cloned().unwrap_or(Value::Null) } else { Value::Null });
        r.setv("op.kind", if jv::truthy(p.get("kind")) { p.get("kind").cloned().unwrap_or(Value::Null) } else { Value::Null });
        let qmat: Option<Value> =
            p.get("frame").filter(|f| jv::truthy(Some(f))).and_then(|f| f.get("Q")).filter(|qm| jv::truthy(Some(qm))).cloned();
        let orient = p.get("frame").and_then(|f| f.get("orient"));
        r.setv("op.tilt", if qmat.is_some() { orient.and_then(|o| o.get("tilt")).cloned().unwrap_or(Value::Null) } else { Value::Null });
        r.setv("op.turn", if qmat.is_some() { orient.and_then(|o| o.get("turn")).cloned().unwrap_or(Value::Null) } else { Value::Null });
        r.fire("operation")?;
        place_note(&mut r, semi, p);
        if resumed {
            restate(&mut r, &settings);
        }
        let ptool = vget(p, "tool");
        let tool_changed = match &tool {
            Some(t) => !jv::strict_eq(t.get("id"), ptool.get("id")),
            None => true,
        };
        if tool_changed {
            let prev = if resumed && held.is_some() {
                !jv::strict_eq(held.as_ref().and_then(|h| h.get("id")), ptool.get("id"))
            } else {
                tool.is_some()
            };
            r.setv("previous", Value::Bool(prev));
            tool = Some(ptool.clone());
            rpm = None;
            r.tool_vars(ptool, "tool");
            r.fire("tool-change")?;
        }
        let pkind = jv::s(p, "kind");
        if pkind == "lathe" {
            let speeds = vget(p, "speeds");
            let css = speeds.get("css").filter(|v| !v.is_null());
            let sk = match css {
                Some(c) => format!("css:{}", js::string_of(Some(c))),
                None => format!("rpm:{}", js::string_of(speeds.get("rpm"))),
            };
            let same_rpm = matches!(&rpm, Some(Value::String(s)) if *s == sk);
            if !same_rpm {
                rpm = Some(Value::String(sk));
                r.setv("spin.mode", Value::String(if css.is_some() { "css" } else { "rpm" }.into()));
                r.setv(
                    "spin.css",
                    match css {
                        Some(c) => Value::String(js::string_of(Some(c))),
                        None => Value::Null,
                    },
                );
                let maxrpm = {
                    let a = jv::as_num(speeds.get("maxRpm"));
                    let b = jv::as_num(machine.get("maxRpm"));
                    a.filter(|x| *x != 0.0 && !x.is_nan()).or(b.filter(|x| *x != 0.0 && !x.is_nan())).unwrap_or(0.0)
                };
                r.setv("spin.max", Value::String(js::num_str(js::round(maxrpm))));
                r.setv("rpm", Value::String(js::string_of(speeds.get("rpm"))));
                r.fire("spindle")?;
            }
            let moves = jv::arr(p.get("moves"));
            let lm0 = moves.first().unwrap_or_else(|| nullv());
            let f0 = arr3(vget(lm0, "p"))?;
            let dia = jv::truthy(def.get("latheDia"));
            r.setv("first.x", jv::num(if dia { 2.0 * f0[0] } else { f0[0] }));
            r.setv("first.y", Value::Null);
            r.setv("first.z", jv::num(f0[2]));
            r.fire("approach")?;
            r.lathe_move("rapid", f0, None)?;
            if let Some(c) = &cool_on {
                if !truthy(&r.getv("cool")) {
                    r.setv("coolant.mode", c.clone());
                    r.fire("coolant-on")?;
                    r.setv("cool", Value::Bool(true));
                }
            }
            for m in moves.iter().skip(1) {
                let mp = arr3(vget(m, "p"))?;
                let k = jv::s(m, "k").to_string();
                r.lathe_move(&k, mp, Some(m))?;
            }
            continue;
        }
        let multi = pkind == "multi";
        let mut tx: Option<([[f64; 3]; 3], [f64; 3])> = None;
        let mut z_kept = true;
        let moves = jv::arr(p.get("moves"));
        let m0 = moves.first().unwrap_or_else(|| nullv());
        let mut first_ang: Option<Value> = None;
        if rotary_machine || qmat.is_some() || multi {
            let vec = if multi {
                match m0.get("a").filter(|v| jv::truthy(Some(v))) {
                    Some(v) => arr3(v)?,
                    None => [0.0, 0.0, 1.0],
                }
            } else if let Some(qm) = &qmat {
                mul_mv(
                    {
                        let rows = jv::arr(Some(qm));
                        let mut m = [[0.0; 3]; 3];
                        for (i, row) in rows.iter().enumerate().take(3) {
                            let rv = jv::arr(Some(row));
                            for j in 0..3 {
                                m[i][j] = rv.get(j).and_then(|x| jv::as_num(Some(x))).unwrap_or(0.0);
                            }
                        }
                        m
                    },
                    [0.0, 0.0, 1.0],
                )
            } else {
                [0.0, 0.0, 1.0]
            };
            let fa = solve(&machine, vec, &ang)?;
            let x = xf_of(&machine, &fa)?;
            if !multi {
                let qm = match &qmat {
                    Some(qm) => {
                        let rows = jv::arr(Some(qm));
                        let mut m = [[0.0; 3]; 3];
                        for (i, row) in rows.iter().enumerate().take(3) {
                            let rv = jv::arr(Some(row));
                            for j in 0..3 {
                                m[i][j] = rv.get(j).and_then(|v| jv::as_num(Some(v))).unwrap_or(0.0);
                            }
                        }
                        Some(m)
                    }
                    None => None,
                };
                let m = match qm {
                    Some(q) => mul_mm(x.0, q),
                    None => x.0,
                };
                let is_id = m
                    .iter()
                    .enumerate()
                    .all(|(i, row)| row.iter().enumerate().all(|(j, c)| (c - if i == j { 1.0 } else { 0.0 }).abs() < 1e-15));
                if !is_id || x.1.iter().any(|c| c.abs() > 1e-12) {
                    z_kept = keeps_z(m);
                    tx = Some((m, x.1));
                }
            }
            first_ang = Some(fa);
        }
        let first = if multi {
            let fa = first_ang.as_ref().unwrap_or(nullv());
            let x = xf_of(&machine, fa)?;
            let o = mul_mv(x.0, arr3(vget(m0, "p"))?);
            [o[0] + x.1[0], o[1] + x.1[1], o[2] + x.1[2]]
        } else {
            out_pt(&tx, arr3(vget(m0, "p"))?)
        };
        r.setv("first.x", jv::num(first[0]));
        r.setv("first.y", jv::num(first[1]));
        r.setv("first.z", jv::num(first[2]));
        if let Some(fa) = &first_ang {
            if rotary_machine && !same_ang(Some(fa), ang.as_ref()) {
                r.need("index")?;
                r.setv("rot.a", fa.get("a").cloned().unwrap_or(Value::Null));
                r.setv("rot.b", fa.get("b").cloned().unwrap_or(Value::Null));
                r.setv("rot.c", fa.get("c").cloned().unwrap_or(Value::Null));
                r.fire("index")?;
                ang = Some(fa.clone());
            }
        }
        let speeds = vget(p, "speeds");
        if pkind != "probe" && !strict_same(speeds.get("rpm"), rpm.as_ref()) {
            rpm = speeds.get("rpm").cloned();
            r.setv("rpm", Value::String(js::string_of(rpm.as_ref())));
            r.fire("spindle")?;
        }
        r.fire("approach")?;
        if multi {
            r.need("rapid-rotary")?;
            r.need("feed-rotary")?;
            let mut prev_tip: Option<[f64; 3]> = None;
            for (k, m) in moves.iter().enumerate() {
                let a = match m.get("a").filter(|v| jv::truthy(Some(v))) {
                    Some(v) => arr3(v)?,
                    None => [0.0, 0.0, 1.0],
                };
                let aa = solve(&machine, a, &ang)?;
                let x = xf_of(&machine, &aa)?;
                let mp = arr3(vget(m, "p"))?;
                let o = mul_mv(x.0, mp);
                let w = [o[0] + x.1[0], o[1] + x.1[1], o[2] + x.1[2]];
                let mk = jv::s(m, "k");
                let turned = !same_ang(Some(&aa), ang.as_ref());
                let mut invf: Value = Value::Null;
                if mk != "rapid" {
                    if let Some(prev) = prev_tip {
                        let dist = js::hypot3(mp[0] - prev[0], mp[1] - prev[1], mp[2] - prev[2]);
                        let mut deg = 0.0f64;
                        if let Some(a0) = ang.as_ref().filter(|v| v.is_object()) {
                            for c in ["a", "b", "c"] {
                                let x1 = aa.get(c).and_then(|v| jv::as_num(Some(v)));
                                let x2 = a0.get(c).and_then(|v| jv::as_num(Some(v)));
                                if let (Some(x1), Some(x2)) = (x1, x2) {
                                    deg = deg.max((x1 - x2).abs());
                                }
                            }
                        }
                        let mf = jv::n(m, "f");
                        invf = jv::num(1.0 / js::max(js::max(dist / mf, deg / 3600.0), 1e-6));
                    }
                }
                let extra = jv::obj(vec![
                    ("f", m.get("f").cloned().unwrap_or(Value::Null)),
                    ("inverse", Value::Bool(mk != "rapid" && !jv::truthy(machine.get("tcp")) && turned)),
                    ("invf", invf),
                ]);
                let kind = if mk == "rapid" { "rapid-rotary" } else { "feed-rotary" };
                r.rotary_move(kind, w, &aa, &extra)?;
                if k == 0 {
                    if let Some(c) = &cool_on {
                        if !truthy(&r.getv("cool")) {
                            r.setv("coolant.mode", c.clone());
                            r.fire("coolant-on")?;
                            r.setv("cool", Value::Bool(true));
                        }
                    }
                }
                ang = Some(aa);
                prev_tip = Some(mp);
            }
            r.fire("rotary-end")?;
            continue;
        }
        r.move_("rapid", first, None)?;
        if let Some(c) = &cool_on {
            if !truthy(&r.getv("cool")) && pkind != "probe" {
                r.setv("coolant.mode", c.clone());
                r.fire("coolant-on")?;
                r.setv("cool", Value::Bool(true));
            }
        }
        let mut lp = arr3(vget(m0, "p"))?;
        for m in moves.iter().skip(1) {
            let mk = jv::s(m, "k");
            if mk == "probeset" {
                r.setv("probe.kind", m.get("kind").cloned().unwrap_or(Value::Null));
                r.setv("probe.action", m.get("action").cloned().unwrap_or(Value::Null));
                r.setv("probe.expect", m.get("expect").cloned().unwrap_or(Value::Null));
                r.setv("probe.cx", m.get("cx").cloned().unwrap_or(Value::Null));
                r.setv("probe.cy", m.get("cy").cloned().unwrap_or(Value::Null));
                r.need("probe-set")?;
                r.fire("probe-set")?;
                continue;
            }
            if mk == "probe" {
                let mp = arr3(vget(m, "p"))?;
                let w = out_pt(&tx, mp);
                r.setv("x", jv::num(w[0]));
                r.setv("y", jv::num(w[1]));
                r.setv("z", jv::num(w[2]));
                r.setv("f", m.get("f").cloned().unwrap_or(Value::Null));
                r.setv("moved", Value::Bool(true));
                r.setv("probe.n", Value::String(js::string_of(m.get("n"))));
                r.setv("probe.axis", m.get("axis").cloned().unwrap_or(Value::Null));
                let kk = match jv::s(m, "axis") {
                    "x" => "1",
                    "y" => "2",
                    "z" => "3",
                    _ => "undefined",
                };
                r.setv("probe.k", Value::String(kk.into()));
                r.need("probe-move")?;
                r.fire("probe-move")?;
                lp = mp;
                continue;
            }
            if mk == "arc" {
                let mp = arr3(vget(m, "p"))?;
                let helix_lines = jv::truthy(def.get("helixLines"));
                if z_kept && !(helix_lines && q(mp[2]) != q(lp[2])) {
                    let c = jv::arr(m.get("c"));
                    let cx = c.first().and_then(|x| jv::as_num(Some(x))).unwrap_or(0.0);
                    let cy = c.get(1).and_then(|x| jv::as_num(Some(x))).unwrap_or(0.0);
                    let mc = if let Some((mm, dd)) = &tx {
                        let o = mul_mv(*mm, [cx, cy, mp[2]]);
                        [o[0] + dd[0], o[1] + dd[1], o[2] + dd[2]]
                    } else {
                        [cx, cy, 0.0]
                    };
                    let out_m = {
                        let mut m2 = m.clone();
                        if tx.is_some() {
                            jv::set(&mut m2, "c", jv::nums(&mc[..2]));
                        }
                        m2
                    };
                    let op = out_pt(&tx, mp);
                    r.move_("arc", op, Some(&out_m))?;
                } else {
                    for pt in arc_points(lp, m, 0.005) {
                        let op = out_pt(&tx, pt);
                        let fm = jv::obj(vec![("f", m.get("f").cloned().unwrap_or(Value::Null))]);
                        r.move_("feed", op, Some(&fm))?;
                    }
                }
                lp = mp;
                continue;
            }
            if mk != "cycle" {
                let mp = arr3(vget(m, "p"))?;
                let op = out_pt(&tx, mp);
                r.move_(mk, op, Some(m))?;
                lp = mp;
                continue;
            }
            // a canned cycle
            let holes = jv::arr(m.get("holes"));
            let last_hole = holes.last().cloned().unwrap_or(Value::Null);
            let canned = jv::truthy(def.get("canned"));
            let reduce = jv::n(m, "reduce");
            let dwell = jv::n(m, "dwell");
            let mkind = jv::s(m, "kind");
            let dwell_cycles = jv::arr(def.get("dwellCycles"));
            let has_dwell = dwell_cycles.iter().any(|d| d.as_str() == Some(mkind));
            if !canned || !z_kept || reduce > 0.0 || (dwell > 0.0 && !has_dwell) {
                for e in expand_cycle(m) {
                    if jv::s(&e, "k") == "dwell" {
                        r.wait(jv::n(&e, "s"))?;
                    } else {
                        let ep = arr3(vget(&e, "p"))?;
                        let op = out_pt(&tx, ep);
                        let k = jv::s(&e, "k").to_string();
                        r.move_(&k, op, Some(&e))?;
                    }
                }
                let at = jv::arr(last_hole.get("at"));
                lp = [g(at, 0), g(at, 1), if jv::s(&last_hole, "ret") == "r" { jv::n(&last_hole, "r") } else { jv::n(m, "init") }];
                continue;
            }
            let dzc = match &tx {
                Some((mm, dd)) => {
                    let o = mul_mv(*mm, [0.0, 0.0, 0.0]);
                    o[2] + dd[2]
                }
                None => 0.0,
            };
            r.setv("cycle.kind", m.get("kind").cloned().unwrap_or(Value::Null));
            r.setv("cycle.init", jv::num(jv::n(m, "init") + dzc));
            r.setv("feed", jv::num(jv::n(m, "f")));
            r.dwell_vars(dwell);
            r.fire("cycle-start")?;
            let m_init = jv::n(m, "init");
            let hv = |r: &mut Runner, hl: &Value, k: usize| {
                let hl_at = jv::arr(hl.get("at"));
                let at = match &tx {
                    Some((mm, dd)) => {
                        let o = mul_mv(*mm, [g(hl_at, 0), g(hl_at, 1), 0.0]);
                        [o[0] + dd[0], o[1] + dd[1], o[2] + dd[2]]
                    }
                    None => [g(hl_at, 0), g(hl_at, 1), 0.0],
                };
                let z = jv::n(hl, "z");
                let rr = jv::n(hl, "r");
                let top = jv::n(hl, "top");
                let qq = jv::n(hl, "q");
                let ret_r = jv::s(hl, "ret") == "r";
                r.setv("hole.x", jv::num(at[0]));
                r.setv("hole.y", jv::num(at[1]));
                r.setv("hole.z", jv::num(z + dzc));
                r.setv("hole.r", jv::num(rr + dzc));
                r.setv("hole.q", jv::num(qq));
                r.setv("hole.top", jv::num(top + dzc));
                r.setv("hole.return", Value::String(if ret_r { "r" } else { "init" }.into()));
                r.setv("hole.first", Value::Bool(k == 0));
                r.setv("hole.depth", jv::num(z - top));
                r.setv("hole.clear", jv::num(rr - top));
                r.setv("hole.clear2", jv::num((if ret_r { rr } else { m_init }) - top));
                r.setv("hole.pass", jv::num(if qq > 0.0 { qq } else { top - z }));
            };
            for (k, hl) in holes.iter().enumerate() {
                hv(&mut r, hl, k);
                r.fire("cycle-hole")?;
            }
            hv(&mut r, &last_hole, holes.len().saturating_sub(1));
            r.fire("cycle-end")?;
            let at = jv::arr(last_hole.get("at"));
            lp = [g(at, 0), g(at, 1), if jv::s(&last_hole, "ret") == "r" { jv::n(&last_hole, "r") } else { m_init }];
        }
    }
    if broke {
        restate(&mut r, &settings);
    }
    if cool_left {
        r.setv("cool", Value::Bool(true));
    }
    r.fire("end")?;
    Ok(jv::obj(vec![
        ("text", Value::String(format!("{}\n", r.out.join("\n")))),
        ("ext", def.get("ext").cloned().unwrap_or(Value::Null)),
        ("post", def.get("id").cloned().unwrap_or(Value::Null)),
    ]))
}

/// `sameAng(a, b)` with a nullish normalisation for the rpm comparison.
fn strict_same(a: Option<&Value>, b: Option<&Value>) -> bool {
    let (None | Some(Value::Null), None | Some(Value::Null)) = (a, b) else {
        return jv::strict_eq(a.or(Some(nullv())), b.or(Some(nullv())));
    };
    true
}

fn place_note(r: &mut Runner, semi: bool, p: &Value) {
    let Some(place) = p.get("place").filter(|v| jv::truthy(Some(v))) else { return };
    let words = format!(
        "Place {} of {}, X{} Y{}",
        num(jv::n(place, "n"), false),
        num(jv::n(place, "of"), false),
        num(jv::n(place, "x"), false),
        num(jv::n(place, "y"), false)
    );
    let line = if semi { format!("; {words}") } else { format!("({words})") };
    r.plain(&line);
}

fn restate(r: &mut Runner, settings: &[Vec<String>]) {
    let mut seen: HashSet<String> = HashSet::new();
    let settings = settings.to_vec();
    for words in settings {
        if words.iter().all(|w| seen.contains(w)) {
            continue;
        }
        for w in &words {
            seen.insert(w.clone());
        }
        r.line(&words.join(" "));
    }
}
