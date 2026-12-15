//! `forms.js` (the pure part) — a PDF's fillable form (AcroForm) as MarkupCraft reads, shows and writes it (0.8): the
//! field and widget records, what pdf.js's annotationStorage wants for a widget, whether the page itself must paint a
//! check box or radio dot, and the value a field takes (max length, options that exist).
//!
//!   ref_id(ref) → pdf.js's id for an object reference ('12R', '12R3')
//!   storage_value(field, widget, value) → { value } (or null for a button) — what pdf.js's annotationStorage wants
//!   drawn_by_us(field, widget) → a check box or radio button with no appearance of its own (the page paints it)
//!   clean_value(field, raw) → the value as the field takes it, or None when it can't (max length, options that exist)
//! Open: read_form (the pdf-lib / pdf.js dictionary reader) and fill_form (the writer, with the appearances).

use crate::js::{slice16, truthy};
use serde_json::{Map, Value, json};

pub const MAX_FIELDS: usize = 5000;
pub const MAX_TEXT: usize = 100000;

fn val_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        other => crate::js::to_js_string(other),
    }
}

/// `refId(ref)`: pdf.js's id for an object reference — '12R', or '12R3' for a generation other than 0.
pub fn ref_id(r: Option<&Value>) -> String {
    let Some(r) = r.filter(|v| truthy(Some(v))) else {
        return String::new();
    };
    let obj = match r.get("objectNumber") {
        None | Some(Value::Null) => "undefined".to_string(),
        Some(v) => val_text(v),
    };
    let g = match r.get("generationNumber") {
        None | Some(Value::Null) => String::new(),
        Some(v) if truthy(Some(v)) => val_text(v),
        _ => String::new(),
    };
    format!("{obj}R{g}")
}

/// `storageValue(field, widget, value)` → { value } or null.
pub fn storage_value(field: &Value, widget: &Value, value: &Value) -> Value {
    let ty = field.get("type").and_then(Value::as_str).unwrap_or("");
    match ty {
        "text" => json!({ "value": val_text(value) }),
        "check" => json!({ "value": truthy(Some(value)) }),
        "radio" => {
            let on = widget.get("on").cloned().unwrap_or(Value::Null);
            json!({ "value": !value.is_null() && *value == on })
        }
        "dropdown" | "list" => {
            let v = match value {
                Value::Array(a) => Value::Array(a.clone()),
                other if truthy(Some(other)) => other.clone(),
                _ => json!([]),
            };
            json!({ "value": v })
        }
        _ => Value::Null,
    }
}

/// `drawnByUs(field, widget)`: a check box or radio button with no appearance of its own.
pub fn drawn_by_us(field: &Value, widget: &Value) -> bool {
    let ty = field.get("type").and_then(Value::as_str).unwrap_or("");
    (ty == "check" || ty == "radio") && !widget.get("hasAp").is_some_and(|v| truthy(Some(v)))
}

fn options_of(field: &Value) -> Vec<String> {
    field.get("options").and_then(Value::as_array).map(|a| a.iter().map(val_text).collect()).unwrap_or_default()
}

/// `cleanValue(field, raw)`: the value as the field takes it, or None when it can't (undefined in the JS).
pub fn clean_value(field: &Value, raw: &Value) -> Option<Value> {
    let ty = field.get("type").and_then(Value::as_str).unwrap_or("");
    match ty {
        "text" => {
            let mut s = slice16(&val_text(raw), MAX_TEXT);
            let multiline = field.get("multiline").is_some_and(|v| truthy(Some(v)));
            if !multiline {
                // /[\r\n]+/g → ' '
                let mut out = String::new();
                let mut in_run = false;
                for c in s.chars() {
                    if c == '\r' || c == '\n' {
                        if !in_run {
                            out.push(' ');
                        }
                        in_run = true;
                    } else {
                        in_run = false;
                        out.push(c);
                    }
                }
                s = out;
            }
            let max_len = field.get("maxLen").and_then(Value::as_f64).unwrap_or(0.0);
            if max_len > 0.0 {
                s = s.chars().take(max_len as usize).collect();
            }
            Some(Value::from(s))
        }
        "check" => Some(Value::Bool(truthy(Some(raw)))),
        "radio" => {
            if raw.is_null() || raw.as_str() == Some("") {
                return Some(Value::Null);
            }
            let s = val_text(raw);
            if options_of(field).iter().any(|o| *o == s) { Some(Value::from(s)) } else { None }
        }
        "dropdown" | "list" => {
            let list: Vec<String> = match raw {
                Value::Array(a) => a.iter().map(val_text).collect(),
                Value::Null => Vec::new(),
                other => vec![val_text(other)],
            };
            let options = options_of(field);
            let editable = field.get("editable").is_some_and(|v| truthy(Some(v)));
            let ok: Vec<String> =
                if ty == "dropdown" && editable { list } else { list.into_iter().filter(|v| options.iter().any(|o| o == v)).collect() };
            let multi = field.get("multi").is_some_and(|v| truthy(Some(v)));
            let kept: Vec<Value> = if multi { ok } else { ok.into_iter().take(1).collect() }.into_iter().map(Value::from).collect();
            Some(Value::Array(kept))
        }
        _ => None,
    }
}

/// A field record (what `readForm` gives) from an object, with the defaults the UI expects: used by tests and hosts.
pub fn field_of(name: &str, ty: &str) -> Value {
    let mut m = Map::new();
    m.insert("name".into(), Value::from(name));
    m.insert("type".into(), Value::from(ty));
    m.insert("value".into(), Value::Null);
    m.insert("readOnly".into(), Value::Bool(false));
    m.insert("required".into(), Value::Bool(false));
    m.insert("multiline".into(), Value::Bool(false));
    m.insert("maxLen".into(), Value::from(0));
    m.insert("comb".into(), Value::Bool(false));
    m.insert("password".into(), Value::Bool(false));
    m.insert("editable".into(), Value::Bool(false));
    m.insert("multi".into(), Value::Bool(false));
    m.insert("options".into(), json!([]));
    m.insert("widgets".into(), json!([]));
    Value::Object(m)
}
