//! `voice.js` — voice notes and decisions pinned on the plan (MarkupCraft 0.8 EG.66). No DOM.
//!
//! Both ride on a `note` markup, so they appear in the list, on the sheet, in the thread and in other programs as a
//! sticky note:
//!   markup.voice    = { mime, dur (seconds), data (base64 of the recording), by, at (ISO) }   — recording only
//!   markup.decision = { text, by, at (ISO), state: 'Decided' | 'Superseded', supersededBy: '' | markup id }
//!
//! Recording only: nothing here turns speech into text (rule 35, EG.53). The words next to a voice note are typed by
//! the person; `transcript` is always null in a tool result. An assistant can list a voice note (length, who, when, the
//! caption) but cannot hear it.

use crate::imagestamp::b64_encode;
use crate::js::{len16, round as js_round, to_number, truthy};
use crate::model::{Markup, Store, StoreError};
use crate::tasks::{iso_or, line};
use serde_json::{Map, Value, json};

pub const VOICE_MAX_SECONDS: f64 = 120.0;
pub const VOICE_MAX_CHARS: usize = 700_000;
pub const VOICE_MIMES: [&str; 4] = ["audio/webm", "audio/ogg", "audio/mp4", "audio/wav"];
pub const VOICE_BITS_PER_SECOND: f64 = 24_000.0;
pub const DECISION_STATES: [&str; 2] = ["Decided", "Superseded"];

pub fn base_mime(m: &str) -> String {
    let b = m.split(';').next().unwrap_or("").trim().to_lowercase();
    if VOICE_MIMES.contains(&b.as_str()) { b } else { String::new() }
}

fn base64_only(data: &str) -> bool {
    let mut core = data;
    let mut pad = 0usize;
    while pad < 2 && core.ends_with('=') {
        core = &core[..core.len() - 1];
        pad += 1;
    }
    !core.is_empty() && core.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/')
}

/// A voice note as stored, from anything (a file, another reviewer): bounded, base64 only. Null when it is not one.
pub fn clean_voice(v: &Value, now: &str) -> Value {
    let Some(o) = v.as_object() else { return Value::Null };
    let mime = base_mime(o.get("mime").and_then(Value::as_str).unwrap_or(""));
    let data = o.get("data").and_then(Value::as_str).unwrap_or("");
    let dur = o.get("dur").map_or(f64::NAN, to_number);
    if mime.is_empty() || data.is_empty() || len16(data) > VOICE_MAX_CHARS || !base64_only(data) {
        return Value::Null;
    }
    if !dur.is_finite() || dur <= 0.0 {
        return Value::Null;
    }
    let mut m = Map::new();
    m.insert("mime".into(), Value::from(mime));
    m.insert("dur".into(), Value::from(js_round(dur.min(VOICE_MAX_SECONDS) * 10.0) / 10.0));
    m.insert("data".into(), Value::from(data));
    m.insert("by".into(), Value::from(line(o.get("by"), 120)));
    m.insert("at".into(), Value::from(iso_or(o.get("at"), now)));
    Value::Object(m)
}

fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// A decision as stored, from anything: its words required; the rest defaulted.
pub fn clean_decision(d: &Value, now: &str) -> Value {
    let Some(o) = d.as_object() else { return Value::Null };
    let text = line(o.get("text"), 1000);
    if text.is_empty() {
        return Value::Null;
    }
    let sup = o.get("supersededBy").and_then(Value::as_str).unwrap_or("");
    let mut m = Map::new();
    m.insert("text".into(), Value::from(text));
    m.insert("by".into(), Value::from(line(o.get("by"), 120)));
    m.insert("at".into(), Value::from(iso_or(o.get("at"), now)));
    m.insert(
        "state".into(),
        Value::from(match o.get("state").and_then(Value::as_str) {
            Some(s) if DECISION_STATES.contains(&s) => s,
            _ => "Decided",
        }),
    );
    m.insert("supersededBy".into(), Value::from(if id_ok(sup) { sup } else { "" }));
    Value::Object(m)
}

/// Approximate seconds of audio that fit: a guard before recording starts (bytes per second at the chosen bit rate).
pub fn recording_budget() -> f64 {
    let fit = (VOICE_MAX_CHARS as f64 * 0.75 / (VOICE_BITS_PER_SECOND / 8.0)).floor();
    fit.min(VOICE_MAX_SECONDS)
}

/// A recording's bytes → the stored voice (base64), or a sentence when it is too long.
pub fn voice_from_bytes(bytes: &[u8], mime: &str, dur: f64, by: &str, now: &str) -> Result<Value, String> {
    let v = clean_voice(&json!({ "mime": mime, "dur": dur, "data": b64_encode(bytes), "by": by, "at": now }), now);
    if v.is_null() {
        return Err(format!(
            "That recording is too long or not in a format the file can keep ({} seconds at most).",
            VOICE_MAX_SECONDS as i64
        ));
    }
    Ok(v)
}

/// The markups that are voice notes or decisions, newest first.
pub fn pinned(markups: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = markups
        .iter()
        .filter(|m| m.get("voice").is_some_and(|x| truthy(Some(x))) || m.get("decision").is_some_and(|x| truthy(Some(x))))
        .cloned()
        .collect();
    out.sort_by(|a, b| {
        let ma = a.get("modified").and_then(Value::as_str).unwrap_or("");
        let mb = b.get("modified").and_then(Value::as_str).unwrap_or("");
        mb.cmp(ma)
    });
    out
}

/// One for a tool or an export: never the audio itself, and no transcript.
pub fn pin_row(m: &Value, sheet_title: Option<&dyn Fn(&str) -> String>) -> Value {
    let s = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let nz = |k: &str| m.get(k).filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::Null);
    let sheet = sheet_title.map_or_else(|| s("sheet"), |f| f(&s("sheet")));
    let is_dec = m.get("decision").is_some_and(|x| truthy(Some(x)));
    let mut o = Map::new();
    o.insert("id".into(), Value::from(s("id")));
    o.insert("sheet".into(), Value::from(sheet));
    o.insert("kind".into(), Value::from(if is_dec { "decision" } else { "voice" }));
    o.insert("caption".into(), nz("text"));
    o.insert("comment".into(), nz("comment"));
    o.insert("author".into(), nz("author"));
    if let Some(d) = m.get("decision").filter(|x| truthy(Some(x))).and_then(Value::as_object) {
        let dz = |k: &str| d.get(k).filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::Null);
        o.insert(
            "decision".into(),
            json!({ "text": d.get("text").cloned().unwrap_or(Value::Null), "by": dz("by"), "at": d.get("at").cloned().unwrap_or(Value::Null),
                "state": d.get("state").cloned().unwrap_or(Value::Null), "supersededBy": dz("supersededBy") }),
        );
    }
    if let Some(v) = m.get("voice").filter(|x| truthy(Some(x))).and_then(Value::as_object) {
        let vz = |k: &str| v.get(k).filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::Null);
        o.insert(
            "voice".into(),
            json!({ "seconds": v.get("dur").cloned().unwrap_or(Value::Null), "by": vz("by"), "at": v.get("at").cloned().unwrap_or(Value::Null), "transcript": null }),
        );
    }
    o.insert("created".into(), nz("created"));
    Value::Object(o)
}

/// Pin a decision on a sheet as a note, optionally replacing an earlier one (which becomes Superseded). One undo step.
/// `fields`: { sheet, at: [x, y], text, by, supersedes, style } → the new markup (as JSON).
pub fn add_decision(store: &mut Store, fields: &Value, now: &str) -> Result<Value, StoreError> {
    let f = fields.as_object().cloned().unwrap_or_default();
    let text = f.get("text").and_then(Value::as_str).unwrap_or("");
    let by = f.get("by").and_then(Value::as_str).unwrap_or("");
    let d = clean_decision(&json!({ "text": text, "by": by, "state": "Decided" }), now);
    if d.is_null() {
        return Err(StoreError::Type("A decision needs its words.".to_string()));
    }
    let supersedes = f.get("supersedes").and_then(Value::as_str).unwrap_or("").to_string();
    if !supersedes.is_empty() {
        let ok = store.get(&supersedes).and_then(|m| m.extra.get("decision")).is_some_and(|x| truthy(Some(x)));
        if !ok {
            return Err(StoreError::Type(format!("There is no decision {supersedes} to replace (decisions_list shows them).")));
        }
    }
    let mut made: Option<Markup> = None;
    let d2 = d.clone();
    store.change("Decision: add", |tx| -> Result<(), StoreError> {
        let mut fm = Map::new();
        if let Some(sheet_v) = f.get("sheet") {
            fm.insert("sheet".into(), sheet_v.clone());
        }
        fm.insert("type".into(), Value::from("note"));
        if let Some(at) = f.get("at") {
            fm.insert("pts".into(), json!([at]));
        }
        fm.insert("text".into(), d2.get("text").cloned().unwrap_or(Value::Null));
        fm.insert("subject".into(), Value::from("Decision"));
        fm.insert("author".into(), Value::from(by));
        let mut style = Map::new();
        style.insert("color".into(), Value::from("#1e8c3a"));
        if let Some(st) = f.get("style").and_then(Value::as_object) {
            for (k, v) in st {
                style.insert(k.clone(), v.clone());
            }
        }
        fm.insert("style".into(), Value::Object(style));
        let m = tx.add_fields(&fm)?;
        let mut patch = Map::new();
        patch.insert("decision".into(), d2.clone());
        let m = tx.update(&m.id, &patch, true).unwrap_or(m);
        made = Some(m);
        if !supersedes.is_empty() {
            let old_d = tx.get(&supersedes).and_then(|m| m.extra.get("decision")).cloned().unwrap_or(Value::Null);
            let mut merged = old_d.as_object().cloned().unwrap_or_default();
            merged.insert("state".into(), Value::from("Superseded"));
            merged.insert("supersededBy".into(), Value::from(made.as_ref().map(|m| m.id.clone()).unwrap_or_default()));
            let mut p2 = Map::new();
            p2.insert("decision".into(), Value::Object(merged));
            let _ = tx.update(&supersedes, &p2, true);
        }
        Ok(())
    })?;
    Ok(made.map_or(Value::Null, |m| crate::json::markup_value(&m)))
}
