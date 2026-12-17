//! `live-classroom.js`'s pure helpers (0.9 ED.3): the limits, the wire envelope, what the host's window refuses before
//! it commits and the "ago" words. The crypto (`seal`/`open`, pair keys), the teacher's store and the class room UI are
//! elsewhere. `b` (the sealed bytes) is a JSON array of bytes here; anything else is malformed.

use crate::jv;
use serde_json::{Map, Value, json};

pub const CLASS_VERSION: f64 = 1.0;
/// ms: a student's window makes one picture at most this often
pub const THUMB_EVERY: f64 = 5000.0;
/// ms: the teacher's window ignores a picture that comes sooner after the last one
pub const THUMB_MIN_GAP: f64 = 2500.0;
pub const THUMB_W: f64 = 192.0;
pub const THUMB_H: f64 = 120.0;
/// bytes
pub const MAX_THUMB: f64 = 32.0 * 1024.0;
/// bytes of a student's snapshot that may be sent
pub const MAX_COPY: f64 = 3.0 * 1024.0 * 1024.0;
/// bytes per snapshot piece (an edit may carry 1 MB)
pub const CHUNK: f64 = 400.0 * 1024.0;
/// edits between a student's fresh snapshots
pub const SNAP_EVERY: f64 = 100.0;
/// bytes of edits kept after a snapshot before the teacher asks for a new one
pub const OPS_KEEP: f64 = 1024.0 * 1024.0;

/// `isClsOp(o)`: a class op is an object whose `op` is `cls`.
pub fn is_cls_op(o: Option<&Value>) -> bool {
    let Some(m) = o.and_then(Value::as_object) else { return false };
    jv::str(m.get("op")) == Some("cls")
}

/// `wireOp(room, dir, kind, sealed, x)`: one class op as the server and every other client see it — opaque; `x` ties it
/// to this window's own plain copy.
pub fn wire_op(room: &str, dir: &str, kind: &str, sealed: Value, x: Option<&str>) -> Value {
    let mut m = Map::new();
    m.insert("op".into(), Value::from("cls"));
    m.insert("r".into(), Value::from(room));
    m.insert("d".into(), Value::from(dir));
    m.insert("k".into(), Value::from(kind));
    m.insert("b".into(), sealed);
    if let Some(x) = x {
        m.insert("x".into(), Value::from(x));
    }
    Value::Object(m)
}

fn room_ok(s: &str) -> bool {
    let mut c = s.chars();
    if c.next() != Some('s') {
        return false;
    }
    let rest: Vec<char> = c.collect();
    (1..=9).contains(&rest.len()) && rest.iter().all(|ch| ch.is_ascii_digit())
}

/// `checkWireOps(ops)`: what the host's window refuses before it commits (adapter.validate): None when the list is
/// fine, else `"malformed"` or `"too big"`.
pub fn check_wire_ops(ops: Option<&Value>) -> Option<&'static str> {
    let Some(a) = ops.and_then(Value::as_array) else { return Some("malformed") };
    if a.is_empty() || a.len() > 8 {
        return Some("malformed");
    }
    for o in a {
        if !is_cls_op(Some(o)) {
            return Some("malformed");
        }
        let room = o.get("r").and_then(Value::as_str).unwrap_or("");
        if !room_ok(room) {
            return Some("malformed");
        }
        if !matches!(jv::str(o.get("d")), Some("s" | "t")) {
            return Some("malformed");
        }
        match o.get("k").and_then(Value::as_str) {
            Some(k) if k.chars().count() <= 2 => {}
            _ => return Some("malformed"),
        }
        let Some(n) = o.get("b").and_then(Value::as_array).map(Vec::len) else { return Some("malformed") };
        if n > 900 * 1024 {
            return Some("too big");
        }
    }
    None
}

/// `agoParts(ms)`: "3 min ago" words as `(key, n)`.
pub fn ago_parts(ms: f64) -> (&'static str, f64) {
    let s = (ms / 1000.0).round().max(0.0);
    if s < 90.0 {
        return ("live.cr.ago.s", s);
    }
    let m = (s / 60.0).round();
    if m < 90.0 {
        return ("live.cr.ago.m", m);
    }
    ("live.cr.ago.h", (m / 60.0).round())
}

/// The plain copies of this window's own sealed edits kept so a rollback or undo can apply them (`MAX_KEEP` of
/// `live-classroom.js`).
pub const MAX_KEEP: usize = 4000;

/// What `foreign(o)` does with a class op from someone else: the teacher ingests a student's op in the `'s'`
/// direction (whose `r` names the student, `s<client>`), a student lets the teacher's `'t'` op for their own room in,
/// anything else is ignored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Foreign {
    /// The teacher's window ingests the op as from this client (the number after the room's `s`).
    Ingest(f64),
    /// A student's window opens the teacher's payload for its room.
    Teacher,
    Ignore,
}

fn room_of(c: f64) -> String {
    format!("s{}", c as u64)
}

/// `foreign(o)`'s decision by mode (`"host"` or `"in"` in the class room, anything else is the ordinary session):
/// the teacher only takes `'s'` ops whose room `s<c>` is a positive client other than this window; a student only
/// takes `'t'` ops for its own room.
pub fn foreign_route(mode: &str, o: Option<&Value>, me: f64) -> Foreign {
    let Some(o) = o else { return Foreign::Ignore };
    if mode == "host" {
        if jv::str(o.get("d")) != Some("s") {
            return Foreign::Ignore;
        }
        let rest = jv::str(o.get("r")).unwrap_or("").trim_start_matches('s');
        let c = rest.parse::<f64>().unwrap_or(f64::NAN);
        if !c.is_finite() || c == 0.0 || c == me {
            return Foreign::Ignore;
        }
        Foreign::Ingest(c)
    } else if mode == "in" && jv::str(o.get("d")) == Some("t") && jv::str(o.get("r")) == Some(room_of(me).as_str()) {
        Foreign::Teacher
    } else {
        Foreign::Ignore
    }
}

/// One edit the teacher's store kept: a student's (`i`, ops, size) or the teacher's own while helping (`i` = 0, `j`,
/// ops, size).
#[derive(Debug, Clone)]
pub struct KeptOp {
    pub i: f64,
    pub j: f64,
    pub ops: Value,
    pub size: f64,
}

/// A snapshot being received in pieces (`onSnapPiece`): its id, how many pieces, those that are in, its encoding and the
/// edit counts it covers.
#[derive(Debug, Clone)]
pub struct Parts {
    pub id: Value,
    pub of: usize,
    pub got: Vec<Option<Vec<u8>>>,
    pub enc: String,
    pub upto: f64,
    pub tj: f64,
}

/// One room of the teacher's store: the student's copy — the snapshot, the edits since, the times and the picture —
/// and what the teacher saw of it.
#[derive(Debug, Clone)]
pub struct ClassRoom {
    pub r: String,
    pub c: f64,
    pub name: String,
    pub edits: f64,
    pub last_edit: f64,
    pub thumb: Option<Value>,
    pub thumb_at: f64,
    pub thumbs: f64,
    pub thumbs_dropped: f64,
    pub snap: Option<Value>,
    pub snap_at: f64,
    pub ops: Vec<KeptOp>,
    pub ops_bytes: f64,
    pub parts: Option<Parts>,
    pub tsent: f64,
    pub big: bool,
    pub seen_i: f64,
    pub want_snap: bool,
    pub gaps: f64,
}

impl ClassRoom {
    fn new(r: &str, c: f64, name: &str) -> Self {
        ClassRoom {
            r: r.to_string(),
            c,
            name: name.to_string(),
            edits: 0.0,
            last_edit: 0.0,
            thumb: None,
            thumb_at: 0.0,
            thumbs: 0.0,
            thumbs_dropped: 0.0,
            snap: None,
            snap_at: 0.0,
            ops: Vec::new(),
            ops_bytes: 0.0,
            parts: None,
            tsent: 0.0,
            big: false,
            seen_i: 0.0,
            want_snap: false,
            gaps: 0.0,
        }
    }
}

/// The teacher's store (`ClassStore` of `live-classroom.js`): the copies, edit times and pictures, memory only. `now`
/// is the clock (`Date.now` in the JS); `sizeOfOps` is [`crate::msgpack_len::packed_len`].
#[derive(Debug, Clone, Default)]
pub struct ClassStore {
    pub rooms: std::collections::BTreeMap<String, ClassRoom>,
}

fn safe_int(v: Option<&Value>) -> Option<f64> {
    let f = v.and_then(Value::as_f64)?;
    (f.is_finite() && f.fract() == 0.0 && f.abs() <= 9007199254740991.0).then_some(f)
}

fn bytes_of(v: Option<&Value>) -> Option<Vec<u8>> {
    let a = v.and_then(Value::as_array)?;
    let mut out: Vec<u8> = Vec::with_capacity(a.len());
    for x in a {
        let n = x.as_f64()?;
        if !(0.0..=255.0).contains(&n) || n.fract() != 0.0 {
            return None;
        }
        out.push(n as u8);
    }
    Some(out)
}

fn bytes_json(b: &[u8]) -> Value {
    Value::Array(b.iter().map(|x| Value::from(*x)).collect())
}

impl ClassStore {
    /// `room(r, c, name)`: the room's record, made when it is new; `c` and `name` update an existing one when given.
    pub fn room(&mut self, r: &str, c: f64, name: &str) -> &mut ClassRoom {
        let e = self.rooms.entry(r.to_string()).or_insert_with(|| ClassRoom::new(r, c, name));
        if c != 0.0 {
            e.c = c;
        }
        if !name.is_empty() {
            e.name = name.to_string();
        }
        e
    }

    /// `onOps(r, { i, ops })`: a student's edit — counted, timed and kept after the snapshot it follows. False for a
    /// repeat or a malformed one; a gap in the numbers asks for a fresh snapshot.
    pub fn on_ops(&mut self, r: &str, p: Option<&Value>, now: f64) -> bool {
        let x = self.room(r, 0.0, "");
        let Some(p) = p else { return false };
        let Some(ops) = p.get("ops").filter(|o| o.is_array()) else { return false };
        let Some(i) = safe_int(p.get("i")) else { return false };
        if i <= 0.0 {
            return false;
        }
        if i <= x.seen_i {
            return false;
        }
        if x.seen_i != 0.0 && i != x.seen_i + 1.0 {
            x.gaps += 1.0;
            x.want_snap = true;
        }
        x.seen_i = i;
        let size = crate::msgpack_len::packed_len(ops);
        x.ops.push(KeptOp { i, j: 0.0, ops: ops.clone(), size });
        x.ops_bytes += size;
        x.edits += 1.0;
        x.last_edit = now;
        if x.ops_bytes > OPS_KEEP {
            x.want_snap = true;
        }
        true
    }

    /// `onTeacherOps(r, ops)`: the teacher's own edit while helping, kept so the copy has it; returns `tsent`.
    pub fn on_teacher_ops(&mut self, r: &str, ops: &Value) -> f64 {
        let x = self.room(r, 0.0, "");
        x.tsent += 1.0;
        let size = crate::msgpack_len::packed_len(ops);
        let j = x.tsent;
        x.ops.push(KeptOp { i: 0.0, j, ops: ops.clone(), size });
        x.ops_bytes += size;
        j
    }

    /// `onSnapPiece(r, { id, i, of, enc, upto, tj, data })`: one piece of a snapshot; the assembled snapshot
    /// `{ bytes, enc, upto, tj }` when the last piece comes in, else None.
    pub fn on_snap_piece(&mut self, r: &str, p: Option<&Value>) -> Option<Value> {
        let x = self.room(r, 0.0, "");
        let p = p?;
        let of = safe_int(p.get("of"))?;
        if !(1.0..=64.0).contains(&of) {
            return None;
        }
        let i = safe_int(p.get("i"))?;
        if i < 0.0 || i >= of {
            return None;
        }
        let data = bytes_of(p.get("data"))?;
        let of = of as usize;
        let i = i as usize;
        let same_id = x.parts.as_ref().is_some_and(|pt| jv::strict_eq(Some(&pt.id), p.get("id")));
        if !same_id {
            x.parts = Some(Parts {
                id: p.get("id").cloned().unwrap_or(Value::Null),
                of,
                got: vec![None; of],
                enc: jv::str(p.get("enc")).unwrap_or("").to_string(),
                upto: jv::num(p.get("upto")).unwrap_or(0.0).trunc(),
                tj: jv::num(p.get("tj")).unwrap_or(0.0).trunc(),
            });
        }
        let parts = x.parts.as_mut()?;
        if parts.got.len() != of {
            x.parts = None;
            return None;
        }
        parts.got[i] = Some(data);
        if parts.got.iter().filter(|g| g.is_some()).count() < parts.of {
            return None;
        }
        let parts = x.parts.take()?;
        let mut bytes: Vec<u8> = Vec::new();
        for g in &parts.got {
            bytes.extend_from_slice(g.as_ref()?);
        }
        Some(json!({
            "bytes": bytes_json(&bytes),
            "enc": parts.enc,
            "upto": parts.upto,
            "tj": parts.tj,
        }))
    }

    /// `setSnapshot(r, raw, upto, tj)`: the decoded snapshot replaces the copy; edits it already contains are dropped
    /// (the student's up to `upto`, the teacher's up to `tj`), later ones stay.
    pub fn set_snapshot(&mut self, r: &str, raw: Value, upto: f64, tj: f64, now: f64) {
        let x = self.room(r, 0.0, "");
        x.snap = Some(raw);
        x.snap_at = now;
        x.want_snap = false;
        x.ops.retain(|o| if o.j != 0.0 { o.j > tj } else { o.i > upto });
        x.ops_bytes = x.ops.iter().map(|o| o.size).sum();
        x.big = false;
    }

    /// `onThumb(r, { img, w, h })`: a picture — ignored when it follows the last one too soon (< 2500 ms), is over
    /// 32 KiB or under 8 bytes, or is not a JPEG, PNG or WebP.
    pub fn on_thumb(&mut self, r: &str, p: Option<&Value>, now: f64) -> bool {
        let x = self.room(r, 0.0, "");
        let Some(p) = p else { return false };
        let Some(img) = p.get("img") else { return false };
        let Some(len) = img.as_array().map(Vec::len) else { return false };
        if len > MAX_THUMB as usize || len < 8 {
            return false;
        }
        let Some(sig) = bytes_of(Some(img)) else { return false };
        let t = now;
        if x.thumb_at != 0.0 && t - x.thumb_at < THUMB_MIN_GAP {
            x.thumbs_dropped += 1.0;
            return false;
        }
        let jpeg = sig.first() == Some(&0xff) && sig.get(1) == Some(&0xd8);
        let png = sig.first() == Some(&0x89) && sig.get(1) == Some(&0x50);
        let webp = sig.first() == Some(&0x52) && sig.get(1) == Some(&0x49) && sig.get(8) == Some(&0x57);
        if !(jpeg || png || webp) {
            return false;
        }
        let w = jv::num(p.get("w")).map(|v| v.trunc().min(512.0)).unwrap_or(0.0);
        let h = jv::num(p.get("h")).map(|v| v.trunc().min(512.0)).unwrap_or(0.0);
        let mime = if jpeg {
            "image/jpeg"
        } else if png {
            "image/png"
        } else {
            "image/webp"
        };
        x.thumb = Some(json!({ "img": img, "w": w, "h": h, "mime": mime }));
        x.thumb_at = t;
        x.thumbs += 1.0;
        true
    }

    /// `copy(r)`: the snapshot and the edits after it (to load into a window), or None while no snapshot has come.
    pub fn copy(&self, r: &str) -> Option<Value> {
        let x = self.rooms.get(r)?;
        let snap = x.snap.as_ref()?;
        Some(json!({ "snap": snap, "ops": x.ops.iter().map(|o| o.ops.clone()).collect::<Vec<Value>>() }))
    }

    /// `forget(r)`: one room goes.
    pub fn forget(&mut self, r: &str) {
        self.rooms.remove(r);
    }

    /// `clear()`: every room goes.
    pub fn clear(&mut self) {
        self.rooms.clear();
    }
}

/// One student's row in the class room panel (`roster()` of `live-classroom.js`): their room key `s<c>` and client,
/// the cleaned name, the state ("in" when their presence says `cls.ok === 1`, "away" when the peer is gone, else
/// "joined"), the room's last edit and edit count, its picture, whether their snapshot is too big or absent, and
/// whether the teacher is looking at / helping in this room.
#[derive(Debug, Clone)]
pub struct StudentRow {
    pub r: String,
    pub c: f64,
    pub name: String,
    pub state: &'static str,
    pub last_edit: f64,
    pub edits: f64,
    pub thumb: Option<Value>,
    pub big: bool,
    pub has_copy: bool,
    pub looking: bool,
    pub helping: bool,
}

fn gone_peer(p: &Value) -> bool {
    p.is_null() || matches!(jv::str(p.get("state")), Some("gone" | "removed" | "left"))
}

/// `others()` of the class room controller: the students the teacher manages — the peers other than this window, the
/// host and the assistants (`of`) that are not gone.
pub fn others_of(peers: &[(f64, Value)], me: f64) -> Vec<(f64, Value)> {
    peers
        .iter()
        .filter(|(c, p)| {
            *c != me && !gone_peer(p) && !p.get("of").is_some_and(|v| jv::truthy(Some(v))) && jv::str(p.get("role")) != Some("host")
        })
        .cloned()
        .collect()
}

/// `roster()`: the students in the class, sorted by name (the JS `localeCompare`, approximated case-insensitively)
/// then by client. Their presence `cls` says whether they are in the class (`ok === 1`) and whether their snapshot is
/// too big (`big`); `rooms` is the teacher's store and `looking`/`helping` the teacher's own state.
pub fn roster(
    peers: &[(f64, Value)],
    presence: &[(f64, Value)],
    rooms: &std::collections::BTreeMap<String, ClassRoom>,
    me: f64,
    looking: &str,
    helping: bool,
) -> Vec<StudentRow> {
    let mut out: Vec<StudentRow> = Vec::new();
    for (c, p) in others_of(peers, me) {
        let q = presence.iter().find(|(x, _)| *x == c).map(|(_, v)| v);
        let cls = q.and_then(|v| v.get("cls")).filter(|v| !v.is_null());
        let r = format!("s{}", c as u64);
        let room = rooms.get(&r);
        let in_class = cls.and_then(|cl| jv::num(cl.get("ok"))) == Some(1.0);
        let state = if jv::str(p.get("state")) == Some("gone") {
            "away"
        } else if in_class {
            "in"
        } else {
            "joined"
        };
        let big = cls.is_some_and(|cl| cl.get("big").is_some_and(|v| jv::truthy(Some(v)))) || room.is_some_and(|x| x.big);
        let name = crate::live_presence::clean_name(p.get("name"), 24);
        let here = looking == r.as_str();
        out.push(StudentRow {
            r,
            c,
            name: if name.is_empty() { "?".to_string() } else { name },
            state,
            last_edit: room.map(|x| x.last_edit).unwrap_or(0.0),
            edits: room.map(|x| x.edits).unwrap_or(0.0),
            thumb: room.and_then(|x| x.thumb.clone()),
            big,
            has_copy: room.is_some_and(|x| x.snap.is_some()),
            looking: !looking.is_empty() && here,
            helping: helping && !looking.is_empty() && here,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.c.total_cmp(&b.c)));
    out
}

/// `counts()`: how many students are in the class (`in`) and how many are listed.
pub fn counts(rows: &[StudentRow]) -> (usize, usize) {
    (rows.iter().filter(|x| x.state == "in").count(), rows.len())
}

/// `start()`'s preconditions: this window must be the host (`role`) and no student may be in the session yet (`busy`).
/// Ok when the class room can start; the reason word otherwise.
pub fn can_start(role: &str, students: usize) -> Result<(), &'static str> {
    if role != "host" {
        return Err("role");
    }
    if students > 0 {
        return Err("busy");
    }
    Ok(())
}

/// The controller's own sealed edits (`keep`, `xid`, `opsSent`, `tcount`, `sinceSnap`, `thumbDirty` of
/// `live-classroom.js`): each edit of this window gets an x number and its plain ops are kept (the newest
/// [`MAX_KEEP`] of them), with the inverse's x when one was made. Sealing a student's edit (`"s"`) numbers its `i`
/// and marks a snapshot due (`sinceSnap` + 1, `thumbDirty`); the teacher's (`"t"`) numbers its `j`.
#[derive(Debug, Clone, Default)]
pub struct SealedEdits {
    next_x: f64,
    keep: std::collections::BTreeMap<u64, Value>,
    inv: std::collections::BTreeMap<u64, u64>,
    pub ops_sent: f64,
    pub t_count: f64,
    pub since_snap: f64,
    pub thumb_dirty: bool,
}

impl SealedEdits {
    /// `sealedEdit`'s x: the next number, its plain ops kept; the oldest x goes once there are more than
    /// [`MAX_KEEP`] (as the JS `keep` map's first key does).
    pub fn add(&mut self, ops: Value) -> u64 {
        self.next_x += 1.0;
        let x = self.next_x as u64;
        self.keep.insert(x, ops);
        while self.keep.len() > MAX_KEEP {
            let Some(k) = self.keep.keys().next().copied() else { break };
            self.keep.remove(&k);
            self.inv.remove(&k);
        }
        x
    }

    /// `isOwn`'s `keep.has(o.x)`: the x is one of this window's kept edits (0 never is).
    pub fn has(&self, x: f64) -> bool {
        x > 0.0 && self.keep.contains_key(&(x as u64))
    }

    /// The kept plain ops of an x.
    pub fn ops(&self, x: f64) -> Option<&Value> {
        self.keep.get(&(x as u64))
    }

    /// `keep.get(fwd.x).inv = inv`: the inverse's x beside the forward's.
    pub fn set_inv(&mut self, x: u64, inv_x: u64) {
        if self.keep.contains_key(&x) {
            self.inv.insert(x, inv_x);
        }
    }

    /// The inverse x of a kept edit, when one was made.
    pub fn inv_of(&self, x: u64) -> Option<u64> {
        self.inv.get(&x).copied()
    }

    /// The sealed payload the wire reads (`sealedEdit`'s `b` getter): `{ k: "O", i, ops }` for a student's edit
    /// (counting `opsSent` and marking a snapshot due) or `{ k: "O", j, ops }` for the teacher's. None for an x not
    /// kept.
    pub fn payload(&mut self, x: f64, dir: &str) -> Option<Value> {
        let ops = self.keep.get(&(x as u64))?.clone();
        if dir == "s" {
            self.ops_sent += 1.0;
            self.since_snap += 1.0;
            self.thumb_dirty = true;
            Some(json!({ "k": "O", "i": self.ops_sent, "ops": ops }))
        } else {
            self.t_count += 1.0;
            Some(json!({ "k": "O", "j": self.t_count, "ops": ops }))
        }
    }
}

/// `isOwn(o)` of the class room wrapper: a class op is this window's own when its `x` is in `keep` (the plain copies of
/// the edits this window sent) and its direction `d` is the one this window sends (`shared_dir`: "s" for a student in
/// the class, "t" for the teacher while helping).
pub fn is_own(o: Option<&Value>, keep: &[f64], shared_dir: &str) -> bool {
    let Some(o) = o else { return false };
    let x = jv::num(o.get("x")).filter(|x| *x != 0.0);
    let mine = x.is_some_and(|x| keep.iter().any(|k| *k == x));
    mine && jv::str(o.get("d")) == Some(shared_dir)
}

/// The class room wrapper's `validate(ops)` (`wrapped.validate` in `live-classroom.js`): in an ordinary session
/// (`mode_off`) a list without class ops goes to the app's own verdict; a list with class ops is judged by
/// [`check_wire_ops`] alone (`malformed` / `too big`), so a class op never reaches the app's model; when the app has no
/// validate (`inner` None) an ordinary list is fine. `inner` is the app's own verdict for the list (or None).
pub fn validate_ops(mode_off: bool, ops: &[Value], inner: Option<String>) -> Option<String> {
    let has_cls = ops.iter().any(|o| is_cls_op(Some(o)));
    if mode_off && !has_cls && inner.is_some() {
        return inner;
    }
    if has_cls {
        return check_wire_ops(Some(&Value::Array(ops.to_vec()))).map(str::to_string);
    }
    inner
}

/// What a student's opened payload does to the teacher's store (`ingest(o, c)` in `live-classroom.js`): an edit kept
/// (and whether the teacher looking in applies its ops, and whether a fresh snapshot is asked for), a snapshot piece
/// (the assembled snapshot when the last comes in), a picture (whether it was taken), or the file announced too big.
#[derive(Debug, Clone, PartialEq)]
pub enum Ingest {
    Ops { applied: bool, ask_snap: bool },
    SnapPiece(Option<Value>),
    Thumb(bool),
    TooBig,
    Ignored,
}

/// `ingest(o, c)`'s decisions after the student's payload `plain` was opened: the room record is made first
/// (`name` when new); `'O'` keeps the edit in the store ([`ClassStore::on_ops`], `now` is the clock) and applies it
/// when the teacher is looking at this room and `ops` is a list; `'S'` adds one snapshot piece; `'T'` takes a
/// picture; `'B'` marks the room big and drops a stale copy (snapshot and edits). `looking` is the room the teacher
/// is looking in ("" for none). Other kinds are ignored.
pub fn ingest(store: &mut ClassStore, room: &str, c: f64, name: &str, plain: &Value, looking: &str, now: f64) -> Ingest {
    store.room(room, c, name);
    match jv::str(plain.get("k")).unwrap_or("") {
        "O" => {
            let kept = store.on_ops(room, Some(plain), now);
            let has_ops = plain.get("ops").is_some_and(|o| o.is_array());
            let applied = kept && looking == room && has_ops;
            let ask_snap = store.room(room, 0.0, "").want_snap;
            Ingest::Ops { applied, ask_snap }
        }
        "S" => Ingest::SnapPiece(store.on_snap_piece(room, Some(plain))),
        "T" => Ingest::Thumb(store.on_thumb(room, Some(plain), now)),
        "B" => {
            let x = store.room(room, 0.0, "");
            x.big = true;
            x.snap = None;
            x.ops.clear();
            x.ops_bytes = 0.0;
            Ingest::TooBig
        }
        _ => Ingest::Ignored,
    }
}

/// What `route(step)` does with this window's own edit by mode (`live-classroom.js`): an ordinary session shares it
/// locally; the teacher with no one looked in keeps it local; the teacher looking in without helping rolls the step
/// back (read-only); a class room shares it; a pending or left student keeps it out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RouteDecision {
    /// mode "off": the ordinary session's own local change.
    Local,
    /// the teacher's own file during a class (no room looked in): local, never shared.
    LocalOnly,
    /// the teacher looking in without helping: the step is rolled back and the room shown read-only.
    ReadonlyRollback,
    /// a student in the class, or the teacher helping in a room: the edit is sealed and shared.
    Share,
    /// pending / left (or unknown): stays in this window, shared with no one.
    Ignore,
}

/// `route(step)`'s decision for `mode` ("off", "host", "in", "pending", "left"), `looking` (a room is looked in) and
/// `helping` (the teacher helps in it).
pub fn route_mode(mode: &str, looking: bool, helping: bool) -> RouteDecision {
    match mode {
        "off" => RouteDecision::Local,
        "host" if !looking => RouteDecision::LocalOnly,
        "host" if !helping => RouteDecision::ReadonlyRollback,
        "host" | "in" => RouteDecision::Share,
        _ => RouteDecision::Ignore,
    }
}

/// `sharedC()`: whose room the shared edits belong to — this window's client when a student in the class
/// (`mode == "in"`), else the looked-in room's client (0 for none).
pub fn shared_c(mode: &str, me: f64, looking_room_c: Option<f64>) -> f64 {
    if mode == "in" { me } else { looking_room_c.unwrap_or(0.0) }
}

/// `sharedDir()`: the direction this window sends — "s" from a student to the teacher, "t" from the teacher to a
/// student.
pub fn shared_dir(mode: &str) -> &'static str {
    if mode == "in" { "s" } else { "t" }
}

/// `helpActive()`: whether this window's own edits actually go into the shared model — for a student the teacher's
/// help flag (`helper_on`), for the teacher its own `helping`.
pub fn help_active(mode: &str, helper_on: bool, helping: bool) -> bool {
    if mode == "in" { helper_on } else { helping }
}

/// `finishSnapshot(r, done)` of `live-classroom.js`: the assembled snapshot's bytes — inflated when `enc` is
/// "deflate" (zlib, at most 512 MB out as live's own snapshots) — become the room's copy (`set_snapshot`, which drops
/// the edits it covers), its time `now`. False when the bytes are missing or do not inflate.
pub fn finish_snapshot(store: &mut ClassStore, r: &str, done: &Value, now: f64) -> bool {
    let Some(bytes) = bytes_of(done.get("bytes")) else { return false };
    let raw = if jv::str(done.get("enc")) == Some("deflate") {
        match miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&bytes, 512 << 20) {
            Ok(v) => v,
            Err(_) => return false,
        }
    } else {
        bytes
    };
    let upto = jv::num(done.get("upto")).unwrap_or(0.0);
    let tj = jv::num(done.get("tj")).unwrap_or(0.0);
    store.set_snapshot(r, bytes_json(&raw), upto, tj, now);
    true
}

/// The class room presence `cls` this window publishes (`publish()` of `live-classroom.js`): the host's
/// `{ pk, on: 1 }` while hosting with a keypair; a student's `{ pk, ok: 1 for in else 0, big: 1 or 0 }` while pending
/// or in; None in an ordinary session or without a key (the key pair's public key in hex).
pub fn presence_cls(mode: &str, pk: Option<&str>, big: bool) -> Option<Value> {
    let pk = pk?;
    if mode == "host" {
        return Some(json!({ "pk": pk, "on": 1 }));
    }
    if mode == "pending" || mode == "in" {
        let ok = if mode == "in" { 1 } else { 0 };
        let big = if big { 1 } else { 0 };
        return Some(json!({ "pk": pk, "ok": ok, "big": big }));
    }
    None
}

/// `publish(force)`: whether the presence must be sent now — always when forced, else only when the new `cls` differs
/// from the class last sent or from what the session's last presence carries (`have_cls`).
pub fn publish_needed(force: bool, cls: Option<&Value>, last_cls: Option<&Value>, have_cls: Option<&Value>) -> bool {
    if force {
        return true;
    }
    let k = jv::stringify(cls.unwrap_or(&Value::Null));
    let last = jv::stringify(last_cls.unwrap_or(&Value::Null));
    let have = jv::stringify(have_cls.unwrap_or(&Value::Null));
    !(k == last && have == k)
}

/// `maybeSnapshot()`: whether a student's fresh snapshot is due (`sinceSnap >= SNAP_EVERY` edits), resetting the count
/// to 0 when it is.
pub fn maybe_snapshot(since_snap: &mut f64) -> bool {
    if *since_snap >= SNAP_EVERY {
        *since_snap = 0.0;
        true
    } else {
        false
    }
}

/// What `sendSnapshot()` makes of the raw snapshot: too big (over [`MAX_COPY`] bytes: the room is marked big and the
/// `'B'` op sent, no pieces), or its pieces — deflated (zlib) when the raw snapshot is over 4096 bytes, at most
/// [`CHUNK`] bytes each, `of` pieces, the next snapshot number `id`, covering `upto` student edits and `tj` teacher edits.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotPlan {
    pub id: f64,
    pub of: usize,
    pub enc: &'static str,
    pub upto: f64,
    pub tj: f64,
    pub pieces: Vec<Vec<u8>>,
    pub too_big: bool,
}

/// `sendSnapshot()`'s plan for a raw snapshot; `snap_id` is the running snapshot number (`++snapId` only for a copy that
/// is sent).
pub fn snapshot_plan(raw: &[u8], upto: f64, tj: f64, snap_id: &mut f64) -> SnapshotPlan {
    if raw.len() as f64 > MAX_COPY {
        return SnapshotPlan { id: *snap_id, of: 0, enc: "", upto, tj, pieces: Vec::new(), too_big: true };
    }
    let (data, enc): (Vec<u8>, &'static str) =
        if raw.len() > 4096 { (miniz_oxide::deflate::compress_to_vec_zlib(raw, 6), "deflate") } else { (raw.to_vec(), "") };
    *snap_id += 1.0;
    let chunk = CHUNK as usize;
    let of = data.len().div_ceil(chunk).max(1);
    let mut pieces: Vec<Vec<u8>> = Vec::with_capacity(of);
    for i in 0..of {
        let a = (i.saturating_mul(chunk)).min(data.len());
        let b = (a + chunk).min(data.len());
        pieces.push(data.get(a..b).unwrap_or(&[]).to_vec());
    }
    SnapshotPlan { id: *snap_id, of, enc, upto, tj, pieces, too_big: false }
}

/// A class room word: the catalog's text, or — for the three keys the catalog does not carry — the English default
/// `live-classroom.js`'s `WORDS` gives them (i18n-ignore in the JS).
pub fn cr_word(key: &str) -> String {
    let s = crate::i18n::t(key);
    if s != key {
        return s;
    }
    match key {
        "live.cr.student.away" => "Away".to_string(),
        "live.cr.follow" => "Follow".to_string(),
        "live.cr.help" => "Help".to_string(),
        _ => s,
    }
}

/// Whether the class room toggle shows (`render()` of `live-classroom.js`): the teacher's window while hosting, or a
/// host's ordinary session (`role == "host"` and `mode == "off"`).
pub fn toggle_shown(mode: &str, role: &str) -> bool {
    mode == "host" || (role == "host" && mode == "off")
}

/// The toggle's text: "Class room · {n} of {m} working" while hosting, else "Class room".
pub fn toggle_text(mode: &str, working: usize, total: usize) -> String {
    let b = crate::i18n::t("live.cr.button");
    if mode == "host" {
        format!(
            "{b} · {}",
            crate::i18n::tf("live.cr.count", &[("n", crate::i18n::F::N(working as f64)), ("m", crate::i18n::F::N(total as f64))])
        )
    } else {
        b
    }
}

/// The bar's text (`render()`): a student's reminder ("Class room: {name} can look in at your work." or
/// "{name} is helping in your file."), or the teacher's "Looking in on {name}'s work…" / "Helping {name}: …" while
/// looking in; None in the other states. `host_name` is the teacher's cleaned name for a student, `looking_name` the
/// looked-in room's name for the teacher; an empty name reads as "Your teacher".
pub fn banner_text(mode: &str, helper: bool, host_name: &str, looking: &str, helping: bool, looking_name: &str) -> Option<String> {
    use crate::i18n::{F, t, tf};
    let who = |n: &str| if n.is_empty() { t("live.cr.someone") } else { n.to_string() };
    if mode == "in" {
        let name = who(host_name);
        return Some(if helper { tf("live.cr.helper", &[("name", F::S(name))]) } else { tf("live.cr.banner", &[("name", F::S(name))]) });
    }
    if mode == "host" && !looking.is_empty() {
        let key = if helping { "live.cr.helping" } else { "live.cr.looking" };
        return Some(tf(key, &[("name", F::S(looking_name.to_string()))]));
    }
    None
}

/// One card's bits (`card(s)` of `live-classroom.js`): "Joined, has not accepted yet", "Away", or the last edit's
/// age / "no edits yet", the edit count, and "File too large to look in…" or "Waiting for the file".
pub fn card_bits(row: &StudentRow, now: f64) -> Vec<String> {
    use crate::i18n::{F, t, tf};
    let mut bits: Vec<String> = Vec::new();
    if row.state == "joined" {
        bits.push(cr_word("live.cr.student.joined"));
    } else if row.state == "away" {
        bits.push(cr_word("live.cr.student.away"));
    } else {
        if row.last_edit != 0.0 {
            let (k, n) = ago_parts((now - row.last_edit).max(0.0));
            bits.push(tf("live.cr.last", &[("ago", F::S(tf(k, &[("n", F::N(n))])))]));
        } else {
            bits.push(t("live.cr.noedit"));
        }
        if row.edits != 0.0 {
            bits.push(tf("live.cr.edits", &[("n", F::N(row.edits))]));
        }
        if row.big {
            bits.push(cr_word("live.cr.student.big"));
        } else if !row.has_copy {
            bits.push(cr_word("live.cr.student.nocopy"));
        }
    }
    bits
}

/// The card's buttons (`card(s)`): a student in the class who is looked at has Help/Stop helping and Back to class;
/// not looked at has Look in and Follow; other states have none. The keys are the catalog's (`cr_word` for the text).
pub fn card_actions(row: &StudentRow) -> Vec<&'static str> {
    if row.state != "in" {
        return Vec::new();
    }
    if row.looking {
        vec![if row.helping { "live.cr.help.stop" } else { "live.cr.help" }, "live.cr.back"]
    } else {
        vec!["live.cr.lookin", "live.cr.follow"]
    }
}

/// Whether the card's Look in button is enabled: the student is in the class, not looked at, their copy is there and
/// not too big.
pub fn card_can_look(row: &StudentRow) -> bool {
    row.state == "in" && !row.looking && row.has_copy && !row.big
}

/// ms between the controller's upkeep ticks (`timers.set(tick, 1000)` in `live-classroom.js`).
pub const TICK_EVERY: f64 = 1000.0;

/// What one upkeep tick does (`tick()` of `live-classroom.js`) for `mode`, this window's `role`, `welcomed` (the
/// session has welcomed it), whether the host's presence says `cls.on === 1` (`host_on`) and how many class ops are
/// stashed waiting for a key (`stash`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickPlan {
    /// An ordinary session that sees the host's class marker asks to join (`enterPending`), once welcomed.
    pub enter_pending: bool,
    /// Send the presence again when it changed (`publish()`).
    pub publish: bool,
    /// Open the stashed ops again (`retryStash`).
    pub retry_stash: bool,
    /// A student's window refreshes the teacher's name and sends a picture (`sendThumb`).
    pub send_thumb: bool,
    /// The teacher's window tells its panel to redraw (`emit('tick')`).
    pub emit_tick: bool,
}

/// `tick()`'s decisions: in an ordinary session (`mode == "off"`) only the host's marker on a welcomed non-host
/// window starts the join; otherwise the presence is published, the stash retried when non-empty, a student sends a
/// picture and the teacher's panel ticks.
pub fn tick_plan(mode: &str, role: &str, welcomed: bool, host_on: bool, stash: usize) -> TickPlan {
    if mode == "off" {
        return TickPlan {
            enter_pending: host_on && role != "host" && welcomed,
            publish: false,
            retry_stash: false,
            send_thumb: false,
            emit_tick: false,
        };
    }
    TickPlan { enter_pending: false, publish: true, retry_stash: stash > 0, send_thumb: mode == "in", emit_tick: mode == "host" }
}

/// The session's `peer` event (`live-classroom.js`): a person arriving in the session (`state == "in"`) makes the
/// host publish its presence again (the server hands a newcomer no earlier presence).
pub fn peer_join_publish(mode: &str, state: &str) -> bool {
    mode == "host" && state == "in"
}

/// The session's `welcome` event: a student whose window was welcomed sends a fresh snapshot (the teacher may have
/// missed a stretch).
pub fn welcome_snapshot(mode: &str) -> bool {
    mode == "in"
}

/// The snapshot pieces' payloads (`sendSnapshot`'s loop in `live-classroom.js`): one `{ k: "S", id, i, of, enc, upto,
/// tj, data }` per piece of the [`SnapshotPlan`], `data` a JSON array of bytes, `i` from 0 to `of` - 1. None when the
/// plan is too big (no pieces; the `'B'` payload is sent instead).
pub fn snap_payloads(plan: &SnapshotPlan) -> Option<Vec<Value>> {
    if plan.too_big {
        return None;
    }
    Some(
        plan.pieces
            .iter()
            .enumerate()
            .map(|(i, data)| {
                json!({
                    "k": "S",
                    "id": plan.id,
                    "i": i,
                    "of": plan.of,
                    "enc": plan.enc,
                    "upto": plan.upto,
                    "tj": plan.tj,
                    "data": bytes_json(data),
                })
            })
            .collect(),
    )
}

/// The too-big payload (`{ k: "B" }`): the student's file cannot be copied to the teacher.
pub fn big_payload() -> Value {
    json!({ "k": "B" })
}

/// The picture payload (`{ k: "T", img, w, h }`): the small bitmap of the student's work, `img` a JSON array of bytes.
pub fn thumb_payload(img: &[u8], w: f64, h: f64) -> Value {
    json!({ "k": "T", "img": bytes_json(img), "w": w, "h": h })
}

/// The help payload (`{ k: "H", on }`): the teacher starts (`on` 1) or stops (`on` 0) helping in the student's file.
pub fn help_payload(on: bool) -> Value {
    json!({ "k": "H", "on": if on { 1 } else { 0 } })
}

/// The class room controller's state and mode transitions (`live-classroom.js`'s `mode`, key public half, big flag,
/// looking/helping, the store and sealed edits, the snapshot number and the last presence published). The sealed
/// payloads and the model (snapshots, loading a copy) are the live layer's; this keeps the state machine and the
/// plain payloads.
#[derive(Debug, Clone)]
pub struct ClassCtl {
    pub mode: &'static str,
    /// The key pair's public key in hex (from the live layer's `newKeyPair`), None without one.
    pub pk: Option<String>,
    pub looking: String,
    pub helping: bool,
    pub helper_on: bool,
    pub big: bool,
    pub store: ClassStore,
    pub sealed: SealedEdits,
    pub t_applied: f64,
    pub snap_id: f64,
    pub last_cls: Option<Value>,
    pub host_name: String,
}

impl Default for ClassCtl {
    fn default() -> Self {
        ClassCtl {
            mode: "off",
            pk: None,
            looking: String::new(),
            helping: false,
            helper_on: false,
            big: false,
            store: ClassStore::default(),
            sealed: SealedEdits::default(),
            t_applied: 0.0,
            snap_id: 0.0,
            last_cls: None,
            host_name: String::new(),
        }
    }
}

impl ClassCtl {
    /// `start()`: the host starts a class room — Ok at once when already hosting, else only the host's window and only
    /// with no student in the session yet; the store is cleared and the window becomes the host.
    pub fn start(&mut self, role: &str, students: usize) -> Result<(), &'static str> {
        if self.mode == "host" {
            return Ok(());
        }
        can_start(role, students)?;
        self.mode = "host";
        self.store.clear();
        Ok(())
    }

    /// `end()`: back to the class (no room looked in), then an ordinary session.
    pub fn end(&mut self) {
        self.back_to_class();
        self.mode = "off";
    }

    /// `enterPending()`: an ordinary session that saw the host's marker becomes a student waiting to join.
    pub fn enter_pending(&mut self, pk: Option<String>, host_name: &str) {
        if self.mode != "off" {
            return;
        }
        self.mode = "pending";
        self.pk = pk;
        self.host_name = host_name.to_string();
    }

    /// `accept()`: a pending student joins — the counters restart and a picture is due; false unless pending.
    pub fn accept(&mut self) -> bool {
        if self.mode != "pending" {
            return false;
        }
        self.mode = "in";
        self.sealed.ops_sent = 0.0;
        self.sealed.t_count = 0.0;
        self.t_applied = 0.0;
        self.sealed.since_snap = 0.0;
        self.sealed.thumb_dirty = true;
        true
    }

    /// `leave()`: the student leaves the class room.
    pub fn leave(&mut self) {
        self.mode = "left";
    }

    /// `lookIn(r)`: the teacher looks in on a student's copy — only while hosting, the room must have its copy and it
    /// must not be too big; looking in on another room first goes back. The caller loads the copy.
    pub fn look_in(&mut self, r: &str) -> Result<(), &'static str> {
        if self.mode != "host" {
            return Err("mode");
        }
        let room = self.store.rooms.get(r).ok_or("nocopy")?;
        if room.big {
            return Err("big");
        }
        if self.store.copy(r).is_none() {
            return Err("nocopy");
        }
        if !self.looking.is_empty() && self.looking != r {
            self.back_to_class();
        }
        self.looking = r.to_string();
        self.helping = false;
        Ok(())
    }

    /// `backToClass()`: stop looking in (helping ends too).
    pub fn back_to_class(&mut self) {
        if self.looking.is_empty() {
            return;
        }
        self.helping = false;
        self.looking.clear();
    }

    /// `helpOn(r)`: the teacher starts helping in the looked-in room — its plain `{ k: "H", on: 1 }` payload when it
    /// worked, None unless hosting, looking at `r` and having that room.
    pub fn help_on(&mut self, r: &str) -> Option<Value> {
        if self.mode != "host" || self.looking != r || !self.store.rooms.contains_key(r) {
            return None;
        }
        self.helping = true;
        Some(help_payload(true))
    }

    /// `helpOff()`: stop helping — its plain `{ k: "H", on: 0 }` payload when the lookup room is there.
    pub fn help_off(&mut self) -> Option<Value> {
        if !self.helping {
            return None;
        }
        self.helping = false;
        if self.store.rooms.contains_key(&self.looking) { Some(help_payload(false)) } else { None }
    }

    /// `publish(force)`: the `cls` presence to set when it must be sent (None when it did not change and is already the
    /// session's own), the value may be `null` to clear it in an ordinary session. `have_cls` is what the session's
    /// last presence carries; the caller merges `cls` into its presence and adds 1 to `cr` when `force`.
    pub fn publish(&mut self, force: bool, have_cls: Option<&Value>) -> Option<Value> {
        let cls = presence_cls(self.mode, self.pk.as_deref(), self.big);
        if !publish_needed(force, cls.as_ref(), self.last_cls.as_ref(), have_cls) {
            return None;
        }
        self.last_cls = cls.clone();
        Some(cls.unwrap_or(Value::Null))
    }
}
