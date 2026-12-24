//! cam-materials.js — cutting materials of the person's own (DOM-free; 0.16 MW.1038): the record `{name, base, vc
//! (m/min), fzk, fzMin, fzMax (mm/tooth), drillVc (× vc), frk (mm/rev per mm), note}`, its reader [`read_material`] (out
//! of range or no name → None; never a silent fix), the copy of a ready material [`new_material`], the speeds' record
//! [`material_of`], the labels ([`is_own`], [`material_label`], [`same_material`]), the library file
//! ([`export_materials`], [`read_materials`], [`merge_materials`]) and the saved table over a [`Storage`] callback
//! ([`saved_materials`], [`save_material`], [`save_materials`], [`remove_material`]) under `partcraft.cutmaterials`.
//! The part slice of PAR-003 (the record reader) landed in PAR-003; the library and saved halves in PAR-006.

use crate::cam_tools::{MATERIALS, Storage, materials_json};
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;

/// The cutting-material file format.
pub const CUTMAT_FORMAT: &str = "partcraft-cutting-materials";
pub const CUTMAT_VERSION: usize = 1;
pub const CUTMAT_MAX: usize = 200;
pub const CUTMAT_BYTES: usize = 1_000_000;
pub const CUTMAT_KEY: &str = "partcraft.cutmaterials";
/// The numeric fields, in record order, and their ranges.
pub const CUTMAT_NUM_KEYS: [(&str, f64, f64); 6] = [
    ("vc", 1.0, 2000.0),
    ("fzk", 0.0001, 0.1),
    ("fzMin", 0.0005, 2.0),
    ("fzMax", 0.0005, 2.0),
    ("drillVc", 0.05, 2.0),
    ("frk", 0.001, 0.2),
];

fn clean(v: Option<&Value>, n: usize) -> String {
    js::slice16(js::trim(&js::strip_ctrl(&js::str_of(v))), n)
}
fn clean_str(s: &str, n: usize) -> String {
    js::slice16(js::trim(&js::strip_ctrl(s)), n)
}

/// `readMaterial(j)`: one record, checked (out of range or no name → None).
pub fn read_material(j: Option<&Value>) -> Option<Value> {
    let j = j.filter(|v| v.is_object())?;
    let name = clean(j.get("name"), 60);
    let base = j.get("base").and_then(Value::as_str)?;
    if name.is_empty() || !MATERIALS.iter().any(|m| m.key == base) {
        return None;
    }
    let mut out = jv::obj(vec![("name", name.into()), ("base", base.into())]);
    let mut vals: Vec<(String, f64)> = Vec::new();
    for (k, lo, hi) in CUTMAT_NUM_KEYS {
        let v = j.get(k).and_then(|x| jv::as_num(Some(x))).filter(|x| x.is_finite() && *x >= lo && *x <= hi)?;
        vals.push((k.to_string(), v));
    }
    for (k, v) in &vals {
        jv::set(&mut out, k, jv::num(*v));
    }
    let fz_min = vals.iter().find(|(k, _)| k == "fzMin").map(|(_, v)| *v).unwrap_or(0.0);
    let fz_max = vals.iter().find(|(k, _)| k == "fzMax").map(|(_, v)| *v).unwrap_or(0.0);
    if fz_min > fz_max {
        return None;
    }
    jv::set(&mut out, "note", clean(j.get("note"), 200).into());
    Some(out)
}

/// `MATERIALS[key]` as data (`{label, vc, fzk, fzMin, fzMax, drillVc, frk}`); an unknown key is aluminum, as the JS's
/// `MATERIALS[...] || MATERIALS.aluminum` is.
fn ready_material(key: Option<&str>) -> Value {
    let all = materials_json();
    if let Some(k) = key {
        if let Some(v) = all.get(k) {
            return v.clone();
        }
    }
    all.get("aluminum").cloned().unwrap_or(Value::Null)
}

/// `newMaterial(base = 'aluminum', name = '', taken = [])`: a copy of a ready material as a record, a free name when
/// `taken` lists the names in use.
pub fn new_material(base: Option<&str>, name: &str, taken: &[String]) -> Value {
    let key = base.filter(|b| MATERIALS.iter().any(|m| m.key == *b)).unwrap_or("aluminum");
    let def = MATERIALS.iter().find(|m| m.key == key).copied().unwrap_or(MATERIALS[0]);
    let label = t(def.label_key, &[]);
    let mut n = clean_str(name, 60);
    if n.is_empty() {
        n = clean_str(&t("mfg.cutmat.new_name", &[("name", F::S(label))]), 60);
    }
    let stem = n.clone();
    let mut k = 2usize;
    while taken.iter().any(|x| *x == n) {
        n = format!("{} {}", clean_str(&stem, 54), k);
        k += 1;
    }
    let mut out = jv::obj(vec![("name", n.into()), ("base", key.into())]);
    for (k, v) in
        [("vc", def.vc), ("fzk", def.fzk), ("fzMin", def.fz_min), ("fzMax", def.fz_max), ("drillVc", def.drill_vc), ("frk", def.frk)]
    {
        jv::set(&mut out, k, jv::num(v));
    }
    jv::set(&mut out, "note", "".into());
    out
}

/// `materialOf(setup)`: the record the speeds use — the part's own copy when it reads, else the ready material.
pub fn material_of(setup: Option<&Value>) -> Value {
    let own = setup.and_then(|s| s.get("materialOwn")).filter(|v| jv::truthy(Some(v))).and_then(|v| read_material(Some(v)));
    if let Some(own) = own {
        return own;
    }
    let key = setup.and_then(|s| s.get("material")).and_then(|v| match v {
        Value::String(s) => Some(s.as_str()),
        _ => None,
    });
    ready_material(key)
}

/// `isOwn(m)`: a record of the person's own (both `name` and `base` are strings).
pub fn is_own(m: Option<&Value>) -> bool {
    m.is_some_and(|m| m.get("name").is_some_and(Value::is_string) && m.get("base").is_some_and(Value::is_string))
}

/// `materialLabel(m)`: the person's own name, or the ready material's (translated) label.
pub fn material_label(m: Option<&Value>) -> String {
    let Some(m) = m else { return String::new() };
    if is_own(Some(m)) {
        m.get("name").map(|v| js::str_of(Some(v))).unwrap_or_default()
    } else {
        m.get("label").map(|v| js::str_of(Some(v))).unwrap_or_default()
    }
}

/// `sameMaterial(a, b)`: the same name, base, the six numbers and the note.
pub fn same_material(a: Option<&Value>, b: Option<&Value>) -> bool {
    let (Some(a), Some(b)) = (a.filter(|v| jv::truthy(Some(v))), b.filter(|v| jv::truthy(Some(v)))) else {
        return false;
    };
    let get = |v: &Value, k: &str| v.get(k).cloned().unwrap_or(Value::Null);
    if !jv::strict_eq(Some(&get(a, "name")), Some(&get(b, "name"))) || !jv::strict_eq(Some(&get(a, "base")), Some(&get(b, "base"))) {
        return false;
    }
    for (k, _, _) in CUTMAT_NUM_KEYS {
        if !jv::strict_eq(Some(&get(a, k)), Some(&get(b, k))) {
            return false;
        }
    }
    let note = |v: &Value| match v.get("note") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => String::new(),
        Some(Value::String(s)) if s.is_empty() => String::new(),
        Some(x) => js::str_of(Some(x)),
    };
    note(a) == note(b)
}

/// `exportMaterials(list, name = '')`: the library file as text.
pub fn export_materials(list: &[Value], name: &str) -> String {
    let materials: Vec<Value> = list.iter().filter_map(|m| read_material(Some(m))).collect();
    let doc = jv::obj(vec![
        ("format", CUTMAT_FORMAT.into()),
        ("version", jv::unum(CUTMAT_VERSION)),
        ("name", clean_str(name, 80).into()),
        ("materials", Value::Array(materials)),
    ]);
    let mut text = jv::stringify_pretty(&doc, 1);
    text.push('\n');
    text
}

/// The JS `v > n` for a version field (a number, a numeric string, a truthy/falsy scalar; anything else is not
/// greater).
fn gt_num(v: Option<&Value>, n: f64) -> bool {
    match v {
        Some(Value::Number(x)) => x.as_f64().is_some_and(|x| x > n),
        Some(Value::String(s)) => js::str_num(s) > n,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)) > n,
        Some(Value::Array(a)) if a.len() == 1 => gt_num(a.first(), n),
        None | Some(Value::Null) | Some(Value::Array(_)) | Some(Value::Object(_)) => false,
    }
}

/// `readMaterials(src)`: a file (JSON text or an object) → `{list, skipped, cut}`; a file that is not ours, too big or
/// newer is refused in words.
pub fn read_materials(src: &Value) -> Result<Value, String> {
    let j = match src {
        Value::String(s) => {
            if js::len16(s) > CUTMAT_BYTES {
                return Err(t("mfg.cutmat.err.big", &[]));
            }
            jv::parse(s).ok_or_else(|| t("mfg.cutmat.err.json", &[]))?
        }
        other => other.clone(),
    };
    if !j.is_object() || !jv::is_str(j.get("format"), CUTMAT_FORMAT) {
        return Err(t("mfg.cutmat.err.format", &[]));
    }
    let ver = j.get("version");
    if !jv::strict_eq(ver, Some(&jv::unum(CUTMAT_VERSION))) {
        return Err(t(if gt_num(ver, CUTMAT_VERSION as f64) { "mfg.cutmat.err.newer" } else { "mfg.cutmat.err.version" }, &[]));
    }
    let Some(entries) = j.get("materials").and_then(Value::as_array) else { return Err(t("mfg.cutmat.err.list", &[])) };
    let cut = entries.len() > CUTMAT_MAX;
    let mut list: Vec<Value> = Vec::new();
    let mut skipped = 0usize;
    for e in entries.iter().take(CUTMAT_MAX) {
        match read_material(Some(e)) {
            Some(r) => list.push(r),
            None => skipped += 1,
        }
    }
    Ok(jv::obj(vec![("list", Value::Array(list)), ("skipped", jv::unum(skipped)), ("cut", Value::Bool(cut))]))
}

/// `mergeMaterials(existing, incoming)`: a material of the same name replaces the one there → `{materials, added,
/// replaced}`, the list cut at [`CUTMAT_MAX`].
pub fn merge_materials(existing: &[Value], incoming: &[Value]) -> Value {
    let mut out: Vec<Value> = existing.to_vec();
    let mut added: Vec<Value> = Vec::new();
    let mut replaced: Vec<Value> = Vec::new();
    for m in incoming {
        let name = m.get("name").cloned().unwrap_or(Value::Null);
        let found = out.iter().position(|x| jv::strict_eq(x.get("name"), Some(&name)));
        match found {
            Some(i) => {
                out[i] = m.clone();
                replaced.push(m.clone());
            }
            None => {
                out.push(m.clone());
                added.push(m.clone());
            }
        }
    }
    let out: Vec<Value> = out.into_iter().take(CUTMAT_MAX).collect();
    jv::obj(vec![("materials", Value::Array(out)), ("added", Value::Array(added)), ("replaced", Value::Array(replaced))])
}

/// My saved materials (empty where the browser keeps nothing or holds a broken file; never throws).
pub fn saved_materials(storage: Option<&dyn Storage>) -> Vec<Value> {
    let Some(st) = storage else { return Vec::new() };
    let Some(raw) = st.get(CUTMAT_KEY).filter(|r| !r.is_empty()) else { return Vec::new() };
    match read_materials(&Value::String(raw)) {
        Ok(r) => r.get("list").and_then(Value::as_array).cloned().unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}
fn put_materials(list: &[Value], storage: Option<&dyn Storage>) -> bool {
    let Some(st) = storage else { return false };
    st.set(CUTMAT_KEY, &export_materials(list, ""))
}

/// Save a material (`old_name` = the name it had when opened to edit: a rename takes that one out) → true when the
/// browser kept it.
pub fn save_material(rec: Option<&Value>, old_name: &str, storage: Option<&dyn Storage>) -> bool {
    let Some(m) = read_material(rec) else { return false };
    let name = m.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let mut list = saved_materials(storage);
    if !old_name.is_empty() && old_name != name {
        list.retain(|x| x.get("name").and_then(Value::as_str) != Some(old_name));
    }
    let r = merge_materials(&list, &[m]);
    let all = r.get("materials").and_then(Value::as_array).cloned().unwrap_or_default();
    put_materials(&all, storage)
}

/// Save several materials → `{ok, added, replaced}` (counts of the merge).
pub fn save_materials(incoming: &[Value], storage: Option<&dyn Storage>) -> Value {
    let saved = saved_materials(storage);
    let r = merge_materials(&saved, incoming);
    let count = |k: &str| jv::unum(r.get(k).and_then(Value::as_array).map_or(0, Vec::len));
    let ok = put_materials(r.get("materials").and_then(Value::as_array).map_or(&[][..], Vec::as_slice), storage);
    jv::obj(vec![("ok", Value::Bool(ok)), ("added", count("added")), ("replaced", count("replaced"))])
}

/// Take a material out of my saved table.
pub fn remove_material(name: &str, storage: Option<&dyn Storage>) -> bool {
    let mut list = saved_materials(storage);
    let Some(k) = list.iter().position(|x| x.get("name").and_then(Value::as_str) == Some(name)) else { return false };
    list.remove(k);
    put_materials(&list, storage)
}
