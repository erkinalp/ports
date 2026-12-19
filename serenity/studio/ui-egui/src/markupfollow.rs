//! MarkupCraft's side of following (`live-follow.js`'s `attachFollow` view): the view body this window sends, `step2d`
//! toward someone's 2D view, `goSpace` to another sheet, and one tracker tick per frame.

use cc_markup::live_follow::{FollowView, fit_units, view_body};
use serde_json::Value;

use crate::pdfview::PdfView;

struct MkFollow<'a> {
    p: &'a mut PdfView,
    rect: egui::Rect,
}

impl FollowView for MkFollow<'_> {
    fn has_apply(&self) -> bool {
        false
    }
    fn mine(&mut self) -> Option<Value> {
        self.p.markup_follow_mine(self.rect)
    }
    fn move_view(&mut self, their: &Value, _use_apply: bool) -> bool {
        self.p.markup_follow_step2d(self.rect, their)
    }
    fn go_space(&mut self, sp: &str) -> bool {
        self.p.markup_follow_go_space(sp)
    }
    fn space_name(&self, sp: &str) -> String {
        self.p.sheet_label_for(sp)
    }
}

impl PdfView {
    pub(crate) fn markup_follow_mine(&self, rect: egui::Rect) -> Option<Value> {
        if self.mode != "markup" {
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
        let v = view_body(&serde_json::json!({
            "k": "2d", "c": [a[0], a[1]], "u": u,
            "w": f64::from(rect.width()), "h": f64::from(rect.height()),
        }));
        (!v.is_null()).then_some(v)
    }

    fn markup_follow_step2d(&mut self, rect: egui::Rect, their: &Value) -> bool {
        if self.cur.pages.get(self.page).is_none() {
            return false;
        }
        let (w, h) = (f64::from(rect.width()), f64::from(rect.height()));
        let origin = rect.min + self.pan;
        let centre = rect.center();
        let a = self.to_pdf(origin, centre);
        let b = self.to_pdf(origin, centre + egui::vec2(10.0, 0.0));
        let now_u = (b[0] - a[0]).hypot(b[1] - a[1]) / 10.0;
        if let Some(want) = fit_units(their, w, h)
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
            let q = self.screen_of([cx, cy]);
            let sx = f64::from(self.pan.x) + q[0];
            let sy = f64::from(self.pan.y) + q[1];
            let (dx, dy) = (w / 2.0 - sx, h / 2.0 - sy);
            if dx.abs() > 0.5 || dy.abs() > 0.5 {
                self.pan += egui::vec2(dx as f32, dy as f32);
            }
        }
        true
    }

    fn markup_follow_go_space(&mut self, sp: &str) -> bool {
        if self.mode != "markup" {
            return false;
        }
        let Some((fid, pg)) = sp.split_once(':') else { return false };
        let Ok(page) = pg.parse::<usize>() else { return false };
        if self.cur.id == fid {
            if page < self.cur.pages.len() {
                self.page = page;
                self.fitted = false;
                return true;
            }
            return false;
        }
        if let Some(j) = self.others.iter().position(|f| f.id == fid) {
            self.switch(j);
            self.page = if page < self.cur.pages.len() { page } else { 0 };
            self.fitted = false;
            return true;
        }
        false
    }

    fn sheet_label_for(&self, sp: &str) -> String {
        let (fid, pg) = sp.split_once(':').unwrap_or((sp, "0"));
        let page = pg.parse::<usize>().unwrap_or(0) + 1;
        match self.files().into_iter().find(|f| f.id == fid) {
            Some(_) => format!("{fid} p{page}"),
            None => sp.to_string(),
        }
    }

    /// One tick of following after the view is drawn; the note goes to the markup message.
    pub fn markup_follow_tick(&mut self, rect: egui::Rect, peers: &[(f64, Value)], presence: &[(f64, Value)], me: f64) {
        if self.mode != "markup" {
            return;
        }
        let here = self.sheet_key();
        let mut t = std::mem::take(&mut self.markup_follow);
        {
            let mut view = MkFollow { p: self, rect };
            t.track(peers, presence, me, &here, &mut view);
        }
        self.markup_follow = t;
        if let Some(note) = self.markup_follow.note.clone() {
            use cc_markup::i18n::{Fill, t};
            self.tools.message = match note.key {
                "live.follow.elsewhere" => t("live.follow.elsewhere", &[("name", Fill::S(note.name)), ("where", Fill::S(note.where_))]),
                _ => t("live.follow.cant", &[("name", Fill::S(note.name))]),
            };
        }
    }
}

impl PdfView {
    /// The follow chip (`attachFollow`'s chip): at the top-left of the sheet view in the followed person's colour;
    /// "Following / note" with Stop while following, or "asks everyone to follow" with Follow when a leader is present.
    pub fn markup_follow_chip(&mut self, ui: &mut egui::Ui, rect: egui::Rect, peers: &[(f64, Value)], presence: &[(f64, Value)], me: f64) {
        if self.mode != "markup" {
            return;
        }
        let leader = cc_markup::live_follow::FollowTracker::leader_now(peers, presence, me);
        if self.markup_follow.following == 0.0 && leader == 0.0 {
            return;
        }
        let name_of = |c: f64| {
            let name = peers
                .iter()
                .find(|(x, _)| *x == c)
                .map(|(_, p)| p.get("name").and_then(Value::as_str).unwrap_or("").to_string())
                .unwrap_or_default();
            let n = cc_markup::live_presence::clean_name(&name, 24);
            if n.is_empty() { cc_markup::i18n::t("live.someone", &[]) } else { n }
        };
        let (text, btn, following) = if self.markup_follow.following != 0.0 {
            let c = self.markup_follow.following;
            let text = match &self.markup_follow.note {
                Some(n) if n.key == "live.follow.elsewhere" => cc_markup::i18n::t(
                    "live.follow.elsewhere",
                    &[("name", cc_markup::i18n::Fill::S(n.name.clone())), ("where", cc_markup::i18n::Fill::S(n.where_.clone()))],
                ),
                Some(n) if n.key == "live.follow.cant" => {
                    cc_markup::i18n::t("live.follow.cant", &[("name", cc_markup::i18n::Fill::S(n.name.clone()))])
                }
                _ => cc_markup::i18n::t("live.follow.following", &[("name", cc_markup::i18n::Fill::S(name_of(c)))]),
            };
            (text, cc_markup::i18n::t("live.follow.stop", &[]), true)
        } else {
            (
                cc_markup::i18n::t("live.follow.asks", &[("name", cc_markup::i18n::Fill::S(name_of(leader)))]),
                cc_markup::i18n::t("live.follow.rejoin", &[]),
                false,
            )
        };
        let hex = cc_markup::live_presence::person_colour(if following { self.markup_follow.following } else { leader });
        let colour = crate::pdfview::hex_color(&hex, 1.0).unwrap_or(egui::Color32::from_rgb(0x1f, 0x6f, 0xd1));
        let mut act = 0u8;
        egui::Area::new(egui::Id::new("mk_follow_chip")).order(egui::Order::Foreground).fixed_pos(rect.min + egui::vec2(8.0, 8.0)).show(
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
            self.markup_follow.stop();
        } else if act == 2 {
            self.markup_follow.follow(leader, true);
        }
    }
}
