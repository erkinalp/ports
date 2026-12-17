//! `workspace-takeoffcraft.js`'s pure tables (MAP, TOOLBOX, MORE_OF, TOOL_CMD) and the view kinds.

use cc_takeoff::workspace_takeoff::*;

#[test]
fn the_workspace_tables_follow_the_js() {
    assert_eq!(MAP.len(), 7);
    assert_eq!(map_action("open"), "file.open-pdf");
    assert_eq!(map_action("fit"), "view.fit-page");
    assert_eq!(map_action("takeoff.select"), "takeoff.select", "an unknown id is itself");
    assert_eq!(tool_command("select"), Some("takeoff.select"));
    assert_eq!(tool_command("cutcircle"), Some("takeoff.cutout"));
    assert_eq!(tool_command("cadgeom"), Some("takeoff.cad-geom"));
    assert_eq!(tool_command("draw"), None);
    assert_eq!(TOOLBOX.len(), 8);
    assert_eq!(toolbox_group("measure").map(<[&str]>::len), Some(8));
    assert_eq!(toolbox_group("drawing"), Some(&["takeoff.cad-count", "takeoff.cad-geom"][..]));
    assert_eq!(toolbox_group("nope"), None);
    assert_eq!(MORE_OF.len(), 6);
    assert_eq!(more_of("measure"), Some(&["takeoff", "items"][..]));
    assert_eq!(more_of("drawing"), None);
    assert_eq!(TOOL_CMD.len(), 16);
    assert_eq!(view_kind(true), ("drawing", "bounding-box"));
    assert_eq!(view_kind(false), ("sheet", "file-earmark"));
}
