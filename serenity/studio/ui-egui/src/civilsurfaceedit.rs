//! Editing the existing ground (`surface-edit.js`, 0.13.1 s-2582) as the `civil.surfaceedit` command:
//!
//! `civil.surfaceedit` {name: JSON `{boundary?: {insert?: {k, u?} | move?: {i, x, y} | remove?: i}}` |
//!   `{edit?: edit}` | `{clear?: "edits" | "boundary"}` | `{}`} → edits the surface's boundary or appends a TIN edit
//!   (added / removed point, deleted triangle or line, flipped edge), one undo step each; a bad boundary change is refused.

use cc_civil::geo::{P2, read_p2s};
use cc_civil::js::{J, arr};
use cc_civil::surface_edit as se;
use serde_json::Value;

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(serde_json::Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.surfaceedit: {e}"))
}
fn boundary_of(cv: &CivilView) -> Vec<P2> {
    cv.project.state.get("surface").and_then(|s| s.get("boundary")).map(|b| read_p2s(Some(b))).unwrap_or_default()
}

/// `civil.surfaceedit`.
pub fn surfaceedit_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(b) = v.get("boundary") {
        let cur = boundary_of(cv);
        if cur.len() < 3 {
            return Err("civil.surfaceedit: the project has no boundary (draw one first)".into());
        }
        let next: Vec<P2> = if let Some(ins) = b.get("insert") {
            let k = ins.get("k").and_then(Value::as_f64).ok_or("civil.surfaceedit: boundary.insert.k is required")?;
            let u = ins.get("u").and_then(Value::as_f64).unwrap_or(0.5);
            se::insert_vertex(&cur, k, u)
        } else if let Some(mv) = b.get("move") {
            let i = mv
                .get("i")
                .and_then(Value::as_f64)
                .filter(|x| *x >= 0.0)
                .and_then(cc_civil::js::usize_of)
                .ok_or("civil.surfaceedit: boundary.move.i is required")?;
            let x = mv.get("x").and_then(Value::as_f64).ok_or("civil.surfaceedit: boundary.move.x is required")?;
            let y = mv.get("y").and_then(Value::as_f64).ok_or("civil.surfaceedit: boundary.move.y is required")?;
            se::move_vertex(&cur, i, x, y).ok_or("civil.surfaceedit: the outline would cross itself")?
        } else if let Some(rm) = b.get("remove") {
            let i = rm.as_f64().filter(|x| *x >= 0.0).and_then(cc_civil::js::usize_of).ok_or("civil.surfaceedit: boundary.remove = i")?;
            se::remove_vertex(&cur, i).ok_or("civil.surfaceedit: the outline would cross itself or have fewer than 3 corners")?
        } else {
            return Err("civil.surfaceedit: boundary = {insert: {k, u?} | move: {i, x, y} | remove: i}".into());
        };
        let j = next.j();
        cv.project.change("Edit boundary", &mut |s: &mut Value| {
            if let Some(surf) = s.get_mut("surface").and_then(Value::as_object_mut) {
                surf.insert("boundary".into(), j.clone());
            }
        });
        cv.message = format!("boundary: {} corners", next.len());
        return Ok(());
    }
    if let Some(e) = v.get("edit") {
        let cleaned = se::clean_edits(Some(&Value::Array(vec![e.clone()])));
        let Some(first) = cleaned.first().cloned() else {
            return Err("civil.surfaceedit: the edit is not valid (see surface-edit.js: add, rm, tri, line, flip)".into());
        };
        cv.project.change("Edit surface", &mut |s: &mut Value| {
            if let Some(surf) = s.get_mut("surface").and_then(Value::as_object_mut) {
                let key = first.get("k").and_then(Value::as_str).unwrap_or("").to_string();
                match surf.get_mut("edits").and_then(Value::as_array_mut) {
                    Some(a) => a.push(first.clone()),
                    None => {
                        surf.insert("edits".into(), Value::Array(vec![first.clone()]));
                    }
                }
                let _ = key;
            }
        });
        cv.message = format!("surface edit added: {}", first.get("k").and_then(Value::as_str).unwrap_or(""));
        return Ok(());
    }
    if let Some(c) = v.get("clear") {
        let what = c.as_str().unwrap_or("");
        cv.project.change("Clear surface edits", &mut |s: &mut Value| {
            if let Some(surf) = s.get_mut("surface").and_then(Value::as_object_mut) {
                match what {
                    "edits" => {
                        surf.shift_remove("edits");
                    }
                    "boundary" => {
                        surf.insert("boundary".into(), Value::Null);
                    }
                    _ => {}
                }
            }
        });
        if what != "edits" && what != "boundary" {
            return Err("civil.surfaceedit: clear = edits | boundary".into());
        }
        cv.message = format!("surface {what} cleared");
        return Ok(());
    }
    let edits = arr(cv.project.state.get("surface").and_then(|s| s.get("edits"))).len();
    cv.message = format!("surface: boundary {} corners, {edits} edit(s)", boundary_of(cv).len());
    Ok(())
}
