//! CHPROP and CHANGE (0.15.0 `propcmds.js` `installProps`): properties at the command line, for scripts, routines and
//! assistants.
//!
//! ```text
//! CHPROP            select objects, then Color / LAyer / LType / ltScale / LWeight / Thickness / TRansparency
//!                   until Enter.
//! CHANGE (-CHANGE)  select objects, then P for the same.
//! ```
//!
//! CH stays PROPERTIES. Objects on locked layers are left as they were; the command is one undo step.
//!
//! A typed number here is a number or a fraction (`6-1/2`), and a thickness also takes feet and inches in a drawing
//! of that format. The reference also reads arithmetic and lengths with a unit (`450mm`); this port's command line
//! has no such reader.

use cc_cad::entity::{Color, Entity};
use cc_cad::{js, num};
use cc_cad_geom::linetypes::{LINEWEIGHTS, linetype_names};
use cc_cad_geom::units::parse_length;
use cc_cad_geom::vplayerovr::{ColorPick, parse_color};
use serde_json::Value;

use crate::cmd::layers::{lt_label, lw_label};
use crate::engine::{Ctx, Opts, R, Reply};

/// One change CHPROP makes to every chosen object.
#[derive(Clone, Debug, PartialEq)]
enum Change {
    Color(Color),
    Layer(String),
    /// None = by layer
    Lt(Option<String>),
    /// None = 1
    Lts(Option<f64>),
    /// None = by layer
    Lw(Option<f64>),
    /// None = no thickness
    Th(Option<f64>),
    /// None = by layer
    Tr(Option<Value>),
}

/// The kinds that have a thickness (`THICK_TYPES`).
const THICK_TYPES: [&str; 6] = ["line", "circle", "arc", "poly", "point", "text"];

fn keep(e: &mut Entity, key: &str, v: Option<Value>) {
    match v {
        Some(v) => {
            e.extra.insert(key.into(), v);
        }
        None => {
            e.extra.remove(key);
        }
    }
}

impl Change {
    /// The object changed; None when it is of a kind this change does not apply to.
    fn apply(&self, e: &Entity) -> Option<Entity> {
        if matches!(self, Change::Th(_)) && !THICK_TYPES.contains(&e.typ()) {
            return None;
        }
        let mut n = e.clone();
        match self {
            Change::Color(c) => n.color = Some(c.clone()),
            Change::Layer(l) => n.layer = Some(l.clone()),
            Change::Lt(v) => n.lt = v.clone().map(Some),
            Change::Lts(v) => keep(&mut n, "lts", v.map(num)),
            Change::Lw(v) => n.lw = v.map(Some),
            Change::Th(v) => keep(&mut n, "th", v.map(num)),
            Change::Tr(v) => keep(&mut n, "tr", v.clone()),
        }
        Some(n)
    }
}

/// `s` without a leading `_` (the English spelling of an option).
fn bare(s: &str) -> &str {
    s.strip_prefix('_').unwrap_or(s)
}

/// `s` without `suffix` (any case) and the spaces before it.
fn without_suffix<'a>(s: &'a str, suffix: &str) -> &'a str {
    s.len()
        .checked_sub(suffix.len())
        .and_then(|i| s.split_at_checked(i))
        .filter(|(_, tail)| tail.eq_ignore_ascii_case(suffix))
        .map_or(s, |(head, _)| head.trim_end_matches(js::is_ws))
}

/// A typed number or fraction (no feet or inch marks).
fn plain(s: &str) -> Option<f64> {
    parse_length(s, 2.0).filter(|v| v.is_finite())
}

fn read_lts(s: &str) -> Option<Option<f64>> {
    plain(s).filter(|v| *v > 0.0).map(|v| (v != 1.0).then_some(v))
}

/// A lineweight: ByLayer, ByBlock, Default, or 0 to 2.11 mm (the nearest standard one).
fn read_lw(s: &str) -> Option<Option<f64>> {
    let w = bare(s);
    if w.eq_ignore_ascii_case("bylayer") {
        return Some(None);
    }
    if w.eq_ignore_ascii_case("byblock") {
        return Some(Some(-2.0));
    }
    if w.eq_ignore_ascii_case("default") {
        return Some(Some(-3.0));
    }
    let n = js::str_to_number(without_suffix(w, "mm"));
    let (first, last) = (LINEWEIGHTS.first().copied()?, LINEWEIGHTS.last().copied()?);
    (n.is_finite() && n >= 0.0 && n <= last)
        .then(|| Some(LINEWEIGHTS.iter().fold(first, |b, x| if (x - n).abs() < (b - n).abs() { *x } else { b })))
}

/// A transparency: ByLayer, ByBlock, or 0 to 90 (percent).
fn read_tr(s: &str) -> Option<Option<Value>> {
    let w = bare(s);
    if w.eq_ignore_ascii_case("bylayer") {
        return Some(None);
    }
    if w.eq_ignore_ascii_case("byblock") {
        return Some(Some(Value::String("ByBlock".into())));
    }
    let n = js::str_to_number(without_suffix(w, "%"));
    (n.is_finite() && (0.0..=90.0).contains(&n)).then(|| Some(num(js::round(n))))
}

fn color_of(p: ColorPick) -> Color {
    match p {
        ColorPick::ByLayer => Color::Null,
        ColorPick::ByBlock => Color::Num(0.0),
        ColorPick::Index(n) => Color::Num(f64::from(n)),
        ColorPick::True(h) => Color::Str(h),
    }
}

/// The index colours' names in the app's language (`ACI_NAME_KEYS`).
fn aci_names(c: &Ctx) -> Vec<(u8, String)> {
    let keys = [
        "app.aci.red",
        "app.aci.yellow",
        "app.aci.green",
        "app.aci.cyan",
        "app.aci.blue",
        "app.aci.magenta",
        "app.ink_black_white",
        "app.aci.gray",
        "app.light_gray",
    ];
    (1u8..).zip(keys).map(|(i, k)| (i, c.t(k))).collect()
}

/// A value asked until it can be used; None = Enter (nothing changes). `bad` = the refusal's key and its variable;
/// `list` is what `?` prints.
async fn ask<T>(c: &Ctx, prompt: &str, read: impl Fn(&str) -> Option<T>, bad: (&str, &str), list: Option<&[String]>) -> R<Option<T>> {
    loop {
        let r = c.string(c.t(prompt), Opts::default()).await?;
        let s = match &r {
            Reply::Str(s) => js::trim(s),
            _ => "",
        };
        if s.is_empty() {
            return Ok(None);
        }
        if s == "?"
            && let Some(list) = list
        {
            c.print(&list.join(", "));
            continue;
        }
        if let Some(v) = read(s) {
            return Ok(Some(v));
        }
        c.print(&c.tv(bad.0, &[(bad.1, js::slice16(s, 60))]));
    }
}

async fn ask_color(c: &Ctx) -> R<Option<Color>> {
    let names = aci_names(c);
    let bad = ("cmd.vplayer.bad_color", "text");
    // "T" (Truecolor) asks for the true colour itself
    let first = |s: &str| {
        let w = bare(s);
        if w.eq_ignore_ascii_case("t") || w.eq_ignore_ascii_case("truecolor") {
            return Some(None);
        }
        parse_color(w, &names).map(Some)
    };
    match ask(c, "cmd.chprop.color", first, bad, None).await? {
        None => Ok(None),
        Some(Some(p)) => Ok(Some(color_of(p))),
        Some(None) => {
            let rgb = |s: &str| parse_color(s, &names).filter(|p| matches!(p, ColorPick::True(_)));
            Ok(ask(c, "cmd.chprop.rgb", rgb, bad, None).await?.map(color_of))
        }
    }
}

/// Ask the value of option `key` (`CHANGES`).
async fn ask_change(c: &Ctx, key: &str) -> R<Option<Change>> {
    Ok(match key {
        "C" => ask_color(c).await?.map(Change::Color),
        "LA" => {
            let names: Vec<String> = c.doc().layers.keys().cloned().collect();
            let read = |s: &str| names.iter().find(|n| n.to_uppercase() == s.to_uppercase()).cloned();
            ask(c, "cmd.chprop.layer", read, ("cmd.chprop.no_layer", "name"), Some(&names)).await?.map(Change::Layer)
        }
        "LT" => {
            let names = linetype_names(&c.doc());
            let read = |s: &str| {
                let w = bare(s);
                if w.eq_ignore_ascii_case("bylayer") {
                    return Some(None);
                }
                if w.eq_ignore_ascii_case("byblock") {
                    return Some(Some("ByBlock".to_string()));
                }
                names.iter().find(|n| n.to_uppercase() == s.to_uppercase()).map(|n| Some(n.clone()))
            };
            let list: Vec<String> =
                ["ByLayer", "ByBlock"].into_iter().chain(names.iter().map(String::as_str)).map(|n| lt_label(c, Some(n))).collect();
            ask(c, "cmd.chprop.lt", read, ("cmd.linetype.unknown", "name"), Some(&list)).await?.map(Change::Lt)
        }
        "S" => ask(c, "cmd.chprop.lts", read_lts, ("cmd.ltscale.positive", "text"), None).await?.map(Change::Lts),
        "LW" => {
            let mut list = vec![lw_label(c, None), lw_label(c, Some(-2.0)), lw_label(c, Some(-3.0))];
            list.extend(LINEWEIGHTS.iter().map(|w| js::num_to_string(*w)));
            ask(c, "cmd.chprop.lw", read_lw, ("cmd.lweight.unknown", "value"), Some(&list)).await?.map(Change::Lw)
        }
        "T" => {
            let lunits = c.sh().lunits();
            let read = |s: &str| parse_length(s, lunits).filter(|v| v.is_finite());
            ask(c, "cmd.chprop.thickness", read, ("cmd.chprop.bad_thickness", "text"), None)
                .await?
                .map(|v| Change::Th((v != 0.0).then_some(v)))
        }
        "TR" => ask(c, "cmd.chprop.tr", read_tr, ("cmd.vplayer.bad_tr", "text"), None).await?.map(Change::Tr),
        _ => None,
    })
}

/// The objects to change: the selection without what is on a locked layer (said). Fixed here, so moving them onto a
/// locked layer does not stop the next option.
async fn changeable(c: &Ctx) -> R<Vec<u64>> {
    let locked = |id: u64| {
        let d = c.doc();
        d.get(id).is_some_and(|e| !d.editable(e))
    };
    // "Select objects" takes these out of a selection made beforehand
    let before = c.sh().host.borrow().selection();
    let mut n = before.into_iter().filter(|id| locked(*id)).count();
    let picked = c.select(None, false).await?;
    let ids: Vec<u64> = {
        let d = c.doc();
        picked.0.iter().copied().filter(|id| d.get(*id).is_some_and(|e| d.editable(e))).collect()
    };
    n = n.saturating_add(picked.0.iter().filter(|id| locked(**id)).count());
    if n > 0 {
        c.print(&c.tv("props.locked", &[("n", n.to_string())]));
    }
    Ok(ids)
}

async fn property_loop(c: &Ctx, ids: &[u64]) -> R {
    let options: Vec<_> =
        [("C", "Color"), ("LA", "LAyer"), ("LT", "LType"), ("S", "ltScale"), ("LW", "LWeight"), ("T", "Thickness"), ("TR", "TRansparency")]
            .iter()
            .map(|(k, l)| c.opt(k, l))
            .collect();
    loop {
        let k = c.keyword(c.t("cmd.chprop.ask"), Opts { options: options.clone(), none: true, ..Opts::default() }).await?;
        let Reply::Opt(k) = k else { return Ok(()) };
        let Some(change) = ask_change(c, &k).await? else { continue };
        let skipped = c.change("CHPROP", |d| {
            let mut skipped = 0usize;
            for &id in ids {
                let Some(e) = d.get(id) else { continue };
                match change.apply(e) {
                    Some(n) => {
                        d.update(id, n)?;
                    }
                    None => skipped = skipped.saturating_add(1),
                }
            }
            Ok(skipped)
        })?;
        if skipped > 0 {
            c.print(&c.tv("cmd.chprop.no_thickness", &[("n", skipped.to_string())]));
        }
    }
}

/// `CHPROP`.
pub async fn chprop(c: Ctx) -> R {
    let ids = changeable(&c).await?;
    if !ids.is_empty() {
        property_loop(&c, &ids).await?;
    }
    Ok(())
}

/// `CHANGE` (`-CHANGE`).
pub async fn change(c: Ctx) -> R {
    let ids = changeable(&c).await?;
    if ids.is_empty() {
        return Ok(());
    }
    let options = vec![c.opt("P", "Properties")];
    let k = c.keyword(c.t("cmd.change.ask"), Opts { options, none: true, ..Opts::default() }).await?;
    if k.option() == Some("P") {
        property_loop(&c, &ids).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Expected values from reading `propcmds.js` `CHANGES` and running its readers under Node (0.15.0).
    use super::*;

    #[test]
    fn typed_values() {
        assert_eq!(read_lw("0.3mm"), Some(Some(0.3)));
        assert_eq!(read_lw("0.27 MM"), Some(Some(0.25)));
        assert_eq!(read_lw("_ByBlock"), Some(Some(-2.0)));
        assert_eq!(read_lw("mm"), Some(Some(0.0)));
        for bad in ["2.12", "-0.1", "wide", "1,5", "é", "Infinity"] {
            assert_eq!(read_lw(bad), None, "{bad}");
        }
        assert_eq!(read_tr("50 %"), Some(Some(num(50.0))));
        assert_eq!(read_tr("12.5"), Some(Some(num(13.0))));
        assert_eq!(read_tr("0"), Some(Some(num(0.0))));
        for bad in ["91", "-1", "half", "1e999"] {
            assert_eq!(read_tr(bad), None, "{bad}");
        }
        assert_eq!(read_lts("1"), Some(None));
        assert_eq!(read_lts("6-1/2"), Some(Some(6.5)));
        for bad in ["0", "-2", "1/0", "x", "1e999"] {
            assert_eq!(read_lts(bad), None, "{bad}");
        }
    }
}
