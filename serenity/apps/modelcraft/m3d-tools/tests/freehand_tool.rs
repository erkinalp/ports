//! The Freehand tool (0.14 MW.347): a press-and-drag stroke on the ground becomes a line or a curve through the model's
//! change API and prints the JS done line.

mod common;
use cc_m3d::freehand::Settings;
use cc_m3d::ops::Sel;
use cc_m3d_tools::tools::{Ev, ToolArg};
use common::*;

#[test]
fn freehand_stroke_draws() {
    let mut g = Rig::new();
    g.cam([5.0, -5.0, 8.0], [0.0, 0.0, 0.0], 0.1);
    g.set("freehand");
    assert_eq!(g.t.name, "freehand");
    let cam = g.t.host.cam.clone();
    let p = |x: f64| -> (f64, f64) {
        let s = cam.project([x, 0.0, 0.0]).unwrap();
        (s[0], s[1])
    };
    let (x0, y0) = p(-1.0);
    g.t.down(&Ev { x: x0, y: y0, time: Some(0.0), ..Ev::default() }).unwrap();
    for i in 1..=40 {
        let x = -1.0 + 2.0 * i as f64 / 40.0;
        let (px, py) = p(x);
        // a slight hand wobble
        let wob = ((i as f64) * 0.7).sin() * 1.2;
        g.t.mv(&Ev { x: px, y: py + wob, time: Some(i as f64), dragging: true, ..Ev::default() }).unwrap();
    }
    let (x1, y1) = p(1.0);
    g.t.up(&Ev { x: x1, y: y1, time: Some(41.0), dragged: true, ..Ev::default() }).unwrap();
    let model = g.model();
    assert!(model.root().unwrap().edges.len() > 0, "the stroke drew geometry");
    let msg = g.t.host.msgs.last().cloned().unwrap_or_default();
    assert!(msg.starts_with("Drew a"), "{msg}");
    assert!(model.root().unwrap().faces.len() <= 1);
    let _ = ToolArg::None;
    let _ = Sel::new("e", 0.0);

    // options: smoothing, snap and Pull up after drawing (the closed face is handed to Push/Pull)
    let mut g2 = Rig::new();
    g2.cam([5.0, -5.0, 8.0], [0.0, 0.0, 0.0], 0.1);
    g2.t.freehand = Settings { smoothing: 8, pull_up: true, snap: true };
    g2.set("freehand");
    let cam = g2.t.host.cam.clone();
    let pts: Vec<(f64, f64)> = (0..=60)
        .map(|i| {
            let a = (i as f64 / 60.0) * std::f64::consts::TAU;
            let s = cam.project([a.cos(), a.sin(), 0.0]).unwrap();
            (s[0], s[1])
        })
        .collect();
    let (x0, y0) = pts[0];
    g2.t.down(&Ev { x: x0, y: y0, time: Some(0.0), ..Ev::default() }).unwrap();
    for (i, (x, y)) in pts.iter().enumerate().skip(1) {
        g2.t.mv(&Ev { x: *x, y: *y, time: Some(i as f64), dragging: true, ..Ev::default() }).unwrap();
    }
    let (xe, ye) = *pts.last().unwrap();
    g2.t.up(&Ev { x: xe, y: ye, time: Some(61.0), dragged: true, ..Ev::default() }).unwrap();
    g2.t.flush().unwrap();
    assert_eq!(g2.t.name, "push", "Pull up handed the closed face to Push/Pull");
    assert!(g2.t.busy(), "Push/Pull is pulling the new face");
    let msg = g2.t.host.msgs.last().cloned().unwrap_or_default();
    assert!(msg.contains("Move to pull") || msg.contains("face"), "{msg}");
}
