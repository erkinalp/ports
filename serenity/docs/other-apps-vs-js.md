# The other apps against their JavaScript versions

Status: measured 2026-12-14; **port status refreshed 2026-12-17**. The JavaScript measurements below are unchanged.
Five of the seven non-CadCraft apps (ModelCraft, BimCraft, CivilCraft, DetailCraft and PartCraft) now have partial
0.14.0 forward-port branches. MarkupCraft and TakeoffCraft are outside this update; their current gaps are in their own
branch documents (`docs/forward-port-markupcraft-0.14.md`, `docs/forward-port-takeoffcraft-0.14.md`).

The Rust port's seven non-CadCraft apps started at their 0.5 JavaScript level
([`apps/README.md`](../apps/README.md); [`gaps.md`](gaps.md) items 4–7 record the 0.5 work).
The JavaScript apps carry 0.14.0 with Studio 0.14.0 (the release notes are in
[`forward-port-0.14.0.md`](forward-port-0.14.0.md)); their repositories already have 0.14.2 tags
(repositories pushed 2026-12-13). The 0.12.1 and 0.14.0 forward-port plans for the five apps are in their own
`forward-port-<app>-0.14.md`; the JavaScript 0.14.0 delta below remains the roadmap for what is not yet ported.

## What was measured

- **JavaScript:** the seven repositories `getcadcraft/<app>` at the tags `<app>-v0.5.0`,
  `<app>-v0.12.1` and `<app>-v0.14.0` (the git trees, not a checkout).
- **Code files:** `app/**/*.js` and `app/**/*.mjs`, excluding `app/help/` (the English help text plus
  the per-language search indexes and translations — 500 to 1,050 files per app), `app/lang/` and
  `app/addons/`. New-code size is the byte sum of the 0.14.0 code files absent from 0.5.0.
- **English help topics:** the top-level `app/help/*.md` files. The language subfolders are
  translations of the same topics; the top level is the 0.14.0 English topic set.
- **Rust:** the crates and `.rs` lines under `apps/<app>` (tests included).

The file counts are a size the reader can re-measure at any tag; they are not an effort estimate.
The help-topic lists are the feature names the apps themselves use for their documentation.

## Headline

| App | Rust crates; `.rs` lines | JS code files 0.5 → 0.12.1 → 0.14.0 | New code in 0.14.0 | English help topics 0.5 → 0.14.0 |
|---|---|---|---|---:|
| ModelCraft | `cc-m3d`, `cc-m3d-tools`, `cc-m3d-files`, `cc-io-m3d`; 41,598 | 89 → 581 → 750 | 8.9 MB | 49 → 110 |
| BimCraft | `cc-bim`, `cc-dwgview`; 37,951 | 165 → 1,294 → 1,595 | 17.3 MB | 74 → 231 |
| CivilCraft | `cc-civil`, `cc-io-civil`; 41,393 | 128 → 600 → 660 | 7.3 MB | 50 → 128 |
| DetailCraft | `cc-detail`, `cc-io-detail`; 24,892 | 93 → 273 → 296 | 2.6 MB | 42 → 75 |
| PartCraft | `cc-part`; 29,935 | 157 → 756 → 1,126 | 14.0 MB | 68 → 189 |
| MarkupCraft | `cc-markup`, `cc-io-markup`; 21,330 | 46 → 165 → 172 | 1.4 MB | 38 → 61 |
| TakeoffCraft | `cc-takeoff`, `cc-io-takeoff`; 21,880 | 44 → 251 → 262 | 3.2 MB | 41 → 70 |

For scale, CadCraft went 186 → 846 → 999 code files and 55 → 116 help topics from 0.5 to 0.14.0
(813 new code files, 9.5 MB). BimCraft, PartCraft and ModelCraft are as large or larger deltas than
the whole of CadCraft's 0.5 → 0.14 work; CivilCraft is comparable; DetailCraft, MarkupCraft and
TakeoffCraft are smaller but still far beyond a single slice.

Each app's JavaScript files are a copy of the shared code as well as its own (an app never imports
another app's folder), so some new files are shared across all seven. The shared post-0.5 features
that show up in several apps' help are `my-objects`, `split-view`, `usd`, `issues-and-revisions`,
`check-against-ids`, `units-on-import`, `live-view` / `follow-in-live`, `nodes`, `nurbs-surfaces`,
`reference-pictures`, the render-pages family and `vr-review`. Shared Rust pieces have started to land on the partial
branches (unit tables/preferences, undo reporters, workspace/viewport state, live/presence helpers and the like), but
each app still has open shared-shell, model/IFC, UI and wiring work; the per-app sections say what is landed.

## Current port status (2026-12-17)

The five apps below, as of the named `feat/fp-<app>-0.14` branches. "Landed" names the engine/UI areas already on the
branch; the full slice-by-slice record and every open item are in that app's `docs/forward-port-<app>-0.14.md` and
`docs/gaps.md`.

| App | Branch head | Landed (summary) | Main remaining |
|---|---|---|---|
| ModelCraft | `feat/fp-modelcraft-0.14` @ `06ff8682` | Building class/model report, variables, wrap/hull, weld/soften, freehand, face angle, cut list/print preparation (partly), shapes/grid bin/picture frame/vase slices, mesh ops/Catmull-Clark/modifier stack, 0.14 help and catalog overlay | Remaining NURBS/mesh/UV/sculpt/shading/curves/divide and applyMod/evaluate; USD/ACIS/IFC/3DM/EXR/raster; render/path tracing; nodes/flow/compute/factory/plc/twin; live/XR/animation; hand-offs and 0.14 shapes; shared shell/UI/settings wiring |
| BimCraft | `feat/fp-bimcraft-0.14` @ `b6666db3` | B1–B57 engines and catalogs: units/prefs, number rules, snap core, live helpers, curtains, daylight/energy, pipe specs, MEP sizing/fixtures/inline/network, read-ports/follow/route/reroute, full 0.14 catalogs and help | Mostly model/IFC and UI wiring: units/snap settings, number-rules model/panel, live crypto/store/overlay, curtains model/dialog, daylight/energy model walks and panels, MEP read-runs/regenerate/connection checks and route UI; a few MEP route pieces |
| CivilCraft | `feat/fp-civilcraft-0.14` @ `3a9fbbcc` | Learned in part: C1 units, C2 building masses/zoning, C4 survey/units-on-import, C5 GIS analysis, C8 terrain and C9 corridors/roads | Most of C2–C18 still open: masses/zoning finishing, sun/solar, GIS, parking, point clouds, terrain, corridors, railway, swept paths, water/utilities, environment, landscape, power lines, IFC/IDS/USD data, shared shell and 0.14 additions |
| DetailCraft | `feat/fp-detailcraft-0.14` @ `e61a7550` | Large engine coverage through D77: frame/FEM/plate/shell/RC/timber/steel/foundation/weld and related segments; D1–D5, D9–D77 largely landed or partly landed | Shaped plates and cutting DXF (D6), tapered built-up I-beam (D7), units (D8); plus the open model/UI wiring and the remaining parts of the partially landed slices |
| PartCraft | `feat/fp-partcraft-0.14` @ `692647ab` | P1–P7.9 largely landed/partly landed: units, configuration rules, part units, extrude extras, my-objects, undo report, catalog overlay, sketch text, assemblies engine start, and related wiring | P7 shared-shell remainder and P8–P13: assemblies, document features, sketch remainder, drawing/documents, manufacturing/analysis/NURBS/render/import-export, scripting/extensibility; plus open UI wiring and the partial slice remainders |

## ModelCraft

**Port status (2026-12-17):** partial, branch `feat/fp-modelcraft-0.14` @ `06ff8682`. Major engines and several UI panels landed (building class/report, variables, wrap/hull, weld/soften, freehand, face angle, print preparation, mesh ops/subdivision, help/catalog overlay). The open areas are the remaining NURBS/mesh/UV/sculpt/shading/curves work, USD/ACIS/IFC/3DM/EXR/raster readers, render/path tracing, nodes/flow/compute/factory/plc/twin, live/XR/animation, hand-offs and shared-shell UI/settings. See [forward-port-modelcraft-0.14.md](forward-port-modelcraft-0.14.md).

Rust: four crates over `m3d`; `apps/modelcraft` is complete at 0.5 (gaps item 5).

JavaScript 0.14.0 adds 661 code files (8.9 MB) and 61 English help topics on top of 0.5.

What 0.14.0 has that 0.5 had not:

- NURBS surfaces (`app/nurbs/`, `app/nurbs-ui/`), meshes and mesh editing (`app/mesh/`), sculpt,
  loop cut, curves, divide, modifiers, shading and UV.
- Visual nodes and flow (`app/nodes/`, `app/flow/`), computation (`app/compute/`), `app/factory/`,
  `app/plc/`, `app/twin/`.
- USD (`app/usd/`), ACIS (`app/acis/`), IFC (`app/ifc/`), 3DM link (`app/3dm-link/`), imagery and
  EXR (`app/exr/`, `app/photosketch/`, `app/raster/`).
- A raytraced/render path (`app/rt/`, `app/shading/`) with "render engines", "render open in
  another program" and "render engine add-ons".
- 3D-printing preparation: print tools, print stage, print split, resin printing, print check,
  hollow/supports (the `print-*.js` files), cut lists, wood joints, picture frames, vases, moulds,
  grid bins.
- Live view / live 3DM link and the classroom/follow/presence trio (`app/live/`), AR on site and VR
  review (`app/xr/`), animation (`app/anim/`).
- Hand-offs with the other apps (`bim-element`, `massing-to-bimcraft`, `site-from-civilcraft`) and
  the shared `my-objects` / `split-view`.
- 0.14.0-specific: building class, contours from objects, freehand, match-photo, model report,
  paint colors, set face angle, shapes, swept solid, variables, weld edges, wrap, import heavy files.

New help topics, 0.5 → 0.12.1:
`3d-view-will-not-start, animate, animation, ar-on-site, beginner, bim-element, curves, divide,
import-3dm-files, live-3dm-link, live-view, loop-cut, massing-to-bimcraft, mesh-edit, meshes,
modifiers, nodes, nurbs-surfaces, print-split, print-stage, print-tools, render-engine-addons,
render-engines, render-open-in, render-other-program, render-unreal, resin-printing, scale-factors,
sculpt, shading, site-from-civilcraft, usd, uv, vr-review, your-machine`

New help topics, 0.12.1 → 0.14.0:
`building-class, contours-from-objects, cut-list, freehand, grid-bin-and-baseplate,
import-heavy-files, match-photo, model-report, mold-from-a-solid, my-objects, paint-colors,
picture-frame, picture-to-print, set-face-angle, shapes, swept-solid, variables, vase-and-pot,
weld-edges, wood-joints, wrap`

## BimCraft

**Port status (2026-12-17):** partial, branch `feat/fp-bimcraft-0.14` @ `b6666db3`. The B1–B57 engines and full 0.14 catalogs/help are largely in; most remaining work is model/IFC integration, panels, commands and live/shared-shell UI (see the B-row open notes). See [forward-port-bimcraft-0.14.md](forward-port-bimcraft-0.14.md).

Rust: `cc-bim` and `cc-dwgview`; complete at 0.5 (gaps item 6).

JavaScript 0.14.0 adds 1,430 code files (17.3 MB) and 157 English help topics on top of 0.5; it
is the largest delta of the seven.

What 0.14.0 has that 0.5 had not:

- MEP: pipes and ducts, pipe specs and spools, piping PCF, MEP equipment, calculations and
  connections, MEP against structure, route systems automatically, linked models for services,
  split VRF fan coils, pipe racks (`app/mep/`, `app/mep-route/`, the `mep-*.js` files).
- Electrical circuits and lightning protection (`app/elec-*`, `app/lightning-*`), solar PV
  (`app/pv/`, `app/pv-*.js`).
- Energy and climate: EnergyPlus check, heating and cooling loads, daylight factor, climate futures,
  embodied carbon and 5D cost, time against the fee, development appraisal
  (`app/energy-*`, `app/daylight-*`, `app/climate*`, `app/carbon*`, `app/cost5d*`).
- Structure: beams, grids and columns, footings and piles, frame analysis, concrete and seismic,
  load-bearing and structure view, trusses and framing, steel stairs (`app/frame/`, `app/fem/`,
  `app/steelstair/`).
- Architecture: curtain systems, walls from plans and from drawings, wall tools/shape/assemblies/
  finishes, floors by outline and ramps, falls to drains, rooms and separators, room finishes and
  tags, families and the family editor, parametric blocks, library types/kits/variants, symbol
  palette, profiles and sweeps, pictures as backgrounds, guide lines, work plane, working style.
- Documentation: documents from the model (DOCX/PDF), schedules and schedule layouts, views and
  sheets, panel drawings, drafting views, interior elevations, annotation sizes, plan dimensions,
  sheet notes and legends, project information, specification, permit package, verification,
  design checks and audit, check against IDS, clash fixes, issues and revisions, 4D schedule,
  project stages, level of development, client pack and stage report.
- Context and collaboration: field points, model from a scan, register scans, scan to walls,
  compare scan with model, point-cloud formats, merge models, open project bundle, linked models,
  georeference any projection, coordinates, units on import, undo across apps, USD, Collada, FBX,
  two BIM programs, your own objects, people in the building, room acoustics, furniture fit check,
  trees and planting, climate futures, placement and measurement tools, query, responsibilities,
  number by rule, model dashboard, what can I do, write a regulation pack.

New help topics, 0.5 → 0.12.1:
`3d-view-will-not-start, access-hatches, add-ons-in-your-file, addon-api, annotation-sizes,
areas-and-area-boundaries, assets-and-maintenance, audit-the-model, beams, check-against-ids,
check-with-energyplus, clash-fixes, classification, client-pack-and-stage-report, climate-futures,
collada, command-line, compare-scan-with-model, concrete-and-seismic, coordinates, curtain-systems,
daylight-factor, default-policies, design-checks, develop-a-mass, documents-from-the-model,
documents-walkthrough, drawing-advice, edit-in-elevations, electrical-circuits,
embodied-carbon-and-5d-cost, families, family-editor, field-points,
floors-by-outline-and-ramps, footings-and-piles, frame-analysis, georeference-any-projection,
grid-dimensions, grids-and-columns, hazard-playback, heating-and-cooling-loads, ifc5-alpha-ifcx,
interior-elevations, issues-and-revisions, level-of-development, library-types-and-kits,
library-variants, life-cycle-view, linked-models, linked-models-for-services, live-view,
local-requirements, massing-options, measure-on-the-plan, mep-against-structure, mep-calculations,
mep-connections, mep-equipment, merge-models, model-for-rendering, model-from-a-scan,
model-groups, model-lines-and-text, move-align-distribute, open-project-bundle, panel-drawings,
parametric-blocks, part-link, people-in-the-building, permit-package, pictures-as-backgrounds,
pipe-specs, pipe-spools, pipes-and-ducts, piping-pcf, place-an-elevation, plant-list,
point-cloud-formats, project-stages, register-scans, render-engine-addons, render-engines,
render-open-in, render-other-program, render-unreal, replace-generic-with-product,
rollover-and-tooltips, room-acoustics, room-and-area-tags, room-finishes, rooms-and-separators,
route-systems-automatically, save-dwg-dxf, scan-to-walls, schedule-layouts,
shafts-and-vertical-openings, site-building-and-levels, site-from-civilcraft, solar-pv,
sort-my-objects, specification, split-vrf-fan-coils, symbol-palette, tags-and-schedules,
trace-pens-stairs-obj, trim-extend-walls, two-bim-programs, type-packs, undo-across-apps,
units-on-import, usd, verification, views-and-sheets, vr-review, wall-assemblies, wall-finishes,
wall-shape, wall-tools, walls-from-a-drawing, walls-from-plans, work-plane, working-style,
your-machine, your-own-objects`

New help topics, 0.12.1 → 0.14.0:
`curtains-and-blinds, development-appraisal, drafting-views, draw-rooms-in-one-step,
falls-to-drains, fbx, furniture-fit-check, guide-lines, ifc-fix-ups, lightning-protection,
load-bearing-and-structure-view, model-dashboard, number-by-rule, pipe-racks, plan-dimensions,
profiles-and-sweeps, project-information, query, responsibilities, sheet-notes-and-legends,
snapping, split-view, sun-shadows, time-against-the-fee, trees-and-planting, what-can-i-do,
write-a-regulation-pack`

## CivilCraft

**Port status (2026-12-17):** early partial, branch `feat/fp-civilcraft-0.14` @ `3a9fbbcc`. Parts of C1/C2/C4/C5/C8/C9 landed; most of C2–C18 and the 0.14 additions remain open. See [forward-port-civilcraft-0.14.md](forward-port-civilcraft-0.14.md).

Rust: `cc-civil` and `cc-io-civil`; complete at 0.5 (gaps item 4).

JavaScript 0.14.0 adds 532 code files (7.3 MB) and 78 English help topics on top of 0.5.

What 0.14.0 has that 0.5 had not:

- Terrain and survey: point clouds, terrain from contours, terrains, elevation grids and LiDAR,
  ground modifiers, house platforms, building masses, survey check, address to site, units on
  import, model cut, merge and clip.
- Corridors and roads: corridor templates, railways, swept paths, corridors, offset alignment,
  station-offset input (`app/roadstd/`, `app/rail*`, `app/swept*`).
- Water: river hydraulics, sanitary design, storm drainage, water mains, waterworks, utility
  networks, underground cables, irrigation, detention (`app/river*`, `app/water*`, `app/sewer*`,
  `app/storm*`, `app/utilnet*`, `app/detention.js`).
- Environment: climate futures, environment, solar arrays, sun hours, wind, landscape.
- Site design: planting, plant list/records/areas/graphics, landscape grading/sections/sheets,
  parking lots, zoning limits, hardscape, fences, freeform objects, objects from lines, erosion
  control, feature groups, edit surface, terrain template shapes, volumes between surfaces, create
  points, point controls, site link, drawing.
- GIS analysis, symbology and tables (`app/gis-analysis*`, `app/gis-symbology*`, `app/gis-table*`).
- Power lines: checks, library, outputs, study file, overhead line, sag and tension.
- Data and shared: IFC, check against IDS, issues, worksheets, USD, `my-objects`, `split-view`.

New help topics, 0.5 → 0.12.1:
`address-to-site, building-masses, check-against-ids, climate-futures, corridor-templates,
draft-with-snaps, environment, fences, freeform-objects, gis-analysis, gis-symbology, gis-table,
ground-modifiers, hardscape, house-platforms, ifc, irrigation, issues, landscape,
landscape-grading, landscape-sections, landscape-sheets, landscape-walkthrough, measure,
merge-and-clip, model-cut, objects-from-lines, overhead-line, parking-lot, plant-graphics,
plant-list, plant-records, planted-areas, planting, point-clouds, power-line-checks,
power-line-library, power-line-outputs, power-line-study-file, power-lines, railway,
river-hydraulics, sag-and-tension, sanitary-design, soils-roads-survey-mines-links, solar-arrays,
sun-hours, survey-check, swept-paths, terrain-from-contours, terrains, underground-cables,
units-on-import, usd, utility-networks, water-mains, waterworks, worksheets, zoning-limits`

New help topics, 0.12.1 → 0.14.0:
`corridors, create-points, drawing, edit-surface, erosion-control, feature-groups, my-objects,
offset-alignment, point-controls, site-link, split-view, station-offset-input,
terrain-template-shapes, volume-between-surfaces`

## DetailCraft

**Port status (2026-12-17):** partial, branch `feat/fp-detailcraft-0.14` @ `e61a7550`. Most engines through D77 landed or partly landed; D6 shaped plates/cutting DXF, D7 tapered built-up I-beam and D8 units remain planned, with model/UI wiring and partial-slice remainders open. See [forward-port-detailcraft-0.14.md](forward-port-detailcraft-0.14.md).

Rust: `cc-detail` and `cc-io-detail`; complete at 0.5.

JavaScript 0.14.0 adds 203 code files (2.6 MB) and 33 English help topics on top of 0.5.

What 0.14.0 has that 0.5 had not:

- Reinforced concrete: concrete and seismic, concrete column reinforcement, rebar congestion,
  reinforced concrete (`app/rc/`, `app/rc-*.js`), wind/seismic combinations.
- Analysis and checks: frame analysis, design checks, weld checks, connection checks and
  connection templates, foundation checks, constructability (`app/fem/`, `app/frame/`,
  `app/analysis*`, `app/joint-check*`).
- Detailing: mitres, steel stair (`app/steelstair/`), plant steel (`app/plantsteel/`), shaped
  plates, tapered beam, framing panels, erection movie, elevation depth, supplier stock.
- Quality and collaboration: check against IDS, issues and revisions, follow in live, reference
  pictures, `my-objects`, `split-view`, USD.

New help topics, 0.5 → 0.12.1:
`check-against-ids, concrete-and-seismic, concrete-column-reinforcement, constructability,
design-checks, elevation-depth, erection-movie, follow-in-live, foundation-checks, frame-analysis,
framing-panels, issues-and-revisions, mitres, my-objects, rebar-congestion, reference-pictures,
reinforced-concrete, steel-stair, supplier-stock, usd, weld-checks, wind-seismic-combinations`

New help topics, 0.12.1 → 0.14.0:
`connection-checks, connection-templates, plant-steel, shaped-plates, split-view, tapered-beam`

## PartCraft

**Port status (2026-12-17):** partial, branch `feat/fp-partcraft-0.14` @ `692647ab`. P1–P7.9 largely landed/partly landed; P7 shared shell remainder and P8–P13 (assemblies, document features, drawing, manufacturing/analysis/NURBS/render/import-export, scripting) remain open. See [forward-port-partcraft-0.14.md](forward-port-partcraft-0.14.md).

Rust: `cc-part`; complete at 0.5 including the rebuild kernel on `cc-manifold`.

JavaScript 0.14.0 adds 969 code files (14.0 MB) and 121 English help topics on top of 0.5 — the
second largest delta.

What 0.14.0 has that 0.5 had not:

- Assemblies: clearances, contacts, links, mates, patterns, fasteners, mirrors, sub-assemblies,
  placement, replacement, simplification, numbering, pack/print plates, assembly drawings and
  tables (`app/asm-*`, about 60 files), check clearance, fasten and snap, repeat mirror bolt.
- Drawings and documents: drawing dimensions, notes, ordinate dimensions, assembly drawing,
  documents walkthrough, fields, data out, part properties, notes and dimensions on the part,
  tolerances, part units, save as web page, the illustrate family (animation, annotations,
  instructions, line art, parts list, views, update).
- Sketching: sketch arcs, curves, blocks, edit, from, shapes, text, tool options; fully define.
- Solid features: sheet metal (kerf bend, corner relief, lip and groove), gears and knurls, helix
  and coil, emboss, dome, deform, defeature, scale face, threads, bend, turning, welding, box and
  lid, cell grid, tapered/extruded geometry (`app/fcstd/`, `app/step/`, `app/acis/`,
  `app/kernel/`, `app/brep-file/`).
- Manufacturing: tool library, turning, multi-axis CAM, post-processors, probing, laser cutting,
  plasma cutting, nesting flat parts and offcuts, place parts on a plate, cut from a drawing,
  cutter from an outline, kerf bend, corner relief (`app/cam-*`, `app/nest*`, `app/laser*`,
  `app/cutter*`, `app/print-*`).
- Analysis: solid FEM check, tolerance stackup, magnet study, electrostatic study, nonlinear and
  static studies, motion, flow simulation, checks on the part, check for making
  (`app/nlstudy*`, `app/estatic*`, `app/motion*`, `app/magnet*`, `app/hex*`, `app/study*`).
- Import/export: open 3DM, STEP batches, SolidWorks, FCStd, SC, DWG 3D, DXF sketch, other CAD
  files, meshes; bring projects over as STEP; BREP files; USD; IFC; FBX
  (`app/3dm/`, `app/sldprt/`, `app/fcstd/`, `app/dwg/`, `app/sldprt/`, `app/ifc/`, `app/usd/`).
- Scripting and extensibility: generator scripts, script feature, part from a code, engineer
  generators, nodes, parameter sweep, configuration rules, variants, compare with a file,
  selection filter, marking menu, own materials, ready shapes, reference pictures, split view,
  `my-objects`, `live-3dm-link`, NURBS surfaces, render.

New help topics, 0.5 → 0.12.1:
`assembly-drawing, bim-element, bring-projects-over-as-step, check-this-frame,
commands-where-to-find-them, data-out, documents-walkthrough, drawing-dimensions, drawing-notes,
engineer-export-notice, engineer-generators, engineering-library, export-robot, fasten-and-snap,
fields, finish-3d, illustrate, illustrate-animation, illustrate-annotations,
illustrate-instructions, illustrate-interactive, illustrate-line-art, illustrate-parts-list,
illustrate-update, illustrate-views, laser-cutting, live-3dm-link, magnet-study, multi-axis,
nest-flat-parts, nest-offcuts, nodes, nurbs-surfaces, open-3dm-files, open-dxf-sketch,
open-fcstd-files, open-many-step-files, open-meshes, open-sc-files, open-solidworks-files,
post-processors, probing, render, rough-3d, run-from-usb, sketch-arc-methods, sketch-curves,
solid-fem-check, structural-members, tolerance-stackup, tool-library, turning, usd,
use-with-ai-assistants, variant-pack, write-a-generator`

New help topics, 0.12.1 → 0.14.0:
`box-and-lid, brep-files, cell-grid, check-clearance, check-for-making, checks-on-the-part,
clarify-selection, compare-with-a-file, configuration-rules, corner-relief, cut-from-a-drawing,
cutter-from-outline, defeature, deform, dimensions-on-the-part, dome, electrostatic-study, emboss,
fully-define, gap-ladder, gear-and-knurl, helix-and-coil, kerf-bend, lip-and-groove,
marking-menu, my-objects, notes-on-the-part, open-dwg-3d, open-other-cad-files,
ordinate-dimensions, own-materials, pack-parts-in-a-volume, parameter-sweep, part-from-a-code,
part-properties, part-units, place-parts-on-a-plate, plasma-cutting, print-assembly-parts,
print-check-layers, printed-hardware, ready-shapes, reference-pictures, repeat-mirror-bolt,
replace-a-part, restore-points, save-as-web-page, scale-face, script-feature, selection-filter,
sketch-blocks, sketch-edit, sketch-from, sketch-shapes, sketch-text, split-view, stepped-section,
tolerances-on-the-part, try-shared-parameters`

## MarkupCraft

> MarkupCraft is outside this 2026-12-17 refresh; this section remains the 2026-12-14 measurement. Its current state is in
> the MarkupCraft branch's `docs/forward-port-markupcraft-0.14.md`.


Rust: `cc-markup` and `cc-io-markup`; complete at 0.5 (gaps item 7).

JavaScript 0.14.0 adds 126 code files (1.4 MB) and 23 English help topics on top of 0.5.

What 0.14.0 has that 0.5 had not:

- Forms and field records (`app/form-ui.js`, `app/forms.js`, `app/field-ui.js`), OCR and tasks
  (`app/ocr.js`, `app/ocr-ui.js`, `app/tasks.js`), voice notes and decisions, notes and pasteboard.
- Markups that act (`app/act-ui.js`), review links (`app/review-link.js`), merge markups,
  redline to revision, clean up and bring in, copy an area, draw an arc.
- Page content and page sizes/paper names, scroll pages, compare revisions and what changed in
  words.
- Live collaboration (classroom/follow/presence), `my-objects`, `split-view`, field records,
  issues and revisions.

New help topics, 0.5 → 0.12.1:
`clean-up-and-bring-in, copy-an-area, draw-an-arc, field-records, fill-a-form, follow-in-live,
issues-and-revisions, markups-that-act, merge-markups, my-objects, notes-and-pasteboard,
page-content, page-sizes-and-paper-names, redline-to-revision, scroll-pages,
voice-notes-and-decisions, what-changed-in-words`

New help topics, 0.12.1 → 0.14.0:
`split-view`

## TakeoffCraft

> TakeoffCraft is outside this 2026-12-17 refresh; this section remains the 2026-12-14 measurement. Its current state is in
> the TakeoffCraft branch's `docs/forward-port-takeoffcraft-0.14.md`.


Rust: `cc-takeoff` and `cc-io-takeoff`; complete at 0.5 (gaps item 7).

JavaScript 0.14.0 adds 218 code files (3.2 MB) and 29 English help topics on top of 0.5.

What 0.14.0 has that 0.5 had not:

- Bids: invitations, leveling, office layout, sign off the estimate.
- Pricing: price memory, supplier stock, carbon and 5D prices (`app/prices*`, `app/supply*`,
  `app/carbon*`).
- Takeoff from a drawing: open a drawing, count from a drawing, measure from a drawing, pick the
  lines, draw arcs ten methods, CAD takeoff (`app/cadcount*`, `app/cadgeom.js`, `app/cadmarks.js`,
  `app/cadpdf.js`, `app/cadset.js`, `app/dwg-compile.js`, `app/dxf-model.js`).
- Model takeoff: open an IFC file, model takeoff (`app/modeltakeoff*`, `app/ifc/`, `app/m3d/`).
- Learning and automation: count everything, what it learned (`app/countall*`, `app/learn*`).
- Data: tag schedule, page sizes and paper names, issues and revisions, show lengths in meters,
  quantity changes, USD, RVT conversion (`app/rvt-*`, `app/xlsx-read.js`, `app/qchanges*`).
- Shared: `my-objects`, `split-view`, follow a teammate.

New help topics, 0.5 → 0.12.1:
`bid-invitations, bid-leveling, carbon-and-5d-prices, count-everything, count-from-a-drawing,
draw-arcs-ten-methods, follow-a-teammate, issues-and-revisions, measure-from-a-drawing,
model-takeoff, my-objects, office-layout, open-a-drawing, open-an-ifc-file,
page-sizes-and-paper-names, pick-the-lines, price-memory, show-lengths-in-meters,
sign-off-the-estimate, supplier-stock, tag-schedule, usd, what-it-learned`

New help topics, 0.12.1 → 0.14.0:
`split-view`

## Reading the result

- The 0.5 → 0.12.1 hop was the larger one for every app (119 to 1,129 code files); 0.12.1 → 0.14.0
  added 7 to 370 files. A forward-port can keep CadCraft's two-hop shape, but for BimCraft,
  PartCraft and ModelCraft either hop is larger than CadCraft's total.
- Much of the growth is new *kernels and documents*, not new commands on existing engines: NURBS,
  ACIS/BRep/STEP/SolidWorks/FCStd readers, FEM and other solvers, CAM and nesting, MEP and energy,
  USD/FBX/IFC writing, DOCX/PDF production, sheets/views and schedules. These are new crates, not
  new modules in `cc-m3d`/`cc-part`/`cc-bim`.
- The shared features (`my-objects`, `split-view`, `units-on-import`, `usd`, `live-view`,
  classroom/follow/presence, `issues-and-revisions`, `check-against-ids`, `workspace`,
  `unit-prefs`/`unit-settings`, the undo report, the shell mount) are identical copies in each JS
  app; porting them once for the seven (as the shell already did for CadCraft where its slices
  reached them) is the cheaper half.
- The corpus and parity harnesses are still the 0.5 ones. Each hop needs the 0.12.1/0.14.0
  fixtures and tests for that app; none are in the tree yet.
