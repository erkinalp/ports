//! `learn-apply.js` — the edits SU.811 makes on a takeoff (0.8): repeat a pattern of marks on every page, add a
//! condition set, add a suggested assembly, change the learn section. Each one is ONE undo step, and what it learns
//! goes into the same step, so Undo takes both back.
//!
//!   `SAME_SPOT` · `repeat_plan(clip, targets, state)` · `already_there(clip, key, state)`
//!   `repeat_on_sheets(model, clip, keys, opts, at, rnd)` → `{ marks, sheets, items }` | None
//!   `pattern_clip(rep)` → the `readClip` result of the repeat's clip
//!   `apply_set(model, set, label)` → `{ ids, have }` · `apply_assembly(model, a)` → the new item's id | None
//!   `change_learn(model, label, fn)` → true when committed (fn returns false to cancel, as the JS does)
//!
//! The clock and the random source the JS takes from the engine are arguments here (`at`, `rnd`), as in `learn.rs`.

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::clipboard::{free_name, read_clip, scale_problem, size_problem};
use crate::i18n::{F, t, tf};
use crate::jv::{self, Obj};
use crate::learn::{empty_learn, repeat_used, save_repeat, set_plan};
use crate::model::{self, Ch, ExtrasCtx, Res, Takeoff, kinds_of, limits, normal_item, read_extras};

/// How near (PDF units) a mark's first point must be to count as "already there" on a page.
pub const SAME_SPOT: f64 = 0.5;

fn s_(x: &str) -> Value {
    Value::from(x)
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn first_point(v: &Value) -> Option<(f64, f64)> {
    let p = jv::arr(v.get("pts"))?.first()?;
    Some((jv::num(p.get("x"))?, jv::num(p.get("y"))?))
}

/// Every mark of the pattern is on that page already (an item of the same name and type, same kind, first point
/// within `SAME_SPOT`). An empty pattern is trivially there (the JS `every` of nothing).
pub fn already_there(clip: &Value, key: &Value, state: &Value) -> bool {
    let clip_items = jv::arr(clip.get("items")).map_or(&[][..], Vec::as_slice);
    let clip_marks = jv::arr(clip.get("marks")).map_or(&[][..], Vec::as_slice);
    let state_items = jv::arr(state.get("items")).map_or(&[][..], Vec::as_slice);
    let state_marks = jv::arr(state.get("marks")).map_or(&[][..], Vec::as_slice);
    clip_marks.iter().all(|m| {
        let ci = clip_items.iter().find(|i| jv::strict_eq(i.get("id"), m.get("item")));
        state_marks.iter().any(|x| {
            if !jv::strict_eq(x.get("sheet"), Some(key)) || !jv::strict_eq(x.get("kind"), m.get("kind")) {
                return false;
            }
            let it = state_items.iter().find(|i| jv::strict_eq(i.get("id"), x.get("item")));
            let (Some(it), Some(ci)) = (it, ci) else { return false };
            if !jv::strict_eq(it.get("type"), ci.get("type")) {
                return false;
            }
            if !same_name(&jv::to_string(it.get("name")), &jv::to_string(ci.get("name"))) {
                return false;
            }
            let (Some((x0, y0)), Some((mx, my))) = (first_point(x), first_point(m)) else { return false };
            cc_m3d::js::hypot2(x0 - mx, y0 - my) <= SAME_SPOT
        })
    })
}

/// Where a pattern can be repeated. `clip`: a validated clip (`read_clip(...).clip`); `targets`: `[{ key, view,
/// userUnit, ftPerUnit, label }]` = the pages to try (the page it came from may be among them: it is skipped as
/// "already there"). A page is used when it is the same size (paste in place), has the same scale for lengths and
/// areas (counts go anywhere) and does not already hold every mark of the pattern.
/// → `{ sheets: [keys], skipped: [{ key, why }] }`.
pub fn repeat_plan(clip: &Value, targets: &[Value], state: &Value) -> Value {
    let mut sheets: Vec<Value> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    for tg in targets {
        let size_target = json!({
            "view": tg.get("view").cloned().unwrap_or(Value::Null),
            "userUnit": tg.get("userUnit").cloned().unwrap_or(Value::Null),
        });
        let mut why = size_problem(clip, Some(&size_target));
        if why.is_none() {
            let fpu = tg.get("ftPerUnit");
            let scale_target = if fpu.is_some_and(|v| jv::to_number(Some(v)) > 0.0) {
                let label = match tg.get("label") {
                    Some(v) if jv::truthy(Some(v)) => v.clone(),
                    _ => Value::from(""),
                };
                Some(json!({ "ftPerUnit": fpu.cloned().unwrap_or(Value::Null), "label": label }))
            } else {
                None
            };
            why = scale_problem(clip, scale_target.as_ref());
        }
        if let Some(w) = why {
            skipped.push(json!({ "key": tg.get("key").cloned().unwrap_or(Value::Null), "why": w }));
            continue;
        }
        let key = tg.get("key").cloned().unwrap_or(Value::Null);
        if already_there(clip, &key, state) {
            skipped.push(json!({ "key": key, "why": t("sx.su811.rep.already") }));
            continue;
        }
        sheets.push(key);
    }
    json!({ "sheets": sheets, "skipped": skipped })
}

/// Options of [`repeat_on_sheets`]: `wire` (the clip as `clipboard.js` copied it), `learn` (`{ name }` saves the
/// pattern with the wire, `{ id }` counts a learned pattern used again), `label` (the undo step's name), `area`
/// (None: leave each mark's own; Some(Null): in none; Some(String): in that bid area).
#[derive(Debug, Clone, Default)]
pub struct RepeatOpts {
    pub wire: Option<Value>,
    pub learn: Option<Value>,
    pub label: Option<String>,
    pub area: Option<Value>,
}

fn find_target(items: &[Value], ci: &Value) -> Option<String> {
    let exact = |i: &Value| jv::strict_eq(i.get("name"), ci.get("name")) && jv::strict_eq(i.get("type"), ci.get("type"));
    let loose = |i: &Value| {
        jv::strict_eq(i.get("type"), ci.get("type")) && same_name(&jv::to_string(i.get("name")), &jv::to_string(ci.get("name")))
    };
    items.iter().find(|i| exact(i)).or_else(|| items.iter().find(|i| loose(i))).map(|i| jv::to_string(i.get("id")))
}

/// A point of a clip as `{ x, y }` plus `b` only when it is set (the JS `cp`).
fn copy_point(p: &Value) -> Value {
    let mut q = Obj::new();
    if let Some(x) = p.get("x") {
        q.insert("x".into(), x.clone());
    }
    if let Some(y) = p.get("y") {
        q.insert("y".into(), y.clone());
    }
    if jv::truthy(p.get("b")) {
        if let Some(b) = p.get("b") {
            q.insert("b".into(), b.clone());
        }
    }
    Value::Object(q)
}

/// Put the pattern on these pages in place (same PDF coordinates), as ONE undo step. Marks go onto the takeoff's item
/// of the same name and type; a missing item is added once with its assembly. `learn: { name }` saves the pattern
/// (`wire` = the clip as clipboard.js copied it) under that name in the takeoff's learn section, in the same step;
/// `{ id }` counts a learned pattern used again. → `{ marks: n, sheets: n, items: [added item ids] }` | None.
pub fn repeat_on_sheets(
    model: &mut Takeoff,
    clip: &Value,
    keys: &[String],
    o: &RepeatOpts,
    at: &str,
    rnd: &mut dyn FnMut() -> f64,
) -> Res<Option<Value>> {
    let clip_marks = jv::arr(clip.get("marks")).map_or(&[][..], Vec::as_slice);
    if clip_marks.is_empty() || keys.is_empty() {
        return Ok(None);
    }
    let label = o.label.clone().unwrap_or_else(|| tf("sx.su811.rep.undo", &[("n", F::from(keys.len()))]));
    let clip_items = jv::arr(clip.get("items")).cloned().unwrap_or_default();
    let result = model.change(&label, |s| {
        let mut map: Vec<(String, String)> = Vec::new();
        let mut added: Vec<String> = Vec::new();
        for ci in &clip_items {
            let target = {
                let items_slice = jv::arr(s.get("items")).map_or(&[][..], Vec::as_slice);
                find_target(items_slice, ci)
            };
            if let Some(tid) = target {
                map.push((jv::to_string(ci.get("id")), tid));
                continue;
            }
            if jv::arr(s.get("items")).map_or(0, Vec::len) >= limits::ITEMS {
                return Err(t("err.items.many"));
            }
            let id = model::next_id(s, "i");
            let name = {
                let items_slice = jv::arr(s.get("items")).map_or(&[][..], Vec::as_slice);
                free_name(&jv::to_string(ci.get("name")), items_slice)
            };
            let mut comps: Vec<Value> = Vec::new();
            for c in jv::arr(ci.get("components")).map_or(&[][..], Vec::as_slice) {
                let mut co = jv::obj(Some(c)).cloned().unwrap_or_default();
                co.insert("id".into(), s_(&model::next_id(s, "c")));
                comps.push(Value::Object(co));
            }
            let mut f = jv::obj(Some(ci)).cloned().unwrap_or_default();
            f.insert("id".into(), s_(&id));
            f.insert("name".into(), s_(&name));
            f.insert("components".into(), Value::Array(comps));
            let mut ni = normal_item(&f);
            ni.remove("origin");
            ni.remove("area");
            if let Some(Value::Array(l)) = s.get_mut("items") {
                l.push(Value::Object(ni));
            }
            map.push((jv::to_string(ci.get("id")), id.clone()));
            added.push(id);
        }
        let existing = jv::arr(s.get("marks")).map_or(0, Vec::len);
        if existing.saturating_add(clip_marks.len().saturating_mul(keys.len())) > limits::MARKS {
            return Err(t("err.marks.many"));
        }
        let areas: HashSet<String> = jv::arr(s.get("areas"))
            .map(|l| l.iter().filter_map(|a| jv::str(a.get("id")).map(str::to_string)).collect())
            .unwrap_or_default();
        let ctx = ExtrasCtx { areas, groups: HashSet::new() };
        let mut count: usize = 0;
        for key in keys {
            for m in clip_marks {
                let mi = jv::to_string(m.get("item"));
                let Some((_, item)) = map.iter().find(|(k, _)| *k == mi) else { continue };
                let it = {
                    let st_items = jv::arr(s.get("items")).map_or(&[][..], Vec::as_slice);
                    st_items.iter().find(|i| jv::str(i.get("id")) == Some(item.as_str())).cloned()
                };
                let Some(it) = it else { continue };
                let mk = jv::to_string(m.get("kind"));
                if !kinds_of(Some(&it)).contains(&mk) {
                    continue;
                }
                let id = model::next_id(s, "m");
                let mut pts: Vec<Value> = Vec::new();
                for p in jv::arr(m.get("pts")).map_or(&[][..], Vec::as_slice) {
                    pts.push(copy_point(p));
                }
                let mut holes: Vec<Value> = Vec::new();
                if mk == "area" {
                    for h in jv::arr(m.get("holes")).map_or(&[][..], Vec::as_slice) {
                        let mut ring: Vec<Value> = Vec::new();
                        for p in jv::arr(Some(h)).map_or(&[][..], Vec::as_slice) {
                            ring.push(copy_point(p));
                        }
                        holes.push(Value::Array(ring));
                    }
                }
                let mut nm = Obj::new();
                nm.insert("id".into(), s_(&id));
                nm.insert("item".into(), s_(item));
                nm.insert("sheet".into(), s_(key));
                nm.insert("kind".into(), s_(&mk));
                nm.insert("pts".into(), Value::Array(pts));
                nm.insert("holes".into(), Value::Array(holes));
                let mut extras = jv::obj(Some(m)).cloned().unwrap_or_default();
                extras.remove("group");
                extras.remove("flag");
                if let Some(a) = &o.area {
                    extras.insert("area".into(), a.clone());
                }
                let extras_v = Value::Object(extras);
                let ex = read_extras(Some(&extras_v), &nm, &ctx);
                for (k, v) in ex {
                    nm.insert(k, v);
                }
                if let Some(Value::Array(l)) = s.get_mut("marks") {
                    l.push(Value::Object(nm));
                }
                count = count.saturating_add(1);
            }
        }
        if let Some(lv) = o.learn.as_ref().filter(|v| jv::truthy(Some(v))) {
            let has_name = lv.get("name").is_some_and(|v| jv::truthy(Some(v)));
            let wire = o.wire.as_ref().filter(|w| jv::truthy(Some(w)));
            if has_name && wire.is_some() {
                let missing = matches!(s.get("learn"), None | Some(Value::Null));
                if missing && let Some(so) = s.as_object_mut() {
                    so.insert("learn".into(), empty_learn());
                }
                if let Some(learn) = s.get_mut("learn") {
                    save_repeat(learn, lv.get("name").unwrap_or(&Value::Null), wire.unwrap_or(&Value::Null), at, rnd);
                }
            } else if lv.get("id").is_some_and(|v| jv::truthy(Some(v))) && s.get("learn").is_some_and(|v| jv::truthy(Some(v))) {
                let id = jv::to_string(lv.get("id"));
                if let Some(learn) = s.get_mut("learn") {
                    repeat_used(learn, &id, at);
                }
            }
        }
        if count == 0 && added.is_empty() {
            return Ok(Ch::Cancel);
        }
        Ok(Ch::Commit(json!({ "marks": count, "sheets": keys.len(), "items": added })))
    })?;
    Ok(result)
}

/// A learned pattern's clip, validated as clipboard.js validates any clip: the `readClip(rep.clip)` result.
pub fn pattern_clip(rep: &Value) -> Value {
    let clip = rep.get("clip").cloned().unwrap_or(Value::Null);
    match read_clip(&clip) {
        Ok(rc) => json!({ "ok": true, "warnings": rc.warnings, "clip": rc.clip }),
        Err(e) => json!({ "ok": false, "error": e }),
    }
}

/// Add a condition set's items this takeoff does not have yet, ONE undo step. → `{ ids, have: [names] }`.
pub fn apply_set(model: &mut Takeoff, set: &Value, label: Option<&str>) -> Res<Value> {
    let items = model.state.get("items").cloned().unwrap_or(Value::Array(Vec::new()));
    let plan = set_plan(set, &items);
    let add = plan.get("add").and_then(Value::as_array).cloned().unwrap_or_default();
    let label = label.map_or_else(|| tf("sx.su811.set.undo", &[("name", F::S(jv::to_string(set.get("name"))))]), str::to_string);
    let ids = if add.is_empty() { Vec::new() } else { model.add_items(&add, Some(&label))? };
    let have = plan.get("have").cloned().unwrap_or(Value::Array(Vec::new()));
    Ok(json!({ "ids": ids, "have": have }))
}

/// Add a suggested assembly (the item with its parts, as last used), ONE undo step. → the new item's id | None.
pub fn apply_assembly(model: &mut Takeoff, a: &Value) -> Res<Option<String>> {
    let exists = jv::arr(model.state.get("items")).is_some_and(|items| {
        items
            .iter()
            .any(|i| jv::strict_eq(i.get("type"), a.get("type")) && same_name(&jv::to_string(i.get("name")), &jv::to_string(a.get("name"))))
    });
    if exists {
        return Ok(None);
    }
    let label = tf("sx.su811.asm.undo", &[("name", F::S(jv::to_string(a.get("name"))))]);
    let item = a.get("item").cloned().unwrap_or(Value::Null);
    let ids = model.add_items(&[item], Some(&label))?;
    Ok(ids.into_iter().next())
}

/// Change the learn section as ONE undo step (deleting, Clear all, the off switch, saving a set). `f(learn)` returns
/// false to cancel (the JS convention); true commits. → true when committed.
pub fn change_learn<F>(model: &mut Takeoff, label: &str, f: F) -> Res<bool>
where
    F: FnOnce(&mut Value) -> bool,
{
    let r = model.change(label, |s| {
        if matches!(s.get("learn"), None | Some(Value::Null))
            && let Some(so) = s.as_object_mut()
        {
            so.insert("learn".into(), empty_learn());
        }
        let Some(learn) = s.get_mut("learn") else { return Ok(Ch::Cancel) };
        if !f(learn) {
            return Ok(Ch::Cancel);
        }
        Ok(Ch::Commit(true))
    })?;
    Ok(r.unwrap_or(false))
}
