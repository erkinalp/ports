//! snap-core.js — the one snap list for every plan tool (0.12.2 FX.718; the JavaScript 0.14.0 `app/snap-core.js`).
//! No DOM: the object snap kinds and their ranks, the angle steps, what is in force from the app's own settings and
//! the Studio-wide ones, the typed angle parser, and the small storage value helpers. What the settings mean:
//! `effective(app, studio)` lets the app's own row win, or follow the Studio where the app says 'studio' (the
//! defaults are the behaviour before 0.12.2).

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use serde_json::Value as J;

pub const KIND_IDS: [&str; 9] = ["end", "grid", "edge", "int", "centre", "mid", "perp", "cloud", "on"];
pub const ANGLE_STEPS: [f64; 8] = [0.0, 5.0, 10.0, 15.0, 22.5, 30.0, 45.0, 90.0];
pub const DEFAULT_ANGLE: f64 = 15.0;

/// One object snap kind: its id, its rank (lower wins) and its default switch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapKind {
    pub id: &'static str,
    pub rank: f64,
    pub def: bool,
}

pub const SNAP_KINDS: [SnapKind; 9] = [
    SnapKind { id: "end", rank: 0.0, def: true },
    SnapKind { id: "grid", rank: 0.0, def: true },
    SnapKind { id: "edge", rank: 0.3, def: true },
    SnapKind { id: "int", rank: 0.5, def: true },
    SnapKind { id: "centre", rank: 0.6, def: true },
    SnapKind { id: "mid", rank: 1.0, def: true },
    SnapKind { id: "perp", rank: 1.5, def: true },
    SnapKind { id: "cloud", rank: 2.0, def: true },
    SnapKind { id: "on", rank: 9.0, def: true },
];

pub fn rank(id: &str) -> Option<f64> {
    SNAP_KINDS.iter().find(|k| k.id == id).map(|k| k.rank)
}

fn kinds_default(def: bool) -> BTreeMap<String, bool> {
    SNAP_KINDS.iter().map(|k| (k.id.to_string(), def)).collect()
}

/// `studioDefaults()`: the Studio-wide record.
#[derive(Debug, Clone, PartialEq)]
pub struct StudioSnap {
    pub v: i64,
    pub kinds: BTreeMap<String, bool>,
    pub angle: f64,
    pub track: bool,
}

impl Default for StudioSnap {
    fn default() -> Self {
        StudioSnap { v: 1, kinds: kinds_default(true), angle: DEFAULT_ANGLE, track: false }
    }
}

/// A kind's switch in the app's own record: a bool, or "use the Studio setting".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindChoice {
    On(bool),
    Studio,
}

/// A numeric app setting or "use the Studio setting".
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumChoice {
    Num(f64),
    Studio,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoolChoice {
    Bool(bool),
    Studio,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LengthChoice {
    Auto,
    Num(f64),
}

/// `appDefaults()`: BimCraft's own record.
#[derive(Debug, Clone, PartialEq)]
pub struct AppSnap {
    pub v: i64,
    pub kinds: BTreeMap<String, KindChoice>,
    pub angle: NumChoice,
    pub track: BoolChoice,
    pub length: LengthChoice,
    pub obj: bool,
    pub steps: bool,
    pub ortho: bool,
    pub labels: bool,
    pub reach: f64,
}

impl Default for AppSnap {
    fn default() -> Self {
        AppSnap {
            v: 1,
            kinds: SNAP_KINDS.iter().map(|k| (k.id.to_string(), KindChoice::Studio)).collect(),
            angle: NumChoice::Studio,
            track: BoolChoice::Studio,
            length: LengthChoice::Auto,
            obj: true,
            steps: true,
            ortho: false,
            labels: true,
            reach: 350.0,
        }
    }
}

fn angle_ok(v: Option<&J>) -> Option<f64> {
    let n = v?.as_f64()?;
    (n.is_finite() && (0.0..=180.0).contains(&n)).then_some(n)
}

fn bool_at(r: Option<&J>, key: &str) -> Option<bool> {
    r?.get("kinds").and_then(|k| k.get(key)).and_then(J::as_bool)
}

/// `cleanStudio(raw)`: a stored Studio record, bad values falling back to the defaults.
pub fn clean_studio(raw: Option<&J>) -> StudioSnap {
    let mut d = StudioSnap::default();
    let Some(r) = raw.filter(|v| v.is_object()) else { return d };
    for k in KIND_IDS {
        if let Some(b) = bool_at(Some(r), k) {
            d.kinds.insert(k.to_string(), b);
        }
    }
    if let Some(a) = angle_ok(r.get("angle")) {
        d.angle = a;
    }
    if let Some(t) = r.get("track").and_then(J::as_bool) {
        d.track = t;
    }
    d
}

/// `cleanApp(raw)`: a stored app record, bad values falling back to the defaults.
pub fn clean_app(raw: Option<&J>) -> AppSnap {
    let mut d = AppSnap::default();
    let Some(r) = raw.filter(|v| v.is_object()) else { return d };
    for k in KIND_IDS {
        if let Some(v) = r.get("kinds").and_then(|x| x.get(k)) {
            if let Some(b) = v.as_bool() {
                d.kinds.insert(k.to_string(), KindChoice::On(b));
            } else if v.as_str() == Some("studio") {
                d.kinds.insert(k.to_string(), KindChoice::Studio);
            }
        }
    }
    if r.get("angle").and_then(J::as_str) == Some("studio") {
        d.angle = NumChoice::Studio;
    } else if let Some(a) = angle_ok(r.get("angle")) {
        d.angle = NumChoice::Num(a);
    }
    if let Some(v) = r.get("track") {
        if let Some(b) = v.as_bool() {
            d.track = BoolChoice::Bool(b);
        } else if v.as_str() == Some("studio") {
            d.track = BoolChoice::Studio;
        }
    }
    if r.get("length").and_then(J::as_str) == Some("auto") {
        d.length = LengthChoice::Auto;
    } else if let Some(n) = r.get("length").and_then(J::as_f64)
        && n.is_finite()
        && (0.0..=1_000_000.0).contains(&n)
    {
        d.length = LengthChoice::Num(n);
    }
    for (key, slot) in [("obj", &mut d.obj), ("steps", &mut d.steps), ("ortho", &mut d.ortho), ("labels", &mut d.labels)] {
        if let Some(b) = r.get(key).and_then(J::as_bool) {
            *slot = b;
        }
    }
    if let Some(n) = r.get("reach").and_then(J::as_f64)
        && n.is_finite()
        && (0.0..=100_000.0).contains(&n)
    {
        d.reach = n;
    }
    d
}

/// What is in force: the app's own row, or the Studio's where the app says 'studio'.
#[derive(Debug, Clone, PartialEq)]
pub struct Effective {
    pub kinds: BTreeMap<String, bool>,
    pub angle: f64,
    pub track: bool,
    pub length: LengthChoice,
    pub obj: bool,
    pub steps: bool,
    pub ortho: bool,
    pub labels: bool,
    pub reach: f64,
}

/// `effective(app, studio)`.
pub fn effective(app_raw: Option<&J>, studio_raw: Option<&J>) -> Effective {
    let a = clean_app(app_raw);
    let s = clean_studio(studio_raw);
    let mut kinds = BTreeMap::new();
    for k in KIND_IDS {
        let v = match a.kinds.get(k).copied().unwrap_or(KindChoice::Studio) {
            KindChoice::Studio => s.kinds.get(k).copied().unwrap_or(true),
            KindChoice::On(b) => b,
        };
        kinds.insert(k.to_string(), v);
    }
    let angle = match a.angle {
        NumChoice::Studio => s.angle,
        NumChoice::Num(x) => x,
    };
    let track = match a.track {
        BoolChoice::Studio => s.track,
        BoolChoice::Bool(x) => x,
    };
    Effective {
        kinds,
        angle,
        track,
        length: a.length,
        obj: a.obj,
        steps: a.steps,
        ortho: a.ortho,
        labels: a.labels,
        reach: a.reach,
    }
}

fn current_cell() -> &'static Mutex<Effective> {
    static CUR: OnceLock<Mutex<Effective>> = OnceLock::new();
    CUR.get_or_init(|| Mutex::new(effective(None, None)))
}

/// The settings `snapPoint` reads when a caller does not say; defaults = the behaviour before 0.12.2.
pub fn current() -> Effective {
    current_cell().lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// `setCurrent(eff)`: an effect with no kinds falls back to the defaults (as the JS does).
pub fn set_current(eff: Option<Effective>) -> Effective {
    let next = match eff {
        Some(e) if !e.kinds.is_empty() => e,
        _ => effective(None, None),
    };
    let mut g = current_cell().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *g = next.clone();
    next
}

/// Is this kind in force right now (the object snap master and the kind's own switch)?
pub fn kind_on(id: &str) -> bool {
    let eff = current();
    eff.obj && eff.kinds.get(id).copied().unwrap_or(true)
}

/// `parseAngle(text)`: '22.5' | '22,5°' → degrees | None (only the first comma is a decimal point, as JS replace).
pub fn parse_angle(text: Option<&str>) -> Option<f64> {
    let raw = text.unwrap_or("");
    let s = raw.replacen(',', ".", 1);
    let cleaned: String = regex::Regex::new(r"(?i)[°\s]|deg")
        .ok()
        .map(|rx| rx.replace_all(&s, "").to_string())
        .unwrap_or(s);
    if cleaned.is_empty() {
        return None;
    }
    let v = crate::js::str_num(&cleaned);
    (v.is_finite() && (0.0..=180.0).contains(&v)).then_some(v)
}

/// `store(storage, key)`'s parsing half: a stored text → its JSON (None when absent or broken).
pub fn store_get(raw: Option<&str>) -> Option<J> {
    let s = raw?;
    if s.is_empty() {
        return None;
    }
    serde_json::from_str::<J>(s).ok()
}

/// A value → the stored text (the JS `JSON.stringify(v)`); None when the value has no JSON form.
pub fn store_text(v: &J) -> Option<String> {
    serde_json::to_string(v).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn all_on(x: &Effective) -> bool {
        KIND_IDS.iter().all(|k| x.kinds.get(*k).copied() == Some(true)) && x.angle == 15.0 && !x.track && x.length == LengthChoice::Auto
    }

    #[test]
    fn kinds_and_defaults() {
        let e = effective(None, None);
        assert!(all_on(&e));
        assert!(e.obj && e.steps && !e.ortho && e.labels);
        assert_eq!(rank("end"), Some(0.0));
        assert_eq!(rank("on"), Some(9.0));
        assert_eq!(ANGLE_STEPS.len(), 8);
        assert_eq!(DEFAULT_ANGLE, 15.0);
    }

    #[test]
    fn studio_and_app_overrides() {
        let s = json!({ "kinds": { "perp": false }, "angle": 30.0, "track": true });
        let e = effective(None, Some(&s));
        assert_eq!(e.kinds.get("perp"), Some(&false));
        assert_eq!(e.angle, 30.0);
        assert!(e.track);
        assert_eq!(e.kinds.get("end"), Some(&true));
        let a = json!({ "kinds": { "perp": true }, "angle": 45.0, "track": false });
        let e = effective(Some(&a), Some(&s));
        assert_eq!(e.kinds.get("perp"), Some(&true));
        assert_eq!(e.angle, 45.0);
        assert!(!e.track);
        let a = json!({ "kinds": { "perp": "studio" }, "angle": "studio" });
        let e = effective(Some(&a), Some(&s));
        assert_eq!(e.kinds.get("perp"), Some(&false));
        assert_eq!(e.angle, 30.0);
        let bad = json!({ "angle": -3.0, "kinds": { "end": "maybe" }, "length": -4.0, "obj": "x" });
        let bs = json!({ "angle": 999.0, "kinds": { "end": 3 } });
        let e = effective(Some(&bad), Some(&bs));
        assert_eq!(e.angle, 15.0);
        assert_eq!(e.kinds.get("end"), Some(&true));
        assert_eq!(e.length, LengthChoice::Auto);
        assert!(e.obj);
    }

    #[test]
    fn angles_storage_and_current() {
        assert_eq!(parse_angle(Some("22,5°")), Some(22.5));
        assert_eq!(parse_angle(Some("22.5")), Some(22.5));
        assert_eq!(parse_angle(Some("x")), None);
        assert_eq!(parse_angle(Some("181")), None);
        assert_eq!(parse_angle(Some("0")), Some(0.0));
        assert_eq!(parse_angle(None), None);
        assert_eq!(store_get(Some(r#"{"a":1}"#)).and_then(|v| v.get("a").and_then(J::as_i64)), Some(1));
        assert_eq!(store_get(Some("{bad")), None);
        assert_eq!(store_get(Some("")), None);
        assert_eq!(store_text(&json!({"a":1})).as_deref(), Some(r#"{"a":1}"#));
        let e = set_current(Some(effective(Some(&json!({"kinds":{"int":false}})), None)));
        assert_eq!(e.kinds.get("int"), Some(&false));
        assert!(!kind_on("int"));
        assert!(kind_on("end"));
        let _ = set_current(None);
        assert!(kind_on("int"));
    }
}
