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
