//! QRCODE (`qr-cmd.js`, CadCraft 0.14.0, MW.32): a QR code for a text or a link, as geometry that plots, exports and
//! engraves. The encoder is [`cc_cad_geom::qrencode`].
//!
//! ```text
//! QRCODE   Text or link, then the options Ecc (L/M/Q/H), Size (the whole square, margin included), Module (one
//!          square), Margin (4 squares on/off), Outline (closed polylines instead of fills), Invert; then the insertion
//!          point (the lower-left corner) and the rotation angle, with a preview.
//! ```
//!
//! With a code selected, QRCODE opens it again with its values: same place, size and turn, new pattern, one undo step.
//!
//! What is made: an unnamed block (`*U<n>`) of one solid hatch per horizontal run of dark squares (or one closed
//! polyline per run), and one block reference to it on the current layer. The reference carries the recipe as extended
//! data `CADCRAFT_QR` (JSON, ASCII, 200 characters per string); another program sees a block of hatches. EXPLODE gives
//! plain hatches.
//!
//! Bounds: a recipe's text is read 2,000 characters at most (the reference's cut), a recipe read back from an object's
//! extended data [`MAX_RECIPE`] characters at most (the port's cap; the reference reads whatever is there), and a code
//! is at most 65 × 65 squares with the margin, so at most 2,145 runs.

use std::rc::Rc;

use cc_cad::entity::{Color, Entity, Geo, Hatch, Insert, Poly, Vertex};
use cc_cad::{Block, Doc, DocError, js};
use cc_cad_geom::jsmath::JsMath;
use cc_cad_geom::qrencode::{Code, ECCS, Ecc, Run, encode_qr, runs_of};
use cc_geom::P2;
use serde_json::{Map, Value};

use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::{Def, Opt};

/// The application name the recipe is kept under (`QR_APP`).
pub const QR_APP: &str = "CADCRAFT_QR";
/// Characters per extended data string.
const CHUNK: usize = 200;
/// Light squares round the code when the margin is on.
const MARGIN: usize = 4;
/// The most characters of a recipe [`qr_of`] reads from an object's extended data (the port's cap).
pub const MAX_RECIPE: usize = 65_536;
/// The most characters of text a recipe keeps (`text.slice(0, 2000)`).
const MAX_TEXT: usize = 2000;

/// A code's recipe (`{ v: 1, text, ecc, size, module, margin, outline, invert }`): `module` above zero is the side of
/// one square, else `size` is the side of the whole square, margin included.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub text: String,
    pub ecc: Ecc,
    pub size: f64,
    pub module: f64,
    pub margin: bool,
    pub outline: bool,
    pub invert: bool,
}

/// `defaultSpec()`.
pub fn default_spec() -> Spec {
    Spec { text: String::new(), ecc: Ecc::M, size: 30.0, module: 0.0, margin: true, outline: false, invert: false }
}

impl Spec {
    /// The recipe as the reference's plain object.
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("v".into(), Value::from(1));
        m.insert("text".into(), Value::String(self.text.clone()));
        m.insert("ecc".into(), Value::String(self.ecc.letter().into()));
        m.insert("size".into(), cc_cad::num(self.size));
        m.insert("module".into(), cc_cad::num(self.module));
        m.insert("margin".into(), Value::Bool(self.margin));
        m.insert("outline".into(), Value::Bool(self.outline));
        m.insert("invert".into(), Value::Bool(self.invert));
        Value::Object(m)
    }
}

/// Check a recipe (from a file or a command) → the clean recipe, or None (`cleanSpec`).
pub fn clean_spec(o: &Value) -> Option<Spec> {
    let o = o.as_object()?;
    let text = o.get("text")?.as_str()?;
    if text.is_empty() {
        return None;
    }
    let positive = |k: &str| o.get(k).and_then(Value::as_f64).filter(|v| v.is_finite() && *v > 0.0);
    let (size, module) = match (positive("module"), positive("size")) {
        (Some(m), _) => (0.0, m),
        (None, Some(s)) => (s, 0.0),
        (None, None) => return None,
    };
    Some(Spec {
        text: js::slice16(text, MAX_TEXT),
        ecc: o.get("ecc").and_then(Value::as_str).and_then(Ecc::from_letter).unwrap_or(Ecc::M),
        size,
        module,
        margin: o.get("margin") != Some(&Value::Bool(false)),
        outline: js::truthy(o.get("outline")),
        invert: js::truthy(o.get("invert")),
    })
}

/// `JSON.stringify` of a string, then every character outside printable ASCII as `\uXXXX` (`ascii`).
fn json_ascii_str(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ' '..='~' => out.push(ch),
            _ => {
                let mut units = [0u16; 2];
                for u in ch.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{u:04x}"));
                }
            }
        }
    }
    out.push('"');
}

/// The recipe as the text the reference stores: `ascii(JSON.stringify(s))`.
pub fn recipe_text(s: &Spec) -> String {
    let mut out = String::from("{\"v\":1,\"text\":");
    json_ascii_str(&s.text, &mut out);
    out.push_str(",\"ecc\":\"");
    out.push_str(s.ecc.letter());
    out.push_str("\",\"size\":");
    out.push_str(&js::num_to_string(s.size));
    out.push_str(",\"module\":");
    out.push_str(&js::num_to_string(s.module));
    for (k, v) in [("margin", s.margin), ("outline", s.outline), ("invert", s.invert)] {
        out.push_str(",\"");
        out.push_str(k);
        out.push_str("\":");
        out.push_str(if v { "true" } else { "false" });
    }
    out.push('}');
    out
}

/// The reference with the recipe (None takes it off): `withQr`.
pub fn with_qr(e: &Entity, s: Option<&Spec>) -> Entity {
    let mut xd = match e.extra.get("xd") {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    match s {
        Some(s) => {
            // the text is printable ASCII, so 200 bytes are 200 characters
            let text = recipe_text(s);
            let rows: Vec<Value> = text
                .as_bytes()
                .chunks(CHUNK)
                .map(|c| Value::Array(vec![Value::from(1000), Value::String(String::from_utf8_lossy(c).into_owned())]))
                .collect();
            xd.insert(QR_APP.into(), Value::Array(rows));
        }
        None => {
            xd.shift_remove(QR_APP);
        }
    }
    let mut o = e.clone();
    if xd.is_empty() {
        o.extra.shift_remove("xd");
    } else {
        o.extra.insert("xd".into(), Value::Object(xd));
    }
    o
}

/// The recipe a reference carries, or None (`qrOf`).
pub fn qr_of(e: &Entity) -> Option<Spec> {
    if !matches!(e.geo, Geo::Insert(_)) {
        return None;
    }
    let rows = e.extra.get("xd")?.get(QR_APP)?.as_array()?;
    let mut text = String::new();
    for r in rows {
        match r.get(1) {
            None | Some(Value::Null) => {}
            Some(Value::String(s)) => text.push_str(s),
            Some(v) => text.push_str(&js::to_js_string(v)),
        }
        if text.len() > MAX_RECIPE {
            return None;
        }
    }
    clean_spec(&serde_json::from_str::<Value>(&text).ok()?)
}

/// A recipe's code and its measures (`qrLayout`).
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub code: Code,
    /// squares per side of the code
    pub n: usize,
    /// the margin in squares
    pub m: usize,
    /// squares per side including the margin
    pub total: usize,
    /// one square's side
    pub module: f64,
    /// the side of everything
    pub whole: f64,
}

/// A count of squares (65 at most) as a number.
fn squares(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// The code for a recipe, or `Err(max)` when the text does not fit (`max` = the most bytes that do): `qrLayout`.
pub fn qr_layout(s: &Spec) -> Result<Layout, usize> {
    let code = encode_qr(&s.text, s.ecc, 0)?;
    let m = if s.margin { MARGIN } else { 0 };
    let n = code.size;
    let total = n.saturating_add(m.saturating_mul(2));
    let module = if s.module > 0.0 { s.module } else { s.size / squares(total) };
    Ok(Layout { code, n, m, total, module, whole: module * squares(total) })
}

/// The runs of squares to draw (margin included; Invert swaps dark and light over the whole square), `y` = 0 the top
/// row (`qrRuns`).
pub fn qr_runs(s: &Spec, l: &Layout) -> Vec<Run> {
    let total = l.total;
    let mut g = vec![0u8; total.saturating_mul(total)];
    for y in 0..l.n {
        for x in 0..l.n {
            let from = y.saturating_mul(l.n).saturating_add(x);
            let to = y.saturating_add(l.m).saturating_mul(total).saturating_add(x).saturating_add(l.m);
            if let (Some(v), Some(cell)) = (l.code.modules.get(from), g.get_mut(to)) {
                *cell = *v;
            }
        }
    }
    if s.invert {
        for c in &mut g {
            *c ^= 1;
        }
    }
    runs_of(&g, total)
}

/// The objects of a code with its lower-left corner at (`ox`, `oy`), turned by `rot` about it (layer 0 / ByBlock: for
/// a block, or the preview): `qrEntities`.
pub fn qr_entities(s: &Spec, l: &Layout, ox: f64, oy: f64, rot: f64) -> Vec<Entity> {
    let (c, sn) = (rot.jcos(), rot.jsin());
    let p = |x: f64, y: f64| (ox + x * c - y * sn, oy + x * sn + y * c);
    qr_runs(s, l)
        .into_iter()
        .map(|r| {
            let x0 = squares(r.x) * l.module;
            let x1 = squares(r.x.saturating_add(r.w)) * l.module;
            let y1 = squares(l.total.saturating_sub(r.y)) * l.module;
            let y0 = y1 - l.module;
            let (a, b, d, e) = (p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1));
            let geo = if s.outline {
                Geo::Poly(Poly { pts: [a, b, d, e].iter().map(|q| Vertex::new(q.0, q.1, 0.0)).collect(), closed: Some(true) })
            } else {
                Geo::Hatch(Hatch { loops: vec![vec![a.0, a.1, b.0, b.1, d.0, d.1, e.0, e.1, a.0, a.1]], solid: Some(true) })
            };
            Entity::with(geo, Some("0".into()), Some(Color::Num(0.0)))
        })
        .collect()
}

/// `num(n)`: six significant digits (`String(Number(Number(n).toPrecision(6)))`).
fn num(n: f64) -> String {
    js::num_to_string(js::str_to_number(&js::to_exponential(n, 5)))
}

fn yes_no(c: &Ctx, on: bool) -> String {
    c.t(if on { "opt.yes" } else { "opt.no" })
}

/// One line saying what the code is now (`qrLine`).
pub fn qr_line(c: &Ctx, s: &Spec) -> String {
    let size =
        if s.module > 0.0 { c.tv("qr.now.module", &[("module", num(s.module))]) } else { c.tv("qr.now.size", &[("size", num(s.size))]) };
    let info = match qr_layout(s) {
        Ok(l) => c.tv("qr.now.info", &[("version", l.code.version.to_string()), ("n", l.n.to_string()), ("whole", num(l.whole))]),
        Err(max) => c.tv("qr.toolong", &[("max", max.to_string())]),
    };
    let vars = [
        ("ecc", s.ecc.letter().to_string()),
        ("size", size),
        ("margin", yes_no(c, s.margin)),
        ("outline", yes_no(c, s.outline)),
        ("invert", yes_no(c, s.invert)),
        ("info", info),
    ];
    c.tv("qr.now", &vars)
}

/// The next free anonymous block name (`anonName`, arrays.js): `*U<n>`, one past the largest in use.
///
/// A name whose number is 2^53 or more is not counted. The reference counts in doubles, which stop moving there
/// (2^53 + 1 is 2^53): it answers such a drawing with a name past 2^53, and with a block named `*U9007199254740992`
/// its search never returns (measured under Node: stopped after 10 s).
pub fn anon_name(doc: &Doc) -> String {
    const SAFE: u64 = 1 << 53;
    let mut n: u64 = 0;
    for k in doc.blocks.keys() {
        let Some(digits) = k.strip_prefix("*U").or_else(|| k.strip_prefix("*u")) else { continue };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(v) = digits.parse::<u64>()
            && v < SAFE
        {
            n = n.max(v);
        }
    }
    loop {
        n = n.saturating_add(1);
        let name = format!("*U{n}");
        if !doc.blocks.contains_key(&name) || n == u64::MAX {
            return name;
        }
    }
}

/// Where a new code goes: its lower-left corner and its turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub x: f64,
    pub y: f64,
    pub rot: f64,
}

/// Inside a change: build (or rebuild) the block and the reference (`placeQr`). `at` places a new code; `e` is the
/// reference to change. `None` when the recipe's text does not fit.
pub fn place_qr(doc: &mut Doc, s: &Spec, at: At, e: Option<&Entity>) -> Result<Option<Entity>, DocError> {
    let Ok(l) = qr_layout(s) else { return Ok(None) };
    let ents = qr_entities(s, &l, 0.0, 0.0, 0.0);
    if let Some(e) = e {
        let (Geo::Insert(ins), Some(id)) = (&e.geo, e.id) else { return Ok(None) };
        let shared = !doc.blocks.contains_key(&ins.block) || doc.block_uses(&ins.block) > 1;
        let name = if shared { anon_name(doc) } else { ins.block.clone() };
        doc.define_block_owned(Block::new(&name, P2::new(0.0, 0.0), ents))?;
        let mut next = e.clone();
        if let Geo::Insert(i) = &mut next.geo {
            i.block = name;
        }
        let next = with_qr(&next, Some(s));
        let space = doc.space;
        return Ok(Some(doc.update_in(id, next, space)?.unwrap_or_else(|| e.clone())));
    }
    let name = anon_name(doc);
    doc.define_block_owned(Block::new(&name, P2::new(0.0, 0.0), ents))?;
    let ins = Insert {
        block: name,
        x: at.x,
        y: at.y,
        sx: Some(1.0),
        sy: Some(1.0),
        rot: Some(js::or(Some(at.rot), 0.0)),
        attrs: None,
        attloc: None,
        bp: None,
    };
    let new = Entity::with(Geo::Insert(ins), Some(doc.current.layer.clone()), Some(Color::Null));
    Ok(Some(doc.add(with_qr(&new, Some(s)))?))
}

/// Our own option words, shown as written (`O(key, label)`).
fn own(key: &str, label: String) -> Opt {
    Opt { key: key.into(), label: label.clone(), en: Some(label), hidden: false }
}

/// A typed answer as upper-case text (`kw`).
fn kw(r: &Reply) -> String {
    match r {
        Reply::Opt(k) | Reply::Str(k) => k.to_uppercase(),
        _ => String::new(),
    }
}

/// Does the recipe's text fit at its level? Else `Err(max)`.
fn fits(text: &str, ecc: Ecc) -> Result<(), usize> {
    encode_qr(text, ecc, 0).map(|_| ())
}

/// `QRCODE`.
pub async fn qrcode(c: Ctx) -> R {
    let memo = c.st().memo.qr.get_or_insert_with(default_spec).clone();
    let pre: Option<Entity> = {
        let d = c.doc();
        let sel = c.sh.host.borrow().selection();
        sel.into_iter().filter_map(|id| d.get(id)).find(|e| qr_of(e).is_some()).cloned()
    };
    let editing = pre.is_some();
    let mut s = match &pre {
        Some(e) => {
            if !c.doc().editable(e) {
                c.print(&c.t("qr.locked"));
                return Ok(());
            }
            qr_of(e).unwrap_or_else(default_spec)
        }
        None => Spec { text: String::new(), ..memo },
    };
    // the text
    loop {
        let opts = if s.text.is_empty() { Opts::default() } else { Opts { default: Some(Def::Str(s.text.clone())), ..Opts::default() } };
        let typed = match c.string(c.t("qr.prompt.text"), opts).await? {
            Reply::Str(t) => js::trim(&t).to_string(),
            _ => String::new(),
        };
        let v = if typed.is_empty() { s.text.clone() } else { typed };
        if v.is_empty() {
            c.print(&c.t("qr.empty"));
            continue;
        }
        if let Err(max) = fits(&v, s.ecc) {
            c.print(&c.tv("qr.toolong.chars", &[("n", v.len().to_string()), ("max", max.to_string())]));
            continue;
        }
        s.text = v;
        break;
    }
    // the options, then the place
    let options = |c: &Ctx| {
        vec![
            own("E", "Ecc".into()),
            own("S", c.t("qr.opt.size")),
            own("MO", c.t("qr.opt.module")),
            own("MA", c.t("qr.opt.margin")),
            own("O", c.t("qr.opt.outline")),
            own("I", c.t("qr.opt.invert")),
        ]
    };
    let mut at: Option<P2> = None;
    loop {
        c.print(&qr_line(&c, &s));
        let layout = qr_layout(&s).ok();
        let shown = s.clone();
        match &pre {
            Some(e) => {
                let (x, y, rot) = match &e.geo {
                    Geo::Insert(i) => (i.x, i.y, js::or(i.rot, 0.0)),
                    _ => (0.0, 0.0, 0.0),
                };
                c.preview(Some(Rc::new(move |_, _| layout.as_ref().map_or_else(Vec::new, |l| qr_entities(&shown, l, x, y, rot)))));
            }
            None => {
                c.preview(Some(Rc::new(move |_, cur| {
                    layout.as_ref().map_or_else(Vec::new, |l| qr_entities(&shown, l, cur.x, cur.y, 0.0))
                })));
            }
        }
        let prompt = c.t(if editing { "qr.prompt.edit" } else { "qr.prompt.point" });
        let r = c.point(prompt, Opts { options: options(&c), none: editing, ..Opts::default() }).await?;
        let o = match r {
            // Enter on an edit: take the values as they are
            Reply::Null => break,
            Reply::Point(p, _) => {
                if editing {
                    continue;
                }
                at = Some(p);
                break;
            }
            Reply::Opt(k) => k.to_uppercase(),
            _ => break,
        };
        match o.as_str() {
            "E" => {
                let opts = Opts {
                    options: ECCS.iter().map(|e| c.opt(e.letter(), e.letter())).collect(),
                    default: Some(Def::Str(s.ecc.letter().into())),
                    ..Opts::default()
                };
                if let Some(e) = Ecc::from_letter(&kw(&c.keyword(c.t("qr.ask.ecc"), opts).await?)) {
                    s.ecc = e;
                }
            }
            "S" | "MO" => {
                let whole = o == "S";
                let cur = if whole { s.size } else { s.module };
                let default = if cur != 0.0 && !cur.is_nan() { Some(Def::Num(cur)) } else { None };
                let prompt = c.t(if whole { "qr.ask.size" } else { "qr.ask.module" });
                match c.number(prompt, Opts { default, length: true, ..Opts::default() }).await? {
                    Reply::Num(v) if v.is_finite() && v > 0.0 => {
                        if whole {
                            s.size = v;
                            s.module = 0.0;
                        } else {
                            s.module = v;
                            s.size = 0.0;
                        }
                    }
                    _ => c.print(&c.t("qr.number")),
                }
            }
            "MA" => {
                s.margin = !s.margin;
                c.print(&c.t(if s.margin { "qr.margin.on" } else { "qr.margin.off" }));
            }
            "O" => {
                s.outline = !s.outline;
                c.print(&c.t(if s.outline { "qr.outline.on" } else { "qr.outline.off" }));
            }
            "I" => {
                s.invert = !s.invert;
                c.print(&c.t(if s.invert { "qr.invert.on" } else { "qr.invert.off" }));
            }
            _ => {}
        }
        // a recipe that does not fit any more (a longer text kept; a level that is too large) is told at once
        if let Err(max) = fits(&s.text, s.ecc) {
            c.print(&c.tv("qr.toolong.chars", &[("n", s.text.len().to_string()), ("max", max.to_string())]));
            s.ecc = ECCS.into_iter().find(|e| fits(&s.text, *e).is_ok()).unwrap_or(Ecc::L);
        }
    }
    let mut rot = 0.0;
    if let (false, Some(at)) = (editing, at) {
        let shown = s.clone();
        c.preview(Some(Rc::new(move |_, cur| {
            qr_layout(&shown).map_or_else(|_| Vec::new(), |l| qr_entities(&shown, &l, at.x, at.y, (cur.y - at.y).jatan2(cur.x - at.x)))
        })));
        let a = c.angle(c.t("qr.prompt.angle"), Opts { default: Some(Def::Num(0.0)), base: Some(at), ..Opts::default() }).await?;
        rot = match a {
            Reply::Num(a) if a.is_finite() => a,
            _ => 0.0,
        };
    }
    c.preview(None);
    let Some(clean) = clean_spec(&s.to_value()) else { return Ok(()) };
    if !editing && at.is_none() {
        return Ok(());
    }
    {
        let mut st = c.st();
        let kept = st.memo.qr.get_or_insert_with(default_spec);
        kept.ecc = clean.ecc;
        if clean.size != 0.0 {
            kept.size = clean.size;
        }
        kept.module = clean.module;
        kept.margin = clean.margin;
        kept.outline = clean.outline;
        kept.invert = clean.invert;
    }
    let place = At { x: at.map_or(0.0, |p| p.x), y: at.map_or(0.0, |p| p.y), rot };
    let made = c.change("QRCODE", |d| place_qr(d, &clean, place, pre.as_ref()))?;
    let Some(made) = made else {
        c.print(&c.t("qr.failed"));
        return Ok(());
    };
    if let Some(id) = made.id {
        c.set_selection(&[id]);
    }
    if let Ok(l) = qr_layout(&clean) {
        let vars = [("version", l.code.version.to_string()), ("n", l.n.to_string()), ("runs", qr_runs(&clean, &l).len().to_string())];
        c.print(&c.tv(if editing { "qr.changed" } else { "qr.made" }, &vars));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Expected values: the reference's `qr-cmd.js` run under Node (CadCraft 0.14.0).
    use super::*;
    use serde_json::json;

    fn spec(text: &str) -> Spec {
        Spec { text: text.into(), ..default_spec() }
    }

    #[test]
    fn a_recipe_is_cleaned_as_the_reference_cleans_it() {
        // cleanSpec({ text: 'a', size: 30 }) and friends
        assert_eq!(clean_spec(&json!({ "text": "a", "size": 30 })), Some(spec("a")));
        let both = clean_spec(&json!({ "text": "a", "size": 30, "module": 0.5, "ecc": "H", "margin": false, "outline": 1, "invert": "y" }));
        assert_eq!(both, Some(Spec { text: "a".into(), ecc: Ecc::H, size: 0.0, module: 0.5, margin: false, outline: true, invert: true }));
        // a level it does not know is M; a margin that is not exactly false is on
        let odd = clean_spec(&json!({ "text": "a", "size": 2, "ecc": "x", "margin": 0 })).expect("clean");
        assert_eq!((odd.ecc, odd.margin), (Ecc::M, true));
        for bad in [
            json!(null),
            json!("text"),
            json!({ "size": 30 }),
            json!({ "text": "", "size": 30 }),
            json!({ "text": 5, "size": 30 }),
            json!({ "text": "a" }),
            json!({ "text": "a", "size": 0, "module": -1 }),
            json!({ "text": "a", "size": "30" }),
        ] {
            assert_eq!(clean_spec(&bad), None, "{bad}");
        }
        let long = clean_spec(&json!({ "text": "x".repeat(5000), "size": 30 })).expect("clean");
        assert_eq!(long.text.len(), 2000, "the text is cut to 2,000 characters");
    }

    #[test]
    fn the_recipe_rides_on_the_reference_as_ascii_strings_of_200() {
        let e = Entity::from_value(
            &json!({ "type": "insert", "id": 7, "layer": "0", "block": "*U1", "x": 1, "y": 2, "xd": { "OTHER": [[1000, "kept"]] } }),
        );
        let s =
            Spec {
                text: "é \"q\" \\ ✓ 日本\n😀".into(), ecc: Ecc::Q, size: 0.0, module: 0.5, margin: false, outline: true, invert: false
            };
        let with = with_qr(&e, Some(&s));
        // withQr(e, s).xd from the reference
        assert_eq!(
            with.extra.get("xd"),
            Some(&json!({
                "OTHER": [[1000, "kept"]],
                "CADCRAFT_QR": [[1000, "{\"v\":1,\"text\":\"\\u00e9 \\\"q\\\" \\\\ \\u2713 \\u65e5\\u672c\\n\\ud83d\\ude00\",\"ecc\":\"Q\",\"size\":0,\"module\":0.5,\"margin\":false,\"outline\":true,\"invert\":false}"]]
            }))
        );
        assert_eq!(qr_of(&with), Some(s.clone()), "it reads back whole");
        // a long text is cut into strings of 200 characters
        let long = Spec { text: "a".repeat(450), ..default_spec() };
        let rows = with_qr(&e, Some(&long)).extra.get("xd").and_then(|x| x.get(QR_APP)).and_then(Value::as_array).cloned().expect("rows");
        let lens: Vec<usize> = rows.iter().map(|r| r.get(1).and_then(Value::as_str).map_or(0, str::len)).collect();
        assert_eq!(lens, [200, 200, 143]);
        assert_eq!(qr_of(&with_qr(&e, Some(&long))), Some(long));
        // taking it off keeps the other data; taking the last one off drops `xd`
        let off = with_qr(&with, None);
        assert_eq!(off.extra.get("xd"), Some(&json!({ "OTHER": [[1000, "kept"]] })));
        let bare = Entity::from_value(&json!({ "type": "insert", "id": 7, "layer": "0", "block": "*U1", "x": 1, "y": 2 }));
        assert!(with_qr(&with_qr(&bare, Some(&s)), None).extra.get("xd").is_none());
    }

    #[test]
    fn a_recipe_is_read_only_from_a_reference_and_only_when_it_is_whole() {
        let ins =
            |xd: Value| Entity::from_value(&json!({ "type": "insert", "id": 1, "layer": "0", "block": "B", "x": 0, "y": 0, "xd": xd }));
        assert_eq!(
            qr_of(&ins(json!({ "CADCRAFT_QR": [[1000, "{\"text\":\"a\","], [1000, "\"size\":3}"]] }))),
            Some(Spec { size: 3.0, ..spec("a") })
        );
        assert_eq!(qr_of(&ins(json!({ "CADCRAFT_QR": [[1000, "{\"text\":\"a\""]] }))), None, "not JSON");
        assert_eq!(qr_of(&ins(json!({ "CADCRAFT_QR": "x" }))), None);
        assert_eq!(qr_of(&ins(json!({ "CADCRAFT_QR": [[1000, "[1,2]"]] }))), None);
        assert_eq!(
            qr_of(&ins(json!({ "CADCRAFT_QR": [null, [1000], [1000, null], [1000, "{\"text\":\"a\",\"module\":1}"]] }))).map(|s| s.module),
            Some(1.0)
        );
        let line = Entity::from_value(
            &json!({ "type": "line", "id": 1, "layer": "0", "x1": 0, "y1": 0, "x2": 1, "y2": 0, "xd": { "CADCRAFT_QR": [[1000, "{\"text\":\"a\",\"size\":3}"]] } }),
        );
        assert_eq!(qr_of(&line), None, "only a block reference carries a code");
        // more than the port reads: refused, not parsed
        let rows: Vec<Value> = (0..400).map(|_| json!([1000, " ".repeat(200)])).collect();
        assert_eq!(qr_of(&ins(json!({ "CADCRAFT_QR": rows }))), None);
    }

    #[test]
    fn the_layout_the_runs_and_the_objects_of_a_code() {
        // qrLayout / qrRuns / qrEntities for 'HELLO' at the defaults (level M, whole square 30, margin on)
        let s = spec("HELLO");
        let l = qr_layout(&s).expect("fits");
        assert_eq!((l.n, l.m, l.total, l.code.version), (21, 4, 29, 1));
        assert!((l.module - 1.0344827586206897).abs() < 1e-12 && (l.whole - 30.0).abs() < 1e-12);
        let runs = qr_runs(&s, &l);
        assert_eq!(runs.len(), 114);
        assert_eq!(runs.first(), Some(&Run { x: 4, y: 4, w: 7 }));
        let ents = qr_entities(&s, &l, 0.0, 0.0, 0.0);
        assert_eq!(ents.len(), 114);
        let first = ents.first().expect("a hatch");
        assert_eq!((first.layer.as_deref(), first.color.clone()), (Some("0"), Some(Color::Num(0.0))));
        let Geo::Hatch(h) = &first.geo else { panic!("not a hatch") };
        assert_eq!(h.solid, Some(true));
        let want = [
            4.137931034482759,
            24.82758620689655,
            11.379310344827587,
            24.82758620689655,
            11.379310344827587,
            25.862068965517242,
            4.137931034482759,
            25.862068965517242,
            4.137931034482759,
            24.82758620689655,
        ];
        assert_eq!(h.loops.len(), 1);
        for (g, w) in h.loops[0].iter().zip(want) {
            assert!((g - w).abs() < 1e-12, "{:?}", h.loops[0]);
        }
        // no margin, inverted, as outlines, one square 2 wide, turned a quarter about (10, 20)
        let t = Spec { margin: false, invert: true, outline: true, module: 2.0, size: 0.0, ..spec("HELLO") };
        let lt = qr_layout(&t).expect("fits");
        assert_eq!((lt.total, lt.module, lt.whole), (21, 2.0, 42.0));
        let inverted = qr_runs(&t, &lt);
        assert_eq!((inverted.len(), inverted.first()), (105, Some(&Run { x: 7, y: 0, w: 1 })));
        let turned = qr_entities(&t, &lt, 10.0, 20.0, std::f64::consts::FRAC_PI_2);
        let Geo::Poly(p) = &turned[0].geo else { panic!("not a polyline") };
        assert_eq!(p.closed, Some(true));
        let want = [(-30.0, 34.0), (-30.0, 36.0), (-32.0, 36.0), (-32.0, 34.0)];
        for (g, w) in p.pts.iter().zip(want) {
            assert!((g.x - w.0).abs() < 1e-9 && (g.y - w.1).abs() < 1e-9 && g.bulge() == 0.0, "{:?}", p.pts);
        }
        // a text that does not fit at its level
        assert_eq!(qr_layout(&Spec { ecc: Ecc::H, ..spec(&"a".repeat(120)) }), Err(119));
    }

    #[test]
    fn six_significant_digits_as_the_reference_writes_them() {
        // String(Number(Number(n).toPrecision(6)))
        for (n, want) in [
            (30.0, "30"),
            (1.0344827586206897, "1.03448"),
            (0.5, "0.5"),
            (123456.7, "123457"),
            (1234567.0, "1234570"),
            (0.000012345678, "0.0000123457"),
            (0.0, "0"),
        ] {
            assert_eq!(num(n), want);
        }
    }

    #[test]
    fn the_next_unnamed_block_is_one_past_the_largest() {
        let mut d = Doc::new();
        assert_eq!(anon_name(&d), "*U1");
        d.load(&json!({ "layers": [{ "name": "0" }], "blocks": [
            { "name": "*U3", "entities": [] }, { "name": "*u7", "entities": [] }, { "name": "*U2x", "entities": [] }, { "name": "U9", "entities": [] },
            { "name": "*U99999999999999999999", "entities": [] }, { "name": "*U9007199254740993", "entities": [] }
        ] }));
        assert_eq!(anon_name(&d), "*U8", "a number of 2^53 or more is not counted");
        // the name the reference never returns from
        d.load(&json!({ "layers": [{ "name": "0" }], "blocks": [{ "name": "*U4", "entities": [] }, { "name": "*U9007199254740992", "entities": [] }] }));
        assert_eq!(anon_name(&d), "*U5");
    }
}
