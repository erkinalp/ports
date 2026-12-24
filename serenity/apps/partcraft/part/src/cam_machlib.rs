//! cam-machlib.js — PartCraft's named machines (DOM-free; 0.14 MW.372), the part slice PAR-003 needs: the record a part
//! keeps by value in `setup.machine.def` (`{name, kind mill|router|lathe, travel [x, y, z], rpmMax, rapid, feedMax,
//! toolChange (s), pockets, kin, rotaryIn, rotary {a, b, c: [lo, hi]}, post, note}`) and its range-checked reader
//! [`read_machine_def`] (a number out of range or a name that is not there is an error, never a silent fix). The
//! library file, the browser storage and `applyMachineDef` / `changedFromMachine` / `workOriginAt` remain for a later
//! slice.

use crate::cam_kin::KINEMATICS;
use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;

pub const MACHINE_FORMAT: &str = "partcraft-machine-library";
pub const MACHINE_VERSION: usize = 1;
pub const MACHINE_MAX: usize = 200;
pub const MACHINE_BYTES: usize = 1_000_000;
pub const MACHINE_KEY: &str = "partcraft.machines";
/// The machine kinds.
pub const MACHINE_KINDS: [&str; 3] = ["mill", "router", "lathe"];
/// The posts a machine may name.
pub const POSTS_OK: [&str; 6] = ["fanuc", "grbl", "linuxcnc", "heidenhain", "fanuc-lathe", "linuxcnc-lathe"];

fn clean(v: Option<&Value>, n: usize) -> String {
    js::slice16(js::trim(&js::strip_ctrl(&js::str_of(v))), n)
}
fn range(what: &str) -> String {
    t("mfg.mach.err.range", &[("what", F::S(what.to_string()))])
}
fn num(v: Option<&Value>, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    match v.and_then(|x| jv::as_num(Some(x))) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => Ok(x),
        _ => Err(range(what)),
    }
}
fn nullish_or(j: &Value, k: &str, default: Value) -> Value {
    match j.get(k) {
        None | Some(Value::Null) => default,
        Some(v) => v.clone(),
    }
}

/// The default machine (`newMachineDef()`): `{name, kind, travel, rpmMax, rapid, feedMax, toolChange, pockets, kin,
/// rotaryIn, rotary, post, note}`.
pub fn new_machine_def() -> Value {
    jv::obj(vec![
        ("name", "Machine".into()),
        ("kind", "mill".into()),
        ("travel", jv::nums(&[300.0, 200.0, 100.0])),
        ("rpmMax", jv::num(12000.0)),
        ("rapid", jv::num(5000.0)),
        ("feedMax", jv::num(3000.0)),
        ("toolChange", jv::num(15.0)),
        ("pockets", jv::num(0.0)),
        ("kin", "none".into()),
        ("rotaryIn", "table".into()),
        ("rotary", jv::obj(vec![("a", jv::nums(&[-120.0, 120.0])), ("b", jv::nums(&[-120.0, 120.0])), ("c", jv::nums(&[-360.0, 360.0]))])),
        ("post", "grbl".into()),
        ("note", "".into()),
    ])
}

fn rot_limit(rot: &Value, a: &str, default: [f64; 2]) -> Result<Value, String> {
    let what = t("mfg.mach.rot_limit", &[("axis", F::S(a.to_uppercase()))]);
    let v = match rot.get(a) {
        None | Some(Value::Null) => jv::nums(&default),
        Some(v) => v.clone(),
    };
    let Some(pair) = v.as_array().filter(|p| p.len() == 2) else { return Err(range(&what)) };
    let lo = num(Some(&pair[0]), -3600.0, 3600.0, &what)?;
    let hi = num(Some(&pair[1]), -3600.0, 3600.0, &what)?;
    if lo > hi {
        return Err(range(&what));
    }
    Ok(jv::nums(&[lo, hi]))
}

/// `readMachineDef(j)`: one machine, checked field by field.
pub fn read_machine_def(j: Option<&Value>) -> Result<Value, String> {
    let Some(j) = j.filter(|v| v.is_object()) else { return Err(t("mfg.mach.err.not_object", &[])) };
    let d = new_machine_def();
    let name = clean(j.get("name"), 60);
    if name.is_empty() {
        return Err(t("mfg.mach.err.name", &[]));
    }
    let kind_v = nullish_or(j, "kind", d.get("kind").cloned().unwrap_or(Value::Null));
    let kind = kind_v.as_str().filter(|k| MACHINE_KINDS.contains(k)).map(str::to_string).ok_or_else(|| t("mfg.mach.err.kind", &[]))?;
    let kin_v = nullish_or(j, "kin", "none".into());
    let kin = kin_v.as_str().filter(|k| KINEMATICS.contains(k)).map(str::to_string).ok_or_else(|| t("mfg.mach.err.axes", &[]))?;
    let tr_v = nullish_or(j, "travel", d.get("travel").cloned().unwrap_or(Value::Null));
    let tr = tr_v.as_array().filter(|a| a.len() == 3).ok_or_else(|| range(&t("mfg.mach.travel", &[])))?;
    let rot = j.get("rotary").filter(|v| jv::truthy(Some(v))).cloned().unwrap_or_else(|| jv::obj(vec![]));
    let post_v = nullish_or(j, "post", d.get("post").cloned().unwrap_or(Value::Null));
    let post = post_v.as_str().filter(|p| POSTS_OK.contains(p)).map(str::to_string).ok_or_else(|| t("mfg.mach.err.post", &[]))?;
    let pockets = num(Some(&nullish_or(j, "pockets", jv::num(0.0))), 0.0, 999.0, &t("mfg.mach.pockets", &[]))?;
    if !js::is_integer(pockets) {
        return Err(range(&t("mfg.mach.pockets", &[])));
    }
    let travel_num = |i: usize| -> Result<f64, String> {
        num(
            tr.get(i),
            0.1,
            100_000.0,
            &t("mfg.mach.travel_axis", &[("axis", F::S("XYZ".chars().nth(i).map(String::from).unwrap_or_default()))]),
        )
    };
    let tx = travel_num(0)?;
    let ty = travel_num(1)?;
    let tz = travel_num(2)?;
    let rpm_max =
        num(Some(&nullish_or(j, "rpmMax", d.get("rpmMax").cloned().unwrap_or(Value::Null))), 100.0, 200_000.0, &t("mfg.mach.rpm", &[]))?;
    let rapid =
        num(Some(&nullish_or(j, "rapid", d.get("rapid").cloned().unwrap_or(Value::Null))), 10.0, 200_000.0, &t("mfg.mach.rapid", &[]))?;
    let feed_max =
        num(Some(&nullish_or(j, "feedMax", d.get("feedMax").cloned().unwrap_or(Value::Null))), 1.0, 200_000.0, &t("mfg.mach.feed", &[]))?;
    let tool_change = num(
        Some(&nullish_or(j, "toolChange", d.get("toolChange").cloned().unwrap_or(Value::Null))),
        0.0,
        3600.0,
        &t("mfg.mach.tool_change", &[]),
    )?;
    let a = rot_limit(&rot, "a", [-120.0, 120.0])?;
    let b = rot_limit(&rot, "b", [-120.0, 120.0])?;
    let c = rot_limit(&rot, "c", [-360.0, 360.0])?;
    let note = clean(j.get("note"), 300);
    Ok(jv::obj(vec![
        ("name", name.into()),
        ("kind", kind.into()),
        ("travel", jv::nums(&[tx, ty, tz])),
        ("rpmMax", jv::num(rpm_max)),
        ("rapid", jv::num(rapid)),
        ("feedMax", jv::num(feed_max)),
        ("toolChange", jv::num(tool_change)),
        ("pockets", jv::num(pockets)),
        ("kin", kin.into()),
        ("rotaryIn", if jv::is_str(j.get("rotaryIn"), "head") { "head" } else { "table" }.into()),
        ("rotary", jv::obj(vec![("a", a), ("b", b), ("c", c)])),
        ("post", post.into()),
        ("note", note.into()),
    ]))
}
