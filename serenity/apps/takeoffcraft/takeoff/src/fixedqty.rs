//! `fixedqty.js` — quantities that arrive from another app (0.6 TK.5+). DOM-free.
//!
//! A quantities file is plain JSON any app or script can write; CivilCraft writes one for its cut and fill:
//! `{ "format": "cadcraft-quantities", "version": 1, "app": "CivilCraft", "project": "North lot", "made": "<ISO>",
//!    "items": [ { "key": "earthwork:cut", "name": "Earthwork: cut", "unit": "CY", "qty": 1234.56, "note": "…" } ] }`.
//! Each item becomes a typed quantity (item type `fixed`) with `origin` { app, project, key, at }; opening a newer file
//! from the same app and project updates those items' quantities (names, rates, waste and assemblies stay). 0.12: an
//! item may say `"as": "count"`; it then becomes a true count item (type `count`, unit EA, whole-number `given`, no
//! marks needed; marks added later count on top).
//!
//! `read_quantities` (validate an untrusted file), `find_imported`, `import_quantities` (one undo step), `origin_text`.

use crate::i18n::{F, t, tf};
use crate::jv::{self, n, s};
use crate::model::{self, Ch, Res, TYPES, Takeoff, clean_origin, clean_str, limits, normal_item};
use serde_json::{Map, Value};

pub const QTY_FORMAT: &str = "cadcraft-quantities";
pub const QTY_VERSION: f64 = 1.0;
pub const QTY_MAX_ITEMS: usize = 500;

fn key_ok(k: &str) -> bool {
    let b = k.as_bytes();
    !b.is_empty()
        && b.len() <= 80
        && b.first().is_some_and(|c| c.is_ascii_alphanumeric())
        && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b':' | b'.' | b'_' | b'-'))
}

fn iso_made(x: &str) -> bool {
    // /^\d{4}-\d{2}-\d{2}T[\d:.]+Z$/
    let b = x.as_bytes();
    b.len() >= 18
        && b.get(0..4).is_some_and(|d| d.iter().all(u8::is_ascii_digit))
        && b.get(4) == Some(&b'-')
        && b.get(5..7).is_some_and(|d| d.iter().all(u8::is_ascii_digit))
        && b.get(7) == Some(&b'-')
        && b.get(8..10).is_some_and(|d| d.iter().all(u8::is_ascii_digit))
        && b.get(10) == Some(&b'T')
        && b.last() == Some(&b'Z')
        && b.get(11..b.len() - 1).is_some_and(|mid| !mid.is_empty() && mid.iter().all(|c| c.is_ascii_digit() || matches!(c, b':' | b'.')))
}

/// Is this parsed JSON a quantities file (any version)?
pub fn is_quantities(json: &Value) -> bool {
    json.as_object().is_some_and(|o| o.get("format").and_then(Value::as_str) == Some(QTY_FORMAT))
}

fn err(text: String) -> Value {
    let mut m = Map::new();
    m.insert("ok".into(), Value::Bool(false));
    m.insert("error".into(), s(text));
    Value::Object(m)
}

/// Validate an untrusted quantities file → { ok: true, app, project, made, items, skipped } | { ok: false, error }.
pub fn read_quantities(json: &Value) -> Value {
    if !is_quantities(json) {
        return err(t("qty.in.err.format"));
    }
    let ver = jv::to_number(json.get("version"));
    if !(ver >= 1.0) {
        return err(t("qty.in.err.format"));
    }
    if ver > QTY_VERSION {
        return err(t("qty.in.err.newer"));
    }
    let app = clean_str(json.get("app"), 40);
    let project = clean_str(json.get("project"), 200);
    if app.is_empty() {
        return err(t("qty.in.err.app"));
    }
    let made = json.get("made").and_then(Value::as_str).filter(|x| iso_made(x)).map(str::to_string);
    let mut items: Vec<Value> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let mut skipped = 0usize;
    let list: Vec<Value> = jv::arr(json.get("items")).map(|l| l.to_vec()).unwrap_or_default();
    for raw in list.iter().take(QTY_MAX_ITEMS) {
        let key = raw.get("key").and_then(Value::as_str).filter(|k| key_ok(k)).map(str::to_string);
        let as_count = raw.get("as").and_then(Value::as_str) == Some("count");
        let unit: Option<String> = if as_count {
            match raw.get("unit") {
                None => Some("EA".to_string()),
                Some(v) if v.as_str() == Some("EA") => Some("EA".to_string()),
                _ => None,
            }
        } else {
            raw.get("unit").and_then(Value::as_str).filter(|u| model_units_fixed(u)).map(str::to_string)
        };
        let qty = match raw.get("qty") {
            Some(Value::Number(x)) => x.as_f64().filter(|q| q.is_finite() && *q >= 0.0 && *q <= 1e12 && (!as_count || q.fract() == 0.0)),
            _ => None,
        };
        let Some(key) = key else {
            skipped = skipped.saturating_add(1);
            continue;
        };
        let Some(unit) = unit else {
            skipped = skipped.saturating_add(1);
            continue;
        };
        let Some(qty) = qty else {
            skipped = skipped.saturating_add(1);
            continue;
        };
        if keys.iter().any(|k| *k == key.to_lowercase()) {
            skipped = skipped.saturating_add(1);
            continue;
        }
        keys.push(key.to_lowercase());
        let name = clean_str(raw.get("name"), limits::NAME);
        let mut m = Map::new();
        m.insert("key".into(), s(key.clone()));
        m.insert("name".into(), s(if name.is_empty() { key } else { name }));
        m.insert("unit".into(), s(unit));
        m.insert("qty".into(), n(qty));
        m.insert("note".into(), s(clean_str(raw.get("note"), 400)));
        if as_count {
            m.insert("as".into(), s("count"));
        }
        items.push(Value::Object(m));
    }
    skipped = skipped.saturating_add(list.len().saturating_sub(QTY_MAX_ITEMS));
    if items.is_empty() {
        return err(t("qty.in.err.empty"));
    }
    let mut out = Map::new();
    out.insert("ok".into(), Value::Bool(true));
    out.insert("app".into(), s(app));
    out.insert("project".into(), s(project));
    out.insert("made".into(), made.map_or(Value::Null, Value::String));
    out.insert("items".into(), Value::Array(items));
    out.insert("skipped".into(), n(skipped as f64));
    Value::Object(out)
}

fn model_units_fixed(u: &str) -> bool {
    base_units_fixed().contains(&u)
}
fn base_units_fixed() -> &'static [&'static str] {
    crate::units::units_for("fixed")
}

/// The typed quantity a file's item already became in this takeoff (same app, project and key), or None.
pub fn find_imported<'a>(state: &'a Value, app: &str, project: &str, key: &str) -> Option<&'a Value> {
    jv::arr(state.get("items")).and_then(|l| {
        l.iter().find(|it| {
            let ty = jv::str(it.get("type")).unwrap_or("");
            let typed = ty == "fixed" || (ty == "count" && it.get("given").is_some());
            typed
                && it.get("origin").and_then(Value::as_object).is_some_and(|o| {
                    jv::str(o.get("app")) == Some(app)
                        && jv::str(o.get("project")) == Some(project)
                        && jv::str(o.get("key")).is_some_and(|k| k.eq_ignore_ascii_case(key))
                })
        })
    })
}

fn items_mut(s: &mut Value) -> Option<&mut Vec<Value>> {
    match s {
        Value::Object(o) => match o.entry("items").or_insert_with(|| Value::Array(Vec::new())) {
            Value::Array(a) => Some(a),
            _ => None,
        },
        _ => None,
    }
}

/// Bring a read file's quantities into the takeoff — ONE undo step. New keys become typed quantities (no rates); known
/// keys update their quantity (and unit, said). `now` is the time of the import (ISO). →
/// { added, updated, same, unitChanged, ids }.
pub fn import_quantities(model: &mut Takeoff, file: &Value, now: &str) -> Res<Value> {
    let mut added = 0usize;
    let mut updated = 0usize;
    let mut same = 0usize;
    let mut unit_changed: Vec<Value> = Vec::new();
    let mut ids: Vec<Value> = Vec::new();
    let app = jv::str(file.get("app")).unwrap_or("").to_string();
    let project = jv::str(file.get("project")).unwrap_or("").to_string();
    let made = jv::str(file.get("made")).filter(|x| !x.is_empty()).map(str::to_string).unwrap_or_else(|| now.to_string());
    let label = tf("undo.qty.import", &[("app", F::S(app.clone()))]);
    let items_in: Vec<Value> = jv::arr(file.get("items")).map(|l| l.to_vec()).unwrap_or_default();
    model.change(&label, |st| -> Res<Ch<()>> {
        let mut n_changed = 0usize;
        for q in &items_in {
            let key = jv::str(q.get("key")).unwrap_or("").to_string();
            let origin = clean_origin(Some(&serde_json::json!({ "app": app, "project": project, "key": key, "at": made })));
            let old_idx = jv::arr(st.get("items")).and_then(|l| {
                l.iter().position(|it| {
                    let ty = jv::str(it.get("type")).unwrap_or("");
                    let typed = ty == "fixed" || (ty == "count" && it.get("given").is_some());
                    typed
                        && it.get("origin").and_then(Value::as_object).is_some_and(|o| {
                            jv::str(o.get("app")) == Some(app.as_str())
                                && jv::str(o.get("project")) == Some(project.as_str())
                                && jv::str(o.get("key")).is_some_and(|k| k.eq_ignore_ascii_case(&key))
                        })
                })
            });
            let as_count = q.get("as").and_then(Value::as_str) == Some("count");
            let qty = jv::num(q.get("qty")).unwrap_or(f64::NAN);
            if let Some(i) = old_idx {
                let old = items_mut(st).and_then(|l| l.get(i)).cloned().unwrap_or(Value::Null);
                ids.push(s(jv::to_string(old.get("id"))));
                if as_count {
                    let old_ty = jv::str(old.get("type")).unwrap_or("");
                    let now_val = if old_ty == "count" { jv::num(old.get("given")) } else { jv::num(old.get("qty")) };
                    let same_item = old_ty == "count"
                        && now_val == Some(qty)
                        && jv::str(old.get("note")).unwrap_or("") == jv::str(q.get("note")).unwrap_or("")
                        && jv::str(old.get("name")) == jv::str(q.get("name"));
                    if same_item {
                        same = same.saturating_add(1);
                        continue;
                    }
                    let mut patch = Map::new();
                    patch.insert("type".into(), s("count"));
                    patch.insert("unit".into(), s("EA"));
                    patch.insert("name".into(), q.get("name").cloned().unwrap_or(Value::Null));
                    patch.insert("given".into(), n(qty));
                    if let Some(og) = &origin {
                        patch.insert("origin".into(), og.clone());
                    }
                    let old_obj = old.as_object().cloned().unwrap_or_default();
                    let mut next = normal_item(&jv::spread(&old_obj, &patch));
                    next.remove("qty");
                    next.remove("area");
                    if let Some(Value::Object(mo)) = items_mut(st).and_then(|l| l.get_mut(i)) {
                        for k in ["qty", "area", "note"] {
                            if !next.contains_key(k) {
                                jv::del(mo, k);
                            }
                        }
                        jv::assign(mo, &next);
                    }
                    updated = updated.saturating_add(1);
                    n_changed = n_changed.saturating_add(1);
                    continue;
                }
                if jv::num(old.get("qty")) == Some(qty) && jv::str(old.get("unit")) == jv::str(q.get("unit")) {
                    same = same.saturating_add(1);
                    continue;
                }
                if jv::str(old.get("unit")) != jv::str(q.get("unit")) {
                    unit_changed.push(old.get("name").cloned().unwrap_or(Value::Null));
                }
                let mut patch = Map::new();
                patch.insert("qty".into(), n(qty));
                patch.insert("unit".into(), q.get("unit").cloned().unwrap_or(Value::Null));
                if let Some(og) = &origin {
                    patch.insert("origin".into(), og.clone());
                }
                let old_obj = old.as_object().cloned().unwrap_or_default();
                let next = normal_item(&jv::spread(&old_obj, &patch));
                if let Some(Value::Object(mo)) = items_mut(st).and_then(|l| l.get_mut(i)) {
                    jv::assign(mo, &next);
                }
                updated = updated.saturating_add(1);
                n_changed = n_changed.saturating_add(1);
                continue;
            }
            if jv::arr(st.get("items")).map_or(0, Vec::len) >= limits::ITEMS {
                return Err(t("err.items.many"));
            }
            let id = model::next_id(st, "i");
            let len = jv::arr(st.get("items")).map_or(0, Vec::len);
            let color = crate::model::PALETTE.get(len.checked_rem(crate::model::PALETTE.len()).unwrap_or(0)).copied().unwrap_or("#2f6fde");
            let mut f = Map::new();
            f.insert("id".into(), s(id.clone()));
            f.insert("name".into(), q.get("name").cloned().unwrap_or(Value::Null));
            if as_count {
                f.insert("type".into(), s("count"));
                f.insert("unit".into(), s("EA"));
                f.insert("given".into(), n(qty));
            } else {
                f.insert("type".into(), s("fixed"));
                f.insert("unit".into(), q.get("unit").cloned().unwrap_or(Value::Null));
                f.insert("qty".into(), n(qty));
            }
            if let Some(og) = &origin {
                f.insert("origin".into(), og.clone());
            }
            f.insert("note".into(), q.get("note").cloned().unwrap_or(Value::Null));
            f.insert("color".into(), s(color));
            let it = normal_item(&f);
            if let Some(l) = items_mut(st) {
                l.push(Value::Object(it));
            }
            ids.push(s(id));
            added = added.saturating_add(1);
            n_changed = n_changed.saturating_add(1);
        }
        if n_changed == 0 {
            return Ok(Ch::Cancel);
        }
        Ok(Ch::Commit(()))
    })?;
    let mut out = Map::new();
    out.insert("added".into(), n(added as f64));
    out.insert("updated".into(), n(updated as f64));
    out.insert("same".into(), n(same as f64));
    out.insert("unitChanged".into(), Value::Array(unit_changed));
    out.insert("ids".into(), Value::Array(ids));
    Ok(Value::Object(out))
}

/// The status words after a quantities file joined the takeoff (`project-ui.js`'s `importQuantityFile`): the done
/// line, then the changed units (quoted names) and the skipped entries when there are any.
pub fn import_message(file: &str, read: &Value, res: &Value) -> String {
    let n = |k: &str| jv::num(res.get(k)).unwrap_or(0.0);
    let app = jv::str(read.get("app")).unwrap_or("");
    let mut msg = vec![tf(
        "qty.in.done",
        &[
            ("file", F::S(file.to_string())),
            ("app", F::S(app.to_string())),
            ("added", F::N(n("added"))),
            ("updated", F::N(n("updated"))),
            ("same", F::N(n("same"))),
        ],
    )];
    let changed = jv::arr(res.get("unitChanged")).map(Vec::as_slice).unwrap_or(&[]);
    if !changed.is_empty() {
        let names: Vec<String> = changed.iter().map(|v| format!("\"{}\"", jv::to_string(Some(v)))).collect();
        msg.push(tf("qty.in.unit", &[("items", F::S(names.join(", ")))]));
    }
    let skipped = jv::num(read.get("skipped")).unwrap_or(0.0);
    if skipped > 0.0 {
        msg.push(tf("qty.in.skipped", &[("n", F::N(skipped))]));
    }
    msg.join(" ")
}

/// "From CivilCraft, North lot (earthwork:cut), 2026-10-18" — where a typed quantity came from.
pub fn origin_text(o: Option<&Value>) -> String {
    let Some(o) = o.filter(|x| jv::truthy(Some(x))) else { return String::new() };
    let project = jv::str(o.get("project")).unwrap_or("").to_string();
    let key = if project.is_empty() { "qty.from" } else { "qty.from.project" };
    let date = jv::str(o.get("at")).map_or_else(|| "—".to_string(), |a| a.chars().take(10).collect());
    tf(
        key,
        &[
            ("app", F::S(jv::str(o.get("app")).unwrap_or("").to_string())),
            ("project", F::S(project)),
            ("key", F::S(jv::str(o.get("key")).unwrap_or("").to_string())),
            ("date", F::S(date)),
        ],
    )
}

/// The item types a quantities file may come as (kept for the checker).
pub fn accepted_types() -> &'static [&'static str] {
    &TYPES
}
