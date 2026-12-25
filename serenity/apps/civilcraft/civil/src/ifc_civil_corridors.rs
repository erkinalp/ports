//! ifc-civil-corridors.js — 0.16.0 (0.7.1 71.24, 71.26/B, 0.13 PERF.79): the corridor half of the whole-project IFC
//! export, moved out of `writeCivilIfc()` unchanged as one per-feature writer. It writes, through the writer context
//! (`CivilIfcCtx`):
//!
//! - **surfaces**: each non-empty model surface (the existing ground `eg`, the graded `fg`, the extra TIN surfaces) as an
//!   `IfcGeographicElement` `TERRAIN` body (a TIN in IFC4X3) — `IfcTriangulatedIrregularNetwork` / face set / shell
//!   through the context — with `CadCraft_Surface`. The existing ground's element is the one an IFC4X3 earthworks cut
//!   voids.
//! - **roads**: `IfcRoad > IfcRoadPart` (4.3) or one `IfcGroup` per road (IFC4/2x3), with `Pset_RoadDesignCriteriaCommon`
//!   and `CadCraft_Corridor`; every part as `IfcPavement` / `IfcKerb` / `IfcGeographicElement` (lane, shoulder, gutter,
//!   curb, planting strip, sidewalk) with its quantities and `CadCraft_CorridorPart`; the pavement courses as `IfcCourse`
//!   solids aggregated into their part, each with a material, `Qto_CourseBaseQuantities`, `CadCraft_Course` and the
//!   part's `IfcMaterialLayerSet` (top down, one code per set); the earthworks (cut / fill), a cut voiding the existing
//!   ground in 4.3; the alignment (a 4.3 alignment referenced in the road and positioning its elements).
//! - **railways**: `IfcRailway > IfcRailwayPart TRACK / SUBSTRUCTURE` (4.3) or an `IfcGroup` (IFC4/2x3); each rail
//!   (`IfcRail`, a `Qto_RailBaseQuantities` length and weight), each track's sleepers (`IfcTrackElement` SLEEPER, every
//!   sleeper an `IfcMappedItem` of one shared `IfcRepresentationMap` box, `Qto_SleeperBaseQuantities` + count, spacing,
//!   material), the ballast bed and the sub-ballast (`IfcCourse` BALLASTBED / USERDEFINED `Sub-ballast`), the earthworks
//!   and the alignment as for a road.
//! - **pads**: the graded pad top (TERRAIN `IfcGeographicElement`, `CadCraft_Pad`), its earthworks (cuts void the
//!   ground in 4.3) and its retaining walls (`IfcWall` RETAININGWALL, `Qto_WallBaseQuantities`,
//!   `CadCraft_RetainingWall`).
//!
//! Ported here in full: [`write_ifc_corridors`] — the JS function's 232 lines and every branch it takes (all three
//! schemas: `X4` chooses the 4.3 classes and the voids / references / positions, IFC4 and 2x3 take the group and
//! `put` path). The attribute tokens (`stepString`, `stepList`, `R`, `E`, `fin`), the `PART` / `SIDE` / `COURSE` /
//! `RP_NAME` tables, the earthworks helper, the material and sleeper-map caches and the counts are all here.
//!
//! What the context provides (and what stays open): this function is one of `writeCivilIfc`'s per-feature writers, so
//! it takes the writer's closures as the [`CivilIfcCtx`] trait — `X4`, `w.ent` / `w.pt` / `w.dir` (the schema-aware
//! STEP writer of `ifc/writer.js`, including the schema table that orders attributes and turns an unknown
//! enumeration into USERDEFINED), `root`, `pset`, `qto`, `element`, `body`, `shape`, `place`, `isCut`, the local
//! coordinate shift, the unit factors, the counts, the containment map, the site and its children, `designProps`, `alOut`
//! and `MPS` (the last three come from `ifc/align-write.js`). The `ifc-civil` slice supplies the STEP writer, the
//! schema tables and those closures; [`crate::ifc_civil_model`] (CIV-006) supplies the `model` this reads — the
//! corridor parts, cut / fill meshes, course and track solids, surfaces, pads and walls are already gathered there.
//! `element()`'s class fallback (IFC4 `IfcCivilElement`, IFC2x3 `IfcBuildingElementProxy`), the `_ot` label, the
//! mesh tessellation and the property-set entity writing are the context's, as the JS closures are `writeCivilIfc`'s.
//!
//! Deviations, all only on model input the 0.16.0 gatherer never produces: JS throws on a part kind outside `PART`
//! (`PART[p.part].rp`) and on a missing `walls` / `sleepers` / `rails` array; here an unknown part is skipped (no
//! panic) and a missing array reads as empty. `SIDE[p.side]` outside `L` / `R` is the string `"undefined"` where JS
//! concatenates `undefined`, and `null` (`PropVal::Null`) where it is a property value.
//!
//! Oracle: `tests/ifc_civil_corridors.rs` over `tests/fixtures/ifc_civil_corridors/` — the 0.16.0 JS function run
//! under Node with a recording context over the same `model` JSON, in IFC4X3 and IFC4, comparing every call the
//! function makes into the context (entity class, tag, attributes, property rows, quantities, element spec, body
//! mesh, containment) and the final counts.

use std::collections::HashMap;

use serde_json::Value;

use crate::ifc_civil_model::Mesh;
use crate::js::{arr, fin, hypot3, num_to_string, number, string_of, to_fixed, to_js_string, truthy};

/// An entity reference from the writer's context (`#12` in the STEP writer; opaque here).
pub type Id = String;

/// One attribute value handed to the context's `root` / `w.ent`: a reference to another entity, an already-formatted
/// Part 21 token (`S(...)`, `L(...)`, `R(...)`, `E(...)`, `'1.'`), or null / unset.
#[derive(Clone, Debug, PartialEq)]
pub enum Attr {
    Null,
    Id(Id),
    Raw(String),
}

/// A property value of a `pset` row, as the JS row's `[name, value, type]` carries it.
#[derive(Clone, Debug, PartialEq)]
pub enum PropVal {
    Null,
    Num(f64),
    Str(String),
    Bool(bool),
}

/// One `pset` property row: `[name, value, PROP_T key]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub name: String,
    pub value: PropVal,
    pub kind: &'static str,
}

/// One `qto` quantity row: `[name, kind, value]` (`len` / `area` / `vol` / `count` / `kg`).
#[derive(Clone, Debug, PartialEq)]
pub struct Qty {
    pub key: &'static str,
    pub kind: &'static str,
    pub value: f64,
}

/// The argument of the context's `element({ cls, pre, name, label, tag, rep, at, extra })`.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementSpec {
    pub cls: String,
    pub pre: String,
    pub name: String,
    pub label: String,
    pub tag: String,
    pub rep: Option<Id>,
    pub at: Option<Id>,
    pub extra: Vec<(String, Attr)>,
}

/// One `IfcShapeRepresentation` of the context's `shape(reps)`: `[context, identifier, type, items]`.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeRep {
    pub context: Id,
    pub ident: String,
    pub ty: String,
    pub items: Vec<Id>,
}

/// The counters this writer increments (the JS `counts` fields it touches).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    Surfaces,
    Earthworks,
    Courses,
    RoadParts,
    Roads,
    Railways,
    Pads,
    Walls,
}

/// The writer context `writeCivilIfc()`'s closure hands a per-feature writer. Every method is one of the JS `ctx`
/// names the corridor writer destructures: `X4`, `w.ent` / `w.pt` / `w.dir`, `root(cls, tag, attrs)`,
/// `pset(objs, name, props, tag)`, `qto(objs, name, qs, tag)`, `element(spec)`, `body(mesh, opts)`, `shape(reps)`,
/// `place(rel, at)`, `isCut`, `designProps`, `alOut`, `MPS`, `lx` / `ly` / `lz`, `um`, `m2`, `meshArea`, `counts`,
/// `site`, `siteLP`, `siteKids.push`, `put`, `contain.set`, and the shared `O3` / `ax2d0` / `cBody` ids.
pub trait CivilIfcCtx {
    /// `X4`: the schema is IFC4X3_ADD2 (else IFC4 or IFC2X3 — this writer treats them alike).
    fn x4(&self) -> bool;
    /// `lx(x)` / `ly(y)` / `lz(z)`: the file origin subtracted.
    fn lx(&self, x: f64) -> f64;
    fn ly(&self, y: f64) -> f64;
    fn lz(&self, z: f64) -> f64;
    /// `um`: metres per project unit (1, 0.3048 or 1200/3937).
    fn um(&self) -> f64;
    /// `m2(a)`: square project units to square metres.
    fn m2(&self, a: f64) -> f64;
    /// `meshArea(mesh)`: the mesh's triangle area in square metres.
    fn mesh_area(&self, mesh: &Mesh) -> f64;
    /// `O3`: the cached `w.pt([0, 0, 0])`.
    fn o3(&mut self) -> Id;
    /// `ax2d0`: the shared identity `IfcAxis2Placement2D`.
    fn ax2d0(&mut self) -> Id;
    /// `cBody`: the Body representation subcontext.
    fn c_body(&mut self) -> Id;
    /// `siteLP`: the site's placement.
    fn site_lp(&mut self) -> Id;
    /// `site`: the `IfcSite` entity.
    fn site(&mut self) -> Id;
    /// `siteKids.push(el)`.
    fn site_kids_push(&mut self, el: Id);
    /// `put(container, el)`: add an element to a container's list (`contain.get(container).push(el)`).
    fn put(&mut self, container: Id, el: Id);
    /// `contain.set(container, items)`: replace a container's list.
    fn contain_set(&mut self, container: Id, items: Vec<Id>);
    /// `root(cls, tag, attrs)`: a rooted entity (GlobalId from the seed and the tag).
    fn root(&mut self, cls: &str, tag: &str, attrs: &[(&str, Attr)]) -> Id;
    /// `w.ent(cls, attrs)`: a STEP entity (not rooted).
    fn w_ent(&mut self, cls: &str, attrs: &[(&str, Attr)]) -> Id;
    /// `w.pt(p)`.
    fn w_pt(&mut self, p: &[f64]) -> Id;
    /// `w.dir(d)`.
    fn w_dir(&mut self, d: &[f64]) -> Id;
    /// `pset(objs, name, props, tag)`.
    fn pset(&mut self, objs: &[Id], name: &str, props: &[Prop], tag: &str);
    /// `qto(objs, name, qs, tag)`.
    fn qto(&mut self, objs: &[Id], name: &str, qs: &[Qty], tag: &str);
    /// `element({ cls, pre, name, label, tag, rep, at, extra })`.
    fn element(&mut self, spec: ElementSpec) -> Id;
    /// `body(mesh, { tin })`: the body representation with the mesh as its item.
    fn body(&mut self, mesh: &Mesh, tin: bool) -> Id;
    /// `shape(reps)`: the product definition shape of the given representations.
    fn shape(&mut self, reps: &[ShapeRep]) -> Id;
    /// `place(rel)`: an `IfcLocalPlacement` under `rel`.
    fn place(&mut self, rel: Option<Id>) -> Id;
    /// `isCut(el)`: the element is an `IfcEarthworksCut` (a subtraction in 4.3, never contained).
    fn is_cut(&mut self, el: &Id) -> bool;
    /// `designProps(design)` (`ifc/align-write.js`): the design speed / class rows of a corridor.
    fn design_props(&mut self, design: Option<&Value>) -> Vec<Prop>;
    /// `alOut.get(alignment)`: the written alignment entity for an alignment id, if any.
    fn al_out(&mut self, alignment: &str) -> Option<Id>;
    /// `MPS[unit]`: km/h → 1/3.6, mph → 0.44704, anything else NaN.
    fn mps(&self, unit: &str) -> f64;
    /// `counts.<what>++`.
    fn count(&mut self, what: Count);
}

// ---------------------------------------------------------------------------- Part 21 tokens (ifc/step.js, writer.js)

/// `stepString(str)`: a Part 21 string token — `'` and `\` doubled, printable ASCII as it is, other characters as
/// `\X2\hhhh\X0\` UTF-16 units (a surrogate pair inside one run; no `\X4\`).
pub fn step_string(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        let c = ch as u32;
        if c == 39 {
            out.push_str("''");
        } else if c == 92 {
            out.push_str("\\\\");
        } else if (32..127).contains(&c) {
            out.push(ch);
        } else {
            let mut units = [0u16; 2];
            let mut run = String::new();
            for u in ch.encode_utf16(&mut units) {
                run.push_str(&format!("{:04X}", u));
            }
            out.push_str("\\X2\\");
            out.push_str(&run);
            out.push_str("\\X0\\");
        }
    }
    format!("'{}'", out)
}

/// `stepList(a)`: a list of already-formatted tokens.
pub fn step_list(a: &[Id]) -> String {
    format!("({})", a.join(","))
}

/// `R(v, d)` (writer.js): a REAL token — always with a `.`, trailing zeros dropped, non-finite as `0.`.
pub fn real(v: f64, digits: usize) -> String {
    if !v.is_finite() {
        return "0.".into();
    }
    let x = if v.abs() < 0.5 * 10f64.powi(-(digits as i32)) { 0.0 } else { v };
    let mut s = to_fixed(x, digits);
    if let Some(dot) = s.find('.') {
        while s.len() > dot + 1 && s.ends_with('0') {
            s.pop();
        }
    }
    if !s.contains('.') {
        s.push('.');
    }
    if s == "-0." {
        return "0.".into();
    }
    s
}

/// `E(v)` (writer.js): an enumeration value.
pub fn enum_tok(v: &str) -> String {
    let body: String = v.to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    format!(".{}.", body)
}

fn s(x: &str) -> Attr {
    Attr::Raw(step_string(x))
}

fn l(ids: &[Id]) -> Attr {
    Attr::Raw(step_list(ids))
}

fn prop(name: &str, value: PropVal, kind: &'static str) -> Prop {
    Prop { name: name.to_string(), value, kind }
}

fn pnum(name: &str, value: f64, kind: &'static str) -> Prop {
    prop(name, PropVal::Num(value), kind)
}

fn pstr(name: &str, value: &str, kind: &'static str) -> Prop {
    prop(name, PropVal::Str(value.to_string()), kind)
}

fn pbool(name: &str, value: bool, kind: &'static str) -> Prop {
    prop(name, PropVal::Bool(value), kind)
}

fn qty(key: &'static str, kind: &'static str, value: f64) -> Qty {
    Qty { key, kind, value }
}

/// The JS value of a model field carried into a `pset` row as it is (number / text / boolean; absent as null).
fn model_prop(v: Option<&Value>) -> PropVal {
    match v {
        None | Some(Value::Null) => PropVal::Null,
        Some(Value::Bool(b)) => PropVal::Bool(*b),
        Some(Value::Number(n)) => PropVal::Num(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(x)) => PropVal::Str(x.clone()),
        Some(x) => PropVal::Str(to_js_string(x)),
    }
}

/// `x + ':1'` as JS concatenates it.
fn slope_text(v: Option<&Value>) -> String {
    format!("{}:1", string_of(v))
}

// ---------------------------------------------------------------------------- the tables

struct PartDef {
    cls: &'static str,
    pre: &'static str,
    label: &'static str,
    rp: &'static str,
}

fn part_def(name: &str) -> Option<PartDef> {
    match name {
        "lane" => Some(PartDef { cls: "IfcPavement", pre: "NOTDEFINED", label: "Lanes", rp: "CARRIAGEWAY" }),
        "shoulder" => Some(PartDef { cls: "IfcPavement", pre: "NOTDEFINED", label: "Shoulder", rp: "SHOULDER" }),
        "gutter" => Some(PartDef { cls: "IfcPavement", pre: "USERDEFINED", label: "Gutter", rp: "CARRIAGEWAY" }),
        "curb" => Some(PartDef { cls: "IfcKerb", pre: "NOTDEFINED", label: "Curb", rp: "ROADSIDE" }),
        "strip" => Some(PartDef { cls: "IfcGeographicElement", pre: "VEGETATION", label: "Planting strip", rp: "ROADSIDE" }),
        "walk" => Some(PartDef { cls: "IfcPavement", pre: "USERDEFINED", label: "Sidewalk", rp: "SIDEWALK" }),
        _ => None,
    }
}

fn side_name(side: &str) -> Option<&'static str> {
    match side {
        "L" => Some("left"),
        "R" => Some("right"),
        _ => None,
    }
}

fn side_prop(side: &str) -> PropVal {
    match side_name(side) {
        Some(x) => PropVal::Str(x.to_string()),
        None => PropVal::Null,
    }
}

fn rp_name(rp: &str) -> &str {
    match rp {
        "CARRIAGEWAY" => "Carriageway",
        "SHOULDER" => "Shoulders",
        "ROADSIDE" => "Roadside",
        "SIDEWALK" => "Sidewalks",
        _ => rp,
    }
}

/// `COURSE[kind]` → (predefined type, label).
fn course_def(kind: &str) -> Option<(&'static str, &'static str)> {
    match kind {
        "surface" => Some(("PAVEMENT", "Surface course")),
        "binder" => Some(("PAVEMENT", "Binder course")),
        "base" => Some(("USERDEFINED", "Base course")),
        "subbase" => Some(("USERDEFINED", "Subbase")),
        "capping" => Some(("USERDEFINED", "Capping layer")),
        "other" => Some(("USERDEFINED", "Course")),
        _ => None,
    }
}

const COURSE_OTHER: (&str, &str) = ("USERDEFINED", "Course");

fn course_label(kind: &str) -> Option<&'static str> {
    course_def(kind).map(|x| x.1)
}

// ---------------------------------------------------------------------------- model helpers

/// A mesh object of the model as the gatherer writes them (`{ pos, idx, closed }`); an empty mesh if not an object.
fn mesh_of(v: Option<&Value>) -> Mesh {
    let pos = v
        .and_then(|m| m.get("pos"))
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|x| number(Some(x))).collect::<Vec<f64>>())
        .unwrap_or_default();
    let idx = v
        .and_then(|m| m.get("idx"))
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|x| number(Some(x)) as u32).collect::<Vec<u32>>())
        .unwrap_or_default();
    let closed = v.and_then(|m| m.get("closed")).is_some_and(|c| truthy(Some(c)));
    Mesh { pos, idx, closed }
}

/// A `{ cut, fill }` mesh field read as JS: the value when truthy, else none.
fn mesh_opt(v: Option<&Value>) -> Option<Mesh> {
    let v = v?;
    if !truthy(Some(v)) {
        return None;
    }
    Some(mesh_of(Some(v)))
}

/// `q.material || q.name || COURSE[q.course]?.label || 'Course'`.
fn course_material_name(q: &Value) -> String {
    for k in ["material", "name"] {
        if let Some(x) = q.get(k) {
            if truthy(Some(x)) {
                return to_js_string(x);
            }
        }
    }
    let kind = q.get("course").and_then(Value::as_str).unwrap_or("");
    course_label(kind).unwrap_or("Course").to_string()
}

/// `q.name || COURSE[q.course]?.label || 'Course'`.
fn course_layer_name(q: &Value) -> String {
    if let Some(x) = q.get("name") {
        if truthy(Some(x)) {
            return to_js_string(x);
        }
    }
    let kind = q.get("course").and_then(Value::as_str).unwrap_or("");
    course_label(kind).unwrap_or("Course").to_string()
}

/// `Math.max(a, b)` with the JS NaN rules (any NaN → NaN).
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

/// The file's material entity for a name, shared by every course and layer (`mats` map in JS).
fn material(ctx: &mut dyn CivilIfcCtx, mats: &mut HashMap<String, Id>, name: &str) -> Id {
    if let Some(id) = mats.get(name) {
        return id.clone();
    }
    let id = ctx.w_ent("IfcMaterial", &[("Name", s(name))]);
    mats.insert(name.to_string(), id.clone());
    id
}

// ---------------------------------------------------------------------------- the writer

/// `writeIfcCorridors(ctx)`: surfaces, roads (parts, courses, earthworks), railways (rails, sleepers, ballast,
/// earthworks), pads (top, earthworks, retaining walls) and their alignments.
pub fn write_ifc_corridors(ctx: &mut dyn CivilIfcCtx, model: &Value) {
    let x4 = ctx.x4();
    let site = ctx.site();
    let site_lp = ctx.site_lp();
    let o3 = ctx.o3();
    let ax2d0 = ctx.ax2d0();
    let c_body = ctx.c_body();
    let mut mats: HashMap<String, Id> = HashMap::new();
    let mut sleeper_maps: HashMap<String, Id> = HashMap::new();

    // ---- surfaces (first: in IFC 4.3 an IfcEarthworksCut is a subtraction that voids the existing ground)
    let mut eg_el: Option<Id> = None;
    for sv in arr(model.get("surfaces")) {
        let mesh = if sv.get("mesh").filter(|m| truthy(Some(m))).is_some() {
            let idx_n = sv.get("mesh").and_then(|m| m.get("idx")).and_then(Value::as_array).map_or(0, Vec::len);
            if idx_n == 0 {
                continue;
            }
            let pos = sv
                .get("mesh")
                .and_then(|m| m.get("pos"))
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|x| number(Some(x))).collect::<Vec<f64>>())
                .unwrap_or_default();
            let idx = sv
                .get("mesh")
                .and_then(|m| m.get("idx"))
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|x| number(Some(x)) as u32).collect::<Vec<u32>>())
                .unwrap_or_default();
            Mesh { pos, idx, closed: false }
        } else {
            let faces = arr(sv.get("faces"));
            if faces.is_empty() {
                continue;
            }
            let mut pos: Vec<f64> = Vec::new();
            for q in arr(sv.get("pts")) {
                pos.push(number(q.get("x")));
                pos.push(number(q.get("y")));
                pos.push(number(q.get("z")));
            }
            let mut idx: Vec<u32> = Vec::new();
            for f in faces {
                for x in arr(Some(f)) {
                    idx.push(number(Some(x)) as u32);
                }
            }
            Mesh { pos, idx, closed: false }
        };
        let key = sv.get("key").and_then(Value::as_str).unwrap_or("");
        let label = if key == "eg" {
            "Existing ground"
        } else if key.starts_with("xs:") {
            "Extra surface"
        } else {
            "Design surface"
        };
        let name = string_of(sv.get("name"));
        let tag = format!("surface|{}", key);
        let rep = ctx.body(&mesh, true);
        let el = ctx.element(ElementSpec {
            cls: "IfcGeographicElement".into(),
            pre: "TERRAIN".into(),
            name,
            label: label.into(),
            tag: tag.clone(),
            rep: Some(rep),
            at: None,
            extra: vec![("ObjectType".into(), s(label))],
        });
        ctx.put(site.clone(), el.clone());
        ctx.count(Count::Surfaces);
        if key == "eg" {
            eg_el = Some(el.clone());
        }
        let props = [
            pstr("Kind", label, "label"),
            pnum("Points", (mesh.pos.len() / 3) as f64, "int"),
            pnum("Triangles", (mesh.idx.len() / 3) as f64, "int"),
            pnum("SurfaceArea", ctx.mesh_area(&mesh), "area"),
        ];
        ctx.pset(&[el.clone()], "CadCraft_Surface", &props, &tag);
    }

    // ---- corridors: roads, their parts, earthworks
    for c in arr(model.get("corridors")) {
        let cid = string_of(c.get("id"));
        let alignment = string_of(c.get("alignment"));
        let al = ctx.al_out(&alignment);
        if truthy(c.get("track")) {
            write_track(ctx, &mut sleeper_maps, eg_el.as_ref(), c, &format!("rail|{}", cid), al.as_ref());
            continue;
        }
        let tag = format!("road|{}", cid);
        let name = string_of(c.get("name"));
        let mut part_el: HashMap<String, Id> = HashMap::new();
        ctx.count(Count::Roads);
        let mut els: Vec<Id> = Vec::new();
        let mut road: Option<Id> = None;
        let mut group: Option<Id> = None;
        let mut road_props: Vec<Prop> = ctx.design_props(c.get("design"));
        road_props.push(pstr("Alignment", &name, "label"));
        road_props.push(prop("FromStation", model_prop(c.get("from")), "len"));
        road_props.push(prop("ToStation", model_prop(c.get("to")), "len"));
        road_props.push(prop("Assembly", model_prop(c.get("assembly")), "text"));
        road_props.push(pstr("CutSlope", &slope_text(c.get("cutSlope")), "label"));
        road_props.push(pstr("FillSlope", &slope_text(c.get("fillSlope")), "label"));
        road_props.push(prop("SectionStep", model_prop(c.get("step")), "len"));
        road_props.push(prop("Superelevation", model_prop(c.get("superOn")), "bool"));
        road_props.push(prop("Provisional", model_prop(c.get("standIn")), "bool"));
        // road part type → { el, items } (4.3): kept in first-appearance order as the JS Map is
        let mut parts: Vec<(String, Id, Vec<Id>)> = Vec::new();
        if x4 {
            let pl = ctx.place(Some(site_lp.clone()));
            let rid = ctx.root(
                "IfcRoad",
                &tag,
                &[
                    ("Name", s(&name)),
                    ("ObjectPlacement", Attr::Id(pl)),
                    ("CompositionType", Attr::Raw(".ELEMENT.".into())),
                    ("PredefinedType", Attr::Raw(".NOTDEFINED.".into())),
                ],
            );
            road = Some(rid.clone());
            ctx.site_kids_push(rid);
            for p in arr(c.get("parts")) {
                let pname = string_of(p.get("part"));
                let Some(d) = part_def(&pname) else { continue };
                if parts.iter().any(|(k, _, _)| k == d.rp) {
                    continue;
                }
                let pl = ctx.place(Some(site_lp.clone()));
                let pel = ctx.root(
                    "IfcRoadPart",
                    &format!("{}|{}", tag, d.rp),
                    &[
                        ("Name", s(rp_name(d.rp))),
                        ("ObjectPlacement", Attr::Id(pl)),
                        ("UsageType", Attr::Raw(".LONGITUDINAL.".into())),
                        ("PredefinedType", Attr::Raw(enum_tok(d.rp))),
                    ],
                );
                parts.push((d.rp.to_string(), pel, Vec::new()));
            }
            if !parts.is_empty() {
                let related: Vec<Id> = parts.iter().map(|(_, el, _)| el.clone()).collect();
                ctx.root(
                    "IfcRelAggregates",
                    &format!("{}|parts", tag),
                    &[("RelatingObject", Attr::Id(road.clone().unwrap_or_default())), ("RelatedObjects", l(&related))],
                );
                for _ in 0..parts.len() {
                    ctx.count(Count::RoadParts);
                }
            }
            let d = c.get("design").filter(|v| truthy(Some(v)));
            let speed = d.and_then(|x| fin(x.get("speed")));
            let unit = string_of(d.and_then(|x| x.get("unit")));
            let design_speed = match speed {
                Some(v) => PropVal::Num(v * ctx.mps(&unit)),
                None => PropVal::Null,
            };
            let dcls = d.and_then(|x| x.get("cls")).filter(|v| truthy(Some(v))).map_or(PropVal::Null, |v| PropVal::Str(to_js_string(v)));
            let road_id = road.clone().unwrap_or_default();
            let criteria = [
                prop("Crossfall", model_prop(c.get("nc")), "ratio"),
                prop("LaneWidth", model_prop(c.get("laneWidth")), "pos"),
                prop("NumberOfThroughLanes", model_prop(c.get("lanes")), "count"),
                prop("DesignSpeed", design_speed, "speed"),
                prop("RoadDesignClass", dcls, "label"),
            ];
            ctx.pset(&[road_id.clone()], "Pset_RoadDesignCriteriaCommon", &criteria, &tag);
            ctx.pset(&[road_id], "CadCraft_Corridor", &road_props, &tag);
        } else {
            let gid = ctx.root("IfcGroup", &tag, &[("Name", s(&name)), ("ObjectType", s("Road"))]);
            group = Some(gid.clone());
            ctx.pset(&[gid], "CadCraft_Corridor", &road_props, &tag);
        }
        for p in arr(c.get("parts")) {
            let pname = string_of(p.get("part"));
            let Some(d) = part_def(&pname) else { continue };
            let side = string_of(p.get("side"));
            let ptag = format!("{}|{}|{}", tag, side, pname);
            let mesh = mesh_of(p.get("mesh"));
            let rep = ctx.body(&mesh, false);
            let el = ctx.element(ElementSpec {
                cls: d.cls.into(),
                pre: d.pre.into(),
                name: format!("{}, {}", d.label, side_name(&side).unwrap_or("undefined")),
                label: d.label.into(),
                tag: ptag.clone(),
                rep: Some(rep),
                at: None,
                extra: vec![],
            });
            els.push(el.clone());
            part_el.insert(format!("{}:{}", side, pname), el.clone());
            if x4 {
                for (k, _, items) in parts.iter_mut() {
                    if k == d.rp {
                        items.push(el.clone());
                    }
                }
            } else {
                ctx.put(site.clone(), el.clone());
            }
            let area = ctx.mesh_area(&mesh);
            if d.cls == "IfcPavement" {
                let len = number(p.get("length"));
                let pa = number(p.get("area"));
                let width = if len > 0.0 { pa / len } else { f64::NAN };
                let qs = [qty("Length", "len", len), qty("Width", "len", width), qty("GrossArea", "area", pa)];
                ctx.qto(&[el.clone()], "Qto_PavementBaseQuantities", &qs, &ptag);
            } else if d.cls == "IfcKerb" {
                let qs = [qty("Length", "len", number(p.get("length")))];
                ctx.qto(&[el.clone()], "Qto_KerbBaseQuantities", &qs, &ptag);
            }
            let props = [
                prop("Part", model_prop(p.get("part")), "label"),
                prop("Side", side_prop(&side), "label"),
                pnum("SurfaceArea", area, "area"),
            ];
            ctx.pset(&[el.clone()], "CadCraft_CorridorPart", &props, &ptag);
        }
        // the pavement courses under each part: IfcCourse solids aggregated into their part, with a material each,
        // Qto_CourseBaseQuantities and the part's IfcMaterialLayerSet (top down)
        struct ByPart {
            host: Id,
            items: Vec<Id>,
            layers: Vec<Value>,
            codes: Vec<String>,
        }
        let mut by_part: Vec<(String, ByPart)> = Vec::new();
        for q in arr(c.get("courses")) {
            let qside = string_of(q.get("side"));
            let qpart = string_of(q.get("part"));
            let key = format!("{}:{}", qside, qpart);
            let Some(host) = part_el.get(&key).cloned() else { continue };
            let Some(qmesh_v) = q.get("mesh").filter(|v| truthy(Some(v))) else { continue };
            let qmesh = mesh_of(Some(qmesh_v));
            let code = string_of(q.get("code"));
            let ctag = format!("{}|course|{}|{}|{}", tag, qside, code, string_of(q.get("k")));
            let qkind = q.get("course").and_then(Value::as_str).unwrap_or("");
            let (kpre, klabel) = course_def(qkind).unwrap_or(COURSE_OTHER);
            let qname = q.get("name").filter(|v| truthy(Some(v))).map(to_js_string);
            let label = qname.clone().unwrap_or_else(|| klabel.to_string());
            let Some(pd) = part_def(&qpart) else { continue };
            let rep = ctx.body(&qmesh, false);
            let el = ctx.element(ElementSpec {
                cls: "IfcCourse".into(),
                pre: kpre.into(),
                name: format!("{}, {}, {}", label, pd.label.to_lowercase(), side_name(&qside).unwrap_or("undefined")),
                label: if kpre == "USERDEFINED" { label.clone() } else { format!("Course: {}", label) },
                tag: ctag.clone(),
                rep: Some(rep),
                at: None,
                extra: vec![],
            });
            ctx.count(Count::Courses);
            if !by_part.iter().any(|(k, _)| k == &key) {
                by_part.push((key.clone(), ByPart { host: host.clone(), items: Vec::new(), layers: Vec::new(), codes: Vec::new() }));
            }
            if let Some(bp) = by_part.iter_mut().find(|(k, _)| k == &key) {
                bp.1.items.push(el.clone());
                if bp.1.codes.is_empty() || bp.1.codes.iter().any(|x| x == &code) {
                    if !bp.1.codes.iter().any(|x| x == &code) {
                        bp.1.codes.push(code.clone());
                    }
                    bp.1.layers.push(q.clone());
                }
            }
            if let Some(mv) = q.get("material").filter(|v| truthy(Some(v))) {
                let mname = to_js_string(mv);
                let m = material(ctx, &mut mats, &mname);
                ctx.root(
                    "IfcRelAssociatesMaterial",
                    &format!("mat|{}", ctag),
                    &[("RelatedObjects", l(&[el.clone()])), ("RelatingMaterial", Attr::Id(m))],
                );
            }
            let len = number(q.get("length"));
            let qa = number(q.get("area"));
            let width = if len > 0.0 { qa / len } else { f64::NAN };
            let qs = [
                qty("Length", "len", len),
                qty("Width", "len", width),
                qty("Thickness", "len", number(q.get("t"))),
                qty("Volume", "vol", number(q.get("volume"))),
            ];
            ctx.qto(&[el.clone()], "Qto_CourseBaseQuantities", &qs, &ctag);
            let props = [
                prop("Kind", model_prop(q.get("course")), "label"),
                prop("Material", model_prop(q.get("material")), "label"),
                prop("Thickness", model_prop(q.get("t")), "len"),
                pnum("PlanArea", ctx.m2(number(q.get("area"))), "area"),
                prop("Part", model_prop(q.get("part")), "label"),
                prop("Side", side_prop(&qside), "label"),
            ];
            ctx.pset(&[el.clone()], "CadCraft_Course", &props, &ctag);
        }
        for (key, bp) in by_part.iter() {
            ctx.root(
                "IfcRelAggregates",
                &format!("{}|courses|{}", tag, key),
                &[("RelatingObject", Attr::Id(bp.host.clone())), ("RelatedObjects", l(&bp.items))],
            );
            let mut layers: Vec<Id> = Vec::new();
            for q in &bp.layers {
                let mname = course_material_name(q);
                let lm = material(ctx, &mut mats, &mname);
                let lname = course_layer_name(q);
                let thick = js_max(number(q.get("t")), 1e-6);
                let layer = ctx.w_ent(
                    "IfcMaterialLayer",
                    &[("Material", Attr::Id(lm)), ("LayerThickness", Attr::Raw(real(thick, 6))), ("Name", s(&lname))],
                );
                layers.push(layer);
            }
            let set = ctx.w_ent("IfcMaterialLayerSet", &[("MaterialLayers", l(&layers)), ("LayerSetName", s(key))]);
            ctx.root(
                "IfcRelAssociatesMaterial",
                &format!("matset|{}|{}", tag, key),
                &[("RelatedObjects", l(&[bp.host.clone()])), ("RelatingMaterial", Attr::Id(set))],
            );
        }
        let ew = earthworks(
            ctx,
            x4,
            eg_el.as_ref(),
            &name,
            &tag,
            &|what| format!("{}, {}", name, what),
            (c.get("cut"), c.get("fill")),
            c.get("volumes"),
        );
        for el in ew {
            els.push(el.clone());
            if !ctx.is_cut(&el) {
                ctx.put(if x4 { road.clone().unwrap_or_default() } else { site.clone() }, el);
            }
        }
        for (_, el, items) in parts.iter() {
            if !items.is_empty() {
                ctx.contain_set(el.clone(), items.clone());
            }
        }
        if x4 {
            if let Some(al_id) = al.as_ref() {
                let rid = road.clone().unwrap_or_default();
                ctx.root(
                    "IfcRelReferencedInSpatialStructure",
                    &format!("{}|ref-al", tag),
                    &[("RelatedElements", l(&[al_id.clone()])), ("RelatingStructure", Attr::Id(rid.clone()))],
                );
                let mut prods = vec![rid];
                prods.extend(els.clone());
                ctx.root(
                    "IfcRelPositions",
                    &format!("{}|positions", tag),
                    &[("RelatingPositioningElement", Attr::Id(al_id.clone())), ("RelatedProducts", l(&prods))],
                );
            }
        }
        if let Some(g) = group.as_ref() {
            if !els.is_empty() {
                ctx.root(
                    "IfcRelAssignsToGroup",
                    &format!("{}|group", tag),
                    &[("RelatedObjects", l(&els)), ("RelatingGroup", Attr::Id(g.clone()))],
                );
            }
        }
    }

    // ---- pads, their slopes and retaining walls
    for p in arr(model.get("pads")) {
        let tag = format!("pad|{}", string_of(p.get("id")));
        let name = string_of(p.get("name"));
        ctx.count(Count::Pads);
        if truthy(p.get("top")) {
            let mesh = mesh_of(p.get("top"));
            let rep = ctx.body(&mesh, true);
            let top = ctx.element(ElementSpec {
                cls: "IfcGeographicElement".into(),
                pre: "TERRAIN".into(),
                name: name.clone(),
                label: "Graded pad".into(),
                tag: tag.clone(),
                rep: Some(rep),
                at: None,
                extra: vec![("ObjectType".into(), s("Graded pad"))],
            });
            ctx.put(site.clone(), top.clone());
            let props = [
                prop("Elevation", model_prop(p.get("z")), "len"),
                pstr("CutSlope", &slope_text(p.get("cutSlope")), "label"),
                pstr("FillSlope", &slope_text(p.get("fillSlope")), "label"),
                pnum("Area", ctx.m2(number(p.get("area"))), "area"),
            ];
            ctx.pset(&[top.clone()], "CadCraft_Pad", &props, &tag);
        }
        let ew = earthworks(
            ctx,
            x4,
            eg_el.as_ref(),
            &name,
            &tag,
            &|what| format!("{}, {}", name, what),
            (p.get("cut"), p.get("fill")),
            p.get("volumes"),
        );
        for el in ew {
            if !ctx.is_cut(&el) {
                ctx.put(site.clone(), el);
            }
        }
        for (k, wl) in arr(p.get("walls")).iter().enumerate() {
            let wt = format!("{}|wall|{}", tag, k);
            let mesh = mesh_of(wl.get("mesh"));
            let rep = ctx.body(&mesh, false);
            let el = ctx.element(ElementSpec {
                cls: "IfcWall".into(),
                pre: "RETAININGWALL".into(),
                name: format!("{}, retaining wall {}", name, k + 1),
                label: "Retaining wall".into(),
                tag: wt.clone(),
                rep: Some(rep),
                at: None,
                extra: vec![],
            });
            ctx.put(site.clone(), el.clone());
            ctx.count(Count::Walls);
            let qs = [
                qty("Length", "len", number(wl.get("length"))),
                qty("Width", "len", number(wl.get("thickness"))),
                qty("Height", "len", number(wl.get("maxH"))),
                qty("GrossSideArea", "area", number(wl.get("faceArea"))),
                qty("GrossVolume", "vol", number(wl.get("volume"))),
            ];
            ctx.qto(&[el.clone()], "Qto_WallBaseQuantities", &qs, &wt);
            let sides: Vec<String> = arr(wl.get("sides")).iter().map(|x| num_to_string(number(Some(x)) + 1.0)).collect();
            let props = [
                pstr("Pad", &name, "label"),
                prop("AverageHeight", model_prop(wl.get("avgH")), "len"),
                prop("TallestHeight", model_prop(wl.get("maxH")), "len"),
                pstr("Sides", &sides.join(", "), "label"),
            ];
            ctx.pset(&[el.clone()], "CadCraft_RetainingWall", &props, &wt);
        }
    }
}

/// The corridor's earthworks: for `cut` then `fill`, an `IfcEarthworksCut` / `IfcEarthworksFill` when there is a mesh
/// or a positive volume; a cut needs the existing ground and, in 4.3, voids it and is never contained.
#[allow(clippy::too_many_arguments)]
fn earthworks(
    ctx: &mut dyn CivilIfcCtx,
    x4: bool,
    eg_el: Option<&Id>,
    owner: &str,
    tag: &str,
    name_of: &dyn Fn(&str) -> String,
    meshes: (Option<&Value>, Option<&Value>),
    volumes: Option<&Value>,
) -> Vec<Id> {
    let mut out: Vec<Id> = Vec::new();
    for kind in ["cut", "fill"] {
        let cut = kind == "cut";
        let mval = if cut { meshes.0 } else { meshes.1 };
        let mesh = mesh_opt(mval);
        let vv = volumes.and_then(|x| x.get(kind));
        if mesh.is_none() && !(number(vv) > 0.0) {
            continue;
        }
        if cut && x4 && eg_el.is_none() {
            continue;
        }
        let rep = mesh.as_ref().map(|m| ctx.body(m, false));
        let el = ctx.element(ElementSpec {
            cls: if cut { "IfcEarthworksCut" } else { "IfcEarthworksFill" }.into(),
            pre: if cut { "CUT" } else { "EMBANKMENT" }.into(),
            name: name_of(if cut { "cut slopes" } else { "fill slopes" }),
            label: if cut { "Earthworks cut" } else { "Earthworks fill" }.into(),
            tag: format!("{}|{}", tag, kind),
            rep,
            at: None,
            extra: vec![],
        });
        ctx.count(Count::Earthworks);
        if let Some(v) = fin(vv) {
            let qs = [qty(if cut { "UndisturbedVolume" } else { "CompactedVolume" }, "vol", v)];
            let qtname = if cut { "Qto_EarthworksCutBaseQuantities" } else { "Qto_EarthworksFillBaseQuantities" };
            ctx.qto(&[el.clone()], qtname, &qs, &format!("{}|{}", tag, kind));
        }
        let slope_area = match &mesh {
            Some(m) => PropVal::Num(ctx.mesh_area(m)),
            None => PropVal::Null,
        };
        let props = [
            pstr("Of", owner, "label"),
            pstr("VolumeMethod", "Grid method between the existing ground and the graded surface inside the daylight line", "text"),
            prop("SlopeArea", slope_area, "real"),
        ];
        ctx.pset(&[el.clone()], "CadCraft_Earthworks", &props, &format!("{}|{}", tag, kind));
        // IFC 4.3: the cut is a subtraction feature, never in the spatial structure: it voids the existing ground
        if cut && x4 {
            if let Some(eg) = eg_el {
                ctx.root(
                    "IfcRelVoidsElement",
                    &format!("{}|voids", tag),
                    &[("RelatingBuildingElement", Attr::Id(eg.clone())), ("RelatedOpeningElement", Attr::Id(el.clone()))],
                );
            }
        }
        out.push(el);
    }
    out
}

/// A railway corridor: `IfcRailway` > TRACK / SUBSTRUCTURE (4.3) or an `IfcGroup` (IFC4/2x3); the rails, sleepers,
/// ballast bed, sub-ballast, earthworks and the alignment.
#[allow(clippy::too_many_arguments)]
fn write_track(
    ctx: &mut dyn CivilIfcCtx,
    sleeper_maps: &mut HashMap<String, Id>,
    eg_el: Option<&Id>,
    c: &Value,
    tag: &str,
    al: Option<&Id>,
) {
    let x4 = ctx.x4();
    let site = ctx.site();
    let site_lp = ctx.site_lp();
    let o3 = ctx.o3();
    let ax2d0 = ctx.ax2d0();
    let c_body = ctx.c_body();
    let um = ctx.um();
    let t = match c.get("track") {
        Some(t) => t,
        None => return,
    };
    let rs = match t.get("rail") {
        Some(r) => r,
        None => return,
    };
    let q = t.get("quantities").filter(|v| truthy(Some(v)));
    let name = string_of(c.get("name"));
    let mut els: Vec<Id> = Vec::new();
    let mut fac: Option<Id> = None;
    let mut group: Option<Id> = None;
    let mut track_el: Option<Id> = None;
    let mut substructure: Option<Id> = None;
    let mut props: Vec<Prop> = ctx.design_props(c.get("design"));
    props.push(pstr("Alignment", &name, "label"));
    props.push(prop("FromStation", model_prop(c.get("from")), "len"));
    props.push(prop("ToStation", model_prop(c.get("to")), "len"));
    props.push(pstr("Gauge", &format!("{} mm", string_of(rs.get("gauge"))), "label"));
    props.push(pstr("RailHeadDistance", &format!("{} mm", string_of(t.get("base"))), "label"));
    let tracks_v = rs.get("tracks");
    props.push(prop("Tracks", if truthy(tracks_v) { model_prop(tracks_v) } else { PropVal::Num(1.0) }, "int"));
    props.push(prop("TrackCentres", if number(tracks_v) > 1.0 { model_prop(rs.get("centres")) } else { PropVal::Null }, "len"));
    props.push(prop("RailSection", model_prop(rs.get("rail")), "label"));
    props.push(prop("CantPivot", model_prop(rs.get("pivot")), "label"));
    props.push(prop("SleeperMaterial", model_prop(rs.get("sleeper").and_then(|x| x.get("material"))), "label"));
    props.push(prop("SleeperSpacing", model_prop(rs.get("sleeper").and_then(|x| x.get("spacing"))), "len"));
    props.push(prop("BallastDepth", model_prop(rs.get("ballast").and_then(|x| x.get("depth"))), "len"));
    props.push(prop("SubBallastDepth", model_prop(rs.get("sub").and_then(|x| x.get("depth"))), "len"));
    props.push(prop("Provisional", model_prop(c.get("standIn")), "bool"));
    if x4 {
        let pl = ctx.place(Some(site_lp.clone()));
        let fid = ctx.root(
            "IfcRailway",
            tag,
            &[
                ("Name", s(&name)),
                ("ObjectPlacement", Attr::Id(pl)),
                ("CompositionType", Attr::Raw(".ELEMENT.".into())),
                ("PredefinedType", Attr::Raw(".NOTDEFINED.".into())),
            ],
        );
        fac = Some(fid.clone());
        ctx.site_kids_push(fid);
        let pl = ctx.place(Some(site_lp.clone()));
        let tid = ctx.root(
            "IfcRailwayPart",
            &format!("{}|TRACK", tag),
            &[
                ("Name", s("Track")),
                ("ObjectPlacement", Attr::Id(pl)),
                ("UsageType", Attr::Raw(".LONGITUDINAL.".into())),
                ("PredefinedType", Attr::Raw(".TRACK.".into())),
            ],
        );
        track_el = Some(tid);
        let pl = ctx.place(Some(site_lp.clone()));
        let sid = ctx.root(
            "IfcRailwayPart",
            &format!("{}|SUBSTRUCTURE", tag),
            &[
                ("Name", s("Substructure")),
                ("ObjectPlacement", Attr::Id(pl)),
                ("UsageType", Attr::Raw(".LONGITUDINAL.".into())),
                ("PredefinedType", Attr::Raw(".SUBSTRUCTURE.".into())),
            ],
        );
        substructure = Some(sid.clone());
        ctx.root(
            "IfcRelAggregates",
            &format!("{}|parts", tag),
            &[
                ("RelatingObject", Attr::Id(fac.clone().unwrap_or_default())),
                ("RelatedObjects", l(&[track_el.clone().unwrap_or_default(), sid])),
            ],
        );
        ctx.pset(
            &[track_el.clone().unwrap_or_default()],
            "Pset_RailwayTrackStructurePart",
            &[pbool("HasBallastTrack", true, "bool")],
            &format!("{}|TRACK", tag),
        );
        ctx.pset(&[fac.clone().unwrap_or_default()], "CadCraft_Track", &props, tag);
        ctx.count(Count::RoadParts);
        ctx.count(Count::RoadParts);
    } else {
        let gid = ctx.root("IfcGroup", tag, &[("Name", s(&name)), ("ObjectType", s("Railway"))]);
        group = Some(gid.clone());
        ctx.pset(&[gid], "CadCraft_Track", &props, tag);
    }
    let mut in_track: Vec<Id> = Vec::new();
    let mut in_sub: Vec<Id> = Vec::new();
    for r in arr(t.get("rails")) {
        let rtrack = number(r.get("track"));
        let rside = string_of(r.get("side"));
        let rtag = format!("{}|rail|{}{}", tag, string_of(r.get("track")), rside);
        let mesh = mesh_of(r.get("mesh"));
        let rep = ctx.body(&mesh, false);
        let el = ctx.element(ElementSpec {
            cls: "IfcRail".into(),
            pre: "RAIL".into(),
            name: format!("Rail, track {}, {}", num_to_string(rtrack + 1.0), side_name(&rside).unwrap_or("undefined")),
            label: "Rail".into(),
            tag: rtag.clone(),
            rep: Some(rep),
            at: None,
            extra: vec![],
        });
        in_track.push(el.clone());
        els.push(el.clone());
        let len = number(r.get("length"));
        let weight = len * um * number(r.get("kg"));
        let qs = [qty("Length", "len", len), qty("Weight", "kg", weight)];
        ctx.qto(&[el.clone()], "Qto_RailBaseQuantities", &qs, &rtag);
        let props = [
            prop("Section", model_prop(r.get("profile")), "label"),
            prop("MassPerMetre", model_prop(r.get("kg")), "real"),
            pnum("Track", rtrack + 1.0, "int"),
            prop("Side", side_prop(&rside), "label"),
        ];
        ctx.pset(&[el.clone()], "CadCraft_Rail", &props, &rtag);
    }
    for sp in arr(t.get("sleepers")) {
        let at = arr(sp.get("at"));
        if at.is_empty() {
            continue;
        }
        let stag = format!("{}|sleepers|{}", tag, string_of(sp.get("track")));
        let key = format!("{},{},{}", string_of(sp.get("length")), string_of(sp.get("width")), string_of(sp.get("depth")));
        if !sleeper_maps.contains_key(&key) {
            let rect = ctx.w_ent(
                "IfcRectangleProfileDef",
                &[
                    ("ProfileType", Attr::Raw(".AREA.".into())),
                    ("Position", Attr::Id(ax2d0.clone())),
                    ("XDim", Attr::Raw(real(number(sp.get("length")), 6))),
                    ("YDim", Attr::Raw(real(number(sp.get("width")), 6))),
                ],
            );
            let loc = ctx.w_pt(&[0.0, 0.0, -number(sp.get("depth"))]);
            let pos = ctx.w_ent("IfcAxis2Placement3D", &[("Location", Attr::Id(loc))]);
            let dir = ctx.w_dir(&[0.0, 0.0, 1.0]);
            let solid = ctx.w_ent(
                "IfcExtrudedAreaSolid",
                &[
                    ("SweptArea", Attr::Id(rect)),
                    ("Position", Attr::Id(pos)),
                    ("ExtrudedDirection", Attr::Id(dir)),
                    ("Depth", Attr::Raw(real(number(sp.get("depth")), 6))),
                ],
            );
            let origin = ctx.w_ent("IfcAxis2Placement3D", &[("Location", Attr::Id(o3.clone()))]);
            let shape_rep = ctx.w_ent(
                "IfcShapeRepresentation",
                &[
                    ("ContextOfItems", Attr::Id(c_body.clone())),
                    ("RepresentationIdentifier", s("Body")),
                    ("RepresentationType", s("SweptSolid")),
                    ("Items", l(&[solid])),
                ],
            );
            let rmap =
                ctx.w_ent("IfcRepresentationMap", &[("MappingOrigin", Attr::Id(origin)), ("MappedRepresentation", Attr::Id(shape_rep))]);
            sleeper_maps.insert(key.clone(), rmap);
        }
        let source = sleeper_maps.get(&key).cloned().unwrap_or_default();
        let mut items: Vec<Id> = Vec::new();
        for q in at {
            let ac = q.get("across");
            let ax = number(ac.and_then(|v| v.get("x")));
            let ay = number(ac.and_then(|v| v.get("y")));
            let sl = number(q.get("slope"));
            let a1 = [ax, ay, sl];
            let n1 = hypot3(a1[0], a1[1], a1[2]);
            let a1 = [a1[0] / n1, a1[1] / n1, a1[2] / n1];
            let a2 = [-ay, ax, 0.0];
            let a3 = [a1[1] * a2[2] - a1[2] * a2[1], a1[2] * a2[0] - a1[0] * a2[2], a1[0] * a2[1] - a1[1] * a2[0]];
            let axis1 = ctx.w_dir(&a1);
            let axis2 = ctx.w_dir(&a2);
            let origin = ctx.w_pt(&[ctx.lx(number(q.get("x"))), ctx.ly(number(q.get("y"))), ctx.lz(number(q.get("z")))]);
            let scale = Attr::Raw("1.".into());
            let axis3 = ctx.w_dir(&a3);
            let target = ctx.w_ent(
                "IfcCartesianTransformationOperator3D",
                &[
                    ("Axis1", Attr::Id(axis1)),
                    ("Axis2", Attr::Id(axis2)),
                    ("LocalOrigin", Attr::Id(origin)),
                    ("Scale", scale),
                    ("Axis3", Attr::Id(axis3)),
                ],
            );
            let item = ctx.w_ent("IfcMappedItem", &[("MappingSource", Attr::Id(source.clone())), ("MappingTarget", Attr::Id(target))]);
            items.push(item);
        }
        let rep = ctx.shape(&[ShapeRep { context: c_body.clone(), ident: "Body".into(), ty: "MappedRepresentation".into(), items }]);
        let el = ctx.element(ElementSpec {
            cls: "IfcTrackElement".into(),
            pre: "SLEEPER".into(),
            name: format!("Sleepers, track {}", num_to_string(number(sp.get("track")) + 1.0)),
            label: "Sleepers".into(),
            tag: stag.clone(),
            rep: Some(rep),
            at: None,
            extra: vec![],
        });
        in_track.push(el.clone());
        els.push(el.clone());
        let qs = [
            qty("Length", "len", number(sp.get("length"))),
            qty("Width", "len", number(sp.get("width"))),
            qty("Height", "len", number(sp.get("depth"))),
        ];
        ctx.qto(&[el.clone()], "Qto_SleeperBaseQuantities", &qs, &stag);
        let props = [
            pnum("Count", at.len() as f64, "int"),
            prop("Spacing", model_prop(sp.get("spacing")), "len"),
            prop("Material", model_prop(sp.get("material")), "label"),
        ];
        ctx.pset(&[el.clone()], "CadCraft_Sleepers", &props, &stag);
    }
    if let Some(b) = t.get("ballast").filter(|v| truthy(Some(v))) {
        let btag = format!("{}|ballast", tag);
        let mesh = mesh_of(Some(b));
        let rep = ctx.body(&mesh, false);
        let el = ctx.element(ElementSpec {
            cls: "IfcCourse".into(),
            pre: "BALLASTBED".into(),
            name: "Ballast bed".into(),
            label: "Ballast bed".into(),
            tag: btag.clone(),
            rep: Some(rep),
            at: None,
            extra: vec![],
        });
        in_track.push(el.clone());
        els.push(el.clone());
        ctx.count(Count::Courses);
        let qs = [
            qty("Length", "len", number(q.and_then(|x| x.get("length")))),
            qty("Volume", "vol", number(q.and_then(|x| x.get("ballast")))),
            qty("GrossVolume", "vol", number(q.and_then(|x| x.get("ballastGross")))),
            qty("Thickness", "len", number(rs.get("ballast").and_then(|x| x.get("depth")))),
        ];
        ctx.qto(&[el.clone()], "Qto_CourseBaseQuantities", &qs, &btag);
    }
    if let Some(sub) = t.get("sub").filter(|v| truthy(Some(v))) {
        let stag = format!("{}|subballast", tag);
        let mesh = mesh_of(Some(sub));
        let rep = ctx.body(&mesh, false);
        let el = ctx.element(ElementSpec {
            cls: "IfcCourse".into(),
            pre: "USERDEFINED".into(),
            name: "Sub-ballast".into(),
            label: "Sub-ballast".into(),
            tag: stag.clone(),
            rep: Some(rep),
            at: None,
            extra: vec![],
        });
        in_sub.push(el.clone());
        els.push(el.clone());
        ctx.count(Count::Courses);
        let qs = [
            qty("Length", "len", number(q.and_then(|x| x.get("length")))),
            qty("Volume", "vol", number(q.and_then(|x| x.get("sub")))),
            qty("Thickness", "len", number(rs.get("sub").and_then(|x| x.get("depth")))),
        ];
        ctx.qto(&[el.clone()], "Qto_CourseBaseQuantities", &qs, &stag);
    }
    let ew = earthworks(ctx, x4, eg_el, &name, tag, &|what| format!("{}, {}", name, what), (c.get("cut"), c.get("fill")), c.get("volumes"));
    for el in ew {
        els.push(el.clone());
        if !ctx.is_cut(&el) {
            in_sub.push(el);
        }
    }
    if x4 {
        if let Some(tr) = track_el {
            ctx.contain_set(tr, in_track);
        }
        if let Some(st) = substructure {
            ctx.contain_set(st, in_sub);
        }
    } else {
        for el in in_track.iter().chain(in_sub.iter()) {
            ctx.put(site.clone(), el.clone());
        }
    }
    if x4 {
        if let Some(al_id) = al {
            let fid = fac.clone().unwrap_or_default();
            ctx.root(
                "IfcRelReferencedInSpatialStructure",
                &format!("{}|ref-al", tag),
                &[("RelatedElements", l(&[al_id.clone()])), ("RelatingStructure", Attr::Id(fid.clone()))],
            );
            let mut prods = vec![fid];
            prods.extend(els.clone());
            ctx.root(
                "IfcRelPositions",
                &format!("{}|positions", tag),
                &[("RelatingPositioningElement", Attr::Id(al_id.clone())), ("RelatedProducts", l(&prods))],
            );
        }
    }
    if let Some(g) = group.as_ref() {
        if !els.is_empty() {
            ctx.root(
                "IfcRelAssignsToGroup",
                &format!("{}|group", tag),
                &[("RelatedObjects", l(&els)), ("RelatingGroup", Attr::Id(g.clone()))],
            );
        }
    }
    ctx.count(Count::Railways);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::js::to_fixed;

    #[test]
    fn step_string_tokens() {
        assert_eq!(step_string("Main St"), "'Main St'");
        assert_eq!(step_string("O'Brien\\x"), "'O''Brien\\\\x'");
        assert_eq!(step_string("a\u{0001}b"), "'a\\X2\\0001\\X0\\b'");
        assert_eq!(step_string("\u{1F600}"), "'\\X2\\D83DDE00\\X0\\'");
    }

    #[test]
    fn real_tokens() {
        assert_eq!(real(1.0, 6), "1.");
        assert_eq!(real(1.5, 6), "1.5");
        assert_eq!(real(-2.25, 6), "-2.25");
        assert_eq!(real(f64::NAN, 6), "0.");
        assert_eq!(real(1e-9, 6), "0.");
        assert_eq!(real(-1e-9, 6), "0.");
        assert_eq!(real(2.5, 0), "3.");
        assert_eq!(real(0.1234567, 6), "0.123457");
        assert_eq!(to_fixed(2.0, 6), "2.000000");
    }

    #[test]
    fn enum_and_lists() {
        assert_eq!(enum_tok("Carriageway"), ".CARRIAGEWAY.");
        assert_eq!(enum_tok("a-b c"), ".ABC.");
        assert_eq!(step_list(&["#1".into(), "#2".into()]), "(#1,#2)");
        assert_eq!(step_list(&[]), "()");
    }

    #[test]
    fn js_max_nan() {
        assert_eq!(js_max(0.5, 1e-6), 0.5);
        assert_eq!(js_max(1e-9, 1e-6), 1e-6);
        assert!(js_max(f64::NAN, 1e-6).is_nan());
    }
}
