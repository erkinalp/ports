//! Extra TIN surfaces (`extra-surfaces.js`, civilcraft#6) as the `civil.extrasurface` command:
//!
//! `civil.extrasurface` {name: JSON `{add?: [{name, pts, faces, from?}]}` | `{remove?: id}` |
//!   `{rename?: {id, name}}` | `{show?: {id, on}}` | `{ground?: id}` | `{}`} → adds extra surfaces (one undo step),
//!   removes / renames / shows one, makes one the existing ground (the old ground kept as an extra), or lists them.

use cc_civil::js::arr;
use serde_json::{Map, Value};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.extrasurface: {e}"))
}

/// `civil.extrasurface`.
pub fn extrasurface_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(add) = v.get("add") {
        let items = arr(Some(add));
        if items.is_empty() {
            return Err("civil.extrasurface: add = [{ name, pts, faces, from? }]".into());
        }
        let label = v.get("label").and_then(Value::as_str).unwrap_or("Add extra surfaces").to_string();
        let ids = cv.project.add_extra_surfaces(&label, items);
        if ids.is_empty() {
            return Err("civil.extrasurface: no surface was added (a TIN needs 3 points and a triangle within the limits)".into());
        }
        cv.message = format!("{} extra surface(s): {}", ids.len(), ids.join(", "));
        return Ok(());
    }
    if let Some(rm) = v.get("remove").and_then(Value::as_str) {
        if !cv.project.remove_extra_surface(rm) {
            return Err(format!("civil.extrasurface: no surface {rm}"));
        }
        cv.message = format!("surface {rm} removed");
        return Ok(());
    }
    if let Some(r) = v.get("rename") {
        let id = r.get("id").and_then(Value::as_str).ok_or("civil.extrasurface: rename.id is required")?;
        let nm = r.get("name").and_then(Value::as_str).ok_or("civil.extrasurface: rename.name is required")?;
        if !cv.project.rename_extra_surface(id, nm) {
            return Err(format!("civil.extrasurface: no surface {id} or an empty name"));
        }
        cv.message = format!("surface {id} renamed: {nm}");
        return Ok(());
    }
    if let Some(s) = v.get("show") {
        let id = s.get("id").and_then(Value::as_str).ok_or("civil.extrasurface: show.id is required")?;
        let on = s.get("on").and_then(Value::as_bool).unwrap_or(true);
        if !cv.project.show_extra_surface(id, on) {
            return Err(format!("civil.extrasurface: no surface {id}"));
        }
        cv.message = format!("surface {id} {}", if on { "shown" } else { "hidden" });
        return Ok(());
    }
    if let Some(g) = v.get("ground").and_then(Value::as_str) {
        if !cv.project.use_extra_as_ground(g) {
            return Err(format!("civil.extrasurface: no surface {g}"));
        }
        cv.message = format!("surface {g} is now the existing ground");
        return Ok(());
    }
    let list = cv.project.extra_list();
    if list.is_empty() {
        cv.message = "no extra surfaces".to_string();
        return Ok(());
    }
    cv.message = list
        .iter()
        .map(|m| {
            format!(
                "{} {} ({} pts, {} tris){}",
                m.get("id").and_then(Value::as_str).unwrap_or(""),
                m.get("name").and_then(Value::as_str).unwrap_or(""),
                m.get("nPts").and_then(Value::as_u64).unwrap_or(0),
                m.get("nTris").and_then(Value::as_u64).unwrap_or(0),
                if m.get("show") == Some(&Value::Bool(false)) { " hidden" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join(" | ");
    Ok(())
}
