//! sheetmetal.js — sheet metal in PartCraft (DOM-free; 0.4 P15–P17, 0.12 ORS4.3): the features' data, the file reader and
//! the geometry that needs no kernel (the bent profile of an open base flange, bend allowances, bend tables, the flat length).
//!
//! Ported here (slice PAR-009, sheet-mesh 3/5): the type tables and `SHEET_DEFAULTS`, the limits, the predicates
//! (`usesFlangeSegments`, `usesRebend`, `usesSlitRelief`, `usesFlangeProfile`, `usesSheetOwnBend`, `usesFlangeUpTo`,
//! `usesSheetForm`, `usesSheetJoin`, `usesSheetMetal`, `usesSheetNewer`), the segment plan and reliefs
//! (`segmentPlan`, `segmentReliefs`, `freeSegment`), `flangeLengthTo` and `upToLength`, the bend order and the bend
//! table (`cleanBendOrder`, `bendIds`, `orderBends`, `moveBend`, `bendNote`, `bendTableCsv`, `cleanTable`,
//! `parseTableText`, `tableText`), `lineChain`, `bentProfile` (with `arcSeg`) and `flatOfProfile`. The shared helpers
//! already in [`crate::sheet_mesh`] (`sheetOf`, `ownBendOf`, `bendAllowance`, `outsideSetback`, `bendOf`) are reused;
//! the reader `readSheet` is `crate::readers::read_sheet` and the shape data of `sheet-form.js` its own module
//! [`crate::sheet_form`].
//!
//! Not in this module: the kernel geometry of `sheet-mesh.js` (the solid builders in [`crate::sheet_mesh`] and the
//! installers still to port), and the rest of `sheet-form.js` (the shape footprint and tools).

#[allow(unused_imports)]
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::sheet_mesh::bend_allowance;
use crate::sketch::proto_key;
use crate::spline::P2;
use serde_json::Value;

/// `SHEET_TYPE_LIST`: the sheet metal types, in `FEATURE_LABELS` order.
pub const SHEET_TYPE_LIST: [&str; 13] = [
    "sheetbase",
    "sheetflange",
    "sheetcontour",
    "sheetmiter",
    "sheethem",
    "sheetjog",
    "sheetbend",
    "sheetcorner",
    "sheetseam",
    "sheetjoin",
    "sheetrip",
    "sheetform",
    "sheetconvert",
];
/// `SHEET_BASE`: the base of a new feature's name.
pub const SHEET_BASE: [(&str, &str); 13] = [
    ("sheetbase", "BaseFlange"),
    ("sheetflange", "EdgeFlange"),
    ("sheetcontour", "ContourFlange"),
    ("sheetmiter", "MiterFlange"),
    ("sheethem", "Hem"),
    ("sheetjog", "Jog"),
    ("sheetbend", "SketchedBend"),
    ("sheetcorner", "Corner"),
    ("sheetseam", "CornerSeam"),
    ("sheetjoin", "JoinBend"),
    ("sheetrip", "Rip"),
    ("sheetform", "FormedShape"),
    ("sheetconvert", "ConvertSheet"),
];
/// `SHEET_EXACT_ONLY` (0.12 ORS4.3: the mesh kernel builds every sheet feature).
pub const SHEET_EXACT_ONLY: [&str; 0] = [];
/// `HEMS`.
pub const HEMS: [&str; 4] = ["closed", "open", "teardrop", "rolled"];
/// `CORNERS`.
pub const CORNERS: [&str; 4] = ["miter", "overlap", "underlap", "trim"];
/// `SEGMENTS_MAX`.
pub const SEGMENTS_MAX: usize = 64;
/// `SEAMS` (0.14 MW.277).
pub const SEAMS: [&str; 3] = ["first", "second", "half"];
/// `SEAM_RELIEFS`.
pub const SEAM_RELIEFS: [&str; 3] = ["none", "round", "square"];
/// `TABLE_KINDS`.
pub const TABLE_KINDS: [&str; 3] = ["allowance", "deduction", "k"];
/// `TABLE_MAX_ROWS`.
pub const TABLE_MAX_ROWS: usize = 500;
/// `RELIEFS`.
pub const RELIEFS: [&str; 3] = ["rect", "slit", "none"];
/// `UNFOLDS` (0.16: a flange's own unfold figure).
pub const UNFOLDS: [&str; 2] = ["k", "allowance"];

/// `LIMITS`: the ranges of the sheet metal numbers.
pub fn limit(key: &str) -> (f64, f64) {
    match key {
        "t" => (0.01, 100.0),
        "r" => (0.0, 1000.0),
        "k" => (0.0, 0.5),
        "depth" => (0.01, 1e5),
        "angle" => (1.0, 180.0),
        "length" => (0.01, 1e5),
        "offset" => (0.0, 1e5),
        "upOffset" => (-1e5, 1e5),
        "hemAngle" => (181.0, 330.0),
        "gap" => (0.0, 100.0),
        "jogOffset" => (0.02, 1e4),
        "jogAngle" => (5.0, 150.0),
        "bendAngle" => (1.0, 170.0),
        "ownBa" => (1e-6, 1e5),
        _ => (f64::NAN, f64::NAN),
    }
}

/// `isSheetType`: `SHEET_LABELS[type]` is truthy (a sheet type, or an `Object.prototype` name).
pub fn is_sheet_type(ty: &str) -> bool {
    SHEET_TYPE_LIST.contains(&ty) || proto_key(ty)
}

/// `SHEET_DEFAULTS[type]()`: the defaults of the sheet metal types, `None` for any other type.
pub fn sheet_defaults(ty: &str) -> Option<Vec<(&'static str, Value)>> {
    let n = jv::num;
    Some(match ty {
        "sheetbase" => vec![("t", n(2.0)), ("r", n(2.0)), ("k", n(0.44)), ("depth", n(50.0)), ("reverse", false.into())],
        "sheetflange" => vec![
            ("edge", Value::Null),
            ("angle", n(90.0)),
            ("length", n(20.0)),
            ("flip", false.into()),
            ("offsets", jv::nums(&[0.0, 0.0])),
            ("relief", "rect".into()),
            ("reliefWidth", n(2.0)),
        ],
        "sheetcontour" => vec![("edge", Value::Null), ("sketch", Value::Null), ("flip", false.into()), ("offsets", jv::nums(&[0.0, 0.0]))],
        "sheetmiter" => {
            vec![("edges", Value::Array(Vec::new())), ("angle", n(90.0)), ("length", n(20.0)), ("flip", false.into()), ("gap", n(0.5))]
        }
        "sheethem" => vec![
            ("edge", Value::Null),
            ("hem", "closed".into()),
            ("length", n(10.0)),
            ("gap", n(1.0)),
            ("r", n(1.0)),
            ("angle", n(210.0)),
            ("flip", false.into()),
            ("offsets", jv::nums(&[0.0, 0.0])),
        ],
        "sheetjog" => vec![
            ("sketch", Value::Null),
            ("offset", n(10.0)),
            ("angle", n(90.0)),
            ("r", Value::Null),
            ("flip", false.into()),
            ("swap", false.into()),
        ],
        "sheetbend" => {
            vec![("sketch", Value::Null), ("angle", n(90.0)), ("r", Value::Null), ("flip", false.into()), ("swap", false.into())]
        }
        "sheetcorner" => vec![("flanges", Value::Array(Vec::new())), ("corner", "overlap".into()), ("gap", n(0.2))],
        "sheetconvert" => vec![("face", Value::Null), ("r", n(2.0)), ("k", n(0.44))],
        "sheetrip" => vec![("edge", Value::Null), ("sketch", Value::Null), ("gap", Value::Null)],
        "sheetform" => {
            let d = crate::sheet_form::form_defaults("dimple", 1.0);
            let mut kv: Vec<(&'static str, Value)> = vec![("sketch", Value::Null), ("face", Value::Null)];
            for k in ["shape", "diameter", "depth", "top", "length", "width", "height", "angle", "flip"] {
                kv.push((k, d.get(k).cloned().unwrap_or(Value::Null)));
            }
            kv
        }
        "sheetseam" => {
            vec![("edges", Value::Array(Vec::new())), ("seam", "half".into()), ("gap", n(0.2)), ("relief", "none".into()), ("size", n(4.0))]
        }
        "sheetjoin" => vec![("edges", Value::Array(Vec::new())), ("r", Value::Null)],
        _ => return None,
    })
}

fn features(part: &Value) -> &[Value] {
    jv::arr(part.get("features"))
}

fn in_list(v: Option<&Value>, xs: &[&str]) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| xs.contains(&s))
}

/// `usesFlangeSegments(part)`.
pub fn uses_flange_segments(part: &Value) -> bool {
    features(part).iter().any(|f| {
        (jv::s(f, "type") == "sheetflange" && jv::truthy(f.get("segments")))
            || (jv::s(f, "type") == "sheetcorner" && jv::is_str(f.get("corner"), "trim"))
    })
}
/// `usesRebend(part)` (0.15 MW.896: Convert with a new inside radius or picked bends).
pub fn uses_rebend(part: &Value) -> bool {
    features(part).iter().any(|f| {
        jv::s(f, "type") == "sheetconvert"
            && ((f.get("bendR").is_some_and(|v| !v.is_null())) || jv::as_arr(f.get("bends")).is_some_and(|a| !a.is_empty()))
    })
}
/// `usesSlitRelief(part)`.
pub fn uses_slit_relief(part: &Value) -> bool {
    features(part).iter().any(|f| jv::s(f, "type") == "sheetflange" && jv::is_str(f.get("relief"), "slit"))
}
/// `usesFlangeProfile(part)`.
pub fn uses_flange_profile(part: &Value) -> bool {
    features(part).iter().any(|f| jv::s(f, "type") == "sheetflange" && jv::truthy(f.get("profile")))
}
/// `usesSheetOwnBend(part)` (0.16).
pub fn uses_sheet_own_bend(part: &Value) -> bool {
    features(part).iter().any(|f| jv::s(f, "type") == "sheetflange" && jv::truthy(f.get("unfold")))
}
/// `usesFlangeUpTo(part)` (0.14 MW.137).
pub fn uses_flange_up_to(part: &Value) -> bool {
    features(part).iter().any(|f| jv::s(f, "type") == "sheetflange" && jv::truthy(f.get("upTo")))
}
/// `usesSheetForm(part)`.
pub fn uses_sheet_form(part: &Value) -> bool {
    features(part).iter().any(|f| jv::s(f, "type") == "sheetform")
}
/// `usesSheetJoin(part)`.
pub fn uses_sheet_join(part: &Value) -> bool {
    features(part).iter().any(|f| jv::s(f, "type") == "sheetjoin")
}
/// `usesSheetMetal(part)`.
pub fn uses_sheet_metal(part: &Value) -> bool {
    features(part).iter().any(|f| is_sheet_type(jv::s(f, "type")))
}
/// `usesSheetNewer(part)`.
pub fn uses_sheet_newer(part: &Value) -> bool {
    features(part).iter().any(|f| {
        jv::truthy(f.get("table"))
            || (SHEET_TYPE_LIST.contains(&jv::s(f, "type")) && jv::s(f, "type") != "sheetbase" && jv::s(f, "type") != "sheetflange")
    })
}

// ---------------------------------------------------------------- segments on one edge (0.15)

fn seg_num(s: &Value, k: &str) -> f64 {
    jv::finite(s.get(k)).unwrap_or(f64::NAN)
}

/// `segmentPlan(segments, len, gap)`: the indices of `segments` in order along the edge, or the words that refuse them.
pub fn segment_plan(segments: &[Value], len: f64, gap: f64) -> Result<Vec<usize>, String> {
    let n = |v: f64| js::fixed_num(v, 4);
    let eps = 1e-6 * js::max(1.0, len);
    let mut order: Vec<usize> = (0..segments.len()).collect();
    order.sort_by(|&a, &b| {
        let d = seg_num(&segments[a], "start") - seg_num(&segments[b], "start");
        if d == 0.0 || d.is_nan() {
            // `|| a - b`: NaN is falsy in JS, so a NaN difference falls through to the index
            if d == 0.0 {
                a.cmp(&b)
            } else if d.is_nan() {
                a.cmp(&b)
            } else {
                a.cmp(&b)
            }
        } else if d < 0.0 {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    });
    for (i, s) in segments.iter().enumerate() {
        let end = seg_num(s, "start") + seg_num(s, "width");
        if end > len + eps {
            return Err(t("sheet.seg.err.past", &[("n", F::from(i + 1)), ("end", F::from(n(end))), ("len", F::from(n(len)))]));
        }
    }
    for k in 1..order.len() {
        let i = order[k - 1];
        let j = order[k];
        let (a, b) = (&segments[i], &segments[j]);
        let space = seg_num(b, "start") - (seg_num(a, "start") + seg_num(a, "width"));
        if space >= gap - eps {
            continue;
        }
        let key = if space < -eps { "sheet.seg.err.overlap" } else { "sheet.seg.err.touch" };
        return Err(t(key, &[("a", F::from(i.min(j) + 1)), ("b", F::from(i.max(j) + 1)), ("gap", F::from(n(gap)))]));
    }
    Ok(order)
}

/// `segmentReliefs(segments, order, len, w)`: the bend relief cuts beside the segments, as `[from, to]` along the edge.
pub fn segment_reliefs(segments: &[Value], order: &[usize], len: f64, w: f64) -> Vec<[f64; 2]> {
    let eps = 1e-6 * js::max(1.0, len);
    let mut out: Vec<[f64; 2]> = Vec::new();
    let Some(&first_i) = order.first() else { return out };
    let Some(&last_i) = order.last() else { return out };
    let Some(first) = segments.get(first_i) else { return out };
    let Some(last) = segments.get(last_i) else { return out };
    let end = seg_num(last, "start") + seg_num(last, "width");
    if seg_num(first, "start") > eps {
        out.push([js::max(0.0, seg_num(first, "start") - w), seg_num(first, "start")]);
    }
    for k in 1..order.len() {
        let Some(a) = segments.get(order[k - 1]) else { continue };
        let Some(b) = segments.get(order[k]) else { continue };
        let from = seg_num(a, "start") + seg_num(a, "width");
        let to = seg_num(b, "start");
        if to - from <= 2.0 * w + eps {
            out.push([from, to]);
        } else {
            out.push([from, from + w]);
            out.push([to - w, to]);
        }
    }
    if len - end > eps {
        out.push([end, js::min(len, end + w)]);
    }
    out.into_iter().filter(|[a, b]| b - a > eps).collect()
}

/// `freeSegment(segments, len, gap, length, angle)`: a new segment in the widest free stretch of the edge, or null.
pub fn free_segment(segments: &[Value], len: f64, gap: f64, length: f64, angle: f64) -> Option<Value> {
    let mut order: Vec<usize> = (0..segments.len()).collect();
    order.sort_by(|&a, &b| {
        let d = seg_num(&segments[a], "start") - seg_num(&segments[b], "start");
        if d == 0.0 || d.is_nan() {
            a.cmp(&b)
        } else if d < 0.0 {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    });
    let mut free: Vec<[f64; 2]> = Vec::new();
    let mut at = 0.0f64;
    for &i in &order {
        let s = &segments[i];
        free.push([at, seg_num(s, "start") - gap]);
        at = js::max(at, seg_num(s, "start") + seg_num(s, "width") + gap);
    }
    free.push([at, len]);
    let mut best = free[0];
    for b in &free[1..] {
        if b[1] - b[0] > best[1] - best[0] {
            best = *b;
        }
    }
    let room = best[1] - best[0];
    if !(room >= js::max(1.0, gap)) {
        return None;
    }
    let width = js::fixed_num(js::min(room, js::max(1.0, len / 4.0)), 3);
    Some(jv::obj(vec![
        ("start", jv::num(js::fixed_num(best[0] + (room - width) / 2.0, 3))),
        ("width", jv::num(width)),
        ("length", jv::num(length)),
        ("angle", jv::num(angle)),
    ]))
}

// ---------------------------------------------------------------- a flange that ends level with a point (0.14 MW.137)

/// `flangeLengthTo(legStart, legDir, point, offset)`: how far the point lies along the leg, plus offset.
pub fn flange_length_to(leg_start: [f64; 3], leg_dir: [f64; 3], point: [f64; 3], offset: f64) -> f64 {
    let d = [point[0] - leg_start[0], point[1] - leg_start[1], point[2] - leg_start[2]];
    (d[0] * leg_dir[0] + d[1] * leg_dir[1] + d[2] * leg_dir[2]) / js::hypot3(leg_dir[0], leg_dir[1], leg_dir[2]) + offset
}

/// `upToLength(f, measure)` → `{ L, info?, note? }` (the leg length the flange is built with).
pub struct UpTo {
    pub l: f64,
    pub info: Option<Value>,
    pub note: Option<String>,
}

/// `upToLength(f, measure)`: the length up to the point, or the last typed length with the note why.
pub fn up_to_length(f: &Value, measure: impl FnOnce() -> Result<f64, String>) -> UpTo {
    if !jv::truthy(f.get("upTo")) {
        return UpTo { l: jv::n(f, "length"), info: None, note: None };
    }
    let typed = js::fixed_num(jv::n(f, "length"), 4);
    let (len_min, len_max) = limit("length");
    let mut note: Option<String> = None;
    match measure() {
        Ok(used) => {
            if used >= len_min && used <= len_max {
                return UpTo { l: used, info: Some(jv::obj(vec![("lengthUsed", jv::num(used))])), note: None };
            }
            let key = if used < len_min { "sheet.upto.warn.behind" } else { "sheet.upto.warn.range" };
            note = Some(t(key, &[("len", F::from(js::fixed_num(used, 4))), ("typed", F::from(typed))]));
        }
        Err(e) => {
            note = Some(t("sheet.upto.warn.lost", &[("why", F::from(e)), ("typed", F::from(typed))]));
        }
    }
    let length = jv::n(f, "length");
    UpTo { l: length, info: Some(jv::obj(vec![("lengthUsed", jv::num(length)), ("typed", true.into())])), note }
}

// ---------------------------------------------------------------- bend numbers (0.14 MW.399)

/// `cleanBendOrder(o)`: the ids that are strings, once each; a stray entry is dropped, never an error.
pub fn clean_bend_order(o: Option<&Value>) -> Vec<String> {
    let Some(a) = o.and_then(Value::as_array) else { return Vec::new() };
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    for v in a {
        if let Some(s) = v.as_str()
            && !s.is_empty()
            && js::len16(s) <= 80
            && !seen.iter().any(|x| x == s)
        {
            seen.push(s.to_string());
            out.push(s.to_string());
        }
    }
    out.truncate(5000);
    out
}

/// `bendIds(bends, fids)`: gives each bend a stable id (`"f12.0"`), its feature's id and its index among them.
pub fn bend_ids(bends: &mut [Value], fids: Option<&[Value]>) {
    let mut n: Vec<(String, f64)> = Vec::new();
    for (i, b) in bends.iter_mut().enumerate() {
        let f = match fids {
            Some(fs) => fs.get(i).cloned().unwrap_or(Value::Null),
            None => b.get("fid").cloned().unwrap_or(Value::Null),
        };
        if !jv::truthy(Some(&f)) {
            continue;
        }
        let key = js::string_of(Some(&f));
        let k = match n.iter_mut().find(|(s, _)| *s == key) {
            Some((_, k)) => {
                let v = *k;
                *k += 1.0;
                v
            }
            None => {
                n.push((key.clone(), 1.0));
                0.0
            }
        };
        jv::set(b, "id", format!("{key}.{}", js::num_str(k)).into());
    }
}

/// `orderBends(bends, order)`: the bends in the person's order with `no` (1, 2, …) set; the input is not changed.
pub fn order_bends(bends: &[Value], order: Option<&Value>) -> Vec<Value> {
    let list: Vec<Value> = bends.iter().map(jv::json_copy).collect();
    let mut by_id: Vec<(Option<String>, usize)> = Vec::new();
    for (i, b) in list.iter().enumerate() {
        if let Some(id) = b.get("id") {
            let key = js::string_of(Some(id));
            if !by_id.iter().any(|(k, _)| k.as_deref() == Some(key.as_str())) {
                by_id.push((Some(key), i));
            }
        }
    }
    let mut first: Vec<usize> = Vec::new();
    for id in clean_bend_order(order) {
        if let Some(pos) = by_id.iter().position(|(k, _)| k.as_deref() == Some(id.as_str())) {
            let (_, idx) = by_id.remove(pos);
            first.push(idx);
        }
    }
    let rest: Vec<usize> = (0..list.len()).filter(|i| !first.contains(i)).collect();
    let all: Vec<usize> = first.into_iter().chain(rest).collect();
    all.into_iter()
        .enumerate()
        .map(|(i, idx)| {
            let mut b = list[idx].clone();
            jv::set(&mut b, "no", jv::num(js::f(i) + 1.0));
            b
        })
        .collect()
}

/// `moveBend(bends, order, i, d)`: the ids as numbered now, with the one at index i moved by d (−1 up, +1 down).
pub fn move_bend(bends: &[Value], order: Option<&Value>, i: f64, d: f64) -> Vec<Value> {
    let ids: Vec<String> = order_bends(bends, order).iter().map(|b| js::string_of(b.get("id"))).collect();
    let j = i + d;
    let n = js::f(ids.len());
    if i < 0.0 || j < 0.0 || i >= n || j >= n {
        return ids.into_iter().map(Value::String).collect();
    }
    let (Some(ii), Some(jj)) = (js::idx(i), js::idx(j)) else {
        return ids.into_iter().map(Value::String).collect();
    };
    let mut ids = ids;
    if ii < ids.len() && jj < ids.len() {
        ids.swap(ii, jj);
    }
    ids.into_iter().map(Value::String).collect()
}

/// `bendNote(b, words)`: the note on a bend line in a DXF: "1 UP 90° R2".
pub fn bend_note(b: &Value, words: (&str, &str)) -> String {
    let no = if jv::truthy(b.get("no")) { format!("{} ", js::string_of(b.get("no"))) } else { String::new() };
    let dir = if jv::truthy(b.get("up")) { words.0 } else { words.1 };
    let angle = js::fixed_num(jv::n(b, "angle"), 2);
    let r = js::fixed_num(jv::n(b, "r"), 3);
    format!("{no}{dir} {}° R{}", js::num_str(angle), js::num_str(r))
}

/// `bendTableCsv(bends, sheet, head, words)`: the bend table as CSV text (the unit is in the column name).
pub fn bend_table_csv(bends: &[Value], sheet: &Value, head: &Value, words: (&str, &str)) -> String {
    let q = |v: &str| -> String {
        if v.chars().any(|c| matches!(c, '"' | ',' | '\n' | '\r' | ';')) {
            format!("\"{}\"", v.replace('"', "\"\""))
        } else {
            v.to_string()
        }
    };
    let num = |v: Option<&Value>| -> String {
        match v.and_then(Value::as_f64) {
            Some(x) if x.is_finite() => js::num_str(js::fixed_num(x, 6)),
            _ => String::new(),
        }
    };
    let head_s = |k: &str| js::string_of(head.get(k));
    let mut rows: Vec<Vec<String>> = Vec::new();
    rows.push(vec![head_s("no"), head_s("name"), head_s("dir"), head_s("angle"), head_s("r"), head_s("ba"), head_s("ded")]);
    for b in bends {
        let angle_ge_180 = jv::finite(b.get("angle")).is_some_and(|a| a >= 180.0 - 1e-9);
        rows.push(vec![
            js::string_of(b.get("no")),
            js::string_of(b.get("name")),
            (if jv::truthy(b.get("up")) { words.0 } else { words.1 }).to_string(),
            num(b.get("angle")),
            num(b.get("r")),
            num(b.get("ba")),
            if angle_ge_180 { String::new() } else { num(b.get("deduction")) },
        ]);
    }
    rows.push(Vec::new());
    rows.push(vec![head_s("t"), num(sheet.get("t"))]);
    rows.push(if jv::truthy(sheet.get("table")) {
        let kind = sheet.get("table").map_or("", |tb| jv::s(tb, "kind"));
        vec![head_s("table"), kind.to_string()]
    } else {
        vec![head_s("k"), num(sheet.get("k"))]
    });
    let mut out: Vec<String> = rows.iter().map(|r| r.iter().map(|c| q(c)).collect::<Vec<_>>().join(",")).collect();
    out.push(String::new());
    out.join("\r\n")
}

// ---------------------------------------------------------------- bend tables (0.12 ORS4.3): the person's own shop figures

/// `cleanTable(tb)`: a clean copy of a bend table `{ kind, rows }`, or null when it is not one.
pub fn clean_table(tb: Option<&Value>) -> Option<Value> {
    let tb = tb.filter(|t| jv::truthy(Some(t)) && jv::is_obj_like(Some(t)))?;
    let kind = tb.get("kind").and_then(Value::as_str)?;
    if !TABLE_KINDS.contains(&kind) {
        return None;
    }
    let rows_in = tb.get("rows").and_then(Value::as_array)?;
    if rows_in.is_empty() || rows_in.len() > TABLE_MAX_ROWS {
        return None;
    }
    let mut rows: Vec<Value> = Vec::new();
    for row in rows_in {
        let Some(r) = row.as_array() else { return None };
        if r.len() != 4 || !r.iter().all(|v| v.as_f64().is_some_and(f64::is_finite)) {
            return None;
        }
        let (tt, rr, a, v) = (
            r[0].as_f64().unwrap_or(f64::NAN),
            r[1].as_f64().unwrap_or(f64::NAN),
            r[2].as_f64().unwrap_or(f64::NAN),
            r[3].as_f64().unwrap_or(f64::NAN),
        );
        if !(tt > 0.0 && tt <= 100.0 && rr >= 0.0 && rr <= 1000.0 && a > 0.0 && a <= 330.0 && v >= 0.0 && v <= 1e5) {
            return None;
        }
        if kind == "k" && v > 1.0 {
            return None;
        }
        if kind == "deduction" && a >= 180.0 {
            return None;
        }
        rows.push(jv::nums(&[tt, rr, a, v]));
    }
    Some(jv::obj(vec![("kind", kind.into()), ("rows", Value::Array(rows))]))
}

/// `parseTableText(text, kind)`: rows from text, or `{ error, line }`.
pub fn parse_table_text(text: &str, kind: &str) -> Value {
    let mut rows: Vec<Value> = Vec::new();
    let mut first = true;
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    for (i, raw) in lines.iter().enumerate() {
        let ln = js::trim(raw);
        if ln.is_empty() {
            continue;
        }
        let other = ln.contains(';') || ln.contains('\t');
        let mut cells: Vec<String> = Vec::new();
        if other {
            for c in ln.split([';', '\t']) {
                let c = js::trim(c);
                if !c.is_empty() {
                    cells.push(c.replacen(',', ".", 1));
                }
            }
        } else {
            // /\s*,\s*|\s+/
            let cs: Vec<char> = ln.chars().collect();
            let mut i = 0;
            let mut cur = String::new();
            let is_ws = |c: char| js::is_ws(c);
            while i < cs.len() {
                if is_ws(cs[i]) || cs[i] == ',' {
                    // try comma: optional whitespace, comma, optional whitespace
                    let mut j = i;
                    while j < cs.len() && is_ws(cs[j]) {
                        j += 1;
                    }
                    let comma = j < cs.len() && cs[j] == ',';
                    if comma {
                        j += 1;
                        while j < cs.len() && is_ws(cs[j]) {
                            j += 1;
                        }
                        if !cur.is_empty() {
                            cells.push(js::trim(&cur).to_string());
                            cur.clear();
                        }
                        i = j;
                    } else {
                        // whitespace run
                        while i < cs.len() && is_ws(cs[i]) {
                            i += 1;
                        }
                        if !cur.is_empty() {
                            cells.push(js::trim(&cur).to_string());
                            cur.clear();
                        }
                    }
                } else {
                    cur.push(cs[i]);
                    i += 1;
                }
            }
            if !cur.is_empty() {
                cells.push(js::trim(&cur).to_string());
            }
        }
        let cells: Vec<String> = cells.into_iter().filter(|x| !x.is_empty()).collect();
        let vals: Vec<f64> = cells.iter().map(|c| js::str_num(c)).collect();
        if first && !cells.is_empty() && vals.iter().all(|v| v.is_nan()) {
            first = false;
            continue;
        }
        first = false;
        if cells.len() != 4 || vals.iter().any(|v| !v.is_finite()) {
            return jv::obj(vec![("error", "columns".into()), ("line", jv::num(js::f(i) + 1.0))]);
        }
        let row_v = Value::Array(vals.iter().map(|&x| jv::num(x)).collect());
        if clean_table(Some(&jv::obj(vec![("kind", kind.into()), ("rows", Value::Array(vec![row_v]))]))).is_none() {
            return jv::obj(vec![("error", "range".into()), ("line", jv::num(js::f(i) + 1.0))]);
        }
        rows.push(Value::Array(vals.iter().map(|&x| jv::num(x)).collect()));
        if rows.len() > TABLE_MAX_ROWS {
            return jv::obj(vec![("error", "many".into()), ("line", jv::num(js::f(i) + 1.0))]);
        }
    }
    if rows.is_empty() {
        jv::obj(vec![("error", "empty".into()), ("line", jv::num(0.0))])
    } else {
        jv::obj(vec![("rows", Value::Array(rows))])
    }
}

fn join_cells(r: &Value) -> String {
    jv::arr(Some(r))
        .iter()
        .map(|x| match x {
            Value::Number(_) => js::num_str(x.as_f64().unwrap_or(f64::NAN)),
            Value::String(s) => s.clone(),
            _ => String::new(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `tableText(tb)`: the rows as text (`""` for no table).
pub fn table_text(tb: Option<&Value>) -> String {
    let Some(tb) = tb.filter(|t| jv::truthy(Some(t))) else { return String::new() };
    jv::arr(tb.get("rows")).iter().map(join_cells).collect::<Vec<_>>().join("\n")
}

// ---------------------------------------------------------------- the bent profile of an open base flange

/// `lineChain(segs)`: one open chain through segments `[[a, b], …]` → its points end to end, or null.
pub fn line_chain(segs: &[[[f64; 2]; 2]]) -> Option<Vec<P2>> {
    if segs.is_empty() {
        return None;
    }
    let mut m = 1.0f64;
    for s in segs {
        for p in s {
            m = js::max(m, js::hypot2(p[0], p[1]));
        }
    }
    let tol = 1e-6 * m;
    let same = |a: P2, b: P2| js::hypot2(a[0] - b[0], a[1] - b[1]) <= tol;
    let deg = |p: P2| -> f64 { segs.iter().map(|s| if same(s[0], p) { 1.0 } else { 0.0 } + if same(s[1], p) { 1.0 } else { 0.0 }).sum() };
    let mut start: Option<P2> = None;
    'outer: for s in segs {
        for p in s {
            if deg(*p) == 1.0 {
                start = Some(*p);
                break 'outer;
            }
        }
    }
    let start = start?;
    let mut used = vec![false; segs.len()];
    let mut used_n = 0usize;
    let mut pts: Vec<P2> = vec![start];
    let mut cur = start;
    while used_n < segs.len() {
        let k = segs.iter().enumerate().position(|(i, s)| !used[i] && (same(s[0], cur) || same(s[1], cur)))?;
        used[k] = true;
        used_n += 1;
        cur = if same(segs[k][0], cur) { segs[k][1] } else { segs[k][0] };
        pts.push(cur);
    }
    if pts.iter().enumerate().all(|(i, p)| i == 0 || deg(*p) <= 2.0) { Some(pts) } else { None }
}

fn unit2(a: P2) -> P2 {
    let l = js::hypot2(a[0], a[1]);
    [a[0] * (1.0 / l), a[1] * (1.0 / l)]
}
fn left2(a: P2) -> P2 {
    [-a[1], a[0]]
}
fn add2(a: P2, b: P2) -> P2 {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub2(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul2(a: P2, k: f64) -> P2 {
    [a[0] * k, a[1] * k]
}
fn dot2(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross2(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn pt2v(p: P2) -> Value {
    jv::pt2(p)
}

/// `arcSeg(id, c, r, a, b, ccw)`: an arc segment in profileFaces' form, from a to b about c (the short way unless ccw).
pub fn arc_seg(id: &str, c: P2, r: f64, a: P2, b: P2, ccw: bool) -> Value {
    let a0 = js::atan2(a[1] - c[1], a[0] - c[0]);
    let a1 = js::atan2(b[1] - c[1], b[0] - c[0]);
    let mut sw = a1 - a0;
    if ccw {
        while sw <= 0.0 {
            sw += 2.0 * core::f64::consts::PI;
        }
    } else {
        while sw >= 0.0 {
            sw -= 2.0 * core::f64::consts::PI;
        }
    }
    let mid = [c[0] + r * js::cos(a0 + sw / 2.0), c[1] + r * js::sin(a0 + sw / 2.0)];
    let mut pts: Vec<Value> = Vec::new();
    for i in 0..=16 {
        let tt = a0 + sw * js::f(i) / 16.0;
        pts.push(jv::pt2([c[0] + r * js::cos(tt), c[1] + r * js::sin(tt)]));
    }
    jv::obj(vec![
        ("id", id.into()),
        ("type", "arc".into()),
        ("a", pt2v(a)),
        ("b", pt2v(b)),
        ("c", pt2v(c)),
        ("r", jv::num(r)),
        ("mid", pt2v(mid)),
        ("pts", Value::Array(pts)),
    ])
}

/// `bentProfile(pts, { t, r, side })`: the bent profile of an open base flange; refuses a leg too short for its bends.
pub fn bent_profile(pts: &[P2], th: f64, r: f64, side: f64) -> Result<Value, String> {
    if pts.len() < 2 {
        return Err("bentProfile: a path of two or more points.".to_string());
    }
    let n = pts.len();
    let mut dirs: Vec<P2> = Vec::new();
    for i in 0..n - 1 {
        let d = sub2(pts[i + 1], pts[i]);
        if !(js::hypot2(d[0], d[1]) > 1e-9) {
            return Err(t("sheet.err.zero_line", &[]));
        }
        dirs.push(unit2(d));
    }
    struct Bend {
        i: usize,
        theta: f64,
        r_in: f64,
        r_out: f64,
        r_path: f64,
        r_off: f64,
        d: f64,
        c: P2,
    }
    let mut bends: Vec<Bend> = Vec::new();
    let mut trim = vec![0.0f64; n];
    for i in 1..n - 1 {
        let u = dirs[i - 1];
        let w = dirs[i];
        let theta = js::atan2(cross2(u, w), dot2(u, w));
        if theta.abs() < 1e-9 {
            return Err(t("sheet.err.straight_on", &[]));
        }
        if (theta.abs() - core::f64::consts::PI).abs() < 1e-6 {
            return Err(t("sheet.err.fold_back", &[]));
        }
        let toward = side * js::sign(theta) > 0.0;
        let r_path = if toward { r + th } else { r };
        let r_off = if toward { r } else { r + th };
        let d = r_path * js::tan(theta.abs() / 2.0);
        let c = add2(pts[i], add2(mul2(left2(u), js::sign(theta) * r_path), mul2(u, -d)));
        bends.push(Bend { i, theta, r_in: r, r_out: r + th, r_path, r_off, d, c });
        trim[i] = d;
    }
    for j in 0..n - 1 {
        let l = js::hypot2(pts[j + 1][0] - pts[j][0], pts[j + 1][1] - pts[j][1]);
        let used = (if j > 0 { trim[j] } else { 0.0 }) + (if j + 2 < n { trim[j + 1] } else { 0.0 });
        if used > l + 1e-9 {
            return Err(t(
                "sheet.err.short_leg",
                &[("n", F::from(j + 1)), ("len", F::from(js::fixed_num(l, 4))), ("need", F::from(js::fixed_num(used, 4)))],
            ));
        }
    }
    let off = |p: P2, dir_idx: usize| -> P2 { add2(p, mul2(left2(dirs[dir_idx]), side * th)) };
    enum PSeg {
        Line { a: P2, b: P2 },
        Arc { c: P2, r: f64, a: P2, b: P2, ccw: bool },
    }
    let mut path: Vec<PSeg> = Vec::new();
    let mut cur = pts[0];
    for j in 0..n - 1 {
        let end = if j + 2 < n { sub2(pts[j + 1], mul2(dirs[j], trim[j + 1])) } else { pts[j + 1] };
        path.push(PSeg::Line { a: cur, b: end });
        if j + 2 < n {
            let b = &bends[j];
            let next = add2(pts[j + 1], mul2(dirs[j + 1], trim[j + 1]));
            path.push(PSeg::Arc { c: b.c, r: b.r_path, a: end, b: next, ccw: b.theta > 0.0 });
            cur = next;
        }
    }
    let mut offs: Vec<PSeg> = Vec::new();
    for (k, s) in path.iter().enumerate() {
        let lines_before = path[..k].iter().filter(|x| matches!(x, PSeg::Line { .. })).count();
        match s {
            PSeg::Line { a, b } => offs.push(PSeg::Line { a: off(*a, lines_before), b: off(*b, lines_before) }),
            PSeg::Arc { a, b, .. } => {
                let j = lines_before.saturating_sub(1);
                let bs = &bends[j];
                offs.push(PSeg::Arc { c: bs.c, r: bs.r_off, a: off(*a, j), b: off(*b, j + 1), ccw: bs.theta > 0.0 });
            }
        }
    }
    let mut segs: Vec<Value> = Vec::new();
    let mut id = 0u64;
    let mut push_line = |a: P2, b: P2, segs: &mut Vec<Value>, id: &mut u64| {
        segs.push(jv::obj(vec![
            ("id", format!("s{}", *id).into()),
            ("type", "line".into()),
            ("a", pt2v(a)),
            ("b", pt2v(b)),
            ("pts", Value::Array(vec![pt2v(a), pt2v(b)])),
        ]));
        *id += 1;
    };
    let mut push_arc = |c: P2, r: f64, a: P2, b: P2, ccw: bool, segs: &mut Vec<Value>, id: &mut u64| {
        segs.push(arc_seg(&format!("s{}", *id), c, r, a, b, ccw));
        *id += 1;
    };
    for s in &path {
        match s {
            PSeg::Line { a, b } => push_line(*a, *b, &mut segs, &mut id),
            PSeg::Arc { c, r, a, b, ccw } => push_arc(*c, *r, *a, *b, *ccw, &mut segs, &mut id),
        }
    }
    let last_b = match offs.last() {
        Some(PSeg::Line { b, .. }) | Some(PSeg::Arc { b, .. }) => *b,
        None => pts[0],
    };
    push_line(pts[n - 1], last_b, &mut segs, &mut id);
    for s in offs.iter().rev() {
        match s {
            PSeg::Line { a, b } => push_line(*b, *a, &mut segs, &mut id),
            PSeg::Arc { c, r, a, b, ccw } => push_arc(*c, *r, *b, *a, !*ccw, &mut segs, &mut id),
        }
    }
    let first_a = match offs.first() {
        Some(PSeg::Line { a, .. }) | Some(PSeg::Arc { a, .. }) => *a,
        None => pts[0],
    };
    push_line(first_a, pts[0], &mut segs, &mut id);
    let mut poly: Vec<Value> = Vec::new();
    for s in &segs {
        let pts_v = jv::arr(s.get("pts"));
        let take = pts_v.len().saturating_sub(1);
        poly.extend(pts_v.iter().take(take).cloned());
    }
    let mut straights: Vec<Value> = Vec::new();
    for j in 0..n - 1 {
        let l = js::hypot2(pts[j + 1][0] - pts[j][0], pts[j + 1][1] - pts[j][1]);
        let s = l - (if j > 0 { trim[j] } else { 0.0 }) - (if j + 2 < n { trim[j + 1] } else { 0.0 });
        straights.push(jv::num(s));
    }
    let bends_v: Vec<Value> = bends
        .iter()
        .map(|b| {
            jv::obj(vec![
                ("i", jv::num(js::f(b.i))),
                ("theta", jv::num(b.theta)),
                ("rIn", jv::num(b.r_in)),
                ("rOut", jv::num(b.r_out)),
                ("rPath", jv::num(b.r_path)),
                ("rOff", jv::num(b.r_off)),
                ("d", jv::num(b.d)),
                ("c", pt2v(b.c)),
            ])
        })
        .collect();
    Ok(jv::obj(vec![
        ("loop", jv::obj(vec![("segs", Value::Array(segs)), ("poly", Value::Array(poly))])),
        ("bends", Value::Array(bends_v)),
        ("straights", Value::Array(straights)),
    ]))
}

/// `flatOfProfile(bp, t, k)`: the flat length of a bent profile and its bend centre-lines.
pub fn flat_of_profile(bp: &Value, th: f64, k: f64) -> Value {
    let mut x = 0.0f64;
    let mut lines: Vec<Value> = Vec::new();
    let straights = jv::arr(bp.get("straights"));
    let bends = jv::arr(bp.get("bends"));
    for (j, s) in straights.iter().enumerate() {
        x += s.as_f64().unwrap_or(f64::NAN);
        let Some(b) = bends.get(j) else { continue };
        let ba = bend_allowance(jv::n(b, "theta").abs(), jv::n(b, "rIn"), th, k);
        lines.push(jv::obj(vec![
            ("at", jv::num(x + ba / 2.0)),
            ("from", jv::num(x)),
            ("to", jv::num(x + ba)),
            ("angle", jv::num(jv::n(b, "theta") * 180.0 / core::f64::consts::PI)),
            ("r", jv::num(jv::n(b, "rIn"))),
            ("ba", jv::num(ba)),
        ]));
        x += ba;
    }
    jv::obj(vec![("length", jv::num(x)), ("lines", Value::Array(lines))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bent_profile_turns_and_lays_flat() {
        let bp = bent_profile(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], 2.0, 2.0, 1.0).expect("profile");
        assert_eq!(bp.pointer("/loop/segs/1/type").and_then(Value::as_str), Some("arc"));
        assert_eq!(bp.pointer("/bends/0/i").and_then(Value::as_f64), Some(1.0));
        let flat = flat_of_profile(&bp, 2.0, 0.44);
        let len = flat.get("length").and_then(Value::as_f64).unwrap_or(0.0);
        let want = 6.0 + (core::f64::consts::FRAC_PI_2 * (2.0 + 0.44 * 2.0)) + 6.0;
        assert!((len - want).abs() < 1e-9, "{len} != {want}");
    }

    #[test]
    fn a_segment_plan_refuses_overlap_and_orders() {
        let segs = vec![
            jv::obj(vec![("start", jv::num(20.0)), ("width", jv::num(10.0))]),
            jv::obj(vec![("start", jv::num(0.0)), ("width", jv::num(10.0))]),
        ];
        assert_eq!(segment_plan(&segs, 100.0, 0.5).ok(), Some(vec![1, 0]));
        let bad = vec![
            jv::obj(vec![("start", jv::num(0.0)), ("width", jv::num(10.0))]),
            jv::obj(vec![("start", jv::num(10.2)), ("width", jv::num(10.0))]),
        ];
        assert!(segment_plan(&bad, 100.0, 0.5).is_err());
        assert_eq!(segment_reliefs(&segs, &[1, 0], 100.0, 2.0), vec![[10.0, 12.0], [18.0, 20.0], [30.0, 32.0]]);
    }

    #[test]
    fn a_line_chain_walks_one_open_chain_or_refuses() {
        let segs = [[[0.0, 0.0], [10.0, 0.0]], [[20.0, 0.0], [10.0, 0.0]]];
        assert_eq!(line_chain(&segs), Some(vec![[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]));
        let loop_ = [[[0.0, 0.0], [10.0, 0.0]], [[10.0, 0.0], [0.0, 0.0]]];
        assert_eq!(line_chain(&loop_), None);
    }
}
