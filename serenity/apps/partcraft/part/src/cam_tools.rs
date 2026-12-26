//! cam-tools.js — PartCraft's cutting tools and feeds/speeds (DOM-free), the whole module:
//! the tool record `{id, number (T word, 1–999), kind flat|ball|bull|drill|chamfer|face|turn|groove|probe, name, d (mm),
//! flutes, fluteLen, cornerR (bull), angle, tipD (chamfer), coating material carbide|hss, vc (m/min) | null, fz
//! (mm/tooth; drills: mm/rev) | null, rpm | null, feed (mm/min) | null, lead (turning edge angle), holder?}`;
//! [`new_tool`], [`describe_tool`], [`validate_tool`], [`read_tool`], [`speeds`], [`lathe_speeds`], [`lathe_rpm`],
//! [`profile`], [`starter_library`], the tool-library file ([`export_library`], [`read_library`], [`same_tool`],
//! [`merge_tools`]), the saved library ([`saved_library`], [`save_to_library`], [`remove_from_library`] through the
//! [`Storage`] callback) and the tool cribs ([`saved_cribs`], [`save_crib`], [`rename_crib`], [`delete_crib`],
//! [`import_crib`]).
//!
//! Spindle speed n = 1000·vc / (π·d) and feed = n · z · fz (drills: feed = n · f, f per revolution); when n passes the
//! machine's maximum it is clamped and the feed follows it. Plunge = feed / 3, ramp = feed / 2. Starting cutting
//! speeds and chip loads are the table's (carbide end mills; HSS at 0.35 × the cutting speed).
//!
//! Slice PAR-001 (PartCraft ws-manufacture 1/6) ports all of cam-tools.js and the holder record reader it needs
//! (`cam-holder.js` `readHolder`); the rest of cam-holder.js, cam.js (the study), cam-paths.js and the workspace
//! remain. Spec gap: the JS tool ids carry a `Math.random()` suffix (`newTool`, `mergeTools`); here they come from a
//! counter (`t1`, `t2` … / `tl1`, `tl2` …), so an id made by the Rust port is deterministic (and never collides within
//! one merge); ids read from a file are kept as given.

use crate::i18n::{F, t};
use crate::jv;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};

/// Tool kinds: key, label key, mills, lathe, probe.
pub const KINDS: [(&str, &str, bool, bool, bool); 9] = [
    ("flat", "mfg.tool.kind.flat", true, false, false),
    ("ball", "mfg.tool.kind.ball", true, false, false),
    ("bull", "mfg.tool.kind.bull", true, false, false),
    ("drill", "mfg.tool.kind.drill", false, false, false),
    ("chamfer", "mfg.tool.kind.chamfer", true, false, false),
    ("face", "mfg.tool.kind.face", true, false, false),
    ("turn", "mfg.tool.kind.turn", false, true, false),
    ("groove", "mfg.tool.kind.groove", false, true, false),
    ("probe", "mfg.tool.kind.probe", false, false, true),
];
/// Starting feeds per revolution (mm/rev) for lathe tools, and the probing feed (mm/min).
pub const LATHE_FEED: [(&str, f64); 2] = [("turn", 0.2), ("groove", 0.08)];
pub const PROBE_FEED: f64 = 100.0;

/// A cutting material of the ready table.
#[derive(Clone, Copy, Debug)]
pub struct MaterialDef {
    pub key: &'static str,
    pub label_key: &'static str,
    pub vc: f64,
    pub fzk: f64,
    pub fz_min: f64,
    pub fz_max: f64,
    pub drill_vc: f64,
    pub frk: f64,
}
/// The six ready cutting materials (starting values; see [`SPEEDS_SOURCE`]).
pub const MATERIALS: [MaterialDef; 6] = [
    MaterialDef {
        key: "aluminum",
        label_key: "mfg.material.aluminum",
        vc: 200.0,
        fzk: 0.005,
        fz_min: 0.008,
        fz_max: 0.1,
        drill_vc: 0.6,
        frk: 0.02,
    },
    MaterialDef {
        key: "steel",
        label_key: "mfg.material.steel",
        vc: 100.0,
        fzk: 0.0035,
        fz_min: 0.006,
        fz_max: 0.08,
        drill_vc: 0.6,
        frk: 0.015,
    },
    MaterialDef {
        key: "stainless",
        label_key: "mfg.material.stainless",
        vc: 70.0,
        fzk: 0.003,
        fz_min: 0.005,
        fz_max: 0.06,
        drill_vc: 0.55,
        frk: 0.012,
    },
    MaterialDef {
        key: "brass",
        label_key: "mfg.material.brass",
        vc: 180.0,
        fzk: 0.005,
        fz_min: 0.008,
        fz_max: 0.1,
        drill_vc: 0.6,
        frk: 0.02,
    },
    MaterialDef {
        key: "plastic",
        label_key: "mfg.material.plastic",
        vc: 250.0,
        fzk: 0.008,
        fz_min: 0.02,
        fz_max: 0.2,
        drill_vc: 0.6,
        frk: 0.03,
    },
    MaterialDef { key: "wood", label_key: "mfg.material.wood", vc: 400.0, fzk: 0.015, fz_min: 0.03, fz_max: 0.3, drill_vc: 0.5, frk: 0.04 },
];
/// English, kept for importers (`speedsNote` in a library file); the UI and `speeds()` use [`speeds_source`].
pub const SPEEDS_SOURCE: &str = "Starting values toward the conservative end of the ranges in Machinery’s Handbook and end-mill makers’ charts (Harvey Tool, Kennametal); check your tool maker’s numbers.";
/// HSS cutting speed factor.
pub const HSS_FACTOR: f64 = 0.35;

pub const LIBRARY_FORMAT: &str = "partcraft-tool-library";
pub const LIBRARY_VERSION: usize = 1;
pub const LIBRARY_MAX: usize = 500;
pub const LIBRARY_BYTES: usize = 2_000_000;
/// Where a person's own tools are kept between parts.
pub const LIBRARY_KEY: &str = "partcraft.toollib";
/// Where the tool cribs are kept, beside my saved tools.
pub const CRIB_KEY: &str = "partcraft.toolcribs";
pub const CRIB_MAX: usize = 50;

/// `speedsSource()`.
pub fn speeds_source() -> String {
    t("mfg.tool.speeds_source", &[])
}

/// `KINDS` as the panel and the workers read it: `{label, mills, lathe?, probe?}` per kind.
pub fn kinds_json() -> Value {
    let mut o = jv::Obj::new();
    for (key, label_key, mills, lathe, probe) in KINDS {
        let mut k = vec![("label", t(label_key, &[]).into()), ("mills", Value::Bool(mills))];
        if lathe {
            k.push(("lathe", Value::Bool(true)));
        }
        if probe {
            k.push(("probe", Value::Bool(true)));
        }
        o.insert(key.to_string(), jv::obj(k));
    }
    Value::Object(o)
}
/// `MATERIALS` as data: `{label, vc, fzk, fzMin, fzMax, drillVc, frk}` per key.
pub fn materials_json() -> Value {
    let mut o = jv::Obj::new();
    for m in &MATERIALS {
        o.insert(
            m.key.to_string(),
            jv::obj(vec![
                ("label", t(m.label_key, &[]).into()),
                ("vc", jv::num(m.vc)),
                ("fzk", jv::num(m.fzk)),
                ("fzMin", jv::num(m.fz_min)),
                ("fzMax", jv::num(m.fz_max)),
                ("drillVc", jv::num(m.drill_vc)),
                ("frk", jv::num(m.frk)),
            ]),
        );
    }
    Value::Object(o)
}

fn kind_def(kind: &str) -> Option<&'static (&'static str, &'static str, bool, bool, bool)> {
    KINDS.iter().find(|(k, ..)| *k == kind)
}
/// Is `kind` one of the nine tool kinds?
pub fn kind_known(kind: &str) -> bool {
    kind_def(kind).is_some()
}
/// Does the kind mill (with turning)?
pub fn kind_mills(kind: &str) -> bool {
    kind_def(kind).is_some_and(|k| k.2)
}
/// Is the kind a lathe tool (turn, groove)?
pub fn kind_lathe(kind: &str) -> bool {
    kind_def(kind).is_some_and(|k| k.3)
}
/// Is the kind the touch probe?
pub fn kind_probe(kind: &str) -> bool {
    kind_def(kind).is_some_and(|k| k.4)
}
/// The translated label of a kind (`t('mfg.tool.kind.<kind>')`).
pub fn kind_label(kind: &str) -> String {
    match kind_def(kind) {
        Some(k) => t(k.1, &[]),
        None => kind.to_string(),
    }
}

fn material_def(key: &str) -> Option<&'static MaterialDef> {
    MATERIALS.iter().find(|m| m.key == key)
}

/// `matOf(m)`: an own material record (an object) as it is, a ready key's record, else aluminum's.
fn mat_of(material: Option<&Value>) -> Value {
    match material {
        Some(v @ Value::Object(_)) => v.clone(),
        Some(Value::String(key)) => material_def(key).copied().unwrap_or(MATERIALS[0]).record(),
        _ => MATERIALS[0].record(),
    }
}
impl MaterialDef {
    fn record(&self) -> Value {
        jv::obj(vec![
            ("vc", jv::num(self.vc)),
            ("fzk", jv::num(self.fzk)),
            ("fzMin", jv::num(self.fz_min)),
            ("fzMax", jv::num(self.fz_max)),
            ("drillVc", jv::num(self.drill_vc)),
            ("frk", jv::num(self.frk)),
        ])
    }
}
/// A field of a material record (NaN when absent, as `undefined` in arithmetic).
fn mf(m: &Value, k: &str) -> f64 {
    match m.get(k) {
        Some(v) => jv::as_num(Some(v)).unwrap_or(f64::NAN),
        None => f64::NAN,
    }
}
/// `srcOf(M)`: the ready table's note, or the own material's source line.
fn src_of(m: &Value) -> String {
    if let (Some(name), Some(_base)) = (m.get("name").and_then(Value::as_str), m.get("base").and_then(Value::as_str)) {
        t("mfg.cutmat.source", &[("name", F::S(name.to_string()))])
    } else {
        speeds_source()
    }
}

static TOOL_SEQ: AtomicU64 = AtomicU64::new(1);

/// `String(v || '')`.
fn js_str_or_empty(v: Option<&Value>) -> String {
    match v {
        Some(x) if jv::truthy(Some(x)) => crate::js::string_of(Some(x)),
        _ => String::new(),
    }
}
fn clean80(v: Option<&Value>) -> String {
    crate::js::slice16(&crate::js::strip_ctrl(&js_str_or_empty(v)), 80)
}
fn fmt3(v: f64) -> String {
    crate::js::fmt_fixed(v, 3)
}

/// `newTool(kind = 'flat', props = {})`: a cutting tool with the kind's starting sizes; `props` overrides fields
/// (an existing key keeps its place, extra keys are appended, `kind` stays the argument).
pub fn new_tool(kind: &str, props: Option<&Value>) -> Value {
    let id = match props.and_then(|p| p.get("id")).filter(|v| jv::truthy(Some(v))) {
        Some(v) => v.clone(),
        None => Value::String(format!("t{}", TOOL_SEQ.fetch_add(1, Ordering::Relaxed))),
    };
    let mut t = jv::obj(vec![
        ("id", id),
        ("number", jv::num(1.0)),
        ("kind", kind.into()),
        ("name", "".into()),
        ("d", jv::num(6.0)),
        ("flutes", jv::num(3.0)),
        ("fluteLen", jv::num(20.0)),
        ("cornerR", jv::num(0.0)),
        (
            "angle",
            jv::num(if kind == "drill" {
                118.0
            } else if kind == "chamfer" {
                90.0
            } else {
                0.0
            }),
        ),
        ("tipD", jv::num(0.0)),
        ("material", "carbide".into()),
        ("vc", Value::Null),
        ("fz", Value::Null),
        ("rpm", Value::Null),
        ("feed", Value::Null),
        ("lead", jv::num(93.0)),
    ]);
    let set = |t: &mut Value, k: &str, v: f64| jv::set(t, k, jv::num(v));
    match kind {
        "drill" => {
            set(&mut t, "flutes", 2.0);
            set(&mut t, "fluteLen", 40.0);
        }
        "face" => {
            set(&mut t, "d", 50.0);
            set(&mut t, "flutes", 5.0);
            set(&mut t, "fluteLen", 6.0);
        }
        "chamfer" => {
            set(&mut t, "d", 12.0);
            set(&mut t, "flutes", 4.0);
            set(&mut t, "fluteLen", 6.0);
        }
        "bull" => set(&mut t, "cornerR", 1.0),
        "turn" => {
            set(&mut t, "d", 12.7);
            set(&mut t, "flutes", 1.0);
            set(&mut t, "fluteLen", 12.0);
            set(&mut t, "cornerR", 0.4);
            set(&mut t, "angle", 55.0);
        }
        "groove" => {
            set(&mut t, "d", 3.0);
            set(&mut t, "flutes", 1.0);
            set(&mut t, "fluteLen", 15.0);
            set(&mut t, "cornerR", 0.2);
        }
        "probe" => {
            set(&mut t, "d", 6.0);
            set(&mut t, "flutes", 1.0);
            set(&mut t, "fluteLen", 50.0);
        }
        _ => {}
    }
    if let Some(p) = props.and_then(Value::as_object) {
        for (k, v) in p {
            jv::set(&mut t, k, v.clone());
        }
    }
    jv::set(&mut t, "kind", kind.into());
    let has_name = t.get("name").is_some_and(|v| jv::truthy(Some(v)));
    if !has_name {
        let name = describe_tool(&t);
        jv::set(&mut t, "name", name.into());
    }
    t
}

/// `describeTool(t)`: the default tool NAME (data saved in the study and written into G-code comments).
pub fn describe_tool(tool: &Value) -> String {
    let kind = crate::js::string_of(tool.get("kind"));
    let k: &str = match kind.as_str() {
        "flat" => "flat end mill",
        "ball" => "ball end mill",
        "face" => "face mill",
        other => other,
    };
    let d = jv::n(tool, "d");
    if kind == "bull" {
        return format!("⌀{} bull nose R{}", fmt3(d), fmt3(jv::n(tool, "cornerR")));
    }
    if kind == "chamfer" {
        return format!("⌀{} chamfer mill {}°", fmt3(d), fmt3(jv::n(tool, "angle")));
    }
    if kind == "drill" {
        return format!("⌀{} drill {}°", fmt3(d), fmt3(jv::n(tool, "angle")));
    }
    if kind == "turn" {
        return format!("turning insert {}° R{}", fmt3(jv::n(tool, "angle")), fmt3(jv::n(tool, "cornerR")));
    }
    if kind == "groove" {
        return format!("grooving blade {} mm", fmt3(d));
    }
    if kind == "probe" {
        return format!("⌀{} touch probe", fmt3(d));
    }
    format!("⌀{} {}", fmt3(d), k)
}

/// `validateTool(tool)`: what is wrong with a tool (its message), or None when it is fine.
pub fn validate_tool(tool: &Value) -> Option<String> {
    let kind = tool.get("kind").and_then(Value::as_str).unwrap_or("");
    if !kind_known(kind) {
        return Some(t("mfg.tool.err.kind", &[]));
    }
    let d = jv::n(tool, "d");
    if !(d > 0.05 && d <= 250.0) {
        return Some(t("mfg.tool.err.d", &[]));
    }
    let number = jv::n(tool, "number");
    if !(crate::js::is_integer(number) && number >= 1.0 && number <= 999.0) {
        return Some(t("mfg.tool.err.number", &[]));
    }
    let flutes = jv::n(tool, "flutes");
    if !(crate::js::is_integer(flutes) && flutes >= 1.0 && flutes <= 20.0) {
        return Some(t("mfg.tool.err.flutes", &[]));
    }
    let flute_len = jv::n(tool, "fluteLen");
    if !(flute_len > 0.0 && flute_len <= 500.0) {
        return Some(t("mfg.tool.err.flute_len", &[]));
    }
    let corner_r = jv::n(tool, "cornerR");
    let angle = jv::n(tool, "angle");
    if kind == "bull" && !(corner_r > 0.0 && corner_r < d / 2.0) {
        return Some(t("mfg.tool.err.corner", &[]));
    }
    if kind == "drill" && !(angle >= 60.0 && angle <= 180.0) {
        return Some(t("mfg.tool.err.drill_angle", &[]));
    }
    if kind == "chamfer" && !(angle >= 20.0 && angle <= 150.0) {
        return Some(t("mfg.tool.err.chamfer_angle", &[]));
    }
    if kind == "chamfer" {
        let tip_d = jv::n(tool, "tipD");
        if !(tip_d >= 0.0 && tip_d < d) {
            return Some(t("mfg.tool.err.tip", &[]));
        }
    }
    if kind == "turn" && !(corner_r > 0.0 && corner_r <= 5.0) {
        return Some(t("mfg.tool.err.nose", &[]));
    }
    if kind == "turn" && !(angle >= 20.0 && angle <= 100.0) {
        return Some(t("mfg.tool.err.insert_angle", &[]));
    }
    let lead = jv::n(tool, "lead");
    if kind == "turn" && !(lead >= 45.0 && lead <= 120.0) {
        return Some(t("mfg.tool.err.lead", &[]));
    }
    if kind == "turn" && !(lead + angle < 180.0) {
        return Some(t("mfg.tool.err.lead_insert", &[]));
    }
    if kind == "groove" && !(corner_r >= 0.0 && corner_r <= d / 2.0) {
        return Some(t("mfg.tool.err.groove_corner", &[]));
    }
    if let Some(h) = tool.get("holder").filter(|v| jv::truthy(Some(v)))
        && let Err(e) = crate::cam_holder::read_holder(Some(h))
    {
        return Some(e);
    }
    for k in ["vc", "fz", "rpm", "feed"] {
        let v = tool.get(k);
        if !matches!(v, Some(Value::Null)) {
            let x = jv::as_num(v).unwrap_or(f64::NAN);
            if !(x > 0.0 && x < 1_000_000.0) {
                return Some(t("mfg.tool.err.override", &[("name", F::S(k.to_string()))]));
            }
        }
    }
    None
}

fn range_err(what: &str) -> String {
    t("mfg.tool.err.range", &[("what", F::S(what.to_string()))])
}
/// `num(v, lo, hi, what)`.
fn num_value(v: Option<&Value>, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => Ok(x),
        _ => Err(range_err(what)),
    }
}
/// `optNum(v, what)`.
fn opt_num(v: Option<&Value>, what: &str) -> Result<Value, String> {
    match v {
        None | Some(Value::Null) => Ok(Value::Null),
        Some(x) => match x.as_f64() {
            Some(n) if n.is_finite() && n >= 1e-6 && n <= 1e6 => Ok(jv::num(n)),
            _ => Err(range_err(what)),
        },
    }
}
/// `j[k] ?? d`.
fn nullish_or(j: &Value, k: &str, default: f64) -> Value {
    match j.get(k) {
        None | Some(Value::Null) => jv::num(default),
        Some(v) => v.clone(),
    }
}

/// A tool id: `^[A-Za-z0-9_-]{1,40}$`.
fn id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// `readTool(j)`: a tool from untrusted data (study files, libraries) — every field range-checked.
pub fn read_tool(j: &Value) -> Result<Value, String> {
    if j.is_null() || !(j.is_object() || j.is_array()) {
        return Err(t("mfg.tool.err.not_object", &[]));
    }
    let Some(id) = j.get("id").and_then(Value::as_str).filter(|s| id_ok(s)) else {
        return Err(t("mfg.tool.err.id", &[]));
    };
    let Some(kind) = j.get("kind").and_then(Value::as_str).filter(|k| kind_known(k)) else {
        return Err(t("mfg.tool.err.unknown_kind", &[]));
    };
    let w = |key: &str| t(&format!("mfg.tool.f.{key}"), &[]);
    let number = num_value(j.get("number"), 1.0, 999.0, &w("number"))?;
    let name = clean80(j.get("name"));
    let d = num_value(j.get("d"), 0.05, 250.0, &w("diameter"))?;
    let flutes = num_value(j.get("flutes"), 1.0, 20.0, &w("flutes"))?;
    let flute_len = num_value(j.get("fluteLen"), 0.01, 500.0, &w("flute_length"))?;
    let corner_v = nullish_or(j, "cornerR", 0.0);
    let corner_r = num_value(Some(&corner_v), 0.0, 125.0, &w("corner_radius"))?;
    let angle_v = nullish_or(j, "angle", 0.0);
    let angle = num_value(Some(&angle_v), 0.0, 180.0, &w("angle"))?;
    let tip_v = nullish_or(j, "tipD", 0.0);
    let tip_d = num_value(Some(&tip_v), 0.0, 250.0, &w("tip_diameter"))?;
    let material = if j.get("material").and_then(Value::as_str) == Some("hss") { "hss" } else { "carbide" };
    let vc = opt_num(j.get("vc"), "vc")?;
    let fz = opt_num(j.get("fz"), "fz")?;
    let rpm = opt_num(j.get("rpm"), "rpm")?;
    let feed = opt_num(j.get("feed"), "feed")?;
    let lead_v = nullish_or(j, "lead", 93.0);
    let lead = num_value(Some(&lead_v), 0.0, 180.0, &w("lead"))?;
    let mut tool = jv::obj(vec![
        ("id", id.into()),
        ("kind", kind.into()),
        ("number", jv::num(number)),
        ("name", name.into()),
        ("d", jv::num(d)),
        ("flutes", jv::num(flutes)),
        ("fluteLen", jv::num(flute_len)),
        ("cornerR", jv::num(corner_r)),
        ("angle", jv::num(angle)),
        ("tipD", jv::num(tip_d)),
        ("material", material.into()),
        ("vc", vc),
        ("fz", fz),
        ("rpm", rpm),
        ("feed", feed),
        ("lead", jv::num(lead)),
    ]);
    if let Some(h) = j.get("holder").filter(|v| !v.is_null()) {
        let holder = crate::cam_holder::read_holder(Some(h))?;
        jv::set(&mut tool, "holder", holder);
    }
    if !crate::js::is_integer(number) || !crate::js::is_integer(flutes) {
        return Err(t("mfg.tool.err.whole", &[]));
    }
    if let Some(why) = validate_tool(&tool) {
        return Err(t("mfg.tool.err.bad", &[("why", F::S(why))]));
    }
    if !tool.get("name").is_some_and(|v| jv::truthy(Some(v))) {
        let name = describe_tool(&tool);
        jv::set(&mut tool, "name", name.into());
    }
    Ok(tool)
}

fn round1(v: f64) -> f64 {
    crate::js::round(v * 10.0) / 10.0
}
/// `tool[k] ?? fallback` as a number (None when `null`/absent).
fn opt_field(o: &Value, k: &str) -> Option<f64> {
    match o.get(k) {
        None | Some(Value::Null) => None,
        Some(v) => Some(jv::as_num(Some(v)).unwrap_or(f64::NAN)),
    }
}
/// `machine.maxRpm || 24000` style: a truthy finite number, else the default.
fn machine_num(machine: Option<&Value>, k: &str, default: f64) -> f64 {
    let v = machine.and_then(|m| m.get(k));
    match jv::as_num(v) {
        Some(x) if x.is_finite() && x != 0.0 => x,
        _ => default,
    }
}

/// `speeds(tool, material = 'aluminum', machine = {})`: spindle speed and feeds for a tool in a material on a machine
/// `{maxRpm, minRpm}` → `{rpm, feed, plunge, ramp, vc, fz, clamped, source}` (the probe adds `probe: true`; lathe
/// tools return [`lathe_speeds`]).
pub fn speeds(tool: &Value, material: Option<&Value>, machine: Option<&Value>) -> Value {
    let kind = jv::s(tool, "kind");
    if kind == "probe" {
        let feed = round1(opt_field(tool, "feed").unwrap_or(PROBE_FEED));
        return jv::obj(vec![
            ("rpm", jv::num(0.0)),
            ("feed", jv::num(feed)),
            ("plunge", jv::num(feed)),
            ("ramp", jv::num(feed)),
            ("vc", jv::num(0.0)),
            ("fz", jv::num(0.0)),
            ("clamped", Value::Null),
            ("source", speeds_source().into()),
            ("probe", Value::Bool(true)),
        ]);
    }
    if kind_lathe(kind) {
        return lathe_speeds(tool, material, machine, 50.0);
    }
    let m = mat_of(material);
    let drill = kind == "drill";
    let hss = if jv::s(tool, "material") == "hss" { HSS_FACTOR } else { 1.0 };
    let vc = opt_field(tool, "vc").unwrap_or(mf(&m, "vc") * hss * if drill { mf(&m, "drillVc") } else { 1.0 });
    let d = jv::n(tool, "d");
    let fz = opt_field(tool, "fz").unwrap_or(if drill {
        mf(&m, "frk") * d
    } else {
        crate::js::min(mf(&m, "fzMax"), crate::js::max(mf(&m, "fzMin"), mf(&m, "fzk") * d))
    });
    let mut rpm = opt_field(tool, "rpm").unwrap_or((1000.0 * vc) / (std::f64::consts::PI * d));
    let max_rpm = machine_num(machine, "maxRpm", 24000.0);
    let min_rpm = machine_num(machine, "minRpm", 0.0);
    let mut clamped = Value::Null;
    if rpm > max_rpm {
        rpm = max_rpm;
        clamped = "max".into();
    } else if rpm < min_rpm {
        rpm = min_rpm;
        clamped = "min".into();
    }
    rpm = crate::js::round(rpm);
    let flutes = jv::n(tool, "flutes");
    let feed = opt_field(tool, "feed").unwrap_or(if drill { rpm * fz } else { rpm * flutes * fz });
    jv::obj(vec![
        ("rpm", jv::num(rpm)),
        ("feed", jv::num(round1(feed))),
        ("plunge", jv::num(round1(if drill { feed } else { feed / 3.0 }))),
        ("ramp", jv::num(round1(feed / 2.0))),
        ("vc", jv::num((std::f64::consts::PI * d * rpm) / 1000.0)),
        ("fz", jv::num(fz)),
        ("clamped", clamped),
        ("source", src_of(&m).into()),
    ])
}

/// `latheSpeeds(tool, material = 'aluminum', machine = {}, refD = 50)`: the surface speed the control is asked to
/// hold (css, m/min; null when the tool has a fixed rpm), the rpm at that diameter, the feed per revolution.
pub fn lathe_speeds(tool: &Value, material: Option<&Value>, machine: Option<&Value>, ref_d: f64) -> Value {
    let kind = jv::s(tool, "kind");
    let m = mat_of(material);
    let hss = if jv::s(tool, "material") == "hss" { HSS_FACTOR } else { 1.0 };
    let vc = opt_field(tool, "vc").unwrap_or(mf(&m, "vc") * hss * if kind == "groove" { 0.6 } else { 1.0 });
    let max_rpm = machine_num(machine, "maxRpm", 24000.0);
    let fixed = opt_field(tool, "rpm");
    let lathe_feed = LATHE_FEED.iter().find(|(k, _)| *k == kind).map(|(_, f)| *f);
    let fr = opt_field(tool, "fz").or(lathe_feed).unwrap_or(0.1);
    let mut sp = jv::obj(vec![
        ("feed", jv::num(fr)),
        ("plunge", jv::num(crate::js::round(fr * 500.0) / 1000.0)),
        ("ramp", jv::num(fr)),
        ("fz", jv::num(fr)),
        ("source", src_of(&m).into()),
        ("lathe", Value::Bool(true)),
        (
            "css",
            match fixed {
                None => jv::num(crate::js::round(vc)),
                Some(_) => Value::Null,
            },
        ),
        (
            "fixedRpm",
            match fixed {
                Some(f) => jv::num(crate::js::min(f, max_rpm)),
                None => Value::Null,
            },
        ),
        ("maxRpm", jv::num(max_rpm)),
        ("refD", jv::num(ref_d)),
    ]);
    let rpm = lathe_rpm(&sp, ref_d);
    jv::set(&mut sp, "rpm", jv::num(rpm));
    jv::set(&mut sp, "vc", jv::num(if fixed.is_some() { (std::f64::consts::PI * ref_d * rpm) / 1000.0 } else { vc }));
    jv::set(&mut sp, "clamped", if rpm >= max_rpm { "max".into() } else { Value::Null });
    sp
}

/// `latheRpm(sp, d)`: the spindle speed of a lathe speeds record at diameter d (mm): the surface speed held up to the
/// machine's maximum, or the fixed rpm.
pub fn lathe_rpm(sp: &Value, d: f64) -> f64 {
    if let Some(Value::Number(_)) = sp.get("fixedRpm") {
        return crate::js::round(jv::as_num(sp.get("fixedRpm")).unwrap_or(f64::NAN));
    }
    let max_rpm = jv::n(sp, "maxRpm");
    let css = jv::n(sp, "css");
    crate::js::round(crate::js::min(max_rpm, (1000.0 * css) / (std::f64::consts::PI * crate::js::max(d, 0.5))))
}

/// The tool's tip profile: h(ρ) = height of the cutting surface above the tip at radius ρ (∞ beyond the cutting
/// radius). Used by the stock simulation and the 3D drop cutter.
#[derive(Clone, Debug)]
pub struct ToolProfile {
    pub r: f64,
    kind: ProfileKind,
    corner_r: f64,
    angle: f64,
    tip_d: f64,
}
#[derive(Clone, Copy, Debug)]
enum ProfileKind {
    Ball,
    Bull,
    Drill,
    Chamfer,
    Flat,
}
impl ToolProfile {
    /// `h(p)`.
    pub fn h(&self, p: f64) -> f64 {
        let r = self.r;
        if p > r {
            return f64::INFINITY;
        }
        let k_for = |angle: f64| 1.0 / crate::js::tan((angle / 2.0) * std::f64::consts::PI / 180.0);
        match self.kind {
            ProfileKind::Ball => r - crate::js::sqrt(crate::js::max(0.0, r * r - p * p)),
            ProfileKind::Bull => {
                let rc = self.corner_r;
                let a = r - rc;
                if p <= a { 0.0 } else { rc - crate::js::sqrt(crate::js::max(0.0, rc * rc - (p - a) * (p - a))) }
            }
            ProfileKind::Drill => p * k_for(self.angle),
            ProfileKind::Chamfer => {
                let rt = self.tip_d / 2.0;
                if p <= rt { 0.0 } else { (p - rt) * k_for(self.angle) }
            }
            ProfileKind::Flat => 0.0,
        }
    }
    /// The drill's tip height `R * k` (None for the other kinds).
    pub fn tip(&self) -> Option<f64> {
        match self.kind {
            ProfileKind::Drill => Some(self.r * (1.0 / crate::js::tan((self.angle / 2.0) * std::f64::consts::PI / 180.0))),
            _ => None,
        }
    }
}
/// `profile(tool)`.
pub fn profile(tool: &Value) -> ToolProfile {
    let r = jv::n(tool, "d") / 2.0;
    let kind = match jv::s(tool, "kind") {
        "probe" | "ball" => ProfileKind::Ball,
        "bull" => ProfileKind::Bull,
        "drill" => ProfileKind::Drill,
        "chamfer" => ProfileKind::Chamfer,
        _ => ProfileKind::Flat,
    };
    ToolProfile { r, kind, corner_r: jv::n(tool, "cornerR"), angle: jv::n(tool, "angle"), tip_d: jv::n(tool, "tipD") }
}

/// `starterLibrary()`: one of each kind, T numbers 1–7.
pub fn starter_library() -> Vec<Value> {
    let with_id = |id: &str, pairs: &[(&str, f64)]| {
        let mut p = jv::Obj::new();
        p.insert("id".into(), Value::String(id.into()));
        for (k, v) in pairs {
            p.insert((*k).to_string(), jv::num(*v));
        }
        Value::Object(p)
    };
    vec![
        new_tool("flat", Some(&with_id("em6", &[("number", 1.0), ("d", 6.0), ("flutes", 3.0), ("fluteLen", 20.0)]))),
        new_tool("flat", Some(&with_id("em3", &[("number", 2.0), ("d", 3.0), ("flutes", 2.0), ("fluteLen", 12.0)]))),
        new_tool("ball", Some(&with_id("bm6", &[("number", 3.0), ("d", 6.0), ("flutes", 2.0), ("fluteLen", 18.0)]))),
        new_tool("bull", Some(&with_id("bn8", &[("number", 4.0), ("d", 8.0), ("flutes", 4.0), ("fluteLen", 22.0), ("cornerR", 1.0)]))),
        new_tool("drill", Some(&with_id("dr14", &[("number", 5.0), ("d", 14.0), ("fluteLen", 60.0)]))),
        new_tool("chamfer", Some(&with_id("ch90", &[("number", 6.0), ("d", 12.0), ("angle", 90.0), ("tipD", 0.0), ("fluteLen", 6.0)]))),
        new_tool("face", Some(&with_id("fm50", &[("number", 7.0), ("d", 50.0), ("flutes", 5.0), ("fluteLen", 6.0)]))),
    ]
}

// ---------------------------------------------------------------- tool libraries (0.7 LC.15)

/// The tools as a library file (JSON text). Ids are left out: the file's tools get new ones where they land.
pub fn export_library(tools: &[Value], name: &str) -> String {
    let clean_name = crate::js::slice16(&crate::js::strip_ctrl(name), 80);
    let list: Vec<Value> = tools
        .iter()
        .map(|tool| {
            let mut o = if tool.is_object() { tool.clone() } else { jv::obj(vec![]) };
            jv::del(&mut o, "id");
            o
        })
        .collect();
    let v = jv::obj(vec![
        ("format", LIBRARY_FORMAT.into()),
        ("version", jv::num(LIBRARY_VERSION as f64)),
        ("name", clean_name.into()),
        ("speedsNote", SPEEDS_SOURCE.into()),
        ("tools", Value::Array(list)),
    ]);
    format!("{}\n", jv::stringify_pretty(&v, 1))
}

/// A library file (JSON text or an object) → tools with ids of their own; every tool range-checked like a study's.
pub fn read_library(src: &Value) -> Result<Vec<Value>, String> {
    let parsed;
    let j: &Value = match src {
        Value::String(s) => {
            if crate::js::len16(s) > LIBRARY_BYTES {
                return Err(t("mfg.lib.err.big", &[]));
            }
            parsed = jv::parse(s).ok_or_else(|| t("mfg.lib.err.json", &[]))?;
            &parsed
        }
        other => other,
    };
    if !j.is_object() || j.get("format").and_then(Value::as_str) != Some(LIBRARY_FORMAT) {
        return Err(t("mfg.lib.err.format", &[]));
    }
    let ver = j.get("version").and_then(Value::as_f64);
    let v1 = LIBRARY_VERSION as f64;
    if ver != Some(v1) && ver != Some(2.0) {
        return Err(if ver.is_some_and(|v| v > 2.0) { t("mfg.lib.err.newer", &[]) } else { t("mfg.lib.err.version", &[]) });
    }
    let tools = j.get("tools").and_then(Value::as_array).filter(|a| a.len() <= LIBRARY_MAX).ok_or_else(|| t("mfg.lib.err.list", &[]))?;
    let mut out = Vec::new();
    let mut k = 0usize;
    for x in tools {
        if ver == Some(2.0) && x.get("kind").and_then(Value::as_str) == Some("router") {
            continue;
        }
        let mut copy = if x.is_object() { x.clone() } else { jv::obj(vec![]) };
        jv::set(&mut copy, "id", Value::String(format!("lib{k}")));
        out.push(read_tool(&copy)?);
        k = k.saturating_add(1);
    }
    Ok(out)
}

/// `sameTool(a, b)`: the same size, kind, flutes, overrides and holder.
pub fn same_tool(a: &Value, b: &Value) -> bool {
    const FIELDS: [&str; 13] =
        ["kind", "d", "flutes", "fluteLen", "cornerR", "angle", "tipD", "material", "vc", "fz", "rpm", "feed", "lead"];
    if !FIELDS.iter().all(|k| jv::strict_eq(a.get(*k), b.get(*k))) {
        return false;
    }
    let ha = a.get("holder").filter(|v| jv::truthy(Some(v))).cloned().unwrap_or(Value::Null);
    let hb = b.get("holder").filter(|v| jv::truthy(Some(v))).cloned().unwrap_or(Value::Null);
    jv::stringify(&ha) == jv::stringify(&hb)
}

fn base36(mut n: u64) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = Vec::new();
    while n > 0 {
        let d = (n % 36) as usize;
        out.push(DIGITS.get(d).copied().unwrap_or(b'0'));
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_else(|_| "0".into())
}
static MERGE_SEQ: AtomicU64 = AtomicU64::new(1);

/// Put tools into a list: a tool that is already there (same kind, size, flutes and overrides) is skipped; one whose
/// T number is taken gets the next free number; ids are made new. → `{tools (the whole list), added, skipped,
/// renumbered [{name, from, to}]}`.
pub fn merge_tools(existing: &[Value], incoming: &[Value]) -> Result<Value, String> {
    let mut out: Vec<Value> = existing.to_vec();
    let mut added: Vec<Value> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    let mut renumbered: Vec<Value> = Vec::new();
    let mut ids: Vec<Value> = out.iter().filter_map(|x| x.get("id").cloned()).collect();
    let mut nums: Vec<f64> = out.iter().filter_map(|x| x.get("number").and_then(Value::as_f64)).collect();
    for tl in incoming {
        if out.iter().any(|x| same_tool(x, tl)) {
            skipped.push(tl.clone());
            continue;
        }
        let id = loop {
            let n = MERGE_SEQ.fetch_add(1, Ordering::Relaxed);
            let id = Value::String(format!("tl{}", base36(n)));
            if !ids.iter().any(|x| jv::strict_eq(Some(x), Some(&id))) {
                break id;
            }
        };
        let tl_num = tl.get("number").cloned();
        let mut number = tl_num.clone();
        if let Some(nv) = tl_num.as_ref().and_then(Value::as_f64)
            && nums.iter().any(|x| *x == nv)
        {
            let mut n = 1.0f64;
            while nums.iter().any(|x| *x == n) && n <= 999.0 {
                n += 1.0;
            }
            if n > 999.0 {
                return Err(t("mfg.lib.err.numbers", &[]));
            }
            let mut r = jv::Obj::new();
            if let Some(name) = tl.get("name") {
                r.insert("name".into(), name.clone());
            }
            r.insert("from".into(), jv::num(nv));
            r.insert("to".into(), jv::num(n));
            renumbered.push(Value::Object(r));
            let nv_value = jv::num(n);
            number = Some(nv_value);
            nums.push(n);
        }
        let mut copy = if tl.is_object() { tl.clone() } else { jv::obj(vec![]) };
        jv::set(&mut copy, "id", id.clone());
        if let Some(nv) = number {
            jv::set(&mut copy, "number", nv);
        }
        ids.push(id);
        out.push(copy.clone());
        added.push(copy);
    }
    Ok(jv::obj(vec![
        ("tools", Value::Array(out)),
        ("added", Value::Array(added)),
        ("skipped", Value::Array(skipped)),
        ("renumbered", Value::Array(renumbered)),
    ]))
}

/// The storage a person's own tools and cribs live in (`localStorage`: `getItem` / `setItem`; a missing key is None
/// and a refused write is false, as a thrown error in the JS is caught into null / false).
pub trait Storage {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str) -> bool;
}

/// My saved tools (empty where the browser keeps nothing; never throws).
pub fn saved_library(storage: Option<&dyn Storage>) -> Vec<Value> {
    let Some(st) = storage else { return Vec::new() };
    let Some(raw) = st.get(LIBRARY_KEY).filter(|r| !r.is_empty()) else { return Vec::new() };
    read_library(&Value::String(raw)).unwrap_or_default()
}

fn lib_result(ok: bool, added: Vec<Value>, skipped: Vec<Value>, renumbered: Vec<Value>) -> Value {
    jv::obj(vec![
        ("ok", Value::Bool(ok)),
        ("added", Value::Array(added)),
        ("skipped", Value::Array(skipped)),
        ("renumbered", Value::Array(renumbered)),
    ])
}
/// Add tools to my saved library (the same rules as [`merge_tools`]). → `{ok, added, skipped, renumbered}`; a merge
/// that runs out of T numbers is the JS's thrown `mfg.lib.err.numbers` error.
pub fn save_to_library(tools: &[Value], storage: Option<&dyn Storage>) -> Result<Value, String> {
    let saved = saved_library(storage);
    let m = merge_tools(&saved, tools)?;
    let take = |k: &str| m.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
    let Some(st) = storage else { return Ok(lib_result(false, Vec::new(), Vec::new(), Vec::new())) };
    let all: Vec<Value> = take("tools");
    let text = export_library(&all, "");
    if !st.set(LIBRARY_KEY, &text) {
        return Ok(lib_result(false, Vec::new(), Vec::new(), Vec::new()));
    }
    Ok(lib_result(true, take("added"), take("skipped"), take("renumbered")))
}

/// Take the tool at `index` out of my saved library.
pub fn remove_from_library(index: f64, storage: Option<&dyn Storage>) -> bool {
    let mut list = saved_library(storage);
    if !(index >= 0.0 && index < list.len() as f64) {
        return false;
    }
    let i = index.trunc() as usize;
    list.remove(i);
    let Some(st) = storage else { return false };
    let text = export_library(&list, "");
    st.set(LIBRARY_KEY, &text)
}

// ---------------------------------------------------------------- tool cribs (0.15 MW.863)

/// `cribName(s)`: controls to spaces, whitespace runs to one space, trimmed, 80 UTF-16 units, trimmed.
pub fn crib_name(s: &str) -> String {
    let mapped: String = s.chars().map(|c| if c <= '\u{1f}' || c == '\u{7f}' { ' ' } else { c }).collect();
    let mut collapsed = String::with_capacity(mapped.len());
    let mut in_ws = false;
    for c in mapped.chars() {
        if crate::js::is_ws(c) {
            if !in_ws {
                collapsed.push(' ');
                in_ws = true;
            }
        } else {
            collapsed.push(c);
            in_ws = false;
        }
    }
    let trimmed = crate::js::trim(&collapsed);
    let sliced = crate::js::slice16(trimmed, 80);
    crate::js::trim(&sliced).to_string()
}
fn crib_name_value(v: Option<&Value>) -> String {
    crib_name(&js_str_or_empty(v))
}
fn strip_ids(tools: &[Value]) -> Vec<Value> {
    tools
        .iter()
        .map(|tool| {
            let mut o = if tool.is_object() { tool.clone() } else { jv::obj(vec![]) };
            jv::del(&mut o, "id");
            o
        })
        .collect()
}
/// A stored crib → `{name, tools}` or None when it cannot be read.
fn read_crib(e: &Value) -> Option<Value> {
    let name = crib_name_value(e.get("name"));
    if name.is_empty() {
        return None;
    }
    let tools = e.get("tools").cloned().unwrap_or(Value::Null);
    let src = jv::obj(vec![("format", LIBRARY_FORMAT.into()), ("version", jv::num(LIBRARY_VERSION as f64)), ("tools", tools)]);
    let list = read_library(&src).ok()?;
    Some(jv::obj(vec![("name", name.into()), ("tools", Value::Array(list))]))
}
/// The store as it lies: entries we cannot read stay in `all`, so writing back never drops them.
struct CribStore {
    all: Vec<Value>,
    broken: Option<String>,
}
fn crib_store(storage: Option<&dyn Storage>) -> CribStore {
    let Some(st) = storage else { return CribStore { all: Vec::new(), broken: None } };
    let Some(raw) = st.get(CRIB_KEY).filter(|r| !r.is_empty()) else { return CribStore { all: Vec::new(), broken: None } };
    if let Some(j) = jv::parse(&raw)
        && let Some(list) = j.get("cribs").and_then(Value::as_array)
    {
        return CribStore { all: list.clone(), broken: None };
    }
    CribStore { all: Vec::new(), broken: Some(raw) }
}
fn write_cribs(st: &CribStore, storage: Option<&dyn Storage>) -> bool {
    let Some(store) = storage else { return false };
    if let Some(broken) = &st.broken
        && !store.set(&format!("{CRIB_KEY}.damaged"), broken)
    {
        return false;
    }
    let text = jv::stringify(&jv::obj(vec![("version", jv::num(1.0)), ("cribs", Value::Array(st.all.clone()))]));
    store.set(CRIB_KEY, &text)
}
fn crib_at(all: &[Value], name: &str) -> Option<usize> {
    all.iter().position(|e| {
        let e_name = e.get("name");
        crate::js::lower(&crib_name_value(e_name)) == crate::js::lower(&crib_name(name)) && read_crib(e).is_some()
    })
}

/// The saved cribs → `{list [{name, tools}], damaged (true: something in the store could not be read)}`; never throws.
pub fn saved_cribs(storage: Option<&dyn Storage>) -> Value {
    let st = crib_store(storage);
    let read: Vec<Option<Value>> = st.all.iter().map(read_crib).collect();
    let damaged = st.broken.is_some() || read.iter().any(Option::is_none);
    let list: Vec<Value> = read.into_iter().flatten().collect();
    jv::obj(vec![("list", Value::Array(list)), ("damaged", Value::Bool(damaged))])
}

/// Save tools as a crib → `{ok, why: 'name'|'empty'|'many'|'exists'|'full'|'tools'|'storage', name?}`; `replace`
/// overwrites one of that name.
pub fn save_crib(name: &str, tools: &[Value], storage: Option<&dyn Storage>, replace: bool) -> Value {
    let n = crib_name(name);
    if n.is_empty() {
        return jv::obj(vec![("ok", Value::Bool(false)), ("why", "name".into())]);
    }
    if tools.is_empty() {
        return jv::obj(vec![("ok", Value::Bool(false)), ("why", "empty".into())]);
    }
    if tools.len() > LIBRARY_MAX {
        return jv::obj(vec![("ok", Value::Bool(false)), ("why", "many".into())]);
    }
    let mut st = crib_store(storage);
    let at = crib_at(&st.all, &n);
    if let Some(i) = at
        && !replace
    {
        let existing = crib_name_value(st.all.get(i).and_then(|e| e.get("name")));
        return jv::obj(vec![("ok", Value::Bool(false)), ("why", "exists".into()), ("name", existing.into())]);
    }
    if at.is_none() && st.all.len() >= CRIB_MAX {
        return jv::obj(vec![("ok", Value::Bool(false)), ("why", "full".into())]);
    }
    let entry = jv::obj(vec![("name", n.clone().into()), ("tools", Value::Array(strip_ids(tools)))]);
    if read_crib(&entry).is_none() {
        return jv::obj(vec![("ok", Value::Bool(false)), ("why", "tools".into())]);
    }
    match at {
        Some(i) => {
            if let Some(slot) = st.all.get_mut(i) {
                *slot = entry;
            }
        }
        None => st.all.push(entry),
    }
    if write_cribs(&st, storage) {
        jv::obj(vec![("ok", Value::Bool(true)), ("name", n.into())])
    } else {
        jv::obj(vec![("ok", Value::Bool(false)), ("why", "storage".into())])
    }
}

/// Rename a crib → `{ok, why: 'name'|'gone'|'exists'|'storage', name?}`.
pub fn rename_crib(from: &str, to: &str, storage: Option<&dyn Storage>) -> Value {
    let n = crib_name(to);
    if n.is_empty() {
        return jv::obj(vec![("ok", Value::Bool(false)), ("why", "name".into())]);
    }
    let mut st = crib_store(storage);
    let at = crib_at(&st.all, from);
    let other = crib_at(&st.all, &n);
    let Some(at) = at else {
        return jv::obj(vec![("ok", Value::Bool(false)), ("why", "gone".into())]);
    };
    if let Some(o) = other
        && o != at
    {
        let existing = crib_name_value(st.all.get(o).and_then(|e| e.get("name")));
        return jv::obj(vec![("ok", Value::Bool(false)), ("why", "exists".into()), ("name", existing.into())]);
    }
    if let Some(slot) = st.all.get_mut(at) {
        let mut updated = if slot.is_object() { slot.clone() } else { jv::obj(vec![]) };
        jv::set(&mut updated, "name", n.clone().into());
        *slot = updated;
    }
    if write_cribs(&st, storage) {
        jv::obj(vec![("ok", Value::Bool(true)), ("name", n.into())])
    } else {
        jv::obj(vec![("ok", Value::Bool(false)), ("why", "storage".into())])
    }
}

/// Delete a crib.
pub fn delete_crib(name: &str, storage: Option<&dyn Storage>) -> bool {
    let mut st = crib_store(storage);
    let Some(at) = crib_at(&st.all, name) else { return false };
    st.all.remove(at);
    write_cribs(&st, storage)
}

/// A tool library file as a new crib, named by the file's name field, else `fallback`; a taken name gets a number,
/// so nothing is overwritten. Throws [`read_library`]'s reasons. → `{ok, why: 'empty'|'full'|'storage', name?, count?}`.
pub fn import_crib(src: &Value, fallback: &str, storage: Option<&dyn Storage>) -> Result<Value, String> {
    let tools = read_library(src)?;
    if tools.is_empty() {
        return Ok(jv::obj(vec![("ok", Value::Bool(false)), ("why", "empty".into())]));
    }
    let parsed = match src {
        Value::String(s) => jv::parse(s).unwrap_or(Value::Null),
        other => other.clone(),
    };
    let file = crib_name_value(parsed.get("name"));
    let base = if !file.is_empty() {
        file
    } else {
        let fb = crib_name(fallback);
        if fb.is_empty() { "Crib".to_string() } else { fb }
    };
    let st = crib_store(storage);
    let mut name = base.clone();
    let mut k = 2u64;
    while crib_at(&st.all, &name).is_some() {
        name = format!("{} ({k})", crate::js::trim(&crate::js::slice16(&base, 74)));
        k = k.saturating_add(1);
    }
    let r = save_crib(&name, &tools, storage, false);
    if jv::is_true(r.get("ok")) {
        Ok(jv::obj(vec![
            ("ok", Value::Bool(true)),
            ("name", r.get("name").cloned().unwrap_or(Value::Null)),
            ("count", jv::unum(tools.len())),
        ]))
    } else {
        Ok(jv::obj(vec![("ok", Value::Bool(false)), ("why", r.get("why").cloned().unwrap_or(Value::Null))]))
    }
}
