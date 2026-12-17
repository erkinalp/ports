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

## 2026-12-14 — 0.14.0 forward-port: PartCraft

The plan and the measured gap are in `docs/forward-port-partcraft-0.14.md`; what each item leaves open is in
`docs/gaps.md` ("PartCraft against 0.14.0"). Task ids `FP14.partcraft.<n>`. The strings come from PartCraft 0.14.0's
catalog (`getcadcraft/partcraft`, tag `partcraft-v0.14.0`, Apache-2.0).

- **The voxel packing solver** (FP14.partcraft.64): `asm_pack` now carries the `Packer` of `asm-pack3d.js` — the 24
  rotations and up-turns, z-up meshes, oriented volumes and surface cells; placement by sorted corners with the lowest-top
  turning and the shaped-part cell slide; `packVolume` with its time / stop / progress hooks, `restorePacker`, `fillWith`,
  cell-aware `violations` and hand `movePlaced`; compared with the JS under Node in 16 hashed cases.
- **Pack summary, violations and hand moves** (FP14.partcraft.63): the post-processing of the packing solver.
- **Assembly pack settings reader** (FP14.partcraft.62): the arrangement in a box and its placed copies, read by the
  assembly reader.
- **Assembly print block read** (FP14.partcraft.61): the assembly reader validates `print` and its per-part settings.
- **Assembly print settings reader** (FP14.partcraft.60): the print block and the printer / material choices cleaned.
- **Assembly Measure units** (FP14.partcraft.59): the assembly reader validates `measureUnits`.
- **Assembly part numbering** (FP14.partcraft.58): the numbering scheme reader, formatting, used numbers and giving
  numbers to parts.
- **The bill of materials with sub-assemblies** (FP14.partcraft.57): `bomTree` (top / indented) and its CSV.
- **Groups and couplings read from assembly files** (FP14.partcraft.56): the reader validates both and writes the driven
  joint values.
- **Rigid groups and joint couplings** (FP14.partcraft.55): the groups and couplings models, with group carriage and the
  real lost-coupling count in the sub-assembly update.
- **Sub-assembly insert, extract, copy and update** (FP14.partcraft.54): the merge with part de-duplication, rigid
  ties, id maps, and an update that keeps the ids through the map and reports what changed.
- **Sub-assembly editing** (FP14.partcraft.53): rename / unlink / tree rows / remove / dissolve and the sub-assembly
  hashes.
- **Sub-assembly cleanup after instances leave** (FP14.partcraft.52): empty groups, stale ties and map entries, and a
  changed root with its ties measured from the new one.
- **Sub-assembly reader** (FP14.partcraft.51): the sub-assembly records, their tree / members / path / ties and the
  validated reader the assembly file uses.
- **Assembly state behaviours** (FP14.partcraft.50): capture, update, rename, delete, keep colours, apply, match and
  drop-instance for named assembly states.
- **Assembly unload model and state reader** (FP14.partcraft.49): unloading / loading copies and their boxes, the validated
  assembly states, and the assembly reader checking part boxes and states.
- **Contact sets** (FP14.partcraft.48): the assembly contact-set model and its validated reader.
- **The version 5–17 assembly reader** (FP14.partcraft.47): files to version 17 open, clearance pairs round-trip, the
  newer instance / joint / part fields are read and unported blocks are preserved.
- **Assembly data readers** (FP14.partcraft.46): Clearance settings, contact studies and part file links with their
  readers, and the assembly file reader keeps them.
- **The text layout checked against the JS** (FP14.partcraft.45): 7 layout cases hashed and compared byte for byte with
  `text-font.js` under Node, with the oracle script beside the crate.
- **Font layout and the sketch text editor** (FP14.partcraft.44): a TrueType reader with the vendored Liberation fonts,
  `layoutText` / `bake` / `addText` / `changeText`, the Text tool, all text panel rows and text deletion.
- **The sketch text editing UI pieces** (FP14.partcraft.43): texts drawn and picked on their letters, dragged, and an
  anchor / angle editor (words, font and size wait on `text-font.js`).
- **The rest of the parameter panel** (FP14.partcraft.42): parameter sources, sliders and Precise mode in
  `cc_part::params` (clean/read/write, nozzle stops, snapping), with source and slider rows in the parameter list.
- **Undo report and marking-menu UI pieces** (FP14.partcraft.41): `PartView` reports commit / undo / redo to the
  `UndoHook`, answers `undo.probe` / `undo.run` (`undo_message`, `part.undoprobe` / `part.undorun`), and `marking_menu`
  carries the `markmenu-pc.js` contexts, default rings, slots and ring cleaning.
- **Sketch dimension labels in the part's units** (FP14.partcraft.40): `dim_geometry_units` / `label_boxes_units`
  (`part_units::label`, driven dimensions bracketed) wired through the sketch editor, hit test, drag and edit box.
- **The Settings › Units dialog model** (FP14.partcraft.39): `cc_part::unit_settings` — every kind with its rows, switches,
  star, summary counts and `shell.units.*` keys.
- **My objects network client** (FP14.partcraft.38): `MyObjectsClient` over a host `MyObjectsFetch` trait — the JS URLs,
  headers, bodies and answer handling for list / listAll / file / keep / remove / itemJson / previewText.
- **The mesh import feature** (FP14.partcraft.37): `mesh_import::mesh_of`, the mesh kernel's `import` feature builder
  (units and axes, flat-face candidates, round surfaces, add / cut / intersect, reference bodies) and the part reader's
  mesh import branch; the `part.useobject` UI command adds a My objects item as a body in one undo step.
- **Use as a part preparation** (FP14.partcraft.36): `prepare_use_part` and `report_json` in `cc_part::my_objects` — the
  object's body is repaired into an import feature's props with its report, with the panel's refusals.
- **My objects panel helpers** (FP14.partcraft.35): `file_name`, `item_save_text` (item.json), `parse_list`, `api_result`,
  `preview_is_svg`, `item_ref_ok`, `app_slug_ok` in `cc_part::my_objects`.
- **My objects keep-store model** (FP14.partcraft.34): `cc_part::my_objects::KeepStore` (two stores, atomic
  `replace_all`, bytes fill, error codes) and `is_uuid` / `token_ok` / `item_from_text`.
- **Sketch texts in the file reader** (FP14.partcraft.33): `sketch_text::read_texts` in `sketch::read_sketch` — the
  untrusted text records of a sketch are checked and cleaned, their ids taken from the sketch's id space.
- **Sketch text loops and stencil bridges** (FP14.partcraft.32): `cc_part::sketch_text` (`textLoops`, `textBox`,
  `textHit`, `allTextLoops`, `stencilLoops` / `stencilOf`, …); text loops join the sketch profile, extents and chains,
  and stencil bars are cut in the mesh kernel.
- **Extrude to the next face** (FP14.partcraft.31): `feat_extrude` builds `end: "next"` — the probe prism intersected with
  the body, the nearest flat face inside it named through the body face table, and the taper / two-direction refusals.
- **Taper outlines and thin walls** (FP14.partcraft.30): `cc_part::taper_mesh` (`taperLoops`, `levelOf`, `taperPoints`,
  `taperSurfs`) and `feat_extrude` / `feat_revolve` building a Thin wall from the wall sketch; `taperSolid` stays
  open until `cc-manifold` has `Manifold.warp`.
- **Thin walls and sketch offsets** (FP14.partcraft.29): `cc_part::thin_region` is `thin-region.js` — chain walking,
  mitred offsets with refusals, point / touch checks, the Thin wall sketch (`thinSketch`) and `thinFeature`.
- **STEP styles and STEP mesh** (FP14.partcraft.28): `step_styles`, `step_colour_runs`, `read_import_styles` and
  `mesh_from_step` in `cc_part::mesh_import` — the names, colours and face-colour runs an import feature keeps, and
  the STEP reader's solids as one mesh in mm with their shared exact surfaces.
- **3MF import** (FP14.partcraft.27): `read_zip` and `read_3mf` in `cc_part::mesh_import` — the 3MF model's built meshes,
  components, transforms, units and support objects left out; `read_mesh_file` now reads 3MF instead of refusing it.
- **meshimport.js's repair and flat faces** (FP14.partcraft.26): `repair_mesh` (weld, degenerate / doubled triangles, small
  gap closing, small hole filling, shell orientation, the report, exact surfaces kept) and `planar_regions` (flat faces
  merged into planes a sketch can sit on) in `cc_part::mesh_import`.
- **keep-store's error codes** (FP14.partcraft.25): `keep_fail_code` in `cc_part::my_objects`.
- **meshimport.js's kept mesh** (FP14.partcraft.24): `encode_mesh` and `decode_mesh` (base64 float32/uint32, round surfaces, `mesh.err.kept_bad`).
- **meshimport.js's exact surfaces** (FP14.partcraft.23): `MAX_ROUND`, `read_surf`, `read_round` validation.
- **meshimport.js's file entry** (FP14.partcraft.22): `read_mesh_file` with the size cap and STL/OBJ dispatch (3MF refused until its reader is ported).
- **Small meshimport / keep-store helpers** (FP14.partcraft.21): `clean_solid_name` and `size_text`.
- **meshimport.js's sealed mesh check** (FP14.partcraft.20): `sealed_mesh` in `cc_part::mesh_import`.
- **meshimport.js's report helpers** (FP14.partcraft.19): `REPORT_KEYS`, `Report`, `read_report` and `report_lines` in
  `cc_part::mesh_import`.
- **meshimport.js's STL and OBJ readers** (FP14.partcraft.18): `cc_part::mesh_import` — `meshFormat`, `readStl` (binary /
  ASCII with the size and count checks), `readObj` (`v` / `f`, polygons fanned, negative indices), limits, errors and
  notes.
- **Extrude up to a face, an offset or a vertex** (FP14.partcraft.17): `upto` / `offset` / `vertex` on the mesh kernel
  — the parallel-plane height, the slanted-plane clip (`trim_by_plane`), the end candidate and end surface on the clip
  plane, the `model.brep_design.*` refusals. `next`, taper, thin wall and stencil bars remain open.
- **The parameter value box** (FP14.partcraft.16): the new `part.varvalue` command sets a parameter's value and solves
  its equations backward (`params::drive_var`); lengths read in the part's unit through `length_names`; the parameter
  list's value field is editable.
- **The parameter list's length names** (FP14.partcraft.15): `cc_part::params_part::length_names` (`lengthNames` of
  params-panel.js) and the parameter list's length values shown in the part's unit.
- **The twist in the kernel** (FP14.partcraft.14): `cc_part::twist_mesh::twist_solid` (the 2K-level twisted mesh with
  midpoint fans and triangulated caps) and the kernel's twist call — a twist now builds (only the two caps are
  candidate faces; its sides are `surf_other`). Shared change: `cc_manifold::triangulate_polys`, a plain-loop wrapper
  around the existing ear-clipper.
- **The twist mesher's pure part** (FP14.partcraft.13): `cc_part::twist_mesh` — `twistSteps`, `polyGroups`, `centroid`,
  `splits` of `twist-mesh.js`, 3 unit tests.
- **The size reader in PartCraft's boxes** (FP14.partcraft.12): feature numeric fields, the sketch dimension box and the
  generic feature rows show lengths in the part's unit and read typed sizes, sums and fractions through `typed_size` /
  `part_units` (`is_formula`, `read`, `show`) in `typed_number`, `set_param` and `dim_typed`.
- **The kernel side of the extrude extras** (FP14.partcraft.11): `feat_extrude` starts from the feature's start plane
  (`startFrame` with the run sign; offset or a parallel face) and builds a direction along a line (`leanOf`, the shear
  about the start plane, `depth * cos` unless Depth square to the sketch, leaned caps and no side candidates);
  `feat_revolve` starts from its start plane too (`model.start.axis_plane`). The JS twist refusals are in place and a
  twist is refused with `model.twist.oracle` until `twist-mesh.js` is ported. 3 kernel tests.
- **The extrude feature in the file reader** (FP14.partcraft.10): `start` / `startOffset` / `startFace` (`readStart`),
  `dir` / `depthSq` (Along a line) and `twist` are read and written back only when used; `usesDesign` sees a start
  offset or face. The mesh kernel does not build from them yet.
- **Wiring (first slice)** (FP14.partcraft.9): `part.units` (the part's size unit in one undo step; `show`) and
  `part.rules` (`check` / `state` over `part.rules`) commands, the command table entries, the Part panel's Part units
  combo, the units note and a Check rules button. `apps/cadcraft/gcons/src/swsketch.rs` got the two match arms for the
  expression AST's new `Logic` / `Not` nodes.
- **The 0.14.0 catalog overlay** (FP14.partcraft.8): `apps/partcraft/part/lang/0.14.0/en.json` (the 14 386 keys
  PartCraft 0.14.0 adds to 0.5) and `es-MX.json` (the 12 609 translated ones), laid over the 0.5 catalog at run time by
  `cc_part::i18n::PART_0140` (`t` and `has` look in 0.5 first, then the overlay).
- **Undo report and marking menu** (FP14.partcraft.6): `undo-report.js` and the state of `undo-hook.js` in
  `cc_part::undo_report` — the step reporter (step ids beside the depth, `stepDone`, `undone` / `redone`, the
  `undo.probe` / `undo.run` answers with `moved` / `failed`) and the hook's `running` flag — and the pure part of
  `marking-menu.js` in `cc_part::marking_menu` — `sectorOf`, `resolveRing`, `judgePress`. 6 unit tests.
- **My objects** (FP14.partcraft.5): `myobjects/folders.js` in `cc_part::my_objects` — cleanPath, cleanName, paths,
  buildTree, objectsIn, planMoveObject / planMoveFolder / planDropFolder / planRemoveFolder with their map, search,
  stillEmpty — and PartCraft's `bodyMesh` (box or mesh, 200 000 triangles). 3 unit tests; `meshimport.js` and the panel
  are not ported.
- **Extrude along a line, the start offset** (FP14.partcraft.4): `extrude-dir.js` in `cc_part::extrude_dir` — `leanOf`
  (the 1° minimum lean), `shearMatrix`, `leanedPoint` — and `start-offset.js` in `cc_part::start_offset` — `startMoves`,
  `startFrame` (offset or face start, the face's own plane through a resolver). 4 unit tests; the kernels do not call
  them yet.
- **Part units** (FP14.partcraft.3): `typed-size.js` in `cc_part::typed_size` — the size box's reader (sums, terms,
  mixed numbers, feet-inches, the part's bare unit, count wholeness) and `isFormula`; `display-units.js` in
  `cc_part::display_units` — lengths, coordinates, areas and volumes, paper sizes, `fmtShop` and `onStep`;
  `drawing-units.js` in `cc_part::drawing_units` — units objects, `figure`, tolerances and limits; `part-units.js` in
  `cc_part::part_units` — show / read / label in the part's unit and the last unit; `part.sizeUnits` in the file. 12
  unit tests.
- **Configuration rules** (FP14.partcraft.2): `config-rules.js` in `cc_part::config_rules` — `readRules` / `toJSON`,
  broken rules, `checkRules` (one pass: sets, off, conflicts, errors), `settle`, `followRules`, `ruleStates`,
  `rangeExpr` / `oneOfExpr`; `expr.js`'s `and` / `or` / `not` in `expr.rs`; the part file's `rules` key; the 74 `rules.*`
  strings of PartCraft 0.14.0's catalog.
- **Units** (FP14.partcraft.1): `unit-table.js` in `cc_part::unit_table` — the 69 units with their exact fractions,
  marks, `parse` / `parseTo` (feet and inches, degrees-minutes-seconds, percent, H:V, rise:run), `convert`, `format`
  and `$INSUNITS` — and `unit-prefs.js` in `cc_part::unit_prefs` — the stored `cc-units` preference (`read` / `write`),
  `unitsOn`, `starOf`, `setOn`, `setStar`, `resetUnits`, `choices`, `defaultUnit`, `optionText`. 12 unit tests.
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
