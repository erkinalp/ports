//! `tables/signoff.js` — a person's sign-off of a table of figures, recorded in the file (0.10 BK.62). Host-free, no DOM,
//! no clock of its own. Canonical in lib/tables/.
//!
//! The record says who signed, when, and what total; it carries a print of every figure that was signed. It HOLDS only
//! while the figures are the ones that were signed: any change to a quantity, a rate or a line makes the print differ, and
//! the host then drops the record (the estimate is no longer signed off). A sign-off is made by a person in the app;
//! nothing in this file, and no assistant tool, signs for one.
//!
//!   lines = [{ key, name?, qty, unit?, waste?, mat?, lab?, total }]   what was signed, in order (numbers; missing = 0)
//!   fingerprint(lines, total) → 16 hex characters (two FNV-1a 32-bit hashes of the lines as text; a check, not a seal)
//!   make_signoff({ by, role, at, total, currency, lines, missing }) → { ok, signoff } | { ok:false, error: 'name'|'when'|'total' }
//!       signoff = { format: 'cc-signoff', version: 1, by, role, at (ISO time), total, currency, lines: n, missing: n, print }
//!   clean_signoff(raw) → signoff | null   (an untrusted file: wrong shape = no sign-off)
//!   holds(signoff, lines, total) → bool
//!
//! Time: the ISO forms dated with Z or an offset and the date-only form are read as JS Date.parse does; a date-time
//! without a zone is read as host-local through cc-clock's UTC offset (as JS does).

use crate::js::{num_to_string, round, slice16, to_js_string};
use crate::json::stringify;
use serde_json::{Value, json};

pub const FORMAT: &str = "cc-signoff";
pub const VERSION: f64 = 1.0;

fn tidys(s: &str, max: usize) -> String {
    let rep: String = s.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    let collapsed = rep.split_whitespace().collect::<Vec<_>>().join(" ");
    slice16(collapsed.trim(), max)
}

fn tidy(v: Option<&Value>, max: usize) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => tidys(&to_js_string(x), max),
    }
}

fn round_sig12(v: f64) -> f64 {
    if !v.is_finite() || v == 0.0 {
        return v;
    }
    format!("{v:.11e}").parse::<f64>().unwrap_or(v)
}

fn num(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n
            .as_f64()
            .filter(|x| x.is_finite())
            .map(|x| {
                let r = round_sig12(x);
                if r == 0.0 { 0.0 } else { r }
            })
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

fn fnv(text: &str, seed: u32) -> String {
    let mut h = seed;
    for c in text.encode_utf16() {
        h ^= c as u32;
        h = h.wrapping_mul(0x01000193);
    }
    format!("{h:08x}")
}

fn js_number(v: f64) -> Value {
    Value::from(v)
}

/// `fingerprint(lines, total)` → 16 hex characters.
pub fn fingerprint(lines: &Value, total: &Value) -> String {
    let list: Vec<Value> = lines
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|l| {
            let key = match l.get("key") {
                None | Some(Value::Null) => String::new(),
                Some(x) => to_js_string(x),
            };
            let unit = match l.get("unit") {
                None | Some(Value::Null) => String::new(),
                Some(x) => to_js_string(x),
            };
            json!([
                Value::from(key),
                js_number(num(l.get("qty"))),
                Value::from(unit),
                js_number(num(l.get("waste"))),
                js_number(num(l.get("mat"))),
                js_number(num(l.get("lab"))),
                js_number(num(l.get("total"))),
            ])
        })
        .collect();
    let text = stringify(&json!([list, js_number(num(Some(total)))]));
    format!("{}{}", fnv(&text, 0x811c9dc5), fnv(&text, 0x01234567))
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn digits(s: &str, i: &mut usize, n: usize) -> Option<i64> {
    let b = s.as_bytes();
    if *i + n > b.len() {
        return None;
    }
    let mut v = 0i64;
    for k in 0..n {
        let c = b[*i + k];
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as i64;
    }
    *i += n;
    Some(v)
}

/// JS `Date.parse` for the ISO forms: returns ms since the epoch.
pub fn parse_date(at: &str) -> Option<f64> {
    let s = at.trim();
    let mut i = 0usize;
    let y = digits(s, &mut i, 4)?;
    let b = s.as_bytes();
    if i >= b.len() || b[i] != b'-' {
        return None;
    }
    i += 1;
    let mo = digits(s, &mut i, 2)?;
    if i >= b.len() || b[i] != b'-' {
        return None;
    }
    i += 1;
    let d = digits(s, &mut i, 2)?;
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) {
        return None;
    }
    let mut hh = 0i64;
    let mut mm = 0i64;
    let mut ss = 0i64;
    let mut ms = 0i64;
    let mut local = true;
    let mut offset_min = 0i64;
    if i < b.len() && (b[i] == b'T' || b[i] == b' ') {
        i += 1;
        hh = digits(s, &mut i, 2)?;
        if i >= b.len() || b[i] != b':' {
            return None;
        }
        i += 1;
        mm = digits(s, &mut i, 2)?;
        if i < b.len() && b[i] == b':' {
            i += 1;
            ss = digits(s, &mut i, 2)?;
            if i < b.len() && b[i] == b'.' {
                i += 1;
                let start = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                let frac = &s[start..i];
                let mut frac_s = frac.chars().take(3).collect::<String>();
                while frac_s.len() < 3 {
                    frac_s.push('0');
                }
                ms = frac_s.parse::<i64>().ok()?;
            }
        }
        if !(0..=23).contains(&hh) || !(0..=59).contains(&mm) || !(0..=60).contains(&ss) {
            return None;
        }
        // zone
        if i < b.len() {
            if b[i] == b'Z' || b[i] == b'z' {
                local = false;
                i += 1;
            } else if b[i] == b'+' || b[i] == b'-' {
                let sign = if b[i] == b'-' { -1i64 } else { 1i64 };
                i += 1;
                let oh = digits(s, &mut i, 2)?;
                if i < b.len() && b[i] == b':' {
                    i += 1;
                }
                let om = digits(s, &mut i, 2)?;
                if oh > 23 || om > 59 {
                    return None;
                }
                offset_min = sign * (oh * 60 + om);
                local = false;
            } else {
                return None;
            }
        }
        if i != b.len() {
            return None;
        }
    } else if i < b.len() {
        return None;
    } else {
        // date-only: UTC midnight in JS Date.parse for YYYY-MM-DD
        local = false;
    }
    let days = days_from_civil(y, mo, d);
    let local_ms = (days * 86400 + hh * 3600 + mm * 60 + ss) as f64 * 1000.0 + ms as f64;
    if local {
        // JS reads a zone-less date-time as host-local
        let off = cc_clock::utc_offset_min(local_ms);
        Some(local_ms - (off as f64) * 60000.0)
    } else {
        Some(local_ms - (offset_min as f64) * 60000.0)
    }
}

fn pad2(n: i64) -> String {
    format!("{n:02}")
}

/// JS `new Date(ms).toISOString()`.
pub fn to_iso_string(ms: f64) -> String {
    let total = ms.floor() as i64;
    let millis = total.rem_euclid(1000);
    let secs = total.div_euclid(1000);
    let (y, mo, d) = civil_from_days(secs.div_euclid(86400));
    let sod = secs.rem_euclid(86400);
    let h = sod / 3600;
    let mi = (sod % 3600) / 60;
    let se = sod % 60;
    format!("{}-{}-{}T{}:{}:{}.{:03}Z", format_year(y), pad2(mo), pad2(d), pad2(h), pad2(mi), pad2(se), millis)
}

fn format_year(y: i64) -> String {
    if y < 0 {
        format!("-{:04}", -y)
    } else if y <= 9999 {
        format!("{y:04}")
    } else {
        format!("+{y}")
    }
}

fn num_of_missing(missing: &Value) -> f64 {
    match missing {
        Value::Number(n) => n.as_f64().filter(|x| x.is_finite()).unwrap_or(f64::NAN),
        Value::String(s) => s.trim().parse::<f64>().unwrap_or(f64::NAN),
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}

/// `makeSignoff({ by, role, at, total, currency, lines, missing })`.
pub fn make_signoff(args: &Value) -> Value {
    let by = args.get("by").cloned().unwrap_or(Value::Null);
    let name = tidy(Some(&by), 120);
    if name.is_empty() {
        return json!({ "ok": false, "error": "name" });
    }
    let at_v = args.get("at");
    let at_str = at_v.and_then(Value::as_str);
    let parsed = matches!(at_v, Some(Value::String(_))) && at_str.and_then(parse_date).is_some();
    if !parsed {
        return json!({ "ok": false, "error": "when" });
    }
    let ms = at_str.and_then(parse_date).unwrap_or(0.0);
    let total_v = args.get("total");
    let total_ok = matches!(total_v, Some(Value::Number(_))) && total_v.and_then(Value::as_f64).is_some_and(|x| x.is_finite());
    if !total_ok {
        return json!({ "ok": false, "error": "total" });
    }
    let total = total_v.and_then(Value::as_f64).unwrap_or(0.0);
    let total_num = round_sig12(total);
    let total_num = if total_num == 0.0 { 0.0 } else { total_num };
    let role = args.get("role").cloned().unwrap_or(Value::Null);
    let currency = args.get("currency").cloned().unwrap_or(Value::Null);
    let lines_arr = args.get("lines").and_then(Value::as_array).cloned().unwrap_or_default();
    let lines_v = args.get("lines").cloned().unwrap_or(Value::Null);
    let missing_n = num_of_missing(args.get("missing").unwrap_or(&Value::Null));
    let missing = if missing_n.is_finite() && missing_n != 0.0 { round(missing_n).max(0.0) } else { 0.0 };
    json!({
        "ok": true,
        "signoff": {
            "format": FORMAT,
            "version": VERSION,
            "by": name,
            "role": tidy(Some(&role), 80),
            "at": to_iso_string(ms),
            "total": total_num,
            "currency": tidy(Some(&currency), 8),
            "lines": lines_arr.len(),
            "missing": missing,
            "print": fingerprint(&lines_v, &Value::from(total)),
        },
    })
}

fn is_hex16(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `cleanSignoff(raw)` → signoff | null.
pub fn clean_signoff(raw: &Value) -> Value {
    if !raw.is_object() || raw.is_array() {
        return Value::Null;
    }
    if raw.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Value::Null;
    }
    if raw.get("version").and_then(Value::as_f64) != Some(VERSION) {
        return Value::Null;
    }
    let print = raw.get("print").and_then(Value::as_str).unwrap_or("");
    if !is_hex16(print) {
        return Value::Null;
    }
    let args = json!({
        "by": raw.get("by").cloned().unwrap_or(Value::Null),
        "role": raw.get("role").cloned().unwrap_or(Value::Null),
        "at": raw.get("at").cloned().unwrap_or(Value::Null),
        "total": raw.get("total").cloned().unwrap_or(Value::Null),
        "currency": raw.get("currency").cloned().unwrap_or(Value::Null),
        "missing": raw.get("missing").cloned().unwrap_or(Value::Null),
    });
    let r = make_signoff(&args);
    if r.get("ok") != Some(&Value::Bool(true)) {
        return Value::Null;
    }
    let Some(sg) = r.get("signoff") else { return Value::Null };
    let n = match raw.get("lines") {
        Some(Value::Number(num)) => match num.as_f64() {
            Some(x) if x.fract() == 0.0 && x >= 0.0 && x < 1e7 => x,
            _ => 0.0,
        },
        _ => 0.0,
    };
    let mut m = sg.as_object().cloned().unwrap_or_default();
    m.insert("lines".into(), Value::from(n));
    m.insert("print".into(), Value::from(print));
    Value::Object(m)
}

/// `holds(signoff, lines, total)`.
pub fn holds(signoff: &Value, lines: &Value, total: &Value) -> bool {
    if !signoff.is_object() {
        return false;
    }
    signoff.get("print").and_then(Value::as_str).is_some_and(|p| p == fingerprint(lines, total))
}

#[allow(dead_code)]
fn _num_str(x: f64) -> String {
    num_to_string(x)
}
