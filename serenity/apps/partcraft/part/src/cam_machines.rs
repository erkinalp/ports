//! cam-machines.js — the ready machine entries of PartCraft's CAM (DOM-free, a leaf module): each is a kind of machine
//! (a mill or a lathe), the post it writes with and the axes it has. Choosing one in Setup sets the machine's `post`
//! (and its axes) and remembers the choice in `machine.preset`; a part with no preset behaves as it always did. Words
//! for the list are language keys (`mfg.machine.<id>`), never English here.
//!
//! `MACHINES` · `machine_list` · `machine_by_id` · `machine_apply` · `machine_post_code`.

use crate::jv;
use serde_json::Value;

/// The ready machines: id → (kind, post, kin).
pub const MACHINES: [(&str, &str, &str, &str); 4] = [
    ("mill-generic", "mill", "grbl", "none"),
    ("mill3-iso", "mill", "fanuc", "none"),
    ("mill3-conversational", "mill", "heidenhain", "none"),
    ("lathe-iso", "lathe", "fanuc-lathe", "none"),
];

/// `machineById(id)`: the ready entry `{kind, post, kin}`, or None.
pub fn machine_by_id(id: Option<&Value>) -> Option<Value> {
    let id = id.and_then(Value::as_str)?;
    let (_, kind, post, kin) = MACHINES.iter().find(|(k, _, _, _)| *k == id)?;
    Some(jv::obj(vec![("kind", (*kind).into()), ("post", (*post).into()), ("kin", (*kin).into())]))
}

/// Is this a ready machine id?
pub fn machine_known(id: &str) -> bool {
    MACHINES.iter().any(|(k, _, _, _)| *k == id)
}

/// `machineList()`: the ready ids in table order.
pub fn machine_list() -> Vec<&'static str> {
    MACHINES.iter().map(|(k, _, _, _)| *k).collect()
}

/// `machineApply(machine, id)`: set the machine's post, kin, rotaryIn and tcp (rpm, rapid, tool change and pivot stay).
pub fn machine_apply(machine: &mut Value, id: &str) {
    let Some((_, _, post, kin)) = MACHINES.iter().find(|(k, _, _, _)| *k == id) else {
        jv::set(machine, "preset", "".into());
        return;
    };
    jv::set(machine, "preset", id.into());
    jv::set(machine, "post", (*post).into());
    jv::set(machine, "kin", (*kin).into());
    jv::set(machine, "rotaryIn", "table".into());
    jv::set(machine, "tcp", false.into());
}

/// `machinePostCode(id, postIsLathe)`: the language key that says why this post cannot go on this machine, or None.
pub fn machine_post_code(id: &str, post_is_lathe: bool) -> Option<&'static str> {
    let (kind, _, _) = MACHINES.iter().find(|(k, _, _, _)| *k == id).map(|(_, k, p, n)| (*k, *p, *n))?;
    if kind == "mill" && post_is_lathe {
        return Some("mfg.machine.err.lathe_on_mill");
    }
    if kind == "lathe" && !post_is_lathe {
        return Some("mfg.machine.err.mill_on_lathe");
    }
    None
}
