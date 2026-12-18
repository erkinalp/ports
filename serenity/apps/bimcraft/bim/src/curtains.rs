//! quantities/curtains.js — curtains and blinds for the windows of a room (0.13 MW.54; the JavaScript 0.14.0
//! `app/quantities/curtains.js`). Host-free: no DOM, one unit in and the same unit out (BimCraft: millimetres).
//!
//! The document a project keeps: `{ format: "cadcraft-curtains", version: 1, settings, windows: { <key>: choice } }`.
//! Choices: curtain, blind, both, none. A window with no entry takes the default: a curtain on a window, nothing on a
//! door. The sums: windows of one wall closer than `shareGap` hang on one rod; a pair gets an even number of fabric
//! widths; results are whole units (rounded to 1); counts are whole numbers.

#![allow(clippy::arithmetic_side_effects)]

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde_json::{Map, Value as J, json};

use crate::js::{max, min, round};

pub const CURTAIN_FORMAT: &str = "cadcraft-curtains";
pub const CHOICES: [&str; 4] = ["curtain", "blind", "both", "none"];
pub const ENDS: [&str; 3] = ["floor", "sill", "below"];
pub const FITS: [&str; 2] = ["inside", "over"];
const LEN: f64 = 1e5;

#[derive(Debug, Clone, PartialEq)]
pub struct BlindSettings {
    pub fit: String,
    pub side: f64,
    pub top: f64,
    pub inset: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurtainSettings {
    pub past: f64,
    pub above: f64,
    pub end: String,
    pub below: f64,
    pub floor_gap: f64,
    pub fullness: f64,
    pub fabric_width: f64,
    pub hem: f64,
    pub heading: f64,
    pub side_hem: f64,
    pub hook_spacing: f64,
    pub share_gap: f64,
    pub pair: bool,
    pub blind: BlindSettings,
}

impl Default for CurtainSettings {
    fn default() -> Self {
        CurtainSettings {
            past: 150.0,
            above: 100.0,
            end: "floor".into(),
            below: 150.0,
            floor_gap: 10.0,
            fullness: 2.0,
            fabric_width: 1400.0,
            hem: 150.0,
            heading: 100.0,
            side_hem: 50.0,
            hook_spacing: 100.0,
            share_gap: 300.0,
            pair: false,
            blind: BlindSettings { fit: "inside".into(), side: 50.0, top: 75.0, inset: 5.0 },
        }
    }
}

fn num_ok(v: Option<f64>, lo: f64, hi: f64, zero: bool) -> Option<f64> {
    let v = v?;
    if v.is_finite() && if zero { v >= lo } else { v > lo } && v <= hi { Some(v) } else { None }
}

fn json_num(v: Option<&J>) -> Option<f64> {
    v.and_then(J::as_f64).filter(|x| x.is_finite())
}

impl CurtainSettings {
    /// `cleanCurtainSettings(raw)`: every field that is not a number in range, or not one of the words, is the default.
    pub fn from_json(raw: Option<&J>) -> CurtainSettings {
        let d = CurtainSettings::default();
        let Some(r) = raw.filter(|v| v.is_object()) else { return d };
        let len = |k: &str, zero: bool, def: f64| num_ok(json_num(r.get(k)), 0.0, LEN, zero).unwrap_or(def);
        let end = match r.get("end").and_then(J::as_str) {
            Some(x) if ENDS.contains(&x) => x,
            _ => d.end.as_str(),
        }
        .to_string();
        let b_raw = r.get("blind").filter(|v| v.is_object());
        let b = d.blind.clone();
        let blind = BlindSettings {
            fit: match b_raw.and_then(|x| x.get("fit")).and_then(J::as_str) {
                Some(x) if FITS.contains(&x) => x,
                _ => b.fit.as_str(),
            }
            .to_string(),
            side: num_ok(b_raw.and_then(|x| json_num(x.get("side"))), 0.0, LEN, true).unwrap_or(b.side),
            top: num_ok(b_raw.and_then(|x| json_num(x.get("top"))), 0.0, LEN, true).unwrap_or(b.top),
            inset: num_ok(b_raw.and_then(|x| json_num(x.get("inset"))), 0.0, LEN, true).unwrap_or(b.inset),
        };
        CurtainSettings {
            past: len("past", true, d.past),
            above: len("above", true, d.above),
            end,
            below: len("below", true, d.below),
            floor_gap: len("floorGap", true, d.floor_gap),
            fullness: num_ok(json_num(r.get("fullness")), 0.0, 10.0, false).unwrap_or(d.fullness),
            fabric_width: len("fabricWidth", false, d.fabric_width),
            hem: len("hem", true, d.hem),
            heading: len("heading", true, d.heading),
            side_hem: len("sideHem", true, d.side_hem),
            hook_spacing: len("hookSpacing", false, d.hook_spacing),
            share_gap: len("shareGap", true, d.share_gap),
            pair: r.get("pair") == Some(&J::Bool(true)),
            blind,
        }
    }

    /// Re-clean a typed setting with the same rules (every function in the JS cleans its input).
    pub fn clean(&self) -> CurtainSettings {
        CurtainSettings::from_json(Some(&self.to_json()))
    }

    pub fn to_json(&self) -> J {
        json!({
            "past": self.past, "above": self.above, "end": self.end, "below": self.below, "floorGap": self.floor_gap,
            "fullness": self.fullness, "fabricWidth": self.fabric_width, "hem": self.hem, "heading": self.heading,
            "sideHem": self.side_hem, "hookSpacing": self.hook_spacing, "shareGap": self.share_gap, "pair": self.pair,
            "blind": { "fit": self.blind.fit, "side": self.blind.side, "top": self.blind.top, "inset": self.blind.inset },
        })
    }
}

/// A window or glazed door in a room's wall edge.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Window {
    pub key: String,
    pub offset: f64,
    pub width: f64,
    pub sill: f64,
    pub height: f64,
    pub door: bool,
}

impl Window {
    pub fn from_json(v: &J) -> Window {
        let f = |k: &str| v.get(k).and_then(J::as_f64).filter(|x| x.is_finite()).unwrap_or(f64::NAN);
        Window {
            key: v.get("key").and_then(J::as_str).unwrap_or("").to_string(),
            offset: f("offset"),
            width: f("width"),
            sill: f("sill"),
            height: f("height"),
            door: v.get("door") == Some(&J::Bool(true)),
        }
    }
}

/// The document kept with the project.
#[derive(Debug, Clone, PartialEq)]
pub struct CurtainDoc {
    pub format: String,
    pub version: i64,
    pub settings: CurtainSettings,
    pub windows: BTreeMap<String, String>,
}

impl Default for CurtainDoc {
    fn default() -> Self {
        CurtainDoc { format: CURTAIN_FORMAT.into(), version: 1, settings: CurtainSettings::default(), windows: BTreeMap::new() }
    }
}

/// One error of `cleanCurtains`: `code` is "format", "window" or "choice"; `at` is the field or key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurtainError {
    pub code: &'static str,
    pub at: String,
}

/// `emptyCurtains()`
pub fn empty_curtains() -> CurtainDoc {
    CurtainDoc::default()
}

/// `cleanCurtains(raw)`: a wrong format or choice is an error, nothing is dropped silently.
pub fn clean_curtains(raw: Option<&J>) -> (CurtainDoc, Vec<CurtainError>) {
    let mut doc = empty_curtains();
    let mut errors: Vec<CurtainError> = Vec::new();
    let Some(r) = raw.filter(|v| v.is_object()) else { return (doc, errors) };
    if let Some(f) = r.get("format")
        && f.as_str() != Some(CURTAIN_FORMAT)
    {
        errors.push(CurtainError { code: "format", at: "format".into() });
        return (doc, errors);
    }
    doc.settings = CurtainSettings::from_json(r.get("settings"));
    if let Some(win_obj) = r.get("windows").and_then(J::as_object) {
        for (k, v) in win_obj {
            if k.is_empty() || k.chars().count() > 64 {
                errors.push(CurtainError { code: "window", at: k.chars().take(40).collect() });
                continue;
            }
            match v.as_str() {
                Some(choice) if CHOICES.contains(&choice) => {
                    doc.windows.insert(k.clone(), choice.to_string());
                }
                _ => errors.push(CurtainError { code: "choice", at: k.clone() }),
            }
        }
    }
    (doc, errors)
}

/// The choice of a window with no entry: a curtain on a window, nothing on a door.
pub fn choice_for(doc: &CurtainDoc, win: &Window) -> &'static str {
    match doc.windows.get(&win.key) {
        Some(c) if CHOICES.contains(&c.as_str()) => match c.as_str() {
            "curtain" => "curtain",
            "blind" => "blind",
            "both" => "both",
            _ => "none",
        },
        _ => {
            if win.door {
                "none"
            } else {
                "curtain"
            }
        }
    }
}

/// A rod group: the windows of one wall hanging on one rod.
#[derive(Debug, Clone, PartialEq)]
pub struct RodGroup {
    pub items: Vec<Window>,
    pub left: f64,
    pub right: f64,
    pub rod: f64,
    pub top: f64,
    pub sill: f64,
}

fn num_diff(a: f64, b: f64) -> Option<Ordering> {
    let d = a - b;
    if d.is_nan() || d == 0.0 {
        None
    } else if d < 0.0 {
        Some(Ordering::Less)
    } else {
        Some(Ordering::Greater)
    }
}

fn sorted(list: &[Window]) -> Vec<Window> {
    let mut v: Vec<Window> = list.to_vec();
    v.sort_by(|a, b| num_diff(a.offset, b.offset).or_else(|| num_diff(a.width, b.width)).unwrap_or(Ordering::Equal));
    v
}

/// `groupRods(windows, settings)`
pub fn group_rods(windows: &[Window], settings: &CurtainSettings) -> Vec<RodGroup> {
    let s = settings.clean();
    let mut out: Vec<RodGroup> = Vec::new();
    for win in sorted(windows) {
        if let Some(g) = out.last_mut()
            && win.offset - g.right < s.share_gap
        {
            g.items.push(win);
            g.right = max(g.right, g.items.last().map_or(g.right, |w| w.offset + w.width));
            continue;
        }
        let right = win.offset + win.width;
        let left = win.offset;
        out.push(RodGroup { items: vec![win], left, right, rod: 0.0, top: 0.0, sill: 0.0 });
    }
    for g in &mut out {
        g.rod = round(g.right - g.left + 2.0 * s.past);
        g.top = g.items.iter().map(|w| w.sill + w.height).fold(f64::NEG_INFINITY, max);
        g.sill = g.items.iter().map(|w| w.sill).fold(f64::INFINITY, min);
    }
    out
}

/// The curtain figures for one window or rod group.
#[derive(Debug, Clone, PartialEq)]
pub struct Curtain {
    pub rod: f64,
    pub width: f64,
    pub drop: f64,
    pub hangs_to: f64,
    pub rod_height: f64,
    pub widths: f64,
    pub cut: f64,
    pub fabric: f64,
    pub tape: f64,
    pub hooks: f64,
    pub panels: f64,
}

impl Curtain {
    pub fn to_json(&self) -> J {
        json!({
            "rod": self.rod, "width": self.width, "drop": self.drop, "hangsTo": self.hangs_to,
            "rodHeight": self.rod_height, "widths": self.widths, "cut": self.cut, "fabric": self.fabric,
            "tape": self.tape, "hooks": self.hooks, "panels": self.panels,
        })
    }
}

fn up(x: f64) -> f64 {
    (x - 1e-9).ceil()
}

/// `curtainFor(group, room, settings, panels)`
pub fn curtain_for_group(g: &RodGroup, room_height: f64, settings: &CurtainSettings, panels: Option<f64>) -> Curtain {
    let s = settings.clean();
    let rod = g.rod;
    let n = panels.unwrap_or(if s.pair { 2.0 } else { 1.0 });
    let top = g.top;
    let sill = g.sill;
    let rod_height = round(if room_height > 0.0 { min(room_height, top + s.above) } else { top + s.above });
    let hangs_to = round(match s.end.as_str() {
        "floor" => s.floor_gap,
        "sill" => sill,
        _ => max(0.0, sill - s.below),
    });
    let drop = max(0.0, rod_height - hangs_to);
    let mut widths = max(n, up((rod * s.fullness + 2.0 * s.side_hem * n) / s.fabric_width));
    if n > 1.0 && widths % n != 0.0 {
        widths += n - (widths % n);
    }
    let cut = drop + s.hem + s.heading;
    let tape = widths * s.fabric_width;
    Curtain {
        rod,
        width: rod,
        drop,
        hangs_to,
        rod_height,
        widths,
        cut,
        fabric: widths * cut,
        tape,
        hooks: up(tape / s.hook_spacing) + n,
        panels: n,
    }
}

/// `curtainFor(window, room, settings, panels)`: the one-window rod group.
pub fn curtain_for_window(win: &Window, room_height: f64, settings: &CurtainSettings, panels: Option<f64>) -> Curtain {
    let s = settings.clean();
    match group_rods(std::slice::from_ref(win), &s).first() {
        Some(g) => curtain_for_group(g, room_height, &s, panels),
        None => Curtain {
            rod: 0.0,
            width: 0.0,
            drop: 0.0,
            hangs_to: 0.0,
            rod_height: 0.0,
            widths: 0.0,
            cut: 0.0,
            fabric: 0.0,
            tape: 0.0,
            hooks: 0.0,
            panels: panels.unwrap_or(if s.pair { 2.0 } else { 1.0 }),
        },
    }
}

/// A blind's figures.
#[derive(Debug, Clone, PartialEq)]
pub struct Blind {
    pub width: f64,
    pub drop: f64,
}

impl Blind {
    pub fn to_json(&self) -> J {
        json!({ "width": self.width, "drop": self.drop })
    }
}

/// `blindFor(win, settings)`
pub fn blind_for(win: &Window, settings: &CurtainSettings) -> Blind {
    let b = settings.clean().blind;
    if b.fit == "over" {
        Blind { width: round(win.width + 2.0 * b.side), drop: round(win.height + b.top) }
    } else {
        Blind { width: max(0.0, round(win.width - 2.0 * b.inset)), drop: round(win.height) }
    }
}

/// One door or window edge of a room.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edge {
    pub openings: Vec<Window>,
}

/// A room's inputs for the curtain rows (its height and the wall edges).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Room {
    pub height: f64,
    pub edges: Vec<Edge>,
}

/// One row of `curtainRows`: `room` is the index into the room list; kind is "curtain" or "blind".
#[derive(Debug, Clone, PartialEq)]
pub struct CurtainRow {
    pub room: usize,
    pub kind: &'static str,
    pub windows: Vec<Window>,
    pub curtain: Option<Curtain>,
    pub blind: Option<Blind>,
}

/// `curtainRows(rooms, doc)`: one entry per rod and per blind, per room, in wall order.
pub fn curtain_rows(rooms: &[Room], doc: &CurtainDoc) -> Vec<CurtainRow> {
    let s = doc.settings.clean();
    let mut out: Vec<CurtainRow> = Vec::new();
    for (ri, room) in rooms.iter().enumerate() {
        for edge in &room.edges {
            let mine: Vec<Window> = edge.openings.iter().filter(|o| !o.key.is_empty()).cloned().collect();
            let want = |kinds: &[&str]| -> Vec<Window> { mine.iter().filter(|o| kinds.contains(&choice_for(doc, o))).cloned().collect() };
            for g in group_rods(&want(&["curtain", "both"]), &s) {
                out.push(CurtainRow {
                    room: ri,
                    kind: "curtain",
                    windows: g.items.clone(),
                    curtain: Some(curtain_for_group(&g, room.height, &s, None)),
                    blind: None,
                });
            }
            for o in sorted(&want(&["blind", "both"])) {
                out.push(CurtainRow { room: ri, kind: "blind", windows: vec![o.clone()], curtain: None, blind: Some(blind_for(&o, &s)) });
            }
        }
    }
    out
}

/// `CurtainDoc::to_json` (the saved document shape).
pub fn doc_to_json(doc: &CurtainDoc) -> J {
    let mut wins = Map::new();
    for (k, v) in &doc.windows {
        wins.insert(k.clone(), J::String(v.clone()));
    }
    let mut m = Map::new();
    m.insert("format".into(), J::String(doc.format.clone()));
    m.insert("version".into(), J::from(doc.version));
    m.insert("settings".into(), doc.settings.to_json());
    m.insert("windows".into(), J::Object(wins));
    J::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(key: &str, offset: f64, width: f64, sill: f64, height: f64, door: bool) -> Window {
        Window { key: key.into(), offset, width, sill, height, door }
    }

    #[test]
    fn defaults_cleaning_and_choices() {
        let s = CurtainSettings::default();
        assert_eq!(s.past, 150.0);
        assert_eq!(s.blind.inset, 5.0);
        assert_eq!(CurtainSettings::from_json(Some(&json!({"past": -1, "fullness": 0.5, "end": "x", "blind": {"fit": "x"}}))).end, "floor");
        let e = empty_curtains();
        assert_eq!(e.format, "cadcraft-curtains");
        assert_eq!(e.version, 1);
        let (doc, errs) = clean_curtains(Some(&json!({"format": "x"})));
        assert_eq!(errs.len(), 1);
        assert_eq!((errs[0].code, errs[0].at.as_str()), ("format", "format"));
        assert!(doc.windows.is_empty());
        let (doc, errs) = clean_curtains(Some(&json!({"windows": {"a": "curtain", "b": "bad", "": "x"}})));
        assert_eq!(doc.windows.get("a").map(String::as_str), Some("curtain"));
        assert_eq!(errs.len(), 2);
        assert_eq!((errs[0].code, errs[0].at.as_str()), ("choice", "b"));
        assert_eq!((errs[1].code, errs[1].at.as_str()), ("window", ""));
        let mut d = doc.clone();
        d.windows.insert("w1".into(), "none".into());
        let w1 = win("w1", 0.0, 1200.0, 900.0, 1400.0, false);
        let door = win("w3", 4000.0, 1000.0, 500.0, 1600.0, true);
        assert_eq!(choice_for(&d, &w1), "none");
        assert_eq!(choice_for(&CurtainDoc::default(), &w1), "curtain");
        assert_eq!(choice_for(&CurtainDoc::default(), &door), "none");
    }

    #[test]
    fn rods_curtains_and_blinds() {
        let ws = vec![
            win("w1", 0.0, 1200.0, 900.0, 1400.0, false),
            win("w2", 1350.0, 900.0, 900.0, 1400.0, false),
            win("w3", 4000.0, 1000.0, 500.0, 1600.0, true),
        ];
        let gs = group_rods(&ws, &CurtainSettings::default());
        assert_eq!(gs.len(), 2);
        assert_eq!(gs[0].items.len(), 2);
        assert_eq!((gs[0].left, gs[0].right, gs[0].rod, gs[0].top, gs[0].sill), (0.0, 2250.0, 2550.0, 2300.0, 900.0));
        assert_eq!((gs[1].rod, gs[1].top, gs[1].sill), (1300.0, 2100.0, 500.0));
        let c = curtain_for_window(&ws[0], 2700.0, &CurtainSettings::default(), None);
        assert_eq!(
            c,
            Curtain {
                rod: 1500.0,
                width: 1500.0,
                drop: 2390.0,
                hangs_to: 10.0,
                rod_height: 2400.0,
                widths: 3.0,
                cut: 2640.0,
                fabric: 7920.0,
                tape: 4200.0,
                hooks: 43.0,
                panels: 1.0
            }
        );
        let s = CurtainSettings { pair: true, ..CurtainSettings::default() };
        let cp = curtain_for_group(&gs[0], 2700.0, &s, None);
        assert_eq!((cp.rod, cp.widths, cp.cut, cp.fabric, cp.tape, cp.hooks, cp.panels), (2550.0, 4.0, 2640.0, 10560.0, 5600.0, 58.0, 2.0));
        let cf = curtain_for_window(&ws[2], 2500.0, &CurtainSettings::default(), None);
        assert_eq!((cf.drop, cf.hangs_to, cf.rod_height, cf.widths, cf.hooks), (2190.0, 10.0, 2200.0, 2.0, 29.0));
        let cs = curtain_for_window(&ws[2], 2500.0, &CurtainSettings { end: "sill".into(), ..CurtainSettings::default() }, None);
        assert_eq!((cs.drop, cs.hangs_to), (1700.0, 500.0));
        let cb = curtain_for_window(&ws[2], 2500.0, &CurtainSettings { end: "below".into(), ..CurtainSettings::default() }, None);
        assert_eq!((cb.drop, cb.hangs_to), (1850.0, 350.0));
        let b = blind_for(&ws[0], &CurtainSettings::default());
        assert_eq!((b.width, b.drop), (1190.0, 1400.0));
        let over = CurtainSettings {
            blind: BlindSettings { fit: "over".into(), ..CurtainSettings::default().blind },
            ..CurtainSettings::default()
        };
        let b = blind_for(&ws[0], &over);
        assert_eq!((b.width, b.drop), (1300.0, 1475.0));
    }

    #[test]
    fn rows_and_json() {
        let ws = vec![
            win("w1", 0.0, 1200.0, 900.0, 1400.0, false),
            win("w2", 1350.0, 900.0, 900.0, 1400.0, false),
            win("w3", 4000.0, 1000.0, 500.0, 1600.0, true),
        ];
        let rooms = vec![Room { height: 2700.0, edges: vec![Edge { openings: ws.clone() }] }];
        let rows = curtain_rows(&rooms, &CurtainDoc::default());
        assert_eq!(rows.len(), 1);
        let r = rows.first().unwrap();
        assert_eq!((r.room, r.kind, r.windows.len()), (0, "curtain", 2));
        let c = r.curtain.clone().unwrap();
        assert_eq!((c.rod, c.widths, c.drop, c.hooks, c.panels), (2550.0, 4.0, 2390.0, 57.0, 1.0));
        let mut doc = CurtainDoc::default();
        doc.windows.insert("w1".into(), "blind".into());
        let rows = curtain_rows(&rooms, &doc);
        assert_eq!(rows.iter().filter(|r| r.kind == "blind").count(), 1);
        assert!(rows.iter().filter(|r| r.kind == "blind").all(|r| r.windows.first().is_some_and(|w| w.key == "w1")));
        let j = doc_to_json(&doc);
        assert_eq!(j.get("format").and_then(J::as_str), Some(CURTAIN_FORMAT));
        assert_eq!(j.get("version").and_then(J::as_i64), Some(1));
    }
}
