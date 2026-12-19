//! `bundle/plan.js` — what each app can take out of a project bundle (MarkupCraft 0.8 BIM-BUNDLE-OPEN; one table, every
//! host). No DOM, no app imports.
//!
//!   TAKES: what an app opens from a bundle — 'model' (the IFC), 'dwg' (drawings), 'pdf' (layout sheets), 'standards'
//!   files_in(manifest, has)        every file an app could take: [{ kind, role, name, path, number? }]
//!   takes_for(app, manifest, has)  → { files, standards }
//! `has(path)` is the bundle index's membership check.
//! `expand_bundles(list, app, prefer, limit)` replaces each bundle in a list of files by the files the app takes from it
//! (the shared way every app opens a bundle).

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
        if let Some(n) = number.filter(|n| crate::jv::truthy(Some(n))) {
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

fn bundle_name(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".ccbundle") || l.ends_with("ccbundle.zip")
}

/// Sanitize a base name: `[\\/:*?"<>|\u0000-\u001f]` to '_', at most 120 characters, "sheet" when empty.
fn base_name(s: &str) -> String {
    let r: String = s
        .chars()
        .map(|c| {
            let u = c as u32;
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || u <= 0x1f { '_' } else { c }
        })
        .collect();
    let cut = cc_m3d::js::slice16(&r, 120);
    if cut.is_empty() { "sheet".to_string() } else { cut }
}

/// `expandBundles(list, app, { prefer, limit })`: each bundle in the list replaced by the files `app` takes from it.
/// `list` items: { name, bytes (base64), type? } → { files: [{ name, bytes (base64), type }], notes: [{ code, file, n? }] }.
pub fn expand_bundles(list: &[Value], app: &str, prefer: &[String], limit: usize) -> Result<Value, String> {
    let mut out: Vec<Value> = Vec::new();
    let mut notes: Vec<Value> = Vec::new();
    for f in list {
        let name = f.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        if !bundle_name(&name) {
            let bytes = f.get("bytes").cloned().unwrap_or(Value::from(""));
            out.push(json!({ "name": name, "bytes": bytes, "type": f.get("type").and_then(Value::as_str).unwrap_or("") }));
            continue;
        }
        let data = crate::learn::from_base64(f.get("bytes").and_then(Value::as_str).unwrap_or("")).unwrap_or_default();
        let opened = match crate::bundle_read::open_bundle(&data) {
            Ok(o) => o,
            Err(e) => {
                let why = e.get("code").and_then(Value::as_str).unwrap_or("broken").to_string();
                notes.push(json!({ "code": "failed", "file": name, "why": why }));
                continue;
            }
        };
        let has = |p: &str| opened.index.has(p);
        let take = takes_for(app, &opened.manifest, &has);
        let files: Vec<Value> = take
            .get("files")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|x| x.get("kind").and_then(Value::as_str).is_some_and(|k| prefer.iter().any(|p| p == k)))
            .collect();
        // dedupe by role|name, keeping the earlier kind in `prefer`
        let mut keys: Vec<String> = Vec::new();
        let mut picked: Vec<Value> = Vec::new();
        for x in &files {
            let key =
                format!("{}|{}", x.get("role").and_then(Value::as_str).unwrap_or(""), x.get("name").and_then(Value::as_str).unwrap_or(""));
            let pos =
                |v: &Value| prefer.iter().position(|p| p == v.get("kind").and_then(Value::as_str).unwrap_or("")).unwrap_or(usize::MAX);
            match keys.iter().position(|k| *k == key) {
                Some(i) => {
                    if pos(x) < pos(&picked[i]) {
                        picked[i] = x.clone();
                    }
                }
                None => {
                    keys.push(key);
                    picked.push(x.clone());
                }
            }
        }
        picked.truncate(limit);
        if picked.is_empty() {
            notes.push(json!({ "code": "empty", "file": name }));
            continue;
        }
        let n = picked.len();
        for x in &picked {
            let path = x.get("path").and_then(Value::as_str).unwrap_or("");
            let bytes = opened.index.read(path, 200.0 * 1024.0 * 1024.0).map_err(|e| e.to_string())?;
            let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
            let xname = x.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(path);
            let base = base_name(xname);
            let suffix = format!(".{ext}");
            let mut stem = base.clone();
            if base.to_lowercase().ends_with(&suffix) && base.len() >= suffix.len() {
                stem = base[..base.len() - suffix.len()].to_string();
            }
            let final_name = format!("{stem}.{ext}");
            let mime = match ext.as_str() {
                "pdf" => "application/pdf",
                "ifc" => "application/x-step",
                _ => "application/acad",
            };
            out.push(json!({ "name": final_name, "bytes": crate::learn::to_base64(&bytes), "type": mime }));
        }
        notes.push(json!({ "code": "bundle", "file": name, "n": n }));
    }
    Ok(json!({ "files": out, "notes": notes }))
}
