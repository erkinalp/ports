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

    // a starter model: a group of its parts, placed on the ground
    let mut g2 = Rig::new();
    g2.cam([6.0, -6.0, 8.0], [0.0, 0.0, 0.0], 0.1);
    g2.set("shapes");
    g2.t.set_shape_start("nameTag");
    g2.click([0.0, 0.0, 0.0]);
    let model = g2.model();
    let root = model.root().unwrap();
    assert_eq!(root.insts.len(), 1, "the starter landed as one placement");
    let iid = root.insts.keys().next().unwrap();
    let inst = root.insts.get(iid).unwrap();
    let d = model.def(&inst.def).unwrap();
    assert_eq!(d.insts.len(), 2, "the starter group holds its two parts");
    assert!(d.name.to_lowercase().contains("name tag") || d.name == "nameTag", "{}", d.name);

    // a letter: a text3d solid
    let mut g3 = Rig::new();
    g3.cam([6.0, -6.0, 8.0], [0.0, 0.0, 0.0], 0.1);
    g3.set("shapes");
    g3.t.set_shape_letter("A", 0.3, 0.05);
    g3.click([0.0, 0.0, 0.0]);
    let model = g3.model();
    let root = model.root().unwrap();
    assert_eq!(root.insts.len(), 1, "the letter landed as one placement");
    let iid = root.insts.keys().next().unwrap();
    let inst = root.insts.get(iid).unwrap();
    let d = model.def(&inst.def).unwrap();
    assert!(d.name.starts_with("A"));
    assert!(!d.faces.is_empty());

    // a kept shape ("my shapes"): the tool pastes the clip at the click
    let mut g4 = Rig::new();
    g4.cam([6.0, -6.0, 8.0], [0.0, 0.0, 0.0], 0.1);
    g4.set("shapes");
    g4.click([0.0, 0.0, 0.0]);
    let first = g4.model().root().unwrap().insts.keys().next().unwrap();
    let clip = g4.m().copy_clip(&[], &[cc_m3d::ops::Sel::new("i", first)]).unwrap().unwrap();
    g4.t.set_shapes_mine(clip, "Box kept");
    g4.click([2.0, 0.0, 0.0]);
    assert_eq!(g4.model().root().unwrap().insts.len(), 2, "the kept shape pasted as a second placement");
    let msg = g4.t.host.msgs.last().cloned().unwrap_or_default();
    assert!(msg.starts_with("Placed Box kept"), "{msg}");
}
