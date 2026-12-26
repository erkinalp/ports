//! `base-lex.js` of 0.16.0 (the part the page-content reader needs): a PDF content stream as a list of operations,
//! each with its byte range, and the tokens that make them up. ISO 32000 §7.2 (lexical conventions),
//! §7.8.2 (content streams) and §8.9.7 (inline images).
//!
//! `parse_ops(bytes)` → `{ops, problems, tail}`: each op is `{op, args, s, e}` where `s..e` is its byte range (first
//! operand to the end of the operator). Bytes between ops are never parsed into anything, so writing a stream back
//! from its ops with no edits gives it back exactly, and an edit only rewrites the bytes of the ops it touches.
//!
//! Tokens `{t, s, e, v}`: `t` is `num`, `name`, `str`, `hex`, `bool`, `null`, `arr`, `dict`, `op` (an operator), or
//! `kw` (a keyword that is not an operator, kept as an operand so a broken stream still round-trips). Inline images:
//! `{op: "BI", dict, data: {s, e}, s, e}` (the dict's keys are names). Nothing throws on a damaged stream: oddities go
//! in `problems` and the bytes stay as they were.
//!
//! Ported for MRK-001: `nextToken`, `compound`, `inlineEnd`, `parseOps` and `concat` (the reader's half). MRK-002
//! brought the pieces the edit writer needs: `splice`, `num`, `ascii` and `stringToken` (with [`ByteEdit`] the range
//! replacement `splice` applies). MRK-007 finished the module: `writeOps` (byte-exact round-trip writing and the
//! edit path) and `tokenValue` (`nameToken` is `base_content::name_token`).
//! Spec gaps: a nested array/dict deeper than [`MAX_NEST`] is reported as a problem instead of recursing (the JS has
//! no limit; a hostile stream would overflow the stack); [`write_ops`] refuses an operation list whose ranges go
//! backwards or past the stream (the JS `subarray` would duplicate bytes), and [`token_value`] turns a non-finite
//! number into null (JSON has no Infinity or NaN).

use cc_markup::js::f2u;
use serde_json::{Map, Value};

/// Deepest array/dict nesting read from a stream (the JS recurses without a limit).
pub const MAX_NEST: usize = 64;
/// Most operations read from one stream (the JS has no limit).
pub const MAX_OPS: usize = 2_000_000;
/// Most tokens read from one stream (operands included).
pub const MAX_TOKENS: usize = 4_000_000;
/// Most items in one array or dictionary.
pub const MAX_ITEMS: usize = 250_000;

const fn ws_table() -> [bool; 256] {
    let mut t = [false; 256];
    t[0] = true;
    t[9] = true;
    t[10] = true;
    t[12] = true;
    t[13] = true;
    t[32] = true;
    t
}
static WS: [bool; 256] = ws_table();

fn is_ws(c: u8) -> bool {
    WS[usize::from(c)]
}

fn is_delim(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

fn is_regular(c: u8) -> bool {
    !is_ws(c) && !is_delim(c)
}

fn latin1(b: &[u8], s: usize, e: usize) -> String {
    b.get(s..e).unwrap_or(&[]).iter().map(|c| char::from(*c)).collect()
}

fn hex_digit(x: u8) -> i32 {
    match x {
        b'0'..=b'9' => i32::from(x - b'0'),
        b'A'..=b'F' => i32::from(x) - 55,
        b'a'..=b'f' => i32::from(x) - 87,
        _ => -1,
    }
}

/// A token's kind and value.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Num(f64),
    Name(String),
    /// a literal string's decoded bytes
    Str(Vec<u8>),
    /// a hex string's decoded bytes
    Hex(Vec<u8>),
    Bool(bool),
    Null,
    Arr(Vec<Token>),
    /// key/value tokens in order
    Dict(Vec<Token>),
    Op(String),
    Kw(String),
    LBracket,
    RBracket,
    LDict,
    RDict,
    LBrace,
    RBrace,
}

impl Kind {
    /// The token's `t` as `base-lex.js` names it.
    pub fn type_name(&self) -> &'static str {
        match self {
            Kind::Num(_) => "num",
            Kind::Name(_) => "name",
            Kind::Str(_) => "str",
            Kind::Hex(_) => "hex",
            Kind::Bool(_) => "bool",
            Kind::Null => "null",
            Kind::Arr(_) => "arr",
            Kind::Dict(_) => "dict",
            Kind::Op(_) => "op",
            Kind::Kw(_) => "kw",
            Kind::LBracket => "[",
            Kind::RBracket => "]",
            Kind::LDict => "<<",
            Kind::RDict => ">>",
            Kind::LBrace => "{",
            Kind::RBrace => "}",
        }
    }
}

/// One token with its byte range `s..e` in the stream.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: Kind,
    pub s: usize,
    pub e: usize,
    /// an unclosed string, array or dict
    pub open: bool,
}

impl Token {
    fn plain(kind: Kind, s: usize, e: usize) -> Token {
        Token { kind, s, e, open: false }
    }
    pub fn as_num(&self) -> Option<f64> {
        match &self.kind {
            Kind::Num(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_name(&self) -> Option<&str> {
        match &self.kind {
            Kind::Name(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_op(&self) -> Option<&str> {
        match &self.kind {
            Kind::Op(v) | Kind::Kw(v) => Some(v),
            _ => None,
        }
    }
    /// A string token's bytes (`str` or `hex`).
    pub fn string_bytes(&self) -> Option<&[u8]> {
        match &self.kind {
            Kind::Str(v) | Kind::Hex(v) => Some(v),
            _ => None,
        }
    }
    pub fn is_hex(&self) -> bool {
        matches!(self.kind, Kind::Hex(_))
    }
    pub fn is_str_or_hex(&self) -> bool {
        matches!(self.kind, Kind::Str(_) | Kind::Hex(_))
    }
}

/// A damaged-stream oddity: where and what.
#[derive(Debug, Clone, PartialEq)]
pub struct LexProblem {
    pub at: usize,
    pub what: String,
}

/// One content-stream operation: its operator, operands and byte range.
#[derive(Debug, Clone, PartialEq)]
pub struct Op {
    pub op: String,
    pub args: Vec<Token>,
    /// inline images: the BI dictionary's tokens (key, value, …), else empty
    pub dict: Vec<Token>,
    /// inline images: `s..e` of the image data, else `None`
    pub data: Option<(usize, usize)>,
    pub s: usize,
    pub e: usize,
}

/// `parseOps(b)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub ops: Vec<Op>,
    pub problems: Vec<LexProblem>,
    /// operands left over with no operator at the end
    pub tail: Vec<Token>,
}

/// A signed integer from a JS number (truncating toward zero, clamped).
pub(crate) fn to_i64(x: f64) -> i64 {
    if !x.is_finite() {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation)]
    {
        x.trunc().clamp(-9.0e15, 9.0e15) as i64
    }
}

/// `Number(word)` of a content-stream number word (JS's two regexes).
fn num_word(word: &str) -> Option<(f64, bool)> {
    let bs = word.as_bytes();
    let mut i = 0usize;
    if matches!(bs.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    // /^[+-]?(\d+\.?\d*|\.\d+)$/
    let rest = bs.get(i..).unwrap_or(&[]);
    let int_digits = rest.iter().take_while(|c| c.is_ascii_digit()).count();
    let mut ok1 = false;
    if int_digits > 0 {
        let after = rest.get(int_digits..).unwrap_or(&[]);
        if let Some(r) = after.strip_prefix(b".") {
            ok1 = r.iter().all(|c| c.is_ascii_digit());
        } else {
            ok1 = after.is_empty();
        }
    } else if let Some(r) = rest.strip_prefix(b".") {
        ok1 = !r.is_empty() && r.iter().all(|c| c.is_ascii_digit());
    }
    if ok1 {
        let v = word.parse::<f64>().unwrap_or(f64::NAN);
        return Some((v, false));
    }
    // /^[+-]?\d*\.?\d*$/
    let mut dot = false;
    let mut ok2 = true;
    for c in rest {
        if *c == b'.' && !dot {
            dot = true;
        } else if !c.is_ascii_digit() {
            ok2 = false;
            break;
        }
    }
    if ok2 {
        // word.replace(/^([+-]?)\.?$/, '$10') is "" or the sign; Number(...) || 0
        let v = word.parse::<f64>().unwrap_or(0.0);
        let v = if v.is_nan() { 0.0 } else { v };
        return Some((v, true));
    }
    None
}

/// One token from `i` (white space and comments skipped), with the index after it; `None` at the end.
fn next_token_at(b: &[u8], mut i: usize, end: usize) -> Option<(Token, usize)> {
    loop {
        while i < end && b.get(i).is_some_and(|c| is_ws(*c)) {
            i += 1;
        }
        if i >= end {
            return None;
        }
        if b.get(i) != Some(&b'%') {
            break;
        }
        while i < end && !matches!(b.get(i), Some(10 | 13)) {
            i += 1;
        }
    }
    let s = i;
    let c = *b.get(i)?;
    if c == b'(' {
        let mut depth = 1usize;
        i += 1;
        let mut out: Vec<u8> = Vec::new();
        while i < end && depth > 0 {
            let x = *b.get(i)?;
            if x == b'\\' {
                let y = b.get(i + 1).copied();
                i += 2;
                let Some(y) = y else { break };
                match y {
                    b'n' => out.push(10),
                    b'r' => out.push(13),
                    b't' => out.push(9),
                    b'b' => out.push(8),
                    b'f' => out.push(12),
                    b'\r' => {
                        if b.get(i) == Some(&b'\n') {
                            i += 1;
                        }
                    }
                    b'\n' => {}
                    b'0'..=b'7' => {
                        let mut v = u32::from(y - b'0');
                        for _ in 0..2 {
                            match b.get(i) {
                                Some(d @ b'0'..=b'7') => {
                                    v = v * 8 + u32::from(d - b'0');
                                    i += 1;
                                }
                                _ => break,
                            }
                        }
                        out.push(u8::try_from(v & 255).unwrap_or(0));
                    }
                    _ => out.push(y),
                }
                continue;
            }
            if x == b'(' {
                depth += 1;
            } else if x == b')' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    i += 1;
                    break;
                }
            }
            if x == b'\r' {
                if b.get(i + 1) == Some(&b'\n') {
                    i += 1;
                    out.push(10);
                } else {
                    out.push(10);
                }
            } else {
                out.push(x);
            }
            i += 1;
        }
        let open = depth > 0;
        return Some((Token { kind: Kind::Str(out), s, e: i, open }, i));
    }
    if c == b'<' {
        if b.get(i + 1) == Some(&b'<') {
            return Some((Token::plain(Kind::LDict, s, i + 2), i + 2));
        }
        i += 1;
        let mut out: Vec<u8> = Vec::new();
        let mut hi: i32 = -1;
        while i < end && b.get(i) != Some(&b'>') {
            let x = *b.get(i)?;
            i += 1;
            let d = hex_digit(x);
            if d < 0 {
                continue;
            }
            if hi < 0 {
                hi = d;
            } else {
                out.push(u8::try_from(hi * 16 + d).unwrap_or(0));
                hi = -1;
            }
        }
        if hi >= 0 {
            out.push(u8::try_from(hi * 16).unwrap_or(0));
        }
        let e = end.min(i.saturating_add(1));
        return Some((Token::plain(Kind::Hex(out), s, e), e));
    }
    if c == b'>' {
        if b.get(i + 1) == Some(&b'>') {
            return Some((Token::plain(Kind::RDict, s, i + 2), i + 2));
        }
        return Some((Token::plain(Kind::Kw(">".into()), s, i + 1), i + 1));
    }
    if c == b'[' || c == b']' || c == b'{' || c == b'}' {
        let kind = match c {
            b'[' => Kind::LBracket,
            b']' => Kind::RBracket,
            b'{' => Kind::LBrace,
            _ => Kind::RBrace,
        };
        return Some((Token::plain(kind, s, i + 1), i + 1));
    }
    if c == b')' {
        return Some((Token::plain(Kind::Kw(")".into()), s, i + 1), i + 1));
    }
    if c == b'/' {
        i += 1;
        let mut v = String::new();
        while i < end && b.get(i).is_some_and(|c| is_regular(*c)) {
            if b.get(i) == Some(&b'#') && i + 2 < end {
                let h = b.get(i + 1..i + 3).map(|h| latin1(h, 0, h.len()));
                if let Some(h) = h {
                    if let Ok(n) = u32::from_str_radix(&h, 16) {
                        if let Some(ch) = char::from_u32(n) {
                            v.push(ch);
                            i += 3;
                            continue;
                        }
                    }
                }
            }
            v.push(char::from(*b.get(i)?));
            i += 1;
        }
        return Some((Token::plain(Kind::Name(v), s, i), i));
    }
    while i < end && b.get(i).is_some_and(|c| is_regular(*c)) {
        i += 1;
    }
    let word = latin1(b, s, i);
    if let Some((v, odd)) = num_word(&word) {
        let t = Token { kind: Kind::Num(v), s, e: i, open: odd };
        return Some((t, i));
    }
    if word == "true" || word == "false" {
        return Some((Token::plain(Kind::Bool(word == "true"), s, i), i));
    }
    if word == "null" {
        return Some((Token::plain(Kind::Null, s, i), i));
    }
    Some((Token::plain(Kind::Op(word), s, i), i))
}

/// `nextToken(b, i, end)`: one token with its `s..e` (the next index is the token's `e`).
pub fn next_token(b: &[u8], i: usize, end: usize) -> Option<Token> {
    next_token_at(b, i, end).map(|(t, _)| t)
}

/// Collect an array / dict from the token after its opener. Returns the compound token and the next index.
fn compound(b: &[u8], open: &Token, end: usize, problems: &mut Vec<LexProblem>, depth: usize) -> (Token, usize) {
    let close = &open.kind;
    let is_dict = matches!(close, Kind::LDict);
    if depth >= MAX_NEST {
        problems.push(LexProblem { at: open.s, what: "nesting too deep".into() });
        let t = Token { kind: if is_dict { Kind::Dict(Vec::new()) } else { Kind::Arr(Vec::new()) }, s: open.s, e: open.s, open: true };
        return (t, open.s);
    }
    let mut items: Vec<Token> = Vec::new();
    let mut i = open.e;
    loop {
        if items.len() >= MAX_ITEMS {
            problems.push(LexProblem { at: open.s, what: "too many items".into() });
            let t = Token { kind: if is_dict { Kind::Dict(items) } else { Kind::Arr(items) }, s: open.s, e: i, open: true };
            return (t, i);
        }
        let Some((mut tk, j)) = next_token_at(b, i, end) else {
            problems.push(LexProblem { at: open.s, what: format!("unclosed {}", open.kind.type_name()) });
            let t = Token { kind: if is_dict { Kind::Dict(items) } else { Kind::Arr(items) }, s: open.s, e: i, open: true };
            return (t, i);
        };
        let closes =
            matches!((&open.kind, &tk.kind), (Kind::LBracket, Kind::RBracket) | (Kind::LDict, Kind::RDict) | (Kind::LBrace, Kind::RBrace));
        if closes {
            let t = Token { kind: if is_dict { Kind::Dict(items) } else { Kind::Arr(items) }, s: open.s, e: tk.e, open: false };
            let _ = j;
            return (t, tk.e);
        }
        if matches!(tk.kind, Kind::LBracket | Kind::LDict | Kind::LBrace) {
            let (c, jj) = compound(b, &tk, end, problems, depth + 1);
            items.push(c);
            i = jj;
            continue;
        }
        if matches!(tk.kind, Kind::Op(_)) {
            if let Kind::Op(w) = tk.kind {
                tk.kind = Kind::Kw(w);
            }
        }
        items.push(tk);
        i = j;
    }
}

/// Where an inline image's data ends: `(dataEnd, eiStart, eiEnd)` (§8.9.7).
fn inline_end(b: &[u8], from: usize, end: usize, dict: &[Token]) -> (usize, usize, usize) {
    let get = |keys: &[&str]| -> Option<&Token> {
        let mut k = 0usize;
        while k + 1 < dict.len() {
            let n = match &dict[k].kind {
                Kind::Name(v) => Some(v.as_str()),
                _ => None,
            };
            if n.is_some_and(|n| keys.contains(&n)) {
                return dict.get(k + 1);
            }
            k += 2;
        }
        None
    };
    if let Some(len) = get(&["L", "Length"]) {
        if let Some(v) = len.as_num() {
            if v >= 0.0 {
                let de = from.saturating_add(usize::try_from(f2u(v)).unwrap_or(usize::MAX).min(end));
                let de = de.min(end);
                if let Some(ei) = next_token(b, de, end) {
                    if ei.kind == Kind::Op("EI".into()) {
                        return (de, ei.s, ei.e);
                    }
                }
            }
        }
    }
    let filt = get(&["F", "Filter"]);
    let raw = match filt {
        None => true,
        Some(t) => matches!(&t.kind, Kind::Arr(a) if a.is_empty()),
    };
    if raw {
        let w = get(&["W", "Width"]).and_then(Token::as_num);
        let h = get(&["H", "Height"]).and_then(Token::as_num);
        let bpc = get(&["BPC", "BitsPerComponent"]).and_then(Token::as_num);
        let im = get(&["IM", "ImageMask"]).is_some_and(|t| matches!(t.kind, Kind::Bool(true)));
        let cs = get(&["CS", "ColorSpace"]);
        let comps: f64 = if im {
            1.0
        } else {
            match cs.map(|t| &t.kind) {
                None => 1.0,
                Some(Kind::Name(n)) => match n.as_str() {
                    "G" | "DeviceGray" | "I" | "Indexed" => 1.0,
                    "RGB" | "DeviceRGB" => 3.0,
                    "CMYK" | "DeviceCMYK" => 4.0,
                    _ => 0.0,
                },
                Some(Kind::Arr(_)) => 1.0,
                _ => 0.0,
            }
        };
        let bits: f64 = if im { 1.0 } else { bpc.unwrap_or(0.0) };
        if let (Some(w), Some(h)) = (w, h) {
            if comps != 0.0 && bits != 0.0 {
                let bytes = ((w * comps * bits) / 8.0).ceil() * h;
                if bytes.is_finite() && bytes >= 0.0 {
                    let de = from.saturating_add(usize::try_from(f2u(bytes)).unwrap_or(usize::MAX)).min(end);
                    if let Some(ei) = next_token(b, de, end) {
                        if ei.kind == Kind::Op("EI".into()) {
                            return (de, ei.s, ei.e);
                        }
                    }
                }
            }
        }
    }
    // Otherwise: the first "EI" between white space that is followed by something that reads as content.
    let mut i = from;
    while i + 1 < end {
        if b.get(i) == Some(&b'E') && b.get(i + 1) == Some(&b'I') {
            let i_ok = i == from || b.get(i - 1).is_some_and(|c| *c == 0 || is_ws(*c));
            if i_ok {
                let after = i + 2;
                let after_ok = after >= end || !b.get(after).is_some_and(|c| !is_ws(*c) && !is_delim(*c));
                if after_ok {
                    let mut ok = true;
                    let lim = end.min(after.saturating_add(24));
                    let mut k = after;
                    while k < lim {
                        if let Some(c) = b.get(k) {
                            if *c > 126 || (*c < 32 && !is_ws(*c)) {
                                ok = false;
                                break;
                            }
                        }
                        k += 1;
                    }
                    if ok {
                        return (if i > from { i - 1 } else { i }, i, after);
                    }
                }
            }
        }
        i += 1;
    }
    (end, end, end)
}

/// `parseOps(b, end)`.
pub fn parse_ops(b: &[u8], end: usize) -> Parsed {
    let end = end.min(b.len());
    let mut ops: Vec<Op> = Vec::new();
    let mut problems: Vec<LexProblem> = Vec::new();
    let mut args: Vec<Token> = Vec::new();
    let mut i = 0usize;
    let mut tokens = 0usize;
    loop {
        if ops.len() >= MAX_OPS || tokens >= MAX_TOKENS {
            let at = ops.last().map_or(0, |o| o.e);
            problems.push(LexProblem { at, what: "too many operations".into() });
            break;
        }
        tokens = tokens.saturating_add(1);
        let Some(mut tk) = next_token(b, i, end) else { break };
        if matches!(tk.kind, Kind::LBracket | Kind::LDict | Kind::LBrace) {
            let (c, j) = compound(b, &tk, end, &mut problems, 0);
            args.push(c);
            i = j;
            continue;
        }
        let is_op = matches!(tk.kind, Kind::Op(_));
        if !is_op {
            if matches!(tk.kind, Kind::RBracket | Kind::RDict | Kind::RBrace) {
                let t = tk.kind.type_name();
                problems.push(LexProblem { at: tk.s, what: format!("stray {t}") });
            }
            let e = tk.e;
            args.push(tk);
            i = e;
            continue;
        }
        let s = args.first().map_or(tk.s, |a| a.s);
        let opname = tk.as_op().unwrap_or("").to_string();
        if opname == "BI" {
            let mut dict: Vec<Token> = Vec::new();
            let mut j = tk.e;
            let mut id: Option<Token> = None;
            loop {
                if dict.len() >= MAX_TOKENS / 2 {
                    break;
                }
                tokens = tokens.saturating_add(1);
                let Some(k) = next_token(b, j, end) else { break };
                if k.as_op() == Some("ID") && matches!(k.kind, Kind::Op(_)) {
                    id = Some(k);
                    break;
                }
                if matches!(k.kind, Kind::LBracket | Kind::LDict) {
                    let (c, jj) = compound(b, &k, end, &mut problems, 0);
                    dict.push(c);
                    j = jj;
                    continue;
                }
                j = k.e;
                dict.push(k);
            }
            let mut args = std::mem::take(&mut args);
            let Some(id) = id else {
                problems.push(LexProblem { at: tk.s, what: "BI without ID".into() });
                ops.push(Op { op: "BI".into(), args, dict, data: Some((j, j)), s, e: j });
                i = j;
                continue;
            };
            let from = id.e.saturating_add(1);
            let (de, eis, eie) = inline_end(b, from, end, &dict);
            if eis == end {
                problems.push(LexProblem { at: tk.s, what: "inline image without EI".into() });
            }
            let _ = &mut args;
            ops.push(Op { op: "BI".into(), args, dict, data: Some((from, de)), s, e: eie });
            i = eie;
            continue;
        }
        let e = tk.e;
        let args = std::mem::take(&mut args);
        ops.push(Op { op: opname, args, dict: Vec::new(), data: None, s, e });
        i = e;
        if tk.open {
            // only strings carry `open`; nothing to do
        }
        let _ = &mut tk;
    }
    if !args.is_empty() {
        if let Some(a) = args.first() {
            problems.push(LexProblem { at: a.s, what: "operands with no operator at the end".into() });
        }
    }
    Parsed { ops, problems, tail: args }
}

/// `concat(parts)`.
pub fn concat(parts: &[&[u8]]) -> Vec<u8> {
    let n: usize = parts.iter().map(|p| p.len()).sum();
    let mut out = Vec::with_capacity(n);
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

/// `num(v)`: a number as a content stream writes it (no exponent, at most 4 decimals; non-finite → "0"). As
/// JavaScript's `toFixed(4)`, a magnitude of 1e21 or more keeps its JS spelling (`1.7976931348623157e+308`), and the
/// `/\.?0+$/` strip that follows removes trailing zeros from that spelling too (so 1e100 becomes `1e+1`).
pub fn num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let x = if v.abs() < 5e-5 { 0.0 } else { v };
    let mut s = if x.abs() >= 1e21 { js_num_str(x) } else { format!("{x:.4}") };
    let trimmed = s.trim_end_matches('0');
    if trimmed.len() != s.len() {
        let keep = trimmed.strip_suffix('.').unwrap_or(trimmed).len();
        s.truncate(keep);
    }
    if s == "-0" { "0".into() } else { s }
}

/// Text → bytes (Latin-1; callers pass operator text only).
pub fn ascii(s: &str) -> Vec<u8> {
    s.chars().map(|ch| u8::try_from(u32::from(ch) & 0xff).unwrap_or(0)).collect()
}

/// Bytes as a PDF string token: literal when it is plain printable text, else hex.
pub fn string_token(bytes: &[u8]) -> String {
    let plain = bytes.iter().all(|c| (32..=126).contains(c));
    if !plain {
        let mut s = String::with_capacity(bytes.len().saturating_mul(2).saturating_add(2));
        s.push('<');
        for c in bytes {
            s.push_str(&format!("{c:02x}"));
        }
        s.push('>');
        return s;
    }
    let mut s = String::with_capacity(bytes.len().saturating_add(2));
    s.push('(');
    for c in bytes {
        if *c == 0x28 || *c == 0x29 || *c == 0x5c {
            s.push('\\');
        }
        s.push(char::from(*c));
    }
    s.push(')');
    s
}

/// One byte-range replacement for [`splice`]: replace `s..e` of a stream with `bytes` (an insertion when `s == e`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteEdit {
    pub s: usize,
    pub e: usize,
    pub bytes: Vec<u8>,
}

/// `splice(b, edits)`: apply non-overlapping byte-range replacements (sorted by `s`, then `e`); `Err` on overlap.
pub fn splice(b: &[u8], edits: &[ByteEdit]) -> Result<Vec<u8>, &'static str> {
    let mut list: Vec<&ByteEdit> = edits.iter().collect();
    list.sort_by_key(|x| (x.s, x.e));
    let mut parts: Vec<&[u8]> = Vec::with_capacity(list.len().saturating_mul(2).saturating_add(1));
    let mut at = 0usize;
    for ed in list {
        if ed.s < at || ed.e < ed.s || ed.e > b.len() {
            return Err("overlapping edits");
        }
        parts.push(b.get(at..ed.s).ok_or("overlapping edits")?);
        parts.push(&ed.bytes);
        at = ed.e;
    }
    parts.push(b.get(at..).ok_or("overlapping edits")?);
    Ok(concat(&parts))
}

/// `writeOps(b, ops, edits)`: the stream back from its operation list. With no edits the result is the input, byte for
/// byte (the bytes between operations — white space, comments — are copied as they were, and an operation's bytes are
/// copied from `s..e`); with edits it is [`splice`] of those byte ranges. `Err` when an operation's range goes
/// backwards or past the stream, where the JS `subarray` would silently duplicate bytes; the ops [`parse_ops`]
/// returns never do.
pub fn write_ops(b: &[u8], ops: &[Op], edits: &[ByteEdit]) -> Result<Vec<u8>, &'static str> {
    if !edits.is_empty() {
        return splice(b, edits);
    }
    let mut parts: Vec<&[u8]> = Vec::with_capacity(ops.len().saturating_mul(2).saturating_add(1));
    let mut at = 0usize;
    for o in ops {
        if o.s < at || o.e < o.s || o.e > b.len() {
            return Err("overlapping operations");
        }
        parts.push(b.get(at..o.s).ok_or("overlapping operations")?);
        parts.push(b.get(o.s..o.e).ok_or("overlapping operations")?);
        at = o.e;
    }
    parts.push(b.get(at..).ok_or("overlapping operations")?);
    Ok(concat(&parts))
}

/// JS `String(number)` (ECMAScript `Number::toString`, base 10): the shortest round-trip digits with JS's exponent
/// thresholds (plain up to 1e21 and down to 1e-6, else `d.ddde+e`).
fn js_num_str(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-Infinity".into() } else { "Infinity".into() };
    }
    if v == 0.0 {
        return "0".into();
    }
    let sign = if v < 0.0 { "-" } else { "" };
    // `{:e}` gives the shortest round-trip digits, e.g. `1.25e3` or `5e-7`.
    let e = format!("{:e}", v.abs());
    let (mant, exp) = e.split_once('e').unwrap_or((e.as_str(), "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let k = i32::try_from(digits.len()).unwrap_or(i32::MAX);
    let n = exp.saturating_add(1);
    let out = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat(usize::try_from(n.saturating_sub(k)).unwrap_or(0)))
    } else if 0 < n && n <= 21 {
        let n = usize::try_from(n).unwrap_or(0);
        format!("{}.{}", digits.get(..n).unwrap_or(&digits), digits.get(n..).unwrap_or(""))
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat(usize::try_from(-n).unwrap_or(0)))
    } else {
        let e = n.saturating_sub(1);
        let mant =
            if digits.len() > 1 { format!("{}.{}", digits.get(..1).unwrap_or(""), digits.get(1..).unwrap_or("")) } else { digits.clone() };
        format!("{mant}e{}{}", if e >= 0 { "+" } else { "-" }, e.unsigned_abs())
    };
    format!("{sign}{out}")
}

/// The property key JS makes of a dict's key token (`items[k].v`): names, operators and keywords are their own text;
/// bool and null their JS spelling; a number its JS `String(number)`; a string or hex string its `Uint8Array`
/// `toString` (bytes joined by commas); an array, dict or bracket token has no `v` at all — `undefined`.
fn prop_key(t: &Token) -> String {
    match &t.kind {
        Kind::Name(v) | Kind::Op(v) | Kind::Kw(v) => v.clone(),
        Kind::Bool(v) => v.to_string(),
        Kind::Null => "null".into(),
        Kind::Num(v) => js_num_str(*v),
        Kind::Str(b) | Kind::Hex(b) => b.iter().map(u8::to_string).collect::<Vec<String>>().join(","),
        Kind::Arr(_) | Kind::Dict(_) | Kind::LBracket | Kind::RBracket | Kind::LDict | Kind::RDict | Kind::LBrace | Kind::RBrace => {
            "undefined".into()
        }
    }
}

/// `tokenValue(tk)`: a token's value for comparisons, as JSON data: numbers, names and keywords as themselves,
/// strings and hex strings as arrays of bytes, arrays as arrays of values and dicts as objects keyed by their keys
/// (`None` is the JS `undefined`: a stray `]`, `>>` or `}`, or a bracket token, has no `v`). As `JSON.stringify`
/// does, an undefined array element becomes `null` and a dict entry whose value is undefined is left out (a later
/// pair with the same key overrides an earlier one, undefined included). A non-finite number becomes `null`.
pub fn token_value(tk: &Token) -> Option<Value> {
    Some(match &tk.kind {
        Kind::Num(v) => serde_json::Number::from_f64(*v).map_or(Value::Null, Value::Number),
        Kind::Name(v) | Kind::Op(v) | Kind::Kw(v) => Value::String(v.clone()),
        Kind::Str(b) | Kind::Hex(b) => Value::Array(b.iter().map(|c| Value::from(*c)).collect()),
        Kind::Bool(v) => Value::Bool(*v),
        Kind::Null => Value::Null,
        Kind::Arr(items) => Value::Array(items.iter().map(|t| token_value(t).unwrap_or(Value::Null)).collect()),
        Kind::Dict(items) => {
            let mut m = Map::new();
            let mut k = 0usize;
            while k + 1 < items.len() {
                let key = prop_key(&items[k]);
                match token_value(&items[k + 1]) {
                    Some(v) => {
                        m.insert(key, v);
                    }
                    None => {
                        m.remove(&key);
                    }
                }
                k += 2;
            }
            Value::Object(m)
        }
        Kind::LBracket | Kind::RBracket | Kind::LDict | Kind::RDict | Kind::LBrace | Kind::RBrace => return None,
    })
}
