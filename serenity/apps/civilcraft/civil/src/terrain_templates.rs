//! 0.9 WB.6 + 0.12 #2116: terrain templates on the project — the rows draped on a terrain inside a plan shape, their
//! quantities (templates.js terrainQuantities) and the plan region each lies in (the parcel, pad, closed feature line,
//! feature group outline, a pad's top / slopes, or a terrain's exterior boundary).

use crate::js::arr;
use crate::project::Project;
use crate::terrain_regions as tr;
use serde_json::{Map, Value, json};

fn clean_clip(c: Option<&Value>) -> Option<Value> {
    let c = c.filter(|c| c.is_object())?;
    let kind = c.get("kind").and_then(Value::as_str)?;
    if !["parcel", "pad", "feature", "group", "top", "slopes"].contains(&kind) {
        return None;
    }
    let id = c.get("id").and_then(Value::as_str)?;
    let ok = !id.is_empty()
        && id.chars().next().is_some_and(|x| x.is_ascii_lowercase())
        && id.chars().skip_while(|x| x.is_ascii_lowercase()).all(|x| x.is_ascii_digit())
        && id.chars().skip_while(|x| x.is_ascii_lowercase()).count() > 0;
    if !ok {
        return None;
    }
    let mut o = Map::new();
    o.insert("kind".into(), Value::String(kind.into()));
    o.insert("id".into(), Value::String(id.into()));
    if kind == "feature"
        && let Some(tn) = c.get("terrain").and_then(Value::as_str)
        && tn.len() <= 18
        && tn.starts_with("tn")
        && tn.get(2..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
    {
        o.insert("terrain".into(), Value::String(tn.into()));
    }
    Some(Value::Object(o))
}

/// `cleanTerrainTpl(x, tplIds)`: one terrain template row (untrusted).
pub fn clean_terrain_tpl(x: &Value, tpl_ids: &[String]) -> Option<Value> {
    if !x.is_object() {
        return None;
    }
    let tpl = x.get("tpl").and_then(Value::as_str)?;
    if !tpl_ids.iter().any(|t| t == tpl) {
        return None;
    }
    let clip = clean_clip(x.get("clip"));
    let shapes: Vec<Value> = tr::tt_shapes(x);
    let mut params = Map::new();
    if let Some(ps) = x.get("params").and_then(Value::as_object) {
        for (k, v) in ps.iter().take(16) {
            let key_ok = !k.is_empty()
                && k.len() <= 24
                && k.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && k.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            if key_ok && let Some(num) = v.as_f64().filter(|n| n.is_finite() && n.abs() < 1e5) {
                params.insert(k.clone(), crate::js::jnum(num));
            }
        }
    }
    let name_raw: String =
        crate::js::string_of(x.get("name")).chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    let name: String = name_raw.trim().chars().take(80).collect();
    let mut o = Map::new();
    o.insert("id".into(), x.get("id").cloned().unwrap_or(Value::Null));
    o.insert("name".into(), Value::String(if name.is_empty() { crate::i18n::t("tt.name.default", &[]) } else { name }));
    o.insert("tpl".into(), Value::String(tpl.into()));
    o.insert("surface".into(), Value::String(if x.get("surface").and_then(Value::as_str) == Some("fg") { "fg" } else { "eg" }.into()));
    if let Some(tn) = x.get("terrain").and_then(Value::as_str)
        && tn.len() <= 18
        && tn.starts_with("tn")
        && tn.get(2..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
    {
        o.insert("terrain".into(), Value::String(tn.into()));
    }
    if !shapes.is_empty() {
        let first_inc = shapes.iter().find(|s| s.get("hole") != Some(&Value::Bool(true))).and_then(|s| s.get("clip")).cloned();
        o.insert("clip".into(), first_inc.or(clip).unwrap_or(Value::Null));
        o.insert("shapes".into(), Value::Array(shapes));
    } else {
        o.insert("clip".into(), clip.unwrap_or(Value::Null));
    }
    if !params.is_empty() {
        o.insert("params".into(), Value::Object(params));
    }
    Some(Value::Object(o))
}

fn pts_xy(v: &Value) -> Option<Vec<crate::geo::P2>> {
    let pts: Vec<crate::geo::P2> =
        arr(Some(v)).iter().filter_map(|p| Some(crate::geo::P2 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()? })).collect();
    (pts.len() >= 3).then_some(pts)
}
fn ring_json(pts: &[crate::geo::P2]) -> Value {
    Value::Array(pts.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect())
}

impl Project {
    /// `ttStrips(r)`: a layer under the existing ground (not on the proposed surface, not a whole terrain's own).
    pub fn tt_strips(&self, r: &Value) -> bool {
        r.get("terrain").is_none() && r.get("surface").and_then(Value::as_str) != Some("fg")
    }

    /// `clipShape(clip)`: Some(None) = no shape (whole terrain), None = the shape is gone.
    pub fn clip_shape(&mut self, clip: Option<&Value>) -> Option<Option<Vec<crate::geo::P2>>> {
        let Some(clip) = clip.filter(|c| c.is_object()) else { return Some(None) };
        let kind = clip.get("kind").and_then(Value::as_str).unwrap_or("");
        let id = clip.get("id").and_then(Value::as_str).unwrap_or("");
        let st = &self.state;
        if kind == "feature"
            && let Some(tn_id) = clip.get("terrain").and_then(Value::as_str)
        {
            let tn = arr(st.get("terrains")).iter().find(|x| x.get("id").and_then(Value::as_str) == Some(tn_id));
            if let Some(bf) = tn.and_then(|t| t.get("boundary")).and_then(Value::as_str).and_then(|b| {
                arr(st.get("features"))
                    .iter()
                    .find(|f| f.get("id").and_then(Value::as_str) == Some(b) && f.get("closed") == Some(&Value::Bool(true)))
            }) {
                let f = crate::featureline::read_feature(bf);
                let flat = crate::featureline::flatten_feature(&f);
                if flat.len() >= 3 {
                    return Some(Some(flat.iter().map(|p| crate::geo::P2 { x: p.x, y: p.y }).collect()));
                }
            }
            return None;
        }
        if kind == "group" {
            return self.group_outline(id).map(|o| {
                Some(o.iter().filter_map(|p| Some(crate::geo::P2 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()? })).collect())
            });
        }
        let src = match kind {
            "parcel" => arr(st.get("parcels")).iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id)),
            "pad" => arr(st.get("pads")).iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id)),
            "feature" => arr(st.get("features"))
                .iter()
                .find(|x| x.get("id").and_then(Value::as_str) == Some(id) && x.get("closed") == Some(&Value::Bool(true))),
            _ => None,
        };
        src.and_then(|s| pts_xy(s.get("pts").unwrap_or(&Value::Null))).map(Some)
    }

    /// `clipRegion(clip)`: Some(None) = whole, None = gone, Some(Some(region)).
    pub fn clip_region(&mut self, clip: Option<&Value>) -> Option<Option<Value>> {
        let Some(clip) = clip.filter(|c| c.is_object()) else { return Some(None) };
        let kind = clip.get("kind").and_then(Value::as_str).unwrap_or("");
        if kind == "top" || kind == "slopes" {
            let id = clip.get("id").cloned().unwrap_or(Value::Null);
            let g = self.graded();
            let it = g.items.iter().find(|x| x.id == id)?;
            let region: Vec<crate::geo::P2> =
                it.region.as_ref().map(|r| r.iter().map(|p| crate::geo::P2 { x: p.x, y: p.y }).collect()).unwrap_or_default();
            if region.len() < 3 {
                return None;
            }
            if kind == "top" {
                return Some(Some(json!({ "ext": [ring_json(&region)], "holes": [] })));
            }
            let day = it.info.get("daylight").and_then(Value::as_array).cloned().unwrap_or_default();
            let dl: Vec<crate::geo::P2> =
                day.iter().filter_map(|p| Some(crate::geo::P2 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()? })).collect();
            if dl.len() < 3 {
                return None;
            }
            return Some(Some(json!({ "ext": [ring_json(&dl)], "holes": [ring_json(&region)] })));
        }
        match self.clip_shape(Some(clip)) {
            None => None,
            Some(None) => Some(None),
            Some(Some(poly)) => Some(Some(json!({ "ext": [ring_json(&poly)], "holes": [] }))),
        }
    }

    /// `ttRegion(x)`: Some(None) = whole surface, None = a shape is gone, Some(Some(region)).
    pub fn tt_region(&mut self, x: &Value) -> Option<Option<Value>> {
        let shapes = tr::tt_shapes(x);
        let mut inc: Vec<Value> = Vec::new();
        let mut exc: Vec<Value> = Vec::new();
        for sh in &shapes {
            let r = self.clip_region(sh.get("clip"))?;
            if let Some(reg) = r {
                if sh.get("hole") == Some(&Value::Bool(true)) {
                    exc.push(reg);
                } else {
                    inc.push(reg);
                }
            }
        }
        if let Some(tn_id) = x.get("terrain").and_then(Value::as_str).filter(|_| inc.is_empty()) {
            let tn = arr(self.state.get("terrains")).iter().find(|t| t.get("id").and_then(Value::as_str) == Some(tn_id)).cloned()?;
            let b = self.terrain_built(&tn);
            let outer = b.outer?;
            let ext = outer.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect::<Vec<_>>();
            let holes: Vec<Value> =
                b.holes.iter().map(|h| ring_json(&h.iter().map(|p| crate::geo::P2 { x: p.x, y: p.y }).collect::<Vec<_>>())).collect();
            inc.push(json!({ "ext": [ext], "holes": holes }));
        }
        Some(Some(tr::make_region(&inc, &exc)))
    }

    /// `terrainTplDeps()`.
    pub fn terrain_tpl_deps(&self) -> String {
        let list = arr(self.state.get("terrainTemplates"));
        if list.is_empty() {
            return String::new();
        }
        crate::project::js_stringify(&json!([list, self.state.get("templates"), self.state.get("units")]))
    }

    /// `terrainResults()`: every terrain template's quantities and problem.
    pub fn terrain_results(&mut self) -> Vec<Value> {
        let list: Vec<Value> = arr(self.state.get("terrainTemplates")).to_vec();
        if list.is_empty() {
            return Vec::new();
        }
        let eg = self.eg();
        let g = self.graded();
        let fg = g.surface.clone();
        let mut ts: std::collections::HashMap<String, crate::terrains::TerrainBuild> = std::collections::HashMap::new();
        let tns: Vec<Value> = arr(self.state.get("terrains")).to_vec();
        for tn in &tns {
            if let Some(id) = tn.get("id").and_then(Value::as_str)
                && list.iter().any(|x| x.get("terrain").and_then(Value::as_str) == Some(id))
            {
                ts.insert(id.to_string(), self.terrain_built(tn));
            }
        }
        let mut out = Vec::new();
        for x in &list {
            let tpl_id = x.get("tpl").and_then(Value::as_str).unwrap_or("");
            let tpl = arr(self.state.get("templates")).iter().find(|t| t.get("id").and_then(Value::as_str) == Some(tpl_id)).cloned();
            let region = self.tt_region(x);
            let clip_owned = match &region {
                Some(Some(r)) => Some(r.clone()),
                _ => None,
            };
            let mut row = x.as_object().cloned().unwrap_or_default();
            if region.is_none() {
                row.insert("problem".into(), Value::String("noshape".into()));
                row.insert("q".into(), Value::Null);
                out.push(Value::Object(row));
                continue;
            }
            let Some(tpl) = tpl else {
                row.insert("problem".into(), Value::String("notemplate".into()));
                row.insert("q".into(), Value::Null);
                out.push(Value::Object(row));
                continue;
            };
            let surf: Option<&crate::tin::Surface> = if let Some(tid) = x.get("terrain").and_then(Value::as_str) {
                match ts.get(tid) {
                    Some(b) => b.surface.as_ref(),
                    None => {
                        row.insert("problem".into(), Value::String("nobasis".into()));
                        row.insert("q".into(), Value::Null);
                        out.push(Value::Object(row));
                        continue;
                    }
                }
            } else if x.get("surface").and_then(Value::as_str) == Some("fg") {
                fg.as_deref().or(eg.surface.as_ref())
            } else {
                eg.surface.as_ref()
            };
            let Some(surf) = surf else {
                row.insert("problem".into(), Value::String("noground".into()));
                row.insert("q".into(), Value::Null);
                out.push(Value::Object(row));
                continue;
            };
            let q = crate::templates::terrain_quantities(Some(surf), clip_owned.as_ref(), &tpl, x.get("params"), 0.0);
            let problem = if q.get("ok").and_then(Value::as_bool) == Some(true) {
                String::new()
            } else {
                q.get("why").and_then(Value::as_str).unwrap_or("").to_string()
            };
            row.insert("problem".into(), Value::String(problem));
            row.insert("q".into(), q);
            out.push(Value::Object(row));
        }
        out
    }

    /// `ttSurface(r)`: the surface a terrain template lies on (the whole terrain's own, the proposed surface or the ground).
    pub fn tt_surface_kind(&mut self, x: &Value) -> &'static str {
        if x.get("terrain").is_some() {
            "terrain"
        } else if x.get("surface").and_then(Value::as_str) == Some("fg") {
            "fg"
        } else {
            "eg"
        }
    }
}
