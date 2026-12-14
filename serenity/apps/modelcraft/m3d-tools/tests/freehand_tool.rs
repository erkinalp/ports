//! The Freehand tool (0.14 MW.347): a press-and-drag stroke on the ground becomes a line or a curve through the model's
//! change API and prints the JS done line.

mod common;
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
}
