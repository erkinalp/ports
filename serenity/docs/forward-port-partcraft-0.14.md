# Forward-porting PartCraft to 0.14.0

Status: started 2026-12-14; P1–P6, the 0.14.0 catalog overlay (P7.0) and a first wiring slice (P7.1: `part.units` and
`part.rules` commands, Part panel units combo and Check rules button) landed: 60 cc-part unit tests, plus the PartCraft
UI modules `partview.rs` / `partpanel.rs` (studio) and one 5-line arm in `apps/cadcraft/gcons/src/swsketch.rs` for the
expr AST's new logic nodes (see `docs/gaps.md`). The Rust app is complete at 0.5 (`docs/gaps.md` item 8: `cc-part`, 51 files,
29,935 lines including the rebuild kernel on `cc-manifold`); this plan brings it to the JavaScript
PartCraft 0.14.0 (tag `partcraft-v0.14.0` in `getcadcraft/partcraft`). The measured delta is in
[`other-apps-vs-js.md`](other-apps-vs-js.md): 157 → 1,126 code files (0.5 → 0.14.0), 14.0 MB of new code,
68 → 189 English help topics.

Reference checkout: `/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/partcraft`
(0.14.0 working tree; `partcraft-v0.12.1` and `v0.5.0` tags present for diffs; `app/addons` and
`app/help/*/` are excluded from the sparse checkout, `tests/tools` is fetched on demand with
`git show partcraft-v0.14.0:<path>`). The JS tests for this app are `tests/bin/test-partcraft*.mjs`
and `tests/tools/partcraft-test/*` (the DOM-free ones are the oracles ported here).

The 0.5 → 0.14.0 delta is far larger than CadCraft's whole 0.5 → 0.14 work, so, as in
[`forward-port-0.14.0.md`](forward-port-0.14.0.md), this is a forward-port of chosen slices: each
slice takes the DOM-free model module(s) and their pure functions, function for function, with
ported tests; commands and UI rows follow where the slice's data is reachable. What each slice
leaves open is in `docs/gaps.md` ("PartCraft against 0.14.0").

## Slices

| # | Slice | JS modules | State |
|---|---|---|---|
| P0 | The plan | — | **landed** (FP14.partcraft.0) |
| P1 | **Units**: the one table of units every app uses — kinds, exact fractions, marks, `parse` / `parseTo` / `convert` / `format`, `$INSUNITS`, and the prefs (on/star/choices/default) | `unit-table.js`, `unit-prefs.js` | **landed** (FP14.partcraft.1) |
| P2 | **Configuration rules**: `part.rules` reading and writing, `ruleProblem`, `usableRules`, `checkRules` (one pass, conflicts, sets, off), `settle`, `followRules`, `ruleStates`, `rangeExpr` / `oneOfExpr`; the part file's `rules` key; `expr.js`'s `and` / `or` / `not` | `config-rules.js`, `expr.js`, `part.js` | **landed in part** (FP14.partcraft.2): the model, the part file's `rules` key, all 74 `rules.*` catalog strings; open: `params.shared` in rule checks (0.14 MW.227), the panel, the variant pack, the command line, scripts |
| P3 | **Part units**: the unit a part shows and takes sizes in, `sizeUnits`, the size box read/show/label, fractional inches, last unit remembered | `typed-size.js`, `display-units.js`, `drawing-units.js`, `part-units.js` | **landed in part** (FP14.partcraft.3): `typed_size.rs` (the size reader and `isFormula`), `display_units.rs` (the formatters and `fmtShop` / `onStep`), `drawing_units.rs` (units objects, figure, tolerances) and `part_units.rs` (show / read / label, choices, the last unit); `part.sizeUnits` in the file; open: `localizeLengths` / `localizeQuantities`, the Settings storage and UI, the commands |
| P4 | **Extrude along a line and the start offset**: `leanOf` (the 1° minimum lean), `shearMatrix`, `leanedPoint`; `startFrame` for offset / face start | `extrude-dir.js`, `start-offset.js` | **landed** (FP14.partcraft.4) |
| P5 | **My objects**: the folder tree (`cleanPath`, `folderPaths`, `buildTree`, `planMoveObject` / `planMoveFolder` / `planDropFolder` / `planRemoveFolder`, `search`, `stillEmpty`) and PartCraft's `bodyMesh` (box / mesh, 200 000 triangles) | `myobjects/folders.js`, `my-objects-pc.js` | **landed in part** (FP14.partcraft.5): `cc_part::my_objects` — the folder tree (cleanPath, cleanName, paths, buildTree, objectsIn, the plans with their changes / empties / map, search, stillEmpty) and `body_mesh`; open: `meshimport.js` repair / encode / planarRegions, the panel and its keep-store |
| P6 | **Undo report and marking menu** (pure parts): the step reporter (depth, step ids, `stepDone` / `undone` / `redone`, `undo.probe` / `undo.run` answers) and `sectorOf`, `resolveRing`, `judgePress` | `undo-report.js`, `undo-hook.js`, `marking-menu.js` | **landed** (FP14.partcraft.6) |
| P7.0 | **The 0.14.0 catalog overlay**: the 14 386 keys 0.14 adds to 0.5 (`app/lang/en.json` at `partcraft-v0.14.0`; 12 609 of them with an es-MX draft in its `es-MX.json`) in `lang/0.14.0/`, laid over the 0.5 catalog at run time (`cc_part::i18n::PART_0140`) | `app/lang/*.json` | **landed** (FP14.partcraft.8) |
| P7.1 | **Wiring the landed models into the app**: `part.units` and `part.rules` commands in PartCraft's command table and dispatch, the Part panel's Part units combo and Check rules button | `partview.rs`, `partpanel.rs` (PartCraft's UI modules) | **landed in part** (FP14.partcraft.9): units and rules only; open: size-reader boxes, extrude direction / start offset, undo report / marking menu, My objects |
| P7.2 | **The extrude feature in the file reader**: `start` / `startOffset` / `startFace` (`readStart`), `dir` / `depthSq` (Along a line), `twist`; `usesDesign` sees a start | `design-features.js` (extrude, `readStart`, `usesDesign`), `readers.rs` | **landed** (FP14.partcraft.10) |
| P7.3 | **The kernel side of the extrude extras**: `startFrame` in extrude and revolve (offset / face start; the `model.start.axis_plane` revolve axis rule), the lean of a direction along a line (shear, depth × cos, `depthSq`, the 1° rule, no side candidates for a leaning side), twist refusals | `kernel.js` (extrude, revolve), `extrude-dir.js`, `start-offset.js` | **landed in part** (FP14.partcraft.11): start and direction built; twist refused with `model.twist.oracle` (twist-mesh.js not ported); open: `twistSolid`, taper / up-to / thin wall on the extrude |
| P7.4 | **The size reader in the PartCraft boxes**: feature numeric fields and the sketch dimension box show lengths in the part's unit and read typed sizes / sums / fractions via `typed-size.js` / `part-units.js` (`is_formula`, `read`, `show`) | `partcraft.js` (`numInput`), `params-panel.js` (`typed`, `dimTyped`) | **landed in part** (FP14.partcraft.12): `partfeat.rs` `typed_number`, `partview.rs` `set_param` / `dim_typed`, `partpanel.rs` `num_row` / `dims_block` / generic fields |
| P7.5 | **The twist mesher's pure part**: `twistSteps`, `polyGroups`, `centroid`, `splits` | `twist-mesh.js` | **landed in part** (FP14.partcraft.13): `cc_part::twist_mesh`; open: `twistSolid` (level mesh, caps' triangulation, 32-bit round trip) and the kernel call |
| P7.6 | **The twist in the kernel**: `twistSolid` (the 2K-level mesh, midpoint fans, manifold-triangulated caps, f32 mesh) and `feat_extrude`'s twist call (twist works with one direction and blind / mid-plane; no side candidates; sides `surf_other`) | `twist-mesh.js`, `kernel.js` | **landed** (FP14.partcraft.14); shared change: `cc_manifold::triangulate_polys` re-exports the existing ear-clipper |
| P7.7 | **The parameter list's length names and value box**: `lengthNames(part)` and an editable value box (`driveVar`) | `params-panel.js` (`lengthNames`, value box) | **landed in part** (FP14.partcraft.15/16): `cc_part::params_part::length_names`; `part.param`-style `part.varvalue` command solves back through `params::drive_var`; the value box is editable in the parameter list |
| P7.8 | **Extrude up to a face, an offset from it, or a vertex**: `upto` / `offset` / `vertex` with the parallel-plane height, the slanted-plane clip (`trimByPlane`), the end candidate on the clip plane, its named end surface, and the `model.brep_design.*` refusals | `kernel.js` (extrude upTo) | **landed** (FP14.partcraft.17): `next` stays `kernel.mesh.extrude_to`; taper / thin wall / stencil bars stay open |
| P7.9 | **meshimport.js, the STL and OBJ readers**: `meshFormat`, `readStl` (binary and ASCII, counts/offsets checked), `readObj` (`v`/`f`, polygons fanned, negative indices), limits and notes | `meshimport.js` | **landed in part** (FP14.partcraft.18): `cc_part::mesh_import`; `REPORT_KEYS`, `readReport`, `reportLines` (FP14.partcraft.19), `sealedMesh` (FP14.partcraft.20), `cleanSolidName` and keep-store's `sizeText` (FP14.partcraft.21), `readMeshFile` dispatch (FP14.partcraft.22), `MAX_ROUND` / `readSurf` / `readRound` (FP14.partcraft.23), `encodeMesh` / `decodeMesh` (FP14.partcraft.24), keep-store's `keepFailCode` (FP14.partcraft.25), `repairMesh` and `planarRegions` (FP14.partcraft.26), `readZip` and `read3mf` (FP14.partcraft.27, `readMeshFile` reads 3MF again), `stepStyles`, `stepColourRuns`, `readImportStyles` and `meshFromStep` (FP14.partcraft.28); open: `meshOf` cache, the panel / keep-store |
| P7 | **Remaining shared 0.12.1/0.14.0 modules**: `shell-mount*.js` (DOM host hooks), `workspaces.js` / `workspace-partcraft.js` / `workspaces-ui.js`, `viewports-four.js` / `viewports-partcraft.js` (DOM / three.js), `clarify-pick.js` (DOM), `myobjects/my-objects.js`, `live-*`, `usd*`, `unit-settings.js` (DOM) | the shared copies | planned |
| P8 | **Assemblies (0.12.1–0.14.0)**: `asm-*` (clearances, contacts, links, mates, patterns, fasteners, mirrors, sub-assemblies, placement, replacement, simplification, numbering, pack/print plates, tables, assembly drawings, BOM / explode) | `asm-*.js` | planned |
| P9 | **Document features**: shape and feature data/readers — `dome.js`, `knurl.js`, `scaleface.js`, `defeature-model.js`, `deform-*`, `emboss`, `helix`, `thread*`, `gear*`, `welding`, `boxlid`, `cellgrid`, sheet-metal `corner-relief` / `kerfbend` — model + file readers + kernel builders | `dome.js`, `knurl.js`, `scaleface.js`, … | **landed in part** (FP14.partcraft.29): `cc_part::thin_region` is `thin-region.js` — `chainsOf`, `reverseChain`, `chords` / `chainPoints`, `signedArea`, `pointIn`, `straightCorners`, `offsetChain` (mitred offset with its fold / spline-corner / zero-length refusals), `polysTouch`, `offsetHolds`, `thinSketch` (the Thin wall sketch from closed loops, open chains and circles) and `thinFeature`; open: sketch text loops, `taper-mesh.js`, the extrude / revolve kernel callers (`thinFeature`), the rest of P9 |
| P10 | **Sketching**: arcs, curves, blocks, edit, from, shapes, text, fully define, loose | `sketch-*.js`, `blocks*.js` | planned |
| P11 | **Drawing and documents**: drawing dimensions, notes, ordinate dimensions, assembly drawing, fields, data out, part properties, tolerances, web page, illustrate family | `drawing-*.js`, `illustrate*/`, `web-page*.js`, `*-fields.js` | planned |
| P12 | **Manufacturing / analysis / NURBS / render / import-export**: CAM, nesting, laser/plasma, FEM, studies, motion, flow, NURBS surfaces, render, 3DM / STEP / SolidWorks / FCStd / SC / DWG 3D / DXF / BREP / USD / IFC / FBX | `cam-*.js`, `study*`, `nurbs/`, `render/`, `3dm/`, `usd/`, … | planned |
| P13 | **Scripting / extensibility**: generator scripts, script feature, part from code, engineer generators, nodes, parameter sweep, variants, compare, selection filter, own materials, ready shapes, reference pictures, history | `generator*`, `code-part.js`, `nodes/`, `variants*.js`, `compare*.js`, `refpic*`, `history/` | planned |

The JavaScript catalogs (`app/lang/en.json`, `app/lang/es-MX.json` at `partcraft-v0.14.0`, 14,386 keys
added to 0.5) are the source of the new strings; each slice adds only the keys its code uses to
`apps/partcraft/part/lang/en.json` and `es-MX.json` (es-MX as the draft, English answering for what it
lacks), with 0.14.0's wording.

Every slice: port the JS tests / fixtures first, implement the Rust model, add the catalog keys,
update `docs/gaps.md`, `ROADMAP.md` and `CHANGELOG.md`, and commit as `FP14.partcraft.<n>`. Shared
core files are touched only when unavoidable and are listed in the slice's report.
