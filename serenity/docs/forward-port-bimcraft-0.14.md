# Forward-porting BimCraft to its 0.14.0 JavaScript

Status: **partial forward-port (started 2026-12-14).** The measured delta is in
[other-apps-vs-js.md](other-apps-vs-js.md) (BimCraft section); the plan below is one app's forward-port from the 0.5
Rust level to the JavaScript `bimcraft-v0.14.0` tag of `getcadcraft/bimcraft`, Apache-2.0. The workspace version is
already 0.14.0; the Rust crates are `apps/bimcraft/bim` (`cc-bim`) and `apps/bimcraft/dwgview` (`cc-dwgview`), plus
the app's UI modules in `studio/ui-egui/src/bim*.rs` and its help in `studio/ui-egui/help/bimcraft`.

The reference checkout is read-only at `/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/bimcraft`
(`bimcraft-v0.14.0`; tags `bimcraft-v0.12.1` and `v0.5.0` are present). `app/addons` is out of scope (AGENTS.md §15).
The top-level `app/help/*.md` are the English 0.14.0 topics; the per-language folders and `tests/tools` are fetched
with `git -C … sparse-checkout add` or `git show <tag>:<path>` when needed.

## The measured delta (0.5 → 0.12.1 → 0.14.0)

- JS code files (`app/**/*.js`, no help/lang/addons): 165 → 1,294 → 1,595; new code in 0.14.0: 17.3 MB.
- English help topics: 74 → 231 (157 new).
- Rust before this port: `cc-bim` and `cc-dwgview` complete at 0.5 (37,951 `.rs` lines, `docs/gaps.md` item 6).

The delta covers MEP (pipes/ducts, specs/spools/PCF, equipment, calculations, connections, routing, VRF fan coils,
pipe racks), electrical circuits, solar PV, energy/climate (EnergyPlus, heating/cooling loads, daylight factor,
climate futures, carbon/5D cost, time against fee, development appraisal), structure (beams, grids/columns,
footings/piles, frame analysis, concrete/seismic, load-bearing view, steel stairs), architecture (curtain systems,
walls from plans/drawings and wall tools, floors by outline/ramps, falls to drains, rooms/separators/finishes/tags,
families/family editor, parametric blocks, library types/kits/variants, symbol palette, profiles/sweeps, work plane,
pictures/guides, working style), documentation (documents DOCX/PDF, schedules/layouts, views/sheets, panel drawings,
drafting views, interior elevations, plan dimensions, sheet notes/legends, project information, specification, permit
package, verification, design checks/audit, IDS, clash fixes, issues/revisions, 4D schedule, project stages, LOD,
client pack, model dashboard, query, number by rule), scans/point clouds, links/project bundles, georeference,
units on import, undo across apps, USD/Collada/FBX, people/acoustics/furniture fit/planting, and the 0.14 additions
(curtains & blinds, drafting views, draw rooms in one step, furniture-fit-check, guide lines, IFC fix-ups, lightning
protection, pipe racks, plan dimensions, profiles/sweeps, responsibilities, snapping, split-view, sun shadows, trees
and planting, what-can-i-do, write-a-regulation-pack, my-objects).

## Slices

Each slice reads the reference module, ports its tests/cases first (or writes the Node oracle cases), implements the
Rust model in `cc-bim`, runs tests against the reference's expected values, adds the English (and, where the
release has them, es-MX) catalog keys, then updates the records.

| # | Slice | 0.14.0 modules | State |
|---|---|---|---|
| B1 | **Shared units table and preferences** — `UNITS` (69 rows with exact fractions, marks and sources), convert / parse / parseTo / format (ft-in, dms, slopes), marks, `$INSUNITS`, `UnitPrefs` on/star/choices/default unit | `app/unit-table.js`, `app/unit-prefs.js` | **landed engine** (FP14.bimcraft.1): `cc_bim::unit_table` + `unit_prefs`, 9 unit tests (JS oracle cases). Open: the Settings › General › Units dialog (`unit-settings.js`), localStorage bridge, fillSelect / limitSelect, and the shell.units.* words (not in this app's catalog) |
| B2 | **Number by rule engine** — pattern text and pieces ({counter}, {letter}, {level}, {room}, {roomTo}, {type}, {grid}, {prop}), render with the stem marker, ordering (reading/across/prop), plan with keepExisting/sameForLike/taken, cleanRule / cleanRules, nearestRooms, gridLabel, letters | `app/number-rules.js` | **landed engine** (FP14.bimcraft.2): `cc_bim::number_rules`, 4 tests mirroring `tests/tools/bimcraft-test/number-rules-test.mjs`; 77 `nr.*` keys added en + es-MX (es-MX falls back to English where the JS draft lacks them). Open: writing the marks into the model (`number-rules-model.js`), the panel and its command, the model-schedule UI |
| B3 | **Snap core and project-level undo reporter** — SNAP_KINDS/ranks/ANGLE_STEPS, effective(app, studio), current state, kindOn, parseAngle, store helpers; undo-report state machine (stepDone/undone/redone/probe/run) | `app/snap-core.js`, `app/undo-report.js`, `app/undo-hook.js` | **landed engine** (FP14.bimcraft.3): `cc_bim::snap_core`, `cc_bim::undo_report`, 5 tests from the JS snap settings cases and the reporter protocol; 77 `snap.*` keys added en + es-MX (English fallback in es-MX where the JS draft lacks them). Open: `snap-feats.js`/`model-tools.js` snapPoint integration, Settings › BimCraft snapping UI, storage wiring, the `undo-hook` window event mount and Studio journal bridge |
| B4 | **Studio Live pure helpers** — presence colours/cleanName/capBoxes/presenceBody/readPresence/pointsBox/boxRect/ease/cameraMark, follow viewBody/fitUnits/same2d/same3d/agoKey, class-room constants/wireOp/checkWireOps/agoParts | `app/live-presence.js`, `app/live-follow.js`, `app/live-classroom.js` | **landed engine** (FP14.bimcraft.4): `cc_bim::live_shared`, 3 tests with Node oracle values; 53 `live.cr.*`/`live.class.*`/`live.camera.*`/`live.presence.*` keys added en + es-MX. Open: DOM overlays, WebGL/three camera adapters, X25519/XChaCha20/HKDF class-room crypto, ClassStore (needs MessagePack), channel wiring |
| B5 | **Help topics and records** — copy the English help topics for the landing pieces and add their entries, plan/gaps/ROADMAP/CHANGELOG | `app/help/{number-by-rule,snapping,units-on-import}.md` | **landed** (FP14.bimcraft.5) |
| B6 | **Curtains and blinds (pure model)** — the document shape and cleaning, choice defaults, rod grouping, curtain figures (rod, drop, widths, cut, fabric, tape, hooks, panels), blind inside/over, rows per room and wall; 62 `cur.*` keys and the `curtains-and-blinds` help topic | `app/quantities/curtains.js` | **landed engine** (FP14.bimcraft.6): `cc_bim::curtains`, 3 tests from Node oracle values. Open: `curtains-model.js` (IFC `CadCraft_Curtains` pset read/save and the covering schedule), the dialog/panel and settings persistence |
| B7 | **Snap feature points** — `columnPts`, `featPoints` for columns, openings on straight and curved walls (the `wallGeom` of `model-arcs.js`: straight and bulge arcs), beams, floors, drafting lines and arcs/circles | `app/snap-feats.js`, `app/model-arcs.js` (`wallGeom`) | **landed engine** (FP14.bimcraft.7): `cc_bim::snap_feats`, 2 tests with Node oracle values (straight, curved, rotated, round, arc/circle). Open: connecting to `snapPoint`/`model-tools.js` and the plan tools |
| B8 | **Daylight factor core** — the exact section sky angle through triangles (`sectionTheta`, merged intervals), `meanReflectance`, `averageDF`, `band` and window `facing` | `app/daylight-bim.js` | **landed engine** (FP14.bimcraft.8): `cc_bim::daylight`, 2 tests with the JS `extra2-daylight` hand-worked cases and Node oracle values; 91 `day.*` keys en + es-MX and the `daylight-factor` help topic. Open: `gatherRooms`/`daylight`/`daylightCsv` (needs ifc-util geometry), the sky/sun/grid module, the panel and commands |
| B9 | **Daylight sky and VSC** — sky profiles across a window (`cut`, `profile`), `vsc`, `skyFraction`, `obstructionAngle`, `blockedAt`, clear-sky model (`clearSky`, `climateFor`), BRE `cOf` and `irc`, `frontTris` | `app/daylight-bim-sky.js` | **landed engine** (FP14.bimcraft.9): `cc_bim::daylight_sky`, 2 tests with Node oracle values (free facade 39.62 %, obstructed profile, clear sky, climate, table, IRC). Open: `gatherRooms`/`profileWindows`/`roomGrid`/`pointComponents`/`gridDaylight` model walk and solar day, the panel and commands |
| B10 | **Energy loads and envelope** — `kindOf`, `facingOf`, `uFromR`, `degreeDaysCsv`, `loads` (steady-state heat loss, degree-day year, cooling peak, solar), 0.14 `envelopeRows`/`envelopeTotals`, CSV cell escaping | `app/energy-bim.js` | **landed engine** (FP14.bimcraft.10): `cc_bim::energy`, 2 tests with Node oracle values; 94 `energy.*` keys en + es-MX and the `heating-and-cooling-loads` help topic. Open: `gatherEnergy`/`uValues`/`uOp`/`elementsCsv` model walk and `LAMBDA` material lookup, the panel and commands |
| B11 | **Full 0.14.0 catalog overlay** — every key the 0.14.0 English catalog adds to the 0.5 catalog (16,170 missing keys), verbatim in en and with the release es-MX text (English fallback where the JS es-MX draft lacks a key) | `app/lang/en.json`, `app/lang/es-MX.json` | **landed** (FP14.bimcraft.12): both files now carry all 19,363 0.14.0 English keys and the same key count in es-MX; existing 0.5 texts unchanged |
| B12 | **All 0.14.0 English help topics** — the 151 remaining top-level topics copied and the help table rebuilt with all 231 BimCraft topics (frontmatter sections valid; every `topic:`/`common:` link resolves to a shipped topic) | `app/help/*.md` | **landed** (FP14.bimcraft.13) |
| B13 | **MEP pipe specifications** — `cleanSpec`/`newSpec`/`duplicateSpec`, spec JSON and CSV in/out (`lengthMm`), validation and error keys, the in-force spec registry (sizes, material/size lookup, bend radius, stamp, per-service starting spec), and the 13 starter specs from `pipe-specs-data.js` | `app/mep/pipe-specs.js`, `app/mep/pipe-specs-data.js` | **landed engine** (FP14.bimcraft.14): `cc_bim::pipe_specs` + embedded starter JSON, 2 tests from the JS `pipespecs` data section (CSV/JSON/round-trip/errors/starters/registry). Open: `pipe-specs-model.js` (pset save/read in the model), `pipes.js`/`mep-model.js` run integration, IFC type/segment writing, the UI |
| B14 | **MEP duct friction and equal-friction sizing** — `reynolds`, Colebrook, Altshul–Tsal, `roundLoss`, `diameterFor`, Huebscher/Heit-Diaz equivalents, stocked sizes, `sizeSection`, `sectionLoss` | `app/mep/sizing.js` | **landed engine** (FP14.bimcraft.15): `cc_bim::mep_sizing`, 2 tests with Node oracle values. Open: `flow.js`/`network.js`/`mep-calc.js` network hydraulics and the calculations UI |
| B15 | **MEP fixtures, in-line components, network and carriers** — fixture table (IFC/UHC/DFU/DN/trap), inline valve/strainer/damper table and lengths, network graph/tree/accumulation/path, conduit/tray fill and cable list parsing (plus carrier routing and schedule rows) | `app/mep/fixtures.js`, `inline.js`, `network.js`, `carrier.js` | **landed engine** (FP14.bimcraft.16): `cc_bim::mep_fixtures`, `mep_inline`, `mep_network`, `mep_carrier`, 4 tests from Node oracle/eg-mep values. Open: `equipment.js`/`equip-more.js`, `flow.js`/`carrier` IFC model reads, spools/PCF/pipe racks/VRF and the UI |
| B16 | **MEP steel spools and duct cut list** — `spooled`/`spoolPrefix`, `partSpans`, `planSpools` (field welds, spool max, auto cuts/breaks), `assignSpools` ids, `ductCutList`, `csvOf` | `app/mep/spools.js` | **landed engine** (FP14.bimcraft.17): `cc_bim::mep_spools`, 1 test from Node oracle values. Open: pset read/write, spool sheet/bill of materials, layout/model integration, PCF, pipe racks/VRF and the UI |
| B17 | **Solar sun and PV strings** — NOAA sun position and day of year, site frame, solar→clock, sun at solar hour, daily extraterrestrial, Erbs diffuse fraction, Collares-Pereira & Rabl day irradiance (clear/monthly), POA with ASHRAE IAM; PV module temperature, string window, string design (MPPT spread, checks/problems, DC/AC) | `app/render/sun.js`, `app/pv-sun.js`, `app/pv-string.js` | **landed engine** (FP14.bimcraft.18): `cc_bim::sun`, `pv_sun`, `pv_string`, 3 tests from Node oracle values. Open: `pv.js` roof/ground planning, `pv-calc` IFC model walk, `pv-yield`/`pv-shade`/`pv-oneline` and UI |
| B18 | **Development appraisal (0.14 MW.132)** — `parseFigure`, `mergeAreas`, `appraise` (build/value/basis, missing/lacks, fees/other/contingency/finance, cost/profit/break-even), `optionAreas`, `modelAreas`, rates CSV in/out, report rows/CSV | `app/appraisal.js` | **landed engine** (FP14.bimcraft.19): `cc_bim::appraisal`, 2 tests from `appraisal-test.mjs` sums/areas/CSV. Open: the panel/dialog and CSV file dialogs, print through the app UI |
| B19 | **Structure ASCE 7 loads, drift and combinations** — `approxPeriod`, `cuFactor`, `periodUsed`, `seismicCs`, `exponentK`, `elf` (base shear/storey forces), `floorCase`, `driftCheck`; LRFD/ASD `asce7Combos` (wind/seismic ±, overstrength, warnings) | `app/frame/loads-asce7.js`, `app/frame/combos-asce7.js` | **landed engine** (FP14.bimcraft.20): `cc_bim::frame_asce7`, 2 tests from Node oracle values. Open: `wind-asce7`/`seismic-asce7`/`spectrum-asce7`, frame solving/FEM, frame members/design checks, UI |
| B20 | **Wiring helpers** — display units (`fmtLen`, marks, coords/small numbers, areas/volumes, `localizeLengths`/`localizeQuantities`, paper labels, CRS notes, `fmtShop`/`onStep`), number-rule model half (`marksOp` plan, saved-rules JSON), curtains pset text (`CadCraft_Curtains` read/save JSON and format) | `app/display-units.js`, `app/number-rules-model.js`, `app/curtains-model.js` | **landed engine** (FP14.bimcraft.21): `cc_bim::display_units`, `number_rules_model`, `curtains_model`, 4 tests from Node oracle/JS cases. Open: the IFC/tag write paths, unit dialog, UI commands |
| B21 | **Electrical conductor wire sizing** — resistance from physics (copper/aluminium, temperature, factor), current (1/3-phase), voltage drop, chain drop along taps, size parsing (metric/AWG/kcmil), ampacity CSV parse, `pickSize` (drop + table) | `app/elec-wire.js` | **landed engine** (FP14.bimcraft.22): `cc_bim::elec_wire`, 2 tests from Node oracle values. Open: `elec-loads`, circuits/panel schedule model walk, `elec-wire` IFC model half and UI |
| B22 | **MEP hydraulic/duct network flow** — Hazen–Williams/Darcy water, velocity, fixture-unit curves (`cleanCurve`, `parseCurveText`, `demandFor`), fittings and junctions, `analyzePipes` (needs/status/path pressure/short), `analyzeDucts` (flow/size/need diameter/aspect/damper/fan) | `app/mep/flow.js` | **landed engine** (FP14.bimcraft.23): `cc_bim::mep_flow`, 2 tests from Node oracle values. Open: model run loading/writing, panel/UI wiring |
| B23 | **Climate futures and electrical room loads** — climate scenario JSON/CSV parse, interpolation/held ends, future flood; electrical room polygon/area, natural tag order, room loads by circuit, outside/total (devices/levels/worlds handed in) | `app/climate.js`, `app/elec-loads.js` | **landed engine** (FP14.bimcraft.24): `cc_bim::climate`, `elec_loads`, 2 tests from Node oracle/JS cases. Open: model device/level reads, energy/climate panels and CSV dialogs |
| B24 | **Embodied-carbon factor table** — 19 labelled starter rows, strict `cleanRow` codes, `mergeTable` origins, JSON/CSV table round trips with formula guard, keyword whole-word matching (longest keyword, class filter) | `app/carbon-factors.js` | **landed engine** (FP14.bimcraft.25): `cc_bim::carbon_factors`, 1 test from `eg-carbon-test.mjs` table section. Open: `carbon.js` engine/items/problems/CSV and carbon-5D/model walk/UI |
| B25 | **Embodied-carbon engine** — items from takeoff lines, `calcCarbon` (kgCO2e A1–A3/A4/A5 by material/class/storey, totals/per m², unmatched/missing/gaps/unchecked), problems and CSV | `app/carbon.js` | **landed engine** (FP14.bimcraft.26): `cc_bim::carbon`, 1 test from `eg-carbon-test.mjs` hand-worked cases. Open: `carbon-calc.js` model walk, carbon-5D panels/CSV dialogs |
| B26 | **Carbon model-walk core and daylight results/CSV** — mesh volume, element records→items (Qto volume/area/length, material shares, geometry volume, factor override), carbon settings pset read/validation, floor areas, `calcCarbonModel`; daylight R/glazed/ADF/band and CSV with heading guard | `app/carbon-calc.js`, `app/daylight-bim.js` | **landed engine half** (FP14.bimcraft.27): `cc_bim::carbon_model`, `daylight_bim`, 2 tests from Node oracle/JS cases. Open: IFC reader traversal (`readElements`, `gatherRooms` geometry, `productTriangles`), `setCarbonSettings` write op, carbon-5D panels/commands |
| B27 | **MEP port connection helpers** — joined port size comparison (nominal or mm, pipe/duct shapes), IFC port kind + system key maps, connected element pairs from the relation lists | `app/mep/connections.js`, `app/mep/ports.js` | **landed engine half** (FP14.bimcraft.28): `cc_bim::mep_connections`, 1 test from JS cases. Open: IFC port/run/equipment reads, full checkConnections, port writes, UI |
| B28 | **Carbon IFC reader and write ops** — `qtoOf`/Qto quantities, material layer set/list/constituents/profiles shares, type material fallback, storeys/assemblies, geometry volume via product triangles, settings/floor-area reads, `setCarbonSettings` and `setElementFactor` pset writes | `app/carbon-calc.js` (IFC half) | **landed engine** (FP14.bimcraft.29): `cc_bim::carbon_ifc`, 1 test on the bundled house sample (walls/Qto/material shares, spaces floor area, pset writes/readback). Open: carbon-5D panels/commands, SPA wiring |
| B29 | **Carbon model wrapper and running total on the IFC reader** — `calcCarbonModel` (settings + elements/override + floor area + engine/problems) and `carbonTotal` (kg, per m², mass, modules, unmatched/missing/empty) | `app/carbon-calc.js` (model wrapper) | **landed engine** (FP14.bimcraft.30): `cc_bim::carbon_ifc` additions, 1 new test on the house sample plus item/row override. Open: carbon-5D panels/commands and SPA wiring |
| B30 | **Energy U-values read and uOp write** — `lambdaOf`/LAMBDA table, Pset common names, `uValues` model read (element/type ThermalTransmittance, material layers with ISO 6946 surface resistances, default U, shared-set count, work/R), `uOp` write/remove on Pset_<Class>Common | `app/energy-bim.js` (U-value half) | **landed engine** (FP14.bimcraft.31): `cc_bim::energy_bim`, 1 test on the house sample. Open: `gatherEnergy` ray walk, energy panels/commands, time-vs-fee/EnergyPlus |
| B31 | **Electrical devices read** — device table (33 kinds, mount/prefix/height/IFC classes), isLight/isSwitch/isBoard/volts/default height, `CadCraft_Electrical` pset → DeviceRead, `readDevices` over the model writer sorted by tag, DeviceIn conversion for room loads | `app/res-elec.js` (device table/read half) | **landed engine** (FP14.bimcraft.32): `cc_bim::res_elec`, 1 test from table/pset values + house empty read. Open: symbol geometry, writing/sync/host links, circuits/panels, UI |
| B32 | **Daylight geometry primitives** — triangle bounding box/area+normal, closest point on triangle, nearest point on shell, `facing` thinnest level direction | `app/daylight-bim.js` (geometry helpers) | **landed engine half** (FP14.bimcraft.33): `cc_bim::daylight_bim` additions, 1 test. Open: `gatherRooms` IFC product-triangle walk (uses these helpers), setup/panels |
| B33 | **Daylight gatherRooms IFC walk** — all product triangles via productTriangles (scaled to metres), IfcSpace shell areas (floor/ceiling/wall), storeys via containment/aggregation, window facing/room assignment within NEAR, five-section sky angle θ through blocking elements, roof/unassigned lists, daylight/CSV conversion | `app/daylight-bim.js` (`gatherRooms`) | **landed engine** (FP14.bimcraft.34): `cc_bim::daylight_ifc`, 1 test on the house sample (5 rooms, window angles, areas). Open: daylight setup panels/commands, SPA wiring |
| B34 | **Energy gatherEnergy ray walk** — room-shell pieces at a spacing, outward rays (bounding elements, REACH/REACH_UP), adjacent/ground/outside/open classification, windows/doors resized from the wall they sit in, per-part mean outward direction, room floor area/volume/ids, EnergyRoom conversion | `app/energy-bim.js` (`gatherEnergy`) | **landed engine** (FP14.bimcraft.35): `cc_bim::energy_gather`, 1 test on the house sample. Open: energy setup panels/commands, SPA wiring, climate run/time-vs-fee |
| B35 | **Energy setup/command half** — saved-state validation (input limits, typed lambdas, weather source), `setEnergyInputs`, R-value display units/text, thickness text, and the panel Run command chaining gatherEnergy → uValues → loads | `app/energy-bim-ui.js` (setup/command half) | **landed engine** (FP14.bimcraft.36): `cc_bim::energy_setup`, 1 test (settings, limits, full house panel command). Open: egui panels/SPA wiring, solar peaks UI |
| B36 | **Daylight and carbon panel command halves** — daylight saved inputs/limits, CSV command (inputs JSON/heading/band words), window sky profiles (frontTris → profile → obstruction angle → VSC); carbon pane load state, Check status, new row, import merge/JSON-CSV dispatch, save filter, three exports | `app/daylight-bim-ui.js`, `app/carbon-ui.js` (pure halves) | **landed engine** (FP14.bimcraft.37): `cc_bim::daylight_setup`, `carbon_panel`, 2 tests on the house sample. Open: egui/SPA panels; MEP equipment/PCF/connections/routing |
| B37 | **MEP equipment catalogue and ports** — 15 generic kinds (base + equip-more), steel NPS OD table, typed-value checks (lengths/nps/systems/choices/fit), built w/d/h/ports for each kind, placed ports with rotation, port JSON | `app/mep/equipment.js`, `app/mep/equip-more.js` (pure catalog/build) | **landed engine** (FP14.bimcraft.38): `cc_bim::mep_equipment`, 1 test from JS cases. Open: solids/mesh/LibraryCraft item, oem family kind, equipment schedule/read/write, UI |
| B38 | **OEM MEP families** — family slug/free id, port/family strict cleaning (limits, body, ports, purchase), registry (set/model/by-id), mesh box/plan hull, inline frame/placement, size fit, LibraryCraft family item, box body to mesh | `app/mep/oem-families.js` | **landed engine** (FP14.bimcraft.39): `cc_bim::mep_oem`, 1 test from JS cases. Open: OEM model writing/reading (`oem-families-model.js`), equipmentItem mesh/library builder, UI |
| B39 | **OEM family model read/write** — `family_value` JSON, `sync_families` (index + per-family psets read/clean, cap 40), `save_family_model` (revision bump, F_<id> + index psets, registry in force, `mep.oem.err.many`), `remove_family_model` (in-use refusal, clear pset, index, registry) | `app/mep/pipe-specs-model.js` (family pset half) | **landed engine** (FP14.bimcraft.40): `cc_bim::mep_oem` additions, 1 test on the house sample (save/sync/revision/remove). Open: familyUse/in-use counting from runs/equipment, regen, UI |
| B40 | **EquipmentItem solid/mesh/LibraryCraft builder** — closed solids for the 15 generic kinds, 16-sided cylinder mesh, boxes/cylinders mesh, plan entities, IFC class/predefined, params/source attrs/ports, LibraryCraft item JSON | `app/mep/equipment.js`, `equip-more.js` (`equipmentItem`) | **landed engine** (FP14.bimcraft.41): `cc_bim::mep_equipment` additions, 1 test (AHU/fan mesh counts, radiator/manifold classes). Open: oem family kind, equipment schedule/model read/write, UI |
| B41 | **Equipment model read and schedule** — `CadCraft_MepEquipment` pset → ReadEquipment (checked values/pose/tag), class traversal, `equipmentSchedule` grouping by kind+values with outline/port counts, kind/values sorting | `app/mep/equipment.js` (`readEquipment`, `equipmentSchedule`) | **landed engine** (FP14.bimcraft.42): `cc_bim::mep_equipment` additions, 1 test. Open: place/change/remove, writePorts/portsOfElement, type sharing, shapes, UI |
| B42 | **Equipment ports write/read** — `writePorts` (IfcDistributionPort under the element placement, IFC4 flow/kind/system enums, IFC2X3 connects-port relation, `CadCraft_Port` sets, nested relation), `portsOfElement`, system key→IFC enum mapping | `app/mep/equipment.js` (`writePorts`, `portsOfElement`, sysType) | **landed engine** (FP14.bimcraft.43): `cc_bim::mep_equipment` additions, 1 test on the house wall (port psets, relations, enums). Open: place/change/remove equipment, type sharing, shape/sets/systems/regen, UI |
| B43 | **Equipment types, pset and removal** — equipment class table, shared type key/ensure (`CadCraft_MepEquipment.Key`), drop-unused-types, `CadCraft_MepEquipment` pset write, `removeEquipment` (elements + ports + unused types) | `app/mep/equipment.js` (`typeFor`, `dropUnusedTypes`, `writeSets`, `removeEquipment`) | **landed engine** (FP14.bimcraft.44): `cc_bim::mep_equipment` additions, 1 test on the house. Open: placeEquipment/changeEquipment, shape/sets/systems/regen, UI |
| B44 | **Equipment placement** — `placeEquipment`: shared equipment type, occurrence with own body/footprint rep (Tessellation/Brep), containment/type relations, equipment/library psets, ports rewritten through writePorts, one journaled change | `app/mep/equipment.js` (`placeEquipment`, writeBody, shape) | **landed engine** (FP14.bimcraft.45): `draw::place::Placer::place_equipment_item`, 1 test on the house (AHU occurrence/class/psets/5 ports). Open: systems assignment & regenMep, changeEquipment, OEM kind, UI |
| B45 | **Equipment change** — `changeEquipment` for move/turn/tag/name/values: placement moved, tag/name touched, body/footprint rewritten, type re-linked (old relation pruned, new type by values, unused types dropped), psets updated, ports remade; unknown guid/kind-change refusals | `app/mep/equipment.js` (`changeEquipment`) | **landed engine** (FP14.bimcraft.46): `draw::place::Placer::change_equipment_item`, 1 test on the house (move, resize, retag, type change, ports remade, refusals). Open: kind replacement/retype, systems assignment & regenMep, OEM kind, UI |

### Remaining slices (not started here)

The rest of the measured delta is still at 0.5. In rough order (largest first): MEP (pipes/ducts, specs/spools/PCF,
equipment, calculations, connections, routing, VRF fan coils, pipe racks); energy/climate (EnergyPlus, heating and
cooling loads, daylight factor/sky/grid, climate futures, carbon/5D cost, time-vs-fee, development appraisal);
structure (beams, grids/columns, footings/piles, frame/FEM analysis, concrete & seismic, load-bearing view, steel
stairs); electrical circuits & lightning protection; solar PV; architecture (curtain systems/walls from plans and
drawings, wall tools/shape/assemblies/finishes, floors by outline/ramps, falls to drains, rooms/separators/finishes/
tags, families/family editor, parametric blocks, library types/kits/variants, symbol palette, profiles/sweeps, work
plane, guides, pictures, working style); documentation (documents from the model DOCX/PDF, schedules/layouts,
views/sheets, panel drawings, drafting views, interior elevations, plan dimensions, sheet notes/legends, project
information, specification, permits, verification, design checks/audit, IDS, clash fixes, issues/revisions, 4D
schedule, project stages, LOD, client pack, model dashboard, query, number-by-rule UI/write); context (scans/point
clouds, links/project bundles, georeference/coordinates, units on import UI, USD/Collada/FBX, people/acoustics/
furniture fit/planting); the 0.14 additions (curtains & blinds, drafting views, draw rooms in one step,
furniture-fit-check, guide lines, IFC fix-ups, lightning protection, pipe racks, plan dimensions, profiles/sweeps,
responsibilities, snapping UI, split-view, sun shadows, trees and planting, what-can-i-do, write-a-regulation-pack,
my-objects); the copies of the other shared modules (`my-objects`, `split-view`, `shell-mount`, `workspace`,
`viewports-four`, `usd`); the remaining UI panels/dialogs/tools and the full 157 new help topics / language
catalogs. None of the remaining slices should be reported as done until its engine, commands and tests land.

## Rules for every slice

The rules of `docs/forward-port-0.12.1.md` hold unchanged: the reference module is read as source, behaviour is
pinned by ported/Node-oracle tests before the Rust lands, a command has `params` documentation, an `enabled` reason
and a test, and the workspace keeps compiling. One commit per task id, `FP14.bimcraft.<n>`, made as CadCraft
<ddgconsultant@getcadcraft.com>, no trailers. Shared core files are touched only when unavoidable and each change
is listed in the final report. Build with the per-worktree target directory
`CARGO_TARGET_DIR=/media/erkinalp/SteamLibrary/work/targets/bimcraft`, `CARGO_BUILD_JOBS=1..2`,
`CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`; after a rustc SIGSEGV clear the failing crate's artifacts
before retrying (the host has sporadic SIGSEGVs under heavy builds).

## Spec gaps / decisions recorded while landing B1–B4

- `unit_table`: the JS regexes were ported with the Rust `regex` crate; `feetInches`'s look-ahead minus replacement
  is spelled as a capture replacement (`\s*-\s*(\d+\s*/)` → ` $1`) with the same result on the oracle cases.
  `format` uses the port's existing JS `toFixed`/`Number` helpers (`crate::js`) so the rounding matches V8.
- `unit_prefs`: the DOM half (`fillSelect`, `limitSelect`, dispatchEvent/storage listeners) is not in `cc-bim`; the
  saved shape and the pure preference operations are. `UnitPrefs::from_json` de-duplicates ids and bounds them to
  the kind's table rows (the JS filter keeps duplicates in storage; every reader uses a Set or table order, so the
  observed behaviour is identical).
- `number_rules`: elements carry `props: BTreeMap<String, String>` in the engine API (the JS object may hold
  numbers; `String(v)` is applied by the caller). The natural collation uses the crate's existing JS
  `localeCompare(..., {numeric:true})` helper.
- `snap_core`: the localStorage-like `store(storage,key)` is split into `store_get`/`store_text`; the storage object
  and event listeners stay in the UI. The module's thread-local/global `current()` is a mutex-guarded process value
  (same as the page's one module instance); tests reset it.
- `undo_report`: `run` takes a closure that performs the undo and returns the stack depth afterwards (Rust's
  borrow checker cannot share two mutable closures over one stack); the event/reply shape and the "moved" /
  "failed" rules are unchanged.
- `live_shared`: `presenceBody`/`readPresence`/`viewBody` return `serde_json::Value` in the JS JSON shape;
  `WireOp` maps `Uint8Array` to `Vec<u8>`; `checkWireOps` checks the same length/kind limits (including the
  two-character kind limit). The class-room crypto and MessagePack store are open (remaining B4 follow-up).
- Language: the 0.14.0 app catalog was read at `app/lang/en.json` and `app/lang/es-MX.json`. New keys were added
  only for the landed engines, verbatim from the release; where the JS es-MX draft lacks a key the English text is
  used so the Rust catalog keeps its existing en/es-MX key parity. Existing 0.5 keys were not reworded.
- Help: all 231 English 0.14.0 topics are now in `studio/ui-egui/help/bimcraft` and registered in the shared
  `studio/ui-egui/src/help_files.rs` table (they document features whose engine/UI slices are still open, as noted in
  `docs/gaps.md`).

## Verification run (2026-12-14)

- `CARGO_TARGET_DIR=/media/erkinalp/SteamLibrary/work/targets/bimcraft CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 RUST_MIN_STACK=268435456 cargo test -p cc-bim --lib --locked`
  → **123 passed, 0 failed** (41 pre-existing 0.5 tests + 82 new test functions: `unit_table` 6, `unit_prefs` 3,
  `number_rules` 4, `snap_core` 3, `undo_report` 2, `live_shared` 3, `curtains` 3, `snap_feats` 2, `daylight` 2,
  `daylight_sky` 2, `energy` 2, `pipe_specs` 2, `mep_sizing` 2, `mep_fixtures` 1, `mep_inline` 1, `mep_network` 1,
  `mep_carrier` 1, `mep_spools` 1, `sun` 1, `pv_sun` 1, `pv_string` 1, `appraisal` 2, `frame_asce7` 2, `display_units` 2,
  `number_rules_model` 1, `curtains_model` 1, `elec_wire` 2, `mep_flow` 2, `climate` 1, `elec_loads` 1, `carbon_factors` 1,
  `carbon` 1, `carbon_model` 1, `daylight_bim` 2, `mep_connections` 1, `carbon_ifc` 2, `energy_bim` 1, `res_elec` 1,
  `daylight_ifc` 1).
- `cargo clippy -p cc-bim --lib --tests --locked -- -D warnings` → clean; `cargo fmt --all -- --check` → clean.
- Node oracle cases were generated with `node --input-type=module` against `app/unit-table.js`,
  `app/number-rules.js` and the JS test `tests/tools/bimcraft-test/number-rules-test.mjs`, `app/snap-core.js`,
  `app/snap-feats.js`, `app/quantities/curtains.js`, `app/daylight-bim.js`, `app/daylight-bim-sky.js`, `app/live-presence.js`,
  `app/live-follow.js`, `app/live-classroom.js` and `app/energy-bim.js`.
