//! cam-holder.js — the Manufacture workspace's tool holders (0.15 MW.822), the record half: the holder record
//! `{name, stickout (mm), shankD (mm) | null, segments [{d0, d1, h}]}` and its untrusted reader [`read_holder`].
//! The constants [`HOLDER_SEGMENTS`], [`HOLDER_LIMITS`], [`HOLDERS_KEY`], [`HOLDERS_MAX`], [`HOLDERS_BYTES`] are kept
//! here because the tool reader (`cam-tools.js` `readTool` → `validateTool`) needs the record checks.
//!
//! Slice PAR-001 (PartCraft ws-manufacture 1/6) ports only that record reader: `newHolder`, `holderDiscs`,
//! `toolOutline`, `triTopInDisc`, `partTop`, `stockTop`, `placeOffsets`, `createCheck`, `holderWarnings`,
//! `profileFromMesh`, `flipSegments`, `savedHolders`, `saveHolder` and `namedHolders` remain for a later slice.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;

/// The most segments a holder may have.
pub const HOLDER_SEGMENTS: usize = 8;
/// The holder's size limits (mm): diameter, segment length, stickout.
pub const HOLDER_LIMITS: (f64, f64, f64) = (300.0, 500.0, 500.0);
pub const HOLDERS_KEY: &str = "partcraft.holders";
pub const HOLDERS_MAX: usize = 200;
pub const HOLDERS_BYTES: usize = 500_000;

/// `clean(s, 80)` of cam-holder.js: controls dropped, 80 UTF-16 units at most.
fn clean(v: Option<&Value>) -> String {
    js::slice16(&js::strip_ctrl(&js::str_of(v)), 80)
}

/// `inRange(v, lo, hi, what)`: a finite number inside the range, or the JS range error.
fn in_range(v: Option<&Value>, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => Ok(x),
        _ => Err(t("mfg.tool.err.range", &[("what", F::S(what.to_string()))])),
    }
}

/// `readHolder(j)`: a holder from untrusted data (part files, libraries) — every field range-checked, the segment
/// count capped. → `{name, stickout, shankD, segments: [{d0, d1, h}]}`.
pub fn read_holder(j: Option<&Value>) -> Result<Value, String> {
    let seg_err = || t("mfg.holder.err.segments", &[("max", F::N(HOLDER_SEGMENTS as f64))]);
    let Some(obj) = j.filter(|v| jv::is_obj_like(Some(v))) else { return Err(seg_err()) };
    let Some(segs) = obj.get("segments").and_then(Value::as_array) else { return Err(seg_err()) };
    if segs.is_empty() || segs.len() > HOLDER_SEGMENTS {
        return Err(seg_err());
    }
    let d = t("mfg.holder.diameter", &[]);
    let mut segments = Vec::with_capacity(segs.len());
    for s in segs {
        // `!s || typeof s !== 'object'`: null and primitives are the segment error; arrays fall through to the range
        if s.is_null() || !(s.is_object() || s.is_array()) {
            return Err(seg_err());
        }
        let d0 = in_range(s.get("d0"), 0.0, HOLDER_LIMITS.0, &d)?;
        let d1 = in_range(s.get("d1"), 0.0, HOLDER_LIMITS.0, &d)?;
        let h = in_range(s.get("h"), 0.001, HOLDER_LIMITS.1, &t("mfg.holder.length", &[]))?;
        if !(d0.max(d1) >= 0.1) {
            return Err(t("mfg.tool.err.range", &[("what", F::S(d))]));
        }
        segments.push(jv::obj(vec![("d0", jv::num(d0)), ("d1", jv::num(d1)), ("h", jv::num(h))]));
    }
    let stickout = in_range(j.and_then(|o| o.get("stickout")), 0.1, HOLDER_LIMITS.2, &t("mfg.holder.stickout", &[]))?;
    let shank_d = match j.and_then(|o| o.get("shankD")) {
        None | Some(Value::Null) => Value::Null,
        Some(v) => jv::num(in_range(Some(v), 0.05, HOLDER_LIMITS.0, &t("mfg.holder.shank", &[]))?),
    };
    Ok(jv::obj(vec![
        ("name", clean(j.and_then(|o| o.get("name"))).into()),
        ("stickout", jv::num(stickout)),
        ("shankD", shank_d),
        ("segments", Value::Array(segments)),
    ]))
}
