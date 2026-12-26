//! `cadcount-ui.js`'s pure state: "Count from the drawing" (0.7 TD.3). The dialog counts the open drawing by block, by
//! layer + entity type or by text (`cadcount`), plans the marks on the sheets (`cadmarks::plan_marks`) and lets the
//! takeoff add them to a count item (one undo step). The dialog's widgets and the takeoff commit are the UI's.

use serde_json::{Map, Value, json};

use crate::cadcount::{self, Index, IndexOpts};
use crate::cadmarks;
use crate::cadset;
use crate::jv;

/// Rows shown in a list; the search narrows it.
pub const LIST_MAX: usize = 400;

/// The dialog's state (`cadcount-ui.js`'s `S`).
#[derive(Clone, Debug)]
pub struct CountDialog {
    /// `block` | `shape` | `text`
    pub tab: String,
    /// `sheet` | `drawing`
    pub scope: String,
    /// the block's catalog key
    pub block: Option<String>,
    /// a dynamic block's variant state (None = every state)
    pub variant: Option<String>,
    pub nested: bool,
    /// a block's layer (empty = every layer)
    pub layer: String,
    pub hidden: bool,
    pub q: String,
    pub shape_layer: String,
    pub shape_type: String,
    pub inside: bool,
    pub text: String,
    /// `exact` | `contains` | `word`
    pub mode: String,
    /// an attribute tag (empty = any)
    pub attr: String,
    /// the count item the marks join (empty = a new item)
    pub target: String,
    pub new_name: String,
}

impl Default for CountDialog {
    fn default() -> Self {
        CountDialog {
            tab: "block".into(),
            scope: "sheet".into(),
            block: None,
            variant: None,
            nested: true,
            layer: String::new(),
            hidden: false,
            q: String::new(),
            shape_layer: String::new(),
            shape_type: String::new(),
            inside: false,
            text: String::new(),
            mode: "exact".into(),
            attr: String::new(),
            target: String::new(),
            new_name: String::new(),
        }
    }
}

impl CountDialog {
    pub fn new() -> Self {
        Self::default()
    }

    /// The drawing's index, with the layer panel's overrides.
    pub fn index(set: &Value) -> Index {
        let cad = set.get("cad").unwrap_or(&Value::Null);
        let model = cad.get("model").unwrap_or(&Value::Null);
        let ov = cad.get("layerOverride").filter(|v| v.is_object());
        cadcount::index_drawing(model, Some(&IndexOpts { xrefs: Vec::new(), limits: None, override_map: ov }))
    }

    /// The refs of a scope: the sheet's visible objects, or the whole drawing.
    pub fn refs(set: &Value, ix: &Index, sheet_index: usize, scope: &str) -> Vec<Value> {
        if scope == "drawing" {
            return ix.all().to_vec();
        }
        let sheet = set.get("cad").and_then(|c| c.get("sheets")).and_then(Value::as_array).and_then(|a| a.get(sheet_index));
        let Some(sheet) = sheet else { return Vec::new() };
        cadset::sheet_refs(sheet, ix).iter().filter_map(|e| e.get("ref").cloned()).collect()
    }

    /// `catFor(scope)`: the drawing's catalog (blocks, shapes, layers, texts, attributes) for the scope.
    pub fn catalog(&self, set: &Value, sheet_index: usize) -> Value {
        let ix = Self::index(set);
        let refs = Self::refs(set, &ix, sheet_index, &self.scope);
        cadcount::catalog(&ix, &refs)
    }

    /// `hiddenIn(scope)`: the hidden layers of the scope's refs.
    pub fn hidden_layers(&self, set: &Value, sheet_index: usize) -> Vec<Value> {
        let ix = Self::index(set);
        let refs = Self::refs(set, &ix, sheet_index, &self.scope);
        cadcount::hidden_layers(&ix, Some(&refs))
    }

    /// `count()`: the block / shape / text count for the current choices, or None when nothing is picked yet.
    pub fn count(&self, set: &Value, sheet_index: usize) -> Option<Value> {
        let mut ix = Self::index(set);
        let refs = Self::refs(set, &ix, sheet_index, &self.scope);
        let hidden = if self.hidden { "include" } else { "skip" };
        match self.tab.as_str() {
            "block" => {
                let block = self.block.as_ref()?;
                let mut q = Map::new();
                q.insert("names".into(), json!([block]));
                if let Some(v) = &self.variant {
                    q.insert("variant".into(), json!(v));
                }
                q.insert("nested".into(), json!(if self.nested { "all" } else { "top" }));
                q.insert("layers".into(), if self.layer.is_empty() { Value::Null } else { json!([self.layer]) });
                q.insert("hidden".into(), json!(hidden));
                Some(cadcount::count_blocks(&ix, &refs, &Value::Object(q)))
            }
            "shape" => {
                if self.shape_layer.is_empty() && self.shape_type.is_empty() {
                    return None;
                }
                let q = json!({
                    "layer": self.shape_layer,
                    "type": self.shape_type,
                    "hidden": hidden,
                    "inside": if self.inside {
                        set.get("cad").and_then(|c| c.get("model")).map_or(Value::Null, |m| json!({ "model": m }))
                    } else { Value::Null },
                });
                if self.inside && self.scope != "drawing" {
                    // inside blocks: only what this sheet shows (cadcount-ui's accept: placeRef visible on the sheet)
                    let visible: Vec<String> = refs.iter().map(|r| jv::stringify(r)).collect();
                    let accept = |r: &Value| visible.iter().any(|k| *k == jv::stringify(r));
                    Some(cadcount::count_shapes_with(&mut ix, &refs, &q, Some(&accept)))
                } else {
                    Some(cadcount::count_shapes(&mut ix, &refs, &q))
                }
            }
            "text" => {
                let text = self.text.trim();
                if text.is_empty() {
                    return None;
                }
                let q = json!({
                    "text": text,
                    "mode": self.mode,
                    "attribute": if self.attr.is_empty() { Value::Null } else { json!(self.attr) },
                    "hidden": hidden,
                });
                Some(cadcount::count_texts(&ix, &refs, &q))
            }
            _ => None,
        }
    }

    /// `nameFor()`: the name a new count item takes (the block's name and variant, the layer and type, or the text).
    pub fn name_for(&self, set: &Value, sheet_index: usize) -> String {
        match self.tab.as_str() {
            "block" => {
                let cat = self.catalog(set, sheet_index);
                let key = self.block.as_deref().unwrap_or("");
                let base = cat
                    .get("blocks")
                    .and_then(Value::as_array)
                    .and_then(|a| a.iter().find(|b| jv::str(b.get("key")) == Some(key)))
                    .map(|b| jv::to_string(b.get("name")))
                    .unwrap_or_default();
                match &self.variant {
                    Some(v) if !v.is_empty() => format!("{base} – {v}"),
                    _ => base,
                }
            }
            "shape" => [self.shape_layer.as_str(), self.shape_type.as_str()]
                .iter()
                .filter(|s| !s.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" "),
            "text" => self.text.trim().to_string(),
            _ => String::new(),
        }
    }

    /// `planMarks({ set, sheetIndex, scope, found, existing })`: the new marks on the sheets and how many were already there.
    pub fn plan(&self, set: &Value, sheet_index: usize, found: &[Value], existing: &[Value]) -> Value {
        cadmarks::plan_marks(set, sheet_index, &self.scope, found, existing, 0.25)
    }

    /// The target item's existing marks for `plan`'s `existing`.
    pub fn marks_of(tk: &Value, item: &str) -> Vec<Value> {
        jv::arr(tk.get("marks")).map(|m| m.iter().filter(|x| jv::str(x.get("item")) == Some(item)).cloned().collect()).unwrap_or_default()
    }
}

/// `agents.js drawingScales(set, model)` / `files-ui.js applyDrawingScales`: the scales a drawing gives its sheets, for
/// the sheets that have none yet in the takeoff → `{ '<hash>:<i>': scale record }`. A sheet with no usable units gets
/// none ("No scale"), never zero.
pub fn drawing_scales(set: &Value, state: &Value) -> Value {
    let mut map = Map::new();
    let hash = jv::to_string(set.get("hash"));
    let has_scale =
        |key: &str| state.get("sheets").and_then(|s| s.get(key)).and_then(|s| s.get("scale")).is_some_and(|s| jv::truthy(Some(s)));
    let record = |method: &str, fpu: f64, preset: Value, label: String| -> Value {
        let mut o = Map::new();
        o.insert("method".into(), json!(method));
        o.insert("ftPerUnit".into(), jv::n(fpu));
        o.insert("preset".into(), preset);
        o.insert("label".into(), json!(label));
        o.insert("cal".into(), Value::Null);
        Value::Object(o)
    };
    let sheets = set.get("cad").and_then(|c| c.get("sheets")).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    for sh in sheets {
        let index = sh.get("index").and_then(Value::as_f64).unwrap_or(0.0);
        let key = crate::model::sheet_key(&hash, index);
        let Some(sc) = sh.get("scale").filter(|s| jv::truthy(Some(s))) else { continue };
        if has_scale(&key) {
            continue;
        }
        let fpu = sc.get("ftPerUnit").and_then(Value::as_f64).unwrap_or(f64::NAN);
        if !fpu.is_finite() {
            continue;
        }
        let rec = if jv::str(sh.get("kind")) == Some("model") {
            record("drawing", fpu, Value::Null, jv::to_string(sc.get("label")))
        } else {
            match crate::units::match_preset(fpu, 1.0, 0.005) {
                Some((pm, _)) => {
                    let pf = crate::units::preset_ft_per_unit(pm.key, 1.0).unwrap_or(fpu);
                    record("preset", pf, json!(pm.key), pm.label.to_string())
                }
                None => record(
                    "drawing",
                    fpu,
                    Value::Null,
                    crate::i18n::tf("cad.scale.viewport", &[("scale", crate::i18n::F::S(crate::units::describe_scale(fpu, 1.0)))]),
                ),
            }
        };
        map.insert(key, rec);
    }
    Value::Object(map)
}

/// `cad-geom-ui.js`'s state for "Pick lines" (0.7 TD.4): the sheet's own geometry items, the picked ids, the active
/// item's measure kind, the marks a commit would add, and adding them to the takeoff (one undo step).
#[derive(Clone, Debug, Default)]
pub struct GeomTool {
    pub sel: Vec<String>,
    /// sheet key + the layer panel's choices: a change collects the sheet's geometry again and clears the pick
    pub tag: String,
    pub items: Vec<Value>,
    pub skipped: Value,
    pub clipped: bool,
    pub truncated: bool,
}

impl GeomTool {
    pub fn new() -> Self {
        Self::default()
    }

    fn override_tag(set: &Value) -> String {
        let ov = set.get("cad").and_then(|c| c.get("layerOverride")).and_then(Value::as_object);
        ov.map(|o| o.iter().map(|(k, v)| format!("{k}={}", jv::to_string(Some(v)))).collect::<Vec<_>>().join(";")).unwrap_or_default()
    }

    /// `geomList(sheet)`: collect the sheet's geometry when the sheet or the layer panel's choice changed; a change
    /// clears the pick.
    pub fn refresh(&mut self, set: &Value, sheet_index: usize, sheet_key: &str) {
        let tag = format!("{sheet_key}|{}", Self::override_tag(set));
        if self.tag == tag {
            return;
        }
        self.tag = tag;
        let g = crate::cadgeom::collect_geometry(set, sheet_index);
        self.items = jv::arr(g.get("items")).cloned().unwrap_or_default();
        self.skipped = g.get("skipped").cloned().unwrap_or(Value::Null);
        self.clipped = g.get("clipped").is_some_and(|v| jv::truthy(Some(v)));
        self.truncated = g.get("truncated").is_some_and(|v| jv::truthy(Some(v)));
        self.sel.clear();
    }

    /// `geomClick(p, additive)`: the object under `p` (within `tol`) joins or leaves the pick; a click on nothing
    /// clears it unless additive.
    pub fn click(&mut self, p: &Value, tol: f64, additive: bool) {
        let hit = crate::cadgeom::hit_test(&self.items, p, tol);
        if hit.is_null() {
            if !additive {
                self.sel.clear();
            }
            return;
        }
        let id = jv::to_string(hit.get("id"));
        if id.is_empty() {
            if !additive {
                self.sel.clear();
            }
            return;
        }
        match self.sel.iter().position(|x| *x == id) {
            Some(i) => {
                self.sel.remove(i);
            }
            None => self.sel.push(id),
        }
    }

    /// `geomWindow(a, b, additive)`: every object inside the window joins the pick (an additive window keeps it).
    pub fn window(&mut self, a: &Value, b: &Value, additive: bool) {
        if !additive {
            self.sel.clear();
        }
        for it in crate::cadgeom::in_window(&self.items, a, b) {
            let id = jv::to_string(it.get("id"));
            if !id.is_empty() && !self.sel.iter().any(|x| *x == id) {
                self.sel.push(id);
            }
        }
    }

    pub fn clear(&mut self) {
        self.sel.clear();
    }

    /// `geomSelected()`: the picked items in the sheet's order.
    pub fn selected(&self) -> Vec<Value> {
        self.items
            .iter()
            .filter(|i| {
                let id = jv::to_string(i.get("id"));
                !id.is_empty() && self.sel.iter().any(|s| *s == id)
            })
            .cloned()
            .collect()
    }

    /// `geomKind(item)`: the measure kind of the active item — its own `linear` or `area` type, else a second condition
    /// it takes — or None.
    pub fn kind_of(it: Option<&Value>) -> Option<&'static str> {
        let it = it?;
        match jv::str(it.get("type")) {
            Some("linear") => Some("linear"),
            Some("area") => Some("area"),
            _ => {
                let ks = crate::model::kinds_of(Some(it));
                if ks.iter().any(|k| k == "area") {
                    Some("area")
                } else if ks.iter().any(|k| k == "linear") {
                    Some("linear")
                } else {
                    None
                }
            }
        }
    }

    /// `marksFor(sel, kind)`: the marks the picked objects make (a run for each line/arc/polyline, an outline for each
    /// closed shape), with the skipped and approximate counts.
    pub fn marks(&self, kind: &str) -> Value {
        crate::cadgeom::marks_for(&self.selected(), kind)
    }

    /// `totals(sel, kind)`: the picked objects' length or area in the drawing's own units.
    pub fn totals(&self, kind: &str) -> Value {
        crate::cadgeom::totals(&self.selected(), kind)
    }

    /// `addGeometry()`: the picked objects as marks of the active item on `sheet`, in one undo step.
    pub fn add_marks(
        &self,
        tk: &mut crate::model::Takeoff,
        sheet: &str,
        item: &str,
        kind: &str,
        label: &str,
        area: Option<&str>,
    ) -> Result<Vec<String>, String> {
        let r = self.marks(kind);
        let list: Vec<Value> = jv::arr(r.get("list"))
            .map(|l| {
                l.iter()
                    .map(|m| {
                        let mut x = m.clone();
                        if let Some(o) = x.as_object_mut() {
                            o.insert("sheet".into(), Value::String(sheet.to_string()));
                            if let Some(a) = area {
                                o.insert("area".into(), Value::String(a.to_string()));
                            }
                        }
                        x
                    })
                    .collect()
            })
            .unwrap_or_default();
        if list.is_empty() {
            return Ok(Vec::new());
        }
        tk.add_marks(item, &list, Some(label), Some(kind))
    }
}

/// The layer panel's rows: the drawing's layers plus the layers the sheet's objects use, sorted naturally.
pub fn layer_names(set: &Value, sheet_index: usize) -> Vec<String> {
    let cad = set.get("cad").unwrap_or(&Value::Null);
    let layers = cad
        .get("drawing")
        .and_then(|d| d.get("layers"))
        .and_then(Value::as_array)
        .or_else(|| cad.get("layers").and_then(Value::as_array))
        .cloned()
        .unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    for l in &layers {
        let name = jv::str(l.get("name")).unwrap_or("").to_string();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    for c in layer_counts(set, sheet_index) {
        let name = jv::str(c.get("name")).unwrap_or("").to_string();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.sort_by(|a, b| crate::collate::locale_compare(a, b).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
    names
}

/// `counts`: how many of the sheet's visible objects sit on each layer.
pub fn layer_counts(set: &Value, sheet_index: usize) -> Vec<Value> {
    let ix = CountDialog::index(set);
    let refs = CountDialog::refs(set, &ix, sheet_index, "sheet");
    let mut counts: Vec<(String, usize)> = Vec::new();
    for r in &refs {
        let l = jv::str(r.get("layer")).unwrap_or("").to_string();
        match counts.iter_mut().find(|(name, _)| *name == l) {
            Some((_, n)) => *n = n.saturating_add(1),
            None => counts.push((l, 1)),
        }
    }
    counts.iter().map(|(name, n)| json!({ "name": name, "count": *n as f64 })).collect()
}

/// Is the layer hidden by the file itself (off or frozen), before the layer panel's override?
pub fn file_hidden(set: &Value, name: &str) -> bool {
    let cad = set.get("cad").unwrap_or(&Value::Null);
    let layers =
        cad.get("drawing").and_then(|d| d.get("layers")).and_then(Value::as_array).or_else(|| cad.get("layers").and_then(Value::as_array));
    if let Some(layers) = layers
        && let Some(l) = layers.iter().rev().find(|l| jv::str(l.get("name")) == Some(name))
    {
        let on = jv::truthy(l.get("on"));
        let plot = !matches!(l.get("plot"), Some(Value::Bool(false)));
        return !(on && plot);
    }
    false
}

/// What the file says about a layer for the panel's state line: `frozen`, `off`, or `""`.
pub fn file_state(set: &Value, name: &str) -> &'static str {
    let tb =
        set.get("cad").and_then(|c| c.get("model")).and_then(|m| m.get("tables")).and_then(|t| t.get("layers")).and_then(Value::as_array);
    if let Some(ls) = tb
        && let Some(l) = ls.iter().rev().find(|l| jv::str(l.get("name")) == Some(name))
    {
        if jv::truthy(l.get("frozen")) {
            return "frozen";
        }
        if jv::truthy(l.get("off")) {
            return "off";
        }
    }
    if file_hidden(set, name) { "off" } else { "" }
}

/// Does the set carry a layer override for `name` (`changed here`)?
pub fn has_override(set: &Value, name: &str) -> bool {
    set.get("cad").and_then(|c| c.get("layerOverride")).and_then(Value::as_object).is_some_and(|o| o.contains_key(name))
}

/// Set (Some(on)) or clear (None) a layer's panel override (`cad.layerOverride`), returning the new set. A layer
/// whose panel choice equals the file's own state has no override.
pub fn set_layer_override(set: &Value, name: &str, on: Option<bool>) -> Value {
    let mut out = set.clone();
    let Some(o) = out.as_object_mut() else { return out };
    let Some(cad) = o.get_mut("cad").and_then(Value::as_object_mut) else { return out };
    let ov = cad.entry("layerOverride".to_string()).or_insert_with(|| Value::Object(Map::new()));
    if !ov.is_object() {
        *ov = Value::Object(Map::new());
    }
    if let Some(m) = ov.as_object_mut() {
        match on {
            Some(b) => {
                m.insert(name.to_string(), Value::Bool(b));
            }
            None => {
                m.remove(name);
            }
        }
    }
    out
}
