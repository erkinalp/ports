# Changelog

This repository is the Rust port of CadCraft: the same applications, the same file formats, the same words, for the
desktop, the browser and SerenityOS. Entries below follow the milestones in `ROADMAP.md`; the reference for every
behaviour is the CadCraft JavaScript application this port derives from.

## Attribution

The features under "0.12.1 forward-port" are ported from **CadCraft 0.12.1** — `github.com/getcadcraft/cadcraft`, tag
`cadcraft-v0.12.1` (published 2026-11-30), Apache-2.0 — the JavaScript application this repository is the Rust port of.
Its modules (`app/*.js`), its own test suite (`tests/bin/test-cadcraft.mjs`) and its `lang/en.json` catalogue are the
specification each slice was written against, and several were run under `node` to pin the exact behaviour. The
`layerstate.*`, `layerfilter.*`, `xdata.*`, `page setup`/`plotstyle.*`, `blockparams.*`/`expr.*` and the other 0.12.1-only
strings in `assets/lang/cadcraft/0.12.1/en.json` come from that release's catalogue (see `ASSETS.md`).

The CivilCraft catch-up features are ported from **CivilCraft 0.14.0** — `github.com/getcadcraft/civilcraft`, tag
`civilcraft-v0.14.0`, Apache-2.0 — its `app/*.js` modules, its own `tests/bin/test-civilcraft-*.mjs` tests and its
`app/lang/{en,es-MX}.json` catalogs. The strings it adds to 0.5 are in `assets/lang/civilcraft/0.14.0/` (see
`ASSETS.md`).

The features under "0.14.0 forward-port" are ported in the same way from **CadCraft 0.14.0** — the same repository, tag
`cadcraft-v0.14.0` (published 2026-12-11), Apache-2.0. The strings that release added are in
`assets/lang/cadcraft/0.14.0/en.json` (see `ASSETS.md`); where that release's own tests had no case for a command, the
expected values in this repository's tests come from running the release's modules under `node` on the same input.

The features under "0.14.2 forward-port" are ported in the same way from **CadCraft 0.14.2** — the same repository, tag
`cadcraft-v0.14.2` (published 2026-12-13), Apache-2.0 — and its shared shell (`devshell/site/` at the same tag). The
strings that release added are in `assets/lang/cadcraft/0.14.2/en.json` (see `ASSETS.md`).

The rest of the port follows CadCraft 0.5 (the build this fork started from), and the applications, names and marks are
CadCraft's own. Third-party code and assets are listed in `THIRD_PARTY.md` and `ASSETS.md` respectively.

## 2026-12-14 — CivilCraft against its 0.12.1 and 0.14.0 JavaScript

- **Best-route dialog model** (`FP14.civilcraft.70`): ui_state / ui_points / ui_options / ui_run (status, summary, points,
  profile, CSV) / failure keys / ui_alignment_pis / ui_ends_from_tool for eg-ui's best route window; 3 tests; the UI
  compile check still hits the host's rustc SIGSEGV (pending).
- **Template manager window** (`FP14.civilcraft.69`): civil.templates (open / off / apply a file, one undo step),
  civil.templates.save and the Templates window; UI check pending (rustc SIGSEGV).
- **Template file applied to the project** (`FP14.civilcraft.68`): projectTemplatesFile and applyTemplatesFile (replace /
  append by id, one undo step, the notes); 1 test.
- **Template file model** (`FP14.civilcraft.67`): templatesFile and readTemplatesFile (the format / version, the cleaned
  templates with source "file", the notfile / newer / dropped notes); 2 tests.
- **Corridor-objects panel** (`FP14.civilcraft.66`): civil.corridor.panel opens the Corridors window over corridor_panel /
  corridor_target_options with On/Off, Move, Remove and Add buttons; UI check compiled.
- **Corridor panel data model** (`FP14.civilcraft.65`): corridor_panel (rows with order / loops) and corridor_target_options;
  1 test.
- **Pending host verification** (`FP14.civilcraft.64`): the civil.corridor UI tests and the fmt/UI checks are recorded as
  pending on a quieter host (rustc 1.99 crashes); no source change.
- **civil.corridor tests** (`FP14.civilcraft.63`): add / rename / on / range / move / remove, the seq ids and the no-op errors;
  the UI test run hit a rustc ICE this round.
- **Corridor-object command** (`FP14.civilcraft.62`): `civil.corridor` (add / remove / rename / on / range / move) through the
  corridor-object model in one undo step; UI check compiled.
- **Corridor entries and order** (`FP14.civilcraft.61`): corridorEntries and corridorOrder (the major / minor junction order,
  corridor targets, loop marks); 1 test.
- **ref-bundle tests** (`FP14.civilcraft.60`): the bundle + ground fingerprint + describeRef, the reload after a source
  geometry / ground change, the missing / notref refusals, units adoption and a lost ground; 2 tests.
- **ref-bundle.js** (`FP14.civilcraft.59`): emptyFile, referenceWithBundle / reloadWithBundle (the alignment with its
  corridors and the source's ground in one undo step), groundSig and describeRef; no new tests.
- **Corridor objects in the project model** (`FP14.civilcraft.58`): every on-corridor is graded (the alignment's own and its
  cr<n> others, each with its own assembly / pc / CtlEnv), and `replaceRefSurfaces` replaces a referenced file's surfaces
  in one undo step.
- **Feature-template and script control tests** (`FP14.civilcraft.57`): a feature template's `ctl` now reaches its uses, and
  the project-level test grades a controlled feature line and a controlled `corridor.patch` script op; 2 tests.
- **Control env beyond the project corridor** (`FP14.civilcraft.56`): the feature-template sweep and the script corridor ops
  (`grading.gradedSurface`, `corridor.patch`) now pass a CtlEnv, so template point controls apply there too.
- **Offset-alignment remainder** (`FP14.civilcraft.55`): polyline, toAlignment (the exact line / concentric arc / chords),
  stationOffsetAt and the project install (offsetAlignment, offsetAlignments, offsetDeps); 2 tests.
- **Project-level point controls** (`FP14.civilcraft.54`): the project's templates now reach the corridor assembly, and the
  three-road test grades the own-alignment, offset-alignment and super-elevation controls with their info.controls rows;
  3 tests.
- **Corridor point controls wired** (`FP14.civilcraft.53`): the Assembly carries `pc` and a CtlEnv (alignments / profiles /
  built offset alignments) set by compute_graded; the template sweep resolves each use's ctl and calls eval_template with the
  real control hook; the shared log becomes the corridor item's `info.controls`.
- **Template control hook** (`FP14.civilcraft.52`): `eval_template`'s `control` hook places a slope / delta / vertical point
  and marks it, and `clean_use` keeps the use's cleaned `ctl`; 2 tests. The corridor sweep hook + `info.controls` remain.
- **C9 point-controls.js** (`FP14.civilcraft.51`): the untrusted control / rate cleaners, the rate table (linear / S / hold),
  the self / offset-alignment / other-alignment sources, `resolveCtl`, the control evaluator (alignment + super
  elevation, fallbacks and marks) and its log rows; 2 tests from the point-controls test's worked values.
- **C9 offset-alignment.js** (`FP14.civilcraft.50`): the untrusted plan / profile tables, the offset alignment built from a
  parent alignment and profile (widening, taper, S curve, chord, Gauss lengths, own stationing, elevations and cross
  slopes, key stations, profile samples / profile, facts); 4 tests from the offset-alignment test.
- **C9 groundOfProject** (`FP14.civilcraft.49`): the source's existing ground and extra surfaces as TIN points / faces, with
  their roles and names; 1 test.
- **C9 junction-corner.js** (`FP14.civilcraft.48`): the return radius and turn defaults, the untrusted returns / turns, the
  corner area, the junction corners with their fillets, kinds, clamping and skew, laneZ, the corner patch (the inset, the
  eased arc, the mean-value grid, the breaklines and the fan), widthAt and the turn widenings; 4 tests.
- **C9 junction.js** (`FP14.civilcraft.47`): nominal widths, segment and tangent crossings, the T / crossing junction search
  with openings, mouths, tangent crossing and ids, pad ends, the built body outline / lines, the body and pad elevations and
  the angle problem; 4 tests.
- **C9 corridor-objects.js** (`FP14.civilcraft.46`): the corridor object view and edits (add / remove / rename / range / relink),
  Merge and clip bookkeeping, referenced alignments (copy with corridors and templates, read-only restore, reload from the
  source, clean reference) and the bundle notes; 4 tests.
- **C9 intersection.js** (`FP14.civilcraft.45`): curb fillets and the three-centre return, the intersection outline / area /
  curb length, ISD and the sight triangle, offset / slice / dash, striping and quantities, crosswalks, signs and road
  quantities; 5 tests from test-civilcraft-intersection.
- **C9 route.js** (`FP14.civilcraft.44`): the best route across the terrain — A* over (cell, heading), grade and curve
  limits, forbid / avoid / prefer polygons, earthwork across the road width, route stats / curves / profile; 7 tests from
  test-civilcraft-route.
- **Full GIS analysis tabs and attribute table** (`FP14.civilcraft.43`): the five analysis sub-tabs; the table filter, sort,
  selection (click / ctrl / shift / Space, shown / invert / clear / zoom / make), selection measure total and cell
  keyboard focus / editor (arrows, Tab, Enter / F2, double-click).
- **GIS selection overlay, virtual grid and SVG** (`FP14.civilcraft.42`): selected features drawn on the plan, virtualised
  attribute table rows, `civil.gis.svgsave` and the Save SVG button; GIS export dialog / map layers confirmed already ported.
- **Full GIS symbology editor** (`FP14.civilcraft.41`): method, classes, point size, polygon fill, legend, ramp strip, the
  compiled-class preview with swatches / labels / counts and the colour-blindness simulation strip and swatches; map
  layers confirmed in `civilmaps.rs`.
- **GIS tools dialog** (`FP14.civilcraft.40`): `civil.gis.tools` opens the Analysis / Table / Symbology / Layers tabs (buffer,
  calculate geometry, dissolve, intersect / join, select, from selection, statistics; the table grid, cell edit, field
  add / remove / rename, calculate, CSV report and save; symbology mode / field / ramp / classes; add empty layers, move
  a layer by dx / dy, remove).
- **GIS layer wrappers and tool buttons** (`FP14.civilcraft.39`): add / remove / set / transform layers, `moveLayers` through the
  CRS frames, feature-panel buffer / calculate geometry / table CSV / save CSV buttons and the `civil.gis.move` /
  `civil.gis.csvsave` commands; test.
- **GIS tools on the project** (`FP14.civilcraft.38`): `gis-analysis-run.js` / `gis-table-run.js` (one new layer or table edit
  per undo step, label / symbology following field renames and removals), layer `symbology` in the project file,
  `ga.*` / `gs.*` / `gt.*` script ops, `civil.gis.analysis` / `civil.gis.table` commands; tests.
- **C5 GIS analysis, symbology and tables** (`FP14.civilcraft.37`): `gis-analysis.js` (geometry distance / within, measure,
  statistics, the query language, buffers, overlay, dissolve, spatial join), `gis-symbology.js` (class breaks, ramps, CVD,
  compile, clean), `gis-table.js` (coerce, sort, filter, fields, calculator, CSV); tests from the frozen GIS tests.
- **Contour smoothing in the display** (`FP14.civilcraft.36`): `display.smooth` (light / strong) drives `project.contours()`
  and the graded contours, saved only when on and unknown values dropped; `civil.display smooth=` and the Display panel
  select; test.
- **The model cut and terrain templates** (`FP14.civilcraft.35`): `model-cut.js`'s `sectionBands` / `modelCut` / `modelCutSvg`
  through every project element, `templates.js`'s `terrainQuantities`, the project's `terrainTemplates` / `terrainResults` /
  region clips / material rows, the proposal sections' terrain template `bands`, `TT:` layer lines and bottom-surface fill;
  tests from test-civilcraft-modelcut.
- **Feature templates and corridor templates** (`FP14.civilcraft.34`): `templates.js` core (clean, paramValue, evalTemplate,
  endKind, templateProblems, examples, regions, terrainLayers), `feature-templates.js` (cleanFeatureTemplate, rig, deps,
  lines), feature line arcs, the corridor template sweep and station grid (stroke, corners, arc ends, 4000 cap), project
  `featureTemplates` / `templates`, grading items `ftemplate`, material component volumes, group template members; tests
  from the templates and ftstations JS tests.
- **Sides and retaining walls in the window** (`FP14.civilcraft.33`): `sides-ui.js` — the Sides and retaining walls block in
  the pad Properties panel (all / per-side modes, typed slopes, wall thickness, limit and steepest slope, quantities and
  warnings), `sides::set_prop` with `civil.sides` `padProp`, the `C-GRAD-WALL` plan layer, the wall solids mesh in the 3D
  site scene and the pad side warnings in Problems; tests of the pure block and the 3D walls.
- **Merge order and clip boundaries** (`FP14.civilcraft.32`): `surface-merge.js`'s `clipPatch` (clip shapes from parcels,
  pads, feature lines or groups, holes, the step at the clip edge) and the project integration — the `merge` record in the
  file, merge order and clips on the grading items, ownership in the volumes (`not`, `under`, the clip), what is still
  drawn (`shown`), and clip areas with their own gridding method; tests from the merge test.
- **GIS polygon sets** (`FP14.civilcraft.31`): `gis-poly.js` — the multi-polygon helpers, the edge-split boolean union /
  intersect / difference / unionAll, circles and capsules, `clipLine` and the point / line / polygon buffers (`gp.*` ops),
  with tests from the gisanalysis test; the `sections.js` surfaceSection exactness test added for the ported section
  code. `gis-analysis.js` and the merge `clipPatch` are the next users.
- **Gridding** (`FP14.civilcraft.30`): `gridding.js` — every contouring method (IDW, nearest, moving average, Shepard,
  natural neighbours, polynomial and local regression, RBF, minimum curvature, kriging + error, cokriging, ABOS, six data
  metrics), areas with a method of their own, breaklines, boundary, the project's `surface.method` and grid settings, and
  the catalog's report lines; `grid.*` ops; tests from gridding, ABOS and cokriging. The dialog and project clip areas are
  still open.
- **Merge order and clip shapes** (`FP14.civilcraft.29`): the pure part of `surface-merge.js` — cleaned merge records,
  order and sorting, the clips that apply to an item, line runs, keyhole rings, edges without step slivers, ownership and
  visible lines, `sm.*` ops; tests from merge. `clipPatch` and the grading / project integration are still open.
- **Volumes between surfaces** (`FP14.civilcraft.28`): `surface-volume.js` — cut, fill and net between any two surfaces by
  exact triangle prisms or grid cells, outlines, shrink and swell, depth bands, the CSV, project volume surfaces
  (`volSurfaces`, worked out again when either surface changes), the `civil.volsurface` command and `vs.*` ops; tests
  from volume-1209. The panel is still open.
- **Model-cut helpers** (`FP14.civilcraft.27`): template bands, band segments, line crossings, element words and the
  model-cut CSV of `model-cut.js` (`mc.*` ops). The full model cut (project objects, SVG) is still open.
- **Feature groups** (`FP14.civilcraft.26`): `feature-groups.js` — groups of feature lines and survey points as one design
  object (cleaned records, members, group-as-terrain, dependencies, group surface and outline), kept in the project file,
  graded as kind `group`, usable as terrain objects (`designObjects` / `objectPart("group")`), and the `civil.featuregroup`
  command; tests from groups-1203.
- **Terrains made of corridors** (`FP14.civilcraft.25`): corridor alignments are design objects a terrain can hold
  (`designObjects`, `objectPart("corridor")` through `corridor_patch`, joined/multi-piece grading); test of a straight
  alignment at 103 (road, shoulder, daylight, terrains-only, terrain off). Feature groups remain unported.
- **Extra piece regions of a grading item** (`FP14.civilcraft.24`): a multi-piece terrain item's further regions are kept
  in the grading result (`extra_regions`, with their owner) and used by volumes, sections, the platform depth map and the
  per-item volumes.
- **Several pieces in one terrain and object filters** (`FP14.civilcraft.23`): a terrain of several pads is one grading item
  with `more` pieces (joined parts kept on `TerrainBuild`, both laid into the proposed surface); terrain filters work
  over design objects: `civil.terrainfilter` match reports objects, `add` / `update` put pads and feature lines into a
  terrain and remember the filter.
- **Terrains made of design objects (pads)** (`FP14.civilcraft.22`): a terrain can hold pad objects as parts — `designObjects`,
  `objectPart("pad")`, `joinedBuild`, `terrainsOfObject`, `objectsOutsideTerrains`; a terrain of objects only is not laid
  in twice in the design-objects mode; with `proposedFrom = 'terrains'` the design objects are worked out as info-only
  grading items and their terrains lay them in. Test from the JS terrain-objects test (pad at 110 with 3:1 fill slopes,
  lift, terrains-only, save/reopen, untrusted data). Corridors / groups as objects remain open.
- **Terrain openings in the grading** (`FP14.civilcraft.21`): a terrain's interior boundaries are now cut out of the
  proposed surface while the old ground inside them stays (grading `Patch` `holes` / `base_gap`; base breaklines cut at
  the rings, points inside the openings kept); test of a square terrain with a 20 × 20 opening.
- **Pad sides on the project pad** (`FP14.civilcraft.20`): `civil.sides` `setPad` writes the pad's cleaned side settings
  as one undo step and `padWalls` reports the graded pad's walls, quantities and warnings; still open are the dialog,
  wall layers / 3D solids and Problems panel.
- **Existing-use terrains in the existing ground** (`FP14.civilcraft.19`): terrains with use `existing` are laid into the
  existing ground (own lines and points, no design objects), inside their outer edge, on every `eg()` build path; their
  dependencies join the existing-ground memo key. Test of an existing square terrain at 105, switched to design and off.
- **Pad sides in the grading** (`FP14.civilcraft.18`): `daylightPad` honours each side's own cut / fill slopes and
  vertical walls (wall thickness, mitre at two walls, ends and edge rays, the pad side carried on every ray), the pad's
  walls and warnings come out of the grading, and the pad's `sides` survive the project file. The platform test's
  walled pad now grades through the project.
- **Contour smoothing** (`FP14.civilcraft.17`): `contour-smooth.js` — light and strong smoothing of the traced contours by
  cubic Bézier pieces with Catmull–Rom tangents, handles shortened until inside the triangle and elevation band,
  kinks kept on breaklines. `civil.contoursmooth` and `cs.*` ops; 2 tests of the JS test's guarantees on a curved TIN.
- **Pad sides and retaining walls** (`FP14.civilcraft.16`): `sides.js` — per-side cut / fill slopes or a vertical wall, the
  cleaned side settings and their setters, slope parsing and labels, wall runs, quantities, warnings, plan items and
  solids. `civil.sides` and `sd.*` script ops; 4 tests from a node run. The pad's grading with walls is still open.
- **Ground from a point cloud** (`FP14.civilcraft.15`): `ground-classify.js` — the progressive morphological filter over
  the lowest point in each cell (stray low points, nearest-cell fill, growing windows, object / noise / filled counts,
  refusals by code). `civil.groundclassify` classifies the project's points; 2 tests (node oracle and the JS test's
  small-cloud cases).
- **Terrains in the proposed surface** (`FP14.civilcraft.14`): a design terrain is laid into the proposed surface as a
  grading item (`piecePatch` through `terrain_patch`: its outer region, clipped and hole breaklines, boundary points,
  hole insets), `grade_deps` follows the terrain dependencies, a terrain's own contours (`terrainContours`), its 3D
  view with contours and its triangle edges as C-TOPO-TINN plan items. Test of the JS test's graded pad-top terrain.
- **Terrains from feature lines** (`FP14.civilcraft.12`): `terrains.js` (cleaned terrain records, data from stroked feature
  lines and survey points, triangulation with exterior and interior boundaries, exact line cuts with a setback,
  dependency keys), the project file's `terrains` and `proposedFrom`, feature-line `stroke` and the flatten / stroking
  helpers, `cleanObjects` / `joinParts` in `terrain_objects`. `civil.terrains` and `tn.*` script ops; 3 tests.
- **House platforms and free sections** (`FP14.civilcraft.11`): `terrain-section.js` (exact cut along a polyline, locate /
  crossing / square across, lowest, flatten) and `platform.js` (cut and fill depth map and classes, spot levels with
  extremes, plane and ramp pads, saved free-section line cleaning, free section along a line with cut / fill areas, CSV
  and SVG). `civil.platform` drives them; `ts.*` / `plat.*` script ops; 4 tests from the JS tests.
- **Extra TIN surfaces** (`FP14.civilcraft.10`): `extra-surfaces.js`: a project keeps named extra TINs beside the existing
  ground (metadata in `state.surfaces`, triangles in `xtins` outside the history, restored by the undo step), adds,
  removes, renames, shows them, makes one the existing ground (the old ground kept as an extra), saves them as `surfaces`
  in the project file, reads them back with untrusted-data cleaning and limits. `civil.extrasurface` drives it; 3 tests
  from the JS test.
- **Editing the existing ground** (`FP14.civilcraft.9`): `surface-edit.js` (boundary corners added, moved and removed while
  the outline stays simple; TIN edits kept in the file: added and removed points, deleted triangles and lines, flipped
  edges; dormant edits reported; a TIN read from a file takes the edits). `eg()` applies them, `civil.surfaceedit` edits
  the boundary or appends an edit (one undo step each), `se.*` script ops and 3 tests from the JS test.
- **Terrain filters and template regions** (`FP14.civilcraft.8`): `terrain-filters.js` (6: match records cleaned,
  feature lines picked by tag / name / elevations / box or closed-line area, design objects by kind / name / id / ticked
  ids, add-by-filter and update with held members and remembered filters, export / import) and `terrain-regions.js`
  (template shapes old and new, region membership / bounds / outlines / spans). Feature lines keep `tag` and
  `construction`; the project file holds `terrainFilters`; `civil.terrainfilter` and `tf.*` / `treg.*` script ops; 3
  tests port the JS CV.6 filter section and hand-worked region cases.
- **Terrain from contours** (`FP14.civilcraft.7`): `cc_civil::ground_surface` is CivilCraft 0.14.0's `ground-surface.js`:
  contour levels from typed values or shared vertex elevations, pick order and typed indices, the contour checks
  (short / no level / off-grid / duplicate / crossing / same-level with a hashed segment grid), Douglas–Peucker
  simplification, two-point similarity placement, flat-triangle fixing from the neighbour across a constrained edge,
  the ground builder (thinning in lowest / nearest / average modes, breaklines and boundary, the flat fix over passes)
  and `groundFromContours` with drop-crossing. `surface.flatFix` in the project file makes `eg()` use the builder;
  `civil.ground` checks contours, builds a ground and can keep it as the project's TIN in one undo step; `ground.*` script
  ops; 3 tests from the JS test's sections.
- **Units** (`FP14.civilcraft.3`): CivilCraft 0.14.0's copies of the shared unit table and unit preferences
  (`unit-table.js`, `unit-prefs.js`): 69 units with exact fractions, marks, $INSUNITS codes and definitions; convert,
  toBase / fromBase, unitOfMark, readNumber, parse / parseTo (feet-inches, degrees-minutes-seconds, percent, H:V,
  rise:run), format, and the preferences model (on lists, stars, choices, default unit). `civil.units` and `unit.*`
  script ops; 3 tests from node runs.
- **Survey check and levels** (`FP14.civilcraft.2`): `cc_civil::survey` is CivilCraft 0.14.0's `survey.js` (its copy of
  the shared `lib/survey`): MTEXT/TEXT to plain text, levels from text and block attributes (with the layer and tag
  rules), levels read from a drawing model, the survey check's issues and stats (units, CRS, far origin, flattened
  contours, level outliers, duplicates) and the Problems rows, `fileKey` and the remembered tag. `civil.survey` drives
  it from the command line; `survey.*` script ops exist for the harness; 4 tests from node runs of the module.
- **Building masses and zoning limits** (`FP14.civilcraft.1`): `cc_civil::massing` (a mass's footprint area, GFA and
  height, the ground under it with the grid samples and cell area, the three base settings' cut and fill, levels,
  push/pull floors, ear-clipping triangulation, the mesh and the plan items) and `cc_civil::zoning` (setbacks per lot
  line with the opposite-rear rule, the uniform offset through `featureline` or the per-edge mitre of `sitelines.js`,
  the sky-exposure plane and height cap, floor area ratio and coverage, `insideArea`, `checkMasses`) are ported from
  CivilCraft 0.14.0's `massing.js` and `zoning.js`. The 0.14.0 CivilCraft catalog (`assets/lang/civilcraft/0.14.0/`)
  is laid over the frozen 0.5 files. Masses and zoning save in `civilcraft.json`; `civil.mass` and `civil.zone` edit
  and check them (one undo step each), the left panel lists them, and `mass.*` / `zone.*` script ops let the parity
  harness drive them. 6 tests port the JS test's massing and zoning sections.
## 2026-12-13 — 0.14.2 forward-port

CadCraft 0.14.2 is a patch release; this brings over the parts of it a person using the SerenityOS programs sees. The
plan, the measured difference between the releases and what is left for later: `docs/forward-port-0.14.2.md`; open
items: `docs/gaps.md`, "Against 0.14.2". The version is 0.14.2 (`FP142.90`).

- `FP142.10` HOLENOTE (HN): one pick on a circle writes its diameter and THRU or a depth on a leader; Find equal counts
  equal holes, Several circles makes one note per size; the note follows its circle.
- `FP142.11` THREADNOTE (TN): one pick lists the metric coarse threads a circle can stand for, or takes any text, and
  writes the thread with its depth.
- `FP142.12` CBORENOTE (CBN): one pick on a hole or its counter circle writes the hole and its counterbore; the note
  follows both circles.
- `FP142.13` CSINKNOTE (CSN): the same for a countersink, with its included angle.
- `FP142.14` UPDATENOTES (UNOTES): rewrites every hole, thread, counterbore and countersink note with the drawing's
  present wording, as one undo step.
- `FP142.40`: the four note commands are in the interface's list of commands, with a drawing for the countersink
  note's icon.
- `FP142.15`: three things an independent read of the hole notes found. A new object key steps over the keys notes
  still name (a note kept by a DXF or DWG file could otherwise move onto another hole in the next session); a
  note's settings text is read up to 2,048 bytes; the pass after an edit reads only the notes that name a changed
  circle.
- `FP142.16`: in the CadCraft-only window an answer typed while a command is asking reaches the command as typed.
  Before, the first character was lost when it was a view key (a radius typed as 10 arrived as 0), and a one-word
  answer was replaced by a suggested command name (ALL at a selection went to the engine as GCPARALLEL). Both were
  so in the 0.14.0 package too.
- `FP142.20` UNITS: after Architectural or Engineering is chosen, it says that angles stay in degrees.
- `FP142.30`: Report a problem in the PRO-cad1 title bar, before Help and Settings; it opens About's report form.
- `FP142.2`: the CadCraft-only window's command line has the words of 0.12.1, 0.14.0 and 0.14.2; before, a command
  brought forward from those releases printed its key names there.
- `FP142.1`: the 353 strings 0.14.2 adds (`assets/lang/cadcraft/0.14.2/en.json`).

## 2026-12-12 — printing: the job dialog and Print to PDF (pull request 1, merged 2026-12-14)

- `cc-print` (L1, in `lib/print`): a print job's settings — queue, copies (clamped 1-999 when sent), collation, duplex, colour,
  title — and named presets, with JSON. The shape is `craft-libs`' `craft-print` (`Job`), the print dialog the Craft
  apps share so a print never goes through the system's.
- The Print dialog (`studio/ui-egui/src/printdlg.rs`, `PRINT`): copies, collate, duplex, colour and the preset row; it
  writes the sheet through the Plot dialog's output in the job's colour. Sending the job to a printer is the next
  slice (IPP over `std::net`).
- `PRINT` is a command of its own (`PLOT` no longer answers to it): `PLOT` stays the page setup's PDF.
- `SER252` (2026-12-14, after the merge): a colour chosen in the Print dialog now reaches the PDF (before, the Plot
  dialog's default "monochrome" table decided it and the choice did nothing), and a job with no colour chosen writes
  the page as `PLOT` does. Where a window has no Print dialog, `PRINT` opens the Plot dialog as it did before. Seven
  tests.
- `REPO.13`: the crate's folder is `lib/print`.

## 2026-12-12 — no "Rust test version" chip

- `FP14.97`: the chip next to the name in the app bar and on the start screen is removed, on the owner's word. The
  Start menu descriptions, the window titles of the desktop and browser programs and NOTICE keep the words.

## 2026-12-11 — the 0.14 style in every app

- `FP14.96`: under PRO-cad1 a drawing opens for editing from every way in, so CadCraft always has the layout's title
  bar and ribbon; before, an opened file or the sample was shown read-only under the old app bar. The other apps
  get the layout's title bar and a row in its skin with a File button in place of the old app bar. Seen in a
  SerenityOS guest for CadCraft (sample, a DWG, the start screen's tile), ModelCraft, BimCraft, CivilCraft,
  DetailCraft, PartCraft and MarkupCraft. What it leaves open is in `docs/gaps.md`.

## 2026-12-11 — the tree moves to the ports repository

- The tree moved from `getcadcraft/cadcraft-rust` to `getcadcraft/ports`, under `serenity/`, with its whole history:
  the same commits, authors and dates. `REPO.1` is the move itself (renames only).
- `ports/serenity` is now `tools/port` (same depth, so relative paths inside it are unchanged). The Mesa patch keeps
  two comment lines with the old path so it stays the file that was built.
- New pages: the repository's front page, `studio/`, `apps/` (state of each app, with what was and was not seen
  running in a guest) and `addons/`.
- `REPO.5`: the crates are sorted by what they belong to. `studio/` holds the programs (was `apps/`) and the
  interface crates; `apps/<app>/` holds each app's engine and file crates, and CadCraft's also the CadCraft-only
  SerenityOS program; `lib/` holds what more than one app uses. `crates/` is gone. Package names are unchanged, so
  every `cargo -p <name>` command is as before. Paths out of a crate to the workspace root gained one `../` where the
  crate is now one level deeper, and the test that reads every crate's sources for catalogue keys now walks the three
  folders and fails if it sees fewer than 40 crates.
- CI runs in `serenity/`; the manifest, the Windows installer script and the packaging helper name the new repository.
  Names used in stored data (the settings folder, the browser's recovery store) are unchanged.
- `REPO.9`: the page for `serenity/` shows only how to get CadCraft onto SerenityOS and start it there: build the
  package, install it into a disk image, start it from the Start menu or Terminal. The lines for running on Linux,
  Windows and macOS are gone from that page. Each command on it was run in a guest on 2026-12-11.
- `REPO.10`: the page said to clone and run `tools/port/release.sh`; on a machine without the one-time build setup
  that stops at once. The page now says a clone alone cannot build the package, shows
  `tools/port/provision/check.sh`, says what the setup is and that the `provision` scripts have not been run from
  nothing on the build machine, and gives the measured build from a fresh clone on a set-up machine. `release.sh`
  now says the machine is not set up and what to run, instead of only naming the missing folder.
- `REPO.11`: "Clone and run" is now the way it was run that day, command for command: copy a SerenityOS image,
  install the package into the copy, start it in QEMU with CadCraft Studio open, look at it over VNC on port 5900,
  stop it. Building the package is its own section. `e2e.py --keep` now prints where the screen is and the line that
  stops it, and no longer says it opens a drawing when it was given a command. `install-into-image.sh` no longer
  prints a `grep` error on an image without a ports database, and its summary names both programs and the version.

## 2026-12-11 — the version a person sees is 0.14.0

- `Cargo.toml` is `0.14.0`, and with it the status row, About and the report diagnostics (FP14.90). As with 0.12.1, the
  number names the release the latest forward-port was made from, not full parity with it: what was brought forward is
  the list below, and what was not is in `docs/gaps.md`. About's source line names `cadcraft-v0.14.0`.

## 2026-12-11 — 0.14.0 forward-port: drawing tools, layers, selection sets, dimensions, viewports, files, changed commands

The plan and the measured gap are in `docs/forward-port-0.14.0.md`; what each item leaves open is in `docs/gaps.md`
("Against 0.14.0"). Task ids `FP14.<n>`.

- **Drawing tools** (FP14.10–FP14.14): READYOUTLINE (ROL) and -READYOUTLINE draw a star, heart, arrow, gear outline,
  slot, cross, ring or tag from typed sizes, corners rounded to a typed radius, as closed polylines; QRCODE places a QR
  code for a text or a link as a block of hatches or outlines (Ecc, Size, Module, Margin, Outline, Invert; select a code
  and run it again to change it); TCIRCLE draws a circle, slot or rectangle round each selected text; CHAMFERNOTE (CHN)
  places a chamfer note such as 2 x 45° with one pick, on a leader or along the chamfer, and the note follows the chamfer
  when the corner changes; BOXJOINT and -BOXJOINT draw the flat panels of a laser-cut box with finger joints.
- **Layers** (FP14.20–FP14.25): LAYTRANS (LTR) and -LAYTRANS translate a drawing's layers to a standard, by equal names,
  by hand or from a saved map, in one undo step; LAYWALK and LAYWALKSEL (the model, and the counts per layer on the
  command line); KINDLAYER (LAYERBYKIND) keeps a layer for each kind of new object, in the drawing and in DXF and DWG;
  -LINETYPE (-LT); `.lin` linetype files read and written, with the eight ready text linetypes; layer filters inside
  other filters, with -LAYERFILTER Inside and the list shown as a tree.
- **Selection sets and clean-up** (FP14.30–FP14.34): SELECTIONSET / -SELECTIONSET (NAMEDSEL) name a selection, keep it
  with the drawing and call it back (Save, SElect, Add, Remove, AddTo, RemoveFrom, ReVeal, REName, Delete); -QSELECT runs
  a saved Quick select filter by name, and Q at any "Select objects" prompt does the same; CLEANUP finds ends that almost
  meet and lines almost level, plumb, parallel or square, and lists them or repairs them all in one undo step; the set
  names and saved filters travel in DXF and DWG (block `CADCRAFT_SELECTION`), readable both ways with CadCraft 0.14.0.
- **Layouts, viewports, wipeouts** (FP14.50–FP14.59): WIPEOUT (WIPE) makes a wipeout by its corners or from a closed
  polyline and keeps the Frames setting (the object and the setting: it is not painted as a wipeout yet); VPHIDE (VPH)
  and VPSHOW (VPS) hide picked objects in one viewport of a sheet and bring them back, and plots leave them out; VPLAYER
  gains Color, Linetype, LWeight and TRansparency for a layer in some viewports, listed under `?` and taken back by
  Reset; MODEL opens the model, leaving an entered viewport first; NEWLAYOUT is a command of its own.
- **Dimensions** (FP14.40–FP14.43): DIMBREAK Auto also breaks a dimension's lines where they run through text (texts,
  dimension and multileader text, text and attribute values in blocks), and gaps on one line that overlap are joined and
  counted once; DIMREBUILD (DIMRB) finds dimensions lying in the drawing as loose lines, arrow heads and numbers (from a
  PDF import or EXPLODE), lists them with any doubt, and with All makes those without a doubt into real dimensions in one
  undo step, on the drawing's layer for dimensions when it has one.
- **Files** (FP14.60–FP14.64): SVGIN (SVGIMPORT) brings an SVG or .svgz file in as lines, arcs, circles, ellipses,
  polylines and solid fills at a click, in one undo step, through a reader bounded against hostile files; Bezier curves
  are left out and counted until the drawing has splines, and no window hands the command a file yet. Backup (.bak) and
  autosave (.sv$) files are recognised by their content and read as the drawings they are, and the rules for keeping a
  backup on save are in the engine for a desktop host. The one-page web export has its model (snap points, scale, the
  page's assembly); HTMLOUT itself waits for the plot's SVG writer and the viewer.
- **Changed commands** (FP14.70): POLYGON keeps its bottom side level whatever the radius point, and takes Edge (the two
  ends of one side) and Star (centre, outer radius, inner radius); COPY takes Array (a row of n items, with Fit),
  Measure (a copy every typed distance toward a point) and Divide (copies at equal parts, with or without one on the
  end), each one undo step.
- **Prompts** (FP14.2): a question that shows options drops an option list written into its own text, as the app has
  done since 0.8; eight prompts of the 0.5 catalog showed their list twice before.
- **Studio's start screen** (FP14.94): laid out as Studio 0.14.0's hub page (`getcadcraft/studio`, tag `studio-v0.14.0`):
  the eight apps as tiles with the installed version and Open, recent files, an Open a file card, Help, and What's new
  with the update status, in two columns that become one under 1100 px. The update status is the hub's `updates.js`
  ported with its answers; this build has no updater and says so. The 382 strings that release added to the hub's
  catalog are in `assets/lang/studio/0.14.0/en.json`. Not there, because this build has no account, network client or
  shell behind it: the add-ons line and download, sign-in, cloud files, live sessions, the windows list, offline copies,
  the site's news, Connect your AI and the Settings › Studio cards.
- **After review** (FP14.93): the SVG reader charges a failed tag attempt for everything it read (a crafted file could
  cost minutes of scanning); a copy of many selection-set members no longer costs the square of their number; only the
  chamfer notes that name a changed object are written again.
- **Interface** (FP14.80–FP14.82): the new commands are on the classic toolbar, in the menus and on both ribbon styles
  where 0.14.0's tables put them, with drawings for three new icons. Their dialogs and panels are not built: each
  command asks on the command line.

## 2026-12-06 — the version a person sees is 0.12.1

- The workspace version was still `0.0.1`, and the surfaces disagreed about it: the SerenityOS status row printed
  `CadCraft 0.8.2` (the release the port started from), the desktop About printed the crate version on its name line and
  a hardcoded `0.12.1` on the edition line, and its report diagnostics carried `0.0.1`. `Cargo.toml` is now `0.12.1` and
  every surface reads it through `env!("CARGO_PKG_VERSION")` — one version, so a window cannot disagree with itself
  (SER239).

## 2026-12-05 — 0.12.1 forward-port: layers, selection, dimensions, files, plotting, parametric blocks

- **Layer states** (SER159–SER167): `LAYERSTATE`/`-LAYERSTATE` over a faithful layer-state record, one undo step per
  restore, the current layer never turned off, states carried in the drawing (block `CADCRAFT_LAYERSTATES`), the Layers
  panel's drop-down and the Layer states dialog, in 0.12.1's own words.
- **Layer filters** (SER168–SER172): `LAYERFILTER` over rules (name pattern, colour, linetype, switches), the record in
  `doc.meta.layerFilters` carried as `CADCRAFT_LAYERFILTERS`, and the Layers panel's filter bar with its match count.
- **Selection** (SER173–SER176, SER185/SER186): `WP`/`CP` typed polygons through the lasso's own tests, and selection
  cycling through overlapping objects behind a Settings switch (the engine half; the list at the pointer is window
  work).
- **Dimension edits** (SER187–SER195): associative dimensions with `DIMREASSOCIATE`/`DIMDISASSOCIATE`/`DIMTEDIT`, then
  `DIMSPACE`, `DIMJOGGED`, `DIMBREAK` (auto gaps that stay true as objects move, manual, remove), angular text placement
  and the decimal comma.
- **DXF versions** (SER179, SER181): save 2004/2007/2010/2013/2018 in text and binary, keeping objects the port does not
  model; a NUL in a string is escaped rather than replaced.
- **XDLIST / XDATA / REGAPP** (SER180/SER184): an object's extended data shown and edited, with 0.12.1's own lines,
  keywords, defaults and refusals.
- **Files round 2** (SER198–SER201): `ETRANSMIT` packs a drawing with its xrefs, pictures, underlays, fonts and plot
  styles into one zip (a hardened reader), shapefile/GeoJSON import via `GISIMPORT`, the saved view in the `*Active`
  VPORT record, and `.dwl`/`.dwl2` lock files.
- **Plotting** (SER202–SER205, SER213–SER218): named page setups carried with the drawing, STB/CTB plot style tables
  (real `.ctb`/`.stb` readers), a PDF that keeps text real and puts each layer in an optional-content group, the Plot
  dialog and page-setup manager, the preview, and multi-sheet plotting.
- **Parametric blocks** (SER206–SER207, SER210–SER211): parameters, formulas (`cc_cad::expr`), the driven geometry,
  grips and block matching, `BPARAMS`/`-BPARAMS`/`PBLOCK`, carried in `CADCRAFT_BPARAMS`.

## 2026-12-04 — the rebase onto upstream, and the 0.12.1 plan

- `serenity-port` rebased onto `getcadcraft/cadcraft-rust` `main` (`45f3fc6` → `11b1727`, 166 commits, no conflicts);
  the upstream delta is a docs file and a ci.yml added then deleted, so the tree is byte-identical
  (`SER158`).
- `docs/forward-port-0.12.1.md`: the measured delta to 0.12.1 (511 modules against 254, 394 command names against 240)
  and the ten slices.
