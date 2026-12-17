//! `history/ifc-journal.js` — autosave that writes what changed for an open IFC model (TakeoffCraft 0.11 PERF.24).
//! Host-free, like the JS: the document a person has is "the opened bytes + the edit map".
//!
//! An IfcFile's state is three things the journal reads: the bytes it was opened from, an `edits` map (id →
//! `{ type, params }`: written lines, new or replacing) and a `gone` set (removed ids). The journal writes:
//!
//!   `ifc-base`   the opened bytes + the edit map as it is now      (the edit map rows: `[id, type, params]`)
//!   `ifc-delta`  the lines whose edit changed since the last write, the edits taken away, the ids gone or back
//!   `ifc-whole`  the whole IFC as the app saves it: when the journal cannot say (a line that is not plain data,
//!                another source of change such as pictures embedded at save time, or another file)
//!
//! `plain(v)` is the JS's data test (null, string, boolean, finite number, arrays and plain objects, nesting to 40).
//! `size_of(rows)` is the JS's `sizeOf`: 24 per row + the type's UTF-16 length + `JSON.stringify(params)`'s.
//!
//! What is modelled:
//!   [`IfcDoc`]        a snapshot of what the journal reads: bytes, edits, gone and an identity `key` (the JS uses
//!                     the IfcFile object identity through a WeakMap; Rust has no safe object identity, so the
//!                     app gives each open file a key, and each [`IfcDoc::set`] gives the edit area a new revision
//!                     token standing for the JS's fresh `{ type, params }` object).
//!   [`IfcJournal`]    epoch, base, delta and their commits (`commit_base` / `commit_delta`), the same state machine.
//!   [`recover_ifc`]   a copy's base and changes (oldest first) back to the IFC's bytes, through the workspace's
//!                     IFC write model (`cc_io_ifc::model::IfcFile`: set, remove, save). The JS passes `IfcFile` in;
//!                     here it is that workspace reader/writer. Bytes are carried in the copy as an array of numbers
//!                     (the JSON projection of the JS `Uint8Array`).
//!
//! Spec gaps: the JS hooks `file()`, `whole()`, `forceWhole()` and `meta()` are closures and `whole()` is async; here
//! the caller passes the snapshot, the whole-IFC closure synchronously and the flags/meta per call. The JS's commit
//! closure in the "a changed line is not plain" whole fallback re-reads `f.edits` at commit time; here it is captured
//! when `delta` is called. `recover_ifc` has no clock: `time_stamp` is the caller's, as in the JS option.

use crate::jv::{len16, stringify, to_number, truthy};
use cc_io_ifc::model::IfcFile;
use cc_io_ifc::value::{JsStr, Value as IfcValue};
use serde_json::{Value, json};

pub const IFC_BASE: &str = "ifc-base";
pub const IFC_WHOLE: &str = "ifc-whole";
pub const IFC_DELTA: &str = "ifc-delta";

/// `plain(v, depth = 0)`: can the journal copy this value as plain data?
pub fn plain(v: &Value) -> bool {
    plain_at(Some(v), 0)
}

fn plain_at(v: Option<&Value>, depth: usize) -> bool {
    match v {
        None | Some(Value::Null) => true,
        Some(Value::String(_) | Value::Bool(_)) => true,
        Some(Value::Number(n)) => n.as_f64().is_some_and(f64::is_finite),
        Some(Value::Array(a)) => {
            if depth > 40 {
                return false;
            }
            a.iter().all(|x| plain_at(Some(x), depth.saturating_add(1)))
        }
        Some(Value::Object(o)) => {
            if depth > 40 {
                return false;
            }
            o.values().all(|x| plain_at(Some(x), depth.saturating_add(1)))
        }
    }
}

/// `sizeOf(rows)`: a row is `[id, type, params]`.
pub fn size_of(rows: &[Value]) -> f64 {
    let mut n = 0.0;
    for r in rows {
        n += 24.0;
        if let Some(Value::String(ty)) = r.get(1) {
            n += len16(ty) as f64;
        }
        if truthy(r.get(2)) {
            n += len16(&stringify(r.get(2).unwrap_or(&Value::Null))) as f64;
        }
    }
    n
}

/// One written line: the type, its step.js parameters and the revision token standing for the JS's edit object.
#[derive(Clone, Debug, PartialEq)]
pub struct DocEdit {
    pub ty: String,
    pub params: Value,
    pub rev: u64,
}

/// What the journal reads from an open IFC file.
#[derive(Clone, Debug, Default)]
pub struct IfcDoc {
    /// The file's identity (the JS uses the IfcFile object itself through a WeakMap).
    pub key: u64,
    /// The bytes the file was opened from.
    pub bytes: Vec<u8>,
    /// Created or replacing lines, in Map order.
    pub edits: Vec<(f64, DocEdit)>,
    /// Removed original ids, in Set order.
    pub gone: Vec<f64>,
}

impl IfcDoc {
    pub fn new(key: u64, bytes: Vec<u8>) -> IfcDoc {
        IfcDoc { key, bytes, edits: Vec::new(), gone: Vec::new() }
    }

    fn next_rev(&self) -> u64 {
        self.edits.iter().map(|(_, e)| e.rev).max().unwrap_or(0).saturating_add(1)
    }

    /// `IfcFile.set(id, type, params)`: a new line or a replacement (the type upper-cased, a fresh revision token).
    pub fn set(&mut self, id: f64, ty: &str, params: Value) -> f64 {
        let rev = self.next_rev();
        let up = ty.to_ascii_uppercase();
        match self.edits.iter_mut().find(|(k, _)| *k == id) {
            Some(slot) => slot.1 = DocEdit { ty: up, params, rev },
            None => self.edits.push((id, DocEdit { ty: up, params, rev })),
        }
        id
    }
}

fn row(id: f64, e: &DocEdit) -> Value {
    json!([id, e.ty, e.params])
}

fn bytes_json(bytes: &[u8]) -> Value {
    Value::Array(bytes.iter().map(|b| Value::from(u64::from(*b))).collect())
}

fn row_param_plain(r: &Value) -> bool {
    plain_at(r.get(2), 0)
}

/// The commit of a base copy.
#[derive(Clone, Debug, PartialEq)]
pub enum BaseCommit {
    /// `ifc-base`: the copy written holds these edits (id → revision) of this file's key.
    Base { key: u64, edits: Vec<(f64, u64)>, gone: Vec<f64> },
    /// `ifc-whole`: the copy holds no edit state.
    Whole,
}

/// A base copy (`ifc-base` or `ifc-whole`), its byte size and the data to commit once it reached storage.
#[derive(Clone, Debug)]
pub struct BaseOut {
    pub data: Value,
    pub size: f64,
    pub meta: Option<Value>,
    pub commit: BaseCommit,
}

/// The commit of a delta (or a whole copy taken as one change).
#[derive(Clone, Debug, PartialEq)]
pub enum DeltaCommit {
    /// Another file, no usable file, or `forceWhole()`: the copy replaces everything before it.
    WholeReset,
    /// A changed line was not plain: the whole IFC replaces everything before it; this file's edits are now written.
    WholeFromDoc { edits: Vec<(f64, u64)>, gone: Vec<f64> },
    /// `ifc-delta`: the edits taken (Some = written, None = removed) and the gone changes (true = gone, false = back).
    Delta { took: Vec<(f64, Option<u64>)>, took_gone: Vec<(f64, bool)> },
}

/// A change copy (`ifc-delta` or `ifc-whole`), its byte size and the data to commit once it reached storage.
#[derive(Clone, Debug)]
pub struct DeltaOut {
    pub data: Value,
    pub size: f64,
    pub meta: Option<Value>,
    pub commit: DeltaCommit,
}

/// The journal's state: what the copy on disk holds, for which file, and its epoch counters.
#[derive(Default)]
pub struct IfcJournal {
    next_id: u64,
    known: Vec<(u64, u64)>,
    whole_count: u64,
    written: Vec<(f64, u64)>,
    written_gone: Vec<f64>,
    written_for: Option<u64>,
}

fn set_written(written: &mut Vec<(f64, u64)>, id: f64, rev: u64) {
    match written.iter_mut().find(|(k, _)| *k == id) {
        Some(slot) => slot.1 = rev,
        None => written.push((id, rev)),
    }
}

impl IfcJournal {
    pub fn new() -> IfcJournal {
        IfcJournal::default()
    }

    fn id_of(&mut self, key: u64) -> u64 {
        if let Some((_, id)) = self.known.iter().find(|(k, _)| *k == key) {
            return *id;
        }
        self.next_id = self.next_id.saturating_add(1);
        let id = self.next_id;
        self.known.push((key, id));
        id
    }

    /// `epoch()`: `f<n>` for this open file, `w<n>` when there is no usable file or `forceWhole()`.
    pub fn epoch(&mut self, doc: Option<&IfcDoc>, force_whole: bool) -> String {
        match doc {
            Some(f) if !force_whole => format!("f{}", self.id_of(f.key)),
            _ => {
                self.whole_count = self.whole_count.saturating_add(1);
                format!("w{}", self.whole_count)
            }
        }
    }

    /// `base()`: the opened bytes + the edit map, or the whole IFC when that cannot be copied or `forceWhole()`.
    pub fn base(&mut self, doc: Option<&IfcDoc>, force_whole: bool, whole: &mut dyn FnMut() -> Vec<u8>, meta: Option<&Value>) -> BaseOut {
        if let Some(f) = doc.filter(|_| !force_whole) {
            let edits: Vec<Value> = f.edits.iter().map(|(id, e)| row(*id, e)).collect();
            if edits.iter().all(row_param_plain) {
                let gone: Vec<Value> = f.gone.iter().map(|id| Value::from(*id)).collect();
                let size = f.bytes.len() as f64 + size_of(&edits) + (f.gone.len() as f64) * 8.0;
                let data = json!({
                    "kind": IFC_BASE,
                    "bytes": bytes_json(&f.bytes),
                    "edits": edits,
                    "gone": gone,
                });
                let commit =
                    BaseCommit::Base { key: f.key, edits: f.edits.iter().map(|(id, e)| (*id, e.rev)).collect(), gone: f.gone.clone() };
                return BaseOut { data, size, meta: meta.cloned(), commit };
            }
        }
        let bytes = whole();
        let size = bytes.len() as f64;
        let data = json!({ "kind": IFC_WHOLE, "bytes": bytes_json(&bytes) });
        BaseOut { data, size, meta: meta.cloned(), commit: BaseCommit::Whole }
    }

    /// `delta()`: the edits, gone ids and lines changed since the last write, or None when nothing did.
    pub fn delta(
        &mut self,
        doc: Option<&IfcDoc>,
        force_whole: bool,
        whole: &mut dyn FnMut() -> Vec<u8>,
        meta: Option<&Value>,
    ) -> Option<DeltaOut> {
        let Some(f) = doc.filter(|_| !force_whole) else {
            return Some(whole_reset(whole, meta));
        };
        if self.written_for != Some(f.key) {
            return Some(whole_reset(whole, meta));
        }
        let mut set: Vec<Value> = Vec::new();
        let mut unset: Vec<Value> = Vec::new();
        let mut gone_add: Vec<Value> = Vec::new();
        let mut gone_del: Vec<Value> = Vec::new();
        let mut took: Vec<(f64, Option<u64>)> = Vec::new();
        let mut took_gone: Vec<(f64, bool)> = Vec::new();
        for (id, e) in &f.edits {
            let known = self.written.iter().find(|(k, _)| k == id).map(|(_, r)| *r);
            if known != Some(e.rev) {
                set.push(row(*id, e));
                took.push((*id, Some(e.rev)));
            }
        }
        for (id, _) in &self.written {
            if !f.edits.iter().any(|(k, _)| k == id) {
                unset.push(Value::from(*id));
                took.push((*id, None));
            }
        }
        for id in &f.gone {
            if !self.written_gone.iter().any(|x| x == id) {
                gone_add.push(Value::from(*id));
                took_gone.push((*id, true));
            }
        }
        for id in &self.written_gone {
            if !f.gone.iter().any(|x| x == id) {
                gone_del.push(Value::from(*id));
                took_gone.push((*id, false));
            }
        }
        if set.is_empty() && unset.is_empty() && gone_add.is_empty() && gone_del.is_empty() {
            return None;
        }
        if !set.iter().all(row_param_plain) {
            let bytes = whole();
            let size = bytes.len() as f64;
            let data = json!({ "kind": IFC_WHOLE, "bytes": bytes_json(&bytes) });
            let commit = DeltaCommit::WholeFromDoc { edits: f.edits.iter().map(|(id, e)| (*id, e.rev)).collect(), gone: f.gone.clone() };
            return Some(DeltaOut { data, size, meta: meta.cloned(), commit });
        }
        let size = size_of(&set) + ((unset.len() + gone_add.len() + gone_del.len()) as f64) * 8.0;
        let data = json!({
            "kind": IFC_DELTA,
            "v": 1,
            "set": set,
            "unset": unset,
            "goneAdd": gone_add,
            "goneDel": gone_del,
        });
        Some(DeltaOut { data, size, meta: meta.cloned(), commit: DeltaCommit::Delta { took, took_gone } })
    }

    /// Call once the base copy reached storage.
    pub fn commit_base(&mut self, out: &BaseOut) {
        match &out.commit {
            BaseCommit::Base { key, edits, gone } => {
                self.written = edits.clone();
                self.written_gone = gone.clone();
                self.written_for = Some(*key);
            }
            BaseCommit::Whole => {
                self.written.clear();
                self.written_gone.clear();
                self.written_for = None;
            }
        }
    }

    /// Call once the delta reached storage.
    pub fn commit_delta(&mut self, out: &DeltaOut) {
        match &out.commit {
            DeltaCommit::WholeReset => {
                self.written.clear();
                self.written_gone.clear();
                self.written_for = None;
            }
            DeltaCommit::WholeFromDoc { edits, gone } => {
                self.written = edits.clone();
                self.written_gone = gone.clone();
            }
            DeltaCommit::Delta { took, took_gone } => {
                for (id, rev) in took {
                    match rev {
                        Some(rev) => set_written(&mut self.written, *id, *rev),
                        None => self.written.retain(|(k, _)| k != id),
                    }
                }
                for (id, on) in took_gone {
                    if *on {
                        if !self.written_gone.contains(id) {
                            self.written_gone.push(*id);
                        }
                    } else {
                        self.written_gone.retain(|x| x != id);
                    }
                }
            }
        }
    }
}

fn whole_reset(whole: &mut dyn FnMut() -> Vec<u8>, meta: Option<&Value>) -> DeltaOut {
    let bytes = whole();
    let size = bytes.len() as f64;
    let data = json!({ "kind": IFC_WHOLE, "bytes": bytes_json(&bytes) });
    DeltaOut { data, size, meta: meta.cloned(), commit: DeltaCommit::WholeReset }
}

// ---- recovery ----

fn bytes_of(v: Option<&Value>) -> Vec<u8> {
    match v {
        Some(Value::Array(a)) => a.iter().map(byte_of).collect(),
        _ => Vec::new(),
    }
}

fn byte_of(x: &Value) -> u8 {
    let f = to_number(Some(x));
    let t = if f.is_finite() { f.trunc() } else { 0.0 };
    let m = t.rem_euclid(256.0);
    (0u8..=255).find(|b| f64::from(*b) == m).unwrap_or(0)
}

fn id_of_number(x: &Value) -> Option<f64> {
    x.as_f64().filter(|v| v.is_finite())
}

fn rows_of(v: Option<&Value>, err: &str) -> Result<Vec<(f64, String, Value)>, String> {
    let mut out = Vec::new();
    let Some(Value::Array(rows)) = v else {
        return if v.is_none_or(Value::is_null) { Ok(out) } else { Err(err.to_string()) };
    };
    for r in rows {
        let Some(a) = r.as_array() else { return Err(err.to_string()) };
        let (Some(id), Some(ty)) = (a.first().and_then(id_of_number), a.get(1).and_then(Value::as_str)) else {
            return Err(err.to_string());
        };
        out.push((id, ty.to_string(), a.get(2).cloned().unwrap_or(Value::Null)));
    }
    Ok(out)
}

fn ids_of(v: Option<&Value>, err: &str) -> Result<Vec<f64>, String> {
    let mut out = Vec::new();
    let Some(Value::Array(ids)) = v else {
        return if v.is_none_or(Value::is_null) { Ok(out) } else { Err(err.to_string()) };
    };
    for x in ids {
        let Some(id) = id_of_number(x) else { return Err(err.to_string()) };
        out.push(id);
    }
    Ok(out)
}

fn edit_set(edits: &mut Vec<(f64, String, Value)>, id: f64, ty: String, params: Value) {
    match edits.iter_mut().find(|(k, _, _)| *k == id) {
        Some(slot) => {
            slot.1 = ty;
            slot.2 = params;
        }
        None => edits.push((id, ty, params)),
    }
}

fn start_copy(d: &Value, bytes: &mut Vec<u8>, edits: &mut Vec<(f64, String, Value)>, gone: &mut Vec<f64>) -> Result<(), String> {
    let kind = d.get("kind").and_then(Value::as_str).unwrap_or("");
    if kind != IFC_BASE && kind != IFC_WHOLE {
        return Err("Not an IFC copy.".to_string());
    }
    *bytes = bytes_of(d.get("bytes"));
    edits.clear();
    gone.clear();
    if kind == IFC_BASE {
        for (id, ty, params) in rows_of(d.get("edits"), "Not an IFC copy.")? {
            edit_set(edits, id, ty, params);
        }
        for id in ids_of(d.get("gone"), "Not an IFC copy.")? {
            if !gone.contains(&id) {
                gone.push(id);
            }
        }
    }
    Ok(())
}

/// JSON (the journal's step.js values) back to the workspace IFC writer's value.
fn to_ifc_value(v: &Value) -> Result<IfcValue, String> {
    match v {
        Value::Null => Ok(IfcValue::Null),
        Value::Bool(b) => Ok(IfcValue::Enum(if *b { "T" } else { "F" }.into())),
        Value::Number(n) => match n.as_f64() {
            Some(x) if x.is_finite() => Ok(IfcValue::Num(x)),
            _ => Err(format!("Cannot write value {}", stringify(v))),
        },
        Value::String(s) => Ok(IfcValue::Str(JsStr::Utf8(s.clone().into_boxed_str()))),
        Value::Array(a) => {
            let mut out = Vec::with_capacity(a.len());
            for x in a {
                out.push(to_ifc_value(x)?);
            }
            Ok(IfcValue::List(out.into_boxed_slice()))
        }
        Value::Object(o) => {
            if let Some(Value::Number(r)) = o.get("ref") {
                return match r.as_f64() {
                    Some(x) if x.is_finite() => Ok(IfcValue::Ref(x)),
                    _ => Err(format!("Cannot write value {}", stringify(v))),
                };
            }
            if let Some(Value::String(e)) = o.get("enum") {
                return Ok(IfcValue::Enum(e.clone().into_boxed_str()));
            }
            if let Some(Value::String(b)) = o.get("bin") {
                return Ok(IfcValue::Bin(b.clone().into_boxed_str()));
            }
            if let Some(Value::String(t)) = o.get("typed") {
                let inner = to_ifc_value(o.get("value").unwrap_or(&Value::Null))?;
                return Ok(IfcValue::Typed(Box::new((t.clone().into_boxed_str(), inner))));
            }
            if o.get("derived") == Some(&Value::Bool(true)) {
                return Ok(IfcValue::Derived);
            }
            Err(format!("Cannot write value {}", stringify(v)))
        }
    }
}

/// `recoverIfc(rec, IfcFile, { timeStamp })`: a copy's base and changes (oldest first) as the IFC's bytes.
/// `time_stamp` is the caller's clock ("YYYY-MM-DDTHH:MM:SS"); None keeps the header's time stamp (`save(None)`).
pub fn recover_ifc(rec: &Value, time_stamp: Option<&str>) -> Result<Vec<u8>, String> {
    let mut bytes: Vec<u8> = Vec::new();
    let mut edits: Vec<(f64, String, Value)> = Vec::new();
    let mut gone: Vec<f64> = Vec::new();
    let Some(data) = rec.get("data") else {
        return Err("Not an IFC copy.".to_string());
    };
    start_copy(data, &mut bytes, &mut edits, &mut gone)?;
    if let Some(Value::Array(segs)) = rec.get("segments") {
        for s in segs {
            let kind = s.get("kind").and_then(Value::as_str).unwrap_or("");
            if kind == IFC_WHOLE {
                start_copy(s, &mut bytes, &mut edits, &mut gone)?;
                continue;
            }
            if kind != IFC_DELTA {
                return Err("Not an IFC change.".to_string());
            }
            for (id, ty, params) in rows_of(s.get("set"), "Not an IFC change.")? {
                edit_set(&mut edits, id, ty, params);
            }
            for id in ids_of(s.get("unset"), "Not an IFC change.")? {
                edits.retain(|(k, _, _)| *k != id);
            }
            for id in ids_of(s.get("goneAdd"), "Not an IFC change.")? {
                if !gone.contains(&id) {
                    gone.push(id);
                }
            }
            for id in ids_of(s.get("goneDel"), "Not an IFC change.")? {
                gone.retain(|x| *x != id);
            }
        }
    }
    if edits.is_empty() && gone.is_empty() {
        return Ok(bytes);
    }
    let mut f = IfcFile::open(&bytes).map_err(|e| e.to_string())?;
    for (id, ty, params) in &edits {
        let Value::Array(attrs) = params else {
            return Err(format!("Cannot write value {}", stringify(params)));
        };
        let mut p = Vec::with_capacity(attrs.len());
        for x in attrs {
            p.push(to_ifc_value(x)?);
        }
        f.set(*id, ty, p).map_err(|e| e.to_string())?;
    }
    for id in &gone {
        if !edits.iter().any(|(k, _, _)| k == id) {
            let _ = f.remove(*id);
        }
    }
    f.version = f.version.wrapping_add(1);
    f.save(time_stamp).map_err(|e| e.to_string())
}
