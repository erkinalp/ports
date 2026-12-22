//! mate-read.js — the two things a part file may say about itself for assemblies (0.12 ORS4.16): `MATE_INTO`,
//! `MATE_JOINTS`, `readMate(raw, readPlane, ids)` and `readStdPart(raw)` (through `fastener_check::clean_check`).

use crate::fastener_check;
use crate::jv;
use crate::re;
use crate::readers::Ctx;
use serde_json::Value;

pub const MATE_INTO: [&str; 2] = ["hole", "shaft"];
pub const MATE_JOINTS: [&str; 3] = ["rigid", "revolute", "cylindrical"];

fn num(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= lo && *x <= hi)
}

fn vec3(v: Option<&Value>) -> bool {
    v.and_then(Value::as_array).is_some_and(|a| a.len() == 3 && a.iter().all(|x| num(Some(x), -1e9, 1e9).is_some()))
}

fn fid_ok(s: &str) -> bool {
    s.len() >= 2 && s.len() <= 17 && s.as_bytes()[0] == b'f' && s.as_bytes()[1..].iter().all(u8::is_ascii_digit)
}

/// `readMate(raw, readPlane, ids)`: a clean mate rule, or null (left out; the part still opens).
pub fn read_mate(raw: Option<&Value>, c: &Ctx) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let into = raw.get("into").and_then(Value::as_str).filter(|s| MATE_INTO.contains(s))?;
    let joint = raw.get("joint").and_then(Value::as_str).filter(|s| MATE_JOINTS.contains(s))?;
    let dmin = num(raw.get("dmin"), 1e-3, 1e6)?;
    let dmax = num(raw.get("dmax"), 1e-3, 1e6)?;
    let _ = (dmin, dmax);
    if dmax < dmin {
        return None;
    }
    let face = crate::readers::read_plane(raw.get("face"), c, false).ok()?;
    let angle = match num(raw.get("angle"), -3600.0, 3600.0) {
        Some(_) => raw.get("angle").cloned().unwrap_or(Value::Null),
        None => jv::num(0.0),
    };
    let offset = match num(raw.get("offset"), -1e6, 1e6) {
        Some(_) => raw.get("offset").cloned().unwrap_or(Value::Null),
        None => jv::num(0.0),
    };
    let mut out = jv::obj(vec![
        ("into", into.into()),
        ("face", face),
        ("dmin", raw.get("dmin").cloned().unwrap_or(Value::Null)),
        ("dmax", raw.get("dmax").cloned().unwrap_or(Value::Null)),
        ("joint", joint.into()),
        ("angle", angle),
        ("offset", offset),
    ]);
    let axis_ok = raw.get("axis").filter(|a| a.is_object()).and_then(|a| a.get("feature")).and_then(Value::as_str).filter(|s| fid_ok(s));
    if let Some(feat) = axis_ok {
        let mut ax = jv::obj(vec![("feature", feat.into())]);
        let idx_v = raw.get("axis").and_then(|a| a.get("index"));
        let idx_ok = idx_v.and_then(Value::as_f64).is_some_and(|x| x.is_finite() && x.fract() == 0.0 && x >= 0.0 && x < 10000.0);
        if idx_ok {
            jv::set(&mut ax, "index", idx_v.cloned().unwrap_or(Value::Null));
        }
        jv::set(&mut out, "axis", ax);
    } else if vec3(raw.get("at")) {
        jv::set(&mut out, "at", Value::Array(jv::arr(raw.get("at")).to_vec()));
    }
    if num(raw.get("thread"), 1e-3, 1e5).is_some() {
        jv::set(&mut out, "thread", raw.get("thread").cloned().unwrap_or(Value::Null));
    }
    let _ = re::feature_id;
    Some(out)
}

/// `readStdPart(raw)`: `{ family, size, length?, thread?, clearance?, check? }`, or null.
pub fn read_std_part(raw: Option<&Value>) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let family = raw.get("family").and_then(Value::as_str).filter(|s| {
        let b = s.as_bytes();
        (1..=30).contains(&b.len()) && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
    })?;
    let size = raw.get("size").and_then(Value::as_str).filter(|s| js_len16(s) <= 30)?;
    let mut out = jv::obj(vec![("family", family.into()), ("size", size.into())]);
    if num(raw.get("length"), 1e-3, 1e5).is_some() {
        jv::set(&mut out, "length", raw.get("length").cloned().unwrap_or(Value::Null));
    }
    if raw.get("thread").and_then(Value::as_str) == Some("modelled") && num(raw.get("clearance"), 0.0, 5.0).is_some() {
        jv::set(&mut out, "thread", "modelled".into());
        jv::set(&mut out, "clearance", raw.get("clearance").cloned().unwrap_or(Value::Null));
    }
    let ck = fastener_check::clean_check(raw.get("check"));
    if !ck.is_null() {
        jv::set(&mut out, "check", ck);
    }
    Some(out)
}

fn js_len16(s: &str) -> usize {
    crate::js::len16(s)
}
