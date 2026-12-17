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

## 2026-12-14 — DetailCraft 0.14.0 forward-port

- `FP14.detailcraft.76`: frame plate/floor shell solve: prepareShell, runShellSet, combineShell, plateCentre, plateNodeResults, shell dispatch and second-order-plates warning.
- `FP14.detailcraft.75`: frame plate shell element (plate.js): MITC4 bending/shear, incompatible-mode membrane, resultants.
- `FP14.detailcraft.74`: app/fem hinge plasticOf/rectsMoment/gauge (0.9 SU.1056).
- `FP14.detailcraft.73`: app/fem stories/masses/drifts (0.9 SU.1056).
- `FP14.detailcraft.72`: frame-solve second-order analysis (P-Delta pieces, axial iteration, mapped results) (0.9 SU.1056).
- `FP14.detailcraft.71`: frame-concrete driftRows (seismic drift check rows) (0.8 SU.1056).
- `FP14.detailcraft.70`: plate-solve storyDrifts and frame-concrete rayleighPeriods (0.8 SU.1056); G_ACC fixed to 9.80665.
- `FP14.detailcraft.69`: frame-concrete floorWeights from cases (0.8 SU.1056).
- `FP14.detailcraft.68`: frame-solve solveFrame first order cases/combinations (0.9/0.10).
- `FP14.detailcraft.67`: frame-solve runSet/totals/solve_case (one case, first order) (0.9/0.10).
- `FP14.detailcraft.66`: frame-solve prepare (member matrices, dofs, banded Cholesky) (0.9/0.10).
- `FP14.detailcraft.65`: frame-solve eigSym3 and banded Cholesky solveBand (0.9/0.10).
- `FP14.detailcraft.64`: frame-solve loadSet (node forces + member load pieces) (0.9/0.10).
- `FP14.detailcraft.63`: frame-solve static condensation, condensed loads and RCM ordering (0.9/0.10).
- `FP14.detailcraft.62`: frame-solve localK and geometric stiffness addGeometric (0.9 SU.1056).
- `FP14.detailcraft.61`: frame-solve equivalentLoads and local load pieces (0.9/0.10).
- `FP14.detailcraft.60`: frame-concrete problemsOf (RC fail/partial and seismic drift problems) (0.8 SU.1056).
- `FP14.detailcraft.59`: loads-sources catalogue (DATE_READ/SOURCES/UNCONFIRMED) (0.9 SU.1056b).
- `FP14.detailcraft.58`: frame-concrete seismicCases from ELF on diaphragms (0.8 SU.1056).
- `FP14.detailcraft.57`: frame-concrete rcOf (form bars/ties -> cleanRc) (0.8 SU.1056).
- `FP14.detailcraft.56`: rc-design checkRcFrame (ACI 318-19 beam/column/shear checks) and section setup.
- `FP14.detailcraft.55`: rc-design cleanRc and magnifyNonSway (0.8 SU.1056 step 3).
- `FP14.detailcraft.54`: plate-model convexQuad/cleanPlates/cleanDiaphragms/cleanAreaLoad + cleanFrame wiring (0.8 SU.1056).
- `FP14.detailcraft.53`: frame-concrete cleanConcrete/material/stiffness/diaphragms/suggestFloors (0.8 SU.1056).
- `FP14.detailcraft.52`: frame-model axesOf/memberAxes and total-load shares/expansion (0.6 LC.4).
- `FP14.detailcraft.51`: frame-model cleanFrame, cleanShape and cleanLoad (0.6 LC.4).
- `FP14.detailcraft.50`: frame-model section properties + analysis analysedLength/sectionsOf (0.6 LC.4).
- `FP14.detailcraft.49`: joint-check jointDesc/checkOne/checkAll (0.13 FX.745).
- `FP14.detailcraft.48`: EN joint checkConnection and connection sub-checks (0.13 FX.745).
- `FP14.detailcraft.47`: EN 1993-1-8 joint resistances (0.13 FX.745): bolts, plates, welds, concrete bases.
- `FP14.detailcraft.46`: frame design checkFrame driver (0.7 SU.878): member setup and AISC/EN/hollow member checks.
- `FP14.detailcraft.45`: frame-solve diagram helpers and member extremes (0.9/0.10).
- `FP14.detailcraft.44`: joint-check adapter helpers (0.13 FX.745): design settings, typed forces, EN values.
- `FP14.detailcraft.43`: hollow-section checks (0.10 SU.1811): RHS/SHS/CHS AISC and EN resistances.
- `FP14.detailcraft.42`: EN 1993-1-1 I-shape member checks (0.7 SU.878): resistance, buckling, LTB, interaction.
- `FP14.detailcraft.41`: AISC 360-16 I-shape member checks (0.7 SU.878): tension/compression/flexure/shear/interaction.
- `FP14.detailcraft.40`: weld check driver over solved combos and all-round perimeter segments (0.10 SU.1811).
- `FP14.detailcraft.39`: weld group foundation (0.10 SU.1811): group properties, elastic line forces, fillet/butt
  segment checks.
- `FP14.detailcraft.38`: frame design foundation (0.7 SU.878): grades, cleanDesign/NA, shapeOf, utilRamp.
- `FP14.detailcraft.37`: foundation model key (`foundation`) and extra combined/edge footing tests.
- `FP14.detailcraft.36`: foundation checkFooting (bearing, sliding, overturning, strength flexure/shear/development/depth/
  punching).
- `FP14.detailcraft.35`: foundation settlement, pile groups, retaining walls and cleanFoundation (0.8 EG.5).
- `FP14.detailcraft.34`: foundation pressure plane and bar development helpers (0.8 EG.5).
- `FP14.detailcraft.33`: erection crane setup and capacity rules (0.8 EG.72): `cc_detail::erection`.
- `FP14.detailcraft.32`: RC loose-bar groups (0.9 RC.1): `rc::loose::loose_groups`.
- `FP14.detailcraft.31`: framing panel SVG shop drawings and panel member placement (EG.6).
- `FP14.detailcraft.30`: framing panels core (0.8 EG.6): wall/floor/roof panels, cut list, nesting, problems and
  cleanFraming.
- `FP14.detailcraft.29`: shaped plate marks by canonical outline shape (FX.852) and hole-shift edge test.
- `FP14.detailcraft.28`: IFC shaped plate export (FX.852): arbitrary profile/voids, straight polylines or indexed
  polycurves with arcs, extrusion at voff.
- `FP14.detailcraft.27`: shaped plate shop drawings (FX.852): true outline, corner numbering, point table, hole
  positions, tapered dims and area note.
- `FP14.detailcraft.26`: supplier needs from the cut list/nest (`needsOf`) and the model `supply` file key.
- `FP14.detailcraft.25`: supplier stock engine (0.8 EG.51): `cc_detail::supply` CSV, file part, matching, checks and
  problems.
- `FP14.detailcraft.24`: DSTV NC1 shaped plate contours (FX.852): `writeNc1` AK/IK true contour rows with arc radii.
- `FP14.detailcraft.23`: RC mesh 3D wires (0.14 `MW.407`): `rc::mesh::mesh_wires`.
- `FP14.detailcraft.22`: clipboard shape fields and `setAttach` (FX.852): paste remaps copied assembly links to the
  copied web, shaped outlines copy; `Tx::set_attach`.
- `FP14.detailcraft.21`: plate model integration and built-up beam edits (FX.852): member `outline`/`attach`/`weld`/
  `asmAs`/`role`/`builtup` fields through the typed and JSON readers, version-3 files, `shapeMember`, build outline/
  attach/asmAs and true-area weight, marks family, and `builtup::add_builtup`/`update_builtup`.
- `FP14.detailcraft.20`: RC loose bars (0.9 `RC.1`): `cc_detail::rc::loose` geometry helpers and `cleanLoose`.
- `FP14.detailcraft.19`: RC welded mesh (0.14 `MW.407`): `cc_detail::rc::mesh` (clean sheet/mesh/layers, laying,
  marks and mesh list).
- `FP14.detailcraft.18`: tapered built-up beam geometry (FX.852): `cc_detail::builtup` (`cleanBuiltup`, `checked`,
  `builtupPlates`, `builtupOf`).
- `FP14.detailcraft.17`: shaped plate world placement (FX.852): `plate_shape::rotation_for`, `world_loops`,
  `world_corners` and `plate_from_world`.
- `FP14.detailcraft.16`: ASCE 7 loads (`loads-asce7.js`): `cc_detail::loads_asce7` (periods, Cs, ELF storey forces,
  rigid-floor load cases, drift check) and `wind_asce7::wind_case`.
- `FP14.detailcraft.15`: RC anchorage (0.9 `RC.1`): `cc_detail::rc::anchorage` (ACI 318-19 and EN 1992-1-1
  development, hooked development, lap splices, bond coefficients and `roundUp`).
- `FP14.detailcraft.14`: the full DetailCraft 0.14.0 catalog overlay: every key the 0.14 catalogs add to or change
  from 0.5 (en 3,019, es-MX 2,741).
- `FP14.detailcraft.13`: column flange stiffeners (0.14 `MW.502`): `connections::column_stiffeners` plates/welds/
  problems, `PlateDraft`/`Part` outline field and outline-aware plate weight in `build`.
- `FP14.detailcraft.12`: project-level undo reporter protocol (EG.77, shared `undo-report.js`) in
  `cc_detail::undo_report`, and My objects `size_text` (shared `keep-store.js`).
- `FP14.detailcraft.11`: connection templates (0.14 `MW.502`): `cc_detail::conn_templates` (clean/replace, file and
  local lists, end-plate fitting and `planUse`), model `connTemplates` add/remove/save/read, endplate `cst*` defaults,
  and `stiffFull`/`maxStiffClip`.
- `FP14.detailcraft.10`: RC section and ACI 318-19 checks (0.8 `SU.1056`): `cc_detail::rc::section` (bars, layers,
  strain compatibility, neutral axis) and `rc::aci318` (beam flexure/shear, required As, interaction diagram,
  pmRatio, torsion threshold).
- `FP14.detailcraft.9`: shaped plates and cutting DXF (FX.852): `cc_detail::plate_shape` (arcs/bulges, loop and
  outline geometry, outline cleaning and validation, fit/length axis, canonical plate signature) and
  `cc_detail::cutfile` (`plateDxf`, `cutFiles`).
- `FP14.detailcraft.8`: ASCE 7 wind, seismic and load combinations (0.9 `SU.1056b`): `cc_detail::wind_asce7`
  (`kz`/`ke`/`kzt`/`velocityPressure`/`windStories`), `seismic_asce7` (site values, systems, USGS answer),
  `spectrum_asce7` (design response spectrum), and `frame_combos` (`asce7Combos` LRFD/ASD).
- `FP14.detailcraft.7`: reinforced-concrete helpers (0.9 `RC.1`, 0.14 `MW.501`/`MW.586`): `cc_detail::rc::bars`
  (bends, hook tails, segments, cut lengths, tessellation, closed tie), `rc::setout` (fixed/max/nAt/clear bar setout),
  `rc::schedule` (bar marks and bending schedule), and `rc::laps` (lap plans, stagger, free zones, marks).
- `FP14.detailcraft.6`: lint closure of the landed DetailCraft slices (clippy `-D warnings` clean on `cc-detail`):
  no indexing, truncating casts or collapsible `if`s in the new modules.
- `FP14.detailcraft.5`: My objects folder tree (0.14 `MW.503`, shared `myobjects/folders.js`): `cc_detail::myobjects`
  path rules, tree, move/rename/drop/remove plans, search and still-empty.
- `FP14.detailcraft.4`: plant steel (0.13 `FX.745`): `cc_detail::plantsteel` (rules and citations, defaults, clean,
  build for racks, platforms, guard rails and fixed ladders, cut lists and CSV, platform edges, member counts) and
  the `detail.plantsteel` command.
- `FP14.detailcraft.3`: rebar congestion (0.8 `EG.74`): `cc_detail::congestion` (clear spacing need, the footing
  congestion map over mat bars, starters and hooks, `tight_share`, `heat`, `congestion_problems`) and the
  `detail.congestion` command.
- `FP14.detailcraft.2`: elevation depth (0.12 `DC.132`): `cc_detail::elevdepth` and the model's `elevDepth` /
  `grid.depth` edits with undo, save/load validation, the elevation drawing's own band and sub-title, the 3D cut
  planes, and the `detail.elevdepth` command.
- `FP14.detailcraft.1`: DetailCraft's 0.12.1 and 0.14.0 language additions are shipped as overlay catalogs
  (`assets/lang/detailcraft/0.12.1/{en,es-MX}.json`, `assets/lang/detailcraft/0.14.0/{en,es-MX}.json`), laid over the
  frozen 0.5 catalogs by `cc_detail::i18n`; and the 33 English help topics the 0.12.1 and 0.14.0 releases added are in
  the help panel (`studio/ui-egui/help/detailcraft/`, `help_files.rs`). Plan and open slices:
  `docs/forward-port-detailcraft-0.14.md`.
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
