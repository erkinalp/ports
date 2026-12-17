//! The presence overlay over a view (`live-presence.js`'s `frame` / `drawPresence`): the other people on this space —
//! their selections as dashed boxes in their colour, their pointers as arrows with a name label, and the people on
//! another space listed at the top right. The data is `cc_takeoff::live_presence`'s (`presence_overlay`'s rows and
//! `OverlayState::frame`'s eased points); the coordinates are the view's screen pixels. The cameras (3D views) and the
//! easing driver are the caller's.

use cc_takeoff::jv;
use cc_takeoff::live_presence::{label_place, presence_arrow};
use serde_json::Value;

fn dashed_rect(painter: &egui::Painter, r: egui::Rect, stroke: egui::Stroke) {
    let [a, b, c, d] = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    for (p, q) in [(a, b), (b, c), (c, d), (d, a)] {
        painter.extend(egui::Shape::dashed_line(&[p, q], stroke, 5.0, 4.0));
    }
}

/// Draws the overlay: `data` is `presence_overlay`'s `{ here, away }`, `points` is the last `OverlayState::frame`
/// (`(colour, { point, cam })`); `w` × `h` is the view. A pointer without an eased point is not drawn.
pub fn draw_presence(painter: &egui::Painter, data: &Value, points: &[(f64, Value)], w: f64, h: f64) {
    use cc_takeoff::i18n::{F, tf};
    let colour_of = |row: &Value| {
        jv::str(row.get("colour")).and_then(|c| crate::pdfview::hex_color(c, 1.0)).unwrap_or(egui::Color32::from_rgb(0x1f, 0x6f, 0xd1))
    };
    let font = egui::FontId::proportional(12.0);
    let text_w = |text: &str| -> f64 { painter.layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE).size().x as f64 };
    if let Some(rows) = data.get("here").and_then(Value::as_array) {
        for row in rows {
            let c = colour_of(row);
            // their selections: a dashed box in their colour (+4 px each side)
            if let Some(boxes) = row.get("boxes").and_then(Value::as_array) {
                for b in boxes {
                    let a: Vec<f64> = b.as_array().map(|x| x.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
                    if a.len() != 4 {
                        continue;
                    }
                    let r = egui::Rect::from_min_size(
                        egui::pos2((a[0] - 4.0) as f32, (a[1] - 4.0) as f32),
                        egui::vec2((a[2] + 8.0) as f32, (a[3] + 8.0) as f32),
                    );
                    dashed_rect(painter, r, egui::Stroke::new(1.5, c.gamma_multiply(0.8)));
                }
            }
            // their pointer: the arrow at the eased point and the name label beside it
            let id = row.get("c").and_then(Value::as_f64);
            let point = points
                .iter()
                .find(|(x, _)| Some(*x) == id)
                .and_then(|(_, v)| v.get("point"))
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<f64>>())
                .filter(|a| a.len() == 2);
            let Some(s) = point else { continue };
            let arrow: Vec<egui::Pos2> = presence_arrow([s[0], s[1]]).iter().map(|p| egui::pos2(p[0] as f32, p[1] as f32)).collect();
            painter.add(egui::Shape::convex_polygon(arrow, c, egui::Stroke::NONE));
            let text = jv::str(row.get("label")).filter(|t| !t.is_empty()).or_else(|| jv::str(row.get("name"))).unwrap_or("").to_string();
            if text.is_empty() {
                continue;
            }
            let tw = text_w(&text);
            let [lx, ly] = label_place(s[0] + 12.0, s[1] + 24.0, tw, w, h);
            let rect = egui::Rect::from_min_size(egui::pos2((lx - 4.0) as f32, (ly - 13.0) as f32), egui::vec2((tw + 8.0) as f32, 17.0));
            painter.rect_filled(rect, 0.0, c.gamma_multiply(0.92));
            painter.text(egui::pos2(lx as f32, ly as f32), egui::Align2::LEFT_BOTTOM, text, font.clone(), egui::Color32::WHITE);
        }
    }
    // the people on another sheet, storey or space: one line each at the top right
    if let Some(rows) = data.get("away").and_then(Value::as_array) {
        for (i, row) in rows.iter().take(6).enumerate() {
            let name = jv::str(row.get("name")).filter(|s| !s.is_empty()).unwrap_or("someone").to_string();
            let sp = jv::str(row.get("sp")).unwrap_or("");
            let text =
                if sp.is_empty() { name } else { tf("live.presence.elsewhere", &[("name", F::S(name)), ("where", F::S(sp.to_string()))]) };
            let tw = text_w(&text);
            let [lx, ly] = label_place(w - tw - 16.0, 22.0 + i as f64 * 20.0, tw, w, h);
            let c = colour_of(row);
            painter.text(egui::pos2(lx as f32, ly as f32), egui::Align2::LEFT_BOTTOM, text, font.clone(), c.gamma_multiply(0.75));
        }
    }
}
