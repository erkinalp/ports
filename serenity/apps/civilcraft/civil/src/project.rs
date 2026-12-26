//! project.js — the CivilCraft project: what the user made (points, surface rules, alignments with design profiles,
//! corridors, pads, feature lines, parcels, a pipe network, GIS layers, a coordinate system) and everything computed from
//! it (surfaces, contours, profiles, the graded surface, volumes, sections, network checks), cached; JSON-snapshot undo
//! (200 steps) with the points, GIS features and TIN held outside the snapshots; the `.civilcraft.json` file (untrusted
//! on the way in: every field validated, control characters stripped, bad items dropped with notes).
//!
//! `state` is kept as the JSON value the JS keeps (a plain object edited by `change`), read into typed values where the
//! engine computes from it — the same reads the JS makes (`Number(x) || 0` and so on).

use crate::alignment::{self, Alignment};
use crate::corridor::{self, Assembly};
use crate::desckeys::{self, DescKey, LineCodes};
use crate::featureline::{self, FeatureItem};
use crate::geo::{P2, P3, clean_xy, clean_xyz};
use crate::gis_state::{self, Features, Gis};
use crate::grading::{self, Item, Pad};
use crate::i18n::t;
use crate::js::{J, Obj, arr, fin, num_to_string, slice16, strip_controls};
use crate::pipes;
use crate::points::{self, Pt};
use crate::profile::{self, Profile, StaZ};
use crate::re;
use crate::sections::{self, SectionSet};
use crate::tin::{self, Breakline, Built, Surface, ZPt};
use crate::tr;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::Arc;

const MAX_UNDO: usize = 200;

/// 0.13.2 #2598: a target's resolved line — a feature line (flattened), an alignment or an offset alignment; a
/// corridor line is resolved from the graded corridors (not in this slice).
fn target_line_for(
    f: &Value,
    feature_lines: &HashMap<String, Vec<Value>>,
    align_lines: &HashMap<String, Vec<Value>>,
    offset_lines: &HashMap<String, Vec<Value>>,
) -> Option<Vec<Value>> {
    let kind = f.get("kind").and_then(Value::as_str)?;
    let id = f.get("id").and_then(Value::as_str)?;
    match kind {
        "feature" => feature_lines.get(id).cloned(),
        "alignment" => align_lines.get(id).cloned(),
        "offset" => offset_lines.get(id).cloned(),
        _ => None,
    }
}

/// A template use's `targets` (`{ CODE: from }`) resolved to its `lines` (`{ CODE: line }`) at grading time.
fn resolve_use_lines_in(
    u: &mut Value,
    feature_lines: &HashMap<String, Vec<Value>>,
    align_lines: &HashMap<String, Vec<Value>>,
    offset_lines: &HashMap<String, Vec<Value>>,
) {
    let Some(ts) = u.get("targets").and_then(Value::as_object).cloned() else { return };
    let mut lines = Map::new();
    for (code, f) in ts {
        if let Some(line) = target_line_for(&f, feature_lines, align_lines, offset_lines) {
            lines.insert(code, Value::Array(line));
        }
    }
    if !lines.is_empty()
        && let Some(o) = u.as_object_mut()
    {
        o.insert("lines".into(), Value::Object(lines));
    }
}

/// Resolve a corridor's WL.25 targets and its template uses' point targets to their lines (project.js designItems).
fn resolve_corridor_target_lines(
    asm: &mut Assembly,
    feature_lines: &HashMap<String, Vec<Value>>,
    align_lines: &HashMap<String, Vec<Value>>,
    offset_lines: &HashMap<String, Vec<Value>>,
) {
    for g in &mut asm.targets {
        if let Some(from) = g.get("from").cloned()
            && let Some(line) = target_line_for(&from, feature_lines, align_lines, offset_lines)
            && let Some(o) = g.as_object_mut()
        {
            o.insert("line".into(), Value::Array(line));
        }
    }
    for r in &mut asm.regions {
        if let Some(ro) = r.as_object_mut() {
            for side in ["L", "R"] {
                if let Some(sd) = ro.get_mut(side) {
                    for key in ["uses", "end"] {
                        match sd.get_mut(key) {
                            Some(Value::Array(uses)) => {
                                for u in uses.iter_mut() {
                                    resolve_use_lines_in(u, feature_lines, align_lines, offset_lines);
                                }
                            }
                            Some(u @ Value::Object(_)) => resolve_use_lines_in(u, feature_lines, align_lines, offset_lines),
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}

/// `DISPLAY_DEFAULTS`.
pub fn display_defaults() -> Map<String, Value> {
    let v = json!({ "surface": "eg", "triangles": false, "contours": true, "interval": 1, "major": 5, "labels": true, "bands": false, "bandCount": 8,
        "slopes": false, "points": true, "pointLabels": false, "breaklines": true, "outline": true, "pipes": true, "profFeatures": true, "profWithin": 0,
        "gradeOverlay": false });
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

/// `emptyState()`.
pub fn empty_state() -> Value {
    json!({
        "name": t("project.untitled", &[]), "units": "ft",
        "surface": { "name": t("surface.eg", &[]), "groups": {}, "breaklines": [], "boundary": null, "maxEdge": 0, "tin": null, "descKeys": [], "lineCodes": desckeys::default_line_codes().j() },
        "display": Value::Object(display_defaults()),
        "alignments": [], "pads": [], "network": null, "seq": 1, "crs": null, "features": [], "parcels": [],
        "masses": [], "zoning": [],
        "gis": { "layers": [], "maps": [] },
    })
}

// ---------------------------------------------------------------------------------------------------------------
// JSON.stringify (numbers as JS writes them) for the snapshots

/// `JSON.stringify(v)`.
pub fn js_stringify(v: &Value) -> String {
    let mut out = String::new();
    write_js(v, &mut out);
    out
}
fn write_js(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if x.is_finite() { out.push_str(&num_to_string(x)) } else { out.push_str("null") }
        }
        Value::String(s) => out.push_str(&serde_json::to_string(s).unwrap_or_default()),
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_js(x, out);
            }
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(k).unwrap_or_default());
                out.push(':');
                write_js(x, out);
            }
            out.push('}');
        }
    }
}

/// One undo / redo step.
#[derive(Clone, Debug)]
pub struct Step {
    pub label: String,
    pub json: String,
    pub pts: Option<Vec<Pt>>,
    pub gis: Option<Features>,
    pub tin_set: bool,
    pub tin: Value,
    /// a step over the extra TIN surfaces: the Map that was there before
    pub xtins: Option<HashMap<String, Value>>,
}

/// The graded surface and its items (`graded()`).
#[derive(Debug, Default)]
pub struct GradedResult {
    pub surface: Option<Arc<Surface>>,
    pub notes: Vec<String>,
    pub errors: Vec<String>,
    pub report_items: Vec<(String, Vec<String>)>,
    pub regions: Vec<Option<Vec<P3>>>,
    /// the further pieces' regions with the index of the item they belong to (terrains of several objects)
    pub extra_regions: Vec<(usize, Vec<P3>)>,
    /// per item: id, kind, name, problems, region, info (JSON spread into the item), corridor lines (typed)
    pub items: Vec<GradedItem>,
}
impl GradedResult {
    /// Every region of the surface: the items' own first regions, then the extra pieces'.
    pub fn all_regions(&self) -> Vec<Vec<P3>> {
        let mut v: Vec<Vec<P3>> = self.regions.iter().flatten().cloned().collect();
        v.extend(self.extra_regions.iter().map(|(_, r)| r.clone()));
        v
    }
    /// The owners of every outline in `all_regions` (0.12 #2167): the item index of each first region, then the extra pieces'.
    pub fn owners(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.regions.len()).collect();
        v.extend(self.extra_regions.iter().map(|(o, _)| *o));
        v
    }
}
#[derive(Debug, Clone)]
pub struct GradedItem {
    pub id: Value,
    pub kind: &'static str,
    pub name: String,
    pub problems: Vec<String>,
    pub region: Option<Vec<P3>>,
    pub info: Value,
    pub lines: Option<Vec<(String, Vec<P3>)>>,
    /// what is still drawn once the items on top (and, clipped, outside its clipped outline) are taken away
    pub shown: Option<Value>,
}
impl J for GradedItem {
    fn j(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), self.id.clone());
        m.insert("kind".into(), Value::String(self.kind.into()));
        m.insert("name".into(), Value::String(self.name.clone()));
        m.insert("problems".into(), self.problems.j());
        m.insert("region".into(), self.region.j());
        if let Value::Object(info) = &self.info {
            for (k, v) in info {
                m.insert(k.clone(), v.clone());
            }
        }
        if let Some(sh) = &self.shown {
            m.insert("shown".into(), sh.clone());
        }
        Value::Object(m)
    }
}
impl J for GradedResult {
    fn j(&self) -> Value {
        let items: Vec<Value> = self.report_items.iter().map(|(n, p)| json!({ "name": n, "problems": p })).collect();
        json!({
            "surface": self.surface.as_ref().map(|s| crate::script_ops::surface_view(s)),
            "report": { "notes": self.notes, "errors": self.errors, "items": items },
            "regions": self.regions.j(),
            "owners": self.owners(),
            "extraRegions": self.extra_regions.iter().map(|(_, r)| r).collect::<Vec<_>>().j(),
            "items": self.items.j(),
        })
    }
}

/// The project.
pub struct Project {
    pub state: Value,
    pub points: Vec<Pt>,
    pub points_file: String,
    pub points_version: u64,
    pub gis_features: Features,
    pub gis_version: u64,
    pub crs_grids: Vec<(String, Vec<u8>)>,
    pub gis_images: Vec<(String, String)>,
    /// the extra TIN surfaces' triangles by id (kept outside the history, like `surface.tin`)
    pub xtins: HashMap<String, Value>,
    pub undo_stack: Vec<Step>,
    pub redo_stack: Vec<Step>,
    pub version: u64,
    pub saved: i64,
    cache: HashMap<String, (String, Arc<dyn std::any::Any + Send + Sync>)>,
}

impl Default for Project {
    fn default() -> Self {
        Project::new()
    }
}

fn sget<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut cur = v;
    for k in path {
        cur = cur.get(*k)?;
    }
    Some(cur)
}
fn obj_mut<'a>(v: &'a mut Value, k: &str) -> Option<&'a mut Map<String, Value>> {
    v.get_mut(k).and_then(Value::as_object_mut)
}

impl Project {
    pub fn new() -> Project {
        Project {
            state: empty_state(),
            points: Vec::new(),
            points_file: String::new(),
            points_version: 0,
            gis_features: Vec::new(),
            gis_version: 0,
            crs_grids: Vec::new(),
            gis_images: Vec::new(),
            xtins: HashMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            version: 0,
            saved: 0,
            cache: HashMap::new(),
        }
    }
    pub fn dirty(&self) -> bool {
        i64::try_from(self.version).unwrap_or(i64::MAX) != self.saved
    }
    pub fn units(&self) -> &str {
        if self.state.get("units").and_then(Value::as_str) == Some("m") { "m" } else { "ft" }
    }

    // ---- edits ----

    /// `snapshot()`: the state without display and without the TIN.
    pub fn snapshot(&self) -> String {
        let mut s = self.state.clone();
        if let Some(m) = s.as_object_mut() {
            m.shift_remove("display");
            if let Some(Value::Object(surf)) = m.get_mut("surface") {
                surf.shift_remove("tin");
            }
        }
        js_stringify(&s)
    }
    /// Studio Live (ui-egui civillive.rs; civilcraft live.js `put`): others' edits into the state through restore(),
    /// which keeps the TIN and the display, and the caches dropped.
    pub fn live_restore(&mut self, json: &str) {
        self.restore(json);
        self.cache.clear();
    }

    fn restore(&mut self, json: &str) {
        let Ok(mut s) = serde_json::from_str::<Value>(json) else { return };
        let tin = sget(&self.state, &["surface", "tin"]).cloned().unwrap_or(Value::Null);
        let display = self.state.get("display").cloned().unwrap_or(Value::Null);
        if let Some(surf) = obj_mut(&mut s, "surface") {
            surf.insert("tin".into(), tin);
        }
        if let Some(m) = s.as_object_mut() {
            m.insert("display".into(), display);
        }
        self.state = s;
    }
    /// `setDisplay(k, v)` (not an undo step). `smooth = "none"` removes the key (the file is as before).
    pub fn set_display(&mut self, k: &str, v: Value) {
        if k == "smooth" {
            let off = v.is_null() || v.as_str() == Some("none");
            let has = self.state.get("display").and_then(|d| d.get(k)).is_some();
            if off {
                if has {
                    if let Some(d) = obj_mut(&mut self.state, "display") {
                        d.shift_remove(k);
                    }
                    self.touch();
                }
                return;
            }
        }
        let same = self.state.get("display").and_then(|d| d.get(k)).is_some_and(|x| js_eq(x, &v));
        if same {
            return;
        }
        if let Some(d) = obj_mut(&mut self.state, "display") {
            d.insert(k.to_string(), v);
        }
        self.touch();
    }
    fn push_undo(&mut self, step: Step) {
        self.undo_stack.push(step);
        if self.undo_stack.len() > MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }
    /// `change(label, fn)`: one undo step when the snapshot changed.
    pub fn change(&mut self, label: &str, f: &mut dyn FnMut(&mut Value)) -> bool {
        let before = self.snapshot();
        f(&mut self.state);
        if self.snapshot() == before {
            return false;
        }
        self.push_undo(Step {
            label: label.to_string(),
            json: before,
            pts: None,
            gis: None,
            tin_set: false,
            tin: Value::Null,
            xtins: None,
        });
        self.touch();
        true
    }
    /// `editPoints(label, fn)`: one undo step that replaces the points (None from fn = nothing happens).
    pub fn edit_points(&mut self, label: &str, f: &mut dyn FnMut(Vec<Pt>, &mut Value) -> Option<Vec<Pt>>) -> bool {
        let before = self.snapshot();
        let was = self.points.clone();
        let Some(next) = f(was.clone(), &mut self.state) else { return false };
        let keys = self.state_keys();
        let key_of = desckeys::grouper(&keys);
        let groups = points::point_groups(&next, Some(&key_of));
        let defaults: Vec<(String, String)> = groups.iter().map(|(k, _)| (k.clone(), self.default_use(k))).collect();
        if let Some(g) = self.state.get_mut("surface").and_then(|s| s.get_mut("groups")).and_then(Value::as_object_mut) {
            for (k, d) in defaults {
                if !g.contains_key(&k) {
                    g.insert(k, Value::String(d));
                }
            }
        }
        self.points = next;
        self.points_version = self.points_version.saturating_add(1);
        self.push_undo(Step {
            label: label.to_string(),
            json: before,
            pts: Some(was),
            gis: None,
            tin_set: false,
            tin: Value::Null,
            xtins: None,
        });
        self.touch();
        true
    }
    /// `editGis(label, fn)`.
    pub fn edit_gis(&mut self, label: &str, f: &mut dyn FnMut(Features, &mut Value) -> Option<Features>) -> bool {
        let before = self.snapshot();
        let was = self.gis_features.clone();
        match f(was.clone(), &mut self.state) {
            None => {
                self.restore(&before);
                false
            }
            Some(next) => {
                self.gis_features = next;
                self.gis_version = self.gis_version.saturating_add(1);
                self.push_undo(Step {
                    label: label.to_string(),
                    json: before,
                    pts: None,
                    gis: Some(was),
                    tin_set: false,
                    tin: Value::Null,
                    xtins: None,
                });
                self.touch();
                true
            }
        }
    }
    /// `setTin(label, tin, fn)`.
    pub fn set_tin(&mut self, label: &str, tin: Value, f: Option<&mut dyn FnMut(&mut Value)>) -> bool {
        let before = self.snapshot();
        let was = sget(&self.state, &["surface", "tin"]).cloned().unwrap_or(Value::Null);
        if let Some(f) = f {
            f(&mut self.state);
        }
        if let Some(surf) = obj_mut(&mut self.state, "surface") {
            surf.insert("tin".into(), tin);
        }
        self.push_undo(Step { label: label.to_string(), json: before, pts: None, gis: None, tin_set: true, tin: was, xtins: None });
        self.cache.clear();
        self.touch();
        true
    }
    fn step(&mut self, undo: bool) -> Option<String> {
        let u = if undo { self.undo_stack.pop()? } else { self.redo_stack.pop()? };
        let back = Step {
            label: u.label.clone(),
            json: self.snapshot(),
            pts: u.pts.as_ref().map(|_| self.points.clone()),
            gis: u.gis.as_ref().map(|_| self.gis_features.clone()),
            tin_set: u.tin_set,
            tin: if u.tin_set { sget(&self.state, &["surface", "tin"]).cloned().unwrap_or(Value::Null) } else { Value::Null },
            xtins: u.xtins.as_ref().map(|_| self.xtins.clone()),
        };
        if undo {
            self.redo_stack.push(back);
        } else {
            self.undo_stack.push(back);
        }
        self.restore(&u.json);
        if u.tin_set {
            if let Some(surf) = obj_mut(&mut self.state, "surface") {
                surf.insert("tin".into(), u.tin.clone());
            }
            self.cache.clear();
        }
        if let Some(x) = u.xtins {
            self.xtins = x;
            self.cache.clear();
        }
        if let Some(p) = u.pts {
            self.points = p;
            self.points_version = self.points_version.saturating_add(1);
        }
        if let Some(g) = u.gis {
            self.gis_features = g;
            self.gis_version = self.gis_version.saturating_add(1);
        }
        self.touch();
        Some(u.label)
    }
    pub fn undo(&mut self) -> Option<String> {
        self.step(true)
    }
    pub fn redo(&mut self) -> Option<String> {
        self.step(false)
    }
    pub fn touch(&mut self) {
        self.version = self.version.saturating_add(1);
    }
    /// One undo step over the extra TIN surfaces: the state and the Map that was there before, with the tin as it was
    /// (extra-surfaces.js's `step`).
    pub fn push_extra_step(&mut self, label: &str, before: String, tin_was: Value, xt_was: HashMap<String, Value>) {
        self.push_undo(Step {
            label: label.to_string(),
            json: before,
            pts: None,
            gis: None,
            tin_set: true,
            tin: tin_was,
            xtins: Some(xt_was),
        });
        self.cache.clear();
        self.touch();
    }

    /// `nextId(prefix)`.
    pub fn next_id(&mut self, prefix: &str) -> String {
        let seq = self.state.get("seq").map_or(f64::NAN, crate::js::to_number);
        if let Some(m) = self.state.as_object_mut() {
            m.insert("seq".into(), crate::js::jnum(seq + 1.0));
        }
        format!("{prefix}{}", num_to_string(seq))
    }

    /// `setPoints(points, file)` (not undoable).
    pub fn set_points(&mut self, points: Vec<Pt>, file: &str) {
        self.points = points;
        self.points_file = file.to_string();
        self.points_version = self.points_version.saturating_add(1);
        let keys = self.state_keys();
        let key_of = desckeys::grouper(&keys);
        let present: std::collections::HashSet<String> = self.points.iter().map(&key_of).collect();
        let groups = points::point_groups(&self.points, Some(&key_of));
        let defaults: Vec<(String, String)> = groups.iter().map(|(k, _)| (k.clone(), self.default_use(k))).collect();
        if let Some(g) = self.state.get_mut("surface").and_then(|s| s.get_mut("groups")).and_then(Value::as_object_mut) {
            g.retain(|k, _| present.contains(k));
            for (k, d) in defaults {
                if !g.contains_key(&k) {
                    g.insert(k, Value::String(d));
                }
            }
        }
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.touch();
    }
    /// `groups()` → [(key, count, use)].
    pub fn groups(&self) -> Vec<(String, usize, String)> {
        let keys = self.state_keys();
        let key_of = desckeys::grouper(&keys);
        points::point_groups(&self.points, Some(&key_of))
            .into_iter()
            .map(|(k, n)| {
                let u = sget(&self.state, &["surface", "groups"])
                    .and_then(|g| g.get(&k))
                    .filter(|v| crate::js::truthy(Some(v)))
                    .map_or("points".into(), crate::js::to_js_string);
                (k, n, u)
            })
            .collect()
    }
    /// The description keys in the state.
    pub fn state_keys(&self) -> Vec<DescKey> {
        desckeys::read_desc_keys(sget(&self.state, &["surface", "descKeys"]))
    }
    fn state_line_codes(&self) -> LineCodes {
        match sget(&self.state, &["surface", "lineCodes"]).filter(|v| crate::js::truthy(Some(v))) {
            Some(v) => desckeys::read_line_codes(v),
            None => desckeys::clean_line_codes(None),
        }
    }
    /// `setCoding(keys, lineCodes, label)`.
    pub fn set_coding(&mut self, keys: Option<&Value>, line_codes: Option<&Value>, label: &str) -> bool {
        let keys = desckeys::clean_desc_keys(keys);
        let lc = desckeys::clean_line_codes(line_codes);
        let pts = self.points.clone();
        self.change(label, &mut |s: &mut Value| {
            let key_of = desckeys::grouper(&keys);
            let mut now: Vec<String> = Vec::new();
            for p in &pts {
                let k = key_of(p);
                if !now.contains(&k) {
                    now.push(k);
                }
            }
            if let Some(surf) = obj_mut(s, "surface") {
                surf.insert("descKeys".into(), keys.j());
                surf.insert("lineCodes".into(), lc.j());
                if let Some(Value::Object(g)) = surf.get_mut("groups") {
                    g.retain(|k, _| now.contains(k));
                    for k in &now {
                        if !g.contains_key(k) {
                            let d = keys.iter().find(|x| (if x.group.is_empty() { &x.code } else { &x.group }) == k && !x.use_.is_empty());
                            g.insert(k.clone(), Value::String(d.map_or("points".into(), |d| d.use_.clone())));
                        }
                    }
                }
            }
        })
    }
    /// `defaultUse(group)`.
    pub fn default_use(&self, group: &str) -> String {
        self.state_keys()
            .into_iter()
            .find(|x| (if x.group.is_empty() { &x.code } else { &x.group }) == group && !x.use_.is_empty())
            .map_or("points".into(), |k| k.use_)
    }
    /// `figures(only)`.
    pub fn figures(&self, only: Option<&[String]>) -> Vec<desckeys::Figure> {
        let pts: Vec<Pt> = self.points.iter().filter(|p| p.z.is_some()).cloned().collect();
        desckeys::figures(&pts, &self.state_keys(), &self.state_line_codes(), only)
    }

    // ---- derived ----

    pub(crate) fn memo<T: std::any::Any + Send + Sync>(&mut self, key: &str, deps: String, f: impl FnOnce(&mut Self) -> T) -> Arc<T> {
        if let Some((d, v)) = self.cache.get(key)
            && *d == deps
            && let Ok(v) = Arc::clone(v).downcast::<T>()
        {
            return v;
        }
        let v = Arc::new(f(self));
        self.cache.insert(key.to_string(), (deps, v.clone() as Arc<dyn std::any::Any + Send + Sync>));
        v
    }
    pub fn features(&self) -> Vec<featureline::Feature> {
        arr(self.state.get("features")).iter().map(featureline::read_feature).collect()
    }
    pub(crate) fn surface_deps(&self) -> String {
        let mut s = self.state.get("surface").cloned().unwrap_or(Value::Null);
        let tin = s.as_object_mut().and_then(|m| m.shift_remove("tin")).unwrap_or(Value::Null);
        let tin_part = if crate::js::truthy(Some(&tin)) {
            format!("{}:{}", arr(tin.get("pts")).len(), arr(tin.get("faces")).len())
        } else {
            String::new()
        };
        let eg_f: Vec<Value> =
            arr(self.state.get("features")).iter().filter(|f| f.get("use").and_then(Value::as_str) == Some("eg")).cloned().collect();
        let ex = crate::terrains::existing_terrains(&self.state);
        let ex_deps = if ex.is_empty() {
            String::new()
        } else {
            let mut st = self.state.clone();
            if let Some(o) = st.as_object_mut() {
                o.insert("terrains".into(), Value::Array(ex));
            }
            format!("|ex:{}", crate::terrains::terrain_deps(&st, self.points_version))
        };
        let ga = self.ground_areas_values();
        let ga_part = if ga.is_empty() { String::new() } else { format!("{}#", js_stringify(&Value::Array(ga))) };
        format!("{}{}|{}|{}|{}{}", ga_part, self.points_version, tin_part, js_stringify(&s), js_stringify(&Value::Array(eg_f)), ex_deps)
    }

    /// `egBreaklines()`.
    pub fn eg_breaklines(&self) -> Vec<Breakline> {
        let mut out = Vec::new();
        let bl: Vec<String> = sget(&self.state, &["surface", "groups"])
            .and_then(Value::as_object)
            .map(|g| g.iter().filter(|(_, u)| u.as_str() == Some("breakline")).map(|(k, _)| k.clone()).collect())
            .unwrap_or_default();
        if !bl.is_empty() {
            for f in self.figures(Some(&bl)) {
                let mut pts: Vec<P3> = f.pts.iter().map(|p| P3 { x: p.x, y: p.y, z: p.z.unwrap_or(f64::NAN) }).collect();
                if f.closed
                    && let Some(p0) = pts.first().copied()
                {
                    pts.push(p0);
                }
                out.push(Breakline { name: f.code.clone(), pts, from_group: true });
            }
        }
        for b in arr(sget(&self.state, &["surface", "breaklines"])) {
            out.push(crate::script_ops::read_breakline(b));
        }
        for (b, _) in featureline::feature_breaklines(&self.features(), "eg") {
            out.push(b);
        }
        out
    }
    /// 0.13 D9.6: the ground's points for cokriging, each with its second reading (`v` from its side record), then the
    /// points that carry one and no height.
    pub fn eg_points_with_second(&self) -> Vec<crate::gridding::GridPoint> {
        let mut out: Vec<crate::gridding::GridPoint> = self
            .eg_points()
            .iter()
            .map(|p| crate::gridding::GridPoint {
                x: p.x,
                y: p.y,
                z: p.z.unwrap_or(f64::NAN),
                v: p.blk.as_ref().and_then(|b| b.get("v")).and_then(Value::as_f64).filter(|v| v.is_finite()),
            })
            .collect();
        for p in &self.points {
            if p.z.is_none() {
                let v = p.blk.as_ref().and_then(|b| b.get("v")).and_then(Value::as_f64).filter(|v| v.is_finite());
                let design = p.blk.as_ref().and_then(|b| b.get("src")).and_then(Value::as_str) == Some("design");
                if let Some(v) = v
                    && !design
                {
                    out.push(crate::gridding::GridPoint { x: p.x, y: p.y, z: f64::NAN, v: Some(v) });
                }
            }
        }
        out
    }
    /// `egPoints()`.
    pub fn eg_points(&self) -> Vec<Pt> {
        let keys = self.state_keys();
        let key_of = desckeys::grouper(&keys);
        let g = sget(&self.state, &["surface", "groups"]);
        self.points
            .iter()
            .filter(|p| {
                p.z.is_some() && {
                    let u = g
                        .and_then(|g| g.get(key_of(p)))
                        .filter(|v| crate::js::truthy(Some(v)))
                        .map_or("points".into(), crate::js::to_js_string);
                    u == "points"
                }
            })
            .cloned()
            .collect()
    }
    fn zpts(p: &[Pt]) -> Vec<ZPt> {
        p.iter().map(|q| ZPt { x: q.x, y: q.y, z: q.z }).collect()
    }
    fn tin_of(v: &Value) -> (Vec<Option<P3>>, Vec<Vec<f64>>) {
        let pts = arr(v.get("pts")).iter().map(|p| if p.is_object() { Some(crate::geo::read_p3(p)) } else { None }).collect();
        let faces = arr(v.get("faces")).iter().map(|f| arr(Some(f)).iter().map(|x| crate::js::numf(Some(x))).collect()).collect();
        (pts, faces)
    }
    fn boundary(&self) -> Option<Vec<P2>> {
        sget(&self.state, &["surface", "boundary"]).filter(|b| b.is_array()).map(|b| crate::geo::read_p2s(Some(b)))
    }
    fn max_edge(&self) -> f64 {
        crate::js::number_or0(sget(&self.state, &["surface", "maxEdge"]))
    }
    fn has_tin(&self) -> bool {
        crate::js::truthy(sget(&self.state, &["surface", "tin"]))
    }
    /// for terrains.rs: whether the existing ground is a TIN (the TIN's triangles are the grading base points)
    pub(crate) fn has_tin_for_terrains(&self) -> bool {
        self.has_tin()
    }
    /// for terrains.rs: survey points as elevation points
    pub(crate) fn zpts_for_terrains(p: &[Pt]) -> Vec<ZPt> {
        Project::zpts(p)
    }
    /// for terrains.rs: the existing ground's boundary and max edge
    pub(crate) fn boundary_for_terrains(&self) -> Option<Vec<P2>> {
        self.boundary()
    }
    pub(crate) fn max_edge_for_terrains(&self) -> f64 {
        self.max_edge()
    }
    /// `mergeShape(shape)`: the outline a clip boundary takes its shape from (a group, a closed feature line, a parcel or a pad).
    pub fn merge_shape(&self, shape: &Value) -> Option<Vec<P2>> {
        merge_shape_of(&self.state, &self.points, self.units(), shape)
    }
    /// `groundAreas()`: [{ id, name, poly, method, power?, q?, acc? }] — a clip's own gridding method where its shape is there.
    pub fn ground_areas(&self) -> Vec<crate::gridding::GridArea> {
        let s = &self.state;
        if sget(s, &["surface", "tin"]).is_some_and(|v| crate::js::truthy(Some(v))) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for c in arr(sget(s, &["merge", "clips"])) {
            let Some(g) = c.get("grid").filter(|g| g.is_object()) else { continue };
            let Some(shape) = c.get("shape") else { continue };
            let Some(poly) = merge_shape_of(s, &self.points, self.units(), shape) else { continue };
            if poly.len() < 3 {
                continue;
            }
            let f = |k: &str| g.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(f64::NAN);
            out.push(crate::gridding::GridArea {
                name: crate::js::string_or_empty(c.get("name")),
                poly,
                method: crate::js::string_or_empty(g.get("method")),
                power: f("power"),
                q: f("q"),
                acc: f("acc"),
            });
        }
        out
    }
    fn ground_areas_values(&self) -> Vec<Value> {
        let s = &self.state;
        if sget(s, &["surface", "tin"]).is_some_and(|v| crate::js::truthy(Some(v))) {
            return Vec::new();
        }
        let mut out: Vec<Value> = Vec::new();
        for c in arr(sget(s, &["merge", "clips"])) {
            let Some(g) = c.get("grid").filter(|g| g.is_object()) else { continue };
            let Some(shape) = c.get("shape") else { continue };
            let Some(poly) = merge_shape_of(s, &self.points, self.units(), shape) else { continue };
            if poly.len() < 3 {
                continue;
            }
            let mut m = Map::new();
            m.insert("id".into(), c.get("id").cloned().unwrap_or(Value::Null));
            m.insert("name".into(), c.get("name").cloned().unwrap_or(Value::Null));
            m.insert("poly".into(), p2_ring_json(&poly));
            for (k, v) in g.as_object().cloned().unwrap_or_default() {
                m.insert(k, v);
            }
            out.push(Value::Object(m));
        }
        out
    }
    /// `mergeDeps()`: the merge record and the outlines its clips take.
    fn merge_deps(&self) -> String {
        let Some(m) = self.state.get("merge").filter(|m| crate::js::truthy(Some(m))) else { return String::new() };
        let shapes: Vec<Value> = arr(m.get("clips"))
            .iter()
            .map(|c| c.get("shape").and_then(|sh| self.merge_shape(sh)).map(|p| p2_ring_json(&p)).unwrap_or(Value::Null))
            .collect();
        js_stringify(&json!([m, shapes]))
    }
    /// `gridEg(...)` over the project's ground with the merge areas (and an optional TIN base for a triangulated whole).
    fn grid_ground(p: &mut Project, areas: &[crate::gridding::GridArea], base: Option<&Surface>) -> tin::Built {
        let method = sget(&p.state, &["surface", "method"]).and_then(Value::as_str).unwrap_or("tin").to_string();
        let second = method == "cokriging";
        let grid_pts: Vec<crate::gridding::GridPoint> = if second {
            p.eg_points_with_second()
        } else {
            p.eg_points().iter().map(|q| crate::gridding::GridPoint { x: q.x, y: q.y, z: q.z.unwrap_or(f64::NAN), v: None }).collect()
        };
        let lines: Vec<Vec<P3>> = p.eg_breaklines().iter().map(|b| b.pts.clone()).collect();
        let bnd = p.boundary();
        let mut r =
            crate::gridding::grid_eg(sget(&p.state, &["surface"]).unwrap_or(&Value::Null), &grid_pts, &lines, bnd.as_deref(), areas, base);
        let edits = arr(sget(&p.state, &["surface", "edits"])).to_vec();
        if !edits.is_empty() {
            r.report.notes.push(t("se.note.method", &[]));
        }
        r
    }
    /// `eg()`.
    pub fn eg(&mut self) -> Arc<Built> {
        let deps = self.surface_deps();
        self.memo("eg", deps, |p| {
            if let Some(tin) = sget(&p.state, &["surface", "tin"]).filter(|v| crate::js::truthy(Some(v))) {
                let (pts, faces) = Project::tin_of(tin);
                let built = tin::surface_from_faces(&pts, &faces);
                let edits = arr(sget(&p.state, &["surface", "edits"])).to_vec();
                let base = if !edits.is_empty() { crate::surface_edit::edit_tin(built, &edits) } else { built };
                return p.lay_existing_terrains(base);
            }
            let no_bl = arr(sget(&p.state, &["surface", "breaklines"])).is_empty();
            if p.points.is_empty() && no_bl && !p.features().iter().any(|f| f.use_ == "eg") {
                return Built { surface: None, report: tin::Report::default() };
            }
            let raw_method = sget(&p.state, &["surface", "method"]).and_then(Value::as_str).unwrap_or("");
            let default_tin = raw_method.is_empty() || raw_method == "tin";
            let method_key = (!raw_method.is_empty() && raw_method != "tin").then(|| raw_method.to_string());
            let areas = p.ground_areas();
            let flat_fix = crate::js::number_or0(sget(&p.state, &["surface", "flatFix"]));
            if !areas.is_empty() && !(default_tin && flat_fix > 0.0) && default_tin {
                let pts = Project::zpts(&p.eg_points());
                let bl = p.eg_breaklines();
                let bnd = p.boundary();
                let me = p.max_edge();
                let base = tin::build_surface(&pts, &bl, bnd.as_deref(), me);
                if let Some(s) = base.surface.as_ref() {
                    let r = Project::grid_ground(p, &areas, Some(s));
                    return p.lay_existing_terrains(r);
                }
            }
            if method_key.is_some() {
                let r = Project::grid_ground(p, &areas, None);
                return p.lay_existing_terrains(r);
            }
            let pts = Project::zpts(&p.eg_points());
            let bl = p.eg_breaklines();
            let bnd = p.boundary();
            if flat_fix > 0.0
                && let Ok(g) = crate::ground_surface::build_ground(
                    &pts,
                    &bl,
                    bnd.as_deref(),
                    p.max_edge(),
                    0.0,
                    "nearest",
                    true,
                    flat_fix,
                    3,
                    f64::INFINITY,
                )
            {
                return p.lay_existing_terrains(g.built);
            }
            let edits = arr(sget(&p.state, &["surface", "edits"])).to_vec();
            let base = if !edits.is_empty() {
                crate::surface_edit::build_edited(&pts, &bl, bnd.as_deref(), p.max_edge(), &edits)
            } else {
                tin::build_surface(&pts, &bl, bnd.as_deref(), p.max_edge())
            };
            p.lay_existing_terrains(base)
        })
    }
    /// `contours()` of the existing ground.
    pub fn contours(&mut self) -> Arc<Vec<tin::Contour>> {
        let eg = self.eg();
        let Some(s) = eg.surface.as_ref() else { return Arc::new(Vec::new()) };
        self.contours_memo(s, "eg")
    }
    /// `contours(graded().surface, 'fg')`. Like 0.5, the memo key holds the grading inputs, not the surface itself.
    pub fn contours_fg(&mut self) -> Arc<Vec<tin::Contour>> {
        let g = self.graded();
        let Some(s) = g.surface.as_ref() else { return Arc::new(Vec::new()) };
        self.contours_memo(s, "fg")
    }
    fn contours_memo(&mut self, s: &Surface, tag: &str) -> Arc<Vec<tin::Contour>> {
        let interval = crate::js::number_or0(sget(&self.state, &["display", "interval"]));
        let pads = if tag == "eg" { String::new() } else { self.grade_deps() };
        let deps = format!(
            "{}|{}|{}|{}",
            self.surface_deps(),
            pads,
            num_to_string(crate::js::number(sget(&self.state, &["display", "interval"]))),
            crate::js::string_of(sget(&self.state, &["display", "smooth"]))
        );
        let iv = if interval != 0.0 { interval } else { 1.0 };
        // 0.9.1: the display's contour smoothing (contour-smooth.js); absent / none / unknown = the traced lines
        let smooth = sget(&self.state, &["display", "smooth"]).and_then(Value::as_str).unwrap_or("none").to_string();
        self.memo(&format!("contours:{tag}"), deps, |_| {
            crate::contour_smooth::smooth_contours(s, iv, &smooth, 0.0, 2000.0).unwrap_or_default()
        })
    }
    /// `alignment(a)`.
    pub fn alignment(&mut self, a: &Value) -> Arc<Alignment> {
        let id = crate::js::string_of(a.get("id"));
        let deps =
            js_stringify(&Value::Array(vec![a.get("pis").cloned().unwrap_or(Value::Null), a.get("start").cloned().unwrap_or(Value::Null)]));
        let pis: Vec<alignment::Pi> = arr(a.get("pis")).iter().map(alignment::read_pi).collect();
        let start = crate::js::number_or0(a.get("start"));
        self.memo(&format!("al:{id}"), deps, |_| alignment::build_alignment(&pis, start))
    }
    /// `egProfile(a)`.
    pub fn eg_profile(&mut self, a: &Value) -> Arc<Vec<StaZ>> {
        let al = self.alignment(a);
        let eg = self.eg();
        let deps = format!(
            "{}{}",
            self.surface_deps(),
            js_stringify(&Value::Array(vec![a.get("pis").cloned().unwrap_or(Value::Null), a.get("start").cloned().unwrap_or(Value::Null)]))
        );
        let id = crate::js::string_of(a.get("id"));
        self.memo(&format!("eg:{id}"), deps, |_| profile::sample_surface(eg.surface.as_ref(), &al, f64::NAN))
    }
    /// `designProfile(a)`.
    pub fn design_profile(&mut self, a: &Value) -> Arc<Profile> {
        let id = crate::js::string_of(a.get("id"));
        let deps = js_stringify(a.get("pvis").unwrap_or(&Value::Null));
        let pv: Vec<profile::Pvi> = arr(a.get("pvis")).iter().map(profile::read_pvi).collect();
        self.memo(&format!("fg:{id}"), deps, |_| profile::build_profile(&pv))
    }
    pub(crate) fn grade_deps(&self) -> String {
        let pads = self.state.get("pads").cloned().unwrap_or(Value::Null);
        let als: Vec<Value> = arr(self.state.get("alignments"))
            .iter()
            .filter(|a| a.get("corridor").and_then(|c| c.get("on")).is_some_and(|v| crate::js::truthy(Some(v))))
            .cloned()
            .collect();
        let fs: Vec<Value> =
            arr(self.state.get("features")).iter().filter(|f| f.get("use").and_then(Value::as_str) == Some("design")).cloned().collect();
        let td = crate::terrains::terrain_deps(&self.state, self.points_version);
        format!(
            "{}|{}|{}",
            js_stringify(&Value::Array(vec![pads, Value::Array(als), Value::Array(fs)])),
            td,
            js_stringify(self.state.get("proposedFrom").unwrap_or(&Value::Null))
        ) + &crate::feature_groups::group_deps(&self.state, self.points_version)
            + &self.merge_deps()
            + &crate::feature_templates::feature_template_deps(&self.state)
    }

    /// feature-templates.js `featureTemplateRig(ft)`.
    pub fn feature_template_rig(&mut self, ft: &Value) -> crate::feature_templates::Rig {
        crate::feature_templates::rig(&self.state, self.units(), ft)
    }
    /// feature-templates.js `featureTemplateLines(ft)`: the design lines against the existing ground.
    pub fn feature_template_lines(&mut self, ft: &Value) -> Vec<Value> {
        let units = self.units().to_string();
        let eg = self.eg();
        crate::feature_templates::feature_template_lines(&self.state, &units, eg.surface.as_ref(), ft)
    }
    /// materials(): corridor components summed by name / material / kind, then the terrain templates' layers.
    pub fn materials(&mut self) -> Vec<Value> {
        let mut out = Vec::new();
        let g = self.graded();
        for it in &g.items {
            if it.kind != "corridor" && it.kind != "ftemplate" {
                continue;
            }
            let mut by: Vec<(String, Value)> = Vec::new();
            for c in arr(it.info.get("components")) {
                let key = format!(
                    "{}|{}|{}",
                    crate::js::string_of(c.get("name")),
                    crate::js::string_of(c.get("material")),
                    crate::js::string_of(c.get("kind"))
                );
                match by.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, r)) => {
                        if let Some(m) = r.as_object_mut() {
                            let vol = m.get("volume").and_then(Value::as_f64).unwrap_or(0.0)
                                + c.get("volume").and_then(Value::as_f64).unwrap_or(0.0);
                            m.insert("volume".into(), crate::js::jnum(vol));
                            if m.contains_key("maxH") {
                                let mh = m
                                    .get("maxH")
                                    .and_then(Value::as_f64)
                                    .unwrap_or(0.0)
                                    .max(c.get("maxH").and_then(Value::as_f64).unwrap_or(0.0));
                                m.insert("maxH".into(), crate::js::jnum(mh));
                            }
                        }
                    }
                    None => {
                        let mut m = Map::new();
                        m.insert("source".into(), Value::String("corridor".into()));
                        m.insert("id".into(), it.id.clone());
                        m.insert("item".into(), Value::String(it.name.clone()));
                        m.insert("name".into(), c.get("name").cloned().unwrap_or(Value::Null));
                        m.insert("material".into(), c.get("material").cloned().unwrap_or(Value::Null));
                        m.insert("kind".into(), c.get("kind").cloned().unwrap_or(Value::Null));
                        m.insert("volume".into(), c.get("volume").cloned().unwrap_or(json!(0)));
                        if c.get("wall").is_some() {
                            m.insert("wall".into(), Value::Bool(true));
                            m.insert("maxH".into(), c.get("maxH").cloned().unwrap_or(json!(0)));
                        }
                        by.push((key, Value::Object(m)));
                    }
                }
            }
            out.extend(by.into_iter().map(|(_, v)| v));
        }
        for r in self.terrain_results() {
            if r.get("q").and_then(|q| q.get("ok")).and_then(Value::as_bool) != Some(true) {
                continue;
            }
            for l in arr(r.get("q").and_then(|q| q.get("layers"))) {
                out.push(json!({
                    "source": "terrain", "id": r.get("id"), "item": r.get("name"),
                    "name": l.get("name"), "material": l.get("material"), "kind": l.get("kind"),
                    "volume": l.get("volume"), "area": l.get("planArea"), "where": l.get("where"), "t": l.get("t")
                }));
            }
        }
        out
    }
    /// A pad from the project's (or a script's) JSON, with its sides cleaned.
    pub(crate) fn pad_from_value(p: &Value, units: &str) -> Option<Pad> {
        let pts = crate::geo::read_pzs(p.get("pts"));
        if pts.len() < 3 {
            return None;
        }
        let opts = p.get("options");
        let o = |k: &str| opts.and_then(|o| o.get(k)).map_or(f64::NAN, |v| crate::js::numf(Some(v)));
        Some(Pad {
            pts,
            z: crate::js::number(p.get("z")),
            cut: crate::js::number(p.get("cut")),
            fill: crate::js::number(p.get("fill")),
            name: crate::js::string_or_empty(p.get("name")),
            spacing: o("spacing"),
            fan_step: o("fanStep"),
            max_dist: o("maxDist"),
            sides: crate::sides::clean_sides(p.get("sides"), units, 10000).unwrap_or(Value::Null),
            id: p.get("id").cloned().unwrap_or(Value::Null),
            about: json!({ "kind": "pad", "id": p.get("id").cloned().unwrap_or(Value::Null) }),
        })
    }

    /// `graded()`.
    pub fn graded(&mut self) -> Arc<GradedResult> {
        let deps = format!("{}|{}", self.surface_deps(), self.grade_deps());
        if let Some((d, v)) = self.cache.get("graded")
            && *d == deps
            && let Ok(v) = Arc::clone(v).downcast::<GradedResult>()
        {
            return v;
        }
        let r = self.compute_graded();
        let r = Arc::new(r);
        self.cache.insert("graded".into(), (deps, r.clone() as Arc<dyn std::any::Any + Send + Sync>));
        r
    }
    fn compute_graded(&mut self) -> GradedResult {
        let eg = self.eg();
        let units = self.units().to_string();
        // items: corridors, closed design feature lines, pads
        struct Spec {
            id: Value,
            kind: &'static str,
            name: String,
            item: SpecItem,
        }
        enum SpecItem {
            Corridor(Arc<Alignment>, Arc<Profile>, Assembly),
            FTemplate(Arc<Alignment>, Arc<Profile>, Assembly, String),
            FTError(Vec<String>),
            Pad(Pad),
            Outline(Vec<P3>),
            Terrain(Value, Box<crate::terrains::TerrainBuild>),
        }
        let mut specs: Vec<Spec> = Vec::new();
        let als: Vec<Value> = arr(self.state.get("alignments")).to_vec();
        // 0.13 WB.10: the point-control sources — every alignment with its design profile, and the built offset alignments
        let mut ctl_alignments: Vec<(String, String, crate::alignment::Alignment, Option<crate::profile::Profile>)> = Vec::new();
        for a in &als {
            let id = crate::js::string_of(a.get("id"));
            let name = crate::js::string_of(a.get("name"));
            let al = self.alignment(a);
            let prof = self.design_profile(a);
            ctl_alignments.push((id, name, al.as_ref().clone(), Some(prof.as_ref().clone())));
        }
        let raw_offsets: Vec<Value> = arr(self.state.get("offsetAlignments")).to_vec();
        let mut ctl_offsets: Vec<(String, String, String, crate::offset_alignment::OffsetAlignment)> = Vec::new();
        for rec in &raw_offsets {
            let Some(c) = crate::offset_alignment::clean_offset_alignment(Some(rec)) else { continue };
            let parent = c.get("parent").and_then(Value::as_str).unwrap_or("").to_string();
            let Some((_, _, al, prof)) = ctl_alignments.iter().find(|(id, _, _, _)| *id == parent) else { continue };
            let oa = crate::offset_alignment::build_offset_alignment(&c, Some(al), prof.as_ref());
            let id = c.get("id").and_then(Value::as_str).map(str::to_string).unwrap_or_default();
            let name = c.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            ctl_offsets.push((id, name, parent, oa));
        }
        // 0.13.2 #2598: the target lines — every feature line (flattened), alignment and offset alignment
        let feature_lines: HashMap<String, Vec<Value>> = {
            let fvs = arr(self.state.get("features")).to_vec();
            let fs = self.features();
            let mut m: HashMap<String, Vec<Value>> = HashMap::new();
            for (fv, f) in fvs.iter().zip(fs.iter()) {
                if let Some(id) = fv.get("id").and_then(Value::as_str) {
                    let pts: Vec<Value> = crate::featureline::flatten_feature(f)
                        .into_iter()
                        .map(|q| json!({ "x": crate::js::jnum(q.x), "y": crate::js::jnum(q.y), "z": crate::js::jnum(q.z) }))
                        .collect();
                    m.insert(id.to_string(), pts);
                }
            }
            m
        };
        let align_lines: HashMap<String, Vec<Value>> = ctl_alignments
            .iter()
            .filter_map(|(id, _, al, pr)| crate::target_lines::alignment_line(al, pr.as_ref(), &units).map(|l| (id.clone(), l)))
            .collect();
        let offset_lines: HashMap<String, Vec<Value>> =
            ctl_offsets.iter().filter_map(|(id, _, _, oa)| crate::target_lines::offset_line(oa, &units).map(|l| (id.clone(), l))).collect();
        for a in &als {
            // 0.9 SU.1110: every corridor on, alignment order — the alignment's own (id = its id) then its others (cr<n>)
            let aid = crate::js::string_of(a.get("id"));
            let aname = crate::js::string_of(a.get("name"));
            let mut entries: Vec<(String, Value)> = Vec::new();
            if a.get("corridor").is_some_and(|c| crate::js::truthy(Some(c.get("on").unwrap_or(&Value::Null)))) {
                entries.push((aid.clone(), a.get("corridor").cloned().unwrap_or(Value::Null)));
            }
            for c in arr(a.get("corridors")) {
                if !crate::js::truthy(c.get("on")) {
                    continue;
                }
                let Some(cid) = c.get("id").and_then(Value::as_str) else { continue };
                entries.push((cid.to_string(), c.clone()));
            }
            if entries.is_empty() {
                continue;
            }
            let al = self.alignment(a);
            let prof = self.design_profile(a);
            for (cid, cobj) in entries {
                // the project's corridor templates (0.9 SU.1110): the corridor object names them by id
                let mut cj = cobj.clone();
                if !arr(self.state.get("templates")).is_empty()
                    && let Some(o) = cj.as_object_mut()
                {
                    o.insert("templates".into(), Value::Array(arr(self.state.get("templates")).to_vec()));
                }
                let mut asm = corridor::read_assembly(&cj, &units);
                resolve_corridor_target_lines(&mut asm, &feature_lines, &align_lines, &offset_lines);
                asm.ctl_env = Some(std::sync::Arc::new(corridor::CtlEnv {
                    alignment_id: cid.clone(),
                    alignments: ctl_alignments.clone(),
                    offsets: ctl_offsets.clone(),
                }));
                let name = if cid == aid {
                    tr!("project.corridor", name = aname.as_str())
                } else {
                    let n = crate::js::string_of(cobj.get("name"));
                    if n.is_empty() { tr!("project.corridor", name = aname.as_str()) } else { n }
                };
                specs.push(Spec { id: json!(cid), kind: "corridor", name, item: SpecItem::Corridor(al.clone(), prof.clone(), asm) });
            }
        }
        let ft_list: Vec<Value> = arr(self.state.get("featureTemplates")).to_vec();
        for ft in &ft_list {
            if ft.get("on") == Some(&Value::Bool(false)) {
                continue;
            }
            let r = crate::feature_templates::rig(&self.state, &units, ft);
            if !r.ok {
                specs.push(Spec {
                    id: ft.get("id").cloned().unwrap_or(Value::Null),
                    kind: "ftemplate",
                    name: crate::js::string_or_empty(ft.get("name")),
                    item: SpecItem::FTError(r.problems),
                });
                continue;
            }
            let (Some(al), Some(prof), Some(mut asm)) = (r.al, r.prof, r.asm) else { continue };
            asm.ctl_env = Some(std::sync::Arc::new(corridor::CtlEnv {
                alignment_id: String::new(),
                alignments: ctl_alignments.clone(),
                offsets: ctl_offsets.clone(),
            }));
            specs.push(Spec {
                id: ft.get("id").cloned().unwrap_or(Value::Null),
                kind: "ftemplate",
                name: crate::js::string_or_empty(ft.get("name")),
                item: SpecItem::FTemplate(al, prof, asm, crate::js::string_or_empty(ft.get("line"))),
            });
        }
        for (fv, f) in arr(self.state.get("features")).iter().zip(self.features()) {
            match featureline::feature_item(&f) {
                Some(FeatureItem::Pad(p)) => specs.push(Spec {
                    id: fv.get("id").cloned().unwrap_or(Value::Null),
                    kind: "feature",
                    name: f.name.clone(),
                    item: SpecItem::Pad(*p),
                }),
                Some(FeatureItem::Outline(pts)) => specs.push(Spec {
                    id: fv.get("id").cloned().unwrap_or(Value::Null),
                    kind: "feature",
                    name: f.name.clone(),
                    item: SpecItem::Outline(pts),
                }),
                None => {}
            }
        }
        for p in arr(self.state.get("pads")) {
            let Some(pad) = Project::pad_from_value(p, &units) else { continue };
            specs.push(Spec {
                id: p.get("id").cloned().unwrap_or(Value::Null),
                kind: "pad",
                name: crate::js::string_or_empty(p.get("name")),
                item: SpecItem::Pad(pad),
            });
        }
        let terrains_only = self.state.get("proposedFrom").and_then(Value::as_str) == Some("terrains");
        let glist: Vec<Value> = arr(self.state.get("featureGroups")).to_vec();
        for g in &glist {
            if g.get("on") == Some(&Value::Bool(false)) {
                continue;
            }
            let (g2, st2) = crate::feature_templates::group_with_template_lines(&self.state, &units, eg.surface.as_ref(), g);
            let built = crate::feature_groups::group_built(&st2, &self.points, &units, &g2);
            specs.push(Spec {
                id: g.get("id").cloned().unwrap_or(Value::Null),
                kind: "group",
                name: crate::js::string_or_empty(g.get("name")),
                item: SpecItem::Terrain(crate::feature_groups::group_as_terrain(&g2), Box::new(built)),
            });
        }
        let tlist: Vec<Value> = arr(self.state.get("terrains")).to_vec();
        for tn in &tlist {
            if tn.get("on") == Some(&Value::Bool(false)) || crate::terrains::use_of(tn) != "design" {
                continue;
            }
            let own = !arr(tn.get("features")).is_empty()
                || !arr(tn.get("points")).is_empty()
                || crate::js::truthy(tn.get("boundary"))
                || !arr(tn.get("holes")).is_empty();
            let objs = !arr(tn.get("objects")).is_empty();
            if !terrains_only && objs && !own {
                continue; // a terrain of objects only is not laid in a second time in the design-objects mode
            }
            let built = self.terrain_built(tn);
            specs.push(Spec {
                id: tn.get("id").cloned().unwrap_or(Value::Null),
                kind: "terrain",
                name: crate::js::string_or_empty(tn.get("name")),
                item: SpecItem::Terrain(tn.clone(), Box::new(built)),
            });
        }
        let Some(eg_s) = eg.surface.as_ref() else { return GradedResult::default() };
        if specs.is_empty() {
            return GradedResult::default();
        }
        let merge = self.state.get("merge").filter(|m| crate::js::truthy(Some(m))).cloned().unwrap_or(Value::Null);
        if merge.as_object().is_some_and(|m| !m.is_empty()) {
            specs.sort_by(|a, b| {
                let ida = crate::js::string_of(Some(&a.id));
                let idb = crate::js::string_of(Some(&b.id));
                crate::js::ord(crate::surface_merge::order_of(&merge, &ida) - crate::surface_merge::order_of(&merge, &idb))
            });
        }
        let mut in_groups: HashMap<String, Vec<String>> = HashMap::new();
        for g in arr(self.state.get("featureGroups")) {
            if g.get("on") == Some(&Value::Bool(false)) {
                continue;
            }
            let gid = crate::js::string_of(g.get("id"));
            for mb in arr(g.get("members")) {
                if mb.get("kind").and_then(Value::as_str) == Some("line") {
                    in_groups.entry(crate::js::string_of(mb.get("id"))).or_default().push(gid.clone());
                }
            }
        }
        let spec_clips: Vec<Option<crate::surface_merge::Clips>> = specs
            .iter()
            .map(|s| {
                let id = crate::js::string_of(Some(&s.id));
                let also = in_groups.get(&id).cloned().unwrap_or_default();
                crate::surface_merge::clips_for(&merge, &id, &|sh: &Value| merge_shape_of(&self.state, &self.points, &units, sh), &also)
            })
            .collect();
        let has_tin = self.has_tin();
        let (base_pts, base_bl): (Vec<ZPt>, Vec<Breakline>) = if has_tin {
            (eg_s.to_faces().0.iter().map(|p| ZPt { x: p.x, y: p.y, z: Some(p.z) }).collect(), Vec::new())
        } else {
            (Project::zpts(&self.eg_points()), self.eg_breaklines())
        };
        let bnd = if has_tin { None } else { self.boundary() };
        let me = if has_tin { 0.0 } else { self.max_edge() };
        let build = |pts: &[ZPt], bls: &[Breakline]| tin::build_surface(pts, bls, bnd.as_deref(), me);
        // typed corridor infos are kept from the patch closures
        let lines_out: std::cell::RefCell<Vec<Option<Vec<(String, Vec<P3>)>>>> = std::cell::RefCell::new(Vec::new());
        let items: Vec<(String, Item)> = specs
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let item = match &s.item {
                    SpecItem::Pad(p) => Item::Pad(Box::new(p.clone())),
                    SpecItem::Outline(pts) => {
                        let name = s.name.clone();
                        let pts = pts.clone();
                        Item::Patch(Box::new(move |_s: &Surface| featureline::outline_patch(&name, &pts)))
                    }
                    SpecItem::Terrain(t, b) => {
                        let t = t.clone();
                        let b = b.clone();
                        Item::Patch(Box::new(move |surf: &Surface| crate::terrains::terrain_patch(&t, &b, surf)))
                    }
                    SpecItem::Corridor(al, prof, asm) => {
                        let lo = &lines_out;
                        Item::Patch(Box::new(move |surf: &Surface| {
                            let cp = corridor::corridor_patch(surf, Some(al), Some(prof), asm);
                            let lines: Vec<(String, Vec<P3>)> = cp
                                .info
                                .lines
                                .iter()
                                .map(|(n, v)| (n.clone(), v.iter().map(|q| P3 { x: q.x, y: q.y, z: q.z }).collect()))
                                .collect();
                            let mut l = lo.borrow_mut();
                            while l.len() <= k {
                                l.push(None);
                            }
                            if let Some(slot) = l.get_mut(k) {
                                *slot = Some(lines);
                            }
                            cp.patch
                        }))
                    }
                    SpecItem::FTError(problems) => {
                        let problems = problems.clone();
                        Item::Patch(Box::new(move |_surf: &Surface| crate::grading::Patch {
                            problems: problems.clone(),
                            region: None,
                            points: Vec::new(),
                            breaklines: Vec::new(),
                            info: json!({ "sections": [], "lines": {} }),
                            ..crate::grading::Patch::default()
                        }))
                    }
                    SpecItem::FTemplate(al, prof, asm, line) => {
                        let lo = &lines_out;
                        let line = line.clone();
                        Item::Patch(Box::new(move |surf: &Surface| {
                            let mut cp = corridor::corridor_patch(surf, Some(al), Some(prof), asm);
                            if let Some(o) = cp.patch.info.as_object_mut() {
                                o.insert("featureLine".into(), Value::String(line.clone()));
                                if let Some(fi) = o.get("info").and_then(Value::as_object).cloned() {
                                    let mut m = fi;
                                    m.insert("featureLine".into(), Value::String(line.clone()));
                                    o.insert("info".into(), Value::Object(m));
                                }
                            }
                            let lines: Vec<(String, Vec<P3>)> = cp
                                .info
                                .lines
                                .iter()
                                .map(|(n, v)| (n.clone(), v.iter().map(|q| P3 { x: q.x, y: q.y, z: q.z }).collect()))
                                .collect();
                            let mut l = lo.borrow_mut();
                            while l.len() <= k {
                                l.push(None);
                            }
                            if let Some(slot) = l.get_mut(k) {
                                *slot = Some(lines);
                            }
                            cp.patch
                        }))
                    }
                };
                let item = if terrains_only && s.kind != "terrain" { Item::InfoOnly(Box::new(item)) } else { item };
                let item = match spec_clips.get(k).cloned().flatten() {
                    Some(c) if !matches!(item, Item::InfoOnly(_)) => Item::Clipped(Box::new(item), c),
                    _ => item,
                };
                (s.name.clone(), item)
            })
            .collect();
        let g = grading::graded_surface(eg_s, &base_pts, &base_bl, &items, &build);
        drop(items);
        let lines = lines_out.into_inner();
        let mut out = GradedResult {
            surface: g.surface.map(Arc::new),
            notes: g.notes,
            errors: g.errors,
            report_items: g.items_report.clone(),
            regions: g.regions.clone(),
            extra_regions: g.extra.clone(),
            items: Vec::new(),
        };
        for (i, info) in g.infos.into_iter().enumerate() {
            let Some(s) = specs.get(i) else { continue };
            out.items.push(GradedItem {
                id: s.id.clone(),
                kind: s.kind,
                name: s.name.clone(),
                problems: g.items_report.get(i).map(|x| x.1.clone()).unwrap_or_default(),
                region: g.regions.get(i).cloned().flatten(),
                info,
                lines: lines.get(i).cloned().flatten(),
                shown: None,
            });
        }
        mark_shown(&mut out);
        out
    }

    /// `sections(a)` → None without sample lines (or a bad alignment).
    pub fn sections(&mut self, a: &Value) -> Option<Arc<SectionSet>> {
        let sampling = a.get("sampling").filter(|s| crate::js::truthy(Some(s)))?;
        let al = self.alignment(a);
        if !al.ok() {
            return None;
        }
        let id = crate::js::string_of(a.get("id"));
        let deps = format!(
            "{}|{}|{}|{}",
            self.surface_deps(),
            self.grade_deps(),
            self.terrain_tpl_deps(),
            js_stringify(&Value::Array(vec![
                a.get("pis").cloned().unwrap_or(Value::Null),
                a.get("start").cloned().unwrap_or(Value::Null),
                sampling.clone()
            ]))
        );
        let smp = sections::read_sampling(sampling);
        if let Some((d, v)) = self.cache.get(&format!("sec:{id}"))
            && *d == deps
            && let Ok(v) = Arc::clone(v).downcast::<SectionSet>()
        {
            return Some(v);
        }
        let eg = self.eg();
        let g = self.graded();
        let cor = g.items.iter().find(|x| x.kind == "corridor" && x.id.as_str() == Some(id.as_str()));
        let regions: Vec<Vec<P3>> = g.all_regions();
        let design = g.surface.as_deref().or(eg.surface.as_ref());
        let is_ground = g.surface.is_none();
        let mut set = sections::build_sections(
            &al,
            eg.surface.as_ref(),
            design,
            is_ground,
            Some(&regions),
            cor.and_then(|c| c.lines.as_deref()),
            Some(&smp),
            f64::NAN,
            f64::NAN,
        );
        // 0.9 WB.6 / 0.12 #2116: the terrain templates' layers across every section and the bottom surface they make
        if !arr(self.state.get("terrainTemplates")).is_empty() {
            let sec_jsons: Vec<Value> = set.sections.iter().map(crate::js::J::j).collect();
            let bands_all: Vec<Vec<Value>> = sec_jsons.iter().map(|sj| crate::model_cut::section_bands(self, sj)).collect();
            for (i, sec) in set.sections.iter_mut().enumerate() {
                let Some(bands) = bands_all.get(i).filter(|b| !b.is_empty()) else { continue };
                let mut spans: Vec<(f64, f64, f64)> = Vec::new();
                for tm in bands {
                    for b in arr(tm.get("bands")) {
                        let bottom = b.get("bottom").and_then(Value::as_f64).unwrap_or(0.0);
                        let top = b.get("top").and_then(Value::as_f64).unwrap_or(0.0);
                        if bottom >= 0.0 {
                            continue;
                        }
                        for poly in arr(b.get("polys")) {
                            let os: Vec<f64> = arr(Some(poly)).iter().filter_map(|p| p.get("o").and_then(Value::as_f64)).collect();
                            if let (Some(lo), Some(hi)) = (os.iter().copied().reduce(f64::min), os.iter().copied().reduce(f64::max)) {
                                spans.push((lo, hi, bottom.min(top)));
                            }
                        }
                    }
                }
                if spans.is_empty() {
                    continue;
                }
                // the layer's cross-section area: the design lowered to the layer's bottom loses that much fill (and
                // what passes the ground becomes cut)
                let mut reduction = 0.0f64;
                for tm in bands {
                    for b in arr(tm.get("bands")) {
                        for poly in arr(b.get("polys")) {
                            let pts = arr(Some(poly));
                            let n = pts.len();
                            let mut area = 0.0;
                            for k in 0..n {
                                let p = pts.get(k).unwrap_or(&Value::Null);
                                let q = pts.get((k + 1) % n.max(1)).unwrap_or(&Value::Null);
                                area += p.get("o").and_then(Value::as_f64).unwrap_or(0.0)
                                    * q.get("z").and_then(Value::as_f64).unwrap_or(0.0)
                                    - q.get("o").and_then(Value::as_f64).unwrap_or(0.0) * p.get("z").and_then(Value::as_f64).unwrap_or(0.0);
                            }
                            reduction += (area / 2.0).abs();
                        }
                    }
                }
                let old_fill = sec.fill;
                let old_cut = sec.cut;
                let _ = (old_cut, old_fill);
                sec.extra.insert("fillTop".into(), crate::js::jnum(old_fill));
                sec.extra.insert("cutTop".into(), crate::js::jnum(old_cut));
                sec.fill = (old_fill - reduction).max(0.0);
                sec.cut = old_cut + (reduction - old_fill).max(0.0);
                let _ = (&mut sec.parts, &mut sec.design);
                sec.extra.insert("bands".into(), Value::Array(bands.clone()));
                let mut layer_items: Vec<Value> = Vec::new();
                for tm in bands {
                    let tag = crate::js::string_of(tm.get("id"));
                    for b in arr(tm.get("bands")) {
                        layer_items.extend(crate::model_cut::band_segments(std::slice::from_ref(b), &tag));
                    }
                }
                sec.extra.insert("layers".into(), Value::Array(layer_items));
            }
            // the rows and totals follow the adjusted areas
            let mut cum_cut = 0.0;
            let mut cum_fill = 0.0;
            set.rows.clear();
            for (i, s) in set.sections.iter().enumerate() {
                let (mut cut_vol, mut fill_vol) = (0.0, 0.0);
                if i > 0
                    && let Some(p) = set.sections.get(i - 1)
                {
                    let l = s.sta - p.sta;
                    cut_vol = ((p.cut + s.cut) / 2.0) * l;
                    fill_vol = ((p.fill + s.fill) / 2.0) * l;
                }
                cum_cut += cut_vol;
                cum_fill += fill_vol;
                set.rows.push(sections::Row { sta: s.sta, cut: s.cut, fill: s.fill, cut_vol, fill_vol, cum_cut, cum_fill });
            }
            set.total_cut = cum_cut;
            set.total_fill = cum_fill;
        }
        let set = Arc::new(set);
        self.cache.insert(format!("sec:{id}"), (deps, set.clone() as Arc<dyn std::any::Any + Send + Sync>));
        Some(set)
    }

    /// `volumes(cell)` → None when nothing is graded.
    pub fn volumes(&mut self, cell: f64) -> Option<Value> {
        let g = self.graded();
        let eg = self.eg();
        let (Some(gs), Some(es)) = (g.surface.as_ref(), eg.surface.as_ref()) else { return None };
        let regions: Vec<Vec<P3>> = g.all_regions();
        if regions.is_empty() {
            return None;
        }
        let total = grading::grid_volume(es, gs, cell, Some(&regions), None, 4e6);
        // 0.12 #2167: a cell belongs to the LAST item whose outline holds it (the one on top), so the rows add up
        let owners = g.owners();
        let mut listed: Vec<bool> = g.items.iter().map(|it| it.region.is_some() && it.kind != "breakline").collect();
        listed.resize(g.regions.len(), false);
        let regions_flat: Vec<Option<Vec<P3>>> =
            g.regions.iter().cloned().chain(g.extra_regions.iter().map(|(_, r)| Some(r.clone()))).collect();
        let regions_p2: Vec<Option<Vec<P2>>> =
            regions_flat.iter().map(|r| r.as_ref().map(|pts| pts.iter().map(|p| P2 { x: p.x, y: p.y }).collect())).collect();
        let mut items = Vec::new();
        for (idx, it) in g.items.iter().enumerate() {
            if !(it.region.is_some() && it.kind != "breakline") {
                continue;
            }
            let o = crate::surface_merge::owned(&regions_p2, &owners, idx, &|k| listed.get(k).copied().unwrap_or(false));
            let mine_p3: Vec<Vec<P3>> = o.mine.iter().map(|r| r.iter().map(|p| P3 { x: p.x, y: p.y, z: 0.0 }).collect()).collect();
            let later_p3: Vec<Vec<P3>> = o.later.iter().map(|r| r.iter().map(|p| P3 { x: p.x, y: p.y, z: 0.0 }).collect()).collect();
            let v = grading::grid_volume_not(es, gs, total.cell, Some(&mine_p3), Some(&later_p3), None, 4e6);
            let mut m = Map::new();
            m.insert("id".into(), it.id.clone());
            m.insert("name".into(), Value::String(it.name.clone()));
            if let Value::Object(vm) = v.j() {
                m.extend(vm);
            }
            if !later_p3.is_empty() {
                m.insert("under".into(), Value::Bool(true));
            }
            if let Some(clip) = it.info.get("clip").filter(|c| crate::js::truthy(Some(c))) {
                m.insert("clip".into(), clip.clone());
            }
            items.push(Value::Object(m));
        }
        let mut tj = total.j();
        if let Some(m) = tj.as_object_mut() {
            m.insert("items".into(), Value::Array(items));
        }
        Some(tj)
    }

    /// `pipeSurface()`: the graded surface when there is one, else EG.
    pub fn network_check(&mut self) -> Option<pipes::Analysis> {
        let n = self.state.get("network").filter(|v| crate::js::truthy(Some(v)))?.clone();
        let net = pipes::read_network(&n);
        let g = self.graded();
        let eg = self.eg();
        let s = g.surface.as_deref().or(eg.surface.as_ref());
        Some(pipes::analyze_network(&net, s, self.units()))
    }

    // ---- erosion and sediment control (0.14 MW.139) ----

    /// Runs `f` with the ground the quantities lie on (`groundOf(project)`): the proposed surface when there is one,
    /// else the existing ground.
    fn erosion_ground<T>(&mut self, f: impl FnOnce(&Value, Option<&dyn Fn(f64, f64) -> Option<f64>>) -> T) -> T {
        let g = self.graded();
        let eg = self.eg();
        let surf = g.surface.as_deref().or(eg.surface.as_ref());
        match surf {
            Some(s) => {
                let z = |x: f64, y: f64| s.z_at(x, y).filter(|v| v.is_finite());
                f(&self.state, Some(&z))
            }
            None => f(&self.state, None),
        }
    }
    /// `erosionSchedule(project, { zAt: groundOf(project) })`.
    pub fn erosion_schedule(&mut self) -> crate::erosion::Schedule {
        self.erosion_ground(|state, z| crate::erosion::erosion_schedule(state, z))
    }
    /// `measureErosion(project, rec, kind, { zAt: groundOf(project) })`.
    pub fn erosion_measure(&mut self, rec: &crate::erosion::Erosion, kind: &crate::erosion::Kind) -> crate::erosion::Measure {
        self.erosion_ground(|state, z| crate::erosion::measure_erosion(state, rec, kind, z))
    }
    /// `erosionItems(project, { mm, phase, words })`.
    pub fn erosion_items(&self, mm: f64, phase: &str, words: &crate::erosion::Words) -> Vec<Value> {
        crate::erosion::erosion_items(&self.state, mm, phase, words)
    }

    // ---- point edits (point-edit.js editPoint) ----

    /// `editPoint(project, n, patch, { label })` → the check JSON + followed + message.
    pub fn edit_point(&mut self, n: &str, patch: &Map<String, Value>, label: Option<&str>) -> Value {
        let r = crate::point_edit::check_point_edit(&self.points, n, patch);
        if !r.ok {
            return r.j();
        }
        let (Some(old), Some(point), Some(index)) = (r.old.clone(), r.point.clone(), r.index) else { return r.j() };
        let moved = point.x != old.x || point.y != old.y || point.z != old.z;
        let mut followed = 0usize;
        let label = label.map(str::to_string).unwrap_or_else(|| tr!("pt.edit.undo", n = old.n.as_str()));
        let pnt = point.clone();
        self.edit_points(&label, &mut |mut pts: Vec<Pt>, s: &mut Value| {
            if let Some(slot) = pts.get_mut(index) {
                *slot = pnt.clone();
            }
            if moved && let Some(bls) = s.get_mut("surface").and_then(|x| x.get_mut("breaklines")).and_then(Value::as_array_mut) {
                for b in bls {
                    let Some(vs) = b.get_mut("pts").and_then(Value::as_array_mut) else { continue };
                    for v in vs {
                        let (vx, vy) = (v.get("x").and_then(Value::as_f64), v.get("y").and_then(Value::as_f64));
                        if vx != Some(old.x) || vy != Some(old.y) {
                            continue;
                        }
                        if let Some(m) = v.as_object_mut() {
                            m.insert("x".into(), crate::js::jnum(pnt.x));
                            m.insert("y".into(), crate::js::jnum(pnt.y));
                            if let Some(z) = pnt.z {
                                m.insert("z".into(), crate::js::jnum(z));
                            }
                        }
                        followed = followed.saturating_add(1);
                    }
                }
            }
            Some(pts)
        });
        let mut parts = vec![tr!("pt.edit.done", n = point.n.as_str())];
        if point.n != old.n {
            parts.push(tr!("pt.edit.renumbered", from = old.n.as_str(), to = point.n.as_str()));
        }
        if followed > 0 {
            parts.push(tr!("pt.edit.followed", n = followed));
        }
        if moved && point.z.is_none() && followed > 0 {
            parts.push(t("pt.edit.no.z", &[]));
        }
        if self.has_tin() {
            parts.push(t("pt.edit.tin", &[]));
        }
        let mut j = r.j();
        if let Some(m) = j.as_object_mut() {
            m.insert("followed".into(), json!(followed));
            m.insert("message".into(), Value::String(parts.join(" ")));
        }
        j
    }

    // ---- project file ----

    /// `toJSON()` (without `saved`, the clock).
    pub fn to_json(&self) -> Value {
        let pts: Vec<Value> = self
            .points
            .iter()
            .map(|p| {
                let mut row = vec![p.n.j(), p.x.j(), p.y.j(), p.z.j(), p.d.j()];
                if let Some(b) = &p.blk {
                    row.push(b.clone());
                }
                Value::Array(row)
            })
            .collect();
        let g = |k: &str| self.state.get(k).cloned().unwrap_or(Value::Null);
        let grid_name = sget(&self.state, &["crs", "grid"]).and_then(Value::as_str);
        let mut grids = Map::new();
        if let Some(n) = grid_name
            && let Some((_, b)) = self.crs_grids.iter().find(|(k, _)| k == n)
        {
            grids.insert(n.to_string(), Value::String(b64(b)));
        }
        let used: Vec<String> = arr(sget(&self.state, &["gis", "maps"]))
            .iter()
            .filter_map(|m| m.get("image").filter(|v| crate::js::truthy(Some(v))).map(crate::js::to_js_string))
            .collect();
        let mut images = Map::new();
        for (k, v) in &self.gis_images {
            if used.contains(k) {
                images.insert(k.clone(), Value::String(v.clone()));
            }
        }
        let mut out = json!({
            "format": "civilcraft-project", "version": 1,
            "name": g("name"), "units": g("units"), "pointsFile": self.points_file,
            "points": pts,
            "surface": g("surface"), "display": g("display"),
            "alignments": g("alignments"), "pads": g("pads"), "network": g("network"), "seq": g("seq"),
            "features": if crate::js::truthy(self.state.get("features")) { g("features") } else { json!([]) },
            "parcels": if crate::js::truthy(self.state.get("parcels")) { g("parcels") } else { json!([]) },
            "crs": g("crs"),
            "gis": g("gis"), "gisFeatures": gis_state::gis_features_json(&self.gis_features),
            "crsGrids": Value::Object(grids),
            "gisImages": Value::Object(images),
        });
        if let Some(o) = out.as_object_mut() {
            if !arr(self.state.get("masses")).is_empty() {
                o.insert("masses".into(), g("masses"));
            }
            if !arr(self.state.get("zoning")).is_empty() {
                o.insert("zoning".into(), g("zoning"));
            }
            if !arr(self.state.get("terrainFilters")).is_empty() {
                o.insert("terrainFilters".into(), g("terrainFilters"));
            }
            if !arr(self.state.get("surfaces")).is_empty() {
                o.insert("surfaces".into(), crate::extra_surfaces::extra_json_values(&self.state, &self.xtins));
            }
            if !arr(self.state.get("terrains")).is_empty() {
                o.insert("terrains".into(), g("terrains"));
            }
            if self.state.get("proposedFrom").and_then(Value::as_str) == Some("terrains") {
                o.insert("proposedFrom".into(), Value::String("terrains".into()));
            }
            if !arr(self.state.get("featureGroups")).is_empty() {
                o.insert("featureGroups".into(), g("featureGroups"));
            }
            if !arr(self.state.get("templates")).is_empty() {
                o.insert("templates".into(), g("templates"));
            }
            if !arr(self.state.get("featureTemplates")).is_empty() {
                o.insert("featureTemplates".into(), g("featureTemplates"));
            }
            if !arr(self.state.get("terrainTemplates")).is_empty() {
                o.insert("terrainTemplates".into(), g("terrainTemplates"));
            }
            if !arr(self.state.get("volSurfaces")).is_empty() {
                o.insert("volSurfaces".into(), g("volSurfaces"));
            }
            if self.state.get("merge").is_some_and(|m| crate::js::truthy(Some(m))) {
                o.insert("merge".into(), g("merge"));
            }
            // 0.14 MW.139: erosion and sediment control (older builds ignore the three keys)
            if !arr(self.state.get("erosion")).is_empty() {
                o.insert("erosion".into(), g("erosion"));
            }
            if !arr(self.state.get("erosionKinds")).is_empty() {
                o.insert("erosionKinds".into(), g("erosionKinds"));
            }
            if self.state.get("erosionPlace").is_some_and(|p| crate::js::truthy(Some(p))) {
                o.insert("erosionPlace".into(), g("erosionPlace"));
            }
        }
        out
    }

    /// `Project.fromJSON(obj)` → (project, notes) or the error message the JS throws.
    pub fn from_json(obj: &Value) -> Result<(Project, Vec<String>), String> {
        let mut notes: Vec<String> = Vec::new();
        if obj.get("format").and_then(Value::as_str) != Some("civilcraft-project") {
            return Err(t("project.err.notcc", &[]));
        }
        if obj.get("version").and_then(Value::as_f64) != Some(1.0) {
            let v = slice16(&crate::js::string_of(obj.get("version")), 10);
            return Err(tr!("project.err.newer", version = v));
        }
        let mut p = Project::new();
        let units = if obj.get("units").and_then(Value::as_str) == Some("m") { "m" } else { "ft" };
        let st = |v: Option<&Value>, n: usize| slice16(&strip_controls(&crate::js::string_or_empty(v), " "), n);
        let seq = obj.get("seq").and_then(Value::as_f64).filter(|s| crate::js::is_integer(*s) && *s > 0.0).unwrap_or(1.0);
        {
            let s = p.state.as_object_mut();
            if let Some(s) = s {
                let name = st(obj.get("name"), 120);
                s.insert("name".into(), Value::String(if name.is_empty() { t("project.untitled", &[]) } else { name }));
                s.insert("units".into(), Value::String(units.into()));
                s.insert("seq".into(), crate::js::jnum(seq));
            }
        }
        // points
        let raw_pts = obj.get("points");
        let mut pts: Vec<Pt> = Vec::new();
        for r in arr(raw_pts).iter().take(2_000_000) {
            let Some(ra) = r.as_array() else { continue };
            let (Some(x), Some(y)) = (fin(ra.get(1)), fin(ra.get(2))) else { continue };
            let blk = clean_blk(ra.get(5));
            pts.push(Pt { n: st(ra.first(), 40), x, y, z: fin(ra.get(3)), d: st(ra.get(4), 200), blk });
        }
        if let Some(a) = raw_pts.and_then(Value::as_array)
            && pts.len() != a.len()
        {
            notes.push(tr!("project.bad.points", n = a.len().saturating_sub(pts.len())));
        }
        // surface
        let sf = obj.get("surface").filter(|v| crate::js::truthy(Some(v))).cloned().unwrap_or(json!({}));
        let mut surf = Map::new();
        let sname = st(sf.get("name"), 120);
        surf.insert("name".into(), Value::String(if sname.is_empty() { t("surface.eg", &[]) } else { sname }));
        let mut groups = Map::new();
        if let Some(g) = sf.get("groups").and_then(Value::as_object) {
            for (k, v) in g.iter().take(10000) {
                if let Some(u) = v.as_str().filter(|u| ["off", "points", "breakline"].contains(u)) {
                    groups.insert(slice16(&strip_controls(k, " "), 200), Value::String(u.into()));
                }
            }
        }
        surf.insert("groups".into(), Value::Object(groups));
        let mut bls = Vec::new();
        for b in arr(sf.get("breaklines")).iter().take(100_000) {
            let q: Vec<P3> = arr(b.get("pts")).iter().take(1_000_000).filter_map(clean_xyz).collect();
            if q.len() >= 2 {
                bls.push(json!({ "name": st(b.get("name"), 120), "pts": q.j() }));
            }
        }
        surf.insert("breaklines".into(), Value::Array(bls));
        let bnd: Vec<P2> = arr(sf.get("boundary")).iter().take(1_000_000).filter_map(clean_xy).collect();
        surf.insert("boundary".into(), if bnd.len() >= 3 { bnd.j() } else { Value::Null });
        surf.insert("maxEdge".into(), crate::js::jnum(fin(sf.get("maxEdge")).filter(|m| *m >= 0.0).unwrap_or(0.0)));
        if let Some(m) = sf.get("method").and_then(Value::as_str).filter(|m| crate::gridding::METHODS.iter().any(|g| g.key == *m)) {
            surf.insert("method".into(), Value::String(m.to_string()));
            if let Some(v) = fin(sf.get("gridStep")).filter(|v| *v > 0.0) {
                surf.insert("gridStep".into(), crate::js::jnum(v));
            }
            if let Some(v) = fin(sf.get("gridPower")).filter(|v| *v > 0.0) {
                surf.insert("gridPower".into(), crate::js::jnum(v.min(10.0)));
            }
            if let Some(v) = fin(sf.get("gridQ")).filter(|v| *v > 0.0) {
                surf.insert("gridQ".into(), crate::js::jnum(v.min(100.0)));
            }
            if let Some(v) = fin(sf.get("gridAcc")).filter(|v| *v >= 0.0) {
                surf.insert("gridAcc".into(), crate::js::jnum(v.min(100.0)));
            }
        }
        if let Some(ff) = fin(sf.get("flatFix")).filter(|v| *v > 0.0) {
            surf.insert("flatFix".into(), crate::js::jnum(ff));
        }
        let edits = crate::surface_edit::clean_edits(sf.get("edits"));
        if !edits.is_empty() {
            surf.insert("edits".into(), Value::Array(edits));
        }
        let mut tin_v = Value::Null;
        if let Some(tn) = sf.get("tin")
            && let (Some(tp), Some(tf)) = (tn.get("pts").and_then(Value::as_array), tn.get("faces").and_then(Value::as_array))
        {
            let tp2: Vec<Value> = tp.iter().take(5_000_000).map(|q| clean_xyz(q).map_or(Value::Null, |p| p.j())).collect();
            let n = tp2.len();
            let tf2: Vec<Value> = tf
                .iter()
                .take(10_000_000)
                .filter(|f| {
                    f.as_array().is_some_and(|a| {
                        a.len() == 3 && a.iter().all(|i| i.as_f64().is_some_and(|x| crate::js::is_integer(x) && x >= 0.0 && x < n as f64))
                    })
                })
                .cloned()
                .collect();
            let mut t = Map::new();
            t.insert("pts".into(), Value::Array(tp2));
            t.insert("faces".into(), Value::Array(tf2));
            if tn.get("from").and_then(Value::as_str) == Some("grid") {
                t.insert("from".into(), Value::String("grid".into()));
            }
            tin_v = Value::Object(t);
        }
        surf.insert("tin".into(), tin_v);
        surf.insert("descKeys".into(), desckeys::clean_desc_keys(sf.get("descKeys")).j());
        surf.insert("lineCodes".into(), desckeys::clean_line_codes(sf.get("lineCodes")).j());
        if let Some(s) = p.state.as_object_mut() {
            s.insert("surface".into(), Value::Object(surf));
        }
        // display
        if let Some(d) = obj.get("display").filter(|d| d.is_object() || d.is_array()) {
            let defs = display_defaults();
            if let Some(disp) = obj_mut(&mut p.state, "display") {
                for (k, dv) in &defs {
                    let Some(v) = d.get(k) else { continue };
                    let same_type = matches!(
                        (v, dv),
                        (Value::String(_), Value::String(_)) | (Value::Bool(_), Value::Bool(_)) | (Value::Number(_), Value::Number(_))
                    );
                    if !same_type {
                        continue;
                    }
                    if let Value::Number(n) = v
                        && !n.as_f64().is_some_and(|x| x.is_finite() && x > 0.0)
                    {
                        continue;
                    }
                    if k == "surface" && !(v.as_str() == Some("eg") || v.as_str() == Some("fg")) {
                        continue;
                    }
                    disp.insert(k.clone(), v.clone());
                }
                // 0.9.1: contour smoothing is kept only as light / strong (absent = none)
                match d.get("smooth").and_then(Value::as_str) {
                    Some(x) if x == "light" || x == "strong" => {
                        disp.insert("smooth".into(), Value::String(x.to_string()));
                    }
                    _ => {
                        disp.shift_remove("smooth");
                    }
                }
            }
        }
        // ids: kept when they look like ours, else new from seq
        let idf = |v: Option<&Value>, pre: &str, p: &mut Project| -> String {
            let s = crate::js::string_of(v);
            let ok = s.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && {
                let lead = s.chars().take_while(char::is_ascii_lowercase).count();
                let rest = s.get(lead..).unwrap_or("");
                !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
            };
            if ok { s } else { p.next_id(pre) }
        };
        // alignments
        let mut als = Vec::new();
        for a in arr(obj.get("alignments")).iter().take(1000) {
            let pis: Vec<Value> = arr(a.get("pis"))
                .iter()
                .take(10_000)
                .filter_map(|q| {
                    clean_xy(q).map(|xy| json!({ "x": xy.x, "y": xy.y, "r": fin(q.get("r")).filter(|r| *r > 0.0).unwrap_or(0.0) }))
                })
                .collect();
            if pis.len() < 2 {
                continue;
            }
            let pvis: Vec<Value> = arr(a.get("pvis"))
                .iter()
                .take(10_000)
                .filter_map(|v| {
                    let sta = fin(v.get("sta"))?;
                    let z = fin(v.get("z"))?;
                    Some(json!({ "sta": sta, "z": z, "L": fin(v.get("L")).filter(|l| *l > 0.0).unwrap_or(0.0) }))
                })
                .collect();
            let mut cor = Value::Null;
            if let Some(c) = a.get("corridor").filter(|c| c.is_object() || c.is_array()) {
                let d = corridor::default_assembly(units);
                let pos = |k: &str, dv: f64| fin(c.get(k)).filter(|v| *v >= 0.0).unwrap_or(dv);
                let nz = |v: f64, dv: f64| if v != 0.0 { v } else { dv };
                let mut m = Map::new();
                m.insert("on".into(), Value::Bool(c.get("on") == Some(&Value::Bool(true))));
                m.insert("lane".into(), crate::js::jnum(pos("lane", d.lane)));
                m.insert("laneSlope".into(), crate::js::jnum(pos("laneSlope", d.lane_slope)));
                m.insert("shoulder".into(), crate::js::jnum(pos("shoulder", d.shoulder)));
                m.insert("shoulderSlope".into(), crate::js::jnum(pos("shoulderSlope", d.shoulder_slope)));
                m.insert("cut".into(), crate::js::jnum(nz(pos("cut", d.cut), d.cut)));
                m.insert("fill".into(), crate::js::jnum(nz(pos("fill", d.fill), d.fill)));
                m.insert("step".into(), crate::js::jnum(nz(pos("step", d.step), d.step)));
                if let Some(sup) = crate::superelev::clean_super(c.get("super"), units) {
                    m.insert("super".into(), sup.j());
                }
                cor = Value::Object(m);
            }
            let min_r = fin(a.get("minR")).filter(|r| *r > 0.0 && *r < 1e7);
            let id = idf(a.get("id"), "a", &mut p);
            let name = st(a.get("name"), 120);
            let mut m = Map::new();
            m.insert("id".into(), Value::String(id));
            m.insert("name".into(), Value::String(if name.is_empty() { t("scene.al.default", &[]) } else { name }));
            m.insert("start".into(), crate::js::jnum(fin(a.get("start")).unwrap_or(0.0)));
            m.insert("pis".into(), Value::Array(pis));
            m.insert("pvis".into(), Value::Array(pvis));
            m.insert("corridor".into(), cor);
            m.insert("sampling".into(), sections::clean_sampling(a.get("sampling"), units).map_or(Value::Null, |s| s.j()));
            if let Some(r) = min_r {
                m.insert("minR".into(), crate::js::jnum(r));
            }
            als.push(Value::Object(m));
        }
        // pads
        let mut pads = Vec::new();
        for d in arr(obj.get("pads")).iter().take(1000) {
            let q: Vec<P2> = arr(d.get("pts")).iter().take(10_000).filter_map(clean_xy).collect();
            let Some(z) = fin(d.get("z")) else { continue };
            if q.len() < 3 {
                continue;
            }
            let id = idf(d.get("id"), "p", &mut p);
            let name = st(d.get("name"), 120);
            let mut padv = json!({
                "id": id, "name": if name.is_empty() { t("scene.pad.default", &[]) } else { name }, "pts": q.j(), "z": z,
                "cut": fin(d.get("cut")).filter(|c| *c > 0.0).unwrap_or(2.0), "fill": fin(d.get("fill")).filter(|c| *c > 0.0).unwrap_or(2.0),
            });
            if let Some(sd) = crate::sides::clean_sides(d.get("sides"), units, 10000)
                && let Some(o) = padv.as_object_mut()
            {
                o.insert("sides".into(), sd);
            }
            pads.push(padv);
        }
        // features, parcels
        let mut feats = Vec::new();
        for f in arr(obj.get("features")).iter().take(1000) {
            if let Some(mut c) = featureline::clean_feature(f, units) {
                c.id = Some(idf(f.get("id"), "f", &mut p));
                feats.push(c.j());
            }
        }
        let mut parcels = Vec::new();
        for f in arr(obj.get("parcels")).iter().take(2000) {
            if let Some(mut c) = crate::parcels::clean_parcel(f) {
                c.id = Some(idf(f.get("id"), "r", &mut p));
                parcels.push(c.j());
            }
        }
        // masses and the zoning limits (0.7 LC.1)
        let mut masses = Vec::new();
        for f in arr(obj.get("masses")).iter().take(crate::massing::MAX_MASSES) {
            if let Some(mut c) = crate::massing::clean_mass(f, units) {
                c.id = Some(idf(f.get("id"), "m", &mut p));
                masses.push(c.j());
            }
        }
        let mut terrains: Vec<Value> = Vec::new();
        {
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            for x in arr(obj.get("terrains")).iter().take(crate::terrains::MAX_TERRAINS) {
                let Some(mut c) = crate::terrains::clean_terrain(Some(x)) else { continue };
                let id_raw = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                let mut id = if crate::js::test(re!(r"^tn\d{1,16}$"), &id_raw) { id_raw } else { String::new() };
                if id.is_empty() || seen.contains(&id) {
                    loop {
                        id = p.next_id("tn");
                        if !seen.contains(&id) {
                            break;
                        }
                    }
                }
                if seen.contains(&id) {
                    continue;
                }
                seen.insert(id.clone());
                if let Some(o) = c.as_object_mut() {
                    o.insert("id".into(), Value::String(id));
                }
                terrains.push(c);
            }
        }
        if obj.get("proposedFrom").and_then(Value::as_str) == Some("terrains")
            && let Some(st) = p.state.as_object_mut()
        {
            st.insert("proposedFrom".into(), Value::String("terrains".into()));
        }
        let mut feature_groups: Vec<Value> = Vec::new();
        {
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            for x in arr(obj.get("featureGroups")).iter().take(crate::feature_groups::MAX_GROUPS * 2) {
                let Some(mut c) = crate::feature_groups::clean_group(Some(x)) else { continue };
                let id_raw = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                let mut id = if crate::js::test(re!(r"^fg\d{1,16}$"), &id_raw) { id_raw } else { String::new() };
                if id.is_empty() || seen.contains(&id) {
                    if !id.is_empty() {
                        continue; // a repeated id is dropped (the JS test's file rule)
                    }
                    loop {
                        id = p.next_id("fg");
                        if !seen.contains(&id) {
                            break;
                        }
                    }
                }
                if seen.contains(&id) {
                    continue;
                }
                seen.insert(id.clone());
                if let Some(o) = c.as_object_mut() {
                    o.insert("id".into(), Value::String(id));
                }
                feature_groups.push(c);
                if feature_groups.len() >= crate::feature_groups::MAX_GROUPS {
                    break;
                }
            }
        }
        let mut templates: Vec<Value> = Vec::new();
        for x in arr(obj.get("templates")).iter().take(crate::templates::MAX_REGIONS * 4) {
            if let Some(c) = crate::templates::clean_template(Some(x), units)
                && templates.len() < 200
            {
                templates.push(c);
            }
        }
        let mut feature_templates: Vec<Value> = Vec::new();
        {
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            for x in arr(obj.get("featureTemplates")).iter().take(crate::feature_templates::MAX_FT * 2) {
                let Some(mut c) = crate::feature_templates::clean_feature_template(Some(x)) else { continue };
                let id_raw = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                let mut id = if crate::js::test(re!(r"^ft\d{1,16}$"), &id_raw) { id_raw } else { String::new() };
                if id.is_empty() || seen.contains(&id) {
                    if !id.is_empty() {
                        continue;
                    }
                    loop {
                        id = p.next_id("ft");
                        if !seen.contains(&id) {
                            break;
                        }
                    }
                }
                if seen.contains(&id) {
                    continue;
                }
                seen.insert(id.clone());
                if let Some(o) = c.as_object_mut() {
                    o.insert("id".into(), Value::String(id));
                }
                feature_templates.push(c);
                if feature_templates.len() >= crate::feature_templates::MAX_FT {
                    break;
                }
            }
        }
        let mut terrain_templates: Vec<Value> = Vec::new();
        {
            let ids: Vec<String> = templates.iter().filter_map(|t| t.get("id").and_then(Value::as_str).map(str::to_string)).collect();
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            for x in arr(obj.get("terrainTemplates")).iter().take(400) {
                let Some(mut c) = crate::terrain_templates::clean_terrain_tpl(x, &ids) else { continue };
                let id_raw = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                let mut id = if crate::js::test(re!(r"^tt\d{1,16}$"), &id_raw) { id_raw } else { String::new() };
                if id.is_empty() || seen.contains(&id) {
                    if !id.is_empty() {
                        continue;
                    }
                    loop {
                        id = p.next_id("tt");
                        if !seen.contains(&id) {
                            break;
                        }
                    }
                }
                if seen.contains(&id) {
                    continue;
                }
                seen.insert(id.clone());
                if let Some(o) = c.as_object_mut() {
                    o.insert("id".into(), Value::String(id));
                }
                terrain_templates.push(c);
                if terrain_templates.len() >= 200 {
                    break;
                }
            }
        }
        let mut terrain_filters: Vec<Value> = Vec::new();
        for z in arr(obj.get("terrainFilters")).iter().take(crate::terrain_filters::MAX_FILTERS) {
            if let Some(mut c) = crate::terrain_filters::clean_filter(Some(z)) {
                let id_ok = c.get("id").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
                let dup = c
                    .get("id")
                    .and_then(Value::as_str)
                    .is_some_and(|id| terrain_filters.iter().any(|x: &Value| x.get("id").and_then(Value::as_str) == Some(id)));
                if !id_ok || dup {
                    let nid = p.next_id("tf");
                    if let Some(o) = c.as_object_mut() {
                        o.insert("id".into(), Value::String(nid));
                    }
                }
                terrain_filters.push(c);
            }
        }
        let mut extra_surfaces = Vec::new();
        let mut extra_tins: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
        // surfaces: parse with p.next_id borrowing the project
        let mut dropped_surfaces = 0usize;
        {
            let raw = arr(obj.get("surfaces")).to_vec();
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            let mut total = 0usize;
            for x in raw {
                if !x.is_object() {
                    continue;
                }
                if extra_surfaces.len() >= crate::extra_surfaces::MAX_EXTRA {
                    dropped_surfaces += 1;
                    continue;
                }
                let tin = match crate::extra_surfaces::clean_tin(x.get("tin"), crate::extra_surfaces::MAX_EXTRA_POINTS) {
                    Some(t) => t,
                    None => {
                        dropped_surfaces += 1;
                        continue;
                    }
                };
                let np = arr(tin.get("pts")).len();
                if total + np > crate::extra_surfaces::MAX_TOTAL_POINTS {
                    dropped_surfaces += 1;
                    continue;
                }
                total += np;
                let id_s = crate::js::string_of(x.get("id"));
                let mut id = if crate::js::test(re!("^sf\\d{1,16}$"), &id_s) { id_s } else { String::new() };
                if id.is_empty() || seen.contains(&id) {
                    loop {
                        id = p.next_id("sf");
                        if !seen.contains(&id) {
                            break;
                        }
                    }
                }
                seen.insert(id.clone());
                extra_surfaces.push(crate::extra_surfaces::meta_of(&x, &id, &tin));
                extra_tins.insert(id, tin);
            }
        }
        if dropped_surfaces > 0 {
            notes.push(crate::i18n::t("xs.open.dropped", &[("n", dropped_surfaces.into())]));
        }
        let mut zoning: Vec<Value> = Vec::new();
        for z in arr(obj.get("zoning")).iter().take(2000) {
            if let Some(c) = crate::zoning::clean_zone(z, units)
                && !zoning.iter().any(|x: &Value| x.get("parcel").and_then(Value::as_str) == Some(c.parcel.as_str()))
            {
                zoning.push(c.j());
            }
        }
        // network
        let mut network = Value::Null;
        if let Some(nw) = obj.get("network").filter(|n| n.is_object())
            && let (Some(ss), Some(ps)) = (nw.get("structures").and_then(Value::as_array), nw.get("pipes").and_then(Value::as_array))
        {
            let r = nw.get("rules").cloned().unwrap_or(json!({}));
            let pos = |v: Option<&Value>, d: f64| fin(v).filter(|x| *x >= 0.0).unwrap_or(d);
            let mut structures = Vec::new();
            for x in ss.iter().take(10_000) {
                let Some(xy) = clean_xy(x) else { continue };
                let id = idf(x.get("id"), "s", &mut p);
                let name = st(x.get("name"), 60);
                structures.push(json!({
                    "id": id, "name": if name.is_empty() { t("project.def.structure", &[]) } else { name }, "x": xy.x, "y": xy.y,
                    "rim": fin(x.get("rim")), "sumpDepth": pos(x.get("sumpDepth"), 0.0), "dia": pos(x.get("dia"), 48.0),
                }));
            }
            let ids: Vec<String> = structures.iter().filter_map(|x| x.get("id").and_then(Value::as_str).map(str::to_string)).collect();
            let has = |v: Option<&Value>| v.and_then(Value::as_str).is_some_and(|s| ids.iter().any(|i| i == s));
            let mut pipes_v = Vec::new();
            for x in ps.iter().take(10_000) {
                if !(x.is_object() || x.is_array()) || !has(x.get("from")) || !has(x.get("to")) || x.get("from") == x.get("to") {
                    continue;
                }
                let id = idf(x.get("id"), "q", &mut p);
                let name = st(x.get("name"), 60);
                let dia = pos(x.get("dia"), 12.0);
                pipes_v.push(json!({
                    "id": id, "name": if name.is_empty() { t("project.def.pipe", &[]) } else { name }, "from": x.get("from"), "to": x.get("to"),
                    "dia": if dia != 0.0 { dia } else { 12.0 }, "invUp": fin(x.get("invUp")), "invDn": fin(x.get("invDn")),
                }));
            }
            if pipes_v.len() != ps.len() {
                notes.push(tr!("project.bad.pipes", n = ps.len().saturating_sub(pipes_v.len())));
            }
            let nname = st(nw.get("name"), 60);
            let mut net = Map::new();
            net.insert("name".into(), Value::String(if nname.is_empty() { t("pipes.default", &[]) } else { nname }));
            net.insert(
                "type".into(),
                Value::String(if nw.get("type").and_then(Value::as_str) == Some("sanitary") { "sanitary".into() } else { "storm".into() }),
            );
            net.insert(
                "rules".into(),
                json!({ "minSlope": pos(r.get("minSlope"), 0.0), "minCover": pos(r.get("minCover"), 0.0), "minDrop": pos(r.get("minDrop"), 0.0) }),
            );
            net.insert("structures".into(), Value::Array(structures));
            net.insert("pipes".into(), Value::Array(pipes_v));
            let mut cs = Vec::new();
            for x in arr(nw.get("catchments")).iter().take(10_000) {
                let Some(mut c) = crate::hydro::clean_catchment(x) else { continue };
                c.id = Some(idf(x.get("id"), "k", &mut p));
                if c.to.as_ref().is_some_and(|to| !ids.contains(to)) {
                    c.to = None;
                }
                cs.push(c.j());
            }
            if !cs.is_empty() {
                net.insert("catchments".into(), Value::Array(cs));
            }
            if let Some(h) = nw.get("hydro").filter(|h| h.is_object() || h.is_array()) {
                net.insert("hydro".into(), crate::hydro::clean_hydro(Some(h), units).j());
            }
            network = Value::Object(net);
        }
        let vol_surfaces = crate::surface_volume::clean_vol_list(obj.get("volSurfaces"));
        let merge = crate::surface_merge::clean_merge(obj.get("merge"));
        let crs = read_crs(obj.get("crs"), &mut notes);
        let (gis, gis_features) = gis_state::read_gis_state(obj.get("gis"), obj.get("gisFeatures"), &mut notes);
        let grids = read_crs_grids(obj.get("crsGrids"), &crs, &mut notes);
        let images = read_gis_images(obj.get("gisImages"), &gis, &mut notes);
        if let Some(s) = p.state.as_object_mut() {
            s.insert("alignments".into(), Value::Array(als));
            s.insert("pads".into(), Value::Array(pads));
            s.insert("features".into(), Value::Array(feats));
            s.insert("parcels".into(), Value::Array(parcels));
            s.insert("masses".into(), Value::Array(masses));
            s.insert("zoning".into(), Value::Array(zoning));
            if !terrain_filters.is_empty() {
                s.insert("terrainFilters".into(), Value::Array(terrain_filters));
            }
            if !extra_surfaces.is_empty() {
                s.insert("surfaces".into(), Value::Array(extra_surfaces));
            }
            if !terrains.is_empty() {
                s.insert("terrains".into(), Value::Array(terrains));
            }
            if !feature_groups.is_empty() {
                s.insert("featureGroups".into(), Value::Array(feature_groups));
            }
            if !templates.is_empty() {
                s.insert("templates".into(), Value::Array(templates));
            }
            if !feature_templates.is_empty() {
                s.insert("featureTemplates".into(), Value::Array(feature_templates));
            }
            if !terrain_templates.is_empty() {
                s.insert("terrainTemplates".into(), Value::Array(terrain_templates));
            }
            if !vol_surfaces.is_empty() {
                s.insert("volSurfaces".into(), Value::Array(vol_surfaces));
            }
            if let Some(m) = merge.clone() {
                s.insert("merge".into(), m);
            }
            s.insert("network".into(), network);
            s.insert("crs".into(), crs);
            s.insert("gis".into(), gis.j());
        }
        // 0.14 MW.139: erosion and sediment control measures (untrusted; ids kept when ours, else new from seq)
        {
            let mut ec: Vec<crate::erosion::Erosion> =
                arr(obj.get("erosion")).iter().take(crate::erosion::MAX_MEASURES).filter_map(crate::erosion::clean_erosion).collect();
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            for x in &mut ec {
                if x.id.is_empty() || seen.contains(&x.id) {
                    x.id.clear();
                } else {
                    seen.insert(x.id.clone());
                }
            }
            for x in &mut ec {
                if x.id.is_empty() {
                    let mut n;
                    loop {
                        n = p.next_id("ec");
                        if !seen.contains(&n) {
                            break;
                        }
                    }
                    x.id = n.clone();
                    seen.insert(n);
                }
            }
            let mut ek: Vec<crate::erosion::Kind> = arr(obj.get("erosionKinds"))
                .iter()
                .take(crate::erosion::MAX_KINDS)
                .filter_map(crate::erosion::clean_erosion_kind)
                .collect();
            let mut seen_k: std::collections::HashSet<String> = std::collections::HashSet::new();
            for x in &mut ek {
                if x.id.is_empty() || seen_k.contains(&x.id) {
                    x.id.clear();
                } else {
                    seen_k.insert(x.id.clone());
                }
            }
            for x in &mut ek {
                if x.id.is_empty() {
                    let mut n;
                    loop {
                        n = p.next_id("ek");
                        if !seen_k.contains(&n) {
                            break;
                        }
                    }
                    x.id = n.clone();
                    seen_k.insert(n);
                }
            }
            let at = crate::erosion::clean_erosion_place(obj.get("erosionPlace").unwrap_or(&Value::Null));
            if let Some(s) = p.state.as_object_mut() {
                if !ec.is_empty() {
                    s.insert("erosion".into(), Value::Array(ec.iter().map(|x| x.j()).collect()));
                }
                if !ek.is_empty() {
                    s.insert("erosionKinds".into(), Value::Array(ek.iter().map(|x| x.j()).collect()));
                }
                if let Some(pl) = at {
                    s.insert("erosionPlace".into(), pl.j());
                }
            }
        }
        p.xtins = extra_tins;
        p.gis_features = gis_features;
        p.gis_version = p.gis_version.saturating_add(1);
        p.crs_grids = grids;
        p.gis_images = images;
        p.points = pts;
        p.points_file = st(obj.get("pointsFile"), 200);
        p.points_version = p.points_version.saturating_add(1);
        // seq past every id in use
        let mut all_ids: Vec<String> = Vec::new();
        let state = &p.state;
        for k in ["alignments", "pads"] {
            all_ids.extend(arr(state.get(k)).iter().map(|a| crate::js::string_of(a.get("id"))));
        }
        if let Some(n) = state.get("network").filter(|n| n.is_object()) {
            for k in ["structures", "pipes", "catchments"] {
                all_ids.extend(arr(n.get(k)).iter().map(|a| crate::js::string_of(a.get("id"))));
            }
        }
        all_ids.extend(arr(sget(state, &["gis", "layers"])).iter().map(|a| crate::js::string_of(a.get("id"))));
        for k in ["features", "parcels", "masses"] {
            all_ids.extend(arr(state.get(k)).iter().map(|a| crate::js::string_of(a.get("id"))));
        }
        all_ids.extend(arr(state.get("terrainFilters")).iter().map(|a| crate::js::string_of(a.get("id"))));
        all_ids.extend(arr(state.get("surfaces")).iter().map(|a| crate::js::string_of(a.get("id"))));
        all_ids.extend(arr(state.get("terrains")).iter().map(|a| crate::js::string_of(a.get("id"))));
        all_ids.extend(arr(state.get("featureGroups")).iter().map(|a| crate::js::string_of(a.get("id"))));
        all_ids.extend(arr(state.get("featureTemplates")).iter().map(|a| crate::js::string_of(a.get("id"))));
        all_ids.extend(arr(state.get("terrainTemplates")).iter().map(|a| crate::js::string_of(a.get("id"))));
        all_ids.extend(arr(state.get("volSurfaces")).iter().map(|a| crate::js::string_of(a.get("id"))));
        all_ids.extend(arr(state.get("erosion")).iter().map(|a| crate::js::string_of(a.get("id"))));
        all_ids.extend(arr(state.get("erosionKinds")).iter().map(|a| crate::js::string_of(a.get("id"))));
        all_ids.extend(arr(sget(state, &["merge", "clips"])).iter().map(|a| crate::js::string_of(a.get("id"))));
        let mut seq = state.get("seq").and_then(Value::as_f64).unwrap_or(1.0);
        for id in all_ids {
            let digits = id.trim_start_matches(|c: char| !c.is_ascii_digit());
            let n = crate::js::str_to_number(digits);
            if n >= seq {
                seq = n + 1.0;
            }
        }
        if let Some(s) = p.state.as_object_mut() {
            s.insert("seq".into(), crate::js::jnum(seq));
        }
        Ok((p, notes))
    }
}

/// `===` between two JSON values as display settings compare them.
fn js_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Object(_) | Value::Array(_), _) | (_, Value::Object(_) | Value::Array(_)) => false,
        _ => a == b,
    }
}

/// `cleanBlk(raw)` (block-points.js): a safe `blk`, or None.
pub fn clean_blk(raw: Option<&Value>) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object() || r.is_array())?;
    let name = raw.get("name")?.as_str()?;
    let s = |v: Option<&Value>, n: usize| slice16(crate::js::trim(&strip_controls(&crate::js::string_or_empty(v), " ")), n);
    Some(
        json!({ "name": slice16(crate::js::trim(&strip_controls(name, " ")), 255), "layer": s(raw.get("layer"), 255), "handle": s(raw.get("handle"), 40) }),
    )
}

fn read_crs(c: Option<&Value>, notes: &mut Vec<String>) -> Value {
    let c = match c {
        None | Some(Value::Null) => return Value::Null,
        Some(c) => c,
    };
    let bad = |notes: &mut Vec<String>| {
        notes.push(t("project.bad.crs", &[]));
        Value::Null
    };
    let proj4 = c.get("proj4").and_then(Value::as_str);
    let unit = c.get("unit").and_then(Value::as_str);
    let ok = (c.is_object() || c.is_array())
        && proj4.is_some_and(|p| !crate::js::trim(p).is_empty() && p.encode_utf16().count() <= 20000)
        && unit.is_some_and(|u| ["m", "ft", "ftUS"].contains(&u));
    if !ok {
        return bad(notes);
    }
    let st = |v: Option<&Value>, n: usize| slice16(&strip_controls(&crate::js::string_or_empty(v), " "), n);
    let code = c.get("code").and_then(Value::as_f64).filter(|x| crate::js::is_integer(*x) && *x > 0.0 && *x < 1e6);
    let name = st(c.get("name"), 200);
    let mut out = Map::new();
    out.insert("code".into(), code.map_or(Value::Null, crate::js::jnum));
    out.insert("name".into(), Value::String(if name.is_empty() { t("project.def.crs", &[]) } else { name }));
    out.insert("proj4".into(), Value::String(strip_controls(proj4.unwrap_or(""), " ")));
    out.insert("unit".into(), Value::String(unit.unwrap_or("m").into()));
    out.insert("local".into(), Value::Null);
    if let Some(g) = c.get("grid").and_then(Value::as_str)
        && !g.is_empty()
        && g.len() <= 80
        && g.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
    {
        out.insert("grid".into(), Value::String(g.into()));
    }
    if let Some(l) = c.get("local").filter(|l| !l.is_null()) {
        let pt = |q: Option<&Value>| q.and_then(Value::as_array).is_some_and(|a| a.len() == 2 && a.iter().all(|x| fin(Some(x)).is_some()));
        let scale = fin(l.get("scale"));
        let ok = (l.is_object() || l.is_array())
            && scale.is_some_and(|s| s > 0.5 && s < 2.0)
            && fin(l.get("rotation")).is_some()
            && pt(l.get("from"))
            && pt(l.get("to"));
        if !ok {
            return bad(notes);
        }
        let two = |q: Option<&Value>| Value::Array(arr(q).iter().take(2).cloned().collect());
        out.insert(
            "local".into(),
            json!({ "scale": scale, "rotation": fin(l.get("rotation")), "from": two(l.get("from")), "to": two(l.get("to")) }),
        );
    }
    Value::Object(out)
}

const MAX_GRID: usize = 20 * 1024 * 1024;
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// base64 (btoa) of bytes.
pub fn b64(u8s: &[u8]) -> String {
    let mut out = String::with_capacity(u8s.len().saturating_mul(4) / 3 + 4);
    for ch in u8s.chunks(3) {
        let b = [ch.first().copied().unwrap_or(0), ch.get(1).copied().unwrap_or(0), ch.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let idx = |s: u32| B64.get(((n >> s) & 63) as usize).copied().map_or('A', char::from);
        out.push(idx(18));
        out.push(idx(12));
        out.push(if ch.len() > 1 { idx(6) } else { '=' });
        out.push(if ch.len() > 2 { idx(0) } else { '=' });
    }
    out
}
/// atob → bytes (None on a bad character).
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for c in s.bytes() {
        if c == b'=' {
            break;
        }
        let v = B64.iter().position(|&x| x == c)?;
        acc = (acc << 6) | u32::try_from(v).ok()?;
        bits = bits.saturating_add(6);
        if bits >= 8 {
            bits = bits.saturating_sub(8);
            out.push(u8::try_from((acc >> bits) & 0xff).ok()?);
        }
    }
    Some(out)
}

fn read_crs_grids(obj: Option<&Value>, crs: &Value, notes: &mut Vec<String>) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let Some(grid) = crs.get("grid").and_then(Value::as_str) else { return out };
    let Some(o) = obj.filter(|o| o.is_object()) else { return out };
    let v = o.get(grid);
    let Some(s) = v.and_then(Value::as_str) else {
        notes.push(tr!("grid.err.notinfile", name = grid));
        return out;
    };
    let okchars = !s.is_empty() && {
        let body = s.trim_end_matches('=');
        !body.is_empty() && body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
    };
    if s.len() > MAX_GRID.div_ceil(3).saturating_mul(4).saturating_add(4) || !okchars {
        notes.push(t("grid.err.badfile", &[]));
        return out;
    }
    if let Some(b) = unb64(s) {
        out.push((grid.to_string(), b));
    }
    out
}

fn read_gis_images(obj: Option<&Value>, gis: &Gis, notes: &mut Vec<String>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(o) = obj.and_then(Value::as_object) else { return out };
    let used: Vec<String> = gis.maps.iter().filter_map(|m| m.get("image").and_then(Value::as_str).map(str::to_string)).collect();
    let max_img: usize = 34_952_534 + 40; // ceil(25 MiB × 4/3) + 40
    let mut bad = 0usize;
    for (k, v) in o.iter().take(200) {
        let kok = k.starts_with("img") && k.len() > 3 && k.len() <= 12 && k.get(3..).is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()));
        if !used.contains(k) || !kok {
            continue;
        }
        let good = v.as_str().is_some_and(|s| {
            s.len() <= max_img && {
                let rest = s.strip_prefix("data:image/png;base64,").or_else(|| s.strip_prefix("data:image/jpeg;base64,"));
                rest.is_some_and(|r| {
                    let body = r.trim_end_matches('=');
                    !body.is_empty() && body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
                })
            }
        });
        if good {
            out.push((k.clone(), v.as_str().unwrap_or("").to_string()));
        } else {
            bad = bad.saturating_add(1);
        }
    }
    if bad > 0 {
        notes.push(tr!("project.bad.maps", n = bad));
    }
    out
}

/// The view of a project the harness compares.
pub fn view(p: &Project) -> Value {
    json!({
        "state": p.state.clone(),
        "points": p.points.j(),
        "pointsFile": p.points_file,
        "version": p.version,
        "pointsVersion": p.points_version,
        "gisVersion": p.gis_version,
        "undo": p.undo_stack.iter().map(|s| s.label.clone()).collect::<Vec<_>>(),
        "redo": p.redo_stack.iter().map(|s| s.label.clone()).collect::<Vec<_>>(),
        "dirty": p.dirty(),
        "gisFeatures": gis_state::gis_features_json(&p.gis_features),
    })
}

/// A `blk` field kept on a point (for read_pt callers).
pub fn obj_of(o: Obj) -> Value {
    o.done()
}

/// The outline a clip shape takes from the project (project.js `mergeShape`).
fn merge_shape_of(state: &Value, points: &[Pt], units: &str, shape: &Value) -> Option<Vec<P2>> {
    let kind = shape.get("kind").and_then(Value::as_str)?;
    let id = shape.get("id").and_then(Value::as_str)?;
    if kind == "group" {
        let o = crate::feature_groups::group_outline(state, points, units, id)?;
        return Some(o.iter().filter_map(|p| Some(P2 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()? })).collect());
    }
    if kind == "feature" {
        let fv = arr(state.get("features"))
            .iter()
            .find(|x| x.get("id").and_then(Value::as_str) == Some(id) && crate::js::truthy(x.get("closed")))?;
        let f = featureline::read_feature(fv);
        return Some(featureline::flatten_feature(&f).iter().map(|q| P2 { x: q.x, y: q.y }).collect());
    }
    let list = if kind == "parcel" { arr(state.get("parcels")) } else { arr(state.get("pads")) };
    let src = list.iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id))?;
    let pts = arr(src.get("pts"));
    if pts.len() < 3 {
        return None;
    }
    Some(pts.iter().filter_map(|p| Some(P2 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()? })).collect())
}

/// A ring of `{x, y}` objects.
fn p2_ring_json(r: &[P2]) -> Value {
    Value::Array(r.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect())
}

fn pz_of_value(v: &Value) -> crate::geo::PZ {
    crate::geo::PZ {
        x: v.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
        y: v.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
        z: v.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()),
    }
}
fn pz_run_json(r: &[crate::geo::PZ]) -> Value {
    Value::Array(r.iter().map(crate::js::J::j).collect())
}

/// `markShown(g)`: what is still drawn once the items on top (and, clipped, outside the clipped outline) are taken away.
fn mark_shown(out: &mut GradedResult) {
    let owners = out.owners();
    let regions_p2: Vec<Option<Vec<P2>>> = out
        .regions
        .iter()
        .cloned()
        .chain(out.extra_regions.iter().map(|(_, r)| Some(r.clone())))
        .map(|r| r.map(|pts| pts.iter().map(|p| P2 { x: p.x, y: p.y }).collect()))
        .collect();
    let listed: Vec<bool> = out.items.iter().map(|it| it.region.is_some() && it.kind != "breakline").collect();
    for i in 0..out.items.len() {
        let Some(it) = out.items.get(i) else { continue };
        if it.region.is_none() || it.kind == "breakline" {
            continue;
        }
        let info = it.info.clone();
        let Some(info_obj) = info.as_object() else { continue };
        let daylight_arr = arr(info_obj.get("daylight")).to_vec();
        let rays_arr = arr(info_obj.get("rays")).to_vec();
        let has_clip = info_obj.get("clip").is_some_and(|c| crate::js::truthy(Some(c)));
        let lines_obj = info_obj.get("lines").and_then(Value::as_object).cloned();
        let poly_arr = arr(info_obj.get("poly")).to_vec();
        if daylight_arr.is_empty() && rays_arr.is_empty() && !(has_clip && (lines_obj.is_some() || poly_arr.len() >= 3)) {
            continue;
        }
        let o = crate::surface_merge::owned(&regions_p2, &owners, i, &|k| listed.get(k).copied().unwrap_or(false));
        let own_opt: Option<&[Vec<P2>]> = if has_clip { Some(o.mine.as_slice()) } else { None };
        if own_opt.is_none() && o.later.is_empty() {
            continue;
        }
        let mut sh = Map::new();
        sh.insert("later".into(), Value::Array(o.later.iter().map(|r| p2_ring_json(r)).collect()));
        if !daylight_arr.is_empty() {
            let pts: Vec<crate::geo::PZ> = daylight_arr.iter().map(pz_of_value).collect();
            let runs = crate::surface_merge::visible_runs(&pts, true, own_opt, &o.later);
            sh.insert("daylight".into(), Value::Array(runs.iter().map(|r| pz_run_json(r)).collect()));
        }
        if !rays_arr.is_empty() {
            let mut out_rays: Vec<Value> = Vec::new();
            for ry in &rays_arr {
                let d = ry.get("d").and_then(Value::as_f64).unwrap_or(f64::NAN);
                if d > 1e-6 {
                    let line = vec![
                        crate::geo::PZ {
                            x: ry.get("x0").and_then(Value::as_f64).unwrap_or(f64::NAN),
                            y: ry.get("y0").and_then(Value::as_f64).unwrap_or(f64::NAN),
                            z: None,
                        },
                        crate::geo::PZ {
                            x: ry.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
                            y: ry.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
                            z: None,
                        },
                    ];
                    for run in crate::surface_merge::visible_runs(&line, false, own_opt, &o.later) {
                        if let (Some(a), Some(b)) = (run.first(), run.last()) {
                            let mut obj = ry.as_object().cloned().unwrap_or_default();
                            obj.insert("x0".into(), crate::js::jnum(a.x));
                            obj.insert("y0".into(), crate::js::jnum(a.y));
                            obj.insert("x".into(), crate::js::jnum(b.x));
                            obj.insert("y".into(), crate::js::jnum(b.y));
                            obj.insert("d".into(), crate::js::jnum(crate::js::hypot(b.x - a.x, b.y - a.y)));
                            out_rays.push(Value::Object(obj));
                        }
                    }
                } else {
                    out_rays.push(ry.clone());
                }
            }
            sh.insert("rays".into(), Value::Array(out_rays));
        }
        if has_clip {
            if let Some(lines) = lines_obj {
                let mut sh_lines = Map::new();
                let mut sh_line1 = Map::new();
                for (k, v) in &lines {
                    let pts: Vec<crate::geo::PZ> =
                        if arr(Some(v)).len() >= 2 { arr(Some(v)).iter().map(pz_of_value).collect() } else { Vec::new() };
                    let runs =
                        if pts.len() >= 2 { crate::surface_merge::visible_runs(&pts, false, Some(&o.mine), &[]) } else { Vec::new() };
                    sh_lines.insert(k.clone(), Value::Array(runs.iter().map(|r| pz_run_json(r)).collect()));
                    if let Some(longest) = runs.iter().max_by_key(|r| r.len())
                        && longest.len() >= 2
                    {
                        sh_line1.insert(k.clone(), pz_run_json(longest));
                    }
                }
                sh.insert("lines".into(), Value::Object(sh_lines));
                sh.insert("line1".into(), Value::Object(sh_line1));
                if let Some(sections) = info_obj.get("sections").and_then(Value::as_array) {
                    let kept: Vec<Value> = sections
                        .iter()
                        .filter(|sec| {
                            let q = sec
                                .get("L")
                                .and_then(Value::as_array)
                                .and_then(|a| a.first())
                                .or_else(|| sec.get("R").and_then(Value::as_array).and_then(|a| a.first()));
                            q.is_some_and(|q| {
                                let x = q.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
                                let y = q.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
                                o.mine.iter().any(|r| tin::point_in_poly(x, y, r))
                            })
                        })
                        .cloned()
                        .collect();
                    sh.insert("sections".into(), Value::Array(kept));
                }
            }
            if poly_arr.len() >= 3 {
                let pts: Vec<crate::geo::PZ> = poly_arr.iter().map(pz_of_value).collect();
                let runs = crate::surface_merge::visible_runs(&pts, true, Some(&o.mine), &[]);
                sh.insert("outline".into(), Value::Array(runs.iter().map(|r| pz_run_json(r)).collect()));
            }
        }
        if let Some(item) = out.items.get_mut(i) {
            item.shown = Some(Value::Object(sh));
        }
    }
}
