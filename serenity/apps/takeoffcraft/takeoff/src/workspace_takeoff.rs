//! `workspace-takeoffcraft.js`'s pure tables: the shell workspace adapter's well-known action map, the ORS4 toolbox
//! groups, which registry groups feed a toolbox group's More list, and the app's tool name → command. The engine, the
//! registry and the widgets are the UI's.

/// `MAP`: the well-known actions (titlebar, File menu, options bar) → TakeoffCraft's registry commands.
pub const MAP: [(&str, &str); 7] = [
    ("open", "file.open-pdf"),
    ("save", "file.save"),
    ("undo", "edit.undo"),
    ("redo", "edit.redo"),
    ("select", "takeoff.select"),
    ("clear", "edit.select-none"),
    ("fit", "view.fit-page"),
];

/// `TOOLBOX` (ORS4 menu): File, Edit and View first, then the tools: measure, shape, scale, drawing, notes.
pub const TOOLBOX: [(&str, &[&str]); 8] = [
    ("file", &["file.new", "file.open-pdf", "file.open-project", "file.save"]),
    ("edit", &["edit.undo", "edit.redo", "edit.cut", "edit.copy", "edit.paste", "edit.delete"]),
    ("view", &["view.fit-page", "view.fit-width", "view.3d", "view.compare"]),
    (
        "measure",
        &[
            "takeoff.select",
            "takeoff.linear",
            "takeoff.area",
            "takeoff.count",
            "takeoff.circle",
            "takeoff.room",
            "takeoff.path",
            "takeoff.autocount",
        ],
    ),
    ("shape", &["takeoff.arc", "takeoff.deduct", "takeoff.cutout"]),
    ("scale", &["scale.calibrate", "scale.check"]),
    ("drawing", &["takeoff.cad-count", "takeoff.cad-geom"]),
    ("notes", &["markup.note", "markup.cloud", "markup.highlight"]),
];

/// `MORE_OF` (FX.750): the registry groups whose unlisted commands become a toolbox group's More list.
pub const MORE_OF: [(&str, &[&str]); 6] = [
    ("file", &["file", "export"]),
    ("edit", &["edit"]),
    ("view", &["view"]),
    ("measure", &["takeoff", "items"]),
    ("scale", &["scale"]),
    ("notes", &["markup"]),
];

/// `TOOL_CMD`: the app's tool name (`app.tool`) → its command.
pub const TOOL_CMD: [(&str, &str); 16] = [
    ("select", "takeoff.select"),
    ("linear", "takeoff.linear"),
    ("area", "takeoff.area"),
    ("circle", "takeoff.circle"),
    ("room", "takeoff.room"),
    ("path", "takeoff.path"),
    ("cutout", "takeoff.cutout"),
    ("cutcircle", "takeoff.cutout"),
    ("count", "takeoff.count"),
    ("autocount", "takeoff.autocount"),
    ("calibrate", "scale.calibrate"),
    ("check", "scale.check"),
    ("cadgeom", "takeoff.cad-geom"),
    ("note", "markup.note"),
    ("cloud", "markup.cloud"),
    ("highlight", "markup.highlight"),
];

/// `cid(id)`: a well-known action's command, anything else itself.
pub fn map_action(id: &str) -> &str {
    MAP.iter().find(|(k, _)| *k == id).map(|(_, v)| *v).unwrap_or(id)
}

/// `TOOL_CMD[tool]`: the command for an app tool name.
pub fn tool_command(tool: &str) -> Option<&'static str> {
    TOOL_CMD.iter().find(|(k, _)| *k == tool).map(|(_, v)| *v)
}

/// A toolbox group's commands (`TOOLBOX`'s second entry).
pub fn toolbox_group(group: &str) -> Option<&'static [&'static str]> {
    TOOLBOX.iter().find(|(k, _)| *k == group).map(|(_, v)| *v)
}

/// The registry groups a toolbox group's More list draws from (`MORE_OF`).
pub fn more_of(group: &str) -> Option<&'static [&'static str]> {
    MORE_OF.iter().find(|(k, _)| *k == group).map(|(_, v)| *v)
}

/// The view list entry for an open sheet (`listViews()`): a drawing's sheet is a `drawing` with its own icon, a PDF
/// sheet a `sheet`.
pub fn view_kind(cad: bool) -> (&'static str, &'static str) {
    if cad { ("drawing", "bounding-box") } else { ("sheet", "file-earmark") }
}

/// `listViews()` of `workspace-takeoffcraft.js`: an open sheet as the workspace's view list entry — `id` its sheet key,
/// `kind` a drawing for a CAD sheet or a sheet for a PDF page, `name` its title and the toolbox icon.
pub fn view_entry(key: &str, title: &str, cad: bool) -> serde_json::Value {
    let (kind, icon) = view_kind(cad);
    serde_json::json!({ "id": key, "kind": kind, "name": title, "icon": icon })
}
