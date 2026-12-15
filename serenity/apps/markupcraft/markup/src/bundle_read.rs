//! `bundle/read.js` (the pure helpers) — Archicad project signatures and project bundles (MarkupCraft 0.6 DF.12, shared
//! since 0.8 BIM-BUNDLE-OPEN). DOM-free; no app imports.
//!
//! (a) `archicad_signature(head)`: the eight bytes "ROF FDB " (52 4F 46 20 46 44 42 20); `archicad_verdict(name, head)` →
//!     "project" (signature found), "renamed" (an Archicad extension without the signature), or None.
//! (b) a project bundle is a zip with `manifest.json` (BUNDLE_FORMAT 'cadcraft-project-bundle', BUNDLE_VERSION 1);
//!     `safe_entry_name` is a safe zip entry name: relative, '/'-separated, no '..', no drive letters.
//! and `read_manifest` (the manifest cleaner, untrusted: a bad row field is dropped with a note; only a wrong
//! format/version or a missing model refuses the bundle).
//! Open: the `ZipIndex` zip reader and `open_bundle`.

use crate::js::len16;
use serde_json::{Value, json};

pub const ARCHICAD_SIG: [u8; 8] = [0x52, 0x4f, 0x46, 0x20, 0x46, 0x44, 0x42, 0x20];
pub const ARCHICAD_EXTS: [&str; 4] = ["pln", "pla", "tpl", "bpn"];
pub const BUNDLE_FORMAT: &str = "cadcraft-project-bundle";
pub const BUNDLE_VERSION: i64 = 1;

/// True when the first bytes of a file are the Archicad project signature.
pub fn archicad_signature(head: Option<&[u8]>) -> bool {
    match head {
        Some(h) if h.len() >= ARCHICAD_SIG.len() => h[..ARCHICAD_SIG.len()] == ARCHICAD_SIG,
        _ => false,
    }
}

/// What to say about a file named like an Archicad project (or carrying its signature).
/// → Some("project") (signature found), Some("renamed") (an Archicad extension without the signature), or None.
pub fn archicad_verdict(name: &str, head: Option<&[u8]>) -> Option<&'static str> {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    if archicad_signature(head) {
        return Some("project");
    }
    if ARCHICAD_EXTS.contains(&ext.as_str()) {
        return Some("renamed");
    }
    None
}

/// A safe zip entry name: relative, '/'-separated, no '..', no drive letters.
pub fn safe_entry_name(n: &str) -> bool {
    if n.is_empty() || len16(n) > 255 {
        return false;
    }
    let b = n.as_bytes();
    if n.starts_with('/') || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':') || n.contains('\\') || n.contains('\0') {
        return false;
    }
    !n.split('/').any(|p| p == ".." || p == ".")
}

/// A zip is a bundle when it holds `manifest.json` at its root.
pub fn is_bundle(has: &dyn Fn(&str) -> bool) -> bool {
    has("manifest.json")
}

// ---- manifest checking (untrusted) ----

const KINDS: [&str; 11] =
    ["plan", "section", "elevation", "interior_elevation", "detail", "worksheet", "3d", "document_3d", "schedule", "list", "other"];
const PTYPES: [&str; 10] = ["string", "integer", "number", "length", "area", "volume", "angle", "boolean", "enum", "list"];
const LT_KINDS: [&str; 3] = ["solid", "dashed", "symbol"];
const FILL_KINDS: [&str; 7] = ["vector", "symbol", "solid", "empty", "image", "gradient", "other"];
const PROJECT_KINDS: [&str; 3] = ["project", "archive", "template"];
const MAX_MANIFEST: usize = 32 * 1024 * 1024;
const MAX_ROWS: usize = 20_000;
const MAX_VIEWS: usize = 5_000;
const MAX_DEPTH: i32 = 32;
const MAX_STR: usize = 500;
const MAX_NAME: usize = 255;

/// `obj(v, where)` for a maybe-missing field: Some(map) when an object, None silently when absent, noted otherwise.
fn obj_of(c: &mut Checker, v: Option<&Value>, where_: &str) -> Option<serde_json::Map<String, Value>> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::Object(o)) => Some(o.clone()),
        Some(_) => {
            c.note(where_, "object");
            None
        }
    }
}
fn opt_obj(c: &mut Checker, v: Option<&Value>, where_: &str) -> serde_json::Map<String, Value> {
    obj_of(c, v, where_).unwrap_or_default()
}

struct Checker {
    notes: Vec<Value>,
}

impl Checker {
    fn note(&mut self, where_: &str, what: &str) {
        if self.notes.len() < 200 {
            self.notes.push(json!({ "where": where_, "what": what }));
        }
    }
    /// `str`: a string (numbers stringified), control characters out, cut to max.
    fn str_(&mut self, v: Option<&Value>, where_: &str, max: usize) -> Option<Value> {
        match v {
            None | Some(Value::Null) => None,
            Some(Value::Number(n)) if n.as_f64().is_some_and(f64::is_finite) => {
                let s = crate::js::num_to_string(n.as_f64().unwrap_or(0.0));
                Some(Value::from(strip_controls(&s, max)))
            }
            Some(Value::String(s)) => Some(Value::from(strip_controls(s, max))),
            Some(_) => {
                self.note(where_, "text");
                None
            }
        }
    }
    /// `num`: a finite number in [lo, hi].
    fn num(&mut self, v: Option<&Value>, where_: &str, lo: f64, hi: f64) -> Option<f64> {
        match v {
            None | Some(Value::Null) => None,
            Some(Value::Number(n)) => {
                let x = n.as_f64().unwrap_or(f64::NAN);
                if x.is_finite() && x >= lo && x <= hi {
                    Some(x)
                } else {
                    self.note(where_, "number");
                    None
                }
            }
            Some(_) => {
                self.note(where_, "number");
                None
            }
        }
    }
    fn bool_(&mut self, v: Option<&Value>, where_: &str) -> Option<bool> {
        match v {
            None | Some(Value::Null) => None,
            Some(Value::Bool(b)) => Some(*b),
            Some(_) => {
                self.note(where_, "yesno");
                None
            }
        }
    }
    fn one_of(&mut self, v: Option<&Value>, list: &[&str], where_: &str, dflt: Option<&str>) -> Option<String> {
        match v {
            None | Some(Value::Null) => dflt.map(str::to_string),
            Some(Value::String(s)) if list.contains(&s.as_str()) => Some(s.clone()),
            Some(_) => {
                self.note(where_, "kind");
                dflt.map(str::to_string)
            }
        }
    }
    fn color(&mut self, v: Option<&Value>, where_: &str) -> Option<Value> {
        match v {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) => {
                Some(Value::from(s.to_lowercase()))
            }
            Some(_) => {
                self.note(where_, "color");
                None
            }
        }
    }
    fn path(&mut self, v: Option<&Value>, where_: &str) -> Option<Value> {
        match v {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => {
                if safe_entry_name(s) {
                    Some(Value::from(s.clone()))
                } else {
                    self.note(where_, "path");
                    None
                }
            }
            Some(_) => {
                self.note(where_, "path");
                None
            }
        }
    }
    fn arr(&mut self, v: Option<&Value>, where_: &str, max: usize) -> Vec<Value> {
        match v {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => {
                if a.len() > max {
                    self.note(where_, "toolong");
                    a[..max].to_vec()
                } else {
                    a.clone()
                }
            }
            Some(_) => {
                self.note(where_, "list");
                Vec::new()
            }
        }
    }
    fn strs(&mut self, v: Option<&Value>, where_: &str, max: usize) -> Vec<Value> {
        let list = self.arr(v, where_, max);
        let mut out: Vec<Value> = Vec::new();
        for (i, s) in list.iter().enumerate() {
            let w = format!("{where_}[{i}]");
            if let Some(x) = self.str_(Some(s), &w, MAX_NAME) {
                out.push(x);
            }
        }
        out
    }
    fn size(&mut self, v: Option<&Value>, where_: &str) -> Option<Value> {
        let o = obj_of(self, v, where_)?;
        let w = self.num(o.get("w"), &format!("{where_}.w"), 1.0, 10000.0);
        let h = self.num(o.get("h"), &format!("{where_}.h"), 1.0, 10000.0);
        match (w, h) {
            (Some(w), Some(h)) if w != 0.0 && h != 0.0 => Some(json!({ "w": w, "h": h })),
            _ => None,
        }
    }
}

fn strip_controls(s: &str, max: usize) -> String {
    let r: String = s
        .chars()
        .filter(|c| {
            let u = *c as u32;
            !(u <= 0x08 || u == 0x0b || u == 0x0c || (0x0e..=0x1f).contains(&u) || u == 0x7f)
        })
        .collect();
    crate::js::slice16(&r, max)
}

fn put(m: &mut serde_json::Map<String, Value>, k: &str, v: Option<Value>) {
    if let Some(x) = v {
        m.insert(k.to_string(), x);
    }
}

fn depth_ok(v: &Value, d: i32) -> bool {
    if d > MAX_DEPTH {
        return false;
    }
    match v {
        Value::Array(a) => a.iter().all(|x| depth_ok(x, d + 1)),
        Value::Object(o) => o.values().all(|x| depth_ok(x, d + 1)),
        _ => true,
    }
}

/// Check a manifest (parsed JSON). → { ok, manifest, notes, error? }. A bad row field is dropped with a note; only a
/// wrong format/version or a missing model refuses the bundle.
pub fn read_manifest(input: &Value) -> Value {
    let Some(m) = input.as_object() else { return json!({ "ok": false, "error": "json", "notes": [] }) };
    if m.get("format").and_then(Value::as_str) != Some(BUNDLE_FORMAT) {
        return json!({ "ok": false, "error": "format", "notes": [] });
    }
    if m.get("version").and_then(Value::as_f64) != Some(BUNDLE_VERSION as f64) {
        return json!({ "ok": false, "error": "version", "notes": [] });
    }
    if !depth_ok(input, 0) {
        return json!({ "ok": false, "error": "depth", "notes": [] });
    }
    let mut c = Checker { notes: Vec::new() };
    let model = obj_of(&mut c, m.get("model"), "model");
    let model_file = model.as_ref().and_then(|mo| c.path(mo.get("file"), "model.file"));
    let Some(model_file) = model_file else {
        return json!({ "ok": false, "error": "model", "notes": c.notes });
    };
    let model = model.unwrap_or_default();
    let g = opt_obj(&mut c, m.get("generator"), "generator");
    let host = opt_obj(&mut c, g.get("host"), "generator.host");
    let pr = opt_obj(&mut c, m.get("project"), "project");
    let mut out = serde_json::Map::new();
    out.insert("format".into(), Value::from(BUNDLE_FORMAT));
    out.insert("version".into(), Value::from(BUNDLE_VERSION));

    let mut gen_map = serde_json::Map::new();
    put(&mut gen_map, "name", c.str_(g.get("name"), "generator.name", MAX_NAME));
    put(&mut gen_map, "version", c.str_(g.get("version"), "generator.version", 40));
    let mut h = serde_json::Map::new();
    put(&mut h, "program", c.str_(host.get("program"), "generator.host.program", 80));
    put(&mut h, "version", c.str_(host.get("version"), "generator.host.version", 40));
    put(&mut h, "build", c.str_(host.get("build"), "generator.host.build", 40));
    put(&mut h, "language", c.str_(host.get("language"), "generator.host.language", 20));
    put(&mut gen_map, "host", Some(Value::Object(h)));
    out.insert("generator".into(), Value::Object(gen_map));

    let mut pj = serde_json::Map::new();
    put(&mut pj, "name", c.str_(pr.get("name"), "project.name", MAX_NAME));
    put(&mut pj, "file", c.str_(pr.get("file"), "project.file", MAX_NAME));
    put(&mut pj, "kind", c.one_of(pr.get("kind"), &PROJECT_KINDS, "project.kind", None).map(Value::from));
    put(&mut pj, "exported_at", c.str_(pr.get("exported_at"), "project.exported_at", 40));
    out.insert("project".into(), Value::Object(pj));

    let mut mo = serde_json::Map::new();
    mo.insert("file".into(), model_file);
    put(&mut mo, "schema", c.str_(model.get("schema"), "model.schema", 40));
    put(&mut mo, "translator", c.str_(model.get("translator"), "model.translator", MAX_NAME));
    put(&mut mo, "guids", c.str_(model.get("guids"), "model.guids", 40));
    out.insert("model".into(), Value::Object(mo));

    // stories
    let stories_in = c.arr(m.get("stories"), "stories", 1000);
    let mut stories: Vec<Value> = Vec::new();
    for (i, s) in stories_in.iter().enumerate() {
        let w = format!("stories[{i}]");
        let Some(o) = obj_of(&mut c, Some(s), &w) else { continue };
        let index = c.num(o.get("index"), &format!("{w}.index"), -1000.0, 1000.0);
        let Some(index) = index.filter(|x| x.fract() == 0.0) else {
            c.note(&format!("{w}.index"), "number");
            continue;
        };
        let mut so = serde_json::Map::new();
        so.insert("index".into(), Value::from(index));
        put(&mut so, "name", c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME).or(Some(Value::from(""))));
        put(&mut so, "elevation", c.num(o.get("elevation"), &format!("{w}.elevation"), -1e9, 1e9).map(Value::from));
        put(&mut so, "ifc", c.str_(o.get("ifc"), &format!("{w}.ifc"), 64));
        stories.push(Value::Object(so));
    }
    out.insert("stories".into(), Value::Array(stories));

    // views
    let views_in = c.arr(m.get("views"), "views", MAX_VIEWS);
    let mut views: Vec<Value> = Vec::new();
    let mut view_meta: Vec<(usize, Option<f64>, Option<String>)> = Vec::new(); // _i, story, layer_combination
    for (i, v) in views_in.iter().enumerate() {
        let w = format!("views[{i}]");
        let Some(o) = obj_of(&mut c, Some(v), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let name = match name {
            Some(n) if !n.as_str().unwrap_or("").is_empty() => n,
            _ => {
                c.note(&format!("{w}.name"), "missing");
                continue;
            }
        };
        let z = obj_of(&mut c, o.get("zoom"), &format!("{w}.zoom"));
        let zoom = z.and_then(|zo| {
            let vals: Vec<Option<f64>> =
                ["x0", "y0", "x1", "y1"].iter().map(|k| c.num(zo.get(*k), &format!("{w}.zoom.{k}"), -1e9, 1e9)).collect();
            if vals.iter().all(Option::is_some) {
                Some(json!({ "x0": vals[0], "y0": vals[1], "x1": vals[2], "y1": vals[3] }))
            } else {
                None
            }
        });
        let story = c.num(o.get("story"), &format!("{w}.story"), -1000.0, 1000.0);
        let mut vo = serde_json::Map::new();
        put(&mut vo, "id", c.str_(o.get("id"), &format!("{w}.id"), 64).or(Some(Value::from(format!("view-{}", i + 1)))));
        vo.insert("name".into(), name);
        vo.insert("path".into(), Value::Array(c.strs(o.get("path"), &format!("{w}.path"), 64)));
        put(&mut vo, "kind", c.one_of(o.get("kind"), &KINDS, &format!("{w}.kind"), Some("other")).map(Value::from));
        put(&mut vo, "story", story.filter(|x| x.fract() == 0.0).map(Value::from));
        put(&mut vo, "scale", c.num(o.get("scale"), &format!("{w}.scale"), 0.0001, 1e6).map(Value::from));
        for k in [
            "layer_combination",
            "model_view_options",
            "pen_set",
            "structure_display",
            "dimension_style",
            "renovation_filter",
            "graphic_override",
        ] {
            put(&mut vo, k, c.str_(o.get(k), &format!("{w}.{k}"), MAX_NAME));
        }
        put(&mut vo, "zoom", zoom);
        put(&mut vo, "file", c.path(o.get("file"), &format!("{w}.file")));
        vo.insert("_i".into(), Value::from(i));
        let lc = vo.get("layer_combination").and_then(Value::as_str).map(str::to_string);
        view_meta.push((i, story.filter(|x| x.fract() == 0.0), lc));
        views.push(Value::Object(vo));
    }
    out.insert("views".into(), Value::Array(views));

    // layouts
    let layouts_in = c.arr(m.get("layouts"), "layouts", MAX_VIEWS);
    let mut layouts: Vec<Value> = Vec::new();
    for (i, l) in layouts_in.iter().enumerate() {
        let w = format!("layouts[{i}]");
        let Some(o) = obj_of(&mut c, Some(l), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let name = match name {
            Some(n) if !n.as_str().unwrap_or("").is_empty() => n,
            _ => {
                c.note(&format!("{w}.name"), "missing");
                continue;
            }
        };
        let page = c.num(o.get("pdf_page"), &format!("{w}.pdf_page"), 1.0, 100000.0);
        let mut lo = serde_json::Map::new();
        put(&mut lo, "id", c.str_(o.get("id"), &format!("{w}.id"), 64).or(Some(Value::from(format!("layout-{}", i + 1)))));
        lo.insert("name".into(), name);
        put(&mut lo, "number", c.str_(o.get("number"), &format!("{w}.number"), 80));
        lo.insert("path".into(), Value::Array(c.strs(o.get("path"), &format!("{w}.path"), 64)));
        put(&mut lo, "master", c.str_(o.get("master"), &format!("{w}.master"), MAX_NAME));
        put(&mut lo, "size", c.size(o.get("size"), &format!("{w}.size")));
        put(&mut lo, "pdf", c.path(o.get("pdf"), &format!("{w}.pdf")));
        put(&mut lo, "pdf_page", page.filter(|x| x.fract() == 0.0).map(Value::from));
        put(&mut lo, "dwg", c.path(o.get("dwg"), &format!("{w}.dwg")));
        lo.insert("_i".into(), Value::from(i));
        let drawings_in = c.arr(o.get("drawings"), &format!("{w}.drawings"), 500);
        let mut drawings: Vec<Value> = Vec::new();
        for (j, d) in drawings_in.iter().enumerate() {
            let wd = format!("{w}.drawings[{j}]");
            let Some(od) = obj_of(&mut c, Some(d), &wd) else { continue };
            let mut do_ = serde_json::Map::new();
            put(&mut do_, "name", c.str_(od.get("name"), &format!("{wd}.name"), MAX_NAME).or(Some(Value::from(""))));
            put(&mut do_, "view", c.str_(od.get("view"), &format!("{wd}.view"), 64));
            put(&mut do_, "scale", c.num(od.get("scale"), &format!("{wd}.scale"), 0.0001, 1e6).map(Value::from));
            put(&mut do_, "x", c.num(od.get("x"), &format!("{wd}.x"), -1e9, 1e9).map(Value::from));
            put(&mut do_, "y", c.num(od.get("y"), &format!("{wd}.y"), -1e9, 1e9).map(Value::from));
            put(&mut do_, "w", c.num(od.get("w"), &format!("{wd}.w"), 0.0, 1e9).map(Value::from));
            put(&mut do_, "h", c.num(od.get("h"), &format!("{wd}.h"), 0.0, 1e9).map(Value::from));
            drawings.push(Value::Object(do_));
        }
        lo.insert("drawings".into(), Value::Array(drawings));
        layouts.push(Value::Object(lo));
    }
    out.insert("layouts".into(), Value::Array(layouts));

    // masters
    let masters_in = c.arr(m.get("masters"), "masters", 1000);
    let mut masters: Vec<Value> = Vec::new();
    for (i, x) in masters_in.iter().enumerate() {
        let w = format!("masters[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let mut mo = serde_json::Map::new();
        put(&mut mo, "id", c.str_(o.get("id"), &format!("{w}.id"), 64));
        mo.insert("name".into(), name);
        put(&mut mo, "size", c.size(o.get("size"), &format!("{w}.size")));
        masters.push(Value::Object(mo));
    }
    out.insert("masters".into(), Value::Array(masters));

    // numbering
    if let Some(nb) = obj_of(&mut c, m.get("numbering"), "numbering") {
        let mut nbo = serde_json::Map::new();
        put(&mut nbo, "layouts", c.str_(nb.get("layouts"), "numbering.layouts", 80));
        put(&mut nbo, "prefix", c.str_(nb.get("prefix"), "numbering.prefix", 40));
        out.insert("numbering".into(), Value::Object(nbo));
    }

    // properties
    let props = opt_obj(&mut c, m.get("properties"), "properties");
    let groups_in = c.arr(props.get("groups"), "properties.groups", MAX_ROWS);
    let mut groups: Vec<Value> = Vec::new();
    for (i, x) in groups_in.iter().enumerate() {
        let w = format!("properties.groups[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let mut go = serde_json::Map::new();
        go.insert("id".into(), c.str_(o.get("id"), &format!("{w}.id"), 64).unwrap_or_else(|| name.clone()));
        go.insert("name".into(), name);
        groups.push(Value::Object(go));
    }
    let defs_in = c.arr(props.get("definitions"), "properties.definitions", MAX_ROWS);
    let mut defs: Vec<Value> = Vec::new();
    for (i, x) in defs_in.iter().enumerate() {
        let w = format!("properties.definitions[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let ifc = obj_of(&mut c, o.get("ifc"), &format!("{w}.ifc"));
        let dflt = match o.get("default") {
            Some(Value::Number(_)) => c.num(o.get("default"), &format!("{w}.default"), -1e9, 1e9).map(Value::from),
            Some(Value::Bool(b)) => Some(Value::from(*b)),
            Some(v) => c.str_(Some(v), &format!("{w}.default"), MAX_STR),
            None => None,
        };
        let mut do_ = serde_json::Map::new();
        do_.insert("id".into(), c.str_(o.get("id"), &format!("{w}.id"), 64).unwrap_or_else(|| name.clone()));
        put(&mut do_, "group", c.str_(o.get("group"), &format!("{w}.group"), 64));
        do_.insert("name".into(), name);
        put(&mut do_, "type", c.one_of(o.get("type"), &PTYPES, &format!("{w}.type"), Some("string")).map(Value::from));
        put(&mut do_, "unit", c.str_(o.get("unit"), &format!("{w}.unit"), 40));
        put(&mut do_, "values", Some(Value::Array(c.strs(o.get("values"), &format!("{w}.values"), 1000))));
        put(&mut do_, "default", dflt);
        put(&mut do_, "description", c.str_(o.get("description"), &format!("{w}.description"), MAX_STR));
        put(&mut do_, "classifications", Some(Value::Array(c.strs(o.get("classifications"), &format!("{w}.classifications"), 5000))));
        put(
            &mut do_,
            "ifc",
            ifc.map(|io| {
                let mut im = serde_json::Map::new();
                put(&mut im, "pset", c.str_(io.get("pset"), &format!("{w}.ifc.pset"), MAX_NAME));
                put(&mut im, "name", c.str_(io.get("name"), &format!("{w}.ifc.name"), MAX_NAME));
                Value::Object(im)
            }),
        );
        defs.push(Value::Object(do_));
    }
    let mut pout = serde_json::Map::new();
    pout.insert("groups".into(), Value::Array(groups));
    pout.insert("definitions".into(), Value::Array(defs));
    out.insert("properties".into(), Value::Object(pout));

    // classifications (with nested items)
    fn items(c: &mut Checker, list: Option<&Value>, w: &str, d: i32) -> Vec<Value> {
        let arr = c.arr(list, w, 5000);
        let mut out: Vec<Value> = Vec::new();
        for (i, x) in arr.iter().enumerate() {
            let wi = format!("{w}[{i}]");
            let Some(o) = obj_of(c, Some(x), &wi) else { continue };
            if d > 12 {
                continue;
            }
            let mut m = serde_json::Map::new();
            put(&mut m, "id", c.str_(o.get("id"), &format!("{wi}.id"), 64));
            put(&mut m, "code", c.str_(o.get("code"), &format!("{wi}.code"), 120).or(Some(Value::from(""))));
            put(&mut m, "name", c.str_(o.get("name"), &format!("{wi}.name"), MAX_NAME).or(Some(Value::from(""))));
            let children = items(c, o.get("children"), &format!("{wi}.children"), d + 1);
            m.insert("children".into(), Value::Array(children));
            out.push(Value::Object(m));
        }
        out
    }
    let cls_in = c.arr(m.get("classifications"), "classifications", 100);
    let mut cls: Vec<Value> = Vec::new();
    for (i, x) in cls_in.iter().enumerate() {
        let w = format!("classifications[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let mut co = serde_json::Map::new();
        put(&mut co, "id", c.str_(o.get("id"), &format!("{w}.id"), 64));
        co.insert("name".into(), name);
        put(&mut co, "version", c.str_(o.get("version"), &format!("{w}.version"), 40));
        put(&mut co, "source", c.str_(o.get("source"), &format!("{w}.source"), MAX_STR));
        co.insert("items".into(), Value::Array(items(&mut c, o.get("items"), &format!("{w}.items"), 0)));
        cls.push(Value::Object(co));
    }
    out.insert("classifications".into(), Value::Array(cls));

    // standards
    let st = opt_obj(&mut c, m.get("standards"), "standards");
    let layer_state = |c: &mut Checker, o: &serde_json::Map<String, Value>, w: &str| -> serde_json::Map<String, Value> {
        let mut m = serde_json::Map::new();
        put(&mut m, "hidden", c.bool_(o.get("hidden"), &format!("{w}.hidden")).map(Value::from));
        put(&mut m, "locked", c.bool_(o.get("locked"), &format!("{w}.locked")).map(Value::from));
        put(&mut m, "wireframe", c.bool_(o.get("wireframe"), &format!("{w}.wireframe")).map(Value::from));
        m
    };
    let mut std_out = serde_json::Map::new();
    // layers
    let layers_in = c.arr(st.get("layers"), "standards.layers", MAX_ROWS);
    let mut layers: Vec<Value> = Vec::new();
    for (i, x) in layers_in.iter().enumerate() {
        let w = format!("standards.layers[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let mut lo = serde_json::Map::new();
        lo.insert("name".into(), name);
        for (k, v) in layer_state(&mut c, &o, &w) {
            lo.insert(k, v);
        }
        put(&mut lo, "group", c.num(o.get("group"), &format!("{w}.group"), 0.0, 1e6).map(Value::from));
        layers.push(Value::Object(lo));
    }
    std_out.insert("layers".into(), Value::Array(layers));
    // layer_combinations
    let lcs_in = c.arr(st.get("layer_combinations"), "standards.layer_combinations", 1000);
    let mut lcs: Vec<Value> = Vec::new();
    for (i, x) in lcs_in.iter().enumerate() {
        let w = format!("standards.layer_combinations[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let ls = opt_obj(&mut c, o.get("layers"), &format!("{w}.layers"));
        let mut lmap = serde_json::Map::new();
        for (k, v) in ls.iter().take(MAX_ROWS) {
            let kk = c.str_(Some(&Value::from(k.clone())), &format!("{w}.layers"), MAX_NAME);
            let ov = obj_of(&mut c, Some(v), &format!("{w}.layers.{}", kk.as_ref().and_then(Value::as_str).unwrap_or("")));
            if let (Some(Value::String(kk_s)), Some(ov)) = (kk, ov) {
                lmap.insert(kk_s.clone(), Value::Object(layer_state(&mut c, &ov, &format!("{w}.layers.{kk_s}"))));
            }
        }
        let mut lc = serde_json::Map::new();
        lc.insert("name".into(), name);
        lc.insert("layers".into(), Value::Object(lmap));
        lcs.push(Value::Object(lc));
    }
    std_out.insert("layer_combinations".into(), Value::Array(lcs));
    // pen_sets
    let ps_in = c.arr(st.get("pen_sets"), "standards.pen_sets", 200);
    let mut pss: Vec<Value> = Vec::new();
    for (i, x) in ps_in.iter().enumerate() {
        let w = format!("standards.pen_sets[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let pens_in = c.arr(o.get("pens"), &format!("{w}.pens"), 255);
        let mut pens: Vec<Value> = Vec::new();
        for (j, p) in pens_in.iter().enumerate() {
            let wp = format!("{w}.pens[{j}]");
            let Some(op) = obj_of(&mut c, Some(p), &wp) else { continue };
            let index = c.num(op.get("index"), &format!("{wp}.index"), 1.0, 255.0);
            let Some(index) = index.filter(|x| x.fract() == 0.0) else { continue };
            let mut pm = serde_json::Map::new();
            pm.insert("index".into(), Value::from(index));
            put(&mut pm, "color", c.color(op.get("color"), &format!("{wp}.color")));
            put(&mut pm, "weight", c.num(op.get("weight"), &format!("{wp}.weight"), 0.0, 50.0).map(Value::from));
            pens.push(Value::Object(pm));
        }
        let mut pso = serde_json::Map::new();
        pso.insert("name".into(), name);
        pso.insert("pens".into(), Value::Array(pens));
        pss.push(Value::Object(pso));
    }
    std_out.insert("pen_sets".into(), Value::Array(pss));
    // line_types
    let lt_in = c.arr(st.get("line_types"), "standards.line_types", 2000);
    let mut lts: Vec<Value> = Vec::new();
    for (i, x) in lt_in.iter().enumerate() {
        let w = format!("standards.line_types[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let pat_in = c.arr(o.get("pattern"), &format!("{w}.pattern"), 64);
        let pat: Vec<Option<f64>> =
            pat_in.iter().enumerate().map(|(j, v)| c.num(Some(v), &format!("{w}.pattern[{j}]"), 0.0, 1000.0)).collect();
        let all_ok = pat.iter().all(Option::is_some);
        let mut ltm = serde_json::Map::new();
        ltm.insert("name".into(), name);
        put(&mut ltm, "kind", c.one_of(o.get("kind"), &LT_KINDS, &format!("{w}.kind"), Some("solid")).map(Value::from));
        if all_ok {
            ltm.insert("pattern".into(), Value::Array(pat.into_iter().filter_map(|v| v.map(Value::from)).collect()));
        }
        lts.push(Value::Object(ltm));
    }
    std_out.insert("line_types".into(), Value::Array(lts));
    // fills
    let fills_in = c.arr(st.get("fills"), "standards.fills", 2000);
    let mut fills: Vec<Value> = Vec::new();
    for (i, x) in fills_in.iter().enumerate() {
        let w = format!("standards.fills[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let mut fm = serde_json::Map::new();
        fm.insert("name".into(), name);
        fm.insert(
            "kind".into(),
            Value::from(c.one_of(o.get("kind"), &FILL_KINDS, &format!("{w}.kind"), Some("other")).unwrap_or_else(|| "other".into())),
        );
        fills.push(Value::Object(fm));
    }
    std_out.insert("fills".into(), Value::Array(fills));
    // surfaces
    let surfs_in = c.arr(st.get("surfaces"), "standards.surfaces", 5000);
    let mut surfs: Vec<Value> = Vec::new();
    for (i, x) in surfs_in.iter().enumerate() {
        let w = format!("standards.surfaces[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let mut sm = serde_json::Map::new();
        sm.insert("name".into(), name);
        put(&mut sm, "color", c.color(o.get("color"), &format!("{w}.color")));
        put(&mut sm, "transparency", c.num(o.get("transparency"), &format!("{w}.transparency"), 0.0, 100.0).map(Value::from));
        surfs.push(Value::Object(sm));
    }
    std_out.insert("surfaces".into(), Value::Array(surfs));
    // composites
    let comp_in = c.arr(st.get("composites"), "standards.composites", 5000);
    let mut comps: Vec<Value> = Vec::new();
    for (i, x) in comp_in.iter().enumerate() {
        let w = format!("standards.composites[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let skins_in = c.arr(o.get("skins"), &format!("{w}.skins"), 64);
        let mut skins: Vec<Value> = Vec::new();
        for (j, s) in skins_in.iter().enumerate() {
            let ws = format!("{w}.skins[{j}]");
            let Some(os) = obj_of(&mut c, Some(s), &ws) else { continue };
            let mut skm = serde_json::Map::new();
            put(&mut skm, "material", c.str_(os.get("material"), &format!("{ws}.material"), MAX_NAME));
            put(&mut skm, "thickness", c.num(os.get("thickness"), &format!("{ws}.thickness"), 0.0, 100.0).map(Value::from));
            put(&mut skm, "core", c.bool_(os.get("core"), &format!("{ws}.core")).map(Value::from));
            skins.push(Value::Object(skm));
        }
        let mut cm = serde_json::Map::new();
        cm.insert("name".into(), name);
        cm.insert("skins".into(), Value::Array(skins));
        comps.push(Value::Object(cm));
    }
    std_out.insert("composites".into(), Value::Array(comps));
    // materials
    let mats_in = c.arr(st.get("materials"), "standards.materials", 5000);
    let mut mats: Vec<Value> = Vec::new();
    for (i, x) in mats_in.iter().enumerate() {
        let w = format!("standards.materials[{i}]");
        let Some(o) = obj_of(&mut c, Some(x), &w) else { continue };
        let name = c.str_(o.get("name"), &format!("{w}.name"), MAX_NAME);
        let Some(name) = name.filter(|n| !n.as_str().unwrap_or("").is_empty()) else { continue };
        let mut mm = serde_json::Map::new();
        mm.insert("name".into(), name);
        put(&mut mm, "fill", c.str_(o.get("fill"), &format!("{w}.fill"), MAX_NAME));
        put(&mut mm, "surface", c.str_(o.get("surface"), &format!("{w}.surface"), MAX_NAME));
        mats.push(Value::Object(mm));
    }
    std_out.insert("materials".into(), Value::Array(mats));
    out.insert("standards".into(), Value::Object(std_out));

    // notes
    let notes_in = c.arr(m.get("notes"), "notes", 500);
    let mut note_list: Vec<Value> = Vec::new();
    for (i, s) in notes_in.iter().enumerate() {
        if let Some(x) = c.str_(Some(s), &format!("notes[{i}]"), 1000) {
            note_list.push(x);
        }
    }
    out.insert("notes".into(), Value::Array(note_list));

    // cross references
    let story_ix: Vec<f64> = out
        .get("stories")
        .and_then(Value::as_array)
        .map_or(Vec::new(), |l| l.iter().filter_map(|s| s.get("index").and_then(Value::as_f64)).collect());
    let view_ids: Vec<String> = out
        .get("views")
        .and_then(Value::as_array)
        .map_or(Vec::new(), |l| l.iter().filter_map(|v| v.get("id").and_then(Value::as_str)).map(str::to_string).collect());
    let lc_names: Vec<String> = out
        .get("standards")
        .and_then(|s| s.get("layer_combinations"))
        .and_then(Value::as_array)
        .map_or(Vec::new(), |l| l.iter().filter_map(|x| x.get("name").and_then(Value::as_str)).map(str::to_string).collect());
    let stories_nonempty = out.get("stories").and_then(Value::as_array).is_some_and(|l| !l.is_empty());
    for (idx, story, lc) in &view_meta {
        if let Some(st) = story
            && stories_nonempty
            && !story_ix.iter().any(|x| x == st)
        {
            c.note(&format!("views[{idx}].story"), "unknown");
        }
        if let Some(l) = lc
            && !l.is_empty()
            && !lc_names.is_empty()
            && !lc_names.iter().any(|x| x == l)
        {
            c.note(&format!("views[{idx}].layer_combination"), "unknown");
        }
    }
    if let Some(layouts) = out.get("layouts").and_then(Value::as_array).cloned() {
        for (i, l) in layouts.iter().enumerate() {
            let orig = l.get("_i").and_then(Value::as_u64).unwrap_or(i as u64);
            if let Some(drawings) = l.get("drawings").and_then(Value::as_array) {
                for (j, d) in drawings.iter().enumerate() {
                    if let Some(view) = d.get("view").and_then(Value::as_str).filter(|v| !v.is_empty())
                        && !view_ids.iter().any(|x| x == view)
                    {
                        c.note(&format!("layouts[{orig}].drawings[{j}].view"), "unknown");
                    }
                }
            }
        }
    }
    // drop the _i markers
    let clean_list = |list: Option<&mut Value>| {
        if let Some(Value::Array(a)) = list {
            for x in a.iter_mut() {
                if let Some(o) = x.as_object_mut() {
                    o.remove("_i");
                }
            }
        }
    };
    clean_list(out.get_mut("views"));
    clean_list(out.get_mut("layouts"));

    let mut res = serde_json::Map::new();
    res.insert("ok".into(), Value::Bool(true));
    res.insert("manifest".into(), Value::Object(out));
    res.insert("notes".into(), Value::Array(c.notes));
    Value::Object(res)
}

/// `readManifest(text)`: the text is size-checked and parsed first.
pub fn read_manifest_text(text: &str) -> Value {
    if crate::js::len16(text) > MAX_MANIFEST {
        return json!({ "ok": false, "error": "toolarge", "notes": [] });
    }
    match serde_json::from_str::<Value>(text) {
        Ok(v) => read_manifest(&v),
        Err(_) => json!({ "ok": false, "error": "json", "notes": [] }),
    }
}

/// `openBundle(input)`: open a bundle → { index, manifest, notes, missing [paths the manifest names but the zip lacks],
/// skipped }. Errors carry the code: notzip, zip64, broken, toomany, nomanifest, json, format, version, depth, model,
/// nomodel (with the entry), missing, encrypted, toolarge, method.
pub struct OpenedBundle {
    pub index: crate::bundle_zip::ZipIndex,
    pub manifest: Value,
    pub notes: Vec<Value>,
    pub missing: Vec<String>,
    pub skipped: Vec<String>,
}

pub fn open_bundle(bytes: &[u8]) -> Result<OpenedBundle, Value> {
    let err = |code: &str| json!({ "code": code });
    let index = crate::bundle_zip::ZipIndex::open(bytes).map_err(err)?;
    if !is_bundle(&|p: &str| index.has(p)) {
        return Err(err("nomanifest"));
    }
    let text = index.read("manifest.json", MAX_MANIFEST as f64).map_err(err)?;
    let r = read_manifest_text(&String::from_utf8_lossy(&text));
    if r.get("ok") != Some(&Value::Bool(true)) {
        let code = r.get("error").and_then(Value::as_str).unwrap_or("error").to_string();
        return Err(json!({ "code": code }));
    }
    let manifest = r.get("manifest").cloned().unwrap_or(Value::Null);
    let model_file = manifest.get("model").and_then(|m| m.get("file")).and_then(Value::as_str).unwrap_or("").to_string();
    if !index.has(&model_file) {
        return Err(json!({ "code": "nomodel", "entry": model_file }));
    }
    let mut missing: Vec<String> = Vec::new();
    {
        let mut want = |p: Option<&str>| {
            if let Some(p) = p.filter(|p| !p.is_empty())
                && !index.has(p)
                && !missing.iter().any(|x| x == p)
            {
                missing.push(p.to_string());
            }
        };
        for v in manifest.get("views").and_then(Value::as_array).cloned().unwrap_or_default() {
            want(v.get("file").and_then(Value::as_str));
        }
        for l in manifest.get("layouts").and_then(Value::as_array).cloned().unwrap_or_default() {
            want(l.get("pdf").and_then(Value::as_str));
            want(l.get("dwg").and_then(Value::as_str));
        }
    }
    let skipped = index.skipped.clone();
    Ok(OpenedBundle { index, manifest, notes: r.get("notes").and_then(Value::as_array).cloned().unwrap_or_default(), missing, skipped })
}
