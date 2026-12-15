//! The corridor-object commands (`civil.corridor`): the corridor-objects.js actions on the project's corridors —
//! add / remove / rename / on / range / move — each one undo step through `cc_civil::corridor_objects` (the same model
//! the graded corridors use).

use cc_civil::corridor_objects as co;
use serde_json::Value;
use std::cell::Cell;

use crate::civilview::CivilView;

/// `civil.corridor`: JSON `{add:{alignment,name,from,to,end} | remove:{key} | rename:{key,name} | on:{key,on} |
/// range:{key,from,to} | move:{key,alignment}}` → the corridor-object action; one undo step.
pub fn corridor_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v: Value = if name.trim().is_empty() {
        serde_json::json!({})
    } else {
        serde_json::from_str(name).map_err(|e| format!("civil.corridor: {e}"))?
    };
    let seq = Cell::new(cv.project.state.get("seq").and_then(Value::as_f64).unwrap_or(1.0));
    let next = |prefix: &str| -> String {
        let s = seq.get();
        seq.set(s + 1.0);
        format!("{prefix}{}", cc_civil::js::num_to_string(s))
    };
    let s = serde_json::to_string(&v).unwrap_or_default();
    let mut said = String::new();
    let mut apply = |st: &mut Value| -> bool {
        if let Some(o) = v.get("add") {
            let al = o.get("alignment").and_then(Value::as_str).unwrap_or("");
            let mut opts = o.clone();
            if let Some(x) = opts.as_object_mut() {
                x.remove("alignment");
            }
            let id = co::add_corridor(st, al, &next, &opts);
            if let Some(id) = id {
                said = format!("corridor {id} added");
                return true;
            }
            return false;
        }
        if let Some(o) = v.get("remove") {
            let key = o.get("key").and_then(Value::as_str).unwrap_or("");
            let ok = co::remove_corridor(st, key);
            if ok {
                said = format!("corridor {key} removed");
            }
            return ok;
        }
        if let Some(o) = v.get("rename") {
            let key = o.get("key").and_then(Value::as_str).unwrap_or("");
            let nm = o.get("name").and_then(Value::as_str).unwrap_or("");
            let ok = co::rename_corridor(st, key, nm);
            if ok {
                said = format!("corridor {key} renamed");
            }
            return ok;
        }
        if let Some(o) = v.get("on") {
            let key = o.get("key").and_then(Value::as_str).unwrap_or("");
            let on = o.get("on").and_then(Value::as_bool).unwrap_or(true);
            let ok = co::set_corridor_on(st, key, on);
            if ok {
                said = format!("corridor {key} {}", if on { "on" } else { "off" });
            }
            return ok;
        }
        if let Some(o) = v.get("range") {
            let key = o.get("key").and_then(Value::as_str).unwrap_or("");
            let ok = co::set_corridor_range(st, key, o.get("from").and_then(Value::as_f64), o.get("to").and_then(Value::as_f64));
            if ok {
                said = format!("corridor {key} range set");
            }
            return ok;
        }
        if let Some(o) = v.get("move") {
            let key = o.get("key").and_then(Value::as_str).unwrap_or("");
            let al = o.get("alignment").and_then(Value::as_str).unwrap_or("");
            match co::move_corridor(st, key, al, &next) {
                Some(id) => {
                    said = format!("corridor {key} moved ({id})");
                    return true;
                }
                None => return false,
            }
        }
        false
    };
    let label = format!("corridor object {s}");
    let _ = &label;
    let ok = {
        let mut f = |st: &mut Value| {
            let _ = apply(st);
            st["seq"] = serde_json::json!(seq.get());
        };
        cv.project.change(&label, &mut f)
    };
    if !ok {
        return Err("civil.corridor: nothing changed".into());
    }
    cv.message = said;
    Ok(())
}
