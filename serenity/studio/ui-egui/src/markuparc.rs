//! MarkupCraft's Arc tool UI (M.7, 0.9 FX.137), ported from `arc-draw-ui.js` over `cc_markup::arc_tool` and
//! `cc_markup::arcs_lib`: the ten methods' chooser (`ARC_METHODS`), clicks and typed angle / length / radius /
//! direction input, the pointer preview, the started → point → value → back → finish flow (errors take the last input
//! back) and the `markup.arc` command. The method and typed input use the same `MarkupTools` state as the tool bar;
//! a typed number opens a small box by the pointer and Enter places it.

use cc_markup::i18n::t0;
use egui::Pos2;

use crate::pdfview::PdfView;

impl PdfView {
    /// The Arc tool's value box: a typed angle / length / radius / direction beside the pointer, Enter places it.
    /// A digit, '.' or '-' while the arc waits for a number opens it (`keys-ui.js`).
    pub fn arc_typing(&mut self, ui: &mut egui::Ui, origin: Pos2) {
        if self.tools.tool != "arc" || !self.tools.arc_started() || !self.tools.arc_numeric() {
            return;
        }
        if self.tools.arc_typed.is_none() && !ui.ctx().egui_wants_keyboard_input() {
            let first = ui.input(|i| {
                i.events.iter().find_map(|e| {
                    let egui::Event::Text(t) = e else { return None };
                    let mut cs = t.chars();
                    match (cs.next(), cs.next()) {
                        (Some(c), None) if c.is_ascii_digit() || c == '.' || c == '-' => Some(c),
                        _ => None,
                    }
                })
            });
            if let Some(c) = first {
                self.tools.arc_typed = Some(c.to_string());
            }
        }
        let Some(role) = self.tools.arc_role() else { return };
        if !matches!(role, "angle" | "length" | "radius" | "direction") {
            return;
        }
        let Some(mut text) = self.tools.arc_typed.clone() else { return };
        let pos = match self.pointer {
            Some(p) => {
                let s = self.screen_of(p);
                origin + egui::Vec2::new(s[0] as f32 + 14.0, s[1] as f32 + 14.0)
            }
            None => origin + egui::Vec2::new(40.0, 40.0),
        };
        let mut enter = false;
        let mut esc = false;
        egui::Area::new(ui.make_persistent_id("mc-arc-value")).fixed_pos(pos).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut text).hint_text(t0(&format!("arc.type.{role}"))).desired_width(170.0));
            r.request_focus();
            enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        });
        if esc {
            self.tools.arc_typed = None;
            self.tools.message = self.tools.arc_hint();
            return;
        }
        if enter {
            let key = self.sheet_key();
            let cal = self.store.calibrations.get(&key).cloned();
            let rot = self.page_rot();
            self.tools.arc_typed = Some(text.clone());
            if let Err(e) = self.tools.arc_type(&mut self.store, &key, &text, cal.as_ref(), rot) {
                self.tools.message = e;
            }
            return;
        }
        self.tools.arc_typed = Some(text);
    }
}

/// Run `markup.arc`: "" (the hint) | method:<3P|SCE|SCA|SCL|SEA|SED|SER|CSE|CSA|CSL> | type:TEXT (a typed value for
/// the step waiting) | back | cancel. Clicks come through `markup.tool=arc` and `markup.down` / `markup.move`.
pub fn run(p: &mut PdfView, name: &str) -> Result<(), String> {
    let (k, arg) = name.split_once(':').unwrap_or((name, ""));
    match k {
        "" => {
            p.tools.message = p.tools.arc_hint();
            Ok(())
        }
        "method" => {
            if p.tools.arc_method_set(arg) {
                Ok(())
            } else {
                Err(format!("markup.arc: unknown method {arg} (one of {})", cc_markup::arc_tool::ARC_METHODS.join(", ")))
            }
        }
        "type" => {
            let key = p.sheet_key();
            let cal = p.store.calibrations.get(&key).cloned();
            let rot = p.page_rot();
            p.tools.arc_typed = Some(arg.to_string());
            p.tools.arc_type(&mut p.store, &key, arg, cal.as_ref(), rot)
        }
        "back" => {
            p.tools.arc_back();
            Ok(())
        }
        "cancel" => {
            p.tools.cancel();
            Ok(())
        }
        other => Err(format!("markup.arc: unknown action {other} (method:M, type:TEXT, back, cancel)")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markuptools::MarkupTools;
    use cc_markup::model::Store;
    use cc_markup::units::Cal;
    use serde_json::Value;

    fn cal() -> Cal {
        Cal { mm_per_pt: 0.35277777777777775, unit: "ft".into(), label: "1/4\" = 1'-0\"".into() }
    }

    #[test]
    fn arc_method_box_and_clicks_build_the_arc_in_one_step() {
        let mut s = Store::new();
        let mut m = MarkupTools::default();
        m.px = 1.0;
        m.set_tool(&mut s, "f1:0", "arc");
        assert!(!m.arc_method_set("ZZ"));
        assert_eq!(m.arc_method, "3P");
        assert!(m.arc_method_set("SCA"));
        m.set_tool(&mut s, "f1:0", "arc");
        // Start, Center, Angle: two clicks, then a typed 90°
        m.arc_press(&mut s, "f1:0", [80.0, 50.0]);
        m.arc_press(&mut s, "f1:0", [50.0, 50.0]);
        assert_eq!(m.arc_role(), Some("angle"));
        assert!(m.arc_numeric());
        // the pointer's preview at the third step is the arc through the angle (the pointer is a quarter turn round)
        m.mv(&s, [50.0, 80.0], [50.0, 80.0], false);
        let pv = m.preview(&s, "f1:0", None);
        assert_eq!(pv.len(), 1);
        assert_eq!(pv[0].kind, "arc");
        // a bad typed value says the degrees message and adds nothing
        m.arc_typed = Some("abc".into());
        m.arc_type(&mut s, "f1:0", "abc", Some(&cal()), 0.0).unwrap();
        assert_eq!(m.message, t0("arc.err.degrees"));
        assert!(s.on_sheet("f1:0").is_empty());
        assert_eq!(m.arc_pending_v().len(), 2);
        // a good one finishes the arc
        m.arc_type(&mut s, "f1:0", "90", Some(&cal()), 0.0).unwrap();
        assert!(!m.arc_started());
        assert_eq!(s.on_sheet("f1:0").len(), 1);
        let arc = s.on_sheet("f1:0")[0];
        assert_eq!(arc.kind, "arc");
        assert_eq!(arc.pts().len(), 3);
        assert!((arc.pts()[0][0] - 80.0).abs() < 1e-9 && (arc.pts()[0][1] - 50.0).abs() < 1e-9);
        assert!(s.undo().is_some());
        assert!(s.on_sheet("f1:0").is_empty());
    }

    #[test]
    fn arc_error_back_space_and_cancel() {
        let mut s = Store::new();
        let mut m = MarkupTools::default();
        m.px = 1.0;
        m.set_tool(&mut s, "f1:0", "arc");
        assert!(m.arc_method_set("3P"));
        // three collinear points: the last is taken back and the line error is said
        for p in [[0.0, 0.0], [10.0, 10.0], [20.0, 20.0]] {
            m.arc_press(&mut s, "f1:0", p);
        }
        assert_eq!(m.message, t0("arc.err.line"));
        assert_eq!(m.arc_pending_v().len(), 2);
        assert!(s.on_sheet("f1:0").is_empty());
        // Backspace takes one input back; one more empties the arc
        m.arc_back();
        assert_eq!(m.arc_pending_v().len(), 1);
        m.arc_back();
        assert!(!m.arc_started());
        // typed length needs a scale
        assert!(m.arc_method_set("SCL"));
        m.arc_press(&mut s, "f1:0", [0.0, 0.0]);
        m.arc_press(&mut s, "f1:0", [10.0, 0.0]);
        assert!(m.arc_numeric());
        m.arc_type(&mut s, "f1:0", "3", None, 0.0).unwrap();
        assert_eq!(m.message, t0("sketch.err.scale"));
        assert!(m.arc_started());
        m.cancel();
        assert!(!m.arc_started());
        // the typed value is not a point step
        m.set_tool(&mut s, "f1:0", "arc");
        m.arc_press(&mut s, "f1:0", [0.0, 0.0]);
        assert!(m.arc_type(&mut s, "f1:0", "90", Some(&cal()), 0.0).is_err());
        let _ = Value::Null;
    }

    #[test]
    fn takeoff_arc_methods_start_at_the_last_point_and_give_the_bulge() {
        use cc_takeoff::geom::P;
        let last = P::new(80.0, 50.0);
        let got = vec![serde_json::json!({ "x": 50.0, "y": 50.0 }), serde_json::json!(std::f64::consts::FRAC_PI_2)];
        let role = tkarc::next_role("SCA", &[got[0].clone()]);
        assert_eq!(role, Some("angle"));
        assert!(tkarc::scalar("angle") && !tkarc::scalar("center"));
        let seg = tkarc::finish("SCA", &last, &got, 1.0).unwrap();
        assert!((seg.end.x - 50.0).abs() < 1e-9 && (seg.end.y - 80.0).abs() < 1e-9, "{seg:?}");
        assert!((seg.b - 0.41421356237309503).abs() < 1e-9, "{}", seg.b);
        let got1 = vec![got[0].clone()];
        let pv = tkarc::preview("SCA", &last, &got1, &P::new(50.0, 80.0), 1.0).unwrap();
        assert!((pv.end.x - 50.0).abs() < 1e-6 && (pv.end.y - 80.0).abs() < 1e-6);
        let cv = tkarc::click_value("SCA", &last, &got1, &P::new(50.0, 80.0), 1.0);
        assert!((cv.as_f64().unwrap_or(0.0) - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "{cv}");
        assert_eq!(tkarc::finish("SCA", &last, &got1, 1.0).unwrap_err(), "incomplete");
        assert_eq!(tkarc::typed_value("angle", "90", None, &[1.0, 0.0, 0.0, -1.0]).unwrap(), std::f64::consts::FRAC_PI_2);
        assert_eq!(tkarc::typed_value("angle", "-45", None, &[1.0, 0.0, 0.0, -1.0]).unwrap(), -std::f64::consts::FRAC_PI_4);
        assert_eq!(tkarc::typed_value("angle", "abc", None, &[1.0, 0.0, 0.0, -1.0]), Err("arc.err.num"));
        assert_eq!(tkarc::typed_value("length", "3", None, &[1.0, 0.0, 0.0, -1.0]), Err("typein.err.noscale"));
        let v = tkarc::typed_value("length", "3", Some(0.5), &[1.0, 0.0, 0.0, -1.0]).unwrap();
        assert!((v - 6.0).abs() < 1e-9, "{v}");
        // mirrored user space: handedness -1
        assert_eq!(tkarc::handedness(&[1.0, 0.0, 0.0, -1.0]), 1.0);
        assert_eq!(tkarc::handedness(&[1.0, 0.0, 0.0, 1.0]), -1.0);
    }

    #[test]
    fn arc_command_and_method_persistence() {
        let blank = cc_io_markup::pages::blank_pdf(Some(&serde_json::json!({ "paper": "letter", "grid": "square", "pages": 1 })), "", 0.0);
        let mut v = PdfView::open("a.pdf", &blank).unwrap();
        v.batch_command("refresh").unwrap();
        v.tools.set_tool(&mut v.store, "f1:0", "arc");
        run(&mut v, "method:SCA").unwrap();
        assert_eq!(v.tools.arc_method, "SCA");
        assert!(run(&mut v, "method:NOPE").is_err());
        // a click through the pointer commands (the tool's down) starts the arc
        v.tools.arc_press(&mut v.store, "f1:0", [80.0, 50.0]);
        assert!(v.tools.arc_started());
        run(&mut v, "back").unwrap();
        assert!(!v.tools.arc_started());
        let p = v.tools.prefs_json();
        let mut t2 = MarkupTools::default();
        t2.load_prefs(&p);
        assert_eq!(t2.arc_method, "SCA");
        t2.load_prefs(&serde_json::json!({ "arcMethod": "nope" }));
        assert_eq!(t2.arc_method, "SCA");
    }
}

/// TakeoffCraft's arc segments for runs / areas / cut-outs (`takeoffcraft/app/arcmethods.js` over the shared
/// `cc_markup::arcs_lib`): the arc starts at the run's last point, the answers so far are sheet points `{x, y}` or
/// numbers, and the result is the new end point and the bulge on the last point (`geom.bulge_through`). Everything is
/// solved in the frame the person sees (`sg` = handedness: +1 or -1 when the sheet is mirrored).
pub mod tkarc {
    use cc_markup::arcs_lib;
    use cc_takeoff::geom::{P, bulge_through, dist};
    use serde_json::{Value, json};

    /// The ten methods in menu order.
    pub const METHOD_ORDER: [&str; 10] = ["3P", "SCE", "SCA", "SCL", "SEA", "SED", "SER", "CSE", "CSA", "CSL"];
    /// The steps a click or typed number gives a value (not a point).
    pub fn scalar(role: &str) -> bool {
        matches!(role, "angle" | "length" | "direction" | "radius")
    }

    /// `handedness(linear)` (the view matrix's first four numbers): +1 when CCW in sheet units looks CCW on screen.
    pub fn handedness(linear: &[f64; 4]) -> f64 {
        if linear[0] * linear[3] - linear[1] * linear[2] < 0.0 { 1.0 } else { -1.0 }
    }

    /// The roles after the start (the run's last point is the start).
    pub fn asks(id: &str) -> Vec<&'static str> {
        arcs_lib::roles_of(id).iter().copied().filter(|r| *r != "start").collect()
    }

    /// `nextRole(id, got)`: the step the arc waits for, or None once every input is in.
    pub fn next_role(id: &str, got: &[Value]) -> Option<&'static str> {
        asks(id).get(got.len()).copied()
    }

    fn flip(p: &P, sg: f64) -> Value {
        json!({ "x": p.x, "y": sg * p.y })
    }

    fn flip_val(v: &Value, sg: f64) -> Value {
        match v {
            Value::Object(o) => json!({
                "x": o.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
                "y": sg * o.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
            }),
            other => other.clone(),
        }
    }

    /// The inputs for arcs.js in ROLES order, in the seen frame, as far as `got` goes.
    fn vector(id: &str, last: &P, got: &[Value], sg: f64) -> Value {
        let mut out: Vec<Value> = Vec::new();
        let mut g = 0usize;
        for role in arcs_lib::roles_of(id) {
            if *role == "start" {
                out.push(flip(last, sg));
            } else if let Some(v) = got.get(g) {
                g = g.saturating_add(1);
                out.push(if v.is_number() { v.clone() } else { flip_val(v, sg) });
            } else {
                break;
            }
        }
        Value::Array(out)
    }

    /// One arc segment as the run stores it: the other end, a point between, the bulge from `last`.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Seg {
        pub end: P,
        pub mid: P,
        pub b: f64,
    }

    fn to_p(v: &Value, sg: f64) -> Option<P> {
        let o = v.as_object()?;
        Some(P::new(o.get("x")?.as_f64()?, sg * o.get("y")?.as_f64()?))
    }

    /// The arc (seen frame) as a segment from `last`: `{ ok, end, mid, b }` or an error code.
    fn segment(arc: &Value, last: &P, sg: f64) -> Result<Seg, String> {
        let three = arcs_lib::three_points(arc);
        let arr = three.as_array().cloned().unwrap_or_default();
        let [Some(mut s), Some(m), Some(mut e)] =
            [arr.first().and_then(|v| to_p(v, sg)), arr.get(1).and_then(|v| to_p(v, sg)), arr.get(2).and_then(|v| to_p(v, sg))]
        else {
            return Err("line".into());
        };
        if dist(&e, last) < dist(&s, last) {
            std::mem::swap(&mut s, &mut e);
        }
        let r = arc.get("r").and_then(Value::as_f64).unwrap_or(0.0);
        if dist(last, &e) < 1e-9 * (1.0 + r) {
            return Err("same".into());
        }
        let b = bulge_through(last, &m, &e);
        if b != 0.0 && b.is_finite() { Ok(Seg { end: e, mid: m, b }) } else { Err("line".into()) }
    }

    /// All inputs are in: the arc as `Ok(Seg)` or an error code (`same`, `line`, `chord`, `angle`, `direction`,
    /// `radius`, `incomplete`).
    pub fn finish(id: &str, last: &P, got: &[Value], sg: f64) -> Result<Seg, String> {
        if next_role(id, got).is_some() {
            return Err("incomplete".into());
        }
        let r = arcs_lib::solve(id, &vector(id, last, got, sg), None);
        if let Some(err) = r.get("error").and_then(Value::as_str) {
            return Err(err.to_string());
        }
        match r.get("arc") {
            Some(arc) => segment(arc, last, sg),
            None => Err("line".into()),
        }
    }

    /// The arc while the last input follows the pointer at `cursor`; None while earlier inputs are still missing.
    pub fn preview(id: &str, last: &P, got: &[Value], cursor: &P, sg: f64) -> Option<Seg> {
        // only the last input is still to come (the pointer is it)
        if got.len() + 1 != asks(id).len() {
            return None;
        }
        let r = arcs_lib::drag(id, &vector(id, last, got, sg), &flip(cursor, sg), None);
        let arc = r.get("arc")?;
        segment(arc, last, sg).ok()
    }

    /// A click at `p` for the step `role`: the point as it is, or the pointer's meaning (angle, distance, direction).
    pub fn click_value(id: &str, last: &P, got: &[Value], p: &P, sg: f64) -> Value {
        let Some(role) = next_role(id, got) else {
            return json!({ "x": p.x, "y": p.y });
        };
        if !scalar(role) {
            return json!({ "x": p.x, "y": p.y });
        }
        arcs_lib::pointer_value(id, &vector(id, last, got, sg), &flip(p, sg), None)
    }

    fn parse_degrees(s: &str) -> Option<f64> {
        let t = cc_markup::js::trim(s);
        let b = t.as_bytes();
        let mut i = 0usize;
        let mut sign = 1.0;
        if b.get(i) == Some(&b'+') {
            i += 1;
        } else if b.get(i) == Some(&b'-') {
            sign = -1.0;
            i += 1;
        }
        let ds = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        let mut digits = i - ds;
        if b.get(i) == Some(&b'.') {
            i += 1;
            let fs = i;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            digits += i - fs;
        }
        if digits == 0 {
            return None;
        }
        let num = t.get(ds..i)?; // the digits: the sign is applied below
        while b.get(i).is_some_and(|c| c.is_ascii_whitespace()) {
            i += 1;
        }
        let rest = t.get(i..).unwrap_or("").to_lowercase();
        if !matches!(rest.as_str(), "" | "°" | "deg" | "degree" | "degrees") {
            return None;
        }
        let v: f64 = num.parse().ok()?;
        Some(sign * v)
    }

    /// Typed text for an angle / direction / length / radius (degrees; the sheet's calibrated units).
    pub fn typed_value(role: &str, text: &str, ft_per_unit: Option<f64>, linear: &[f64; 4]) -> Result<f64, &'static str> {
        let s = text.trim().replace(['\u{2212}', '\u{2013}', '\u{2014}'], "-");
        if role == "angle" || role == "direction" {
            let deg = parse_degrees(&s).ok_or("arc.err.num")?;
            let rad = deg * std::f64::consts::PI / 180.0;
            if role == "angle" {
                return Ok(rad);
            }
            let u = cc_takeoff::typein::screen_dir(linear, rad.cos(), rad.sin()).ok_or("typein.err.read")?;
            return Ok((handedness(linear) * u.y).atan2(u.x));
        }
        if role == "length" || role == "radius" {
            let k = ft_per_unit.filter(|k| *k > 0.0).ok_or("typein.err.noscale")?;
            let ft = cc_takeoff::typein::signed_length(&s).ok_or("typein.err.read")?;
            if ft == 0.0 || !ft.is_finite() {
                return Err("typein.err.read");
            }
            return Ok(ft / k);
        }
        Err("typein.err.read")
    }
}
