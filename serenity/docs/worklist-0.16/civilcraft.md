# CivilCraft gap worklist — JS 0.16.0 vs Rust main bd6d3027

Hand-checked from the automated function-name measurement (`gap016/out-civilcraft-016.json`).
Scope: top 30 non-UI modules by `unmatched_lines` + every module with >=500 unmatched lines (11 more; 41 modules, 18,417 unmatched lines inspected).

## Summary

- **Inspected modules:** 41 — 18,417 unmatched lines (measure is name-matching only).
- **Genuine remaining JS logic:** ~**5,377 lines** in 21 modules.
- **Slices at ~400 lines:** **22** (1 per module, landxml = 2).
- **ABSENT (17 engine modules, 4,032 ln):** geotech, eg-agent, ifc-civil, ifc-civil-model, ifc-civil-corridors, ifc-native, erosion, detention, river, river-solve, river-structures, measure-tools, drawing-arcs, featureline-pi, site3d-landscape, parcel-styles, asbuilt.
- **PARTIAL (4):** landxml (~700), parcels (~330), civil-agent (~185), site3d (~130).
- **UI / shell (20):** browser UI bindings replaced by egui, or shared shell modules tracked outside CivilCraft (host, addons, hosted-client, open-async, live-classroom) → 0.

### Name-matching corrections found by hand

- **False gap (digit-suffix snake_case bug):** `buildSite3D` → measure looked for `build_site3_d`, Rust has `build_site3d` in `apps/civilcraft/civil/src/site3d.rs`. site3d is largely ported, not a 212-line gap.
- **False matched lines (generic-name collisions):** the measurement's `rust_files` are mostly bimcraft/cadcraft functions (`check`, `run`, `esc`, `layerOf`, `clamp`, `niceStep`, `FILL`, `box`). E.g. geotech's 64 'matched' lines are collisions; its full JS logic is 440 lines, not 376.
- **Big `install*/mount*/create*` module wrappers:** 20 of 41 modules are dominated by one function (table below). Most are UI bindings moved out of `init()` (0.10/0.11 PERF.71) and are replaced wholesale by egui, not gaps.
- **`writeLandXmlChunks` (191 ln)** is the streaming rewrite of `writeLandXml`, whose content is ported as `write_land_xml`; only the new feature blocks in it (PlanFeatures, spirals/cant) are genuine.

## Worklist

| module | unmatched | class | evidence (Rust) | feature / missing | est. lines | slices |
|---|---:|---|---|---|---:|---:|
| landxml | 850 | PARTIAL | Rust `apps/civilcraft/io-civil/src/landxml.rs` (992 ln): `read_land_xml`, `write_land_xml`, `scale_import`, `tangents_meet`; writes CRS/CoordinateSystem; reader notes spirals skipped and skips Parcels/PlanFeatures/Roadways/GradeModel/Survey. | Missing: coordinate-geometry rounding-fit cluster `fitRoundedCoordGeom`/`readCoordGeom`/`coordGeom*` (~624 ln, new writer-rounding feature); spiral/cant writing `cantXml`+`csSpirals`+`SPI_*` (0.7.1 71.26 / CV.1 ~38 ln); `PlanFeatures` write (0.6 WL.24 ~30 ln) and read. `writeLandXmlChunks` 191 is the streaming rewrite of `writeLandXml` (content ported under `write_land_xml`) — not counted wholesale. | 700 | 2 |
| files-ui | 456 | UI | Single function `mountFiles(ctx)` (456 ln) = page's 19 file open/save/import bindings (0.10 PERF.71 moved out of init). DOM/file-picker glue; logic lives in `landxml.js`, `project.js`, `open-async.js`. Rust: `studio/ui-egui/src/civilimport.rs`, `civilexport.rs`, `civildialogs.rs`. | Browser file bindings replaced by egui import/export. | 0 | 0 |
| geotech | 376 | ABSENT | No geotech in Rust: no `bishop`, `search_slip`, `clean_boring`, `boring_svg`, `section_profile`, `spt_correct`, `settlement` anywhere in apps/civilcraft, studio or lib. The 64 'matched' lines are generic-name collisions (`layerOf`, `clamp`, `esc`, `niceStep`, `FILL`). | Geotechnical suite (0.8 EG.9): USCS soils, boring logs (clean/SVG/plan/profile), SPT corrections, slope stability (Bishop simplified + ordinary slices, critical-circle search), settlement (immediate/consolidation/time). Full JS logic is 440 ln. | 376 | 1 |
| parcels | 338 | PARTIAL | Rust `apps/civilcraft/civil/src/parcels.rs` (613 ln): `clean_parcel`, `parse_angle`/`parse_bearing`/`parse_calls`, `run_calls`, `courses`, `parcel_area`, `parcel_labels`, `legal_description`, `arc_of`. No `right_of_way`, no members, no corner editing. | Missing: `rightOfWay` strip along alignment (110 ln), `joinRings`/`joinParcels` (52), member handling (`cleanMembers`, `memberLines`, `takeApart`, `cutEdge`, `splitAt`), corner edit (`addCorner`/`removeCorner`/`removeSide`/`flattenOutline`/`nearestCorner`), `renumberPlan`/`prefixInUse`/`namesAfter`, label widening. Dominated by `rightOfWay` (110 ln). | 330 | 1 |
| eg-agent | 323 | ABSENT | No Rust occurrence of any tool it defines (`rain_run`, `earthwork_run`, `pad_level_set`, `route_find`, `route_alignment_add`, `pad_create`, `corridor_create`, `alignment_radius_set`, `pond_list`, `pond_run`, `pond_save`, `site_find`, `progress_check`). Rust `civil_agent.rs` has only the 5 round-1 tools. | Round-2 AI/MCP tools (0.8 EG.69/70/71/63/12/39). Single function `egTools` = 323 of 327 ln. Needs backing `earthwork.js`, `route.js`, `detention.js`, `progress.js`, `site-sources.js` (also not in target list). | 323 | 1 |
| open-async | 311 | UI | Browser Worker plumbing (0.11 PERF.33) for opening large projects off the page: `startWorker` (155), `jobs`, `readLandXmlListsAsync`, `buildSurfaceAsync`, `primeSurface`, `parseProjectAsync`. Rust crate has no Worker; opens are native (`studio/ui-egui/src/civilimport.rs`); the arithmetic modules it calls (`tin.js`, `project.js`, `contour-smooth.js`) are ported. | Browser page-responsiveness mechanism, not domain logic; no native counterpart needed. | 0 | 0 |
| ifc-civil-model | 310 | ABSENT | No IFC export for CivilCraft in Rust (grep for `civilIfcModel`/`ifc-civil`/civil IFC in apps/civilcraft, lib, studio: none). BimCraft has only `carbon_ifc.rs`/`daylight_ifc.rs`. | IFC export model gatherer (0.7.1 71.24): segments, corridors, track/course solids, walls, plants, mesh surfaces, predefined types. | 310 | 1 |
| pick-ui | 294 | UI | Single function `mountPick(ctx)` (294 ln) = page's 15 pointer/snap pick bindings using `snap.js`. DOM events. Rust: `studio/ui-egui/src/civiltools.rs`, `civilplan.rs`; snap logic in `apps/civilcraft/civil/src/`. | Browser pointer binding replaced by egui. | 0 | 0 |
| geo-ui | 292 | UI | `createGeo` (285 ln) = generic DOM form windows (geotechnical, roads, survey adjustment, open pits, radio links, rail) over `geo-run.js`; `FORMS` table is UI schema. | Browser windows replaced by egui; backend `geo-run.js` is a separate module (174 unmatched, below top-30 cutoff) with no obvious egui geo window found — see uncertainties. | 0 | 0 |
| erosion | 270 | ABSENT | No erosion/sediment-control code in Rust (no `cleanErosion`, `measureErosion`, `erosionSchedule`, `linePattern`, `areaFill` in apps/civilcraft/studio/lib). | Erosion & sediment control measures (0.14 MW.139): kinds, records, quantities, plan/3D drawing, schedule. | 270 | 1 |
| civil-agent | 253 | PARTIAL | Rust `apps/civilcraft/civil/src/civil_agent.rs` (354 ln) implements 5 tools: `site_describe`, `points_list`, `surface_elevation`, `alignment_station`, `points_select`. JS file has 13 tools. | Missing 8 tools (0.7 AS.3): `parcels_list`, `surface_volume`, `profile_sample`, `points_add`, `landxml_export`, `usd_export`, `project_save`, `dwg_export`; plus `landXmlOf`, `civilRollback`, rollback-preview/dry-run hooks. Dominated by `moreTools` (142) and `civilTools` (94, partly ported). | 185 | 1 |
| site3d-landscape | 230 | ABSENT | No landscape 3D module in Rust; `site3d.rs` `SiteInput` has no `landscape`, roads, hardscape or plants (grep `landscape|plant|roadMesh|hardMesh` → none). | 0.7.1 71.19 3D road body from corridor sections, hardscape meshes, plant instances/protos, pick instances. | 230 | 1 |
| ifc-civil-corridors | 224 | ABSENT | Single function `writeIfcCorridors` (224 ln) = one of `writeCivilIfc`'s per-feature writers; entire IFC civil export absent from Rust. | IFC corridor entities (carriageway/pavement/shoulder/rail/ballast, cut/fill, sidewalk, terrain, vegetation). One function. | 224 | 1 |
| river-structures | 221 | ABSENT | No river hydraulics in Rust (no `solveStructures`, `culvertHeadwater`, `barrel`, `bridgeUpstream`, `solveNetwork`). `water.rs`/`rain.rs` are pipe networks and rainfall, unrelated. | 0.8 SU.957 culverts, bridges, junctions, network solve. | 221 | 1 |
| measure-tools | 219 | ABSENT | No measure/label tools in Rust (no `twoPoint`, `cleanLabels`, `labelLines`, `segmentOf`, `stationOffset` in measure context; only an unrelated `station_offset` in alignment). | 0.12 SU.2032 two-point 3D measure, station/offset/elevation along any line, plan label records and rendering. | 219 | 1 |
| river-solve | 216 | ABSENT | No steady 1D water-surface-profile solver in Rust (no `hydraulics`, `runSuper`, `runSub`, `brent`, `criticalWs`, `normalWs`). | 0.8 SU.957 standard-step method: supercritical/subcritical/mixed profiles, critical/normal depth, losses, Brent solver. | 216 | 1 |
| drawing-arcs | 215 | ABSENT | No arc-construction geometry in Rust (no `applyFillet`, `trimElement`, `arcFromStartEndRadius`, `tangentArcBy`, `conicPolyline`, `centers` in civil). CadCraft engine has its own generic `fillet`/`touch`, unrelated. | 0.15 FX.1075 Drawing tab geometry: tangent arc, fillet between elements, circle by radius/2/3 points, conics, trim. Companion `drawing.js` also has no Rust counterpart. | 215 | 1 |
| ifc-native | 215 | ABSENT | No native IFC+JSON pair writer/reconciler in Rust (no `productHashes`, `writePair`, `entityNumbers`, `reconcile`, `readNative`). | 0.7.1 71.27 paired `.ifc` + `.civilcraft.json` save: SHA-256 entity/JSON hashes, gzip+base64 embed, reconcile/diff. | 215 | 1 |
| featureline-pi | 212 | ABSENT | No PI-based tangent-curve editing for feature lines in Rust (no `fromNodes`, `makeTangent`, `toNodes`, `setPiRadius`, `radiusThrough`). | 0.12 SU.2168 control-polygon PI editing: nodes<->vertices, tangent curve creation, radius constraints, broken-back detection. | 212 | 1 |
| hosted-client | 212 | UI | Shared Studio shell module (`hosted-client.mjs`, 0.8 AC.3, docs/AI-CONNECT-HOSTED-SPEC.md §6): outbound WebSocket relay connector. Not CivilCraft domain logic; Rust Studio has `studio/mcp`, `studio/live/ws.rs` but no hosted-relay client. | Studio shell/host connector — route to shell track, not CivilCraft. | 0 | 0 |
| site3d | 212 | PARTIAL | Rust `apps/civilcraft/civil/src/site3d.rs` (1945 ln) has `build_site3d` (digit-suffix name false negative vs JS `buildSite3D`), `site_input`, `pick_site`, `surface_mesh`, `cylinder`, `declutter_labels`, `surface_edges`, `clip_z`, `bbox_of`, `surface_hit`, `site_origin`, `drape_uvs`, `band_levels`, `rgb`; smooth surface normals inline in `surface_mesh`. | Missing the 0.7.1+ scene content: road/hardscape/plant instances (`site3d-landscape`), creased normals + cut-fill meshes (`creaseNormals`, `cutFillFor`, `cutFillForPair`), `meshBuilder`, railway `box` solids, new `buildSite3D` branches. Estimate ~130 of 212 unmatched. | 130 | 1 |
| ifc-civil | 211 | ABSENT | No CivilCraft IFC writer in Rust (no `writeCivilIfc`, schema-driven STEP writer for IFC2X3/4/4X3). `writeCivilIfc` = 198 ln, `fileOrigin` 13. | 0.7.1 71.24 whole-project IFC export through cc-ifc schema table. | 211 | 1 |
| river | 211 | ABSENT | No 1D river model in Rust (no `cleanRiver`, `cleanSection`, `sectionFromLine`, `cleanStructures`, `setReachLengths`, `nZonesFor`, `flowAt`). | 0.8 SU.957 river centreline, cross sections, zones, levees/ineffective areas, structures data model. | 211 | 1 |
| asbuilt | 210 | ABSENT | No as-built check in Rust (no `asBuiltSheets`, `checkDrain`, `checkString`, `placedPipes`, `checkSurface`, `asBuiltCsv`). | As-built check: surveyed vs design levels/offsets against tolerances, drain/pipe fall checks, CSV and sheets. | 210 | 1 |
| platform-ui | 209 | UI | `createPlatform` (209 ln) = DOM/cmd UI for cut-fill map, Free section, Ramp/sloped pad; numbers in `platform.js` which IS ported (`apps/civilcraft/civil/src/platform.rs`). Rust egui: `studio/ui-egui/src/civilplatform.rs`. | Browser UI replaced by egui. | 0 | 0 |
| drainage-ui | 198 | UI | `createDrainage` (198 ln) = Properties blocks, catchment tool, picking, plan overlay; numbers in `hydro.js`, ported to `apps/civilcraft/civil/src/hydro.rs`. Rust egui: `studio/ui-egui/src/civildrain.rs` (references hydro.js). | Browser UI replaced by egui. | 0 | 0 |
| detention | 189 | ABSENT | No detention ponds in Rust (no `scsHydrograph`, `stageStorage`, `deviceFlow`, `routePond`, `runPond`, `cleanPond`, `sizeOrifice`). | 0.8 EG.12: SCS/rational hydrographs, stage-storage, outlet structures, Modified Puls routing, checks. | 189 | 1 |
| plan-tables-ui | 189 | UI | Single function `createPlanTables` (189 ln) = Add dialog, click placement, scene items, picking, Properties, drag; records/layout live in `plan-tables.js`. | Browser UI; no egui plan-tables module found (companion logic `plan-tables.js` also has no Rust counterpart) — see uncertainties. | 0 | 0 |
| parcel-styles | 180 | ABSENT | No parcel styles/fills/hatching in Rust (no `cleanStyle`, `hatchSegments`, `paintStyled`, `styledParcels`, `parcelItems`, `PATTERN_RULES`). | 0.15 parcel styles: fill/hatch pattern with angle/spacing, line/label settings, ACI/true colour, scene items and swatches. | 180 | 1 |
| solar-ui | 175 | UI | `createSolar` (175 ln) = DOM Solar arrays window (0.8 EG.15); numbers in `solar.js`, partly ported (`apps/civilcraft/civil/src/solar.rs`, `pv*.rs`). No egui Solar window found (only help text). | Browser UI; egui witness missing — see uncertainties. | 0 | 0 |
| addons | 1874 | UI | Shared shell add-on loader (all apps, byte-identical copy, docs/ADDONS-SPEC.md); DOM/host heavy. `ownDataHost` (1475) + `liveHost` 77 + `checkManifest` 75 + `linkPackage` 64. No Rust add-on loader found (ccbundle handling in `studio/ui-egui/src/lib.rs:996` is unrelated). | Shell add-on subsystem (not CivilCraft logic) — route to shell track. | 0 | 0 |
| drawing-ui | 705 | UI | Single function `createDrawing` (703 ln) = 0.14 FX.958 Drawing tab (five tools, move/copy/rotate/offset, trace); geometry is `drawing.js` (no Rust counterpart). No egui Drawing-tab module found. | Browser UI; egui counterpart missing — see uncertainties. | 0 | 0 |
| eg-ui | 552 | UI | Single function `createEg` (552 ln) = round-2 site-tool windows (rain, earthwork balancer, best route, address to site, detention ponds, progress); backends `earthwork.js`/`route.js`/`detention.js`/`progress.js`/`site-sources.js`. No egui counterpart found. | Browser UI; backends also unported (detention is in this worklist; earthwork/route/progress/site-sources below top-30) — see uncertainties. | 0 | 0 |
| features-ui | 532 | UI | `createFeatures` (530 ln) = feature-line drawing, Properties, plan linework, selection labels (0.4 V14). Rust egui: `studio/ui-egui/src/civiltools.rs` and `civilprops.rs` reference `features-ui.js`; feature-line logic ported (`featureline.rs`). | Browser UI replaced by egui. | 0 | 0 |
| host | 2854 | UI | Shared host adapter (all apps, 0.4 W.2): browser/desktop file access, control relay, MCP dispatcher, recent files, assistants UI. Rust Studio replaces this layer: `studio/mcp/src/{rpc,http,headless}.rs`, `studio/cadcraft/src/control.rs` (control port, thread spawn), `studio/ui-egui/src/hub.rs` + `recent.json` in `studio/cadcraft/src/main.rs`. Dominated by `createControlRelay` 444, `makeControl` 426, `createDispatcher` 260, `mountRecent` 245. | Shell host layer (not CivilCraft domain logic) — route to shell track. | 0 | 0 |
| live-classroom | 583 | UI | Shared Studio Live classroom (0.9 ED.3, byte-identical copy; `attachClassroom` 450, `mountUi` 126). Ported in Rust: `studio/live/src/classroom.rs` (152 ln) + `apps/markupcraft/markup/src/live_classroom.rs`, `apps/takeoffcraft/takeoff/src/live_classroom.rs`. | Shared Studio Live UI feature; ported on the Rust side. | 0 | 0 |
| parcels-ui | 577 | UI | Single function `createParcels` (577 ln) = Properties Parcels block, Parcel tool finish, deed-calls dialog, ROW panel, labels; logic in `parcels.js` (partly ported). Rust egui references parcels-ui.js: `civildialogs.rs`, `civilmore.rs`, `civilprops.rs`, `civiltools.rs`. | Browser UI replaced by egui. | 0 | 0 |
| props-ui | 794 | UI | Single function `mountProps` (794 ln) = page's 20 Properties bindings (0.10 PERF.71, no behaviour change); DOM blocks. Rust egui: `studio/ui-egui/src/civilpropedit.rs`, `civilprops.rs`. | Browser UI replaced by egui. | 0 | 0 |
| templates-ui | 681 | UI | `createTemplates` (674 ln) = corridor-template dialogs and Properties blocks (0.9 SU.1110 + WB.6); numbers in `templates.js`/`corridor.js`, ported (`templates.rs`, `corridor.rs`). Rust egui: `studio/ui-egui/src/civiltemplates.rs`, `civilview.rs` (references templates-ui.js). | Browser UI replaced by egui. | 0 | 0 |
| terrains-ui | 523 | UI | Single function `createTerrains` (523 ln) = Terrains explorer (0.12 SU.2115) panel/overlay; logic in `terrains.js`, ported (`terrains.rs`). Rust egui: `studio/ui-egui/src/civilterrains.rs`, `civilterrain.rs`. | Browser UI replaced by egui. | 0 | 0 |
| viewcube | 721 | UI | Shared DOM/SVG view cube + axis icon (byte-identical copy across apps; `mountViewCube` 452 + `mountAxisIcon` 54). Rust has `apps/partcraft/part/src/viewcube.rs`, `apps/modelcraft/m3d-tools/src/viewcube_camera.rs`, `studio/ui-egui/src/cad3dtab.rs`/`view3d.rs`. | Shared 3D UI widget; replaced in Rust. | 0 | 0 |

## Slices

Total **5,377 genuine lines → 22 slices** at ~400 lines/slice:

1. **landxml (2 slices, ~700 ln)** — slice A: `CoordGeom` rounding-fit writer/reader cluster (~624 ln: `fitRoundedCoordGeom`, `readCoordGeom`, `coordGeom*`, `refine*`); slice B: spiral/cant writing (~38) + `PlanFeatures` write/read (~38).
2. **geotech** — ~376 ln
3. **parcels** — ~330 ln
4. **eg-agent** — ~323 ln
5. **ifc-civil-model** — ~310 ln
6. **erosion** — ~270 ln
7. **site3d-landscape** — ~230 ln
8. **ifc-civil-corridors** — ~224 ln
9. **river-structures** — ~221 ln
10. **measure-tools** — ~219 ln
11. **river-solve** — ~216 ln
12. **drawing-arcs** — ~215 ln
13. **ifc-native** — ~215 ln
14. **featureline-pi** — ~212 ln
15. **ifc-civil** — ~211 ln
16. **river** — ~211 ln
17. **asbuilt** — ~210 ln
18. **detention** — ~189 ln
19. **civil-agent** — ~185 ln
20. **parcel-styles** — ~180 ln
21. **site3d** — ~130 ln

## Modules dominated by a single `install*/mount*/create*/write*` function

| module | function | lines | share of module | class |
|---|---|---:|---:|---|
| host | `createControlRelay` | 444 | 16% | UI |
| host | `makeControl` | 426 | 15% | UI |
| addons | `ownDataHost` | 1475 | 79% | UI |
| viewcube | `mountViewCube` | 452 | 54% | UI |
| files-ui | `mountFiles` | 456 | 100% | UI |
| pick-ui | `mountPick` | 294 | 100% | UI |
| geo-ui | `createGeo` | 285 | 97% | UI |
| drawing-ui | `createDrawing` | 703 | 100% | UI |
| eg-ui | `createEg` | 552 | 100% | UI |
| features-ui | `createFeatures` | 530 | 100% | UI |
| parcels-ui | `createParcels` | 577 | 100% | UI |
| props-ui | `mountProps` | 794 | 100% | UI |
| templates-ui | `createTemplates` | 674 | 99% | UI |
| terrains-ui | `createTerrains` | 523 | 100% | UI |
| solar-ui | `createSolar` | 175 | 100% | UI |
| platform-ui | `createPlatform` | 209 | 99% | UI |
| drainage-ui | `createDrainage` | 198 | 99% | UI |
| plan-tables-ui | `createPlanTables` | 189 | 100% | UI |
| live-classroom | `attachClassroom` | 450 | 71% | UI |
| eg-agent | `egTools` | 323 | 99% | ABSENT |
| ifc-civil | `writeCivilIfc` | 198 | 92% | ABSENT |
| ifc-civil-corridors | `writeIfcCorridors` | 224 | 100% | ABSENT |
| ifc-civil-model | `civilIfcModel` | 113 | 30% | ABSENT |
| landxml | `writeLandXmlChunks` | 191 | 16% | PARTIAL (streaming rewrite of ported write) |
| parcels | `rightOfWay` | 110 | 20% | PARTIAL |
| civil-agent | `moreTools` | 142 | 54% | PARTIAL |
| open-async | `startWorker` | 155 | 46% | UI |

## Biggest uncertainties

1. **UI modules with no visible egui counterpart** — `drawing-ui`, `eg-ui`, `geo-ui`, `plan-tables-ui`, `solar-ui` (and `viewcube`'s shared role) are classified UI → 0, but no matching egui module was found for drawing/geo/plan-tables/solar. Their backend modules (`drawing.js`, `geo-run.js`, `plan-tables.js`, `earthwork.js`, `route.js`, `progress.js`, `site-sources.js`) also have no Rust counterpart yet some fall below the top-30 cutoff. If UI parity is in scope, these are real (UI + backend) work hidden by the UI class.
2. **ABSENT estimate convention** — estimates use `unmatched_lines`; for modules with false-positive name matches (notably geotech 376 of 440) this understates true work by the collision lines. Counting full logic lines would raise ABSENT by ~64 (geotech) plus smaller collisions elsewhere.
3. **landxml attribution** — the exact split of `writeLandXmlChunks` between ported content and the new PlanFeatures/spiral/cant blocks is estimated from source structure, not measured; ~±30 lines. The coord-geom rounding fit (~624) is one coherent feature and could be sliced differently.
4. **site3d estimate (~130 of 212)** — `build_site3d` exists at 1945 lines; the estimate assumes the new road/hardscape/plant/track/cut-fill branches are the only missing parts. If Rust site3d predates more scene content, the gap is larger.
5. **Shell modules** — `host` (2854), `addons` (1874), `hosted-client` (212), `live-classroom` (583) make up 5,523 inspected unmatched lines (30%) and are treated as shell/UI (0). If the Rust egui shell has no add-on loader or hosted relay at all, those are genuine shell-track gaps, not CivilCraft logic.

