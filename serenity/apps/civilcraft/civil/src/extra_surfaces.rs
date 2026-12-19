//! extra-surfaces.js — more than one TIN surface in a project (civilcraft#6): EXTRA named TIN surfaces beside the
//! existing ground (`state.surfaces` metadata, `project.xtins` the triangles kept out of the history).

use crate::i18n::t;
use crate::js::{J, arr, fin, is_integer, slice16, strip_controls, trim, truthy, usize_of};
use crate::re;
use crate::tin::{self, Built};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub const MAX_EXTRA: usize = 24;
pub const MAX_EXTRA_POINTS: usize = 5_000_000;
pub const MAX_TOTAL_POINTS: usize = 10_000_000;
const FROMS: [&str; 3] = ["landxml", "ifc", "grid"];

/// `cleanTin(o, maxPts)` (untrusted file data) → `{ pts, faces }` | null.
pub fn clean_tin(o: Option<&Value>, max_pts: usize) -> Option<Value> {
    let o = o?;
    let pts_v = o.get("pts")?.as_array()?;
    let faces_v = o.get("faces")?.as_array()?;
    let mut pts: Vec<Value> = Vec::new();
    for q in pts_v.iter().take(max_pts) {
        let (Some(x), Some(y), Some(z)) = (fin(q.get("x")), fin(q.get("y")), fin(q.get("z"))) else { return None };
        pts.push(json!({ "x": x, "y": y, "z": z }));
    }
    let n = pts.len();
    let faces: Vec<Value> = faces_v
        .iter()
        .take(10_000_000)
        .filter(|f| {
            f.as_array()
                .is_some_and(|a| a.len() == 3 && a.iter().all(|i| i.as_f64().is_some_and(|x| is_integer(x) && x >= 0.0 && x < n as f64)))
        })
        .map(|f| {
            let idx = |k: usize| f.get(k).and_then(Value::as_f64).and_then(usize_of).unwrap_or(0);
            json!([idx(0), idx(1), idx(2)])
        })
        .collect();
    (pts.len() >= 3 && !faces.is_empty())
        .then(|| json!({ "pts": pts.j(), "faces": faces.iter().map(|f| json!([f[0], f[1], f[2]])).collect::<Vec<_>>() }))
}

/// `compactTin({ pts, faces })`: a read surface whose points may be null (LandXML) → `{ pts, faces }` with no holes.
pub fn compact_tin(v: &Value) -> Value {
    let pts_v = arr(v.get("pts"));
    let mut at: Vec<Option<usize>> = vec![None; pts_v.len()];
    let mut out: Vec<Value> = Vec::new();
    for (i, q) in pts_v.iter().enumerate() {
        if let (Some(x), Some(y), Some(z)) = (fin(q.get("x")), fin(q.get("y")), fin(q.get("z"))) {
            if let Some(slot) = at.get_mut(i) {
                *slot = Some(out.len());
            }
            out.push(json!({ "x": x, "y": y, "z": z }));
        }
    }
    let mut fs: Vec<Value> = Vec::new();
    for f in arr(v.get("faces")) {
        let idx = |k: usize| f.get(k).and_then(Value::as_f64).and_then(usize_of);
        if let (Some(a), Some(b), Some(c)) = (idx(0), idx(1), idx(2))
            && let (Some(Some(na)), Some(Some(nb)), Some(Some(nc))) = (at.get(a), at.get(b), at.get(c))
        {
            fs.push(json!([na, nb, nc]));
        }
    }
    json!({ "pts": out, "faces": fs })
}

/// `cleanSurfaceRef(r)` (untrusted).
pub fn clean_surface_ref(r: Option<&Value>) -> Option<Value> {
    let r = r.filter(|r| r.is_object())?;
    let s = |k: &str, n: usize| -> String {
        match r.get(k) {
            Some(Value::String(x)) => slice16(&crate::js::replace(re!(r"[\u0000-\u001f]"), x, " ", true), n),
            _ => String::new(),
        }
    };
    let file = s("file", 200);
    let name = s("name", 120);
    if file.is_empty() && name.is_empty() {
        return None;
    }
    Some(
        json!({ "file": file, "name": name, "at": s("at", 40), "role": if r.get("role").and_then(Value::as_str) == Some("extra") { "extra" } else { "ground" } }),
    )
}

fn clean_text(v: &str, n: usize) -> String {
    slice16(trim(&strip_controls(v, " ")), n)
}

/// The metadata of one extra surface from its file record (`cleanExtraList` / `stageExtras`).
pub fn meta_of(x: &Value, id: &str, tin: &Value) -> Value {
    let name = clean_text(&crate::js::string_of(x.get("name")), 120);
    let name = if name.is_empty() { t("xs.name.default", &[]) } else { name };
    let mut m = Map::new();
    m.insert("id".into(), Value::String(id.to_string()));
    m.insert("name".into(), Value::String(name));
    if let Some(from) = x.get("from").and_then(Value::as_str).filter(|f| FROMS.contains(f)) {
        m.insert("from".into(), Value::String(from.to_string()));
    }
    if let Some(r) = clean_surface_ref(x.get("ref")) {
        m.insert("ref".into(), r);
    }
    m.insert("show".into(), Value::Bool(x.get("show") != Some(&Value::Bool(false))));
    m.insert("nPts".into(), json!(arr(tin.get("pts")).len()));
    m.insert("nTris".into(), json!(arr(tin.get("faces")).len()));
    Value::Object(m)
}

/// `cleanExtraList(list, nextId)` → (items `{ meta, tin }`, dropped).
pub fn clean_extra_list(list: Option<&Value>, mut next_id: impl FnMut() -> String) -> (Vec<(Value, Value)>, usize) {
    let mut items: Vec<(Value, Value)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut dropped = 0usize;
    let mut total = 0usize;
    for x in arr(list) {
        if !x.is_object() {
            continue;
        }
        if items.len() >= MAX_EXTRA {
            dropped += 1;
            continue;
        }
        let Some(tin) = clean_tin(x.get("tin"), MAX_EXTRA_POINTS) else {
            dropped += 1;
            continue;
        };
        let n = arr(tin.get("pts")).len();
        if total + n > MAX_TOTAL_POINTS {
            dropped += 1;
            continue;
        }
        total += n;
        let id_s = crate::js::string_of(x.get("id"));
        let mut id = if crate::js::test(re!(r"^sf\d{1,16}$"), &id_s) { id_s } else { String::new() };
        if id.is_empty() || seen.contains(&id) {
            loop {
                id = next_id();
                if !seen.contains(&id) {
                    break;
                }
            }
        }
        seen.insert(id.clone());
        let meta = meta_of(x, &id, &tin);
        items.push((meta, tin));
    }
    (items, dropped)
}

/// The file's `surfaces` array (`extraJSON`).
pub fn extra_json_values(state: &Value, xtins: &HashMap<String, Value>) -> Value {
    let out: Vec<Value> = arr(state.get("surfaces"))
        .iter()
        .filter_map(|m| {
            let id = m.get("id").and_then(Value::as_str)?.to_string();
            let tin = xtins.get(&id)?;
            let mut o = Map::new();
            o.insert("id".into(), Value::String(id));
            o.insert("name".into(), m.get("name").cloned().unwrap_or(Value::Null));
            if let Some(f) = m.get("from").filter(|f| truthy(Some(f))) {
                o.insert("from".into(), f.clone());
            }
            if let Some(r) = m.get("ref").filter(|r| truthy(Some(r))) {
                o.insert("ref".into(), r.clone());
            }
            if m.get("show") == Some(&Value::Bool(false)) {
                o.insert("show".into(), Value::Bool(false));
            }
            o.insert("tin".into(), tin.clone());
            Some(Value::Object(o))
        })
        .collect();
    Value::Array(out)
}

fn surface_tin(state: &Value) -> &Value {
    state.get("surface").and_then(|s| s.get("tin")).unwrap_or(&Value::Null)
}

impl crate::project::Project {
    /// `extraList()`: the state's list (never null).
    pub fn extra_list(&self) -> Vec<Value> {
        arr(self.state.get("surfaces")).to_vec()
    }
    fn total_pts(&self) -> usize {
        self.extra_list().iter().map(|m| m.get("nPts").and_then(Value::as_u64).and_then(|v| usize::try_from(v).ok()).unwrap_or(0)).sum()
    }
    /// `stageExtras(state, items)`: add the items that fit; the caller records the step. Returns the ids added.
    fn stage_extras(&mut self, items: &[Value]) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        let mut pts = self.total_pts();
        let mut metas: Vec<Value> = Vec::new();
        let mut tins: Vec<(String, Value)> = Vec::new();
        for it in items {
            let existing = arr(self.state.get("surfaces")).len() + metas.len();
            if existing >= MAX_EXTRA {
                break;
            }
            let tin =
                json!({ "pts": it.get("pts").cloned().unwrap_or(Value::Null), "faces": it.get("faces").cloned().unwrap_or(Value::Null) });
            let Some(tin) = clean_tin(Some(&tin), MAX_EXTRA_POINTS) else { continue };
            let np = arr(tin.get("pts")).len();
            if pts + np > MAX_TOTAL_POINTS {
                continue;
            }
            pts += np;
            let id = self.next_id("sf");
            let meta = meta_of(it, &id, &tin);
            metas.push(meta);
            tins.push((id.clone(), tin));
            ids.push(id);
        }
        if !metas.is_empty() {
            if !self.state.get("surfaces").is_some_and(Value::is_array)
                && let Some(o) = self.state.as_object_mut()
            {
                o.insert("surfaces".into(), Value::Array(Vec::new()));
            }
            if let Some(a) = self.state.get_mut("surfaces").and_then(Value::as_array_mut) {
                a.extend(metas);
            }
            for (id, tin) in tins {
                self.xtins.insert(id, tin);
            }
        }
        ids
    }
    /// `replaceRefSurfaces(label, file, items, fn)` (0.13 FX.803): the surfaces brought along from `file` (the ones with
    /// `ref.file` = file) are replaced by `items` in ONE undo step with whatever `fn(state)` changes; the ids added.
    pub fn replace_ref_surfaces(&mut self, label: &str, file: &str, items: &[Value], f: Option<&mut dyn FnMut(&mut Value)>) -> Vec<String> {
        let before = self.snapshot();
        let tin_was = surface_tin(&self.state).clone();
        let xt_was = self.xtins.clone();
        if let Some(f) = f {
            f(&mut self.state);
        }
        let drop: Vec<String> = arr(self.state.get("surfaces"))
            .iter()
            .filter(|m| m.get("ref").and_then(|r| r.get("file")).and_then(Value::as_str) == Some(file))
            .filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_string))
            .collect();
        if !drop.is_empty() {
            if let Some(a) = self.state.get_mut("surfaces").and_then(Value::as_array_mut) {
                a.retain(|m| m.get("ref").and_then(|r| r.get("file")).and_then(Value::as_str) != Some(file));
            }
            for id in &drop {
                self.xtins.remove(id);
            }
        }
        let ids = self.stage_extras(items);
        self.push_extra_step(label, before, tin_was, xt_was);
        ids
    }
    /// `addExtraSurfaces(label, items)` → the ids added (one undo step).
    pub fn add_extra_surfaces(&mut self, label: &str, items: &[Value]) -> Vec<String> {
        let before = self.snapshot();
        let tin_was = surface_tin(&self.state).clone();
        let xt_was = self.xtins.clone();
        let ids = self.stage_extras(items);
        if !ids.is_empty() {
            self.push_extra_step(label, before, tin_was, xt_was);
        }
        ids
    }
    /// `removeExtraSurface(id)`.
    pub fn remove_extra_surface(&mut self, id: &str) -> bool {
        if !self.xtins.contains_key(id) {
            return false;
        }
        let name = self
            .extra_list()
            .iter()
            .find(|m| m["id"] == json!(id))
            .and_then(|m| m.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let before = self.snapshot();
        let tin_was = surface_tin(&self.state).clone();
        let xt_was = self.xtins.clone();
        if let Some(a) = self.state.get_mut("surfaces").and_then(Value::as_array_mut) {
            a.retain(|m| m.get("id").and_then(Value::as_str) != Some(id));
        }
        if self.state.get("surfaces").and_then(Value::as_array).is_some_and(Vec::is_empty)
            && let Some(o) = self.state.as_object_mut()
        {
            o.shift_remove("surfaces");
        }
        self.xtins.remove(id);
        self.push_extra_step(&t("xs.undo.remove", &[("name", name.into())]), before, tin_was, xt_was);
        true
    }
    /// `renameExtraSurface(id, name)`.
    pub fn rename_extra_surface(&mut self, id: &str, name: &str) -> bool {
        let nm = clean_text(name, 120);
        if nm.is_empty() || !self.extra_list().iter().any(|m| m["id"] == json!(id)) {
            return false;
        }
        self.change(&t("xs.undo.rename", &[]), &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("surfaces").and_then(Value::as_array_mut)
                && let Some(m) = a.iter_mut().find(|m| m.get("id").and_then(Value::as_str) == Some(id))
                && let Some(o) = m.as_object_mut()
            {
                o.insert("name".into(), Value::String(nm.clone()));
            }
        })
    }
    /// `showExtraSurface(id, on)`.
    pub fn show_extra_surface(&mut self, id: &str, on: bool) -> bool {
        if !self.extra_list().iter().any(|m| m["id"] == json!(id)) {
            return false;
        }
        self.change(&t("xs.undo.show", &[]), &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("surfaces").and_then(Value::as_array_mut)
                && let Some(m) = a.iter_mut().find(|m| m.get("id").and_then(Value::as_str) == Some(id))
                && let Some(o) = m.as_object_mut()
            {
                o.insert("show".into(), Value::Bool(on));
            }
        })
    }
    /// `useExtraAsGround(id)`: the extra becomes the existing ground; the old ground is kept as an extra.
    pub fn use_extra_as_ground(&mut self, id: &str) -> bool {
        let Some(tin) = self.xtins.get(id).cloned() else { return false };
        let Some(meta) = self.extra_list().iter().find(|m| m["id"] == json!(id)).cloned() else { return false };
        let was = surface_tin(&self.state).clone();
        let was_name = self
            .state
            .get("surface")
            .and_then(|s| s.get("name"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&t("surface.eg", &[])[..])
            .to_string();
        let old: Option<Value> = if truthy(Some(&was)) {
            Some(
                json!({ "pts": was.get("pts").cloned().unwrap_or(Value::Null), "faces": was.get("faces").cloned().unwrap_or(Value::Null), "from": was.get("from").cloned().unwrap_or(Value::Null) }),
            )
        } else {
            let g = self.eg();
            g.surface.as_ref().map(|s| {
                let (pts, faces) = s.to_faces();
                json!({ "pts": pts.j(), "faces": faces.iter().map(|f| json!([f[0], f[1], f[2]])).collect::<Vec<_>>() })
            })
        };
        let before = self.snapshot();
        let tin_was = was.clone();
        let xt_was = self.xtins.clone();
        let mut next =
            json!({ "pts": tin.get("pts").cloned().unwrap_or(Value::Null), "faces": tin.get("faces").cloned().unwrap_or(Value::Null) });
        if let Some(from) = meta.get("from").and_then(Value::as_str).filter(|f| *f == "grid" || *f == "ifc")
            && let Some(o) = next.as_object_mut()
        {
            o.insert("from".into(), Value::String(from.to_string()));
        }
        if let Some(surf) = self.state.get_mut("surface").and_then(Value::as_object_mut) {
            surf.insert("tin".into(), next);
            surf.insert("name".into(), meta.get("name").cloned().unwrap_or(Value::Null));
        }
        self.xtins.remove(id);
        let mut list: Vec<Value> = self.extra_list().into_iter().filter(|m| m["id"] != json!(id)).collect();
        if let Some(old) = old
            && clean_tin(Some(&old), MAX_EXTRA_POINTS).is_some()
        {
            let nid = self.next_id("sf");
            let tin_clean = clean_tin(Some(&old), MAX_EXTRA_POINTS).unwrap_or(Value::Null);
            let mut m = Map::new();
            m.insert("id".into(), Value::String(nid.clone()));
            m.insert("name".into(), Value::String(was_name));
            if let Some(from) = old.get("from").and_then(Value::as_str).filter(|f| FROMS.contains(f)) {
                m.insert("from".into(), Value::String(from.to_string()));
            }
            m.insert("show".into(), Value::Bool(true));
            m.insert("nPts".into(), json!(arr(tin_clean.get("pts")).len()));
            m.insert("nTris".into(), json!(arr(tin_clean.get("faces")).len()));
            list.push(Value::Object(m));
            self.xtins.insert(nid, tin_clean);
        }
        if let Some(o) = self.state.as_object_mut() {
            if list.is_empty() {
                o.shift_remove("surfaces");
            } else {
                o.insert("surfaces".into(), Value::Array(list));
            }
        }
        let name = meta.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        self.push_extra_step(&t("xs.undo.ground", &[("name", name.into())]), before, tin_was, xt_was);
        true
    }
    /// `extraBuilt(id)`: the Surface of a TIN.
    pub fn extra_built(&self, id: &str) -> Built {
        let Some(tin) = self.xtins.get(id) else {
            return Built { surface: None, report: Default::default() };
        };
        let pts: Vec<Option<crate::geo::P3>> = arr(tin.get("pts"))
            .iter()
            .map(|p| {
                Some(crate::geo::P3 { x: crate::js::numf(p.get("x")), y: crate::js::numf(p.get("y")), z: crate::js::numf(p.get("z")) })
            })
            .collect();
        let faces: Vec<Vec<f64>> =
            arr(tin.get("faces")).iter().map(|f| arr(Some(f)).iter().map(|x| crate::js::numf(Some(x))).collect()).collect();
        tin::surface_from_faces(&pts, &faces)
    }
    /// `extraForExport()`: `[{ id, name, from, surface, pts, faces }]` for the exporters.
    pub fn extra_for_export(&self) -> Vec<Value> {
        self.extra_list()
            .iter()
            .filter_map(|m| {
                let id = m.get("id").and_then(Value::as_str)?;
                let b = self.extra_built(id);
                let s = b.surface?;
                let (pts, faces) = s.to_faces();
                Some(json!({ "id": id, "name": m.get("name").cloned().unwrap_or(Value::Null), "from": m.get("from").cloned().unwrap_or(Value::Null),
                    "surface": crate::script_ops::surface_view(&s), "pts": pts.j(), "faces": faces.iter().map(|f| json!([f[0], f[1], f[2]])).collect::<Vec<_>>() }))
            })
            .collect()
    }
    /// `extraViews3d()`: `[{ id, name, surface }]` of the ones shown (contours are the host's).
    pub fn extra_views3d(&self) -> Vec<Value> {
        self.extra_list()
            .iter()
            .filter(|m| m.get("show") != Some(&Value::Bool(false)))
            .filter_map(|m| {
                let id = m.get("id").and_then(Value::as_str)?;
                let b = self.extra_built(id);
                let s = b.surface?;
                Some(json!({ "id": id, "name": m.get("name").cloned().unwrap_or(Value::Null), "surface": crate::script_ops::surface_view(&s) }))
            })
            .collect()
    }
}
