//! TakeoffCraft's side of following (`live-follow.js`'s `attachFollow` view): the view body this window sends (`mine`),
//! `step2d` toward someone's 2D view (zoom to their units per pixel about the centre, then pan their centre to the
//! middle), `goSpace` to another sheet, and one tick of the tracker per frame from the live session's peers and
//! presence. The note words go to the takeoff's message line; the follow chip is the view's own.

use cc_takeoff::i18n::{F, t, tf};
use cc_takeoff::live_follow::{FollowTracker, FollowView, fit_units, view_body};
use serde_json::Value;

use crate::pdfview::PdfView;

struct TkFollow<'a> {
    p: &'a mut PdfView,
    rect: egui::Rect,
}

impl FollowView for TkFollow<'_> {
    /// TakeoffCraft's presence view has no `apply` (a 2D view moves by `step2d`).
    fn has_apply(&self) -> bool {
        false
    }
    fn mine(&mut self) -> Option<Value> {
        self.p.follow_mine(self.rect)
    }
    fn move_view(&mut self, their: &Value, _use_apply: bool) -> bool {
        self.p.follow_step2d(self.rect, their)
    }
    fn go_space(&mut self, sp: &str) -> bool {
        self.p.follow_go_space(sp)
    }
    fn space_name(&self, sp: &str) -> String {
        self.p.takeoff.sheet_label(sp)
    }
}

impl PdfView {
    /// `attachFollow`'s `mine()`: the 2D view body this window sends — the view centre in PDF user units, the units
    /// per pixel there, the view's size in pixels. None in the 3D check view or without a page.
    pub(crate) fn follow_mine(&self, rect: egui::Rect) -> Option<Value> {
        if self.mode != "takeoff" || self.d3.is_some() {
            return None;
        }
        self.cur.pages.get(self.page)?;
        let origin = rect.min + self.pan;
        let centre = rect.center();
        let a = self.to_pdf(origin, centre);
        let b = self.to_pdf(origin, centre + egui::vec2(10.0, 0.0));
        let u = (b[0] - a[0]).hypot(b[1] - a[1]) / 10.0;
        if !u.is_finite() || u <= 0.0 {
            return None;
        }
        view_body(Some(&serde_json::json!({
            "k": "2d",
            "c": [a[0], a[1]],
            "u": u,
            "w": f64::from(rect.width()),
            "h": f64::from(rect.height()),
        })))
    }

    /// `step2d(their)`: zoom to their units per pixel about the view's centre (when it differs by more than 0.2 %),
    /// then pan their centre to the middle (when it is more than half a pixel off). False without a page.
    fn follow_step2d(&mut self, rect: egui::Rect, their: &Value) -> bool {
        let Some(info) = self.cur.pages.get(self.page) else { return false };
        let tr = info.transform;
        let (w, h) = (f64::from(rect.width()), f64::from(rect.height()));
        let origin = rect.min + self.pan;
        let centre = rect.center();
        let a = self.to_pdf(origin, centre);
        let b = self.to_pdf(origin, centre + egui::vec2(10.0, 0.0));
        let now_u = (b[0] - a[0]).hypot(b[1] - a[1]) / 10.0;
        if let Some(want) = fit_units(Some(their), w, h)
            && want.is_finite()
            && want > 0.0
            && (now_u / want).ln().abs() > 0.002
        {
            let k = (now_u / want) as f32;
            let at = rect.center() - rect.min;
            self.pan = at - (at - self.pan) * k;
            self.zoom *= f64::from(k);
        }
        let c = their.get("c").and_then(Value::as_array).cloned().unwrap_or_default();
        let (cx, cy) = (c.first().and_then(Value::as_f64).unwrap_or(f64::NAN), c.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN));
        if cx.is_finite() && cy.is_finite() {
            let (vx, vy) = cc_io_takeoff::pdfread::to_viewport(&tr, cx, cy);
            let z = self.zoom;
            let sx = f64::from(self.pan.x) + vx * z;
            let sy = f64::from(self.pan.y) + vy * z;
            let dx = w / 2.0 - sx;
            let dy = h / 2.0 - sy;
            if dx.abs() > 0.5 || dy.abs() > 0.5 {
                self.pan += egui::vec2(dx as f32, dy as f32);
            }
        }
        true
    }

    /// `goSpace(key)`: show another sheet of the open set — the file switched when it is another open file, its page
    /// shown and fitted. False for an unknown key or an unopened file.
    fn follow_go_space(&mut self, sp: &str) -> bool {
        if self.mode != "takeoff" {
            return false;
        }
        let Some((hash, pg)) = sp.split_once(':') else { return false };
        let Ok(page) = pg.parse::<usize>() else { return false };
        if self.cur.hash() == hash {
            if page < self.cur.pages.len() {
                self.page = page;
                self.fitted = false;
                return true;
            }
            return false;
        }
        if let Some(j) = self.others.iter().position(|f| f.hash() == hash) {
            self.switch(j);
            self.page = if page < self.cur.pages.len() { page } else { 0 };
            self.fitted = false;
            return true;
        }
        false
    }

    /// One tick of following (`attachFollow`'s `track`), after the view is drawn: `peers` and `presence` are the live
    /// session's (presence as JSON), `me` this window's client. The tracker's note goes to the takeoff message.
    pub fn follow_tick(&mut self, rect: egui::Rect, peers: &[(f64, Value)], presence: &[(f64, Value)], me: f64) {
        if self.mode != "takeoff" {
            return;
        }
        let here = self.takeoff.cur_sheet.clone();
        let mut t = std::mem::take(&mut self.follow);
        {
            let mut view = TkFollow { p: self, rect };
            t.track(peers, presence, me, &here, &mut view);
        }
        self.follow = t;
        if let Some(note) = self.follow.note.clone() {
            use cc_takeoff::i18n::{F, tf};
            self.takeoff.message = match note.key {
                "live.follow.elsewhere" => tf("live.follow.elsewhere", &[("name", F::S(note.name)), ("where", F::S(note.where_))]),
                _ => tf("live.follow.cant", &[("name", F::S(note.name))]),
            };
        }
    }
}

fn peer_name(peers: &[(f64, Value)], c: f64) -> String {
    let raw =
        peers.iter().find(|(x, _)| *x == c).map(|(_, p)| cc_takeoff::jv::str(p.get("name")).unwrap_or("").to_string()).unwrap_or_default();
    let n = cc_takeoff::live_presence::clean_name(Some(&Value::String(raw)), 24);
    if n.is_empty() { t("live.someone") } else { n }
}

impl PdfView {
    /// The follow chip (`attachFollow`'s chip in `live-follow.js`), at the top left of the sheet view: while following
    /// someone, "Following {name}" (or the tracker's note: on another sheet / cannot follow) with Stop; otherwise,
    /// when a leader (host with `ld === 1`) asks everyone to follow, "{name} asks everyone to follow" with Follow.
    /// The button stops following or follows the leader.
    pub fn follow_chip(&mut self, ui: &mut egui::Ui, rect: egui::Rect, peers: &[(f64, Value)], presence: &[(f64, Value)], me: f64) {
        if self.mode != "takeoff" {
            return;
        }
        let leader = FollowTracker::leader_now(peers, presence, me);
        if self.follow.following == 0.0 && leader == 0.0 {
            return;
        }
        let (text, btn, following) = if self.follow.following != 0.0 {
            let c = self.follow.following;
            let text = match &self.follow.note {
                Some(n) if n.key == "live.follow.elsewhere" => {
                    tf("live.follow.elsewhere", &[("name", F::S(n.name.clone())), ("where", F::S(n.where_.clone()))])
                }
                Some(n) if n.key == "live.follow.cant" => tf("live.follow.cant", &[("name", F::S(n.name.clone()))]),
                _ => tf("live.follow.following", &[("name", F::S(peer_name(peers, c)))]),
            };
            (text, t("live.follow.stop"), true)
        } else {
            (tf("live.follow.asks", &[("name", F::S(peer_name(peers, leader)))]), t("live.follow.rejoin"), false)
        };
        let hex = cc_takeoff::live_presence::person_colour(Some(&Value::from(if following { self.follow.following } else { leader })));
        let colour = crate::pdfview::hex_color(&hex, 1.0).unwrap_or(egui::Color32::from_rgb(0x1f, 0x6f, 0xd1));
        let mut act = 0u8;
        egui::Area::new(egui::Id::new("tk_follow_chip")).order(egui::Order::Foreground).fixed_pos(rect.min + egui::vec2(8.0, 8.0)).show(
            ui.ctx(),
            |ui| {
                egui::Frame::popup(ui.style()).fill(colour).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(text).color(egui::Color32::WHITE).strong());
                        if ui.add(crate::shell::Btn::new(btn)).clicked() {
                            act = if following { 1 } else { 2 };
                        }
                    });
                });
            },
        );
        if act == 1 {
            self.follow.stop();
        } else if act == 2 {
            self.follow.follow(leader, true);
        }
    }
}
