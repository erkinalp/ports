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

The features under "0.14.0 forward-port" are ported in the same way from **CadCraft 0.14.0** — the same repository, tag
`cadcraft-v0.14.0` (published 2026-12-11), Apache-2.0. The strings that release added are in
`assets/lang/cadcraft/0.14.0/en.json` (see `ASSETS.md`); where that release's own tests had no case for a command, the
expected values in this repository's tests come from running the release's modules under `node` on the same input.

The features under "0.14.2 forward-port" are ported in the same way from **CadCraft 0.14.2** — the same repository, tag
`cadcraft-v0.14.2` (published 2026-12-13), Apache-2.0 — and its shared shell (`devshell/site/` at the same tag). The
strings that release added are in `assets/lang/cadcraft/0.14.2/en.json` (see `ASSETS.md`).

The rest of the port follows CadCraft 0.5 (the build this fork started from), and the applications, names and marks are
CadCraft's own. Third-party code and assets are listed in `THIRD_PARTY.md` and `ASSETS.md` respectively.

## 2026-12-14 — BimCraft 0.14.0 forward-port: shared engines, curtains, snap, daylight, energy, full catalog/help, MEP pipe specs, duct sizing, fixtures, network, carriers, spools solar PV, development appraisal and ASCE 7 structure loads wiring helpers and electrical wire and MEP flow, climate, electrical loads, carbon factors/engine and carbon model core, MEP connection helpers and carbon IFC reader/writer model wrapper and energy U-values and electrical device reads daylight geometry gatherRooms, gatherEnergy energy setup command and daylight/carbon panel commands and MEP equipment, OEM families and OEM model read/write and equipmentItem and equipment read/schedule and port writing, types/sets/removal and placement and changeEquipment and MEP systems and equipment kind replacement and wind/seismic values and steel stair shape and pipe tables and BR/ACR pipes wrapper and ports and run following the router the network router and the reroute planner (FP14.bimcraft.1–57)

The plan and measured delta are in `docs/forward-port-bimcraft-0.14.md`; open items are in `docs/gaps.md` under BimCraft.
Reference: `github.com/getcadcraft/bimcraft`, tag `bimcraft-v0.14.0`, Apache-2.0; its 0.14.0 modules and catalog were
read as source and checked under Node. Task ids `FP14.bimcraft.<n>`.

- **Shared units** (FP14.bimcraft.1): `cc_bim::unit_table` (`unit-table.js`: 69-row exact table, marks, factor/exact,
  convert, toBase/fromBase, unitOfMark, readNumber, parse/parseTo including feet-inches, DMS and slopes, format, DXF
  `$INSUNITS`) and `cc_bim::unit_prefs` (`unit-prefs.js`: the saved `on`/star shape, unitsOn/isOn/starOf/setOn/setStar/
  resetUnits/choices/defaultUnit).
- **Number by rule** (FP14.bimcraft.2): `cc_bim::number_rules` (`number-rules.js`: parsePattern, render with the stem
  marker, letterOf/counterOf, orderElements reading/across/prop, planNumbers with keepExisting, sameForLike and taken,
  cleanRule/cleanRules, nearestRooms, gridLabel); 77 `nr.*` keys from the 0.14.0 catalog (en + es-MX).
- **Snap core and undo reporter** (FP14.bimcraft.3): `cc_bim::snap_core` (`snap-core.js`: SNAP_KINDS/ranks,
  ANGLE_STEPS, effective(app, studio), current/setCurrent/kindOn, parseAngle, store helpers) and `cc_bim::undo_report`
  (`undo-report.js`: stepDone/undone/redone/probe/run state machine with "moved"/"failed"); 77 `snap.*` keys.
- **Studio Live pure helpers** (FP14.bimcraft.4): `cc_bim::live_shared` (`live-presence.js`, `live-follow.js`,
  `live-classroom.js` pure halves: personColour/cleanName/capBoxes/presenceBody/readPresence/pointsBox/boxRect/ease/
  cameraMark, viewBody/fitUnits/same2d/same3d/agoKey, class-room constants/wireOp/checkWireOps/agoParts); 53 `live.*`
  keys.
- **Help and records** (FP14.bimcraft.5): the English `number-by-rule`, `snapping` and `units-on-import` topics are in
  the help table; plan, gaps, ROADMAP and this section record the landings. Tests: `cc_bim --lib` 62 passed (21 new).
- **Curtains and blinds** (FP14.bimcraft.6): `cc_bim::curtains` (`quantities/curtains.js`: the `CadCraft_Curtains`
  document cleaning and errors, choice defaults, rod groups by share gap, curtain figures (rod, drop, widths, cut,
  fabric, tape, hooks, panels), blind inside/over, rows per room and wall); 62 `cur.*` keys from the 0.14.0 catalog
  (en + es-MX) and the `curtains-and-blinds` English help topic. Tests: `cc_bim --lib` 65 passed (24 new).
- **Snap feature points** (FP14.bimcraft.7): `cc_bim::snap_feats` (`snap-feats.js` and the straight/curved `wallGeom`
  of `model-arcs.js`: column centres/corners, opening edges/centres on straight and curved walls, beam ends/middles,
  floor corners/edge middles, drafting-line and arc/circle points). Tests: `cc_bim --lib` 67 passed (26 new).
- **Daylight factor core** (FP14.bimcraft.8): `cc_bim::daylight` (`daylight-bim.js` pure half: exact section sky angle
  through triangles with merged blocked intervals, mean reflectance, average daylight factor, bands, window
  facing); 91 `day.*` keys and the `daylight-factor` English help topic. Tests: `cc_bim --lib` 69 passed (28 new).
- **Daylight sky and VSC** (FP14.bimcraft.9): `cc_bim::daylight_sky` (`daylight-bim-sky.js` pure half: `cut`/`profile`,
  `vsc` with the 39.62 % free-facade result, `skyFraction`, `obstructionAngle`, `blockedAt`, `clearSky`, `climateFor`,
  BRE `cOf`, `irc`, `frontTris`). Tests: `cc_bim --lib` 71 passed (30 new).
- **Energy loads and envelope** (FP14.bimcraft.10): `cc_bim::energy` (`energy-bim.js` pure half: `kindOf`, `facingOf`,
  `uFromR`, `degreeDaysCsv`, `loads`, `envelopeRows`/`envelopeTotals`, CSV cell escaping); 94 `energy.*` keys and the
  `heating-and-cooling-loads` help topic. Tests: `cc_bim --lib` 73 passed (32 new).
- **Full 0.14.0 catalog overlay** (FP14.bimcraft.12): every key the 0.14.0 catalog adds to the 0.5 catalog is now in
  `assets/lang/bimcraft/en.json` and `es-MX.json` (16,170 added keys; es-MX uses the release draft where it has the
  key and English where it does not); existing 0.5 keys unchanged.
- **All English help topics** (FP14.bimcraft.13): the remaining 151 top-level 0.14.0 help topics are copied into
  `studio/ui-egui/help/bimcraft` and the shared help table registers all 231 BimCraft topics; frontmatter sections and
  `topic:`/`common:` links resolve.
- **MEP pipe specifications** (FP14.bimcraft.14): `cc_bim::pipe_specs` (`mep/pipe-specs.js` + `pipe-specs-data.js`: spec
  clean/validate, JSON + CSV in/out with typed lengths, duplicate/new, error keys, in-force registry and 13 starter specs
  embedded from the release data). Tests: `cc_bim --lib` 75 passed (34 new).
- **MEP duct sizing** (FP14.bimcraft.15): `cc_bim::mep_sizing` (`mep/sizing.js`: Reynolds, Colebrook, Altshul–Tsal,
  round-duct friction loss, diameter bisection, rectangular/oval circular equivalents, stocked round sizes,
  equal-friction `sizeSection` and `sectionLoss`). Tests: `cc_bim --lib` 77 passed (36 new).
- **MEP fixtures, inline components, network and carriers** (FP14.bimcraft.16): `cc_bim::mep_fixtures`,
  `mep_inline`, `mep_network`, `mep_carrier` (`mep/fixtures.js`, `inline.js`, `network.js`, `carrier.js`: fixture table,
  in-line valve/strainer/damper lengths, network graph/tree/accumulation/path, conduit/tray fill, cable routing and
  schedule/CSV parsing). Tests: `cc_bim --lib` 81 passed (40 new).
- **MEP steel spools** (FP14.bimcraft.17): `cc_bim::mep_spools` (`mep/spools.js` planning half: `spooled`/prefix,
  part spans along the run, field-weld and spool-max cuts/breaks, spool assignment/ids, duct cut list and CSV cells).
  Tests: `cc_bim --lib` 82 passed (41 new).
- **Solar sun and PV strings** (FP14.bimcraft.18): `cc_bim::sun`, `pv_sun`, `pv_string` (`render/sun.js`, `pv-sun.js`,
  `pv-string.js`: NOAA sun position, solar-day irradiance (clear/monthly), POA/IAM, string window and design with
  checks/problems and DC/AC). Tests: `cc_bim --lib` 85 passed (44 new).
- **Development appraisal** (FP14.bimcraft.19): `cc_bim::appraisal` (`appraisal.js`: figures, area merge, appraisal sums
  and break-even, option/model areas, rates CSV, report rows/CSV). Tests: `cc_bim --lib` 87 passed (46 new).
- **Structure ASCE 7 loads and combinations** (FP14.bimcraft.20): `cc_bim::frame_asce7` (`frame/loads-asce7.js`,
  `combos-asce7.js`: period/cu/Cs, ELF storey forces, floor cases, drift check, LRFD/ASD combinations with overstrength
  and warnings). Tests: `cc_bim --lib` 89 passed (48 new).
- **Wiring helpers** (FP14.bimcraft.21): `cc_bim::display_units` (`display-units.js`: lengths/areas/volumes, localization,
  paper/CRS/shop figures), `number_rules_model` (mark plan, saved-rules JSON), `curtains_model` (pset text read/save).
  Tests: `cc_bim --lib` 93 passed (52 new).
- **Electrical wire** (FP14.bimcraft.22): `cc_bim::elec_wire` (`elec-wire.js`: resistance/current/drop/chain, metric/AWG/
  kcmil sizes, ampacity CSV, pickSize). Tests: `cc_bim --lib` 95 passed (54 new).
- **MEP hydraulic/duct flow** (FP14.bimcraft.23): `cc_bim::mep_flow` (`mep/flow.js`: Hazen–Williams/Darcy water,
  fixture-unit curves/demand, fittings/junctions, analyzePipes and analyzeDucts). Tests: `cc_bim --lib` 97 passed (56 new).
- **Climate futures and electrical loads** (FP14.bimcraft.24): `cc_bim::climate` (`climate.js`: scenario JSON/CSV,
  scenarioAt, futureFlood), `elec_loads` (`elec-loads.js`: room polygons, loads by circuit/outside/total). Tests: `cc_bim --lib` 99 passed (58 new).
- **Embodied-carbon factor table** (FP14.bimcraft.25): `cc_bim::carbon_factors` (`carbon-factors.js`: starter rows,
  cleanRow, mergeTable, JSON/CSV round trips, guard/unguard, matchRow). Tests: `cc_bim --lib` 100 passed (59 new).
- **Embodied-carbon engine** (FP14.bimcraft.26): `cc_bim::carbon` (`carbon.js`: itemsFromLines, calcCarbon,
  carbonProblems, carbonCsv). Tests: `cc_bim --lib` 101 passed (60 new).
- **Carbon model core and daylight results** (FP14.bimcraft.27): `cc_bim::carbon_model` (`carbon-calc.js` record/
  settings/floor-area/calc half) and `daylight_bim` (`daylight-bim.js` daylight results and CSV). Tests: `cc_bim --lib`
  103 passed (62 new).
- **MEP port connection helpers** (FP14.bimcraft.28): `cc_bim::mep_connections` (`mep/connections.js`, `mep/ports.js`:
  size mismatch, port kinds/systems, connected pairs). Tests: `cc_bim --lib` 104 passed (63 new).
- **Carbon IFC reader and write ops** (FP14.bimcraft.29): `cc_bim::carbon_ifc` (`carbon-calc.js` IFC half: readElements
  traversal/material layer sets/Qto/floor area, setCarbonSettings and setElementFactor psets). Tests: `cc_bim --lib` 105 passed (64 new).
- **Carbon model wrapper and total** (FP14.bimcraft.30): `carbon_ifc::calc_carbon_model_ifc` and `carbon_total_ifc`
  (`carbon-calc.js` model wrapper). Tests: `cc_bim --lib` 106 passed (65 new).
- **Energy U-values and uOp** (FP14.bimcraft.31): `cc_bim::energy_bim` (`energy-bim.js` U-value half: lambda table,
  uValues model read, uOp pset write/remove). Tests: `cc_bim --lib` 107 passed (66 new).
- **Electrical devices read** (FP14.bimcraft.32): `cc_bim::res_elec` (`res-elec.js`: device table, Electrical pset read,
  readDevices, DeviceIn). Tests: `cc_bim --lib` 108 passed (67 new).
- **Daylight geometry primitives** (FP14.bimcraft.33): `cc_bim::daylight_bim` (bbox, tri area/normal, closest on triangle,
  nearest on shell, facing). Tests: `cc_bim --lib` 109 passed (68 new).
- **Daylight gatherRooms IFC walk** (FP14.bimcraft.34): `cc_bim::daylight_ifc` (product triangles, room shell areas,
  window facing/room assignment, sky angle, roof/unassigned, daylight conversion). Tests: `cc_bim --lib` 110 passed (69 new).
- **Energy gatherEnergy ray walk** (FP14.bimcraft.35): `cc_bim::energy_gather` (shell pieces, rays, exposures, window/door
  sizing, room area/volume, EnergyRoom conversion). Tests: `cc_bim --lib` 111 passed (70 new).
- **Energy setup/command half** (FP14.bimcraft.36): `cc_bim::energy_setup` (input limits/saved state, setEnergyInputs,
  R display, gatherEnergy→uValues→loads command). Tests: `cc_bim --lib` 112 passed (71 new).
- **Daylight and carbon panel commands** (FP14.bimcraft.37): `cc_bim::daylight_setup` (`daylight-bim-ui.js` pure half),
  `carbon_panel` (`carbon-ui.js` pure half). Tests: `cc_bim --lib` 114 passed (73 new).
- **MEP equipment catalogue and ports** (FP14.bimcraft.38): `cc_bim::mep_equipment` (`mep/equipment.js`, `equip-more.js`:
  15-kind catalog, typed values, build outlines and ports). Tests: `cc_bim --lib` 115 passed (74 new).
- **OEM MEP families** (FP14.bimcraft.39): `cc_bim::mep_oem` (`mep/oem-families.js`: family cleaning/registry, mesh box/hull,
  inline frame/placement, size fits, library item). Tests: `cc_bim --lib` 116 passed (75 new).
- **OEM family model read/write** (FP14.bimcraft.40): `mep_oem` family index/F_ psets, revision bump, remove; tests on the
  house sample. Tests: `cc_bim --lib` 117 passed (76 new).
- **EquipmentItem builder** (FP14.bimcraft.41): `cc_bim::mep_equipment` solids, mesh, plan entities, LibraryCraft item JSON.
  Tests: `cc_bim --lib` 118 passed (77 new).
- **Equipment read and schedule** (FP14.bimcraft.42): `mep_equipment` pset read, class traversal, schedule grouping/sorting.
  Tests: `cc_bim --lib` 119 passed (78 new).
- **Equipment ports write/read** (FP14.bimcraft.43): `mep_equipment` writePorts/portsOfElement, port psets and relations.
  Tests: `cc_bim --lib` 120 passed (79 new).
- **Equipment types, pset and removal** (FP14.bimcraft.44): `mep_equipment` type sharing/drop-unused, pset write, remove.
  Tests: `cc_bim --lib` 121 passed (80 new).
- **Equipment placement** (FP14.bimcraft.45): `Placer::place_equipment_item` (occurrence, body/footprint reps, type/containment,
  psets, ports). Tests: `cc_bim --lib` 122 passed (81 new).
- **Equipment change** (FP14.bimcraft.46): `Placer::change_equipment_item` (move/turn/tag/name/values, body/type/psets/ports).
  Tests: `cc_bim --lib` 123 passed (82 new).
- **MEP systems assignment** (FP14.bimcraft.47): `cc_bim::mep_systems` (systemFor/assignToSystem/assignSystems, drop empty;
  place/change equipment hook). Tests: `cc_bim --lib` 124 passed (83 new).
- **Equipment kind replacement** (FP14.bimcraft.48): `Placer::change_equipment_item` kind path (class swap, body/type/ports).
  Tests: `cc_bim --lib` 124 passed (83 new; existing change test extended).
- **Wind and seismic design values** (FP14.bimcraft.49): `cc_bim::wind_seismic_asce7` (ASCE 7 wind storey forces, seismic
  Fa/Fv/design values, systems, USGS URL/parse). Tests: `cc_bim --lib` 125 passed (84 new).
- **Steel stair shape** (FP14.bimcraft.50): `cc_bim::steel_stair` (rule sets, defaults, clean, solve).
  Tests: `cc_bim --lib` 126 passed (85 new).
- **Pipe and tube tables** (FP14.bimcraft.51): `cc_bim::pipe_tables` (steel/copper/PVC/PEX sizes, weights, elbows, slopes).
  Tests: `cc_bim --lib` 127 passed (86 new).
- **BR/ACR tables and pipes wrapper** (FP14.bimcraft.52): `cc_bim::mep_pipes` (PVC soldável/esgoto, ACR tube, materials/classes,
  project standard, spec materials, sizes/pipe size/bend/drain slope). Tests: `cc_bim --lib` 128 passed (87 new).
- **Ports read, connected pairs and port checks** (FP14.bimcraft.53): `cc_bim::mep_ports` (readPorts/portSets, connectedPairs,
  sizeMismatch, port-level checkConnections). Tests: `cc_bim --lib` 129 passed (88 new).
- **Run following** (FP14.bimcraft.54): `cc_bim::mep_follow` (stretch/jog/branch/main carry).
  Tests: `cc_bim --lib` 130 passed (89 new).
- **Orthogonal router** (FP14.bimcraft.55): `cc_bim::mep_route` (A* grid route, legs/length/hits).
- **Duct/pipe network router** (FP14.bimcraft.56): `cc_bim::mep_route_network` (`mep-route/network.js`:
  source-to-terminals network, tee placement, main pieces/reducers/flows, branches, clash check; sliceLine/selfOverlaps).
- **MEP reroute** (FP14.bimcraft.57): `cc_bim::mep_reroute` (`mep/reroute.js`: networkOf/openEnds over run
  ends, planReroute with the 13 router variants, fixed port ends (source/terminals/unsupported), kept sizes and old-run
  chain/items/drop, valve filtering, layout callback with new-run guids).
  Tests: `cc_bim --lib` 131 passed (90 new).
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
