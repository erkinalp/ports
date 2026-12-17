# Gaps against CadCraft 0.5, 0.12.1, 0.14.0 and 0.14.2

> The 0.5 comparison below is unchanged. The 0.12.1 forward-port has its own plan in
> [forward-port-0.12.1.md](forward-port-0.12.1.md); what has landed is listed here. The 0.14.0 forward-port has its plan in
> [forward-port-0.14.0.md](forward-port-0.14.0.md). The 0.14.2 forward-port (a patch release, a small plan) is in
> [forward-port-0.14.2.md](forward-port-0.14.2.md), and its section comes first.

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

## Against 0.14.0

The plan is [forward-port-0.14.0.md](forward-port-0.14.0.md). Each item says what landed and what it leaves open. The
commands ask on the command line: none of 0.14.0's new dialogs and panels is built.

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
  note. Every tile shows the workspace version (0.14.0), which is the install's version as the reference's tile title
  says; it does not mean each app has that release's features: only CadCraft was brought forward. Open: everything of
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

## Against 0.12.1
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
