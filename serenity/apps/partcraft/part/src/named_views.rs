//! named-views.js — views saved by name in a part or an assembly (0.14 MW.160; DOM-free):
//! `doc.savedViews = [{ id, name, cam: { eye, target, up, half, lens }, hide: { bodies, sketches, planes } }]`.
//! Ported: `cleanName`, `listViews`, `findView`, `uniqueName`, `defaultName`, `goodCam`, `addView`, `renameView`,
//! `updateView`, `moveView`, `removeView`, `cleanViews`, `readViews` and `camFrame` (`blendFrame` stays with viewcube's
//! `slerpView`, not ported yet).

use crate::js;
use crate::jv;
use crate::vec::{self as v, V3};
use serde_json::Value;
use std::collections::HashSet;

pub const MAX_VIEWS: usize = 100;
pub const NAME_MAX: usize = 80;
pub const MAX_HIDDEN: usize = 50000;

/// `cleanName(s)`.
pub fn clean_name(s: Option<&Value>) -> String {
    js::slice16(&js::trim(&js::strip_ctrl(&js::str_of(s))), NAME_MAX)
}
fn clean_name_str(s: &str) -> String {
    js::slice16(&js::trim(&js::strip_ctrl(s)), NAME_MAX)
}

/// `listViews(doc)`.
pub fn list_views(doc: &Value) -> &[Value] {
    jv::arr(doc.get("savedViews"))
}

/// `findView(doc, id)`.
pub fn find_view(doc: &Value, id: &str) -> Value {
    list_views(doc).iter().find(|v| v.get("id").and_then(Value::as_str) == Some(id)).cloned().unwrap_or(Value::Null)
}

fn same_name(a: &str, b: &str) -> bool {
    js::lower(a) == js::lower(b)
}

fn taken(list: &[Value], name: &str, except: Option<&str>) -> bool {
    list.iter().any(|v| {
        let id_is = except.is_some() && v.get("id").and_then(Value::as_str) == except;
        !id_is && same_name(v.get("name").and_then(Value::as_str).unwrap_or(""), name)
    })
}

/// `uniqueName(doc, name, except)`: the name, or `name 2`, `name 3` …
pub fn unique_name(doc: &Value, name: &str, except: Option<&str>) -> String {
    let base = clean_name_str(name);
    let list = list_views(doc);
    if base.is_empty() || !taken(list, &base, except) {
        return base;
    }
    let mut n = 2usize;
    loop {
        let tail = format!(" {n}");
        let keep = NAME_MAX.saturating_sub(tail.len());
        let next = format!("{}{}", js::slice16(&base, keep), tail);
        if !taken(list, &next, except) {
            return next;
        }
        n += 1;
    }
}

/// `defaultName(doc, word)`: the first `word(n)` no view has.
pub fn default_name(doc: &Value, word: &mut dyn FnMut(usize) -> String) -> String {
    let list = list_views(doc);
    let mut n = list.len() + 1;
    loop {
        let name = clean_name_str(&word(n));
        if !taken(list, &name, None) {
            return name;
        }
        n += 1;
    }
}

fn num(x: Option<&Value>) -> bool {
    jv::finite(x).is_some_and(|n| n.abs() < 1e12)
}

fn vec3(x: Option<&Value>) -> bool {
    x.and_then(Value::as_array).is_some_and(|a| a.len() == 3 && a.iter().all(|q| num(Some(q))))
}

fn as_vec3(x: Option<&Value>) -> V3 {
    let a = jv::arr(x);
    let g = |i: usize| jv::as_num(a.get(i)).unwrap_or(f64::NAN);
    [g(0), g(1), g(2)]
}

/// `goodCam(c)`: finite numbers, eye away from the target, up not along the line of sight.
pub fn good_cam(c: Option<&Value>) -> bool {
    let Some(c) = c.filter(|x| jv::truthy(Some(x)) && x.is_object()) else { return false };
    if !vec3(c.get("eye")) || !vec3(c.get("target")) || !vec3(c.get("up")) {
        return false;
    }
    let half = c.get("half").and_then(|x| jv::as_num(Some(x))).filter(|x| x.is_finite() && x.abs() < 1e12);
    if !half.is_some_and(|h| h > 0.0) {
        return false;
    }
    if let Some(lens) = c.get("lens") {
        if lens.as_str() != Some("parallel") && lens.as_str() != Some("perspective") {
            return false;
        }
    }
    let eye = as_vec3(c.get("eye"));
    let target = as_vec3(c.get("target"));
    let up = as_vec3(c.get("up"));
    let d = v::sub(target, eye);
    let l = js::hypot3(d[0], d[1], d[2]);
    let u = js::hypot3(up[0], up[1], up[2]);
    let cr = v::cross(d, up);
    l > 1e-9 && u > 1e-9 && js::hypot3(cr[0], cr[1], cr[2]) > 1e-6 * l * u
}

fn copy_cam(c: &Value) -> Value {
    let arr = |k: &str| Value::Array(jv::arr(c.get(k)).to_vec());
    let lens = if c.get("lens").and_then(Value::as_str) == Some("perspective") { "perspective" } else { "parallel" };
    jv::obj(vec![
        ("eye", arr("eye")),
        ("target", arr("target")),
        ("up", arr("up")),
        ("half", c.get("half").cloned().unwrap_or(Value::Null)),
        ("lens", lens.into()),
    ])
}

fn copy_hide(h: Option<&Value>) -> Value {
    let arr = |k: &str| -> Value {
        let b = h.and_then(|x| x.get(k)).filter(|x| jv::truthy(Some(x)));
        Value::Array(b.map(|x| jv::arr(Some(x)).to_vec()).unwrap_or_default())
    };
    jv::obj(vec![
        ("bodies", arr("bodies")),
        ("sketches", arr("sketches")),
        ("planes", matches!(h.and_then(|x| x.get("planes")), Some(Value::Bool(true))).into()),
    ])
}

fn view_id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b.len() <= 10 && b[0] == b'v' && (b'1'..=b'9').contains(&b[1]) && b[2..].iter().all(u8::is_ascii_digit)
}

fn id_num(v: &Value) -> f64 {
    v.get("id").and_then(Value::as_str).map(|s| js::str_num(&s[1..])).unwrap_or(f64::NAN)
}

/// `addView(doc, { name, cam, hide })` → the view, or null.
pub fn add_view(doc: &mut Value, opts: Option<&Value>) -> Value {
    let o = opts.unwrap_or(&Value::Null);
    let list_len = list_views(doc).len();
    let nm = unique_name(doc, &clean_name(o.get("name")), None);
    if list_len >= MAX_VIEWS || nm.is_empty() || !good_cam(o.get("cam")) {
        return Value::Null;
    }
    let max_id = list_views(doc).iter().map(id_num).fold(0.0f64, |m, x| js::max(m, x));
    let id = format!("v{}", js::num_str(max_id + 1.0));
    let view = jv::obj(vec![
        ("id", id.into()),
        ("name", nm.into()),
        ("cam", copy_cam(o.get("cam").unwrap_or(&Value::Null))),
        ("hide", copy_hide(o.get("hide"))),
    ]);
    if let Some(a) = doc.get_mut("savedViews").and_then(Value::as_array_mut) {
        a.push(view.clone());
    } else {
        jv::set(doc, "savedViews", Value::Array(vec![view.clone()]));
    }
    view
}

/// `renameView(doc, id, name)`: the name taken around the other views, or false when unchanged.
pub fn rename_view(doc: &mut Value, id: &str, name: &str) -> bool {
    let Some(v) = list_views(doc).iter().find(|v| v.get("id").and_then(Value::as_str) == Some(id)).cloned() else { return false };
    let nm = unique_name(doc, &clean_name(Some(&Value::String(name.to_string()))), Some(id));
    if nm.is_empty() || v.get("name").and_then(Value::as_str) == Some(nm.as_str()) {
        return false;
    }
    if let Some(a) = doc.get_mut("savedViews").and_then(Value::as_array_mut)
        && let Some(x) = a.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id))
    {
        jv::set(x, "name", nm.into());
    }
    true
}

/// `updateView(doc, id, { cam, hide })`: "update to what I see now".
pub fn update_view(doc: &mut Value, id: &str, opts: Option<&Value>) -> bool {
    let o = opts.unwrap_or(&Value::Null);
    if find_view(doc, id).is_null() || !good_cam(o.get("cam")) {
        return false;
    }
    if let Some(a) = doc.get_mut("savedViews").and_then(Value::as_array_mut)
        && let Some(x) = a.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id))
    {
        jv::set(x, "cam", copy_cam(o.get("cam").unwrap_or(&Value::Null)));
        jv::set(x, "hide", copy_hide(o.get("hide")));
    }
    true
}

/// `moveView(doc, id, by)`: move a view up (-1) or down (+1).
pub fn move_view(doc: &mut Value, id: &str, by: f64) -> bool {
    let len = list_views(doc).len();
    let Some(i) = list_views(doc).iter().position(|v| v.get("id").and_then(Value::as_str) == Some(id)) else { return false };
    let j = i as f64 + by;
    if j < 0.0 || j >= len as f64 {
        return false;
    }
    let j = j as usize;
    if let Some(a) = doc.get_mut("savedViews").and_then(Value::as_array_mut) {
        a.swap(i, j);
    }
    true
}

/// `removeView(doc, id)`: drop a view, and the key when the last goes.
pub fn remove_view(doc: &mut Value, id: &str) -> bool {
    let Some(i) = list_views(doc).iter().position(|v| v.get("id").and_then(Value::as_str) == Some(id)) else { return false };
    let empty = if let Some(a) = doc.get_mut("savedViews").and_then(Value::as_array_mut) {
        a.remove(i);
        a.is_empty()
    } else {
        false
    };
    if empty {
        jv::del(doc, "savedViews");
    }
    true
}

/// `cleanViews(doc, { body, sketch })`: drop ids that no longer exist.
pub fn clean_views(doc: &mut Value, body: Option<&dyn Fn(&str) -> bool>, sketch: Option<&dyn Fn(&str) -> bool>) {
    if let Some(a) = doc.get_mut("savedViews").and_then(Value::as_array_mut) {
        for view in a.iter_mut() {
            if let Some(h) = view.get_mut("hide")
                && let Some(o) = h.as_object_mut()
            {
                if let Some(f) = body {
                    let keep: Vec<Value> = jv::arr(o.get("bodies")).iter().filter(|x| x.as_str().is_some_and(f)).cloned().collect();
                    o.insert("bodies".into(), Value::Array(keep));
                }
                if let Some(f) = sketch {
                    let keep: Vec<Value> = jv::arr(o.get("sketches")).iter().filter(|x| x.as_str().is_some_and(f)).cloned().collect();
                    o.insert("sketches".into(), Value::Array(keep));
                }
            }
        }
    }
}

fn bad_views() -> Value {
    jv::obj(vec![("views", Value::Array(Vec::new())), ("bad", true.into())])
}

fn ids_ok(x: Option<&Value>) -> bool {
    x.and_then(Value::as_array).is_some_and(|a| {
        a.len() <= MAX_HIDDEN
            && a.iter().all(|q| {
                q.as_str().is_some_and(|s| {
                    let l = js::len16(s);
                    l > 0 && l <= 400
                })
            })
    })
}

/// `readViews(raw)`: the saved views of an opened file → `{ views, bad }`.
pub fn read_views(raw: Option<&Value>) -> Value {
    let Some(raw) = raw.filter(|r| !r.is_null()) else {
        return jv::obj(vec![("views", Value::Array(Vec::new())), ("bad", false.into())]);
    };
    let Some(arr) = raw.as_array().filter(|a| a.len() <= MAX_VIEWS) else { return bad_views() };
    let mut doc = jv::obj(vec![("savedViews", Value::Array(Vec::new()))]);
    let mut seen: HashSet<String> = HashSet::new();
    for v in arr {
        let Some(obj) = v.as_object() else { return bad_views() };
        let id = v.get("id").and_then(Value::as_str);
        let Some(id) = id.filter(|s| view_id_ok(s)) else { return bad_views() };
        if seen.contains(id) {
            return bad_views();
        }
        let Some(name) = v.get("name").and_then(Value::as_str) else { return bad_views() };
        if js::len16(name) > NAME_MAX || clean_name(v.get("name")).is_empty() || !good_cam(v.get("cam")) {
            return bad_views();
        }
        let Some(hide) = v.get("hide").filter(|h| h.is_object()) else { return bad_views() };
        if !ids_ok(hide.get("bodies")) || !ids_ok(hide.get("sketches")) || !matches!(hide.get("planes"), Some(Value::Bool(_))) {
            return bad_views();
        }
        let _ = obj;
        seen.insert(id.to_string());
        let nm = unique_name(&doc, name, None);
        let view = jv::obj(vec![
            ("id", id.into()),
            ("name", nm.into()),
            ("cam", copy_cam(v.get("cam").unwrap_or(&Value::Null))),
            ("hide", copy_hide(Some(hide))),
        ]);
        if let Some(a) = doc.get_mut("savedViews").and_then(Value::as_array_mut) {
            a.push(view);
        }
    }
    let views = doc.get("savedViews").cloned().unwrap_or(Value::Array(Vec::new()));
    jv::obj(vec![("views", views), ("bad", false.into())])
}

/// `blendFrame(a, b, t)`: the frame part-way (eased) from frame a to frame b: the view turns along the shortest
/// rotation, the middle of the view slides, and the zoom changes by the same factor each step.
pub fn blend_frame(a: &Value, b: &Value, t: f64) -> Value {
    let arr = |src: &Value, k: &str| Value::Array(jv::arr(src.get(k)).to_vec());
    if t >= 1.0 {
        return jv::obj(vec![
            ("dir", arr(b, "dir")),
            ("up", arr(b, "up")),
            ("target", arr(b, "target")),
            ("half", b.get("half").cloned().unwrap_or(Value::Null)),
        ]);
    }
    let s = if t <= 0.0 { 0.0 } else { t * t * (3.0 - 2.0 * t) };
    let turn = crate::viewcube::slerp_view(a, b, t);
    let at = as_vec3(a.get("target"));
    let bt = as_vec3(b.get("target"));
    let target: Vec<f64> = (0..3).map(|i| at[i] + (bt[i] - at[i]) * s).collect();
    let ah = jv::as_num(a.get("half")).unwrap_or(f64::NAN);
    let bh = jv::as_num(b.get("half")).unwrap_or(f64::NAN);
    let half = ah * (bh / ah).powf(s);
    jv::obj(vec![
        ("dir", turn.get("dir").cloned().unwrap_or(Value::Null)),
        ("up", turn.get("up").cloned().unwrap_or(Value::Null)),
        ("target", jv::nums(&target)),
        ("half", jv::num(half)),
    ])
}

/// `camFrame(c)`: `{ dir (eye → target), up, target, half }`.
pub fn cam_frame(c: &Value) -> Value {
    let eye = as_vec3(c.get("eye"));
    let target = as_vec3(c.get("target"));
    let d = v::sub(target, eye);
    let l = js::hypot3(d[0], d[1], d[2]);
    let dir = [d[0] / l, d[1] / l, d[2] / l];
    jv::obj(vec![
        ("dir", jv::nums(&dir)),
        ("up", Value::Array(jv::arr(c.get("up")).to_vec())),
        ("target", Value::Array(jv::arr(c.get("target")).to_vec())),
        ("half", c.get("half").cloned().unwrap_or(Value::Null)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    fn cam(eye: [f64; 3], target: [f64; 3], up: [f64; 3], half: f64, lens: &str) -> Value {
        json!({"eye": eye, "target": target, "up": up, "half": half, "lens": lens})
    }
    fn hide(b: &[&str], s: &[&str], planes: bool) -> Value {
        json!({"bodies": b, "sketches": s, "planes": planes})
    }

    #[test]
    fn preserved_views_motion_traces_match_the_js_under_node() {
        // the hashes of `node tests/asm_preserved_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let consts =
            jv::obj(vec![("MAX_VIEWS", jv::unum(MAX_VIEWS)), ("NAME_MAX", jv::unum(NAME_MAX)), ("MAX_HIDDEN", jv::unum(MAX_HIDDEN))]);
        check("consts", &consts, "4f169e5e7652fa49");
        let cn = Value::Array(vec![
            clean_name(Some(&json!("  View  1  "))).into(),
            clean_name(Some(&json!("a\u{0001}b\tc"))).into(),
            clean_name(Some(&Value::Null)).into(),
            clean_name(Some(&json!("x".repeat(120)))).into(),
        ]);
        check("cleanName", &cn, "0ff34cb43253d66d");

        let c0 = cam([10.0, 20.0, 30.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, "parallel");
        let good_cam_cases = Value::Array(vec![
            good_cam(Some(&c0)).into(),
            good_cam(Some(&cam([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, "parallel"))).into(),
            good_cam(Some(&cam([10.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, "parallel"))).into(),
            good_cam(Some(&cam([10.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 50.0, "parallel"))).into(),
            good_cam(Some(&cam([10.0, 20.0, 30.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, "perspective"))).into(),
            good_cam(Some(&cam([10.0, 20.0, 30.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, "odd"))).into(),
            good_cam(Some(&json!({}))).into(),
            good_cam(Some(&Value::Null)).into(),
            good_cam(Some(&cam([10.0, 20.0, 30.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0.0, "parallel"))).into(),
            good_cam(Some(&cam([1e13, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, "parallel"))).into(),
        ]);
        check("goodCam", &good_cam_cases, "bc5484ac356667a6");

        let raw_good = json!([
            {"id": "v1", "name": "Front", "cam": c0.clone(), "hide": hide(&["p1"], &["f1"], false)},
            {"id": "v2", "name": "Front", "cam": cam([0.0, 10.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 25.0, "perspective"), "hide": hide(&[], &[], true)},
            {"id": "v3", "name": "  Side  ", "cam": c0.clone(), "hide": hide(&["p1", "p2"], &["f2"], false)}
        ]);
        let rv_bad = |raw: Value| -> Value {
            let r = read_views(Some(&raw));
            jv::obj(vec![("bad", r.get("bad").cloned().unwrap_or(Value::Null)), ("n", jv::unum(jv::arr(r.get("views")).len()))])
        };
        let b = jv::obj(vec![
            (
                "b1",
                read_views(Some(&json!([{"id": "v1", "name": "A", "cam": c0.clone(), "hide": hide(&[], &[], false)}, {"id": "v1", "name": "B", "cam": c0.clone(), "hide": hide(&[], &[], false)}])))
                    .get("bad")
                    .cloned()
                    .unwrap_or(Value::Null),
            ),
            ("b2", read_views(Some(&json!([{"id": "v01", "name": "A", "cam": c0.clone(), "hide": hide(&[], &[], false)}]))).get("bad").cloned().unwrap_or(Value::Null)),
            ("b3", read_views(Some(&json!([{"id": "v1", "name": "", "cam": c0.clone(), "hide": hide(&[], &[], false)}]))).get("bad").cloned().unwrap_or(Value::Null)),
            ("b4", read_views(Some(&json!([{"id": "v1", "name": "A", "cam": c0.clone(), "hide": {"bodies": [""], "sketches": [], "planes": false}}]))).get("bad").cloned().unwrap_or(Value::Null)),
            ("b5", read_views(Some(&json!([{"id": "v1", "name": "A", "cam": c0.clone(), "hide": {"bodies": [], "sketches": [], "planes": "no"}}]))).get("bad").cloned().unwrap_or(Value::Null)),
            ("b6", read_views(Some(&json!([{"id": "v1", "name": "x".repeat(81), "cam": c0.clone(), "hide": hide(&[], &[], false)}]))).get("bad").cloned().unwrap_or(Value::Null)),
            ("b7", read_views(Some(&json!([{"id": "v1", "name": "A", "cam": cam([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, "parallel"), "hide": hide(&[], &[], false)}]))).get("bad").cloned().unwrap_or(Value::Null)),
        ]);
        let read_views_oracle = Value::Array(vec![
            read_views(None),
            read_views(Some(&json!([]))),
            read_views(Some(&raw_good)),
            rv_bad(json!({})),
            rv_bad(json!([{"id": "v1"}])),
            b,
        ]);
        check("readViews", &read_views_oracle, "3476b90324bfcbde");

        let doc0 = read_views(Some(&raw_good)).get("views").cloned().unwrap_or(Value::Array(Vec::new()));
        let mut doc = jv::obj(vec![("savedViews", doc0.clone())]);
        let added = add_view(
            &mut doc,
            Some(
                &json!({"name": "Front", "cam": cam([5.0, 5.0, 5.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, "parallel"), "hide": hide(&[], &[], false)}),
            ),
        );
        let added_id = added.get("id").and_then(Value::as_str).map(str::to_string).unwrap_or_default();
        let added_empty = add_view(&mut doc, Some(&json!({"name": "   ", "cam": c0.clone(), "hide": hide(&[], &[], false)})));
        let added_bad_cam = add_view(
            &mut doc,
            Some(
                &json!({"name": "X", "cam": cam([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, "parallel"), "hide": hide(&[], &[], false)}),
            ),
        );
        let renamed = rename_view(&mut doc, &added_id, "Front");
        let renamed_same = rename_view(&mut doc, &added_id, "Front 2");
        let missing_rename = rename_view(&mut doc, "v99", "Q");
        let updated = update_view(
            &mut doc,
            "v1",
            Some(
                &json!({"cam": cam([1.0, 2.0, 3.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 10.0, "perspective"), "hide": hide(&["p9"], &["f9"], true)}),
            ),
        );
        let updated_bad = update_view(
            &mut doc,
            "v1",
            Some(&json!({"cam": cam([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 50.0, "parallel"), "hide": hide(&[], &[], false)})),
        );
        let moved = move_view(&mut doc, &added_id, -1.0);
        let moved_bad = move_view(&mut doc, &added_id, -99.0);
        let removed = remove_view(&mut doc, "v3");
        let removed_bad = remove_view(&mut doc, "v99");
        clean_views(&mut doc, Some(&|id| id != "p9"), Some(&|id| id != "f9"));
        // the JS `added` is the live view in doc.savedViews (renamed in place by the ops)
        let added_live = jv::arr(doc.get("savedViews"))
            .iter()
            .find(|v| v.get("id").and_then(Value::as_str) == Some(added_id.as_str()))
            .cloned()
            .unwrap_or(Value::Null);
        let _ = added;
        let ops = jv::obj(vec![
            ("doc", doc.clone()),
            ("added", added_live),
            ("addedEmpty", added_empty),
            ("addedBadCam", added_bad_cam),
            ("renamed", renamed.into()),
            ("renamedSame", renamed_same.into()),
            ("missingRename", missing_rename.into()),
            ("updated", updated.into()),
            ("updatedBad", updated_bad.into()),
            ("moved", moved.into()),
            ("movedBad", moved_bad.into()),
            ("removed", removed.into()),
            ("removedBad", removed_bad.into()),
        ]);
        check("ops", &ops, "6da05acd75c04eb5");

        let doc_u = jv::obj(vec![("savedViews", doc0.clone())]);
        let d1 = default_name(&doc_u, &mut |n| format!("View {n}"));
        let d2 = default_name(&doc_u, &mut |n| if n == 4 { "Front".to_string() } else { format!("Other {n}") });
        let unique = jv::obj(vec![
            ("u1", unique_name(&doc_u, "Side", None).into()),
            ("u2", unique_name(&doc_u, "Front", None).into()),
            ("u3", unique_name(&doc_u, "Side", Some("v1")).into()),
            ("d1", d1.into()),
            ("d2", d2.into()),
            ("fv", find_view(&doc_u, "v2")),
            ("fvNull", find_view(&doc_u, "v99")),
            ("lv", jv::unum(list_views(&doc_u).len())),
            ("lvNull", jv::unum(list_views(&json!({})).len())),
        ]);
        check("unique", &unique, "64896f24129d9091");

        let mut doc_last = jv::obj(vec![("savedViews", Value::Array(vec![jv::arr(Some(&doc0))[0].clone()]))]);
        let ok = remove_view(&mut doc_last, "v1");
        let has_key = doc_last.get("savedViews").is_some();
        check("removeLast", &jv::obj(vec![("ok", ok.into()), ("hasKey", has_key.into())]), "f01ecd6e872c1cf9");
        check("camFrame", &cam_frame(&c0), "c480281e6a4fdd92");

        let inst_ids = vec!["i1".to_string()];
        let joint_ids = vec!["j1".to_string()];
        let rm = |raw: Value| crate::asm_motion::read_motion_spec(Some(&raw), &inst_ids, &joint_ids).unwrap_or(Value::Null);
        let motion = Value::Array(vec![
            crate::asm_motion::read_motion_spec(None, &inst_ids, &joint_ids).unwrap_or(Value::Null),
            rm(json!([])),
            rm(json!({"joint": "j9"})),
            rm(json!({"joint": "j1"})),
            rm(json!({
                "joint": "j1", "key": "Angle", "from": 5, "to": 5000, "duration": 0.0001, "steps": 12.6, "law": "ease-in", "clearance": false, "limit": 3,
                "tracks": [{"inst": "i1", "at": [1, 2, 3], "name": "A"}, {"inst": "i2", "at": [1, 2, 3]}, {"inst": "i1", "at": [4, 5], "name": "x".repeat(100)}, {"inst": "i1", "at": [1, 1e8, 2]}],
                "stop": true, "stopSets": true, "stopIgnore": [["i1", "i1"], ["i1", "i2"], ["i1"]]
            })),
            rm(json!({
                "joint": "j1", "key": "bad key!", "from": -9999999, "to": "x", "duration": 99999, "steps": 0, "law": "BAD LAW", "clearance": true, "limit": -1,
                "tracks": "no", "stop": false
            })),
            rm(json!({"joint": "j1", "stop": false, "stopSets": true, "stopIgnore": "x"})),
        ]);
        check("motion", &motion, "d2a10966e3acdb6c");

        let trace1 = json!({
            "id": "t1", "name": "Path 1", "point": {"inst": "i2", "at": [1, 2, 3], "face": "f1", "off": [0, 1, 0]},
            "study": {"joint": "j3", "key": "angle", "from": 0, "to": 90, "duration": 2, "steps": 24, "law": "ease", "stop": true, "stopVolume": 0.02, "stopIgnore": [["i1", "i2"], ["bad"]]},
            "relativeTo": "i4", "frame": (0..16i64).collect::<Vec<i64>>(), "pts": [[0, 0, 0], [1, 1, 1]], "t": [0, 1], "hidden": true, "stale": true
        });
        let trace2 = json!({"id": "t2", "name": "", "point": {"inst": "i20", "at": null}, "study": {"joint": "j30", "from": 1, "to": 2, "duration": 1, "steps": 2}, "pts": [[0, 0, 0]], "t": [0]});
        let bad_traces = json!([
            null, {"id": "x1", "point": {"inst": "i1"}, "study": {"joint": "j1", "from": 0, "to": 1, "duration": 1, "steps": 1}, "pts": [[0, 0, 0]], "t": [0]},
            {"id": "t3", "point": {"inst": "i1"}, "study": {"joint": "j1", "from": 0, "to": 1, "duration": 1, "steps": 1}, "pts": [], "t": []},
            {"id": "t4", "point": {"inst": "i1"}, "study": {"joint": "j1", "from": 0, "to": 1, "duration": 1, "steps": 1}, "pts": [[0, 0, 0]], "t": []},
            {"id": "t5", "point": {"inst": "i1"}, "study": {"joint": "j1", "from": 0, "to": null, "duration": 1, "steps": 1}, "pts": [[0, 0, 0]], "t": [0]},
            {"id": "t6", "point": {"inst": "i1"}, "study": {"joint": "j1", "from": 0, "to": 1, "duration": 1, "steps": 1}, "pts": [[0, 0]], "t": [0]}
        ]);
        let take = &mut |id: Option<&Value>, re: char| -> Result<String, String> {
            match id.and_then(Value::as_str) {
                Some(s) if crate::re::prefixed_id(s, re) => Ok(s.to_string()),
                _ => Err("bad id".into()),
            }
        };
        let mut tr_json = |raw: Option<&Value>| -> Value {
            let (traces, max_ref) = crate::motion_trace_read::read_traces(raw, take).unwrap_or_default();
            jv::obj(vec![("traces", Value::Array(traces)), ("maxRef", jv::num(max_ref))])
        };
        let mut tr7 = trace2.clone();
        jv::set(&mut tr7, "id", "t7".into());
        jv::set(&mut tr7, "point", json!({"inst": "i1"}));
        let mut s7 = tr7.get("study").cloned().unwrap_or(Value::Null);
        jv::set(&mut s7, "joint", "j1".into());
        jv::set(&mut tr7, "study", s7);
        jv::set(&mut tr7, "relativeTo", "i9".into());
        jv::set(&mut tr7, "stop", true.into());
        let mut tr8 = trace1.clone();
        jv::set(&mut tr8, "id", "t8".into());
        let mut s8 = tr8.get("study").cloned().unwrap_or(Value::Null);
        jv::set(&mut s8, "key", "BAD!".into());
        jv::set(&mut s8, "law", "BAD+LAW".into());
        jv::set(&mut tr8, "study", s8);
        let traces = Value::Array(vec![
            tr_json(None),
            tr_json(Some(&json!({}))),
            tr_json(Some(&json!([trace1.clone(), trace2.clone()]))),
            tr_json(Some(&bad_traces)),
            tr_json(Some(&json!([tr7, tr8]))),
        ]);
        check("traces", &traces, "ca7c9af3b5f92d42");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
