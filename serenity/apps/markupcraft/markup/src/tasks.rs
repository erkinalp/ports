//! `tasks.js` (the pure part) — markups that act (MarkupCraft 0.8 EG.64). No DOM.
//!
//! Any markup can carry a `task`: a title, an assignee (a person, or an assistant reached through MCP), a due day and a
//! link to the thing it is about. The task closes by itself when the thing it is linked to really changes.
//!
//!   task = { title, assignee: { kind: 'person' | 'assistant', name } | null, due: '' | 'YYYY-MM-DD',
//!            state: 'Open' | 'In progress' | 'Done', created (ISO), by,
//!            link: null | { kind: 'region', file, sheet, label, rect, segs, at }
//!                       | { kind: 'element', app, file, element, label, state, tol, at },
//!            closed: null | { at, how: 'change' | 'person' | 'assistant', who, summary } }
//!
//! "Really changes" means the linked thing differs from what it was when the task was made, by more than a tolerance:
//! a drawing region is compared as vector lines (so a re-plot with a new date stamp or the same lines a hair off does
//! not count, a moved wall does); a model element is compared field by field, numbers within a tolerance, volatile
//! fields ignored.
//!
//! `clean_assignee`, `clean_element_state`, `clean_link`, `clean_task`, `clip_segments`, `region_snapshot`,
//! `compare_region`, `compare_element`, `is_task`, `is_overdue`, `today`.
//! Open: the store operations (`setTask`/`clearTask`/`adoptBaselines`/`closeChanged`/`checkTasks`), `taskRow`/
//! `filterTasks`/`taskCsv`, the `task` field on the Markup model and `sidecar.js`.

use crate::js::{num_to_string, to_js_string, truthy};

fn n(x: f64) -> Value {
    serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
}
fn s(x: impl Into<String>) -> Value {
    Value::String(x.into())
}
use crate::vecdiff;
use cc_m3d::js::{hypot2, round as js_round};
use serde_json::{Map, Value, json};

pub const TASK_STATES: [&str; 3] = ["Open", "In progress", "Done"];
pub const ASSIGNEE_KINDS: [&str; 2] = ["person", "assistant"];
pub const LIMITS_TITLE: usize = 200;
pub const LIMITS_SEGS: usize = 300;
pub const LIMITS_KEYS: usize = 60;
pub const LIMITS_TEXT: usize = 200;
pub const LIMITS_NAME: usize = 120;
pub const LIMITS_LABEL: usize = 120;

fn plain(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(x)) => num_to_string(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(x) => to_js_string(x),
    }
}

/// `line(v, max)`: control characters to space, whitespace collapsed, trimmed, cut to max.
fn line(v: Option<&Value>, max: usize) -> String {
    let raw = plain(v);
    let replaced: String = raw.chars().map(|c| if (c as u32) <= 0x1f || c == '\u{7f}' { ' ' } else { c }).collect();
    let mut out = String::new();
    let mut space = false;
    for c in replaced.chars() {
        if c.is_whitespace() {
            if !space {
                out.push(' ');
                space = true;
            }
        } else {
            out.push(c);
            space = false;
        }
    }
    cc_m3d::js::slice16(out.trim(), max)
}

fn fin(v: f64) -> bool {
    v.is_finite() && v.abs() < 1e9
}

fn r1(v: f64) -> f64 {
    js_round(v * 10.0) / 10.0
}

fn num_at(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(x)) => x.as_f64().filter(|x| fin(*x)),
        _ => None,
    }
}

fn date_ok(s: &str) -> bool {
    // /^\d{4}-\d{2}-\d{2}$/ and a date the JS Date accepts (a rolled-over day such as 02-30 passes there too)
    let b = s.as_bytes();
    if b.len() != 10 || b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') {
        return false;
    }
    if !b.iter().enumerate().all(|(i, c)| matches!(i, 4 | 7) || c.is_ascii_digit()) {
        return false;
    }
    let g = |a: usize, b2: usize| s.get(a..b2).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    let (mo, d) = (g(5, 7), g(8, 10));
    (1..=12).contains(&mo) && (1..=31).contains(&d)
}

fn day_or(v: Option<&Value>) -> String {
    let s = plain(v);
    if date_ok(&s) { s } else { String::new() }
}

fn iso_ok(s: &str) -> bool {
    // /^\d{4}-\d{2}-\d{2}T[\d:.]+(Z|[+-]\d\d:?\d\d)$/ and a date the JS Date accepts
    let b = s.as_bytes();
    if b.len() < 20 || b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') || b.get(10) != Some(&b'T') {
        return false;
    }
    if !(b.get(0..4).is_some_and(|d| d.iter().all(u8::is_ascii_digit))
        && b.get(5..7).is_some_and(|d| d.iter().all(u8::is_ascii_digit))
        && b.get(8..10).is_some_and(|d| d.iter().all(u8::is_ascii_digit)))
    {
        return false;
    }
    let g = |a: usize, b2: usize| s.get(a..b2).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    let (mo, d, h, mi) = (g(5, 7), g(8, 10), g(11, 13), g(14, 16));
    if !((1..=12).contains(&mo) && (1..=31).contains(&d) && (0..24).contains(&h) && (0..60).contains(&mi)) || b.get(13) != Some(&b':') {
        return false;
    }
    // the middle: [\d:.]+ up to the zone
    let rest = s.get(16..).unwrap_or("");
    let zone_len = if rest.ends_with('Z') {
        1usize
    } else {
        let zb = rest.as_bytes();
        if zb.len() >= 6 && matches!(zb.get(zb.len() - 6), Some(b'+') | Some(b'-')) && zb.get(zb.len() - 3) == Some(&b':') {
            6
        } else if zb.len() >= 5 && matches!(zb.get(zb.len() - 5), Some(b'+') | Some(b'-')) {
            5
        } else {
            return false;
        }
    };
    let mid = rest.get(..rest.len().saturating_sub(zone_len)).unwrap_or("");
    !mid.is_empty() && mid.chars().all(|c| c.is_ascii_digit() || c == ':' || c == '.')
}

fn iso_or(v: Option<&Value>, fallback: &str) -> String {
    let raw = plain(v);
    // String(v || ''): a falsy value is the empty string
    let t = match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::Bool(false)) => String::new(),
        Some(Value::Number(x)) if x.as_f64() == Some(0.0) => String::new(),
        Some(Value::String(x)) if x.is_empty() => String::new(),
        _ => raw,
    };
    if iso_ok(&t) { t } else { fallback.to_string() }
}

/// `cleanAssignee(a)`.
pub fn clean_assignee(a: Option<&Value>) -> Value {
    let Some(a) = a else { return Value::Null };
    if matches!(a, Value::Null | Value::Bool(false)) {
        return Value::Null;
    }
    if let Value::String(x) = a {
        if x.is_empty() {
            return Value::Null;
        }
        let name = line(Some(a), LIMITS_NAME);
        return if name.is_empty() { Value::Null } else { json!({ "kind": "person", "name": name }) };
    }
    let Some(o) = a.as_object() else { return Value::Null };
    let name = line(o.get("name"), LIMITS_NAME);
    let kind = o.get("kind").and_then(Value::as_str).filter(|k| ASSIGNEE_KINDS.contains(k)).unwrap_or("person").to_string();
    if name.is_empty() && kind != "assistant" {
        return Value::Null;
    }
    json!({ "kind": kind, "name": name })
}

fn key_ok(k: &str) -> bool {
    let b = k.as_bytes();
    !b.is_empty()
        && b.len() <= 40
        && (b.first().is_some_and(u8::is_ascii_alphabetic))
        && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b' ' | b'-'))
}

/// `cleanElementState(s)`.
pub fn clean_element_state(state: Option<&Value>) -> Value {
    let mut out = Map::new();
    let Some(Value::Object(o)) = state else { return Value::Object(out) };
    for (k, v) in o.iter().take(LIMITS_KEYS) {
        if !key_ok(k) {
            continue;
        }
        match v {
            Value::Number(x) if fin(x.as_f64().unwrap_or(f64::NAN)) => {
                out.insert(k.clone(), v.clone());
            }
            Value::Bool(_) | Value::Null => {
                out.insert(k.clone(), v.clone());
            }
            Value::String(_) => {
                out.insert(k.clone(), s(line(Some(v), LIMITS_TEXT)));
            }
            Value::Array(a) if a.len() <= 16 && a.iter().all(|x| num_at(Some(x)).is_some()) => {
                out.insert(k.clone(), Value::Array(a.iter().map(|x| n(num_at(Some(x)).unwrap_or(0.0))).collect()));
            }
            _ => {}
        }
    }
    Value::Object(out)
}

fn seg_list(segs: Option<&Value>) -> Vec<[f64; 4]> {
    let mut out: Vec<[f64; 4]> = Vec::new();
    if let Some(Value::Array(l)) = segs {
        for x in l {
            let Some(a) = x.as_array() else { continue };
            if a.len() != 4 {
                continue;
            }
            let vals: Vec<Option<f64>> = a.iter().map(|v| num_at(Some(v))).collect();
            if vals.iter().all(Option::is_some) {
                out.push([r1(vals[0].unwrap_or(0.0)), r1(vals[1].unwrap_or(0.0)), r1(vals[2].unwrap_or(0.0)), r1(vals[3].unwrap_or(0.0))]);
            }
            if out.len() >= LIMITS_SEGS {
                break;
            }
        }
    }
    out
}

fn segs_json(segs: &[[f64; 4]]) -> Value {
    Value::Array(segs.iter().map(|x| json!([x[0], x[1], x[2], x[3]])).collect())
}

/// `cleanLink(l)` (a region or element link, or null). `now` is the fallback `at`.
pub fn clean_link(l: Option<&Value>, now: &str) -> Value {
    let Some(o) = l.and_then(Value::as_object) else { return Value::Null };
    let at = iso_or(o.get("at"), now);
    match o.get("kind").and_then(Value::as_str) {
        Some("region") => {
            let rect = match o.get("rect").and_then(Value::as_array) {
                Some(a) if a.len() == 4 && a.iter().all(|v| num_at(Some(v)).is_some()) => {
                    let g = |i: usize| num_at(a.get(i)).unwrap_or(0.0);
                    let (x0, y0, x1, y1) = (g(0), g(1), g(2), g(3));
                    [r1(x0.min(x1)), r1(y0.min(y1)), r1(x0.max(x1)), r1(y0.max(y1))]
                }
                _ => return Value::Null,
            };
            let mut m = Map::new();
            m.insert("kind".into(), s("region"));
            m.insert("file".into(), s(line(o.get("file"), 255)));
            m.insert("sheet".into(), s(line(o.get("sheet"), 255)));
            m.insert("label".into(), s(line(o.get("label"), LIMITS_LABEL)));
            m.insert("rect".into(), json!([rect[0], rect[1], rect[2], rect[3]]));
            m.insert("segs".into(), segs_json(&seg_list(o.get("segs"))));
            m.insert("at".into(), s(at));
            Value::Object(m)
        }
        Some("element") => {
            let element = line(o.get("element"), 120);
            if element.is_empty() {
                return Value::Null;
            }
            let tol = match num_at(o.get("tol")) {
                Some(t) if (0.0..=1e6).contains(&t) => t,
                _ => 0.01,
            };
            let mut m = Map::new();
            m.insert("kind".into(), s("element"));
            m.insert("app".into(), s(line(o.get("app"), 40)));
            m.insert("file".into(), s(line(o.get("file"), 255)));
            m.insert("element".into(), s(element));
            m.insert("label".into(), s(line(o.get("label"), LIMITS_LABEL)));
            m.insert("state".into(), clean_element_state(o.get("state")));
            m.insert("tol".into(), n(tol));
            m.insert("at".into(), s(at));
            Value::Object(m)
        }
        _ => Value::Null,
    }
}

/// `cleanTask(raw)`: every field present and in range; null when it is not a task.
pub fn clean_task(raw: Option<&Value>, now: &str) -> Option<Value> {
    let o = raw.and_then(Value::as_object)?;
    let title = line(o.get("title"), LIMITS_TITLE);
    let assignee = clean_assignee(o.get("assignee"));
    let link = clean_link(o.get("link"), now);
    if title.is_empty() && assignee.is_null() && link.is_null() {
        return None;
    }
    let c = o.get("closed").filter(|x| x.is_object());
    let state = match o.get("state").and_then(Value::as_str) {
        Some(x) if TASK_STATES.contains(&x) => x,
        _ => {
            if c.is_some() {
                "Done"
            } else {
                "Open"
            }
        }
    };
    let closed = if state == "Done"
        && let Some(co) = c.and_then(Value::as_object)
    {
        let how = co.get("how").and_then(Value::as_str).filter(|h| ["change", "person", "assistant"].contains(h)).unwrap_or("person");
        json!({ "at": iso_or(co.get("at"), now), "how": how, "who": line(co.get("who"), LIMITS_NAME), "summary": line(co.get("summary"), 400) })
    } else {
        Value::Null
    };
    Some(json!({
        "title": title, "assignee": assignee, "due": day_or(o.get("due")), "state": state,
        "created": iso_or(o.get("created"), now), "by": line(o.get("by"), LIMITS_NAME), "link": link, "closed": closed
    }))
}

/// `clipSegments(segs, box, margin)`: the parts of the segments inside the box (Liang–Barsky clip).
pub fn clip_segments(segs: &[[f64; 4]], box_: [f64; 4], margin: f64) -> Vec<[f64; 4]> {
    let (x0, y0, x1, y1) = (box_[0] - margin, box_[1] - margin, box_[2] + margin, box_[3] + margin);
    let mut out: Vec<[f64; 4]> = Vec::new();
    for sg in segs {
        let (ax, ay, bx, by) = (sg[0], sg[1], sg[2], sg[3]);
        let (dx, dy) = (bx - ax, by - ay);
        let mut t0 = 0.0f64;
        let mut t1 = 1.0f64;
        let mut ok = true;
        for (p, q) in [(-dx, ax - x0), (dx, x1 - ax), (-dy, ay - y0), (dy, y1 - ay)] {
            if p == 0.0 {
                if q < 0.0 {
                    ok = false;
                    break;
                }
                continue;
            }
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    ok = false;
                    break;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    ok = false;
                    break;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
        if ok && t1 - t0 > 1e-9 {
            out.push([ax + dx * t0, ay + dy * t0, ax + dx * t1, ay + dy * t1]);
        }
    }
    out
}

fn total_length(segs: &[[f64; 4]]) -> f64 {
    segs.iter().fold(0.0, |a, sg| a + hypot2(sg[2] - sg[0], sg[3] - sg[1]))
}

/// `regionSnapshot(allSegs, rect, { margin })`: the sheet's lines inside the rectangle (grown), thinned to the limit
/// keeping the longest lines.
pub fn region_snapshot(all_segs: &[[f64; 4]], rect: [f64; 4], margin: f64) -> Value {
    let box_ = [rect[0].min(rect[2]), rect[1].min(rect[3]), rect[0].max(rect[2]), rect[1].max(rect[3])];
    let mut segs = clip_segments(all_segs, box_, margin);
    if segs.len() > LIMITS_SEGS {
        let mut idx: Vec<usize> = (0..segs.len()).collect();
        idx.sort_by(|a, b| {
            let la = hypot2(segs[*a][2] - segs[*a][0], segs[*a][3] - segs[*a][1]);
            let lb = hypot2(segs[*b][2] - segs[*b][0], segs[*b][3] - segs[*b][1]);
            lb.partial_cmp(&la).unwrap_or(std::cmp::Ordering::Equal).then(a.cmp(b))
        });
        idx.truncate(LIMITS_SEGS);
        segs = idx.into_iter().filter_map(|i| segs.get(i).copied()).collect();
    }
    let clean: Vec<[f64; 4]> = segs.iter().map(|x| [r1(x[0]), r1(x[1]), r1(x[2]), r1(x[3])]).collect();
    json!({ "rect": [box_[0], box_[1], box_[2], box_[3]], "segs": segs_json(&clean) })
}

fn segs_of(v: &Value) -> Vec<[f64; 4]> {
    seg_list(v.get("segs"))
}

/// `compareRegion(link, newSegs, { tol, minChange, margin })`: has the drawing inside a region link changed?
pub fn compare_region(link: &Value, new_segs: &[[f64; 4]], tol: f64, min_change: f64, margin: f64) -> Result<Value, String> {
    if link.get("kind").and_then(Value::as_str) != Some("region") {
        return Err("Not a region link.".to_string());
    }
    let rect = match link.get("rect").and_then(Value::as_array) {
        Some(a) if a.len() == 4 => [
            num_at(a.first()).unwrap_or(0.0),
            num_at(a.get(1)).unwrap_or(0.0),
            num_at(a.get(2)).unwrap_or(0.0),
            num_at(a.get(3)).unwrap_or(0.0),
        ],
        _ => return Err("Not a region link.".to_string()),
    };
    let snap = region_snapshot(new_segs, rect, margin);
    let now = segs_of(&snap);
    let before = segs_of(link);
    let d = vecdiff::diff_segments(&before, &now, tol, None, 2.0);
    let removed = total_length(&d.removed);
    let added = total_length(&d.added);
    let total = total_length(&before).max(1.0);
    let changed = (removed + added >= min_change) && (removed + added) / total >= 0.02;
    let mut words: Vec<String> = Vec::new();
    if removed >= min_change {
        words.push(format!("{} points of line taken out", js_round(removed)));
    }
    if added >= min_change {
        words.push(format!("{} points of line put in", js_round(added)));
    }
    let summary = if changed {
        format!("The drawing in the marked area changed: {}.", words.join(", "))
    } else {
        "The drawing in the marked area is the same.".to_string()
    };
    let kept_share = js_round((1.0 - (removed / total).min(1.0)) * 100.0) / 100.0;
    Ok(
        json!({ "changed": changed, "removed": n(js_round(removed)), "added": n(js_round(added)), "keptShare": n(kept_share), "summary": summary }),
    )
}

fn volatile(k: &str) -> bool {
    let l = k.to_lowercase();
    [
        "modified",
        "updated",
        "lastmodified",
        "lastupdated",
        "timestamp",
        "time",
        "date",
        "selected",
        "visible",
        "view",
        "hash",
        "version",
        "revision",
        "undo",
    ]
    .iter()
    .any(|p| l.starts_with(p))
}

fn show_val(v: Option<&Value>) -> String {
    match v {
        None => "nothing".to_string(),
        Some(Value::Array(a)) => format!("[{}]", a.iter().map(|x| plain(Some(x))).collect::<Vec<_>>().join(", ")),
        Some(Value::String(x)) => format!("\"{x}\""),
        Some(x) => plain(Some(x)),
    }
}

fn val_same(x: &Value, y: &Value, t: f64) -> bool {
    match (x, y) {
        (Value::Number(a), Value::Number(b)) => (a.as_f64().unwrap_or(f64::NAN) - b.as_f64().unwrap_or(f64::NAN)).abs() <= t,
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter().zip(b.iter()).all(|(p, q)| match (p, q) {
                    (Value::Number(pa), Value::Number(qb)) => {
                        (pa.as_f64().unwrap_or(f64::NAN) - qb.as_f64().unwrap_or(f64::NAN)).abs() <= t
                    }
                    _ => false,
                })
        }
        _ => x == y,
    }
}

/// `compareElement(link, now, { tol })`: has the model element changed? `now` = its state now, or None when it is gone.
pub fn compare_element(link: &Value, now: Option<&Value>, tol: Option<f64>) -> Result<Value, String> {
    if link.get("kind").and_then(Value::as_str) != Some("element") {
        return Err("Not an element link.".to_string());
    }
    let now_v = match now {
        None | Some(Value::Null) => {
            return Ok(json!({ "changed": true, "gone": true, "diffs": [], "summary": "The element is no longer in the model." }));
        }
        Some(x) => x,
    };
    let empty = Map::new();
    let a = link.get("state").and_then(Value::as_object).unwrap_or(&empty);
    let b_clean = clean_element_state(Some(now_v));
    let b = b_clean.as_object().cloned().unwrap_or_default();
    if a.is_empty() {
        return Ok(json!({ "changed": false, "gone": false, "baseline": true, "state": b_clean,
            "diffs": [], "summary": "The element's state was recorded; the task closes when it changes." }));
    }
    let t = tol.filter(|x| fin(*x)).or_else(|| num_at(link.get("tol"))).unwrap_or(0.01);
    let mut keys: Vec<String> = a.keys().cloned().collect();
    for k in b.keys() {
        if !a.contains_key(k) {
            keys.push(k.clone());
        }
    }
    let mut diffs: Vec<Value> = Vec::new();
    for k in keys {
        if volatile(&k) {
            continue;
        }
        let in_a = a.get(&k);
        let in_b = b.get(&k);
        match (in_a, in_b) {
            (Some(av), Some(bv)) => {
                if !val_same(av, bv, t) {
                    diffs.push(json!({ "key": k, "from": av, "to": bv }));
                }
            }
            (None, Some(bv)) => diffs.push(json!({ "key": k, "to": bv })),
            (Some(av), None) => diffs.push(json!({ "key": k, "from": av })),
            (None, None) => {}
        }
    }
    let shown: Vec<String> = diffs
        .iter()
        .take(4)
        .map(|d| format!("{} {} → {}", d.get("key").and_then(Value::as_str).unwrap_or(""), show_val(d.get("from")), show_val(d.get("to"))))
        .collect();
    let summary = if diffs.is_empty() {
        "The element is the same.".to_string()
    } else {
        let more = if diffs.len() > 4 { format!(" and {} more.", diffs.len() - 4) } else { ".".to_string() };
        format!("The element changed: {}{}", shown.join("; "), more)
    };
    Ok(json!({ "changed": !diffs.is_empty(), "gone": false, "diffs": diffs, "summary": summary }))
}

/// `isTask(m)`: does the markup carry a task?
pub fn is_task(m: &Value) -> bool {
    m.get("task").is_some_and(|x| truthy(Some(x)))
}

/// `today()`: the day of an ISO time.
pub fn today(now: &str) -> String {
    now.chars().take(10).collect()
}

/// `isOverdue(task, day)`.
pub fn is_overdue(task: &Value, day: &str) -> bool {
    let due = task.get("due").and_then(Value::as_str).unwrap_or("");
    let state = task.get("state").and_then(Value::as_str).unwrap_or("");
    !due.is_empty() && state != "Done" && due < day
}
