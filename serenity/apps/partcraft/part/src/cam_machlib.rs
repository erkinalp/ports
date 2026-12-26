//! cam-machlib.js — PartCraft's named machines (DOM-free; 0.14 MW.372): the record a part keeps by value in
//! `setup.machine.def` (`{name, kind mill|router|lathe, travel [x, y, z], rpmMax, rapid, feedMax, toolChange (s),
//! pockets, kin, rotaryIn, rotary {a, b, c: [lo, hi]}, post, note}`), its range-checked reader [`read_machine_def`] (a
//! number out of range or a name that is not there is an error, never a silent fix), [`new_machine_def`] and its
//! `over` spread [`new_machine_def_over`], the three example machines [`examples`], the library file ([`export_machines`],
//! [`read_machines`], [`merge_machines`]), the saved machines over a [`Storage`] callback ([`saved_machines`],
//! [`save_machine`], [`save_machines`], [`remove_machine`]) under `partcraft.machines`, and the setup's machine
//! controls ([`apply_machine_def`], [`changed_from_machine`], [`work_origin_at`]). The record reader landed in PAR-003;
//! the library, storage and setup halves in PAR-006. The travel check is in cam-machcheck.js (not ported).

use crate::cam_kin::KINEMATICS;
use crate::cam_tools::Storage;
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
fn clean_str(s: &str, n: usize) -> String {
    js::slice16(js::trim(&js::strip_ctrl(s)), n)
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

/// `newMachineDef(over = {})`: the default machine with `over`'s own keys spread over it (an own key keeps the
/// default's place; a new key is appended).
pub fn new_machine_def_over(over: Option<&Value>) -> Value {
    let mut out = new_machine_def();
    if let Some(o) = over.and_then(Value::as_object) {
        for (k, v) in o {
            jv::set(&mut out, k, v.clone());
        }
    }
    out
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

/// `EXAMPLES()`: three generic example machines of our own, with round numbers.
pub fn examples() -> Vec<Value> {
    let note = t("mfg.mach.ex.note", &[]);
    vec![
        new_machine_def_over(Some(&jv::obj(vec![
            ("name", t("mfg.mach.ex.router", &[]).into()),
            ("kind", "router".into()),
            ("travel", jv::nums(&[600.0, 400.0, 100.0])),
            ("rpmMax", jv::num(18000.0)),
            ("rapid", jv::num(8000.0)),
            ("feedMax", jv::num(5000.0)),
            ("toolChange", jv::num(0.0)),
            ("pockets", jv::num(0.0)),
            ("post", "grbl".into()),
            ("note", note.clone().into()),
        ]))),
        new_machine_def_over(Some(&jv::obj(vec![
            ("name", t("mfg.mach.ex.mill", &[]).into()),
            ("kind", "mill".into()),
            ("travel", jv::nums(&[500.0, 300.0, 300.0])),
            ("rpmMax", jv::num(8000.0)),
            ("rapid", jv::num(10000.0)),
            ("feedMax", jv::num(5000.0)),
            ("toolChange", jv::num(8.0)),
            ("pockets", jv::num(10.0)),
            ("post", "fanuc".into()),
            ("note", note.clone().into()),
        ]))),
        new_machine_def_over(Some(&jv::obj(vec![
            ("name", t("mfg.mach.ex.mill4", &[]).into()),
            ("kind", "mill".into()),
            ("travel", jv::nums(&[500.0, 300.0, 300.0])),
            ("rpmMax", jv::num(8000.0)),
            ("rapid", jv::num(10000.0)),
            ("feedMax", jv::num(5000.0)),
            ("toolChange", jv::num(8.0)),
            ("pockets", jv::num(12.0)),
            ("kin", "a".into()),
            (
                "rotary",
                jv::obj(vec![("a", jv::nums(&[-360.0, 360.0])), ("b", jv::nums(&[-120.0, 120.0])), ("c", jv::nums(&[-360.0, 360.0]))]),
            ),
            ("post", "fanuc".into()),
            ("note", note.clone().into()),
        ]))),
    ]
}

/// The library file as text: `{format, version, name, machines}` at `null, 1` indentation (each machine read and
/// checked; a bad one is the reader's error).
pub fn export_machines(list: &[Value], name: &str) -> Result<String, String> {
    let machines = list.iter().map(|m| read_machine_def(Some(m))).collect::<Result<Vec<_>, _>>()?;
    let doc = jv::obj(vec![
        ("format", MACHINE_FORMAT.into()),
        ("version", jv::unum(MACHINE_VERSION)),
        ("name", clean_str(name, 80).into()),
        ("machines", Value::Array(machines)),
    ]);
    let mut text = jv::stringify_pretty(&doc, 1);
    text.push('\n');
    Ok(text)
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

/// `readMachines(src)`: a library file (JSON text or an object) → the machines, each checked. A file that is not ours,
/// too big or newer is refused in words.
pub fn read_machines(src: &Value) -> Result<Vec<Value>, String> {
    let j = match src {
        Value::String(s) => {
            if js::len16(s) > MACHINE_BYTES {
                return Err(t("mfg.mach.err.big", &[]));
            }
            jv::parse(s).ok_or_else(|| t("mfg.mach.err.json", &[]))?
        }
        other => other.clone(),
    };
    if !j.is_object() || !jv::is_str(j.get("format"), MACHINE_FORMAT) {
        return Err(t("mfg.mach.err.format", &[]));
    }
    let ver = j.get("version");
    if !jv::strict_eq(ver, Some(&jv::unum(MACHINE_VERSION))) {
        return Err(t(if gt_num(ver, MACHINE_VERSION as f64) { "mfg.mach.err.newer" } else { "mfg.mach.err.version" }, &[]));
    }
    let Some(entries) = j.get("machines").and_then(Value::as_array).filter(|a| a.len() <= MACHINE_MAX) else {
        return Err(t("mfg.mach.err.list", &[]));
    };
    entries.iter().map(|m| read_machine_def(Some(m))).collect()
}

/// `mergeMachines(existing, incoming)`: a machine with a name already there replaces it → `{machines, added,
/// replaced}`, the list cut at [`MACHINE_MAX`].
pub fn merge_machines(existing: &[Value], incoming: &[Value]) -> Value {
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
    let out: Vec<Value> = out.into_iter().take(MACHINE_MAX).collect();
    jv::obj(vec![("machines", Value::Array(out)), ("added", Value::Array(added)), ("replaced", Value::Array(replaced))])
}

/// My saved machines (empty where the browser keeps nothing or holds a broken file; never throws).
pub fn saved_machines(storage: Option<&dyn Storage>) -> Vec<Value> {
    let Some(st) = storage else { return Vec::new() };
    let Some(raw) = st.get(MACHINE_KEY).filter(|r| !r.is_empty()) else { return Vec::new() };
    read_machines(&Value::String(raw)).unwrap_or_default()
}
fn put_machines(list: &[Value], storage: Option<&dyn Storage>) -> bool {
    let Some(st) = storage else { return false };
    let Ok(text) = export_machines(list, "") else { return false };
    st.set(MACHINE_KEY, &text)
}

/// Save a machine under its name (`old_name` = the name it had when opened to edit: a rename takes that one out) →
/// true when the browser kept it. A machine that does not read is the reader's error (as the JS throws).
pub fn save_machine(def: Option<&Value>, old_name: &str, storage: Option<&dyn Storage>) -> Result<bool, String> {
    let m = read_machine_def(def)?;
    let name = m.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let mut list = saved_machines(storage);
    if !old_name.is_empty() && old_name != name {
        list.retain(|x| x.get("name").and_then(Value::as_str) != Some(old_name));
    }
    let r = merge_machines(&list, &[m]);
    let all = r.get("machines").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(put_machines(&all, storage))
}

/// Save several machines → `{ok, added, replaced}` (counts of the merge).
pub fn save_machines(incoming: &[Value], storage: Option<&dyn Storage>) -> Value {
    let saved = saved_machines(storage);
    let r = merge_machines(&saved, incoming);
    let count = |k: &str| jv::unum(r.get(k).and_then(Value::as_array).map_or(0, Vec::len));
    let ok = put_machines(r.get("machines").and_then(Value::as_array).map_or(&[][..], Vec::as_slice), storage);
    jv::obj(vec![("ok", Value::Bool(ok)), ("added", count("added")), ("replaced", count("replaced"))])
}

/// Take a machine out of my saved list.
pub fn remove_machine(name: &str, storage: Option<&dyn Storage>) -> bool {
    let mut list = saved_machines(storage);
    let Some(k) = list.iter().position(|x| x.get("name").and_then(Value::as_str) == Some(name)) else { return false };
    list.remove(k);
    put_machines(&list, storage)
}

/// The setup fields a machine fills, in the order `changedFromMachine` reports them.
pub const FILLED: [&str; 6] = ["post", "maxRpm", "rapid", "toolChange", "kin", "rotaryIn"];

/// `fromDef(def)`: the setup values a machine record carries (`post`, `rpmMax` → `maxRpm`, `rapid`, `toolChange`,
/// `kin`, `rotaryIn`), read off the record as it is given.
fn from_def(def: &Value) -> Value {
    let get = |k: &str| def.get(k).cloned().unwrap_or(Value::Null);
    jv::obj(vec![
        ("post", get("post")),
        ("maxRpm", get("rpmMax")),
        ("rapid", get("rapid")),
        ("toolChange", get("toolChange")),
        ("kin", get("kin")),
        ("rotaryIn", get("rotaryIn")),
    ])
}

/// `applyMachineDef(machine, def)`: choose a machine for a `setup.machine` — a falsy `def` is "No machine" (the
/// values stay, `def` and `at` removed); otherwise `preset` is cleared, `def` kept by value, `at` removed, the six
/// fields filled and `tcp` false for a machine with no rotary axes.
pub fn apply_machine_def(machine: &mut Value, def: Option<&Value>) -> Result<(), String> {
    if !def.is_some_and(|d| jv::truthy(Some(d))) {
        if machine.is_object() {
            jv::del(machine, "def");
            jv::del(machine, "at");
        }
        return Ok(());
    }
    let d = read_machine_def(def)?;
    let v = from_def(&d);
    if machine.is_object() {
        jv::set(machine, "preset", "".into());
        jv::set(machine, "def", d.clone());
        jv::del(machine, "at");
        for k in FILLED {
            jv::set(machine, k, v.get(k).cloned().unwrap_or(Value::Null));
        }
        if jv::is_str(d.get("kin"), "none") {
            jv::set(machine, "tcp", Value::Bool(false));
        }
    }
    Ok(())
}

/// `changedFromMachine(machine)`: the setup fields typed over the machine's values (`post`, `maxRpm`, `rapid`,
/// `toolChange`, `kin`, `rotaryIn`); none without a `def`.
pub fn changed_from_machine(machine: Option<&Value>) -> Vec<String> {
    let Some(machine) = machine.filter(|m| jv::truthy(Some(m))) else { return Vec::new() };
    let Some(def) = machine.get("def").filter(|d| jv::truthy(Some(d))) else { return Vec::new() };
    let v = from_def(def);
    let mut out = Vec::new();
    for k in FILLED {
        let got = match machine.get(k) {
            None | Some(Value::Null) => {
                if k == "kin" {
                    Value::String("none".into())
                } else {
                    Value::Null
                }
            }
            Some(x) => x.clone(),
        };
        let want = v.get(k).cloned().unwrap_or(Value::Null);
        if !jv::strict_eq(Some(&got), Some(&want)) {
            out.push(k.to_string());
        }
    }
    out
}

/// `workOriginAt(def, machine)`: `[x, y, z]` where the work origin sits in the machine — an axis not typed is null
/// (the check then centres the stock on the table in X and Y, the program's highest point at the top of Z).
pub fn work_origin_at(_def: Option<&Value>, machine: Option<&Value>) -> Value {
    let g: Vec<Value> = machine.and_then(|m| m.get("at")).and_then(Value::as_array).filter(|a| a.len() == 3).cloned().unwrap_or_default();
    let axis = |i: usize| match g.get(i).and_then(|v| jv::as_num(Some(v))) {
        Some(x) if x.is_finite() => jv::num(x),
        _ => Value::Null,
    };
    Value::Array(vec![axis(0), axis(1), axis(2)])
}
