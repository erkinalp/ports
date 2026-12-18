//! MarkupCraft's class room panel (`live-classroom.js`'s `mountUi`): the fixed top-right toggle with its count, the
//! bar ("Class room: {name} can look in at your work." or "Looking in on {name}'s work…"), and the panel — the Start
//! button for a host's ordinary session, the teacher's roster cards (name, the card's bits, Look in / Follow or Help /
//! Stop helping and Back to class), the "How the class room works" note and End. The controller (modes, keys, wire ops,
//! snapshots, timers) is the live session's; this draws its state and returns the button pressed (at most one a frame).

use cc_markup::i18n::t;
use cc_markup::live_classroom::{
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

/// The class room panel's UI state: open or not, the controller's mode ("off", "host", "pending", "in", "left"), who
/// is looked in and whether the teacher helps, the teacher's name and whether a student's file is being helped, and
/// the teacher's store.
#[derive(Default)]
pub struct Thumbs {
    pub map: std::collections::HashMap<String, (Vec<u8>, egui::TextureHandle)>,
}

pub struct ClassUi {
    pub open: bool,
    pub mode: String,
    pub looking: String,
    pub helping: bool,
    pub helper: bool,
    pub host_name: String,
    pub store: ClassStore,
    pub thumbs: Thumbs,
    /// the class room key pair (secret, public), its public key in hex, the presence counter and the last cls
    pub keys: Option<([u8; 32], [u8; 32])>,
    pub pk: String,
    pub cr: f64,
    pub last_cls: Option<serde_json::Value>,
    pub session: String,
    /// the teacher's own store snapshot while looking in (Back restores it)
    pub own: Option<Vec<u8>>,
    /// the last class tick (ms)
    pub last_tick: f64,
    /// this window's client and the sealed-edit keeper
    pub me: u64,
    pub edits: cc_markup::live_classroom::SealedEdits,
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
            pk: String::new(),
            cr: 0.0,
            last_cls: None,
            session: String::new(),
            own: None,
            last_tick: 0.0,
            me: 0,
            edits: Default::default(),
        }
    }
}

/// `start()`: the host starts a class room — only the host's window with no student, generating the room key pair.
pub fn start_class(c: &mut ClassUi, role: &str, students: usize) -> Result<(), &'static str> {
    use cc_markup::live_classroom::{can_start, hex, random_key_pair};
    if c.mode == "host" {
        return Ok(());
    }
    can_start(role, students)?;
    let (secret, public) = random_key_pair().ok_or("random")?;
    c.pk = hex(&public);
    c.keys = Some((secret, public));
    c.mode = "host".into();
    c.store.clear();
    Ok(())
}

/// The class presence to set (with the `cr` counter), when it changed or was forced.
pub fn class_presence(c: &mut ClassUi, force: bool, have_cls: Option<&serde_json::Value>) -> Option<serde_json::Value> {
    use cc_markup::live_classroom::{presence_cls, publish_needed};
    let cls = presence_cls(&c.mode, if c.pk.is_empty() { None } else { Some(&c.pk) }, false);
    if !publish_needed(force, cls.as_ref(), c.last_cls.as_ref(), have_cls) {
        return None;
    }
    if force {
        c.cr += 1.0;
    }
    c.last_cls = cls.clone();
    Some(serde_json::json!({"cls": cls.unwrap_or(serde_json::Value::Null), "cr": c.cr}))
}

fn looking_name<'a>(rows: &'a [StudentRow], looking: &str) -> &'a str {
    rows.iter().find(|r| r.r == looking).map(|r| r.name.as_str()).unwrap_or("")
}

/// Draw the class room toggle, bar and panel over `ctx`: `rows` is [`cc_markup::live_classroom::roster`]'s list,
/// `role` this window's role and `now` the clock (for the card's "last edit …"). Returns the button pressed.
pub fn panel(ctx: &egui::Context, c: &mut ClassUi, rows: &[StudentRow], role: &str, now: f64) -> Option<ClassAct> {
    let mut act: Option<ClassAct> = None;
    if !toggle_shown(&c.mode, role) {
        c.open = false;
        return None;
    }
    let (working, total) = counts(rows);
    let label = toggle_text(&c.mode, working, total);
    egui::Area::new(egui::Id::new("mk_class_toggle"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 56.0))
        .show(ctx, |ui| {
            if ui.add(crate::shell::Btn::new(label)).clicked() {
                c.open = !c.open;
            }
        });
    let lname = looking_name(rows, &c.looking).to_string();
    if let Some(line) = banner_text(&c.mode, c.helper, &c.host_name, &c.looking, c.helping, &lname) {
        egui::Area::new(egui::Id::new("mk_class_bar"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 96.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).fill(egui::Color32::from_rgb(0x1f, 0x6f, 0xd1)).show(ui, |ui| {
                    ui.label(egui::RichText::new(line).color(egui::Color32::WHITE).strong());
                    if c.mode == "in" && ui.add(crate::shell::Btn::new(t("live.cr.banner.leave", &[]))).clicked() {
                        act = Some(ClassAct::Leave);
                    }
                    if c.mode == "host" && !c.looking.is_empty() {
                        ui.label(egui::RichText::new(t("live.cr.nosave", &[])).color(egui::Color32::WHITE));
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
            ui.label(t("live.cr.start.note", &[]));
            let can = can_start(role, rows.len()).is_ok();
            if ui.add_enabled(can, crate::shell::Btn::primary(t("live.cr.start", &[]))).clicked() {
                act = Some(ClassAct::Start);
                c.open = false;
            }
            if !can {
                ui.label(egui::RichText::new(t("live.cr.start.busy", &[])).color(weak));
            }
            if c.mode == "in" && ui.add(crate::shell::Btn::new(t("live.cr.banner.leave", &[]))).clicked() {
                act = Some(ClassAct::Leave);
            }
            return;
        }
        ui.label(egui::RichText::new(t("live.cr.privacy.teacher", &[])).color(weak));
        if rows.is_empty() {
            ui.label(t("live.cr.none", &[]));
        }
        for row in rows {
            // the card's picture: 96x60 contained, or its grey placeholder
            let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 60.0), egui::Sense::hover());
            if let Some(th) = &row.thumb {
                let bytes: Vec<u8> = th
                    .get("img")
                    .and_then(serde_json::Value::as_array)
                    .map(|a| a.iter().filter_map(serde_json::Value::as_u64).map(|x| x as u8).collect())
                    .unwrap_or_default();
                let tw = th.get("w").and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
                let thh = th.get("h").and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
                if !bytes.is_empty() && tw > 0.0 && thh > 0.0 {
                    let stale = c.thumbs.map.get(&row.r).is_none_or(|(b, _)| b != &bytes);
                    if stale {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            let rgba = img.to_rgba8();
                            let (iw, ih) = rgba.dimensions();
                            let color = egui::ColorImage::from_rgba_unmultiplied([iw as usize, ih as usize], rgba.as_raw());
                            let tex = ui.ctx().load_texture(format!("mk-class-thumb-{}", row.r), color, egui::TextureOptions::LINEAR);
                            c.thumbs.map.insert(row.r.clone(), (bytes.clone(), tex));
                        } else {
                            c.thumbs.map.remove(&row.r);
                        }
                    }
                }
            }
            let mut drawn = false;
            if let Some((_, tex)) = c.thumbs.map.get(&row.r) {
                let tw = row.thumb.as_ref().and_then(|t| t.get("w")).and_then(serde_json::Value::as_f64).unwrap_or(192.0) as f32;
                let thh = row.thumb.as_ref().and_then(|t| t.get("h")).and_then(serde_json::Value::as_f64).unwrap_or(120.0) as f32;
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

/// The class room panel in the live session: roster from the live peers/presence, panel drawn, `ClassAct` applied to
/// this window's class state (Start/End/LookIn/Follow/Help/Back/Leave).
pub fn live_panel(app: &mut crate::UiApp, ctx: &egui::Context) {
    use cc_markup::live_classroom::roster;
    let Some(s) = app.live.as_ref().filter(|s| s.app == "markupcraft") else { return };
    let peers: Vec<(f64, serde_json::Value)> = s
        .doc
        .peers
        .values()
        .map(|p| (p.c as f64, serde_json::json!({"c": p.c, "name": p.name, "role": p.role, "state": p.state})))
        .collect();
    let presence: Vec<(f64, serde_json::Value)> = s.doc.presence.iter().map(|(c, v)| (*c as f64, crate::livestate::to_json(v))).collect();
    let me = s.doc.c as f64;
    let role = s.doc.role.clone();
    app.markup_class_ui.me = s.doc.c;
    app.markup_class_ui.session = s.doc.session.clone();
    let rows = roster(&peers, &presence, &app.markup_class_ui.store.rooms, me, &app.markup_class_ui.looking, app.markup_class_ui.helping);
    let now = cc_clock::now_ms();
    let welcomed = s.doc.is_live();
    let host = s.doc.peers.values().find(|p| p.role == "host" && p.c != s.doc.c).map(|p| (p.c, p.name.clone()));
    let host_name = host.as_ref().map(|(_, n)| n.clone()).unwrap_or_default();
    let host_on = host
        .as_ref()
        .and_then(|(c, _)| s.doc.presence.get(c))
        .map(|p| crate::livestate::to_json(p))
        .and_then(|p| p.get("cls").and_then(|c| c.get("on")).and_then(serde_json::Value::as_f64))
        == Some(1.0);
    let act = panel(ctx, &mut app.markup_class_ui, &rows, &role, now);
    let _plan = tick_class(&mut app.markup_class_ui, &role, welcomed, host_on, &host_name, now);
    match act {
        Some(ClassAct::Start) => {
            let role = app.live.as_ref().map(|s| s.doc.role.clone()).unwrap_or_default();
            let students = app.live.as_ref().map(|s| s.doc.peers.values().filter(|p| p.c != s.doc.c).count()).unwrap_or(0);
            if start_class(&mut app.markup_class_ui, &role, students).is_err() {
                app.message = "The class room could not start.".into();
            }
        }
        Some(ClassAct::End) => {
            app.markup_class_ui.mode = "off".into();
            app.markup_class_ui.looking.clear();
            app.markup_class_ui.helping = false;
            app.markup_class_ui.own = None;
            app.markup_class_ui.store.clear();
        }
        Some(ClassAct::LookIn(r)) => {
            let room = app.markup_class_ui.store.rooms.get(&r);
            if room.is_some_and(|x| x.big) {
                app.message = "That student's file is too large to look in.".into();
            } else if room.is_none() || app.markup_class_ui.store.copy(&r).is_null() {
                app.message = "That student's copy has not arrived yet.".into();
            } else {
                let copy = app.markup_class_ui.store.copy(&r);
                let snap: Vec<u8> = copy
                    .get("snap")
                    .and_then(serde_json::Value::as_array)
                    .map(|a| a.iter().filter_map(serde_json::Value::as_u64).map(|x| x as u8).collect())
                    .unwrap_or_default();
                let ops: Vec<serde_json::Value> = copy.get("ops").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
                let c = app.markup_class_ui.store.rooms.get(&r).map(|x| x.c).unwrap_or(0) as f64;
                let own = app.pdf.as_ref().map(|p| {
                    cc_live::msgpack::pack(&crate::livestate::to_mp(&crate::markuplive::state_json(&p.store))).unwrap_or_default()
                });
                if app.pdf.as_mut().is_some_and(|p| crate::markuplive::apply_copy(p, &snap, &ops, c)) {
                    app.markup_class_ui.own = own;
                    app.markup_class_ui.looking = r;
                    app.markup_class_ui.helping = false;
                } else {
                    app.message = "That student's copy could not be opened.".into();
                }
            }
        }
        Some(ClassAct::Follow(c)) => {
            if let Some(p) = app.pdf.as_mut() {
                p.markup_follow.follow(c, false);
            }
        }
        Some(ClassAct::HelpOn) => {
            if !app.markup_class_ui.looking.is_empty() {
                app.markup_class_ui.helping = true;
            }
        }
        Some(ClassAct::HelpOff) => app.markup_class_ui.helping = false,
        Some(ClassAct::Back) => {
            if let Some(own) = app.markup_class_ui.own.take()
                && let Some(p) = app.pdf.as_mut()
            {
                crate::markuplive::apply_copy(p, &own, &[], 0.0);
            }
            app.markup_class_ui.looking.clear();
            app.markup_class_ui.helping = false;
        }
        Some(ClassAct::Leave) => app.markup_class_ui.mode = "left".into(),
        None => {}
    }
}

/// Seal a class payload as its JSON-byte-array `b` (msgpack then XChaCha20-Poly1305).
pub fn seal_json(key: &[u8; 32], payload: &serde_json::Value) -> Option<serde_json::Value> {
    let mp = crate::livestate::to_mp(payload);
    let bytes = cc_live::msgpack::pack(&mp).ok()?;
    let nonce: [u8; 24] = cc_markup::live_classroom::random_bytes(24)?.try_into().ok()?;
    let sealed = cc_markup::live_classroom::seal_with_nonce(key, &bytes, &nonce);
    Some(serde_json::Value::Array(sealed.into_iter().map(|b| serde_json::json!(b)).collect()))
}

/// Open a class payload's JSON-byte-array `b` back to its JSON value.
pub fn open_json(key: &[u8; 32], data: &serde_json::Value) -> Option<serde_json::Value> {
    let bytes: Vec<u8> = data
        .as_array()?
        .iter()
        .filter_map(serde_json::Value::as_u64)
        .map(|x| x as u8)
        .collect();
    let plain = cc_markup::live_classroom::open_with_key(key, &bytes)?;
    let mp = cc_live::msgpack::unpack(&plain).ok()?;
    Some(crate::livestate::to_json(&mp))
}

/// The class op for one of this window's sealed edits (room key, sealed payload, `wire_op`).
pub fn seal_wire(
    c: &mut ClassUi,
    student_c: f64,
    dir: &str,
    kind: &str,
    payload: &serde_json::Value,
    other_presence: Option<&serde_json::Value>,
    x: Option<&serde_json::Value>,
) -> Option<serde_json::Value> {
    use cc_markup::live_classroom::{room_key, room_of, wire_op};
    let (sk, _) = c.keys?;
    let key = room_key(&sk, student_c, dir, &c.session, other_presence)?;
    let sealed = seal_json(&key, payload)?;
    Some(wire_op(&room_of(student_c), dir, kind, &sealed, x))
}

/// Open a received class op's sealed payload with this window's room key.
pub fn open_wire(
    c: &mut ClassUi,
    student_c: f64,
    dir: &str,
    other_presence: Option<&serde_json::Value>,
    o: &serde_json::Value,
) -> Option<serde_json::Value> {
    use cc_markup::live_classroom::room_key;
    let (sk, _) = c.keys?;
    let key = room_key(&sk, student_c, dir, &c.session, other_presence)?;
    open_json(&key, o.get("b")?)
}

/// The 1 s upkeep tick's decisions for this window's class room state.
pub fn class_tick(c: &ClassUi, role: &str, welcomed: bool, host_on: bool, stash: usize) -> cc_markup::live_classroom::TickPlan {
    cc_markup::live_classroom::tick_plan(&c.mode, role, welcomed, host_on, stash)
}

/// The gated 1 s class tick: nothing before the first second; a welcomed non-host seeing the host's marker becomes
/// pending with a fresh key pair.
pub fn tick_class(c: &mut ClassUi, role: &str, welcomed: bool, host_on: bool, host_name: &str, now: f64) -> cc_markup::live_classroom::TickPlan {
    use cc_markup::live_classroom::{TICK_EVERY, TickPlan, hex, random_key_pair, tick_plan};
    if now - c.last_tick < TICK_EVERY {
        return TickPlan { enter_pending: false, publish: false, retry_stash: false, send_thumb: false, emit_tick: false };
    }
    c.last_tick = now;
    let plan = tick_plan(&c.mode, role, welcomed, host_on, 0);
    if plan.enter_pending && let Some((sk, pk)) = random_key_pair() {
        c.keys = Some((sk, pk));
        c.pk = hex(&pk);
        c.mode = "pending".into();
        c.host_name = host_name.to_string();
    }
    plan
}


/// Wrap one local change and its inverse as class room ops for the Share route; None when this window does not share.
pub fn sealed_step(
    c: &mut ClassUi,
    ops: &serde_json::Value,
    inv: &serde_json::Value,
    other_presence: Option<&serde_json::Value>,
) -> Option<(serde_json::Value, serde_json::Value)> {
    use cc_markup::live_classroom::{route_mode, shared_c, shared_dir, RouteDecision};
    if route_mode(&c.mode, !c.looking.is_empty(), c.helping) != RouteDecision::Share {
        return None;
    }
    let dir = shared_dir(&c.mode);
    let looked = c.store.rooms.get(&c.looking).map(|r| r.c as f64);
    let student = shared_c(&c.mode, c.me as f64, looked);
    if student == 0.0 {
        return None;
    }
    let x = c.edits.add(ops.clone());
    let payload = c.edits.payload(x as f64, dir)?;
    let fwd = seal_wire(c, student, dir, "O", &payload, other_presence, Some(&serde_json::json!(x)))?;
    let xi = c.edits.add(inv.clone());
    let inv_payload = c.edits.payload(xi as f64, dir)?;
    let back = seal_wire(c, student, dir, "O", &inv_payload, other_presence, Some(&serde_json::json!(xi)))?;
    c.edits.set_inv(x, xi);
    Some((fwd, back))
}

/// A class op arriving from someone else: the teacher opens a student's sealed payload, ingests it and applies the
/// ops when looking at that room; a student opens the teacher's payload (a help message sets `helper`).
pub fn inbound_wire(
    c: &mut ClassUi,
    store: &mut cc_markup::model::Store,
    o: &serde_json::Value,
    sender_presence: Option<&serde_json::Value>,
    sender_name: &str,
    me: f64,
    now: f64,
) -> Option<usize> {
    use cc_markup::live_classroom::{Foreign, Ingest, finish_snapshot, foreign_route, ingest, room_of};
    match foreign_route(&c.mode, Some(o), me) {
        Foreign::Ingest(student) => {
            let plain = open_wire(c, student, "s", sender_presence, o)?;
            let room = room_of(student);
            match ingest(&mut c.store, &room, student, sender_name, &plain, &c.looking, now) {
                Ingest::Ops { applied, .. } => {
                    if applied {
                        let ops = plain.get("ops")?;
                        Some(crate::markuplive::apply_ops(store, ops))
                    } else {
                        None
                    }
                }
                Ingest::SnapPiece(Some(done)) => {
                    finish_snapshot(&mut c.store, &room, &done, now);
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
