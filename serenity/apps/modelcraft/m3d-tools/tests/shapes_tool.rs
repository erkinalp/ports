//! The Shapes tool (0.14 MW.445 shapes-shelf-tool.js): click on the ground and the chosen recipe lands there, standing
//! on it, selected, as one group in one undo step.

mod common;
use cc_m3d_tools::tools::ToolArg;
use common::*;

#[test]
fn shapes_tool_click_places_the_recipe() {
    let mut g = Rig::new();
    g.cam([6.0, -6.0, 8.0], [0.0, 0.0, 0.0], 0.1);
    g.set("shapes");
    assert_eq!(g.t.name, "shapes");
    g.t.shapes_id = "box".into();
    g.t.shapes_sizes = cc_m3d::shapeshelf::default_sizes("box").unwrap();
    assert!(g.root().insts.is_empty());
    g.click([0.0, 0.0, 0.0]);
    let model = g.model();
    let root = model.root().unwrap();
    assert_eq!(root.insts.len(), 1, "the box landed as one placement");
    let iid = root.insts.keys().next().unwrap();
    let inst = root.insts.get(iid).unwrap();
    let d = model.def(&inst.def).unwrap();
    assert_eq!(d.name, "Box");
    assert!(!d.faces.is_empty());
    assert!(g.t.host.sel.iter().any(|s| s.t == "i" && s.id == iid), "the new group is selected");
    let msg = g.t.host.msgs.last().cloned().unwrap_or_default();
    assert!(msg.starts_with("Placed Box"), "{msg}");
    let _ = ToolArg::None;
}
