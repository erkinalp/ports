//! The Set face angle tool (0.14 MW.505 face-angle-tool.js): a selected face is picked, the value box sets an angle or
//! a change at once (one undo step) and the refusal words reach the message line.

mod common;
use cc_m3d::def::face_normal;
use cc_m3d::faceangle::angle_from_level;
use cc_m3d::ops::{Sel, add_polygon, push_pull};
use cc_m3d_tools::tools::{Ev, ToolArg};
use common::*;

#[test]
fn face_angle_tool_typed_angles_and_refusal() {
    let mut g = Rig::new();
    g.cam([6.0, -6.0, 6.0], [1.0, 1.0, 1.0], 0.1);
    let side = g
        .m()
        .change("box", |m| {
            let d = m.root_mut().unwrap();
            add_polygon(d, &[[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 2.0, 0.0], [0.0, 2.0, 0.0]], Some([0.0, 0.0, 1.0]))?;
            let top0 = d.faces.keys().next().unwrap();
            push_pull(d, top0, 2.0);
            let side = d.faces.iter().find(|(_, f)| face_normal(d, f)[1] < -0.99).map(|(id, _)| id).unwrap();
            Ok(side)
        })
        .unwrap();
    g.t.host.sel = vec![Sel::new("f", side)];
    g.set("faceangle");
    assert_eq!(g.t.name, "faceangle");
    assert!(g.t.busy(), "a selected face is picked when the tool starts");
    let st = g.t.tool_state();
    assert!(st.get("fid").and_then(|v| v.as_f64()).is_some());

    // 60 from level, typed: raw value, one undo step
    assert!(g.t.value("60").unwrap());
    let a = angle_from_level(g.root(), side);
    assert!(close(a, 60.0, 1e-6), "{a}");
    let msg = g.t.host.tip.clone();
    assert!(msg.contains("60°"), "{msg}");
    let label = g.t.host.model.undo().unwrap().unwrap_or_default();
    assert!(label.contains("face angle") || label.contains("Face angle"), "{label}");
    let _ = g.t.host.model.redo().unwrap();
    assert!(close(angle_from_level(g.root(), side), 60.0, 1e-6));

    // pick the face again (a fresh start with it selected) and type a change: +5 = 65
    g.t.host.sel = vec![Sel::new("f", side)];
    g.set("faceangle");
    assert!(g.t.busy(), "the face was picked again");
    assert!(g.t.value("+5").unwrap());
    let a = angle_from_level(g.root(), side);
    assert!(close(a, 65.0, 1e-6), "{a}");

    // out of range: pick the face again, then refused; nothing changes
    g.t.host.sel = vec![Sel::new("f", side)];
    g.set("faceangle");
    let before = g.m().to_json_string(false);
    assert!(g.t.value("120").unwrap());
    let msg = g.t.host.msgs.last().cloned().unwrap_or_default();
    assert!(msg.contains("0° to 90°") || msg.contains("90"), "{msg}");
    assert_eq!(g.m().to_json_string(false), before, "nothing changes when refused");
    let _ = (Ev::default(), ToolArg::None);
}
