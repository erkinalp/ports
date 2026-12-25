//! usda-read.js — reads USD text (`.usda`, "#usda 1.0") into an sdf.js Layer, with the same specs and fields the
//! binary reader produces for the same scene (attributes carry custom + variability; prims primChildren / properties /
//! variantSetChildren). From the published text format; our own tokenizer and recursive-descent parser. Untrusted
//! input: nesting depth and sizes capped, every value checked against its declared type. DOM-free.
//!
//! `read_usda(bytes, opts)` → Layer (`layer.format = 'usda'`); `is_usda(bytes)`.
//! Ported from `modelcraft-v0.16.0/app/usd/usda-read.js`.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::usd_codec::{Limits, UsdError, damaged, error_of, float_to_half, half_to_float, limits_of, msg, unsupported};
use crate::usd_sdf::{path as P, type_info, v};
use serde_json::{Map, Value, json};

/// `isUsda(bytes)`: the first 16 bytes start with `#usda `.
pub fn is_usda(b: &[u8]) -> bool {
    let head = String::from_utf8_lossy(b.get(..16).unwrap_or(b));
    head.starts_with("#usda ")
}

#[derive(Clone, Debug)]
enum Tk {
    Str,
    Asset,
    Path,
    Num,
    Id,
    Punct(char),
    Eof,
}

#[derive(Clone, Debug)]
struct Tok {
    k: Tk,
    v: Value,
    line: usize,
    int: bool,
    text: String,
}

impl Tok {
    fn is_id(&self, s: &str) -> bool {
        matches!(self.k, Tk::Id) && self.v.as_str() == Some(s)
    }
    fn is_punct(&self, c: char) -> bool {
        matches!(self.k, Tk::Punct(x) if x == c)
    }
    fn s(&self) -> String {
        self.v.as_str().unwrap_or("").to_string()
    }
}

const PUNCT: &str = "()[]{}=,;:.&";
const LISTOP_WORDS: [(&str, &str); 5] = [
    ("prepend", "prependedItems"),
    ("append", "appendedItems"),
    ("add", "addedItems"),
    ("delete", "deletedItems"),
    ("reorder", "orderedItems"),
];
fn listop_field(w: &str) -> Option<&'static str> {
    LISTOP_WORDS.iter().find(|(k, _)| *k == w).map(|(_, f)| *f)
}

const LAYER_META: &[(&str, &str, &str)] = &[
    ("defaultPrim", "defaultPrim", "token"),
    ("upAxis", "upAxis", "token"),
    ("metersPerUnit", "metersPerUnit", "double"),
    ("kilogramsPerUnit", "kilogramsPerUnit", "double"),
    ("startTimeCode", "startTimeCode", "double"),
    ("endTimeCode", "endTimeCode", "double"),
    ("timeCodesPerSecond", "timeCodesPerSecond", "double"),
    ("framesPerSecond", "framesPerSecond", "double"),
    ("framePrecision", "framePrecision", "int"),
    ("doc", "documentation", "string"),
    ("documentation", "documentation", "string"),
    ("comment", "comment", "string"),
    ("owner", "owner", "string"),
    ("customLayerData", "customLayerData", "dictionary"),
    ("expressionVariables", "expressionVariables", "dictionary"),
    ("colorConfiguration", "colorConfiguration", "asset"),
    ("colorManagementSystem", "colorManagementSystem", "token"),
    ("subLayers", "subLayers", "subLayers"),
    ("startFrame", "startFrame", "double"),
    ("endFrame", "endFrame", "double"),
];
const PRIM_META: &[(&str, &str, &str)] = &[
    ("kind", "kind", "token"),
    ("active", "active", "bool"),
    ("instanceable", "instanceable", "bool"),
    ("hidden", "hidden", "bool"),
    ("doc", "documentation", "string"),
    ("documentation", "documentation", "string"),
    ("comment", "comment", "string"),
    ("displayName", "displayName", "string"),
    ("displayGroup", "displayGroup", "string"),
    ("customData", "customData", "dictionary"),
    ("assetInfo", "assetInfo", "dictionary"),
    ("clips", "clips", "dictionary"),
    ("sdrMetadata", "sdrMetadata", "dictionary"),
    ("references", "references", "listop:reference"),
    ("payload", "payload", "listop:payload"),
    ("inherits", "inheritPaths", "listop:path"),
    ("specializes", "specializes", "listop:path"),
    ("variantSets", "variantSetNames", "listop:string"),
    ("variants", "variantSelection", "variantSelection"),
    ("apiSchemas", "apiSchemas", "listop:token"),
    ("permission", "permission", "permission"),
    ("symmetryFunction", "symmetryFunction", "token"),
    ("prefix", "prefix", "string"),
    ("suffix", "suffix", "string"),
    ("instanceName", "instanceName", "string"),
];
const PROP_META: &[(&str, &str, &str)] = &[
    ("interpolation", "interpolation", "token"),
    ("elementSize", "elementSize", "int"),
    ("customData", "customData", "dictionary"),
    ("doc", "documentation", "string"),
    ("documentation", "documentation", "string"),
    ("comment", "comment", "string"),
    ("displayName", "displayName", "string"),
    ("displayGroup", "displayGroup", "string"),
    ("hidden", "hidden", "bool"),
    ("colorSpace", "colorSpace", "token"),
    ("connectability", "connectability", "token"),
    ("renderType", "renderType", "token"),
    ("allowedTokens", "allowedTokens", "token[]"),
    ("sdrMetadata", "sdrMetadata", "dictionary"),
    ("unauthoredValuesIndex", "unauthoredValuesIndex", "int"),
    ("permission", "permission", "permission"),
    ("symmetricPeer", "symmetricPeer", "string"),
    ("prefix", "prefix", "string"),
    ("suffix", "suffix", "string"),
    ("limits", "limits", "dictionary"),
    ("arraySizeConstraint", "arraySizeConstraint", "int64"),
    ("displayUnit", "displayUnit", "token"),
];

fn syntax_err(line: usize, what: String) -> UsdError {
    damaged("ccusd.damaged.syntax", &json!({ "line": line, "what": what }))
}

fn tokenize(src: &str, limits: &Limits) -> Result<Vec<Tok>, UsdError> {
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut out: Vec<Tok> = Vec::new();
    let mut i = 0usize;
    let mut line = 1usize;
    let err = |line: usize, what: String| syntax_err(line, what);
    let esc_what = |key: &str| msg(key, &json!({}));
    while i < n {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c == ' ' || c == '\t' || c == '\r' || c == '\u{c}' {
            i += 1;
            continue;
        }
        if c == '#' {
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        let at = line;
        if c == '"' || c == '\'' {
            let triple = i + 2 < n && chars[i + 1] == c && chars[i + 2] == c;
            let qlen = if triple { 3 } else { 1 };
            let mut j = i + qlen;
            let mut s = String::new();
            loop {
                if j >= n {
                    return Err(err(at, msg("ccusd.syntax.end", &json!({ "what": msg("ccusd.part.string", &json!({})) }))));
                }
                if j + qlen <= n && (0..qlen).all(|k| chars[j + k] == c) {
                    j += qlen;
                    break;
                }
                let ch = chars[j];
                if ch == '\n' {
                    if !triple {
                        return Err(err(at, msg("ccusd.syntax.end", &json!({ "what": msg("ccusd.part.string", &json!({})) }))));
                    }
                    line += 1;
                }
                if ch == '\\' {
                    let e = chars.get(j + 1).copied();
                    if e == Some('x') {
                        let hex: String = chars.get(j + 2..j + 4).unwrap_or(&[]).iter().collect();
                        let cp = u32::from_str_radix(&hex, 16).unwrap_or(0);
                        if let Some(ch2) = char::from_u32(cp) {
                            s.push(ch2);
                        }
                        j += 4;
                        continue;
                    }
                    let mapped = match e {
                        Some('n') => Some('\n'),
                        Some('t') => Some('\t'),
                        Some('r') => Some('\r'),
                        Some('\\') => Some('\\'),
                        Some('"') => Some('"'),
                        Some('\'') => Some('\''),
                        Some('a') => Some('\u{7}'),
                        Some('b') => Some('\u{8}'),
                        Some('f') => Some('\u{c}'),
                        Some('v') => Some('\u{b}'),
                        Some('0') => Some('\0'),
                        _ => None,
                    };
                    if let Some(m) = mapped {
                        s.push(m);
                        j += 2;
                        continue;
                    }
                    if let Some(e) = e {
                        s.push(e);
                    }
                    j += 2;
                    continue;
                }
                s.push(ch);
                j += 1;
            }
            out.push(Tok { k: Tk::Str, v: json!(s), line: at, int: false, text: String::new() });
            i = j;
            continue;
        }
        if c == '@' {
            if i + 2 < n && chars[i + 1] == '@' && chars[i + 2] == '@' {
                let mut j = i + 3;
                let mut found = None;
                while j + 2 < n {
                    if chars[j] == '@' && chars[j + 1] == '@' && chars[j + 2] == '@' {
                        found = Some(j);
                        break;
                    }
                    if chars[j] == '\n' {
                        line += 1;
                    }
                    j += 1;
                }
                let Some(j) = found else {
                    return Err(err(at, msg("ccusd.syntax.end", &json!({ "what": msg("ccusd.part.asset", &json!({})) }))));
                };
                let s: String = chars[i + 3..j].iter().collect();
                out.push(Tok { k: Tk::Asset, v: json!(s), line: at, int: false, text: String::new() });
                i = j + 3;
                continue;
            }
            let mut j = i + 1;
            let mut found = None;
            while j < n {
                if chars[j] == '@' {
                    found = Some(j);
                    break;
                }
                if chars[j] == '\n' {
                    break;
                }
                j += 1;
            }
            let Some(j) = found else {
                return Err(err(at, msg("ccusd.syntax.end", &json!({ "what": msg("ccusd.part.asset", &json!({})) }))));
            };
            let s: String = chars[i + 1..j].iter().collect();
            out.push(Tok { k: Tk::Asset, v: json!(s), line: at, int: false, text: String::new() });
            i = j + 1;
            continue;
        }
        if c == '<' {
            let mut j = i + 1;
            while j < n && chars[j] != '>' && chars[j] != '\n' {
                j += 1;
            }
            if j >= n || chars[j] != '>' {
                return Err(err(at, msg("ccusd.syntax.end", &json!({ "what": msg("ccusd.part.path", &json!({})) }))));
            }
            let s: String = chars[i + 1..j].iter().collect();
            out.push(Tok { k: Tk::Path, v: json!(s.trim()), line: at, int: false, text: String::new() });
            i = j + 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' || c == '+' || c == '-' {
            if (c == '-' || c == '+')
                && i + 4 <= n
                && chars[i + 1..i + 4].iter().collect::<String>() == "inf"
                && !chars.get(i + 4).is_some_and(|x| x.is_ascii_alphanumeric() || *x == '_')
            {
                let val = if c == '-' { f64::NEG_INFINITY } else { f64::INFINITY };
                out.push(Tok { k: Tk::Num, v: json!(val), line: at, int: false, text: format!("{c}inf") });
                i += 4;
                continue;
            }
            let start = i;
            let mut j = i;
            if j < n && (chars[j] == '+' || chars[j] == '-') {
                j += 1;
            }
            let mut digits = false;
            while j < n && chars[j].is_ascii_digit() {
                j += 1;
                digits = true;
            }
            if j < n && chars[j] == '.' {
                j += 1;
                while j < n && chars[j].is_ascii_digit() {
                    j += 1;
                    digits = true;
                }
            }
            let mut has_e = false;
            if digits && j < n && (chars[j] == 'e' || chars[j] == 'E') {
                let mut k = j + 1;
                if k < n && (chars[k] == '+' || chars[k] == '-') {
                    k += 1;
                }
                let ds = k;
                while k < n && chars[k].is_ascii_digit() {
                    k += 1;
                }
                if k > ds {
                    j = k;
                    has_e = true;
                }
            }
            if digits && j > start && !(j == start + 1 && (chars[start] == '.' || chars[start] == '+' || chars[start] == '-')) {
                let text: String = chars[start..j].iter().collect();
                let val: f64 = text.parse().unwrap_or(f64::NAN);
                let int = !has_e && !text.contains('.');
                out.push(Tok { k: Tk::Num, v: json!(val), line: at, int, text });
                i = j;
                continue;
            }
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            let mut j = i;
            loop {
                let seg = j;
                if j < n && (chars[j].is_ascii_alphabetic() || chars[j] == '_') {
                    j += 1;
                    while j < n && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                        j += 1;
                    }
                }
                if j > seg && j < n && chars[j] == ':' && chars.get(j + 1).is_some_and(|x| x.is_ascii_alphabetic() || *x == '_') {
                    j += 1;
                    continue;
                }
                break;
            }
            if j > start {
                let s: String = chars[start..j].iter().collect();
                out.push(Tok { k: Tk::Id, v: json!(s), line: at, int: false, text: String::new() });
                i = j;
                continue;
            }
        }
        if PUNCT.contains(c) {
            out.push(Tok { k: Tk::Punct(c), v: Value::Null, line: at, int: false, text: String::new() });
            i += 1;
            continue;
        }
        return Err(err(
            at,
            msg(
                "ccusd.syntax.expected",
                &json!({ "want": msg("ccusd.part.value", &json!({})), "got": serde_json::to_string(&c.to_string()).unwrap_or_default() }),
            ),
        ));
    }
    let _ = (esc_what, error_of);
    out.push(Tok { k: Tk::Eof, v: Value::Null, line, int: false, text: String::new() });
    if out.len() as u64 > limits.table_count {
        return Err(syntax_err(line, msg("ccusd.syntax.depth", &json!({}))));
    }
    Ok(out)
}

fn add_name(layer: &mut Value, spec: &str, field: &str, name: &str) {
    let cur = layer.get("specs").and_then(|s| s.get(spec)).and_then(|s| s.get("fields")).and_then(|f| f.get(field)).cloned();
    let nv = match cur {
        Some(c) => {
            let mut arr = c.get("v").and_then(Value::as_array).cloned().unwrap_or_default();
            if !arr.iter().any(|x| x.as_str() == Some(name)) {
                arr.push(json!(name));
            }
            v("tokens", Value::Array(arr))
        }
        None => v("tokens", json!([name])),
    };
    if let Some(fields) =
        layer.get_mut("specs").and_then(|s| s.get_mut(spec)).and_then(|s| s.get_mut("fields")).and_then(Value::as_object_mut)
    {
        fields.insert(field.to_string(), nv);
    }
}

fn set_field(layer: &mut Value, spec: &str, name: &str, val: Value) {
    if let Some(fields) =
        layer.get_mut("specs").and_then(|s| s.get_mut(spec)).and_then(|s| s.get_mut("fields")).and_then(Value::as_object_mut)
    {
        fields.insert(name.to_string(), val);
    }
}

fn reorder_fields(spec: &mut Value, first: &[&str]) {
    let Some(fields) = spec.get_mut("fields").and_then(Value::as_object_mut) else { return };
    let old = std::mem::take(fields);
    for k in first {
        if let Some(v) = old.get(*k) {
            fields.insert((*k).to_string(), v.clone());
        }
    }
    for (k, v) in old {
        if !first.contains(&k.as_str()) {
            fields.insert(k, v);
        }
    }
}

struct Parser<'a> {
    t: Vec<Tok>,
    i: usize,
    limits: &'a Limits,
    depth: u64,
    layer: Value,
}

type R<T> = Result<T, UsdError>;

impl<'a> Parser<'a> {
    fn cur(&self) -> &Tok {
        &self.t[self.i.min(self.t.len().saturating_sub(1))]
    }
    fn is(&self, k: &Tk) -> bool {
        std::mem::discriminant(&self.cur().k) == std::mem::discriminant(k)
    }
    fn is_p(&self, c: char) -> bool {
        self.cur().is_punct(c)
    }
    fn is_id(&self, s: &str) -> bool {
        self.cur().is_id(s)
    }
    fn peek(&self, d: usize) -> &Tok {
        &self.t[(self.i + d).min(self.t.len().saturating_sub(1))]
    }
    fn next(&mut self) -> Tok {
        let t = self.cur().clone();
        if self.i < self.t.len() {
            self.i += 1;
        }
        t
    }
    fn fail(&self, want: &str) -> UsdError {
        let c = self.cur();
        let got = match &c.k {
            Tk::Eof => msg("ccusd.part.end", &json!({})),
            Tk::Id | Tk::Num => serde_json::to_string(&c.v.as_str().map_or_else(|| c.v.to_string(), str::to_string)).unwrap_or_default(),
            Tk::Str => msg("ccusd.part.string", &json!({})),
            Tk::Path => msg("ccusd.part.path", &json!({})),
            Tk::Asset => msg("ccusd.part.asset", &json!({})),
            Tk::Punct(ch) => serde_json::to_string(&ch.to_string()).unwrap_or_default(),
        };
        syntax_err(c.line, msg("ccusd.syntax.expected", &json!({ "want": want, "got": got })))
    }
    fn expect_p(&mut self, c: char) -> R<()> {
        if !self.is_p(c) {
            return Err(self.fail(&serde_json::to_string(&c.to_string()).unwrap_or_default()));
        }
        self.next();
        Ok(())
    }
    fn expect_id(&mut self) -> R<String> {
        if !self.is(&Tk::Id) {
            return Err(self.fail("\"id\""));
        }
        Ok(self.next().s())
    }
    fn expect_str(&mut self) -> R<String> {
        if !self.is(&Tk::Str) {
            return Err(self.fail("\"str\""));
        }
        Ok(self.next().s())
    }
    fn expect_asset(&mut self) -> R<String> {
        if !self.is(&Tk::Asset) {
            return Err(self.fail("\"asset\""));
        }
        Ok(self.next().s())
    }
    fn expect_path(&mut self) -> R<String> {
        if !self.is(&Tk::Path) {
            return Err(self.fail("\"path\""));
        }
        Ok(self.next().s())
    }
    fn enter(&mut self) -> R<()> {
        self.depth += 1;
        if self.depth > self.limits.depth {
            return Err(syntax_err(self.cur().line, msg("ccusd.syntax.depth", &json!({}))));
        }
        Ok(())
    }
    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
    fn skip_p(&mut self, c: char) -> bool {
        if self.is_p(c) {
            self.i += 1;
            return true;
        }
        false
    }

    fn meta_block(&mut self, at: &str, table: &[(&str, &str, &str)], is_layer: bool) -> R<()> {
        self.expect_p('(')?;
        self.enter()?;
        while !self.is_p(')') {
            if self.skip_p(';') {
                continue;
            }
            if self.is(&Tk::Str) {
                let s = self.next().s();
                set_field(&mut self.layer, at, "comment", v("string", json!(s)));
                continue;
            }
            let mut prefix: Option<String> = None;
            if self.is(&Tk::Id) && listop_field(self.cur().v.as_str().unwrap_or("")).is_some() && matches!(self.peek(1).k, Tk::Id) {
                prefix = Some(self.next().s());
            }
            let key = self.expect_id()?;
            self.expect_p('=')?;
            let known = table.iter().find(|(k, _, _)| *k == key).map(|(_, f, kind)| (*f, *kind));
            if key == "subLayers" && is_layer {
                self.sub_layers(at)?;
                continue;
            }
            if let Some((field, kind)) = known {
                if let Some(item) = kind.strip_prefix("listop:") {
                    let full = format!("listop:{item}");
                    self.list_op_into(at, field, &full, prefix.as_deref())?;
                    continue;
                }
                if kind == "variantSelection" {
                    let vs = self.variant_selection()?;
                    set_field(&mut self.layer, at, field, v(kind, vs));
                    continue;
                }
                if kind == "permission" {
                    let p = self.expect_id()?;
                    let val = if p == "private" { "private" } else { "public" };
                    set_field(&mut self.layer, at, field, v(kind, json!(val)));
                    continue;
                }
                let val = self.value(kind)?;
                set_field(&mut self.layer, at, field, val);
                continue;
            }
            if prefix.is_some() {
                self.list_op_into(at, &key, "listop:token", prefix.as_deref())?;
                continue;
            }
            let val = self.untyped()?;
            set_field(&mut self.layer, at, &key, val);
        }
        self.leave();
        self.next();
        Ok(())
    }

    fn sub_layers(&mut self, at: &str) -> R<()> {
        let mut list: Vec<Value> = Vec::new();
        let mut offs: Vec<Value> = Vec::new();
        self.expect_p('[')?;
        while !self.is_p(']') {
            if self.skip_p(',') {
                continue;
            }
            list.push(json!(self.expect_asset()?));
            if self.is_p('(') {
                offs.push(self.layer_offset(None)?);
            } else {
                offs.push(json!({ "offset": 0, "scale": 1 }));
            }
        }
        self.next();
        set_field(&mut self.layer, at, "subLayers", v("strings", Value::Array(list)));
        set_field(&mut self.layer, at, "subLayerOffsets", v("layerOffsets", Value::Array(offs)));
        Ok(())
    }

    fn layer_offset(&mut self, mut item: Option<&mut Map<String, Value>>) -> R<Value> {
        let mut offset = 0.0f64;
        let mut scale = 1.0f64;
        self.expect_p('(')?;
        while !self.is_p(')') {
            if self.skip_p(';') || self.skip_p(',') {
                continue;
            }
            let k = self.expect_id()?;
            self.expect_p('=')?;
            if k == "offset" {
                offset = self.number()?;
            } else if k == "scale" {
                scale = self.number()?;
            } else if k == "customData" && item.is_some() {
                let d = self.dictionary()?;
                if let Some(it) = item.as_deref_mut() {
                    it.insert("customData".into(), Value::Object(d));
                }
            } else {
                let _ = self.untyped()?;
            }
        }
        self.next();
        Ok(json!({ "offset": offset, "scale": scale }))
    }

    fn variant_selection(&mut self) -> R<Value> {
        let mut m = Map::new();
        self.expect_p('{')?;
        while !self.is_p('}') {
            if self.skip_p(';') {
                continue;
            }
            if !self.is_id("string") {
                return Err(self.fail("\"string\""));
            }
            self.next();
            let k = if self.is(&Tk::Str) { self.next().s() } else { self.expect_id()? };
            self.expect_p('=')?;
            let val = self.expect_str()?;
            m.insert(k, json!(val));
        }
        self.next();
        Ok(Value::Object(m))
    }

    fn list_op_into(&mut self, at: &str, field: &str, kind: &str, prefix: Option<&str>) -> R<()> {
        let item = kind.strip_prefix("listop:").unwrap_or("");
        let items: Vec<Value>;
        if self.is_id("None") {
            self.next();
            items = Vec::new();
        } else if self.is_p('[') {
            self.next();
            let mut list = Vec::new();
            while !self.is_p(']') {
                if self.skip_p(',') {
                    continue;
                }
                list.push(self.list_item(item)?);
            }
            self.next();
            items = list;
        } else {
            items = vec![self.list_item(item)?];
        }
        let cur = self.layer.get("specs").and_then(|s| s.get(at)).and_then(|s| s.get("fields")).and_then(|f| f.get(field)).cloned();
        let mut op: Map<String, Value> = match cur {
            Some(c) if c.get("t").and_then(Value::as_str) == Some(kind) => {
                c.get("v").and_then(Value::as_object).cloned().unwrap_or_default()
            }
            _ => {
                let mut o = Map::new();
                o.insert("explicit".into(), json!(false));
                o
            }
        };
        match prefix {
            None => {
                op.clear();
                op.insert("explicit".into(), json!(true));
                op.insert("explicitItems".into(), Value::Array(items));
            }
            Some(p) => {
                op.insert("explicit".into(), json!(false));
                op.remove("explicitItems");
                if let Some(f) = listop_field(p) {
                    op.insert(f.to_string(), Value::Array(items));
                }
            }
        }
        set_field(&mut self.layer, at, field, v(kind, Value::Object(op)));
        Ok(())
    }

    fn list_item(&mut self, item: &str) -> R<Value> {
        match item {
            "path" => Ok(json!(self.expect_path()?)),
            "token" | "string" => Ok(json!(self.expect_str()?)),
            "reference" | "payload" => {
                let mut x = Map::new();
                x.insert("asset".into(), json!(""));
                x.insert("prim".into(), json!(""));
                if self.is(&Tk::Asset) {
                    x.insert("asset".into(), json!(self.next().s()));
                }
                if self.is(&Tk::Path) {
                    x.insert("prim".into(), json!(self.next().s()));
                }
                if item == "reference" {
                    x.insert("customData".into(), json!({}));
                }
                let off = if self.is_p('(') { self.layer_offset(Some(&mut x))? } else { json!({ "offset": 0, "scale": 1 }) };
                x.insert("offset".into(), off);
                Ok(Value::Object(x))
            }
            "int" | "uint" | "int64" | "uint64" => {
                let x = self.number()?;
                Ok(json!(x))
            }
            _ => {
                let u = self.untyped()?;
                Ok(u.get("v").cloned().unwrap_or(Value::Null))
            }
        }
    }

    fn prim(&mut self, parent: &str) -> R<()> {
        let spec = self.cur().clone();
        if !matches!(spec.k, Tk::Id) || !matches!(spec.v.as_str(), Some("def" | "over" | "class")) {
            return Err(self.fail(&msg("ccusd.part.specifier", &json!({}))));
        }
        self.next();
        let mut type_name = String::new();
        if self.is(&Tk::Id) {
            type_name = self.next().s();
            while self.is_p('.') {
                self.next();
                type_name.push('.');
                type_name.push_str(&self.expect_id()?);
            }
        }
        let name = self.expect_str()?;
        if !crate::usd_sdf::is_identifier(&name) {
            let line = self.t.get(self.i.saturating_sub(1)).map_or(1, |t| t.line);
            return Err(syntax_err(
                line,
                msg(
                    "ccusd.syntax.expected",
                    &json!({ "want": msg("ccusd.part.prim_name", &json!({})), "got": serde_json::to_string(&name).unwrap_or_default() }),
                ),
            ));
        }
        let p = P::child(parent, &name);
        if self.layer.get("specs").and_then(|s| s.get(&p)).is_some() {
            let line = self.t.get(self.i.saturating_sub(1)).map_or(1, |t| t.line);
            return Err(syntax_err(
                line,
                msg("ccusd.syntax.expected", &json!({ "want": msg("ccusd.part.new_prim", &json!({})), "got": p })),
            ));
        }
        let nspecs = self.layer.get("specs").and_then(Value::as_object).map_or(0, Map::len) as u64;
        if nspecs > self.limits.specs {
            return Err(error_of("too_big", msg("ccusd.too_big", &json!({ "what": format!("{nspecs} specs") }))));
        }
        let mut f = Map::new();
        f.insert("specifier".into(), v("specifier", spec.v.clone()));
        if !type_name.is_empty() {
            f.insert("typeName".into(), v("token", json!(type_name)));
        }
        if let Some(specs) = self.layer.get_mut("specs").and_then(Value::as_object_mut) {
            specs.insert(p.clone(), json!({ "type": "prim", "fields": Value::Object(f) }));
        }
        add_name(&mut self.layer, parent, "primChildren", &name);
        if self.is_p('(') {
            self.meta_block(&p, PRIM_META, false)?;
        }
        self.body(&p)?;
        Ok(())
    }

    fn body(&mut self, p: &str) -> R<()> {
        self.expect_p('{')?;
        self.enter()?;
        while !self.is_p('}') {
            if self.skip_p(';') {
                continue;
            }
            let c = self.cur().clone();
            if matches!(c.k, Tk::Id)
                && matches!(c.v.as_str(), Some("def" | "over" | "class"))
                && (matches!(self.peek(1).k, Tk::Str)
                    || (matches!(self.peek(1).k, Tk::Id)
                        && !self.peek(2).is_punct('=')
                        && !self.peek(2).is_punct('.')
                        && !self.peek(2).is_punct('[')))
            {
                self.prim(p)?;
                continue;
            }
            if c.is_id("variantSet") && matches!(self.peek(1).k, Tk::Str) {
                self.variant_set(p)?;
                continue;
            }
            if c.is_id("reorder")
                && matches!(self.peek(1).k, Tk::Id)
                && matches!(self.peek(1).v.as_str(), Some("nameChildren" | "properties"))
            {
                self.next();
                let which = self.next().s();
                self.expect_p('=')?;
                let uv = self.untyped()?;
                let vals: Vec<Value> = uv.get("v").and_then(Value::as_array).cloned().unwrap_or_default();
                let field = if which == "nameChildren" { "primOrder" } else { "propertyOrder" };
                set_field(&mut self.layer, p, field, v("tokens", Value::Array(vals)));
                continue;
            }
            self.property(p)?;
        }
        self.leave();
        self.next();
        Ok(())
    }

    fn variant_set(&mut self, p: &str) -> R<()> {
        self.next();
        let set_name = self.expect_str()?;
        self.expect_p('=')?;
        self.expect_p('{')?;
        let sp = format!("{p}{{{set_name}=}}");
        let mut names: Vec<Value> = Vec::new();
        if let Some(specs) = self.layer.get_mut("specs").and_then(Value::as_object_mut) {
            specs.insert(sp.clone(), json!({ "type": "variantSet", "fields": { "variantChildren": v("tokens", json!([])) } }));
        }
        add_name(&mut self.layer, p, "variantSetChildren", &set_name);
        while !self.is_p('}') {
            if self.skip_p(';') || self.skip_p(',') {
                continue;
            }
            let vn = self.expect_str()?;
            names.push(json!(vn));
            if let Some(specs) = self.layer.get_mut("specs").and_then(Value::as_object_mut) {
                if let Some(fs) = specs.get_mut(&sp).and_then(|s| s.get_mut("fields")).and_then(Value::as_object_mut) {
                    fs.insert("variantChildren".into(), v("tokens", Value::Array(names.clone())));
                }
            }
            let vp = format!("{p}{{{set_name}={vn}}}");
            if let Some(specs) = self.layer.get_mut("specs").and_then(Value::as_object_mut) {
                specs.insert(vp.clone(), json!({ "type": "variant", "fields": {} }));
            }
            if self.is_p('(') {
                self.meta_block(&vp, PRIM_META, false)?;
            }
            self.body(&vp)?;
        }
        self.next();
        Ok(())
    }

    fn prop_spec(&mut self, prim: &str, pp: &str, ty: &str) -> R<()> {
        let has = self.layer.get("specs").and_then(|s| s.get(pp)).is_some();
        if !has {
            if let Some(specs) = self.layer.get_mut("specs").and_then(Value::as_object_mut) {
                specs.insert(pp.to_string(), json!({ "type": ty, "fields": {} }));
            }
            add_name(&mut self.layer, prim, "properties", &P::name(pp));
        }
        Ok(())
    }

    fn property(&mut self, prim: &str) -> R<()> {
        let mut prefix: Option<String> = None;
        if self.is(&Tk::Id) && listop_field(self.cur().v.as_str().unwrap_or("")).is_some() && matches!(self.peek(1).k, Tk::Id) {
            prefix = Some(self.next().s());
        }
        let mut custom = false;
        let mut variability: Option<&'static str> = None;
        loop {
            if self.is_id("custom") {
                self.next();
                custom = true;
                continue;
            }
            if self.is_id("uniform") || self.is_id("config") {
                self.next();
                variability = Some("uniform");
                continue;
            }
            if self.is_id("varying") {
                self.next();
                variability = Some("varying");
                continue;
            }
            break;
        }
        if self.is_id("rel") {
            self.next();
            return self.relationship(prim, prefix.as_deref(), custom, variability);
        }
        let mut type_name = self.expect_id()?;
        if self.is_p('[') && self.peek(1).is_punct(']') {
            self.i += 2;
            type_name.push_str("[]");
        }
        let Some(info) = type_info(&type_name) else {
            let line = self.t.get(self.i.saturating_sub(1)).map_or(1, |t| t.line);
            return Err(syntax_err(line, msg("ccusd.syntax.type", &json!({ "type": type_name }))));
        };
        let name = self.expect_id()?;
        let mut suffix: Option<String> = None;
        if self.is_p('.') {
            self.next();
            suffix = Some(self.expect_id()?);
        }
        let pp = P::prop(prim, &name);
        self.prop_spec(prim, &pp, "attribute")?;
        {
            let Some(spec) = self.layer.get_mut("specs").and_then(|s| s.get_mut(&pp)) else {
                return Err(syntax_err(self.cur().line, msg("ccusd.syntax.depth", &json!({}))));
            };
            let Some(fields) = spec.get_mut("fields").and_then(Value::as_object_mut) else {
                return Err(syntax_err(self.cur().line, msg("ccusd.syntax.depth", &json!({}))));
            };
            if !fields.contains_key("custom") {
                fields.insert("custom".into(), v("bool", json!(custom)));
            } else if custom {
                fields.insert("custom".into(), v("bool", json!(true)));
            }
            if !fields.contains_key("typeName") {
                fields.insert("typeName".into(), v("token", json!(type_name)));
            }
            let vary = variability
                .map(str::to_string)
                .or_else(|| fields.get("variability").and_then(|x| x.get("v")).and_then(Value::as_str).map(str::to_string))
                .unwrap_or_else(|| "varying".to_string());
            if !fields.contains_key("variability") || variability.is_some() {
                fields.insert("variability".into(), v("variability", json!(vary)));
            }
        }
        if let Some(spec) = self.layer.get_mut("specs").and_then(|s| s.get_mut(&pp)) {
            reorder_fields(spec, &["custom", "typeName", "variability"]);
        }
        if suffix.as_deref() == Some("connect") {
            self.expect_p('=')?;
            self.list_op_into(&pp, "connectionPaths", "listop:path", prefix.as_deref())?;
        } else if suffix.as_deref() == Some("timeSamples") {
            self.expect_p('=')?;
            let ts = self.time_samples(&info)?;
            set_field(&mut self.layer, &pp, "timeSamples", v("timeSamples", ts));
        } else if let Some(s) = &suffix {
            return Err(syntax_err(self.cur().line, msg("ccusd.unsupported", &json!({ "what": format!(".{s}") }))));
        } else if self.skip_p('=') {
            if self.is_id("None") {
                self.next();
                set_field(&mut self.layer, &pp, "default", v("block", Value::Null));
            } else {
                let tv = self.typed_value(&info)?;
                set_field(&mut self.layer, &pp, "default", tv);
            }
        }
        if self.is_p('(') {
            self.meta_block(&pp, PROP_META, false)?;
        }
        Ok(())
    }

    fn relationship(&mut self, prim: &str, prefix: Option<&str>, custom: bool, variability: Option<&str>) -> R<()> {
        let name = self.expect_id()?;
        if self.is_p('.') {
            self.next();
            let _ = self.expect_id()?;
        }
        let pp = P::prop(prim, &name);
        self.prop_spec(prim, &pp, "relationship")?;
        {
            let Some(spec) = self.layer.get_mut("specs").and_then(|s| s.get_mut(&pp)) else {
                return Err(syntax_err(self.cur().line, msg("ccusd.syntax.depth", &json!({}))));
            };
            let Some(fields) = spec.get_mut("fields").and_then(Value::as_object_mut) else {
                return Err(syntax_err(self.cur().line, msg("ccusd.syntax.depth", &json!({}))));
            };
            if custom {
                fields.insert("custom".into(), v("bool", json!(true)));
            }
            let vary = variability.unwrap_or("uniform").to_string();
            if !fields.contains_key("variability") || variability.is_some() {
                fields.insert("variability".into(), v("variability", json!(vary)));
            }
        }
        if self.skip_p('=') {
            self.list_op_into(&pp, "targetPaths", "listop:path", prefix)?;
        }
        if self.is_p('(') {
            self.meta_block(&pp, PROP_META, false)?;
        }
        Ok(())
    }

    fn time_samples(&mut self, info: &Value) -> R<Value> {
        self.expect_p('{')?;
        let mut rows: Vec<(f64, Value)> = Vec::new();
        while !self.is_p('}') {
            if self.skip_p(',') {
                continue;
            }
            let t = self.number()?;
            self.expect_p(':')?;
            let val = if self.is_id("None") {
                self.next();
                Value::Null
            } else {
                self.typed_value(info)?
            };
            rows.push((t, val));
        }
        self.next();
        rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        Ok(Value::Array(
            rows.into_iter().map(|(t, val)| json!([serde_json::Number::from_f64(t).map_or(Value::Null, Value::Number), val])).collect(),
        ))
    }

    fn number(&mut self) -> R<f64> {
        let c = self.cur().clone();
        if matches!(c.k, Tk::Num) {
            self.i += 1;
            return Ok(c.v.as_f64().unwrap_or(f64::NAN));
        }
        if matches!(c.k, Tk::Id) && matches!(c.v.as_str(), Some("inf" | "nan")) {
            self.i += 1;
            return Ok(if c.v.as_str() == Some("inf") { f64::INFINITY } else { f64::NAN });
        }
        Err(self.fail(&msg("ccusd.part.number", &json!({}))))
    }

    fn value(&mut self, kind: &str) -> R<Value> {
        if kind == "dictionary" {
            let d = self.dictionary()?;
            return Ok(v("dictionary", Value::Object(d)));
        }
        let Some(info) = type_info(kind) else { return Err(self.fail(kind)) };
        self.typed_value(&info)
    }

    fn typed_value(&mut self, info: &Value) -> R<Value> {
        let base = info.get("base").and_then(Value::as_str).unwrap_or("").to_string();
        let array = info.get("array").and_then(Value::as_bool).unwrap_or(false);
        let def = info.get("def").cloned().unwrap_or(Value::Null);
        if base == "opaque" {
            return Err(self.fail(&msg("ccusd.part.no_value", &json!({}))));
        }
        if !array {
            let s = self.scalar_or_tuple(&base, &def)?;
            return Ok(v(&base, s));
        }
        self.enter()?;
        self.expect_p('[')?;
        let mut items: Vec<Value> = Vec::new();
        while !self.is_p(']') {
            if self.skip_p(',') {
                continue;
            }
            let x = self.scalar_or_tuple(&base, &def)?;
            let n = def.get("n").and_then(Value::as_f64).unwrap_or(1.0);
            if n == 1.0 {
                items.push(x);
            } else if let Value::Array(a) = x {
                items.extend(a);
            }
            if items.len() as u64 > self.limits.array_count {
                return Err(error_of("too_big", msg("ccusd.too_big", &json!({ "what": format!("{} values", items.len()) }))));
            }
        }
        self.next();
        self.leave();
        Ok(v(&format!("{base}[]"), Value::Array(items)))
    }

    fn scalar_or_tuple(&mut self, _base: &str, def: &Value) -> R<Value> {
        if let Some(mat) = def.get("mat").and_then(Value::as_f64) {
            let m = mat as usize;
            self.expect_p('(')?;
            let mut out: Vec<Value> = Vec::new();
            for r in 0..m {
                if r > 0 {
                    self.expect_p(',')?;
                }
                self.expect_p('(')?;
                for c in 0..m {
                    if c > 0 {
                        self.expect_p(',')?;
                    }
                    out.push(json!(self.number()?));
                }
                self.skip_p(',');
                self.expect_p(')')?;
            }
            self.skip_p(',');
            self.expect_p(')')?;
            return Ok(Value::Array(out));
        }
        let n = def.get("n").and_then(Value::as_f64).unwrap_or(1.0);
        let k = def.get("k").and_then(Value::as_str).unwrap_or("f64");
        if n > 1.0 {
            self.expect_p('(')?;
            let mut out: Vec<Value> = Vec::new();
            for i in 0..(n as usize) {
                if i > 0 {
                    self.expect_p(',')?;
                }
                out.push(self.component(k)?);
            }
            self.skip_p(',');
            self.expect_p(')')?;
            return Ok(Value::Array(out));
        }
        self.component(k)
    }

    fn component(&mut self, k: &str) -> R<Value> {
        let c = self.cur().clone();
        match k {
            "bool" => {
                if matches!(c.k, Tk::Id) && matches!(c.v.as_str(), Some("true" | "false")) {
                    self.i += 1;
                    return Ok(json!(c.v.as_str() == Some("true")));
                }
                if matches!(c.k, Tk::Num) {
                    self.i += 1;
                    return Ok(json!(c.v.as_f64().unwrap_or(0.0) != 0.0));
                }
                Err(self.fail(&msg("ccusd.part.bool", &json!({}))))
            }
            "str" | "tok" | "pathexpr" => Ok(json!(self.expect_str()?)),
            "asset" => Ok(json!(self.expect_asset()?)),
            "i32" | "u32" | "u8" | "i64" | "u64" => {
                let x = self.number()?;
                if !x.is_finite() || x.fract() != 0.0 {
                    return Err(syntax_err(c.line, msg("ccusd.syntax.value", &json!({ "type": k }))));
                }
                Ok(json!(x))
            }
            "f16" => {
                let x = self.number()?;
                Ok(json!(half_to_float(float_to_half(x))))
            }
            "f32" => {
                let x = self.number()?;
                Ok(json!(f64::from(x as f32)))
            }
            _ => Ok(json!(self.number()?)),
        }
    }

    fn dictionary(&mut self) -> R<Map<String, Value>> {
        self.expect_p('{')?;
        self.enter()?;
        let mut m = Map::new();
        while !self.is_p('}') {
            if self.skip_p(';') || self.skip_p(',') {
                continue;
            }
            let mut type_name = self.expect_id()?;
            if self.is_p('[') && self.peek(1).is_punct(']') {
                self.i += 2;
                type_name.push_str("[]");
            }
            let key = if self.is(&Tk::Str) { self.next().s() } else { self.expect_id()? };
            self.expect_p('=')?;
            if type_name == "dictionary" {
                let d = self.dictionary()?;
                m.insert(key, v("dictionary", Value::Object(d)));
            } else {
                let Some(info) = type_info(&type_name) else {
                    return Err(syntax_err(self.cur().line, msg("ccusd.syntax.type", &json!({ "type": type_name }))));
                };
                let tv = self.typed_value(&info)?;
                m.insert(key, tv);
            }
        }
        self.leave();
        self.next();
        Ok(m)
    }

    fn untyped(&mut self) -> R<Value> {
        let c = self.cur().clone();
        match c.k {
            Tk::Str => {
                self.i += 1;
                Ok(v("string", c.v))
            }
            Tk::Num => {
                self.i += 1;
                Ok(v(if c.int { "int" } else { "double" }, c.v))
            }
            Tk::Asset => {
                self.i += 1;
                Ok(v("asset", c.v))
            }
            Tk::Path => {
                self.i += 1;
                Ok(v("path", c.v))
            }
            Tk::Id => {
                self.i += 1;
                match c.v.as_str() {
                    Some("true" | "false") => Ok(v("bool", json!(c.v.as_str() == Some("true")))),
                    Some("None") => Ok(v("block", Value::Null)),
                    _ => Ok(v("token", c.v)),
                }
            }
            Tk::Punct('{') => {
                let d = self.dictionary()?;
                Ok(v("dictionary", Value::Object(d)))
            }
            Tk::Punct('[') => {
                self.enter()?;
                self.next();
                let mut items: Vec<Value> = Vec::new();
                while !self.is_p(']') {
                    if self.skip_p(',') {
                        continue;
                    }
                    items.push(self.untyped()?);
                }
                self.next();
                self.leave();
                let t = items.first().and_then(|x| x.get("t")).and_then(Value::as_str).unwrap_or("");
                let vals: Vec<Value> = items.iter().map(|x| x.get("v").cloned().unwrap_or(Value::Null)).collect();
                match t {
                    "string" | "token" => Ok(v("tokens", Value::Array(vals))),
                    "path" => Ok(v("paths", Value::Array(vals))),
                    "double" | "int" => Ok(v("doubles", Value::Array(vals))),
                    _ => Ok(v(
                        "strings",
                        Value::Array(
                            vals.iter().map(|x| json!(if let Some(s) = x.as_str() { s.to_string() } else { x.to_string() })).collect(),
                        ),
                    )),
                }
            }
            Tk::Punct('(') => {
                self.next();
                let mut items: Vec<Value> = Vec::new();
                while !self.is_p(')') {
                    if self.skip_p(',') {
                        continue;
                    }
                    items.push(json!(self.number()?));
                }
                self.next();
                let ln = items.len();
                Ok(v(&format!("double{ln}"), Value::Array(items)))
            }
            _ => Err(self.fail(&msg("ccusd.part.value", &json!({})))),
        }
    }
}

/// `readUsda(bytes, opts)` → a Layer (`format: 'usda'`).
pub fn read_usda(bytes: &[u8], opts: Option<&Value>) -> Result<Value, UsdError> {
    let limits = limits_of(opts);
    let total = bytes.len() as u64;
    if total > limits.text_bytes {
        return Err(error_of(
            "too_big",
            msg("ccusd.too_big", &json!({ "what": format!("{} MB", (total as f64 / 1048576.0).round() as i64) })),
        ));
    }
    let text = String::from_utf8_lossy(bytes).into_owned();
    let head = text.chars().take(16).collect::<String>();
    let hb = head.as_bytes();
    let ok_header = hb.starts_with(b"#usda")
        && hb.len() > 6
        && (hb[5] == b' ' || hb[5] == b'\t' || hb[5] == b'\n' || hb[5] == b'\r')
        && hb.get(6) == Some(&b'1')
        && hb.get(7) == Some(&b'.')
        && hb.get(8).is_some_and(u8::is_ascii_digit);
    if !ok_header {
        return if head.starts_with("#usda") {
            Err(syntax_err(1, msg("ccusd.syntax.header", &json!({}))))
        } else {
            Err(UsdError { code: "not_usd".to_string(), message: msg("ccusd.not_usd", &json!({})) })
        };
    }
    let body_start = text.find('\n').map_or(text.len(), |i| i + 1);
    let body = text.get(body_start..).unwrap_or("");
    let toks = tokenize(body, &limits)?;
    let mut toks: Vec<Tok> = toks
        .into_iter()
        .map(|mut t| {
            t.line += 1;
            t
        })
        .collect();
    let _ = unsupported;
    let layer = crate::usd_sdf::new_layer();
    let mut p = Parser { t: std::mem::take(&mut toks), i: 0, limits: &limits, depth: 0, layer };
    p.layer.as_object_mut().map(|o| o.insert("format".into(), json!("usda")));
    if p.is_p('(') {
        p.meta_block("/", LAYER_META, true)?;
    }
    while !matches!(p.cur().k, Tk::Eof) {
        p.prim("/")?;
    }
    Ok(p.layer)
}
