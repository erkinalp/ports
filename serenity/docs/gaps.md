# Gaps against CadCraft 0.5, 0.12.1, 0.14.0, 0.14.2 and 0.15.0

> **Suite integration (2026-12-19).** `feat/fp-suite-0.14` merges all seven 0.14 forward-port branches; the merge stack
> and resolution are in [suite-0.14.md](suite-0.14.md), and the per-app plans and status are linked from
> [apps/README.md](../apps/README.md). The MarkupCraft+TakeoffCraft merge passed `cargo check -p cc-ui-egui --lib`; the
> seven-app UI check is not build-verified yet (rustc aborts at the box's stack limit, with no type errors reported).
> The app-specific open items are below: MarkupCraft and TakeoffCraft (their own sections), then DetailCraft, BimCraft,
> CivilCraft, PartCraft and ModelCraft under the 0.14.0 and later sections.
> **Cross-app test note (from BimCraft, 2026-12-15):** the shell's locale is `tr_TR.UTF-8` after the host restart, and
> four translation-dependent BimCraft tests fail under it (`draw::tr`, `draw::place`, `draw::job`, `libitem`); with
> `LANG=C LC_ALL=C` all pass. Run the suites (and the integration runner) with `LANG=C LC_ALL=C`, or make the catalog
> expectations locale-independent.

> The 0.5 comparison below is unchanged. The 0.12.1 forward-port has its own plan in
> [forward-port-0.12.1.md](forward-port-0.12.1.md); what has landed is listed here. The 0.14.0 forward-port has its plan in
> [forward-port-0.14.0.md](forward-port-0.14.0.md). The 0.14.2 forward-port (a patch release, a small plan) is in
> [forward-port-0.14.2.md](forward-port-0.14.2.md), and its section comes first.

## Against 0.16.0

The plan is [forward-port-0.16.0.md](forward-port-0.16.0.md); its "Left for later" lists what was not brought over.
What landed, and what each item leaves open:

- **Arrays (CAD-015 slice 2/2)** finishes `arrays.js` and ports all of `arrays-cmd.js` on top of CAD-014:
  `cc_cad_geom::arrays` gains `array_copies` (the plain copies for every item but the first, `limit` → `None`),
  `from_plain` (ARRAY's own prompt numbers as the raw numbers object, before `clean_array`), `array_assoc_on` /
  `set_array_assoc` (the switch over the engine's own setting), `item_at` (inside an item's box wins, the nearest
  centre breaks a tie), `replace_items` (inside `doc.change`: the replacement block with the objects shifted from
  their base point to the array's base point, the objects removed, the replaced indices written into `rep`,
  `sync_array` with the old replacement names excluded), `array_grips` / `array_grip_move` (the base point and
  `arr:dx` / `arr:dy` / `arr:cols` / `arr:rows` / `arr:items` / `arr:fill` / `arr:sp`, polar angles and rings,
  path rows and spacing, with `radial_unit` and `item_turn_point`), `array_hook` with `link_pass` (a copied curve's
  token is renamed for the copy; an arrived array is tied only to a curve touched or copied in that step; a moved
  curve's array follows it in the array's own coordinates, a curve that changed to a non-curve leaves the array's
  last shape and notes `arrays.follow.curve`, an erased curve unlinks the array; numbers changed rebuild the block,
  dropped replacement blocks `*U<n>` no longer shown are removed, an erased array removes its anonymous array block
  and the anonymous source blocks inside when nothing else uses them), `install` (the op hook), `raw_of`,
  `is_anon_name`, `array_of_obj`, and `array_copies` for polar rows. `cc_cad::doc` gains `EntOp` / `OpHook` /
  `install_op_hook` (the reference's `Doc.editHooks` with the change's entity operations) and `Doc::get_in`. The
  engine (`cmd/arrays.rs`) ports ARRAYPATH (curve pick, reversed when its far end is nearer, measure with spacing
  1.5 × the objects' size, divide fallback, Follow, ASsociative, the picked curve's `LINK_APP` token and `a0`, the
  associative object or plain copies), ARRAYEDIT (heal names, print the numbers and replacements, number options,
  Source opening `*U` as a block edit with `arrays: true`, Follow path on/off/pick, RESet, REPlace with item picks
  through `item_at`, ASSOCIATIVE numbers), ARRAYCLOSE (Save or Discard), ARRAYASSOCIATIVITY (0 or 1), `array_line`
  and `ask_numbers`. ARRAY / ARRAYRECT / ARRAYPOLAR take `ASsociative` and polar `Rows` (the distance along the
  radius, validated through `fromPlain` + `cleanArray`), use `array_copies` for rows and make one editable object
  when associative; EXPLODE tries `explode_array` before a block reference. Grips: `tx::grips` / `tx::grip_move`
  hand an array reference its own grips (`array_grips` / `array_grip_move`) and fall through to the base point.
  Properties (`props.rs`) gains the `arrays-array` section (rows prefixed `arrays-array:`: kind, count, cols, rows,
  dx, dy, ang; items, fill, rot, rows, dr; method, items, sp, align, rows, dr, follow; rep) for insert references
  that are all arrays of one kind, with one PROPERTIES undo step per change and the same `setA` refuse-to-write
  rules. The 0.16.0 catalog gains the 97 `arrays.*` strings and `props.sec.arrays-array`. Differences: the
  associative switch lives on the engine's state (`State::array_assoc`, None = off), not in `localStorage`, so a
  host that wants it kept across runs saves it; the document's edit hook is the engine's op hook, and a hook error
  is noted with the user's change standing (doc.js catches it too); the general add-on `addSection` API (P.13) is
  not ported — the arrays section is built directly and its rows carry the `arrays-array:` prefix the JS addedDefs
  gives them; ARRAYEDIT Source keeps the block's objects in the editor's loose space rather than a separate map and
  does not call `host.onBlockEdit` (the Rust editor reads `memo.block_edit`); a dialog-free `from_plain` returns
  raw numbers for the caller to clean. Tests: `apps/cadcraft/cad-geom/tests/arrays2_oracle.json` from `app/arrays.js`
  and `app/doc.js` under Node v26.15.1 by `apps/cadcraft/cad-geom/tests/arrays2_oracle.mjs` — 8 `fromPlain`, 4
  `arrayAssocOn` / `setArrayAssoc`, 10 `arrayCopies`, 6 `arrayGrips`, 16 `arrayGripMove`, 8 `itemAt`, 2
  `replaceItems` and 9 `arrayHook` / `linkPass` drawings with every block and object after (numbers changed, array
  erased, block still used, dropped replacement, array copied alone, curve moved / erased / changed to a circle or
  text), checked by `apps/cadcraft/cad-geom/tests/arrays2.rs` (also a copied curve + array getting a token of its
  own and one undo step taking it back, and the grip hook through `tx`) and `apps/cadcraft/engine/tests/arrays.rs`
  (6 runs through the command line: ARRAYASSOCIATIVITY / ARRAY / EXPLODE, polar rows and ASsociative off, ARRAYPATH
  following its curve with ARRAYEDIT and EXPLODE, ARRAYEDIT Source / ARRAYCLOSE, the Properties rows and a changed
  count, ARRAYEDIT REPlace / RESet).
- **Arrays (CAD-014 slice 1/2)** ports the data and block half of `arrays.js`: `cc_cad_geom::arrays` has the numbers
  (`ArrayData` with `Kind` Rect / Polar / Path, `Method`, `ARRAY_APP`, `LINK_APP`, `MAX_ITEMS`, `PATH_TYPES`;
  `clean_array` with `clean_rows` and `clean_rep`, `rows_of`, `array_of` / `is_array` / `with_array` — the numbers as
  JSON in 1000 rows of 200 units, spelled by `js_stringify` in `cleanArray`'s key order), the placement
  (`path_sampler` → `PathSampler` with `at`; `item_count`, `item_matrices` — rect columns / rows and angle, polar
  turning or upright items and rows along the radius, path divide / measure stations, rows to the left of the curve
  and the link's `a0` start direction), the blocks (`anon_name`, `heal_array` with `heal_names` for a source or
  replacement renamed by another program's save, `make_array` — the source block `*U<n>` and the array block
  `*U<m>`, the base at the middle of the objects or the curve's start, the first object's layer, a replaced item
  falling back to the source, the objects removed in the same change — `sync_array` rebuilding the array block and
  parting ways from a shared block, `explode_array`, `bounds_of`, `ref_matrix`) and the curve-link token data
  (`link_token`, `with_link_token`, `new_link_token`, `path_shape`). Differences: a spline path is a type
  `PATH_TYPES` accepts, but the port has no spline geometry yet, so `path_sampler` cannot walk one and `clean_array`
  refuses numbers along a spline where the JS places the items; `new_link_token` counts from the run's start time (8
  base-36 characters) and a counter (3) where the reference draws `Math.random()` and the clock, so the token never
  repeats in a run and is 12 characters either way; a 200-unit cut inside a surrogate pair puts the pair in the next
  chunk (a Rust string holds no half of one) — the joined text is the same; a number beyond a double's range in the
  numbers text makes `serde_json` refuse it (no array), where the reference's `JSON.parse` gives `Infinity` and
  `cleanArray` zeroes that field; `path_sampler` returns `None` where a malformed closed curve would make the
  reference throw. Untrusted input: no panic paths, every read through `.get()`, counts bounded by `MAX_ITEMS`, the
  extended-data rows capped by the numbers' own `MAX_ITEMS` checks. Tests:
  `apps/cadcraft/cad-geom/tests/arrays_oracle.json`, generated from `app/arrays.js` and `app/doc.js` under Node
  v26.15.1 by `apps/cadcraft/cad-geom/tests/arrays_oracle.mjs` — 74 `cleanArray` cases, 12 `arrayOf`, 7 `withArray`
  (with the 200-unit chunks), 18 `pathSampler` curves (14 walked, with sampled points), 18 `itemCount` and 18
  `itemMatrices`, 8 `anonName`, 7 `boundsOf`, 4 `refMatrix`, 9 `linkToken`, 4 `withLinkToken`, 3 `pathShape`, 15
  `makeArray` drawings with every block and object after, 9 `syncArray` / `healArray` (numbers changed, shared block,
  missing source, healed names and rep, exclude, same numbers) and 6 `explodeArray` — checked by the oracle tests in
  `arrays::tests`, plus hostile-input, surrogate-chunk, link-token and absurd-block-name tests. Slice 2/2 is
  CAD-015 above (the hook, the curve link pass, item swapping, grips, the associative switch, the commands, the
  ARRAY / EXPLODE wiring, the Properties section and the language strings).
- **libitem (CAD-012 slice 1/2)** ports the presentation half of `libitem.js`: `cc_bim::libitem::view` (re-exported
  flat from `cc_bim::libitem`) has `variant_list` / `variant_of` / `ports_of` / `item_as_variant` (0.7 W3.19 — the
  default from `variants.default` when it names a row else the first, a variant's own body / ports / footprint, the
  footprint plan on layer "0", params width / depth / height from the footprint box or the body box, the name
  `"<item> — <variant>"` with `named`), `body_box` (a box body or a mesh body's extent, `r4`), `parse_type_catalog`
  (a Revit type catalog CSV: header columns `Name##Kind##Unit`, units millimeters / centimeters / meters / inches /
  feet / decimal inches / decimal feet, a length cell that is a plain decimal given its unit, quoted cells and
  CRLF, at most 500 types), `layer_linetype` (clear / hidden / center / thin by layer name), `length_label` (mm, or
  whole / eighth inches `72"`, `25½"`), `preview_svg` (the 480×360 tile: one scale centred with margins,
  entities drawn by linetype class, the outline fill (`fl`) on the matching closed primitive or the body footprint,
  primitives sorted by class, circles / points / hatches / lines / arcs / bulged polylines / ellipses, text with its
  rotation, overall dimension strings with 45° ticks and the Front marker, and the text-only "Your data" card
  `libitem.d.your_data` for a `data` item) and `preview_map` (`PreviewMap` with `to_px` / `to_mm` and the tile's
  `w` / `h`). Localization: `locale_chain` (`zh-Hant-TW` → `zh-Hant-TW`, `zh-Hant`, `zh`), `localized` (`Localized`
  with `locale`, `name`, `description`, `type`, `translated`, `to_json` and `label(key, fallback)`), `localized_item`.
  Differences: the JS keeps the preview's mapping in the module-level `LAST_MAP` that `previewMap` reads after
  calling `previewSvg` (not re-entrant); here `preview_map` returns the tile and its mapping together, and
  `preview_svg` / `preview_map` never share mutable state. A non-object item draws the empty-plan tile where the JS
  throws; a non-object `i18n[tag]` is ignored where JS may throw on it; `layer_linetype` and `locale_chain` take
  `&str`. Tests: `apps/bimcraft/bim/src/libitem_view_oracle.json` generated from `app/libitem.js` under Node
  v26.15.1 (6 items through `variantList` / `variantOf` / `portsOf`, 8 `itemAsVariant`, 6 `bodyBox`, 6 type
  catalogs, layer names, 17 length labels, 9 full `previewSvg` strings compared byte for byte, 9 `previewMap`
  mappings, locale chains, 13 `localized` cases with `label` lookups and 13 `localizedItem` cases) checked by the
  oracle tests in `libitem::view`, plus a hostile-input test.
- **libitem (CAD-013 slice 2/2)** ports the validation half of `libitem.js` and `packver.js`: `validate_item` /
  `validate_item_opts` (the reference's `content` flag) are 0.16 `validateItem` — 15 `KINDS`, 190 `CATEGORY_KEYS`,
  the 33 `TOP_KEYS`, `LICENSES` with `PRIVATE`, and the constants the rules read (`ITEM_CLASSES` / `KIND_CLASS`, the
  `class_of_kind` / `kinds_of_class` helpers, `LOD_SCALE`, `CLASSIFICATION_SYSTEMS`, `LOD_KINDS`,
  `CLASSIFIED_KINDS`, `TYPE_ELEMENTS`, `TYPE_IFC_CLASSES`, `BARRIER_CATEGORY` / `BARRIER_IFC_CLASS` /
  `BARRIER_SUBTYPES`, `KIT_TYPES`, `MAX_KIT_BYTES`, `ELEMENT_KINDS`, `COMPONENT_CLASSES` and the other component
  vocabularies, `MATERIAL_MAPS` / `MATERIAL_MEDIA`, `PORT_SYSTEMS` / `PORT_DIRECTIONS` / `PORT_SHAPES`,
  `VARIANT_ROWS` / `VARIANT_COLUMNS` / `VARIANT_PORTS`, `DYNAMIC_FORMAT` / `DYNAMIC_LIMITS` / `DYNAMIC_TEXT_HA` /
  `DYNAMIC_TEXT_VA` / `DYNAMIC_KINDS`, `TEMPLATE_TAG_KINDS` / `TEMPLATE_MAX_TEXT`, the `PLANT_*` vocabularies, and
  `DYNAMIC_FORMAT`). The rules added to `validate_item`: IFC required for every `ELEMENT_KINDS` item and the class
  checks for doors (`IfcDoor`) and windows (`IfcWindow`); LOD / classification shape and the `content` rules (a LOD
  on `LOD_KINDS`; a code on `CLASSIFIED_KINDS` unless `IfcAnnotation`); `i18n` (tags, texts, parameter label keys);
  `material` (a `cc-material` graph of at most 256 nodes / 1024 links, maps with sha256 / media / 1..32 MB bytes /
  convention, `[w, h]` size); `regulation` (a `cadcraft-regulation-pack`, version 1, id, at most 200 rules, 256 KB);
  `data`, `component`, `plant`, `template` and their no-geometry / no-ports-or-variants rules; `type` (block, type
  IFC class, the barrier element/`IfcRailingType`/`types/barriers` triple and its `predefined` value); `dynamic` on
  the seven kinds and its `params` / `vis` / `acts` / `grips` / `tables` / `text` rules (indices into
  `plan.entities`, multi-line text, `more` copies, alignment, `wf` / `ww` / `ls`); `kit` (project template vs Quick
  Kit, app names, the 4 MB IFC text, members, and the version/adopted/changelog through `packver`); `connectors`;
  `ports` and `variants` (columns, rows, values, per-variant body / footprint / ports, default); `provenance`. The
  record validators are in `libitem::validate` (`check_data_block` is public as in the JS; `check_component`,
  `check_template`, `check_plant`, `check_barrier`, `check_type_block`, `check_dynamic`, `check_kit`, `check_ports`
  are module-private) and every error keeps the reference's order and its 50-error cap. `validate::check_component`
  and friends are reached through `validate_item_opts`; `libitem::packver` is the whole of `packver.js`:
  `is_version` / `parse_version` / `compare_versions` / `version_status` / `version_label`,
  `changelog_newest_first`, `validate_pack_version` (the literal reference sentences, the 50-error cap, calendar
  dates as `Date.UTC` reads them, `0.x` vs `1.0.0` adoption), `parse_changelog_markdown` and
  `changelog_to_markdown`. Studio: `studio/ui-egui/src/libdlg.rs`'s CadCraft library panel now checks an item the
  way libpanel.js `problemOf` does — `cc_bim::libitem::validate_item` (partial when the item has no uuid or no
  license, the first two errors joined with `; `) before `libplace::item_problem`. The `libitem.v.aci` word in the
  BimCraft catalog is the 0.16 "ACI color must be 0–256" (0.15 had "colour"); the `libitem.v.material_*` keys are
  absent from the reference's own MESSAGES too, so both sides fall back to the key. Differences: item and record
  sizes are measured with a JS-faithful `JSON.stringify` (`js_stringify`: insertion order with integer-like keys
  first, JS number forms) rather than serde_json's, and the stringify depth is capped at 512 (the JS would recurse);
  no semantic difference on JSON a client can parse. Tests: `apps/bimcraft/bim/src/libitem_validate_oracle.json`
  generated from `app/libitem.js` and `app/packver.js` under Node v26.15.1 by
  `apps/bimcraft/bim/tests/libitem_validate_oracle.mjs` — 416 `validateItem` cases (every kind and record
  validator, the content rules, ports, variants, i18n, material, regulation, connectors, provenance, the 50-error
  cap; errors compared byte for byte), 47 `checkDataBlock` cases, 47 `validatePackVersion` cases, the version
  helpers, `changelogNewestFirst`, 7 `parseChangelogMarkdown` and 3 `changelogToMarkdown` cases — checked by the new
  tests in `libitem::tests` and `libitem::packver`, plus hostile-input tests. Not ported: `kitItem` (it stamps
  `new Date()` into the changelog; a kit builder needs the host date) and `itemWithShape` (only the website's
  solid-shape adapter calls them; no CadCraft app does). Still open: `libpanel.js`'s own panel (cards, LibraryCraft
  feeds, place / update, standard parts) beyond this validation hook, and the PHP twins (`LibraryCatalog`,
  `LibraryItemFormat`, `PackVersioning`) that the server runs.
- **CivilCraft LandXML alignment precision (CIV-001, the 0.16.0 re-plan's CivilCraft `landxml` slice 1/2).**
  `cc_io_civil::landxml_geom` ports landxml.js's coordinate-geometry reading for Line / Curve `CoordGeom`: the
  printed-number measures (`coordGeomMeasure`, `coordGeomStep`, `writtenCoordGeomMeasure`), join reconciliation
  (`coordGeomJoins`), the station / length / geometry declaration check (`coordGeomDeclarationsAgree`), the rounding
  bound (`coordGeomBound`), the residual (`coordGeomResidual`), alternative PIs for an arc flanked by straight lines
  (`coordGeomFits`), the standalone-arc fit (`standaloneCurveIndex`), the linearized refinements (`refineCoordGeom`,
  `refineSourceCells`, `solveCoordGeomFit`) and `fitRoundedCoordGeom` for rounded projected coordinates, with the
  reader's `lx.al.precision` / `lx.al.gap` / `lx.al.joinFit` / `lx.al.rounded` / `lx.al.adjusted` notes (the grid
  and angular units are the file's own). The writer prints alignment coordinates, lengths, stations, radius, chord,
  tangent, external and midOrd to 10 decimals (`ALIGNMENT_DECIMALS`) and writes the design anchors (`al.pis`) at the
  two ends, as the JS writer does. Tests: `apps/civilcraft/io-civil/tests/landxml_geom.rs` (expected values from the
  0.16.0 JS module run under Node; two rounded fixtures under `tests/fixtures/landxml_geom/`). Open for **CIV-002**
  (landxml 2/2): Spiral elements in `readCoordGeom` / `coordGeomFits` / `coordGeomResidual` and their writing
  (`csSpirals`, `cantXml`, `SPI_TYPES`), which needs alignment.js's transition / spiral model in
  `cc_civil::alignment`; `PI.ls1` / `PI.ls2` / `PI.tr`; `PlanFeatures` write and read (and the reader's
  `out.features`); profile `CircCurve` (`R` on PVIs — the reader still answers `lx.vc.other` and the writer writes
  `PVI`). A file with a Spiral element is still named with `lx.al.spirals` and skipped (an unknown `spiType` gets
  `lx.al.spitype`).
- **CivilCraft LandXML spirals, cant, PlanFeatures and CircCurve (CIV-002, the 0.16.0 re-plan's CivilCraft `landxml`
  slice 2/2).** `cc_civil::alignment` now carries alignment.js's transition / spiral model: `clothoid`,
  `transitionShape` / `transitionAt` / `transitionLength` / `cubicParamFor` and `spiralConstants` for clothoid,
  cubic parabola, Bloss, Helmert (biquadratic), sine-half (cosine) and Klein sine transitions; `Element::Spiral`
  (`in` / `out` and the `cs` linear-curvature spiral), `spiralAt`, `stationOffset`'s `spiralNearest`, `polyline`
  and `keyStations` (TS / SC / CS / ST), the PI's `ls1` / `ls2` / `ls` / `tr`, the curve records (`al.curves`:
  `ls1`, `ls2`, `lp1`, `lp2`, `theta1`, `theta2`, `T1`, `T2`, `Es`, `Lc`, `ts`, `sc`, `cs`, `st`, `lsc`,
  `compoundWith`) and the compound / reverse `lsc` block (`compoundBlock`, `compoundBlock`'s root scan).
  `cc_civil::profile` adds the true circular vertical curve (`R` on a PVI: `CircCurve`'s `R`, `T`, `circ`, `cx`,
  `cz`, `sg`, circle elevation and grade). `cc_io_civil::landxml_geom` reads Spiral elements in `readCoordGeom` /
  `coordGeomFits` / `coordGeomResidual` (PI `ls1` / `ls2` / `tr`, cubic lengths via `cubicParamFor`, `SPI_READ`,
  `ls1` / `ls2` among the rounded-fit variables). The LandXML writer prints `Spiral` elements (`csSpirals`,
  `SPI_TYPES`), `<Cant>` (`cantXml`: gauge, rotation point, speed, equilibrium cant / deficiency / excess, ramp
  gradient and rate, transition type), `PlanFeatures` (Line / Curve with `arcGeom`, the `CivilCraft` feature
  properties and use) and `CircCurve`; the reader returns `pis`' `ls1` / `ls2` / `tr` / `cant`, the alignment's
  `cant` (gauge in mm, pivot, speed, unit), the profile's `R` for a `CircCurve` (no more `lx.vc.other`) and
  `out.features` (Line / Curve / IrregularLine joined with `curveBulge`, closure and use, `lx.fl.bad` / `lx.fl.gaps`
  / `lx.fl.noz` / `lx.fl.spiral` notes), and scales features / spiral lengths in `scaleImport`. A Spiral alignment
  is no longer skipped with `lx.al.spirals` (only non-Line / Curve / Spiral elements are); an unknown `spiType` still
  gets `lx.al.spitype`. Tests: `apps/civilcraft/civil/tests/alignment_spiral.rs` (3 tests) and
  `apps/civilcraft/io-civil/tests/landxml_spiral.rs` (5 tests) with expected values from the 0.16.0 JS modules run
  under Node; fixtures under `tests/fixtures/landxml_geom/`. Open: the writer's `a.profiles` list (the JS writer's
  every-profile-of-the-alignment loop) is not wired into `WAlignment` (only its active `profile` is written).
- **CivilCraft geotechnical suite (CIV-003, the 0.16.0 re-plan's CivilCraft `geotech` slice 1/1).** New
  `cc_civil::geotech` ports geotech.js (0.8 EG.9) with the JS object shapes kept as JSON values so the Node
  oracle's results compare directly: the USCS table (`SOILS`, `soilInfo`, `typicalSoil` with the `su` placeholder);
  boring / trial pit / probe clean-up (`cleanBoring`'s hostile-input rules, layer gap/overlap closure, 80-layer and
  2,000-reading caps, kind, pit size, readings sort and depth, `pointKind`, `boringRows`); `sptCorrect` (N60, CN,
  (N1)60, Pa = 101.325 kPa, CN ≤ 1.7); the log drawings (`boringSvg` for borings / pits / probes, `data-kind`,
  `data-pit-wall`, `data-reading`); `projectToLine`, `sectionProfile` (units ordered by first appearance, pinching
  out at the halfway point, probes as ticks, `geo.profile.none` for no column), `stackAt`, `profileSvg`
  (`data-probe-tick`); `investigationPlanSvg` (outline, three symbols, north arrow, scale bar, legend);
  `mirrorGeom`, `faceRight`, `bishop` (Bishop simplified with `mα` iteration, the ordinary method of slices,
  water table / `ru`, surcharge, `cu` run as `c = cu`, `φ = 0`, `kh`, slice base above `floor`, the
  `geo.slope.nocut` / `floor` / `ma` / `nodrive` codes and the mirrored circle), `searchSlip` (centre grid × radius
  fan with corner radii and the best radius, four rounds of refinement, `entry`, `tried`, `grid`, `floor`,
  `geo.slope.nocircle`), `slopeSvg`, `FS_TARGETS`; `influenceCorner`, `stressRect`, `stress2to1`,
  `elasticCorner`, `elasticCentre`; `settlement` (sub-layers of at most `step`, Boussinesq or 2:1, effective stress
  with a water table, NC / OC / straddling the preconsolidation stress, the strain method for `es`), the Terzaghi
  series `degreeOfConsolidation`, `timeFactor`, `timeFor`, `timeCurve`, `secondary`, `checkSettlement` and
  `checkSlope`. Tests: `apps/civilcraft/civil/tests/geotech.rs` (7 tests) against
  `tests/fixtures/geotech/oracle.json`, generated from the 0.16.0 JS module under Node: exact JSON for the soils,
  cleaned borings, rows, profile, stacks and checks; exact SVG strings for the boring / pit / probe logs, the
  profile and plan drawings and the slope drawing; tolerance comparisons for the settlement and slope numbers, with
  Taylor's three stability numbers, the quarter-circle cut, the infinite slope, water / surcharge / `ru` / `kh`
  and the critical-circle searches compared to the oracle (including `tried` and the grid). Open: `geo-run.js`
  (`runProfile`, `slopeGeometry`, `settlementFor`, the section view) and `geo-ui.js` (the Soils window) are other
  modules of the 0.16.0 re-plan and are not ported here; `geotech` is not yet registered as `cadcraft-cli civil`
  script ops (the Rust API is the entry point).
- **CivilCraft parcels (CIV-004, the 0.16.0 re-plan's CivilCraft `parcels` slice 1/1).** `cc_civil::parcels` now
  carries the rest of parcels.js 0.16.0: the right of way along a built alignment (`rightOfWay` /
  `right_of_way`: straight courses, circular curves of R − width inside and R + width outside, spiral chords
  within `tol` by recursive splitting, mitred angle points, square ends, the `alignment` / `width` / `tol` /
  `range` / `empty` / `radius` / `kink` / `tight` / `corners` / `cross` refusals with their fields);
  `signedParcelArea`; `flattenOutline`; the lot-number model (`splitNumber`, `lotLabel`, `prefixInUse`,
  `namesAfter`, `nextNames`, `renumberPlan` with `list` / `lr` / `line` order, ids and step); corner and side
  editing (`addCorner`, `removeCorner`, `removeSide`, `nearestSide`, `nearestCorner`, `cutEdge`, `splitAt`,
  `tidyRing`, the crossing / direction soundness check); joined parcels (`joinParcels` / `join_rings`,
  `takeApart`, `memberLines`, `cleanMembers`, `reverseRing`) with the member / style / element-style clean-up in
  `cleanParcel`, and `parcelLabels` widened for a joined parcel (the count label, dashed inner lines, member
  names). `i18n` layers `assets/lang/civilcraft/0.16.0/` (the 1,163 keys 0.16.0's catalogs add to or change from
  0.14.0's, `pc.joined.count` among them). Tests: `apps/civilcraft/civil/tests/parcels.rs` (4 tests) against
  `tests/fixtures/parcels/oracle.json`, generated from the 0.16.0 JS modules run under Node (rightOfWay over a
  straight / curve / straight, reverse curves, spirals with three tolerances, angle point, loop; lot numbers and
  renumbering; corner / side edits, nearest queries, flattenOutline and signed area; joining two, three and
  L-shaped lots, a partial shared run, joined-of-joined, a curved shared side, the hole / overlap / apart
  refusals, member lines and labels; cleanParcel of members, styles and element styles). Open: `parcels-ui.js`
  (the Parcels panel, edit and join dialogs) is a UI module and stays replaced by egui; `parcels` has no
  `cadcraft-cli civil` script ops yet beyond the existing `pc.*` set (the Rust API is the entry point).
- **CivilCraft erosion and sediment control (CIV-007, the 0.16.0 re-plan's CivilCraft `erosion` slice 1/1).** New
  `cc_civil::erosion` ports erosion.js (0.14 MW.139): the 13 built-in kinds and own kinds (`clean_erosion_kind`,
  `kinds_of`, `kind_by_id`, `kind_name`, `kind_tag`, `layer_of`, `aci_of`), the untrusted records
  (`clean_erosion`: kind and geom shape, 2,000-point cap, ±1e9 coordinates, controls, 80 / 400 text limits, phase,
  on, normalized angle; `clean_erosion_place`); `plan_length`, `plan_area`, `resolve_geom` (drawn points, a point,
  feature lines with arcs — own 3D length and curved area —, parcels, pads, alignments), `draped_length`;
  `measure_erosion` (own 3D length `line`, ground drape `ground` or `plan`, plan / own area, the `gone` / `open`
  problems, the closed limit of disturbance area); `erosion_schedule` (rows by phase and kind, mixed basis,
  problems, disturbed area `none` / `closed` / `open`, items by id) with `schedule_rows`, `disturbed_text` and
  `schedule_csv`; the plan and schedule drawings (`line_pattern` solid / dash / ticks / circles / thick / longdash
  with lettering and thinning, `point_symbol` circle / box / long entrance, `area_fill` dots / dashes / lines /
  cross with thinning, `draw_measure`, `erosion_items` with the phase filter, `legend_items`, `schedule_items`); and
  the 0.14.0 `ec.*` language keys through `Words` (no new catalog keys). The project file keeps `erosion`,
  `erosionKinds` and `erosionPlace` (only when used; cleaned and de-duped with `ec<n>` / `ek<n>` ids from `seq`),
  bumping `seq` past them; `Project` gains `erosion_schedule` / `erosion_measure` / `erosion_items` over
  `groundOf(project)` (graded surface else EG). Tests: `apps/civilcraft/civil/tests/erosion.rs` (7 tests) against
  `tests/fixtures/erosion/oracle.json` generated from the 0.16.0 JS module run under Node (constants, kinds and
  cleaners; geometry, resolveGeom and drape; measures; 12 schedule and CSV states; the plan items for every pattern
  with the thinning bounds, legends and schedule tables; the project file round trip and the ground methods). Open:
  `erosion-ui.js` (the Erosion control panel and the drawing / placing tools) is a UI module and stays replaced by
  egui; `erosion` has no `cadcraft-cli civil` script ops (the Rust API is the entry point).
- **CivilCraft IFC export model gatherer (CIV-006, the 0.16.0 re-plan's CivilCraft `ifc-civil-model` slice 1/1).** New
  `cc_civil::ifc_civil_model` ports ifc-civil-model.js (0.7.1 71.24): the mesh builder `mesh_of` / `mesh_area` /
  `mesh_surface` (welded vertices, quad split, outward orientation, typed-array surface form), the alignment
  `horizontal_segments` (LINE / CIRCULARARC / CLOTHOID / CUBIC / BLOSSCURVE / HELMERTCURVE / COSINECURVE / SINECURVE, the
  compound `cs` spiral, signed radii) and `vertical_segments` (CONSTANTGRADIENT / PARABOLICARC split at PVI grade
  breaks, clipped to the alignment), `part_of` (the section codes), `rail_outline` and `track_solids` (rails, sleepers,
  ballast, sub-ballast, quantities, base), `corridor_of` (parts meshes, cut / fill daylight, volumes, lanes, lane run,
  assembly text, the design, course solids with closed meshes and outward faces, facility / track), `pad_of` and
  `wall_meshes` (triangulated top, cut / fill slopes, retaining walls as closed solids, quantities, volumes), and
  `civil_ifc_model` / `model_empty`: alignments with their PIs / PVIs, polyline, superelevation transition stations
  (`superEvents`, the 0.16 spiral-aware `superPlan` stations), design speed / class and the cant plan (rail.js), the
  corridors graded into the existing ground with their volumes, the EG / FG / extra-TIN surface meshes, the pads, the
  storm / sanitary network (structure types via a port of `structs.js` `typeOf` / `structGeom`, predefined
  MANHOLE / SUMP / INSPECTIONCHAMBER / USERDEFINED, pipe slopes / cover / diaText), the parcel outlines with curves as
  short chords and the exact area, the masses with `z0` from the ground under them, and the water mains
  (`water-objects::layout`) and utility networks (`utilnet::ifc_model`) when the state holds them. Tests:
  `apps/civilcraft/civil/tests/ifc_civil_model.rs` (4 tests) against `tests/fixtures/ifc_civil_model/oracle.json` and
  `rail_oracle.json` generated from the 0.16.0 JS module run under Node (the pure helpers; the full model of a project
  with two corridors, an urban assembly with courses, a curved road with superelevation, a spiral alignment, a pad with a
  wall, a typed network, a bulged parcel, a mass, water mains and utilities; the railway track solids from the JS
  corridor's own info). Open: the Landscape workspace (plants, beds, hedges, hardscape, freeform objects) and fences are
  not in the Rust project model yet (`landscape` stays `[]`, no `fences`, the `species` option unused); the flat
  stand-in ground for corridors with no EG (`standInCorridors`) is not ported, so no `standin` note; the Rust corridor
  builder does not emit `info.rail` (the track geometry `corridor.js` 0.7.1 71.26 is a later dependency), so
  `track_solids` is wired and tested from JS-shaped info; the shared `cc_civil::superelev` predates the 0.16 spiral
  stations (its update crashed this box's rustc, so only the gatherer's own `superEvents` — plain circular arcs match
  the oracle — is verified on that point). The IFC writer itself is the `ifc-civil` / `ifc-civil-corridors` /
  `ifc-native` slices.
- **CivilCraft 3D site landscape (CIV-008, the 0.16.0 re-plan's CivilCraft `site3d-landscape` slice 1/1).** New
  `cc_civil::site3d_landscape` ports the self-contained half of site3d-landscape.js (0.7.1 71.19 / 71.22 / 71.26,
  0.8 LA.7, 0.10.1 #1977, 0.12 SU.1937c): `MAX_PLANTS_3D` (100000), `LANDSCAPE_COLORS` (17 colours), `Palette`,
  `rgb_of`, the `Builder` / `LandscapeMesh` mesh builder (`meshBuilder()`: f64 sums to f32 typed arrays, owners,
  `tri_owner`), `road_mesh` (the section point codes from corridor.js: LANE / EOP asphalt, SH shoulder, FL / TOC /
  BOC / BC concrete, STRIP, WALK, DL left to the graded ground; the plain `[CL, EOP, SH, DL]` assembly; openings for
  another road's mouth drawn as asphalt; standing curb faces; both sections tied skipped; junction `cornerFill` fans),
  `hard_mesh` (paving with its falls and `th`, paths as strips with optional `zb`, ramps from `offset_line` and
  `ramp_profile` with their landings and the ground callback, `el` `prism` / `prisms` bodies for walls, kerbs and
  steps, the per-kind colours with the `paving` fallback), `ramp_profile` / `RampLay` (`breaks`, `z_at`, the linear
  fallback when a run is not positive), `wall_mesh` (closed and open walls between the pad edge and the outer face,
  owned by their pad / platform), the global `proto` cache and `proto_shape` (sphere / dome / cone / cyl; any other
  shape a cone, as the JS fallback), `own_proto` and `normalize_model` (from landscape/symbols.js: flat-shaded
  unit-box model, `too-big` / `empty` refusals, 50 000 triangles), `plant_parts` (palm, conifer, columnar, upright
  and round trees; grass, climber, perennial, shrub / hedge / groundcover; simple and own models), `plant_instances`
  (FNV-1a over the UTF-16 seed for the size / colour variation, one set per shape and colour token, owner
  de-duplication, `at` / `size` / `colors` / `instOwner` / `count` / `cut`, `max` and `groundZ`), `expand_instances`
  (the instances as triangles, normals through the scale, the quaternion `rot` path of the sleepers, `scene.exag || 1`)
  and `pick_instances` (the box slab test over every instance, nearest `t` clamped at 0). Tests:
  `apps/civilcraft/civil/tests/site3d_landscape.rs` (9 tests) against `tests/fixtures/site3d_landscape/oracle.json`,
  generated from the 0.16.0 JS module run under Node with the English 0.16.0 catalog loaded (so the set name is
  `Plants`): constants, the four unit protos and the cone fallback, `plantParts` for every form, `normalizeModel`
  cases, a mixed road (det codes, plain assembly, openings, standing faces, tie zone, short corridor, corner fills,
  unknown codes and a degenerate face), paving / bad paving / path, ramps under plane / no / partial ground, the
  element bodies, `rampProfile` probes, walls, the plant sets (forms, the cap with `groundZ`, an unregistered own
  model), their expanded meshes with view exaggeration 2.5 / 0 / 1.5, the synthetic rotated instances, and the plant
  picks (hits, misses, an inside origin, a parallel ray, grazing and corner rays). Open: `landscapeInput(project,
  { species, zAt })` needs the Landscape workspace modules — landscape/planting.js (`placed`, `speciesIndex`,
  `unitM`, `offsetLine` — only `offsetLine` is ported here, in this module), landscape/plants.js (`sizeOf`,
  `displayName`), landscape/hardscape.js (`pavingSurface`, `pathStrip`, `rampLayout`, `hardElements`) — and the
  project's `state.landscape` (palette, plants, beds, hedges, areas, hardscape, assets), which `Project::from_json`
  does not keep yet (the same gap CIV-006 records for the IFC model); the site3d scene wiring (`site3d.rs`: `SiteInput`
  carrying corridor sections and `landscape`, `Scene.instances`, building the road / hardscape / wall meshes,
  `pickSite`'s plant branch, plant boxes in `bboxOf`, `DEFAULT_COLORS` merging `LANDSCAPE_COLORS`) belongs to the
  `site3d` slice; `site3d-rail.js` (`boxProto` / `rotateQ`) is not ported, so the sleeper instances are exercised in
  `expandInstances` from a synthetic JS-shaped set; the `el` bodies come from the unported hardscape.js
  `hardElements` and are exercised from JS-shaped prism / prisms lists.
- **CivilCraft IFC corridor writer (CIV-009, the 0.16.0 re-plan's CivilCraft `ifc-civil-corridors` slice 1/1).** New
  `cc_civil::ifc_civil_corridors` ports ifc-civil-corridors.js (0.7.1 71.24, 71.26 B, 0.13 PERF.79) in full:
  `write_ifc_corridors(ctx, model)` is `writeIfcCorridors` — one per-feature writer of `writeCivilIfc`, taking the
  writer closures through the `CivilIfcCtx` trait (`X4`; `w.ent` / `w.pt` / `w.dir`; `root`, `pset`, `qto`, `element`,
  `body`, `shape`, `place`, `isCut`; `lx` / `ly` / `lz`, `um`, `m2`, `meshArea`; `O3`, `ax2d0`, `cBody`; `site` /
  `siteLP` / `siteKids.push`; `contain.set` and `put`; `designProps`, `alOut`, `MPS`; `counts` and `fin` / `R` / `E`).
  Ported: the surfaces (existing ground, graded, extra TINs; typed `mesh` or legacy `pts` / `faces`, empty ones
  skipped; `IfcGeographicElement` TERRAIN with `ObjectType` and `CadCraft_Surface`), the `PART` /
  `SIDE` / `COURSE` / `RP_NAME` tables, the roads (`IfcRoad` > `IfcRoadPart` CARRIAGEWAY / SHOULDER / ROADSIDE /
  SIDEWALK, `Pset_RoadDesignCriteriaCommon` with the design speed converted through `MPS`, `CadCraft_Corridor`, or an
  `IfcGroup` in IFC4 / 2x3), the parts (`IfcPavement` / `IfcKerb` / `IfcGeographicElement`; `Qto_PavementBaseQuantities`
  with width = area / length, `Qto_KerbBaseQuantities`, `CadCraft_CorridorPart`), the courses (`IfcCourse` PER course
  kind mapped to `IfcCourseTypeEnum` with `USERDEFINED` for base / subbase / capping / other; the shared `IfcMaterial`
  cache; `IfcRelAssociatesMaterial`, `Qto_CourseBaseQuantities`, `CadCraft_Course`, the part's `IfcMaterialLayerSet`
  and its `IfcMaterialLayer`s top down, one code per set), the railways (`IfcRailway` > `IfcRailwayPart` TRACK /
  SUBSTRUCTURE with `Pset_RailwayTrackStructurePart` / `CadCraft_Track`, or `IfcGroup`; `IfcRail` RAIL with
  `Qto_RailBaseQuantities` Length / Weight and `CadCraft_Rail`; `IfcTrackElement` SLEEPER with one shared
  `IfcRepresentationMap` box per `[length, width, depth]` key and each sleeper an `IfcMappedItem` of it (across × slope
  axes, cross product, local origin), `Qto_SleeperBaseQuantities`, `CadCraft_Sleepers`; the ballast bed `IfcCourse`
  BALLASTBED and the sub-ballast USERDEFINED with `Qto_CourseBaseQuantities` under the track quantities), the
  earthworks helper (`IfcEarthworksCut` / `IfcEarthworksFill`, `Qto_EarthworksCutBaseQuantities` /
  `FillBaseQuantities` UndisturbedVolume / CompactedVolume, `CadCraft_Earthworks` with the grid-method text; in 4.3 a
  cut voids the existing ground, is skipped without it and is never contained), the pads (graded TERRAIN top,
  `CadCraft_Pad`, earthworks, `IfcWall` RETAININGWALL with `Qto_WallBaseQuantities` and `CadCraft_RetainingWall`,
  sides as 1-based indices), the `IfcRelReferencedInSpatialStructure` / `IfcRelPositions` / `IfcRelAssignsToGroup` /
  `IfcRelAggregates` relations, the containment (`contain.set` of the 4.3 road parts and railway parts, `put` of the
  rest), `siteKids.push` of the 4.3 road and railway, and the counts (surfaces, earthworks, courses, roadParts, roads,
  railways, pads, walls). The token helpers are ported in the module (`step_string` the JS `stepString`,
  `step_list`, `real` = `R(v, d)`, `enum_tok` = `E(v)`); `fin`, `Math.hypot`, `Math.max` and the JS string / number
  conversions use the crate's `js` helpers. Tests: `apps/civilcraft/civil/tests/ifc_civil_corridors.rs` (3 oracle tests:
  IFC4X3, IFC4, IFC4X3 without existing ground; 4 unit tests) against
  `tests/fixtures/ifc_civil_corridors/oracle.json`, generated from the 0.16.0 JS `writeIfcCorridors` run under Node
  with a recording context over the same `model` JSON: every call (root / `w.ent` class, tag and ordered attributes;
  pset / qto rows; element spec; body mesh signature; shape; place; `isCut`; containment writes) and the final counts,
  containment map and site children match. Open: the writer context — the `ifc-civil` slice — is not ported yet, so
  the STEP writer (`ifc/writer.js` + the `ifc/schema.js` schema tables it orders attributes with), `writeCivilIfc`,
  the `element` / `body` / `shape` / `place` / `pset` / `qto` / `root` closures and `designProps` / `alOut` / `MPS`
  (`ifc/align-write.js`) are supplied by the caller; `ifc-civil-site` and `ifc-civil-networks` are their own slices.
  The recording context's `is_cut` follows the schema fallback (`IfcEarthworksCut` is not in IFC4, so a cut is an
  `IfcCivilElement` there and never a subtraction), as `ifc-civil.js`'s `element` does.
- **CivilCraft river structures (CIV-010, the 0.16.0 re-plan's CivilCraft `river-structures` slice 1/1).** New
  `cc_civil::river_structures` ports river-structures.js (0.8 SU.957): culverts, bridges and junctions in the 1D
  steady river model, reusing `cc_civil::river` and `cc_civil::river_solve`. Defaults: `struct_defaults`
  (`STRUCT_DEFAULTS`, m / ft). Culvert: `culvert_headwater` (`culvertHeadwater`) with the box / circle barrel
  geometry (area and top width at depth y, full-barrel hydraulic radius), critical depth from `Q²T = gA³` (capped
  at the rise, Brent), inlet control as the weir / orifice blend `(1 − φ)·(Q/(Cw·B))^(2/3) + φ·(Q²/(Cd²·A²·2g) +
  D/2)` with φ = clamp((HW/D − 1)/0.5, 0, 1), outlet control
  `(1 + Ke + Kf)·V²/2g + max(tw, (dc + D)/2) − L·S0` with `Kf = 2g·n²·L/(k²·R^(4/3))` and the larger as the
  control, the road weir share `Q = Cr·Lr·(HW − crest)^1.5` bisected with the barrels' flow (both sum to Q), and the
  flags overtop / submerged / fast. Bridge: `opening_section` (`openingSection`: the downstream section clipped to
  the abutments with interpolated endpoints, clamped banks, piers as ineffective areas with null triggers, n zones
  shifted and clipped, id `-bridge`, levees and fixed α cleared), and `bridge_upstream` (`bridgeUpstream`: energy
  through the opening with expansion `ce` over `rsB − rsD`, `choked` at critical depth when the opening cannot pass
  Q at the tailwater, up to the upstream section with contraction `cc` over `rsU − rsB`, then above the low chord
  pressure flow `Cd·An·√(2g(EGL − (zb + Z/2)))` or drowned `Cd·An·√(2g(EGL − WSd))` plus the deck weir
  `Cw·L·(EGL − deck)^1.5`, the upstream surface never lower than the energy answer, modes low / pressure / weir,
  flags choked / noconv / pressure / overtop, and `openingArea` at min(WS, lowChord)). `solve_structures`
  (`solveStructures`) sorts the structures by rs, places each between the sections below and above it, solves one
  subcritical profile per reach, carries the structure's headwater up as the next reach's `ws` boundary (`invUp + hw`
  for a culvert, `wsU` for a bridge), concatenates the rows, counts the flags and records each structure (q, tw,
  hwWse, control, qCulvert, qRoad, v, dc, flags); issues structsub, structplace, structreach. Junctions:
  `solve_network` (`solveNetwork`: reaches as a map, joinmissing / oneoutlet / joincycle checks, flows summed up the
  tree with `changes` cleared on a reach others join, the downstream reach's head water surface as the downstream
  boundary of each joining reach, junctions with into / ups / profiles { name, q, wse, parts }, and the
  `structures` key on profiles when the reach has structures) and `network_of` (`networkOf`: the `joinsTo` tree
  group in set insertion order, its reaches and profilecount issues, None when alone or unknown). Tests:
  `apps/civilcraft/civil/tests/river_structures.rs` (13 tests) against `tests/fixtures/river_structures/scenario.json`
  + `oracle.json`, generated from the 0.16.0 JS module run under Node: structDefaults (3), culvertHeadwater (15: box
  / circle, barrels, inlet / outlet control, road overtopping, submerged, fast, ft), openingSection (8), and
  bridgeUpstream (14: low, pressure, weir, choked, weir length, piers, ft), solveStructures (18: culvert / bridge,
  both kinds sorted, flow changes, super / mixed issue, no structures, placement / reach issues, ft, no profiles),
  solveNetwork / networkOf (8 / 9); plus independent known answers for the culvert formulas and flags, box / circle
  critical depth, the opening's clipping, bridge pressure / weir flows and choking, the carried-up water surface
  through structures, and the network's added flows / cleared changes / issues. Open: `river-extent`, `river-report`,
  `river-ui` / `river-section-ui` / `river-struct-ui`, `river-unsteady` and `problems-river` are their own slices;
  the river cluster is not wired into the project state or `cadcraft-cli civil` script ops yet (the Rust API is the
  entry point).
- **CivilCraft measure and label tools (CIV-011, the 0.16.0 re-plan's CivilCraft `measure-tools` slice 1/1).** New
  `cc_civil::measure_tools` ports measure-tools.js (0.12 SU.2032): the two-point 3D measure (`two_point`,
  `TwoPoint`: h, dx, dy, dz, slope, grade %, ratio H:1 with Infinity when flat, direction; `ratio_text`,
  `grade_text`, `two_point_text`), the lines a station can be measured along (`linear_elements`: alignments with
  their solved `Alignment`, feature lines flattened through `featureline::flatten_feature`, breaklines, pads,
  parcels, masses, section lines; `find_element`), the polyline / alignment station and offset (`station_offset`,
  `nearest_element`), the untrusted label records (`clean_labels`: the five kinds soe / point / slope / bearing /
  curve, finite coordinates under 1e10, show flags, dec 0-4, mm 1-6, the kind geometry, cleaned refs and piece
  numbers, 80-character names with controls to spaces, valid ids / `lb0` default, duplicate ids dropped, the 5000
  cap before the filter), the straight and circular pieces of a line (`segment_of` over alignments' line elements
  and the raw feature / pad / parcel / mass / section-line / breakline points with bulges skipped, `straight_pieces`,
  `nearest_piece`, `curve_of` over alignment arcs and `featureline::arc_of` bulges, `curve_pieces`, `nearest_curve`),
  and the label text and plan items (`label_curve`, `label_segment`, `label_station` live or as placed, `label_lines`
  for point / soe / slope / bearing / curve labels with the environment's units, angle format, line resolver,
  surface elevation and segment / curve finders, `label_items` on `C-ANNO-LABL`: the crosses, the slope arrow
  downhill, pointing and the stacked blocks with `flip`, per paper mm and `mmPerUnit`). The survey-tools.js subset
  the module imports is new in `cc_civil::survey_tools`: `direction_text` / `azimuth_of` / `angle_format` /
  `angle_text`, `line_label_text`, `line_placement`, `curve_facts`, `curve_lines`, `line_lines`,
  `stack_placement`, `clean_fields` and the field constants (`LINE_FIELDS`, `CURVE_FIELDS`,
  `DEFAULT_CURVE_FIELDS`). `i18n` already carries the 0.16.0 `mt.*` / `sy.*` strings. Tests:
  `apps/civilcraft/civil/tests/measure_tools.rs` (13 tests) against `tests/fixtures/measure_tools/scenario.json` +
  `oracle.json`, generated from the 0.16.0 JS module run under Node: twoPoint (12), ratioGrade / twoPointText
  (7 / 8), linearElements (5), findElement (16), stationOffset (34), nearestElement (11), cleanLabels (6: rich,
  sanitize, cap, custom ids, null / non-array), segmentOf (43), straightPieces (3), nearestPiece (9), curveOf (20),
  curvePieces (3), nearestCurve (11), labelStation (11), labelLines (91: point, soe, slope, bearing, curve in ft /
  m and dms / deg / gon / rad, live and as placed, fields and flip), labelItems (6: mixed, live, mm heights,
  mmPerUnit 1 / 2 / 0 / 0.5); plus independent known answers: the 3-4-12 triangle, flat / vertical / no-z measures,
  the decimal texts, a square and open line's station / offset, an alignment's own stations, label id and cleaning
  rules, point / soe / slope / bearing / curve text, the downhill arrow and text stack of the plan items, and the
  survey-tools helpers. Open: the rest of survey-tools.js (`inverse`, `fitLine`, `fitCircle`, `arcAlignment`,
  `PRESETS`) is not ported yet; measure-tools-ui.js / label dialogs are the egui side; `state.labels` is not wired
  into the project model or `cadcraft-cli civil` script ops yet (the Rust API is the entry point).
- **CivilCraft river-solve standard-step solver (CIV-012, the 0.16.0 re-plan's CivilCraft `river-solve` slice 1/1).**
  New `cc_civil::river_solve` ports river-solve.js (0.8 SU.957): the steady 1D water surface profiles by the standard
  step method. `geometry` prepares a section (zone, bank and ineffective boundaries inserted into the points; the
  elements between them with their n and LOB / channel / ROB region; each point piece bound to its element, a
  vertical wall going to the piece whose bed it bounds; `min_z` / `max_z` / `z_l` / `z_r`; the fixed α);
  `hydraulics` is `hydraulics(geo, ws, units)` (wetted A, P, T per element, `M1` = A·ȳ, the end walls above `z_l` /
  `z_r` flagged `walls` unless cut by an active ineffective area; conveyance by subdivision at every n change for
  the overbanks and one composite-n channel `(ΣPi·ni^1.5 / P)^(2/3)`, `K = Σ (k/n)·A·R^(2/3)` with k = 1 SI / 1.486
  US; α = `At²·Σ(Ki³/Ai²)/Kt³` clamped to ≥ 1 or the section's fixed α; inactive ineffective areas and levee
  cut-off ground contribute nothing); `brent` (Brent's method on a sign-change bracket, 1e-6 default tolerance, 200
  iterations, `{ x, ok, iter }`, NaN and `ok: false` without a bracket) and the golden-section refinement behind
  `critical_ws` (minimum specific energy by a 200-point scan, doubling the upper bound up to 40 times for walls, then
  golden-section to 1e-7); `normal_ws` (Manning normal depth where conveyance carries `q` at `slope`, by Brent on
  `K − q/√S`, None for a non-positive slope); `solve_profile` / `solve` with the three regimes (`sub` upstream from
  the downstream boundary; `super` downstream from the upstream boundary; `mixed` runs both and keeps the section
  with the larger specific force, flagging a hydraulic jump) and the loss terms (discharge-weighted reach length
  `L`, average conveyance `Sf = ((Q1+Q2)/(K1+K2))²`, contraction / expansion coefficient from the upstream section's
  `cc` / `ce`) and boundary kinds (`ws`, `critical`, `normal`). Rows carry every field of the JS row (`wse`, `crit`,
  `egl`, `minZ`, `depth`, `alpha`, `area`, `top`, `v`, `vch`, `froude`, `frCh`, `qLob`, `qCh`, `qRob`, `sf`, `k`,
  `specificForce`, `length`, `hf`, `hce`, `regime`, `flags`) and the flag counts; all six flag codes (critical,
  walls, froude, kratio, noconv, jump) and the eight blocking issue codes are ported. Tests:
  `apps/civilcraft/civil/tests/river_solve.rs` (9 tests) against `tests/fixtures/river_solve/scenario.json` +
  `oracle.json`, generated from the 0.16.0 JS module run under Node: geometry (9 sections incl. multiple n zones,
  ineffective areas, levees, vertical walls, duplicate points, fixed α), hydraulics (48 cases in m and ft: dry,
  mid, above the banks and above the section ends), Brent (9 cases incl. endpoint roots, no bracket, tight tolerance
  and a short iteration cap), critical / normal depth (37 / 41 cases incl. non-positive slopes and a water surface
  carried by the walls), solve (14 models: subcritical with flow changes and normal / critical / low downstream
  boundaries, supercritical S2 / S3 / upstream ws / critical boundaries, mixed with a hydraulic jump, ineffective
  areas + levees, ft units, fixed α, and blocking issues) and `solveProfile` (6 direct cases), plus independent
  known answers: rectangular critical depth `yc = (q²/(g·b²))^(1/3)` in m and ft, Manning normal depth by hand in
  m and ft, the energy balance closing on a subcritical run, the mixed jump flag, and a supercritical run holding
  Froude > 1. Open: `river-extent`, `river-report`,
  `river-ui` / `river-section-ui` / `river-struct-ui`, `river-unsteady` and `problems-river` are their own slices;
  the river cluster is not wired into the project state or `cadcraft-cli civil` script ops yet (the Rust API is the
  entry point).
- **CivilCraft river model (CIV-017, the 0.16.0 re-plan's CivilCraft `river` slice 1/1).** New `cc_civil::river` ports
  river.js (0.8 SU.957): `unit_const` (`UNIT_CONST`: m `{1, 9.80665}`, ft `{1.486, 32.174}`), `river_defaults`,
  `MAX_SECTIONS` / `MAX_POINTS` / `MAX_PROFILES` / `MAX_CHANGES` / `BOUNDARY_TYPES`, and the typed records (`River`,
  `Section`, `NZ`, `Zone`, `Ineff`, `Levee` / `Levees`, `Reach`, `Profile`, `Change`, `Boundary`, `Settings`,
  `Culvert`, `Bridge`, `Pier`, `Structure`, `Issue`, `RiverStation`). `clean_river` is `cleanRiver` (units,
  centreline, sections — non-decreasing offsets, bank clamp / fallback, n zones filtered and sorted / default three
  zones, reach lengths, cc / ce / alpha ranges, strict `gaps`, ineffective areas clipped and filtered, levees at the
  section ends, duplicate ids; profiles with changes and boundaries; settings; `joinsTo`; structures; every list
  capped) and `clean_structures` is `cleanStructures` (culverts: box / circle, span / rise,
  `barrels | 0 || 1` clamped 1..20, n / ke / cd / cw and the road fields with m / ft defaults; bridges: abutment /
  low chord / deck top checks, piers, cd / cw / cc / ce / weir length; ids including the seen ids of dropped
  structures); `new_river` is `newRiver`. Plan queries: `river_station`, `section_from_line` (crossing, reversal to
  left to right looking downstream, cut, longest run, banks ± bank around the thalweg, n zones, `gaps`, rounded
  offsets) and `sections_along` (square cut lines every spacing plus both ends, max 500, ids). Model queries:
  `ordered`, `set_reach_lengths` (channel = rs difference, overbanks = the plan distance between the overbank
  midpoints of the two cut lines, rs difference without lines), `flow_at`, `n_zones_for`, `ineffective_of` (own
  areas plus each levee's cut-off ground) and `check` (all 12 codes: nomodel, fewsections, noprofile, samers, banks,
  emptychannel, gaps, levee, ineffchannel, reach, nodown, noup). Tests: `apps/civilcraft/civil/tests/river.rs` (6
  oracle tests) against `tests/fixtures/river/scenario.json` + `oracle.json`, generated from the 0.16.0 JS module run
  under Node over TINs built with the `cc_civil::tin::Surface` grid / elevation semantics: cleanRiver (defaults, full
  model with structures, hostile input, array / null inputs, list caps, joinsTo), cleanStructures (m and ft,
  barrels, invalid entries, duplicate and seen ids), newRiver, riverStation, sectionFromLine / sectionsAlong over
  the valley TIN and a two-patch TIN (gaps), ordered, setReachLengths (with lines, without, mixed, short / missing
  lines), flowAt, nZonesFor, ineffectiveOf and check. Open: `river-extent`, `river-report`, `river-ui` /
  `river-section-ui` / `river-struct-ui`, `river-unsteady` and `problems-river` are their own slices; the river
  cluster is not wired into the project state or `cadcraft-cli civil` script ops yet (the Rust API is the entry
  point).
- **LEADER (FP16.10)** is in the engine with the reference's prompts, Format (arrow or none, straight or spline) and Undo;
  leaders draw the dot and open arrowheads and the curve. The note is typed on the command line, as MLEADER does here,
  because there is no multileader text editor; a multileader's text style is kept but not drawn (`Text` has no style).
- **ATTOUT and ATTIN (FP16.11)** write block attribute values to a tab or comma file and read them back by handle, one
  undo step each. Entity handles are not read from or kept through files: a handle here is the object's `handle` key and
  ATTOUT numbers the references itself, from 10000 (hex), as the reference does; whether the key survives a DXF or DWG
  save is not checked. `doc.blockEdit.map` has no counterpart. A host that cannot save or pick a file ends the command
  quietly (the reference prints `tables.export.nohost` or `tables.file.nohost`, keys no catalog file has).
- **MLEADERSTYLE (FP16.12)** lists the styles; the model (make, set, modify, rename, delete) is tested but no command
  can make a style yet, because the style window is not ported; the table is not written to DXF or DWG and MLEADER does
  not read the current style. Names sort by a natural, case-insensitive compare, not ICU's.
- **UCSICON and UCSMAN (FP16.20)** keep the icon state (ON, OFF, Origin, Noorigin, Selectable) and open the manager
  through the host; the engine has no command-line form for UCSMAN because the reference has none. Not there: the
  dialog, and the icon's clicks, grips, right-click menu and paint.
- **Snap cycling (FP16.21)**: the list (one candidate per kind and place, best first, at most 24) and the wrapping step
  are in the snap search (`pick::snap_cycle`). The Tab key and its status line are not wired in the windows.
- **NEWTEMPLATE (FP16.22)**: the rules (20 MB, one template, replace only when asked) and the command-line form
  (-NEWTEMPLATE: Use, File, None, Show) are in; a host without a store prints "The template is not available here."
  NEW does not start from the template: the engine has no new-drawing path that opens a drawing from bytes.
- **DIMREBUILD (FP16.30)** reads angular dimensions (an arc, two heads, a number with a degree sign) and rebuilds them with
  the same digits. Ordinate dimensions are not read: the tree has no ordinate dimension kind.
- **PBTABLE (FP16.31)**: new, rename, add or remove a column or row, rename a row and set a cell, each cleaned as PBLOCK
  is and refused with nothing kept if unsound. No grid dialog.
- **MarkupCraft page content reader, editor and edit layer (MRK-001, MRK-002, MRK-005; 0.16.0 `base-content.js`, `base-edit.js`).** `cc_io_markup::base_content`
  reads a page's own content into operator objects: `read_page` joins the page's `/Contents` streams keeping each
  stream's byte range, walks paths, clips, text runs, images (named and inline), form XObjects (by reference, with
  `MAX_FORM_DEPTH` and a seen-set against loops) and shadings in painting order with page-space boxes, matrices, path
  data, colour, line width and text-run geometry; `edit_blocker` refuses encrypted files and signed ones (`/Perms`,
  `/SigFlags`, a `/Sig` field with a `/V`). Helpers `content_streams`, `content_use_counts`, `stream_bytes`,
  `color_rgb`, the matrix functions, `objects_of_kind` and `objects_in` are in as well. Its two prerequisites landed
  with it: `base_lex` (`next_token`, `parse_ops`, inline-image end, byte ranges; caps on operations, tokens and
  nesting) and `base_fonts` (`font_info`: base/subtype/subset/two-byte, `/Encoding` with `/Differences`, Type 1
  built-in encodings, WinAnsi/Standard/MacRoman and Annex D glyph names, ToUnicode `bfchar`/`bfrange`, `/W`/`/DW`
  and `/Widths`, `have`/`seen`/`encode`, and the `cmap`/`metrics` problems). Tests: `tests/base_content.rs`, 9 tests
  whose expected JSON comes from the 0.16.0 JS modules run under node with pdf-lib on six hand-made fixtures
  (`base-content-1.pdf`: two page streams, a clipped path, Helvetica/subset-ToUnicode/Type0 Identity-H text, a form
  XObject, a form drawn twice, a named and an inline image, a shading; `base-plain.pdf`; signed, SigFlags, Perms and
  encrypted variants). MRK-002 added the writer half: `object_range`, `transform_edits`, `recolor_edits`,
  `delete_edits`, `run_advance`, `text_edits`, `object_edits` (with `ObjEdit`/`Recolor` options), `text_run` with the
  Helvetica/WinAnsi fallback for letters the run's font lacks, `path_op_bytes`, `name_token`, `apply_edits` (new
  Flate streams for touched streams only; shared page streams copied first; shared form XObjects copied per edited
  use with a new resource name and the `Do` renamed; page edits split back into its streams; across-streams and
  unknown-key refusals) and `append_content` (the page's streams wrapped in `q … Q` by a stream before and after
  them). `base_lex` gained the minimal writer helpers `splice` (with `ByteEdit`), `num`, `ascii` and `string_token`.
  Tests: `tests/base_content_writer.rs`, 7 tests whose expected JSON comes from the 0.16.0 JS run under node with
  pdf-lib (`tests/data/base-writer-oracle.json`: 75 edit cases, 16 apply cases including a shared page stream
  (`base-shared.pdf`) and shared form copies, and 3 append cases; saved output is written and read back through this
  crate's writer). MRK-005 added the edit layer `cc_io_markup::base_edit`: `clean_base`/`clean_pasted` clean one
  sheet's edits (untrusted autosave data; limits in `LIMITS`), `empty_base`/`is_empty_base`, `with_move`,
  `with_patch`, `with_delete`, `with_added`, `with_nodes`, `with_picture` return the next state, `pasted_d`,
  `added_bytes`, `page_edits`, and `build_working` writes every sheet's edits into a working copy from the
  original bytes: replacement pictures embedded and named `McPicN` in the resources of the content that draws the
  old picture, Helvetica named `McHelv` in a run's fonts where its font lacks letters, `apply_edits`, and pasted
  pages embedded once per file as form XObjects appended with the added paths (with pdf-lib's `q`/`Q` page
  normalization and resource dictionaries). The edited geometry is exposed too: `object_geom`, `flatten_d`,
  `shown`, `hit_test`, `in_rect`, `box_of`, `outline`, `nodes_of`, `move_node`, `content_from_list` and the
  base64 helpers. Tests: `tests/base_edit.rs`, 13 tests whose expected JSON comes from the 0.16.0 JS run under
  node with pdf-lib (`tests/data/base-edit-oracle.json`): state cleaning and every `with*`, pasted PDFs,
  flattening/geometry/point editing, `shown` with hit/marquee/box/outline, `page_edits`, and `build_working` on
  the `base-*.pdf` fixtures (move/recolor/delete/nodes, text with the Helvetica fallback, PNG/JPEG replacements,
  pasted plain/rich/shared pages and a bad paste, refusals, blocked files, page skipping) plus the caps. MRK-007
  finished `base_lex`: `write_ops` (with no edits the streams come back byte for byte, with edits it is `splice`;
  `num` now keeps JS's `toFixed(4)` spelling at 1e21 and above) and `token_value` (numbers, names and keywords as
  themselves, strings and hex strings as byte arrays, arrays as arrays, dicts as objects keyed by their keys, a
  bracket token as `undefined`; dict keys follow JS property-key spelling). Tests: `tests/base_lex_writer.rs`, 7
  tests whose expected JSON comes from the 0.16.0 `base-lex.js` run under node (`tests/data/base-lex-oracle.json`:
  23 streams covering every token kind, escapes, nesting, inline images and damaged streams; 54 edit cases,
  `num`/`stringToken`/`ascii` cases, and synthetic `tokenValue` tokens). MRK-010 finished the Replace pages
  family (`pages.js`, FX.848): `cc_io_markup::pages` gains `replace_pages` (the run of `count` pages from `at`
  replaced by another PDF's pages, page for page or first for first; the old first page's `/MarkupCraftSheet`
  carried over, `/VP` + `/MarkupCraftCal` when `sameFrame`, `keep_markups` transferring the markup annotations and
  their pop-ups with `/P` moved to the new page, the labels rewritten by `orderReplace`, then unreachable old
  objects let go; returns bytes, `count`, `kept`, `same_frame` and `freed`), `retarget` (rewrites `/Outlines`,
  `/Names`, `/Dests`, `/OpenAction`, `/AA` and link actions from old page references to new, never climbing into
  pages), `drop_unreachable`, and `frame_of`/`page_frames` (inheritable `/CropBox` else inheritable `/MediaBox`,
  inheritable `/Rotate`, the page's own `/UserUnit`); `cc_markup::pages` gains `order_replace` and
  `Frame`/`same_frame`. Tests: `tests/pages_replace.rs`, 4 tests whose expected JSON comes from the 0.16.0
  `pages.js` run under node with pdf-lib (`tests/data/pages-replace-oracle.json`, fixtures
  `pages-replace-base.pdf`, `pages-replace-src.pdf`, `pages-replace-frames.pdf`, `pages-replace-empty.pdf`):
  18 `orderReplace` cases, the page frames and 16 `sameFrame` cases, 18 `replacePages` cases (outlines, name-tree
  and old-style `/Dests`, open action, catalog and page `/AA`, links, direct and indirect annotations, pop-ups,
  `/CropBox`, inherited `/MediaBox` and `/Rotate`, `/UserUnit`, labels, kept/freed/sameFrame and a structural
  read-back of the saved PDF) and 9 refusals, plus `retarget`/`drop_unreachable` directly on a clean file (8
  destinations rewritten, nothing dropped). After MRK-010 the MarkupCraft 0.16.0 queue is UI-only: MRK-003/004
  (egui Content tool) and MRK-006/008/011/012/013/014/015 (the worklist's UI rows: copy area, layers, notes,
  touch pointer, Notes-tab tools, Save a clean copy, New blank set). MRK-003 and MRK-004 landed the egui Content
  tool UI and `content-clip`'s `copyContent`/`isolateState` (below); MRK-006 landed the Copy area tool UI
  (below); MRK-008 landed the Notes-tab tools UI (below); MRK-011 landed the Notes UI (below); MRK-012 landed the
  touch pointer and wheel pad (below); MRK-013 landed the Layers UI (below); MRK-014 landed the New blank pages
  UI (below); MRK-015 landed the Save a clean copy UI (below) — the MarkupCraft 0.16.0 queue (MRK-001…MRK-015) is
  complete: every slice's engine and UI is in, and what each leaves open is listed under it. Spec gaps: content
  streams are decoded by this crate's writer-side decoder (Flate and unfiltered; LZW, ASCIIHex, ASCII85 and
  RunLength report "unreadable content stream" where pdf-lib decodes them), `parse_ops` stops at a token budget
  where the JS has no limit, `apply_edits` refuses a direct (unreferenced) form XObject (`direct-form`) instead of
  writing it back, and does not follow form resources inherited through a direct parent dictionary. `base_edit`'s
  `build_working` refuses a replacement picture or pasted page whose bytes this crate's PNG decoder or stream
  decoder cannot read (`picture`/`paste`) where pdf-lib would throw or decode LZW/ASCIIHex/ASCII85/RunLength and
  interlaced PNGs; the pasted page copy caps recursion depth (64) and copied objects (500,000) for hostile input;
  an inherited direct `/Resources` dictionary is copied rather than shared with the other page. `base_lex`
  `write_ops` refuses an operation list whose byte ranges overlap or run past the stream (the JS `subarray` would
  silently duplicate bytes), and `token_value` turns a non-finite number into null (JSON has no Infinity or NaN).
  `pages.rs` `frame_of` gives its own error text where a page has no usable `/MediaBox` or a box entry is not a
  number (pdf-lib throws there), an annotation whose `/Subtype` is not a name is ignored where the JS `asString`
  call would throw, and `order_replace` clamps hostile non-integer or negative array lengths (JS `Array(...)`
  throws `RangeError`); `retarget` and `drop_unreachable` are public helpers for tests and later wiring where the
  JS keeps them module-private, and the replace-pages UI dialog itself is not built (UI slice; worklist pages-ui).
- **MarkupCraft page content tool UI (MRK-003 slot 1/2, MRK-004 slice 2/2; 0.16.0 `base-ui.js`, `content-clip.js`,
  `clipboard-ui.js` Content branches, `chest.js` stamps, the `props-ui.js` content branch).**
  `cc_markup::model::Store` gains `base` (sheet key → the cleaned `base-edit.js` state as JSON so layer 2 stays under
  `cc-io-markup`), `Op::Base` and `Tx::set_base` (an empty state or null removes the sheet; undo / redo / put-back
  share the markups' history; `drop_sheets` forgets a file's edits), with `tests/base_state.rs`.
  `studio/ui-egui/src/baseui.rs` is the Content tool in egui: pick Shapes / Pictures / Text; click and Shift-click
  selection, window and crossing box select; hover; move (Shift locks to one axis); resize by the eight box grips
  (Shift keeps proportions); arrow-key nudge (1 pt, 10 with Shift); Delete / Backspace; Enter or double-click edits a
  path's points (drag an anchor or curve handle); a double-click on a line of text edits its words in the line's own
  font, with the Helvetica fallback notice and the disabled reason (no metrics, cmap problem, Type3); line colour,
  fill colour and line width (0–72 pt) on the selected shapes; Put back as it was (one object) and Put this page back
  as it was; the changes count and the hint / scan / empty / note / refusal / blocked lines. The overlay draws hover
  and selection outlines, the box and grips, the points or handles and the selection window. It is wired into
  `markuptools::TOOLS` and the toolbar (`content`, `vector-pen`), the sheet view's pointer, keys and overlay, and the
  Properties panel's content branch; `markuplive` skips `Op::Base`. Every edit is a dry run (`object_edits` and the
  page stream ranges, refusals in the catalog's words) and one `Store::change` step; after a change the working copy
  is rebuilt (`build_working`) for the view (`PdfFile::base_doc`) and Save writes markups into it (`PdfFile::base_work`),
  as the JS `rebuild` / `bytesFor` do. Tests: 10 `baseui` unit tests on `base-content-1.pdf` and
  `base-edit-curve.pdf` (grips and scale, shown objects and click / Shift-click, window and crossing select,
  move / undo / reset / nudge, grip resize, delete and the `gone` refusal, edit points, words, overlay, blocked and
  scan notes) plus `tests/base_state.rs`. MRK-004 landed slice 2: `cc_io_markup::base_edit::isolate_state`
  (`isolateState`: every unselected path, picture, text run and colour blend marked deleted, clip paths and objects
  whose removal would not write kept, `add` filtered to the selected items) and `copy_content` (`copyContent`: box
  with half the widest stroke + 0.5 padding, the isolated working copy, the page copied alone into a new document
  by `cc_io_markup::pages::single_page_pdf` — annotations, `/B`, `/StructParents`, `/Tabs`, `/AA` and the boxes
  dropped, `/MediaBox` the box, `/Rotate` 0 — base64, `kinds` counted; refused `empty`, `big`, a blocker or
  `unreadable`) with `tests/base_content_clip.rs` (3 tests); `cc_markup::content_clip`'s `paste_content` and new
  `clip_str`/`norm_rotate`; `cc_markup::chest` takes `items` and `content` stamps and `stamp_tool` (with
  `tests/chest_stamp.rs`, 3 tests); the Content tool in `baseui.rs` copies / cuts / pastes (place, pointer, offset
  with the page's rotation) / duplicates its selection, replaces a picture from the host's PNG/JPEG picker, puts
  markups into the page (`content_from_list`, one undo step removing them and adding their paths), asks the stamp's
  name (`Dialog::StampName`), stores the page's edits for autosave (`file_state`/`restore`, `base_file_state` /
  `base_restore`), widens its tolerances with `touch` (14/16/7 px, bigger grips) and keeps `contentKinds` in the
  tools' prefs (`content_kinds`, read at open into `BaseUi::kinds`); `pdfview` keeps the content clip in memory,
  `paste` takes whichever clip is newer, the Content branches of Ctrl+C/X/V/D, the toolbar's Copy / Paste buttons and
  More ("Edit") menu act on the Content selection, the single-letter tool keys are wired (`cc_markup::toolkeys`,
  `b` = Content, Shift+C = cloud) and a click with a stamp made from a selection places it (content clip pasted at
  the pointer, clip items placed with `place_clip`); the Properties panel has Copy, Save as a stamp…, Replace
  picture…, and Save as a stamp… / Put into the page for markups. 5 new `baseui` tests (15 in all). Spec gaps:
  the box select keeps its corners in page space and reads crossing from the screen x (the JS direction test); a
  page whose content cannot be read shows the blocked message instead of the JS exception; another window's
  replayed ops ignore `base`; `copyContent`'s one-page PDF is built by this crate's writer (the document structure
  matches — one page, the box as `/MediaBox`, `/Rotate` 0, no annotations — but it is not byte-compared with
  pdf-lib); the content clip is kept in memory only (the JS localStorage copy is not read or written, so another
  window does not see it); the JS right-click context menu is not in the egui app (right-click pans), so its
  Content branches live on the toolbar's More ("Edit") menu, the keys and the Properties buttons; `touch` is a
  `BaseUi` flag with no toggle in the window yet (the touch pointer is a later UI slice); MarkupCraft has no
  autosave document in the egui shell yet (only CadCraft and TakeoffCraft keep recovery copies), so `file_state` /
  `restore` are ported and tested but called by nothing yet; `contentKinds` lives in the tools' prefs
  (`contentKinds`), not a separate settings store.
- **Block matching (FP16.32)** can match copies that differ only in a plain text; the far-point search of a pattern now
  uses the kind of the object that holds the point (a pattern anchored on a text beside lines found nothing before). The
  text-to-attribute plan of BCONVERT is not ported (no BCONVERT).
- **MarkupCraft Copy area tool UI (MRK-006; 0.16.0 `areacopy-ui.js`, `clipboard-ui.js`'s `currentAreaClip` /
  `pasteArea`, over `cc_markup::areaclip`).** `studio/ui-egui/src/markuparea.rs` is `installAreaCopy` in egui: the
  rectangle / ellipse / freeform drag (screen points while dragging, the outline kept in PDF user space at the release;
  freeform adds a point every 3 px and needs 3 points; a box under 4 px or a too-small outline says "too small"); the
  bar over the sheet (`area.bar`: Rectangle/Ellipse/Freeform pressed buttons, Include markups, Resolution — As on screen,
  72, 150 or 300 dpi — Copy, Save as PNG, Copy as overlay, Color over `TINTS` including Own colours, Strength 10–100 %
  in steps of 5); the options kept in the tools' prefs as `areaCopy` (`shape`, `markups`, `dpi`, `tint`, `opacity`;
  hostile values cleaned); Edit › More › Copy an area of the page… (`menu.copy_area`), `markup.tool=areacopy`, and the
  `markup.area` command (`shape:`, `markups:on|off`, `dpi:`, `tint:`, `opacity:`, `copy`, `overlay`, `png`, `clear`)
  with `markup.down` / `markup.move` / `markup.up`; Ctrl+C and Enter copy, Esc drops the area or drag; the outline is
  painted with the action colour's 8 % fill and a 1.25 px dash (5, 4). Copy renders the area through the new
  `cc_io_takeoff::pdfread::render_region_rgba` (hayro, the page drawn through the crop transform at the requested dpi —
  the whole page is not rasterised) on the working copy with page-content edits; with Include markups the shown markups
  of the sheet (locked ones unlocked in the throwaway copy, foreign left out) are flattened into that page by
  `write_marked_up` (`Flatten::All`, the file's `remove_refs` applied) and rendered with it; an ellipse or freeform is
  cut by a 4×4 sub-scanline nonzero clip; Copy as overlay runs `areaclip::overlay_pixels` (paper to see-through, the
  chosen tint); the resolution is lowered (6 tries, the JS's `sqrt(max/bytes) * 0.9`) until the PNG fits
  `AREA_MAX_BYTES`; `make_area_clip` makes the clip with the sheet scale's `real` `{mmPerPx, unit}` when the sheet has
  one, overlay `{opacity, tint}` for an overlay, the sheet key and `TAB` as source. The clip goes to the shared store
  under `AREA_KEY` (`SharedStore`, the port's localStorage) and stays in `PdfView::area_clip`; the status line is
  `area.copied` / `area.copied.overlay` + `area.copied.apps` (the store took it) or `area.copied.tab`, `area.lowered`
  and `area.no_scale`. Save as PNG puts `<sheet title or "sheet"> (area).png` in the view's outbox and says
  `area.png.done`. `has_clip` sees an area clip and Paste takes an area copied last as an image markup at its size
  (`paste_area`: `real.mmPerPx / cal.mmPerPt` on a scaled sheet, else `ptPerPx`; `place_rect` with the page's rotation at
  the pointer or stepped from the view's middle; an overlay's `opacity` in the style; one undo step `area.paste.undo` /
  `area.paste.undo.overlay`; `area.paste.done` + `area.paste.real`/`area.paste.paper` + `area.paste.lineup`), with
  `current_area_clip` choosing the newer of the window's clip and the shared store's cleaned one. Tests: 6 `markuparea`
  unit tests on `base-content-1.pdf` (drag shapes and too-small, options round trip and hostile prefs, copy + AREA_KEY
  handoff + clip fields and pixels, overlay + real size + ellipse cut, Save as PNG + paste at its size on a 1:100 sheet
  and from another window's shared store + overlay style, newest-clip paste and `has_clip`). Spec gaps: the desktop and
  web windows have no image clipboard service (only plain text), so Copy never reports the system clipboard as written
  (`area.copied.apps` / `area.copied.tab`; Save as PNG is the path for other programs); the renderer's 40 Mpx cap lowers
  the dpi before an area that would pass it where the JS canvas allows up to 8000 px a side; the canvas clip's
  antialiased edge is 4×4 sub-scanline coverage; a file whose markups cannot be written for the flatten (an encrypted
  file) fails the copy where the JS still paints them; the notes pasteboard (`onToBoard`, the bar's "To the pasteboard"
  button) is not ported yet; `clipboard-ui.js`'s "Line up a picture with two points" and pasting an area picture from
  the system clipboard (`sameImage`) are not ported; the options' cleaning is stricter than the JS spread over defaults
  (tint, opacity and markups are validated too); the markups are rendered from their flattened appearance streams
  (hayro) rather than pdf.js painting the display lists, so antialiasing may differ slightly. (The notes pasteboard's
  `onToBoard` / the bar's "To the pasteboard" button landed in MRK-011, below.)
- **MarkupCraft Notes-tab tools UI (MRK-008; 0.16.0 `tasks-ui.js`, over `cc_markup::{redline,permit,progress,hazop,voice,changes}`).**
  `studio/ui-egui/src/markupnotestools.rs` is `installActions`' tools and lists in egui:
  - **Tasks tab details** (`notes_tools_sections` below the task list): Redline to revision (`redline.h`/`redline.note`:
    the revision field — 60 chars — Export redline file, Load answers file…, `redline_status`); Permit review comments
    (`permit.h`/`permit.note`, Bring in comments (CSV)); HAZOP node boxes (`hazop.h`/`hazop.note`, the print-scale
    field typed with a comma or dot decimal, Bring in node boxes (JSON)); Site progress (`progress.h`/`progress.note`,
    Bring in progress (JSON)). Each runs its engine and builds the same status line as the JS: `permit.done` /
    `progress.done` / `hazop.done` with the sheet title, `permit.bad` for the skipped rows, `hazop.outside` for the
    nodes off the page, `permit.no_sheet` / `permit.none` / `progress.none` / `hazop.none` / `hazop.badscale`, and
    `permit.fail` for a refused write; one undo step per import with the JS label (`permit.undo`, `progress.undo`,
    `hazop.undo` with its count). `permit_notes`/`progress_notes` are called with the 26 pt row step, the sheet key,
    the view box, the author and the page's words; `hazop_markers` with the typed scale (mm × 72/25.4 × scale).
  - **Notes tab** (new right-panel tab `notes`, `tab.notes`, `markup.tab=notes`; `notes_tools_panel`): the heading
    `pnotes.pins.h`, `notes.note`, Record a voice note, Pin a decision, the decision form (`notes.decision.text`,
    the 3-row 1000-char editor, `notes.decision.replaces` over "Nothing earlier" and the live Decided decisions cut
    to 60, Pin it / Cancel), `notes_status`, and the notes list from `voice::pinned`: title (decision words or the
    note's text or the voice caption), meta (sheet title, author, the decision's `short_date` or `notes.seconds`),
    the chip (`notes.state.<state>` or `notes.voice.subject`), a click jumping to the markup, Play for voice notes,
    and `notes.empty`. `decision_save` calls `voice::add_decision` with the open sheet's view centre, the author and
    the picked earlier decision; `notes.pinned` on success (the form closes and clears), the engine's refusal in
    the status otherwise.
  - **Compare tab** ("Compare two sets", when several files are open): List the changes (`changes.run`) runs
    `changes_between` — the first and last open files, `slip::match_sheets` over `sheetFacts`, per pair
    `vecdiff::diff_segments` (tol 1.5, step 2), the words from `cc_io_markup::text::text_content` as
    `{str, x, y}`, `changes::describe_changes` (minChange 6, gap 18, tasks true) and `changes_text`, kept in
    `Compare.changes`/`changes_text`; the changes box (`changes.h`) shows the text, Copy the list
    (`ctx().copy_text`, status `changes.copied`) and CSV (`What changed.csv` from `changes_csv_rows`, columns
    sheet, what, where, size, detail) — disabled when the last run refused, with the refusal sentence kept in the
    box as the JS does (fewer than two files, or the same file twice). As in the JS the matched pairs come from
    the new file's sheets, so a dropped sheet is not listed.
  - **Wiring**: `PdfView::notestools` (`NotesToolsState`: `redline_rev`, the five status lines, `hazop_scale`,
    `decision_open`, `decision_text`, `decision_supersedes`); `want_pick` values `answers-open`, `permit-import`,
    `progress-import`, `hazop-import`, `voice-pick` handled in `lib.rs` (UTF-8 lossy text for the JSON/CSV files,
    the bytes for a recording); commands in `pdfcmd.rs`: `markup.redline` `export[:REV]` | `answers:PATH`,
    `markup.permit PATH`, `markup.progress PATH`, `markup.hazop PATH`, `markup.voice PATH`, `markup.decision TEXT`,
    `markup.changes`; `markup.tab` accepts `notes`. Redline answers use the JS fallback author "CadCraft"
    (`redline.applied` with the applied/unknown counts, `redline.bad` otherwise); redline export builds the package
    with `redline::build_redline` (Open markups, the open sheets' key/sheetNo/title/view/file and calibrated
    mmPerPt), `redline_file_name`, one-space pretty JSON (as `JSON.stringify(pkg, null, 1)`) into the outbox, and
    says `redline.exported` (both the section's status and the window's message) or `redline.none` — this also
    closes the redline export/import panel item left open under M.8/M.14.
  - Tests: 9 `markupnotestools` unit tests (container durations: WAV, Ogg/Opus, WebM EBML, MP4 mvhd and the bit-rate
    fallback; permit CSV → notes + skipped rows; progress JSON → notes newest first, Open when off plan; HAZOP
    rectangles at scale, outside nodes, comma decimal and bad scale; redline answers applied/unknown/refusals;
    redline export file name, package and `redline.none`; voice note bytes/duration/undo + Play to the outbox + the
    too-long refusal; decisions pinned/superseded/empty words refusals; changes between two one-page files, the
    refusal and the CSV).
  - Spec gaps: the egui shell has no microphone capture (`MediaRecorder`/`getUserMedia`), so Record a voice note
    opens the host's picker for an audio file and imports its bytes as the recording; the length is read from WAV
    (data over byte rate), Ogg/Opus (the last granule less the pre-skip at 48 kHz), WebM (Info Duration ×
    TimecodeScale) or MP4 (`mvhd` timescale/duration) and otherwise estimated at the 24 kbit/s default, and the
    MIME type comes from the extension (unknown → `audio/webm`); there is no audio playback, so Play hands the
    decoded bytes to the host's save as `<id>.<ext>` and says `notes.noplay` (the JS plays an `Audio` element);
    `notes.recording`, `notes.stop`, `notes.denied` and `notes.nomic` therefore do not occur; the JSON parse error in
    `redline.bad` is serde_json's sentence where the JS shows `JSON.parse`'s; the changes list's word positions come
    from this port's `text_content` (the JS pdf.js items) so a word-change line may differ where the two readers
    disagree; the Notes tab's `pnotes` block (notes-ui.js) landed in MRK-011 (below); `redline-export` has `all` only
    in the command's engine call, the panel exports Open markups as the JS panel does; and the agents.js tools over
    these engines (`pins_list`, `decision_add`, `redline_answer`, `redline_export`) are not added as commands here.
- **MarkupCraft Notes UI (MRK-011; 0.16.0 `notes-ui.js`, over `cc_markup::notes`/`private_notes` and the model).**
  The model gained `notes-ui.js`'s store state and helpers: `Markup::rough_box`/`model::rough_box`, `Store.notes_shown`
  (the Show notes switch; `false` hides notes in `Store::shown`), `Store.default_scope` (applied by `Tx::add` to a
  markup that has no scope and is not `foreign`), `Store::every_on`/`everything` beside the now shared-only
  `on_sheet`/`all` (`Store::is_shared` checks the scope half; `PdfView::off_page`/`is_shared_markup` add the
  pasteboard half from the page view boxes), and `cc_markup::notes::{seal_private_on_pages, adopt_lists_on_pages,
  adopt_from_host_on_pages}` (a sealed markup's `sheet` is its page index, as `sealMine`/`noteFromData` write and
  read it). `studio/ui-egui/src/markupnotes.rs` is the UI:
  - **Pasteboard**: `notes_board_box` = `boardBox()` (the sheet's view box grown 40 % × 8 %, then every non-shared
    markup on the sheet); `notes_show_board` = `showBoard()` (show notes, `zoom_to_box(b, 0.95)`); `notes_place_snapshot`
    = `placeSnapshot(clip)` (a Copy area clip as an `image` markup beside the sheet at its paper size, 18 pt gap, under
    what is already beside it, `scope` = the default scope or a note; one undo step `pnotes.undo.snapshot`, then
    `pnotes.snapshot.done`). `markuparea.rs` adds the bar's "To the pasteboard" button (`pnotes.snapshot.bar`,
    `area_to_board` = `toBoard()`: `makeAreaClip` with `real`/`overlay` null, then `notes_place_snapshot`).
  - **Tags**: `note_tag_items`/`paint_note_tags` = `paintTags`: when notes are shown, the Note/Private tag at each
    note's top left (10 px semibold white on `#9a6a00` / `#6d3fc4`, 14 px bar 15 px above, 8 px padding); shared
    markups and foreign annotations get none.
  - **Properties**: `notes_scope_control` = `scopeControl` in `markupprops.rs` for one markup (when unlocked, after the
    thread) and for the editable multi-selection (after the style controls): Regular markup / A note / A private note,
    "mixed" when they differ. `notes_set_scope` = `setScope`: skips locked and foreign markups, asks for the passphrase
    before `private` (the prompt applies the scope once it opens), one undo step `pnotes.undo`, turns notes on when a
    scope is set. `notes_set_default_scope` = the "New markups are" select (`store.defaultScope`, prompt for private,
    status `pnotes.new.*`).
  - **Notes tab `pnotes` block** (`notes_pnotes_panel`, at the top of `notes_tools_panel`): Show notes, `pnotes.about`,
    New markups are; Show the pasteboard / Snapshot to the pasteboard (sets the Copy area tool);
    `pnotes.private.h`, the state line `pnotes.state.<state>` with the open private-note count, Set a passphrase /
    Unlock, Lock, Open notes from another device, Forget on this device; `pnotes.send.h`/`pnotes.send.note`; and
    `pnotes.list.h` with every non-foreign, non-shared markup (text/label/comment or its type name, 80 chars, the
    sheet title; a click shows notes and jumps). The passphrase and forget dialogs (`notes_dialog`) are
    `ensureOpen`/`openMore`/`forget` (`pnotes.setup.*`, `pnotes.unlock.*`, `pnotes.pass.short`/`differ`/`wrong` keep the
    dialog open; `pnotes.pass.warn`/`pnotes.pass.remember.note`; Forget asks first). `notes_lock` = `lock()` (seal
    private notes into the file's sealed list / host store as `seal_private_on_pages`, drop them from memory, clear
    undo/redo, drop a `private` default scope, clear the selection, lock the keychain, `pnotes.locked`);
    `notes_prompt_submit`'s unlock adopts the sealed blobs (`pnotes.opened`/`pnotes.ready`), More adds a passphrase
    (`pnotes.more.none`), Forget clears the keys (`pnotes.forgotten`).
  - **Wiring**: `Store.notes_shown` replaces `MarkupTools.notes_shown`; prefs keep it as `notesShown` in
    `markupcraft.json` (`prefs_json`/`notes_load_prefs`, `MarkupTools::prefs_dirty`); Shift+H toggles it;
    `markup.notes` accepts `open | close | toggle | shown:on|off | board | scope:regular|note|private |
    new:regular|note|private | seal | adopt | file` (the last three keep the earlier Notes panel's direct keychain/host
    actions); `markup.notes open` selects the Notes tab. `on_sheet`/`all` now leave notes out (lists, exports, copy,
    slip carrying, scripts read `Store::on_sheet`/`all`), while drawing, tags, picking, selection, texture loading and
    the page count use `every_on`; `Store::shown` hides notes with the switch. `PdfView::zoom_to_box` adds `zoomTo`.
  - Tests: `markupnotes` 7 UI unit tests (scope control + passphrase setup validation/mismatch + undo + locked/foreign
    skipped; default scope on new markups, toggle hiding/clearing/status, prefs `"0"`/default; pasteboard box, off-page
    / shared, show board zoom, snapshot placement/scope/null clip, commands; tag items for notes only, hidden with
    the switch, the list's filter and sheet title; lock → locked/sealed/undo cleared → unlock adopts on its sheet →
    forget off; wrong passphrase keeps the dialog and a private default waits for unlock; the pnotes block, setup
    prompt, forget question and Properties scope control draw under egui) and `tests/notes_ui.rs` 3 engine tests
    (`rough_box`, default scope shared/shown/everyOn, indexed sealing/adoption/unopened blobs).
  - Spec gaps: the desktop port has no IndexedDB host binding, so the host store is this window's in-memory
    `notes_host` map under a uid (as FP14.markupcraft.193 had it) and the "Sending this file" words are always
    `pnotes.send.note` (no project store is announced); the PDF writer/reader does not yet write or read
    `/MarkupCraftNotes`, so Save neither packs plain notes nor their sealed blobs, recovery's `stateFor`/`restore`
    are not wired, and `packFor`'s delete-on-save of private notes is not called; the pnotes block's Save a clean
    copy button (`pnotes.clean`) landed in MRK-015 (below: `save_clean`, which filters notes, private notes and the
    pasteboard through `clean_copy` and `is_shared_markup`); a sealed blob is adopted onto the current
    file's pages (exact for one file, approximate when blobs of several files share one sealed list); the off-page
    half of `isShared` is applied by `PdfView` (drawing/picking/notes, and save_clean), while `Store::on_sheet`/`all`
    filter by scope only, so a scope-less markup drawn wholly beside the sheet can still appear in a list/export or
    in Save's copy (save_clean leaves it out); the tag font is
    egui's bold proportional face where the JS asks for `600 10px system-ui, sans-serif`; `notes_lock` files the
    sealed blob directly (no uid write for a file with no uid yet) and `seal`/`adopt`/`file` keep English status
    lines where the JS has the save-driven paths; `UiRng` is a deterministic xorshift seeded from the store's clock
    and counters, not an OS random source.
- **MarkupCraft pointer-ui touch path and wheel pad (MRK-012; 0.16.0 `pointer-ui.js` lines 15–110 and the wheel
  listener, over `cc_markup::wheel_pad`).** `studio/ui-egui/src/markup_touch.rs` is the touch state machine of
  `pointer-ui.js`: `Touch` (`touches` in the order the fingers went down, `gesture` = `{mid, d}` or `Ending`,
  `tap`, `lastTap`, `press`, `touchMode`), `Down` (`view.page`, `pressTool()`, editing, aligning), `Consumed` (what
  each event's `stopImmediatePropagation` takes from the pointer stream) and `Step` (`SecondFinger`, `Tap` with
  `dbl`, `LongPress`, `Pinch`, `Cancel`); `pinch()` reads the first two fingers; `LONG_PRESS_MS` 500, press/tap slop
  10/12 px, double tap 400 ms / 24 px, the browser's cancelled-finger long press 350 ms; `is_swipe` / `wheel_zoom`
  map egui's wheel event (content-movement sign, line ×16, page ×400, ctrl pinch) to `PadDetector::is_swipe` and
  `exp(-dy * (ctrl ? 0.01 : 0.0018))`. `PdfView::show` drives it every frame from `egui::Event::Touch` (Start /
  Move / End / Cancel in order, ids tracked) plus the `Event::PointerButton` press that turns `touchMode` off; a
  `Touch` Start on a press tool (`MarkupTools::press_tool`: count, note, poly, three-click angle, Arc, a pending
  two-point second click, or the Field placing — the JS 'record' tool) defers the press to the lift (`Step::Tap` →
  `gesture_down`, `detail` 2 for a double tap) and consumes the pointer press; the second finger clears the first's
  deferred tap and drag (`MarkupTools::cancel_drag`, `PdfView::stamp_press`) and starts the pinch; moves and ends
  of a gesture or a pending tap consume the pointer stream, so the first finger of a pinch never leaves a mark; the
  pinch does `zoom_about(d / gesture.d, mid)` then pans by the midpoint's move; the long press (timer, or a
  cancelled finger held ≥350 ms) ends a pending outline (`finishPoly`), opens a text / callout / note's editor
  with Select, and selects any other unlocked markup; `Step::Cancel` runs the pointercancel listener (`baseui.cancel`,
  drag dropped); `PdfView::pointer` is null while a finger is down. `touchMode` (`ST.touchMode` and the root's
  `is-touch`) sets `MarkupTools::touch` (pick tolerance 14 px vs 5, grip 16 vs 6, Ctrl+click link pick),
  `BaseUi::touch` and the Field tab's pin size/reach (30 + 6 vs 22 + 2) and big pin drawing. `PdfView::wheel_frame`
  is the sheet's wheel listener for MarkupCraft: `PadDetector::is_swipe` → pan with the fingers; else zoom about the
  pointer; platform `Event::Zoom` pinches zoom too. The Select branch of the `dblclick` handler is wired into
  `gesture_down` (the mouse form of the long press; Content already had `base_down`'s double-click). Tests:
  `markup_touch` 9 unit tests and `pdfview` 7 (press-tool mark on lift + touchMode on a mouse press, two-finger
  pinch about the midpoint with no mark, long-press outline end and text edit, wheel/swipe/pinch zooms about the
  pointer, double-click Select edit + locked refusal, and two headless `show()` frames with egui-winit-like Touch
  and emulated pointer events: deferred count press on lift, pinch leaving no mark). Spec gaps: the egui shell has no
  desktop touch-input mode setting (`touchMode` is automatic from the pointer type, as the JS); the JS right-click /
  finger context menu is not in the egui app (right-click pans), so a long press on a non-text markup selects it
  instead of opening it; the JS form-field branch of the double-click is the Forms panel here (no 'fill' tool);
  `wheelFactor` / `panButton` / the input profile are the defaults (the egui shell has no MarkupCraft input
  profile), and the scroll-mode sheet column (`view.strip`) is not built, so a wheel always zooms (or a swipe pans)
  rather than scrolling a column; egui's wheel event has no `wheelDeltaY`, so the detector's legacy 120-step rule
  is only the integer-|dy| ≥ 50 one; egui-winit emulates the pointer only for the first finger, so a second
  finger's press never reaches the pointer path anyway (the touch state machine still consumes it, as the JS does);
  the swipe pan uses egui's logical points rather than CSS pixels; markup hover/cursor and grip handles painting
  stay as the port had them (`paint-ui`'s grips were simplified), so only picking and grips honour `touch`.
- **MarkupCraft Layers UI (MRK-013; 0.16.0 `layers-ui.js`, over `cc_markup::model` and `cc_io_markup::write`).**
  `cc_markup::model` gains the layer colour model (0.15 VX.9): `clean_layer_color`/`clean_layer_color_str`
  (`#rrggbb`, trimmed and lowercased; anything else `''`), `LAYER_PALETTE` (the eight hues), `LayerState.color`
  (own colour or `''`), `Store::layer_color` (own colour, else the palette's by the layer's place in `layer_names`,
  `''` for no layer), `set_layer(name, hidden, locked, color)` (a `None` field stays as it was; `color = Some(c)`
  sets or clears the own colour) and `load` reading a layer's colour. `pdf-write.js`'s colour persistence is in
  `cc_io_markup::write`: `LayerIn.color`, and the `/MarkupCraftLayers` entries carry `color` only when it is a valid
  `#rrggbb` (lowercased, as the JS regex); the OCG list itself is unchanged. `studio/ui-egui/src/markuplayers.rs`
  is the panel and its wiring:
  - **The Layers row** (`PdfView::layers_panel`, in the Sheets panel after Spaces): `shell::fold_row_note` puts the
    current layer's `layer.current` sentence in the summary; `render_layers` draws the "No layer" row and each
    layer in name order — eye / lock icon buttons (`layer.show`/`hide`, `layer.lock`/`unlock` tooltips), the colour
    swatch (`color_edit_button_srgb`; `cleanLayerColor`, an invalid value changes nothing), the name button making
    it current (`layer.current.title`), the markup count (`store.all()`), the pencil rename button — and the New
    layer button (`LayerDlg` on `MarkupTools::layer_dlg`).
  - **The actions** (`PdfView::layer_toggle_hidden`/`layer_hide`, `layer_toggle_locked`/`layer_lock`: the state
    change and, when hiding or locking, the selection filtered by `store.open`, keeping an id the store does not
    know as `open({})` is true; `layer_current` sets the current layer and unhides it; `layer_new`;
    `layer_set_color`; `layer_rename` moves the layer's state to the new name, drops the old entry, moves its
    markups in one undo step `undo.layer.rename` with `touch: false`, follows the current layer and sets
    `layer.renamed`).
  - **The dialog and the select**: `layer_dlg_submit` is `askLayerName`'s check (`layer.name.need` for an empty
    name) and apply for rename / New layer / `layerSelect`'s New layer… (`LayerThen`); `layers_dialog` draws it
    (called from `lib.rs` beside `find_dialogs`); `layer_select` is the `layerSelect` select (No layer, each layer,
    New layer…) now used by `markupprops` for one markup in place of its inline New layer field.
  - **Commands**: `markup.layers` = `new:NAME | rename:FROM|TO | current:NAME (empty = No layer) | hide:NAME |
    show:NAME | lock:NAME | unlock:NAME | color:NAME|#rrggbb`.
  - **i18n**: `layer.color` is new in 0.15.0's catalog, so `assets/lang/markupcraft/0.15.0/{en,es-MX}.json` hold the
    37 keys 0.15.0 adds to the 0.5 and 0.14.0 catalogs, layered in `cc_markup::i18n::LATER_0150` and
    `lang::MARKUPCRAFT_0150`.
  - Tests: `markuplayers` 6 unit tests (the layer list/count, new markups on the current layer and No layer;
    hide/lock selection filtering; the colour clean and palette fallback; rename state/markups/undo/dates/current
    layer; the name dialog's check and both applies; the panel, select and dialog drawing under egui inside
    `sheets_and_spaces`), `frozen_pdf`'s layer test round-tripping a colour and dropping an invalid one, and the
    model layer test for the colour helpers, palette, `set_layer` patches and `load`.
  - Spec gaps: the Properties panel's layer select is only for one markup (the JS `multiProps` layer row, FX.1338,
    is not ported); layer-coloured selection handles (`handles-layer.js` / `handlecolor.js`) are still not ported
    ("Left for later" in docs/forward-port-0.15.0.md); a scope-less off-page markup counts as shared in
    `Store::open` (the MRK-011 gap), so the hide/lock selection filter follows `Store::open`; the 43 keys 0.16.0's
    MarkupCraft catalog adds to 0.15.0's are not laid over yet; egui's `color_edit_button_srgb` stands in for the
    JS `<input type="color">` and the egui dialog's OK button submits (no Enter binding).
- **MarkupCraft New blank pages UI (MRK-014; 0.16.0 `blank-ui.js` `askBlank` / `newBlank`, over `cc_markup::pages`
  and `cc_io_markup::pages`).** `studio/ui-egui/src/markupblank.rs` is the dialog and its two actions:
  - **The dialog** (`BlankDlg`, drawn by `markupblank::dialog` from `lib.rs` beside `bimedit::new_dialog`): title
    `new.title`, text `new.text`, the paper size ComboBox with an Inches (`new.paper.inch`) and a Metric
    (`new.paper.metric`) group over `cc_markup::pages::papers()` (Letter, Tabloid or ANSI B, ARCH D, ARCH E; A4,
    A3, A1), the `Orientation` radios (`ORIENTS`), the `Grid` radios (`GRIDS`: None, Dots, Squares), the pages field
    labelled `new.pages` with `{max}` = `MAX_PAGES` (20), the `new.grid.hint` line, the error line, Cancel and
    Create (`new.ok`, primary). `BlankDlg::spec()` is `check()`: `Number(pages.value)` (JS coercion,
    `cc_markup::js::str_to_number`) must be an integer 1–20, else `new.err.pages`; the spec is `clean_blank` of the
    fields.
  - **The prefs** (`blank`, the JS `localStorage 'markupcraft.blank'`): `load_prefs` cleans what the prefs hold on
    read (`clean_blank`), `store_prefs` writes `{paper, orient, grid, pages}`, and `keep_prefs` carries them through
    the shell's rewrite of `mc_prefs` from the tools' prefs (`lib.rs` beside `areaCopy`/`notesShown`, and the two
    `markupcraft.json` writes in `pdfcmd.rs`).
  - **The make** (`UiApp::blank_make`; `newBlank(given)` is `UiApp::blank_new`): `commitEdit(); cancelOps()`
    (`PdfView::settle`), the choices kept, `untitled_name` over the open files' names with `UiApp::untitled_seq`
    (`ST.untitledSeq`; `Untitled-1.pdf` next, then past the names the open files carry), `blank_pdf` with the title
    (the name without `.pdf`) at the wall clock, the PDF opened like any other file (`open_file`), and `new.done` in
    the status line (`tools.message`, the orientation word lowercased as the JS does).
  - **The entry points**: `markup.new` (empty name: ask; JSON `{paper, orient, grid, pages}`: made at once, as
    `newBlank(given)`); the sheet toolbar's New (`tool.new` / `tool.new.title`, `PdfView::want_new` consumed in
    `lib.rs`); Ctrl+N in MarkupCraft (`keys-ui.js` `act('new')`); the start screen's MarkupCraft "Start with a blank
    page" (`hint.button.new`).
  - **i18n**: every `new.*` key is in the frozen 0.5 MarkupCraft catalog already (`en.json`, `es-MX.json`), so no
    catalog overlay was needed.
  - Tests: `markupblank` 3 unit tests (the prefs cleaned/kept and the `check()` errors; `markup.new` making
    Untitled-1/2/3.pdf, opening and adding them, `new.done`, the dialog's kept choices, bad JSON; the dialog drawing
    with its hint and error).
  - Spec gaps: no busy line (`busy('new.making')` has no egui counterpart — the make is immediate); a failed make
    shows the error in the status bar and keeps the dialog open rather than an `ask(new.failed, …)` dialog; no
    `cc-doc-new` document-details start (DI.1, not ported); the dialog's Create button submits (no Enter binding);
    the created file goes into the recent files through `open_file` as any opened PDF (the JS opens through
    `openFiles`).

- **MarkupCraft Save a clean copy UI (MRK-015; 0.16.0 `save-ui.js` 188–207 `saveClean`, 0.9 NOTES.1; over
  `cc_markup::notes::clean_copy`).** The last item of the 0.16.0 queue. `studio/ui-egui/src/markupslip.rs`
  `PdfView::save_clean` is `saveClean`:
  - **The clean set** (`clean_markups`): the open file's markups through `cc_markup::notes::clean_copy` (no notes,
    no private notes) and then through `PdfView::is_shared_markup`, which drops every markup wholly on the
    pasteboard (`offPage` counts as a note whatever it is; the view knows the pages, `Store::on_sheet` does not).
    The markups are written over a clone of the store with only those markups left in, through the same
    `PdfFile::bake_with` as Save (scale, typed sheet names, layers, columns, field records, bookmarks, shell and the
    page-content working copy travel as Save writes them; `Flatten::None`, as the JS `saveClean` passes only
    `burn: true` — the port has no "flatten into the page when saved" flag, so nothing is flattened). Nothing in
    the open file changes; the outbox carries the PDF and `pnotes.clean.done` is the status line (`tools.message`).
  - **The name**: `<name> (clean).pdf`, from `pnotes.clean.file` with the stem stripped of `.pdf` and
    " (marked up)" (case ignored) as saveFlat's copies are (`stem`), exactly the JS.
  - **The entry points**: the Notes tab's `pnotes` block gets the `pnotes.clean` button (`notes-ui.js`
    `btn('clean', …)` after the "Sending this file" words, calling `save_clean`); the File group's Pages menu
    gains "Save a clean copy…" (`input.cmd.file.save-clean`) beside Save a flattened copy…; the command is
    `markup.clean` (no name; any other name is refused). `input.cmd.file.save-clean`, `input.lbl.ribbon.clean`,
    `pnotes.clean`, `pnotes.clean.file` and `pnotes.clean.done` are already in the 0.14.0 MarkupCraft catalog
    overlay (en and es-MX), so no new overlay was needed; the ribbon button `input.lbl.ribbon.clean` itself has no
    ribbon in this port (there is no MarkupCraft input profile yet).
  - **Tests**: `markupslip` 3 unit tests (the stem; `save_clean` over a regular markup, a plain note, a private
    note and a pasteboard markup: the outbox name and `pnotes.clean.done`, the copy read back holds only the
    regular on-page markup, the open file untouched; `markup.clean` running it and refusing other names).
  - **Spec gaps**: no `busy('save.loading' / 'save.saving')` line (the write is immediate, as saveFlat and the
    other ported save paths); a failed write returns the writer's error to the status bar instead of the JS
    `ask(save.failed, …)` dialog; the `input-markupcraft.js` key/menu profile (the ribbon's Clean copy button and
    the File menu's key binding) is not ported.

- **TakeoffCraft's assistant tools (TAK-001, 0.16 `agents.js`)**: the window's 24 tools are registered from
  `data/live-tools-0.16.json` (names, titles, descriptions, schemas and per-tool flags as the 0.16 module declares
  them; previously 6 of 0.5). `cc_mcp::takeoff` ports the 0.16 answers and helpers with tests whose expected values come from the module
  under Node: `takeoffEstimate` carries `itemId`/`markCount`/`marks`, `missingRate(s)`, the office-standard `layout`
  when one is set, the sign-off and the hand-over state; `takeoffQuantities` by sheet carries its `layout`;
  `addItemsTo`/`addMarksTo` (one undo step each, fraction units, holes and the outline check); `drawingScales`,
  `cadSheetRows`, `cadCatalog`, `runCount`/`cadCount`/`cadCountAdd`/`cadMeasure` over the CAD engines;
  `prices_list`/`prices_apply`, `supply_check`, `carbon_check`; `takeoff_export` with `format: "sheets"`; and
  `marks_select` in the window. Opening a DWG / DXF now applies the drawing's scales (one undo step, clean stays
  clean). Open: **`usd_export`** answers with an error: `usd-takeoffcraft.js` and the 3D view's USD export are not
  ported (DetailCraft has USD file writers but no scene builder here); **price memory**'s saved-jobs writer, the
  Prices panel and the persistence landed in TAK-007 (below), so `prices_list`/`prices_apply` see the saved jobs.
  (The Count everything tools and panel landed in TAK-005, and the Learned panel in TAK-006, below.)
- **TakeoffCraft review follow-up (TAK-004)**: the window's sheet list names a sheet by its own number as 0.16
  pdfset.js `sheetTitle` does (`cc_io_takeoff::pdf::sheet_title` over a PDF page's /PageLabels number, or a drawing's
  layout label that `cadset.js` sets as `page.number` and `open_cad_file` keeps in the store's sheet names; the file
  extension `.dwg`/`.dxf` is stripped as JS does), so `marks_add` and the `cad_*` tools find a drawing's sheet by name
  ("Model", "K-101") or part of it and answer with that name. `data/live-tools-0.16.json` now carries agents.js's
  flags — `untrusted` (9), `rollbackPreview` (5), `preview` (1) — into `cc_mcp::rpc::ToolDef` and
  `definition()`'s `_meta["com.getcadcraft/tool"]`. `cc_takeoff::cadcount` ports FX.1124's legend box: the
  `LEGEND`/`KEY`/`SYMBOL KEY` word at the top level, the smallest closed rectangle polyline round it (`rectOf`),
  inserts inside marked `legend: true`, excluded from `countBlocks` and `catalog` unless the query says `legend:
  "include"`, and the real `legendSkipped` reported by `cad_count`/`cad_count_add`. The `set_scales` refusal on a
  DWG/DXF open is shown in the takeoff's message line instead of being discarded, and a test pins clean-stays-clean /
  dirty-becomes-one-undo-step. `addItemsTo`'s normalised list is pinned against agents.js's own output. Open: the
  dispatcher has no preview / rollback dry-run yet, so the `rollbackPreview`/`preview` flags are carried and advertised
  but 0.16 host.js's `preview` argument is not added to their schemas and calling one is not a dry run; `untrusted`
  adds no untrusted-content note to answers (0.16 host.js `UNTRUSTED_NOTE`); the oracle pins added for the reviewed
  handlers cover `prices_list`/`prices_apply`, `supply_check` (JS key order), `carbon_check` (`needs || null`),
  `cad_catalog`/`marks_add` on a drawing sheet by name, `marks_select` and `takeoff_export {format:"sheets"}`; the
  reviewed `cad_count`/`cad_count_add`/`cad_measure` answers and the two office-standard `layout` branches of
  `takeoff_estimate`/`takeoff_quantities` still have no pinned oracle answer (only the legend count through
  `cadcount`'s own pinned tests).
- **Count everything (TAK-005, 0.8 EG.67 `countall-ui.js`)**: the panel and the page side are ported.
  `cc_io_takeoff::countall_page` is `countall-ui.js`'s PDF glue: `text_pieces` (a page's positioned text from
  `cc_io_markup::text::text_content` — pdf.js's `getTextContent` items — placed in the viewport at a working scale,
  upright only), `read_box` (the box in PDF user space → the page rendered at the working scale, the box cropped,
  its words grouped with `legend::group_labels`, the symbols beside them read with `legend::read_legend`, and a
  second pass at `legend::run_scale`'s 18 px scale when the first is far from it) and `run_job` (`countall::run_count_all`
  over the open sheets with `pdfread::render_ink`, the inverse viewport as `unit`, and `legend::search_sheet`'s
  worker defaults gate [0.4, 2.5], soften 1; the legend's own box is blanked on its sheet). `cc_ui_egui::countall_ui`
  is the JS session (`CountAllUi`): review → run → results, the match level (`decide`/`without`/`tally`), a click on a
  find turns it off (by the hit's identity, as the JS `off` Set holds the hit objects), the summary (`sheet_links`,
  look-alikes, skipped sheets), `plan_items` and `accept` over the new `Takeoff::add_counted_many` (model.js
  `addCountedMany`: several count items and their marks in ONE undo step, the current bid area on each mark).
  0.16 quirk kept as the JS behaves: `countall.js` `planItems` reads existing marks as `pts: [[x, y]]`
  (`m.pts[0][0]`), while the takeoff's marks (JS `model.state.marks` and this port's `tk.marks()`) keep `{x, y}`, so
  the "hand mark near a find is not doubled" check is inert when the panel calls it (in the JS too); the array-point
  path is the engine's oracle-tested one and is exercised by the session tests. The
  window: a "Count everything" tool in the TakeoffCraft panel (drag a legend box on the sheet, the symbols with
  thumbnails and editable names, any-angle option, Start with a progress bar and Cancel; then the summary, the level
  slider, look-alike note, counts per symbol with links to their sheets, Add / Discard), the finds drawn on the
  sheet (filled in the matching item's colour, dashed and grey when turned off; a click toggles, Esc closes), the
  search on one background thread on the desktop (`countall_ui::spawn_run`), the script command `takeoff.countall`,
  and the five assistant tools (`legend_open`, `legend_count_start`, `legend_count_status`, `legend_count_result`,
  `legend_count_add`) in `studio/cadcraft/src/control.rs`'s `legend_run` with agents.js's answers and refusals
  ("No legend has been read yet.", "The count is still running.", "The count is not finished.", the one-click
  `legend_count_add` "Assistant: count everything (legend)" undo step). Tests: `io-takeoff/tests/countall_page.rs`
  on a self-generated two-page PDF (text pieces, the legend read with both names and the working scale, a box with
  no legend and a too-small box refused, the run finding the two squares and the triangle on the plan sheet and
  nothing in the legend box, `decide` at 0.75), `takeoff/tests/countall.rs` (`add_counted_many` one undo step, the
  reused item, the area, refusals, an empty create), `ui-egui/src/countall_ui.rs` (the session: level, clicks,
  summary, choose, accept, the near hand mark check over array points and the inert one over the takeoff's object
  points), and `control.rs`
  (`count_everything_tools_read_the_legend_and_add_one_undo_step` through the channel: open, status, run in the
  background, result with the level moved both ways, add as one undo step, the existing item reused). Open (0.16
  differences): the JS worker pool becomes one background thread (the pure engine is sequential; the results and the
  progress are the same); `ctx.learn(...)` after Add and the Learned dialog/offer bar it feeds landed in TAK-006
  (below); the panel is not exercised through egui's widget tests (only the session, the page glue and the channel
  path have tests) and has not been screenshot-compared; the legend open is synchronous on the window thread (one
  page render) while the count runs on its thread; `legend_count_add`'s `preview` dry run (host.js `preview`) is
  still not in the dispatcher (TAK-004's Open).
- **What TakeoffCraft learned (TAK-006, 0.8 SU.811 `learn-ui.js`)**: the page side of Learned is in the window
  (`cc_ui_egui::takeofflearn`, `LearnUi` on `TakeoffMode` over `cc_takeoff::learn` / `learn_apply`): the toolbar's
  Learned button (`sx.su811.tool`, the count in its tip), the "What it learned" dialog (symbols with their template
  thumbnails, accepted count, match level and last day, Find on this sheet / Find on every sheet; condition sets
  with Add and "Save this takeoff's conditions as a set…"; the assembly search and the most-used ranking; repeats
  with "Repeat on every page" and "Repeat the selected mark(s) on every page…"; the "Learn from this takeoff"
  switch and Clear all), its ask dialogs (set name, repeat name with the page count and the skipped pages, Same as
  last job's two checkboxes, Clear all's confirmation), the offer bar once per sheet per session ("Learned before:"
  with at most three symbols not counted on that sheet and two fitting repeats, and Not now), and the page-side
  search `cc_io_takeoff::learn_page::find_run` (`learn::search_scales` per sheet, `matcher::find_symbol` at the
  default right-angle rotations and `AC_FLOOR`, boxes in PDF user space, already-counted spots rejected, a page
  over 40 M pixels at the symbol's size skipped). A learned symbol's search is the Auto count review: `AutoCount`
  keeps its template and working scale, each match its sheet, and `learned: { id, create }`; Add is `acceptLearned`
  (marks and the symbol's item when the takeoff has none, in ONE undo step through `Takeoff::add_counted`, then
  `learn::symbol_used`, the item active), the review draws each match on its own sheet and a click rejects it on its
  sheet (`AutoCount::toggle(sheet, p)`, multi-sheet `summary` with `ac.found.sheets`), and `find` runs on one
  background thread on the desktop. Auto count's own Add remembers the symbol (`learn::learn_symbol` with the
  template, working scale and the sheet's scale), and Count everything's Add calls the `ctx.learn(...)` TAK-005
  left out (`CountAllUi::accept` returns a `runs` list, one run per accepted group with the legend symbol's
  template, working scale, item, match level and marks added). The learn section now travels in the project file:
  `model::project_json` writes it through `learn::write_learn`, `model::read_project` reads it through
  `learn::read_learn` with its warnings (model.js `toJSON`/`readProject`). Same as last job reads another project
  (`read_project`), plans its conditions against this takeoff, and brings the ticked items, what it learned
  (`merge_learn`) and its conditions as a set in ONE undo step; the file picker is the window's `learn-project`
  pick. Tests: `ui-egui/src/takeofflearn.rs` (the session: accepting a learned search makes the item once and reuses
  an existing one, counts the symbol used; confirmed new/merged/off; Count everything's runs; set save and add one
  step; assembly suggestion and add; Same as last job plan/apply/undo and the not-JSON refusal; repeat selected
  plan/apply, keep with no page, repeated learned pattern use counts; offer candidates' order and exclusion;
  forget/clear/off; `find_ac` over a page-side result), `io-takeoff/tests/learn_page.rs` (a generated two-sheet
  PDF: the learned square found on both sheets at the drawn centres, a counted spot as dup, a page too large
  skipped), `takeoff/tests/learn_project.rs` (the learn section in `project_json`/`read_project`, the off switch,
  newer/damaged warnings), and the existing `learn`/`learn2`/`learn_apply` suites still pass. Open (0.16
  differences): the JS asynchronous learned-symbol search becomes one background thread on the desktop (the run's
  per-sheet progress line is not shown, the status says "Looking for … sheet 1 of N" and the review follows); the
  Learned dialog and the offer bar have no egui widget tests and have not been screenshot-compared; there is no
  assistant tool for Learned (agents.js registers none) and the script command `takeoff.learn` is the earlier
  list/set/asm/forget/repeat/clear set; the project file's `learn` section is written whenever the takeoff has one
  (the window's TakeoffCraft project save is not wired in the UI yet, so it is exercised through
  `project_json`/`read_project` and the Same as last job read).
- **Price memory (TAK-007, 0.8 EG.68 `prices-ui.js`)**: the page side is in the window (`cc_ui_egui::pricesui`,
  `PricesUi` on `TakeoffMode` over `cc_takeoff::prices`): the toolbar's **Prices** button (`eg68.tool`, the remembered
  count in its tip, the `currency-dollar` icon), the "Price memory" dialog — "This takeoff" (the non-fixed items with
  an exact or similar remembered price: the current rates or "No price yet.", the last job, the typical, the job
  count and span, a similar-name line, a unit-differs line, Use last / Use typical disabled when the item is already
  at those rates or the unit differs, and "Price N unpriced items from memory"), "Everything remembered" (by name as
  `localeCompare` orders them, with Forget and Clear all's confirmation), "Learn from a past takeoff…" (another
  project read with `read_project`, its priced, used items remembered; the JS fallback job key is `'j'` + FNV-1a 32
  of `keyOf(name + file)` as 8 hex + `'00000000'`, pinned against `prices.js` under Node) and the "Remember my prices
  when I save a takeoff" switch. `saved()` is wired to the project save in `ui-egui/src/lib.rs`: after the project
  export wrote a file, `TakeoffMode::prices_saved()` records the takeoff's priced, used items as the job's
  observations (`record_job`, `learn::job_key`); a cancelled or failed save records nothing. The memory is persisted
  in the window's `SharedStore` (desktop: the `storage/` folder in the config dir, shared by this user's windows; web:
  the browser's localStorage) under the page's `localStorage` key `takeoffcraft.prices`: loaded when a plan set opens
  (`prices_attach`), reloaded on open and on every `change()`, written on every change; without a store the window
  keeps it in memory. `prices_list`/`prices_apply` (`cc_mcp::takeoff`, which is agents.js `drive`) read the same
  `TakeoffMode::prices`, so the assistant sees the saved jobs; the project picker (`pick_open`) accepts
  `.takeoffcraft`. Catalogue keys: all 32 `eg68.*` keys were already in `assets/lang/takeoffcraft/0.14.0/` (the
  accumulated catalog matches the 0.16.0 en and es-MX text), so no text was added. Tests: `ui-egui/src/pricesui.rs` (6
  session tests: saved jobs record/persist/replace/the off switch/tip; unused or unpriced items not remembered; the
  dialog's here/mem rows' figures and wording for exact, similar, unit-differs and one-job records; Use last/typical
  and Price all one undo step each; learn from a past takeoff incl. the Node-pinned fallback key, nothing priced and
  bad files; forget, clear, the off switch, reload on change and a damaged store), and `cadcraft/control.rs`
  (`price_memory_saved_with_the_project_is_seen_by_the_prices_tools`: the window records the saved job, `prices_list`
  shows it and `prices_apply` prices an unpriced item from it, also in a fresh window that loads the memory from the
  shared store). Open: the dialog and toolbar button have no egui widget tests and have not been screenshot-compared;
  a change another window makes is seen at the next open or change, not live. With TAK-007 the three TakeoffCraft UI
  modules the 0.16 worklist listed with no egui counterpart (`countall-ui` TAK-005, `learn-ui` TAK-006, `prices-ui`
  TAK-007) are all in the window: **TakeoffCraft's UI queue from that worklist is complete** (the one "not confirmed"
  item left is the Library / trade-packs dialogs inside `dialogs-ui`, whose engines are ported).
- **TakeoffCraft's model wall face (TAK-002, 0.10 BK.11/BK.42)**: `cc_takeoff::model` carries the openings and
  junctions on marks (`MARK_EXTRAS`/`markExtras`/`readExtras` validate `opens` and `junc`, 500 openings); `measureMark`
  reports `openSqft`/`openN`/`openKeptSqft`/`juncSqft`/`headSqft`; the item and per-sheet totals carry
  `openSqft`/`juncSqft`/`headSqft`, feed `wallArea` (gross, deductions, net, junctions, head: the wall above a deducted
  segment's opening head) and the estimate row's `wallArea` and `itemVars`'s wall area `A` is the net. The measurement
  method is wired: `readMethod`/`methodOf`/`wallRule`/`methodNote` (`state.method` is read from the project file and
  written by `toJSON`; quantities pass the wall rule to `measureMark`) and `olderCopy`/`varHelp` are ported. Tests in
  `tests/model.rs` pin the answers against `app/model.js` at `takeoffcraft-v0.16.0` under Node. Open: the Properties
  panel's wall figure is still length × height (`wallArea`/`wallRule` are not called there).
- **TakeoffCraft's exports (TAK-003, 0.16 `export.js`)**: `cc_io_takeoff::export` now writes the **Bid leveling**
  worksheet (LC.13, last, from `level::leveling` at our own prices), the sign-off note and lines (`signoffNote`/
  `signoffLines`: the count of lines with no rate, then the sign-off; 0.11 BK.144 always says "Not signed off by a
  person" when unsigned; after an empty line in the CSV and under the markups in the Estimate worksheet), add-on
  export columns (`ExportColumn`/`colCells`: header and one cell per row in the CSV, Estimate worksheet and XLSX, with
  `undefined`/`""`/throwing values as empty cells), and `rowNote`'s 0.16 notes (no rate; wall area above the opening
  head, junctions taken off, and the net with gross and deductions; subcontract package; awarded bidder and own
  price; a count from a file with its origin and note; a typed quantity with its origin). The Estimate worksheet
  writes a chosen bid as a subcontract row (quantity 1, its total in column K) and an awarded row (our rates shown,
  the extensions zero); the CSV uses the subcontract type label. The "Page sizes" worksheet moved to its 0.16 place
  among the optional sheets (before By bid area). Tests in `tests/export016.rs` pin the CSV, Estimate worksheet rows,
  Bid leveling worksheet and sign-off lines against `app/export.js` at `takeoffcraft-v0.16.0` under Node. Open:
  `model::base_estimate` does not apply `state.awards` yet (the awarded and subcontract rows appear only when an
  estimate comes through `level::apply_awards`), so `subTotal` and the bid summary's subcontract line are still
  missing from `cc_takeoff::bid` and the export's markups; the export also still iterates `est.rows` instead of
  applying the office-standard estimate layout (`estimate_layout` exists but is not wired into the CSV/XLSX), and
  the script runner cannot pass add-on column callbacks to `estimateCsv`/`estimateSheets`.

- **ModelCraft print-split (MOC-001, slice 1/3, and MOC-002, slice 2/3; the ModelCraft 0.16.0 re-plan).**
  `cc_io_m3d::print_split` ports `print-split.js`'s option set and connector specifications (`SPLIT_DEFAULTS` →
  `SplitOpts`, `CONNECTORS`, `teethSizes`/`teeth_sizes`, `jigsawSizes`/`jigsaw_sizes`, `connSpec`/`conn_spec`), the
  cut-section grid (`planeBasis`/`plane_basis`, `sectionSegments`/`section_segments`, `sampleSection`/`sample_section`,
  `bbox`), bed orientation (`orientPerm`/`orient_perm`, `parityOf`/`parity_of`, `orientForBed`/`orient_for_bed`), and in
  slice 2/3 `splitForPrint`/`split_for_print` for the simple connectors: the manifold cuts (`splitByPlane`/`decompose`),
  cells, pieces in their numbered order, the sampled joint regions, connector spots (`spreadPicks`/`spread_picks`,
  `dovetailRun`/`dovetail_run`), the connector solids (`connSolids`/`conn_solids`), the engraved numbers
  (`textSolid`/`text_solid`, `textBox`/`text_box`), the piece build, plane snap (SNAP) and print check, and pins. It
  also ports `print-geom.js` (`triMesh`/`tri_mesh`, `rayNearest`/`ray_nearest`, `nearestDist`/`nearest_dist`,
  `triPointDist2`/`tri_point_dist2`) in `cc_io_m3d::print_geom` over `cc_m3d::bvh::BoxTree`. Expected values in the JS
  oracle test are from the module run under Node (v26) with the manifold-3d 3.5.4 wasm. `cc-manifold` gained
  `Manifold::cylinder`, `Manifold::split_by_plane` and `Manifold::decompose`. Open: `cc-manifold` has no
  `Manifold::Simplify`, so `splitForPrint`'s final `simplify(SIMPLIFY)` cleanup of each piece after its connector
  booleans is skipped (pieces keep the number-stroke slivers the reference removes; volumes and bounds match the
  reference within the test tolerance). Slice 3/3 (MOC-003) adds the jigsaw and teeth connectors (`teethProfile`/
  `teeth_profile`, `teethMake`/`teeth_make` with the flat number labels, `sharedSlide`/`shared_slide`,
  `slideAxis`/`slide_axis`, `tabOutline`/`tab_outline`, `inTab`/`in_tab`, `jigsawTry`/`jigsaw_try`,
  `jigsawPicks`/`jigsaw_picks`, `jigsawSolids`/`jigsaw_solids`, and `split_for_print` for both kinds with the
  `jigsaw-directions`/`teeth-directions` notes), the assembly sheet (`assemblySheet`/`assembly_sheet`,
  `sheetRows`/`sheet_rows`), the split files (`splitFiles`/`split_files`: STL or 3MF, the safe name, per-piece bed
  orientation, `assembly.svg` and `assembly.txt`) and `splitZip`/`split_zip`. `cc-manifold` gains `CrossSection::offset`
  (Clipper2's closed-path `ClipperOffset` with Square, Bevel, Round and Miter joins; open paths are not ported) and
  `JoinType`. The 0.16.0 `sx.split.sheet` jigsaw/teeth strings are in the `cc_io_m3d::i18n` English table and in
  `assets/lang/modelcraft/en.json` and `es-MX.json`. The port's boolean triangulation of a jigsaw piece can carry a
  few extra sliver triangles (volumes and bounds agree). Open: `cc-manifold` still has no `Manifold::Simplify`, and
  there is no ModelCraft UI for the split dialog.
- **ModelCraft model (MOC-004; the ModelCraft 0.16.0 re-plan).** `cc_m3d::model_extra` ports the model.js additions
  the 0.5 kernel lacked: the divide cluster (`dividePlan`/`divide_plan`, `divideEdges`/`divide_edges`,
  `resegmentCurve`/`resegment_curve`, `curveRun`/`curve_run`, `DIVIDE_MAX`; a straight edge gets n − 1 corners, an arc
  or circle that only its own faces touch is re-drawn with n segments on the true arc, any other curve gets corners at
  equal lengths along it), multi-face Follow me (`followMeMany`/`follow_me_many`: shared corners stay one point on each
  ring, only the outline makes side walls, per-face paint kept, faces along the path or off the first face's plane on a
  closed path skipped and named with `m3d.model.the_face_lies_along_the_path` / `fm.not_same_plane`), `invertHidden`
  (0.15 MW.720), and the whole-object colour scope (`wholeScope`/`whole_scope`, `clearOwnColors`/`clear_own_colors`).
  Placement and definition fields added: `Scene.photo` (`cleanPhoto`), `Inst.ifc` (`cleanIfcData`),
  `Def.mods` (`isStacked`/`groupModsOf`), and the `mapsOf`/`modsOf`/`growOf` helpers (the page's `clean`/`cleanGroup`/
  `cleanGrow` hooks are not installed in the kernel: `modsOf` is empty and `growOf` null as in the JS with no hook).
  `cc_m3d::mesh_def` ports the mesh ↔ push/pull bridge over the existing `Mesh` API: `geometryFromMesh`/
  `geometry_from_mesh` (n-gons, triangle-split non-planar faces, paints, hard and soft edges), `meshFromGeometry`/
  `mesh_from_geometry` (n-gons, paints, image-paint corner UVs, sharp edges, loose and dropped counts, optional matrix
  and mirror), and `meshGeometry`/`mesh_geometry`. JS-oracle test `model_extra` (Node v26, modelcraft-v0.16.0
  `model.js`, `mesh/primitives.js`). A mesh definition itself (`MeshDef`: `def.mesh`, the mesh JSON in the file,
  `kind: 'mesh'`) is now modelled: `Def.mesh: Option<Mesh>`, `Model::new_mesh_def`, file version 2 for files holding a
  mesh, `kind: 'mesh'` in `defOf`, `DefView::mesh_value` and the mesh JSON in `defToJSON`/`defFromJSON`; the mesh is
  written and read back by `usd_modelcraft` (MOC-007). Open: a mesh definition's modifiers, lattice, curve, soft, grow,
  fur and maps fields are not modelled, the `meshGeometry` cache is not kept (built fresh), and no ModelCraft UI calls
  the new operations.
- **ModelCraft block-build (MOC-005; the ModelCraft 0.16.0 re-plan).** `cc_m3d::block_build` ports
  `app/block-build.js` (0.13 MW.112): the Build from blocks fill (`fillGrid`/`fill_grid` on a cell grid with the Z-ray
  winding test, the fixed 1e-7 X/Y nudge and the edge/corner rule, `MAX_CELLS` 200 and the scaled cell of `too-many`),
  the merged outer faces (`blocksTris`/`blocks_tris`, with `rectsOf`/`rects_of`, `trisFromRects`/`tris_from_rects`,
  `pieceBits`/`piece_bits` and `countTouching`/`count_touching`), brick building (`layBricks`/`lay_bricks`: widths and
  lengths sorted widest first, even courses along X or Y, the shortened end-piece plans with the fewest stacked joints,
  `openTops`/`open_tops`, `countsText`/`counts_text`, `countsCsv`/`counts_csv`, `BRICK_DEFAULTS`), and the bricks as
  solids (`brickTris`/`brick_tris` with `annulus` tops and studs or flat closed tops, `studPrisms`/`stud_prisms` with
  the 0.6% sink into the slab, `courseTris`/`course_tris`). JS-oracle test `block_build` (Node v26,
  `modelcraft-v0.16.0` `block-build.js`): fill grid, options, union and errors; rectangles, pieces and edge/corner
  touching; wall, Y wall, slab and custom-sheet brick layouts; bricks and studs; courses and stud prisms. Open: the
  Build from blocks dialog/panel (`block-build-dialog.js`, `info-ui.js`) is not ported; brick widths and lengths are
  whole cell counts in the port (the JS accepts numbers and uses them as lattice indices); with a custom `lengths` that
  holds no length small enough for a run the JS makes a brick with an `undefined` length, while the port skips that run.
- **ModelCraft channel-route (MOC-006; the ModelCraft 0.16.0 re-plan).** `cc_io_m3d::channel_route` ports
  `app/channel-route.js` (0.14 MW.151), the cable channel through a solid: `routeChannel`/`route_channel` (the solid
  filled into a cell grid through `cc_m3d::block_build::fill_grid` at `CHANNEL_MAX_CELLS` 3M with the `diameter/4`
  floor and the 1.05 cell growth; the per-cell depth to the nearest triangle with the triangle-box scan and the two
  neighbour passes; A* over the cells at least `diameter/2 + wall` deep, 26 neighbours, the price `length × (1 +
  need/depth)`; the lead-ins walked along the surface normal; `relax` and `unbend` smoothing with the Catmull-Rom
  samples and the 6-pass aim `max(1.05 × bend, 2 × diameter)`; the finished line's length, lead-in-free thinnest wall
  and tightest bend; the refusals `bad`, `off-surface` (`first`/`last`), `no-entry`, `no-exit`, `no-way` with the
  largest fitting wall by six halvings and `too-tight` with the radius reached), `thinPath`/`thin_path`, and the cut
  `cutChannel`/`cut_channel` on `cc_manifold` (the body welded to 0.1 µm, a 16-segment sphere at every path point, the
  convex hull of each neighbouring pair, the union subtracted, the split test, triangles on the 1 µm grid and the
  removed volume). JS-oracle test `channel_route` (Node v26, `modelcraft-v0.16.0` `channel-route.js`, manifold-3d for
  the cut): 18 route calls (across, coarse, thick wall, corner bend, plate, same-face, diagonal, no-way, too-tight,
  off-surface both ends, no-entry, bad diameter/wall/bend/empty) with full paths and figures, `thinPath`, and the cut
  (box, corner tube, internal tube, split plate, not-solid, nothing). Open: no ModelCraft UI calls the new operations;
  the split test counts connected solids by nesting parity (`solid_pieces`), because `cc_manifold::Manifold::decompose`
  splits vertex-connected shells while manifold-3d keeps an internal cavity with its enclosing solid; the cut's
  triangulation is the kernel's own (its test compares removed volume, closure and bounds); `thin_path` of an empty
  path gives no points, where the JS builds two `undefined` points; the JS `Manifold.hull([a, b])` is the convex hull
  of the two balls' mesh points (`Manifold::hull_points`).
- **ModelCraft mold-solid (MOC-008; the ModelCraft 0.16.0 re-plan).** `cc_io_m3d::mold_solid` ports
  `app/mold-solid.js` (0.14 MW.457), the mold from a solid, through `cc_manifold`: `MOLD_DEFAULTS`/`MoldOpts` and
  `SHRINK_MATERIALS` (the eight starting points, `source: 'not-checked'`), `pullFrame`/`pull_frame` (w = dir, u × v = w),
  `undercuts` (the triangle clip at dir·p = s, the 1e-4 normal band, the caught area split over the upper and lower
  halves and every piece with its side and red flag), `sectionArea`/`section_area` (the cut area of the closed solid),
  `bestPlane`/`best_plane` (41 even samples plus the corner heights up to `vertexCap` 300, the largest cut, nearest the
  middle on ties), `makeMold`/`make_mold` (the frame centred on the solid, shrink scaling about the frame's middle,
  `s ?? bestPlane`, the pour hole in `u+`/`u-`/`v+`/`v-`/`top` with its funnel and 5.7° turn, vents `top`/`local`/`none`
  or points with 16 segments, the block minus the solid and the channels, the split at the parting plane, cone or round
  keys on the lower half with their sockets in the upper at the four corners after the cavity/channel/material/wall
  checks with the `keys-fewer`/`keys-none` notes, `no-hole-start`, the `open` layout flip of the upper half, the back
  transform to the model frame on the 1 µm grid and re-closing through manifold, and the stats block/cavity/lower and
  upper volumes/keys/keysWanted/plane/size/shrink/holes/channelsInBlock, plus `lowerFrame`/`upperFrame` and the
  `open`/`split`/`bad` refusals), `pouringFrame`/`pouring_frame` (the outer box minus the cavity with clearance, wall
  and floor, the silicone volume and the `bad`/`open`/`empty` refusals) and `keepSolid`/`keep_solid`
  (`solidFromTris` with the coplanar merge and closed/volume check, else the triangle-per-face group with the same
  check, then `softenEdges` at `sharpDeg`). JS-oracle test `mold_solid` (Node v26, `modelcraft-v0.16.0`
  `mold-solid.js` + `model.js`, manifold-3d 3.5.4 wasm; cases in `tests/data/mold_oracle.json`): constants, 8 frames,
  12 undercut cuts, 15 section areas, 12 best planes (a frustum picks the widest ring near its base), 34 makeMold calls
  (a box with every key/pour/vent/layout option, thick walls, a low split, both split refusals, every bad option, open
  and empty input, cylinder, frustum, L and T shapes, direction x), 11 pouring frames and 7 keepSolid cases (cube and
  pyramid at two sharp angles, open, empty and a mold half). Open: no ModelCraft UI calls the new operations
  (`mold-dialog.js`, `info-ui.js`, `actions-ui.js` are not ported); the JS `M` module argument is gone because the
  port uses `cc_manifold` directly (`make_mold(tris, opts)`, `pouring_frame(tris, opts)`); `keep_solid` takes
  `sharp_deg` directly; the kernel's triangulation may split a face differently, so the test compares volumes, areas,
  bounds, centroids and closure and keeps the triangle count within a factor of two of the reference's (the kept mold
  half checks closure and volume only); the JS `plain` input accepts `{p}` wrappers, the port triangle arrays only;
  `pouringFrame`'s `empty` code cannot be reached with valid options.
- **ModelCraft USD adapter (MOC-007; the ModelCraft 0.16.0 re-plan).** `cc_m3d_files::usd_modelcraft` ports
  `app/usd-modelcraft.js` (0.7 XF.9 + XF.2): `save_usd` = `saveUsd` (the model file with its definitions' ids as
  `cadcraft:model` on /World and every definition's exact JSON as `cadcraft:def`, placements as Xforms with
  `cadcraft:id` on instances and `cadcraft:geometry` on the Geometry prims; a definition placed more than once or a
  component becomes a prototype under the class `/Prototypes` with instanceable references; push/pull faces as one
  Mesh with one GeomSubset per paint and every edge as a linear BasisCurves `Edges`, an MD.1 mesh with its corner
  normals, UV sets and colours as primvars; paints as OpenPBR + UsdPreviewSurface materials (colour, library material,
  image paint with its `textures/` entry in `.usdz`), lamps as SphereLight/RectLight lights (`cadcraft:lumens`), scenes
  as perspective/orthographic cameras; usda text, usdc bytes or usdz package), `open_usd` = `openUsd` (own files from
  the `cadcraft:` data, with geometry another program changed read from the native mesh — a mesh definition gets its
  `mesh` updated, any other definition becomes a new mesh definition with a placement — placements deleted or moved
  elsewhere kept as the file says and `visibility = "invisible"` mapped to `hidden`, `report.edited/moved/removed`,
  the `usd.note.edited` note; any other USD opens as a new model with `import_scene` and units `'m'`), `import_usd` =
  `importUsd`, `import_scene` = `importScene` (groups, mesh definitions through `Model::new_mesh_def`, shared prototypes
  as components, paints as colours from the OpenPBR base colour, lamps from the light prims with the `cadcraft:lumens`
  override or the intensity × 2^exposure × 683 × area × π conversion, cameras through `cleanScene`, the only lamps the
  kernel refuses left out), `geometry_changed` = `geometryChanged`, `mesh_from_prim` = `meshFromPrim`. The shared USD
  codec these need now lives beside `cc_detail`'s: `cc_detail::usda_read` (`usda-read.js`), `cc_detail::usdc_read`
  (`usdc-read.js`), `cc_detail::usd_stage` (`stage.js`: sublayers, LIVRPS composition, instance keys, variant
  selections, target and connection remapping, missing/layered/loop notes), `cc_detail::usd_scene` (`scene.js`:
  scene tree, prototypes, PointInstancers, OpenPBR / standard surface / UsdPreviewSurface materials, texture paths,
  lights, cameras), `cc_detail::usd_build` (`build.js`: UsdBuilder, OpenPBR and preview materials, textures, lamps,
  cameras, usdz) and `cc_detail::usd_m3d` (`m3d.js`: `writeM3d`). `cc_m3d_files` (layer 4) depends on `cc-detail`
  (layer 3) for them and the `cc_detail::usd_*` foundation (sdf, geom, usda-write, usdc-write, usdz). JS-oracle test
  `usd_modelcraft` (Node v26, `modelcraft-v0.16.0` `usd-modelcraft.js`, the English catalog for `usd.doc`): saveUsd as
  usda (text compared byte for byte), usdc and usdz (bytes compared base64-exact) on a model with a box root carrying a
  colour, a library-material paint and an image paint, a loose edge, a group placed twice, a component, a mesh
  definition with normals, UVs, colours and a paint, three lamps and two cameras; openUsd on each of the three formats
  (the same file back, `foreign: false`), openUsd on a foreign USDA scene (cm, Y up: two meshes, a UsdPreviewSurface
  material, a moved group, a camera and a lamp) and importUsd into an empty model, comparing the whole model JSON and
  the reports. Open: no ModelCraft UI or assistant tool calls the adapter yet (`usd_export`, the dialog and the
  `usd` panel); the model file's 0.16 `sectionHatch` is not written by the Rust model (the test ignores it on the
  imported model); a mesh definition's modifiers/lattice/curve/soft/grow/fur/maps fields and the `meshGeometry` cache
  are still not modelled in `cc_m3d`; `cc_detail`'s three pre-existing warnings remain; the `usda_read` parser reads
  the whole text rather than per-line parts (the same tokens).
- **ModelCraft lamp-solid (MOC-009; the ModelCraft 0.16.0 re-plan).** `cc_m3d::lamp_solid` ports
  `app/lamp-solid.js` (0.15 MW.806), the lamp shade and the night light over the vase's own body and cross-section
  (`cc_m3d::vase`): `lampRows`/`lamp_rows` (rows 20 to 80); the private `skin` (the vase's wall open at the foot and
  open or closed with the wall's thickness at the top, with the 0.15 straight pieces `footStraight`/`mouthStraight`:
  the body profile, levels with pieces, ring with twist and pattern, thinnest wall, overhang); `shadeSolid`/
  `shade_solid` (the fitter ring `{at, hole, width, thick}` and `{count, width}` spokes, the narrowest inside over the
  ring, the 96-point annulus and the 8 × 4 spoke boxes, the union of wall, ring and spokes through the supplied
  `BoolOps::join`, the exact-corner snapping back to the 64-bit input corners and onto the input planes, the stats
  width/depth/height/triangles/volume/thinnest/overhang/held/rows/n/mesh plus inner/ringAt/ringZ/spokes, and the
  `hole`/`ringsize`/`spokecount`/`spokethin`/`bighole`/`bigring`/`spokes`/`spokereach`/`cut`/`size`/`profile`/`wall`/
  `twist`/`straight`/`section` refusals); `nightSolids`/`night_solids` (the closed shade and the base: the lip ring
  set in by the gap from the narrowest inside over the lip, the base disc with its lip, the pocket prism and the
  front cable notch cut through `BoolOps::cut`, the exact corners, the measured gap at the lip and the base stats,
  and the `gap`/`lip`/`pocketsmall`/`pocket`/`depth`/`notchwide`/`notch`/`notchlip`/`cut` refusals); `bulbShape`/
  `bulb_shape` (the long bulb as a neck spline and a round end, a squat bulb as an ellipse, and the `bulb` refusal)
  and `bulbGap`/`bulb_gap` (the signed distance to the bulb and the adaptive triangle subdivision with the `0.005`
  and `0.4` cut-offs). JS-oracle test `lamp_solid` (Node v26, `modelcraft-v0.16.0` `lamp-solid.js` + `vase-solid.js`
  + `print-solid.js`, manifold-3d 3.5.4 wasm; cases in `tests/data/lamp_oracle.json`): 18 `lampRows` heights, 27
  `shadeSolid` cases (default, ring at bottom, ring sizes and thickness, 3/5/8 spokes, wide spokes, every body,
  polygon/star/wave/outline sections, a different top section, twist with ribs, rings and diamond patterns, both
  straight pieces and the foot one, thin wall, rows and n, n = 100, a held profile and the `size` case) and 22 shade
  refusals, 10 `nightSolids` cases (default, low lip, tall base, cone and straight bodies, polygon section, twist,
  rows and n, thin wall, held profile) and 16 night refusals, 4 bulb shapes and 2 bulb refusals, 10 gaps on the
  shade's inside surface and 12 gaps on synthetic triangles (the adaptive subdivision, inside, outside and empty).
  Open: no ModelCraft UI calls the shade or the night light (`vase-dialog.js`'s `buildLight` is not ported); the JS
  `o.union`/`o.cut` callbacks are the `cc_m3d::gridbin::BoolOps` trait (`join`/`cut`) the caller supplies;
  `cc_m3d::vase`'s own `vase_solid` is unchanged (the 0.16 straight pieces live in the lamp skin only); the JS
  error's extra fields (`min`/`max`/`triangles`/`count`/`angle`) are not carried in the message (only `code: message`);
  the oracle test checks the parts' triangle counts exactly, the stats numerically, the closure exactly and the
  volumes, areas, bounds and union triangle counts within tolerance/factor two of the reference's.

- **ModelCraft photo-match (MOC-010; the ModelCraft 0.16.0 re-plan).** `cc_m3d::photo_match` ports
  `app/photo-match.js` (0.13 MW.23), fitting the 3D camera to a photograph from the vanishing points of parallel
  guide lines: `solvePhotoMatch`/`solve_photo_match` (picture coordinates relative to the centre with y up; two or
  three pairs in `{x, y, z}`, each pair's two lines through their vanishing point with the angle between them, the
  picture direction and `parallelTolDeg`; the lens typed as `fov` or a 35 mm-equivalent `focalMm35`, else solved
  from the two vanishing points or the orthocentre of the vanishing-point triangle for three pairs, with the
  `not-square` checks; the four sign readings of the two axes squared to each other, right-handed for the x/y, x/z
  and y/z orders, ranked and the `flip` other reading; the origin ray and distance from `distance`, default 10, or
  from the `scale` segment on its x/y/z axis solved from its two picture points; eye, target, up, roll, fov,
  focalPx, focalMm35, solvedFov, principal, persp, the quality figures angles/pixels/rms/worst/principalOffset/
  minAngle and `good`; the `size`/`origin`/`pairs`/`degenerate`/`fov`/`one-point`/`not-square`/`parallel`/`scale`
  refusals with their messages), `projectSolved`/`project_solved` (a world point's picture pixel, `None` behind the
  eye) and `fovFromFocal35`/`focal35FromFov` (35 mm-equivalent focal length and vertical lens angle; frame height
  24 mm landscape, 36 mm portrait). JS-oracle test `photo_match` (Node v26, `modelcraft-v0.16.0` `photo-match.js`;
  cases in `tests/data/photo_match_oracle.json`): 13 focal-to-fov and 12 fov-to-focal entries, 48 `solvePhotoMatch`
  cases (three pairs auto, typed `fov`, `focalMm35` and flipped; two pairs on x/y, x/z and y/z; a third pair off the
  solution; the ModelCraft page's default marks; narrow-angle pairs at the default and a loose tolerance; `distance`
  given, zero and absent; `scale` on x, y and z, a zero-length scale and the short, same-point and bad-axis
  refusals; the portrait focal; every refusal code; the scale probe's TypeError) and 224 `projectSolved` points (in
  front of and behind the eye). `cc_m3d::jsmath::JsMath` gains `jasin` (`Math.asin`). Open: the match page and
  dialog (`photo-match-mc.js`, `photo-tools.js`) are not ported; the companion `photo-material.js` is outside this
  slice; the result is the enum `PhotoMatchResult` (`Ok` or `Err { code, message }`), not the JS `{ok: …}` object,
  and the one JS TypeError path (the scale probe's axis point behind the eye) is `PhotoMatchResult::TypeError`
  rather than a throw; the input is the typed `PhotoMatchInput` (no JS string-to-number coercion); NaN or
  infinite inputs are not in the oracle.

- **ModelCraft scatter-copies (MOC-011; the ModelCraft 0.16.0 re-plan).** `cc_m3d::scatter_copies` ports
  `app/scatter-copies.js` (0.13 MW.116; 0.16 MW.1146), where copies of an object stand over some faces or a ground
  shape and how each one is turned and sized: `frameOf`/`frame_of` (two axes standing square to a normal, `u` level
  with the ground), `areaOfFaces`/`area_of_faces` (the triangles above `1e-12` kept, their unit normals and areas,
  the total, the area-weighted centre and normal, the frame; no kept triangle is `no-area`), `areaOfShape`/
  `area_of_shape` (a circle as an inscribed 128-gon or a rect as two triangles about an origin; `bad-shape`),
  `patternAt`/`pattern_at` (the smooth seeded value-noise pattern 0…1 with patches about `size`, stretched;
  `bad-patch`), `countFor`/`count_for` (explicit `count`, else `perArea × total` rounded), `scatterRandom`/
  `scatter_random` (seeded mulberry32 over the area-weighted triangles, `minDist` on a 3D cell grid with 30 tries,
  `thick: {size, strength}` keeping a tried place with chance `1 - strength × (1 - pattern there)` from its own
  stream with 500 tries, `unplaced`, `too-many` with the asked-for `count` and `max`), `scatterSunflower`/
  `scatter_sunflower` (`k × GOLDEN_ANGLE`, `spacing × √k`, dropped onto the faces, each point carrying `k`;
  `bad-spacing`), `scatterSpiral`/`scatter_spiral` (halving the straight distance `step` between neighbours, dropped
  when `rise` is 0 and lifted along the normal otherwise, `bad-spiral`, `too-many` with the computed count),
  `tufts` (each place becomes `tuft` copies, the first on the place and the others inside `radius` in its plane, its
  own stream; `bad-tuft-radius`, `too-many`), `vary` (one 4 × 4 matrix per point with Z on its normal or up when
  `upright`, turned about it, tilted, scaled, the `ramp` by distance from the centre, the `pattern` pulling each of
  size/turn/tilt from its own stream after the four numbers per point are always drawn; `bad-size`, `bad-patch`)
  and `pickWeighted`/`pick_weighted` (which thing each of `n` copies is by weights, its own stream; `bad-weights`,
  `too-many`). JS-oracle test `scatter_copies` (Node v26, `modelcraft-v0.16.0` `scatter-copies.js`; cases in
  `tests/data/scatter_copies_oracle.json`): 15 `frameOf` normals, 22 areas (13 valid: rect, circle, single and
  paired tilted faces, an offset face, mixed degenerate triangles, cancelling normals; 9 refused: tiny circle and
  rect, all-degenerate and empty faces, zero/negative radius, width and height), 170 `patternAt` values and
  refusals, 18 `countFor` entries, 27 `scatterRandom` layouts (seeded, perArea, count override, `minDist` with
  placed and unplaced, `thick` with the pattern, strength 0 ignored, bad patch size, too-many by count and perArea,
  negative and fractional counts, tilted/two-face/circle areas), 16 `scatterSunflower` (dropped and unplaced,
  count missing/negative/fractional, bad spacing, too-many before spacing), 19 `scatterSpiral` (drop and rise,
  missing `r0`/`rise`, negative rise, every bad-spiral condition, too-many with the computed count), 21 `tufts`
  (tuft 1 short-circuit before the radius check, fractional/negative/zero tufts, missing defaults, empty points,
  too-many), 27 `vary` (defaults, sizes, turn, tilt, both ramp signs, upright, patterns, zero normals, single and
  empty points, bad sizes and patches) and 17 `pickWeighted` (weights, zero/fractional/negative `n`, default
  seed, bad weights ordered before too-many). Open: the scatter dialog (`scatter-copies-dialog.js`) is not ported;
  the options are the typed `RandomOpts` / `SunflowerOpts` / `SpiralOpts` / `TuftsOpts` / `VaryOpts` /
  `CountOpts` structs (no JS string-to-number coercion); the JS throws `ScatterError` where the port returns
  `ScatterError { code, count, max }` in `Result`; a hand-built `Area` with empty or mismatched lists is `no-area`
  and a non-finite drop probe is `None` (the JS would read `tris[lo]` or a cell and throw a TypeError); NaN or
  infinite inputs are not in the oracle.

- **ModelCraft comp-attrs (MOC-012; the ModelCraft 0.16.0 re-plan).** `cc_m3d_tools::comp_attrs` ports
  `app/comp-attrs.js` (0.16, 222 logic lines): components with attributes and formulas. `cc_m3d::attrs` adds the
  stored table (`Def.attrs = {list, rules, units?}`: a `length`, `number` or `choice` attribute with its usual text,
  choices, label, `min`/`max` formulas and the x/y/z size axis; rules for a part placement's `pos`, `size`, `copies`,
  `spacing`, `hidden` and `material`) and a placement's own values (`Dyn.values`), cleaned from untrusted JSON
  (`cleanAttrs`/`clean_attrs`, `cleanValues`/`clean_values`) and written and read by the model file and undo
  snapshots (`defToJSON`/`defFromJSON`; `def_json_eq` compares both). The tools module has the evaluator
  (`evaluator`/`Evaluator`: `value`, `number`, `length`, `truth`, `paint`; a placement's own values over the usual
  ones; the model's variables through `lencalc`; a ternary `a ? b : c` and one comparison `= == != <> < > <= >=` and
  ≤ ≥ ≠; length/number/choice types; min/max limits that may name other attributes; loop, unknown, broken-variable,
  choice, number and paint refusals with the 0.16.0 messages), `attrNameProblem`/`attr_name_problem`,
  `originOf`/`origin_of`, `hasAttrs`/`has_attrs`, `lengthText`/`length_text`, `ownText`/`own_text`,
  `sizeValues`/`size_values`, `buildParam`/`build_param` (the parts placed by the rules: size, position, copies with
  spacing or the box step, a spacing with no count as many as fit, hidden, material; own geometry copied, starter
  dropped, `dyn = {src, size, values}`; the 500-copy and 2000-placement limits), `rebuildCopies`/`rebuild_copies`
  (a copy's kept values are those the table still has and, for a choice, among its words) and
  `scaleByAttrs`/`scale_by_attrs` (the Scale tool on one placement of a component with size attributes: the pull
  changes the attributes through `sizeValues` and the component is made again, the fixed point kept).
  `cc_m3d_tools::dynamic::stretch_def` takes a component with attributes through `buildParam` as 0.16's
  `stretchDef` does, and reaches the stacked-error message. The tools' catalog gains the English
  `m3d.attrs.err.*` and `m3d.model.mods_bake_first` strings. JS-oracle test `comp_attrs` (Node v26,
  `modelcraft-v0.16.0` `comp-attrs.js`; cases in `tests/data/comp_attrs_oracle.json`): 30 `cleanAttrs` tables,
  9 `cleanValues`, 28 `attrNameProblem` names, 45 `lengthText` and 270 `ownText` values, 13 evaluator cases
  (170 calls: values, own values, numbers, lengths, truths and comparisons, ternaries, paint, errors, choices,
  units mm/ft-in, attribute units, broken variables), 18 `buildParam` cases (the rule set, values, an mm table,
  min/max/positive/copies/spacing/unknown/choice/loop/empty/stacked errors), 5 `rebuildCopies` (same, changed and
  removed tables, kept values, an invalid table's error), 9 `sizeValues`, the origin lookups, 16 `scaleByAttrs`
  (uniform and axis scales, rotated instances, copies with values, refusals, max/min errors, a context with no
  instances) and 3 model save/load round trips (attrs and `dyn.values` cleaned). Passing. Open: the attribute and
  options dialogs (`comp-attrs-ui.js`) and the Scale tool's call (`tools.js`) are not wired, so no UI or tool path
  reaches the module yet; a V8 TypeError in `evaluator` (calling `value` with a name outside the table) or `fill`
  (a definition without a table) is `Error::Type`; the choices of a choice attribute are scanned at most 10,000
  entries (the JS reads the whole incoming array); `partMatrices`' repeat is capped at `dynamic::MAX_REPEAT`; NaN or
  infinite inputs are not in the oracle.

- **BimCraft families (BIM-001 + BIM-002, `family-model` complete)**: the family recipe (0.6 DC.114) is in
  `cc_bim::family_model` — `readFamily` (parameters, formulas, planes, solids box / extrude / revolve / sweep with
  arrays, booleans, nested parts, connectors, hotspots, the 2D symbol, script declarations and stored builds, sizes,
  notes, license, every `fam.err.*` refusal) and `evaluateFamily` (driven parameters, planes, solids, arcs, arrays,
  nested parts turned in quarter turns, the Boolean tree, connectors, hotspots, symbol, script builds), with
  `sizeValues` / `instanceValues` / `fullValues` / `hasInstance` / `sizeKey` / `defaultSizeName` / `cleanValue` /
  `newFamilyKey`. BIM-002 adds the IFC writing half — `typePset` / `setTypePset`, `familyIndex` / `familyFor` /
  `storeFamily`, `sizeTypeFor` / `sizeRows` / `makeType` / `writeSizeMaps`, `bodyItems` / `solidItem` / `nodeItem` /
  `profileCurve` / `planeFrame` / `angleK`, `familyShape` / `footprint` / `planBounds` / `planeTo3`, `familyDetail` /
  `detailForScale`, `projectMaterial` (the project material library read as far as a family reads it), `readInstance` /
  `writeInstance`, `dropMap` / `keepBuild` / `forgetFamilyIndex`, `evalCtx`; the whole `family-categories` module
  (27-row DC.123 list with `applyCategory` / `groupByCategory` / `filterByCategory` / `familyScheduleRows`);
  `family-symbol` (read / eval / geometry); `family-script` (comment declarations, `clampInput`, `stampOf`, the
  Lua/Python preludes, `sourceFor`, the starter scripts); and `cc_bim::family_starters` (the 0.16.0
  `opening-types.js` table, `STARTER_KEYS` / `STARTER_FURNITURE` / `STARTER_FIXTURES`, `starterRecipe` and
  `starterFamily`). JS-oracle tests (`family_model_oracle.json` and `family_write_oracle.json`) and writer tests on
  the house sample pass (21 `family*` tests). Open: the sealed-worker script run (`family-script-run.js`), the family
  UI (family-ui / family-editor), `family-edit` and `family-ops`, and the 0.14 opening kinds in the draw table
  (`opening-kinds.js`; the family starters carry the 0.16.0 types themselves).
- **BimCraft family editor (BIM-003, `family-edit` 1/2)**: `cc_bim::family_edit` — what the family editor does to a
  recipe (0.6 DC.114): `names` and `usesOf` (every field that names a parameter, through formulas, solids, planes,
  the symbol, hotspots, nested parts and connectors), the parameter editor (`addParam` / `freeParamKey` / `removeParam`
  / `renameParam` / `setParam`, the word/number kind switch, the self-formula cycle refusal), the reference-plane
  editor (`planeUses` / `freePlaneName` / `addPlane` / `setPlane` / `removePlane`), the solid editor (`addSolid` /
  `removeSolid` / `duplicateSolid` / `setSolid` / `setSolidArray`, the array-count refusal), the Boolean editor
  (`operands` / `addBoolean` / `removeBoolean` / `setBoolean`) and the connector editor (`addConnector` /
  `setFixture` / `removeConnector` / `setConnector`); `cc_cad::expr::rename_in` (`renameIn`) so a rename follows
  through every expression (and never a unit after a number). Every edit returns `EditResult` (`{ ok, fam, error, id,
  name }`) and is read back by `readFamily` (`checked`). JS-oracle tests (`family_edit_oracle.json`, 310 cases,
  generated with Node from the 0.16.0 `app/family-edit.js`).
- **BimCraft family editor, 2/2 (BIM-004, `family-edit` complete)**: the rest of `cc_bim::family_edit` — hotspots
  (`addHotspot` / `removeHotspot` / `setHotspot` / `dragHotspot`), nested parts (`addPart` / `removePart` / `setPart`),
  the 2D symbol editor (`addSymbolPart` / `addHexagon` / `removeSymbolPart` / `duplicateSymbolPart` / `setSymbolPart` /
  `setSymbolArray` / `setSymbolMode` / `moveSymbolPoint`), sketch points (`pointsOf` / `snap` / `cycleArc` /
  `movePoint` / `insertPoint` / `removePoint` / `setBulge`) and the handles / drag solver (`boundsOf` /
  `sizeHandles` / `solidHandles` / `inputsOf` / `solve1` / `hotspotHandles` / `dragHandle` / `fieldValue`).
  JS-oracle tests (`family_edit_oracle.json`, 669 cases over 25 families, generated with Node from the 0.16.0
  `app/family-edit.js`; 4 family-edit tests, 282 `cc-bim` lib tests pass). Still open: `family-ops` and the family UI
  (`family-ui`, `family-editor`).
- **BimCraft drafting, 1/2 (BIM-005, `drafting` lines and hatches)**: `cc_bim::drafting` — the 0.6 DC.117 core of
  the 0.16.0 `app/drafting.js`: the six `PATTERNS` / `PATTERN_KEYS`, `isViewKey`, `cleanStyle`, `scaleOf` and
  `kindOf`; `readDrafting`, `addDraftingIn`, `fillStyle`, `writeShape`, `check` (IfcAnnotation ObjectType Drafting,
  FootPrint curve set for lines, IfcAnnotationFillArea with an IfcFillAreaStyle of hatchings or colour for hatches,
  CadCraft_Drafting rows); `changeDrafting` (pattern, scale, style), `orderDrafting`, `moveDrafting`, `removeDrafting`,
  `removeDraftingInViews`; `clipSegment`, `hatchSegments` (MAX_STROKES coarsening, concrete dots, insulation zigzags),
  `patternFamilies` and `draftingItem`. JS-oracle tests (`drafting_oracle.json`: patterns, 8 clip cases, 19 hatch
  cases, 6 operation sequences with the written IFC summary; 2 new tests, 284 `cc-bim` lib tests pass). The rest of
  the module landed in BIM-006 (below).
- **BimCraft drafting, 2/2 (BIM-006, `drafting` complete)**: `cc_bim::drafting` completes the 0.16.0 `app/drafting.js`
  port: masking regions (`maskStyle`, `Edge`, `outsideSegment` / `outsideMasks`, MW.236); arcs, circles and bulge edges
  (`arcPoints`, `arcThrough`, `arcFromRadius`, `bulgeThrough`, `cleanBulges`, `bulgePoints`, IfcCircle /
  IfcTrimmedCurve, MW.562); the `insul` / `repeat` paths (MW.657, new `drafting_path`); splines and cutting
  (IfcBSplineCurveWithKnots in IFC4 / chords in IFC2X3, `splineToPolyline`, `cutDrafting`, MW.660 / MW.717, new
  `drafting_spline`); pattern origin / angle (MW.706, new `drafting_pattern`); detail pieces with stretch
  (`readPieces`, `savePiece`, `placePiece`, `explodePiece`, `setPieceLength`, `plainItems`, `pieceHook` shape, new
  `drafting_pieces`); `xformDraftingIn` / `setLinePointsIn` (MW.612); `putDrafting` / `TAG_PSET`; the project's own
  `.pat` patterns (`readPatterns`, `writePatterns`, `fromPat`, `toPat`, `patSegments`, `patScale`, `swatchSvg`, new
  `hatch_patterns`, MW.658); upright elevation / section views (`uprightPlace`, MW.689) and the whole `draftingItem`
  (placed patterns, `arcEdge`, `spline`, `mask` / `noEdge`, `<pat>` lines). JS-oracle tests
  (`apps/bimcraft/bim/src/drafting2_oracle.json`: paths, splines and cutting, pattern placement, bulges, `.pat`
  parsing / clipping / SVG, pure pieces, and 6 operation sequences with the read items, results, IFC summary,
  `draftingItem`, `outsideMasks`, `plainItems`, pieces and patterns; 2 new tests, 286 `cc-bim` lib tests pass). Still
  open: `app/drafting-cut.js` (the Trim / Break plan helpers the UI and model-trim call) and the drafting UI
  (`drafting-ui`, `drafting-views-ui`, `drafting-break-ui`, `drafting-explode`, `hatch-patterns-ui`).
- **BimCraft family model ops, 1/2 (BIM-007, `family-ops`)**: new `cc_bim::family_ops` ports the reading and
  family-management half of the 0.16.0 `app/family-ops.js`: `readFamilies` (project families from their IfcGroup +
  CadCraft_Family recipe, starter door / window kinds from pre-family elements with their `legacy` sizes,
  other programs' types grouped by `guessFamily` — occurrence name before a colon, type name before a colon, or
  numbers taken out), `openingFamilies` and `unhostedFamilies`, `readFamilyElements` (placement, storey, rotation,
  size values, instance values, category, host record), `familyFile` (recipe + sizes + recursive `uses`);
  `newSize` / `renameSize` / `removeSizes` (with `dropType`); `duplicateFamily`, `newFamily`, `blankRecipe`,
  `paperRecipe` (annotation head / tag / symbol), `applyCategoryKeepingHost`, `importFamily` / `importFamilies` /
  `importOne` / `ensureUses`, `adoptInto`, `importRecipeInto`, `nestedKeys`, `dependentsOf`, `removeFamily`,
  `freeKey`, `familyLibrary` and `readFamilyLibrary` (validated untrusted library with `uses` de-duplication).
  JS-oracle tests (`apps/bimcraft/bim/src/family_ops_oracle.json`: 10 `blankRecipe` cases, 10 `readFamilyLibrary`
  cases, the fresh house sample's reads, a Node-built model with project families, a paper head, placed elements and
  foreign types (3 guess kinds + a broken family), and two operation sessions with step results, refusal keys, the
  post-state family projections and the family library; 4 new tests, 290 `cc-bim` lib tests pass). The rest of
  the module landed in BIM-008 (below).
- **BimCraft family model ops, 2/2 (BIM-008, `family-ops` complete for the unhosted half)**: `cc_bim::family_ops`
  adds the writing and placement half of the 0.16.0 `app/family-ops.js` — `saveFamily` with `sizeChanges` (rows
  removed / changed / added from the Types tab; in-use and stale-row refusals; `fam.err.atsize` / `atsizeof` /
  `host` / `changed` / `sizeused` / `sizetwice`), `regenFamily`, `reshape` (an element's own shape for its instance
  parameters, else the mapped items of its size's maps), `setFamilyDetail` (project detail level, every family's
  maps and elements made again); `placeFamily` / `placeFamilies` / `placeOne` (element class from the family's IFC
  class, type relation, containment, instance values, ports), `retypeElements`, `resizeFamilyElements`,
  `setFamilySize`, `setFamilyInstance`, `moveFamilyElement`, `removeFamilyElements`; the connector → port writing
  (`elementPorts`, `writePorts`: IFC4 IfcDistributionPort nested on the element / IFC2X3 IfcDistributionPort +
  IfcRelConnectsPortToElement, the system enum from `mep_equipment::system_type`, `CadCraft_Connector` with Key /
  Domain / System / Size / Flow / Material / Fixture, placed with `axisFrame`, joined with `joinPorts`); and
  `importSizes` / `sizesCsv` over new `cc_bim::family_csv` (`parseCsv`, `sizesFromCsv` with the family's own
  `check`, `sizesToCsv`: BOM + CRLF, formula-looking cells quoted, labels, units, Yes / No, notes and line-named
  refusals). The writer gains IfcPlacer's cached `operator()` for mapped items. Node-oracle tests
  (`apps/bimcraft/bim/src/family_ops2_oracle.json`, generated with Node v26 from the 0.16.0 app: parseCsv cases, 11
  sizesFromCsv cases, sizesToCsv, and two operation sessions on a Node-built model — placeFamily / placeFamilies /
  moveFamilyElement / resizeFamilyElements / setFamilySize / setFamilyInstance / saveFamily with and without a Types
  table / setFamilyDetail / removeFamilyElements / importSizes / sizesCsv — with results, refusal keys, post-state
  family projections, elements, ports and the family file; plus a wall-hosted refusal test; 7 new tests, 297
  `cc-bim` lib tests pass). Still open: the wall-hosted half of these ops — doors and windows of a family go through
  the 0.16 `updateOpening` / `regenOpenings` / `changeOpenings` family paths (`model-openings.js`), which
  `draw::openings` does not have yet (still the 0.14 one with no `family` / `values` / `instance`); `saveFamily`,
  `setFamilyDetail`, `resizeFamilyElements`, `setFamilySize` and `setFamilyInstance` detect a wall-hosted family
  with elements and refuse with a clear message before writing (families without elements behave as in the JS);
  `placeOne`'s `hosting` waits on `family-host.js` (`buildScene` / `resolveHost` / `writeHost`); `pasteSizes` (the
  Types tab's paste helper) and the JavaScript `joinJournals` split (one journal in Rust; `Journal::merge` already
  is model-ui.js `mergeJournals`) are noted in the module header; the family UI (`family-ui`, `family-editor`)
  remains unported.

- **BimCraft structural frame analysis, 1/2 (BIM-009, `analysis-bim` reading half)**: new `cc_bim::analysis_bim`
  ports the reading half of the 0.16.0 `app/analysis-bim.js` (0.6 LC.4) — `readFrameElements(W, api, mid)`:
  `material_kind` (concrete / beton / béton / hormigón / cement → concrete; wood / timber / glulam / lumber / madera /
  holz / clt → timber; else steel), `rolled_i_shape` (0.7 SU.878: a hot-rolled I-shape of the shared section table
  — AISC W / S, EN 10365 IPE / HEA / HEB, UK UB / UC — whose name normalises (whitespace, case, `HE200A` → `HEA200`)
  and whose d, bf, tw, tf agree within 1 % (at least 0.5 mm); else welded), and the element reader: length units
  (SI prefixes, conversion factors such as feet / inches, with the model's unit name), local-placement chains (cached,
  50 deep, axis placements 2D and 3D), the body solid (one `IfcExtrudedAreaSolid`, through an unscaled
  `IfcMappedItem` with its representation map and origin, or the first operand of a boolean clipping / result;
  the skip reasons `no-body`, `scaled`, `not-extrusion`, `solids`, `no-extrusion`, `curved`), profiles I (root
  fillets, 6-step arcs), U, L, T, rectangle, rectangle tube (rounded corners, 8 steps), circle, round tube and any
  closed outline (`IfcArbitraryClosedProfileDef` / `…WithVoids` over polylines or indexed polycurves with segments;
  torsion constant estimated, `approxJ`; `curve` / `profile` skips), the extrusion through the section's centroid
  (square check → `not-square`, depth → `zero-length`, sign by the profile normal), the section from its outline
  (`A`, `Iy`, `Iz`, `J`, principal `roll`, the I `shape` record for the design checks), materials by name through the
  element → type relation and the material usage / layer set / list chains, and the concrete slabs (outline
  counter-clockwise, holes, level, thickness) and walls (centre line, thickness, height range; `not-vertical`,
  `plate-shape` skips) that become plates. The frame math and the table are **reused from DetailCraft's engine**
  (`cc_detail::frame_model::poly_section` / `torsion_j`, `cc_detail::sections::section_rows`), which adds the
  `cc-bim` → `cc-detail` edge (layer 3 < layer 4); `torsionJ` for POLY (the Saint-Venant estimate) is local because
  `cc-detail`'s port predates it. Node-oracle tests (`apps/bimcraft/bim/src/analysis_bim_oracle.json`, generated with
  Node v26 from the 0.14.0 tree — the reading half is byte-identical to 0.16.0, only the imports changed — over two
  hand-built IFC4 models: `materialKind` 14 cases, `rolledIShape` 10 cases, and `readFrameElements` on a
  millimetre-legged model (16 elements across beam / column / brace, all profiles, mapped / clipped / cut / curved
  solids, 10 skips, 2 slabs, 1 wall) and a feet model; 3 new tests, 300 `cc-bim` lib tests pass). Still open (slice
  2/2): `frameOfElements` (`carryEnds`, nodes and splits, the `MERGE_TOL` / `SPLIT_TOL` rules, releases `beamEnds` /
  `braces` / `ends`, column-foot supports, `bases`, own supports and springs, load cases with `totalLines` /
  `totalsOf` / `totalNotes`), `analysedLengths`, `analysedAxes`, `sectionsOfElements`, `analyseIfc` (with
  `solveFrame`), `readAnalysis` / `writeAnalysis`; and the helpers `frameOfElements` calls that are still
  unported: `planPlates` (`analysis-bim-plates.js`), `lockAt` (`frame/frame-analytical.js`), `cleanAnalysis`
  (`frame/frame-panel.js`) and `addPlates` / `floorLoadCases` (`frame/plate-bim.js`, ported in `cc_detail::plate_bim`
  and reused then); the UI (`analysis-bim-ui`, `-view`, `-drag`, `-plates`) stays with the egui side.

- **DetailCraft's assistant tools (DET-003, 0.16.0 re-plan).** `cc_detail::agents` defines all 32 tools of
  `agents.js` `detailTools` with the reference's names, groups, titles, descriptions, input schemas, `outputSchema`
  (`erection_describe`) and `untrusted`/`dryRun`/`rollbackPreview` flags; the 12 tools there before keep their places.
  Expected values are a Node run of the reference (`apps/detailcraft/detail/tests/data/agents_tools_oracle.json`; the
  `agents` tests). Wired to the existing engines: `footing_congestion`, `footing_check`, `pile_group_check`,
  `retaining_wall_check`, `framing_panels`, `framing_panel_add`, `constructability_check`, `erection_describe`,
  `erection_crane_set`, `connection_get`, `connection_set`, `connection_delete`, `member_set`, `member_delete`,
  `footing_add`, `footing_set`, `bolt_add`; `connection_add` gains `mitre`; `model_save`/`model_export` take the 0.16.0
  schema. Studio's DetailCraft window lists all 32 (`studio/cadcraft/src/control.rs`). **Open (registered, returns a
  "not ported" error):** `frame_break` needs `analysis.js` `frameOf`/`analyse` (only `analysedLength` and `sectionsOf`
  are ported) and `study/breakit.js` + `frame/frame-breakit.js`; `connection_autopilot` needs `autopilot.js` (slice
  DET-014, `propose`/`apply`/`boltFor`/`sizeShearTab`/`sizeEndPlate`/`sizeBasePlate`/EN bolt count); `usd_export` needs
  `usd-detailcraft.js` `steelUsd` and `UsdBuilder` (`usd/build.js`; only the low-level USD codecs/writers are here).
  Also open: `model_save`/`model_export` with a path are refused in the engine app (`File paths work only in CadCraft
  Studio`) because `AgentApp` has no file host; Studio intercepts both and ignores `path`/`overwrite`; `selection_set`'s
  dry-run preview context and the page's `busy()` check in `step` are not carried into the engine app (Studio checks
  busy for `member_add`/`connection_add` only); the worklist's count of 33 tools / 21 missing was off by one (the
  reference defines 32; 20 were missing).
- **DetailCraft's weld list and spot welds (DET-007, 0.16.0 re-plan).** `cc_detail::weld_list` ports `weld-list.js`:
  the weld QC record (`cleanWeldQc`, `cleanTreatments`, `cleanSpot`, the EXC1–EXC4 labels and the
  connection/assembly/project lookup `effective`), the weld list rows (`weldRows` from the build's welds and
  `state.spotWelds`, `partMiddle`, `manyTargets` with its skipped refs), the table's formats (`fmt`, `kindText`,
  `weldCsv`, `weldJson`), the spot-weld CSV reader (`parseSpotCsv`: comma/semicolon/tab cells, an optional header that
  sets the column order, decimal comma, the 20,000 limit and the `number`/`diameter`/`max` refusals) and the plate snap
  (`plateShapes`, `snapPoint`, `planSpots`: rectangular plates clamp, shaped plates use their tessellated outline with
  cutouts and arcs, 1 mm cells for `dup`, 5 mm default tolerance, `off`/`dup`/`max` refusals). Expected values are a
  Node run of the reference (`apps/detailcraft/detail/tests/data/weld_list_oracle.json`; the `weld_list` test).
  `assets/lang/detailcraft/0.16.0/{en,es-MX}.json` are the full 0.16.0 catalog overlays (503 English keys: 497 added
  and 6 changed; 782 es-MX: 763 added and 19 changed), including the 80 `weld.*` strings, laid over 0.5/0.12.1/0.14.0;
  `plate_shape::tessellate_loop` exposes the outline loop tessellation. **Open:** `weld-ui.js` (the Welds tab, the weld
  blocks of Properties, the CSV file choose and its 5 MB check) is the UI slice DET-011; `model.js`'s edit methods
  (`setWeldClass`, `setWeldOverride`, `setWeldOverrides`, `setWeldTreatments`, `addSpotWelds`, `removeSpotWelds`) and
  `readModel` calling `cleanWeldQc` / `cleanSpot` are in `cc_detail::model` since DET-022 (below), but no engine
  command or assistant tool stores a class, treatment or spot weld in `state` yet; the free bolt/spot-weld tool is
  `free-ui` (DET-016). The rows and the snap read the model's cleaned state (spot `p` numbers,
  `d` a number); an unclean `state.spotWelds` in a script is not coerced the way the JS's untyped fields would be.
- **DetailCraft's foundation remainder (DET-008, 0.16.0 re-plan).** `cc_detail::foundation` now ports the rest of
  `foundation.js`: `checkWallFooting` (the strip footing under one wall load per metre: bearing, liftoff, settlement,
  sliding, overturning, flexure at the face of a concrete wall or halfway from a masonry wall's middle to its face,
  one-way shear at d beyond that section, steel along the wall, development of the cross bars on the shorter overhang,
  depth, and the punching note), with `checkFooting` handing a single wall load to it and noting a mixed wall/column
  footing; `flexibleMat` (a mat as a plate on elastic springs: the footing is meshed with the frame library's MITC4
  `slab_plates` with the column footprints as mesh points, the soil is a Winkler bed of `soil.ks` lumped on the nodes
  by tributary area, every column load is spread over the nodes inside its footprint for the service and strength
  cases, then service settlement, contact pressure and bearing, strength moments and shear, bottom flexure, top-face
  hogging against the plain concrete's flexural strength, `mat-shear`, and punching on the springs' bilinearly
  interpolated pressure `interp`); `lam0`; and the wall branch of `cleanLoad` (per-meter loads only, no x/cx/cy/Vx/My,
  thickness 50–2000 mm else 200; a bad wall word falls back to a column load), which `cleanFoundation` keeps. Expected
  values are a Node run of the reference (`apps/detailcraft/detail/tests/data/foundation_oracle.json`; the
  `foundation_016_oracle` test). The `checkWallFooting` and wall-dispatch checks were run against the reference test
  suite's own cases; the flexible mat is compared on six cases (four columns, two columns with a light-weight factor,
  service only with a size override, no `ks`, no loads, column moments). **Open:** the Foundation tab and its forms
  (`foundation-ui.js`, `footing-stair-ui.js` footing form) are UI slices, so no window shows a mat or a wall footing
  yet; no engine command calls `flexible_mat` (the assistant's `footing_check` reads `checkFooting`, which now handles
  wall loads through the dispatch). The mats already saved in the file (`state.foundation.mats`) are read by
  `cleanFoundation` as before.

- **DetailCraft's field and stair sheets (DET-009, 0.16.0 re-plan).** `cc_detail::drawings` now ports the rest of
  `drawings.js`: `fieldSheets` (with `detailView`, `fieldWeld`, and the label toolkit `itemsNear`/`linesAt`/`crossesBox`
  and `labelFree`'s leader path through `leaderSpot`, also handed the part's points from the plan labels), `stairSheet`
  and `treadDetailOf` (through `steelstair::tread_detail`), and `drawing_set` emits kind `field` after the anchor plan
  and kind `stair` after the assemblies, numbering them `GA-`/`A-`/`ST-` (the flight's assembly mark), giving stair
  sheets `sheet.sub.stair` and carrying `field` in `sheet_json`. Their unported helper modules came in with them, since
  they were not on the worklist's top list: `cc_detail::field_details` (`field-details.js`: `fieldTypes` — like
  connections grouped by the view from the joint, one of each kind with its marks, bolts, plates, site welds and
  places) and `cc_detail::solidview` (`solidview.js`: `extrude`, `partSolid`, `boltSolids`, `viewOf` with occluded
  edges, cut faces and break lines, `merge`). `build.rs` now builds a generator stair (`gen: 1`) through
  `steelstair::build` as `build.js` does (parts with holes and plane-cut ends, welds, problems); the straight stair is
  unchanged. Expected values are a Node run of the reference (`apps/detailcraft/detail/tests/data/drawings_oracle.json`;
  the `drawings_016_oracle` test): six field connection kinds over two A3 pages (end plate twice, shear tab, bolted
  splice, mitre, knife-welded gusset, bolted gusset), three generator stairs (chequer welded, folded bolted with two
  flights and a landing, grating) and the set's sheet order, numbers and content hashes. Generator stair
  records are read, saved and edited as such since DET-022: `stair::clean_stair_value` gives the steel stair
  generator's cleaned record for a generator stair (`s.gen` truthy), which `model::read_model`, `add_stair` and
  `update_stair` store. The stair geometry helper itself (`stair::stair_geometry`) remains the straight stair's; the
  generator branch lives in `build.rs`. The Drawings dialog already shows whatever sheets `drawing_set` returns.

- **DetailCraft's concrete corbel (DET-013, 0.16.0 re-plan).** `cc_detail::corbel` ports `corbel.js` (MW.1055):
  `cleanCorbel` / `cleanCorbels` (every number clamped to its range, `id` and `name` cleaned, `mainBar`/`tieBar` kept
  only when `BARS` has them, arrays accepted as records with no fields, non-records refused, at most 50 with duplicate
  ids gaining an `x`), `bendingSteel` (Af from Mu = φ·Af·fy·(d − a/2), the quadratic's smaller root, Infinity when the
  section cannot carry Mu), `checkCorbel` (ACI 318-19 16.5: `scope` (`av/d ≤ 1`, `Nuc ≤ Vu`), the horizontal force
  raised to `0.2 Vu` unless `prevented`, `shear-max` on normal-weight monolithic concrete with the `light`/`hardened`
  note otherwise, `shear-friction` at φ = 0.75, `bending` and `pull`, `main-steel` `max(Af + An, 2/3 Avf + An,
  0.04 fc/fy bw d)`, closed `ties` `0.5 (Asc − An)` over the upper two thirds of d, `outer-depth` `0.5 d`, `bearing` at
  φ = 0.65 (22.8), `bearing-edge` and the not-checked notes for anchorage, column and seismic; the figures `d`, `mu`,
  `phi`, `Nuc`, `Avf`, `Af`, `An`, `Asc`, `Ah`, `mu_kNm`, `Mu`) and `corbelDrawing` (the section to scale: column and
  outline, plate, load arrows and texts, main bars with circles, ties, dimensions and labels; `d` and `Nuc` come from
  a check result when given, else from the corbel). Expected values are a Node run of the reference
  (`apps/detailcraft/detail/tests/data/corbel_oracle.json`; the `corbel_016_oracle` test): 27 `cleanCorbel` cases,
  list cleaning with duplicates and the 50 cap, `bendingSteel`, 39 `checkCorbel` cases and 18 drawings. The
  Corbels tab (`corbel-ui.js`, a deferred UI slice) is not ported yet; `model.js`'s read/save of `state.corbels` through
  `cleanCorbels` is in `cc_detail::model` since DET-022, but no engine command or assistant tool calls the module
  yet. The checks and the drawing take the cleaned corbel's numbers; a raw JSON
  object with numeric strings keeps the JS's own coercions (`+` over strings aside).

- **DetailCraft's connection autopilot (DET-014, 0.16.0 re-plan).** `cc_detail::autopilot` ports `autopilot.js`
  (0.8 round 2 EG.73, EN bolt count 0.13 FX.745): `propose(state, opts)` (every joint with no connection yet — shear
  tabs at beam ends on columns, end plates for `moment` beams on a column flange, the end-plate `upgrade` when the
  shear tab does not fit a flange face, base plates under `baseColumns` (columns no other column stands on), free
  splices, brace gussets, and mitres only with `mitres: true` and not on an end an item already connects — each item
  carrying its connection, `about`, `rule` (`sheartab-geom` / `-shear`, `endplate-*`, `upgrade`, `baseplate`,
  `splice`, `gusset`, `mitre`) and `vars`, plus `counts` and the proposal's `opts`; joints left for the person as
  `moment-face`, `no-profile` and `no-fit`), `apply(tx, proposal)` (adds every item in the caller's open change; one
  `Model::change` step undoes the lot), `autopilotProblems` (left joints as shared Problems with id
  `auto:<code>:<id>:<i>`, `severity: 'note'`, `msg.key = auto.prob.<code>`, `vars` starting with `mark` from
  `labelOf`, `about` entries gaining `label`, source `detailcraft.autopilot`, and the English fallback texts; a `t`
  hook replaces the text), `boltShearKN` (AISC 360-16 J3.6: φ 0.75, Fnv 372 MPa A325-N / 457 MPa A490-N, unknown
  grades falling back to A325), `boltEnKN` (EN 1993-1-8 Table 3.4: the smaller of single shear and bearing on the
  part, class 8.8 / steel S355 by default, null for an unknown class or bolt size), `boltFor` (16/20/22/24 mm by
  depth), `sizeShearTab`, `sizeEndPlate`, `sizeBasePlate`, `baseColumns` and `reactionOf` (a number, a map by beam id
  or a uniform w·L/2). With `code: 'en'` — or no code and a project whose `state.analysis.design` cleans to `en` —
  the bolt counts are EN and the connection params gain `boltClass`, `grade`, `plateGrade` (and `concrete: 'C25/30'`
  on a base plate). The `connection_autopilot` assistant tool now runs the module (`Assistant: connection autopilot`
  undo step, `startingValues: true`, left joints as `{ about, reason }`, the reference's refusal text). Two reference
  quirks are kept: the sizes look custom sections up in `state.customProfiles` while `findMitres` reads
  `state.profiles`, and a moment beam on a column web or skew face gets the `moment-face` note and still the simple
  shear tab the else branch sizes. Expected values are a Node run of the reference
  (`apps/detailcraft/detail/tests/data/autopilot_oracle.json`; the `autopilot_016_oracle` test): 28 `boltShearKN`,
  15 `boltFor`, 29 `boltEnKN`, 95 shear-tab and 95 end-plate sizes, 13 base plates, 48 proposals, 7 problem lists
  and 11 apply/undo runs through the reference `Model`. **Open:** the Autopilot tab (`autopilot-ui.js`) is a deferred
  UI slice; no engine command or script op calls the module yet (the assistant tool does).

- **DetailCraft's plate edge preparations and cone holes (DET-017, 0.16.0 re-plan).** `cc_detail::prep` ports `prep.js`
  (FX.1153 / FX.1154): `cleanPrep` (edge 0..2000, the four type words `v` / `double-v` / `bevel` / `double-bevel`,
  angle 5..75°, root face 0..1000 mm, root gap 0..40 mm, side `near`/`far`, numbers rounded to 3 decimals),
  `cleanCone` (large diameter 0..500 mm, included angle 10..170° default 90°, side `near`/`far`), `coneDepth`
  `(D − d) / 2 / tan(angle / 2)`, `coneWall` (a tube's wall is its thickness; anything else `faceThickness`),
  `coneProblem` (`prep.err.cone-wide` / `prep.err.cone-deep`) and `prepProblem` (`prep.err.edge-gone` /
  `prep.err.land`); the geometry `prepGeo` (root face clamped to the plate thickness, bevel depth per cut face, run,
  remaining Y), `edgesOf` (a plate's own outline or the rectangle of its length and width, arcs and zero-length edges
  included), `partPreps` (plates only, edges still there, sorted by edge, each with `n`, `a`, `b`, `len`, `tk` and
  `geo`), `partCones` (holes with a truthy cone, numbered among the cone holes, with `depth`), `prepMark` (`-G<n>`)
  and `coneMark` (`-C<n>`), `mirrorPreps` (edge i → n − 1 − i with an outline, n − 2 − i for a rectangle); the words
  `sideText`, `typeText`, `prepText`, `coneText` from the 0.16.0 catalog; the list `COLUMNS`, `prepRows` (edge rows
  then cone rows in part mark order, coordinates from the plate's lower left corner, assembly from `asmMark`/`asmOf`),
  `cellText`, `prepCsv` and `prepJson` (fixed English keys, `''` in a numeric column as null, the model name kept or
  absent); the DSTV NC values `ncPrepValues` (the flame cutting angle Phi and distance Y on the edge's first point,
  `[phi, y]` for a single type and `[phi, y, −phi, y]` for a double, written from the standard's text and sketch) and
  `ncNoteLines` (`PREP` lines and the `CSK` summary with at most three holes and `+n`, four lines of 50 characters);
  and the DXF notes `dxfNotes` (edge middles and cone holes, y from the lower edge, `°` and `Ø` spelled). Expected
  values are a Node run of the reference (`apps/detailcraft/detail/tests/data/prep_oracle.json`; the
  `prep_016_oracle` test): 41 `cleanPrep`, 25 `cleanCone`, 12 `coneDepth`, 18 `coneWall`, 12 `coneProblem`,
  13 `prepProblem`, 16 `prepGeo`, 6 `edgesOf`, 10 `partPreps`, 10 `partCones`, 8 + 8 marks, 4 `sideText`, 6 `typeText`,
  10 `prepText`, 7 `coneText`, 9 `mirrorPreps`, 13 `prepRows`, 285 `cellText` cells, 2 `prepCsv`, 3 `prepJson`,
  8 `ncPrepValues`, 11 `ncNoteLines` and 8 `dxfNotes` cases (with undefined-argument cases). **Open:** the Prep UI
  (`prep-ui.js`, a deferred UI slice), the drawings' preparation block (`prep-draw.js`) and the NC/DXF callers
  (`nc1.js` VK/ST rows, `cutfile.js` layer PREP) are not wired to this module yet; the model's read cleaning
  (`cleanMemberPreps`, `hole.cone`) and its edits (`addPrep`, `removePrep`, `setHoleCone`) are in `cc_detail::model`
  since DET-022, but no engine command or assistant tool calls it; the NC preparation values are written from the
  standard's text and no machine has read them.

- **DetailCraft's IFC profile outline reader (DET-018, 0.16.0 re-plan).** `cc_detail::ifc_outline` ports `ifc-outline.js`
  (FX.852): `curveReader({ line, ref, val, clsName, angle })` → `(curveId)` → `{ loop }` (closed outline as
  `[[x, y, bulge?]]` in the file's units, the repeated closing point dropped) | `{ circle: { c: [x, y], r } }` | null. It
  reads `IfcPolyline`, `IfcIndexedPolyCurve` (line segments and three-point `IfcArcIndex` arcs through
  `plate_shape::bulge_through`, an arc past half a turn split in two through its middle point), `IfcCircle`,
  `IfcTrimmedCurve` on an `IfcLine` (its two points) or an `IfcCircle` (parameter or point trims, `SenseAgreement`, the
  plane angle unit, the sweep split into arcs of at most half a turn) and `IfcCompositeCurve` of those segments
  (`SameSense`, a gap refused); the ifc API is abstracted as `OutlineSource` (`line_class`, `attr`) with `OValue`
  carrying the JS truthiness, `Number` and `ref` semantics (handles, typed values, derived values, lists, strings, null,
  undefined), and `angle` comes through `CurveReader::with_angle`. Expected values are a Node run of the reference
  (`apps/detailcraft/detail/tests/data/ifc_outline_oracle.json`; the `ifc_outline_016_oracle` test): 87 cases over 162
  fake entities — polylines, indexed curves with line and arc segments, circles, trimmed lines and circles (degree,
  radian and rotated placements, disagreeing sense), composite curves, unrecognised classes, missing references and the
  three JS TypeErrors. **Open:** the `cc_io_ifc::IfcFile` → `OutlineSource` adapter is not written; the 0.16.0
  `ifc-import.js` callers (`shapeProfile`/`readCurve` for arbitrary plate outlines and voids, `IfcCircleProfileDef`
  discs and the closed-curve checks) are not ported either — `io-detail`'s `ifc_import` still reads only rectangular
  `IfcPolyline`/`IfcIndexedPolyCurve` profiles; no engine command or assistant tool calls this module.

- **DetailCraft's rebar shop splicing (DET-019, 0.16.0 re-plan).** `cc_detail::nest_splice` ports `nest-splice.js`:
  `splice_zones(built, ids, clear = 150)` → the safe zones `[[a, b]]` along parts of one mark, at least `clear` away from
  every hole (`[x − d/2, x + d/2]`), cope (`cuts` with a positive length, from the end they name) and welded part
  attached to one of the ids (its section box projected onto the member's frame through `toLocal`/`toWorld`, including
  the attached part's `voff`); and `splice_bars(items, { max, room, min, per, long })` → `{ bars: [{ cuts }], tooLong }`:
  items longest first, a piece longer than `max` cut in two or three from its start inside its zones (`cut_long`, from
  the start only, so zones at the far end alone do not help it), a piece no longer than a bar spliced only when that
  saves a bar, the emptiest bar first given up when its cuts fit in what the others leave over, at most `per` (default
  2) splices for every bar saved, two splices only for a piece longer than `long` (default 6000) and at least `3·min`
  long, the shortest piece of a spliced member `min` (default 1000); a cut of a spliced member is
  `{ mark, length, of, seg, segs, at }`, an unsplit piece keeps its `zones` and `whole`; `spot` may take the piece from
  either end (flip), absent zones are the whole length and an empty `zones` list is nowhere, and a piece already cut is
  not cut again. `splice_zones` returns `Err` where the JS throws (a part id not in `built.byId`). Expected values are
  a Node run of the reference (`apps/detailcraft/detail/tests/data/nest_splice_oracle.json`; the
  `nest_splice_016_oracle` test): 16 zones cases — holes, copes, zero-length cuts, several marks bounded by the
  shortest, attached plates along, across and perpendicular to a member with `voff`, a rotated member and attached
  part, an attached part on another mark ignored, overlapping shut intervals, everything shut, clear 0 and clamping at
  the start — and 29 bars cases — whole pieces only, a splice in two saving a bar, flip from the far end (with a near
  zone too), whole and empty-zones pieces that stay whole while another splices, whole pieces and empty zones never
  spliced, per 0/1/2, min filtering the leftovers, three splices saving a bar and the `long` / `per` / `3·min` gates, a
  piece longer than a bar cut in two and three, zones constraining the long cut, too-long marks for whole, empty,
  narrow and far-end-only zones, too-long not taking a bar, exactly `max`, kerf and trim accounted, a long cut and a
  splice together — plus two unit tests (a missing part id is an error, not a panic; absent zones = the whole length,
  empty zones = nowhere). **Open:** the 0.16.0 callers in `nest.js` — `nestBars`'s `splice` option, `piecesFromMarks`'s
  zones and `whole` list, `spliceList` and the cut-list splice rows — are not wired to this module yet; `cc_detail::nest`
  still has no `splice` option and no engine command or assistant tool calls it.

- **DetailCraft's model additions: imports, the 0.14/0.16 records and their edits (DET-022, 0.16.0 re-plan).**
  `cc_detail::model` now ports the rest of `model.js`'s genuine model work. `modelFromImport(got)` (0.12; a part an
  add-on importer read as `{ name, members: [{ type, profile, fallback?, material, name, length, holes, cuts, outline?,
  contourNote? }], notes }`) builds a model through one `change('import')` (the undo stack is cleared afterwards, as
  `model.state = model.state` resets the JS history): members end to end along x a metre apart; a custom `fallback`
  profile added through `addProfile` when the catalogue does not know the profile (an unknown profile with no fallback
  throws `model.err.profile-unknown`); a plate with a true `outline` (`cleanOutline`/`fitOutline` succeeding) given the
  outline's box (`fit.L`) and plate name (`plateName(t, w)`) with the holes shifted by the fit's `dx`/`dy` and its
  `contourNote` kept out of the notes; holes on a face the profile does not have (an angle's legs are `web`/`bottom`
  only, through `holeFaces`) refused and counted; each hole added through `addHole` (`{...h, x, y}`), a refused one
  counted with `importLossCode('hole', h)` and one with a `slot`/`run` kept as a round hole and counted `hole-slot`;
  copes added through `addCut` with a refusal counted by `importLossCode('cut', c)`; returning `{ model, dropped, notes,
  losses }`. `importLossCode` (`cut-kind` / `cut-other`; `hole-face` / `hole-mark` when d is 0 / `hole-size`) and
  `importLossText` (the `import.loss.*` words over `import.loss.lead`, the fill `n` passed only when present and not
  null) are ported with them. `readModel` now cleans: a plate's edge preparations (`cleanMemberPreps`: only on plates,
  `cleanPrep`, one per edge, ids `g<n>` through the shared `uid`, stored as `member.preps` after `phase`); a hole's
  `cone` (`cleanCone`, kept only when `D > d`); the member `panel` (up to 40 characters), `gen` (up to 60, kept only
  while `gen.split(':')[0]` is among the raw file's plant ids) and `noLift` (`true` only) fields; generator stair
  records (`stair::clean_stair_value`: `steelstair::clean` for `s.gen` truthy, error `'stair'` when it refuses, so a
  generator stair keeps its fields; `add_stair`/`update_stair` and the `stair.cleanStair` script op use it too); plant
  steel records (`plant`: `plantsteel::clean(rec)`, `id 'w<n>'`, `kind`, `rec`, `phase`, `detached` when non-empty;
  `model.warn.plant` for each refused record; plant phases in `withUsedPhases`); `state.corbels` through `cleanCorbels`;
  `state.weldQc` through `cleanWeldQc`; `state.spotWelds` through `cleanSpot` with ids `q<n>`; and the optional state
  keys are inserted in the JS order (`elevDepth`, `plant`, `rc`, `connTemplates`, `foundation`, `corbels`, `supply`,
  `weldQc`, `spotWelds`). `addMember` stores `panel`/`gen`; `shapeFields` keeps `noLift`; `updateMember` cleans
  `noLift` (`true` only, else removed) and drops it with the other clearing keys. The edits: `addPrep(memberId, g)`
  (plate and `PL` profile else `prep.err.not-plate`; `cleanPrep` else `prep.err.values`; `prepProblem` over the
  outline's points count or 4, `prep.err.edge-gone` / `prep.err.land`; replaces the preparation on that edge, at most
  `MAX_PREPS`, id `g<n>`), `removePrep(memberId, prepId)` (drops `preps` when empty), `setHoleCone(memberId, holeId,
  cone)` (a falsy cone deletes `hole.cone`; `cleanCone` else `prep.err.values`; `coneProblem(h.d, c, coneWall(profile,
  h.face))` when the profile is known, `prep.err.cone-wide` / `prep.err.cone-deep`; `model.err.member-gone` for a
  missing member or hole), `setWeldClass` (EXC1–EXC4 else cleared), `setWeldOverride(scope, id, patch)` (`scope 'asm'`
  is the assembly map, anything else `conn`; `{...all[id], ...patch}`), `setWeldOverrides(list, patch)` (the same patch
  on many in one pass), `setWeldTreatments(list)` (`cleanTreatments`, or the field deleted when falsy),
  `addSpotWelds(list)` (`cleanSpot`, ids `q<n>` while under `MAX_SPOTS`), `removeSpotWelds(ids)` (ids filter by strict
  id, a falsy ids clears them all; the field deleted when empty), `dropBuiltup(mainId)` — each cleans the record with
  `cleanWeldQc` and drops `state.weldQc` when it says nothing — all reachable through `Tx::call` (`addPrep`,
  `removePrep`, `setHoleCone`, `setWeldClass`, `setWeldOverride`, `setWeldOverrides`, `setWeldTreatments`,
  `addSpotWelds`, `removeSpotWelds`, `dropBuiltup`). Expected values are a Node run of the reference
  (`apps/detailcraft/detail/tests/data/model_oracle.json`; the `model_016_tests`): 9 `modelFromImport` cases (a beam,
  column and angle with holes on missing faces, a punch mark, a slot and a run, oversized and invalid copes; a plate
  with its contour and a bad outline; custom fallback profiles; an unknown profile and a bad fallback error; an empty,
  null and undefined `got`), 54 `importLossCode` cases, 6 `importLossText` cases, 4 files read (`weldQcSpotCorbels`:
  cleaned `weldQc`, spot welds with duplicate/invalid ids renumbered and corbels with a duplicate id gaining `x`;
  `memberFields`: preps with a duplicate edge and a bad edge, `panel`, `gen`, `noLift`, a hole's cone, a straight and
  a generator stair, a plant record; `plantBad`: refused plant records and three warnings; `genMemberOnly`: `gen` tags
  kept only for the plant id in the file — the typed read agreeing with the JSON read on each) and 47 edits on a
  starter model with their results, errors, state, saved text and undo labels (every refused preparation/cone, the
  weld record emptied and refilled, spot welds added, filtered and cleared, a generator stair added, updated and
  removed, a straight stair still added). **Open:** `olderCopy` (the 0.11 id narrowing in `history/ids.js`) is not
  ported; the add-on importer callers (`addons.js`, `detailcraft.js`'s `openFromAddon`) are not in the engine;
  `readModel` still does not read `keptMarks`, `regs`, `problems`, `ids`, `analysis`, `erection`, `framing`,
  `calcs`/`reasons`/`docinfo`, `issuelog` or `pictures`; a stored `weldQc`/`conn`/`asm` that is a truthy non-object is
  treated as empty by the weld edits where the JS throws, `addSpotWelds`/`setWeldOverrides` return a plain "list is
  not iterable" error for a non-list where the engine's message differs, and `removeSpotWelds` with a non-array truthy
  ids keeps every row where the JS string `includes` would filter; no engine command or assistant tool calls
  `modelFromImport` or the new edits yet. With DET-022 finished, DetailCraft's non-UI queue is complete and only UI
  slices remain.


- **PartCraft Manufacture workspace, slice PAR-001** (0.16 re-plan gap `ws-manufacture`, 1/6): new `cc_part::cam_tools`
  ports all of `cam-tools.js` — `KINDS`, `LATHE_FEED`, `PROBE_FEED`, `MATERIALS`, `SPEEDS_SOURCE`, `HSS_FACTOR`,
  `newTool`, `describeTool`, `validateTool`, `readTool`, `speeds`, `latheSpeeds`, `latheRpm`, `profile`,
  `starterLibrary`, the library file (`exportLibrary`, `readLibrary`, `sameTool`, `mergeTools`), the saved library
  (`savedLibrary`, `saveToLibrary`, `removeFromLibrary` through a `Storage` callback) and the tool cribs (`savedCribs`,
  `saveCrib`, `renameCrib`, `deleteCrib`, `importCrib`); `cc_part::cam_holder` adds the record reader `read_holder` that
  `validateTool`/`readTool` call. Checked against the JS under Node by `tests/asm_cam_tools_oracle.mjs` (16 FNV-1a
  hashes; 12 tests in `tests/cam_tools_oracle.rs`). Spec gap: generated tool ids use a counter, not `Math.random()`.
  The rest of `cam-holder.js` landed in PAR-002 below and the study model of `cam.js` in PAR-003 below. The runner of
  `cam-postdef.js` and `cam-kin.js`'s solver landed in PAR-004 below, and the lead, tab and side/pin helpers in PAR-005.
  Open: the machine model of `cam.js`, `cam-paths.js`, the workspace panels and Manufacture commands.
- **PartCraft Manufacture workspace, slice PAR-002** (0.16 re-plan gap `ws-manufacture`, 2/6): `cc_part::cam_holder`
  completes `cam-holder.js` — `newHolder`, `holderDiscs`, `toolOutline`, `triTopInDisc`, `partTop` (the XY-bin cache
  is a field of the mesh `Part`), `stockTop` (the block cache is a field of the `StockSim` height map), `placeOffsets`,
  `createCheck` (segment sampling, the part triangles and the stock height map, holder and shank need, the undercut
  test, the sample cap, the red marks and the hit moves), `holderWarnings`, `profileFromMesh`, `flipSegments`,
  `savedHolders`, `saveHolder` and `namedHolders` over the `Storage` callback. Checked against the JS under Node by
  `tests/asm_cam_holder_oracle.mjs` (14 FNV-1a hashes; 4 tests in `tests/cam_holder_oracle.rs`). Spec gap: the JS
  WeakMap caches keyed by object identity are fields of the Rust mesh/simulation values, and `createCheck` takes the
  model, simulation and segment list as Rust values (the JS objects). The study model landed in PAR-003 below and
  `cam-postdef.js`'s runner in PAR-004 below and the lead, tab and side/pin helpers in PAR-005. Open (slice 6/6): the
  machine model of `cam.js`, `cam-paths.js`, the workspace panels and Manufacture commands.

- **PartCraft Manufacture workspace, slice PAR-003** (0.16 re-plan gap `ws-manufacture`, 3/6): `cc_part::cam` ports the
  study model of `cam.js` — `AXES`, `ORIGINS` (re-exported), `originLabel`, `POSTS`, `OP_TYPES`, `OP_GROUPS`,
  `canTilt`, `OP_PARAMS`, `HOLE_ORDERS`, `newSetup`, `newStudy`, `defaultParams`, `newOp`, `cleanManualLines`,
  `manualNotRead`, `readPosts`, `readSketchGeo`, `readBlendLines`, `readSides`, `readOrient`, `readTwoSides`,
  `readSetup`, `readParams`, `patternRefusal`, `effectiveSetup` and `readStudy`; the leaf modules it needs are
  `cc_part::cam_fmt` (all of `cam-fmt.js`), `cam_origins`, `cam_machines` (all of `cam-machines.js`), `cam_kin` (the
  tool direction and its matrices), `cam_lead` (`LEAD_KINDS`, `newLead`), `cam_tabs` (`cleanTabAt`), `cam_pattern`
  (`cleanPattern`, `placesOf`), `cam_materials` (`readMaterial`), `cam_machlib` (`readMachineDef`) and `cam_fixtures`
  (`readFixture`, `readFixtures`); `cc_part::cam_postdef` ports the parser half of `cam-postdef.js` (`parsePost`,
  `PostError`, `POST_EVENTS`, `POST_VARS`). `part.rs` registers the `manufacture` study reader, so a part file carrying
  `studies.manufacture` reads its study and writes it back (a key no workspace reads is still refused in the JS
  words). Checked against the JS under Node by `tests/asm_cam_study_oracle.mjs` (9 FNV-1a hashes; 4 tests in
  `tests/cam_study_oracle.rs`, including a part-file round trip). Spec gap: `newOp`'s generated id is a counter (`o1`,
  `o2` …) where the JS appends `Math.random().toString(36)`, and a plain-object table lookup in the JS accepts
  `Object.prototype` names that the Rust tables answer as unknown. The runner of `cam-postdef.js` landed in PAR-004
  below and the side/pin helpers in PAR-005. Open (slice 6/6): `machineModel` and its queries, `cam-paths.js`, the
  workspace panels (`Operations`, `Setup`, `Tools`), picking, simulation, playback and post.

- **PartCraft Manufacture workspace, slice PAR-004** (0.16 re-plan gap `ws-manufacture`, 4/6): `cc_part::cam_kin`
  completes `cam-kin.js` with the rotary-axis solver — `solveAngles` (the angles a machine with `none`, `a`, `b`, `ac`
  or `bc` kinematics is told for a tool direction, head or table, the short way round from the previous angles, the
  `tiltMax` check and the `tilt` refusal), `headMatrix` (the head rotation for angles as written), `vectorOf`,
  `outputTransform` (tool-tip control, or a table machine's `R·(p − pivot) + pivot` with `R = Hᵀ`; a head machine
  without it is refused), `keepsZ`, the `KinError` code/data pair and `kinMessage` in the language catalog's words.
  New `cc_part::cam_cycle` ports all of `cam-cycle.js`: `PECK_BACKOFF`, `peckSteps` and `expandCycle` (a canned cycle
  as rapid/feed moves, dwell waits, peck back-off and shrinking pecks). `cc_part::cam_postdef` adds the runner of
  `cam-postdef.js`: `renderPost` over a program (`setup`, `model.stock`, `paths`) returning `{text, ext, post}` — the
  post interpreter (variables, `??`, `not`/`and`/`or`, `==`/`!=`, modal words and their groups, `set`/`reset`, the
  `for` loop over tools, `do rapid`, numeric filters `sign`/`dec` and the text filters, line numbers with `from`,
  `bare` and `all`, semicolon vs parenthesis comments, the caller's note) and the program writer (lathe X/Z paths
  with diameter or radius X and threading, rotary indexing, `rapid-rotary`/`feed-rotary` with inverse-time feeds,
  probing, canned cycles and their expansion, arcs written as arcs or short lines, manual steps with the start's
  setting lines restated and place notes, the lathe/milling post refusals and the missing-event refusals). Checked
  against the JS under Node by `tests/asm_cam_post_oracle.mjs` (10 FNV-1a hashes; 3 tests in `tests/cam_post_oracle.rs`
  over `tests/fixtures/cam_post_fixture.json`). Spec gap: the JS throws `Error` objects the caller reads by `.message`
  and `KinError` by `.code`; the Rust returns the same texts as `Result<Value, String>` and `KinError { code, data }`.
  The side/pin helpers landed in PAR-005 below. Open (slice 6/6): `machineModel` and its queries, `cam-paths.js` (the
  operation toolpaths the program is built from), the workspace panels (`Operations`, `Setup`, `Tools`), picking,
  simulation, playback and post.

- **PartCraft Manufacture workspace, slice PAR-005** (0.16 re-plan gap `ws-manufacture`, 5/6): `cc_part::cam_offset`
  is the prim core of `cam-offset.js` — the prim record (`{k:'L', s, e}` line; `{k:'A', c, r, a0, sw, s, e}` arc about
  c through signed sweep sw), `line`, `arc`, `circle`, `lengthOf`, `pointAt`, `tangentAt`, `reversePrim`,
  `reverseLoop`, `loopLength`, `subPrim`, `arcParam`, `distToPrim`, `closestOnPrim` and `splitAtLengths` (the ordered
  cut list, empty pieces kept as the JS keeps them). `cc_part::cam_lead` completes `cam-lead.js`: `leadPrim` builds
  the `arc`/`square`/`tangent` prims at point P travelling in direction t on a side, tries size, size/2, size/4,
  size/8 on each permitted side (only the first side for `tangent`) until `clear` passes, and reports `{prim, size,
  short}` or null; `leadClear` checks the wall distance on the permitted side over the prim by halving the pieces not
  surely clear and the part under a tool of radius R at the middle, half way out and the rim, over points no more
  than R/2 apart; `heightUnder` is the highest part under a tool at a point. `cc_part::cam_tabs` completes
  `cam-tabs.js`: `pointAtShare` (arc length to point on a closed loop), `shareOfPoint`, `arcOf`, `cornerSpans` (a
  vertex turning more than `deg`, or an arc sweeping more than that but not a whole circle), `checkShare`/`checkTab`
  (`corner`|`overlap`), `zonesOf` (clipped tab zones, a wrapping zone split in two, sorted by a) and `tabPieces` (the
  loop cut at the zones' edges, each piece marked onTab by its middle). `cc_part::cam` adds `sideLimits`, `turnLine`,
  `pinDiaOf`, `proposePins`, `pinTwin`, `pinProblem` and `pinsMissingTwin`; the model's `box`/`stock0` come as JSON
  and `pinProblem` takes `heightAt` as a callback, until `machineModel` returns a Rust model. Checked against the JS
  under Node by `tests/asm_cam_lead_oracle.mjs` (4 FNV-1a hashes; 1 test in `tests/cam_lead_oracle.rs`). Spec gap: a
  JS plain-object lookup that accepts `Object.prototype` names has no counterpart here, as in the other CAM modules.
  The library, storage and solid halves of `cam-materials.js`, `cam-machlib.js` and `cam-fixtures.js` landed in
  PAR-006 below. Open after the six slices: `machineModel` and the model queries (`stockLoop`, `circum`, `arcThrough`,
  `snapLoop`, `chainLine`/`chainOpen`, `edgePrims`, `faceLoops`, `cylinderInfo`, `holes`, `edgeLoop`; they need the
  offsetting half of `cam-offset.js`, `cam-blend.js` `edgePath`, `cam-2d.js` `sheetOf` and `brep.js`
  `findFace`/`findEdge`), the toolpath check of `cam-fixtures.js`, `cam-paths.js`, and the workspace panels
  (`Operations`, `Setup`, `Tools`), picking, simulation, playback and post.

- **PartCraft Manufacture workspace, slice PAR-006** (0.16 re-plan gap `ws-manufacture`, 6/6): the library, storage
  and solid halves of the three leaf CAM modules. `cc_part::cam_materials` completes `cam-materials.js` — every
  ready material's record as data (`MATERIALS` shape for [`material_of`]), `newMaterial` (a copy of a ready material
  with a free name when `taken` lists those in use, the default name and the ` 2`, ` 3` … numbering),
  `materialOf` (the part's own record when it reads, else the ready material, aluminum for an unknown key), `isOwn`,
  `materialLabel`, `sameMaterial`, `exportMaterials` (the JSON text at one-space indent and its trailing newline),
  `readMaterials` (text or object; the byte cap, JSON, format, newer/older version, list refusals; `skipped` entries
  and the `cut` flag past 200), `mergeMaterials`, and the saved table over the `Storage` callback
  (`savedMaterials`, `saveMaterial` with the rename's `oldName`, `saveMaterials`, `removeMaterial`; a broken or
  missing store is empty). `cc_part::cam_machlib` completes `cam-machlib.js` — `newMachineDef` with its `over` spread
  (`new_machine_def_over`), `EXAMPLES` (the router, the 3-axis mill and the 4-axis mill), `exportMachines`,
  `readMachines` (the same refusals and the 200-machine cap), `mergeMachines`, the saved machines over `Storage`
  (`savedMachines`, `saveMachine`, `saveMachines`, `removeMachine`), `applyMachineDef` (No machine removes `def` and
  `at`; otherwise `preset` cleared, `def` kept by value, `at` removed, `post`/`maxRpm`/`rapid`/`toolChange`/`kin`/
  `rotaryIn` filled and `tcp` false for `kin: 'none'`), `changedFromMachine` and `workOriginAt` (an axis not typed is
  null). `cc_part::cam_fixtures` adds the record and solid halves — `newFixture`, `fixtureName`, `viseAroundStock`,
  `solids`, `smallestWidth`, `fixtureMesh` (the 32-segment cylinder outline outside the circle, the four-sided box
  prism, walls and both ends outward, the turn about Z, `origin` taken off), `fixturesMesh`, `obstacles` (the work
  frame bounds), and the named fixtures over `Storage` (`starterFixtures`, `savedFixtures`, `saveFixture`,
  `deleteFixture`, `libraryFixtures`); a fixture's place is not kept (`x`, `y`, `z` set to 0 on save) and only
  entries with a name are kept. Checked against the JS under Node by `tests/asm_cam_lib_oracle.mjs` (19 FNV-1a
  hashes; 1 test in `tests/cam_lib_oracle.rs`). Spec gaps: `fixtureMesh`/`fixturesMesh` return plain number arrays
  where the JS returns `Float64Array`/`Uint32Array`; `readMaterials`/`readMachines` take any JSON string as file text
  (a Rust `Value::String` is always parsed as a file); `newFixture` with an unknown kind has no sizes where the JS
  throws a TypeError; `applyMachineDef` mutates the machine value in place; a JS plain-object lookup that accepts
  `Object.prototype` names has no counterpart here, as in the other CAM modules. Open after the six slices:
  `machineModel` and the model queries (`stockLoop`, `circum`, `arcThrough`, `snapLoop`, `chainLine`/`chainOpen`,
  `edgePrims`, `faceLoops`, `cylinderInfo`, `holes`, `edgeLoop`; they need the offsetting half of `cam-offset.js`,
  `cam-blend.js` `edgePath`, `cam-2d.js` `sheetOf` and `brep.js` `findFace`/`findEdge`), the toolpath check of
  `cam-fixtures.js` (`fixtureRefusal`, `checkFixtureMoves`, `fixtureWarnings`, `checkProgramFixtures` — it samples
  the moves of `cam-paths.js`'s `segments`), `cam-paths.js`, and the workspace panels (`Operations`, `Setup`,
  `Tools`), picking, simulation, playback and post (the UI track).


- **PartCraft sheet metal, slice PAR-007** (0.16 re-plan gap `sheet-mesh`, 1/5): the foundation of `sheet-mesh.js` in
  `cc_part::sheet_mesh` — the flat maps (`panelLocal`, `panelPoint`, `panelFlat`, `flatOf`, `linOf`, `secOf`,
  `secDirs`, `bendFlat`, `faceARadius`), the small geometry (`signedArea`, `ccw`, `clipLoops`, `clipKeep`,
  `areaOfLoop`, `areaOf`, `nearLoops`, `rect`), the section polygons (`cutSection`, `sectionPoly`, `segCount`), the
  sheet state (`newState`, `stateFor`, `edit` with `Edit::add`/`Edit::note`, `store`, `allowance`) with the
  `sheetmetal.js` helpers they call (`sheetOf`, `ownBendOf`, `bendAllowance`, `outsideSetback`, `bendOf`), the edge
  finders (`sizeOf`, `panelAt`, `straightEdge`, `arcEdge`) and the constants (`RMIN`, `DEG`, `minGap`,
  `LIMITS_LENGTH_MIN`, `SHEET_STARTS`). The sheet state stays a part value (`{ baseId, kind, t, r, k, table, pieces,
  flanges, notes }`), as in the JS; `B` (the body's named faces and edges) is read from a value with `faces`/`edges`
  (meshfaces.js's records as JSON) until the kernel stores them there. Checked against the JS under Node by
  `tests/asm_sheet_mesh_oracle.mjs` (12 FNV-1a hashes; 1 test in `tests/sheet_mesh_oracle.rs`; the inner helpers are
  reached through a temporary copy of the module with one capture hook, removed at once). Spec gaps: `stateFor` keys
  `ctx.sheetmetal` by string feature ids (the schema's ids are strings); a JS `null` figure in a bend's own `k`/`ba`
  is 0 in arithmetic (`num_js`); a JS TypeError from a malformed piece/face value is not reproduced (the value's
  missing numbers read as NaN). Open for slices 2/5..5/5: the solid builders (`prism`, `sweep`, `miterSolid`, `attach`,
  `outlineLeg`, `attachArc`, `relief`, `offsetRun`, `needBody`, `pickedEdge` with brep.js `findEdge` and
  `describeName`), the thirteen installers of `installSheetMesh` (`sheetbase`, `sheetflange`, `sheetcontour`,
  `sheetmiter`, `sheethem`, `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetjoin`, `sheetrip`,
  `sheetform`, `sheetconvert`), the rest of `sheetmetal.js` (`lineChain`, `bentProfile`, `flangeLengthTo`,
  `upToLength`, `segmentPlan`, `segmentReliefs`, the remaining `readSheet` types), and wiring the features into
  `kernel.rs` (`build_feature`), `part.rs` `TYPES` and `readers.rs` (`is_sheet_type`, `read_sheet`).

- **PartCraft sheet metal, slice PAR-008** (0.16 re-plan gap `sheet-mesh`, 2/5): the solid builders of `sheet-mesh.js`
  in `cc_part::sheet_mesh` — `prism`, `sweep` (a section through whole-numbered stations, its vertices moved by
  `Manifold.warp`), `miterSolid` (the mitred strip's solid and bounds), `attach` (one bend and its leg from a straight
  edge, with `Edit::amend` for the JS's in-place `bend.shaped`), `outlineLeg` (the leg as a sketch's outline and
  holes), `attachArc` (a bend and leg along a circular edge, a full circle in two halves), `relief`, `offsetRun`,
  `needBody`, `miter_of` and `pickedEdge` with brep.js `findEdge` (lineage.js `lineScore`/`edgeScore`, the `alt` keys
  from a Merge faces) and `describeName`. New `cc_part::lineage` ports `lineScore`, `edgeScore` and `edgeLines`;
  `meshfaces` records carry `was` (from a surface's `was`), `line`, `lines` and `alt`, filled by `named_faces` as
  meshfaces.js fills them (`line` stays empty until `setLines` lands). `cc-manifold` gains `Manifold::warp` (impl.cpp
  `Impl::Warp`: the same topology with every vertex position mapped in 64-bit, normals and coplanar groups
  recomputed, epsilon and the collider refitted; a non-finite position is `NonFiniteVertex`). That clears the warp
  blocker recorded for `taperSolid`; the tapered extrude itself is still refused (its own slice). Checked against the
  JS under Node by `tests/asm_sheet_mesh_solids_oracle.mjs` (13 FNV-1a hashes, run against manifold-3d 3.5.4; 1 test
  in `tests/sheet_mesh_solids_oracle.rs`; 2 unit tests in `lineage.rs`; the slice 1 test still passes). Spec gaps: JS
  `miterSolid(…, null)` throws a TypeError on `miter[k]` and is not reproduced (the Rust takes an optional mitre; the
  callers only pass an array); an edge reference carrying `lines` matches only records whose lines are known (as in
  the JS before `setLines` gives them); a JS `undefined` property dropped from a piece (a missing feature name) is left
  out the same way. Open for slices 3/5..5/5: the thirteen installers of `installSheetMesh` (`sheetbase`,
  `sheetflange`, `sheetcontour`, `sheetmiter`, `sheethem`, `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`,
  `sheetjoin`, `sheetrip`, `sheetform`, `sheetconvert`), the rest of `sheetmetal.js` (`lineChain`, `bentProfile`,
  `flangeLengthTo`, `upToLength`, `segmentPlan`, `segmentReliefs`, the remaining `readSheet` types), wiring the
  features into `kernel.rs` (`build_feature`), `part.rs` `TYPES` and `readers.rs` (`is_sheet_type`, `read_sheet`), and
  the rest of lineage.js (`setLines`/`orderOf`/`place` and the `order` argument of `namedFaces`).

- **PartCraft sheet metal, slice PAR-009** (0.16 re-plan gap `sheet-mesh`, 3/5): the rest of `sheetmetal.js` in a new
  `cc_part::sheetmetal` — the type tables (`SHEET_TYPE_LIST`, `SHEET_BASE`, `SHEET_EXACT_ONLY`, `HEMS`, `CORNERS`,
  `SEGMENTS_MAX`, `SEAMS`, `SEAM_RELIEFS`, `TABLE_KINDS`, `TABLE_MAX_ROWS`, `RELIEFS`, `UNFOLDS`), `limit` for
  `LIMITS`, `sheet_defaults` (all thirteen `SHEET_DEFAULTS`), the predicates (`usesFlangeSegments`, `usesRebend`,
  `usesSlitRelief`, `usesFlangeProfile`, `usesSheetOwnBend`, `usesFlangeUpTo`, `usesSheetForm`, `usesSheetJoin`,
  `usesSheetMetal`, `usesSheetNewer`), the segment plan and reliefs (`segmentPlan`, `segmentReliefs`, `freeSegment`),
  `flangeLengthTo` and `upToLength`, the bend order (`cleanBendOrder`, `bendIds`, `orderBends`, `moveBend`, `bendNote`,
  `bendTableCsv`), the bend tables (`cleanTable`, `parseTableText`, `tableText`), `lineChain`, `bentProfile` (with
  `arcSeg`) and `flatOfProfile`; a new `cc_part::sheet_form` ports the data and the reader's number checks of
  `sheet-form.js` (`FORM_SHAPES`, `TURNS`, `OWN_POINTS`, `DRAW`, `slitWidth`, `LEAN`, `FORM_MAX`, `formDefaults`,
  `ownLoopsOk`, `formNumbersOk`). Wiring: `readers.rs` `read_sheet` now reads all thirteen sheet types (with
  `lostPoint`, the `segments`, `unfold`, `upTo`, `bendR`/`bends` and `sheetform`'s `own`/`knockout` cases) and
  `sheet_deps` follows `sheetDeps` (edge faces, face name, profile, the point a flange ends at, corner flanges);
  `is_sheet_type` is the thirteen types (and the prototype names, as `SHEET_LABELS[type]` is); `part.rs` `TYPES` lists
  all thirteen in `FEATURE_LABELS` order, `base_name` gives their `SHEET_BASE` names and `defaults` returns
  `SHEET_DEFAULTS`; `params_part.rs` registers the remaining sheet parameter fields (sheetflange `upOffset`/`ownK`/
  `ownBa` and the `!segments` whens, and the sheetmiter, sheethem, sheetjog, sheetbend, sheetcorner, sheetconvert,
  sheetseam, sheetjoin and sheetrip fields). Checked against the JS under Node by `tests/asm_sheetmetal_oracle.mjs`
  (16 FNV-1a hashes; 1 test in `tests/sheetmetal_oracle.rs`; 3 unit tests in `sheetmetal.rs` and 1 in `sheet_form.rs`).
  Spec gaps: `segment_reliefs` with an empty order returns no cuts (the JS throws on `segments[order[0]]`); a bend
  whose `id` is `null` is keyed by `String(null)` (as the JS `Map` keys it); the `readSheet` calls `R.edgeRef`/
  `faceRef`/`pointRef` are the crate's `readers` readers; until the installers land, a sheet feature that reaches
  `kernel.rs::build_feature` is not built (sheetbase and sheetflange are still in `exact_only`, so they are skipped
  with `kernel.feature.not_built`; the other eleven fail the build with the default arm). Open for slices 4/5..5/5:
  the thirteen installers of `installSheetMesh` (`sheetbase`, `sheetflange`, `sheetcontour`, `sheetmiter`, `sheethem`,
  `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetjoin`, `sheetrip`, `sheetform`, `sheetconvert`) with the
  remaining helpers of `sheet-mesh.js`, wiring them into `kernel.rs` (`build_feature`) and dropping the sheet types
  from `exact_only`, the rest of lineage.js (`orderOf`/`stepOf`/`place`/`before`/`setLines` and the `order` argument of
  `namedFaces`) and the shape geometry of `sheet-form.js` (`simpleLoop`, `prePunch`, `formFootprint`, `formSizeProblem`,
  `formTools`).

- **PartCraft sheet metal, slice PAR-010** (0.16 re-plan gap `sheet-mesh`, 4/5): the first four installers of
  `installSheetMesh` in `cc_part::sheet_mesh`: `sheet_base` (a closed profile through `FEATURES.extrude` with the panel
  state, or an open chain through `bentProfile` with the panels, bends, flats and the extruded solid and its
  side/start/end surfaces), `sheet_hem` (closed, open, teardrop and rolled with the gap, radius and too-long checks),
  `sheet_contour` (the folded chain along a straight edge, one bend per line, reversed to start at the end nearer the
  sketch origin, the turn and short-leg checks) and `sheet_miter` (one bend per picked edge of one face, mitred at
  shared corners, the branch/one-face/sharp checks), with `openChain`, `state_for_ctx` and the `ctx.sheetmetal` map.
  Kernel wiring: `Ctx::sheetmetal` (`OMap<Value>` in feature order), `Regen::sheetmetal` and its `to_json`,
  `build_feature` dispatching `sheetbase`/`sheethem`/`sheetcontour`/`sheetmiter`, `feat_extrude` visible to
  `sheet_mesh`, and `part.rs` `exact_only` dropping `sheetbase`; `sheetflange` stays exact-only (skipped as not
  built) and the nine other sheet types reach `build_feature` and answer the default `build_failed`.
  `meshfaces.rs` `EdgeRec` gains `pts` (a `curve` edge's facet chain, resampled to 240 past that length, JS MW.360)
  and emits it after `circ`. Checked against the JS under Node by `tests/asm_sheet_mesh_installers_oracle.mjs`
  (47 FNV-1a hashes over `tests/fixtures/sheet_mesh_installers.json`: plates with a hole, circle, reverse and a thin
  k; open-chain bases (L, Z, reverse and the short/straight errors); hems (closed, flip, open, offsets, teardrop,
  rolled and their errors); contours (chain, reversed chain, flip, four lines, bent base and their errors); miters
  (two/one/opposite/four edges, flip, bent base and their errors); a hem after a contour; rebuilt with
  `kernel::regenerate` on manifold-3d 3.5.4) and `tests/sheet_mesh_installers_oracle.rs` (2 tests; 1 unit test for
  `openChain` in `sheet_mesh.rs`). Spec gaps: JS `regenerate` defaults to the batched tool application for a feature
  with several tools (batching is not in this slice; the oracle rebuilds in JS's one-at-a-time path the Rust kernel
  implements and the hash compares rounded stats and a sorted face set, because the solid libraries order a mitred
  union's vertices and triangles and match the unnamed mitre face's surface slightly differently); a gone edge has no
  lineage `lost` entry yet and `faces`/`edges` have no lineage `line`/`lines` names yet. Open for slice 5/5: the nine
  remaining installers (`sheetflange` with `upPoint`/`legLength`/`legAt`/`profiled`/`segmented` and `sheet-profile.js`
  `flangeOutline`, `sheetjoin`, `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetrip`, `sheetform`,
  `sheetconvert`) with the remaining helpers of `sheet-mesh.js`, the rest of lineage.js
  (`orderOf`/`stepOf`/`place`/`before`/`setLines` and the `order` argument of `namedFaces`) and the shape geometry of
  `sheet-form.js` (`simpleLoop`, `prePunch`, `formFootprint`, `formSizeProblem`, `formTools`).

- **PartCraft sheet metal, slice PAR-011** (0.16 re-plan gap `sheet-mesh`, 5/5 — partial; what remains is listed
  here): the edge flange on the mesh kernel and the lineage/meshface groundwork it showed up. `cc_part::sheet_mesh`:
  `sheet_flange` with its curved-edge path (`arc_edge` + `attach_arc`, `leg_at`, Up to through a point), its
  straight-edge path (offsets, `rect` bend reliefs and their tools, `up_point`/`leg_length`/`up_to_length`, `info` on
  the result), `profiled` (the leg as `sheet-profile.js` `flangeOutline`: outline and holes, the side on the bend line,
  side coverage, self-crossings, holes touching or meeting, below Y = 0 and past-the-edge checks, `curves` for
  `outlineLeg`), `segmented` (`segment_plan`/`segment_reliefs`, the allowance-angles check, per-segment tag and name,
  `slitEnds`), `st.flanges` and `bend.slitEnds` in the stored sheet state, `sheetflange` out of `part.rs` `exact_only`,
  and `cc_part::sheet_profile` (`flange_outline`). Kernel: `Out.info` (a feature's `info` in its rebuild result, as JS
  `results.get(id).info`), `kernel::resolve_point` (`pointOf`), and `part::build_deps` (0.14 MW.137: a flange's Up to
  point is not a build dependency, so a missing sketch leaves the last typed length and its warning instead of a skip)
  used for the rebuild's blocked check. lineage.js: `order_of`/`step_of`/`place`/`before`/`set_lines` in
  `cc_part::lineage`, `order` passed to `namedFaces`, and `meshfaces` `Surf` `join`/`split`/`noSpread` with the
  0.15 ORS4.27 joined surfaces, the 0.15 MW.896 same-name touching planes merged into one face, and `face.split`.
  Checked against the JS under Node (`tests/asm_sheet_mesh_installers_oracle.mjs`, now 78 FNV-1a hashes over
  `tests/fixtures/sheet_mesh_installers.json`; `tests/sheet_mesh_installers_oracle.rs`): 31 new cases for the edge
  flange (straight, flip, 45°, offsets with rect/slit/none relief, too-large offsets, no/gone edge, Up to a point, its
  offset and a point behind the bend, Up to a lost sketch/point and a sketch point, the bottom edge; profiled with a
  hole, a relief, segments, an open/below outline and segments together; segmented with two angles, a slit and its
  overlap/angles errors; the arc edge with its offsets/profile/segments errors; and a flange on a bent sheet). The
  arc case (`flange_arc`) is a `loose` case: its two-sweep union is triangulated differently by manifold-3d and
  cc-manifold (same volume, area, bbox, faces and state), so its hash compares those and the face-name set rather than
  the triangle and face-piece counts. Spec gaps: JS `regenerate` defaults to batching (not ported); the flat's use of
  a flange's `unfold` (`ownK`/`ownBa`) is sheet-unfold.js; a gone edge has no lineage `lost` entry; the lineage
  stored-reference helpers (`restoreLines`/`checkRefs`/`walkRefs`/`isEdgeRef`/`isFaceRef`/`applyStamps`/`lostRefs`/
  `rePicked`/`usesLineage`) are not ported yet. Open for a later slice: the eight remaining installers (`sheetjoin`,
  `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetrip`, `sheetform`, `sheetconvert` — they reach
  `build_feature` and answer `build_failed`), their helpers (`sheetsBefore`, `moveFlat`, `turnOver`, `slab`, `growWall`,
  `wallOf`, `hingeOn`, `bentFrom`, `seamRelief`, `gapFor`, `keepsOne`, `stateBefore`, `ripCorner`, `ripLine`,
  `formPlaces`, `formAcross`, `nearestBend`, `trimToBend`, `lineOnPanel`, `sheetLine`, `splitBend`, `solidFaces`,
  `convertSolid`, `collar`) with `sheet-join.js` and `sheet-rebend.js`, the shape geometry of `sheet-form.js`
  (`simpleLoop`, `prePunch`, `formFootprint`, `formSizeProblem`, `formTools`), `sheet-profile.js` `outlineRectangle`,
  and `cc-manifold` `CrossSection`/`Manifold` `offset`/`slice`, which `splitBend`, `ripLine` and `leanSolid` need.

- **PartCraft sheet metal, slice PAR-012** (0.16 re-plan gap `sheet-mesh`, continuation of 5/5): `cc-manifold` gains
  `CrossSection::Offset` (Clipper2's `ClipperOffset` ported in `clipper/offset.rs`: closed paths, all four joins,
  `InflatePaths` on `Paths64` at 10^precision, the finishing `Clipper64` union) and `Manifold::Slice` (face_op.cpp
  `Impl::Slice`, wrapped as the JavaScript `slice` returns it: a `CrossSection` with the Positive fill). Checked
  against the wasm under Node (`tests/offset_slice_oracle.mjs` writes `tests/offset_slice.json`; `tests/offset_slice.rs`
  runs the same inputs on cc-manifold): 13 offset cases (Round, Miter, Square, positive and negative, a ring with a
  hole, a rotated input, the default segment count; exact vertices) and 5 slices (a cube at the bottom, inside and at
  the top, a sphere, an extruded L); `Bevel` is checked by its geometry because manifold-3d's JavaScript `JoinType` has
  no `Bevel` (the wasm falls back to Square). `cc_part::sheet_join` ports sheet-join.js `joinByBend` (the section and
  turn checks, the thickness side, the tangent setback, the walls' changes, corner and tangents, the refusals
  `bad_radius`/`section`/`parallel_edges`/`thickness`/`parallel_walls`/`sides`/`touching`/`too_short`).
  `cc_part::sheet_mesh` adds `sheet_join` (`sheetjoin`: `sheets_before`, `turn_over`, `move_flat`, the trims and
  extensions and the hair of wall two, the bend from wall one's new end, wall two's flat laid against the bend,
  `info.join`) and `sheet_seam` (`sheetseam` with `slab`, `grow_wall`, `wall_of`, `hinge_on`, `bent_from`,
  `seam_relief`, `gap_for`, `info.gap`/`gapUnder`), both wired into `kernel.rs` `build_feature`. Checked against the
  JavaScript under Node (`tests/asm_sheet_mesh_installers_oracle.mjs`, now 81 FNV-1a hashes over
  `tests/fixtures/sheet_mesh_installers.json`): 3 new cases (a join of two plates turned over by the bend; a corner
  seam between two flanges of one plate; the same seam with a round relief); 2 unit tests for `joinByBend` and 3 for
  the offset. Open for a later slice: `sheetjog`, `sheetbend`, `sheetcorner`, `sheetrip`, `sheetform` and
  `sheetconvert` (they still reach `build_feature` and answer `build_failed`), with the remaining helpers (`keepsOne`,
  `stateBefore`, `ripCorner`, `ripLine`, `formPlaces`, `formAcross`, `nearestBend`, `trimToBend`, `lineOnPanel`,
  `sheetLine`, `splitBend`, `solidFaces`, `convertSolid`, `collar`), `sheet-rebend.js`, the shape geometry of
  `sheet-form.js` (`simpleLoop`, `prePunch`, `formFootprint`, `formSizeProblem`, `formTools`, `circleSegs`,
  `slitRuns`, `leanSolid`), `sheet-profile.js` `outlineRectangle`, and `Manifold::Project`. Spec gaps: the
  0.16.0-only wording keys of the join and seam errors (`sheet.join.err.*`, `sheet.seam.err.short`,
  `sheet.corner.err.trim_*`, `sheet.err.no_base`, `sheet.err.zero_line`, `sheet.line.err.*` are not all in the part's
  0.05/0.14 catalogs, so `t()` answers the key, as for the 0.16-only keys of the earlier slices); the join's `fit`
  works on the sheet state's JSON pieces and the rows of a bend table stay JSON (the JS object model).

## Against 0.15.0

The plan is [forward-port-0.15.0.md](forward-port-0.15.0.md); its "Left for later" lists what was not brought over.
What landed, and what each item leaves open:

- **Layers and properties (FP15.10-13).** LAYMCH, COPYTOLAYER, LAYDUP, CHPROP, CHANGE and MOCORO are in the engine.
  Not there: the Layers list's Move to layer dialog and object rows, the whole-group move used by add-ons, arithmetic
  and unit suffixes in CHPROP's typed lengths, and MOCORO's constraint and alignment previews.
- **US survey feet (FP15.20, FP15.23).** Kept in DXF and DWG; insert, attach and paste convert. Not there: the
  reference's location data, typed marks such as "10 US ft" and a unit setting for new drawings.
- **SCRIPT (FP15.21)** runs a `.scr` as one undo step. The SerenityOS window takes no dropped files, so a dropped `.scr` does not
  run there; use SCRIPT. As in the reference,
  a line that starts with `;` is not skipped as a comment.
- **BESTFIT (FP15.22)** fits at the command line, without the reference's table of pairs.
- **Aliases (FP15.32).** A dropped plain list is read; the alias editor has no Import or Export button.

## Against 0.14.2

The plan is [forward-port-0.14.2.md](forward-port-0.14.2.md); its "Left for later" lists what the patch changed that
was not brought over at all. What landed, and what each item leaves open:

- **Hole notes (FP142.10–15, FP142.40).** HOLENOTE, THREADNOTE, CBORENOTE, CSINKNOTE and UPDATENOTES are in the
  engine with the reference's prompts, options and printed lines, and a note follows its circle in the same undo step
  (model in `cc_cad_geom::holenote`; 13 unit tests there, the new-key test in `chamfernote`, and 21 end-to-end tests in
  `apps/cadcraft/engine/tests/fp142_u3.rs`, expected values from the reference run under Node). The four placing
  commands are in the interface's list of commands; like the reference, no ribbon tab or menu shows them, so they are
  typed. Run in a SerenityOS guest on 2026-12-13, typed: all five in the all-apps window (the counterbore and
  countersink notes with a mouse pick on the circle), HOLENOTE and THREADNOTE in the CadCraft-only window. Open:
  - **The counterbore and countersink symbols draw as an empty box** (seen in the guest, in the drawing and in the
    command line): no font in `assets/fonts/` has U+2334 or U+2335. The note's text is right; the depth symbol
    (U+21A7) comes from JetBrains Mono. A drawing can ask for words instead (the hole group's `sym` in `meta.mech`),
    which only a file can set here.
  - **After a save as DXF or DWG and a reopen, a note no longer follows its circle** (read in the code, not run): the
    writers keep a note's record and not the circle's object key, which the reference keeps (`CCKEY`). The chamfer
    notes of 0.14.0 are the same. Since FP142.15 such a note stays as it is; before, it could be moved onto another
    hole.
  - CENTERMARK and the centre marks UPDATENOTES redraws in the reference; the Mechanical page that sets the wording
    (a drawing has the defaults unless it carries `meta.mech`); the commands' help lines; wording kept per dimension
    style (looked up under "Standard": there is no current dimension style here).
  - The notes' settings through DXF and DWG have not been checked (nothing in the file crates names `meta.mech`).
  - Where the reference's UPDATENOTES, run on a layout tab, counts the model's notes and changes none, this port
    rewrites them. A settings text longer than 2,048 bytes reads as the default wording (the reference parses any
    length).
  - In the CadCraft-only window Enter on an empty line does not take a prompt's default (`Depth <0>`, the thread's
    number `<1>`): a right click does, or the value is typed. Several notes placed by one selection start at the
    same angle, so a thread note placed on circles that have a hole note is drawn over it (seen; the reference
    places them the same way).
- **UNITS (FP142.20).** After a format in feet and inches is chosen, UNITS prints the line that angles stay in
  degrees (seen in a guest in both windows). Open: AUNITS, which the line names, is not in this port.
- **Report a problem (FP142.30).** The PRO-cad1 title bar has the button before Help and Settings; it opens About,
  which holds the report form (seen in a guest). Open, as before: this build has no sender, so Send composes the
  report and says that reports are sent from the website.
- **The CadCraft-only window's words (FP142.2).** Its command line now has the words of 0.12.1, 0.14.0 and 0.14.2;
  before, a command brought forward from those releases printed its key names there. Open: those words are English
  in every language (the later files have no translation here), as in the all-apps window.
- **Typed answers in the CadCraft-only window (FP142.16).** An answer typed while a command is asking now reaches
  the command as typed (seen in a guest: CIRCLE with a typed radius of 10 draws the circle, ALL selects). Open, and
  not changed: with no command asking, a line that starts with `f`, `m`, `1`, `+` or `-` loses that character to the
  view keys (read in the code; typed in capitals, as in the guest sessions, F and M are text); the Start drawing
  panel stays over the drawing after commands are typed (seen).
- **Found while porting and not fixed**: CHAMFERNOTE puts its note on the layer the drawing keeps for leaders when it
  has one, where the reference uses the current layer; a copied object loses its key, while the chamfer note's own
  comment says a copy carries it; a typed-text prompt does not apply its `<default>` on Enter the way 0.14.2 does
  (these three read in the code, not run). About in the SerenityOS all-apps window gives the edition as "Web (in the
  browser)" (seen in a guest).

- **M.14 (in part), site progress marks (0.8 EG.39).** `cc_markup::progress` is `progress-marks.js`: `progress_from_json`
  (the array itself, `{ progress }` or CivilCraft's `state.progress`; of the first 400 entries a row needs a YYYY-MM-DD
  date and a finite pct, else it counts in `bad`; the volumes clamp to 0 unless finite and >= 0, pct to 0..100, within
  < 2; newest first), `progress_line` (the words: pct to 1 decimal under 10 else whole, the cut/fill/over-dug/
  over-filled/stockpile/dig/within parts, volumes rounded with thousands separators and " m³"; `words` overrides the
  English labels), `progress_notes` (one `note` field per survey down the left margin: x = view x0 + 24, y = y1 − 24 −
  i·step; subject `words.subject` or "Site progress"; status Open when over-cut, over-filled or stockpile > 0.5 else
  Accepted). Two tests (`tests/progress.rs`) pinned against the JS module run under node (FP14.markupcraft.8). The
  site progress import UI landed in MRK-008 (above).
- **M.14 (in part), permit review comments (0.8 round 3).** `cc_markup::permit` is `permit.js`: `parse_csv` (RFC 4180 with
  quotes, doubled quotes and line breaks inside quotes; a leading `'` before `=`, `+`, `-` or `@` dropped as the formula
  guard), `comments_from_csv` (the header names kind, where, rule, clause, required, found, source, comment and "what to
  do" as columns; kind must be fail/heads-up/question/problem and the comment non-empty, else the row counts in `bad`;
  at most 2000 rows; the sizes each field keeps) and `permit_notes` (one note per comment down the left margin: head
  "Kind: rule or where", the comment, and the citation "(clause, needs X, found Y, where)" in the text; the fix goes in
  the note's comment; the page's words override the English labels; Open). Two tests (`tests/permit.rs`) pinned against
  the JS module run under node (FP14.markupcraft.9). The permit review comments import UI landed in MRK-008 (above).
- **M.14 (in part), voice notes and decisions (0.8 EG.66).** `cc_markup::voice` is `voice.js`: `base_mime` (the MIME
  without its codec, only the four kept types), `clean_voice` (mime/data/dur bounded: base64 only, at most 700,000
  chars, dur > 0 rounded to 0.1 up to 120 s; by and the `at` ISO fallback), `clean_decision` (words required, state
  Decided/Superseded, a valid supersededBy or empty), `recording_budget` (120 s for the 24 kbit/s default),
  `voice_from_bytes` (the bytes to base64, the same cleaning, the refusal sentence), `pinned` (voice or decision
  markups, newest modified first), `pin_row` (never the audio, transcript null, the decision in full) and
  `add_decision` (a note with subject Decision, author, the decision extra, the green colour overridable, an earlier
  decision superseded, one undo step). Two tests (`tests/voice.rs`) pinned against the JS module run under node
  (FP14.markupcraft.10). The voice notes and decisions UI (the Notes tab: import a recording, the decision form, the
  list and Play) landed in MRK-008 (above).
- **M.14 (in part), review links (0.10 BK.177).** `cc_markup::review_link` is the pure part of `review-link.js`:
  `build_pack` (the issue code/date/name/purpose/signed_by clipped, the note kept as typed up to 2000, the sheets kept
  only with a name and a 64-character lowercase SHA-256; size as the JS int32), `plan_sheets` (keep / skipped with why
  type, size (> 3 MB) or count (> 20)) and `comment_notes` (comments → note fields: id `rv-` plus the lower-cased
  alnum/dash id, unknown or already-seen ids skipped — seen only against `have` as the JS does, so a repeated id
  within one batch is kept; the sheet matched by name without the file extension else the first sheet; notes stacked
  down the left edge from page height − 36 − (n mod 20)·30; the body clipped 4000, the author clipped 120 else
  "Client", the created from the comment's ms `at` else the clock, ISO without milliseconds). Two tests
  (`tests/review_link.rs`) pinned against the JS module run under node (FP14.markupcraft.11). Open: `ReviewClient`
  with its transports, `sha256Hex`, `b64`, the review UI.
- **M.8/M.14 (in part), the drawing changes list (0.8 EG.65).** `cc_markup::changes` is `changes.js`: `where_on` (the 3 × 3
  grid words), `size_words` (inches on paper and the calibrated millimetres/metres), `diff_text` (word multisets by
  normalized text), `describe_changes` (per sheet: the cluster boxes of the removed/added lines via `vecdiff::clusters`,
  each area's kind by the minChange rule, its box to 0.1, size, removed/added lengths, the markups and tasks near it,
  the words with their where, the summary; added/removed/unchanged sheets; totals; the lines) and `changes_lines`,
  `changes_text`, `changes_csv_rows`. Two tests (`tests/changes.rs`) pinned against the JS module run under node
  (FP14.markupcraft.12). The comparison UI that feeds it (`changesBetween`, List the changes, Copy and CSV) landed in
  MRK-008 (above). Open: the shared issuelog (M.8).
- **M.8/M.14 (in part), redline to revision (0.8 EG.19).** `cc_markup::redline` is `redline.js`: `build_redline` (a
  package item per markup that asks for something — skipping `foreign`/`legend`/`image`/`space`, locked and flat ones,
  with the `only: open` and `ids` filters; the sheet must be one of the given ones and the markup needs a rect or
  points; the box/points in `frac` (0–1 across the sheet view) and `pt` (0.001) bounds; the kind from the type table;
  text/comment/label/author/date, the status, the non-status replies, the task's title/assignee/due/state/link); the
  sheets used and their size/mmPerPt; `redline_file_name` (the `[^\w.-]` runs to '-', trimmed, 60 each, "markup" when
  the project is empty, "-<revision>" only when given); `clean_answers` (format `cc-redline-answers`, ids, accepted/
  rejected/done only, the clipped note/by/date; 20,000 cap) and `apply_answers` (one undo step: status Accepted/Rejected/
  Completed, the drafter's status reply when it changed, the note as a comment, an open task closed Done with how
  person unless the decision was rejected; applied/unknown/skipped). Two tests (`tests/redline.rs`) pinned against the
  JS module run under node (FP14.markupcraft.13). The redline export/answers commands and panel landed in MRK-008
  (above). Open: the shared issuelog (M.8).
- **M.14 (in part), HAZOP marks (0.8 CH.14).** `cc_markup::hazop` is `hazop-marks.js`: `markers_from_json` (the CadCraft
  P&ID add-on's `cadcraft-hazop-markers` version 1 file: format/version/nodes checked, up to 500 nodes, each box four
  finite numbers with x1 > x0 and y1 > y0 and a name; equipment/lines up to 60 strings of 40 characters; the sheet name
  and the bad count; a wrong file gives no nodes) and `hazop_markers` (a rectangle field per node: mm × 72/25.4 (× scale
  when the sheet was printed at another scale) from the lower left of the view, clamped to the view; nodes whose box
  falls outside are counted; the text "HAZOP node <id>: <name>. equipment … lines …", subject HAZOP, Open; the page's
  words override). One test (`tests/hazop.rs`) pinned against the JS module run under node (FP14.markupcraft.14).
  The HAZOP node boxes import UI landed in MRK-008 (above).
- **M.13 (in part), the shared text helpers (0.11 PERF.74).** `cc_markup::util` is the pure part of `util.js`: `esc`
  (HTML text/attributes: & < > " and ' as &#39;, null and missing as ""), `esc_xml` (XML/SVG: & < > ", no apostrophe,
  String(v) semantics), `esc_xml_clean` (the C0 controls XML 1.0 refuses dropped, tab/LF/CR kept) and `csv_cell` (one
  RFC 4180 cell; a leading = + - @ tab or CR gets a ' prefix; quoted when it holds " , CR or LF, quotes doubled). One
  test (`tests/util.rs`) pinned against the JS module run under node (FP14.markupcraft.15). Open: `uid`, `download`
  (DOM/clock) and the rest of the M.13 shell pieces.
- **M.13 (in part), the shared geometry helpers (0.10–0.11 PERF.74).** `cc_markup::geomvec` is `geom-vec.js` (dot3,
  sub3, add3, cross3, len3, dist3, scale3, lerp3, unit3 with its zero vector staying zero; dot2, sub2, add2, cross2,
  len2, dist2, scale2, mid2, unit2 with a zero vector giving [1, 0]; affine_mul of [a b c d e f] matrices) and
  `cc_markup::geom2d` is `geom2d.js` (point_in_polygon and point_in_ring — the even-odd ray cast with the half-open
  edge answers the copies had — and the shoelace signed_area/ring_area taken from point 0). Two tests
  (`tests/geom_helpers.rs`) pinned against the JS modules run under node (FP14.markupcraft.16).
- **M.13 (in part), the undo reporter (0.8 round 4, EG.77).** `cc_markup::undo_report::UndoReporter` is `undo-report.js`:
  `step_done` (the next s-id, keeping the ids beside the depth, posting `edit.done { step, label, depth, kind: "do" }`),
  `undone`/`redone` (sync the ids to the depth, post the top id with kind undo/redo), and `on_message`: `undo.probe` →
  `{ depth, step, label }` (an empty step when the depth moved under the reporter), `undo.run` → `{ ok: true }` after the
  one undo (steps on the stack, id matches, depth fell by one), `{ ok: false, why: "moved" | "failed" }` otherwise, and
  None for other messages. The callbacks (depth, post, undo_one, label) are injected. Two tests
  (`tests/undo_report.rs`). Open: the window/DOM mounting (`undo-hook.js`) and its Studio side.
- **M.14 (in part), the assistant's picture arithmetic and selectable text (MW.526, 0.7.1 71.10).** `cc_markup::picture` is
  `picture.js`: the limits (size 200–2000 default 900, margin ≤ 1000, 20 pictures, 12 MB, max scale 6), `picture_options`
  (the size/margin checks and the redline flag) and the region arithmetic (`picture_region`: the box grown by the margin
  (a quarter of the long side, at least 36), clamped to the page, at least 1 pt, the scale to maxPx and maxScale, the
  pixel size; `region_fractions`: the region as 0–1 from the lower-left). `cc_markup::textselect` is `textselect.js`:
  `words_of` (every run of non-space characters of a textsearch index, its box), `word_at` (the word under a point
  within a tolerance), `between` (the words between the nearest to two points), `in_box` (words a box touches) and
  `selection_text` (the picked words in reading order with a newline where the page had one). Two tests
  (`tests/picture_select.rs`) pinned against the JS modules run under node (FP14.markupcraft.18).
- **M.13 (in part), the shared unit table (0.7 UNITS).** `cc_markup::unittable` is the data and core of `unit-table.js`:
  the 69 units in list order (id, kind, mark, exact fraction n/d, × π, the factor, on, dec, $INSUNITS, sys, pre, bare,
  source, cs, the marks list with the sq/cu variants; the data embedded from the JS table's own JSON), `unit`,
  `units_of`, `factor`, `exact`, `convert` (same kind only; slopes through the grade; temperature with the °C/°F
  shortcut and the kelvin detour otherwise; one rounding through the fraction when pi agrees), `to_base`/`from_base`
  (H:V as the reciprocal, the pre-offset for °C/°F), `angle_to_slope`/`slope_to_angle`, `unit_of_mark` (exact mark
  first, then a case-folded lookup only when it finds one unit, a cs unit only by its exact mark: "nm" → nm, "NM" →
  nmi, "Nm" refused), `unit_name` (the page's shell.units.<id> word else the mark), `by_insunits`/`insunits_of`. Two
  tests (`tests/unittable.rs`) pinned against the JS module run under node (FP14.markupcraft.19). The parse/format half
  is in too (FP14.markupcraft.20): `read_number` ("6", "6.5", "6 1/2", "6-1/2", "1/2"), `parse` (the sign, clean text,
  the bare-number rule, feet-and-inches `12'6"`/`6"`/`12'-6 1/2"`/`3 ft 6 in`, dms, percent/H:V/V:H/rise:run/in, the
  marks via `unit_of_mark`, the negative °C/°F rule; `{ok, value, unit, amount, per}` or `{ok:false, code}`),
  `parse_to` (the value in a target unit, one rounding) and `format` (ft-in to 1/den, dms, H:V/rise:run, the unit's
  decimals, trim, mark); two tests (`tests/unittable_parse.rs`). The preferences are in too (`cc_markup::unitprefs`,
  FP14.markupcraft.21): `UnitPrefs::from_stored`/`stored` (the `cc-units` text: {v:1, on, star}; unknown ids and
  wrong-kind entries dropped; a broken entry reads as none; None when nothing is kept), `units_on` (the kind's list or
  the table's `on` units, the star always added, table order), `is_on`, `star_of`, `set_on` (the ordered list; turning
  the starred unit off un-stars it), `set_star` (a valid unit of the kind, turned on if it had been off), `reset`
  (one kind or all), `choices` (table order, on, the app's offer when given, plus kept ids; the offer's first when
  nothing fits) and `default_unit` (the star when offered, else the fallback). One test (`tests/unitprefs.rs`) pinned
  against the JS module run under node. Open: the DOM dialog (`unit-settings.js`), `onUnitsChange` and fillSelect/
  limitSelect.
- **M.13 (in part), the shared ui-util text helpers (0.11 PERF.74).** `cc_markup::uiutil` is the pure part of
  `ui-util-core.js`: `bytes` ("0 B", "1023 B", "1 KB" (n / 1024 to 0 decimals), "1.0 MB" (n / 1048576 to 1 decimal)),
  `locale_number` (Number(n).toLocaleString('en-US'): thousands separators, at most 3 decimals, trailing zeros dropped,
  "NaN") and `fmt` (a coordinate or length: |n| < 1e-10 to 0, 4 decimals, no trailing zeros, '' when not finite). One
  test (`tests/uiutil.rs`) pinned against the JS module run under node (FP14.markupcraft.22). Open: `makeEl`,
  `fillDlWith`, `frame` (DOM).
- **M.14 (in part), the report's markdown blocks (`report/md-blocks.js`).** `cc_markup::md_blocks`: `inline` (**bold**,
  *italic* / _italic_ with the `_` word rule, `code`, \ escapes), `plain_text`, and `parse_markdown` (p, h 1–4 with the
  trailing hashes stripped, hr, the pipe table with its separator row and column alignment l/c/r, ul/ol items with
  `open` continuation lines, quotes; CRLF normalised). Two tests (`tests/md_blocks.rs`) pinned against the JS module run
  under node (FP14.markupcraft.23).
- **M.14 (in part), the table sign-off (`tables/signoff.js`, 0.10 BK.62).** `cc_markup::signoff`: `fingerprint` (two
  FNV-1a 32-bit hashes of the lines as JS text: each line's key, qty, unit, waste, mat, lab, total with numbers at 12
  significant digits, plus the total; 16 hex characters), `make_signoff` (the record {format, version, by, role, at
  (ISO), total, currency, lines count, missing count, print}; "name"/"when"/"total" refusals; the words tidied),
  `clean_signoff` (an untrusted file: the format/version/16-hex print checks, the record rebuilt through make_signoff,
  the lines count kept) and `holds` (the print still matches). One test (`tests/signoff.rs`) pinned against the JS
  module run under node (FP14.markupcraft.24). Open: the sign-off UI and the tables it signs.
- **M.14 (in part), the bundle standards (`bundle/standards.js`, 0.8 DF.12b).** `cc_markup::bundle_standards`:
  `standards_summary` (the eight standard rows counted, non-empty only), `layers_for` (a layer combination's
  hidden/locked flags over the plain ones; an unknown combination noted; duplicate/blank/non-string names dropped),
  `line_types_for` (dash patterns in mm with alternating signs, 2–64 finite non-negative entries; solid skipped,
  symbol/other noted) and `pen_sets_for` (pens with integer index 1–255, #rrggbb colours lower-cased, weight 0–5). One
  test (`tests/bundle_standards.rs`) pinned against the JS module run under node (FP14.markupcraft.25).
- **M.14 (in part), what each app takes from a bundle (`bundle/plan.js`, 0.8 BIM-BUNDLE-OPEN).** `cc_markup::bundle_plan`:
  `takes` (the app → kinds table: bimcraft/supercadcraft model+dwg+pdf+standards, cadcraft dwg+standards, markupcraft
  pdf, takeoffcraft pdf+dwg, civilcraft/detailcraft model, modelcraft dwg, partcraft nothing), `files_in` (the model file
  always first (project.name or the model file's name), then each layout's pdf and dwg that the index has (number when
  truthy), then each view by extension (pdf or dwg); duplicate paths once) and `takes_for` (the files of the kinds the
  app takes, plus whether it takes standards and the manifest has any). One test (`tests/bundle_plan.rs`) pinned against
  the JS module run under node (FP14.markupcraft.26). Open: `expandBundles` (async: reads the bundle, makes Files) and
  the bundle reader itself (`bundle/read.js`).
- **M.14 (in part), the bundle reader helpers (`bundle/read.js`).** `cc_markup::bundle_read`: the Archicad project
  signature (the eight bytes "ROF FDB "), `archicad_verdict` ("project" on the signature, "renamed" on an Archicad
  extension without it, else none), `safe_entry_name` (relative, '/'-separated, at most 255 UTF-16 units, no '..' or
  '.' segment, no backslash, no NUL, no leading '/', no drive letter) and `is_bundle` (holds manifest.json); the
  bundle format/version constants. One test (`tests/bundle_read.rs`) pinned against the JS module run under node
  (FP14.markupcraft.27). The manifest cleaner is in too (FP14.markupcraft.28): `read_manifest` / `read_manifest_text` —
  the format/version/depth/model refusals (a wrong format/version, too deep, or a missing/invalid model file; the
  text size cap and the JSON parse), the checker with its notes (str with the control characters out and the number
  stringified, num ranges, bool, oneOf, colour, path via safe_entry_name, arrays with the toolong/list notes, object
  notes, strings, size) and the cleaned manifest: generator (with host), project, model, stories (integer index), views
  (required name; id fallback view-N; path strings; kind; integer story; scale; the style names; zoom; file),
  layouts (name; number; path; master; size; pdf; pdf_page; dwg; drawings with view/scale/x/y/w/h), masters, numbering,
  properties (groups, definitions with type/unit/values/default/description/classifications/ifc), classifications (nested
  items to depth 12), the standards (layers, layer_combinations as maps of layer state, pen_sets, line_types with the
  pattern, fills, surfaces, composites with skins, materials), the notes list, and the cross references (unknown story,
  layer combination, drawing view) with the `_i` markers dropped. Two tests (`tests/manifest.rs`) pinned against the JS
  module run under node on a rich manifest (the cleaned result, 18 notes, the six refusals). The zip index is in too
  (FP14.markupcraft.29): `cc_markup::bundle_zip::ZipIndex` — `open` (the end of central directory found from the end
  within the last 64 KiB, the entry count/offset/size checked: notzip, zip64, toomany over 20,000, broken; the
  directory entries parsed: flags/method/csize/usize/lho, directory names skipped, unsafe names to the skipped list
  (80 characters), zip64 markers again, a repeated name replacing its entry), `has`, `names`, `size` and `read`
  (missing, encrypted, toolarge over max, the local header signature, the stored and deflate-raw methods via
  miniz_oxide, the wrong method, data length != usize → broken). One test (`tests/bundle_zip.rs`) pinned against zips
  the JS module read under node (stored + deflate, the skipped unsafe name, notzip, an encrypted entry, an unknown
  method, missing/toolarge). `open_bundle` is in too (FP14.markupcraft.30): the zip index, the manifest.json text read
  (max 32 MB), `is_bundle` (nomanifest), the manifest cleaned (a refusal code when it gives one: json, format, version,
  depth, model), the model file required in the zip (nomodel with the entry), the missing list (each view's file, each
  layout's pdf and dwg that the zip lacks, once) and the skipped entries; the opened bundle carries its index for the
  later reads. One test (`tests/open_bundle.rs`) pinned against zips the JS module opened under node (the manifest,
  notes, missing, skipped; nomanifest, format, nomodel with its entry, notzip). `expand_bundles` is in too
  (FP14.markupcraft.31): a list of files { name, bytes (base64), type } in which each `.ccbundle` / `ccbundle.zip` is
  replaced by the files the app takes (kinds filtered to `prefer`, deduped by role+name keeping the earlier prefer
  kind, capped by `limit`), each with its bytes (200 MB read cap), the sanitized name and extension whose case the
  path gives, the mime by extension; plain files pass through; notes: failed (with the code), empty, bundle (n). One
  test (`tests/expand_bundles.rs`) pinned against the JS module run under node (markupcraft/bimcraft/partcraft, a
  broken bundle, the limit). Open: the UI that calls it.
- **M.14 (in part), the chunked history document (`history/chunks.js`, 0.10 PERF.21 / PERF.24).** `cc_markup::chunks`:
  `each_chunk` / `split` (the `#keys` order chunk, `k:<name>` whole values, and for a top-level array of objects with
  unique ids `o:<name>` (the id order) plus `e:<name>:<id>` per element; the `arrays` / `autoArrays` spec), the byte
  count (a string as UTF-16 × 2, `chunk_bytes`), `serialize_keys` (only the named chunks, `None` when a chunk is not in
  the state now, `k:` on a by-id array is None, unknown element ids None) and `join` (the keys in `#keys` order, whole
  chunks first, else the array rebuilt from o:/e:). One test (`tests/chunks.rs`) pinned against the JS module run under
  node. `apply` is in too (FP14.markupcraft.33): the changed chunks merged in place — the `k:` values replaced, `o:`/`e:`
  edits collected per array, a deleted `k:` removed only when no `o:` chunk remains for it, each edited array rebuilt
  from its `o:` order with the unchanged elements kept from the state and new ones from `all`, the `#keys` order
  restored at the end; it takes set/del/all and the spec. `ChunkHistory` is in (FP14.markupcraft.34): `new` (spec,
  limit, maxBytes, minSteps), `reset` (the baseline), `epoch`, `bytes`, `can_undo`/`can_redo`/`chunk_count`, `diff`
  (the changed chunks, with the keys hint), `commit` (a step of before/after chunk strings shared with the table, bytes
  counted; the keys hint and `verify` the missed keys; trims the oldest past limit/maxBytes), `undo`/`redo` (only the
  changed chunks put back), `rollback` (a half-made edit back to the table), `set_extra`/`extra_keys` (the `x:` chunks
  outside undo), and the journal side: `take_all`/`commit_all`, `take_dirty`/`commit_dirty` (rev-guarded so a failed
  write loses nothing). `amend` (a typed value on top of a drag: still one step), `begin`/`sync` (an open step filled
  by what changed, closed by `close`; the counted-bytes bookkeeping), `capture`/`restore` (the record for an app with
  its own stacks) are in too (FP14.markupcraft.35). Two tests (`tests/history.rs`) pinned against the JS module run
  under node. The journal's pure side is in (FP14.markupcraft.36): `cc_markup::journal` — `base(h, meta)` (kind "chunks",
  v 1, the chunk pairs, the bytes, the rev to commit), `delta(h, meta)` (kind "chunks-delta", v 1, set pairs, del keys,
  the bytes, None when nothing changed), `commit_base`/`commit_delta`, `fold_chunks(base, deltas)` (a base and its
  deltas folded, "Not a chunk copy." / "Not a chunk change."), `recover_extras(rec)` (the x: chunks) and
  `recover_state(rec, spec)` (the joined state). One test (`tests/journal.rs`) pinned against the JS module run under
  node. The session-tag ids are in (FP14.markupcraft.37): `cc_markup::ids` — `id_number`/`max_of`/`tag_of`, `random_tag`
  (a tag not in use, up to 1000 draws, "no free id tag"), `open_block` (a session's tag from the file's counter and
  numbers, a block kept per holder/key), `next_number` (past the end of a tag's numbers or past 2^53 → a new tag),
  `take_number` (the state's `seq`), `saved_counter` (the file's own counter while nothing was handed out),
  `drop_blocks`/`block_of_key`, `id_numbers` (string ids like m42, plus numeric ids when asked, skipping `points`), and
  `narrow_ids` (the old-version save: the big ids renumbered from the lowest free number above the limit in order, every
  10–16-digit run in strings rewritten, numeric ids when asked, the map and floor, the "do not fit below N" error). One
  test (`tests/ids.rs`) pinned against the JS module run under node. Open: `objectJournal` / `followJournal` (async
  get/identity closures and the app's hooks), `ifc-journal` and the shared history index.
- **M.14 (in part), the one table layout engine (`tables/table.js`, 0.10 BK.149/BK.142/BK.39/BK.61).**
  `cc_markup::tables`: the constants (kinds, sums, totals, cases, groups, limits), `clean_layout` / `clean_standard`
  (unknown fields dropped, tidy labels, titles, headings, groupBy null/''), `with_standard` (groupBy from a column's
  role, totals, title, headings case; `from`), `heading_case` (asis/upper/title), `fill_title` ({name} vars, unknown
  kept, spaces collapsed), `apply_layout` (columns/grouping with the order rank and natural sort, group lines, rows
  with cells/vals/ids/cellIds, the subtotal/grand/source total lines with the summed kinds and the `sum:false` opt-out,
  the Total/Subtotal/no-group labels, the title vars), `figure_ids`, `to_matrix` / `to_csv` / `to_tsv` (tabs and line
  breaks inside a cell to spaces), `to_sheet` (head/rows with the bold/head/int/qty styles, the converted numbers, the
  widths, the note rows, freeze 1) and `elements_sheet`. One test (`tests/tables.rs`) pinned against the JS module run
  under node on a 4-row grouped table with subtotals and a grand total (the laid result, the figure ids, the matrix,
  the TSV, the sheet, the elements sheet, the plain layout and the clean-up edge cases).
- **M.14 (in part), the shared workbook writer (`tables/xlsx.js`, 0.10 BK.39).** `cc_markup::xlsx` is now the 0.10 shared
  writer (it replaced the 0.4 K6 copy): the 12 STYLE keys (typed 10, typedHead 11), `styles_xml(currency)` (the money
  formats carry the currency), `looks_like_formula` and the quotePrefix rule for text that would be taken for a formula
  when it has no style of its own (or `typedHead` when head), `filter_range` + the `<autoFilter>` and the
  `_xlnm._FilterDatabase` defined names, the creator/currency/created/stamp options (`write_xlsx_shared`), `calcPr` only
  when a sheet has a formula, and the zip dated 1980-01-01 when no stamp is given. The app's door
  `write_xlsx(sheets, title, compress, now_ms, zone)` keeps its signature and uses creator 'CadCraft', currency '$',
  the workbook and zip dated now. One test (`tests/xlsx_shared.rs`) pinned to the JS module's exact bytes (compress
  off, TZ=UTC), the STYLE table, the formula-looking text cases, the sheet names, the refs and the filter range.
- **Pen markup cleaning (`pen-clean.js`, 0.8 EG.55), done.** `cc_markup::pen_clean`: `fields_for(entity)` — line →
  `{type:"line", pts:[[x1,y1],[x2,y2]]}`, circle → `{type:"ellipse", rect:[cx-r,cy-r,cx+r,cy+r]}`, arc → three points
  at a0, a0+sweep/2, a1 across its (positive) sweep, a level closed 4-gon → `{type:"rect", rect:[x0,y0,x1,y1]}`, else
  polygon (closed) / polyline (open) when enough points — and `clean_pens(markups, opts)` → `{changes:[{id, add, kind,
  joined}], skipped}`: pens only (not locked, ≥2 points), grouped by sheet (the `Map` order) and run through
  `sketch::clean_sketch` with no drawing corners; a stroke the cleaner dropped, or an entity with no markup form, is
  counted in `skipped`. 1 test (`tests/pen_clean.rs`) pinned against the JS module run under node (a mixed list across
  two sheets: line, circle, polyline with a join, rectangle, arc, locked pen, non-pen, one-point scribble; eight
  fields_for cases; the empty list).

- **Pen sketch cleaning (`stroke-clean.js`, sketch.js, 0.8 round 2 EG.55), in part.** `cc_markup::sketch`:
  `fit_circle` (Kåsa least squares → {cx, cy, r, rms}), `clean_stroke(points, opts)` → { kind, entity, score } | null
  (the DEFAULTS orthoDeg 8/rightDeg 12/tolFrac 0.03/closeFrac 0.18; thin, the length/gap guards; the nearly-straight line
  with level/plumb squaring inside orthoDeg; the circle check (rms/r < 0.07) with the sweep (closed and > 0.85 TAU →
  circle, open 0.45..0.85 TAU → arc with the normalised a0/a1 order); the Douglas–Peucker sides with square_angle, the
  rectangle rule and right angles against the first side; rect/poly/line scores) and `clean_sketch(strokes, targets,
  opts)` → { adds, report: [{kind, score, joined}], tol } (ends pulled to the nearest other corner within tol, the
  drawing's own corners passed as `targets` — the host gathers the newest visible, editable objects). 1 test
  (`tests/sketch.rs`) pinned against the JS module run under node (line, tilted line squared and with orthoDeg 0,
  vertical line, circle, arc, rect, polyline, degenerate strokes, fitCircle, cleanSketch joining two strokes / to targets / with a
  wider tol). Open: `apply_sketch` (the app's one-undo-step add loop).

- **lencalc (0.6 DF.3, shared `lib/lencalc`), done.** `cc_markup::lencalc` is the canonical `lencalc.js`: `calc(src, atom,
  opt)` → { ok, value, unit, plain } | { ok: false, code, pos, text } (the expression grammar, unary signs, mixed
  lengths via the host's atom reader, optional name lookup with the name/broken codes and a leading "=", plain
  numbers scaled by `plain`, the maxLength/maxDepth/plain limits), `names_in`, `has_arithmetic` and the codes
  (char, end, paren, extra, length, divide, deep, long, area, ratio, function, number). 3 tests (`tests/lencalc.rs`)
  pinned against the JS module run under node (mixed lengths, units/operators, error codes and positions, name
  lookup, namesIn, hasArithmetic).

- **M.11, My objects folders (`myobjects/folders.js`), in part.** `cc_markup::myobj_folders`: DEPTH 4 / PART 40;
  `clean_path` ("Kitchen / Sinks/" → "Kitchen/Sinks", null when > 4 levels or a part > 40 code points, "" top);
  base_name/parent_of/join/depth_of/within; `clean_name` (no "/", ≤ 40); `folder_paths(cards, empties)` (each path with
  its ancestors, sorted by name — base case-folded order in place of localeCompare); `build_tree` → the root node
  {path, name, children, objects} with children and objects sorted by name, cards in their folder or at the root when
  the folder is not a node; `objects_in` (the folder and inside); `plan_move_object` ({changes} or {error folder}, a
  same-folder move empty); `plan_move_folder` (both paths cleaned else folder, equal → changes [] with the empties, into
  itself → inside, target exists → exists, too deep → deep, the changes and the re-rooted empties; the JS map function is
  not JSON and is not carried); `plan_drop_folder` (into + the folder's base name, null path → top); `plan_remove_folder`
  (objects go up to the parent, nested folders move up a level, the removed empty filtered out, errors folder);
  `search` (every word in name/maker/model/category/folder, "" → empty); `still_empty`. 1 test
  (`tests/myobj_folders.rs`) pinned against the JS module run under node (10 cleanPath, base/parent/join/depth/within,
  7 cleanName, folderPaths, buildTree, objectsIn, 7 move-object plans, 8 move-folder plans, 3 drop-folder, 4
  remove-folder, 7 searches, 2 stillEmpty).

- **M.14/input, the mouse profile (`input-mouse.js`), done.** `cc_markup::input_mouse::InputMouse` (the JS module state as a
  value): mouse() defaults {wheel 1, zoomSpeed 1, pan2d ['middle','right'], orbit3d null}; set_mouse replaces and notifies
  the listeners; on_mouse calls now and returns a handle, off_mouse removes it; wheel_factor = wheel·zoomSpeed;
  pan_button(b) checks NAME[b] in pan2d (out-of-range false); set_drag_select/drag_select; action_3d(b) = null when
  orbit3d is null, else orbit3d[NAME[b]] or 'none'. 1 test (`tests/input_mouse.rs`) pinned against the JS module run under
  node (defaults, subscriber called now and on setMouse, not after unsubscribe, dragSelect, action3d ×4).

- **M.14/input, the trackpad wheel pad (`wheel-pad.js`), done.** `cc_markup::wheel_pad::PadDetector` (until; is_swipe):
  ctrlKey or a deltaMode that is not 0 (a missing one too) → false; a mouse-wheel step (dx 0 and either a finite non-zero
  wheelDeltaY multiple of 120, or an integer |dy| ≥ 50) → false; anything else with a sideways part, a fractional dy or
  |dy| < 50 → a swipe (until = timeStamp + 400); an integer |dy| ≥ 50 without the step conditions → false, until
  unchanged. 1 test (`tests/wheel_pad.rs`) pinned against the JS module run under node (14 wheel-event cases + until).

- **M.14, the PDF font faces (`font-faces.js`), done.** `cc_markup::font_faces`: FACES (helv/times/courier), `clean_face`
  ('times'/'courier' else 'helv'), `base_font` (Helvetica/Times/Courier × regular/bold/italic/bold-italic PostScript
  names), `font_key` (F<face>b/i), `da_name` (Helv/TiRo/Cour forms), CSS_FAMILY (3), the four Times WinAnsi width tables
  (225 entries each as in the JS) and `byte_advance` (Courier 600; Times by style, 0 → 500; out of range → 500). 1 test
  (`tests/font_faces.rs`) pinned against the JS module run under node (FACES, cleanFace ×7, the 3 CSS families,
  baseFont/fontKey/daName ×16 each, byteAdvance ×10).

- **M.8, the issue panel host (`issuelog/host.js`) + the model half of `issues-markup.js`, done.** `cc_markup::issuelog_host`:
  `sheet_id` (the history's id alphabet, others '_', 80); `FileHost { t, app, read, write, sheets, can_issue, own, stage }`:
  `get` (cleanHistory(read()), and with an `own` history the merge union without `added`), `set` (cleans, drops the app's own
  issue ids, calls write with the label), `changes` (changesSince the issue on the app's sheets, null when unknown), `issue`
  (sheets filtered by spec.sheetIds, planIssue with the app + stage, addIssue, set with the `issues.undo.issue` label);
  `markup_sheets` (id from the key via sheet_id, number/title, hash = sheet_print({sheet: sheetNo||title}, markup ids +
  ':' + modified||created)); `mark_records` (a cloud/cloudrect as 'cloud' else 'markup', existing record by target keeps
  id/ref/status, title = text||label||typeName(type) sliced to 200, sheets = [sheetLabel(sheet)] when non-empty, rev = the
  issue's code, app 'markupcraft', target, at). 1 test (`tests/issuelog_host.rs`) pinned against the JS modules run under
  node with Date stubbed (sheetId ×5, host1 get/sheets/changes ×2/issue/get2/written, host2 with own get/set/written/get/
  issue/written, markupSheets ×3 sheets, markRecords ×3). Open: `issuelog/panel.js` (the DOM panel), `mountMarkupIssues`,
  and the rest of the UI glue.

- **M.8, the one issue history (`issuelog/history.js`), done.** `cc_markup::issuelog`: FORMAT/VERSION/PURPOSES/RECORD_KINDS/
  RECORD_STATES/REF_PREFIX/LIMITS (500/2000/5000/60000/2000/500); `next_rev` (letters without I,O, AA after Z, numbered
  revisions count up with the same digit width), `text_print` (FNV-1a 32 over UTF-16 units, base 36), `sheet_print`
  (`text_print(stable(sheet) + "|" + sorted parts)`, stable = JSON with sorted keys), `element_print` (p from stable props,
  g from the shape with numbers to 6 significant digits); `clean_record`, `clean_history` (dedup by id, limits, the field
  cleaning: control chars out, dates YYYY-MM-DD, ids, lists, scope, file with the 64-hex sha); `last_issue_of` (with a
  `before` issue), `sheet_rev`, `next_code`; `plan_issue` (first/revised/unchanged against each sheet's last issue,
  the generated id from textPrint); `add_issue` (replaces the same id, keeps the last 500), `remove_issue` (records stay,
  unattached); `pack_prints`/`unpack_prints` (classes|storeys|guid p g c s;…), `compare_prints` (added/removed/changed/
  same); `changes_since` (per sheet: removed/same/changed with why sheet|elements — the def pair when both have one,
  the scope-filtered element adds/removes/changes, the added sheets, counts); `next_ref` (kind prefix, next number at
  three digits), `put_record` (replace or append, keeps the last 5000), `drop_record`, `records_for` (issue/sheet/kind +
  extra); `changelog` (issue rows with first/revised/unchanged counts and the records count, the sheet × issue revs
  table sorted naturally by number then id, records with their issueCode); `changelog_table` (words' defaults, "B"/"(A)"/""
  cells), `changelog_csv` (issue rows, blank, table, blank, records; the formula-quote guard), `changelog_markdown`;
  `history_json` (indent 1, prints when non-empty), `read_history_json` (size 64 MB, json, format, newer, prints kept
  when valid ids and strings); `merge_history` (issues by id + date sort of the fresh ones, records by id with the newer
  `at`, added counts); `from_sheet_issues` (groups by date|note, the highest rev as the code, P1/03 numbering kept,
  first/revised per sheet id, titles map). 1 test (`tests/issuelog.rs`) pinned against the JS module run under node
  (constants, 15 nextRev, 5 textPrint, 4 sheetPrint, 3 elementPrint, cleanHistory, hist, lastIssueOf ×4, sheetRev,
  nextCode, planIssue, addIssue, removeIssue, packPrints/unpackPrints/comparePrints, changesSince ×2, nextRef ×4,
  putRecord ×2, dropRecord, recordsFor ×5, changelog, changelogTable, changelogCsv ×2, changelogMarkdown ×2,
  historyJson ×2, readHistoryJson ×6, mergeHistory, fromSheetIssues ×2). Deviation noted: the "numeric" localeCompare
  of sheet numbers is a natural compare (digit runs by value, case-folded letters).

- **M.14, right-to-left text (`report/bidi.js`), done.** `cc_markup::bidi` (with the `unicode-bidi` crate added to
  cc-markup): `is_rtl_code`, `joins_across`, `shape_arabic(s, o, has)` (the presentation-forms data: the sequential
  0xFE80 block for 0x621..0x64A, the special firsts, the ORS.17 additions; NEAREST fallback letters; joiner = tatweel
  and ZWJ; lam-alef ligatures 0xFEF5/7/9/B with the isolated/final choice; marks kept; before/after context; the has()
  callback keeping a plain letter or taking the nearest letter's forms and the two-form/four-form rule); `bidi_class_of`
  and `first_strong` through `unicode-bidi`'s `bidi_class`; `bidi_levels(s, dir)` and `visual_line(s, o, has)` — the
  UAX#9 levels come from `BidiInfo` (explicit controls stripped first, the base level from dir or the first strong),
  BN code points take the previous level, levels per UTF-16 unit, NSM joining the previous unit, mirroring of the odd
  levels (MIRROR2), pieces by level, the trivial early return; `reorder_by_level`; `bidi_line(pieces, measure)` — the
  file's own simplified line algorithm (chunks by class Nd/L/R/N, neutrals, level reversal, reversed clusters with
  mirroring, measure callback). 1 test (`tests/bidi.rs`) pinned against the JS module run under node (isRtlCode,
  joinsAcross, 11 shapeArabic, 24 bidiClass, 6 firstStrong, 15 bidiLevels, 4 reorderByLevel, 10 visualLine, 5 bidiLine).
  The UAX#9 levels are the crate's, not the JS file's own tables (its own `bidiClass` ranges are replaced by the
  crate's character data too).

- **M.14, Library credits (`report/credits.js`), done.** `cc_markup::credits`: LIBRARY_PSET, DXF_TAGS, MAX_SCAN_BYTES (256
  MB); `step_string` ('' → ', \X2\hhhh\X0\ UTF-16, \X\hh, \S\c + 128); `from_ifc_text` (the CadCraft_LibraryItem
  IFCPROPERTYSET lines, their IFCPROPERTYSINGLEVALUE items, the ItemUuid/ItemVersion/License/Attribution fields, the
  entries through entry()); `dxf_string` (\U+hhhh); `from_dxf_text` (each INSERT's ATTRIB tags, 2/1/3 codes, dxfString on
  the values); `from_file(name, bytes, dxf_text)` → { entries, checked } (dwg not checked; other extensions nothing and
  checked; empty/over 256 MB not checked; a binary DXF through dxf_text or not checked; IFC/DXF text decoded UTF-8);
  `merge(lists)` (by uuid@version or text:attribution, fills the empty name/license/attribution/url, sources unioned,
  sorted by line); `line`, `split` (CC0 or none = welcome); `gather({members, live, dxf_text})` (live entries take their
  app's source, binary members through dxf_text, a member's unchecked file listed unless its app has live entries);
  `wrap_text` (long words cut at the width), `credit_rows(items, wrap)` (required first, a continuation row's license
  ''), `credits_table(head, rows, h)` (the widths with 0.62·h per char + 2·pad, row height 1.9·h, header/row/vertical
  rules, the continuation rows kept in their credit's box, the text boxes centred in the row). 1 test
  (`tests/credits.rs`) pinned against the JS module run under node (stepString, fromIfcText, dxfString, fromDxfText,
  fromFile per extension incl. binary DXF through the callback, merge, line, split, wrapText, creditRows, creditsTable,
  gather). Deviation noted: merge sorts by a binary line order in place of localeCompare.

- **M.14, FreeText look (`freetext.js`, 0.7.1 71.4), done.** `cc_markup::freetext`: `comps_hex` (1/3/4 finite components →
  #rrggbb, gray/RGB/CMYK), `face_of_name` (cour|mono|consolas → courier; times|georgia|garamond|palatino|serif → times;
  helv|arial|sans|calibri|verdana|tahoma → helv, the resource names he*/ti*/co* included); `parse_da` (the first
  /Font size Tf, bold/italic from the resource name, the tokens rg/g/k after the name stripping with the numbers reset per
  operator), `parse_css` (color incl. #rgb/#rrggbb/rgb()/names, font-size pt/px/em, font-weight bold|[6-9]00, font-style,
  font-family, the font shorthand: face, italic, bold words, size), `parse_rc` (span/p/body style attributes read in the
  inner-first order, &quot;/&amp; decoded, the first source per property), `ap_text_look` (the content-stream tokenizer
  over bytes: literal/hex strings, names, arrays, dicts, ops, inline images skipped; the PDF text state: q/Q, cm/Tm
  scale via hypot, Tf size, Tr mode, rg/g/k and cs/sc/scn with the colour space count, Do into a form XObject through
  the callback; invisible text (mode 3 or 7) skipped; the first visible text returns {color, size rounded 2 dp when
  2..300}); `free_text_look({ap, rc, ds, da})` — the AP > RC > DS > DA order, defaults #000000 / 12 / bold false /
  italic false / helv. 1 test (`tests/freetext.rs`) pinned against the JS module run under node (6 compsHex, 12
  faceOfName, 8 parseDA, 8 parseCss, 5 parseRC, 14 apTextLook cases incl. forms and invisible text, 6 freeTextLook).

- **M.14, table sign-off (`tables/signoff.js`, 0.10 BK.62), done.** `cc_markup::tables_signoff`: FORMAT cc-signoff, VERSION 1;
  `fingerprint(lines, total)` — two FNV-1a 32-bit hashes (seeds 0x811c9dc5 and 0x01234567, over UTF-16 code units) of
  `JSON.stringify([[String(key ?? ''), num(qty), String(unit ?? ''), num(waste), num(mat), num(lab), num(total)] …],
  num(total)])` where num is the finite number to 12 significant digits else 0; `make_signoff({by, role, at, total,
  currency, lines, missing})` → {ok, signoff} or {ok:false, error: name|when|total}: the fields tidied (control chars →
  space, whitespace collapsed, trimmed, sliced: by 120, role 80, currency 8 UTF-16), at parsed as JS Date.parse (ISO with Z,
  an offset, or a date-only form; a zone-less date-time read as host-local through cc-clock's UTC offset) and written
  as the ISO string, total to 12 significant digits, lines = the array length, missing = max(0, round(Number(missing) ||
  0)), print = the fingerprint; `clean_signoff(raw)` (object, format, version, a 16-lowercase-hex print, make_signoff
  over the record's own fields, lines an integer in [0, 1e7) else 0, the record's print kept); `holds(signoff, lines,
  total)` (print equal to the fresh fingerprint). 1 test (`tests/tables_signoff.rs`) pinned against the JS module run
  under node (constants, 4 fingerprints, 6 makeSignoff cases incl. refusals and a -0 total, 8 cleanSignoff cases, 4
  holds). Deviation noted: a zone-less date-time depends on the host zone (the JS oracle case was dropped).

- **M.14, OCR words and page state (`ocr.js`), done.** `cc_markup::ocr`: OCR_LANGS (21 interface languages, zh-Hans/zh-Hant
  included) and OCR_CODES, OCR_DPI 300; `lang_for(locale)` (exact key, zh-TW/HK/MO → chi_tra case-insensitively, else the
  base language, else eng), `default_langs(locale)` ([lang] or [lang, "eng"]), `clean_langs` (known codes, no repeats, at
  most 3, else ["eng"]), `has_text` (some item whose str has a non-whitespace char); `ocr_scale(w, h, dpi, maxSide,
  maxPixels)` (dpi/72, min with maxSide/max(w,h,1), min with sqrt(maxPixels/max(1,w·h)), at least 0.05; defaults 300/6000/
  36e6), `media_box(bytes)` (the first /MediaBox [0 0 w h] in latin1 with the regex's whitespace and number classes),
  `ocr_matrix(vpt, picW, picH, mediaW, mediaH)` (mul(inv(vpt), [kx,0,0,-ky,0,picH])), `ocr_items(blocks, vpt, min_conf)`
  (each line's words with a non-blank text and confidence (nullish → 100) ≥ min_conf; the baseline line by its x0..x1
  when not upright else the box top+1 clamped to y1; p0/p1 through the inverse viewport; the up direction kept square to
  the baseline with the side sign; size = max(0.5, 10-pixel rise / 0.9); items {str, transform [ux·size, uy·size,
  vx·size, vy·size, p0], width = len, height = size, hasEOL on the last word, ocr true, conf nullish null}),
  `ocr_summary(items)` (words, mean of finite confs rounded or null), `ocr_state(entries)` (index, items, pdf || null,
  matrix || null, langs, words, conf), `clean_ocr_state(list, n_pages)` (first 10000 entries; integer index in range;
  items a list sliced to 50000, each with a string str ≤ 1000 UTF-16, a 6-number transform, a finite width; height a
  finite number else 0, hasEOL boolean, conf finite or null; a pdf only with a 6-number matrix and a "%PDF-" first five
  bytes and ≤ 32 MB; langs cleaned; the summary spread in; the map pairs with a later index replacing an earlier one).
  1 test (`tests/ocr.rs`) pinned against the JS module run under node (constants, 12 langFor cases, defaultLangs,
  cleanLangs, hasText, 6 ocrScale cases, 4 mediaBox byte strings, the matrix, ocrItems at minConf 0 and 85, ocrSummary,
  ocrState, cleanOcrState with bad entries and a replaced index).

- **M.14, the clause-traced report kit (`report/calc.js`), done.** `cc_markup::calc_report`: FORMAT
  'cadcraft-calc-report', VERSION 1, ENGINEER_LINE and DISCLAIMER verbatim; `meets(value, limit)` (op in <=, >=, <, > and a
  finite value, else null); `validate(r)` → { ok, errors }: format then version (a non-object gives ['no report']; arrays
  count as objects), title ≤160, engine.id ≤80 / engine.version ≤40, inputs a list with name ≤120, unit ≤20, value a
  finite number or text ≤80, equations a list with id ≤60 (duplicates named "is used twice"), text ≤400, clause ≤200,
  results a non-empty list with name ≤120, value a finite number, unit ≤20, equation naming an equation in the report,
  a present `limit` that meets val gridded (op value) and a present `pass` that agrees with its limit, revisions non-empty
  with rev ≤20, date YYYY-MM-DD, by ≤120, change ≤300; `problems_of(r)` — the results failing their limit (or pass ===
  false without a limit) as {id "report:<id or engine.id>:<equation>:<symbol>", code report.limit, severity error, msg
  {key, vars {}}, text "<name> (<symbol>) = <value> <unit> does not meet <op value> (<clause>)", about
  [{kind report, id, label}], source {kind engine, name engine.id}, req {op, value, unit} or null, found {value, unit},
  acceptable true}; `to_markdown(r)` / `to_html(r)` → the exact report text (pipes escaped in Markdown table cells, values
  to 6 significant digits, the inputs/equations/results/checks/revisions sections, the signature line and disclaimer,
  HTML-escaped), and Err "report is not valid: <errors joined by '; '>" otherwise. 1 test (`tests/calc_report.rs`) pinned
  against the JS module run under node (constants, 8 meets cases, 4 validate cases + a bad report, problems, the full
  Markdown and HTML strings, both refusal messages).

- **M.6, batch links (`batchlink.js`), in part — the engine.** `cc_markup::batchlink` (uses the `regex` crate now in
  cc-markup's deps): `shape_of` ("A-501" → {prefix "A", pattern "-ddd"}); `find_callouts(index, sheet_nos, own_no)` —
  WORDS first then SLASH (case-insensitive, ASCII word boundaries; matches converted to UTF-16 spans), the push rules
  (bad/own number skipped, an unknown number only when shaped like the set's own patterns/prefixes with a detail, no
  overlap with a taken span, `range_box`), a bubble's detail number stacked above a bare sheet-number piece (cy within
  3× the larger size, cx within 1.5×, nearest above) → detail + ref "7/A-501" + the union box; sorted by start;
  `sheet_views(index, sheet_no, view)` — horizontal text only, the detail numbers (DET_ALONE, cx ≤ 85% of the width), a
  score 3 for the sheet's own number below it (cy within 3× and cx within 2×), +1 for a wording title beside it when
  the number is large (≥ 1.3× the median), the top<3 filter, one per id (higher score/size), the clamped box (left
  x0 − 2·size, right the next view's left or 85% of the width, bottom cy − 3·size, top the view above or 2% below the
  top; at least 4·size each way), rounded to 0.01, sorted y desc then x asc; `resolve_callout(c, sheets, views_of,
  fixes)` → target/view/status (fixes as {sheetNoKey: key}; the newest matching sheet number wins); `view_key`
  ("id@x,y,..." from the rounded box); `link_view_for` ({id, box, ref collapsed ≤40}); `plan_links(rows, existing)` —
  existing by the callout centre in a link's box, then new/miss; hand (no linkView.ref) untouched; pickedView
  remembered when the status is not ok and the link's view id differs; keep/broken/keep/update by sheetNoKey and
  viewKey; `existing`/`pickedView`/`action` inserted in the JS order. Test `tests/batchlink.rs` pinned against the JS
  module run under node (shape cases; one index with 9 callouts incl. a bubble and misses; sheet_views with a score-3
  bubble and a size+title view, empty cases; 5 resolve cases incl. fixes; viewKey/linkViewFor; planLinks covering
  miss/keep/hand/update/pickedView). Open: the one-pass batch-links UI/commands and the cleanLinkView wiring.

- **M.10, PDF form fields (`forms.js`), in part — the pure helpers.** `cc_markup::forms`: `ref_id` ('12R', '12R3' — pdf.js's
  id for an object reference), `storage_value(field, widget, value)` (text → String(value ?? ''), check → !!value, radio →
  value != null && value === widget.on, dropdown/list → (value || []).slice(), button/signature → null),
  `drawn_by_us` (a check box or radio button without an appearance: the page paints it) and `clean_value(field, raw)` →
  the field's value or None (text: cut to 100000 UTF-16 units, a single line unless multiline (/[\r\n]+/ → ' '), then the
  maxLen by code point; check: truthiness; radio: null for null/'' else the option when it exists, None otherwise;
  dropdown/list: an array or [raw], the options filter unless a dropdown is editable, all when multi else the first;
  other types None). 1 test (`tests/forms.rs`) pinned against the JS module run under node. Open: `read_form`,
  `fill_form` (the appearances), `form-ui.js` and the field editing UI.

- **Problems (`problems-markupcraft.js`, the pure part), done.** `cc_markup::problems`: `page_problems(render, ocr, title_of,
  t)` — per render entry: `kind === "image"` → page.image warning with the render.image_failed message {sheet, n},
  otherwise page.draw error with render.failed {sheet, reason cut to 200}; per OCR entry: "failed" → page.ocr.failed
  warning, "empty" → page.ocr.empty note (text "<sheet>: " + the t() word); each a shared problem with code, severity,
  text, about [{kind:"sheet"}], where {space:"sheet", sheet}, source markupcraft.pages and the msg — and
  `task_problems(markups, title_of, day, t)` — one task.overdue warning per open task whose due day is before `day`,
  title = the task title / markup text / comment / id cut to 120, who = the assignee's name, "assistant", or ""; about
  the markup, source markupcraft.tasks. 1 test (`tests/problems.rs`) pinned against the JS module run under node. Open:
  `page_anchor`/`page_markers` (the on-page ⚠ adapter; needs the view bounds).

- **Bookmarks (`bookmarks.js`, the pure model), done.** `cc_markup::bookmarks`: `from_sheets(pages)` (one bookmark per
  page, plain title), `clean_bookmarks(v)` (untrusted: ≤ 2000 items per level, titles with control characters to spaces
  trimmed and cut to 200, a non-object or empty title dropped, `page` only when an integer ≥ -1 else -1, children read
  only at depth < 2 so at most 3 levels) and `count(items)` (children included). 1 test (`tests/bookmarks.rs`) pinned
  against the JS module run under node. Open: `read_outline`/`write_outline` (pdf.js / pdf-lib halves) and the
  Bookmarks panel.

- **M.7, the arc tool (0.9 FX.137), in part.** The shared `arcs/arcs.js` (cc-arcs) is `cc_markup::arcs_lib`:
  `METHODS`/`METHOD_IDS`/`roles_of` (the eleven methods incl. Continue: names, steps, prompt roles), `circle3`,
  `arc_through` (CCW from its three points), `solve(id, v, from)` for every method (SCE/CSE, SCA/CSA, SCL/CSL with the
  chord rule, SEA, SER minor/major by the sign of the radius, SED/CON from the start tangent, the error codes same/
  line/chord/angle/direction/radius/method), `pointer_value` (angle round the centre or through start/pointer/end,
  length/radius distance, direction, or the point itself), `drag`, and the point helpers (`sweep`, `start_point`,
  `end_point`, `mid_point`, `three_points`, `end_tangent`). The step machine `arc-tool.js` is `cc_markup::arc_tool`:
  `ARC_METHODS` (ten), `arc_session(method)` (role/numeric/started, point, value, pointer, back, preview → {pts} or
  {guide}, finish → {pts} or {error}; 3P stores the clicked points as they are; a full-circle sweep is "full") and
  `typed_value(role, text, cal, rot)` (degrees, direction turned by the page rotation, lengths/radii through
  `units::parse_length`, the lang-key errors). Tests: `tests/arcs_lib.rs`, `tests/arc_tool.rs` pinned against the JS
  modules run under node. Open: the arc-method box and Arc tool UI (`arc-draw-ui.js`), and the runs/areas/cut-outs
  using it.

- **M.14 (in part), the worksheet formula language (`worksheet.js`, 0.8 LA.8).** `cc_markup::worksheet` — the tokenizer
  (`tokenize`), the precedence parser `parse_expr` (operators + - * / % ^ & = <> < <= > >=, unary minus, fields by
  name or in brackets, the 16 functions; the token/expression/depth limits; the parse error messages "<code> at <pos>":
  too-long, number, unclosed-text, unclosed-field, character, expected X, too-deep, missing, function, unexpected),
  the AST (`Ast`, `ast_to_value`) and `eval_expr` (number coercion, string rendering, comparisons, `&` join, `if`, and,
  or, not, round, ceil, floor, abs, sqrt, min, max, concat, upper, lower, len, text; a cell error and a non-finite
  number as their code strings "#ERR"/"#DIV/0"; a missing field as null). One test (`tests/worksheet.rs`) pinned against
  the JS module run under node (11 ASTs, 24 evaluations and 6 parse errors). The engine is finished (FP14.markupcraft.41):
  `clean_worksheet` (the w<N> id, source against the host list, the 40 columns with label/expr/total/dec, group/filter
  only when they parse, sort inside the columns, onSheet), `run_worksheet` (filter, group lines with sorted groups and a
  subtotal per group when a total column exists, numeric-then-text sort, sum/count/avg/min/max totals, `#ERR` cells
  with listed errors, `Number(v.toFixed(dec))`), `fields_of`, `to_csv` (formula-guarded cells, \r\n rows, total label),
  `to_xlsx_sheet` (head/total styles, column widths, name rules) and `table_layout` (the ruled grid in paper mm). Test
  `tests/worksheet_engine.rs` pinned against the JS module run under node (a grouped/filtered/sorted sheet with every
  total kind, a formula error, CSV/XLSX/layout, a second sheet, the clean-up edge cases). `tables/formula.js` is in too
  (FP14.markupcraft.42): `cc_markup::tables_formula` — `clean_formulas` (untrusted: label/expr tidy, ≤12 formulas,
  unique labels (case-folded), the id or the slug with -2/-3, unit only when known, decimals 0–6, the loop check over
  the label graph with a self-naming formula kept), `names_of`, `check_formula` ({kind} from the result's power,
  {error}), `with_formulas` (the power arithmetic, a literal taking its neighbour's power, units errors, lengths raised
  to a written whole power only, round in the formula's unit, min/max pick rule, if with iftest/ifmix, chained
  formulas, bool columns as 1/0 with the yes/no words, a failing formula's word in every cell plus an error entry, the
  appended totals/totalVals) and `describe_error`. Test `tests/tables_formula.rs` pinned against the JS module run
  under node (two 12-formula runs, 25 cleaned formulas, 8 checks, 31 error descriptions). Open: the tasks/UI wiring;
  the rest of M.13 (unit-settings DOM dialog, onUnitsChange/select wiring, uid/download, makeEl/fillDlWith, undo hook
  window mounting), M.11 my-objects, M.10 PDF forms, M.12 live, M.15.

## MarkupCraft 0.14.0 (forward-port)

- **Class edits routed on arrival, done (FP14.markupcraft.211).** MkAdapter apply class/own/help routing; lib check clean.
- **Live class-op dispatch, done (FP14.markupcraft.210).** MkAdapter::apply routes cls ops to inbound_wire; lib check clean.
- **Class inbound ops, done (FP14.markupcraft.209).** apply_ops + inbound_wire; lib check clean. Open: live remote stream call.
- **Sealed class steps in the stream, done (FP14.markupcraft.208).** outbound Share wrap; lib check clean. Open: inbound ingest/apply.
- **Sealed class steps, done (FP14.markupcraft.207).** sealed_step + me/edits; lib check clean. Open: live stream/inbound.
- **Class 1 s tick gate, done (FP14.markupcraft.206).** tick_class + panel call; lib check clean.
- **Class tick helper, done (FP14.markupcraft.205).** class_tick; lib check clean. Open: timer wiring.
- **Class sealed wire helpers, done (FP14.markupcraft.204).** seal_json/open_json/seal_wire/open_wire; lib check clean. Open: live stream send.
- **Back restores own file, done (FP14.markupcraft.203).** own snapshot saved/restored; lib check clean.
- **Class Look-in applies the copy, done (FP14.markupcraft.202).** apply_copy + panel call; lib check clean. Open: Back restore.
- **Class Look-in checks the copy, done (FP14.markupcraft.201).** too-big/no-copy guards; lib check clean. Open: applying copies.
- **Presence body fields, done (FP14.markupcraft.200).** vw/cmd/sel/ld; lib check clean. Open: selection boxes/lead flag.
- **Presence with class fields, done (FP14.markupcraft.199).** sp/cur + cls/cr; lib check clean. Open: class ops/sealing.
- **Class-room keys and presence, done (FP14.markupcraft.198).** random key pair, pk/cr/presence; lib check clean. Open: sealing/send.
- **Class-room panel thumbnails, done (FP14.markupcraft.197).** PNG/JPEG thumbnails; lib check clean. Open: WebP feature.
- **Class controller test, done (FP14.markupcraft.196).** mode transitions test; 8 tests pass.
- **Class-room controller state, done (FP14.markupcraft.195).** ClassCtl transitions; lib check clean. Open: live wiring.
- **Adopt private notes UI, done (FP14.markupcraft.194).** adopt_from_host button; lib check clean.
- **File private notes, done (FP14.markupcraft.193).** in-memory host filing; lib check clean. Open: IndexedDB/browser binding.
- **Seal private notes UI, done (FP14.markupcraft.192).** pack_notes button; lib check clean. Open: filing/persistence.
- **Class-room panel model test, done (FP14.markupcraft.191).** toggle/card test; 7 tests pass.
- **Private-notes passphrase UI, done (FP14.markupcraft.190).** passphrase/remember/unlock/lock; lib check clean. Open: sealing/persistence.
- **Split-view state, done (FP14.markupcraft.189).** Split state/command; lib check clean. Open: stage painting.
- **Class-room payload builders, done (FP14.markupcraft.188).** S/B/T/H payloads; lib check clean. Open: controller.
- **Class-room panel wired, done (FP14.markupcraft.187).** live session calls panel; lib check clean.
- **Class-room panel widget, done (FP14.markupcraft.186).** egui panel/ClassAct; lib check clean. Open: live session call/controller.
- **Class-room panel view model, done (FP14.markupcraft.185).** panel words/cards; lib check clean. Open: egui panel.
- **Follow tracker test, done (FP14.markupcraft.184).** leader/follow/stop/missing-peer test; 1 test passes.
- **Issues history shell, done (FP14.markupcraft.183).** load/save shell issues; lib check clean. Open: calc/reasons shell wiring.
- **Class-room upkeep tick, done (FP14.markupcraft.182).** tick_plan/peer/welcome helpers; lib check clean. Open: timer wiring/panel.
- **Class-room presence/snapshot cadence, done (FP14.markupcraft.181).** cadence helpers; lib check clean. Open: timer wiring/panel.
- **Class-room snapshot inflate, done (FP14.markupcraft.180).** finish_snapshot; lib check clean. Open: controller/panel.
- **Class-room sealed edits, done (FP14.markupcraft.179).** SealedEdits; lib check clean. Open: controller/panel.
- **Class-room route decisions, done (FP14.markupcraft.178).** route_mode/shared helpers; lib check clean.
- **Class-room foreign routing, done (FP14.markupcraft.177).** foreign_route; lib check clean. Open: controller/panel.
- **Class-room ingest, done (FP14.markupcraft.176).** Ingest decisions; lib check clean. Open: controller/panel.
- **Class-room wrapper helpers, done (FP14.markupcraft.175).** is_own/validate_ops; lib check clean. Open: controller/panel.
- **Class-room room-key helpers, done (FP14.markupcraft.174).** hex/unhex/room_key; lib check clean.
- **Follow chip, done (FP14.markupcraft.173).** Follow/Stop chip; lib check clean.
- **Class-room roster helpers, done (FP14.markupcraft.172).** roster/counts/can_start; 6 tests pass. Open: panel/controller.
- **Live follow/stop buttons, done (FP14.markupcraft.171).** Live window buttons + LiveView follow methods; lib check clean. Open: chip.
- **Follow view/tick, done (FP14.markupcraft.170).** Markup FollowView + tick; lib check clean. Open: buttons/chip.
- **Follow tracker engine, done (FP14.markupcraft.169).** `FollowView`/`FollowTracker`; lib check clean. Open: UI view/buttons/timers.
- **Shell preserved on save, done (FP14.markupcraft.168).** `PdfFile.shell` read/passed; lib check clean. Open: shell UI wiring.
- **MarkupCraftShell persistence, done (FP14.markupcraft.167).** Info read/write; test passes. Open: UI wiring.
- **onUnitsChange propagation, done (FP14.markupcraft.166).** calibration unit fallback after Units changes; lib check clean.
- **Live people presence line, done (FP14.markupcraft.165).** people section shows person_line; lib check clean.
- **Content-clip helpers, done (FP14.markupcraft.164).** clean/paste helpers; test passes. Open: copyContent/isolateState.
- **Adopt-from-host notes, done (FP14.markupcraft.163).** `adopt_from_host`; 9 notes tests pass.
- **OCR offline extra files, done (FP14.markupcraft.162).** `offline_extra`; 3 OCR tests pass.
- **OCR language memory, done (FP14.markupcraft.161).** remembered/remember language JSON; 2 OCR tests pass.
- **Shell lesson probes, done (FP14.markupcraft.160).** first-review probes; test passes. Open: shell module mount/UI.
- **Camera marks piping, done (FP14.markupcraft.159).** `camera_marks`; lib check clean. Open: 3D view call site.
- **Camera glyph drawing, done (FP14.markupcraft.158).** `draw_cameras`; lib check clean. Open: 3D view piping.
- **Camera glyph geometry, done (FP14.markupcraft.157).** `camera_glyph`; 14 tests pass. Open: drawing glyphs in the 3D overlay.
- **Live presence overlay, done (FP14.markupcraft.156).** eased pointers + presence rows over the sheet; lib check clean.
- **Select drag shape, done (FP14.markupcraft.155).** ellipse/lasso selection; lib check clean. Open: exact geometry/fence modes.
- **Page contrast rendering, done (FP14.markupcraft.154).** CSS contrast/brightness on the page texture; lib check clean.
- **People-list who/follow words, done (FP14.markupcraft.153).** `person_who`/`person_follow_label`; 13 tests pass.
- **Paste-at setting behavior, done (FP14.markupcraft.152).** Ctrl+V respects Settings › Paste; lib check clean.
- **Form appearance refresh flag, done (FP14.markupcraft.151).** stale AP cleanup + NeedAppearances; 2 tests pass. Open: flatten.
- **Notes host store packing, done (FP14.markupcraft.150).** `pack_for_host`/`NotesHost`; 8 tests pass. Open: IndexedDB host binding/UI.
- **Forms panel editing, done (FP14.markupcraft.149).** editable field boxes + Fill; lib check clean. Open: appearance refresh/flatten.
- **Clean-pen command, done (FP14.markupcraft.148).** `markup.penclean`; lib check clean. Open: Edit menu/button wiring.
- **PDF outline/page-link writer, done (FP14.markupcraft.147).** `outline_pdf` object graph; test passes. Open: app command/page wiring.
- **Presence overlay drawing, done (FP14.markupcraft.146).** `draw_presence`; lib check clean. Open: live view call site.
- **Presence overlay geometry, done (FP14.markupcraft.145).** arrow/label/camera helpers; 12 tests pass.
- **Clean-pen model loop, done (FP14.markupcraft.144).** `Store::clean_pen_markups`; 2 tests pass. Open: Edit command/UI wiring.
- **Addon job rules, done (FP14.markupcraft.143).** progress/error/stop helpers; test passes. Open: the host worker.
- **Form fill command, done (FP14.markupcraft.142).** `markup.forms fill:NAME=VALUE`; lib check clean. Open: in-panel edit fields/appearances/flatten.
- **Form value writer, done (FP14.markupcraft.141).** fill_form writes /V by name; 2 tests pass. Open: appearances/flatten/UI edit.
- **Forms panel, done (FP14.markupcraft.140).** Read-only field list from read_form; lib check clean. Open: fill_form/editing.
- **PDF AcroForm reader, done (FP14.markupcraft.139).** `io-markup::forms_read::read_form`; test passes. Open: fill_form/form-ui.
- **threeFollow camera helpers, done (FP14.markupcraft.138).** snap/apply 3D view bodies; 11 tests pass.
- **applySketch model loop, done (FP14.markupcraft.137).** `Store::apply_sketch` one-step add; 2 sketch tests pass.
- **Pages dialog size labels, done (FP14.markupcraft.136).** `markup.pagesizes` dialog lists sizes/grouping; lib check clean.
- **Settings applied to new styles, done (FP14.markupcraft.135).** style_for mark color/weight; lib check clean. Open: contrast/page-mode wiring.
- **Settings dialog, done (FP14.markupcraft.134).** settings fields + prefs persistence; lib check clean. Open: applying those preferences to tool behavior/contrast rendering.
- **Notes panel, done (FP14.markupcraft.133).** Read-only list/Show notes/commands; lib check clean. Open: passphrase/keychain dialogs, lock/unlock, pasteboard.
- **Autosave document state, done (FP14.markupcraft.132).** `MarkupDoc`; 21 tests pass. Open: timers/model hook/page wiring.
- **writeJournal driver, done (FP14.markupcraft.131).** big-record helpers + `write_journal`; 20 tests pass.
- **Journal record bookkeeping, done (FP14.markupcraft.130).** journal records/base state helpers; 19 tests pass.
- **Author name cleaner, done (FP14.markupcraft.129).** `clean_author_name`; 2 markupsettings tests pass. Open: Settings dialog DOM.
- **Note adoption remainders, done (FP14.markupcraft.128).** `adopt_lists`; 7 tests pass. Open: Notes UI/file store.
- **Settings clean/defaults, done (FP14.markupcraft.127).** `clean_settings` + CONTRAST/WEIGHTS; test passes. Open: Settings dialog DOM.
- **Project bundle open, done (FP14.markupcraft.126).** `.ccbundle` expansion + PDF plan-set opening; lib check clean.
- **People-list row line, done (FP14.markupcraft.125).** `person_bits`/`person_line`; 10 tests pass. Open: people-list widgets.
- **Folder storage driver, done (FP14.markupcraft.124).** `folder_kv`; 18 tests pass. Open: web storage Kv/page wiring.
- **KvStore adapter, done (FP14.markupcraft.123).** `KvOp`/`Kv`/`KvStore`; 17 tests pass. Open: host Kv adapter/page wiring.
- **Autosave Store adapter, done (FP14.markupcraft.122).** `Store` trait + MemoryStore impl; 16 tests pass.
- **Follow journal, done (FP14.markupcraft.121).** `FollowJournal`; 5 journal tests pass.
- **Autosave doc rename/close, done (FP14.markupcraft.120).** `DocState::rename`/`close`; 15 tests pass.
- **Journal base-or-delta choice, done (FP14.markupcraft.119).** `journal_full`/`journal_epoch_changed`; 14 tests pass.
- **Autosave engine, done (FP14.markupcraft.118).** `autosave.rs` shared engine + PDF hooks; 13 tests pass. Open: page wiring/IndexedDB/timers.
- **Journal documents/hooks, done (FP14.markupcraft.117).** ChunkJournal/ObjectJournal + view/revive hooks; 4 tests pass.
- **History view/revive hooks, done (FP14.markupcraft.116).** `ChunkHistory` hooks threaded through chunks; 3 tests pass.
- **Chunks view/revive hooks, done (FP14.markupcraft.115).** `Hooks`/`*_with`; 3 chunks tests pass.
- **Presence overlay easing state, done (FP14.markupcraft.114).** `presence_others`/`OverlayState`; 9 tests pass. Open: overlay drawing/UI.
- **Presence overlay rows, done (FP14.markupcraft.113).** `presence_overlay`; 8 tests pass. Open: overlay drawing/UI.
- **Classroom msgpack lengths, done (FP14.markupcraft.112).** `msgpack_len` used by `ClassStore`; 5 tests pass. Spec gap closed.
- **Clean-copy note stripping, done (FP14.markupcraft.111).** `clean_copy`; 6 notes tests pass. Open: Notes UI/file store.
- **Workspace tables, done (FP14.markupcraft.110).** `workspace.rs` map/views; test passes. Open: engine/DOM mount.
- **People-list row data, done (FP14.markupcraft.109).** `person_rows`; 7 tests pass. Open: people-list widgets/presence overlay.
- **People-list ordering, done (FP14.markupcraft.108).** `live_follow::people_order`; 6 tests pass. Open: people-list/presence UI.
- **Notes visibility value, done (FP14.markupcraft.107).** `notes_shown`/`notes_shown_setting`; 5 notes tests pass. Open: Notes UI/file store.
- **Camera switch value, done (FP14.markupcraft.106).** `cameras_setting`; 5 live_presence tests pass. Open: overlay/UI.
- **Three.js camera view helpers, done (FP14.markupcraft.105).** `mat4_mul`/`three_to_screen`/`three_to_model`; 4 tests pass. Open: canvas attachment/UI.
- **Live camera marker helper, done (FP14.markupcraft.104).** `camera_mark`/`cameras_on`; 3 tests pass. Open: canvas overlay/UI.
- **Tool shortcut map, done (FP14.markupcraft.103).** `TOOL_KEYS`/`tool_for_key`; test passes. Open: keyboard handler/shell UI.
- **Scope select values, done (FP14.markupcraft.102).** `scope_value`/`set_scope`; 4 notes tests pass. Open: Notes UI/file store.
- **dl_rows helper, done (FP14.markupcraft.101).** `uiutil::dl_rows`; lib check clean (test unrun: host rustc crash).
- **Notes pack_for, done (FP14.markupcraft.100).** sealed-list helper; 3 notes tests pass. Open: Notes UI/file store.
- **Notes list/adoption helpers, done (FP14.markupcraft.99).** `notes_on_sheet`/`adopt_all`; 2 tests pass. Open: Notes UI/file store.
- **Notes packing/adoption, done (FP14.markupcraft.98).** `pack_notes`/`adopt_blob` through the keychain; test passes.
  Open: Notes tab/pasteboard UI and host file store.
- **Note/private scope, done (FP14.markupcraft.97).** `Markup::scope` with clean/parse/write and is_* helpers; test
  passes. Open: Notes tab/pasteboard UI, packing/sealing and keychain wiring.
- **Classroom crypto, done (FP14.markupcraft.96).** X25519 key pairs, HKDF pair keys and XChaCha20-Poly1305
  seal/open with PyNaCl vectors; 4 tests pass. Open: page controller/classroom UI.
- **Classroom marker bytes, done (FP14.markupcraft.95).** `marker_bytes`/`is_marker` msgpack marker; 3 tests pass.
  Open: controller/crypto wiring.
- **Assertion audience helper, done (FP14.markupcraft.94).** `assertion_audience`; 3 live_crypto tests pass. Open: live
  session and UI tick wiring.
- **uid helper, done (FP14.markupcraft.93).** `util::uid_from` UUID/base-36 join; test passes. Open: host UUID/random
  source and DOM download action.
- **Split-view state, done (FP14.markupcraft.92).** `Split` layout/active/saved with `set`/`activate`; 2 tests pass.
  Open: the stage DOM and crisp painting.
- **Assertion verification, done (FP14.markupcraft.91).** `verify_assertion` + `ASSERTION_KEYS` with Ed25519
  verification; 2 tests pass. Open: `assertion_audience`/session exporter and UI tick wiring.
- **Split-view pane seeds, done (FP14.markupcraft.90).** `viewports.rs` PRESET/seed/reseed; test passes. Open: the 2×2
  stage layout, active-pane switching and crisp painting in the view.
- **Live code/link helpers, done (FP14.markupcraft.89).** `live_crypto.rs` (`parse_code`, `new_code_from`, `room_tag`,
  base64url, link secret, `picture_matches`); test passes. Open: Ed25519 assertion checks and the SPAKE2/session layer.
- **Class-room store, done (FP14.markupcraft.88).** `ClassStore` state machine over rooms/ops/snapshots/thumbs; 2
  tests pass. Spec gap: op-size measured as JSON rather than msgpack. Open: crypto/controller/page wiring.
- **Private-notes keychain, done (FP14.markupcraft.87).** `Keychain` lifecycle over `KeyStore`/`Random` traits; 3 tests
  pass. Open: browser IndexedDB binding and notes UI.
- **Private-notes crypto, done (FP14.markupcraft.86).** PBKDF2-HMAC-SHA-256 + AES-256-GCM sealing/opening matching a
  browser-generated vector (2 tests pass). Open: keychain/IndexedDB store and UI wiring.
- **Private-notes blob helpers, done (FP14.markupcraft.85).** `private_notes.rs` base64 + `clean_blob`; test passes.
  Open: PBKDF2/AES-GCM sealing and keychain/IndexedDB.
- **Classroom wire helpers, done (FP14.markupcraft.84).** `live_classroom.rs` (constants, `room_of`, `wire_op`,
  `is_cls_op`, `check_wire_ops`, `ago_parts`); test passes. Open: crypto sealing, ClassStore and the page controller.
- **Live presence/follow pure helpers, done (FP14.markupcraft.83).** `live_presence.rs` and `live_follow.rs` with
  node-oracle tests (2 pass). Open: the DOM/canvas attach and classroom/crypto wiring.
- **Download file name, done (FP14.markupcraft.82).** `uiutil::download_name` matches the JS replacement rule; test
  passes. `download` itself remains the browser/desktop host action.
- **Reply author prompt, done (FP14.markupcraft.81).** `field_reply_offering_author`/`pending_reply` reuse the
  author dialog for record replies; lib check clean.
- **ui-util date words, done (FP14.markupcraft.80).** `uiutil::short_date`/`date_time` match the JS formatting in the
  computer's zone; `uiutil` unit test passes. Open: `download` (browser/DOM) remains host-side.
- **Settings › General › Units, done (FP14.markupcraft.79).** `markupunits.rs` (per-kind lists, switches, stars, Reset),
  `UnitPrefs` prefs persistence and `markup.units`; lib check clean. Open: the `onUnitsChange` live propagation to
  already-open unit dropdowns and the remaining shell pieces.
- **M.2 author prompt, done (FP14.markupcraft.78).** `FDialog::AuthorPrompt` / `field_new_offering_author` ask for the
  author before a new RFI, submittal or log when none is set; empty names are refused and "Not now" continues with an
  empty author.
- **Tasks UI/commands, done (FP14.markupcraft.64).** `markuptasks.rs` (Tasks tab, Check now, task dialog, sidecar
  `markup.sidecar`, CSV, `tasks_set`/`tasks_check`/`tasks_list`, auto-close on newer revision). Open: any browser-only
  worker paths.
- **Batch links, Arc tool and Issues UI, done (FP14.markupcraft.72–.74).** `markupbatch.rs`, `markuparc.rs` (the ten
  methods + typed input; its `tkarc` half is shared with TakeoffCraft's arc tool), `markupissues.rs` (panel, changes,
  records, export/import and commands). Open: the PDF shell writing for issue history; browser-only DOM pieces.
- **My objects panel/network client, done (FP14.markupcraft.76).** `markupmyobj.rs` (panel state/widgets, folders, keep,
  remove, use, token/base, desktop `HttpTransport`, `markup.myobjects` commands). Open: browser IndexedDB store and
  drag-drop.
- **Record remove confirmation and attachment picker, done (FP14.markupcraft.77).** `FDialog::RecordRemove`,
  `field_remove_ask`, `field_attach_file`, `record-attach`; open: the author prompt (`askAuthor`) and remaining M.2 UI.

- **PDF font embedding (`report/pdf-font.js`), done (FP14.markupcraft.69).** `cc_markup::pdf_font`: read_ttf (table
  checks, head/hhea/maxp/hmtx/loca/glyf, cmap 4/12, OS/2, post), FontUse, missing_glyphs, subset_ttf and font_objects;
  6 node-oracle tests, byte-exact subsets/font objects. Open: Thai font fixture for non-missing Thai mark paths; pack is a
  sync callback.
- **Document PDF (`report/doc-pdf.js`) and outline plan (`report/outline.js`), done (FP14.markupcraft.70).**
  `cc_markup::doc_pdf` (text_width, font_kinds, FONT_FILES, layout, handwritten PDF 1.4 assembly, doc_pdf_fonts with
  pdf_font/bidi) and `cc_markup::report_outline` (write_outline_plan, add_page_link); 5 node-oracle tests, byte-exact
  docPdf/docPdfFonts. Open: the pdf-lib object graph assigning outlines/link annotations into a PDF, app commands/pages
  wiring, Arabic doc_pdf_fonts fixture.

- **M.9, page sizes in the summary workbook and report, done (FP14.markupcraft.71).** `cc_markup::summary::SummaryPage` and
  `summary_sheets_with_pages` add the By-sheet Paper size column and the Page sizes worksheet; `SheetRef` carries `size`
  and `size_mm`; `cc_io_markup::summary::summary_pdf_with_pages` adds the "Page sizes: A4 × n, ..." line under the title
  block; the export builds the page rows for every open sheet with `pagesize::group_by_size` and marks odd sizes. 3 tests
  (`summary_pages.rs`, `frozen.rs`, `frozen_pdf.rs`), `cargo check -p cc-ui-egui --lib` clean. Open: the Pages dialog's
  size label.

- **Area clip helpers (`areaclip.js`), done (FP14.markupcraft.65).** `cc_markup::areaclip`: AREA_FORMAT/AREA_KEY/
  AREA_MAX_BYTES/AREA_MAX_PX/AREA_DPI/MM_PER_PT/TINTS, png_size, make_area_clip, clean_area_clip, same_image, size_mm,
  ellipse_points, shape_box, overlay_pixels, pixels_for, fit_two_points, turned_size; 9 node-oracle tests. The
  areacopy-ui.js tool and clipboard-ui.js's area paste are wired in MRK-006 (above); open: clipboard-ui.js's line-up
  with two points and image paste from the system clipboard.
- **Lasso selection core (`lasso-core.js`), done (FP14.markupcraft.66).** `cc_markup::lasso_core`: LASSO_MODES,
  next_mode, lasso_mode, thin, point_in_poly, segs_cross, lasso_select (grid index, runs_inside); 5 node-oracle tests.
  Open: draw-ui.js lasso drag/selection wiring.
- **My objects client model (`myobjects/my-objects.js`, `keep-store.js` DOM-free parts), done
  (FP14.markupcraft.67).** `cc_markup::myobj_client`: constants, is_uuid/valid_token/read_token, clean_card/clean_list,
  my_items_query, file_body/remove_path/keep_body/item_json_path, list_all_more, size_text, kept_record,
  keep_error_code, the 76 EN keys and fmt; 7 node-oracle tests. Open: IndexedDB KeepStore, the mountMyObjects panel
  and network fetch calls.
- **Field record BCF export (`bcf.js` record topics, `field-ui.js` exportBcf), done (FP14.markupcraft.68).**
  `cc_markup::bcf::RecordTopic`/`build_record_bcf` write RFI/Submittal/Daily-log topics with their facts, comments,
  viewpoint and snapshot; extensions.xsd carries the record TopicTypes and statuses; `field_export_bcf` and the
  `markup.record export:bcf` action are wired (Field tab button `rec.bcf`). 1 test (`tests/bcf_records.rs`). UI check
  pending on the host (rustc SIGSEGV/ICE).
- **Help topics (0.12.1 + 0.14.0), done (FP14.markupcraft.75).** All 61 English help topics of MarkupCraft 0.14.0 are in
  `studio/ui-egui/help/markupcraft/` and registered in `help_files.rs`; the 23 missing topics were copied unchanged
  from the 0.14.0 reference. Open: the translated help catalogs.

- **M.3, tasks: the pure model (0.8).** `cc_markup::tasks` is MarkupCraft 0.14.0's `tasks.js` so far: `clean_assignee`,
  `clean_element_state` (flat keys, short strings, numbers, booleans, null, a short list of numbers), `clean_link` (a
  region: normalised rectangle, segments to 0.1, the `at` fallback; an element: app/file/element/label/state/tol), and
  `clean_task` (every field present, the state fallback from `closed`, the closing block, a task with no title,
  assignee or link refused); `clip_segments` (Liang–Barsky), `region_snapshot` (the lines inside the rectangle grown by
  the margin, the longest kept at the 300 cap), `compare_region` (diffed with the vecdiff segments; 2 % and the
  minChange guard; the words) and `compare_element` (numbers within the tolerance, volatile keys ignored, the first
  report is a baseline when the link has no state yet, a missing element is gone, the four diffs shown); `is_task`,
  `is_overdue`, `today`. Two tests (`tests/tasks.rs`) pinned against the JS module run under node
  (FP14.markupcraft.5). The store side is in: `set_task` (a patch of title/assignee/due/state/link in one undo step;
  Done adds the closing block and a Completed status reply, going back reopens; a task with nothing in it is refused),
  `clear_task`, `adopt_baselines` (an element link's first state becomes its baseline), `close_changed` (the changed
  tasks closed with a Completed reply and the "Closed because the linked … changed." comment in one undo step) and
  `check_tasks` (the current-state callback; region links compare their segs, element links their state, a null state
  is gone, a missing thing stays open and is listed); `task_row`, `filter_tasks` (state, open, assignee kind or name,
  overdue, sheet, linked) and `task_csv_row`. The `task` field rides in the markup's extra map (JSON round trip).
  Four tests (`tests/tasks.rs`). The sidecar is in too (`cc_markup::sidecar`, FP14.markupcraft.7): `build_sidecar` (each
  task markup as an entry: id, sheet, kind, text, task, rule from the link, the last 200 replies as history; sorted by
  id), `sidecar_text` (1-space JSON, number lists on one line, saved last), `read_sidecar` (size 16 MB, json, format,
  another app's file, the version: no version/0/1.5/`'1'` refused, newer refused; tasks clean; the rule recomputed;
  history through cleanReply; at most 20,000 tasks), `apply_sidecar` (matched by markup id: added or the newer side wins
  by last_activity, the thread gains entries by reply id and is sorted by date, a Done task marks its markup
  Completed, orphans listed and untouched, one undo step, no markup created or moved) and `last_activity`. Two tests
  (`tests/sidecar.rs`) pinned against the JS module run under node. Open: the Tasks tab UI, the task tools/commands
  (`tasks_set`, `tasks_check`, `tasks_list`) and the sidecar save/open commands.


The plan is [forward-port-markupcraft-0.14.md](forward-port-markupcraft-0.14.md). Each slice says what landed and what
it leaves open.

- **M.9, page sizes: the model and the sheet view (0.10–0.11).** The model (`cc_markup::pagesize`, FP14.markupcraft.3) and its
  uses in the interface (FP14.markupcraft.4): Properties with nothing selected now shows Paper (the name and orientation,
  e.g. "A4, portrait") and Size ("210 × 297 mm (8.27 × 11.69 in)"), and the nearest named size with its distance for a
  custom page; every row of the Sheets list has its size line; the Sheets header has "By size", which gathers the sheets
  under one heading per size (biggest group first) and marks the other groups as odd. The list is shared with
  TakeoffCraft (its `sheets()` is the same), so that app gets the rows too. Open: the Pages dialog's size label, the
  summary workbook's Paper size column and Page sizes worksheet, the report's line.

- **M.9, page sizes: the model (0.10–0.11).** `cc_markup::pagesize` is MarkupCraft 0.14.0's `pagesize.js`: the ISO 216
  A and B, ISO 269 C, ANSI and ARCH tables, `page_size` (mm and inches, orientation, the nearest named size within 2 mm,
  custom), `size_text` ("210 × 297 mm (8.27 × 11.69 in)") and `group_by_size` (the biggest group first, odd groups
  marked). Three tests (`tests/pagesize.rs`, the JS `tests/lib/pagesize/test/pagesize.test.mjs`). Open: the Properties
  Paper and Size rows, the Sheets list's size line and the "By size" grouping, the Pages dialog's label and the summary
  workbook/report columns.

- **M.2, field records: the Field tab (0.7).** `studio/ui-egui/src/markupfield.rs` is `field-ui.js`: the Field tab in
  the right panel (filters by type, status, due, sheet and text, "Assigned to me", the count line, the list, the detail
  form with title, text, status, assignee, due and the log fields, attachments by name, the thread and its reply box),
  the teardown (removed records are kept as marks), pins drawn on the sheet (a teardrop with the type's letter, overdue
  red, done green) and hit-tested with the Select tool, the placing mode for a new pin or a moved one (the next click
  places it; Esc cancels), CSV export, Merge of another copy through the host's file picker, and the `markup.record`
  command (add, select, title, text, assignee, due, date, weather, crew, status, reply, pin, remove, export:csv,
  merge:PATH, close) calling the same methods. `cargo check -p cc-ui-egui` is clean. Open: BCF export of records (the
  Rust `bcf::build_bcf` builds markup topics only; records need their own topic shape), the remove confirmation (the
  panel removes without the JS's question; it is one undo step), a file picker for attachment names (names are typed),
  and the author prompt (a record is made with the current author, even when it is empty).

- **M.1, field records: model and file (0.7).** `cc_markup::records` is MarkupCraft 0.14.0's `records.js` function for
  function (records with their types, statuses, numbering, cleaning of untrusted input, overdue, filters, CSV rows,
  the BCF topic, `pack_records` / `unpack_records` and `merge_records`); `Store` keeps them with undo (`op: 'rec'`),
  the PDF side reads and writes Info `/MarkupCraftRecords`, and the PDF view loads a file's records on open and saves
  the open set's on save. 9 tests (6 model, 3 PDF). Open: the Field tab and the editing UI (M.2) — records cannot be
  seen or edited in the window yet; the labels and dialogs are not built.
## TakeoffCraft 0.14.0 (forward-port)

- **Class edits routed on arrival, done (FP14.takeoffcraft.213).** TkAdapter::apply handles class ops (own: skip/rollback/
  kept ops when helping; foreign: foreign_route + inbound_wire) and keeps plain ops out of a class room's inner model.
  Open: stash/thumb from the tick, `ld`.

- **Class edits sealed in the model stream, done (FP14.takeoffcraft.212).** `TkLive::local_steps` sends sealed wrapped
  edits (`sealed_step`) when the class route is Share, plain steps otherwise; `other_presence` picks the other side's
  `cls.pk` presence. Open: inbound side in the live remote op stream, stash/thumb from the tick, `ld`.

- **Class room inbound ops, done (FP14.takeoffcraft.211).** `apply_ops` + `inbound_wire` (foreign_route, open_wire,
  ingest, finish_snapshot, helper). Open: calling it from the live session's remote op stream and wiring the outbound
  sealed steps into the model stream.

- **Class room sealed steps, done (FP14.takeoffcraft.210).** `sealed_step` (route_mode gate, shared_dir/shared_c,
  SealedEdits add/payload/set_inv, seal_wire) with `ClassUi.me`/`edits`. Open: putting the sealed ops in the live
  model stream and the inbound side.

- **Class room 1 s tick, done (FP14.takeoffcraft.209).** `tick_class` one-second gate + `tick_plan`; a welcomed student
  enters pending with fresh keys on the host's marker; `live_panel` feeds it the harness. Open: the publish/stash/
  thumb flags, class ops in the model stream, `ld`.

- **Back restores the teacher's own file, done (FP14.takeoffcraft.208).** `ClassUi.own` snapshot captured before the
  first Look in (`takeoff_snapshot`), restored by Back/End via `apply_copy`. Open: class ops in the model stream, the
  1 s tick, `ld`.

- **Look in loads the copy, done (FP14.takeoffcraft.207).** The panel's Look in applies the room's copy (snapshot
  bytes + kept ops) via `takeofflive::apply_copy` and shows the room looked in on success. Open: class ops in the
  model stream, the 1 s tick, Back's restore.

- **Applying a class copy, done (FP14.takeoffcraft.206).** `takeofflive::apply_copy` (snapshot bytes loaded, ids
  claimed for the student, stacks cleared, kept ops applied; PDFs kept). Open: Look in calling it, class ops in the
  model stream, the 1 s tick.

- **TakeoffCraft presence body, done (FP14.takeoffcraft.205).** `sp`, `cur`, `sel` (the selected mark's box), `cmd`,
  `vw`/`ld` (follow view body, no lead yet) and the class room's `cls`/`cr`. Open: class ops in the model stream, the
  1 s tick, applying copies.

- **TakeoffCraft presence with the class fields, done (FP14.takeoffcraft.204).** `TkLive::presence` sends `{sp, cur}`
  plus the class room's `{cls, cr}` when `class_presence` says it changed; the live poll sends it. Open: class ops in
  the model stream, the 1 s tick, applying copies, and the rest of the presence (sel, cmd, vw).

- **Class room keys and sealed wires, done (FP14.takeoffcraft.203).** `ClassUi.keys/pk/cr/last_cls/session`;
  `start_class` (new_key_pair, store cleared), `class_presence` ({cls, cr} when needed), `seal_wire`/`open_wire`
  (seal_json + wire_op and back). Open: sending through the live session and the panel's own presence.

- **Class room panel thumbnails, done (FP14.takeoffcraft.202).** `Thumbs` cache + 96×60 contained PNG/JPEG thumbnails
  (WebP not decodable with the image crate build → placeholder). Open: the live-session controller wiring and a WebP
  decoder.

- **Class room sealed JSON payloads, done (FP14.takeoffcraft.201).** `seal_json`/`open_json` (JSON ↔ MessagePack,
  sealed with the room key); 3 classroom tests pass. Open: the live-session wiring that seals and sends them.

- **Class room controller state, done (FP14.takeoffcraft.200).** `ClassCtl` (start/end/enter_pending/accept/leave/
  look_in/back_to_class/help_on/help_off/publish); 14 live_classroom tests pass. Open: the live-session wiring of the
  controller (keys, sealed wire ops, presence, timers) and panel thumbnails.

- **Class room sealed payloads, done (FP14.takeoffcraft.199).** `snap_payloads`, `big_payload`, `thumb_payload`,
  `help_payload` (the S/T/H/B bodies); 13 live_classroom tests pass. Open: the controller that seals and sends them.

- **Class room panel in the live session, done (FP14.takeoffcraft.198).** `takeoffclass::live_panel` from `liveapps`:
  roster rows from the session, `ClassAct` moves `ClassUi` (Start/End/Look in/Help/Back/Leave/Follow); nothing is sent
  yet. Open: the controller's keys, sealed wire ops and timers; panel thumbnails.

- **Class room panel widget, done (FP14.takeoffcraft.197).** `takeoffclass::panel` (toggle/bar/Start/roster cards/End in
  egui, `ClassAct` for the controller); lib check clean. Open: calling it from the live session; the controller and
  panel thumbnails.

- **Class room panel view model, done (FP14.takeoffcraft.196).** Toggle text/visibility, banner lines, card bits,
  actions (Look in/Follow, Help/Stop helping + Back), Look-in enablement; the three catalog-missing words use the JS
  English defaults. 12 live_classroom tests pass. Open: the egui panel widget and timer registration.

- **Class room upkeep tick, done (FP14.takeoffcraft.195).** `tick_plan`/`TICK_EVERY` (1 s), `peer_join_publish`,
  `welcome_snapshot`; 11 live_classroom tests pass. Open: the actual timer registration and panel widget.

- **Class room presence and snapshot cadence, done (FP14.takeoffcraft.194).** `presence_cls`, `publish_needed`,
  `maybe_snapshot`, `SnapshotPlan`/`snapshot_plan` (deflate over 4096 B, CHUNK pieces, too big over MAX_COPY);
  10 live_classroom tests pass. Open: the timers wiring and the panel widget.

- **Class room snapshot inflate, done (FP14.takeoffcraft.193).** `finish_snapshot` (deflate zlib inflate ≤512 MB,
  `set_snapshot` with the covered edits dropped); 9 live_classroom tests pass. Open: the timers and panel widget.

- **Class room sealed edits, done (FP14.takeoffcraft.192).** `SealedEdits` (x numbers, kept plain ops up to MAX_KEEP,
  inverse x, sealed payloads i/j, sinceSnap/thumbDirty); 8 live_classroom tests pass. Open: snapshot deflate/timers and
  the panel widget.

- **Class room route decisions, done (FP14.takeoffcraft.191).** `RouteDecision`/`route_mode`, `shared_c`, `shared_dir`,
  `help_active`; 7 live_classroom tests pass. Open: the remaining controller glue (sealed edits, timers) and the
  panel widget.

- **Class room foreign-op routing, done (FP14.takeoffcraft.190).** `foreign_route` (teacher ingests s<c>, student
  opens t for its room) + `MAX_KEEP` = 4000; 6 live_classroom tests pass. **Web storage `Kv` unported**: the Serenity
  port is a native app, so browser storage may not be relevant at all (to be decided with Richard).

- **Class room ingest, done (FP14.takeoffcraft.189).** `Ingest`/`ingest` (student payloads: O/S/T/B); 5 live_classroom
  tests pass. Open: the controller's routes/sealed edits and the panel widget. **Web storage `Kv` deferred** until a
  replacement is decided with Richard.

- **Class room wrapper helpers, done (FP14.takeoffcraft.188).** `is_own` and `validate_ops` (class ops judged by
  check_wire_ops alone; ordinary lists to the app's validate); 4 live_classroom tests pass. Open: the controller.

- **Class room room keys, done (FP14.takeoffcraft.187).** `cc_live::classroom::{room_of, hex, unhex, room_key}`
  (`keyFor`'s per-student/per-direction key from the presence's `cls.pk`); 2 classroom tests pass. Open: the controller.

- **Class room roster, done (FP14.takeoffcraft.186).** `live_classroom::{others_of, roster, counts, can_start}`;
  3 live_classroom tests pass. Open: the panel widget and the controller.

- **Follow chip, done (FP14.takeoffcraft.185).** Top-left chip while following (Following/note + Stop) or when a leader
  asks (asks + Follow); the button changes the tracker. Open: the class room's own list.

- **Follow tick wired, done (FP14.takeoffcraft.184).** `FollowView` trait; `follow_mine`/`follow_step2d`/
  `follow_go_space`; `follow_tick` each frame from the sheet view. Open: the follow chip (Stop) and the class room's
  list.

- **Follow / Stop following buttons, done (FP14.takeoffcraft.183).** Live window people list (TakeoffCraft) + the
  takeoff.live.follow / follow-stop commands + TkLive driving PdfView::follow. Open: the tracker's tick.

- **Follow tracker, done (FP14.takeoffcraft.182).** `live_follow::FollowTracker` (`follow`/`stop`/`leader_now`/`track`:
  leader follow, space change + elsewhere note, 2D/3D comparisons, six tries, expected-view stop); 5 live_follow tests
  pass. Open: the people list's follow/stop buttons and the timers.

- **Key modifier guards, done (FP14.takeoffcraft.181).** `f`/`w`/`+`/`=`/`-`/`3` ignore command and Alt modifiers (Ctrl+F,
  Alt+3 do nothing, as keys-ui.js).

- **People list presence line, done (FP14.takeoffcraft.180).** The Live window's TakeoffCraft people rows show
  `person_line` (running, sheet, edited, edits). Open: the follow list itself and the class room's list.

- **Path tool `p` key and per-segment Ctrl+Z, done (FP14.takeoffcraft.179).** `p` added to the single-key tool list;
  Ctrl+Z with staged path segments trims the last segment. Open: room/calibrate/check tool keys (not ported).

- **Class room crypto, done (FP14.takeoffcraft.178).** `cc_live::classroom`: `new_key_pair`/`public_of`/`shared`/
  `pair_key` (HKDF-SHA-256, salt "cadcraft-class-room/1", info "session|room|dir")/`seal`/`open` (XChaCha20-Poly1305,
  24-byte nonce); 1 classroom test passes. Open: the controller and UI.

- **Class room teacher store, done (FP14.takeoffcraft.177).** `live_classroom::ClassStore` (rooms, edits, snapshot pieces,
  pictures, copy/forget/clear) with `msgpack_len::packed_len` (`pack(value).length`); live_classroom 2 tests, msgpack_len
  1 test pass. Open: the class room's crypto and UI.

- **Camera marks piping, done (FP14.takeoffcraft.176).** `live_presence::camera_marks` (per person camera_mark → marks
  for draw_cameras); 14 live_presence tests pass. Open: calling it and draw_cameras from a 3D view.

- **Camera glyph drawing, done (FP14.takeoffcraft.175).** `presenceoverlay::draw_cameras` (box/lens filled + white
  outline, lens line, clamped name); lib check clean. Open: the cameraMark → glyph piping from a 3D view.

- **Camera glyph geometry, done (FP14.takeoffcraft.174).** `camera_glyph` (rotated body/lens/line at `at`); 13
  live_presence tests pass. Open: drawing the glyphs in a 3D view.

- **Eased presence pointers, done (FP14.takeoffcraft.173).** `OverlayState::frame` (τ 70 ms, 2D) driven each frame from
  the other people's presence, eased points drawn by `draw_presence`. Open: the camera glyphs (3D views).

- **Presence overlay wired into the sheet view, done (FP14.takeoffcraft.172).** `PdfView::page_at`, presence/peers rows
  from the live session, `draw_presence` with the view origin and the row's projected point fallback. Open: the eased
  `OverlayState` driver and the camera glyphs.

- **Workspace view entries, done (FP14.takeoffcraft.171).** `workspace_takeoff::view_entry` (`listViews()`: id/kind/name/
  icon per open sheet); 2 workspace_takeoff tests pass. Open: the adapter engine/registry mount and widgets.

- **Presence overlay drawing, done (FP14.takeoffcraft.170).** `presenceoverlay::draw_presence`: dashed selection boxes,
  arrow pointers with clamped labels, the away list at the top right. Open: calling it from a view with live presence,
  and the camera glyphs.

- **Presence overlay geometry, done (FP14.takeoffcraft.169).** `presence_arrow`, `label_place`, `camera_label_x`; 12
  live_presence tests pass. Open: the egui overlay drawing that uses them.

- **People list words, done (FP14.takeoffcraft.168).** `person_who` ("You"/name/"someone", " · host") and
  `person_follow_label` (Follow/Stop following); 11 live_presence tests pass. Open: the people-list widgets.

- **Path tool overlay, done (FP14.takeoffcraft.167).** Hover candidates dashed, picked paths solid with vertices and
  bridged-gap rings, loop fill when convex, tolerance circles at the pointer/ends; lib check clean.

- **Path tool UI, done (FP14.takeoffcraft.166).** Clicks/hover/`[` `]`/Tab/Backspace/Esc/Enter in the sheet view with the
  status pick report and the Enter commit (lines → linear marks, loops → area marks); lib check clean. Open: the
  overlay drawing of the picked paths.

- **Path tool state, done (FP14.takeoffcraft.165).** `pick_ui::PathTool` (click/hover_at/cycle/trim/step_gap/
  clear_staged over `pickpath`); 1 pick_ui test passes. Open: the Path tool UI (overlay drawing and status words).

- **threeFollow camera snap/apply, done (FP14.takeoffcraft.164).** `live_follow::three_follow_snap` and
  `three_follow_apply` (the 3D view body ↔ camera eye/target, up, ortho zoom or fov); 4 live_follow tests pass. Open:
  the three.js camera/controls callbacks in the app.

- **Autosave heartbeats and live-session checks, done (FP14.takeoffcraft.163).** A heartbeat per tick; the offer keeps
  the running sessions' copies out (45 s), prunes past 30 days / 20 per app and stopped heartbeats. Open: the web store.

- **Recovery dialog wired, done (FP14.takeoffcraft.162).** `takeoffrecover.rs`: `autosave_offer` (orphan journal copies,
  newest first) and `recovery_window` (Recover/Discard/Discard all/Not now; Recover folds the journal, loads the
  project unsaved, removes the copy). Open: live-session checks and the web store.

- **Takeoff autosave wired, done (FP14.takeoffcraft.161).** `TakeoffMode::autosave_tick` from `PdfView::sync_takeoff`:
  journal follows the state, changes schedule the wait, due writes go to the desktop autosave folder (memory without a
  driver). Open: the recovery dialog and the web store.

- **Autosave document state, done (FP14.takeoffcraft.160).** `TakeoffDoc` (changed/save/rename/clean/close over a
  Store); 21 autosave tests pass. Open: the host's timers, model change hook and recovery dialog.

- **Autosave journal write driver, done (FP14.takeoffcraft.159).** `write_journal` over a `Store` (base or delta, big
  payload parts, old data cleanup, commit last), `put_big`/`get_big`/`del_big`/`del_record`; 20 autosave tests pass.
  Open: the document's timers and model change hooks.

- **Autosave journal records, done (FP14.takeoffcraft.158).** Base/delta index records and the base state
  (epoch/segs/baseBytes/segBytes) after a base or a delta; 19 autosave tests pass. Open: the writeJournal driver and
  timers.

- **Typed-quantity new item, done (FP14.takeoffcraft.157).** The new-item form's type choices include "Typed quantity
  (no drawing)" (type.fixed), giving LS and the fixed fields.

- **Typed-quantity item fields, done (FP14.takeoffcraft.156).** `fixedFields` (quantity field committed as
  undo.item.qty, bid area picker, origin line) in the item properties; lib check clean. Open: the dedicated
  typed-quantity dialogs.

- **Settings display choices, done (FP14.takeoffcraft.155).** `settings_ui` (len_mode, temp_mode, field_unit, len_field,
  len_hint, ft_in, area_show); 1 settings_ui test passes. Open: the typed-quantity dialogs.

- **Bundle targets for models and drawings, done (FP14.takeoffcraft.154).** `.ccbundle` with a BIM model open takes
  BimCraft's model/drawings/sheets; with a drawing being edited, CadCraft's drawings; nothing open says what to open
  first. lib check clean.

- **Project bundle open path, done (FP14.takeoffcraft.153).** `.ccbundle` opens in a plan set: `expand_bundles` into
  the app's files (TakeoffCraft pdf/dwg, MarkupCraft pdf) and each opened normally, notes in the message; lib check
  clean. Open: the BimCraft/CadCraft bundle targets.

- **People list row lines, done (FP14.takeoffcraft.152).** `person_bits`/`person_line` (running, space, edited ago,
  edits, in the language now); 10 live_presence tests pass. Open: the people-list widgets.

- **Folder autosave driver, done (FP14.takeoffcraft.151).** `autosave::folder_kv` (desktop folder as a `Kv`: one file
  per key named by its hex); 18 autosave tests pass. Open: the web storage `Kv` and the document wired into
  TakeoffCraft.

- **Key-value autosave driver, done (FP14.takeoffcraft.150).** `KvOp`/`Kv`/`KvStore` (index/data/beat over a
  key-value driver); 17 autosave tests pass. Open: the host's Kv adapter (desktop folder / web) and the document wired
  into TakeoffCraft.

- **Autosave store driver trait, done (FP14.takeoffcraft.149).** `autosave::Store` (put_index/put_data/get_data/del/
  index/put_beat/beats/del_beat), implemented by `MemoryStore`; 16 autosave tests pass. Open: a concrete desktop/web
  driver and the document wired into TakeoffCraft.

- **Follow journal, done (FP14.takeoffcraft.148).** `journal::FollowJournal` (epoch/base/delta over the current
  ChunkJournal); 5 journal tests pass. Open: the async storage drivers.

- **Autosave document close and rename, done (FP14.takeoffcraft.147).** `DocState.name`/`rename`/`close`; 15 autosave
  tests pass. Open: the autosave document wired into TakeoffCraft.

- **Journal base-or-delta choice, done (FP14.takeoffcraft.146).** `journal_full`/`journal_epoch_changed` with the
  JOURNAL_RATIO/MIN/MAX_SEGS limits; 14 autosave tests pass. Open: the autosave document wired into TakeoffCraft.

- **TakeoffCraft autosave PDF hooks, done (FP14.takeoffcraft.145).** `AUTOSAVE_PDF_MAX`, `takeoff_meta`,
  `takeoff_extras`; 13 autosave tests pass. Open: wiring the autosave document into TakeoffCraft.

- **Journal documents set their view/revive hooks, done (FP14.takeoffcraft.144).** `ChunkJournal`/`ObjectJournal`
  `set_view`/`set_revive`; 4 journal tests pass.

- **ChunkHistory view/revive hooks, done (FP14.takeoffcraft.143).** `ChunkHistory.view`/`revive` threaded through reset,
  diff and swap; 3 history tests pass. Open: the journal documents setting their hooks.

- **Chunks view/revive hooks, done (FP14.takeoffcraft.142).** `chunks::Hooks` + `each_chunk_with`/`split_with`/
  `serialize_keys_with`/`apply_with`; 3 chunks tests pass. Open: threading the hooks through `ChunkHistory` and the
  journal.

- **Presence overlay state, done (FP14.takeoffcraft.141).** `presence_others` (`others()`) and `OverlayState` (`shown`/
  `camShown` easing of pointers and 3D cameras); 9 live_presence tests pass. Open: the overlay's arrow/label/camera draw.

- **Presence overlay data, done (FP14.takeoffcraft.140).** `live_presence::presence_overlay` (here rows with name/
  colour/label/boxes/point; away rows); 8 live_presence tests pass. Open: the overlay's easing/arrow/label/camera draw.

- **Chunk journal holder, done (FP14.takeoffcraft.139).** `journal::ChunkJournal` (kind/epoch/base/delta, prepare hook,
  commit_base/commit_delta); 3 journal tests pass. Open: `followJournal` and the async storage drivers.

- **Class room helpers, done (FP14.takeoffcraft.138).** `live_classroom` (limits, `wire_op`/`is_cls_op`,
  `check_wire_ops`, `ago_parts`); 1 live_classroom test passes. Open: the crypto, the teacher's store and the UI.

- **Workspace adapter tables, done (FP14.takeoffcraft.137).** `workspace_takeoff` (MAP/map_action, TOOLBOX/toolbox_group,
  MORE_OF/more_of, TOOL_CMD/tool_command, view_kind); 1 workspace_takeoff test passes. Open: the adapter's engine/registry
  mount and widgets.

- **People list rows, done (FP14.takeoffcraft.136).** `live_presence::person_rows` (cleaned name, colour, me/host, cmd,
  sp, edits, `ago_key`); 7 live_presence tests pass. Open: the people-list widgets and the presence overlay draw.

- **People list order, done (FP14.takeoffcraft.135).** `live_presence::people_order` (me first, host next, then colour;
  gone/removed/left peers out; me added when unlisted); 6 live_presence tests pass. Open: the people-list and presence
  overlay UI.

- **`w` fit-width, done (FP14.takeoffcraft.134).** `PdfView::fit_width` (page across the view, 16 px padding, top
  aligned) and the `w` key in Takeoff mode; lib check clean. Open: the room/path/calibrate/check tool keys.

- **Fit, zoom and 3D keys, done (FP14.takeoffcraft.133).** `plain_key` maps `3`; the sheet view takes f, +/=/- (about
  the view's centre) and 3 in Takeoff mode; 1 keys_ui test passes. Open: `w` fit-width and the room/path/calibrate/check
  tool keys.

- **Tool key shortcuts, done (FP14.takeoffcraft.132).** `cc_takeoff::keys_ui` (`tool_key`, `starts_type_in`, `plain_key`)
  and the sheet view's single-key tool shortcuts (v/l/a/o/x/c/s); 1 keys_ui test passes. Open: room/path/calibrate/check
  keys and f/w/+/-/3.

- **Autosave recovery dialog state, done (FP14.takeoffcraft.131).** `autosave::Recovery` (rows, recover/discard/discard_all/
  later, close when empty, `{ recovered, discarded, kept }`); 12 autosave tests pass. Open: the dialog widgets and the
  IndexedDB/Web Locks page driver.

- **Picked geometry highlight, done (FP14.takeoffcraft.130).** The sheet view draws the hovered geometry and the picked
  objects (stroke, convex fill, holes) in the active item's colour; lib check clean.

- **Quantities file picker, done (FP14.takeoffcraft.129).** `takeoff.quantities pick` and
  `PdfView::takeoff_quantities_import`; lib check clean. Open: the worksheet schedules UI.
- **Pick lines, done (FP14.takeoffcraft.128).** `cad_ui::GeomTool`, the `cadgeom` tool with toolbar button, click and
  window picks, Enter adds / Esc clears, the geometry bar and `add_geometry`; 5 cad_ui tests pass. Open: the canvas
  highlight of picked geometry.
- **Live camera helpers, done (FP14.takeoffcraft.127).** `live_presence::{camera_mark, mat4_mul, three_to_screen,
  three_to_model, cameras_on, cameras_setting}`; 5 live_presence tests pass. Open: the presence overlay/people-list UI.
- **Drawing layers panel and inside counts, done (FP14.takeoffcraft.126).** Count shape "inside blocks" limited to the
  sheet's visible refs; layer panel helpers and UI section; `takeoff.cad layer:<name>:on|off|reset`, `layers:reset`,
  `PdfView::set_cad_layer` redraws keeping the file hash; 4 cad_ui tests pass. Open: the CAD geometry pick tool.
- **Count from the drawing, done (FP14.takeoffcraft.125).** `PdfFile::cad` retains the drawing set; `cad_ui::CountDialog`
  (block/shape/text counts, catalog, hidden layers, name, plan); `Takeoff::add_counted` (one undo step); `takeoffcad.rs`
  dialog with `takeoff.cad` commands and the "Count blocks" toolbar button; 3 cad_ui tests pass. Open: the CAD geometry
  pick tool and the layers panel.
- **Quantities table, done (FP14.takeoffcraft.124).** The Takeoff panel's Quantities section has By item (the estimate
  layout), By sheet (`sheet_breakdown` layout) and By area; lib check clean. Open: the custom schedules (worksheets)
  UI.
- **Journal adapters, done (FP14.takeoffcraft.123).** `chunk_journal_base`/`chunk_journal_delta` (the `prepare` hook) and
  `ObjectJournal` (`sync` with identity reset and extras); 2 journal tests pass. Open: `followJournal` and the async
  storage drivers.
- **Quantities file import on open, done (FP14.takeoffcraft.122).** Opening a `cadcraft-quantities` JSON in TakeoffCraft
  imports it in one undo step and `fixedqty::import_message` gives the status words; 3 fixedqty tests pass. Open: a
  dedicated picker button/modal (the app's Open is the picker).
- **Drawings open as sheets, done (FP14.takeoffcraft.121).** `PdfView::open_cad_file` (DWG/DXF → `cad_sheets_pdf` vector
  PDF in the plan set, labels via `cad_sheet_labels`); export and package sheets work on it as on any plan set; 2 cadpdf
  tests pass. Open: the CAD count/geom/layers panels and the pick tool UI.
- **Tags toolbar button, done (FP14.takeoffcraft.120).** The Takeoff toolbar's Tags button opens the Tag schedule dialog;
  lib check clean.
- **Sheet bar size label, done (FP14.takeoffcraft.119).** `pagesize::size_label` and the Takeoff panel's sheet size
  (name/orientation · size, the nearest named size in a custom size's tooltip); 5 pagesize tests pass. Open: report
  page-size columns.
- **Live presence helpers, done (FP14.takeoffcraft.118).** `cc_takeoff::live_presence` (`person_colour`, `clean_name`,
  `presence_body`, `read_presence`, `cap_boxes`, `points_box`, `box_rect`, `ease`); 4 tests pass. Open:
  `cameraMark`/`threeView`, the camera switch and the overlay/follow UI.
- **Autosave records, load and discard, done (FP14.takeoffcraft.117).** `MemoryStore::{records,load_record,discard}`;
  11 autosave tests pass. Open: IndexedDB/Web Locks/timers and the recovery dialog.
- **Live follow view helpers, done (FP14.takeoffcraft.116).** `cc_takeoff::live_follow` (`view_body`, `fit_units`,
  `same_2d`, `same_3d`, `ago_key`); 3 tests pass. Open: the people list/follow UI and live-presence/live-classroom.
- **Autosave big records, done (FP14.takeoffcraft.115).** `put_big`/`get_big`/`del_big`/`del_record` and the data/segment/
  part keys; 10 autosave tests pass. Open: IndexedDB/Web Locks/timers and the recovery dialog.
- **Bid package sheets from a drawing, done (FP14.takeoffcraft.114).** `SheetsFile::cad` and the `package_sheets_pdf` CAD
  branch (draw, remap, mark, merge); 2 bidsheets tests pass. Open: the bid panel passing CAD files.
- **Tag schedule dialog, done (FP14.takeoffcraft.113).** `takeofftagqty.rs` (`takeoff.tagqty open|close`, column/unit/
  multiplier pickers, preview, Add) and `cc_takeoff::tagqty::Picker`; 4 tagqty tests pass. The Tags toolbar button
  landed in FP14.takeoffcraft.120.
- **CAD sheets PDF, done (FP14.takeoffcraft.112).** `cc_io_takeoff::cadpdf` (`cad_sheets_pdf`, `remap_state`); 2 tests
  pass (`tests/cadpdf.rs`). Open: the CAD export/UI caller and `packageSheetsPdf`'s CAD branch.
- **Autosave apply interval, done (FP14.takeoffcraft.111).** `apply_interval`; 8 tests pass. Open: timers/stores/dialog.
- **Learn repeat command, done (FP14.takeoffcraft.110).** `takeoff.learn repeat:<id>:<keys>` via `repeat_on_sheets`; lib
  check clean. Open: Learn dialog/editor and repeat picker.
- **Learn commands, done (FP14.takeoffcraft.109).** `takeoff.learn` list/set/asm/forget/clear over `learn_apply`; lib
  check clean. Open: the Learn dialog/editor and repeat/pattern commands.
- **Autosave document state, done (FP14.takeoffcraft.108).** `DocState` changed/wait/saved/clean; 7 tests pass. Open:
  store/timer/journal writes.
- **Autosave save wait, done (FP14.takeoffcraft.107).** `save_wait` delay/max-wait formula; 6 tests pass. Open:
  timers/stores/dialog.
- **Page-size name labels, done (FP14.takeoffcraft.106).** `size_name`/`size_name_orient`; 5 pagesize tests pass.
- **Page sizes rows wired, done (FP14.takeoffcraft.105).** `page_size_rows` feeds `estimate_xlsx_with_page_sizes`; lib
  check clean. Open: Properties/Pages labels.
- **Workbook Page sizes sheet, done (FP14.takeoffcraft.104).** `page_sizes_sheet`/`estimate_sheets_with_page_sizes`
  with the `x.sheet.sizes` sheet; export test passes. Open: the UI caller passing rows and Properties/Pages labels.
- **Page-size rows, done (FP14.takeoffcraft.103).** `page_size_rows` builds the workbook "Page sizes" rows; 4 pagesize
  tests pass. Open: export sheet wiring and Properties/Pages labels.
- **Journal meta shape, done (FP14.takeoffcraft.102).** `BaseOut`/`DeltaOut` carry `meta` beside `data`, matching the JS
  journal; `journal` test passes.
- **Autosave live sessions, done (FP14.takeoffcraft.101).** heartbeat branch of `liveSessions`; 5 tests pass. Open: Web
  Locks, IndexedDB adapter, timers and recovery dialog.
- **In-memory autosave store, done (FP14.takeoffcraft.100).** `MemoryStore` index/data/heartbeat adapter; 4 tests pass.
  Open: IndexedDB adapter, timers and recovery dialog.
- **Autosave orphan selection, done (FP14.takeoffcraft.99).** keep/drop by dead sessions, age and count; 3 tests pass.
  Open: IndexedDB access and recovery dialog.
- **Autosave split/public record, done (FP14.takeoffcraft.98).** `split_data`, `public_rec`; 2 tests pass. Open:
  IndexedDB/locks/timer and the recovery dialog.
- **Autosave helpers, done (FP14.takeoffcraft.97).** interval/size/key helpers from `app-autosave.js`; test passes.
  Open: IndexedDB stores, Web Locks and the page timer.
- **Split-view geometry, done (FP14.takeoffcraft.96).** `viewports.rs` pane size/boxes/seeds and `Split`; test passes.
  Open: the stage canvases/active-pane painting.
- **Text imports, done (FP14.takeoffcraft.95).** `text:` input for quantities, tag schedule, supply and carbon joins
  the host-file import paths; lib check clean.
- **Carbon item links, done (FP14.takeoffcraft.94).** Select buttons on counted lines set the current item and close the
  dialog; lib check clean.
- **Carbon factor picker/export, done (FP14.takeoffcraft.93).** Import via the host picker, JSON/CSV overlay and
  `carbon-factors.json` export; dialog uses the existing summary/lead words; lib check clean.
- **Supply file picker, done (FP14.takeoffcraft.92).** The Supply dialog's Add button opens the host picker and imports a
  supplier CSV; lib check clean.
- **Supply order CSV, done (FP14.takeoffcraft.91).** `order_csv` and the dialog's order button/`takeoff.supply order-csv`;
  lib check clean. Open: supplier file-picker button (the import command exists).
- **Supply dialog, done (FP14.takeoffcraft.90).** `takeoffsupply.rs` (sources, lead limit, check summary) with
  `takeoff.supply open|close`; lib check clean. Open: file-picker button and order-list CSV UI.
- **Supply state/import/check, done (FP14.takeoffcraft.89).** `model::set_supply`, project `supply` round-trip and
  `takeoff.supply import:PATH`/`check`/`clear`; test passes. Open: the Supply panel and order-list CSV UI.
- **Follow-the-star temp mode, done (FP14.takeoffcraft.88).** `temp_bare`/`takeoff.temp follow`; lib check clean.
- **Temperature display mode, done (FP14.takeoffcraft.87).** `temp_mode` affects bare item temperature input,
  `takeoff.temp` sets it and `takeoffcraft.tempShow` persists it; lib check clean. Open: the full follow-the-unit-star
  `tempMode` rule.
- **Review bar unseen marks, done (FP14.takeoffcraft.86).** `next_flag`/`flag_count` include unseen marks (not under
  handover) and `next_flag` calls `mark_seen`; lib check clean.
- **Review-seen model, done (FP14.takeoffcraft.85).** `mark_seen`/`is_seen` and `takeoff.review seen/counts`; test
  passes. Open: the review bar in the comparison panel.
- **Temperature field, done (FP14.takeoffcraft.84).** `units::parse_temp`/`format_temp` and `item_field("temp")`
  (tempK); `item_note` 3 tests pass; lib check clean. Open: temperature-mode UI preference (the JS `tempMode`).
- **Typed item fields, done (FP14.takeoffcraft.83).** `item_field` handles `qty`/`given`/`area`/`note` with the JS
  validations and messages; lib check clean. Open: temp field and remaining typed-quantity dialogs.
- **Unit preferences persistence, done (FP14.takeoffcraft.82).** `UiApp.tk_units` round-trips through
  `takeoffcraft.units` and seeds open takeoffs; lib check clean. Open: live `onUnitsChange` propagation to open
  dropdowns.
- **Shared length-unit marks, done (FP14.takeoffcraft.81).** `parse_one_length` falls back to
  `unittable::parse_to` for alphabetic length units (yd/ch/km/US ft/…); `item_note` 2 tests pass.
- **Carbon state/preset tests, done (FP14.takeoffcraft.80).** `tests/carbon_state.rs` passes.
- **Carbon factor import/export, done (FP14.takeoffcraft.79).** `takeoff.carbon import:PATH` (JSON/CSV overlay, LIMIT_ROWS,
  imported/skipped messages) and `takeoff.carbon table`; lib check clean. Open: a file-picker button in the dialog and
  item-selection links.
- **Carbon panel, done (FP14.takeoffcraft.78).** `takeoffcarbon.rs` (total, lines, factor picker, left lines, module
  switches, CSV/price-table exports) and `takeoff.carbon open/close/module/pick`; EN/ES keys; lib check clean. Open:
  factor-table import UI and item-selection links.
- **Carbon state and export commands, done (FP14.takeoffcraft.77).** `model::read_project`/`project_json` keep
  `carbon`, `Takeoff::set_carbon` and `takeoff.carbon` (`set`, `clear`, `csv`, `price-csv`); lib check clean. Open: the
  carbon panel UI and factor-table import UI.
- **Settings › Units and scale presets, done (FP14.takeoffcraft.76).** `takeoffunits.rs` (per-kind switches/stars/Reset,
  `takeoff.units`), `TakeoffMode.unit_prefs`/`units_open`, and Metric 1:75/1:150 presets; lib check clean. Open: live
  `onUnitsChange` propagation to unit dropdowns and persistence of the prefs in the Takeoff settings file.
- **Quantities/tag-schedule import commands, done (FP14.takeoffcraft.75).** `takeoff.quantities import:PATH` and
  `takeoff.tagqty import:PATH` read through the host, build the quantities file and import via
  `fixedqty::import_quantities` (one undo step); lib check clean. Open: the picker/modal UI and schedule panel.
- **Typed-length arithmetic, done (FP14.takeoffcraft.74).** `units::parse_length` uses `lencalc::calc` when
  `has_arithmetic` holds (operator/function expressions), with the JS atom/plain rules and `calc.err.*`/`len.err.*`
  catalogs; single lengths keep the fast path; test `item_note` (2) passes. Open: the remaining non-imperial length
  marks (yd/ch/km/US ft, the shared unit table path) in `parse_one_length`.
- **Sign-off/hand-over UI and commands, done (FP14.takeoffcraft.70).** `takeoffsignoff.rs` (no-rate count, signed line,
  dialog, Clear/Hand over/Copy for Sheets) and `takeoff.signoff` commands; model sign-off/handover/working-copy methods;
  EN/ES keys; lib check clean. Open: clipboard vs outbox delivery details and any browser-only sign-in behavior.
- **Sign-off/hand-over engine, done (FP14.takeoffcraft.69).** `signoff.rs` (shared table port) and
  `estimate_signoff.rs` (`estimate_lines`, `missing_rates`, `sign_off`, `signoff_holds`, `mark_sig`, `review_counts`,
  `handover_json`, `clean_handover`), plus `model::flag_no_rate`/`Estimate::no_rate`; 1 test passes. Open: sign-off
  panel/commands and working-copy action.
- **Arc ten-method UI, done (FP14.takeoffcraft.73).** `cc_markup::arcs_lib` + `tkarc` state machine, typed inputs,
  previews and `takeoff.arc method:M`; lib check clean. Open: wiring into every other tool path if any remains.
- **Model takeoff panel/3D view UI, done (FP14.takeoffcraft.61).** `takeoffmodel.rs` + `takeoff.model.*` commands
  (open/sample/close, units/By/filter/pick/select/part, 3D preview, Fit/Reset, CSV/Openings, Add); 2 tests passed
  (sample house, path service) after fixing the view argument. Open: web-host file dialog specifics.
- **Quantity-change PDF and project record, done (FP14.takeoffcraft.62–.63).** `qchanges_pdf::changes_pdf` (2 tests) and
  the `qchg` record in `read_project`/`project_json`/`carry_marks_qchg` (3 qchanges tests). Open: compare panel UI.
- **Bids UI, done (FP14.takeoffcraft.64–.65).** `bids_ui.rs` state/send/get-prices with stub transport and
  `takeoffbids.rs` windows/commands; UI check clean. Open: real sign-in/token/session storage and browser transports.
- **Count-everything run and item note/tempK, done (FP14.takeoffcraft.71–.72).** `run_count_all`/`blank` (sequential
  callback driver) and `normal_item` note/tempK, estimate note, update cleanup; tests `countall` (2) and `item_note` (1).
  Open: async/parallel search driver, review/learn UI.
- **Still open:** TakeoffCraft arc ten-method UI; sign-off/missing-rates; workspace/viewports/shell UI; cadpdf;
  USD/live; schedule/tag/fixedqty UI wiring; estimate/missing-rate UI.

- **Shared shell host-free models, done (FP14.takeoffcraft.53–.57).** `cc_takeoff` now has chunks/history/journal/ids,
  ifc_journal and undo_report, myobj_folders/myobj_client, lasso_core, wheel_pad, input_mouse and bundle_plan/read/
  standards/zip (miniz_oxide); 26 tests ported from MarkupCraft and pinned to the reference JS. Open: workspace,
  viewports, shell mount, pointer/keys/tools/settings UI, objectJournal/followJournal and async journal hooks,
  `spec.view`/`spec.revive` in chunks, the bundle open path, USD, live follow/presence/classroom, path tool, autosave,
  RVT reader; `journal.rs` nests `meta` inside `data` unlike the JS sibling field (shared port fix pending).
- **XLSX reader and learned-price application, done (FP14.takeoffcraft.59–.60).** `xlsx_read.rs` (zip entries,
  workbook/sheet rels, shared/inline strings, boolean/numeric cached values, entity decoding, row/col/cell caps, error
  shapes; 4 node-oracle tests) and `learn_apply.rs` (SAME_SPOT, repeat_plan, repeat_on_sheets, pattern_clip,
  apply_set/apply_assembly, change_learn; 3 node-oracle tests). Open: supplier XLSX import and learn-ui wiring.
- **Count-everything image engines, done (FP14.takeoffcraft.67–.68).** `matchbox.rs` holds the full `match.js` image
  parts (to_ink, crop, rot90, rotate, blur, trim, template_problem, integrals, ncc_peaks, find_symbol; node-oracle
  tests) and `legend.rs` holds strip_rules/read_legend/distinct_turns/search_sheet (node-oracle tests). Open:
  `runCountAll` async driver, review/learn UI.
- **Help topics, done (FP14.takeoffcraft.66).** All 70 English help topics of TakeoffCraft 0.14.0 are registered; the
  29 missing topics were copied unchanged. Open: translated help catalogs.

- **K.7, CAD takeoff engines, done (FP14.takeoffcraft.47–.50).** `cc_takeoff::cadgeom` (collect_geometry,
  hit_test, in_window, marks_for, totals), `cadmarks` (vp_matrix, place_ref, plan_marks), `cadcount` (Index, walk_inside,
  count_blocks/shapes/texts, catalog, hidden_layers, nearest_ref) and `cadset` (sniff, open_cad with the refusals,
  build_set sheets/scales/notes, xrefs, place_ref/sheet_refs/to_drawing, cad_linework → snap::Linework); 12 node-oracle
  tests; `cc-takeoff` now depends on `cc-io-dwg` and `cc_io_dwg::compile::spline_points` is public. Open: cadpdf.js
  (`cadSheetsPdf`/`remapState`), the CAD count/geom/layers panels and app file-open wiring, the pick tool UI.
- **K.8, model panel and 3D view math, done (FP14.takeoffcraft.51–.52).** `cc_takeoff::model_panel` (PanelState,
  regroup/shown, file/add_file, colors/paint, picked_part, selection, CSV names/texts, render_view) and `model_view`
  (vec/matrix, camera/eye, ray_at, pick_at via model_pick, orbit/pan/zoom, fit/reset/focus, view_projection, summary);
  10 node-oracle tests; quantity_items calls the count note in the JS object-literal order. Open: the egui wiring/host
  command for the panel and 3D view.

The plan is [forward-port-takeoffcraft-0.14.md](forward-port-takeoffcraft-0.14.md).

- **K.1, page sizes and paper names (0.11).** `cc_takeoff::pagesize` is TakeoffCraft 0.14.0's `pagesize.js` (the same
  canonical module MarkupCraft carries): the ISO 216 A and B, ISO 269 C, ANSI and ARCH tables, `page_size` (mm and
  inches, orientation, the nearest named size within 2 mm, custom), `size_text` and `group_by_size`; 3 tests ported
  from the JS test. TakeoffCraft's Sheets list now gives every row its size line and has "By size" (the biggest group
  first, the odd groups marked). The 0.14.0 catalog overlays (`assets/lang/takeoffcraft/0.14.0/`, 1,532 English and
  1,441 es-MX keys) are laid over the frozen 0.5 catalogs. Open: the Properties/Pages labels and the summary
  workbook/report columns. `cargo check -p cc-ui-egui` clean.

- **K.20, the tag schedule (0.8 SU.915).** `cc_takeoff::tagqty` is `tagqty.js`: `parse_num` (commas, a leading or
  trailing sign, a unit suffix), `read_schedule` (a CSV's header and rows, 100,000-row cap; empty/header errors),
  `guess` (the first-choice columns: a tag/mark/type/group/assembly/class/name column names the line unless numeric, a
  mostly-numeric column whose header says area/length/volume/qty/... is the number; the unit m³/m²/m/EA and the mm
  multiplier), and `build` (distinct names grouped by their slug — `tags:<slug>`, sums, row counts, sorted by qty, 500
  cap, the `cadcraft-quantities` file with app "Tag schedule", the label prefix and the "N rows" note, skips for a
  non-numeric or negative quantity). Two tests (`tests/tagqty.rs`) pinned against the JS module run under node, incl. a
  round trip through `read_quantities` (FP14.takeoffcraft.17). Open: the schedule panel/commands and the import wiring.

- **K.19, bid packages and leveling (0.6 LC.13), in part.** `cc_takeoff::level` is `level.js`: `pkg_of` (the CSI
  division), `clean_bid` (pkg `''` or two digits, bidder, amount 0..1e13 whole cents, `excl` only the package's own
  items, note, the `src` UUID pair and revision) and `clean_bids` (id, cap 500, duplicate ids); `bid_packages` (one
  package per CSI division, its items with qty/unit/cost from the estimate and the sheets its marks are on, sorted with
  no-CSI last); `leveling` (each bid's plugs at our own cost of the left-out items, leveled = amount + plug, diff to our
  cost, the first low); `package_csv` (the scope for a subcontractor: title, Item/CSI/Quantity/Unit/Sheets, the sheets,
  no prices, formula-guarded cells); `add_bid` / `update_bid` / `remove_bid` (one undo step each, the package cannot
  change, a removed bid's award goes), `clean_awards` and `set_award`. Two tests (`tests/level.rs`) cover the packages,
  the scope CSV, the bids, the leveling figures, the undos, the tampered list and the awards (FP14.takeoffcraft.15).
  `apply_awards` is the chosen bid in the estimate: the awarded packages' own rows drop their extensions (keeping
  `ownTotal` and marking `awarded`), the items a bid leaves out stay at our own cost, one `subcontract` row per award
  (pkg, bidId, bidder, subExt, total = the bid's amount) is appended, and matTotal/labTotal/subTotal/total/errors/
  incomplete/hours/workerHours/days are recomputed. The site side is in: `clean_requests` (uuid/pkg/title/at/due/opens/n, the ISO date check, a repeat and bad
  entries dropped), `add_request` (one undo step; a repeat updates the same uuid and `n` only grows) and
  `merge_review` (a review's package pkg/uuid, `waiting` = unanswered invitations, sealed stops the merge; each
  non-declined bid matched by its `src.r` is added, or replaced when its revision grew; the estimator's own edit stays
  until a new revision; `late` kept; one undo step, none when nothing changed). The pure send helpers are in
  `cc_takeoff::bidsend`: `scope_lines` (the site's lines with qty to 4 decimals and sheet names, no prices),
  `package_payload` (trimmed title/project/message, pkg/trade/takeoff/sender_name, ISO due/opens with an empty opening
  time and the UTC default, the lines) and `parse_invitees` (angle-bracket names, quoted names with commas, separators,
  lower-cased dedupe, invalid entries back). `BidsClient` is in too (FP14.takeoffcraft.21): the `BidsTransport` trait
  (`call(&BidRequest) → BidResponse {status, json, headers}`, `TransportError::NotAllowed`/`Failed`), `BidRequest` (the
  body as `CallBody::Text`/`Bytes`), `OutBody` (None/Json/Text/Bytes — `call` stringifies a JSON body), `BidsClient`
  (call: data on a 2xx success, else a `BidsError` with the code from `code`/`error` or 429 → throttled / ≥500 → server
  / else error, the message, `errors`, `retryAfter` from the headers; a transport failure is not_allowed or offline)
  with status, subcontractors, createPackage, invite, uploadSheets (the PDF bytes, application/pdf), review, setStatus
  and remind; `CONNECT_AGAIN`. One test (`tests/bidsend_client.rs`) pinned against the JS module run under node over the
  same scripted transport (the 17 calls' requests and results). The desktop HTTP client is in `cc_live::http`
  (FP14.takeoffcraft.21): a small HTTP/1.1 client on std::net — GET/POST, Bearer, Host, Connection: close, JSON body,
  Content-Length and chunked responses, a bounded head (16 KB, 64 headers) and body (the caller's cap, 32 MB default),
  timeouts; plain http (the relay's https is the web edition's). Test `studio/live/tests/http.rs` against a loopback
  stub server. The glue is in too (FP14.takeoffcraft.22): `cc_live::bids::BidsHttp` (`cc_live` now depends on
  cc-takeoff for the `BidsTransport` trait) — a transport to host:port with the shell's token (`new`, `with_timeout`);
  a call sends the method/path with `Content-Type` and the body (text or bytes), maps the response's status and JSON
  back (headers lower-cased), and turns any I/O or protocol error into `Failed` (→ `offline`). One test
  (`studio/live/tests/bids_http.rs`) drives a `BidsClient` over it against a loopback stub server (the status, a JSON
  invite, the 401 + retry-after, the 429 throttled, the closed port). `request_text` is in too (FP14.takeoffcraft.23):
  the request line under a package — "Sent to 3 people. Due Oct 30, 2026, 2:15 PM, sealed until Nov 5, 2026, 9:00 AM."
  from the catalog's plural words, the due/opens ISO times formatted as the locale's medium date and short time
  (`locale_datetime`: en-US "Oct 30, 2026, 2:15 PM", es-MX "30 oct 2026, 2:15 p.m.", on the app's zone; an ISO offset
  moves the instant; an unreadable date prints empty), `iso_ms` (ISO to epoch ms; a datetime with no zone is UTC — JS
  reads it as local; the site sends Z) and the one test (`tests/bidsend_request.rs`) pinned against the JS module run
  under node (en and es-MX lines, singular/plural, no dates, the app zone, an offset, a bad date). Open:
  `packageSheetsPdf`, the bid panel and commands. `packageSheetsPdf` is in too (FP14.takeoffcraft.24): `bidsheets.rs` —
  `package_sheets_pdf(files, state, item_ids, legend)` (the package's marks on each PDF file, the file redrawn with
  them via pdf_with_marks and the marked pages picking the file's pages; None when no mark of the package is on any
  sheet; CAD files skipped until `cadSheetsPdf`) and `merge_pages` (pdf-lib's copyPages: every object a picked page
  reaches copied under a fresh number with its references remapped, streams kept with their filters, the page's
  /Parent pointing at the new Pages node; a page that inherits MediaBox/Resources from its old Pages node keeps
  nothing of that). One test (`tests/bidsheets.rs`): a 3-page PDF, the 09 package's one marked page → 1 page, the 05
  package's two marked pages → 2 pages in order, a package with no marks → None, a CAD file skipped. Open:
  `cadSheetsPdf` (DWG/DXF as sheets), the bid panel and commands.

- **K.8, model read helpers (`modeltakeoff/read.js`), done.** `cc_takeoff::model_read`: MESH_BUDGET 1500000, `box_mesh(b)`
  (24 vertices × x y z nx ny nz + 36 indices, numbers rounded to f32 as the JS Float32Arrays), `linear_class` (the
  IfcBeam/Column/Member/Pile/Railing/PipeSegment/DuctSegment/CableSegment/CableCarrierSegment/FlowSegment/ReinforcingBar/
  Tendon prefixes). 1 test (`tests/model_read.rs`) pinned against the JS module run under node.

- **K.8, model read (`modeltakeoff/read.js`), done (FP14.takeoffcraft.46).** `cc_takeoff::model_read::read_model(bytes,
  keep_mesh, mesh_budget)` (the workspace `ManifoldOps` solid engine) and `read_model_with_ops(bytes, &dyn SolidOps,
  keep_mesh, mesh_budget)` (e.g. `NoSolidOps`, as a page without manifold-3d): the project name and header application,
  the spatial structure's storeys and element → storey names (a failed structure adds `{code: "storeys"}`), the project
  unit scales (`unitScales` for area and volume, the geometry's length unit), type lookup and `typeFromNames` (bare
  names, the `:1234` instance number stripped, count-only or shared names), direct property and quantity sets (stated
  Length/Height/Side/Plan/Volume quantities with Net before Gross, BodySource/ProfileSource box flag, Width/Height for
  door and window sizes), `materialsOf` (single material, layer set and usage, list, constituents, profile sets and
  usage), the geometry shape loop with the coordinate-to-origin matrix, Y-up metre transforms and f32 mesh vertices,
  one `Measure` per element, placed mesh chunks under the triangle budget, box fallbacks and `capped`, door/window
  sizes, spaces, and the element/mesh JSON in the JS shape. Tests (`tests/model_read_model.rs`, 4) pinned against the
  JS module run under node on `assets/samples/bimcraft-house.ifc`: the full model with `NoSolidOps` (53 elements, 5
  spaces, 18,254 triangles), the mesh/chunk summary, the 100-triangle budget (49 elements boxed) and the workspace
  manifold engine cutting openings (18,026 triangles, booleans true). `cc-takeoff` now declares `cc-io-ifc`.
  Open: panel.js, view3d.js.

- **K.8, model read direction (recorded, FP14.takeoffcraft.44).** `modeltakeoff/read.js` in JS is handed a WebIFC object and
  the bytes; the Rust port will not port WebIFC. The workspace's shared Rust IFC reader `lib/io-ifc` (`cc_io_ifc`,
  engine_step / engine_geom / geo/*), already used by BimCraft (`libitem/ifc.rs`) and DetailCraft (`io-detail/ifc_import.rs`),
  is the read path: walk the step model for elements (classes, types, storeys, layers, materials, opening sizes, meshes,
  boxes) into the model shape `model_measure` and `model_rows` consume (`model.elements[]`). `model_read` followed in
  FP14.takeoffcraft.46; open: panel.js, view3d.js.

- **K.8, model rows (`modeltakeoff/rows.js`), done.** `cc_takeoff::model_rows`: GROUPS (the 12 IFC categories with
  their class-prefix patterns and kinds), BY, KIND_UNITS, MAX_ITEMS; `group_of`; `group_rows(model, by)` for
  class/type/level/material/layer/size (each row: id from `mt:` + slug of the head + slug of type/level/size + the two
  fnv hashes of the ident; ids/cls/count/boxes/open; size {w,h} in m for doors and windows under `size`; layer thickness;
  q per kind {sum, counted, file, shape, rough, layered}; layered rows for wall/floor/roof take the element's face (side,
  plan or slope/plan) × the layer thickness for the volume; the sort: group order, other, type and storey natural, size
  w, size h — natural compare stands in for the JS numeric localeCompare); `size_text` (metric with thousands, imperial
  to the quarter inch); `group_label`/`row_label` through the caller's t; `quantity_items` (count row + each counted
  kind: unit/scale by KIND_UNITS, note parts through t, qty rounded 2/3); `quantities_file` ('cadcraft-quantities', app,
  project ≤ 200, made, items); `rows_csv` (formula guard, CRLF); `openings_schedule`/`openings_csv`; `compare` (same
  app+project by lowercase origin key; added/updated/same/gone/changes; qty compared numerically as JS === does).
  1 test (`tests/model_rows.rs`) pinned against the JS module run under node with a t-stub (constants, 15 groupOf,
  groupRows in all six modes, sizeText ×4, labels ×5, quantityItems + pick, quantitiesFile, rowsCsv, openings ×2,
  compare). Open: read.js, panel.js, view3d.js.

- **K.8, model element measure (`modeltakeoff/measure.js`), done.** `cc_takeoff::model_measure`: WELD 1e-5; `Measure` (add per
  placed geometry with a column-major 4×4 or none, stride; triangles of no area skipped; surface; signed volume per piece,
  |vol| added only when the piece is closed — the closed test welds within WELD on the round(p/WELD) grid and needs every
  edge once each direction (d sum 0, count even); open count; plan/slope for uy > 0.5; upright faces |uy| < 0.5 with their
  horizontal unit normals area-weighted cxx/cxz/czz; area-weighted centroid and exact second moments; transformed
  vertices kept once per piece for the extents; done() → tris/bbox/surface/volume (null when open)/open/plan/slope/side/
  sideExact (the oblique share 0.1)/run/thick/height/long (Jacobi eigenvector of the largest covariance eigenvalue; 1,0,0
  without area)); `measure_mesh(verts, indices, stride, matrix)`. `hypot` is the V8 form (scale by max, sqrt of the
  normalized squares). 1 test (`tests/model_measure.rs`) pinned against the JS module run under node (cube, wall, open
  triangle, matrix, stride 6, tilted roof, two pieces, empty; floats compared within 1e-9 relative). Open: read.js,
  rows.js, panel.js, view3d.js.

- **K.8, model takeoff picking (`modeltakeoff/pick.js`), done.** `cc_takeoff::model_pick`: `ray_box` (slab test: miss,
  behind, ray inside, t=0), `ray_triangle` (Möller–Trumbore both faces, t > 1e-9, the barycentric bounds), `pick_element`
  (iterate the read.js elements: no mesh or no bbox skipped, the optional skip() filter, the bbox reject, then the
  triangles with the vertex stride 6; nearest `t` wins, ties keep the earlier element; the point computed from the best
  `t`; null when nothing is hit). 1 test (`tests/model_pick.rs`) pinned against the JS module run under node (rayBox ×5,
  rayTriangle ×6, pickElement ×5). Open: read.js, measure.js, rows.js, panel.js, view3d.js.

- **K.3, the learn store (`learn.js`), complete.** With FP14.takeoffcraft.40 the rest of `learn.js` is in `learn.rs`:
  the id minting (a process-wide counter, base 36, plus floor(rand × 1296) base 36, retried while taken), `learn_symbol`
  (merge on the same name, |Δtpl.w/h| ≤ 2 and template_ncc ≥ SAME_SYMBOL → found += n, runs + 1, th, last; else a new
  symbol with the colour uppercased or #1F77B4, unit 20 chars or EA, px default 1, ft null when out of range, th 0.75;
  over 100 symbols the first with the least found goes), `symbol_used` (found += n, runs + 1, last, th rounded to 2
  places), `save_set`/`save_repeat` (a name already there is replaced in place — sets keep the item list, repeats count
  uses; otherwise a new id; the 50 limit; the 500-item / 2000-mark / 512 KiB string limits), `forget` (by id; asm by
  type:name), `forget_all` (the off switch stays), `merge_learn` (symbols/sets/repeats not had by id, symbols also by
  same name+ink, sets/repeats by name; assemblies by type+same name: jobs joined and trimmed to 200, uses = max(uses,
  jobs.length), `last` newer → last and item replaced; counts added), `read_learn` (v 1..1e6, newer refused, off true
  kept; symbols with unpackTemplate + id + unique + name + px, item colour/unit normalised, at/last ISO-checked or '';
  sets with the items through normalItem (via `model::normal_item`, components ids c1…) then setItem, empty dropped;
  asm items, components required, `j[0-9a-f]{16}` jobs, uses ≥ jobs.length; repeats with marks 1..2000 and items
  arrays, JSON string ≤ 512 KiB; the dropped count → `sx.su811.file.dropped` through the catalogue, bad/newer through
  `sx.su811.file.bad`/`newer`), `write_learn` (v, off, symbols with item/tpl copied, sets, asm through withJob unless off
  or no state, repeats); 1 test (`tests/learn2.rs`) pinned against the JS module run under node with Math.random stubbed
  to a fixed sequence (15 calls, the ids s13y/s28a/k3db/k4er/r5j2/r6o4 state compared after each group, symbolUsed ×3,
  withJob then mergeLearn/afterMerge/mergeLearn(null), forget ×4, writeLearn ×3, readLearn ×5 incl. the i18n warnings and
  11 dropped, forgetAll). Note: the JS ternary in mergeLearn's id (newId only when the id is taken) is unreachable —
  taken ids were skipped by the test just above it — so ids are kept.

- **K.3, the learn store (`learn.js`), deterministic half done.** `cc_takeoff::learn`: LEARN_VERSION, LEARN_LIMITS
  (100/50/500/500/200/50/2000/512 KiB/160/4/200), SAME_SYMBOL 0.9, KINDS; `empty_learn`, `learned_count`;
  `to_base64`/`from_base64` (the JS padding rule: base length % 4 = 0, at most two trailing '=' — a '=' in the middle is
  refused); `pack_template` (data 0…1 → bytes round(×255) clamped → base64, `{w,h,ink}`), `unpack_template` (w/h
  integers 4..160, ink length = w·h, data = bytes/255; null when damaged); `template_ncc` (over the common top-left
  overlap, means subtracted, 0 when either is blank); `set_item` (name/type/color/unit only when present, heightFt/
  waste/mat/lab `|| 0`, the optional keys conds/crew/csi/pitch/slope/thickFt/baseFt/headFt/backout copied, components
  with regenerated ids c1…); `set_plan` (add/have by type + name trim-lower-case); `job_key` (FNV-1a 64 over the sorted
  plan hashes joined by '|', two 32-bit lanes with the 0x5bd1e995 second multiplier, 'j' + 8 + 8 hex, '' without
  files); `used_assemblies` (parts + marked/given/fixed qty); `with_job` (a new list with jobs copied, the key appended
  once, uses/last/at bumped, item refreshed, a new assembly up to 500, jobs trimmed to the last 200); `rank_assemblies`
  (with_job when a state is given and not off, type/q filters, leaves out the state's own names, uses desc, last desc,
  name cmp, limit 50); `learned_rows` (symbols/sets/asm/repeats with their detail numbers, asm id type:name); `asm_id`;
  `search_scales`; `repeat_used` (uses + 1, at). 1 test (`tests/learn.rs`) pinned against the JS module run under node
  (constants, empty/learnedCount, base64 ×5 and fromBase64 ×6, packTemplate, unpackTemplate refusals + a 4×4 round
  trip, templateNcc ×4, setItem ×2, setPlan ×3, jobKey ×4, usedAssemblies, withJob ×3, rankAssemblies ×4 + null,
  learnedRows + null, asmId ×2, searchScales ×4, repeatUsed). Open: learn_symbol / save_set / save_repeat (newId with
  Math.random, now()), symbol_used, forget, merge_learn, clean_learn / read_learn / write_learn and the i18n warnings
  (`sx.su811.file.*`).

- **K.9, finishes (`quantities/finishes.js`, 0.10 BK.29/BK.39/BK.47), done.** `cc_takeoff::finishes`: FINISH_FORMAT/VERSION,
  FINISH_KINDS, SURFACES, LIMITS (500/2000/20000/80/64/200), CELL_LIMIT 250000, FLOOR_PATTERNS, TILE_DEFAULTS (density
  1.6, adhesive 4, pack 100), COAT_DEFAULTS (coats 2, cover 10, primerCover 8, cans [2.5, 10], waste 0), CAN_SIZES 6,
  FINISH_RULES; `empty_finishes`, `finish_by_id`; `clean_coat` (coats 1..20 integer, cover/primerCover >0 ≤1000, waste
  0..100, cans ≤ 6 unique positive ≥0.05 sorted; defaults for nullish); `clean_finishes(raw)` → {doc, errors}: format
  gate, each finish (id /^[A-Za-z0-9_$.:-]{1,64}$/ unique, name ≤ 80, kind, thickness 0..1e4, code, tile length/width >0
  ≤1e5, joint 0..1e3, waste 0..100, offcuts/directed only when true, density 0..20, adhesive 0..100, pack integer
  1..100000, coat via clean_coat, rolls via clean_rolls only for sheet, substrate name+thickness), the rooms (floor/
  walls/ceiling ids that exist, skirting {name,height}, start integer 1..9999, pattern brick|diagonal), the zones (id
  unique, name, room, surface, finish exist; wall band from/to with to > from and 0..1e6, walls filtered to 200;
  floor/ceiling area >0 ≤1e13), casings via clean_casings; the errors {code, at} in order, a wrong entry left out;
  `fewest_cans(litres, sizes)` (the fewest cans, of those least over; sizes desc; the last 12 free); `offcut_pool(tile)`
  → `take(pieces)`: the leftover splitting rule (cut across the way that keeps the larger piece, one joint lost each
  way), largest cuts first, fit straight or turned (turned only when not directed), smallest leftover that fits;
  `tile_count({outer, holes, tile})` (grid from the box's lowest corner, pitch = tile + joint, the cell limit →
  cut = ceil(net/pitch), whole/cut by the clipped area vs the tile area − 1e-6, clip areas by Sutherland–Hodgman);
  `tiles_to_order`; `surface_of(finish, m, {outer, holes, estimate, pattern, set_out})` → gross/deductions/net/tiles/
  substrate/volume + materials (jointLength, grout, groutKg, adhesive, spacers, pack, estimated, pieces) for tile and
  paint (area, litres, primer) for coat; the set_out callback `{shape:{outer,holes}, tile, setout:{pattern, list:false}}`
  → {whole, cut, cells, estimated, jointLength, crossings, pieces}; `room_finishes(doc, rooms, {rules, set_out})` →
  rows (floor/ceiling zones then the own finish, wall bands by the zones then the own finish on what is left, skirting
  minus the doors adjusted for the casings width, the openings list) and totals by finish (tile totals with the
  waste-based order, saved offcuts, materials/paint sums via sum_materials/sum_paint, gross/deductions/net, sorted by
  name); `sum_materials` (null when any row's field is null — grout without thickness; packs = ceil(spacers/pack));
  `sum_paint` (cans from fewest_cans). 1 test (`tests/finishes.rs`) pinned against the JS module run under node
  (constants, cleanFinishes of a full document with all refusal codes, cleanCoat ×6, fewestCans ×7, offcutPool ×5,
  tileCount ×6, tilesToOrder ×4, surfaceOf ×6 + 2 with a set_out, roomFinishes ×4 (no options, without casings, with
  rules, with a set_out), sumMaterials ×2, sumPaint ×3).

- **K.9, measurement methods (`quantities/methods.js`, BK.42), done.** `cc_takeoff::methods`: METHOD_FORMAT/VERSION,
  DEFAULT_METHOD, QUANTITIES, JUNCTION_MODES, FIELD_STATES, MASONRY_UNITS, `area_units`, the limits; `clean_method(input)`
  → { method | null, errors } (format/version gates; id /^[a-z0-9][a-z0-9._-]{0,79}$/, name ≤ 120, region ≤ 120, source
  (title required ≤ 300, publisher/edition ≤ 300, url https and ≤ 500, read YYYY-MM-DD, note ≤ 1000), review
  unchecked/checked with by/date rules and the unchecked clearing, each quantity's fields opened by the field-state rule
  (stated needs a clause ≤ 300; not stated is left; openings: minArea 0..1000 finite, unit m2|ft2, inclusive boolean with
  the default true; junctions on wall* only with mode centre|overlap|face; reveals on finish.wall only with measured
  boolean, linearUpTo 0..5000 and 0 unless measured), unknown quantity/field errors, masonry measure/waste/mortar fields
  with the unit/pct/allowancePct ranges, the errors deduped in order; `read_method_file(text)` (≤ 60000 UTF-16, JSON
  parse else "json", builtin id taken); `builtin_methods()` (the five packs validated, default first),
  `default_method()`, `find_method(id, own)`, `is_default`; `method_rule(method, quantity, m2, mm)` → { minArea (stated
  openings' minArea × AREA_UNITS[unit] × m2), inclusive, junction, reveals {measured, linearUpTo × mm}, fallback,
  unheld } named field lists; `method_masonry` → { unit, wastePct, allowancePct, fallback, unheld }; `reveals_of(...)` →
  { area, length, n } (deducted openings only, girth 2h + (window ? 2 : 1)w, length when the depth ≤ linearUpTo else
  area); TEXT (43 English strings) and method_line / method_rule_text / method_masonry_text in English (the JS tr
  callback is not carried). 1 test (`tests/methods.rs`) pinned against the JS module run under node (constants, TEXT,
  8 cleanMethod cases, 9 methodRule cases with m2/mm factors, 4 methodMasonry, 6 revealsOf, 6 readMethodFile,
  findMethod/isDefault, 4 method_line, 15 rule texts, 4 masonry texts).

- **K.9, measurement-method packs (`quantities/method-packs.js`), data done.** `cc_takeoff::method_packs`: the five packs
  verbatim in `method_packs.json` (embedded), `packs()` → the array in JS order, `pack_ids()` → cadcraft-default,
  rics-nrm2-2021, aaqs-africa-2015, is-1200-1976, us-bia-tn10-2009; each pack {format cadcraft-measurement-method,
  version 1, id, name, region, source {title, publisher, edition, url, read, note}, review {state}, quantities
  {wall.side/floor/finish.wall/finish.ceiling}, masonry {measure?, waste?, mortar?}} with the unconfirmed entries kept as
  authored. 1 test (`tests/method_packs.rs`) pinned against the JS module run under node (the whole data, the ids, spot
  fields). The engine that resolves a pack into the rule `rules.rs` takes (`methods.js`) is open.

- **K.9, measuring rules (`quantities/rules.js`, BK.11/BK.84), done.** `cc_takeoff::rules`: RULE_VERSION 1; `rules()` →
  the four stated rules (wall.side, floor, finish.wall, finish.ceiling) each {id, gross, deductions, net, text "Gross: …
  Deductions: … Net: …"}; `rule_text(id)` ('' unknown); `measure(gross, deductions)` → {gross, deductions, net} (only
  positive finite numbers; a list or a single value; deductions never exceed gross); `deducts(area, rule)` (minArea > 0
  else true; within min·2e-4 → inclusive === false; else area > min); `wall_side({length, height, gross, openings, rule,
  cut})` (openings with a non-null id once by id; area or width×height; with a rule an opening not above the minimum stays
  in (kept / keptArea); gross wins over length×height; cut taken off the gross; when a rule or a cut is present the
  junctions / deducted / notDeducted / notDeductedArea fields are added); `outline_area(outer, holes, rule)` (holes as
  one or a list, filtered by deducts with a rule); `finish_faces(layers)` (finish layers with t > 0 that are not a
  cavity, outside the cores: {index, mat, materialId, side exterior|interior}); `add_measures(list)` (sums, truthy
  measures only). 1 test (`tests/rules.rs`) pinned against the JS module run under node (RULES text, 7 measure cases, 8
  wallSide cases, 6 deducts, 4 outlineArea, 5 finishFaces, 3 addMeasures).

- **K.9, curtains and blinds (`quantities/curtains.js`, 0.13 MW.54), done.** `cc_takeoff::curtains`: CURTAIN_FORMAT,
  CHOICES, ENDS, FITS, CURTAIN_DEFAULTS (past 150, above 100, end floor, below 150, floorGap 10, fullness 2, fabricWidth
  1400, hem 150, heading 100, sideHem 50, hookSpacing 100, shareGap 300, pair false, blind inside/50/75/5);
  `choice_for(doc, win)` (doc.windows key in CHOICES else door ? none : curtain); `clean_curtain_settings` (each field a
  number in its range — lengths 0..1e5 with fabricWidth/hookSpacing above 0, fullness above 0 up to 10 — else the default;
  end/fit words; pair only when `=== true`); `empty_curtains`; `clean_curtains` → { doc, errors: [{code, at}] } (format
  error stops; a key empty or > 64 UTF-16 gives 'window' with the key sliced to 40; a non-choice gives 'choice');
  `group_rods` (windows of one wall sorted by offset then width, sharing when the gap < shareGap, rod rounded from
  right − left + 2·past, top the highest sill+height, sill the lowest); `curtain_for` (group or single window; rodHeight
  capped at the room's height when present; hangsTo floor/sill/below; drop; widths = max(n, ceil((rod·fullness +
  2·sideHem·n)/fabricWidth)) rounded up to a multiple of n when n > 1; cut, fabric, tape, hooks = ceil(tape/hookSpacing)
  + n; panels); `blind_for` (over: width+2·side/height+top, else width−2·inset clamped at 0/height); `curtain_rows`
  (rooms → edges → openings with a key, wall order, curtain groups then blinds, each with its sums). 1 test
  (`tests/curtains.rs`) pinned against the JS module run under node (constants, 4 settings cases, empty, 4 clean cases
  with errors, choiceFor, 2 groups, 6 curtainFor cases, 3 blindFor, curtainRows with a door and a keyless opening, empty
  rooms).

- **K.9, wallpaper rolls (`quantities/rolls.js`, 0.13 MW.53), done.** `cc_takeoff::rolls`: MATCHES (none/straight/half),
  `clean_rolls` ({width, length, repeat, match, trim}; width (0, 1e5], length (0, 1e8], repeat/trim [0, 1e5], match absent →
  none); `strips_for(room, finish, start_edge, zones)` — the walk from the start edge (integer > 0 < n else 0) in strips
  one roll wide, a wall's height min(room, edge) or the room's, free height after the zones' bands (sort/merge, clip to
  [0, H]), zones with wall lists; walks of free walls, the last strip of a walk whole; per strip {col, room, wall, phase
  (half-drop: odd col = 1), kind, length}: full = free + trim; partial-height walls and strips crossing a corner full;
  a strip wholly within an opening: above (H − sill − height) and/or below (sill unless a door), each + trim; columns and
  short counts; `cut_plan(strips, rolls)` — the roll_short error {need, have}, the mark (open when repeat 0 or match
  none; else the next multiple of the repeat plus the half-drop phase for odd strips), full strips in order from the roll
  in use (first roll opened), then the short pieces into the earlier rolls from the first, labels "n", "n ↑", "n ↓",
  pieces {strip, label, room, wall, kind, length, at}, rolls {n, pieces, left}, count/used/waste/wastePct. 1 test
  (`tests/rolls.rs`) pinned against the JS module run under node (10 clean cases, 7 strips_for cases — a door, two
  windows, a partial-height wall, zones by wall and by band, start edge 2, no rolls — 4 cut_plan cases).

- **K.9, wall junctions (`quantities/junctions.js`, BK.42), done.** `cc_takeoff::junctions`: `junction_cuts(walls, tol)` →
  a JSON object id → { face: {length, area}, overlap: {length, area}, ends: [{with, kind, length}] } in the walls order
  (a duplicate id resets its entry): each wall end against the other walls (not parallel within MIN_SIN 0.2, the end in
  or on the other's body by t/2 + tol, along within the run ± W/2 + tol; near an end → corner else tee, the largest
  single cut; two collinear walls through → tee), corner cuts count toward face only, tee cuts toward both; walls that
  cross (both crossing points inside each run by the other's t/2 + tol) lose the other's thickness / |sin| on face, the
  thinner (same thickness: later) also on overlap; height = the lower of the two; area = length × height. `cut_for(cuts,
  id, mode)` → the face or overlap object, zeros for centre/unknown. 1 test (`tests/junctions.rs`) pinned against the JS
  module run under node (a corner + T + crossing set, tol 2, empty/null walls, cutFor).

- **K.9, casings (`quantities/casings.js`, 0.14 MW.220), done.** `cc_takeoff::casings`: CASING_DEFAULTS (60/2400/115,
  windows false), `clean_casings` (null unless an object; width 1–1000, stock 100–30000, frame 1–2000; nullish → default;
  windows only when `=== true`), `stock_pieces(cuts, stock)` (cut pieces ≤ 1e-6·stock ignored, a piece longer than the
  stock joined from whole lengths, the rest longest-first into the first room that fits), and
  `casings_of(openings, settings)` → { rows, cuts, length, pieces, jambLength } (doors, and windows only when counted;
  sides 1 for an outside wall else 2; a face = 2 legs (height + casing width) and a head (width + 2×casing width); one
  face's length 2h + w + 2·width; jamb extension { length: 2h + w, width: wall − frame depth } only when above 0.5; the
  opening's own frame depth wins over the setting; the null-settings shape keeps the JS key order). 1 test
  (`tests/casings.rs`) pinned against the JS module run under node (defaults, 9 clean cases, 8 stock pieces, four
  casings_of cases).

- **K.9, typed data (`quantities/typedata.js`), done.** `cc_takeoff::typedata`: the basis lists (RATE_BASES 5,
  MASONRY_BASES 3, ALL_BASES 8) and BASIS_LABEL, LIMITS (name 100, size 5000, joint 100, amount 1e9, waste 100, extra 300);
  `clean_type_data(input)` → { data, errors } — null for null, ['format'] for a non-object, and per section: unit (any of
  name/size/waste present → name required ≤ 100, sizes finite in (0, 5000], waste in [0, 100] with 0 kept), mortar (name
  required, joint in [0, 100] kept only above 0, extra in [0, 300] kept only above 0), rate (amount in [0, 1e9], currency
  /^[A-Z]{3}$/ after upper-casing, basis in ALL_BASES), the duplicate errors removed in first-seen order, data null when
  any error or nothing present; `rate_quantity(basis, net_area, length, count, units, mortar)` (unit/k/m3/m2/ft2/m/ft/each,
  304.8 mm per foot, mm³ → m³); `money` (the EPSILON nudge + JS round to the cent); `rate_amount(rate, measured)` (null
  without a finite amount or known basis); `unit_text`/`mortar_text` (with a caller fmt_len or the default "<n> mm"),
  `rate_text` and `amount_text` (JS toFixed(2)). 1 test (`tests/typedata.rs`) pinned against the JS module run under node
  (18 clean_type_data cases, every basis, the money values, rate_amount, the texts).

- **K.9, quantities (`quantities/masonry.js`), in part.** `cc_takeoff::masonry`: `masonry_leaves(layers)` (the layers
  flagged `masonry` that are not cavities and have a thickness; none flagged → the core's material layers each marked
  `assumed`), `units_per_area(unit, joint)` (1 / ((L+j)(H+j)), 0 without L and H), `widths_across(leaf_t, unit, joint)`
  (rounded half up to a whole ≥ 1; 1 without a unit width) and `masonry_of(data, layers, net_area, waste, allowance)` →
  null without a unit size, else { perArea, perM2, perFt2, leaves (index, t, mat, across, units, mortar with the extra
  and allowance, assumed), unitsNet, wastePct, wasteFrom (type | method | none), units, unitsOrder (ceil − 1e-9), mortar
  (null without a unit width or leaves), extraPct, allowancePct, assumedLeaves }. 1 test (`tests/masonry.rs`) pinned
  against the JS module run under node. Open: the other quantities modules (methods, typedata, finishes, casings,
  junctions, rolls, curtains, rules, method-packs) and the schedules UI.

- **K.5, count everything (0.8 EG.67), in part.** `cc_takeoff::matchbox` (`match.js` pure): `iou`, `suppress`
  (finds at a threshold, best score first, same-sheet overlap > maxOverlap dropped), `work_scale`.
  `cc_takeoff::legend` (`legend.js` pure): `group_labels` (text pieces → one label per legend row: pieces on a line
  joined by height/gap, a wrapped line joined under its start up to 4 lines, cleaned text cut to 80), `likeness` (the
  best normalized correlation over ±1 px shifts), `keep_best` (overlapping finds of one symbol collapsed with
  `matchbox::suppress` at the first hit's entry threshold; a spot two symbols match goes to the higher score with the
  mix-up counted `a|b`), `tally` (total/bySheet/sheets/all, rejected hits skipped), `render_scales`, `run_scale`.
  `cc_takeoff::countall` (`countall.js` pure): `decide` (score filter by a per-entry threshold, keep_best, tally),
  `without` (indices turned off), `plan_items` (entry → its existing COUNT item by name or a new "Symbol <id>"; marks
  around each find, a hand mark within `near` of a find on the same sheet counted as already there), `sheet_links`.
  One test (`tests/countall.rs`) pinned against the JS modules run under node (labels, likeness, scales, keepBest,
  tally, decide at three thresholds, without, planItems with and without `near`, sheetLinks, suppress, workScale).
  The image parts (`to_ink`, `crop`, `rotate`, `blur`, `trim`, `template_problem`, `integrals`, `find_symbol`),
  `legend.js`'s `strip_rules`/`read_legend`/`search_sheet`/`distinct_turns`, `run_count_all`, the page side
  (`cc_io_takeoff::countall_page`) and the panel (`cc_ui_egui::countall_ui`, TAK-005 above) have since landed.
  Open: `learn*.js` (Auto count's local memory and the saved condition sets).

- **K.2, unit lists and preferences (0.7/0.9, shared `lib/units`), in part.** `cc_takeoff::unittable` is
  `unit-table.js`: the 69 units (KINDS, base, units_of, unit, factor, exact), `convert`/`to_base`/`from_base`,
  `angle_to_slope`/`slope_to_angle`, `unit_of_mark`, `unit_name`, `by_insunits`/`insunits_of`, `num_text`,
  `read_number`, `parse`/`parse_to` (compound feet-inches, mixed numbers, the error codes) and `format` (FormatOpts);
  `cc_takeoff::unitprefs` is `unit-prefs.js` (`UnitPrefs` from_stored/stored, units_on, is_on, star_of, set_on,
  set_star, reset, choices, default_unit; the `cc-units` JSON). Both are the shared canonical modules (the same as
  MarkupCraft carries — hoist at integration). Tests: `tests/unittable.rs` (2), `tests/unittable_parse.rs` (2),
  `tests/unitprefs.rs` (1), ported from the markups' JS oracles. Open: the unit-settings dialog UI, scales-ui (the
  1:75 / 1:150 presets), areas-ui, Show lengths as wiring; lencalc is already in.

- **K.9, the worksheet engine (0.10, shared `lib/worksheet`), in part.** `cc_takeoff::worksheet` is `worksheet.js`: the
  formula language (tokenizer, `parse_expr` with the precedence and the 16 functions, `eval_expr`, the AST — the same
  module MarkupCraft carries), `clean_worksheet` (untrusted: the `w<N>` id, the source against the host's list, the 40
  columns with label/expr/total/dec, the group/filter only when they parse, the sort inside the columns, onSheet),
  `run_worksheet` (the filter, the group lines with the sorted groups and a subtotal per group with a total column, the
  sort with numbers first and localeCompare text, the per-column totals sum/count/avg/min/max, a parse error as an
  `#ERR` cell and a listed error, the `fit` rounding as `Number(v.toFixed(dec))`), `fields_of`, `to_csv` (formula-guarded
  cells, `\r\n` rows, the total label), `to_xlsx_sheet` (the head/total styles, the column widths, the name rules) and
  `table_layout` (the ruled grid in paper mm: the strokes, the texts with their fit ellipsis, the right alignment of
  numbers, the bold head/total, the height). One test (`tests/worksheet.rs`) pinned against the JS module run under
  node (a grouped/filtered/sorted sheet with all the total kinds, a formula error, CSV/XLSX/layout, a second sheet, the
  clean-up edge cases). Open: `tables/formula.js` (formulas as worked-out columns), the quantities engines, the
  schedules UI. `tables/formula.js` is in too (FP14.takeoffcraft.26): `cc_takeoff::tables_formula` — `clean_formulas`
  (untrusted: the label/expr tidy, ≤12 formulas, unique labels (case-folded), the `^[a-z0-9][a-z0-9-]{0,39}$` id or the
  slug with -2, -3 for repeats, the unit only when known, decimals 0–6; unique ids; the loop check over the label
  graph, a formula naming itself kept), `names_of` (id, bare heading, heading, a property's name, an earlier formula's
  label), `check_formula` ({kind} from the result's power — a bool or text is 'text'; {error}), `with_formulas` (a column
  per formula: the power arithmetic, a literal taking its neighbour's power, units errors, lengths raised to a written
  whole power only, round in the formula's unit, min/max with the pick rule, if with the iftest/ifmix rules, chained
  formulas; bool columns as vals 1/0 with the yes/no words; a failing formula gets its word (units?/÷0/not a number/
  error) in every cell plus an error entry with the code; the appended totals and totalVals for the summed kinds) and
  `describe_error` (the English words for the code, the units verbs, the `{name}`/`{at}` fills). Test
  `tests/tables_formula.rs` pinned against the JS module run under node (two formula runs of 12 formulas each, 25
  formulas cleaned, 8 check_formula cases, names_of, 31 describe_error cases).

- **K.10, the office layout of the estimate (0.10 BK.149), in part.** `cc_takeoff::tables` is the one layout engine
  (`tables/table.js`, the shared canonical module: clean_layout, clean_standard, with_standard, apply_layout,
  figure_ids, to_matrix, to_csv, to_tsv, to_sheet, elements_sheet — the same engine MarkupCraft carries);
  `cc_takeoff::defaults` is the Default Policies hook (a provider trait, `set_defaults`, `has_defaults`, `policy`,
  `policy_source`, `schedule_standard` from the four all.schedule.* policies); `cc_takeoff::estimate_layout` is
  `estimate-layout.js`: `estimate_table` (the type column from the item or the row, the subcontract group, the money
  cells and the blanks of an error row, the type order), `sheet_table` (by sheet, first-seen order), `lay_out` (the
  standard applied through `with_standard`, the money/count formats, the total/subtotal/no-value words, the plan of
  group/row/subtotal lines with their summed columns, the heading mode and `case_of`), `estimate_layout`,
  `sheet_layout` and `layout_answer` (the assistant answer or null when no standard is set). One test
  (`tests/estimate_layout.rs`) pinned against the JS module run under node (the tables, the standard, the full laid
  result, the plan, the assistant answer and the no-standard case). Open: missing rates (`estimate-*.js`), sign-off,
  the estimate layout UI/commands, the layout in the CSV/XLSX exports.

- **K.18, quantities from another app (0.6 TK.5+, 0.12 CL).** `cc_takeoff::fixedqty` is `fixedqty.js`: `read_quantities`
  (the `cadcraft-quantities` format/version/app checks, item keys, the fixed unit list, qty 0..1e12 and whole numbers for
  `as: count`, the skipped count, the 500-item cap, duplicate keys, the `made` ISO check), `find_imported` (same app,
  project and key, case-insensitive), `import_quantities` (one undo step: new keys become typed quantities or 0.12 count
  items with `given` and the origin, a known key updates its qty and unit in place keeping the estimator's name, a count
  follows the file's name/count, `same`/`unitChanged`/`ids`, nothing new → no undo step) and `origin_text` (the
  "From CivilCraft, …" words from the catalog). Two tests (`tests/fixedqty.rs`) — the read cases and the import/update/
  re-run/count cases pinned against the JS module run under node (FP14.takeoffcraft.14). Open: the commands/UI, the
  `note` field on items, the other import paths and the tag-schedule CSV (`tagqty`).

- **K.17, typed quantities (0.6 TK.5+): the `fixed` item type.** `fixed` is now a fourth item type in `cc_takeoff::model`:
  `kinds_of` returns none for it (so a mark on it is refused, and an item with marks cannot become one via `update_item`'s
  `err.item.type` guard); `vars_of("fixed")` is `Q`; `normal_item` keeps its own `qty` (0..1e12, else 0), a valid bid
  `area` id (40 chars, letters/digits/_/-) and a cleaned `origin` (`clean_origin`: `{app, project, key, at}` with the key
  and ISO-time rules), and drops its second conditions; the estimate emits the item's row at that quantity with waste
  (`qtyW`, `matExt`, `labExt`, `total`) and carries the `origin`; `update_item` validates the area against the areas list
  and removes `qty`/`area`/`origin` when a type change leaves them behind; `remove_area` also clears typed quantities'
  area; `units_for("fixed")` is `LS EA CY m³ LF m SF SY SQ m²`, default `LS`; the library's `type_of_unit` skips
  `fixed` as the JS does. Four tests (`tests/fixed_items.rs`). The quantities now follow the JS: `Q.fixed` holds a
  typed quantity's qty after the bid area / exclude filter (like a mark: out of another area, or an add alternate's
  area, is 0) and the estimate and item variables use it; a 0.12 count item's `given` (whole number 0..1e12, with its
  origin) is kept in `normal_item`, shown on the estimate row (`given`, `origin`), added to the count before any marks
  (dropped when an area filter is on), and removed by `update_item` when absent. Open: `note`, the typed-quantity
  commands/UI, and the `fixedqty`/tag-schedule imports and bid leveling that build on it.

- **K.16, length arithmetic (0.6 DF.3, the shared `lencalc.js`).** `cc_takeoff::lencalc`: `calc` (a recursive-descent
  parser over a tokenizer that keeps a length's own marks — mixed numbers `4-7/16`, feet-inches `12'-6"`, fractions
  `3/4"`, exponents `1.5e-3`, spaces inside a length — with × ÷ − – read as * / - -; a table of abs/round/ceil/floor
  keeping the unit; plain numbers as a factor or a length by `plain`; unit powers 0/1 with an area and a ratio refused;
  a depth and a length limit; the optional name lookup with `=`, `broken`/`name`, the `number` on a plain result; the
  error codes with their position and text), `names_in` and `has_arithmetic`. Three tests (`tests/lencalc.rs`) pinned
  against the JS module run under node with the same atom and name lookup (FP14.takeoffcraft.11). Open: using it in the
  typed-length entries (the app's own fast path and atom).

- **K.13, the carbon factor table (0.8 EG.14).** `cc_takeoff::carbon_factors` is TakeoffCraft 0.14.0's
  `carbon-factors.js`: the 19 starter rows (`carbon_starter.json`, every one `checked: false`, `STARTER_LABEL` beside
  them), `clean_row` (ids, keywords, IFC classes, basis, density, a1a3/a4/a5 with the error codes and range checks,
  text lengths), `merge_table` (the starter rows with the person's rows laid over the same id; `origin` starter /
  edited / yours), `table_json` / `read_table_json` and `table_csv` / `read_table_csv` (formula-looking cells guarded,
  the reader's own CSV with line numbers, duplicates and the header check), `match_row` (the longest keyword found at a
  word, a plural s/es allowed; a row with classes must fit the class, the standard-case suffix stripped), `norm` and
  `guard`/`unguard`. Three tests (`tests/carbon_factors.rs`) pinned against the JS module run under node
  `carbon.rs` is the rest of `carbon.js`: `empty_carbon` / `read_carbon` (untrusted, 200 rows / 2,000 picks, modules
  filtered) / `write_carbon`, `table_of`, `basis_of` (LF, m, SF, SY, SQ, ac, m², ha, EA, CY, m³), `in_basis` (the wall
  area and the density cases), `calc_carbon` (lines sorted by kg; left with nofactor/unit/noqty and need/row; total,
  unchecked; the A4/A5 modules), `carbon_csv`, and the 5D price table (`price_rows` with unit/norate skips, slugs and
  waste; `price_table_json` / `price_table_csv`). Six tests (`tests/carbon_factors.rs`, `tests/carbon.rs`) pinned against
  the JS module run under node (FP14.takeoffcraft.9, .10). Open: the carbon/5D UI panel and the commands.

- **K.11, quantity changes: the engine (MW.354).** `cc_takeoff::qchanges` is TakeoffCraft 0.14.0's `qchanges.js` so
  far: `snapshot_of` (one line per estimate row with a quantity: key by item and condition/component, qty to 6 decimals,
  money in whole cents, rated, the owner of a component and the condition); `diff` (lines matched by key and, between
  two different files, by name and unit; `new` / `gone` / `changed` / `same`; diff, percent, money; the totals with the
  sum of money, counts and the net change per unit; `hide_unchanged`); and `clean_qchg` (the record kept in the project
  file: the before snapshot sliced to 8,000 lines, the kind fallback, long strings cut, the two revisions cleaned).
  `changes_csv` (the table as a CSV file: the title/From/To/Worked-out head, the item table, the foot with the net
  change, the counts and the two estimate totals; CRLF; cells quoted for commas, quotes and a leading formula sign) and
  `changes_rows` (the same table as worksheet rows: bold head cells, qty/money cell styles, blank rows) with the word
  table and its overrides. Three tests (`tests/qchanges.rs`) pinned against the JS module run under node on the same
  estimates (FP14.takeoffcraft.7, .8). Open: `changesPdf` (the PDF writer), the compare panel, the project storage (the
  record in the same undo step as the move) and the commands.

- **K.4, supplier stock: the engine, in part (0.8).** `cc_takeoff::supply` is TakeoffCraft 0.14.0's `supply.js` so far:
  `parse_stock` and `parse_lead` (the stock and lead-time words incl. ranges, weeks/months/business days, backorder),
  `read_supply_csv` / `read_supply_rows` (the header columns, quoted money in 1/10000 $, the refusals and warnings),
  the project-file part (`empty_supply`, `read_supply` validating untrusted data, `write_supply`, `add_source` with the
  matching rows first and the 5-file / 2,000-row limits), `needs_of` (the estimate's rows with waste; fixed items,
  errors and zero quantities left out), `check` (the best row per need by same name / SKU in the name / one name inside
  the other, most stock on a tie; status ok / short / late / unknown / unit; unmatched; critical = the longest short or
  late wait; leadDays), `problems_of` (the shared problems shape: supply.short warning, supply.lead note, the backorder
  key) and `library_prices` (same-name/SKU/similar matches with the unit; a new material rate and where it came from;
  skipped: noprice / unit / similar). Five tests (`tests/supply.rs`) pinned against the JS module run under node on the
  same cases (FP14.takeoffcraft.5, .6). Open: the Supply panel, the order list CSV, the project storage and the commands.

- **K.3, price memory: the engine (0.8).** `cc_takeoff::prices` is TakeoffCraft 0.14.0's `prices.js`: `key_of` (lower
  case, NFKD without combining marks, letters and digits), `empty_store` / `read_store` (untrusted storage validated) /
  `write_store`, `used_priced`, `record_job` (a saved takeoff's priced, used items become the job's observations; saving
  it again replaces its own; up to 12 jobs a name), `stats_of` (last, median, min, max), `find` (exact and similar names),
  `plan` (what the memory would set; items of another unit are skipped and reported), `forget`, `clear` and `count`. The
  three tests (`tests/prices.rs`) were pinned against the JS module run under node on the same cases (FP14.takeoffcraft.4).
  The page side landed in TAK-007 (`docs/gaps.md` "Against 0.16.0"): the Prices panel (`cc_ui_egui::pricesui`), Use
  last / Use typical / Price unpriced items from memory, Learn from a past takeoff (the file read), the saved-jobs
  writer on the project save and the persistence in the window's shared store (the JS keeps it in the browser's
  `localStorage`, never in the takeoff file); `prices_list`/`prices_apply` read the store. Open: the commands
  (agents.js registers none for price memory either).

- **K.7, pick linework to measure: the engine (0.8).** `cc_takeoff::pickpath` is TakeoffCraft 0.14.0's
  `pickpath.js`: `candidates_at` (the paths near the pointer, nearest first), `chain_from` (the seed and everything
  joined to it end to end within the gap; at a junction the way that bends least is followed), `loops_around` (closed
  paths with the point inside, smallest first), `trim_last`, `path_points`, `path_length`, `path_area`, `inside` and
  `step_gap`. It reads the Rust `SnapIndex` (a `seg_at` accessor was added). Two tests ported from the JS "Pick
  linework to measure" section (FP14.takeoffcraft.3). Open: the pick tool in the sheet view, DWG/DXF opening as
  sheets, the CAD count and set tools (the rest of K.7).

- **K.12, arc methods: the engine (0.9).** `cc_takeoff::arcs` is TakeoffCraft 0.14.0's `arcs/arcs.js` (lib/arcs, also
  the shared solver): `circle3`, `arc_through`, `solve` for the eleven methods (Continue included), `pointer_value`,
  `drag`, `sweep`, the three points and the end tangent. `cc_takeoff::arcmethods` is `arcmethods.js`: the ten methods in
  menu order, `asks`/`next_role`, `finish` (the new end and bulge through the three points), `preview`, `click_value`,
  `typed_value` (degrees, lengths in the sheet's calibrated units, directions as seen, the mirrored sheet handled) and
  `handedness`. Four tests ported from the JS "Ten arc methods" section (FP14.takeoffcraft.2). Open: the sheet bar's
  Arc method box and the ten-method tool (`arc-mode-ui.js`), the prompt words in the tool, and the run/area/cut-out
  drawing using it.

## Against 0.14.0

The plan is [forward-port-0.14.0.md](forward-port-0.14.0.md). Each item says what landed and what it leaves open. The
commands ask on the command line: none of 0.14.0's new dialogs and panels is built.

The seven app forward-port branches are merged on `feat/fp-suite-0.14`; their own gap sections below/above carry the
app-specific open items. See [suite-0.14.md](suite-0.14.md) for the merge stack and current verification boundary.

### DetailCraft (FP14.detailcraft)

The plan is [forward-port-detailcraft-0.14.md](forward-port-detailcraft-0.14.md). DetailCraft's Rust tree was complete
at 0.5; these are the slices brought forward from `detailcraft-v0.12.1` and `detailcraft-v0.14.0`.

- **D16, full 0.14.0 catalog overlay (FP14.detailcraft.14).** `assets/lang/detailcraft/0.14.0/{en,es-MX}.json` now holds
  every key DetailCraft 0.14.0's catalogs add to or change from 0.5's (3,019 en, 2,741 es-MX; the 11 changed English
  strings included), laid over the 0.5 and 0.12.1 catalogs at run time; the i18n test checks a changed string wins.
- **D1, release catalogs and help (FP14.detailcraft.1).** The 0.12.1 and 0.14.0 language additions are in
  `assets/lang/detailcraft/{0.12.1,0.14.0}/{en,es-MX}.json` (keys and texts unchanged: 2,254 + 754 English keys,
  2,208 + 533 es-MX keys) and are laid over the frozen 0.5 catalogs in `cc_detail::i18n` (the later release wins for a
  key 0.5 lacks; 0.5 texts stay where the 0.5 file has the key). All 33 new English help topics are in
  `studio/ui-egui/help/detailcraft/` and in `help_files.rs`. Open: the existing 0.5 help topics' 0.14 wording and the
  translated help catalogs; the UI panels that the new topics describe wait for their slices.
- **D2, elevation depth (FP14.detailcraft.2).** `cc_detail::elevdepth` ports `elevdepth.js` (`ELEV_DEPTH_DEFAULT/MIN/MAX`,
  `clean_elev_depth`, `elev_depth_of`); `Tx::set_elev_depth` / `set_grid_depth` edit the project default and one grid
  line's depth in one undo step with the reference's refusals (`model.err.elevdepth`, `model.err.elevdepth-grid`),
  `set_grids` keeps a line's depth by label, `read_model` keeps valid depths and drops bad ones, and the elevation sheet
  uses the depth for its band, footing filter and sub-title. The 3D elevation cut planes and clipping in `detailview`
  follow it, and the command `detail.elevdepth` edits `default=<mm>`, `x:<label>=<mm>`, `y:<label>=<mm>` (empty clears).
  Tests: 3 (helper, model edits/undo/save/read, drawing band). Open: the view-bar depth input and the Settings elevation
  depth rows; the 3D view's own `setDepth` live update (the cut is recomputed from state on view change).
- **D3, rebar congestion (FP14.detailcraft.3).** `cc_detail::congestion` ports `congestion.js` function for function:
  `clear_need` (ACI 318-19 25.2.1 and BS/EN 1992-1-1 8.2), the footing plan grid over mat bars, starters and hook legs
  with the reference's cell sizing and bar rectangles, `tight_share`, the `heat` ramp and `congestion_problems` in the
  shared Problems shape. The command `detail.congestion` runs the map for one footing or all and puts the worst
  place's message and report lines in the window. Tests: 3 (clear spacing need; normal and tight mats plus Problems;
  aggregate/vibrator/starters/hooks/heat and the 20 m footing's cell bound). Open: the Congestion panel and map drawing
  and the aggregate/vibrator fields (the command uses the reference defaults; the model function takes `Opts`).
- **D4, plant steel (FP14.detailcraft.4).** `cc_detail::plantsteel` ports `plantsteel/plantsteel.js`: the OSHA and ISO
  rule sets with every citation and checked level, `defaults` for rack/platform/guard/ladder in EN and AISC sections,
  `clean` with the reference's limits and defaults, `build` for all four kinds (stable member/part keys, deck panels
  and openings, guard rails/posts/toe plates/gaps, ladder stiles/rungs/cages and problems/notes), `cut_list` and
  `cut_list_csv`, `platform_edges` and `count_members`. The host passes its section table (`ProfileInfo`) and a
  `Lookup` of other plant records; tests use the JS test's hand-worked section stand-in. `detail.plantsteel` builds a
  default record of the chosen kind and reports member/part/kg counts and problem codes. Tests: 3, ported from
  `tests/lib/plantsteel/test/plantsteel.test.mjs`. Open: the Plant panel and dialogs, placing plant records in the model
  (`model.plant` records with `gen` tags), build.js integration into real members/parts and the edits and undo labels.
  `model.js`'s model-file reading and saving of `plant` records (and of the member `gen` tags they name) is in
  `cc_detail::model` since DET-022.
- **D5, My objects folder tree (FP14.detailcraft.5).** `cc_detail::myobjects` ports the shared `myobjects/folders.js`:
  `clean_path`, `clean_name`, `base_name`, `parent_of`, `join`, `depth_of`, `within`, `folder_paths`, `build_tree`,
  `objects_in`, `plan_move_object`, `plan_move_folder`, `plan_drop_folder`, `plan_remove_folder`, `apply_plan`, `search`
  and `still_empty` as JSON plan values. One test ported from `tests/tools/modelcraft-test/test-myobjects-folders.mjs`.
  Open: the My objects panel and `MyObjectsClient` network/sign-in, `keep-store.js` (IndexedDB is browser-only; the
  sizes helper is portable), the app's own `uses` (Place as a picture needs reference pictures), and the shared
  `my-objects.js` UI.
- **D9, reinforced-concrete helpers (FP14.detailcraft.7).** `cc_detail::rc::bars` ports `rc/bars.js` (bends and hook
  tails with the ACI/EC2 clauses, segments/centre length/legs/out dims/cut length/tessellate and the closed tie);
  `rc::setout` ports `setout.js` (`cleanRule` and the fixed/max/nAt/clear rules with refusals); `rc::schedule` ports
  `schedule.js` (marks by element kind, file marks, rows and `byElement`); `rc::laps` ports `laps.js` (`cleanLapPlan`,
  `lapShare`, `lapShift`, `planRun` with equal/stagger/at modes and free zones, the equal-step pieces and `lapMarks`).
  Tests: 3 (values from the JS module under node and the JS documents' hand values). Open: `rc/anchorage.js`,
  `rc/elements.js`, `rc/loose.js`, `rc/mesh.js`, `rc/sheets.js`, `rc-detail.js` and the model/UI integration of RC
  elements; `app/rc/setout.js` has no command/UI path yet.
- **D10, ASCE 7 wind, seismic and combinations (FP14.detailcraft.8).** `cc_detail::wind_asce7` ports `kz`, `ke`, `kzt`,
  `velocityPressure` and `windStories` (storey bands, minimum wall load, internal pressure, leeward/side pressures,
  warnings); `seismic_asce7` ports `faOf`/`fvOf`, `designValues` (7-16 tables and 7-22 values, site-specific exception),
  `SYSTEMS`/`systemById`, `IE`, `usgsUrl` and `parseUsgs`; `spectrum_asce7` ports the two-period and multi-period
  `designSpectrum` and `spectrumPoints`; `frame_combos` ports LRFD/ASD `asce7Combos` with wind/seismic cases,
  vertical effect, overstrength and dedup. Four tests ported from `tests/tools/frame/test-wind-seismic.mjs` (published
  worked examples, closed forms, combos). Open: `windCase` / `loads-asce7.js` (`floorCase`, `approxPeriod`,
  `seismicCs`, `elf`, `cleanLoads`), the loads panel/UI, the frame solver and design checks.
- **D11, shaped plates and cutting DXF (FP14.detailcraft.9).** `cc_detail::plate_shape` ports the geometry of
  `plate.js`: arc/bulge helpers (`arcOf`, `bulgeFromRadius`, `radiusOf`, `bulgeThrough`), exact loop area/length/box,
  `outlineArea`/`outlinePerimeter`, tessellation, loop reversal and point-in-polygon, `cleanLoop`/`cleanOutline` (the
  limits, arc/point/area/crossing/cutout checks), `fitOutline`, `rectOutline`, `isRectangle`, `lengthAxis`,
  `outlineOf`, `centroid`, `mirrorOutline` and `canonicalPlate`'s signature. `cc_detail::cutfile` ports `plateDxf`
  (DXF R12, OUTLINE / CUTOUTS / HOLES) and `cutFiles` (safe names). Two tests ported from `test-detailcraft-fx852.mjs`.
  Open: `plateFromWorld`, `worldLoops`, `worldCorners`, `rotationFor` and the world placement path; the model's
  `outline` field (add/update member, version 3 files, read/write, weights/marks/holes/drawings/NC/IFC/clipboard), the
  builtup beam, and any plate UI/command.
- **D12, RC section and ACI 318-19 checks (FP14.detailcraft.10).** `cc_detail::rc::section` ports `rectBars`,
  `perimeterBars`, `layersFor`, `forcesAt` and `neutralAxisForP`; `rc::aci318` ports `beta1`,
  `phiAxialFlexure`, `material`, `beamFlexure` (layers or bars, singly and doubly reinforced, As,min, ductility),
  `requiredAs`, `beamShear` (Vc (a)/(b)/(c), Av,min, spacing, section size, caps), `interaction` (c sweep plus balanced
  and tension-controlled points, Pn,max caps), `pmRatio` and `torsionThreshold`. Two tests ported from the hand-worked
  assertions in `tests/tools/frame/test-rc.mjs`. Open: `rc-design.js` (member checks from the frame solution,
  magnification, slenderness, Bresler biaxial), `frame-concrete.js`, `frame-model/solve` and the RC/concrete panel.
- **D13, connection templates and column stiffener parameters (FP14.detailcraft.11).** `cc_detail::conn_templates`
  ports `cleanTemplate`, `templateFromConn`, `withTemplate`, `templateFileText`, `readTemplateFile`, local storage
  helpers, `fitEndPlate` and `planUse`; the endplate defaults gain the 0.14 `cstSides/cstT/cstWidth/cstClip/cstWeld`
  fields and `connections.rs` gains `stiffFull`/`maxStiffClip`; the model gains `Tx::add_template`/`remove_template`
  and reads `connTemplates` in files (ids `t<n>`, bad templates dropped, bad numbers to defaults). Two tests from the
  templates section of `test-detailcraft-cstiff.mjs`. Open: the column flange stiffener plates and welds themselves
  in `build`/`connections` (with the reference's clipped outline, widths/clips warnings and weld lengths), which
  needs the shaped-plate build/model support; the Templates dialog/panel and commands.
- **D14, undo reporter and My objects size text (FP14.detailcraft.12).** `cc_detail::undo_report` ports the pure
  protocol of the shared `undo-report.js` (`stepDone`, `undone`, `redone`, probe and run replies, moved/failed
  refusals); `cc_detail::myobjects::size_text` ports `keep-store.js`'s `sizeText`. One test. Open: the
  `undo-hook.js` window mounting/probe transport, shell-mount, the My objects client/panel and IndexedDB keep-store.
- **D15, column flange stiffeners in build (FP14.detailcraft.13).** `connections::column_stiffeners` ports the 0.14
  `MW.502` generator: four (or two) plates at the beam flange levels, `cstT` thick and `cstWidth`/full wide, one or
  both sides of the web, clipped corners as an outline (`plate.js` polygon), width/clip/weld/off/web problems and the
  fillet welds with the reference length; `PlateDraft` and `Part` carry an optional `outline`, and a part's weight uses
  `outlineArea × t × 7850` when outlined. One test ported from the stiffener assertions in
  `test-detailcraft-cstiff.mjs` (none by default, four/two plates, positions, clipped area/weight, weld length, one
  mark/assembly, width/clip fitting and notes, rectangular width/clip 0, web joint note). Open: outlines on model
  members (version 3 file field, read/write, marks/holes/drawings/NC/IFC/shaped plate integration), the 0.14 plate UI.
- **D17, RC anchorage (FP14.detailcraft.15).** `cc_detail::rc::anchorage` ports `rc/anchorage.js`: `psiG`, `psiE`,
  `fctm`, `fbd`, `lbRqd`, `develop` (ACI 25.4.2.3/25.4.9.2, EC2 8.4.4 with α1/α2/min), `hookDevelop` (ACI 25.4.3.1),
  `lap` (ACI 25.5.2.1/25.5.5.1 Class A/B and >36 mm no-lap; EC2 8.7.3 α6) and `roundUp`, with clauses/terms. One test
  against node oracle values. Open: the RC panel/element sheets and the model's RC elements.
- **D18, ASCE 7 loads and floor cases (FP14.detailcraft.16).** `cc_detail::loads_asce7` ports `approxPeriod`,
  `cuFactor`, `periodUsed`, `seismicCs`, `exponentK`, `elf` (storey forces, Cvx, cumulative Vx), `floorCase` (rigid
  diaphragm master/nodal force with accidental torsion; held supports leave the floor) and `driftCheck`;
  `wind_asce7::wind_case` wraps `floorCase` for wind forces. Two tests from `tests/tools/frame/test-wind-seismic.mjs`
  (FEMA worked examples and closed forms; floor/wind case loads). Open: `cleanLoads`/`loads-sources`, the frame solver
  and the loads panel.
- **D19, plate world placement (FP14.detailcraft.17).** `cc_detail::plate_shape` gains `rotation_for`, `world_loops`,
  `world_corners` and `plate_from_world` (3-D loops, normal, thickness and holes; tidy/fit/length axis/turn-over and the
  plate coordinates), with tidy/fit helpers. One test with node oracle values (square plate, world loops/corners).
  Open: model member outline fields/version-3 files and the marks/holes/drawings/NC/IFC integration.
- **D20, tapered built-up beam geometry (FP14.detailcraft.18).** `cc_detail::builtup` ports `cleanBuiltup`/`checked`
  (ranges and named errors), `builtupPlates` (web with taper outline, bottom and top flange plates with rotations) and
  `builtupOf` over a JSON state (spec, P/x/up). One test against node oracle values. Open: the model's `addBuiltup` /
  `updateBuiltup` edit methods and member shape fields (`outline`/`attach`/`weld`/`builtup`/`role`/`asmAs`) with
  version-3 files; the beam UI.
- **D21, RC welded mesh (FP14.detailcraft.19).** `cc_detail::rc::mesh` ports `cleanSheetType`, `cleanMesh`,
  `cleanMeshLayers`, `layMesh` (cover, start corner/flip, lap steps, stagger, shift, openings cut with `minus`, dropped
  slivers, wire counts, laid area and steel kg), `assignMarks` (M1 full types, M1a cut sizes) and `meshList` rows/totals.
  One test on a slab layer. Open: `meshWires` (3D wires) and the mesh UI/element integration.
- **D22, RC loose-bar helpers (FP14.detailcraft.20).** `cc_detail::rc::loose` ports `barFor`, `bends`, `classify`
  (S/L/U/T/K), `tidy`, `arcVertex` and `cleanLoose` (untrusted saved bars with host/fileLength/phase). One test against
  node oracle values. Open: `readRebar` (IFC swept-disk/curve reader), `looseGroups` and the model's `rc.loose` store.
- **D23, plate model integration and built-up edit path (FP14.detailcraft.21).** Members carry the 0.14 shape fields
  (`outline`, `attach`, `weld`, `asmAs`, `role`, `builtup`) through the typed reader and `read_model`; `shapeFields`
  and `shapeMember` clean/fit outlines, rewrite the profile/line/holes and drop rectangular outlines; file output
  writes version 3 when a plate has an outline; `add_member`/`update_member`/`remove_members` handle the fields and
  assembly detach; `build` carries outline/attach/asmAs and weights outlined parts by true area; marks use `asmAs` for
  the assembly family; `builtup::add_builtup` and `update_builtup` make/reshape the three plates in the model. Two
  tests (shaped plate add/save/undo/bad edit/rect version 2; builtup add/update/flat/version/assembly mark/bad size/
  delete web). Open: drawings/NC/IFC/clipboard of shaped parts and member outlines, hole-order shift edge cases,
  `setAttach` and copy-paste shape fields, and the plate/builtup UI.
- **D24, clipboard shape fields and `setAttach` (FP14.detailcraft.22).** `paste_into` remaps a copied member's
  `attach` to the copied main part (or drops `attach`/`weld`/`role` when its target is not in the clip) and keeps shape
  fields/outline; `Tx::set_attach` ports the reference's one-assembly attach/detach with weld and builtup forgetting.
  One test (copy/paste a built-up beam: own web, two same-mark assemblies/count 2; shaped outline copied).
- **D25, RC mesh wires (FP14.detailcraft.23).** `cc_detail::rc::mesh::mesh_wires` ports the 3-D wire end points of a
  laid piece (L/C wires, flip mapping, outer flag); test against node oracle values.
- **D26, DSTV NC1 shaped-plate contours (FP14.detailcraft.24).** `writeNc1` writes a plate's true outline as AK rows
  (arcs by radius, counter-clockwise, y from the −u edge) and inner cutouts as IK rows (reversed, clockwise), and
  `readNc1` reads them back. One test. Open: shaped parts in drawings/IFC and clipboard previews.
- **D27, supplier stock engine (FP14.detailcraft.25).** `cc_detail::supply` ports `parseCsv`, stock/lead parsing,
  `readSupplyCsv` (headers, quoted money, separators, warnings), `emptySupply`/`readSupply`/`writeSupply`, `addSource`
  (match-first ranking, source replace/caps), `check` (name/SKU/word matching, unit conversion via need units/tonnes,
  ignore, short/late/unknown/critical) and `problemsOf` (supply.short/lead). One test against the JS test's cases.
  FP14.detailcraft.26 adds `needs_of` (one need per nest group: bars, metres, kg from profile mass) and the model
  `supply` key in `read_model` (only when present, cleaned through `read_supply`). Open: the Supply tab UI/panel and
  its edit helpers.
- **D29, shaped plate shop drawing (FP14.detailcraft.27).** `shop_drawing` uses a dedicated shaped-plate sheet for a
  plate with an outline: tessellated loops, corner numbers, point table with radii, hole circles/marks and positions,
  chained/overall dims with the tapered left depth, thickness section, holes/area/cut notes, origin note and title
  block; 1 test against the FX.852 expectations. Open: drawing sets/plan views of shaped parts and IFC shaped geometry.
- **D30, IFC shaped plate export (FP14.detailcraft.28).** `write_ifc` writes a plate with an outline as
  IfcArbitraryClosedProfileDef (IfcArbitraryProfileDefWithVoids when cutouts exist): straight loops as IfcPolyline,
  arcs as IfcIndexedPolyCurve points with IFCARCINDEX/IFCLINEINDEX, profile positioned at voff with the plate's true
  thickness and extruded; 1 test. Open: clipboard previews/plan views of shaped parts and IFC import parity beyond
  the existing reader.
- **D31, shaped plate marks and hole-shift edge (FP14.detailcraft.29).** `part_sig` now uses `canonical_plate` over the
  outline and holes for plates (tolerance, profile thickness and material in the signature), so the same shape drawn
  turned/over shares a mark, a flipped copy matches, and another outline in the same box gets its own mark; a test also
  re-checks that reshaping the outline refits line/profile while the hole stays at its world position. 1 test.
- **D32, framing panels core (FP14.detailcraft.30).** `cc_detail::framing` ports the timber/LGS size tables and
  `wallPanel`/`floorPanel`/`roofPanel`/`panelOf` (plates, studs, king/jack/headers/cripples/sills/openings, joists/rims/
  blocking, rafters/ridge/counts/pitch), marks/finish/summary, `cutList`, `nestPanels` through `nest.js`,
  `panelProblems`, `cleanPanelSpec` and `cleanFraming`. One test against the JS core expectations. Open: `panelSvg`/
  `panelPage`/`panelsPdf`, `placePanel` (placed members/profiles), and model/UI integration.
- **D34, RC loose-bar groups (FP14.detailcraft.32).** `cc_detail::rc::loose::loose_groups` ports `looseGroups` from
  rc-detail.js: `barOf` (table bars plus ad-hoc Ø sizes), shape classification, `outDims`/`centerLength`, grouping by
  bar/shape/mark/host/dims/length and the group's polys/ids/count/host. Test against node oracle values for straight
  and L bars. Open: IFC `readRebar`, `rcBuild`/schedule and model/IFC wiring.
- **D35, erection setup and capacity (FP14.detailcraft.33).** `cc_detail::erection` ports `SETUP_DEFAULTS`/`CRANE_DEFAULTS`,
  `emptySetup`, `cleanChart` (number clean, radius caps, sorted, non-rising capacity, 200 rows), `capacityAt` (farther
  chart row, zero past the end), `cleanCrane` and `cleanSetup` (crane list cap, laydown, rigging/limit). 1 test against
  node oracle values. Open: `picks`/`sequence`/`plan` (crane assignment/times), `erectionProblems` and `movieData`.
- **D38, foundation `checkFooting` (FP14.detailcraft.36).** `foundation::check_footing` ports the service bearing/liftoff/
  settlement/sliding/overturning path, strength pressure, cut statics (`strip`, column cuts), flexure + minimum steel,
  one-way shear, development (straight/hook/too short), depth above bars and punching at interior/edge/corner sections
  with the critical perimeter helpers. Test runs the single-footing cases from test-foundation (bearing 214.4 fail,
  257.6? pass, notes, Vx→ex 79.2, sliding FS, flexure Mu 80/min 1080 fail, shear, punching, depth, development 725).
  FP14.detailcraft.37 adds the model file's `foundation` key through `clean_foundation` and extra checkFooting tests
  (#6 flexure pass, thin punching fail, shallow depth fail, strength-loads note, edge punching note, settlement note,
  combined footing pressure/hogging/two punching checks, reaction axes). Open: `flexibleMat` (plate on springs) and
  remaining combined/edge details.
- **D37, foundation settlement/piles/walls/clean (FP14.detailcraft.35).** Added `settlement` (Timogoodier corner/centre),
  `punchSection` (critical perimeter segments/J/cx/cy), `pileGroup` (elastic reactions, compression/tension checks,
  equilibrium), `retainingWall` (Rankine Ka/Pa/Ps/weights/Mr/Mo/e/base pressure; overturning/sliding/bearing checks),
  `cleanLoad`, `cleanPileGroup`, `cleanWall` and `cleanFoundation` (soil ranges, loads map, mats/piles/walls). Test takes
  the JS test-foundation pile-group, retaining-wall, settlement and clean assertions. Open: `checkFooting` checks and
  flexible mats.
- **D36, foundation pressure and development core (FP14.detailcraft.34).** `cc_detail::foundation` ports `SOIL_DEFAULTS`,
  `fcOf` (psi/C30/MPa texts), `toFootingAxes`, `pressureField` (rigid rectangle, full-contact plane, Newton biaxial
  lift-off with 80×80 integration and residual, outside/no-compression refusals, `pressure_at`), `developmentLength`
  and `hookDevelopment`; test takes the JS test-foundation pressure and development expectations. Open: `checkFooting`
  checks (bearing/sliding/overturning/shear/punching/flexure/depth/combined), pile groups, retaining walls,
  settlement/flexible mats and cleanFoundation.
- **D40, frame design foundation (FP14.detailcraft.38).** `cc_detail::frame_design` ports `GRADES`/`DEFAULT_GRADE`,
  `gradeProps` (EN thickness >40 mm), `cleanNA` and `cleanSteelNA` (National Annex tables and ranges), `cleanDesign`
  (code/grade defaults, overrides, eq/torsionFree, NA), `shapeOf` I-shape records and `utilRamp`. One test on defaults,
  EN/ASCE grades, overrides, NA cleaning, shape records and ramp. Open: `checkFrame` (AISC/EN/hollow member checks),
  weld checks, joint checks and the DesignChecks UI rows.
- **D41, weld group foundation (FP14.detailcraft.39).** `cc_detail::frame_weld` ports `FEXX_E70`/`BETA_W`/`MIN_LEG`,
  `cleanWeldSettings` (through `cleanDesign`), `groupProps` (line-section centroid/Iy/Iz/Iyz/Ip), `centroidActions`,
  `lineForceAt` (elastic vector line forces), `segmentChecks` (AISC/EN fillet + base shear + CJP butt) and
  `minLegAISC`. 1 test against node oracle values for a two-segment fillet group and both code families.
  FP14.detailcraft.40 adds `checkWelds` over solved model/solution JSON (strength combos, segment materials, warnings,
  per-set scanning at 21 points, governs/counts/clauses/sources) and `perimeterSegments` for I/RHS/CHS, with node
  synthetic oracle and perimeter tests. Open: `weldTables` and the joint/DesignChecks UI.
- **D43, AISC member checks (FP14.detailcraft.41).** `cc_detail::frame_design_aisc` ports the AISC 360-16 doubly symmetric
  I-shape checks: `props`, `slender`, `tension`, `compression` (flexural/torsional), `cb`, `flexure_major` (plastic/
  inelastic/elastic LTB + FLB), `flexure_minor`, `cv`, `shear_major`/`shear_minor`, `interaction`. 1 test against node
  oracle values. Open: EN and hollow-section code modules, then `checkFrame` driver and DesignChecks UI.
- **D44, EN member checks (FP14.detailcraft.42).** `cc_detail::frame_design_en` ports EN 1993-1-1 rolled I-shape checks:
  `props`, `classify`, `tension`, compression/bending/shear resistances, `bending_with_shear`, `moment_axial`,
  `chi_of`/`curves`, `buckling` (y/z/torsional), `ltb` and `ltbRolled`, `kc`/`cm`, `interaction` (Annex B method 2).
  Test against node oracle values. Open: hollow-section code module, then `checkFrame` driver and DesignChecks UI.
- **D45, hollow-section check module (FP14.detailcraft.43).** `cc_detail::frame_design_hollow` ports `hollowShape`,
  hollow `props`, AISC `slender`/`tension`/`compression`/`flexure`/`shear` (RHS/CHS G4/G5, F7/F8 refusals), and EN
  `classify`/`resist`/`buckling`/`momentAxial`. 1 test against node oracle values for RHS 200×100×6 and CHS 200×8.
  Open: `checkFrame` driver, joint checks, and the DesignChecks UI.
- **D46, joint-check adapter helpers (FP14.detailcraft.44).** `cc_detail::joint_check` ports `designOf` (through
  `cleanDesign`), `typedForces` (forceV/forceN/forceNc/forceM), and `enValues` (EN 8.8 nodes and plate grade from the
  project's EN design grade, else S355). 1 test from the joint-check helpers. Open: `jointDesc`, `checkOne`, `checkAll`,
  the frame-joint-en resistance engine and the DesignChecks UI.
- **D47, frame solve diagram helpers (FP14.detailcraft.45).** `cc_detail::frame_solve` ports `diagram` (end actions and
  point/udl member loads, 4-point Gauss integration, section displacement integration, chord deflection, optional
  second-order `subDisp`) and `memberExtremes` over the prep/result JSON. 1 test against node oracle. Open: the
  direct-stiffness solver/prepare, then `checkFrame` driver.
- **D48, frame design checkFrame driver (FP14.detailcraft.46).** `cc_detail::frame_design` now has member setup
  (sections/hollow shapes/grades/overrides/bracing segments), the AISC/EN I and hollow check routines over a diagram,
  and `check_frame(model, sol, design, n)` for strength and service combinations (sets, governing check, partial/skip,
  deflection, torsion, counts, clauses, modulus). 1 test against node oracle for a synthetic AISC member. Open: joint
  checks (frame-joint-en engine), constructability and the DesignChecks UI.
- **D49, EN joint resistance formulas (FP14.detailcraft.47).** `cc_detail::frame_joint_en` ports the EN 1993-1-8
  resistance functions and constants: boltClass/table/stress area/shear/bearing/tension/punching/combined, net section,
  block tearing, plate shear/bending, fillet capacity (through frame-weld segment checks), weld length, fin plate weld,
  concreteClass, baseKj/baseFjd/stripWidth/hShapeAeff/tStub helpers/baseMoment/columnMN/anchorShear. 1 test against
  node oracle values. Open: checkConnection + sheartab/headerPlate/baseplate/gusset and jointDesc/checkOne/checkAll.
- **D50, EN checkConnection driver (FP14.detailcraft.48).** `cc_detail::frame_joint_en::check_connection` ports the
  EN connection check: sheartab (bolt shear, plate/web bearing, block tearing, plate shear/bending, fin-plate weld),
  headerPlate (web shear, bolt shear, support/plate bearing, weld), baseplate (concrete class, base kj/fjd, strip, Aeff,
  anchors, T-stub/base moment, anchor shear), gusset (bolts, bearing, gross/net section, weld, tube slot), with rows,
  governing, needsEN/notChecked notes and the connection outputs. 1 test against node sheartab oracle. Open: joint-check
  jointDesc/checkOne/checkAll and the DesignChecks UI.
- **D51, joint-check jointDesc/checkOne/checkAll (FP14.detailcraft.49).** `cc_detail::joint_check` now ports
  `joint_desc` (boltClass/plateGrade/member grade rules, sheartab/endplate/baseplate/gusset descriptors, built plate
  length/weld lengths, findJoints support face, project defaults notes), `check_one` (typed forces, baseplate sign,
  EN checkConnection, info notes), `end_of`, `end_forces` and `check_all` (strength combos, worst utilisation/status,
  notInAnalysis). 1 test against node sheartab jointDesc/checkOne oracle. Open: DesignChecks UI rows.
- **D52, frame section properties and analysis helpers (FP14.detailcraft.50).** `cc_detail::frame_model` ports
  `polySection`, `torsionJ` (I with root fillets, C/L/RHS/CHS/PL/T) and `sectionOf` (principal axes for angles), and
  `cc_detail::analysis` ports `analysedLength` and `sectionsOf`. 2 tests against node oracle values. Open: `frameOf`
  (generic frame model, splitting, supports, loads, concrete/plates), `solveFrame`, `cleanFrame`, analysis panel.
- **D53, frame model cleaning (FP14.detailcraft.51).** `cc_detail::frame_model` now has FORMAT/VERSION/release presets,
  `clean_shape` (I/RHS/CHS), `clean_load` (node/total/udl/point), and `clean_frame` (untrusted frame JSON → clean
  nodes/materials/sections/members/supports/cases/combos with finite/id/limit checks, zero-length removal and duplicate
  warnings). 1 test against the node oracle. Open: plates/diaphragms, total-load expansion, `frameOf`, `solveFrame`.
- **D54, frame axes and total-load expansion (FP14.detailcraft.52).** `cc_detail::frame_model` ports `axes_of` and
  `member_axes` (roll included), `total_rows`/`total_lines` (length/equal shares), `expand_totals` (now applied at the
  end of `clean_frame`), `totals_of` and `total_notes`. 1 test against node oracle for a two-member total load and
  cleanFrame expansion. Open: plates/diaphragms, `frameOf`, `solveFrame`.
- **D55, concrete settings helpers (FP14.detailcraft.53).** `cc_detail::frame_concrete` ports SYSTEMS/RISKS/ROLES, `clean_concrete`
  (material/seismic defaults and limits, form rows/cage/tie/role, slab omitted until slab-design, wcases, floors dedupe),
  `concrete_material` (4700√f'c), `stiffness_factor` (0.70 columns/0.35 beams), `diaphragms_of`, `suggest_floors`. 1 test
  against node oracle. Open: rcOf (rc-design), seismicCases, rayleighPeriods, floorWeights, drift rows/tables/problems.
- **D56, plate and diaphragm model cleaning (FP14.detailcraft.54).** `cc_detail::plate_model` ports `convex_quad`,
  `clean_plates` (ids/nodes/material/t, convexity, duplicates, from refs), `clean_diaphragms` (explicit nodes or z/tol,
  shared-node warnings, master point) and `clean_area_load`; `clean_frame` now passes plates through, emits
  model.plates/diaphragms and accepts area loads against cleaned plate ids. 2 tests against node oracle. Open: plate
  solve/mesh, cleanLoads/loads-sources/panel.
- **D57, rc-design cleaning and non-sway magnification (FP14.detailcraft.55).** `cc_detail::rc_design` ports `clean_rc`
  (code, fc/fy/fyt/lambda/sway/k/betaDns, sections up to 2000 with bars limited and validated, ties Av/s, role/spiral)
  and `magnify_non_sway` (kLr limit 34+12 ratio ≤40, EI=0.4EcIg/(1+βdns), Pc, unstable at 0.75Pc, M2,min, Cm, delta/Mc).
  1 test against node oracle values. Open: `checkRcFrame`, sectionSetup, PM diagrams, Bresler, beam/column checks.
- **D58, RC checkRcFrame (FP14.detailcraft.56).** `cc_detail::rc_design` now ports `section_setup` (beamFlexure both axes/signs,
  interaction D y/z), `momentAt`, `rayUncapped` and `check_rc_frame`: member/role setup, area/axes mismatch partials, non-sway
  magnification, beam flexure/ductility/As,min, column P–M with Bresler at high axial and linear low axial, M2,min checks,
  slender-buckling, shear/phiVn, size, Av,min, spacing, torsion partial, sway-slender partial, governing check and set
  counts/clauses. 1 test against node oracle (beam role, max 0.4015002139620898, two checks). Open: rcOf/frame-concrete
  wiring, RC panel/UI.
- **D59, concrete forms to RC bars (FP14.detailcraft.57).** `cc_detail::frame_concrete::rc_of` maps model section names to
  clean concrete forms, builds bars with rect_bars/perimeter_bars (cage), tie Av/s from legs and diameter, role/spiral,
  and returns clean_rc settings keyed by section id. 1 test against node oracle (B1 9 bars, S1 8-bar cage, ties, roles).
  Open: seismicCases, rayleighPeriods, floorWeights, drift rows/tables/problems.
- **D60, seismic load cases (FP14.detailcraft.58).** `cc_detail::frame_concrete::seismic_cases` filters clean concrete floors to
  model diaphragms, applies loads_asce7::elf per direction (useT/Tx/Ty aware), builds floor_case loads and maps them to node
  `at` for E{X/Y}{1/2}, with gen 'elf', skipped floors, elfBy and the original refusals (no-floors/no-weights/no-base).
  1 test against node oracle (V 20000, T 0.1623156923088172, EX1/EX2/EY1/EY2 forces and torsion). Open: rayleighPeriods,
  floorWeights, drift rows/tables/problems.
- **D61, loads-sources catalogue (FP14.detailcraft.59).** `cc_detail::loads_sources` keeps the JS data module verbatim as an
  embedded JSON catalogue (generated with the JS loader): DATE_READ, 31 SOURCES entries with what/edition/urls and 16
  UNCONFIRMED entries; `sources()` and `unconfirmed()` accessors. 1 test. Open: loads panel and cleanLoads UI.
- **D62, concrete problemsOf (FP14.detailcraft.60).** `cc_detail::frame_concrete::problems_of` emits the shared Problem
  shape for failed RC members (util/check/clause, req/found), partial members (first partial reason) and drifts over the
  limit (floor/set/design/allowed ratio), with drawn/label/t callbacks and dedupe. 1 test against node oracle.
- **D63, frame-solve equivalent loads and pieces (FP14.detailcraft.61).** `cc_detail::frame_solve` adds `equivalent_loads`
  (point/dist pieces by 4-point Gauss to a local 12-vector, comp 0/1/2 Hermite) and `pieces` (direction components local
  and global, point clipping, dist a/b and slope). 1 test against node oracle (axial point and vertical dist cases).
- **D64, frame-solve local stiffness and geometric stiffness (FP14.detailcraft.62).** `cc_detail::frame_solve` adds `local_k`
  (axial/torsion/flexural 12×12 matrix for y and z) and `add_geometric` (3-point Gauss P-delta flexural terms, tension
  positive, v/w dof signs). 1 test against node oracle (first 40 localK entries, geometric 51000/25300000/768600/
  -384100000.00000006). Open: condense/condenseLoads/rcm, prepare, loadSet, solveFrame.
- **D65, frame-solve condensation and RCM (FP14.detailcraft.63).** `cc_detail::frame_solve` adds `inv_small` (partial pivoting),
  `condense` (keep list, Gm, inv, kFull, zeroed rows/cols; None on instability), `condense_loads` and `rcm` (BFS sweep
  far node, degree-sorted neighbours, reversed order). 1 test against the node prepare result for a pinned-end member
  (keep/rel, condensed k 12600/192000, Gm 0.0015/-0.0015/0.5). Open: loadSet, prepare, solveFrame.
- **D66, frame-solve loadSet (FP14.detailcraft.64).** `cc_detail::frame_solve::load_set(prep, entries)` accumulates nodeF (6 per
  node) and local member load pieces: selfWeight rho·A·g as a downward Z udl, node loads F*f, and point/udl member loads
  scaled by f and decomposed by `pieces`. 1 test with a node force, a Z udl, and selfWeight. Open: prepare/solveFrame.
- **D67, frame-solve eigen and banded solve (FP14.detailcraft.65).** `cc_detail::frame_solve` adds `eig_sym3` (cyclic Jacobi,
  ascending values/unit vectors) and `solve_band` (banded Cholesky forward/back substitution over prep n/band/B/L). 1 test
  against node oracle for eigenvalues/vectors of [[4,1,2],[1,5,3],[2,3,6]] and a 2×2 banded solve. Open: prepare/solveFrame.
- **D68, frame-solve prepare (FP14.detailcraft.66).** `cc_detail::frame_solve::prepare(model, axial)` for frame-only models:
  axes/localK/geometric, release condensation, global kg blocks, held/spring dofs, idle translations and idle rotation
  eigen-directions (warnings), RCM numbering, banded assembly with springs and rotation springs, Cholesky factor with
  mechanism diagnostics, loose-node warnings; returns prep fields (mem, idx, P, nn, n, band, B, L, eq, held, idle, spring,
  edofs, rotSprings). 1 test against node prepare oracle (nn 3, n 6, band 5, B 6, L first 30, held/eq/idle). Open:
  prepareShell/plate solve and solveFrame.
- **D69, frame-solve runSet and totals (FP14.detailcraft.67).** `cc_detail::frame_solve` adds `totals` (resultant of node and
  member loads about the origin), `run_set(prep, entries)` (loadSet, equivalentLoads, condensed loads, global F from T,
  idle-dof/rotation spring mechanism checks, banded solve, back-substitution to u/ends/reactions, one iterative
  refinement, supported-reaction filter, applied/reacted) and a `solve_case` wrapper for one case. 1 test against node
  solveFrame oracle for a cantilever: u 0.005208333333333333 / 0.0000078125, ends 1000/-1e6, reactions and totals.
- **D70, frame-solve solveFrame first order (FP14.detailcraft.68).** `cc_detail::frame_solve::solve_frame(model, sets, secondOrder)`
  prepares the frame, solves every case and combination (or only requested sets), maps combo factors to case entries, and
  returns results keyed case:<id>/combo:<id> with prep/dofs/band/warnings. Second-order requests return
  second-order-not-supported; plates remain prepareShell. 1 test against node oracle (u case -0.005208333333333333,
  combo -0.010416666666666666, combo name/kind).
- **D71, floor weights (FP14.detailcraft.69).** `cc_detail::frame_concrete::floor_weights` prepares the frame, solves scaled
  cases through loadSet/equivalentLoads, sums vertical node forces and member load components at each node, sorts floors,
  assigns each node's weight to the floor at/above it (ground share below base+1), and returns weights/total/ground.
  Frame-only; plates' self-weight/area loads need prepareShell. 1 test against node oracle (F1 10000, total 10000,
  ground 0).
- **D72, story drifts and Rayleigh periods (FP14.detailcraft.70).** `cc_detail::plate_solve::story_drifts` ports floor drift
  from prep.shell.floors and R.masters (per-floor h, below, U, master, dx/dy, max X/Y node and ratios).
  `cc_detail::frame_concrete::rayleigh_periods` reads seismic cases EX1/EY1, floor forces, clean floor weights (kN→N),
  computes 2π√(Σwδ²/(gΣfδ)) per direction with the floor list. 2 tests against node oracle (story drifts for two floors;
  T 0.008512473699752485, F1 w 10000/f 1000/delta 1e-6). Also corrected `G_ACC` to 9.80665 m/s² (was 9806.65), which
  fixes self-weight load pieces (frame-solve loadSet). Open: driftRows, prepareShell/plate solve.
- **D73, drift rows (FP14.detailcraft.71).** `cc_detail::frame_concrete::drift_rows` scans sol.results for case:EX1/EY1/EX2/EY2,
  computes story drifts and applies loads_asce7::drift_check with Cd/Ie/risk and the case direction, returning each row with
  dir/set/setName. 1 test against node oracle (F1/F2 h 4000, elastic 0.001, design 0.0045, allowed 80, ratio 5.625e-5,
  node n1/n2, set EX1, name EX+).
- **D74, frame-solve second order (FP14.detailcraft.72).** `cc_detail::frame_solve` adds `subdivide` (collinear pieces, internal
  nodes, load splitting, end releases kept), `second_order_set` (prepare with axial → runSet → update mean end tension,
  convergence 1e-6, second-order-unstable), `second_order_mapped` (u/reactions/ends per original member, member-axis
  stations in second.sub, amplification), and solveFrame's secondOrder path with segments/maxIter/tol and secondOrder
  output. 1 test against node oracle (cantilever with 1000 N lateral + -100000 N axial: 2 iterations, converged,
  amplification 1.007004640680049, u 0.3367007408969408 / -0.22222222222222224 / 0.00012631545630174183, ends 100000 /
  4033670.074089704, sub length 5). Open: prepareShell/plate solve.
- **D75, app/fem stories (FP14.detailcraft.73).** `cc_detail::fem_stories` ports `masses_from_cases` (node forces, plate area
  loads via quad area/normal, member point/udl projected vertical share → lumped t at nodes), `stories_of` (held base,
  diaphragms or free-node levels, probes at x/y/diagonal extremes, xc/yc, h), `floor_motion`, `drift_vector`, `probe_count`
  and `drift_rows`. 1 test against node oracle. Open: app/fem model assemblies, dynamics, shell, pushover.
- **D79, frame-solve combine wrapper (FP14.detailcraft.77).** `cc_detail::frame_solve::combine(prep, list, meta)` sums
  computed sets (`u`, `reactions`, `ends`, `applied`, `reacted`, scaled member load pieces: point `P`, dist `w1`/`w2`)
  with their factors, keeps the caller's meta fields, and when `prep.shell` is present adds plate results, `plateU` and
  rigid-floor `masters` through `combineShell`. 1 test against node oracle on the frame+diaphragm+plate model (combine of
  area-load and self-weight cases at 1.2/1.6: applied x 160, z -22241.40198192, ends, master Ux 0.001496541926498379,
  plateU[0][11], plate M 0.26858366713101084, scaled self-weight piece w1 -0.011085437160000003). Open: plate result/UI
  panels, plate mesh/`plate-draw`, model/command integration.
- **D78, plate/floor hybrid solve (FP14.detailcraft.76).** `cc_detail::plate_solve` ports `prepareShell` (member and
  plate elements, plate-material ν check and warp warning, support holds/springs, rigid-diaphragm master–slave map with
  support/empty warnings, idle translational dofs and rotation springs, RCM numbering, floor master unknowns, skyline
  assembly and in-place Cholesky with mechanism naming), `runShellSet` (area loads and plate self-weight, mechanism
  checks, solve, member end forces/reactions, plate resultants and `plateU`, rigid-floor masters, applied/reacted),
  `combineShell`, `plateCentre` and `plateNodeResults` (same-axes groups, Gauss extrapolation on interiors and a
  least-squares patch plane on edges). `frame_solve::prepare`/`run_set` dispatch to the shell path, and `solveFrame`
  warns `second-order-plates` and stays first order when plates/diaphragms are present. `PlateEl` now round-trips its
  thickness in the JS-shaped JSON. 2 tests against node oracle values (frame+diaphragm+plate with area load and
  self-weight; plate-only cantilever slab with real resultants, reactions and smoothed node values). Open: plate-mesh
  draw/preview and model/command/UI integration.
- **D80, plate mesher (FP14.detailcraft.78).** `cc_detail::plate_mesh` ports `plate-mesh.js`: `clean_loop` (finite
  points, duplicate/collinear cleanup, CCW), `square_turn` (detect axis-aligned grid, smallest quarter-turn), `inside`
  even–odd, `mesh_outline` (grid mesh with lines through corners/holes/`points`, equal gap splitting to `size`, hole
  cells excluded; transfinite four-corner mesh; ear-clipping `ear_clip` and split mesh with triangle edge midpoints,
  centroid, k×k quads and `mesh-irregular` warning; `mesh-outline`/`mesh-holes`/`mesh-size`/`mesh-too-many` errors,
  `MESH_LIMIT` 40000), `quality` (`maxAspect`/`minAngle`), and `slab_plates`/`wall_plates` (node finder within `tol`,
  ID generation, plates appended to the frame JSON). 2 tests against node oracle values (rectangle, L-shape with a
  column point, 30°-rotated rectangle, trapezoid, holed grid, split triangle, slab and wall plates). Open: `plate-draw`
  preview and model/command/UI integration.
- **D77, plate shell element (FP14.detailcraft.75).** `cc_detail::plate_fem` ports `plate.js`: `plate_axes` (mean plane,
  normal, axes choice, corner order, warp and area), `plate_stiffness` (Mindlin–Reissner bending, MITC4 assumed shear
  at the edge midpoints, Taylor incompatible-mode membrane condensed per element, 24×24 local and global matrices),
  `to_local`, `plate_resultants` (Nx/Ny/Nxy/Mx/My/Mxy/Qx/Qy at a point), `plate_gauss_resultants`, `extrapolate`,
  `gauss_points` and `corner_areas`. 2 tests against node oracle values (flat 1000×700 slab; distorted warped quad).
  Open: `prepareShell`/`runShellSet`/`solveSky` and the plate/floors solve path, plate result fields and UI.
- **D76, app/fem plastic hinge capacity (FP14.detailcraft.74).** `cc_detail::fem_hinge` ports `rects_area`, `rects_moment` (bisection on
  the neutral axis), `plastic_of` (I strong/weak rectangles, rect; 257-point uniaxial M(N) tables, Np/Mpy0/Mpz0, strong axis
  choice) and `gauge` (yield function μ and gradients). 1 test against node oracle (I: Np 3477600, Mpy0 540739200, Mpz0
  113574000, at(100000) values; rect: Np 5040000, Mpy0 756000000, Mpz0 378000000; gauge μ 0.10412146603129821).
  Open: the app/fem model/shell/dynamics/pushover.
- **D76, app/fem rectBiaxial (FP14.detailcraft.79).** `cc_detail::fem_hinge::rect_biaxial(b, h, fy, theta, c)` clips the
  rectangle against the tilted neutral axis and returns the exact fully plastic `N`/`My`/`Mz` (polygon clipping,
  signed first moments about z and y); 5 node-oracle cases added to the hinge test (axis-aligned, offset, 0.5 rad,
  π/4 with offset, 0.3 rad with negative offset). Open: app/fem model/shell/dynamics/pushover.
- **D81, app/fem linalg (FP14.detailcraft.80).** `cc_detail::fem_linalg` ports `app/fem/linalg.js`: `Coo` with
  duplicate-summing `to_csr`, `csr_mul`, `csr_diag`, `csr_bytes`, `ic0` (IC(0) on the lower pattern with diagonal-shift
  lifting, error past shift 10), `ic_solve`, `pcg` (ic0/jacobi/none preconditioner, options x0/factor, stops on a
  non-positive `p·Ap`), `jacobi_eig` (cyclic Jacobi, ascending values and vectors) and `solve_dense` (partial pivoting,
  null when singular). 1 node-oracle test: CSR ptr/col/val and bytes 140, IC(0) factors and shift 1.6384, PCG x/iter
  (16/26/200) and bytes 244/140, eigenpairs of a 3×3, dense solve and singular. Open: fem shell/tet10/model/dynamics/pushover.
- **D82, app/fem shell element (FP14.detailcraft.81).** `cc_detail::fem_shell` ports `app/fem/shell.js`: `shell_axes`
  (local axes, corners in plane, warp, area), `shell_k` (MITC4 bending with assumed covariant shear, DKQ bending with
  serendipity midside slopes, Taylor incompatible-mode membrane condensed per element, drilling penalty, global TᵀkT),
  `to_local`, `shell_mass` (3×3 consistent mass), `rotary_lump`, `shell_resultants` (N/M/Q at xi,eta) and `area_load`.
  1 node-oracle test: flat 1000×700 slab axes, MITC4/DKQ stiffness terms, condensation matrix, local dofs, resultants at
  (0,0) and (0.2,-0.3), mass, rotary inertia, area load; warped quad axes, stiffness and mass. Open: fem
  tet10/model/build/solve/modal/dynamics/pushover.
- **D83, app/fem tet10 element (FP14.detailcraft.82).** `cc_detail::fem_tet10` ports `app/fem/tet10.js`: `shapes`
  (quadratic tetrahedron N/dN), `d_matrix`, `tet_volume`, `tet_k` (Stroud conical-product 27-point rule), `tet_m`
  (consistent mass), `tet_stress` (at volume coordinates), `von_mises` and `face_load` (Dunavant 6-point quadratic
  triangle on faces 0..3). 1 node-oracle test: straight tet volume, stiffness (entry/symmetry), mass (diag/off-diag/sum),
  stress at two points with von Mises, all face pressure vectors, shapes/D matrix and a curved midside tet. Open: fem
  model/build/solve/modal/dynamics/pushover.
- **D84, app/fem mixed model (FP14.detailcraft.83).** `cc_detail::fem_model` ports `app/fem/model.js`: beam mass,
  `beam_t`/`congruent`, `guyan`, element builders (beams via `frame_solve::local_k` + `frame_model::axes_of`, shells via
  `fem_shell`, solids via `fem_tet10`), `build` (springs, rigid links, rigid diaphragms, releases, held dofs, Coo→CSR
  K/M), `expand_full`, `load_vector` (nodal/area/pressure/gravity), `solve_static` (prescribed values to RHS, reactions),
  `reactions`, `modal` (LCG-seeded subspace iteration with IC(0)-PCG and Rayleigh–Ritz, mass-normalised full modes),
  `shell_result`, `solid_stress` and `beam_ends`. 1 node-oracle test: beam K/M arrays, static u/full/F/reactions/beam
  ends, modal omega/freq/mode shapes/iter for a non-degenerate beam, guyan/beamT/congruent; two-shell static solve,
  resultants and modal; tet10 pressure solve, full displacements and stresses; rigid slave-held refusal. Open:
  frame-fem/frame-dyn/frame-push/dyn-core/bim.
- **D85, app/fem bim + frame-fem (FP14.detailcraft.84).** `cc_detail::fem_bim` ports `fromFrame` (members with end
  releases, plates as shells with `nu = E/2G − 1`, held dofs, springs, rigid floors), `frameLoads` (node/area loads,
  `selfWeight` gravity, `member-loads` warning, missing-case), `resolveAreaLoads` (X/Y/Z and plate-normal to `q`).
  `cc_detail::fem_frame` ports `modalOfFrame` (no-mass / no-dofs refusals, n clamp 1..60, mode rows with hz/omega/period,
  effective modal masses in X/Y/Z and cumulative sums, total influence mass, element mass, warnings not-converged /
  few-modes) and `modeSolution` (mode k as result set `mode:k+1` with u, end forces, empty loads, zero reactions).
  1 node-oracle test. `fem_model::modal` now reproduces the JS LCG's double arithmetic before `>>>0`. Open:
  `slabsAndWalls` (needs plate-bim `addPlates`), dyn-core/frame-dyn/frame-push.
- **D86, app/fem dyn-core (FP14.detailcraft.85).** `cc_detail::fem_dyn` ports `app/fem/dyn-core.js`: `spectrum_fn`,
  `ccqc`, `combine` (cqc/srss/abs/tenpct), `directional`, `influence`, `reduce_vec`, `mul_csr`, `dot`, `csr_comb`,
  `parse_ground_motion` (two/one column, PEER NPTS/DT header, header lines, all error codes, uniformity), `resample`
  (linear with/without t, tail), `synthetic_motion`, `sdof_step`, `rayleigh_coeffs`, `modal_damping`, `modal_history`
  and `newmark`/`newmark_with` (average acceleration, C = a0 M + a1 K, IC(0)-PCG with reused factor, per-step callback).
  1 node-oracle test. Open: frame-dyn responseSpectrum/timeHistory (needs frame-push), frame-push, bim slabsAndWalls.
- **D87, app/fem frame-push core (FP14.detailcraft.86).** `cc_detail::fem_push` ports the nonlinear system and element
  response of `app/fem/frame-push.js`: `solve_local_load`, `dense`, `nl_system` (beams with hinge capacity/ends, releases,
  P-delta tangent cache, plastic K_other from plates/solids/springs, gravity state with member-load condensation and slab
  area/self-weight), `new_state`, `beam_response` (trial forces, gauge/hardening, closest-point Newton return mapping,
  consistent tangent), `assemble` (internal force/tangent, next state, responses), `lin_solve` and `fix_control`.
  1 node-oracle test: nlSystem fields/alpha/cap/ends/k0/T, yielding responses at two moderate displacements (active
  hinge, f/dp/kap/kep, K), P-delta variant, no-shape warning. Open: `pushover_of_frame`/`nl_time_history_of_frame`,
  gravity-state oracle.
- **D88, app/fem frame-push drivers (FP14.detailcraft.87).** `cc_detail::fem_push::pushover_of_frame` ports the
  displacement-controlled pushover (pattern uniform or first mode via `modalOfFrame`, control-dof bordered Newton,
  gravity state, step halving, strength-loss stop, curve/events/hinges/peak/drifts/k0/state) and
  `nl_time_history_of_frame` (Newmark average acceleration with Newton on the hinge system, Rayleigh damping, roof/base/
  input series, drifts, events, residual). 1 node-oracle test on a two-column portal (10-step pushover curve/lambda/
  hinges/drifts; 5-step nlTH roof/base/input/damping/residual). Open: frame-dyn responseSpectrum/timeHistory,
  `slabsAndWalls`.
- **D89, app/fem frame-dyn (FP14.detailcraft.88).** `cc_detail::fem_frame_dyn` ports `app/fem/frame-dyn.js`: modal setup
  (reduced modes, participation, ends, drifts, total mass), `combine_arrays`, `response_spectrum` (spectrum rows, per-
  direction base shear matrix, scale none/factor/target, combined displacement/drifts/ends/base shear, warnings and
  refusals) and `time_history` (modal exact SDOF or direct Newmark/Rayleigh, series, peaks, drifts with times/nodes,
  ends max/min, damping, modes/cum, warnings). 1 node-oracle test on a two-column portal (response spectrum invariants/
  base shear/disp/ends/drifts, refusals; 5-step modal and direct time histories). Open: `slabsAndWalls`, DYN/UI wiring.
- **D90, app/frame plate-bim + slabsAndWalls (FP14.detailcraft.89).** `cc_detail::plate_bim` ports
  `app/frame/plate-bim.js`: `add_plates` (concrete material default, slab/wall mesh through `plate_mesh`, unique ids,
  `from` tagging, rollback on errors and `MESH_LIMIT`, warnings and quality) and `floor_load_cases` (floor pressure to
  area loads on `slab-*` plates). `cc_detail::fem_bim::slabs_and_walls` runs addPlates → `clean_frame` → `from_frame`.
  1 node-oracle test. All modules of `app/fem/` are now ported. Open: plate result/UI panels and `plate-draw`.
- **D91, app/frame plate-draw (FP14.detailcraft.90).** `cc_detail::plate_draw` ports `app/frame/plate-draw.js`:
  `plate_geometry` (plate triangles and colours for Mx/My/Mxy/W, smoothed node results, outline lines, grouped
  max/min labels), `plate_edges_deflected` and `plate_tables` (per-element report rows and the two tables). 1 node-oracle
  test. Open: plate result/UI panel wiring.
- **D92, app/frame concreteTables (FP14.detailcraft.91).** `cc_detail::frame_concrete::concrete_tables` ports the
  report tables of `frame-concrete.js` (RC assumptions, summary, slender, clauses, slab, seismic, forces, ASCE clause and
  drift) with deterministic `tr(key, params)`. 1 node-oracle test on synthetic results. Also fixed `clean_concrete`
  treating missing/null numeric fields as 0 instead of the JS defaults (SDS etc.). Open: concrete panel/UI wiring.
- **D93, app/frame designTables (FP14.detailcraft.92).** `cc_detail::frame_design::design_tables` ports
  `designTables(result, t)` of `frame-design.js`: assumptions, summary, clauses, service deflections and per-member
  governing check rows with the demand/capacity formatter. 1 node-oracle test on synthetic results. Open: DesignChecks
  UI wiring.
- **D94, units table (FP14.detailcraft.93).** `cc_detail::unit_table` ports `unit-table.js` with the table kept as
  `unit_table.json` generated from the JS `UNITS`: conversion/exact factors, marks and case rules, `read_number` mixed
  fractions, `parse`/`parse_to` (ft-in, DMS, slope, bare-unit, error codes), `format` (ft-in, DMS, H:V, rise:run, marks),
  `unit_name`, `by_insunits`/`insunits_of` and angle/slope helpers. 1 node-oracle test. `unit-prefs.js` core landed in FP14.detailcraft.98 (`unit_prefs`). Open: `unit-settings.js`, DOM `fillSelect`/`limitSelect`/change events and UI wiring.
- **D95, issuelog/history.js part 1 (FP14.detailcraft.94).** `cc_detail::issue_history` ports the shared history core:
  `next_rev` (letters + numbered), `text_print` (FNV-1a UTF-16 base36), `sheet_print`/`element_print`, cleaning,
  prints packing/unpacking/comparison, issue planning/addition/removal, `changes_since`, record references/put/drop/
  filtering. 1 node-oracle test. Landed in FP14.detailcraft.95: `changelog`, `changelog_table`, `changelog_csv`, `changelog_markdown`,
  `history_json`, `read_history_json`, `merge_history`, `from_sheet_issues` (1 node-oracle test). Open: issuelog panel/host.
- **D97, steel stair generator (FP14.detailcraft.96).** `cc_detail::steelstair` ports `steelstair/steelstair.js` with the
  rules kept as `steelstair_rules.json` (citations and checked levels): `rule`, `defaults`, `clean`, `solve`, `build`
  (parts, holes, end-cut planes, treads, landings, posts/base plates, rails/balusters, welds, steps, stats, problems),
  `cut_list`/`cut_list_csv`, `tread_detail` and `bim_element`. 1 node-oracle test modelled on the JS test suite. Open:
  host wiring into DetailCraft's stair/build commands.
- **D98, reference pictures engine (FP14.detailcraft.97).** `cc_detail::areaclip` ports `areaclip.js` (PNG header size,
  clean/make clip, sameImage, sizeMm, ellipse/box, overlayPixels, pixelsFor, fitTwoPoints, turnedSize);
  `cc_detail::ids_record` ports `ids/record.js` (cyrb53 idsHash, clean record/ref, idsTextStore) and
  `cc_detail::picture` ports `picture.js` (cleanPicture, pictureFromClip, readPictures, size/corners, clipTime,
  areaClipNewer). 3 node-oracle tests. Open: reference-picture UI/properties wiring.
- **D100, IDS checker foundations (FP14.detailcraft.99).** `cc_detail::ids_xml` ports `ids/xml.js`; `cc_detail::ids_xsd_regex`
  ports `ids/xsd-regex.js` with an internal anchored matcher (no regex crate on this host; Unicode category classification
  covers the main ranges, block escapes use the full table); `cc_detail::ids_values` ports `ids/values.js`. 3 node-oracle
  tests. Open: `ifc/schema.js` + `ids/ids.js`, `ids/access.js` + `ids/check.js`, `problems`/`session`, UI wiring.
- **D101, IFC schema tables + IDS reader (FP14.detailcraft.100).** `cc_detail::ifc_schema` ports `ifc/schema.js` with the
  generated IFC2X3/IFC4/IFC4X3 tables kept as `ifc_schema.json` (CRC-32 type codes, entities/attributes/derived, subtypes,
  selects, real types, pretty, CONSTANTS); `cc_detail::ids_ids` ports `ids/ids.js` (`readParam`, `readIds`, audit,
  `facetText`). 2 node-oracle tests. Open: `ids/access.js` + `ids/check.js`, `ids/problems.js`/`session.js`, UI wiring.
- **D102, IDS access model (FP14.detailcraft.101).** `cc_detail::ids_access` ports `ids/access.js` (`Model` over an
  `IfcSource` trait: type/predefined, property sets and quantities, units → SI, classifications, materials, partOf
  parents, labels). 1 node-oracle test over a fake IFC file. Open: adapter from `cc-io-ifc::IfcFile` to `IfcSource`,
  `ids/check.js`, `problems`/`session`, UI wiring.
- **D103, IDS checker (FP14.detailcraft.102).** `cc_detail::ids_check` ports `ids/check.js`: `facet_match` for all six
  facets, `candidates`, `check_ids` with the specification result shape (failures, `more`, `spec.none`,
  `spec.prohibited`, `versionMismatch`, counts). 1 node-oracle test (9 specifications over a fake IFC file). Open:
  `ids/problems.js` + `ids/session.js`, the `IfcFile` → `IfcSource` adapter, UI wiring.
- **D104, IDS problems + session (FP14.detailcraft.103).** `cc_detail::ids_problems` ports `ids/problems.js` (stable
  problem ids, found hashes, more notes, summary) and `cc_detail::ids_session` ports `ids/session.js` (`IdsSession`:
  use/load/clear, run with an IfcSource provider and ifcError, summary, view). 1 node-oracle test. Open: the
  `IfcFile` → `IfcSource` adapter and the IDS dialog/Problems-source wiring.
- **D105, IFC file → IDS source adapter (FP14.detailcraft.104).** `cc_io_detail::ids_source::IfcSourceFile` views
  `cc-io-ifc::IfcFile` through `cc_detail::ids_access::IfcSource` (no lock change: io-detail already depends on both).
  Tested on a real STEP file through the access model and `checkIds`. Open: IDS dialog / Problems-source UI wiring.
- **D106, Studio Live state-diff core (FP14.detailcraft.105).** `cc_detail::live_state` ports `live-state.js` `stateCore`
  (diff/apply/invert/touched/keyOf/get/idsOf/strip) and `canonical`. 1 node-oracle test. Open: `messages(c, say)` and the
  Studio Live adapters (live.js follow/presence/session) and their UI.
- **D107, My objects reference picture engine (FP14.detailcraft.106).** `cc_detail::object_picture` ports `object-picture.js`
  `itemPlanBounds` and `strokes` (lines/circles/arcs/polys with bulges). 1 node-oracle test. Open: `objectPicture`
  (canvas), keep-store (IndexedDB) and the My objects panel wiring.
- **D108, shared geometry helpers (FP14.detailcraft.107, shared change).** `cc_cad_geom::geom2d` now carries the
  `geom2d.js` + `geom-vec.js` helpers (pointInPolygon/Ring, signedArea/ringArea, 2D/3D vector functions, affineMul) as one
  shared module instead of per-app copies. 1 node-oracle test. Open: switching DetailCraft callers to the shared module
  where they overlap.
- **D109, number boxes over typed lengths (FP14.detailcraft.108, shared change).** `cc_cad::lencalc` carries the shared
  `lencalc.js` evaluator (length marks, unit algebra, functions, names, errors) and `cc_detail::numtext` ports
  `numtext.js` (`readNum`, `one`). 2 node-oracle tests. Open: DetailCraft panel number boxes and their `calc.err.*`
  wording (catalog fallback policy applies).
- **D110, DetailCraft switched to shared geom2d (FP14.detailcraft.109, shared change).** `clash::in_poly`,
  `drawings::in_poly`, `plate_shape::in_polygon` → `cc_cad_geom::geom2d::point_in_ring`; `sections::shoelace` →
  `ring_area`. `lasso_core::point_in_poly` (Pt) and `plate_shape::loop_area` (arc-correct) stay as they are.
- **D111, mitre joints discovery (FP14.detailcraft.110).** Mitre defaults, `bEnd` on connections, mitre `membersOf`, and
  `find_mitres`/`free_mitres`/`similar_mitres` in `cc_detail::connections`. 1 node-oracle test. Open: `buildMitre`, the
  build.js plane cuts (`endCuts` on parts), `mitre-preview.js` and the mitre dialog.
- **D112, constructability engine (FP14.detailcraft.111).** `cc_detail::constructability` ports `constructability.js`
  rules (access, bolts, weld, weldaccess, water) over `clash::solids`/`depth_in` (now public). 1 node-oracle test.
  Open: the reference's per-connection cache (performance only), `Weld.member` for built-up member welds, and the
  outlined shaped-plate branch of `solids` (a pre-existing clash gap).
- **D113, RC adapter helpers (FP14.detailcraft.112).** `cc_detail::rc_detail` ports the `rc-detail.js` helpers that do not
  need `rc/elements.js` (`barOf`, `mergeInto`, `cleanMeshTypes`, `rcLabels`, `mergeSchedule`, `meshTable`). 1
  node-oracle test. Open: `rc/elements.js`, `cleanRc`/`rcBuild`/`roleText`/`looseGroups`/`checkText`/`rcProblems`/`rcAnchor`,
  readRebar IFC, schedule/IFC wiring.
- **D114, RC adapter tail (FP14.detailcraft.113).** `rc_detail` now also carries `role_text`, `loose_groups`, `check_text`,
  `rc_problems`. 1 node-oracle test. Open: `rc/elements.js`, `cleanRc`/`rcBuild`/`rcAnchor`, readRebar IFC, schedule/IFC.
- **D115, erection problems/movie data (FP14.detailcraft.114).** `cc_detail::erection` now has `erection_problems` and
  `movie_data`. 1 node-oracle test. Open: `picks`/`sequence`/`plan` and the erection UI panels.
- **D116, framing constants (FP14.detailcraft.115).** `framing::materials`/`timber_density`. 1 test. Open: `panelPage`
  (A3 portrait/landscape shop-sheet page items, oracle captured), `panelsPdf`, framing UI.
- **D117, erection picks/sequence/plan (FP14.detailcraft.116).** `cc_detail::erection` gains `picks` (assemblies by
  `asmOf` with their part boxes, weight and weight-weighted cg), the dependency sets (`supports`: endplate/sheartab wait
  for the column, gusset for its support, splice/mitre for the lower or first named end), `sequence` (phases, storey
  tier, type rank, cg, id ordering; a pick waits for its supports, a support loop falls back to the lowest) and `plan`
  (only cranes with a chart, the farther chart row, `deductKg`, hook height, straight lift and carry time, free/finish
  with ready times, statuses out/over/high/hook/ok, `erect.loose` and `erect.*` issues, the phase/order `early` flag,
  summary with heaviest/tightest and the assumptions). 1 node-oracle test (whole plans equal against the JS module for
  a 6-member model: default two-crane, stressed small-crane, low-hook and no-crane setups; fixture
  `apps/detailcraft/detail/tests/data/erection_plan_oracle.json`). Open: the erection UI panels and the command wiring.
- **D118, framing shop sheets (FP14.detailcraft.117).** `cc_detail::framing::panel_page` builds the A3 landscape
  display list of one panel's shop sheet (border; piece rects with plate/small-piece texts at the JS thresholds; roof
  rafters as full-width lines; wall openings dashed from the plate base; overall width/height dimension lines and
  texts; title or the `sheet` word; cut list in two columns (8 rows each) with the `kinds` words; the title-block
  foot `project   Scale 1:N   pieces   date` and the note; `words` overrides) and `panels_pdf` writes one page per
  panel (titles from `names`, PDF title `o.title` or "Framing panels") through `pdf::to_pdf`. The `wall_panel`,
  `floor_panel` and `roof_panel` results now nest their `spec` (`{ spec, pieces, issues, width, height, summary }`)
  as the JS does — the earlier Rust slices flattened the spec keys, which made `panel_page`'s `panel.spec.kind`
  lookup read null (a fixed bug; `panel_svg`/`place_panel` already read `spec`). 1 node-oracle test on the fixture
  `apps/detailcraft/detail/tests/data/framing_page_oracle.json`: the default wall page (43 items, title block "P   Scale
  1:12   13 pieces   2026-01-02"), the LGS wall with an opening and custom words (85 items), the floor page and the
  roof page (30 items), the page content streams equal to pdf.js's `contentStream`, and the PDFs' header, title, page
  count and inflated streams (the compressed bytes differ from Node's zlib and are not compared). Open: the framing
  panel UI and the command wiring.
- **Not started.** All feature slices of the plan (connection templates, shaped plates and cutting DXF, tapered built-up beam, unit table/prefs, reinforced concrete, frame
  analysis, design and joint checks, foundation checks, constructability, mitres, steel stair, framing panels,
  erection movie, supplier stock, reference pictures, IDS, issues and revisions, follow in live, my objects, split
  view, USD, workspace/shell, undo hook/report, shared live/classroom/presence).
- **D119, RC elements part 1 (FP14.detailcraft.118).** `cc_detail::rc::elements` ports `rc/elements.js` up to the bar
  placing helpers: `KINDS`, `settings_defaults`, `defaults`, `clean_settings`, `clean_element` (the untrusted records of
  beams, columns, slabs and walls: positions/shape refusals, sizes, covers, bar specs with n/nw/nd and custom Ø bars,
  stirrup/tie zones with hook 90/135, end hooks, supports, laps, openings with fit refusals, slab/wall mesh layers and
  dropped entries, 0.14 set-out rules through `cleanRule`, and non-default lap plans kept), `layout`, `spread`,
  `stations` and `stationsByRule` (a refused rule falls back to the typed spacing and is noted in the issues list),
  `true_spacing`, `pieces`, `code_opts`, `beam_frame`, `column_frame`, `panel_frame` (slab and wall frames with their
  opening rectangles) and `aci_cover`. `rc::setout::rule_value` exposes a cleaned rule as JSON. `rc::mesh` clean
  guards now accept arrays as JS `typeof === 'object'` does (an array layer is refused with `mesh-type`, as the JS
  does, not `mesh`). 1 node-oracle test on `apps/detailcraft/detail/tests/data/rc_elements_oracle.json` (settings,
  four cleaned elements, the imported beam, 16 refusals, layout, stations plain/short/exact/ruled/short-rule/refused,
  trueSpacing, pieces, codeOpts, the four frames, aciCover). Open: `elementBars`, `panelBars`, `bodyOf`,
  `checkElement`, `startersBelow`, `cleanRc`/`rcBuild`/`rcAnchor`, readRebar IFC, schedule/IFC wiring.
- **D120, cleanRc (FP14.detailcraft.119).** `cc_detail::rc_detail::clean_rc` (and `clean_rc_uid` with the caller's id
  function) ports the file's `rc` cleaning: settings via `cleanSettings`, mesh sheet types via `cleanMeshTypes`,
  elements through `cleanElement` with `uid(e.id, 'r')` and phase 1..999 (invalid element → refusal words through
  `err_text`), loose bars through `cleanLoose(b, BARS)` with `uid(b.id, 'x')`, an auto `Ø<d>` bar name when no table
  size matched and a dropped count; warnings (refusals and `rc.warn.loose-dropped`); null when the file keeps nothing
  (no elements, no loose, no settings, no mesh types). `rc::loose::bar_of` is public and `table_sizes()` gives the
  table's sizes for `cleanLoose`. 1 node-oracle test on `apps/detailcraft/detail/tests/data/clean_rc_oracle.json`
  (two refusals, five elements with phases 2/0/1000, loose bars with a custom diameter and a duplicate default id, four
  mesh types; the warnings equal the catalog's words; null, empty and only-settings files). Open: `rcBuild`/`rcAnchor`
  (need `elementBars`/`checkElement`), readRebar IFC, schedule/IFC wiring.
- **D122, USD foundation (FP14.detailcraft.123).** `cc_detail::usd_codec` ports the cc-usd shared foundation: the
  45-key `ccusd.*` message table with `msg` `{name}` fills (`{{`/`}}` literals, missing/null fills kept, unknown keys
  echoed), `UsdError` with `damaged`/`unsupported`/`too_big` wrappers, `LIMITS`/`limitsOf`, half-float conversion
  (V8 Float32 round-to-nearest-even, subnormals, NaN payload), `ByteReader` (checked u8/i8/u16/i16/u32/i32/f32/f64/u64/i64/
  word/bytes/seek/count with safe-integer u64/i64 and `damaged`/`too_big` refusals), `ByteWriter` (grow, seek, align,
  result), LZ4 block decompress/compress (4-byte hash greedy matcher, last-12/last-5 rules) with the chunk wrapper
  (single-block flag, chunk lengths, 0x7e000000 chunk size) and the integer coding (`encodeInts`/`decodeInts` 32- and
  64-bit: most-common delta with larger tie break, 2-bit codes, small/medium/large widths). 3 tests against node oracle
  values (exact compressed bytes for the test inputs and the 600-byte sequence, reader/writer hex, half values,
  message strings, integer pack hex and decode, damaged/invalid refusals). Open: `.usda`/`.usdc` readers and writers,
  `.usdz`, stage/scene/build, IFC and ModelCraft export, USD panel wiring.
- **D123, USD geometry, SDF layer model and USDA writer (FP14.detailcraft.122).** `cc_detail::usd_geom` ports `usd/geom.js`
  (matrix mul/invert, transform points, translate/scale/rotate/quat, `valueAt` time samples including default/null
  handling, local/world/stage matrices, visibility and purpose, primvars, `meshOf` with indices/holes/orientation and
  subdivision, built-in shapes, units and up axis to metres Z up); `usd_sdf` ports `usd/sdf.js` (the type table with
  kinds/roles/type info, identifiers and property names, path parsing/joining/children/parents/absolute paths, layers
  and specs, field get/set, attributes, relationships, variant sets, list ops); `usd_usda` ports `usd/usda-write.js`
  (value and metadata text, prim blocks and the layer text). 5 node-oracle tests (matrices and values at a time, the
  stage/mesh/shape reading, the SDF types/paths/layer edits, USDA values and layer text on
  `apps/detailcraft/detail/tests/data/usda_write_oracle.json`). The stood-down agent's WIP was finished here: the
  `truthy` call fix, the `usd_usda` compile errors (field lookup, specifier type, oracle path), `pub mod usd_usda`, and
  the test comparisons normalised (whole floats against oracle integers; two `valueAt` null-time expectations corrected
  to the JS result `prop.value`). Open: the USD readers and stage/scene/build/mcp modules, the USD UI.
- **D124, RC element checks (FP14.detailcraft.124).** `cc_detail::rc::elements::{check_element, starters_below}` port
  `checkElement` and `startersBelow`: laps (`lap-size` for bars over 36 mm, the lap length check), refused set-out rules
  (`setout-*` with the zone/role vars), lap-plan issues, anchorage per support (`anchor`, `anchor-hook`,
  `anchor-unknown`, `hook-room`); beams (cover per code, clear spacing, stirrup spacing by rule or typed, As,min,
  As,max under EC2, skin bars over 900 mm, tail note); columns (cover, rho limits, bar count, clear spacing, tie
  spacing by rule, tie size, end zones, crossties over 150 mm, the base lap from `startersBelow` or the
  `lap-base-none` note); slabs and walls (per-layer cover/clear/spacing under ACI 318-19 and EN 1992, trim notes, mesh
  layer cover/edge/lap/dropped/many, replaced layers, invalid meshes, minimum steel per direction with meshes counted
  by their wires, the one-face `layers` note, the edge note). `Ctx` gains `footings`. 1 node-oracle test on
  `apps/detailcraft/detail/tests/data/check_element_oracle.json`: the 8-element scene plus the column `c0` below `c3`
  and the footing `f1` under `c1`, the whole check lists compared for both ACI and EC2, and the three starters results
  (footing 600, none, column 775). Open: `rcBuild` (the model adapter over these), readRebar IFC, schedule/IFC wiring.
- **D125, rcBuild (FP14.detailcraft.125).** `cc_detail::rc_detail::rc_build(state, t)` ports `rcBuild`: each element's
  `elementBars` and `checkElement` into `items` and a `byId` map, the loose-bar groups, the mesh sheets marked over the
  whole structure (`assignMarks`, `meshList`, `laids`), the bar schedule (`rcSchedule` with `roleText` role labels; the
  loose groups as a `loose` element when any), the settings (default `cleanSettings` when the state has no `rc`) and
  the labels (`rcLabels`). The JS `try/catch` around one element's bars has no throw path in the port. 1 node-oracle
  test on `apps/detailcraft/detail/tests/data/rc_build_oracle.json` (column on a footing's starters, beam, slab with a
  mesh layer and edge bars, wall, one loose bar; items/loose/schedule/mesh/settings/labels compared whole with the
  Map-valued `byElement`/`byId`/`labels` converted in the oracle, 23 schedule rows ending in the loose `4X1`, and a
  state without `rc`). Open: the model/file and command wiring of `rc`, readRebar IFC, RC sheets/UI.
- **D131, USDC binary layer writer (FP14.detailcraft.131).** `cc_detail::usdc_write::write_usdc(layer)` ports `usdc-write.js`:
  the bootstrap header (`PXR-USDC`, version 0.8.0, TOC offset), value packing through the sdf type table (inline
  bool/u8/i32/u32/f16/f32/string/token, f32-exact doubles and i64/u64 32-bit inline, i8 matrix packets with diagonal
  bytes, quaternions in real-last memory order, packed i8 tuples, arrays with empty/inline paths, ≥16-element int arrays
  through `encodeInts` with the compressed flag, tokens/strings/paths/doubles/layerOffsets/variantSelection/payload/
  timeSamples/unregistered/duration/relocates, dictionaries, every list-op kind with reference customData packed before
  the list op), value dedupe by text, token/string/path interning, field and field-set deduplication, spec table
  (`SPEC_TYPES` index, `bad_scene` for unknown spec or value types), the depth-first PATHS tree (negated token for
  property elements, jumps 0/-1/-2/child offset, depth cap 4096), TOKENS (LZ4 chunk-packed bytes), STRINGS, FIELDS
  (token indices + 8-byte reps chunk-packed), FIELDSETS, PATHS, SPECS sections, the 16-byte-named TOC and the final
  seek/write. 1 node-oracle test on `apps/detailcraft/detail/tests/data/usdc_write_oracle.json` over two JS `sdf.js`
  Layers — a rich layer (metadata, dictionaries, relocates, doubles, paths, variantSelection, atoms, arrays of every
  scalar and tuple kind incl. 20-int array, matrix/quat attrs, time samples with a block, list ops of paths/strings/
  references with customData, relationships, variant set/children) and the minimal root — comparing both layers'
  bytes base64-exact with Node's `writeUsdc`, plus the bad spec type and bad value type refusals. Full cc-detail lib
  suite green: 139 passed, 1 ignored. Open: `usda-read`/`usdc-read`, `stage`/`scene`/`build`/`mcp`, `ifc`/`m3d`
  exports, `usd-detailcraft` (its earcut is `cc_m3d::earcut`), USD UI/dialog wiring.
- **D130, USDZ packages (FP14.detailcraft.130).** `cc_detail::usdz` ports `usdz.js`: `crc32` (reflected PKZIP),
  `is_zip`, `read_usdz` (EOCD scan in the final 64 KB + 22 bytes, central directory fields and local header offsets,
  directory entries skipped, ZIP64/encryption/compression/mismatched size refusals as `unsupported`, entry cap via
  `limits.zipEntries` as `too_big`, duplicates/overruns as `damaged`, root = first `.usda/.usdc/.usd` entry else
  `missing`) and `write_usdz` (stored entries, CRC-32, data start padded to 64 bytes with extra id 0x1986, central
  directory, EOCD; first entry must be a layer and names unique as `bad_scene`). 1 node-oracle test on
  `apps/detailcraft/detail/tests/data/usdz_oracle.json` (CRC-32 for empty/hello/300-byte sequence; exact package bytes
  for four entries including UTF-8 names and every padding case; read names/root/files; write refusals empty/non-layer/
  duplicate; read refusals not-zip/short/truncated/encrypted/method/ZIP64/too-many/missing/CD range, messages included).
  Full cc-detail lib suite green: 138 passed, 1 ignored. Open: the USDA/USDC readers and USDC writer, stage/scene/build/
  mcp, IFC/M3D exports, USD UI.
- **D129, mitre build and build.js cut planes (FP14.detailcraft.129).** `cc_detail::connections::build_mitre(conn, parts)` ports
  `buildMitre`: I-shape profiles only, section center lines (offset by `voff`) must meet within 1 mm, each member
  reaches the joint from the named end and its far end lies across, angle `eA·eB`, refusal under 15° (`conn.err.mi-sharp`)
  and in line (`conn.err.mi-line`), squareness warning (`conn.warn.mi-twisted`), size mismatch warning, plates require both
  webs in the joint plane (`conn.err.mi-plates-web`), `mGap`/`tp` faces and `Plane`s (`member/end/n/p`), section corner
  cuts along `out`/`w`, mitre end plates `PL<tp>x<width>` with rotation and `attachTo`, bolt rows (pitch or spread, optional
  `outRow`), gauge/edge/pitch/flange/plate-width/stiffener-room checks with `conn.warn.*` texts, plate welds all round
  and web-stiffener pairs with welds, `info` `{ angle, cut, J, n, out, w }` (exact key order). `cc_detail::build`:
  `Made.planes` applied to drafts (`plane.start`/`end`, last wins per end), member part cut faces
  `F = { c: (n·(p-o) - voff n·v)/nx, ku: -n·u/nx, kv: -n·v/nx }`, end extents `min`/`max` over the section box and length,
  `part.endCuts = { start, end } | null` (serialized only for member and stair parts), `build.err.cut-plane` for a plane
  along the member and `build.err.cut-to-nothing`; `Built.infos` carries each connection's `info` and `built_json` adds
  `infos`. 1 node-oracle test on `apps/detailcraft/detail/tests/data/mitre_build_oracle.json` (13 scenarios: 90° corner
  plain and plates-web refusal, vertical beam/column plates+bolts+welds, option set with pitch/outRow/stiffeners/mixed
  profiles, stiffener set, 45° angle, twisted rotation, non-I, in-line, near-line, far offset, acute 4.3°; parts, bolts,
  welds, problems and infos compared whole; the JS oracle loads the same English catalogs as Rust). Full cc-detail lib
  suite green: 137 passed, 1 ignored. Open: mitre preview/dialog UI, stair plane cuts (`app/stair.js` has no `planes`;
  the steel stair generator's records carry their own), plant parts in `build.rs`.
- **D128, mitre connection model wiring (FP14.detailcraft.128).** `cc_detail::model` `add_connection_in` gains the JS
  `mitre` branch (both members exist by index or scan, `a !== b`, `aEnd`/`bEnd` `start`/`end` defaults, any end already
  named by an existing mitre — either side — is `model.err.end-taken`, params spread over `MITRE_DEFAULTS`);
  `read_core` keeps `type: "mitre"` with `a`/`aEnd`/`b`/`bEnd` and drops `a === b` connections; `members_of_s` (and the
  reference model's copy) returns `[a, b]` for mitre. `state::param_names`/`kind_params` include the mitre kind (so
  params are cleaned and typed-read); `read_typed::CONN_KEYS` gains `bEnd`. The reference model's `to_json` now mirrors
  `Model::to_json` (`formatVersion: 3` always; `version: 3` on a member outline; `version: 4` on an rc element `rule`),
  restoring the `edits_as_the_reference` parity that the `.127` `formatVersion` addition had broken. 1 node-oracle test
  on `apps/detailcraft/detail/tests/data/mitre_model_oracle.json` (mitre add `j3` with params, taken-end/same/missing
  refusals, `updateConnection` params, whole state and saved text; file read keeps two mitres with default cleaning —
  `tp 99999` → 20, `plates "yes"` → 1, `grade ""` → A325, `stiffT 14` kept — and drops `a===b` and missing member with one
  `model.warn.connections`). Full cc-detail lib suite green: 136 passed, 1 ignored. Open: `buildMitre` and the build.js
  plane cuts (`endCuts`/`part.endCuts`), mitre preview/dialog, `agents.rs` connection-kind schema.
- **D127, RC model/file wiring (FP14.detailcraft.127).** `cc_detail::model` ports `Model`'s RC surface: `rc_state` (default
  settings + empty lists), `drop_rc_if_empty`, `add_rc` (cleanElement, next `r` id, phase 1..999, `rc.err.too-many` /
  refusal words), `update_rc` (mergeInto + cleanElement, phase patched or kept, `rc.err.gone`), `remove_rc`,
  `save_mesh_type` (cleanSheetType, same name replaces, 100 cap, `touched`), `delete_mesh_type`, `set_rc_settings`
  (spread + cleanSettings, `touched`), `add_loose` (next `x` ids) and `remove_loose` (ids or all when absent/null).
  Phases: `with_used_phases` and `remove_phase` count/keep `rc.elements`, `setPhaseOf` updates `rc:<id>`. `to_json`
  writes `version: 4` when any element carries a `rule` (`usesRules`), and every save now carries `formatVersion: 3`
  (`history/ids.js` FILE_IDS). File read keeps the cleaned `rc` with its `warnings` folded into the model warnings,
  `touched` and the used phases. `rc_detail::clean_rc_uid` takes an `FnMut` id function and `rc_err_text(code, vars)`
  is exposed; `err_text` wraps it. 1 node-oracle test on `apps/detailcraft/detail/tests/data/rc_model_oracle.json`
  (two models: ids `r1`/`r2`/`x3`/`x4`/`r5`, error keys for bad mesh type name/values, gone, bad kind, bad phase; whole
  state and saved JSON for model A (version 4, rule) and model B (version 2, rc dropped); plus a version-4 file read
  back: 1 kept element, 1 loose bar with bar `#4`, mesh type, touched, 2 warnings, phase 2). Open: `detail.*` RC
  commands/UI, feeding IFC loose bars into `ifc_import.rs`, RC sheets. `withUsedPhases` includes `plant` phases since DET-022
  added plant records to the model.
- **D126, IFC rebar reader (FP14.detailcraft.126).** `cc_io_detail::read_rebar::read_rebar(f, to_mm)` ports `readRebar` of
  `rc/loose.js` over the `ifc-import.js` acc: `IfcReinforcingBar` whose body is `IfcSweptDiskSolid` or
  `IfcSweptDiskSolidPolygonal` (directly or through `IfcMappedItem` + `IfcCartesianTransformationOperator3D`) with
  `IfcLocalPlacement` chains, `IfcAxis2Placement3D` frames, `IfcPolyline`, `IfcIndexedPolyCurve` (line and arc
  segments; arcs as the tangent-intersection vertex from `arcVertex`, radius kept; the polygonal `FilletRadius` wins),
  `IfcCompositeCurve` (polylines + `IfcTrimmedCurve` of an `IfcCircle` with `SenseAgreement`), nominal diameter or
  2×radius, tag (20 char) and name (60 char), `BarLength` as the file length, hosts from `IfcRelAggregates` /
  `IfcRelNests` (ifc Project/Site/Building/BuildingStorey/Space hosts skipped), the hosts map by guid, and the skipped
  reasons in first-seen order (`curve`, `trim-params`, `half-circle`, `no-shape`, `not-swept-disk`, `far`). 1 node-oracle
  test on `apps/detailcraft/io-detail/tests/data/read_rebar_oracle.json` with a fake ifc-import acc in Node over the same
  entities as the STEP fixture in the test (4 bars: straight with host and file length 500, indexed polycurve with an
  arc (rc 500 from the arc, overridden by the polygonal fillet radius 20), composite hook (rc 20), mapped sweep moved
  1 m; skipped curve/not-swept-disk/no-shape/far; the hosts map with Beam H1). Open: feeding the bars into the model in
  `ifc_import.rs` (`rc` definitions, loose bars, regenerated count), `rc` model/file + command wiring.
- **D121, RC bodies and anchors (FP14.detailcraft.120).** `cc_detail::rc::elements::body_of` ports `bodyOf` (the beam
  box from its frame, the column box from its rotated frame, the slab/wall panel box with the openings in panel
  coordinates) and `cc_detail::rc_detail::rc_anchor` ports `rcAnchor` (a loose bar's middle point; the centre of an
  element body's top face; null for an unknown id, another reference kind, a null reference or a model without `rc`).
  1 node-oracle test on `apps/detailcraft/detail/tests/data/body_anchor_oracle.json` (beam, 30° column, 15° slab
  with an opening, two walls, two loose bars; 13 references). Open: `elementBars`/`panelBars`/`checkElement`/
  `startersBelow`, `rcBuild`, readRebar IFC, schedule/IFC wiring.
- **D122, RC element bars (FP14.detailcraft.121).** `cc_detail::rc::elements::{Ctx, element_bars}` ports `elementBars`
  and `panelBars`: beams (supports found at the columns whose footprint holds an end, else the typed support lengths;
  bottom/top layers with spread positions, hooks or straight ends, the top-bar and clear-spacing code options, lap
  share and lap/stock lengths, `planRun` pieces per bar, side-by-side or lap marks, anchorages with `legShort`, skin
  bars, stirrups by `stations` with the zone rules and their issues), columns (perimeter long-bar positions, splice or
  hook tops, laps, ties), slabs and walls (mesh-replaced layers with `layMesh`/`assignMarks`, mat rules with fallbacks,
  openings cut with trim bars, the splice extension, edge U-bars, `info.layers/frame/edge`), the collector that groups
  bars by role/bar/shape/dims/length, and the lap / set-out issue lists. 1 node-oracle test on
  `apps/detailcraft/detail/tests/data/element_bars_oracle.json`: 8 elements (two columns reused as beam supports, a
  hooked beam, a rotated hooked column with a lap, a slab with a mesh bottom layer, edges and an opening, a two-face
  wall with a set-out rule, opening, splice and trim bars, a one-face wall without edge bars) compared whole.
  Open: `checkElement`/`startersBelow`, `rcBuild`, readRebar IFC, schedule/IFC wiring.

- **The PRO-cad1 style in every app (FP14.96).** Under PRO-cad1 (what the SerenityOS program starts with) a DWG or
  DXF opens for editing, with the layout's title bar, ribbon, options line and view bar, from every way in: a file
  on the command line, Open, a recent file, the Sample menu, the start screen's CadCraft tile. Before, those gave
  the read-only view under the old app bar, and only "New drawing" gave the layout. The other seven apps get the
  layout's title bar and, under it, a row in the same skin with a File button (Open, New drawing, New building, the
  samples, recent files) and what the old bar carried. Open: those seven apps have no ribbon tabs of their own in
  the layout (their tool strips are as before, under the row); the start screen keeps its own bar (the released start
  page has one of its own); the old arrangement is still the default of this tree's desktop and browser programs
  and can still be chosen in Settings; a drawing the viewer reads but the importer refuses stays in the read-only
  view, under the title bar and the row (by the code; no such file was at hand to see it); BimCraft's read-only DWG
  view (print view, Find, the Drawing panel) is not reachable under the
  layout, because a drawing is edited at once; Paper / Model is in Settings only.
- **T1, drawing tools (FP14.10–14).** READYOUTLINE / -READYOUTLINE, QRCODE, TCIRCLE, CHAMFERNOTE and BOXJOINT /
  -BOXJOINT are in the engine with the reference's prompts, options, defaults and lines, each one undo step, their
  models in `cc_cad_geom` (`outlines`, `qrencode`, `tcircle`, `chamfernote`, `boxjoint`) checked against the reference
  run under Node (45 unit tests, 21 end-to-end tests in `apps/cadcraft/engine/tests/fp14_t1.rs`). Open: the READYOUTLINE and
  BOXJOINT dialogs with their previews (both names ask on the command line), sizes kept between visits, lengths typed
  with a unit or arithmetic at these prompts (the 0.5 length reader), TCIRCLE's measure of text with inline format
  codes, right-to-left runs or 8-bit fonts (framed by its plain layout), and for CHAMFERNOTE the keys on every object
  and their carriage in DWG and DXF (`file-keys.js`; the command keys the chamfer and its sides itself, and a saved
  file does not keep the link), the settings' carriage in a file and their Settings page. Two bounds are the port's
  own: BOXJOINT refuses an edge of more than 2,001 fingers, and a QR code's unnamed block name ignores names numbered
  2^53 or more.
- **T2, layers (FP14.20–25).** LAYTRANS, LAYWALK / LAYWALKSEL, KINDLAYER, -LINETYPE, linetype files and filters inside
  filters are in the engine with the reference's rules and tests (FP14.20 to FP14.25). Open: the four windows
  (Translate layers, Layer walk, Settings › Layer by kind, the Linetype manager), which the commands hand over to
  through `Host::lay_trans`, `layer_walk`, `layer_walk_mark` and `linetype_manager`. A drawing keeps no shapes or
  texts with its linetypes, so complex linetypes are read from and written to `.lin` text only, not kept in the
  drawing, drawn, or saved to DXF/DWG. The display walk still lays dashes out the 0.12.1 way; 0.14.0's centred layout
  is in `cc_cad_geom::linetypes::dash_laid`, unused by the walk. KINDLAYER's kind is typed as its word, because the
  command line has no undefined short forms (`optionkeys.js`); tables, center marks, centerlines and rebuilt
  dimensions do not ask the table because those commands are not here. `-LAYTRANS` (the typed form of the Translate
  layers window) and `-LAYERFILTER` Inside are this port's own; the reference has no command-line form of either.
- **T3, selection sets and clean-up (FP14.30–34).** Named selection sets, saved Quick select filters by name and
  CLEANUP are in the engine, with the reference's command-line prompts. Open: -SELECTIONSET's Hide, SHow, Isolate and
  End wait for objects hidden for the session (0.12.1 `objhide.js`: ISOLATEOBJECTS, HIDEOBJECTS, UNISOLATEOBJECTS, and
  `Doc::visible` knowing them). At "Select objects", Q asks for a saved filter by name and does not open the Quick
  select dialog. A filter can be run but not yet saved from this app (the reference saves it in the dialog). A saved
  filter on the `class` property matches nothing, because Quick select here has no classes. The Selection sets panel
  and the clean-up window are not built (`Host::selection_sets_panel`, `Host::reveal_objects` and `Host::geom_clean`
  are the hooks). The `CADCRAFT_SELECTION` block is written one piece per POINT numbered from 0, where the reference
  writes 40 per POINT numbered from 1; each app reads the other's files. CLEANUP's own gap comes from this tree's
  extents, so a drawing with text may get a slightly different default than 0.14.0, whose text metrics changed.
- **T4, dimensions (FP14.40–43).** DIMBREAK Auto now opens a gap where a dimension's line runs through text (texts and
  paragraphs, other dimensions' text, multileader notes, texts and attribute values in block references), and
  DIMREBUILD (DIMRB) turns the loose lines, arrow heads and numbers of an imported PDF or an exploded drawing back
  into linear, aligned, radius and diameter dimensions from the command line; the finder matched the 0.14.0 module bit
  for bit on 459 test sheets (1,766 finds). Open: the DIMREBUILD window (ticking finds one by one, choosing style,
  layer and scale, moving the pieces to a layer that is off; the engine functions for it are there), a dimension style
  by name for the new dimensions (they take the current settings; their layer is the drawing's layer for dimensions,
  FP14.43), texts inside parametric blocks as one reference shows them (the block's own objects are read), QDIM on
  block references (QDIM is not ported), and angular and ordinate dimensions, tolerances and numbers drawn as
  outlines, which the reference does not find either. Kept from the reference: DIMREBUILD's question ends "[All]
  [All]", because its text carries a one-word list that the dropping rule (a list with a "/") leaves in.
- **T5, layouts, viewports, wipeouts (FP14.50–59).** WIPEOUT (WIPE) makes the object (a closed polyline marked
  `wipeout`, by corners or from a closed polyline) and keeps the frame setting in `meta.wipeframe`, but the drawing
  code does not paint it: on screen and on paper a wipeout is its outline and hides nothing, the frame setting changes
  nothing visible, and DWG/DXF neither read a file's wipeout as one (it comes in as its frame) nor write one, nor the
  frame variable. VPHIDE / VPSHOW keep the list of hidden objects on the viewport (`vp.hid`, by object key) and plots
  leave those objects out; the screen does not (the editor's display shows the model through every viewport
  unfiltered, as it does for layers frozen or overridden in a viewport), picking and snapping still find them, no
  window answers VPSHOW's pick among hidden objects yet (All works), there is no Properties row, and the lists do not
  survive a DWG or DXF save (no CCKEY xdata, no classes payload). Objects get a key only when first hidden; the tree
  does not hand keys out when an object is made or a file is opened. VPLAYER has 0.14.0's Color, Linetype, LWeight and
  TRansparency, `?` and Reset for them; the panel is open. MODEL and NEWLAYOUT are commands; LAYOUT still makes a
  sheet at once (0.14.0 asks -LAYOUT's options first, which need `layout-ops.js` and the `cmd.layouts.*` /
  `layoutops.*` words, absent here). The MODEL / PAPER switch exists as a rule (`cc_cad::spacetoggle`) that no window
  shows yet.
- **T6, files (FP14.60–64).** SVGIN reads an SVG (or .svgz) with the reference's reader, ported function for function
  and compared with it on 144 texts, and places lines, arcs, circles, ellipses, polylines and solid fills in one undo
  step. Open: Bezier curves are left out and counted (the reference makes splines; this tree has no spline object);
  the dialog (width or scale, one block, groups as layers: the model has them, the command places loose objects at the
  file's size); SVG from Open and drag and drop; no host implements `pick_text_file` yet. Backups: `.bak` and `.sv$`
  open by content (`cc_io_cad::backupfile::open_backup`), and the keep-a-backup rules are `cc_engine::backup_save` for
  a desktop host; open are the wiring into the window's Open and Save, the Settings row, CBOR backups (no `dxf-cbor`
  reader) and the browser's folder handles. HTMLOUT: `cc_io_cad::htmlpage` has the snap points, the scale and the
  page's assembly; open are the plot's SVG writer (`toSvg` by layer), the viewer script, the Plot dialog's button and
  the command itself. Kept from the reference, and wrong: a circular arc that sits in a run with other kinds of curves
  is placed with start and end angle 0 (`svgin.js`). The port's own bounds on an SVG file, beyond the reference's 20
  MiB, 50,000 curves and 8 levels of `<use>`: 1,000,000 elements, 1,024 levels of nesting, a scan budget for tags that
  never close, a walk budget for chains of `<use>`, and a refusal of coordinates that are not finite numbers. Not
  started from this slice's row of the plan: compare with a file, templates (.dwt).
- **T7, changed commands (FP14.70).** POLYGON has 0.14.0's level bottom side, Edge and Star, and COPY has Array,
  Measure and Divide, with the reference's own corner and offset values in the tests. Open: a typed star radius reads
  one length, where the reference's `readLength` also takes arithmetic (`2*30`); the radius question's `radial` hint
  is not passed on; OFFSET's Both and Cap (0.13) wait for `offsetGap` and OFFSETGAPTYPE, which 0.12.1 had and this
  tree does not; the point filters (.X, .Y, .XY), TT and TRACKING, the deferred perpendicular start and the grip in
  the middle of a polyline segment are input-layer changes not brought forward.
- **Seen on the way, not fixed.** Undo of an erase puts the object back last in the draw order (the reference puts it
  back where it sat). The hidden WP / CP options at "Select objects" are labelled with whole sentences, so typing the
  start of "Specify first point" starts a polygon selection. Quick select has no `class` property. BOXJOINT's own
  bound of 2,001 fingers on an edge prints `boxjoint.err.number`, whose words do not fit that case. Words in no
  catalog file here: `objhide.*`, `sel.help.poly`, `sel.opt.wpolygon`, `sel.opt.cpolygon`, `cmd.layouts.*`,
  `layoutops.*`. `CmdDef` has no help text and no hidden flag, so the new commands' help lines are unused and
  LAYWALKSEL is listed like any command.
- **Studio's start screen (FP14.94).** The start screen is laid out as Studio 0.14.0's hub page: tiles with the
  installed version and Open, recent files with the app filter, the Open a file card, Help and What's new with the
  update status (`cc_ui_egui::hubupdates`, the hub's `updates.js` with its answers from node; this build's state is
  "This build has no updater."). Differences kept on purpose: the page's own bar is not drawn, because the window's
  bar above it already has the name, the test-version tag, Open, Help and Settings, so the version tag sits on the
  "Your apps" line; a tile's Open opens the app on its sample (or asks for a file where the app has none), where the
  reference opens the app empty; CadCraft's tile keeps New drawing; Help is a card with the four topics folded, where
  the reference opens a dialog; What's new has one line for the build, where the reference lists each app's release
  note. Every tile shows the workspace version (0.15.0), which is the install's version as the reference's tile title
  says; it does not mean each app has that release's features: the apps carry chosen parts of 0.14.0 and later
  releases (per app, see each forward-port plan). Open: everything of
  0.14.0's hub that needs an account, the site or the desktop shell: the add-ons line and its download dialog
  (`addons-studio.js`), sign-in and the account card, cloud files, joining a live session, the windows list and undo
  across apps, offline copies, the site's news posts and "a newer version is out", Connect your AI, the machines and
  firm standards cards, the tabbed Settings dialog of the hub, and `engineLabel`.
- **From the review of the new code.** An independent read of the SVG importer and of the document core's new passes
  (2026-12-11) found three defects that are fixed (FP14.93: white space a failed tag attempt read was not charged to
  the reader's budget, so a small `.svgz` could cost minutes; a copy of n selection-set members cost n² compares;
  every chamfer note was written again when one changed) and these that are open. The chamfer-note pass collects its
  notes from the model but looks its chamfers up in the open space, so a change to a keyed model object made while a
  sheet is open leaves the notes as they were. New object keys for chamfer notes come from a counter of the running
  program, so a replay of the same commands in another session gives other keys (the reference draws random ones). An
  SVG of 50,000 small filled circles (under 1 MB) builds a 49-point hatch each, about 150 MB while it is placed, and
  the objects are built twice (once for the outline at the cursor, once to place). The 20 MiB limit on an SVG is on
  its bytes: text that is not valid UTF-8 grows up to three times when read, and the limit is applied after the host
  has read the file. Renaming a layer to a name that already has an override record in a viewport merges the two
  records (the older `frz` list has the same shape).
- **Not started.** The add-ons, the 22 foreign 2D converters (`app/cvt2d/`), R10 and R12 DWG reading, templates
  (.dwt), Content from a drawing, linked drawings as overlays with the repair panel, compare with a file and the
  review rules, standards checking (STANDARDS, CHECKSTANDARDS), tool palettes, the marking menu, the color dialog and
  font picker, the plot additions (several model windows in one PDF, JPG / BMP / TIFF), the Conceptual visual style,
  UCS on a face, LISP's new functions, and the other seven apps' own 0.13 and 0.14 changes.

- **ModelCraft forward-port (FP14.modelcraft.1, 0.14.0).** Landed: building class and status on placements (`ifcClass`
  / `ifcStatus` in the model file, cleaned on load, saved only when set), the IFC4 classed-element export with Status in
  the common property set, measured BaseQuantities and folder flattening (`cc_io_m3d::ifc::export_ifc_report`), the
  model report by tag/material/component with CSV (`cc_m3d::report`), and the commands `model.edit=class:…`,
  `model.edit=report:<by>[|count]`, `model.report`; lang keys `bc.*` and `mrep.*` in en and es-MX. Entity info's Building class and Status pickers are in (FP14.modelcraft.7:
  `bclass_picker` in `mcpanels.rs`, one undo step per choice, `bc.*` words, mixed/plain/none states). The Model report panel is in (FP14.modelcraft.9: `mcmodelreport.rs`, `model.edit=model-report` and report-* actions,
  scope buttons, grouping, hidden toggle, table, click a line to select, Copy and Save as CSV, following the model
  each frame; tests in the module). The IFC export now prints the class-counts line (`bc.export` with `bc.count.*` words and generic elements;
  FP14.modelcraft.16, `mcact::ifc_export_message`). Open in this slice: the IFC export dialog itself; the headless
  `model.edit=report:<by>` text form remains. The rest of the ModelCraft 0.14.0 delta (NURBS, meshes, nodes/flow, USD/ACIS/IFC/3DM link/EXR/raster, render
  engines/rt, print tools and cut lists, live/XR/animation, hand-offs, variables, wrap, weld, freehand, set-face-angle,
  shapes, swept solid, contours, match-photo, paint colors, model report panel, my-objects, split-view, unit prefs,
  workspace/viewports) is planned in [forward-port-modelcraft-0.14.md](forward-port-modelcraft-0.14.md).
- **ModelCraft variables and lencalc (FP14.modelcraft.12, 0.14.0).** `cc_m3d::lencalc` ports `lencalc.js` (tokenizer
  with lengths' own dashes/slashes, Unicode names, functions abs/round/ceil/floor, refusal codes and positions,
  `nameKey`), and `cc_m3d::variables` ports `variables.js` (clean/name rules, evalAll dependency order and loop chains
  without recursion, lookup, closest spelling, usedIn, add/set/rename/remove/importRows, CSV); the Model carries the
  optional `variables` key saved/cleaned/loaded/reset and undo snapshots include it; `cc_m3d_tools::units` `parseLength`
  and `parseValue` take arithmetic and names (plus km/um/yd/mi/mil suffixes), the value box and ModelCraft length fields
  read the open model's variables, and `mcvars.rs` is the Variables panel (`model.edit=variables`, `vars-add`,
  `vars-rename`, `vars-set`, `vars-delete`, `vars-copy`, `vars-paste-*`, results and status, module test; JS
  `test-variables.mjs` ported). FP14.modelcraft.15 adds value-box name completion (Tab and a clickable list; not after a unit) and the panel's Last used
  column. Open: per-field name completion outside the value box, the computed-result preview before Enter, and the shared
  unit table / unit preferences (later slice).
- **ModelCraft wood joint seat (FP14.modelcraft.39, 0.13 MW.106).** `cc_m3d::woodjoint::find_seat` ports the seat half of
  `wood-joint.js`: bounds/eps, flat sides (coplanar connected triangle groups, edge-companded components, loop boundary),
  the candidate seat pairs (opposed normals, same plane, outline inside the host), the touching/ambiguous/swap rules,
  the frame (v up; a turned rectangle takes its longest edge as u) and the refusal codes apart / not-flat / overlap /
  open / no-swap; `SeatOps::overlap_volume` through `ManifoldBool`; the JS findSeat assertions ported in
  `io-m3d/tests/wood_joint_seat.rs` (rail/leg, swap no-swap, equal boards tie, shelf/side, apart/overlap/open, turned
  30° far from origin). FP14.modelcraft.40 adds `jointSolids` in `io-m3d/src/woodjoint_solid.rs`: seat inset by the shoulders (rect; non-rect
  shoulders need a CrossSection offset that this kernel does not have yet), tongue prism, thickness probe, through/gap/
  bottom-gap pocket, tongue added and pocket cut, split test by decompose_count, added/removed stats; JS assertions
  ported in `io-m3d/tests/wood_joint_solid.rs`. FP14.modelcraft.41 adds the Wood joint dialog in `mcwoodjoint.rs` (`model.edit=woodjoint`, `wood-joint`,
  woodjoint-swap, woodjoint-cancel, woodjoint-make): the pair check (two selected solids, seat found), start figures
  from the seat and the thickness probe, kind/shoulders/length/depth/through/gap/bottom-gap fields, stats line,
  refusals, Swap, and replacing both boards by new group definitions in one undo step. FP14.modelcraft.43 adds the side picture (host/tongue rectangles, tenon and pocket in the seat frame). Open:
  non-rect shoulders.
- **ModelCraft vase body and sections (FP14.modelcraft.33, 0.13 MW.101).** `cc_m3d::vase` ports the base of
  `vase-solid.js`: BODIES/SECTIONS/PATTERNS, max_rows (triangle limit), the monotone cubic body profile with
  Fritsch–Carlson controls, drawn profiles (3–12 points, clamped/held at wall + 1), the width/rows sampling, the
  cross-sections round/polygon/star/wave/outline (with the twice-crossed outline refusal) and offset_ring mitres; the
  JS body/section assertions are ported in `m3d/tests/vase.rs`. FP14.modelcraft.34 adds drain-hole planning (`normalize_holes` current and old forms, `plan_holes` middle hole,
  ring from the start angle at the circle radius, left-out reasons edge/middle/neighbour, 25-hole limit; assertions in
  `m3d/tests/vase.rs`). FP14.modelcraft.35 adds `vase_solid` (profile sampling, patterns ribs/rings/diamond, twist, foot bevel/recess, hollow inner rings with slope-corrected wall, thinnest measured against the outer skin, overhang, drain holes planned and cut through BoolOps, stats/rings; base mesh cases and refusals in `m3d/tests/vase.rs`). FP14.modelcraft.36 adds `saucer_solid` (gap wider than the foot, wall/floor/rim, inner/innerTop rings) and `lid_solid`
  (lip inside the mouth, plate, cap, optional knob, solid-vase refusal); assertions in `m3d/tests/vase.rs`. FP14.modelcraft.37 adds the hole-cut CSG assertions with ManifoldBool (`io-m3d/tests/vase_csg.rs`): three holes
  dropping the volume, middle + ring layouts and start angle, neighbour/middle/edge left-outs, old forms equal, plan-only
  unchanged, no-ops cut refusal and the 25-hole/nothing-fits refusals. FP14.modelcraft.42 ports the remaining small vase mesh assertions (twist mouth ring, star mouth/thinnest/wall, ribs/rings/diamond closed, star and plain lids) into `m3d/tests/vase.rs`. FP14.modelcraft.48 adds the vase dialog drawn-profile text entry (points as fraction:radius pairs) and Pick outline (a
  selected face outer loop in mm, setting the section to outline). FP14.modelcraft.55 adds the drawn-profile canvas editor (the profile polyline and its points; drag a point, endpoints
  fixed at f=0/1, double-click removes a point above 3; the text field follows). FP14.modelcraft.56 adds a click on the profile line to insert a point between its two sorted neighbours (within
  12 px, up to 12 points). Open: the turnable vase preview. Settings are kept in `modelcraft.extras` (FP14.modelcraft.57).
- **ModelCraft picture frame base (FP14.modelcraft.28, 0.14 MW.463).** `cc_m3d::pictureframe` ports the base of
  `picture-frame-solid.js`: the nine profiles, `section_of` (rabbet, edge treatments square/chamfer/round/bead/step,
  overhang flattening at maxOverhang, self-crossing refusal, overhang angle/bridge), the outline family (rect, rounded,
  arch, oval with ring offsets), `frame_solid` (skin, extent, volume, triangle cap, stats) and `paper_size` /
  `simple_polygon`; the base part of the JS test ported (all 180 profile×outline×edge frames closed, flat volume and
  opening, ogee/scoop flags, oval/arch sizes, refusals). FP14.modelcraft.29 adds the turn tabs and the keyhole hang through `frame_solid_ops` and `BoolOps` (spots, prism/cylinder
  cutters, tab_spots; CSG test in `io-m3d/tests/pictureframe_csg.rs`). FP14.modelcraft.30 adds `split_frame` (four pieces with pegs and sockets, cut/join through `BoolOps`, the JS split
  test ported in `io-m3d/tests/pictureframe_split.rs` for all four outlines). FP14.modelcraft.32 adds the Picture frame dialog in `mcpframe.rs` (`model.edit=picture-frame`, pframe,
  pframe-cancel, pframe-make): fields, size/warning lines, refusals, frame or four split pieces placed in one undo step.
  Open: the turnable preview canvas and localStorage settings.
- **ModelCraft grid bin/baseplate layout (FP14.modelcraft.25, 0.13 MW.102).** `cc_m3d::gridbin` ports the pure layout
  half of `grid-bin-solid.js`: GRID (42 mm pitch, foot/socket/lip profiles, margins, limits), cleanFit (clamped copies,
  invalid values take defaults), ringPts/ring_rings, footHalf/footLevels/footRing, socketHalf/socketLevels/socketRing,
  lipHalf, fitClearances, loft skins, volume and extent; the table/ring/clearance assertions of the JS test ported.
  FP14.modelcraft.26 adds split_cells, margin_of, prism_yz, hole_skin, plate_hole, dove and cell_cut (the pure cutters and
  split rules, closed-skin checks in the test). FP14.modelcraft.27 adds `bin_solid` and `baseplate_solids` (join/cut through the `BoolOps` trait; the app wrapper
  `io_m3d::gridbin_bool::ManifoldBool` on the manifold kernel), with stats, the JS refusal codes as message prefixes, bins
  (lip/scoop/shelf/compartments/holes), baseplates (floor, holes, margins, bed splitting, tabs/sockets) and the CSG half of
  the JS test in `io-m3d/tests/gridbin_solid.rs`. FP14.modelcraft.31 adds the Grid bin and baseplate dialog in `mcgridbin.rs` (`model.edit=gridbin`, gridbin-cancel,
  gridbin-make): kinds bin/open/plate, fields and Fit page, size/pieces lines and refusal text, ManifoldBool build,
  each solid placed in one undo step (group defs via mesh_def, mesh over the group cap), selection of the placed parts.
  Open: the turnable preview and plan canvases, saved settings in localStorage, per-piece bed option, and a few JS test
  assertions (union overlap checks, 12×12 size-limit case).
- **ModelCraft Shapes shelf recipes (FP14.modelcraft.22, 0.14.0 / MW.445).** `cc_m3d::shapeshelf` ports lane 1 of
  `shapes-shelf.js`: 42 recipes in the basic/flat/building groups (extrude/revolve/frame/stepped forms with arcs and
  rounded rectangles), each with its sizes, limits and defaults; `clamp_sizes`, `make_shape`, `solid_check` (opposite
  shared edges, outward volume, finite corners, no collapsed faces); the JS lane-1 test ported in
  `m3d/tests/shapeshelf.rs`. `cc_m3d::shapesplace` is in (FP14.modelcraft.23: shape_mesh, place_matrix, icon_faces, typed_sizes, lane-2 test).
  `cc_m3d::shapesextra` is in (FP14.modelcraft.24: LETTERS/LETTER_SIZES, STARTERS start_parts/start_solid, hull2, My shapes
  load/keep/rename/delete with clean names, clip checks, 1.5 MB cap and 60 kept; lane-3 test). FP14.modelcraft.44 adds the Shapes shelf panel in `mcshapes.rs` (`model.edit=shapes`, shapes-pick, shapes-cancel,
  shapes-insert): groups and search, the recipe list, the sizes of the chosen recipe (typed lengths/ratios/counts),
  Insert at the view middle via `make_shape`/`place_matrix` with a group definition in one undo step. FP14.modelcraft.45 adds the Shapes tool in `cc_m3d_tools` (click on the ground or a face, standing along the face
  normal, snapping, overlay marker/tip, the chosen recipe and sizes from the panel, one undo step and selection; palette
  and toolbar entry, `sh.*` catalog strings, click test). FP14.modelcraft.46 adds letters (A-Z, 0-9 with height/depth sizes) and the five starter models to the shelf panel;
  Insert places a letter solid through text3d.text_def or a starter as a group of its mesh parts. FP14.modelcraft.47 adds tool placement of letters (text3d.text_def, bbox centred on the click) and starters (a group of
  their parts) through Tools::shapes_kind/shapes_letter/shapes_start fed by the panel; the tool test covers box,
  nameTag and letter A. FP14.modelcraft.49 adds the icon pictures: each recipe and starter tile draws its icon_faces in a 52 px clickable box with the
  selected border, and the letters are larger buttons. FP14.modelcraft.50 adds My shapes in the shelf panel with a session store (SessionMine: the shapesextra My shapes
  model): Keep selection copies the selected placements (copy_clip) under a name, the My shapes tab lists them, Insert
  pastes the clip at the view middle with its box centred (paste_clip) in one undo step, delete removes one. FP14.modelcraft.51 adds rename (`shapes-mine-rename`, the name field with the ✎ button) and tool placement of kept shapes
  (Tools::shapes_mine/set_shapes_mine; the Shapes tool pastes the clip at the click with its box centred, one undo step,
  sh.placed; tool test covers box/starter/letter/kept shape). FP14.modelcraft.58 adds drag from the Shapes shelf for recipe and starter tiles (drag starts, tool state set, switch to the Shapes tool, drop in the view runs the Shapes tool at the drop point, then the previous tool returns). FP14.modelcraft.59 adds drag for letters (letter tiles) and kept shapes (⠿ handle) through the same drag/drop path. My shapes are kept in `modelcraft.extras` (FP14.modelcraft.57).
- **ModelCraft set face angle (FP14.modelcraft.19, 0.14.0 / MW.505).** `cc_m3d::faceangle` ports `face-angle.js`:
  `parseAngle` (degrees, rise:run, percent, signed change), `angleFromLevel`, `hingeOffer`, `faceAnglePlan` /
  `setFaceAngle` (turned plane meets each corner's neighbor planes, coplanar-merge refusal, flat/curved/hinge checks,
  vanish/inside-out/edge-lost/self/solid-crossing checks, no change on refusal) with the JS `face-angle-test.mjs`
  ported in `m3d/tests/faceangle.rs` (house and box known answers, refusals). The `FaceAngleTool` is in (FP14.modelcraft.20: pick face/hinge, pointer turn preview, typed values via the new
  ToolImpl::raw_value hook before the length parser, one undo step, refusal messages, palette row, tool test). FP14.modelcraft.21 adds the Set face angle (and Freehand) toolbar entries in the Modify group.
- **ModelCraft cut list (FP14.modelcraft.17, 0.14.0).** `cc_m3d::cutlist` ports `cut-list.js` and `lumber-sizes.js`:
  the 17 named softwood sizes and tolerance, `read_parts` (own-axis boxes with scale, folders, Look inside levels,
  hidden placements/tags, flat/empty/loose counts, material by painted area, 100,000-part cut), `group_parts`,
  `cut_report` (boards/sheets, nominal vs measured board feet, stock sticks first-fit and over-length, sheet buying by
  area with too-big count, waste, prices, per-material totals), `cut_csv` (BOM/CRLF/formula quoting/tab) and the text
  helpers; `test-variables`-style port in `m3d/tests/cutlist.rs` from `cut-list-test.mjs`. The Cut list panel is in (FP14.modelcraft.18: `mccutlist.rs`, `model.edit=cut-list`/cutl-* actions, scope,
  settings form, tables/notes, row click selects parts, Copy TSV, Save CSV, Place in model as 3D text, module test). Open:
  settings are kept for the session only (the JS stores them under the model file's `addons.cutlist`).
- **ModelCraft convex hull (FP14.modelcraft.3, 0.13/0.14.0).** `cc_m3d::hull` ports `convex-hull.js` (`hullTris`, `boxTris`,
  welding, tetrahedron start, horizon repair, coplanar normal merge and fan, `MAX_POINTS = 400000`, stats and the
  `empty|point|line|flat|too-many|degenerate` refusals; test ported from `convex-hull.mjs`). Landed also in FP14.modelcraft.8: `cc_m3d::wrap` (`collect_points`, `placement_tris`, `place_wrapped`) and the
  `mcwrap.rs` dialog (`model.edit=wrap`, `wrap-apply:{shape,margin,keep}`, `wrap-cancel`) with preview line; the result
  is always a face group (the kernel has no mesh object; the JS mesh fallback above 100,000 triangles / 20,000 faces is
  refused). Open: the Wrap toolbar/menu row and the JS mesh fallback.
- **ModelCraft freehand fitting (FP14.modelcraft.4, 0.14.0).** `cc_m3d::freehand` ports `freehand.js` (`fitStroke`,
  `smoothingTol`, `planeBasis`, `fitCircle`, `curvePolyline`, `strokeError`, `interiorPoint`, `cleanSettings`; test
  ported from `test-modelcraft-freehand.mjs`). Landed also in FP14.modelcraft.11: `FreehandTool` in `cc_m3d_tools` (press/drag stroke fitted and placed, line/circle/closed or open curve, closed face selected, JS messages; palette row). The options panel (Smoothing / Pull up after drawing / Snap editing `Tools::freehand`) and the Pull up hand-off to
  Push/Pull are in (FP14.modelcraft.14; test draws a closed stroke with Pull up and checks Push/Pull is busy). Open: the
  options are not persisted to settings/localStorage yet.
- **ModelCraft Weld edges / Explode curve (FP14.modelcraft.5, 0.14.0).** `cc_m3d::weld` ports `soften-weld.js`'s
  `weldEdges` and `explodeCurves` (touching whole curves, end-to-end chains and rings, branch points left alone,
  already/single counts, curve ids from the definition counter, spline pruning; tests from `soften-weld.mjs`). Open:
  `softenTargets` / `softenPrep` / `softenPlan` / `shadowDefs` / `writeSoften` (the Soften edges panel) and their
  commands.
- **ModelCraft help and catalogs (FP14.modelcraft.2, 0.14.0).** `studio/ui-egui/help/modelcraft/` has ModelCraft
  0.14.0's 110 English help topics (61 new, 49 brought to the 0.14.0 text; `help_files.rs` compiled in), and
  `assets/lang/modelcraft/{en,es-MX}.json` carry the keys 0.14.0 adds over 0.5 (en 8,843 keys, es-MX 7,679) with 0.5
  values kept and `bc.*` / `mrep.*` Spanish authored here. Open: translated help (the JS repo's language subfolders
  were not in this checkout; the port's help is English only, as at 0.5).
### BimCraft (forward-port-bimcraft-0.14.md)

The app's own 0.12.1/0.14.0 forward-port is a separate plan: [forward-port-bimcraft-0.14.md](forward-port-bimcraft-0.14.md).
Landed engine slices, each with ported/Node-oracle tests in `cc-bim`: **B1 shared units** (`unit_table`, `unit_prefs`;
69-row table, convert/parse/format, preferences), **B2 number by rule** (`number_rules`; pattern pieces, ordering,
planning, keepExisting/sameForLike/taken, cleanRule(s), nearestRooms, gridLabel) with 77 `nr.*` keys en + es-MX,
**B3 snap core + undo reporter** (`snap_core`, `undo_report`; kinds/ranks, effective(app, studio), parseAngle,
store helpers, probe/run protocol) with 77 `snap.*` keys en + es-MX, **B4 Studio Live pure helpers**
(`live_shared`; presence/follow/class-room pure helpers, view bodies, boxes, envelopes) with 53 `live.*` keys en +
es-MX, **B5** English help topics (`number-by-rule`, `snapping`, `units-on-import`, `curtains-and-blinds`,
`daylight-factor`, `heating-and-cooling-loads`) registered in the help table, and **B6 curtains and blinds** (`curtains`; document cleaning, choices, rod groups, curtain/blind figures,
rows) with 62 `cur.*` keys and the `curtains-and-blinds` help topic, and **B7 snap feature points** (`snap_feats`;
column/opening/beam/floor/line/arc points with straight and curved wall geometry), and **B8 daylight factor core**
(`daylight`; exact section sky angle, mean reflectance, average DF, bands, window facing) with 91 `day.*` keys and
the `daylight-factor` help topic, and **B9 daylight sky and VSC** (`daylight_sky`; sky profiles, VSC, sky fraction,
obstruction angle, clear-sky model, BRE table, IRC), and **B10 energy loads/envelope** (`energy`; `kindOf`, `facingOf`,
`uFromR`, `degreeDaysCsv`, `loads`, `envelopeRows`/`envelopeTotals`) with 94 `energy.*` keys and the
`heating-and-cooling-loads` help topic, **B11 full catalog overlay** (all 16,170 missing 0.14.0 keys in
`assets/lang/bimcraft/{en,es-MX}.json`), **B12 all 231 English help topics** registered in the help table, and **B13
MEP pipe specifications** (`pipe_specs`; spec cleaning, JSON/CSV, registry, 13 starter specs) and **B14 MEP duct
sizing** (`mep_sizing`; Colebrook friction, equivalents, equal-friction section sizing and losses) and **B15 MEP
fixtures/inline/network/carriers** (`mep_fixtures`, `mep_inline`, `mep_network`, `mep_carrier`; fixture table, inline
component lengths, network graph/tree/loads/path, conduit/tray fill, cable routing/schedule and CSV parsing) and
**B16 MEP spools** (`mep_spools`; part spans, spool planning/cuts/breaks, spool ids, duct cut list) and **B17 solar
sun/PV strings** (`sun`, `pv_sun`, `pv_string`; NOAA sun position, irradiance day, POA, string window/design) and
**B18 development appraisal** (`appraisal`; figures, sums, areas, rates CSV, report rows/CSV) and **B19 structure ASCE
7** (`frame_asce7`; ELF seismic loads/storey forces, floor cases, drift check, LRFD/ASD combinations) and **B20 wiring
helpers** (`display_units`, `number_rules_model`, `curtains_model`; display formatting/localizing, mark plans, saved
rules JSON, curtains pset text) and **B21 electrical wire** (`elec_wire`; resistance, current, drop/chain, sizes,
ampacity table, pickSize), **B22 MEP flow** (`mep_flow`; water/duct hydraulic network analysis) and **B23 climate/electrical loads** (`climate`,
`elec_loads`; scenario parsing/future flood, room load allocation by circuit), **B24 carbon factors** (`carbon_factors`;
starter factors, row cleaning/merge, JSON/CSV tables, keyword matching) and **B25 carbon engine** (`carbon`;
calcCarbon aggregates, problems, CSV), **B26 carbon model core/daylight** (`carbon_model`; mesh/records/settings/
floor-area/carbon model; `daylight_bim`; ADF results and CSV) and **B27 MEP port connections** (`mep_connections`; size
mismatch, port systems, connected pairs), **B28 carbon IFC reader/writer** (`carbon_ifc`; readElements traversal, material
layer shares, settings/floor-area reads, Carbon settings/element factor pset writes, calcCarbonModel/carbonTotal
wrappers); **B30 energy U-values** (`energy_bim`; lambda table, U-values model read, uOp pset write/remove) and **B31 electrical devices** (`res_elec`;
device table, Electrical pset read, readDevices, DeviceIn conversion); **B32 daylight geometry** (`daylight_bim`;
bbox/area/closest/nearest/facing helpers for gatherRooms); **B33 daylight gatherRooms** (`daylight_ifc`; product triangles,
room/window assignment, sky angle); daylight_ifc. Open: daylight setup panels/commands; **B34 energy gatherEnergy** (`energy_gather`; ray walk, part exposures,
window/door sizing, room area/volume) and **B35 energy setup/command** (`energy_setup`; saved inputs/limits/lambdas,
setEnergyInputs, R display, gatherEnergy→uValues→loads command); **B36 daylight/carbon panels** (`daylight_setup`,
`carbon_panel`; daylight inputs/CSV/sky profiles, carbon state/check/import/export commands); **B37 MEP equipment** (`mep_equipment`; 15-kind catalog, typed values,
build outlines/ports, portsAt) and **B38 OEM families** (`mep_oem`; family cleaning/registry, mesh box/hull, inline frame,
size fits, family library item); **B39 OEM model read/write** (`mep_oem`; family index/F_ psets, revision, remove); **B40 equipmentItem** (`mep_equipment`; solids/mesh/plan/LibraryCraft JSON); **B41 equipment read/schedule** (`mep_equipment`; pset read, schedule rows); **B42 equipment ports** (`mep_equipment`; writePorts/portsOfElement, port psets/relations); **B43 equipment types/sets/remove** (`mep_equipment`; type sharing,
drop-unused, pset write, removeEquipment); **B44 equipment placement** (`draw::place::Placer::place_equipment_item`); **B45 equipment change**; **B46 MEP systems** (`mep_systems`; systemFor/assignSystems); **B47 kind replacement**; **B48 wind/seismic values** (`wind_seismic_asce7`); **B49 steel stair generator** (`steel_stair`; rules/defaults/clean/solve, build parts/welds/rails/steps, end cuts and post base plates, cut list/CSV, tread detail, BIM element); **B50 pipe/tube tables** (`pipe_tables`); **B51 BR/ACR tables and pipes wrapper** (`mep_pipes`); **B52 ports/pairs/port checks** (`mep_ports`; readPorts, connectedPairs, checkConnections port half); **B53 run following** (`mep_follow`); **B54 orthogonal router** (`mep_route`); **B55 network router** (`mep_route_network`; routeNetwork, tees, main pieces, branches); **B56 MEP reroute** (`mep_reroute`; networkOf/openEnds, planReroute with variants, kept sizes and old-run assignment, layout callback); **B57 MEP run model read/write** (`mep_model`; readRuns/writeDef/instText/relabel/setRunIn, sectionOf, carrierOf/ductTypeOf/inlineFits, okEnds/okInstruments/okPoints, runDefaults/drainMinimum, syncMepData); **B58 MEP run layout** (`mep_layout`; mepLayout segments/elbows/tees/wyes/reducers/valves with ports, runVertices, legWds, bendR, refusals with detail); **B59 pipe-spec/family use and save** (`pipe_specs_model`; specUse/familyUse, saveSpecs/saveFamily/removeFamily with in-use refusals, project psets and storeys to remake); **B60 MEP against the structure** (`mep_structure`; clash sets, soft clearances, openings, openingsCsv, openingTopics); **B61 run part geometry and types** (`mep_write`; profileFor, outlinePts, bodyOf, inlineBody, loft, typeOf, specSegmentType, inlineDef, portsOfParts); **B62 run part writer** (`mep_write::write_part`; element lines, placement, Body/Axis reps, styles, types, materials, psets, QTO, ports/nests); **B63 port plumbing** (`mep_write`; connectedPorts/portAt/portOwner/placeIn/readFixturePorts/linkTouching/joinPorts/connectPorts, along/runLength); **B64 planning, fingerprint and writeChanged** (`mep_write`; planLayout, refuseLayout with short-leg fills, fingerprint, writeChanged with spool psets and systems). **B65 regen** (`mep_write::regen_mep`, `make_run_element`, `take_mep_notes`; equipment-fixed ends, follow/reroute, open-end notes/OpenWhy, writeChanged+connectPorts+dropEmptySystems). **B66 run operations** (`mep_write`; placeRunIn, changeRun, removeRuns, addValve, setRegulatorKpa, removeValve, replaceValve, run_from_json/apply_run_json). **B67 run schedules** (`mep_write::run_schedules`); **B68 drainage and slope modules** (`mep_drainage`; `mep_slope`). **B69 drain plan/size/reslope wrappers** (`mep_write`; drain_plan, size_drains, plan_reslope, reslope_drains). Open: **B70 Connections check** (`mep_check::check_connections`; open ports/ends, kind/system/size, fixed-gone, spec-fitting, family-gone/family-size, no-source, errors-first sort); **B71 fuel-gas sizing** (`mep_gas`; equations, presets, sizeGas zones/proposals); **B72 flex limit, plumbing standard and loose fittings** (`mep_flex`, `mep_standard`, `mep_loose`; `flex-long`/`loose` in `mep_check`); **B73 spool sheets PDF/CSV** (`mep_spool_sheet`); **B74 spool sheets of the model** (`mep_spools::spool_sheet`, `sheets_for`); **B75 photometry** (`mep_photometry`) and `mep_spools::duct_cut_list_of`; **B76 shared PCF interop** (new `lib/interop` crate `cc-interop`; read_pcf/write_pcf/connect/length_of/fmt); **B77 PCF in and out of the pipe runs** (`mep_pcf`: export_pcf, import_pcf, dn_of_nps, nps_of_dn); **B78 calc units and MEP problems** (`mep_calc_units`, `mep_problems`); **B79 cable fills by run and carrier problems** (`mep_carrier::fill_by_run`, `mep_problems::carrier_problems`); **B80 HVAC line sets, capacities and routing** (`mep_hvac`; the ACR table was already in `mep_pipes`); **B81 HVAC equipment pack** (seven kinds in `mep_equipment`); **B82 plant pack** (`mep_plant`: flows, pipe_for, water_size, clearances_of, plant_info, plant_sets; chiller-air/chiller-water/heatpump-aw in `mep_equipment` with their psets, and the VRF unit's `CadCraft_HvacPlant`); **B83 line-set plan** (`mep_hvac::plan_line_set`; `chainOps` waits on the undo journal layer); **B84 UFH read half** (`mep_ufh_model` readLoops/sizes; `ufh-loose` in `mep_check`; the placing half waits on the model-slabs/rooms/walls helpers); **B85 UFH geometry core** (`mep_ufh_geom`: plane, bends/fillet, clash); **B86 UFH planner** (`mep_ufh_geom::plan_ufh`: grid, flood, planar order, heap route, leads, coils, join, retries; the JS `Date.now()` budget is modelled as a deterministic unit budget — one unit per attempt and per extra-loop search, `budget / 5` units to begin with, documented in `Budget` — since the engine has no clock; on wasm no clock exists either, so this is the same everywhere); **B87 Gravity drainage** (`mep_route_gravity`: `plan_drainage`/`gravity_tree`; routes on the existing `mep_route_network`, compared with the Node oracle of `gravity.js`); **B88 Water supply** (`mep_route_water`: `plan_water`, `boxes_of_runs`, `hot_from`, Node-oracle compared); **B89 Refrigerant lines** (`mep_route_refrigerant`: `plan_refrigerant` with kits, lengths and checks, Node-oracle compared); **B90 Route systems** (`mep_route_systems`: `plan_drain`, `plan_water_systems`, `plan_refrigerant` adapters over the three engines; the JS `projectStandard()` module state is passed as `o.std` here since the Rust engine keeps no module globals); **B91 Fee against time** (`fee_time`: record, Clock, totals, byDay, addEdit, CSV, merge; `cc-clock` for the local day); **B92 Heating manifold zone** (`mep_manifold`: `plan_manifold`, `radiators_for`, `generators_for`; `connectManifold` waits on the model-ops/journal layer); **B93 Router adapter** (`mep_autoroute`: `plan_ducts`, `obstacles_from`, `to_plan_of`, `loads_of`; `place_network` waits on the model-ops/journal layer); **B94 From 2D drawing** (`mep_from2d`: `plan_from2d`, `record_of`, `entities_from_json`, the MAP_EQ/SYM_VALVE/SERVICE_SYSTEM tables, Node-oracle compared; `build_from2d` waits on the model-ops/journal layer and `entities_from_model` on a DXF model reader); **B95 PV yearly yield** (`pv_yield`: `yield_of`, `cell_temperature`, `module_dc`, `sky_year`, Node-oracle compared); **B96 PV shading** (`pv_shade`: `shade_grid`, `blocked`, `sample_points`, `beam_loss`, `obstructions`, Node-oracle compared); **B97 Fire weather index** (`climate_fwi`: `fwi_day`, `fwi_series`, Node-oracle compared); **B98 EPW morphing** (`climate_morph`: `morph_epw`, `epw_columns`, `monthly_stats`, `dew_point`, Node-oracle compared); **B99 Climate futures pack** (`climate_pack`: `read_pack_json`, `read_pack_str`, `future_at`, `nearest`, `distance_km`, Node-oracle compared).; ; **B102 design response spectrum** (`frame_spectrum`: `design_spectrum`, `spectrum_points`, two-period and multi-period forms); ; **B103 beams cut back at columns** (`beam_cuts`: `column_span`, `beam_pieces`, `near_miss`); ; **B104 frame analysis charts** (`frame_chart`: `nice`, `line_chart`, `bar_chart`, `thin`, exact SVG text) **PATH B (architecture/documentation/context)**: **B201 guide lines** (`arch_guides`; cleanGuides, through/parallel/clip/snap, view/plane guides, style, grips); **B202 room acoustics** (`ctx_acoustics`; air absorption, materials/furnishings, reverb, rtProblems); **B203 planting placement** (`arch_planting`; mulberry32, plantArea/plantLine, countBy); **B204 rooms geometry** (`arch_rooms`; planLoops rooms/holes/outlines, separators, loopAt, ceilingLoop); **B205 floor by outline** (`arch_floor_outline`; resolveFace/wallEdge/joinEdges/outlineOf/checkOutline); **B207 trim profiles** (`arch_profiles`; flatten/validate/clean profiles, starting profiles, bounds/area, triangulate, profile text); **B208 floor falls** (`arch_floor_falls`; cleanFalls/onFloor/drainOnFloor/nearest/heightAt, plan mesh/fallsMesh with ridges/arrows/stats, parseFall/ratioText/percentText); **B209 sweeps along paths** (`arch_sweeps`; wallFace/chainSegments/loopRun/gapsFor/cutRun, sweepMesh solids, planOutlines); **B210 room impulse response** (`ctx_acoustics_ir`; fft/bandFilter/synthIR/measureRT, drySample, convolve/listen, wavBytes); **B211 markdown blocks and DOCX** (`doc_docx`; inline/parseMarkdown, docDocx parts and zip); **B212 document templates and fields registry** (`doc_templates`; template tags, seven trade templates verbatim, missingTags, DocFields registry/figures, mdEscape/mdTable); **B213 guides model** (`guides_model`; CadCraft_Guides pset read/save/refusals); **B214 furnishing** (`ctx_furnish`; pieces/presets, planFurnish, furnishProblems, footprint/overlap/edge/zone helpers); **B215 furniture fit check** (`ctx_fit_check`; checkFit rows, way grid/flood/bisection, passesDoor, willItFit search, fitProblems); **B216 point-cloud crop** (`ctx_cloud_crop`; normalizeCrop/keeps/matrices/fitBounds/moveFace/encode/decode); **B217 point-cloud slice** (`ctx_cloud_slice`; planMatrix, slicePoints, SliceGrid, squareAngle, floorZ, rotZ/moveZ/planAdjust); **B218 curtain roof cut** (`arch_curtain_roof_cut`; topLine, cutCurtain panes/uprights/horizontals/heads/sliver join); **B219 sheet marks** (`doc_sheet_marks`; revision clouds/arcs/items, revision rows/table, scaleBar, northItems, hull, keyPlan); **B221 sheet keynotes, notes and positions** (`doc_keynotes`; keynote parse, legend build, text, wrap/layout/items; `doc_sheet_notes`; clean/pick/height/items; `doc_sheet_positions`; clean, make, apply); **B222 plan symbol sets** (`arch_symbol_sets`; readSet/registry/search, set/placed/lost-wall problems, bounds/plan/svg, favourites); **B223 Collada 1.4.1 writer** (`export_collada`; escaping/numbers/names, geometry/node/effects/materials, geo extra, document parts/text, KML); **B224 sheet sets and receipts** (`doc_sheet_sets`; clean/add/rename/duplicate/order/tick sets, file names, unique names, bytePrint, receipts/issue, advice, project pset read/save); **B225 issue fields, views and made issues** (`doc_issue_fields`; closed/late, people/labels/statuses, filterSort, editTopic, view add/remove/move, idsItems/clashItems, mergeMade); **B226 view folders model** (`doc_view_folders`; cleanFolders, folderTree, add/rename/delete/moveView/moveFolder, dropViewsIn/placeBesideIn, CadCraft_ViewFolders psets); **B227 view browser schemes** (`doc_view_schemes`; cleanScheme/cleanProps, ready-made, save/delete/setViewProps, passes/groupViews natural grouping); **B228 shared issue history** (`doc_issue_history`; nextRev/prints/cleaning, packPrints/compare, planIssue/add/remove, changesSince, records, changelog table/CSV/Markdown, historyJson/merge/fromSheetIssues); **B229 ready looks and view looks** (`doc_view_looks`; kindOf/lookBy, schemes read/apply, fill, faces far-to-near, resolver, view keys/cleanSpec and `CadCraft_ViewLooks` psets); **B230 linked models and link looks** (`model_links`; link-look clean/lookFor/pens/kindOfClass/paleMix, `CadCraft_LinkLooks` per-view looks, `readLinks`/`addLink`/`changeLink`/`removeLink` with `CadCraft_Links`, map/pairs/scene matrices); **B231 pin core and drawn floors read** (`pin_core`; pinKindOf/isPinned/pinGuard; `model_floors`; polyProblem/inside/readDrawnFloors with openings and area); **B232 floor finish with falls model** (`floor_falls_model`; readFalls, fallsOf, setFalls with refusals, rigidMap, syncFloorFalls over `CadCraft_FloorFalls` coverings); **B233 people rooms and furnishing rooms** (`people_model`; UNOCCUPIED, namedRooms, roomCounts; `furnish_model`; guessKind, levelRooms); **B234 acoustics rooms** (`acoustics_model`; furnishings, acousticsRooms with model finishes/openings/people/furniture and reverb results); **B220 query language** (`doc_query`; kinds/parser/describe, resolver/joins/conditions/aggregates, run, CSV, completions, reports); **B206 permit package** (`doc_permit_package`; review/problem comments, markdown cover, CSV, packageEntries/Files). Open:  the UI dialogs/panels and storage/event wiring for these engines,
`curtains-model.js` (IFC pset), `snapPoint`/`model-tools.js` integration, writing number-rule marks into the model,
`gatherRooms`/`daylightCsv`/solar-day/grid and `gatherEnergy`/`uValues` model walks, class-room crypto/ClassStore, and
every remaining measured feature of BimCraft's 0.12.1/0.14.0 releases listed in the plan (MEP, electrical, solar PV,
energy/climate, structure, architecture, documentation, scans, links, georeferencing, USD/Collada/FBX,
people/acoustics/furniture/planting, the 0.14 additions, shared `my-objects`/`split-view`/`shell-mount`/`workspace`/
`viewports`/`usd`). The English help and language catalogs are in; the remaining engines/UI are not.
## CivilCraft against 0.12.1 and 0.14.0

The plan is [forward-port-civilcraft-0.14.md](forward-port-civilcraft-0.14.md). CivilCraft's catch-up from its 0.5
baseline is listed here.

- **Building masses and zoning limits (FP14.civilcraft.1).** `cc_civil::massing` (massing.js function for function:
  cleanMass, massArea/Gfa/Height, centroid, groundUnder with the grid samples and cell area, baseLevel/baseVolumes,
  levels, setHeight, ear-clipping triangulate, massMesh, planItems) and `cc_civil::zoning` (zoning.js: cleanZone,
  lotRing with arcs as chords, courseSetbacks with the opposite-rear rule, envelope through offsetFeature or the
  per-edge `mitreInset` of `sitelines/sitelines.js`, allowedHeight with the sky plane and cap, insideArea by
  Sutherland–Hodgman, checkMasses), with the 0.14.0 catalog `assets/lang/civilcraft/0.14.0/{en,es-MX}.json` laid over
  the frozen 0.5 catalog in `cc_civil::i18n`. Masses and zoning travel in `civilcraft.json` (`masses`, `zoning`,
  written only when non-empty; ids from seq). Commands `civil.mass` / `civil.zone` (JSON params: add / remove / set,
  set / remove / check), script ops `mass.*` / `zone.*` for the parity harness, and a Building masses / Zoning block in
  the left panel. Ported tests: `apps/civilcraft/civil/tests/massing.rs`, 6 tests from the JS test's massing and
  zoning sections (ground on a plane, the three bases, mesh areas, project file, envelopes, concave L, round lot,
  sky plane, FAR / coverage, untrusted input). Open: the massing and zoning dialogs, drawing masses / envelopes on
  the plan, selecting a mass on the plan, the 3D scene panels (`site3d` masses mesh, roof, floor lines and picking),
  push/pull by grip, shaped faces, IFC out and the massing-options editor.

- **Survey check and levels (FP14.civilcraft.2).** `cc_civil::survey` (survey.js, CivilCraft's copy of `lib/survey`:
  plainText, levelFromText, surveyLevels over the drawing model's TEXT/MTEXT and block attributes with the layer/tag
  rules, checkSurvey with its units / CRS / far-origin / flat-contour / level-outlier / duplicate issues and stats,
  toProblems rows with the English source texts, fileKey and the remembered tag over a plain map) with tests from node
  runs of the 0.14.0 module (`apps/civilcraft/civil/tests/survey.rs`). Script ops `survey.*`, command `civil.survey`
  (level, text, levels, check), tested through the command. Open: the survey check is not yet run automatically when
  a DWG/DXF is read in the window (`civil.cad`): the levels a drawing carries are not added to the project there, the
  remembered attribute tag is not stored in the UI's prefs, and the text-input part of `textin.js` (4 MB parts read as
  chunks, `decodePartsAsync`, `linesOf`, `readJsonFile`) is not ported (the Rust readers already stream bytes).

- **Units: the shared table and preferences (FP14.civilcraft.3).** `cc_civil::unit_table` is CivilCraft 0.14.0's copy of
  `lib/units/unit-table.js` (its 69 rows of kinds, exact fractions, marks, $INSUNITS codes, sources; convert, toBase /
  fromBase, unitOfMark, readNumber, parse / parseTo with feet-inches, degrees-minutes-seconds and slope forms, format
  with ft-in / dms / H:V / rise:run, byInsunits / insunitsOf, unitName through the catalog or the mark) and
  `cc_civil::unit_prefs` is `unit-prefs.js`'s pure model over the host's prefs JSON (cleanPrefs, unitsOn, isOn, starOf,
  setOn, setStar, resetUnits, choices, defaultUnit, optionText). `civil.units` answers conversions, parsing, formatting
  and facts from the command line; `unit.*` script ops cover both modules; 3 tests use node runs of the 0.14.0 modules
  (`apps/civilcraft/civil/tests/units.rs`). Open: Settings › General › Units (`unit-settings.js` and the `<select>`
  helpers `fillSelect` / `limitSelect`, the `cc-units` storage and `cc-units-change` event) is not built, no unit
  dropdown in CivilCraft reads the preferences yet, and `formatted as a display unit` (`display-units.js`) is not ported.

- **Terrain from contours (FP14.civilcraft.7).** `cc_civil::ground_surface` is `ground-surface.js` (0.8 SU.911): levels of
  contour lines (`levelOf`, `assignPick`, `assignTyped`), the contour checks with the exact crossing, duplicate,
  off-grid and same-level rules (`checkContours`), Douglas–Peucker simplification (`simplifyLine`), two-point placement
  (`placeByTwoPoints`), flat-triangle fixing with the neighbour slope (`fixFlatTriangles`), the builder with thinning and
  the flat fix (`buildGround`, a minimal `Thinner` with its three modes — the io-civil `thin.rs` Thinner is not reachable
  from L2) and `groundFromContours` with drop-crossing. `surface.flatFix` is read from the project file and `eg()` builds
  the ground through `buildGround` when it is set; `ground.*` script ops and `civil.ground` (level, check, contours and
  build as the project's TIN, simplify, place) with 3 tests from the JS test's levels / checks / simplify / placement /
  contours→surface / ridge-hill flat-fix sections (`apps/civilcraft/civil/tests/ground.rs`). Open: the ground dialog
  (`ground-ui.js`: picking levels interactively, the two-point placement UI), `ground-classify.js` (ground from a point
  cloud) and `thin.js`'s class/region coverage and grid-step helpers, the drone-cloud LAS test section, and the
  contour smoothing (`contour-smooth.js`) / `contoursFromObjects` additions.

- **Terrain filters and template regions (FP14.civilcraft.8).** `cc_civil::terrain_filters` is `terrain-filters.js` (0.12
  CV.6, 0.13 FX.778): cleaned match / filter records, tag and name contains / exact, elevation bounds, box and closed-line
  areas, design-object selection by kind / name / id / ticked ids, `matchLine` (construction lines excluded),
  `matchingIds`, `matchingObjects`, `newMembers`, `describeMatch`, `addByFilters` / `updateTerrain` over the state JSON
  (held boundary and holes, `use: 'eg'` lines turned `'off'`, remembered filters, per-filter counts), `exportFilters` /
  `importFilters` (name dedupe, dropped line areas, 200 cap). `cc_civil::terrain_regions` is `terrain-regions.js` (0.13
  FX.779): `ttShapes`, `cleanShapes`, `makeRegion`, `regionHas`, `regionBounds`, `regionOutlines`, `regionSpans` with
  span merge / minus. Feature lines now carry `tag` and `construction` (`featureline.rs`, cleaned and saved), the project
  file holds and reads `terrainFilters` (ids `tf<n>`, duplicates and missing ids made new), `tf.*` / `treg.*` script ops,
  `civil.terrainfilter` (set, remove, match against the project's feature lines, list) and 3 tests from the JS test's
  CV.6 section plus hand-worked region cases (`apps/civilcraft/civil/tests/terrain_filters.rs`). Open: the terrain itself
  (`terrains.js`, `cleanTerrain` / `p.terrainBuilt`, state `terrains` in a file), the filters' UI list and editor, the
  design-object list (`designObjects`, terrain-objects.js) and `terrain-regions`' use by templates and sections.

- **Editing the existing ground (FP14.civilcraft.9).** `cc_civil::surface_edit` is `surface-edit.js` (0.13.1 s-2582):
  the boundary (`isSimple`, `nearestSide`, `insertVertex`, `moveVertex`, `removeVertex`), the edit records of a TIN
  (`cleanEdits`: added / removed point, deleted triangle by its corners, deleted triangles by a line, flipped edge),
  `triangleAt`, `nearestVertex`, `flipAt` (border / fixed / concave refusals), `crossedBy`, `buildEdited` (removed and
  added points, triangulated, flips in order, deletions last, dormant edits reported) and `editTin`. The report carries
  `edits: [{ state, n }]`, `surface.edits` is read from and saved in the project file, `eg()` applies the edits to a
  point-built ground and to a TIN read from a file. `se.*` script ops, `civil.surfaceedit` (boundary insert / move /
  remove, append one edit, clear, facts) and 3 tests from the JS test's boundary, edits, TIN and untrusted sections
  (`apps/civilcraft/civil/tests/surface_edit.rs`). Open: the Edit surface tools in the window (the pick / drag UI and
  `surface-edit-ui`), the station-offset input of the same JS test (`station-offset.js`, C9), and
  `se.note.dormant` / `se.note.none-left` words in the 0.14.0 catalog are already there.

- **Extra TIN surfaces (FP14.civilcraft.10).** `cc_civil::extra_surfaces` is `extra-surfaces.js` (civilcraft#6):
  `cleanTin`, `compactTin`, `cleanSurfaceRef`, `cleanExtraList` (24 surfaces / 5 M points each / 10 M in all, ids `sf<n>`,
  names cleaned, dropped count), the project API (`extraList`, `addExtraSurfaces` as ONE undo step, `removeExtraSurface`,
  `renameExtraSurface`, `showExtraSurface`, `useExtraAsGround` — the old ground kept as an extra, from a TIN or from
  survey points — `extraBuilt`, `extraViews3d`, `extraForExport`, `extraJSON`), `Project.xtins` kept out of the history like
  `surface.tin` and restored by the undo step, the file's `surfaces` array read (notes `xs.open.dropped`) and written only
  when there are some. `civil.extrasurface` (add / remove / rename / show / ground / list) and 3 tests from the JS test
  (project API and file, switching the ground, limits / untrusted files / cleaning). Open: the left-panel list and its
  buttons, the 3D scene's extra-surface contours and pick, and the LandXML / IFC import and export of extra surfaces (the
  formats are not ported at 0.14 yet).

- **House platforms and free sections (FP14.civilcraft.11).** `cc_civil::terrain_section` is `terrain-section.js` (0.8
  SU.957): lineLength, pointAt, locateOn (offset positive to the right), crossing, squareAcross, the exact `cutSection`
  along a polyline (triangle-edge crossings from the surface grid, line vertices and ends, runs split where the line
  leaves the surface, breaks), zAt, lowest and flatten. `cc_civil::platform` is `platform.js` (0.8 SU.914):
  depthMap (same grid cells as the grid method, region polygons and bounds, auto cell and maxCells), depthClasses
  (nice step, cut / level / fill classes and legend, classOf), spotLevels (extremes marked), planePad, rampPad,
  cleanSectionLines (untrusted), polylineSpans, freeSection with regions clipped by cut_fill, freeSectionCsv and
  freeSectionSvg (the 0.14.0 catalog words). `ts.*` / `plat.*` script ops, `civil.platform` (depth with classes, free
  section with CSV / SVG in the report, plane, ramp) and 4 tests from the JS tests' terrain-section / platform sections
  (`apps/civilcraft/civil/tests/platform.rs`). Open: the platform dialog and the pad's side walls (`sides.js`, 0.7.1 —
  the test's walled pad is reproduced as a flat pad TIN), the saved free-section lines in the project file and the
  platform panel, and the SVG's `also` / `extra` additions from `model-cut.js`.

- **Terrains built from feature lines (FP14.civilcraft.12).** `cc_civil::terrains` is `terrains.js` (0.12 SU.2115):
  `cleanTerrain` (untrusted: features, points, boundary, holes, filters, objects, use `design`/`existing`/`independent`,
  on, contours, view3d), `terrainData` (breaklines from stroked feature lines — construction lines left out, missing
  features and points noted, open lines named), `buildTerrain` (triangulation, exterior boundary, interior holes by
  triangle centroid, hull outline when no boundary, stats/counts/data), `clipRuns` (exact cuts at the rings with the
  `back` pull), `terrainDeps`, `terrainBuilt`, `terrainViews3d`. Feature lines gained `stroke` and the flatten / stroking
  helpers (`featureline::flatten_pts` / `stroked_pts` / `stroke_of`; arc bulges are still not on `Feature`). The project
  file reads and writes `terrains` (ids `tn<n>` from seq, duplicates/missing made new) and `proposedFrom`; `terrain_objects`
  has `cleanObjects` and `joinParts`. `tn.*` script ops and `civil.terrains` (set / remove / build / list) with 3 tests
  from test-civilcraft-terrains.mjs. Open: `terrain-objects.js`'s object parts (`objectPart`, `joinedBuild`, `designObjects` — pads / corridors /
  feature groups are not ported yet), the filters' Update for terrains, and the UI panel. **Updated by FP14.civilcraft.14:**
  a design terrain is now a grading item of kind `terrain` in the proposed surface (`terrain_patch` = `piecePatch`:
  outer region, clipped breaklines, points, hole insets `insetRing`), `terrainContours` / `terrainViews3d` (contours by
  the display interval) and `terrainTriangleItems` (C-TOPO-TINN plan edges) are in, `grade_deps` includes the terrain
  deps. **Updated by FP14.civilcraft.26:** feature groups — `cc_civil::feature_groups` is `feature-groups.js` (0.13 FX.777):
  `cleanGroup` (untrusted: line / point / template members, ids, boundary, name), `membersOf`, `groupAsTerrain`,
  `groupDeps`, `groupBuilt` (a group is a terrain made of its lines and points — `buildTerrain`), `groupOutline`; the
  project file reads and writes `featureGroups` (ids `fg<n>` from seq, a repeated id dropped, a missing one made new),
  `groupDeps` joins `grade_deps`, groups are grading items of kind `group` (one merge item each; `InfoOnly` with
  proposedFrom terrains), `designObjects` lists groups and `objectPart("group", id)` returns the group's own build, so a
  terrain can hold a group and the joined/multi-piece grading lays it in; `civil.featuregroup` (`set` / `remove` /
  `build` / `list`) with a UI command test. Tests from test-civilcraft-groups-1203.mjs: one closed-line group (area 1,600,
  16 edge points, 14 triangles, flat 102, grading item kind group, fill 3,200 within 25, outline 4 corners, off/undo),
  a group with a survey point (17 points, 16 triangles, 100 at the middle / 105 half way / 110 on the edge), cleanGroup
  untrusted rules, no `featureGroups` key when empty, save/reopen, duplicate/missing ids. Open: group merge order / clip
  (merge modules not ported), feature-template members (`featureTemplates` / `featureTemplateLines` not ported), and
  merging/clip shapes. **Updated by FP14.civilcraft.25:** corridor alignments are terrain objects:
  `designObjects` lists corridor alignments (kind `corridor`, id = the alignment id, name = the alignment name) and
  `objectPart("corridor", id)` builds the alignment / design profile / assembly and calls `corridor_patch` on the
  existing ground, then builds the object's own surface from the patch (region, points, breaklines) — the same
  shape/counts/stats path as a pad; `joinedBuild` and the multi-piece terrain grading lay it in. Test from
  terrains-1203 (straight alignment at 103 with lane 3.5, shoulder 1, cut 2, fill 3, step 5): centreline 103 as the
  proposed surface, shoulder within 0.03, area in the road + side slopes, terrains-only proposed surface 103 with ground
  100 away, corridor item kept, terrain off returns the ground. Feature groups remain unported (no feature-groups
  module / state.featureGroups yet). **Updated by FP14.civilcraft.23:** grading
  `Patch` now carries `more` pieces and `graded_surface` lays each in (a terrain of two pads is one item with two pieces:
  the joined build's `parts` are kept on `TerrainBuild`, `terrain_patch` returns the first piece plus the rest in `more`).
  The terrain filters now work over design objects in the project command: `civil.terrainfilter` `match` reports feature
  lines and design objects (`matchingObjects`), `add` puts a filter's matches (feature lines and design objects, e.g.
  pads) into a terrain and remembers the filter, `update` picks up newly matching objects, all in one undo step; 1 test
  from terrains-1203 (two pads in one terrain: 110 and 108, two parts; terrains-only lays both in with ground between)
  and a UI command test. **Updated by FP14.civilcraft.24:** the extra pieces' regions are kept — grading `Graded.extra`
  holds `(item index, region)`, `GradedResult.extra_regions` carries them (JSON `extraRegions`), and `GradedResult::all_regions`
  returns the items' regions plus the extra pieces' for `volumes`, `sections`, `civil.platform`'s depth map, and the per-item
  volume now unions the item's own region with its extra regions. Test: the two-pad terrain has one extra region covering
  the second pad, two regions overall, and its volume item has fill. **Updated by FP14.civilcraft.22:** terrain objects — a terrain
  made of design objects now has object parts: `designObjects` (pads), `objectPart("pad", id)` (the pad's own `padPatch`
  surface, built with its boundary; counts/stats/data/object), `joinedBuild` (its own lines + each object as parts joined
  through `joinParts`), `terrainsOfObject`, `proposedFromTerrains`, `objectsOutsideTerrains`; `terrainBuilt` joins them; a
  terrain of objects only is not laid in twice in the design-objects mode; with `proposedFrom = 'terrains'` the design
  objects are grading items worked out but not laid in (`Item::InfoOnly`; `grade_deps` includes `proposedFrom`) and the
  terrains lay them in (test of `test-civilcraft-terrains-1203.mjs`: a pad 40 × 40 at 110, fill 3:1 → terrain 110 top /
  105 at (25, 60) / 100 at (10, 60), area 1,600 + 4,800 + corners; lift → 112; terrains-only mode; terrain off → ground;
  save/reopen; bad data cleaned). Corridors and feature groups as objects and `objectPart` for them are still open.
  **Updated by FP14.civilcraft.21:** grading `Patch` now carries `holes` and `base_gap`; a terrain
  patch passes its openings and the old ground's points inside them are kept, its lines are cut at the rings stopping
  the gap short of the edge (`clip_runs`), and the hole inset ring comes from the base surface. Test: a square terrain at
  105 with a 20 × 20 opening keeps the old ground 100 inside the opening and 105 around it. **Updated by FP14.civilcraft.19:** `existing`-use terrains are now
  laid into the existing ground — `existing_terrains` (on, use existing, something of its own), `terrain_own_built`
  (never design objects), `Project::lay_existing_terrains` grades them as patches on the eg base (TIN triangles or the
  survey points/breaklines, boundary/maxEdge rules), `eg()` calls it on every build path, and `surface_deps` includes
  their deps. Test: an existing square terrain at 105 lifts eg inside / on edge to 105 with outside 100, graded has no
  item; switching to design returns eg to 100 and puts it in graded; an off terrain changes nothing.

- **Ground from a point cloud (FP14.civilcraft.15).** `cc_civil::ground_classify` is `ground-classify.js` (0.8 SU.935):
  the progressive morphological filter of Zhang et al. (2003) on the lowest point in each grid cell — defaults (slope 0.3,
  max object 20 cells, initial height 0.3 cell, max height 6 cells, low noise), stray low points from the 8 neighbours'
  median, empty/stray cells filled breadth-first from the nearest real cell, the min/max opening windows with the
  growing height difference, objects / low noise / filled counts, the windows tried and the settings. Refusals carry the
  JS codes (`cell`, `cells`). `gc.classifyGround` script op and `civil.groundclassify` (the project's points, counts and
  windows, first ground points in the report); 2 tests (`tests/ground_classify.rs`): a node-oracle run of an 8 × 6 cloud
  with a raised block and a stray point, and the JS test's maxObject 4 / 20 block, empty cloud, refused cell count and
  defaults. Open: the real drone-cloud acceptance run of the JS test (the `site-topo.csv` scene fixture is not in the
  checkout — the test is the oracle and the small-cloud cases), and the dialog / panel that takes the thinned cloud.

- **Pad sides and retaining walls (FP14.civilcraft.16).** `cc_civil::sides` is `sides.js` (0.7.1 71.22): sideDefaults,
  cleanSides (untrusted; per-side wall / cut / fill, wallT, wallLimit, maxSlope, trailing plain sides dropped),
  setSide (one side or all), parseSlope (`3`, `3:1`, `33%`, `18.4°`, `vertical`), slopeLabel, wallRuns (consecutive wall
  rays, a run round the first corner joined, walls all round closed), wallQuantities (length along the pad edge, face
  area, tallest / average), sideWarnings (`grade.wall.tall`, `grade.slope.steep`, the shared problem shape),
  wallSceneItems (outer face, ends, ticks every 3 mm of paper, heights at ends / tallest), wallSolids for 3D. `sd.*`
  script ops and `civil.sides` (parse / label / clean / set / wall quantities / warnings); 4 tests from a node run of
  the frozen module (`tests/sides.rs`). Open: the pad dialog's side controls / wall plan layers / 3D wall solids in
  the scene and showing the warnings in the Problems panel. **Updated by FP14.civilcraft.18:** the sides are now laid
  into the pad's grading — `Pad` carries `sides` / `id` / `about`, `daylightPad` uses each side's cut / fill or a wall
  ray (thickness out to the ground, a mitre where two walls meet, wall ends and edge rays), rays carry their side `k`,
  `Daylight` gains `walls` (wallRuns) and `warnings` (sideWarnings) when the pad has side settings, and the pad's
  `sides` is cleaned and kept through the project file (read and wrote). The platform test's walled pad now grades
  through the project (walls all round, wallT 0.05; cut / fill 225 within 14, extremes 1.5 within 0.12). **Updated by
  FP14.civilcraft.20:** `civil.sides` now drives a project pad too — `setPad` writes its sides (cleaned, one undo step;
  a plain pad has no sides key), `padWalls` reports the graded pad's wall runs, quantities and their warnings (texts in
  the report). Still open: the pad dialog's own controls, the wall plan layer / 3D solids and showing the warnings in
  the Problems panel.

- **Contour smoothing (FP14.civilcraft.17).** `cc_civil::contour_smooth` is `contour-smooth.js` (0.9.1, /suggest #1500):
  LEVELS none / light (handle 1/6, band 0.10) / strong (handle 1/3, band 0.25); `smoothContours` returns the traced
  lines for none / unknown; for light and strong each piece between contour corners becomes a cubic Bézier with the
  Catmull–Rom tangent of uneven spacing, its handles shrunk (halved up to four times) until inside the piece's triangle
  and within band × interval of the contour elevation; corners on a constrained edge keep their kink; a closed loop
  drops the repeated first point; segments split by the curve's turning (at most 8). `cs.smoothContours` / `cs.levels`
  script ops, `civil.contoursmooth` (eg / fg surface, level, interval; lines and points reported); 2 tests on a synthetic
  curved TIN: none exact, every triangle-edge corner kept in order, added points, every smoothed point on the surface
  within the band, a smoother mean turn, and straight contours staying straight. Open: the JS test's `site-topo.csv`
  fixture and its node run are not available (tin.js needs the uninstalled `delaunator` package; the guarantees are
  checked on the synthetic TIN instead), the breakline-kink case is implemented (`constrained_edges`) but not test-covered,
  and the project display's smoothing setting / DXF–DWG index contour export are still to port.

- **Model cut helpers (FP14.civilcraft.27).** `cc_civil::model_cut` is the pure part of `model-cut.js` (0.12, suggestion
  #2116): `templateBands` (a template's layers across a stretch of a surface, clipped by `clipRuns`; top and bottom
  polys), `bandSegments` (the same as section layer lines `TT` / `TT:<tag>`), `lineCrossings` (where a section line
  crosses a polyline; distance `o`, segment `i`, `u` in [0, 1), closed polylines include the closing segment),
  `elementDetail` (pipe / structure / alignment / mass words, catalog keys), `modelCutCsv` (the free section's table then
  the layers and elements with the JS cell quoting — names starting `=`, `+`, `-`, `@`, tab or CR get a leading quote;
  `modelCutCsv` words in the 0.14.0 catalog), `BAND_COLORS`. `mc.*` script ops (`lineCrossings`, `templateBands`,
  `bandSegments`, `elementDetail`, `modelCutCsv`, `bandColors`). Tests from test-civilcraft-modelcut.mjs § A layer
  across a stretch of a surface (the 0.5 layer below a 0.1/unit climb between 2 and 6: top 100.2 → 100.6, bottom 100.1 →
  99.7, area 2; four `TT:tt1` segments; the crossing at o 5 / u 0.25), plus the two-crossing closed square, the element
  words and the CSV with a leading-quote name. Open: `modelCut` itself (the project's pads, pipes, structures, features,
  alignments, daylight lines, parcels and masses at the cut — the JS test's terrain templates and network need their
  modules), `modelCutSvg` (the SVG's extra elements / also points), `sectionBands`, and the command/panel that shows a
  model cut.

- **Volumes between surfaces (FP14.civilcraft.28).** `cc_civil::surface_volume` is `surface-volume.js` (MW.284):
  `meshOf`, `triangulateOutline` (ear clipping), and `compareSurfaces` by the exact triangle-prism method (a plane per
  triangle, Sutherland–Hodgman overlap, split on d = 0, prism volume area × mean d; outlines triangulated and clipped;
  400,000 kept pieces) and by the grid method (cells anchored at whole multiples of the cell size, both surfaces read at
  the centers, auto cell and the 4,000,000-cell cap with `raised`), with cut / fill / net, cut and fill areas, largest
  depths, shrink and swell (`usable`, `netAfterShrink`, `loose`), `bands` / `bandOf`, `volumeCsv` / `parseCsv` (the
  0.14.0 `sv.csv.*` words, the formula-cell quoting) and `cleanVolSurface` / `cleanVolList` (untrusted file data). The
  project API: `volSurfaces`, `volChoices` (eg / fg when something grades / every extra), `volSurfaceOf`, `volOutlines`
  (surface boundary, parcels, closed feature lines; the `pc` + id and `ft` + id keys as the JS builds them), `volCompare`
  (nosurface / nooutline), `volResult`, `addVolSurface` (one undo step with `seq`, at most 40), `removeVolSurface`,
  `setVolSurface` (false, null or empty deletes a key; `show: false` stays false). `volSurfaces` is read and written only
  when non-empty and its ids count in `seq`. `vs.*` script ops (compare, bands, bandOf, CSV, parseCsv, clean, csvWords,
  triangulateOutline), `project.vol*` ops, `civil.volsurface` (choices, outlines, compare, add, set, remove, result, list)
  with a UI command test, and 11 tests from the JS test's sections (two planes, pyramid, outlines, grid cells compared with
  `grading::grid_volume`, shrink and swell, far from the origin, an irregular TIN, depth bands, CSV, the project's
  save / undo / reopen / change / remove and junk cleaning). Open: the `surface-volume-ui.js` panel (the form, Keep /
  Update, CSV save, the plan's depth colors, legend and spot depths, the volumes row in the extra surfaces list) and the
  JS WeakMap result cache — the Rust works a volume surface out on demand every time.

- **Merge order, clip shapes and what is drawn (FP14.civilcraft.29).** The pure part of `surface-merge.js` (0.12 #2167)
  is `cc_civil::surface_merge`: `cleanMerge` (untrusted `state.merge` — order ids with rounded values, clips with `cl<id>`,
  shape kind feature / parcel / pad / group, mode out / in / ground, cleaned targets and the optional `cleanAreaGrid`),
  `orderOf` and `sortItems` (lowest order first, stable, open breaklines last), `clipsFor` (the keep / out shapes that
  apply to an item and its group's lines; never its own outline; zero-area or missing shapes skipped), `cleanAreaGrid` and
  `AREA_METHODS` (the twelve height methods of `gridding.js`), the geometry (`dedupe`, `crossings`, `splitRuns` with
  trim and the edge-hit listener, `keyhole`), `edgesNoWalls` (step triangles' edges dropped), `owned` (the outlines of an
  item and of the items graded after it), `visibleRuns`, `clipBreaklines`, `STEP` and `GAP`. `sm.*` script ops (cleanMerge,
  cleanAreaGrid, areaMethods, orderOf, sortItems, keyhole, edgesNoWalls, visibleRuns, clipBreaklines, owned) and 7 tests
  from the JS test's cleaning, order, clips, keyhole and line-run sections plus hand-worked edges / ownership cases
  (`apps/civilcraft/civil/tests/surface_merge.rs`). Open: `clipPatch` (it needs the polygon booleans of `gis-poly.js` and
  `sections.js`'s `surfaceSection`), `edgesNoWalls` on the drawn surface, and the grading / project integration: the
  `merge` key in the project file, `mergeItems` putting a clip boundary on an item's patch, the merge order in
  `gradeItems`, `owned` in `volumes` and `markShown` for the daylight lines / rays / lines / outline that are still drawn.

- **Choosing how points become the ground (FP14.civilcraft.30).** `cc_civil::gridding` is `gridding.js` (0.9 D9.6, 0.9.1
  ABOS, 0.13 areas and cokriging): `METHODS` (19 entries: twelve height methods, the kriging error and six data metrics),
  `makeIndex` with its `nearest` ring search, Gaussian elimination with partial pivoting, and every estimator — inverse
  distance, nearest, moving average, modified Shepard, natural neighbours (Delaunay circumcircles, the cavity's boundary
  cycle and Laplace weights), polynomial regression, local polynomial, multiquadric RBF, minimum curvature (Briggs),
  ordinary kriging with a spherical variogram and its sigma, cokriging (one spherical structure, the cross-correlation
  clamped to ±0.95, second readings with or without a height, a fixed `model` for the hand-worked case), the kriging
  error surface, the six metrics, and ABOS from Dressler's description (filtering, tensioning, linear tensioning,
  smoothing with the LES option, the linear fit, the cycle loop). `gridSurface` averages duplicate points, adds breakline
  points, leaves nodes outside the convex hull and the boundary out, sizes the grid under the node caps, splits each cell
  along the flatter diagonal, and returns residuals and the notes. Areas take their own method over a band of two cells
  (smoothstep), over a triangulated whole (`method: 'tin'` with `baseSurface`) or the own method, with their own power /
  q / acc. The project reads `surface.method` (only a known key) and `gridStep` / `gridPower` / `gridQ` / `gridAcc`, writes
  them back in the file, and `eg()` builds the ground by the chosen method through `gridEg` with the catalog's report
  lines (`cv.grid.n.*`, `cv.grid.m.*`, `cv.grid.err.*`), keeping the `se.note.method` line when edits exist. `grid.*`
  script ops (`methods`, `gridSurface`, `estCokriging`) and 10 tests from test-civilcraft-gridding.mjs,
  test-civilcraft-abos.mjs and test-civilcraft-cokriging.mjs (the plane for every method, the data points and smooth
  hill, kriging sigma / minimum curvature convergence, breaklines / boundary / metrics / kriging error, the TIN surface and
  its contours, ABOS on a plane, an area of its own method, the hand-worked cokriging system with the shift and
  few-readings rules, the project's saved / reloaded / undone method). Open: the contouring-method dialog and its
  report panel, `groundAreas()` from merge clips in the project (the pure areas and second-reading opts are in; the
  project passes its points' `blk.v` where present, but the clip areas await the merge integration), and the JS test's
  residual-count threshold: on its 120-point scatter `residuals.n` is 99 here against its `> 100` (the hull / boundary ray
  casting leaves one more cell with a corner off the grid); the other values agree.

- **Polygon sets for GIS and the merge clips (FP14.civilcraft.31).** `cc_civil::gis_poly` is `gis-poly.js` (0.9
  SU.1080): the ring / polygon set (multi) helpers (`ringArea`, `area`, `ringLen`, `perimeter`, `bbox`, `pointIn` by
  ray casting over every ring, `onBoundary`, `ptSegDist`, `segsCross`, `segDist`), the shapes (`circle` as 4 × quarter
  inscribed pieces, `capsule` with round ends), the edge-split and edge-classification boolean (`union`, `intersect`,
  `difference`, `unionAll` balanced pairwise; vertices canonicalised in cells, edges split at crossings / T-junctions /
  collinear overlaps, shared edges resolved by direction, kept sub-edges stitched by the sharpest turn, holes attached
  to the smallest outer, a stray hole becoming an outer), `clipLine` (parts cut at the edges, inside / outside by the
  midpoint), and the buffers (`bufferPoint`, `bufferLine` with round joins, `bufferMulti` grown or shrunk by the edge
  capsules, a square shrunk past its half width leaving nothing). `gp.*` script ops for all of them. 4 tests from the
  `gisanalysis` JS test (squares / rectangles worked by hand, the inclusion–exclusion identities and probe grid on 60
  random polygon pairs, the buffers by the n-gon formula, the line clip and the small helpers) and the `sections.js`
  `surfaceSection` exactness section against the already-ported `sections::surface_section` (`zAt` samples within 1e-9
  of the surface, off-surface lines empty, a line starting off the surface starts at its edge). Open: `gis-analysis.js`
  (overlay, dissolve, spatial join, queries, statistics), `gis-symbology.js` and `gis-table.js` (C5), and `clipPatch`
  in `surface-merge.js` (it needs this module and `sections::surface_section`; both are now here).

- **Merge order, clip boundaries and the ownership of ground (FP14.civilcraft.32).** `surface-merge.js`'s `clipPatch`
  is in `cc_civil::surface_merge`: the item's outline is intersected with the clip `keep` shapes and cut by the `out`
  shapes with `gis_poly`; each piece comes back with its rings (the outer and holes, `keyhole` joined into one outline),
  its points, its breaklines cut at the rings with the clipped ends remembered, the clip edge's design and ground
  breaklines at the `STEP` offset with the mitred normal at a shared corner, the clipped end and ground vertices from
  `sections::surface_section` on the item's own surface and the current ground, and `info.clip = { before, after,
  parts, holes, by }`. `grading::Patch` carries `clip_rings`; `graded_surface` uses them for `inside(p)` (GAP) and cuts
  the old ground's breaklines with `baseRuns` (runs outside the rings, trimmed GAP). The project integrates the merge:
  `cleanMerge` reads and writes the `merge` key (only when present), clip ids count in `seq`, the merge record and the
  outlines its clips take are in `gradeDeps` and the areas in `groundAreas` are part of the ground (passed to `gridEg`,
  so a clip's own gridding method builds the ground inside its shape, with a TIN base when the whole surface is the
  triangulation); `mergeItems` sorts the grading items by merge order (stable, open breaklines last — the Rust grading
  items are the closed design objects) and wraps each non-`InfoOnly` item in `Item::Clipped` where `clipsFor` applies
  (with the feature group's line members as `alsoIds`); `volumes` counts a grid cell for the LAST item whose outline
  holds it (`grid_volume_not` with `not = later`, `under: true` and the item's `clip` on its row, the rows adding up to
  the total); `GradedResult::owners` and `markShown` compute the item's `shown` (the outlines of the items on top, the
  daylight cut closed, the rays clipped and re-pointed, the clipped corridor's lines / longest runs / sections inside
  what is left, and the clipped outline); the graded item JSON carries `shown` and the result `owners`. 5 tests ported
  from the merge JS test: one pad by hand, two overlapping pads with order / shown / row ownership, a clip cut out
  (before / after, the step, volumes, the daylight drawn only round what is left, moving and deleting the shape), a hole
  and a skew `in` shape with named targets and a clip that leaves nothing, one pad clipping another, a skew corridor
  end, the project file's merge round trip and cleaning, and clip areas with their own method (the report line, the
  mode-ground clip not cutting an object). Open: `shown`'s junction curb `returns` (the junction module has no Rust
  port yet), the 3D scene hiding a pad's outline under the items on top (`markShown.later` is in the data), and
  `clipBreaklines` on open design feature line items (the Rust grading has no open-breakline item yet).

- **Sides and retaining walls in the window (FP14.civilcraft.33).** The pure part of `sides-ui.js` is
  `cc_civil::sides_ui`: `slope_input` (3, 3:1, 33 %, 18.4°; blank allowed only for the steepest slope; 0 < H ≤ 100),
  `edge_mode` / `block` (per-side modes wall / own / pad, the all-sides mode, the envelope numbers, the wall quantities
  and warning texts), `mode_patch` (a wall, the pad's slopes, or the side's own slopes from its old cut / fill else the
  pad's), `all_patch`, `clean_copy` and `quantities_text`; `sides::set_prop` changes `wallT` / `wallLimit` / `maxSlope`
  as `setPad` leaves the edges, cleaned as stored (a plain pad becomes null). The pad's Properties panel now has the
  Sides and retaining walls block: the all-sides select, one row per side with its mode select and slope boxes (typed
  H:1 slopes, blank steepest slope), wall thickness / warn-above height / steepest slope, the wall quantities and the
  warnings; every change is one `civil.sides` (`setPad` / the new `padProp`) undo step, and `civil.sides` has its
  command doc in `COMMANDS` now. The plan draws the walls on `C-GRAD-WALL` (`sides::wall_scene_items`: outer face, end
  ticks, height labels), the 3D site scene builds the wall solids (`sides::wall_solids` → a `walls` mesh owned by the
  pad, top / bottom / inner / outer faces and open end caps), and the pad `grade.*` warnings are rows in the Problems
  list (`cv.ew.problem`). 3 tests (`apps/civilcraft/civil/tests/sides_ui.rs`: the slope box, the mode patches and block
  state, `set_prop`, and a walled pad's walls mesh in `site3d`), plus a UI command test of `padProp` (wall thickness,
  steepest slope, refusal of zero, one undo step) and a `cc-ui-egui` check. Open: the same sides block in a platform
  dialog (there is no platform dialog yet) and the panel's `sides.mode.*` select showing the mixed option as text only.

- **Feature templates and corridor templates (FP14.civilcraft.34).** `cc_civil::templates` is `templates.js`'s core:
  `cleanTemplate` (untrusted: params with their kinds and limits, the ordered point kinds slope / delta / vertical /
  daylight / ground / wall with number-or-param fields and defaults, the top points and targets, components through codes
  and wall `_I` points), `paramValue` (the use's override first), `evalTemplate` (the template worked out from an origin:
  offsets and heights, walls in cut / fill with their ground faces, components' polygons and areas, daylight through the
  cast, `problems`), `endKind`, `templateProblems`, the examples (lanes, curb, walk, daylight, ditch, wall, topsoil,
  gravel, parking), `cleanUse` / `cleanRegions` / `regionAt`, `polyArea2` and `terrainLayers`. Feature lines carry
  their point bulges (`Feature.bulges`, `okBulge` / `arcOf` / `arcPieces`): `flatten_feature` draws arcs within 0.01 ft
  and 5°, `stations` measures arc length, and the project file keeps the `b` values. `cc_civil::feature_templates` is
  `feature-templates.js`: `cleanFeatureTemplate`, `rig` (the line as an alignment — flattened arcs — and its elevations
  as the profile, the template as one assembly region on both / one side with the 0.001 sliver stub, the line's own
  `stroke` as `stationStep` and its corners / arc ends as `extraStations`, the 4000-section cap, `from` / `to`, the
  template's own cut / fill or the project's), `featureTemplateDeps` and `featureTemplateLines`. The corridor sweep
  supports templates: `Assembly.templates` / `regions` / `stationStep` / `extraStations` / `from` / `to`; each section
  walks its side's uses, evaluates its template against the surface (`castSlope` for the daylight, the ground for walls
  and ground points), nudges top points outward at the sliver eps, ends at a daylight / wall / the corridor's own
  slope, records component areas and computes `componentQuantities` (average end areas). The stations are the grid
  (feature lines' own stroke or the default), the curve ends, `extraStations` replacing a grid station within the
  0.01 ft / 0.003 m tolerance, and a section before each region change. The project reads and writes `templates`
  (cleaned) and `featureTemplates` (cleaned, ids `ft<n>` from seq, absent when old), has `featureTemplateRig`,
  `featureTemplateLines`, `materials` (corridor / template component volumes) and grading items of kind `ftemplate`
  (a deleted line gives the item its problem, nothing crashes); feature group template members add their template's
  design lines to the group's own surface; the corridor's section JSON carries its full top points and components. 4
  tests ported from the feature templates section of `test-civilcraft-templates-1203.mjs` and
  `test-civilcraft-ftstations-1209.mjs`: the engine and its examples, the curb on the line (flow line / curb top / fill
  / ground untouched, both sides, left only, right only, follows the line, the arc length, the missing line, save /
  reopen / cleaning, the group's own surface and its design lines, the concrete volume), and the station placement (grid,
  stroke 4 / 0 / 25, corners, a corner 0.004 ft from a grid station, a vertex on the grid, the 12 ft stroke, the arc's
  PC / PT and no duplicates, the 4000-section cap). Open: the templates UI and `.cctemplates.json` file (file
  read/write, the template table), terrain templates on the project (`terrainTemplates` / `terrainResults` /
  `terrainQuantities`), point controls and target lines in the sweep (`u.ctlRes`, `u.targets`, `hit`), named values,
  `noEnd`, the other corridor parts / presets / openings / widen / ties, the feature templates' own UI, and C9's offsets,
  corridor objects, intersections and junctions.

- **The model cut and the terrain templates (FP14.civilcraft.35).** `cc_civil::model_cut` is `model-cut.js`'s rest:
  `section_bands` (every terrain template's layers across a sample-line section, cut by `regionSpans`), `model_cut` (a
  free section through the model — the terrain template layers on the design / on the existing ground / on a whole
  terrain, the pipes with their invert and crown, the structures on the line with rim and sump, the feature lines (arcs
  included), the alignments with station and profile elevation, the pad edges, the daylight lines (the shown ones when
  there are items on top), the parcel lines, the masses with their ground floor and height — numbered in order along the
  line, with `zd` on the ground when they have no elevation of their own), `model_cut_svg` (the layer fills, the pipe
  ellipses, the structure rectangles, the mass blocks, the marks, the numbers and the titles, with the layer and element
  points kept in view; `elements: false` is the plain free section) and the CSV (the layers' spans and thicknesses, the
  elements and the formula-injection quote). `cc_civil::templates::terrain_quantities` is `terrainQuantities` (the grid
  of default ~20,000 cells, the layer heights and the `on` / `below` / `both` where, the region clipping). The project
  carries `terrainTemplates` (cleaned: the template id, the surface, the shape(s) and their hole flag, the params; ids
  `tt<n>` from seq, written only when present), `terrain_results` (`terrainResults` with the `q` layers / plan and
  sloped areas and the problem), `tt_region` / `clip_region` / `clip_shape` (parcel, pad, closed feature, feature
  group outline, a pad's top / slopes, a terrain's exterior boundary), `tt_strips`, `terrain_tpl_deps` in the sample
  sections' deps, and `materials` now sums corridor components by name / material / kind and adds the terrain template
  layers. The sample line sections carry `bands` (the terrain templates across the section) and `layers` (their
  `TT:<id>` lines) and the bottom-surface basis: `fill` is reduced by the layer's cross-section area with the top fill
  kept as `fillTop` and what passes the ground as cut (the default `secBasis`). 2 tests ported from
  `test-civilcraft-modelcut.mjs`: the terrain template on a pad (the default layer, station 60's band from −20 to 20 at
  102 / 101.5 with area 20, its layer lines, station 20 missing it, the bottom-surface fill 20 less with `fillTop`
  unchanged, on the existing ground 100 / 99.5, the whole-terrain shape, the material row), and the model cut through
  everything (length 140, design 16..64, the topsoil band 20..60, pad edges, daylight at 16 / 64, pipe at 80 invert 95.5
  crown 96.5, structure MH-3 at 100 rim 100.5 w 4, feature line at 90 z 102, crossing alignment at 70 station 60
  z 105, parcels at 105 / 115 on the ground, mass 120..128 top 120 ground floor 100, numbering and order, the SVG's
  `data-cut` marks and numbers, the CSV rows and the formula quote). Open: the platform panel's model-cut dialog and
  its SVG / CSV download buttons; the terrain templates' 3D mesh (`site3d-templates.js` drape and strips); the
  volume-basis switch (`display.secBasis`) and the strip layers in the volumes; the exact bottom-surface run splitting
  (the section fill adjustment uses the layer's cross-section area rather than resampling the lowered surface); the
  mass ground sampling cells.

- **Contour smoothing in the display (FP14.civilcraft.36).** `project.contours()` and `contours_fg()` now follow
  `display.smooth` (`contour-smooth.js` already ported): the memo key includes the setting, `light` / `strong` return the
  smoothed lines through `smooth_contours`, `none` / absent / an unknown value the traced lines. `Project.set_display`
  removes the key for `smooth = none` (so the file and lines are as before), the project file keeps only `light` /
  `strong` and drops an unknown or non-string value, and the display's `smooth` is written like the other display
  settings. The Display panel has the Contour smoothing select (None / Light / Strong, with the catalog's note) and
  `civil.display smooth=none|light|strong` sets it; every screen, plot and export that reads `contours()` / `contours_fg()`
  (the plan scene's `C-TOPO-MAJR` / `C-TOPO-MINR` at their elevations and the index labels, DXF / DWG) carries the
  smoothed lines. 1 test (`apps/civilcraft/civil/tests/contour_display.rs`: the setting absent, strong adds points with
  the same lines and elevations, saved and read back, an unknown string ignored, none removes the key and restores the
  traced lines and the file, light between none and strong, a non-string ignored). Open: the ground dialog and the
  contouring-method / grid dialog, contour smoothing's own UI note panel beyond the select.

- **GIS analysis, symbology and tables (FP14.civilcraft.37).** `cc_civil::gis_analysis` is `gis-analysis.js`:
  geometry distance / intersects / within (points, lines, polygons with holes), `measureFeature` (length, length3d,
  area, perimeter), `addMeasure` (fresh AREA / PERIMETER / LENGTH / X / Y names), `statistics` (count / n / sum / mean /
  min / max, grouped, field errors), the attribute query language (`parseQuery`: numbers / strings / quoted ids / `$area`
  `$perimeter` `$length` `$x` `$y` `$vertices` / arithmetic / comparisons / and / or / not / is [not] null / [not] in /
  between / contains / startswith / endswith / like / ilike / the fixed function table with nulls, dates, text and
  numbers; errors with code, pos, field / geometry names; `selectWhere`, `subset`), `bufferGeometry` (`point`, `line`,
  polygon), `bufferLayer` (distance field, skip / vanished / dissolve, BUFF_DIST fresh name), `overlay` (intersect / union /
  erase with merged fields and `_2` clashing names, a-only / b-only pieces, MINAREA drop), `dissolve` (count, area,
  first field) and `spatialJoin` (intersects / within / contains / nearest / within-distance; first / summary modes;
  COUNT / JOIN_COUNT / DISTANCE and SUM / MEAN / MIN / MAX fields; unmatched / dropped notes). `cc_civil::gis_symbology`
  is `gis-symbology.js`: `equal_interval`, `quantile`, `natural_breaks` (Jenks dynamic programming, 1,500 value sample with
  `approx`), `classify`, `class_index` (a value on a break goes down), the five ramps with interpolated colours,
  `luminance`, the three colour-blindness simulations, `compile` (single, categorized with `other` / no-value classes,
  graduated range labels, point size min / max / half, fill, legend) and `clean_symbology` (bad method / classes / ramp /
  size cleaned, unknown keys dropped, gone or wrong-type field -> single). `cc_civil::gis_table` is `gis-table.js`:
  `coerce` (text cap and control cleaning, numbers with a comma, real dates with leap years and the time cut, booleans),
  `compare_values`, stable `sort_indices` with nulls last, `filter_indices` (expression or an all-words value search),
  `field_problem`, `set_cell`, `add_field` / `rename_field` / `remove_field`, `calculate` through the query language with
  null counting, `to_csv` with CRLF and the formula quote. 4 tests (`apps/civilcraft/civil/tests/gis_tools.rs`) from
  the frozen test-civilcraft-gisanalysis / test-civilcraft-gistable values: class breaks / ramps / compile / cleaning,
  the attribute table, geometry / measure / statistics / query language, buffers / overlay / dissolve / join. Open: the
  GIS dialogs, commands and the UI panels; `gis-analysis-run.js` / `gis-table-run.js` (one undo step, the new layer);
  `gis-layers.js` and the project file cleaning / saving of GIS fields and symbology; the `gp.*`-style script ops for
  the three modules (`ga.*`, `gs.*`, `gt.*`).

- **GIS tools on the project and their script ops (FP14.civilcraft.38).** `cc_civil::gis_run` is `gis-analysis-run.js`
  and `gis-table-run.js`: `engine_layer` (the project layer in the engine shape), a new layer in ONE undo step through
  `Project::edit_gis` with a unique `g<n>` id, the default colour from the layer tokens and the `gisa.source` format;
  `buffer` / `overlay` / `dissolve` / `join` / `from_selection` (an empty result is `{ok:false, error:{code:'nothing'}}`),
  `select`, `stats`, `measure_selection`, `calc_geometry` (AREA / PERIMETER / LENGTH / X, Y fields written into the
  layer, one undo step); the table `edit_cell` (coerce and the unchanged no-op), `table_add_field`,
  `table_rename_field` (the label and the symbology's field / size field follow the rename), `table_remove_field` (the
  label goes, the symbology is re-cleaned or dropped), `table_calc` (an optional new `create` field, then the calculator,
  one undo step), `table_csv`, and `describe_analysis` / `describe_table`. `gis_state` layers carry `symbology` (cleaned by
  `cleanSymbology` on load, written with the layer), `feature_from_value` and `engine_layer`; the layer id regex in the
  reader is unchanged (`g<digits>`) and field / type / label / feature cleaning was already there. `script_gis` exposes
  `ga.*` (the project tools + `ga.engineLayer`, `ga.select`, `ga.buffer`, …, plus the pure `ga.selectWhere`,
  `ga.statistics`, `ga.measureFeature`, `ga.geomDistance`, `ga.geomWithin`, `ga.geomIntersects`, `ga.addMeasure`,
  `ga.subset`, `ga.bufferGeometry`, `ga.bufferLayer`, `ga.overlayLayers`, `ga.dissolveLayer`, `ga.spatialJoin`,
  `ga.describe`), `gs.*` (ramp colors, classify, luminance, lerpHex, cvdSimulate, compile, cleanSymbology) and `gt.*`
  (coerce, sortIndices, filterIndices, fieldProblem, addField / renameField / removeField, calculate, toCsv, describe,
  plus the project layer tools `gt.editCell`, `gt.layerAddField`, `gt.layerRenameField`, `gt.layerRemoveField`,
  `gt.layerCalc`, `gt.layerCsv`). `civil.gis.analysis` and `civil.gis.table` run those tools from the command bar (the
  result summary / statistics on the status line and report; the CSV rows in the report); their commands are in
  `COMMANDS` with their JSON shapes. 3 tests (`apps/civilcraft/civil/tests/gis_run.rs`: the layer file's fields and
  cleaned symbology round trip; buffer / select / stats / measure / fromSelection / calcGeometry / dissolve / overlay and
  their undo; editCell, addField, renameField following the label and symbology, removeField cleaning the symbology,
  calculate with create, CSV, and the `ga.select` / `gt.coerce` / `gs.classify` script ops). Open: the GIS dialogs and
  their UI panels (the analysis / table / symbology widgets of `gis-*-ui.js`), the vector-ui add / move / use-for-surface
  flows, `gis-layers.js` `transformLayers` / `moveLayers` / `useForSurface` project wrappers, the map layers
  (`gis-map-ui.js`), and the CSV / SVG file save from the dialogs (the command puts the rows in the report).

- **GIS layer wrappers, tool buttons and CSV save (FP14.civilcraft.39).** `gis_run` now has the `gis-layers.js` project
  wrappers: `add_layers` (one undo step, unique `g<n>` ids avoiding the existing ones, colours from the layer count,
  `crs` written when given, features in the GIS map), `remove_layer` (the layer and its features, one undo step),
  `set_layer` (name / visible / colour / label with the field checked / symbology cleaned, refusing a graduated
  symbology on a text field and a label on a gone field; one undo step), and `transform_layers` (every coordinate of every
  layer through a function, z kept, one undo step). `civil.gis.move` is `moveLayers(project, before, after)`: the CRS
  frames from `cc_io_civil::crs`, `transform` into the after CRS and `from_grid` into its project frame, through
  `transform_layers`. The picked GIS feature's Properties panel now has the tool buttons: buffer 10 (`civil.gis.analysis`),
  calculate geometry, table CSV (rows in the report) and save CSV (`civil.gis.csvsave`, through the save service to
  `gis-<id>.csv`; the command is in `COMMANDS`). 1 more test (`apps/civilcraft/civil/tests/gis_run.rs`): setLayer's colour /
  name / label / symbology and refusals, transformLayers and its undo, addLayers and its undo, removeLayer and its undo.
  Open: the full analysis / symbology / table dialogs (tabs, layer and field pickers, the class-break editor, the table
  grid) and the vector-ui add / move dialogs; map layers (`gis-map-ui.js`).

- **The GIS tools dialog (FP14.civilcraft.40).** `civil.gis.tools` opens the GIS tools window (`civilgisops::tools_window`,
  `GisToolsDlg` on `CivilView`, closed by `civil.gis.tools off`): the tab strip Analysis / Table / Symbology / Layers,
  the layer picker and a second layer picker. Analysis: buffer (distance typed, quarter 8), calculate geometry, dissolve
  by the picked field, intersect and join with the second layer, select by a typed expression (rows parsed from the
  expression's `indices`), from selection by typed row indices, statistics by the picked field. Table: the layer's grid
  (first 100 features, values with `—` for null), set a cell by row / field / value, add a field with its type, remove
  the picked field, rename it, calculate an expression into the picked field, CSV in the report and Save CSV (through
  `civil.gis.csvsave` and the save service). Symbology: single / categorized / graduated, the field, the ramp, classes
  (2–9) and reverse, apply / clear. Layers: add an empty point / line / polygon layer, move the picked layer by a typed
  dx / dy (one undo step), remove the layer. The window shows the report lines; every edit is one undo step through the
  run tools. Open: the map layers (`gis-map-ui.js`: WMS / ArcGIS / XYZ basemaps, the map layer dialog, the underlay and
  the picture cache), the separate `gis-vector-ui.js` add-layer / move-layer import dialogs (the vector import dialog is
  already ported), and the full class-break editor / colour-blindness preview the symbology tab does not show.

- **The full symbology editor (FP14.civilcraft.41).** The GIS tools Symbology tab now has the method (equal / quantile /
  natural breaks), the class count, reverse, and for point layers the size field (numeric fields) with min / max; fill
  polygons for polygon layers and the legend checkbox; the ramp colour strip drawn from `ramp_colors`; the compiled-class
  preview (each class's swatch, label or no-value / other / blank wording and count, the approx / other note, the
  too-many-features word) through `cleanSymbology` + `compile`; and the colour-blindness preview: the protan / deutan /
  tritan choice draws the ramp's simulated strip and a simulated swatch beside each class through `cvd_simulate`. The
  Apply writes the full spec via the layer's symbology (one undo step). Map layers are already ported in
  `civilmaps.rs` (the Map dialog, `maps_cmd`, XYZ / WMTS / WMS / ArcGIS tiles, pictures with world files, underlay and
  the picture cache); the vector layer add / move flows live in the GIS tools Layers tab and `civil.gis.move`, and the
  vector import dialog in `civilgis.rs`. Open: the analysis selection overlay on the plan and the full analysis-tab
  layouts (the tools dialog gives one compact form), the virtualised attribute table beyond the first 100 rows, and
  manual class-break editing (the JS derives breaks only from the method and class count).

- **GIS selection overlay, virtualised grid and SVG export (FP14.civilcraft.42).** The Select tool and the table's selection
  now set `CivilView::gis_selection` and the plan draws every selected feature wide in the action colour (up to 5,000
  features; points circled, lines and polygon rings stroked, only the layer visible). The attribute table draws its
  rows through `ScrollArea::show_rows` (virtualised: only the visible row range is rendered), so all features are
  reachable beyond the first 100. `civil.gis.svgsave` (`layer_svg`) writes a GIS layer as an SVG plan: the features'
  bounds fitted to 900 × 600, the layer colour token, points as circles, lines and polygon rings as paths (polygons with a
  light fill), grouped in `<g data-layer>`, through the save service (`gis-<id>.svg`); the Table tab has a Save SVG
  button. Manual class-break editing is not in the JS (`gis-symbology-ui.js` derives the breaks only from the method
  and class count), so there was none to port. The GIS export dialog (shp / gpkg / geojson / kml / kmz) was already in
  `civilgisx.rs`. Open: the full analysis-tab layouts (compact forms in the tools dialog) and the table's cell keyboard
  focus / selection range.

- **The full analysis tabs and the table's sort / filter / selection / cell keyboard (FP14.civilcraft.43).** The GIS tools
  Analysis tab is the five sub-tabs of `gis-analysis-ui.js`: Buffer (distance, numeric field, quarter 4 / 8 / 16,
  dissolve), Overlay (intersect / union / erase / dissolve, second layer, the dissolve field), Join (source layer, the
  five relations, the distance for nearest / within-distance, first / summary, keep all target rows), Select (the
  expression / words text area; Select sets `gis_selection` and the first-100 rows table with the selected count and
  measure total; From selection, Zoom to selection, Clear) and Measure (the layer's count / area / perimeter / length,
  Calculate geometry, the statistics field and by pickers and the statistics table with the group keys and
  count / n / sum / mean / min / max). The attribute table now follows `gis-table-ui.js`: the filter (an expression, else
  all-words value search, marked "value search"), column headers that sort ascending / descending and clear on the third
  click, row selection by click, Ctrl / Command toggle and Shift range (in the filtered / sorted row order), Space on a
  cell, Select shown / Invert / Clear / Zoom to selection / From selection, the selection's area / perimeter / length
  total, cell keyboard focus (arrow keys move the cell, Tab / Shift+Tab the field, Enter / F2 opens the value editor,
  Space toggles the row), double-click opens the value editor with the cell's value, Enter applies, and the selection is
  the same `gis_selection` the plan draws. The virtual rows still render through `ScrollArea::show_rows`.

- **Corridor route across the terrain (FP14.civilcraft.44).** `cc_civil::route` is `route.js`: `directions(k)` (the primitive
  headings within k, sorted by angle), `find_route(ground, from, to, opts)` with the closure ground `elevationAt(x, y)`,
  the options `cell`, `maxGrade`, `minRadius`, `width`, `sideSlope`, `unitCost`, `earthCost`, `gradeWeight`, `maxStates`,
  `bounds`, `forbid` / `avoid` / `prefer` (each a polygon of `{x, y}` or `[x, y]` points, or `{poly, factor}`; rings are
  closed for the point test), the A* over (cell, heading) state indexed by cell × heading, the cell from the distance or the
  option, K from the min radius (clamped 1..6), the turns allowed by `(l1 + l2) / (2R)`, the grade limit, the cost with the
  polygon factor and the grade weight, the width / earthwork cut and fill across the slope at the step's middle, the cap on
  states shrinking the cell, the end tolerance and the goal test, the snapped distance, the path reconstructed from the
  previous states and tidied of straight-line middles, and the result fields `found`, `path`, `length`, `cost`, `maxGrade`,
  `minRadius`, `earthwork`, `cut`, `fill`, `steps`, `snapped`, `cell`, `K`, `expanded`; the reasons `same` / `off-ground` /
  `forbidden-end` / `unreachable` / `unreachable-curve`. `route_stats` (length, max grade, cut / fill along the line sampled
  every ~width, the min radius), `route_curves`, `min_radius_of`, `route_profile` and `read_path`; the script / UI entry of
  `route.js` (eg-agent.js / eg-ui.js) and the wizard around it are open. 7 tests (`apps/civilcraft/civil/tests/route.rs`)
  from test-civilcraft-route: the primitive headings, the straight line, the ridge pass and its 1 % refusal, the curve
  limit, the forbidden wall gap / closed wall, the bog, the earthwork by hand. The other C9 modules (`point-controls.js`,
  `offset-alignment.js`, `corridor-objects.js`, `intersection.js`, `junction.js`, `junction-corner.js`) and the template
  editor remain open.

- **Road intersections, striping and signs (FP14.civilcraft.45).** `cc_civil::intersection` is `intersection.js`:
  `corner_fillet` (the radius between two edge lines, the tangent `r / tan(ψ/2)`, the bisector centre at `r / sin(ψ/2)`,
  the arc from `π − ψ`, null on a straight or a 0° corner); `corner_compound3` (the three-centre return walked in a local
  frame and moved so its end line meets the corner, radii `R1 / R2 / R1`, `share` of the turn per outer arc);
  `intersection(centre, legs, radius, radii, curb)` (legs normalised and sorted by bearing, the leg's left edge meeting
  the next leg's right edge, the far-right and far-left pavement points, the corner, the simple or 3-centre fillet, a
  leg's own radius or the radii list, the parallel-leg case with `int.parallel`, the `int.legs` refusal and the
  `int.radius.long` flag, the closed pavement outline, its area and the curb length); `isd` (`0.278·V·(gap + 0.5·max(0,
  lanes))`); `sight_triangle` and `triangle_blocked` (point in polygon and edge crossing); `offset_line` (mitred, limited
  to 4× the offset), `slice_line`, `dash_segments`; the marking defaults and `strip` (the double / dashed centre, the
  lane dashes, the edge lines with `edgeIn`, the breaks, the dash pieces and the quantity map / painted area / total);
  `crosswalk` (continental bars and the ladder's two long bars); `crossings_for` (the crosswalk and stop bar per leg when
  it fits); `signs_for` (`stop` / `yield` / `speed` / `street` / `no-parking` / `crossing` with the code, size, station,
  side, offset and facing, the repeating signs and the counts); `road_quantities`. 5 tests
  (`apps/civilcraft/civil/tests/intersection.rs`) from test-civilcraft-intersection: the 90° / 60° fillets and the 3-centre
  return, the 4-leg crossing / T / one leg / long radius, ISD and the sight triangle, the striping and its quantities, the
  crosswalks and signs. Open: the route.js UI entry, the intersection plan / dialog UI, and the rest of C9.

- **Corridor objects and referenced alignments (FP14.civilcraft.46).** `cc_civil::corridor_objects` is `corridor-objects.js`:
  `corridor_objects` (the main corridor first, the name from the alignment when it has none, then the others with their
  range / switch / key / Merge clip), `add_corridor` (the range from the last corridor's end or the assembly's last
  region, the assembly inherited, a main corridor that ended open closed at the new start, `cr<n>` ids through the
  callback), `remove_corridor` (the alignment stays; its Merge order entry and clip target go), `rename_corridor` (the
  main's empty name goes back to the alignment's, a sub-corridor's empty name is `Corridor`), `set_corridor_on`,
  `set_corridor_range` (a backwards / empty range refused; a missing end removes the key), `move_corridor` (a
  sub-corridor to another alignment keeps its id; the main gets a new id and its Merge order and clip targets move with
  it; the 20-corridor limit), `keys_of` / `ordered_geometry` (the geometry keys, and the corridors when the reference
  brought them), `ref_snapshot` / `ref_restore` (the source geometry of a referenced alignment put back after an edit, the
  name and this file's own keys kept, the names returned), `alignments_of`, `bundle_notes` (the source targets and clips
  that stay behind), `source_of` (same id and name, else the same name, else the same id), `reference_alignment` (the
  geometry keys, `ref`, the corridor and templates brought along: the template copied into this file or remapped when the
  id clashes with a different content), `reload_reference` (the copy replaced by the other file's alignment, the corridors
  kept or replaced with their old ids, `changed`, the `notref` / `missing` answers) and `clean_ref` (the untrusted
  reference: control characters to spaces, the file / id / name / at lengths, the corridor / ground flags). 4 tests
  (`apps/civilcraft/civil/tests/corridor_objects.rs`): the one-corridor project and its split, the Merge order / clips on
  relink and remove, the reference copy / read-only restore / reload / clean, and the bundle notes. Open: `groundOfProject`
  (the source's existing ground and extra surfaces, needs the Project's `eg()` / `extraList()`), the project model's
  grading / undo integration of the corridor objects, and the corridor UI.

- **Junctions on the plan (FP14.civilcraft.47).** `cc_civil::junction` is `junction.js`: `nominal_widths` (the lane row and
  the gutter / curb after it as the paved width, everything before the daylight the body; the simple lane / shoulder
  fallback; a template assembly falls back to it); `seg_crossings`; `tangent_cross`; `find_junctions(roads, units)` with the
  `Road` key / alignment id / `Alignment` / range / `nominalWidths` object — the later road's ends on the earlier one's
  body as T junctions (tolerance = own pavement half width, at least 2 m / 6 ft, the side the minor comes from, the body
  edge where the centreline meets it by bisection, the `openings`, the mouth `before` / `after`, the `cl` tangent
  crossing), the centrelines that cross (the earlier road is major, the mouth on each side), the 20° minimum angle
  (`MIN_SIN` / `MIN_ANGLE`), the stable ids (major|minor|end, #2 on repeats), the same-alignment skip; `pad_ends`; `body_of`
  (the outline between the last points before the daylight, and the centreline / EOP / body-edge lines); `road_z_at` (the
  built body's elevation by station and offset); `pad_z_at` (the flat z, and the mean-value corner interpolation inside /
  on an edge / outside); `junction_angle_problem`. 4 tests (`apps/civilcraft/civil/tests/junction.rs`): the widths from
  the parts, the segment and tangent crossings, the T junction and the crossing with the mouths, the pad ends and the
  body / pad / road elevations. Open: `junction-corner.js` (the curb returns, corner pieces, turn widenings), the corridor
  tie / opening use in corridor.js, the junction UI.

- **Junction corners and turn lanes (FP14.civilcraft.48).** `cc_civil::junction_corner` is `junction-corner.js`:
  `default_radius` (the plan intersection within the tolerance, else 9 m / 30 ft), `turn_defaults`, `clean_returns` /
  `clean_turns` (a junction id major|minor|end[#n], the per-corner radii bb / bf / fb / ff within 500, one turn lane per
  junction + approach, the lane width 0.5..100 and the taper / storage 0..2000 with the unit defaults), `corner_area`,
  `junction_corners(j, major, minor, radius, radii, extra)` (the legs of the minor and the forward / backward legs of the
  major, the side of each edge from the normals, the corner C from the two edges at the pavement offsets, the per-corner
  radius or the radii map and the turn-lane extra width, acute / right / obtuse, the radius clamped to 95 % of the
  available leg with the `radius.long` / `radius.none` problems and the `angle` problem under 45°, the fillet from
  intersection.js, the corner area, the arc length, the bearing and the bf / bb keys), `lane_z` (the built corridor's lane
  plane by station and offset, extended outward at the lane slope), `corner_piece` (the patch polygon C → T1 → the arc → T2
  → C with the inset, the z along both edges and the eased arc, the mean-value grid inside clear of the outline, the three
  breaklines and the fan), `width_at`, `turn_widenings` (the knots around the mouth, the side from the approach and turn,
  the `turn.short` problem), `MAX_RADIUS`. 4 tests (`apps/civilcraft/civil/tests/junction_corner.rs`): the defaults / the
  returns / the turns, the corner area and the junction corners with the clamp and the skew, the lane plane and the corner
  patch, the width and the turn widenings. Open: the corridor tie / opening and turn-widening use in corridor.js, the
  junction UI, the template editor / file and the corridor UI.

- **The source project's ground (FP14.civilcraft.49).** `corridor_objects::ground_of_project(project)`: the existing ground
  of the source as its TIN (`to_faces`: points and triangular faces), named from `state.surface.name` or `Existing
  ground`, role `ground`; then every extra surface in `project.extra_list()` whose `xtins` TIN is there, with its points
  and faces and role `extra`. An empty project brings no rows. 1 test (`apps/civilcraft/civil/tests/corridor_objects.rs`):
  an empty project and a four-point ground TIN. Open: the project-model wiring of the corridor objects (the grading /
  undo paths), the reference-alignment ground replace (`project.replaceRefSurfaces`), and the offset alignments /
  point controls.

- **Offset alignments (FP14.civilcraft.50).** `cc_civil::offset_alignment` is `offset-alignment.js` (the DOM-free model):
  `clean_hz` / `clean_vt` / `clean_offset_alignment` (the plan and profile tables sorted, the bad rows and unknown keys
  dropped, the transition names, the positive widen, the parent id, the from / to / start, an `on: false`); the offset
  alignment built from a parent `Alignment` and parent `Profile`: the entries expanded (a widening becomes a flat run and
  the change), the offset line's pieces cut at the parent's element boundaries, the straight (chord) run, the curvature
  of a line / arc, the constant-speed cases and the exact length by 8-point Gauss–Legendre, the refusal of an offset
  past the centre of a curve, the own start / end / length, `offset_at` / `at_parent_station` / `point_at` /
  `elevation_at` / `elevation_at_parent` / `slope_at_parent` (the cross-slope table, the own elevation profile built
  with `build_profile`, the parent's profile plus slope × offset), `station_of_parent` / `parent_station_of` (Newton on
  the Gauss length), `key_stations`, `profile_samples`, `to_profile`, `facts`. 4 tests
  (`apps/civilcraft/civil/tests/offset_alignment.rs`) selected from test-civilcraft-offset-alignment-1204: the straight
  offset / taper / S curve / widening, the concentric arc offsets and the own stationing / range, the vertical cross
  slopes and the elevation table, and the cleaner / bad tables. Open: `stationOffsetAt`, `polyline`, `toAlignment` and
  the project install (`offsetAlignments()` / `offsetDeps()`), the spiral parent kinds, and the remaining JS test
  assertions; point controls (`point-controls.js`) build on this.

- **Template point controls (FP14.civilcraft.51).** `cc_civil::point_controls` is `point-controls.js`'s model: `clean_ctl`
  (the CODE-keyed controls, the alignment control's `src` / `hz` / `vt` / `ho` / `vo`, the super control's `rate` /
  `ref` with `CL` dropped and `0` / a CODE kept), `clean_rates` / `clean_pc` (the rate table sorted, one row per
  station, `|v| ≤ 1`, `|sta| ≤ 1e9`, the `curve` / `hold` transitions, the bad keys / duplicates / empty tables
  dropped), `rate_value_at` (linear, the S curve 3u²−2u³, the hold), `rate_stations`; `Source` (self, an offset alignment
  at the parent station with the range / gone reasons, and any other alignment cut by the section line with the
  polyline crossing found by bisection and the elevation from its profile), `resolve_ctl` (the `src` id to a source; the
  corridor's own id or absent is self; a missing source is `gone`); `Control` (the evaluator behind `makeControl`): the
  alignment control's `hz` / `vt` / `ho` / `vo`, the centreline-side refusal, the `noz` / `gone` / `side` fallbacks, the
  super control's rate at the station × the signed offset from `CL` / an earlier point / `0`, the super elevation winning
  over the alignment's, the `mark` a / s / as; the log per side / region / use / code / type with n, used, nfb, why, fb
  and the rate range; `log_rows`. 2 tests (`apps/civilcraft/civil/tests/point_controls.rs`): the cleaners / rate table
  from the JS test's worked values, and the super elevation / own-alignment control / centreline fallback / log. Open: the
  corridor / template sweep hook (`templates.js` / `corridor.js` `info.controls`), the template editor's marked points and
  the use controls, and the remaining offset-alignment parts (`stationOffsetAt`, `polyline`, `toAlignment`, the project
  install, the spiral kinds).

- **The template control hook (FP14.civilcraft.52).** `templates::eval_template` takes an optional `ControlHook`
  `(q, o, z, pts) → (o?, z?, mark)`: after a slope / delta / vertical point's own position, the hook may place it and the
  point carries its `ctl` mark (a / s / as) in the template's points map; `ControlHook` is the type point-controls.js's
  `makeControl` fits (the corridor's control is built per use and passed there). `templates::clean_use` now keeps the use's
  `ctl` (cleaned by `point_controls::clean_ctl`) in the project file. 2 tests
  (`apps/civilcraft/civil/tests/point_control_hook.rs`): the hook places the lanes template's EOP and marks it, no control
  leaves it at the template's own position, and a use keeps its cleaned controls. Open: the corridor sweep itself (it
  calls `eval_template` with no control yet: the assembly does not carry the project's `pc` / offset alignments) and the
  corridor item's `info.controls` report; the template editor's marked points UI (the `sup` flag is cleaned already).

- **The corridor control hook and `info.controls` (FP14.civilcraft.53).** `corridor::Assembly` now carries the corridor's
  cleaned `pc` (the super-elevation rates) and a `CtlEnv` (the corridor's alignment id, every project alignment with its
  design profile, and the built offset alignments: id, name, parent id). `project::compute_graded` builds that env for each
  corridor (the offset alignments from `state.offsetAlignments` through `clean_offset_alignment` /
  `build_offset_alignment`) and attaches it to the assembly. `corridor::walk_templates_side` resolves each use's `ctl`
  (via `point_controls::clean_ctl` / `resolve_ctl`), builds the side / region / use / section `Sec`, and hands
  `eval_template` a real `ControlHook` that calls `point_controls::Control::eval` (the alignment and super-elevation
  controls, with side as self, offset alignments as offset sources and the other alignments as line sources). The log is
  shared across the whole corridor sweep (a `RefCell<Vec<LogEntry>>` in `corridor_patch`), and the corridor item's
  `info.controls` is `log_rows` of it (sorted; n, used, nfb, why, fb, minRate / maxRate) when any control ran. The
  feature-template sweep and the script corridor ops still pass no env; the offset source of another parent is treated as
  its own parent station. No new test: the shared hook tests and the full suite pass (164). Open: the offset-alignment
  remainder (`stationOffsetAt`, `polyline`, `toAlignment`, `offsetAlignments()` / `offsetDeps()`), the spiral kinds, the
  template editor / corridor UI.

- **The project-level point-control test (FP14.civilcraft.54).** `compute_graded` now gives the corridor assembly the
  project's `state.templates` (JS `project.js` passes `{...asm, regions, templates: templateMap()}`); without it a project
  corridor's template regions named their templates by id but the sweep had no template map. `tests/project_point_controls.rs`
  grades three roads: (1) the own-alignment control hz / vt / ho / vo: the left EOP at station 500 is o 10 / z 99.5 and the
  right side keeps the template's -2 %; (2) an offset alignment of the road as source: hz / vt / ho / vo at 0 and 500
  (o 13 / z 99.68 and o 16 / z 99.59), the row's src oa1 and srcName; (3) the super-elevation table: the left EOP at 300
  is at the template's o 12 with z 100.24, at 900 z 100.72, the right side untouched, the row's minRate -0.06 / maxRate
  0.02. Each checks the section's EOP y / z and the `info.controls` rows (type, n, used, nfb). Open: the feature-template
  sweep's assembly and the script corridor ops still carry no CtlEnv; the offset source of another parent is treated as its
  own parent station.

- **The offset-alignment remainder (FP14.civilcraft.55).** `offset_alignment::polyline(max_seg, max_turn)` (the plan points with
  their own stations: the straight piece's endpoints, chords by the turn and the length on the curved / tapered pieces);
  `to_alignment()` (a constant offset on a line is an exact line; on an arc the exact concentric arc with radius `r ± o`
  and the parent's centre; anything else chords of at most 1/2880 radian of turn with the exact piece lengths);
  `station_offset_at(x, y)` (`to_alignment().station_offset` refined by bisection on `(P(s) − q)·tangent` inside
  `±0.001·length`, then off / parentOff / z / dir / dist / outside); the project install `project_offset_alignment(rec)`
  (built against the parent alignment and design profile; ok, errors, id, name, parent, start, end, length, S0, S1, facts),
  `project_offset_alignments()` (`{rec, oa, parent}` per `state.offsetAlignments` record, oa null when the parent is gone)
  and `project_offset_deps()` (the state list as the memo string). 2 more tests (`tests/offset_alignment.rs`): the polyline,
  the Alignment form (the straight's two points, the exact concentric arc), `pointAt(500)` → `stationOffsetAt` back to
  station 500 / off 0, the point 5 right → off 5 / parentOff 17, the station inverse; the project install's build, list
  and deps. Open: the spiral parent kinds (the Rust `Alignment` has no spiral element), the offset source of another
  parent, the feature-template / script control env.

- **The control env beyond the project corridors (FP14.civilcraft.56).** The feature-template sweep's Assembly carries the
  project's CtlEnv (the corridor's project-level `ctl_alignments` / `ctl_offsets`; empty alignment id so an absent src is
  the feature line's own alignment). The script corridor ops build one too: `grading.gradedSurface`'s corridor items (the
  registry alignment they name with its profile, plus no offsets) and `corridor.patch` (the registry alignment and
  profile). Hence a control with no `src` (self) and a named-alignment source apply in those sweeps as well; offset
  alignments are only in the project sweep. No new tests (the three project-level tests and the full suite pass, 169).

- **The feature-template / script control tests (FP14.civilcraft.57).** `feature_templates::rig` now reads an optional
  `ctl` of the feature template (cleaned with `point_controls::clean_ctl` and put on the template use / end), so a point
  control can apply on a feature line. 2 more tests (`tests/project_point_controls.rs`): a feature line (y 80) whose
  template's EOP is controlled 10 left — the section at 40 has the left EOP at y 90, the L row follows with nfb 0, the
  right side falls back (nfb ≥ 1, the control asks right of the line from a right-side template); and the `corridor.patch`
  script op with a registry surface / alignment / profile and a controlled use — the section at 50 has the left EOP at
  y 10 and `info.controls` has the L row with nfb 0. Open: offset sources only in the project sweep, the spiral parent
  kinds, and the offset source of another parent.

- **The corridor objects in the project model (FP14.civilcraft.58).** `project::compute_graded` grades every corridor that is
  on, in alignment order: the alignment's own (`corridor.on`, id the alignment's id, name `project.corridor`) and then its
  others (`corridors[]` with `on`, id `cr<n>`, name the corridor's or the alignment's), each from its own JSON with the
  project's templates, `pc` and `CtlEnv` (alignment id = the corridor's id). `extra_surfaces::replace_ref_surfaces(label,
  file, items, fn)`: the surfaces whose `ref.file` is the file are dropped (and their `xtins` entries), the callback's
  state changes apply, the items are staged (`stage_extras`) and the whole is one undo step (`push_extra_step`); returns
  the ids added. No new tests (the suite, 171, passes). Open: `ref-bundle.js`'s `refBundle` / `reloadRefBundle` (the
  `referenceAlignment` / `reloadReference` + `replaceRefSurfaces` flow), `corridorEntries()` / `corridorOrder()` target
  ordering, the corridor-object undo commands in the UI, and the corridor UI itself.

- **The reference bundle (FP14.civilcraft.59).** `cc_civil::ref_bundle` is `ref-bundle.js`: `empty_file` (no points, no
  surface TIN, no extra surfaces, no alignments / pads / features / parcels / network / breaklines); `reference_with_bundle`
  (the source's ground / extra surfaces as `ref`-tagged items through `replace_ref_surfaces` in one undo step with the
  alignment copy — `reference_alignment` with the corridor and template bring-along; an empty file takes the source's
  units; returns id / ground / notes / unitsAdopted, or null when the source has no such alignment); `reload_with_bundle`
  (the referenced surfaces replaced by the source's current ground, `reload_reference` in the same step, the ref's file
  updated, the ground flag removed when the source has none now, `changed` / `groundChanged` / `ground`, `notref` /
  `missing`); `ground_sig` (the FNV-style fingerprint of the referenced surfaces' points and faces); `describe_ref` (file /
  at / name / corridor / ground, the corridors on the alignment, the surfaces with role / nPts / nTris, the notes). No new
  tests (suite 171 passes). Open: `corridorEntries()` / `corridorOrder()` (the junction and target ordering of the graded
  corridors), the corridor-object undo UI commands, and the corridor / template editor UI.

- **ref-bundle tests (FP14.civilcraft.60).** `tests/ref_bundle.rs`: `reference_with_bundle` brings the alignment copy and the
  source's ground as a referenced surface (ground_sig non-empty, describe_ref's file / ground / role / notes); after the
  source's ground and profile changed, `reload_with_bundle` replaces the surface, `groundChanged` and `changed` are true,
  the ref's at is updated, and a second reload changes nothing; the refusals (`missing` when the source has no alignment,
  `notref` for an alignment that is not a reference, a null bundle for a missing source); an empty file adopts the
  source's units (`unitsAdopted`); a source that has no ground now drops the ref's ground flag and the referenced
  surfaces on reload. The ref-bundle core and its tests now stand; open remains the corridorEntries / corridorOrder
  ordering and the corridor-object undo UI commands.

- **Corridor entries and their graded order (FP14.civilcraft.61).** `corridor_objects::corridor_entries(state)`: every
  corridor on in alignment order (main then `corridors[]`, with id / key / alignment id / main). `corridor_order(state,
  junctions)`: the depth-first order where a corridor comes after the major road of a junction it is the minor of and after
  the corridors it targets (`targets` entries and every use's `targets` map of kind corridor); a target on the visit stack
  (or itself) is recorded in `loops` with its index. 1 test in `tests/corridor_objects.rs` (a junction + target dependency,
  a two-corridor loop). The corridor-object undo commands in the UI remain open.

- **The corridor-object command (FP14.civilcraft.62).** `studio/ui-egui/src/civilcorridor.rs` (`civil.corridor`): JSON
  `{add:{alignment,name,from,to,end} | remove:{key} | rename:{key,name} | on:{key,on} | range:{key,from,to} |
  move:{key,alignment}}` runs the corridor-objects.js state functions inside `Project::change` (one undo step; the add /
  move ids come from a sequence counter written back to the state's `seq`); a no-change answers an error. Command registered
  in `civilview.rs`'s COMMANDS. No new tests; the UI check compiled this round. Open: the corridor-objects panel (the
  buttons / lists over the command), the corridor / template editor UI.

- **The corridor-object command tests (FP14.civilcraft.63).** Two tests in
  `studio/ui-egui/src/civilcorridor.rs`: `civil.corridor` add (id cr30 from seq, the new corridor starting where the main one
  ends, seq advanced) / rename / on / range (backwards refused) / move (a sub-corridor keeping its id, one undo; the main
  corridor getting a new id with its merge order) / remove; and a no-op rename, `{}` and bad JSON answering errors with the
  seq unchanged. The tests could not be RUN this round: `cargo test -p cc-ui-egui --lib` hit rustc 1.99 SIGSEGV at 8G
  (asking 16G) and then an ICE in cc-io-dwg; they compile in the earlier `cargo check -p cc-ui-egui --tests` (the test
  module is cfg(test)).

- **Pending host verification (FP14.civilcraft.64).** The two `civil.corridor` tests added in FP14.civilcraft.63
  (`studio/ui-egui/src/civilcorridor.rs`) compile in `cargo check -p cc-ui-egui --tests` but have not been RUN, and the fmt /
  UI checks have not passed, on this host: `cargo test -p cc-ui-egui --lib civilcorridor` hits rustc 1.99 SIGSEGV in
  cc-manifold / cc-io-dwg then an ICE in cc-io-markup (`mir_borrowck`), with other builds holding the package cache. Retry on
  a quieter host after `cargo clean -p cc-ui-egui`. No source change this round.

- **The corridor panel data model (FP14.civilcraft.65).** `corridor_objects::corridor_panel(state, junctions)` returns the
  rows the panel lists: every on-corridor from `corridor_objects` (key, name, alignment, main, on, from / to, ref) plus its
  `order` index from `corridor_order` and its `loops` target indices, with the order and loops themselves;
  `corridor_target_options(state, key)` lists the other on-corridors (key / name / alignment / alignmentName) a corridor may
  target. 1 test (`tests/corridor_objects.rs`: rows, the major-before-minor order, the name fallbacks, the target options).
  No new UI panel yet (the model is there for it); the pending cc-ui-egui test run stays recorded as pending.

- **The corridor-objects panel (FP14.civilcraft.66).** `civil.corridor.panel` opens (or `off` closes) the Corridors window in
  `studio/ui-egui/src/civilcorridor.rs` (`corridor_window`, `CivilView::corridor_panel_open`): the rows from
  `corridor_objects::corridor_panel` (main / other, name, key, range, graded order, loop marks) and the target options over
  `corridor_target_options`, with On/Off, Move to another alignment, Remove and Add corridor buttons through
  `civil.corridor`, and the last message on the panel; registered in COMMANDS. `cargo check -p cc-ui-egui --tests` compiled
  cleanly this round; the two `civil.corridor` tests and the UI test run / fmt checks remain pending on this host.

- **The template file model (FP14.civilcraft.67).** `templates::templates_file(list)` writes `{format:
  "cadcraft-corridor-templates", version: 1, templates}` with each template's `source` left out;
  `read_templates_file(obj, units)` reads an untrusted file: a bad format → `notfile`, a newer version → `newer` with the
  version's first 10 characters, the first 200 templates cleaned by `clean_template` and given `source: "file"`, and a
  `dropped` note with the count of templates that did not clean. Constants `TPL_FORMAT`, `TPL_VERSION`, `MAX_TEMPLATES`.
  2 tests (`tests/templates_file.rs`): the round trip, a bad template dropped and counted, the bad format / newer version.
  The template editor / manager UI over it, and the pending cc-ui-egui test run, remain open.

- **The template file applied to the project (FP14.civilcraft.68).** `templates::project_templates_file(state)` writes the
  project's templates through `templates_file`; `apply_templates_file(project, obj, units, label)` reads the file and
  updates the project's templates in one undo step: an id already in the project replaces its template, the others append
  up to MAX_TEMPLATES, the file's `source: "file"` is kept; `{ok, added, replaced, notes}`, and a bad / newer file changes
  nothing (`ok: false` with the notes). 1 more test (`tests/templates_file.rs`). The template editor / manager window over
  this model, the corridor UI's richer editing and the route.js UI entry remain open; the pending cc-ui-egui test run is
  still recorded as pending.

- **The template manager window (FP14.civilcraft.69).** `civil.templates` (open / off / `{apply: file}`) applies a template
  file to the project in one undo step through `apply_templates_file`; `civil.templates.save` writes the project's
  templates as `templates.cctemplates.json` through the save service; `civiltemplates::templates_window` lists the
  project's templates (id, name, kind, source) with a Save file button, over `project_templates_file`. PENDING HOST
  VERIFICATION: the `cargo check -p cc-ui-egui --tests` for this round failed on rustc 1.99 SIGSEGV in cc-engine (retried),
  so the window's compilation and the earlier pending civil.corridor tests/fmt checks still need a quiet host.

- **The best-route dialog model (FP14.civilcraft.70).** `cc_civil::route` gains the model half of `eg-ui.js`'s best-route
  window (0.8 EG.71): `ui_state(saved)` (the `saved('eg71', ...)` defaults overlaid with a saved object), `ui_points(ui)`
  (the `go` precheck: all four finite and the start x / end x not the empty string), `ui_options(ui, vol_per)` (`grade`
  percent → `maxGrade`, `radius` → `minRadius`, `width`, `side` → `sideSlope`, `earth` divided by the unit's volume
  factor → `earthCost`, a positive `cell` else the distance rule, the other engine options at their defaults; the values
  are passed through without clamping as the JS does), `ui_run(ground, ui, unit)` (the `go` result: the status word
  (`eg.rt.needpts` / `eg.rt.fail.<reason>` / `eg.rt.done` with the searched places, cell and unit), the summary rows
  (length with the end-gap note over half a cell, steepest grade in percent, tightest curve or straight, cut / fill
  volumes only when the width is positive), the point table rows, the profile and the point CSV),
  `ui_failure_key`, `ui_profile`, `ui_csv`, `ui_alignment_pis(path, radius)` (the `makeAlignment` PIs: the bend radius
  clamped to what the two legs allow, rounded to 2 decimals; the ends and straight bends 0) and
  `ui_ends_from_tool(pts)` (the `eg-route` tool's finish: the first and last point become the ends rounded to 3
  decimals; fewer than two points refused). 3 tests (`tests/route.rs`: the defaults / overlay, the options and the
  precheck; the run's status, summary, profile, points, CSV and failures; the alignment PIs and the tool ends). The
  best-route window / command over this model remains open. The `cargo check -p cc-ui-egui --tests --locked` after
  `cargo clean -p cc-ui-egui` was attempted this round and hit the host's rustc 1.99 SIGSEGV in cc-civil (RUST_MIN_STACK
  16G), so the UI compile check and the earlier pending UI test runs stay recorded as pending.

- **The best-route window and command (FP14.civilcraft.71).** New `studio/ui-egui/src/civilroute.rs` over the `.70` model:
  `civil.route` (open / off / `{ui:{...}}` overriding only the remembered `eg71` settings / `{run:true}` searching the
  graded surface else the existing ground / `{make:true}` adding an alignment from the route's path through
  `ui_alignment_pis` in one undo step with `next_id("a")` and the `eg.rt.name` / `eg.rt.undo` / `eg.rt.made` words /
  `{pick:true}` closing the dialog and turning on the `eg-route` tool / `{finish:[[x,y],...]}` setting the ends from the
  tool's first and last points through `ui_ends_from_tool` and running / bad JSON and unknown actions refused),
  `civil.route.csv` (the last route's `route.csv` point table through the save service), the remembered settings written
  as `eg71` in the prefs JSON (`prefs_json` / `load_prefs` in `civilmore.rs`), the `Tool::Route` (`eg-route`) tool in
  `civiltools.rs` (toolbar / hint / title keys `eg.rt.*`, click snapping and the draft finish calling
  `civilroute::tool_finish`, back to Select), the `route_window` (the lead note and `eg.rt.noground`, the labelled form
  fields with their JS validation — comma decimal, finite, min..max, `aria-invalid` style — the Pick / Run buttons, the
  status paragraph, the summary grid, the profile chart, the point table, Make an alignment / CSV), and the
  `COMMANDS` registration (`civil.route`, `civil.route.csv`). 4 tests in `civilroute.rs` (the open / set / run / make
  flow with one undo; the failures and the CSV; the tool finish, the one-point refusal and the 3-decimal ends; the prefs
  round trip and the filtered `ui` overlay). PENDING HOST VERIFICATION: `cargo check -p cc-ui-egui` was not run on this
  host; `rustfmt --check` on the touched files is clean; the earlier pending UI test runs stay pending.
- **The template binding check and named values (FP14.civilcraft.72).** `cc_civil::templates` gains `binding_check` (the
  draft's binding report: `{ bound: [{ key, kind, value, uses: [{ code, field }] }], problems }` with `badkey` / `dupkey`
  from the params, `missing` / `kind` from each point's `dx` / `dz` / `slope` / `cut` / `fill` — slope → dx, slope;
  delta → dx, dz; vertical → dz; daylight → cut, fill; ground / wall → dx; the kinds len / slope / ratio — and `unused`
  for a param nothing uses, in the JS order; the example lanes template binds cleanly), `clean_named` (up to 64
  entries → at most 8 named values, `MAX_NAMED_ROWS` 200 rows each, a key matching the param key form, unique, rows
  with a finite `sta0` / `v0` within ±1e5, a stop before its start becomes a point, a missing / bad stop or value takes
  the start value, rows sorted by station, null when nothing usable remains), `named_value_at` (linear ramp inside a
  row, the last stop held between rows, the first start before the first row, a zero-length row steps to its stop
  value) and `named_at` (`{ key: value }` at a station, empty tables skipped); 2 node-oracle tests
  (`apps/civilcraft/civil/tests/templates_named.rs`, from test-civilcraft-roads11.mjs's SU.1941 sections). Open: the
  corridor's `named` table in the project (`cleanCorridor` keeps it only with regions), `namedAt` in the template sweep
  (`walkTemplates` merges named values over the use's own params), the assembly-level `noEnd` (currently only the
  regions' side `noEnd` is read).
- **Corridor named values and assembly noEnd (FP14.civilcraft.73).** `cc_civil::corridor` now wires the `.72` model:
  `Assembly` carries `named`, `no_end_l` / `no_end_r` and the project's `units`; `read_assembly` keeps `clean_named`
  only when the cleaned regions exist (the JS `if (nv && rg)`), reads `noEnd` only for exact `true` sides and takes the
  units from `default_assembly`; `walk_templates_side` merges `named_at(&a.named, sta)` over the use's own params
  (named wins, as `walkTemplates` spreads `{ ...(u.params || {}), ...named }`); `corridor_patch` adds every named row's
  `sta0` / `sta1` inside the range as stations when templates are on; the simple lane / shoulder path stops a `noEnd`
  side at the edge (`edgeEnd`: last point + outward × eps, same z, kind `flat`, eps 0.003 m / 0.01 ft) while the other
  side still casts its daylight; the region side `noEnd` fallback in `walk_templates_side` now uses that same edge point
  with kind `flat` and the unit epsilon (it was the last point with kind `off` at a fixed 0.01); 2 tests
  (`apps/civilcraft/civil/tests/corridor_named.rs` — the named table moving the EOP at 100 / 300 / 400 / 800 on both
  sides and both sides' sections at 200 / 400, the table kept in the state and the regrade after a change; the
  assembly's named cleaning with and without regions, the exact-true noEnd sides, the ft units, and the simple path's
  left edge DL flat at eps with the right daylight still cast). Open: the custom parts path (`A.parts` / `presets`) and
  its `noEnd`, the openings / ties recast that also consults `noEnd`, and the WL.25 corridor targets (`A.targets` /
  `hit`) remain unported.
- **Corridor parts and targets model (FP14.civilcraft.74).** New `cc_civil::corridor_parts` ports corridor.js's parts
  layer: `PART_TYPES`, `MAX_PARTS` 12, `part_code`, `COURSE_KINDS`, `MAX_LAYERS` 8, `TARGET_SIDES` / `TARGET_WHAT` /
  `TARGET_PARTS`, `CORRIDOR_LINES`, `MAX_TARGETS` 8; `default_part` (lane / shoulder / gutter / curb / strip / walk /
  daylight defaults in ft and m), `preset_parts` (urban: lane, lane, gutter, curb, strip, walk, daylight; rural: lane,
  shoulder, daylight), `clean_layers` (thickness > 0 and ≤ 5 m / 16 ft, names cut to 60, unknown kinds `other`),
  `default_layer`, `clean_parts` (untrusted list: known types only, finite numbers within limits else the type's
  default, one daylight moved last, the 12 cap, null when not a list), `clean_sides` (`{L, R}` or null), `nc_of` (the
  first lane's slope on L then R, else the assembly's lane slope), `lane_run_width` (the lane run from the centreline,
  the widest side), `clean_targets` (one target per side / kind / point, a feature `f<n>`, a corridor `a<n>` with a
  known line, an alignment `a<n>` or an offset `oa<n>`), `section_hit` (the first ray crossing of a 3D polyline at
  t > 0, z interpolated along the crossed segment); 2 node-oracle tests (`apps/civilcraft/civil/tests/corridor_parts.rs`
  — the presets and untrusted cleaner of test-civilcraft-assembly.mjs and the layers of test-civilcraft-ifc.mjs, plus
  the defaults, `ncOf`, `laneRunWidth`, targets and `sectionHit`). Open: the parts path in `corridorPatch`
  (`A.parts` / `presetParts('rural')` fallback, `walkSide`), the WL.25 targets there (`A.targets`, `tgOf` / `hitOf`,
  `info.targets`), and the openings / ties recast.
- **Corridor parts path (FP14.civilcraft.75).** `cc_civil::corridor`'s `Assembly` carries `parts` (`clean_sides`), and
  `corridor_patch` runs the custom path when templates are off and a side has parts: `nc = nc_of(A)`, the super plan
  takes `nc` and `lane_run_width(A)`, the per-station slopes start from `nc`, and each side runs `walk_side` over its
  parts (or `preset_parts('rural')` when that side is empty): lanes at `slope + dsl`, the low side's shoulder no
  flatter than its lane, a curb's eps / h / w / drop with TOC / BOC / BC, the LANE / EOP / FL / SH / STRIP / WALK codes
  (repeats get a number), a zero width skipped, the daylight from the day part's `cut` / `fill` else the assembly's,
  and a `noEnd` side flat at the edge (eps out); the `noEnd` flag is taken from the assembly's L / R; `info.lines`
  keeps the base seven and adds a line per other code on each side (CL_L, FL_L, TOC_L, WALK_L …); 3 tests
  (`apps/civilcraft/civil/tests/corridor_parts_path.rs` — the urban / rural hand values from test-civilcraft-assembly.mjs
  down to the 3:1 daylight and line keys; the parts corridor equal to the simple one at every section point; the per-side
  1:1 / 4:1 cut daylights and `noEnd` on a parts side). Open: the WL.25 targets (`A.targets` / `tgOf` / `hitOf` /
  `info.targets` and the parts / simple / template `hit` hooks), the courses under a part (`pt.part` / `pt.layers`,
  `courseQuantities`), the openings / ties recast and their `noEnd`.
- **Corridor WL.25 targets and target lines (FP14.civilcraft.76).** New `cc_civil::target_lines` ports target-lines.js's
  pure part: `seg_of` (10 ft / 3 m, len / 4000), `alignment_line` (the alignment's polyline with the design profile's
  elevation, `$NaN` where none), `offset_line` (the offset alignment's own line and elevation), `target_ids` (the
  unique alignment / offset ids a corridor's targets name). `Assembly.targets` holds the cleaned targets;
  `compute_graded` resolves every target's line from a feature line (flattened via `featureline::flatten_feature`), an
  alignment or an offset alignment, and resolves every template use's `targets` to `u.lines`. `corridor_patch` builds
  the target states (`found` / `of` / `missing` / `noz`, `tg_of` / `tg_hit`) and applies them: the simple path takes
  the EOP width / elevation and the shoulder width / elevation (`laneW`, `eopZ`, the lane slope from the target's
  elevation, the shoulder width and elevation); the parts path passes the four side hits into `walk_side` (the lane
  run's end width / elevation with the lanes re-laid at one slope, the last part with a width's width / elevation); the
  template sweep builds the `hit` hook from the use's `u.lines` (width → the offset, elev → the height if finite);
  `info.targets` reports each target without its line; 4 tests (`apps/civilcraft/civil/tests/corridor_targets.rs` —
  the simple corridor's feature width and alignment elevation targets with their counts and the right side untouched,
  a missing target line as a note keeping the assembly's values, the parts path's EOP / shoulder targets and the
  template use's `EOP` target through `u.lines`, and `seg_of` / `target_ids`). Open: target lines from another graded
  corridor (the graded order and lines), `targetNear` (click the line in the drawing), the courses under a part, the
  openings / ties recast.
- **Corridor pavement courses (FP14.civilcraft.77).** `cc_civil::corridor::CP` now carries `part` / `layers` (the part
  whose courses end at that point and the cleaned courses; serialized on the section's points only when present), set in
  `walk_side` for every non-curb part with `layers`; `corridor_patch` builds `info.courses` in the custom path (each
  part with courses on each side: `side`, `code`, `part`, `layers`, and `edges` — the inner point's and the outer
  point's position at every section that has both codes, when there are at least two); `Info.courses`; new
  `cc_civil::corridor_parts::course_quantities(info)` (per course: `side`, `code`, `part`, `k`, `name`, `material`,
  `course`, `t`, `area` = Σ (w(a)+w(b))/2 × Δsta over the edges, `volume` = area × t, `length` = last − first station);
  1 test (`apps/civilcraft/civil/tests/corridor_courses.rs` — the section points' `part` / `layers` for the two lanes
  and the walk, `info.courses` (6 entries, 21 edges), `courseQuantities` (10 courses; the inner left lane's 12 ft ×
  1000 ft area, its 0.33 ft and 0.5 ft volumes, the walk's 5 ft area / 0.25 ft volume, the length); empty inputs).
  Open: the courses' IFC output (`ifc-civil.js`), the section sample's course drawing (sections.js), the courses on the
  superelevated corridor's held plan width (not separately tested), target lines from another graded corridor,
  `targetNear`, openings / ties recast.
- **Target picking (FP14.civilcraft.78).** `cc_civil::target_lines` gains `seg_dist(pts, px, py)` (the smallest
  distance from a point to a plan polyline; a zero-length segment is its point) and
  `target_near(project, wx, wy, tol, kinds)` (target-lines.js `targetNear`: the nearest feature line — flattened when
  it has more than one point, else a zero-length segment at its point —, alignment (its polyline at π/90) or offset
  alignment (the built line) within `tol`, limited by kinds when given, the first in feature / alignment / offset order
  on a tie, `{ from: { kind, id }, name, what, d }`, none for a non-finite point or a tolerance that is not > 0); 2
  tests (`apps/civilcraft/civil/tests/target_near.rs` — the segment distances and the nearest feature / alignment /
  offset with the kinds filter and the refusals). Open: the click gesture in the UI that calls it (the target picker),
  target lines from another graded corridor, the openings / ties recast.
- **Sun hours core (FP14.civilcraft.79).** New `cc_civil::sunhours` ports `sunhours.js`'s pure core: `Raster`,
  `utc_offset_for` (a numeric / numeric-string offset within ±14 as typed; a named zone is not resolved — no Intl
  lookup here), `sun_samples` (the local day's `stepMin` steps via `drive::sun_position` / `sun_vector`, the
  above-horizon directions with their altitude / azimuth, `hours` and `day`; a bad date is the `bad_date` error),
  `terrain_raster` (the elevation grid from a callback, NaN off the surface), `sample_raster` (bilinear, NaN outside),
  `Prism` / `World` and `make_world` (the masses as counter-clockwise prisms with their bounds and heights, the terrain
  shifted to the local frame, `zmax`), `in_poly`, `hits_prism` (the slab test on the footprint box, the overhead
  vertical ray, the exact footprint-edge crossings with the concave even-odd pairs, clipped to the prism's height) and
  `is_lit` (the prisms, then the terrain marched a cell at a time until above the highest ground); 4 tests
  (`apps/civilcraft/civil/tests/sunhours.rs` — the sun samples oracle for 2026-12-21 at 40 N / −105 / −7 with the typed
  offset refusals, the raster and bilinear sample, the closed-form wall shadow 36 / tan 47° by bisection with the lit
  and shaded wall points, the concave L footprint and the plateau terrain). Open: `sunHours` (the analysis: ground cells,
  masked cells under a mass, wall points per edge / floor, the day loop and the means), `mergeResults`,
  `facadeSummary`, `facadeCsv`, `groundCsv`, the named-zone lookup, `sunhours-run` workers and the solar arrays
  (`solar.js`, `solar-state.js`, `solar-run.js`), the UI panel and 3D mesh.
- **Sun hours analysis (FP14.civilcraft.80).** `cc_civil::sunhours` gains `sun_hours` (the masses' bounds, origin,
  margin / cell / wallStep defaults, the ground grid with cells under a footprint or off the surface masked and the
  rest at ground + 0.01, the wall points every `wallStep` at the middle of each floor, the day loop over `sun_samples`
  adding `sun.hours` to every lit ground cell and to the wall points whose normal faces the sun, the means per day
  with masked cells −1 and the ground max), the `Ground` / `Facade` / `FacadePoint` / `SunResult` types,
  `merge_results` (means weighted by days), `facade_summary` (min / mean / max per mass), `facade_csv` (the
  `facing_deg` from the normal and the `csvCell` quoting / leading-`'` escaping), `ground_csv` (one row per unmasked
  cell, 3 / 2 decimals) and the `no_masses` / `bad_cell` / `too_large` errors; 1 more test in
  `apps/civilcraft/civil/tests/sunhours.rs` (test-civilcraft-massing.mjs's site a day: daylight 9.16, the south wall
  all day, the north 0, the east / west halves, `facadeSummary`, the masked cell under the mass, the shadow to the
  north and the open ground to the south, the max, the two-day season equal to the mean of the single days,
  `merge_results`, the equator equinox, the hill shading the south wall, the CSV headers / row counts and the `=`
  cell escaping, `no_masses`). Open: the named-zone lookup (not ported: `utc_offset_for` takes typed offsets only),
  `sunhours-run` workers, the solar arrays (`solar.js`, `solar-state.js`, `solar-run.js`), the UI panel and 3D mesh.
- **Sun hours worker split (FP14.civilcraft.81).** `cc_civil::sunhours::run_sun_hours` ports `sunhours-run.js`'s pure
  split: the days dealt round-robin to `n = min(workers ?? cores − 1, 4, days.len())` jobs (one day is one job), each
  chunk run through `sun_hours` and the parts combined with `merge_results`; one day or no split runs whole; an error in
  any chunk propagates. The Rust port runs the chunks sequentially (no browser Worker / thread pool here); a test in
  `apps/civilcraft/civil/tests/sunhours.rs` checks a two-way split over three days equals the whole run (every cell, the
  daylight, every wall mean and point), one day as one job, and the `bad_date` error. Open: the named-zone lookup,
  the solar arrays (`solar.js`, `solar-state.js`, `solar-run.js`), the UI panel and 3D mesh.
- **Solar array options model (FP14.civilcraft.82).** New `cc_civil::solar` starts `solar.js` (0.8 EG.15) with its pure
  options layer: `defaults()` (`DEFAULTS`: tilt 25, azimuth null, perRow 12, stack 2, orient portrait, gap 0.02,
  colGap 0.5, clearance 0.6, setback 3, maxSlope 15, maxPile 2, step 0.1, hours 0, maxTables 4000, keepOutMargin 1) and
  `clean_options` (each option bounded, JS `Number` coercion with null / empty text refused, `azimuth` null or 0..360,
  `orient` landscape / portrait, `perRow` / `stack` / `maxTables` rounded, unknown fields dropped); 1 test
  (`apps/civilcraft/civil/tests/solar.rs`). Open: `solar.js`'s `planGround` / `moduleGeometry` / `horizonProfile` /
  `yieldGround` / `tableRows`, `solar-state.js` and `cleanSolarArray` / `cleanSolar`, `solar-run.js`, `pv/*`, the UI
  panel and 3D mesh.
- **PV module table (FP14.civilcraft.83).** New `cc_civil::pv` starts `pv/pv.js`: `starter_module()` (`STARTER_MODULE`,
  the labelled generic ~400 Wp values) and `clean_module(m)` → `{ ok, module, errors }` (the id trimmed and cut to 60,
  the name cut to 120 with the id as its fallback, `starter` truthy, the positive numbers wp / voc / vmp / isc / imp /
  noct / lengthMm / widthMm, a thickness of 30 mm when not positive, the coefficients betaVoc / gammaPmax / alphaIsc /
  betaVmp / iamB0 in range with their defaults — betaVmp falling back to betaVoc — and the `id` / `vmp` / `imp` errors);
  1 test (`apps/civilcraft/civil/tests/pv.rs`). Open: `cleanModules`, the inverter table, the frame / normal / basis /
  roof-face maths, `winterPitch`, `groundLayout`, `modulesCsv` / `parseModulesCsv`.
- **PV inverter and module list (FP14.civilcraft.84).** `cc_civil::pv` gains `starter_inverter()` (`STARTER_INVERTER`,
  the generic 5 kW string inverter values; pv.js has no inverter cleaner) and `clean_modules(list)` (`{ modules, errors }`
  — a row that fails is left out with its error keys, a duplicate id is a `duplicate` error with the row index and id);
  1 more test (`apps/civilcraft/civil/tests/pv.rs`). Open: the frame / normal / basis / roof-face maths, `winterPitch`,
  `groundLayout`, `modulesCsv` / `parseModulesCsv`, `solar.js`, `solar-state.js`, `solar-run.js`.
- **PV site frame and plane geometry (FP14.civilcraft.85).** `cc_civil::pv` gains `Frame` / `frame_of` (the site's
  `north` unit vector when non-zero, else plan north, with `east` its right turn), `bearing(az, site)`,
  `plane_normal(tilt, az, site)`, `tilt_azimuth_of(n, site)` (`{ tilt, azimuth, flat }`, azimuth null when tilt < 0.5°),
  `basis_of(tilt, az, site)` (`{ n, u, v }`, flat = u east / v north) and `basis_of_normal(n, site)` (the basis from an
  exact normal; a horizontal length under 0.0087 gives the flat basis); 1 more test (`tests/pv.rs`). Open: the roof-face
  maths (`roofFaces`, `fitFace`), `winterPitch`, `groundLayout`, `arrayKwp`, the module CSV, `solar.js`,
  `solar-state.js`, `solar-run.js`.
- **PV module CSV and array kWp (FP14.civilcraft.86).** `cc_civil::pv` gains `modules_csv(list)` (pv.js's own `csvCell`:
  a plain number is never prefixed, a formula-like cell gets a leading `'`, quotes doubled, the 15 header columns and
  one row per module), `parse_modules_csv(text)` (BOM and CRLF stripped, quoted cells, the needed header columns or the
  `columns` error, id / name unescaped, the percent columns divided by 100, up to 2000 rows through `clean_modules`)
  and `array_kwp(modules, module)` (count × wp / 1000 rounded to 2 decimals); 1 more test
  (`apps/civilcraft/civil/tests/pv.rs`). Open: the roof-face maths (`roofFaces`, `fitFace`), `winterPitch`,
  `groundLayout`, `solar.js`, `solar-state.js`, `solar-run.js`.
- **Solar array project state (FP14.civilcraft.87).** `cc_civil::solar` gains `clean_solar_array(a, next_id)` and
  `clean_solar(obj, next_id)` (solar-state.js): the untrusted PV array — region `{kind}` parcel / pad (a 40-char ref) or
  poly (up to 2000 finite points at least 3), keep-outs (up to 200 40-char ids), ground eg / fg / auto, site lat / lon
  within range with optional tz (-12..14) and north, the cleaned module (STARTER_MODULE when absent), the cleaned
  options, the summary (count / modules / kwp and an optional kwh), the `sa<n>` id or the caller's id generator and the
  `Solar array` default name; `clean_solar` keeps up to 100 valid arrays as `{ arrays }`, null when none; 1 more test
  (`apps/civilcraft/civil/tests/solar.rs`). Open: `solar-run.js`, `solar.js`'s planner / geometry / horizon / yield /
  tables, `pv.js`'s roof-face maths, `winterPitch`, `groundLayout`, the named-zone lookup.
- **Solar-run helpers (FP14.civilcraft.88).** `cc_civil::solar` gains `region_of(state, a)` (a poly's own points, or a parcel's / pad's corners with 3+ points, else null), `keep_outs_of(state, a)` (the kept pads / parcels' polygons with 3+ points, in order) and `summary_of(plan, y)` (null when the plan is not ok; count / modules / kwp and the rounded `kwh` from a yield result's `res.total.acKwh`); 1 more test (`apps/civilcraft/civil/tests/solar.rs`). Open: `crsSite` and `groundOf` / `planArray` (need the surfaces and the CRS frame), `solar.js`'s planner / geometry / horizon / yield / tables, `pv.js`'s roof-face maths, `winterPitch`, `groundLayout`, the named-zone lookup.
- **PV roof faces (FP14.civilcraft.89).** `cc_civil::pv::roof_faces(tris, site, min_area_m2, max_tilt, angle_tol, offset_tol)` ports `roofFaces`: triangles (9 mm values each) whose upward normal passes the max-tilt cosine are clustered when their normals agree within `angle_tol` and their planes are within `offset_tol` mm; faces under `min_area_m2` (0.5) are dropped, the rest sorted by area and returned as `{ id: F<n>, normal, basis, tilt, azimuth, flat, areaM2, centroid, tris }`; 1 more test (`apps/civilcraft/civil/tests/pv.rs`). Open: `fitFace` / `inUnion`, `winterPitch`, `groundLayout`, `solar.js` planner / geometry / horizon / yield / tables, the named-zone lookup.
- **PV roof module packing (FP14.civilcraft.90).** `cc_civil::pv` gains `in_union` (a point inside any of the 2-D triangles with eps slack) and `fit_face(face, module, orient, setback, gap, max)` (the modules of a size inside a face's triangles at least `setback` mm from every edge: a 3 x 3 sample grid on each module's grown rectangle, the grid tried at 4 x 4 offsets and the most kept; returns modules `{ row, col, c, corners }`, count, rounded kwp, u / v / n, setbackMm, across, along); 1 more test (`apps/civilcraft/civil/tests/pv.rs`). Open: `winterPitch`, `groundLayout`, `solar.js` planner / geometry / horizon / yield / tables, the named-zone lookup.
- **PV winter pitch and ground rows (FP14.civilcraft.91).** `cc_civil::pv` gains `day_of_year`, `pv_sun_position`
  (pv/render/sun.js's NOAA / Spencer sun position: altitude, azimuth, declination, equation of time, unit direction and
  `up`), `solar_to_clock` (the two-step clock hour of a solar time), `winter_pitch(slant_mm, tilt, azimuth, site, hours)`
  (pv.js: the winter-solstice row spacing — the worst of solar noon ± `hours`, the 1° polar `pv.err.polar` refusal,
  `shadowMm` / `heightMm` / `elevation` / `sunAzimuth` / `pitchMm`) and `ground_layout(o, contains)` (rows of tables on
  the ground: a manual `pitchMm` or the winter rule, the module rows with their corners, the optional `contains(x, y)`
  callback, count / kwp / gcr / rule / u / v / n / tilt / azimuth, and the error pass-through); 1 more test
  (`apps/civilcraft/civil/tests/pv.rs`). Open: `solar.js`'s planner (`planGround`, `moduleGeometry`, `horizonProfile`,
  `yieldGround`, `tableRows`, needing `pv-yield` / `pv-shade`), `crsSite` and `groundOf` / `planArray`, the named-zone
  lookup.
- **PV ground planner and table modules (FP14.civilcraft.92).** `cc_civil::solar` gains `plan_ground(input, ground)`
  (solar.js: the tables of PV modules on the terrain — the table across / slant size, the winter-pitch shade rule, the
  frame behind the rows, the 3 x 3 lower-edge sample grid over 4 depths for the least-squares slope and the pile
  height, the outside / keep-out / ground / steep / pile skips, the column and row walk with the row pitch statistics,
  and the output `{ ok, tables, count, modules, kwp, perTable, azimuth, options, module, site, units, pitch, flatPitch,
  sun, size, skipped, notes }` or `{ ok: false, error, tables }`) and `module_geometry(table, plan)` (the modules of
  one table in mm through pv.js `ground_layout` with its lower edge's middle as the origin); 1 more test
  (`apps/civilcraft/civil/tests/solar.rs`). Open: `horizonProfile`, `yieldGround` (needs `pv-yield` / `pv-shade`) and
  `tableRows`, `crsSite` and `groundOf` / `planArray`, the named-zone lookup.
- **PV horizon profile and table rows (FP14.civilcraft.93).** `cc_civil::solar` gains `horizon_profile(ground, at_x, at_y,
  units, radius, step, observer, site)` (solar.js: the highest terrain angle seen from the observer `observer` metres above
  the ground in each 5° of bearing, rays stepped `step` out to `radius` and stopped at the first NaN, empty when the
  observer has no ground; `units` default ft, `radius` 1000, `step` 10, `observer` 1.5) and `table_rows(plan)` (the CSV
  rows: id, one-based column, x, y, z0, pileMax, slopeDeg); 1 more test (`apps/civilcraft/civil/tests/solar.rs`). Open:
  `yieldGround` (needs `pv-yield` / `pv-shade`), `crsSite` and `groundOf` / `planArray`, the named-zone lookup.
- **PV sun, sky and hour light (FP14.civilcraft.94).** `cc_civil::pv` gains the rest of pv-sun.js and the clear-sky
  declarations of daylight-bim-sky.js: `KLEIN_DAYS` / `DAYS_IN_MONTH` / `GSC`, `PvSite` and `pv_site`, `sun_at` (the sun at
  a solar hour in the site's frame, None when down), `daily_extraterrestrial`, `monthly_diffuse_fraction`, `climate_for`,
  `clear_sky` (Hottel with the climate factors and the altitude clamp), `Sky` / `sky_of` (the clear mode with factor /
  climate / altitude or the monthly means), `day_irradiance` (the 24 mid-hour values of each month's representative day,
  the monthly means spread by Collares-Pereira & Rabl and split by Erbs and scaled to the typed day, the sky.range /
  sky.kt problems and the notes) and `poa` (beam with the ASHRAE incidence-angle modifier, isotropic sky and ground);
  1 more test (`apps/civilcraft/civil/tests/pv.rs`). Open: pv-yield.js (`yieldOf`, `DEFAULT_LOSSES`, `cellTemperature`,
  `moduleDc`, `skyYear`, `sunGridOf`), pv-shade.js (`obstructions`, `tableTris`, `samplePoints`, `shadeGrid`,
  `beamLoss`), then `yieldGround`, `crsSite` and `groundOf` / `planArray`, the named-zone lookup.
- **PV year energy (FP14.civilcraft.95).** New `cc_civil::pv_yield` ports pv-yield.js: `DEFAULT_LOSSES` / `default_losses`
  / `losses_of` (the merged loss chain; a null inverter efficiency falls back to the inverter's eta then 0.97),
  `DEFAULT_TAMB`, `cell_temperature` (NOCT), `module_dc`, `sky_year` (the 12 representative days), `sun_grid_of` and
  `yield_of(input, months)` (per array / month / hour: plane-of-array light with the beam shade, cell temperature, DC
  power, the loss chain, hourly AC clipped at the inverter's rating, the monthly energy and shade / beam loss, the
  annual totals / specific yield / performance ratio, the total with its monthly AC and shade loss, the inputs echoed
  and the deduped notes and problems); 1 more test (`apps/civilcraft/civil/tests/pv.rs`). Open: pv-shade.js
  (`obstructions`, `tableTris`, `samplePoints`, `shadeGrid`, `beamLoss`), `solar.js`'s `yieldGround`, `solar-run.js`'s
  `crsSite` / `groundOf` / `planArray`, the named-zone lookup.
- **PV shadows (FP14.civilcraft.96).** New `cc_civil::pv_shade` ports pv-shade.js: `Obstructions` / `obstructions`
  (the triangles, owners and bounds), `table_tris`, `blocked` (the slab test then Möller & Trumbore, the owner skip and
  `tMin`), `sample_points` (perModule × perModule samples per module clamped to 1..4, the stride past `maxModules`, the
  lift), `shade_grid` (the triangles kept above the lowest sample, the beam share at each hour of each month in `Frac`
  with the sun down or behind the plane as null), `frac_json` and `beam_loss` (beam-weighted share lost, optional
  month list); 1 more test (`apps/civilcraft/civil/tests/pv.rs`). Open: `solar.js`'s `yieldGround`, `solar-run.js`'s
  `crsSite` / `groundOf` / `planArray`, the named-zone lookup.
- **PV ground yield (FP14.civilcraft.97).** `cc_civil::solar` gains `yield_ground(plan, o, ground)` (solar.js): refused
  with `solar.err.noarray` when the plan is not ok or has no table; the 12 clear-sky months, every table's modules and
  its scaled triangle obstruction, the array's plane normal, the shade grid (`maxModules` or 400) and its info
  (samples, rays); with `ground`, the horizon profile at the tables' mean centre (`horizonRadius` or 1500) and, when it
  has any bearing, every sun below the horizon's elevation set to full shade; `yield_of` over the one `ground` array
  with the `sky`, `tAmb`, `albedo`, `losses`, `inverter` and `shade` options; returns `{ ok, res, shade: { frac, horizon,
  info }, notes }`; 1 more test (`apps/civilcraft/civil/tests/solar.rs`). Open: `solar-run.js`'s `crsSite`, `groundOf`
  and `planArray`, the named-zone lookup.
- **PV array on the project (FP14.civilcraft.98).** New `cc_civil::solar_run` ports solar-run.js's project side:
  `ground_of(project, a)` (the array's `ground` 'fg' the graded surface, 'eg' the existing, else the graded one when
  there is one), `site_of(a)` (the array's own site else null) and `plan_array(project, a)` (the region through
  `region_of`, the plan through `plan_ground` over the chosen surface, memoised on
  `surfaceDeps | gradeDeps | JSON[region, keep, ground, site, module, options] | JSON(poly) | JSON(keepOuts) | units`
  under `solar:<id>` — the same `Arc` until the ground or an input changes — and the `solar.err.region` refusal);
  shared core: `Project::memo` / `surface_deps` / `grade_deps` are now `pub(crate)`. New
  `cc_io_civil::solar_run::crs_site(project, poly)` (the polygon's mean through the CRS frame to lon / lat rounded to
  5 decimals, null for no CRS / no polygon / an unframeable CRS / a non-finite place); 2 tests in
  `apps/civilcraft/civil/tests/solar_run.rs` (the plan equals `plan_ground` over the existing ground, the memo identity
  and its invalidation by an input and by the ground, the refusal, the polygon region; fg / eg / auto with a pad) and 1
  in `apps/civilcraft/io-civil/tests/solar_run.rs` (longlat, the 5-decimal rounding, the local frame, nulls and the bad
  CRS); 3 tests. Open: the named-zone lookup (Intl), the inverter / string (`pv-string.js`), the solar UI panel
  (`solar-ui.js`) and the 3D panel mesh (`site3d-solar.js`).
- **Named time zones for the sun hours (FP14.civilcraft.99).** `cc_clock::zone_offset_seconds(zone, ms)` (new, shared
  core: the named IANA zone's UTC offset in seconds at an instant through jiff's tz database; None for an unknown zone,
  an unrepresentable instant or on the web). `cc_civil::sunhours::utc_offset_for(date, zone)` now resolves a named
  zone for the date: the date must be `YYYY-MM-DD` (the JS regex), the instant is `Date.UTC(y, m - 1, d, 12)` (years
  0..99 are 1900 + year, months normalize), the offset is taken there through `zone_offset_seconds`, 0 gives 0, an
  offset with seconds (historic local mean time: no `GMT±HH:MM` text in the JS) is refused, else seconds / 3600; 1
  more test in `apps/civilcraft/civil/tests/sunhours.rs` (the Node 26 `Intl` longOffset values: Denver summer / winter,
  Kolkata, Chatham October / July, Adelaide, St. John's, Kiritimati, UTC, Etc/GMT+5, an unknown zone, a bad date, an
  empty zone and 1880 Denver). Open: the inverter / string (`pv-string.js`), the solar UI panel (`solar-ui.js`) and the
  3D panel mesh (`site3d-solar.js`).
- **PV string design (FP14.civilcraft.100).** New `cc_civil::pv_string` ports pv-string.js: `DEFAULT_STRING` /
  `default_string`, `voc_at` / `vmp_at` (the temperature-adjusted Voc / Vmp, βVmp else βVoc), `string_window` (the cold
  Voc and the system / MPPT limits: vocCold / vmpCold / vmpHot rounded to 2 decimals, vLimit, byVoc, byMppt, nMax,
  nMin and the merged options O) and `design_strings` (the early `string.voc` refusal, the window error, the longest
  string that divides the modules evenly inside nMin..nMax else the fewest left over, the `string.mppt.low` error when
  no candidate fits, the Voc / MPPT-max / MPPT-min / current / inputs / DC-AC checks, the `string.window`,
  `string.mppt.low`, `string.mppt.high`, `string.current`, `string.inputs`, `string.uneven`, `string.dcac.high` /
  `string.dcac.low` problems with their req / found, the strings spread over the MPPT inputs, perMppt, kwp / acKw /
  dcac, ok against the error severities, and the options echoed as inputs); 1 more test
  (`apps/civilcraft/civil/tests/pv_string.rs`: the starter module and inverter, the larger-module / 3-inverter case,
  the MPPT-min window error, the over-current module, the single-input and low-ratio cases, and the no-fit refusal).
  Open: the solar UI panel (`solar-ui.js`), the 3D panel mesh (`site3d-solar.js`), `solar-agent.js`, `sunhours-ui.js`.
- **Parking regional tables (FP14.civilcraft.101).** New `cc_civil::parking_regions` ports landscape/parking-regions.js:
  `regions()` (the `uk`, `uk-surrey`, `uk-bucks`, `au` and `eu` reference tables in metres with their sources, the
  `read: false` flag, the accessible stall / count fields, the Surrey / Buckinghamshire extras and the `cited` fields
  read 2026-12-02), `ids()`, `cited_for(id, field)` (the citation `{ source, url, read }` with its optional `note`, else
  null) and `for_units(id, units)` (the sizes scaled to feet when `units == "ft"` and rounded to 3 decimals, `read`,
  `source`, `cited` and `accessibleCount` kept, `units` echoed; null for an unknown id); 1 more test
  (`apps/civilcraft/civil/tests/parking_regions.rs`). Open: `parking.js` (`regionOf`, `defaults`, `accessibleCount`,
  `vanCount`, `layout`, `pickDrains`, `dishGrade`, `sceneItems`, `scheduleRows`, `scheduleCsv`) and `parking-apply.js`.
- **Parking defaults and accessible counts (FP14.civilcraft.102).** New `cc_civil::parking` ports parking.js's defaults and
  parking-tables.js: `tables` (the US / custom reference tables with their notes, sources and `verified: false`),
  `region_ids` (`us`, `custom`, the other regions), `region_of` (the US / custom table or an other region converted to
  feet: the custom accessible block with percent 0 / min 0, the accessible-stall widths rounded to inches, the stall
  sizes and the aisle pairs for every angle, `unread: true`), `defaults(units, opts)` (region / angle from the list
  else 90 / traffic two at 90° else one; stall and parallel widths, aisle one / two, island 6 ft, maxRun 10,
  endIslands, fallPct 1.5, drain spacing 100 ft, setback 0; metric metres rounded to 5 cm), `accessible_count` (ADA 2010
  Table 208.2 through 500, 2 % over 500 to 1000, 20 + 1 per 100 over 1000; custom / unread regions: the merged
  percent and minimum), `van_count` (one in six rounded up) and `poly_area`; 1 more test
  (`apps/civilcraft/civil/tests/parking.rs`). Open: `layout`, `pick_drains`, `dish_grade`, `scene_items`,
  `schedule_rows` / `schedule_csv`, `parking-apply.js`, the parking UI.
- **Parking layout (FP14.civilcraft.103).** `cc_civil::parking::layout(boundary, opts)` ports parking.js's layout: the
  boundary check and lot area, the stall geometry (pitch / depth / shear by angle), the candidate orientations (the
  outline's longest edges, <= 1° apart, or the typed orientation), the four-by-three offset search of place() (double
  bands from the bottom, single-loaded end bands, stall / aisle-cell fits against the outline, holes and setback), the
  rows by band and side, end islands and the maxRun cap, the stall order (band, side, column), the accessible and van
  assignment (nearest the entrance, [space][aisle][space] pairs, one aisle per accessible space, re-counted over the
  remaining stalls, four passes), stalls / accessAisles / aisles / islands in world coordinates, counts, areas,
  perStall, and the checks (access.short / access.width / access.van / access.aisle) and notes (twoway.narrow); 1 more
  test (`apps/civilcraft/civil/tests/parking.rs`: a 100 x 60 ft lot, the metric lot, a 45° lot, an entrance with a
  maxRun cap, nofit / dims / boundary, a fixed orientation, a hole, the two-way note and the uk region). Open:
  `pick_drains`, `dish_grade`, `scene_items`, `schedule_rows` / `schedule_csv`, `parking-apply.js`, the parking UI.
- **Parking drains and dish grading (FP14.civilcraft.104).** `cc_civil::parking` gains `pick_drains(lay, boundary, spacing)`
  (points at both ends and every `spacing / 2` along each aisle centre line, thinned to nothing within `spacing`; the
  boundary's centroid when there are no aisles) and `dish_grade(boundary, drains, zAt, opts)` (the grid at the typed
  step or 3 m / 10 ft, never finer than sqrt(area / maxSpots), clipped to the outline plus the drains; the surface
  `z0 + fallPct/100 · d` with `z0` so its mean over the cells equals the ground's mean, cut / fill on the grid cells,
  the worst edge step with the tolerance 0.3 m / 1 ft, and the nodrain / noground / edgestep / fall.steep / fall.flat
  problems); 1 more test (`apps/civilcraft/civil/tests/parking.rs`: the drain positions on a straight and an angled
  aisle, the centroid fallback, flat and sloped dishes, cut / fill / edge step, the step and tolerance checks, the
  metric default, and the refusals). Open: `scene_items`, `schedule_rows` / `schedule_csv`, `parking-apply.js`, the
  parking UI.
- **Parking scene items and schedule (FP14.civilcraft.105).** `cc_civil::parking` gains `layer_defs` (the six park layers
  with their keys and colours), `scene_items(lay, drains, mm_per_unit)` (stalls as closed polygons on C-PARK-STALL or
  C-PARK-ADA, each access aisle and its three quarter cross lines, the islands, the aisle centre lines, the two
  diagonals of each drain mark at 0.6 units / mmPerUnit, and the V / A labels), `schedule_rows` (stalls, standard,
  accessible, van, accessAisles, islands, aisles, lot with their quantities and areas) and `schedule_csv(lay, units)`
  (every cell quoted, the header `area_<units>2`, null areas empty, 3-decimal areas, trailing newline, ft default); 1
  more test (`apps/civilcraft/civil/tests/parking.rs`). Open: `parking-apply.js`, the parking UI.
- **Parking record cleaners (FP14.civilcraft.106).** New `cc_civil::parking_apply` ports parking-apply.js's record side:
  `MAX_LOTS` (50), `clean_opts(o, units)` (the angle and region from their lists else 90 / us, traffic one / two, the
  six positive sizes <= 1000, the orientation wrapped to 0..180, integer maxRun 0..100 and accessible 0..1000,
  entrance and drains through XY — 200 drains at most —, setback, fallPct 0<..<=20, the boolean grade / paving /
  planting switches, the 80-char species names, unknown keys dropped) and `clean_parking(list, units)` (up to 50
  records with a `pk<digits>` id and at least 3 valid boundary points, the name defaulted to the id, the options
  cleaned, `made` keeping the `l<digits>` grading / paving ids and beds / plants; a non-array empty); 1 more test
  (`apps/civilcraft/civil/tests/parking_apply.rs`). Open: `compute_lot`, `build_lot` and `remove_lot` (they need the
  landscape writers — `clean_grading`, `clean_hardscape` / `hard_defaults`, `species_index` / `search`,
  `street_access`, `empty_landscape` — and the project id counter), the parking UI.
- **Point cloud file types (FP14.civilcraft.107).** New `cc_civil::cloud_types` ports cloud-types.js: `CLOUD_READ` (las,
  laz, xyz, pts, ply, pcd, ptx, e57), `cloud_native()` (the scanner formats rcp / rcs / fls / lgs / tzf / zfs with their
  names), `cloud_accept()` (the `.las,.laz,…` list), `cloud_signature(head)` (LASF → las, ASTM-E57 → e57, ADOCT →
  rcs), `native_cloud(name, head)` (the scanner format by extension else rcs by signature) and `is_cloud_file(name,
  head)` (a readable extension, a scanner format or any signature); 1 more test
  (`apps/civilcraft/civil/tests/cloud_types.rs`). Open: `pointcloud.js` (sniffing, info cards, text columns, loading,
  colouring, plan grid, screen picking, summary), `e57.js`, `point-table.js`, `point-groups.js`, `point-create.js`,
  `design-points.js`.
- **Point groups model (FP14.civilcraft.108).** New `cc_civil::point_groups` ports the pure part of point-groups.js:
  `MAX_GROUPS` (500), `parse_ranges` / `ranges_text` ("1-100, 205", the error token, 15-digit numbers, the 5000 cap),
  `clean_rules` (code / raw / numbers kept only when every range parses / source any-survey-design / zMin-zMax), 
  `clean_group` (a `pg<digits>` id or null, the 120-char trimmed name or the catalog default `pg.name.default`, show
  unless false, deduped 40-char include / exclude lists), `clean_groups` (no duplicate ids, up to 500), `has_rules`,
  `is_design` / `point_source`, `matcher` (exclude wins, then include, then the code / raw wildcards case-blind, the
  source, the whole-number ranges, the z bounds, the caches kept per description), `by_number` (numeric, else the
  numeric locale order), `members`, `member_names` and `group_count`; 1 more test
  (`apps/civilcraft/civil/tests/point_groups.rs`: the ranges and texts, the rule and group cleaners, the 14 matching
  groups over a mixed table, the numeric names). Open: `add_group` / `update_group` / `delete_group` / `rename_group` /
  `bulk_edit` / `report_rows` / `report_csv` / `pnezd_csv` / `visible_table` (need the project model and points.js
  writePoints), `design-points.js`.
- **Point group editing and reports (FP14.civilcraft.109).** `cc_civil::point_groups` gains the project side of
  point-groups.js: `add_group` (`pg<n>` from the project counter, the name defaulted to `pg.name` with count + 1, one
  undo step), `update_group` (the patch merged over the group, rules merged key by key, cleaned and written back;
  null for an unknown id), `rename_group`, `delete_group` (the `pointGroups` key goes with the last group), `bulk_edit`
  (the members by the matcher; desc set / find-replace / prefix / suffix then control chars blanked, trimmed, cut to
  200; dz on points with a finite elevation; one undo step, none when nothing changes; `pg.err.gone` / `pg.err.dz`),
  `report_rows` (point-number order, z null when none, source), `report_csv` (the `pg.c.*` header, dec decimals,
  formula-guarded n and d, CRLF lines) and `pnezd_csv` (points.js writePoints). Shared core: `points::write_points`
  now follows the 0.14 writePoints (formula guard unless a plain number, quotes on quote / comma / CR / LF). 1 more
  test (`apps/civilcraft/civil/tests/point_groups.rs`: the report oracle, add / update / rename / delete, the bulk edit
  with its undo step, errors and the no-op). Open: `visible_table` (needs PointTable), `pointcloud.js`, `e57.js`,
  `point-table.js`, `point-create.js`, `design-points.js`, their UI.
- **Design points (FP14.civilcraft.110).** New `cc_civil::design_points` ports design-points.js: `design_blk`, `is_design`,
  `source_of`, `number_of` (the JS decimal literal after trimming and dropping commas), `clean_range` (whole numbers
  1 <= from <= to < 1e12, an empty `to` open), `next_number` (after the highest number used inside the range, else the
  range start; skipping names in use; past the end the lowest free number inside the range; otherwise the survey
  rule from the highest whole number outside the range), `check_design_point` (coordinates finite and under 1e9, z
  under 1e6 or none, the 200-char description with controls blanked and trimmed, the 40-char number / `pt.edit.n.taken`,
  the errors and the first message in the JS order, the `{ src: 'design' }` blk), `add_design_point` (the project's
  design range, one undo step, `dp.undo.add`), `design_points` (in table order) and `set_source` (design / survey in
  one undo step; a block point's blk with a name or second reading is kept when unmaking, any other blk dropped); 1
  more test (`apps/civilcraft/civil/tests/design_points.rs`). Open: `visible_table` (needs PointTable), `pointcloud.js`,
  `e57.js`, `point-table.js`, `point-create.js`, their UI.
- **Point cloud model and colouring (FP14.civilcraft.111).** New `cc_civil::pointcloud` ports pointcloud.js's model and
  presentation half: `limits`, `sniff_cloud` (LASF, ASTM-E57, ply + LF/CR, the PCD headers, then the extensions),
  `native_error` and `native_card` (the scanner formats' refusal and card), `text_columns` (7+ x y z i r g b, 6 x y z
  r g b, 4+ x y z i), `class_colors` and `class_name` (the ASPRS classes 0..18), `Cloud` (positions relative to the
  origin, bounds, optional rgb / intensity / classes, class counts, read), `colorize` (rgb, single, class, the 2..98 %
  intensity stretch, the 1..99 % height ramp; a missing mode falls back to height), `color_modes`, `slice_of`,
  `point_at`, `nearest_on_screen` and `cloud_summary`, plus `numbers`; 1 more test
  (`apps/civilcraft/civil/tests/pointcloud.rs`: sniffing, cards, columns, colours and names, the four colourings and
  their fallbacks, the modes, slices, points, screen picking, summary and numbers). Open: `pointcloud.js`'s parsers and
  loaders (LAS / LAZ / PLY / PCD / PTX / text), `e57.js`, `point-table.js`, `visible_table`, `point-create.js`, the UI.
- **Create points from survey arithmetic (FP14.civilcraft.112).** New `cc_civil::point_create` ports point-create.js:
  `PARALLEL` / `TANGENT` / `MAX_ROWS`, `polar`, `turned` (right unless `left`), `bearing_bearing` (parallel under 1e-9,
  the signed a / b), `distance_distance` (left / right answers, one with `tangent`, same / apart / inside), 
  `bearing_distance` (nearer first, `tangent`, `miss`), `slope_z`, `station_offset_point` (station-offset.js `pointAt`
  over the alignment: ok / line / number / range, the offset perpendicular to the tangent), `at_interval` (stations
  from + k × step without a running sum, the last at to exactly, `zAt`, the count cap 5000), `between` (count equal
  parts or spacing from a with the short gap at b; z interpolated when both have one; same / step / short / count /
  many), `number_for` (consecutive numbers from `next_number`, skipping names in use) and `add_points` (each row
  checked by `check_design_point`, all appended in ONE undo step; the single / many undo labels or the caller's).
  es-MX catalog: the authored translations of `cp.err.none`, `cp.undo.one` and `cp.undo.many` (the 0.14.0 es-MX draft
  has no `cp.*` keys at all). 1 more test (`apps/civilcraft/civil/tests/point_create.rs`). Open: `visible_table` (needs
  PointTable), `point-table.js`, `pointcloud.js`'s parsers and loaders, `e57.js`, `point-create-ui.js`, their UI.
- **Point table and visible point groups (FP14.civilcraft.113).** New `cc_civil::point_table` ports point-table.js's
  observable API over the project's points: `BLOCK` (4096) / `MAX_BLOCK` (8192), `PointTable::from_points`, `get`, `at`
  (`Math.trunc(i) || 0`, negative from the end), `x` / `y` / `z` / `name` / `desc`, `count_with_z`, `names` /
  `name_set` (first-seen order), `index_of_name`, `where_name` / `indexes_where_name`, `to_array`, `rows` (the project
  file's `[n, x, y, z, d(, blk)]`), `block_count` / `block_range` / `block_rows_json` (compact JSON text, JS number
  text, non-finite z null, a truthy blk appended) / `block_rows_pretty` (the file's one-space pretty rows, a blk row
  shifted two spaces with `fix`), `append`, `set_row`, `remove_at` (the removed rows as a table of their own, version
  1), `insert_at` (the inverse; past-the-end appends), `truncate`, `set_xy` and `get_xy`, each edit one version step.
  `point_groups::visible_table` with the new table type: while a group is hidden its matches leave the table (no
  hidden group → every point). 1 more test (`apps/civilcraft/civil/tests/point_table.rs`: the views, rows, block JSON
  and pretty rows against the Node oracle, the edit sequence, the two-block table and `visible_table`). Open:
  point-table.js's typed-array blocks, `BlockWriter` / `pointBlocks` / `transferList` Worker transfer and the
  `freeze` / `thaw` autosave hooks are page-Worker storage mechanics (the blocks here are BLOCK-row slices);
  `pointcloud.js`'s parsers and loaders, `e57.js`, the point UIs.
- **E57 scans (FP14.civilcraft.114).** New `cc_civil::e57` ports e57.js's pure half: `E57_MAX_POINTS` (6e6), `parse_xml` / `XmlNode`
  (elements, both attribute quotes, the five entities, comments, CDATA, processing instructions), `e57_contents` (the
  scans with their fields / pose, the picture count, the coordinate metadata; null without `e57Root`), `e57_detail` (the
  field kinds f32 / f64 / int with the bit width from the min / max, ScaledInteger scale and offset, the pose, the
  colour and intensity limits, the pictures with their representation, mime, size, blob offset and length, focal and
  pixel sizes; `unsupported` for an unknown field type) and the native in-process reader `decode_e57_native`: the 1024
  byte pages with the 1020-byte payload mapping, the file header checks (signature, major version, page size, a file
  cut off as `bad`), the points section header and the CompressedVector data packets (index packets skipped, the
  streams carried across packets, Float / Integer / ScaledInteger bit-packed codecs, Cartesian and spherical
  positions, the invalid state, the quaternion pose and translation, the 256-step colour and intensity stretches
  from the limits or the field range), the budget thinning (rate, accumulator), the pictures (the blob header, the
  JPEG / PNG check, their bytes), the notes (scans, invalid, images, intensity) and the `E57Read` answer with
  `to_json`. 1 more test (`apps/civilcraft/civil/tests/e57.rs`: parseXml, e57Contents and e57Detail over two XML
  sections against the Node oracle, the unknown-field refusal, and the reader over E57 files built in the test —
  Cartesian + rgb + invalid + a pose + a JPEG blob, spherical + a 7-bit integer intensity, the budget thinning, the
  report and the error codes against the Node oracle). Open: the web-e57 fallback and the page Worker of `readE57`
  (browser-only), `pointcloud.js`'s parsers and loaders (LAS / LAZ / PLY / PCD / PTX / text), the point UIs.
- **Point cloud header parsers (FP14.civilcraft.115).** `cc_civil::pointcloud` gains pointcloud.js's `textInfo`, `plyInfo`
  and `pcdInfo`: `plain_info` (the common "unknown until read" info object, the `las.crs.none` note), `us_num` (the
  `toLocaleString('en-US')` grouping the notes fill with `count`), `text_info` (the 65536-byte text head decoded UTF-8,
  the PTS count line, the rows of at least three finite numbers, the most common column count and its `text_columns`,
  the count from the declaration or the byte-rate estimate, the 400 MB limit and the empty-file error), `ply_info` (the
  latin1 head up to 1 MB, the `end_header[ \t]*\r?\n` end, the format, the elements and their properties with the
  list count / value types, the vertex element's x / y / z, the red / r / diffuse_ colour sets and the intensity
  names, the start offset, the faces note `pc.ply.faces` (plural) and the `pc.ply.bad` / `pc.ply.type` /
  `pc.ply.no_vertex` errors) and `pcd_info` (the latin1 head up to 256 KB, the header keys up to DATA, the FIELDS /
  SIZE / TYPE / COUNT arrays validated, WIDTH x HEIGHT or POINTS, the ascii / binary encoding with
  `binary_compressed` refused, the record stride and offsets and columns, the xyz / rgb / rgba / r g b / intensity /
  i columns, the view names and the viewpoint note); 1 more test
  (`apps/civilcraft/civil/tests/pointcloud_info.rs`: 21 header and error cases against the Node oracle). Open:
  pointcloud.js's scan loaders (text, PLY, PCD, PTX, the Keeper / Bounds and the 4 MB byte reader), the LAS / LAZ
  reader (las.js), the web-e57 fallback, the point UIs.
- **Point cloud loading core (FP14.civilcraft.116).** `cc_civil::pointcloud` gains the loading half of pointcloud.js:
  `Keeper` (`new` with the floored cap and the rate at most 1, `want` with the accumulator, `halve` keeping every
  other point at half the rate, `put` storing rgb as 16-bit / intensity as float32 / class as 8-bit with the JS
  ToUint16 / ToUint8 rules), `Bounds`, `clamp16`, `intensities` (whole numbers 0..65535 kept, others stretched),
  `ptx_info` (the 10-line header shapes, columns x rows or the byte rate, the column count, meters, `pc.ptx.bad`),
  `scan_text` (the PTS count line, the skipped lines note `pc.text.skipped`, the colour columns only when the row is
  long enough), `CloudRead` (with `to_cloud`) and `finish` (the floored origin, the float32 positions relative to it,
  the 8-bit colours with the 16-bit shift by 8, the all-zero `pc.no_color` note, the 0..65535 intensities, the
  classes, the bounds, the units with `zUnit` falling back to `unit`, the short-read note on LAS / LAZ); 1 more test
  (`apps/civilcraft/civil/tests/pointcloud_load.rs`: the keeper trace and halving from the Node oracle, the bounds,
  clamp16, the intensity stretch, ptxInfo (valid, no rows, two bad heads), scanText and finish against the oracle).
  Note: compiling `cc-civil` now needs `RUST_MIN_STACK=1073741824` (the 512 MB rustc stack crashed in LLVM's dwarf
  emission). Open: the PLY / PCD / PTX scan loaders, the LAS / LAZ reader, `loadCloud`'s budget clamp, the web-e57
  fallback, the point UIs.
- **Point cloud PLY and PCD scan loaders (FP14.civilcraft.117).** `cc_civil::pointcloud_scan` ports `scanPly` and `scanPcd`
  with a byte cursor over the file bytes: `scan_ply` (ascii: the elements before the vertices stepped over by line
  count, each row parsed by column with list properties stepped over, stopping past the vertex count; binary: elements
  before the vertices stepped over (fixed stride skip or record reader), the fixed-stride vertex fast path or the
  general record reader, little / big endian numeric reads of the PLY types, the float colours ×255 or integer
  colours, the intensity column; `pc.nan` for points without a position, `pc.read_short` for a short ascii list or
  a binary file ending mid-record — the binary path returns at once with the note and no `pc.nan`) and `scan_pcd`
  (ascii: rows split on whitespace / comma / semicolon, a short non-blank row is a bad point, the packed colour as
  a float's bits (TYPE F) or a whole number's ToUint32, or the r g b columns, the intensity column; binary: the
  stride, the per-field offsets and views, the packed colour read as a uint32 whatever TYPE says, the cut-off
  `pc.read_short` note; `pc.nan`). Shared change: `pointcloud.rs` was split into four modules — `pointcloud` (the
  core, re-exporting everything so `cc_civil::pointcloud::*` paths are unchanged), `pointcloud_info` (textInfo /
  plyInfo / pcdInfo), `pointcloud_load` (Keeper / Bounds / ptxInfo / scanText / finish) and `pointcloud_scan` —
  because rustc's codegen stack overflowed on the single growing module; with the split `RUST_MIN_STACK=1073741824`
  compiles again. 1 more test (`apps/civilcraft/civil/tests/pointcloud_scan.rs`: nine PLY and PCD fixtures — ascii,
  binary little / big endian, elements before the vertices, a cut-off PLY, bad coordinates, short rows, the packed
  colour, a truncated binary PCD and r g b — against the Node oracle, plus the four pointcloud test targets re-run).
  Open: `scanPtx` / `scanLas` and the LAS / LAZ reader, `loadCloud`'s budget clamp and CloudRead assembly, the
  point-table Worker mechanics, the web-e57 fallback, the point UIs.
- **PTX scan and the cloud load (FP14.civilcraft.118).** `pointcloud_scan::scan_ptx` ports `scanPtx`: each scan is a
  10-line header (1, 1, 3, 3, 3, 3, 4, 4, 4, 4 values; the columns x rows count and the 4 × 4 transform from
  head[6..10]); a 0-row scan lets the next header follow at once; each row is 'x y z [intensity [r g b]]' and the point
  is p · M (the rows are the scanner's axes, the last row its position); a zero row is missing (`pc.ptx.missing`), a
  line with fewer than three numbers is skipped (`pc.text.skipped`), more than one scan is `pc.ptx.scans`, a broken or
  unfinished header stops the read (`pc.ptx.stopped`, the next scan's number); the colours are clamped 16-bit and the
  intensity column is the keeper's 0..65535 stretch. `pointcloud_load::load_cloud` ports `loadCloud`: the budget
  clamped to 1000..LIMITS.budget (20,000,000, floored), the keep rate budget / count (1 with no count), the keeper with
  the info's colour / intensity / class flags, the bounds, the notes starting from the info's, the scan by kind
  (text / PLY / PCD / PTX), the `pc.empty` error when nothing is kept, and `finish`. 1 more test
  (`apps/civilcraft/civil/tests/pointcloud_ptx.rs`: a PTX scan with the transform, a missing row, a skipped line, a
  3-column row; two scans with a broken third header; a 7-column text cloud; the 1200-row budget clamp to 1000 kept
  points with the first and last positions; the `pc.empty` error and the unported LAS / E57 errors — against the Node
  oracle). Open: `scanLas` and the LAS / LAZ reader (las.js), the E57 loader (loadE57), the point-table Worker
  mechanics, the point UIs.
- **LAS / LAZ cloud info and load (FP14.civilcraft.119).** New `cc_io_civil::cloud_las` (the bridge lives in io-civil so the
  tree keeps one LAS reader, `io_civil::las`, and the dependency stays io-civil → cc-civil): `color_at` (the point
  formats carrying RGB and their record offsets: 2→20, 3/5→28, 7/8/10→30); `las_info` (`lasInfo`: the 2000 MB limit
  with `pc.too_big`, the 1024 MB LAZ limit with `pc.laz_too_big`, the header read leniently, kind `las` / `laz`, the
  count (compressed: point count; raw: available), the bounds, the format and version, `color` from the format,
  intensity and classes always true, `crs`, `code`, `crsNote`, `unit` (a degree system leaves it null and adds the
  `pc.degrees` note), `zUnit` (the header's, else the unit), the notes, the header JSON as `las` and `columns` null);
  `scan_las` (`scanLas` on `las::scan_records`: pointcloud.js's `recordDecoder` — scaled int32 x y z, class at byte 16
  for formats 6+ or byte 15 & 31, intensity uint16 at 12, RGB uint16 at the format's offset when the record is long
  enough, the class counts and the bounds for every point, the keeper's keep rate) and `load_cloud_any` (`loadCloud`
  for every kind: the budget clamp 1000..20,000,000, the keeper flags, the class counts, `pc.empty`, `finish` for
  LAS / LAZ; the other kinds delegate to `cc_civil::pointcloud::load_cloud`). 1 more test
  (`apps/civilcraft/io-civil/tests/cloud_las.rs`: a LAS 1.2 point-format-3 file built in the test with scale / offset,
  three points (one class 2 / intensity 100 / 16-bit colours 1000 2000 3000, one class 6, one class 9), the info
  object compared with the Node oracle field by field, the whole load (origin [99, 200, 0], the float32 offsets, the
  colours shifted by 8, the intensities, the classes, the class counts), and the unported E57 refusal). Open: a LAZ
  (compressed) fixture test — the decoder is `io_civil::las`'s (the laz crate), unchanged here; `loadE57`; the
  point-table Worker mechanics; the point UIs.
- **E57 cloud load (FP14.civilcraft.120).** New `cc_io_civil::cloud_e57` ports pointcloud.js `loadE57` in-process: `e57_note_key`
  (`E57_NOTES`: scans → `pc.e57.scans`, invalid → `pc.e57.invalid`, images → `pc.e57.images`, intensity →
  `pc.e57.intensity`), `load_e57` (`decode_e57_native` over the file bytes; the keeper filled with the kept points at
  rate 1 and its colour / intensity flags; the bounds taken from the reader's own min / max; the info object updated
  — count = points read, estimate false, color / intensity flags, `e57: { scans, images }`; the reader's notes mapped
  to the catalog words with the n / count fills; a `coordinateMetadata` WKT named through `crate::crs::crs_from_prj`
  — crs, code, crsNote after the catalog load — or the `pc.e57.crs` note when it is not recognized; `finish` with the
  reader's count as read, so a short read or an invalid point shows the `pc.read_short` style notes from the reader)
  and the failure messages: `too_many`, `empty` (`pc.empty`, the name filled), `load` (`pc.e57.load`; an unsupported
  field type is reported as `load` with the detail `web-e57 is not mapped`, the fallback this build does not carry —
  inferred from the JS's no-mapping path) and anything else `pc.e57.bad`, each with name, detail, count and the
  6,000,000-point cap. `cloud_las::load_cloud_any` now sends the e57 kind here (the budget clamped first). 1 more test
  (`apps/civilcraft/io-civil/tests/cloud_e57.rs`: a .e57 with Cartesian doubles, rgb, an invalid point, a float
  intensity, a pose and a picture; a spherical .e57 with a 7-bit integer intensity; a bad file, an empty file and an
  unknown field type; a coordinateMetadata PROJCS WKT naming EPSG:2277 (code / CRS / name, no note) and an
  unrecognized LOCAL_CS WKT (`pc.e57.crs`) — the first two against the Node oracle via `loadCloud` with the `e57` lib
  option). Open: the browser Worker and the web-e57 fallback of `readE57` (page-side), a compressed LAZ fixture
  test, the point-table Worker mechanics, the point UIs.
- **Compressed LAZ fixture test (FP14.civilcraft.121).** `apps/civilcraft/io-civil/tests/cloud_laz.rs` covers the
  compressed path with a LAZ 1.2 point-format-3 file built in the test (no binary fixture in the tree): the LAS header
  with the compressed format bit (0x80 | 3), one `laszip encoded` VLR (22204) carrying the `LazVlr` record
  (`LazVlrBuilder::new([Point10, GpsTime, RGB12])` + `write_to`), then the points compressed by `laz::compress_buffer`
  into the same buffer positioned at `offset_to_points` so the chunk-table offset it records is the file offset the
  decompressor seeks to (compressing into an empty buffer first fails `las.bad.laz_open` — noted for future fixtures).
  Checks: `las_info` (kind `laz`, the compressed header's count, `compressed: true`, format 3, record length 34,
  version 1.2) and `load_cloud_any` (three records decoded through `las::scan_records`: the same points as the raw
  file — origin [99, 200, 0], the float32 offsets, colours shifted by 8, intensities, classes, class counts, no
  `stopped` note). Open: the page-side Worker and web-e57 fallback of `readE57`, the point-table Worker mechanics, the
  point UIs.
- **Point table Worker blocks (FP14.civilcraft.122).** `cc_civil::point_table` gains point-table.js's Worker side: `Block` (n;
  x, y, z with z NaN for no elevation; d codes into the writer's dict; the names joined in nj with their UTF-16 offsets
  no; the block references bk as (row, value) pairs), `Parts` (`{ dict, blocks, count }`; `transfer_lengths` — the
  byte lengths of the buffers `transferList` hands to `postMessage`, x / y / z 8 bytes a row, d 4, no 4 a row plus
  one; `to_json` with z NaN as null and bk flat), `BlockWriter` (`new`, `add(x, y, z, name, desc, blk)` closing a
  block at BLOCK rows, `close`, `done`), `point_blocks` (`pointBlocks(cols)`: count, x, y, z, names and descs as
  arrays or NUL-joined strings, blk as flat pairs — a blank desc is dict entry "", as in the JS) and
  `PointTable::from_parts` (`PointTable.fromParts`: name = nj[no[k]..no[k+1]] by UTF-16 offsets, desc = dict[d[k]], z
  NaN → none, blk by the row index). 1 more test (`apps/civilcraft/civil/tests/point_table_parts.rs`: five rows with
  the dict, offsets, blk pairs, transfer lengths [40,40,40,20,24], fromParts rows / names / descs / z / get /
  indexOfName; the NUL-joined columns; a BlockWriter of three rows; 4100 rows → blocks of 4096 + 4 with the second
  block's nj 4096409740984099 and no [0,4,8,12,16], transfer lengths of 10 buffers, fromParts names 0..4099). Open:
  `freeze` / `thaw` (the autosave's held blocks — page-side snapshots; the Rust table clones), the page-side Worker and
  web-e57 fallback, the point UIs.
- **Point table freeze / thaw (FP14.civilcraft.123).** `PointTable::freeze()` returns the autosave's token — a copy of the
  table as it is now (the JS marks its blocks frozen so an edit copies the block it changes); edits after a freeze —
  append, set_row, remove_at, truncate — leave the token's rows, block JSON and version untouched, and a second freeze
  takes the table as it then is. `thaw(token)` is kept for the API shape and documented: the JS marks its blocks
  mutable again (its token shares them and is no longer a snapshot); here a token is a copy and stays as it was. 1 more
  test (the second in `apps/civilcraft/civil/tests/point_table.rs`). Open: the page-side Worker and web-e57 fallback of
  `readE57`; the point UIs.
- **Railway settings, standards and clearance envelope (FP14.civilcraft.124, C10 start).** Three new modules:
  `cc_civil::rail_standard` (rail-standard.js: `standards` — the `STANDARDS` document names for none / eu, EN 13803,
  13232, 15273, 13848 with their limit keys, no numbers from any standard; `CITE_KEYS`, `clean_std`, `clean_cites` —
  the string clauses trimmed and cut to 120 — and `cite_of`); `cc_civil::rail_clearance` (rail-clearance.js's pure
  half: `outlines` — the placeholder box and shaped sections in metres; `clean_clearance`, `outline_of`,
  `envelope_on` — the section tilted with the cant (hR − hL over the base, about the low rail) and widened on a
  curve by the published throw (b² / 8R inward, (L² − b²) / 8R outward, the side by the sign of the curvature) — and
  `envelope_edges`, the two plan edges); `cc_civil::rail` (rail.js's settings: `gauges`, `rail_profiles`,
  `sleepers`, `pivots`, `MAX_TRACKS`, `more_limits`, `rail_defaults` for ft and m, `clean_rail` with every range bound
  and the optional clearance, `base_of`, `kmh`, `to_m`, `mm_to`, `equilibrium_cant` E = G·v² / (g·R), `ramp_shape`
  (bloss / helmert / sinehalf / sine, else linear), `ramp_peak`, `shape_of`, `cant_type`). 1 more test
  (`apps/civilcraft/civil/tests/rail_settings.rs`: the two default objects, three cleanRail cases, baseOf / kmh / toM /
  mmTo, five equilibriumCant values, the ramp shapes, the constants, the standards and clause cleaning, the outlines
  and cleanClearance cases, four envelopeOn cases (box, 80 mm cant, the shaped outline on a 500 m curve, a negative
  cant with kappa −0.002) and envelopeEdges — against the reference JS imported directly in Node). Open: rail.js's
  `cantPlan` / `cantAt` (the alignment's railway transitions `pi.tr` and applied cant), `trackShape` /
  `trackQuantities` / `railSceneItems`, rail-clearance's `sweep` / `check` / `clearanceSceneItems` /
  `otherTrackObstacles`, rail-checks.js, rail-turnouts.js, rail-ui.js.
- **Railway track section, quantities and plan items (FP14.civilcraft.125).** `cc_civil::rail` gains rail.js's geometry over
  the settings: `track_shape(rail, hL, hR, units)` (`trackShape`: the rails' heads at hL / hR ± base / 2 from each
  track's centre, the sleeper parallel below, the slope across the track, the ballast top with its crib line, shoulder
  and slope down to the sub-ballast (z0 from the deepest low rail, crown at 0), the sub-ballast with its cess and
  depth, the ballast / sub-ballast polygons and shoelace areas, one to three tracks); `track_quantities(sections, rail)`
  (`trackQuantities`: the corridor sections' average end areas for the ballast and the sub-ballast, each track's
  length and its two rails' lengths along the track line (rotated sections give more than the stations' span),
  sleepers every spacing, their volume and the ballast displaced at the crib); `rail_scene_items(items)`
  (`railSceneItems`: the C-RAIL-TRAK rails and, with more than one track, the C-RAIL-CNTR centres; items with fewer
  than two sections skipped). 1 more test (`apps/civilcraft/civil/tests/rail_track.rs`: four trackShape cases (the m
  default, two tracks with 80 mm cant, three tracks with −60 mm cant on 115RE and a 12 mm pad, the ft default with a
  152 mm cant) compared whole with the reference JS, five trackQuantities cases (straight, two tracks, moved centres
  with rotated sections, one section, none) and two railSceneItems cases). Open: rail.js `cantPlan` / `cantAt` (need the
  alignment's railway transitions `pi.tr` and applied cant `pi.cant`, which the Rust alignment model does not carry
  yet), the rail-clearance `sweep` / `check` / `clearanceSceneItems` / `otherTrackObstacles`, `rail-checks.js`,
  `rail-turnouts.js`, `rail-ui.js`.
- **Railway track geometry checks (FP14.civilcraft.127).** New `cc_civil::rail_checks` is rail-checks.js: `check_limits(units)`
  (`CHECK_LIMITS`, the placeholders for metres / feet), `curvature_at(al, sta)` (the signed 1/R: 0 on a straight,
  ±1/R on an arc; the 0.5 Rust alignment has no spirals), `track_checks(al, prof, rail, speed, units, id, name, plan)`
  (`trackChecks`: the rail limits over the check placeholders; the curvature records; the least horizontal radius
  `rail.horiz.radius`; each arc's length against the line-speed need (v × elementTime) `rail.horiz.arc`; the straight
  between two curves `rail.horiz.straight`; the rate of change of cant deficiency over each transition
  `rail.cant.defrate`; the profile's grades in mm/m `rail.vert.grade`; each vertical curve's radius `L / |g2 − g1|`
  against `vRadius·V²` `rail.vert.radius`, its length `rail.vert.length`, and the note `rail.vert.ontransition` when a
  cant ramp lies under it; the note `rail.vert.none` with no usable profile and the early answer; the `vertical` /
  `elements` / `grades` rows; the empty answer when the alignment is broken or the rail is off; every warning in the
  Problems shape with the rounded vars and limit / value / unit). 3 tests (`apps/civilcraft/civil/tests/rail_checks.rs`,
  against the reference JS imported in Node: the track checks on an R 60 curve with 120 mm of cant, a 120 m crest
  vertical curve and 120 km/h — arc, grades, vertical curve and the cant ramp note, texts included; curvature and the
  limits table; the refusals, the no-profile note, no-speed and the rail limits override). Open: rail-clearance
  `sweep` / `check` / `clearanceSceneItems` / `otherTrackObstacles`, `rail-turnouts.js`, `rail-ui.js`.
- **Railway cant plan (FP14.civilcraft.126).** The alignment model keeps a PI's railway transition (`tr`: one of
  `TRANSITIONS`, through `trOf`, default `clothoid`) and its applied cant (`cant`, mm; `Pi::j` writes each only when
  non-default, `read_pi` reads them), and `Alignment::curves()` returns the circular arcs' curve records (`CurveRec`:
  `pi_index`, `r`, `ccw`, `d`, `ls1` / `ls2` 0 — the 0.5 Rust alignment builds no spirals — `tr` `clothoid` as the JS
  records omit it without transitions, `ts = sc` = the arc's station, `cs = st` = its end). `cc_civil::rail` gains
  `cant_plan(al, rail, speed, min_speed, units, id, name)` (`cantPlan`: the curve records — the outer rail's side,
  equilibrium cant at the line speed, deficiency and excess at the line / minimum speed, the transition kind; the
  ramps over the transition or on the straight where a curve has none, as long as `|E| / gradient` needs, with their
  gradient and rate at line speed; the warnings in the Problems shape — `rail.cant.notransition` at each end,
  `rail.cant.gradient`, `rail.cant.rate`, `rail.cant.max`, `rail.cant.deficiency`, `rail.cant.excess`,
  `rail.speed.none`, `rail.cant.overlap` — with limit / value / unit and the rounded vars; the IFC cant segments
  `CONSTANTCANT` / `LINEARTRANSITION` / `BLOSSCURVE` / `HELMERTCURVE` / `COSINECURVE` / `SINECURVE` with the start /
  end cant and rail heights for the low / inner / centre pivot, contiguous over the alignment; the stations; `pivot`,
  `start`, `end`; the empty four-array plan when the alignment is broken or the rail is off) and `cant_at(plan, sta)`
  (`cantAt`: `{E, L, R}` at a station, a constant segment's start values, a ramp's shaped cant mapped back through its
  curve record, zeros outside). 4 tests (`apps/civilcraft/civil/tests/rail_cant.rs`, against the reference JS imported
  in Node: the cant plan on a R 600 curve with 90 mm of cant and no transitions — ramps, segments, stations, warnings,
  texts and limits; `cantAt` on the ramps, curve and the centre / inner pivots; the limits and refusals; the Pi
  round trip and the curve record). Open: rail-clearance `sweep` / `check` / `clearanceSceneItems` /
  `otherTrackObstacles`, `rail-checks.js`, `rail-turnouts.js`, `rail-ui.js`.
- **Turnout geometry (FP14.civilcraft.128).** New `cc_civil::turnout` for turnout.js (0.8 CV.1): `frog_angle` / `frog_number`
  (θ = 2·atan(1/(2N))), `turnout` — the straight switch of length s at the switch angle β (default 0.0143, or
  asin(heelSpread / s)) then the circular closure of radius R = (gauge − s·sinβ) / (cosβ − cosθ) to the theoretical
  frog point, the centreline points at the step, θ / β / R / lead / tfp / heel / length and the `tur.geometry` refusal
  — `crossover` (t = (spacing − 2g) / sinθ, length 2·lead + t·cosθ, `tur.spacing` with `min` 2g when negative),
  `diverging_speed` (V = √(R·(E + D) / (rail / 127.12))), `curve_allowance` (b² / 8R inside, (L² − b²) / 8R outside),
  `envelope_at` (the outline tilted about the lower rail ±base/2000 m by the cant and shifted in / out by the curve
  allowance on the point's own side), and the polygon tests `pip` / `seg_x` / `overlap` / `clashes` / `min_spacing`
  (bisection to 60 steps, Infinity past hi) with `points_of`. 1 more test (`apps/civilcraft/civil/tests/turnout.rs`:
  frog angle / number, four turnout plans (n = 9 default, n = 12 right with step 0.5, an explicit switch angle, a heel
  spread), the refused n = 200 over a 6.1 m switch, crossover with room and without, three diverging speeds, the
  allowance, four envelopes (curve right / left, straight, low rail at 0), pip / overlap / clashes / minSpacing).
  Open: `rail-turnouts.js` (`placeTurnout` / `placeAll` / `turnoutChecks` / `turnoutSceneItems` / `turnoutLines3d`),
  rail-clearance `sweep` / `check` / `clearanceSceneItems` / `otherTrackObstacles`, `rail-ui.js`.
- **Railway clearance sweep, check and plan items (FP14.civilcraft.129, C10).** `cc_civil::rail_clearance` gains the rest of
  rail-clearance.js over a `RailAlign` closure set (`ok`, `start`, `end`, `length`, `point_at`, `key_stations`,
  `station_offset`): `sweep` (the stations: start, end, the key stations and the step stations rounded to 6 places;
  each row the section per track centre — the outline tilted by `cantAt` and widened by `curvatureAt` through
  `envelope_on` — the total left / right reach, the top, one track's reach and the centres; the automatic step =
  length / 400, at least 5 ft, else the clearance's own step; no rows without settings or a refused alignment); `check`
  (obstacles' segments densified (≤ 200 points, step ≥ length / 400), placed by `station_offset` (outside skipped),
  inside a track's polygon when the height and the profile elevation are known and no reach, else inside the
  envelope's reach; the deepest point of each obstacle is a hit `{ id, kind, name, sta, off, z, depth, plan }` and a
  warning `rail.clear.track` (kind track) / `rail.clear.hit`; the least spacing of this alignment's own tracks by
  `min_spacing` on the cached outlines with `rail.clear.spacing` when neighbours overlap or the centres are under the
  need; a platform edge's gap with `rail.clear.platform` when negative); `clearance_scene_items` (the two
  `C-RAIL-CLRN` edges and a cross of 1.5·unitPerMm at each hit); `other_track_obstacles` (other tracks' centrelines
  with their reach). 1 more test (`apps/civilcraft/civil/tests/rail_clearance_check.rs`: the straight sweep 6 rows,
  the auto step 21 rows and a key station, a two-track curved sweep with cant from 50 (rows compared with the JS),
  envelopeEdges, the plan items with a hit, four checks — three hits of four obstacles, a track obstacle with reach and
  spacing need 3.5048, centres 1 with the R platform 1.2 inside, the L platform 0.04 inside at the cant — the refused
  alignment and no rows, otherTrackObstacles). Open: `rail-turnouts.js`, `rail-ui.js`; C11 `swept.js`.
- **Railway turnouts placed on an alignment (FP14.civilcraft.130, C10).** New `cc_civil::rail_turnouts` for rail-turnouts.js
  (CV.1): `place_turnout(al, t, units, rail, tail)` — the item `{ id, name, n, gauge, side, switchLength, switchAngle,
  station, spacing, show }` at its station (clamped to the alignment, `al.start` without one) along the alignment's
  point and direction, in project units: the toe, the frog point, the diverging centreline from the toe and past the
  frog by `tail` (half the lead by default, 0 for a crossover), the stations abreast of its points, the two rails
  offset ± gauge / 2 along each point's normal, the diverging speed (closure radius, the rail's cant deficiency limit),
  the crossover (the second turnout turned half a turn about the middle, the straight between: spacing, straight,
  length, centre, far), the branch PIs (the switch straight, the closure curve of radius R, on at the frog angle);
  `tur.noalignment` without an alignment, the turnout's own problems when it does not build (and a crossover's
  `tur.spacing` with the turnout still placed); `place_all` (`placeAll`: the items of one alignment, hidden ones
  included); `turnout_checks` (`rail.turnout.geometry`, `.spacing`, `.range` (outside the alignment), `.curve` from
  the non-line elements `(sta, len)`, `.cant` from the cant plan at toe / middle / end, `.vertical` from the profile's
  vertical curves, the `.speed` note when the diverging speed is under the line speed by more than 0.5 km/h, and
  `.overlap` for two in line, sorted by toe); `turnout_scene_items` (`C-RAIL-TURN`: the rails, the dashed
  centreline, ticks across the track at the toe and the frog, the label 3 mm·unitPerMm + gauge off the toe) and
  `turnout_lines_3d` (the rails at the profile's elevation, stations without one left out); `default_label` (`1:n`). 1
  more test (`apps/civilcraft/civil/tests/rail_turnouts.rs`: three placements (n = 9 with the half-lead tail, n = 12
  right with its station clamped, the 4.5 m crossover with a 10 m tail), the refused 2.5 m crossover, `tur.geometry`,
  the two no-alignment refusals, placeAll, the 13-warning turnoutChecks (cant, vertical, curve, range, spacing,
  geometry, three speed notes and the overlap) with and without a line speed, the scene items with their key order and
  the label, the custom label at unitPerMm 2, and the 3D lines). Open: `rail-ui.js`; C11 swept paths.
- **Swept paths: vehicles, the drive and the path (FP14.civilcraft.131, C11 start).** New `cc_civil::swept` for swept.js
  (0.6 WL.28): `MAX_TRAILERS` 3; `vehicles(units)` (`VEHICLES`: the placeholder design vehicles — car, SU, bus, semi and
  their trailers — in ft, metres scaled by 0.3048 and rounded to 0.01); `clean_vehicle` (`cleanVehicle`: the untrusted
  vehicle with every length bound and the control characters stripped from the name); `steady_radii` (`steadyRadii`:
  the front axle on a circle of radius R for ever → each rear axle's radius about the same centre √(R² − L²) and each
  hitch's √(r² + c²)); `clean_swept` (`cleanSwept`: the swept-path record `{ id, name, vehicle, mode, from }`, `w*` /
  `f*` / `a*` ids, the vehicle's name as the default, forward unless reverse); `alignment_path` (`alignmentPath`: the
  alignment's lines and arcs as a path with bulges, + left); `simulate(vehicle, path, mode, step)` (`simulate`: the
  tractor and up to three trailers driven forward or in reverse — the front axle on the path, the tractor's rear axle
  by the tractrix, each hitch dragging the next trailer, the frames, the steering and articulation extremes and the
  problems of the tight turns); `body_outline` (`bodyOutline`: the four corners of a body in a frame).
  `cc_civil::featureline` gains `OnSeg` and `point_on_seg` (`pointOnSeg`: the plan point and travel direction at
  fraction u of a line or arc). 8 more tests (`apps/civilcraft/civil/tests/swept_vehicle.rs`: the placeholder vehicles,
  the vehicle cleaner and its refusals, the steady radii, the swept record and the alignment path; `tests/swept_sim.rs`:
  the straight run, the semitrailer turn, the hitch ahead of the axle and the short path, the tight reverse turn — all
  against the reference JS in Node). Open: swept.js `envelope` / `envelopeGrid` / `sweptItems`, `swept-envelope.js`,
  the swept UI.
- **Swept path plan items (FP14.civilcraft.132, C11).** `cc_civil::swept::swept_items(name, sim, env, unitPerMm)`
  (`sweptItems`): the envelope's loops of three points or more as closed `C-ROAD-SWPT` polys; the wheel paths furthest
  out on each side — the JS's list `[w[0], w[1], w[w.length - 2], w[w.length - 1]]` with falsy ones dropped, so a
  short list repeats them and a one-point path is skipped — thinned to at most 600 points (every k-th, k =
  ceil(len / 600), last kept) and dashed; the name at the tractor's first frame as a text item (mm 1.8, rot 0, left),
  only when there is a name. 1 more test (`apps/civilcraft/civil/tests/swept_items.rs`: the full case — a loop, three
  outer paths with the 700-point path thinned to 351 and the one-point path dropped, the name; without a name; two
  paths repeated; one path twice; no simulation; a frame without units; the name alone). Open: swept.js `envelope` /
  `envelopeGrid`, `swept-envelope.js`, the swept UI.
- **Swept envelope and dense grid (FP14.civilcraft.133, C11).** `cc_civil::swept` gains the swept area: `swept_envelope(polys, opts)`
  (swept-envelope.js, FX.351): the cells the bodies touch kept as runs per row of a fine cell (default: the tolerance 0.04
  of the narrowest body, at most 0.1, over 2.2), coarsened by 1.5 only while the rows touched sum past `maxRuns` (6
  million); each row merged into disjoint runs; the boundary (vertical edges at run ends, horizontal edges where the
  neighbour row has no cell) joined into loops with the swept side on the left (a pinch takes the left turn), collinear
  points dropped and Douglas–Peucker at 1.5 cells; `{ loops, area, cell, cells, error }` (error half a cell diagonal
  plus the simplify tolerance); `envelope(sim, v, opts)` — the frames' body rectangles (1 + trailers a frame) to the
  sparse envelope unless `grid` is set (a four-key empty without frames), else `envelope_grid`; `envelope_grid(sim,
  v, opts)` (the 0.6 dense grid over the whole bounding box, the cell the narrowest width / 40 unless given, coarsened
  by 1.5 until the grid fits `maxCells` (4 million), each row's crossings filled between the extremes, the boundary
  traced (`trace_loops`), thinned at half a cell, `{ loops, area, cell, cells }`). 1 more test
  (`apps/civilcraft/civil/tests/swept_envelope.rs`: the su vehicle on a 60 m straight run, seven frames at 10 m — the
  sparse envelope 7 loops / 79420 cells / cell 0.04436 / error 0.09792; cell 0.5: 7 loops / 630 cells / 157.5 / error
  1.10355; the dense grid 7 loops / 42000 cells / 0.061; the 2 m grid with maxCells 1000: 1 loop / 35 cells / 140; the
  four-key and five-key empties; a square at a 1 m cell). Open: the swept UI.
- **Sanitary sewer design: flows and sizing (FP14.civilcraft.134, C12 start).** New `cc_civil::sewer` for sewer.js:
  `GAL_FT3` (0.133680556), `sewer_sizes` (`SEWER_SIZES`: 14 inch diameters for ft, 15 millimetre ones for m),
  `sewer_defaults` (ft: perCap 100, infil 200, n 0.013, vMin 2, vMax 10; m: 350, 0.2, 0.013, 0.6, 3; peak harmon,
  pfMin 1.5, pfMax 4, maxFull 0.8), `clean_sewer` (every bound; pfMin / pfMax swapped into order), `clean_sew_load` (a
  structure's `{ pop, area }` or null), `peaking_factor` (Harmon 1 + 14 / (4 + √(P/1000)); Babbitt 5 / (P/1000)^0.2;
  clamped to [pfMin, pfMax]; zero people pfMax), `flow_text` (L/s to 1 place or gpm / cfs), `sewer_flows`
  (`sewerFlows`: the structures' populations and areas accumulated downstream along the network's `flowOrder`; each
  pipe's peaking factor, domestic flow × pf + infiltration, slope from the inverts, length, full capacity and
  velocity via `hydro::manning_full`, normal depth `hydro::normal_depth`, velocity via `hydro::part_full`, the ratio,
  and the problems `san.p.flat`, `san.p.over` (pct of capacity vs maxFull %), `san.p.slow`, `san.p.fast` and
  `hy.loop` with an empty pipe map on a loop) and `size_sewers` (`sizeSewers`: `[{ id, dia, ok }]` — the least size
  carrying the flow at maxFull, refused at the largest when none does or the pipe has no slope / no flow). 1 more test
  (`apps/civilcraft/civil/tests/sewer.rs`: the two defaults, both size lists, four cleanSewer cases, five loads, the
  peaking factors (Harmon 0 / 1 000 / 10 000, Babbitt 1 000 / 50 000, the clamps), the three flow texts, the three-pipe
  network's accumulated populations, pipe flows and two problems, the sizing ft and m, a flat pipe, a looped network,
  a pipe at 10251 % of its capacity, a zero-flow pipe). Open: `sewer-ui.js`, `water.js`, `water-objects.js`,
  `inlet.js`, `utilnet.js`, `detention.js`, `erosion.js`, `rain.js`, the `river*.js` family.
- **Storm-drain inlets (FP14.civilcraft.135, C12).** New `cc_civil::inlet` for inlet.js: `KINDS` (grate, curb, slotted,
  combined), `LOCATIONS` (grade, sag), `inlet_defaults` (ft: L 2, W 2, Vo 2.5, open 0.5, h 0.5, Lc 2, gutter Sx 0.02, SL
  0.02, n 0.016; m: 0.6, 0.6, 0.8, 0.5, 0.15, 0.6), `gutter_flow` (`gutterFlow`: T·Sx^(5/3)·√SL·Kc/n, or a depressed
  section's wedge of width W and slope Sw = Sx + a/W then Sx), `gutter` (`gutter`: spread by bisection over 100 steps,
  kerb depth, flow area, velocity, frontal-flow ratio and Sw; the gutter's own `units` override; null without a cross
  slope, grade or roughness), `frontal_flow` (the flow over the grate width), `inlet_on_grade` (`inletOnGrade`: the
  grate Eo·Rf + Rs·(1 − Eo); curb / slotted length against LT = Kc·Q^0.42·SL^0.3·(1/(n·Se))^0.6, Se the wedge slope when
  depressed; combined — the grate alone at Lc ≤ L, else the curb opening of Lc − L upstream and the grate on the rest
  (`combined-sweeper`); captured cut by the clogging fraction), `inlet_in_sag` (`inletInSag`: the ponded depth by
  bisection over the weir / orifice capacity — weir and orifice the smaller rules, the combined sum, `weir+orifice`
  when they differ — and the spread at that depth), `run_inlet` (`runInlet`: sag by location or a flat gutter, null on
  a bad gutter), `bypass_loop` (`bypassLoop`) and `clean_inlet` (`cleanInlet`). 1 more test
  (`apps/civilcraft/civil/tests/inlet.rs`: the kinds / locations / defaults, five gutterFlow values, seven gutter
  results (plain, m, no flow, no cross slope → null, by Sw, by W and a, the units override), three frontal flows, 13
  inletOnGrade results (grate, clogged, no flow, curb, slotted, combined = grate, combined sweeper, unknown → null,
  metric grate and curb, the depressed gutter and sweeper, no cross slope → null), 11 inletInSag results, five
  runInlet results, six bypassLoop results, nine cleanInlet results). Open: `sewer-ui.js`, `water*.js`, `utilnet.js`,
  `detention.js`, `erosion.js`, `rain.js`, the `river*.js` family.
- **Underground utility networks from OpenStreetMap (FP14.civilcraft.136, C12).** New `cc_civil::utilnet` for utilnet.js:
  `ATTRIBUTION`, `services` (`SERVICES`: water / sewer / storm / gas / power / telecom with layer, ACI, cable),
  `NODE_KINDS`, `layer_defs` (`LAYER_DEFS`: the run layers, node layers and `U-OSM-TEXT`), `defaults` (`DEFAULTS`: depth
  3.5 ft / 1 m, size 100, clearance 0.5 / 0.15, minClear 1 / 0.3), `empty_utilities`, `clean_utilities` (`cleanUtilities`:
  runs with a service and a `ur1..16` id of 2+ finite points, nodes with a service, a kind and an `un1..16` id, ids
  unique across both, names / materials / owners cleaned and cut, size 0 if out of 0..5000, depth defaulted, source
  osm / drawn, the optional `osm` field, the attribution block), `run_length`, `diameter_mm` (`diameterMm`: mm unless
  mm / cm / m / in / " / ft / \' is named, commas read as points), `from_overpass` (`fromOverpass`: hydrant, manhole by
  its tag kind, pipeline valve nodes; pipeline / power / telecom / drain ways, overground skipped, diameter and depth
  strings parsed, `skipped` counters per reason — the insertion order kept — and `nextId`), `crossings` (`crossings`:
  segment crossings of different services or ids, levels from `zAt`, the cover between the lower top and the upper
  bottom, flagged under minClear), `crossings_along` (`crossingsAlong`: sorted by station), `trench` (`trench`),
  `scene_items` (`sceneItems`: runs, 1.4 mm node squares, names 2 mm right, the attribution 4 mm below the least
  corner when the osm block is there and anything came from osm) and `ifc_model` (`ifcModel`: runs split into segments
  at the pipe centre, nodes at their depth, a run with a point without ground dropped, null when nothing has an
  elevation). 1 more test (`apps/civilcraft/civil/tests/utilnet.rs`: services, layer defs, defaults, twelve diameter
  strings, run lengths, five cleanUtilities cases, the Overpass reader (7 runs, 5 nodes, 7 skipped counters, the m
  depths, the nextId ids, the no-position and empty cases), three crossings with and without ground and two in m, three
  crossingsAlong, four trenches, the scene items (attribution present / absent / no osm block), and the IFC model).
  Open: `sewer-ui.js`, `water*.js`, `detention.js`, `erosion.js`, `rain.js`, the `river*.js` family.
- **Water mains as drawn things (FP14.civilcraft.137, C12).** New `cc_civil::water_objects` for water-objects.js:
  `FITTING_KINDS`, `MAX_FITTINGS` (5000), `cover_of` (`COVER`: 4 ft / 1.2 m), `layer_defs` (`LAYER_DEFS`: the five
  C-WATR layers), `clean_fittings` (`cleanFittings`: known kind, a unique `wf1..16` id, a host on a node (a hydrant
  only) or along a pipe with `t` clamped 0..1 default 0.5, a numeric positive `dia`, the name (60) and note (200)
  cleaned), `layout` (`layout`: the mains `cover` under the ground from the node z else `zAt`, a reservoir or tank at
  its ground, the placed fittings on a node or along a pipe, the implicit junction fittings — cross ≥ 4 pipes, tee 3,
  bend 2 turning ≥ 5° with its angle, reducer for two sizes, cap for a dead end — only at junctions), `schedule` and
  `schedule_csv` (`schedule` / `scheduleCsv`: the fittings and pipes take-off sorted; the CSV cells formula-guarded and
  quoted), `scene_items` (`sceneItems`: the C-WATR-MAIN / -HYDR / -VALV / -FITT / -TEXT plan items, the size and kind
  texts, the hydrant circle with its cross and label, the valve bow-tie, the fitting symbols; nothing without nodes),
  `water_network` (`waterNetwork`: the mains as a pipe network with a structure at every reached node, its rim and the
  hydrant `desc`, a pipe per main with its inverts) and `water_from_network` (`waterFromNetwork`: the network read back
  as mains `wm<n>` / `wp<n>`, each node's ground from its finite rim else the highest invert plus the cover, pipes whose
  ends are missing or the same dropped). 1 more test (`apps/civilcraft/civil/tests/water_objects.rs`: the constants,
  the main fixture's cleaning / layout / schedule / CSV / plan items / network out and back, and the edge fixtures —
  cleaning edge cases, cover override, formula quoting, non-pipe kinds and airvalve / blowoff words, null rims,
  dropped self-loops and ghost ends). Open: `sewer-ui.js`, `water.js`, `water-ui.js`, `detention.js`, `erosion.js`,
  `rain.js`, the `river*.js` family.
- **Water mains solver (FP14.civilcraft.138, C12).** New `cc_civil::water` for water.js (part 1): `PSI_PER_FT` /
  `KPA_PER_M`, `limits` (`LIMITS`), `defaults` (psi / kPa criteria placeholders), `empty_water`, `clean_water`
  (`cleanWater`: untrusted nodes / pipes / settings — every clamp, tank levels put in order and the diameter
  defaulted, ids unique, the pipes' `check` / `setting` / `curve` / `pattern`, the fittings via the water-objects
  cleaner), `pump_curve` (`pumpCurve`: one point → shutoff 1.33334 H; three points with or without the shutoff point
  → the power law `H0 − r·Q^n`), `hw_loss` (`hwLoss`: Hazen–Williams in SI) and `solve` (`solve`: the global gradient
  method — Hazen–Williams + minor loss, pumps / PRVs / check valves / closed links with their status rechecks,
  reachability from the fixed heads, the sparse SPD system through dense Cholesky up to 250 unknowns and
  Jacobi-preconditioned conjugate gradient above, results in project units with `head` / `pressure` / `demand` /
  `inflow` per node, `q` / `v` / `hl` / `hl1000` / status per link, the problems `noelev`, `pumpcurve`,
  `nodiameter`, `nolength`, `noconverge`, `isolated`, `lowp`, `highp`, `negp`, `fast`, `pumpfar`, and the demand /
  supplied totals). 1 more test (`apps/civilcraft/civil/tests/water.rs`: the defaults / limits, one pipe in ft and m
  (the EPANET 2.3 numbers by hand), the ring symmetry, the two-loop continuity and loop head loss, the pump curves
  and the pump / free-discharge / pump-off operating points, PRV and check valve and closed pipe, the untrusted
  cleaner and solver, the tank cleaning, the node cap, and the 24 × 25 grid on the conjugate gradient path).
  Open: the rest of `water.js` (`fireFlow` / `extended` / `writeInp` / `readInp`), `water-ui.js`, `sewer-ui.js`,
  `detention.js`, `erosion.js`, `rain.js`, the `river*.js` family.
- **Water mains fire flow, extended period and EPANET text (FP14.civilcraft.139, C12).** `cc_civil::water` gains
  `fire_flow` (`fireFlow`: the pressures with a draw at a node and the available flow that brings the lowest
  pressure anywhere to the residual, bisection on the draw with the upper bound doubling up to six times; `node`
  refused for a missing or non-junction node), `extended` (`extended`: the tank levels and the demand pattern over
  the states, the pumps' on/off pattern, the tank volume by area and the clamp named `tankfull` / `tankempty`),
  `write_inp` (`writeInp`: the EPANET text — title, junctions, reservoirs, tanks, pipes with Closed / CV, pumps,
  PRVs, curves, the pattern in rows of six, times, options with Units / Headloss H-W, coordinates, end; the pipe
  length from the plan distance when unset) and `read_inp` (`readInp`: the untrusted text — comments and
  whitespace, section headers, `Units` GPM / LPS else refused with `units:<name>` note, a non-H-W head loss noted,
  non-PRV valves and pump power noted, junctions / reservoirs / tanks, pipes with their length / diameter /
  roughness / minor loss / status / check, curves, pumps, PRVs, patterns, coordinates, and the Pattern Timestep
  repeated to fill the hydraulic step). 1 more test (`apps/civilcraft/civil/tests/water.rs`: fire flow at a node /
  without a draw / at a reservoir / at an unknown node / in metres, the tank and pumped extended periods and the dry
  tank, the EPANET text in ft and m out and back with the solve comparison, the unknown units and head-loss notes,
  the pattern expansion, the pump-power / non-PRV notes, the too-big file and the odd 7-value pattern / 1-minute
  step / computed-length writer case). Open: `sewer-ui.js`, `water-ui.js`, `water-agent.js` wiring, `detention.js`,
  `erosion.js`, `rain.js`, the `river*.js` family.
- **Make it rain: the grid, painting, depressions and the design storm (FP14.civilcraft.140, C12).** New
  `cc_civil::rain` for rain.js (part 1): `G`, `Dem` / `dem_from_grid` (`demFromGrid`), `dem_from_surface`
  (`demFromSurface`: the cell centres over the surface's bounds or the given bounds, the cell coarsened by 1.25 while
  the cell count exceeds `maxCells`, the mask turning cells to NaN; null without a surface or a zero-area box),
  `paint` (`paint`: cells whose centres lie in any polygon — block / n / loss fields; a polygon under three points
  skipped), `cell_at`, `find_depressions` (`findDepressions`: the Priority-Flood fill with the map edge and
  next-to-no-ground cells as outlets and walls unusable; each pond's cells, area, volume, deepest water, sill,
  lowest cell and its centre; `depressions_json`), `rain_at` (`rainAt`), `hyeto_depth` (`hyetoDepth`) and
  `alternating_block` (`alternatingBlock`: the biggest block in the middle, next right, then left). 1 more test
  (`apps/civilcraft/civil/tests/rain.rs`: the pyramid basin to its 2.0 rim, the mixed grid with a pit and NaN holes,
  cellAt, paint counts and arrays, the rain helpers, the alternating blocks summing to the IDF depth, and
  demFromSurface in ft, m with bounds and mask, automatic cell, maxCells coarsening and the null cases). Open:
  `RainSim` (`rain.js` part 2), `rain-ui.js`, `sewer-ui.js`, `water-ui.js`, `water-agent.js` wiring, `detention.js`,
  `erosion.js`, the `river*.js` family.
- **Make it rain: the simulation (FP14.civilcraft.141, C12).** `cc_civil::rain::RainSim` (rain.js part 2): `new` (the
  options' defaults, the live cells, the drain and gauge cells, the depressions and their rims), `step` (the local
  inertial face flows with the Froude cap and the dry / edge / hole / side faces, rain and losses — depression
  storage then the infiltration rate — the continuity limiter, the max depth / speed and first-wet tracking, drains,
  the edge / hole / rim spill, pond overtopping, the hydrograph, gauges, pond volumes and frames), `advance`, `run`,
  `result` (volumes with the mass error, hydrograph, max depth / speed, first wet, end depth, frames, ponds with peak
  / end volume / overtopping / overtopAt / spilled, drains with bypass, gauges `{ name, cell, t, depth }`, peak and
  problems `negative` / `balance` / `overtop`) and `run_sliced`. 1 more test (`apps/civilcraft/civil/tests/rain.rs`:
  the closed pit, the plane with drain / gauges / frames / slices, and the overtopping basin against the reference JS
  in Node, plus the kinematic-wave rising limb and equilibrium and the mass balance). Open: `rain-ui.js`,
  `sewer-ui.js`, `water-ui.js`, `water-agent.js` wiring, `detention.js`, `erosion.js`, the `river*.js` family.
## PartCraft against 0.14.0

- **P8.1, assembly data readers (FP14.partcraft.46).** `cc_part::asm_clearance` ports `asm-clearance-read.js`:
  `DEFAULT_GAP` 0.3 / `MAX_GAP` 1e4 / `MAX_CHOSEN` 200, `good_gap`, `clearance_of` (a copy, default gap),
  `set_gap` / `set_pair` (add or change the same two parts) / `remove_pair` / `drop_instance` (apply / ask, keeping
  `clearance` only when the gap is not 0.3 or a pair is chosen) and `read_clearance` (untrusted, instance ids, unique
  unordered pairs). `cc_part::asm_contact` ports `asm-contact-read.js`: `new_contact`, `read_contact` (pairs capped at 40,
  face refs at 200 with the name characters and 3 finite coordinates, ids `p\d{1,4}` unique else the JS numbering, type
  bonded / frictionless, factor 1..1e4 else 20, `steps` rounded 1..100 else 10, `Et` null or 0..1e7, `tol` 1e-10..1e-2,
  none without pairs), `add_pair` (next `p<n>`), `remove_pair`. `cc_part::asm_links` ports `asm-links-read.js`:
  `read_link` (trimmed file ≤ 300, 16 lowercase hex hashes, optional `at` ≤ 40, whole `size`, `local`) and `state_of`
  (current / changed / missing / noaccess / unchecked). `asm::read_assembly` now keeps each part's `link`, the
  `contactStudy` and `clearance` (a gap without pairs, which needs no version change); 3 tests with a Node oracle plus a
  read-back test; 124 cc-part tests. FP14.partcraft.47: the version 5–17 reader — `asm::VERSION` is 17 (files up to 17
  open), each instance keeps `sub`, `color` (`#rrggbb`), `hidden`, `nopick`, `unloaded`; a joint end keeps `plane2`
  (readPlane), `at` (three numbers when no axis) and a joint keeps `rest` / `restReturn` / `sub`; each part keeps `box`,
  `cfg`, `handedOf`; the top-level blocks whose own readers are still open (`subs`, `groups`, `contactSets`, `grids`,
  `couplings`, `measureUnits`, `savedViews`, `patterns`, `mirrors`, `holeSets`, `states`, `print`, `pack`, `numbering`,
  `codeTemplates`, `stackups`, `stock`, `laser`, `motion`, `drawing`, `traces`, `pins`, `notes`) are kept verbatim
  (not yet validated or acted on, so a save does not drop them); `file_version` follows the JS ladder (17 states colors,
  16 pattern2 / skip / hole-set repeat / mirror set, 15 plane2, 14 traces, 13 cfg, 12 mirrors / hole sets / path pattern /
  mirrored part, 11 chosen clearance pairs, 10 states / patterns, 9 drawing, 8 at / mate / stdPart, 7 subs / couplings,
  5 stackups, 4 clashFilter); chosen clearance pairs now round-trip at version 11. Tests updated (pairs + patterns
  round trip, a version-17 file opens); 124 cc-part tests. Open: the validation and behaviours of those preserved blocks
  (sub-assemblies, couplings, groups, contact sets, hole sets, states, print / pack, numbering,
  templates, stackups, stock / laser, motion, drawing, traces, notes), `fileHash` / `isEdited` / `listLinks` / insertion
  and update, contact pair faces and the contact job, and every other `asm-*` module. FP14.partcraft.48: `cc_part::asm_contactset` ports
  `asm-contactset.js`'s model and file reader — `set_by_id`, `set_members`, `sets_of`, `new_set` (`contactset.too_many`,
  `contactset.need_two`, the next `c<n>`, parts null = all), `rename_set`, `set_set_on`, `delete_set`, `drop_from_sets`
  (a set under two parts goes) and `read_contact_sets` (ids `c\d{1,6}` unique, parts null or two or more existing
  instances, cleaned name ≤ 60 else "Contact set", `on !== false`); `read_assembly` validates `contactSets` with it
  instead of keeping the block verbatim; 1 module test plus the read-back test; 125 cc-part tests. FP14.partcraft.49:
  `cc_part::asm_unload` ports `asm-unload.js` — COPIES_OFFER 200, `unload` (freezing the place from the world matrix when
  it is a valid 16 number frame) / `load` / `unload_all_but` / `load_all`, `is_unloaded` / `unloaded_count` /
  `skips_part` (true only when every copy is unloaded) / `joint_waits` / `waiting_joints` / `offer_open`, `record_box` /
  `read_box` (six finite numbers under 1e9, min ≤ max) / `world_box` / `box_of` / `unload_saving`; `cc_part::asm_states`
  ports `readStates` (≤ 200, parts object required, `take` ids, cleaned name or `mw8.name_fallback`, a duplicate name gets
  `(id)` after 50, instance places of 16 finite numbers, `hidden`, a copy's `color` when `colors: true`, joint values in
  `VALUE_KEYS` only and finite, `mw8.err_file`); `asm::read_assembly` now validates each part's `box` and the `states`
  through them; 2 tests; 127 cc-part tests. FP14.partcraft.50: the state behaviours of `asm-states.js` — `capture_state`
  (`q<seq>` with `asm.seq` advanced, `freeName` with the used-name error and the default name loop, `err_too_many` /
  `err_empty`, the snapshot of every copy's place / hidden / colour and every joint's `VALUE_KEYS`), `update_state`
  (snapshots again and keeps the state's colours choice), `rename_state` (`err_name_empty` / `err_name_used`),
  `delete_state` (the key goes when the list is empty), `keeps_colors` / `set_keep_colors` (on stores the copies' colours
  as they are; off drops every colour), `apply_state` (`{parts,joints,shown,hidden,colored}`, places / hidden / colours
  and joint values), `state_matches` (places within 1e-9, hidden, colours lowercased when kept, joint values) and
  `drop_instance_from_states`; 1 test; 128 cc-part tests. FP14.partcraft.51: `cc_part::asm_sub` ports
  `asm-sub-read.js` — `sub_by_id`, `sub_tree` (the group and its nested groups), `sub_members` (instances in assembly
  order), `top_sub`, `sub_path`, `sub_ties` (`tie:<group>:<inst>` records) and `read_subs` (MAX_SUBS 2000, MAX_SUB_DEPTH
  12, `g\d{1,9}` ids, a parent in the list and not itself, ties of 16 finite numbers under 1e9 on instances of the group,
  map entries of `[ijg]\d{1,9}` ids, the map depth walk, instance / joint `sub` references, a root in the group and every
  tie key in it, `asm.sub.err.file`; a null `subs` refuses any instance or joint `sub`); `read_assembly` reads `subs`
  through it instead of preserving the block; 1 test; 129 cc-part tests. FP14.partcraft.52: `asm_sub::drop_from_subs` (the
  `dropFromSubs` of `asm-sub-read.js`) — empty groups go and their children take the parent, ties of missing instances and
  map entries whose `to` is gone go, a root that left becomes the first tied member (or the first member) and the ties are
  recomputed from it (`rigid_inverse` × `mat_mul`), and the `subs` key goes when empty; 1 test; 130 cc-part tests. Open:
  FP14.partcraft.53: the sub-assembly editing that does not need the merge / groups / couplings modules — `unlink_sub`,
  `rename_sub` (instance names 80, joint / coupling names 60, inner groups 80), `tree_rows` (sub / inst rows and depths),
  `remove_sub` (take_out of instances, their view steps, clash pairs and stackup links; joints touching the group;
  `prune_couplings` by the joint's allowed values; `drop_from_subs`; unused parts; `app.asm.keep_one` for the whole
  assembly), `dissolve_sub` (places from the world, the parent's new ties from its root, members and children re-parented,
  couplings too, group removed), `hash_of` / `source_hash` / `edited_here` (FNV-1a over the stable sorted JSON, part keys
  through `read_part` + `to_json`); 1 test; 131 cc-part tests. FP14.partcraft.54: `insert_sub` (merge part keys to
  existing / new `p<n>` ids, instances / joints / couplings / inner groups with `memberName` names and maps, the rigid ties
  by union-find over joints and subTies and `rigidInverse` × place, the `<n>` group name, linked source, `source.parts`),
  `extract_sub` (root / tied / rest member order, tie places from the root, plain names, own joints / couplings / inner
  groups, no groups carried — `carryGroups` / `groupsOfSub` still open), `copy_sub` (maps re-keyed from the original file
  ids) and `update_sub` (the map keeps ids, old joints / couplings / inner groups replaced, lost joints removed and named,
  joint order kept, grounded instance first, changed / added / removed; `dropFromGroups` and `applyCouplings` still open);
  1 test; 132 cc-part tests. FP14.partcraft.55: `cc_part::asm_groups` (rigid groups: member / group lookup, group ties,
  held ties / joints, make / add / remove / dissolve / rename, dropFromGroups, readGroups, carryGroups, groupsOfSub) and
  `cc_part::asm_couple` (units, cam table / camAt, ratio / driven / driver values, order, coupledValues, applyCouplings,
  sourceOf, readNumbers, checkCoupling, readCouplings, pruneCouplings returning the lost count); wired: insert_sub carries
  the source's groups, extract_sub takes the groups of its members, update_sub drops groups and reports the real
  lostCouplings and applies the couplings; 2 tests; 134 cc-part tests. FP14.partcraft.56: `read_assembly` now reads
  `groups` and `couplings` through these readers (and applies the couplings at once; a driven joint takes the value, e.g.
  −15° from 30° through a 20/40 gear), and `groups` / `couplings` — plus the already-read `subs`, `contactSets`, `states` —
  are out of the verbatim list; 1 test (round trip, then a group on a missing instance, a gear in mixed units and a rack
  in degree units refused); 135 cc-part tests. FP14.partcraft.57: `cc_part::asm_bom` ports `bomTree` / `bomTreeCsv` of
  `asm-sub.js` — the BOM with sub-assemblies (`top` one level, `indented` with items 2.1 / 2.2 and one occurrence's
  content under each sub line; lines grouped by part id / a sub-assembly signature over the source name and the sorted
  lines; massEach / massTotal through `bomRows`; `BOM_TREE_HEADER`, numbers never formula-quoted, UTF-8 BOM + CRLF);
  1 test; 136 cc-part tests. FP14.partcraft.58: `cc_part::asm_numbering` ports `part-numbering.js` — `read_numbering` (an
  object with at least one scheme field, prefix / suffix ≤20, digits 1–8 else 4, next whole 0..1e15 else 1, auto true),
  `format_number` (pad to `digits`, ends trimmed, more digits in full), `used_numbers` (typed or the part's own number,
  lower case), `peek_number`, `next_number` (moves `next` on) and `give_numbers` (only parts without a number, in order);
  `read_assembly` reads `numbering` and it left the verbatim list; 1 test; 137 cc-part tests. FP14.partcraft.59:
  `read_assembly` reads `measureUnits` through the existing `drawing_units::read_units` (an invalid unit reads as none and
  the key is left out; it left the verbatim list); the assembly test gains a round trip and an invalid-unit case; 137
  cc-part tests. FP14.partcraft.60: `cc_part::asm_print` ports `readPrint` and the `print-lists.js` cleaning it uses
  (`clean_printer`, `clean_material`, `clean_choice` with printer / nozzle / material / bodies; `read_print` with the
  defaults, bed / gap / copies / choice and per-part `down` normalised, `turns` mod 4, `skip`, own `material`, part id
  filter); 1 test; 138 cc-part tests. FP14.partcraft.61: `read_assembly` reads `print` through `asm_print::read_print` with
  the file's part ids (a non-object `print` reads as none) and `print` left the verbatim list; the assembly test gains a
  print round trip and the non-object case; 138 cc-part tests. FP14.partcraft.62: `cc_part::asm_pack` ports `readPack` of
  `asm-pack3d.js` (PACK_DEFAULTS box 200³ / gap 2 / turn all / counts / fill / placed; TURN_MODES none / up / all; box 1–5000,
  gap 0–500, part id filter, counts 0–10000 whole, fill id, placed id / copy ≥1 whole / rot 0–23 whole / pos finite
  ±1e5, first 20000) and `read_assembly` reads `pack` with the file's part ids (it left the verbatim list; the test
  round-trips a pack block); 1 test; 139 cc-part tests. FP14.partcraft.63: `asm_pack::summarize` (placed records with
  pos / size / turn, notFitted, height, volume, filled, box, gap, cell, the packer), `violations` (wall gap and pairwise box
  gap) and `move_placed` (lo / rot by hand, hi from the size); 1 test; 140 cc-part tests. FP14.partcraft.64:
  `cc_part::asm_pack` ports the voxel `Packer` of `asm-pack3d.js` — the 24 rotations (identity first) / `UP` /
  `rotations_for`, `z_up_mesh`, `orient` and `volume_of`; surface cells (`cell_key`, `unkey`, `shift_key`,
  `surface_cells`), `Packer::new` (box / gap / wall / turn / tighten), `set_cell` (gap/3, part/48, box/60000, 1e-6;
  reach), `orients_of` (block-size dedupe), `settle`, `boxes_ok`, `fits_empty`, `place` (corner points, lowest-top
  turning, `failed`), the shaped-part `slide` (one-cell steps and swept jumps, dilated cells in a grid, `pair_ok`,
  `cells_clear`, `swept_ok`), `rebuild_points`, `add_points` (dead / duplicate point removal), `mesh_of`, `summarize`,
  `violations` (cell-aware pairs), `move_placed` (reorient from the stored mesh around the centre, lo / hi),
  `pack_volume` / `pack_volume_with` (volume sort, `toobig` / `full` / `time`, `now` / `stop` / `on_progress`),
  `restore_packer` (saved `placed` + cell override) and `fill_with`; checked against the JS under Node by
  `tests/asm_pack_oracle.mjs` (16 FNV-1a hashes: block and shaped packs, too-big / full, time / stop / progress,
  restore / fill / move / violations / explicit cell, rotations, z-up and orient); 2 tests; 142 cc-part tests. FP14.partcraft.65:
  `cc_part::asm_holeset` ports `asm-holeset-read.js` — `HOLE_SET` limits 200 / 500, `hole_set_of`, `forget_hole_set`,
  `hole_set_drop` (the host instance or a repeated part's source takes every item's screws with it; a screw removed alone
  leaves the set and its item's signature clears), `place_hole_sets` (each item's relative matrices applied to the host's
  world place, world map and instance places) and `read_hole_sets` (`h\d{1,9}` ids, seed at / n with normalised n,
  holes `pattern` / `face`, `off` words, `read_opts`, items of equal `insts` / `rel` lists up to 8, reused / `pat` / `mir`
  instances refused, `repeat: { source }` with a single-item check, the `hs` marks); `read_assembly` reads `holeSets` and
  it left the verbatim list; `remove_instance` removes the dropped ids recursively and `place_all` skips pattern / mirror /
  hole-set copies and calls `place_hole_sets_world`; checked against the JS under Node by `tests/asm_holeset_oracle.mjs`
  (10 FNV-1a hashes: sets, dropped count, marks, opts, `hole_set_of`, placed world, item / host / repeat-source drops and
  forget); 2 tests; 144 cc-part tests. FP14.partcraft.66: `cc_part::asm_slow` ports `asm-slow.js` — `tris_of` (the
  kernel's recorded triangle count, else the mesh indices / 3, else null), `slow_report` (per-part rows: name, feature
  count, build ms, triangles each and for every copy, imported, shares of the build time and of all triangles, the
  first `HEAVY_ROWS` marked heavy, sorted by the larger share then `localeCompare` on the name; totals parts / copies /
  triangles / buildMs / placeMs; the fixed advice rules `many-tris-many-copies`, `slow-build`, `detail-in-copies`
  (the six `DETAIL_TYPES`), `loose-copies` (not held by a pattern), `joints-open` (problems without `free`),
  `lightweight-off`, else `nothing`), `pct` and the plain `table` / `csv` (dash, one-place percent, quoted cells,
  trailing newline; `MAX_TABLE_ROWS` 300); checked against the JS under Node by `tests/asm_slow_oracle.mjs`
  (10 FNV-1a hashes: report, table, csv, custom dash, light, no builds, empty, trisOf, pct, constants); 1 test;
  145 cc-part tests. FP14.partcraft.67: `cc_part::asm_rest` ports `assembly.js`'s rest position helpers (`rest_of`,
  `rest_problem`, `read_rest` / `read_rest_safe`, `rest_problems`, `away_from_rest`) and `asm-rest.js` (`rest_targets`
  with ids / skip, `drag_returns` against a before map, `apply_targets` returning the target count, `away_count`); the
  joint DOF / limits / clamp rules, the 1e-6 away tolerance, the 1e-9 limit and drag tolerances, value caps 3600 deg /
  1e6 mm, the shape-only file read, the `asm.rest.err_outside` / `err_bad` / `err_name` messages and the
  `model.assembly.joint_problem` rest rows; `read_assembly` keeps `rest` / `restReturn` only when `read_rest_safe`
  accepts them; checked against the JS under Node by `tests/asm_rest_oracle.mjs` (16 FNV-1a hashes: restOf,
  restProblem, readRest, readRestSafe, restProblems, awayFromRest, restTargets / ids / empty ids / skip, dragReturns /
  skip / none, apply, awayCount / empty; the oracle loads the app's `lang/en.json` into `i18n.js`); 1 test; 146 cc-part
  tests. FP14.partcraft.68: `cc_part::asm_config` ports `asm-config-read.js` — `read_entry_cfg` (object, string name /
  family, the 16 lowercase hex family, `saved.vars` object with the first 2000 keys `[A-Za-z_]\w{0,63}` and
  `__proto__` dropped, string expressions at most 2000 UTF-16 units, cleaned active name or null, optional `feat` object
  of the first 2000 `f\d{1,16}` boolean entries), `label_of` ("Bracket (M8)"), `restore_saved` (var expressions,
  feature suppression set / cleared, configs active when a row has the name, then `params_part::apply_part_params`),
  `base_of`, `has_name` (case-sensitive row lookup) and `missing_configs`; `read_assembly` cleans `cfg`, restores the
  saved part when its configuration name is gone, keeps `handedOf` only for a mirrored part with a `p\d{1,9}` reference
  and orders `box` / `cfg` / `link` / `handedOf` as the JS does; checked against the JS under Node by
  `tests/asm_config_oracle.mjs` (8 FNV-1a hashes: readEntryCfg, big vars, slice-before-filter, labelOf, restoreSaved,
  baseOf, hasName, missingConfigs); 1 test; 147 cc-part tests. FP14.partcraft.69: `cc_part::asm_tree` ports
  `asm-tree.js` — `family_name` (the copy number `(\d{1,6})` / `<\d{1,6}>` with JS whitespace stripped and the
  `|| String(name)` fallback), `asm_rows` (the flat sub-assembly rows nested, patterns gathered under one `pattern`
  row, rigid groups under one `rigid` row when all parts are on the level, copies folded into `family` rows unless the
  whole level is one family, recursive `find` with the search text trimmed and lowercased keeping the groups above and
  their `all` members, open / closed from the flipped set — family closed by default, sub / pattern / rigid open — and
  every group open while searching, rows `{ kind, id, name, depth, path, insts, open? }`) and `reveal_flips` (the flips
  that open every group above an instance: delete sub / pattern / rigid, add family); checked against the JS under Node
  by `tests/asm_tree_oracle.mjs` (21 FNV-1a hashes: familyName, rows1 / sub closed / family open / both flips / query
  injector / bolt / none / nut, rows2 / closed / query washer / bolt / missing copy, rows3 / closed / query bolt / one /
  both, empty, reveal); 1 test; 148 cc-part tests. FP14.partcraft.70: `cc_part::asm_pack_ops` ports `asm-pack-ops.js`
  — `pack_opts` (the worker options as the `Packer` constructor reads them: `box` default 200³, `gap`, `wallGap`
  undefined → gap, `turn`, `tighten` (`!== false`), `timeMs` > 0) and `op_pack_volume` (pieces `{ id, copy, positions,
  indices }` → `pack_volume_with`, the progress message `{ done, total, cell, placed: [{ id, copy, rot, pos }] }`, and
  the answer `{ placed: [{ id, copy, rot, pos }], notFitted, cell }`); checked against the JS `OPS.packVolume` of
  `worker-ops.js` under Node by `tests/asm_pack_ops_oracle.mjs` (8 FNV-1a hashes: pair, shaped, toobig, full, empty,
  defaults, wall / tighten, copy sort); 1 test; 149 cc-part tests. FP14.partcraft.71: `cc_part::asm_simplify` ports
  `asm-simplify.js` — `PICTURE` 512, `MIN_PIXELS` 4, `WELD` 1e-3, `directions` (the 26 unit cube directions), `box_of`
  (bounds of the vertices the triangles use), `seen_from` (the orthographic look: camera basis, half-open pixel-centre
  fill into an `f32` depth buffer and owner map with `eps = diag·2e-7`, pixel counts and the `MIN_PIXELS` test,
  `resolves = diag / size`), `weld` (hash cells with the neighbour cells the tolerance reaches, vertex merge map,
  collapsed triangles dropped, `cancel_flaps` opposite-facing pairs), `inner_shells` (edge `is_open`, `shells_of` by
  shared vertices with signed volume about a shell point and box, `within` tolerance, `in_shell` skew-ray test, compact
  reindex; closed hollows and shells floating inside them dropped, open meshes returned as given, weld:false / drop:false
  paths), `simplify` / `simplify_steps` (`smallerThan`, hidden pass calling `keep_outermost` for the six extreme box
  faces, hollows, `stats` with bbox before / after, triangle counts, hollows, open, resolves, looked) and `joined`
  through `cc-manifold` (union of the closed kept solids, `mergeFromVert` / `mergeToVert` merged, inner shells, positive
  shells and total volume; `not-solid` with the bad names); checked against the JS under Node by
  `tests/asm_simplify_oracle.mjs` (12 FNV-1a hashes: consts, boxOf, seenFrom 64 / 32 / 16 / empty, weld, innerShells,
  simplify, steps hidden / not hidden / empty); `joined` is tested in Rust (the JS takes the manifold-3d module as an
  argument); 1 test; 150 cc-part tests. FP14.partcraft.72: `cc_part::asm_clash` ports `asm-clearance.js`'s check —
  `TOUCH_TOL` 1e-3, the `bvh.js` `BoxTree` (median split, `select`, `walk` visiting order, `find_box`) kept locally,
  `closest_points` (facets from the build mesh with its vertices rounded to `f32` and placed by the world matrix, boxes
  per triangle, the BVH search with the growing reach and the `point_tri` / `seg_seg` pairs, `distance` and
  `pointA` / `pointB` or null), `check_clearance` (pairs from the `pairs` option or every instance pair, `only` filter,
  insertion-ordered ids, `skipped` for no mesh / no place, `interference` with touch at tolerance 1e-6 and `TOUCH_TOL`
  over the asked instances, filtered to the asked pairs; solids by mesh merge and world transform, box-gap prefilter,
  `min_gap`, rows where `TOUCH_TOL < d < gap` with closest points, sorted by distance; `{ rows, touching, checked,
  skipped }`), `view_clearance` (`clashFilter.pairs` and `filter_clashes`, hidden count), `clash_points` (touch: closest
  point; else the middle of the intersection box; `at` null without both solids) and `csv_text` (translated header and
  kind, `n6` six decimals plain, names through the caller, formula-guard cells, UTF-8 BOM and CRLF); checked against
  the JS under Node by `tests/asm_clash_oracle.mjs` (5 FNV-1a hashes: `TOUCH_TOL`, closest points 9 cases, view
  clearance, CSV plain / named); `check_clearance` and `clash_points` are tested in Rust with `cc-manifold` (the JS
  takes manifold-3d as its M argument) — gap row and distance, too small gap, touching faces, overlap middle, skipped
  instance, pairs option, view; 1 test; 151 cc-part tests. FP14.partcraft.73: `cc_part::asm_path` ports `asm-path.js` —
  `curve_of` (one unbroken run of the sketch's non-construction curves through `thin_region::chains_of`: lines and arcs /
  circles in closed form, splines (and ellipses / conics) by five-point Gauss quadrature on 64 pieces per knot span with
  Newton's method and the cusp tangent fallback, `at(s)` clamped or wrapped on a closed run; error words
  `mw232.path.err_empty` / `err_several`), `world_path` (sketch feature in a part of the assembly, its frame from the
  build's `frames`, world matrix or the instance's place, normal from frame x × y and the world point / unit tangent),
  `path_choices` (instances skipped when a copy / mirror / hole-set copy or in `skip`, per part the non-suppressed sketch
  features with a frame and a readable curve, `used` when another feature's `sketch` / `profile` names it, listed unused
  first and stable), `fit_count` (closed and open formulas) and `turn_between`; checked against the JS under Node by
  `tests/asm_path_oracle.mjs` (9 FNV-1a hashes: curves line / polyline / closed square / circle / arc / arc + line /
  control spline, the three errors, worldPath 7 cases, worldPath nulls, pathChoices / skip / null builds, fitCount,
  turnBetween); 1 test; 152 cc-part tests. FP14.partcraft.74: `cc_part::asm_pattern` ports `asm-pattern.js` — the
  limits `MAX_COUNT` 500 / `MAX_PATTERNS` 200, `axes`, `pattern_of`, `pattern_qty`, `step_of`, `other_axis`, `rows_of`,
  `grid_total`, `cells_of` (grid places after the source minus `skip`), `path_fit`, `path_at` (the `pathStations` equal /
  distance stations the path layout needs), `pattern_matrix` (linear with the second direction, circular rotation,
  path move + turning / reverse from `worldPath` and `pathAt`) and `check` with every refusal (`mw9.err_count`,
  `err_dir`, `err_spacing`, `err_axis`, `err_angle`, `err_on_axis`, `err_kind`, `mw557.err_parallel`, `err_skip`,
  `err_skip_all`, `mw232.path.err_none` / `err_own`); `add_pattern` (validations, defaults, default names, copies with
  `hidden` / `color`), `edit_pattern` (spread merge, second-direction keys dropped when unused, skip dedupe / sort /
  filter, name empty refusal, copies added / removed, copy names and places refreshed), `sync_path_patterns`,
  `break_pattern`, `delete_pattern`, `pattern_drop` (a source takes its copies; a grid copy leaves its place in `skip`;
  linear / circular count follows copies; a spaced path copy leaves the count asked for), `place_patterns` (world map
  and instance places; copies of a gone path stay where they were), `read_patterns` (unknown kinds dropped and counted,
  ids through `take`, every rule checked, copies marked `pat`, stale marks cleared, a source that is a copy refused) and
  `is_copy`; wired into `asm::remove_instance` (pattern drop first, as the JS does) and `read_assembly` (reads
  `patterns`, removed from the verbatim list; `asm_path::world_path_lookup` added for placement); checked against the
  JS under Node by `tests/asm_pattern_oracle.mjs` (19 FNV-1a hashes: helpers, addLinear, addGrid, addCircular,
  addPath, addErrors, editLinear, editGrid, editDropCount2, editErrors, breakDelete, drops, place, placePath,
  placePathPlain, placePathGone, syncPath, read, readErrors); 1 test; 153 cc-part tests. FP14.partcraft.75: `cc_part::asm_mirror` ports
  `asm-mirror.js` — `MAX_MIRRORS` 500, `SYM_TOL` 1e-3, `FLIP_X`, `mirror_of`, `det3`, `symmetry_plane` (surface area
  moments about the area centre, Jacobi eigenvectors, candidate normals from the three axes / eigenvectors / face plane
  normals and axes, the local `bvh.js` `BoxTree` sampling with `dist_tri` and the normal-direction test, tolerance
  `max(1e-3, SYM_TOL · diagonal)`, near-zero cleaning), `sync_mirrors` (opposite-hand part remade or re-pointed, unused
  hand part dropped, material copied, `bare` part comparison, `handedOf` cleared when no mirror copies the hand part),
  `add_mirror` (source rules, plane check, hand part or same part, `insertPart` copy with `mir` / colour, `m<n>` id,
  `sym` / `set`), `mirror_set_of`, `add_mirror_sub` (members, `left` names, `auto` symmetry per part, `ms<n>` set),
  `break_mirror_set`, `delete_mirror_set`, `break_mirror` (mir removed, `handedOf` cleared when unused), `delete_mirror`,
  `mirror_drop`, `world_plane` (base axis / offset; face through `asm::plane_frame` and the world matrix), `mirror_place`
  (R·W·S), `place_mirrors` (world and copy places, `sym` refreshed from the build, `lost_symmetry` and `plane_gone`
  problems), `read_mirrors` (first 500, every rule, plane through `readers::read_plane` with feature ids, `sym` and set
  / sub kept, copies marked `mir`, bad records dropped and counted); wired into `asm::remove_instance` (`mirror_drop`
  with the hole-set drop; also the JS drop hooks `prune_couplings`, `drop_from_subs`, `drop_from_groups`,
  `drop_from_sets`, `drop_instance_from_states`, `asm_clearance::drop_instance` and `stackups[].links[].inst = null` now
  run there as in the JS) and `read_assembly` (reads `mirrors`, removed from the verbatim list); the local `bvh.js`
  `BoxTree` in `asm_clash` is `pub(crate)` for reuse; checked against the JS under Node by
  `tests/asm_mirror_oracle.mjs` (13 FNV-1a hashes: helpers det / mirrorPlace, symmetryPlane 5 builds, addHand, addSame,
  addErrors 12 cases, breakDelete, sets with auto / hand / break / delete / errors, place, placeSame, placeFace,
  placeGone, sync, read with 11 records and the mirrorOf / set queries); 1 test; 154 cc-part tests. FP14.partcraft.76:
  `asm::place_all_mut(asm, builds, builds_json)` is the mutable placement entry point: the joint walk (`place_walk`, the
  old `place_all` keeps its world-only hole-set sign) followed by `asm_pattern::place_patterns`,
  `asm_mirror::place_mirrors` (problems collected) and `asm_holeset::place_hole_sets`, which write the copies' places
  into the assembly as the JS `placeAll` does; tested in `asm::tests::place_all_mut_places_patterns_and_mirrors`
  (pattern copies, mirror copy, world and instance places, the free-instance problem); 155 cc-part tests. FP14.partcraft.77:
  `cc_part::named_views` ports `named-views.js` — `MAX_VIEWS` 100, `NAME_MAX` 80, `MAX_HIDDEN` 50000, `clean_name`,
  `list_views`, `find_view`, `unique_name` (case-insensitive taken names, `name 2` … kept inside 80), `default_name`,
  `good_cam` (finite vectors, positive half, lens, eye away from target, up not along the line), `add_view`, `rename_view`,
  `update_view`, `move_view`, `remove_view` (key dropped with the last), `clean_views`, `read_views` (whole list refused as
  `{ views: [], bad: true }` on a bad id / duplicate id / bad name / bad cam / bad hide, ids `v[1-9]\d{0,8}`, duplicate names
  made unique) and `cam_frame`; `blendFrame` waits on viewcube's `slerpView`. `cc_part::motion_trace_read` ports
  `motion-trace-read.js` — `MAX_TRACES` 50, `MAX_TRACE_POINTS` 5000, `read_traces` (id through `take`, `point` / `study` /
  `relativeTo` / `frame` / `pts` / `t` / `hidden` / `stale`, stop fields, `maxRef` from the instance and joint numbers;
  a trace whose part or joint is gone stays). `cc_part::asm_motion` ports `assembly.js`'s `read_motion_spec` (joint in
  the joint ids, clamped numbers, key / law patterns, tracks filtered and `at` checked, `stopSets` / `stopIgnore` when
  `stop` is true). Wired into `read_assembly`: `savedViews` (cleaned against instance ids), `motion`, `traces` (with
  `seq = max(maxN, maxRef) + 1`) and `pins` (unique joint ids); those keys left the verbatim list, and `mirrors` was
  removed from it too (a `.75` wiring miss where the raw file block was still copied after `read_mirrors`); checked
  against the JS under Node by `tests/asm_preserved_oracle.mjs` (10 FNV-1a hashes: consts, cleanName, goodCam, readViews,
  ops, unique, removeLast, camFrame, motion, traces); `read_assembly` test
  `preserved_views_motion_traces_and_pins_read_cleaned`; 2 tests; 157 cc-part tests. FP14.partcraft.78: `cc_part::asm_place`
  starts `asm-place.js` with `read_grids` (`readGrids`): `MAX_POSITIONS` 2000, `MAX_GRIDS` 100, ids `g\d{1,9}` unique through
  `take`, the instance in the assembly, `o` within ±1e9, `x` / `y` within ±1.000001, `sx` / `sy` in 1e-3…1e6, `nx` / `ny`
  integers 1…2000 with `nx · ny ≤ 2000`, the plane through `readers::read_plane` (feature ids up to 16 digits), the name
  with controls below 0x20 stripped and cut to 60 (or the id), the `read` flag and the cleaned fields; wired into
  `read_assembly` (`grids` read, out of the verbatim list). `re::feature_id16` added and `Ctx::has_str` (any_id) and the
  joint axis feature test use it, as the JS assembly readers do (`/^f\d{1,16}$/`); note the part-level `re::feature_id`
  still allows 9 digits where part.js `ID` allows 16 — a remaining gap. Checked against the JS under Node by
  `tests/asm_grids_oracle.mjs` (6 FNV-1a hashes: consts, empty, valid 5 with a 10-digit feature, invalid 16, dup,
  bounds); `read_assembly` test extended with a good and a bad grid; 1 test; 158 cc-part tests. FP14.partcraft.79:
  `cc_part::stackup` starts `stackup.js` with `LIMITS` (50 stacks / 100 links / 1e6 mm / 1e4 tol / 80 label / 60 name /
  8 outputs), `SOURCES`, `unit`, `is_vector` and `read_stackups` (`readStackups`: per stack a direction or outputs, links
  with nominal / up / lo / sign / sens / source / ref / dir / ang, output and stack specs with partial bounds and the
  min > max refusal, ids `l\d{1,6}` / `o\d{1,6}` / `s\d{1,6}` or renumbered, `gap`, names cut and defaulted, instance
  membership, at most 100 links / 8 outputs / 50 stacks); wired into `read_assembly` (`stackups` read; `grids` was still
  in the verbatim list after `.78` and is now removed too, so a wholly invalid block leaves no key behind); checked
  against the JS under Node by `tests/asm_stackups_oracle.mjs` (4 FNV-1a hashes: consts, unit, isVector, read with 5
  cases); the `read_assembly` test now covers a good and a bad stack-up and the all-invalid blocks; 1 test; 159 cc-part
  tests. FP14.partcraft.80: `cc_part::viewcube` starts `viewcube.js` with `basis`, `slerp_view` and `view_angle` (the
  frame quaternion from the basis, the eased shortest-arc slerp, `qrot`, the degenerate up fallback) and
  `named_views::blend_frame` (`blendFrame`) is ported on top of it (the turn from `slerpView`, the target slid with the
  same eased `s`, the half height scaled by `pow(b.half / a.half, s)`; `t ≥ 1` copies b whole); the part-level
  feature-id width gap is closed: `re::feature_id`, `face_name` and `body_id` now allow 1–16 digits as `part.js` `ID` /
  `NAME_RE` and `brep.js` / `bodies.js` do (`feature_id16` delegates to `feature_id`, the re test updated; the assembly
  readers' `has` and the joint axis check were already 16). Checked against the JS under Node by
  `tests/asm_viewcube_oracle.mjs` (5 FNV-1a hashes: basis on 7 frames incl. the up-along-sight fallback, slerp 11 turns
  incl. opposite and identical, viewAngle 4, blendFrame 8, camFrame 3); 1 test; 160 cc-part tests. FP14.partcraft.81:
  `cc_part::code_template` starts `code-template.js` — `KIND`, `TARGETS`, the limits (`MAX_TEMPLATE` 200000, `MAX_FIELDS`
  60, `MAX_OPTIONS` 2000, `MAX_CODE` 200, `MAX_DEPTH` 3, `MAX_TEMPLATES` 40), `check_template` (text or object; `too_big`,
  `not_json`, `shape`, `not_template`, `version`, `no_name`, `bad_target`, `no_fields`; standard family, generator
  generator / script (`lang: 'craft'`, text ≤ 100000), partfile file and part as text or compact JSON ≤ 150000; fields:
  `field_shape`, `too_many_fields`, `bad_kind`, text ≤ 80 non-empty, number (`sets` regex, min / max / step / scale,
  decimals / digits 0…12, unit ≤ 12, min > max), choice (`sets`, 1…2000 options, code ≤ 40 non-empty, string or finite
  number value, `dup_code`), group (depth < 3, non-empty fields, optional default true); cleaned template key order) and
  `read_templates` (array, first 40, valid, unique names) — wired into `read_assembly` (`codeTemplates` read, out of the
  verbatim list). Open in that module: `readCode` / `writeCode` / `matchCode` / `readCodePart` / `flatFields`; the part
  reader's `codeTemplates` is not wired yet. Checked against the JS under Node by `tests/asm_code_template_oracle.mjs`
  (4 FNV-1a hashes: consts, top 52 cases, fields with shape / number / choice / group / tooMany / text60 / nestedShape,
  readTemplates 6 cases); `read_assembly` test extended; 1 test; 161 cc-part tests. FP14.partcraft.82: `cc_part::laser`
  starts `laser/laser-model.js` — `FORMAT`, `VERSION`, `MODES`, `ORDER`, `MAX_MORE`, `MORE_MODES`, `KERF_SIDES`,
  `TAB_LENGTH`, `LEADS`, `DIRS`, `DITHER_NAMES`, `DEFAULTS` (all seven modes), `default_machine`, `new_layer`,
  `clean_lines` (laser-controllers) and `clean_job` with `clean_op`: the JS `Number`-coercing `fin`, `txt` controls to
  spaces; per mode cut (kerf / kerfSide / tabs / leadIn / leadOut / pierce / overcut / perf), score (leads, overcut),
  engrave, fill / offsetfill (interval, angle, bidirectional, overscan; crosshatch), image (dither, threshold, gamma,
  invert, levels, minPower, skipGap, the halftone / newsprint screens' lpi / screenAngle / spot, mask, depth), zOffset /
  zStep; `more` operations (up to 3, allowed modes, `together`); machine (defaults, zAxis fields, plasma fields and
  touchOff, controllers marlin / smoothie / plain sMax fallback, startLines / endLines, rotary roller / chuck); layers
  (500, named unique), origin, starts, tabAt, order, place and register. Wired into `read_assembly` (`laser` read when its
  layers are non-empty, out of the verbatim list; the part reader's `laser` is not wired yet). Open in that module:
  laser-plan / laser-gcode / laser-image (its DITHER/SCREEN constants are embedded in `laser`). Checked
  against the JS under Node by `tests/asm_laser_oracle.mjs` (7 FNV-1a hashes: consts, newLayer, defaultMachine, basic,
  machine 15 cases, layers 22 cases, extras 12 cases); `read_assembly` test extended; 1 test; 162 cc-part tests. FP14.partcraft.83:
  the part reader (`part::read_part`) now reads `codeTemplates` through `code_template::read_templates` (after material,
  before bodyInfo, as `part.js` does) and `laser` through `laser::clean_job` (before rollback), each written only when
  non-empty after cleaning; tested in `part::tests::part_reader_reads_code_templates_and_laser` (good and all-invalid
  blocks). Other `part.js` file blocks still not read by `part::read_part` (`props`, `mate`, `stdPart`, `codePart`,
  `addonBodies` / `addonData`, `refpics`, `fileColours`, `exportVisibleOnly`, `folders`, `expects`, `link` — `stock` is now
  read); the
  relative read order of the existing optional keys also still differs in places from `part.js`. 1 test; 163 cc-part
  tests. FP14.partcraft.84: `cc_part::laser` now covers the rest of `laser-model.js` — `job_for` (`jobFor`), `s_value`
  (`sValue`, with the controller forms' `sRange`: smoothie's thousandths, the machine's own `sMax` else), `rotary_scale`
  (`rotaryScale`, JS number coercion for diameters), `rotary_circumference`, `layer_ops` / `set_layer_ops`,
  `burn_order` (`burnOrder`: listed order first, then each layer's earliest mode rank and the drawing order, NaN order
  differences falling through), `move_in_order`, `settings_of`, `paste_settings` (SHARED / LINES keys, mixed modes,
  `noOps`, a picture layer's own mask removed), `sent_state`, `turn_all_off`, `put_back` (memory only when an off layer
  is in it; else cut layers unless `keepOff`) and `only_this` (the earlier layers remembered; an off target restored or
  made a cut layer). Checked against the JS under Node by `tests/asm_laser_rest_oracle.mjs` (10 FNV-1a hashes: jobFor,
  sValue 9, rotary 10, ops 3, order 10, settings 4, paste 8, sent 4, allOff 9, onlyThis 11); 1 test; 164 cc-part tests.
  FP14.partcraft.85: `cc_part::code_template` is complete for `code-template.js` — `flat_fields`, `read_code` (the
  template cleaned or raw when it does not check; text pieces with the flex whitespace rule and case folding; the NUM
  prefix with `fix` to 12 significant digits × scale; min / max / step; choice alternatives longest code first with
  backtracking; optional groups present then absent; the deepest-or-latest failure `at` as a UTF-16 offset;
  `expect_text` / `bad_number` / `out_of_range` / `bad_step` / `bad_choice` / `extra_text` / `empty`; text longer than
  `MAX_CODE · 4` refused), `write_code` (missing values undefined / null / empty; optional groups left out when a value
  is missing; `number_text` with scale, `decimals` and zero-padded `digits`; strict value match for a choice;
  `missing_value` / `out_of_range` / `bad_step` / `no_code`), `match_code` and `read_code_part` (code ≤ 200, template
  checked, values kept only for SETS keys and finite numbers or strings ≤ 200). Checked against the JS under Node by
  `tests/asm_code_template_code_oracle.mjs` (5 FNV-1a hashes: flat, read 32 cases, write 20, match 5, part 8); 1 test;
  165 cc-part tests. FP14.partcraft.86: `cc_part::topo_refs` starts `topo-refs.js` with `MAX_REFS` 20, `KINDS`,
  `clean_ref` (NAME `[A-Za-z0-9_.:@~#|?-]{1,400}`, point within ±1e7, the kind check, `r6` rounding, sorted edge faces
  joined as the name, vertex), `kind_of_ref` and `features_of` (`re::name_features`); `cc_part::part_notes` starts
  `part-notes.js` with the limits (text 2000, notes 2000, replies 20), `clean_on` (sketch feature `f\d+` and item
  `[A-Za-z0-9_.-]{1,40}`; face / edge / point through `topo_refs::clean_ref`, point → vertex; `inst` cut to 40),
  `clean_notes` (broken notes dropped; id `[A-Za-z0-9_-]{1,24}` unique, n positive integer unique, text controls below
  0x20 except tab / newline to spaces cut to 2000, at rounded to 6 places, by 60, date `YYYY-MM-DD`, `done` / `lost`
  truthiness, `ai` only when true, replies up to 20 with trimmed text / by 60 / ISO time; clashing ids `n<seq>` and
  numbers renumbered) and `clean_asm_notes` (a note's `on` must carry a truthy `inst`); wired into `read_assembly`
  (`notes` read, out of the verbatim list — `stock` and `drawing` remain verbatim) and `part::read_part` (`notes` before
  `laser`); both reader tests extended with good and bad notes. Open in those modules: following a rebuild — done in FP14.partcraft.96. Checked against the JS under Node by
  `tests/asm_notes_oracle.mjs` (5 FNV-1a hashes: consts, cleanRef 17 cases, on 22 cases, notes 9 cases, asmNotes 4
  cases); 1 test; 166 cc-part tests. FP14.partcraft.87: `cc_part::part_notes` gains the editing helpers — `by_id` (id or
  number, strict), `add_note` (text cleaned and trimmed, `notes.err.empty` / `notes.err.many` / `notes.err.where`; next
  `n<seq>` id and next number; `at` rounded to 6 places; by 60; date as `YYYY-MM-DD` or today UTC; `done` / `lost` false;
  `ai` when truthy; appended to a fresh notes array), `edit_note` (text / done / ai, empty text refused, ai off removes the
  key), `add_reply` (trimmed text, 20 replies limit, by 60, date or now UTC, appended), `remove_note` (key removed with the
  last note), `renumber` (stable by number, 1…n, returns the count), `counts` (open / done / lost / all plus `extra`),
  `state_of` and `filtered` (filter `all` / `open` / `done` / `lost`, a non-string or null filter lets nothing through;
  query trimmed and lowercased against text, by, the number text and `partName`; own notes sorted by number, `extra`
  after in its own order). The UTC `today()` / `now_time()` helpers are implemented locally. Checked against the JS under
  Node by `tests/asm_notes_edit_oracle.mjs` (8 FNV-1a hashes: byId, add, edit, reply, remove, renumber, counts, filtered
  14 cases); 1 test; 167 cc-part tests. FP14.partcraft.88: `cc_part::part_notes` gains `nearest_on` (`nearestOn`: vertex
  at; face projection onto its plane with `n`, else at; edge circle nearest with the zero-radius fallback and the
  `q / l · r` arithmetic order; segment clamped `u` with the degenerate `L2 < 1e-18` → 0) and `sketch_holds`
  (`sketchHolds`: a sketch feature id + type, an absent / falsy item or `O` holds; a missing sketch or a non-array
  `entities` holds; an entity or text id equal to the item holds). Checked against the JS under Node by
  `tests/asm_notes_follow_oracle.mjs` (2 FNV-1a hashes: nearest 13 cases, holds 11 cases); 1 test; 168 cc-part tests.
  FP14.partcraft.89: `cc_part::stackup` gains the analysis of `stackup.js` — `GDT_CHAR`, `ISO2768` (ranges and the f / m /
  c / v tables), `normal_tail` (the erfc coefficients), `analyze` (sign × sensitivity, mean and ± tolerance, worst case
  and RSS, per-row shares and rank sorted by RSS share then worst-case share, spec with missing sides as ±∞: `wcOk` /
  `rssOk` within 1e-12, `below` / `above` / `ppm`, and the zero-sigma rules), `from_picks` / `from_picks3` (default and
  given part / interface labels, the instance kept when the pick is on one part or null, 1e-9 rounding, 3-D direction),
  `directions_for` (string letters, degrees, arrays, names, the axis map, an unknown letter's direction left out),
  `projected` (unit directions, sensitivity · d, a swing link per angle with its axis, nominal, up / lo and label),
  `analyze_vector` (gap vector, default xy outputs, the resultant gap output when its length > 1e-9, every output
  analyzed) and `from_gdt` (JS number coercion for the tolerance, half the zone, the `stack.gdt.*` words and the bonus
  word for M / L). `general_tol` too (ISO 2768 class with the word-boundary / `H K L` rules and tables, ±, `+u/-l`,
  the unicode minus and comma, limits). Checked against the JS under Node by `tests/asm_stackup_analysis_oracle.mjs` (10
  FNV-1a hashes: consts, normalTail 8, analyze 9 cases, fromPicks 5, directions 8, projected 5, analyzeVector 4,
  fromPicks3 4, gdt 24, generalTol 44 cases); 1 test; 169 cc-part tests. FP14.partcraft.90: `cc_part::stackup` is complete
  for `stackup.js` — `csv` and `csv_vector` (`csv`, `csvVector`) with `csv_cell` (the `= + - @ tab CR` guard and RFC 4180
  quoting), `f4` (`+v.toFixed(4)`, non-finite empty), the `stack.csv.*` / `stack.r.*` / `stack.source.*` / `stack.col.swing`
  / `stack.out.gap` catalog texts, the default and given instance-name callback, the BOM and CRLF endings, and the vector
  rows with each link's raw direction, swing half range `(up − lo) / 2` and per-direction WC / RSS blocks. Checked against
  the JS under Node by `tests/asm_stackup_csv_oracle.mjs` (6 FNV-1a hashes: csv, csvCustom, vector, vectorCustom,
  vectorGap, csvEmpty); 1 test; 170 cc-part tests. FP14.partcraft.91: `cc_part::nest` starts `nest.js` with the geometry
  helpers `flatten` (arcs as chords by sag, the centre and step count), `loop_area` (bulges exact) and `region_area`
  (outline less holes); `cc_part::nest_stock` starts `nest/nest-stock.js` with `STOCK_FORMAT`, `STOCK_VERSION`, `STATUSES`,
  the limits (20000 items, 40 loops, 20000 points, 80 text), `new_stock`, `stock_id` (`R-` and four-digit padding) and
  `clean_stock` (the stock format check; unique integer numbers 1…9999999; loops cleaned with the JS `Number` rule
  accepting numeric strings and null as 0, bulge default 0 within ±1e3, 3…20000 points; region area > 0; the outline's
  box from `flatten` with sag 1e-3 and the loops moved to the lower left origin; material / thickness / created /
  source job, sheet floor, parent integer / status whitelist / usedIn / note; `next = max(max + 1, floor(next or 1))`).
  Wired into `read_assembly` (`stock` read when its items are non-empty, out of the verbatim list — only `drawing` stays
  verbatim) and `part::read_part` (`stock` before `laser`), tested in `asm::tests::stock_reads_in_assembly_and_part` and
  `nest_stock::tests::stock_matches_the_js_under_node`; checked against the JS under Node by `tests/asm_stock_oracle.mjs`
  (4 FNV-1a hashes: consts, flatten 9 cases, areas 9, stock 17 cases); 2 tests; 172 cc-part tests. FP14.partcraft.92:
  `cc_part::asm_drag` starts `asm-drag-solve.js` with `DRAG_TOL` 1e-4, `DRAG_MAX_ITER` 60, `DRAG_MAX_MS` 60,
  `read_pins` (strings in the joint set, once each, in order), `is_pinned` / `set_pinned` (strict id match; a repeated pin
  not added; the key goes with the last pin), and `path_joints` (from `asm::joint_tree`'s parent / child / joint records,
  the child map's last entry wins, the path prepended parent-first, null when the chain does not end at the grounded
  instance, an empty list for the grounded part itself and the empty-assembly case). Checked against the JS under Node
  by `tests/asm_drag_pins_oracle.mjs` (5 FNV-1a hashes: consts, readPins 5 cases, pinned 9 states, paths 6 cases, the
  assembly fixture); 1 test; 173 cc-part tests. FP14.partcraft.93: `cc_part::asm_links` gains the `asm-links.js` core —
  `file_hash` (`fileHash`: the part cleaned through `readPart(toJSON(…))` with `seq` / `formatVersion` removed, then
  `hash_of`), `link_of`, `is_edited` (a truthy `local` and a hash that differs), `list_links` (rows by file in first-seen
  order: file, name, pids, instance copies, edited, state ranked current < unchecked < noaccess < missing < changed; the
  first pid sets the state, later ones only raise it), `touch_link` with the private `stamp` (file cut to 300, hash /
  local, a truthy `at` cut to 40, `size` only when a finite number; each option falls back to the old value when nullish),
  `break_link` (link deleted, false when there is none) and `seen_of` (the file text read back to `{ hash, part }`, else
  `{ missing, bad }`). Open in that module: the replace / relink / link-instance plans (`planLinkUpdate`,
  `applyLinkUpdate`, `relink`, `planLinkInstance`, `applyLinkInstance`, `linkAsIs`, `insertLinkedPart`) which wait on
  `asm-replace.js`. Checked against the JS under Node by `tests/asm_links_oracle.mjs` (10 FNV-1a hashes: hashes, links,
  edited, listNoSeen, listSeen, listEmpty, listOther, touch 7 values, break, seen 6 cases); 1 test; 174 cc-part tests.
  FP14.partcraft.94: `cc_part::laser` also covers the whole of `laser/laser-controllers.js` — `CONTROLLERS`, `FORMS` (with
  `forms_json`), `form_of` (the controller form or grbl), `is_grbl`, `s_range` public (smoothie in thousandths, else the
  machine's `sMax`), `power_word` (smoothie `toFixed(3)` trimmed, else `String(s)`), `top_power` (`word` / `range`), `can_do`
  (`ctl-no-dynamic` / `ctl-no-lasermode` / `ctl-no-frame`) and `clean_lines` (already shared with `cleanJob`). Checked
  against the JS under Node by `tests/asm_laser_controllers_oracle.mjs` (8 FNV-1a hashes: consts, formOf 8 cases, isGrbl
  6, sRange 5, powerWord 20, topPower 5, canDo 16, cleanLines 10); 1 test; 175 cc-part tests. FP14.partcraft.95:
  `cc_part::topo_refs` is complete for `topo-refs.js` — `tables(regen)` (face records with type / area / n / axis / r,
  edge records with sorted face names, a / b / at rounded to 6 places, len / type / circ, the vertex table merging edge
  ends within `POINT_Q` 1e-4 named by the faces around them with their edges), `ref_of` (the error message for a bad
  kind), `find` (the same name, nearest `at`, strict `<` so a tie keeps the first), `nearest` (within, `≤` so a tie keeps
  the later), `describe` (face / edge / vertex records with the optional fields as the JS omits or includes them) and
  `resolve_list` (feature ids mapped to the last index; early only when every feature id the name needs is present and
  before `ownIndex`; a resolved record is merged into `{ ref, found, ...describe }`; otherwise `{ ref, found: false }`
  with `later: true` when not early). Checked against the JS under Node by `tests/asm_topo_refs_oracle.mjs` (6 FNV-1a
  hashes: tables, empty 3 cases, refOf 4, find + nearest 10, describe 6, resolve 6); 1 test; 176 cc-part tests. FP14.partcraft.96:
  `cc_part::part_notes` is complete for `part-notes.js` — `resolve_items` (sketch notes through `sketch_holds`; geometry
  through `topo_refs::tables` / `find` and `nearest_on` rounded to 6; `lost` strict comparison on the sketch branch but
  truthiness on the missing-record branch; found records clear `lost`, move `at` and set `on.ref.at` to the record's
  `at`; nothing judged when no face is named), `resolve_notes` (only the notes without `on.inst`, `only` indexing that
  filtered own list), `resolve_asm_notes` (the `buildOf` callback gives `{ part, regen }` or null; a gone instance or
  missing `on.inst` loses the note; `regen` null or nameless skips geometry; sketch notes checked on the built part),
  `part_notes_in` (read-only rows with `on.inst`, `ro`, `inst`, `key`, `partName` = instance name or entry name,
  `label`), `on_label` (`notes.on.*` with the feature name or its type, the edge's first face feature) and `notes_csv`
  (sorted by `n`, `extra` appended, the `= + - @ tab CR` guard and quoting, `notes.csv.*` / `notes.state.*` texts, CRLF
  and no BOM). Checked against the JS under Node by `tests/asm_notes_resolve_oracle.mjs` (11 FNV-1a hashes: resolve,
  resolveOnly, resolveNoRegen, resolveNoNames, resolveEmpty 3 cases, items incl. an `only` subset, asmNotes 3 cases,
  partNotes, onLabel 9 cases, csv, csvEmpty); 1 test; 177 cc-part tests. FP14.partcraft.97: `part::read_part` reads four
  more small keys — `fileColours` (kept only when exactly `false`), `exportVisibleOnly` (kept only when exactly `true`),
  `measureUnits` (`read_units`; stored even for plain mm, unlike `sizeUnits`, placed before it) and `nozzle` (a strict
  finite number 0.1…2, placed before `rollback`); `fileColours` and `exportVisibleOnly` sit after `bodyInfo`. Checked
  against the JS under Node by `tests/asm_part_extra_oracle.mjs` (7 FNV-1a hashes: base, fileColours 6 raw files, export
  6, nozzle 10, measure 12, size 5, all combined); 1 test; 178 cc-part tests. FP14.partcraft.98: `part::read_part` reads
  `combView` (after `resolution`: a truthy object or array; `len` clamped 0.02…0.5, default 0.1; `dens` rounded 8…256,
  default 64), `mirrored` (only `true`), and after `sizeUnits` four keep-validators in the JS file order: `webPage`
  (`clean_web_page`: `mode` sliders / configs, up to three picks with a non-empty name (controls removed, 80), finite
  `min` / `max` with |x| ≤ 1e12 and integer `steps` 2…12, up to 500 non-empty configs; null when nothing usable),
  `paramSweep` (`clean_param_sweep`: specs with a non-empty name, at most two, name 40 / start 40 / end 40 / steps 6 /
  list 2000 texts with controls removed and `?? ''` for null, safe text for other values, `mode` list else range; null
  when none), `deleted` (`clean_deleted`: the last 50 entries; id `d` + 1…9 digits unique; `at` a string of at most 40
  UTF-16 units parsed as an ISO date or date-time (Z or ±HH:MM, date-only is UTC) and written back as JS
  `toISOString` with milliseconds and Z; 1…500 items, each feature an object with id `f` + 1…16 digits and string type
  and name, its JSON text at most 400000 UTF-16 units, `after` a valid f-id or null, `index` an integer 0…99999 or 0;
  a bad item drops the whole entry) and `exportOnSave` (`clean_export_on_save`: object, not array; formats kept in the
  canonical step / stl / 3mf / pdf / dxf order once each; pattern with `\`, `/` and controls removed, trimmed, 120;
  `{name}` unless it holds `{name}` or `{sheet}`; `on` only when true and a format is kept; stored only when on).
  Checked against the JS under Node by `tests/asm_part_keep_oracle.mjs` (7 FNV-1a hashes: combView 12 raw files,
  mirrored 5, webPage 10, sweep 7, exportOnSave 13, deleted 8 (including the 52-entry last-50 window and every
  validation), all combined); 1 test; 179 cc-part tests. FP14.partcraft.99: `part::read_part` reads `savedViews` between
  `paramSweep` and `deleted` — through `named_views::read_views` (a list that is not right is left out; the UI note is not
  kept on the part), a non-empty list is set and cleaned with `clean_views`, whose body filter keeps a body id only when
  every `re::body_features` id it names is a feature of the file and whose sketch filter keeps only feature ids (the
  hide lists of each view lose what is gone). Checked against the JS under Node by `tests/asm_part_views_oracle.mjs`
  (6 FNV-1a hashes: views, two views, duplicate names, all-hidden, 11 raw list cases, combined key order
  webPage → paramSweep → savedViews → deleted → exportOnSave); 1 test; 180 cc-part tests. FP14.partcraft.100:
  `part::read_part` reads `codePart` (through `code_template::read_code_part`, before `codeTemplates`), each feature's
  `buildWhen` (`clean_when`: a string only, controls incl. 0x7f as spaces, trimmed, cut to `LIMITS.expr` 1000; stored after
  `suppressed`) and `printFindings` (`clean_kept`: `height` with the JS numeric coercion so a numeric string passes and the
  raw value is kept, 0 < height ≤ 1e4; `items` an array, up to 100 kept; kinds island / tip / lift / weak / bridge with
  their fields all strict numbers 0…1e12; a tip's reason tall or outside; each item `{ kind, z, reason?, fields… }` in
  KEPT_FIELDS order; placed after `exportOnSave` and before `notes`). Checked against the JS under Node by
  `tests/asm_part_more_oracle.mjs` (4 FNV-1a hashes: codePart 9 raw files, buildWhen 8 features, printFindings 13 raw
  files, all combined with `nozzle`); 1 test; 181 cc-part tests. FP14.partcraft.101: new `cc_part::expect` starts
  `expect.js` with the constants (`EXPECT_KINDS` eight, `EXPECT_OPS` six, `MAX_EXPECTS` 100, `MAX_NOTE` 200,
  `DEFAULT_TOL` 1e-6) and `clean_expects` (the clean list; the warnings are UI words and are not kept on the part): an
  array only, at most 100 kept, kind and op whitelists, `side` = a trimmed non-empty `expr` (≤ 1000 UTF-16 units,
  `expr::parse` with no names) else a strict finite number with |x| ≤ 1e12, `between` needs both sides, keys in order
  `id, kind, op, value | expr, [value2 | expr2], [tol], [note]`, `tol` only on `=` when present and not null (strict
  finite 0…1e12, else the entry is dropped), `note` cleaned with controls as spaces, trimmed, 200, explicit ids matching
  `/^[A-Za-z0-9_-]{1,24}$/` and unique, unnamed ones `e1`, `e2`, … skipping taken ids. `part::read_part` reads `expects`
  before `notes` and stores a non-empty list. Measuring / checking / `shown` / `describe` in expect.js are still open.
  Checked against the JS under Node by `tests/asm_part_expects_oracle.mjs` (9 FNV-1a hashes: basic 6 raw files, valid 11
  expectations, dropped 20, exprs 11, notes 5, many 105 → 100, ids 9, partial 3, none); 1 test; 182 cc-part tests. FP14.partcraft.102:
  `cc_part::expect` gains the checking half of `expect.js` — `shown` (8 significant digits, else 10, with the 1e-9 slack),
  `describe` (the right side as typed; `?` when a variable cannot be worked out; `expect.between` for ranges and
  `expect.within` for `=` with a tolerance), `check_expects(expects, values, vars)` (an unmeasured or null value gives
  `ok: null` with `expect.nm.mass` / `expect.nm.wall` / `expect.nm.solid`; an unresolvable side gives `ok: false` and
  `expect.text.cannot`; `<`, `<=`, `>`, `>=` with the 1e-9 slack on the right, `=` with the given tolerance or
  `max(DEFAULT_TOL, DEFAULT_TOL · |a|)`, `between` on the sorted limits ± 1e-9 · max(1, |lo|, |hi|); texts
  `expect.text.ok` / `expect.text.fail` carry `formatNumber(shown(value))`), `failed` (`ok === false`) and
  `side_from_text` (`String(text ?? '').trim()`, `expect.err.empty`, a literal (finite, |x| ≤ 1e12, else `expect.err.big`),
  an expression parsed with the given names or `{ error }`). Still open in expect.js: `measureFor`, `wallOf` and
  `evaluateExpects` (they wait on the solid's stats and print-walls.js). Checked against the JS under Node by
  `tests/asm_expect_check_oracle.mjs` (6 FNV-1a hashes: shown 12 values, describe 3 × 8, check 7 calls, checkMore 3,
  failed, sideFromText 17 cases); 1 test; 183 cc-part tests. FP14.partcraft.103: two small whole modules and their part keys —
  `cc_part::sheet_limits` (sheet-limits.js complete: `default_rows` with the three starting rows, `default_limits`,
  `clean_sheet_check` — rows up to 40 with `r` 0…100 and `f` / `h` 0…1000 strict numbers, `name` with controls 0x00–0x1f
  as spaces cut to 60, no rows → null, `stock` `{ w, h }` each 0.01…1e6 strict or null, `use` an integer in the rows or
  0 — `limits_of` and `row_of`) and `cc_part::make_rules` (make-rules.js complete: `DIR_KEYS`, `dirs_json`,
  `default_sets` Machining / Molding general, `clean_limits` with the JS `Number` coercion and clamped ranges (molding:
  `pull` a known direction else `+z`, draft 0…45, wallMin 0…1000, wallMax at least wallMin up to 10000, radius 0…1000;
  machining: cutter 0.01…1000, reach 0.01…10000, wall 0…1000, depthRatio 0.1…1000, `dirs` = `'fewest'` or the known
  names once each in order, else the six; any non-molding kind takes the machining branch), `clean_sets` (object entries,
  kind molding / machining, name controls as spaces trimmed 80, unique per kind, at most 40), `all_sets` and
  `set_by_name`). `part::read_part` reads `sheetCheck` and `makeRules` after `expects` (before `notes`). Checked against
  the JS under Node by `tests/asm_part_sheet_rules_oracle.mjs` (10 FNV-1a hashes: sheetConsts, sheetClean 19 raw files,
  sheetHelpers 6, rulesConsts, limits 15, sets 6, allSets 6, partSheet 6, partRules 7, partAll with `codePart` +
  `expects`); 1 test; 184 cc-part tests. FP14.partcraft.104: print clearance and the follow fields of `threads.js` —
  `cc_part::threads` gains `PRINT_CLEARANCE_MAX` (2), `good_print_clearance` (strict number 0…2), `followers` (features
  with a truthy `followClearance`, less those with a params link on `<id>.clearance`), `hole_followers` (type `hole`,
  `followHole === true`, kind not `tapped`), `hole_made` (`d` and each numeric `cboreD` / `csinkD` / `farD` / `nutAF`
  larger by twice `holeGap` when it follows with a positive gap; the same feature otherwise), `made_size`,
  `read_hole_gap` (`followHole` not true ignored; else `holeGap` strict 0…2 or `thread.file.bad.clearance`; sets
  `followHole` and `holeGap`), `sync_clearance` (`value` falls back to `part.printClearance`, `hole_value` to `value`;
  strict number compares; sets `clearance` and `holeGap`; counts changes) and `set_print_clearance` (None removes, 0 when
  absent, else deletes and syncs `DEFAULT_CLEARANCE` with holeGap 0; a number must be finite 0…2 or `Bad print clearance
  <n>`). The readers now keep `followClearance === true` on threads and modelled holes and `read_hole_gap` runs after
  `read_hole_thread` in the hole branch. `part::read_part` reads `printClearance` (good, 0…2) after `nozzle` and syncs
  the features. Checked against the JS under Node by `tests/asm_part_clearance_oracle.mjs` (13 FNV-1a hashes: consts,
  goodPrintClearance 11, holeMade 9, madeSize 5, followers / holeFollowers lists, followersLink 3, readHoleGap 8, sync 6,
  setPrintClearance 8, partClear 9 raw files, partLink, partHoleGapBad error, partThread); 1 test; 185 cc-part tests.
  FP14.partcraft.105: new `cc_part::print_lists` starts `print-lists.js` with `MAX` (200), `KINDS` (eight), `clean_printer`
  (name `String(name ?? '')` with controls 0x00–0x1f and 0x7f as spaces, trimmed, 60; a bed of three strict 10…5000
  numbers; kind resin else filament; shape round else rect; origin centre else frontleft; nozzles strict 0.1…2, first
  eight then once each; nozzle = the given number when it is in the list, else the first, omitted when none; key order
  name, bed, shape, origin, nozzles, [nozzle], kind), `clean_material` (name; density 100…30000 required; kind
  whitelisted else other; price 0…100000 else 0, shrink 0…20 else 0, wall 0.1…10 else 0.8), `clean_choice` (object, not
  array; the printer without its nozzle; `nozzle` from the raw value 0.1…2 else the printer's; the material; `bodies` an
  object, at most 2000 entries, ids `/^[\w.:-]{1,40}$/` with a clean material each; nothing → null) and `choice_nozzle`
  (`nozzle` ?? printer.nozzle ?? printer.nozzles[0] ?? null). `part::read_part` reads `printChoice` after `nozzle`
  and before `printClearance`, storing a non-null result. The rest of print-lists.js (lists file, lists clean/load/save,
  keepChoice / choiceState / updateChoice, bed fit, masses and costs, weights, list edits) is still open. Checked against
  the JS under Node by `tests/asm_part_print_choice_oracle.mjs` (7 FNV-1a hashes: consts, cleanPrinter 29 raw entries,
  cleanMaterial 19, cleanChoice 17, choiceNozzle 8, partChoice 7 raw files, partAll with a following thread + `nozzle` +
  `printChoice` + `printClearance`); 1 test; 186 cc-part tests. FP14.partcraft.106: `cc_part::print_lists` is complete
  for `print-lists.js` — `LISTS_KEY`, `MY_PRINTER`, `clean_lists` (input first 1000 entries, names unique by lowercase
  name, at most `MAX` 200 each), `lists_file_text` (the pack with format `partcraft-printers`, version 1, one-space
  pretty JSON and a final newline), `read_lists_file` (a string of at most 400000 UTF-16 units, parsed and format
  checked, cleaned, `"bad"` / `"empty"` errors, the file's entries first then existing ones not the same, `n`), `load_lists`
  / `save_lists` (through storage callbacks: a missing storage, a missing getter or a refusing setter stands for the JS
  thrown error → empty lists / false), `keep_choice` (printer by lowercase name without its nozzle, `nozzles` copied,
  `nozzle` = the asked value when it is in the list else the printer's default, material copied; `{}` when nothing
  found), `choice_state` (none / missing / same / differs comparing the stored and listed entries without the nozzle
  through sorted-key JSON), `update_choice`, `effective_bed`, `body_material`, `body_own_material`, `group_by_material`
  (first-met material groups), `mass_and_cost` (`r6` grams and cost, null when no material or bad volume; unknown
  density / price give NaN written as null), `fits_bed` (rect either way round, round by the footprint diagonal, 1e-6
  slack), `weights` (rows `{ material, volume, grams, cost }`; bodies all with finite volume else the total fallback;
  body own material else the part's else null), `migrate_bed`, `add_entry` / `change_entry` / `remove_entry` (put: one
  entry per lowercase name, unchanged when a repeated name is added, capped at 200; removal case-insensitive). Checked
  against the JS under Node by `tests/asm_print_lists_oracle.mjs` (16 FNV-1a hashes: consts, cleanLists 10 raw lists,
  fileText 3, readFile 11, keep 8, choiceState 7, updateChoice 3, beds 3, bodies 8, groups 3, mass 8, fits 11, weights
  10, migrate 6, edits 12, storage loads 5 + saved 6); 1 test; 187 cc-part tests. FP14.partcraft.107: `cc_part::mate_read`
  ports `mate-read.js` — `MATE_INTO` (hole / shaft), `MATE_JOINTS` (rigid / revolute / cylindrical), `read_mate` (into and
  joint in the lists, dmin / dmax in 1e-3..1e6 with dmax ≥ dmin, the face through `readers::read_plane`, angle in
  −3600..3600 else 0, offset in ±1e6 else 0, axis `f\d{1,16}` with a whole index 0..9999 else `at` of three numbers
  within ±1e9, thread 1e-3..1e5) and `read_std_part` (family `[a-z0-9-]{1,30}`, size a string of at most 30 UTF-16
  units, length 1e-3..1e5, `thread: 'modelled'` with clearance 0..5, `check` through `clean_check`); `cc_part::fastener_check`
  starts `fastener-check.js` (`CLASSES.metric` / `.inch`, `CONDITIONS`, `SHARE`, `PROOF_OF_YIELD`, `WRENCH`,
  `MIN_ENGAGE_D`, `SHEAR`, `KSI`, `TAPS`, `default_class`, `series_of_class`, `class_data` for the metric grades (the
  `([1-9]|1[0-2])\.([1-9])` rule fixed for 10.9 / 12.9) and stainless A2 / A4, `stress_area`, `clean_check`; `check_screw`
  open); `cc_part::refpic` (`MAX_PICS` 24, `MAX_PIC_BYTES` 3 MB, `MAX_TOTAL_BYTES` 7 MB, `MAX_SIDE` 8192, `plane_frame`,
  `clean_pics` — ids `[A-Za-z0-9_-]{1,32}`, data URLs png / jpeg / webp, pixel sides, plane, numbers, opacity 0.05–1,
  names cut to 80, the `dropped` reasons `shape` / `count` / `data` / `size` / `pixels` / `plane` / `numbers`; the rest of
  `lib/refpic` open) and `cc_part::refpic_file` (`uses_ref_pics`, `pics_of`, `set_pics`, `read_ref_pics` reading at most
  48 data entries, duplicate ids / missing images / bad data counted, and `take_dropped`, the JS module counter as an
  atomic); `part::read_part` reads `mate` and `stdPart` (ORS4.16) and `refpics` / `refpicData` (MW.206); checked against
  the JS under Node by `tests/asm_part_mate_refpic_oracle.mjs` (11 FNV-1a hashes: consts, mate 31 raw, std 27,
  planeFrame 9, cleanPics 10, refFileHelpers, refFileRead 8 cases, take, partMate 6 files, partRefpics 4, partCombined);
  1 test; 188 cc-part tests. FP14.partcraft.110: `cc_part::asm_print_plate` ports the pure core of `asm-print-plate.js` —
  `down_rot` (norm, the identity / half-turn / shortest turn about n × −Z with the skew matrix, rotZ quarter turns
  including negative and > 4 turns), `suggest_down` (triangle normals and areas clustered by rounded 60 × normal and
  offset within max(diag·1e-4, 1e-5), cosine ≥ cos 1°, clusters by area then supporting plane extent, best height,
  fallback directions [0,−1,0] … [1,0,0], `mw62.reason.flat` / `.box`), `orient_mesh` (rotZ(extraTurns) × rot, shifted
  to zero, f32 positions), `box_of`, `lay_plates` (W / D less the edges, fits / turned, count | 0 at least 1, sort by d,
  w, id, copy, shelves with EPS 1e-9, gap between items, new shelves and plates, `tooBig`) and `mesh_volume_of`; checked
  against the JS under Node by `tests/asm_print_plate_oracle.mjs` (5 FNV-1a hashes: downRot 56 cases, suggestDown 7
  meshes, orientMesh 5 cases + boxes, layPlates 7 cases, volume 6 meshes); 1 test; 191 cc-part tests. Open:
  `printParts`, `plate3mf`, `partsZip` and `readPrint` (readPrint is already in `asm_print`), the packing window.
  Open:
  the packing window and its plate files,
  the other preserved blocks, `fileHash` /
  `isEdited` / `listLinks` / insertion and update, contact pairs / job, other `asm-*` modules.

- **P7.10, the mesh import feature: kernel builder, `meshOf` and the part reader (FP14.partcraft.37).** `mesh_import::mesh_of`
  (decoded kept mesh + `planar_regions`, the JS four-entry cache not kept) and `kernel::feat_import` (`FEATURES.import` /
  `meshImport`): units `um`/`mm`/`cm`/`m`/`in`/`ft` and `up` `z`/`y` applied to vertices, planes and directions; the
  kept mesh built into a `Manifold` with its face ids (round surfaces after the flat faces, the flat-face plan of the
  mesh, the file's own plane, then one per triangle), the flat faces offered to sketches as `flat` candidates and named
  `<id>.flat:<k>`, the round surfaces named `<id>.surf:<j>` (plane, cylinder, cone, sphere, torus), `op` add / cut /
  intersect, `reference: true` building nothing, damaged kept mesh → `kernel.mesh.import_bad`, a mesh that does not
  enclose a solid → `kernel.mesh.import_not_solid`; the exact-only gate lets a mesh import through. The part file
  reader's `import` case now reads a mesh feature: `!step`, `decode_mesh`, units in the six keys, op in add / cut /
  intersect, the mesh's `nv`/`nt`/`v`/`i` with `s`/`f` only when the round surfaces check out, `file` / `units` /
  `up` / `op` defaults, `reference`, `link` (`^[A-Za-z0-9_.:{}-]{1,200}$`), `report` through `read_report` (13 fields),
  `userText` filtered and cut, `read_import_styles`'s `solids` / `fcol`, and `refSolids` (whole numbers in range, sorted,
  unique; only on an add without reference), with `model.file.bad.its_mesh` / `.its_units` / `.the_operation`; the STEP
  branch is kept when there is no `mesh`. UI: the `part.useobject` command (`{name: <item.json text>}`) calls
  `PartView::use_object` (the My objects panel's "Use as a part": one undo step, the part takes the object's name when
  empty). 2 tests (a box item's import feature builds a 1000 mm³ body with 6 flat faces and candidates; damaged mesh
  and reference body; the reader's import fields, defaults, refusals, link, userText); 111 cc-part tests.
  `cargo check -p cc-ui-egui --lib` clean. Shared file change: `studio/ui-egui/src/partfiles.rs` and `partview.rs`
  (PartCraft's own UI modules in the shared crate). Open: the coloured import's run splitting and `solids` bodies
  (`styleRuns`, `solidsOf`), `refSolids` / carved-solid removal, reference body display (refimport.js), the `meshOf`
  cache, the panel UI / network transport and the IndexedDB backend.

- **P10.1, sketch text loops and stencil bridges (FP14.partcraft.32).** `cc_part::sketch_text` ports `sketch-text.js`
  and `sketch-text-stencil.js`: [`text_loops`] places a record's loops by its angle and position (the bridged set when a
  `stencil` is on), `text_box`, `text_hit` (even-odd inside or within a tolerance of the outlines), `text_by_id`,
  `remove_texts`, `all_text_loops` (id, loop number, points), `uses_text_spacing` (`kern` / `tracking` / `tabular`),
  `stencil_of` and `stencil_loops` (the 41-sample candidate search on each side, the strip cuts through outer and
  hole, the kept/reassembled arcs, the self-crossing and positive-area checks, the bars and the `free` / `island` /
  `wide` / `nothing` skip reasons, and the `width` reason; the JS `WeakMap` cache is not kept because the loops are
  pure). The sketch profile (`sketch::profile`), `extent` and `bounds` now include every text's loops (holes as loops
  inside loops), `thin_region::chains_of(sk, true)` adds each text loop as a closed line chain (`<id>.<n>.<i>`), and
  the mesh kernel's `feat_extrude` adds the stencil bars of a cut (`stencil.height` shorter than the plate) as a
  prism cut from the sketch side to depth − height (`model.taper`-style guard not needed here). 3 tests with the JS
  modules under node as the oracle (one and two stencil bars with their exact loops / bars, width refusal and
  self-crossing; text placement / box / hit / allTextLoops / textById / removeTexts / usesTextSpacing; text loops in
  profile, bounds, extent and chains); 103 cc-part tests. Shared files: none. SP7.33: `read_texts` (of `sketch-text.js` `readTexts` / `readOne`) is wired into `sketch::read_sketch` at the JS place (after the constraints): an absent `texts` key leaves the sketch alone; a non-array or over 200 records is `model.sketch.text.bad`; each record is checked in the JS order (object, words and 2000 UTF-16 units, family, positive size under 1e9, place with `angle ?? 0`, alignment, then `take` of the id in the sketch's id space; optional bold / italic; boolean `kern` / `tabular`; `tracking` in −20..200; optional stencil with width > 0, count 1|2, angle number and optional positive height; loops an array of at most 20000 flat even-length lists of 6..200000 finite numbers), the defaults are written as the JS writes them (`angle` 0, stencil count 1 / angle 0, only truthy kern / tracking / tabular), and more than 400000 points over all records is `model.sketch.text.too_big`; 1 test with `readSketch` under node as the oracle (a full record round trip, each refusal key, empty / missing texts, a text id equal to an entity id refused as `model.sketch.file.bad_id`); 104 cc-part tests. FP14.partcraft.43: the sketch text editing UI pieces that need no new outlines — `partsketchui.rs` draws every text's
  loops (selected / hover colours, thin or thick, the anchor dot when selected), `partsketch.rs` `hit_at` picks a text on
  its letters (`text_hit`, behind a nearer entity) and `select_down` / `select_move` drag it (undo label
  `ui.sketch.op.text_move`), and the properties panel shows a selected text's title, words and x / y / angle fields
  (numeric entry, one undo step via `part.textfields` → `PartView::sketch_text_fields`; the words are read-only).
  `cargo check -p cc-ui-egui --lib` clean; 117 cc-part tests unchanged. FP14.partcraft.44: `cc_part::text_font` ports
  `text-font.js` — the Liberation 2.1.5 fonts (copied under `apps/partcraft/part/assets/liberation-fonts/2.1.5` with their
  OFL licence) and our TrueType reader (`cmap` 4/12, `hmtx`, `loca`, `glyf` simple and composite glyphs, `kern` format 0),
  the glyph flattener (quadratics to a 0.12 % chord tolerance), `layout_text` / `layout_record` / `bake` / `add_text` /
  `change_text` / `check_fields` with alignment, 1.2 em lines, kerning, tracking (crossing refusal), tabular figures and
  the text defaults; `load_font` caches a parsed font. UI: the Text tool (`placeText`: `niceNumber(36/s)` size, then
  selects the new text), the panel's words / font / bold / italic / size / align / kerning / tracking / tabular / stencil
  rows (`part.textchange` → `PartView::sketch_text_change`, one undo step, rebakes the outlines) and Delete on selected
  texts (`remove_texts`). 2 cc-part tests (font parse + layout properties, add / change / refusals); 119 cc-part tests;
  `cargo check -p cc-ui-egui --lib` clean. FP14.partcraft.45: the layout is compared byte for byte with the JS under
  Node: `layout_matches_the_js_under_node_byte_for_byte` checks the FNV-1a 64 hash of `JSON.stringify(layoutText(...))`
  for 7 cases (sans / serif / mono, regular / bold italic, H / Hi, kerning on AV, center tabular 123, serif italic right
  Hello with tracking 5, mono with a tab and a newline, negative tracking −5) against hashes from
  `tests/text_font_oracle.mjs` (run it with the js-apps `text-font.js` path and a font directory); 1 test; 120 cc-part
  tests. Open: the remembered text defaults (`textDefaults`), the `kern_none` note, the rest of P10.

- **P9.3, dome, knurl, scale face, corner relief and defeature models and readers (FP14.partcraft.108).** New modules:
  `cc_part::dome` (`DOME_SHAPES` round / flat, `dome_problem` shape / height ±1e5 and not zero / crown ?? 0 in 0..0.9,
  `dome_profile` the quarter ellipse, `dome_share` the flat crown scale, `read_dome` the ≤ 500 face list with `at`
  positions within ±1e9 each, height / shape / crown ?? 0 and `dome.file.bad.size`, `uses_dome`); `cc_part::knurl`
  (`KNURL_STYLES`, `knurl_problem` pitch 1e-3..1e3, depth 1e-4..1e3, diamond helix 5..75, chamfer ?? 0 0..1e3, `groove_count`
  = max(3, round(π d / pitch)), `read_knurl` with helix ?? 30 / chamfer ?? 0 and `knurl.file.bad.size`, `uses_knurl`);
  `cc_part::scaleface` (`SCALEFACE_MODES`, `SCALEFACE_AXES`, `scaleface_problem` factor > 0, mode one factor2 / dir in
  the axes or a non-zero vector, about a 3-number vector; `read_scaleface` with ≤ 1 face, factor2 ?? 1, dir ?? 'x', about
  omitted unless truthy; `uses_scaleface`); `cc_part::corner_relief` (`RELIEF_STYLES`, `RELIEF_SIDES`, `relief_problem`
  dia 0..1000 and > 0, style, side, clearance 0..dia/2 exclusive; `read_corner_relief` with `from` null or an earlier
  feature id (`corner.file.bad.from`), dia / style / side, clearance ?? 0; `uses_corner_relief` counting a Manufacture
  operation's `reliefs` option; `relief_deps`; `tool_diameters` from the study or the starter list, drills / face /
  chamfer tools skipped, sorted unique); `cc_part::defeature_model` (`DEFEATURE_KINDS`, `read_defeature` — the inline
  part.js case with faces, shared `vec3` positions, limit 1e-6..1e5, find === true, holes / bosses / fillets / chamfers
  !== false; `uses_defeature`). The five types join `part::TYPES` (39), `base_name`, `defaults` and the part reader's
  match, and `depends_on` adds a corner relief's `from`; `readers::vec3_abs` is the per-number ±1e9 `vec3` the JS
  mesh-feature readers use. Checked against the JS under Node by `tests/asm_part_p9_oracle.mjs` (9 FNV-1a hashes:
  consts incl. defaults / labels, dome problems / profile / share / 14 reads, knurl problems / grooves / 11 reads,
  scaleface problems / 10 reads, relief problems / deps / tools / uses / 11 reads, defeature 11 reads, the read bundle,
  addFeature defaults and dependsOn); 1 test; 189 cc-part tests. Open: the mesh-kernel builders (dome-mesh.js,
  knurl-mesh.js, scaleface-mesh.js, corner-relief-mesh.js, defeature-mesh.js), the parameter field registrations.
- **P9.4, emboss and gear models and readers (FP14.partcraft.109).** `cc_part::emboss` ports `emboss.js`:
  `EMBOSS_MODES` (raised / cut / flush), `EMBOSS_METHODS` (project / wrap), `EMBOSS_WAYS` (tube / ring),
  `hex_colour` (`#rrggbb`, /i), `emboss_problem` (mode, method, fillColor only when given, way only when given, boolean
  mirrored / chain when given, depth 1e-4..1e3, angle ?? 0 ±3600, shift ?? 0 ±1e5), `read_emboss` (≤ 500 faces with
  `at` within ±1e9 each, mode, fillColor lowercased when given, depth, method, angle ?? 0, shift ?? 0, centre !== false,
  mirrored === true, way ?? 'tube', chain === true, `emboss.file.bad.size`), `inlays_of` (one inlay per built Flush
  face with the feature's name, a valid hex colour lowercased else `#d93025`, positions / indices / volume, ids
  `<fid>:<i>`), `uses_emboss`, `ref_axes`, `wrap_map` (cylinder: `angle_of` u, `at`, `normal`; cone: developed
  rho / phi, normal away from the axis, sigma and flip; JS trig / hypot / atan2 wrappers), `up_flip`, `place_of`,
  `angle_gap` (wrapped angles, largest gap, middle step; gap 2π for fewer than two). `cc_part::gear` ports the data
  half of `gear.js`: the constants, `GEAR_KINDS` (10 incl. bevel / crown / worm / wheel), `BORE_SHAPES`, `gear_fields`
  (the per-kind field lists) and `gear_fields_shown`, `usual_shafts`, `gear_defaults` (per kind, the conditional
  bevel shaft / crown base / worm and wheel starts + wormDia + wheel throat and the later base override), `read_gear`
  (kind, op, at, angle, plane through `read_plane` with `gear.file.bad.plane`'s name + problem fill, module / teeth /
  pressure / width / bore / backlash / rim, boreShape / flat / boreClear, helix, hand, face-coupling teeth and fields,
  form / roll / shaft / starts / wormDia / throat / pair / mate, the defaults with `fnum ?? default`, the assignment
  order and the optional fields written only when present), `gear_deps` (a face plane's feature and name features),
  `uses_gear`, `uses_gear_bore`, `uses_gear_more`. Both join `part::TYPES` (41), `base_name`, `defaults` and the part
  reader (emboss reads its sketch first; gear's plane face is a dependency). Checked against the JS under Node by
  `tests/asm_part_emboss_gear_oracle.mjs` (13 FNV-1a hashes: emboss consts, 16 problems, 22 reads, refAxes 5, wrap maps
  for both flips, misc upFlip / placeOf / angleGap, inlays, uses; gear consts incl. 10 defaults and 10 field lists,
  8 fieldsShown, 57 reads, deps 4, uses 9); 1 test; 190 cc-part tests. Open: the feature mesh / kernel builders, the
  parameter field registrations, `gear-math.js` and `gear-mesh.js`.
- **P9.8, lip and groove model and reader (FP14.partcraft.114).** `cc_part::lipgroove` ports `lipgroove.js`:
  `LIP_MODES`, `LIP_SIDES`, `LIP_FITS` (the boxlid fit table), `MAX_TAPER` 10, `MIN_WALL_LEFT` 0.4, `SIZE_KEYS`,
  `LIPGROOVE_BASE`, `LIPGROOVE_ICONS`, `lipgroove_defaults` / `lipgroove_default_pairs`, `lipgroove_problem` (mode,
  side, positive width / height, gap 0..100, taper 0..10 with `max`, chamfer ≥ 0, the lip's chamfer < height and tip
  width, the groove's tip with depth = height + gap; toFixed(4) values), `cut_sizes`, `wall_beside` (groove cuts the
  gap from the wall; inner / outer / middle), `sizes_of`, `good_sizes`, `read_lipgroove` (one face with its name and
  optional `at` ref checks, then mode and the six sizes copied in `SIZE_KEYS` order; `lipgroove.file.bad.rim` /
  `.size`, `model.file.bad.a_face_reference` / `.a_face_position`) and `uses_lipgroove`. `lipgroove` joins
  `part::TYPES` (47), `base_name`, `defaults` and `read_part`. Checked against the JS under Node by
  `tests/asm_part_lipgroove_oracle.mjs` (9 FNV-1a hashes: consts, 20 problems, cutSizes, wallBeside 7, sizesOf,
  goodSizes 9, read 23 cases, uses, deps); 2 tests; 204 cc-part tests. Open: `lipgroove-mesh.js` and the kernel call.
- **P9.7, cutter from outline model and reader (FP14.partcraft.113).** `cc_part::cutter` ports `cutter.js`:
  `CUTTER_SIDES`, `CUTTER_BASE`, `CUTTER_ICONS`, `cutter_defaults` / `cutter_default_pairs` (the nested bridges),
  `field_key` (edgeHeight → `cutter.field.edge_height`), `in_poly`, `nest_of` (depth and the smallest holder by
  |area|), `nearest_on` (loop index, arc length, distance), `clean_cutter` (bridges count / width / finite point
  pairs filled in), `cutter_problem` (side, positive sizes + finite non-negative edgeHeight, bridges count 0–12 /
  width / at list, edge over wall and edgeHeight over height with toPrecision(6)), `cutter_facts` (outside / inside /
  centre walls, ring, full wall and the Simpson-exact taper), `read_cutter` (five sizes and edgeHeight, side, bridges
  count / width and at ≤ 200 points within ±1e9, the copy, then `cutter_problem`) and `uses_cutter`. `cutter` joins
  `part::TYPES` (46), `base_name`, `defaults` and `read_part` (its sketch is checked first by `sketch_ref`; its
  dependency is part.js's `sketch`). Checked against the JS under Node by `tests/asm_part_cutter_oracle.mjs` (10 FNV-1a
  hashes: consts, inPoly, nestOf, nearestOn, cleanCutter, problems, facts, read 30 cases, uses, deps); 2 tests;
  202 cc-part tests. Open: `cutter-mesh.js`, `cutter-handles.js` and the kernel call.
- **P9.6, kerf bend and deform models, maths and readers (FP14.partcraft.112).** `cc_part::kerfbend` ports `kerfbend.js`:
  `KERF_KINDS`, `KERF_SIZE_BY`, `MAX_CUTS` 500 / `MAX_SLOTS` 3000 / `THIN_LAND`, `kerfbend_default_pairs`,
  `kerfbend_problem` (kind, start, bend angle, saw sizeBy / kerf / skin / radius or length, slots slotKerf / the four
  sizes, `rows_touch` and `zone_narrow` with `kerf` = toPrecision(6)), `saw_numbers` (skin vs thickness, depth, the
  per-cut closing angle, cuts, zone length, radius, spacing, land, minimum radius, `thin`, errors `length_short` /
  `radius_small` / `too_many_cuts` / `skin_thick`), `saw_centers`, `slot_layout` (row centres, staggered slots clipped
  to the margins, `tooMany`), `wrap_point`, `bent_triangles` (clip at the zone cuts, fan, wrap, to flat positions),
  `read_kerfbend` (one face through `face_ref`, edge through `edge_ref`, `across` / `flip` only when true, the 12
  defaults when absent, the sizeBy / range check and `kerfbend_problem`; `kerfbend.file.bad`) and `uses_kerfbend`.
  `cc_part::deform_body` ports `deform-body.js`: `DEFORM_KINDS`, `DEFORM_DEFAULTS` / `deform_defaults`,
  `DEFORM_MAX_TRIS` 400000, `deform_amount` (`DEFORM_AMOUNT`), `deform_problem` (limits, order, per-kind amount
  range with `deform.err.angle` / `factor_<kind>`, turn, fineness), `read_deform` (dir through `read_dir`, the fields
  with `??` defaults, `deform.file.bad.values`), `uses_deform`, `deform_deps`, `deform_frame`, `DeformMap` (twist,
  taper, bulge, stretch, bend; symmetric modes; the arc; the two developer errors), `deform_points` (flat points),
  `bend_reach`, `refine` (edges split at `lo` / `hi` and midpoints, the `key` dedupe, the triangle splits with parent,
  `RefineErr` with the triangle count), `auto_fineness` and `face_axis_dir`. Both join `part::TYPES` (45), `base_name`,
  `defaults`, `depends_on` and `read_part`. Checked against the JS under Node by
  `tests/asm_part_kerfbend_deform_oracle.mjs` (24 FNV-1a hashes: kerfbend consts, problems, saw numbers, saw centres,
  slot layout, wrap, bent triangles, read 24 cases, deps / uses; deform consts, problems, frames, maps 10 cases,
  map errors, points, reach, refine 3 cases + too many, fineness, face axis, read 17 cases, deps, part deps, uses);
  5 tests; 200 cc-part tests. Open: `kerfbend-mesh.js`, `deform-mesh.js` and their kernel calls, nested point-list
  input to `deform_points` (the flat form is ported).
- **P9.5, helix and coil model, maths and reader (FP14.partcraft.111).** `cc_part::helix` ports `helix.js`: the
  constants (`HELIX_TYPES`, `HELIX_BASE`, `HELIX_ICONS`, `HELIX_HANDS`, `HELIX_BY`, `COIL_ENDS`, `END_GAP`,
  `GROUND_DEPTH`, `END_DEFAULTS`), `helix_defaults` / `helix_default_pairs` (the helix and coil objects in field order),
  `coil_ends`, the closed / ground end path `coil_path` (the end rise g = wire + END_GAP, the zone and smoothstep
  blend, total turns by height, centre-line height, `rise_at`, errors `coil.err.end_pitch` / `end_turns` / `end_blend`
  with their args), `coil_lengths` (active, total, free, solid — null for a taper), `helix_dims` (by height / turns,
  taper / angle defaults, hand and sign), `helix_problem` (positive, taper, taper closes), `helix_frame`,
  `helix_point`, `helix_polyline`, `helix_length` (straight closed form, tapered polyline sum, closed-end rise sum),
  `circle_loop`, `coil_volume` (Pappus) and the untrusted reader `read_helix` (radius / pitch / by / turns / height /
  angle / hand / taper, coil helix ref to a helix, profile, wire, op, profile sketch, ends, closedTurns / blendTurns,
  the axis / start references with `helix.file.bad.*` / `helix.file.in.*`, coil-only fields and the end keys kept in
  file order), `helix_deps`, `uses_helix`, `uses_coil_ends`. Both types join `part::TYPES` (43), `base_name`,
  `defaults`, `depends_on`, `file_version` (`uses_helix` → 3) and `read_part`; `readers::ref_deps_each` exposes the
  dependency walker for them. Checked against the JS under Node by `tests/asm_part_helix_oracle.mjs` (19 FNV-1a hashes:
  consts, coilEnds, coilPath, coilLengths, dims, problems, frame, points, polyline, lengths, rise lengths, circle,
  volume, readHelix 19 cases, readCoil 19 cases, readWith, deps, uses, partDefaults); 4 tests; 195 cc-part tests. Open:
  `ear_clip` / `coil_mesh` (`coilMesh`), the kernel coil builder and `helix-mesh.js`.
- **P9.2, taper-mesh.js and the thin-wall kernel callers (FP14.partcraft.30).** `cc_part::taper_mesh` ports `taperLoops`
  (chains from `thin_region`, the same outer-with-holes grouping and regionsAt selection, outer turned counter-clockwise
  and holes clockwise), `levelOf` (each loop offset by d with `offsetChain` and the spline's chord count, the same
  sign / `offsetHolds` fold check and the hole-inside-outer / loops-not-inside-each-other checks), `taperPoints` (the
  guard mapping a spline corner to `model.thin.spline_corner` and a fold to `model.taper.too_large`) and `taperSurfs`
  (the named line planes with their span widening past the line's ends when the taper widens, the cone of an arc /
  circle with `k = |tn|` and the arc's radius at height z, spline sides `other`). `feat_extrude` now applies
  `thin_region::thin_feature` at its top (the wall sketch replaces the drawn sketch and picked contours are cleared) and
  `feat_revolve` builds its profile from `thin_region::thin_sketch` of the sketch without the solid axis line, as
  kernel.js does. 3 unit tests of the taper parts pinned against the JS module run under node (tight loops of a square
  with a hole, levels in / out with the hole growing, zero offset, taper points, too-large refusal, line plane and cone
  surfaces) and 1 kernel test (a 40×20×10 block as a thin wall: side in 1160 mm³, out 1240 mm³, mid 1200 mm³, and a
  wall too thick refused with a message); 99 cc-part tests. Shared files: none. Open: `taperSolid` (it needs
  `Manifold.warp`, the 32-bit round trip back to the exact 64-bit corners, which `cc-manifold` does not expose; the
  kernel's `taper` / twist+taper and the slanted-end taper reach stay refused with `kernel.mesh.taper`),
  `taperSurfs` is not called by the kernel yet, sketch text loops in `chains_of`, the rest of P9.

- **P9.1, thin-region.js — offsetting a sketch's outlines (FP14.partcraft.29).** `cc_part::thin_region` ports `chains_of`
  (the sketch's non-construction lines / arcs / circles / splines as open and closed chains walked end to end, end nodes
  within 10× the sketch tolerance, loose ends first, branches, zero-length lines and circles without size refused with
  their words), `reverse_chain`, `chords` / `chords_of` / `chain_points` (lines, arcs, circles, splines with
  `sketch-spline`'s tessellation, fitted offset splines, `poly` pieces), `signed_area`, `point_in`, `straight_corners`,
  `offset_chain` (left offset, mitered corners by `sketch_intersect` where lines and circles meet, fitted splines for
  `splinePoints: 0`, polyline splines for `splinePoints` > 0, the inside-out line / arc checks; `Refuse::Fold` /
  `Refuse::SplineCorner`), `polys_touch` (sorted edge sweep with the shared-corner exception), `offset_holds` (fine base
  sampling with chord and spline slack), `thin_sketch` (side `in` / `out` / `mid` walls of closed loops and open chains
  closed by their end lines `_c0` / `_c1`, kept curves, generated `tp<N>` points and their entities, the text, too-thick,
  spline-corner and overlap refusals) and `thin_feature` (clears picked regions). 4 unit tests pinned against the JS
  module run under node (triangle in / out / mid, open chain, circle, arc, chains of lines and circles, mitred offset,
  signed area / point-in / touch, fold refusal, region clearing); 95 cc-part tests. Open: sketch text loops
  (`sketch-text.js` `allTextLoops` is not ported — `chains_of` ignores `sk.texts`; `thin_sketch` refuses a sketch with
  text as the JS does), the kernel's taper feature and `taperSolid` (see P9.2), the rest of P9.

- **P7.9, meshimport.js's STL and OBJ readers (FP14.partcraft.18).** `cc_part::mesh_import` ports `meshFormat`
  (extension then the zip magic), `readStl` (binary when 84 + 50 n equals the size; ASCII `solid`/`vertex`/`endloop`
  scan with the number scanner; `mesh.err.too_big`, `.too_many`, `.empty`, `.stl_size`, `.stl_bad`, and the
  `mesh.note.skipped_facets` note) and `readObj` (v/f only, polygons fanned from the first corner, negative indices,
  `mesh.err.no_faces`, `.empty`, `.too_many`, notes `mesh.note.skipped_faces` / `.obj_curves`), with `MAX_TRIS`,
  `MAX_BYTES`, `UNITS` and `MeshError::message()` through the catalog. 4 unit tests (format, ASCII + binary STL and
  cut-off/junk, OBJ fan + errors/notes, error words). Open: `meshOf`; the My objects panel and
  panel. SP7.19: `REPORT_KEYS` (12 keys), `Report`, `read_report` (numbers checked,
  non-integers/out-of-range → 0, `closed` only on true, non-object → None) and `report_lines` (nonzero welded /
  degenerate / duplicates / gaps / holes / flipped, shells > 1, the open/missing-hole/non-manifold lines when not
  closed) with a test; 76 cc-part tests. SP7.20: `sealed_mesh` checks a mesh that arrives closed (directed-edge census, open edges, an edge used twice the same way, shells by shared points, the `mesh.err.empty` refusal) and returns its `Report`; 1 test; 77 cc-part tests. SP7.21: `clean_solid_name` (control characters out, trimmed, 60 UTF-16 units) in `mesh_import` and keep-store's `size_text` (B / KB / MB) in `my_objects`, 1 test each; 79 cc-part tests. SP7.22: `read_mesh_file` (MAX_BYTES cap, meshFormat, STL/OBJ dispatch; 3MF refused with `mesh.err.3mf_unbuilt`), 1 test; 80 cc-part tests. SP7.23: `MAX_ROUND`, `read_surf` (plane / cylinder / cone / sphere / torus field checks) and `read_round` (surface list + per-triangle numbers in range, else None), 1 test; 81 cc-part tests. SP7.24: `encode_mesh` (nv/nt, base64 float32 v, base64 uint32 i, optional checked s/f) and `decode_mesh` (kept_bad on any bad count/string length/byte length/index/non-finite value; round decoded through read_round), 1 test; 82 cc-part tests. SP7.25: keep-store's `keep_fail_code` (QuotaExceededError → full, unavailable → unavailable, else failed), 1 test; 83 cc-part tests. SP7.26: `repair_mesh` (untrusted points: non-finite points' triangles dropped and points zeroed; exact weld to 1e-7 of the size; degenerate/doubled triangles dropped, opposite-way pairs both dropped; boundary points within the gap tolerance (1e-3 of the size or the given gap) welded; flat-border loops filled whatever their size, warped holes only when small and at most 2000 edges, flat loops sharing a plane left open; shells oriented outward, flipped count and connected shells; per-triangle exact surfaces carried through, hole fills −1; compacted output, full report) and `planar_regions` (per-triangle normals/areas, unions across edges within 0.05° and the plane tolerance, sharp-border test at 20° or open, area-weighted normal/centre, 4× tolerance plane check, regions sorted by area and centre, same-plane regions sharing an index up to 2000 planes, `tri_plane` −1 for none), 4 tests pinning the JS module run under node (tetra closed/unwelded/oriented, tagged round, box with a missing face + duplicate/opposite/degenerate/NaN triangles, gap close vs explicit small gap, flat faces and shared planes); 87 cc-part tests. Open: `meshOf` cache, the STEP styles; nothing in the UI calls `repair_mesh` / `planar_regions` yet. SP7.27: `read_zip` (EOCD scanned back 64K, zip64 and encryption refused, the central directory checked against the bytes, every entry's local header, range and uncompressed cap checked, deflate inflated on demand with `miniz_oxide`, `mesh.err.zip_bad` / `.zip64` / `.zip_encrypted` / `.zip_cut` / `.zip_method` / `.too_big`) and `read_3mf` (the `_rels/.rels` root path, the model's unit from the six 3MF units, objects with meshes / components / build items, transforms multiplied in row-vector order, component paths and per-part unit scaling, support/surface/other left out with `mesh.note.3mf_skipped`, depth > 16 refused, triangle indices checked, `mesh.err.3mf_bad` / `.3mf_no_model` / `.3mf_unit` / `.3mf_no_items` / `.empty`), and `read_mesh_file` dispatches 3MF again; 2 tests (stored and deflated 3MF with components/support note/rels/units against the JS module under node; damaged zip, missing model, bad unit, no items, bad XML, cut archive, unsupported method, encryption, zip64 and too-big entry); 89 cc-part tests. SP7.28: `step_styles` (each solid's cleaned name, `#rrggbb` body colour and triangle count; a face colour equal to its body's is not kept apart; palettes up to 4096 colours and run-length `r` pairs; null when the file gives neither name nor colour), `step_colour_runs` (a STEP opened on its own as one unnamed body, per-triangle colour runs from face colours else solid colours, null without colour or over 4096 colours), `read_import_styles` (saved solids checked: integer counts at least 1, sum equal to the mesh's triangles, `#rrggbb` lowercased, the fcol palette / even-length runs within `4·nt+2` and the palette, counts summing to nt; bad data drops the fcol or gives `{}`), and `mesh_from_step` (the reader's solids joined into one mesh in mm with the triangle cap, base offsets, exact surfaces deduplicated by type + plane distance / other fields at 12 significant digits up to `MAX_ROUND`, triangle tags in range of the file's face surfaces and −1 otherwise, notes and the read result kept); 2 tests with the JS module under node as the oracle (styles, runs, import styles round trip and bad inputs, uppercase colour lowering, STEP mesh positions / indices / surfaces / tags / shared planes); 91 cc-part tests. Open: `meshOf` cache, the panel / keep-store; nothing in the UI calls these yet.
- **P7.8, extrude up to a face, an offset from it, or a vertex (FP14.partcraft.17).** `feat_extrude` now handles
  `end: "upto" | "offset" | "vertex"`: `resolve_plane` on `upto` (or the vertex through `MeshResolve::point`), the
  parallel-plane height, a slanted target plane as a long prism clipped by `Manifold::trim_by_plane` (the plane pointing
  away from the sketch), the `model.brep_design.upto_pick` / `.upto_parallel` / `.upto_behind` / `.vertex_pick` /
  `.vertex_behind` / `model.brep.depth_positive` refusals, the end candidate on the clip plane and the named end
  surface on that plane (`model.kernel.through_all_cuts` still refuses a through-all add). The side candidates and side
  surfaces are kept as JS does. 1 kernel test (parallel plane 9600, offset −2 8000, vertex 5600, slanted plane volume,
  behind refusal). `end: "next"` landed in FP14.partcraft.31; thin wall in FP14.partcraft.30; taper and stencil bars remain open.
  71 cc-part tests; `cargo check -p cc-ui-egui --lib` clean (one SIGSEGV of rustc on cc-part retried after clean).
  FP14.partcraft.31: `next` is ported — the probe prism (cross section extruded far past the body), its intersection with the current body, the nearest flat face inside it chosen triangle by triangle, named through `body_faces` (with `last_named` restored), and the shared parallel / behind / positive-height rules; the taper / two-direction refusals are in place. 1 kernel test (a cut+reverse `next` on a smaller sketch removes the 10×10×5 prism, volume 3500, end candidate on z = 5; `upto` with `two` gives `kernel.mesh.extrude_to_two`); 100 cc-part tests. Open: taper / twist+taper builds, stencil bars (sketch text P10).
- **P7.7, the parameter list's length names (FP14.partcraft.15).** `cc_part::params_part::length_names` is
  `params-panel.js`'s `lengthNames(part)` — empty without an active unit or parameters; a variable whose equation carries
  a length unit or an inch/foot mark; the uses of a link whose target kind is `length`; then up to four passes over the
  length variables' own uses. `partpanel.rs` shows those parameters' evaluated values with `part_units::show` in the
  part's unit. 1 test; 70 cc-part tests. SP7.16: the value box is now editable: the new `part.varvalue` command
  ("name=value", lengths read in the part's unit) drives `params::drive_var` through the shared `param_edit` (one undo
  step) and the parameter list's value field calls it; `cargo check -p cc-ui-egui --lib` passes. FP14.partcraft.42: the
  rest of `params.js` for the parameter panel — `Var` carries `from` / `slider` / `fav` and `Params` `precise`;
  `read_params` / `from_json` / `to_json` keep them (`cleanFrom`, `cleanSlider`, `fav: true`); `clean_from`,
  `clean_link` (http(s) or plain file name), `clean_slider` (range, sorted unique stops or `"nozzle"` or step, limits),
  `nozzle_of` (0.1–2 mm, else 0.4), `plain_step` (1/2/5 × 10ⁿ), `slider_stops`, `nearest_stop`, `on_stop`,
  `snap_to_nozzle` (returns `[{name,from,to}]`, writes the expressions), `unsourced`, `guesses`, `precise_refusal` and
  `set_precise`; 2 tests (sliders, sources / precise). `partpanel.rs` shows a source line (kind, how, page, quote) and a
  slider row whose stops set the parameter through `part.varvalue`. 117 cc-part tests; `cargo check -p cc-ui-egui --lib`
  clean. Shared-file change: `apps/cadcraft/gcons/src/{gcons.rs,paramsdoc.rs}` (new `Var` fields, defaults only).
  Open: editing the source in the panel (`part.paramsource`), the slider's drag preview and cancel, guess marks /
  `guessesBehind` / "Guesses only" / favourites / the Precise checkbox, and the 0.14 Settings › Units dialog.
- **P7.6, the twist in the kernel (FP14.partcraft.14).** `cc_part::twist_mesh::twist_solid` is `twist-mesh.js`'s
  `twistSolid` without the taper: per group (outer with holes, turned about the outer's centroid), 2K levels with the
  odd half-step midpoint fans, the caps from the manifold triangulator (`first` swapped, `lower` forward), the mesh in as
  32-bit floats; `feat_extrude` calls it for `twist` and transforms it by the sketch frame, offers only the two cap
  candidates, names every side `surf_other`, and keeps `model.twist.two` / `model.twist.end` (a stencil bar cannot be
  reached: the sketch has no texts in this port). One test shapes a twisted square and a holed square and checks their
  volumes; the kernel test checks the built twist (volume, 2 candidates) and the two refusals. **Shared change:**
  `lib/manifold/src/polygon.rs` gained `triangulate_polys` (a plain-loop wrapper around the existing `triangulate_idx`,
  re-exported from `lib.rs` as `cc_manifold::triangulate_polys`) so the caps use the same ear-clipper as the extrude.
  Open: taper with a twist (`tn`), the stencil bars (`model.twist.stencil`).
- **P7.5, the twist mesher's pure part (FP14.partcraft.13).** `cc_part::twist_mesh` ports `twist-mesh.js`'s
  pure helpers: `twist_steps` (max(8, ceil(|twist| / min(5°, 360/segs))), never above 720), `poly_groups` (the
  outline's polygons grouped outer-with-holes by nesting, outer counter-clockwise, holes clockwise), `signed_area`,
  `centroid` (summed about the first point) and `splits` (each edge's pieces from the loop's own size, at most 48).
  3 unit tests (the twist-step table, nesting and winding, centroid precision and splits). Open: `twistSolid` itself
  (the 2K-level mesh with midpoints, the caps' triangulation and the f32 round trip) and `feat_extrude` continues to
  refuse a twist with `model.twist.oracle`.
- **P7.4, the size reader in the PartCraft boxes (FP14.partcraft.12).** The feature numeric fields (`partpanel.rs`
  `num_row` and the generic feature rows), the sketch dimension box (`dims_block`) and the "other features" grid show a
  length with `part_units::show` in the part's unit (`sizeUnits`) and read typed text through `part_units::read` after
  `typed_size::is_formula` (0.14's size, sum, fraction and mixed-number forms), in `partfeat.rs` `typed_number` and
  `partview.rs` `set_param` / `dim_typed` (the JS `typed` / `dimTyped` paths). Errors say `ui.params.target_error` with
  the size reader's reason. `cargo check -p cc-ui-egui --lib` passes. FP14.partcraft.40: the sketch editor's live
  dimension labels now go through `dim_geometry_units` / `label_boxes_units` (`partsketch.rs`, called with
  `drawing_units::read_units(part.sizeUnits)` from `partsketchui.rs`, `hit_at`, label dragging and `edit_dimension`):
  a length label is `part_units::label(value, units)` (inches carry ", fractions / ft-in as the unit shows, mm stays
  the number), an angle stays `fmt(value, 3) + "°"`, a driven dimension is bracketed `(…)`, and the label box width is
  the shown text's. 1 test in `partsketch.rs` (mm / in / fraction text, driven brackets, box width; not linked on this
  host). Open: the parameter list's own value box (`lengthNames`) and the 0.14 Settings › Units dialog rendering; no UI
  test binary on this host, so the wiring is type-checked only.
- **P7.3, the kernel side of the extrude extras (FP14.partcraft.11).** `kernel.rs` `feat_extrude` now calls
  `start_offset::start_frame` with the feature's own run sign (`(cut ? -1 : 1) * (reverse ? -1 : 1)`) and resolves a
  `startFace` through `resolve_plane`, so every end condition, the body range, the candidates and the named caps are
  measured from the start plane (an offset start moves the solid; a face start takes the parallel face's plane).
  `feat_revolve` uses `start_frame` with run 1 and reports `model.start.axis_plane` when the axis lies off a moved start
  plane. With `dir`, `extrude_dir::lean_of` gives the lean (the 1° in-plane rule, `model.extrude_dir.in_plane`), the
  height is `depth * cos` (or the depth itself with `depthSq`), the tool is sheared about the start plane after the
  frame transform, the named caps and candidates sit at the leaned positions, a leaning line's side plane uses the
  direction and a leaning round side is `surf_other` — and no side candidate is offered for a leaning extrude, as JS.
  The JS refusals are in place first: `model.twist.two`, `model.twist.end`, `model.extrude_dir.twist` /
  `.taper` / `.end`. A twist is refused with `model.twist.oracle` rather than built straight, because `twist-mesh.js`
  (`twistSteps`, `polyGroups`, `centroid`, `twistSolid` with its per-level triangulation) is not ported yet; the
  taper / up-to / next / vertex / offset / thin-wall extrudes and the stencil bars stay the 0.5 refusals. 3 new kernel
  tests (offset and face starts, the 45° lean's volume and bounds with and without `depthSq`, the twist refusals), 65
  cc-part tests. Open: `twistSolid`, the stencil bars, `model.twist.stencil`.
The plan is [forward-port-partcraft-0.14.md](forward-port-partcraft-0.14.md) (task ids `FP14.partcraft.<n>`). The Rust
app is complete at 0.5; each item says what landed and what it leaves open.

- **P2, configuration rules (FP14.partcraft.2).** `cc_part::config_rules` is `config-rules.js` function for function:
  `read_rules` (the 200-rule list, ids, renumbering, the validation messages in words, `on: false`), `Rule::to_json`,
  `rule_problem`, `usable_rules`, `message_of`, `check_rules` (one pass; a hold-on-set conflict; sets, `setBy`, off,
  `offBy`, conflicts, errors), `check_params`, `check_row`, `settle` (refused, sets, off, release, strict),
  `values_changed`, `follow_rules`, `rule_states`, `range_expr` / `one_of_expr`. `expr.rs` gains 0.14's `and` / `or` /
  `not` (short-circuit, `and`/`or` after a complete value and `not` before a value or bracket only, so parameters named
  `and`, `or`, `not` keep reading as before; `rename_in` changes only name positions). `part.rs` writes `rules` only when
  non-empty (after `configs`, no version bump) and reads them back; the 74 `rules.*` strings of 0.14.0's catalog are in
  `apps/partcraft/part/lang/en.json` and `es-MX.json`. 5 unit tests plus 1 expression test from `test-config-rules.mjs`.
  Open: `allVars` also reads `params.shared` (a shared parameter file, 0.14 MW.227) which `Params` does not carry yet, so
  a rule over a shared variable shows as broken; the Rules panel (`params-panel.js`), the variant pack and design-table
  checks that call these (`variants.js`, `drawing-config-table.js`), the command line's `--table` / `--strict-rules`, and
  the script's `rules json [...]` carriage.
- **P3, part units (FP14.partcraft.3).** `cc_part::typed_size` is `typed-size.js`: `read_size` (the recursive-descent
  reader over sums, terms, unary signs, bracketed sums, mixed numbers `1 1/2` vs the subtraction `1-1/2`, a unit on a
  fraction's bottom, feet-inches `1' 6"` / `1ft 6in` / `1ft6in`, `⌀`/`R` prefixes, the `mm`/`°` a plain number may carry,
  the part's bare unit, count wholeness, the 200-character and 20-deep limits, all the `size.err.*` messages) and
  `is_formula`. `cc_part::display_units` is the formatters of `display-units.js`: `fmt_len`, `unit_mark`, `len_mark`,
  `coord_number`, `fmt_coord`, `small_mark`, `small_number`, `point_text`, `fmt_fine`, the area and volume marks and
  formatters, `fmt_m` / `fmt_m2` / `fmt_m3`, `fmt_paper`, `paper_mm`, `paper_label`, `crs_unit_note`, `FRACTION_STEPS`,
  `on_step`, `fmt_shop` (decimal and fraction figures, feet-inches, the slack of a mesh-read size). `cc_part::drawing_units`
  is `drawing-units.js`: `read_units`, `Units::to_json`, `choice_of`, `units_for`, `plain`, `drawing_uses_units`,
  `units_of_dim`, `figure` (dec, sym, mark, exact, dual), `tol_words`, `limit_words`, `rounded_from`.
  `cc_part::part_units` is `part-units.js`: `show`, `read`, `label`, `units_for`, `choice_of`, `PartUnits` (the active
  unit), `last_units` / `remember_text` (the stored text of `partcraft.lastUnits`), `start_in`. `part.rs` reads
  `sizeUnits` (only a unit other than millimetres is stored) and writes it back unchanged, with no file version bump. The
  24 `size.err.*` and `pc.units.*` strings are in the catalog (en; the 14 pc.units strings have no es-MX in the JS
  catalog). 12 unit tests. Open: the two sentence rewriters `localizeLengths` and `localizeQuantities`, the Settings
  storage and the part-properties unit row (`props-ui.js`), and no command or UI calls these yet (the size boxes still
  use the 0.5 reader).

- **P4, extrude along a line and the start offset (FP14.partcraft.4).** `cc_part::extrude_dir` is `extrude-dir.js`:
  `min_lean` (sin 1°), `lean_of` (the unit direction turned to the normal's side, its cosine and the sideways vector per
  unit of height; a zero or in-plane direction refused), `shear_matrix` (the 4×4 shear about the start plane, column by
  column) and `leaned_point`. `cc_part::start_offset` is `start-offset.js`: `start_moves` and `start_frame` (sketch /
  offset / face; the face resolved through a `refgeom::PlaneRes` callback, refused when not parallel within 1−1e-9, and
  the offset measured from the sketch plane along its normal). The 11 `model.start.*` / `model.extrude_dir.*` strings are
  in the catalog (en; the three `model.start.*` also es-MX). 4 unit tests. Open: the kernel builders do not call these
  yet (the mesh extrude still builds square to the sketch and from the sketch plane), and the feature readers do not
  read `start`, `startOffset`, `startFace` or `dir` (the file keeps them only as unknown keys).

- **P5, My objects (FP14.partcraft.5).** `cc_part::my_objects` is `myobjects/folders.js`: `clean_path` (4 levels of 40
  characters each, whitespace collapsed), `clean_name`, `base_name`, `parent_of`, `join`, `depth_of`, `within`,
  `folder_paths`, `build_tree` (path and name sorted, objects sorted, `FolderNode::to_json`), `objects_in`,
  `plan_move_object`, `plan_move_folder` (the `inside`, `exists` and `deep` refusals, the empties that follow and the
  `map`), `plan_drop_folder`, `plan_remove_folder`, `search` (name, maker, model, category, folder; every word),
  `still_empty`. From `my-objects-pc.js`: `body_mesh` — a box (24 points, 36 outward indices, corners in the JS's order)
  or a mesh (at most 200 000 triangles, a triangle with an out-of-range or non-integer index dropped, a non-finite
  coordinate gives none; strings are numbers for a box's sizes only, as `Number()` is). 3 unit tests ported from
  `test-myobjects-folders.mjs` and `test-myobjects-pc.mjs`. Open: `meshimport.js` (`repairMesh`, `encodeMesh` /
  `decodeMesh`, `planarRegions`, the STL / OBJ / 3MF readers) so "Use as a part" is not reachable yet, the My objects
  panel (`myobjects/my-objects.js`, `mountMyObjectsPc`) and the item.json save. SP5.1: `myobjects/keep-store.js` and the
  pure helpers of `myobjects/my-objects.js` in `cc_part::my_objects` — `KeepStore` models the two IndexedDB stores
  (`kept` records by `uuid`, `meta` key `folders`) with `all` (in key order), `folders`, `get`, `clear` and the
  single all-or-nothing `replace_all` (records checked for a `uuid`, `bytes` filled from a truthy `bytes` or the
  `text`'s UTF-16 length, later duplicates win, a bad record fails with `failed` and leaves the old copy untouched),
  `is_uuid`, `token_ok` (`ccu_` + 20..80 alnum) and `item_from_text` (over 8 MB UTF-16 or not JSON); 2 tests; 106
  cc-part tests. Open: the panel UI / its network client (`my-objects.js` `MyObjectsClient` and `mountMyObjects`), the
  actual IndexedDB backend (absent on the desktop) and the "Use as a part" command wiring. SP5.2: the panel's pure client
  and save pieces in `cc_part::my_objects`: `file_name` (mountMyObjectsPc's `fileName`: word characters, space, dot and
  dash kept, trimmed, 60 UTF-16 units), `item_save_text` (`JSON.stringify(item, null, 1)`), `app_slug_ok`,
  `preview_is_svg` (`<svg[\s>]`), `item_ref_ok` (uuid and a whole version > 0 as `+version`), `parse_list` (items with a
  uuid kept; `+d.page || 1`, `+d.per || per`, `+d.total || 0`, `+d.limit || 0` with JS unary `+`), and `api_result`
  (`MyObjectsClient.call`'s refusal rules: 401 sign-in ended, 404 on `my-items` closed, message / error sliced to 300
  UTF-16 units or `myobj.answered`, `data ?? {}` on success); 2 tests; 108 cc-part tests. Open: the panel UI / network
  transport (`MyObjectsClient`), the platform fetch implementation, the actual IndexedDB backend and the panel UI

- **P6, undo report and marking menu (FP14.partcraft.6).** `cc_part::undo_report` is `undo-report.js` and the state of
  `undo-hook.js`: `UndoReporter` (the step ids beside the stack depth, `step_done` with the app's fallback label,
  `undone` / `redone` with the unknown-id gaps filled, `top` only when the depth is what the reporter last saw,
  `on_message` answering `undo.probe` and `undo.run` with `moved` / `failed` / `ok` and the posted `edit.done`) and
  `UndoHook` (the `running` flag: an undo the hook runs itself is not reported twice); `UndoDone::to_json` is the event
  data. `cc_part::marking_menu` is the pure part of `marking-menu.js`: `sector_of` (0 = up, clockwise, -1 in the dead
  zone, the border clockwise), `resolve_ring` (the person's edits over the defaults, `null` empties a slot, an unknown id
  falls back), `judge_press` (`click` / `flick` / `pan` with the JS defaults) and `slot_json`. 6 unit tests. Open: the
  DOM/window side (`mountUndoHook`'s `window.ccUndoReporter` and the `cc-undo-report` event, `openRing`, `flash`), the
  history wiring in the part view, and Studio's `undo-journal.js` side.
  FP14.partcraft.41: the UI side of the report and the menu model: `PartView` keeps `undo_hook: UndoHook` and an
  `undo_events` queue — `commit` reports each step (`on_push`), `undo_redo` reports undo / redo, `undo_message` detaches
  the hook and answers Studio's `undo.probe` (`{depth, step, label}`) / `undo.run` (runs the part's own undo with the hook
  quiet, queues the `edit.done`) and the `part.undoprobe` / `part.undorun` commands expose them (the note holds the reply);
  `cc_part::marking_menu` adds the `markmenu-pc.js` data: `CONTEXTS`, `DEFAULT_RINGS` / `default_rings`, `context_of`
  (sketch / face / edge / view), `ring_slots` (resolveRing + label / icon / disabled) and `clean_rings` (four contexts,
  eight slots, strings under 80); 1 test; 115 cc-part tests. `cargo check -p cc-ui-egui --lib` clean. Open: the ring
  drawing and pointer gestures / Shift+M in egui, the Settings › PartCraft marking-menu rows and `markRings` storage, the
  Studio window event bridge that would post `undo_events` (this crate has none).
- **P7.0, the 0.14.0 catalog overlay (FP14.partcraft.8).** `apps/partcraft/part/lang/0.14.0/en.json` holds the
  14 386 keys PartCraft 0.14.0's catalog adds to 0.5's (wording unchanged from that release; 108 keys it changed keep
  their 0.5 text, as CadCraft's overlay does), and `es-MX.json` the 12 609 of them that release's es-MX draft translates.
  `cc_part::i18n::PART_0140` lays them over the 0.5 catalog at run time: `t` / `has` look in 0.5 first, then the
  overlay, so every key ported so far and every UI call through `partview::tr` / `i18n::t` resolves. The 121 keys added
  to the 0.5 `en.json` / `es-MX.json` during P1–P6 stay there (the shared `lang_keys` test reads only the 0.5 catalog);
  their wording is already 0.14.0's. No key was removed from the 0.5 file. 1 unit test.

- **P7.1, wiring the landed models into the app (FP14.partcraft.9).** In PartCraft's UI modules
  (`studio/ui-egui/src/partview.rs`, `partpanel.rs`): `part.units` (`{name: "mm"|"in"|"infrac"|"ftin"[";step:N"] | "show"}`)
  sets `part.sizeUnits` through `part_units::units_for` / `drawing_units::Units::to_json` in one undo step (mm removes
  the key), notes `pc.units.status`; `part.rules` (`{name: "check"|"state"}`) reads `part.rules`, evaluates the part's
  parameters and features with `config_rules::check_params` / `rule_states` and writes the breaches, sets, off
  switches, conflicts and errors (or each rule's state) into the status note with the `rules.check.*` / `rules.state.*`
  words. The Part panel's part properties gained the `pc.units.label` combo (all four choices, through `part_units::
  choice_of` / `drawing_units::read_units`), the `pc.units.note` and a `rules.check` button shown when the part has
  rules. Both commands are added to `partview::COMMANDS` and to `run_cmd`. `cargo check -p cc-ui-egui --lib` passes. No
  UI command test is committed: rustc SIGSEGV'd repeatedly on this host building `cc-ui-egui`'s test target (five
  attempts, with the crate's artifacts cleared each time), so the commands' behaviour is verified only by the model
  tests in `cc-part` and by the type check. The one cross-app change: `apps/cadcraft/gcons/src/swsketch.rs` gained the
  two match arms for `cc_part::expr::Ast`'s `Logic` / `Not` variants (P2) — the SolidWorks-equation exporter matches
  the AST exhaustively and reports `swsketch.unknown_expression` for them; without the arms the workspace does not
  compile. Open: size boxes still use the 0.5 reader; no command/UI for extrude direction and start offset (the kernels
  do not build from them), the undo reporter/marking menu (no window event, no ring UI), My objects (no panel, store or
  `meshimport.js`), or the remaining P7 shared modules.

- **P7.2, the extrude feature in the file reader (FP14.partcraft.10).** `readers.rs` `read_design`'s extrude case now
  reads what 0.13/0.14 added: `read_start` (`start`: offset with `startOffset` ±1e6 / face with a `startFace` plane
  through `read_plane`, the `model.file.bad.the_start`, `model.file.bad.the_start_offset`,
  `model.file.in.its_start_face` messages; `"sketch"` or absent writes nothing, an offset of 0 is written), `twist`
  ([-3600, 3600], default 0 not written), `dir` (a direction ref through `read_dir`; `model.file.in.its_direction`) and
  `depthSq` (boolean, only written when `dir` is present and it is true; `model.file.bad.the_direction`). The extras are
  written only when they differ from `EXTRUDE_EXTRA`, so an old file reads and writes back the same.
  `readers::uses_design` now also sees `start: "offset" | "face"` (the file goes to version 3), as JS does. 2 unit tests.
  Open: the mesh kernel still builds extrudes square to the sketch and from the sketch plane (`extrude_dir.rs` /
  `start_offset.rs` gained no caller), the cut/other end conditions and `twist` are not used by the kernel, and 0.14's
  other feature fields (thin walls, `mid-plane` etc. beyond the 0.5 reader) stay as the 0.5 reader has them.

- **P1, units (FP14.partcraft.1).** `cc_part::unit_table` is `unit-table.js` function for function: the 69 rows of
  `UNITS` (exact fractions, π, `$INSUNITS`, `on`, decimals, marks) and `unit`, `unitsOf`, `factor`, `exact`, `convert`,
  `toBase` / `fromBase`, `angleToSlope` / `slopeToAngle`, `unitOfMark` (case-sensitivity, surface marks), `readNumber`,
  `parse` / `parseTo` (feet and inches, `3 ft 6 in`, degrees-minutes-seconds, percent, H:V, rise:run, signs including
  the offset scales), `format` (ft-in fractions, dms, H:V, rise:run, marks), `unitName`, `byInsunits` / `insunitsOf`.
  `cc_part::unit_prefs` is the stored preference of `unit-prefs.js`: `read` / `write` (the `cc-units` text, insertion
  order kept, broken and hostile entries read as the JS reads them), `units_on`, `is_on`, `star_of`, `set_on`,
  `set_star`, `reset_units`, `choices`, `default_unit`, `option_text`. 12 unit tests; 700 generated parse / format cases
  checked against the module under Node at zero differences while writing it. Open: the DOM part (`fillSelect`,
  `limitSelect`) and the Settings › Units dialog (`unit-settings.js`), and no command or panel calls these yet (the
  size boxes still use the 0.5 lengths reader).

## Against 0.12.1
  FP14.partcraft.39: `cc_part::unit_settings` is the Settings › General › Units dialog model of `unit-settings.js`:
  `dialog(prefs, tr)` lays out every kind of `Kind::ALL` with its `UnitRow`s (id, name through the translator / `unit_name`,
  mark, `show_mark` when the name says more than the mark, on / star, `on:<id>` / `star:<id>` focus keys and the
  `shell.units.star` / `.starred` key), the kind's `shell.units.kind.<kind>` title key, on count / total, the starred id
  and name, `shell.units.count` and the `show_nostar` hint; `name_of` is `unitName`. State changes stay `unit_prefs::set_on`
  / `set_star` / `reset_units`. 1 test (defaults, names / marks, star, switching off the star, count); 114 cc-part tests.
  Open: the egui dialog rendering and the Settings storage (`cc-units` through the host store), the DOM `fillSelect` /
  `limitSelect`.
- **S8c the "I'm new…" guided tour: the five-step card, its ring, the first-run offer and the shared "Don't show this
  again" memory are in `studio/ui-egui`.** `tour.rs` is the devshell's `app-newhere.js` (0.12.1's shell tour; see the
  spec gap below): Welcome, The eight apps, Settings, Help and information, You're set, with the task picker's suggested
  app, the 1-based progress and the reference's 3.5 s one-time offer. `start` / `open_at` / `advance` / `back` /
  `finish` / `skip` / `close`, `resume` after a dialog and the `offer_due` / `offer_visible` pair are pure; finishing,
  skipping and the X set the same `Hidden::newhere` flag S8a's "Messages you hid" list reads, so "Show again" brings the
  offer back and there is no second store. The overlay is a foreground card at the window's bottom-right (`card_rect`,
  16 px in, stepping round the ring to a free corner) with 0.12.1's words (`shell.newhere.*` in the overlay catalog), the
  dots, Next/Finish and the X; a 4 px-padded 3 px ring marks the app name for Welcome/The eight apps, the gear for
  Settings and the question-circle for Help, recorded from the app bar (so both presentations draw the same anchors).
  Enter/Right go on, Left goes back, Escape and the X close (the reference's Escape rule: a tour already remembered as
  done/skipped stays so); the card is `Modals::tour`, so the typing-anywhere rule never steals its keys. Opening Settings
  or About steps the card aside and closing returns to the same step. It opens from the Help panel's "I'm new…", the
  start screen's "I'm new…" button, the first run's 3.5 s offer (No thanks remembers it), and Settings › CadCraft ›
  First-drawing tour (Take the tour again; Start it by itself, `cad.tour_auto`, kept as `tourAuto`), plus the
  `app.newhere` / `tour.*` commands. Tests: 13 in `tour.rs` (steps and anchors, progress, start-next-back-finish-skip-
  close, the aside/resume path, the task→app order, the offer's gates, ring/card/offer geometry, and the commands
  writing the one memory) and 1 in `cadset` (the auto switch round-trips and Reset turns it on); `cc-ui-egui --lib`
  365 → **379 passed, 0 failed, 1 ignored** (+14), `lang_keys` 3/3; clippy clean; fmt clean. **Not done:** `app/tour.js`
  is a different tour (the six-step first-drawing toast: line, circle, move, trim, erase, dimension) and is not ported;
  the reference's Help step rows for Find, Lessons, Tutorials, FAQ, Support and News are omitted because this window has
  no such targets (the reference adds a row only when its control exists), and the About row is always offered though the
  port has no app-bar About button; the apps step lists the eight apps with "You are here" / "Suggested for you" but no
  Open links (the port opens apps from the start screen, not in a new tab); there is no `cc-tours` global switch, only
  the one `cad.tour_auto`; the start card S8a's list remembers is still not built, so the hub's button stands in for it;
  the ring is static (the reference pulses it when the system allows motion); and the crate has no GUI test harness, so
  the state machine and layout maths are tested, not pixels. Spec gap: the "I'm new…" tour lives in 0.12.1's devshell
  (`devshell/site/assets/js/app-newhere.js` + `core/components/app-newhere.inc`), not `app/tour.js`; the hidden list's
  `newhere` row and the Help › I'm new… link name that shell tour, so that is the one ported here.
- **S8b the classic workspace: a persisted ribbon / classic presentation, the classic bar over the ribbon's own command
  data, and an in-window tear-off are in `studio/ui-egui`; the SerenityOS window opens in the classic workspace with
  the ribbon one setting away.** The command data every presentation draws moved to the pure `studio/ribbon`
  (`cc-ribbon`: `COMMANDS`, `TOOLBAR`, `STYLES`, the File and Edit lists, the aids; labels stay keys), and
  `cc-ui-egui::ribbon` re-exports it, so no caller changed and the desktop window and
  `apps/cadcraft/cadcraft-serenity` cannot drift apart. The mode is `CadSet::presentation`
  (`settings.set {name: "cad.presentation=classic|ribbon"}`, kept in `settings.json` with the other prefs; Reset the
  app's settings leaves it, as it leaves the interface style), and Settings › Layout has the two radios in 0.12.1's own
  style words (`input.style.cadcraft` / `input.style.ribbon`): no new string. In the classic mode `ribbon::bar` draws
  one text menu title per toolbar group (File and Edit use the ribbon's File and Edit lists, View also carries the
  aids) over the docked toolbar rows, the command line at the bottom and the status bar stay as they were.
  `toolbar::toolbar_layout` packs the dock through `workspace::dock`, which is the Toolbar rows hook S8a added: Wrap to
  fit wraps, 2 rows and 1 row keep that many and the rest scrolls sideways. Tear-off: a group's title is its grip;
  dragging it past 4 px tears the group into a bar that follows the pointer, `workspace::clamp` keeps the whole bar
  inside the window on every drag and after a resize, and its x docks it again (a second OS window is not used — there
  is none by decision). Serenity: `chrome::Presentation::Classic` is the window's default (the ribbon band is height 0,
  the tools band wraps rows from the same `TOOLBAR` table, labels from the 0.5 catalog and aliases from `COMMANDS`),
  Settings › Workspace steps between the two, and `--presentation classic|ribbon` does it for a script or a
  screenshot. Tests: 15 pure models in `workspace.rs` (dock maths at 0/1/2/N rows, a group wider than the window,
  non-finite widths, clamp at every edge and on resize, press/drag/close, menu/registry parity) and 1 in `cadset`
  (round-trip, unknown reads back ribbon, reset keeps it); `cc-ui-egui --lib` 365 passed / 0 failed / 1 ignored
  (+16), `lang_keys` 3/3, `cadcraft-serenity` 116 passed (+1) and `cc-serenity-gui` +2 (the classic bands and the
  wrapped rows). **Not done:** torn positions are not persisted, a floating bar shows the group's buttons but not its
  More menu (that stays in the classic menu bar), the Serenity classic rows keep the window's own text menus (File and
  Edit rows that save/quit are window actions, not engine commands), there is no double-click-to-dock and no toolbar
  dock position (0.12.1's `set.toolbar_dock`, still top), and the desktop app still opens in the ribbon presentation.
- **S8a the 0.12.1 interface behaviours: typing anywhere, pop-ups kept on screen, two-stage tooltips, the full crosshair,
  the "they do not fit" question, units once on import, layout scope / Toolbar rows / Settings order / the hardware
  report, the one "Don't show this again" list, Problems v2, About › Report a problem, the selection-cycling list, the
  BPARAMS manager and the angular-text property row are in `studio/ui-egui`; S8c (the tour) is the next bullet.** `typing.rs` is the reference's focus rule (`cadcraft.js`'s document keydown and `app-input-ui.js`'s
  capture): a printable key with no dialog and no other text field goes into the command line wherever the pointer is
  (drawing, button, status bar); a dialog's own field keeps its text; a dialog with no field focused blocks the line
  behind it; Enter and Space with the page focused submit and Escape cancels (the `one_enter_per_frame` test still
  splits a frame at the first Enter). The window moves the events (`raw_input_hook`) and the rule is a pure state machine
  (7 tests), including the docked-layout and canvas-pointer cases. `tips.rs` is `app-tooltips.js`'s two stages (name,
  key and typed word at 120 ms; the full help at 900 ms; a one-line tip never grows), wired into the toolbar and the
  ribbon's buttons and groups; `popfit.rs` is `app-popfit.js`'s `fit`/`place` (right/bottom overflow moves left/up, the
  margin, a pop-up larger than the window), used by Quick Properties. Menus themselves are egui popups, which already
  flip and clamp at the window's edges; `fit.rs` is `app-fit.js`'s measurement (drawing under 40 % of the height or 260
  px, top bars past 45 %, drawing under 20 % of the area, the 1.8 s settle) and its Yes/No/Don't ask again/Learn more
  dialog, with Yes putting the toolbar on one row. The crosshair gains 0.12.1's fourth size, `set.full_screen`
  (CURSORSIZE 100: the arm is clipped by the canvas), and the shell's edge-to-edge switch is a settings row.
  `importunits.rs` is `import-units.js` (name/size/last-modified keys, the name-only fallback, the 300 most recent, the
  stated/remembered/ask rule, units stated in a text file's first lines, the reference's `MM_PER`); a DWG/DXF that states
  no units opens the one `unitsdlg` question before it is used, Cancel closes the drawing it just read, and the answer is
  remembered in the window's settings. `layout.rs` has the two layout keys (`Every app` / `This app`, with Every app
  dropping the app's own entry), Toolbar rows (`rows_for`: wrap, two rows or one, and when it scrolls), the General and
  CadCraft section orders (`sort_by_order`, `GENERAL_ORDER`, `CADCRAFT_ORDER`) and the hidden list's four rows (start
  card, other apps' cards, "I'm new", the fit question) with Show again / Show all. `hardware.rs` builds the exact report
  Settings previews (the reference's `hardwarePayload` shape with this machine's OS, architecture, cores and memory;
  `facts.arch` is this port's addition, the GPU and WebGL fields stay null, and nothing is sent). `problems.rs` is the
  v2 model (three severities, source kinds, stable ids, the 240/80/1000/50/6 caps, accept with a reason only where the
  reference needs one, the fingerprint and the report), the CadCraft findings `problems-cadcraft.js` makes (zero-length
  lines, zero-radius circles/arcs, exact duplicates, substituted fonts, the reader's notes) and a panel whose fixes select
  the objects and run the window's ERASE as one undo step. `about.rs` is About › Report a problem: name, email, what
  happened, up to three screenshots, the reference's validation (`shell.about.need`), the composed report with
  `shell.about.diag`, and the owner's attribution exactly (application name and `env!("CARGO_PKG_VERSION")`, the
  CadCraft 0.12.1 source line, Apache-2.0, "Includes strings and asset descriptions from CadCraft 0.12.1"). This build
  has no HTTP client, so Send composes and keeps the report and shows the reference's "Reports are sent from the
  website" line; it never claims delivery. The selection-cycling list (`cycle.rs`, the reference's `cycleStep` and its
  Tab/arrow/Enter/Esc keys) opens where overlapping objects are clicked when Settings › Selection cycling is List, and
  the hovered row is outlined on the drawing; `UiHost` finally answers `pick_all`/`selection_cycling` (the engine's
  cycling path had no host before). `blockparams_ui.rs` is the BPARAMS manager (parameters with their kind, formula and
  value; visibility parameters, their formulas, states and Show/Hide removal; the driven lists' counts; the selected
  reference when there is one) and `cc_engine::props` gains the missing `dim.atxt` definition (0.12.1's Angular text:
  On the arc / Outside / Inside) so the Properties panel draws the row S7/S4b named. Tests: 349 passed, 0 failed, 1
  ignored in `cc-ui-egui --lib` (+51 over the 298 at the start of the slice) and `lang_keys` 3/3; the new pure models
  carry 50 tests. **Not done:** the non-Latin keyboard-layout tables and the keypad decimal key (`keylayout.js`; this
  slice implemented the focus rules, not the layout remapping), PICKSTYLE and group selection (the reference's row needs
  groups, which this port does not have), tear-off toolbars beyond the in-window bars (S8b), the start card itself (the hidden list
  carries its memory; the card is S8b), the reference's xref link findings in Problems (this port does not expose a
  missing linked drawing to the panel yet), accepting with a one-click "Override / none given" reason (the model needs
  a reason and the panel asks for none in its Accept… path, so an error would be refused rather than overridden), the
  BPARAMS reference-value editors (the panel names the reference but does not edit its own values yet), the About
  screenshots (the count is kept; no file picker or thumbnails), and sending a report (no HTTP client by decision). The
  `bpm.apply` label is this port's own (the reference edits on change); every other new string is 0.12.1's own key in
  `assets/lang/cadcraft/0.12.1/en.json`. Spec gap: the reference's report preview reads the browser's GPU limits and
  device memory; a desktop window has neither API here, so those fields are null (memory comes from `/proc/meminfo`).
- **S7 parametric blocks: the model, the driven geometry, the matching rule, the commands and the file carriage are
  done; the BPARAMS manager landed in S8a, the PBLOCK grip handles and PBEXPORT are next.** `cc_cad::blockparams` is
  `blockparams.js`
  + `paramblock.js`'s model: a parameter (name, formula, kind, note and the value set `min`/`max`/`step`/`list`),
  visibility parameters with their states and object keys (`bpk`), the parametric lists (actions, grips, size tables
  and `k`, drawing units per parameter unit), and a placed reference's own values and states — with every cleaning
  rule and cap of the reference (200 parameters, 20 visibility parameters, 64 states, 100 000 objects, a 1000-unit
  formula, 400 actions, 40 grips, 12 tables of 24 columns and 400 rows, 2000 copies, 200 000 parts). A file's record
  is hostile input: each piece is checked on its own and dropped when unsound, never made to throw. `cc_cad::expr` is
  the formula language at L1 — the repository already ports `expr.js` in `cc-part`, but that crate is L2 and depends on
  `cc-cad`, so it cannot run while a drawing is read — with the same grammar, precedence, units, functions, tolerances
  and English messages. Values are evaluated in dependency order (a cycle names every parameter on it), each checked
  against its kind and its value set; `state_of` takes a state by its `when`, else by its 1-based place, else the
  default / the reference's own choice. The same module has `resolve_bp`, the value-set reader and writer
  (`300..2400 step 50`, `6, 8, 10`), `table_row`/`table_values` (matching an instance's values to a row),
  `ref_set_value`/`ref_set_state`/`ref_set_table`, and the editing operations the commands use.
  `cc_cad_geom::blockparams` is `BP_OPS` + `applyActs`: move, rotate, scale, mirror, stretch (the frame, the sagitta
  rule, an arc with one end in the frame keeping its height), array and polar array with the copy caps, set (a
  polyline's `x0`/`y0`/`b0`/…), label (`'W {W} x {D:1}'`) and show; arcs, circles, text and references take their new
  angle by adding, as the reference's `bpTx` does, so a parametric block never measures an angle back through
  `atan2`. It also has `grip_list`/`grip_drag` (linear, angle, flip, list; the value fitted to its value set),
  `ref_grips` (world coordinates on a turned and scaled reference) and `ref_grip_move`/`ref_flip`. `cc_cad_geom::blockmatch`
  is `blockmatch.js`'s matching rule: `same_entity` with the reference's tolerances (a line either way round, a
  polyline walked backwards with its bulges negated, angles modulo a turn, properties unless ignored), `find_repeats`
  (the rarest sized object as the anchor, the pattern point farthest from it, one similarity per landing, verification
  object by object, no object in two matches, the work cap and `partial`), and `decompose`.
  **Commands:** `BPARAMS` (BPM, BLOCKPARAMS) and `-BPARAMS` with the reference's prompts — Parameter (name, Remove,
  formula, kind), Visibility (new, Formula, Rename, Remove), State (New copying the default, Rename, Remove, When),
  Assign (Show/Hide/Free, in the block editor only), Reference (its own value or state) and Done — taking the block
  from the open block editor, a selected reference, or a typed name. `PBLOCK` (PARAMBLOCK, PBK) adds an action
  (Stretch, Move, Rotate, sCale, mIrror with `when`, Array, Polar), a grip (Linear with a direction and a change per
  unit, Angle, Flip, liSt over a parameter's values / a size table / a visibility parameter), a size table (columns and
  rows typed `name = v, v`) or a parameter's value set, and removes one. In BEDIT the edits belong to the editor and
  BCLOSE Save keeps them; outside, each edit is one undo step on the definition (a reference edit one on that
  reference). **Files:** the definitions, their objects' `bpk` keys and each reference's own values travel in
  0.12.1's own `CADCRAFT_BPARAMS` block as `CCBPR:<n>:` pieces (rebuilt from the drawing at every save, so no stale
  `meta` copy), through DXF R12/2000 and every DWG version; a reference is found by its space, its place among that
  block's references and its insertion point, so a reference another program moved drops its values instead of taking
  another's. `Doc::load` puts the payload back on the definitions and references and never keeps it in `meta`.
  Tests: 33 new: 11 model (cleaning field by field, the caps, instance cleaning, dependency order and cycles, states by value
  and place, value sets, table rows, reference edits, the list caps, editing refusals, payload round trip), 5 formula,
  6 driven-geometry, 5 matching-rule, 5 end-to-end command and 1 file-carriage test (DXF R12/2000 and every DWG
  version); behaviour was pinned by running `blockparams.js`, `paramblock.js` and `blockmatch.js` under node on small
  fixtures (the cleaning edge cases and caps, kind and value-set refusals, the state fallbacks, every action's output,
  the grip arithmetic, the table row match, the exact payload bytes, and the matching rule's matches/work counts).
  **Not done:** the PBLOCK grip handles on the canvas and the Properties › Custom rows (`studio/ui-egui`, the UI slice);
  the BPARAMS manager and its `block_params` host hook landed in S8a (`blockparams_ui.rs`), though it does not edit a
  reference's own values yet; `PBEXPORT`
  and the Library item format; `blockmatch`'s `planConvert`, `suggestPlacements` and `shapeSignature`, and with them
  the BCONVERT / BSEARCH / BREPLACE commands; `blockcopy.js`'s file form (`XBlock`) has no `bp` field yet, so copying a
  parametric block between drawings loses its parameters (the clipboard inside one drawing does carry them);
  `refChoices` (the menus a list grip opens) is UI work; and the formula module is a second L1 copy of `expr.js` that a
  future shared crate should replace in both `cc-part` and `cc-cad`. A spec gap: the reference's turns use its inline
  fdlibm kernels; here `cc_cad`'s parser and `cc_cad_geom`'s turns use the crate's fdlibm `jsin`/`jcos`, the same
  approximation but not promised bit-for-bit against V8 at non-multiples of 90°.
- **S6b the plotting window: the Plot dialog, the page setup manager, the preview and a multi-sheet plot are done; the
  plot style table editor and the other programs' plot settings are next.** `studio/ui-egui/src/plotdlg.rs` is
  `plot-ui.js` + `pagesetup-ui.js`: the Plot dialog has the reference's fields in its order — the sheet note, the page
  setup row (the named picker, Update, Manage… and the Save as new name), area and Pick, paper (the standard papers and
  the drawing's own sizes with their margins), orientation, scale, plot style table, line weight, pictures, and the
  centre/offset row — then the preview column and the foot (status, All sheets in one PDF, Open to print, Download
  PDF). The style picker replaces the 0.5 ink switch, as 0.12.1 has it, and the colour table is what makes a plot
  colour. `PAGESETUP` (PSETUP) opens the page setup manager: the list with each setup's paper, plot area and scale,
  table and the current marker, the where line for the open sheet or the model, Set current, New, Modify, Rename,
  Delete, the reference's full form (name, paper, orientation, area, window corners, scale, centre/offset, table, pen),
  the paper sizes a person adds with their margins, and its messages. Every action that changes the drawing is one
  `doc.change`/`set_meta` undo step through the `plot.setup.*` and `plot.ps.*` commands; a page setup of a person's own
  paper with no key can be read and plotted, though the form cannot make one (it offers the drawing's papers). `PLOT`
  now starts from the sheet's or the model's current page setup (`pagesetup.js`: "PLOT starts from the current one"):
  paper, area and window, 1:n or fit, centre and offset; a sheet keeps its own paper and takes the setup's table and
  pen. `cc_io_cad::plot::model_sheet_opts` is `modelSheet` with a page setup's paper, margins and offset, so the custom
  paper's margins and the offset show in the preview and the PDF (`model_sheet` keeps its old signature and
  behaviour). The preview draws the same display list the PDF does, through the chosen table: the sheet in white with
  the reference's 25 % shadow and 1 px frame, the view clip, fills and strokes with their alpha, points, the text
  background masks, and the text at its own height (the cap height over 0.718), line spacing, horizontal and vertical
  alignment and rotation; `preview_fit`/`preview_map` are pure and tested. All sheets in one PDF writes
  `to_pdf_pages` directly: one page per sheet at the sheet's own paper and orientation, a bookmark each, the sheet's
  own plot style table (the model's or the sheet's, else the dialog's) and the dialog's pen. A genuine S6a bug is
  fixed: `pagesetup::upsert` remaps the sheet map on a rename as the reference's manager does, not only the model. The
  catalog gained the `pagesetup.*` and `plotstyle.builtin.*` strings (0.12.1's own words) and the `dimx.*`,
  `dxf.save.*`, `etransmit.*` and `gisimp.*` keys earlier slices already printed, which the `lang_keys` gate found
  missing at HEAD. Tests: 14 plot-dialog tests (the defaults, the setup round trip, the form's validation, the custom
  papers, the manager's commands, the undo steps, PLOT from the current setup, the preview fit and corners, the style
  assignment and the two-page PDF read back), 1 new assertion in the page setup suite, and the `lang_keys` suite;
  `cc-ui-egui --lib` 298 passed, 0 failed, 1 ignored; behaviour was pinned by running `pagesetup.js` under node (the
  custom paper and its margins, the portrait turn, `setupFromState`, upsert/rename/clash) and reading
  `plot-ui.js` + `pagesetup-ui.js` for the fields, order, defaults and messages. **Not done:** the plot style table
  editor (the dialog's Edit tables… runs `PLOTSTYLES`, which still has no window and prints its note), writing
  `.ctb`/`.stb` files and the manager's Import (copy from a drawing), the 0.12.1 dialog's Download PNG / Download SVG
  (only Open to print and Download PDF are here), the printer box's transport (the Print dialog and its job settings
  are here as `PRINT`, this port's own: the reference's PRINT is PLOT; sending the job to a printer is the IPP slice,
  and presets are kept only while the window is open), pictures in the preview (the PDF takes
  them), a text's width factor and oblique/italic (height, alignment, line spacing and rotation are drawn), the
  other programs' plot settings (PLOTSETTINGS objects and LAYOUT plot-settings groups) on the file side, and the
  reference's per-sheet `layout.pageSetup` shape (this port keeps the sheet map inside one record, as S6a says).
- **S6a plotting round 2: named page setups, plot style tables and a PDF that carries layers — model, files and the PDF
  writer done; the Plot and Plot-styles dialogs and the page-setup UI are next.** `apps/cadcraft/io-cad/src/pagesetup.rs` is
  `pagesetup.js`: the setup record field for field (paper key or its own size, the long side first; orientation; area and
  window; 1:n or fit; centre and offset; style; pen; `fromFile`), its cleaning and caps (200 setups, 100 papers, the
  64-character name rule, a custom paper 10–20 000 mm a side with margins below half the short side, a window with no
  rectangle or an unknown area falling back to extents, a scale of 0 or ≥10⁹ as fit, a pen outside 0.01–5 mm as 0.25),
  `upsert` keeping a rename's place and refusing a name without case, `remove`, `copy_from` (the reference's " (2)" and
  the custom paper coming along), `paper_for` turning a portrait paper a quarter **and its margins with it**,
  `sheet_options`, and the current setup of the model or a sheet. The record travels in the drawing's own block
  `CADCRAFT_PAGESETUPS` (`CCPAGESETUPS:<n>:` pieces; the fourth row of `layerstates_file::META_BLOCKS`) through DXF R12,
  DXF 2000 and every DWG version, cleaned and capped on the way in. That work also fixed a latent carriage bug: a DXF
  reader trims every 1000 string, so a cut beside a space ate it — the payload's spaces are now written `\u0020` (JSON
  reads them back), which also repairs layer-state and layer-filter names with spaces. Difference from 0.12.1: the
  reference keeps each sheet's choice on the layout (`layout.pageSetup`) and the whole record inside the plot style
  block's `CCPLOT` payload; here the sheet map is part of the record so it rides one block, with the same semantics.
  `apps/cadcraft/io-cad/src/plotstyle.rs` is `plotstyle.js` + `stb.js` + `ctb.js`: colour tables (255 ACI pens) and named
  tables (styles, `Normal` first), their cleaning and caps (50 tables, 255 styles, 40 lineweights, reserved built-ins),
  `aci_of` (the smallest ACI wins, as the reference's 255→1 map overwrites: 1 and 10 are both `#ff0000`), `apply_pen`
  (an explicit colour, gray, screen blend, a pen's lineweight snapped to the table's own list, cap and join),
  `pen_of` / `set_pens` / `pen_style_of`, `style_of` (an unknown named style is `Normal`; an object's unknown style
  falls back to its layer's style, which is what `namedDoc` + `namedEntities` do), object styles from
  `CADCRAFT_PSTYLE` xdata and layer styles from `pstyle`, and reading real `.ctb`/`.stb` bytes (the header search for a
  zlib body, `parseBlocks`, `penFromValues`, the 8 MB/16 MB caps). Only the reader is ported; the table *writer* is not.
  `display_list_with` feeds the table's pens into strokes, fills, texts, points and masks (and carries the pen's cap and
  join); the walk reports each object's layer and named style (a `WalkOut` seam, `WalkOpts.object_style`), and a layer's
  `pstyle` now survives `Doc::load` (unknown layer keys are kept in `Layer.extra`). The PDF writer (`plot.rs`) writes
  layers as optional-content groups exactly where the reference does: only when a sheet uses two or more drawing layers,
  PDF 1.5, `/OCProperties` in the catalog, each page's `/Properties`, `/OC /OCn BDC … EMC` round each object's marks, and
  the `/OCG` objects last (one per layer name, first-use order). Pen end and join styles are written as `J`/`j`; text
  stays real Helvetica `Tj` (never outlines); the MediaBox is the paper in points with the orientation applied; and the
  multi-page path (one page per sheet, its own size, a bookmark each) was already there and is now tested with an A3
  landscape and an A4 portrait sheet. **Commands:** `PAGESETUP` (PSETUP) and `PLOTSTYLES` (STYLESMANAGER, PSTABLES) are
  registered with the reference's lines and host hooks (`page_setup`, `plot_styles`); 0.12.1's commands only open the
  dialogs, so that is all they do here too. Tests: 8 page-setup, 9 plot-style (including the reference's own
  `tests/data/site.ctb` and `site.stb`, written by `writeTable` in the `cadcraft-v0.12.1` worktree, which pinned that a
  gray pen is written as its gray colour and a lineweight as an index — 0.35 in a `[0.13, 0.25, 0.5]` list reads back
  0.25), 6 new plot tests and 2 engine end-to-end; `cc-io-cad` 45 unit + 69 integration and `cc-engine` 55 + 82 green,
  clippy clean. Behaviour was pinned by running `pagesetup.js`, `plotstyle.js`, `stb.js` and `ctb.js` under node
  (cleaning edges, the portrait margin rotation, the screen/gray/snap arithmetic, the ACI order, the named-style
  fallback, and the files). **Not done:** the plot-style table editor (S6b added the PAGESETUP manager, the Plot
  dialog's page-setup row and PLOT's start from the current page setup); the other programs' side of the carriage
  (`setupToFile`/`setupFromFile`/`setupsFromFile`:
  named PLOTSETTINGS objects and LAYOUT plot-settings groups in DXF/DWG) — only our own block travels; writing
  `.ctb`/`.stb` files and the Import button; a pen's linetype and hatch fill style are read and kept but the plot applies
  only colours, lineweights and cap/join; `usedColors`; PDF underlays and pictures in layers (a picture is grouped, an
  underlay has no reader here); shared-block forms (`plotblocks.js`); embedded fonts for non-WinAnsi text; and the point
  cloud.
- **S10 files round 2: pack, GIS import, the saved view and the `.dwl`/`.dwl2` pair — model and files done; the
  dialogs and the window are next.** `apps/cadcraft/io-cad/src/etransmit.rs` is `etransmit.js`: the drawing and, in turn, the
  drawings it links, its pictures (IMAGEDEF), PDF/DWF/DGN underlays, the fonts its text styles name and the plot style
  tables its layouts name, with paths made relative inside the copies and a report text; a drawing whose paths already fit
  is copied byte for byte, and the drawing on disk is never touched. The path rules are the reference's
  (`normPath`, `relativeRef` = `".\sub\a.dwg"` / `"..\a.dwg"`, the `XRefs`/`Images`/`Underlays`/`Fonts`/`Plot
  Styles` folders, a picked file under its kind) and the report's sections are its keys. A missing file is listed as hard
  (an xref, picture or underlay) or soft (a bare font name) and never silently dropped. `apps/cadcraft/io-cad/src/zip.rs` is the
  reader/writer: the writer is `sheetset-archive.js`'s (UTF-8 names, CRC-32, stored or raw-deflated whichever is smaller)
  and the reader is the port's own hardening — 10 000 entries, 200 MB an entry, 512 MB together, a 1000× expansion
  cap, and a name refused before use when it is empty, absolute, a drive letter, has a backslash or a `.`/`..` component,
  or holds a control character. Deflate is zlib-rs at level 6, so the bytes differ from the browser's
  `CompressionStream('deflate-raw')` while the contents, CRC and sizes are the same. Tests: 5 zip unit, 2 etransmit unit
  and 6 integration (a picture + xref pack → unzip → reopen with the same references and the original untouched; a
  missing file reported; a picked file; a no-op second pack; zip-slip and size/ratio bombs refused). **GIS import:**
  `apps/cadcraft/io-cad/src/geojson.rs` is `geojson.js`'s reader (FeatureCollection / Feature / bare geometry /
  GeometryCollection, one layer per kind, the old `crs` member, field types from the values, the notes and caps),
  `shapefile.rs` is `shapefile.js`'s reader plus `dbf.js` (Point/MultiPoint/PolyLine/Polygon and Z/M variants, M dropped,
  MultiPatch refused, the shapefile ring rule, a `.dbf` through encoding_rs), and `gis_import.rs` is `gis-import.js`
  (the plan: points → POINT or an insert of `GIS_<layer>`, lines → one polyline per part, areas → one closed polyline per
  ring; `CCGIS` xdata `layer=…`/`name=value`; attribute blocks; the 500-layer, 250-character and `CCGIS` rules; one
  `Doc::change`). Tests: 2 geojson + 2 shapefile unit and 6 integration (a small GeoJSON of points/lines/polygons to the
  right entities, a hand-written point shapefile with two records and a `.dbf`, malformed short/header/cut/MultiPatch
  input refused, a geographic file without a target not imported). **Saved view:** `apps/cadcraft/io-cad/src/viewstate.rs` is
  the record (`clean`, `toValue`, `SHEETVIEW:cx|cy|h|name` strings, `viewStateFromRecords` of the first `*Active`
  record); `dxf_read`/`dwg_import` put it in `doc.meta.viewState` and `dxf_write`/`dwg_save` write it as the *Active
  record's centre 12/22 and height 40 plus CADCRAFT xdata, through R12, 2000 and every DWG version; `cc_engine::savedview`
  is the Open policy (`openView` = restore/extents, `saneView`'s extent touch and size bounds, `zoom = view.h / vs.h`, a
  sheet open on load keeps the model view for the way back). Tests: 2 viewstate unit + 3 file round trips, 4 savedview
  unit. **Locks:** `cc_engine::foreign_lock` is `foreign-lock.js` for the pair other DWG programs write: `Plan.dwg` →
  `Plan.dwl` (three text lines) and `Plan.dwl2` (the `<LockFile>` XML), a tolerant reader under the usual element names,
  `ours` told apart by `<Application>CadCraft</Application>`, `judgeForeign` (none/other/ours/unreadable), and the keeper
  (`look`/`take` with force keeping a foreign pair untouched, `release` only when still ours, `releaseAllNow`, `sweep`);
  a local zone offset is passed in, never read. Tests: 4 unit. The engine commands `ETRANSMIT` (ARCHIVE, ETR) and
  `GISIMPORT` (GIS, SHPIN) are registered and print the reference's "not available here" line when the host has no dialog
  hook; 3 end-to-end. `cc-io-cad` 45 + 46 and `cc-engine` 55 + 80 green, clippy clean. **Not done:** the ETRANSMIT /
  GISIMPORT dialogs and the folder/file pickers (host hooks `open_etransmit` / `open_gis_import`, default absent; the
  window slice owns them), and the saved sheet views are read but the window has no per-sheet view map to apply them. The
  port's coordinate-system catalog is a small fixed table (WGS 84, UTM zones, the common projected systems); there is no
  projection or datum mathematics, so a source and a drawing system that differ are refused with a note instead of a
  wrong number (a caller can pass `PlanOptions::transform`). The `.dwl` time parser takes ISO and day/month/year forms,
  not month names. Our own `.cclock` lock and `WHOHAS` (0.12.1's `drawing-lock.js`) are **not** ported in this slice: the
  task names the foreign pair, and the reference has both. One port change outside `io-cad`: a single `*Active` record
  with a view height or centre (`cc-io-dwg`'s writer) is no longer discarded as "not a split screen", because the saved
  view is one record. Commands were pinned under `node` where they could run (`etransmit.js` path/scan/report behaviour,
  `geojson.js`/`shapefile.js` readers, `viewstate.js` clean/sane/sheet strings, `foreign-lock.js` encode/parse/judge);
  `gis-import.js` itself needs `proj4`, which the worktree does not carry, so its plan was pinned from the source and the
  reader tests.
- **S4a associative dimensions and the text grip: model, commands and tests done; the file side and the panels are
  next.** `apps/cadcraft/cad/src/dimassoc.rs` is `dims-assoc.js`: the token an object carries in `e.xd.CADCRAFT_DSRC`
  (`[[1000, tok]]`), a dimension's `assoc` record (`{ p1|p2|c: { t, g }, o: { t } }`), the named features an object
  offers (a line's `p1`/`p2`/`m`, a polyline's `v<i>`, an arc's `c`/`a0`/`a1`/`m`, a circle's `c`, a
  point/insert/text's `p`), `host_at` with the reference's hair (`1e-6 * max(1, |x|, |y|)`, ten times at a snap) and
  its exclusions (dimensions, multileaders, viewports, hidden objects), `reassociate` (points go to the feature at
  once; a radial dimension rides the whole circle/arc through `on_curve`/`curve_fits`) and `disassociate`. The update
  rules are the reference's, in its order: the object moves → the tied points follow, and the dimension line comes
  along when every tie moved the same way (a linear/aligned dimension needs both, an ordinate one, a radius its three);
  a tied point dragged by hand in the same step ends that tie only; the object erased ends the tie; a copied object
  gets a token of its own and a copied dimension ties to the copy at its point. `install()` puts it on the drawing's
  change path (`dimAssocHook`), so a follow is part of the MOVE's own undo step; the engine installs it in
  `Engine::new`. A file's `assoc` is hostile input and is cut to the four link keys, a 1–40 character `[A-Za-z0-9_-]`
  token and the file side's feature-name shape (at most four links). **The commands** are `DIMREASSOCIATE`
  (DRE/DIMREASSOC), `DIMDISASSOCIATE` (DDA/DIMDISASSOC) and `DIMTEDIT` (DIMTED) with 0.12.1's prompts and lines
  ("Specify first extension line origin on an object (Enter keeps it)", "Select arc or circle (Enter skips this
  dimension)", "Dimension text [Left/Right/Center/Home/Angle]", "Tied {n} dimension points to objects. They follow
  when the objects move.", "Freed {n} dimensions from their objects ({skipped} were not tied).", "{n} dimensions are
  not linear or aligned: their text stays where the style puts it."). **The text grip** (`dimtext-grip.js`) is in
  `cc-cad-geom`: `dim_line_points` (with the reference's oblique branch), a finite `tp` puts the drawn text centred on
  it and leaves the dimension line whole, `grips` shows `loc` away from the text (the end of a linear/aligned
  dimension line, a fifth of the way along an angular arc) and appends the `tp` grip, and `grip_move` stores a dragged
  `tp`. Tests: 14 in `cc-cad`, 4 in `cc-cad-geom` and 5 end to end in `apps/cadcraft/engine/tests/commands.rs` (a tie plus
  MOVE plus UNDO; DIMTEDIT's five options over a `tp`/`just` a file brought; DIMDISASSOCIATE then MOVE; a radius
  dimension's curve path and its "not linear or aligned" message); `cc-cad` 49, `cc-cad-geom` 21 and `cc-engine`
  142 (47 unit and 95 integration), 212 in all, green. **Spec gap:** 0.12.1 has no `DIMASSOC` command — `$DIMASSOC` is only a
  saved DXF header variable (`dxfver.js`) — so none was invented. **Not done:** plan2d's wall centre-line features and
  `tieToWalls` (plan2d is not part of this port, so an insert offers only its point and a `wt…` feature resolves to
  nothing); DIMBREAK's automatic gaps (`brk.auto` of the same hook) and DIMSPACE / DIMJOGGED / angular text placement
  / the decimal comma, which are S4b; carrying `assoc` and `tp` through files (0.12.1's `CCDIMX:` xdata in
  `dims-file.js`, `io-cad` is out of this slice), so they live in the drawing for the session until the writers carry
  them; and the Properties panel's Associative switch (`propdefs.js`, `studio/ui-egui`).
- **S5 DXF versions: done.** `apps/cadcraft/io-cad/src/dxfver.rs` is `dxfver.js` (the 2000–2018 table with AC1015–AC1032, the
  Save-as ids, UTF-8 text from 2007, gradient hatches from 2004, BLOCK_RECORD 280/281 from 2007, and the header
  variables each release adds — with `$XCLIPFRAME` changing from a 290 true/false group to a 280 0–2 group in 2010 and
  `headerMinVersion`). `dxf-binary.rs` is `dxf-binary.js`: the 22-byte signature, the wide and 1-byte-code group
  streams, every group-code type, exact doubles, the header's code page and UTF-8 rule, cut files strict or tolerant.
  `dxf-keep.rs` is `dxf-keep.js`: `scan_keep` (entities of types the reader has no handler for, in the block or sheet
  they were in; the OBJECTS it has no use for, reached through the root dictionary; CLASS records; linetypes with shapes
  or text; named VPORTs; tables it has no use for; header variables it does not write), `plan_keep` (a record of a type
  newer than the version saved, or whose owner is gone, is dropped; a pointer to one of our own records is renamed) and
  `emit_raw`. A raw NUL in a string is written as `\U+0000`, the text form's own escape, not substituted: the
  reference's ASCII path writes a space, but its writers never put a raw NUL in a string and a substitution would lose
  the value; the escape reads back as the same NUL (tested through text and binary saves). `write_dxf2000` grew `opts.version`/`opts.no_keep` and `write_dxf_version(doc, version, binary)` saves
  2004/2007/2010/2013/2018 in text or binary; `read_dxf` stores what it does not model in `doc.meta.dxfKeep`, and
  `import_bytes` opens a binary DXF. Tests: 18 new unit tests (`dxfver` 3, `dxf_binary` 7, `dxf_keep` 8) and 10 in
  `tests/dxf_versions.rs` (a text round trip per version, the header per version, UTF-8 vs `\U+` escapes, three binary
  round trips plus `import_bytes`, an unknown MESH/class/XRECORD kept across two saves, a 2004 save leaving the
  2010-only MESH out and saying so, `no_keep`, every `save_bytes` id, and a NUL in a text value through both a text and a binary save); `cc-io-cad` 32 +
  10 + 6 + 5 + 9 green, clippy clean. **Not done:** an opened file's entity handles are not remembered on the modelled objects (0.12.1's FX.240), so
  an extension dictionary owned by a *known* entity is left out (an unknown entity keeps its handle and its dictionary);
  the page setups, PDF underlays, scale lists, groups and geo objects the 0.12.1 writer regenerates are still not
  ported; and the Save-as version picker is window work, not files.
- **S2 layer filters: model, command and files done; the panel bar is next.** `cc_cad::layerfilters` is
  `layerfilters.js` (a rule: name pattern with `*`/`?`, colour as ACI or `#rrggbb`, linetype pattern, on/frozen/locked/plot
  true/false/any; cleaning and the 200 cap; matching where a missing linetype is Continuous and a missing colour 7;
  save/replace/rename/delete in `doc.meta.layerFilters` as one undo step each; `visible_by_filter` for the filter in use,
  which is window state as in 0.12.1). `LAYERFILTER` (LF) / `-LAYERFILTER` puts it on the command line — 0.12.1 has it
  only in the Layers panel's filter bar, and the command says so — and the rules travel with the drawing through block
  `CADCRAFT_LAYERFILTERS` (the payload module is now a table of 0.12.1's own records, so DXF and DWG carry each one).
  Tests: 6 in `cc-cad`, 1 unit + 1 end to end in `cc-engine`, 1 round-trip over DXF R12/2000 and every DWG version in
  `cc-io-cad`. The Layers-panel bar is there too (`studio/ui-egui/src/layerfilters_ui.rs`): the drop-down (All layers or
  a saved filter, which narrows the layer list through `visibleByFilter`), the funnel that opens the rule form (name,
  names, colour, linetype, and the four Any/Yes/No switches; Save/Delete/Close typing the `LAYERFILTER` prompts, so each
  is one undo step) and 0.12.1's "n of total layers match" count; 2 tests. The filter in use is window state, as in the
  reference - opening a drawing starts on All layers.
- **S3 selection upgrades: model ported, the prompt flow and the cycling list are next.** `cc_engine::selectpoly` is
  `selectpoly.js`: `poly_kind` (WP window / CP crossing, anything else nothing), `poly_hits` (a closed polygon of 3+ points
  tested through the lasso's own hit test, which is 0.12.1's `lassoHits` call), `cycle_items` (a row per id the drawing
  still has: type, layer, label) and `cycle_step` (wrapping, both ways, an empty list at 0). 4 tests, `cc-engine --lib`
  45 green. **At the prompt:** `WP` and `CP` are hidden options of every "Select objects" (so `?` lists them); they take
  corners until Enter, `U` undoes one, refuse fewer than three ("A polygon needs three points. Nothing selected."), and
  the polygon is kept as a `SelWin::Poly` so STRETCH treats a CP as its crossing polygon. A window polygon holds an
  object **wholly** — an edge through it excludes it (found the hard way while porting: the first test polygon had its
  edge on the line's start and correctly selected nothing). End-to-end test over ERASE with both keys. **Open:** the
  clicking-through-overlaps behaviour and the list at the pointer, and `PICKSTYLE`.
- **S9 XDLIST / XDATA / REGAPP: model and commands done; the file's application table and the LISP side are not.**
  `cc_cad::xdata` is `xdata.js`: registered applications in `doc.meta.regapps`, an object's extended data in
  `Entity::extra["xd"]` (by application, in file order, with the reference's kinds — text, layer, handle, point, real,
  integer, long, control brace — its 255-character text/layer bound, the -32768..32767 and 32-bit integer ranges, the
  1-to-31-character application name and the `checkName` class, and the 16 KB measure `SIZES`), plus add/list/edit that
  assume a `doc.change`. The measure is the reference's: run under node, 0.12.1 prints "16349 bytes of extended data
  still free" for ALPHA `[1070, 3] [1040, 1.5]` + ZED `[1000, "z"]`, and the port's `room` gives the same. The commands
  are `XDLIST` (XDL), `XDATA` and `REGAPP`, registered beside the layer commands: `XDLIST` prints exactly what 0.12.1
  prints ("Line 1: 16349 bytes of extended data still free", "Application ALPHA: 2 items, 21 bytes",
  "No extended data on the 1 selected objects."), `XDATA` takes A/R/E/X/L (default A) and S/R/I/L/P/A/H/B/E/D items
  (default D, S when empty), `REGAPP` lists, adds and answers `had`, and the refusals (readonly, name, braces, bad
  layer/handle/integer, locked) are the reference's. Tests: 10 in `cc-cad` (the model) and 5 end to end in
  `cc-engine/tests/commands.rs`, one of them a DXF R12 save/open round trip of text, real and integer items.
  **Not done:** the drawing's registered names do not travel — `cc-io-cad` reads no APPID table into
  `doc.meta.regapps` and writes none, so after a save and open `XDLIST` still lists the data but `REGAPP`'s list is
  empty (the next `XDATA` edit registers the name again); the model's file-side helpers (`itemsIn` / `itemsOutDxf`, a
  point as its three groups) and LISP's `-3` group (`entget` / `entmod` / `entmake`, `regapp`, `xdroom`, `xdsize`,
  `mergeApps`, `appsFor`) are not ported, because saving and opening go through S5's `props_xdata` /
  `props_from_xdata` (`cc_io_cad::props`) instead; and `XDLIST` does not synthesise the CADCRAFT* records the object's
  fields will write (`ownOf`), only the own records the object already carries. **Kept from the reference:** 0.12.1 has
  no `-XDATA` and no Properties-panel xdata editor (its `toolbar.xdata` string has no module behind it); `XDATA`
  registers the application *before* validating the items (a failed braces edit still adds it); remove-item past the
  end reports the removal and changes nothing. One engine difference: the port folds the registration and the edit of
  one command into its single undo step, where 0.12.1's two `doc.change` calls are two steps.
- **S4b dimension edits: done; the file side and the settings switch are next.** `cc_cad_geom::{dimspace, dimjog,
  dimbreak, decimalcomma}` are `dims-ors.js`'s operations. `dimspace::plan_dim_space` is `planDimSpace`: a linear or
  aligned base spaces the parallel rows on each side at 1, 2 … × the spacing (0 lines them up; Auto is twice the base's
  text height, `2 × txt × scale`), an angular or arc-length base spaces by radius about the same vertex, and a base of
  another kind or a spacing that is not a finite distance gives the reference's refusal. `dimjog::curve_under` /
  `jogged_dim_of` make DIMJOGGED's `{ kind: 'jogged', c, p1, p2, loc }` (the true centre, the point on the curve, the
  shown centre, the jog), measured and written like a radius (`R…`); the drawing (arrow, two runs, the jog at
  `JOG_ANGLE` of 45°, the text at the end of the first run) is in `dims::dim_geometry`. `dimbreak` is DIMBREAK and
  dimkinds.js `applyExtras`' break half: the `brk` record (`{ auto?, gap?, au: [[part, f0, f1], …], man: … }`, the
  part index counting the lines/arcs `dims::dim_raw_parts` builds in the reference's order), `break_gap` (the record's
  own positive gap, else 1.5 × the text height), `break_cuts` (where the cuttable lines cross the other visible
  objects), `manual_cut` (the nearest line to the first point), `with_breaks` (auto replaces `au` and keeps `man`; a
  hand cut is added and an auto dimension stays automatic) and `without_breaks`; the gaps are taken out of the raw
  parts before the style, as the reference does. **The automatic gaps stay true:** `cc_cad::dimassoc`'s change hook
  takes an `AutoBreakHook` (`install_auto_breaks`), and `cc_cad_geom::dimbreak::refresh_auto_breaks` — installed by
  `Engine::new` beside `dimassoc::install` — works every `brk.auto` dimension's gaps out again on each change (bounds
  culling, the reference's 4 000 000 dimension × object cap, the record's `gap` and `man` kept, an update only when the
  gaps changed), in the same undo step as the move. **Angular text placement** is the style's `atxt`: 0 (the default)
  centres the text on the arc and breaks the arc round it, 1 puts it outside, 2 inside; the extension-line rule is now
  0.12.1's (only where the dimension arc passes the end of a leg, not back along it). **The decimal comma** (ORS2.7) is
  `decimalcomma::{number_text, point_text, typed_text}`: a number/distance/angle prompt reads `2,5` as 2.5, a point
  prompt reads `x;y` with a decimal comma in each part (`2,5;3,5`), polar stays `2,5<90`, with the cursor boxes off a
  lone `a,b` is still x,y, and a text prompt keeps its text as typed. The engine owns the switch (`State.decimal_comma`,
  `Engine::set_decimal_comma`) and applies the rule in `Shared::text_act`; the Settings-dialog radio is not wired (the
  window is outside this slice). **The commands** are `DIMSPACE`, `DIMJOGGED` (DJO/JOG) and `DIMBREAK` (DBREAK) with
  0.12.1's prompts, defaults and lines ("Select base dimension", "Enter spacing value or Auto", "That is not a spacing.
  Type a distance (0 lines them up) or Auto.", "None of those dimensions is parallel to the base dimension.", "Select
  arc or circle", "Specify center location override", "Specify jog location", "Dimension text = {v}", "Break where other
  objects cross [Auto/Manual/Remove]", "Added {n} breaks to {d} dimensions.", "Removed the breaks from {n} dimensions.",
  "Manual breaks work on one dimension at a time. Select one dimension.", "The two points are at the same place on the
  dimension."). Tests: 17 unit in `cc-cad-geom` (spacing 4, jog 3, break 7, comma 3) and 7 end to end in
  `apps/cadcraft/engine/tests/commands.rs` (spacing, its refusals, the jogged radius, auto break/remove, manual break, the
  automatic gaps following a MOVE, the comma rule). **Not done:** `brk` (and `jogf`/`insp`) do not travel through
  `io-cad` yet — 0.12.1 keeps them in `CCDIMX:` xdata (`dims-file.js`), which is S5b — so they live in the drawing for
  the session; the reference's break refresh runs on `Doc::change` only once the engine (or a caller) installs the
  hook, where `dims-ors-cmd.js` installs it when the commands load; and the break/jog/inspection Properties and
  settings controls are window work.

- **S1 layer states: done.** `LAYERSTATE` (LAS) and `-LAYERSTATE` with the reference's prompts (`?` list, Save,
  Restore, REname, Delete, DEscribe; the property words incl. `off`/`freeze`/`lw`/`plotstyle`, prefix matching and
  `all`), over `cc_cad::layerstates` — the record in `doc.meta.layerStates` in 0.12.1's shape, a restore as one undo
  step, the current layer kept on and thawed, a lost layer listed not made again, `offOthers`. `LAYERSTATE` hands over to
  the window's dialog when the host has one (`Host::layer_states`). The states travel in the file: block
  `CADCRAFT_LAYERSTATES` (chunked `CCLAYERSTATES:<n>:` xdata), round-tripped by DXF R12, DXF 2000 and every DWG version
  (0.12.1 uses its classes block; ours is an unreferenced block, as `CADCRAFT_PARAMETRIC` and `CADCRAFT_3D` already are).
  The window has the Layers-panel drop-down and the dialog (`studio/ui-egui/src/layerstates_ui.rs`, built from the
  engine's own prompts so each action is one undo step), and 0.12.1's words come from
  `assets/lang/cadcraft/0.12.1/en.json` laid over the frozen 0.5 catalog (the Serenity app embeds the same pair).
  Tests: 8 in `cc-cad`, 3 end to end in `cc-engine` (prompts, dialog hand-off, list/delete/missing name), 1 file
  round-trip in `cc-io-cad`, 4 in `cc-ui-egui` (the lines each dialog action types), and `cc-ui-egui --lib` 282 green.


Last updated 2026-12-05 · Change: S8c the "I'm new…" guided tour (SER229–SER231: the five-step model and shared memory, the overlay and ring, the Help / start-screen / first-run openings; 14 new tests, 379 passed / 1 ignored, `lang_keys` 3/3); S5 DXF versions 2004–2018 (text and binary, unknown objects kept, 28 new tests); the last 0.5 exceptions closed (closeb: M4.63 several drawings open with tabs and Tile; M6.39 ModelCraft pictures beyond 34 a scene; M6.40 the film's VP8 inter frames; M14.9 DetailCraft's clipboard between windows; M16.18 local-time dates in the sheet-set archive, LISP CDATE, the sun menu, APPLOAD's history; M3.11 0.5's words for saves, imports and the sheet view's status; M17.20 panel fields fill their column, dialog feet at the right from the first frame); S.16–S.17 (DetailCraft's state held as compact records: open + build 1.1–1.4× V8 fully warm at 100 runs, 1.6–5× at 5–20; ModelCraft's numpad with Num Lock on on the desktop and the loupe's marks cut at its edge (M6.38); PartCraft's move / turn gizmo (M13.14), ModelCraft's numpad views from the keyboard and the touch loupe (M6.37), the point cloud's overscan, provably the redraw (M4.62); M6.36 (a terrain grid's Fix out of memory: fixed) and S.15 (DetailCraft's model read typed: open + build 1.2–3.6× the JS at 5–20 runs, 0.73–0.93× against V8 fully warm at 100); speed S.9–S.14 (CadCraft's full display build, the DWG view's Properties, ModelCraft small files, the 3D tab's PRESSPULL, point cloud colours and slices, BimCraft's residential tools timed: all at or above the 0.5 JS); Studio Live's last 0.5 pieces (M16.17: host handoff, one-time codes, CadCraft's cursors / selections / holds / padlocks, the same-file join; the browser edition's LAN joiner blocked by WebGPU's secure context); BimCraft finished (M7.20–M7.24: the Build menu's residential tools, terrain / pad / paving, Sheets, Takeoff, equipment schedule, credits; sign-in and Check for updates stay web-limited); ModelCraft finished on main (M6.27–M6.35: film, render lamps and glass, entourage, pictures as textures, terrain, starter library, modeler keys, view marks, Settings › ModelCraft, view cube, touch, m3d_tools fuzz finds); BimCraft Library panel, swap / update, copy / paste of placements and elements (M7.18–M7.19); BimCraft library item adapters (M7.17); residential sync (M7.16); owner decisions (add-ons out of scope; map servers and grid downloads web only); the 0.7 look (M17: theme, Archivo, app bar, CadCraft's window, the start screen; CadCraft's split panes, corner indicator, My tools with CUIx, SHEETSET on the web (M4.57–M4.60); BimCraft's DWG view extras in the viewer: equipment schedule, 3D with picking and section, dynamic blocks, similar-name pictures, the desktop project folder, help reader context (M3.9–M3.10); CadCraft drafting (M4.52–M4.56: dense linetypes on screen, view cube steps, Settings › CadCraft and the Properties head, input styles, LWDISPLAY); CivilCraft speed (M11.23–M11.25: point files, GeoJSON read / write, GIS import / export faster than 0.5); the viewer's details, Settings, help panel, es-MX in every app (M3.6–M3.8); CivilCraft's remaining 0.5 pieces (M11.18–M11.22: superelevation, drainage, legal descriptions, settings, import dialog, draft bar, drive / sun, GIS layers and export, coordinates, map layers); point clouds under the drawing (M4.50) and SWBOUT (M4.51): the command table is complete; CadCraft's 3D tab at parity under random 3D input, model read with the file, view cube compass, touch (M4.27–M4.29); web speed (M15.3: web allocator, V8 trig in the display list); recovery copies and Recover your work? (M4.46); CadCraft's ribbon, toolbar and menus (M4.45); CadCraft's LISP (M4.40); Plot Open to print, Properties sections, window settings, lasso, VIEWBASE, SHEETSET (M4.30–M4.34); CadCraft's 3D tab (M4.25–M4.26); GeoTIFF tiles under one pixel refused (civil_raster fuzz timeout, M11.17); 3D commands and the 3D model in files (M4.24); constraints and parameters (M4.23); LIBRARY, INSERT File / Library (M4.22); PUBLISH and pictures in plots (M4.21); ModelCraft scenes' Play (M6.26); ModelCraft Render a picture (M6.25); ModelCraft Lights panel (M6.24); ModelCraft material textures (M6.23); speed S.4–S.8 (XATTACH, whole-drawing edits and undo on Carey, TakeoffCraft copy + paste, ModelCraft undo); ModelCraft sun shadows (M6.22); ModelCraft components that stretch (M6.21); local-time dates in every ported writer (M16.8); GeoTIFF reads capped at 1 GB (civil_raster fuzz OOM, M11.16); speed S.1–S.3 (marked PDF, section sheets PDF, 3D GLB faster than 0.5); ModelCraft solids, storeys, drawing axes (M6.20); ModelCraft copy / paste, duplicate, flip, 3D text (M6.19); TakeoffCraft 3D view (M9.23); TakeoffCraft revisions (M9.22); TakeoffCraft typical groups and markups (M9.21); TakeoffCraft arcs / circles, corner drags, multi-select, clipboard (M9.20); MarkupCraft BCF, compare overlay / line-up / sets (M9.19); MarkupCraft cut-outs, spaces, legends, links, punch list (M9.18); MarkupCraft picture / signature stamps and tool chest (M9.17); MarkupCraft clipboard, Markups list, replies, sheet rename, Pages menu (M9.16); visibility states in BEDIT (M4.20); pictures (M4.19); linked drawings and XCLIP (M4.18); BimCraft library items placed from the plan (M7.15), plan grips (M7.14); UCS and view turns, POLARANG, COUNT (M4.17); sheets and viewports, named views (M4.16); clipboard, QSELECT / SELECTSIMILAR / FIND, UNITS (M4.15); CivilCraft sheets, mass haul, WL.20 / WL.23, Properties edits, lasso (M11.11–M11.14); drafting edits share each object's extra data (M4.14); drafting commands, Properties panel and plotting (M4.10–M4.12); ModelCraft panels (M6.17); per-app gaps below. Ranked; shrink as features land.

1. **Drafting vs 0.5** (after M4.10–M4.12). 0.5's command table (`commands.js`, `layertools.js`, `propcmds.js`,
   `pcommands.js`, `commands3d.js`, `pictures-cmd.js`, `xclip.js`, `cloud-cad.js`, `flatview.js`: 190 commands), ranked by
   everyday use. **In, at kdiff parity** (same prompts, printed lines, previews, drawing, undo labels): LINE … ZOOM (M4);
   HATCH (pick-inside boundaries with islands, Select objects, pattern / scale / angle), DIMLINEAR DIMALIGNED DIMANGULAR
   DIMRADIUS DIMDIAMETER DIMCONTINUE DIMBASELINE, DIMSCALE DIMTXT DIMASZ DIMDEC DIMGAP DIMEXE DIMEXO DIMLUNIT, FILLET
   CHAMFER (polyline, trim, multiple, Shift), EXPLODE, STRETCH, ARRAY ARRAYRECT ARRAYPOLAR, BREAK BREAKATPOINT, LENGTHEN,
   JOIN, MATCHPROP, XLINE RAY, MTEXT, REVCLOUD, MLEADER, TEXTEDIT, BLOCK ATTDEF INSERT BEDIT BCLOSE PURGE, DUPLICATE
   SELECTALL DESELECT SELECT, DIST AREA MEASUREGEOM ID LIST, LAYISO LAYUNISO LAYOFF LAYFRZ LAYMCUR LAYON LAYTHW LAYMRG
   LAYDEL RENAME LINETYPE LTSCALE LWEIGHT, PROPERTIES PROPERTIESCLOSE QPMODE, PLOT (M4.10–M4.12); COPYCLIP CUTCLIP
   COPYBASE PASTECLIP PASTEORIG (one clipboard for every drawing the window opens; Ctrl+C / X / V, Ctrl+Shift+V), QSELECT
   SELECTSIMILAR FIND (with the window's Quick select and Find and replace dialogs), UNITS (M4.15); LAYOUT MVIEW VPORTS
   MSPACE PSPACE VPLAYER VIEWLABEL NAMEDVIEW, the sheets they make saving byte-identically in DWG 2000–2018, DXF 2000 and
   DXF R12 (M4.16; in the window MSPACE shows the model through the viewport's window, and VPORTS in the model says split
   panes are the browser's). UCS PLAN TURNLEFT TURNRIGHT TURNWORLD, LWDISPLAY POLARANG, COUNT (M4.17; the window turns
   its view to the UCS and has polar tracking on F10; LWDISPLAY says lineweights on screen are the browser's: the window
   draws one width). XATTACH XREF XCLIP (M4.18; clipped references clip on screen, in plots and in extents; a linked
   drawing comes through the window's file picker). IMAGEATTACH IMAGE IMAGECLIP (M4.19; pictures draw in the window and
   the viewer, PNG and JPEG). BVSTATE BVHIDE BVSHOW (M4.20; BEDIT opens a dynamic block on one of its visibility states,
   BCLOSE keeps it dynamic and its references follow renamed and deleted states). PUBLISH (M4.21; pictures plot,
   with the Plot dialog's dpi cap). LIBRARY, INSERT File and Library (M4.22; the Library panel has Files… and the
   credits; LibraryCraft, other feeds and the Standard parts are getcadcraft.com's). The parametric set: GEOMCONSTRAINT
   DIMCONSTRAINT and their GC* / DC* commands, DELCONSTRAINT AUTOCONSTRAIN PARAMETERS -PARAMETERS CONSTRAINTBAR
   DCDISPLAY, constraints through MIRROR / TRIM / the clipboard and in DWG / DXF files, the Parameters panel (M4.23).
   The 3D commands EXTRUDE (Taper, Path, Delete originals) SWEEP REVOLVE BOX WEDGE CYLINDER EXPORT3D STLOUT OBJOUT
   GLBOUT, the 3D model read from and saved to DWG / DXF (block CADCRAFT_3D, 3DFACEs on CC-3D) (M4.24). The 3D tab
   with PRESSPULL 3DORBIT VIEW VSCURRENT UNION INTERSECT SUBTRACT and MOVE COPY ROTATE ERASE ZOOM on solids, clicks in
   3D for the 2D commands, the drawing-units choice in Properties that scales the solids, the view cube's compass and
   touch (M4.25–M4.29; the tab's point cloud: M4.50). The Plot dialog's Open to print (M4.30); the
   Properties panel's Custom (dynamic blocks), Attributes, Library, attribute definitions, viewport scale, sheet,
   current settings, View, Misc, point picks and Quick Properties (M4.31; P.12's choice of fields, PICKADD and
   Auto-hide: M4.54); SPLIT LINKVIEWS OPENIN3D LASSOMODE SHORTCUTS COMPARESETTINGS and lasso selection (M4.32;
   the split panes themselves: M4.57; OPENIN3D opens the window's 3D tab); VIEWBASE (M4.33); SHEETSET with its panel,
   publish, Update drawings, sheet list and archive (M4.34; on the web through the browser's folder picker or its
   read-only fallback: M4.60; drag-and-drop of rows is Alt+↑ / ↓). LISP: APPLOAD, (command …), DCL dialogs, ALIASEDIT REINIT DELBLOCKS
   (M4.40); the ribbon, toolbar and menus (M4.45); recovery copies and Recover your work? (M4.46); POINTCLOUDATTACH
   POINTCLOUD with the cloud in the 2D view, its snap and the 3D tab (M4.50; the picture is made again on every pan /
   zoom), SWBOUT (M4.51) — the whole command table is in. LAYER NEW OPEN SAVE SAVEAS DXFOUT HELP are the window's own
   buttons. Linetypes dash on screen as on 0.5's canvas (20,000 pieces per run, M4.52); the 3D tab's view cube
   steps (M4.53); Settings › CadCraft, the Properties head's PICKADD / Auto-hide / field choice (M4.54); input styles
   with Customize, Export / Import, keys and mouse (M4.55); LWDISPLAY on screen (M4.56); split panes with VPORTS in
   the model, SPLIT, LINKVIEWS, saved in the VPORT table (M4.57); Settings › CadCraft's corner indicator (M4.58); My
   tools with CUIx import (M4.59). A DWG's linked drawings are
   not looked for next to it when it opens for editing — 0.5 does not either (XREF Reload takes the file there too).
   Several drawings open at once (M4.63, doctabs.js): tabs over the drawing (● unsaved, × closes, unsaved asks), New and
   Open in a tab of their own unless the open drawing is untouched, Tile side by side / stacked with each pane showing
   its own drawing, a press into another drawing's pane opening it, recovery copies per tab (doctabsdiff 2913/2913 en
   and es-MX). Also missing: My tools' SVG icons
   drawn (kept, shown as the star), "Use this style in every app" (the point cloud's overscan is in, M4.62: a pan
   shows the picture moved only when that is provably the full redraw, else draws it again); the
   ribbon's Add-ons tab shows My tools only: 0.5's JavaScript add-ons (Electrical, HVAC, Piping, Apparel) and their
   buttons are **out of scope** for the fork's 0.5 (owner, 2026-11-03); the
   full display build of a big drawing now runs 1.2–1.75× the 0.5 view's walk (S.9, threaded; each edit 2.9–4.9×);
   the 3D tab's PRESSPULL / MOVE / COPY 2.0–3.2× (S.11); DXF 2000 save runs
   1.0–1.1× the JS on Carey (the 0.7× was before M5.1; S.5: what is left is spread over the save model's dynamic
   values — building them 48 %, writing 37 %, freeing 11 % — next: write DXF 2000 straight from the typed objects).
   Whole-drawing edits on Carey (S.4, S.8: block objects shared copy-on-write, undo / redo move objects instead of
   copying them, the MOVE family reads objects by id) run 1.5–2.6× the JS: SELECT ALL + MOVE 1.6×, EXPLODE ALL 1.5×,
   ERASE ALL + UNDO 1.7×, XATTACH 1.8×, MATCHPROP 2.1×, ARRAY 2.6×; on ar1all MOVE is 1.3× and XATTACH 1.1× (the cost
   left is one copy of each moved object's geometry and its layer name).
2. **Web speed**: after M15.3 (wasmalloc in place of dlmalloc, whose memory growth cost Chromium a GC per step) the
   browser reads Carey 2.3× faster than 0.5's JS on a first read and opens it to the first frame 2.4× faster; warm reads
   run at about native single-thread speed. Left: the desktop's threads (wasm threads need a per-thread allocator,
   roadmap § Wasm threads); small drawings are dominated by first-call code compile (+9 % code with wasmalloc).
3. **Viewer details** vs CadCraft 0.5 (M3.7: print view, layers frozen per viewport, the Drawing panel, Find, recent
   files, Settings, the help panel, pinch / pan; M3.9–M3.10: BimCraft's DWG view extras — the equipment schedule tab
   with its CSV, the 3D view of model space with picking for Properties and the section plane, the dynamic-blocks list,
   "Shown, similar name" pictures, the desktop's project folder (the drawing's folder and its subfolders, or one opened),
   the help's reader context — all at dwgviewdiff parity). Left: text in the 3D view is drawn over the view, not hidden
   behind faces (0.5 draws texture quads with depth), and in the app's UI font rather than Helvetica; the 3D view has
   the standard-view bar but not 0.5's corner view cube; the web build cannot walk folders (0.5's folder picker /
   drop of a folder: pictures and links are added by hand there); translated help (0.5 ships none yet). Touch is
   checked through egui's multi-touch events only, not on a tablet.
4. **CivilCraft app view** (M11): drawing tools, typed traverse / deed calls, grips, point moves and Delete (M11.7),
   the profile panel with PVI add / drag / delete and the PI / PVI tables (M11.8), the section panel and sample lines
   (M11.9), point selection with copy / cut / paste / duplicate (M11.10), cross-section sheets (PDF) and mass haul
   (M11.11), feature lines in the profile and the curve "why" fixes (M11.12), the Properties edits (M11.13), the lasso
   with window / crossing / fence and the renumber settings (M11.14) are in at byte parity (cvtooldiff 76/76).
   Then (M11.18–M11.22, cvtooldiff-civil2 / cvuidiff-civil2, 0 differences in UTC and America/Denver): superelevation's
   per-curve table and diagram, storm drainage (the Drainage block, structure / pipe rows, the Catchment tool, Size
   pipes), a parcel's legal description Copy / Download, Settings › CivilCraft's other fields kept between runs with the
   mass haul factor (desktop: civilcraft.json), the Import points dialog (latitude / longitude through the project's
   system), touch's draft bar, the 3D view's Drive panel and Sun menu, GIS layers (import dialog, the left panel,
   picked features, GIS › Export with zoned dates), the Coordinates window (search, the systems the site fits) and
   lat/lon in the status bar, map layers (pictures with world files, tiles, WMS, WMTS, ArcGIS) carried by the PDF and DWG.
   Then (M11.26–M11.31, cvtooldiff-civil3, 0 differences in UTC, America/Denver and es-MX): the Coordinates window in
   full (Ground / Local, .prj files, grid shift files, converting the project's coordinates), askCrs (the system picker
   for GIS files, latitude / longitude point files and pictures without a .prj), GIS layers moved with the system and
   Use for the surface, terrain (elevation grids, LiDAR; the surface out as a GeoTIFF), DWG / DXF linework with block
   points, RGB GeoTIFF pictures, map layers draped in 3D, the assistant tools in the control channel, touch's long press.
   Map tiles, WMS / WMTS / ArcGIS map servers and cdn.proj.org grid-shift downloads are **web only (owner,
   2026-11-03)**: the desktop app has no HTTP client by decision. Missing: a single picked point is the selected point, so
   finishing a line drops it (0.5 keeps it picked); GeoTIFF pictures are kept as the app's own PNG / JPEG (0.5: the
   browser canvas's). Speed: reading 500,000 point rows 2.0× the JS, the 33 MB GeoJSON read 1.3×, its import 1.8×, GIS
   export 1.4–2.4×; a 4000² DEM import 1.0×; section sheets PDF runs 1.4× the JS (S.2).
5. **ModelCraft** (M6.17–M6.35): every 0.5 feature in, at mcuidiff parity in en and es-MX (panels, components,
   3D-print check, inference keys M6.17; copy / paste, flip, 3D text M6.19; solids, storeys, axes M6.20; components
   that stretch M6.21; sun shadows M6.22; material textures M6.23; Lights M6.24; Render a picture M6.25 with lamp
   shadows, glowing bulbs and bending glass M6.28; Play M6.26; the WebM film M6.27 / M6.32; the entourage M6.29;
   imported pictures as textures M6.30; terrain, the starter library, modeler keys, the Views menu, Snap / Collide
   M6.31; view marks M6.33; Settings › ModelCraft kept between runs, the view cube / axis icon, trackpad scrolling and
   touch, axes and guide lines in the 3D scene M6.35; pictures as textures in an array of their own, up to 256 a scene
   (WebGPU's default layer limit), 1024 / 512 / 256 texels a picture by how many (64 MB at most bar the 256 floor), small
   ones magnified smoothly as 0.5's LinearFilter M6.39; the film's VP8 inter frames, a key frame every 2 s, 5 s of the
   sample 2.90 → 0.65 MB M6.40). Left, by decision or limit: beyond 256 pictures a scene the rest show their average
   colour (0.5: each its own texture at its own size); the film's motion search is whole-pixel (0.5's MediaRecorder:
   VP9, 8 Mbit/s asked; libvpx realtime at that rate makes 0.88 MB VP8 / 1.4 MB VP9 of the same 5 s). The numpad's
   views work from the keyboard on the web and the desktop (M6.37, M6.38), the touch loupe cuts its marks at the disc
   (M6.38).
6. **BimCraft**: done for 0.5 apart from what needs the library service (M7.13–M7.24): IFC edit + save, the storey
   plan + PDF, Draw tools, schedules, plan grips, library items placed from the plan, residential sync, the Library
   panel (This file, Files… adapters; LibraryCraft and feeds on the web), swap / update, copy / paste of placements and
   elements; the Build menu's residential tools (roof plane, foundation, countertop, stair, railing, framing with show /
   see through, terrain from survey text / DXF / DWG contours / LAS / LAZ / GeoTIFF / spots, building pad, paving,
   section line, electrical with switch legs) with their plan symbols, previews, Properties, Delete and the Lumber /
   Devices / Circuits schedules; LandXML; Sheets (plans, elevations, sections, schedules, framing; set PDF); Takeoff
   (the takeoff inside the PDF for TakeoffCraft); the IFC equipment schedule and Library credits. Still web-limited:
   the library sign-in and Check for updates (the library service; no desktop HTTP client by decision). The Takeoff
   hand-off opens TakeoffCraft in a tab on the web in 0.5; the fork saves / downloads the PDF (TakeoffCraft opens it).
7. **PDF sheets: MarkupCraft and TakeoffCraft** (M8/M9): done for 0.5 (M9.13–M9.28): every MarkupCraft tool, panel,
   export, compare, BCF, Find text, sheet-callout links, bookmarks, custom columns, slip-sheet, flattened copy, print
   and Close the set; every TakeoffCraft panel, revisions, the 3D view (camera, standard views, the sheet on the ground,
   PNG, levels), snapping to the drawing's linework, typed lengths and 45°. What stays different, by the renderer: BCF
   snapshot pictures and Find changes' pixel counts are hayro's, not pdf.js's canvas (the BCF data and the marks flagged
   match; a pixel match would need pdf.js itself); the 3D PNG is the fork's own view. 0.5 has no "close one PDF of a
   set": its Close closes the set, as the fork's now does.
8. **PartCraft** (M13): part view on the mesh kernel — open part / script, sample, 3D with face picking, history,
   parameters, undo, rollback, suppress, Save, STL / 3MF / STEP / IFC at byte parity; the sketcher (every 0.5 sketch
   tool, relations, dimensions, live drag) and the feature tools (extrude … shell, edge / face picking, edit, delete, move,
   rename) at byte parity (M13.3); rebuilds over 60 ms run on a thread and a parameter edit follows `configs` (M13.4).
   Measure, Mass properties and the Section view (M13.5); the More menu, reference geometry, draft, thread and the
   design extras (M13.6); the Edit menu with copy / paste between parts and sketch Project (M13.7); DXF of a sketch or
   face, design-table CSV import (M13.8); drawings with GD&T, section, detail, hole table, title block, revisions and
   PDF (M13.9); draft / zebra / curvature analysis (M13.10); assemblies: copies, inserts, joints, limits, motion and
   interference checks, edit in place, Edit menu, save / open (M13.11); part properties, BOM, exploded views, typed
   moves and the assembly's exports (M13.12); es-MX at parity in every scenario. The drag gizmo is in (M13.14: Drag to move / Drag to
   turn, the explode step's Drag direction; three.js TransformControls' maths in gizmo3.rs, pcuidiff gizmo scenarios
   0 differences); base planes in the view are in (M13.13); the exact kernel's features (sweep, loft, surfaces, bodies, sheet metal, rib) say
   "not built", as 0.5's mesh build does.
   **Studio** (M16): the local control channel (M16.1) and the headless MCP server with 0.5's 22 tools (M16.2) are in; LISP scripts are in (M4.40; `drawing_plot` since M4.12, plot.js ported). The window's live tools are in (M16.3, drawing_plot M4.12) except view_screenshot and DetailCraft's (app_info only). Studio Live's protocol core passes the shared vectors (M16.4); its network side (WebSocket to a host or the relay, the PAKE handshake, sealed frames, snapshots, host handoff) and the app adapters are not built. The start screen is in (M16.5); Studio's suite parts (installs, updates, licence, assistants page, Live hosting UI) are not.
   **DetailCraft** (M14.1, M14.3): view, properties, reports, clash, every 0.5 export, and the modelling tools (placing on
   grid intersections with snapping and Add by grid, connections and their parameters with Apply to similar, copy / cut /
   paste / duplicate, move / rotate / mirror, Change on all of them, window / crossing / lasso selection, grids, levels,
   phases, holes, copes, custom profiles, Settings, plan and elevation views) at parity with the frozen JS doing the same.
   Missing: dragging selected parts to move them (D2), the view cube and axis icon, a plan / elevation that clips parts
   crossing its band exactly (one section plane; parts wholly outside are hidden), the drawings dialog's preview and issue
   log, settings kept between runs,
   touch long-press, es-MX labels; the bar's view buttons (Iso, Top, Front, Right) are plain English.
   Missing: sketch Project (needs exact edges), sketch copy / paste between parts, the reference-geometry / sweep / loft /
   surface / body / sheet-metal / rib / thread tools of the More menu, assemblies, drawings (PDF), DXF of a sketch or
   face, measure / mass / section, design-table CSV import, the exact kernel's features (they say "not built", as 0.5's
   mesh build does), Spanish words.
   **Studio** (M16): the local control channel (M16.1) and the headless MCP server with 0.5's 22 tools (M16.2) are in; LISP scripts are in (M4.40; `drawing_plot` since M4.12, plot.js ported). The window's live tools are all in (M16.3, M16.10). Studio Live (M16.4, M16.9, M16.11–M16.16): the protocol core, the session server, the SPAKE2 handshake and sealed frames byte for byte 0.5's, our own LAN WebSocket, `cadcraft-cli live-server`; all eight apps co-edit (0.5's live.js adapters) with the 0.5 page and between Rust windows, on the fork's server and on 0.5's; LAN discovery (mDNS `_ccstudio._tcp`, found by and finding 0.5 Studio's mdns-sd), the join QR, signed-in names checked offline against the pinned keys, the Live window in Studio's words. Host handoff (both ways with 0.5 and between Rust windows, a joiner that can't reach the new host told), one-time codes, rejoin after a drop, CadCraft's in-drawing extras (others' cursors and selections, LIVEHOLD layer / area, LIVELOCK / LIVEUNLOCK, selection holds) and the same-file join are in (M16.17). Not built: the relay (wss://, the internet path: web only, no desktop HTTP / TLS client by decision) and invite links; getting a signed-in name of one's own (needs the site's `POST /api/v1/live/assertion`: the desktop has no HTTP client, so joiners from the fork join unticked; hosts check the ticks others bring); the browser edition's joiner on the LAN (0.5 serves its canvas-2D page over plain http from the host; the fork's web build needs WebGPU, which browsers give only to secure contexts, and `http://<LAN address>` is not one: measured in Chromium, `navigator.gpu` absent there; needs an owner decision: https on the LAN, or the relay). The start screen is in (M16.5); Studio's suite parts (installs, updates, licence, assistants page) are not.
   **DetailCraft** (M14.1, M14.3–M14.7): view, properties, reports, clash, every 0.5 export, the modelling tools,
   dragging selected parts (D2), the view cube / axis icon, plan / elevation cut exactly, the Drawings dialog with its
   preview and issue log, the shop drawing dialog, bolts picked in 3D, settings kept between runs, the touch long press,
   edits on big models at 1.3–2× the JS, es-MX at parity with the frozen JS doing the same; open + build (S.16–S.17,
   the state held as records, warm, in one process) 1.6–5× the JS at its best of 5 or 20 and 1.1–1.4× at its best of
   100; with marks 1.8–4.5× at every count.
   The clipboard between windows as 0.5's localStorage (M14.9): the storage this user's windows share (a folder on the
   desktop, localStorage on the web; dcclipdiff 73/73 en and es-MX).
9. **Words** (M3.6–M3.7): every app speaks en or es-MX (0.5's catalogs unchanged; Settings or the start screen
   switches; the desktop keeps it, the web keeps it in the browser or follows `?lang=` / the browser's language). es-MX
   parity: kdiff 4426/4426, mkuidiff 17/17, cvuidiff all, cvtooldiff 76/76 + 2084/2084, dcuidiff 58/58, pcuidiff all,
   tkopsdiff 61/61 + 262/262, mcuidiff 1200/1200 + 1243/1243 (harness copies `*-viewer.mjs`). With 0.5's keys since
   M3.11: CadCraft's save (app.save.written with the format's label), COUNT / PUBLISH / credits downloads (count.saved),
   TakeoffCraft's exports (file.written), MarkupCraft's save (save.done), ModelCraft's imports (app.import.skp.done,
   app.import.dae, app.import.site … with what was converted or left out) and opens (app.open.done), the sheet view's
   status (nav.label.sheet, nav.zoom, hint.zoom). Still plain English, no 0.5 key: the
   UI_COMMANDS descriptions (agent docs, not on screen), the sheet view's page size in pt and render time, the timing
   lines (DetailCraft / BimCraft / PartCraft "Timings", `import … ms`), the 3D test scene's status line, bimedit's IFC
   attribute names (ObjectType, NominalValue: IFC's own), "There are no recovery copies to offer." and the damaged-copies
   count (0.5 says nothing there). A drawing already open keeps the command line's language
   until it is opened again (0.5 reloads the page to change language). Hub relative times follow es-MX
   (Intl.RelativeTimeFormat's words); MarkupCraft's stamp dates too.

10. Accessibility: full screen-reader support is a **known issue, skipped** (owner, 2026-10-15). Icon buttons get
   accesskit labels where it is free. The desktop build leaves out eframe's `accesskit` bridge (2026-10-17): on Linux it
   pulled zbus crates RustSec lists as unmaintained (RUSTSEC-2026-0370/0371/0372, no upgrade); it comes back with the
   screen-reader work.

11. **Local-time dates (M16.8):** every date 0.5 writes in the user's local time is now written in the local time in the
   ported apps too: zip dates (MarkupCraft XLSX / BCF, TakeoffCraft XLSX, DetailCraft NC / DWG zips), the KISS header,
   CivilCraft LandXML date / time, and MarkupCraft's list / Properties dates. All harnesses show 0 differences under UTC,
   America/Denver, Asia/Kolkata and Pacific/Auckland, and with the clock set at a DST change. M16.18: the sheet-set
   archive zip, LISP CDATE and CivilCraft's Sun menu follow `app.tz` (they read the machine's zone before); APPLOAD's
   history shows its dates (`toLocaleString`, en-US / es-MX forms); tests under the four zones against the frozen JS
   run by node under `TZ=`. The recovery dialog, the start screen's list, CivilCraft's sun offset, the .dbf / GIS zips
   already did. Not ported, so no date to take a zone yet: ModelCraft's paper print and its caption, PartCraft's
   CraftScript `clock()` (no CraftScript interpreter in the fork), BimCraft's project folder listing, Studio's MCP
   activity log. Spec gap: years
   before 1 print as plain numbers in the English date text; the hub's relative times are in English only.

Closed: DWG reading R13–R2018 at full-model parity with 0.5 (M2, 2026-10-16); DXF reading and the 2D viewer (M3);
the command line, LINE … TRIM, undo, selection, DWG writing, CadCraft's DWG import and DWG / DXF saving at byte parity (M4).

12. **The 0.7 look (M17)**: Tokens from 0.7's tokens.css (paper / model, plus medium light, medium dark and high
    contrast), Archivo, the app shell, every app's toolbar and docks, the panels' section heads (15 px bold at 112 %
    with the sections' rules, folds, sub-heads, 14 px notes, 1.5 px ink dock edges; M17.16), the dialogs (0.7's frame,
    head, foot with Cancel then the filled main action at the right, centred, 40 px buttons; the Plot dialog's column
    and preview; Settings as 0.7's sections dialog; M17.19), CadCraft's kept drafting toggles and snap kinds and its
    opening history line (M17.17), TakeoffCraft's kept Snap / Snap to 45° (M17.18) are in (docs/ui-notes.md). Still
    unlike 0.7, and why: the 0.7-only pieces (Find, Problems, Save for offline, Full screen in the app bar; 0.7's
    extra toolbar groups and dialogs such as CivilCraft's codes dialog, Settings' Version / Toolbar / Tour sections)
    are 0.7 features, not 0.5 looks; TakeoffCraft keeps 0.5's PDF-view layout (no Quantities dock at the bottom, Snap on
    a row under the toolbar rather than in the status bar); panel fields and selects fill their row or column as 0.7's
    `width: 100%` (M17.20; a long choice is cut with … where the browser's select clips it); egui's combo boxes, check boxes and radios keep their own drawing (no native `<select>` chevron); the
    inner layout of the less used dialogs (CRS, GIS import, linework, render) is 0.5's order in 0.7's frame, not
    re-measured one by one. A dialog foot's buttons are at the right edge from the first frame (M17.20: the pass is laid
    out again once their width is known).


## ModelCraft forward-port 0.14.0 — slices 60–112 (gap notes)
Entries for every ModelCraft slice from .60 to .112 (the earlier entries above stop at .59); each slice landed on `feat/fp-modelcraft-0.14` with its tests and its CHANGELOG/ROADMAP entry.
- 2026-12-14 FP14.modelcraft.60: ModelCraft grid bin One piece per plate (0.14 MW.474): per_plate checkbox under Split, baseplate pieces centred on bed-sized plates in a row, oversize beside; UI check.
- 2026-12-14 FP14.modelcraft.61: ModelCraft grid bin preview/plan reflect per-plate offsets (0.14 MW.474): layout applied to cloned built parts for preview and plan; UI check.
- 2026-12-14 FP14.modelcraft.62: ModelCraft grid bin used plates + placement units (0.14 MW.474): usedPlates count from placement boxes, per-plate layout starts after them; grid bin/frame/vase parts divided by 1000 when placed; UI check.
- 2026-12-14 FP14.modelcraft.63: ModelCraft swept solid straight slide (0.14 MW.122): io-m3d swept::slide_solid with manifold union/hulls, guards, ported JS slide assertions.
- 2026-12-14 FP14.modelcraft.64: ModelCraft swept solid turn (0.14 MW.122): turnSolid/turnSteps in io-m3d swept, forward parts, cutNarrow, hulls, binary union, apart nudging; ported JS turn assertions.
- 2026-12-14 FP14.modelcraft.65: ModelCraft swept shell tidy helpers (0.14 MW.122): solid_shells/widen/tidy in io-m3d swept with a helper test; not yet wired into results.
- 2026-12-14 FP14.modelcraft.66: ModelCraft sweep output shell tidy wiring (0.14 MW.122): clean_tris weld/tidy/solidShells/widen used by slide and turn; swept tests pass.
- 2026-12-14 FP14.modelcraft.67: ModelCraft swept solid keepSolid (0.14 MW.122): cc_m3d::wrap::keep_solid (solidFromTris first, mesh fallback, closed/volume check) with test.
- 2026-12-14 FP14.modelcraft.68: ModelCraft Swept solid dialog (0.14 MW.122): mcswept.rs with slide/turn fields, live volume/steps, preview, Make via keep_solid or mesh; UI check.
- 2026-12-14 FP14.modelcraft.69: ModelCraft swept solid two-point picks (0.14 MW.122): sweptpts tool, dialog From two points/Pick two points buttons, axis pts; tool test.
- 2026-12-14 FP14.modelcraft.70: ModelCraft swept multi-part group union (0.14 MW.122): wrap::placement_parts_tris, dialog unions parts via ManifoldBool::join; test.
- 2026-12-14 FP14.modelcraft.71: ModelCraft model add-ons data + grid bin plate count/bed (0.14 MW.474): Model::addons in file, gb_stage_bed/gb_keep_plates, preview/plan plated offsets; model_addons test and UI check.
- 2026-12-14 FP14.modelcraft.72: ModelCraft print-split bed grid (0.8 SU.929): print_split::grid_for_bed/grid_planes, JS grid assertions test.
- 2026-12-14 FP14.modelcraft.73: ModelCraft NURBS basis (0.8 SU.747b, Priority 2 start): m3d::nurbs_basis findSpan/basisFuns/dersBasisFuns/knots/greville/binomial with test.
- 2026-12-14 FP14.modelcraft.74: ModelCraft cc-nurbs vec + zebra/ranges (0.8 SU.747b): m3d::nurbs_vec, nurbs_analysis zebra_value/zebra/ranges with test.
- 2026-12-14 FP14.modelcraft.75: ModelCraft cc-nurbs curve evaluation (0.8 SU.747b): nurbs_curve data/cleanCurve/point/derivs/tangent/curvature/curvatureVector/torsion/fromH/line with test.
- 2026-12-14 FP14.modelcraft.76: ModelCraft cc-nurbs curve operations (0.8 SU.747b): insert/refine/split/segment/reverse/reparam/transform/bbox/arcLength/paramAtLength/tessellate with test.
- 2026-12-14 FP14.modelcraft.77: ModelCraft cc-nurbs closestParam/arc/circle/polyline/sameCurve (0.8 SU.747b) with test.
- 2026-12-14 FP14.modelcraft.78: ModelCraft cc-nurbs decompose/elevate/reduce (0.8 SU.747b) with degree test; knot removal after raise/lower open.
- 2026-12-14 FP14.modelcraft.79: ModelCraft cc-nurbs removeKnot A5.8 + knot removal pass after elevate/reduce (0.8 SU.747b) with test.
- 2026-12-14 FP14.modelcraft.80: ModelCraft cc-nurbs join (0.8 SU.747b): C0 chain with degree raise/reparam/weight matching, join test.
- 2026-12-14 FP14.modelcraft.81: ModelCraft cc-nurbs surface core (0.8 SU.747b): nurbs_surface clean/point/derivs/normal/forms/curvature/isoCurve with bilinear test.
- 2026-12-14 FP14.modelcraft.82: ModelCraft cc-nurbs surface operations and edges (0.8 SU.747b): insert/refine/elevate/reverse/swap/split/reparam/transform/area/edges with test.
- 2026-12-14 FP14.modelcraft.83: ModelCraft cc-nurbs surface closestPoint/tessellate (0.8 SU.747b): sampling+seam wrap+Newton, span-bound grid, analytic normals/KH with test.
- 2026-12-14 FP14.modelcraft.84: ModelCraft cc-nurbs analysis maps/comb/isoLines/deviation (0.8 SU.747b) with test.
- 2026-12-14 FP14.modelcraft.85: ModelCraft cc-nurbs fit core (0.8 SU.747b): params/averagedKnots/interpolate/fitFixedKnots/approximate/deviation/rebuild with test.
- 2026-12-14 FP14.modelcraft.86: ModelCraft cc-nurbs construct core (0.8 SU.747b): compatible/extrude/ruled/revolve/planarPatch with test.
- 2026-12-14 FP14.modelcraft.87: ModelCraft cc-nurbs fit many/surface fits/fitTo (0.8 SU.747b): interpolateMany/lsqMany/fitSurfaceGrid/fitSurfaceTo/fitTo with test.
- 2026-12-14 FP14.modelcraft.88: ModelCraft cc-nurbs construct loft (0.8 SU.747b): skinParams + column interpolation, sections order errors, test.
- 2026-12-14 FP14.modelcraft.89: ModelCraft cc-nurbs construct frames/sweep1/sweep2 (0.8 SU.747b): RMF/fixed frames, placeProfile, sweepBy adaptive loft, sweep test.
- 2026-12-14 FP14.modelcraft.90: ModelCraft cc-nurbs construct polynomial/coons (0.8 SU.747b): polynomial via fitTo, Coons blend of four boundary curves with corner checks; test.
- 2026-12-14 FP14.modelcraft.91: ModelCraft cc-nurbs construct offset/rebuild (0.8 SU.747b): offset along normals, rebuild resample+fit, test.
- 2026-12-14 FP14.modelcraft.92: ModelCraft cc-nurbs construct curveCurve (0.8 SU.747b): closest pair of parameters with test.
- 2026-12-14 FP14.modelcraft.93: ModelCraft cc-nurbs surface closestPoint pole handling (0.8 SU.747b) with cone test.
- 2026-12-14 FP14.modelcraft.94: ModelCraft cc-nurbs construct network (0.8 SU.747b): pchip family refit, ordered curves, Gordon blend, network test.
- 2026-12-14 FP14.modelcraft.95: ModelCraft cc-nurbs construct extend (0.8 SU.747b): de Casteljau extension, length search, edge flip/swap, test.
- 2026-12-14 FP14.modelcraft.96: ModelCraft cc-nurbs fit corners/straightness/curveFromPolyline (0.8 SU.747b) with L/square test; tolerance rebuild pass open.
- 2026-12-14 FP14.modelcraft.97: ModelCraft cc-nurbs fit tolerance pass (0.8 SU.747b): farBetween/rebuildSmooth/rebuildToTolerance and curveFromPolyline thinning, JS-oracle test.
- 2026-12-14 FP14.modelcraft.98: ModelCraft mesh-reduce (0.14 MW.149): m3d::mesh_reduce quadric edge-collapse reducer with JS-oracle cube test.
- 2026-12-14 FP14.modelcraft.99: ModelCraft loopcut (0.12 DC.118): ringOf/fractionsFor/loopPlan/loopCut/ratioAtRay with cube test.
- 2026-12-14 FP14.modelcraft.100: ModelCraft mesh lasso loop (0.14): thin/makeLoop/inLoop with JS-oracle test; lassoPick open.
- 2026-12-14 FP14.modelcraft.101: ModelCraft mesh modifier geometry helpers (0.7 MD.3): noise3/latticeDisplace/curveFrames with JS-oracle test.
- 2026-12-14 FP14.modelcraft.102: ModelCraft Mesh workspace core (0.7 MD.1): mesh_ws half-edge mesh, attributes/flags, add/remove/replace faces, normals/info, delta undo; JS-oracle cube test.
- 2026-12-14 FP14.modelcraft.103: ModelCraft Mesh files/append/clone/state + earcut (0.7 MD.1): JS-oracle tests.
- 2026-12-14 FP14.modelcraft.104: ModelCraft Mesh helpers (0.7 MD.1): pathSteps/applySteps/slotCopy/slotHash with JS-oracle test.
- 2026-12-14 FP14.modelcraft.105: ModelCraft mesh sets (0.14): named selection sets with JS-oracle test.
- 2026-12-14 FP14.modelcraft.106: ModelCraft mesh primitives (0.7 MD.2): nine primitives with uv/sharp edges, JS-oracle test.
- 2026-12-14 FP14.modelcraft.107: ModelCraft bvh (0.11 PERF): BoxTree/boxesOf with JS-oracle test.
- 2026-12-14 FP14.modelcraft.108: ModelCraft modifiers nearestOnTris (0.7 MD.3) with JS-oracle test.
- 2026-12-14 FP14.modelcraft.109: ModelCraft modifiers decimateTris (0.7 MD.3) with JS-oracle test.
- 2026-12-14 FP14.modelcraft.110: ModelCraft modifiers stack config + combine (0.7 MD.3) with JS-oracle test; applyMod/evaluate open on ops/subdiv/relief/pattern-skin.
- 2026-12-14 FP14.modelcraft.111: ModelCraft mesh ops start (0.7 MD.2): newVert/vertexNormals/deleteElems/mergeVerts/mergeByDistance/smoothVerts with JS-oracle test.
- 2026-12-15 FP14.modelcraft.112: ModelCraft mesh ops second group (0.7 MD.2): dissolveFaces/dissolveEdges/dissolveVerts, borderLoops, fill, flipFaces, slideRails/applySlide, shrinkFatten, setCrease/creaseOfEdges and falloffWeights with a JS-oracle test; bevel/extrude/inset/subdivide/loopCut/ringFrom/bridge/spin/bisect/knife/gridFill and the rest of ops.js still open.
- 2026-12-15 FP14.modelcraft.113: ModelCraft mesh ops bevel (0.7 MD.2): bevel/BevelOut with edge + interior-vertex bevels, slide points, meet points, profile points, strips and caps with a JS-oracle cube test; extrude/inset/subdivide/loopCut/ringFrom/bridge/spin/bisect/knife/gridFill still open.
- 2026-12-15 FP14.modelcraft.114: ModelCraft mesh ops extrude/inset (0.7 MD.2): extrudeRegion/extrudeIndividual/extrudeEdges, insetFaces (region and individual) with a JS-oracle cube/grid test; subdivide/loopCut/ringFrom/bridge/spin/bisect/knife/gridFill still open.
- 2026-12-15 FP14.modelcraft.115: ModelCraft mesh ops finish (0.7 MD.2): subdivide, loopCut/ringFrom, bridgeLoops, spin, bisect, knife, gridFill with JS-oracle tests (mesh_ops_subdiv); every ops.js export is now ported. Open: subdiv.js, relief.js, pattern-skin.js, applyMod/evaluate; sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh.
- 2026-12-15 FP14.modelcraft.116: ModelCraft Catmull-Clark subdivision (0.7 MD.4): cc_m3d::subdiv subdivide/flat/creaseOf/limitPositions with JS-oracle test subdiv; relief.js, pattern-skin.js, applyMod/evaluate, sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh still open.
- 2026-12-20 FP14.modelcraft.117: ModelCraft relief modifier maths (0.14 MW.130): cc_m3d::mesh_relief patterns, samplePicture, height, edgeLengths, coarseLimit, levelsFor, ballFace, ballPlan and relief (box/uv/ball lays) with JS-oracle test mesh_relief; pattern-skin.js, applyMod/evaluate, sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh still open.
- 2026-12-20 FP14.modelcraft.118: ModelCraft Pattern modifier (0.14 MW.300): cc_m3d::mesh_pattern PATTERN_KINDS/FACE_LIMIT/JOIN_LIMIT, faces_of, merge_flat, dual_of, estimate and pattern (wireframe round/square with joints and outline, perforated and honeycomb skins with inward thickness and dual, balls with optional struts, piece join via gridbin::BoolOps) with JS-oracle test mesh_pattern; cc_m3d::earcut hole queue starts at the hole's leftmost node as app/earcut.js does. applyMod/evaluate, sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh still open.
- 2026-12-20 FP14.modelcraft.119: ModelCraft modifier apply/evaluate (0.7 MD.3): cc_m3d::mesh_modifiers apply_mod for all 17 modifiers (scale, mirror, array linear/radial/curve, subsurf with adaptive budget/renderLevels/limit/flat, bevel, solidify with rim, boolean, displace, relief, pattern, weld, decimate, smooth, lattice, curve, deform twist/bend/taper/stretch, shrinkwrap), evaluate (on/view/render flags, upTo, budget, refs, notes, per-modifier info), RefData/ApplyOut/EvalOut, subdivided_faces, triangles_of, from_tris, and mod-eval.js helpers INLINE_FACES/VIEW_FACES/Cage/make_lattice/clean_lattice, with JS-oracle test mesh_modifiers_apply; gridbin::BoolOps gains default boolean() and io-m3d ManifoldBool implements exact union/intersection/difference. Open: ModEval page cache and resolveRef/worldOf/trisOf (need the mesh definition/placement model); sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh.
- 2026-12-20 FP14.modelcraft.120: ModelCraft mesh paint and sculpt (0.14 MW.140, 0.7 MD.7): cc_m3d::mesh_sculpt (BRUSHES, mirrorCenters, falloff, Target, Sculptor hit/near/grabStart/dab for all 15 brushes with X/Y/Z mirror, detail/splitEdge, reduce/collapsePlan, maskAll/maskInvert) and cc_m3d::mesh_paint (MODES/EDGES/WHITE, sRGB/linear/hex conversions, cornerColor, paintFromLinear, standIn, Painter hit/refresh/strokeStart/fill/dab paint/blend/erase/smooth over soft/even/hard edges with X mirror and per-stroke cover, pick, claim, colorView) with JS-oracle test mesh_sculpt_paint. Open: sculpt-tool.js/paint-tool.js/paint-select.js tools, picker/camera/lasso, UV, mesh curves, divide, shading, remesh, inflate, bake-maps.
- 2026-12-20 FP14.modelcraft.121: ModelCraft mesh selection (0.7 MD.2): cc_m3d::mesh_select (MODES, MeshSelection modes vert/edge/face with fit/all/invert/setMode/flush, pickVert/pickEdge/pickFace how, linked/linked_from with stop, grow/shrink, loops/rings/face loops and borders, byAngle, sharp) with JS-oracle test mesh_select; mesh_ws::vert_flag accessor added. Open: picker/camera/lasso, UV, mesh curves, divide, shading, remesh, inflate, bake-maps, mesh tools.
- 2026-12-20 FP14.modelcraft.122: ModelCraft mesh picker + paint select + lasso pick (0.7 MD.2, 0.14): cc_m3d::mesh_pick (ViewCamera trait, Ray, MeshPicker fresh/build/hit/world/at/nearestFaceCenter/seen/inRect), cc_m3d::mesh_paint_select (brushPick/strokePick/applyPick) and mesh_lasso::lasso_pick; cc_m3d_tools::camera::Camera implements ViewCamera; JS-oracle test mesh_pick in m3d-tools. Open: edit-tool/paint/sculpt tools, UV, mesh curves, divide, shading, remesh, inflate, bake-maps.
- 2026-12-20 FP14.modelcraft.123: ModelCraft remesh helpers (0.7 MD.8): cc_m3d::mesh_remesh sdf_grid (voxel/2 SDF grid, band, winding sign, 24M limit), surface_near, project_verts, LevelSet trait + voxel_remesh wrapper, with JS-oracle test mesh_remesh. Open: LevelSet implementer (cc-manifold has no level set, voxel_remesh untested end to end), curve/inflate, UV, shading, divide, bake-maps, tools.
- 2026-12-20 FP14.modelcraft.124: ModelCraft bake maps (0.14 MW.596 lane 2): cc_m3d::mesh_bake BAKE/bake_error/bake_maps (SDF-free ray bake: tangent-space normal, cosine-weighted AO, color interpolation, margin dilation, cancel/progress) with JS-oracle test mesh_bake. Open: curve/inflate, UV, shading, divide, edit/paint/sculpt tools, remesh LevelSet implementer.
- 2026-12-20 FP14.modelcraft.125: ModelCraft mesh curves and Inflate (0.7 MD.6, 0.13 MW.84): cc_m3d::mesh_curve (cleanCurve, newCurve, handles, sample poly/bezier/NURBS, curveMesh sweep+filled with holes, curveLines, insertAfter, addPoint, fromPoints, reverse, toType) and cc_m3d::mesh_inflate (cleanInflate, outlineProblem, inflateOutline Delaunay+marching grid heights, curveOutlines, effectiveCurve, inflateCurve), JS-oracle test mesh_curve. Open: uv.js, shading, divide, edit/paint/sculpt tools, mesh panels, mod-eval cache/resolveRef.
- 2026-12-20 FP14.modelcraft.126: ModelCraft UV tools (0.7 MD.5, 0.14 MW.141): cc_m3d::mesh_uv (seams, islands/wedges, LSCM CGLS, ABF angles, unwrap angle/conformal with packing, projections box/cylinder/sphere/view, uvIslands, bestAngle, pack shelves + exact gap, stretch, second set overlaps/checkSet/copy/remove/makeSecondSet). UV writes/reads rounded to f32 to match the JS Float32Array layer; JS-oracle test mesh_uv. Open: shading, divide, edit/paint/sculpt tools, mesh panels, mod-eval cache/resolveRef.
- 2026-12-20 FP14.modelcraft.127: ModelCraft shading maths and node tables (0.7 MT.1/MT.2): cc_m3d::shading_lib (pcg, hash01, vnoise, fbm, voronoi, waveProfile, sRGB/hex/luminance/HSV, WGSL_LIB verbatim) and cc_m3d::shading_nodes (KINDS/CATEGORIES/PBR_INPUTS/MIX_MODES/MATH_OPS/MATH_ARITY, 28 node types with sockets and settings, default_values/default_params, clean_stops, image_at); JS-oracle test shading_nodes. Open: shading graph.js, compile-js evaluators, compile-wgsl, bake.js.
- 2026-12-20 FP14.modelcraft.128: ModelCraft shading graph (0.7 MT.1): cc_m3d::shading_graph (new_graph, output_node, next_id, link_into, clean_node, would_cycle, clean_graph, order); JS-oracle test shading_graph. Open: compile-js node evaluators, compile-wgsl, bake.js.
- 2026-12-20 FP14.modelcraft.129: ModelCraft shading JS evaluator (0.7 MT.1): cc_m3d::shading_compile (const_value, convert_js, CompileCtx, compile_js with cycle check, Compiled::input/linked/output, per-node (u,v) cache and the JS evaluator of all 28 node types incl. image/library bilinear, brick/tiles grid, bump I.at); JS-oracle test shading_compile. Open: compile-wgsl.js, bake.js, images.js, doc/editor/library.
- 2026-12-20 FP14.modelcraft.130: ModelCraft shading images and bake (0.7 MT.1, RENDER-SPEC 6.6): cc_m3d::shading_images (IMG_SIZE, resample area/bilinear/flip, image_keys) and cc_m3d::shading_bake (LAYER_INPUTS, plan_bake, bake_material, finish_bake with averaged inputs and layer means, MAPPING + rgbToAp1 copied from render/pt-spec); JS-oracle test shading_bake. Open: libraryImage/decodeImage, compile-wgsl.js, doc/editor/library.
- 2026-12-20 FP14.modelcraft.131: ModelCraft texture sets to material graphs (0.7 MT.3): cc_m3d::shading_texset (ROLES, role_of, pick_maps, texture_set_graph); JS-oracle test shading_texset. Open: compile-wgsl.js, doc.js/editor/library, decal.js.
- 2026-12-20 FP14.modelcraft.132: ModelCraft shading WGSL codegen (0.7 MT.1, RENDER-SPEC 6.6): cc_m3d::shading_wgsl (graph_functions, compile_wgsl, node wgsl() of all 28 types, img lookup, 8x8 compute main); exact-string JS-oracle test shading_wgsl. Open: bake-gpu.js, doc.js/decal.js/editor.js/library.js, remaining shading UI.
- 2026-12-20 FP14.modelcraft.133: ModelCraft decals (0.7 MT.6): cc_m3d::shading_decal (new_decal_id, make_decal, clean_decal, decal_at, decal_geometry with box clipping, decal_graph); JS-oracle test shading_decal. Open: bake-gpu.js (page-only WebGPU), doc.js/editor.js/library.js (UI/storage), images.js libraryImage (render/textures.js makeTexture) and decodeImage (canvas).
- 2026-12-20 FP14.modelcraft.134: ModelCraft shared pure utilities (0.12.1/0.14): cc_m3d::undo_report (makeUndoReporter), cc_m3d::scale_factors (parse/shrink), cc_m3d::lumber_sizes (LUMBER/lumber_for), cc_m3d::pinned_sizes (pins/toggle/clean/pin_lines), cc_m3d::workspaces (registry: register/get/list/workspaceOfCmd); JS-oracle test shared134. Open: unit-table/unit-prefs, my-objects pure store, undo-hook, viewports/shell-mount/workspace markup (DOM).
- 2026-12-20 FP14.modelcraft.135: ModelCraft unit table and unit prefs (0.7 UNITS): unit-table.js and unit-prefs.js are byte-identical to BimCraft's, so cc_m3d::unit_table + unit_prefs were copied from the verified cc-bim port (+ unit_name, js::str_num, regex dep, Cargo.lock one line); JS-oracle test unity from ModelCraft's files and the module's own 8 unit tests pass. Open: my-objects pure store; DOM/GPU-only items deferred.
- 2026-12-20 FP14.modelcraft.136: ModelCraft my-objects folders (0.14 MW.503): cc_m3d::myobjects_folders (cleanPath/cleanName/baseName/parentOf/join/depthOf/within/folderPaths/buildTree/objectsIn/planMoveObject/planMoveFolder/planDropFolder/planRemoveFolder/search/stillEmpty); JS-oracle test myobjects_folders. Deferred (browser-only): myobjects/keep-store.js (IndexedDB KeepStore) and myobjects/my-objects.js (DOM panel, IndexedDB + fetch API client).
- 2026-12-20 FP14.modelcraft.137: ModelCraft path-tracing spec constants (0.7 RN.1 RENDER-SPEC): cc_m3d::pt_spec (SPEC_VERSION/MAGIC/word counts/LIGHT/HW/ELEMENTS/MAT_FLAG/MAPPING/HDR_FLAG/DIMS/LIGHT_SCALE, AP1/ACES matrices + mul3, sRGB, hex/rgb to AP1, aces_filmic, display_pixel, pcg/hash4, R2_A/GOLD_A/alpha_for/u32_to_unit); JS-oracle test pt_spec. Open: pt-wgsl.js/pt-ref.js/pt-pack.js and the rest of the path tracer.
- 2026-12-20 FP14.modelcraft.138: ModelCraft path-tracing scattering + blue noise + albedo tables (0.7 RN.2): cc_m3d::pt_ggx (dielectric/F82/thin-film/aniso GGX/VNDF/refract/Charlie/EON), cc_m3d::pt_sampler (void-and-cluster blue-noise mask + sample), cc_m3d::pt_tables (spec/cond/condAvg/fuzz tables + lookups); JS-oracle test pt_ggx_sampler_tables. Open: pt-volume, pt-caustic, pt-ies, pt-bsdf, pt-lights, pt-sky, pt-camera, pt-mix, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.139: ModelCraft IES photometric files (0.7 RN.3): cc_m3d::pt_ies (LM-63 reader, IesError codes, candela_at, profile_grid, grid_lookup); JS-oracle test pt_ies. Open: pt-bsdf, pt-lights, pt-sky, pt-camera, pt-mix, pt-volume, pt-caustic, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.140: ModelCraft physical sky and environment maps (0.7 RN.3): cc_m3d::pt_sky (optical_mass, sun_transmittance, preetham sky, env_dir/env_pixel frame, bake_env_map, env_from_image, env_tables, sample_env, env_pdf, lookup_env); JS-oracle test pt_sky. Note: an attempted pt-bsdf slice was lost to a hardware reset (recovery copy zero-filled) and must be redone; oracle for it survives as oracle140_bsdf.json. Open: pt-bsdf, pt-camera, pt-mix, pt-volume, pt-caustic, pt-lights, pt-lighttree, pt-adapt/pt-post/pt-denoise, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.141: ModelCraft OpenPBR BSDF (0.7 RN.2) redone: cc_m3d::pt_bsdf (params, eta_for, inside_of, weigh, eval_bsdf with CAT masks, sample_bsdf, emitted); JS-oracle test pt_bsdf from the surviving oracle. Open: pt-camera, pt-lighttree, pt-adapt, pt-post, pt-mix, pt-volume, pt-caustic, pt-lights, pt-denoise, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.142: ModelCraft physical camera (0.7 RN.4): cc_m3d::pt_camera (ev100/camera_stops, cct_to_xy, white_balance, level_camera, lens_point, camera_words, write_motion, camera_ray for pinhole/motion/thin-lens/equirect/stereo/cube); JS-oracle test pt_camera. Open: pt-lighttree, pt-adapt, pt-post, pt-mix, pt-volume, pt-caustic, pt-lights, pt-denoise, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.143: ModelCraft many-light sampling tree (0.7 RN.3): cc_m3d::pt_lighttree (build_light_tree, cone_union, importance, pick, pdf_of; out-of-range pdfOf mirrors JS returning 1); JS-oracle test pt_lighttree. Open: pt-adapt, pt-post, pt-mix, pt-volume, pt-caustic, pt-lights, pt-denoise, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.144: ModelCraft adaptive sampling + .cube LUTs: cc_m3d::pt_adapt (ADAPT, min_passes, Adaptive, run_adaptive) and cc_m3d::exr_cube (read_cube/write_cube/identity_cube/apply_cube/apply_cube_to_image with the English ccexr.cube.* messages); JS-oracle test pt_adapt_cube. exr_cube currently carries the cc-exr message table for the cube keys only (page i18n catalog not consulted; es-MX/es-ES fallback not relevant yet). Open: pt-post (now unblocked), pt-mix, pt-volume, pt-caustic, pt-lights, pt-denoise, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.145: ModelCraft post and colour (0.7 RN.8): cc_m3d::pt_post (clean_post, is_plain_post, view_transform aces/agx/filmic/standard, bloom_pass, glare_pass with typed-array bounds semantics, post bytes/float incl. LUT via exr_cube); JS-oracle test pt_post. Open: pt-mix, pt-volume, pt-caustic, pt-lights, pt-denoise, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.146: ModelCraft light mixing and render elements (0.7 RN.6): cc_m3d::pt_mix (SHOW, mix_key, clean_mix, is_plain_mix, mix_gains, hash_color, mixed_linear, compose with beauty/noisy/elements/guides, denoised and denoisedMix); JS-oracle test pt_mix. Open: pt-volume, pt-caustic, pt-lights, pt-denoise, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.147: ModelCraft participating media (0.7 RN.7): cc_m3d::pt_volume (VOL, fog_sigma/visibility_of, hg_phase/hg_sample_cos, place_box, pack_volumes, Media event/transmit/sigma_at, write_ccvol/read_ccvol, cloud_grid/plume_grid); JS-oracle test pt_volume. Open: pt-caustic, pt-lights, pt-denoise, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.148: ModelCraft caustics by light tracing (0.7 RN.7): cc_m3d::pt_caustic (CAUS, caustic_block, read_caustic with emitter/cdf/pick/connect for perspective and orthographic cameras); JS-oracle test pt_caustic. Open: pt-lights, pt-denoise, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.149: ModelCraft denoiser (0.7 RN.5): cc_m3d::pt_denoise (read_tza, pu_forward/pu_inverse, autoexposure, prepare/finish, conv/pool/up_concat/unet, tiles_for/tile_input/place_tile, denoise_cpu) and cc_m3d::exr_util (half_table, half_to_float, float_to_half); JS-oracle test pt_denoise. Deferred as page/worker-only (evidence: pt-denoise.js weightsUrl/loadWeights/loadNet use fetch/import.meta.resolve; denoisePool runs via the compute pool/pt-denoise-job.js; pt-denoise-gpu.js is WebGPU): weightsUrl, loadWeights, loadNet, denoisePool, pt-denoise-gpu.js, pt-denoise-job.js. Open: pt-lights, pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.150: ModelCraft lights (0.7 RN.3): cc_m3d::pt_lights (makeLights: header/ldat words, light-tree nodes, sky map/gradient/portals, envPixel/env/envGlobalPdf/envGlobalSample/portalPdf/envPdf/envSample, pick/pickProb, spotFall/iesMul/factor, sample/pdf for every light kind, lampHit BVH walk, emit RN.7, groupOf, rec); JS-oracle test pt_lights (two packed scenes from pt-pack.js buildLights incl. map sky + portals + IES + every kind, and a gradient sky with one point). Open: pt-pack, pt-output, pt-ref, pt-wgsl.
- 2026-12-20 FP14.modelcraft.151: ModelCraft render output (0.7 RN.9): cc_m3d::pt_output (RENDER_FORMAT/VERSION/MAX_RENDER_PIXELS, ACESCG, crc32, adler32, deflate_zlib fixed-Huffman LZ77 + stored blocks from exr/zlib.js, png_bytes 8/16-bit, png16, safe/group_channel, exr_channels for R/G/B(+samples)/albedo/normalDepth/ids/elements/groups raw and means, zip_stored/unzip_stored, read_render_file with an EXR reader callback and the not_render/damaged/too_new/too_big refusals); JS-oracle test pt_output (PNG bytes, deflate, channels, 28 render files incl. all refusal codes). Deferred (evidence: pt-output.js exrBytes imports writeExr from exr/exr.js, which is not ported yet; part of the EXR slice): exrBytes, writeRenderFile. Open: pt-pack, pt-ref, pt-wgsl; EXR writer/reader.
- 2026-12-20 FP14.modelcraft.152: ModelCraft compute BVH (0.7 CU.4): cc_m3d::bvh_core/bvh_wide/bvh_scene from compute/bvh-core.js, bvh-wide.js, bvh-scene.js (SAH binned binary BVH with canonical order/refit/packV1, Möller–Trumbore intersectTri/closestHit/anyHit, compressed 4-wide nodes toWide/childInfo/decodeChild/refitWide/traverseWide, two-level scene build/hit/occluded/moveInstances/refitMesh/packV2/sceneFromV2/sceneBuffers/sceneView); JS-oracle test bvh_compute (7 box sets × 8 opts, rays, one/two-level scenes, error messages, singular transform). intersect_tri guards out-of-range triangle index (JS undefined reads yield false) and refit_wide guards short primBoxes (JS undefined comparisons stay infinite/NaN). Open: pt-ref (next), pt-pack, pt-wgsl.
- 2026-12-20 FP14.modelcraft.153: ModelCraft reference path tracer (0.7 RN.1): cc_m3d::pt_ref (Tracer::new from packed buffers, trace/transmit, surface/tex_surface/tex_lookup/mat_at with BOX/TRIPLANAR mapping and normal map, radiance: camera, lampHit, env/sun, NEE with category splits for elements, BSDF sampling, thin sheets, opacity cut-outs, Beer-Lambert, dispersion, guides/elements/groups add, RR, media event/transmit/phase, lightPath/lightTrace caustic connection, render spp/x0..y1, toBytes); JS-oracle test pt_ref (4×3 picture, 2 spp; a cube of diffuse/metal/emissive/thin glass/dispersive glass/textured materials over a ground quad, gradient sky, sun, point/spot/area lamps and 2 emissive triangle lights; radiance 6 samples, accum, aux guides-only and all 10 elements + 3 groups, toBytes, 5 trace/transmit rays). Open: pt-pack, pt-wgsl. Note: media and caustic-light-trace code paths are ported but the oracle uses headers with no volume block (VOL_OFF 0); a packed volume/caustic integration test is still to add.
- 2026-12-20 FP14.modelcraft.154: ModelCraft render/pt-pack.js core (0.7 RN.1): cc_m3d::pt_pack (OPENPBR_DEFAULTS via Param/RecordTex, recordFrom, finishRecord, openpbrRecord with hex colours and thin_walled alias, emissionOf, basis, portalsFrom, buildLights with pick shares/tree/IES/map CDFs/portals/groups and the ldat layout, farPlane, invert4, setCamera); JS-oracle test pt_pack. Deferred (still need looks.js/materials.js/textures.js and three BufferGeometry accessors): bakeTriangles, meshRecords, appLightParts, materialRecord, libLayer, packScene, packBench, volumeParts, assemble (the latter only needs the baker types). Open: pt-wgsl, pt-pack scene front doors, then USD/ACIS/IFC/3DM/EXR/raster etc.
- 2026-12-20 FP14.modelcraft.155: ModelCraft render/pt-pack.js scene front doors: cc_m3d::pt_pack additions (GeometryData/BakeItem/Plane/Baked/bake_triangles, MeshOut/mesh_records, InstIn/LightParts/VolParts/PackedOut/AssembleIn/assemble with build_scene+packV2, emissive triangle lights, glass portals, caustics, volume block merge, elements/groups/motion/DOF, PackCounts, pack_bench/BenchScene/BenchEnv/BenchSun/BenchMaterial, volume_parts/VolumeData); JS-oracle test pt_pack_scene (bakeTriangles ×6, volumeParts ×8, assemble ×7, packBench ×3). Fixed empty light-tree size to count.max(1)*16 matching JS buildLightTree([]). Note: packScene, appLightParts, materialRecord/libLayer (needs looks.js/materials.js/textures.js and three geometry adapters) remain unported. Open: pt-wgsl, remaining pt-pack front doors, then USD/ACIS/IFC/3DM/EXR/raster etc.
- 2026-12-20 divide (modelcraft 0.14 list): NO DOM-free engine module found in modelcraft-v0.14.0 — no app/mesh/divide*.js, no divide*.js under app/, no export/command/feature named divide in app/*.js or lang (grep matches are only the Math 'divide' op and 'subdivide' wording); record as UI/deferred (not a kernel module) and move on.
- 2026-12-20 FP14.modelcraft.156: ModelCraft earcut circular-hole regression test (tests/earcut.rs): square with a 12-point circular hole (holeIndices [4]) against the JS earcut oracle — 48 indices (16 triangles), every triangle counter-clockwise, total area 0.97 = 1 - 0.5*12*0.1^2*sin(2*pi/12); guards the hole-leftmost queue fix landed with .118.
- 2026-12-21 FP14.modelcraft.157: ModelCraft render/materials.js library (0.5 RC.11/RC.7, 0.7 MT.1/MT.6, 0.14 MW.521): cc_m3d::materials (CATEGORIES, MATERIALS 35 entries incl. 30 TexSpec textures, gems with ior/disp, material/is_material_id, document materials with listeners + material_layers, document decals, planar_uv/planar_uvs); JS-oracle test materials. Open: textures.js, looks.js, materialRecord/libLayer/appLightParts/packScene.
- 2026-12-21 FP14.modelcraft.158: ModelCraft render/textures.js procedural textures (0.5 RC.11): cc_m3d::textures (rng/hash2/vnoise, fbm/fbm2/fbm_gain/fbm2_gain, GENERATORS brick/planks/siding/shingles/stone/tile/concrete/block/grass/stucco/seam/gravel, make_texture over TexInput with library TexSpec conversion, option overrides, aspect, 16..1024 clamp, ToUint8Clamp and f32 height/rough); JS-oracle test textures (30 library textures at 16 px exact hashes, 10 at 256 px, pixels, 12 synthetic specs). Open: looks.js, materialRecord/libLayer/appLightParts/packScene.
- 2026-12-21 FP14.modelcraft.159: ModelCraft render/looks.js part 1 (0.5 RC.11, 0.7 RN.3/RN.4, 0.14 MW.521): cc_m3d::looks (tables SKIES/NIGHT/LOOKS/DISPERSION + constants, colorKey, parseDispersion, lookFor, lampCandela/lampAt, halton/hemisphere/sunDisc, sizeFor, basis/farPlane); JS-oracle test looks. Open: cleanSettings + scene presets (need engines/keep-copy), materialRecord/libLayer/appLightParts/packScene.
- 2026-12-21 FP14.modelcraft.160: ModelCraft render/pt-pack.js material front doors: cc_m3d::pt_pack lib_layer (512x512 RGBA library texture resample, alpha round(rough*255)) and material_record (__ground, mat: library/gem/node pbr, img: trailing hex, looks with dispersion, thin-walled default); JS-oracle test pt_pack_material (16 records bit-exact + 7 libLayer hashes). Open: appLightParts, packScene.
- 2026-12-21 FP14.modelcraft.161: ModelCraft render/pt-pack.js appLightParts: cc_m3d::pt_pack AppLightParts/app_light_parts (sky pick/night fallback, env gradient + rotation/exposure, sunUp + tint sun, physical Preetham env map + transmittance sun, HDRI envFromImage/no_hdri, IES profiles by lamp name + notes); JS-oracle test pt_pack_lights (13 cases). Open: packScene.
- 2026-12-21 FP14.modelcraft.162: ModelCraft render/pt-pack.js packScene: cc_m3d::pt_pack SceneItem/SceneBounds/SceneIn/SceneOpts/PackSceneOut + pack_scene (material keys + node layers/lib/img layers, ground plane, shared-geometry two-level instancing with emissive glow mesh, one-level with merged ground, app_light_parts, two-point/camera1, volume_parts, assemble + notes); JS-oracle test pt_pack_packscene (8 cases). Open: pt-ref media/caustic integration test, pt_output EXR tail (exr writer), pt-wgsl, USD/ACIS/IFC/3DM/EXR/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation.
- 2026-12-21 FP14.modelcraft.163: ModelCraft pt-ref media + caustic integration: fixed cc_m3d::pt_pack assemble's two-level world-mesh choice to the JS useOf toggle (odd placements keep the last placement); new test pt_ref_integration builds a caustic scene (gem-diamond/diffuse/glass cubes sharing geometry, ground, sun, lamp) and a fog+cloud grid scene via pack_scene and compares packed hashes, caustic block, radiance, accum, lightTrace (direct) and toBytes with the JS oracle. Open: pt_output EXR tail (exr writer), pt-wgsl, USD/ACIS/IFC/3DM/EXR/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation.
- 2026-12-21 FP14.modelcraft.164: ModelCraft looks.js part 2 + engines helpers + keep-copy setting: cc_m3d::looks clean_settings (DEFAULTS, all clamps/nearest/string rules, engineOpts, mix, post, fog/volume/adaptive, keepCopy, mixPresets, ies, sun, looks, disp), SCENE_KEYS/night_sun/apply_scene/scene_of/view_hints/default_scene; cc_m3d::engines (BUILTIN, kinds, gpl, clean_engine_id/engine_for/mode_for); cc_m3d::keep_copy (clean_keep); JS-oracle test looks_scenes. Open: engines registry/validateEngine/cleanEngineOpts, keeper scheduler, EXR writer, pt-wgsl, USD/ACIS/IFC/3DM/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation.
- 2026-12-21 FP14.modelcraft.165: ModelCraft engines.js registry half: cc_m3d::engines clean_engine_opts, validate_engine, Availability/EngineEntry/RegisterOutcome/DescribeRow, Registry (register/unregister/get/ids/resolve/describe), create_registry (fast/pt built-ins), EngineStorage, default_engine/save_default_engine with JS-oracle test engines_registry; sharedRegistry, async available/render/send, engine-addon/engines-bridge, keep-copy createKeeper, EXR writer, pt-wgsl, USD/ACIS/IFC/3DM/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation still open.
- 2026-12-21 FP14.modelcraft.166: ModelCraft keep-copy.js createKeeper scheduler: cc_m3d::keep_copy Keeper (state/subscribe/unsubscribe/start/setWhen/noteSaved/noteChanged/writeNow/stop/forget/timer/fireTimer) with JS-oracle test keep_copy_keeper; page real-clock singleton and EXR writer, pt-wgsl, USD/ACIS/IFC/3DM/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation still open.
- 2026-12-21 FP14.modelcraft.167: ModelCraft EXR writer (exr/exr.js writeExr + exr/piz.js pizEncode): cc_m3d::exr_write write_exr/piz_encode (none/rle/zips/zip/piz, half/float/uint, scanline/tiled, all writeAttr types, JS bad_image messages) with 37-case byte-exact JS-oracle test exr_write; HDR writer, pt_output exrBytes/writeRenderFile, pt-wgsl, USD/ACIS/IFC/3DM/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation still open.
- 2026-12-21 FP14.modelcraft.168: ModelCraft HDR writer (exr/hdr.js isHdr + writeHdr): cc_m3d::exr_hdr is_hdr/write_hdr (RGBE conversion, flat and new-RLE rows, 3/4 channels, JS bad_image validation) with 16-case byte-exact JS-oracle test exr_hdr; readHdr, pt_output exrBytes/writeRenderFile, pt-wgsl, USD/ACIS/IFC/3DM/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation still open.

## CadCraft core against 0.16.0: the nine modules with no Rust function (FP17.101–123)

`classes.js`, `standards.js`, `hatch-gradient.js`, `diagram.js`, `pdf-vector.js`, `ole.js`, `metafile.js`, `hosted-client.js`
and the stand-alone part of `tables-cad.js` now have Rust functions of the same names, tested against the 0.16.0 modules
(`docs/port-worklist-0.16.md` has the list and how it was made). Still missing:
- **classes**: the class commands and the active class (needs `Doc.current.cls` and edit hooks).
- **standards**: the `audit` routine (`audit.js` is not in the tree), linetype-table edits as undo steps, the text and dimension style modify fixes, the review block of the record.
- **tables-cad**: everything that stands on the table engine `tables.js` (not in the tree): record read and write, redraw, geometry, cell picking, CSV, the hook, file adoption.
- **hatch-gradient**: `paintGradient` (canvas) and the GRADIENT command questions; the `Entity` has no extended-data field, so the functions work on the rows. The 41 `gradient.*` language keys are in no Rust catalog, so `gradient_line` prints the key text.
- **diagram**: `drawDiagramInto`/`drawDiagramFrom` (they write into a `Doc`), and the P&ID and Electrical symbol shapes (they need the add-on registry).
- **pdf-vector**: reading a PDF into the operators `extract_page` takes (content stream, fonts, image decoding).
- **ole**: `ole_parts`, `ole_for_dxf`, `ole_frame` (map an OLE frame to and from a block entity).
- **metafile**: `paint_metafile` (canvas).
- **hosted-client**: the network and WebSocket side: the caller supplies `HostedHost` and `HostedSocket`.
- Not touched in this pass: the partial modules `arrays.js` (editable arrays) and `dyn-eval.js` (dynamic block parameters and actions).

