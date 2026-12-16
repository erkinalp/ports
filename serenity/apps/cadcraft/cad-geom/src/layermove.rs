//! Moving and copying objects between layers, and duplicating a layer (0.15.0 `layermove.js` `findLayer`,
//! `layerNameProblem`, `moveToLayer`; `layernames.js` `copyLayerName`, `duplicateLayer`). The words are the caller's.

use cc_cad::entity::Entity;
use cc_cad::{Doc, DocError, MODEL, Obj, js};

/// The layer called `name` (case ignored), spelled as the drawing has it.
pub fn find_layer(doc: &Doc, name: &str) -> Option<String> {
    let s = js::trim(name);
    if doc.layers.contains_key(s) {
        return Some(s.to_string());
    }
    let u = s.to_uppercase();
    doc.layers.keys().find(|k| k.to_uppercase() == u).cloned()
}

/// Why a name cannot be a new layer's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    Long,
    Chars,
}

/// `layerNameProblem(name)`: empty, longer than 255 (UTF-16 units, as the reference counts), or holding one of
/// `< > / \ " : ; ? * | , = `` ` ``.
pub fn layer_name_problem(name: &str) -> Option<NameProblem> {
    let s = js::trim(name);
    if s.is_empty() {
        Some(NameProblem::Empty)
    } else if s.encode_utf16().count() > 255 {
        Some(NameProblem::Long)
    } else if s.contains(['<', '>', '/', '\\', '"', ':', ';', '?', '*', '|', ',', '=', '`']) {
        Some(NameProblem::Chars)
    } else {
        None
    }
}

/// What [`move_to_layer`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub moved: usize,
    pub copied: usize,
    /// left alone: on a locked layer
    pub locked: usize,
    /// left alone: on a layer that is off or frozen
    pub held: usize,
    /// already on the layer
    pub same: usize,
    /// the layer's name as the drawing has it (or will)
    pub layer: String,
    /// the objects moved, or the copies made
    pub ids: Vec<u64>,
    pub created: bool,
}

/// Why [`move_to_layer`] did not start.
#[derive(Clone, Debug, PartialEq)]
pub enum MoveError {
    /// no such layer, and `create` was not asked for
    NoLayer,
    /// `create` with a name that cannot be used
    BadName,
    Doc(DocError),
}

/// `moveToLayer(doc, ids, layer, { create, copy, label })`: put the objects of the open space on a layer, or with
/// `copy` put copies there, in place. Objects on a locked layer, or one that is off or frozen, stay and are counted.
/// Nothing to do starts no undo step; else one step, or part of the change that is open.
pub fn move_to_layer(doc: &mut Doc, ids: &[u64], layer: &str, create: bool, copy: bool, label: &str) -> Result<Moved, MoveError> {
    let given = js::trim(layer);
    let to = match find_layer(doc, given) {
        Some(t) => t,
        None if !create => return Err(MoveError::NoLayer),
        None if layer_name_problem(given).is_some() => return Err(MoveError::BadName),
        None => given.to_string(),
    };
    let mut out = Moved { layer: to.clone(), ..Moved::default() };
    let mut seen = std::collections::HashSet::new();
    let mut todo = Vec::new();
    for &id in ids {
        if !seen.insert(id) {
            continue;
        }
        let Some(e) = doc.get(id) else { continue };
        if !doc.editable(e) {
            if doc.layers.get(e.layer_str()).is_some_and(|l| l.locked) {
                out.locked = out.locked.saturating_add(1);
            } else {
                out.held = out.held.saturating_add(1);
            }
        } else if e.layer_str() == to && !copy {
            out.same = out.same.saturating_add(1);
        } else {
            todo.push(id);
        }
    }
    if todo.is_empty() {
        return Ok(out);
    }
    out.created = !doc.layers.contains_key(&to);
    doc.change(label, |d| {
        if out.created {
            d.set_layer(&to, &Obj::new(), false)?;
        }
        for &id in &todo {
            let Some(e) = d.get(id) else { continue };
            let mut n: Entity = e.clone();
            n.layer = Some(to.clone());
            if copy {
                n.id = None;
                n.extra.remove("id");
                out.ids.push(d.add_id(n)?);
                out.copied = out.copied.saturating_add(1);
            } else {
                d.update(id, n)?;
                out.ids.push(id);
                out.moved = out.moved.saturating_add(1);
            }
        }
        Ok(())
    })
    .map_err(MoveError::Doc)?;
    Ok(out)
}

/// `name` without a trailing " <word>" or " <word> (N)" (any case); `name` itself when nothing would be left.
fn without_copy_suffix<'a>(name: &'a str, word: &str) -> &'a str {
    let strip = |s: &'a str| -> Option<&'a str> {
        let n = word.chars().count();
        let at = s.char_indices().rev().nth(n.checked_sub(1)?)?.0;
        let (head, tail) = s.split_at_checked(at)?;
        let trimmed = head.trim_end_matches(js::is_ws);
        (tail.to_lowercase() == word.to_lowercase() && trimmed.len() < head.len()).then_some(trimmed)
    };
    let numbered = || -> Option<&'a str> {
        let body = name.strip_suffix(')')?;
        let head = body.trim_end_matches(|c: char| c.is_ascii_digit());
        if head.len() == body.len() {
            return None;
        }
        let head = head.strip_suffix('(')?;
        let trimmed = head.trim_end_matches(js::is_ws);
        if trimmed.len() < head.len() { strip(trimmed) } else { None }
    };
    match numbered().or_else(|| strip(name)) {
        Some(base) if !base.is_empty() => base,
        _ => name,
    }
}

/// `copyLayerName(name, names, word)`: "<name> copy", then "<name> copy (2)", "(3)" …; a copy of a copy is a copy
/// of the original. Names compare without case.
pub fn copy_layer_name<'a>(name: &str, names: impl Iterator<Item = &'a String>, word: &str) -> String {
    let have: std::collections::HashSet<String> = names.map(|n| n.to_lowercase()).collect();
    let first = format!("{} {word}", without_copy_suffix(name, word));
    let mut out = first.clone();
    let mut n = 2u64;
    while have.contains(&out.to_lowercase()) {
        out = format!("{first} ({n})");
        n = n.saturating_add(1);
    }
    out
}

/// `duplicateLayer(doc, name, { objects: true })`: the layer's settings and a copy of every object on it, in every
/// space, in place. One undo step. The on / frozen / locked states are set after the copy, so they never stop it.
/// → the new layer's name and how many objects were copied; None when there is no such layer.
pub fn duplicate_layer(doc: &mut Doc, name: &str, word: &str, label: &str) -> Result<Option<(String, usize)>, DocError> {
    let Some(from) = find_layer(doc, name) else { return Ok(None) };
    let Some(src) = doc.layers.get(&from).cloned() else { return Ok(None) };
    let to = copy_layer_name(&from, doc.layers.keys(), word);
    let mut copied = 0usize;
    doc.change(label, |d| {
        let mut state = d.layer_state();
        let mut new = src.clone();
        new.name = to.clone();
        (new.on, new.frozen, new.locked) = (true, false, false);
        state.list.push(new);
        d.set_layer_state(&state)?;
        let mut spaces = vec![MODEL];
        spaces.extend(d.layouts.iter().map(|l| l.space));
        for s in spaces {
            let on: Vec<Entity> = d.space_entities(s).filter(|e| e.layer_str() == from).cloned().collect();
            for mut e in on {
                e.layer = Some(to.clone());
                e.id = None;
                e.extra.remove("id");
                d.add_in_id(e, s)?;
                copied = copied.saturating_add(1);
            }
        }
        let mut state = d.layer_state();
        if let Some(l) = state.list.iter_mut().find(|l| l.name == to) {
            (l.on, l.frozen, l.locked) = (src.on, src.frozen, src.locked);
        }
        d.set_layer_state(&state)
    })?;
    Ok(Some((to, copied)))
}

#[cfg(test)]
mod tests {
    //! The cases of the reference's `tests/bin/test-cadcraft-layermove.mjs` (moveToLayer, Layer names), with its
    //! expected values; the hostile names are this port's.
    use super::*;
    use serde_json::json;

    #[test]
    fn copy_names() {
        let c = |name: &str, names: &[&str]| {
            let names: Vec<String> = names.iter().map(|s| (*s).to_string()).collect();
            copy_layer_name(name, names.iter(), "copy")
        };
        assert_eq!(c("X", &["0", "X"]), "X copy");
        assert_eq!(c("X", &["0", "X", "X copy"]), "X copy (2)");
        assert_eq!(c("X", &["0", "X", "X copy", "X copy (2)"]), "X copy (3)");
        assert_eq!(c("X copy", &["X", "X copy"]), "X copy (2)");
        assert_eq!(c("X copy (2)", &["X", "X copy", "X copy (2)"]), "X copy (3)");
        assert_eq!(c("x", &["x", "X COPY"]), "x copy (2)");
        assert_eq!(c("Walls", &["Walls", "Doors"]), "Walls copy");
        // the suffix needs a space before it, and something before that
        assert_eq!(c("Xcopy", &["Xcopy"]), "Xcopy copy");
        assert_eq!(c("copy", &["copy"]), "copy copy");
        assert_eq!(c("X copy ()", &[]), "X copy () copy");
        assert_eq!(c("é ß)", &[]), "é ß) copy");
        assert_eq!(c("Walls copy", &["Walls copy"]), "Walls copy (2)");
        let muros = ["Muros".to_string(), "Muros copia".to_string()];
        assert_eq!(copy_layer_name("Muros copia", muros.iter(), "copia"), "Muros copia (2)");
    }

    #[test]
    fn names_refused() {
        assert_eq!(layer_name_problem("  "), Some(NameProblem::Empty));
        assert_eq!(layer_name_problem(&"a".repeat(256)), Some(NameProblem::Long));
        assert_eq!(layer_name_problem(&"a".repeat(255)), None);
        for bad in ["bad:name", "a<b", "a`b", "a=b", "a,b", "a\\b"] {
            assert_eq!(layer_name_problem(bad), Some(NameProblem::Chars), "{bad}");
        }
    }

    fn drawing() -> Doc {
        let mut d = Doc::new();
        let line = |id: u64| json!({ "id": id, "type": "line", "layer": "0", "x1": 0, "y1": id, "x2": 1, "y2": id });
        d.load(&json!({ "layers": [{ "name": "0" }, { "name": "A" }, { "name": "B" }], "entities": [line(1), line(2), line(3)] }));
        d
    }
    fn layers(d: &Doc) -> Vec<String> {
        (1..=3).map(|i| d.get(i).map(|e| e.layer_str().to_string()).unwrap_or_default()).collect()
    }

    #[test]
    fn moving() {
        let mut d = drawing();
        let r = move_to_layer(&mut d, &[1, 2, 2, 99], "A", false, false, "x").expect("moved");
        assert_eq!((r.moved, d.undo_stack.len()), (2, 1));
        assert_eq!(layers(&d), ["A", "A", "0"]);
        d.undo();
        assert_eq!(layers(&d), ["0", "0", "0"]);
        d.redo();
        let same = move_to_layer(&mut d, &[1], "a", false, false, "x").expect("same");
        assert_eq!((same.moved, same.same, d.undo_stack.len()), (0, 1, 1));
        assert_eq!(move_to_layer(&mut d, &[3], "Nope", false, false, "x"), Err(MoveError::NoLayer));
        assert_eq!(move_to_layer(&mut d, &[3], "bad:name", true, false, "x"), Err(MoveError::BadName));
        let made = move_to_layer(&mut d, &[3], "Fresh", true, false, "x").expect("made");
        assert!(made.created && d.layers.contains_key("Fresh") && d.undo_stack.len() == 2);
        d.undo();
        assert!(!d.layers.contains_key("Fresh"));
        assert_eq!(layers(&d), ["A", "A", "0"]);
        d.change("lock", |d| d.set_layer("A", json!({ "locked": true }).as_object().expect("object"), false)).expect("locked");
        let lk = move_to_layer(&mut d, &[1, 3], "B", false, false, "x").expect("moved");
        assert_eq!((lk.moved, lk.locked), (1, 1));
        assert_eq!(layers(&d), ["A", "A", "B"]);
        d.change("off", |d| d.set_layer("B", json!({ "on": false }).as_object().expect("object"), false)).expect("off");
        assert_eq!(move_to_layer(&mut d, &[3], "0", false, false, "x").expect("held").held, 1);
    }

    #[test]
    fn copying_and_duplicating() {
        let mut d = drawing();
        let r = move_to_layer(&mut d, &[1, 2], "B", false, true, "x").expect("copied");
        assert_eq!((r.copied, r.ids.len()), (2, 2));
        assert_eq!(layers(&d), ["0", "0", "0"]);
        assert!(r.ids.iter().all(|i| d.get(*i).is_some_and(|e| e.layer_str() == "B")));
        d.change("lock", |d| {
            d.set_layer("B", json!({ "color": 1, "linetype": "DASHED", "plot": false, "locked": true }).as_object().expect("object"), false)
        })
        .expect("set");
        let depth = d.undo_stack.len();
        let made = duplicate_layer(&mut d, "b", "copy", "dup").expect("ok");
        assert_eq!(made, Some(("B copy".to_string(), 2)));
        let l = d.layers.get("B copy").expect("layer");
        assert!(l.locked && !l.plot && l.linetype == d.layers.get("B").expect("B").linetype);
        assert_eq!((d.count(), d.undo_stack.len()), (7, depth + 1));
        d.undo();
        assert!(!d.layers.contains_key("B copy"));
        assert_eq!(d.count(), 5);
        assert_eq!(duplicate_layer(&mut d, "Nope", "copy", "dup"), Ok(None));
    }
}
