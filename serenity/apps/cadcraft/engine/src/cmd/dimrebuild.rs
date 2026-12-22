//! dim-rebuild-cmd.js DIMREBUILD (CadCraft 0.14.0, MW.155): loose lines, arrow heads and numbers become dimensions
//! again. The finder is [`cc_cad_geom::dimrebuild`]; this module is what changes the drawing, and the command line:
//!
//! ```text
//! DIMREBUILD (DIMRB)   on the selection, or with none the whole current space (what is shown of it):
//!                      "3 found (2 linear, 1 radius), 1 doubtful."            or "No dimensions found …"
//!                      "The numbers are 10 × the drawn lengths. …"            when they are not the lengths
//!                      "The old numbers are 10 high; this style writes …"     when the style's text is far off
//!                      "  1. Linear · 80 · measured 80 · no extension lines"  one row per find, the doubt last
//!                      All without doubts, or Enter to leave the drawing as it is [All]
//!      All             every find that has no doubt becomes a dimension and its pieces are deleted; one undo step
//! ```
//!
//! [`scan_loose`], [`dim_for`] and [`apply_rebuild`] are the reference's functions of those names, for the window
//! too (`dim-rebuild-ui.js`, where finds are ticked one by one and the pieces can move to a layer that is off). Two
//! things the reference reaches from here are not in this tree, and are left out rather than guessed:
//!
//! * a dimension style by name (`dimstyles.js`: `styleOf(doc, name)`, `doc.current.dimstyle`): the new dimensions
//!   take the current settings (`doc.current.dim`), which is what the reference's command line does while the
//!   current style is Standard;

use std::collections::BTreeSet;

use cc_cad::entity::{Dim, Entity, Geo};
use cc_cad::{Doc, DocError, Obj, js};
use cc_cad_geom::dimrebuild::{Find, Found, Kind, Prefix, doubt_at, find_dimensions, to_precision};
use cc_cad_geom::dims::format_measure;
use cc_cad_geom::jsmath::JsMath;
use serde_json::Value;

use crate::engine::{Ctx, Opts, R, Reply, doc_err};

/// `scanLoose(doc, ids)`: the finds among these objects (`None`: the whole current space), looking only at what is
/// shown. The current dimension settings say how far an extension line starts from its point.
pub fn scan_loose(doc: &Doc, ids: Option<&[u64]>) -> Found {
    let list: Vec<&Entity> = match ids {
        Some(ids) => ids.iter().filter_map(|id| doc.get(*id)).filter(|e| doc.visible(e)).collect(),
        None => doc.entities().filter(|e| doc.visible(e)).collect(),
    };
    let st = &doc.current.dim;
    let exe = js::to_number_opt(st.get("exe"));
    // `st.exe > 0 ? (st.exo ?? 0) / st.exe : 0.5`
    let exo = match st.get("exo") {
        None | Some(Value::Null) => 0.0,
        Some(v) => js::to_number(v),
    };
    find_dimensions(&list, Some(if exe > 0.0 { exo / exe } else { 0.5 }))
}

/// Is the number what the dimension itself will say at this scale (to the digits written)?
fn same_number(f: &Find, scale: f64) -> bool {
    if f.kind == Kind::Angular {
        // an angle has no scale
        return f.value.is_some_and(|v| (v - f.measured).abs() <= 0.5001 * 10f64.jpow(-f64::from(f.decimals)) + 1e-9);
    }
    f.value.is_some_and(|v| (v - f.measured * scale).abs() <= 0.5001 * 10f64.jpow(-f64::from(f.decimals)) + 2e-4 * f.measured * scale)
}

/// `keepsText(f, scale)`: will this find keep the number as typed (an override) instead of measuring?
pub fn keeps_text(f: &Find, scale: f64) -> bool {
    if f.feet || !same_number(f, scale) {
        return true;
    }
    matches!(f.kind, Kind::Linear | Kind::Aligned) && f.prefix != Prefix::None
}

/// `x || 1` for a setting of the style.
fn or_one(v: Option<&Value>) -> f64 {
    if js::truthy(v) { js::to_number_opt(v) } else { 1.0 }
}

/// `dimFor(doc, f, { layer, scale })`: the dimension for a find: the current settings, with the scale factor,
/// decimals and comma the old number shows.
pub fn dim_for(doc: &Doc, f: &Find, layer: &str, scale: f64) -> Entity {
    let mut st: Obj = doc.current.dim.clone();
    let factor = if (scale - 1.0).abs() <= 5e-4 { 1.0 } else { scale };
    if (or_one(st.get("lfac")) - factor).abs() > 1e-9 {
        st.insert("lfac".into(), cc_cad::num(factor));
    }
    if f.comma {
        st.insert("dsep".into(), Value::String(",".into()));
    }
    let radial = matches!(f.kind, Kind::Radius | Kind::Diameter);
    let angular = f.kind == Kind::Angular;
    let text = if keeps_text(f, factor) { f.text.clone() } else { String::new() };
    // `(st.lunit ?? 2) === 2`
    let decimal = match st.get("lunit") {
        None | Some(Value::Null) => true,
        Some(v) => v.as_f64() == Some(2.0),
    };
    let measures = text.is_empty() && decimal && !angular;
    let dim = Dim {
        kind: Some(f.kind.as_str().into()),
        p1: Some(f.p1),
        p2: if radial { None } else { f.p2 },
        c: if radial || angular { f.c } else { None },
        loc: Some(f.loc),
        rot: if f.kind == Kind::Linear { f.rot } else { None },
        text: Some(text),
        st: Some(st),
        block: None,
    };
    let (lt, lw) = doc.current_style();
    let mut e = Entity {
        id: None,
        layer: Some(layer.to_string()),
        color: Some(doc.current.color.clone()),
        lt: lt.map(Some),
        lw: lw.map(Some),
        geo: Geo::Dim(dim),
        extra: Default::default(),
    };
    if angular && text_is_empty(&e) {
        // the angle style writes the digits the old number had; one it cannot match (minutes and seconds) keeps the text
        let shows = |e: &Entity| {
            let digits: String = format_measure(e, None).chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
            js::str_to_number(&digits.replacen(',', ".", 1))
        };
        let want = f.value.unwrap_or(f64::NAN);
        if !((shows(&e) - want).abs() < 1e-9) {
            if let Geo::Dim(d) = &mut e.geo
                && let Some(st) = &mut d.st
            {
                st.insert("adec".into(), Value::from(f.decimals));
            }
            if !((shows(&e) - want).abs() < 1e-9)
                && let Geo::Dim(d) = &mut e.geo
            {
                d.text = Some(f.text.clone());
            }
        }
        return e;
    }
    if measures {
        // what the dimension would say, as a number: `Number(formatMeasure(e).replace(/[^\d.,]/g, '').replace(',', '.'))`
        let digits: String = format_measure(&e, None).chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
        let shown = js::str_to_number(&digits.replacen(',', ".", 1));
        if !f.value.is_some_and(|v| (shown - v).abs() < 1e-9)
            && let Geo::Dim(d) = &mut e.geo
            && let Some(st) = &mut d.st
        {
            st.insert("dec".into(), Value::from(f.decimals));
        }
    }
    e
}

fn text_is_empty(e: &Entity) -> bool {
    matches!(&e.geo, Geo::Dim(d) if d.text.as_deref().is_none_or(str::is_empty))
}

/// `piecesLayer(f)`: the layer a find's loose pieces move to: the source's name (without a PDF import's `-TEXT` or
/// `-FILL`) with the catalog's " pieces" (`dimreb.layer.suffix`) added.
pub fn pieces_layer(f: &Find, suffix: &str) -> String {
    let name = f.layer.as_deref().filter(|l| !l.is_empty()).unwrap_or("0");
    let cut = name.len().checked_sub(5).filter(|at| {
        name.is_char_boundary(*at)
            && name.get(*at..).is_some_and(|tail| tail.eq_ignore_ascii_case("-TEXT") || tail.eq_ignore_ascii_case("-FILL"))
    });
    let base = cut.and_then(|at| name.get(..at)).unwrap_or(name);
    format!("{} {suffix}", js::slice16(base, 240))
}

/// What happens to the loose pieces of a find that becomes a dimension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pieces {
    Delete,
    /// to [`pieces_layer`], which is switched off
    Move,
}

/// The choices of [`apply_rebuild`] (`{ layer, scale, pieces }`).
#[derive(Clone, Debug)]
pub struct Apply {
    /// the layer of the new dimensions (`None`: the drawing's layer for dimensions, else the current layer)
    pub layer: Option<String>,
    /// numbers ÷ drawn lengths (`None`: the scale the finds agree on, else 1)
    pub scale: Option<f64>,
    pub pieces: Pieces,
    /// the catalog's `dimreb.layer.suffix`
    pub suffix: String,
}

/// What [`apply_rebuild`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub made: Vec<u64>,
    /// ticked finds left alone: a piece is on a locked layer (or is gone)
    pub locked: usize,
    pub removed: usize,
    pub moved: usize,
}

/// `applyRebuild(doc, result, { picked, layer, scale, pieces })`: make the ticked finds into dimensions and take their
/// pieces away (or move them to a layer that is off). One undo step. A find with a piece on a locked layer is left.
pub fn apply_rebuild(doc: &mut Doc, result: &Found, picked: &BTreeSet<usize>, opts: &Apply) -> Result<Applied, DocError> {
    let scale = opts.scale.unwrap_or_else(|| js::or(result.scale, 1.0));
    let mut take: Vec<usize> = Vec::new();
    let mut keep: BTreeSet<Option<u64>> = BTreeSet::new();
    let mut out = Applied::default();
    for (i, f) in result.finds.iter().enumerate() {
        let here = picked.contains(&i);
        let ok = here && f.pieces.iter().all(|id| id.and_then(|id| doc.get(id)).is_some_and(|e| doc.editable(e)));
        if ok {
            take.push(i);
            continue;
        }
        if here {
            out.locked = out.locked.saturating_add(1);
        }
        // what an unticked find is made of stays; one that only shares another's lines keeps just its own number
        if f.flags.shared {
            keep.insert(f.text_id);
        } else {
            keep.extend(f.pieces.iter().copied());
        }
    }
    if take.is_empty() {
        return Ok(out);
    }
    doc.change("DIMREBUILD", |doc| {
        let mut done: BTreeSet<Option<u64>> = BTreeSet::new();
        // `layer || layerForNew(doc, 'dimension')`: the layer the drawing keeps for dimensions (KINDLAYER), else the
        // current one; `Doc::add` makes a missing layer with the table's look
        let to = opts.layer.clone().unwrap_or_else(|| cc_cad::kindlayers::layer_for_new(doc, Some("dimension"), None));
        for f in take.iter().filter_map(|i| result.finds.get(*i)) {
            if let Some(id) = doc.add(dim_for(doc, f, &to, scale))?.id {
                out.made.push(id);
            }
            for piece in &f.pieces {
                if keep.contains(piece) || !done.insert(*piece) {
                    continue;
                }
                let Some(id) = *piece else { continue };
                match opts.pieces {
                    Pieces::Move => {
                        let name = pieces_layer(f, &opts.suffix);
                        let Some(mut e) = doc.get(id).cloned() else { continue };
                        if doc.layers.get(&name).is_none_or(|l| l.on) {
                            let mut off = Obj::new();
                            off.insert("on".into(), Value::Bool(false));
                            doc.set_layer(&name, &off, false)?;
                        }
                        e.layer = Some(name);
                        doc.update(id, e)?;
                        out.moved = out.moved.saturating_add(1);
                    }
                    Pieces::Delete => {
                        doc.remove(id)?;
                        out.removed = out.removed.saturating_add(1);
                    }
                }
            }
        }
        Ok(())
    })?;
    Ok(out)
}

/// `String(Number(v.toPrecision(p)))`.
fn short(v: f64, p: usize) -> String {
    js::num_to_string(to_precision(v, p))
}

/// `summary(result)`: "5 found (2 linear, …), 1 doubtful."
fn summary(c: &Ctx, result: &Found, scale: f64) -> String {
    if result.finds.is_empty() {
        return c.tv("dimreb.none", &[("looked", result.stats.looked.to_string())]);
    }
    let kinds: Vec<String> = Kind::ALL
        .into_iter()
        .filter(|k| result.stats.kind(*k) > 0)
        .map(|k| format!("{} {}", result.stats.kind(k), c.t(&format!("dimreb.kind.{}", k.as_str())).to_lowercase()))
        .collect();
    let doubtful = result.finds.iter().filter(|f| doubt_at(f, Some(scale)).is_some()).count();
    c.tv("dimreb.found", &[("n", result.finds.len().to_string()), ("kinds", kinds.join(", ")), ("doubtful", doubtful.to_string())])
}

/// `scaleWords(scale)`: said when the numbers are not the drawn lengths, else ''.
fn scale_words(c: &Ctx, scale: f64) -> String {
    if !(scale > 0.0) || (scale - 1.0).abs() <= 5e-4 {
        return String::new();
    }
    c.tv("dimreb.scale.note", &[("n", short(scale, 5))])
}

/// `sizeWords(doc, result)`: said when the style's text is far from the height of the old numbers (a page imported
/// at its paper size), else ''.
fn size_words(c: &Ctx, result: &Found) -> String {
    let mut hs: Vec<f64> = result.finds.iter().map(|f| f.text_height).collect();
    hs.sort_by(|a, b| a.partial_cmp(b).unwrap_or_else(|| a.is_nan().cmp(&b.is_nan())));
    let Some(h) = hs.get(hs.len() / 2).copied() else { return String::new() };
    let now = {
        let d = c.doc();
        js::to_number_opt(d.current.dim.get("txt")) * or_one(d.current.dim.get("scale"))
    };
    if h > 0.0 && now > 0.0 && (now / h > 1.6 || h / now > 1.6) {
        return c.tv("dimreb.size.note", &[("old", short(h, 3)), ("now", short(now, 3))]);
    }
    String::new()
}

/// `rowWords(f)`: "Linear · 80 · measured 80".
fn row_words(c: &Ctx, f: &Find) -> String {
    c.tv(
        "dimreb.row",
        &[
            ("kind", c.t(&format!("dimreb.kind.{}", f.kind.as_str()))),
            ("number", f.text.clone()),
            ("measured", format!("{}{}", short(f.measured, 6), if f.kind == Kind::Angular { "\u{B0}" } else { "" })),
        ],
    )
}

/// `madeWords(r)`: "2 dimensions made. 12 loose pieces deleted. 1 left alone: a piece is on a locked layer."
fn made_words(c: &Ctx, r: &Applied) -> String {
    let mut s = c.tv("dimreb.made", &[("n", r.made.len().to_string())]);
    let rest = if r.moved > 0 {
        Some(("dimreb.moved", r.moved))
    } else if r.removed > 0 {
        Some(("dimreb.removed", r.removed))
    } else {
        None
    };
    for (key, n) in rest.into_iter().chain((r.locked > 0).then_some(("dimreb.locked", r.locked))) {
        s.push(' ');
        s.push_str(&c.tv(key, &[("n", n.to_string())]));
    }
    s
}

/// DIMREBUILD: list what the selection (or the whole space) holds as loose dimensions; All makes every find without
/// a doubt into a dimension, Enter leaves the drawing as it is.
pub async fn dimrebuild(c: Ctx) -> R {
    let sel = c.sh().host.borrow().selection();
    let result = {
        let d = c.doc();
        scan_loose(&d, if sel.is_empty() { None } else { Some(sel.as_slice()) })
    };
    let scale = js::or(result.scale, 1.0);
    c.print(&summary(&c, &result, scale));
    if result.stats.capped {
        c.print(&c.tv("dimreb.capped", &[("n", result.stats.looked.to_string())]));
    }
    if result.finds.is_empty() {
        return Ok(());
    }
    for words in [scale_words(&c, scale), size_words(&c, &result)] {
        if !words.is_empty() {
            c.print(&words);
        }
    }
    for (i, f) in result.finds.iter().enumerate() {
        let doubt = f.doubt.map_or_else(String::new, |d| format!(" \u{B7} {}", c.t(&format!("dimreb.doubt.{}", d.key()))));
        c.print(&format!("  {}. {}{doubt}", i.saturating_add(1), row_words(&c, f)));
    }
    let options = vec![c.opt("A", &c.t("dimreb.opt.all"))];
    let k = c.keyword(c.t("dimreb.prompt"), Opts { options, none: true, ..Opts::default() }).await?;
    if !matches!(&k, Reply::Opt(s) | Reply::Str(s) if s == "A") {
        return Ok(());
    }
    let picked: BTreeSet<usize> = result.finds.iter().enumerate().filter(|(_, f)| f.doubt.is_none()).map(|(i, _)| i).collect();
    let opts = Apply { layer: None, scale: Some(scale), pieces: Pieces::Delete, suffix: c.t("dimreb.layer.suffix") };
    let done = {
        let mut d = c.sh().doc.borrow_mut();
        apply_rebuild(&mut d, &result, &picked, &opts).map_err(doc_err)
    };
    c.flush_notes();
    c.print(&made_words(&c, &done?));
    c.set_selection(&[]);
    Ok(())
}
