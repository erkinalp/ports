# Forward-porting DetailCraft to 0.14.0

Status: **in progress.** DetailCraft's Rust tree (`apps/detailcraft/detail`, `apps/detailcraft/io-detail`) was complete at
0.5 when this work started. This plan brings the app's own modules and its copies of the shared 0.12.1/0.14.0 modules
forward to the JavaScript releases, targeting the `detailcraft-v0.12.1` and `detailcraft-v0.14.0` tags of
`getcadcraft/detailcraft`, not 0.14.2. The workspace version is already 0.14.0.

Reference checkout: `/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/detailcraft` (read-only; `app/` is the
development tree at `detailcraft-v0.14.0`, with `v0.5.0` and `detailcraft-v0.12.1` tags present). `app/addons` is out
of scope (AGENTS.md section 15). Help language subfolders and `tests/tools` huge fixtures are not checked out; English
help is top-level `app/help/*.md`, and `git show <tag>:<path>` / `sparse-checkout add` fetch what a slice needs.

## The measured delta (0.5 -> 0.14.0, `app/`)

DetailCraft's 0.14.0 tree has 823 JavaScript files (about 78,000 lines) outside `addons`, `app/help` and the shared
language folder; 75 top-level English help topics against 42 at 0.5 (33 new). Its language catalogs grew 1,545 ->
3,799 (0.12.1) -> 4,553 (0.14.0) English keys; es-MX has 1,545 -> 3,753 -> 4,286. The 0.5 Rust tree carries 24,892
lines in `cc-detail` and `cc-io-detail`.

New help topics, 0.5 -> 0.12.1: `check-against-ids, concrete-and-seismic, concrete-column-reinforcement,
constructability, design-checks, elevation-depth, erection-movie, follow-in-live, foundation-checks, frame-analysis,
framing-panels, issues-and-revisions, mitres, my-objects, rebar-congestion, reference-pictures, reinforced-concrete,
steel-stair, supplier-stock, usd, weld-checks, wind-seismic-combinations` plus `whats-new-0-7/9/10/11/12`.
New help topics, 0.12.1 -> 0.14.0: `connection-checks, connection-templates, plant-steel, shaped-plates, split-view,
tapered-beam`.

Feature delta: reinforced concrete (`app/rc/`, `app/rc-*.js`), wind/seismic combinations; frame analysis (`app/fem/`,
`app/frame/`), design/weld/connection/foundation checks, constructability, connection templates; mitres, steel stair
(`app/steelstair/`), plant steel (`app/plantsteel/`), shaped plates, tapered/built-up beam, framing panels, erection
movie, elevation depth, supplier stock; check against IDS (`app/ids/`), issues/revisions (`app/issues*.js`,
`app/issuelog/`), reference pictures, `myobjects/`, `split-view`/`viewports-four.js`, USD (`app/usd/`), follow in live
(`live-classroom.js`, `live-follow.js`, `live-presence.js`, `live-state.js`), workspace (`workspace-detailcraft.js`),
unit prefs/settings/table (`unit-*.js`), undo hook/report, shell mount.

## Slice plan

Each slice: read the JS source; port its tests and fixtures first; implement the Rust model/algorithms/commands; then UI
in `studio/ui-egui` (app-specific modules preferred); add lang keys to `assets/lang/detailcraft/...` (en + es-MX);
update docs; commit as `FP14.detailcraft.<n>:`.

| # | Slice | Reference modules | State |
|---|---|---|---|
| D16 | Full 0.14.0 catalog overlay: all keys the 0.14 catalogs add to or change from 0.5 (en 3,019, es-MX 2,741) in `assets/lang/detailcraft/0.14.0/` | `app/lang/*.json` | **landed** (FP14.detailcraft.14) |
| D1 | Release catalogs and help: the 0.12.1 and 0.14.0 language overlays (en + es-MX, laid over the frozen 0.5 catalogs) and the 33 new English help topics | `app/lang/*.json`, `app/help/*.md` | **landed** (FP14.detailcraft.1) |
| D2 | Elevation depth: project default `state.elevDepth`, per-elevation `grid.depth`, clean/fallback rules, elevation sheet band, 3D cut planes and window selection | `elevdepth.js`, `model.js`, `drawings.js`, `view3d.js`, `winsel.js` | **landed** (FP14.detailcraft.2): `cc_detail::elevdepth`, Tx `set_elev_depth` / `set_grid_depth`, grid depth kept across `set_grids`, file read, drawing band and 3D cut; `detail.elevdepth` command; 3 tests. Open: the Plan/3D view-bar depth field and Settings rows |
| D3 | Rebar congestion: clear spacing need (`clearNeed`), congestion map grid over a footing, problems | `congestion.js`, `rebar.js` | **landed** (FP14.detailcraft.3): `cc_detail::congestion` (clear need, map, tight share, heat, problems), `detail.congestion` command, 3 tests. Open: the Congestion panel and map drawing |
| D4 | Plant steel generator: rack / platform / guard / ladder records, rules and citations, clean, build, cut list and CSV, platform edges, member counts | `plantsteel/plantsteel.js` | **landed** (FP14.detailcraft.4): `cc_detail::plantsteel` (rules/citations, defaults, clean, build for all four kinds, cut list + CSV, platform edges, member counts), `detail.plantsteel` command, 3 tests ported from the JS test. Open: the Plant panel, model `plant` records and `gen` tags, build/model integration |
| D13 | Connection templates and 0.14 column stiffener parameters: template clean/replace/file/local, project `connTemplates` undo/save/read, end-plate fitting (plate width, bolt gauge, column stiffener width/clip) using the app section table and joint finder; endplate defaults gain `cstSides/cstT/cstWidth/cstClip/cstWeld`, `stiffFull`, `maxStiffClip` | `conn-templates.js`, `connections.js`, `model.js` | **landed in part** (FP14.detailcraft.11): `cc_detail::conn_templates`, model `add_template`/`remove_template`/`connTemplates` read, endplate defaults and cst helper functions; 2 tests from `test-detailcraft-cstiff.mjs`. Open: actually building the column flange stiffener plates/welds/problems in `connections.rs`/`build.rs` (needs plate outlines and build model support), the template dialog/panel |
| D5 | My objects folder tree (shared module): clean paths/names, tree, move/rename/drop/remove plans, search, still-empty | `myobjects/folders.js` | **landed** (FP14.detailcraft.5): `cc_detail::myobjects`, 1 test ported from `test-myobjects-folders.mjs`. Open: the My objects panel/client, keep-store, and the 0.14 connection column stiffeners/templates next |
| D6 | Shaped plates and cutting DXF: outline/bulge/arc geometry, area, outline of a part, DXF R12 cutting files | `plate.js`, `cutfile.js` | planned |
| D7 | Tapered built-up I-beam: `builtup.js` model pieces, clean, add/update/read | `builtup.js`, `plate.js`, `model.js` | planned |
| D11 | Shaped plates and cutting DXF: outline arcs/bulges, loop area/length/box, tessellation, clean/validate outline and cutouts, fit/rect/length axis, centroid/mirror, canonical plate signature, outlineOf; DXF R12 plateDxf and cutFiles | `plate.js`, `cutfile.js` | **landed** (FP14.detailcraft.9): `cc_detail::plate_shape` + `cc_detail::cutfile`, 2 tests from `test-detailcraft-fx852.mjs`. World placement (`plateFromWorld`, `worldLoops`, `worldCorners`, `rotationFor`) landed in FP14.detailcraft.17; open: model outline fields (add/update member, readModel version 3, marks/holes/weight/drawings/NC/IFC), the plate UI |
| D12 | RC section and ACI 318-19 checks: rect/perimeter bars, layers, strain compatibility, beta1/phi, beam flexure (singly/doubly), required As, beam shear, P–M interaction diagram and pmRatio, torsion threshold | `frame/rc-section.js`, `frame/rc-aci318.js` | **landed** (FP14.detailcraft.10): `cc_detail::rc::section` + `rc::aci318`, 2 tests ported from `tests/tools/frame/test-rc.mjs`. Open: `rc-design.js` frame member checks/slenderness, `frame-concrete`, the concrete forms/panel and model integration |
| D14 | Undo reporter (shared protocol) and My objects size text | `undo-report.js`, `myobjects/keep-store.js` (`sizeText`) | **landed** (FP14.detailcraft.12): `cc_detail::undo_report` (step ids, probe/run/undone/redone payloads) and `cc_detail::myobjects::size_text`, 1 test; the browser-side `undo-hook.js` glue and IndexedDB keep-store stay open |
| D15 | Column flange stiffeners in build: `columnStiffeners` plates with clipped outlines at beam flange levels, side selection, width/clip/weld/off/web problems, welds; `PlateDraft`/`Part` carry the optional outline and part weight uses the true outline area | `connections.js`, `build.js` | **landed** (FP14.detailcraft.13): `connections::column_stiffeners`, `PlateDraft::outline`, `Part::outline`, part weight via `plate_shape::outline_area`; 1 test from the stiffener section of `test-detailcraft-cstiff.mjs`. Open: model-member outlines/version 3 integration, drawings/NC/IFC of shaped parts and the stiffener UI rows |
| D17 | RC anchorage: ACI/EC2 development, hooked development, tension/compression laps, psiG/psiE/fctm/fbd/lbRqd, roundUp | `rc/anchorage.js` | **landed** (FP14.detailcraft.15): `cc_detail::rc::anchorage`, 1 test against node oracle values |
| D18 | ASCE 7 loads: approximate period, period used/Cu, seismic Cs, exponent k, ELF storey forces, floor load cases on rigid diaphragms (with accidental torsion), drift check, and windCase through floorCase | `frame/loads-asce7.js`, `frame/wind-asce7.js` (`windCase`) | **landed** (FP14.detailcraft.16): `cc_detail::loads_asce7` + `wind_asce7::wind_case`, 2 tests from `test-wind-seismic.mjs`. Open: `cleanLoads` and the frame solver/UI |
| D19 | Plate world placement: `rotationFor`, `worldLoops`, `worldCorners`, `plateFromWorld` (loops in space, normal, thickness, holes; outline/axis/fit/turn-over) | `plate.js` | **landed** (FP14.detailcraft.17): `cc_detail::plate_shape` additions, 1 test from node/hand values. Open: model outline integration |
| D20 | Tapered built-up beam geometry: `BUILTUP_DEFAULTS`, `cleanBuiltup`/`checked`, `builtupPlates` (web outline, bottom/top flanges, rotations), `builtupOf` on a state JSON | `builtup.js` | **landed in part** (FP14.detailcraft.18): `cc_detail::builtup` pure geometry/clean/read, 1 test against node oracle values. Open: model Tx `addBuiltup`/`updateBuiltup` + member outline/attach/weld/builtup/role/asmAs fields and version-3 files |
| D21 | RC welded mesh: sheet type clean, layer clean/drop, laying sheets at cover with laps/openings/removals/moves, marks (full/cut), order list/totals | `rc/mesh.js` | **landed** (FP14.detailcraft.19): `cc_detail::rc::mesh` (`cleanSheetType`, `cleanMesh`, `cleanMeshLayers`, `layMesh`, `assignMarks`, `meshList`), 1 test. meshWires 3D wire output landed in FP14.detailcraft.23; open: the mesh UI/model elements |
| D22 | RC loose bars (geometry part): bar size match, bends/classify/tidy, arcVertex, untrusted `cleanLoose` | `rc/loose.js` | **landed in part** (FP14.detailcraft.20): `cc_detail::rc::loose` helpers and clean, 1 test against node values. Open: IFC `readRebar` over the IFC call surface and `looseGroups`/model RC integration |
| D23 | Plate model integration and built-up beam edit path: member `outline`/`attach`/`weld`/`asmAs`/`role`/`builtup` fields in typed read, readModel shapeFields/checkMember shapeMember, version-3 output, add/update/remove cleanup, build Part outline/attach/asmAs and weight, marks asmAs family; Tx `add_builtup`/`update_builtup` | `model.js`, `build.js`, `marks.js`, `builtup.js` | **landed in part** (FP14.detailcraft.21): 2 new tests. Open: drawings/NC/IFC/clipboard shaped geometry, hole shifting on reshape, setAttach/copy-paste shape fields |
| D24 | Shape fields in clipboard and `setAttach`: paste remaps copied `attach` to the copied web (drops links/labels when target not copied), shaped outlines copy/paste; model `Tx::set_attach` | `clipboard.js`, `model.js` | **landed** (FP14.detailcraft.22): clipboard remap + `set_attach`, 1 test (built-up copy, assemblies, shaped outline copy). Open: drawings/NC/IFC for shapes, hole-shift edge cases |
| D25 | RC mesh wires: `meshWires` 3D wire end points with flip/direction/outer flag | `rc/mesh.js` | **landed** (FP14.detailcraft.23): `rc::mesh::mesh_wires`, test against node oracle |
| D26 | DSTV NC1 for shaped plates: true outer contour in AK with arc radii, inner cutouts in IK (clockwise) | `nc1.js` | **landed** (FP14.detailcraft.24): `cc-io-detail` `writeNc1` shaped-plate contours, 1 test. Open: drawings/IFC/clipboard shaped geometry |
| D27 | Supplier stock/lead-time engine: CSV read, supply file part clean/read/write, addSource ranking, check with units/ignore/critical, problemsOf | `lib-supply/supply.js` | **landed** (FP14.detailcraft.25): `cc_detail::supply`, 1 test against JS test core. Open: DetailCraft needs-of-cut-list (`needsOf`) and UI |
| D28 | Supplier needs from cut list/nest and model `supply` key: `needsOf` (bars, metres, kg from profile mass), `readModel` keeps cleaned `supply` only when present | `supply-ui.js`, `model.js` | **landed** (FP14.detailcraft.26): `supply::needs_of` + read_model supply key, extended test. Open: Supply tab UI/panel |
| D29 | Shaped plate shop drawing: true outline with tessellated arcs and inner loops, corner numbers, point table, hole marks and "Ø at X,Y", chained/overall dims including tapered left depth, area/cut note, title block | `shop.js` | **landed** (FP14.detailcraft.27): `shop::shaped_drawing`, 1 test (dims h1000/v200/v100, Outline points, 14.1 kg, hole position). Open: drawing sets/plan views of shaped parts |
| D30 | IFC shaped plate export: arbitrary closed profile (or WithVoids) from outline loops, straight edges as IfcPolyline or indexed polycurve with arc segments, extrusion at voff, true thickness | `ifc.js` | **landed** (FP14.detailcraft.28): `ifc_out` outline solid, 1 test (ARBITRARY/WITHVOIDS, indexed polycurve, arc/line indices). Open: clipboard previews/plan views of shaped parts |
| D31 | Shaped plate part marks by canonical shape (canonicalPlate over outline+holes: turned/flipped same mark, another outline differs) and hole-place invariance under outline refit | `marks.js`, `model.js` | **landed** (FP14.detailcraft.29): `marks::part_sig` outline branch, 1 test (4 plates: turned match, other outline differs, copy same; reshape moves line/profile and keeps hole world position). Open: clipboard previews/plan views of shapes |
| D32 | Timber/LGS framing panels (core): size tables, wall/floor/roof panel generation with openings/blocking/roof pairs, marks, cut list, nesting, panel problems, cleanPanelSpec/cleanFraming | `framing.js` | **landed in part** (FP14.detailcraft.30): `cc_detail::framing`, 1 test from the JS core. Open: SVG/PDF sheet, placePanel/placement, model integration |
| D33 | Framing panel SVG shop drawing and placed members: `panelSvg` (pieces/marks, roof rafters, openings, dims, escaped title) and `placePanel` (custom timber/LGS profiles + member specs by wall/floor/roof) | `framing.js` | **landed in part** (FP14.detailcraft.31): `framing::panel_svg`/`place_panel`, test extended. Open: panelPage/panelsPdf sheets and model/UI command wiring |
| D34 | RC loose-bar groups: `barOf` (table or Ø size), classify shape, dims/length, group by bar/shape/mark/host/dims/length; host/polys/ids/count | `rc-detail.js` | **landed** (FP14.detailcraft.32): `rc::loose::loose_groups` + `bar_of`, test against node oracle. Open: readRebar IFC reader, rcBuild/schedule/IFC wiring |
| D35 | Erection crane setup/capacity: SETUP/CRANE defaults, emptySetup, cleanChart (sort/cap/r≤500), capacityAt (farther row), cleanCrane, cleanSetup | `erection.js` | **landed in part** (FP14.detailcraft.33): `cc_detail::erection` setup/capacity, 1 test against node values. Open: picks/sequence/plan/problems/movieData |
| D36 | Foundation pressure/development core: SOIL_DEFAULTS, fcOf, toFootingAxes, pressureField (full contact + Newton biaxial lift-off with residual), developmentLength, hookDevelopment | `foundation.js` | **landed in part** (FP14.detailcraft.34): `cc_detail::foundation`, 1 test from JS test-foundation pressure/development assertions. settlement, pileGroup, retainingWall, punchSection and cleanLoad/cleanFoundation/cleanPileGroup/cleanWall landed in FP14.detailcraft.35; open: checkFooting checks (bearing/sliding/overturning/shear/punching/flexure/depth/combined), flexibleMat |
| D37 | Foundation settlement/pile groups/retaining walls/cleanFoundation: settlement (centre/corner), punchSection, pileGroup elastic reactions+checks, retainingWall Rankine checks, cleanLoad/cleanPileGroup/cleanWall/cleanFoundation | `foundation.js` | **landed in part** (FP14.detailcraft.35): `cc_detail::foundation`, test extended with test-foundation pile/wall/settlement/clean assertions. Open: checkFooting checks and flexibleMat |
| D38 | Foundation `checkFooting`: service bearing/liftoff/settlement/sliding/overturning, strength pressure, cut statics, flexure/min steel, one-way shear, development (straight/hook), depth, punching (interior/edge/corner) | `foundation.js` | **landed** (FP14.detailcraft.36): `foundation::check_footing`, `strip`/`contactShare`/`punching`, test from test-foundation assertions. Open: flexibleMat, combined/edge extra tests |
| D39 | Foundation model key + extra footing checks: `readModel` keeps cleaned `foundation` (soil/loads/mats/piles/walls); test additions for #6 flexure, thin punching fail, shallow depth fail, strength-loads note, edge punching note, settlement note, combined footing (qmax, hogging Mu, two punchings), reaction axes | `model.js`, `foundation.js` | **landed in part** (FP14.detailcraft.37): model foundation read + tests. Open: flexibleMat and remaining combined/edge detail |
| D40 | Frame design foundation: GRADES/DEFAULT_GRADE, gradeProps (EN thickness fy40), cleanNA/cleanSteelNA, cleanDesign (code/grade/overrides/na/defaults), shapeOf I record, utilRamp | `frame-design.js`, `frame-combos.js`, `frame-design-en.js` | **landed in part** (FP14.detailcraft.38): `cc_detail::frame_design`, 1 test. Open: checkFrame member/code checks, base weld checks, joint checks, DesignChecks UI |
| D8 | Units: the shared unit table (`convert`, `parse`, `format`, `byInsunits`), prefs and settings | `unit-table.js`, `unit-prefs.js`, `unit-settings.js` | planned |
| D10 | ASCE 7 wind, seismic values and combinations: Kz/Ke/Kzt/velocity pressure and storey forces, Fa/Fv/site values/systems/USGS parse, the design response spectrum, LRFD/ASD load combinations | `frame/wind-asce7.js`, `frame/seismic-asce7.js`, `frame/spectrum-asce7.js`, `frame/combos-asce7.js` | **landed** (FP14.detailcraft.8): `cc_detail::{wind_asce7,seismic_asce7,spectrum_asce7,frame_combos}`, 4 tests ported from `tests/tools/frame/test-wind-seismic.mjs`. Open: `windCase`/`floorCase`, `loads-asce7.js` (approxPeriod/elf/seismicCs/cleanLoads), the load panel and the frame solver | bar centre-line geometry/bends/hooks/cut lengths, setout rules, bar marks and schedule, lap placement/stagger/zones/marks | `rc/bars.js`, `rc/setout.js`, `rc/schedule.js`, `rc/laps.js` | **landed** (FP14.detailcraft.7): `cc_detail::rc::{bars,setout,schedule,laps}` with 3 tests (node-oracle values). Open: RC elements/mesh/sheets/loose/anchorage, rc-detail model integration, frame analysis and the RC panel |

Not started (remaining large slices): reinforced concrete and seismic/wind combinations (`app/rc/`, `rc-*.js`),
frame analysis and FEM (`app/fem/`, `app/frame/`), design/weld/joint checks (`analysis*.js`, `joint-check*.js`,
`frame-joint-en.js`), foundation checks (`foundation.js`), constructability (`constructability.js`), mitres
(`connections.js` mitre paths, `mitre-*.js`), steel stairGenerator (`steelstair/steelstair.js`), framing panels
(`framing.js`), erection movie (`erection*.js`), supplier stock (`lib-supply/supply.js`), reference pictures
(`reference*.js`), check against IDS (`app/ids/`), issues and revisions (`issues*.js`, `issuelog/`), follow in live
(`live-classroom.js`, `live-follow.js`, `live-presence.js`), my objects (`myobjects/`), split view
(`viewports-four.js`), USD (`app/usd/`), workspace/profile shell (`workspace-detailcraft.js`, `shell-mount.js`,
`undo-hook.js`, `undo-report.js`), unit prefs UI wiring, and the app's copies of shared modules.

## Rules for every slice

- The reference module is read as source; behaviour is pinned by ported tests before the Rust code lands (expected
  values from the JS module run under `node` where the JS test is not checked out).
- Commands follow the app's existing `detail.*` command-table convention in `studio/ui-egui/src/detailview.rs`
  (every user-visible behaviour has a command with params documentation, enabled reason and a test).
- No `unsafe`/`unwrap`/`panic`; Apache-2.0 headers; tests; keep the branch compiling. `docs/gaps.md`, `ROADMAP.md`,
  `CHANGELOG.md` and this plan are updated with each slice. One task id per commit (`FP14.detailcraft.<n>`), no
  trailers; commit as CadCraft <ddgconsultant@getcadcraft.com>.
- Build hygiene: use `CARGO_TARGET_DIR=/media/erkinalp/SteamLibrary/work/targets/detailcraft`, `CARGO_BUILD_JOBS=2`,
  `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`; on this host `cc-cad` crashes rustc at the workspace's
  `opt-level = 1`, so tests also set `CARGO_PROFILE_DEV_OPT_LEVEL=0`. Clear the failing crate's artifacts after a
  rustc crash before retrying.
