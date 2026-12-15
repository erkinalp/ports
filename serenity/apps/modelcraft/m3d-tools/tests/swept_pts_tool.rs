//! The swept solid dialog's two-point tool (0.14 MW.122 swept-solid-dialog.js SweptPointsTool): two snapped clicks,
//! then back to Select with the points kept for the dialog.

mod common;
use cc_m3d_tools::tools::ToolArg;
use common::*;

#[test]
fn swept_points_tool_picks_two() {
    let mut g = Rig::new();
    g.cam([6.0, -6.0, 8.0], [0.0, 0.0, 0.0], 0.1);
    g.t.swept_pick_axis = true;
    let _ = g.t.set("sweptpts", ToolArg::None);
    g.click([0.0, 0.0, 0.0]);
    assert_eq!(g.t.swept_pick_pts.len(), 1);
    assert!(!g.t.swept_pick_done);
    g.click([2.0, 0.0, 0.0]);
    assert_eq!(g.t.swept_pick_pts.len(), 2, "two points kept");
    assert!(g.t.swept_pick_done, "the pick is done");
    assert_eq!(g.t.name, "select", "it hands back to Select");
    assert!((g.t.swept_pick_pts[1][0] - 2.0).abs() < 1e-6);
}
