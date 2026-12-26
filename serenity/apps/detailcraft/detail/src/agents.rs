//! agents.js — DetailCraft's live tools for AI assistants and scripts (0.4 part 2 X.12; docs/AGENTS-SPEC.md §5.2, §6.3):
//! the tool definitions (names, groups, titles, descriptions, input schemas: the same an assistant set up for 0.5 sees)
//! and their `run` over the open window ([`AgentApp`]). The dispatcher (permissions, schema checks) is the host's: `run`
//! gets arguments that already passed the schema. Units: millimetres; points [x, y, z], z up.

use crate::build::{Built, build};
use crate::clash::clash_check;
use crate::connections::{find_joints, free_brace_ends, free_mitres, free_splices};
use crate::js::{Res, arr, jnum, num, round, s, string_of, truthy, upper};
use crate::marks::{Marks, mark_footings, mark_parts};
use crate::model::Model;
use crate::state;
use serde_json::{Map, Value, json};

pub const LIMIT: usize = 1000;

/// A tool definition (the fields `detailTools()` gives each definition, in its key order).
pub struct ToolDef {
    pub name: &'static str,
    pub group: &'static str,
    /// `untrusted: true` in the reference: the result is model text shown to the assistant, not to the person.
    pub untrusted: bool,
    /// `dryRun: true` in the reference: the tool changes no model.
    pub dry_run: bool,
    /// `rollbackPreview: true` in the reference: the host keeps a preview of the edit for rollback.
    pub rollback_preview: bool,
    pub title: &'static str,
    pub description: &'static str,
    pub input_schema: Option<Value>,
    pub output_schema: Option<Value>,
}
impl ToolDef {
    pub fn j(&self) -> Value {
        let mut o = Map::new();
        o.insert("name".into(), Value::from(self.name));
        o.insert("group".into(), Value::from(self.group));
        if self.untrusted {
            o.insert("untrusted".into(), Value::Bool(true));
        }
        if self.dry_run {
            o.insert("dryRun".into(), Value::Bool(true));
        }
        if self.rollback_preview {
            o.insert("rollbackPreview".into(), Value::Bool(true));
        }
        o.insert("title".into(), Value::from(self.title));
        o.insert("description".into(), Value::from(self.description));
        if let Some(sc) = &self.input_schema {
            o.insert("inputSchema".into(), sc.clone());
        }
        if let Some(sc) = &self.output_schema {
            o.insert("outputSchema".into(), sc.clone());
        }
        Value::Object(o)
    }
}

/// The window the tools act on: the open model, the selection, and what Save / an export did (the host's part).
pub struct AgentApp {
    pub model: Model,
    pub selected: Vec<Value>,
    pub saves: usize,
    pub exported: Vec<String>,
    cache: Option<(u64, Built, Marks, Vec<(String, String)>)>,
}
impl AgentApp {
    pub fn new(model: Model) -> AgentApp {
        AgentApp { model, selected: vec![], saves: 0, exported: vec![], cache: None }
    }
    /// The build and marks of the current model (made again after any change, as the page's cache does).
    fn ensure(&mut self) -> Res<()> {
        if self.cache.as_ref().is_none_or(|c| c.0 != self.model.version) {
            let b = build(&self.model.state)?;
            let k = mark_parts(&b, 1.0, false);
            let fm = mark_footings(self.model.state.list("footings"), false);
            self.cache = Some((self.model.version, b, k, fm));
        }
        Ok(())
    }
    fn cached(&self) -> Res<&(u64, Built, Marks, Vec<(String, String)>)> {
        self.cache.as_ref().ok_or_else(|| "no build".to_string())
    }
}

fn r1(v: f64) -> Value {
    if v.is_finite() { jnum(round(v * 10.0) / 10.0) } else { Value::Null }
}
/// `Math.round(v * scale) / scale` as JSON (null when not finite).
fn round_j(v: f64, scale: f64) -> Value {
    if v.is_finite() { jnum(round(v * scale) / scale) } else { Value::Null }
}
/// A footing's mark from `markFootings`, or null (an empty mark counts as none, as `|| null` does).
fn footing_mark(fm: &[(String, String)], id: &str) -> Value {
    fm.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone()).filter(|x| !x.is_empty()).map_or(Value::Null, Value::from)
}
fn obj(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}
fn pt() -> Value {
    json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 })
}
fn ref_schema() -> Value {
    obj(
        json!({ "kind": { "type": "string", "enum": ["member", "conn", "footing", "stair"] }, "id": { "type": "string" } }),
        &["kind", "id"],
    )
}
/// `COUNT(list, key)` for string keys.
fn count(keys: impl IntoIterator<Item = String>) -> Vec<Value> {
    let mut m: Vec<(String, usize)> = Vec::new();
    for k in keys {
        match m.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 = x.1.saturating_add(1),
            None => m.push((k, 1)),
        }
    }
    m.into_iter().map(|(k, n)| json!({ "name": k, "count": n })).collect()
}

/// `modelSummary(model, built, marks)`.
pub fn model_summary(model: &Model, built: &Built, marks: &Marks) -> Value {
    let st = &model.state;
    let len = |k: &str| if crate::store::LISTS.contains(&k) { st.list(k).len() } else { arr(st.get(k)).len() };
    json!({
        "name": st.get("name"), "unsaved": model.dirty(), "members": len("members"), "connections": len("connections"), "footings": len("footings"),
        "stairs": len("stairs"), "looseBolts": len("bolts"), "parts": built.parts.len(), "partMarks": marks.parts.len(), "assemblies": marks.assemblies.len(),
        "bolts": built.bolts.len(), "steelKg": r1(built.parts.iter().fold(0.0, |t, p| t + p.weight)), "problems": built.problems.len(),
    })
}

/// `describeModel(model)`.
pub fn describe_model(model: &Model) -> Value {
    let st = &model.state;
    let mut by_type: Vec<(String, Vec<&crate::jv::JVal>)> = Vec::new();
    for m in st.list("members") {
        let ty = string_of(m.get("type"));
        match by_type.iter_mut().find(|x| x.0 == ty) {
            Some(x) => x.1.push(m),
            None => by_type.push((ty, vec![m])),
        }
    }
    let grids = st.get("grids");
    json!({
        "name": st.get("name"), "units": "mm",
        "grids": {
            "numbered": arr(grids.and_then(|g| g.get("x"))).iter().map(|g| json!({ "label": g.get("label"), "x": g.get("at") })).collect::<Vec<_>>(),
            "lettered": arr(grids.and_then(|g| g.get("y"))).iter().map(|g| json!({ "label": g.get("label"), "y": g.get("at") })).collect::<Vec<_>>(),
        },
        "levels": arr(st.get("levels")).iter().map(|l| json!({ "name": l.get("name"), "z": l.get("z") })).collect::<Vec<_>>(),
        "phases": arr(st.get("phases")).iter().map(|p| json!({ "n": p.get("n"), "name": p.get("name") })).collect::<Vec<_>>(),
        "members": by_type.iter().map(|(ty, list)| json!({ "type": ty, "count": list.len(), "profiles": count(list.iter().map(|m| string_of(m.get("profile")))) })).collect::<Vec<_>>(),
        "connections": count(st.list("connections").iter().map(|c| string_of(c.get("type")))).into_iter().map(|x| json!({ "type": x.get("name"), "count": x.get("count") })).collect::<Vec<_>>(),
        "footings": st.list("footings").len(),
        "stairs": arr(st.get("stairs")).iter().map(|x| json!({ "id": x.get("id"), "foot": [x.get("x"), x.get("y"), x.get("z")], "rise": x.get("rise"), "width": x.get("width"), "direction": x.get("dir") })).collect::<Vec<_>>(),
    })
}

/// `partsRows(built, marks, a)`.
pub fn parts_rows(built: &Built, marks: &Marks, a: &Value) -> Value {
    let g = |k: &str| a.get(k).filter(|v| truthy(Some(v)));
    let rows: Vec<&crate::marks::PartRow> = marks
        .parts
        .iter()
        .filter(|p| {
            g("type").is_none_or(|t| t.as_str() == Some(p.kind.as_str()))
                && g("profile").is_none_or(|v| upper(&p.profile) == upper(&string_of(Some(v))))
                && g("mark").is_none_or(|v| p.mark.to_lowercase() == string_of(Some(v)).to_lowercase())
                && g("phase").is_none_or(|v| {
                    let ph = p.ids.first().and_then(|id| built.get(id)).map_or(1.0, |x| crate::js::or(x.phase, 1.0));
                    v.as_f64() == Some(ph)
                })
        })
        .collect();
    let offset = g("offset").map_or(0.0, |v| num(Some(v)));
    let limit = g("limit").map_or(100.0, |v| num(Some(v)));
    let start = cc_civil::js::usize_of(offset.floor()).unwrap_or(0);
    let take = cc_civil::js::usize_of(limit.floor()).unwrap_or(0);
    let parts: Vec<Value> = rows
        .iter()
        .skip(start)
        .take(take)
        .map(|p| {
            let part = p.ids.first().and_then(|id| built.get(id));
            let w = part.map_or(f64::NAN, |x| x.weight);
            let mut asm: Vec<String> = Vec::new();
            for id in &p.ids {
                if let Some(m) = marks.asm_of(id).and_then(|a| marks.asm_mark(a))
                    && !m.is_empty() && !asm.iter().any(|x| x == m) {
                        asm.push(m.to_string());
                    }
            }
            json!({
                "mark": p.mark, "type": p.kind, "profile": p.profile, "material": p.material, "length": r1(p.length), "count": p.count,
                "weightEachKg": r1(w), "weightKg": r1(crate::js::or(part.map_or(0.0, |x| x.weight), 0.0) * p.count as f64),
                "phase": part.map_or(1.0, |x| crate::js::or(x.phase, 1.0)), "assemblies": asm, "ids": p.ids.iter().take(50).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({ "total": rows.len(), "offset": jnum(offset), "parts": parts })
}

/// `detailTools(app)`: the definitions, in order.
pub fn tool_defs() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: "app_info",
            group: "read",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "About this window",
            description: "DetailCraft's window: the model open (name, unsaved changes), how many members, connections, footings, stairs, parts, marks and bolts it has, its steel weight, how many problems, and what the person is in the middle of.",
            input_schema: None,
            output_schema: None,
        },
        ToolDef {
            name: "model_describe",
            group: "read",
            untrusted: true,
            dry_run: false,
            rollback_preview: false,
            title: "Describe the model",
            description: "The open DetailCraft model in millimetres: grids (numbered lines at x, lettered at y), levels (z), phases, members by type and profile, connections by type, footings and stairs.",
            input_schema: None,
            output_schema: None,
        },
        ToolDef {
            name: "parts_list",
            group: "read",
            untrusted: true,
            dry_run: false,
            rollback_preview: false,
            title: "List part marks",
            description: "The bill of materials by part mark: type, profile, material, cut length (mm), count, weight each and in all (kg, gross), phase, assembly marks and the part ids. Filters: type, profile, mark, phase.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"type": json!({"description": "Only parts of this type.", "type": "string", "enum": json!(["beam", "column", "brace", "plate", "stringer"])}), "profile": json!({"description": "Only parts with this profile.", "type": "string", "maxLength": 255}), "mark": json!({"description": "Only the part with this mark.", "type": "string", "maxLength": 255}), "phase": json!({"description": "Only parts of this phase number.", "type": "integer", "minimum": 1}), "offset": json!({"description": "How many results to skip, for paging (default 0).", "type": "integer", "minimum": 0}), "limit": json!({"description": "Most results to return in one call (use offset for the next page).", "type": "integer", "minimum": 1, "maximum": 1000})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "problems_list",
            group: "read",
            untrusted: true,
            dry_run: false,
            rollback_preview: false,
            title: "List problems",
            description: "What the Problems tab lists: connections that cannot be built or need a look, holes off their parts, footings without room for their bars, stair checks. Each with the member, connection, footing or stair it is about.",
            input_schema: None,
            output_schema: None,
        },
        ToolDef {
            name: "clash_check",
            group: "read",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Check clashes",
            description: "The clash check: steel parts and footings that reach into each other by more than the tolerance (mm), leaving out what a connection means to meet. Optionally only some phases.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"tolerance": json!({"description": "Overlap smaller than this (millimeters) is not a clash.", "type": "number", "minimum": 0, "maximum": 50}), "phases": json!({"description": "Only check parts of these phase numbers.", "type": "array", "items": json!({"type": "integer", "minimum": 1}), "maxItems": 999})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "footing_congestion",
            group: "read",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Rebar congestion",
            description: "How tight the rebar leaves each footing: the narrowest opening for concrete to get down through the mat and the starters, against the clear spacing the bars ask for (ACI 318-19 25.2.1). Optionally with the largest aggregate and the vibrator head. Returns one row per footing; a ratio over 1 is tighter than asked.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"aggregate": json!({"description": "Largest aggregate in millimetres (0 = not known).", "type": "number", "minimum": 0, "maximum": 100}), "vibrator": json!({"description": "Vibrator head diameter in millimetres (0 = not known).", "type": "number", "minimum": 0, "maximum": 200})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "footing_check",
            group: "read",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Check a footing",
            description: "Foundation checks for the footings that have column loads (typed or taken from the Analysis tab): bearing, sliding and overturning from service loads; flexure, one-way shear, punching, development and minimum steel from factored loads (ACI 318-19). Returns each check with its clause, demand, capacity and status. A check for an engineer to review, not a sign-off.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"footing": json!({"description": "Only this footing id (from model_describe).", "type": "string", "maxLength": 40})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "pile_group_check",
            group: "read",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Check a pile group",
            description: "Pile reactions of a rigid cap by the elastic method, R = P/n plus the moment shares, for piles at the given points (mm), and whether the biggest compression and any tension stay within the capacities you give. Returns each pile's reaction in kN (positive is compression).",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"piles": json!({"description": "Pile positions in the cap's plan, millimetres.", "type": "array", "minItems": 1, "maxItems": 500, "items": json!({"type": "object", "properties": json!({"x": json!({"description": "x in millimetres.", "type": "number", "minimum": -1000000, "maximum": 1000000}), "y": json!({"description": "y in millimetres.", "type": "number", "minimum": -1000000, "maximum": 1000000})}), "required": json!(["x", "y"]), "additionalProperties": false})}), "P": json!({"description": "Vertical load on the cap in kN, down.", "type": "number", "minimum": -10000000, "maximum": 10000000}), "Mx": json!({"description": "Moment about x in kN·m.", "type": "number", "minimum": -100000000, "maximum": 100000000}), "My": json!({"description": "Moment about y in kN·m.", "type": "number", "minimum": -100000000, "maximum": 100000000}), "compression": json!({"description": "What one pile may carry in compression, kN (the pile design's, not this tool's).", "type": "number", "minimum": 0, "maximum": 10000000}), "tension": json!({"description": "What one pile may carry in tension, kN (0 = none).", "type": "number", "minimum": 0, "maximum": 10000000})}), "required": json!(["piles", "P"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "retaining_wall_check",
            group: "read",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Check a retaining wall",
            description: "Overturning, sliding and base pressure of a cantilever retaining wall on level backfill with Rankine active pressure, per meter of wall. Passive pressure in front is left out. Returns the factors of safety and the base pressure; the soil values are yours.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"H": json!({"description": "Retained height of soil above the base, millimeters.", "type": "number", "minimum": 500, "maximum": 20000}), "baseThickness": json!({"description": "Base slab thickness, millimetres.", "type": "number", "minimum": 150, "maximum": 3000}), "stem": json!({"description": "Stem thickness, millimetres.", "type": "number", "minimum": 150, "maximum": 3000}), "toe": json!({"description": "Toe length in front of the stem, millimetres.", "type": "number", "minimum": 0, "maximum": 10000}), "heel": json!({"description": "Heel length behind the stem, millimeters.", "type": "number", "minimum": 0, "maximum": 20000}), "gamma": json!({"description": "Soil unit weight, kN per cubic meter.", "type": "number", "minimum": 5, "maximum": 30}), "phi": json!({"description": "Soil friction angle, degrees.", "type": "number", "minimum": 0, "maximum": 50}), "surcharge": json!({"description": "Surcharge on the backfill, kPa.", "type": "number", "minimum": 0, "maximum": 500}), "qa": json!({"description": "Allowable bearing pressure, kPa (0 = not entered).", "type": "number", "minimum": 0, "maximum": 100000}), "mu": json!({"description": "Base friction coefficient (0 = not entered).", "type": "number", "minimum": 0, "maximum": 2})}), "required": json!(["H", "baseThickness", "stem", "toe", "heel"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "framing_panels",
            group: "read",
            untrusted: true,
            dry_run: false,
            rollback_preview: false,
            title: "List framing panels",
            description: "The timber and light-gauge steel framing panels in the model (Framing tab): each panel's spec, its piece count and its cut list by mark (size, length in millimeters, count), and the issues that stop it being framed. Returns none until panels are added with framing_panel_add.",
            input_schema: None,
            output_schema: None,
        },
        ToolDef {
            name: "framing_panel_add",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Add a framing panel",
            description: "Adds a wall, floor or roof framing panel in timber or light-gauge steel (millimeters) with the Framing tab's defaults for what you leave out. Walls take openings (x from the left, width, rough-opening top and bottom measured from the subfloor). Returns the panel as kept, its piece count and any issue. The sizes are yours: nothing here checks them against a code.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"kind": json!({"description": "wall, floor or roof.", "type": "string", "enum": json!(["wall", "floor", "roof"])}), "name": json!({"description": "A name for the panel.", "type": "string", "maxLength": 60}), "material": json!({"description": "timber or lgs (light-gauge steel).", "type": "string", "enum": json!(["timber", "lgs"])}), "size": json!({"description": "Member size such as 2x4 or C92-1.2.", "type": "string", "maxLength": 20}), "length": json!({"description": "Wall or roof length in millimetres.", "type": "number", "minimum": 300, "maximum": 30000}), "height": json!({"description": "Wall height in millimetres.", "type": "number", "minimum": 600, "maximum": 8000}), "width": json!({"description": "Floor width in millimetres.", "type": "number", "minimum": 300, "maximum": 30000}), "span": json!({"description": "Floor span in millimetres.", "type": "number", "minimum": 600, "maximum": 12000}), "run": json!({"description": "Roof run (half the span) in millimetres.", "type": "number", "minimum": 600, "maximum": 12000}), "rise": json!({"description": "Roof rise in millimetres.", "type": "number", "minimum": 100, "maximum": 12000}), "spacing": json!({"description": "Stud, joist or rafter spacing in millimetres.", "type": "number", "minimum": 200, "maximum": 1200}), "openings": json!({"description": "Wall openings.", "type": "array", "maxItems": 40, "items": json!({"type": "object", "properties": json!({"x": json!({"description": "Left edge from the wall's left end, millimeters.", "type": "number", "minimum": 0, "maximum": 30000}), "width": json!({"description": "Opening width in millimetres.", "type": "number", "minimum": 200, "maximum": 10000}), "height": json!({"description": "Rough-opening top from the subfloor, millimeters.", "type": "number", "minimum": 200, "maximum": 6000}), "sill": json!({"description": "Rough-opening bottom from the subfloor, millimeters (0 for a door).", "type": "number", "minimum": 0, "maximum": 6000})}), "required": json!(["x", "width", "height"]), "additionalProperties": false})})}), "required": json!(["kind"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "constructability_check",
            group: "read",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Check constructability",
            description: "The constructability rules of the Problems panel: bolts a socket wrench cannot reach, bolts too close for the socket, fillet welds outside the AISC 360-16 size limits, all-round fillet welds a torch cannot reach, and hollow sections that collect water or need a vent. Returns each problem with the connection or member it is about. The socket size is a typical impact socket and can be changed.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"socketLength": json!({"description": "Room a socket and wrench need along the bolt, millimeters (default 60).", "type": "number", "minimum": 10, "maximum": 500}), "socketWall": json!({"description": "Socket wall around the nut's corners, millimeters (default 4).", "type": "number", "minimum": 0, "maximum": 20}), "rules": json!({"description": "Only these rules: access, bolts, weld, weldaccess, water.", "type": "array", "maxItems": 5, "items": json!({"description": "A rule name.", "type": "string", "enum": json!(["access", "bolts", "weld", "weldaccess", "water"])})}), "torchRadius": json!({"description": "Radius of the welding torch's nozzle path for the weld access rule, millimeters (default 10).", "type": "number", "minimum": 2, "maximum": 50}), "torchReach": json!({"description": "How far past the nozzle's start the path runs, millimeters (default 30).", "type": "number", "minimum": 2, "maximum": 200})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "frame_break",
            group: "read",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "What breaks first",
            description: "Finds what gives way first in the analyzed frame: the strength combination that governs, the weakest member, how far the loads can grow before the first member reaches its limit, and the weakest end plate or shear tab where its bolts' shear strength is known (AISC 360-16 J3.6). Needs a design code and strength combinations in the Analysis tab; runs the analysis if needed. Findings come worst first. Changes nothing.",
            input_schema: Some(json!({"type": "object", "properties": json!({}), "required": json!([]), "additionalProperties": false})),
            output_schema: None,
        },
        ToolDef {
            name: "selection_get",
            group: "read",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "What is selected",
            description: "What the person has selected in DetailCraft, each described (member: type, profile, mark, ends; connection: type and members; footing; stair).",
            input_schema: None,
            output_schema: None,
        },
        ToolDef {
            name: "selection_set",
            group: "edit",
            untrusted: false,
            dry_run: true,
            rollback_preview: false,
            title: "Select",
            description: "Select members, connections, footings or stairs to show them to the person: by refs ({kind, id}) or by part marks (every member with that mark). Changes nothing in the model.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"refs": json!({"description": "Things to select as {kind, id} (member, conn, footing, stair).", "type": "array", "items": json!({"type": "object", "properties": json!({"kind": json!({"type": "string", "enum": json!(["member", "conn", "footing", "stair"])}), "id": json!({"type": "string", "maxLength": 255})}), "required": json!(["kind", "id"]), "additionalProperties": false}), "maxItems": 100000}), "marks": json!({"description": "Part marks: every member with that mark is selected.", "type": "array", "items": json!({"type": "string", "maxLength": 255}), "maxItems": 1000}), "mode": json!({"description": "replace (default) selects only these; add keeps the current selection too; remove deselects these.", "type": "string", "enum": json!(["replace", "add", "remove"])})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "member_add",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: true,
            title: "Add a member",
            description: "Add a beam, column, brace or plate between two points (mm). Profile by name (catalog, e.g. W16x26, IPE300, HSS4x4x1/4, or PL20x200 for a plate); position top|middle|bottom puts the reference line on the top of steel, the middle or the bottom; rotation in degrees about its axis. One undo step.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"type": json!({"description": "beam, column, brace or plate.", "type": "string", "enum": json!(["beam", "column", "brace", "plate"])}), "start": json!({"type": "array", "items": json!({"type": "number"}), "minItems": 3, "maxItems": 3, "description": "Start point [x, y, z] in millimetres."}), "end": json!({"type": "array", "items": json!({"type": "number"}), "minItems": 3, "maxItems": 3, "description": "End point [x, y, z] in millimetres."}), "profile": json!({"description": "Profile by name from the catalog (W16x26, IPE300, HSS4x4x1/4, PL20x200 for a plate).", "type": "string", "maxLength": 255}), "material": json!({"description": "Material name (default: the model's).", "type": "string", "maxLength": 255}), "position": json!({"description": "Where the line sits on the profile: top, middle or bottom.", "type": "string", "enum": json!(["top", "middle", "bottom"])}), "rotation": json!({"description": "Rotation about its own axis in degrees.", "type": "number"}), "name": json!({"description": "Name for the member.", "type": "string", "maxLength": 40}), "phase": json!({"description": "Phase number for erection (from 1).", "type": "integer", "minimum": 1})}), "required": json!(["type", "start", "end"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "connection_add",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: true,
            title: "Add connections",
            description: "Connect where the given members meet, as the Connect buttons do: endplate or sheartab (at every free end of the beams that meets a column), baseplate (under each column), splice (where the pieces meet another of their profile end to end), gusset (at every brace end on a column or beam), miter (where two of the I-shaped members meet end to end at an angle). Default parameters; one undo step. Returns the new connection ids and any problems they report.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"type": json!({"description": "endplate, sheartab, baseplate, splice, gusset or mitre.", "type": "string", "enum": json!(["endplate", "sheartab", "baseplate", "splice", "gusset", "mitre"])}), "members": json!({"description": "Member ids (or marks) to connect where they meet.", "type": "array", "items": json!({"type": "string", "maxLength": 255}), "minItems": 1, "maxItems": 1000})}), "required": json!(["type", "members"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "erection_describe",
            group: "read",
            untrusted: true,
            dry_run: false,
            rollback_preview: false,
            title: "Describe the erection plan",
            description: "The erection plan for the cranes the person entered (Erection tab): each lift in order with part mark, weight (kg, gross), radius (m), share of the crane chart, status and minute, and the total time. Returns no lifts until a crane with a load chart is entered; erection_crane_set adds one.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"limit": json!({"description": "Most lifts to return in one call.", "type": "integer", "minimum": 1, "maximum": 1000})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: Some(
                json!({"type": "object", "properties": json!({"cranes": json!({"type": "array"}), "summary": json!({"type": "object"}), "notALiftPlan": json!({"type": "boolean"}), "lifts": json!({"type": "array"})})}),
            ),
        },
        ToolDef {
            name: "erection_crane_set",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Set a crane and its chart",
            description: "Adds a crane, or changes the one with the same id: where it stands (millimeters), its highest hook and its load chart as rows of radius (meters) and capacity (kg). Returns the crane as kept. Use erection_describe afterwards to see every lift against the chart.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"id": json!({"description": "The crane's id, such as c1; a new id adds a crane.", "type": "string", "minLength": 1, "maxLength": 40}), "name": json!({"description": "A name for the crane.", "type": "string", "maxLength": 80}), "x": json!({"description": "Slew centre X in millimetres.", "type": "number", "minimum": -10000000, "maximum": 10000000}), "y": json!({"description": "Slew centre Y in millimetres.", "type": "number", "minimum": -10000000, "maximum": 10000000}), "hookHeight": json!({"description": "The highest the hook goes, millimeters (0 = no limit).", "type": "number", "minimum": 0, "maximum": 500000}), "chart": json!({"description": "The load chart: capacity in kg that holds out to each radius in meters.", "type": "array", "minItems": 1, "maxItems": 200, "items": json!({"type": "object", "properties": json!({"radius": json!({"description": "Radius in metres.", "type": "number", "minimum": 0.1, "maximum": 500}), "kg": json!({"description": "Capacity in kilograms at that radius.", "type": "number", "minimum": 0, "maximum": 5000000})}), "required": json!(["radius", "kg"]), "additionalProperties": false})})}), "required": json!(["id", "chart"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "connection_autopilot",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Connect every open joint",
            description: "Adds a connection at every joint that has none: base plates under columns, shear tabs (or end plates for the moment beams you list) at beam ends on columns, splices and gussets. Sizes come from the shapes and, if given, the end shear; they are starting values, not a connection design. Returns what was added and the joints left for the person.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"moment": json!({"description": "Ids of beams whose ends are moment connections (end plates).", "type": "array", "items": json!({"type": "string", "maxLength": 40}), "maxItems": 500}), "uniformKNm": json!({"description": "A uniform load on every beam in kilonewtons per metre: end shear = w times length over two.", "type": "number", "minimum": 0, "maximum": 100000}), "reactionKN": json!({"description": "One end shear for every beam in kilonewtons.", "type": "number", "minimum": 0, "maximum": 1000000}), "grade": json!({"description": "Bolt grade.", "type": "string", "enum": json!(["A325", "A490"])}), "mitres": json!({"description": "true also adds miters where members meet end to end at an angle (default false).", "type": "boolean"})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "undo",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Undo",
            description: "Undo the assistant's last steps (labeled \"Assistant: …\"); steps the person made are only undone with any: true.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"steps": json!({"description": "How many steps to undo (default 1).", "type": "integer", "minimum": 1, "maximum": 50}), "any": json!({"description": "true also undoes steps the person made, not only the assistant's (default false).", "type": "boolean"})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "model_save",
            group: "save",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Save the model",
            description: "DetailCraft's own Save: the model as .detailcraft (desktop: in place; browser: downloaded). With a path (Studio) it is Save as: written there, and later saves go there too. In Studio a model with no file yet needs a path.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"path": json!({"type": "string", "minLength": 1, "maxLength": 4096, "description": "Studio: a .detailcraft file inside the folders the person allowed (Settings › Assistants › Folders)."}), "overwrite": json!({"description": "true replaces an existing file at the path (default false: an existing file is never overwritten).", "type": "boolean", "default": false})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "model_export",
            group: "export",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Export",
            description: "One of DetailCraft's own exports: ifc (IFC4, a .ifc file), nc (DSTV NC files, a .zip), bom (CSV), bending (bending schedule CSV), kiss (KISS file), cutlist (cut list CSV). With a path (Studio) the file is written there with no window, inside the folders the person allowed (Settings › Assistants › Folders). WITHOUT a path it downloads the way the Output buttons do, and in Studio that opens a Save As window and waits for a person: give a path in Studio.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"format": json!({"description": "ifc, nc, bom, bending, kiss or cutlist.", "type": "string", "enum": json!(["ifc", "nc", "bom", "bending", "kiss", "cutlist"])}), "path": json!({"type": "string", "minLength": 1, "maxLength": 4096, "description": "Studio: the file to write (.ifc for ifc, .zip for nc, .csv for bom, bending and cutlist) inside the folders the person allowed; without it the export downloads (a Save As window in Studio)."}), "overwrite": json!({"description": "true replaces an existing file at the path (default false: an existing file is never overwritten).", "type": "boolean", "default": false})}), "required": json!(["format"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "usd_export",
            group: "export",
            untrusted: false,
            dry_run: false,
            rollback_preview: false,
            title: "Export USD",
            description: "The steel model as OpenUSD (parts and assemblies as prims, with marks, profiles and weights), .usda (default), .usdc or .usdz, as Output › USD writes it. With a path (Studio) it is written there, else it downloads.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"format": json!({"description": "usda (text, default), usdc (binary) or usdz (packed with its textures).", "type": "string", "enum": json!(["usda", "usdc", "usdz"])}), "path": json!({"type": "string", "minLength": 1, "maxLength": 4096, "description": "Studio: a file inside the folders the person allowed (Settings › Assistants › Folders); without it the file downloads."}), "overwrite": json!({"description": "true replaces an existing file at the path (default false: an existing file is never overwritten).", "type": "boolean", "default": false})}), "required": json!([]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "connection_get",
            group: "read",
            untrusted: true,
            dry_run: false,
            rollback_preview: false,
            title: "Read a connection",
            description: "One connection by id: its type, the members it joins and every parameter (millimeters, grades) as the Details panel shows them. Use these parameter names with connection_set.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"id": json!({"description": "Connection id (j…).", "type": "string", "maxLength": 80})}), "required": json!(["id"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "connection_set",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: true,
            title: "Change connection parameters",
            description: "Changes parameters of one or more connections, as the Details panel does. params uses the names from connection_get; for a baseplate: tp, length (along the column depth), width, rodD, hole, grade, sx (rod spacing along the depth), sy (across), projection, embed, weld, plateGrade, grout, stiffeners (0, 2 or 4), stiffT, stiffH, lugD, lugT, lugW, washers (0/1), washerSize, washerT. Numbers are millimeters (0 to 10000). Names the connection does not have are reported and ignored. One undo step.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"ids": json!({"description": "Connection ids.", "type": "array", "items": json!({"type": "string", "maxLength": 80}), "minItems": 1, "maxItems": 500}), "params": json!({"description": "Parameter names and their new values.", "type": "object"})}), "required": json!(["ids", "params"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "connection_delete",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: true,
            title: "Delete connections",
            description: "Deletes connections by id (the members stay). One undo step.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"ids": json!({"description": "Connection ids.", "type": "array", "items": json!({"type": "string", "maxLength": 80}), "minItems": 1, "maxItems": 1000})}), "required": json!(["ids"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "member_set",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: true,
            title: "Change a member",
            description: "Changes one member: start and end points [x, y, z] (mm), profile (catalog name), material, rotation (degrees about its axis), position (top, middle, bottom), name or phase. Fields left out are kept. One undo step.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"id": json!({"description": "Member id (m…).", "type": "string", "maxLength": 80}), "start": json!({"type": "array", "items": json!({"type": "number"}), "minItems": 3, "maxItems": 3}), "end": json!({"type": "array", "items": json!({"type": "number"}), "minItems": 3, "maxItems": 3}), "profile": json!({"type": "string", "maxLength": 255}), "material": json!({"type": "string", "maxLength": 255}), "rotation": json!({"type": "number"}), "position": json!({"type": "string", "enum": json!(["top", "middle", "bottom"])}), "name": json!({"type": "string", "maxLength": 40}), "phase": json!({"type": "integer", "minimum": 1})}), "required": json!(["id"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "member_delete",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: true,
            title: "Delete members",
            description: "Deletes members by id; their connections go with them. One undo step.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"ids": json!({"description": "Member ids.", "type": "array", "items": json!({"type": "string", "maxLength": 80}), "minItems": 1, "maxItems": 1000})}), "required": json!(["ids"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "footing_add",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: true,
            title: "Add a footing",
            description: "Adds a reinforced-concrete pad footing, as the Place footing command does: x, y of its middle and top (z of its top face) in mm, L (along x), B, H, rotation (degrees), concrete (text), mat { barX, sX, barY, sY, cover, hooks } and starters { on, bar, nx, ny, sx, sy, projection, hook }. Bars are ASTM A615 names (#3 … #11). The app refuses a footing its bars cannot fit. One undo step.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"x": json!({"type": "number"}), "y": json!({"type": "number"}), "top": json!({"type": "number"}), "L": json!({"type": "number", "minimum": 300, "maximum": 50000}), "B": json!({"type": "number", "minimum": 300, "maximum": 50000}), "H": json!({"type": "number", "minimum": 150, "maximum": 10000}), "rotation": json!({"type": "number"}), "concrete": json!({"type": "string", "maxLength": 30}), "mat": json!({"type": "object"}), "starters": json!({"type": "object"}), "phase": json!({"type": "integer", "minimum": 1})}), "required": json!(["x", "y", "top", "L", "B", "H"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "footing_set",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: true,
            title: "Change a footing",
            description: "Changes one footing (fields as footing_add; mat and starters are merged). One undo step.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"id": json!({"type": "string", "maxLength": 80}), "x": json!({"type": "number"}), "y": json!({"type": "number"}), "top": json!({"type": "number"}), "L": json!({"type": "number"}), "B": json!({"type": "number"}), "H": json!({"type": "number"}), "rotation": json!({"type": "number"}), "concrete": json!({"type": "string", "maxLength": 30}), "mat": json!({"type": "object"}), "starters": json!({"type": "object"}), "phase": json!({"type": "integer", "minimum": 1})}), "required": json!(["id"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
        ToolDef {
            name: "bolt_add",
            group: "edit",
            untrusted: false,
            dry_run: false,
            rollback_preview: true,
            title: "Add loose bolts",
            description: "Adds loose bolts or anchor rods: each with d (mm), length (mm), grade, kind (BOLT or ANCHORBOLT), head [x, y, z] (mm) and axis [x, y, z] (the direction from the head to the tip). One undo step.",
            input_schema: Some(
                json!({"type": "object", "properties": json!({"bolts": json!({"type": "array", "minItems": 1, "maxItems": 500, "items": json!({"type": "object", "properties": json!({"d": json!({"type": "number"}), "length": json!({"type": "number"}), "grade": json!({"type": "string", "maxLength": 20}), "kind": json!({"type": "string", "enum": json!(["BOLT", "ANCHORBOLT"])}), "head": json!({"type": "array", "items": json!({"type": "number"}), "minItems": 3, "maxItems": 3}), "axis": json!({"type": "array", "items": json!({"type": "number"}), "minItems": 3, "maxItems": 3}), "phase": json!({"type": "integer", "minimum": 1})}), "required": json!(["d", "length", "head", "axis"]), "additionalProperties": false})})}), "required": json!(["bolts"]), "additionalProperties": false}),
            ),
            output_schema: None,
        },
    ]
}

fn ref_ok(st: &crate::store::State, r: &Value) -> bool {
    let id = r.get("id");
    let key = match r.get("kind").and_then(Value::as_str) {
        Some("member") => "members",
        Some("conn") => "connections",
        Some("footing") => "footings",
        _ => return arr(st.get("stairs")).iter().any(|x| crate::model::strict_eq(x.get("id"), id)),
    };
    st.list(key).iter().any(|x| crate::model::strict_eq(x.get("id"), id))
}
/// The record or stair with the id, as JSON.
fn find(st: &crate::store::State, key: &str, id: Option<&Value>) -> Option<Value> {
    if key == "stairs" {
        return arr(st.get(key)).iter().find(|x| crate::model::strict_eq(x.get("id"), id)).cloned();
    }
    st.list(key).iter().find(|x| crate::model::strict_eq(x.get("id"), id)).map(crate::jv::JVal::to_value)
}

impl AgentApp {
    fn describe_ref(&mut self, r: &Value) -> Res<Value> {
        let st = self.model.state.clone();
        let (_, _, mk, fm) = {
            self.ensure()?;
            self.cached()?
        };
        let mut o = r.as_object().cloned().unwrap_or_default();
        let id = r.get("id");
        let ids = id.and_then(Value::as_str).unwrap_or("");
        match r.get("kind").and_then(Value::as_str) {
            Some("member") => {
                let m = find(&st, "members", id).unwrap_or(Value::Null);
                o.insert("type".into(), m.get("type").cloned().unwrap_or(Value::Null));
                o.insert("profile".into(), m.get("profile").cloned().unwrap_or(Value::Null));
                o.insert("mark".into(), mk.part_mark(ids).filter(|x| !x.is_empty()).map_or(Value::Null, Value::from));
                o.insert("start".into(), m.get("start").cloned().unwrap_or(Value::Null));
                o.insert("end".into(), m.get("end").cloned().unwrap_or(Value::Null));
            }
            Some("conn") => {
                let c = find(&st, "connections", id).unwrap_or(Value::Null);
                o.insert("type".into(), c.get("type").cloned().unwrap_or(Value::Null));
                let ms: Vec<Value> = ["beam", "column", "a", "b", "brace", "support"]
                    .iter()
                    .filter_map(|k| c.get(*k))
                    .filter(|v| truthy(Some(v)))
                    .cloned()
                    .collect();
                o.insert("members".into(), Value::Array(ms));
            }
            Some("footing") => {
                let f = find(&st, "footings", id).unwrap_or(Value::Null);
                let mark = fm.iter().find(|(k, _)| k == ids).map(|(_, v)| v.clone()).filter(|x| !x.is_empty());
                o.insert("mark".into(), mark.map_or(Value::Null, Value::from));
                o.insert("center".into(), json!([f.get("x"), f.get("y"), f.get("top")]));
                o.insert("size".into(), json!([f.get("L"), f.get("B"), f.get("H")]));
            }
            _ => {
                let x = find(&st, "stairs", id).unwrap_or(Value::Null);
                o.insert("foot".into(), json!([x.get("x"), x.get("y"), x.get("z")]));
                o.insert("rise".into(), x.get("rise").cloned().unwrap_or(Value::Null));
                o.insert("width".into(), x.get("width").cloned().unwrap_or(Value::Null));
            }
        }
        Ok(Value::Object(o))
    }
    fn by_mark(&mut self, mark: &Value) -> Res<Vec<Value>> {
        let want = string_of(Some(mark)).to_lowercase();
        let st_members = self.model.state.list("members").to_vec();
        let (_, _, mk, _) = {
            self.ensure()?;
            self.cached()?
        };
        let p = mk
            .parts
            .iter()
            .find(|x| x.mark.to_lowercase() == want)
            .ok_or_else(|| format!("No part mark \"{}\".", string_of(Some(mark))))?;
        Ok(p.ids
            .iter()
            .filter(|id| st_members.iter().any(|m| s(m.get("id")) == id.as_str()))
            .map(|id| json!({ "kind": "member", "id": id }))
            .collect())
    }

    /// Runs one tool with arguments that passed its schema → its result, or the error the dispatcher reports.
    pub fn run(&mut self, name: &str, a: &Value) -> Res<Value> {
        match name {
            "app_info" => {
                let (_, b, k, _) = {
                    self.ensure()?;
                    self.cached()?
                };
                let sum = model_summary(&self.model, b, k);
                let mut o = json!({ "app": "detailcraft", "title": "DetailCraft", "busy": null }).as_object().cloned().unwrap_or_default();
                if let Some(m) = sum.as_object() {
                    o.extend(m.clone());
                }
                Ok(Value::Object(o))
            }
            "model_describe" => Ok(describe_model(&self.model)),
            "parts_list" => {
                let (_, b, k, _) = {
                    self.ensure()?;
                    self.cached()?
                };
                Ok(parts_rows(b, k, a))
            }
            "problems_list" => {
                let (_, b, _, _) = {
                    self.ensure()?;
                    self.cached()?
                };
                let ps: Vec<Value> = b
                    .problems
                    .iter()
                    .map(|p| {
                        let about = match &p.r#ref {
                            Some(r) if !r.is_empty() => {
                                let kind = match r.chars().next() {
                                    Some('m') => "member",
                                    Some('j') => "conn",
                                    Some('f') => "footing",
                                    Some('s') => "stair",
                                    _ => "other",
                                };
                                json!({ "kind": kind, "id": r })
                            }
                            _ => Value::Null,
                        };
                        json!({ "text": p.text, "hard": p.hard == Some(true), "about": about })
                    })
                    .collect();
                Ok(json!({ "problems": ps }))
            }
            "clash_check" => {
                let st = self.model.state.clone();
                let tol = a.get("tolerance").filter(|v| !v.is_null()).map_or(1.0, |v| num(Some(v)));
                let phases: Option<Vec<f64>> = a.get("phases").and_then(Value::as_array).map(|p| p.iter().map(|x| num(Some(x))).collect());
                let (_, b, mk, _) = {
                    self.ensure()?;
                    self.cached()?
                };
                let r = clash_check(&st, b, tol, phases.as_deref());
                let side = |r: &Value, part: &str| {
                    let mut o = r.as_object().cloned().unwrap_or_default();
                    o.insert("part".into(), Value::from(mk.part_mark(part).filter(|x| !x.is_empty()).unwrap_or(part)));
                    Value::Object(o)
                };
                let cl: Vec<Value> = r
                    .0
                    .iter()
                    .take(LIMIT)
                    .map(|c| json!({ "a": side(&c.a, &c.a_part), "b": side(&c.b, &c.b_part), "depth": jnum(c.depth), "at": crate::js::p3v(c.at), "kind": if c.concrete { "concrete" } else { "steel" } }))
                    .collect();
                Ok(json!({ "checked": r.2, "clashes": cl, "total": r.0.len() }))
            }
            "selection_get" => {
                let st = self.model.state.clone();
                let sel: Vec<Value> = self.selected.iter().take(LIMIT).filter(|r| ref_ok(&st, r)).cloned().collect();
                let mut out = Vec::new();
                for r in &sel {
                    out.push(self.describe_ref(r)?);
                }
                Ok(json!({ "selected": out }))
            }
            "selection_set" => {
                let st = self.model.state.clone();
                let mut refs: Vec<Value> = Vec::new();
                let has_refs = a.get("refs").is_some_and(|v| truthy(Some(v)));
                let has_marks = a.get("marks").is_some_and(|v| truthy(Some(v)));
                if has_refs {
                    let given = arr(a.get("refs"));
                    let bad: Vec<&Value> = given.iter().filter(|r| !ref_ok(&st, r)).collect();
                    if !bad.is_empty() {
                        let list: Vec<String> =
                            bad.iter().take(10).map(|r| format!("{} {}", string_of(r.get("kind")), string_of(r.get("id")))).collect();
                        return Err(format!("Unknown: {}. Nothing selected.", list.join(", ")));
                    }
                    refs = given.to_vec();
                }
                if has_marks {
                    for mk in arr(a.get("marks")) {
                        let more = self.by_mark(mk)?;
                        refs.extend(more);
                    }
                }
                if !has_refs && !has_marks {
                    return Err("Say what to select: refs or marks.".into());
                }
                let key = |r: &Value| format!("{}:{}", string_of(r.get("kind")), string_of(r.get("id")));
                let next = match a.get("mode").and_then(Value::as_str) {
                    Some("add") => {
                        let mut v = self.selected.clone();
                        v.extend(refs);
                        v
                    }
                    Some("remove") => self.selected.iter().filter(|r| !refs.iter().any(|q| key(q) == key(r))).cloned().collect(),
                    _ => refs,
                };
                self.selected = next;
                Ok(json!({ "selected": self.selected.len() }))
            }
            "member_add" => {
                let label = format!("Assistant: add {}", string_of(a.get("type")));
                let input = a.clone();
                let id = self.model.change(&label, |tx| tx.add_member(Some(&input)))?;
                let ids = id.as_str().unwrap_or("").to_string();
                let (_, _, k, _) = {
                    self.ensure()?;
                    self.cached()?
                };
                let mark = k.part_mark(&ids).filter(|x| !x.is_empty()).map_or(Value::Null, Value::from);
                Ok(json!({ "id": id, "mark": mark }))
            }
            "connection_add" => {
                let st = self.model.state.clone();
                let ty = s(a.get("type")).to_string();
                let members: Vec<String> = arr(a.get("members")).iter().map(|v| string_of(Some(v))).collect();
                let ms = state::members(&st);
                let cs = state::conns(&st);
                let bad: Vec<&String> = members.iter().filter(|id| !ms.iter().any(|m| m.id == **id)).collect();
                if !bad.is_empty() {
                    return Err(format!("Unknown members: {}.", bad.iter().take(10).map(|x| x.as_str()).collect::<Vec<_>>().join(", ")));
                }
                let todo: Vec<Value> = if ty == "endplate" || ty == "sheartab" {
                    let taken: Vec<String> = cs
                        .iter()
                        .filter(|c| c.is_beam_end())
                        .map(|c| format!("{}:{}", c.beam.as_deref().unwrap_or("undefined"), c.end))
                        .collect();
                    find_joints(&ms)
                        .into_iter()
                        .filter(|j| {
                            members.contains(&j.beam) && !taken.contains(&format!("{}:{}", j.beam, j.end))
                        })
                        .map(|j| json!({ "type": ty, "beam": j.beam, "end": j.end, "column": j.column }))
                        .collect()
                } else if ty == "baseplate" {
                    members
                        .iter()
                        .filter(|id| {
                            ms.iter().find(|m| m.id == **id).is_some_and(|m| m.kind == "column")
                                && !cs.iter().any(|c| c.kind == "baseplate" && c.column.as_deref() == Some(id.as_str()))
                        })
                        .map(|id| json!({ "type": "baseplate", "column": id }))
                        .collect()
                } else if ty == "splice" {
                    free_splices(&ms, &cs, Some(&members))
                        .into_iter()
                        .map(|j| json!({ "type": "splice", "a": j.a, "aEnd": j.a_end, "b": j.b }))
                        .collect()
                } else if ty == "mitre" {
                    let custom = crate::js::arr(st.get("profiles")).to_vec();
                    free_mitres(&ms, &custom, &cs, Some(&members))
                        .into_iter()
                        .map(|j| json!({ "type": "mitre", "a": j.a, "aEnd": j.a_end, "b": j.b, "bEnd": j.b_end }))
                        .collect()
                } else {
                    free_brace_ends(&ms, &cs, Some(&members))
                        .into_iter()
                        .map(|j| json!({ "type": "gusset", "brace": j.brace, "end": j.end, "support": j.support }))
                        .collect()
                };
                if todo.is_empty() {
                    return Err(format!("Nowhere to add a {ty} on those members (no free joint of that kind)."));
                }
                let label = format!("Assistant: add {ty}{}", if todo.len() > 1 { "s" } else { "" });
                let ids = self.model.change(&label, |tx| {
                    let mut out = Vec::new();
                    for c in &todo {
                        out.push(tx.add_connection(Some(c))?);
                    }
                    Ok(out)
                })?;
                let (_, b, _, _) = {
                    self.ensure()?;
                    self.cached()?
                };
                let probs: Vec<Value> = b
                    .problems
                    .iter()
                    .filter(|p| p.r#ref.as_ref().is_some_and(|r| ids.iter().any(|i| i.as_str() == Some(r.as_str()))))
                    .map(|p| json!({ "connection": p.r#ref, "text": p.text, "hard": p.hard == Some(true) }))
                    .collect();
                Ok(json!({ "added": ids, "problems": probs }))
            }
            "footing_congestion" => {
                let st = self.model.state.clone();
                let (_, _, _, fm) = {
                    self.ensure()?;
                    self.cached()?
                };
                let opts = crate::congestion::Opts {
                    aggregate: a.get("aggregate").map_or(f64::NAN, |v| crate::js::num(Some(v))),
                    vibrator: a.get("vibrator").map_or(f64::NAN, |v| crate::js::num(Some(v))),
                    cell: 0.0,
                };
                let mut rows = Vec::new();
                for f in st.list("footings").iter().take(LIMIT) {
                    let id = string_of(f.get("id"));
                    let foot = crate::rebar::clean_footing(f)?;
                    let m = crate::congestion::congestion(&foot, opts)?;
                    let share = crate::congestion::tight_share(&m);
                    rows.push(json!({
                        "id": f.get("id"), "mark": footing_mark(fm, &id),
                        "needMm": r1(m.need), "tightestMm": r1(m.worst.opening), "ratio": round_j(m.worst.ratio, 100.0),
                        "atMm": [jnum(round(m.worst.x)), jnum(round(m.worst.y))], "tightShare": round_j(share, 100.0),
                    }));
                }
                Ok(json!({ "footings": rows }))
            }
            "footing_check" => {
                let st = self.model.state.clone();
                let (_, _, _, fm) = {
                    self.ensure()?;
                    self.cached()?
                };
                let fd = st.get("foundation");
                let soil = {
                    let mut so = crate::foundation::soil_defaults();
                    if let (Some(dst), Some(src)) = (so.as_object_mut(), fd.and_then(|f| f.get("soil")).and_then(Value::as_object)) {
                        for (k, v) in src {
                            dst.insert(k.clone(), v.clone());
                        }
                    }
                    so
                };
                let only = a.get("footing").and_then(Value::as_str).filter(|x| !x.is_empty());
                let mut out = Vec::new();
                for fv in st.list("footings").iter() {
                    let id = string_of(fv.get("id"));
                    if let Some(only) = only && id != only {
                        continue;
                    }
                    let loads = fd.and_then(|fd| fd.get("loads")).and_then(|l| l.get(id.as_str()));
                    let Some(loads) = loads.filter(|l| l.as_array().is_some_and(|a| !a.is_empty())) else { continue };
                    let foot = crate::rebar::clean_footing(fv)?;
                    let r = crate::foundation::check_footing(&foot, loads, Some(&soil));
                    let checks: Vec<Value> = arr(r.get("checks"))
                        .iter()
                        .map(|c| {
                            let demand = c.get("demand").and_then(Value::as_f64).filter(|v| v.is_finite()).map_or(Value::Null, |v| round_j(v, 100.0));
                            let capacity = round_j(c.get("capacity").and_then(Value::as_f64).unwrap_or(0.0), 100.0);
                            let ratio =
                                c.get("ratio").and_then(Value::as_f64).filter(|v| v.is_finite()).map_or(Value::Null, |v| round_j(v, 1000.0));
                            json!({
                                "id": c.get("id"), "clause": c.get("clause"), "status": c.get("status"), "demand": demand, "capacity": capacity,
                                "unit": c.get("unit"), "ratio": ratio, "vars": c.get("vars").cloned().unwrap_or(Value::Null)
                            })
                        })
                        .collect();
                    out.push(json!({ "id": fv.get("id"), "mark": footing_mark(fm, &id), "checks": checks }));
                }
                if out.is_empty() {
                    return Err("No footing has column loads yet: type them in the Foundation tab or take them from the Analysis.".into());
                }
                Ok(json!({ "footings": out }))
            }
            "pile_group_check" => {
                let piles = a.get("piles").cloned().unwrap_or_else(|| json!([]));
                let mx = a.get("Mx").filter(|v| truthy(Some(v))).map_or(0.0, |v| crate::js::num(Some(v)));
                let my = a.get("My").filter(|v| truthy(Some(v))).map_or(0.0, |v| crate::js::num(Some(v)));
                let load = json!({ "P": crate::js::num(a.get("P")), "Mx": mx, "My": my });
                let mut cap = Map::new();
                for k in ["compression", "tension"] {
                    if let Some(v) = a.get(k) {
                        cap.insert(k.into(), v.clone());
                    }
                }
                let g = crate::foundation::pile_group(&piles, &load, &Value::Object(cap));
                let reactions: Vec<Value> = arr(g.get("reactions")).iter().map(|v| round_j(crate::js::num(Some(v)), 100.0)).collect();
                Ok(json!({
                    "reactionsKN": reactions,
                    "checks": g.get("checks").cloned().unwrap_or_else(|| json!([])),
                    "equilibrium": g.get("equilibrium").cloned().unwrap_or(Value::Null)
                }))
            }
            "retaining_wall_check" => {
                let wall = json!({
                    "H": crate::js::num(a.get("H")), "hb": crate::js::num(a.get("baseThickness")), "t": crate::js::num(a.get("stem")),
                    "toe": crate::js::num(a.get("toe")), "heel": crate::js::num(a.get("heel"))
                });
                let mut soil = Map::new();
                for k in ["gamma", "phi", "surcharge", "qa", "mu"] {
                    if let Some(v) = a.get(k) {
                        soil.insert(k.into(), v.clone());
                    }
                }
                let w = crate::foundation::retaining_wall(&wall, Some(&Value::Object(soil)));
                let field = w.get("field");
                let field_ok = field.and_then(|f| f.get("ok")).and_then(Value::as_bool) == Some(true);
                let qmax = if field_ok {
                    round_j(field.and_then(|f| f.get("qmax")).and_then(Value::as_f64).unwrap_or(0.0), 10.0)
                } else {
                    Value::Null
                };
                Ok(json!({
                    "Ka": round_j(w.get("Ka").and_then(Value::as_f64).unwrap_or(0.0), 10000.0),
                    "PaKNperM": round_j(w.get("Pa").and_then(Value::as_f64).unwrap_or(0.0), 100.0),
                    "weightKNperM": round_j(w.get("W").and_then(Value::as_f64).unwrap_or(0.0), 100.0),
                    "eccentricityM": round_j(w.get("e").and_then(Value::as_f64).unwrap_or(0.0), 1000.0),
                    "baseQmaxKPa": qmax,
                    "checks": w.get("checks").cloned().unwrap_or_else(|| json!([])),
                }))
            }
            "framing_panels" => {
                let st = self.model.state.clone();
                let panels = arr(st.get("framing").and_then(|f| f.get("panels")));
                let out: Vec<Value> = panels
                    .iter()
                    .map(|p| {
                        let pn = crate::framing::panel_of(p);
                        let cut: Vec<Value> = crate::framing::cut_list(&pn)
                            .into_iter()
                            .map(|r| {
                                json!({
                                    "mark": r.get("mark"), "piece": r.get("kind"), "size": r.get("size"),
                                    "lengthMm": r.get("length"), "count": r.get("count")
                                })
                            })
                            .collect();
                        let issues: Vec<Value> = arr(pn.get("issues")).iter().map(|i| i.get("code").cloned().unwrap_or(Value::Null)).collect();
                        json!({
                            "id": p.get("id"), "name": p.get("name"), "kind": p.get("kind"), "material": p.get("material"),
                            "spec": p, "summary": pn.get("summary"), "cutList": cut, "issues": issues
                        })
                    })
                    .collect();
                Ok(json!({ "panels": out }))
            }
            "framing_panel_add" => {
                let st = self.model.state.clone();
                let n = arr(st.get("framing").and_then(|f| f.get("panels"))).len();
                let kind = string_of(a.get("kind"));
                let ch = kind.chars().next().map_or(String::new(), |c| c.to_string());
                let id = format!("p{}{}", n + 1, ch);
                let mut spec_in = a.clone();
                if let Some(o) = spec_in.as_object_mut() {
                    o.insert("id".into(), Value::from(id));
                }
                let spec =
                    crate::framing::clean_panel_spec(&spec_in).ok_or_else(|| "The panel kind must be wall, floor or roof.".to_string())?;
                let pn = crate::framing::panel_of(&spec);
                let spec_tx = spec.clone();
                self.model.change("Assistant: add framing panel", |tx| {
                    let mut list: Vec<Value> = arr(tx.s.get("framing").and_then(|f| f.get("panels"))).to_vec();
                    list.push(spec_tx.clone());
                    tx.s.insert("framing", json!({ "panels": list }));
                    Ok(())
                })?;
                let issues: Vec<Value> = arr(pn.get("issues")).iter().map(|i| i.get("code").cloned().unwrap_or(Value::Null)).collect();
                Ok(json!({
                    "panel": spec, "summary": pn.get("summary").cloned().unwrap_or(Value::Null), "issues": issues
                }))
            }
            "constructability_check" => {
                let st = self.model.state.clone();
                let (_, b, _, _) = {
                    self.ensure()?;
                    self.cached()?
                };
                let ps = crate::constructability::constructability(&st, b, Some(a));
                let problems: Vec<Value> = ps
                    .iter()
                    .take(LIMIT)
                    .map(|p| {
                        let mut o = Map::new();
                        o.insert("code".into(), p.get("code").cloned().unwrap_or(Value::Null));
                        o.insert("severity".into(), p.get("severity").cloned().unwrap_or(Value::Null));
                        o.insert("about".into(), p.get("about").cloned().unwrap_or(Value::Null));
                        if let Some(vars) = p.get("msg").and_then(|m| m.get("vars")).and_then(Value::as_object) {
                            for (k, v) in vars {
                                o.insert(k.clone(), v.clone());
                            }
                        }
                        Value::Object(o)
                    })
                    .collect();
                Ok(json!({ "problems": problems }))
            }
            "erection_describe" => {
                let st = self.model.state.clone();
                let setup = st.get("erection").filter(|v| truthy(Some(v))).cloned().unwrap_or_else(crate::erection::empty_setup);
                let (_, b, k, _) = {
                    self.ensure()?;
                    self.cached()?
                };
                let pl = crate::erection::plan(&st, b, k, Some(&setup));
                let cranes: Vec<Value> = arr(pl.get("cranes"))
                    .iter()
                    .map(|c| {
                        json!({
                            "id": c.get("id"), "name": c.get("name"), "at": c.get("at"),
                            "chartRows": arr(c.get("chart")).len()
                        })
                    })
                    .collect();
                let lim = a
                    .get("limit")
                    .filter(|v| truthy(Some(v)))
                    .map_or(LIMIT, |v| cc_civil::js::usize_of(crate::js::num(Some(v)).floor()).unwrap_or(0));
                let lifts: Vec<Value> = arr(pl.get("picks"))
                    .iter()
                    .take(lim)
                    .map(|p| {
                        let util = p.get("util").and_then(Value::as_f64).filter(|v| v.is_finite());
                        json!({
                            "n": p.get("n"), "mark": p.get("mark"), "type": p.get("type"), "phase": p.get("phase"), "crane": p.get("crane"),
                            "kg": jnum(round(p.get("weight").and_then(Value::as_f64).unwrap_or(0.0))),
                            "radiusM": round_j(p.get("radius").and_then(Value::as_f64).unwrap_or(0.0), 10.0),
                            "chartKg": jnum(round(p.get("capacity").and_then(Value::as_f64).unwrap_or(0.0))),
                            "share": util.map_or(Value::Null, |v| round_j(v, 100.0)),
                            "status": p.get("status"),
                            "startMin": round_j(p.get("start").and_then(Value::as_f64).unwrap_or(0.0), 10.0),
                        })
                    })
                    .collect();
                Ok(json!({
                    "cranes": cranes, "summary": pl.get("summary").cloned().unwrap_or(Value::Null), "notALiftPlan": true, "lifts": lifts
                }))
            }
            "erection_crane_set" => {
                let args = a.clone();
                let id = string_of(a.get("id"));
                let mut kept = Value::Null;
                let label = format!("Assistant: Set crane {id}");
                self.model.change(&label, |tx| {
                    let mut cur =
                        tx.s.get("erection").filter(|v| truthy(Some(v))).cloned().unwrap_or_else(crate::erection::empty_setup);
                    let mut cranes: Vec<Value> = arr(cur.get("cranes")).to_vec();
                    let old_idx = cranes.iter().position(|c| string_of(c.get("id")) == id);
                    let old = old_idx.and_then(|i| cranes.get(i).cloned());
                    let mut next_in = old.as_ref().and_then(Value::as_object).cloned().unwrap_or_default();
                    next_in.insert("id".into(), Value::from(id.clone()));
                    if let Some(n) = args.get("name").filter(|v| !v.is_null()) {
                        next_in.insert("name".into(), n.clone());
                    } else if let Some(n) = old.as_ref().and_then(|o| o.get("name")) {
                        next_in.insert("name".into(), n.clone());
                    }
                    let old_at = old.as_ref().and_then(|o| o.get("at")).and_then(Value::as_array);
                    let x = args
                        .get("x")
                        .and_then(Value::as_f64)
                        .or_else(|| old_at.and_then(|a| a.first()).and_then(Value::as_f64))
                        .unwrap_or(0.0);
                    let y = args
                        .get("y")
                        .and_then(Value::as_f64)
                        .or_else(|| old_at.and_then(|a| a.get(1)).and_then(Value::as_f64))
                        .unwrap_or(0.0);
                    next_in.insert("at".into(), json!([x, y]));
                    if let Some(h) = args.get("hookHeight").filter(|v| !v.is_null()) {
                        next_in.insert("hookHeight".into(), h.clone());
                    }
                    next_in.insert("chart".into(), args.get("chart").cloned().unwrap_or(Value::Null));
                    let next = crate::erection::clean_crane(&Value::Object(next_in), 0);
                    if let Some(i) = old_idx {
                        if let Some(slot) = cranes.get_mut(i) {
                            *slot = next.clone();
                        }
                    } else {
                        cranes.push(next.clone());
                    }
                    if let Some(c) = cur.as_object_mut() {
                        c.insert("cranes".into(), Value::Array(cranes));
                    } else {
                        cur = json!({ "cranes": cranes });
                    }
                    tx.s.insert("erection", crate::erection::clean_setup(Some(&cur)));
                    kept = next;
                    Ok(())
                })?;
                Ok(json!({ "crane": kept }))
            }
            "connection_get" => {
                let st = self.model.state.clone();
                let idv = a.get("id").cloned().unwrap_or(Value::Null);
                let c = st
                    .list("connections")
                    .iter()
                    .find(|c| crate::model::strict_eq(c.get("id"), Some(&idv)))
                    .map(crate::jv::JVal::to_value);
                let Some(c) = c else { return Err(format!("No connection \"{}\".", string_of(a.get("id")))) };
                let mut out = self.describe_ref(&json!({ "kind": "conn", "id": idv }))?;
                let params = c.get("params").cloned().unwrap_or_else(|| json!({}));
                if let Some(o) = out.as_object_mut() {
                    o.insert("params".into(), params);
                }
                Ok(out)
            }
            "connection_set" => {
                let st = self.model.state.clone();
                let ids: Vec<Value> = arr(a.get("ids")).to_vec();
                let cs = st.list("connections");
                let bad: Vec<String> = ids
                    .iter()
                    .filter(|id| !cs.iter().any(|c| crate::model::strict_eq(c.get("id"), Some(*id))))
                    .map(|id| string_of(Some(id)))
                    .collect();
                if !bad.is_empty() {
                    return Err(format!("Unknown connections: {}.", bad.iter().take(10).cloned().collect::<Vec<_>>().join(", ")));
                }
                let params = a.get("params").cloned().unwrap_or_else(|| json!({}));
                let keys: Vec<String> = params.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
                let mut ignored: Vec<String> = Vec::new();
                for id in &ids {
                    let own = cs
                        .iter()
                        .find(|c| crate::model::strict_eq(c.get("id"), Some(id)))
                        .and_then(|c| c.get("params"))
                        .and_then(crate::jv::JVal::as_object);
                    for k in &keys {
                        if !own.is_some_and(|o| o.get(k).is_some()) && !ignored.contains(k) {
                            ignored.push(k.clone());
                        }
                    }
                }
                let ids_tx = ids.clone();
                let params_tx = params.clone();
                let label = format!("Assistant: change {} connection{}", ids.len(), if ids.len() > 1 { "s" } else { "" });
                self.model.change(&label, |tx| {
                    for id in &ids_tx {
                        tx.update_connection(Some(id), Some(&params_tx))?;
                    }
                    Ok(())
                })?;
                let st2 = self.model.state.clone();
                let mut out_params = Map::new();
                for id in &ids {
                    let p = st2
                        .list("connections")
                        .iter()
                        .find(|c| crate::model::strict_eq(c.get("id"), Some(id)))
                        .and_then(|c| c.get("params"))
                        .map(crate::jv::JVal::to_value)
                        .unwrap_or_else(|| json!({}));
                    out_params.insert(string_of(Some(id)), p);
                }
                let (_, b, _, _) = {
                    self.ensure()?;
                    self.cached()?
                };
                let probs: Vec<Value> = b
                    .problems
                    .iter()
                    .filter(|p| p.r#ref.as_ref().is_some_and(|r| ids.iter().any(|i| i.as_str() == Some(r.as_str()))))
                    .map(|p| json!({ "connection": p.r#ref, "text": p.text, "hard": p.hard == Some(true) }))
                    .collect();
                Ok(json!({ "changed": ids, "ignored": ignored, "params": out_params, "problems": probs }))
            }
            "connection_delete" => {
                let st = self.model.state.clone();
                let ids: Vec<Value> = arr(a.get("ids")).to_vec();
                let bad: Vec<String> = ids
                    .iter()
                    .filter(|id| !st.list("connections").iter().any(|c| crate::model::strict_eq(c.get("id"), Some(*id))))
                    .map(|id| string_of(Some(id)))
                    .collect();
                if !bad.is_empty() {
                    return Err(format!("Unknown connections: {}.", bad.iter().take(10).cloned().collect::<Vec<_>>().join(", ")));
                }
                let arr_ids = Value::Array(ids.clone());
                self.model.change("Assistant: delete connections", |tx| {
                    tx.remove_connections(Some(&arr_ids));
                    Ok(())
                })?;
                Ok(json!({ "deleted": ids }))
            }
            "member_set" => {
                let idv = a.get("id").cloned().unwrap_or(Value::Null);
                if !self
                    .model
                    .state
                    .list("members")
                    .iter()
                    .any(|m| crate::model::strict_eq(m.get("id"), Some(&idv)))
                {
                    return Err(format!("No member \"{}\".", string_of(a.get("id"))));
                }
                let mut patch = a.as_object().cloned().unwrap_or_default();
                patch.remove("id");
                let patch = Value::Object(patch);
                let label = format!("Assistant: change member {}", string_of(a.get("id")));
                self.model.change(&label, |tx| tx.update_member(Some(&idv), Some(&patch)))?;
                self.describe_ref(&json!({ "kind": "member", "id": idv }))
            }
            "member_delete" => {
                let ids: Vec<Value> = arr(a.get("ids")).to_vec();
                let bad: Vec<String> = ids
                    .iter()
                    .filter(|id| {
                        !self
                            .model
                            .state
                            .list("members")
                            .iter()
                            .any(|m| crate::model::strict_eq(m.get("id"), Some(*id)))
                    })
                    .map(|id| string_of(Some(id)))
                    .collect();
                if !bad.is_empty() {
                    return Err(format!("Unknown members: {}.", bad.iter().take(10).cloned().collect::<Vec<_>>().join(", ")));
                }
                let arr_ids = Value::Array(ids.clone());
                self.model.change("Assistant: delete members", |tx| {
                    tx.remove_members(Some(&arr_ids));
                    Ok(())
                })?;
                Ok(json!({ "deleted": ids }))
            }
            "footing_add" => {
                let id = self.model.change("Assistant: add footing", |tx| tx.add_footing(Some(a)))?;
                self.describe_ref(&json!({ "kind": "footing", "id": id }))
            }
            "footing_set" => {
                let idv = a.get("id").cloned().unwrap_or(Value::Null);
                if !self
                    .model
                    .state
                    .list("footings")
                    .iter()
                    .any(|f| crate::model::strict_eq(f.get("id"), Some(&idv)))
                {
                    return Err(format!("No footing \"{}\".", string_of(a.get("id"))));
                }
                let mut patch = a.as_object().cloned().unwrap_or_default();
                patch.remove("id");
                let patch = Value::Object(patch);
                let label = format!("Assistant: change footing {}", string_of(a.get("id")));
                self.model.change(&label, |tx| tx.update_footing(Some(&idv), Some(&patch)))?;
                self.describe_ref(&json!({ "kind": "footing", "id": idv }))
            }
            "bolt_add" => {
                let bolts: Vec<Value> = arr(a.get("bolts")).to_vec();
                let added = self.model.change("Assistant: add bolts", |tx| {
                    let mut out = Vec::new();
                    for b in &bolts {
                        out.push(tx.add_bolt(Some(b))?);
                    }
                    Ok(Value::Array(out))
                })?;
                Ok(json!({ "added": added }))
            }
            "frame_break" => Err("Break it is not available in this window: the frame analysis runner (analysis.js frameOf/analyse) and Break it (study/breakit.js, frame/frame-breakit.js) are not ported yet.".into()),
            "connection_autopilot" => {
                let p = crate::autopilot::propose(&self.model.state, Some(a));
                if arr(p.get("items")).is_empty() {
                    let left = arr(p.get("left")).len();
                    let tail = if left > 0 { format!(" ({left} left for the person: see problems_list)") } else { String::new() };
                    return Err(format!("No open joint to connect{tail}."));
                }
                let ids = self.model.change("Assistant: connection autopilot", |tx| crate::autopilot::apply(tx, &p))?;
                let left: Vec<Value> = arr(p.get("left"))
                    .iter()
                    .map(|l| {
                        let about = arr(l.get("about")).first().and_then(|x| x.get("id")).cloned().unwrap_or(Value::Null);
                        json!({ "about": about, "reason": l.get("code").cloned().unwrap_or(Value::Null) })
                    })
                    .collect();
                Ok(json!({
                    "added": ids, "counts": p.get("counts").cloned().unwrap_or(Value::Null), "left": left,
                    "startingValues": true
                }))
            }
            "usd_export" => Err("USD export is not available: usd-detailcraft.js steelUsd and the UsdBuilder (usd/build.js) are not ported yet; only the low-level USD readers, writers and USDC/USDZ codecs are in this tree.".into()),
            "undo" => {
                let steps = a.get("steps").filter(|v| truthy(Some(v))).map_or(1.0, |v| num(Some(v)));
                let any = truthy(a.get("any"));
                let mut undone: Vec<Value> = Vec::new();
                let mut i = 0.0;
                while i < steps && i < 1000.0 {
                    let Some(top) = self.model.undo_stack.last() else { break };
                    if !any && !top.label.starts_with("Assistant: ") {
                        if undone.is_empty() {
                            return Err(format!("The last step is the person's (\"{}\"): pass any: true to undo it.", top.label));
                        }
                        break;
                    }
                    undone.push(self.model.undo().map_or(Value::Null, Value::from));
                    i += 1.0;
                }
                Ok(json!({ "undone": undone }))
            }
            "model_save" => {
                if a.get("path").and_then(Value::as_str).is_some_and(|p| !p.is_empty()) {
                    return Err("File paths work only in CadCraft Studio (the desktop app).".into());
                }
                self.saves = self.saves.saturating_add(1);
                self.model.mark_saved();
                Ok(json!({ "saved": self.model.state.get("name"), "unsaved": self.model.dirty() }))
            }
            "model_export" => {
                if a.get("path").and_then(Value::as_str).is_some_and(|p| !p.is_empty()) {
                    return Err("File paths work only in CadCraft Studio (the desktop app).".into());
                }
                let f = string_of(a.get("format"));
                self.exported.push(f.clone());
                Ok(json!({ "exported": f, "downloaded": true }))
            }
            _ => Err(format!("unknown tool {name}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;
    use crate::store::State;

    /// Whole-valued numbers as integers on both sides (the reference writes 175, this port keeps 175.0 in JSON).
    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }
    fn oracle() -> Value {
        serde_json::from_str(include_str!("../tests/data/agents_tools_oracle.json")).unwrap_or(Value::Null)
    }
    fn app_with(state: &Value) -> AgentApp {
        AgentApp::new(Model::new(State::from_value(state.clone())))
    }
    fn id_of(state: &Value, key: &str, pred: impl Fn(&Value) -> bool) -> String {
        arr(state.get(key)).iter().find(|x| pred(x)).and_then(|x| x.get("id")).map(|x| string_of(Some(x))).unwrap_or_default()
    }
    fn call(app: &mut AgentApp, name: &str, args: Value) -> Value {
        app.run(name, &args).unwrap_or_else(|e| panic!("{name}: {e}"))
    }
    fn err_of(app: &mut AgentApp, name: &str, args: Value) -> String {
        match app.run(name, &args) {
            Ok(v) => panic!("{name} was expected to fail, got {v}"),
            Err(e) => e,
        }
    }

    #[test]
    fn tool_defs_match_the_reference() {
        let o = oracle();
        let got = Value::Array(tool_defs().iter().map(ToolDef::j).collect());
        assert_eq!(got, o["defs"]);
    }

    #[test]
    fn new_tools_read_like_the_reference() {
        let o = oracle();
        let reads = o["reads"].as_object().cloned().unwrap_or_default();
        assert!(!reads.is_empty());
        let old_tools = ["app_info", "model_describe", "parts_list", "problems_list", "clash_check", "selection_get", "selection_set"];
        for (key, expected) in reads {
            let (name, args) = match key.split_once(':') {
                Some((n, rest)) => (n.to_string(), serde_json::from_str(rest).unwrap_or_else(|_| json!({}))),
                None => (key.clone(), json!({})),
            };
            if old_tools.contains(&name.as_str()) {
                continue;
            }
            let mut a = app_with(&o["state"]);
            let got = call(&mut a, &name, args);
            assert_eq!(norm(&got), norm(&expected), "{key}");
        }
    }

    #[test]
    fn editing_tools_and_errors_match_the_reference() {
        let o = oracle();
        let st = &o["state"];
        let beam = id_of(st, "members", |m| m.get("type").and_then(Value::as_str) == Some("beam"));
        let ep = id_of(st, "connections", |c| c.get("type").and_then(Value::as_str) == Some("endplate"));
        let bp = id_of(st, "connections", |c| c.get("type").and_then(Value::as_str) == Some("baseplate"));
        let fid = id_of(st, "footings", |_| true);
        let e = &o["edits"];

        let mut a = app_with(st);
        let r = call(&mut a, "member_set", json!({ "id": beam, "rotation": 5, "name": "B new" }));
        assert_eq!(norm(&r), norm(&e["member_set"]), "member_set");

        let mut a = app_with(st);
        let r = call(
            &mut a,
            "framing_panel_add",
            json!({ "kind": "wall", "name": "W2", "material": "lgs", "length": 4000, "height": 2700, "openings": [{ "x": 900, "width": 900, "height": 2100 }] }),
        );
        assert_eq!(norm(&r), norm(&e["framing_panel_add"]["r"]), "framing_panel_add");
        let panels = call(&mut a, "framing_panels", json!({}));
        assert_eq!(norm(&panels), norm(&e["framing_panel_add"]["panels"]), "framing_panels after add");

        let mut a = app_with(st);
        let r = call(
            &mut a,
            "erection_crane_set",
            json!({ "id": "c2", "name": "Crane 2", "x": 6000, "y": 0, "hookHeight": 8000, "chart": [{ "radius": 8, "kg": 3000 }, { "radius": 16, "kg": 1000 }] }),
        );
        assert_eq!(norm(&r), norm(&e["erection_crane_set"]["r"]), "erection_crane_set");
        let described = call(&mut a, "erection_describe", json!({ "limit": 3 }));
        assert_eq!(norm(&described), norm(&e["erection_crane_set"]["described"]), "erection_describe after set");

        let mut a = app_with(st);
        let r = call(&mut a, "erection_crane_set", json!({ "id": "c1", "name": "Crane renamed", "chart": [{ "radius": 12, "kg": 4000 }] }));
        assert_eq!(norm(&r), norm(&e["erection_crane_update"]["r"]), "erection_crane_set updates");

        let mut a = app_with(st);
        let r = call(&mut a, "connection_set", json!({ "ids": [ep], "params": { "tp": 12, "rows": 2, "bogus": 1 } }));
        assert_eq!(norm(&r), norm(&e["connection_set"]), "connection_set");

        let mut a = app_with(st);
        let r = call(&mut a, "connection_delete", json!({ "ids": [ep, bp] }));
        assert_eq!(norm(&r), norm(&e["connection_delete"]), "connection_delete");

        let mut a = app_with(st);
        let r = call(&mut a, "member_delete", json!({ "ids": [beam] }));
        assert_eq!(norm(&r), norm(&e["member_delete"]), "member_delete");

        let mut a = app_with(st);
        let r = call(&mut a, "footing_add", json!({ "x": 10000, "y": 7000, "top": 0, "L": 2000, "B": 2000, "H": 500 }));
        assert_eq!(norm(&r), norm(&e["footing_add"]), "footing_add");

        let mut a = app_with(st);
        let r = call(&mut a, "footing_set", json!({ "id": fid, "H": 650 }));
        assert_eq!(norm(&r), norm(&e["footing_set"]), "footing_set");

        let mut a = app_with(st);
        let r = call(
            &mut a,
            "bolt_add",
            json!({ "bolts": [{ "d": 20, "length": 60, "grade": "A325", "kind": "BOLT", "head": [10, 20, 30], "axis": [0, 0, 1] }] }),
        );
        assert_eq!(norm(&r), norm(&e["bolt_add"]), "bolt_add");

        let mut a = app_with(st);
        assert_eq!(norm(&call(&mut a, "model_save", json!({}))), norm(&e["model_save"]), "model_save");
        let mut a = app_with(st);
        assert_eq!(norm(&call(&mut a, "model_export", json!({ "format": "bom" }))), norm(&e["model_export"]), "model_export");

        // the reference's error messages (the model's own checks and the tools' own)
        let er = &o["errors"];
        let mut a = app_with(st);
        assert_eq!(json!(err_of(&mut a, "connection_get", json!({ "id": "j999" }))), er["connection_get"]);
        let mut a = app_with(st);
        assert_eq!(json!(err_of(&mut a, "member_set", json!({ "id": "m999", "rotation": 1 }))), er["member_set"]);
        let mut a = app_with(st);
        assert_eq!(json!(err_of(&mut a, "connection_set", json!({ "ids": [ep], "params": { "tp": -5 } }))), er["connection_set_bad"]);
        let mut a = app_with(st);
        assert_eq!(json!(err_of(&mut a, "connection_delete", json!({ "ids": ["j999"] }))), er["connection_delete_bad"]);
        let mut a = app_with(st);
        assert_eq!(json!(err_of(&mut a, "member_delete", json!({ "ids": ["m999"] }))), er["member_delete_bad"]);
        let mut a = app_with(st);
        assert_eq!(json!(err_of(&mut a, "footing_set", json!({ "id": "f999", "H": 650 }))), er["footing_set_bad"]);
        let mut a = app_with(st);
        assert_eq!(
            json!(err_of(&mut a, "selection_set", json!({ "refs": [{ "kind": "member", "id": "m999" }] }))),
            er["selection_set_unknown"]
        );
        let mut s = st.clone();
        if let Some(o) = s.as_object_mut() {
            o.remove("foundation");
        }
        let mut a = app_with(&s);
        assert_eq!(json!(err_of(&mut a, "footing_check", json!({}))), er["footing_check_noloads"]["error"]);
    }

    #[test]
    fn unported_dependencies_say_so() {
        let o = oracle();
        let mut a = app_with(&o["state"]);
        for name in ["frame_break", "usd_export"] {
            let e = err_of(&mut a, name, json!({}));
            assert!(e.contains("not ported"), "{name}: {e}");
        }
        let e = err_of(&mut a, "model_save", json!({ "path": "/tmp/x.detailcraft" }));
        assert_eq!(e, "File paths work only in CadCraft Studio (the desktop app).");
    }

    /// `connection_autopilot` (0.8 EG.73): propose and apply in one undo step, the counts and the joints left, and the
    /// refusals when nothing is left to connect. Expected values follow the reference's tool body and the autopilot
    /// oracle (`tests/data/autopilot_oracle.json`).
    #[test]
    fn connection_autopilot_tool() {
        let state = json!({ "members": [
            { "id": "c1", "type": "column", "profile": "W10X49", "start": [0, 0, 0], "end": [0, 0, 4000], "rotation": 0 },
            { "id": "c2", "type": "column", "profile": "W10X49", "start": [6000, 0, 0], "end": [6000, 0, 4000], "rotation": 0 },
            { "id": "b1", "type": "beam", "profile": "W16X26", "start": [0, 0, 4000], "end": [6000, 0, 4000], "rotation": 0 }
        ], "connections": [], "seq": 1 });
        let mut a = app_with(&state);
        let r = a.run("connection_autopilot", &json!({})).unwrap_or(Value::Null);
        assert_eq!(r["startingValues"], json!(true));
        assert_eq!(r["counts"], json!({ "sheartab": 2, "baseplate": 2 }));
        assert_eq!(r["left"], json!([]));
        assert_eq!(r["added"], json!(["j1", "j2", "j3", "j4"]));
        assert_eq!(a.model.state.len_of("connections"), 4);
        assert_eq!(a.model.undo_stack.last().map(|s| s.label.as_str()), Some("Assistant: connection autopilot"));
        // run again: nothing left to add, and the one undo step takes them all back
        assert_eq!(err_of(&mut a, "connection_autopilot", json!({})), "No open joint to connect.");
        a.run("undo", &json!({ "any": true })).unwrap_or(Value::Null);
        assert_eq!(a.model.state.len_of("connections"), 0);

        // one connection proposed, one joint left for the person
        let partial = json!({ "members": [
            { "id": "c1", "type": "column", "profile": "W10X49", "start": [0, 0, 0], "end": [0, 0, 4000], "rotation": 0 },
            { "id": "b1", "type": "beam", "profile": "NOPE", "start": [0, 0, 4000], "end": [3000, 0, 4000], "rotation": 0 }
        ], "connections": [], "seq": 1 });
        let mut a2 = app_with(&partial);
        let r2 = a2.run("connection_autopilot", &json!({})).unwrap_or(Value::Null);
        assert_eq!(r2["counts"], json!({ "baseplate": 1 }));
        assert_eq!(r2["left"], json!([{ "about": "b1", "reason": "no-profile" }]));
        assert_eq!(r2["added"], json!(["j1"]));
        assert_eq!(
            err_of(&mut a2, "connection_autopilot", json!({})),
            "No open joint to connect (1 left for the person: see problems_list)."
        );

        // nothing can be sized: the refusal names how many joints were left
        let nothing = json!({ "members": [
            { "id": "c1", "type": "column", "profile": "NOPE", "start": [0, 0, 0], "end": [0, 0, 4000], "rotation": 0 },
            { "id": "b1", "type": "beam", "profile": "NOPE", "start": [0, 0, 4000], "end": [3000, 0, 4000], "rotation": 0 }
        ], "connections": [], "seq": 1 });
        let mut a3 = app_with(&nothing);
        assert_eq!(
            err_of(&mut a3, "connection_autopilot", json!({})),
            "No open joint to connect (2 left for the person: see problems_list)."
        );
        assert_eq!(a3.model.state.len_of("connections"), 0);
    }
}
