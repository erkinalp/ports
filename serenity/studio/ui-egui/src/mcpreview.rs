//! The small grey pictures the dialogs draw of their result (the JS canvases without the pointer turn): a recipe's
//! icon_faces over the finished triangles, fitted into a 300 × 150 box.

/// Draw the triangles as a small turnable picture: drag inside it to turn (yaw about z, pitch about x).
pub fn draw(ui: &mut egui::Ui, id: &str, tris: &[[[f64; 3]; 3]], size: egui::Vec2) {
    let (resp, painter) = ui.allocate_painter(size, egui::Sense::drag());
    let r = resp.rect;
    painter.rect_filled(r, 2.0, egui::Color32::from_rgb(0xf4, 0xf4, 0xf4));
    painter.rect_stroke(r, 2.0, egui::Stroke::new(1.0, egui::Color32::from_rgb(0x88, 0x88, 0x88)), egui::StrokeKind::Inside);
    if tris.is_empty() {
        return;
    }
    let state_id = egui::Id::unique(("mc-preview", id));
    let (mut yaw, mut pitch) = ui.data(|d| d.get_temp::<(f32, f32)>(state_id)).unwrap_or((-0.6_f32, 0.5_f32));
    if resp.dragged() {
        let d = resp.drag_delta();
        yaw += d.x * 0.01;
        pitch = (pitch + d.y * 0.01).clamp(-1.4, 1.4);
    }
    ui.data_mut(|d| d.insert_temp(state_id, (yaw, pitch)));
    let (cy, sy) = (f64::from(yaw.cos()), f64::from(yaw.sin()));
    let (cp, sp) = (f64::from(pitch.cos()), f64::from(pitch.sin()));
    let rot = |p: [f64; 3]| -> [f64; 3] {
        let x = p[0] * cy - p[1] * sy;
        let y = p[0] * sy + p[1] * cy;
        let z = p[2];
        [x, y * cp - z * sp, y * sp + z * cp]
    };
    let mut faces: Vec<(f64, [f64; 3], [[f64; 2]; 3])> = Vec::with_capacity(tris.len());
    let light: [f64; 3] = [0.4, -0.6, 1.0];
    let ll = (light[0] * light[0] + light[1] * light[1] + light[2] * light[2]).sqrt();
    for t in tris {
        let q = [rot(t[0]), rot(t[1]), rot(t[2])];
        let e1 = [q[1][0] - q[0][0], q[1][1] - q[0][1], q[1][2] - q[0][2]];
        let e2 = [q[2][0] - q[0][0], q[2][1] - q[0][1], q[2][2] - q[0][2]];
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let nn = if nl > 0.0 { [n[0] / nl, n[1] / nl, n[2] / nl] } else { [0.0, 0.0, 0.0] };
        let shade = 0.4 + 0.6 * ((nn[0] * light[0] + nn[1] * light[1] + nn[2] * light[2]) / ll).max(0.0);
        let depth = (q[0][2] + q[1][2] + q[2][2]) / 3.0;
        faces.push((depth, [shade, 0.0, 0.0], [[q[0][0], q[0][1]], [q[1][0], q[1][1]], [q[2][0], q[2][1]]]));
    }
    faces.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for (_, _, p) in &faces {
        for q in p {
            lo[0] = lo[0].min(q[0]);
            lo[1] = lo[1].min(q[1]);
            hi[0] = hi[0].max(q[0]);
            hi[1] = hi[1].max(q[1]);
        }
    }
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-9);
    let side = f64::from(r.width().min(r.height())) * 0.92;
    let sc = side / span;
    let ox = f64::from(r.min.x) + (f64::from(r.width()) - (hi[0] - lo[0]) * sc) / 2.0 - lo[0] * sc;
    let oy = f64::from(r.min.y) + (f64::from(r.height()) - (hi[1] - lo[1]) * sc) / 2.0 - lo[1] * sc;
    for (_, sh, p) in &faces {
        let g = (70.0 + 150.0 * sh[0]).round() as i32;
        let fill = egui::Color32::from_rgb((g - 20).clamp(0, 255) as u8, g.clamp(0, 255) as u8, (g + 25).clamp(0, 255) as u8);
        let stroke =
            egui::Color32::from_rgb((g as f32 * 0.45).round() as u8, (g as f32 * 0.5).round() as u8, (g as f32 * 0.6).round() as u8);
        let pts: Vec<egui::Pos2> = p.iter().map(|q| egui::Pos2::new((ox + q[0] * sc) as f32, (oy + q[1] * sc) as f32)).collect();
        painter.add(egui::Shape::convex_polygon(pts, fill, egui::Stroke::new(0.6, stroke)));
    }
}
