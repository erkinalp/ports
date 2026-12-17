//! The presence overlay over a view (`live-presence.js`'s `frame` / `drawPresence`): dashed selection boxes in each
//! person's colour, arrows with clamped name labels, and the people on another space at the top right. The data is
//! `cc_markup::live_presence`'s (`presence_overlay` rows and `OverlayState::frame`'s eased points); coordinates are the
//! view's screen pixels. The cameras (3D views) and the easing driver are the caller's.

use cc_markup::i18n::{Fill, t};
use cc_markup::live_presence::{camera_glyph, camera_label_x, label_place, presence_arrow};
use serde_json::Value;

fn dashed_rect(painter: &egui::Painter, r: egui::Rect, stroke: egui::Stroke) {
    let [a, b, c, d] = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    for (p, q) in [(a, b), (b, c), (c, d), (d, a)] {
        painter.extend(egui::Shape::dashed_line(&[p, q], stroke, 5.0, 4.0));
    }
}

/// Draws the overlay: `data` is `presence_overlay`'s `{ here, away }`, `points` is the last `OverlayState::frame`
/// (`(colour, { point, cam })`); `w` × `h` is the view. A pointer without an eased point is not drawn.
pub fn draw_presence(painter: &egui::Painter, data: &Value, points: &[(f64, Value)], origin: egui::Pos2, w: f64, h: f64) {
    let colour_of = |row: &Value| {
        row.get("colour")
            .and_then(Value::as_str)
            .and_then(|c| crate::pdfview::hex_color(c, 1.0))
            .unwrap_or(egui::Color32::from_rgb(0x1f, 0x6f, 0xd1))
    };
    let font = egui::FontId::proportional(12.0);
    let text_w = |text: &str| -> f64 { painter.layout_no_wrap(text.to_string(), font.clone(), egui::Color32::WHITE).size().x as f64 };
    if let Some(rows) = data.get("here").and_then(Value::as_array) {
        for row in rows {
            let c = colour_of(row);
            if let Some(boxes) = row.get("boxes").and_then(Value::as_array) {
                for b in boxes {
                    let a: Vec<f64> = b.as_array().map(|x| x.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
                    if a.len() != 4 {
                        continue;
                    }
                    let r = egui::Rect::from_min_size(
                        egui::pos2((a[0] - 4.0) as f32 + origin.x, (a[1] - 4.0) as f32 + origin.y),
                        egui::vec2((a[2] + 8.0) as f32, (a[3] + 8.0) as f32),
                    );
                    dashed_rect(painter, r, egui::Stroke::new(1.5, c.gamma_multiply(0.8)));
                }
            }
            let id = row.get("c").and_then(Value::as_f64);
            let raw = points
                .iter()
                .find(|(x, _)| Some(*x) == id)
                .and_then(|(_, v)| v.get("point").cloned())
                .or_else(|| row.get("point").cloned());
            let point = raw
                .and_then(|v| v.as_array().cloned())
                .map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<f64>>())
                .filter(|a| a.len() == 2);
            let Some(s) = point else { continue };
            let arrow: Vec<egui::Pos2> = presence_arrow([s[0], s[1]]).iter().map(|p| egui::pos2(p[0] as f32 + origin.x, p[1] as f32 + origin.y)).collect();
            painter.add(egui::Shape::convex_polygon(arrow, c, egui::Stroke::NONE));
            let text = row.get("label").and_then(Value::as_str).filter(|t| !t.is_empty()).or_else(|| row.get("name").and_then(Value::as_str)).unwrap_or("").to_string();
            if text.is_empty() {
                continue;
            }
            let tw = text_w(&text);
            let [lx, ly] = label_place(s[0] + 12.0, s[1] + 24.0, tw, w, h);
            let rect = egui::Rect::from_min_size(egui::pos2((lx - 4.0) as f32 + origin.x, (ly - 13.0) as f32 + origin.y), egui::vec2((tw + 8.0) as f32, 17.0));
            painter.rect_filled(rect, 0.0, c.gamma_multiply(0.92));
            painter.text(egui::pos2(lx as f32 + origin.x, ly as f32 + origin.y), egui::Align2::LEFT_BOTTOM, text, font.clone(), egui::Color32::WHITE);
        }
    }
    if let Some(rows) = data.get("away").and_then(Value::as_array) {
        for (i, row) in rows.iter().take(6).enumerate() {
            let name = row.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("someone").to_string();
            let sp = row.get("sp").and_then(Value::as_str).unwrap_or("");
            let text = if sp.is_empty() {
                name
            } else {
                t("live.presence.elsewhere", &[("name", Fill::S(name)), ("where", Fill::S(sp.to_string()))])
            };
            let tw = text_w(&text);
            let [lx, ly] = label_place(w - tw - 16.0, 22.0 + i as f64 * 20.0, tw, w, h);
            let c = colour_of(row);
            painter.text(egui::pos2(lx as f32 + origin.x, ly as f32 + origin.y), egui::Align2::LEFT_BOTTOM, text, font.clone(), c.gamma_multiply(0.75));
        }
    }
}

/// Draws the camera glyphs of a 3D view: each mark `{colour, name, at, dir, line}` gets its lens line, the rotated
/// box+lens (white outline) and the name clamped beside it.
pub fn draw_cameras(painter: &egui::Painter, marks: &[Value], origin: egui::Pos2, w: f64, h: f64) {
    let font = egui::FontId::proportional(12.0);
    let white = egui::Color32::WHITE;
    let screen = |v: &Value| -> Vec<egui::Pos2> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| {
                        let q = p.as_array()?;
                        Some(egui::pos2(q.first()?.as_f64()? as f32 + origin.x, q.get(1)?.as_f64()? as f32 + origin.y))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    for m in marks {
        let colour = m
            .get("colour")
            .and_then(Value::as_str)
            .and_then(|c| crate::pdfview::hex_color(c, 1.0))
            .unwrap_or(egui::Color32::from_rgb(0x1f, 0x6f, 0xd1));
        let Some(g) = camera_glyph(m) else { continue };
        if let Some(line) = g.get("line").filter(|l| !l.is_null()) {
            let pts = screen(line);
            if pts.len() == 2 {
                painter.add(egui::Shape::line(pts, egui::Stroke::new(1.5, colour)));
            }
        }
        for part in ["body", "lens"] {
            let pts = screen(g.get(part).unwrap_or(&Value::Null));
            if pts.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(pts, colour, egui::Stroke::new(1.5, white)));
            }
        }
        let name = m.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        let at = m.get("at").and_then(Value::as_array);
        let Some((ax, ay)) = at.and_then(|a| Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))) else { continue };
        let dir = m.get("dir").and_then(Value::as_array).and_then(|d| Some([d.first()?.as_f64()?, d.get(1)?.as_f64()?]));
        let tw = painter.layout_no_wrap(name.clone(), font.clone(), white).size().x as f64;
        let x = camera_label_x(ax, dir, tw);
        let [lx, ly] = label_place(x, ay - 8.0, tw, w, h);
        let rect = egui::Rect::from_min_size(
            egui::pos2((lx - 4.0) as f32 + origin.x, (ly - 13.0) as f32 + origin.y),
            egui::vec2((tw + 8.0) as f32, 17.0),
        );
        painter.rect_filled(rect, 0.0, colour.gamma_multiply(0.92));
        painter.text(egui::pos2(lx as f32 + origin.x, ly as f32 + origin.y), egui::Align2::LEFT_BOTTOM, name, font.clone(), white);
    }
}
