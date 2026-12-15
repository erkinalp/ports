//! `bundle/plan.js` — what each app can take out of a project bundle (MarkupCraft 0.8 BIM-BUNDLE-OPEN; one table, every
//! host). No DOM, no app imports.
//!
//!   TAKES: what an app opens from a bundle — 'model' (the IFC), 'dwg' (drawings), 'pdf' (layout sheets), 'standards'
//!   files_in(manifest, has)        every file an app could take: [{ kind, role, name, path, number? }]
//!   takes_for(app, manifest, has)  → { files, standards }
//! `has(path)` is the bundle index's membership check. Open: `expandBundles` (async: reads the bundle, makes Files).

use serde_json::{Value, json};

/// What an app opens from a bundle: 'model', 'dwg', 'pdf', 'standards'.
pub fn takes(app: &str) -> &'static [&'static str] {
    match app {
        "bimcraft" | "supercadcraft" => &["model", "dwg", "pdf", "standards"],
        "cadcraft" => &["dwg", "standards"],
        "markupcraft" => &["pdf"],
        "takeoffcraft" => &["pdf", "dwg"],
        "civilcraft" | "detailcraft" => &["model"],
        "modelcraft" => &["dwg"],
        _ => &[],
    }
}

fn truthy_str(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// `extOf(p)`: the extension lower-cased (a trailing `.word`), or ''.
fn ext_of(p: &str) -> String {
    match p.rfind('.') {
        Some(i) => {
            let rest = &p[i + 1..];
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric()) { rest.to_ascii_lowercase() } else { String::new() }
        }
        None => String::new(),
    }
}

/// Every file of an opened bundle an app could take: [{ kind: 'model' | 'dwg' | 'pdf', role: 'model' | 'layout' | 'view',
/// name, path, number? }].
pub fn files_in(manifest: &Value, has: &dyn Fn(&str) -> bool) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let model_file = manifest.get("model").and_then(|m| m.get("file")).cloned().unwrap_or(Value::Null);
    let model_name = truthy_str(manifest.get("project").and_then(|p| p.get("name")))
        .map(str::to_string)
        .or_else(|| truthy_str(Some(&model_file)).map(str::to_string))
        .unwrap_or_else(|| model_file.as_str().unwrap_or("").to_string());
    out.push(json!({ "kind": "model", "role": "model", "name": model_name, "path": model_file }));
    let mut seen: Vec<String> = Vec::new();
    let have = |p: Option<&Value>| -> Option<String> { p.and_then(Value::as_str).filter(|x| !x.is_empty() && has(x)).map(str::to_string) };
    let mut add = |out: &mut Vec<Value>, kind: &str, role: &str, name: Option<&Value>, path: Option<&Value>, number: Option<&Value>| {
        let Some(p) = have(path) else { return };
        if seen.iter().any(|x| *x == p) {
            return;
        }
        seen.push(p.clone());
        let name_s = truthy_str(name).map(str::to_string).unwrap_or_else(|| p.clone());
        let mut m = serde_json::Map::new();
        m.insert("kind".into(), Value::from(kind));
        m.insert("role".into(), Value::from(role));
        m.insert("name".into(), Value::from(name_s));
        m.insert("path".into(), Value::from(p));
        if let Some(n) = number.filter(|n| crate::js::truthy(Some(n))) {
            m.insert("number".into(), n.clone());
        }
        out.push(Value::Object(m));
    };
    for l in manifest.get("layouts").and_then(Value::as_array).cloned().unwrap_or_default() {
        add(&mut out, "pdf", "layout", l.get("name"), l.get("pdf"), l.get("number"));
        add(&mut out, "dwg", "layout", l.get("name"), l.get("dwg"), l.get("number"));
    }
    for v in manifest.get("views").and_then(Value::as_array).cloned().unwrap_or_default() {
        let kind = if ext_of(v.get("file").and_then(Value::as_str).unwrap_or("")) == "pdf" { "pdf" } else { "dwg" };
        add(&mut out, kind, "view", v.get("name"), v.get("file"), None);
    }
    out
}

/// What `app` can take from the bundle, in the bundle's order. An app that takes nothing gets [].
pub fn takes_for(app: &str, manifest: &Value, has: &dyn Fn(&str) -> bool) -> Value {
    let t = takes(app);
    let files: Vec<Value> =
        files_in(manifest, has).into_iter().filter(|f| f.get("kind").and_then(Value::as_str).is_some_and(|k| t.contains(&k))).collect();
    let standards = t.contains(&"standards") && manifest.get("standards").and_then(Value::as_object).is_some_and(|s| !s.is_empty());
    json!({ "files": files, "standards": standards })
}
