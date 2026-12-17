//! 0.9 NOTES.1: the pure packing/adopting of a file's notes (notes-ui.js `packFor`/`adopt`, without the page/PDF store):
//! regular note markups stay in the file; private markups are sealed into one blob. The Notes tab UI and the file store
//! call these.

use serde_json::{Value, json};

use crate::json::{markup_from_value, markup_value};
use crate::model::Markup;
use crate::private_notes::{Keychain, clean_blob};

/// `packFor`'s result: the `scope: 'note'` markups (written in the clear) and an optional sealed blob of private ones.
#[derive(Debug, Default)]
pub struct PackedNotes {
    pub notes: Vec<Markup>,
    pub blob: Option<Value>,
}

/// Split `markups` into notes and private notes; seal the private ones under `writer` with the keychain.
pub fn pack_notes(markups: &[Markup], writer: &str, keychain: &mut Keychain) -> Result<PackedNotes, String> {
    let mut notes = Vec::new();
    let mut mine = Vec::new();
    for m in markups {
        match m.scope.as_deref() {
            Some("private") => mine.push(markup_value(m)),
            Some("note") => notes.push(m.clone()),
            _ => {}
        }
    }
    let blob = if mine.is_empty() {
        None
    } else {
        Some(keychain.seal_payload(&json!({"writer": writer, "markups": mine})).ok_or("notes: the keychain is locked")?)
    };
    Ok(PackedNotes { notes, blob })
}

/// `adopt`: open a sealed blob and return its private markups (an unreadable blob gives no markups).
pub fn adopt_blob(keychain: &Keychain, blob: &Value) -> Vec<Markup> {
    let clean = clean_blob(blob);
    let Some(p) = keychain.open_payload(&clean) else { return Vec::new() };
    let mut out = Vec::new();
    if let Some(list) = p.get("markups").and_then(Value::as_array) {
        for d in list {
            let mut m = markup_from_value(d);
            if m.scope.is_none() {
                m.scope = Some("private".into());
            }
            out.push(m);
        }
    }
    out
}

/// Both note scopes (a note or a private note).
pub fn is_note_markup(m: &Markup) -> bool {
    m.is_note() || m.is_private()
}

/// The notes of one sheet (the Notes tab's list when a sheet is shown).
pub fn notes_on_sheet<'a>(markups: &'a [Markup], sheet: &str) -> Vec<&'a Markup> {
    markups.iter().filter(|m| is_note_markup(m) && m.sheet() == sheet).collect()
}

/// `adoptAll`: every sealed blob's private markups, in the given order.
pub fn adopt_all(keychain: &Keychain, blobs: &[Value]) -> Vec<Markup> {
    blobs.iter().flat_map(|b| adopt_blob(keychain, b)).collect()
}

/// `packFor` without a host store: the note markups as JSON and `sealed` plus one new private blob.
pub fn pack_for(markups: &[Markup], writer: &str, keychain: &mut Keychain, sealed: &[Value]) -> Result<Value, String> {
    let p = pack_notes(markups, writer, keychain)?;
    let mut all = sealed.to_vec();
    if let Some(b) = p.blob {
        all.push(b);
    }
    Ok(json!({"notes": p.notes.iter().map(markup_value).collect::<Vec<_>>(), "sealed": all}))
}

/// `scopeControl`'s value for the Properties select: `''` (regular), `note` or `private`.
pub fn scope_value(m: &Markup) -> &'static str {
    match m.scope.as_deref() {
        Some("note") => "note",
        Some("private") => "private",
        _ => "",
    }
}

/// Choose a scope from that select (`''` clears it). Unknown values are refused.
pub fn set_scope(m: &mut Markup, value: &str) -> bool {
    match value {
        "" | "regular" => {
            m.scope = None;
            true
        }
        "note" => {
            m.scope = Some("note".into());
            true
        }
        "private" => {
            m.scope = Some("private".into());
            true
        }
        _ => false,
    }
}

/// `localStorage['markupcraft.notesShown'] != '0'`: notes are shown unless the stored value is "0".
pub fn notes_shown(stored: Option<&str>) -> bool {
    stored != Some("0")
}

/// The value to keep for the notes switch (`None` clears it; "0" turns notes off).
pub fn notes_shown_setting(shown: bool) -> Option<&'static str> {
    if shown { None } else { Some("0") }
}

/// "Save a clean copy": the markups without notes or private notes (the ones that may leave the app).
pub fn clean_copy(markups: &[Markup]) -> Vec<Markup> {
    markups.iter().filter(|m| !is_note_markup(m)).cloned().collect()
}

fn open_private(keychain: &Keychain, blob: &Value) -> Option<Vec<Markup>> {
    let p = keychain.open_payload(&clean_blob(blob))?;
    let list = p.get("markups")?.as_array()?;
    let mut out = Vec::new();
    for d in list {
        let mut m = markup_from_value(d);
        if m.scope.is_none() {
            m.scope = Some("private".into());
        }
        out.push(m);
    }
    Some(out)
}

/// `adopt`: open what this person can of the file's sealed and store blobs, returning the private markups and the blobs
/// that did not open (they stay on the file untouched).
pub fn adopt_lists(keychain: &Keychain, sealed: &[Value], store_blobs: &[Value]) -> (Vec<Markup>, Vec<Value>, Vec<Value>) {
    let mut add = Vec::new();
    let mut left_sealed = Vec::new();
    for b in sealed {
        match open_private(keychain, b) {
            Some(mut ms) => add.append(&mut ms),
            None => left_sealed.push(b.clone()),
        }
    }
    let mut left_store = Vec::new();
    for b in store_blobs {
        match open_private(keychain, b) {
            Some(mut ms) => add.append(&mut ms),
            None => left_store.push(b.clone()),
        }
    }
    (add, left_sealed, left_store)
}
