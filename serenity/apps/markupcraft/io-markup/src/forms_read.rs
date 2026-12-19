//! `forms.js`'s `readForm`: a PDF's AcroForm field tree as MarkupCraft shows it. The pdf-lib dictionary reader's job:
//! field names and types, values, flags, options, and the widgets that lie on pages (with their rectangle, page and
//! appearance state). The appearance writer and form UI are separate (`forms.rs` has the pure helpers).

use crate::libdoc::LibDoc;
use crate::obj::{Dict, Obj};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

const MAX_FIELDS: usize = 5000;
const MAX_TEXT: usize = 100000;

fn ref_id(o: &Obj) -> Option<String> {
    match o {
        Obj::Ref(n, g) => Some(crate::refkey(*n, *g)),
        _ => None,
    }
}

fn as_arr<'a>(doc: &'a LibDoc, o: Option<&'a Obj>) -> Option<&'a [Obj]> {
    o.map(|x| doc.lookup(x)).and_then(Obj::as_arr)
}

fn flag(ff: f64, bit: f64) -> bool {
    (ff / bit).floor() % 2.0 >= 1.0
}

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

fn text_of(doc: &LibDoc, o: Option<&Obj>) -> Option<String> {
    let o = o.map(|x| doc.lookup(x))?;
    o.decode_text()
}

fn opt_string(doc: &LibDoc, o: &Obj) -> Option<String> {
    match doc.lookup(o) {
        Obj::Arr(a) => a.last().and_then(|x| doc.lookup(x).decode_text()),
        x => x.decode_text(),
    }
}

fn option_list(doc: &LibDoc, d: &Dict) -> Vec<String> {
    as_arr(doc, inherited(doc, d, "Opt")).map(|a| a.iter().filter_map(|x| opt_string(doc, x)).collect()).unwrap_or_default()
}

fn field_type(ft: &str, ff: f64) -> &'static str {
    match ft {
        "Tx" => "text",
        "Btn" if flag(ff, 65536.0) => "button",
        "Btn" if flag(ff, 32768.0) => "radio",
        "Btn" => "check",
        "Ch" if flag(ff, 131072.0) => "dropdown",
        "Ch" => "list",
        "Sig" => "signature",
        _ => "button",
    }
}

fn widget_of(doc: &LibDoc, w: &Obj, page: usize, ty: &str, k: usize, opts: &[String]) -> Option<(String, Value)> {
    let id = ref_id(w)?;
    let wd = doc.lookup(w).as_dict()?;
    let rect = as_arr(doc, wd.get("Rect"))?;
    let r: Vec<f64> = rect.iter().filter_map(Obj::as_num).collect();
    if r.len() != 4 {
        return None;
    }
    let ap = wd.get("AP").map(|x| doc.lookup(x)).and_then(Obj::as_dict);
    let normal = ap.and_then(|a| a.get("N")).map(|x| doc.lookup(x));
    let on_name = normal.and_then(|n| n.as_dict()).and_then(|d| d.0.iter().map(|(k, _)| k.clone()).find(|k| k != "Off"));
    let has_ap = match ty {
        "check" | "radio" => normal.is_some() && on_name.is_some(),
        _ => normal.is_some(),
    };
    let on = match ty {
        "radio" => Some(opts.get(k).cloned().or(on_name.clone()).unwrap_or_else(|| k.to_string())),
        "check" => on_name.clone(),
        _ => None,
    };
    Some((
        id.clone(),
        json!({
            "id": id, "page": page, "rect": [r[0], r[1], r[2], r[3]], "hasAp": has_ap,
            "on": json!(on),
        }),
    ))
}

fn widgets_of(
    doc: &LibDoc,
    d: &Dict,
    field_ref: Option<&Obj>,
    page_of: &HashMap<String, usize>,
    ty: &str,
    opts: &[String],
) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    let mut add = |o: &Obj| {
        let Some(id) = ref_id(o) else { return };
        let Some(page) = page_of.get(&id).copied() else { return };
        if let Some((wid, w)) = widget_of(doc, o, page, ty, out.len(), opts) {
            out.push((wid, w));
        }
    };
    if let Some(r) = field_ref {
        if doc
            .get(match r {
                Obj::Ref(n, g) => (*n, *g),
                _ => return out,
            })
            .and_then(Obj::as_dict)
            .and_then(|x| x.get("Subtype"))
            .and_then(|x| doc.lookup(x).as_name())
            == Some("Widget")
        {
            add(r);
        }
    }
    if let Some(kids) = as_arr(doc, d.get("Kids")) {
        for k in kids {
            let kd = doc.lookup(k).as_dict();
            let is_widget = kd.and_then(|x| x.get("Subtype")).and_then(|x| doc.lookup(x).as_name()) == Some("Widget");
            if is_widget {
                add(k);
            }
        }
    }
    out
}

fn walk(
    doc: &LibDoc,
    o: &Obj,
    prefix: &str,
    page_of: &HashMap<String, usize>,
    out: &mut Vec<Value>,
    by: &mut Map<String, Value>,
    count: &mut usize,
) {
    if *count >= MAX_FIELDS {
        return;
    }
    let Some(r) = o.as_ref() else { return };
    let Some(d) = doc.get(r).and_then(Obj::as_dict) else { return };
    let t = text_of(doc, d.get("T")).unwrap_or_default();
    let name = if prefix.is_empty() {
        t
    } else if t.is_empty() {
        prefix.to_string()
    } else {
        format!("{prefix}.{t}")
    };
    let kids = as_arr(doc, d.get("Kids")).unwrap_or(&[]);
    let has_child_fields = kids.iter().any(|k| doc.lookup(k).as_dict().is_some_and(|kd| kd.get("T").is_some()));
    if has_child_fields {
        for k in kids {
            walk(doc, k, &name, page_of, out, by, count);
        }
        return;
    }
    if name.is_empty() {
        return;
    }
    *count += 1;
    let ft = inherited(doc, d, "FT").and_then(Obj::as_name).unwrap_or("");
    let ff = inherited(doc, d, "Ff").and_then(Obj::as_num).unwrap_or(0.0);
    let ty = field_type(ft, ff);
    let mut opts = option_list(doc, d);
    let mut ws = widgets_of(doc, d, Some(o), page_of, ty, &opts);
    if opts.is_empty() && ty == "radio" {
        opts = ws.iter().filter_map(|(_, w)| w.get("on").and_then(Value::as_str).map(str::to_string)).collect();
    }
    let v = inherited(doc, d, "V").map(|x| doc.lookup(x));
    let value = match ty {
        "text" => Value::String(cc_markup::js::slice16(&text_of(doc, v).unwrap_or_default(), MAX_TEXT)),
        "check" => {
            let vn = v.and_then(Obj::as_name).unwrap_or("");
            Value::Bool(!vn.is_empty() && vn != "Off")
        }
        "radio" => {
            let vn: String = match v.and_then(Obj::as_name) {
                Some(n) => n.to_string(),
                None => v.and_then(Obj::decode_text).unwrap_or_default(),
            };
            let chosen = if opts.iter().any(|x| *x == vn) {
                Some(vn.clone())
            } else if !vn.is_empty() && vn.chars().all(|c| c.is_ascii_digit()) {
                vn.parse::<usize>().ok().and_then(|i| opts.get(i).cloned())
            } else {
                None
            };
            chosen.map(Value::String).unwrap_or(Value::Null)
        }
        "dropdown" | "list" => {
            let list: Vec<Value> = match v {
                Some(Obj::Arr(a)) => a.iter().filter_map(|x| doc.lookup(x).decode_text()).map(Value::String).collect(),
                Some(x) => x.decode_text().map(Value::String).into_iter().collect(),
                None => Vec::new(),
            };
            Value::Array(list)
        }
        _ => Value::Null,
    };
    let mut field = Map::new();
    field.insert("name".into(), Value::String(name.clone()));
    field.insert("type".into(), Value::String(ty.into()));
    field.insert("value".into(), value);
    field.insert("readOnly".into(), Value::Bool(flag(ff, 1.0)));
    field.insert("required".into(), Value::Bool(flag(ff, 2.0)));
    field.insert("multiline".into(), Value::Bool(ty == "text" && flag(ff, 4096.0)));
    field.insert(
        "maxLen".into(),
        json!(inherited(doc, d, "MaxLen").and_then(Obj::as_num).map(|x| if x.is_finite() && x >= 0.0 { x } else { 0.0 }).unwrap_or(0.0)),
    );
    field.insert("comb".into(), Value::Bool(ty == "text" && flag(ff, 16777216.0)));
    field.insert("password".into(), Value::Bool(ty == "text" && flag(ff, 8192.0)));
    field.insert("editable".into(), Value::Bool(ty == "dropdown" && flag(ff, 262144.0)));
    field.insert("multi".into(), Value::Bool(matches!(ty, "dropdown" | "list") && flag(ff, 2097152.0)));
    field.insert("options".into(), Value::Array(opts.iter().cloned().map(Value::String).collect()));
    field.insert("widgets".into(), Value::Array(ws.iter().map(|(_, w)| w.clone()).collect()));
    let idx = out.len();
    for (k, (id, _)) in ws.iter().enumerate() {
        by.insert(id.clone(), json!({"field": idx, "widget": k}));
    }
    let _ = &mut ws;
    out.push(Value::Object(field));
}

/// `readForm(lib, ldoc)` → `{ fields: [...], byWidget: { id: { field, widget } } }`, or None when no field lies on a page.
pub fn read_form(doc: &LibDoc) -> Option<Value> {
    let root = doc.root_ref()?;
    let cat = doc.get(root)?.as_dict()?;
    let acro = cat.get("AcroForm").map(|x| doc.lookup(x)).and_then(Obj::as_dict)?;
    let fields = as_arr(doc, acro.get("Fields"))?;
    let mut page_of: HashMap<String, usize> = HashMap::new();
    for (i, p) in doc.pages().iter().enumerate() {
        let Some(pd) = doc.get(*p).and_then(Obj::as_dict) else { continue };
        let Some(annots) = as_arr(doc, pd.get("Annots")) else { continue };
        for a in annots {
            if let Some(id) = ref_id(a) {
                page_of.insert(id, i);
            }
        }
    }
    let mut out = Vec::new();
    let mut by = Map::new();
    let mut count = 0;
    for f in fields {
        walk(doc, f, "", &page_of, &mut out, &mut by, &mut count);
    }
    if out.is_empty() {
        return None;
    }
    Some(json!({ "fields": out, "byWidget": by }))
}

/// `readForm` from the file's bytes (None when there is no PDF or no form).
pub fn read_form_bytes(bytes: &[u8]) -> Option<Value> {
    read_form(&LibDoc::parse(bytes).ok()?)
}
