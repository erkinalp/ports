//! `tables/signoff.js` — a person's sign-off of a table of figures, recorded in the file (TakeoffCraft 0.10 BK.62).
//! Host-free: no imports, no DOM, no clock of its own.
//!
//! The record says who signed, when, and what total; it carries a print of every figure that was signed. It HOLDS only
//! while the figures are the ones that were signed: any change to a quantity, a rate or a line makes the print differ,
//! and the host then drops the record. A sign-off is made by a person in the app; nothing here signs for one.
//!
//!   lines = [{ key, name?, qty, unit?, waste?, mat?, lab?, total }]   what was signed, in order
//!   fingerprint(lines, total) → 16 hex characters (two FNV-1a 32-bit hashes of the lines as text; a check, not a seal)
//!   make_signoff({ by, role, at, total, currency, lines, missing }) → { ok, signoff } | { ok: false, error }
//!   clean_signoff(raw) → signoff | null
//!   holds(signoff, lines, total) → bool

use crate::jv;
use cc_m3d::js::{round, slice16};
use serde_json::{Value, json};

pub const FORMAT: &str = "cc-signoff";
pub const VERSION: i64 = 1;

fn plain(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(x)) => jv::num_str(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(x) => jv::to_string(Some(x)),
    }
}

fn tidy(v: Option<&Value>, max: usize) -> String {
    let s = plain(v);
    let replaced: String = s.chars().map(|c| if (c as u32) <= 0x1f || c == '\u{7f}' { ' ' } else { c }).collect();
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
    slice16(out.trim(), max)
}

/// `Number(v.toPrecision(12))` for a finite number, else 0.
fn num(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(x)) => {
            let f = x.as_f64().unwrap_or(f64::NAN);
            if f.is_finite() { if f == 0.0 { 0.0 } else { format!("{f:.11e}").parse::<f64>().unwrap_or(0.0) } } else { 0.0 }
        }
        _ => 0.0,
    }
}

fn fnv(text: &str, seed: u32) -> String {
    let mut h = seed;
    for u in text.encode_utf16() {
        h ^= u32::from(u);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

/// A print of the signed figures: two FNV-1a hashes of the lines as text.
pub fn fingerprint(lines: &[Value], total: f64) -> String {
    let rows: Vec<Value> = lines
        .iter()
        .map(|l| {
            json!([
                plain(l.get("key")),
                num(l.get("qty")),
                plain(l.get("unit")),
                num(l.get("waste")),
                num(l.get("mat")),
                num(l.get("lab")),
                num(l.get("total")),
            ])
        })
        .collect();
    let total_num = num(Some(&Value::from(total)));
    let text = jv::stringify(&json!([rows, total_num]));
    format!("{}{}", fnv(&text, 0x811c_9dc5), fnv(&text, 0x0123_4567))
}

/// `makeSignoff({ by, role, at, total, currency, lines, missing })` → { ok, signoff } | { ok: false, error }.
pub fn make_signoff(input: &Value) -> Value {
    let by = tidy(input.get("by"), 120);
    if by.is_empty() {
        return json!({ "ok": false, "error": "name" });
    }
    let Some(at) = input.get("at").and_then(Value::as_str) else {
        return json!({ "ok": false, "error": "when" });
    };
    let ms = parse_date(at);
    if ms.is_nan() {
        return json!({ "ok": false, "error": "when" });
    }
    let Some(total) = input.get("total").and_then(Value::as_f64).filter(|t| t.is_finite()) else {
        return json!({ "ok": false, "error": "total" });
    };
    let lines: Vec<Value> = input.get("lines").and_then(Value::as_array).cloned().unwrap_or_default();
    let missing_num = input.get("missing").map_or(0.0, |v| {
        let x = jv::to_number(Some(v));
        if x.is_finite() && x != 0.0 { round(x) } else { 0.0 }
    });
    let missing = if missing_num < 0.0 { 0.0 } else { missing_num };
    json!({ "ok": true, "signoff": {
        "format": FORMAT, "version": VERSION, "by": by, "role": tidy(input.get("role"), 80),
        "at": to_iso(ms).unwrap_or_default(), "total": num(Some(&Value::from(total))),
        "currency": tidy(input.get("currency"), 8), "lines": lines.len(),
        "missing": missing as i64, "print": fingerprint(&lines, total),
    } })
}

/// `cleanSignoff(raw)` → signoff | null (an untrusted file: wrong shape = no sign-off).
pub fn clean_signoff(raw: &Value) -> Value {
    let Some(o) = raw.as_object() else { return Value::Null };
    if o.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Value::Null;
    }
    if o.get("version").and_then(Value::as_f64) != Some(VERSION as f64) {
        return Value::Null;
    }
    let Some(print) = o
        .get("print")
        .and_then(Value::as_str)
        .filter(|p| p.len() == 16 && p.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)))
    else {
        return Value::Null;
    };
    let r = make_signoff(&json!({
        "by": o.get("by").cloned().unwrap_or(Value::Null),
        "role": o.get("role").cloned().unwrap_or(Value::Null),
        "at": o.get("at").cloned().unwrap_or(Value::Null),
        "total": o.get("total").cloned().unwrap_or(Value::Null),
        "currency": o.get("currency").cloned().unwrap_or(Value::Null),
        "missing": o.get("missing").cloned().unwrap_or(Value::Null),
    }));
    if r.get("ok") != Some(&Value::Bool(true)) {
        return Value::Null;
    }
    let n = o.get("lines").and_then(Value::as_f64).filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n < 1e7).unwrap_or(0.0);
    let mut out = r.get("signoff").cloned().unwrap_or(Value::Null);
    if let Some(mo) = out.as_object_mut() {
        mo.insert("lines".into(), Value::from(n));
        mo.insert("print".into(), Value::from(print));
    }
    out
}

/// `holds(signoff, lines, total)`: the sign-off still holds for these figures.
pub fn holds(signoff: Option<&Value>, lines: &[Value], total: f64) -> bool {
    signoff.and_then(|s| s.get("print")).and_then(Value::as_str).is_some_and(|p| p == fingerprint(lines, total))
}

const MS_PER_DAY: f64 = 86_400_000.0;

fn floor_div(a: f64, b: f64) -> f64 {
    (a / b).floor()
}

fn days_from_civil(y: f64, m: f64) -> f64 {
    let ym = y + floor_div(m, 12.0);
    let mn = m - floor_div(m, 12.0) * 12.0;
    let y2 = if mn < 2.0 { ym - 1.0 } else { ym };
    let era = floor_div(y2, 400.0);
    let yoe = y2 - era * 400.0;
    let mp = (mn + 10.0) % 12.0;
    let doy = floor_div(153.0 * mp + 2.0, 5.0);
    let doe = yoe * 365.0 + floor_div(yoe, 4.0) - floor_div(yoe, 100.0) + doy;
    era * 146_097.0 + doe - 719_468.0
}

fn civil(t: f64) -> (i64, u32, u32, u32, u32, u32, u32) {
    let days = (t / MS_PER_DAY).floor();
    let ms_day = t - days * MS_PER_DAY;
    let z = days + 719_468.0;
    let era = (z / 146_097.0).floor();
    let doe = z - era * 146_097.0;
    let yoe = ((doe - (doe / 1460.0).floor() + (doe / 36524.0).floor() - (doe / 146_096.0).floor()) / 365.0).floor();
    let y = yoe + era * 400.0;
    let doy = doe - (365.0 * yoe + (yoe / 4.0).floor() - (yoe / 100.0).floor());
    let mp = ((5.0 * doy + 2.0) / 153.0).floor();
    let d = doy - ((153.0 * mp + 2.0) / 5.0).floor() + 1.0;
    let m = if mp < 10.0 { mp + 3.0 } else { mp - 9.0 };
    let y = if m <= 2.0 { y + 1.0 } else { y };
    let secs = (ms_day / 1000.0).floor();
    let msr = ms_day - secs * 1000.0;
    let to_u = |v: f64| -> u32 { v.max(0.0).min(4_000_000_000.0) as u32 };
    let yi = if y.is_finite() && y.abs() < 1.0e9 { y as i64 } else { 0 };
    (yi, to_u(m), to_u(d), to_u((secs / 3600.0).floor()), to_u(((secs % 3600.0) / 60.0).floor()), to_u(secs % 60.0), to_u(msr))
}

/// `new Date(t).toISOString()` (None for an invalid time).
pub fn to_iso(t: f64) -> Option<String> {
    if !t.is_finite() || t.abs() > 8.64e15 {
        return None;
    }
    let (y, mo, d, h, mi, s, ms) = civil(t);
    let year = if (0..=9999).contains(&y) {
        format!("{y:04}")
    } else if y < 0 {
        format!("-{:06}", y.unsigned_abs())
    } else {
        format!("+{y:06}")
    };
    Some(format!("{year}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{ms:03}Z"))
}

/// `new Date(s)` for the ISO forms (`YYYY-MM-DD[T ]HH:MM[:SS[.fff]][Z|±HH:MM]`); a missing offset is taken as UTC
/// (spec gap: the JS uses the local zone for a date-time without an offset).
pub fn parse_date(s: &str) -> f64 {
    let b = s.trim().as_bytes();
    let mut i = 0usize;
    let num = |i: &mut usize, min: usize, max: usize| -> Option<f64> {
        let start = *i;
        let mut v = 0.0f64;
        while *i < b.len() && i.saturating_sub(start) < max {
            match b.get(*i) {
                Some(c) if c.is_ascii_digit() => {
                    v = v * 10.0 + f64::from(c.saturating_sub(b'0'));
                    *i = i.saturating_add(1);
                }
                _ => break,
            }
        }
        if i.saturating_sub(start) < min { None } else { Some(v) }
    };
    let year = match b.first() {
        Some(b'+') | Some(b'-') => {
            let neg = b.first() == Some(&b'-');
            i = 1;
            let Some(y) = num(&mut i, 6, 6) else { return f64::NAN };
            if neg && y == 0.0 {
                return f64::NAN;
            }
            if neg { -y } else { y }
        }
        _ => match num(&mut i, 4, 4) {
            Some(y) => y,
            None => return f64::NAN,
        },
    };
    let mut month = 1.0;
    let mut day = 1.0;
    let mut date_only = true;
    if b.get(i) == Some(&b'-') {
        i = i.saturating_add(1);
        let Some(m) = num(&mut i, 1, 2) else { return f64::NAN };
        month = m;
        if b.get(i) == Some(&b'-') {
            i = i.saturating_add(1);
            let Some(d) = num(&mut i, 1, 2) else { return f64::NAN };
            day = d;
        }
    }
    let (mut h, mut mi, mut sec, mut ms) = (0.0, 0.0, 0.0, 0.0);
    let mut offset_min = 0.0;
    if matches!(b.get(i), Some(b'T' | b't' | b' ')) {
        date_only = false;
        i = i.saturating_add(1);
        let Some(v) = num(&mut i, 2, 2) else { return f64::NAN };
        h = v;
        if b.get(i) != Some(&b':') {
            return f64::NAN;
        }
        i = i.saturating_add(1);
        let Some(v) = num(&mut i, 2, 2) else { return f64::NAN };
        mi = v;
        if b.get(i) == Some(&b':') {
            i = i.saturating_add(1);
            let Some(v) = num(&mut i, 2, 2) else { return f64::NAN };
            sec = v;
            if b.get(i) == Some(&b'.') {
                i = i.saturating_add(1);
                let start = i;
                let mut k = 0usize;
                while let Some(c) = b.get(i).filter(|c| c.is_ascii_digit()) {
                    if k < 3 {
                        ms = ms * 10.0 + f64::from(c.saturating_sub(b'0'));
                        k = k.saturating_add(1);
                    }
                    i = i.saturating_add(1);
                }
                if i == start {
                    return f64::NAN;
                }
                while k < 3 {
                    ms *= 10.0;
                    k = k.saturating_add(1);
                }
            }
        }
        match b.get(i) {
            Some(b'Z' | b'z') => {
                i = i.saturating_add(1);
            }
            Some(&c @ (b'+' | b'-')) => {
                i = i.saturating_add(1);
                let Some(oh) = num(&mut i, 2, 2) else { return f64::NAN };
                if b.get(i) == Some(&b':') {
                    i = i.saturating_add(1);
                }
                let Some(om) = num(&mut i, 2, 2) else { return f64::NAN };
                offset_min = (oh * 60.0 + om) * if c == b'+' { 1.0 } else { -1.0 };
            }
            _ => {}
        }
    }
    if i != b.len() {
        return f64::NAN;
    }
    if !(1.0..=12.0).contains(&month) || !(1.0..=31.0).contains(&day) || h > 24.0 || mi > 59.0 || sec > 59.0 {
        return f64::NAN;
    }
    if h == 24.0 && (mi != 0.0 || sec != 0.0 || ms != 0.0) {
        return f64::NAN;
    }
    let dayn = days_from_civil(year, month - 1.0) + day - 1.0;
    let t = dayn * MS_PER_DAY + h * 3_600_000.0 + mi * 60_000.0 + sec * 1000.0 + ms - offset_min * 60_000.0;
    let _ = date_only;
    if !t.is_finite() || t.abs() > 8.64e15 { f64::NAN } else { t + 0.0 }
}
