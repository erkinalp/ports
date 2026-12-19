//! `quantities/curtains.js` — curtains and blinds for the windows of a room (0.13 MW.54). Host-free; one unit in and the
//! same unit out (mm). Canonical in lib/quantities/.
//!
//! THE DOCUMENT a project keeps (property set CadCraft_Curtains on IfcProject):
//!   { format: 'cadcraft-curtains', version: 1, settings: CURTAIN_DEFAULTS, windows: { <window key>: 'curtain' |
//!   'blind' | 'both' | 'none' } }. A window with no entry takes choice_for: a window gets a curtain, a glazed door none.
//!
//! THE SUMS (every length in one unit; a window is { offset, width, sill, height }, the room { height }):
//!   share      windows of one wall whose edges are closer than shareGap hang on one rod (group_rods). A gap equal to
//!              shareGap does not share.
//!   rod        from `past` beyond the left edge of the first window to `past` beyond the right edge of the last:
//!              rod = (right − left) + 2 × past. One window: width + 2 × past.
//!   rod height the highest window top in the group + `above`, but not above the room's height.
//!   hangs to   end 'floor': floorGap above the floor · 'sill': the lowest sill of the group · 'below': `below` under
//!              that sill (not under the floor).
//!   drop       rod height − where it hangs to (never below 0).
//!   width      the finished width of the curtain, closed: equal to the rod.
//!   widths     lengths of fabric side by side: ceil((rod × fullness + 2 × sideHem × panels) / fabricWidth), at least
//!              1 per panel. A pair (panels 2) is two curtains alike: each panel takes the same number of widths, so an
//!              odd number is rounded up to the next even one (5 → 6).
//!   cut        one length of fabric: drop + hem + heading.   fabric = widths × cut.   tape = widths × fabricWidth.
//!   hooks      ceil(tape / hookSpacing) + one at the end of each panel.
//!   blind      inside the opening: width − 2 × inset, drop = the opening's height. Over: width + 2 × side, drop =
//!              height + top.
//! Results are whole units (rounded to 1; mm here). The counts are whole numbers.
//!
//!   clean_curtain_settings(raw) → settings   clean_curtains(raw) → { doc, errors: [{code, at}] }
//!   group_rods(windows, settings) → [{ items, left, right, rod, top, sill }]
//!   curtain_for(winOrGroup, room, settings, panels) → { rod, width, drop, hangsTo, rodHeight, widths, cut, fabric,
//!   tape, hooks, panels }   blind_for(win, settings) → { width, drop }
//!   curtain_rows(rooms, doc) → [{ room, kind, windows, curtain?|blind? }…]

use crate::jv;
use serde_json::{Map, Value, json};

pub const CURTAIN_FORMAT: &str = "cadcraft-curtains";
pub const CHOICES: [&str; 4] = ["curtain", "blind", "both", "none"];
pub const ENDS: [&str; 3] = ["floor", "sill", "below"];
pub const FITS: [&str; 2] = ["inside", "over"];
const LEN: f64 = 1e5;

const D_PAST: f64 = 150.0;
const D_ABOVE: f64 = 100.0;
const D_END: &str = "floor";
const D_BELOW: f64 = 150.0;
const D_FLOOR_GAP: f64 = 10.0;
const D_FULLNESS: f64 = 2.0;
const D_FABRIC_WIDTH: f64 = 1400.0;
const D_HEM: f64 = 150.0;
const D_HEADING: f64 = 100.0;
const D_SIDE_HEM: f64 = 50.0;
const D_HOOK_SPACING: f64 = 100.0;
const D_SHARE_GAP: f64 = 300.0;
const D_FIT: &str = "inside";
const D_SIDE: f64 = 50.0;
const D_TOP: f64 = 75.0;
const D_INSET: f64 = 5.0;

fn num(v: Option<&Value>, lo: f64, hi: f64, zero: bool) -> Option<f64> {
    let x = v.and_then(Value::as_f64)?;
    if x.is_finite() && (if zero { x >= lo } else { x > lo }) && x <= hi { Some(x) } else { None }
}

fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}

fn up(x: f64) -> f64 {
    (x - 1e-9).ceil()
}

fn js_round(x: f64) -> f64 {
    cc_m3d::js::round(x)
}

fn as_num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// `CURTAIN_DEFAULTS`.
pub fn curtain_defaults() -> Value {
    json!({
        "past": D_PAST, "above": D_ABOVE, "end": D_END, "below": D_BELOW, "floorGap": D_FLOOR_GAP, "fullness": D_FULLNESS,
        "fabricWidth": D_FABRIC_WIDTH, "hem": D_HEM, "heading": D_HEADING, "sideHem": D_SIDE_HEM, "hookSpacing": D_HOOK_SPACING,
        "shareGap": D_SHARE_GAP, "pair": false,
        "blind": { "fit": D_FIT, "side": D_SIDE, "top": D_TOP, "inset": D_INSET },
    })
}

/// The choice of a window with no entry: a curtain on a window, nothing on a door.
pub fn choice_for(doc: Option<&Value>, win: &Value) -> String {
    let key = match win.get("key") {
        None | Some(Value::Null) => String::new(),
        Some(x) => jv::to_string(Some(x)),
    };
    let c = doc.and_then(|d| d.get("windows")).and_then(|w| w.get(&key)).and_then(Value::as_str).filter(|s| CHOICES.contains(s));
    match c {
        Some(v) => v.to_string(),
        None => {
            if truthy(win.get("door")) {
                "none".to_string()
            } else {
                "curtain".to_string()
            }
        }
    }
}

/// `cleanCurtainSettings(raw)`.
pub fn clean_curtain_settings(raw: &Value) -> Value {
    let empty = Value::Object(Map::new());
    let r = raw;
    let b = r.get("blind").filter(|v| v.is_object()).cloned().unwrap_or_else(|| empty.clone());
    let len = |k: &str, zero: bool, def: f64| num(r.get(k), 0.0, LEN, zero).unwrap_or(def);
    let end = r.get("end").and_then(Value::as_str).filter(|e| ENDS.contains(e)).unwrap_or(D_END);
    let fit = b.get("fit").and_then(Value::as_str).filter(|e| FITS.contains(e)).unwrap_or(D_FIT);
    json!({
        "past": len("past", true, D_PAST),
        "above": len("above", true, D_ABOVE),
        "end": end,
        "below": len("below", true, D_BELOW),
        "floorGap": len("floorGap", true, D_FLOOR_GAP),
        "fullness": num(r.get("fullness"), 0.0, 10.0, false).unwrap_or(D_FULLNESS),
        "fabricWidth": len("fabricWidth", false, D_FABRIC_WIDTH),
        "hem": len("hem", true, D_HEM),
        "heading": len("heading", true, D_HEADING),
        "sideHem": len("sideHem", true, D_SIDE_HEM),
        "hookSpacing": len("hookSpacing", false, D_HOOK_SPACING),
        "shareGap": len("shareGap", true, D_SHARE_GAP),
        "pair": r.get("pair") == Some(&Value::Bool(true)),
        "blind": {
            "fit": fit,
            "side": num(b.get("side"), 0.0, LEN, true).unwrap_or(D_SIDE),
            "top": num(b.get("top"), 0.0, LEN, true).unwrap_or(D_TOP),
            "inset": num(b.get("inset"), 0.0, LEN, true).unwrap_or(D_INSET),
        },
    })
}

/// `emptyCurtains()`.
pub fn empty_curtains() -> Value {
    json!({ "format": CURTAIN_FORMAT, "version": 1, "settings": clean_curtain_settings(&Value::Null), "windows": {} })
}

/// `cleanCurtains(raw)` → { doc, errors: [{ code, at }] }.
pub fn clean_curtains(raw: &Value) -> Value {
    let mut doc = empty_curtains();
    let mut errors: Vec<Value> = Vec::new();
    if !raw.is_object() {
        return json!({ "doc": doc, "errors": errors });
    }
    if let Some(f) = raw.get("format") {
        if f.as_str() != Some(CURTAIN_FORMAT) {
            errors.push(json!({ "code": "format", "at": "format" }));
            return json!({ "doc": doc, "errors": errors });
        }
    }
    let settings = clean_curtain_settings(raw.get("settings").unwrap_or(&Value::Null));
    let mut windows = Map::new();
    if let Some(Value::Object(ws)) = raw.get("windows") {
        for (k, v) in ws {
            if k.is_empty() || k.encode_utf16().count() > 64 {
                errors.push(json!({ "code": "window", "at": cc_m3d::js::slice16(k, 40) }));
                continue;
            }
            if !v.as_str().is_some_and(|s| CHOICES.contains(&s)) {
                errors.push(json!({ "code": "choice", "at": k }));
                continue;
            }
            windows.insert(k.clone(), v.clone());
        }
    }
    if let Some(o) = doc.as_object_mut() {
        o.insert("settings".into(), settings);
        o.insert("windows".into(), Value::Object(windows));
    }
    json!({ "doc": doc, "errors": errors })
}

fn win_key_num(w: &Value, k: &str) -> f64 {
    as_num(w.get(k))
}

fn sorted_windows(list: &[Value]) -> Vec<Value> {
    let mut v: Vec<Value> = list.to_vec();
    v.sort_by(|a, b| {
        let oa = as_num(a.get("offset"));
        let ob = as_num(b.get("offset"));
        oa.partial_cmp(&ob)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(as_num(a.get("width")).partial_cmp(&as_num(b.get("width"))).unwrap_or(std::cmp::Ordering::Equal))
    });
    v
}

/// `groupRods(windows, settings)`.
pub fn group_rods(windows: &Value, settings: &Value) -> Vec<Value> {
    let s = clean_curtain_settings(settings);
    let share_gap = as_num(s.get("shareGap"));
    let past = as_num(s.get("past"));
    let list = sorted_windows(&windows.as_array().cloned().unwrap_or_default());
    struct Grp {
        items: Vec<Value>,
        left: f64,
        right: f64,
    }
    let mut out: Vec<Grp> = Vec::new();
    for w in list {
        let off = win_key_num(&w, "offset");
        let wid = win_key_num(&w, "width");
        let joined = out.last_mut().is_some_and(|g| {
            if off - g.right < share_gap {
                g.items.push(w.clone());
                g.right = g.right.max(off + wid);
                true
            } else {
                false
            }
        });
        if !joined {
            out.push(Grp { items: vec![w], left: off, right: off + wid });
        }
    }
    out.into_iter()
        .map(|g| {
            let tops: Vec<f64> = g.items.iter().map(|w| as_num(w.get("sill")) + as_num(w.get("height"))).collect();
            let sills: Vec<f64> = g.items.iter().map(|w| as_num(w.get("sill"))).collect();
            let top = tops.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let sill = sills.iter().cloned().fold(f64::INFINITY, f64::min);
            json!({
                "items": g.items,
                "left": g.left,
                "right": g.right,
                "rod": js_round(g.right - g.left + 2.0 * past),
                "top": top,
                "sill": sill,
            })
        })
        .collect()
}

/// `curtainFor(winOrGroup, room, settings, panels)`.
pub fn curtain_for(win_or_group: &Value, room: &Value, settings: &Value, panels: Option<f64>) -> Value {
    let s = clean_curtain_settings(settings);
    let g = if truthy(win_or_group.get("items")) {
        win_or_group.clone()
    } else {
        group_rods(&Value::Array(vec![win_or_group.clone()]), &s).into_iter().next().unwrap_or(Value::Null)
    };
    let past = as_num(s.get("past"));
    let above = as_num(s.get("above"));
    let end = s.get("end").and_then(Value::as_str).unwrap_or("");
    let below = as_num(s.get("below"));
    let floor_gap = as_num(s.get("floorGap"));
    let fullness = as_num(s.get("fullness"));
    let fabric_width = as_num(s.get("fabricWidth"));
    let hem = as_num(s.get("hem"));
    let heading = as_num(s.get("heading"));
    let side_hem = as_num(s.get("sideHem"));
    let hook_spacing = as_num(s.get("hookSpacing"));
    let pair = s.get("pair") == Some(&Value::Bool(true));
    let rod = g.get("rod").and_then(Value::as_f64).unwrap_or_else(|| js_round(as_num(g.get("right")) - as_num(g.get("left")) + 2.0 * past));
    let n = panels.unwrap_or(if pair { 2.0 } else { 1.0 });
    let top = g.get("top").and_then(Value::as_f64).unwrap_or_else(|| as_num(g.get("sill")) + as_num(g.get("height")));
    let sill = as_num(g.get("sill"));
    let room_h = as_num(room.get("height"));
    let rod_height = js_round(if room_h > 0.0 { room_h.min(top + above) } else { top + above });
    let hangs_to = js_round(match end {
        "floor" => floor_gap,
        "sill" => sill,
        _ => (sill - below).max(0.0),
    });
    let drop = (rod_height - hangs_to).max(0.0);
    let mut widths = up((rod * fullness + 2.0 * side_hem * n) / fabric_width).max(n);
    if n > 1.0 && widths % n != 0.0 {
        widths += n - (widths % n);
    }
    let cut = drop + hem + heading;
    let tape = widths * fabric_width;
    json!({
        "rod": rod,
        "width": rod,
        "drop": drop,
        "hangsTo": hangs_to,
        "rodHeight": rod_height,
        "widths": widths,
        "cut": cut,
        "fabric": widths * cut,
        "tape": tape,
        "hooks": up(tape / hook_spacing) + n,
        "panels": n,
    })
}

/// `blindFor(win, settings)`.
pub fn blind_for(win: &Value, settings: &Value) -> Value {
    let s = clean_curtain_settings(settings);
    let b = s.get("blind").cloned().unwrap_or(Value::Null);
    let fit = b.get("fit").and_then(Value::as_str).unwrap_or("");
    let side = as_num(b.get("side"));
    let top = as_num(b.get("top"));
    let inset = as_num(b.get("inset"));
    if fit == "over" {
        json!({ "width": js_round(as_num(win.get("width")) + 2.0 * side), "drop": js_round(as_num(win.get("height")) + top) })
    } else {
        json!({ "width": (js_round(as_num(win.get("width")) - 2.0 * inset)).max(0.0), "drop": js_round(as_num(win.get("height"))) })
    }
}

/// `curtainRows(rooms, doc)` — one entry per rod and per blind, per room in wall order.
pub fn curtain_rows(rooms: &Value, doc: &Value) -> Vec<Value> {
    let s = clean_curtain_settings(doc.get("settings").unwrap_or(&Value::Null));
    let mut out: Vec<Value> = Vec::new();
    for room in rooms.as_array().cloned().unwrap_or_default() {
        for edge in room.get("edges").and_then(Value::as_array).cloned().unwrap_or_default() {
            let mine: Vec<Value> = edge
                .get("openings")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|o| truthy(o.get("key")))
                .collect();
            let want = |kinds: &[&str]| -> Vec<Value> {
                mine.iter().filter(|o| kinds.contains(&choice_for(Some(doc), o).as_str())).cloned().collect()
            };
            for g in group_rods(&Value::Array(want(&["curtain", "both"])), &s) {
                out.push(json!({
                    "room": room,
                    "kind": "curtain",
                    "windows": g.get("items").cloned().unwrap_or(Value::Null),
                    "curtain": curtain_for(&g, &room, &s, None),
                }));
            }
            for o in sorted_windows(&want(&["blind", "both"])) {
                out.push(json!({
                    "room": room,
                    "kind": "blind",
                    "windows": [o.clone()],
                    "blind": blind_for(&o, &s),
                }));
            }
        }
    }
    out
}
