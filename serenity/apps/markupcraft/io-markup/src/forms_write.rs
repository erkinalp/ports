//! `forms.js` `fillForm`'s value writer: set a text/check/radio/drop-down/list field's `/V` by its fully qualified name,
//! mark /NeedAppearances (the values are drawn by the reader) and return the saved bytes. Flattening and fresh
//! appearance streams are still the UI's separate job; this writer is the value half that makes filled values stick.

use crate::libdoc::LibDoc;
use crate::obj::{Dict, Obj};
use serde_json::Value;

fn inherited<'a>(doc: &'a LibDoc, mut d: &'a Dict, key: &str) -> Option<&'a Obj> {
    for _ in 0..64 {
        if let Some(v) = d.get(key) {
            return Some(doc.lookup(v));
        }
        let p = d.get("Parent")?;
        d = doc.lookup(p).as_dict()?;
    }
    None
}

fn flag(ff: f64, bit: f64) -> bool {
    (ff / bit).floor() % 2.0 >= 1.0
}

struct FieldInfo {
    name: String,
    ty: &'static str,
    field: (u32, u16),
    widgets: Vec<(u32, u16)>,
}

fn field_ty(ft: &str, ff: f64) -> &'static str {
    match ft {
        "Tx" => "text",
        "Btn" if flag(ff, 65536.0) => "button",
        "Btn" if flag(ff, 32768.0) => "radio",
        "Btn" => "check",
        "Ch" if flag(ff, 131072.0) => "dropdown",
        "Ch" => "list",
        _ => "button",
    }
}

fn collect(doc: &LibDoc, o: &Obj, prefix: &str, out: &mut Vec<FieldInfo>) {
    let Some(r) = o.as_ref() else { return };
    let Some(d) = doc.get(r).and_then(Obj::as_dict) else { return };
    let t = d.get("T").and_then(|x| doc.lookup(x).decode_text()).unwrap_or_default();
    let name = if prefix.is_empty() {
        t
    } else if t.is_empty() {
        prefix.to_string()
    } else {
        format!("{prefix}.{t}")
    };
    let kids = d.get("Kids").map(|x| doc.lookup(x)).and_then(Obj::as_arr).unwrap_or(&[]);
    if kids.iter().any(|k| doc.lookup(k).as_dict().is_some_and(|kd| kd.get("T").is_some())) {
        for k in kids {
            collect(doc, k, &name, out);
        }
        return;
    }
    if name.is_empty() {
        return;
    }
    let ft = inherited(doc, d, "FT").and_then(Obj::as_name).unwrap_or("");
    let ff = inherited(doc, d, "Ff").and_then(Obj::as_num).unwrap_or(0.0);
    let mut widgets = Vec::new();
    let is_widget = d.get("Subtype").and_then(|x| doc.lookup(x).as_name()) == Some("Widget");
    if is_widget {
        widgets.push(r);
    }
    for k in kids {
        let wd = doc.lookup(k).as_dict();
        if wd.and_then(|x| x.get("Subtype")).and_then(|x| doc.lookup(x).as_name()) == Some("Widget")
            && let Some(wr) = k.as_ref()
        {
            widgets.push(wr);
        }
    }
    out.push(FieldInfo { name, ty: field_ty(ft, ff), field: r, widgets });
}

fn remove_ap(doc: &mut LibDoc, f: &FieldInfo) {
    for w in &f.widgets {
        if let Some(d) = doc.get_mut(*w).and_then(Obj::as_dict_mut) {
            d.delete("AP");
        }
    }
}

fn set_text(doc: &mut LibDoc, f: &FieldInfo, value: &Value) {
    let s = match value {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.first().and_then(Value::as_str).unwrap_or("").to_string(),
        other => other.to_string(),
    };
    if let Some(d) = doc.get_mut(f.field).and_then(Obj::as_dict_mut) {
        d.set("V", Obj::hex_text(&s));
    }
    remove_ap(doc, f);
}

fn set_check(doc: &mut LibDoc, f: &FieldInfo, value: &Value) {
    let on = match value.as_bool() {
        Some(true) => "Yes",
        _ => "Off",
    };
    if let Some(d) = doc.get_mut(f.field).and_then(Obj::as_dict_mut) {
        d.set("V", Obj::name(on));
    }
    for w in &f.widgets {
        if let Some(d) = doc.get_mut(*w).and_then(Obj::as_dict_mut) {
            d.set("AS", Obj::name(on));
        }
    }
}

fn set_radio(doc: &mut LibDoc, f: &FieldInfo, value: &Value) {
    let name = value.as_str().unwrap_or("Off");
    if let Some(d) = doc.get_mut(f.field).and_then(Obj::as_dict_mut) {
        d.set("V", Obj::name(name));
    }
    for w in &f.widgets {
        if let Some(d) = doc.get_mut(*w).and_then(Obj::as_dict_mut) {
            d.set("AS", Obj::name(name));
        }
    }
}

fn set_choice(doc: &mut LibDoc, f: &FieldInfo, value: &Value) {
    let v = match value {
        Value::Array(a) => Obj::Arr(a.iter().map(|x| Obj::hex_text(x.as_str().unwrap_or(&x.to_string()))).collect()),
        Value::Null => Obj::Null,
        Value::String(s) => Obj::hex_text(s),
        other => Obj::hex_text(&other.to_string()),
    };
    let field = f.field;
    if let Some(d) = doc.get_mut(field).and_then(Obj::as_dict_mut) {
        d.set("V", v);
    }
    remove_ap(doc, f);
}

/// Fill values by field name. Text/choice fields take a string/array, check a boolean, radio an option name (or null).
/// Returns `(filled, failed)`; fields unknown or without a supported writer are left untouched and named in `failed`.
pub fn fill_form(doc: &mut LibDoc, edits: &[(String, Value)]) -> (usize, Vec<String>) {
    let root = match doc.root_ref().and_then(|r| doc.get(r)).and_then(Obj::as_dict) {
        Some(c) => c.get("AcroForm").cloned(),
        None => return (0, edits.iter().map(|(n, _)| n.clone()).collect()),
    };
    let Some(acro) = root.as_ref().map(|x| doc.lookup(x)).and_then(Obj::as_dict) else {
        return (0, edits.iter().map(|(n, _)| n.clone()).collect());
    };
    let Some(fields) = acro.get("Fields").map(|x| doc.lookup(x)).and_then(Obj::as_arr).map(|a| a.to_vec()) else {
        return (0, edits.iter().map(|(n, _)| n.clone()).collect());
    };
    let mut infos = Vec::new();
    for f in &fields {
        collect(doc, f, "", &mut infos);
    }
    let mut filled = 0;
    let mut failed = Vec::new();
    for (name, value) in edits {
        let Some(info) = infos.iter().find(|i| i.name == *name) else {
            failed.push(name.clone());
            continue;
        };
        match info.ty {
            "text" => {
                set_text(doc, info, value);
                filled += 1;
            }
            "check" => {
                set_check(doc, info, value);
                filled += 1;
            }
            "radio" => {
                set_radio(doc, info, value);
                filled += 1;
            }
            "dropdown" | "list" => {
                set_choice(doc, info, value);
                filled += 1;
            }
            _ => failed.push(name.clone()),
        }
    }
    if filled > 0
        && let Some(root) = doc.root_ref()
    {
        let acro_ref = doc.get(root).and_then(Obj::as_dict).and_then(|c| c.get("AcroForm")).and_then(Obj::as_ref);
        if let Some((n, g)) = acro_ref {
            if let Some(ad) = doc.get_mut((n, g)).and_then(Obj::as_dict_mut) {
                ad.set("NeedAppearances", Obj::Bool(true));
            }
        } else if let Some(cat) = doc.get_mut(root).and_then(Obj::as_dict_mut) {
            if let Some((_, a)) = cat.0.iter_mut().find(|(k, _)| k == "AcroForm") {
                if let Some(ad) = a.as_dict_mut() {
                    ad.set("NeedAppearances", Obj::Bool(true));
                }
            }
        }
    }
    (filled, failed)
}

/// Fill the edits into the file bytes and save (None when the file is not a PDF).
pub fn fill_form_bytes(bytes: &[u8], edits: &[(String, Value)]) -> Option<(Vec<u8>, usize, Vec<String>)> {
    let mut doc = LibDoc::parse(bytes).ok()?;
    let (filled, failed) = fill_form(&mut doc, edits);
    Some((doc.save(), filled, failed))
}
