//! conn-templates.js — a connection's settings kept under a name (0.14 MW.502). No DOM. Millimeters.
//!
//! A template is `{ name, type, params }`: every number and choice of one connection type (the parameters the type's
//! defaults name; typed forces are not kept). Lists hold them: the project's (`model.state.connTemplates`, saved with
//! the file and undoable) and the person's own on this computer (a host's storage). Using a template copies the numbers
//! then fits them to the members at a joint; an end plate's width, bolt gauge and column stiffeners are fitted.

use crate::connections::{defaults_of, find_joints, max_stiff_clip, stiff_full};
use crate::js::{round, string_of, to_number, truthy};
use crate::profiles::get_profile_str;
use crate::state::Mem;
use crate::store::State;
use serde_json::{Map, Value, json};

pub const TEMPLATE_FORMAT: &str = "detailcraft-connection-templates";
pub const LOCAL_KEY: &str = "detailcraft.connection-templates";
pub const MAX_TEMPLATES: usize = 500;
pub const NAME_MAX: usize = 40;
const TOL: f64 = 1e-6;

fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0
}
fn text(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(v) => crate::js::to_js_string(v),
    };
    let cleaned: String = s.chars().filter(|c| !(*c <= '\u{1f}' || *c == '\u{7f}')).collect();
    crate::js::slice16(cleaned.trim(), max)
}
/// One template (untrusted): its type must be one with defaults; only the parameter names of those defaults are kept,
/// numbers 0–10000. None if unusable.
pub fn clean_template(x: &Value) -> Option<Value> {
    if !x.is_object() {
        return None;
    }
    let ty = x.get("type").and_then(Value::as_str)?;
    let base = defaults_of(ty)?;
    let name = text(x.get("name"), NAME_MAX);
    if name.is_empty() {
        return None;
    }
    let base_m = base.as_object()?;
    let p_in = x.get("params");
    let mut params = Map::new();
    for (k, b) in base_m {
        let v = p_in.and_then(|p| p.get(k));
        if let Some(bn) = b.as_f64() {
            let n = v.map(to_number);
            let ok = match (v, n) {
                (Some(Value::Null), _) | (None, _) => false,
                (Some(Value::String(s)), _) if s.is_empty() => false,
                (_, Some(n)) => n.is_finite() && (0.0..=10000.0).contains(&n),
                _ => false,
            };
            params.insert(k.clone(), if ok { json!(r3(n.unwrap_or(bn))) } else { json!(bn) });
        } else {
            let dv = b.as_str().unwrap_or("");
            let raw = match v {
                None => dv.to_string(),
                Some(v) => text(Some(v), 30),
            };
            let chosen = if raw.is_empty() { dv.to_string() } else { raw };
            params.insert(k.clone(), json!(chosen));
        }
    }
    Some(json!({ "name": name, "type": ty, "params": Value::Object(params) }))
}
/// `templateFromConn(conn, name)`.
pub fn template_from_conn(conn: &Value, name: &str) -> Option<Value> {
    clean_template(
        &json!({ "name": name, "type": conn.get("type").cloned().unwrap_or(Value::Null), "params": conn.get("params").cloned().unwrap_or(json!({})) }),
    )
}
/// `withTemplate(list, tpl)`: a template of the same type and name is replaced, else it is added.
pub fn with_template(list: &Value, tpl: &Value) -> Value {
    let mut out: Vec<Value> = list.as_array().cloned().unwrap_or_default();
    let ty = tpl.get("type").and_then(Value::as_str).unwrap_or("");
    let name = tpl.get("name").and_then(Value::as_str).unwrap_or("").to_lowercase();
    let mut found: Option<usize> = None;
    for (i, x) in out.iter().enumerate() {
        let lower = x.get("name").and_then(Value::as_str).unwrap_or("").to_lowercase();
        if x.get("type").and_then(Value::as_str) == Some(ty) && lower == name {
            found = Some(i);
            break;
        }
    }
    out = out
        .into_iter()
        .map(|x| {
            let mut o = x.as_object().cloned().unwrap_or_default();
            let p = o.get("params").cloned().unwrap_or(json!({}));
            o.insert("params".into(), p);
            Value::Object(o)
        })
        .collect();
    if let Some(i) = found
        && let Some(old) = out.get(i).cloned()
    {
        let mut merged = tpl.as_object().cloned().unwrap_or_default();
        if let Some(id) = old.get("id") {
            merged.insert("id".into(), id.clone());
        }
        if let Some(slot) = out.get_mut(i) {
            *slot = Value::Object(merged);
        }
    } else {
        out.push(tpl.clone());
    }
    out.truncate(MAX_TEMPLATES);
    Value::Array(out)
}
/// `templateFileText(list)`.
pub fn template_file_text(list: &Value) -> String {
    let tpls: Vec<Value> = list
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let mut m = Map::new();
            m.insert("name".into(), t.get("name").cloned().unwrap_or(Value::Null));
            m.insert("type".into(), t.get("type").cloned().unwrap_or(Value::Null));
            m.insert("params".into(), t.get("params").cloned().unwrap_or(json!({})));
            Value::Object(m)
        })
        .collect();
    let mut root = Map::new();
    root.insert("format".into(), json!(TEMPLATE_FORMAT));
    root.insert("version".into(), json!(1));
    root.insert("templates".into(), Value::Array(tpls));
    crate::js::stringify_indent(&Value::Object(root), 1)
}
/// `readTemplateFile(src)` → `(list, dropped)` or an error code (`json`, `format`, `version`).
pub fn read_template_file(src: &str) -> Result<(Vec<Value>, usize), String> {
    let j: Value = serde_json::from_str(src).map_err(|_| "json".to_string())?;
    if j.get("format").and_then(Value::as_str) != Some(TEMPLATE_FORMAT) || !j.get("templates").is_some_and(Value::is_array) {
        return Err("format".into());
    }
    let ver = j.get("version").map(to_number).unwrap_or(f64::NAN);
    if !(ver <= 1.0) {
        return Err("version".into());
    }
    let mut list = Value::Array(Vec::new());
    let mut dropped = 0usize;
    if let Some(a) = j.get("templates").and_then(Value::as_array) {
        for x in a.iter().take(MAX_TEMPLATES) {
            match clean_template(x) {
                Some(c) => list = with_template(&list, &c),
                None => dropped += 1,
            }
        }
    }
    Ok((list.as_array().cloned().unwrap_or_default(), dropped))
}
/// `readLocal(storage)` with a host's getter.
pub fn read_local(get: &dyn Fn(&str) -> Option<String>) -> Vec<Value> {
    match get(LOCAL_KEY).and_then(|s| read_template_file(&s).ok()) {
        Some((list, _)) => list,
        None => Vec::new(),
    }
}
/// `writeLocal(storage, list)` with a host's setter (returns whether it was kept).
pub fn write_local(set: &dyn Fn(&str, &str) -> bool, list: &Value) -> bool {
    set(LOCAL_KEY, &template_file_text(list))
}

/// `fitEndPlate(state, conn, params)` → `{ params, changes, skip }`.
pub fn fit_end_plate(state: &State, conn: &Value, params: &Value) -> Value {
    let mut p = params.as_object().cloned().unwrap_or_default();
    let mut changes: Vec<Value> = Vec::new();
    let ms: Vec<Mem> = state.list("members").iter().map(Mem::from_value).collect();
    let beam_id = conn.get("beam").and_then(Value::as_str).unwrap_or("");
    let col_id = conn.get("column").and_then(Value::as_str).unwrap_or("");
    let (Some(b), Some(c)) = (ms.iter().find(|m| m.id == beam_id), ms.iter().find(|m| m.id == col_id)) else {
        return json!({ "params": Value::Object(p), "changes": changes, "skip": "missing" });
    };
    let custom = crate::js::arr(state.get("profiles"));
    let Some(cp) = get_profile_str(c.profile.as_str(), custom) else {
        return json!({ "params": Value::Object(p), "changes": changes, "skip": "not-i" });
    };
    let Some(bp) = get_profile_str(b.profile.as_str(), custom) else {
        return json!({ "params": Value::Object(p), "changes": changes, "skip": "not-i" });
    };
    if cp.kind != "I" || bp.kind != "I" {
        return json!({ "params": Value::Object(p), "changes": changes, "skip": "not-i" });
    }
    let end = conn.get("end").and_then(Value::as_str).unwrap_or("");
    let joints = find_joints(&ms);
    let on_web = joints.iter().find(|j| j.beam == beam_id && j.end == end).is_some_and(|j| j.face == "web");
    let set = |key: &str, to: f64, why: &str, p: &mut Map<String, Value>, changes: &mut Vec<Value>| {
        let cur = p.get(key).map(to_number).unwrap_or(f64::NAN);
        if (cur - to).abs() > TOL {
            changes.push(json!({ "key": key, "from": p.get(key).cloned().unwrap_or(Value::Null), "to": r3(to), "why": why }));
            p.insert(key.into(), json!(r3(to)));
        }
    };
    let w_max = if on_web { cp.d() - 2.0 * cp.tf() - 2.0 * cp.r() } else { cp.bf() };
    let width = p.get("width").map(to_number).unwrap_or(f64::NAN);
    if width > w_max + TOL {
        set("width", w_max, if on_web { "tpl.why.width-web" } else { "tpl.why.width-flange" }, &mut p, &mut changes);
    }
    if !on_web {
        let hole = p.get("hole").map(to_number).unwrap_or(f64::NAN);
        let g_max = cp.bf() - hole;
        let g_min = cp.tw() + 2.0 * cp.r() + hole;
        if g_min > g_max + TOL {
            return json!({ "params": Value::Object(p), "changes": changes, "skip": "no-room-gauge" });
        }
        let gauge = p.get("gauge").map(to_number).unwrap_or(f64::NAN);
        if gauge > g_max + TOL {
            set("gauge", g_max, "tpl.why.gauge-max", &mut p, &mut changes);
        } else if gauge < g_min - TOL {
            set("gauge", g_min, "tpl.why.gauge-min", &mut p, &mut changes);
        }
    }
    let cst_sides = p.get("cstSides").is_some_and(|v| truthy(Some(v)) && to_number(v) != 0.0);
    if cst_sides && !on_web {
        let l = cp.d() - 2.0 * cp.tf();
        let full = stiff_full(&cp);
        if !(l > 1.0) || !(full > 1.0) {
            return json!({ "params": Value::Object(p), "changes": changes, "skip": "no-room-stiff" });
        }
        let cst_width = p.get("cstWidth").map(to_number).unwrap_or(0.0);
        if cst_width > full + TOL {
            set("cstWidth", full, "tpl.why.cst-width", &mut p, &mut changes);
        }
        let w = if cst_width > 0.0 { cst_width } else { full };
        let c_max = max_stiff_clip(w, l);
        let cst_clip = p.get("cstClip").map(to_number).unwrap_or(f64::NAN);
        if cst_clip > c_max + TOL {
            set("cstClip", c_max, "tpl.why.cst-clip-max", &mut p, &mut changes);
        } else if cst_clip > 0.0 && cst_clip < cp.r() - TOL {
            set("cstClip", f64::min(cp.r(), c_max), "tpl.why.cst-clip-min", &mut p, &mut changes);
        }
    }
    json!({ "params": Value::Object(p), "changes": changes, "skip": Value::Null })
}

/// `planUse(state, tpl, connIds)` → `{ set: [{ id, params, changes }], skipped: [{ id, reason }] }`.
pub fn plan_use(state: &State, tpl: &Value, conn_ids: &Value) -> Value {
    let Some(tpl) = clean_template(tpl) else {
        return json!({ "set": [], "skipped": [] });
    };
    let ty = tpl.get("type").and_then(Value::as_str).unwrap_or("");
    let tpl_params = tpl.get("params").cloned().unwrap_or(json!({}));
    let base_keys: Vec<String> = defaults_of(ty).and_then(|d| d.as_object().map(|m| m.keys().cloned().collect())).unwrap_or_default();
    let mut set: Vec<Value> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    for id in conn_ids.as_array().into_iter().flatten() {
        let id_s = string_of(Some(id));
        let Some(c) = state.find_value("connections", &id_s) else {
            skipped.push(json!({ "id": id, "reason": "missing" }));
            continue;
        };
        if c.get("type").and_then(Value::as_str) != Some(ty) {
            skipped.push(json!({ "id": id, "reason": "type" }));
            continue;
        }
        let mut base = c.get("params").and_then(Value::as_object).cloned().unwrap_or_default();
        for k in &base_keys {
            if let Some(v) = tpl_params.get(k) {
                base.insert(k.clone(), v.clone());
            }
        }
        let base_v = Value::Object(base);
        let fit = if ty == "endplate" {
            fit_end_plate(state, &c, &base_v)
        } else {
            json!({ "params": base_v, "changes": [], "skip": Value::Null })
        };
        if let Some(skip) = fit.get("skip").and_then(Value::as_str) {
            skipped.push(json!({ "id": id, "reason": skip }));
        } else {
            set.push(json!({
                "id": id,
                "params": fit.get("params").cloned().unwrap_or(base_v),
                "changes": fit.get("changes").cloned().unwrap_or(json!([]))
            }));
        }
    }
    json!({ "set": set, "skipped": skipped })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Model, read_model_json, starter_state};
    use serde_json::json;

    fn joint(col: &str, beam: &str, extra: Value) -> (Model, String, String, String) {
        let mut m = Model::new(starter_state("S"));
        let c = m
            .change("C", |tx| {
                tx.add_member(Some(&json!({ "type": "column", "profile": col, "start": [0, 0, 0], "end": [0, 0, 6000], "rotation": 0 })))
            })
            .map(|v| v.as_str().unwrap_or("").to_string())
            .expect("column");
        let b = m
            .change("B", |tx| {
                tx.add_member(Some(&json!({ "type": "beam", "profile": beam, "start": [0, 0, 4000], "end": [6000, 0, 4000] })))
            })
            .map(|v| v.as_str().unwrap_or("").to_string())
            .expect("beam");
        let mut params = serde_json::Map::new();
        if let Some(o) = extra.as_object() {
            for (k, v) in o {
                params.insert(k.clone(), v.clone());
            }
        }
        let j = m
            .change("EP", |tx| {
                tx.add_connection(Some(
                    &json!({ "type": "endplate", "beam": b.clone(), "end": "start", "column": c.clone(), "params": Value::Object(params) }),
                ))
            })
            .map(|v| v.as_str().unwrap_or("").to_string())
            .expect("conn");
        (m, c, b, j)
    }

    #[test]
    fn clean_with_file_and_local_lists() {
        let t = clean_template(
            &json!({ "name": "  Beam\u{7} end  ", "type": "endplate", "params": { "width": 180, "tp": 20, "cstClip": 25 } }),
        )
        .expect("tpl");
        assert_eq!(t["name"], json!("Beam end"));
        assert_eq!(t["type"], json!("endplate"));
        assert_eq!(t["params"]["cstClip"].as_f64(), Some(25.0));
        assert!(t["params"].get("forceV").is_none());
        assert!(clean_template(&json!({ "name": "x", "type": "nope", "params": {} })).is_none());
        assert!(clean_template(&json!({ "name": "", "type": "endplate", "params": {} })).is_none());
        let list = with_template(&json!([]), &t);
        assert_eq!(list.as_array().map_or(0, Vec::len), 1);
        let mut t2 = t.clone();
        if let Some(m) = t2.as_object_mut() {
            if let Some(p) = m.get_mut("params").and_then(Value::as_object_mut) {
                p.insert("tp".into(), json!(25));
            }
        }
        let list = with_template(&list, &t2);
        assert_eq!(list.as_array().map_or(0, Vec::len), 1);
        assert_eq!(list[0]["params"]["tp"].as_f64(), Some(25.0));
        let text = template_file_text(&list);
        let (back, dropped) = read_template_file(&text).expect("read");
        assert_eq!(dropped, 0);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0]["params"]["cstSides"].as_f64(), Some(0.0));
        assert_eq!(read_template_file("{\"format\":\"other\"}").err().as_deref(), Some("format"));
        let store = std::rc::Rc::new(std::cell::RefCell::new(std::collections::HashMap::<String, String>::new()));
        let s2 = store.clone();
        assert!(write_local(&|k, v| s2.borrow_mut().insert(k.to_string(), v.to_string()).is_some() || true, &list));
        let s3 = store.clone();
        assert_eq!(read_local(&|k| s3.borrow().get(k).cloned()).len(), 1);
        assert!(read_local(&|_| None).is_empty());
    }

    #[test]
    fn fitting_and_planning_templates() {
        let (mut m, _c, _b, j) = joint("W12x50", "W16x26", json!({ "cstSides": 2, "cstClip": 25, "width": 180 }));
        let conn = m.state.find_value("connections", &j).unwrap_or(Value::Null);
        let tpl = template_from_conn(&conn, "  Beam end  ").expect("tpl");
        assert_eq!(tpl["name"], json!("Beam end"));
        let id = m.change("save", |tx| tx.add_template(Some(&tpl))).expect("add");
        assert!(id.starts_with('t'));
        assert_eq!(m.state.get("connTemplates").and_then(Value::as_array).map_or(0, Vec::len), 1);
        let mut t2 = tpl.clone();
        if let Some(mo) = t2.as_object_mut() {
            if let Some(p) = mo.get_mut("params").and_then(Value::as_object_mut) {
                p.insert("tp".into(), json!(25));
            }
        }
        m.change("save again", |tx| tx.add_template(Some(&t2))).expect("replace");
        assert_eq!(m.state.get("connTemplates").and_then(Value::as_array).map_or(0, Vec::len), 1);
        assert_eq!(
            m.state.get("connTemplates").and_then(|v| v.get(0)).and_then(|v| v.pointer("/params/tp")).and_then(Value::as_f64),
            Some(25.0)
        );
        let (back, _) = read_model_json(&m.to_json()).expect("read");
        assert_eq!(
            back.get("connTemplates").and_then(|v| v.get(0)).and_then(|v| v.pointer("/params/tp")).and_then(Value::as_f64),
            Some(25.0)
        );
        m.undo();
        m.undo();
        assert!(m.state.get("connTemplates").and_then(Value::as_array).is_none_or(|a| a.is_empty()));
        // tampered fields are dropped or fall back to defaults
        let mut bad: Value = serde_json::from_str(&m.to_json()).expect("json");
        if let Some(o) = bad.as_object_mut() {
            o.insert("connTemplates".into(), json!([{ "id": "x", "name": "x", "type": "nope", "params": {} }, { "id": "t5", "name": "ok", "type": "baseplate", "params": { "tp": "DROP", "width": 1e9, "weld": 7 } }]));
        }
        let (rd, _) = read_model_json(&bad.to_string()).expect("rd");
        let tpls = rd.get("connTemplates").and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(tpls.len(), 1);
        assert_eq!(tpls[0].pointer("/params/tp").and_then(Value::as_f64), Some(25.0));
        assert_eq!(tpls[0].pointer("/params/weld").and_then(Value::as_f64), Some(7.0));
        // use on joints: width / gauge / stiffener width are fitted and listed
        let cp = get_profile_str("W12x50", &[]).expect("W12x50");
        let full = stiff_full(&cp);
        let wide = clean_template(&json!({ "name": "wide", "type": "endplate", "params": {
            "width": 250, "gauge": 200, "cstSides": 2, "cstWidth": 200, "cstClip": 20, "hole": 22
        } }))
        .expect("wide");
        let plan = plan_use(&m.state, &wide, &json!([j]));
        assert_eq!(plan["set"].as_array().map_or(0, Vec::len), 1);
        let ch = plan["set"][0]["changes"].as_array().cloned().unwrap_or_default();
        let cw = |k: &str| ch.iter().find(|c| c["key"] == json!(k)).cloned().unwrap_or(Value::Null);
        assert_eq!(cw("width")["to"].as_f64(), Some(cp.bf()));
        assert_eq!(cw("width")["from"].as_f64(), Some(250.0));
        assert_eq!(cw("gauge")["to"].as_f64(), Some(cp.bf() - 22.0));
        assert!((cw("cstWidth")["to"].as_f64().unwrap_or(0.0) - full).abs() < 1e-9);
        let new_params = plan["set"][0]["params"].clone();
        m.change("use", |tx| tx.update_connection(Some(&json!(j)), Some(&new_params))).expect("update");
        // a bolt gauge with no room: skipped and named
        let (small, _, _, sj) = joint("W6x9", "W8x10", json!({}));
        let tight = clean_template(&json!({ "name": "tight", "type": "endplate", "params": { "hole": 60 } })).expect("tight");
        let p2 = plan_use(&small.state, &tight, &json!([sj]));
        assert_eq!(p2["set"].as_array().map_or(0, Vec::len), 0);
        assert_eq!(p2["skipped"][0]["reason"], json!("no-room-gauge"));
        let bp = clean_template(&json!({ "name": "b", "type": "baseplate", "params": {} })).expect("b");
        assert_eq!(plan_use(&m.state, &bp, &json!([j]))["skipped"][0]["reason"], json!("type"));
    }
}
