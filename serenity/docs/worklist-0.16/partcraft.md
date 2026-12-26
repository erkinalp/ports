# PartCraft — hand-checked gap worklist (JS 0.16.0 vs Rust main `bd6d3027`)

Inputs: `gap016/out-partcraft-016.json` (measure.py function-name match), JS 0.16.0 `gap016/partcraft/app/*.js`,
Rust tree `wt/replan-016/serenity` (`apps/partcraft/part`, `lib/`, `studio/`). Read-only; nothing in the repo changed.
32 modules inspected: the 30 largest by `unmatched_lines` plus every module with ≥ 600 unmatched (all 32 are ≥ 600).
Inspected: 35,186 unmatched / 38,595 logic lines (measure.py total for PartCraft: 96,314 / 141,026 logic, 32%).

## Verdict: the port is behind, and the match also misses a lot — mostly the match

**Mostly behind.** The Rust engine is *complete at PartCraft 0.5* plus the **chosen slices** of the 0.14 forward-port
(`docs/forward-port-partcraft-0.14.md`: P1–P6, P7, P8, P9 (data/readers), P10 landed in part; **P11 drawing/documents,
P12 CAM/FEM/NURBS/import-export, P13 scripting/extensibility are "planned"**), and nothing of 0.15/0.16 beyond a
few data readers. Hard evidence:

- JS 0.16 `part.js` knows ~86 feature types (`FEATURE_LABELS` + 30 `*_LABELS` groups + 13 `SHEET_TYPE_LIST`);
  Rust `part.rs` `TYPES` has **47**. ~40 types are absent (sheet metal beyond base/flange, hardware, split/separate,
  moveface/splitface/directface/resizehole/edgeprofile/tabslot/shape/outlines/qrcode/weld/member/boxlid/cellgrid/heal/
  pipe/pointpattern/addonfeature …).
- `part.rs` header: *no workspace registers a study reader yet, so a file carrying `studies` is refused*. No CAM, no
  CraftScript, no OCCT exact kernel, no tetrahedral mesher, no Illustrate, no SolidWorks macro.
- `kernel.rs` refuses every exact-only feature with `kernel.feature.not_built`; the Rust port has only the mesh kernel.

**But name matching over/under-counts substantially** in both directions:

- **Over-counts the gap** where one big `mount*`/`install*`/`create*` wrapper holds a module's bindings (0.10 PERF.71
  split `partcraft.js` into `*-ui.js` mount functions). Rust replaces those with egui (`studio/ui-egui/src/part*.rs`),
  so the JS "logic lines" are UI, not logic. E.g. `params-panel` = one `mountParams` (1823), `feature-props-ui` =
  `mountFeatureProps` (1703), `assembly-ui` = `mountAssembly` (1124), `design-ui` = `installDesignUI` (736) — all have
  egui counterparts already. **11 of the 32 modules are UI bindings** (~11,000 of the 35,186 unmatched lines).
- **Over-counts the port** when a same-named Rust fn elsewhere is unrelated (false match). Worst: `swmacro`'s 700-line
  `library()` matched to `apps/cadcraft/engine/src/cmd/block.rs`; `ws-illustrate`'s 307-line `renderPanel` matched to
  `ui-egui/markupmyobj.rs`; `ws-script` `run/pick/display/drain` matched to site/infer/civilview; `cs-lib-linalg`
  `solve/cholSolve` matched to solver.rs; `gear-math` `outline/area` matched to meshin/sketch_text; `viewcube`
  `stepView/faceOn` matched to **ModelCraft**'s `viewcube_camera.rs`. In these ABSENT modules the measured
  `unmatched` is a *lower* bound on real remaining lines (notes in the table).
- **Shared-shell distortion:** `host.js` and `addons.js` are byte-identical copies in every app's build
  (`md5 629f098b…` / `24c45876…` across partcraft/cadcraft/modelcraft), owner "session shell". They are not PartCraft
  logic. `host` is replaced by native code (`studio/mcp/rpc.rs`, `studio/live`, `ui-egui/hub.rs`); `addons` is an
  explicit **owner decision: out of scope** (`docs/gaps.md`, "owner decisions (add-ons out of scope; …)"). Neither is
  counted in `genuine_lines`.

So the 32% is not a naming artefact: the DOM-free engine modules that were carried from 0.5 + the landed 0.14 slices
do match, and the rest genuinely does not exist yet.

## Summary numbers

| Metric | Lines |
|---|---:|
| inspected modules | 32 |
| inspected unmatched (measure.py) | 35,186 |
| inspected logic lines | 38,595 |
| **estimated genuine remaining JS logic lines** | **16,443** |
| slices at ~400 lines (per-module ceil) | **46** |
| out of scope (`addons`, owner decision) | 1,874 (upper; 5 slices if ever in scope) |
| UI bindings not counted as logic | 17,102 JS lines in 14 modules (13 UI modules 14,248 + shared-shell host 2,854) |
| UI modules whose egui counterpart is *missing or partial* (not counted; see below) | ~4,300 JS lines in 5 modules (+ `viewcube` widget) |

`genuine_lines` = ABSENT modules' `unmatched_lines` (upper bound, per instruction) + hand-corrected PARTIAL estimates,
with UI / shared-shell / out-of-scope modules at 0. It excludes the adjacent sub-600 modules listed at the end, and
excludes egui UI work for features that have no egui UI yet.

## Table

Est = estimated genuine remaining **JS logic** lines. Slices = `ceil(est/400)` (0 when est = 0).

| module | unmatched | logic | class | evidence (Rust) | feature / what is missing | est | slices |
|---|---:|---:|---|---|---|---:|---:|
| host | 2854 | 2941 | UI (shared shell) | byte-identical copy in all apps; `studio/mcp/src/rpc.rs` (`logArgs`, `groupHints`, dispatcher, `MCP_PROTOCOLS` 4 of 5), `studio/live/` (assistants, session), `ui-egui/src/hub.rs` (`Recent`, recents list), native file dialogs | browser/desktop host adapter: IndexedDB recents, FSA pickers, **MCP protocol `2026-07-28`**, browser DOM control relay (`createControlRelay` 444, `makeControl` 426, `uiControls`). Shell work, not PartCraft; shell deltas ~150–300 lines | 0 | 0 |
| ws-manufacture | 2280 | 2561 | ABSENT | no CAM in `apps/partcraft`; `part.rs` refuses `studies`; all 281 "matched" lines are name collisions (`draw`, `renderPanel`, `pickable` …) | Manufacture workspace (CAM): `part.studies.manufacture`, Operation/Setup/Tools panels, picking, simulation, playback, post | 2280 | 6 |
| addons | 1874 | 1901 | ABSENT (out of scope) | only `markup/addons.rs` `cleanAddonData`; no loader; **owner decision: add-ons out of scope** (`docs/gaps.md`); shared shell copy | JS add-on loader (`AddonLoader`, manifest check, signature, IndexedDB packages, `ownDataHost` 1475, live/jobs hosts) | 0 (upper 1874) | 0 |
| drawing-export-ui | 1874 | 1874 | UI | `ui-egui/src/partdraw.rs` (drawing mode, `exportDrawing` → `drawing::to_pdf`, sheet panel, `commitDrawing`) | `mountDrawingExport` (31 bindings); new drawing export/print UI beyond 0.5 sheet not in egui | 0 | 0 |
| params-panel | 1823 | 1825 | UI | `ui-egui/src/partpanel.rs` (Parameters/Properties, rollback, feature history), `parpanel.rs` (Parameters panel), `partfiles.rs` (config CSV import) | `mountParams`: params/configs/scripts/rollback panel; variant pack & parameter sweep dialogs still absent | 0 | 0 |
| sheet-mesh | 1728 | 1746 | ABSENT | `part.rs` `TYPES` has only `sheetbase`,`sheetflange`; `readers.rs` `is_sheet_type` only those two; **`kernel.rs` has no sheet builder** | sheet metal on the mesh kernel: `installSheetMesh` (1666) installs `sheetbase/flange/contour/miter/hem/jog/bend/corner/seam/join/rip/form/convert`, sheet state, bend tables, unfold flat | 1728 | 5 |
| feature-props-ui | 1703 | 1703 | UI | `ui-egui/src/partfeat.rs` (`featureProps` rows), `partdesign.rs` (extra rows) | `mountFeatureProps`; rows for features that do not exist yet follow those features | 0 | 0 |
| bodies-ui | 1384 | 1384 | UI | `ui-egui/src/partdesign.rs` (bodies-ui copy-bodies row), `partpanel.rs` | `installBodiesUI` (1380); body *tools* themselves are data-only (`bodies.js` 523 unmatched, adjacent) | 0 | 0 |
| drawing | 1182 | 1722 | PARTIAL | `drawing.rs` (0.5: `mesh_edges`, `project_view`, `merge_segments`, `mesh_views`, `hatch`, `clip_to_circle`, `part_holes`, `hole_table_rows`, `compose_sheet`, `to_pdf`, `win_ansi`), `kernel_section.rs` (`meshSection`), `partdraw.rs`; ~400 real matched lines | 0.16 `composeSheetIn` (792, multi-sheet, view names, breaks, codes, line colours, rev-table columns, units), `meshAddedViews`/`cutByParts`/`cutOutline`/`outsidePocket`/`detailBox`/`onViewSection`/`lookTrace` (section/detail/aux/broken-out/break views), `flatSegments`, `autoPaper`, `holeGroups`, `keptMeasures`, `addReferenceLines` | 900 | 3 |
| assembly-ui | 1124 | 1124 | UI | `ui-egui/src/partasm.rs`, `partasmui.rs` (header: asm-ui.js ported); asm-* engine modules ported (FP14.46–78) | `mountAssembly` (30 bindings) | 0 | 0 |
| hardware | 1103 | 1111 | ABSENT | no `hardware` type in `TYPES`; no hardware module; only name collisions (8 lines) | Printed hardware feature data (0.13 MW.30): `standoff`/`clip`/`hinge` kinds, facts/problems, defaults, `readHardware` (178), deps | 1103 | 3 |
| cam-paths | 1077 | 1150 | ABSENT | no CAM; `part.rs` studies refusal; matched lines are generic (`segments`, `heights`) | 2.5-axis toolpaths: `opContour` (157), `opPocket` (71), `opDrill` (63), `opFace` (53), `opAdaptive`, `opChamfer`, `generateProgram` (99), canned cycles, tabs/leads/ramps | 1077 | 3 |
| drawing-views-ui | 1013 | 1015 | UI (not in egui) | `ui-egui/src/partdraw.rs` has only 0.5 section A-A + detail B; **no sheet/view tools**; model `drawing-model.js` absent (288, adjacent) | `mountDrawingViews`: sections (straight/aligned), details, auxiliary, broken-out, breaks, flat pattern, standard views, view move/align, several sheets, first angle, upright paper | 0 | 0 |
| drawing-items-ui | 986 | 988 | UI (not in egui) | `partdraw.rs` has only notes/hole table/title block/revisions; models `drawing-items.js` (181) + `drawing-items-draw.js` (224) absent | `mountDrawingItems`: notes, leaders, tables, hatch, pictures, free lines, revision tags, weld symbols, align/space, balloons, parts list, Issue revision | 0 | 0 |
| asm-place-ui | 888 | 888 | UI (not in egui) | `partasm.rs` has Add copy / Insert; **no Place card/preview/grids**; model `asm-place.js` only partly (`asm_place.rs` `read_grids`; 194 unmatched) | `createPlacer`: Assembly › Place card, see-through preview, face/plane snapping, grids, drag-onto-face, mate rules | 0 | 0 |
| print-split | 843 | 967 | PARTIAL | `apps/modelcraft/io-m3d/src/print_split.rs` (106 lines: `grid_for_bed`, `grid_planes`; 37 real lines); `assemblySheet` is a false match to `asm_drawing.rs` | `splitForPrint` (296), connectors (`peg/key/dovetail/dowel/magnet/jigsaw/teeth`), `teethMake` (83), `sampleSection` (74), `jigsawTry` (47), `orientForBed`, `connSolids`, `splitFiles`/`splitZip`; shared ModelCraft module | 930 | 3 |
| swmacro | 786 | 1524 | ABSENT | no `.swb`/SolidWorks in `export.rs` (stl, 3mf, dxf, step only); `library()` (700) falsely matched `cadcraft/engine/cmd/block.rs` | SolidWorks VBA macro export: `partToSwb` (724), VBA `library` (700), sketches/relations/dimensions, equations, suppressed states, rollback bar, notes (true remaining ~1500; the 700-line `library` match is a false positive) | 786 | 2 |
| ws-script | 774 | 1000 | ABSENT | no CraftScript runtime in Rust; `.craft/.lua/.py` refused as `craftscript` (`ui-egui/src/lispdlg.rs`); only `.pcscript` (`pcscript.rs`) exists, a different format; 31 `cs-*.js` modules absent | Script workspace: `cs-client`/`cs-worker`/`cs-vm`, editor, console/REPL, Variables, Library, Shown list, dock, `part.studies.script` reader | 774 | 2 |
| cs-lib-linalg | 767 | 858 | ABSENT | no CS builtins; 91 "matched" lines are generic (`solve`, `register`, `cholSolve`, `typeName`) | CraftScript linear algebra builtins: dense/sparse tensor values, LU/Cholesky/QR/eig, sparse CSRMUL/solvers, PCG/AMG, `symEigen`, `envelopeCholesky`, `bicgstabSolve`, `fromTriplets` | 767 | 2 |
| ws-illustrate | 753 | 1208 | ABSENT | no illustrate modules; header: "Illustrate workspace (0.7 Track TP)"; `renderPanel` (307) falsely matched `markupmyobj.rs` | Illustrate workspace: manuals (`illustrate/manual.js`, scene3d overlay), annotate, dope sheet, pictures/video, capture, export, manual undo/redo | 753 | 2 |
| brep | 752 | 916 | ABSENT | no OCCT anywhere; mesh kernel only; exact-only features answer `kernel.feature.not_built` (`kernel.rs:1714`); `kernel.rs` has same-named helpers (`resolveDir`, `resolvePlane`) | exact (OpenCascade) kernel: `regenerateBrep`, `meshBody`, `edgeFeature`, `profileCurves`, `profileFaces`, read/export STEP, topology naming | 752 | 2 |
| tetmesh | 741 | 748 | ABSENT | no PartCraft tet mesher (`detailcraft/fem_tet10.rs` is a different app; only 7 name-collision lines) | tetrahedral meshing by isosurface stuffing: BCC lattice, size field, `buildBVH` (142), `stuffOnce` (170), `bisectRefine`, `toT10`, `finishMesh` | 741 | 2 |
| drawing-dims-ui | 739 | 741 | UI (not in egui) | `partdraw.rs` has no dimension tools; model `drawing-dims.js` (476) + `drawing-dim-auto.js` absent | `mountDrawingDims`: drawing dimensions, auto-dimension, anchors, Update/Check drawing, Replace model | 0 | 0 |
| design-ui | 737 | 737 | UI | `ui-egui/src/partdesign.rs` (design-ui.js's panels + pick slots), `partfeat.rs` | `installDesignUI` (736): plane/axis/point/draft panels, pick slots | 0 | 0 |
| form | 731 | 1128 | PARTIAL | `form.rs` header: default cage `box_form` + untrusted `read_form` only; "Subdivision, patches and editing are exact-kernel / Form-workspace work, not ported yet"; no form builder in `kernel.rs` | form cage editing/subdivision: `subdivide`, `limitPoint`, `tangentNormal`, `quadPatch`, `patches`, `edgeLoop`, `ringWalk`, `insertEdgeLoop`, `extrudeFaces`, `weld`, `crease`, `transform`, `followPlane`, symmetry | 1080 | 3 |
| viewcube | 721 | 837 | PARTIAL | `partcraft/viewcube.rs` (FP14.80: `basis`, `slerp_view`, `view_angle`, `frameQuat`, `qrot`); **no view-cube widget in PartCraft egui**; `stepView`/`faceOn` matched **ModelCraft's** `viewcube_camera.rs` | view-cube widget: `mountViewCube` (452), `mountAxisIcon` (54), `pickTarget`, `letterAt`, `keyStep`, `animateView`, `viewFromLetter`, compass/axis icon, place persistence | 800 | 2 |
| brep-bodies | 686 | 686 | ABSENT | no OCCT; exact-only; `installBodies` (686) unmatched, 0 matched | exact-kernel body tools: `installBodies` — body tracking, Combine (`BRepAlgoAPI_Fuse/Cut/Common`), Move/Copy body, Scale body, path pattern, body copies, face-name suffixes | 686 | 2 |
| sheet-ui | 686 | 686 | UI (mostly) | `ui-egui/src/partdesign.rs` has 0.5 sheet-metal tool rows (sheetbase/sheetflange, "not built yet") | `installSheetUI` (678): panels for all 13 sheet features (feature work counted in `sheet-mesh`) | 0 | 0 |
| asm-ui | 683 | 685 | UI | `ui-egui/src/partasmui.rs` (header: asm-ui.js ported: BOM, explode, asm exports, properties) | `createAsmTools` | 0 | 0 |
| gear-math | 671 | 718 | ABSENT | `gear.rs` ports only data/readers (`gear_fields`, `gear_defaults`, `read_gear`, `gear_deps`); no tooth/outline math; 47 matched lines are collisions | gear geometry: `gearDims`, `cycFlank`, `outline`, `rackOutline`, `ringOutline`, bevel/crown/worm/wheel outlines & problems, `boreLoop`, `gearReadout`, matrices | 671 | 2 |
| hardware-mesh | 615 | 615 | ABSENT | no `hardware_mesh` module; `installHardwareMesh` (556) unmatched | hardware solids: `installHardwareMesh` (556), `pocketWalls`, `castWall`, `sideBySide` (standoff/clip/hinge meshes) | 615 | 2 |
| toolbar-ui | 608 | 608 | UI | `ui-egui/src/partpanel.rs` (tool bar: Save, Export, Undo/Redo, Fit, views), `ribbon.rs` | `mountToolbar` (602), `askPinCmd` | 0 | 0 |

## Modules dominated by a single `install*` / `mount*` / `create*` function

| module | function | lines | reading |
|---|---|---:|---|
| drawing-export-ui | `mountDrawingExport` | 1874 | UI bindings moved out of `init()`; egui `partdraw.rs` |
| params-panel | `mountParams` | 1823 | UI; egui `partpanel.rs`/`parpanel.rs` |
| feature-props-ui | `mountFeatureProps` | 1703 | UI; egui `partfeat.rs` |
| sheet-mesh | `installSheetMesh` | 1666 | **real gap**: installs 13 sheet feature types, only 2 exist in Rust and neither builds |
| bodies-ui | `installBodiesUI` | 1380 | UI; egui `partdesign.rs` |
| addons | `ownDataHost` | 1475 | real gap, out of scope (owner decision) |
| assembly-ui | `mountAssembly` | 1124 | UI; egui `partasm.rs`/`partasmui.rs` |
| ws-manufacture | (no single one; `renderOpEditor` 111) | — | ABSENT CAM workspace |
| drawing | `composeSheetIn` | 792 | real gap (0.16 multi-sheet composer); `compose_sheet` covers the old core |
| drawing-views-ui | `mountDrawingViews` | 1013 | UI, no egui counterpart yet |
| drawing-items-ui | `mountDrawingItems` | 984 | UI, no egui counterpart yet |
| asm-place-ui | `createPlacer` | 888 | UI, no egui counterpart yet |
| swmacro | `partToSwb` | 724 | real gap (SolidWorks macro; `library` 700 is a false match) |
| drawing-dims-ui | `mountDrawingDims` | 739 | UI, no egui counterpart yet |
| design-ui | `installDesignUI` | 736 | UI; egui `partdesign.rs` |
| brep-bodies | `installBodies` | 686 | real gap: exact-kernel body tools |
| asm-ui | `createAsmTools` | 683 | UI; egui `partasmui.rs` |
| sheet-ui | `installSheetUI` | 678 | UI for absent sheet features |
| toolbar-ui | `mountToolbar` | 602 | UI; egui `partpanel.rs` |
| hardware-mesh | `installHardwareMesh` | 556 | real gap |
| host | `createControlRelay` 444 + `makeControl` 426 | 870 | shared shell (browser DOM control relay) |

Lesson from CadCraft's `installParametric` applies only where the installed command/feature names really exist in
Rust. Here: `design-ui` (features ported under `part.rs`/`kernel.rs` names), `params-panel`, `drawing-export-ui`,
`assembly-ui`, `asm-ui`, `toolbar-ui`, `feature-props-ui`, `bodies-ui` → already ported / egui. `sheet-mesh`,
`brep-bodies`, `hardware-mesh`, `sheet-ui` → genuinely not ported (grep for their installed feature types finds
nothing in `TYPES`/`kernel.rs`).

## Work not counted in `genuine_lines` (so the slice plan is not understated)

1. **egui UI for absent features** — 14 modules classified UI (17,102 JS lines, incl. shared-shell `host` 2,854), of
   which `drawing-views-ui` (1013), `drawing-items-ui` (986), `drawing-dims-ui` (739), `asm-place-ui` (888),
   `sheet-ui` (678) and the `viewcube` widget (~700) have no egui equivalent yet. Their JS lines are UI, so they are 0
   here, but they are real egui work.
2. **UI for ported features** — `params-panel`, `feature-props-ui`, `bodies-ui`, `assembly-ui`, `drawing-export-ui`,
   `design-ui`, `asm-ui`, `toolbar-ui`: browser panels replaced by egui, not a gap.
3. **Add-ons** (`addons`, upper 1874): out of scope by owner decision on this branch; not in `genuine_lines`.
4. **Shared shell deltas** inside `host`/`addons` (MCP protocol `2026-07-28`, session/assistants, browser DOM relay):
   cross-app shell work, not PartCraft.

## Adjacent gaps below the 600-line cut (not in the 32, but part of the same features)

| module | unmatched | note |
|---|---:|---|
| cam | 581 | CAM study model (with `cam-tools` 231): same feature as `ws-manufacture`/`cam-paths` |
| bodies | 523 | body feature data/logic; `combine/movebody/scalebody/pathpattern` are in `TYPES` but not built in `kernel.rs` |
| kernel | 494 | 0.14/0.15/0.16 feature kernels; 0.5 kernel is at parity |
| drawing-dims | 476 | drawing dimension engine (model for `drawing-dims-ui`) |
| drawing-model | 288 | 0.12 multi-sheet/view model (model for `drawing-views-ui`) |
| drawing-items-draw | 224 | drawing items geometry |
| drawing-items | 181 | notes/leaders/tables/balloons store |
| cam-tools | 231 | CAM tool library |
| asm-place | 194 | placement geometry (only `read_grids` ported) |
| drawing-views | 142 | view/change helpers |
| design-features | 118 | design feature data extras |

So the drawing stack alone is roughly `drawing` 900 + dims 476 + model 288 + items 405 + UI ~2,700 → the largest
coherent workstream after CAM.

## Suggested slice grouping (46 slices, ~400 lines each)

1. **CAM** (9–10 slices): `ws-manufacture` 6, `cam-paths` 3 (`cam` 581 + `cam-tools` 231 adjacent add ~2).
2. **Sheet metal** (5): `sheet-mesh` 5 (13 types, builder, state, tables, unfold).
3. **Hardware** (5): `hardware` 3, `hardware-mesh` 2.
4. **Drawing stack** (6 counted + ~7 UI/adjacent): `drawing` 3, `print-split` 3; then dims/model/items/UI.
5. **Exact kernel** (4): `brep` 2, `brep-bodies` 2.
6. **Scripting** (4): `ws-script` 2, `cs-lib-linalg` 2 (plus ~31 `cs-*` modules not inspected).
7. **Analysis / export / misc** (13): `tetmesh` 2, `gear-math` 2, `form` 3, `viewcube` 2, `swmacro` 2,
   `ws-illustrate` 2.

Total 9 + 5 + 5 + 6 + 4 + 4 + 13 = 46.

## Biggest uncertainties

1. **The form/drawing PARTIAL boundaries** are hand estimates: `form` real matched lines are only `read_form` (46) —
   ~300 of its "matched" lines are same-name functions in ModelCraft/DetailCraft/BimCraft, so the measured 731
   understates and I estimated 1080. `drawing`'s 1182 unmatched is ~60% `composeSheetIn`; how much of that 792-line
   function `compose_sheet` (888 Rust lines) already covers cannot be decided without a line-level diff, so 900 is a
   judgement call (range 800–1180).
2. **UI treatment.** I counted UI-mounted panels at 0 because the instruction is "browser UI replaced by egui", but
   `drawing-views-ui`, `drawing-items-ui`, `drawing-dims-ui`, `asm-place-ui`, `sheet-ui` and the `viewcube` widget
   have no egui counterpart. If egui UI work is counted at its JS size, add ~4,700 lines (~12 slices) — and the
   drawing dimension/views/items features are then genuinely large (their models are adjacent logic gaps).
3. **False-positive matches** inflate "ported" for `swmacro` (700), `ws-illustrate` (307), `ws-script` (~200),
   `cs-lib-linalg` (~90), `viewcube` (~53, ModelCraft), `gear-math` (47), etc. True remaining lines for those ABSENT
   modules are up to `logic_lines` (e.g. swmacro 1524, ws-illustrate 1208), i.e. the 46-slice total could rise by
   ~1.5–2 slices if a slice plan uses true size rather than `unmatched`.
4. **Out-of-scope scope drift:** `addons` (1,874) and the shell parts of `host` (2,854) are excluded deliberately;
   if a later release brings add-ons or the 2026-07-28 MCP protocol back in scope, that is ~5–8 more slices of
   shared-shell work, not PartCraft.
5. **`ws-manufacture` size** includes the workspace UI hooks; a slice plan that re-implements the workspace in egui
   will spend a different line budget than the JS 2,280 (the DOM-free study/CAM data is ~`cam` + `cam-paths` + `cam-tools`
   ≈ 1,900 lines).
