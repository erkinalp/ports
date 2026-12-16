//! Moving and copying objects between layers (0.15.0 `layermove.js` `findLayer`,
//! `layerNameProblem`, `moveToLayer`). The words are the caller's.

use cc_cad::entity::Entity;
use cc_cad::{Doc, DocError, Obj, js};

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

#[cfg(test)]
mod tests {
    //! The cases of the reference's `tests/bin/test-cadcraft-layermove.mjs` (moveToLayer), with its
    //! expected values; the hostile names are this port's.
    use super::*;
    use serde_json::json;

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
    fn copying() {
        let mut d = drawing();
        let r = move_to_layer(&mut d, &[1, 2], "B", false, true, "x").expect("copied");
        assert_eq!((r.copied, r.ids.len()), (2, 2));
        assert_eq!(layers(&d), ["0", "0", "0"]);
        assert!(r.ids.iter().all(|i| d.get(*i).is_some_and(|e| e.layer_str() == "B")));
    }
}
