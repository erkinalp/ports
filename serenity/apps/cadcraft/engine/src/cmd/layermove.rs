//! LAYMCH, COPYTOLAYER and LAYDUP (0.15.0 `layermove-cmds.js`); the work is [`cc_cad_geom::layermove`].
//!
//! ```text
//! LAYMCH (MOVETOLAYER)     select objects (or use the selection), then name the layer (or the start of its name),
//!                          pick an object on it (Object), type it in full (Name) or make a new one (NEW).
//! COPYTOLAYER              the same, but copies are put on the layer, in place; the copies end up selected.
//! LAYDUP (DUPLICATELAYER)  name a layer (Enter: the current one): it is copied with its settings and objects.
//! ```
//!
//! One undo step each. Not here: the Layers list's "Move to layer" dialog and rows (`layermove-ui.js`, `layerLines`),
//! and `moveToLayer`'s take-the-whole-group switch, which only add-ons use (this port has no object groups).

use cc_cad::js;
use cc_cad_geom::layermove::{MoveError, Moved, duplicate_layer, find_layer, layer_name_problem, move_to_layer};

use crate::engine::{Ctx, Opts, R, Reply, doc_err};

/// A typed answer, trimmed.
fn typed(r: &Reply) -> String {
    match r {
        Reply::Str(s) => js::trim(s).to_string(),
        _ => String::new(),
    }
}

/// The one layer whose name begins with `u` (upper case).
fn by_prefix(c: &Ctx, u: &str) -> Option<String> {
    let d = c.doc();
    let mut hits = d.layers.keys().filter(|k| k.to_uppercase().starts_with(u));
    let first = hits.next()?;
    hits.next().is_none().then(|| first.clone())
}

/// `askLayer`: the layer to use and whether to make it; None = Enter.
async fn ask_layer(c: &Ctx, prompt: &str) -> R<Option<(String, bool)>> {
    loop {
        let s = typed(&c.string(c.t(prompt), Opts::default()).await?);
        if s.is_empty() {
            return Ok(None);
        }
        let u = s.to_uppercase();
        if s == "?" {
            let names: Vec<String> = c.doc().layers.keys().cloned().collect();
            c.print(&names.join(", "));
            continue;
        }
        if u == "O" || u == "OBJECT" {
            let r = c.entity(c.t("cmd.laymch.pick"), Opts { none: true, ..Opts::default() }).await?;
            if let Reply::Pick { id, .. } = r {
                let layer = c.doc().get(id).map(|e| e.layer_str().to_string());
                if let Some(layer) = layer {
                    return Ok(Some((layer, false)));
                }
            }
            continue;
        }
        if u == "N" || u == "NAME" {
            let n = typed(&c.string(c.t("cmd.layer.name"), Opts::default()).await?);
            if n.is_empty() {
                continue;
            }
            let hit = find_layer(&c.doc(), &n);
            if let Some(hit) = hit {
                return Ok(Some((hit, false)));
            }
            c.print(&c.tv("cmd.layer.none", &[("layer", n)]));
            continue;
        }
        if u == "NEW" {
            let n = typed(&c.string(c.t("cmd.laymch.newname"), Opts::default()).await?);
            if n.is_empty() {
                continue;
            }
            if layer_name_problem(&n).is_some() {
                c.print(&c.tv("layermove.badname", &[("name", js::slice16(&n, 60))]));
                continue;
            }
            let found = find_layer(&c.doc(), &n);
            return Ok(Some((found.unwrap_or(n), true)));
        }
        let hit = find_layer(&c.doc(), &s).or_else(|| by_prefix(c, &u));
        if let Some(hit) = hit {
            return Ok(Some((hit, false)));
        }
        c.print(&c.tv("cmd.layer.none", &[("layer", js::slice16(&s, 60))]));
    }
}

/// `moveSaid(r, copy)`: the lines the command says.
fn said(c: &Ctx, r: &Moved, copy: bool) {
    let n = if copy { r.copied } else { r.moved };
    let layer = || ("layer", r.layer.clone());
    if n > 0 {
        c.print(&c.tv(if copy { "layermove.copied" } else { "layermove.moved" }, &[("n", n.to_string()), layer()]));
    } else if r.same > 0 && r.locked == 0 && r.held == 0 {
        c.print(&c.tv("layermove.same", &[layer()]));
    } else if r.locked == 0 && r.held == 0 {
        c.print(&c.t("layermove.nothing"));
    }
    if r.locked > 0 {
        c.print(&c.tv("layermove.locked", &[("n", r.locked.to_string())]));
    }
    if r.held > 0 {
        c.print(&c.tv("layermove.held", &[("n", r.held.to_string())]));
    }
}

/// `LAYMCH` (`MOVETOLAYER`), and with `copy` `COPYTOLAYER`.
pub async fn move_cmd(c: Ctx, copy: bool) -> R {
    let pre: Vec<u64> = {
        let d = c.doc();
        c.sh().host.borrow().selection().into_iter().filter(|id| d.get(*id).is_some()).collect()
    };
    let picked = c.select(Some(c.t(if copy { "cmd.copytolayer.select" } else { "cmd.laymch.select" })), false).await?;
    let (ids, lost) = {
        let d = c.doc();
        let ids: Vec<u64> = picked.0.iter().copied().filter(|id| d.get(*id).is_some()).collect();
        // "Select objects" takes what is not editable out of a selection made beforehand
        let lost = pre.iter().filter(|id| !picked.has(**id) && d.get(**id).is_some_and(|e| !d.editable(e))).count();
        (ids, lost)
    };
    if ids.is_empty() && lost == 0 {
        c.print(&c.t("cmd.laymch.none"));
        return Ok(());
    }
    let Some((name, create)) = ask_layer(&c, if copy { "cmd.copytolayer.target" } else { "cmd.laymch.target" }).await? else {
        return Ok(());
    };
    let label = c.t(if copy { "layermove.undo.copy" } else { "layermove.undo" });
    let done = move_to_layer(&mut c.sh().doc.borrow_mut(), &ids, &name, create, copy, &label);
    c.flush_notes();
    let mut r = match done {
        Ok(r) => r,
        Err(MoveError::NoLayer) => {
            c.print(&c.tv("cmd.layer.none", &[("layer", name)]));
            return Ok(());
        }
        Err(MoveError::BadName) => {
            c.print(&c.tv("layermove.badname", &[("name", js::slice16(&name, 60))]));
            return Ok(());
        }
        Err(MoveError::Doc(e)) => return Err(doc_err(e)),
    };
    r.locked = r.locked.saturating_add(lost);
    said(&c, &r, copy);
    if copy && !r.ids.is_empty() {
        c.set_selection(&r.ids);
    }
    Ok(())
}

/// `LAYDUP` (`DUPLICATELAYER`).
pub async fn laydup(c: Ctx) -> R {
    let s = typed(&c.string(c.t("cmd.laydup.which"), Opts::default()).await?);
    let from = if s.is_empty() { Some(c.doc().current.layer.clone()) } else { find_layer(&c.doc(), &s) };
    let none = || c.tv("cmd.layer.none", &[("layer", js::slice16(&s, 60))]);
    let Some(from) = from else {
        c.print(&none());
        return Ok(());
    };
    let word = c.t("layer.copy.word");
    let label = c.tv("layer.dup.undo", &[("name", from.clone())]);
    let done = duplicate_layer(&mut c.sh().doc.borrow_mut(), &from, &word, &label).map_err(doc_err)?;
    c.flush_notes();
    match done {
        Some((name, n)) => c.print(&c.tv("layer.dup.done", &[("name", name), ("from", from), ("n", n.to_string())])),
        None => c.print(&none()),
    }
    Ok(())
}
