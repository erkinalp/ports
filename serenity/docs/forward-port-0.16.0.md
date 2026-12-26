# Forward-porting to CadCraft 0.16.0

Status: **the slices below are committed** (2026-12-21 to 2026-12-22); what each leaves open is in `docs/gaps.md`,
"Against 0.16.0". 0.16.0 is a minor release and this is not all of it: the slices are commands a person types and fixes
they can see, in the CadCraft engine. Everything else is listed under "Left for later". The rules are those of the
earlier forward-ports (`docs/forward-port-0.12.1.md`, "Rules for every slice").

## What 0.16.0 is, and where it lives

- Release `cadcraft-v0.16.0` in **getcadcraft/cadcraft** (tag at `82d2d9e`, published 2026-12-22). The other seven apps
  carry the same number (`modelcraft-v0.16.0` at `4509f80`, `markupcraft-v0.16.0` at `6c8c2f4`, `takeoffcraft-v0.16.0` at
  `cfdf94f`, `civilcraft-v0.16.0` at `807a65a`, `detailcraft-v0.16.0` at `08e86c7`, `partcraft-v0.16.0` at `b14bb83`,
  `bimcraft-v0.16.0` at `e3a300e`); Studio is `studio-v0.16.0` (`ef8372b`). This port stood at 0.15.0.
- The reference is the JavaScript application at the tag, read as source; expected values in the tests come from running
  its modules under `node` and from its own tests.
- The add-ons and the Library seed are not in the public repositories at these tags; the port does not depend on them.

## The measured delta (0.15.0 to 0.16.0, CadCraft `app/`)

| | 0.15.0 | 0.16.0 |
|---|---:|---:|
| top-level modules in `app/` | 631 | 666 (35 new, none removed) |
| other top-level files changed (not language files) | | 81 |
| keys in `app/lang/en.json` | 14,871 | 15,536 (665 new, 9 changed, none removed) |

New commands: ATTOUT, ATTIN, LEADER (LEAD), MLEADERSTYLE (MLS), UCSICON, UCSMAN, PBTABLE (SIZETABLE, LOOKUPTABLE),
PASTESPEC (PA), NEWTEMPLATE, REVIEWLINK, CARDTEXT. The 35 new modules: `attio`, `clipin`, `clipin-cmd`, `embed-host`,
`embed-mode`, `embed-protocol`, `fills-store`, `gltext`, `hatch-capture`, `hosted-client`, `layout-window`, `leader-cmd`,
`mleaderstyle`, `mleaderstyle-cmd`, `mleaderstyle-ui`, `new-template`, `new-template-cmd`, `new-template-ui`,
`pdfimport-curves`, `pdfimport-fills`, `proposal-apply`, `reviewlink`, `reviewlink-cmd`, `reviewlink-ui`,
`screen-tour-stops`, `snapcycle`, `supportfolder-setting`, `textrecover-ocr`, `trusted-folders`, `trusted-folders-ui`,
`ucsicon`, `ucsicon-cmd`, `ucsicon-ui`, `ucsman-ui`, `view-page`. The biggest changes to existing modules are
`host.js`, `dim-rebuild.js`, `supportfolder-ui.js`, `params.js`, `vault-ui.js`, `cadcraft.js`, `drawing-content.js`,
`commands.js` and `open-ui.js`.

Studio's hub (`getcadcraft/studio`, `studio-v0.15.0` to `studio-v0.16.0`): `hub/ask-engine.js`, `ask-key-card.js`,
`connect-ai.js`, `hub.css`, `hub.js`, `live/window-live.js` and `standards-card.js` changed, plus language files; none of
it is something this port has.

## The words

`assets/lang/cadcraft/0.16.0/en.json` holds the 665 keys 0.16.0's English catalog adds to 0.15.0's and the 9 whose text
changed, laid over the 0.5, 0.12.1, 0.14.0, 0.14.2 and 0.15.0 files at run time (`cc_ui_egui::lang::CADCRAFT_0160`, the
SerenityOS host's `serenity_lang` and `LATER_WORDS`). The reference's ATTOUT and ATTIN print two keys when the host cannot save or pick a file, `tables.export.nohost` and
`tables.file.nohost`; they are in no catalog file from 0.5 to 0.16.0 (the reference prints the bare key). The port ends
those two cases quietly, as LAYTRANS does, rather than print a key.

## Slices

| Task | What | 0.16.0 source |
|---|---|---|
| FP16.1 | the 665 new and 9 changed strings | `app/lang/en.json` |
| FP16.10 | LEADER (LEAD); the leader's arrowheads (dot, open) and curve | `leader-cmd.js`, `leader.js` |
| FP16.11 | ATTOUT, ATTIN | `attio.js`, `commands.js` |
| FP16.12 | MLEADERSTYLE (MLS): the style model and the list | `mleaderstyle.js`, `mleaderstyle-cmd.js` |
| FP16.20 | UCSICON, UCSMAN, and the saved coordinate systems through one set of functions | `ucsicon-cmd.js`, `ucsicon.js`, `ucs.js` |
| FP16.21 | the snap list Tab steps through (model, in the snap search) | `snapcycle.js` |
| FP16.22 | NEWTEMPLATE: keep a drawing as the template for new drawings | `new-template.js`, `new-template-cmd.js` |
| FP16.23 | a refused UCS name has its own error type | |
| FP16.30 | DIMREBUILD reads angular dimensions | `dim-rebuild.js`, `dim-rebuild-cmd.js` |
| FP16.31 | PBTABLE (SIZETABLE, LOOKUPTABLE): size table edits for parametric blocks | `blockparams.js`, `blockparams-cmd.js` |
| FP16.32 | block matching can ignore a plain text; a far-point search fixed | `blockmatch.js` |
| FP16.90 | the version a person sees is 0.16.0 | |

Slices that turned out to have nothing to port: `tables.js` (`moveCols`), `keynotes.js`, `pdf-vector.js` (the features
are absent from this port).

## ModelCraft 0.16.0 re-plan

ModelCraft's 0.16.0 tree has modules unported from 0.14.0 onward (the worklist is `modelcraft.md`, 28 slices); the ones
landed here are listed with what each leaves open in `docs/gaps.md`, "Against 0.16.0".

| Task | What | 0.16.0 source | State |
|---|---|---|---|
| MOC-001 | print-split slice 1/3: options, connector specifications and sizes, the cut-section sampling grid, bed orientation | `app/print-split.js` | landed 2026-12-24 |
| MOC-002 | print-split slice 2/3: `splitForPrint` (manifold cuts, cells, pieces, joint regions, piece build and check), `print-geom.js`, and the simple connectors (spec spot picking, `connSolids`, engraved numbers) | `app/print-split.js`, `app/print-geom.js` | landed 2026-12-24 |
| MOC-003 | print-split slice 3/3: teeth and jigsaw connectors, the assembly sheet, the split files and the stored zip | `app/print-split.js` | landed 2026-12-24 |
| MOC-004 | model slice 1/1: the divide cluster, multi-face Follow me, `invertHidden`, whole-object colour scope, scene photo, placement IFC data, group mods (`isStacked`/`groupModsOf`), `mapsOf` helpers, and the mesh ↔ push/pull bridge (`geometryFromMesh`/`meshFromGeometry`/`meshGeometry`) | `app/model.js` | landed 2026-12-24 |
| MOC-005 | block-build slice 1/1: the Build from blocks fill (`fillGrid`, `blocksTris`), brick building (`layBricks`, `openTops`, `brickTris`, `studPrisms`, `courseTris`), the counts text and CSV | `app/block-build.js` | landed 2026-12-24 |
| MOC-006 | channel-route slice 1/1: `routeChannel` (fill grid, depths, A*, lead-ins, relax/unbend, figures and refusals), `thinPath`, `cutChannel` (the tube subtracted through manifold) | `app/channel-route.js` | landed 2026-12-24 |
| MOC-007 | usd-modelcraft slice 1/1: `saveUsd` (native defs, prototypes, paints, lamps, scenes and the `cadcraft:` attributes), `openUsd` (own files back, changed geometry as meshes, moved/deleted placements; foreign files imported), `importUsd`/`importScene`, with the shared USD readers, stage, scene, build and m3d writer in `cc_detail` | `app/usd-modelcraft.js`, `app/usd/` | landed 2026-12-25 |
| MOC-008 | mold-solid slice 1/1: `makeMold` (two halves with cone/round keys, pour hole, vents and the open layout through manifold booleans), `pouringFrame`, `sectionArea`, `bestPlane`, `undercuts`, `keepSolid`, `SHRINK_MATERIALS` and `MOLD_DEFAULTS` | `app/mold-solid.js` | landed 2026-12-25 |
| MOC-009 | lamp-solid slice 1/1: `shadeSolid` (the vase wall with a fitter ring on spokes unioned), `nightSolids` (a base with pocket and cable notch, and a closed shade, cut through manifold), `bulbShape`, `bulbGap` and `lampRows` | `app/lamp-solid.js` | landed 2026-12-25 |
| MOC-010 | photo-match slice 1/1: `solvePhotoMatch` (vanishing points of two or three square pairs, the lens from `fov`/`focalMm35` or solved, the `scale` segment or `distance`, `flip`, the quality figures and every refusal), `projectSolved` and `fovFromFocal35`/`focal35FromFov` | `app/photo-match.js` | landed 2026-12-25 |
| MOC-011 | scatter-copies slice 1/1: `scatterRandom` (seeded mulberry, `minDist` grid, `thick` pattern mask), `scatterSunflower`, `scatterSpiral`, `tufts`, `vary` (size/turn/tilt/ramp/upright/pattern), `patternAt`, `countFor`, `areaOfFaces`/`areaOfShape`, `frameOf` and `pickWeighted`, with every refusal | `app/scatter-copies.js` | landed 2026-12-25 |
| MOC-012 | comp-attrs slice 1/1: `cleanAttrs`/`cleanValues`, the evaluator (`value`, `number`, `length`, `truth`, `paint`; ternary, comparison, choices, limits, model variables), `attrNameProblem`, `originOf`/`hasAttrs`, `lengthText`/`ownText`, `buildParam` (the rule set), `rebuildCopies`, `sizeValues`, `scaleByAttrs`, and `def.attrs` + `dyn.values` in the file form and snapshots | `app/comp-attrs.js` | landed 2026-12-25 |

## PartCraft Manufacture workspace (0.16 re-plan)

The 0.16.0 re-plan (`recovery-20261220/worklists/partcraft.md`) found `ws-manufacture` (2,280 lines, 6 slices) genuinely
absent: `apps/partcraft` has no CAM, `part.rs` refuses files carrying `studies`, and the 0.16.0 slice log is separate
from the CadCraft command list above.

| Task | What | 0.16.0 source |
|---|---|---|
| PAR-001 | the tool-library model: the tool record, reader and check, feeds and speeds, the tip profile, starter library, the library file and the saved library and tool cribs over a `Storage` callback; `cam-holder.js` `readHolder` | `cam-tools.js`, `cam-holder.js` |
| PAR-002 | the rest of `cam-holder.js`: the first holder and the body discs, the drawing outlines, the part and stock height queries (`partTop`, `stockTop`), the clearance check (`createCheck`, `holderWarnings`), the holder profile read off a part (`profileFromMesh`, `flipSegments`) and the named holders over `Storage` | `cam-holder.js` |
| PAR-003 | the study model of `cam.js`: the setup, operations and their parameters, the study's own posts, manual steps, two-sided setups and the study reader (`newSetup`, `newStudy`, `newOp`, `readSetup`, `readParams`, `readStudy`, …), with `cam-fmt.js`, `cam-origins.js`, `cam-machines.js`, `cam-kin.js` (tool direction and matrices), `cam-lead.js` (`LEAD_KINDS`), `cam-tabs.js` (`cleanTabAt`), `cam-pattern.js` (`cleanPattern`, `placesOf`), `cam-materials.js` (`readMaterial`), `cam-machlib.js` (`readMachineDef`), `cam-fixtures.js` (`readFixtures`) and the `parsePost` parser of `cam-postdef.js` | `cam.js`, `cam-postdef.js`, the leaf CAM modules |
| PAR-006 | the library, storage and solid halves of `cam-materials.js` (`newMaterial`, `materialOf`, `isOwn`, `materialLabel`, `sameMaterial`, `exportMaterials`, `readMaterials`, `mergeMaterials`, the saved table), `cam-machlib.js` (`newMachineDef` with its over spread, `EXAMPLES`, `exportMachines`, `readMachines`, `mergeMachines`, the saved machines, `applyMachineDef`, `changedFromMachine`, `workOriginAt`) and `cam-fixtures.js` (`newFixture`, `fixtureName`, `viseAroundStock`, `solids`, `smallestWidth`, `fixtureMesh`, `fixturesMesh`, `obstacles`, the named fixtures over `Storage`) | `cam-materials.js`, `cam-machlib.js`, `cam-fixtures.js` |
| PAR-005 | the prim core of `cam-offset.js` (lines, arcs, circles, lengths, points, tangents, reversal, sub-prims, arc parameters, distances and splitting at lengths), all of `cam-lead.js` (`leadPrim`, `leadClear`, `heightUnder`) and `cam-tabs.js` (`pointAtShare`, `shareOfPoint`, `arcOf`, `cornerSpans`, `checkShare`, `checkTab`, `zonesOf`, `tabPieces`), and the side/pin helpers of `cam.js` (`sideLimits`, `turnLine`, `pinDiaOf`, `proposePins`, `pinTwin`, `pinProblem`, `pinsMissingTwin`) | `cam-offset.js`, `cam-lead.js`, `cam-tabs.js`, `cam.js` |
| PAR-004 | the rest of `cam-kin.js` (`solveAngles`, `headMatrix`, `vectorOf`, `outputTransform`, `keepsZ`, `kinMessage`), `cam-cycle.js` (`PECK_BACKOFF`, `peckSteps`, `expandCycle`) and the runner of `cam-postdef.js` (`renderPost`: the post interpreter and the program writer for milling, lathes, rotary axes, probing and canned cycles) | `cam-kin.js`, `cam-cycle.js`, `cam-postdef.js` |

PAR-001 lands `cc_part::cam_tools` (all of `cam-tools.js`) and `cc_part::cam_holder` (`read_holder` only), checked
against the JS under Node (`tests/asm_cam_tools_oracle.mjs`, 16 FNV-1a hashes; `tests/cam_tools_oracle.rs`, 12 tests);
what is left open is in `docs/gaps.md` ("Against 0.16.0").

PAR-002 finishes `cc_part::cam_holder` (all of `cam-holder.js`), checked against the JS under Node
(`tests/asm_cam_holder_oracle.mjs`, 14 FNV-1a hashes; `tests/cam_holder_oracle.rs`, 4 tests).

PAR-003 lands the study model of `cam.js` and the leaf modules it needs (`cc_part::cam`, `cam_fmt`, `cam_origins`,
`cam_machines`, `cam_kin`, `cam_lead`, `cam_tabs`, `cam_pattern`, `cam_materials`, `cam_machlib`, `cam_fixtures`), the
parser half of `cam-postdef.js` (`cc_part::cam_postdef`), and registers the `manufacture` study reader in `part.rs`, so
a part file carrying `studies.manufacture` reads and writes its study; checked against the JS under Node
(`tests/asm_cam_study_oracle.mjs`, 9 FNV-1a hashes; `tests/cam_study_oracle.rs`, 4 tests). Slices 4/6–6/6: the rest of
`cam.js` (the machine model and the side/pin helpers), `cam-paths.js`, the runner of `cam-postdef.js`, the workspace
panels (`Operations`, `Setup`, `Tools`), picking, simulation, playback and post; their state is in `docs/gaps.md`.

PAR-004 completes `cc_part::cam_kin` (the rotary-axis solver and output transform) and ports `cc_part::cam_cycle`
(the whole of `cam-cycle.js`) and the runner of `cam-postdef.js` (`renderPost` over a program), checked against the JS
under Node (`tests/asm_cam_post_oracle.mjs`, 10 FNV-1a hashes; `tests/cam_post_oracle.rs`, 3 tests over
`tests/fixtures/cam_post_fixture.json`). Slices 5/6–6/6 remain: the machine model and side/pin helpers of `cam.js`,
`cam-paths.js`, and the workspace panels, picking, simulation, playback and post; their state is in `docs/gaps.md`.

PAR-005 lands the prim core of `cam-offset.js` (`cc_part::cam_offset`), completes `cc_part::cam_lead` (all of
`cam-lead.js`) and `cc_part::cam_tabs` (all of `cam-tabs.js`), and adds the side/pin helpers of `cam.js` to
`cc_part::cam`, checked against the JS under Node (`tests/asm_cam_lead_oracle.mjs`, 4 FNV-1a hashes;
`tests/cam_lead_oracle.rs`, 1 test). Slice 6/6 remains: `machineModel` and its queries with the offsetting half of
`cam-offset.js`, `cam-blend.js` `edgePath`, `cam-2d.js` `sheetOf` and `brep.js` `findFace`/`findEdge`; the library
halves of `cam-materials.js`, `cam-machlib.js` and `cam-fixtures.js`; `cam-paths.js`; and the workspace panels,
picking, simulation, playback and post; their state is in `docs/gaps.md`.

PAR-006 lands the library, storage and solid halves of `cam-materials.js` (all of the table beyond the record
reader), `cam-machlib.js` (the library file, the saved machines and the setup's machine controls) and `cam-fixtures.js`
(the record maker, the solids and their triangles, the obstacles and the named fixtures), checked against the JS under
Node (`tests/asm_cam_lib_oracle.mjs`, 19 FNV-1a hashes; `tests/cam_lib_oracle.rs`, 1 test). The ws-manufacture queue's
six slices leave open, and record as engine work for later: `machineModel` and its queries with the offsetting half of
`cam-offset.js`, `cam-blend.js` `edgePath`, `cam-2d.js` `sheetOf` and `brep.js` `findFace`/`findEdge`; the toolpath
check of `cam-fixtures.js`; `cam-paths.js`; and the workspace panels, picking, simulation, playback and post, which
belong to the ws-manufacture UI track. Their state is in `docs/gaps.md`.


## PartCraft Sheet metal (0.16 re-plan)

The 0.16.0 re-plan (`recovery-20261220/worklists/partcraft.md`) found `sheet-mesh` (1,728 JS lines, 5 slices) absent:
`part.rs` `TYPES` has only `sheetbase` and `sheetflange`, `readers.rs` reads those two only, and `kernel.rs` has no
sheet builder; `installSheetMesh` installs the thirteen sheet features on the mesh kernel.

| Task | What | 0.16.0 source |
|---|---|---|
| PAR-007 | the foundation of `sheet-mesh.js`: the flat maps (`panelLocal`, `panelPoint`, `panelFlat`, `flatOf`, `linOf`, `secOf`, `secDirs`, `bendFlat`, `faceARadius`), the small geometry (`signedArea`, `ccw`, `clipLoops`, `clipKeep`, `areaOfLoop`, `areaOf`, `nearLoops`, `rect`), the section polygons (`cutSection`, `sectionPoly`, `segCount`), the sheet state (`newState`, `stateFor`, `edit`, `store`, `allowance`) with the `sheetmetal.js` helpers (`sheetOf`, `ownBendOf`, `bendAllowance`, `outsideSetback`, `bendOf`), the edge finders (`sizeOf`, `panelAt`, `straightEdge`, `arcEdge`), `RMIN`/`DEG`/`minGap` | `sheet-mesh.js`, `sheetmetal.js` |
| PAR-008 | the solid builders of `sheet-mesh.js` (`prism`, `sweep`, `miterSolid`, `attach`, `outlineLeg`, `attachArc`, `relief`, `offsetRun`, `needBody`, `pickedEdge` with brep.js `findEdge` and `describeName`), lineage.js `lineScore`/`edgeScore`/`edgeLines`, and `Manifold::warp` in `cc-manifold` | `sheet-mesh.js`, `lineage.js`, `brep.js`, `meshfaces.js` |
| PAR-009 | the rest of `sheetmetal.js` (type tables and `SHEET_DEFAULTS`, `LIMITS`, the predicates, `segmentPlan`/`segmentReliefs`/`freeSegment`, `flangeLengthTo`/`upToLength`, bend order and `bendTableCsv`, bend tables, `lineChain`, `bentProfile`/`flatOfProfile`) in `cc_part::sheetmetal`, the data and reader checks of `sheet-form.js` in `cc_part::sheet_form`, `readSheet` and `sheetDeps` for all thirteen sheet types, and the `part.rs`/`params_part.rs` wiring of the thirteen types | `sheetmetal.js`, `sheet-form.js` |
| PAR-010 | the first four installers of `sheet-mesh.js` (`sheetbase` with `openChain` and the plate and open-chain bent paths, `sheethem`, `sheetcontour`, `sheetmiter`), `openChain`/`state_for_ctx`, `Ctx::sheetmetal`/`Regen::sheetmetal`, their `kernel.rs` `build_feature` wiring and `sheetbase` out of `exact_only`, and `meshfaces` `EdgeRec` `pts` (curve edge chains) | `sheet-mesh.js`, `meshfaces.js` |
| PAR-011 | the edge flange of `sheet-mesh.js` (`sheetflange` with `upPoint`/`legLength`/`legAt`/`profiled`/`segmented` and `sheet-profile.js` `flangeOutline` in `cc_part::sheet_profile`), `Out.info`, `kernel::resolve_point`, `part::build_deps`, lineage.js `orderOf`/`stepOf`/`place`/`before`/`setLines` with the `order` argument of `namedFaces`, and `meshfaces` `Surf` `join`/`split`/`noSpread` with the 0.15 ORS4.27 joined surfaces and the 0.15 MW.896 same-name touching planes | `sheet-mesh.js`, `sheet-profile.js`, `lineage.js`, `meshfaces.js`, `part.js` |
| PAR-012 | `cc-manifold` `CrossSection::Offset` (Clipper2 `ClipperOffset` on closed paths, all four joins) and `Manifold::Slice`, `cc_part::sheet_join` (`joinByBend`), and the `sheetjoin` and `sheetseam` installers of `sheet-mesh.js` with their helpers (`sheetsBefore`, `turnOver`, `moveFlat`, `slab`, `growWall`, `wallOf`, `hingeOn`, `bentFrom`, `seamRelief`, `gapFor`) | `sheet-mesh.js`, `sheet-join.js`, manifold-3d `cross_section.cpp`/`face_op.cpp`/Clipper2 |

PAR-007 lands `cc_part::sheet_mesh` with the maps, clipping, section polygons, the sheet state and the edge finders,
checked against the JS under Node (`tests/asm_sheet_mesh_oracle.mjs`, 12 FNV-1a hashes; `tests/sheet_mesh_oracle.rs`,
1 test). Slices 2/5..5/5 remain: the solid builders (`prism`, `sweep`, `miterSolid`, `attach`, `outlineLeg`,
`attachArc`, `relief`, `offsetRun`, `needBody`, `pickedEdge` with brep.js `findEdge` and the feature wording), the
thirteen installers of `installSheetMesh` (`sheetbase`, `sheetflange`, `sheetcontour`, `sheetmiter`, `sheethem`,
`sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetjoin`, `sheetrip`, `sheetform`, `sheetconvert`), the rest
of `sheetmetal.js` (`lineChain`, `bentProfile`, `flangeLengthTo`, `upToLength`, `segmentPlan`, `segmentReliefs`, the
remaining `readSheet` types), and wiring the features into `kernel.rs` (`build_feature`), `part.rs` `TYPES` and
`readers.rs` (`is_sheet_type`, `read_sheet`); their state is in `docs/gaps.md`.

PAR-008 lands the solid builders in `cc_part::sheet_mesh` (`prism`, `sweep`, `miterSolid`, `attach`, `outlineLeg`,
`attachArc`, `relief`, `offsetRun`, `needBody`, `pickedEdge`), `cc_part::lineage` (`lineScore`, `edgeScore`,
`edgeLines`), the `was`/`line`/`lines`/`alt` fields of `meshfaces` records, and `Manifold::warp` in `cc-manifold`
(which also clears the warp blocker noted for `taperSolid`), checked against the JS under Node
(`tests/asm_sheet_mesh_solids_oracle.mjs`, 13 FNV-1a hashes, run against manifold-3d 3.5.4;
`tests/sheet_mesh_solids_oracle.rs`, 1 test; 2 unit tests in `lineage.rs`). Slices 3/5..5/5 remain: the thirteen
installers of `installSheetMesh` (`sheetbase`, `sheetflange`, `sheetcontour`, `sheetmiter`, `sheethem`, `sheetjog`,
`sheetbend`, `sheetcorner`, `sheetseam`, `sheetjoin`, `sheetrip`, `sheetform`, `sheetconvert`), the rest of
`sheetmetal.js` (`lineChain`, `bentProfile`, `flangeLengthTo`, `upToLength`, `segmentPlan`, `segmentReliefs`, the
remaining `readSheet` types), wiring the features into `kernel.rs` (`build_feature`), `part.rs` `TYPES` and
`readers.rs` (`is_sheet_type`, `read_sheet`), and the rest of lineage.js (`setLines` and the `order` argument of
`namedFaces`); their state is in `docs/gaps.md`.

PAR-009 lands `cc_part::sheetmetal` (the rest of `sheetmetal.js`: the type tables, `LIMITS`, `SHEET_DEFAULTS`, the
predicates, the segment plan and reliefs, `flangeLengthTo`/`upToLength`, the bend order and bend table, `lineChain`,
`bentProfile`/`flatOfProfile`), `cc_part::sheet_form` (the data and reader checks of `sheet-form.js`),
`read_sheet`/`sheet_deps` for all thirteen sheet types, and the `part.rs` `TYPES`/names/defaults and `params_part.rs`
field wiring, checked against the JS under Node (`tests/asm_sheetmetal_oracle.mjs`, 16 FNV-1a hashes;
`tests/sheetmetal_oracle.rs`, 1 test; 3 unit tests in `sheetmetal.rs` and 1 in `sheet_form.rs`). Slices 4/5..5/5
remain: the thirteen installers of `installSheetMesh` (`sheetbase`, `sheetflange`, `sheetcontour`, `sheetmiter`,
`sheethem`, `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetjoin`, `sheetrip`, `sheetform`, `sheetconvert`)
with the remaining helpers of `sheet-mesh.js`, wiring them into `kernel.rs` (`build_feature`) and dropping the sheet
types from `exact_only`, the rest of lineage.js (`orderOf`/`stepOf`/`place`/`before`/`setLines` and the `order`
argument of `namedFaces`), and the shape geometry of `sheet-form.js` (`simpleLoop`, `prePunch`, `formFootprint`,
`formSizeProblem`, `formTools`); their state is in `docs/gaps.md`.


PAR-010 lands the first four installers of `sheet-mesh.js` in `cc_part::sheet_mesh` (`sheetbase` — the plate through
`FEATURES.extrude` and the bent sheet through `bentProfile` — `sheethem`, `sheetcontour` and `sheetmiter`) with
`openChain` and `state_for_ctx`, the kernel's `Ctx::sheetmetal`/`Regen::sheetmetal` (returned in the rebuild JSON as JS
does), the `build_feature` wiring (with `sheetbase` dropped from `part.rs` `exact_only`; `sheetflange` stays skipped
as not built and the nine other sheet types answer the default `build_failed`), and `meshfaces` `EdgeRec` `pts` for
`curve` edges, checked against the JS under Node (`tests/asm_sheet_mesh_installers_oracle.mjs`, 47 FNV-1a hashes over
`tests/fixtures/sheet_mesh_installers.json`; `tests/sheet_mesh_installers_oracle.rs`, 2 tests; 1 unit test for
`openChain`). Slice 5/5 remains: the nine other installers (`sheetflange` with
`upPoint`/`legLength`/`legAt`/`profiled`/`segmented` and sheet-profile.js `flangeOutline`, `sheetjoin`, `sheetjog`,
`sheetbend`, `sheetcorner`, `sheetseam`, `sheetrip`, `sheetform`, `sheetconvert`) with their helpers, the rest of
lineage.js (`orderOf`/`stepOf`/`place`/`before`/`setLines` and the `order` argument of `namedFaces`) and the shape
geometry of `sheet-form.js`; their state is in `docs/gaps.md`.

PAR-011 lands the edge flange on the mesh kernel (`sheetflange`: straight and curved edges, offsets with their
rectangular reliefs, Up to a point, a profiled leg from a sketch through `sheet-profile.js` `flangeOutline`, and
segments) in `cc_part::sheet_mesh` with `cc_part::sheet_profile`, `Out.info` (the feature's `info` in its result),
`kernel::resolve_point` (`pointOf`), and `part::build_deps` (a flange's Up to point is not a build dependency, so a
lost point or sketch leaves the typed length and its warning; the rebuild's blocked check uses it). It also lands the
rest of lineage.js (`order_of`/`step_of`/`place`/`before`/`set_lines`), passes `order` to `namedFaces`, and gives
`meshfaces` `Surf` `join`/`split`/`noSpread` with the 0.15 ORS4.27 joined surfaces and the 0.15 MW.896 merge of
same-name touching planes (which the relief faces of an edge flange need). `sheetflange` is out of `exact_only`.
Checked against the JS under Node (`tests/asm_sheet_mesh_installers_oracle.mjs`, 78 FNV-1a hashes over
`tests/fixtures/sheet_mesh_installers.json`, 31 of them new; `tests/sheet_mesh_installers_oracle.rs`; unit tests for
`flange_outline`, `set_lines`, `openChain`). Open for a later slice (in `docs/gaps.md`): the eight remaining installers
(`sheetjoin`, `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetrip`, `sheetform`, `sheetconvert`) with their
helpers and `sheet-join.js`/`sheet-rebend.js`, the shape geometry of `sheet-form.js`, `sheet-profile.js`
`outlineRectangle`, the lineage stored-reference helpers, and `cc-manifold`'s `CrossSection`/`Manifold` `offset`/`slice`.

PAR-012 lands the `cc-manifold` primitives the rest of the sheet metal kernel was waiting for: `CrossSection::Offset`
(a port of Clipper2's `ClipperOffset` for closed paths, all four joins, through `InflatePaths`' 10^precision integer
scale and the finishing union) and `Manifold::Slice` (face_op.cpp `Impl::Slice` as the JavaScript `slice` returns it),
both checked against manifold-3d 3.5.4's wasm (`tests/offset_slice_oracle.mjs`, `tests/offset_slice.rs`). It also
ports sheet-join.js `joinByBend` in `cc_part::sheet_join` and the `sheetjoin` and `sheetseam` installers (with
`sheetsBefore`, `turnOver`, `moveFlat`, `slab`, `growWall`, `wallOf`, `hingeOn`, `bentFrom`, `seamRelief`, `gapFor`),
wired into `kernel.rs`. Checked against the JavaScript under Node (`tests/asm_sheet_mesh_installers_oracle.mjs`, 81
FNV-1a hashes, 3 new: a join and a corner seam with no relief and with a round relief) plus unit tests for
`joinByBend` and the offset. Open (in `docs/gaps.md`): `sheetjog`, `sheetbend`, `sheetcorner`, `sheetrip`, `sheetform`
and `sheetconvert` with their helpers, `sheet-rebend.js`, the `sheet-form.js` shape geometry,
`sheet-profile.js` `outlineRectangle`, and `Manifold::Project`.

## Left for later

- PASTESPEC and pasting from the system clipboard (the SerenityOS windows do not read other programs' clipboard forms);
  REVIEWLINK, embedding in a web page (`embed-*`), the hosted connector, trusted folders and the support folder setting
  (all web or account features); text drawn by the graphics card (CARDTEXT, `gltext.js`); a sheet in a window of its own;
  the light viewer for prerendered views; the screen tour.
- PDFIMPORT's curves and fills (`pdfimport-curves.js`, `pdfimport-fills.js`), hatch patterns made from lines
  (`hatch-capture.js`), TXTRECOVER's second reader (`textrecover-ocr.js`; TXTRECOVER itself is still not here).
- The dialogs: multileader styles, coordinate systems, the new-drawing template, the size-table grid; the UCS icon's
  clicks, grips and menu; the Tab key and its status line for snap cycling; NEW starting from the template.
- Ordinate dimensions in DIMREBUILD; BCONVERT's text-to-attribute plan; the multileader text style.
- The other seven apps' own changes at 0.16.0 (the tags are recorded above), except TakeoffCraft's assistant tools
  below.

## The other apps at 0.16.0: TakeoffCraft

TakeoffCraft's own 0.16.0 changes are its assistant tools (`agents.js` `installAgents`: the 18 tools the 0.5 port did
not have, the 0.16 answers of `takeoff_estimate` and `takeoff_quantities`, and the CAD helpers `drawingScales`,
`cadSheetRows`, `cadCatalog`, `runCount`, `cadCount`, `cadCountAdd`, `cadMeasure`). They are in `cc_mcp::takeoff`
(tests pin the answers against the 0.16 modules run under Node), in `studio/mcp/data/live-tools-0.16.json` (the 24
definitions' names, groups, titles, descriptions, schemas and per-tool flags as `installAgents` registers them: 9
`untrusted`, 5 `rollbackPreview`, 1 `preview`, emitted under `_meta["com.getcadcraft/tool"]`; `defs::live_defs("takeoffcraft")`
prefers them over 0.5's six), and in the window's glue (`studio/cadcraft/src/control.rs`, `studio/ui-egui`).
Sheets are named as pdfset.js `sheetTitle` names them (a PDF page's own number, a drawing's layout label, else
"<file>, page N"), so a drawing's sheet resolves by name; `cad_count`/`cad_count_add` skip blocks drawn in a
drawing's legend box (FX.1124) and report `legendSkipped`. `takeoff_export` accepts `sheets` (tab-separated text),
`marks_select` selects the marks behind an estimate line, and opening a DWG / DXF applies the drawing's own scales
(`cc_takeoff::cad_ui::drawing_scales`; a refusal is shown in the takeoff's message). **Count everything** (TAK-005,
0.8 EG.67 `countall-ui.js`) is wired: the panel in the TakeoffCraft pane (`cc_ui_egui::countall_ui`, drag a legend box,
review the symbols, run, level, click finds off, Add in one undo step through `Takeoff::add_counted_many`), the page
side in `cc_io_takeoff::countall_page` (positioned text from `cc-io-markup`, `read_box`, `run_job` over the open
sheets), and the five tools (`legend_open`, `legend_count_start/status/result/add`) in the window's `control.rs` with
agents.js's answers. **What it learned** (TAK-006, 0.8 SU.811 `learn-ui.js`) is wired too: the toolbar's Learned
button and "What it learned" dialog, the offer bar, finding a learned symbol through the Auto count review
(`cc_io_takeoff::learn_page::find_run`, `AutoCount` matches on their own sheets), "Same as last job…", condition
sets, assembly suggestions, "Repeat on every page", and the `ctx.learn(...)` calls after Count everything's and Auto
count's Add (`learn::learn_symbol`); the `learn` section rides in the project file (`model::project_json` /
`read_project`). **Price memory** (TAK-007, 0.8 EG.68 `prices-ui.js`) is wired too: the toolbar's Prices button and
"Price memory" dialog (`cc_ui_egui::pricesui`), Use last / Use typical / "Price N unpriced items from memory",
"Learn from a past takeoff…", Forget / Clear all and the off switch; `saved()` records a saved takeoff's priced, used
items when the project is written, and the memory is kept in the window's shared store under the page's localStorage
key `takeoffcraft.prices`, which `prices_list`/`prices_apply` read. With `countall-ui`, `learn-ui` and `prices-ui`
all in the window, TakeoffCraft's UI queue from the 0.16 worklist is complete. Open: `usd_export`
(`usd-takeoffcraft.js` and the 3D view's USD export are not ported), and the dispatcher does not yet act on the
carried `untrusted`/`rollbackPreview`/`preview` flags (no untrusted-content note, no preview dry-run or `preview`
argument; see `docs/gaps.md` TAK-004). What the Learned dialog and offer bar leave open is in `docs/gaps.md`
"Against 0.16.0" (TAK-006), and the Prices dialog there (TAK-007).
