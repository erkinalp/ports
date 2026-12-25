//! standards.js (CadCraft 0.16.0, MW.240): a drawing checked against a standards file (`.ccstandards`).
//!
//! Ported: the file ([`clean_standards`], [`parse_standards`], [`write_standards`], [`merge_standards`], [`clean_routines`]),
//! the standard taken from a drawing ([`standards_from_doc`]), the block print ([`block_hash`]), the check ([`check`], every
//! routine but `audit`), the fixes that stand on the document ([`fix`], [`fix_all`]) and the drawing's record
//! ([`record`], [`attach`], [`detach`], [`ignore`], [`restore`], with `standards-file.js` `cleanRecord`).
//!
//! Not ported, and why:
//! - the `audit` routine (`auditDoc` of audit.js is not in the tree): it finds nothing here;
//! - the fixes `linetype-missing` and `linetype-diff`, and the part of `layer-diff` / `layer-extra` that would add the
//!   standard's linetype to the drawing: `Doc` has no undoable linetype table edit (`setStyle('linetypes', ...)`); a fix that
//!   would need it answers [`FixError::NeedsLinetypeEdit`] before it changes anything;
//! - the fixes `textstyle-diff` and `dimstyle-diff` (they stand on `modifyStyle` of textstyles.js / dimstyles.js, which also
//!   restyle the objects that use the style): [`FixError::NotPorted`];
//! - the review block of the record (`cleanReview`, review-file.js);
//! - the current dimension style's name (`doc.current.dimstyle`): `Current` has none, so Standard is taken as current.
//! - `layer-extra` does not move objects of a block's `constr` list (`Block` has none).

use std::collections::{HashMap, HashSet};

use cc_cad::Obj;
use cc_cad::doc::{Block, Doc, DocError, Layer, MODEL, SpaceId};
use cc_cad::entity::{Color, Entity, Geo, num};
use cc_cad::js;
use serde_json::{Map, Value, json};

pub const FORMAT: &str = "cadcraft-standards";
pub const VERSION: i64 = 1;
pub const EXTENSION: &str = "ccstandards";
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
/// The checks, in their first order.
pub const ROUTINES: [&str; 10] =
    ["layers-extra", "layers-diff", "styles", "linetypes", "overrides", "text-heights", "blocks", "units", "unused-blocks", "audit"];
pub const LABEL: &str = "CHECKSTANDARDS";
const STANDARD: &str = "Standard";

fn low(s: &str) -> String {
    s.to_lowercase()
}
fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}
fn is_obj(v: Option<&Value>) -> Option<&Obj> {
    v.and_then(Value::as_object)
}
/// `String(v ?? '')`.
fn s_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js::to_js_string(x),
    }
}
fn bidi_or_ctrl(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
fn clean_chars(s: &str) -> String {
    s.chars().map(|c| if bidi_or_ctrl(c) { ' ' } else { c }).collect()
}
/// `text(v, n)`: control and bidi characters to spaces, trimmed, cut to n UTF-16 units.
fn text(v: Option<&Value>, n: usize) -> String {
    js::slice16(js::trim(&clean_chars(&s_of(v))), n)
}
/// `Number.isFinite(v)` for a value that is a number.
fn fin(v: Option<&Value>) -> Option<f64> {
    js::finite(v)
}
fn is_integer(v: Option<&Value>) -> Option<f64> {
    fin(v).filter(|x| x.fract() == 0.0)
}
/// `same(a, b)`: numbers to 1e-9 relative, else strict equality.
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(Value::Number(x)), Some(Value::Number(y))) => match (x.as_f64(), y.as_f64()) {
            (Some(p), Some(q)) => same_num(p, q),
            _ => false,
        },
        (x, y) => x == y,
    }
}
fn same_num(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * js::max(1.0, js::max(a.abs(), b.abs()))
}
/// Names that come from a linked drawing ("file|name") are the linked file's business.
fn from_link(name: &str) -> bool {
    name.contains('|')
}
fn kept_layer(name: &str) -> bool {
    name == "0" || low(name) == "defpoints"
}
/// Blocks a person made: not anonymous, arrowheads, the app's own records or linked drawings.
pub fn user_block(b: &Block) -> bool {
    !b.name.starts_with(['*', '_'])
        && !low(&b.name).starts_with("cadcraft_")
        && !b.xref.as_ref().is_some_and(|x| js::truthy(Some(x)))
        && !from_link(&b.name)
}

// ---------------------------------------------------------------- block definitions

const SKIP: [&str; 7] = ["id", "handle", "key", "ccSrc", "xd", "xdata", "raw"];
fn canon(v: &Value) -> Value {
    match v {
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(0.0);
            let r = if x.is_finite() { js::to_exponential(x, 9).parse::<f64>().unwrap_or(0.0) } else { 0.0 };
            // `|| 0`: -0 and NaN become 0
            Value::from(if r == 0.0 { 0.0 } else { r })
        }
        Value::Array(a) => Value::Array(a.iter().map(canon).collect()),
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            let mut out = Map::new();
            for k in keys {
                let Some(x) = m.get(k) else { continue };
                if SKIP.contains(&k.as_str()) || matches!(x, Value::Null | Value::Bool(false)) || x.as_str() == Some("") {
                    continue;
                }
                out.insert(k.clone(), canon(x));
            }
            Value::Object(out)
        }
        o => o.clone(),
    }
}
/// `JSON.stringify(v, null, indent)` (numbers as JS writes them). `indent` None = compact.
fn stringify(v: &Value, indent: Option<&str>) -> String {
    let mut out = String::new();
    write_json(v, indent, 0, &mut out);
    out
}
fn write_json(v: &Value, indent: Option<&str>, level: usize, out: &mut String) {
    let nl = |out: &mut String, l: usize| {
        if let Some(i) = indent {
            out.push('\n');
            for _ in 0..l {
                out.push_str(i);
            }
        }
    };
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => js::push_num(out, n.as_f64().unwrap_or(0.0)),
        Value::String(s) => out.push_str(&serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())),
        Value::Array(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                nl(out, level + 1);
                write_json(x, indent, level + 1, out);
            }
            nl(out, level);
            out.push(']');
        }
        Value::Object(m) => {
            if m.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                nl(out, level + 1);
                out.push_str(&serde_json::to_string(k).unwrap_or_else(|_| "\"\"".into()));
                out.push(':');
                if indent.is_some() {
                    out.push(' ');
                }
                write_json(x, indent, level + 1, out);
            }
            nl(out, level);
            out.push('}');
        }
    }
}
fn fnv(s: &str, seed: u32) -> String {
    let mut h = seed;
    for c in s.encode_utf16() {
        h ^= u32::from(c);
        h = h.wrapping_mul(16_777_619);
    }
    format!("{h:08x}")
}
/// A print of what a block draws: its base point, objects and attribute definitions (numbers to 10 digits; order counts).
pub fn block_hash(b: &Block) -> String {
    let attdefs = Value::Array(b.attdefs.clone().unwrap_or_default());
    let v = json!({ "base": { "x": num(b.base.x), "y": num(b.base.y) }, "entities": b.entities.iter().map(Entity::to_value).collect::<Vec<_>>(), "attdefs": attdefs });
    let s = stringify(&canon(&v), None);
    // `0x01000193 ^ s.length`, as an unsigned 32-bit number
    let len = u32::try_from(len16(&s)).unwrap_or(u32::MAX);
    format!("{}{}", fnv(&s, 2_166_136_261), fnv(&s, 0x0100_0193 ^ len))
}

// ---------------------------------------------------------------- the file

#[derive(Clone, Debug, PartialEq)]
pub struct Routine {
    pub id: String,
    pub on: bool,
}
pub fn clean_routines(v: Option<&Value>) -> Vec<Routine> {
    let mut out: Vec<Routine> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for r in v.and_then(Value::as_array).into_iter().flatten().take(64) {
        let id = s_of(r.get("id"));
        if ROUTINES.contains(&id.as_str()) && seen.insert(id.clone()) {
            out.push(Routine { id, on: r.get("on") != Some(&Value::Bool(false)) });
        }
    }
    for id in ROUTINES {
        if !seen.contains(id) {
            out.push(Routine { id: id.to_string(), on: true });
        }
    }
    out
}
fn routines_value(r: &[Routine]) -> Value {
    Value::Array(r.iter().map(|x| json!({ "id": x.id, "on": x.on })).collect())
}

#[derive(Clone, Debug, PartialEq)]
pub struct StdLayer {
    pub name: String,
    pub color: Value,
    pub linetype: String,
    pub lineweight: f64,
    pub plot: bool,
    pub description: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct StdText {
    pub name: String,
    pub font: String,
    pub h: f64,
    pub wf: f64,
    pub obl: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct StdDim {
    pub name: String,
    pub values: Obj,
}
#[derive(Clone, Debug, PartialEq)]
pub struct StdLinetype {
    pub name: String,
    pub description: String,
    pub pattern: Vec<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct StdBlock {
    pub name: String,
    pub hash: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules {
    pub color_by_layer: bool,
    pub linetype_by_layer: bool,
    pub lineweight_by_layer: bool,
    pub text_heights: Vec<f64>,
}
/// A well-formed standards object.
#[derive(Clone, Debug, PartialEq)]
pub struct Standards {
    pub name: String,
    pub insunits: String,
    pub lunits: i64,
    pub layers: Vec<StdLayer>,
    pub text_styles: Vec<StdText>,
    pub dim_styles: Vec<StdDim>,
    pub linetypes: Vec<StdLinetype>,
    pub blocks: Vec<StdBlock>,
    pub rules: Rules,
    pub routines: Vec<Routine>,
}
impl Standards {
    pub fn to_value(&self) -> Value {
        json!({
            "format": FORMAT, "version": VERSION, "name": self.name,
            "units": { "insunits": self.insunits, "lunits": self.lunits },
            "layers": self.layers.iter().map(|l| json!({ "name": l.name, "color": l.color, "linetype": l.linetype, "lineweight": num(l.lineweight), "plot": l.plot, "description": l.description })).collect::<Vec<_>>(),
            "textStyles": self.text_styles.iter().map(|s| json!({ "name": s.name, "font": s.font, "h": num(s.h), "wf": num(s.wf), "obl": num(s.obl) })).collect::<Vec<_>>(),
            "dimStyles": self.dim_styles.iter().map(|s| json!({ "name": s.name, "values": s.values })).collect::<Vec<_>>(),
            "linetypes": self.linetypes.iter().map(|l| json!({ "name": l.name, "description": l.description, "pattern": l.pattern.iter().map(|x| num(*x)).collect::<Vec<_>>() })).collect::<Vec<_>>(),
            "blocks": self.blocks.iter().map(|b| json!({ "name": b.name, "hash": b.hash })).collect::<Vec<_>>(),
            "rules": { "colorByLayer": self.rules.color_by_layer, "linetypeByLayer": self.rules.linetype_by_layer,
                "lineweightByLayer": self.rules.lineweight_by_layer, "textHeights": self.rules.text_heights.iter().map(|x| num(*x)).collect::<Vec<_>>() },
            "routines": routines_value(&self.routines),
        })
    }
}

fn std_color(v: Option<&Value>) -> Value {
    match v {
        Some(Value::Number(n)) => match n.as_f64() {
            Some(x) if x.fract() == 0.0 && (1.0..=255.0).contains(&x) => v.cloned().unwrap_or(Value::from(7)),
            _ => Value::from(7),
        },
        Some(Value::String(s)) => {
            let b = s.as_bytes();
            if b.len() == 7 && b.first() == Some(&b'#') && b.iter().skip(1).all(u8::is_ascii_hexdigit) {
                Value::String(s.to_lowercase())
            } else {
                Value::from(7)
            }
        }
        _ => Value::from(7),
    }
}
/// `list(v, n)`: the first n of an array, else none.
fn list(v: Option<&Value>, n: usize) -> Vec<&Value> {
    v.and_then(Value::as_array).map(|a| a.iter().take(n).collect()).unwrap_or_default()
}
/// `named(v, n, make)`: objects with a name, unique without case.
fn named<T>(v: Option<&Value>, n: usize, make: impl Fn(&Obj, String) -> Option<T>) -> Vec<T> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for x in list(v, n) {
        let Some(o) = x.as_object() else { continue };
        let name = text(o.get("name"), 255);
        if name.is_empty() || !seen.insert(low(&name)) {
            continue;
        }
        if let Some(m) = make(o, name) {
            out.push(m);
        }
    }
    out
}
fn dim_key_ok(k: &str) -> bool {
    let mut it = k.chars();
    let Some(c) = it.next() else { return false };
    (c.is_ascii_alphabetic() || c == '_') && k.chars().count() <= 41 && it.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Untrusted -> a well-formed standards object.
pub fn clean_standards(raw: &Value) -> Standards {
    let empty = Map::new();
    let r = raw.as_object().unwrap_or(&empty);
    let u = is_obj(r.get("units")).unwrap_or(&empty);
    let rules = is_obj(r.get("rules")).unwrap_or(&empty);
    Standards {
        name: text(r.get("name"), 120),
        insunits: text(u.get("insunits"), 40),
        lunits: is_integer(u.get("lunits")).filter(|x| (1.0..=5.0).contains(x)).map_or(0, |x| x as i64),
        layers: named(r.get("layers"), 5000, |x, name| {
            Some(StdLayer {
                name,
                color: std_color(x.get("color")),
                linetype: Some(text(x.get("linetype"), 255)).filter(|s| !s.is_empty()).unwrap_or_else(|| "Continuous".into()),
                lineweight: fin(x.get("lineweight")).unwrap_or(-3.0),
                plot: x.get("plot") != Some(&Value::Bool(false)),
                description: text(x.get("description"), 500),
            })
        }),
        text_styles: named(r.get("textStyles"), 1000, |x, name| {
            Some(StdText {
                name,
                font: text(x.get("font"), 80),
                h: fin(x.get("h")).filter(|h| *h >= 0.0).unwrap_or(0.0),
                wf: fin(x.get("wf")).filter(|w| *w > 0.0).unwrap_or(1.0),
                obl: fin(x.get("obl")).unwrap_or(0.0),
            })
        }),
        dim_styles: named(r.get("dimStyles"), 1000, |x, name| {
            let mut values = Obj::new();
            if let Some(m) = is_obj(x.get("values")) {
                for (k, v) in m.iter().take(300) {
                    let ok = match v {
                        Value::Null | Value::Bool(_) => true,
                        Value::Number(n) => n.as_f64().is_some_and(f64::is_finite),
                        Value::String(s) => len16(s) <= 255,
                        _ => false,
                    };
                    if dim_key_ok(k) && k != "__proto__" && ok {
                        values.insert(k.clone(), v.clone());
                    }
                }
            }
            Some(StdDim { name, values })
        }),
        linetypes: named(r.get("linetypes"), 1000, |x, name| {
            let p = x.get("pattern")?.as_array()?;
            if p.len() > 64 {
                return None;
            }
            let pattern: Option<Vec<f64>> = p.iter().map(|v| fin(Some(v))).collect();
            Some(StdLinetype { name, description: text(x.get("description"), 255), pattern: pattern? })
        }),
        blocks: list(r.get("blocks"), 20000)
            .into_iter()
            .filter_map(|x| {
                let o = x.as_object()?;
                let name = text(o.get("name"), 255);
                (!name.is_empty()).then(|| StdBlock { name, hash: text(o.get("hash"), 32) })
            })
            .collect(),
        rules: Rules {
            color_by_layer: rules.get("colorByLayer") == Some(&Value::Bool(true)),
            linetype_by_layer: rules.get("linetypeByLayer") == Some(&Value::Bool(true)),
            lineweight_by_layer: rules.get("lineweightByLayer") == Some(&Value::Bool(true)),
            text_heights: list(rules.get("textHeights"), 50).into_iter().filter_map(|h| fin(Some(h))).filter(|h| *h > 0.0).collect(),
        },
        routines: clean_routines(r.get("routines")),
    }
}

/// `parseStandards`: the standards, or the reason: "size" | "json" | "format" | "version".
pub fn parse_standards(src: &str) -> Result<Standards, &'static str> {
    if len16(src) > MAX_BYTES {
        return Err("size");
    }
    let body = src.strip_prefix('\u{feff}').unwrap_or(src);
    let raw: Value = serde_json::from_str(body).map_err(|_| "json")?;
    if !raw.is_object() || raw.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err("format");
    }
    if raw.get("version").and_then(Value::as_f64) != Some(1.0) {
        return Err("version");
    }
    Ok(clean_standards(&raw))
}
pub fn write_standards(std: &Standards) -> String {
    let mut s = stringify(&clean_standards(&std.to_value()).to_value(), Some(" "));
    s.push('\n');
    s
}

/// Several attached files: the first file that names a thing wins.
pub fn merge_standards(all: &[Standards]) -> Standards {
    fn first<T: Clone>(all: &[Standards], items: impl Fn(&Standards) -> &Vec<T>, name: impl Fn(&T) -> &str) -> Vec<T> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut out = Vec::new();
        for s in all {
            for x in items(s) {
                if seen.insert(low(name(x))) {
                    out.push(x.clone());
                }
            }
        }
        out
    }
    let base = clean_standards(&Value::Null);
    let mut heights: Vec<f64> = all.iter().flat_map(|s| s.rules.text_heights.iter().copied()).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    Standards {
        name: all.iter().map(|s| s.name.clone()).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", "),
        insunits: all.iter().find(|s| !s.insunits.is_empty()).map(|s| s.insunits.clone()).unwrap_or_default(),
        lunits: all.iter().find(|s| s.lunits != 0).map_or(0, |s| s.lunits),
        layers: first(all, |s| &s.layers, |x| &x.name),
        text_styles: first(all, |s| &s.text_styles, |x| &x.name),
        dim_styles: first(all, |s| &s.dim_styles, |x| &x.name),
        linetypes: first(all, |s| &s.linetypes, |x| &x.name),
        blocks: all.iter().flat_map(|s| s.blocks.iter().cloned()).collect(),
        rules: Rules {
            color_by_layer: all.iter().any(|s| s.rules.color_by_layer),
            linetype_by_layer: all.iter().any(|s| s.rules.linetype_by_layer),
            lineweight_by_layer: all.iter().any(|s| s.rules.lineweight_by_layer),
            text_heights: heights,
        },
        routines: all.first().map_or(base.routines, |s| s.routines.clone()),
    }
}

// ---------------------------------------------------------------- reading a drawing's styles

/// font.js `fontName`: the font's family name, or None for the built-in face.
pub fn font_name(name: &str) -> Option<String> {
    let t = js::trim(name);
    let after = t.rsplit(['\\', '/']).next().unwrap_or(t);
    let mut n = after.to_string();
    let lower = n.to_lowercase();
    for ext in [".ttf", ".ttc", ".otf", ".shx"] {
        if lower.ends_with(ext) {
            n.truncate(n.len().saturating_sub(ext.len()));
            break;
        }
    }
    let n: String = n.chars().filter(|c| !matches!(c, '"' | '\'' | ';' | '{' | '}' | '\\' | '|')).collect();
    let n = js::trim(&n).to_string();
    let l = low(&n);
    let builtin = matches!(l.as_str(), "helvetica" | "arial" | "liberation sans" | "txt" | "standard" | "roman" | "romans" | "simplex")
        || ["isocp", "iso3098"].iter().any(|p| {
            l.strip_prefix(p).is_some_and(|rest| {
                if *p == "isocp" {
                    rest.chars().all(|c| c.is_ascii_digit())
                } else {
                    rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                }
            })
        });
    if n.is_empty() || builtin { None } else { Some(js::slice16(&n, 80)) }
}

/// The table's own spelling of a text style name (case-insensitive), or None.
pub fn find_text_style(doc: &Doc, name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    doc.text_styles.keys().find(|n| low(n) == low(name)).cloned().or_else(|| (low(name) == low(STANDARD)).then(|| STANDARD.to_string()))
}
/// `{ font: '', h: 0, wf: 1, obl: 0, ...stored }`.
pub fn text_style_of(doc: &Doc, name: &str) -> Option<Obj> {
    let n = find_text_style(doc, name)?;
    let mut o = Obj::new();
    o.insert("font".into(), json!(""));
    o.insert("h".into(), json!(0));
    o.insert("wf".into(), json!(1));
    o.insert("obl".into(), json!(0));
    if let Some(s) = doc.text_styles.get(&n) {
        for (k, v) in s {
            o.insert(k.clone(), v.clone());
        }
    }
    Some(o)
}
/// ICU-like order for style names: punctuation, digits, letters; case only breaks a tie (lower first).
fn locale_cmp(a: &str, b: &str, numeric: bool) -> std::cmp::Ordering {
    fn rank(c: char) -> u8 {
        if c.is_alphabetic() {
            2
        } else if c.is_numeric() {
            1
        } else {
            0
        }
    }
    let (ca, cb): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (mut i, mut j) = (0, 0);
    while let (Some(&x), Some(&y)) = (ca.get(i), cb.get(j)) {
        if numeric && x.is_ascii_digit() && y.is_ascii_digit() {
            let run = |v: &[char], mut k: usize| {
                let mut n: u128 = 0;
                while let Some(d) = v.get(k).and_then(|c| c.to_digit(10)) {
                    n = n.saturating_mul(10).saturating_add(u128::from(d));
                    k += 1;
                }
                (n, k)
            };
            let ((na, ni), (nb, nj)) = (run(&ca, i), run(&cb, j));
            if na != nb {
                return na.cmp(&nb);
            }
            i = ni;
            j = nj;
            continue;
        }
        let (lx, ly) = (x.to_lowercase().next().unwrap_or(x), y.to_lowercase().next().unwrap_or(y));
        let o = rank(lx).cmp(&rank(ly)).then(lx.cmp(&ly));
        if o != std::cmp::Ordering::Equal {
            return o;
        }
        i += 1;
        j += 1;
    }
    let o = ca.len().saturating_sub(i).cmp(&cb.len().saturating_sub(j));
    if o != std::cmp::Ordering::Equal {
        return o;
    }
    // tertiary: lower case before upper case
    for (x, y) in ca.iter().zip(cb.iter()) {
        if x != y {
            return if x.is_lowercase() { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater };
        }
    }
    std::cmp::Ordering::Equal
}
/// `listStyles(doc)` of textstyles.js, names only: Standard first, then by name.
pub fn text_style_names(doc: &Doc) -> Vec<String> {
    let mut names: Vec<String> = vec![STANDARD.to_string()];
    for k in doc.text_styles.keys() {
        if !names.contains(k) {
            names.push(k.clone());
        }
    }
    names.sort_by(|a, b| match (a == STANDARD, b == STANDARD) {
        (true, true) => std::cmp::Ordering::Equal,
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => locale_cmp(a, b, false),
    });
    names
}
pub fn is_standard_dim(n: &str) -> bool {
    n.eq_ignore_ascii_case(STANDARD)
}
fn dim_defaults() -> Obj {
    cc_cad::doc::dim_defaults()
}
/// The stored name of a dimension style (any case), or None.
pub fn find_dim_style(doc: &Doc, name: &str) -> Option<String> {
    let l = low(js::trim(name));
    if l == low(STANDARD) {
        return Some(STANDARD.to_string());
    }
    doc.dim_styles.keys().find(|n| low(n) == l).cloned()
}
/// `styleOf` of dimstyles.js (the current style is taken to be Standard: `Current` keeps no dimension style name).
pub fn dim_style_of(doc: &Doc, name: &str) -> Option<Obj> {
    let n = find_dim_style(doc, name)?;
    if n == STANDARD {
        return Some(doc.current.dim.clone());
    }
    let st = doc.dim_styles.get(&n)?;
    let mut o = dim_defaults();
    for (k, v) in st {
        o.insert(k.clone(), v.clone());
    }
    Some(o)
}
pub fn dim_style_names(doc: &Doc) -> Vec<String> {
    let mut rest: Vec<String> = doc.dim_styles.keys().filter(|n| !is_standard_dim(n)).cloned().collect();
    rest.sort_by(|a, b| locale_cmp(a, b, true));
    let mut out = vec![STANDARD.to_string()];
    out.extend(rest);
    out
}
/// `differences(a, b)` of dimstyles.js: the setting keys whose values differ, sorted.
pub fn dim_differences(a: &Obj, b: &Obj) -> Vec<String> {
    let mut base = dim_defaults();
    for (k, v) in cc_geom_dim_extra() {
        base.insert(k, v);
    }
    let merge = |x: &Obj| {
        let mut m = base.clone();
        for (k, v) in x {
            m.insert(k.clone(), v.clone());
        }
        m
    };
    let (aa, bb) = (merge(a), merge(b));
    let mut keys: Vec<String> =
        aa.keys().chain(bb.keys()).cloned().collect::<HashSet<_>>().into_iter().filter(|k| !same(aa.get(k), bb.get(k))).collect();
    keys.sort_by(|x, y| x.encode_utf16().cmp(y.encode_utf16()));
    keys
}
fn cc_geom_dim_extra() -> Obj {
    crate::dimstyle::dim_extra()
}

/// The open drawing's layers, styles, linetypes and (blocks: true) blocks as a standard.
pub fn standards_from_doc(doc: &Doc, name: &str, rules: &Value, blocks: bool, routines: Option<&Value>) -> Standards {
    let lunits = crate::units::units_of(Some(&doc.meta)).0;
    let layers: Vec<Value> = doc
        .layers
        .values()
        .filter(|l| !from_link(&l.name))
        .map(|l| {
            json!({ "name": l.name, "color": l.color.to_value(), "linetype": l.linetype, "lineweight": l.lineweight.map(num),
                "plot": l.plot, "description": l.extra.get("description").filter(|d| js::truthy(Some(d))).cloned().unwrap_or(json!("")) })
        })
        .collect();
    let text_styles: Vec<Value> = text_style_names(doc)
        .into_iter()
        .filter(|n| !from_link(n))
        .filter_map(|n| {
            let s = text_style_of(doc, &n)?;
            Some(json!({ "name": n, "font": s.get("font"), "h": s.get("h"), "wf": s.get("wf"), "obl": s.get("obl") }))
        })
        .collect();
    let dim_styles: Vec<Value> = dim_style_names(doc)
        .into_iter()
        .filter(|n| !from_link(n))
        .map(|n| json!({ "name": n, "values": dim_style_of(doc, &n).unwrap_or_default() }))
        .collect();
    let linetypes: Vec<Value> = doc
        .linetypes
        .values()
        .filter(|l| !from_link(&l.name) && !matches!(low(&l.name).as_str(), "continuous" | "bylayer" | "byblock"))
        .map(|l| json!({ "name": l.name, "description": l.description, "pattern": l.pattern.iter().map(|x| num(*x)).collect::<Vec<_>>() }))
        .collect();
    let blocks: Vec<Value> = if blocks {
        doc.blocks.values().filter(|b| user_block(b)).map(|b| json!({ "name": b.name, "hash": block_hash(b) })).collect()
    } else {
        Vec::new()
    };
    let insunits = doc.meta.get("units").filter(|u| js::truthy(Some(u))).cloned().unwrap_or(json!(""));
    clean_standards(
        &json!({ "name": name, "units": { "insunits": insunits, "lunits": lunits }, "layers": layers, "textStyles": text_styles,
        "dimStyles": dim_styles, "linetypes": linetypes, "blocks": blocks, "rules": rules, "routines": routines }),
    )
}

// ---------------------------------------------------------------- the check

/// One finding: `{ key, routine, code, args, ids, fix }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub key: String,
    pub routine: String,
    pub code: String,
    pub args: Obj,
    pub ids: Vec<u64>,
    pub fix: Option<&'static str>,
}

fn spaces(doc: &Doc) -> Vec<SpaceId> {
    let mut v = vec![MODEL];
    v.extend(doc.layouts.iter().map(|l| l.space));
    v
}
fn everything(doc: &Doc) -> Vec<Entity> {
    spaces(doc).into_iter().flat_map(|s| doc.space_entities(s).cloned().collect::<Vec<_>>()).collect()
}
/// key -> the ids under it, in first-seen order.
fn group<K: std::hash::Hash + Eq + Clone>(all: &[Entity], key_of: impl Fn(&Entity) -> Option<K>) -> (Vec<K>, HashMap<K, Vec<u64>>) {
    let mut order = Vec::new();
    let mut m: HashMap<K, Vec<u64>> = HashMap::new();
    for e in all {
        let Some(k) = key_of(e) else { continue };
        let slot = m.entry(k.clone()).or_insert_with(|| {
            order.push(k);
            Vec::new()
        });
        slot.extend(e.id);
    }
    (order, m)
}
fn color_text(c: &Color) -> String {
    match c {
        Color::Null => String::new(),
        Color::Num(n) => js::num_to_string(*n),
        Color::Str(s) => s.clone(),
    }
}
fn layer_diffs(have: &Layer, want: &StdLayer) -> Vec<&'static str> {
    let mut out = Vec::new();
    if low(&color_text(&have.color)) != low(&s_of(Some(&want.color))) {
        out.push("color");
    }
    let lt = have.linetype.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| "Continuous".into());
    if low(&lt) != low(&want.linetype) {
        out.push("linetype");
    }
    if !same_num(have.lineweight.unwrap_or(-3.0), want.lineweight) {
        out.push("lineweight");
    }
    if have.plot != want.plot {
        out.push("plot");
    }
    out
}
fn text_diffs(have: &Obj, want: &StdText) -> Vec<&'static str> {
    let mut out = Vec::new();
    let fnm = |s: &str| low(&font_name(s).unwrap_or_default());
    if fnm(&s_of(have.get("font"))) != fnm(&want.font) {
        out.push("font");
    }
    for (k, w) in [("h", want.h), ("wf", want.wf), ("obl", want.obl)] {
        if !same(have.get(k), Some(&num(w))) {
            out.push(k);
        }
    }
    out
}
fn own_color(e: &Entity) -> bool {
    !matches!(e.geo, Geo::Viewport(_)) && !matches!(e.color, None | Some(Color::Null)) && e.color != Some(Color::Num(256.0))
}
fn own_linetype(e: &Entity) -> bool {
    matches!(&e.lt, Some(Some(s)) if !s.is_empty() && !s.eq_ignore_ascii_case("bylayer"))
}
fn own_lineweight(e: &Entity) -> bool {
    !matches!(e.lw, None | Some(None)) && e.lw != Some(Some(-1.0))
}
fn height_of(e: &Entity) -> Option<f64> {
    if e.typ() != "text" && e.typ() != "mleader" {
        return None;
    }
    fin(e.to_value().get("h"))
}
fn nearest(heights: &[f64], h: f64) -> f64 {
    let mut it = heights.iter().copied();
    let first = it.next().unwrap_or(h);
    it.fold(first, |a, b| if (b - h).abs() < (a - h).abs() { b } else { a })
}
fn args_of(pairs: Vec<(&str, Value)>) -> Obj {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

struct Sink {
    routine: String,
    out: Vec<Finding>,
}
impl Sink {
    fn add(&mut self, code: &str, parts: &[String], args: Obj, ids: Vec<u64>, fix: Option<&'static str>) {
        let key: String = std::iter::once(code.to_string()).chain(parts.iter().map(|p| low(p))).collect::<Vec<_>>().join(":");
        self.out.push(Finding { key: js::slice16(&key, 600), routine: self.routine.clone(), code: code.into(), args, ids, fix });
    }
}

type OverrideCheck = (&'static str, bool, fn(&Entity) -> bool);

fn run_routine(id: &str, doc: &Doc, std: &Standards, add: &mut Sink, all: &[Entity]) {
    match id {
        "layers-extra" => {
            if std.layers.is_empty() {
                return;
            }
            let ok: HashSet<String> = std.layers.iter().map(|l| low(&l.name)).collect();
            let (_, on) = group(all, |e| e.layer.clone());
            let mut inside: HashMap<String, usize> = HashMap::new();
            for b in doc.blocks.values() {
                for e in b.entities.iter() {
                    if let Some(l) = &e.layer {
                        *inside.entry(l.clone()).or_insert(0) += 1;
                    }
                }
            }
            for l in doc.layers.values() {
                if ok.contains(&low(&l.name)) || kept_layer(&l.name) || from_link(&l.name) {
                    continue;
                }
                let ids = on.get(&l.name).cloned().unwrap_or_default();
                let in_blocks = inside.get(&l.name).copied().unwrap_or(0);
                let fix = if ids.len() + in_blocks > 0 { "move" } else { "purge" };
                add.add(
                    "layer-extra",
                    std::slice::from_ref(&l.name),
                    args_of(vec![("name", json!(l.name)), ("n", json!(ids.len())), ("blocks", json!(in_blocks))]),
                    ids,
                    Some(fix),
                );
            }
        }
        "layers-diff" => {
            let want: HashMap<String, &StdLayer> = std.layers.iter().map(|l| (low(&l.name), l)).collect();
            let (_, on) = group(all, |e| e.layer.clone());
            for l in doc.layers.values() {
                let Some(w) = want.get(&low(&l.name)) else { continue };
                let props = layer_diffs(l, w);
                if !props.is_empty() {
                    add.add(
                        "layer-diff",
                        &[l.name.clone(), props.join("+")],
                        args_of(vec![("name", json!(l.name)), ("props", json!(props.join(","))), ("note", json!(w.description))]),
                        on.get(&l.name).cloned().unwrap_or_default(),
                        Some("set"),
                    );
                }
            }
        }
        "styles" => {
            for w in &std.text_styles {
                let Some(n) = find_text_style(doc, &w.name) else { continue };
                let Some(have) = text_style_of(doc, &n) else { continue };
                let props = text_diffs(&have, w);
                if !props.is_empty() {
                    let ids = all
                        .iter()
                        .filter(|e| {
                            e.typ() == "text"
                                && low(Some(s_of(e.get("style"))).filter(|x| !x.is_empty()).as_deref().unwrap_or(STANDARD)) == low(&n)
                        })
                        .filter_map(|e| e.id)
                        .collect();
                    add.add(
                        "textstyle-diff",
                        &[n.clone(), props.join("+")],
                        args_of(vec![("name", json!(n)), ("props", json!(props.join(",")))]),
                        ids,
                        Some("set"),
                    );
                }
            }
            for w in &std.dim_styles {
                let Some(n) = find_dim_style(doc, &w.name) else { continue };
                let Some(st) = dim_style_of(doc, &n) else { continue };
                let mut want = st.clone();
                for (k, v) in &w.values {
                    want.insert(k.clone(), v.clone());
                }
                let props = dim_differences(&st, &want);
                if !props.is_empty() {
                    let ids = all
                        .iter()
                        .filter(|e| {
                            e.typ() == "dim" && {
                                let ds = s_of(e.get("dimstyle"));
                                if is_standard_dim(&n) { ds.is_empty() || is_standard_dim(&ds) } else { ds == n }
                            }
                        })
                        .filter_map(|e| e.id)
                        .collect();
                    add.add(
                        "dimstyle-diff",
                        &[n.clone(), props.join("+")],
                        args_of(vec![("name", json!(n)), ("props", json!(props.join(",")))]),
                        ids,
                        Some("set"),
                    );
                }
            }
        }
        "linetypes" => {
            for w in &std.linetypes {
                let have = doc.linetypes.values().find(|l| low(&l.name) == low(&w.name));
                match have {
                    None => {
                        if crate::linetypes::standard(&w.name.to_uppercase()).is_none() {
                            add.add(
                                "linetype-missing",
                                std::slice::from_ref(&w.name),
                                args_of(vec![("name", json!(w.name))]),
                                Vec::new(),
                                Some("add"),
                            );
                        }
                    }
                    Some(l) => {
                        if l.pattern.len() != w.pattern.len() || l.pattern.iter().zip(&w.pattern).any(|(a, b)| !same_num(*a, *b)) {
                            let ids = all
                                .iter()
                                .filter(|e| matches!(&e.lt, Some(Some(s)) if low(s) == low(&w.name)))
                                .filter_map(|e| e.id)
                                .collect();
                            add.add(
                                "linetype-diff",
                                std::slice::from_ref(&l.name),
                                args_of(vec![("name", json!(l.name))]),
                                ids,
                                Some("set"),
                            );
                        }
                    }
                }
            }
        }
        "overrides" => {
            let checks: [OverrideCheck; 3] = [
                ("color", std.rules.color_by_layer, own_color),
                ("linetype", std.rules.linetype_by_layer, own_linetype),
                ("lineweight", std.rules.lineweight_by_layer, own_lineweight),
            ];
            for (prop, on, own) in checks {
                if !on {
                    continue;
                }
                let (order, by) = group(all, |e| own(e).then(|| e.layer_str().to_string()));
                for layer in order {
                    let ids = by.get(&layer).cloned().unwrap_or_default();
                    add.add(
                        &format!("own-{prop}"),
                        std::slice::from_ref(&layer),
                        args_of(vec![("layer", json!(layer)), ("n", json!(ids.len()))]),
                        ids,
                        Some("bylayer"),
                    );
                }
            }
        }
        "text-heights" => {
            let heights = &std.rules.text_heights;
            if heights.is_empty() {
                return;
            }
            let (order, by) = group(all, |e| {
                height_of(e).filter(|h| !heights.iter().any(|x| (x - h).abs() <= 1e-6 * js::max(1.0, *x))).map(f64::to_bits)
            });
            for bits in order {
                let h = f64::from_bits(bits);
                let ids = by.get(&bits).cloned().unwrap_or_default();
                add.add(
                    "text-height",
                    &[js::num_to_string(h)],
                    args_of(vec![("h", num(h)), ("n", json!(ids.len())), ("to", num(nearest(heights, h)))]),
                    ids,
                    Some("height"),
                );
            }
        }
        "blocks" => {
            if std.blocks.is_empty() {
                return;
            }
            let mut ok: HashMap<String, HashSet<&str>> = HashMap::new();
            for b in &std.blocks {
                ok.entry(low(&b.name)).or_default().insert(b.hash.as_str());
            }
            let (_, inserts) = group(all, |e| (e.typ() == "insert").then(|| cc_cad::doc::block_ref(e).unwrap_or_default().to_string()));
            for b in doc.blocks.values() {
                if !user_block(b) {
                    continue;
                }
                let hashes = ok.get(&low(&b.name));
                let hash = hashes.map(|_| block_hash(b));
                if let (Some(h), Some(hv)) = (hashes, &hash)
                    && h.contains(hv.as_str())
                {
                    continue;
                }
                let ids = inserts.get(&b.name).cloned().unwrap_or_default();
                let args = args_of(vec![("name", json!(b.name)), ("n", json!(ids.len()))]);
                match hash {
                    Some(h) => add.add("block-changed", &[b.name.clone(), h], args, ids, None),
                    None => add.add("block-unknown", std::slice::from_ref(&b.name), args, ids, None),
                }
            }
        }
        "units" => {
            let have = s_of(doc.meta.get("units").filter(|u| js::truthy(Some(u))));
            if !std.insunits.is_empty() && low(&std.insunits) != low(&have) {
                add.add(
                    "units-insunits",
                    std::slice::from_ref(&have),
                    args_of(vec![("have", json!(have)), ("want", json!(std.insunits))]),
                    Vec::new(),
                    None,
                );
            }
            let l = i64::from(crate::units::units_of(Some(&doc.meta)).0);
            if std.lunits != 0 && std.lunits != l {
                add.add(
                    "units-lunits",
                    &[l.to_string()],
                    args_of(vec![("have", json!(l)), ("want", json!(std.lunits))]),
                    Vec::new(),
                    Some("set"),
                );
            }
        }
        "unused-blocks" => {
            for b in doc.blocks.values() {
                if user_block(b) && doc.block_uses(&b.name) == 0 {
                    add.add(
                        "block-unused",
                        std::slice::from_ref(&b.name),
                        args_of(vec![("name", json!(b.name))]),
                        Vec::new(),
                        Some("purge"),
                    );
                }
            }
        }
        // "audit": auditDoc (audit.js) is not in the tree
        _ => {}
    }
}

/// Every finding of the routines that are on, in their order. `routines` None = the standard's own.
fn find_all(doc: &Doc, std: &Standards, routines: Option<&Value>) -> Vec<Finding> {
    let all = everything(doc);
    let list = match routines {
        Some(v) => clean_routines(Some(v)),
        None => std.routines.clone(),
    };
    let mut out = Vec::new();
    for r in clean_routines(Some(&routines_value(&list))) {
        if !r.on {
            continue;
        }
        let mut sink = Sink { routine: r.id.clone(), out: Vec::new() };
        run_routine(&r.id, doc, std, &mut sink, &all);
        out.extend(sink.out);
    }
    out
}

/// `check(doc, std, { routines })` -> (findings, ignored): the findings someone chose to leave are in `ignored`.
pub fn check(doc: &Doc, std: &Standards, routines: Option<&Value>) -> (Vec<Finding>, Vec<Value>) {
    let mut gone: Vec<(String, Value)> = Vec::new();
    for x in doc.meta.get("standards").and_then(|s| s.get("ignored")).and_then(Value::as_array).into_iter().flatten() {
        let key = s_of(x.get("key"));
        if let Some(slot) = gone.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = x.clone();
        } else {
            gone.push((key, x.clone()));
        }
    }
    let findings = find_all(doc, std, routines).into_iter().filter(|f| !gone.iter().any(|(k, _)| *k == f.key)).collect();
    (findings, gone.into_iter().map(|(_, v)| v).collect())
}

// ---------------------------------------------------------------- fixing

/// Why a fix did not run (`{ error }`).
#[derive(Clone, Debug, PartialEq)]
pub enum FixError {
    Target,
    Locked,
    Gone,
    NoFix,
    /// the fix would add a linetype to the drawing; `Doc` has no undoable linetype edit (not ported)
    NeedsLinetypeEdit,
    /// textstyle-diff / dimstyle-diff (not ported)
    NotPorted,
    Doc(DocError),
}
impl From<DocError> for FixError {
    fn from(e: DocError) -> Self {
        FixError::Doc(e)
    }
}
/// `{ ok, changed, left }`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FixOut {
    pub changed: usize,
    pub left: usize,
}
fn linetype_present(doc: &Doc, name: &str) -> bool {
    name.is_empty()
        || matches!(low(name).as_str(), "continuous" | "bylayer" | "byblock")
        || doc.linetypes.keys().any(|n| low(n) == low(name))
}
fn locked_layer(doc: &Doc, e: &Entity) -> bool {
    doc.layers.get(e.layer_str()).is_some_and(|l| l.locked)
}
/// Update the objects with these ids wherever they are; objects on locked layers stay.
fn update_ids(doc: &mut Doc, ids: &[u64], make: impl Fn(&Entity) -> Entity) -> Result<FixOut, FixError> {
    let want: HashSet<u64> = ids.iter().copied().collect();
    let mut out = FixOut::default();
    for s in spaces(doc) {
        let todo: Vec<Entity> = doc.space_entities(s).filter(|e| e.id.is_some_and(|i| want.contains(&i))).cloned().collect();
        for e in todo {
            let Some(id) = e.id else { continue };
            if locked_layer(doc, &e) {
                out.left += 1;
                continue;
            }
            doc.update_in(id, make(&e), s)?;
            out.changed += 1;
        }
    }
    Ok(out)
}

fn apply_fix(doc: &mut Doc, std: &Standards, f: &Finding, target: Option<&str>) -> Result<FixOut, FixError> {
    let arg_s = |k: &str| s_of(f.args.get(k));
    match f.code.as_str() {
        "layer-diff" => {
            let name = arg_s("name");
            let w = std.layers.iter().find(|l| low(&l.name) == low(&name)).ok_or(FixError::Gone)?;
            let mut state = doc.layer_state();
            if !state.list.iter().any(|l| l.name == name) {
                return Err(FixError::Gone);
            }
            if !linetype_present(doc, &w.linetype) {
                return Err(FixError::NeedsLinetypeEdit);
            }
            if let Some(l) = state.list.iter_mut().find(|l| l.name == name) {
                l.color = Color::from_value(&w.color).unwrap_or(Color::Num(7.0));
                l.linetype = Some(w.linetype.clone());
                l.lineweight = Some(w.lineweight);
                l.plot = w.plot;
            }
            doc.set_layer_state(&state)?;
            Ok(FixOut { changed: 1, left: 0 })
        }
        "layer-extra" => fix_layer_extra(doc, std, f, target),
        "own-color" => update_ids(doc, &f.ids, |e| {
            let mut c = e.clone();
            c.color = Some(Color::Null);
            c
        }),
        "own-linetype" => update_ids(doc, &f.ids, |e| {
            let mut c = e.clone();
            c.lt = None;
            c
        }),
        "own-lineweight" => update_ids(doc, &f.ids, |e| {
            let mut c = e.clone();
            c.lw = None;
            c
        }),
        "text-height" => {
            let to = f.args.get("to").cloned().unwrap_or(Value::Null);
            update_ids(doc, &f.ids, |e| {
                let mut v = e.to_value();
                if let Some(o) = v.as_object_mut() {
                    o.insert("h".into(), to.clone());
                }
                Entity::from_value(&v)
            })
        }
        "units-lunits" => {
            let mut p = Obj::new();
            p.insert("lunits".into(), f.args.get("want").cloned().unwrap_or(Value::Null));
            doc.set_meta(&p)?;
            Ok(FixOut { changed: 1, left: 0 })
        }
        "block-unused" => {
            let name = arg_s("name");
            if !doc.blocks.contains_key(&name) || doc.block_uses(&name) > 0 {
                return Err(FixError::Gone);
            }
            doc.remove_block(&name)?;
            Ok(FixOut { changed: 1, left: 0 })
        }
        "linetype-missing" | "linetype-diff" => Err(FixError::NeedsLinetypeEdit),
        "textstyle-diff" | "dimstyle-diff" => Err(FixError::NotPorted),
        _ => Err(FixError::NoFix),
    }
}

fn fix_layer_extra(doc: &mut Doc, std: &Standards, f: &Finding, target: Option<&str>) -> Result<FixOut, FixError> {
    let name = s_of(f.args.get("name"));
    let Some(layer) = doc.layers.get(&name).cloned() else { return Err(FixError::Gone) };
    let to: Option<String> = target.and_then(|t| {
        doc.layers
            .keys()
            .find(|n| low(n) == low(t))
            .cloned()
            .or_else(|| std.layers.iter().find(|l| low(&l.name) == low(t)).map(|l| l.name.clone()))
            .or_else(|| (t == "0").then(|| "0".to_string()))
    });
    let moving = f.fix == Some("move");
    if moving && to.as_deref().is_none_or(|t| low(t) == low(&name)) {
        return Err(FixError::Target);
    }
    if moving && layer.locked {
        return Err(FixError::Locked);
    }
    let mut state = doc.layer_state();
    if let Some(t) = &to
        && !state.list.iter().any(|l| &l.name == t)
    {
        {
            let w = std.layers.iter().find(|l| &l.name == t);
            if let Some(w) = w
                && !linetype_present(doc, &w.linetype)
            {
                return Err(FixError::NeedsLinetypeEdit);
            }
            state.list.push(Layer {
                name: t.clone(),
                color: w.map_or(Color::Num(7.0), |w| Color::from_value(&w.color).unwrap_or(Color::Num(7.0))),
                on: true,
                frozen: false,
                locked: false,
                plot: w.is_none_or(|w| w.plot),
                linetype: Some(w.map_or_else(|| "Continuous".to_string(), |w| w.linetype.clone())),
                lineweight: Some(w.map_or(-3.0, |w| w.lineweight)),
                new_vp_frozen: None,
                extra: Obj::new(),
            });
            doc.set_layer_state(&state)?;
        }
    }
    let to_name = to.clone().unwrap_or_default();
    let mut out = FixOut::default();
    for s in spaces(doc) {
        let todo: Vec<Entity> = doc.space_entities(s).cloned().collect();
        for e in todo {
            let Some(id) = e.id else { continue };
            let frz = e
                .extra
                .get("frz")
                .and_then(Value::as_array)
                .filter(|a| a.iter().any(|n| n.as_str() == Some(name.as_str())))
                .map(|a| a.iter().filter(|n| n.as_str() != Some(name.as_str())).cloned().collect::<Vec<_>>());
            let lov = e
                .extra
                .get("lov")
                .and_then(Value::as_object)
                .filter(|m| m.contains_key(&name))
                .map(|m| m.iter().filter(|(k, _)| **k != name).map(|(k, v)| (k.clone(), v.clone())).collect::<Obj>());
            let here = e.layer.as_deref() == Some(name.as_str());
            if !here && frz.is_none() && lov.is_none() {
                continue;
            }
            let mut c = e.clone();
            if here {
                c.layer = Some(to_name.clone());
            }
            if let Some(a) = frz {
                c.extra.insert("frz".into(), Value::Array(a));
            }
            if let Some(m) = lov {
                c.extra.insert("lov".into(), Value::Object(m));
            }
            doc.update_in(id, c, s)?;
            if here {
                out.changed += 1;
            }
        }
    }
    let names: Vec<String> = doc.blocks.keys().cloned().collect();
    for bn in names {
        let Some(b) = doc.blocks.get(&bn).cloned() else { continue };
        let attdefs = b.attdefs.clone().unwrap_or_default();
        let n = b.entities.iter().filter(|e| e.layer.as_deref() == Some(name.as_str())).count()
            + attdefs.iter().filter(|a| a.get("layer").and_then(Value::as_str) == Some(name.as_str())).count();
        if n == 0 {
            continue;
        }
        if b.xref.is_some() {
            out.left += n;
            continue;
        }
        let mv = |e: &Entity| {
            let mut c = e.clone();
            if c.layer.as_deref() == Some(name.as_str()) {
                c.layer = Some(to_name.clone());
            }
            c
        };
        let ents: Vec<Entity> = b.entities.iter().map(mv).collect();
        let atts: Option<Vec<Value>> = b.attdefs.as_ref().map(|a| {
            a.iter()
                .map(|x| {
                    let mut x = x.clone();
                    if x.get("layer").and_then(Value::as_str) == Some(name.as_str())
                        && let Some(o) = x.as_object_mut()
                    {
                        o.insert("layer".into(), Value::String(to_name.clone()));
                    }
                    x
                })
                .collect()
        });
        doc.define_block_owned(Block { entities: ents.into(), attdefs: atts, ..b })?;
        out.changed += n;
    }
    if out.left == 0 {
        if let Some(groups) = doc.meta.get("layerGroups").and_then(Value::as_array).cloned() {
            let has =
                |g: &Value| g.get("layers").and_then(Value::as_array).is_some_and(|l| l.iter().any(|n| n.as_str() == Some(name.as_str())));
            if groups.iter().any(has) {
                let next: Vec<Value> = groups
                    .iter()
                    .map(|g| {
                        let mut g = g.clone();
                        if let Some(l) = g.get("layers").and_then(Value::as_array) {
                            let kept: Vec<Value> = l.iter().filter(|n| n.as_str() != Some(name.as_str())).cloned().collect();
                            if let Some(o) = g.as_object_mut() {
                                o.insert("layers".into(), Value::Array(kept));
                            }
                        }
                        g
                    })
                    .collect();
                let mut p = Obj::new();
                p.insert("layerGroups".into(), Value::Array(next));
                doc.set_meta(&p)?;
            }
        }
        let mut st = doc.layer_state();
        st.list.retain(|l| l.name != name);
        if st.current == name {
            st.current = to.unwrap_or_else(|| "0".to_string());
        }
        doc.set_layer_state(&st)?;
    }
    Ok(out)
}

/// `fix(doc, std, finding, { target })`: one undo step.
pub fn fix(doc: &mut Doc, std: &Standards, finding: &Finding, target: Option<&str>) -> Result<FixOut, FixError> {
    if finding.fix.is_none() || matches!(finding.code.as_str(), "block-changed" | "block-unknown" | "audit" | "units-insunits") {
        return Err(FixError::NoFix);
    }
    // a fix that cannot run changes nothing: the check for what is not ported comes first
    doc.change(LABEL, |d| Ok(apply_fix(d, std, finding, target)))?
}

/// `fixAll`'s answer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FixAll {
    pub fixed: usize,
    pub changed: usize,
    pub left: usize,
    pub errors: Vec<FixError>,
}
/// Every finding of one code, in one undo step.
pub fn fix_all(doc: &mut Doc, std: &Standards, code: &str, routines: Option<&Value>, target: Option<&str>) -> Result<FixAll, DocError> {
    let found: Vec<Finding> = check(doc, std, routines).0.into_iter().filter(|f| f.code == code && f.fix.is_some()).collect();
    let mut sum = FixAll::default();
    doc.change(LABEL, |d| {
        for f in &found {
            match apply_fix(d, std, f, target) {
                Ok(r) => {
                    sum.fixed += 1;
                    sum.changed += r.changed;
                    sum.left += r.left;
                }
                Err(FixError::Doc(e)) => return Err(e),
                Err(e) => sum.errors.push(e),
            }
        }
        Ok(())
    })?;
    Ok(sum)
}

// ---------------------------------------------------------------- the drawing's record

/// standards-file.js limits.
pub const LIMIT_FILES: usize = 16;
pub const LIMIT_IGNORED: usize = 2000;
pub const LIMIT_NAME: usize = 255;
pub const LIMIT_PATH: usize = 1000;
pub const LIMIT_KEY: usize = 600;
pub const LIMIT_USER: usize = 120;

fn str_n(v: Option<&Value>, n: usize) -> String {
    js::slice16(&clean_chars(&s_of(v)), n)
}
/// `cleanRecord`: the record worth keeping, or None when it holds nothing (the review block is not ported).
pub fn clean_record(obj: &Value) -> Option<Value> {
    let o = obj.as_object()?;
    let mut files: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for f in list(o.get("files"), usize::MAX) {
        let name = js::trim(&str_n(f.get("name"), LIMIT_NAME)).to_string();
        if name.is_empty() || seen.contains(&low(&name)) || files.len() >= LIMIT_FILES {
            continue;
        }
        seen.insert(low(&name));
        let path = str_n(f.get("path"), LIMIT_PATH);
        files.push(if path.is_empty() { json!({ "name": name }) } else { json!({ "name": name, "path": path }) });
    }
    let mut ignored: Vec<Value> = Vec::new();
    let mut keys: HashSet<String> = HashSet::new();
    for x in list(o.get("ignored"), usize::MAX) {
        let key = str_n(x.get("key"), LIMIT_KEY);
        if key.is_empty() || keys.contains(&key) || ignored.len() >= LIMIT_IGNORED {
            continue;
        }
        keys.insert(key.clone());
        let mut args = Obj::new();
        if let Some(a) = x.get("args").and_then(Value::as_object) {
            for (k, v) in a.iter().take(8) {
                match v {
                    Value::Number(n) if n.as_f64().is_some_and(f64::is_finite) => {
                        args.insert(k.clone(), v.clone());
                    }
                    Value::String(s) => {
                        args.insert(k.clone(), Value::String(str_n(Some(&Value::String(s.clone())), 300)));
                    }
                    _ => {}
                }
            }
        }
        ignored.push(json!({ "key": key, "code": str_n(x.get("code"), 40), "args": args, "user": str_n(x.get("user"), LIMIT_USER), "date": str_n(x.get("date"), 40) }));
    }
    if files.is_empty() && ignored.is_empty() { None } else { Some(json!({ "files": files, "ignored": ignored })) }
}
/// `record(doc)`: `{ files, ignored }` (empty lists when the drawing has none).
pub fn record(doc: &Doc) -> Value {
    doc.meta.get("standards").and_then(clean_record).unwrap_or_else(|| json!({ "files": [], "ignored": [] }))
}
fn keep(doc: &mut Doc, label: &str, next: Value) -> Result<(), DocError> {
    // the reference sets `undefined` for an empty record; the meta here has no removal, so it is null (read the same way)
    let v = clean_record(&next).unwrap_or(Value::Null);
    let mut p = Obj::new();
    p.insert("standards".into(), v);
    doc.change(label, |d| d.set_meta(&p))
}
fn parts(r: &Value, k: &str) -> Vec<Value> {
    r.get(k).and_then(Value::as_array).cloned().unwrap_or_default()
}
/// Attach a standards file `{ name, path? }` (a file of the same name is replaced).
pub fn attach(doc: &mut Doc, file: &Value) -> Result<(), DocError> {
    let r = record(doc);
    let fname = s_of(file.get("name"));
    let mut files: Vec<Value> = parts(&r, "files").into_iter().filter(|f| low(&s_of(f.get("name"))) != low(&fname)).collect();
    files.push(file.clone());
    keep(doc, "STANDARDS", json!({ "files": files, "ignored": parts(&r, "ignored") }))
}
pub fn detach(doc: &mut Doc, name: &str) -> Result<(), DocError> {
    let r = record(doc);
    let files: Vec<Value> = parts(&r, "files").into_iter().filter(|f| low(&s_of(f.get("name"))) != low(name)).collect();
    keep(doc, "STANDARDS", json!({ "files": files, "ignored": parts(&r, "ignored") }))
}
/// Leave a finding alone, noting who and when.
pub fn ignore(doc: &mut Doc, finding: &Finding, user: &str, date: &str) -> Result<(), DocError> {
    let r = record(doc);
    let mut ignored: Vec<Value> = parts(&r, "ignored").into_iter().filter(|x| s_of(x.get("key")) != finding.key).collect();
    ignored.push(json!({ "key": finding.key, "code": finding.code, "args": finding.args, "user": user, "date": date }));
    keep(doc, LABEL, json!({ "files": parts(&r, "files"), "ignored": ignored }))
}
pub fn restore(doc: &mut Doc, key: &str) -> Result<(), DocError> {
    let r = record(doc);
    let ignored: Vec<Value> = parts(&r, "ignored").into_iter().filter(|x| s_of(x.get("key")) != key).collect();
    keep(doc, LABEL, json!({ "files": parts(&r, "files"), "ignored": ignored }))
}
