//! cam.js — PartCraft's Manufacture workspace kernel (DOM-free), the study model slice (PAR-003): the setup (stock,
//! work origin, tool axis), the machine frame, the operation table and the study saved in `part.studies.manufacture`,
//! with every untrusted reader (`readSetup`, `readParams`, `readStudy`, `readPosts`, …).
//!
//!   study {version:1, setup, tools:[tool], ops:[op], posts:[{id, text}]}
//!   setup {axis +x|-x|+y|-y|+z|-z (the world axis that becomes machine +Z; default +y = PartCraft's up),
//!          origin stock-top-min|stock-top-centre|stock-bottom-min|stock-bottom-centre|model-top-centre|model-origin,
//!          stock {kind box|cylinder, mode offset|fixed, side, top, bottom (offsets, mm), size [x,y,z], r, margin, thickness},
//!          material (cam-tools MATERIALS key), machine {post fanuc|grbl|linuxcnc|heidenhain|custom:id, preset, maxRpm,
//!          rapid, toolChange, kin, rotaryIn, tcp, pivot, tiltMax, [def], [at]}, program, coolant flood|mist|off}
//!   op    {id, type, name, tool, suppressed, geo {faces, edges, [sketch], [sides], [lines]}, params, orient, [restOf], [side], [lines]}
//!
//! The operation families (`OP_GROUPS`): mill (3 axes, may be given a tilted tool direction), multi (the rotary axes
//! move while cutting), turn (lathe), probe, manual (the person's own G-code lines). `OP_PARAMS` holds each type's
//! [min, max, default] numbers, choices (first = default) and flags; `readParams` reads a saved params object back.
//!
//! Slice PAR-003 (PartCraft ws-manufacture 3/6) ports the study model of cam.js: `AXES`, `ORIGINS`, `POSTS`,
//! `OP_TYPES`, `OP_GROUPS`, `OP_PARAMS`, `newSetup`, `newStudy`, `newOp`, `defaultParams`, `cleanManualLines`,
//! `manualNotRead`, `readPosts`, `readSketchGeo`, `readBlendLines`, `readSides`, `readOrient`, `readTwoSides`,
//! `readSetup`, `readParams`, `patternRefusal`, `effectiveSetup`, `readStudy` and `originLabel`, with the leaf helpers
//! they need (`cam-postdef`'s `parsePost`, `cam-machlib`'s `readMachineDef`, `cam-materials`'s `readMaterial`,
//! `cam-pattern`'s `cleanPattern`, `cam-fixtures`'s `readFixtures`, `cam-tabs`'s `cleanTabAt`, `cam-lead`'s
//! `LEAD_KINDS`, `cam-machines`, `cam-kin`, `cam-fmt`, `cam-origins`). `part.rs` now registers the `manufacture`
//! study reader (`readStudy`). Spec gap: `newOp`'s generated id is a counter (`o1`, `o2` …) where the JS appends
//! `Math.random().toString(36)`; a table lookup on a plain object in the JS also accepts `Object.prototype` names
//! (`toString`, `constructor`), which the Rust tables answer as unknown (as the other CAM modules do).
//! Slice PAR-005 (5/6) adds the side/pin helpers of `cam.js`: `sideLimits`, `turnLine`, `pinDiaOf`, `proposePins`,
//! `pinTwin`, `pinProblem` and `pinsMissingTwin` over a model value (`model.box`, `model.stock0`; `pinProblem` takes
//! the model's `heightAt` as a callback). Remaining for slice 6/6: `machineModel` and its model queries (`stockLoop`,
//! `circum`, `arcThrough`, `snapLoop`, `chainLine`/`chainOpen`, `edgePrims`, `faceLoops`, `cylinderInfo`, `holes`,
//! `edgeLoop`; they need the rest of `cam-offset.js`, `cam-blend.js` `edgePath`, `cam-2d.js` `sheetOf` and `brep.js`
//! `findFace`/`findEdge`), the rest of the leaf modules (`cam-lead.js` is complete since PAR-005, `cam-tabs.js` too;
//! `cam-materials.js`, `cam-machlib.js` and `cam-fixtures.js` have their file/storage/solid halves open), `cam-paths.js`,
//! and the workspace panels and Manufacture commands.

use crate::cam_fixtures::read_fixtures;
use crate::cam_kin::{IDENTITY, KINEMATICS, is_tilted};
use crate::cam_lead::LEAD_KINDS;
use crate::cam_machines::machine_by_id;
use crate::cam_machlib::read_machine_def;
use crate::cam_materials::read_material;
use crate::cam_origins::origin_known;
use crate::cam_pattern::clean_pattern;
use crate::cam_postdef::parse_post;
use crate::cam_tabs::clean_tab_at;
use crate::cam_tools::{MATERIALS, read_tool, starter_library};
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::re;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};

/// The study version this build reads and writes.
pub const STUDY_VERSION: f64 = 1.0;
/// Limits of the study's own posts: count and text length.
pub const POST_MAX_COUNT: usize = 20;
pub const POST_MAX_TEXT: usize = 60_000;
/// Limits of a manual step's text: lines and characters each.
pub const MANUAL_MAX_LINES: usize = 40;
pub const MANUAL_MAX_CHARS: usize = 120;

/// `AXES`: the six world axes that can become machine +Z, in the UI's order (key → frame).
pub const AXIS_KEYS: [&str; 6] = ["+y", "-y", "+z", "-z", "+x", "-x"];
/// The label key of each axis.
pub fn axis_label(key: &str) -> Option<String> {
    let k = match key {
        "+y" => "mfg.axis.py",
        "-y" => "mfg.axis.ny",
        "+z" => "mfg.axis.pz",
        "-z" => "mfg.axis.nz",
        "+x" => "mfg.axis.px",
        "-x" => "mfg.axis.nx",
        _ => return None,
    };
    Some(t(k, &[]))
}
/// `AXES[key]`: x, y, z unit vectors of the work frame in world coordinates.
pub fn axis_frame(key: &str) -> Option<([f64; 3], [f64; 3], [f64; 3])> {
    match key {
        "+y" => Some(([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0])),
        "-y" => Some(([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0])),
        "+z" => Some(([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0])),
        "-z" => Some(([1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0])),
        "+x" => Some(([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0])),
        "-x" => Some(([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0])),
        _ => None,
    }
}
/// `AXES` as the UI reads it (label evaluated now).
pub fn axes_json() -> Value {
    let mut out = jv::obj(vec![]);
    for key in AXIS_KEYS {
        let (x, y, z) = axis_frame(key).unwrap_or(([0.0; 3], [0.0; 3], [0.0; 3]));
        let v = jv::obj(vec![
            ("x", jv::nums(&x)),
            ("y", jv::nums(&y)),
            ("z", jv::nums(&z)),
            ("label", axis_label(key).unwrap_or_default().into()),
        ]);
        jv::set(&mut out, key, v);
    }
    out
}

/// `originLabel(key)`: the UI label of a work origin (ORIGINS keeps the English the G-code comments carry).
pub fn origin_label(key: &str) -> String {
    let k = match key {
        "stock-top-min" => "mfg.origin.top_min",
        "stock-top-centre" => "mfg.origin.top_centre",
        "stock-bottom-min" => "mfg.origin.bottom_min",
        "stock-bottom-centre" => "mfg.origin.bottom_centre",
        "model-top-centre" => "mfg.origin.model_top_centre",
        "model-origin" => "mfg.origin.model_origin",
        _ => return key.to_string(),
    };
    t(k, &[])
}

/// `POSTS`: the post names a study's machine may choose.
pub fn post_label(name: &str) -> Option<String> {
    match name {
        "fanuc" => Some(t("mfg.post.fanuc", &[])),
        "grbl" => Some("GRBL (.nc)".to_string()),
        "linuxcnc" => Some("LinuxCNC (.ngc)".to_string()),
        "heidenhain" => Some("Conversational, Heidenhain-style (.h)".to_string()),
        "fanuc-lathe" => Some(t("mfg.post.fanuc_lathe", &[])),
        "linuxcnc-lathe" => Some("LinuxCNC lathe (.ngc)".to_string()),
        _ => None,
    }
}
/// `POSTS` as the UI reads it.
pub fn posts_json() -> Value {
    let mut out = jv::obj(vec![]);
    for k in ["fanuc", "grbl", "linuxcnc", "heidenhain", "fanuc-lathe", "linuxcnc-lathe"] {
        jv::set(&mut out, k, post_label(k).unwrap_or_default().into());
    }
    out
}
/// `POSTS[j.machine?.post] || /^custom:[A-Za-z0-9_-]{1,40}$/.test(...)`.
fn post_ok(s: &str) -> bool {
    post_label(s).is_some()
        || s.strip_prefix("custom:")
            .is_some_and(|id| !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
}

/// `OP_TYPES`: every operation type, in table order.
pub const OP_TYPE_KEYS: [&str; 22] = [
    "face",
    "pocket",
    "adaptive",
    "contour",
    "drill",
    "chamfer",
    "parallel",
    "scallop",
    "blend",
    "rough3d",
    "rest3d",
    "five",
    "rotary",
    "turnface",
    "turnrough",
    "turnfinish",
    "turngroove",
    "turnpart",
    "turnthread",
    "turndrill",
    "probe",
    "manual",
];
/// `OP_TYPES[type]`: the translated label of an operation type.
pub fn op_type_label(ty: &str) -> Option<String> {
    if !OP_TYPE_KEYS.contains(&ty) {
        return None;
    }
    Some(t(&format!("mfg.op.{ty}"), &[]))
}
/// `OP_GROUPS[type]`: the family of an operation type.
pub fn op_group(ty: &str) -> Option<&'static str> {
    Some(match ty {
        "face" | "pocket" | "adaptive" | "contour" | "drill" | "chamfer" | "parallel" | "scallop" | "blend" | "rough3d" | "rest3d" => {
            "mill"
        }
        "five" | "rotary" => "multi",
        "turnface" | "turnrough" | "turnfinish" | "turngroove" | "turnpart" | "turnthread" | "turndrill" => "turn",
        "probe" => "probe",
        "manual" => "manual",
        _ => return None,
    })
}
/// `canTilt(type)`: true for the 3-axis milling operations, which may be given a tilted tool direction.
pub fn can_tilt(ty: &str) -> bool {
    op_group(ty) == Some("mill")
}

/// A parameter spec: a number `[lo, hi, default]`, a choice (first = default), a flag, or `[null]`.
#[derive(Clone, Copy, Debug)]
pub enum Spec {
    Num(f64, f64, f64),
    Choice(&'static [&'static str]),
    Flag(bool),
    One,
}

use Spec::{Choice, Flag, Num, One};
const H: [(&str, Spec); 6] = [
    ("clearance", Num(0.0, 500.0, 10.0)),
    ("retract", Num(0.0, 500.0, 5.0)),
    ("feedHeight", Num(0.1, 100.0, 1.0)),
    ("top", One),
    ("bottom", One),
    ("bottomOff", Num(-200.0, 200.0, 0.0)),
];
const HF: [(&str, Spec); 3] = [("clearance", Num(0.0, 500.0, 10.0)), ("retract", Num(0.0, 500.0, 5.0)), ("bottom", One)];

/// `OP_PARAMS[type]`: the operation parameters of a type, in table order (None for an unknown type).
pub fn op_params(ty: &str) -> Option<&'static [(&'static str, Spec)]> {
    fn cat(a: &[(&'static str, Spec)], b: &[(&'static str, Spec)]) -> Vec<(&'static str, Spec)> {
        let mut v = a.to_vec();
        v.extend_from_slice(b);
        v
    }
    let table: &'static [(&'static str, Spec)] = match ty {
        "manual" => &[],
        "face" => Box::leak(
            cat(
                &H,
                &[
                    ("stepover", Num(0.05, 1.0, 0.75)),
                    ("stepdown", Num(0.05, 50.0, 2.0)),
                    ("overhang", Num(0.0, 100.0, 2.0)),
                    ("direction", Choice(&["x", "y", "long"])),
                ],
            )
            .into_boxed_slice(),
        ),
        "pocket" => Box::leak(
            cat(
                &H,
                &[
                    ("stepover", Num(0.05, 0.5, 0.4)),
                    ("stepdown", Num(0.05, 100.0, 2.0)),
                    ("leave", Num(0.0, 20.0, 0.0)),
                    ("leaveAxial", Num(0.0, 20.0, 0.0)),
                    ("finish", Flag(false)),
                    ("entry", Choice(&["helix", "ramp", "plunge"])),
                    ("rampAngle", Num(0.5, 45.0, 3.0)),
                    ("helixR", Num(0.05, 2.0, 0.4)),
                    ("breakthrough", Num(0.0, 20.0, 1.0)),
                    ("reliefs", Choice(&["none", "dogbone", "tbone"])),
                    ("tside", Choice(&["long", "short"])),
                    ("pattern", Choice(&["offset", "raster"])),
                    ("angle", Num(-180.0, 180.0, 0.0)),
                ],
            )
            .into_boxed_slice(),
        ),
        "adaptive" => Box::leak(
            cat(
                &H,
                &[
                    ("engagement", Num(0.05, 0.45, 0.15)),
                    ("stepdown", Num(0.05, 100.0, 6.0)),
                    ("leave", Num(0.0, 20.0, 0.0)),
                    ("leaveAxial", Num(0.0, 20.0, 0.0)),
                    ("helixR", Num(0.05, 1.0, 0.25)),
                    ("rampAngle", Num(0.5, 45.0, 2.0)),
                    ("breakthrough", Num(0.0, 20.0, 1.0)),
                ],
            )
            .into_boxed_slice(),
        ),
        "contour" => Box::leak(
            cat(
                &H,
                &[
                    ("side", Choice(&["auto", "outside", "inside", "on"])),
                    ("stepdown", Num(0.05, 100.0, 2.0)),
                    ("leave", Num(0.0, 20.0, 0.0)),
                    ("climb", Flag(true)),
                    ("lead", Num(0.0, 5.0, 0.5)),
                    ("tabs", Num(0.0, 32.0, 0.0)),
                    ("tabWidth", Num(0.5, 100.0, 6.0)),
                    ("tabHeight", Num(0.1, 100.0, 2.0)),
                    ("breakthrough", Num(0.0, 20.0, 1.0)),
                    ("holes", Flag(false)),
                    ("ramp", Flag(false)),
                    ("rampAngle", Num(0.5, 45.0, 3.0)),
                    ("reliefs", Choice(&["none", "dogbone", "tbone"])),
                    ("tside", Choice(&["long", "short"])),
                    ("openSide", Choice(&["left", "right", "on"])),
                    ("reverse", Flag(false)),
                    ("steady", Flag(false)),
                ],
            )
            .into_boxed_slice(),
        ),
        "drill" => Box::leak(
            cat(
                &H,
                &[
                    ("cycle", Choice(&["peck", "drill", "chipbreak"])),
                    ("peck", Num(0.05, 100.0, 3.0)),
                    ("rPlane", Num(0.1, 100.0, 2.0)),
                    ("breakthrough", Num(0.0, 20.0, 1.0)),
                    ("fullDiameter", Flag(true)),
                    ("diameter", Num(0.0, 250.0, 0.0)),
                ],
            )
            .into_boxed_slice(),
        ),
        "chamfer" => Box::leak(
            cat(&H, &[("width", Num(0.05, 20.0, 0.5)), ("tipOffset", Num(0.0, 20.0, 0.5)), ("holes", Flag(true))]).into_boxed_slice(),
        ),
        "parallel" => Box::leak(
            cat(
                &HF,
                &[
                    ("stepover", Num(0.005, 0.5, 0.1)),
                    ("tolerance", Num(0.001, 1.0, 0.01)),
                    ("angle", Num(0.0, 180.0, 0.0)),
                    ("leave", Num(0.0, 20.0, 0.0)),
                    ("zigzag", Flag(true)),
                    ("slopeFrom", Num(0.0, 90.0, 0.0)),
                    ("slopeTo", Num(0.0, 90.0, 90.0)),
                ],
            )
            .into_boxed_slice(),
        ),
        "scallop" => Box::leak(
            cat(
                &HF,
                &[
                    ("height", Num(0.001, 1.0, 0.02)),
                    ("tolerance", Num(0.001, 1.0, 0.01)),
                    ("leave", Num(0.0, 20.0, 0.0)),
                    ("from", Choice(&["edge", "top"])),
                    ("climb", Flag(true)),
                    ("slopeFrom", Num(0.0, 90.0, 0.0)),
                    ("slopeTo", Num(0.0, 90.0, 90.0)),
                ],
            )
            .into_boxed_slice(),
        ),
        "blend" => Box::leak(
            cat(
                &HF,
                &[
                    ("stepover", Num(0.005, 0.5, 0.1)),
                    ("tolerance", Num(0.001, 1.0, 0.01)),
                    ("leave", Num(0.0, 20.0, 0.0)),
                    ("zigzag", Flag(true)),
                    ("along", Flag(true)),
                ],
            )
            .into_boxed_slice(),
        ),
        "rough3d" => Box::leak(
            cat(
                &HF,
                &[
                    ("feedHeight", Num(0.1, 100.0, 1.0)),
                    ("stepover", Num(0.05, 0.9, 0.5)),
                    ("stepdown", Num(0.05, 100.0, 2.0)),
                    ("leave", Num(0.0, 20.0, 0.5)),
                    ("rampAngle", Num(0.5, 45.0, 3.0)),
                    ("minStock", Num(0.0, 20.0, 0.05)),
                    ("flats", Flag(true)),
                ],
            )
            .into_boxed_slice(),
        ),
        "rest3d" => Box::leak(
            cat(
                &HF,
                &[
                    ("feedHeight", Num(0.1, 100.0, 1.0)),
                    ("stepover", Num(0.05, 0.9, 0.4)),
                    ("stepdown", Num(0.05, 100.0, 1.0)),
                    ("leave", Num(0.0, 20.0, 0.5)),
                    ("rampAngle", Num(0.5, 45.0, 3.0)),
                    ("minStock", Num(0.01, 20.0, 0.5)),
                    ("flats", Flag(true)),
                ],
            )
            .into_boxed_slice(),
        ),
        "five" => Box::leak(
            cat(
                &HF,
                &[
                    ("stepover", Num(0.005, 0.5, 0.1)),
                    ("tolerance", Num(0.001, 1.0, 0.01)),
                    ("angle", Num(0.0, 180.0, 0.0)),
                    ("leave", Num(0.0, 20.0, 0.0)),
                    ("zigzag", Flag(true)),
                    ("lean", Num(0.0, 45.0, 10.0)),
                    ("towardNormal", Num(0.0, 1.0, 1.0)),
                    ("maxTilt", Num(0.0, 90.0, 30.0)),
                ],
            )
            .into_boxed_slice(),
        ),
        "rotary" => &[
            ("clearance", Num(0.0, 500.0, 10.0)),
            ("stepover", Num(0.005, 0.5, 0.1)),
            ("tolerance", Num(0.001, 1.0, 0.01)),
            ("leave", Num(0.0, 20.0, 0.0)),
            ("pattern", Choice(&["along", "around"])),
            ("zigzag", Flag(true)),
            ("axisY", One),
            ("axisZ", One),
            ("xFrom", One),
            ("xTo", One),
            ("angleFrom", Num(-3600.0, 3600.0, 0.0)),
            ("angleTo", Num(-3600.0, 3600.0, 360.0)),
        ],
        "turnface" => &[
            ("clearance", Num(0.1, 100.0, 2.0)),
            ("stepdown", Num(0.05, 10.0, 1.0)),
            ("leave", Num(0.0, 5.0, 0.0)),
            ("past", Num(0.0, 5.0, 0.5)),
        ],
        "turnrough" => &[
            ("clearance", Num(0.1, 100.0, 2.0)),
            ("depth", Num(0.05, 20.0, 1.5)),
            ("leave", Num(0.0, 5.0, 0.3)),
            ("stopZ", One),
            ("pullout", Num(0.0, 5.0, 0.5)),
        ],
        "turnfinish" => &[
            ("clearance", Num(0.1, 100.0, 2.0)),
            ("leave", Num(0.0, 5.0, 0.0)),
            ("stopZ", One),
            ("tolerance", Num(0.001, 1.0, 0.01)),
            ("feedFactor", Num(0.1, 1.0, 0.5)),
        ],
        "turngroove" => &[
            ("clearance", Num(0.1, 100.0, 2.0)),
            ("zFrom", One),
            ("zTo", One),
            ("stepover", Num(0.1, 1.0, 0.8)),
            ("minDepth", Num(0.01, 20.0, 0.5)),
            ("leave", Num(0.0, 5.0, 0.0)),
            ("peck", Num(0.0, 50.0, 0.0)),
        ],
        "turnpart" => &[("clearance", Num(0.1, 100.0, 2.0)), ("z", One), ("past", Num(0.0, 5.0, 0.5)), ("peck", Num(0.0, 50.0, 2.0))],
        "turnthread" => &[
            ("clearance", Num(0.1, 100.0, 2.0)),
            ("diameter", Num(0.5, 2000.0, 20.0)),
            ("pitch", Num(0.05, 50.0, 1.5)),
            ("depth", Num(0.0, 50.0, 0.0)),
            ("passes", Num(1.0, 100.0, 6.0)),
            ("spring", Num(0.0, 10.0, 1.0)),
            ("zStart", One),
            ("length", Num(0.1, 2000.0, 15.0)),
        ],
        "turndrill" => &[("clearance", Num(0.1, 100.0, 2.0)), ("depth", Num(0.1, 2000.0, 10.0)), ("peck", Num(0.0, 100.0, 3.0))],
        "probe" => &[
            ("clearance", Num(0.0, 500.0, 10.0)),
            ("retract", Num(0.0, 500.0, 5.0)),
            ("action", Choice(&["set", "measure"])),
            ("approach", Num(0.5, 100.0, 5.0)),
            ("over", Num(0.5, 100.0, 5.0)),
            ("depth", Num(0.5, 200.0, 5.0)),
        ],
        _ => return None,
    };
    Some(table)
}

/// `OP_PARAMS[type]` as JSON: arrays for numbers/choices, booleans for flags, `[null]` for an optional number.
pub fn spec_json(spec: &Spec) -> Value {
    match spec {
        Num(a, b, d) => jv::nums(&[*a, *b, *d]),
        Choice(list) => jv::strs(list),
        Flag(b) => Value::Bool(*b),
        One => Value::Array(vec![Value::Null]),
    }
}
/// `OP_PARAMS` as the UI reads it.
pub fn op_params_json(ty: &str) -> Option<Value> {
    let spec = op_params(ty)?;
    let mut out = jv::obj(vec![]);
    for (k, sp) in spec {
        jv::set(&mut out, k, spec_json(sp));
    }
    Some(out)
}
/// `OP_TYPES` as the UI reads it.
pub fn op_types_json() -> Value {
    let mut out = jv::obj(vec![]);
    for ty in OP_TYPE_KEYS {
        jv::set(&mut out, ty, op_type_label(ty).unwrap_or_default().into());
    }
    out
}
/// `OP_GROUPS` as the UI reads it.
pub fn op_groups_json() -> Value {
    let mut out = jv::obj(vec![]);
    for ty in OP_TYPE_KEYS {
        jv::set(&mut out, ty, op_group(ty).unwrap_or_default().into());
    }
    out
}
/// `ORIGINS` as the UI reads it.
pub fn origins_json() -> Value {
    let mut out = jv::obj(vec![]);
    for (k, v) in crate::cam_origins::ORIGINS {
        jv::set(&mut out, k, v.into());
    }
    out
}

/// The orders a Drill operation can visit its holes in; the first is the default and is not written.
pub const HOLE_ORDERS: [&str; 4] = ["near", "x", "y", "picked"];
/// The side of each outline picked on the solid (a list beside the edge picks): '' = automatic.
pub const OUTLINE_SIDES: [&str; 6] = ["", "outside", "inside", "on", "left", "right"];

/// `defaultParams(type)`: the type's parameter defaults.
pub fn default_params(ty: &str) -> Value {
    let mut out = jv::obj(vec![]);
    for (k, spec) in op_params(ty).unwrap_or(&[]) {
        let v = match spec {
            Flag(b) => Value::Bool(*b),
            One => Value::Null,
            Choice(list) => Value::String(list[0].to_string()),
            Num(_, _, d) => jv::num(*d),
        };
        jv::set(&mut out, k, v);
    }
    out
}

fn clean(v: Option<&Value>) -> String {
    js::text(v, 80)
}
fn is_num(v: Option<&Value>) -> bool {
    jv::as_num(v).is_some_and(f64::is_finite)
}
fn range_err(what: &str) -> String {
    t("mfg.study.range", &[("what", F::S(what.to_string()))])
}
fn num_in(v: Option<&Value>, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    match v.and_then(|x| jv::as_num(Some(x))) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => Ok(x),
        _ => Err(range_err(what)),
    }
}
fn nullish_or(j: &Value, k: &str, default: Value) -> Value {
    match j.get(k) {
        None | Some(Value::Null) => default,
        Some(v) => v.clone(),
    }
}
/// `m[key]` / `st[key]` for an object (None when absent).
fn get_str<'a>(v: Option<&'a Value>, key: &str) -> Option<&'a str> {
    v.and_then(|x| x.get(key)).and_then(Value::as_str)
}
/// A field of `j` that is present and not null: `j[k] ?? default` then `numIn`.
fn field_num(j: Option<&Value>, key: &str, def: f64, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    match j.and_then(|x| x.get(key)) {
        None | Some(Value::Null) => Ok(def),
        Some(v) => num_in(Some(v), lo, hi, what),
    }
}

/// `newSetup()`: the first setup of a study.
pub fn new_setup() -> Value {
    jv::obj(vec![
        ("axis", "+y".into()),
        ("origin", "stock-top-min".into()),
        (
            "stock",
            jv::obj(vec![
                ("kind", "box".into()),
                ("mode", "offset".into()),
                ("side", jv::num(2.0)),
                ("top", jv::num(1.0)),
                ("bottom", jv::num(0.0)),
                ("size", jv::nums(&[100.0, 100.0, 30.0])),
                ("r", jv::num(50.0)),
                ("margin", jv::num(10.0)),
                ("thickness", jv::num(6.0)),
            ]),
        ),
        ("material", "aluminum".into()),
        (
            "machine",
            jv::obj(vec![
                ("post", "grbl".into()),
                ("preset", "".into()),
                ("maxRpm", jv::num(24000.0)),
                ("rapid", jv::num(5000.0)),
                ("toolChange", jv::num(15.0)),
                ("kin", "none".into()),
                ("rotaryIn", "table".into()),
                ("tcp", false.into()),
                ("pivot", jv::nums(&[0.0, 0.0, 0.0])),
                ("tiltMax", jv::num(110.0)),
            ]),
        ),
        ("program", jv::num(1001.0)),
        ("coolant", "flood".into()),
    ])
}

/// `newStudy()`: a new study with the starter tool library.
pub fn new_study() -> Value {
    jv::obj(vec![
        ("version", jv::num(STUDY_VERSION)),
        ("setup", new_setup()),
        ("tools", Value::Array(starter_library())),
        ("ops", Value::Array(vec![])),
        ("posts", Value::Array(vec![])),
    ])
}

static OP_SEQ: AtomicU64 = AtomicU64::new(0);

/// JS object spread: copy the own enumerable keys of `src` into `dst`.
fn spread_into(dst: &mut Value, src: &Value) {
    if let Some(o) = src.as_object() {
        for (k, v) in o {
            jv::set(dst, k, v.clone());
        }
    } else if let Some(a) = src.as_array() {
        for (i, v) in a.iter().enumerate() {
            jv::set(dst, &i.to_string(), v.clone());
        }
    } else if let Some(s) = src.as_str() {
        for (i, c) in s.chars().enumerate() {
            jv::set(dst, &i.to_string(), c.to_string().into());
        }
    }
}

/// `newOp(type, props)`: a new operation with the type's defaults; `props` overrides fields.
pub fn new_op(ty: &str, props: Option<&Value>) -> Result<Value, String> {
    let Some(_) = op_params(ty) else { return Err(t("mfg.op.unknown", &[])) };
    let p = props.filter(|v| v.is_object() || v.is_array());
    let pget = |k: &str| p.and_then(|x| x.get(k));
    let id = match pget("id").filter(|v| jv::truthy(Some(v))) {
        Some(v) => v.clone(),
        None => Value::String(format!("o{}", OP_SEQ.fetch_add(1, Ordering::Relaxed))),
    };
    let name = match pget("name").filter(|v| jv::truthy(Some(v))) {
        Some(v) => v.clone(),
        None => Value::String(op_type_label(ty).unwrap_or_default()),
    };
    let tool = match pget("tool").filter(|v| jv::truthy(Some(v))) {
        Some(v) => v.clone(),
        None => Value::Null,
    };
    let mut geo = jv::obj(vec![("faces", Value::Array(vec![])), ("edges", Value::Array(vec![]))]);
    if let Some(g) = pget("geo").filter(|v| jv::truthy(Some(v))) {
        spread_into(&mut geo, g);
    }
    let mut params = default_params(ty);
    if let Some(pp) = pget("params").filter(|v| jv::truthy(Some(v))) {
        spread_into(&mut params, pp);
    }
    let orient = match pget("orient").filter(|v| jv::truthy(Some(v))) {
        Some(o) => read_orient(Some(o))?,
        None => Value::Null,
    };
    let mut out = jv::obj(vec![
        ("id", id),
        ("type", ty.into()),
        ("name", name),
        ("tool", tool),
        ("suppressed", Value::Bool(false)),
        ("geo", geo),
        ("params", params),
        ("orient", orient),
    ]);
    if get_str(p, "side") == Some("b") {
        jv::set(&mut out, "side", "b".into());
    }
    if let Some(r) = pget("restOf").filter(|v| jv::truthy(Some(v))) {
        jv::set(&mut out, "restOf", r.clone());
    }
    if ty == "manual" {
        let lines = clean_manual_lines(pget("lines"));
        jv::set(&mut out, "lines", lines);
    }
    Ok(out)
}

/// `cleanManualLines(input)`: at most 40 lines of 120 characters, controls taken out (a tab is a space), trailing
/// empty lines dropped.
pub fn clean_manual_lines(input: Option<&Value>) -> Value {
    let list: Vec<Value> = match input {
        Some(Value::Array(a)) => a.clone(),
        other => {
            let raw = js::str_of(other);
            let mut out = Vec::new();
            let mut cur = String::new();
            let mut it = raw.chars().peekable();
            while let Some(c) = it.next() {
                if c == '\r' {
                    if it.peek() == Some(&'\n') {
                        it.next();
                    }
                    out.push(Value::String(std::mem::take(&mut cur)));
                } else if c == '\n' {
                    out.push(Value::String(std::mem::take(&mut cur)));
                } else {
                    cur.push(c);
                }
            }
            out.push(Value::String(cur));
            out
        }
    };
    let mut out: Vec<Value> = Vec::new();
    for l in list.into_iter().take(1000) {
        let raw = js::str_of(Some(&l));
        let mut cleaned = String::new();
        for c in raw.chars() {
            let c = if c == '\t' { ' ' } else { c };
            if c <= '\u{1f}' || ('\u{7f}'..='\u{9f}').contains(&c) || c == '\u{2028}' || c == '\u{2029}' {
                continue;
            }
            cleaned.push(c);
        }
        let taken: String = cleaned.chars().take(MANUAL_MAX_CHARS).collect();
        out.push(Value::String(cc_cad::js::trim_end(&taken).to_string()));
        if out.len() >= MANUAL_MAX_LINES {
            break;
        }
    }
    while out.last().and_then(Value::as_str).is_some_and(str::is_empty) {
        out.pop();
    }
    Value::Array(out)
}

fn ws_prefix(s: &str) -> (usize, usize) {
    let mut count = 0usize;
    let mut bytes = 0usize;
    for c in s.chars() {
        if js::is_ws(c) {
            count += 1;
            bytes += c.len_utf8();
        } else {
            break;
        }
    }
    (count, bytes)
}

fn strip_parens(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('(')
            && let Some(close) = after.find(')')
        {
            out.push(' ');
            rest = &after[close + 1..];
            continue;
        }
        let c = rest.chars().next().unwrap_or('\0');
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

fn motion_word(cs: &[char], i: usize) -> bool {
    let prev_alpha = i > 0 && cs[i - 1].is_ascii_uppercase();
    if prev_alpha {
        return false;
    }
    let not_after = |j: usize| cs.get(j).is_none_or(|c| !c.is_ascii_digit() && *c != '.');
    match cs[i] {
        'G' => {
            let mut zeros = 0usize;
            while cs.get(i + 1 + zeros) == Some(&'0') {
                zeros += 1;
            }
            if zeros >= 1 && not_after(i + 1 + zeros) {
                return true;
            }
            if cs.get(i + 1 + zeros).is_some_and(|c| ('1'..='3').contains(c)) && not_after(i + 2 + zeros) {
                return true;
            }
            false
        }
        'M' => {
            let mut zeros = 0usize;
            while cs.get(i + 1 + zeros) == Some(&'0') {
                zeros += 1;
            }
            if cs.get(i + 1 + zeros).is_some_and(|c| ('3'..='6').contains(c)) && not_after(i + 2 + zeros) { true } else { false }
        }
        'T' | 'S' => {
            let mut j = i + 1;
            while cs.get(j) == Some(&' ') {
                j += 1;
            }
            if cs.get(j).is_some_and(|c| *c == '+' || *c == '-') {
                j += 1;
            }
            cs.get(j).is_some_and(|c| c.is_ascii_digit())
        }
        _ => false,
    }
}

fn line_starts_lc(s: &str) -> bool {
    let (_, bytes) = ws_prefix(s);
    let t = &s[bytes..];
    if let Some(rest) = t.strip_prefix("TOOL CALL")
        && rest.chars().next().is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
    {
        return true;
    }
    for cand in ["L", "C", "CC"] {
        if let Some(after) = t.strip_prefix(cand) {
            let (cnt, b) = ws_prefix(after);
            if cnt == 0 {
                continue;
            }
            let mut r = &after[b..];
            if let Some(x) = r.strip_prefix('I') {
                r = x;
            }
            if r.chars().next().is_some_and(|c| matches!(c, 'X' | 'Y' | 'Z')) {
                return true;
            }
        }
    }
    false
}

/// `manualNotRead(lines)`: true when a line holds a motion, tool change or spindle word (the simulation and the time do
/// not read it, and the panel says so).
pub fn manual_not_read(lines: &[Value]) -> bool {
    lines.iter().any(|raw| {
        let s0 = js::string_of(Some(raw));
        let s1 = strip_parens(&s0);
        let s2 = s1.split(';').next().unwrap_or("");
        let s = js::upper(s2);
        let cs: Vec<char> = s.chars().collect();
        if (0..cs.len()).any(|i| motion_word(&cs, i)) {
            return true;
        }
        line_starts_lc(&s)
    })
}

/// `readPosts(list)`: the study's own posts `[{id, text}]` from untrusted data — ids unique, every text parses.
pub fn read_posts(list: Option<&Value>) -> Result<Value, String> {
    let Some(list) = list.filter(|v| !v.is_null()) else { return Ok(Value::Array(vec![])) };
    let Some(arr) = list.as_array().filter(|a| a.len() <= POST_MAX_COUNT) else {
        return Err(t("mfg.study.post_list", &[]));
    };
    let id_ok = |s: &str| !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::with_capacity(arr.len());
    for p in arr {
        let id = p.get("id").and_then(Value::as_str).filter(|s| id_ok(s)).filter(|s| !seen.contains(&s.to_string()));
        let Some(id) = id.filter(|_| jv::truthy(Some(p))) else { return Err(t("mfg.study.post_id", &[])) };
        seen.push(id.to_string());
        let text = p.get("text").and_then(Value::as_str).filter(|s| js::len16(s) <= POST_MAX_TEXT);
        let Some(text) = text else { return Err(t("mfg.study.post_text", &[])) };
        if let Err(e) = parse_post(text) {
            let line = if e.line != 0 { e.line } else { 1 };
            return Err(t("mfg.study.post_bad", &[("id", F::S(id.to_string())), ("line", F::N(line as f64)), ("error", F::S(e.message))]));
        }
        out.push(jv::obj(vec![("id", id.into()), ("text", text.into())]));
    }
    Ok(Value::Array(out))
}

// ---------------------------------------------------------------- reading untrusted studies

/// `readAt(a, what)`: a 3-number point with |v| < 1e7.
fn read_at(a: Option<&Value>, what: &str) -> Result<Value, String> {
    let Some(arr) = a.and_then(Value::as_array).filter(|a| a.len() == 3) else {
        return Err(t("mfg.study.point", &[("what", F::S(what.to_string()))]));
    };
    if !arr.iter().all(|v| is_num(Some(v)) && v.as_f64().is_some_and(|x| x.abs() < 1e7)) {
        return Err(t("mfg.study.point", &[("what", F::S(what.to_string()))]));
    }
    Ok(Value::Array(arr.clone()))
}

/// `readFaceRef(r)`: `{name, at}`.
pub fn read_face_ref(r: Option<&Value>) -> Result<Value, String> {
    let Some(r) = r.filter(|v| jv::truthy(Some(v))) else { return Err(t("mfg.study.face_ref", &[])) };
    let Some(name) = r.get("name").and_then(Value::as_str).filter(|n| re::face_name(n)) else {
        return Err(t("mfg.study.face_ref", &[]));
    };
    let at = read_at(r.get("at"), &t("mfg.study.w.face", &[]))?;
    Ok(jv::obj(vec![("name", name.into()), ("at", at)]))
}

/// `readEdgeRef(r)`: `{faces: [two names or '?'], at}`.
pub fn read_edge_ref(r: Option<&Value>) -> Result<Value, String> {
    let Some(r) = r.filter(|v| jv::truthy(Some(v))) else { return Err(t("mfg.study.edge_ref", &[])) };
    let faces = r
        .get("faces")
        .and_then(Value::as_array)
        .filter(|f| f.len() == 2)
        .filter(|f| f.iter().all(|n| n.as_str().is_some_and(|s| re::face_name(s) || s == "?")))
        .ok_or_else(|| t("mfg.study.edge_ref", &[]))?;
    let at = read_at(r.get("at"), &t("mfg.study.w.edge", &[]))?;
    Ok(jv::obj(vec![("faces", Value::Array(faces.clone())), ("at", at)]))
}

fn own_get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    if let Some(o) = v.as_object() {
        return o.get(key);
    }
    if let Some(a) = v.as_array() {
        if let Ok(i) = key.parse::<usize>() {
            return a.get(i);
        }
    }
    None
}
fn has_own(v: &Value, key: &str) -> bool {
    if let Some(o) = v.as_object() {
        return o.contains_key(key);
    }
    if let Some(a) = v.as_array() {
        if let Ok(i) = key.parse::<usize>() {
            return i < a.len();
        }
    }
    false
}
fn pick(m: Option<&Value>, ids: &[String], values: &[&str]) -> Value {
    let mut out = jv::obj(vec![]);
    for id in ids {
        if let Some(mv) = m
            && has_own(mv, id)
            && let Some(val) = own_get(mv, id).and_then(Value::as_str)
            && values.contains(&val)
        {
            jv::set(&mut out, id, val.into());
        }
    }
    out
}
fn id40(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

/// `readSketchGeo(g)`: shapes of a drawing as an operation's geometry: `{id, loops, side, use, depth}`.
pub fn read_sketch_geo(g: Option<&Value>) -> Result<Value, String> {
    let bad = || t("mfg.study.sketch_geo", &[]);
    let Some(g) = g.filter(|v| v.is_object() || v.is_array()) else { return Err(bad()) };
    let id = g.get("id").and_then(Value::as_str).filter(|s| id40(s)).ok_or_else(bad)?;
    let raw_loops = g.get("loops").and_then(Value::as_array).filter(|l| l.len() <= 5000).ok_or_else(bad)?;
    let mut loops: Vec<String> = Vec::new();
    for x in raw_loops {
        let s = x.as_str().filter(|s| id40(s)).ok_or_else(bad)?;
        if !loops.iter().any(|l| l == s) {
            loops.push(s.to_string());
        }
    }
    let side = pick(g.get("side"), &loops, &["outside", "inside", "on"]);
    let use_ = pick(g.get("use"), &loops, &["main", "detail"]);
    let depth = match g.get("depth") {
        None | Some(Value::Null) => Value::Null,
        Some(d) => jv::num(num_in(Some(d), 0.001, 10_000.0, &t("mfg.sk.depth", &[]))?),
    };
    let loop_vals: Vec<Value> = loops.into_iter().map(Value::String).collect();
    Ok(jv::obj(vec![("id", id.into()), ("loops", Value::Array(loop_vals)), ("side", side), ("use", use_), ("depth", depth)]))
}

/// `readBlendLines(a)`: the order of a Blend's lines and their Reverse ticks: `[{faces, at, [rev]}]`.
pub fn read_blend_lines(a: Option<&Value>) -> Result<Value, String> {
    let Some(arr) = a.and_then(Value::as_array).filter(|a| a.len() <= 200) else {
        return Err(t("mfg.study.geo_list", &[]));
    };
    let mut out = Vec::with_capacity(arr.len());
    for r in arr {
        let mut e = read_edge_ref(Some(r))?;
        if r.get("rev").is_some_and(|v| jv::truthy(Some(v))) {
            jv::set(&mut e, "rev", true.into());
        }
        out.push(e);
    }
    Ok(Value::Array(out))
}

/// `readSides(a)`: the side of each outline picked on the solid (a list beside the edge picks): '' = automatic.
pub fn read_sides(a: Option<&Value>) -> Result<Value, String> {
    let Some(arr) = a.and_then(Value::as_array).filter(|a| a.len() <= 5000) else {
        return Err(range_err("sides"));
    };
    let out: Vec<Value> =
        arr.iter().map(|v| Value::String(v.as_str().filter(|s| OUTLINE_SIDES.contains(s)).unwrap_or("").to_string())).collect();
    Ok(Value::Array(out))
}

/// `readOrient(o)`: a tool direction from untrusted data: None, or `{tilt 0–180, turn −360–360}` in degrees (tilt 0 → None).
pub fn read_orient(o: Option<&Value>) -> Result<Value, String> {
    let Some(v) = o.filter(|v| !v.is_null()) else { return Ok(Value::Null) };
    if !(v.is_object() || v.is_array()) {
        return Err(t("mfg.study.orient", &[]));
    }
    let tilt = num_in(v.get("tilt"), 0.0, 180.0, &t("mfg.study.w.tilt", &[]))?;
    let turn_v = nullish_or(v, "turn", jv::num(0.0));
    let turn = num_in(Some(&turn_v), -360.0, 360.0, &t("mfg.study.w.turn", &[]))?;
    if tilt == 0.0 {
        return Ok(Value::Null);
    }
    Ok(jv::obj(vec![("tilt", jv::num(tilt)), ("turn", jv::num(turn))]))
}

/// `readTwoSides(j)`: cutting a part from both sides: `{about, split, overlap, [pins], [pinDia], [pinDepth], [pinTool]}`.
pub fn read_two_sides(j: Option<&Value>) -> Result<Value, String> {
    let Some(j) = j.filter(|v| v.is_object() || v.is_array()) else { return Err(range_err("sides")) };
    let about = j.get("about").and_then(Value::as_str).filter(|a| *a == "x" || *a == "y").ok_or_else(|| range_err("sides.about"))?;
    let pins: Vec<Value> = match j.get("pins") {
        None => Vec::new(),
        Some(v) => {
            let ok = v.as_array().is_some_and(|a| {
                a.len() <= 40
                    && a.iter().all(|q| {
                        q.as_array()
                            .is_some_and(|p| p.len() == 2 && p.iter().all(|x| is_num(Some(x)) && x.as_f64().is_some_and(|n| n.abs() < 1e5)))
                    })
            });
            if !ok {
                return Err(range_err("sides.pins"));
            }
            v.as_array().map(|a| a.iter().map(|q| Value::Array(q.as_array().cloned().unwrap_or_default())).collect()).unwrap_or_default()
        }
    };
    let split = match j.get("split") {
        None | Some(Value::Null) => Value::Null,
        Some(v) => jv::num(num_in(Some(v), 0.01, 5000.0, "sides.split")?),
    };
    let overlap_v = nullish_or(j, "overlap", jv::num(0.5));
    let overlap = num_in(Some(&overlap_v), 0.0, 50.0, "sides.overlap")?;
    let mut out = jv::obj(vec![("about", about.into()), ("split", split), ("overlap", jv::num(overlap))]);
    if !pins.is_empty() {
        jv::set(&mut out, "pins", Value::Array(pins));
    }
    if let Some(v) = j.get("pinDia").filter(|v| !v.is_null()) {
        let x = num_in(Some(v), 0.1, 100.0, "sides.pinDia")?;
        jv::set(&mut out, "pinDia", jv::num(x));
    }
    if let Some(v) = j.get("pinDepth").filter(|v| !v.is_null()) {
        let x = num_in(Some(v), 0.0, 500.0, "sides.pinDepth")?;
        jv::set(&mut out, "pinDepth", jv::num(x));
    }
    if let Some(s) = j.get("pinTool").and_then(Value::as_str).filter(|s| js::len16(s) < 64) {
        jv::set(&mut out, "pinTool", s.into());
    }
    Ok(out)
}

/// `readSetup(j)`: a setup from untrusted data — every field range-checked.
pub fn read_setup(j: Option<&Value>) -> Result<Value, String> {
    let Some(j) = j.filter(|v| v.is_object() || v.is_array()) else { return Err(t("mfg.study.no_setup", &[])) };
    let d = new_setup();
    let dstock = d.get("stock").cloned().unwrap_or_else(|| jv::obj(vec![]));
    let st = j.get("stock").filter(|v| jv::truthy(Some(v)) && (v.is_object() || v.is_array()));
    let axis = j.get("axis").and_then(Value::as_str).filter(|a| axis_frame(a).is_some()).ok_or_else(|| t("mfg.study.axis", &[]))?;
    let origin = j.get("origin").and_then(Value::as_str).filter(|o| origin_known(o)).ok_or_else(|| t("mfg.study.origin", &[]))?;
    let stock_kind = if get_str(st, "kind") == Some("cylinder") { "cylinder" } else { "box" };
    let stock_mode = if get_str(st, "mode") == Some("fixed") { "fixed" } else { "offset" };
    let side = field_num(st, "side", jv::n(&dstock, "side"), 0.0, 1000.0, &t("mfg.study.w.side", &[]))?;
    let top = field_num(st, "top", jv::n(&dstock, "top"), 0.0, 1000.0, &t("mfg.study.w.top", &[]))?;
    let bottom = field_num(st, "bottom", jv::n(&dstock, "bottom"), 0.0, 1000.0, &t("mfg.study.w.bottom", &[]))?;
    let size = match st.and_then(|s| s.get("size")).and_then(Value::as_array).filter(|a| a.len() == 3) {
        Some(a) => {
            let mut v = Vec::with_capacity(3);
            for (i, x) in a.iter().enumerate() {
                let axis_l = ["x", "y", "z"][i];
                v.push(num_in(Some(x), 0.1, 5000.0, &t("mfg.study.w.size", &[("axis", F::S(axis_l.to_string()))]))?);
            }
            jv::nums(&v)
        }
        None => dstock.get("size").cloned().unwrap_or_else(|| jv::nums(&[100.0, 100.0, 30.0])),
    };
    let r = field_num(st, "r", jv::n(&dstock, "r"), 0.1, 2500.0, &t("mfg.study.w.radius", &[]))?;
    let margin = field_num(st, "margin", jv::n(&dstock, "margin"), 0.0, 1000.0, &t("mfg.sk.margin", &[]))?;
    let thickness = field_num(st, "thickness", jv::n(&dstock, "thickness"), 0.01, 1000.0, &t("mfg.sk.thickness", &[]))?;
    let stock = jv::obj(vec![
        ("kind", stock_kind.into()),
        ("mode", stock_mode.into()),
        ("side", jv::num(side)),
        ("top", jv::num(top)),
        ("bottom", jv::num(bottom)),
        ("size", size),
        ("r", jv::num(r)),
        ("margin", jv::num(margin)),
        ("thickness", jv::num(thickness)),
    ]);
    let material = j.get("material").and_then(Value::as_str).filter(|m| MATERIALS.iter().any(|md| md.key == *m)).unwrap_or("aluminum");
    let m = j.get("machine").filter(|v| v.is_object() || v.is_array());
    let post_raw = get_str(m, "post");
    let mut post = "grbl";
    if let Some(pr) = post_raw.filter(|p| post_ok(p)) {
        post = pr;
    }
    let post = post.to_string();
    let preset = get_str(m, "preset").filter(|p| machine_by_id(Some(&Value::String((*p).to_string()))).is_some()).unwrap_or("").to_string();
    let max_rpm = field_num(m, "maxRpm", 24000.0, 100.0, 200_000.0, &t("mfg.study.w.max_rpm", &[]))?;
    let rapid = field_num(m, "rapid", 5000.0, 10.0, 200_000.0, &t("mfg.study.w.rapid", &[]))?;
    let tool_change = field_num(m, "toolChange", 15.0, 0.0, 3600.0, &t("mfg.study.w.tool_change", &[]))?;
    let kin = get_str(m, "kin").filter(|k| KINEMATICS.contains(k)).unwrap_or("none").to_string();
    let rotary_in = if get_str(m, "rotaryIn") == Some("head") { "head" } else { "table" };
    let tcp = m.and_then(|x| x.get("tcp")).is_some_and(|v| jv::truthy(Some(v)));
    let pivot = match m.and_then(|x| x.get("pivot")).and_then(Value::as_array).filter(|a| a.len() == 3) {
        Some(a) => {
            let mut v = Vec::with_capacity(3);
            for (i, x) in a.iter().enumerate() {
                let axis_l = ["x", "y", "z"][i];
                v.push(num_in(Some(x), -100_000.0, 100_000.0, &t("mfg.study.w.pivot", &[("axis", F::S(axis_l.to_string()))]))?);
            }
            jv::nums(&v)
        }
        None => jv::nums(&[0.0, 0.0, 0.0]),
    };
    let tilt_max = field_num(m, "tiltMax", 110.0, 0.0, 180.0, &t("mfg.study.w.tilt_max", &[]))?;
    let def_raw = m.and_then(|x| x.get("def")).filter(|v| jv::truthy(Some(v)));
    let mut machine_pairs: Vec<(&str, Value)> = vec![
        ("post", post.into()),
        ("preset", preset.into()),
        ("maxRpm", jv::num(max_rpm)),
        ("rapid", jv::num(rapid)),
        ("toolChange", jv::num(tool_change)),
        ("kin", kin.into()),
        ("rotaryIn", rotary_in.into()),
        ("tcp", tcp.into()),
        ("pivot", pivot),
        ("tiltMax", jv::num(tilt_max)),
    ];
    if let Some(dv) = def_raw {
        let d = read_machine_def(Some(dv))?;
        machine_pairs.push(("def", d));
        if let Some(a) = m.and_then(|x| x.get("at")).and_then(Value::as_array).filter(|a| a.len() == 3) {
            let mut at = Vec::with_capacity(3);
            for (i, x) in a.iter().enumerate() {
                if x.is_null() {
                    at.push(Value::Null);
                } else {
                    let axis_l = ["X", "Y", "Z"][i];
                    at.push(jv::num(num_in(
                        Some(x),
                        -100_000.0,
                        100_000.0,
                        &t("mfg.mach.at_axis", &[("axis", F::S(axis_l.to_string()))]),
                    )?));
                }
            }
            machine_pairs.push(("at", Value::Array(at)));
        }
    }
    let machine = jv::obj(machine_pairs);
    let program = field_num(Some(j), "program", 1001.0, 1.0, 9999.0, &t("mfg.study.w.program", &[]))?;
    if !js::is_integer(program) {
        return Err(t("mfg.study.program_whole", &[]));
    }
    let coolant = j.get("coolant").and_then(Value::as_str).filter(|c| ["flood", "mist", "off"].contains(c)).unwrap_or("flood");
    let mut s = jv::obj(vec![
        ("axis", axis.into()),
        ("origin", origin.into()),
        ("stock", stock),
        ("material", material.into()),
        ("machine", machine),
        ("program", jv::num(program)),
        ("coolant", coolant.into()),
    ]);
    if let Some(Value::String(raw)) = j.get("note") {
        let n = js::slice16(&strip_note_ctrl(raw), 400);
        if !js::trim(&n).is_empty() {
            jv::set(&mut s, "note", n.into());
        }
    }
    if matches!(j.get("holdPost"), Some(Value::Bool(false))) {
        jv::set(&mut s, "holdPost", false.into());
    }
    if let Some(v) = j.get("sides").filter(|v| !v.is_null()) {
        let sd = read_two_sides(Some(v))?;
        jv::set(&mut s, "sides", sd);
    }
    if let Some(v) = j.get("materialOwn").filter(|v| !v.is_null()) {
        if let Some(mo) = read_material(Some(v)) {
            let base = mo.get("base").and_then(Value::as_str).unwrap_or("aluminum").to_string();
            jv::set(&mut s, "materialOwn", mo);
            jv::set(&mut s, "material", base.into());
        }
    }
    if let Some(v) = j.get("pattern").filter(|v| !v.is_null()) {
        let pat = clean_pattern(Some(v))?;
        jv::set(&mut s, "pattern", pat);
    }
    if let Some(v) = j.get("fixtures").filter(|v| !v.is_null()) {
        let f = read_fixtures(Some(v))?;
        if !f.is_empty() {
            jv::set(&mut s, "fixtures", Value::Array(f));
        }
    }
    Ok(s)
}

/// A note keeps \t and \n; the other C0 controls and \x7f are taken out.
fn strip_note_ctrl(s: &str) -> String {
    s.chars().filter(|&c| !(c <= '\u{9}' || ('\u{b}'..='\u{1f}').contains(&c) || c == '\u{7f}')).collect()
}

fn choice_err(name: &str, list: &str) -> String {
    t("mfg.study.choice", &[("name", F::S(name.to_string())), ("list", F::S(list.to_string()))])
}

/// `readParams(type, p)`: an operation's params from untrusted data, every field in range; unknown keys are left out.
pub fn read_params(ty: &str, p: Option<&Value>) -> Result<Value, String> {
    let Some(spec) = op_params(ty) else { return Ok(jv::obj(vec![])) };
    let pv = p.filter(|v| v.is_object() || v.is_array());
    let pget = |k: &str| pv.and_then(|v| v.get(k));
    let mut out = jv::obj(vec![]);
    for (k, sp) in spec {
        let v = pget(k);
        let val = match sp {
            Flag(def) => match v {
                None => Value::Bool(*def),
                Some(x) => Value::Bool(jv::truthy(Some(x))),
            },
            One => match v {
                None | Some(Value::Null) => Value::Null,
                Some(x) => jv::num(num_in(Some(x), -10_000.0, 10_000.0, k)?),
            },
            Choice(list) => match v {
                None => Value::String(list[0].to_string()),
                Some(x) => match x.as_str().filter(|s| list.contains(s)) {
                    Some(s) => Value::String(s.to_string()),
                    None => return Err(choice_err(k, &list.join(", "))),
                },
            },
            Num(lo, hi, def) => match v {
                None => jv::num(*def),
                Some(x) => jv::num(num_in(Some(x), *lo, *hi, k)?),
            },
        };
        jv::set(&mut out, k, val);
    }
    if let Some(tabs) = out.get("tabs")
        && !tabs.as_f64().is_some_and(js::is_integer)
    {
        return Err(t("mfg.study.tabs_whole", &[]));
    }
    if ty == "contour" {
        if let Some(v) = pget("tabAt") {
            let Some(a) = clean_tab_at(Some(v)) else { return Err(range_err("tabAt")) };
            if !a.is_empty() {
                jv::set(&mut out, "tabAt", Value::Array(a));
            }
        }
        for (k, hi) in [("finish", 20.0), ("finishFeed", 100_000.0)] {
            if let Some(v) = pget(k) {
                let x = num_in(Some(v), 0.0, hi, k)?;
                if x > 0.0 {
                    jv::set(&mut out, k, jv::num(x));
                }
            }
        }
        for k in ["leadIn", "leadOut"] {
            if let Some(v) = pget(k) {
                let Some(s) = v.as_str().filter(|s| LEAD_KINDS.contains(s)) else {
                    return Err(choice_err(k, &LEAD_KINDS.join(", ")));
                };
                jv::set(&mut out, k, s.into());
            }
        }
        for k in ["leadInLen", "leadOutLen"] {
            if let Some(v) = pget(k) {
                let x = num_in(Some(v), 0.1, 500.0, k)?;
                jv::set(&mut out, k, jv::num(x));
            }
        }
        if let Some(v) = pget("startAt") {
            let Some(a) = clean_tab_at(Some(v)) else { return Err(range_err("startAt")) };
            let mut firsts: Vec<i64> = Vec::new();
            for e in &a {
                let idx = e.get(0).and_then(Value::as_f64).map(js::i64_of).unwrap_or(0);
                if firsts.contains(&idx) {
                    return Err(range_err("startAt"));
                }
                firsts.push(idx);
            }
            if !a.is_empty() {
                jv::set(&mut out, "startAt", Value::Array(a));
            }
        }
    }
    if ty == "face" && pget("oneWay").is_some_and(|v| jv::truthy(Some(v))) {
        jv::set(&mut out, "oneWay", true.into());
    }
    if ty == "drill" {
        if let Some(v) = pget("order") {
            if v.as_str() != Some("near") {
                let Some(s) = v.as_str().filter(|s| HOLE_ORDERS.contains(s)) else {
                    return Err(choice_err("order", &HOLE_ORDERS.join(", ")));
                };
                jv::set(&mut out, "order", s.into());
            }
        }
        if let Some(v) = pget("chamferDia") {
            let x = num_in(Some(v), 0.0, 250.0, "chamferDia")?;
            if x > 0.0 {
                jv::set(&mut out, "chamferDia", jv::num(x));
            }
        }
        for (k, hi) in [("dwell", 600.0), ("peckReduce", 100.0), ("diaMin", 250.0), ("diaMax", 250.0)] {
            if let Some(v) = pget(k) {
                let x = num_in(Some(v), 0.0, hi, k)?;
                if x > 0.0 {
                    jv::set(&mut out, k, jv::num(x));
                }
            }
        }
        if let Some(v) = pget("peckMin") {
            let x = num_in(Some(v), 0.05, 100.0, "peckMin")?;
            jv::set(&mut out, "peckMin", jv::num(x));
        }
    }
    Ok(out)
}

/// `patternRefusal(study)`: why this study cannot be cut at more places → 'cylinder' | 'sides' | 'rotary' | 'turn' |
/// 'tilted', or None.
pub fn pattern_refusal(study: &Value) -> Option<&'static str> {
    let s = study.get("setup")?;
    let ops: Vec<&Value> = jv::arr(study.get("ops")).iter().filter(|o| !jv::truthy(o.get("suppressed"))).collect();
    let group = |o: &&Value| o.get("type").and_then(Value::as_str).and_then(op_group);
    if ops.iter().any(|o| group(o) == Some("turn")) {
        return Some("turn");
    }
    if s.get("stock").and_then(|st| st.get("kind")).and_then(Value::as_str) == Some("cylinder") {
        return Some("cylinder");
    }
    if jv::truthy(s.get("sides")) {
        return Some("sides");
    }
    let kin = s.get("machine").and_then(|m| m.get("kin")).and_then(Value::as_str).filter(|k| !k.is_empty()).unwrap_or("none");
    if kin != "none" || ops.iter().any(|o| group(o) == Some("multi")) {
        return Some("rotary");
    }
    if ops.iter().any(|o| is_tilted(o.get("orient"))) {
        return Some("tilted");
    }
    None
}

/// `effectiveSetup(study)`: the setup the program is made with: without its pattern where the study does not allow one.
pub fn effective_setup(study: &Value) -> Value {
    let setup = study.get("setup").cloned().unwrap_or(Value::Null);
    if !jv::truthy(setup.get("pattern")) || pattern_refusal(study).is_none() {
        return setup;
    }
    let mut rest = setup;
    jv::del(&mut rest, "pattern");
    rest
}

/// `readStudy(j)`: a study from untrusted data (part files): every field range-checked; refuses newer versions.
pub fn read_study(j: Option<&Value>) -> Result<Value, String> {
    let Some(j) = j.filter(|v| v.is_object() || v.is_array()) else { return Err(t("mfg.study.not_object", &[])) };
    match j.get("version").and_then(|x| jv::as_num(Some(x))) {
        Some(v) if v == STUDY_VERSION => {}
        Some(v) if v > STUDY_VERSION => return Err(t("mfg.study.newer", &[])),
        _ => return Err(t("mfg.study.version", &[])),
    }
    let tools_in = j.get("tools").and_then(Value::as_array).filter(|a| a.len() <= 200).ok_or_else(|| t("mfg.study.tool_list", &[]))?;
    let ops_in = j.get("ops").and_then(Value::as_array).filter(|a| a.len() <= 500).ok_or_else(|| t("mfg.study.op_list", &[]))?;
    let mut tools: Vec<Value> = Vec::with_capacity(tools_in.len());
    for tl in tools_in {
        tools.push(read_tool(tl)?);
    }
    let mut ids: Vec<String> = Vec::new();
    for tl in &tools {
        let id = tl.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        if ids.contains(&id) {
            return Err(t("mfg.study.tool_id", &[]));
        }
        ids.push(id);
    }
    let mut op_ids: Vec<String> = Vec::new();
    let mut ops: Vec<Value> = Vec::with_capacity(ops_in.len());
    for o in ops_in {
        if !jv::truthy(Some(o)) || !(o.is_object() || o.is_array()) {
            return Err(t("mfg.study.op_type", &[]));
        }
        let ty = o.get("type").and_then(Value::as_str).filter(|ty| op_params(ty).is_some()).ok_or_else(|| t("mfg.study.op_type", &[]))?;
        let id = o
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 40
                    && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                    && !op_ids.contains(&s.to_string())
            })
            .ok_or_else(|| t("mfg.study.op_id", &[]))?;
        op_ids.push(id.to_string());
        if ty == "manual" {
            let name = {
                let n = clean(o.get("name"));
                if n.is_empty() { t("mfg.op.manual", &[]) } else { n }
            };
            let mut op = jv::obj(vec![
                ("id", id.into()),
                ("type", "manual".into()),
                ("name", name.into()),
                ("tool", Value::Null),
                ("suppressed", Value::Bool(jv::truthy(o.get("suppressed")))),
                ("geo", jv::obj(vec![("faces", Value::Array(vec![])), ("edges", Value::Array(vec![]))])),
                ("params", jv::obj(vec![])),
                ("orient", Value::Null),
            ]);
            if get_str(Some(o), "side") == Some("b") {
                jv::set(&mut op, "side", "b".into());
            }
            let lines = clean_manual_lines(o.get("lines"));
            jv::set(&mut op, "lines", lines);
            ops.push(op);
            continue;
        }
        let tool = match o.get("tool") {
            None => return Err(t("mfg.study.op_tool", &[])),
            Some(Value::Null) => Value::Null,
            Some(Value::String(tid)) if ids.iter().any(|i| i == tid) => Value::String(tid.clone()),
            _ => return Err(t("mfg.study.op_tool", &[])),
        };
        let geo_raw = o.get("geo").filter(|v| jv::truthy(Some(v)));
        let gget = |k: &str| geo_raw.and_then(|g| g.get(k));
        for k in ["faces", "edges"] {
            if let Some(v) = gget(k)
                && jv::truthy(Some(v))
                && !v.is_array()
            {
                return Err(t("mfg.study.geo_list", &[]));
            }
        }
        let faces_raw = gget("faces").filter(|v| jv::truthy(Some(v))).and_then(Value::as_array);
        let edges_raw = gget("edges").filter(|v| jv::truthy(Some(v))).and_then(Value::as_array);
        let faces_in: &[Value] = faces_raw.map_or(&[], Vec::as_slice);
        let edges_in: &[Value] = edges_raw.map_or(&[], Vec::as_slice);
        if faces_in.len() > 500 || edges_in.len() > 2000 {
            return Err(t("mfg.study.geo_list", &[]));
        }
        let mut faces = Vec::with_capacity(faces_in.len());
        for f in faces_in {
            faces.push(read_face_ref(Some(f))?);
        }
        let mut edges = Vec::with_capacity(edges_in.len());
        for e in edges_in {
            edges.push(read_edge_ref(Some(e))?);
        }
        let flat = ty == "pocket" || ty == "contour";
        let rest_of = if flat {
            o.get("restOf")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        } else {
            None
        };
        let mut geo = jv::obj(vec![("faces", Value::Array(faces)), ("edges", Value::Array(edges))]);
        if flat && let Some(sk) = gget("sketch").filter(|v| jv::truthy(Some(v))) {
            let sg = read_sketch_geo(Some(sk))?;
            jv::set(&mut geo, "sketch", sg);
        }
        if ty == "contour"
            && let Some(sd) = gget("sides").filter(|v| v.as_array().is_some_and(|a| !a.is_empty()))
        {
            let sides = read_sides(Some(sd))?;
            jv::set(&mut geo, "sides", sides);
        }
        if ty == "blend"
            && let Some(lv) = gget("lines")
        {
            let empty_arr = lv.as_array().is_some_and(|a| a.is_empty());
            if !empty_arr {
                let lines = read_blend_lines(Some(lv))?;
                jv::set(&mut geo, "lines", lines);
            }
        }
        let params = read_params(ty, o.get("params"))?;
        let orient = if can_tilt(ty) { read_orient(o.get("orient"))? } else { Value::Null };
        let name = {
            let n = clean(o.get("name"));
            if n.is_empty() { op_type_label(ty).unwrap_or_default() } else { n }
        };
        let mut op = jv::obj(vec![
            ("id", id.into()),
            ("type", ty.into()),
            ("name", name.into()),
            ("tool", tool),
            ("suppressed", Value::Bool(jv::truthy(o.get("suppressed")))),
            ("geo", geo),
            ("params", params),
            ("orient", orient),
        ]);
        if let Some(r) = rest_of {
            jv::set(&mut op, "restOf", r.into());
        }
        if get_str(Some(o), "side") == Some("b") {
            jv::set(&mut op, "side", "b".into());
        }
        ops.push(op);
    }
    let posts = read_posts(j.get("posts"))?;
    let setup = read_setup(j.get("setup"))?;
    let post = setup.get("machine").and_then(|m| m.get("post")).and_then(Value::as_str).unwrap_or("");
    if let Some(custom) = post.strip_prefix("custom:")
        && !posts.as_array().is_some_and(|arr| arr.iter().any(|p| p.get("id").and_then(Value::as_str).is_some_and(|id| id == custom)))
    {
        return Err(t("mfg.study.post_missing", &[]));
    }
    Ok(jv::obj(vec![
        ("version", jv::num(STUDY_VERSION)),
        ("setup", setup),
        ("tools", Value::Array(tools)),
        ("ops", Value::Array(ops)),
        ("posts", posts),
    ]))
}

// ---------------------------------------------------------------- sides and pins (cam.js)

fn model3(v: Option<&Value>) -> [f64; 3] {
    let a = jv::arr(v);
    let g = |i: usize| a.get(i).and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
    [g(0), g(1), g(2)]
}
fn box_side(model: &Value, at: &str) -> [f64; 3] {
    model3(model.get("box").and_then(|b| b.get(at)))
}
fn stock0_side(model: &Value, at: &str) -> [f64; 3] {
    model3(model.get("stock0").and_then(|b| b.get(at)))
}

/// `sideLimits(model, sides)`: the work-frame z (side A's frame) of the split plane and the floor of what each side
/// may cut → `{split, floorA, floorB}` for a model of side A.
pub fn side_limits(model: &Value, sides: &Value) -> Value {
    let top = box_side(model, "max")[2];
    let bot = box_side(model, "min")[2];
    let split = if jv::nullish(sides.get("split")) { (top + bot) / 2.0 } else { top - jv::n(sides, "split") };
    let zm = (stock0_side(model, "min")[2] + stock0_side(model, "max")[2]) / 2.0;
    let overlap = jv::n(sides, "overlap");
    jv::obj(vec![("split", jv::num(split)), ("floorA", jv::num(split - overlap)), ("floorB", jv::num(2.0 * zm - split - overlap))])
}

/// `turnLine(model, sides)`: the turning line's coordinate in the work frame (y for a turn about X, x for a turn
/// about Y) and the stock's mid z, for a side A model → `{axis, at}`.
pub fn turn_line(model: &Value, sides: &Value) -> Value {
    let a = stock0_side(model, "min");
    let b = stock0_side(model, "max");
    if jv::s(sides, "about") == "x" {
        jv::obj(vec![("axis", jv::num(1.0)), ("at", jv::num((a[1] + b[1]) / 2.0))])
    } else {
        jv::obj(vec![("axis", jv::num(0.0)), ("at", jv::num((a[0] + b[0]) / 2.0))])
    }
}

/// `pinDiaOf(sides, tool)`: a pin's diameter — the sides' own, else the tool's, else 6 mm.
pub fn pin_dia_of(sides: &Value, tool: Option<&Value>) -> f64 {
    if let Some(d) = sides.get("pinDia").and_then(|v| jv::as_num(Some(v))).filter(|x| x.is_finite()) {
        d
    } else if let Some(tv) = tool.filter(|v| jv::truthy(Some(v))) {
        jv::n(tv, "d")
    } else {
        6.0
    }
}

/// `proposePins(model, sides, toolR, pinD)`: 0.14 MW.476 pins — two proposed on the turning line, 10 mm in from the
/// stock's ends → `[[x, y], [x, y]]`. In a narrower margin they go in the middle of the room left for a pin of `pinD`
/// between the stock's edge and a cutter of radius `toolR` round the part.
pub fn propose_pins(model: &Value, sides: &Value, tool_r: f64, pin_d: f64) -> Value {
    let a = stock0_side(model, "min");
    let b = stock0_side(model, "max");
    let ln = turn_line(model, sides);
    let axis = jv::n(&ln, "axis");
    let at = jv::n(&ln, "at");
    let bxmin = box_side(model, "min");
    let bxmax = box_side(model, "max");
    let margin = if axis == 1.0 { js::min(bxmin[0] - a[0], b[0] - bxmax[0]) } else { js::min(bxmin[1] - a[1], b[1] - bxmax[1]) };
    let lo = pin_d / 2.0;
    let hi = margin - pin_d / 2.0 - tool_r;
    let e = js::max(0.5, js::min(10.0, if hi >= lo { (lo + hi) / 2.0 } else { margin / 2.0 }));
    if axis == 1.0 {
        Value::Array(vec![jv::pt2([a[0] + e, at]), jv::pt2([b[0] - e, at])])
    } else {
        Value::Array(vec![jv::pt2([at, a[1] + e]), jv::pt2([at, b[1] - e])])
    }
}

/// `pinTwin(model, sides, p)`: the twin of a pin across the turning line, or None for a pin on the line.
pub fn pin_twin(model: &Value, sides: &Value, p: &[f64; 2]) -> Option<Value> {
    let ln = turn_line(model, sides);
    let axis = jv::n(&ln, "axis") as usize;
    let at = jv::n(&ln, "at");
    if (p[axis] - at).abs() < 0.01 {
        return None;
    }
    let mut q = *p;
    q[axis] = 2.0 * at - p[axis];
    Some(jv::pt2(q))
}

/// `pinProblem(model, sides, p, toolR, pinD)`: why a pin cannot go there (a lang message), or None: outside the
/// stock, or inside the part's outline grown by the pin and the largest tool radius. `height_at` is the model's
/// `heightAt(x, y)` (top of the part there, −∞ where there is none).
pub fn pin_problem(
    model: &Value,
    _sides: &Value,
    p: &[f64; 2],
    tool_r: f64,
    pin_d: f64,
    height_at: &dyn Fn(f64, f64) -> f64,
) -> Option<String> {
    let a = stock0_side(model, "min");
    let b = stock0_side(model, "max");
    let r = pin_d / 2.0;
    if !(p[0] - r >= a[0] - 1e-9 && p[0] + r <= b[0] + 1e-9 && p[1] - r >= a[1] - 1e-9 && p[1] + r <= b[1] + 1e-9) {
        return Some(t("mfg.sides.pin_outside", &[]));
    }
    let g = r + tool_r;
    for i in 0..16 {
        let an = (i as f64 * std::f64::consts::PI) / 8.0;
        for k in [g, g / 2.0] {
            if height_at(p[0] + k * js::cos(an), p[1] + k * js::sin(an)) > f64::NEG_INFINITY {
                return Some(t("mfg.sides.pin_on_part", &[]));
            }
        }
    }
    if height_at(p[0], p[1]) > f64::NEG_INFINITY { Some(t("mfg.sides.pin_on_part", &[])) } else { None }
}

/// `pinsMissingTwin(model, sides)`: pins in the side A frame with the mirror test — every pin off the line has its
/// twin listed (the app keeps pairs together).
pub fn pins_missing_twin(model: &Value, sides: &Value) -> Value {
    let pins = jv::arr(sides.get("pins"));
    let mut out = Vec::new();
    for p in pins {
        let pa = jv::arr(Some(p));
        let p2 = [
            pa.first().and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN),
            pa.get(1).and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN),
        ];
        let Some(q) = pin_twin(model, sides, &p2) else { continue };
        let qa = jv::arr(Some(&q));
        let qx = qa.first().and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
        let qy = qa.get(1).and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
        let has = pins.iter().any(|o| {
            let oa = jv::arr(Some(o));
            let ox = oa.first().and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
            let oy = oa.get(1).and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
            (ox - qx).abs() < 0.01 && (oy - qy).abs() < 0.01
        });
        if !has {
            out.push(p.clone());
        }
    }
    Value::Array(out)
}
