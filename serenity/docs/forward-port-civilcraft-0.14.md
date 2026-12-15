# Forward-porting CivilCraft to 0.12.1 and 0.14.0

Last updated 2026-12-14 · Change: plan written from the measured delta in `docs/other-apps-vs-js.md`.

Status: **in progress.** CivilCraft in this tree is complete at the 0.5 JavaScript level (`docs/gaps.md` item 4). The
JavaScript reference is `getcadcraft/civilcraft`, tag `civilcraft-v0.14.0` (and `civilcraft-v0.12.1` for the release
before it); the working copy is read-only at `/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/civilcraft`. The
release adds 532 code files (7.3 MB) and 78 English help topics on top of 0.5 (`docs/other-apps-vs-js.md`, CivilCraft).
The workspace version is already 0.14.0; this file tracks the app's own catch-up, one commit per task id
`FP14.civilcraft.<n>`.

What each slice does, as the other apps' forward-ports did: the reference module is read as source, its JS test is
ported first where one exists (with fixtures generated in code), the model and algorithms land in `cc-civil` (or
`cc-io-civil` for files), the behaviour becomes a `civil.*` command in `studio/ui-egui/src/civilview.rs` (or a script
op in `cc-civil::script_ops*` where the parity harness drives it), the words go into `assets/lang/civilcraft/en.json`
and `es-MX.json` (with the 0.14.0 release catalog where the commands need keys 0.5 did not have), the UI row into the
app's own `civil*.rs` modules, then `docs/gaps.md`, `ROADMAP.md` and `CHANGELOG.md`. Large survey coordinates stay
f64 through every new module (the view layer subtracts its origin as the 0.5 port already does).

## Slices

| # | Slice | 0.14.0 modules | State |
|---|---|---|---|
| C1 | **Units**: the shared unit table, unit prefs and Settings › Units | `unit-table.js`, `unit-prefs.js`, `unit-settings.js` (shared copies; `lib/units` canonical) | **landed in part** (FP14.civilcraft.3): `unit-table.js` and the pure `unit-prefs.js` model in `cc-civil`, `civil.units`, `unit.*` ops, 3 node-oracle tests; open: the Settings › Units dialog, the `<select>` helpers, stored prefs, `display-units.js` |
| C2 | **Building masses and zoning limits**: masses on a site, the ground under them, the mesh, the plan items; setbacks per lot line (mitred), sky plane, height cap, FAR, coverage; `sitelines/sitelines.js` `mitreInset` | `massing.js`, `zoning.js`, `sitelines/sitelines.js` | **landed in part** (FP14.civilcraft.1): model, algorithms, project file, commands, script ops, panel block, 6 ported tests; open: dialogs, plan drawing, 3D panels, grips, IFC |
| C3 | **Sun hours and solar arrays**: sun samples, terrain raster, world ray test, hours on ground and facades; ground PV arrays over terrain, the PV engine copies (`pv/`), the 3D panel mesh | `sunhours.js`, `sunhours-run.js`, `solar.js`, `solar-state.js`, `solar-run.js`, `pv/*` | planned |
| C4 | **Survey check and units on import**: level text, survey levels, survey checks, `units.js` import conversion | `survey.js`, `textin.js`, `units.js` | **landed in part** (FP14.civilcraft.2): `survey.js` (plain text, levels, surveyLevels, checkSurvey, toProblems, fileKey, remembered tag), `survey.*` ops, `civil.survey`, 4 node-oracle tests; open: the check and level points in the CAD linework dialog, remembered tag in UI prefs, `textin.js`, `units.js` |
| C5 | **GIS analysis, symbology and tables**: query text, statistics, measurement, select by query, buffer/overlay/dissolve/spatial join; colour classification; table fields, coerce, sort/filter, calculate, CSV | `gis-analysis.js`, `gis-poly.js`, `gis-symbology.js`, `gis-table.js` | planned |
| C6 | **Parking lots**: stall/aisle layout, accessible counts, drains and dish grading, schedule | `parking.js`, `parking-tables.js`, `parking-apply.js`, `landscape/parking-regions.js` | planned |
| C7 | **Point clouds and points**: E57, cloud types, point table, point groups, create points, design points | `e57.js`, `pointcloud.js`, `cloud-types.js`, `point-table.js`, `point-groups.js`, `point-create*.js`, `design-points*.js` | planned |
| C8 | **Terrain**: from contours, ground modifiers, terrain objects, template shapes, terrain filters, edit surface, volumes between surfaces, extra surfaces, terrains, merge and clip, model cut, gridding additions | `terrains.js`, `ground-surface.js`, `terrain-objects.js`, `terrain-regions.js`, `terrain-filters.js`, `surface-edit.js`, `surface-volume.js`, `extra-surfaces.js`, `surface-merge.js`, `model-cut.js`, `gridding.js` additions, `contour-smooth.js`, `terrain-objects.js`, `terrains.js`, `surface-volume.js`, `surface-merge.js`, UI panels | **landed in part** (FP14.civilcraft.7–.12, .14–.29): `ground-surface.js` (contours, checks, simplification, placement, flat-triangle fix, builder with thinning, `groundFromContours`), `surface.flatFix` in `eg()`, `ground.*` ops, `civil.ground`, 3 node-oracle tests; `terrain-filters.js` and `terrain-regions.js` with feature tags/construction, project `terrainFilters`, `civil.terrainfilter`, `tf.*`/`treg.*` ops, 3 tests (FP14.civilcraft.8); `surface-edit.js` with `surface.edits` and report `edits`, `civil.surfaceedit`, `se.*` ops, 3 tests (FP14.civilcraft.9); `extra-surfaces.js` with project `surfaces`/`xtins`, `civil.extrasurface`, 3 tests (FP14.civilcraft.10); `terrain-section.js` and `platform.js` (free sections, depth map/classes, spot levels, plane/ramp pads, CSV/SVG), `civil.platform`, `ts.*`/`plat.*` ops, 4 tests (FP14.civilcraft.11); `terrains.js` core (data, buildTerrain, clipRuns, clean, file terrains/proposedFrom), feature stroke/flatten, `terrain_objects` cleanObjects/joinParts, `civil.terrains`, `tn.*` ops, 3 tests (FP14.civilcraft.12); `surface-volume.js` (triangle-prism and grid-cell volumes, outlines, shrink / swell, depth bands, CSV, project `volSurfaces`, `civil.volsurface`, `vs.*` ops, 11 tests) (FP14.civilcraft.28); `surface-merge.js` pure part (cleanMerge, orderOf / sortItems, clipsFor, splitRuns / keyhole / crossings, edgesNoWalls, owned / visibleRuns / clipBreaklines, cleanAreaGrid / AREA_METHODS), `sm.*` ops, 7 tests (FP14.civilcraft.29). Open: `ground-ui.js` and the platform / sides dialogs and the side wall plan / 3D solids, `terrains.js` and `terrain-objects.js` UI panels, `surface-merge.js`'s `clipPatch` and its grading / project integration (merge order and clip boundaries in `mergeItems`, ownership in `volumes`, `markShown`), the rest of `model-cut.js` (`modelCut`, SVG, `sectionBands`) and its command, `gridding.js`, `feature-templates.js` (with the `templates.js` it needs), `contour-smooth.js`'s project display / DXF index export, UI panels |
| C9 | **Corridors and roads**: corridor templates, station-offset input, offset alignments, corridor objects, intersections and curb returns, junction corners | `templates.js`, `point-controls.js`, `offset-alignment.js`, `corridor-objects.js`, `intersection.js`, `junction.js`, `junction-corner.js`, `route.js` | planned |
| C10 | **Railway**: rail settings, standards, cant plans, track shape and quantities, checks, turnouts, clearance | `rail.js`, `rail-standard.js`, `rail-clearance.js`, `rail-checks.js`, `rail-turnouts.js`, `rail-ui.js` | planned |
| C11 | **Swept paths**: vehicles, steady radii, forward/reverse simulation, envelopes and grid, alignment paths | `swept.js`, `swept-envelope.js` | planned |
| C12 | **Water and utilities**: river hydraulics (steady, unsteady, structures), sanitary design, storm drainage additions, water mains, waterworks, utility networks, underground cables, irrigation, erosion control, detention, inlets | `river*.js`, `sewer*.js`, `water*.js`, `rain*.js`, `utilnet.js`, `detention.js`, `erosion.js`, `inlet.js`, `water-objects.js` | planned |
| C13 | **Environment**: climate futures, environment mount, wind, site context, address to site, basemap additions | `climate/*`, `envir/*`, `envir-mount.js`, `wind/*`, `site-context.js`, `site-sources.js` | planned |
| C14 | **Landscape and site design**: planting, plants, beds, hedges, landscape grading and sections, sheets, hardscape, fences, freeform objects, objects from lines, house platforms, building masses UI | `landscape/*`, `fence/*`, `planting` and plant modules, `freeform*.js`, `objects-from-lines` modules, `platform*.js` | planned |
| C15 | **Power lines**: checks, library, outputs, study file, overhead line, sag and tension | `powerline/*`, `overhead-line*.js`, `sag-tension*.js` | planned |
| C16 | **Data**: IFC in/out (`ifc/*`), check against IDS (`ids/*`), issues, worksheets, USD (`usd/*`), feature groups and point controls, site link, drawing | `ifc/*`, `ids/*`, `issues.js`, `worksheet/*`, `usd/*`, `feature-groups*.js`, `point-controls*.js`, `sitelink*.js`, `drawing*.js` | planned |
| C17 | **Shared shell copies**: my-objects, split view, undo hook/report, shell mount, live classroom/follow/presence, workspace, viewports | `myobjects/*`, `split-menu.js`, `split-view` copies, `undo-hook.js`, `undo-report.js`, `shell-mount*.js`, `live-*.js`, `workspace-civilcraft.js`, `viewports-civilcraft.js` | planned |
| C18 | **0.14.0 additions**: those listed in `docs/other-apps-vs-js.md` for CivilCraft 0.12.1 → 0.14.0 | `eras*`, `gridding` additions, `survey` additions, `live-state`, `worksheet`, `usd-civilcraft.js` and the rest | planned |

## Rules

- The rules of `docs/forward-port-0.12.1.md` and `docs/forward-port-0.14.0.md` hold: read the reference module as
  source, pin behaviour with ported tests before the Rust lands, every command has `params` documentation, an `enabled`
  reason and a test, no unwrap/panic/unsafe, Apache-2.0 headers, and shared core files only where unavoidable (each
  such change is named in the slice's commit and the final report).
- One commit per task id `FP14.civilcraft.<n>`, made as `CadCraft <ddgconsultant@getcadcraft.com>`, no trailers.
- Build/test only the touched crates with `CARGO_TARGET_DIR=/media/erkinalp/SteamLibrary/work/targets/civilcraft
  CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`; after a rustc crash clear that crate's artifacts
  before retrying.
