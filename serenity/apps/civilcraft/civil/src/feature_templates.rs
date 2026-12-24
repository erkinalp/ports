//! feature-templates.js — a corridor template applied along a feature line: the line is the horizontal alignment and its
//! elevations the profile, the template is the assembly's region, and the result is one grading item of kind
//! `ftemplate` swept by corridorPatch.

use crate::alignment::{Alignment, Pi, build_alignment};
use crate::corridor::{Assembly, default_assembly};
use crate::featureline::flatten_feature;
use crate::i18n::t;
use crate::js::{J, arr, fin, hypot};
use crate::profile::{Profile, Pvi, build_profile};
use crate::tin::Surface;
use serde_json::{Map, Value, json};
use std::sync::Arc;

pub const MAX_FT: usize = 400;
pub const SIDES: [&str; 3] = ["both", "L", "R"];
pub const STUB_ID: &str = "_stub";

fn num_in(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    let n = match v {
        Some(Value::Number(x)) => x.as_f64()?,
        Some(Value::String(s)) => crate::js::str_to_number(s),
        _ => return None,
    };
    (n.is_finite() && n >= lo && n <= hi).then_some(n)
}

/// `cleanFeatureTemplate(o)` → record | null (untrusted: the project file).
pub fn clean_feature_template(o: Option<&Value>) -> Option<Value> {
    let o = o.filter(|v| v.is_object())?;
    let line = crate::js::string_of(o.get("line"));
    let line_ok =
        line.len() <= 17 && line.starts_with('f') && line.get(1..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()));
    let tpl = o.get("tpl").and_then(Value::as_str)?;
    let tpl_ok = !tpl.is_empty() && tpl.len() <= 40 && tpl.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !line_ok || !tpl_ok {
        return None;
    }
    let mut out = Map::new();
    let id_raw = o.get("id").and_then(Value::as_str).unwrap_or("");
    let id_ok = id_raw.len() <= 18
        && id_raw.starts_with("ft")
        && id_raw.get(2..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()));
    out.insert("id".into(), if id_ok { Value::String(id_raw.to_string()) } else { Value::Null });
    let name_raw: String =
        crate::js::string_of(o.get("name")).chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    let name = name_raw.trim().chars().take(120).collect::<String>();
    out.insert("name".into(), Value::String(if name.is_empty() { t("ft.name.default", &[]) } else { name }));
    out.insert("line".into(), Value::String(line));
    out.insert("tpl".into(), Value::String(tpl.to_string()));
    let side = o.get("side").and_then(Value::as_str).filter(|s| SIDES.contains(s)).unwrap_or("both");
    out.insert("side".into(), Value::String(side.to_string()));
    out.insert("on".into(), Value::Bool(o.get("on") != Some(&Value::Bool(false))));
    for k in ["from", "to"] {
        if o.get(k).is_some_and(|v| !v.is_null())
            && let Some(v) = num_in(o.get(k), -1e9, 1e9)
        {
            out.insert(k.into(), crate::js::jnum(v));
        }
    }
    for k in ["cut", "fill"] {
        if o.get(k).is_some_and(|v| !v.is_null())
            && let Some(v) = num_in(o.get(k), 0.01, 100.0)
        {
            out.insert(k.into(), crate::js::jnum(v));
        }
    }
    Some(Value::Object(out))
}

/// The stub template (a 0.001:1 daylight) used on the side a single-side template leaves alone.
pub fn stub_template() -> Value {
    crate::templates::clean_template(
        Some(&json!({
            "id": STUB_ID, "name": "stub", "kind": "end",
            "params": [{ "key": "c", "value": 0.001, "kind": "ratio" }],
            "points": [{ "code": "DL", "from": "0", "kind": "daylight", "cut": "c", "fill": "c", "top": true }],
            "components": []
        })),
        "ft",
    )
    .unwrap_or(Value::Null)
}

/// The feature template's alignment, profile and assembly (feature-templates.js `featureTemplateRig`).
#[derive(Clone)]
pub struct Rig {
    pub ok: bool,
    pub problems: Vec<String>,
    pub al: Option<Arc<Alignment>>,
    pub prof: Option<Arc<Profile>>,
    pub asm: Option<Assembly>,
    pub length: f64,
    pub line: Value,
}
impl Rig {
    pub fn j(&self) -> Value {
        json!({
            "ok": self.ok, "problems": self.problems, "length": crate::js::jnum(self.length),
            "line": self.line,
            "al": self.al.as_ref().map(|a| a.j()).unwrap_or(Value::Null),
        })
    }
    fn bad(msg: String) -> Rig {
        Rig { ok: false, problems: vec![msg], al: None, prof: None, asm: None, length: 0.0, line: Value::Null }
    }
}

/// `featureTemplateRig(ft)`: the line's alignment / profile and the assembly that puts the template on its sides.
pub fn rig(state: &Value, units: &str, ft: &Value) -> Rig {
    let line_id = ft.get("line").and_then(Value::as_str).unwrap_or("");
    let tpl_id = ft.get("tpl").and_then(Value::as_str).unwrap_or("");
    let f = arr(state.get("features")).iter().find(|x| x.get("id").and_then(Value::as_str) == Some(line_id)).cloned();
    let tpl = arr(state.get("templates")).iter().find(|x| x.get("id").and_then(Value::as_str) == Some(tpl_id)).cloned();
    let Some(fv) = f else { return Rig::bad(t("ft.err.line", &[])) };
    let f = crate::featureline::read_feature(&fv);
    if f.pts.len() < 2 {
        return Rig::bad(t("ft.err.line", &[]));
    }
    let Some(tpl) = tpl.filter(|x| matches!(x.get("kind").and_then(Value::as_str), Some("pavement") | Some("end"))) else {
        return Rig::bad(t("ft.err.tpl", &[]));
    };
    let p = flatten_feature(&f);
    let mut sta: Vec<f64> = vec![0.0];
    for i in 1..p.len() {
        let prev = sta.last().copied().unwrap_or(0.0);
        let (a, b) = (p.get(i - 1), p.get(i));
        let d = match (a, b) {
            (Some(a), Some(b)) => hypot(b.x - a.x, b.y - a.y),
            _ => 0.0,
        };
        sta.push(prev + d);
    }
    let pis: Vec<Pi> = p
        .iter()
        .enumerate()
        .filter(|(i, _)| *i == 0 || sta.get(*i).copied().unwrap_or(0.0) - sta.get(i.saturating_sub(1)).copied().unwrap_or(0.0) > 1e-9)
        .map(|(_, q)| Pi { x: q.x, y: q.y, r: 0.0, ..Default::default() })
        .collect();
    let mut pvis: Vec<Pvi> = Vec::new();
    for (i, q) in p.iter().enumerate() {
        let z = q.z;
        if z.is_finite() {
            let st = sta.get(i).copied().unwrap_or(0.0);
            if pvis.last().is_none_or(|last| st - last.sta > 1e-6) {
                pvis.push(Pvi { sta: st, z, l: None, k: None, r: 0.0 });
            }
        }
    }
    if pvis.len() < 2 {
        return Rig::bad(t("ft.err.z", &[]));
    }
    let al = build_alignment(&pis, 0.0);
    let prof = build_profile(&pvis);
    if !al.ok() {
        return Rig::bad(t("corr.err.al", &[]));
    }
    if !prof.ok() {
        return Rig::bad(t("corr.err.prof", &[]));
    }
    let m = units == "m";
    let def = default_assembly(units);
    let own = fin(fv.get("stroke")).filter(|x| *x > 0.0).unwrap_or(0.0);
    let length = sta.last().copied().unwrap_or(0.0);
    let station_step = (if own > 0.0 { own } else { crate::featureline::stroke_default(units) }).max(length / 4000.0);
    let extra: Vec<f64> =
        p.iter().enumerate().filter(|(i, q)| *i > 0 && *i + 1 < p.len() && q.v >= 0).filter_map(|(i, _)| sta.get(i).copied()).collect();
    let side_ft = ft.get("side").and_then(Value::as_str).unwrap_or("both");
    // 0.13 WB.10: the feature template's point controls (a use's ctl), cleaned through point-controls
    let ctl = crate::point_controls::clean_ctl(ft.get("ctl"));
    let use_of = |id: &str| -> Value {
        let mut o = serde_json::Map::new();
        o.insert("tpl".into(), json!(id));
        if let Some(c) = &ctl {
            o.insert("ctl".into(), c.clone());
        }
        Value::Object(o)
    };
    let side = |on: bool| -> Value {
        if !on {
            json!({ "uses": [], "end": use_of(STUB_ID) })
        } else if tpl.get("kind").and_then(Value::as_str) == Some("end") {
            json!({ "uses": [], "end": use_of(tpl_id) })
        } else {
            json!({ "uses": [use_of(tpl_id)], "end": null })
        }
    };
    let mut templates = std::collections::HashMap::new();
    templates.insert(tpl_id.to_string(), tpl.clone());
    if let Some(stub) = Some(stub_template()).filter(Value::is_object) {
        templates.insert(STUB_ID.to_string(), stub);
    }
    let (def_cut, def_fill) = (def.cut, def.fill);
    let mut asm = def;
    asm.cut = fin(ft.get("cut")).unwrap_or(def_cut);
    asm.fill = fin(ft.get("fill")).unwrap_or(def_fill);
    asm.step = if m { 3.0 } else { 10.0 };
    asm.station_step = Some(station_step);
    asm.extra_stations = extra;
    asm.regions = vec![json!({ "from": 0.0, "L": side(side_ft != "R"), "R": side(side_ft != "L") })];
    asm.templates = templates;
    asm.from = fin(ft.get("from"));
    asm.to = fin(ft.get("to"));
    Rig { ok: true, problems: Vec::new(), al: Some(Arc::new(al)), prof: Some(Arc::new(prof)), asm: Some(asm), length, line: fv }
}

/// `featureTemplateDeps()`: for the project's memo keys.
pub fn feature_template_deps(state: &Value) -> String {
    let list = arr(state.get("featureTemplates"));
    if list.is_empty() {
        return String::new();
    }
    let ids: Vec<String> = list.iter().filter_map(|x| x.get("line").and_then(Value::as_str).map(str::to_string)).collect();
    let tp: Vec<String> = list.iter().filter_map(|x| x.get("tpl").and_then(Value::as_str).map(str::to_string)).collect();
    let feats: Vec<Value> = arr(state.get("features"))
        .iter()
        .filter(|f| f.get("id").and_then(Value::as_str).is_some_and(|id| ids.iter().any(|x| x == id)))
        .map(|f| json!([f.get("id"), f.get("pts"), f.get("closed"), f.get("stroke")]))
        .collect();
    let tpls: Vec<Value> = arr(state.get("templates"))
        .iter()
        .filter(|x| x.get("id").and_then(Value::as_str).is_some_and(|id| tp.iter().any(|x| x == id)))
        .cloned()
        .collect();
    crate::project::js_stringify(&json!(["ft", list, feats, tpls, state.get("units")]))
}

/// `featureTemplateLines(ft)`: the design lines a template makes against the existing ground, for a feature group.
pub fn feature_template_lines(state: &Value, units: &str, surface: Option<&Surface>, ft: &Value) -> Vec<Value> {
    let r = rig(state, units, ft);
    let (Some(al), Some(prof), Some(asm)) = (r.al.as_ref(), r.prof.as_ref(), r.asm.as_ref()) else { return Vec::new() };
    let Some(eg) = surface else { return Vec::new() };
    let out = crate::corridor::corridor_patch(eg, Some(al), Some(prof), asm);
    let name = ft.get("name").and_then(Value::as_str).unwrap_or("");
    out.patch
        .breaklines
        .iter()
        .filter(|b| b.pts.len() >= 2 && b.name != "section")
        .map(|b| {
            let nm = if b.name.is_empty() { name.to_string() } else { b.name.clone() };
            json!({ "name": nm, "pts": b.pts.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>() })
        })
        .collect()
}

/// A feature group's terrain input with the lines of its template members added as design features (for groupBuilt).
pub fn group_with_template_lines(state: &Value, units: &str, surface: Option<&Surface>, g: &Value) -> (Value, Value) {
    let m = crate::feature_groups::members_of(g);
    let tpl_ids: Vec<String> = arr(m.get("templates")).iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    if tpl_ids.is_empty() {
        return (g.clone(), state.clone());
    }
    let mut st2 = state.clone();
    let mut g2 = g.clone();
    for ftid in tpl_ids {
        let Some(ft) =
            arr(state.get("featureTemplates")).iter().find(|x| x.get("id").and_then(Value::as_str) == Some(ftid.as_str())).cloned()
        else {
            continue;
        };
        let lines = feature_template_lines(state, units, surface, &ft);
        for (k, l) in lines.iter().enumerate() {
            let fid = format!("ftl-{ftid}-{k}");
            let feat = json!({ "id": fid, "name": l.get("name").cloned().unwrap_or(Value::Null), "pts": l.get("pts").cloned().unwrap_or(Value::Array(Vec::new())), "closed": false, "use": "off" });
            if let Some(fs) = st2.get_mut("features").and_then(Value::as_array_mut) {
                if fs.iter().any(|x| x.get("id").and_then(Value::as_str) == Some(fid.as_str())) {
                    continue;
                }
                fs.push(feat);
            }
            if let Some(members) = g2.get_mut("members").and_then(Value::as_array_mut) {
                members.push(json!({ "kind": "line", "id": fid }));
            }
        }
    }
    (g2, st2)
}
