//! TakeoffCraft's class room panel (`live-classroom.js`'s `mountUi`): the fixed top-right toggle with its count, the
//! bar ("Class room: {name} can look in at your work." or "Looking in on {name}'s work…"), and the panel — the Start
//! button for a host's ordinary session, the teacher's roster cards (name, the card's bits, Look in / Follow or Help /
//! Stop helping and Back to class), the "How the class room works" note and End. The controller (modes, keys, wire ops,
//! snapshots, timers) is the live session's; this draws its state and returns the button pressed (at most one a frame).

use cc_takeoff::i18n::t;
use cc_takeoff::live_classroom::{
    ClassStore, StudentRow, banner_text, can_start, card_actions, card_bits, card_can_look, counts, cr_word, toggle_shown, toggle_text,
};

/// A button the class room panel reported this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum ClassAct {
    /// Start a class room (the host's window, no student yet).
    Start,
    /// End the class room.
    End,
    /// Look in on a student's copy (their room key, `s<c>`).
    LookIn(String),
    /// Follow a student's view (their client).
    Follow(f64),
    /// Help in the looked-in room (the teacher's edits go into the student's file).
    HelpOn,
    /// Stop helping.
    HelpOff,
    /// Back to the teacher's own file / the class room.
    Back,
    /// A student leaves the class room.
    Leave,
}

/// The cards' pictures by room: the image bytes they were made from and their GPU texture (PNG and JPEG decode; a
/// WebP picture, which the image crate build lacks, keeps the placeholder).
#[derive(Default)]
pub struct Thumbs {
    pub map: std::collections::HashMap<String, (Vec<u8>, egui::TextureHandle)>,
}

/// The class room panel's UI state: open or not, the controller's mode ("off", "host", "pending", "in", "left"), who
/// is looked in and whether the teacher helps, the teacher's name and whether a student's file is being helped, and
/// the teacher's store.
pub struct ClassUi {
    pub open: bool,
    pub mode: String,
    pub looking: String,
    pub helping: bool,
    pub helper: bool,
    pub host_name: String,
    pub store: ClassStore,
    pub thumbs: Thumbs,
    /// this window's class key pair (secret, public) while it has one, the public key in hex in `pk`, the `cr` count,
    /// the last `cls` published and the session id the keys derive with (`client.session`)
    pub keys: Option<([u8; 32], [u8; 32])>,
    pub pk: Option<String>,
    pub cr: f64,
    pub last_cls: Option<serde_json::Value>,
    pub session: String,
    /// the teacher's own snapshot while looking in (`own = inner.snapshot()` on `lookIn`, loaded back by
    /// `backToClass`)
    pub own: Option<Vec<u8>>,
    /// the last 1 s upkeep tick (ms), for the `tick_plan` gate
    pub last_tick: f64,
    /// this window's client (the student's room key / the id block own snapshots claim)
    pub me: f64,
    /// the controller's own sealed edits (`keep`, x numbers, counters)
    pub edits: cc_takeoff::live_classroom::SealedEdits,
}

impl Default for ClassUi {
    fn default() -> Self {
        ClassUi {
            open: false,
            mode: "off".into(),
            looking: String::new(),
            helping: false,
            helper: false,
            host_name: String::new(),
            store: ClassStore::default(),
            thumbs: Thumbs::default(),
            keys: None,
            pk: None,
            cr: 0.0,
            last_cls: None,
            session: String::new(),
            own: None,
            last_tick: 0.0,
            me: 0.0,
            edits: cc_takeoff::live_classroom::SealedEdits::default(),
        }
    }
}

fn looking_name<'a>(rows: &'a [StudentRow], looking: &str) -> &'a str {
    rows.iter().find(|r| r.r == looking).map(|r| r.name.as_str()).unwrap_or("")
}

/// Draw the class room toggle, bar and panel over `ctx`: `rows` is [`cc_takeoff::live_classroom::roster`]'s list,
/// `role` this window's role and `now` the clock (for the card's "last edit …"). Returns the button pressed.
pub fn panel(ctx: &egui::Context, c: &mut ClassUi, rows: &[StudentRow], role: &str, now: f64) -> Option<ClassAct> {
    let mut act: Option<ClassAct> = None;
    if !toggle_shown(&c.mode, role) {
        c.open = false;
        return None;
    }
    let (working, total) = counts(rows);
    let label = toggle_text(&c.mode, working, total);
    egui::Area::new(egui::Id::new("tk_class_toggle"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 56.0))
        .show(ctx, |ui| {
            if ui.add(crate::shell::Btn::new(label)).clicked() {
                c.open = !c.open;
            }
        });
    let lname = looking_name(rows, &c.looking).to_string();
    if let Some(line) = banner_text(&c.mode, c.helper, &c.host_name, &c.looking, c.helping, &lname) {
        egui::Area::new(egui::Id::new("tk_class_bar"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 96.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).fill(egui::Color32::from_rgb(0x1f, 0x6f, 0xd1)).show(ui, |ui| {
                    ui.label(egui::RichText::new(line).color(egui::Color32::WHITE).strong());
                    if c.mode == "in" && ui.add(crate::shell::Btn::new(t("live.cr.banner.leave"))).clicked() {
                        act = Some(ClassAct::Leave);
                    }
                    if c.mode == "host" && !c.looking.is_empty() {
                        ui.label(egui::RichText::new(t("live.cr.nosave")).color(egui::Color32::WHITE));
                    }
                });
            });
    }
    if !c.open {
        return act;
    }
    let weak = egui::Color32::from_gray(140);
    let pos = ctx.content_rect().right_top() + egui::vec2(-420.0, 140.0);
    egui::Window::new(cr_word("live.cr.title")).collapsible(false).resizable(false).default_pos(pos).default_width(380.0).show(ctx, |ui| {
        if c.mode != "host" {
            ui.label(t("live.cr.start.note"));
            let can = can_start(role, rows.len()).is_ok();
            if ui.add_enabled(can, crate::shell::Btn::primary(t("live.cr.start"))).clicked() {
                act = Some(ClassAct::Start);
                c.open = false;
            }
            if !can {
                ui.label(egui::RichText::new(t("live.cr.start.busy")).color(weak));
            }
            if c.mode == "in" && ui.add(crate::shell::Btn::new(t("live.cr.banner.leave"))).clicked() {
                act = Some(ClassAct::Leave);
            }
            return;
        }
        ui.label(egui::RichText::new(t("live.cr.privacy.teacher")).color(weak));
        if rows.is_empty() {
            ui.label(t("live.cr.none"));
        }
        for row in rows {
            // the card's picture (`card(s)`): the student's thumbnail, 96x60 contained, or its grey placeholder
            let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 60.0), egui::Sense::hover());
            if let Some(th) = &row.thumb {
                let bytes: Vec<u8> = th
                    .get("img")
                    .and_then(serde_json::Value::as_array)
                    .map(|a| a.iter().filter_map(serde_json::Value::as_u64).map(|x| x as u8).collect())
                    .unwrap_or_default();
                let tw = cc_takeoff::jv::num(th.get("w")).unwrap_or(0.0) as f32;
                let thh = cc_takeoff::jv::num(th.get("h")).unwrap_or(0.0) as f32;
                if !bytes.is_empty() && tw > 0.0 && thh > 0.0 {
                    let stale = c.thumbs.map.get(&row.r).is_none_or(|(b, _)| b != &bytes);
                    if stale {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            let rgba = img.to_rgba8();
                            let (iw, ih) = rgba.dimensions();
                            let color = egui::ColorImage::from_rgba_unmultiplied([iw as usize, ih as usize], rgba.as_raw());
                            let tex = ui.ctx().load_texture(format!("tk-class-thumb-{}", row.r), color, egui::TextureOptions::LINEAR);
                            c.thumbs.map.insert(row.r.clone(), (bytes.clone(), tex));
                        } else {
                            c.thumbs.map.remove(&row.r);
                        }
                    }
                }
            }
            let mut drawn = false;
            if let Some((_, tex)) = c.thumbs.map.get(&row.r) {
                let tw = row.thumb.as_ref().and_then(|t| cc_takeoff::jv::num(t.get("w"))).unwrap_or(192.0) as f32;
                let thh = row.thumb.as_ref().and_then(|t| cc_takeoff::jv::num(t.get("h"))).unwrap_or(120.0) as f32;
                let k = (96.0 / tw).min(60.0 / thh);
                ui.put(rect, egui::Image::new((tex.id(), egui::vec2(tw * k, thh * k))));
                drawn = true;
            }
            if !drawn {
                ui.painter().rect_filled(rect, 2.0, egui::Color32::from_gray(230));
            }
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(row.name.clone()).strong());
                    ui.label(egui::RichText::new(card_bits(row, now).join(" · ")).color(weak));
                    ui.horizontal(|ui| {
                        for key in card_actions(row) {
                            let enabled = key != "live.cr.lookin" || card_can_look(row);
                            if ui.add_enabled(enabled, crate::shell::Btn::new(cr_word(key))).clicked() {
                                act = Some(match key {
                                    "live.cr.lookin" => ClassAct::LookIn(row.r.clone()),
                                    "live.cr.follow" => ClassAct::Follow(row.c),
                                    "live.cr.help" => ClassAct::HelpOn,
                                    "live.cr.help.stop" => ClassAct::HelpOff,
                                    _ => ClassAct::Back,
                                });
                            }
                        }
                    });
                });
            });
            ui.separator();
        }
        ui.collapsing(cr_word("live.cr.how.title"), |ui| {
            ui.label(cr_word("live.cr.how.body"));
        });
        if ui.add(crate::shell::Btn::new(cr_word("live.cr.end"))).clicked() {
            act = Some(ClassAct::End);
        }
    });
    act
}

/// Draw TakeoffCraft's class room panel for the live session in `app` (called each frame from `liveapps`): the roster
/// rows are built with [`cc_takeoff::live_classroom::roster`] from the session's peers and presence (JSON), the panel
/// is drawn with [`panel`], and the pressed action moves this window's state: Start makes the window the host's
/// ("host"), End clears the store and the looking/helping state ("off"), Look in looks at that room, Help/Stop helping
/// toggle helping while looking in, Back returns to the class, Leave makes the window a left student, and Follow
/// follows the student's view through the sheet view's tracker. The controller's keys, sealed wire ops and timers are
/// not wired yet. Nothing is drawn when this window is not in a TakeoffCraft live session.
/// The class room's 1 s upkeep (`tick()` of `live-classroom.js`): when a second has passed since `last_tick`, the
/// `tick_plan` decides; an ordinary session on a welcomed non-host window that sees the host's marker enters the
/// pending student state with a fresh key pair (`enterPending`), the host's name kept for the panel. Returns the
/// plan (its other flags are the live layer's: presence publishing, the stash retry, the student's picture, the
/// teacher's panel tick). Nothing fires before the first second.
pub fn tick_class(
    c: &mut ClassUi,
    role: &str,
    welcomed: bool,
    host_on: bool,
    host_name: &str,
    now: f64,
) -> cc_takeoff::live_classroom::TickPlan {
    use cc_takeoff::live_classroom::{TICK_EVERY, TickPlan};
    let none = TickPlan { enter_pending: false, publish: false, retry_stash: false, send_thumb: false, emit_tick: false };
    if c.last_tick != 0.0 && now - c.last_tick < TICK_EVERY {
        return none;
    }
    c.last_tick = now;
    let plan = cc_takeoff::live_classroom::tick_plan(&c.mode, role, welcomed, host_on, 0);
    if plan.enter_pending {
        if let Some((sk, pk)) = cc_live::classroom::new_key_pair() {
            c.pk = Some(cc_live::classroom::hex(&pk));
            c.keys = Some((sk, pk));
        }
        c.mode = "pending".into();
        c.host_name = host_name.to_string();
    }
    plan
}

/// `route(step)`'s outbound side for a local edit of this window: `route_mode` says whether it is shared (a student in
/// the class, or the teacher helping in a room) else None; the direction is `shared_dir(mode)`, the student whose room
/// the edit belongs to `shared_c` (this window's client, or the looked-in room's), and both the forward ops and the
/// inverse are sealed as `sealedEdit` does — each gets its x (`SealedEdits::add`), its `{k:"O", i|j, ops}` payload
/// sealed into a wire op (`seal_wire`), with the inverse's x kept beside the forward's. None when the edit is not
/// shared, there is no key or the other side's key is not known yet.
pub fn sealed_step(
    c: &mut ClassUi,
    ops: &serde_json::Value,
    inv: &serde_json::Value,
    other_presence: Option<&serde_json::Value>,
) -> Option<(serde_json::Value, serde_json::Value)> {
    use cc_takeoff::live_classroom::{RouteDecision, route_mode};
    if route_mode(&c.mode, !c.looking.is_empty(), c.helping) != RouteDecision::Share {
        return None;
    }
    let dir = cc_takeoff::live_classroom::shared_dir(&c.mode);
    let room_c = c.store.rooms.get(&c.looking).map(|x| x.c);
    let student = cc_takeoff::live_classroom::shared_c(&c.mode, c.me, room_c);
    if student == 0.0 {
        return None;
    }
    let x = c.edits.add(ops.clone());
    let fwd_payload = c.edits.payload(x as f64, dir)?;
    let fwd = seal_wire(c, student, dir, "O", &fwd_payload, other_presence, Some(&x.to_string()))?;
    let xi = c.edits.add(inv.clone());
    let inv_payload = c.edits.payload(xi as f64, dir)?;
    let back = seal_wire(c, student, dir, "O", &inv_payload, other_presence, Some(&xi.to_string()))?;
    c.edits.set_inv(x, xi);
    Some((fwd, back))
}

/// The inbound side of the class model stream (`ingest(o, c)` / `fromTeacher(plain)` of `live-classroom.js`): a class
/// op `o` from the session with the sender's presence (`cls.pk` of the other side):
/// - the teacher's window (`foreign_route` → Ingest): the student's `s` op is opened with that student's key
///   (`open_wire`), kept by `ingest` in the store — and when the teacher is looking in on that room and the edit was
///   kept, its ops are applied to `tk` (`takeofflive::apply_ops`), the count returned; a snapshot piece that completes
///   is inflated and kept (`finish_snapshot`);
/// - a student's window (`Teacher`): the teacher's `t` payload is opened; a help message (`k: "H"`) sets `helper_on`;
/// - anything else is ignored.
///
/// Returns the ops applied to `tk` (0 for a piece or a help message, None when nothing was accepted).
#[allow(clippy::too_many_arguments)]
pub fn inbound_wire(
    c: &mut ClassUi,
    tk: &mut cc_takeoff::model::Takeoff,
    o: &serde_json::Value,
    sender_presence: Option<&serde_json::Value>,
    sender_name: &str,
    me: f64,
    now: f64,
) -> Option<usize> {
    use cc_takeoff::live_classroom::{Foreign, Ingest, foreign_route, ingest};
    match foreign_route(&c.mode, Some(o), me) {
        Foreign::Ingest(student) => {
            let plain = open_wire(c, student, "s", sender_presence, o)?;
            let room = cc_live::classroom::room_of(student);
            match ingest(&mut c.store, &room, student, sender_name, &plain, &c.looking, now) {
                Ingest::Ops { applied, .. } => {
                    if applied {
                        let ops = plain.get("ops")?;
                        Some(crate::takeofflive::apply_ops(tk, ops))
                    } else {
                        None
                    }
                }
                Ingest::SnapPiece(Some(done)) => {
                    cc_takeoff::live_classroom::finish_snapshot(&mut c.store, &room, &done, now);
                    Some(0)
                }
                Ingest::Thumb(_) | Ingest::TooBig => Some(0),
                Ingest::SnapPiece(None) | Ingest::Ignored => None,
            }
        }
        Foreign::Teacher => {
            let plain = open_wire(c, me, "t", sender_presence, o)?;
            if plain.get("k").and_then(serde_json::Value::as_str) == Some("H") {
                c.helper = plain.get("on").and_then(serde_json::Value::as_f64) == Some(1.0);
            }
            Some(0)
        }
        Foreign::Ignore => None,
    }
}

/// The other side's presence for sealing a class edit: a student's window takes the host peer's presence (the
/// teacher's `cls.pk`), the teacher's takes the looked-in room's student; None when unknown.
pub fn other_presence(c: &ClassUi, peers: &[(f64, serde_json::Value)], presence: &[(f64, serde_json::Value)]) -> Option<serde_json::Value> {
    if c.mode == "in" {
        let host = peers.iter().find(|(_, p)| p.get("role").and_then(serde_json::Value::as_str) == Some("host")).map(|(c, _)| *c)?;
        presence.iter().find(|(x, _)| *x == host).map(|(_, v)| v.clone())
    } else {
        let room_c = c.store.rooms.get(&c.looking)?.c;
        presence.iter().find(|(x, _)| *x == room_c).map(|(_, v)| v.clone())
    }
}

/// `backToClass()`'s model restore: the teacher's own snapshot (kept by `lookIn`) is loaded back into the takeoff.
fn restore_own(app: &mut crate::UiApp, me: u64) {
    if let Some(own) = app.class_ui.own.take()
        && let Some(p) = app.pdf.as_mut()
    {
        let _ = crate::takeofflive::apply_copy(&mut p.takeoff.tk, &own, &[], me);
    }
}

pub fn live_panel(app: &mut crate::UiApp, ctx: &egui::Context) {
    use cc_takeoff::live_classroom::roster;
    let Some(s) = app.live.as_ref().filter(|s| s.app == "takeoffcraft") else { return };
    let peers: Vec<(f64, serde_json::Value)> = s
        .doc
        .peers
        .values()
        .map(|p| (p.c as f64, serde_json::json!({"c": p.c, "name": p.name, "role": p.role, "state": p.state})))
        .collect();
    let presence: Vec<(f64, serde_json::Value)> = s.doc.presence.iter().map(|(c, v)| (*c as f64, crate::livestate::to_json(v))).collect();
    let me = s.doc.c as f64;
    let me_c = s.doc.c;
    let role = s.doc.role.clone();
    let rows = roster(&peers, &presence, &app.class_ui.store.rooms, me, &app.class_ui.looking, app.class_ui.helping);
    let now = cc_clock::now_ms();
    // the 1 s upkeep tick: a welcomed student's window enters pending on the host's class marker (tick_plan)
    let welcomed = s.doc.is_live();
    let host = peers.iter().find(|(_, p)| p.get("role").and_then(serde_json::Value::as_str) == Some("host"));
    let host_name = host.and_then(|(_, p)| p.get("name")).and_then(serde_json::Value::as_str).unwrap_or("").to_string();
    let host_on = host
        .and_then(|(c, _)| presence.iter().find(|(x, _)| x == c).map(|(_, v)| v))
        .and_then(|v| v.get("cls"))
        .and_then(|cl| cl.get("on"))
        .and_then(serde_json::Value::as_f64)
        == Some(1.0);
    let _ = tick_class(&mut app.class_ui, &role, welcomed, host_on, &host_name, now);
    app.class_ui.me = me_c as f64;
    let act = panel(ctx, &mut app.class_ui, &rows, &role, now);
    match act {
        Some(ClassAct::Start) => {
            if let Err(why) = start_class(&mut app.class_ui, &role, rows.len()) {
                app.message = why.to_string();
            }
        }
        Some(ClassAct::End) => {
            restore_own(app, me_c);
            app.class_ui.mode = "off".into();
            app.class_ui.looking.clear();
            app.class_ui.helping = false;
            app.class_ui.store.clear();
        }
        Some(ClassAct::LookIn(r)) => {
            // `lookIn(r)`: the room's copy (its snapshot bytes and the kept ops since) is loaded into this window's
            // takeoff; a room that is too big or has no copy cannot be looked in. Looking in from the teacher's own
            // file first keeps that file's snapshot (own = inner.snapshot()) for backToClass.
            if app.class_ui.looking.is_empty()
                && app.class_ui.own.is_none()
                && let Some(p) = app.pdf.as_mut()
            {
                let files: Vec<(String, std::sync::Arc<Vec<u8>>)> = p.files().iter().map(|f| (f.name.clone(), f.bytes.clone())).collect();
                app.class_ui.own = Some(crate::takeofflive::takeoff_snapshot(&mut p.takeoff.tk, &files, me_c));
            }
            let big = app.class_ui.store.rooms.get(&r).is_some_and(|x| x.big);
            let copy = app.class_ui.store.copy(&r);
            let student = app.class_ui.store.rooms.get(&r).map(|x| x.c as u64).unwrap_or(0);
            if !big && let Some(copy) = copy {
                let snap: Vec<u8> = copy
                    .get("snap")
                    .and_then(serde_json::Value::as_array)
                    .map(|a| a.iter().filter_map(serde_json::Value::as_u64).map(|x| x as u8).collect())
                    .unwrap_or_default();
                let ops: Vec<serde_json::Value> = copy.get("ops").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
                let loaded = app.pdf.as_mut().is_some_and(|p| crate::takeofflive::apply_copy(&mut p.takeoff.tk, &snap, &ops, student));
                if loaded {
                    app.class_ui.looking = r;
                    app.class_ui.helping = false;
                }
            }
        }
        Some(ClassAct::Follow(c)) => {
            if let Some(p) = app.pdf.as_mut() {
                p.follow.follow(c, false);
            }
        }
        Some(ClassAct::HelpOn) => {
            if !app.class_ui.looking.is_empty() {
                app.class_ui.helping = true;
            }
        }
        Some(ClassAct::HelpOff) => app.class_ui.helping = false,
        Some(ClassAct::Back) => {
            restore_own(app, me_c);
            app.class_ui.looking.clear();
            app.class_ui.helping = false;
        }
        Some(ClassAct::Leave) => app.class_ui.mode = "left".into(),
        None => {}
    }
}

/// `start()`'s keys: a fresh X25519 key pair for this window (its public key in hex on `ClassUi`), the store cleared
/// and the window the host — only the host's window, and only with no student yet.
pub fn start_class(c: &mut ClassUi, role: &str, students: usize) -> Result<(), &'static str> {
    if c.mode == "host" {
        return Ok(());
    }
    cc_takeoff::live_classroom::can_start(role, students)?;
    let (sk, pk) = cc_live::classroom::new_key_pair().ok_or("keys")?;
    c.pk = Some(cc_live::classroom::hex(&pk));
    c.keys = Some((sk, pk));
    c.mode = "host".into();
    c.store.clear();
    Ok(())
}

/// `publish(force)`: the presence fields to set — `{ cls, cr }`, `cls` may be `null` — when `publish_needed` says the
/// presence changes (None when it does not); the `cr` count goes up on a forced publish (a newcomer asked for it).
/// `have_cls` is the session's last presence `cls`.
pub fn class_presence(c: &mut ClassUi, force: bool, have_cls: Option<&serde_json::Value>) -> Option<serde_json::Value> {
    let cls = cc_takeoff::live_classroom::presence_cls(&c.mode, c.pk.as_deref(), false).unwrap_or(serde_json::Value::Null);
    if !cc_takeoff::live_classroom::publish_needed(force, Some(&cls), c.last_cls.as_ref(), have_cls) {
        return None;
    }
    c.last_cls = Some(cls.clone());
    if force {
        c.cr += 1.0;
    }
    Some(serde_json::json!({ "cls": cls, "cr": c.cr }))
}

fn wire_bytes(b: &[u8]) -> serde_json::Value {
    serde_json::Value::Array(b.iter().map(|x| serde_json::Value::from(*x)).collect())
}

fn op_bytes(o: &serde_json::Value) -> Option<Vec<u8>> {
    let a = o.get("b")?.as_array()?;
    let mut out: Vec<u8> = Vec::with_capacity(a.len());
    for x in a {
        let n = x.as_u64()?;
        out.push(u8::try_from(n).ok()?);
    }
    Some(out)
}

/// `sealedEdit`'s wire op on this side: the payload sealed with the room key (the other side's `cls.pk` hex is in
/// `other_presence`; the caller picks whose: the student's when hosting, the host's when a student) and wrapped by
/// `wire_op(room, dir, kind, sealed, x)`. None without a key pair or a valid other key. The plain ops the caller keeps
/// for a rollback are [`cc_takeoff::live_classroom::SealedEdits`]'s.
#[allow(clippy::too_many_arguments)]
pub fn seal_wire(
    c: &ClassUi,
    student_c: f64,
    dir: &str,
    kind: &str,
    payload: &serde_json::Value,
    other_presence: Option<&serde_json::Value>,
    x: Option<&str>,
) -> Option<serde_json::Value> {
    let (sk, _) = c.keys.as_ref()?;
    let key = cc_live::classroom::room_key(sk, student_c, dir, &c.session, other_presence)?;
    let sealed = cc_live::classroom::seal_json(&key, payload)?;
    let room = cc_live::classroom::room_of(student_c);
    Some(cc_takeoff::live_classroom::wire_op(&room, dir, kind, wire_bytes(&sealed), x))
}

/// The other side of [`seal_wire`]: a class op's sealed `b` opened with the room key and unpacked to JSON; None for a
/// missing key, a wrong room or anything that does not open.
pub fn open_wire(
    c: &ClassUi,
    student_c: f64,
    dir: &str,
    other_presence: Option<&serde_json::Value>,
    o: &serde_json::Value,
) -> Option<serde_json::Value> {
    let (sk, _) = c.keys.as_ref()?;
    let key = cc_live::classroom::room_key(sk, student_c, dir, &c.session, other_presence)?;
    let bytes = op_bytes(o)?;
    cc_live::classroom::open_json(&key, &bytes)
}
