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
  (sub-assemblies, couplings, groups, contact sets, grids, patterns, mirrors, hole sets, states, print / pack, numbering,
  templates, stackups, stock / laser, motion, drawing, traces, notes), `fileHash` / `isEdited` / `listLinks` / insertion
  and update, `closestPoints` / `checkClearance` / `viewClearance` / `clashPoints` / `csvText`, contact pair faces and
  the contact job, and every other `asm-*` module. FP14.partcraft.48: `cc_part::asm_contactset` ports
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
  restore / fill / move / violations / explicit cell, rotations, z-up and orient); 2 tests; 142 cc-part tests. Open:
  the pack worker op (`asm-pack-ops.js`) and the packing window, the other preserved
  blocks, `fileHash` /
  `isEdited` / `listLinks` / insertion and update, `closestPoints` / `checkClearance` / `viewClearance` / `clashPoints` /
  `csvText`, contact pairs / job, other `asm-*` modules.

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
