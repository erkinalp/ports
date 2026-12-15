//! The hole notes of CadCraft 0.14.2 (`holenote-cmd.js`, MW.609): the note of a hole, a thread, a counterbore or a
//! countersink placed with one pick. The text and the data are [`cc_cad_geom::holenote`].
//!
//! ```text
//! HOLENOTE (HN)        pick a circle: a leader from it with the diameter and THRU or the depth you type, and the
//!                      count when Find equal is on (same radius, same layer). Option F switches Find equal; option S
//!                      takes several circles and makes one note for each size.
//! THREADNOTE (TN)      pick a circle: a list of threads near its diameter (or type any text), then the depth.
//! CBORENOTE (CBN)      pick the hole or its counter circle (found by their shared centre): hole and counterbore.
//! CSINKNOTE (CSN)      the same for a countersink, with its included angle.
//! UPDATENOTES (UNOTES) rewrite every such note with the present wording of the drawing's note settings.
//! ```
//!
//! One undo step each. A note keeps its circle's key (two keys for a counterbore or countersink): when a circle is
//! moved or resized the note's leader end and its numbers follow in the same step
//! ([`cc_cad_geom::holenote::follow`], installed by the engine). The wording is the drawing's note settings
//! (`doc.meta.mech`: `hole`, `thread`), which in the reference are set on the Mechanical page; this port has no such
//! page, so a drawing has the defaults unless it carries the settings.
//!
//! Not here: CENTERMARK and the centre marks UPDATENOTES draws again in the reference (`cmLines`,
//! `redrawCenterMarks`): this port has no CENTERMARK command. As with CHAMFERNOTE, a circle gets an object key when a
//! note first needs one (see [`cc_cad_geom::chamfernote`]).

use cc_cad::entity::{Entity, Geo, Mleader};
use cc_cad::{Doc, DocError, Obj, js};
use cc_cad_geom::chamfernote::{key_of, length_writer, new_key};
use cc_cad_geom::holenote::{
    Bore, BoreKind, BoreNote, Cir, Groups, Note, NoteKind, Pair, ThreadSize, bore_text, cir_of, concentric_pair, equal_circles,
    equal_pairs, groups_of, hole_text, note_xd, note_xd2, rewrite, thread_text, threads_near,
};
use cc_cad_geom::jsmath::JsMath;
use cc_geom::P2;
use serde_json::Value;

use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::{Def, Opt};

const PI: f64 = core::f64::consts::PI;

/// Our own option words, shown as written (`O(key, label)`).
fn own(key: &str, label: String) -> Opt {
    Opt { key: key.into(), label: label.clone(), en: Some(label), hidden: false }
}

/// `doc.current.dim[k] || d`
fn dim_or(c: &Ctx, k: &str, d: f64) -> f64 {
    js::or(c.doc().current.dim.get(k).and_then(Value::as_f64), d)
}

/// The object's key, giving it one when it has none (`keyOf` / `circleKey`); None when there is no such object.
/// Inside a change.
pub fn circle_key(d: &mut Doc, id: u64) -> Result<Option<String>, DocError> {
    let Some(o) = d.get(id).cloned() else { return Ok(None) };
    if let Some(k) = key_of(&o) {
        return Ok(Some(k.to_string()));
    }
    let k = new_key(d);
    let mut keyed = o;
    keyed.extra.insert("key".into(), Value::String(k.clone()));
    d.update(id, keyed)?;
    Ok(Some(k))
}

/// A note's leader: from `p0` on the circle outward along `ang`, five text heights long, with `text`, on the current
/// layer in the current colour, linetype and lineweight (`styleOfNote`), sized by the dimension settings.
fn leader(c: &Ctx, p0: P2, ang: f64, text: String) -> Entity {
    let scale = dim_or(c, "scale", 1.0);
    let h = dim_or(c, "txt", 2.5) * scale;
    let asz = dim_or(c, "asz", 2.5) * scale;
    let d = c.doc();
    let gap = d.current.dim.get("gap").and_then(Value::as_f64).unwrap_or(0.625) * scale;
    let p1 = P2::new(p0.x + ang.jcos() * h * 5.0, p0.y + ang.jsin() * h * 5.0);
    let mut look = Obj::new();
    look.insert("asz".into(), cc_cad::num(asz));
    look.insert("dogleg".into(), cc_cad::num(asz));
    look.insert("gap".into(), cc_cad::num(gap));
    let (lt, lw) = d.current_style();
    Entity {
        id: None,
        layer: Some(if d.current.layer.is_empty() { "0".to_string() } else { d.current.layer.clone() }),
        color: Some(d.current.color.clone()),
        lt: lt.map(Some),
        lw: lw.map(Some),
        geo: Geo::Mleader(Mleader {
            pts: vec![p0, p1],
            dir: Some(if p1.x >= p0.x { 1.0 } else { -1.0 }),
            s: Some(text),
            h: Some(h),
            ww: None,
            ls: None,
            st: Some(look),
        }),
        extra: Default::default(),
    }
}

/// What a hole or thread note says besides its circle: the depth (None = through), the count, the thread's name and
/// pitch (a thread note), and where on the circle the leader starts (an angle, radians).
#[derive(Clone, Debug, PartialEq)]
pub struct NoteSpec {
    pub depth: Option<f64>,
    pub count: u32,
    pub thread: Option<(String, f64)>,
    pub ang: f64,
}

/// Place one note for circle `id` (`placeHoleNote`): a thread note when the spec names a thread, else a hole note.
/// One undo step → the new note's id and what it says; None when `id` is no circle of the open space.
pub fn place_hole_note(c: &Ctx, id: u64, spec: &NoteSpec, groups: Option<&Groups>) -> R<Option<(u64, String)>> {
    let (cir, g, text) = {
        let d = c.doc();
        let Some(cir) = d.get(id).and_then(cir_of) else { return Ok(None) };
        let g = groups.cloned().unwrap_or_else(|| groups_of(&d, None));
        let num = length_writer(&d, Some(&g.set));
        let text = match &spec.thread {
            Some((name, pitch)) => thread_text(&g.thread, &g.hole, name, js::or(Some(*pitch), 0.0), spec.depth, spec.count, &num),
            None => hole_text(&g.hole, 2.0 * cir.r, spec.depth, spec.count, &num),
        };
        (cir, g, text)
    };
    let (ang, thread) = (spec.ang, spec.thread.is_some());
    let p0 = P2::new(cir.cx + ang.jcos() * cir.r, cir.cy + ang.jsin() * cir.r);
    let mut note = leader(c, p0, ang, text.clone());
    let (name, pitch) = spec.thread.clone().unwrap_or_default();
    let made = c.change(if thread { "THREADNOTE" } else { "HOLENOTE" }, |d| {
        // the circle needs a key, so the note can find it again
        let Some(key) = circle_key(d, id)? else { return Ok(None) };
        let record = Note {
            key,
            kind: if thread { NoteKind::Thread } else { NoteKind::Hole },
            depth: spec.depth.unwrap_or(0.0),
            name,
            pitch,
            count: spec.count,
            ang,
            hole: g.hole,
            thread: g.thread,
        };
        note.extra.insert("xd".into(), note_xd(&record));
        d.add_id(note).map(Some)
    })?;
    Ok(made.map(|id| (id, text)))
}

/// What a counterbore or countersink note says besides its two circles: the hole's depth (None = through), the
/// counterbore's depth or the countersink's included angle (`cdepth`), the count, and the angle of the leader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoreSpec {
    pub depth: Option<f64>,
    pub cdepth: f64,
    pub count: u32,
    pub ang: f64,
}

/// Place a counterbore or countersink note over `pair` (`placeBoreNote`); the leader starts on the outer circle.
/// One undo step → the new note's id and what it says; None when a circle of the pair is gone.
pub fn place_bore_note(c: &Ctx, pair: &Pair, kind: BoreKind, spec: &BoreSpec, groups: Option<&Groups>) -> R<Option<(u64, String)>> {
    let (g, text) = {
        let d = c.doc();
        let g = groups.cloned().unwrap_or_else(|| groups_of(&d, None));
        let num = length_writer(&d, Some(&g.set));
        let bore = Bore {
            kind,
            dia: 2.0 * pair.hole.r,
            depth: spec.depth,
            outer: 2.0 * pair.outer.r,
            cdepth: spec.cdepth,
            angle: spec.cdepth,
            count: spec.count,
        };
        let text = bore_text(&g.hole, &bore, &num);
        (g, text)
    };
    let ang = spec.ang;
    let out = &pair.outer;
    let p0 = P2::new(out.cx + ang.jcos() * out.r, out.cy + ang.jsin() * out.r);
    let mut note = leader(c, p0, ang, text.clone());
    let made = c.change(if kind == BoreKind::Sink { "CSINKNOTE" } else { "CBORENOTE" }, |d| {
        let (Some(key), Some(key2)) = (circle_key(d, pair.hole.id)?, circle_key(d, pair.outer.id)?) else { return Ok(None) };
        let record =
            BoreNote { key, key2, kind, depth: spec.depth.unwrap_or(0.0), cdepth: spec.cdepth, count: spec.count, ang, hole: g.hole };
        note.extra.insert("xd".into(), note_xd2(&record));
        d.add_id(note).map(Some)
    })?;
    Ok(made.map(|id| (id, text)))
}

/// Circles of one size: the first of them, and how many.
#[derive(Clone, Debug, PartialEq)]
pub struct SizeGroup {
    pub e: Cir,
    pub count: u32,
}

/// The picked circles by size (`groupBySize`): same radius (to 1e-9 of its size) and same layer.
pub fn group_by_size(doc: &Doc, ids: &[u64]) -> Vec<SizeGroup> {
    let mut out: Vec<SizeGroup> = Vec::new();
    for id in ids {
        let Some(e) = doc.get(*id).and_then(cir_of) else { continue };
        match out.iter_mut().find(|x| x.e.layer == e.layer && (x.e.r - e.r).abs() <= 1e-9 * js::max(1.0, e.r)) {
            Some(g) => g.count = g.count.saturating_add(1),
            None => out.push(SizeGroup { e, count: 1 }),
        }
    }
    out
}

/// What the circle prompt gave: one circle and where it was picked, or several circles by size.
enum Picked {
    One { e: Cir, at: P2 },
    Several(Vec<SizeGroup>),
}

/// Find equal (`findEqual`): the note counts the circles of the same size on the same layer. Off until switched on,
/// and kept for the session.
fn find_equal(c: &Ctx) -> bool {
    c.st().memo.hole_find_equal
}

/// Ask for the circle (`pickCircle`): option F switches Find equal, option S (where `several`) takes a selection and
/// groups its circles by size. None = Enter.
async fn pick_circle(c: &Ctx, prompt: &str, several: bool) -> R<Option<Picked>> {
    loop {
        let mut options = vec![own("F", c.t(if find_equal(c) { "hole.opt.find.on" } else { "hole.opt.find.off" }))];
        if several {
            options.push(own("S", c.t("hole.opt.several")));
        }
        match c.entity(c.t(prompt), Opts { none: true, options, ..Opts::default() }).await? {
            Reply::Pick { id, at, .. } => {
                let e = c.doc().get(id).and_then(cir_of);
                match e {
                    Some(e) => return Ok(Some(Picked::One { e, at })),
                    None => c.print(&c.t("hole.err.notcircle")),
                }
            }
            Reply::Opt(k) => {
                let k = k.to_uppercase();
                if k == "F" {
                    let on = !find_equal(c);
                    c.st().memo.hole_find_equal = on;
                    c.print(&c.t(if on { "hole.find.on" } else { "hole.find.off" }));
                } else if k == "S" && several {
                    // several circles in one pick: one note for each size, counting the circles of that size
                    let ids = c.select(Some(c.t("hole.select.several")), false).await?;
                    let groups = group_by_size(&c.doc(), &ids.0);
                    if groups.is_empty() {
                        c.print(&c.t("hole.err.nocircles"));
                        continue;
                    }
                    return Ok(Some(Picked::Several(groups)));
                }
            }
            _ => return Ok(None),
        }
    }
}

/// The groups to note and the picked point: the one circle (counting its equals when Find equal is on), or the
/// several by size (no point: their leaders start at 45°).
fn sized(c: &Ctx, p: Picked) -> (Vec<SizeGroup>, Option<P2>) {
    match p {
        Picked::Several(groups) => (groups, None),
        Picked::One { e, at } => {
            let count = if find_equal(c) { u32::try_from(equal_circles(&c.doc(), e.id).len()).unwrap_or(u32::MAX) } else { 1 };
            (vec![SizeGroup { e, count }], Some(at))
        }
    }
}

/// `angleFrom(e, p)`: from the circle's centre to the picked point; 45° when there is none.
fn angle_from(e: &Cir, p: Option<P2>) -> f64 {
    match p {
        Some(p) => (p.y - e.cy).jatan2(p.x - e.cx),
        None => PI / 4.0,
    }
}

/// `askDepth`: the depth, or None (through) for 0 and for anything that is not a number above 0.
async fn ask_depth(c: &Ctx) -> R<Option<f64>> {
    let v = c.number(c.t("hole.depth"), Opts { default: Some(Def::Num(0.0)), ..Opts::default() }).await?;
    Ok(match v {
        Reply::Num(v) if v.is_finite() && v > 0.0 => Some(v),
        _ => None,
    })
}

/// A typed answer, trimmed (`String(v).trim()`).
fn typed(r: &Reply) -> String {
    match r {
        Reply::Str(s) => js::trim(s).to_string(),
        _ => String::new(),
    }
}

/// `HOLENOTE` (`HN`).
pub async fn holenote(c: Ctx) -> R {
    let Some(p) = pick_circle(&c, "hole.prompt", true).await? else { return Ok(()) };
    let depth = ask_depth(&c).await?;
    let (groups, point) = sized(&c, p);
    for g in groups {
        let spec = NoteSpec { depth, count: g.count, thread: None, ang: angle_from(&g.e, point) };
        if let Some((_, text)) = place_hole_note(&c, g.e.id, &spec, None)? {
            c.print(&c.tv("hole.done", &[("text", text)]));
        }
    }
    c.set_selection(&[]);
    Ok(())
}

/// `THREADNOTE` (`TN`).
pub async fn threadnote(c: Ctx) -> R {
    let Some(p) = pick_circle(&c, "thread.prompt", true).await? else { return Ok(()) };
    let (groups, point) = sized(&c, p);
    let mut todo: Vec<(SizeGroup, (String, f64))> = Vec::new();
    for g in groups {
        let near: Vec<ThreadSize> = threads_near(2.0 * g.e.r).into_iter().take(9).collect();
        let thread = if let Some(first) = near.first() {
            let list: Vec<String> = near.iter().enumerate().map(|(i, n)| format!("{} {}", i.saturating_add(1), n.name)).collect();
            c.print(&c.tv("thread.list", &[("list", list.join(", "))]));
            let v = typed(&c.string(c.t("thread.pick"), Opts { default: Some(Def::Str("1".into())), ..Opts::default() }).await?);
            // a number of the list; any other text is the thread's own text; nothing is the first of the list
            let listed = if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) {
                v.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|i| near.get(i))
            } else {
                None
            };
            match listed {
                Some(n) => (n.name.to_string(), n.pitch),
                None if !v.is_empty() => (js::slice16(&v, 80), 0.0),
                None => (first.name.to_string(), first.pitch),
            }
        } else {
            let v = typed(&c.string(c.t("thread.none"), Opts::default()).await?);
            if v.is_empty() {
                return Ok(());
            }
            (js::slice16(&v, 80), 0.0)
        };
        todo.push((g, thread));
    }
    let depth = ask_depth(&c).await?;
    for (g, thread) in todo {
        let spec = NoteSpec { depth, count: g.count, thread: Some(thread), ang: angle_from(&g.e, point) };
        if let Some((_, text)) = place_hole_note(&c, g.e.id, &spec, None)? {
            c.print(&c.tv("thread.done", &[("text", text)]));
        }
    }
    c.set_selection(&[]);
    Ok(())
}

/// CBORENOTE and CSINKNOTE (`boreCommand`): the two circles are found by their shared centre.
async fn bore_command(c: Ctx, kind: BoreKind) -> R {
    loop {
        let Some(Picked::One { e, at }) = pick_circle(&c, "bore.prompt", false).await? else { return Ok(()) };
        let pair = concentric_pair(&c.doc(), e.id);
        let Some(pair) = pair else {
            c.print(&c.t("bore.err.none"));
            continue;
        };
        let count = if find_equal(&c) { equal_pairs(&c.doc(), &pair) } else { 1 };
        let depth = ask_depth(&c).await?;
        let cdepth = match kind {
            BoreKind::Bore => match c.number(c.t("bore.depth"), Opts { default: Some(Def::Num(0.0)), ..Opts::default() }).await? {
                Reply::Num(v) if v.is_finite() && v > 0.0 => v,
                _ => 0.0,
            },
            BoreKind::Sink => match c.number(c.t("bore.angle"), Opts { default: Some(Def::Num(90.0)), ..Opts::default() }).await? {
                Reply::Num(v) if v.is_finite() && v > 0.0 && v < 180.0 => v,
                _ => 90.0,
            },
        };
        let spec = BoreSpec { depth, cdepth, count, ang: angle_from(&pair.outer, Some(at)) };
        if let Some((_, text)) = place_bore_note(&c, &pair, kind, &spec, None)? {
            c.print(&c.tv("bore.done", &[("text", text)]));
        }
        c.set_selection(&[]);
        return Ok(());
    }
}

/// `CBORENOTE` (`CBN`).
pub async fn cborenote(c: Ctx) -> R {
    bore_command(c, BoreKind::Bore).await
}

/// `CSINKNOTE` (`CSN`).
pub async fn csinknote(c: Ctx) -> R {
    bore_command(c, BoreKind::Sink).await
}

/// `UPDATENOTES` (`UNOTES`): every hole, thread, counterbore and countersink note written again with the present
/// wording of the drawing's note settings (`updateNotes(doc, true)`), as one undo step.
pub async fn updatenotes(c: Ctx) -> R {
    let g = groups_of(&c.doc(), None);
    let n = c.change("UPDATENOTES", |d| rewrite(d, &g, true, None))?;
    c.print(&c.tv("hole.updated", &[("n", n.to_string())]));
    Ok(())
}
