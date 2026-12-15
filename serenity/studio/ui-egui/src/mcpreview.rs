//! The small grey pictures the dialogs draw of their result (the JS canvases without the pointer turn): a recipe's
//! icon_faces over the finished triangles, fitted into a 300 × 150 box.

use cc_m3d::shapeshelf::Shape;

/// Combine triangle soups with x/z offsets as `(dx, dy, dz)` per part? This simple form takes plain triangles.
pub fn shape_of(tris: &[[[f64; 3]; 3]]) -> Shape {
    let mut pts: Vec<[f64; 3]> = Vec::with_capacity(tris.len() * 3);
    let mut faces: Vec<Vec<usize>> = Vec::with_capacity(tris.len());
    for (k, t) in tris.iter().enumerate() {
        let b = k * 3;
        pts.push(t[0]);
        pts.push(t[1]);
        pts.push(t[2]);
        faces.push(vec![b, b + 1, b + 2]);
    }
    Shape { pts, faces }
}

pub fn draw(ui: &mut egui::Ui, tris: &[[[f64; 3]; 3]], size: egui::Vec2) {
    let (resp, painter) = ui.allocate_painter(size, egui::Sense::hover());
    let r = resp.rect;
    painter.rect_filled(r, 2.0, egui::Color32::from_rgb(0xf4, 0xf4, 0xf4));
    painter.rect_stroke(r, 2.0, egui::Stroke::new(1.0, egui::Color32::from_rgb(0x88, 0x88, 0x88)), egui::StrokeKind::Inside);
    if tris.is_empty() {
        return;
    }
    let s = shape_of(tris);
    let side = r.width().min(r.height()) * 0.92;
    let ox = r.min.x + (r.width() - side) / 2.0;
    let oy = r.min.y + (r.height() - side) / 2.0;
    for f in cc_m3d::shapesplace::icon_faces(&s) {
        if f.loop_.len() < 3 {
            continue;
        }
        let g = (70.0 + 150.0 * f.shade).round() as i32;
        let fill = egui::Color32::from_rgb((g - 20).clamp(0, 255) as u8, g.clamp(0, 255) as u8, (g + 25).clamp(0, 255) as u8);
        let stroke =
            egui::Color32::from_rgb((g as f32 * 0.45).round() as u8, (g as f32 * 0.5).round() as u8, (g as f32 * 0.6).round() as u8);
        let pts: Vec<egui::Pos2> = f.loop_.iter().map(|p| egui::Pos2::new(ox + p[0] as f32 * side, oy + p[1] as f32 * side)).collect();
        painter.add(egui::Shape::convex_polygon(pts, fill, egui::Stroke::new(0.6, stroke)));
    }
}
