# Forward-porting ModelCraft to 0.14.0

Status: **in progress.** The branch is `feat/fp-modelcraft-0.14` (from `63ccb5c`); each slice has its own commit,
task id `FP14.modelcraft.<n>`, ported tests and a `docs/gaps.md` entry. The Rust app was complete at 0.5 (gaps item 5);
this plan brings it forward to `modelcraft-v0.14.0` (`github.com/getcadcraft/modelcraft`, tag `modelcraft-v0.14.0`),
the reference read as source under `/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/modelcraft`.

## The measured delta (0.5 → 0.14.0)

`docs/other-apps-vs-js.md` measures ModelCraft at 41,598 lines in 0.5 (`cc-m3d`, `cc-m3d-tools`, `cc-m3d-files`,
`cc-io-m3d`). JavaScript 0.14.0 adds 661 code files (8.9 MB) and 61 English help topics over 0.5: NURBS, meshes, nodes
and flow, compute, factory/plc/twin, USD, ACIS/IFC/3DM link/EXR/raster, render engines and path tracing, 3D-print
preparation (print stage/split/check, cut lists, wood joints, picture frames, vases, moulds, grid bins), live view and
classroom/follow/presence, AR/VR, animation, the BimCraft/CivilCraft hand-offs, and the shared post-0.5 modules
(my-objects, split-view, unit preferences/settings/table, undo hook/report, shell mount, workspace, viewports, USD).

The 0.12.1 additions include `3d-view-will-not-start, animate, animation, ar-on-site, beginner, bim-element, curves,
divide, import-3dm-files, live-3dm-link, live-view, loop-cut, massing-to-bimcraft, mesh-edit, meshes, modifiers, nodes,
nurbs-surfaces, print-split, print-stage, print-tools, render-engine-addons, render-engines, render-open-in,
render-other-program, render-unreal, resin-printing, scale-factors, sculpt, shading, site-from-civilcraft, usd, uv,
vr-review, your-machine`. The 0.14.0 additions are `building-class, contours-from-objects, cut-list, freehand,
grid-bin-and-baseplate, import-heavy-files, match-photo, model-report, mold-from-a-solid, my-objects, paint-colors,
picture-frame, picture-to-print, set-face-angle, shapes, swept-solid, variables, vase-and-pot, weld-edges, wood-joints,
wrap`.

## Slice plan and status

Order is by how much stands on its own in the engine; each slice reads the 0.14.0 JS module, ports its tests first,
lands the model/algorithms in `apps/modelcraft/*`, the command as a `model.edit` / `model.report` action and a
`UI_COMMANDS` entry where it is user-visible, then adds the lang keys (en, es-MX) and its row here and in
`docs/gaps.md`.

| # | Slice | Reference modules | State |
|---|---|---|---|
| 1 | **Building class and model report**: a building class and status on placements, cleaned on load and saved with them; IFC4 classed elements with Status property sets and measured BaseQuantities; a folder of classed groups exports its groups; model report by tag/material/component (area, volume, copies, open shapes, refs, CSV) and `model.report` | `building-class.js`, `building-class-ui.js` (data), `model-report.js`, `model-report-panel.js` (figures), `io.js` exportIFCReport, `model.js` | **landed** (FP14.modelcraft.1): `cc_m3d::bclass`, `cc_m3d::report`, Inst `ifcClass`/`ifcStatus`, `cc_io_m3d::ifc::export_ifc_report`, `model.edit=class:<sel>|<cls>|<status>`, `model.edit=report:<by>`, `model.report`, mrep/bc lang keys; tests ported from `test-modelcraft-report.mjs` and `test-modelcraft-bclass.mjs` |
| 2 | **Variables**: named lengths in typed values (`variables.js` + `lencalc.js` names), the model's `variables` key, `=name` in the value box, CSV/import rows | `variables.js`, `variables-ui.js`, `lencalc.js` | **landed** (FP14.modelcraft.12): `cc_m3d::lencalc` (tokenizer, parser, functions, refusal codes, Unicode nameKey), `cc_m3d::variables` (names, evalAll with order/loops, lookup, closest, usedIn, add/set/rename/remove/importRows, CSV), Model `variables` key saved/cleaned/loaded/reset; cc_m3d_tools units parseLength/parseValue arithmetic + names (+ km/um/yd/mi/mil units), value box and ModelCraft length fields read the model's names; `mcvars.rs` panel (`model.edit=variables` + vars-* actions: add/rename/set/delete, results, Last used column, Copy as CSV, Paste from CSV); tests from `test-variables.mjs`. FP14.modelcraft.15 adds name completion in the value box (Tab and clickable list over the view; skipped after a unit) and the Last used column. Open: per-field name completion outside the value box, and the computed-result preview beside the value box before Enter |
| 3 | **Wrap / convex hull**: `convex-hull.js`, `wrap-dialog.js` (hull and box tris, max points, stats) | `convex-hull.js`, `wrap-dialog.js` | **landed** (FP14.modelcraft.3 + .8): `cc_m3d::hull` (hull/box, weld, coplanar merge, stats, refusals) and `cc_m3d::wrap` (`collect_points`, `placement_tris`, `place_wrapped`: new solid group from the triangles, coplanar merge, closed/volume check, soften, keep/replace originals with dead-edge cleanup); UI dialog `mcwrap.rs` (`model.edit=wrap`, `wrap-apply:{shape,margin,keep}`, `wrap-cancel`) with preview line and tests |
| 4 | **Weld edges and soften**: `soften-weld.js` (weldEdges/explodeCurves, soften plan) | `soften-weld.js` | **landed** (FP14.modelcraft.5, .6, .10): `cc_m3d::weld` (weld/explode) and `cc_m3d::soften` (`soften_targets`, `soften_prep`, `soften_plan`, `shadow_defs`, `write_soften`) with the JS checks ported; `model.edit=weld-edges`/`explode-curve`, and `mcsoften.rs` the Soften edges panel (`model.edit=soften-edges`, `softp-apply:{deg,smooth,coplanar}`, `softp-cancel`, count/notes, Apply one undo step, Entity info Slider… link); the panel clears and restores the selection; the view now draws the preview copies (`model3d::scene_of_with` overrides from `shadow_defs`, rebuilt on model/setting changes; FP14.modelcraft.13). Open: mesh-object branches do not apply (the kernel has no mesh object) |
| 5 | **Freehand**: stroke fitting (line, circle, smoothed curve), smoothing tolerance, settings | `freehand.js`, `freehand-tool.js` | **landed** (FP14.modelcraft.4 + .11): `cc_m3d::freehand` (fitCircle/curvePolyline/strokeError/interiorPoint/planeBasis/cleanSettings + fitStroke) and the `FreehandTool` in `cc_m3d_tools` (press/drag on ground, axes or a face; plane from the first point; fit to line/circle/closed/open curve; place through `add_edge`/`add_polygon`+`tag_curve`/`add_spline`; select the closed face; JS messages and catalog strings); palette row added. FP14.modelcraft.14 adds the Freehand options panel (Smoothing / Pull up after drawing / Snap editing `Tools::freehand`, shown while the tool is on) and Pull up after drawing hands the closed face to Push/Pull (its preview starts on the new face). Open: the options are kept for the session only (the JS localStorage key `modelcraft.freehand` is not persisted in settings yet) |
| 6 | **Set face angle**: hinge search, plan and set | `face-angle.js`, `face-angle-tool.js` | open |
| 7 | **3D print preparation**: cut list (parts, groups, cut report, CSV), wood joints, picture frames, vases, moulds, grid bins; print-split/stage | `cut-list.js`, `lumber-sizes.js`, `wood-joint.js`, `picture-frame-solid.js`, `vase-solid.js`, `mold-solid.js`, `grid-bin-solid.js`, `swept-solid.js` | **landed in part** (FP14.modelcraft.17): `cc_m3d::cutlist` (`lumber_table`/`lumber_for`, `read_parts` parts with folders/inside/hidden/material, `group_parts`, `cut_report` boards/sheets/sticks/over/buy/materials/totals, `cut_csv`, text helpers) with the JS `cut-list-test.mjs` ported; FP14.modelcraft.18 adds `mccutlist.rs` the Cut list panel (`model.edit=cut-list` + cutl-* actions: scope all/selection, settings form, boards/sheets/buy/totals tables and notes, row click selects parts, Copy TSV, Save CSV, Place in the model as 3D text; settings kept for the session only). Open: settings persistence (`addons.cutlist`), wood joints, frames, vases/moulds, grid bins, swept solid, print-split/stage. **Set face angle (0.14 MW.505)**: FP14.modelcraft.19 lands `cc_m3d::faceangle` (parse angle/pitch, angleFromLevel, hingeOffer, faceAnglePlan/setFaceAngle with corner planes, flatness, vanish/inside-out/edge-lost/self/solid-crossing refusals; JS face-angle-test.mjs ported). FP14.modelcraft.20 adds the `FaceAngleTool` in `cc_m3d_tools` (pick face/hinge, pointer turn preview, typed angle/pitch/change via a new raw-value hook, one undo step, refusals to message/tip, palette row; JS messages/catalog strings, tool test). FP14.modelcraft.21 adds toolbar entries: Set face angle and Freehand in the Modify group. **Shapes shelf (0.14 MW.445)**: FP14.modelcraft.22 lands `cc_m3d::shapeshelf` (42 recipes, sizes/limits/clamp, makeShape, solidCheck + lane-1 test); FP14.modelcraft.23 adds `cc_m3d::shapesplace` (`shape_mesh`, `place_matrix`, `icon_faces`, `typed_sizes` with lane-2 test); FP14.modelcraft.24 adds `cc_m3d::shapesextra` (letters A–Z/0–9, five starter models with parts/solid, hull2, My shapes storage with clean names/clip checks/60 limit and lane-3 test); shelf panel/tool and text3d letter solids open. **Grid bin/baseplate (0.13 MW.102)**: FP14.modelcraft.25 lands `cc_m3d::gridbin` layout half; FP14.modelcraft.26 adds split_cells/margin_of and the pure cutter skins; FP14.modelcraft.27 adds `bin_solid`/`baseplate_solids` with a `BoolOps` join/cut trait and `io_m3d::gridbin_bool::ManifoldBool` (manifold wrapper), stats/refusal codes, and the CSG half of the JS test; FP14.modelcraft.31 adds `mcgridbin.rs` the Grid bin and baseplate dialog (`model.edit=gridbin` + gridbin-cancel/make: kinds bin/open/plate, fields and Fit page, size line and pieces line, errors, Make places each solid in one undo step with the manifold wrapper). Open: the turnable preview/plan canvases, saved settings (localStorage) and the per-piece bed option. **Picture frame (0.14 MW.463)**: FP14.modelcraft.28 lands `cc_m3d::pictureframe` base (`profile_unit` nine profiles, `section_of` with rabbet/edges/overhang flattening, `geom`/`ring_at` outlines, `frame_solid` skin and stats, `paper_size`, `simple_polygon`; base part of the JS test ported); FP14.modelcraft.29 adds tabs and the keyhole hanging slot through `frame_solid_ops` + `BoolOps` (FrameSpots, prism/cylinder cutters, tab_spots, `ManifoldBool` test); FP14.modelcraft.30 adds `split_frame` (four mitred pieces with pegs/sockets, cut/join through `BoolOps`, gap 15, split test); FP14.modelcraft.32 adds `mcpframe.rs` the Picture frame dialog (`model.edit=picture-frame`/`pframe` plus cancel/make: picture/paper, outline, moulding, rabbet, overhang, tabs/hang/split, size and warning lines, Make placing one frame or four pieces in one undo step); open: preview canvas and localStorage settings. **Vase and pot (0.13 MW.101)**: FP14.modelcraft.33 lands `cc_m3d::vase` body profile (monotone controls, drawn profiles, held wall+1), sections (round/polygon/star/wave/outline), offset_ring and max_rows with the body/section part of the JS test; FP14.modelcraft.34 adds drain-hole planning (`normalize_holes`, `plan_holes` with middle/ring/start/circle placement, left-out reasons edge/middle/neighbour and the 25-hole limit + test); FP14.modelcraft.35 adds `vase_solid` (outer/inner rings, foot, patterns/twist, measured thinnest wall, overhang, holes planned and cut through BoolOps, stats/rings; base mesh part of the JS test ported; hole cut CSG assertions open); saucer and lid open |
| 8 | **Shared 0.12.1/0.14 features**: my-objects, split-view, unit preferences/settings/table, undo hook/report, shell mount, workspace, viewports | `my-objects-*.js`, `split-view*.js`, `unit-*.js`, `undo-report.js`, shell | open |
| 9 | **NURBS and meshes**: `app/nurbs/`, `app/nurbs-ui/`, `app/mesh/`, mesh edit, sculpt, loop cut, modifiers, UV, shading, curves, divide | `app/nurbs/`, `app/mesh/`, `modifiers.js`, `shading.js`, `uv.js`, `mesh-edit.js`, `loop-cut.js`, `sculpt.js` | open |
| 10 | **USD, ACIS, IFC, 3DM link, EXR, raster**: readers/writers and link commands | `app/usd/`, `app/acis/` (ui.js), `app/ifc/`, `3dm-link/`, `app/exr/`, `app/raster/` | open |
| 11 | **Render engines and path tracing**: rt, shading, render open in another program, render engine add-ons | `app/rt/`, `app/shading/`, `render-*.js` | open |
| 12 | **Nodes, flow, compute, factory, plc, twin**: visual nodes and computation | `app/nodes/`, `app/flow/`, `app/compute/`, `app/factory/`, `app/plc/`, `app/twin/` | open |
| 13 | **Live, XR, animation**: live-classroom/follow/presence, live-3DM link, AR on site, VR review, animation/retarget | `app/live/`, `app/xr/`, `app/anim/` | open |
| 14 | **Hand-offs and 0.14 shapes**: bim-element, massing-to-bimcraft, site-from-civilcraft, contours-from-objects, match-photo, paint-colors, set-face-angle, shapes, swept-solid, import-heavy-files | `bim-element.js`, `massing-to-bimcraft.js`, `site-from-civilcraft.js`, `contours.js`, `photo-match.js`, `shapes-shelf*.js`, `swept-solid.js` | open |
| 15 | **Help topics and release catalogs**: ModelCraft 0.14.0's 110 English help topics compiled into `help_files.rs` (61 new, 49 updated), and the 0.14.0 en + es-MX catalogs merged into `assets/lang/modelcraft` (6,979 en and 5,814 es-MX keys added; 0.5 keys keep their text) | `app/help/*.md`, `app/lang/{en,es-MX}.json` | **landed** (FP14.modelcraft.2) |

## Rules for every slice

The rules of `docs/forward-port-0.12.1.md` hold: the reference module is read as source; behaviour is pinned by ported
tests before the Rust lands; a command has `params` documentation, an `enabled` reason and a test; one commit per task
id (`FP14.modelcraft.<n>`) as `CadCraft <ddgconsultant@getcadcraft.com>` with no trailers; the branch keeps compiling.

## Slice 1 — building class and model report (landed, FP14.modelcraft.1)

- `cc_m3d::bclass`: the 13 building classes, 3 statuses, their IFC4 entity and common property set, `clean_class` /
  `clean_status`, `set_building_class` (None leaves a field, null clears, an unknown word clears), `counts_by_class`,
  `quantities_of` (area and volume always; length/thickness/height only when the placement is an upright, square block
  that fills its box at 90 % or more).
- `cc_m3d::report`: `figures_of`, `build_report` by tag/material/component (area each face once with non-uniform
  scales, volume only for closed shapes, hidden placements and tags skipped or counted, selection scope, inherited tag,
  refs, component copies and one-copy figures, 2,000,000-visit cap), `report_csv` (CRLF or tab, formula quoting).
- `Inst::ifc_class` / `ifc_status` save with the model (omitted when empty), are cleaned on load, compare in undo
  snapshots, and copy with placements.
- `cc_io_m3d::ifc::export_ifc_report`: classed elements (`IFCWALL` …), `Status` in the class's property set, measured
  `BaseQuantities`, door/window tail height and width, folder flattening, report counts; `export_ifc` still returns the
  text and unclassed models write byte-identically to before.
- Commands: `model.edit=class:<sel>|<cls>|<status>` (`-` leaves, empty clears), `model.edit=report:<by>[|count]` and
  `model.report {name}` print the report as CSV in the status message. The Model report panel, Entity info's class and
  status pickers and the IFC export dialog's report line are open; the data and commands are in.
- Lang: all `bc.*` and `mrep.*` keys in `assets/lang/modelcraft/en.json` and `es-MX.json` (Spanish written here; the JS
  es-MX catalog carries neither group).
- Tests: `apps/modelcraft/m3d/tests/report_bclass.rs` (2 tests ported from `test-modelcraft-report.mjs` and
  `test-modelcraft-bclass.mjs`) and `apps/modelcraft/io-m3d/tests/ifc_bclass.rs` (2 tests: classed elements/status/
  quantities, folder export). Existing `ifc_export` format test unchanged and passing.
