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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civilview::CivilView;
    use cc_civil::project::Project;
    use serde_json::json;

    fn view() -> CivilView {
        let mut cv = CivilView::new(Project::new(), "");
        cv.project.change("init", &mut |s| {
            s["seq"] = json!(30);
            s["alignments"] = json!([
                { "id": "a1", "name": "Main", "start": 0, "corridor": { "on": true, "from": 0, "to": 500 } },
                { "id": "a2", "name": "Side", "start": 0, "corridor": null }
            ]);
        });
        cv
    }
    fn corridors(cv: &CivilView, al: &str) -> serde_json::Value {
        cv.project.state["alignments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == json!(al))
            .and_then(|a| a.get("corridors"))
            .cloned()
            .unwrap_or(json!([]))
    }

    #[test]
    fn the_corridor_object_command_adds_renames_sets_ranges_and_moves() {
        let mut cv = view();
        // add: the id comes from seq (30) and the new corridor starts where the main one ends
        corridor_command(&mut cv, r#"{"add":{"alignment":"a1","name":"Second","end":1000}}"#).expect("add");
        assert!(cv.message.contains("cr30") && cv.message.contains("added"), "the message: {}", cv.message);
        let cs = corridors(&cv, "a1");
        assert_eq!(cs.as_array().map(Vec::len), Some(1));
        assert_eq!(cs[0]["id"], json!("cr30"));
        assert_eq!(cs[0]["from"], json!(500.0), "starts at the main corridor's end");
        assert_eq!(cs[0]["to"], json!(1000.0));
        assert_eq!(cv.project.state["seq"], json!(31.0), "the sequence advanced");
        // rename and the on switch
        corridor_command(&mut cv, r#"{"rename":{"key":"cr30","name":"East half"}}"#).expect("rename");
        assert_eq!(corridors(&cv, "a1")[0]["name"], json!("East half"));
        corridor_command(&mut cv, r#"{"on":{"key":"cr30","on":false}}"#).expect("on");
        assert_eq!(corridors(&cv, "a1")[0]["on"], json!(false));
        // range: the backwards range is refused (nothing changed)
        corridor_command(&mut cv, r#"{"range":{"key":"cr30","from":600,"to":1000}}"#).expect("range");
        assert_eq!(corridors(&cv, "a1")[0]["from"], json!(600.0));
        assert!(corridor_command(&mut cv, r#"{"range":{"key":"cr30","from":900,"to":800}}"#).is_err());
        assert!(cv.message.contains("cr30"), "the message stays: {}", cv.message);
        // move: a sub-corridor to another alignment keeps its id, in one undo step
        corridor_command(&mut cv, r#"{"move":{"key":"cr30","alignment":"a2"}}"#).expect("move");
        assert!(corridors(&cv, "a1").as_array().is_some_and(Vec::is_empty), "the old list goes");
        assert_eq!(corridors(&cv, "a2")[0]["id"], json!("cr30"), "the id stays");
        cv.project.undo();
        assert_eq!(corridors(&cv, "a1").as_array().map(Vec::len), Some(1), "one undo puts the corridor back");
        assert_eq!(corridors(&cv, "a2").as_array().map(Vec::len), Some(0));
        // move the alignment's own corridor: a new id, the merge order moves with it
        cv.project.change("ord", &mut |s| {
            s["merge"] = json!({ "order": { "a1": 1 }, "clips": [] });
        });
        corridor_command(&mut cv, r#"{"move":{"key":"a1","alignment":"a2"}}"#).expect("move main");
        assert!(cv.project.state["alignments"][0]["corridor"].is_null());
        let new = corridors(&cv, "a2")[0]["id"].as_str().unwrap().to_string();
        assert_ne!(new, "a1", "the main corridor gets a new id");
        assert_eq!(cv.project.state["merge"]["order"][&new], json!(1), "its merge order moved with it");
        assert!(cv.project.state["merge"]["order"].get("a1").is_none());
        // remove: a corridor that does not exist changes nothing → an error
        assert!(corridor_command(&mut cv, r#"{"remove":{"key":"a999"}}"#).is_err());
        corridor_command(&mut cv, &json!({ "remove": { "key": new } }).to_string()).expect("remove the moved main");
        assert!(cv.project.state["alignments"][0]["corridor"].is_null());
        assert!(cv.message.contains("removed"), "the message: {}", cv.message);
    }

    #[test]
    fn a_command_with_nothing_to_do_is_an_error() {
        let mut cv = view();
        let err = corridor_command(&mut cv, r#"{"rename":{"key":"cr999","name":"x"}}"#).unwrap_err();
        assert!(err.contains("nothing changed"), "the error: {err}");
        let err = corridor_command(&mut cv, "{}").unwrap_err();
        assert!(err.contains("nothing changed"));
        assert!(corridor_command(&mut cv, "not json").is_err(), "bad JSON is an error");
        // the sequence did not move on a failed action
        assert_eq!(cv.project.state["seq"], json!(30.0));
    }
}

/// The corridor-objects panel (`civil.corridor.panel`): the on-corridors as rows over `corridor_panel` (name, key, the
/// main / other flag, on, range, graded order, loops), with the on / off, remove and move-to-another-alignment buttons (each
/// through `civil.corridor`) and the target options of the selected corridor.
pub fn corridor_window(cv: &mut CivilView, ctx: &egui::Context, tk: &crate::theme::Tokens) {
    if !cv.corridor_panel_open {
        return;
    }
    let mut open = true;
    let junctions: Vec<Value> = Vec::new();
    let panel = cc_civil::corridor_objects::corridor_panel(&cv.project.state, &junctions);
    let rows = panel.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    let aligns: Vec<(String, String)> = cv
        .project
        .state
        .get("alignments")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| Some((x.get("id")?.as_str()?.to_string(), x.get("name").and_then(Value::as_str).unwrap_or("").to_string())))
                .collect()
        })
        .unwrap_or_default();
    let mut action: Option<String> = None;
    egui::Window::new("Corridors").open(&mut open).default_width(520.0).show(ctx, |ui| {
        ui.label(egui::RichText::new(format!("{} on-corridor(s)", rows.len())).small().color(tk.text_dim));
        egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
            for r in &rows {
                let key = r.get("key").and_then(Value::as_str).unwrap_or("").to_string();
                let on = r.get("on").and_then(Value::as_bool).unwrap_or(false);
                let main = r.get("main").and_then(Value::as_bool).unwrap_or(false);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(if main { "main" } else { "other" }).small().color(tk.text_dim));
                    ui.label(egui::RichText::new(format!("{key} · {}", r.get("name").and_then(Value::as_str).unwrap_or(""))).strong());
                    let from = r.get("from").and_then(Value::as_f64).map_or("start".to_string(), |v| cc_civil::js::to_fixed(v, 1));
                    let to = r.get("to").and_then(Value::as_f64).map_or("end".to_string(), |v| cc_civil::js::to_fixed(v, 1));
                    ui.label(format!("{from}..{to}"));
                    if let Some(o) = r.get("order").and_then(Value::as_u64) {
                        ui.label(egui::RichText::new(format!("#{}", o + 1)).small().color(tk.text_dim));
                    }
                    if ui.button(if on { "On" } else { "Off" }).clicked() {
                        action = Some(serde_json::json!({ "on": { "key": key, "on": !on } }).to_string());
                    }
                    if let Some(other) = aligns.iter().find(|(id, _)| *id != r.get("alignment").and_then(Value::as_str).unwrap_or("")) {
                        if ui.button("Move").clicked() {
                            action = Some(serde_json::json!({ "move": { "key": key, "alignment": other.0 } }).to_string());
                        }
                    }
                    if ui.button("Remove").clicked() {
                        action = Some(serde_json::json!({ "remove": { "key": key } }).to_string());
                    }
                });
                let loops = r.get("loops").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
                if loops > 0 {
                    ui.label(egui::RichText::new(format!("  target loop ({loops})")).small().color(tk.text_dim));
                }
                let opts = cc_civil::corridor_objects::corridor_target_options(&cv.project.state, &key);
                if !opts.is_empty() {
                    ui.label(
                        egui::RichText::new(format!(
                            "  targets: {}",
                            opts.iter().filter_map(|o| o.get("key").and_then(Value::as_str)).collect::<Vec<_>>().join(", ")
                        ))
                        .small()
                        .color(tk.text_dim),
                    );
                }
            }
        });
        ui.separator();
        if ui.button("Add corridor").clicked() {
            if let Some((id, _)) = aligns.first() {
                action = Some(serde_json::json!({ "add": { "alignment": id, "name": "Corridor" } }).to_string());
            }
        }
        if let Some(a) = &action {
            match corridor_command(cv, a) {
                Ok(()) => {}
                Err(e) => cv.message = e,
            }
        }
        if !cv.message.is_empty() {
            ui.label(egui::RichText::new(&cv.message).small().color(tk.text_dim));
        }
    });
    if !open {
        cv.corridor_panel_open = false;
    }
}
