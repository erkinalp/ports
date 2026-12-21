//! pin-core.js — what the writer needs to know about a pin (0.12.2 FX.716): the property set `CadCraft_Pin`, the test
//! and the refusal. No imports of the model modules (model-write.js loads this one); the operations are in pin.js.
//! Ported: `PIN_PSET`, `pinKindOf`, `pinnedAmong`, `isPinned`, `pinGuard`, `pinWho`.

use cc_io_ifc::model::Id;

use crate::draw::tr;
use crate::draw::writer::W;
use crate::wapi::P;

pub const PIN_PSET: &str = "CadCraft_Pin";

fn is_true(v: &P) -> bool {
    match v {
        P::Bool(b) => *b,
        P::Str(s) => {
            let t = s.lossy().to_ascii_lowercase();
            t == "true" || matches!(t.as_str(), "t" | ".t" | "t." | ".t.")
        }
        _ => false,
    }
}

/// `pinKindOf(w, id)`: the word a person knows the element by: wall, door, window, floor, ... else "element".
pub fn pin_kind_of(w: &W<'_>, id: Id) -> &'static str {
    let class = w.api.line(id).ok().flatten().map(|l| l.class.to_ascii_lowercase()).unwrap_or_default();
    let map: [(&str, &str); 19] = [
        ("wall", "wall"),
        ("door", "door"),
        ("window", "window"),
        ("slab", "floor"),
        ("column", "column"),
        ("stair", "stair"),
        ("ramp", "ramp"),
        ("railing", "railing"),
        ("roof", "roof"),
        ("covering", "ceiling"),
        ("beam", "beam"),
        ("footing", "footing"),
        ("pile", "pile"),
        ("furnishing", "item"),
        ("member", "member"),
        ("annotation", "picture"),
        ("space", "room"),
        ("curtain", "curtain"),
        ("proxy", "item"),
    ];
    for (k, v) in map {
        if class.contains(k) {
            return v;
        }
    }
    "element"
}

/// `isPinned(w, id)`: the element's `CadCraft_Pin` set says `Pinned`.
pub fn is_pinned(w: &mut W<'_>, id: Id) -> bool {
    match w.read_pset(id, PIN_PSET) {
        Ok(Some(ps)) => ps.get("Pinned").is_some_and(is_true),
        _ => false,
    }
}

/// `pinnedAmong(w, list)`: those of the ids that are pinned.
pub fn pinned_among(w: &mut W<'_>, list: &[Id]) -> Vec<Id> {
    list.iter().copied().filter(|id| is_pinned(w, *id)).collect()
}

/// A refusal from the pin guard: the catalog key (`model.pin.err`, `model.pin.err.prop`) and its fills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinErr {
    pub key: String,
    pub fill: Vec<(String, String)>,
    pub msg: String,
}

impl PinErr {
    pub fn fill_of(&self, k: &str) -> Option<&str> {
        self.fill.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
}

/// `pinWho(w, id)`: "Floor W-12" (the kind and tag or name).
pub fn pin_who(w: &mut W<'_>, id: Id) -> String {
    let kind = tr::t(&format!("model.pin.kind.{}", pin_kind_of(w, id)), &[]);
    let nm = match w.line(id).ok().flatten() {
        Some(line) => {
            let tag = line.get("Tag");
            let base = match tag {
                Some(v) if !matches!(v, crate::wapi::JV::Null) => v,
                _ => line.a("Name"),
            };
            base.text_or_empty().trim().to_string()
        }
        None => String::new(),
    };
    if nm.is_empty() { kind } else { format!("{kind} {nm}") }
}

/// `pinGuard(w, id)`: throws when the element is pinned (`model.pin.err`, fill `{kind}`).
pub fn pin_guard(w: &mut W<'_>, id: Id) -> Result<(), PinErr> {
    if !is_pinned(w, id) {
        return Ok(());
    }
    let kind = tr::t(&format!("model.pin.kind.{}", pin_kind_of(w, id)), &[]);
    let msg = tr::t("model.pin.err", &[("kind", &kind)]);
    Err(PinErr { key: "model.pin.err".into(), fill: vec![("kind".into(), kind)], msg })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_kinds_and_truth() {
        assert!(is_true(&P::Bool(true)));
        assert!(!is_true(&P::Bool(false)));
        assert!(is_true(&P::s("true")));
        assert!(is_true(&P::s(".T.")));
        assert!(!is_true(&P::s("1")));
        assert!(!is_true(&P::Undef));
    }
}
