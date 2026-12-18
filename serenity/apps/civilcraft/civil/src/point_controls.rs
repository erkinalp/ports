//! point-controls.js — template point controls for corridors built from templates (0.13 WB.10): the untrusted control /
//! super-table cleaners, the rate table, the control sources (the corridor's own alignment, an offset alignment of the
//! parent, another alignment cut by the section line), and the evaluator that moves a template point by an alignment
//! control (hz / vt) or a super-elevation control (rate × signed offset from a reference) and logs every fallback.

#![allow(
    clippy::too_many_lines,
    clippy::indexing_slicing,
    clippy::similar_names,
    clippy::map_unwrap_or,
    clippy::collapsible_if,
    clippy::too_many_arguments,
    clippy::manual_range_contains,
    clippy::large_enum_variant,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::question_mark,
    clippy::collapsible_match
)]

use crate::alignment::Alignment;
use crate::js::arr;
use crate::offset_alignment::OffsetAlignment;
use crate::profile::Profile;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

pub const MAX_RATES: usize = 12;
pub const MAX_RATE_ROWS: usize = 400;
pub const MAX_CTL: usize = 16;
pub const MAX_SLOPE: f64 = 1.0;
pub const CONTROL_KINDS: [&str; 3] = ["slope", "delta", "vertical"];
pub const TRANSITIONS: [&str; 3] = ["linear", "curve", "hold"];

fn fin(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}
fn clean_str(v: &str, n: usize) -> String {
    let s: String = v.chars().map(|c| if (c as u32) < 0x20 || c as u32 == 0x7f { ' ' } else { c }).collect();
    s.trim().chars().take(n).collect()
}
fn key_ok(s: &str) -> bool {
    let mut c = s.chars();
    match c.next() {
        Some(f) if f.is_ascii_lowercase() => {}
        _ => return false,
    }
    let n = s.chars().count();
    n <= 24 && s.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
}
fn code_ok(s: &str) -> bool {
    let mut c = s.chars();
    match c.next() {
        Some(f) if f.is_ascii_uppercase() => {}
        _ => return false,
    }
    let n = s.chars().count();
    n <= 16 && s.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
}
fn src_ok(s: &str) -> bool {
    let (a, b) = if let Some(rest) = s.strip_prefix("oa") {
        ("oa", rest)
    } else if let Some(rest) = s.strip_prefix('a') {
        ("a", rest)
    } else {
        return false;
    };
    !a.is_empty() && !b.is_empty() && b.len() <= 16 && b.chars().all(|c| c.is_ascii_digit())
}

/// `cleanCtl(raw)`: the controls of a use (untrusted) or None.
pub fn clean_ctl(raw: Option<&Value>) -> Option<Value> {
    let raw = raw?.as_object()?;
    let mut out = Map::new();
    for (code, c) in raw.iter().take(64) {
        if !code_ok(code) || !c.is_object() {
            continue;
        }
        let mut spec = Map::new();
        if let Some(a) = c.get("a").filter(|a| a.is_object()) {
            let hz = a.get("hz").and_then(Value::as_bool) == Some(true);
            let vt = a.get("vt").and_then(Value::as_bool) == Some(true);
            if hz || vt {
                let mut e = Map::new();
                if let Some(src) = a.get("src").and_then(Value::as_str).filter(|s| src_ok(s)) {
                    e.insert("src".into(), json!(src));
                }
                if hz {
                    e.insert("hz".into(), json!(true));
                }
                if vt {
                    e.insert("vt".into(), json!(true));
                }
                if let Some(x) = fin(a.get("ho")).filter(|x| *x != 0.0 && x.abs() <= 1e6) {
                    e.insert("ho".into(), json!(x));
                }
                if let Some(x) = fin(a.get("vo")).filter(|x| *x != 0.0 && x.abs() <= 1e6) {
                    e.insert("vo".into(), json!(x));
                }
                spec.insert("a".into(), Value::Object(e));
            }
        }
        if let Some(s) = c.get("s").filter(|s| s.is_object()) {
            if let Some(rate) = s.get("rate").and_then(Value::as_str).filter(|r| key_ok(r)) {
                let mut e = Map::new();
                e.insert("rate".into(), json!(rate));
                if let Some(r) = s.get("ref").and_then(Value::as_str).filter(|r| *r != "CL" && (*r == "0" || code_ok(r))) {
                    e.insert("ref".into(), json!(r));
                }
                spec.insert("s".into(), Value::Object(e));
            }
        }
        if !spec.is_empty() {
            out.insert(code.clone(), Value::Object(spec));
            if out.len() >= MAX_CTL {
                break;
            }
        }
    }
    if out.is_empty() { None } else { Some(Value::Object(out)) }
}

/// `cleanRates(list)`: the super-elevation table (untrusted) or None.
pub fn clean_rates(list: Option<&Value>) -> Option<Value> {
    let mut out: Vec<Value> = Vec::new();
    for r in arr(list).iter().take(64) {
        let Some(key) = r.get("key").and_then(|v| v.as_str().map(str::to_string).or_else(|| Some(v.to_string()))) else { continue };
        if !key_ok(&key) || out.iter().any(|x| x.get("key").and_then(Value::as_str) == Some(key.as_str())) {
            continue;
        }
        let mut rows: Vec<(f64, f64, Option<String>)> = Vec::new();
        for q in arr(r.get("rows")).iter().take(MAX_RATE_ROWS) {
            let (Some(sta), Some(v)) = (fin(q.get("sta")), fin(q.get("v"))) else { continue };
            if v.abs() > MAX_SLOPE || sta.abs() > 1e9 {
                continue;
            }
            let tr = q.get("tr").and_then(Value::as_str).filter(|t| *t == "curve" || *t == "hold").map(str::to_string);
            rows.push((sta, v, tr));
        }
        rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut keep: Vec<(f64, f64, Option<String>)> = Vec::new();
        for q in rows {
            if keep.last().is_none_or(|l| q.0 - l.0 > 1e-9) {
                keep.push(q);
            }
        }
        if keep.is_empty() {
            continue;
        }
        let mut rec = Map::new();
        rec.insert("key".into(), json!(key));
        let nm = clean_str(r.get("name").and_then(Value::as_str).unwrap_or(""), 60);
        if !nm.is_empty() {
            rec.insert("name".into(), json!(nm));
        }
        rec.insert(
            "rows".into(),
            Value::Array(
                keep.iter()
                    .map(|(sta, v, tr)| {
                        let mut m = Map::new();
                        m.insert("sta".into(), json!(sta));
                        m.insert("v".into(), json!(v));
                        if let Some(t) = tr {
                            m.insert("tr".into(), json!(t));
                        }
                        Value::Object(m)
                    })
                    .collect(),
            ),
        );
        out.push(Value::Object(rec));
        if out.len() >= MAX_RATES {
            break;
        }
    }
    if out.is_empty() { None } else { Some(Value::Array(out)) }
}

/// `cleanPc(raw)`: `{rates}` or None.
pub fn clean_pc(raw: Option<&Value>) -> Option<Value> {
    let raw = raw?;
    let rates = clean_rates(raw.get("rates"))?;
    Some(json!({ "rates": rates }))
}

/// `rateValueAt(rate, sta)`: the cross slope of one rate at a station (linear, the S curve, or the hold).
pub fn rate_value_at(rate: &Value, sta: f64) -> Option<f64> {
    let rows = arr(rate.get("rows"));
    let v = |r: &Value, k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    if rows.is_empty() {
        return None;
    }
    if sta <= v(&rows[0], "sta") {
        return Some(v(&rows[0], "v"));
    }
    let last = rows.len() - 1;
    if sta >= v(&rows[last], "sta") {
        return Some(v(&rows[last], "v"));
    }
    let mut i = 0usize;
    while i + 1 < rows.len() && v(&rows[i + 1], "sta") < sta {
        i += 1;
    }
    let a = &rows[i];
    let b = &rows[i + 1];
    let u = (sta - v(a, "sta")) / (v(b, "sta") - v(a, "sta"));
    if b.get("tr").and_then(Value::as_str) == Some("hold") {
        return Some(if sta < v(b, "sta") { v(a, "v") } else { v(b, "v") });
    }
    let w = if b.get("tr").and_then(Value::as_str) == Some("curve") { u * u * (3.0 - 2.0 * u) } else { u };
    Some(v(a, "v") + (v(b, "v") - v(a, "v")) * w)
}

/// `rateStations(pc)`: every station the rate table names.
pub fn rate_stations(pc: &Value) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for r in arr(pc.get("rates")) {
        for q in arr(r.get("rows")) {
            if let Some(s) = q.get("sta").and_then(Value::as_f64) {
                out.push(s);
            }
        }
    }
    out
}

/// A section of a corridor a control is evaluated at.
#[derive(Clone, Copy, Debug)]
pub struct Sec {
    pub sta: f64,
    pub px: f64,
    pub py: f64,
    pub dir: f64,
    pub rx: f64,
    pub ry: f64,
    pub sx: f64,
    pub z0: f64,
    pub side: &'static str,
    pub region: i64,
    pub use_: i64,
}
/// A result of a source at a section: `(t, z, sta)` or a reason.
#[derive(Clone, Debug)]
pub enum SourceAt {
    Ok { t: f64, z: Option<f64>, sta: f64 },
    Why(String),
}

/// The control sources the evaluator asks: the corridor's own alignment, an offset alignment of it, or any other
/// alignment cut by the section line.
#[derive(Clone)]
pub enum Source {
    SelfSrc,
    Offset { name: String, oa: OffsetAlignment },
    Line { kind: &'static str, name: String, al: Alignment, prof: Option<Profile> },
}
impl Source {
    pub fn name(&self) -> &str {
        match self {
            Source::SelfSrc => "",
            Source::Offset { name, .. } | Source::Line { name, .. } => name,
        }
    }
    pub fn at(&self, sec: &Sec, nat_signed: f64) -> SourceAt {
        match self {
            Source::SelfSrc => SourceAt::Ok { t: 0.0, z: Some(sec.z0), sta: sec.sta },
            Source::Offset { oa, .. } => {
                let r = oa.at_parent_station(sec.sta);
                if r.is_null() || !oa.ok() {
                    return SourceAt::Why("gone".into());
                }
                if r.get("outside").and_then(Value::as_bool) == Some(true) {
                    return SourceAt::Why("range".into());
                }
                SourceAt::Ok {
                    t: r.get("off").and_then(Value::as_f64).unwrap_or(0.0),
                    z: r.get("z").and_then(Value::as_f64),
                    sta: r.get("sta").and_then(Value::as_f64).unwrap_or(sec.sta),
                }
            }
            Source::Line { al, prof, .. } => {
                let Some(span) = al.elements.first().map(|e| e.sta()).zip(al.elements.last().map(|e| e.sta() + e.len())) else {
                    return SourceAt::Why("gone".into());
                };
                let (start, end) = span;
                if !(end - start > 1e-9) {
                    return SourceAt::Why("gone".into());
                }
                let len = end - start;
                let n_n = (len.ceil() as usize).clamp(200, 20000);
                let n_at = |x: f64, y: f64| (x - sec.px) * sec.dir.cos() + (y - sec.py) * sec.dir.sin();
                let mut found: Vec<usize> = Vec::new();
                let mut prev = n_at(al.point_at(start).map_or(0.0, |p| p.x), al.point_at(start).map_or(0.0, |p| p.y));
                for k in 1..=n_n {
                    let s = start + (len * k as f64) / n_n as f64;
                    let p = al.point_at(s);
                    let n1 = p.map_or(0.0, |p| n_at(p.x, p.y));
                    if ((prev <= 0.0 && n1 >= 0.0) || (prev >= 0.0 && n1 <= 0.0)) && !(prev == 0.0 && n1 == 0.0) {
                        found.push(k);
                    }
                    prev = n1;
                }
                if found.is_empty() {
                    return SourceAt::Why("range".into());
                }
                let mut best: Option<(f64, f64)> = None;
                for k in found {
                    let mut lo = start + (len * (k - 1) as f64) / n_n as f64;
                    let mut hi = start + (len * k as f64) / n_n as f64;
                    let p_lo = al.point_at(lo).map_or((0.0, 0.0), |p| (p.x, p.y));
                    let p_hi = al.point_at(hi).map_or((0.0, 0.0), |p| (p.x, p.y));
                    let nl = n_at(p_lo.0, p_lo.1);
                    let nh = n_at(p_hi.0, p_hi.1);
                    let sgn = if nl < 0.0 { -1.0 } else { 1.0 };
                    let mut s: f64;
                    if nl.abs() < 1e-12 {
                        s = lo;
                    } else if nh.abs() < 1e-12 {
                        s = hi;
                    } else {
                        for _ in 0..70 {
                            s = (lo + hi) / 2.0;
                            let p = al.point_at(s).map_or((0.0, 0.0), |p| (p.x, p.y));
                            let v = n_at(p.0, p.1);
                            if (if v < 0.0 { -1.0 } else { 1.0 }) == sgn {
                                lo = s;
                            } else {
                                hi = s;
                            }
                        }
                        s = (lo + hi) / 2.0;
                    }
                    let p = al.point_at(s).map_or((0.0, 0.0), |p| (p.x, p.y));
                    let t = (p.0 - sec.px) * sec.rx + (p.1 - sec.py) * sec.ry;
                    if best.is_none_or(|b| (t - nat_signed).abs() < (b.0 - nat_signed).abs()) {
                        best = Some((t, s));
                    }
                }
                let Some((t, s)) = best else { return SourceAt::Why("range".into()) };
                let z = prof.as_ref().and_then(|p| p.elevation_at(s));
                SourceAt::Ok { t, z, sta: s }
            }
        }
    }
}

/// A resolved control of one template code.
#[derive(Clone)]
pub struct Resolved {
    pub spec: Value,
    pub source: Option<Source>,
    pub src_id: String,
    pub src_name: String,
    pub gone: bool,
}
/// `resolveCtl(ctl, env)`: a control's alignment id to its source. `env(id)` answers the alignment ("" or the corridor's
/// own id is the self source); None means gone.
pub fn resolve_ctl(ctl: Option<&Value>, alignment_id: &str, env: &dyn Fn(&str) -> Option<Source>) -> Vec<(String, Resolved)> {
    let mut out: Vec<(String, Resolved)> = Vec::new();
    for (code, spec) in ctl.and_then(Value::as_object).into_iter().flatten() {
        let src_id = spec.get("a").and_then(|a| a.get("src")).and_then(Value::as_str).unwrap_or("").to_string();
        let mut e = Resolved { spec: spec.clone(), source: None, src_id: src_id.clone(), src_name: String::new(), gone: false };
        if spec.get("a").is_some() {
            let src = if src_id.is_empty() || src_id == alignment_id { Some(Source::SelfSrc) } else { env(&src_id) };
            e.gone = src.is_none();
            e.src_name = src.as_ref().map(|s| s.name().to_string()).unwrap_or_default();
            e.source = src;
        }
        out.push((code.clone(), e));
    }
    out
}

/// One row of the control log (the report's `info.controls`).
#[derive(Clone, Debug, Default)]
pub struct LogEntry {
    pub side: String,
    pub region: i64,
    pub use_: i64,
    pub code: String,
    pub tpl: String,
    pub kind: String,
    pub hz: bool,
    pub vt: bool,
    pub src: String,
    pub src_name: String,
    pub ho: f64,
    pub vo: f64,
    pub rate: String,
    pub ref_: String,
    pub n: u64,
    pub used: u64,
    pub fb: Vec<f64>,
    pub nfb: u64,
    pub why: HashMap<String, u64>,
    pub min_rate: f64,
    pub max_rate: f64,
}
fn log_key(e: &LogEntry) -> String {
    format!("{}|{}|{}|{}|{}", e.side, e.region, e.use_, e.code, e.kind)
}
fn entry<'a>(log: &'a mut Vec<LogEntry>, key: &str, init: LogEntry) -> &'a mut LogEntry {
    if let Some(i) = log.iter().position(|e| log_key(e) == key) {
        return &mut log[i];
    }
    let mut e = init;
    e.min_rate = f64::INFINITY;
    e.max_rate = f64::NEG_INFINITY;
    log.push(e);
    let n = log.len();
    &mut log[n - 1]
}
fn fallback(e: &mut LogEntry, sta: f64, why: &str) {
    e.nfb += 1;
    *e.why.entry(why.to_string()).or_insert(0) += 1;
    if e.fb.len() < 6 {
        e.fb.push(sta);
    }
}

/// A template point a control may act on: its code and kind (slope / delta / vertical).
#[derive(Clone, Debug)]
pub struct ControlPoint {
    pub code: String,
    pub kind: String,
}

/// The evaluator for one side of one section (`makeControl(...)`'s returned function).
pub struct Control<'a> {
    pub resolved: &'a [(String, Resolved)],
    pub rates: Option<&'a Value>,
    pub sec: Sec,
    pub log: &'a mut Vec<LogEntry>,
    pub tpl_id: String,
}
impl Control<'_> {
    /// `control(q, nat, base, pts)` → `{o?, z?, mark}` or None. `pts` are the earlier template points by code (`o`, `z`).
    pub fn eval(&mut self, q: &ControlPoint, nat_o: f64, pts: &HashMap<String, (f64, Option<f64>)>) -> Option<Value> {
        let Some((_, r)) = self.resolved.iter().find(|(c, _)| c == &q.code).cloned() else { return None };
        if !CONTROL_KINDS.contains(&q.kind.as_str()) {
            return None;
        }
        let sec = self.sec;
        let (mut out_o, mut out_z): (Option<f64>, Option<f64>) = (None, None);
        let mut mark = String::new();
        if let Some(a) = r.spec.get("a").filter(|a| a.is_object()) {
            let hz = a.get("hz").and_then(Value::as_bool) == Some(true);
            let vt = a.get("vt").and_then(Value::as_bool) == Some(true);
            let ho = a.get("ho").and_then(Value::as_f64).unwrap_or(0.0);
            let vo = a.get("vo").and_then(Value::as_f64).unwrap_or(0.0);
            let key = format!("{}|{}|{}|{}|a", sec.side, sec.region, sec.use_, q.code);
            let init = LogEntry {
                side: sec.side.into(),
                region: sec.region,
                use_: sec.use_,
                code: q.code.clone(),
                tpl: self.tpl_id.clone(),
                kind: "a".into(),
                hz,
                vt,
                src: r.src_id.clone(),
                src_name: r.src_name.clone(),
                ho,
                vo,
                ..Default::default()
            };
            let src = r.source.clone();
            {
                let e = entry(self.log, &key, init);
                e.n += 1;
            }
            let c = match src.as_ref().map(|s| s.at(&sec, sec.sx * nat_o)) {
                Some(SourceAt::Ok { t, z, sta }) => Ok((t, z, sta)),
                Some(SourceAt::Why(w)) => Err(w),
                None => Err("gone".into()),
            };
            if let Err(why) = &c {
                if hz || vt {
                    let e = entry(self.log, &key, LogEntry::default());
                    fallback(e, sec.sta, why);
                }
            } else if let Ok((t, z, _sta)) = c {
                let mut ok = true;
                if hz {
                    let o = sec.sx * (t + ho);
                    if o < -1e-9 {
                        let e = entry(self.log, &key, LogEntry::default());
                        fallback(e, sec.sta, "side");
                        ok = false;
                    } else {
                        out_o = Some(o);
                        mark = "a".into();
                    }
                }
                if vt {
                    if let Some(z) = z {
                        out_z = Some(z + vo);
                        mark = "a".into();
                    } else {
                        let e = entry(self.log, &key, LogEntry::default());
                        fallback(e, sec.sta, "noz");
                        ok = false;
                    }
                }
                if ok {
                    let e = entry(self.log, &key, LogEntry::default());
                    e.used += 1;
                }
            }
        }
        if let Some(s) = r.spec.get("s").filter(|s| s.is_object()) {
            let rate_key = s.get("rate").and_then(Value::as_str).unwrap_or("").to_string();
            let ref_name = s.get("ref").and_then(Value::as_str).unwrap_or("CL").to_string();
            let key = format!("{}|{}|{}|{}|s", sec.side, sec.region, sec.use_, q.code);
            let init = LogEntry {
                side: sec.side.into(),
                region: sec.region,
                use_: sec.use_,
                code: q.code.clone(),
                tpl: self.tpl_id.clone(),
                kind: "s".into(),
                rate: rate_key.clone(),
                ref_: ref_name.clone(),
                ..Default::default()
            };
            {
                let e = entry(self.log, &key, init);
                e.n += 1;
            }
            let slope = self
                .rates
                .and_then(|rs| arr(rs.get("rates")).iter().find(|x| x.get("key").and_then(Value::as_str) == Some(rate_key.as_str())))
                .and_then(|rate| rate_value_at(rate, sec.sta));
            let ref_pt: Option<(f64, Option<f64>)> = if ref_name == "CL" { Some((0.0, Some(sec.z0))) } else { pts.get(&ref_name).copied() };
            match slope {
                None => {
                    let e = entry(self.log, &key, LogEntry::default());
                    fallback(e, sec.sta, "norate");
                }
                Some(slope) => match ref_pt {
                    None => {
                        let e = entry(self.log, &key, LogEntry::default());
                        fallback(e, sec.sta, "noref");
                    }
                    Some((ref_o, ref_z)) => match ref_z {
                        None => {
                            let e = entry(self.log, &key, LogEntry::default());
                            fallback(e, sec.sta, "noref");
                        }
                        Some(rz) => {
                            let o = out_o.unwrap_or(nat_o);
                            out_z = Some(rz + slope * sec.sx * (o - ref_o));
                            mark = if mark.is_empty() { "s".into() } else { "as".into() };
                            let e = entry(self.log, &key, LogEntry::default());
                            e.used += 1;
                            e.min_rate = e.min_rate.min(slope);
                            e.max_rate = e.max_rate.max(slope);
                        }
                    },
                },
            }
        }
        if out_o.is_none() && out_z.is_none() {
            return None;
        }
        let mut m = Map::new();
        if let Some(o) = out_o {
            m.insert("o".into(), json!(o));
        }
        if let Some(z) = out_z {
            m.insert("z".into(), json!(z));
        }
        m.insert("mark".into(), json!(mark));
        Some(Value::Object(m))
    }
}

/// `logRows(log)`: the log as report rows, sorted by side, region, use, code, type.
pub fn log_rows(log: &[LogEntry]) -> Vec<Value> {
    let mut rows: Vec<&LogEntry> = log.iter().collect();
    rows.sort_by(|p, q| {
        p.side.cmp(&q.side).then(p.region.cmp(&q.region)).then(p.use_.cmp(&q.use_)).then(p.code.cmp(&q.code)).then(p.kind.cmp(&q.kind))
    });
    rows.into_iter()
        .map(|e| {
            let mut why = Map::new();
            for (k, v) in &e.why {
                why.insert(k.clone(), json!(v));
            }
            json!({ "side": e.side, "region": e.region, "use": e.use_, "code": e.code, "tpl": e.tpl, "type": e.kind,
            "hz": e.hz, "vt": e.vt, "src": e.src, "srcName": e.src_name, "ho": e.ho, "vo": e.vo, "rate": e.rate, "ref": e.ref_,
            "n": e.n, "used": e.used, "fb": e.fb, "nfb": e.nfb, "why": Value::Object(why),
            "minRate": if e.min_rate.is_finite() { json!(e.min_rate) } else { Value::Null },
            "maxRate": if e.max_rate.is_finite() { json!(e.max_rate) } else { Value::Null } })
        })
        .collect()
}
