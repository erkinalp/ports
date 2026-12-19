//! `model.js`'s estimate sign-off and hand-over helpers (0.10 BK.62; MW.446), over `tables/signoff.js` (now
//! `signoff.rs`): the lines a sign-off covers, the rows with no rate, who signed and whether the figures still hold,
//! and the sealed hand-over record.
//!
//!   estimate_lines(est)              one line per estimate row, in order
//!   missing_rates(est)               rows with no rate (kind, itemId, compId/cond, name, unit, qty)
//!   sign_off(state, by, role, at)    a person signs the base estimate → { ok, signoff } | { ok: false, error }
//!   signoff_holds(state)             the signed figures are still the estimate's figures
//!   review_counts(state)             { marks, seen, noRate, pages, emptyPages }
//!   mark_sig(mark)                   the FNV-1a print of one mark's figures
//!   handover_json(state, at)         { ok, json } (the project plus the handover member) | { ok: false, error }
//!   clean_handover(raw)              a handover from an untrusted file, or None

use serde_json::{Map, Value, json};

use crate::model::{base_estimate, project_json};
use crate::signoff::{clean_signoff, holds, make_signoff};

pub const HANDOVER_FORMAT: &str = "cc-handover";

fn s(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(x) => crate::jv::to_string(Some(x)),
    }
}

/// The rows with no rate, as the assistant tools and the sign-off dialog list them.
pub fn missing_rates(est: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for r in est.get("rows").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
        if !crate::jv::truthy(r.get("noRate")) {
            continue;
        }
        let mut o = Map::new();
        o.insert("kind".into(), r.get("kind").cloned().unwrap_or(Value::Null));
        o.insert("itemId".into(), r.get("itemId").cloned().unwrap_or(Value::Null));
        for k in ["compId", "cond"] {
            if let Some(v) = r.get(k).filter(|v| crate::jv::truthy(Some(v))) {
                o.insert(k.into(), v.clone());
            }
        }
        o.insert("name".into(), r.get("name").cloned().unwrap_or(Value::Null));
        o.insert("unit".into(), r.get("unit").cloned().unwrap_or(Value::Null));
        o.insert("qty".into(), r.get("qty").cloned().unwrap_or(Value::Null));
        out.push(Value::Object(o));
    }
    out
}

/// The figures of an estimate that a sign-off covers: one line per row, in order.
pub fn estimate_lines(est: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for r in est.get("rows").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
        let key = format!(
            "{}:{}:{}",
            s(r.get("kind")),
            r.get("itemId").or_else(|| r.get("pkg")).map(|v| s(Some(v))).unwrap_or_default(),
            r.get("compId").or_else(|| r.get("cond")).map(|v| s(Some(v))).unwrap_or_default()
        );
        let num = |k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let err = crate::jv::truthy(r.get("error"));
        out.push(json!({
            "key": key,
            "name": r.get("name").cloned().unwrap_or(Value::Null),
            "qty": if err { 0.0 } else { num("qty") },
            "unit": r.get("unit").cloned().unwrap_or(Value::Null),
            "waste": num("waste"),
            "mat": num("mat"),
            "lab": num("lab"),
            "total": if err { 0.0 } else { num("total") },
        }));
    }
    out
}

/// `currencySymbol()` — the app's current currency mark (the takeoff's export uses the default `$` here).
pub fn currency_symbol() -> String {
    "$".into()
}

/// `signOff({ by, role, at })` on the base estimate. A person signs; nothing here signs for one.
pub fn sign_off(state: &Value, by: &str, role: &str, at: &str) -> Value {
    if crate::jv::truthy(state.get("handover")) {
        return json!({ "ok": false, "error": "readonly" });
    }
    if crate::jv::arr(state.get("items")).is_none_or(Vec::is_empty) {
        return json!({ "ok": false, "error": "empty" });
    }
    let est = base_estimate(state).to_json();
    let total = est.get("total").and_then(Value::as_f64).unwrap_or(0.0);
    let lines = estimate_lines(&est);
    let missing = missing_rates(&est).len() as f64;
    make_signoff(&json!({
        "by": by, "role": role, "at": at, "total": total,
        "currency": currency_symbol(), "lines": lines, "missing": missing,
    }))
}

/// Is the estimate still the one that was signed?
pub fn signoff_holds(state: &Value) -> bool {
    let Some(so) = state.get("signoff") else { return false };
    let est = base_estimate(state).to_json();
    let total = est.get("total").and_then(Value::as_f64).unwrap_or(0.0);
    holds(Some(so), &estimate_lines(&est), total)
}

/// `markSig(m)`: a print of one mark's figures (FNV-1a 32-bit as 8 hex digits).
pub fn mark_sig(m: &Value) -> String {
    let arr = json!([
        m.get("item").cloned().unwrap_or(Value::Null),
        m.get("kind").cloned().unwrap_or(Value::Null),
        m.get("pts").cloned().unwrap_or(Value::Null),
        m.get("holes").cloned().unwrap_or_else(|| json!([])),
        m.get("deducts").cloned().unwrap_or_else(|| json!([])),
        m.get("opens").cloned().unwrap_or_else(|| json!([])),
        m.get("pitch").cloned().unwrap_or(Value::Null),
        m.get("slopes").cloned().unwrap_or(Value::Null),
    ]);
    let text = crate::jv::stringify(&arr);
    let mut h: u32 = 0x811c_9dc5;
    for u in text.encode_utf16() {
        h ^= u32::from(u);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

/// `reviewCounts(state)`: marks, seen marks, rows with no rate, pages and empty pages.
pub fn review_counts(state: &Value) -> Value {
    let marks = crate::jv::arr(state.get("marks")).map(Vec::as_slice).unwrap_or(&[]);
    let seen = state.get("reviewed").and_then(Value::as_object);
    let seen_n = marks
        .iter()
        .filter(|m| {
            let id = s(m.get("id"));
            seen.and_then(|o| o.get(&id)).is_some_and(|v| s(Some(v)) == mark_sig(m))
        })
        .count();
    let est = base_estimate(state).to_json();
    let no_rate = missing_rates(&est).len();
    let with_marks: Vec<String> = marks.iter().map(|m| s(m.get("sheet"))).collect();
    let mut pages = 0usize;
    let mut empty = 0usize;
    for f in crate::jv::arr(state.get("files")).map(Vec::as_slice).unwrap_or(&[]) {
        let hash = s(f.get("hash"));
        let n = f.get("pages").and_then(Value::as_f64).unwrap_or(0.0) as usize;
        for i in 0..n {
            pages += 1;
            if !with_marks.iter().any(|k| *k == format!("{hash}:{i}")) {
                empty += 1;
            }
        }
    }
    json!({ "marks": marks.len(), "seen": seen_n, "noRate": no_rate, "pages": pages, "emptyPages": empty })
}

/// `handoverJSON({ at })`: the project as it stands plus the sealed handover member. This takeoff stays editable.
pub fn handover_json(state: &Value, at: &str) -> Value {
    if crate::jv::truthy(state.get("handover")) {
        return json!({ "ok": false, "error": "already" });
    }
    if !signoff_holds(state) {
        return json!({ "ok": false, "error": "signoff" });
    }
    let so = state.get("signoff").cloned().unwrap_or(Value::Null);
    let mut json = project_json(state, at);
    let mut h = Map::new();
    h.insert("format".into(), json!(HANDOVER_FORMAT));
    h.insert("version".into(), json!(1));
    h.insert("by".into(), so.get("by").cloned().unwrap_or(Value::Null));
    if let Some(role) = so.get("role").filter(|v| crate::jv::truthy(Some(v))) {
        h.insert("role".into(), role.clone());
    }
    h.insert("at".into(), json!(at));
    h.insert("signoff".into(), so.clone());
    h.insert("review".into(), review_counts(state));
    h.insert("seal".into(), so.get("print").cloned().unwrap_or(Value::Null));
    if let Some(o) = json.as_object_mut() {
        o.insert("handover".into(), Value::Object(h));
    }
    json!({ "ok": true, "json": json })
}

/// `cleanHandover(raw)`: a handover from an untrusted file, or None.
pub fn clean_handover(raw: &Value) -> Option<Value> {
    let o = raw.as_object()?;
    if o.get("format").and_then(Value::as_str) != Some(HANDOVER_FORMAT) || o.get("version").and_then(Value::as_f64) != Some(1.0) {
        return None;
    }
    let so = clean_signoff(o.get("signoff")?);
    if so.is_null() {
        return None;
    }
    let seal = o.get("seal").and_then(Value::as_str)?;
    if seal.len() != 16 || !seal.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) {
        return None;
    }
    let at = o.get("at").and_then(Value::as_str)?;
    let ms = crate::signoff::parse_date(at);
    if ms.is_nan() {
        return None;
    }
    let clean_str = |v: Option<&Value>, max: usize| -> String {
        let raw = s(v);
        let replaced: String = raw.chars().map(|c| if (c as u32) <= 0x1f { ' ' } else { c }).collect();
        cc_m3d::js::slice16(replaced.trim(), max)
    };
    let by = clean_str(o.get("by"), 120);
    let by = if by.is_empty() { s(so.get("by")) } else { by };
    let role = clean_str(o.get("role"), 80);
    let n = |k: &str| {
        let r = o.get("review").and_then(|v| v.get(k)).and_then(Value::as_f64).unwrap_or(0.0);
        if r >= 0.0 && r < 1e7 && r.fract() == 0.0 { r } else { 0.0 }
    };
    let mut out = Map::new();
    out.insert("format".into(), json!(HANDOVER_FORMAT));
    out.insert("version".into(), json!(1));
    out.insert("by".into(), json!(by));
    if !role.is_empty() {
        out.insert("role".into(), json!(role));
    }
    out.insert("at".into(), json!(crate::signoff::to_iso(ms).unwrap_or_default()));
    out.insert("signoff".into(), so);
    out.insert("seal".into(), json!(seal));
    out.insert(
        "review".into(),
        json!({ "marks": n("marks"), "seen": n("seen"), "noRate": n("noRate"), "pages": n("pages"), "emptyPages": n("emptyPages") }),
    );
    Some(Value::Object(out))
}
