# CivilCraft

Civil and site design. This directory is CivilCraft's own code: its engine and its files, with no window in it.

| Directory | What it is |
|---|---|
| [`civil/`](civil/) | the engine: points, surfaces, alignments, profiles, corridors, grading |
| [`io-civil/`](io-civil/) | CivilCraft's files: LandXML, point files, DXF and DWG out, plots, GIS formats |

CivilCraft's interface (panels, tools, ribbon) is in [`studio/ui-egui`](../../studio/ui-egui/), with the interface of the
other apps; the code it shares with them is in [`lib/`](../../lib/). State on SerenityOS: [`../README.md`](../README.md).

CivilCraft here is at the level it was ported at, from the 0.5 app: see [`docs/roadmap.md`](../../docs/roadmap.md).

## Against 0.16.0

The open gaps are in [`docs/gaps.md`](../../docs/gaps.md), "Against 0.16.0".

- **LandXML alignment precision (CIV-001, `landxml` 1/2)**: [`io-civil/src/landxml_geom.rs`](io-civil/src/landxml_geom.rs)
  reads a printed `CoordGeom` (Line / Curve) with the JS `fitRoundedCoordGeom` / `coordGeom*` rounding fit; the
  writer prints alignment values to 10 decimals (`ALIGNMENT_DECIMALS`).
- **LandXML spirals, cant, PlanFeatures and CircCurve (CIV-002, `landxml` 2/2)**: `cc_civil::alignment` has the
  transition / spiral model (clothoid, cubic, bloss, helmert, sinehalf, sine; `Element::Spiral`, PI `ls1`/`ls2`/
  `tr`, the compound `lsc` block, spiral point / station queries); `cc_civil::profile` has the `R` circular vertical
  curve; `landxml` reads and writes `Spiral` elements (`csSpirals`, `SPI_TYPES`), `<Cant>` (`cantXml`) and
  `PlanFeatures` (read returns `features`), and reads/writes the profile `CircCurve` (`R` on a PVI).
- **Geotechnical suite (CIV-003, `geotech` 1/1)**: [`civil/src/geotech.rs`](civil/src/geotech.rs) is the Rust form
  of geotech.js (0.8 EG.9): USCS soils and typical values, boring / pit / probe clean-up and logs (`boringSvg`,
  `investigationPlanSvg`), SPT corrections, the soil profile between borings (`sectionProfile`, `stackAt`,
  `profileSvg`), slope stability (`bishop` simplified + ordinary slices, `searchSlip` critical-circle search,
  `slopeSvg`) and settlement (stress influence, elastic, consolidation / immediate, time rate, checks).
- **Parcels (CIV-004, `parcels` 1/1)**: [`civil/src/parcels.rs`](civil/src/parcels.rs) completes parcels.js 0.16.0:
  the right of way strip along an alignment (`right_of_way`: straight, circular and spiral courses, mitred angle
  points, its refusals), lot numbers and `renumber_plan`, corner / side editing (`add_corner`, `remove_corner`,
  `remove_side`, `nearest_side`, `nearest_corner`), joined parcels (`join_parcels`, `take_apart`,
  `member_lines`) and the joined-parcel labels; `i18n` layers the 0.16.0 English and es-MX catalog additions.
- **Erosion and sediment control (CIV-007, `erosion` 1/1)**: [`civil/src/erosion.rs`](civil/src/erosion.rs) is the
  Rust form of erosion.js (0.14 MW.139): the 13 built-in kinds and the person's own kinds (`clean_erosion_kind`,
  `kinds_of`, `kind_by_id`, `kind_name`, `kind_tag`, `layer_of`, `aci_of`), the records in a project
  (`clean_erosion`, `clean_erosion_place`), their geometry (`resolve_geom` along a feature line, alignment, parcel
  or pad, or drawn points), their quantities (`draped_length`, `measure_erosion`: own 3D length, ground drape or
  plan length; plan area; the limit of disturbance), the schedule (`erosion_schedule`, `schedule_rows`,
  `disturbed_text`, `schedule_csv`) and the plan drawing (`line_pattern`, `point_symbol`, `area_fill`,
  `draw_measure`, `erosion_items`, `legend_items`, `schedule_items`). The project file keeps `erosion`,
  `erosionKinds` and `erosionPlace` (ids, duplicates, `seq`).
- **IFC export model gatherer (CIV-006, `ifc-civil-model` 1/1)**: [`civil/src/ifc_civil_model.rs`](civil/src/ifc_civil_model.rs)
  is the Rust form of ifc-civil-model.js (0.7.1 71.24): the mesh / surface forms, the IFC horizontal and vertical
  alignment segments (`horizontal_segments`, `vertical_segments`), the section part codes, the rail outline and track
  solids, the corridor gatherer (`corridor_of`: parts meshes, cut / fill, volumes, assembly text, pavement course
  solids, railway track solids), the pad gatherer (triangulated top, slopes, retaining wall solids), and
  `civil_ifc_model` / `model_empty` over alignments (segments, polyline, superelevation stations, design, cant),
  corridors, EG / FG / extra surfaces, pads, the storm / sanitary network with structure types, parcels, masses, and
  the water mains and utility networks when the project state holds them. The writer (`ifc-civil` /
  `ifc-civil-corridors` / `ifc-native`) is a later slice; the Landscape workspace, fences, the no-ground stand-in
  corridor, and the corridor's own `info.rail` stay open (see `docs/gaps.md`).
- **3D site landscape (CIV-008, `site3d-landscape` 1/1)**: [`civil/src/site3d_landscape.rs`](civil/src/site3d_landscape.rs)
  ports the self-contained half of site3d-landscape.js: the road body meshes from corridor sections (`road_mesh`:
  lanes, shoulders, gutters, curbs, strips, walks, openings, tie zones, junction corner fills), the hardscape meshes
  (`hard_mesh`: paving slabs, path strips, ramps with their landings and ground, walls / kerbs / steps bodies,
  `ramp_profile`), the retaining walls (`wall_mesh`), the plant protos and parts (`proto`, `plant_parts`, `own_proto`,
  `normalize_model`), the plant instance sets (`plant_instances`: one set per shape, seeded variation, owners, the
  100 000 cap), the exporters' expanded triangles (`expand_instances`, with quaternion-rotated instances) and the pick
  (`pick_instances`). `landscapeInput`, the Landscape workspace modules it reads, and the site3d scene wiring stay
  open (see `docs/gaps.md`).
- **IFC corridor writer (CIV-009, `ifc-civil-corridors` 1/1)**: [`civil/src/ifc_civil_corridors.rs`](civil/src/ifc_civil_corridors.rs)
  ports `writeIfcCorridors` — the corridor half of the IFC export — in full as `write_ifc_corridors(ctx, model)` over the
  `CivilIfcCtx` writer-context trait: the terrain surfaces (typed and legacy, empty ones skipped), the roads and their
  parts (lane / shoulder / gutter / curb / planting strip / sidewalk), the pavement courses with their materials and
  `IfcMaterialLayerSet`, the railways (rails, sleepers as mapped items of a shared box, ballast bed, sub-ballast), the
  cut / fill earthworks (a 4.3 cut voids the existing ground), the pads, their earthworks and retaining walls, the
  alignment references / `IfcRelPositions` and the 4.3-versus-group schema split. The Part 21 token helpers (`R`, `E`,
  `stepString`, `stepList`) are included. The writer that implements the context — the schema-aware STEP writer,
  `writeCivilIfc`, the element / body / pset helpers and the alignment wrapper — is the `ifc-civil` slice (see
  `docs/gaps.md`).
- **River model (CIV-017, `river` 1/1)**: [`civil/src/river.rs`](civil/src/river.rs) is the Rust form of river.js
  (0.8 SU.957): the 1D river data model. Constants and defaults (`unit_const`, `river_defaults`, the 500 / 1000 / 20 /
  100 caps, `BOUNDARY_TYPES`), the typed records (`River`, `Section`, `NZ`, `Zone`, `Ineff`, `Levee` / `Levees`,
  `Reach`, `Profile`, `Change`, `Boundary`, `Settings`, `Culvert`, `Bridge`, `Pier`, `Structure`, `Issue`,
  `RiverStation`), `clean_river` / `clean_structures` / `new_river` for untrusted project data (every number checked,
  every list capped, duplicate ids, m / ft defaults), the plan queries (`river_station`, `section_from_line`,
  `sections_along` — cut lines turned left to right looking downstream, banks ± bank around the thalweg, gaps,
  rounded offsets), and the model queries (`ordered`, `set_reach_lengths`, `flow_at`, `n_zones_for`,
  `ineffective_of`, `check` with all 12 issue codes). Tests: `civil/tests/river.rs` (6 oracle tests against
  `tests/fixtures/river/`, generated from the 0.16.0 JS module run under Node). `river-extent`, `river-report`, the
  river UI modules and `problems-river` are later slices (see `docs/gaps.md`).
- **River solver (CIV-012, `river-solve` 1/1)**: [`civil/src/river_solve.rs`](civil/src/river_solve.rs) is the Rust
  form of river-solve.js (0.8 SU.957): the steady 1D water surface profiles by the standard step method. `geometry`
  prepares a section (zone, bank and ineffective boundaries inserted; elements with their n and LOB / channel / ROB
  region; vertical walls bound to the piece whose bed they bound), `hydraulics` gives A, P, T, conveyance K by
  subdivision (overbanks at each n change, one composite-n channel `(ΣPi·ni^1.5 / P)^(2/3)`), α from the conveyance
  split (or the section's fixed α), `M1` = A·ȳ and the walls flag, with ineffective areas and levee cut-off ground
  left out; `brent` is Brent's method on a bracket; `critical_ws` minimises specific energy (scan + golden section);
  `normal_ws` solves Manning normal depth; `solve_profile` / `solve` run the subcritical (upstream from the
  downstream boundary), supercritical (downstream from the upstream boundary) and mixed (larger specific force,
  hydraulic jump flagged) profiles with the discharge-weighted reach length, average-conveyance friction slope,
  contraction / expansion loss, boundary kinds `ws` / `critical` / `normal`, rows with every JS field and the six
  flag codes (critical, walls, froude, kratio, noconv, jump), and the eight blocking issue codes. Tests:
  `civil/tests/river_solve.rs` (9 tests) against `tests/fixtures/river_solve/` (generated from the 0.16.0 JS module
  run under Node), plus independent views: rectangular critical depth, Manning normal depth by hand, the energy
  balance closing on a subcritical run, the mixed jump flag and a supercritical run at Froude > 1.
- **River structures (CIV-010, `river-structures` 1/1)**: [`civil/src/river_structures.rs`](civil/src/river_structures.rs)
  is the Rust form of river-structures.js (0.8 SU.957): culverts, bridges and junctions in the 1D steady river
  model, on top of `river` and `river_solve`. `struct_defaults` (`STRUCT_DEFAULTS` m / ft); `culvert_headwater`
  (box / circle barrel geometry, critical depth from `Q²T = gA³`, inlet control as the weir / orifice blend, outlet
  control by the energy balance, road overtopping shared with the barrels, flags overtop / submerged / fast);
  `opening_section` (the downstream section clipped to the abutments, piers as ineffective areas, n zones shifted,
  levee and fixed α cleared); `bridge_upstream` (the energy method through the opening with expansion / contraction
  losses, critical depth and `choked`, pressure and drowned sluice flow, deck weir flow, modes low / pressure /
  weir, flags choked / noconv / pressure / overtop); `solve_structures` (a subcritical standard-step run per reach
  between structures, the structure's headwater carried up as the next reach's downstream boundary, rows
  concatenated, structure records and the structsub / structplace / structreach issues); and the junction network:
  `solve_network` (tree to one outlet, flows added, changes cleared where reaches join, the downstream head water
  surface carried up to the joining reaches, junctions, joinmissing / oneoutlet / joincycle) and `network_of` (the
  `joinsTo` tree group in set insertion order and its profilecount issues). Tests: `civil/tests/river_structures.rs`
  (13 tests) against `tests/fixtures/river_structures/` (generated from the 0.16.0 JS module run under Node), plus
  independent known answers (culvert control formulas and flags by hand, box / circle critical depth, the opening's
  clipping, bridge pressure / weir flows and choking, carried-up water surfaces, network flow addition).
- **Measure and label tools (CIV-011, `measure-tools` 1/1)**: [`civil/src/measure_tools.rs`](civil/src/measure_tools.rs)
  is the Rust form of measure-tools.js (0.12 SU.2032): the two-point 3D measure and its text, the lines a station
  can be measured along, station / offset / elevation along any line, the untrusted label records (`cleanLabels`
  for soe / point / slope / bearing / curve), the straight and circular pieces of a line for bearing and curve
  labels, and the label text and plan items on layer C-ANNO-LABL. [`civil/src/survey_tools.rs`](civil/src/survey_tools.rs)
  carries the survey-tools.js subset it imports (direction text, line label text and placement, curve facts and
  lines, stacked placement, field cleaning). Tests: `civil/tests/measure_tools.rs` (13 tests) against
  `tests/fixtures/measure_tools/` (generated from the 0.16.0 JS module run under Node), plus independent known
  answers (3-4-12 measure, square / open-line station and offset, label cleaning, label text, slope arrow, survey
  tools). Open: the rest of survey-tools.js (`inverse`, `fitLine`, `fitCircle`), the label dialogs and the project
  state wiring (see `docs/gaps.md`).
