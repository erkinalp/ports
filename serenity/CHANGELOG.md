# Changelog

This repository is the Rust port of CadCraft: the same applications, the same file formats, the same words, for the
desktop, the browser and SerenityOS. Entries below follow the milestones in `ROADMAP.md`; the reference for every
behaviour is the CadCraft JavaScript application this port derives from.

## 2026-12-25 — 0.16.0 gap pass (re-plan): CadCraft arrays slice 2/2

- `CAD-015`: **arrays.js 2/2 and all of arrays-cmd.js — the edit hook, the curve link pass, item swapping, the grips
  and the commands**. `cc_cad_geom::arrays` gains `array_copies` (the copies for every item but the first, `limit` →
  `None`), `from_plain` (the prompt's numbers as the raw numbers object), `array_assoc_on` / `set_array_assoc` (over
  the engine's own setting), `item_at` (its box wins, the nearest centre breaks a tie), `replace_items` (the
  replacement block shifted to the array's base point, the objects removed, `rep` written and the block synced with
  the old replacements excluded), `array_grips` / `array_grip_move` (`p`, `arr:dx` / `arr:dy` / `arr:cols` /
  `arr:rows` / `arr:items` / `arr:fill` / `arr:sp`, `radial_unit`, `item_turn_point`), `array_hook` with `link_pass`
  (a copied curve gets a token of its own and the array copied with it follows the copy; an arrived array is tied
  only to a curve touched or copied in the same step; a moved curve's array follows it in the array's coordinates,
  an erased curve unlinks the array, a curve that changed to a non-curve keeps the shape and notes
  `arrays.follow.curve`; changed numbers rebuild the block, dropped replacement blocks no longer shown are removed,
  an erased array removes its unnamed array block and the unnamed source blocks inside when nothing else uses
  them), `install` (the op hook), `raw_of`, `is_anon_name`, `array_of_obj`. `cc_cad::doc` gains `EntOp` / `OpHook` /
  `install_op_hook` and `Doc::get_in`; an op hook that fails is noted and the user's change stands, as doc.js
  catches an add-on hook's error. The engine adds `cmd/arrays.rs`: ARRAYPATH (curve pick, reversed when its far end
  is nearer, measure at 1.5 × the objects' size with a divide fallback, Follow, ASsociative, the curve's `LINK_APP`
  token and `a0`, one editable array or plain copies), ARRAYEDIT (heal names, the numbers and replacements line,
  the number options, Source opening the `*U` block with `arrays: true`, Follow path Yes / No / Pick, RESet, REPlace
  with item picks through `item_at`, ARRAYASSOCIATIVITY's numbers), ARRAYCLOSE, ARRAYASSOCIATIVITY, `array_line` and
  `ask_numbers`. ARRAY / ARRAYRECT / ARRAYPOLAR take `ASsociative` and polar `Rows` (distance along the radius,
  validated through `fromPlain` + `cleanArray`), copy rows through `array_copies` and make one editable object when
  associative; EXPLODE tries `explode_array` before a block reference. `tx::grips` / `tx::grip_move` hand an array
  reference its own grips and fall through to the base point; `props.rs` adds the `arrays-array` section (rows
  prefixed `arrays-array:`: kind, count, cols, rows, dx, dy, ang; items, fill, rot, rows, dr; method, items, sp,
  align, rows, dr, follow; rep) for insert references that are all arrays of one kind, applying each change in one
  PROPERTIES step. `assets/lang/cadcraft/0.16.0/en.json` gains the 97 `arrays.*` strings and `props.sec.arrays-array`.
  Differences: the associative switch is on `State::array_assoc` (None = off), not `localStorage`; the general
  `addSection` API (P.13) is not ported, the arrays section is built directly with the JS addedDefs key prefix;
  ARRAYEDIT Source keeps the block's objects in the editor's loose space and does not call `host.onBlockEdit` (the
  Rust editor reads `memo.block_edit`); `from_plain` returns raw numbers for the caller to clean. Tests:
  `apps/cadcraft/cad-geom/tests/arrays2_oracle.json` from `app/arrays.js` + `app/doc.js` under Node v26.15.1 by
  `apps/cadcraft/cad-geom/tests/arrays2_oracle.mjs` (8 `fromPlain`, 4 `arrayAssocOn` / `setArrayAssoc`, 10
  `arrayCopies`, 6 `arrayGrips`, 16 `arrayGripMove`, 8 `itemAt`, 2 `replaceItems`, 9 `arrayHook` / `linkPass`
  drawings), checked by `apps/cadcraft/cad-geom/tests/arrays2.rs` (oracle plus a copied curve + array getting a
  token of its own and undo, and the grip hook through `tx`); `apps/cadcraft/engine/tests/arrays.rs` drives
  ARRAYASSOCIATIVITY / ARRAY / EXPLODE, polar rows with ASsociative off, ARRAYPATH / ARRAYEDIT / EXPLODE,
  ARRAYEDIT Source / ARRAYCLOSE, the Properties rows and a changed count, and ARRAYEDIT REPlace / RESet through the
  command line. See `docs/gaps.md`.

## 2026-12-25 — 0.16.0 gap pass (re-plan): CadCraft arrays slice 1/2

- `CAD-014`: **arrays.js associative arrays — the numbers, the item placement and the source / array blocks**.
  `cc_cad_geom::arrays` (new) gains `ArrayData` (`Kind` Rect / Polar / Path, `Method`, `rows` / `dr`, `link`, `a0`,
  `rep`), `ARRAY_APP`, `LINK_APP`, `MAX_ITEMS`, `PATH_TYPES`, `clean_array` (with `clean_rows` and `clean_rep`),
  `rows_of`, `array_of` / `is_array` / `with_array` (the numbers as JSON, `js_stringify` in `cleanArray`'s key
  order, in 1000 rows of 200 units), `path_sampler` → `PathSampler::at` (lines, arcs, circles, ellipses,
  polylines with bulges, reversed and closed), `item_count`, `item_matrices` (rect columns / rows with the angle;
  polar turning or upright items and rows along the radius; path divide / measure stations, rows to the left of
  the curve, `a0` linking the first item to the curve's start), `anon_name`, `heal_array` / `heal_names` (a source
  or replacement block renamed by another program's save put right from the array block's own references),
  `bounds_of`, `make_array` (the `*U<n>` source block, the `*U<m>` array block of item references, the base at
  the middle of the objects or the curve's start, the first object's layer, replaced items, the objects removed in
  the same change), `sync_array` (the array block rebuilt from the numbers, a shared block left to its other
  references), `explode_array` (plain copies, layer / colour by block), `ref_matrix`, and the curve-link token data
  `link_token` / `with_link_token` / `new_link_token` / `path_shape`. No panic paths; hostile extended data,
  malformed curves and huge block names are refused or ignored. Differences: a spline path type is accepted by
  `PATH_TYPES` but the port has no spline geometry yet, so numbers along a spline are refused; `new_link_token`
  counts from the run's start time and a counter (12 characters) where the reference draws random numbers; a
  200-unit chunk cut inside a surrogate pair moves the pair to the next chunk (the joined text is the same); a
  number beyond a double's range in the numbers text reads as no array (`serde_json` refuses it where the
  reference's `JSON.parse` gives `Infinity`). Tests: `apps/cadcraft/cad-geom/tests/arrays_oracle.json` from
  `app/arrays.js` and `app/doc.js` under Node v26.15.1 by `apps/cadcraft/cad-geom/tests/arrays_oracle.mjs` (74
  `cleanArray`, 12 `arrayOf`, 7 `withArray`, 18 `pathSampler`, 18 `itemCount`, 18 `itemMatrices`, 8 `anonName`, 7
  `boundsOf`, 4 `refMatrix`, 9 `linkToken`, 4 `withLinkToken`, 3 `pathShape`, 15 `makeArray`, 9 `syncArray` /
  `healArray`, 6 `explodeArray`), checked by the `arrays::tests` oracle tests plus hostile-input, surrogate-chunk,
  link-token and absurd-block-name tests. Remaining slice 2/2: `arrayHook` and the curve link pass, `itemAt` /
  `replaceItems`, the grips, `ARRAYASSOCIATIVITY`'s default, `arrayCopies` / `fromPlain`, the `arrays-cmd.js`
  commands (ARRAYPATH, ARRAYEDIT, ARRAYCLOSE, ARRAYASSOCIATIVITY), the hook / grip / Properties install, the
  ARRAY associative option and EXPLODE hook; see `docs/gaps.md`.

## 2026-12-25 — 0.16.0 gap pass (re-plan): CadCraft libitem slice 2/2

- `CAD-013`: **libitem.js validation, record validators and packver.js**. `cc_bim::libitem` gains the 0.16
  `validate_item` / `validate_item_opts` (the `content` flag): `KINDS` 15, `CATEGORY_KEYS` 190, the 33 `TOP_KEYS`,
  `LICENSES` with `PRIVATE`, `ITEM_CLASSES` / `KIND_CLASS` / `class_of_kind` / `kinds_of_class`, and the constants
  the rules read (`LOD_SCALE`, `CLASSIFICATION_SYSTEMS`, `LOD_KINDS`, `CLASSIFIED_KINDS`, `TYPE_ELEMENTS`,
  `TYPE_IFC_CLASSES`, `BARRIER_SUBTYPES`, `KIT_TYPES`, `MAX_KIT_BYTES`, `ELEMENT_KINDS`, the `COMPONENT_*`
  vocabularies, `MATERIAL_MAPS` / `MATERIAL_MEDIA`, `PORT_SYSTEMS` / `PORT_DIRECTIONS` / `PORT_SHAPES`,
  `VARIANT_ROWS` / `VARIANT_COLUMNS` / `VARIANT_PORTS`, `DYNAMIC_FORMAT` / `DYNAMIC_LIMITS` / `DYNAMIC_TEXT_HA` /
  `DYNAMIC_TEXT_VA` / `DYNAMIC_KINDS`, `TEMPLATE_TAG_KINDS` / `TEMPLATE_MAX_TEXT`, the `PLANT_*` vocabularies). The
  rules: IFC class required for `ELEMENT_KINDS` and the door / window class checks; LOD and classification shape
  plus the `content` rules; `i18n`; `material` (graph, maps, size); `regulation`; `data`, `component`, `plant`,
  `template`, `type` / barrier and `dynamic` records; `kit` (project template vs Quick Kit, the 4 MB IFC text,
  members, version / adopted / changelog); `connectors`; `ports`; `variants`; `provenance`; the reference's error
  order and 50-error cap. `libitem::validate` holds `check_data_block` (public, as in the JS) and the record
  validators `check_component` / `check_template` / `check_plant` / `check_barrier` / `check_type_block` /
  `check_dynamic` / `check_kit` / `check_ports`. `libitem::packver` is all of `packver.js`: `is_version`,
  `parse_version`, `compare_versions`, `version_status`, `version_label`, `changelog_newest_first`,
  `validate_pack_version` (the literal reference sentences, the 50-error cap, `Date.UTC` calendar dates, `0.x` vs
  `1.0.0` adoption), `parse_changelog_markdown` and `changelog_to_markdown`; kit validation feeds it the
  version / adopted / changelog subset. Studio: `studio/ui-egui/src/libdlg.rs` checks a library panel item with
  `cc_bim::libitem::validate_item` (partial when it has no uuid or no license; the first two errors joined with
  `; `) before `item_problem`, as libpanel.js `problemOf`. The BimCraft catalog's `libitem.v.aci` now says "ACI
  color must be 0–256" as 0.16 does. Untrusted input: no panic paths (all reads through `.get()`, counts bounded,
  `JSON.stringify` depth capped at 512). Tests: `apps/bimcraft/bim/src/libitem_validate_oracle.json` from
  `app/libitem.js` and `app/packver.js` under Node v26.15.1 via
  `apps/bimcraft/bim/tests/libitem_validate_oracle.mjs` (416 `validateItem` cases, 47 `checkDataBlock`, 47
  `validatePackVersion`, the version helpers, `changelogNewestFirst`, 7 `parseChangelogMarkdown`, 3
  `changelogToMarkdown`), checked by the `libitem::tests` and `libitem::packver` oracle tests plus hostile-input
  tests. Not ported: `kitItem` (stamps `new Date()` into the changelog) and `itemWithShape` (no CadCraft app calls
  it); `libpanel.js`'s own panel beyond the validation hook; see `docs/gaps.md`.

## 2026-12-24 — 0.16.0 gap pass (re-plan): CadCraft libitem slice 1/2

- `CAD-012`: **libitem.js variants, type catalog, preview and localization**. `cc_bim::libitem::view` (re-exported
  from `cc_bim::libitem`) gains `variant_list` / `variant_of` / `ports_of` / `item_as_variant` and `body_box` (0.7
  W3.19: defaults, a variant's own body / ports / footprint, the footprint plan on layer "0", params from the
  footprint or body box, `named` names), `parse_type_catalog` (Revit type catalog CSV: `##` header columns, the
  length units, quoted cells / CRLF, 500-type cap), `layer_linetype` and `length_label` (mm or whole / eighth
  inches), `preview_svg` / `preview_map` (the 480×360 plan tile: linetype classes, outline fill on the matching
  closed primitive or the footprint, primitive ordering, text with rotation, dimension strings with 45° ticks and
  the Front marker, the "Your data" card; `PreviewMap::to_px` / `to_mm` from the tile's scale and origin) and
  `locale_chain` / `localized` / `localized_item` (each word falling back from the exact tag to shorter ones to the
  item's own text; `Localized::label`). Untrusted input: no panic paths, no shared mutable state (the JS `LAST_MAP`
  global is returned with the tile), NaN-safe arithmetic. Tests: `apps/bimcraft/bim/src/libitem_view_oracle.json`
  from app/libitem.js under Node v26.15.1 (variants / ports / itemAsVariant / bodyBox cases, 6 type catalogs, layer
  names, 17 length labels, 9 exact preview SVGs, 9 preview maps, locale chains, 13 localized + label and 13
  localizedItem cases) checked by the `libitem::view` tests, plus a hostile-input test. Not there yet: the
  kind-record validators of `validateItem` (`checkDataBlock`, `checkComponent`, `checkTemplate`, `checkPlant`,
  `checkBarrier`, `checkTypeBlock`, `checkDynamic`, `checkKit`) and their wiring into `validate_item` with the 0.16
  `KINDS` / `CATEGORIES` / `TOP_KEYS` and content rules, the remaining `validateItem` rules (ports, variants,
  material, regulation, i18n), `packver.js` for kits, and studio/cadcraft calling `cc_bim::libitem`; see
  `docs/gaps.md`.

## 2026-12-25 — CadCraft core: nine modules that had no Rust function (FP17.101–123)

The modules the port-worklist found with no matching Rust function now have functions of the same names (snake_case),
tested against the 0.16.0 JavaScript run under node. Library level only: no commands or dialogs were added.

- **FP17.101 classes** (`cad/src/classes.rs`): the class table, object classes (CADCRAFT_CLASS data), ByClass styles, class edits.
- **FP17.102 standards** (`cad-geom/src/standards.rs`): the `.ccstandards` file read, written and merged; a drawing checked against it (nine routines); fixes; ignored findings and the attached file.
- **FP17.103 tables-cad** (`cad-geom/src/tables_cad.rs`): table reference detection, the table block rules, DWG and DXF table placement. The table engine (`tables.js`) is not ported.
- **FP17.111 hatch-gradient** (`cad-geom/src/hatch_gradient.rs`): gradient fills (CADCRAFT_GRAD): record, nine gradient shapes, bands, colour at a point, DXF groups.
- **FP17.112 diagram** (`cad/src/diagram.rs`): Mermaid, D2, PlantUML, CSV and draw.io text to a graph, layered and sequence layouts, the drawing's entities.
- **FP17.113 pdf-vector** (`cad-geom/src/pdf_vector.rs`): the vector content of a PDF page from pdf.js-style operators (clipping, patterns, shadings, line families). Reading the PDF itself is not ported.
- **FP17.121 ole** (`io-cad/src/ole.rs`): OLE compound files (MS-CFB) read and written, the cached picture and frame corners, a pasted picture's OLE object.
- **FP17.122 metafile** (`io-cad/src/metafile.rs`): Windows metafiles (WMF, placeable WMF, EMF) read into poly, text, gradient and picture items.
- **FP17.123 hosted-client** (`cad/src/hosted_client.rs`): the hosted connector's levels, tool groups, path scrubber and request handling, with the socket behind a trait.

## 2026-12-26 — MarkupCraft 0.16.0: Save a clean copy UI (MRK-015)

- `MRK-015`: **Save a clean copy UI** (0.16.0 `save-ui.js` 188–207 `saveClean`, 0.9 NOTES.1; over the already ported
  `cc_markup::notes::clean_copy`; the last item of MarkupCraft's 0.16.0 queue):
  - **Clean copy** (`studio/ui-egui/src/markupslip.rs`, beside saveFlat): `PdfView::clean_markups` cleans the open
    file's markups with `cc_markup::notes::clean_copy` (no notes, no private notes) and then drops everything wholly
    on the pasteboard through `PdfView::is_shared_markup` (`offPage`); `PdfView::save_clean` writes over a clone of
    the store with only those markups through the same `PdfFile::bake_with` as Save (`Flatten::None`; the JS passes
    only `burn: true`, and the port has no flatten-when-saved flag), names the PDF `<name> (clean).pdf` from
    `pnotes.clean.file` on the `stem` (strips `.pdf` and " (marked up)"), puts it in the outbox for the host to save
    and sets `pnotes.clean.done` in the status line. The open file is untouched.
  - **Entry points**: the Notes tab's `pnotes` block draws the `pnotes.clean` button after the "Sending this file"
    words (`notes-ui.js` `btn('clean', …)`); the File group's Pages menu gains "Save a clean copy…"
    (`input.cmd.file.save-clean`) beside Save a flattened copy…; the command is `markup.clean` (empty name; any
    other name is refused; documented in `pdfcmd.rs`).
  - **i18n**: no overlay needed — `pnotes.clean`, `pnotes.clean.file`, `pnotes.clean.done`,
    `input.cmd.file.save-clean` and `input.lbl.ribbon.clean` are already in the 0.14.0 MarkupCraft catalog overlay
    (`en.json`, `es-MX.json`).
  - **Docs**: `docs/gaps.md` ("Against 0.16.0") gains the MRK-015 bullet and marks the MarkupCraft 0.16.0 queue
    (MRK-001…MRK-015) complete; MRK-011's gap note about the clean button is updated; the forward-port doc's queue
    sentence is updated; `ROADMAP.md` records the slice.
  - Tests: `markupslip` 3 unit tests (the stem; `save_clean` over a regular markup, a plain note, a private note and
    a pasteboard markup — the outbox name and `pnotes.clean.done`, the copy read back holds only the regular
    on-page markup, the open file untouched; `markup.clean` running it and refusing other names). cc-ui-egui
    `cargo check --locked` clean; lib tests (`markupslip`, `markupnotes`) and `lang_keys` pass;
    `cargo fmt --all -- --check` clean.
  - Spec gaps (in `docs/gaps.md`, "Against 0.16.0"): no busy line (`save.loading` / `save.saving`); a failed write
    goes to the status bar instead of the `ask(save.failed, …)` dialog; the `input-markupcraft.js` key/menu profile
    (the ribbon's Clean copy button, the File menu's key binding) is not ported, so `input.lbl.ribbon.clean` has no
    button of its own; the 0.16.0 catalog additions beyond this slice are still not laid over (the 0.15.0 note).

## 2026-12-26 — MarkupCraft 0.16.0: New blank pages UI (MRK-014)

- `MRK-014`: **New blank pages dialog UI** (0.16.0 `blank-ui.js` `askBlank` / `newBlank`, over the already ported
  `cc_markup::pages` and `cc_io_markup::pages` blank-set engine):
  - **UI** (`studio/ui-egui/src/markupblank.rs`, new; drawn from `lib.rs` beside `bimedit::new_dialog`):
    `BlankDlg` holds the paper, orientation, grid, pages as typed and the error; `BlankDlg::spec()` is the JS's
    `check()` — `Number(pages.value)` (`cc_markup::js::str_to_number`) must be an integer 1–`MAX_PAGES` (20), else
    `new.err.pages`, and the result is `clean_blank` of the fields. `markupblank::dialog` draws `new.title`,
    `new.text`, the paper ComboBox with its Inches (`new.paper.inch`) and Metric (`new.paper.metric`) groups over
    `papers()` (Letter, Tabloid or ANSI B, ARCH D, ARCH E; A4, A3, A1), the Orientation (`ORIENTS`) and Grid
    (`GRIDS`: None, Dots, Squares) radios, the pages field labelled `new.pages` with `{max}`, the `new.grid.hint`
    line, the error line, Cancel and Create (`new.ok` primary).
  - **Prefs** (`blank`, the JS `localStorage 'markupcraft.blank'`): `load_prefs` cleans what the prefs hold on read
    (`clean_blank`), `store_prefs` writes `{paper, orient, grid, pages}`, `keep_prefs` carries the choices through
    the shell's rewrite of `mc_prefs` from the tools' prefs (`lib.rs` beside `areaCopy`/`notesShown`, and the two
    `markupcraft.json` writes in `pdfcmd.rs`).
  - **Make** (`UiApp::blank_make`; `UiApp::blank_new` is `newBlank(given)`): `commitEdit(); cancelOps()`
    (`PdfView::settle`), the choices kept, `untitled_name` over the open files' names with `UiApp::untitled_seq`
    (`ST.untitledSeq`: `Untitled-1.pdf`, then past the names the open files carry), `blank_pdf` with the title (the
    name without `.pdf`), the PDF opened like any other file (`open_file`), and `new.done` in the status line
    (`tools.message`), the orientation word lowercased as the JS does.
  - **Entry points**: `markup.new` (empty name: ask; JSON `{paper, orient, grid, pages}`: made at once, as
    `newBlank(given)`) in `pdfcmd.rs` before the PDF requirement; the sheet toolbar's New (`tool.new` /
    `tool.new.title`, `PdfView::want_new` taken in `lib.rs`); Ctrl+N in MarkupCraft (`keys-ui.js` `act('new')`); the
    start screen's MarkupCraft "Start with a blank page" (`hint.button.new`).
  - **i18n**: no overlay needed — every `new.*` key is already in the frozen 0.5 MarkupCraft catalog (`en.json`,
    `es-MX.json`).
  - Tests: `markupblank` 3 unit tests (prefs clean/keep and the `check()` errors; `markup.new` making
    Untitled-1/2/3.pdf, opening and adding them, `new.done`, the dialog's kept choices, bad JSON; the dialog drawing
    with its hint and error). cc-ui-egui `cargo check --locked` and `clippy -D warnings` clean; lib 512
    passed, 2 ignored (incl. the 3 new); `lang_keys` 3 passed; `cargo fmt --all -- --check` clean.
  - Spec gaps (in `docs/gaps.md`, "Against 0.16.0"): no busy line (`new.making`), a failed make stays in the dialog
    with its error in the status bar (no `new.failed` ask dialog), no `cc-doc-new` document-details start, Create
    submits (no Enter binding).

## 2026-12-26 — MarkupCraft 0.16.0: Layers UI (MRK-013)

- `MRK-013`: **Layers panel UI** (0.16.0 `layers-ui.js`, over `cc_markup::model` and the layer colour model of 0.15 VX.9):
  - **Engine** (`apps/markupcraft/markup/src/model.rs`): `clean_layer_color` / `clean_layer_color_str` (`#rrggbb`
    trimmed and lowercased, anything else `''`), `LAYER_PALETTE` (the eight hues), `LayerState.color` (own colour,
    else `''`), `Store::layer_color` (own colour, else the palette's by the layer's place in `layer_names`, `''` for
    no layer), `Store::set_layer(name, hidden, locked, color)` (a `None` field is left as it was, `color = Some(c)`
    sets or clears the own colour), `Store::load` reading a layer's `color`; `layer_state` returns a clone (the state
    is no longer `Copy`); `script.rs` `setLayer` passes the patch's `color`.
  - **Save** (`apps/markupcraft/io-markup/src/write.rs`, `studio/ui-egui/src/pdfview.rs`,
    `studio/cadcraft-cli/src/markup.rs`): `LayerIn.color`; the `/MarkupCraftLayers` entries carry `color` only when it
    is a valid `#rrggbb` (lowercased, as `pdf-write.js`), so reopening a set keeps each layer's colour; the OCG list
    is unchanged.
  - **UI** (`studio/ui-egui/src/markuplayers.rs`, new): the Layers fold row in the Sheets panel after Spaces
    (`PdfView::layers_panel`), its summary carrying the current layer (`layer.current`) via `shell::fold_row_note`;
    the "No layer" row and each layer in name order — eye (show/hide), lock (lock/unlock), colour swatch
    (`color_edit_button_srgb`), the name button that makes it current (`layer_current`, unhiding a hidden layer), the
    markup count (`store.all()`), the pencil rename button — and the New layer button.
    `layer_toggle_hidden`/`layer_hide`/`layer_toggle_locked`/`layer_lock` filter the selection by `store.open` when
    hiding or locking (an unknown id stays, as `open({})` is true); `layer_new`; `layer_set_color`; `layer_rename`
    moves the layer's state to the new name, drops the old entry, moves its markups in one undo step
    `undo.layer.rename` with `touch: false`, follows the current layer and sets `layer.renamed`. The layer name
    dialog (`LayerDlg`, `layers_dialog`, `layer_dlg_submit`): `layer.name.need` on an empty name, title and OK text
    by rename/new, closing on cancel; `layer_select` is `layerSelect` (No layer, each layer, New layer…) and
    `markupprops` now uses it for one markup in place of its inline New layer field (New layer… opens the dialog and
    puts the selected markup on it). The dialog is drawn from `lib.rs` beside `find_dialogs`; `markup.layers` =
    `new:NAME | rename:FROM|TO | current:NAME (empty = No layer) | hide:NAME | show:NAME | lock:NAME | unlock:NAME |
    color:NAME|#rrggbb`.
  - **i18n**: `layer.color` is new in 0.15.0's catalog — `assets/lang/markupcraft/0.15.0/{en,es-MX}.json` hold the
    37 keys 0.15.0 adds to the 0.5 and 0.14.0 catalogs, layered in `cc_markup::i18n::LATER_0150` and
    `lang::MARKUPCRAFT_0150` (and the key check).
  - Tests: `markuplayers` 6 unit tests (layer list/count/current layer/No layer; hide/lock selection filtering;
    colour clean/palette/patch; rename state/markups/undo/dates/current layer; dialog check and applies; panel,
    select and dialog drawing under egui in `sheets_and_spaces`), the model `layers` test (colour helpers, palette,
    `set_layer`, `load`) and `frozen_pdf`'s layer round trip with a colour and an invalid one. cc-markup and
    cc-io-markup suites pass; cc-ui-egui: 509 passed, 2 ignored (lib), `lang_keys` 3 passed.
  - Spec gaps (in `docs/gaps.md`, "Against 0.16.0"): no multi-selection layer select in Properties (props-ui.js
    FX.1338); the 0.15 VX.9 layer-coloured selection handles (`handles-layer.js`/`handlecolor.js`) remain unported;
    the hide/lock filter follows `Store::open` (no off-page half); the 43 keys 0.16.0's MarkupCraft catalog adds to
    0.15.0's are not laid over; egui's colour button stands in for `<input type="color">`; the dialog's OK button
    submits (no Enter binding).

## 2026-12-26 — MarkupCraft 0.16.0: pointer-ui touch path and wheel pad (MRK-012)

- `MRK-012`: **pointer-ui touch path and wheel pad** (0.16.0 `pointer-ui.js` lines 15–110 and the wheel listener, over
  `cc_markup::wheel_pad`):
  - **`studio/ui-egui/src/markup_touch.rs`** (new): the touch state machine of `pointer-ui.js` — `Touch` (`touches`
    in the order the fingers went down, `gesture` = `{mid, d}` or `Ending`, `tap`, `lastTap`, `press`, `touchMode`),
    `Down` (`view.page`, `pressTool()`, editing, aligning), `Consumed` (each event's `stopImmediatePropagation`) and
    `Step` (`SecondFinger`, `Tap` with `dbl`, `LongPress`, `Pinch`, `Cancel`); the pinch reads the first two fingers;
    `LONG_PRESS_MS` 500, press/tap slop 10/12 px, double tap 400 ms / 24 px, the browser's cancelled-finger long
    press 350 ms; `is_swipe` / `wheel_zoom` map egui's wheel event (content-movement sign, line ×16, page ×400,
    ctrl pinch) to `PadDetector::is_swipe` and `exp(-dy * (ctrl ? 0.01 : 0.0018))`.
  - **`PdfView::show`** (MarkupCraft mode) processes every frame's `egui::Event::Touch` in order (Start / Move / End /
    Cancel, ids tracked) plus the `Event::PointerButton` press that turns `touchMode` off. A press tool's finger
    (`MarkupTools::press_tool`: count, note, poly, three-click angle, Arc, a pending two-point second click, or the
    Field placing — the JS 'record' tool) has its press deferred to the lift (`Step::Tap` → `gesture_down`, `detail`
    2 for a double tap) and consumes the pointer press; the second finger clears the deferred tap and whatever the
    first began (`MarkupTools::cancel_drag`, `stamp_press`) and starts the pinch; gesture or tap moves/ends consume
    the pointer stream, so the first finger of a pinch never leaves a mark. The pinch does `zoom_about(d /
    gesture.d, mid)` then pans by the midpoint's move. A held-still finger (500 ms, or a cancelled finger held
    ≥350 ms) ends a pending outline (`finishPoly`), opens a text / callout / note's editor with Select, and selects
    any other unlocked markup; `Step::Cancel` runs the pointercancel listener (`baseui.cancel`, drag dropped);
    `PdfView::pointer` is null while a finger is down. `touchMode` (`ST.touchMode` / is-touch) drives
    `MarkupTools::touch` (pick tolerance 14 vs 5 px, grips 16 vs 6, Ctrl+click link pick), `BaseUi::touch` and
    `FieldState::touch` (pins 30 + 6 vs 22 + 2, drawn bigger). The Select double-click branch of the `dblclick`
    handler is wired too (an unlocked markup opens its editor; Content already had `base_down`'s double-click).
  - **Wheel** (`PdfView::wheel_frame`): the sheet's wheel listener — `PadDetector::is_swipe` pans with the fingers;
    otherwise `zoomAt(exp(-dy …))` about the pointer (egui's delta sign, line/page multipliers, ctrl pinch), and
    platform `Event::Zoom` pinches zoom too. TakeoffCraft's sheet keeps its earlier wheel handler.
  - Tests: `markup_touch` 9 unit tests and `pdfview` 7 (press-tool mark on lift + touchMode on a mouse press,
    two-finger pinch about the midpoint with no mark, long-press outline end and text edit, wheel/swipe/pinch zooms
    about the pointer, double-click Select edit + locked refusal, and two headless `show()` frames with
    egui-winit-like Touch and emulated pointer events: deferred count press on lift, pinch leaving no mark).
    cc-ui-egui: 503 passed, 2 ignored (lib), `lang_keys` 3 passed.
  - Spec gaps (in `docs/gaps.md`, "Against 0.16.0"): no desktop touch-input mode setting (`touchMode` is automatic
    from the pointer type, as the JS); no finger / right-click context menu (a long press selects a non-text markup
    instead); no MarkupCraft input profile (`wheelFactor` 1, panButton defaults) and no scroll-mode sheet column
    (`view.strip`); egui's wheel event has no `wheelDeltaY` (the legacy 120-step rule is the integer-|dy| ≥ 50 one);
    the JS form-field branch of the double-click is the Forms panel here (no 'fill' tool); markup hover/cursor and
    grip painting stay as the port had them.

## 2026-12-26 — MarkupCraft 0.16.0: Notes UI (MRK-011)

- `MRK-011`: **Notes UI** (0.16.0 `notes-ui.js`, over `cc_markup::{notes,private_notes}` and the model's note semantics):
  - **Model**: `Markup::rough_box`/`model::rough_box`, `Store.notes_shown` (the Show notes switch; `Store::shown` hides
    notes when off), `Store.default_scope` (applied by `Tx::add` to a markup with no scope that is not `foreign`),
    `Store::every_on`/`everything` beside the now shared-only `on_sheet`/`all` (lists, exports, copies and scripts
    leave notes out; drawing, tags, picking, selection, textures and the page count use `every_on`), and
    `notes::{seal_private_on_pages, adopt_lists_on_pages, adopt_from_host_on_pages}` (a sealed markup's `sheet` is its
    page index, as `sealMine`/`noteFromData` write and read it).
  - **`studio/ui-egui/src/markupnotes.rs`** (rewritten from the old read-only Notes panel): the Notes tab's `pnotes`
    block (`notes_pnotes_panel`, at the top of `notes_tools_panel`): Show notes; New markups are (regular/note/private);
    Show the pasteboard and Snapshot to the pasteboard; the private-notes state (`pnotes.state.<state>` with the open
    count) and Set a passphrase / Unlock / Lock / Open notes from another device / Forget on this device;
    `pnotes.send.h`/`pnotes.send.note`; the list of non-foreign, non-shared markups (text/label/comment or type name,
    80 chars, sheet title, click = show notes and jump). The passphrase/more/forget dialogs (`notes_dialog`, setup and
    unlock validation `pnotes.pass.short`/`differ`/`wrong`, `pnotes.pass.warn`/`remember.note`, Forget asks first).
    Pasteboard: `notes_board_box` (`boardBox`), `notes_show_board` (`showBoard`, `zoom_to_box(b, 0.95)`),
    `notes_place_snapshot` (`placeSnapshot`: an image beside the sheet at its paper size with the default scope or a
    note, one undo step). Tags: `note_tag_items`/`paint_note_tags` (`paintTags`: Note/Private bars at each note's top
    left when notes show; shared and foreign get none). Properties: `notes_scope_control` (single unlocked markup and
    multi-selection; `pnotes.scope.*`, mixed when they differ) and `notes_set_scope`/`notes_set_default_scope`
    (`setScope`, `pnotes.undo`, passphrase first for private). Lock seals with page indices, drops private notes and
    the undo history, clears the selection and the private default scope (`pnotes.locked`); unlock adopts the sealed
    blobs (`pnotes.opened`/`ready`), More adds a passphrase, Forget clears the keys (`pnotes.forgotten`).
  - **Wiring**: `Store.notes_shown` replaces `MarkupTools.notes_shown` and rides in `markupcraft.json` prefs as
    `notesShown` (`notes_prefs`/`notes_load_prefs`, `prefs_dirty`); Shift+H toggles notes; `markup.notes` accepts
    `open | close | toggle | shown:on|off | board | scope:regular|note|private | new:regular|note|private | seal |
    adopt | file` (the last three keep the old Notes panel's direct keychain/host actions); `markup.notes open` selects
    the Notes tab. `PdfView::off_page`/`is_shared_markup`/`zoom_to_box`/`sheet_view_box`; `markuparea.rs` adds the
    Copy area bar's "To the pasteboard" button (`pnotes.snapshot.bar`, `area_to_board` = `toBoard()`).
  - Tests: `markupnotes` 7 UI unit tests (scope + passphrase setup, default scope + toggle + prefs, pasteboard box /
    show board / snapshot, tags + list filter + sheet title, lock/unlock/forget, wrong passphrase + private default,
    the pnotes block/dialogs/Properties scope control drawn headlessly) and `tests/notes_ui.rs` 3 engine tests
    (`rough_box`, default scope and shared/shown/everyOn, indexed sealing/adoption). Existing markup UI tests: 69
    passed. Spec gaps (no IndexedDB host binding / host store is the in-memory map, `/MarkupCraftNotes` writer/reader
    and Save/recovery packing not wired, the clean-copy button left to MRK-012, off-page `isShared` only in the view,
    tag font, deterministic RNG) are in `docs/gaps.md` ("Against 0.16.0").

## 2026-12-26 — MarkupCraft 0.16.0: Notes-tab tools UI (MRK-008)

- `MRK-008`: **Notes-tab tools UI** (0.16.0 `tasks-ui.js`, over `cc_markup::{redline,permit,progress,hazop,voice,changes}`):
  `studio/ui-egui/src/markupnotestools.rs` is `installActions`' tools in egui — the Tasks tab's Redline to revision
  (revision field, Export redline file, Load answers file…, status), Permit review comments (CSV → Open notes down the
  open sheet's left margin, one undo step), HAZOP node boxes (JSON → rectangles at the typed print scale, comma or dot
  decimal, outside nodes counted) and Site progress (JSON → notes newest first, off-plan ones Open), each with the
  reference's status lines (`permit.done`/`progress.done`/`hazop.done` + `permit.bad` / `hazop.outside`, the
  `*_none`/`*_no_sheet`/`hazop.badscale`/`permit.fail` refusals) and undo labels; a new right-panel **Notes** tab
  (`tab.notes`, `markup.tab=notes`) with Record a voice note (the host's picker for an audio file, its bytes imported
  as the recording, length from WAV/Ogg-Opus/WebM/MP4 or the 24 kbit/s estimate), Pin a decision and its form
  (decision text, the earlier-decision picker, Pin it / Cancel), the status line and the voice/decision list (title,
  sheet/author/date or seconds, chip, click to jump, Play); and the Compare tab's **List the changes** over the first
  and last open files (`match_sheets`, `diff_segments`, `text_content` words, `describe_changes`, `changes_text`) with
  the changes box, Copy the list and `What changed.csv`. Redline export (`build_redline`, `redline_file_name`,
  one-space pretty JSON into the outbox) and redline answers (`apply_answers` with the "CadCraft" fallback author)
  are wired too, closing the redline export/import panel item open since M.8/M.14. Wiring: `PdfView::notestools`,
  `Compare.changes`/`changes_text`, `want_pick` (`answers-open`, `permit-import`, `progress-import`, `hazop-import`,
  `voice-pick`), commands `markup.redline` (`export[:REV]`, `answers:PATH`), `markup.permit PATH`,
  `markup.progress PATH`, `markup.hazop PATH`, `markup.voice PATH`, `markup.decision TEXT`, `markup.changes`; tasks
  tab details below the task list, the `notes` tab in the right panel. Tests: 9 `markupnotestools` unit tests
  (container durations and the fallback, permit CSV, progress JSON, HAZOP at scale, redline answers, redline export,
  voice note + Play + too-long refusal, decisions pinned/superseded/refused, changes between two files and the CSV).
  Spec gaps (no microphone capture or audio playback in the egui shell, the recording picker/outbox Play path, the
  Notes tab's `pnotes` block left to the notes-ui slice, no agent commands for pins/decisions/redline answers) are in
  `docs/gaps.md` ("Against 0.16.0").

## 2026-12-26 — MarkupCraft 0.16.0: Copy area tool UI (MRK-006)

- `MRK-006`: **Copy area tool UI** (0.16.0 `areacopy-ui.js`, `clipboard-ui.js`'s `currentAreaClip` / `pasteArea`, over
  `cc_markup::areaclip`): `studio/ui-egui/src/markuparea.rs` is the tool in egui — drag a rectangle, an ellipse or a
  freeform outline on the sheet (screen points while dragging, the outline kept in PDF user space at the release; a
  freeform point every 3 px, at least 3 points; a box under 4 px says "too small"), the bar over the sheet (shape
  buttons, Include markups, Resolution: As on screen / 72 / 150 / 300 dpi, Copy, Save as PNG, Copy as overlay, Color
  over `TINTS`, Strength 10–100 % step 5), the options kept in the tools' prefs as `areaCopy`, the entry
  Edit › More › Copy an area of the page… (`menu.copy_area`), `markup.tool=areacopy`, the `markup.area` command, and
  Ctrl+C / Enter copy, Esc clears; the outline is painted with an 8 % action fill and a 1.25 px dashed stroke.
  `cc_io_takeoff::pdfread::render_region_rgba` renders a region of a page through the crop transform with hayro (so a
  small area of a big sheet is drawn at 300 dpi without rasterising the whole page); Copy renders the area on the
  working copy (page-content edits included), flattens the sheet's shown markups into the copied page when Include
  markups is on (`write_marked_up`, `Flatten::All`, the file's `remove_refs`, locked markups unlocked in the throwaway
  copy), cuts an ellipse or freeform with a 4×4 sub-scanline nonzero clip, runs `overlay_pixels` for Copy as overlay,
  lowers the resolution (6 tries) until the PNG fits `AREA_MAX_BYTES`, builds the clip with `make_area_clip` (the sheet
  scale's `real {mmPerPx, unit}` when the sheet has one, the overlay's `{opacity, tint}`, the sheet key, `TAB`) and
  writes it to the shared store under `AREA_KEY` (`SharedStore`) and to `PdfView::area_clip`; the status line is
  `area.copied` / `.overlay` + `.apps` / `.tab`, `area.lowered` and `area.no_scale`. Save as PNG puts
  `<sheet> (area).png` in the view's outbox. `has_clip` sees an area clip and Paste takes an area copied last as an
  image markup at its size (`paste_area`: `real.mmPerPx / cal.mmPerPt` on a scaled sheet else `ptPerPx`, `place_rect`
  with the page's rotation at the pointer or stepped, an overlay's opacity in the style, one undo step, the
  `area.paste.*` lines), `current_area_clip` choosing the newer of the window's clip and the shared store's cleaned
  one. Wiring: `pdfview.rs` fields and show() pointer / keys / overlay / bar and the More menu, `baseui.rs`
  `has_clip` / `has_copyable`, `markupedit.rs` `copy` routing and paste dispatch, `pdfcmd.rs` pointer keys, Enter/Esc
  and `markup.area`, prefs load/save and the status line in `lib.rs`. Tests: 6 `markuparea` unit tests on
  `base-content-1.pdf` (shapes and too-small, options round trip and hostile prefs, copy + AREA_KEY + clip fields and
  pixels, overlay + real size + ellipse cut, Save as PNG + paste at its size across scales and from another window's
  shared store + overlay style, newest-clip paste and `has_clip`). Spec gaps and what remains (no image clipboard
  service in the port, the notes pasteboard button, line-up with two points, system clipboard picture paste) are in
  `docs/gaps.md` ("Against 0.16.0").

## 2026-12-26 — MarkupCraft 0.16.0: page content tool UI, slice 2/2 (MRK-004)

- `MRK-004`: **Page content tool UI, slice 2 of 2** (`content-clip.js`, `base-ui.js` copy/paste, `clipboard-ui.js`'s
  Content branches, `chest.js` stamps, `props-ui.js`, 0.16.0). `cc_io_markup::base_edit` gains `isolate_state`
  (`isolateState`: the sheet's edits with every unselected path, picture, run of text and colour blend marked
  deleted — clip paths stay, and an object whose removal would not write stays too — and `add` kept only for the
  selected items, cell by cell through `object_edits` as a dry run) and `copy_content` (`copyContent`: the union of
  the selected items' boxes padded by half the widest stroke + 0.5, the isolated working copy, then the page copied
  alone into a fresh document — its annotations, `/B`, `/StructParents`, `/Tabs`, `/AA` and the four boxes dropped,
  `/MediaBox` the copied box, `/Rotate` 0 — base64, `kinds` counted, refused `empty`, `big`, a blocker or
  `unreadable`), plus `cc_io_markup::pages::single_page_pdf`. `cc_markup::content_clip` exposes `clip_str` and
  `norm_rotate`; `cc_markup::chest` `clean_tool` takes the `items` (clip items, like a paste) and `content` (a
  content clip) branches for stamps, with `stamp_tool`. `studio/ui-egui/src/baseui.rs` gains the Content tool's
  copy / cut / paste / duplicate (`copy_selected`, `remove_selected`, `paste_content`; place, pointer and step-offset
  pastes with the page's rotation, one undo step, the paste selected), Replace picture (`replace_picture`; the
  host's PNG/JPEG picker through `want_pick = "base-picture"` → `base_set_picture`), the Copy / Replace picture… /
  Save as a stamp… buttons, Put markups into the page (`into_page_items`/`can_into_page`/`put_into_page` through
  `content_from_list`: one undo step that removes the markups and adds their paths to the page), autosave
  `file_state`/`restore` (`base_file_state`/`base_restore`), the touch tolerances (`touch`: 14/16/7 px picking and
  grips instead of 5/6/7, bigger grip squares) and the `contentKinds` setting in the tools' prefs (`content_kinds`
  in `prefs_json`/`load_prefs`, loaded into `BaseUi::kinds` at open, written back when the Pick boxes change).
  Wiring: `pdfview.rs` keeps the last copied page content (`content_clip`), `paste()` pastes whichever of the markup
  clip and the content clip is newer, Ctrl+C/X/V/D and the toolbar's More ("Edit") menu and copy/paste buttons take
  the Content tool's branches, the single-letter tool shortcuts are wired (`cc_markup::toolkeys`: `b` = Content,
  `v` = Select … and Shift+C = cloud), a click with a stamp made from a selection places it (content clip pasted at
  the pointer, clip items placed by `place_clip`), `Dialog::StampName` asks the stamp's name, the chest rows say how
  many items or how much page content a stamp holds, and the Properties panel gains Save as a stamp and Put into the
  page. Tests: `cc_io_markup` `tests/base_content_clip.rs` (3: isolateState, copyContent's one-page PDF and a paste
  back into a working copy, the refusals), `cc_markup` `tests/chest_stamp.rs` (3: content stamps, items stamps, a
  chest file round trip), 5 new `baseui` tests (15 in all) and a check of the prefs round trip. Spec gaps and what is
  still open are in `docs/gaps.md` ("Against 0.16.0"), the plan table in
  `docs/forward-port-markupcraft-0.14.md`.

## 2026-12-26 — MarkupCraft 0.16.0: page content tool UI, slice 1/2 (MRK-003)

- `MRK-003`: **Page content tool UI, slice 1 of 2** (`base-ui.js` 0.16.0, 0.6 DF.14; the `props-ui.js` content branch):
  `cc_markup::model::Store` gains `base` (sheet key → cleaned `base-edit.js` state as JSON), `Op::Base` and
  `Tx::set_base` — an empty state or null removes the sheet, undo / redo / put-back share the markups' history, and
  `drop_sheets` forgets a file's edits (`tests/base_state.rs`). `studio/ui-egui/src/baseui.rs` is the Content tool in
  egui: pick Shapes / Pictures / Text; click and Shift-click selection, window and crossing box select; hover; move
  (Shift locks to one axis); resize by the eight box grips (Shift keeps proportions); arrow-key nudge (1 pt, 10 with
  Shift); Delete / Backspace; Enter or double-click edits a path's points (drag an anchor or curve handle); a
  double-click on a line of text edits its words in the line's own font, with the Helvetica fallback notice and the
  disabled reason for a font without metrics, a cmap problem or Type3; line colour, fill colour and line width (0–72
  pt) on the selected shapes; Put back as it was (one object) and Put this page back as it was; the changes count
  and the hint / scan / empty / note / refusal / blocked lines. The overlay draws hover and selection outlines, the
  box and grips, the points or handles and the selection window. The tool is wired into `markuptools::TOOLS` and the
  toolbar (`content`, `vector-pen`), the sheet view's pointer, keys and overlay, and the Properties panel's content
  branch; `markuplive` skips `Op::Base`. Every edit is a dry run (`object_edits` and the page stream ranges, with
  the catalog's refusal words) and one `Store::change` step; after a change the working copy is rebuilt
  (`build_working`) for the view and Save writes markups into it, as the JS `rebuild` / `bytesFor` do. 10 `baseui`
  unit tests on the `base-content-1.pdf` and `base-edit-curve.pdf` fixtures plus the store test. Open for MRK-004
  (slice 2): copy / cut / paste / duplicate page content (needs `content-clip`'s `copyContent` / `isolateState`),
  Replace picture, Save as a stamp and the Copy / Stamp buttons, Put markups into the page, `contentKinds`
  persistence, autosave `fileState`/`restore`, touch tolerances and the `B` shortcut.

## 2026-12-24 — MarkupCraft 0.16.0: replace pages (MRK-010)

- `MRK-010`: **Replace pages** (`pages.js` 1/1 of MarkupCraft 0.16.0, FX.848): `cc_io_markup::pages` gains
  `replace_pages` (the run of `count` pages from `at` taken out and another PDF's chosen pages put in their place:
  page for page or first for first; the old first page's `/MarkupCraftSheet` carried over, `/VP` and
  `/MarkupCraftCal` when the frames match, `keep_markups` carrying the markup annotations and their pop-ups with
  `/P` moved to the new page, `orderReplace` relabelling, then unreachable old objects let go; returns the bytes,
  `count`, `kept`, `same_frame` and `freed`), `retarget` (rewrites `/Outlines`, `/Names`, `/Dests`, `/OpenAction`,
  `/AA` and link actions from old page references to new, never climbing into pages), `drop_unreachable`, and
  `frame_of`/`page_frames` (inheritable `/CropBox` else inheritable `/MediaBox`, inheritable `/Rotate`, the page's
  own `/UserUnit`). `cc_markup::pages` gains `order_replace`, `Frame` and `same_frame`. 4 node-oracle tests in
  `tests/pages_replace.rs` (`tests/data/pages-replace-oracle.json`, the 0.16.0 `pages.js` under node with pdf-lib;
  fixtures `pages-replace-base.pdf`, `pages-replace-src.pdf`, `pages-replace-frames.pdf`,
  `pages-replace-empty.pdf`): 18 `orderReplace` cases, page frames and 16 `sameFrame` cases, 18 `replacePages`
  cases (outlines, named destinations, old-style `/Dests`, open action, catalog and page `/AA`, links, direct and
  indirect annotations, pop-ups, `/CropBox`, inherited `/MediaBox` and `/Rotate`, `/UserUnit`, labels, refuse
  cases) whose saved PDFs are read back and compared field by field, plus `retarget`/`drop_unreachable` on a clean
  file. After this slice MarkupCraft's 0.16.0 queue is UI-only: MRK-003/004 and MRK-006/008/011/012/013/014/015.
  Spec gaps in `docs/gaps.md` (`frame_of` error text, non-name `/Subtype` annotations ignored, hostile array
  lengths clamped in `order_replace`; the replace-pages UI dialog itself remains unbuilt).

## 2026-12-24 — MarkupCraft 0.16.0: content-stream writer and token values (MRK-007)

- `MRK-007`: **Content-stream writer and token values** (`base-lex.js` 1/1 of MarkupCraft 0.16.0): `cc_io_markup::base_lex`
  gains `write_ops` (with no edits the stream comes back byte for byte from its operations; with edits it is
  `splice`; an operation range that goes backwards or past the stream is refused) and `token_value` (numbers, names
  and keywords as themselves, strings and hex strings as byte arrays, arrays as arrays, dicts as objects keyed by
  their keys with JS property-key spelling, bracket tokens as `undefined`). `num` now matches JavaScript's
  `toFixed(4)`: magnitudes of 1e21 and above keep their JS spelling (and the trailing-zero strip that follows it).
  7 node-oracle tests in `tests/base_lex_writer.rs` (`tests/data/base-lex-oracle.json`, the 0.16.0 `base-lex.js`
  under node): 23 streams covering every token kind, escapes and continuations, nesting, inline images and damaged
  streams with op ranges, problems and token values; 54 `write_ops` edit cases; `num`/`stringToken`/`ascii`
  cases; synthetic `tokenValue` tokens (duplicate keys, undefined values and elements, JS number keys). Spec gaps:
  `write_ops` refuses overlapping or out-of-range operation ranges where the JS `subarray` would duplicate bytes;
  `token_value` turns a non-finite number into null.

## 2026-12-24 — MarkupCraft 0.16.0: page content edits and working copy (MRK-005)

- `MRK-005`: **Page content edits as data and the working copy they make** (`base-edit.js` of MarkupCraft 0.16.0):
  new `cc_io_markup::base_edit` with `clean_base`/`clean_pasted` (untrusted state and autosave data; `LIMITS`),
  `empty_base`/`is_empty_base`, `with_move`/`with_patch`/`with_delete`/`with_added`/`with_nodes`/`with_picture`
  (each returns a new state), `pasted_d`, `added_bytes`, `page_edits`, `build_working` (original bytes + every
  sheet's edits: replacement pictures embedded and named `McPicN` in the resources of the content that draws the
  old one; Helvetica named `McHelv` in a run's fonts when its font lacks letters; `apply_edits`; pasted pages
  embedded once per file as form XObjects and appended with the added paths, pdf-lib's `q`/`Q` page
  normalization and resources), `object_geom`/`flatten_d`/`hit_test`/`in_rect`/`box_of`/`outline`/`shown`/
  `nodes_of`/`move_node`, `content_from_list`, `from_b64`/`to_b64` and the state/geometry JSON shapes.
  `base_content` exposes its resource helpers (`resource_slot`/`read_res`/`write_res`) to the same crate. 13
  node-oracle tests in `tests/base_edit.rs` (`tests/data/base-edit-oracle.json`, `base-edit-curve.pdf`; state
  cleaning, pasted PDFs, every `with*`, edited geometry, `shown`/hit/marquee/box/outline, `pageEdits`,
  `build_working` with pictures, the text fallback, pastes, refusals and blocked files on the `base-*.pdf`
  fixtures, and the caps). Open: MRK-003/004 (egui Content tool UI), `content-clip` `copyContent`/`isolateState`,
  `base_lex` `write_ops`/`token_value` (MRK-007). Spec gaps: a replacement picture or pasted page whose bytes this
  crate's PNG/stream decoders cannot read is refused (`picture`/`paste`) where pdf-lib would throw or decode
  LZW/ASCIIHex/ASCII85/RunLength or an interlaced PNG; the pasted page copy caps recursion depth (64) and copied
  objects (500,000) for hostile input; an inherited direct `/Resources` dictionary is copied, not shared.

## 2026-12-24 — MarkupCraft 0.16.0: page content editor and writer (MRK-002)

- `MRK-002`: **Page content editor and writer** (`base-content.js` 2/2, `base-lex.js` writer helpers of MarkupCraft
  0.16.0): `cc_io_markup::base_content` gains `object_range`, `transform_edits`, `recolor_edits`, `delete_edits`,
  `run_advance`, `text_edits`, `object_edits` (with `ObjEdit`/`Recolor`), `text_run` (Helvetica/WinAnsi fallback for
  letters the run's font lacks), `path_op_bytes`, `name_token`, `apply_edits` (each touched Content rewritten as a
  new Flate stream through the crate's writer; untouched streams keep their bytes; a page stream shared with another
  page is copied first; a form XObject drawn more than once is copied per edited use with a new `/XObject` name and
  the `Do` renamed; across-streams/unknown-key refusals) and `append_content` (page streams wrapped in `q … Q` by a
  stream before and after them). `base_lex` gains `splice` with `ByteEdit`, `num`, `ascii` and `string_token`. 7
  node-oracle tests in `tests/base_content_writer.rs` (`tests/data/base-writer-oracle.json`, `base-shared.pdf`; 75
  edit cases, 16 apply cases, 3 append cases; expected JSON from the 0.16.0 JS run under node with pdf-lib).
  Open: `base_lex` `write_ops`/`token_value` (MRK-007); `apply_edits` refuses an unreferenced direct
  form XObject (`direct-form`) and does not follow resources inherited through a direct parent dictionary.

## 2026-12-24 — MarkupCraft 0.16.0: page content reader (MRK-001)

- `MRK-001`: **Page content reader** (`base-content.js`, `base-lex.js`, `base-fonts.js` of MarkupCraft 0.16.0): new
  `cc_io_markup::base_content` with `read_page` (the page's `/Contents` streams joined with their byte ranges, form
  XObjects by ref with `MAX_FORM_DEPTH` and a loop seen-set, paths/clips/text/images/forms/shadings in painting
  order with boxes, matrices, path data, colour, line width and text-run geometry), `edit_blocker` (encrypted,
  `/Perms`, `/SigFlags`, a `/Sig` field with `/V`), `content_streams`, `content_use_counts`, `stream_bytes`,
  `color_rgb`, the matrix helpers, `objects_of_kind` and `objects_in`. Prerequisites in the same crate: `base_lex`
  (`next_token`, `parse_ops`, inline images, byte ranges, operation/token/nesting caps) and `base_fonts` (`font_info`
  with encodings, Annex D names, ToUnicode, `/W`/`/DW`, `/Widths`, `have`/`seen`/`encode`, `cmap`/`metrics`). 9 tests
  in `tests/base_content.rs`, expected JSON from the 0.16.0 JS run under node with pdf-lib on six fixtures. Open:
  MRK-002 (edits and the writer half: `object_edits`, `transform_edits`, `recolor_edits`, `delete_edits`,
  `text_edits`, `apply_edits`, `append_content`), and `base_lex`'s round-trip writer (`write_ops`, MRK-007).

## 2026-12-26 — TakeoffCraft Prices panel, persisted price memory (TAK-007)

- `TAK-007`: **the page side of price memory (0.8 EG.68, `prices-ui.js`)** is in the window. New
  `cc_ui_egui::pricesui` (`PricesUi` on `TakeoffMode`) over `cc_takeoff::prices`: the toolbar's **Prices** button
  (`eg68.tool`, the remembered count in its tip, the `currency-dollar` icon) and the "Price memory" dialog — "This
  takeoff" rows (the non-fixed items with an exact or similar remembered price: the current rates or "No price yet.",
  the last job, the typical, the job count and span, a similar-name line, a unit-differs line, Use last / Use
  typical for two jobs and more, and "Price N unpriced items from memory"), "Everything remembered" (by name as
  `localeCompare` orders them, with Forget and Clear all's confirmation), "Learn from a past takeoff…" and the
  "Remember my prices when I save a takeoff" switch. `saved()` is wired to the project save in
  `ui-egui/src/lib.rs`: after the project export wrote a file, the takeoff's priced, used items become the job's
  observations (`record_job`, jobKey from `learn::job_key`), and saving again replaces its own; a cancelled or
  failed save records nothing. "Learn from a past takeoff" reads another project with `read_project`, with the JS
  fallback jobKey when the project has no plan files (`'j'` + FNV-1a 32 of `keyOf(name + file)` + `'00000000'`,
  pinned against `prices.js` under Node). The memory is kept in the window's `SharedStore` under the page's
  `localStorage` key `takeoffcraft.prices` (desktop: the `storage/` folder in the config dir, shared by this user's
  windows): loaded when a plan set opens, reloaded on open and on every change, written on every change; without a
  store it stays in the window. The assistant's `prices_list` / `prices_apply` read that same `TakeoffMode::prices`,
  so they see the saved jobs, and the project picker accepts `.takeoffcraft`. The 32 `eg68.*` catalogue keys were
  already in `assets/lang/takeoffcraft/0.14.0/` (matching 0.16.0 en and es-MX), so no text was added. Tests:
  `ui-egui/src/pricesui.rs` (6: saved jobs record/persist/replace/the off switch/tip; unused or unpriced items not
  remembered; the dialog rows' exact/similar/unit/one-job figures and wording; Use last/typical and Price all one
  undo step each; learn from a past takeoff incl. the Node-pinned fallback key, nothing priced and bad files;
  forget/clear/off/reload on change/a damaged store), and `cadcraft/control.rs`
  (`price_memory_saved_with_the_project_is_seen_by_the_prices_tools`: the window records the saved job,
  `prices_list` shows it and `prices_apply` prices an unpriced item from it, also in a fresh window that loads the
  memory from the shared store). Open: the dialog has no egui widget test or screenshot; a change another window
  makes is seen at the next open or change, not live; there is no `takeoff.prices…` script command (agents.js
  registers none either); see `docs/gaps.md` "Against 0.16.0" (TAK-007). With the Prices panel in, the three
  TakeoffCraft UI modules the 0.16 worklist listed with no egui counterpart (Count everything TAK-005, Learned
  TAK-006, Prices TAK-007) are all in the window: **TakeoffCraft's UI queue is complete**.

## 2026-12-26 — TakeoffCraft Learned dialog, offer bar and learned-symbol find (TAK-006)

- `TAK-006`: **the page side of "what TakeoffCraft learned" (0.8 SU.811, `learn-ui.js`)** is in the window. New
  `cc_ui_egui::takeofflearn` (`LearnUi` on `TakeoffMode`) over `cc_takeoff::learn` / `learn_apply`: the toolbar's
  **Learned** button and its "What it learned" dialog (symbols with their template thumbnails, accepted count,
  match level and last day, Find on this sheet / Find on every sheet; condition sets with Add and "Save this
  takeoff's conditions as a set…"; the assembly search and the most-used ranking; repeats with "Repeat on every
  page" and "Repeat the selected mark(s) on every page…"; the "Learn from this takeoff" switch; Clear all), its
  ask dialogs (set name, repeat name with the page count and the skipped pages, Same as last job's two checkboxes,
  Clear all's confirmation), the offer bar once per sheet per session ("Learned before:" up to three symbols not
  counted on the sheet and two fitting repeats, Not now), and "Same as last job…" over another project file read
  with `read_project` (ticked conditions, merged learned things and its conditions as a set, ONE undo step).
  Finding a learned symbol is the Auto count review: `cc_io_takeoff::learn_page::find_run` (`learn::search_scales`
  per sheet, the matcher at the default right-angle rotations and `AC_FLOOR`, boxes in PDF user space,
  already-counted spots rejected as dup, pages over 40 M pixels skipped), and `autocount::AutoCount` now keeps its
  template and working scale, each match's sheet and `learned: { id, create }`; the review draws matches on their
  own sheets, a click rejects on its sheet and Add is `acceptLearned` (the marks and the symbol's item when absent
  in one undo step through `Takeoff::add_counted`, `learn::symbol_used`, the item active). Auto count's Add
  remembers its symbol (`learn::learn_symbol`), and Count everything's Add calls the `ctx.learn(...)` TAK-005 left
  out (`CountAllUi::accept` now returns a `runs` list, one run per accepted group). The `learn` section now travels
  in the project file: `model::project_json` writes it with `learn::write_learn`, `model::read_project` reads it
  with `learn::read_learn` and its warnings (model.js `toJSON`/`readProject`). Tests: `ui-egui/src/takeofflearn.rs`
  (12 session tests), `io-takeoff/tests/learn_page.rs` (a generated two-sheet PDF: the learned square found on both
  sheets at the drawn centres, a counted spot as dup, a too-large page skipped), `takeoff/tests/learn_project.rs`
  (the learn section in `project_json`/`read_project`, off, newer/damaged warnings); `ui-egui`'s 467 lib tests,
  `countall_page`, `learn`/`learn2`/`learn_apply`, `model`/`model_read`/`model_panel` and the `cadcraft` Count
  everything tool test still pass. Open: the learned-symbol search is one background thread on the desktop (no
  per-sheet progress line), the dialog and offer bar have no egui widget tests or screenshot, and there is no
  assistant tool for Learned (agents.js registers none); see `docs/gaps.md` "Against 0.16.0".

## 2026-12-26 — TakeoffCraft Count everything panel (TAK-005)

- `TAK-005`: **Count everything (0.8 EG.67, `countall-ui.js`)** is in the window. The page side is
  `cc_io_takeoff::countall_page`: `text_pieces` (the page's positioned text from `cc-io-markup`'s pdf.js-shaped
  `text_content`, placed in the viewport at a working scale), `read_box` (box in PDF user space → rendered ink,
  words grouped (`legend::group_labels`), symbols read (`legend::read_legend`), re-read at `run_scale`'s 18 px scale
  when far from it) and `run_job` (`countall::run_count_all` over the open sheets with `pdfread::render_ink` and
  `legend::search_sheet`'s worker defaults, the legend box blanked on its sheet). `cc_ui_egui::countall_ui` is the
  page's session: review → run → results, the match level, a click on a find turning it off, look-alikes, sheet
  links, the plan and Add. The TakeoffCraft panel gains the "Count everything" tool: drag the legend box on a sheet,
  the symbols listed with thumbnails and editable names, any-angle, Start with a progress bar / Cancel; then the
  summary, the level slider, the counts per symbol linking to their sheets, Add / Discard; the finds draw on the
  sheet (filled in the matching item's colour, dashed grey when turned off) and a click toggles them. The search runs
  on one background thread on the desktop; a script command `takeoff.countall` drives the same session. The
  assistant's five tools (`legend_open`, `legend_count_start`, `legend_count_status`, `legend_count_result`,
  `legend_count_add`) are wired in the window (`control.rs` `legend_run`) with agents.js's answers and refusals;
  `legend_count_add` is one undo step through the new `Takeoff::add_counted_many` (model.js `addCountedMany`, several
  count items and their marks in one undo step, the bid area on each mark). Tests: `io-takeoff/tests/countall_page.rs`
  on a generated two-page PDF, `takeoff/tests/countall.rs` (`add_counted_many`), `ui-egui/src/countall_ui.rs` (the
  session), `control.rs` (`count_everything_tools_read_the_legend_and_add_one_undo_step`). Also fixed a literal tab in
  a char constant in `control.rs`'s TAK-004 test. Open: the Auto count memory call after Add and the saved condition
  sets (`learn*.js`) are not ported; the panel has no egui widget test or screenshot; the JS worker pool becomes one
  thread; `legend_count_add` preview is still not in the dispatcher (see `docs/gaps.md` "Against 0.16.0").

## 2026-12-24 — TakeoffCraft review follow-up (TAK-004)

- `TAK-004`: the review's fixes on the TakeoffCraft 0.16 slices. **Sheet names**: the window's sheet list is
  pdfset.js `sheetTitle` (`cc_io_takeoff::pdf::sheet_title` over the PDF page's own number or a drawing's layout label,
  stripped of `.pdf`/`.dwg`/`.dxf`), so a drawing's sheet ("Model", "K-101") is found by name by `marks_add` and the
  `cad_*` tools and named that way in their answers; test in `studio/cadcraft/src/control.rs`. **Tool flags**:
  `data/live-tools-0.16.json` and `cc_mcp::rpc::ToolDef` carry agents.js's `untrusted` (9), `rollbackPreview` (5) and
  `preview` (1), emitted in `definition()`'s `_meta["com.getcadcraft/tool"]`. **Legend box (FX.1124)**:
  `cc_takeoff::cadcount` ports `LEGEND_WORD`/`rectOf`/`legendOk`, marks inserts inside a legend `legend: true`,
  excludes them from `countBlocks`/`catalog` (and `legend: "include"` counts them), and `cad_count`/`cad_count_add`
  report the real `legendSkipped` instead of a hard-coded 0. **Allocation**: `items_for_add` pins the list handed to
  `addItems` against agents.js's own output (the self-comparing assertion is gone). **Scales**: a `set_scales` refusal
  on opening a DWG/DXF is shown in the takeoff's message; a test pins clean-stays-clean and dirty-becomes-one-undo-step.
  **Answers**: `supply_check`'s key order is JS's (`leadDays, critical, rows, unmatched, files, total, returned`),
  `carbon_check` writes `needs || null`, and oracle pins cover `prices_list`/`prices_apply`, `supply_check`,
  `carbon_check`, `cad_catalog`/`marks_add` on a drawing sheet by name, `marks_select` and `takeoff_export {format:
  "sheets"}`. Open: the reviewed `cad_count`/`cad_count_add`/`cad_measure` answer pins and the two office-standard
  `layout` branches are not added yet; the dispatcher does not act on `untrusted`/`rollbackPreview`/`preview` (no
  untrusted-content note, no preview argument or dry run); `state.awards` is still not applied by `base_estimate`;
  the oracle harness script is not committed (see `docs/gaps.md` "Against 0.16.0").

## 2026-12-24 — TakeoffCraft export 0.16 (TAK-003)

- `TAK-003`: **TakeoffCraft's exports are 0.16 `export.js`** (`cc_io_takeoff::export`): the **Bid leveling** worksheet
  (LC.13, last, over `level::leveling` at our own prices), the sign-off note and lines (0.10 BK.62; 0.11 BK.144: an
  unsigned estimate always says "Not signed off by a person", after an empty line in the CSV), add-on export columns
  (`ExportColumn` for `colCells` in the CSV, the Estimate worksheet and the XLSX), and `rowNote`'s newer notes (no
  rate, wall area above the opening head / junctions / net with deductions, subcontract, awarded, a count from a file
  with its origin and note, a typed quantity with its origin). The Estimate worksheet writes a chosen bid as a
  subcontract row and an awarded row with zero extensions; the "Page sizes" worksheet takes its 0.16 place among the
  optional sheets. Tests: `apps/takeoffcraft/io-takeoff/tests/export016.rs`, every expected value from
  `app/export.js` at `takeoffcraft-v0.16.0` under Node. Open: `baseEstimate` does not apply `state.awards` yet (so the
  awarded/subcontract rows need `level::apply_awards`; `subTotal` and the bid summary's subcontract line are not
  ported either), and the export still does not apply the office-standard estimate layout. See `docs/gaps.md`
  "Against 0.16.0".

## 2026-12-24 — TakeoffCraft model wall face (TAK-002)

- `TAK-002`: **TakeoffCraft's model carries the 0.10 BK.11/BK.42 wall face** (`cc_takeoff::model`): marks keep and
  validate `opens` and `junc` (`MARK_EXTRAS`, 500 openings); `measureMark` gives `openSqft`, `openN`,
  `openKeptSqft`, `juncSqft` and `headSqft`; the item and per-sheet totals add the wall figures; `wallArea` gives the
  net/gross/deductions/junctions/head, used by `itemVars`'s `A` and the estimate row's `wallArea`. The measurement
  method is wired (`readMethod`, `methodOf`, `wallRule`, `methodNote`; `state.method` read from the project file and
  written by `toJSON`; quantities measure by `wallRule(state)`), with `olderCopy` (`ids::narrow_ids`) and `varHelp`.
  Tests: `apps/takeoffcraft/takeoff/tests/model.rs` against `app/model.js` at `takeoffcraft-v0.16.0` under Node.
  Open: the Properties panel's wall figure. See `docs/gaps.md` "Against 0.16.0".

## 2026-12-24 — TakeoffCraft 0.16 assistant tools (TAK-001)

- `TAK-001`: **TakeoffCraft's window tools are 0.16 `agents.js`'s 24 tools** (`studio/mcp/data/live-tools-0.16.json`,
  read by `defs::live_defs("takeoffcraft")`): the 6 of 0.5 plus `marks_select`, `items_add`, `marks_add`,
  `legend_open`, `legend_count_start/status/result/add`, `prices_list`, `prices_apply`, `supply_check`, `carbon_check`,
  `cad_sheets`, `cad_catalog`, `cad_count`, `cad_count_add`, `cad_measure`, `usd_export`. `cc_mcp::takeoff` ports the
  0.16 answers: `estimate_of` (`itemId`, `markCount`, `marks`, `missingRate(s)`, office-standard `layout`, sign-off and
  hand-over), `quantities_with` by sheet (`layout`), `add_items_to`/`add_marks_to`, `drawing_scales`, `cad_sheet_rows`,
  `cad_catalog`, `cad_count`, `cad_count_add`, `cad_measure`, `prices_list`/`prices_apply`, `supply_check`,
  `carbon_check`, `export_sheets`. `cc_takeoff::cad_ui::drawing_scales` is applied when a DWG / DXF is opened.
  Tests: `studio/mcp/src/takeoff.rs` against the 0.16 modules under Node. Open: the Count everything tools and
  `usd_export` answer with the reason (the legend panel/search and `usd-takeoffcraft.js` are not ported); price memory
  has no saved-jobs writer yet. See `docs/gaps.md` "Against 0.16.0".

## 2026-12-26 — ModelCraft 0.16.0 re-plan: slice MOC-012

- `MOC-012`: **ModelCraft comp-attrs, slice 1/1** (`app/comp-attrs.js` at `modelcraft-v0.16.0`, 0.16, 222 logic
  lines): components with attributes and formulas. `cc_m3d::attrs` stores a definition's attribute table
  (`Def.attrs = {list, rules, units?}`; a `length`, `number` or `choice` attribute with its usual text, choices,
  label, `min`/`max` formulas and x/y/z size axis; rules for a part's `pos`, `size`, `copies`, `spacing`, `hidden`
  and `material`) and a placement's own values (`Dyn.values`), cleaned from files (`cleanAttrs`/`clean_attrs`,
  `cleanValues`/`clean_values`), written and read by the model file and undo snapshots (`defToJSON`/`defFromJSON`;
  `def_json_eq` compares them). `cc_m3d_tools::comp_attrs` adds the evaluator (`evaluator`: `value`, `number`,
  `length`, `truth`, `paint`; a placement's own values over the usual ones; the model's variables through
  `lencalc`; the ternary `a ? b : c` and one comparison `= == != <> < > <= >=`, ≤ ≥ ≠; limits that may name other
  attributes; loop/unknown/broken/choice/number/paint refusals with the 0.16.0 messages), `attrNameProblem`,
  `originOf`/`hasAttrs`, `lengthText`/`ownText`, `sizeValues`, `buildParam` (the parts placed by the rules: size,
  position, copies with spacing or the box step, a spacing with no count, hidden, material; own geometry copied,
  starter dropped, `dyn = {src, size, values}`; 500 copies and 2000 placements), `rebuildCopies` (the kept values
  and choices) and `scaleByAttrs` (the Scale tool on one placement of a component with size attributes: the pull
  changes the attributes and the component is made again, the fixed point kept). `cc_m3d_tools::dynamic::stretch_def`
  takes a component with attributes through `buildParam` as 0.16's `stretchDef` does. The tools' catalog gains the
  `m3d.attrs.err.*` and `m3d.model.mods_bake_first` strings. JS-oracle test `comp_attrs` (Node v26,
  `modelcraft-v0.16.0` `comp-attrs.js`, cases in `tests/data/comp_attrs_oracle.json`): 30 `cleanAttrs`, 9
  `cleanValues`, 28 `attrNameProblem`, 45 `lengthText`, 270 `ownText`, 13 evaluator cases (170 calls), 18
  `buildParam`, 5 `rebuildCopies`, 9 `sizeValues`, the origin lookups, 16 `scaleByAttrs` and 3 save/load round
  trips. Passing. Open: the two dialogs (`comp-attrs-ui.js`) and the Scale tool's call (`tools.js`) are not wired;
  a V8 TypeError is `Error::Type`; choice lists are scanned at most 10,000 entries; `partMatrices`' repeat is capped
  at `dynamic::MAX_REPEAT`; NaN/infinite inputs are not in the oracle.

## 2026-12-25 — ModelCraft 0.16.0 re-plan: slice MOC-011

- `MOC-011`: **ModelCraft scatter-copies, slice 1/1** (`app/scatter-copies.js` at `modelcraft-v0.16.0`,
  0.13 MW.116; 0.16 MW.1146): `cc_m3d::scatter_copies` adds where copies of an object stand over faces or a ground
  shape and how each is turned and sized: `areaOfFaces`/`area_of_faces` (triangles above `1e-12`, normals, areas,
  total, area-weighted centre and normal, frame; `no-area`), `areaOfShape`/`area_of_shape` (circle as an inscribed
  128-gon, rect as two triangles about an origin; `bad-shape`), `frameOf`/`frame_of`, `patternAt`/`pattern_at` (the
  stretched seeded value-noise pattern; `bad-patch`), `countFor`/`count_for`, `scatterRandom`/`scatter_random`
  (seeded mulberry32, `minDist` on a 3D cell grid, `thick: {size, strength}` from its own stream, `unplaced`,
  `too-many` with `count`/`max`), `scatterSunflower`/`scatter_sunflower` (`k × GOLDEN_ANGLE`, `spacing × √k`,
  dropped, `k` kept; `bad-spacing`), `scatterSpiral`/`scatter_spiral` (halving `step` between neighbours, drop when
  `rise` is 0 else lift along the normal; `bad-spiral`, `too-many`), `tufts` (each place becomes `tuft` copies in
  its plane, its own stream; `bad-tuft-radius`, `too-many`), `vary` (one 4 × 4 matrix per point: Z on the normal
  or up, turn, tilt, scale, `ramp`, `pattern`; `bad-size`, `bad-patch`) and `pickWeighted`/`pick_weighted`
  (`bad-weights`, `too-many`). JS-oracle test `scatter_copies` (Node v26, `modelcraft-v0.16.0` `scatter-copies.js`,
  cases in `tests/data/scatter_copies_oracle.json`): 15 `frameOf` normals, 22 areas (13 valid, 9 refused), 170
  `patternAt` values and refusals, 18 `countFor` entries, 27 `scatterRandom` layouts (including `minDist` placed and
  unplaced, `thick` patterns and both too-many paths), 16 `scatterSunflower`, 19 `scatterSpiral`, 21 `tufts`, 27
  `vary` and 17 `pickWeighted` cases, plus the 20000/20001 boundary and malformed hand-built areas. Passing. Open:
  the scatter dialog (`scatter-copies-dialog.js`) is not ported; the options are the typed option structs; a
  hand-built `Area` with empty or mismatched lists is `no-area`; NaN/infinite inputs are not in the oracle.

## 2026-12-25 — ModelCraft 0.16.0 re-plan: slice MOC-010

- `MOC-010`: **ModelCraft photo-match, slice 1/1** (`app/photo-match.js` at `modelcraft-v0.16.0`, 0.13 MW.23):
  `cc_m3d::photo_match` adds the camera fit to a photograph: `solvePhotoMatch`/`solve_photo_match` (two or three
  pairs of guide lines in `{x, y, z}`: each pair's vanishing point from its two lines, the angle between them and
  the picture direction, `parallelTolDeg`; the lens from a typed `fov` or 35 mm-equivalent `focalMm35`, else solved
  from two vanishing points or the orthocentre of the vanishing-point triangle for three pairs with the `not-square`
  checks; the four sign readings of the first two axes squared to each other and made right-handed for the x/y, x/z
  and y/z orders, ranked by the up direction and the `flip` other reading; the origin ray with distance from
  `distance` (default 10) or from the `scale` segment on its axis; `eye`, `target`, `up`, `roll`, `fov`,
  `focalPx`, `focalMm35`, `solvedFov`, `principal`, `persp`, the quality figures angles/pixels/rms/worst/
  principalOffset/minAngle and `good`; the `size`/`origin`/`pairs`/`degenerate`/`fov`/`one-point`/`not-square`/
  `parallel`/`scale` refusals with their messages), `projectSolved`/`project_solved` (a world point's picture
  pixel, `None` behind the eye) and `fovFromFocal35`/`focal35FromFov` (35 mm-equivalent focal length and vertical
  lens angle, frame height 24 mm landscape and 36 mm portrait). `cc_m3d::jsmath::JsMath` gains `jasin`
  (`Math.asin`). JS-oracle test `photo_match` (Node v26, `modelcraft-v0.16.0` `photo-match.js`, cases in
  `tests/data/photo_match_oracle.json`): 13 focal-to-fov and 12 fov-to-focal entries, 48 `solvePhotoMatch` cases
  (three pairs auto/fov/focal/flipped, two pairs on x/y, x/z and y/z, an off third pair, the page's default marks,
  narrow-angle pairs at the default and a loose tolerance, `distance`, `scale` on x, y and z, zero-length scale,
  the portrait focal, every refusal and the scale probe's TypeError) and 224 `projectSolved` points (in front and
  behind the eye). Passing. Open: the match page/dialog (`photo-match-mc.js`, `photo-tools.js`) is not ported; the
  companion `photo-material.js` is outside this slice; the result is the enum `PhotoMatchResult`, the JS TypeError
  path is its `TypeError` variant, the input is the typed `PhotoMatchInput`, and NaN/infinite inputs are not in the
  oracle.

## 2026-12-25 — ModelCraft 0.16.0 re-plan: slice MOC-009

- `MOC-009`: **ModelCraft lamp-solid, slice 1/1** (`app/lamp-solid.js` at `modelcraft-v0.16.0`, 0.15 MW.806):
  `cc_m3d::lamp_solid` adds the lamp shade and the night light over the vase's own body and cross-section
  (`cc_m3d::vase`): `lampRows`/`lamp_rows`; the private `skin` (the vase wall open at the foot and open or closed with
  the wall's thickness at the top, the 0.15 straight pieces `footStraight`/`mouthStraight`, thinnest wall and
  overhang); `shadeSolid`/`shade_solid` (the fitter ring `{at, hole, width, thick}` and `{count, width}` spokes, the
  narrowest inside over the ring, the annulus ring and the 8 × 4 spoke boxes, the union of wall, ring and spokes
  through `BoolOps::join`, the exact-corner snapping to the 64-bit input corners and input planes, the stats with
  inner/ringAt/ringZ/spokes, and the `hole`/`ringsize`/`spokecount`/`spokethin`/`bighole`/`bigring`/`spokes`/
  `spokereach`/`cut`/`size`/`profile`/`wall`/`twist`/`straight`/`section` refusals); `nightSolids`/`night_solids` (the
  lip ring set in by the gap from the narrowest inside over the lip, the base disc with its lip, the pocket prism and
  front cable notch cut through `BoolOps::cut`, the exact corners, the measured gap at the lip and the base stats, and
  the `gap`/`lip`/`pocketsmall`/`pocket`/`depth`/`notchwide`/`notch`/`notchlip`/`cut` refusals); `bulbShape`/
  `bulb_shape` and `bulbGap`/`bulb_gap` (the signed distance to the bulb and the adaptive triangle subdivision). JS-
  oracle test `lamp_solid` (Node v26, `modelcraft-v0.16.0` `lamp-solid.js` + `vase-solid.js` + `print-solid.js`,
  manifold-3d 3.5.4 wasm): 18 `lampRows` heights, 27 shade cases, 22 shade refusals, 10 night cases, 16 night
  refusals, 4 bulb shapes, 2 bulb refusals, 10 gaps on the shade's inside surface and 12 on synthetic triangles.
  Passing. Open: no ModelCraft UI calls the shade or the night light (`vase-dialog.js` is not ported); the JS
  `union`/`cut` callbacks are `cc_m3d::gridbin::BoolOps`; `cc_m3d::vase`'s `vase_solid` is unchanged (the 0.16
  straight pieces live in the lamp skin only).

## 2026-12-25 — ModelCraft 0.16.0 re-plan: slice MOC-008

- `MOC-008`: **ModelCraft mold-solid, slice 1/1** (`app/mold-solid.js` at `modelcraft-v0.16.0`, 0.14 MW.457):
  `cc_io_m3d::mold_solid` adds the mold from a solid through `cc_manifold`: `MOLD_DEFAULTS`/`MoldOpts` and
  `SHRINK_MATERIALS`; `pullFrame`/`pull_frame`; `undercuts` (triangle clip at the plane, the caught area split over
  both halves, every piece with its red flag); `sectionArea`/`section_area`; `bestPlane`/`best_plane` (even samples and
  corner heights, largest cut, nearest the middle on ties); `makeMold`/`make_mold` (frame around the solid, shrink
  scaling, pour hole `u+`/`u-`/`v+`/`v-`/`top` with funnel, vents `top`/`local`/`none` or points, the block minus the
  solid and the channels, split at the parting plane, cone/round keys with sockets after the cavity, channel, material
  and wall checks, `keys-fewer`/`keys-none`/`no-hole-start` notes, the open layout flip, the back transform to the
  model frame on the 1 µm grid, the stats and the `open`/`split`/`bad` refusals); `pouringFrame`/`pouring_frame` (the
  pouring frame with clearance, wall and floor and the `bad`/`open`/`empty` refusals); and `keepSolid`/`keep_solid`
  (`solidFromTris` with the coplanar merge and volume check, else the triangle-per-face group, softened at `sharpDeg`).
  JS-oracle test `mold_solid` (Node v26, `modelcraft-v0.16.0` `mold-solid.js` + `model.js`, manifold-3d 3.5.4 wasm):
  constants, 8 frames, 12 undercut cuts, 15 section areas, 12 best planes, 34 makeMold calls (every option, the split
  and bad refusals, cylinder, frustum, L and T shapes, direction x), 11 pouring frames and 7 keepSolid cases. Passing.
  Open: no ModelCraft UI calls the new operations (`mold-dialog.js`, `info-ui.js`, `actions-ui.js` are not ported); the
  JS `M` module argument is dropped (the kernel is used directly); the kernel's triangulation may split faces
  differently, so the oracle test compares volumes, areas, bounds, centroids and closure and keeps the triangle count
  within factor-of-two range.

## 2026-12-25 — ModelCraft 0.16.0 re-plan: slice MOC-007

- `MOC-007`: **ModelCraft USD adapter, slice 1/1** (`app/usd-modelcraft.js` and `app/usd/` at `modelcraft-v0.16.0`,
  0.7 XF.9 + XF.2): `cc_m3d_files::usd_modelcraft` adds `save_usd` = `saveUsd` (the model file's ids as `cadcraft:model`
  and every definition's exact JSON as `cadcraft:def`; definitions placed more than once or components as prototypes
  under the `/Prototypes` class with instanceable references; push/pull faces as a Mesh with a GeomSubset per paint and
  every edge as a linear BasisCurves, MD.1 meshes with corner normals, UV sets and colours; paints as OpenPBR +
  UsdPreviewSurface materials with `textures/` entries in `.usdz`; lamps as SphereLight/RectLight; scenes as cameras;
  usda text, usdc bytes and usdz packages), `open_usd` = `openUsd` (own files rebuilt from the `cadcraft:` data with
  changed geometry read from the native mesh and placements moved/deleted elsewhere kept; foreign files as a new model
  with it imported, units `'m'`), `import_usd` = `importUsd` and `import_scene` = `importScene` (groups, mesh
  definitions through `Model::new_mesh_def`, prototypes as components, paints from the OpenPBR base colour, lamps and
  cameras), `geometry_changed` and `mesh_from_prim`. The shared cc-usd modules are in `cc_detail`: `usda_read` and
  `usdc_read` (the two readers), `usd_stage` (subLayers and LIVRPS composition, variants, instance keys, target and
  connection remapping), `usd_scene` (the composed stage as a plain scene: prototypes, PointInstancers, materials,
  lights, cameras), `usd_build` (`UsdBuilder`: groups, meshes, materials, lamps, cameras, usdz) and `usd_m3d`
  (`writeM3d`); `cc_m3d_files` (layer 4) uses `cc_detail` (layer 3) for them. `cc_m3d` now models MD.1 mesh
  definitions (`Def.mesh: Option<Mesh>`, `Model::new_mesh_def`, `kind: 'mesh'` in `defOf`, the mesh JSON in
  `defToJSON`/`defFromJSON`, file version 2 for files holding a mesh) and `Mesh::to_arrays` clamps a face material
  index past its paints to none as the JS does. JS-oracle test `usd_modelcraft` (Node v26, `modelcraft-v0.16.0`):
  saveUsd usda (byte-exact text), usdc and usdz (byte-exact base64), openUsd on each format, openUsd on a foreign USDA
  scene (cm, Y up, a UsdPreviewSurface material, a lamp and a camera) and importUsd into an empty model, comparing the
  model JSON and the reports. Passing. Open: no ModelCraft UI or assistant tool calls the adapter yet; the 0.16
  `sectionHatch` field is not written by the Rust model; mesh modifiers/lattice/curve/soft/grow/fur/maps and the
  `meshGeometry` cache are still not modelled.

## 2026-12-24 — ModelCraft 0.16.0 re-plan: slice MOC-006

- `MOC-006`: **ModelCraft channel-route, slice 1/1** (`app/channel-route.js` at `modelcraft-v0.16.0`, 0.14 MW.151):
  `cc_io_m3d::channel_route` adds the cable channel through a solid: `route_channel` = `routeChannel` (the fill into a
  cell grid through `cc_m3d::block_build::fill_grid`, `CHANNEL_MAX_CELLS` 3M, the `diameter/4` cell floor; the
  per-cell depths to the nearest triangle with the triangle-box scan and two neighbour passes; A* over the free cells
  at 26 neighbours with the depth-weighted price; the lead-ins along the surface normal; `relax` and `unbend`
  smoothing with the Catmull-Rom samples; the finished line's length, lead-in-free thinnest wall and tightest bend;
  the refusals `bad`, `off-surface`, `no-entry`/`no-exit`/`no-way` with the largest fitting wall and `too-tight` with
  the radius reached), `thin_path` = `thinPath`, and the cut (`cut_channel` = `cutChannel` on `cc_manifold`: the body
  welded to 0.1 µm, balls along the path, the convex hull of each pair, the tube subtracted, the split test and the
  1 µm grid output with the removed volume). JS-oracle test `channel_route` (Node v26, `modelcraft-v0.16.0`
  `channel-route.js`, manifold-3d for the cut): 18 route calls with their full paths and figures (across, coarse,
  thick wall, corner, plate, same-face, diagonal, no-way, too-tight, off-surface first and last, no-entry and the bad
  options), `thinPath`, and the cut (box, corner tube, internal tube, split plate, not-solid, nothing). Passing. Open:
  no ModelCraft UI calls the new operations; the split test counts connected solids by nesting parity, because
  `cc_manifold`'s `decompose` splits vertex-connected shells while manifold-3d keeps an internal cavity with its
  enclosing solid; the cut's triangulation is the kernel's own, so its test compares the removed volume, closure and
  bounds; `thin_path` of an empty path gives no points; the JS `Manifold.hull([a, b])` is the convex hull of the two
  balls' mesh points here.

## 2026-12-24 — ModelCraft 0.16.0 re-plan: slice MOC-005

- `MOC-005`: **ModelCraft block-build, slice 1/1** (`app/block-build.js` at `modelcraft-v0.16.0`, 0.13 MW.112):
  `cc_m3d::block_build` adds the Build from blocks fill (`fill_grid` = `fillGrid`: ray-winding fill on a cell grid, the
  fixed X/Y nudge and edge rule, `MAX_CELLS` 200 and the `too-many` scaled cell), the merged outer faces (`blocks_tris`
  = `blocksTris`, with `rects_of` = `rectsOf`, `tris_from_rects` = `trisFromRects`, `piece_bits` = `pieceBits` and
  `count_touching` = `countTouching`), brick building (`lay_bricks` = `layBricks`: courses and running bond, widths 2
  and 1, lengths 8, 6, 4, 3, 2, 1 and custom sheets, the shortened end plans, stacked joints and the counts sorted by
  area; `open_tops` = `openTops`; `counts_text`/`counts_csv`; `BRICK_DEFAULTS`), and the bricks as solids (`brick_tris`
  = `brickTris` with the `annulus` tops and studs or flat closed tops; `stud_prisms` = `studPrisms`, the studs sinking
  0.6% of their height into the slab; `course_tris` = `courseTris`). JS-oracle test `block_build` (Node v26,
  `modelcraft-v0.16.0` `block-build.js`): fill grid, options, union, errors and the too-many factor; rectangles, pieces
  and edge/corner touching (L shape, diagonal and corner cases); wall, Y wall, slab and custom-sheet brick layouts with
  counts text/CSV and open tops; brick triangles and studs (open, closed, zero and callback tops) with the brick
  volume; courses and stud prisms. Passing. Open: `channel-route` (which imports `fillGrid`) and the Build from blocks
  dialog/panel are not ported; brick widths and lengths are whole cell counts here, and a custom `lengths` with no
  length small enough for a run skips the run instead of the JS `undefined`-length brick.

## 2026-12-24 — ModelCraft 0.16.0 re-plan: slice MOC-004

- `MOC-004`: **ModelCraft model, slice 1/1** (`app/model.js` at `modelcraft-v0.16.0`): `cc_m3d::model_extra` adds the
  divide cluster (`divide_plan` = `dividePlan`, `divide_edges` = `divideEdges`, `resegment_curve` = `resegmentCurve`,
  `curve_run` = `curveRun`: straight edges divided with n − 1 corners, arcs and circles re-drawn with n segments on
  the true arc, any other curve divided at equal lengths), multi-face Follow me (`follow_me_many` = `followMeMany`:
  shared corners stay one point on each ring, side walls only along the outline, per-face paint kept, unsuitable
  faces skipped with their reason), `invert_hidden` (`invertHidden`, 0.15 MW.720), and the whole-object colour scope
  (`whole_scope` = `wholeScope`, `clear_own_colors` = `clearOwnColors`). The 0.14–0.16 fields are now read and
  written by `cc_m3d::file`: `Scene.photo` (`cleanPhoto`, MW.23), `Inst.ifc` (`cleanIfcData`, 0.16), `Def.mods`
  (`isStacked`/`groupModsOf`, 0.8 GH.2), plus `maps_of`/`mods_of`/`grow_of` and `json::out_value` (a `Value` written
  with `JSON.stringify`'s rules). New `cc_m3d::mesh_def` ports the mesh ↔ push/pull bridge: `geometry_from_mesh`
  (`geometryFromMesh`), `mesh_from_geometry` (`meshFromGeometry`) and `mesh_geometry` (`meshGeometry`). JS-oracle test
  `model_extra` (Node v26, `modelcraft-v0.16.0` `model.js` and `mesh/primitives.js`): the divide cases and errors,
  Follow me many on open and closed paths, skips and errors, `invertHidden` round trip, `wholeScope`/`clearOwnColors`,
  `cleanPhoto` valid/invalid/clamps and its match limit, IFC data round trip, group mods validation, `mapsOf`, and the
  mesh interop (cube geometry, paint/UV/sharp and mirror, cube round trip). Passing. Open: `MeshDef` (a mesh
  definition's own mesh in `Def` and the file, and `meshHead`) is not modelled yet; `mesh_geometry` builds fresh
  instead of caching per mesh state; `modsOf`/`growOf` follow the JS with no hooks installed; no UI wires the new
  operations yet.

## 2026-12-24 — ModelCraft 0.16.0 re-plan: slice MOC-003

- `MOC-003`: **ModelCraft print-split, slice 3/3** (`app/print-split.js` at `modelcraft-v0.16.0`): `cc_io_m3d::print_split`
  adds the teeth and jigsaw connectors — `teeth_profile` (`teethProfile`), `teeth_make` (`teethMake`, with the flat
  number labels), `shared_slide` (`sharedSlide`), `slide_axis` (`slideAxis`), `tab_outline`/`in_tab` (`tabOutline`/`inTab`),
  `jigsaw_try`, `jigsaw_picks`, `jigsaw_solids`, and `split_for_print` runs both kinds (with the `jigsaw-directions`
  and `teeth-directions` notes). It adds the assembly sheet (`assembly_sheet` = `assemblySheet`, `sheet_rows` =
  `sheetRows`), the split files (`split_files` = `splitFiles`: STL or 3MF in a stored zip, the safe file name, each
  piece/pin bed-oriented, `assembly.svg` and `assembly.txt`) and `split_zip` (`splitZip`). `cc-manifold` gains
  `CrossSection::offset` (Clipper2's closed-path `ClipperOffset` with Square, Bevel, Round and Miter joins, the
  finishing union and the precision grid) and `JoinType`; open paths stay unported. The 0.16.0 `sx.split.sheet`
  jigsaw/teeth strings are added to the `cc_io_m3d::i18n` English table (with `t_plural` for the plural forms) and to
  `assets/lang/modelcraft/en.json` and `es-MX.json`. JS-oracle test `print_split` (Node v26, manifold-3d 3.5.4 wasm,
  the 0.16.0 `en.json` through `i18n.init`): the teeth profiles, `shared_slide`, `tab_outline`/`in_tab`; `split_for_print`
  for jigsaw (numbers, perFace 1, placed spots, typed jigsawH) and teeth (square, saw, two cut directions, teethDir 2,
  a small part); sheet rows, the assembly sheet, the STL/3MF files, `assembly.txt` and the stored zips. The port's
  boolean triangulation of one jigsaw tab piece can carry a few extra sliver triangles; volumes and bounds agree with
  the reference. Passing. Open: `cc-manifold` still has no `Manifold::Simplify` (the piece cleanup after the connector
  booleans stays skipped, as in MOC-002), and the split dialog UI is not ported.

## 2026-12-24 — ModelCraft 0.16.0 re-plan: slice MOC-002

- `MOC-002`: **ModelCraft print-split, slice 2/3** (`app/print-split.js`, `app/print-geom.js` at `modelcraft-v0.16.0`):
  `cc_io_m3d::print_split` adds `split_for_print` for the simple connectors — the manifold cuts (`splitByPlane`,
  `decompose`), cells, pieces numbered bottom layer first then front to back and left to right, the sampled joint
  regions, connector spots (`spread_picks`, `dovetail_run`), `conn_solids`, the engraved numbers (`text_solid`,
  `text_box`), the piece build, plane snap and print check, and dowel pins. New `cc_io_m3d::print_geom` ports
  `print-geom.js` (`tri_mesh`, `ray_nearest`, `nearest_dist`, `tri_point_dist2`) over `cc_m3d::bvh::BoxTree`.
  `cc-manifold` gains `Manifold::cylinder`, `Manifold::split_by_plane` and `Manifold::decompose`. JS-oracle test
  `print_split` (Node v26, manifold-3d 3.5.4 wasm): rays/hits/skips, nearest distances and point-triangle distances;
  `spread_picks`/`dovetail_run` on a synthetic section; `text_box`; `split_for_print` for peg, key, dovetail, dowel,
  magnet and none, two planes, a bed grid, placed spots, a small part, a slanting plane, dovetails in two directions
  and a thin slab (pieces, volumes, bounds, checks, joints, connectors, labels, notes, pins), and the error cases
  (empty, bed, teeth-slant). Passing. Open: the final `simplify(SIMPLIFY)` piece cleanup (`cc-manifold` has no
  `Manifold::Simplify`), jigsaw and teeth, the assembly sheet and split files (slice MOC-003), and the split dialog UI.

## 2026-12-24 — ModelCraft 0.16.0 re-plan: slice MOC-001

- `MOC-001`: **ModelCraft print-split, slice 1/3** (`app/print-split.js` at `modelcraft-v0.16.0`): `cc_io_m3d::print_split`
  adds the option set and connector specifications (`SplitOpts` = `SPLIT_DEFAULTS`, `Connector`/`CONNECTORS`,
  `TeethShape`, `TeethDir`, `teeth_sizes`, `jigsaw_sizes`, `conn_spec`), the cut-section sampling grid
  (`plane_basis`, `section_segments`, `sample_section`, `bbox`) and the bed orientation (`orient_perm`, `parity_of`,
  `orient_for_bed` on `print3d::Mesh`). JS-oracle test `print_split` (Node v26): connector specs for all seven kinds
  plus custom options, teeth and jigsaw sizes (13 cases), plane bases, a box and a diagonal section (segment lists,
  inside masks and every sample distance), and orientation (unturned, turned with a z flip, no bed, too small).
  Passing. Open: `splitForPrint` and the `print-geom.js` helpers it needs, the connector solids and pickers, teeth and
  jigsaw, the assembly sheet and split files (slices MOC-002 and MOC-003), and the split dialog UI.

## 2026-12-26 — BimCraft 0.16.0 re-plan: slice BIM-009

- `BIM-009`: **analysis-bim 1/2 — reading the frame elements from the IFC**: new `cc_bim::analysis_bim` ports the
  reading half of the 0.16.0 `app/analysis-bim.js` (0.6 LC.4) — `read_frame_elements`: length units (SI prefixes,
  conversion factors, the unit name), cached local-placement chains, the body solid (one extrusion, through an
  unscaled mapped item or as the first operand of a boolean result, with the reference's skip reasons), every
  profile it reads (I with root fillets, U, L, T, rectangle, rectangle tube, circle, round tube, arbitrary outline
  with voids over polylines and indexed polycurves), the axis through the section's centroid, the section record
  (A, Iy, Iz, J, principal roll, the I shape the design checks read), materials by name through the element /
  type / material usage chains, and the concrete slabs and walls as plate shapes; `material_kind` and
  `rolled_i_shape` (rolled only when the name is a section-table I-shape and the four dimensions agree within 1 %).
  The frame math and section table come from `cc-detail` (`frame_model::poly_section`, `torsion_j`,
  `sections::section_rows`); the POLY torsion estimate is local. Node-oracle tests
  (`apps/bimcraft/bim/src/analysis_bim_oracle.json`: `materialKind` 14 cases, `rolledIShape` 10 cases, and
  `readFrameElements` on a millimetre model — 16 elements, 10 skips, 2 slabs, 1 wall — and a feet model; 3 new
  tests, 300 `cc-bim` lib tests pass). Open (slice 2/2): `frameOfElements`, `analysedLengths`, `analysedAxes`,
  `sectionsOfElements`, `analyseIfc`, `readAnalysis` / `writeAnalysis`, with `planPlates`, `lockAt`,
  `cleanAnalysis` and `plate-bim` for that half.

## 2026-12-25 — BimCraft 0.16.0 re-plan: slice BIM-008

- `BIM-008`: **family-ops 2/2 — save, elements, ports and CSV**: `cc_bim::family_ops` gains the writing and
  placement half of the 0.16.0 `app/family-ops.js`: `saveFamily` with `sizeChanges` (Types-tab rows removed /
  changed / added, in-use and stale-row refusals), `regenFamily`, `reshape` (an element's own shape from its
  instance parameters, else the mapped items of its size's maps) and `setFamilyDetail`; `placeFamily` /
  `placeFamilies` / `placeOne`, `retypeElements`, `resizeFamilyElements`, `setFamilySize`, `setFamilyInstance`,
  `moveFamilyElement`, `removeFamilyElements`; the connector → port writing (`elementPorts`, `writePorts`: IFC4
  nested / IFC2X3 related IfcDistributionPort with `CadCraft_Connector`, axis frames, `joinPorts`); `importSizes` /
  `sizesCsv` over new `cc_bim::family_csv` (`parseCsv`, `sizesFromCsv` with the family's own `check`,
  `sizesToCsv`). `draw::writer::W::operator` gains IfcPlacer's cached identity operator for mapped items.
  Node-oracle tests (`apps/bimcraft/bim/src/family_ops2_oracle.json`: parseCsv cases, 11 sizesFromCsv cases,
  sizesToCsv, and two operation sessions on a Node-built model with results, refusal keys, post-state families,
  elements, ports and the family file; plus a wall-hosted refusal test; 7 new tests, 297 `cc-bim` lib tests
  pass). Open: wall-hosted families with elements (the 0.16 model-openings `updateOpening` / `regenOpenings` /
  `changeOpenings` family paths are not ported; these ops refuse before writing), `placeOne`'s `hosting`
  (`family-host.js`), `pasteSizes`, and the family UI (`family-ui`, `family-editor`).

## 2026-12-25 — BimCraft 0.16.0 re-plan: slice BIM-007

- `BIM-007`: **family-ops 1/2 — reading families, sizes and whole-family ops**: new `cc_bim::family_ops` ports the
  reading and family-management half of the 0.16.0 `app/family-ops.js` (0.6 DC.114). `readFamilies` (project
  families from their IfcGroup + CadCraft_Family recipe, starter door / window kinds from pre-family elements with
  `legacy` sizes, other programs' types grouped by `guessFamily`: occurrence name before a colon, type name before
  a colon, else the numbers taken out), `guessFamily`, `openingFamilies`, `unhostedFamilies`, `readFamilyElements`
  (placement, storey, rotation, values, instance values, category, host record) and `familyFile` (recipe + sizes +
  recursive `uses`); the size ops `newSize`, `renameSize`, `removeSizes` (with `dropType`); and the whole-family
  ops `duplicateFamily`, `newFamily`, `blankRecipe`, `paperRecipe` (annotation head / tag / symbol),
  `applyCategoryKeepingHost`, `importFamily` / `importFamilies` / `importOne` / `ensureUses`, `adoptInto`,
  `importRecipeInto`, `nestedKeys`, `dependentsOf`, `importFamilies`, `removeFamily`, `freeKey`, `familyLibrary`
  and `readFamilyLibrary` (untrusted library: format / count / entry checks, `uses` de-duplication). Node-oracle
  tests (`apps/bimcraft/bim/src/family_ops_oracle.json`, generated with Node v26 from the 0.16.0 app: 10
  `blankRecipe` cases, 10 `readFamilyLibrary` cases, the house sample's reads, a Node-built model with project
  families, a paper head, placed family elements and foreign types for all three guesses plus a broken family, and
  two operation sessions with step results, refusal keys, post-state family projections and family library;
  4 new tests, 290 `cc-bim` lib tests pass). Open (slice 2/2): `saveFamily` / `sizeChanges` / `regenFamily` /
  `reshape` / `setFamilyDetail`, the element and placement ops (`placeFamily`, `placeFamilies`, `placeOne`,
  `retypeElements`, `resizeFamilyElements`, `setFamilySize`, `setFamilyInstance`, `moveFamilyElement`,
  `removeFamilyElements`), the connector → port writing (`elementPorts`, `writePorts`) and `importSizes` /
  `sizesCsv` (needs `family-csv.js`); `family-host.js` and the family UI (`family-ui`, `family-editor`) remain
  unported.

## 2026-12-25 — BimCraft 0.16.0 re-plan: slice BIM-006

- `BIM-006`: **drafting 2/2 — masks, arcs, paths, splines, pieces, patterns, transforms and upright views**: completes
  the 0.16.0 `app/drafting.js` port in `cc_bim::drafting`. Masking regions (`maskStyle`, `Edge`, `outsideSegment`,
  `outsideMasks`, MW.236); arcs / circles / bulge edges (`arcPoints`, `arcThrough`, `arcFromRadius`, `bulgeThrough`,
  `cleanBulges`, `bulgePoints`, IfcCircle / IfcTrimmedCurve, MW.562); `insul` / `repeat` paths (MW.657); splines and
  their cutting (`IfcBSplineCurveWithKnots` in IFC4 / chords in IFC2X3, `splineToPolyline`, `cutDrafting`, MW.660 /
  MW.717); pattern origin / angle (MW.706); detail pieces with stretch (`readPieces`, `savePiece`, `placePiece`,
  `explodePiece`, `setPieceLength`, `plainItems`, MW.562 lane 2); `xformDraftingIn` / `setLinePointsIn` (MW.612);
  `putDrafting` / `TAG_PSET`; the project's own `.pat` patterns (`readPatterns`, `writePatterns`, `fromPat`, `toPat`,
  `patSegments`, `patScale`, `swatchSvg`, MW.658); upright elevation / section views (`uprightPlace`, MW.689) and the
  whole `draftingItem` (placed patterns, `arcEdge`, `spline`, `mask`, project pattern lines); new modules
  `drafting_path`, `drafting_pattern`, `drafting_spline`, `drafting_pieces` and `hatch_patterns`. Node-oracle tests
  (`apps/bimcraft/bim/src/drafting2_oracle.json`: paths, splines and cutting, pattern placement, bulges, `.pat`
  parsing / clipping / SVG, pure pieces, and 6 operation sequences with read items, step results, written IFC summary,
  `draftingItem`, `outsideMasks`, `plainItems`, pieces and patterns; 2 new tests, 286 `cc-bim` lib tests pass). Open:
  `app/drafting-cut.js` (Trim / Break plan helpers) and the drafting UI (`drafting-ui`, `drafting-views-ui`,
  `drafting-break-ui`, `drafting-explode`, `hatch-patterns-ui`).

## 2026-12-24 — BimCraft 0.16.0 re-plan: slice BIM-005

- `BIM-005`: **drafting 1/2 — drafting lines and hatch regions** (0.6 DC.117): new `cc_bim::drafting` ports the
  0.6 core of `app/drafting.js`: the six `PATTERNS` / `PATTERN_KEYS`, `isViewKey`, `cleanStyle`, `scaleOf` and
  `kindOf`; `readDrafting` (IfcAnnotation ObjectType `Drafting`, `Annotation` / `GeometricCurveSet` lines and
  `Annotation2D` IfcAnnotationFillArea hatches with holes, the `CadCraft_Drafting` pset rows, order and line style);
  `addDraftingIn`, `fillStyle`, `writeShape` and `check` (a shared IfcFillAreaStyle named
  "CadCraft drafting: <pattern> x<scale>", an IfcFillAreaStyleHatching per line family at the file's angle unit, an
  IfcColourRgb for Solid, a white fill for the insulation fallback); `changeDrafting` (pattern, scale, style),
  `orderDrafting`, `moveDrafting`, `removeDrafting` and `removeDraftingInViews`; the hatching geometry (`clipSegment`,
  `hatchSegments` with the `MAX_STROKES` coarsening, concrete dots and insulation zigzags); `patternFamilies` and
  `draftingItem` (with the `plain` line families). Node-oracle tests (`apps/bimcraft/bim/src/drafting_oracle.json`:
  the pattern table, 8 clip cases, 19 hatch cases, 6 operation sequences with the written IFC summary; 2 new tests,
  284 `cc-bim` lib tests pass). Open (slice 2/2): masking regions and `outsideMasks` / `outsideSegment` (MW.236),
  arcs / circles / bulge edges (MW.562), the insul / repeat paths (MW.657), splines (MW.660), pattern placement
  (MW.706), detail pieces, cut / transform / `setLinePointsIn` (MW.717, MW.612), `putDrafting`, project `.pat`
  patterns (MW.658), upright elevation / section views (MW.689), and the drafting UI.

## 2026-12-24 — BimCraft 0.16.0 re-plan: slice BIM-004

- `BIM-004`: **family-edit 2/2 — hotspots, nested parts, the 2D symbol, sketch points and handle dragging** (0.6
  DC.114): `cc_bim::family_edit` gains the hotspots (`addHotspot` / `removeHotspot` / `setHotspot` / `dragHotspot`),
  the nested parts (`addPart` / `removePart` / `setPart`), the 2D symbol editor (`addSymbolPart` / `addHexagon` /
  `removeSymbolPart` / `duplicateSymbolPart` / `setSymbolPart` / `setSymbolArray` / `setSymbolMode` /
  `moveSymbolPoint`), the sketch points (`pointsOf` / `snap` / `cycleArc` / `movePoint` / `insertPoint` /
  `removePoint` / `setBulge`) and the handles / drag solver (`boundsOf` / `sizeHandles` / `solidHandles` /
  `inputsOf` / `solve1` / `hotspotHandles` / `dragHandle` / `fieldValue`), completing `app/family-edit.js` at 0.16.0.
  JS-oracle tests (`family_edit_oracle.json`, 669 cases over 25 families, 359 new; 4 family-edit tests, 282 `cc-bim`
  lib tests pass). Open: `family-ops` and the family UI.

## 2026-12-24 — BimCraft 0.16.0 re-plan: slice BIM-003

- `BIM-003`: **family-edit 1/2 — the family recipe editing model** (0.6 DC.114): new `cc_bim::family_edit` with
  `names` / `usesOf`, the parameter editor (`addParam` / `freeParamKey` / `removeParam` / `renameParam` / `setParam`),
  the reference-plane editor (`planeUses` / `freePlaneName` / `addPlane` / `setPlane` / `removePlane`), the solid
  editor (`addSolid` / `removeSolid` / `duplicateSolid` / `setSolid` / `setSolidArray`), the Boolean editor
  (`operands` / `addBoolean` / `removeBoolean` / `setBoolean`) and the connector editor (`addConnector` /
  `setFixture` / `removeConnector` / `setConnector`), each returning `EditResult` (`{ ok, fam, error, id, name }`)
  and read back by `readFamily` (`checked`); `cc_cad::expr::rename_in` ports `renameIn` so a rename follows through
  every expression (and never a unit after a number). JS-oracle tests (`family_edit_oracle.json`, 310 cases, 2 new
  tests; 280 `cc-bim` lib tests pass). Open: `family-edit` 2/2 (hotspots, nested parts, 2D symbol editing, sketch
  points, handles and drag solving), `family-ops` and the family UI.

## 2026-12-24 — BimCraft 0.16.0 re-plan: slice BIM-002

- `BIM-002`: **family-model 2/2 — the IFC writing half** (0.6 DC.114/DC.123): `cc_bim::family_model` gains
  `typePset` / `setTypePset`, `familyIndex` / `familyFor` / `storeFamily`, `sizeTypeFor` / `sizeRows` / `makeType` /
  `writeSizeMaps`, `bodyItems` / `solidItem` / `nodeItem` / `profileCurve` / `planeFrame` / `angleK`, `familyShape` /
  `footprint` / `planBounds` / `planeTo3`, `familyDetail` / `detailForScale`, `projectMaterial` (the project material
  library read as far as a family reads it), `readInstance` / `writeInstance`, `dropMap` / `keepBuild` /
  `forgetFamilyIndex` and `evalCtx`; `cc_bim::family_categories` completes `applyCategory` / `groupByCategory` /
  `filterByCategory` / `familyScheduleRows`; `cc_bim::family_script` gains the Lua/Python preludes, `sourceFor` and
  the starter scripts; new `cc_bim::family_starters` carries the 0.16.0 opening-types table, `starterRecipe`,
  `STARTER_KEYS` / `STARTER_FURNITURE` / `STARTER_FIXTURES`. `draw::writer::W` gains `origin` / `polyline3` /
  `clearDefs`; `cc_io_ifc::schema::Schema` gains `type_members` for the generic IFC type path. JS-oracle/writer tests
  (`family_write_oracle.json`, 4 new tests; 21 `family*` tests passing). Open: the sealed-worker script run,
  `family-edit`, `family-ops` and the family UI.

## 2026-12-24 — BimCraft 0.16.0 re-plan: slice BIM-001

- `BIM-001`: **family-model 1/2 — family recipe, readFamily and evaluateFamily** (0.6 DC.114): new `cc_bim::family_model`
  with `readFamily`, `evaluateFamily`, `cleanValue`, `newFamilyKey`, `sizeValues` / `instanceValues` / `fullValues` /
  `hasInstance` / `sizeKey` / `defaultSizeName`, `fieldAxis` / `planeNames`, `arcMid` / `arcPoints`, `polyArea` /
  `oneSide`, and the recipe / evaluation types; new `cc_bim::family_categories` (DC.123 27-row list read side:
  `isCategory` / `categoryOf` / `categoryKeyOf` / `categoryFor` / `hostingOf` / `categoryClasses` / `isPaperCategory`);
  `cc_bim::family_symbol` (`readSymbol` / `symbolExprs` / `evalSymbol` / `symbolGeometry` / `ruleOf` / `symbolCurves`,
  `FILL_KEYS`, `DETAIL_LEVELS` / `detailRank`); `cc_bim::family_script` (`parseDeclared` / `clampInput` / `stampOf`).
  JS-oracle test `family_*` (14 passing, oracle `apps/bimcraft/bim/src/family_model_oracle.json`: 35 read cases,
  38 evaluate cases, size helpers, cleanValue, keys, arcs, exprs). Open for slice 2/2: the IFC writing half
  (`typePset` / `familyIndex` / `storeFamily` / `sizeTypeFor` / `writeSizeMaps` / `bodyItems` / `familyShape` /
  `footprint` / `familyDetail` / `projectMaterial` / `readInstance` / `writeInstance`), the script preludes and
  `family-starters`; then `family-edit`, `family-ops` and the family UI.

## 2026-12-25 — 0.16.0 re-plan: CivilCraft measure-tools (CIV-011)

- `CIV-011` (CivilCraft `measure-tools`, slice 1/1): **measure-tools.js 0.12 SU.2032 ported** in new
  `cc_civil::measure_tools`: the two-point 3D measure (`two_point`: horizontal and slope distance, dx / dy / dz,
  grade %, ratio H:1 with Infinity when flat, direction; `ratio_text`, `grade_text`, `two_point_text`), the lines a
  station can be measured along (`linear_elements`: alignments with their solved `Alignment`, feature lines
  flattened through `featureline::flatten_feature`, breaklines, pads, parcels, masses, section lines;
  `find_element`), station / offset / elevation along any line (`station_offset` with the polyline fallback and an
  alignment's own stations, `nearest_element`), the untrusted label cleaner (`clean_labels` for soe / point /
  slope / bearing / curve: finite coordinates under 1e10, show flags, dec 0-4, mm 1-6, the kind's geometry,
  cleaned refs and piece numbers, names with controls to spaces trimmed to 80, valid ids or `lb0`, duplicate ids
  dropped, the 5000 cap applied before the filter), the straight and circular pieces of a line for picking and
  live labels (`segment_of` over alignments' line elements and the raw point lists with bulges skipped,
  `straight_pieces`, `nearest_piece`, `curve_of` over alignment arcs and `featureline::arc_of` bulges,
  `curve_pieces`, `nearest_curve`), and the label text and plan items (`label_curve`, `label_segment`,
  `label_station` live or as placed, `label_lines` in ft / m and dms / deg / gon / rad, `label_items` on
  `C-ANNO-LABL`: crosses, the downhill slope arrow, oriented bearing text and stacked field blocks with `flip`,
  per paper mm and `mmPerUnit`). The survey-tools.js subset the module imports is new in
  `cc_civil::survey_tools`: `direction_text`, `azimuth_of`, `angle_format`, `angle_text`, `line_label_text`,
  `line_placement`, `curve_facts`, `curve_lines`, `line_lines`, `stack_placement`, `clean_fields`,
  `LINE_FIELDS`, `CURVE_FIELDS`, `DEFAULT_CURVE_FIELDS`. Tests: `apps/civilcraft/civil/tests/measure_tools.rs`
  (13 tests) against `tests/fixtures/measure_tools/scenario.json` + `oracle.json`, generated from the 0.16.0 JS
  module run under Node (twoPoint 12, ratioGrade / twoPointText 7 / 8, linearElements 5, findElement 16,
  stationOffset 34, nearestElement 11, cleanLabels 6, segmentOf 43, straightPieces 3, nearestPiece 9, curveOf 20,
  curvePieces 3, nearestCurve 11, labelStation 11, labelLines 91, labelItems 6), plus independent known answers:
  the 3-4-12 triangle, flat / vertical / no-z measures, the decimal texts, a square and open line's station /
  offset, an alignment's stations, label id / cleaning rules, point / soe / slope / bearing / curve text, the
  downhill arrow and text stack of the plan items, and the survey-tools helpers. Open: the rest of survey-tools.js
  (`inverse`, `fitLine`, `fitCircle`, `arcAlignment`, `PRESETS`), measure-tools-ui.js / the label dialogs (egui),
  and the `state.labels` project-model / `cadcraft-cli civil` script-op wiring; the Rust API is the entry point.

## 2026-12-25 — 0.16.0 re-plan: CivilCraft river-structures (CIV-010)

- `CIV-010` (CivilCraft `river-structures`, slice 1/1): **river-structures.js 0.8 SU.957 ported** in new
  `cc_civil::river_structures`: culverts, bridges and junctions in the 1D steady river model, reusing
  `cc_civil::river` (structures data model, `ordered`, `flow_at`, `n_zones_for`, `unit_const`) and
  `cc_civil::river_solve` (`geometry`, `hydraulics`, `critical_ws`, `brent`, `solve_profile`). Defaults:
  `struct_defaults` (`STRUCT_DEFAULTS` for m and ft: culvert shape / rise / span / barrels / length / n / ke / cd /
  cw / roadCw / roadLength, bridge cd / cw / cc / ce / deckWidth). Culvert: `culvert_headwater` ports
  `culvertHeadwater` — the box / circle barrel geometry (flow area and top width at depth y, full-barrel hydraulic
  radius), critical depth from `Q²T = gA³` (capped at the rise, `brent`), inlet control as the weir / orifice blend
  `(1 − φ)·(Q/(Cw·B))^(2/3) + φ·(Q²/(Cd²·A²·2g) + D/2)` with φ clamped from `(HW/D − 1)/0.5`, outlet control
  `(1 + Ke + Kf)·V²/2g + max(tw, (dc + D)/2) − L·S0` with `Kf = 2g·n²·L/(k²·R^(4/3))`, the larger as the control,
  the road's weir share `Q = Cr·Lr·(HW − crest)^1.5` bisected with the barrels' flow so both sum to Q, and the
  flags overtop / submerged / fast (`CulvertHeadwater`). Bridge: `opening_section` (`openingSection`: the
  downstream section clipped to the abutments, endpoints interpolated, banks clamped, piers as ineffective areas
  with null triggers, n zones shifted and clipped, id `-bridge`, levees and fixed α cleared) and `bridge_upstream`
  (`bridgeUpstream`: energy through the opening with the tailwater's expansion `ce` and reach length `rsB − rsD`,
  critical depth and `choked` when the opening cannot pass Q at the tailwater, then up to the upstream section with
  the contraction `cc` and `rsU − rsB`, then above the low chord the pressure flow
  `Cd·An·√(2g(EGL − (zb + Z/2)))` or drowned `Cd·An·√(2g(EGL − WSd))` plus the deck's weir flow
  `Cw·L·(EGL − deck)^1.5`, with the upstream surface never lower than the energy answer, modes low / pressure /
  weir and flags choked / noconv / pressure / overtop, `openingArea` at `min(WS, lowChord)`). A model with
  structures: `solve_structures` (`solveStructures`: structures sorted by rs, `between` placement, one reach per
  segment between cuts, a subcritical `solve_profile` per reach, the structure's headwater as the next reach's `ws`
  boundary — `invUp + hw` for a culvert, `wsU` for a bridge — rows concatenated, flags counted, structure records
  with q / tw / hwWse / control / qCulvert / qRoad / v / dc / flags) and the issue codes structsub, structplace,
  structreach. Junctions: `solve_network` (`solveNetwork`: reaches as a map, joinmissing / oneoutlet / joincycle
  checks, flows summed up the tree with `changes` cleared on a reach that others join, the head water surface of
  the downstream reach as the downstream boundary of each reach that joins it, junctions with into / ups / profiles
  { name, q, wse, parts }, the structure branch returning `structures` on each profile) and `network_of`
  (`networkOf`: the `joinsTo` tree group in set insertion order, its reaches and `profilecount` issues, None when
  the river is alone or unknown). Tests: `apps/civilcraft/civil/tests/river_structures.rs` (13 tests) against
  `tests/fixtures/river_structures/scenario.json` + `oracle.json`, generated from the 0.16.0 JS module run under
  Node: structDefaults (3: m, ft, default), culvertHeadwater (15: box / circle, barrels, inlet and outlet control,
  road overtopping, submerged, fast, ft), openingSection (8: abutments inside / outside the section, piers in and
  out, n zones, banks, levees / alpha cleared), bridgeUpstream (14: low, pressure drained and drowned, weir,
  choked, finite and default weir length, piers, ft), solveStructures (18: culvert and bridge, both kinds sorted,
  flow changes, super / mixed regime issue, no structures, placement and reach issues, ft, no profiles) and
  solveNetwork / networkOf (8 / 9: Y junction, chain, multi-profile, structures, changes, two outlets, missing
  join, cycle; groups from root / mid / leaf / reordered / isolated / missing / profile mismatch), plus
  independent known answers: the culvert inlet / outlet formulas, flow split and flags by hand, box and circular
  critical depth against `Q²T = gA³`, the opening's clipping and interpolation, the bridge's pressure / weir flow
  formulas, choked critical depth and low-flow energy closure, the carried-up water surface and row counts through
  structures, and the network's added flows / cleared changes / issue codes. Open: `river-extent`, `river-report`,
  `river-ui` / `river-section-ui` / `river-struct-ui`, `river-unsteady` and `problems-river`; the river cluster is
  not wired into the project state or `cadcraft-cli civil` script ops yet (the Rust API is the entry point).

## 2026-12-25 — 0.16.0 re-plan: CivilCraft river-solve (CIV-012)

- `CIV-012` (CivilCraft `river-solve`, slice 1/1): **river-solve.js 0.8 SU.957 ported** in new
  `cc_civil::river_solve`: steady 1D water surface profiles by the standard step method. Section geometry
  (`geometry`: banks, n zones and ineffective areas inserted as element boundaries, the elements' n and LOB /
  channel / ROB region, each point piece bound to its element with a vertical wall assigned to the piece whose bed
  it bounds); hydraulics (`hydraulics`: A, P, T per element, `M1`, end walls above the section ends flagged
  `walls` unless cut, overbank conveyance at each n change and one composite-n channel
  `(ΣPi·ni^1.5 / P)^(2/3)`, `K = Σ (k/n)·A·R^(2/3)`, α from the conveyance split or the fixed section α);
  `brent` (bracket root finder, `{ x, ok, iter }`), the golden-section minimiser behind `critical_ws`
  (specific-energy minimum: 200-point scan, walls by doubling, golden section), and `normal_ws` (Manning normal
  depth, None for a non-positive slope). The standard step: `solve_profile` / `solve` run the `sub` (upstream
  from the downstream boundary), `super` (downstream from the upstream boundary) and `mixed` (both runs, the
  larger specific force kept, `jump` between super and sub) regimes with discharge-weighted reach lengths,
  average-conveyance friction slope, contraction / expansion coefficients, flow changes, `ws` / `critical` /
  `normal` boundaries, rows with every JS field, flag counts and all six flag codes (critical, walls, froude,
  kratio, noconv, jump) and the eight blocking issue codes (nomodel, fewsections, noprofile, samers, banks,
  nodown, noup, reach). Tests: `apps/civilcraft/civil/tests/river_solve.rs` (9 tests) against
  `tests/fixtures/river_solve/scenario.json` + `oracle.json`, generated from the 0.16.0 JS module run under Node:
  geometry (9 sections), hydraulics (48 cases, m and ft), Brent (9 cases), critical / normal depth (37 / 41),
  solve (14 models: subcritical with changes and normal / critical / low boundaries, supercritical, mixed jump,
  ineffective areas and levees, ft, fixed α, blocking), `solveProfile` (6), plus independent known answers
  (rectangular critical depth, Manning normal depth by hand, energy balance closure, mixed jump, supercritical
  Froude > 1). Open: `river-extent`, `river-report`, the river UI modules,
  `river-unsteady` and `problems-river`; no project-state or `cadcraft-cli civil` wiring yet.

## 2026-12-25 — 0.16.0 re-plan: CivilCraft river model (CIV-017)

- `CIV-017` (CivilCraft `river`, slice 1/1): **river.js 0.8 SU.957 ported** in new `cc_civil::river`: the data model of
  the 1D river cluster. `UNIT_CONST` (`unit_const`: m `{1, 9.80665}`, ft `{1.486, 32.174}`), `RIVER_DEFAULTS`
  (`river_defaults`), the caps (`MAX_SECTIONS` 500, `MAX_POINTS` 1000, `MAX_PROFILES` 20, `MAX_CHANGES` 100,
  `BOUNDARY_TYPES`), and typed records for a river (`River`, `Section`, `NZ`, `Zone`, `Ineff`, `Levee` / `Levees`,
  `Reach`, `Profile`, `Change`, `Boundary`, `Settings`, `Culvert`, `Bridge`, `Pier`, `Structure`, `Issue`,
  `RiverStation`). Clean-up of untrusted project data: `clean_river` (units, centreline, sections with non-decreasing
  offsets, bank clamp / fallback, n zones filtered and sorted / default three zones, reach lengths, cc / ce / alpha
  ranges, strict `gaps`, ineffective areas clipped to the section and filtered, levees at the section ends, duplicate
  ids, profiles with changes and boundaries, settings, `joinsTo`, structures; every list capped), `clean_structures`
  (culverts: box / circle, span / rise, `barrels | 0 || 1` clamped 1..20, n / ke / cd / cw / road crest / road length /
  road cw with m / ft defaults; bridges: abutment / low chord / deck top checks, piers, cd / cw / cc / ce / weir
  length; duplicate and default ids, including the seen ids of dropped structures) and `new_river`. Plan queries:
  `river_station` (rs from the downstream end, off right positive), `section_from_line` (crossing, reversal to left
  to right looking downstream, cut, longest run, banks ± bank around the thalweg, n zones, `gaps`, rounded offsets)
  and `sections_along` (square cut lines every spacing plus both ends, max 500, ids). Model queries: `ordered`,
  `set_reach_lengths` (channel = rs difference, overbanks = the plan distance between overbank midpoints when the cut
  lines are there), `flow_at`, `n_zones_for`, `ineffective_of` (own areas plus levee cut-off ground) and `check` (all
  12 codes: nomodel, fewsections, noprofile, samers, banks, emptychannel, gaps, levee, ineffchannel, reach, nodown,
  noup). Tests: `apps/civilcraft/civil/tests/river.rs` (6 oracle tests) against `tests/fixtures/river/scenario.json`
  and `oracle.json`, generated from the 0.16.0 JS module run under Node over TINs built with the
  `cc_civil::tin::Surface` grid / elevation semantics: cleanRiver cases (defaults, full model with structures, hostile
  input, array / null inputs, list caps, joinsTo), cleanStructures (m and ft, barrels, invalid entries, duplicate and
  seen ids), newRiver, riverStation, sectionFromLine / sectionsAlong over the valley TIN and a two-patch TIN (gaps),
  ordered, setReachLengths (with lines, without, mixed, short / missing lines), flowAt, nZonesFor, ineffectiveOf and
  check. Open: `river-solve` (standard-step solver, CIV-012), `river-extent`, `river-report`, `river-ui` /
  `river-section-ui` / `river-struct-ui`, `river-unsteady` and `problems-river` are their own slices; no
  `cadcraft-cli civil` script ops yet (the Rust API is the entry point).

## 2026-12-25 — 0.16.0 re-plan: CivilCraft IFC corridor writer (CIV-009)

- `CIV-009` (CivilCraft `ifc-civil-corridors`, slice 1/1): **ifc-civil-corridors.js 0.7.1 71.24 / 71.26 B / 0.13 PERF.79
  ported** in new `cc_civil::ifc_civil_corridors`: `write_ifc_corridors(ctx, model)` — the whole per-feature writer as
  one function, through the `CivilIfcCtx` writer context trait (the closures `writeCivilIfc` hands it): surfaces
  (existing ground `eg`, graded `fg`, extra TINs; typed meshes and legacy `pts`/`faces`, empty ones skipped; `TERRAIN`
  `IfcGeographicElement` with `CadCraft_Surface`), roads (`IfcRoad` > `IfcRoadPart` CARRIAGEWAY / SHOULDER / ROADSIDE /
  SIDEWALK in 4.3, or one `IfcGroup` in IFC4 / 2x3; `Pset_RoadDesignCriteriaCommon` with the design speed in m/s,
  `CadCraft_Corridor`; the `PART` table: lane / shoulder / gutter / curb / planting strip / sidewalk as
  `IfcPavement` / `IfcKerb` / `IfcGeographicElement` with `Qto_PavementBaseQuantities` / `Qto_KerbBaseQuantities` and
  `CadCraft_CorridorPart`; the `COURSE` table: `IfcCourse` solids per part with `Qto_CourseBaseQuantities`,
  `CadCraft_Course`, `IfcRelAssociatesMaterial` + the shared `IfcMaterial` cache and the part's
  `IfcMaterialLayerSet` top down, one code per set), railways (`IfcRailway` > TRACK / SUBSTRUCTURE with
  `Pset_RailwayTrackStructurePart` and `CadCraft_Track`, or `IfcGroup`; rails `IfcRail` RAIL with
  `Qto_RailBaseQuantities` length and weight and `CadCraft_Rail`; sleepers `IfcTrackElement` SLEEPER with one shared
  `IfcRepresentationMap` box in `sleeperMaps` (dimensions key), each sleeper an `IfcMappedItem` over the section
  across / slope / local origin axes, `Qto_SleeperBaseQuantities` and `CadCraft_Sleepers`; ballast `IfcCourse`
  BALLASTBED and sub-ballast USERDEFINED with the track quantities), pads (graded `TERRAIN` top with `CadCraft_Pad`,
  the retaining walls `IfcWall` RETAININGWALL with `Qto_WallBaseQuantities` and `CadCraft_RetainingWall`), the
  earthworks helper (`cut` / `fill`: `IfcEarthworksCut` / `IfcEarthworksFill`, `Qto_EarthworksCutBaseQuantities` /
  `FillBaseQuantities`, `CadCraft_Earthworks` with the grid-method `VolumeMethod`; in 4.3 a cut voids the existing
  ground through `IfcRelVoidsElement`, needs it, and is never contained), the alignment reference and
  `IfcRelPositions`, and the `counts` fields it bumps. The Part 21 token helpers it needs are ported here too
  (`step_string`, `step_list`, `real` = `R`, `enum_tok` = `E`). Tests:
  `apps/civilcraft/civil/tests/ifc_civil_corridors.rs` (3 oracle tests + 4 unit tests) against
  `tests/fixtures/ifc_civil_corridors/oracle.json`, generated from the 0.16.0 JS `writeIfcCorridors` run under Node
  with a recording writer context over the same `model` JSON (IFC4X3, IFC4, IFC4X3 without existing ground): every
  root / `w.ent` class, tag and attribute, every pset / qto row, element spec, body mesh, shape, place, containment
  write, `isCut`, the containment map, the site children and the final counts match. Open: the writer context itself —
  the `ifc-civil` slice: the schema-aware STEP writer (`ifc/writer.js`, `ifc/schema.js` tables: attribute order,
  derived `*`, required-attribute checks, USERDEFINED fallback), `writeCivilIfc` (`ifc-civil.js`), `element` /
  `body` / `shape` / `place` / `pset` / `qto` / `root`, and `designProps` / `alOut` / `MPS` from `ifc/align-write.js`;
  `ifc-civil-site` and `ifc-civil-networks` writers are their own slices.

## 2026-12-25 — 0.16.0 re-plan: CivilCraft 3D site landscape (CIV-008)

- `CIV-008` (CivilCraft `site3d-landscape`, slice 1/1): **the self-contained part of site3d-landscape.js (0.7.1 71.19,
  0.7.1 71.22, 0.7.1 71.26, 0.8 LA.7, 0.10.1 #1977, 0.12 SU.1937c) ported** in new
  `cc_civil::site3d_landscape`: `MAX_PLANTS_3D` (100000), `LANDSCAPE_COLORS` (17 physical colours), `Palette` /
  `rgb_of` (`parseInt(…, 16) || 0`), the `Builder` / `LandscapeMesh` mesh builder (`meshBuilder()` semantics: f64 sums
  until `done()`, f32 positions / normals / colours, owners and `tri_owner`), `road_mesh` (corridor sections from
  `det` codes or the plain `[CL, EOP, SH, DL]` assembly: lanes / EOP asphalt, shoulders, FL / TOC / BOC / BC concrete,
  STRIP, WALK, DL left to the ground; road-mouth openings as asphalt; standing curb faces; tie zones of two tied
  sections skipped; junction `cornerFill` fans), `hard_mesh` (paving slabs with their falls, paths as strips, ramps
  from `offset_line` and `ramp_profile` with landings and the ground callback, `el` prism / prisms bodies for walls,
  kerbs and steps), `ramp_profile` / `RampLay` (`breaks`, `z_at` with the level landings between sloped runs),
  `wall_mesh` (closed and open retaining walls, pads' and platforms'), the process-global `proto` cache and
  `proto_shape` (sphere, dome, cone, cyl and the cone-like fallback), `own_proto` and `normalize_model` (from
  landscape/symbols.js: flat-shaded unit-box model, 50 000-triangle cap), `plant_parts` (palm / conifer / columnar /
  upright / round trees, grass, climber, perennial, shrub / hedge / groundcover, simple and own models),
  `plant_instances` (FNV-1a over UTF-16 seeds for the size / colour variation, one set per shape, owner
  de-duplication, `max` / `groundZ`, the `count` / `cut` fields), `expand_instances` (the instances as triangles with
  the quaternion `rot` of railway sleepers; `scene.exag || 1`) and `pick_instances` (slab box test, nearest, t clamped
  at 0). Tests: `apps/civilcraft/civil/tests/site3d_landscape.rs` (9 tests) against
  `tests/fixtures/site3d_landscape/oracle.json` from the 0.16.0 JS module under Node. Open: `landscapeInput` (needs
  landscape/planting.js `placed` / `speciesIndex` / `unitM`, plants.js `sizeOf` / `displayName`, hardscape.js
  `pavingSurface` / `pathStrip` / `rampLayout` / `hardElements`, and the project's `state.landscape`, which the Rust
  project model does not keep yet); the `site3d.rs` wiring (`SiteInput` with corridor sections and landscape,
  `Scene.instances`, road / hardscape / wall meshes, `pickSite`'s plant branch, plant boxes in `bboxOf`,
  `DEFAULT_COLORS` merging `LANDSCAPE_COLORS`) is the site3d slice; `site3d-rail`'s `boxProto` is not ported.

## 2026-12-24 — 0.16.0 re-plan: CivilCraft IFC export model gatherer (CIV-006)

- `CIV-006` (CivilCraft `ifc-civil-model`, slice 1/1): **ifc-civil-model.js 0.7.1 71.24 ported** in new
  `cc_civil::ifc_civil_model`: `mesh_of` / `mesh_area` / `mesh_surface` (welded vertices, quad split, outward
  orientation, the typed-array surface form), `TRANSITION_KINDS` / `transition_types`, `horizontal_segments` (line,
  circular arc, clothoid / cubic / bloss / helmert / sinehalf / sine, the compound `cs` spiral, signed radii),
  `vertical_segments` (grades and parabolic arcs split at PVI grade breaks, clipped to the alignment), `part_of`,
  `rail_outline`, `track_solids` (rails, sleepers, ballast, sub-ballast, quantities, base), `corridor_of` (parts
  meshes, cut / fill daylight, volumes, lanes / lane run, assembly text, design, `course_solids` closed meshes with
  outward faces, facility / track), `pad_of` with `wall_meshes` (triangulated top, cut / fill slopes, retaining
  walls as closed solids), and `civil_ifc_model` / `model_empty`: alignments with PIs / PVIs, polyline, superelevation
  transition stations, design and cant plan; corridors graded into the existing ground with their volumes and
  superEvents; EG / FG / extra-TIN surfaces; pads; the network with `typeOf` / `structGeom` (structure types,
  predefined MANHOLE / SUMP / INSPECTIONCHAMBER / USERDEFINED, pipe slope / cover / diaText); parcels (curves as
  short chords, exact area); masses (`z0` from the ground); water mains (`water-objects::layout`) and utilities
  (`utilnet::ifc_model`) when the state holds them. Tests: `apps/civilcraft/civil/tests/ifc_civil_model.rs` (4 tests)
  against `tests/fixtures/ifc_civil_model/oracle.json` and `rail_oracle.json` from the 0.16.0 JS module under Node.
  Open: Landscape (plants / hardscape / freeform) and fences are not in the Rust project model; the no-EG stand-in
  corridor is not ported; the Rust corridor builder does not yet emit `info.rail`; the shared `superelev` predates the
  0.16 spiral stations (the gatherer's plain-arc `superEvents` match the oracle); the IFC writer is the later
  `ifc-civil` / `ifc-civil-corridors` / `ifc-native` slices.

## 2026-12-24 — 0.16.0 re-plan: CivilCraft erosion and sediment control (CIV-007)

- `CIV-007` (CivilCraft `erosion`, slice 1/1): **erosion.js 0.14 MW.139 completed** in new `cc_civil::erosion`:
  `PHASES`, `TYPES`, `patterns` (`PATTERNS` for line / point / area), `MAX_MEASURES` (5000), `MAX_KINDS` (100),
  `MAX_PTS` (2000), `NUM` (2) and the 13 built-in `kinds` (`KINDS`: silt fence, fibre roll, diversion berm, limit
  of disturbance, inlet protection, stabilised entrance, check dam, sediment trap, concrete washout, erosion
  matting, seeding, mulch, stockpile — colours, ACI numbers, patterns, the letters and long-box flags);
  `clean_erosion` (untrusted records: kind / geom shape, point cap, ±1e9 coordinates, controls, 80 / 400 text
  limits, phase, on, angle), `clean_erosion_kind`, `clean_erosion_place`; `kinds_of`, `kind_by_id`, `kind_name`,
  `kind_tag`, `layer_of` (EC-<KIND> with the own-name collisions and non-printable fallback), `aci_of`; the geometry
  `plan_length`, `plan_area`, `resolve_geom` (drawn points / point, feature line with arcs and its own 3D length and
  curved area, parcel, pad, alignment polyline by `cc_civil::alignment`), `draped_length` (ground drape every 0.25 m
  or 1 ft, any sample off the surface → None); `measure_erosion` (own 3D length `line`, draped `ground` or `plan`,
  plan / own area, the `gone` / `open` problems, closed limit of disturbance area); `erosion_schedule` (rows by
  phase and kind, mixed basis, problems, disturbed total, per-measure items); `schedule_rows`, `disturbed_text`,
  `schedule_csv` (formula guarded); the plan and schedule drawings (`line_pattern` solid / dash / ticks / circles /
  thick / longdash with lettering and thinning, `point_symbol` circle / box and the long entrance, `area_fill` dots
  / dashes / lines / cross with thinning, `draw_measure`, `erosion_items` with the phase filter, `legend_items`,
  `schedule_items`); a `Words` helper over the 0.14.0 `ec.*` language keys (no new keys are needed). The project
  file keeps `erosion`, `erosionKinds` and `erosionPlace` (`to_json` only when used; `from_json` cleans, de-dupes
  ids as `ec<n>` / `ek<n>` from `seq`, and bumps `seq` past them), and `Project` gains `erosion_schedule`,
  `erosion_measure` and `erosion_items` over `groundOf(project)` (the proposed surface else the existing ground);
  `featureline::flatten_bulged` exposes the arc-aware flatten for a state line. Tests:
  `apps/civilcraft/civil/tests/erosion.rs` (7 tests) against `tests/fixtures/erosion/oracle.json` generated from
  the 0.16.0 JS module run under Node: the constants / kinds and every cleaner, `kindsOf` / `kindById` / kind name,
  tag, layer and ACI; plan length / area, draped length, `resolveGeom` for drawn, feature (straight, closed, arcs),
  parcel, pad and alignment lines; the measures (own 3D, ground, plan, no surface, metric, area, open / gone, limit
  of disturbance, the circle from two arcs); 12 schedule states (site, off, limit of disturbance on a parcel, open
  and closed, gone / open problems, curves, own kinds, alignment, metric, pad, no surface) with rows, disturbed
  text and CSV; the plan items for every pattern, the huge-area and very-long-line thinning bounds, legends and
  schedule tables; and the project file round trip (measures, kinds, places, a repeated id, an older file without
  the keys). Open: `erosion-ui.js` (the Erosion control panel and drawing / placing tools) stays replaced by egui;
  no new `cadcraft-cli civil` script ops.

## 2026-12-24 — 0.16.0 re-plan: CivilCraft parcels (CIV-004)

- `CIV-004` (CivilCraft `parcels`, slice 1/1): **parcels.js 0.16.0 completed** in `cc_civil::parcels`: the right of
  way along a built alignment (`rightOfWay`: straight courses, circular curves of R − width inside and R + width
  outside, spiral chords within `tol` by recursive splitting, mitred angle points, square ends, the `alignment` /
  `width` / `tol` / `range` / `empty` / `radius` / `kink` / `tight` / `corners` / `cross` refusals with their
  fields); `signedParcelArea` and `flattenOutline`; the lot-number model (`splitNumber`, `lotLabel`, `prefixInUse`,
  `namesAfter`, `nextNames`, `renumberPlan` with `list` / `lr` / `line` order, ids and step); corner and side
  editing (`addCorner`, `removeCorner`, `removeSide`, `nearestSide`, `nearestCorner`, the edge cut / split / tidy
  helpers and the crossing / direction soundness check); joined parcels (`joinParcels` / `joinRings`, `takeApart`,
  `memberLines`, `cleanMembers`, `reverseRing`) with the member, style and element-style fields in `cleanParcel`; and
  `parcelLabels` widened for a joined parcel (the count label, the dashed inner lines and the member names). The
  parcel clean-up keeps the `style` (lot / row / ease / open / psN), `es` and `existing` keys the JS reads, and
  joined parcels survive a save and a read. `i18n` layers `assets/lang/civilcraft/0.16.0/` (the 1,163 keys the
  0.16.0 English and es-MX catalogs add to or change from 0.14.0's, `pc.joined.count` among them) over 0.14.0 and
  0.5. Tests: `apps/civilcraft/civil/tests/parcels.rs` (4 tests) against `tests/fixtures/parcels/oracle.json`
  generated from the 0.16.0 JS modules run under Node (18 rightOfWay cases over straight, reverse-curve and spiral
  alignments, an angle point and a crossing loop; lot numbers and renumbering; corner / side edits, nearest
  queries, flattenOutline and signed area; joined parcels, member lines, labels and clean-up). Open: `parcels-ui.js`
  (the Parcels panel and edit / join dialogs) stays replaced by egui; no new `cadcraft-cli civil` script ops.

## 2026-12-24 — 0.16.0 re-plan: CivilCraft geotechnical suite (CIV-003)

- `CIV-003` (CivilCraft `geotech`, slice 1/1): **geotechnical suite (0.8 EG.9)** in new `cc_civil::geotech`, the
  Rust form of geotech.js with the JS object shapes kept as JSON values: `SOILS` / `soilInfo` / `typicalSoil` (the
  `su` placeholders included); `cleanBoring` (hostile-input rules, layer gap / overlap closure, 80-layer cap,
  kind boring / pit / probe, pit length and width, 2,000-reading cap, sorted readings and depth, `pointKind`,
  `boringRows`); `sptCorrect` (N60, CN ≤ 1.7, (N1)60); the log drawings (`boringSvg`: boring, trial pit and probe
  graphics with `data-kind` / `data-pit-wall` / `data-reading`, labels and units); `projectToLine`,
  `sectionProfile` (unit order by first appearance, pinch-out half way, probes as ticks, `geo.profile.none`),
  `stackAt`, `profileSvg` (`data-probe-tick`); `investigationPlanSvg` (outline, three symbols, north arrow, scale
  bar, legend); `mirrorGeom`, `faceRight`, `bishop` (Bishop simplified with `mα` iteration and the ordinary method
  of slices; water table / `ru`, surcharge, `cu` run as `c = cu`, `φ = 0`, `kh`; `geo.slope.nocut` / `floor` /
  `ma` / `nodrive` and the mirrored circle), `searchSlip` (centre grid × radius fan with the corner radii, four
  refinement rounds, `entry`, `tried`, `grid`, `floor`, `geo.slope.nocircle`), `slopeSvg`, `FS_TARGETS`;
  `influenceCorner`, `stressRect`, `stress2to1`, `elasticCorner`, `elasticCentre`; `settlement` (sub-layers of at
  most `step`, Boussinesq / 2:1, water table and effective stress, NC / OC / straddling `sigmaC`, the strain
  method), `degreeOfConsolidation`, `timeFactor`, `timeFor`, `timeCurve`, `secondary`, `checkSettlement`,
  `checkSlope`. Tests: `apps/civilcraft/civil/tests/geotech.rs` (7 tests) against
  `tests/fixtures/geotech/oracle.json` generated from the 0.16.0 JS module under Node — exact JSON for the soils,
  cleaned borings, rows, profile, stacks and checks, exact SVG strings for the boring / pit / probe logs, the
  profile, the plan and the slope drawing, tolerance comparisons for settlement and slope numbers, and the
  reference's published checks (Taylor 60° / 75° / 90° toe circles, the quarter-circle vertical cut, the infinite
  slope, water / surcharge / `ru` / `kh`, the weak seam, the critical-circle `tried` / grid). Open: `geo-run.js`
  and `geo-ui.js` (the Soils window) are other 0.16.0 modules; no `cadcraft-cli civil` script op is registered for
  geotech yet (the Rust API is the entry point).

## 2026-12-24 — 0.16.0 re-plan: CivilCraft LandXML alignment precision (CIV-001)

- `CIV-001` (CivilCraft `landxml`, slice 1/2): **alignment coordinate-geometry rounding fit** (landxml.js
  `coordGeomMeasure` / `coordGeomStep` / `writtenCoordGeomMeasure`, `coordGeomJoins`, `coordGeomBound`,
  `coordGeomDeclarationsAgree`, `coordGeomTotalReachesEndpoints`, `standaloneCurveIndex`, `coordGeomResidual`,
  `refineCoordGeom`, `refineSourceCells`, `solveCoordGeomFit`, `coordGeomFits`, `readCoordGeom` and
  `fitRoundedCoordGeom` for Line / Curve elements) in `cc_io_civil::landxml_geom`, with the reader's
  `lx.al.precision` / `lx.al.gap` / `lx.al.joinFit` / `lx.al.rounded` / `lx.al.adjusted` / `lx.al.spitype` notes and
  the file's `angularUnit` and linear unit; the writer prints alignment values to 10 decimals and writes the design
  anchors. JS-oracle test `apps/civilcraft/io-civil/tests/landxml_geom.rs` (8 tests, expected values from the 0.16.0
  JS module under Node; two rounded fixtures). Open for `CIV-002` (slice 2/2): Spiral elements and their read /
  write, cant (`csSpirals`, `cantXml`, `SPI_TYPES`), and `PlanFeatures` write / read.

## 2026-12-24 — 0.16.0 re-plan: CivilCraft LandXML spirals, cant, PlanFeatures and CircCurve (CIV-002)

- `CIV-002` (CivilCraft `landxml`, slice 2/2): **spirals, cant, PlanFeatures and `CircCurve`** in
  `cc_civil::alignment` (alignment.js's transition model: `clothoid`, `transitionAt` / `transitionLength` /
  `cubicParamFor` / `spiralConstants` / `transitionShape` for clothoid, cubic parabola, bloss, helmert, sinehalf
  and sine; `Element::Spiral` in / out / cs, `spiralAt`, spiral `stationOffset`, `polyline` / `keyStations` TS-SC-
  CS-ST, PI `ls1` / `ls2` / `ls` / `lsc` / `tr`, curve records, the compound block), `cc_civil::profile` (true
  circular vertical curve: `R` on a PVI, circle elevation / grade), `cc_io_civil::landxml_geom` (Spiral elements in
  `readCoordGeom` / `coordGeomFits` / `coordGeomResidual`, `SPI_READ`, `ls1` / `ls2` fit variables and cubic
  lengths) and `cc_io_civil::landxml` (writer: Spiral elements via `csSpirals`, `<Cant>` via `cantXml`, PlanFeatures
  via `arcGeom`, `CircCurve`; reader: Spiral alignments without `lx.al.spirals`, pis' `ls1` / `ls2` / `tr` / `cant`,
  the alignment `cant`, `CircCurve`'s `R` without `lx.vc.other`, and `out.features` with its `lx.fl.*` notes;
  `scaleImport` scales features and spiral lengths). Tests:
  `apps/civilcraft/civil/tests/alignment_spiral.rs` (3 tests) and
  `apps/civilcraft/io-civil/tests/landxml_spiral.rs` (5 tests), expected values from the 0.16.0 JS modules under
  Node; fixtures `spiral_cant_features.xml` and `cant_spiral.xml`. Open: `WAlignment`'s `a.profiles` list (the JS
  writer's every-profile loop).

## 2026-12-25 — DetailCraft 0.16.0 re-plan: slice DET-022

- `DET-022`: **DetailCraft's model additions and remaining model work** (`cc_detail::model`, the port of the rest of `model.js`; 0.16.0 re-plan): `modelFromImport` (a part an add-on importer read — members end to end along x a metre apart, a custom `fallback` profile registered when the catalogue does not know the profile, a plate with its true contour given its outline's box and plate name with the holes shifted onto the steel, holes on a face the profile does not have counted and refused, copes added, notes that said a contour was lost dropped for the parts whose contour came in — returning the model, `dropped`, the notes and the `losses` by reason; `importLossCode` and `importLossText` with the 0.14 catalogue's words), the `readModel` cleaning of the 0.14/0.16 records (a plate's edge preparations `cleanMemberPreps` — one per edge with ids `g<n>`; a hole's `cone` kept only when wider than the hole; the member `panel`, `gen` (kept while the plant id it names is in the file) and `noLift` fields; generator stair records through `stair::clean_stair_value` (the steel stair generator's `clean`); plant steel records (`plant`, with their `detached` keys and phases in `withUsedPhases`); `state.corbels` through `cleanCorbels`; `state.weldQc` through `cleanWeldQc`; `state.spotWelds` through `cleanSpot`; and the JS order of the optional state fields `plant`, `rc`, `connTemplates`, `foundation`, `corbels`, `supply`, `weldQc`, `spotWelds`), and the model's edit methods (`addPrep`/`removePrep`/`setHoleCone` for edge preparations and cone holes with the plate/prep/cone checks; `setWeldClass`/`setWeldOverride`/`setWeldOverrides`/`setWeldTreatments`/`addSpotWelds`/`removeSpotWelds` over `weldQc`/`spotWelds`; `dropBuiltup`; `addMember`/`updateMember`'s `panel`/`gen`/`noLift`; generator stairs through `addStair`/`updateStair` and the `stair.cleanStair` script op), all reachable through `Tx::call` (the `addPrep`, `removePrep`, `setHoleCone`, `setWeldClass`, `setWeldOverride`, `setWeldOverrides`, `setWeldTreatments`, `addSpotWelds`, `removeSpotWelds` and `dropBuiltup` ops). Expected values come from running the reference under Node (`apps/detailcraft/detail/tests/data/model_oracle.json`; the `model_016_tests`: 9 `modelFromImport` cases, 54 `importLossCode` cases, 6 `importLossText` cases, 4 files read — `weldQcSpotCorbels`, `memberFields`, `plantBad`, `genMemberOnly`, the typed read agreeing with the JSON read on each — and 47 edits on a starter model with their results, errors, state, saved text and undo labels). Open: `olderCopy` (the 0.11 id narrowing in `history/ids.js`) is not ported; the add-on importer callers (`addons.js`, `detailcraft.js`'s `openFromAddon`) are not in the engine; `readModel` still does not read `keptMarks`, `regs`, `problems`, `ids`, `analysis`, `erection`, `framing`, `calcs`/`reasons`/`docinfo`, `issuelog` or `pictures`; a stored `weldQc`/`conn`/`asm` that is a truthy non-object is treated as empty by the weld edits where the JS throws; `addSpotWelds`/`setWeldOverrides` return a plain "list is not iterable" error for a non-list where the JS engine's message differs; no engine command or assistant tool calls `modelFromImport` or the new edits yet. With DET-022 the non-UI queue is complete: only UI slices remain.

## 2026-12-25 — DetailCraft 0.16.0 re-plan: slice DET-019

- `DET-019`: **DetailCraft's rebar shop splicing** (`cc_detail::nest_splice`, the port of `nest-splice.js`; 0.16.0 re-plan): `spliceZones(built, ids, clear = 150)` → the safe zones `[[a, b]]` along the parts of one mark, at least `clear` away from every hole (`[x − d/2, x + d/2]`), cope (`cuts` with a positive length, from the end they name) and welded part attached to one of the ids (its section box projected onto the member's frame through `toLocal`/`toWorld`, including the attached part's `voff`); and `spliceBars(items, { max, room, min, per, long })` → `{ bars: [{ cuts }], tooLong }`: items longest first, a piece longer than `max` cut in two or three from its start inside its zones (`cutLong`, from the start only, so zones at the far end alone do not help it), a piece no longer than a bar spliced only when that saves a bar, the emptiest bar first given up when its cuts fit in what the others leave over, at most `per` (default 2) splices for every bar saved, two splices only for a piece longer than `long` (default 6000) and at least `3·min` long, the shortest piece of a spliced member `min` (default 1000); a cut of a spliced member is `{ mark, length, of, seg, segs, at }`, an unsplit piece keeps its `zones` and `whole`; `spot` may take the piece from either end (flip), an empty `zones` list is nowhere and an absent one is the whole length, and a cut-already piece is never cut again. `splice_zones` returns an error where the JS throws (a part id not in `built.byId`). Expected values come from running the reference under Node (`apps/detailcraft/detail/tests/data/nest_splice_oracle.json`; the `nest_splice_016_oracle` test): 16 zones cases (holes, copes, zero-length cuts, several marks bounded by the shortest, attached plates along, across and perpendicular to a member with `voff`, a rotated member and attached part, an attached part on another mark ignored, overlapping shut intervals, everything shut, clear 0, clamping at the start) and 29 bars cases (whole pieces only, a splice in two saving a bar, flip from the far end with a near zone too, whole and empty-zones pieces that stay whole while another splices, whole pieces and empty zones never spliced, per 0/1/2, min filtering the leftovers, three splices saving a bar and the `long` / `per` / `3·min` gates, long pieces cut in two and three, zones constraining the long cut, too-long marks for whole, empty, narrow and far-end-only zones, too-long not taking a bar, exactly `max`, kerf and trim accounted, a long cut and a splice together), plus two unit tests (a missing part id is an error, not a panic; absent zones = the whole length, empty zones = nowhere). Open: the 0.16.0 callers in `nest.js` — `nestBars`'s `splice` option, `piecesFromMarks`'s zones and `whole` list, `spliceList` and the cut-list splice rows — are not wired to this module yet; `cc_detail::nest` still has no `splice` option and no engine command or assistant tool calls it.

## 2026-12-25 — DetailCraft 0.16.0 re-plan: slice DET-018

- `DET-018`: **DetailCraft's IFC profile outline reader** (`cc_detail::ifc_outline`, the port of `ifc-outline.js`; FX.852): `curveReader({ line, ref, val, clsName, angle })` returns a reader from a curve id to `{ loop }` (`[[x, y, bulge?]]` in the file's units, the repeated closing point dropped) or `{ circle: { c: [x, y], r } }`, else null. It reads `IfcPolyline`; `IfcIndexedPolyCurve` with line segments and three-point `IfcArcIndex` arcs (`bulgeThrough` from `plate_shape`, an arc past half a turn split in two through its middle point); `IfcCircle`; `IfcTrimmedCurve` on an `IfcLine` (its two points) or an `IfcCircle` (parameter or point trims, `SenseAgreement`, the plane angle unit, the sweep split into arcs of at most half a turn); and `IfcCompositeCurve` of those segments (`SameSense`, a gap refused). The ifc API is abstracted as `OutlineSource` (`line_class`, `attr`) with `OValue` carrying the JS truthiness, `Number` and `ref` semantics (handles, typed values, derived values, lists, strings, null, undefined). Expected values come from running the reference under Node (`apps/detailcraft/detail/tests/data/ifc_outline_oracle.json`; the `ifc_outline_016_oracle` test): 87 cases over 162 fake entities (polylines, indexed curves with line and arc segments, circles, trimmed lines and circles with degree, radian and rotated placements and disagreeing sense, composite curves, unrecognised classes, missing references and the three JS TypeErrors), plus the JS number semantics and iterable tests. Open: the `cc_io_ifc::IfcFile` → `OutlineSource` adapter and the `ifc-import.js` callers (`shapeProfile`/`readCurve` for arbitrary plate outlines and voids, `IfcCircleProfileDef` discs) are not ported yet — `io-detail`'s `ifc_import` still reads only rectangular profiles; no engine command or assistant tool calls the module.

## 2026-12-25 — DetailCraft 0.16.0 re-plan: slice DET-017

- `DET-017`: **DetailCraft's plate edge preparations and cone holes** (`cc_detail::prep`, the port of `prep.js`; FX.1153 / FX.1154): the stored records and their checks (`cleanPrep`: edge 0..2000, the four type words, angle 5..75°, root face 0..1000 mm, root gap 0..40 mm, side `far`/`near`, numbers rounded to 3 decimals; `cleanCone`: large diameter 0..500 mm, included angle 10..170° default 90°; `coneDepth` `(D − d) / 2 / tan(angle / 2)`; `coneWall`: a tube's wall is its thickness, anything else `faceThickness`; `coneProblem` `prep.err.cone-wide` / `prep.err.cone-deep`; `prepProblem` `prep.err.edge-gone` / `prep.err.land`), the geometry (`prepGeo`: the land clamp to the plate thickness, the bevel depth per cut face, the run and the remaining Y; `edgesOf` along the plate's outline or its rectangle; `partPreps` sorted by edge with n, a, b, len, tk and geo; `partCones` with n and depth; `prepMark` `-G<n>`, `coneMark` `-C<n>`; `mirrorPreps`: edge i becomes n − 1 − i with an outline and n − 2 − i for a rectangle), the words (`sideText`, `typeText`, `prepText`, `coneText` from the 0.16.0 catalog), the list (`COLUMNS`; `prepRows` edge rows then cone rows in part mark order with coordinates from the plate's lower left corner; `cellText`; `prepCsv`; `prepJson` with fixed English keys, `''` as null in numeric columns and the model name), the DSTV NC values (`ncPrepValues`: the flame cutting angle Phi and Y on the edge's first point, `[phi, y]` or `[phi, y, −phi, y]` on a double type, written from the standard's text and sketch; `ncNoteLines`: `PREP` lines and the `CSK` summary, four lines of 50 characters), and the DXF notes (`dxfNotes`: edge middles and cone holes, y from the lower edge, degree and diameter symbols spelled). Expected values come from running the reference under Node (`apps/detailcraft/detail/tests/data/prep_oracle.json`; the `prep_016_oracle` test): 41 `cleanPrep`, 25 `cleanCone`, 12 `coneDepth`, 18 `coneWall`, 12 `coneProblem`, 13 `prepProblem`, 16 `prepGeo`, 6 `edgesOf`, 10 `partPreps`, 10 `partCones`, 8 + 8 marks, 4 `sideText`, 6 `typeText`, 10 `prepText`, 7 `coneText`, 9 `mirrorPreps`, 13 `prepRows`, 285 `cellText` cells, 2 `prepCsv`, 3 `prepJson`, 8 `ncPrepValues`, 11 `ncNoteLines`, 8 `dxfNotes` (plus undefined-argument cases). Open: the Prep UI (`prep-ui.js`, a deferred UI slice), the drawings' preparation block (`prep-draw.js`), the model's edit methods and `readModel` cleaning (`cleanMemberPreps`, model slice DET-022), and the NC/DXF callers (`nc1.js` VK/ST rows, `cutfile.js` layer PREP) are not wired to the module yet; no engine command or assistant tool calls it; no machine has read the NC preparation values.

## 2026-12-25 — DetailCraft 0.16.0 re-plan: slice DET-014

- `DET-014`: **DetailCraft's connection autopilot** (`cc_detail::autopilot`, the port of `autopilot.js`; 0.8 round 2 EG.73, EN bolt count 0.13 FX.745): `propose` (a connection at every joint with none yet — shear tabs at beam ends on columns, end plates for moment beams on a column flange, the end-plate upgrade when the shear tab does not fit a flange face, base plates under columns that stand on the ground, free splices, brace gussets, and mitres only when asked and never on an end the proposal already connects — each with its rule and figures, and the joints left for the person: `moment-face`, `no-profile`, `no-fit`), `apply` (the whole proposal in the caller's open change, one undo step), `autopilotProblems` (the left joints in the shared Problems shape, with the member's mark and the English fallback texts), the AISC single-shear count (`boltShearKN`, AISC 360-16 J3.6: φ 0.75, Fnv 372 MPa A325-N / 457 MPa A490-N), the EN 1993-1-8 count (`boltEnKN`: the smaller of Table 3.4 single shear and bearing on the web or plate, class 8.8 / S355 by default), `boltFor` (16/20/22/24 mm by depth), `sizeShearTab`, `sizeEndPlate`, `sizeBasePlate`, `baseColumns` and `reactionOf` (a number, a map by beam id, or a uniform load w·L/2); with `code: 'en'` — or no code and a project that designs to EN (`state.analysis.design`) — the connections get `boltClass`, `grade`, `plateGrade` (and `concrete: 'C25/30'` on a base plate). The `connection_autopilot` assistant tool (already registered by DET-003) now runs `propose`/`apply`: one `Assistant: connection autopilot` undo step, `startingValues: true`, the left joints as `{ about, reason }`, and the reference's refusals ("No open joint to connect." or with the count left). Expected values come from running the reference under Node (`apps/detailcraft/detail/tests/data/autopilot_oracle.json`; the `autopilot_016_oracle` test): 28 `boltShearKN`, 15 `boltFor`, 29 `boltEnKN`, 95 shear-tab sizes, 95 end-plate sizes, 13 base plates (W, HEA/HEB/IPE, plate, custom, unknown), 48 proposals (moment faces on web/skew, upgrades, no-fit, no-profile, taken connections, base-column rules, splices, gussets, mitres, EN code paths, `customProfiles` versus `profiles`) and 7 problem lists (identity labels, a label map and a translator), plus 11 apply/undo runs through `Model`. Two reference quirks are kept: the sizes read custom sections from `state.customProfiles` while `findMitres` reads `state.profiles`, and a beam marked moment on a web or skew face gets the `moment-face` note and the simple shear tab the else branch sizes. Open: the Autopilot tab (`autopilot-ui.js`) is a deferred UI slice; no engine command calls the module yet (the assistant tool does).

## 2026-12-24 — DetailCraft 0.16.0 re-plan: slice DET-013

- `DET-013`: **DetailCraft's concrete corbel** (`cc_detail::corbel`, the port of `corbel.js`; MW.1055): `cleanCorbel`/`cleanCorbels` (every number clamped to its range, `id` and `name` cleaned, bars kept only when `BARS` has them, arrays and non-records refused, at most 50 with duplicate ids gaining an `x`), `bendingSteel` (the smaller root of the quadratic for the tension steel at the face), `checkCorbel` (ACI 318-19 16.5: `scope` — `av/d ≤ 1` and `Nuc ≤ Vu`; the horizontal force raised to `0.2 Vu` unless `prevented`; `shear-max` on normal-weight monolithic concrete, noted otherwise; `shear-friction`; `bending` and `pull`; `main-steel` `max(Af + An, 2/3 Avf + An, 0.04 fc/fy bw d)`; closed `ties` `0.5 (Asc − An)` spread over the upper two thirds of d; `outer-depth` `0.5 d`; `bearing` at 0.65; `bearing-edge`; the not-checked notes for anchorage, column and seismic) and `corbelDrawing` (the section to scale: column, outline, plate, load arrows, main bars and circles, ties, dimensions, texts and circles, taking `d` and `Nuc` from a check result when given). Expected values come from running the reference under Node (`apps/detailcraft/detail/tests/data/corbel_oracle.json`; the `corbel_016_oracle` test): 27 `cleanCorbel` cases, list cleaning with duplicates and the 50 cap, `bendingSteel`, 39 `checkCorbel` cases (passing/failing lines, hardened and lightweight notes, the Nuc clamp and its prevention, `d` override, bearing edge, zero loads, invalid bars, non-numeric fields) and 18 drawings. Open: the Corbels tab (`corbel-ui.js`, deferred UI slice) and the model's read/save of `state.corbels` through `cleanCorbels` (`model.js`, DET-022) are not ported yet; no engine command or assistant tool calls the corbel module yet.

## 2026-12-24 — DetailCraft 0.16.0 re-plan: slice DET-009

- `DET-009`: **DetailCraft's field connection and generator stair drawings** (`cc_detail::drawings`, `cc_detail::field_details`, `cc_detail::solidview`; the rest of `drawings.js` plus the unported helpers it pulls in): field connection sheets (`fieldSheets`, `detailView`, `fieldWeld`; `fieldTypes` from `field-details.js`: like connections grouped by what they are seen as from the joint, one detail of each kind with its parts' marks, bolts, plates, site welds and dimensions, as many details to a sheet as fit, `D1`… names, a phase's places by assembly mark and count), the label toolkit those sheets use (`itemsNear`, `linesAt`, `crossesBox`, `S.open`, the leader path of `labelFree` and `leaderSpot`, now also passed from the plan labels), the solid view behind the details (`solidview.js`: `extrude`, `partSolid`, `boltSolids`, `viewOf` with occluded edges, cut faces and break lines, `merge`), and generator stair sheets (`stairSheet`, `treadDetailOf` through `steelstair::tread_detail`: the left stringer of every flight drawn straight with its fixing holes and stations, the 1:ns tread detail — a folded pan's return, the nosing, the bolted end flange's flange width and two holes — and its notes). `drawing_set` now emits the field sheets after the anchor plan and the stair sheets after the assemblies, numbers them `GA-`/`A-`/`ST-` (the flight's assembly mark), gives stair sheets the `sheet.sub.stair` title block and carries `field` into `sheet_json`. `build.rs` now runs a generator stair (`gen: 1`) through `steelstair::build` the way `build.js` does (parts with their holes and plane-cut ends, welds, problems), which the stair sheets need; the straight stair's path is unchanged. Expected values come from running the reference under Node (`apps/detailcraft/detail/tests/data/drawings_oracle.json`; the `drawings_016_oracle` test): six field connection kinds over two A3 pages (end plate twice, shear tab, bolted splice, mitre, knife-welded gusset and bolted gusset), three generator stairs (chequer welded, folded bolted with two flights and a landing, grating), and the set's sheet order, numbers and content hashes. Open: reading, saving and editing generator stair records (`cleanStair`'s gen branch and `model.js`'s `readModel`/add/update stairs) still goes through the typed straight-stair cleaning, so a saved generator stair loses its `gen` fields on load and cannot be added through `Model` yet; the Drawings dialog already lists the set as `drawing_set` returns it.

## 2026-12-24 — DetailCraft 0.16.0 re-plan: slice DET-008

- `DET-008`: **DetailCraft's foundation remainder** (`cc_detail::foundation`, the rest of `foundation.js`): the strip footing under one wall load per metre (`checkWallFooting`: bearing, liftoff, settlement, sliding, overturning, flexure at the concrete face or halfway between a masonry wall's middle and face, one-way shear at d beyond that section, steel along the wall, development on the shorter overhang, depth, and the punching note; `checkFooting` hands it a single wall load and notes a mixed wall/column footing), the flexible mat on elastic springs (`flexibleMat`: `slabPlates` MITC4 mesh through the frame library with column footprints as mesh points, tributary-area Winkler node springs at `soil.ks`, column loads spread over their footprint for the service and strength cases, service settlement/contact pressure/bearing and strength moments/shear, bottom flexure and top-face hogging against plain concrete, `mat-shear`, and punching on the springs' interpolated pressure), the lightweight factor (`lam0`) and the springs' bilinear pressure interpolation (`interp`). Also ports the wall branch of `cleanLoad` (`cleanFoundation` keeps wall loads; a bad wall word is a column, a bad thickness is 200), which the same change needed and was missing from the port. Expected values come from running the reference under Node (`apps/detailcraft/detail/tests/data/foundation_oracle.json`; the `foundation_016_oracle` test). Open: the Foundation tab (`foundation-ui.js`) and the footing form are UI slices; no engine command calls `flexible_mat` yet.

## 2026-12-24 — DetailCraft 0.16.0 re-plan: slice DET-007

- `DET-007`: **DetailCraft's weld list and spot welds** (`cc_detail::weld_list`, the port of `weld-list.js`): weld QC cleaning and the connection/assembly/project lookup (`cleanWeldQc`, `cleanTreatments`, `cleanSpot`, `effective`, EXC1–EXC4), weld list rows from the build's welds and `state.spotWelds` (`weldRows`, `partMiddle`, `manyTargets`), the table's formats (`fmt`, `kindText`, `weldCsv`, `weldJson`), the spot-weld CSV reader (`parseSpotCsv`: delimiters, decimal comma, header column order, 20,000 limit, `number`/`diameter`/`max` refusals) and the plate snap (`plateShapes`, `snapPoint`, `planSpots`: rectangular and shaped plates with cutouts and arcs, dedupe cells, tolerance, `off`/`dup`/`max` refusals). Expected values come from running the reference under Node (`apps/detailcraft/detail/tests/data/weld_list_oracle.json`; the `weld_list` test). `assets/lang/detailcraft/0.16.0/{en,es-MX}.json` add the 0.16.0 catalog keys over 0.5/0.12.1/0.14.0 (503 English keys: 497 added + 6 changed; 782 es-MX: 763 added + 19 changed; the 80 `weld.*` strings among them), and `plate_shape::tessellate_loop` exposes the outline loop tessellation. Open: the Welds tab and the weld blocks of Properties (`weld-ui.js`, slice DET-011), the model's edit methods and `readModel` cleaning (`model.js`, slice DET-022), and the free bolt/spot-weld tool (`free-ui`, DET-016) — no engine command stores a class, treatment or spot weld in `state` yet.

## 2026-12-24 — DetailCraft 0.16.0 re-plan: slice DET-003

- `DET-003`: **DetailCraft's assistant tools, all 32 of `agents.js` `detailTools`** (`cc_detail::agents`): the 12 tools already there keep their places and the 20 missing ones are added with the 0.16.0 names, groups, titles, descriptions, input/output schemas and `untrusted` / `dryRun` / `rollbackPreview` flags. Expected values come from running the reference under Node (`apps/detailcraft/detail/tests/data/agents_tools_oracle.json`; `agents` tests in `agents.rs`). Wired to the existing engines: `footing_congestion` (`congestion.js`), `footing_check`, `pile_group_check`, `retaining_wall_check` (`foundation.js`), `framing_panels`, `framing_panel_add` (`framing.js`), `constructability_check` (`constructability.js`), `erection_describe`, `erection_crane_set` (`erection.js`), and `connection_get`, `connection_set`, `connection_delete`, `member_set`, `member_delete`, `footing_add`, `footing_set`, `bolt_add` (the model's own edit methods, one `Assistant: …` undo step each). `connection_add` gains `mitre` and drops the old skew-only filter; `model_save` and `model_export` take the 0.16.0 schemas (a path is refused outside Studio, as the reference's file host is). Studio's DetailCraft window registers all 32 tools (`studio/cadcraft/src/control.rs`). Open: `frame_break`, `connection_autopilot` and `usd_export` are registered with their 0.16.0 definitions but return an honest "not ported" error — the frame analysis runner (`analysis.js` `frameOf`/`analyse`), `autopilot.js` (slice DET-014), and `usd-detailcraft.js` `steelUsd` + `UsdBuilder` are not in the tree yet. The worklist's "33 tools / 21 missing" was off by one: the reference defines 32 and the port had 12.

## 2026-12-25 — PartCraft sheet metal re-plan: slice PAR-012

- `PAR-012`: **`sheet-mesh.js` continuation: `cc-manifold` `Offset`/`Slice`, sheet-join.js and the `sheetjoin` and
  `sheetseam` installers** (`sheet-mesh.js`, `sheet-join.js`, manifold-3d `cross_section.cpp`/`face_op.cpp`, Clipper2
  at the 0.16.0 PartCraft tag; re-plan gap `sheet-mesh`). `cc-manifold` gains `CrossSection::Offset` (Clipper2's
  `ClipperOffset` ported for closed paths with all four joins and the finishing union, `InflatePaths` at 10^precision)
  and `Manifold::Slice` (face_op.cpp `Impl::Slice` wrapped as the JS `slice` returns it) — checked against
  manifold-3d 3.5.4's wasm by `tests/offset_slice_oracle.mjs` / `tests/offset_slice.rs` (13 exact offset cases and 5
  slices; `Bevel`, absent from the JS enum, by geometry) and 3 unit tests. `cc_part::sheet_join` ports `joinByBend`
  (section, turn and thickness-side checks, tangent setback, the walls' changes, corner and tangents, every refusal)
  with 2 unit tests. `cc_part::sheet_mesh` adds `sheet_join` (`sheets_before`, `turn_over`, `move_flat`, the trims and
  extensions, the bend from wall one's new end, wall two's flat laid against it, `info.join`) and `sheet_seam`
  (`slab`, `grow_wall`, `wall_of`, `hinge_on`, `bent_from`, `seam_relief`, `gap_for`, `info.gap`), wired into
  `kernel.rs` `build_feature`. Checked against the JS under Node: `tests/asm_sheet_mesh_installers_oracle.mjs` now has
  81 FNV-1a hashes over `tests/fixtures/sheet_mesh_installers.json` (3 new: join, seam, seam with a round relief) and
  `tests/sheet_mesh_installers_oracle.rs` passes. Open: `sheetjog`, `sheetbend`, `sheetcorner`, `sheetrip`, `sheetform`
  and `sheetconvert` with their helpers, `sheet-rebend.js`, the `sheet-form.js` shape geometry, `sheet-profile.js`
  `outlineRectangle` and `Manifold::Project` (recorded in `docs/gaps.md`).

## 2026-12-25 — PartCraft sheet metal re-plan: slice PAR-011

- `PAR-011`: **`sheet-mesh.js` 5/5 (partial): the edge flange on the mesh kernel, with `sheet-profile.js`
  `flangeOutline`, the rest of lineage.js and the meshfaces surface merges** (`sheet-mesh.js`, `sheet-profile.js`,
  `lineage.js`, `meshfaces.js` at the 0.16.0 PartCraft tag; re-plan gap `sheet-mesh`, slice 5/5). `cc_part::sheet_mesh`
  adds `sheet_flange`: its curved-edge path (`arc_edge` + `attach_arc`, `leg_at`, Up to a point measured in the bend's
  section), its straight-edge path (offsets, `rect` reliefs and their tools, `up_point`/`leg_length`/`up_to_length`
  with the Up to warnings, the flange's `info`), `profiled` (the leg as a sketch's outline and holes through
  `cc_part::sheet_profile::flange_outline`), `segmented` (`segment_plan`/`segment_reliefs`, the allowance-angles
  check, per-segment tag and name), `st.flanges` and `bend.slitEnds` in the sheet state, and `sheetflange` out of
  `part.rs` `exact_only`. `cc_part::sheet_profile` ports `flangeOutline` (the outline and holes sorted by area, the
  self-crossing, hole-touching/meeting, below-Y = 0, side-coverage, no-side and past-the-edge checks, the curves for
  `outlineLeg`). Kernel: `Out.info` (the feature's `info` in its result as JS `results.get(id).info`),
  `kernel::resolve_point` (`pointOf` for Up to), and `part::build_deps` (0.14 MW.137: a sheetflange's Up to point is
  not a build dependency, so a lost sketch/point leaves the last typed length and its warning) used for the rebuild's
  blocked check. lineage.js: `order_of`, `step_of`, `place`, `before` and `set_lines` in `cc_part::lineage`, the
  `order` argument of `namedFaces`, and `meshfaces` `Surf` `join`/`split`/`noSpread` with the 0.15 ORS4.27 joined
  surfaces (one face), the 0.15 MW.896 merge of same-name touching planes (the relief faces of a flange are one face),
  the `noSpread` guard of the spread pass and `face.split`. Checked against the JS under Node by
  `tests/asm_sheet_mesh_installers_oracle.mjs` (78 FNV-1a hashes over `tests/fixtures/sheet_mesh_installers.json`, 31
  new cases: the flange on straight, bottom, bent and circular edges; flip and angles; offsets with rect, slit and none
  reliefs; Up to a point, its offset, behind the bend, a lost sketch, a lost point and a sketch point; profiled with a
  hole, a relief, segments, an open outline and a below outline; segmented with two angles, a slit and its errors; and
  the edge's pick/offset/arcane errors) and `tests/sheet_mesh_installers_oracle.rs` (2 tests); 2 unit tests for
  `flange_outline` and 1 for `set_lines`. One case (`flange_arc`) is compared loosely: its two-sweep union is
  triangulated differently by manifold-3d and cc-manifold (same volume, area, bbox, faces and state), so its hash
  leaves the triangle and face-piece counts out. Spec gaps and what stays open (`docs/gaps.md`): the eight remaining
  installers (`sheetjoin`, `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetrip`, `sheetform`,
  `sheetconvert`) with their helpers and `sheet-join.js`/`sheet-rebend.js`, the shape geometry of `sheet-form.js`
  (`simpleLoop`, `prePunch`, `formFootprint`, `formSizeProblem`, `formTools`), `sheet-profile.js` `outlineRectangle`,
  the lineage stored-reference helpers, and `cc-manifold` `CrossSection`/`Manifold` `offset`/`slice`.

## 2026-12-25 — PartCraft sheet metal re-plan: slice PAR-010

- `PAR-010`: **`sheet-mesh.js` 4/5: the sheetbase, sheethem, sheetcontour and sheetmiter installers on the mesh kernel**
  (`sheet-mesh.js` at the 0.16.0 PartCraft tag; re-plan gap `sheet-mesh`, slice 4/5): `cc_part::sheet_mesh` adds
  `openChain` (through the sketch's non-construction lines, `line_chain`), `state_for_ctx` (the `stateFor` the kernel
  maps feed) and the four installers: `sheet_base` (a closed profile as the extrude's own solid, names and candidates
  with the panel state, or an open chain as the bent sheet through `bentProfile` — panels and bends with their flats,
  the extruded solid with its side/start/end surfaces), `sheet_hem` (closed, open, teardrop and rolled hems with the
  gap, radius and too-long checks), `sheet_contour` (the folded chain walked along a straight edge, one bend per line,
  reversed to start at the origin end, the turn and short-leg checks) and `sheet_miter` (one bend per picked edge of
  one face, mitred at shared corners, the branch/one-face/sharp checks). Kernel wiring: `Ctx::sheetmetal` (an `OMap`
  in feature order), `Regen::sheetmetal` and its JSON (`sheetmetal`, as JS `regenerate` returns it), `build_feature`
  dispatching the four types, `feat_extrude` `pub(crate)` for the plate path, and `part.rs` `exact_only` dropping
  `sheetbase`; `sheetflange` stays exact-only (skipped as not built) and the nine other sheet types answer the default
  `build_failed` until their installers land. `meshfaces.rs` `EdgeRec` gains `pts` (a `curve` edge's facet chain,
  resampled to 240 past that length, JS MW.360) and emits it after `circ`. Checked against the JS under Node by
  `tests/asm_sheet_mesh_installers_oracle.mjs` (47 FNV-1a hashes over the parts of
  `tests/fixtures/sheet_mesh_installers.json`: plates with a hole, circle, reverse and a thin k; open-chain bases (L,
  Z, reverse and the short/straight errors); hems (closed, flip, open, offsets, teardrop, rolled and their errors);
  contours (chain, reversed chain, flip, four lines, bent base and their errors); miters (two/one/opposite/four
  edges, flip, bent base and their errors); a hem after a contour; rebuilt with `kernel::regenerate` on manifold-3d
  3.5.4) and `tests/sheet_mesh_installers_oracle.rs` (2 tests: the 47 hashes and the interim exact-only/build_failed
  wiring; 1 unit test for `openChain` in `sheet_mesh.rs`). Spec gaps: JS `regenerate` defaults to the batched tool
  application for a feature with several tools (batching is not in this slice; the oracle rebuilds in JS's
  one-at-a-time path the Rust kernel implements and the hash compares rounded stats and a sorted face set, because
  the solid libraries order a mitred union's vertices and triangles and match the unnamed mitre face's surface
  slightly differently); a gone edge has no lineage `lost` entry yet and `faces`/`edges` have no lineage `line`/`lines`
  names yet. Open for slice 5/5 (in `docs/gaps.md`): the nine remaining installers (`sheetflange` with
  `upPoint`/`legLength`/`legAt`/`profiled`/`segmented` and `sheet-profile.js` `flangeOutline`, `sheetjoin`,
  `sheetjog`, `sheetbend`, `sheetcorner`, `sheetseam`, `sheetrip`, `sheetform`, `sheetconvert`) with the remaining
  helpers of `sheet-mesh.js` (`sheetsBefore`, `moveFlat`, `turnOver`, `slab`, `growWall`, `wallOf`, `hingeOn`,
  `bentFrom`, `seamRelief`, `gapFor`, `keepsOne`, `stateBefore`, `ripCorner`, `ripLine`, `formPlaces`, `formAcross`,
  `nearestBend`, `trimToBend`, `lineOnPanel`, `sheetLine`, `splitBend`, `solidFaces`, `convertSolid`, `collar`), the
  rest of lineage.js (`orderOf`/`stepOf`/`place`/`before`/`setLines` and the `order` argument of `namedFaces`) and the
  shape geometry of `sheet-form.js`.

## 2026-12-25 — PartCraft sheet metal re-plan: slice PAR-009

- `PAR-009`: **The rest of `sheetmetal.js`, the sheet reader for all thirteen types and the type wiring** (`sheetmetal.js`
  and `sheet-form.js` at the 0.16.0 PartCraft tag; re-plan gap `sheet-mesh`, slice 3/5): new `cc_part::sheetmetal` has
  the type tables (`SHEET_TYPE_LIST`, `SHEET_BASE`, `SHEET_EXACT_ONLY`, `HEMS`, `CORNERS`, `SEGMENTS_MAX`, `SEAMS`,
  `SEAM_RELIEFS`, `TABLE_KINDS`, `TABLE_MAX_ROWS`, `RELIEFS`, `UNFOLDS`), `limit` for `LIMITS`, `sheet_defaults`
  (all thirteen `SHEET_DEFAULTS`), the predicates (`usesFlangeSegments`, `usesRebend`, `usesSlitRelief`,
  `usesFlangeProfile`, `usesSheetOwnBend`, `usesFlangeUpTo`, `usesSheetForm`, `usesSheetJoin`, `usesSheetMetal`,
  `usesSheetNewer`), the segment plan and reliefs (`segmentPlan`, `segmentReliefs`, `freeSegment`), `flangeLengthTo`
  and `upToLength`, the bend order (`cleanBendOrder`, `bendIds`, `orderBends`, `moveBend`, `bendNote`, `bendTableCsv`),
  the bend tables (`cleanTable`, `parseTableText`, `tableText`), `lineChain`, `bentProfile` (with `arcSeg`) and
  `flatOfProfile`; new `cc_part::sheet_form` has the data and reader checks of `sheet-form.js` (`FORM_SHAPES`,
  `TURNS`, `OWN_POINTS`, `DRAW`, `slitWidth`, `LEAN`, `FORM_MAX`, `formDefaults`, `ownLoopsOk`, `formNumbersOk`).
  `readers.rs` `read_sheet` reads all thirteen sheet types (with `lostPoint`, `segments`, `unfold`, `upTo`, `bendR`/
  `bends` and `sheetform`'s `own`/`knockout` cases) and `sheet_deps` follows `sheetDeps`; `is_sheet_type` is the
  thirteen types; `part.rs` `TYPES` lists all thirteen with their `SHEET_BASE` names and `SHEET_DEFAULTS`;
  `params_part.rs` registers the remaining sheet parameter fields. Checked against the JS under Node by
  `tests/asm_sheetmetal_oracle.mjs` (16 FNV-1a hashes; 1 test in `tests/sheetmetal_oracle.rs`; 3 unit tests in
  `sheetmetal.rs`, 1 in `sheet_form.rs`). Spec gaps: `segment_reliefs` with an empty order returns no cuts (the JS
  throws); a bend `id` of `null` is keyed by `String(null)`; a sheet feature that reaches `kernel.rs::build_feature`
  is not built until its installer lands. Open for slices 4/5..5/5 (in `docs/gaps.md`): the thirteen installers of
  `installSheetMesh` and their helpers, wiring them into `kernel.rs` (`build_feature`) and dropping the sheet types
  from `exact_only`, the rest of lineage.js (`orderOf`/`stepOf`/`place`/`before`/`setLines` and the `order` argument
  of `namedFaces`), and the shape geometry of `sheet-form.js`.

## 2026-12-25 — PartCraft sheet metal re-plan: slice PAR-008

- `PAR-008`: **The solid builders of the sheet metal mesh kernel** (`sheet-mesh.js` at the 0.16.0 PartCraft tag; re-plan
  gap `sheet-mesh`, slice 2/5): `cc_part::sheet_mesh` adds `prism`, `sweep` (a section through whole-numbered stations
  with `Manifold.warp`), `miterSolid` (the mitred strip with its square ends and bounds), `attach` (one bend and its
  leg from a straight edge, with `Edit::amend` for the JS's in-place `bend.shaped`), `outlineLeg` (the leg as a
  sketch's outline and holes), `attachArc` (a bend and leg along a circular edge, the full circle in two halves),
  `relief`, `offsetRun`, `needBody`, `miter_of` and `pickedEdge` with brep.js `findEdge` (lineage.js
  `lineScore`/`edgeScore`, the `alt` keys from a Merge faces) and `describeName`'s wording. New `cc_part::lineage` has
  `lineScore`, `edgeScore` and `edgeLines` (the rest of lineage.js is open); `meshfaces` records now carry `was`
  (from a surface's `was`), `line`, `lines` and `alt`, and `named_faces` fills `was`/`lines`/`alt` as meshfaces.js
  does (no surface sets a line yet, so lines stay empty until `setLines` lands). `cc-manifold` gains
  `Manifold::warp` (impl.cpp `Impl::Warp`: the same topology with every vertex position mapped in 64-bit, normals and
  coplanar groups recomputed, epsilon and the collider refitted, a non-finite position `NonFiniteVertex`), which clears
  the blocker recorded for `taperSolid` (still refused until its own slice). Checked against the JS under Node by
  `tests/asm_sheet_mesh_solids_oracle.mjs` (13 FNV-1a hashes, run against manifold-3d 3.5.4; 1 test in
  `tests/sheet_mesh_solids_oracle.rs`, 2 unit tests in `lineage.rs`; the slice 1 oracle test still passes). Spec gaps:
  JS `miterSolid(…, null)` throws a TypeError on `miter[k]` and is not reproduced (the Rust takes an optional mitre; the
  callers only pass an array); a stored edge reference carrying `lines` matches only records whose lines are known
  (as in the JS before `setLines` gives them); a JS `undefined` property dropped from a piece (a missing feature name)
  is left out the same way. Open for slices 3/5..5/5 (in `docs/gaps.md`): the thirteen installers of
  `installSheetMesh`, the rest of `sheetmetal.js` (`lineChain`, `bentProfile`, `flangeLengthTo`, `upToLength`,
  `segmentPlan`, `segmentReliefs`, the remaining `readSheet` types), and wiring the features into `kernel.rs`
  (`build_feature`), `part.rs` `TYPES` and `readers.rs` (`is_sheet_type`, `read_sheet`); also open in lineage.js:
  `setLines`/`orderOf`/`place` and the `order` argument of `namedFaces`.

## 2026-12-24 — PartCraft sheet metal re-plan: slice PAR-007

- `PAR-007`: **The foundation of the sheet metal mesh kernel** (`sheet-mesh.js` at the 0.16.0 PartCraft tag; re-plan
  gap `sheet-mesh`, slice 1/5): new `cc_part::sheet_mesh` ports the flat maps (`panelLocal`, `panelPoint`,
  `panelFlat`, `flatOf`, `linOf`, `secOf`, `secDirs`, `bendFlat`, `faceARadius`), the small geometry (`signedArea`,
  `ccw`, `clipLoops`, `clipKeep`, `areaOfLoop`, `areaOf`, `nearLoops`, `rect`), the section polygons (`cutSection`,
  `sectionPoly`, `segCount`), the sheet state (`newState`, `stateFor`, `edit`/`Edit::add`/`Edit::note`, `store`,
  `allowance`) with the `sheetmetal.js` helpers they call (`sheetOf`, `ownBendOf`, `bendAllowance`,
  `outsideSetback`, `bendOf`), the edge finders (`sizeOf`, `panelAt`, `straightEdge`, `arcEdge`) and the constants
  (`RMIN`, `DEG`, `minGap`, `LIMITS_LENGTH_MIN`, `SHEET_STARTS`). Checked against the JS under Node by
  `tests/asm_sheet_mesh_oracle.mjs` (12 FNV-1a hashes; 1 test in `tests/sheet_mesh_oracle.rs`, which reaches the
  inner helpers of `installSheetMesh` through a temporary copy of the module and removes it at once; 1 smoke test in
  the module). Spec gap: `stateFor` keys `ctx.sheetmetal` by string feature ids (as the part schema has them), and
  `edit` is an `Edit` value whose `add`/`note` are methods where the JS attaches them to the copied state. Open after
  the five slices (documented in `docs/gaps.md`): the solid builders (`prism`, `sweep`, `miterSolid`, `attach`,
  `outlineLeg`, `attachArc`, `relief`, `offsetRun`, `needBody`, `pickedEdge` with brep.js `findEdge` and the wording),
  the thirteen installers (`sheetbase`, `sheetflange`, `sheetcontour`, `sheetmiter`, `sheethem`, `sheetjog`,
  `sheetbend`, `sheetcorner`, `sheetseam`, `sheetjoin`, `sheetrip`, `sheetform`, `sheetconvert`), the rest of
  `sheetmetal.js` (`lineChain`, `bentProfile`, `flangeLengthTo`, `upToLength`, `segmentPlan`, `segmentReliefs`, the
  remaining `readSheet` types), and wiring the features into `kernel.rs` (`build_feature`), `part.rs` `TYPES` and
  `readers.rs` (`is_sheet_type`, `read_sheet`).

## 2026-12-24 — PartCraft Manufacture workspace re-plan: slice PAR-006

- `PAR-006`: **The cutting-material table, the machine library and the fixture records and solids** (`cam-materials.js`,
  `cam-machlib.js` and `cam-fixtures.js` at the 0.16.0 PartCraft tag; re-plan gap `ws-manufacture`, slice 6/6):
  `cc_part::cam_materials` completes `cam-materials.js` with `newMaterial`, `materialOf`, `isOwn`, `materialLabel`,
  `sameMaterial`, `exportMaterials`, `readMaterials` (the byte cap, JSON, format, version and list refusals, the
  skipped entries and the `cut` flag), `mergeMaterials`, and the saved table over `Storage` (`savedMaterials`,
  `saveMaterial`, `saveMaterials`, `removeMaterial`); `cc_part::cam_machlib` completes `cam-machlib.js` with
  `newMachineDef`'s `over` spread (`new_machine_def_over`), `EXAMPLES`, `exportMachines`, `readMachines`,
  `mergeMachines`, the saved machines over `Storage` (`savedMachines`, `saveMachine`, `saveMachines`,
  `removeMachine`) and the setup's machine controls (`applyMachineDef`, `changedFromMachine`, `workOriginAt`);
  `cc_part::cam_fixtures` adds `newFixture`, `fixtureName`, `viseAroundStock`, the solids (`solids`,
  `smallestWidth`), the triangles (`fixtureMesh`, `fixturesMesh`) and the obstacles of a setup (`obstacles`), with
  the named fixtures over `Storage` (`starterFixtures`, `savedFixtures`, `saveFixture`, `deleteFixture`,
  `libraryFixtures`). Checked against the JS under Node by `tests/asm_cam_lib_oracle.mjs` (19 FNV-1a hashes; 1 test
  in `tests/cam_lib_oracle.rs`). Spec gap: the JS typed arrays are plain number arrays in the Rust values, a
  `Value::String` handed to `readMaterials`/`readMachines` is always file text, and `applyMachineDef` mutates the
  machine value in place. Open after the six slices (documented in `docs/gaps.md`): `machineModel` and its queries
  with the offsetting half of `cam-offset.js`, `cam-blend.js` `edgePath`, `cam-2d.js` `sheetOf` and `brep.js`
  `findFace`/`findEdge`; the toolpath check of `cam-fixtures.js`; `cam-paths.js`; and the ws-manufacture workspace
  panels, picking, simulation, playback and post (the UI track).

## 2026-12-24 — PartCraft Manufacture workspace re-plan: slice PAR-005

- `PAR-005`: **The 2D curve core, lead-in/out, holding tabs and the side/pin helpers** (`cam-offset.js`,
  `cam-lead.js`, `cam-tabs.js` and `cam.js` at the 0.16.0 PartCraft tag; re-plan gap `ws-manufacture`, slice 5/6): new
  `cc_part::cam_offset` is the prim core of `cam-offset.js` (the prim record `{k:'L', s, e}` /
  `{k:'A', c, r, a0, sw, s, e}` and the loop conventions; `line`, `arc`, `circle`, `lengthOf`, `pointAt`, `tangentAt`,
  `reversePrim`, `reverseLoop`, `loopLength`, `subPrim`, `arcParam`, `distToPrim`, `closestOnPrim`,
  `splitAtLengths`); `cc_part::cam_lead` completes `cam-lead.js` with `leadPrim` (the first of size, size/2, size/4,
  size/8 on a permitted side that clears, and the `arc`/`square`/`tangent`/`none` prim builder), `leadClear` (the wall
  distance on the permitted side by halving the pieces of the prim, and the part under the tool at the middle, half way
  out and the rim) and `heightUnder`; `cc_part::cam_tabs` completes `cam-tabs.js` with `pointAtShare`,
  `shareOfPoint`, `arcOf`, `cornerSpans`, `checkShare`, `checkTab`, `zonesOf` and `tabPieces`; `cc_part::cam` adds the
  side/pin helpers of `cam.js` — `sideLimits`, `turnLine`, `pinDiaOf`, `proposePins`, `pinTwin`, `pinProblem` (with the
  model's height query as a callback) and `pinsMissingTwin`. Checked against the JS under Node by
  `tests/asm_cam_lead_oracle.mjs` (4 FNV-1a hashes over the prim, lead, tab and side/pin cases; 1 test in
  `tests/cam_lead_oracle.rs`). Spec gap: `model.heightAt` is a Rust callback where the JS reads it off the model
  object, and `sideLimits`/`turnLine` take the machine model's `box`/`stock0` as JSON until `machineModel` lands. Open
  (slice 6/6): `machineModel` and its queries (`stockLoop`, `circum`, `arcThrough`, `snapLoop`, `chainLine`/`chainOpen`,
  `edgePrims`, `faceLoops`, `cylinderInfo`, `holes`, `edgeLoop`) with the rest of `cam-offset.js`, `cam-blend.js`
  `edgePath`, `cam-2d.js` `sheetOf` and `brep.js` `findFace`/`findEdge`; the library halves of `cam-materials.js`,
  `cam-machlib.js` and `cam-fixtures.js`; `cam-paths.js`; the workspace panels and Manufacture commands.

## 2026-12-24 — PartCraft Manufacture workspace re-plan: slice PAR-004

- `PAR-004`: **The post runner and the rotary-axis solver** (`cam-kin.js`, `cam-cycle.js` and `cam-postdef.js` at the
  0.16.0 PartCraft tag; re-plan gap `ws-manufacture`, slice 4/6): `cc_part::cam_kin` completes `cam-kin.js` with
  `solve_angles` (the angles a `none`/`a`/`b`/`ac`/`bc` machine is told for a tool direction, head or table, the short
  way round, `tiltMax`), `head_matrix`, `vector_of`, `output_transform` (tool-tip control or a table machine's
  `R·(p − pivot) + pivot`), `keeps_z`, `KinError` and `kin_message`; new `cc_part::cam_cycle` ports all of
  `cam-cycle.js` (`PECK_BACKOFF`, `peck_steps`, `expand_cycle`); `cc_part::cam_postdef` adds `render_post` — the post
  interpreter (variables, `??`, comparisons, modal words and groups, `set`/`reset`, `for` over tools, `do rapid`,
  numeric and text filters, line numbers with `from`/`bare`/`all`, semicolon vs parenthesis comments, the caller's
  note) and the program writer (lathe X/Z paths, rotary indexing and `rapid-rotary`/`feed-rotary` with inverse-time
  feeds, probing, canned cycles and their expansion, arcs as arcs or short lines, manual steps with restated settings
  and place notes, the lathe/milling and missing-event refusals). Checked against the JS under Node by
  `tests/asm_cam_post_oracle.mjs` (10 FNV-1a hashes; 3 tests in `tests/cam_post_oracle.rs` over
  `tests/fixtures/cam_post_fixture.json`). Spec gap: the JS reports `KinError` by `.code` and other errors by
  `.message`; the Rust returns `KinError { code, data }` and the message texts as `Result<Value, String>`. Open
  (slices 5/6–6/6): the machine model and the side/pin helpers of `cam.js`, `cam-paths.js`, the workspace panels and the
  Manufacture commands.

## 2026-12-24 — PartCraft Manufacture workspace re-plan: slice PAR-003

- `PAR-003`: **The Manufacture study model** (`cam.js` at the 0.16.0 PartCraft tag, with its leaf CAM modules; re-plan
  gap `ws-manufacture`, slice 3/6): new `cc_part::cam` ports the study model of `cam.js` — `AXES`, `ORIGINS` (re-export),
  `originLabel`, `POSTS`, `OP_TYPES`, `OP_GROUPS`, `canTilt`, `OP_PARAMS`, `HOLE_ORDERS`, `newSetup`, `newStudy`,
  `defaultParams`, `newOp`, `cleanManualLines`, `manualNotRead`, `readPosts`, `readSketchGeo`, `readBlendLines`,
  `readSides`, `readOrient`, `readTwoSides`, `readSetup`, `readParams`, `patternRefusal`, `effectiveSetup` and
  `readStudy` — with the leaf modules it needs: `cam_fmt` (all of `cam-fmt.js`), `cam_origins`, `cam_machines` (all of
  `cam-machines.js`), `cam_kin` (the tool direction and matrices), `cam_lead` (`LEAD_KINDS`, `newLead`), `cam_tabs`
  (`cleanTabAt`), `cam_pattern` (`cleanPattern`, `placesOf`), `cam_materials` (`readMaterial`), `cam_machlib`
  (`readMachineDef`) and `cam_fixtures` (`readFixture`, `readFixtures`). `cc_part::cam_postdef` ports the parser half of
  `cam-postdef.js` (`parsePost` with `PostError`, `POST_EVENTS`, `POST_VARS`). `part.rs` now registers the
  `manufacture` study reader, so a part file carrying `studies.manufacture` reads its study and writes it back; an
  unread key is still refused in the JS words. Checked against the JS under Node by `tests/asm_cam_study_oracle.mjs`
  (9 FNV-1a hashes; 4 tests in `tests/cam_study_oracle.rs`, including a part-file round trip). Spec gap: `newOp`'s
  generated id is a counter (`o1`, `o2` …) where the JS appends `Math.random().toString(36)`, and a plain-object table
  lookup in the JS accepts `Object.prototype` names that the Rust tables answer as unknown. Open (slices 4/6–6/6):
  `cam.js`'s machine model and model queries (`machineModel`, `stockLoop`, the side/pin helpers `sideLimits`,
  `turnLine`, `pinDiaOf`, `proposePins`, `pinTwin`, `pinProblem`, `pinsMissingTwin`), `cam-paths.js`, `cam-postdef.js`'s
  runner (`renderPost`), the workspace panels and the Manufacture commands.

## 2026-12-24 — PartCraft Manufacture workspace re-plan: slice PAR-002

- `PAR-002`: **Holder body, clearance check and holder profile** (`cam-holder.js` at the 0.16.0 PartCraft tag; re-plan
  gap `ws-manufacture`, slice 2/6): `cc_part::cam_holder` now ports the rest of the module — `new_holder`
  (`newHolder`), `holder_discs`, `tool_outline`, `tri_top_in_disc`, `part_top` (the mesh's XY triangle bins, each bin
  highest first, and the exact triangle-in-disc top) over a `Part` value, `stock_top` over a `StockSim` height map
  with the block cache, `place_offsets`, `create_check` (per-segment sampling at the cap, the holder and shank discs
  against the part's triangles and the stock left, the undercut face test, the red marks and hit moves, and the
  `done` result: status, need, depth, stickout, clears, against, shank, undercut, capped, red, hits, samples),
  `holder_warnings`, `profile_from_mesh` (the largest radius about the axis, joined while straight and down to at
  most 8 segments, with the JS refusals for no part, height, complexity and width), `flip_segments`, and the named
  holders (`saved_holders`, `save_holder`, `named_holders`) over the `Storage` callback. Checked against the JS under
  Node by `tests/asm_cam_holder_oracle.mjs` and `tests/cam_holder_oracle.rs` (4 tests, 14 FNV-1a hashes). Spec gap:
  the JS WeakMap caches keyed by object identity are fields of the Rust `Part`/`StockSim`. Open (slices 3/6–6/6):
  `cam.js` (the study model and `readStudy`, so `part.rs` still refuses files carrying `studies`), `cam-paths.js`,
  `cam-postdef.js`, the workspace panels and the Manufacture commands.

## 2026-12-24 — PartCraft Manufacture workspace re-plan: slice PAR-001

- `PAR-001`: **Tool library model** (`cam-tools.js` at the 0.16.0 PartCraft tag; re-plan gap `ws-manufacture`, slice 1/6):
  new `cc_part::cam_tools` with the tool record and its kind defaults (`KINDS`, `LATHE_FEED`, `PROBE_FEED`,
  `MATERIALS`, `SPEEDS_SOURCE`, `HSS_FACTOR`, `new_tool`, `describe_tool`), `validate_tool`, `read_tool` (every field
  range-checked, the holder record through `cc_part::cam_holder::read_holder`, the JS `mfg.tool.err.*` words),
  `speeds` / `lathe_speeds` / `lathe_rpm` (clamped by the machine's maximum, HSS factor, the probe's fixed feed),
  `profile` (`ToolProfile::h` / `tip` for flat, ball, bull, drill, chamfer), `starter_library`, the library file
  (`export_library`, `read_library`, `same_tool`, `merge_tools` with T-number renumbering and the numbers-run-out
  refusal), the saved library and tool cribs over a `Storage` callback (`saved_library`, `save_to_library`,
  `remove_from_library`, `saved_cribs`, `save_crib`, `rename_crib`, `delete_crib`, `import_crib`, the damaged-store
  keep). `cam_holder` ports the holder record reader only. Checked against the JS under Node by
  `tests/asm_cam_tools_oracle.mjs` and `tests/cam_tools_oracle.rs` (16 FNV-1a hashes, 12 tests). Spec gap: generated
  tool ids come from a counter, not `Math.random()`. Open (slices 2/6–6/6): the rest of `cam-holder.js`, `cam.js` (the
  study model and `readStudy`, so `part.rs` still refuses files carrying `studies`), `cam-paths.js`, `cam-postdef.js`,
  the workspace panels and the Manufacture commands.

## 2026-12-20 — roadmap SP.3 wording

- **SP.3 (SerenityOS port): the "Rust test version" wording is removed.** Window titles, the SerenityOS and Linux menu
  descriptions, NOTICE, Cargo descriptions and the remaining comments/error text now say CadCraft or "the test
  version"; the visible chip was already removed by FP14.97.
## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 168

- `FP14.modelcraft.168`: **Radiance HDR writer** (`exr/hdr.js` `isHdr`, `writeHdr`): new `cc_m3d::exr_hdr` with `is_hdr`
  and `write_hdr` (RGB or RGBA input stride, 3 or 4 channels, optional RLE): the `#?RADIANCE` header, `toRgbe`
  (largest-component exponent with the ceil(log2)/2^e correction, e ≤ 127, mantissas floored at 256/2^e, non-finite →
  255, ≤ 1e-32 → 0), flat rows when RLE is off or width < 8 / ≥ 0x8000, and per-channel new-RLE rows otherwise (runs
  of 3+, literal codes up to 128), with the JS `bad_image` `size or data` refusal. `exr_write::bad` is now crate-visible.
  JS-oracle test `exr_hdr` (16 cases byte-exact: RGB/RGBA RLE and flat, widths 7/8/9/16/140, run/literal mixes,
  negative values, five refusals, isHdr samples). Passing. Open: the HDR reader, `pt_output::exr_bytes` /
  `write_render_file`; then `pt-wgsl`, USD/ACIS/IFC/3DM/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 167

- `FP14.modelcraft.167`: **EXR writer and PIZ encoder** (`exr/exr.js` `writeExr`, `exr/piz.js` `pizEncode`): new
  `cc_m3d::exr_write` writes one-part OpenEXR files: header magic and version flags (tiled / long names), channel list,
  compression, data and display windows from width/height/origin, line order, pixel aspect, screen window, optional
  tiles and the caller's attributes through every `writeAttr` type the JS writer knows; channel validation and the JS
  `bad_image` English messages. Scanline and tiled blocks with half/float/uint samples; compression none, rle, zips, zip
  (predictor + zlib level 1) and PIZ (bitmap/LUT range table, 2D Haar wavelet with wenc14/wenc16, canonical Huffman
  with the zero-run code table and run-length pseudo-symbol, `Bits` writer); a block that does not shrink is stored
  raw. `piz_encode` is public for other writers. JS-oracle test `exr_write` (37 cases byte-exact: five compressions on
  float RGB, four on RGBA half, uint channels, tiled zip/piz and tiles with decreasing line order, decreasing scanline
  including a 36-row image, origin + display window, every attribute type, long channel/attribute names, channel name
  sorting, PIZ runs/ramp/float cases, and 14 exact refusals). Passing. Open: the HDR writer, `pt_output::exr_bytes` /
  `write_render_file`; then `pt-wgsl`, USD/ACIS/IFC/3DM/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 166

- `FP14.modelcraft.166`: **Keep-copy scheduler** (`render/keep-copy.js` `createKeeper`): `cc_m3d::keep_copy` adds `Keeper`
  with `create_keeper(now, set_timer, clear_timer)` and `state` (on/running/queued/file/format/when/secs/pause/widened/
  lastAt/error/writes), `subscribe`/`unsubscribe`, `start` (cleanKeep validation and writer presence), `set_when`,
  `note_saved`, `note_changed` (pause timer at max(secs, widened) × 1000, each edit clearing and rescheduling),
  `write_now` (also resuming after a stop), `stop(reason)`, `forget`, `timer` and `fire_timer`. One write at a time; a
  change during a write queues exactly one more; a pause-mode write slower than the setting widens the pause; a failed
  write turns the link off with the reason (`write failed` when the reason is empty) and clears its timer; a successful
  write during a stop clears the error. The injected timer/clock hooks and `fire_timer` keep it headless-testable. JS-
  oracle test `keep_copy_keeper` drives the same scripted sequence as Node (29 state snapshots, 31 listener states,
  timer set/clear log, queued write, failure and recovery, pause widening 7 then 6, stop during write, setWhen,
  forget, unsubscribe). Passing. Open: the page's real-clock `keeper` singleton; then the EXR writer, `pt-wgsl`,
  USD/ACIS/IFC/3DM/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 165

- `FP14.modelcraft.165`: **Render engine registry half** (`render/engines.js`): `cc_m3d::engines` adds `clean_engine_opts`
  (typed select/number/check/text fields, JS `Number`/`String`/truthiness coercion, min/max clamping with `??` semantics,
  control-character stripping and a 200 UTF-16 slice; properties whose JS value is `undefined` are omitted),
  `validate_engine` (problem codes `not_object`, `bad_id`, `gpl_program`, `no_name`, `bad_kind`, `bad_where`,
  `no_available`, `no_render`, `no_send`, `bad_field` in JS order, with function presence supplied through `EngineFns`,
  duplicate/format/select-option field checks), `Availability`, `EngineEntry`, `RegisterOutcome`, `DescribeRow`, and
  `Registry` (`register` with validation, built-in reservation, `{settings: [], queueable: kind === 'render', ...def}`
  storage and onChange; `unregister` refusing built-ins; `get`, `ids`, `resolve` with mode fallback; `describe` /
  `describe_with` computing `saveOnly`, `studio_only`, `unknown`, name/nameKey resolution and stable built-ins-first
  ordering). `create_registry` wraps the `fast` and `pt` built-ins. `EngineStorage` with `default_engine` and
  `save_default_engine` covers the localStorage default engine id. JS-oracle test `engines_registry` (15 cleanEngineOpts
  cases, 49 validateEngine cases, full web and studio registry logs incl. describe rows and onChange count, storage
  read/save sequence). Passing. Open: the `sharedRegistry` page singleton, the async available/render/send functions and
  engine-addon/engines-bridge; then keep-copy `createKeeper`, the EXR writer, `pt-wgsl`, USD/ACIS/IFC/3DM/raster,
  nodes/flow/compute/factory/plc/twin, live/XR/animation.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 164

- `FP14.modelcraft.164`: **Settings cleaning, scene presets, engine helpers and keep-copy** (`render/looks.js` part 2,
  `render/engines.js` helpers, `render/keep-copy.js`): `cc_m3d::looks` adds `clean_settings` (every DEFAULTS field with
  clamps, rounding, nearest camera stops and string control-character stripping; engineOpts 8×24 scalar map; mix and
  post through `pt_mix::clean_mix`/`pt_post::clean_post`; fog/volume/adaptive; `keepCopy`; `mixPresets` ≤ 20; IES
  ≤ 32 profiles; sun with the February day clamp; looks ≤ 512; disp ≤ 512 with `own:` rounding), `SCENE_KEYS`,
  `night_sun`, `apply_scene`, `scene_of`, `view_hints` and `default_scene`. `cc_m3d::engines` ports the pure helpers
  (BUILTIN, ENGINE_KINDS, WHERES, FIELD_TYPES, ENGINE_KEY, GPL_PROGRAMS, is_gpl_engine, clean_engine_id, engine_for,
  mode_for). `cc_m3d::keep_copy` ports WHEN, SECS_MIN/MAX/DEFAULT and `clean_keep`. JS-oracle test `looks_scenes`
  compares DEFAULTS, cleanSettings on none/empty/full/untrusted/sun-overflow inputs, cleanKeep, nightSun, applyScene,
  sceneOf, viewHints, defaultScene and the engine helpers. Passing (1/1). Open: engine registry
  (`validateEngine`/`cleanEngineOpts`/`createRegistry`), the keep-copy keeper scheduler, the EXR writer (`exr/exr.js`),
  `pt-wgsl.js`, USD/ACIS/IFC/3DM/raster, nodes/flow/compute/factory/plc/twin, live/XR/animation.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 163

- `FP14.modelcraft.163`: **Reference tracer media + caustic integration** (`render/pt-ref.js` over `packScene`): fixed
  `cc_m3d::pt_pack::assemble`'s two-level world-mesh selection to the JS `useOf` toggle quirk (an odd number of
  placements leaves the last placement truthy, an even number leaves null), so portals and emissive slots of a
  geometry shared three times match JS. New JS-oracle test `pt_ref_integration` builds a caustic scene (a dispersive
  gem-diamond cube, a diffuse cube and a thin glass cube sharing one geometry, ground, sun and a lamp → caustic block)
  and a media scene (fog + cloud grid volume) through `pack_scene`, then compares the packed buffer hashes, the caustic
  block read, radiance samples, render accum, `lightTrace` (64 and 128 direct paths) and toBytes against node's
  `packScene` + `makeTracer`. Passing: `pt_ref_integration`, plus regressions `pt_pack_scene`, `pt_pack_packscene`,
  `pt_ref` (4/4). Next: `pt_output` EXR tail (`exr/exr.js` writer), `pt-wgsl`.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 162

- `FP14.modelcraft.162`: **Packing scene front door** (`render/pt-pack.js` `packScene`): `cc_m3d::pt_pack` adds
  `SceneItem`/`SceneBounds`/`SceneIn`/`SceneOpts`/`PackSceneOut` and `pack_scene` — bounds centre/radius, material keys
  (ground 0, node-material baked layers with base/data/emit in order, library textures and image layers), the ground
  plane (120 R, lifted R·1e-4, `groundAt`), non-line items with shared-geometry identity, two-level instancing when
  allowed (baked emissive glow mesh with `0xffffffff` material, object-space mesh per geometry, per-placement
  material and object id, ground instance) and the one-level fallback with ground merged, `app_light_parts`, two-point
  levelling (`cameraWords` aspect), `volume_parts` and `assemble` with the light notes. JS-oracle test
  `pt_pack_packscene` compares eight scenes (two-level, one-level, clip, image layer, node layers + emissive two-level,
  no ground/bounds, two-point + camera1, elements/lightMix/denoise/caustics) by array hashes, counts, keys, header,
  bounds, groups, objOfId and notes. Passing (1/1). With this the whole `render/pt-pack.js` is ported. Next:
  `pt-ref` media/caustic integration test, `pt_output` EXR tail, `pt-wgsl`.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 161

- `FP14.modelcraft.161`: **Packing app light parts** (`render/pt-pack.js` `appLightParts`): `cc_m3d::pt_pack` adds
  `AppLightParts` and `app_light_parts` — sky choice (unknown → clear), the night fallback when no sun and the sky is
  neither plain nor HDRI, the env gradient (`I` 1.2 on plain, rotation degrees→radians, scale `2^envExposure`), the
  sun-up test and tinted sun, the physical Preetham sky (turbidity `|| 3`, 256×128 env map at 0.032, rotation 0, sun
  through `sun_transmittance` against clear 3.2), HDRI `env_from_image` 2048 or the `no_hdri` note, and IES profiles
  by lamp name (grids at 64×32; failures noted `ies:<code>:<name>`; lamps get their `ies` index). JS-oracle test
  `pt_pack_lights` compares thirteen cases including the env-map rgb hash, HDRI and IES grid hashes, sun vectors,
  lamp ies indices, night/sky/envI and notes. Passing (1/1). Open: `packScene`.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 160

- `FP14.modelcraft.160`: **Packing material front doors** (`render/pt-pack.js`): `cc_m3d::pt_pack` adds `LibLayer` +
  `lib_layer` (a library texture resampled to the 512 × 512 RGBA layer: rgb sRGB albedo, alpha `round(rough*255)`,
  the tex's real size) and `material_record` (the ground with white-sky plain colour, `mat:` library entries with
  gems' own index and Abbe dispersion, node-material `pbr` records, `img:` trailing `#rrggbb` or grey at rough 0.7,
  looks through `looks::look_for` with solid dispersion, and the default thin-walled glass mapping). JS-oracle test
  `pt_pack_material` compares sixteen 80-float records bit-for-bit (incl. a full textures `RecordTex` and a node
  material pbr) and six library layer hashes/sizes plus the glass no-layer case. Passing (1/1). Open: `appLightParts`,
  `packScene`.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 159

- `FP14.modelcraft.159`: **Material looks, skies and render helpers** (`render/looks.js` part 1, 0.5 RC.11, 0.7 RN.3/
  RN.4, 0.14 MW.521): `cc_m3d::looks` — the SKIES/NIGHT/LOOKS/DISPERSION tables and constants (MAX_SIDE, QUALITY, SIZES,
  MODES, MINUTES, VOLUME_KINDS/RES, CAM_FSTOPS/SHUTTERS/ISOS/BLADES, PROJECTIONS, IES limits, LIGHT_SCALE, SHADOW_LAMPS),
  `color_key`, `parse_dispersion`, `look_for` (settings look/disp, own look, fallback colour, and the JS quirk that an
  unknown chosen look is still reported by name while matte properties are used), `lamp_candela`, `lamp_at`, `halton`,
  `hemisphere`, `sun_disc`, `size_for` (view scales, fixed sizes, panorama/stereo/cube aspect and the 4096 clamp) and
  `basis`/`far_plane` delegating to the existing pt_pack implementation. JS-oracle test `looks`. Passing (1/1). Open:
  `cleanSettings`/scene presets (`engines.js`, `keep-copy.js`), then `materialRecord`/`libLayer`/`appLightParts`/
  `packScene`.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 158

- `FP14.modelcraft.158`: **Procedural material textures** (`render/textures.js`, 0.5 RC.11): `cc_m3d::textures` —
  `rng`, `hash2`, `fbm`/`fbm2` (and gain variants), the twelve generators (brick, planks, siding, shingles, stone with
  cells and ashlar, tile, concrete with ties, block, grass, stucco, seam, gravel) and `make_texture(spec, size)` over
  `TexInput` (library `TexSpec` conversion, option overrides with JS `||`/`??` rules, real-shape aspect, `16..1024`
  size clamp, `>>> 0` seed, unknown kind error), with `Uint8ClampedArray` rounding and f32 height/roughness. JS-oracle
  test `textures` (rng/fbm/fbm2 values, all 30 library textures at 16 px with exact FNV hashes of albedo/height/rough,
  ten at the default 256 px, brick-red pixels, twelve synthetic specs, clamping, aspect, zero/missing seed and the
  unknown-kind refusal). Passing (1/1). Open: `looks.js`, `materialRecord`/`libLayer`/`appLightParts`/`packScene`.

## 2026-12-21 — ModelCraft forward-port to 0.14.0: slice 157

- `FP14.modelcraft.157`: **Material library** (`render/materials.js`, 0.5 RC.11/RC.7, 0.7 MT.1/MT.6, 0.14 MW.521):
  `cc_m3d::materials` — `CATEGORIES`, `MATERIALS` (35 entries: 30 textured `TexSpec` entries with kind/colour/mortar/
  real size/seed and kind options, two glasses, gem-diamond with index 2.417 and Abbe 55, two metals; rough/metal/
  glass/bump), `material`/`is_material_id`, the open file's node materials (`set_document_materials` skipping library
  ids and keeping an empty id as the JS Map does, `document_materials`, `on_materials_changed`/`off_materials_changed`,
  `material_layers` returning `MaterialLayers` with base/data/emit, size, flags, mapping, sharpness and normal
  strength), decals (`set_document_decals`/`document_decals`) and `planar_uv`/`planar_uvs`. Canonical-JSON JS-oracle
  test `materials` (table fields and every texture spec, library lookup, document entries/listeners/layers/decals and
  the planar UV cases incl. the NaN zero normal). Passing (1/1). Open: `textures.js`, `looks.js`,
  `materialRecord`/`libLayer`/`appLightParts`/`packScene`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 156

- `FP14.modelcraft.156`: **Earcut circular-hole oracle** (`app/earcut.js`, 0.7 MD.1): the `cc_m3d` earcut oracle test
  (`m3d/tests/earcut.rs`) gains a square with a 12-point circular hole (`earcut(&circ, &[4])`), matching the JS
  earcut output: 48 indices (16 triangles), every triangle counter-clockwise, total area 0.97 =
  1 − 0.5·12·0.1²·sin(2π/12). Guards the hole-bridge queue fix (`getLeftmost`) landed with `.118`. Passing (1/1).

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 155

- `FP14.modelcraft.155`: **Packing scene front doors** (0.7 RN.1; RENDER-SPEC § 6): `cc_m3d::pt_pack` adds —
  `GeometryData`/`BakeItem`/`Plane`/`Baked` + `bake_triangles` (indexed and non-indexed geometry, drawRange, matrix
  and inverse-transpose normals, Sutherland–Hodgman section planes, look and obj per triangle, f32 output as the JS
  Grow arrays), `mesh_records` (12-float RENDER-SPEC records with material/object words, 16-float shading attributes
  with face-normal fallback and uv), `InstIn`/`LightParts`/`VolParts`/`PackedOut`/`AssembleIn` + `assemble`
  (build_scene + pack_v2, slot-order attributes, material records, emission_of, emissive triangle lights in world
  space, thin-sheet glass offsets/world slots, portals_from, build_lights, light-word offset, texture layers,
  maxBounces, header camera/sky/motion words, camera_words and auto-focus, light groups and render elements, the
  caustic block, the volume block merge, counts/keys/bounds/objOfId), `pack_bench`/`BenchScene`/`BenchEnv`/`BenchSun`/
  `BenchMaterial` (bounds, flat normals, uniform/gradient/black environment, sun, openpbr_record, instances,
  assemble), and `volume_parts` (fog, cloud/plume/file grids, place_box, missing fields as JS NaN). Canonical-JSON
  JS-oracle test `pt_pack_scene` (bakeTriangles × 6 incl. lines, missing geometry, drawRange, planes and ids;
  volumeParts × 8 incl. fog, cloud, plume, file, missing data and bad colours; assemble × 7 incl. elements +
  lightMix, caustics, denoise, instances, media, motion + DOF + night; packBench × 3 uniform, gradient + sun and
  black). Fixed the light-tree region size in `build_lights` to `count.max(1) * 16` (JS `buildLightTree([])` returns
  one zero node, 16 floats). Passing. Open: `packScene`, `appLightParts`, `materialRecord`/`libLayer` (need
  looks.js/materials.js/textures.js and three geometry adapters), then `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 154

- `FP14.modelcraft.154`: **Packing core** (0.7 RN.1; RENDER-SPEC § 6): `cc_m3d::pt_pack` ports the DOM-free core of
  `render/pt-pack.js` — `Param`/`RecordTex`, `OPENPBR_DEFAULTS` + `record_from` (all parameter clamps and defaults,
  string/number coercion, texture base/data/emit layers, the THIN/BASE/ROUGH/NORMAL/METAL/OPACITY/EMIT flags, layer,
  scale, mapping, sharpness and normalStrength words), `finish_record` (modulatedEta, coat E_F, μt, Cauchy B),
  `openpbr_record` (hex colours and the `thin_walled` alias), `emission_of` (glow/thin/sheet/L), `basis`,
  `portals_from` (plane-grouped rectangles with JS-number keys, area sort, 16 cap), `build_lights` (point/spot/area/
  disc lamps with colour, lumens, direction, size and IES profiles; TRI/TRI2 lights skipping zero area; the gradient
  or map sky; the sun; pick shares; the light tree packed into ldat; IES grids; map and CDFs; portals; RN.6 light
  groups and group words; meta words; the ldat layout and header words), `far_plane`, `invert4` and `set_camera`
  (level camera, far plane + inverse projection, camera words, motion). Canonical-JSON JS-oracle test `pt_pack`
  (recordFrom × 10 incl. clamps, strings and texture layers, finishRecord × 3, openpbrRecord × 4, emissionOf × 6,
  portalsFrom × 3 pane sets, buildLights × 2 incl. every lamp kind, IES, triangle lights, portals, gradient and map
  skies and groups; invert4/farPlane × 3; setCamera × 5 incl. two-point + motion + parallel + equirect + kept focus).
  Passing. Open: the three.js geometry baker (`bakeTriangles`, `meshRecords`) and `packScene`/`appLightParts`/
  `materialRecord`/`packBench` (need looks.js/materials.js/textures.js), then `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 153

- `FP14.modelcraft.153`: **Reference path tracer** (0.7 RN.1; RENDER-SPEC § 3): `cc_m3d::pt_ref` ports
  `render/pt-ref.js` — `PackedRef`, `Tracer::new(pk, mask, caustics, measure)` (header counts, per-material params,
  SMOOTH via `anisoAlphas`, `Lights`, the sun cone, `Media` from a `VolBlock` over `ldat`, `Caustic` from
  `read_caustic`, `sceneFromV2`, light groups/elements/stride/lit/glow, `upAx`), `trace`, `transmit` (the wide tree
  walk with `sheetLeaf`/`instLeaf`, smooth thin-sheet Fresnel attenuation and opacity), `surface` (positions,
  geometric/shading normals through Rᵀ, uv, material, light index), `tex_surface` (BOX/TRIPLANAR choice with
  `hash4`, tangent frame, normal-map blend) + `tex_lookup`, `mat_at` (base/rough/metal/opacity/emission texture
  layers), `radiance` (camera via `camera_ray`, `lamp_hit`, environment, sun, NEE with MIS and the first bounce's
  category splits for elements, BSDF sampling, thin straight-through, opacity cut-out, Beer–Lambert, dispersion
  channel ×3, guides albedo/normal/depth/ids, light-group and emission/direct/indirect element accumulation, Russian
  roulette, media event/transmit and HG phase sampling), `light_path`/`light_trace` (RN.7 particles, specular
  chains, caustic connection, cut-out, dispersion, RR), `render` (spp, s0, x0..y1) and `to_bytes`. Canonical-JSON
  JS-oracle test `pt_ref` (the oracle builds a packed scene: ground quad + cube with seven PBR materials including
  thin glass, dispersive glass and a textured BOX material driven by a 512² RGBA layer; gradient sky, sun,
  point/spot/area lamps and two emissive triangle lights; physical camera with inverse projection; 4 × 3, 2 spp:
  six radiance samples, accum, aux for guides-only and all 10 elements with 3 light groups, `toBytes`, five
  trace/transmit rays and lightTrace with no caustic block). Passing. Open: `pt-pack`, `pt-wgsl`. Note: the media
  and caustic light-trace code paths are ported, but the oracle's header has `VOL_OFF` 0, so a packed
  volume/caustic-block integration test is still pending.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 152

- `FP14.modelcraft.152`: **Compute BVH (core, wide, scene)** (0.7 CU.4; RENDER-SPEC § 6.3): three modules port
  `compute/bvh-core.js`, `bvh-wide.js` and `bvh-scene.js` — `cc_m3d::bvh_core`: `DEFERRED`, `f32down`/`f32up`
  (outward f32 rounding), `tri_boxes`, `BuildOpts` + `build_tree` (binned SAH over primitive boxes, iterative stack,
  longest or all axes, deferAbove, leafMax, bins clamp 2..64, deterministic ties, centroid-equal slot split),
  `canonical` (depth-first child pairs), `refit`, `pack_v1`, `intersect_tri` (Möller–Trumbore double-sided; an
  out-of-range triangle index returns false as JS undefined reads do), `closest_hit`/`any_hit` (slab with f32 boxes
  × 1+4e-7, nearest-child stack) and `sah_cost`. `cc_m3d::bvh_wide`: `WORDS` 16, `Wide` (raw u32 words shared with
  f32 bits), `to_wide` (4-wide collapse of the largest inner children, quantized child boxes with 8-bit offsets and a
  per-axis power-of-two scale, f32-conservative ql/qh loops, nodeOffset/primOffset), `child_info`, `decode_child`,
  `refit_wide` (bottom-up re-quantize; short primBoxes read as NaN), `Ray`/`Stack`/`new_stack` and `traverse_wide`
  (near/far sort, leaf callback, any early out). `cc_m3d::bvh_scene`: `inv_affine_rows`, `world_box`,
  `Instance`/`MoveInstance`/`Blas`/`Scene`, `build_scene` (one or two levels, canonical BLASes, TLAS maxLeaf 2,
  slot-ordered triangles, instance rows and words 12..15 with material override), `scene_hit` (tri leaf,
  instance-local rays, mesh/tri/inst/instSlot), `scene_occluded`, `move_instances` (mesh check, world boxes, TLAS
  refit, inverse rows), `refit_mesh`, `header_words`, `scene_buffers`, `scene_view`, `pack_v2`, `scene_from_v2` and
  the JS error messages. Canonical-JSON JS-oracle test `bvh_compute` (f32down/up 18 values, triBoxes, intersectTri
  8 rays × 4 triangles, 42 tree builds across 7 box sets × 8 option sets with canonical/refit/packV1/sah,
  closestHit/anyHit 9 rays, wide cases tri0/many/empty/one with childInfo/decodeChild/traverseWide/refitWide,
  one-level and two-level scenes with summary, 9-ray hits, occlusion, packV2, sceneFromV2, buffers/view,
  moveInstances, refitMesh and 7 error messages; a singular instance and invAffineRows). Passing. Open: `pt-ref`,
  `pt-pack`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 151

- `FP14.modelcraft.151`: **Render output** (0.7 RN.9; RENDER-SPEC § 7): `cc_m3d::pt_output` ports the DOM-free parts
  of `render/pt-output.js` (with `exr/zlib.js`'s deflate and `webm.js`'s crc32/zipStored) — `RENDER_FORMAT`,
  `RENDER_VERSION`, `MAX_RENDER_PIXELS`, the ACEScg chromaticities, `crc32`, `adler32`, `deflate_zlib` (zlib header
  0x78 0x01; stored blocks for level 0 or empty input, else one final fixed-Huffman block with LZ77 hash chains,
  15-bit head, 32768-entry prev, chain 48, max match 258, length/distance codes and extra bits, end-of-block code,
  byte align and big-endian Adler-32), `png_bytes` (signature, IHDR, one IDAT deflated at level 6, IEND; filter-0
  rows, 8 or 16 bits per channel, CRC-32 over type + data) and `png16` (`round(clamp01 × 65535)` through
  `png_bytes`), `group_channel` (with the JS `safe`: non-ASCII/UTF-16 → `_`, 60 cap, empty → `x`), `exr_channels`
  (R/G/B means or Σ, `samples` when raw; `albedo`/`normalDepth` guides scaled by the slot-0 count, Z's truthiness
  rule; `ids` objectId/materialId plus raw ids.inst/ids.set; albedo.R/G/B plus raw albedo.count; the other render
  elements through `elementNames`; each light group's `light_<key>.*` when aux exists and stride > nE),
  `zip_stored`/`unzip_stored` (stored entries only, CRC check, method ≠ 0 → `not_render`), and `read_render_file`
  (ZIP/entry checks, JSON, format, version `>= 1` else `damaged` and `> 1` → `too_new`, int32 w/h and the 8192² cap
  → `too_big`, EXR callback size match, required channel presence and length, nE only 2 or 10, group sanitising and
  the 8 cap, hasG, stride/aux reconstruction, wb clamp [0.01, 10], exposure clamp ±20, settings, meta app/created
  40-char slices and samples). Canonical-JSON JS-oracle test `pt_output` (groupChannel × 10, crc/adler, deflate × 5
  including a 70,000-byte stored stream, PNG × 6 including 16-bit and a 32 × 16 LCG image, png16 with NaN and
  out-of-range values, exrChannels × 8 layer records in both raw and mean modes, readRenderFile × 28 files including
  minimal, guides + groups + clamps, all elements, groups without channels, bad elements, version string, settings
  null/array, 10 groups and every refusal code). Passing. Deferred to the EXR slice (evidence: `exrBytes` and
  `writeRenderFile` call `exr/exr.js` `writeExr`, not ported yet): `exrBytes`, `writeRenderFile`. Open: `pt-pack`,
  `pt-ref`, `pt-wgsl`, the EXR writer.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 150

- `FP14.modelcraft.150`: **Lights** (0.7 RN.3; RENDER-SPEC § 5.2, § 5.3, § 6.5, § 6.8): `cc_m3d::pt_lights` ports
  `render/pt-lights.js` — `Lights::new(header, ldat, materials)` reads the header words and `ldat` records, meta,
  the light-tree nodes (as `pt_lighttree::Node`), the frames about each light's axis (SUN: direction; others: rec
  8..10, pole fallback) and the map frame turned by `ENV_ROT`; `env_pixel` (θ from up, φ from e1 toward e2),
  `env` (kind 1: map texel × `ENV_SCALE`; else the gradient (hor + (zen − hor)·z^0.6) / (hor + (gnd − hor)·(−z)^0.4)
  × envI), `env_global_pdf` (1/(4π) or marginal × conditional × MW·MH / (2π² sin θ)), `env_global_sample` (uniform
  sphere or CDF binary search + fractional cell), `portal_pdf` (ray through each portal rectangle → t²/(A|dn|),
  averaged over portals), `env_pdf` (half global + half portal when portals exist), `env_sample` (portal half when
  `uRest < 0.5`), `pick` (sky share, sun share, then the tree by `importance` walking with u rescaled and clamped at
  0.99999994; the shared pick object keeps u on an early return as JS does), `pick_prob` (image bits/depth walk),
  `spot_fall` (smoothstep between `c0` and `cos(acos(c0)(1 − rec15))`), `ies_mul` (`grid_lookup` over the 64 × 32
  profile in the F1/F2 frame), `sample` (SUN cone with radiance E/Ω, AREA/DISC/TRI/TRI2 by area with the emission
  of `pt_bsdf::emitted` for emissive triangles, POINT/SPOT by the cone the sphere subtends with the disc distance and
  spot × IES factor), `pdf` per kind, `lamp_hit` (the tree as a ray BVH: slab test, sphere lamps, one-sided
  area/disc rectangles, stack of 64), `factor`, `emit` (RN.7 caustic particles: sun disc around the scene centre ×
  1.05 R, sphere lamp cone/IES with α = Le π r² f ω, surface cosine-weighted about the emitting side with the TRI2
  side pick, α = em π A (×2 for TRI2)) and `group_of` (meta word 3). Canonical-JSON JS-oracle test `pt_lights`
  (two packed light sets built by `pt-pack.js` `buildLights` — a map sky with rotation and scale, one portal, an
  IES profile, SUN/POINT/SPOT/AREA/DISC/TRI/TRI2/ENV, and a gradient sky with one point lamp and no sun — with the
  material params and emitted radiance from `pt-bsdf.js`; all light records, groups, factor, pick on 10 u values at
  2 points, pickProb for every light, env, envPdf, sample over 5 u triples, pdf over 5 directions × 3 distances,
  lampHit on 12 rays, emit on 4 u tuples per light). Passing. Open: `pt-pack`, `pt-output`, `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 149

- `FP14.modelcraft.149`: **Denoiser** (0.7 RN.5): `cc_m3d::pt_denoise` ports `render/pt-denoise.js` (the CPU path and
  everything the GPU path shares) — `WEIGHTS_SPEC`, the PU curve (`pu_forward`/`pu_inverse`/`pu_norm`), `LAYERS`,
  `read_tza` (TZA magic 0x41d7, version 2, table offset, tensor count ≤ 256, names ≤ 128 bytes, dims 1..4 and
  ≤ 4096, half or f32 data ≤ 2^22, every layer present with a 4-D weight, 9 input channels and 3 output channels,
  the `small` flag), `autoexposure` (key 0.18 over the log-average luminance in 16 × 16 bins, Rec.709 weights),
  `prepare` (colour clamped to [0, 65504] × scale through the PU curve ÷ `puForward(65504)`, albedo clamped to
  [0, 1], normals mapped to [0, 1], channel-major 9 · w · h), `finish` (inverse curve ÷ scale), `Map` with `conv`
  (3 × 3 zero padding, bias, ReLU), `pool` (2 × 2 max), `up_concat`, `unet` (enc_conv0, four conv+pool stages,
  enc_conv5a/b, four up-concat dec stages, dec_conv0), `Tile`/`tiles_for`/`tile_input` (zero-padded to multiples of
  16)/`place_tile`, and `denoise_cpu` (tiles through the U-Net, then `finish`). `cc_m3d::exr_util` adds the
  half-float pieces of `exr/util.js`: `half_table` (65,536-entry table built on first use), `half_to_float` and
  `float_to_half` (round to nearest even, overflow → ±Inf). Canonical-JSON JS-oracle test `pt_denoise` (half table
  hash/sum/nans/at, `floatToHalf` 18 values, constants, PU samples, crafted TZA tiny/half/large and 15 refused
  files, autoexposure/prepare/finish, `tilesFor` on five layouts, `tileInput`/`placeTile` on 20 × 12, `unet` on
  16 × 16 and 32 × 16, `denoiseCpu` on 20 × 12). Passing. Deferred as page/worker-only: `weightsUrl`, `loadWeights`,
  `loadNet` (fetch / import.meta.resolve), `denoisePool` (compute pool and `pt-denoise-job.js`),
  `pt-denoise-gpu.js` (WebGPU). Open: `pt-lights`, `pt-pack`, `pt-output`, `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 148

- `FP14.modelcraft.148`: **Caustics by light tracing** (0.7 RN.7; RENDER-SPEC § 3.3, § 6.9): `cc_m3d::pt_caustic` ports
  `render/pt-caustic.js` — `CAUS` (DIM0 0x200000, STRIDE 64, FIXED 1048576, MAX_PATHS 262144, MIN_PATHS 4096, FLAG
  4), `CausticLights`, `caustic_block` (flux per light kind with `hasSun` and the sun radius: SUN π(1.05R)², POINT
  4π·0.7, SPOT 2π(1 − cos)·0.7, AREA, DISC, TRI and TRI2 ×2; only positive finite emitters; the projection, scale-safe
  world → view rows, the eye, pixel area (4/(P0·P5) perspective, (2/P0)(2/P5) orthographic), kind, count, paths
  clamped to max(4096, min(262144, round(w·h/2))), emitter ids in u32 words and the cumulative flux CDF ending at 1;
  None without emitters or with P0/P5 ≤ 0) and `read_caustic` (`Caustic`: `emitter`, `cdf`, `pick` (binary search
  over the CDF) and `connect` (projection and NDC bounds, pixel floor, perspective dist/dir/w = 1/(d² cos³θ · Aj),
  orthographic dist/dir/w = 1/Aj)). Canonical-JSON JS-oracle test `pt_caustic` (CAUS, nine causticBlock cases —
  hasSun false, orthographic, a scaled camera, no emitters, bad P0 and P5, 1×1 and 2000×2000 — readCaustic fields,
  emitters and cdfs on three blocks, pick on eight u values, connect on nine points for perspective, orthographic and
  the offset-0 block). Passing. Open: `pt-lights`, `pt-denoise`, `pt-pack`, `pt-output`, `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 147

- `FP14.modelcraft.147`: **Participating media** (0.7 RN.7; RENDER-SPEC § 3.1, § 6.9): `cc_m3d::pt_volume` ports
  `render/pt-volume.js` — `VOL` (MAX_GRIDS 4, HEAD 16, REC 32, MAX_VOXELS, DIM0, SHADOW_DIM0, STRIDE, MAX_DRAWS
  2048, FOG/MEDIA/CAUSTIC flags), `fog_sigma` / `visibility_of` (3.912 / V), `hg_phase`, `hg_sample_cos`, `place_box`
  (the frame about `up`, yaw, world → object rows, size), `FogSpec`/`GridSpec`, `VolBlock` (32-bit words carrying f32
  floats and raw u32 ints as § 6.9 lays them out), `pack_volumes` (grid filter and 4 cap, voxels cap →
  volume_too_big, flags, fog words, up, caustic offset and data, per-grid rows/counts/offset/albedo/g and data floored
  at 0 with its max, scale, max), `Media` (`Media::new`, `grids`, `fog`, trilinear cell-centred `rho`, `to_obj`,
  `sig_grid`, `gather` for the fog plane and each box with insertion-sorted breakpoints, `event` delta tracking with
  component pick among fog and grids under MAX_DRAWS, `transmit` = fog exact + ratio tracking, `sigma_at`),
  `CcvolError`/`Ccvol`, `write_ccvol`, `read_ccvol` (CCVL magic, version, dtype 0/1, nx/ny/nz, ρmax, voxel cap →
  too_big, length mismatch → damaged, non-finite floats → 0), `cloud_grid` and `plume_grid` (h3 hash, vnoise, fbm,
  normalise). Canonical-JSON JS-oracle test `pt_volume` (VOL, fogSigma, hg and hgSmall, five placeBox boxes, eleven
  packVolumes cases including caustic, filtering and volume_too_big, six media cases with sigmaAt, eight rays × seeds
  for event and transmit, ccvol write/read plus twelve refused files, cloud and plume grids at 8/5/12). Passing.
  Open: `pt-caustic`, `pt-lights`, `pt-denoise`, `pt-pack`, `pt-output`, `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 146

- `FP14.modelcraft.146`: **Light mixing and render elements** (0.7 RN.6; RENDER-SPEC § 7): `cc_m3d::pt_mix` ports
  `render/pt-mix.js` — `SHOW` (the 14 views), `MAX_PRESETS` (20), `MixGroup`/`MixEntry`/`MixMap` (ordered like a JS
  object), `mix_key` (lamp name or kind), `clean_mix` (object check, key length ≤ 130, group filter, '#rrggbb' colour
  or '#ffffff', stops rounded to 0.1 and clamped to ±6, `on !== false`, at most 64 entries), `is_plain_mix`,
  `mix_gains` (hex_to_ap1 tint × 2^stops; off → 0), `hash_color` (imul hash for the objects/materials guides),
  `mixed_linear` (the mixed picture in linear AP1 with per-group f32 accumulation) and `compose` (light path:
  beauty / noisy / unknown or no aux; the mix only when non-plain; `denoised` or a `denoised_mix` keyed by the mix's
  JSON standing in for the beauty; otherwise the accum mean; through pt-post with wb, exposure, post and LUT; guides:
  albedo as AP1 → Rec.709 → sRGB without view transform, normals 0.5 + 0.5n, depth 1 − d/depthMax through
  linearToSrgb, objects/materials as hashed ids; 8-bit bytes always). Canonical-JSON JS-oracle test `pt_mix` (mixKey
  on six groups, cleanMix on 11 inputs plus one with groups, isPlainMix, mixGains on four mixes and the empty group
  list, mixedLinear on two mixes, compose on 21 cases including denoised, denoisedMix match and mismatch, LUT, float
  and every guide). Passing. Open: `pt-volume`, `pt-caustic`, `pt-lights`, `pt-denoise`, `pt-pack`, `pt-output`,
  `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 145

- `FP14.modelcraft.145`: **Post and colour** (0.7 RN.8; RENDER-SPEC § 2, § 7): `cc_m3d::pt_post` ports
  `render/pt-post.js` — `VIEWS`, `STREAKS`, `PostSettings` (the `POST_DEFAULTS`), `clean_post` (finite-number
  clamps and rounding: contrast ±0.5, highlights/bloom/glare/vignette 0…1, bloomSize 0.005…0.1, lutStrength 0…1,
  streaks in {4, 6, 8}, lutName with control characters stripped and 120 characters, view in `VIEWS` else aces),
  `is_plain_post`, `view_transform` (aces = `aces_filmic`; agx = Rec.2020 inset, log2 encoding over
  [−12.47393, 4.026069] stops, the polynomial sigmoid, outset, 2.2 power, back to Rec.709; filmic = Hable's curve
  divided by hable(11.2); standard = clamp; unknown → aces), `blur` (three box passes per axis, edges clamp),
  `bloom_pass` (three dyadic blurs, energy preserving), `glare_pass` (streaks from values above 1 with exponential
  fall-off; out-of-range typed-array reads/writes follow JS semantics) and `post` (AP1 × white balance → Rec.709 ×
  2^exposure → bloom/glare → vignette → highlight knee → contrast power → view transform → sRGB → LUT → RGBA bytes
  or float). Canonical-JSON JS-oracle test `pt_post` (cleanPost on ten inputs, isPlainPost on eleven, viewTransform
  for five kinds × nine colours, bloomPass ×4, glarePass ×4 on the JS image literal, post ×11 covering default,
  agx+wb+exposure, filmic, standard, contrast+highlights+vignette+bloom+glare, float output, LUT strength 0 / 0.7 /
  1, raw null settings and an agx float case). Passing. Open: `pt-mix`, `pt-volume`, `pt-caustic`, `pt-lights`,
  `pt-denoise`, `pt-pack`, `pt-output`, `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 144

- `FP14.modelcraft.144`: **Adaptive sampling and .cube LUTs** (0.7 RN.7 / RN.8; RENDER-SPEC § 3.2). `cc_m3d::pt_adapt`
  ports `render/pt-adapt.js`: `PASS` (4), `FLOOR` (0.02), `min_passes` (`min || 16`, at least four passes), `Adaptive`
  (active mask, count, `update` judging each active pixel from the AP1 luminance of its accumulation: pass mean
  m = ΔY/ΔN, S1/S2 accumulators, J = round(N/4), μ, v, se, converged when se ≤ noise·(μ + FLOOR)) and
  `run_adaptive` (passes of PASS samples until converged or spp, with an optional initial accumulation).
  `cc_m3d::exr_cube` ports `exr/cube.js`: `CubeError` (`damaged`, with the English `ccexr.cube.*` sentences and
  `{fill}` substitution; the page's i18n catalog is not consulted), `Cube`, `read_cube` (line split, `#` comments,
  `TITLE` quoted or bare, `LUT_1D_SIZE` 2…65536 and `LUT_3D_SIZE` 2…256, `DOMAIN_MIN`/`DOMAIN_MAX`,
  `LUT_*_INPUT_RANGE`, unknown keywords collected into one skipped note, 1D rows then 3D rows; errors for no size,
  bad size, bad line, wrong count, keyword after rows, impossible domain), `write_cube` (7 significant digits as
  `toPrecision(7)` then JS number text, quotes in the title → `'`, DOMAIN lines only when non-default), `identity_cube`,
  `apply_cube` (1D shaper first when present, clamp01 with NaN → 0, trilinear by default and tetrahedral) and
  `apply_cube_to_image`. Canonical-JSON JS-oracle test `pt_adapt_cube` (minPasses including null, makeAdaptive
  over 8 passes with a mock tracer, defaults, a no-progress update, runAdaptive in two cases with call logs, six
  readCube texts with their writeCube output, 17 refused files with messages, two identity cubes, applyCube on three
  tables including NaN and out-of-domain inputs, applyCubeToImage on 4- and 3-channel buffers). Passing. Open:
  `pt-post` (now unblocked by `apply_cube`), `pt-mix`, `pt-volume`, `pt-caustic`, `pt-lights`, `pt-denoise`,
  `pt-pack`, `pt-output`, `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 143

- `FP14.modelcraft.143`: **Many-light sampling tree** (0.7 RN.3; RENDER-SPEC § 5.2, § 6.5): `cc_m3d::pt_lighttree` ports
  `render/pt-lighttree.js` — `NODE_FLOATS`, `LightItem`, `Node` (the 16-float layout as fields: bounds, power,
  orientation cone, θe, child/light index and flags with leaf and two-sided bits, f32-rounded as the Float32Array
  stores them), `LightTree` (nodes, bits, depth, leaf_of, count), `cone_union` (pbrt-v4's DirectionCone union
  including the opposite-axis and −1 cases), `build_light_tree` (iterative build; per-node bounds, power, cone and
  minimum cos θe; median split on the longest axis of the lights' centres with a stable tie-break; path bits, depth
  and leafOf; depth capped at 31), `importance` (pbrt-v4's LightBounds::Importance: bounding-sphere angle, inside →
  every direction, two-sided |cos|, cone differences, optional surface normal), `pick` (child probabilities ∝ each
  child's importance, u rescaled and clamped to 0.99999994, leaf light + pdf, None when no light reaches p) and
  `pdf_of` (walk by the light's path bits; mirrors the JS quirk that an out-of-range light returns 1 when the root
  has importance). Canonical-JSON JS-oracle test `pt_lighttree` (nine item sets — empty, one, two, three, five,
  eight, nine, zeroPower, coneOpposite — with each tree's bits/depth/leafOf/nodes, importance over every node ×
  3 points × 2 normals, pick over six u values, pdfOf for every light, and out-of-range lights). Passing. Open:
  `pt-adapt`, `pt-post`, `pt-mix`, `pt-volume`, `pt-caustic`, `pt-lights`, `pt-denoise`, `pt-pack`, `pt-output`,
  `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 142

- `FP14.modelcraft.142`: **Physical camera** (0.7 RN.4; RENDER-SPEC § 6.1 words 86–92, § 6.12): `cc_m3d::pt_camera`
  ports `render/pt-camera.js` — `PROJ`, `STEREO_IPD`, `ev100` and `camera_stops` (defaults 8, 1/125, 100; camera
  mode adds the settings' stops), `cct_to_xy` (1667…25000, both fits), `white_balance` (via XYZ → AP1, gains keeping
  luminance, 6500 K ±1 → [1,1,1]), `level_camera` (only proj[11] = −1 and |s| ≤ 0.97; rebuilt basis; frame shifted by
  P5 · tan α), `lens_point` (Shirley–Chiu disk, regular polygon of blades with rotation), `camera_words` (PROJ,
  LENS_R, FOCUS, BLADES, BLADE_ROT, STEREO_IPD as header words with f32 bit patterns; radius from DOF, f-stop and
  focal length), `write_motion` (word 91 = 1, the closing camera's world and inverse projection in words 96–127) and
  `camera_ray` (pinhole through the f32 header matrices, motion blend, thin lens with circle or polygon aperture,
  equirect/stereo/cube panoramas). Canonical-JSON JS-oracle test `pt_camera` (ev/stops, cctToXy, whiteBalance,
  six levelCamera setups, lensPoint, ten cameraWords cases, 26 cameraRay cases across seven header setups,
  writeMotion). Passing. Open: `pt-lighttree`, `pt-adapt`, `pt-post`, `pt-mix`, `pt-volume`, `pt-caustic`,
  `pt-lights`, `pt-denoise`, `pt-pack`, `pt-output`, `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 141

- `FP14.modelcraft.141`: **OpenPBR BSDF** (0.7 RN.2; RENDER-SPEC § 5.1), redone after the reset that lost the first
  attempt: `cc_m3d::pt_bsdf` ports `render/pt-bsdf.js` — the `P` params record and `params()` (record indices,
  clamps, the THIN flag, eta default, beer from mut), `eta_for` (Cauchy n(λ) per dispersion channel, front/back),
  `inside_of`, the lobe categories (`CAT_DIFFUSE`/`CAT_SPECULAR`/`CAT_TRANSMISSION`/`CAT_ALL`, `K_*`), `weigh` (the
  directional-albedo tables, coat-roughened specular roughness, coat darkening Δ with coatEF, layer weights, the nine
  lobe selection probabilities normalised, inside a solid → glass only), `coat_pass`, `spec_f`/`metal_f` (thin film
  per wavelength), `eval_bsdf` (fuzz, coat, metal with Kulla–Conty multiple scattering, dielectric specular, coupled
  glass reflection/refraction or thin sheet, subsurface, EON diffuse, masks, pdf), `sample_bsdf` (lobe pick,
  cosine/VNDF/delta sampling, mirror/refract, CAT tag, weight = f·cos/pdf) and `emitted` (under the coat).
  Canonical-JSON JS-oracle test `pt_bsdf` (16 material variants: params, etaFor, evalBsdf over sides × wo × wi,
  masks, sampleBsdf with several u triples, extra glass/sheet/sss samples, wo.z ≤ 0, emitted). Passing. Open:
  `pt-camera`, `pt-lighttree`, `pt-adapt`, `pt-post`, `pt-mix`, `pt-volume`, `pt-caustic`, `pt-lights`,
  `pt-denoise`, `pt-pack`, `pt-output`, `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 140

- `FP14.modelcraft.140`: **Physical sky and environment maps** (0.7 RN.3; RENDER-SPEC § 5.3): `cc_m3d::pt_sky` ports
  `render/pt-sky.js` — `optical_mass` (Kasten), `sun_transmittance` (Rayleigh × Ångström at 650/550/450 nm),
  `preetham` (Perez distribution from the Appendix A.2 coefficients, turbidity clamped to 1.7…10, zenith luminance
  and chromaticity matrices, xyY → XYZ → linear Rec.709, sun-at-or-above-horizon clamp, below-horizon colour), the
  equirectangular map convention (`frame` with rotation, `env_dir`, `env_pixel`), `bake_env_map`, `env_from_image`
  (box-filter down to ≤ max_w, non-finite texels skipped, negative values floored, Rec.709 → AP1), `env_tables`
  (marginal and conditional CDFs ∝ luminance · sin θ, total), `find_cdf`, `sample_env` (direction and solid-angle
  pdf), `env_pdf` and `lookup_env` (nearest pixel, the one the tables describe). Canonical-JSON JS-oracle test
  `pt_sky` (opticalMass, sunTransmittance, six Preetham skies including turbidity clamps and other up vectors,
  envDir/envPixel, two baked maps with checksums, envFromImage on synthetic images including a NaN texel and
  negatives, tables checksums, sampleEnv, envPdf, lookupEnv). Passing. Open: `pt-bsdf` (the first .140 attempt —
  the module and its test — was lost when a hardware reset zero-filled the recovery copy; the oracle survives as
  `oracle140_bsdf.json` and the port must be redone), `pt-camera`, `pt-mix`, `pt-volume`, `pt-caustic`, `pt-lights`,
  `pt-lighttree`, `pt-adapt`/`pt-post`/`pt-denoise`, `pt-pack`, `pt-output`, `pt-ref`, `pt-wgsl`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 139

- `FP14.modelcraft.139`: **IES photometric files** (0.7 RN.3; RENDER-SPEC § 5.2): `cc_m3d::pt_ies` ports
  `render/pt-ies.js` — `IesError` (`code` + `message`), `MAX_ANGLES`, `MAX_VALUES`, `MAX_TEXT`, `read_ies` (header
  formats LM-63-1986/1991/1995/2002 and IESNA91; keywords capped at 200 keys with 500-character values and space
  joining; TILT=NONE or TILT=INCLUDE with an angle count and two lists, any other TILT refused; the ten header
  numbers and three skipped; integer angle counts capped; type C only; vertical and horizontal angles strictly
  increasing and in range; candela scaled by the multiplier, floored at 0; flux > 0), `candela_at` (vertical range →
  0; rotational, quadrant, bilateral and full-set horizontal symmetry; bilinear), `profile_grid` (nTheta × nPhi
  f32 multiplier, candela · 4π / flux) and `grid_lookup` (acos → θ, φ wraps, bilinear). Canonical-JSON JS-oracle
  test `pt_ies` (five synthetic LM-63 files including TILT=INCLUDE with keywords, sixteen refused files with codes
  and messages, `candela_at` on four files, `profile_grid` checksums at 64×32 and 16×8, `grid_lookup` cases).
  Passing. Open: `pt-bsdf`, `pt-lights`, `pt-sky`, `pt-camera`, `pt-mix`, `pt-volume`, `pt-caustic`, `pt-pack`,
  `pt-output`, `pt-ref`, `pt-wgsl` and the rest.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 138

- `FP14.modelcraft.138`: **Path-tracing scattering, blue noise and albedo tables** (0.7 RN.2): three modules join
  the render layer in `cc_m3d`. `pt_ggx` ports `render/pt-ggx.js`: `LAMBDA_NM`, `fr_dielectric`, `schlick`, `f82`,
  `f82_avg` (μ̄ = 1/7, F82_K), `modulated_eta`, `thin_film` (Airy sum; a metal base with phase π when metal_r ≥ 0),
  `aniso_alphas`, `ggxd`, `ggx_lambda`, `ggx_g1`, `ggx_g2`, `ggx_dv`, `sample_vndf` (Heitz 2018), `refract` (Snell,
  writing out only on success), `charlie_d`, `charlie_v`, `eon_albedo`, `eon_avg` and `eon_eval`. `pt_sampler`
  ports `render/pt-sampler.js`: `BN_SIZE` 64, the 32-bit RNG, `void_and_cluster` over a toroidal Gaussian kernel,
  `blue_noise` (cached 64 × 64 × 4 mask, seeds 1 + c·7919, `libm::exp` so the mask matches V8) and `sample`
  (d < 45: additive recurrence rotated by blue noise in 32-bit fixed point; else the PCG hash). `pt_tables` ports
  `render/pt-tables.js`: `N_SPEC` 16, `N_COND` 32, `N_FUZZ` 32, `Q` 256, the `TABLE_LAYOUT` offsets/sizes,
  `TABLE_FLOATS` 6176, `tables()` (Hammersley/VNDF quadrature into cached f32 words), `lookup_spec` (trilinear),
  `lookup_cond` / `lookup_fuzz` (bilinear) and `lookup_cond_avg`. Canonical-JSON JS-oracle test
  `pt_ggx_sampler_tables` (every ggx function on sample inputs including negative cosines and total internal
  reflection; the mask's checksum, first/last bytes and `sample()` cases; the tables' length, checksum, first
  entries and lookups; negative zero canonicalised as JSON does). Passing. Open: `pt-volume`, `pt-caustic`,
  `pt-ies`, `pt-bsdf`, `pt-lights`, `pt-sky`, `pt-camera`, `pt-mix`, `pt-pack`, `pt-output`, `pt-ref`, `pt-wgsl`
  and the rest of the render layer.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 137

- `FP14.modelcraft.137`: **Path-tracing spec constants** (0.7 RN.1; RENDER-SPEC): `cc_m3d::pt_spec` ports
  `render/pt-spec.js` — `SPEC_VERSION`, `MAGIC`, `HEADER_WORDS`, the float counts, `TEX_SIZE`, `SUN_HALF_ANGLE_DEG`,
  `MAX_LAMPS`, `RR_START`, `MIN_ALPHA`; the tables `LIGHT`, `HW` (RN.3/RN.4/RN.6 header words), `MAX_GROUPS`,
  `ELEMENTS` / `ELEMENT_COUNT` / `GUIDE_COUNT`, `GROUND_OBJ`, `IES_THETA` / `IES_PHI` / `PORTAL_FLOATS` /
  `MAX_PORTALS` / `MAX_TRI_LIGHTS`, `MAT_FLAG`, `MAPPING`, `TEXPROJ_DIM0`, `HDR_FLAG`, `DIMS`, `LIGHT_SCALE`; the
  row-major matrices `REC709_TO_AP1`, `AP1_TO_REC709`, `ACES_IN`, `ACES_OUT` with `mul3`; `srgb_to_linear` /
  `linear_to_srgb`; `hex_to_ap1` (bad text → neutral grey) and `rgb_to_ap1`; `aces_filmic` (× 2^stops / 0.6, the
  fitted curve, clamped); `display_pixel` (AP1 → Rec.709, white-balance gains, non-finite → 0, half-LSB sRGB
  bytes and 255); `pcg`, `hash4`; `R2_A`, `GOLD_A`, `alpha_for`, `u32_to_unit`. Canonical-JSON JS-oracle test
  `pt_spec` (every constant and table, `mul3`, sRGB, 11 hex inputs, `rgb_to_ap1`, `aces_filmic`,
  `display_pixel` including NaN and white balance, `pcg`/`hash4`, `alpha_for` for −1..25, `u32_to_unit`). Passing.
  The `pcg` / `MAPPING` / `REC709_TO_AP1` copies in `shading_lib` and `shading_bake` may now defer to this module;
  the existing tests are unchanged. Open: `pt-wgsl.js`, `pt-ref.js`, `pt-pack.js` and the rest of the path tracer
  and render modules.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 136

- `FP14.modelcraft.136`: **My objects folders** (0.14 MW.503): `cc_m3d::myobjects_folders` ports
  `myobjects/folders.js` — `DEPTH` (4), `PART` (40), `clean_path` (whitespace runs collapsed, each part 1–40
  characters, at most 4 levels, "" the top level, None when invalid), `base_name`, `parent_of`, `join`, `depth_of`,
  `within`, `clean_name`, `folder_paths` (the paths in use or empty with their ancestors, sorted case-insensitively
  as the JS `localeCompare` sensitivity base does for these names), `build_tree` ({path, name, children, objects},
  children and objects sorted by name), `objects_in`, `plan_move_object`, `plan_move_folder` (rename and move as
  one; errors folder/inside/exists/deep; changes, empties and the path map, identity when unchanged),
  `plan_drop_folder` (into a folder keeping its name), `plan_remove_folder` (objects up to the parent, inner folders
  up a level, the folder's empty entry dropped), `search` (name, maker, model, category and folder joined and
  lowercased; every word must match) and `still_empty`. Canonical-JSON JS-oracle test `myobjects_folders`
  (cleanPath/cleanName edge cases, the simple helpers, folderPaths with and without empties, the whole tree,
  objectsIn, all four plan families with map samples and errors, search, stillEmpty). Passing. Open: the
  browser-only my-objects pieces are deferred in gaps.md — `myobjects/keep-store.js` (IndexedDB `KeepStore`) and
  `myobjects/my-objects.js` (DOM panel, IndexedDB and the fetch API client).

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 135

- `FP14.modelcraft.135`: **Unit table and unit preferences** (0.7 UNITS): ModelCraft's `app/unit-table.js` and
  `app/unit-prefs.js` are byte-identical to BimCraft's copies (`diff -q`), so the verified BimCraft port came across
  into `cc_m3d` as `unit_table` (the generated 69-row `unit_data.rs`, `KINDS`, `BASE`, `UNITS`, `unit`, `units_of`,
  `factor`, `exact`, `to_base`, `from_base`, `convert` with temperature and slope rules, `angle_to_slope` /
  `slope_to_angle`, `unit_of_mark` with exact and case-sensitive rules, `read_number`, `parse` / `parse_to` with
  `ParseCode` empty/unit/number/bare, `format` for ft-in, dms, H:V and rise:run with marks and trimming,
  `by_insunits` / `insunits_of`; plus a new `unit_name(id, tr)` translation hook) and `unit_prefs` (`PREFS_KEY`,
  `CHANGE_EVENT`, `UnitPrefs::from_json` / `to_json`, `units_on`, `is_on`, `star_of`, `set_on`, `set_star`,
  `reset_units`, `choices`, `default_unit`; localStorage and the selects stay in the UI). `cc-m3d` gained
  `regex = "1"` (the dependency BimCraft's copy has; the lock gained one line) and `js::str_num`. Canonical-JSON
  JS-oracle test `unity` from ModelCraft's own JS files (all 69 rows, factor/exact/convert/toBase/fromBase, angle,
  37 marks, readNumber, 42 parse cases, 8 parseTo, 27 format, unitName, byInsunits/insunitsOf, prefs defaults and 13
  mutation steps with the stored JSON); the ported module's own 8 unit tests also pass. Passing. Open: the
  my-objects pure store; DOM/GPU-only items already deferred in gaps.md.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 134

- `FP14.modelcraft.134`: **Shared pure utilities** (0.12.1 / 0.14): `cc_m3d::undo_report` ports `undo-report.js`
  (EG.77's app side: `UndoReporter` — step_done, undone, redone, on_message for `undo.probe` and `undo.run` with
  step ids kept beside the stack depth, unknown/moved/failed rules and the `edit.done` posts);
  `cc_m3d::scale_factors` ports `scale-factors.js` (`SHRINK_MODES`, `parse_factor` with comma→point, whitespace
  strip, optional sign, percent and exponent, and the 1e-6..1e6 range; `parse_factors` with ';' or comma lookahead
  splitting; `shrink_factor` add/exact for 0 ≤ pct < 50); `cc_m3d::lumber_sizes` ports `lumber-sizes.js` (`LUMBER`,
  the 17 named softwood sizes with dressed metres, `LUMBER_TOL` = 1/32 inch, `lumber_for`);
  `cc_m3d::pinned_sizes` ports `pinned-sizes.js` (`PIN_AXES`, `pins_of`, `toggle_pin` in place dropping the key when
  empty, `clean_pins`, `pin_lines` with mmul/apply, the axis scale from the placement's own matrix and the outward
  direction); `cc_m3d::workspaces` ports the registry of `workspaces.js` (`ORDER`, `MODEL_GROUPS`, the built-in
  Model workspace, `register` with the JS's programmer-facing messages, `get`, `list` by ORDER rank then
  registration order, `workspace_of_cmd`; the markup helpers are not ported). Canonical-JSON JS-oracle test
  `shared134` (undo reporter sequences and the failing undo, parseFactor/parseFactors/shrinkFactor tables, lumber
  lookup, pins/toggle/clean/pinLines, the workspace registry with 20 error cases and stored defaults). Passing. Open:
  `unit-table.js`/`unit-prefs.js`, the my-objects pure store, `undo-hook.js` (needs the model), viewports, shell
  mount and workspace markup (DOM).

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 133

- `FP14.modelcraft.133`: **Decals** (0.7 MT.6): `cc_m3d::shading_decal` ports `shading/decal.js` — `LIMIT` (256 decals
  per file), `LIFT` (0.5 mm), `new_decal_id` ('d' + 8 base-36 digits from a supplied random source, retried while
  taken), `make_decal` (n made unit or +z, across direction level along walls / along X on level faces turned by rot
  degrees about n, size clamped 0.001..1000, depth max(0.01, min(w,h)/2), angle 70, name 80 characters),
  `clean_decal` (id `d` + 8 base-36, material `m` + 8 base-36, o/n/u three finite numbers under 1e7, n and u made
  unit, u made square to n, path of up to 32 strings (64 chars each) or integers, size pair clamped (default
  [1,1]), depth 0.001..100 default min/2, angle 1..89 default 70, name 80 chars), `decal_at` ([s, t] 0–1 inside the
  box and |z| ≤ depth), `decal_geometry` (triangles facing the projector within cos(angle), decal-space corners, box
  reject, six axis clips against a 12-corner scratch polygon, fan back to the definition's coordinates lifted along
  the face normal, UVs in metres from the lower-left corner, f32 outputs and triangle count) and `decal_graph` (x 360,
  tile size, mapping uv, specular_roughness 0.6, a Picture node with the image key; colour → base_color, alpha →
  geometry_opacity). Canonical-JSON JS-oracle test `shading_decal` (newDecalId retry sequence, 7 makeDecal inputs, 26
  cleanDecal inputs, 5 decalAt points, geometry on 3 decals including clipping and a rotated frame, 2 decalGraph
  cases). Passing. Open: `bake-gpu.js` (page-only WebGPU), `doc.js`, `editor.js`, `library.js` (UI/storage),
  `images.js` `libraryImage` (render/textures.js) and `decodeImage` (canvas).

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 132

- `FP14.modelcraft.132`: **Shading WGSL codegen** (0.7 MT.1; RENDER-SPEC § 6.6): `cc_m3d::shading_wgsl` ports
  `shading/compile-wgsl.js` with the `wgsl()` of every node type in `shading/nodes.js` — `f` (WGSL f32 literals) and
  `js_num_str`, `convert`, `literal`; `GraphFns`/`graph_functions` (functions emitted lazily in the JS order as the
  output's inputs are asked for, `input(id, uv)` with link conversion or uv/constant fall-through, `code()`), the
  `wgsl()` of all 28 node types (output, texcoord, value, rgb, image, library, checker, noise, voronoi, wave, brick
  and tiles through the shared grid generator, wood, marble, gradient, wear, mix, ramp, hsv, brightcontrast, invert,
  gamma, separate, combine, math, maprange, bump with ±e inputs, normalmap); and `compile_wgsl` — binding declarations
  `IMGS`/`OUT_BASE`/`OUT_DATA`/`OUT_EMIT`/`OUT_HEIGHT`, the layer bodies calling the output's inputs in the JS
  order, the `avg3`/`avg2`/`q8`/`qn`/`pack4` helpers, the `img` texture_2d_array lookup (with 512, the IMG_SIZE), the
  8 × 8 compute `main`, and the code joined as bindings, `WGSL_LIB`, helpers, img (when images), the graph functions
  and main. Canonical-JSON JS-oracle test `shading_wgsl` comparing exact shader strings: the all-28-node graph at
  size 64 with imageKeys, `graphFunctions` inputs and code, a small no-image graph at size 32, an empty graph at
  size 16, with plan and bindings. Passing. Open: `bake-gpu.js`, `doc.js`, `decal.js`, `editor.js`, `library.js`,
  remaining shading UI. Note: the 0.14 list's `divide` has no DOM-free engine module in modelcraft-v0.14.0 (no
  divide*.js anywhere under app/, no command or feature named divide; only the Math `divide` op and `subdivide`
  wording) — recorded in gaps.md as UI/deferred.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 131

- `FP14.modelcraft.131`: **Texture sets to material graphs** (0.7 MT.3): `cc_m3d::shading_texset` ports
  `shading/texset.js` — `ROLES`, `role_of` (the role of a texture-set file by the usual words: colour by albedo /
  base colour / diffuse / color, rough, gloss/smooth, metal, normal/nor/norm/nrm with the dx/directx convention,
  height/displacement/disp/bump, ao/ambient occlusion/occlusion, opacity/alpha/mask/cutout, emissive/emission/emit;
  packed maps — arm, orm, rma, mra, packed — and previews — preview, thumb(nail), render, sphere — left out; path
  base after the last slash, picture extension only, runs of `_ - .` read as spaces), `pick_maps` (one file per role:
  an OpenGL normal before a DirectX one, PNG before JPEG before WebP, displaced files in `skipped`, gloss dropped
  when roughness is present, the normal convention kept) and `texture_set_graph` (Picture nodes into the output:
  colour → base_color, roughness or 1 − gloss through a Math `oneminus` node → specular_roughness, metalness →
  base_metalness, normal → Picture + Normal map node with the convention → normal, opacity → geometry_opacity,
  emission → emission_color with emission_luminance 100, height → displacement, ao left unlinked; output layout
  x/y, width/height the tile, mapping uv, displacement_scale 0; a custom key function; the result through
  `clean_graph`). Canonical-JSON JS-oracle test `shading_texset` (ROLES, roleOf on 53 names, pickMaps on 5 sets,
  textureSetGraph on 5 map sets). Passing. Open: `compile-wgsl.js`, `doc.js`, the editor and library, `decal.js`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 130

- `FP14.modelcraft.130`: **Shading images and bake** (0.7 MT.1; RENDER-SPEC § 6.6): `cc_m3d::shading_images` ports the
  DOM-free part of `shading/images.js` — `IMG_SIZE` (512), `resample` (identity copy, area average down, bilinear up
  with wrapping and the row flip) and `image_keys` (the `image` and `library` keys a graph names, in node then
  param order). `cc_m3d::shading_bake` ports `shading/bake.js` — `LAYER_INPUTS`, `plan_bake` (which layers are
  needed, the linked inputs in link order and the linked inputs outside any layer, `averaged`), the `q8`/`qn`
  quantisers, `bake_material` (the reference bake at size × size: base = sRGB colour + roughness, data = normal bytes
  ⌊127x + 128.5⌋ + metalness + opacity, emit = sRGB + 255, height as f32) and `finish_bake` (the OpenPBR record:
  constants by kind with colours → AP1, linked non-layer inputs averaged over a 64 × 64 grid with notes,
  `geometry_thin_walled`, the layer means for base colour/roughness/metalness/opacity and emission colour, the colour
  from afar by `linear_hex`, flags, size, mapping, sharpness, normalStrength, displacementScale, glass, linked).
  `Val`'s accessors became public so the bake can read values. The `MAPPING` codes and `REC709_TO_AP1`/`rgb_to_ap1`
  of `render/pt-spec.js` are copied here until that module is ported. Canonical-JSON JS-oracle test `shading_bake`
  (planBake, bakeMaterial at size 8 with a 2 × 2 test image, finishBake on synthetic size 4 pixels, the empty-links
  plan, imageKeys, resample up/down/flip). Passing. Open: `libraryImage` (`render/textures.js`) and `decodeImage`
  (page only), `compile-wgsl.js`, `doc.js`, the editor and library.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 129

- `FP14.modelcraft.129`: **Shading JS evaluator** (0.7 MT.1): `cc_m3d::shading_compile` ports `shading/compile-js.js`
  with the `js()` of every node type in `shading/nodes.js` — `Val` (number, v2, v3), `const_value` (unlinked input
  constants by kind), `convert_js` (the socket converters: f broadcast, colour → f by luminance, v3/v2 → f by mean,
  v2 ↔ colour/v3), `CompileCtx` (size, tile metres, image lookup), `compile_js` with the compile-time cycle check
  (error `cycle`), `Compiled::input`/`linked`/`output`, a per-node cache for the last (u, v) asked, and the evaluators
  of all 28 node types: output, texcoord (90/180/270 rotations), value, rgb, image (bilinear lookup, sRGB or data),
  library (albedo and data images), checker, noise (colour worked out only when that output is read), voronoi, wave,
  brick and tiles (the shared brick/tile grid), wood, marble, gradient (linear, vertical, diagonal, quadratic, radial,
  spherical), wear (curvature/occlusion thresholds), mix (all blend modes), ramp (stops, linear/constant/smooth), hsv,
  brightcontrast, invert, gamma, separate, combine, math (all ops), maprange, bump (central differences one texel
  apart through `I.at`) and normalmap. Canonical-JSON JS-oracle test `shading_compile` (a graph with all 28 node
  types, cleaned and compiled, all 30 output inputs evaluated at 7 tile points with a 3 × 2 test image, linked
  flags, constValue cases, all 16 convertJs pairs, cycle error). Note: the oracle snapshots array values
  (`x.slice()`), since the JS evaluator hands out its reused output arrays. Passing. Open: `compile-wgsl.js`,
  `bake.js`, `images.js`, `doc.js`, the editor and library.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 128

- `FP14.modelcraft.128`: **Shading graph data** (0.7 MT.1): `cc_m3d::shading_graph` ports `shading/graph.js` —
  `FORMAT`/`VERSION`/`LIMITS`, `new_graph`, `output_node`, `next_id`, `link_into`, `clean_node` (socket values by
  kind: colour hex or linear array, v3, f clamped to the socket's range; settings: enum compared as JS `String(x)`,
  int rounded with JS `Math.round`, float, bool `=== true`, colour, image/library keys by pattern, stops; x/y clamped
  to ±1e5), `would_cycle`, `clean_graph` (format check, id/type/duplicate/second-output rules, missing output added
  with the next id, link endpoint and socket checks, cycle check, replacement of an input's old link counted as
  dropped, 256-node / 1024-link limits, dropped count) and `order` (the output's inputs first, then the rest).
  Canonical-JSON JS-oracle test `shading_graph` (every cleanNode socket and setting kind, bad-graph cases, links,
  cycles, limit overflow). Passing. Open: the node JS evaluators of `compile-js.js`, `compile-wgsl.js`, `bake.js`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 127

- `FP14.modelcraft.127`: **Shading maths and node tables** (0.7 MT.1; MT.2): `cc_m3d::shading_lib` ports
  `shading/lib.js` — the RENDER-SPEC § 4 pcg (copied from render/pt-spec.js until that module is ported), `hash01`,
  `smooth`, `vnoise` (wrapping value noise), `fbm`, `voronoi` (3 × 3 wrapping search), `wave_profile`,
  `srgb_decode`/`srgb_encode`, `hex_linear`/`linear_hex`, `luminance`, `rgb_to_hsv`/`hsv_to_rgb`, and the `WGSL_LIB`
  source extracted verbatim. `cc_m3d::shading_nodes` ports the node tables of `shading/nodes.js` — `KINDS`,
  `CATEGORIES`, `PBR_INPUTS` (the 30 OpenPBR sockets with ranges and `more`), `MIX_MODES`, `MATH_OPS`/`MATH_ARITY`,
  and all 28 node types (output, texcoord, value, rgb, image, library, checker, noise, voronoi, wave, brick, tiles,
  wood, marble, gradient, wear, mix, ramp, hsv, brightcontrast, invert, gamma, separate, combine, math, maprange,
  bump, normalmap) with their inputs, outputs and settings; plus `node_type`, `default_values`, `default_params`,
  `clean_stops`, `image_at` and `Img`. Canonical-JSON JS-oracle test `shading_nodes` (lib values, `WGSL_LIB` length
  and head, the whole node table with defaults and limits, `clean_stops` cases, `image_at` taps). Passing. Open:
  shading `graph.js` (cleanNode/cleanGraph/order), the node JS evaluators of `compile-js.js`, `compile-wgsl.js`,
  `bake.js`.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 126

- `FP14.modelcraft.126`: **UV tools** (0.7 MD.5; 0.14 MW.141): `cc_m3d::mesh_uv` ports `mesh/uv.js` — seams
  (`mark_seams`, `clear_seams`, `seams_from_sharp`, `seams_from_islands`), islands and wedges (union-find corners,
  boundary flag, closed), LSCM by CGLS with column scaling, ABF angles (Newton on the constraint Schur complement by
  PCG, wheel-closure rows), `unwrap` (angle/conformal, pins and first guess, mirror fix, packing, `closed` and
  `angle_fell` notes), projections (`project_box`, `project_cylinder`, `project_sphere`, `project_view`, wrap fix),
  `uv_islands`, `hull`/`best_angle`, `pack` (shelf widths with margins, exact gap packer by halving, `failed`),
  `stretch` (singular values; angle and area), and the second set `uv.1` (`tris_overlap` SAT, `overlaps` over a
  triangle grid, `check_set`, `copy_first_to_second`, `remove_second_set`, `unusable`, `box_side`, `unwrap_second`
  with sharp and box-side cuts, `flat_face`, `charts`, `make_second_set` with `uv_range`/`uv_nofaces`/`uv_margin`
  errors, first and unwrap sources). UV writes and reads are rounded to f32 (`put_uv`/`read_uv`) so values match the
  JS `Float32Array` layer, whose rounding decides island packing order; the Rust mesh itself keeps attributes in f64.
  JS-oracle test `mesh_uv` (seams, islands, unwrap UV sums/squares/corners for cube, grid, cylinder and icosphere
  packed and unpacked, projections, bestAngle, uvIslands, pack margins/rotate/gap/failure/groups, stretch,
  trisOverlap, overlaps, checkSet, copy/remove, makeSecondSet first/unwrap/folded and its errors). Passing. Open:
  shading, divide, the edit/paint/sculpt tools, mesh panels, the mod-eval page cache and resolveRef.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 125

- `FP14.modelcraft.125`: **Mesh curves and Inflate** (0.7 MD.6, 0.13 MW.84): `cc_m3d::mesh_curve` ports
  `mesh/curve.js` — `clean_curve` (untrusted splines/points/taper/text/inflate cleaning), `new_curve` (bezier,
  bezier-circle, nurbs, nurbs-circle, path), `handles` (auto/vector), `sample` (poly, Bézier, NURBS by de Boor with
  dedupe, tangents, arc length, radius/tilt), `curve_mesh` (sweep with rotation-minimizing frames by double reflection,
  Catmull-Rom taper, bevel/extrude profiles, caps, outward facing; closed flat loops filled with holes by earcut and
  mitred offset rings; inflated curves through `inflate_curve`), `curve_lines`, `insert_after`, `add_point`,
  `from_points`, `reverse`, `to_type`. `cc_m3d::mesh_inflate` ports `mesh/inflate.js` — `PROFILES`, `clean_inflate`,
  `outline_problem`, `inflate_outline` (resample, grid fill, Bowyer–Watson Delaunay with jittered points, conforming
  outline split, round/flat/pointed heights, three relax passes, shared rim, heightMode share, z, sides one),
  `curve_outlines`, `effective_curve` and `inflate_curve`. JS-oracle test `mesh_curve` (clean/new/handles/sample
  values, every curveMesh shape, curve lines, editing helpers, inflate errors and meshes, curveOutlines/effectiveCurve/
  inflateCurve). Note: JS `addPoint` mutates the point object it is handed; the Rust port clones it (fresh-point
  behaviour matches). Passing. Open: uv.js, shading, divide, the edit/paint/sculpt tools, mesh panels, the mod-eval
  page cache and resolveRef.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 124

- `FP14.modelcraft.124`: **Bake maps** (0.14 MW.596 lane 2): `cc_m3d::mesh_bake` ports `mesh/bake-maps.js` — `BAKE`
  limits and defaults, `bake_error` (`same`/`no-uv`/`no-faces`) and `bake_maps` (the detailed mesh's triangles with
  smooth corner normals, paints and color layer, a BoxTree over them, the simple mesh's UV texel walk with the
  tangent-space normal, golden-angle cosine-weighted AO, interpolated hit color, Uint8ClampedArray rounding, margin
  dilation, and the JS progress/cancel checks as callbacks instead of awaits). JS-oracle test `mesh_bake` (error cases;
  a painted 1.6 cube over a coloured icosphere: hits/texels, sums, sample texels, AO histogram and covered/filled hashes;
  color-only; short-reach normal-only; cancelled). Passing. Open: curve/inflate, UV, shading, divide, the
  edit/paint/sculpt tools, a LevelSet implementer for remesh.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 123

- `FP14.modelcraft.123`: **Remesh helpers** (0.7 MD.8): `cc_m3d::mesh_remesh` ports `mesh/remesh.js` —
  `sdf_grid` (signed distance on a grid of spacing voxel/2 with two voxels of room each side, exact distances in a
  two-voxel band, the sign by the winding count along +x rows, f32 sample storage as the JS Float32Array, `Err("grid")`
  over 24,000,000 samples, `None` for a mesh without bounds or faces), `surface_near` (`nearestOnTris`) and
  `project_verts`. The `voxel_remesh` wrapper and its `LevelSet` trait port the notes and mesh construction, but no
  implementer ships: the Rust manifold wrapper has no level set yet, so the voxel remesh itself stays open. JS-oracle
  test `mesh_remesh` (grids at voxel 0.5 and 1 with lattice sums/min/max/negative count and sampled values, the flat grid
  ramp, the grid refusal, a face-less mesh, projection onto a plane, nearest queries). Passing. Open: a LevelSet
  implementer; curve/inflate, UV, shading, divide, bake-maps, the edit/paint/sculpt tools.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 122

- `FP14.modelcraft.122`: **Mesh picker, paint select and lasso pick** (0.7 MD.2, 0.14): `cc_m3d::mesh_pick` ports
  `mesh/pick.js` — the `ViewCamera` trait a page camera implements, `Ray`, `PickHit`/`Pick`/`Rect` and `MeshPicker`
  (`fresh`, `build` triangle tree, `hit` Möller–Trumbore, `world`, `at` for vert/edge/face with nearest-face-centre
  fallback, `nearest_face_center`, `seen` for perspective and parallel views, `in_rect` with occlusion, `lift_point`).
  `cc_m3d::mesh_paint_select` ports `mesh/paint-select.js` — `brush_pick` (screen circle tests with facing/occlusion),
  `stroke_pick` (circle every half radius) and `apply_pick` (set/add/remove into a `MeshSelection`, twin synced).
  `cc_m3d::mesh_lasso::lasso_pick` ports `lassoPick` (`thin` + `make_loop` + `in_loop` with the same facing test).
  `cc_m3d_tools::camera::Camera` implements `ViewCamera`. JS-oracle test `mesh_pick` in m3d-tools over the real camera
  (camera matrices, projection and ray; hit; at vert/edge/face and misses; inRect per mode with and without occlusion;
  seen; a translated placement; brush/stroke/lasso picks; applyPick). Passing. Open: edit-tool/paint/sculpt tools, UV,
  mesh curves, divide, shading, remesh, inflate, bake-maps.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 121

- `FP14.modelcraft.121`: **Mesh selection** (0.7 MD.2): `cc_m3d::mesh_select` ports `mesh/select.js` — `MODES`,
  `MeshSelection` keeping the three Uint8Array selections beside the mesh (`fit`, `clear`, `all`, `invert`, `set_mode`,
  `flush_from`, `flush`), `pick_vert`/`pick_edge` (twin synced)/`pick_face` with set/add/remove/toggle, `verts`/`edges`/
  `faces`/`counts`/`empty`, `linked` and `linked_from` (with a stop predicate), `grow`/`shrink`, `loop_edges`/
  `next_loop`/`next_border`/`ring_edges`/`loop_edge`/`ring_edge`/`face_loop`, `pick_edges`, `by_angle`,
  `faces_touch_sel` and `sharp`. `cc_m3d::mesh_ws` gains `vert_flag` for the hidden-vertex rule. JS-oracle test
  `mesh_select` (selection states across every operation, hidden face, setMode chain, grow/shrink, linked, cube loops
  and rings, grid borders, face loops, byAngle and sharp). Passing. Open: picker/camera/lasso, UV, mesh curves, divide,
  shading, remesh, inflate, bake-maps, the mesh tools.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 120

- `FP14.modelcraft.120`: **Mesh paint and sculpt** (0.14 MW.140, 0.7 MD.7): `cc_m3d::mesh_sculpt` ports
  `mesh/sculpt.js` — `BRUSHES`, `mirror_centers` (X/Y/Z mirror, 5 % plane rule), `falloff`, `Target` (nearest surface
  point for Attract), `Sculptor` (neighbour lists, triangle tree with slack, vertex normals, `hit` Möller–Trumbore,
  `near` stamped vertex search, `grab_start`, `dab` for draw/clay/smooth/grab/inflate/crease/pinch/flatten/mask/drag/
  spike/attract/shrink/bubble/color, dynamic `detail` with `split_edge` corner layers, `reduce` with `collapse_plan`
  link/ flip checks, `mask_all`/`mask_invert`). `cc_m3d::mesh_paint` ports `mesh/paint.js` — `MODES`/`EDGES`/`WHITE`,
  `srgb_to_linear`/`linear_to_srgb`/`hex_to_color`/`color_to_hex`, `corner_color`, `paint_from_linear` (io/ply.js),
  `stand_in`, the `Painter` (`hit`, `refresh`, `stroke_start`, `fill`, `dab` paint/blend/erase/smooth over soft/even/hard
  edges with X mirror and the per-stroke cover map, `pick`, `claim`) and `color_view`. JS-oracle test
  `mesh_sculpt_paint` (2 tests: every sculpt brush on a cube with positions/area/volume/masks/colors, grab, attract,
  mirror, masks, splitEdge single and twin, detail, reduce on an icosphere; paint conversions, fill, all dab modes,
  cover, mirror, standIn/claim, colorView). Passing. Open: the sculpt/paint tools, picker/camera/lasso, UV, mesh
  curves, divide, shading, remesh, inflate, bake-maps.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 119

- `FP14.modelcraft.119`: **Modifier apply and evaluate** (0.7 MD.3): `cc_m3d::mesh_modifiers` gains `apply_mod` for all
  17 modifiers — scale, mirror (merge on the plane), array (linear/radial/curve), subsurf (adaptive view budget recorded
  in `info.level`, render levels with the limit surface, flat), bevel, solidify (offset hull plus rim), boolean,
  displace (noise along normal or an axis), relief (box/uv/ball lays with `relief_picture`/`relief_uv` notes and
  ball/edge/longest/coarse info), pattern (info and notes through `mesh_pattern`), weld, decimate, smooth, lattice,
  curve, deform (twist/bend/taper/stretch with lo/hi and lockA/lockB, `deform_flat`), shrinkwrap (nearest on triangles
  plus offset) — and `evaluate` (on/view/render flags, `upTo`, face budget, refs map, notes, per-modifier info), with
  `RefData` (object/curve/lattice/picture/loading), `ApplyOut`/`EvalOut`, `subdivided_faces`, `triangles_of` and
  `from_tris`. Also ports the pure `mesh/mod-eval.js` helpers: `INLINE_FACES`, `VIEW_FACES`, `Cage`, `make_lattice`
  and `clean_lattice`. `cc_m3d::gridbin::BoolOps` gains a default `boolean(op, a, b)` method (union/difference through
  join/cut; intersect errors) and `cc_io_m3d::gridbin_bool::ManifoldBool` overrides it with exact
  union/intersection/difference from the kernel (`tris_of_raw`, no 1 µm rounding). JS-oracle test
  `mesh_modifiers_apply` (4 tests: every modifier, the boolean trait bits, evaluate flags/upTo/budget/render/refs, the
  mod-eval helpers), with mesh_modifiers/modstack/pattern/relief/subdiv and io-m3d gridbin_solid re-run green. Passing.
  Open: the page-side `ModEval` cache and `resolveRef`/`worldOf`/`trisOf` (need the mesh definition/placement model);
  then sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 118

- `FP14.modelcraft.118`: **Pattern modifier** (0.14 MW.300): new `cc_m3d::mesh_pattern` ports `mesh/pattern-skin.js` —
  `PATTERN_KINDS`, `FACE_LIMIT`/`JOIN_LIMIT`, `faces_of`, `merge_flat` (coplanar neighbours merged when the border is
  one simple loop), `dual_of` (a point per face, a cell per interior vertex), `estimate` and `pattern` (wireframe
  round/square struts with joints, outline and coplanar merge; perforated and honeycomb skins with the hole cut and
  thickness inward, optional dual; balls with optional struts; the piece join through `gridbin::BoolOps`, the
  `pattern_pieces`/`pattern_join_failed` notes, face-limit and sliver handling). JS-oracle test `mesh_pattern`
  (wire_round 256/432/648 area 1.904301988 volume 0.019979490, wire_square 160/240/360 area 2.73 volume 0.033375,
  wire_outline, balls 112/192/288 area 0.126462732 volume 0.001330215, balls+struts, perforated, perforated dual,
  honeycomb 64/144/216 area 3.476361036 volume 0.023381306, honeycomb dual, perforated/honeycomb grid open edges,
  pieces note over JOIN_LIMIT). Also fixes `cc_m3d::earcut` to queue each hole from its leftmost node
  (`queue.push(getLeftmost(list))`), matching `app/earcut.js` so holes are bridged in the right order. Passing. Open:
  applyMod/evaluate; then sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh.

## 2026-12-20 — ModelCraft forward-port to 0.14.0: slice 117

- `FP14.modelcraft.117`: **Relief modifier maths** (0.14 MW.130): new `cc_m3d::mesh_relief` ports `mesh/relief.js` —
  `PATTERNS`, `PERIOD`/`period`, `Picture`/`sample_picture` (bilinear repeating picture, white high), `height` (grooves,
  knurl, honeycomb, bumps, cells, bricks, picture; sharpness remap), `edge_lengths`, `coarse_limit`, `levels_for`,
  `ball_face`, `ball_plan` and `relief` (box lay weights |n|⁸, uv lay with seam averaging and uvScale, ball lay weights
  (d/|d|)⁸ over the six faces, vertex motion along vertex normals, removing stored normals). JS-oracle test `mesh_relief`
  (cube box/knurl area 6.044493082 volume 1.011142339, bricks sharp area 5.862502605, ball knurl adjust 0.000257002
  periods 17 unchanged area 6, uv honeycomb area 6.280328129 volume 1.070894349, picture area 6.156965879, plane
  no-UV and corner checks, samplePicture/height/ballPlan values). Passing. Open: pattern-skin.js, applyMod/evaluate;
  sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh.

## 2026-12-18 — 0.14 suite integration

- **Suite merge.** The seven 0.14 app branches now meet on `feat/fp-suite-0.14`; shared docs/catalogs were unioned, the
  MarkupCraft-only shared UI state was renamed to keep it distinct from TakeoffCraft's, and the integration is recorded
  in `docs/suite-0.14.md`. Merge commits: TakeoffCraft `2550774d`; ModelCraft `f030e5cf`; BimCraft `da532fd6`;
  CivilCraft `d78f5900`; DetailCraft `21cfc33d`; PartCraft `a16ad582`. The shared-state tidy is `2ac9b164`.
  The MarkupCraft+TakeoffCraft UI check passed; the seven-app UI check currently hits rustc's stack limit on this box
  (32/40/60 GiB attempts aborted with no type errors reported).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class edits routed on arrival

- **Class edits routed on arrival (FP14.markupcraft.211).** `MkAdapter::apply` drops plain ops in a class room, skips own
  kept edits/inverses, applies kept class ops, and sends foreign class ops through `inbound_wire`; the ordinary session
  drops class ops and applies plain ops; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: live class-op dispatch

- **Live class-op dispatch (FP14.markupcraft.210).** `MkAdapter::apply` detects `cls` ops in the incoming stream, finds
  the sender's presence/name from the session (room client for `'s'`, host for `'t'`), and routes them through
  `inbound_wire` instead of the ordinary op applier; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class inbound ops

- **Class inbound ops (FP14.markupcraft.209).** `apply_ops` applies a shared ops list; `inbound_wire` opens the teacher's
  or student's sealed payload via `foreign_route`, ingests it into the class store, applies the ops when looking in and
  handles the help message; lib check clean. Open: calling it from the live remote op stream.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: sealed class steps in the stream

- **Sealed class steps in the stream (FP14.markupcraft.208).** `MkLive::local_steps` routes local steps through
  `sealed_step` on the Share path (other side's presence gives the room key) and emits the forward/inverse class ops;
  other routes stay ordinary. The live panel keeps `me`/`session`; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: sealed class steps

- **Sealed class steps (FP14.markupcraft.207).** The class UI keeps `me` and `SealedEdits`; `sealed_step` wraps one local
  change and its inverse as sealed `'O'` ops under the Share route; the live panel sets `me` each frame; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class 1 s tick gate

- **Class 1 s tick gate (FP14.markupcraft.206).** `markupclass::tick_class` gates to one second, runs `tick_plan` and
  turns a welcomed non-host seeing the host's marker into pending with a fresh key pair; the live panel calls it each
  frame; lib check clean. Open: class ops/stash/thumb sending.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class tick helper

- **Class tick helper (FP14.markupcraft.205).** `markupclass::class_tick` exposes the 1 s tick decisions from the class
  UI state; lib check clean. Open: live-session timer wiring.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class sealed wire helpers

- **Class sealed wire helpers (FP14.markupcraft.204).** `random_bytes`, `seal_json`/`open_json` (msgpack + XChaCha20-Poly1305),
  `seal_wire` and `open_wire` build/open a class op with the room key; lib check clean. Open: sending in the live stream.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: Back restores own file

- **Back restores own file (FP14.markupcraft.203).** Look in saves the teacher's own store snapshot; Back re-applies it
  through `apply_copy` before leaving the room; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class Look-in applies the copy

- **Class Look-in applies the copy (FP14.markupcraft.202).** `markuplive::apply_copy` unpacks the student's Markup
  snapshot (format check, undo/redo cleared, version bumped) and replays the kept ops; the panel's Look in calls it and
  only then marks the room looked in; lib check clean. Open: Back restoring the teacher's own file.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class Look-in checks the copy

- **Class Look-in checks the copy (FP14.markupcraft.201).** The panel's Look in now refuses a too-big or not-yet-arrived
  copy with the message and only then sets the looked-in room; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: presence body fields

- **Presence body fields (FP14.markupcraft.200).** `MkLive::presence` adds `sel` (empty for now), `cmd`, the `vw` view
  body from `follow_mine` when the view size is known, and `ld = 0`; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: presence carries class fields

- **Presence with class fields (FP14.markupcraft.199).** `MkLive::presence` now returns `{sp, cur}` and, when the class
  controller says it changed, `{cls, cr}`; lib check clean. Open: class ops/sealing in the live stream.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room keys and presence

- **Class-room keys and presence (FP14.markupcraft.198).** `live_classroom::random_key_pair`; the class panel generates
  the key pair on Start, keeps `pk`/`cr`/`last_cls`, and `class_presence` builds `{cls, cr}` when the presence must be
  sent; lib check clean. Open: sealing wire ops/live-session send.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room panel thumbnails

- **Class-room panel thumbnails (FP14.markupcraft.197).** The class panel decodes the student thumbnails (PNG/JPEG)
  into a per-room texture cache and draws them in the 96×60 card box, with a grey placeholder when absent; lib check
  clean. WebP still needs the image crate's webp feature.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class controller test

- **Class controller test (FP14.markupcraft.196).** A live_classroom test covers start/end/pending/accept/leave and a
  look-in without a copy (8 live_classroom tests pass).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room controller state

- **Class-room controller state (FP14.markupcraft.195).** `ClassCtl` implements the controller's mode transitions
  (start/end/pending/accept/leave/look-in/back/help on-off/publish); lib check clean. Open: live-session wiring.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: adopt private notes UI

- **Adopt private notes UI (FP14.markupcraft.194).** The Notes panel can adopt the filed blobs under its uid through
  `notes::adopt_from_host` and add the opened private markups in one undo step; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: file private notes

- **File private notes (FP14.markupcraft.193).** The Notes panel can file the sealed private-note blobs with the host
  store under a uid through `notes::pack_for_host`; lib check clean. Open: IndexedDB host binding/persistence.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: seal private notes UI

- **Seal private notes UI (FP14.markupcraft.192).** When the notes keychain is open the Notes panel can seal the
  private notes through `notes::pack_notes`, keeping the blob/status; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room panel model test

- **Class-room panel model test (FP14.markupcraft.191).** A live_classroom test covers toggle visibility/text, card bits
  and Look-in enablement (7 live_classroom tests pass).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: private-notes passphrase UI

- **Private-notes passphrase UI (FP14.markupcraft.190).** The Notes panel gains a keychain passphrase field, remember
  switch, Unlock/Lock and status; lib check clean. Open: sealing notes through the UI and persistence.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: split-view state

- **Split-view state (FP14.markupcraft.189).** `PdfView` keeps the `viewports::Split` state and `markup.split
  single|four|pane:<i>` drives it; lib check clean. Open: stage painting of the extra panes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room payload builders

- **Class-room payload builders (FP14.markupcraft.188).** `snap_payloads`, `big_payload`, `thumb_payload`, `help_payload`
  port the sealed S/B/T/H shapes; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room panel wired

- **Class-room panel wired (FP14.markupcraft.187).** `UiApp` gains `class_ui`; `markupclass::live_panel` builds the
  roster from the live session, draws the panel and applies Start/End/LookIn/Follow/Help/Back/Leave; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room panel widget

- **Class-room panel widget (FP14.markupcraft.186).** `markupclass.rs` draws the toggle, bar, Start screen and teacher
  roster cards, returning a `ClassAct`; lib check clean. Open: calling it from the live session/controller.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room panel model

- **Class-room panel model (FP14.markupcraft.185).** `cr_word`, `toggle_shown`, `toggle_text`, `banner_text`, `card_bits`,
  `card_actions`, `card_can_look` port the panel's words/visibility/card state; lib check clean. Open: egui panel.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: follow tracker test

- **Follow tracker test (FP14.markupcraft.184).** A live_follow test covers leader detection, follow/stop and a missing
  followed peer stopping the tracker (1 test).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: issues history shell

- **Issues history shell (FP14.markupcraft.183).** The Issues history is loaded from the open PDF's
  `/MarkupCraftShell.issues` and written back into the shell before `save_marked`/`save_files`; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room upkeep tick

- **Class-room upkeep tick (FP14.markupcraft.182).** `TICK_EVERY`, `TickPlan`, `tick_plan`, `peer_join_publish`,
  `welcome_snapshot` port the 1 s tick's decisions; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room presence/snapshot cadence

- **Class-room presence/snapshot cadence (FP14.markupcraft.181).** `presence_cls`, `publish_needed`, `maybe_snapshot`,
  `SnapshotPlan`/`snapshot_plan` port the timer-facing decisions; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room snapshot inflate

- **Class-room snapshot inflate (FP14.markupcraft.180).** `live_classroom::finish_snapshot` inflates a deflate snapshot
  (512 MB cap) and takes it as the copy; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room sealed edits

- **Class-room sealed edits (FP14.markupcraft.179).** `live_classroom::SealedEdits` keeps x/ops/inv, drops the oldest
  beyond `MAX_KEEP`, and numbers the student/teacher payloads; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room route decisions

- **Class-room route decisions (FP14.markupcraft.178).** `live_classroom::{RouteDecision, route_mode, shared_c,
  shared_dir, help_active}` port the controller's routing helpers; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room foreign routing

- **Class-room foreign routing (FP14.markupcraft.177).** `live_classroom::{MAX_KEEP, Foreign, foreign_route}` route
  `'s'`/`'t'` class ops by mode and direction; lib check clean. Open: controller/panel.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room ingest

- **Class-room ingest (FP14.markupcraft.176).** `live_classroom::Ingest`/`ingest` make the teacher's O/S/T/B decisions
  after a student's payload opens; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room wrapper helpers

- **Class-room wrapper helpers (FP14.markupcraft.175).** `live_classroom::{is_own, validate_ops}` port the wrapper's
  own-edit check and class-op validation; lib check clean. Open: controller/panel.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room room-key helpers

- **Class-room room-key helpers (FP14.markupcraft.174).** `live_classroom::{hex, unhex, room_key}` port the room-key
  selection from the other side's `cls.pk`; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: follow chip

- **Follow chip (FP14.markupcraft.173).** `markupfollow::PdfView::follow_chip` draws the Follow/Stop chip at the sheet
  view's top-left in the person's colour; `UiApp` calls it after the follow tick; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room roster helpers

- **Class-room roster helpers (FP14.markupcraft.172).** `live_classroom::{others_of, roster, StudentRow, counts,
  can_start}` port the teacher's roster/count/start preconditions; a live_classroom test passes (6 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: live follow/stop buttons

- **Live follow/stop buttons (FP14.markupcraft.171).** `LiveView` gains follow methods; the Live window's MarkupCraft
  people rows carry Follow/Stop; `MkLive` drives `PdfView.follow`; lib check clean. Open: the follow chip.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: follow view/tick

- **Follow view/tick (FP14.markupcraft.170).** `markupfollow.rs` implements `FollowView` for the Markup sheet view
  (`follow_mine`, `follow_step2d`, `follow_go_space`, space label) and `PdfView::follow_tick`; `UiApp` ticks it from the
  live peers/presence after drawing the sheet; lib check clean. Open: follow/stop buttons and chip.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: follow tracker engine

- **Follow tracker engine (FP14.markupcraft.169).** `live_follow::{FollowView, FollowNote, FollowTracker}` port
  `attachFollow`'s track tick (leader, exit, space, same-view, expect stop, up to six moves); lib check clean. Open: the
  app's FollowView and follow buttons/timers.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: shell preserved on save

- **Shell preserved on save (FP14.markupcraft.168).** `PdfFile` keeps the `/MarkupCraftShell` Info extras read on open
  and passes them to `WriteOpts.shell` when saving; lib check clean. Open: wiring calc/reasons/issues UI to the shell.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: MarkupCraftShell persistence

- **MarkupCraftShell persistence (FP14.markupcraft.167).** `/MarkupCraftShell` is read from the PDF Info dictionary into
  `Record::shell` and written back from `WriteOpts::shell` (removed when None); a shell_pdf test passes. Open: app UI
  wiring of calc/reasons/issues to the shell.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: onUnitsChange propagation

- **onUnitsChange propagation (FP14.markupcraft.166).** After a Units change, the calibration unit falls back to the
  starred default length unit when the current one is no longer offered; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: live people presence line

- **Live people presence line (FP14.markupcraft.165).** The Live window's people section for MarkupCraft now builds
  `person_rows` from peers/presence and shows each person's `person_line` under their name; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: content-clip helpers

- **Content-clip helpers (FP14.markupcraft.164).** `content_clip::clean_content_clip` and `paste_content` port the
  untrusted clip check and the pasted `add` item's affine placement; a content_clip test passes. Open: `copyContent` /
  `isolateState` over base-edit.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: adopt-from-host notes

- **Adopt-from-host notes (FP14.markupcraft.163).** `notes::adopt_from_host` reads the filed blobs under a uid and opens
  what this keychain can; a ninth notes test passes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: OCR offline extra files

- **OCR offline extra files (FP14.markupcraft.162).** `ocr::offline_extra` returns the English + interface-language
  tessdata files to keep offline; a third OCR test passes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: OCR language memory

- **OCR language memory (FP14.markupcraft.161).** `ocr::remembered_langs`/`remember_langs`/`OCR_LS_KEY` port the
  `markupcraft.ocr` localStorage language memory; a second OCR test passes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: shell lesson probes

- **Shell lesson probes (FP14.markupcraft.160).** `shell_mount::probe` answers the first-review lesson's four probes
  (note/cloud/reply/saved) from the markups; a shell_mount test passes. Open: mounting the seven shell modules.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: camera marks piping

- **Camera marks piping (FP14.markupcraft.159).** `live_presence::camera_marks` turns the other people's presence into the
  `{c,name,colour,at,dir,line}` rows `draw_cameras` draws, via `camera_mark`; lib check clean. Open: call it from a 3D
  view.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: camera glyph drawing

- **Camera glyph drawing (FP14.markupcraft.158).** `presenceoverlay::draw_cameras` draws each mark's lens line, rotated
  box/lens and clamped name label for a 3D view; lib check clean. Open: cameraMark→glyph piping from a 3D view.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: camera glyph geometry

- **Camera glyph geometry (FP14.markupcraft.157).** `live_presence::camera_glyph` builds the rotated box/lens/line glyph
  used by the 3D presence overlay; a fourteenth live_presence test passes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: live presence overlay

- **Live presence overlay (FP14.markupcraft.156).** `UiApp` gains the eased `OverlayState`; the Markup sheet view builds
  presence rows/peers from the live session, projects them through `PdfView::page_at`, eases pointers and draws them with
  `presenceoverlay::draw_presence` (which now takes the view origin and falls back to already-projected points); lib
  check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: Select drag shape

- **Select drag shape (FP14.markupcraft.155).** `selDrag` now selects by ellipse or freehand lasso (as well as the
  default rectangle), checking each markup's bounds centre against the dragged shape; lib check clean. Open: exact
  painted geometry/fence modes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: page contrast rendering

- **Page contrast rendering (FP14.markupcraft.154).** The Settings page contrast (stronger/strongest) now filters the
  rendered page texture with the CSS contrast/brightness values; changing a setting invalidates the texture; lib check
  clean (view only, saved files untouched).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: people-list who/follow words

- **People-list who/follow words (FP14.markupcraft.153).** `live_presence::person_who` (You/cleaned name/someone, host
  suffix) and `person_follow_label` (Follow/Stop following); a thirteenth live_presence test passes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: paste-at setting behavior

- **Paste-at setting behavior (FP14.markupcraft.152).** Ctrl+V now uses the pointer only when Settings › Paste is "At the
  pointer", pasting beside the copy when "Beside the copy"; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: form appearance refresh flag

- **Form appearance refresh flag (FP14.markupcraft.151).** `fill_form` clears stale `/AP` entries on text/choice widgets,
  sets check/radio appearance states and sets the AcroForm `/NeedAppearances` flag so readers draw filled values; the
  form tests pass (2 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: notes host store packing

- **Notes host store packing (FP14.markupcraft.150).** `notes::NotesHost`/`HostPacked` and `pack_for_host` file the
  private-note blobs under a uid and return note markups/sealed blobs, matching `notes-ui.js` `packFor`; an eighth notes
  test passes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: Forms panel editing

- **Forms panel editing (FP14.markupcraft.149).** Each field in the Forms panel has an editable value box and a Fill button
  that writes the value through `forms_write::fill_form_bytes`; lib check clean. Open: appearance refresh/flatten.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: clean-pen command

- **Clean-pen command (FP14.markupcraft.148).** `markup.penclean` cleans the selected pens (or the open sheet's pens) through
  `Store::clean_pen_markups` in one undo step and selects the new precise markups; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: PDF outline/page-link writer

- **PDF outline/page-link writer (FP14.markupcraft.147).** `cc_io_markup::outline_pdf` writes the `/Outlines` object graph
  from `report_outline::write_outline_plan` and registers Link annotations from `add_page_link` into a `LibDoc`; a test
  passes. Open: app command/page wiring.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: presence overlay drawing

- **Presence overlay drawing (FP14.markupcraft.146).** `presenceoverlay.rs` draws the dashed selection boxes, arrow and
  clamped name labels at eased points, and the away rows at the top right; lib check clean. Open: calling it from the
  view that holds live presence/cameras.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: presence overlay geometry

- **Presence overlay geometry (FP14.markupcraft.145).** `live_presence::{presence_arrow, label_place, camera_label_x}`
  port the arrow polygon, clamped label placement and camera name side; a twelfth live_presence test passes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: clean-pen model loop

- **Clean-pen model loop (FP14.markupcraft.144).** `Store::clean_pen_markups` replaces the cleanable pen markups with
  their precise `add` fields in one undo step, as `clipboard-ui.js`'s cleanPenMarkups does; a pen_clean test passes (2 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: addon job rules

- **Addon job rules (FP14.markupcraft.143).** `addon_job.rs` ports the worker's progress clamp/50 ms throttle, error
  code (`job_failed`/`cancelled`), 500-character message cut and Stop flag; an addon_job test passes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: form fill command

- **Form fill command (FP14.markupcraft.142).** `markup.forms fill:NAME=VALUE` fills the current file's field through
  `forms_write::fill_form_bytes` and keeps the new bytes; lib check clean. Open: the in-panel edit fields and appearance
  refresh/flatten.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: form value writer

- **Form value writer (FP14.markupcraft.141).** `cc_io_markup::forms_write::fill_form`/`fill_form_bytes` set text,
  check, radio and drop-down/list `/V` values by fully qualified field name (returning filled/failed); two form-reader
  tests pass. Open: appearance refresh/flatten and wiring the Forms panel's edit action.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: Forms panel

- **Forms panel (FP14.markupcraft.140).** `markupforms.rs` lists the current file's AcroForm fields (name, type, value,
  widget count) read through `cc_io_markup::forms_read`; `markup.forms open|close|toggle`; lib check clean. Open: field
  editing (fill_form).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: PDF AcroForm reader

- **PDF AcroForm reader (FP14.markupcraft.139).** `cc_io_markup::forms_read` reads the AcroForm field tree (names, types,
  flags, values, options, widgets with page/rect/appearance/on-state, byWidget) as `forms.js` `readForm` does; a test
  passes. Open: `fill_form` and form-ui.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: threeFollow camera helpers

- **threeFollow camera helpers (FP14.markupcraft.138).** `live_follow::three_follow_snap`/`three_follow_apply` port the 3D
  view body's snap/apply (eye/target, up, orthographic zoom or perspective fov); an eleventh live_presence test passes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: applySketch model loop

- **applySketch model loop (FP14.markupcraft.137).** `Store::apply_sketch` adds the processed sketch entities under a base
  in one undo step, as `stroke-clean.js`'s `applySketch` does; a sketch test passes (2 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: Pages dialog

- **Pages dialog (FP14.markupcraft.136).** `markuppages.rs` lists every open page with its paper size name, dimensions and
  orientation, grouped by size with odd groups marked; `markup.pagesizes open|close|toggle`. The existing
  `markup.pages` selection command is unchanged; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: Settings applied to new styles

- **Settings applied to new styles (FP14.markupcraft.135).** `MarkupTools::style_for` now applies the Settings mark color
  and line-weight scale to color-bearing tools (rounding to 0.25) like `baseStyle`; a tool test is added, lib check
  clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: Settings dialog

- **Settings dialog (FP14.markupcraft.134).** `markupoptions.rs` shows the Settings › MarkupCraft fields (mark colour,
  line weight, paste place, Select drag shape, contrast, page mode) with `markup.settings open|close|toggle`, and the
  tool prefs persist/read them; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: Notes panel

- **Notes panel (FP14.markupcraft.133).** `markupnotes.rs` lists the open set's note/private markups with their sheet and
  scope, a Show notes switch and close; `markup.notes open|close|toggle|shown:on|off`; lib check clean. Open: the
  passphrase/keychain dialogs, private-note lock/unlock and pasteboard.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: autosave document state

- **Autosave document state (FP14.markupcraft.132).** `autosave::MarkupDoc` holds the doc state, journal, meta, base/rec
  with `changed`/`save`/`rename`/`clean`/`close`; a twenty-first autosave test passes (21 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: writeJournal driver

- **writeJournal driver (FP14.markupcraft.131).** `put_big`/`put_big_with`/`get_big`/`del_big`/`del_record_data`/`del_record`
  and `write_journal` over `Store`: base or delta choice, split payloads, index moved before old data is removed, chunks
  committed last; a twentieth autosave test passes (20 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: journal record bookkeeping

- **Journal record bookkeeping (FP14.markupcraft.130).** `JOURNAL_SUFFIX`/`JOURNAL_FORMAT`, `journal_base_record`,
  `journal_delta_record`, `journal_base_written` and `journal_delta_written` port writeJournal's index records and base
  state; a nineteenth autosave test passes (19 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: author name cleaner

- **Author name cleaner (FP14.markupcraft.129).** `markupsettings::clean_author_name` port `useAccount`/the name box's
  control-strip, trim and 80-character limit; a second markupsettings test passes (2 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: note adoption remainders

- **Note adoption remainders (FP14.markupcraft.128).** `notes::adopt_lists` opens the file's sealed/store blobs that this
  keychain can, returns the private markups and keeps the unopened blobs untouched; a seventh notes test passes
  (7 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: Settings model

- **Settings clean/defaults (FP14.markupcraft.127).** `markupsettings.rs` ports `SET_DEFAULTS`/`cleanSettings` plus the
  CONTRAST/WEIGHTS maps and `contrast_css`/`weight_scale`; a test passes. Open: the Settings dialog DOM/fields.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: project bundle open

- **Project bundle open (FP14.markupcraft.126).** Opening a `.ccbundle`/`.ccbundle.zip` in MarkupCraft expands it through
  `bundle_plan::expand_bundles` (MarkupCraft takes PDF plan sets) and opens the extracted files; a bundle with no plan
  set or a failed bundle reports a message; lib check clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: people-list row line

- **People-list row line (FP14.markupcraft.125).** `live_presence::person_bits`/`person_line` build the row's second line
  (Running/On/Edited…/Edits/No edits yet) in the current language; a tenth live_presence test passes (10 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: folder storage driver

- **Folder storage driver (FP14.markupcraft.124).** `autosave::folder_kv(root)` gives the desktop a concrete `Kv` over a
  folder (one hex-named file per key); an eighteenth autosave test passes (18 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: KvStore adapter

- **KvStore adapter (FP14.markupcraft.123).** `autosave::{KvOp, Kv, KvStore}` implement `Store` over a key-value driver
  (index/data/beat keys); a seventeenth autosave test passes (17 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: autosave Store adapter

- **Autosave Store adapter (FP14.markupcraft.122).** `autosave::Store` covers app-autosave.js's adapter surface and
  `MemoryStore` implements it for pluggable drivers; a sixteenth autosave test passes (16 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: follow journal

- **Follow journal (FP14.markupcraft.121).** `journal::FollowJournal` delegates epoch/base/delta to the journal of the
  document open now; a fifth journal test passes (5 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: autosave doc rename/close

- **Autosave doc rename/close (FP14.markupcraft.120).** `DocState` gains `name`/`rename` and `close` (clean then closed,
  generation bumped so a write in flight cannot revive it); a fifteenth autosave test passes (15 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: journal base-or-delta choice

- **Journal base-or-delta choice (FP14.markupcraft.119).** `autosave::{JOURNAL_RATIO, JOURNAL_MIN, JOURNAL_MAX_SEGS,
  journal_full, journal_epoch_changed}` port writeJournal's new-base decision and second epoch look; a fourteenth
  autosave test passes (14 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: autosave engine

- **Autosave engine (FP14.markupcraft.118).** Added `autosave.rs` (intervals, big records, memory store, doc timing,
  orphan/recovery state, PDF metadata/extras hooks) ported from the shared JS, with 13 autosave tests passing.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: journal documents

- **Journal documents/hooks (FP14.markupcraft.117).** `journal.rs` catches up with `chunk_journal_base`/`delta`,
  `ChunkJournal` and `ObjectJournal`, `set_view`/`set_revive` and `meta` beside the copy; the journal tests now cover
  the doc adapters and hooks (4 tests pass).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: history view/revive hooks

- **History view/revive hooks (FP14.markupcraft.116).** `ChunkHistory` carries optional `view`/`revive` closures, and
  `reset`/`diff`/undo/redo/rollback use the `chunks` `*_with` paths; a third history test passes (3 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: chunks view/revive hooks

- **Chunks view/revive hooks (FP14.markupcraft.115).** `chunks::Hooks` plus `each_chunk_with`/`split_with`/
  `serialize_keys_with`/`apply_with` port `chunks.js`'s caller `view`/`revive` hooks (a cache or display-only state
  stays out of the chunks; revived values see the state); a third chunks test passes (3 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: presence overlay easing state

- **Presence overlay easing state (FP14.markupcraft.114).** `live_presence::presence_others` (checked presence + view body)
  and `OverlayState::frame` (tau-70 pointer/camera easing, dropping people who left or have no pointer); a ninth
  live_presence test passes (9 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: presence overlay rows

- **Presence overlay rows (FP14.markupcraft.113).** `live_presence::presence_overlay` ports `others()`/`frame()`'s data:
  here-space rows (name/colour/command/label, projected selection boxes, pointer) and away rows; an eighth live_presence
  test passes (8 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: classroom msgpack lengths

- **Classroom msgpack lengths (FP14.markupcraft.112).** `live_classroom::msgpack_len` measures an ops value as the JS
  `pack()` writes it, and `ClassStore` now uses it instead of JSON bytes (closing the earlier spec gap); a fifth
  live_classroom test passes (5 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: clean-copy note stripping

- **Clean-copy note stripping (FP14.markupcraft.111).** `notes::clean_copy` removes note/private markups for "Save a clean
  copy"; a sixth notes test passes (6 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: workspace tables

- **Workspace tables (FP14.markupcraft.110).** `workspace.rs` ports `MAP`/`map_action`, `sheet_view`, `file_view` and
  `current_view_id` (Scroll mode); a test passes. Open: the workspace engine/registry mount and DOM moving.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: people-list row data

- **People-list row data (FP14.markupcraft.109).** `live_presence::person_rows` builds `row()`'s data over
  `people_order`: cleaned name, colour, me/host flags, presence cmd/space, edit count and `ago_key`; a seventh
  live_presence test passes (7 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: people-list ordering

- **People-list ordering (FP14.markupcraft.108).** `live_follow::people_order` ports `people()`: gone/removed/left peers
  dropped, this window first (added if absent), then host, then colour number; a sixth live_presence test passes
  (6 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: notes visibility value

- **Notes visibility value (FP14.markupcraft.107).** `notes::notes_shown`/`notes_shown_setting` port the
  `markupcraft.notesShown` switch (shown unless the stored value is "0"); a fifth notes test passes (5 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: camera switch value

- **Camera switch value (FP14.markupcraft.106).** `live_presence::cameras_setting(on)` returns the value to keep under
  `CAMERAS_KEY` (None clears, "0" turns the switch off); a fifth live_presence test passes (5 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: three.js camera view helpers

- **Three.js camera view helpers (FP14.markupcraft.105).** `live_presence::{mat4_mul, three_to_screen, three_to_model}`
  port `live-presence.js`'s `threeView` projection/unprojection (column-major matrices, depth clip, hit-or-target
  plane); a fourth live_presence test passes (4 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: live camera markers

- **Live camera marker helper (FP14.markupcraft.104).** `live_presence::camera_mark`/`cameras_on` add the MW.210
  other-people's-camera marker (3D view, own-eye suppression, direction and line length) with the CAM_* constants; a
  third live_presence test passes (3 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: tool shortcut map

- **Tool shortcut map (FP14.markupcraft.103).** `toolkeys::TOOL_KEYS`/`tool_for_key` port markupcraft.js's 22
  single-letter shortcuts (`f` fill, `b` content, `o` arc, … `u` count); a test passes. Open: the keyboard handler and
  the rest of the shell UI.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: scope select values

- **Scope select values (FP14.markupcraft.102).** `notes::scope_value` and `set_scope` port the Properties scope select's
  regular/note/private values (unknown refused); a fourth notes test passes (4 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: dl-rows helper

- **dl-rows helper (FP14.markupcraft.101).** `uiutil::dl_rows` keeps the non-empty `[key, value]` rows of `fillDlWith`;
  the unit test is added (`tests/uiutil.rs`). `cargo check -p cc-markup --lib` clean; the test run hit the host rustc
  LLVM SIGSEGV, so it is recorded as unrun here.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: notes pack_for

- **Notes pack_for (FP14.markupcraft.100).** `notes::pack_for` returns the note JSON plus `sealed` (old blobs + the new
  private blob); a third notes test passes (3 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: notes list helpers

- **Notes list/adoption helpers (FP14.markupcraft.99).** `notes::is_note_markup`, `notes_on_sheet` and `adopt_all` join the
  pack/adopt engine (the Notes tab's per-sheet list and all sealed blobs); a second notes test passes (2 tests).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: notes packing/adoption

- **Notes packing/adoption (FP14.markupcraft.98).** `notes::pack_notes` splits note/private markups and seals the
  private ones through the keychain (`{writer, markups}`); `adopt_blob` opens one and returns its private markups; a
  test passes. Open: the Notes tab/pasteboard UI and host file store.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: note/private markup scope

- **Note/private scope (FP14.markupcraft.97).** `Markup` now carries `scope` (`note`/`private`, cleaned as
  `cleanScope`), with `is_note`/`is_private`/`is_shared(off_page)` and the JSON reader/writer preserving it; a test
  passes. Open: the Notes tab/pasteboard UI, packing/sealing notes and the private-notes keychain wiring.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: classroom crypto

- **Classroom X25519/HKDF/XChaCha (FP14.markupcraft.96).** `live_classroom` adds `new_key_pair`, `pair_key`
  (X25519 + HKDF-SHA-256, salt `cadcraft-class-room/1`, info `session|room|dir`), `seal_with_nonce` and `open_with_key`
  (XChaCha20-Poly1305, 24-byte nonce prefix); PyNaCl-generated vectors pass (4 live_classroom tests). Dependencies
  `x25519-dalek`/`chacha20poly1305` added to Cargo.toml/lock. Open: the page controller/classroom UI.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: classroom marker bytes

- **Classroom marker bytes (FP14.markupcraft.95).** `live_classroom::marker_bytes`/`is_marker` port the msgpack
  `{ cls: 1 }` snapshot marker (≤ 64 bytes, one map key); a third live_classroom test passes (3 tests). Open: the
  controller/crypto wiring.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: assertion audience helper

- **Assertion audience helper (FP14.markupcraft.94).** `live_crypto::assertion_audience(exporter)` base64url-encodes the
  session's `exporter('assertion')` bytes (passed from cc-live's Session); a test passes (3 tests in `live_crypto`).
  Open: wiring the live session and the UI tick.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: uid helper

- **uid join/clock helper (FP14.markupcraft.93).** `util::uid_from(prefix, uuid, now_ms, random36)` joins a host UUID or
  the `id` + `Date.now().toString(36)` + base-36 fraction fallback; a test passes. Open: the host's UUID / random
  source and the DOM download action.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: split-view state

- **Split-view state machine (FP14.markupcraft.92).** `viewports::Split` holds layout (single|four), the active pane and
  saved views; `set` seeds/resets, `activate` saves the current view and returns the chosen pane's. A test passes
  (2 tests in `viewports`). Open: the stage DOM and crisp painting.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: signed-in assertion verification

- **Assertion verification (FP14.markupcraft.91).** `live_crypto.rs` adds `ASSERTION_KEYS` and `verify_assertion`
  (v1 token format, base64url claims/signature, Ed25519 over `cadcraft-live-assertion/1.` + body, key lookup,
  exp/iat/skew, aud and the `{ok:true,name,sub,verified,pic}` / `{ok:false,reason}` shapes) with `ed25519-dalek` in
  Cargo.toml/lock; a generated-key test passes (2 tests in `live_crypto`). Open: `assertion_audience`/session exporter
  and UI tick wiring.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: split-view seeds

- **Split-view pane seeds (FP14.markupcraft.90).** `viewports.rs` ports the 2×2 preset and `seed`/`reseed` start views
  from `viewports-markupcraft.js` (fit pane 0, close-ups 1–3); a test passes. Open: the pane stage/layout and crisp
  painting in the view.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: live join-code/link helpers

- **Live code/link helpers (FP14.markupcraft.89).** `live_crypto.rs` ports `parse_code`, `new_code_from`, `room_tag`,
  `from_b64url`/`to_b64url`, `parse_link_secret`, `new_link_secret_from` and `picture_matches`; a test passes
  (`tests/live_crypto.rs`). Open: assertion Ed25519 verification and the SPAKE2/session layer (cc-live).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: class-room store

- **Class room store (FP14.markupcraft.88).** `live_classroom::ClassStore` ports the teacher's in-memory store:
  `room`, `on_ops`, `on_teacher_ops`, `on_snap_piece`, `set_snapshot`, `on_thumb`, `copy`, `forget`, `clear`; a state
  test passes (2 tests total in `live_classroom`). Spec gap: `size_of_ops` measures JSON instead of msgpack (caps
  still apply). Open: the crypto controller/page wiring.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: private-notes keychain

- **Private-notes keychain (FP14.markupcraft.87).** `Keychain` with `KeyStore`/`Random` host traits: `state`, `load`,
  `unlock` (short/correct/wrong codes, first-use creation, extra-salt blobs), `add_passphrase`, `lock`, `forget`,
  `seal_payload`, `open_payload`, with the storage record persisted as JSON; lifecycle test passes (3 tests total).
  Open: binding the browser IndexedDB store and the notes UI.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: private-notes crypto

- **Private-notes PBKDF2/AES-GCM (FP14.markupcraft.86).** `private_notes.rs` adds `derive_key` (PBKDF2-HMAC-SHA-256 with
  NFKC-normalized passphrase), `seal_with_iv` and `open_blob` (AES-256-GCM, AAD `cc-private-notes/1`, 12-byte IV) using
  `aes-gcm`, `hmac`, `sha2` (Cargo.toml/lock updated); a browser-produced vector test passes (2 tests total). Open: the
  keychain/IndexedDB store and UI wiring.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: private-notes blob helpers

- **Private-notes base64/cleanBlob (FP14.markupcraft.85).** `private_notes.rs` ports `toB64`, `fromB64` and `cleanBlob`
  (format/version/it range, base64 alphabet, 16-byte salt, 12-byte iv); node-oracle test passes. Open: PBKDF2/AES-GCM
  sealing and the keychain/IndexedDB store (host crypto).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: classroom wire helpers

- **Classroom protocol helpers (FP14.markupcraft.84).** `live_classroom.rs` ports the host-free constants, `room_of`,
  `wire_op`, `is_cls_op`, `check_wire_ops` and `ago_parts`; a node-oracle test passes. Open: crypto sealing, the
  teacher's ClassStore and the page controller.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: live presence/follow pure helpers

- **Live presence and follow models (FP14.markupcraft.83).** `live_presence.rs` ports `live-presence.js`'s pure parts
  (`PEOPLE`, `person_colour`, `clean_name`, `cap_boxes`, `presence_body`, `read_presence`, `points_box`, `box_rect`,
  `ease`) and `live_follow.rs` ports `view_body`, `fit_units`, `same2d`, `same3d`, `ago_key`; node-oracle tests in
  `tests/live_presence.rs` pass. Open: the DOM/canvas attach and classroom/crypto wiring.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: download file-name helper

- **`download`'s file name (FP14.markupcraft.82).** `uiutil::download_name` replaces runs of `\ / : * ? " < > |`
  with `_` like `ui-util.js`; the `uiutil` unit test covers it (1 test passes).

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: reply author prompt

- **Reply author prompt (FP14.markupcraft.81).** `FieldState.pending_reply` + `field_reply_offering_author` ask for the
  author before posting a record reply when none is set; the shared `ask_author_prompt` is used by both the new-record
  and reply paths, and "Not now" continues with an empty author. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: date display helpers

- **ui-util date words (FP14.markupcraft.80).** `uiutil::short_date` ("Oct 10, 2026") and `date_time`
  ("Oct 10, 2026, 5:05 PM") format in the computer's zone from `js::parse_date`/`civil` + `cc_clock::local_ms`, with
  empty strings for invalid input; unit test added. `cargo test -p cc-markup --lib uiutil` passes.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: unit settings dialog

- **Settings › General › Units (FP14.markupcraft.79).** `markupunits.rs` renders the per-kind unit lists with switches,
  stars and Reset over `UnitPrefs`; `MarkupTools.unit_prefs`/`units_open` keep the lists and dialog state and persist
  them in the tool prefs (`units`); `markup.units` adds open/close/toggle/star/reset; the `shell.units.*` EN/ES keys
  were added. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: record author prompt

- **M.2 author prompt (FP14.markupcraft.78).** `FDialog::AuthorPrompt` + `field_new_offering_author`: starting an RFI,
  submittal or daily log with no author asks for the name (max 80 chars, empty refused, Not now continues with an empty
  author) and then starts the record; `FieldState.pending_author` carries the type. `cargo check -p cc-ui-egui --lib`
  clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: tasks, batch links, Arc tool, Issues, My objects, record UI

- **M.4 tasks UI (FP14.markupcraft.64).** `markuptasks.rs`: the Tasks tab (rows with title/assignee/state/due/link,
  overdue and filters), Check now, the task dialog, task sidecar save/open (`markup.sidecar`), CSV export and the
  `tasks_set`/`tasks_check`/`tasks_list` commands with the auto-close-on-newer-revision hook; `markup.tab=tasks`.
- **M.6/M.7/M.8 UI (FP14.markupcraft.72–.74).** `markupbatch.rs` (batch links review over `cc_markup::batchlink`),
  `markuparc.rs` (Arc tool ten methods, typed angle/length/radius/direction and `markup.arc`), `markupissues.rs`
  (Issues panel, issue history/changes, record forms, exports/imports and `markup.issues`), plus the shared TakeoffCraft
  arc-method state in `tkarc` (used by `takeofftools.rs`).
- **M.11 panel (FP14.markupcraft.76).** `markupmyobj.rs`: My objects panel state/widgets and desktop `HttpTransport`
  (`list`, keep, remove, folders, use, token/base) over `cc_takeoff`/`cc_markup` and the `markup.myobjects` commands;
  `HttpTransport` tests cover request building/response parsing. Browser IndexedDB/drag-drop remain browser-only.
- **M.2 record UI (FP14.markupcraft.77).** Record remove now asks first (`FDialog::RecordRemove`), and the Field tab has
  a file picker for attachments (`record-attach` → `field_attach_file`). Author prompt still open.
- **Tests/checks:** `cargo check -p cc-ui-egui --lib` clean for the merged branch; the new unit tests are in
  `markuptasks.rs`, `markupbatch.rs`, `markuparc.rs`, `markupissues.rs` and `markupmyobj.rs`.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: PDF font embedding and the document PDF

- **`cc_markup::pdf_font`** (`report/pdf-font.js`): read_ttf (table checks, head/hhea/maxp/hmtx/loca/glyf, cmap formats 4
  and 12, OS/2 metrics, post italic), FontUse (cid/box/encode with NFC + stand-ins + Thai ops), missing_glyphs,
  subset_ttf (renumbered glyphs, composite components, head/hhea/maxp/post/cmap 4, cvt/fpgm/prep/gasp/OS2/name, sfnt
  checksums) and font_objects (Type0/CIDFontType2/FontDescriptor/FontFile2/ToUnicode, optional pack). 6 tests, byte-exact
  subsets and font objects against the JS module under node.
- **`cc_markup::doc_pdf`** (`report/doc-pdf.js`): text_width, font_kinds, FONT_FILES, document layout (wrapping, lists,
  quotes, rules, tables with column sizing, repeated header, footers), handwritten PDF 1.4 assembly and doc_pdf_fonts
  with pdf_font subsets/bidi shaping; 5 tests, byte-exact docPdf/docPdfFonts against node. **`cc_markup::report_outline`**
  (`report/outline.js` pure plan): write_outline_plan (ref order and node/root dictionaries) and add_page_link plan; the
  pdf-lib object graph is not ported.
- **Tests**: `tests/pdf_font.rs` 6, `tests/doc_pdf.rs` 5, lib report_outline 1.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: summary page sizes

- **Summary workbook and report page sizes** (`summary.js`, `list-export-ui.js` `pageSizeRows`, 0.10 SU.1805):
  `cc_markup::summary::SummaryPage` and `summary_sheets_with_pages` add the By-sheet Paper size column and the "Page sizes"
  worksheet (title, file, page, Paper size, Width/Height mm, size text, Orientation, Not the main size); `SheetRef`
  carries `size`/`size_mm`; `cc_io_markup::summary::summary_pdf_with_pages` prints the "Page sizes: ..." line under
  the title block. The export builds the page rows from every open sheet with `pagesize::group_by_size` and the odd-size
  marking. 3 tests (`summary_pages.rs`, `frozen.rs`, `frozen_pdf.rs`), `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — MarkupCraft 0.14.0 forward-port: area clip, lasso, My objects model, record BCF

- **`cc_markup::areaclip`** (`areaclip.js`): the AREA_FORMAT/KEY/MAX_BYTES/MAX_PX/DPI/MM_PER_PT/TINTS constants, png_size,
  make_area_clip, clean_area_clip, same_image, size_mm, ellipse_points, shape_box, overlay_pixels, pixels_for,
  fit_two_points and turned_size. 9 tests pinned to the JS module under node.
- **`cc_markup::lasso_core`** (`lasso-core.js`): LASSO_MODES/next_mode/lasso_mode/thin/point_in_poly/segs_cross and
  lasso_select with the JS grid index and runs_inside. 5 tests pinned to the JS module under node.
- **`cc_markup::myobj_client`** (`myobjects/keep-store.js`, `myobjects/my-objects.js` DOM-free model): constants,
  uuid/token/read_token, clean_card/clean_list, query and request builders, list_all_more, size_text, kept_record,
  keep_error_code and the 76 English fallback keys. 7 tests pinned to the JS module under node.
- **`cc_markup::bcf` record export** (`bcf.js` recordTopicFiles, `field-ui.js` exportBcf): `RecordTopic` and
  `build_record_bcf` write RFI/Submittal/Daily-log topics with facts, comments, viewpoint and snapshot; extensions.xsd
  gains the record TopicTypes/statuses; the Field tab has the `rec.bcf` export and `markup.record` learns `export:bcf`.
  1 test (`tests/bcf_records.rs`). UI check pending on this host (rustc ICE/SIGSEGV).
## 2026-12-17 — MarkupCraft 0.14.0 forward-port: the remaining help topics

- **Help topics** (`app/help/*.md`, 0.12.1 + 0.14.0): the 23 English topics missing from `studio/ui-egui/help/markupcraft/`
  (clean up and bring in, copy an area, draw an arc, field records, fill a form, follow in live, issues and revisions,
  markups that act, merge markups, my objects, notes and pasteboard, page content, page sizes and paper names, redline
  to revision, scroll pages, split view, voice notes and decisions, what changed in words, and the five what's-new
  notes) are copied unchanged and registered in `studio/ui-egui/src/help_files.rs` (61 topics for the app). `cargo check
  -p cc-ui-egui --lib` clean.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the mouse input profile

- **`cc_markup::input_mouse::InputMouse`** (`input-mouse.js`, 0.5 part 4): mouse/set_mouse/on_mouse/off_mouse,
  wheel_factor, pan_button, set_drag_select/drag_select, action_3d.
- **Tests**: `apps/markupcraft/markup/tests/input_mouse.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the trackpad wheel pad

- **`cc_markup::wheel_pad`** (`wheel-pad.js`, 0.7 D7.56): PadDetector (is_swipe, until).
- **Tests**: `apps/markupcraft/markup/tests/wheel_pad.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes (60 test result lines).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the PDF font faces

- **`cc_markup::font_faces`** (`font-faces.js`, FX.960): FACES, clean_face, base_font, font_key, da_name, CSS_FAMILY,
  the four Times WinAnsi width tables, byte_advance.
- **Tests**: `apps/markupcraft/markup/tests/font_faces.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the issue panel host

- **`cc_markup::issuelog_host`** (`issuelog/host.js` + the model half of `issues-markup.js`): sheet_id, FileHost
  (get/set/changes/issue), markup_sheets, mark_records.
- **Tests**: `apps/markupcraft/markup/tests/issuelog_host.rs` — 1 test pinned against the JS modules run under node. The
  full cc-markup suite passes (57 test files).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the one issue history

- **`cc_markup::issuelog`** (`issuelog/history.js`, 0.10 BK.46/BK.48): next_rev, text_print, sheet_print, element_print,
  clean_record/clean_history, last_issue_of/sheet_rev/next_code, plan_issue, add_issue/remove_issue, pack_prints/
  unpack_prints/compare_prints, changes_since, next_ref/put_record/drop_record/records_for, changelog with table/csv/
  markdown, history_json/read_history_json, merge_history, from_sheet_issues.
- **Tests**: `apps/markupcraft/markup/tests/issuelog.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes (58 test binaries).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: right-to-left text

- **`cc_markup::bidi`** (`report/bidi.js`): `is_rtl_code`, `joins_across`, `shape_arabic`, `bidi_class_of`,
  `first_strong`, `bidi_levels`, `visual_line`, `reorder_by_level`, `bidi_line`. The UAX #9 levels come from the
  `unicode-bidi` crate (added to cc-markup's deps); the Arabic forms table and the simplified line algorithm are ports.
- **Tests**: `apps/markupcraft/markup/tests/bidi.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes (57 test binaries).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: Library credits

- **`cc_markup::credits`** (`report/credits.js`): stepString, fromIfcText, dxfString, fromDxfText, fromFile, merge, line,
  split, gather, wrapText, creditRows, creditsTable.
- **Tests**: `apps/markupcraft/markup/tests/credits.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes (56 test binaries).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the FreeText look

- **`cc_markup::freetext`** (`freetext.js`, 0.7.1 71.4): `comps_hex`, `face_of_name`, `parse_da`, `parse_css`, `parse_rc`,
  `ap_text_look` (the appearance stream) and `free_text_look` (the AP > RC > DS > DA order).
- **Tests**: `apps/markupcraft/markup/tests/freetext.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes (55 test binaries).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: table sign-off

- **`cc_markup::tables_signoff`** (`tables/signoff.js`, 0.10 BK.62): `fingerprint`, `make_signoff`, `clean_signoff`,
  `holds`.
- **Tests**: `apps/markupcraft/markup/tests/tables_signoff.rs` — 1 test pinned against the JS module run under node. The
  full cc-markup suite passes (54 test binaries).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: My objects folders

- **`cc_markup::myobj_folders`** (`myobjects/folders.js`, 0.14 MW.503): the folder paths and tree of "My objects",
  `plan_move_object`/`plan_move_folder`/`plan_drop_folder`/`plan_remove_folder`, `search`, `still_empty`.
- **Tests**: `apps/markupcraft/markup/tests/myobj_folders.rs` — 1 test pinned against the JS module run under node. The
  full cc-markup suite passes (53 test binaries).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: OCR words on the sheet

- **`cc_markup::ocr`** (`ocr.js`, 0.7.1 71.10): the language table and codes, `lang_for`, `default_langs`, `clean_langs`,
  `has_text`, `ocr_scale`, `media_box`, `ocr_matrix`, `ocr_items`, `ocr_summary`, `ocr_state`, `clean_ocr_state`.
- **Tests**: `apps/markupcraft/markup/tests/ocr.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the clause-traced report kit

- **`cc_markup::calc_report`** (`report/calc.js`, IND.5): the constants, `meets`, `validate`, `problems_of`, `to_markdown`
  and `to_html` (the exact report words and the refusal messages).
- **Tests**: `apps/markupcraft/markup/tests/calc_report.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes (51 test binaries).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: batch links engine

- **`cc_markup::batchlink`** (`batchlink.js`, 0.9 SU.1085; `regex` added to cc-markup): `shape_of`, `find_callouts`,
  `sheet_views`, `resolve_callout`, `view_key`, `link_view_for`, `plan_links`.
- **Tests**: `apps/markupcraft/markup/tests/batchlink.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes (50 test binaries).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the PDF form helpers

- **`cc_markup::forms`** (`forms.js`, pure helpers): `ref_id`, `storage_value`, `drawn_by_us`, `clean_value`.
- **Tests**: `apps/markupcraft/markup/tests/forms.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the page and task problems

- **`cc_markup::problems`** (`problems-markupcraft.js`, pure part): `page_problems` (pages that failed to draw, pictures
  lost, OCR failed/empty) and `task_problems` (overdue tasks), the shared-problem objects with their message keys.
- **Tests**: `apps/markupcraft/markup/tests/problems.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes (48 test binaries).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the bookmark model

- **`cc_markup::bookmarks`** (`bookmarks.js`, pure part): `from_sheets`, `clean_bookmarks` (limits, levels, titles, pages)
  and `count`.
- **Tests**: `apps/markupcraft/markup/tests/bookmarks.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes (47 test binaries).

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the arc geometry and the arc tool

- **`cc_markup::arcs_lib`** (the shared `arcs/arcs.js`, cc-arcs 0.9 FX.137): the eleven methods and roles, circle3,
  arcThrough, solve with the error codes, pointerValue, drag, the point helpers.
- **`cc_markup::arc_tool`** (`arc-tool.js`): ARC_METHODS, arc_session (the step machine: role/numeric/started, point,
  value, pointer, back, preview, finish) and typed_value (degrees, direction with rotation, lengths/radii).
- **Tests**: `apps/markupcraft/markup/tests/arcs_lib.rs`, `tests/arc_tool.rs` — pinned against the JS modules run under
  node. The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: pen markup cleaning

- **`cc_markup::pen_clean`** (`pen-clean.js`, 0.8 EG.55): `fields_for` (the markup form of a cleaned entity) and
  `clean_pens` (pens by sheet through `sketch::clean_sketch`, changes and skipped).
- **Tests**: `apps/markupcraft/markup/tests/pen_clean.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: pen sketch cleaning

- **`cc_markup::sketch`** (`stroke-clean.js`, 0.8 EG.55): `fit_circle`, `clean_stroke` (line/circle/arc/rect/poly with the
  ortho and right-angle squaring, Douglas–Peucker sides) and `clean_sketch` (ends joined to each other and to the
  drawing's own corners within tol).
- **Tests**: `apps/markupcraft/markup/tests/sketch.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: length arithmetic

- **`cc_markup::lencalc`** (the canonical `lencalc.js`, 0.6 DF.3): `calc`, `names_in`, `has_arithmetic`, the error codes.
- **Tests**: `apps/markupcraft/markup/tests/lencalc.rs` — 3 tests against the JS oracle. The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: formula columns for the table engine

- **`cc_markup::tables_formula`** (`tables/formula.js`, the shared canonical module): `clean_formulas`, `names_of`,
  `check_formula`, `with_formulas` (the unit powers, the formula functions, bool words, bad-formula words and errors,
  the appended totals) and `describe_error`.
- **Tests**: `apps/markupcraft/markup/tests/tables_formula.rs` — 1 test pinned against the JS module run under node.
  The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the worksheet engine

- **`cc_markup::worksheet`** (`worksheet.js`, the shared canonical module, whole): the formula language (in .40) plus
  `clean_worksheet`, `run_worksheet` (filter, group, sort, totals, subtotals, error cells), `fields_of`, `to_csv`,
  `to_xlsx_sheet`, `table_layout` (paper mm), and the JS toFixed rule.
- **Tests**: `apps/markupcraft/markup/tests/worksheet_engine.rs` — 1 test pinned against the JS module run under node.
  The full cc-markup suite passes.
## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: class edits routed on arrival

- **Class edits routed on arrival (FP14.takeoffcraft.213).** `TkAdapter` now carries the class room state and the
  session's peers/presence, and its `apply` is the `live-classroom.js` wrapper's: in a class room the inner model takes
  only unwrapped ops; a class op (`op == "cls"`) is routed — one of this window's own is skipped on its own commit,
  rolled back when not helping, or its kept plain ops applied (`help_active`); a foreign one goes by `foreign_route`
  through `inbound_wire` (the student's edit kept and, when the teacher looks in, applied; the teacher's payload opened
  for a student). An ordinary session applies plain ops and drops class ops (never into the model). `cargo check
  -p cc-ui-egui --lib` clean. Open: stash/thumb from the tick, `ld`.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: class edits sealed in the model stream

- **Class edits sealed in the model stream (FP14.takeoffcraft.212).** `TkLive::local_steps` now follows the class room:
  it keeps `ClassUi.session`/`me` from the live session and, for each local step, takes the other side's presence
  (`takeoffclass::other_presence`: the host peer's for a student, the looked-in room's student for the teacher), runs
  `sealed_step` on the step's marked ops and inverse, and when the edit is shared (`route_mode == Share`) sends the
  wrapped change — `ops: [sealed op]`, `inverse: [sealed inverse]`, empty label — instead of the plain ops; an ordinary
  session, a teacher not helping or an unknown key keeps the plain step. `cargo check -p cc-ui-egui --lib` clean.
  Open: the inbound side in the live remote op stream, stash/thumb from the tick, `ld`.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: class room inbound ops

- **Class room inbound ops (FP14.takeoffcraft.211).** `takeofflive::apply_ops` applies one ops list to a takeoff
  (`apply_one` each, version bumped once). `takeoffclass::inbound_wire` is `ingest(o, c)` / `fromTeacher(plain)` of
  `live-classroom.js`: `foreign_route` then — for the teacher's window — the student's `s` op opened with their key
  (`open_wire`), kept by `ingest`, and when the teacher looks in on that room the kept ops applied to the takeoff
  (`apply_ops`, the count returned); a snapshot piece that completes is inflated and kept (`finish_snapshot`); a
  student's window opens the teacher's `t` payload and a help message sets `helper`. The live session's remote op
  stream does not call it yet. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: class room sealed steps

- **Class room sealed steps (FP14.takeoffcraft.210).** `takeoffclass::sealed_step` is `route(step)`'s outbound side of
  `live-classroom.js`: only a shared edit (`route_mode == Share`: a student in the class or the teacher helping in a
  room); its direction `shared_dir`, the student's room `shared_c` (this window's `me`, kept on `ClassUi`, or the
  looked-in room's client); the forward ops and the inverse each get an x (`ClassUi.edits`: `SealedEdits`), their
  `{k:"O", i|j, ops}` payloads sealed into wire ops by `seal_wire`, and the inverse's x kept beside the forward's.
  `live_panel` keeps `ClassUi.me` from the session. The edits are not yet put into the live model stream.
  `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: class room 1 s tick

- **Class room 1 s tick (FP14.takeoffcraft.209).** `takeoffclass::tick_class` gates the upkeep to one second
  (`ClassUi.last_tick`) and applies `live_classroom::tick_plan`: an ordinary session's welcomed non-host window on the
  host's `cls.on === 1` marker enters the pending student state with a fresh key pair (`new_key_pair`, its hex `pk`)
  and the host's cleaned name; `live_panel` computes the session's welcomed state, the host's name and marker from the
  session and calls it each frame. `cargo check -p cc-ui-egui --lib` clean. Open: the publish/stash/thumb flags the
  live layer takes, class ops in the model stream, a lead flag for `ld`.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: Back restores the teacher's own file

- **Back restores the teacher's own file (FP14.takeoffcraft.208).** `takeofflive::takeoff_snapshot` is the live snapshot
  bytes (the adapter's `snapshot` now calls it); `ClassUi.own` keeps the teacher's own snapshot taken before the first
  Look in (`own = inner.snapshot()`), and Back (and End) load it back into the takeoff with `apply_copy` before
  clearing the looking/helping state. `cargo check -p cc-ui-egui --lib` clean. Open: class ops in the model stream, the
  1 s tick, a lead flag for `ld`.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: Look in loads the copy

- **Look in loads the copy (FP14.takeoffcraft.207).** The panel's Look in now does `lookIn(r)`'s model work: when the
  room is not big and has a copy, the copy's snapshot bytes and kept ops are applied to this window's takeoff with
  `takeofflive::apply_copy` (the student's client claims the ids), and only when that load succeeds does the panel
  show the room as looked in (`looking`, helping off). `cargo check -p cc-ui-egui --lib` clean. Open: class ops in
  the model stream, the 1 s tick and Back's restore of the teacher's own file.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: applying a class copy

- **Applying a class copy (FP14.takeoffcraft.206).** `takeofflive::apply_copy` is `lookIn(r)`'s model side of
  `live-classroom.js`: the student's snapshot bytes (the live snapshot format `{v, takeoff, pdfs}`) replace this
  window's takeoff state — ids claimed for the student, undo/redo stacks cleared — and then each kept ops list is
  applied in order; the snapshot's PDFs are not opened (this window keeps its own files); false for bytes that are not
  a takeoff snapshot. `cargo check -p cc-ui-egui --lib` clean. Open: the panel's Look in calling it, the class ops in
  the model stream and the 1 s tick.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: takeoff presence body

- **TakeoffCraft presence body (FP14.takeoffcraft.205).** `TkLive::presence` now builds the JS `presenceBody` — `sp`,
  `cur`, `sel` (the selected mark's box through `points_box`, capped by `cap_boxes`), `cmd` (empty: the takeoff
  adapter sends no command word) — and adds the follow view body `vw` and `ld` (0: no lead toggle yet) when the sheet
  view's size is known, plus the class room's `cls`/`cr` when `class_presence` says they change.
  `cargo check -p cc-ui-egui --lib` clean. Open: the model stream's class ops, the 1 s tick and applying copies.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: takeoff presence with class fields

- **TakeoffCraft presence with the class fields (FP14.takeoffcraft.204).** `TkLive::presence` (TakeoffCraft's
  `LiveView` presence) now sends `sp` (the sheet on screen) and `cur` (the pointer in PDF user units, or null) each
  frame, and — when `takeoffclass::class_presence` says the class presence changes — the class room's `cls` and `cr`
  fields (`live-classroom.js` `publish`); the live session's own poll sends it when it changes. `cargo check
  -p cc-ui-egui --lib` clean. Open: the class ops in the model stream, the 1 s tick and applying copies.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: class room keys and sealed wires

- **Class room keys and sealed wires (FP14.takeoffcraft.203).** `takeoffclass::ClassUi` now carries this window's class
  key pair (`keys`), its public key hex (`pk`), the `cr` count, the last `cls` and the session id; `start_class`
  generates the pair with `cc_live::classroom::new_key_pair` (Start in the panel now calls it), `class_presence` gives
  the `{cls, cr}` fields to set when `publish_needed` says so (the `cr` count up on a forced send), and `seal_wire` /
  `open_wire` seal a payload (`seal_json` with the room key from the other side's `cls.pk`) and wrap it with
  `wire_op`, or open a class op's `b` back to JSON. `cargo check -p cc-ui-egui --lib` clean. Open: sending these
  through the live session (privacy presence, ops, ticks) and the panel's own presence.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: class room panel thumbnails

- **Class room panel thumbnails (FP14.takeoffcraft.202).** `takeoffclass`'s cards now draw the student's picture: a
  `Thumbs` cache on `ClassUi` keys each room's bytes to a GPU texture (decoded with the image crate — PNG and JPEG;
  a WebP picture the crate build cannot decode, and any absent picture, keeps the 96×60 grey placeholder), the image is
  drawn contained in a 96×60 box. `cargo check -p cc-ui-egui --lib` clean. Open: the live-session controller wiring
  (keys, sealed ops, presence, ticks) and a WebP decoder (the image crate's `webp` feature is not in the lockfile).

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: class room sealed JSON payloads

- **Class room sealed JSON payloads (FP14.takeoffcraft.201).** `cc_live::classroom::{seal_json, open_json}` are
  `sealPayload`/`openPayload`'s sealing of a payload: JSON → MessagePack (`pack` of live-client.js, via cc-live's own
  msgpack), sealed with the room key (24-byte nonce + XChaCha20-Poly1305); opening unseals, unpacks and turns the
  MessagePack value back to JSON (integers stay integers, bytes arrays stay arrays). A new classroom test (3 pass).
  `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-18 — TakeoffCraft 0.14.0 forward-port: class room controller state

- **Class room controller state (FP14.takeoffcraft.200).** `live_classroom::ClassCtl` is the controller's state and mode
  transitions of `live-classroom.js`: `start` (host only, no student yet; clears the store), `end`,
  `enter_pending`, `accept` (counters restart, picture due), `leave`, `look_in` (host only, copy present and not big;
  another room goes back first), `back_to_class`, `help_on`/`help_off` (the plain `{k:"H",on}` payload), and
  `publish(force, have_cls)` (the `cls` to set, `null` to clear, None when unchanged). A new live_classroom test
  (14 pass). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room sealed payloads

- **Class room sealed payloads (FP14.takeoffcraft.199).** `live_classroom::{snap_payloads, big_payload, thumb_payload,
  help_payload}` build the bodies the controller seals for its control messages of `live-classroom.js`: one
  `{k:"S", id, i, of, enc, upto, tj, data}` per snapshot piece (None for a too-big plan, which sends `{k:"B"}`),
  `{k:"T", img, w, h}` for a picture and `{k:"H", on: 1|0}` for starting or stopping help. A new live_classroom test
  (13 pass). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room panel in the live session

- **Class room panel in the live session (FP14.takeoffcraft.198).** `takeoffclass::live_panel` draws the panel each frame
  of a TakeoffCraft live session (called from `liveapps` after the Live window's commands): the roster rows come from
  `live_classroom::roster` over the session's peers and presence, and the pressed `ClassAct` moves this window's
  `ClassUi` state — Start ("host"), End (clears the store and looking/helping), Look in (that room), Help/Stop helping,
  Back, Leave ("left"), Follow (the sheet view's follow tracker). The controller's keys, sealed wire ops and timers are
  not wired yet, so nothing is sent. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room panel widget

- **Class room panel widget (FP14.takeoffcraft.197).** `takeoffclass::{ClassUi, ClassAct, panel}` draw
  `live-classroom.js`'s `mountUi` in egui: the fixed top-right toggle with the count (`toggle_text`), the bar
  (`banner_text`, with Leave for a student and the no-save hint while the teacher looks in), the Start screen for a
  host's ordinary session (`can_start`, the busy note), and the teacher's panel — privacy note, the roster cards
  (name, `card_bits`, Look in / Follow or Help / Stop helping and Back to class via `card_actions`/`card_can_look`),
  the "How the class room works" note and End; `panel` returns the button pressed (`ClassAct`) for the controller.
  `cargo check -p cc-ui-egui --lib` clean. Open: calling it from the live session and the class room controller.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room panel view model

- **Class room panel view model (FP14.takeoffcraft.196).** `live_classroom::{cr_word, toggle_shown, toggle_text,
  banner_text, card_bits, card_actions, card_can_look}` are the panel's words and state from `live-classroom.js`:
  the toggle's visibility and "Class room · n of m working" text, the bar's reminder / looking / helping lines, a
  student's card bits (joined/away, last edit age or no edits, edits, big/no copy), the card's buttons
  (Look in / Follow, or Help / Stop helping + Back to class) and whether Look in is enabled; the three words the
  catalogs lack (`live.cr.student.away`, `live.cr.follow`, `live.cr.help`) use the JS's English defaults. A new
  live_classroom test (12 pass). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room upkeep tick

- **Class room upkeep tick (FP14.takeoffcraft.195).** `live_classroom::{TICK_EVERY, TickPlan, tick_plan, peer_join_publish,
  welcome_snapshot}` are `tick()`'s decisions of `live-classroom.js` (the 1 s upkeep): an ordinary session joins only
  on the host's `cls.on === 1` marker once welcomed and not from the host's own window; otherwise the presence is
  published, the stash retried when non-empty, a student sends a picture and the teacher's panel ticks; a peer arriving
  (`state == "in"`) makes the host publish again, and a welcomed student sends a fresh snapshot. A new live_classroom
  test (11 pass). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room presence and snapshot cadence

- **Class room presence and snapshot cadence (FP14.takeoffcraft.194).** `live_classroom::{presence_cls, publish_needed,
  maybe_snapshot, SnapshotPlan, snapshot_plan}` are the controller's cadence helpers of `live-classroom.js`: the `cls`
  presence (host `{pk, on: 1}`, student `{pk, ok, big}`), whether `publish(force)` must send (forced, or the cls differs
  from the last sent / the session's presence), whether `maybeSnapshot` fires at `SNAP_EVERY` edits (resetting the
  count), and `sendSnapshot`'s plan — a raw snapshot over `MAX_COPY` is too big (no pieces, id not spent), else
  deflated (zlib) over 4096 bytes, split into at most `CHUNK`-byte pieces with the next id, `of`, `upto` and `tj`. A new
  live_classroom test (10 pass). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room snapshot inflate

- **Class room snapshot inflate (FP14.takeoffcraft.193).** `live_classroom::finish_snapshot` is `finishSnapshot` of
  `live-classroom.js`: the assembled snapshot's bytes, inflated when `enc` is "deflate" (zlib, at most 512 MB out, as
  live's own snapshots), become the room's copy (`set_snapshot` at `now`, dropping the edits it covers); false when the
  bytes are missing or do not inflate. A new live_classroom test (9 pass; deflate bytes from node's zlib).
  `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room sealed edits

- **Class room sealed edits (FP14.takeoffcraft.192).** `live_classroom::SealedEdits` is the controller's `keep`/`xid`/
  `opsSent`/`tcount`/`sinceSnap`/`thumbDirty` of `live-classroom.js`: `add` numbers an own edit's x and keeps its
  plain ops (the newest `MAX_KEEP`), `has`/`ops` look them up, `set_inv`/`inv_of` hold the inverse's x, and
  `payload(x, dir)` is the sealed body — `{k:"O", i, ops}` for a student's edit (counting opsSent and marking a
  snapshot due) or `{k:"O", j, ops}` for the teacher's. A new live_classroom test (8 pass).
  `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room route decisions

- **Class room route decisions (FP14.takeoffcraft.191).** `live_classroom::{RouteDecision, route_mode, shared_c,
  shared_dir, help_active}` are the controller's `route(step)` and adapter decisions of `live-classroom.js`: an
  ordinary session shares locally, the teacher with no room looked in stays local, looking in without helping rolls
  the step back (read-only), a student in the class or the teacher helping shares, pending/left keeps it out; whose
  room the shared edits belong to (`sharedC`), this window's direction (`sharedDir`) and whether its edits go into the
  shared model (`helpActive`). A new live_classroom test (7 pass). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room foreign ops

- **Class room foreign-op routing (FP14.takeoffcraft.190).** `live_classroom::{MAX_KEEP, Foreign, foreign_route}` are
  `foreign(o)`'s decisions of `live-classroom.js`: the teacher's window ingests only `'s'`-direction ops whose room
  `s<c>` names a positive client other than itself, a student's window opens only the teacher's `'t'` op for its own
  room, and an ordinary session (off / pending / left) ignores class ops; `MAX_KEEP` = 4000 plain copies. A new
  live_classroom test (6 pass). `cargo check -p cc-ui-egui --lib` clean. Web storage `Kv` stays unported: the Serenity
  port is a native app and browser storage may not be relevant at all (to be decided with Richard).

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room ingest

- **Class room ingest (FP14.takeoffcraft.189).** `live_classroom::{Ingest, ingest}` are the teacher's `ingest(o, c)`
  decisions after a student's payload opens: `'O'` keeps the edit in the store (and says whether the teacher looking
  in applies its ops and whether a fresh snapshot is asked for), `'S'` adds a snapshot piece (the assembled snapshot
  when the last comes in), `'T'` takes a picture, `'B'` marks the room big and drops its stale copy; a new
  live_classroom test (5 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the controller's routes, sealed edits
  and the panel widget. Note: the web storage `Kv` is deferred until a replacement is decided with Richard.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room wrapper

- **Class room wrapper helpers (FP14.takeoffcraft.188).** `live_classroom::{is_own, validate_ops}` are the wrapper's
  checks from `live-classroom.js`: a class op is this window's own when its `x` is kept and its direction is the one
  this window sends; `validate` sends a list with class ops to `check_wire_ops` alone (so a class op never reaches the
  app's model), keeps an ordinary session's class ops out, and otherwise gives the app's own verdict. A new
  live_classroom test (4 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the controller and the panel widget.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: room keys

- **Class room room keys (FP14.takeoffcraft.187).** `cc_live::classroom::{room_of, hex, unhex, room_key}` are
  `live-classroom.js`'s key routing: a client's room `s<c>`, the lower-case hex (and `unhex` for 64 lower-case hex
  characters only) and `keyFor`'s derivation — the other side's `cls.pk` hex in their presence (the student's when
  hosting, the host's when a student, chosen by the caller) with HKDF-SHA-256 over the shared secret, salt
  "cadcraft-class-room/1", info "session|s<student>|dir"; a new classroom test pinned to Python's HKDF values
  (2 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the class room's controller.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room roster

- **Class room roster (FP14.takeoffcraft.186).** `live_classroom::{others_of, roster, counts, can_start}` are the class
  room panel's data from `live-classroom.js`: the students (peers other than this window, the host and assistants
  that are not gone), their row (room `s<c>`, cleaned name or `?`, state in / away / joined from the peer state and
  presence `cls.ok === 1`, last edit, edits, picture, big flag, has-copy, looking/helping), sorted by name; the
  working/total counts; and `start()`'s role/busy checks. A new live_classroom test (3 pass).
  `cargo check -p cc-ui-egui --lib` clean. Open: the panel widget and the controller.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: follow chip

- **Follow chip (FP14.takeoffcraft.185).** `PdfView::follow_chip` draws `attachFollow`'s chip at the top left of the
  sheet view in the person's colour: "Following {name}" (or the tracker's note: on another sheet / cannot follow) with
  Stop, or, when a leader asks everyone to follow, "{name} asks everyone to follow" with Follow; the button stops
  following or follows the leader (`follow(leader, true)`). `UiApp` calls it after the follow tick.
  `cargo check -p cc-ui-egui --lib` clean. Open: the class room's own list/panel.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: follow tick

- **Follow tick wired (FP14.takeoffcraft.184).** `live_follow` gains the `FollowView` trait (`has_apply`, `mine`,
  `move_view`, `go_space`, `space_name`) and `track` drives it instead of closures; a new `takeofffollow.rs` gives
  TakeoffCraft's view: `follow_mine` (the 2D body: centre in user units, units per pixel, size; none in 3D),
  `follow_step2d` (zoom to their units per pixel about the centre when off by >0.2 %, pan their centre to the middle
  when off by >0.5 px), `follow_go_space` (another sheet of the open set, switching files) and `follow_tick` (the
  tracker's tick each frame from the live session's peers/presence, the note on the takeoff's message); `UiApp` calls
  it after drawing the sheet. live_follow 5 tests pass. `cargo check -p cc-ui-egui --lib` clean. Open: the follow chip
  (the Stop button while following) and the class room's list.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: follow buttons

- **Follow / Stop following buttons (FP14.takeoffcraft.183).** The Live window's TakeoffCraft people list has a Follow
  button per person, reading Stop following for the person this window follows (`person_follow_label`), which pushes
  `takeoff.live.follow <c>` or `takeoff.live.follow-stop`; `LiveView` gains `follow_person`/`follow_stop`/`following`
  and `live::run` handles the two commands; `TkLive` drives `PdfView::follow` (`FollowTracker::follow`/`stop`). The
  tracker is not ticked yet. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: follow tracker

- **Follow tracker (FP14.takeoffcraft.182).** `live_follow::FollowTracker` is `attachFollow`'s following state of
  `live-follow.js`: `follow`/`stop`, `leader_now` (the host peer with `ld === 1`), and `track` — one tick that follows
  the leader, stops when the followed person leaves or when our view moved and theirs did not (the expected view),
  goes to their space once and notes "elsewhere" with the space name, compares view bodies (`same2d` with the fitted
  unit / `same3d`), and asks the view to move at most six times per target; a new live_follow test (5 pass).
  `cargo check -p cc-ui-egui --lib` clean. Open: the people list's follow/stop buttons and the timers that call it.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: key modifier guards

- **Modifier guards on the view keys (FP14.takeoffcraft.181).** `f` (fit page), `w` (fit width), `+`/`=`/`-` (zoom) and
  `3` (3D view) are handled only without a command modifier and without Alt, as `keys-ui.js` reaches them only after its
  command block and its Alt return (so Ctrl+F and Alt+3 do nothing). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: people list presence line

- **People list presence line (FP14.takeoffcraft.180).** TakeoffCraft's Live window now builds its people rows with
  `person_rows` (peers, presence, this window's `c`/role/name) and shows each person's
  `person_line` under their name — what they are running, the sheet they are on, when they last edited and how many
  edits this window saw. `cargo check -p cc-ui-egui --lib` clean. Open: the follow list itself (follow/stop buttons)
  and the class room's own list.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: path key and undo

- **Path tool's `p` key and Ctrl+Z (FP14.takeoffcraft.179).** The sheet view's single-key tool list now carries `p`
  (it was missing from the list while `path` was already mapped), and Ctrl+Z with the Path tool's staged segments takes
  the last segment off (`path_trim`, as `keys-ui.js` undoes per segment) instead of undoing the project. `cargo check
  -p cc-ui-egui --lib` clean. Open: the room, calibrate and check tool keys (those tools are not ported).

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room crypto

- **Class room crypto (FP14.takeoffcraft.178).** `cc_live::classroom` is `live-classroom.js`'s sealing: `new_key_pair`
  (X25519), `public_of`, `shared`, `pair_key` (HKDF-SHA-256 over the shared secret, salt "cadcraft-class-room/1", info
  "session|room|dir", 32 bytes), `seal` (24-byte random nonce then XChaCha20-Poly1305 ciphertext and tag) and `open`
  (None for a wrong key, altered or short copy); a cc-live test pinned to the RFC 7748 keys/shared secret and an
  HKDF-SHA-256 value from Python. `cargo check -p cc-ui-egui --lib` clean. Open: the class room's controller and UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room teacher store

- **Class room teacher store (FP14.takeoffcraft.177).** `cc_takeoff::live_classroom::ClassStore` is the teacher's store of
  `live-classroom.js`: `room`, `on_ops` (counted, timed, kept, sized, repeats refused, a gap asks for a fresh snapshot,
  `OPS_KEEP` asks too), `on_teacher_ops`, `on_snap_piece` (assembles a snapshot in pieces), `set_snapshot` (drops the
  edits it covers, keeps later ones), `on_thumb` (JPEG/PNG/WebP, 8..=32768 bytes, 2500 ms apart, w/h capped at 512),
  `copy`, `forget` and `clear`; `msgpack_len::packed_len` is `pack(value).length` as `sizeOfOps` measures edits (node
  oracle test). live_classroom 2 tests and msgpack_len 1 test pass. `cargo check -p cc-ui-egui --lib` clean. Open: the
  class room's crypto (`seal`/`open`, pair keys) and the UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: camera marks piping

- **Camera marks piping (FP14.takeoffcraft.176).** `live_presence::camera_marks` is `drawPresence`'s camera pass of
  `live-presence.js`: for each other person (`{ name, colour, presence }`) it runs `camera_mark` on their view body on
  this space with this window's 3D view (the same camera as ours skipped; no line of sight → no mark) and returns the
  `{ c, name, colour, at, dir, line }` marks `presenceoverlay::draw_cameras` takes; a new live_presence test (14 pass).
  `cargo check -p cc-ui-egui --lib` clean. Open: calling it and `draw_cameras` from a 3D view.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: camera glyph drawing

- **Camera glyph drawing (FP14.takeoffcraft.175).** `presenceoverlay::draw_cameras` draws the other people's 3D cameras
  as `live-presence.js`'s `camera()` does: the rotated box and lens filled in the person's colour with a white outline
  (`camera_glyph`), the lens' line when it is longer than 13, and the name clamped beside the glyph on the side away
  from where the lens points (`camera_label_x` + `label_place`); `cargo check -p cc-ui-egui --lib` clean. Open: the
  `cameraMark` → glyph piping from a 3D view.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: camera glyph geometry

- **Camera glyph geometry (FP14.takeoffcraft.174).** `live_presence::camera_glyph` is `camera()`'s glyph from
  `live-presence.js`: the box (-9,-6)–(4,6) and the lens (4,-2)–(12,-6)–(12,6)–(4,2) rotated by the mark's direction
  around `at` (upright without one), and the lens line (12,0)–(line,0) when the direction is known and `line > 13`;
  a new live_presence test (13 pass). `cargo check -p cc-ui-egui --lib` clean. Open: drawing the glyphs in a 3D view.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: eased presence pointers

- **Eased presence pointers (FP14.takeoffcraft.173).** The sheet view now drives
  `cc_takeoff::live_presence::OverlayState::frame` (τ 70 ms, this view 2D so no cameras) over the other people's
  presence each frame (`UiApp` keeps the state and the last frame's time), so their pointers glide as in
  `live-presence.js`; the eased points go to `presenceoverlay::draw_presence`. `cargo check -p cc-ui-egui --lib`
  clean. Open: the camera glyphs (3D views).

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: presence over the sheet

- **Presence overlay wired into the sheet view (FP14.takeoffcraft.172).** The central view now draws the live presence
  over the TakeoffCraft sheet: `PdfView::page_at` gives the open page's PDF→screen transform, and the view builds
  `presence_overlay`'s rows from the session's presence map and peers on the current sheet (the session's `c` as me),
  then calls `presenceoverlay::draw_presence` (which now takes the view's origin and falls back to the row's own
  projected point when no eased point is given). `cargo check -p cc-ui-egui --lib` clean. Open: the eased
  `OverlayState` driver and the camera glyphs.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: workspace views

- **Workspace view entries (FP14.takeoffcraft.171).** `workspace_takeoff::view_entry` is `listViews()` of
  `workspace-takeoffcraft.js`: an open sheet as the workspace's view list entry — `id` its sheet key, `kind` a drawing
  for a CAD sheet or a sheet for a PDF page, `name` its title and the toolbox icon; a new workspace_takeoff test
  (2 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the workspace adapter engine/registry mount and widgets.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: presence overlay drawing

- **Presence overlay drawing (FP14.takeoffcraft.170).** `presenceoverlay::draw_presence` (egui) draws `live-presence.js`'s
  overlay from `presence_overlay`'s rows and `OverlayState::frame`'s eased points: each selection as a dashed box in
  the person's colour (+4 px each side), each pointer as the arrow polygon with its name/command label clamped in the
  view (`label_place`, measured width), and the people on another space listed at the top right in
  `live.presence.elsewhere`'s words; `cargo check -p cc-ui-egui --lib` clean. Open: calling it from a view that holds
  the live presence, and the camera glyphs.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: presence overlay geometry

- **Presence overlay geometry (FP14.takeoffcraft.169).** `live_presence::{presence_arrow, label_place,
  camera_label_x}` are `live-presence.js`'s overlay geometry: the pointer arrow's four polygon corners, a label's
  clamped box position (`tw = text_w + 8`, x in [2, w - tw - 2], y in [15, h - 4]) and a camera name's side (left of
  the glyph when the lens looks right, else right); a new live_presence test (12 pass).
  `cargo check -p cc-ui-egui --lib` clean. Open: the egui overlay drawing that uses them.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: people list words

- **People list words (FP14.takeoffcraft.168).** `live_presence::{person_who, person_follow_label}` are `row()`'s first
  line of `live-follow.js` — "You" for this window, else the cleaned name or "someone", with " · host" after a host's
  name — and the row's Follow / Stop following button words; a new live_presence test (11 pass).
  `cargo check -p cc-ui-egui --lib` clean. Open: the people-list widgets that show the rows.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: path overlay

- **Path tool overlay (FP14.takeoffcraft.167).** The sheet view draws the Path tool's overlay as `pick-ui.js`'s
  `drawPick`: the hover candidates dashed (the hot one 3 px at 80 %, the others 1.5 px at 30 %) with the tolerance
  rings at an open hot path's ends, the picked paths solid at 85 % with their vertices (up to 300) and the bridged
  gaps ringed in the flag colour, a closed loop's light fill when convex, and the tolerance circle at the pointer;
  `TakeoffMode` keeps the sheet's snap index and Shift for the drawing (set by the view each hover/click).
  `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: path tool UI

- **Path tool UI (FP14.takeoffcraft.166).** The Path tool (`p`, `takeoff.set_tool` path with the scale check) is wired
  into the sheet view: clicks pick the sheet's own linework through `tk_snap_idx` (`path_click`), the pointer updates
  the hover candidates (`path_hover`), `[` `]` step the tolerance (`path_step_gap`), Tab cycles (`path_cycle`),
  Backspace takes a segment off (`path_trim`), Esc clears (`path_clear`) and Enter commits the staged lines/loops as
  marks of a linear/area item (`path_commit`, one undo step each); the status line carries the pick report
  (`path_report`: lengths, areas, tolerance, bridged gaps). `cargo check -p cc-ui-egui --lib` clean. Open: the overlay
  drawing of the picked paths.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: path tool state

- **Path tool state (FP14.takeoffcraft.165).** `cc_takeoff::pick_ui::PathTool` is `pick-ui.js`'s Path tool state over
  the sheet's linework (`pickpath`): `click` (a line near the point, or the loops around it as alternatives; Shift
  adds unless the seed is staged; another sheet clears the picks), `hover_at`, `cycle` (Tab over candidates or a
  pick's loops), `trim` (Backspace per segment), `step_gap` (the tolerance steps and the staged picks re-join at it)
  and `clear_staged`; a new pick_ui test passes. `cargo check -p cc-ui-egui --lib` clean. Open: the Path tool UI
  (the overlay drawing and the status words) in the app.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: three follow camera

- **`threeFollow` camera snap/apply (FP14.takeoffcraft.164).** `live_follow::{three_follow_snap, three_follow_apply}` are
  `threeFollow({camera, controls, scale})`'s pure side in `live-follow.js`: the camera state as a 3D view body (eye
  and target divided by the three units per model unit; up; orthographic `o`/`z` or a finite `f`) and a view body back
  to the camera's eye and target (times the scale; up; an orthographic zoom or a perspective fov when the body carries
  them); a new live_follow test pinned to the JS module under node (4 pass). `cargo check -p cc-ui-egui --lib` clean.
  Open: the three.js camera/controls callbacks in the app.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave heartbeats

- **Autosave heartbeats and live-session checks (FP14.takeoffcraft.163).** The takeoff's autosave writes a heartbeat
  for this session each tick; the recovery offer now uses `live_sessions` (a session that beat within 45 s is alive)
  and `orphans` (the newest 20 copies within 30 days kept, the rest removed), clears the heartbeats of stopped
  sessions, and offers only the copies whose sessions are not running. `cargo check -p cc-ui-egui --lib` clean. Open:
  the web store.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: recovery dialog

- **Recovery dialog wired (FP14.takeoffcraft.162).** `takeoffrecover.rs` is TakeoffCraft's "Recover your work?" dialog:
  on the first frame the store exists, `autosave_offer` lists the journal copies another session left (newest first,
  this session's own records skipped); `recovery_window` shows them with Recover / Discard / Discard all / Not now in
  the shell's words; Recover folds a copy's journal (`recover_state`), loads it as an unsaved project (`project_json`
  + `Takeoff::load`), removes the copy and starts a fresh journal; Discard removes one. `cargo check -p cc-ui-egui --lib`
  clean. Open: live-session checks for the copies and the web store.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: takeoff autosave wired

- **Takeoff autosave wired (FP14.takeoffcraft.161).** `TakeoffMode::autosave_tick` (`takeoffcraft.js`'s
  `autosave.doc` and its `model.on(() => adoc.changed())`, called from `PdfView::sync_takeoff` each frame) follows the
  takeoff through the journal (`ChunkHistory::sync`), gives the document a change when it differs (2 s after the edits
  stop, at most 30 s between the first unsaved change and the copy), writes when due (`writeJournal`: base or delta)
  with the meta from `takeoff_meta(name, files)`; the desktop store is the autosave folder under the user's data
  directory, memory without a driver yet. `cargo check -p cc-ui-egui --lib` clean. Open: the recovery dialog and the
  web store.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave document state

- **Autosave document state (FP14.takeoffcraft.160).** `autosave::TakeoffDoc` is the takeoff's autosave document over a
  [`Store`]: the timing state, the journal, the meta and the recovery record/base state; `changed` gives the wait,
  `save` writes now (the journal write, then the revision marked saved), `rename`, `clean` (the copy goes) and `close`
  (clean, then closed). A new autosave test (21 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the host's
  timers, model change hook and recovery dialog.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: journal write driver

- **Autosave journal write driver (FP14.takeoffcraft.159).** `autosave::{put_big, put_big_with, get_big, del_big,
  del_record_data, del_record, write_journal}` is `writeJournal` over a [`Store`]: the whole payload or its parts then
  the marker, the journal record's data cleaned segment by segment, and one write — a new base (first write, another
  epoch, many/large deltas) or a delta — with the data split when big, the index moved, the old base's data removed and
  the chunks committed last; a new autosave test (20 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the document
  timers and the model change hooks.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: journal records

- **Autosave journal records (FP14.takeoffcraft.158).** `autosave::{JOURNAL_SUFFIX, JOURNAL_FORMAT,
  journal_base_record, journal_delta_record, journal_base_written, journal_delta_written}` are `writeJournal`'s
  bookkeeping: the base index record (format 2, app `<app>~j`, journal true, generation, segs 0), the delta record
  (savedAt, total size, meta, name, one more segment, bigSegs at the old count) and the base state journal_full reads
  (epoch, segs, baseBytes, segBytes) after a base or a delta; a new autosave test (19 pass).
  `cargo check -p cc-ui-egui --lib` clean. Open: the writeJournal driver (putBig/clean/close hooks) and the timers.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: typed-quantity new item

- **Typed quantity in the new-item form (FP14.takeoffcraft.157).** The item form's type choices now include
  `type.fixed` (Typed quantity (no drawing)), as the JS item form does; a fixed item made there gets the LS unit and
  the typed-quantity fields (quantity, bid area, origin). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: typed-quantity item fields

- **Typed-quantity item fields (FP14.takeoffcraft.156).** A fixed item's properties now show `fixedFields`
  (`item-fields-ui.js`): its quantity (typed, up to six decimals, committed as `undo.item.qty` through the existing
  `item_field` handler), its bid area picker when the takeoff has areas (None or an area, `undo.item.area`) and its
  origin line (`origin_text`, else "Typed by hand…"). `cargo check -p cc-ui-egui --lib` clean. Open: the dedicated
  typed-quantity dialogs.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: settings display choices

- **Settings display choices (FP14.takeoffcraft.155).** `cc_takeoff::settings_ui` is `settings-ui.js`'s pure display
  choices: `len_mode` (TakeoffCraft's length choice or Follow Global's starred metric, else feet-inches), `temp_mode`
  (Follow Global's temperature, else °C for metric lengths and °F otherwise), `field_unit` (display unit when metric,
  else the item's own), `len_field`, `len_hint`, `ft_in` and `area_show` (m² for metric lengths or a metric item, else
  SF); a new settings_ui test passes. `cargo check -p cc-ui-egui --lib` clean. Open: the typed-quantity dialogs.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: bundle targets

- **Bundle targets for models and drawings (FP14.takeoffcraft.154).** A project bundle opened with a BIM model
  (BimCraft: the model and the drawings) or a drawing being edited (CadCraft: the drawings) takes that app's files
  through `expand_bundles` as a plan set does; with nothing open the message names what to open first.
  `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: bundle open path

- **Project bundle open path (FP14.takeoffcraft.153).** Opening a `.ccbundle` / `ccbundle.zip` in a plan set expands it
  through `bundle_plan::expand_bundles` into the files this app takes (TakeoffCraft: layout PDFs then drawings;
  MarkupCraft: sheets) and opens each ordinary file through the open path, with the bundle's notes (count, empty,
  failed) in the takeoff message; a bundle opened with no plan set says so. `cargo check -p cc-ui-egui --lib` clean.
  Open: the BimCraft/CadCraft bundle targets (their apps' open paths).

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: people list lines

- **People list row lines (FP14.takeoffcraft.152).** `live_presence::{person_bits, person_line}` are `row()`'s second
  line of `live-follow.js`: what the person is running, the space they are on (cleaned to 40 chars) and the edits this
  window saw ("Edited …", "Edits: n", or "No edits yet") in the language now, joined with " · "; a new live_presence
  test (10 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the people-list widgets that show the rows.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: folder autosave driver

- **Folder autosave driver (FP14.takeoffcraft.151).** `autosave::folder_kv(root)` (desktop; not wasm) is a
  [`Kv`](autosave::Kv) over a folder: one file per key, its name the key's hex, `Put`/`Get`/`Delete`/`List` (a file
  that is not a key's hex is ignored); with `KvStore` it gives the desktop a concrete autosave store. A new autosave
  test (18 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the web storage `Kv` and wiring the document into
  TakeoffCraft.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: key-value autosave driver

- **Key-value autosave driver (FP14.takeoffcraft.150).** `autosave::{KvOp, Kv, KvStore}` is an autosave [`Store`] over a
  small key-value driver (`Put`/`Get`/`Delete`/`List`) — index records under `index/<key>`, data under `data/<key>`,
  heartbeats under `beat/<app>:<session>` as JSON — so the host adapts its existing store (the desktop's locked folder,
  browser storage on the web) to `KvOp`; a new autosave test (17 pass). `cargo check -p cc-ui-egui --lib` clean. Open:
  the host's Kv adapter (desktop folder / web) and wiring the document into TakeoffCraft.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave store driver

- **Autosave store driver trait (FP14.takeoffcraft.149).** `autosave::Store` is `app-autosave.js`'s storage-adapter
  surface — `put_index`, `put_data`, `get_data`, `del`, `index`, `put_beat`, `beats`, `del_beat` — implemented by
  `MemoryStore` so a desktop folder or web IndexedDB driver can plug in; a new autosave test (16 pass).
  `cargo check -p cc-ui-egui --lib` clean. Open: a concrete desktop/web driver and the document wired into
  TakeoffCraft.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: follow journal

- **Follow journal (FP14.takeoffcraft.148).** `journal::FollowJournal` is `followJournal(get)`: it carries the three
  calls Autosave makes (epoch/base/delta) on to the journal of the document open now (the app holds that journal and
  hands it in; the app replaces it when another file opens). A new journal test (5 pass).
  `cargo check -p cc-ui-egui --lib` clean. Open: the async storage drivers.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: document close and rename

- **Autosave document close and rename (FP14.takeoffcraft.147).** `autosave::DocState` gains `name`/`rename` and
  `close` (clean, then closed: the generation moves so a write in flight cannot bring the copy back, and a closed doc
  takes no more changes); a new autosave test (15 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the autosave
  document (timers/store, model change hooks) wired into TakeoffCraft.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: journal base choice

- **Journal base-or-delta choice (FP14.takeoffcraft.146).** `autosave::{JOURNAL_RATIO, JOURNAL_MIN, JOURNAL_MAX_SEGS,
  journal_full, journal_epoch_changed}` are `writeJournal`'s decision: a new base on the first write, another epoch
  (another document or a new baseline), 400 deltas, or deltas over max(256 KB, half the base); and the second look
  after a delta. A new autosave test (14 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the autosave document
  (timers/store) wired into TakeoffCraft.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave PDF hooks

- **TakeoffCraft autosave PDF hooks (FP14.takeoffcraft.145).** `autosave::{AUTOSAVE_PDF_MAX, takeoff_meta,
  takeoff_extras}` are `takeoffcraft.js`'s `objectJournal` `meta`/`extras` closures: the meta lists the document name,
  every PDF's file name and how many PDFs the copy keeps (all while their total is within 64 MiB, else none); the
  extras set `x:pdf:<i>` (the bytes, or None over the cap) and `x:name:<i>` per file and clear existing extra keys
  whose index is past the file count. A new autosave test (13 pass). `cargo check -p cc-ui-egui --lib` clean. Open:
  wiring the autosave document (model change hooks, IndexedDB/Web Locks driver) into TakeoffCraft.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: journal hooks

- **Journal documents set their hooks (FP14.takeoffcraft.144).** `ChunkJournal` and `ObjectJournal` gain
  `set_view`/`set_revive`: the document's `spec.view`/`spec.revive` hooks reach the history a journal holds (a cache
  the view leaves out is not a chunk and its edits make no delta; a revive hook runs when undo puts a value back); a
  new journal test (4 pass). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: history view/revive hooks

- **ChunkHistory view/revive hooks (FP14.takeoffcraft.143).** `ChunkHistory` holds the caller's `view`/`revive` hooks
  (None by default) and passes them to `chunks` in `reset` (split), `diff` (serialize_keys/each_chunk) and `swap`
  (apply, so undo/redo/rollback put values back through `revive`); a new history test (3 pass) shows the view keeping
  a cache out of the chunks and undo reviving the elements. `cargo check -p cc-ui-egui --lib` clean. Open: the journal
  documents setting their hooks.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: chunks view/revive hooks

- **Chunks `view`/`revive` hooks (FP14.takeoffcraft.142).** `cc_takeoff::chunks::Hooks` carries `chunks.js`'s caller
  hooks: `view` decides what of the state is cut (`each_chunk_with`, `split_with`, `serialize_keys_with`) and `revive`
  is a value after a chunk is parsed back into the state (`apply_with`: a `k:` chunk and every element of an array, the
  ones the state already held too); without hooks the state is cut as it is. A new chunks test (3 pass).
  `cargo check -p cc-ui-egui --lib` clean. Open: threading the hooks through `ChunkHistory` and the journal.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: presence overlay state

- **Presence overlay state (FP14.takeoffcraft.141).** `live_presence::presence_others` is `others()` (the read,
  checked presence of the other people with their view body, this window and gone/removed/left peers left out), and
  `OverlayState` is the overlay's `shown`/`camShown` frame state: per person the pointer eased toward the newest point
  (tau 70) and, when both views are 3D, the eased camera eye/target; a person with no pointer or another space drops
  out of the state. A new live_presence test (9 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the overlay's
  arrow/label/camera drawing in the app.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: presence overlay data

- **Presence overlay data (FP14.takeoffcraft.140).** `live_presence::presence_overlay` is `others()` plus the `frame()`
  math of `live-presence.js`: for each other person on this space the cleaned name, colour, command, label
  (`name — cmd`), the projected selection boxes that fit the view (under 4× the view each way) and the projected
  pointer (None when off the view by more than 20 px); the people on another space in `away`; this window and
  gone/removed/left peers left out. A new live_presence test (8 pass). `cargo check -p cc-ui-egui --lib` clean. Open:
  the overlays' easing/arrow/label/camera drawing in the app.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: chunk journal

- **Chunk journal holder (FP14.takeoffcraft.139).** `cc_takeoff::journal::ChunkJournal` holds `chunkJournal`'s history,
  meta and `prepare` hook: `kind`, `epoch`, `base` (prepare then every chunk), `delta` (prepare then what changed) and
  `commit_base`/`commit_delta` for a write that reached storage; a new journal test (3 pass).
  `cargo check -p cc-ui-egui --lib` clean. Open: `followJournal` and the async storage drivers.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: class room helpers

- **Class room pure helpers (FP14.takeoffcraft.138).** `cc_takeoff::live_classroom` holds `live-classroom.js`'s limits
  (`CLASS_VERSION`, the thumbnail/snapshot/edit limits), the wire envelope (`wire_op`, `is_cls_op`), the host's check
  (`check_wire_ops`: malformed room/direction/kind/`b`, more than 8 ops, or a piece over 900 KiB), and `ago_parts`;
  a new live_classroom test pinned to the JS module under node. `cargo check -p cc-ui-egui --lib` clean. Open: the
  crypto (pair keys, seal/open), the teacher's store and the class room UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: workspace adapter tables

- **Workspace adapter tables (FP14.takeoffcraft.137).** `cc_takeoff::workspace_takeoff` holds
  `workspace-takeoffcraft.js`'s pure tables — `MAP` (well-known actions → commands, `map_action`), `TOOLBOX` (the ORS4
  groups, `toolbox_group`), `MORE_OF` (`more_of`), `TOOL_CMD` (`tool_command`) — and `view_kind` (a CAD sheet's view is
  a drawing with its bounding-box icon, a PDF sheet a sheet); a new workspace_takeoff test passes.
  `cargo check -p cc-ui-egui --lib` clean. Open: the adapter's engine/registry mount and widgets.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: people list rows

- **People list rows (FP14.takeoffcraft.136).** `live_presence::person_rows` is `live-follow.js`'s `row()` data: the
  ordered people with their cleaned name (empty when none was given), colour, me/host flags, the cleaned command and
  space key from presence, and the edits this window saw from them (count, and the `ago_key` of the last one when
  `at` is there); a new live_presence test (7 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the people-list
  widgets and the presence overlay draw.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: people list order

- **People list order (FP14.takeoffcraft.135).** `live_presence::people_order` is `live-follow.js`'s `people()`: this
  window first, the host next, then by colour number, with gone/removed/left peers left out and this window added when
  the client has not listed it; a new live_presence test (6 pass). `cargo check -p cc-ui-egui --lib` clean. Open: the
  people-list and presence overlay UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: fit-width key

- **`w` fit-width (FP14.takeoffcraft.134).** `PdfView::fit_width` is `view.fit('width')` (viewer.js): the page across
  the view with 16 px padding at the sides and the top, the height left to scroll, and the `w` key in Takeoff mode
  calls it; `cargo check -p cc-ui-egui --lib` clean. Open: the room/path/calibrate/check tool keys.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: fit, zoom and 3D keys

- **Fit, zoom and 3D keys (FP14.takeoffcraft.133).** `keys_ui::plain_key` now also maps `3` to the 3D check view, and
  the sheet view takes `f` (fit the page), `+`/`=` (zoom in), `-` (zoom out about the view's centre) and `3` (toggle
  the 3D view) in Takeoff mode, as `keys-ui.js` does; the keys_ui test passes. `cargo check -p cc-ui-egui --lib`
  clean. Open: `w` fit-width and the room/path/calibrate/check tool keys.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: tool key shortcuts

- **Tool key shortcuts (FP14.takeoffcraft.132).** `cc_takeoff::keys_ui` is `keys-ui.js`'s pure key maps (`tool_key`
  v/l/a/o/b/p/x/c/s/k/d, `starts_type_in`, `plain_key` r/e/f/w/+/-), and the sheet view now takes the single-key tool
  shortcuts in Takeoff mode: v select, l linear, a area, o circle, x cut-out, c count, s auto count (no modifier, not
  typing, no open type-in); a new keys_ui test passes. `cargo check -p cc-ui-egui --lib` clean. Open: the remaining
  keys (room/path/calibrate/check tools, f/w/+/-/3, Alt guards) as those tools land.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: recovery dialog state

- **Autosave recovery dialog state (FP14.takeoffcraft.131).** `autosave::Recovery` is `offer`/`recoverDialog`'s state:
  the orphan copies offered, `recover`/`discard`/`discard_all`/`later`, the closing rule when no rows are left and the
  `{ recovered, discarded, kept }` result; a new autosave test (12 pass). `cargo check -p cc-ui-egui --lib` clean. Open:
  the recovery dialog's widgets and the IndexedDB/Web Locks page driver.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: picked geometry highlight

- **Picked geometry highlight (FP14.takeoffcraft.130).** The sheet view draws the geometry under the "Pick lines"
  pointer (2 px, dimmed) and the picked objects (3 px, a light 18 % fill on a closed convex outline, the active item's
  colour) as `cad-geom-ui.js`'s `drawCadGeom` does, with the holes stroked too; `cargo check -p cc-ui-egui --lib`
  clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: quantities picker

- **Quantities file picker (FP14.takeoffcraft.129).** `takeoff.quantities pick` opens the host file picker for a
  `cadcraft-quantities` JSON; the chosen file goes through `PdfView::takeoff_quantities_import`
  (`read_quantities` → `import_quantities`, one undo step, `fixedqty::import_message`'s status line). Also records that
  the bid panel's CAD sheets work implicitly: its `send` maps every open file to `SheetsFile::pdf` and an opened
  drawing's bytes are its vector PDF. `cargo check -p cc-ui-egui --lib` clean. Open: the worksheet schedules UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: Pick lines

- **Pick lines (FP14.takeoffcraft.128).** `cc_takeoff::cad_ui::GeomTool` is the `cad-geom-ui.js` state (the sheet's
  geometry via `cadgeom::collect_geometry`, cached by sheet and layer panel; `click` picks/unpicks by `hit_test`, a
  window by `in_window`; `kind_of` the active item; `marks`/`totals`; `add_marks` one undo step on the sheet's key);
  the "Pick lines" toolbar button sets the `cadgeom` tool (needs a drawing, a scale and a linear/area item), clicks and
  drag windows pick objects, Enter adds, Esc clears, and the Takeoff panel shows the geometry bar (hint, selected
  total, skipped/approximate notes, Add/Clear). A fifth cad_ui test passes with the cadgeom fixture.
  `cargo check -p cc-ui-egui --lib` clean. Open: the canvas highlight of picked geometry.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: live camera helpers

- **Live camera helpers (FP14.takeoffcraft.127).** `cc_takeoff::live_presence` gains `camera_mark` (where someone's
  camera shows: `at`/`dir`/`line`, left out in another space, behind the camera, off the view or on this window's own
  eye), the `threeView` math (`mat4_mul`, `three_to_screen`, `three_to_model` over column-major 4×4 matrices) and
  the "Show cameras" switch (`cameras_on`/`cameras_setting`); a camera test pinned to the JS module under node (5
  live_presence tests pass). `cargo check -p cc-ui-egui --lib` clean. Open: the presence overlay/people-list UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: drawing layers and inside counts

- **Drawing layers panel and inside counts (FP14.takeoffcraft.126).** The Count dialog's shape "inside blocks" now
  filters to what the sheet shows (`count_shapes_with` with the sheet's visible refs, as `cadcount-ui.js`'s accept);
  `cad_ui` gains the layer panel helpers (`layer_names`, `layer_counts`, `file_hidden`, `file_state`, `has_override`,
  `set_layer_override`), the Takeoff panel shows the drawing's Layers section (`layers-ui.js`: Show all, back to the
  file's layers, per-layer states and counts), and `takeoff.cad layer:<name>:on|off|reset` / `layers:reset` /
  `PdfView::set_cad_layer` redraw the vector PDF with the new overrides while keeping the file's hash (so marks keep
  their sheets); four cad_ui tests pass. `cargo check -p cc-ui-egui --lib` clean. Open: the CAD geometry pick tool.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: Count from the drawing

- **Count from the drawing (FP14.takeoffcraft.125).** `PdfFile::cad` keeps the DWG / DXF set of a drawing opened as
  sheets (its `hash` set to the vector PDF's hash so planned marks key the takeoff's sheets);
  `cc_takeoff::cad_ui::CountDialog` is `cadcount-ui.js`'s state (block / layer+type / text counts over the sheet or
  the drawing, the catalog, hidden layers, the new item's name, the mark plan); `Takeoff::add_counted` adds a count
  item and its marks in one undo step; `takeoffcad.rs` is the dialog (`takeoff.cad open|close|tab|scope|block|text|
  target`, the "Count blocks" toolbar button). Three cad_ui tests pass; `cargo check -p cc-ui-egui --lib` clean. Open:
  the CAD geometry pick tool and the layers panel.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: Quantities table

- **Quantities table (FP14.takeoffcraft.124).** The Takeoff panel's Quantities section now has the `qty-ui.js` modes
  By item / By sheet / By area: By item lays out the estimate through `estimate_layout`, By sheet lays out
  `sheet_breakdown` through `sheet_layout` (headings, group/subtotal/total lines in bold, the note under the table),
  By area is the existing `by_area` table; `qty_mode` holds the chosen mode; `cargo check -p cc-ui-egui --lib` clean.
  Open: the custom schedules (worksheets) UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: journal adapters

- **Journal adapters (FP14.takeoffcraft.123).** `journal::chunk_journal_base` / `chunk_journal_delta` add
  `chunkJournal`'s `prepare` hook before the write, and `journal::ObjectJournal` is `objectJournal`: an object built on
  demand, synced against its identity (a new identity resets the baseline and its epoch) and its extras hook before
  each base/delta; a new journal test (2 journal tests pass). Open: `followJournal` and the async storage drivers.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: quantities file import

- **Quantities file opened in TakeoffCraft (FP14.takeoffcraft.122).** A `cadcraft-quantities` JSON opened with a Takeoff
  plan set joins it through `read_quantities` → `import_quantities` (one undo step), and
  `fixedqty::import_message` is `importQuantityFile`'s status line (added/updated/unchanged, the changed units with
  quoted names, the skipped entries); three fixedqty tests pass. `cargo check -p cc-ui-egui --lib` clean. Open: a
  dedicated picker button/modal (the app's Open is the picker).

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: drawings open as sheets

- **Drawings open as sheets in TakeoffCraft (FP14.takeoffcraft.121).** `PdfView::open_cad_file` opens a DWG / DXF with
  a Takeoff plan set (`open_file` in takeoff mode): `cadset::open_cad_default` reads the model, `cad_sheets_pdf` draws
  its Model and layout sheets as a vector PDF that joins the plan set as a file named by the drawing, the takeoff
  records the CAD file's size and the sheets' labels (`cadpdf::cad_sheet_labels`) become their titles. Marks, the
  marked PDF export and `packageSheetsPdf` then run on that vector PDF like any plan set; two cadpdf tests pass.
  `cargo check -p cc-ui-egui --lib` clean. Open: the CAD count/geom/layers panels and the pick tool UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: Tags toolbar button

- **Tags toolbar button (FP14.takeoffcraft.120).** The Takeoff toolbar has the `eg915.tool` Tags button (icon `tag`,
  the tooltip from `eg915.tool.title`) and clicking it opens the Tag schedule dialog; `cargo check -p cc-ui-egui --lib`
  clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: sheet bar size label

- **Sheet bar size label (FP14.takeoffcraft.119).** `pagesize::size_label` is the JS sheet bar's
  `sizeNameOrient(z) + ' · ' + sizeText(z)` and the Takeoff panel now shows it for the open sheet (with the nearest
  named size in the tooltip of a custom size), using `size_name`/`size_name_orient`; a fifth pagesize test passes.
  `cargo check -p cc-ui-egui --lib` clean. Open: report page-size columns (the workbook Page sizes sheet is in).

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: live presence helpers

- **Live presence helpers (FP14.takeoffcraft.118).** `cc_takeoff::live_presence` is `live-presence.js`'s pure part:
  `person_colour`, `clean_name`, `presence_body`/`read_presence` (the `{sp, cur, sel, cmd}` body checked and rounded),
  `cap_boxes`, `points_box`, `box_rect` and `ease`, with the people colours and size limits; 4 tests pinned to the JS
  module run under node. `cargo check -p cc-ui-egui --lib` clean. Open: `cameraMark`/`threeView`, the camera switch
  and the overlay/follow UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave records

- **Autosave records, load and discard (FP14.takeoffcraft.117).** The memory store gains `records`, `load_record` and
  `discard` (the JS `records()`, `load(rec)`, `discard(rec)`): an app's plain copies and its journals (`<app>~j`), a
  copy's public record with its data and a journal's segments (stopping at a missing change), and removing a copy's
  index, changes and base/parts; a new test (11 autosave tests pass). `cargo check -p cc-ui-egui --lib` clean. Open:
  IndexedDB/Web Locks/timers and the recovery dialog.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: live follow view helpers

- **Live follow view helpers (FP14.takeoffcraft.116).** `cc_takeoff::live_follow` is `live-follow.js`'s pure part:
  `view_body` (a checked, rounded 2D/3D view), `fit_units` (someone's 2D view fitted to a window), `same_2d`/`same_3d`
  (the checks that stop following when the person moves their own view) and `ago_key` (the "Edited …" words), with
  `VIEW_EVERY`/`LIST_EVERY`; 3 tests pinned to the JS module run under node. `cargo check -p cc-ui-egui --lib` clean.
  Open: the people list/follow UI and live-presence/live-classroom.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave big records

- **Autosave big-record storage (FP14.takeoffcraft.115).** `data_key`/`seg_key`/`part_key` and the memory store's
  `put_big`/`get_big`/`del_big`/`del_record` port `putBig`, `getBig`, `delBig`, `delRecord` and `delRecordData` of
  `app-autosave.js`: a big journal base/change is split at 64 MiB into ~48 MiB parts under `<key>~p<i>` with a marker
  at the key, read back and reassembled (a missing part means gone), and a deleted journal record removes its index
  entry, its changes (with the two spare segments) and its base; two new tests (10 pass). `cargo check -p cc-ui-egui
  --lib` clean. Open: IndexedDB/Web Locks/timers and the recovery dialog.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: bids on drawings

- **Bid package sheets from a drawing (FP14.takeoffcraft.114).** `packageSheetsPdf`'s CAD branch: `SheetsFile::cad` carries
  the open drawing set, `package_sheets_pdf` draws the marked sheets with `cad_sheets_pdf`, remaps the state onto those
  pages and marks them with `pdf_with_marks` before merging; a new test draws a package's one K-101 page and both Model
  and K-101 pages and checks the page counts and sizes (`tests/bidsheets.rs`, 2 pass). `cargo check -p cc-ui-egui --lib`
  clean. Open: the bid panel passing CAD files.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: tag schedule dialog

- **Tag schedule dialog (FP14.takeoffcraft.113).** `takeofftagqty.rs` is `tagqty-ui.js`: pick a BimCraft tag-schedule
  CSV, choose the name and quantity columns, unit and multiplier (starting from `tagqty::guess`), preview the
  quantities and add them as typed quantities through `fixedqty::import_quantities` (one undo step);
  `takeoff.tagqty open|close` opens it and the host file picker feeds it. `cc_takeoff::tagqty::Picker` holds the read
  file and the pick (`load`/`preview`/`clear`); two new tests in `tests/tagqty.rs` (4 pass). `cargo check -p cc-ui-egui
  --lib` clean. Open: the Tags toolbar button.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: CAD sheets PDF

- **CAD sheets PDF and state remap (FP14.takeoffcraft.112).** `cc_io_takeoff::cadpdf::cad_sheets_pdf` draws a drawing's
  sheets as a vector PDF from the compiled batches (paths, fills with the pattern alpha, paper/model line weights,
  layer-panel overrides, viewport clips and frozen layers, Helvetica text with the JS's WinAnsi fallback), and
  `remap_state` moves the takeoff's sheets, marks and notes onto the drawn pages; two tests (`tests/cadpdf.rs`) pin the
  page sizes, the searchable text and the layer override, and the remapped state. `cargo check -p cc-ui-egui --lib`
  clean. Open: the CAD export/UI caller and `packageSheetsPdf`'s CAD branch.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave apply interval

- **Autosave apply interval (FP14.takeoffcraft.111).** `autosave::apply_interval` implements `applySetting()`'s pure part
  (valid setting replaces delay/maxWait, otherwise the defaults; changed flag); an eighth test passes (8 tests).

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: learn repeat command

- **Learn repeat command (FP14.takeoffcraft.110).** `takeoff.learn repeat:<id>:<key,key,...>` reads the learned pattern's
  wire clip and calls `learn_apply::repeat_on_sheets` (one undo step, counts the repeat used); `cargo check -p
  cc-ui-egui --lib` clean. Open: the Learn dialog/editor and the repeat picker.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: learn commands

- **Learn commands (FP14.takeoffcraft.109).** `takeoff.learn list|set:<id>|asm:<id>|forget:<kind>:<id>|clear` exposes the
  learned sets/assemblies through `learn_apply` and `change_learn` (one undo step each); `cargo check -p cc-ui-egui
  --lib` clean. Open: the Learn dialog/editor and repeat/pattern commands.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave document state

- **Autosave document timing state (FP14.takeoffcraft.108).** `autosave::DocState` ports an `AutosaveDoc`'s pure timing
  fields (`changed`, `wait`, `saved`, `clean` with generations/closed); a seventh test passes (7 tests). Open: the
  store/timer/journal writes.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave save wait

- **Autosave save wait (FP14.takeoffcraft.107).** `autosave::save_wait` implements the `changed()`/`retime()` wait
  (`max(0, min(delay, firstDirty + maxWait - now))`); a sixth test passes (6 tests). Open: timers/stores/dialog.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: page-size name labels

- **Page-size name labels (FP14.takeoffcraft.106).** `pagesize::size_name` and `size_name_orient` port `sizeName` /
  `sizeNameOrient` (`psize.named`) for the Properties/Pages labels; a fifth pagesize test passes (5 tests).

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: Page sizes rows wired into the workbook

- **Page sizes workbook rows (FP14.takeoffcraft.105).** `TakeoffMode::page_size_rows` builds the rows from the open
  pages' `page_info` (view box, user unit, sheet title/file/page) and the XLSX export now calls
  `export::estimate_xlsx_with_page_sizes`; `cargo check -p cc-ui-egui --lib` clean. Open: Properties/Pages labels.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: workbook Page sizes sheet

- **Workbook Page sizes sheet (FP14.takeoffcraft.104).** `export::page_sizes_sheet` and
  `estimate_sheets_with_page_sizes` add the `x.sheet.sizes` sheet (headers `x.size.*`, odd rows marked with
  `x.size.odd.yes`, freeze 1) when page-size rows are passed, like `pageSizesSheet`; an export test passes. Open:
  the UI/export caller passing the rows and the Properties/Pages labels.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: page-size rows

- **Page-size rows (FP14.takeoffcraft.103).** `pagesize::SizeSheet` / `page_size_rows` build the workbook's "Page sizes"
  rows (title, file, page, size name, mm/in text, orientation, rounded mm and the odd-group flag, linked by key); a
  fourth pagesize test passes (4 tests). Open: the export sheet wiring and the Properties/Pages labels.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: journal meta beside the copy

- **Journal meta shape (FP14.takeoffcraft.102).** `journal::base`/`delta` now return `meta` beside `data` (as
  `journal.js`'s base()/delta() do) instead of nesting it inside the chunk copy; `tests/journal.rs` asserts the new
  shape and still passes.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave live sessions

- **Autosave live sessions (FP14.takeoffcraft.101).** `autosave::live_sessions` implements the heartbeat branch of
  `liveSessions` (this session plus beats fresher than `stale`); a fifth test passes (5 tests). Open: the Web Locks
  branch, IndexedDB adapter, timers and recovery dialog.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: in-memory autosave store

- **In-memory autosave store (FP14.takeoffcraft.100).** `autosave::MemoryStore` ports `memoryStore()`'s index/data/heartbeat
  maps (`put_index`/`put_data`/`get_data`/`del`/`index`/`put_beat`/`beats`/`del_beat`); a fourth test passes (4 tests).
  Open: the IndexedDB adapter, timers and recovery dialog.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave orphan selection

- **Autosave orphan selection (FP14.takeoffcraft.99).** `autosave::orphans` filters records of dead sessions, sorts
  newest first and splits them into keep/drop by `keepDays` and `keepPerApp` (the pure part of `orphans()`); a third
  test passes (3 tests). Open: the IndexedDB access and recovery dialog.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave split/public record

- **Autosave splitData/publicRec (FP14.takeoffcraft.98).** `autosave.rs` ports `split_data` (journal `chunks`/`set`
  shapes split at PART_BYTES with the `__parts`/`__field` marker) and `public_rec` (journal `~j` app suffix stripped,
  meta present/absent); a second test passes (2 tests). Open: IndexedDB/locks/timer and the dialog.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: autosave helpers

- **Autosave interval/size helpers (FP14.takeoffcraft.97).** `autosave.rs` ports `clamp_seconds`, `read_interval`
  (settings `asDelay`/`asMax`), `rec_key`, `new_id_from` and `size_of` from `app-autosave.js`; a test passes. Open:
  IndexedDB stores, Web Locks and the page timer.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: split-view geometry

- **Split-view geometry (FP14.takeoffcraft.96).** `viewports.rs` ports the 2×2 pane size/boxes with the 4 px gap,
  `PRESET` seed views (fit + three close-ups) and `Split` layout/active/saved state from
  `viewports-takeoffcraft.js`; a geometry test passes. Open: the stage canvases, active-pane moving and painting.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: text imports

- **Text imports (FP14.takeoffcraft.95).** `takeoff.quantities`, `takeoff.tagqty`, `takeoff.supply` and `takeoff.carbon`
  accept `text:...` as well as `import:PATH`, so modal/pasted input reaches the same read/import paths (the command names
  the source as "text"; supply/carbon use the JSON reader for text). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: carbon item links

- **Carbon item selection links (FP14.takeoffcraft.94).** Each counted carbon line has a Select button; choosing it sets the
  current takeoff item and closes the dialog, like carbon-ui's `setActive(itemId)`. `cargo check -p cc-ui-egui --lib`
  clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: carbon factor picker and export

- **Carbon factor picker/export (FP14.takeoffcraft.93).** The Carbon dialog has Import factor file (host picker →
  `takeoff_carbon_import`, JSON/CSV overlay) and Export factors (`carbon-factors.json` via `table_of`/`table_json`);
  the summary uses the existing `eg14.summary` words and the lead text uses `eg14.lead.text`. `cargo check -p
  cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: supply file picker

- **Supply file picker (FP14.takeoffcraft.92).** The Supply dialog's "Add supplier file" button asks the host picker; the
  chosen CSV is parsed with `read_supply_csv`, joined with `add_source`, stored through `set_supply` and reported
  (kept/dropped/matched). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: supply order CSV

- **Supply order list CSV (FP14.takeoffcraft.91).** `takeoffsupply::order_csv` builds the BOM/CRLF CSV of the short rows
  (item, need, stock, short, unit, supplier, lead, price) with the `eg51.col.*` headers; the dialog's "Order list"
  button and `takeoff.supply order-csv` write `supply-order.csv` to the outbox. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: supply panel

- **Supply dialog (FP14.takeoffcraft.90).** `takeoffsupply.rs` shows the supplier sources (rows/date), the lead-day limit
  and the short/late/fine/unmatched summary from `supply::check`; `takeoff.supply open|close` opens/closes it;
  `TakeoffMode.supply` holds the dialog state. `cargo check -p cc-ui-egui --lib` clean. Open: supplier file picker
  button and order-list CSV UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: supply state and commands

- **Supply state, import and check commands (FP14.takeoffcraft.89).** `read_project`/`project_json` keep the optional
  `supply` member through `supply::read_supply`/`write_supply`; `Takeoff::set_supply` replaces/clears it in one undo
  step. `takeoff.supply import:PATH` reads a supplier CSV through the host, joins it with `add_source` and reports
  kept/dropped/matched; `check` reports short/late/unknown/unit/unmatched; `clear` drops the record. Test
  `carbon_state` gained the supply round-trip (3 tests pass); `cargo check -p cc-ui-egui --lib` clean. Open: the Supply
  panel and order-list CSV UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: follow-the-star temperature mode

- **Follow-the-star temp mode (FP14.takeoffcraft.88).** `takeoff.temp follow` makes bare item temperatures use the
  temperature unit's star (`degf` if starred, else `degc`); `tempShow` accepts `follow`; `TakeoffMode::temp_bare`
  implements the rule. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: temperature display mode

- **Temperature display mode (FP14.takeoffcraft.87).** `TakeoffMode.temp_mode` (degc | degf) drives the bare value used
  by `item_field("temp")`; `takeoff.temp degc|degf` sets it; `UiApp.tk_temp` persists it as `takeoffcraft.tempShow`
  (only when non-default) and seeds open takeoffs. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: review bar includes unseen marks

- **Review bar / next flag (FP14.takeoffcraft.86).** `next_flag` and `flag_count` now include marks nobody has seen yet
  (unless the takeoff is a read-only handover), and `next_flag` marks the shown mark seen via `Takeoff::mark_seen`,
  matching compare-ui's `toCheck`/`nextFlag`. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: review-seen model

- **Review-seen model and commands (FP14.takeoffcraft.85).** `Takeoff::mark_seen`/`is_seen` store the FNV print of a
  mark's figures under `reviewed` (no undo step; read-only under a handover; a changed mark is unseen again);
  `takeoff.review` adds `seen:<mark id>` and `counts` (marks/seen/no-rate/empty pages). Test `carbon_state` gained the
  review case (2 tests pass); UI check clean. Open: wiring the review bar into the comparison panel.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: temperature field

- **Temperature helpers and item field (FP14.takeoffcraft.84).** `units::parse_temp`/`format_temp` use
  `unittable::parse_to`/`format` for °C/°F/K/°R (bare °C, `temp.err.*`, one-decimal formats); `item_field("temp")`
  stores `tempK`; `temp.*`/`item.f.temp`/`undo.item.temp` EN/ES keys added. `item_note` tests 3 pass; UI check clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: item quantity/area/note fields

- **Typed item fields (FP14.takeoffcraft.83).** `TakeoffMode::item_field` now handles `qty`/`given` (0..=1e12, comma
  removal, `item.qty.err`), `area` (bid-area id checked with `err.area.none`) and `note` (trimmed to 400 chars); the
  `item.*`/`undo.item.*`/`area.none` EN/ES keys were added. `cargo check -p cc-ui-egui --lib` clean. Open: the temp
  field UI and remaining typed-quantity dialogs.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: unit preferences persistence

- **Unit preferences between runs (FP14.takeoffcraft.82).** `UiApp.tk_units` keeps `cc_takeoff::unitprefs::UnitPrefs`
  in `takeoffcraft.units` of the settings JSON (`tk_prefs_json`/`load_settings`) and seeds open takeoffs in
  `seed_tk_snap`, syncing the open takeoff back each frame; existing settings tests still pass shape-wise (the key is
  only present when non-default). `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: shared length-unit marks

- **Shared length marks in typed lengths (FP14.takeoffcraft.81).** `parse_one_length` now falls back to
  `unittable::parse_to(raw, "length", "ft")` for alphabetic units, so `3 yd`, `1.5 km`, `2 ch`, `10 US ft` and the
  table's other length marks parse like the JS `parseOne`; the `item_note` test covers yd and km (2 tests pass).

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: carbon state tests

- **Carbon state and preset tests (FP14.takeoffcraft.80).** `tests/carbon_state.rs` checks `set_carbon`/project
  round-trip/clearing and the presence of the Metric 1:75/1:150 presets (32 total); 1 test passes.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: carbon factor import/export

- **Carbon factor table import/export (FP14.takeoffcraft.79).** `takeoff.carbon import:PATH` reads a JSON or CSV factor
  file through the host (`carbon_factors::read_table_json`/`read_table_csv`), overlays the rows by id up to
  `LIMIT_ROWS`, reports imported/skipped counts and stores them via `set_carbon`; `takeoff.carbon table` writes
  `carbon-factors.csv` to the outbox. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: carbon panel

- **Carbon dialog (FP14.takeoffcraft.78).** `takeoffcarbon.rs` renders the embodied-carbon total, counted lines with a
  per-line factor picker, left-out lines with reasons, the A4/A5 module switches and CSV/price-table exports;
  `takeoff.carbon` adds `open`/`close`/`module:<a4|a5>:on|off`/`pick:<item>:<rowId|none>` and the panel requests
  exports through the PdfView outbox; the `eg14.*`/`eg17.*`/`eg51.*` EN/ES keys were added. `cargo check -p
  cc-ui-egui --lib` clean. Open: factor-table import UI and item-selection links.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: carbon state and exports

- **Carbon choices in the project and export commands (FP14.takeoffcraft.77).** `read_project`/`project_json` keep the
  optional `carbon` member through `carbon::read_carbon`/`write_carbon`; `Takeoff::set_carbon` replaces/clears it in one
  undo step. `takeoff.carbon` adds `set:<JSON>`, `clear`, `csv` (carbonCsv to outbox) and `price-csv`
  (priceRows/priceTableCsv); `cargo check -p cc-ui-egui --lib` clean. Open: the carbon panel UI.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: unit settings dialog and 1:75/1:150 presets

- **Settings › Units and scale presets (FP14.takeoffcraft.76).** `takeoffunits.rs` adds the per-kind unit lists,
  switches, stars and Reset over `cc_takeoff::unitprefs`/`unittable` with `takeoff.units` commands; `TakeoffMode` keeps
  `unit_prefs`/`units_open`. `units::PRESETS` gains the Metric 1:75 and 1:150 presets (32 total). `shell.units.*`
  EN/ES keys added. `cargo check -p cc-ui-egui --lib` clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: quantities and tag-schedule imports

- **Quantities and tag-schedule import commands (FP14.takeoffcraft.75).** `takeoff.quantities import:PATH` reads a
  `cadcraft-quantities` JSON file through the host and `takeoff.tagqty import:PATH` reads a tag-schedule CSV through
  `tagqty::read_schedule/guess/build` + `fixedqty::read_quantities`; both import into the open takeoff in one undo step
  and report added/updated/unchanged. `cargo check -p cc-ui-egui --lib` clean. Open: the picker/modal UI and
  fixed-qty schedule panel.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: typed-length arithmetic

- **Length arithmetic in the typed boxes (FP14.takeoffcraft.74).** `units::parse_length` now calls `lencalc::calc`
  when `has_arithmetic` sees operators/functions (`4+7/16`, `12'6" + 3/4"`, `(24'-0")/3`, `2*450mm`), with the first
  length as atom, the default unit as the plain factor, and the `calc.err.*` messages; single lengths keep the fast
  path. `calc.err.*`/`len.err.*` EN/ES keys added; test `tests/item_note.rs` now covers the formulas, division and
  area refusals.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: sign-off and hand-over UI

- **Sign-off UI and commands (FP14.takeoffcraft.70).** `takeoffsignoff.rs`: the no-rate count, signed line, Clear / Hand
  over / Copy for Sheets buttons, the Sign off dialog (name, role), `takeoff.signoff` (`open`, `close`,
  `sign:<by>|<role>`, `clear`, `handover`, `workingcopy`, `tsv`); `model::Takeoff::sign_off/clear_signoff/
  handover_json/make_working_copy`; EN/ES sign-off, hand-over and sheets keys added. `cargo check -p cc-ui-egui --lib`
  clean.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: estimate sign-off engine

- **Sign-off and hand-over engine (FP14.takeoffcraft.69).** `signoff.rs` is the shared `tables/signoff.js` port
  (fingerprint, make/clean sign-off, holds) with ISO date parsing/normalising; `estimate_signoff.rs` adds
  `estimate_lines`, `missing_rates`, `sign_off`, `signoff_holds`, `mark_sig`, `review_counts`, `handover_json`,
  `clean_handover`; `model::estimate` now sets `noRate` through `flag_no_rate` (a priced component/condition prices its
  item) and carries the count in `noRate`. Test `tests/estimate_signoff.rs` passes. Open: the sign-off panel/commands.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: arc methods UI

- **Arc ten-method UI (FP14.takeoffcraft.73).** The shared `cc_markup::arcs_lib` (copied from MarkupCraft) and
  `studio/ui-egui/src/markuparc.rs`'s `tkarc` support `takeofftools.rs`'s arc methods (3P/SCE/SCA/SCL/SEA/SED/SER/CSE/
  CSA/CSL), typed angle/length/radius/direction, prompts, preview and `takeoff.arc method:M`; the EN/ES arc keys came
  with it. `cargo check -p cc-ui-egui --lib` clean. Open: using the methods in every tool's click path beyond the
  shared state machine and the UI box.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: model panel UI, quantity-change PDF, bids UI, count-all run

- **Model takeoff panel and 3D view (FP14.takeoffcraft.61).** `studio/ui-egui/src/takeoffmodel.rs` and `takeoff.model.*`
  commands: open/sample/close, units/By/filter/pick/select/part, 3D preview, Fit/Reset, CSV/Openings, Add to the takeoff;
  tests cover the sample house and the path service.
- **Quantity-change PDF and project record (FP14.takeoffcraft.62–.63).** `cc_io_takeoff::qchanges_pdf::changes_pdf`
  (Letter landscape revision report with repeated header, truncation and footers; 2 tests) and the `qchg` record in
  project read/write plus `carry_marks_qchg` (K.11); 3 qchanges tests.
- **Bids UI (FP14.takeoffcraft.64–.65).** `cc_takeoff::bids_ui` state/send/get-prices flow with a stub transport and
  `studio/ui-egui/src/takeoffbids.rs` (Bid packages/leveling window, Send for bids dialog, `takeoff.bids` commands);
  UI check clean (fixing the `t` shadowing and dialog borrow).
- **Count-everything run (FP14.takeoffcraft.71) and item note/temperature (FP14.takeoffcraft.72).** `countall::run_count_all`
  + `blank` with callback bundle and a driver test; `normal_item` keeps `tempK` (0 < K < 1e4) and `note` (400 chars),
  the estimate row carries `note`, and item update clears them; test `tests/item_note.rs`.
- **Open:** TakeoffCraft arc ten-method UI wiring, sign-off/missing-rates, workspace/viewports/shell UI, USD/live, cadpdf,
  and the remaining UI/command wiring listed in docs/gaps.md.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: shared shell, bundles, xlsx, learned prices, help, match/legend

- FP14.takeoffcraft.53–.57: the shared shell's host-free models in `cc-takeoff` — chunked undo history and journals
  (`chunks.rs`, `history.rs`, `journal.rs`, `ids.rs`), the IFC journal (`ifc_journal.rs`, `cc_io_ifc` recovery) and the
  project undo reporter (`undo_report.rs`), My objects folders/keep-store/panel model (`myobj_folders.rs`,
  `myobj_client.rs`), lasso selection (`lasso_core.rs`), wheel/trackpad detection (`wheel_pad.rs`), input mouse profile
  (`input_mouse.rs`), and project bundles (`bundle_plan.rs`, `bundle_read.rs`, `bundle_standards.rs`, `bundle_zip.rs`;
  `miniz_oxide`).
- FP14.takeoffcraft.58–.60 (bundle port folded into .57): `xlsx_read.rs` (the XLSX reader over zips, shared strings,
  inline/numeric/boolean values and the caps; 4 node-oracle tests) and `learn_apply.rs` (repeat_plan, repeat_on_sheets,
  pattern_clip, apply_set/apply_assembly; clock/random injected; 3 node-oracle tests).
- FP14.takeoffcraft.66: the 29 missing English 0.14.0 help topics are in `studio/ui-egui/help/takeoffcraft/` and
  `help_files.rs` (70 topics). FP14.takeoffcraft.67–.68: the remaining `match.js` image parts (`matchbox.rs`: Raster,
  to_ink, crop, rot90, rotate, ANY_ANGLES, blur, trim, template_problem, integrals, ncc_peaks, find_symbol, Hit,
  refine-angle logic) and `legend.js` image parts (`legend.rs`: strip_rules, read_legend, ink_bands, likeness_raster,
  distinct_turns, search_sheet); node-oracle tests in `tests/matchimg.rs` and `tests/legendimg.rs`.
- Open: the UI/command wiring for the shell modules (workspace/viewports/mount/pointer/settings), runCountAll's async
  driver, the review/learn UI and estimate sign-off.

## 2026-12-17 — TakeoffCraft 0.14.0 forward-port: CAD takeoff and model panel/view math

- **`cc_takeoff::cadgeom`** (`cadgeom.js`): collect_geometry / collect_geometry_limits, hit_test, in_window,
  marks_for, totals — lines/arcs/circles/bulged polylines with exact areas, ellipse/spline/edge-hatch approximations,
  -Z extrusion mirror, layout viewports with frozen layers/clipping and each model object once. 3 node-oracle tests.
- **`cc_takeoff::cadmarks`** (`cadmarks.js`): vp_matrix, place_ref, plan_marks/plan_marks_with_key (sheet vs drawing
  scope, model through viewports, paper on its layout, used-once marks, stacked/unplaced). 3 tests.
- **`cc_takeoff::cadcount`** (`cadcount.js`): drawing_units, shape_point, read_text, Index/index_drawing (INSERT/MINSERT,
  dynamic blocks, xrefs, spaces, caps), walk_inside, count_blocks/count_shapes/count_texts, catalog, hidden_layers,
  nearest_ref. 4 tests (72 refs, 25 block/10 shape/17 text queries, hostile models).
- **`cc_takeoff::cadset`** (`cadset.js` pure part): sniff/Readers/DefaultReaders, open_cad with refusals, build_set
  sheets/scales/notes/warnings/layers, with_xrefs/match_xrefs, place_ref/sheet_refs/to_drawing, cad_linework.
  2 tests. `cc-takeoff` now depends on `cc-io-dwg`; `cc_io_dwg::compile::spline_points` is public.
- **`cc_takeoff::model_panel`** (`modeltakeoff/panel.js`): PanelState defaults/regroup/shown, file/add_file over
  MAX_ITEMS, hue/color_of/css, paint colors/hidden/lit, picked_part cycling, selection/focus ids, CSV names/texts,
  render_view in the JS t-call order. 6 tests. `cc_takeoff::model_view` (`modeltakeoff/view3d.js`): vec/matrix
  look_at/perspective/mul, camera/home/eye, ray_at, pick_at via model_pick, orbit/pan/zoom, fit/reset/focus,
  view_projection, drawn/summary. 4 tests.
- Open: cadpdf.js (cadSheetsPdf/remapState), the CAD/geom/layers panels and app file-open wiring, the pick tool UI, the
  egui wiring for the model panel/3D view.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: model read

- **`cc_takeoff::model_read`** (`modeltakeoff/read.js`): `read_model` and `read_model_with_ops` over the shared
  `cc-io-ifc` reader — project/application, storeys and the element → storey map, project unit scales, types and
  `typeFromNames`, property/quantity sets (stated quantities, BodySource/ProfileSource box flag, door/window Width and
  Height), `materialsOf`, the shape loop with the origin matrix and Y-up metre transform, `Measure` per element, f32
  mesh chunks with the triangle budget, box fallbacks/capped, spaces and the JS-shaped model JSON; the workspace
  manifold engine cuts openings (`booleans: true`), `NoSolidOps` runs the JS without-boolean path. `cc-takeoff` now
  depends on `cc-io-ifc`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/model_read_model.rs` — 4 tests pinned against the JS module run under
  node on `assets/samples/bimcraft-house.ifc` (full model, meshes, the 100-triangle budget, manifold openings). The
  full cc-takeoff suite passes (46 test binaries, 0 failed).

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: model read helpers

- **`cc_takeoff::model_read`** (pure helpers of `modeltakeoff/read.js`): MESH_BUDGET, box_mesh, linear_class.
- **Tests**: `apps/takeoffcraft/takeoff/tests/model_read.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes (45 test binaries).

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: model read direction

- Docs only: the model takeoff read path (`modeltakeoff/read.js`) will use the shared Rust IFC reader `lib/io-ifc`
  (cc_io_ifc) rather than porting WebIFC (plan row K.8, gaps note).

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: model rows

- **`cc_takeoff::model_rows`** (`modeltakeoff/rows.js`, 0.11 MT.1/MT.4): groupRows (six grouping modes, layered rows),
  sizeText, groupLabel/rowLabel, quantityItems, quantitiesFile, rowsCsv, openingsSchedule, openingsCsv, compare.
- **Tests**: `apps/takeoffcraft/takeoff/tests/model_rows.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes (44 test binaries).

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: model measure

- **`cc_takeoff::model_measure`** (`modeltakeoff/measure.js`, 0.11 MT.1): WELD, Measure add/done, measure_mesh (weld/closed
  test, surface/volume/open, plan/slope/side/sideExact, run/thick/height/long, Jacobi long axis).
- **Tests**: `apps/takeoffcraft/takeoff/tests/model_measure.rs` — 1 test pinned against the JS module run under node. The
  full cc-takeoff suite passes (43 test binaries).

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: model picking

- **`cc_takeoff::model_pick`** (`modeltakeoff/pick.js`, 0.11 MT.3): ray_box, ray_triangle, pick_element.
- **Tests**: `apps/takeoffcraft/takeoff/tests/model_pick.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes (42 test binaries).

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the learn store completed

- **`cc_takeoff::learn`** (second half of `learn.js`, K.3): learn_symbol, symbol_used, save_set, save_repeat, forget,
  forget_all, merge_learn, read_learn, write_learn and the id minting.
- **Tests**: `apps/takeoffcraft/takeoff/tests/learn2.rs` — 1 test pinned against the JS module run under node
  (Math.random stubbed). The full cc-takeoff suite passes (41 test binaries).

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the learn store (first half)

- **`cc_takeoff::learn`** (`learn.js`, K.3), the deterministic half: to_base64/from_base64, pack_template/unpack_template,
  template_ncc, set_item, set_plan, job_key, used_assemblies, with_job, rank_assemblies, learned_rows, asm_id,
  search_scales, repeat_used, empty_learn, learned_count.
- **Tests**: `apps/takeoffcraft/takeoff/tests/learn.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes (40 test binaries; the doc-test step hit a host rustdoc SIGSEGV, not a failure).

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: finishes

- **`cc_takeoff::finishes`** (`quantities/finishes.js`, 0.10 BK.29/BK.39/BK.47): cleanFinishes/cleanCoat, fewestCans,
  offcutPool, tileCount, tilesToOrder, surfaceOf, roomFinishes, sumMaterials, sumPaint.
- **Tests**: `apps/takeoffcraft/takeoff/tests/finishes.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes (40 test binaries).

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: measurement methods engine

- **`cc_takeoff::methods`** (`quantities/methods.js`, BK.42): `clean_method`, `read_method_file`, `builtin_methods`,
  `default_method`, `find_method`, `is_default`, `method_rule`, `method_masonry`, `reveals_of`, `TEXT`,
  `method_line`/`method_rule_text`/`method_masonry_text`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/methods.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: measurement-method packs (data)

- **`cc_takeoff::method_packs`** (`quantities/method-packs.js`): the five method packs verbatim (`method_packs.json`),
  `packs()` and `pack_ids()`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/method_packs.rs` — 1 test pinned against the JS module run under node. The
  full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the measuring rules

- **`cc_takeoff::rules`** (`quantities/rules.js`, BK.11/BK.84): the stated rules, `rule_text`, `measure`, `wall_side`,
  `deducts`, `outline_area`, `finish_faces`, `add_measures`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/rules.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: curtains and blinds

- **`cc_takeoff::curtains`** (`quantities/curtains.js`, 0.13 MW.54): `clean_curtain_settings`, `clean_curtains`, `choice_for`,
  `group_rods`, `curtain_for`, `blind_for`, `curtain_rows`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/curtains.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: wallpaper rolls

- **`cc_takeoff::rolls`** (`quantities/rolls.js`, 0.13 MW.53): `clean_rolls`, `strips_for` (the wall walk, zones, doors and
  windows, the straight/half-drop phase) and `cut_plan` (full strips, short pieces, marks, roll_short).
- **Tests**: `apps/takeoffcraft/takeoff/tests/rolls.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: wall junctions

- **`cc_takeoff::junctions`** (`quantities/junctions.js`, BK.42): `junction_cuts` (corners/tees/crossings, face and
  overlap lengths and areas, the ends list) and `cut_for`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/junctions.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: door and window casings

- **`cc_takeoff::casings`** (`quantities/casings.js`, 0.14 MW.220): `clean_casings`, `stock_pieces`, `casings_of` (sides by
  outside wall, mitred cuts, jamb extensions, stock pieces).
- **Tests**: `apps/takeoffcraft/takeoff/tests/casings.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the typed data of a takeoff type

- **`cc_takeoff::typedata`** (`quantities/typedata.js`): the basis lists and labels, `clean_type_data` (unit, mortar,
  rate with the error codes), `rate_quantity` for every basis, `money`, `rate_amount`, `unit_text`/`mortar_text`/
  `rate_text`/`amount_text`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/typedata.rs` — 1 test pinned against the JS module run under node. The
  full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: masonry quantities

- **`cc_takeoff::masonry`** (`quantities/masonry.js`): `masonry_leaves`, `units_per_area`, `widths_across`,
  `masonry_of` (bricks/blocks and mortar from the unit size and joint: per-leaf units and mortar, waste from the type
  or the method, the extra and allowance, the order rounding), PER_M2/PER_FT2.
- **Tests**: `apps/takeoffcraft/takeoff/tests/masonry.rs` — 1 test pinned against the JS module run under node. The full
  cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: counting everything (the pure parts)

- **`cc_takeoff::matchbox`** (`match.js` pure): `iou`, `suppress`, `work_scale`.
- **`cc_takeoff::legend`** (`legend.js` pure): `group_labels`, `likeness`, `keep_best`, `tally`, `render_scales`,
  `run_scale`.
- **`cc_takeoff::countall`** (`countall.js` pure): `decide`, `without`, `plan_items`, `sheet_links`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/countall.rs` — 1 test pinned against the JS modules run under node. The
  full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: unit table and unit preferences

- **`cc_takeoff::unittable`** (the shared `unit-table.js`, 0.7 UNITS): the 69 units, the conversions, the unit
  parsing and formatting, the unit of a mark, the InsUnits codes.
- **`cc_takeoff::unitprefs`** (the shared `unit-prefs.js`): UnitPrefs from_stored/stored, units_on, is_on, star_of,
  set_on, set_star, reset, choices, default_unit.
- **Tests**: `tests/unittable.rs` (2), `tests/unittable_parse.rs` (2), `tests/unitprefs.rs` (1). The full cc-takeoff
  suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: formula columns for the table engine

- **`cc_takeoff::tables_formula`** (`tables/formula.js`, 0.10): `clean_formulas`, `names_of`, `check_formula`,
  `with_formulas` (the unit powers, the formula functions, bool words, bad-formula words and errors, the appended
  totals) and `describe_error`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/tables_formula.rs` — 1 test pinned against the JS module run under node.
  The full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the worksheet engine

- **`cc_takeoff::worksheet`** (`worksheet.js`, the whole engine): the formula language (parse_expr, eval_expr, the
  AST), clean_worksheet, run_worksheet (filter, group, sort, totals, subtotals, error cells), fields_of, to_csv,
  to_xlsx_sheet and table_layout (paper mm), with the JS toFixed rule for a column's decimals.
- **Tests**: `apps/takeoffcraft/takeoff/tests/worksheet.rs` — 1 test pinned against the JS module run under node.
  The full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the sheets PDF of a bid package

- **`cc_io_takeoff::bidsheets`** (`bidsend.js` `packageSheetsPdf`): `package_sheets_pdf` (the sheets holding the
  package's marks, redrawn with them via pdfmarks, merged into one PDF; None without marks), `merge_pages` (the picked
  pages of each source copied into a new PDF — references remapped, streams kept, a new Pages node) and `SheetsFile`.
- **Tests**: `apps/takeoffcraft/io-takeoff/tests/bidsheets.rs` — 1 test (1/2 pages, None, CAD skipped). The full
  cc-takeoff and cc-io-takeoff suites pass.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the request line under a bid package

- **`cc_takeoff::bidsend::request_text`** (`bidsend.js` `requestText`): the request line with the due/opens times
  formatted in the locale's medium date and short time (en-US, es-MX) on the app's zone, the plural words from the
  catalog, and `locale_datetime` / `iso_ms`; `cc-takeoff` now depends on `cc-clock` for the zone.
- **Tests**: `apps/takeoffcraft/takeoff/tests/bidsend_request.rs` — 1 test pinned against the JS module run under node.
  The full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the desktop bid transport

- **`cc_live::bids::BidsHttp`**: `BidsClient`'s `BidsTransport` over `cc_live::http` — the host/port and the shell's
  token, Content-Type and body per call, the status and JSON back, I/O failures as `Failed` (→ `offline`). `cc_live`
  now depends on `cc-takeoff` for the trait.
- **Tests**: `studio/live/tests/bids_http.rs` — a `BidsClient` over the transport against a loopback stub server.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the bid client and the desktop HTTP transport

- **`cc_takeoff::bidsend`** (`bidsend.js` `BidsClient`): the `BidsTransport` trait, BidRequest/BidResponse/CallBody,
  OutBody, BidsError (code, status, message, errors, retryAfter; CONNECT_AGAIN) and the eight client methods over it.
- **`cc_live::http`** (serenity's desktop network stack): a small HTTP/1.1 client on std::net — GET/POST, Bearer, JSON,
  Content-Length and chunked bodies, a bounded head and body, timeouts.
- **Tests**: `apps/takeoffcraft/takeoff/tests/bidsend_client.rs` (pinned to the JS module under node) and
  `studio/live/tests/http.rs` (a loopback stub server). Full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the office layout of the estimate

- **`cc_takeoff::tables`** (the one layout engine, `tables/table.js`): the clean layout/standard, with_standard,
  apply_layout (grouping, subtotals, totals, title vars), figure_ids, the matrix/CSV/TSV, the sheet and the elements
  sheet.
- **`cc_takeoff::defaults`** (`defaults-hook.js`, the Default Policies hook): the provider trait, set_defaults,
  has_defaults, policy, policy_source and schedule_standard (the four all.schedule.* policies).
- **`cc_takeoff::estimate_layout`** (`estimate-layout.js`): estimate_table, sheet_table, lay_out (the plan, the sums,
  the heading mode), estimate_layout, sheet_layout and layout_answer.
- **Tests**: `apps/takeoffcraft/takeoff/tests/estimate_layout.rs` — 1 test pinned against the JS module run under node.
  The full cc-takeoff suite passes.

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

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the worksheet formula language

- **`cc_markup::worksheet`** (`worksheet.js`, the formula language — 0.8 LA.8): the tokenizer, `parse_expr`, the AST
  (`ast_to_value`) and `eval_expr` — the operators, fields by name or in brackets, the 16 functions, the #ERR/#DIV/0
  code strings and the parse error messages.
- **Tests**: `apps/markupcraft/markup/tests/worksheet.rs` — 1 test pinned against the JS module run under node (11
  ASTs, 24 evaluations, 6 parse errors). The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the shared workbook writer

- **`cc_markup::xlsx`** (`tables/xlsx.js`, 0.10 BK.39): the workbook writer is now the shared one — 12 styles
  (typed/typedHead), the currency money formats, quotePrefix for formula-looking text, filter autoFilter + defined
  names, calcPr only with formulas, creator/currency/created/stamp options (`write_xlsx_shared`), the 1980-01-01 zip
  date when no stamp is given.
- **Tests**: `apps/markupcraft/markup/tests/xlsx_shared.rs` — 1 test pinned to the JS module's exact bytes (compress
  off, TZ=UTC). The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the one table layout engine

- **`cc_markup::tables`** (`tables/table.js`, 0.10 BK.149/BK.142/BK.39/BK.61): `clean_layout`, `clean_standard`,
  `with_standard`, `heading_case`, `fill_title`, `apply_layout` (columns, grouping with the order rank and natural sort,
  group/subtotal/total lines, the summed kinds, the title vars), `figure_ids`, `to_matrix`, `to_csv`, `to_tsv`,
  `to_sheet` and `elements_sheet`.
- **Tests**: `apps/markupcraft/markup/tests/tables.rs` — 1 test pinned against the JS module run under node on a grouped
  table with subtotals and a grand total. The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: session-tag ids

- **`cc_markup::ids`** (`history/ids.js`, 0.11 DC.27): `id_number`, `max_of`, `tag_of`, `random_tag`, `open_block`,
  `next_number`, `take_number`, `saved_counter`, `drop_blocks`/`block_of_key`, `id_numbers` and `narrow_ids` (the old
  version save: renumbered big ids, references rewritten, the floor and the limit error).
- **Tests**: `apps/markupcraft/markup/tests/ids.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the chunk journal

- **`cc_markup::journal`** (`history/journal.js`, the pure side — 0.10 PERF.24): `base` (the base copy: kind "chunks",
  v 1, chunk pairs, bytes, rev), `delta` (kind "chunks-delta", set/del, bytes, None when clean), `commit_base` /
  `commit_delta`, `fold_chunks`, `recover_extras` and `recover_state`.
- **Tests**: `apps/markupcraft/markup/tests/journal.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: amend, open steps and capture

- **`cc_markup::history`** further (`history/history.js`): `amend` (an edit on top of the newest step: one step still),
  `begin`/`sync` (an open step for a drag, filled by what changed, closed by `close`), `capture`/`restore` (the change
  record for an app that keeps its own stacks).
- **Tests**: `apps/markupcraft/markup/tests/history.rs` — now 2 tests (the second: amend, begin/sync, capture/restore).
  The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the chunked undo history

- **`cc_markup::history::ChunkHistory`** (`history/history.js`, 0.10 PERF.21/24): reset, epoch/bytes/can_undo/can_redo/
  chunk_count, diff (with the keys hint), commit (a step of before/after chunk strings, the missed-hint verify, the
  trims), undo/redo (only the changed chunks put back), rollback, set_extra/extra_keys, take_all/commit_all and
  take_dirty/commit_dirty.
- **Tests**: `apps/markupcraft/markup/tests/history.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: applying changed chunks to the state

- **`cc_markup::chunks::apply`** (`history/chunks.js` `apply`): the changed chunks merged into the state in place — `k:`
  values replaced, `o:`/`e:` edits collected per array, a deleted `k:` removed unless an `o:` chunk remains, each
  edited array rebuilt from its `o:` order keeping unchanged elements and taking new ones from `all`, and the `#keys`
  order restored at the end.
- **Tests**: `apps/markupcraft/markup/tests/chunks.rs` — now 2 tests (the second: the set/del of a real change and the
  applied state). The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the chunked history document

- **`cc_markup::chunks`** (`history/chunks.js`, 0.10 PERF.21/24): `each_chunk` / `split` (the `#keys` order, the `k:`
  whole values, and the `o:` + `e:` chunks of a by-id array), `serialize_keys` (the named chunks only, None when not in
  the state now), `join` (back to the state in `#keys` order) and `chunk_bytes`.
- **Tests**: `apps/markupcraft/markup/tests/chunks.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: expanding bundles into the files an app takes

- **`cc_markup::bundle_plan::expand_bundles`** (`bundle/plan.js` `expandBundles`): a list of files in which each
  `.ccbundle` / `ccbundle.zip` is replaced by the files the app takes (the taken kinds filtered to `prefer`, deduped
  by role+name keeping the earlier preferred kind, capped by `limit`), each with its bytes, sanitized name and mime;
  plain files pass through; notes `failed` (with the code), `empty`, `bundle` (n).
- **Tests**: `apps/markupcraft/markup/tests/expand_bundles.rs` — 1 test pinned against the JS module run under node.
  The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: opening a bundle

- **`cc_takeoff`-free `cc_markup::bundle_read::open_bundle`** (`bundle/read.js` `openBundle`): the zip index, the manifest
  read and cleaned (refusals: nomanifest, json, format, version, depth, model), the model file required in the zip
  (`nomodel` with the entry), the `missing` list (view files, layout pdf/dwg) and the skipped entries; returns the
  opened bundle with its index.
- **Tests**: `apps/markupcraft/markup/tests/open_bundle.rs` — 1 test pinned against zips the JS module opened under
  node. The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the bundle zip index

- **`cc_markup::bundle_zip::ZipIndex`** (`bundle/read.js` `ZipIndex`, 0.6 DF.12 / 0.8 BIM-BUNDLE-OPEN): the central
  directory read from the end (notzip/zip64/toomany/broken checks, entries with flags/method/csize/usize/lho, directory
  names skipped, unsafe names to the skipped list), `has`, `names`, `size` and `read` (missing, encrypted, toolarge,
  the local header check, stored and deflate-raw entries, the wrong method, a length mismatch).
- **Tests**: `apps/markupcraft/markup/tests/bundle_zip.rs` — 1 test pinned against zips the JS module read under node
  (stored + deflate, the skipped unsafe name, notzip, encrypted, unknown method, missing/toolarge). The full cc-markup
  suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the bundle manifest cleaner

- **`cc_markup::bundle_read`** further (`bundle/read.js` `readManifest`, 0.6 DF.12 / 0.8 BIM-BUNDLE-OPEN): the checker with
  its notes (str/num/bool/oneOf/color/path/arr/strs/size/obj), `read_manifest` and `read_manifest_text` — the refusals
  (json, format, version, depth, model), the cleaned manifest (generator, project, model, stories, views, layouts with
  their drawings, masters, numbering, properties, classifications, the standards and their lists, notes) and the cross
  references (unknown story, layer combination, drawing view) with the `_i` markers dropped.
- **Tests**: `apps/markupcraft/markup/tests/manifest.rs` — 2 tests pinned against the JS module run under node on a rich
  manifest (the exact cleaned result with 18 notes; the six refusals). The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the bundle reader helpers

- **`cc_markup::bundle_read`** (`bundle/read.js`, the pure helpers — 0.6 DF.12 / 0.8 BIM-BUNDLE-OPEN):
  `archicad_signature` (the eight signature bytes), `archicad_verdict` ("project" / "renamed" / none), `safe_entry_name`
  (the zip entry name rules) and `is_bundle`; the bundle format and version constants.
- **Tests**: `apps/markupcraft/markup/tests/bundle_read.rs` — 1 test pinned against the JS module run under node. The
  full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: what each app takes from a project bundle

- **`cc_markup::bundle_plan`** (`bundle/plan.js`, 0.8 BIM-BUNDLE-OPEN): `takes` (the app → kinds table), `files_in`
  (the model file first, each layout's pdf/dwg the index has, each view by extension, duplicates once) and `takes_for`
  (the files of the taken kinds plus the standards flag).
- **Tests**: `apps/markupcraft/markup/tests/bundle_plan.rs` — 1 test pinned against the JS module run under node. The
  full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the bundle standards

- **`cc_markup::bundle_standards`** (`bundle/standards.js`, 0.8 DF.12b): `standards_summary`, `layers_for` (with a layer
  combination applied, an unknown one noted), `line_types_for` (dash patterns with alternating signs, the symbol and
  wrong-pattern notes) and `pen_sets_for` (index 1–255, #rrggbb, 0–5 mm).
- **Tests**: `apps/markupcraft/markup/tests/bundle_standards.rs` — 1 test pinned against the JS module run under node.
  The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the table sign-off

- **`cc_markup::signoff`** (`tables/signoff.js`, 0.10 BK.62): `fingerprint` (two FNV-1a hashes of the signed lines as
  text), `make_signoff` (the `cc-signoff` record with the who/when/total, currency, lines, missing and print; the
  name/when/total refusals), `clean_signoff` (an untrusted file checked and rebuilt) and `holds` (the print still
  matches the figures).
- **Tests**: `apps/markupcraft/markup/tests/signoff.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the report's markdown blocks

- **`cc_markup::md_blocks`** (`report/md-blocks.js`): `inline` (bold, italic with the underscore word rule, code, the `\`
  escapes), `plain_text` and `parse_markdown` (paragraphs, headings 1–4 with the trailing hashes stripped, horizontal
  rules, pipe tables with separator row and l/c/r alignment, ul/ol lists with continuation lines, quotes).
- **Tests**: `apps/markupcraft/markup/tests/md_blocks.rs` — 2 tests pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the shared ui-util text helpers

- **`cc_markup::uiutil`** (`ui-util-core.js`, 0.11 PERF.74, the pure part): `bytes`, `locale_number` (en-US grouping,
  at most 3 decimals) and `fmt` (a coordinate or length: 4 decimals, no trailing zeros; empty when not finite).
- **Tests**: `apps/markupcraft/markup/tests/uiutil.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the unit preferences

- **`cc_markup::unitprefs`** (`unit-prefs.js`, 0.7 UNITS): `UnitPrefs` with the `cc-units` stored text (`from_stored` /
  `stored`), `units_on` / `is_on` / `star_of`, `set_on` (turning the starred unit off un-stars it), `set_star`,
  `reset` (one kind or all), `choices` (on + offer + keep, table order; the offer's first when nothing fits) and
  `default_unit` (the star when offered else the fallback).
- **Tests**: `apps/markupcraft/markup/tests/unitprefs.rs` — 1 test pinned against the JS module run under node (the
  default list, on/off, the star rules, the choices, the reset, the stored text and the damaged-stored case). The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the unit table's parse and format

- **`cc_markup::unittable`** (0.7 UNITS, the parse/format half): `read_number`, `parse` (the sign, the cleaned text, the
  bare-number rule, feet-and-inches, dms, percent, H:V, V:H, rise:run and ratio forms, the marks, the negative °C/°F
  handling; `{ok, value, unit, amount, per}` or `{ok:false, code}`), `parse_to` and `format` (ft-in to 1/den, dms, hv,
  rise:run, decimals, trim, mark).
- **Tests**: `apps/markupcraft/markup/tests/unittable_parse.rs` — 2 tests pinned against the JS module run under node
  (39 parse cases, parseTo, readNumber, 19 formats). The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the shared unit table (the data, the conversions, the marks)

- **`cc_markup::unittable`** (`unit-table.js`, 0.7 UNITS, the core): the 69 units in list order (embedded from the JS
  table's data), `unit`, `units_of`, `factor`, `exact`, `convert` (slopes through the grade, temperature shortcuts),
  `to_base`/`from_base`, `angle_to_slope`/`slope_to_angle`, `unit_of_mark` (exact first, then a single case-folded
  match, case-sensitive units exact only), `unit_name`, `by_insunits`/`insunits_of`.
- **Tests**: `apps/markupcraft/markup/tests/unittable.rs` — 2 tests pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the picture arithmetic and selectable page text

- **`cc_markup::picture`** (`picture.js`, MW.526): `picture_options` (the picture size/margin checks and the redline
  flag), `picture_region` (the markup's box grown by the margin, clamped to the page, the scale and pixel size) and
  `region_fractions` (the region as 0–1 from the lower-left corner).
- **`cc_markup::textselect`** (`textselect.js`, 0.7.1 71.10): `words_of` (the non-space runs of a textsearch index with
  their boxes), `word_at`, `between`, `in_box` and `selection_text` (reading order, a newline where the page had one).
- **Tests**: `apps/markupcraft/markup/tests/picture_select.rs` — 2 tests pinned against the JS modules run under node.
  The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the project-level undo reporter

- **`cc_markup::undo_report`** (`apps/markupcraft/markup/src/undo_report.rs`, MarkupCraft 0.14.0's `undo-report.js`, 0.8
  round 4, EG.77): `UndoReporter` with `step_done` (s-id per step, `edit.done` post with step/label/depth/kind "do"),
  `undone`/`redone` (ids synced to the depth, the top id posted with kind undo/redo) and `on_message` (undo.probe →
  depth/step/label; undo.run → ok after the one undo when the stack is exactly as the step left it, else "moved" /
  "failed"; other messages None). The depth, post, undo and label callbacks are injected.
- **Tests**: `apps/markupcraft/markup/tests/undo_report.rs` — 2 tests of the id sequence, the posts, the probe, the run,
  the app's own undo/redo and the moved/failed cases. The full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the shared vector and plane-geometry helpers

- **`cc_markup::geomvec` + `cc_markup::geom2d`** (`geom-vec.js` 0.11 and `geom2d.js` 0.10, PERF.74): the 3D/2D vector
  one-liners (dot/sub/add/cross/len/dist/scale/lerp/unit, the zero-vector rules), the affine matrix product, and the
  plane helpers (even-odd point-in-polygon / point-in-ring with the half-open edge answers, shoelace signed/ring area).
- **Tests**: `apps/markupcraft/markup/tests/geom_helpers.rs` — 2 tests pinned against the JS modules run under node. The
  full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the shared text helpers

- **`cc_markup::util`** (`apps/markupcraft/markup/src/util.rs`, MarkupCraft 0.14.0's `util.js`, the pure part — 0.11
  PERF.74): `esc` (HTML text/attributes, apostrophe as `&#39;`, null/missing empty), `esc_xml` (XML/SVG, no apostrophe,
  String(v) semantics), `esc_xml_clean` (C0 controls XML refuses dropped, tab/LF/CR kept) and `csv_cell` (RFC 4180, the
  `=`/`+`/`-`/`@`/tab/CR formula guard, quotes doubled).
- **Tests**: `apps/markupcraft/markup/tests/util.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: HAZOP marks

- **`cc_markup::hazop`** (`apps/markupcraft/markup/src/hazop.rs`, MarkupCraft 0.14.0's `hazop-marks.js`, 0.8 CH.14):
  `markers_from_json` (the CadCraft P&ID add-on's `cadcraft-hazop-markers` v1 file: nodes with a valid box and a name,
  their equipment and line lists, the sheet, the bad count) and `hazop_markers` (one Open rectangle field per node on
  the printed sheet: mm × 72/25.4 × scale from the view's lower left, clamped; outside nodes counted; the text with the
  node, equipment and lines, the HAZOP subject, the page's words overridable).
- **Tests**: `apps/markupcraft/markup/tests/hazop.rs` — 1 test pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: redline to revision

- **`cc_markup::redline`** (`apps/markupcraft/markup/src/redline.rs`, MarkupCraft 0.14.0's `redline.js`, 0.8 EG.19):
  `build_redline` (the `*.redline.json` package: one item per markup with its sheet, frac and pt boxes/points, kind,
  text/comment/label/author/date, non-status replies and the task summary; the sheets used with size and mmPerPt),
  `redline_file_name`, `clean_answers` (the `*.redline-answers.json` file as stored) and `apply_answers` (status
  Accepted/Rejected/Completed, the drafter's reply and note, an open task closed by the person unless rejected; one undo
  step; applied/unknown/skipped).
- **Tests**: `apps/markupcraft/markup/tests/redline.rs` — 2 tests pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the drawing changes list

- **`cc_markup::changes`** (`apps/markupcraft/markup/src/changes.rs`, MarkupCraft 0.14.0's `changes.js`, 0.8 EG.65):
  `where_on`, `size_words` (paper inches and calibrated mm/m), `diff_text` (words on one revision and not the other),
  `describe_changes` (per sheet: the clustered areas of removed/added lines with their kind, where, box, size, removed/
  added lengths and the markups and tasks near them; words added/removed with their where; the added/removed/unchanged
  sheets; totals; the plain lines), plus `changes_lines`, `changes_text` and `changes_csv_rows`.
- **Tests**: `apps/markupcraft/markup/tests/changes.rs` — 2 tests pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: review links (the pack, the plan, the client's comments)

- **`cc_markup::review_link`** (`apps/markupcraft/markup/src/review_link.rs`, MarkupCraft 0.14.0's `review-link.js`, 0.10
  BK.177 — the pure part): `build_pack` (the issue words and the sheet list: a sheet needs a name and a 64-hex
  lowercase SHA-256), `plan_sheets` (keep / skipped by type, size over 3 MB or count over 20) and `comment_notes`
  (the client's comments as Open note fields down the left margin, the sheet by name without extension else the first,
  `rv-` ids, existing ids skipped, the created time from the comment's ms or the clock).
- **Tests**: `apps/markupcraft/markup/tests/review_link.rs` — 2 tests pinned against the JS module run under node. The
  full cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: voice notes and decisions

- **`cc_markup::voice`** (`apps/markupcraft/markup/src/voice.rs`, MarkupCraft 0.14.0's `voice.js`, 0.8 EG.66):
  `base_mime`, `clean_voice` (base64-only recording, 700,000 chars, dur up to 120 s, by/at), `clean_decision`
  (Decided/Superseded, supersededBy), `recording_budget` (120 s), `voice_from_bytes`, `pinned`, `pin_row` (never the
  audio, transcript null) and `add_decision` (a note with subject Decision and the green colour, one undo step, an
  earlier decision superseded).
- **Tests**: `apps/markupcraft/markup/tests/voice.rs` — 2 tests pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: permit review comments as notes

- **`cc_markup::permit`** (`apps/markupcraft/markup/src/permit.rs`, MarkupCraft 0.14.0's `permit.js`, 0.8 round 3):
  `parse_csv` (RFC 4180, doubled quotes and line breaks inside quotes, the leading-apostrophe formula guard),
  `comments_from_csv` (the permit package's 01-review-comments.csv columns, kind checked, comment required, field
  lengths, `bad` counted) and `permit_notes` (one Open note per comment down the left margin: "Fails: Egress width.
  <comment> (1018.1, needs 36 in, found 30 in, Level 1, Hall)", the fix in the note's comment, the page's words
  overridable).
- **Tests**: `apps/markupcraft/markup/tests/permit.rs` — 2 tests pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: site progress marks

- **`cc_markup::progress`** (`apps/markupcraft/markup/src/progress.rs`, MarkupCraft 0.14.0's `progress-marks.js`, 0.8
  EG.39): `progress_from_json` (the survey rows of CivilCraft's progress file — the array, `{progress}`, or
  `{state:{progress}}` — cleaned field by field, bad rows counted, newest first), `progress_line` (the words of one
  survey with the unit and the translated labels), `progress_notes` (one note field per survey down the left margin,
  subject and Open/Accepted status).
- **Tests**: `apps/markupcraft/markup/tests/progress.rs` — 2 tests pinned against the JS module run under node. The full
  cc-markup suite passes.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the markups sidecar (.markups.json)

- **`cc_markup::sidecar`** (`apps/markupcraft/markup/src/sidecar.rs`, MarkupCraft 0.14.0's `sidecar.js`, 0.8 EG.64):
  `build_sidecar` (each task markup as an entry: id, sheet, kind, text, the task, the rule from the link, the last 200
  replies as history; sorted by id; saved last), `sidecar_text` (1-space JSON, number lists on one line, a nested list
  keeps its outer lines), `read_sidecar` (the refusals: size/json/format/other/version/newer; the rule worked out
  again, bad ids dropped, history through cleanReply, the task through cleanTask), `apply_sidecar` (by markup id:
  added when the markup has no task, the newer side wins by `last_activity`, the thread gains entries by reply id in
  date order, a Done task marks its markup Completed, orphans listed and untouched; one undo step; no markup made or
  moved) and `last_activity`.
- **Tests**: `apps/markupcraft/markup/tests/sidecar.rs` — 2 tests pinned against the JS module run under node. The full
  cc-markup suite passes (52 tests). M.3's engine is complete; the Tasks tab and the task/sidecar commands are open.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: tasks in the store (set, baseline, check, close)

- **`cc_markup::tasks`** further (0.8 EG.64): `set_task` (make a markup a task or patch its title/assignee/due/state/link
  in one undo step; Done writes the closing block and a Completed status reply, going back reopens; nothing in it is
  refused), `clear_task`, `adopt_baselines` (an element link's first state becomes the baseline), `close_changed` (the
  changed tasks closed with a Completed reply and the "Closed because the linked … changed." comment, one undo step),
  `check_tasks` (the current-state callback: region segs, element state, gone, missing), and the rows: `task_row`,
  `filter_tasks`, `task_csv_row`.
- **Tests**: `tests/tasks.rs` — now 4 tests (the store operations and the undo/replies; baselines, the change check and
  closing). The full cc-markup suite passes (50 tests).
- **Open**: `sidecar.js`, the task tools/commands and the Tasks tab.

## 2026-12-15 — MarkupCraft 0.14.0 forward-port: the task model (clean, snapshot, compare)

- **`cc_markup::tasks`** (`apps/markupcraft/markup/src/tasks.rs`, MarkupCraft 0.14.0's `tasks.js`, 0.8 EG.64 — the pure
  part): `clean_assignee`, `clean_element_state`, `clean_link` (region / element), `clean_task`; `clip_segments`,
  `region_snapshot`, `compare_region` (the sheet's lines inside the region diffed with vecdiff, the 2 % / minChange
  guard, the words) and `compare_element` (numbers within the tolerance, volatile keys ignored, the baseline on a first
  report, gone when missing, up to four diffs shown); `is_task`, `is_overdue`, `today`.
- **Tests**: `apps/markupcraft/markup/tests/tasks.rs` — 2 tests pinned against the JS module run under node. The full
  cc-markup suite passes.
- **Open**: the store operations (`setTask`/`clearTask`/`adoptBaselines`/`closeChanged`/`checkTasks`), the task rows
  and filters, the `task` field on the Markup model, and `sidecar.js`.

## 2026-12-14 — MarkupCraft 0.14.0 forward-port: page sizes in the sheet view

- **Properties** (`markupprops.rs`): with nothing selected the sheet's Paper now reads its named size and orientation
  ("A4, portrait", "custom, landscape") and Size reads millimetres and inches; a custom page also says its nearest
  named size and how far off it is. The old inches-only Paper row is gone.
- **Sheets** (`pdfview.rs`): every row of the Sheets list has a size line ("A4 · 210 × 297 mm · portrait"), and the
  header has "By size": the list gathers the sheets under one heading per size, the biggest group first, with the odd
  groups marked. Shared with TakeoffCraft's sheet view (the same `sheets()` draws both).
- **Catalogs**: the 0.14.0 overlays now carry every key MarkupCraft 0.14.0's catalogs add to 0.5's (1,247 English,
  1,198 es-MX), so the page-size words and the later slices' words come from the same files.
- `cargo check -p cc-ui-egui` clean, `cargo xtask assets` clean. Open: the Pages dialog label and the workbook/report
  columns.

## 2026-12-14 — MarkupCraft 0.14.0 forward-port: page sizes and paper names, the model

- **`cc_markup::pagesize`** (`apps/markupcraft/markup/src/pagesize.rs`, MarkupCraft 0.14.0's `pagesize.js`): the named
  paper sizes (ISO 216 A and B, ISO 269 C, ANSI A–E, ARCH A–E; millimetres as the standards print them, inch sheets ×
  25.4 at one decimal), `pt_to_mm`, `page_size` (millimetres and inches, orientation, the nearest named size and its
  distance, `custom`), `size_text` and `group_by_size` (the biggest group first, odd groups marked). The copy is the
  same one TakeoffCraft carries (`lib/pagesize/`); a shared crate can come when TakeoffCraft's copy is ported too.
- **Tests**: `apps/markupcraft/markup/tests/pagesize.rs` — 3 tests (the ISO tables against their definitions, no two
  names within the tolerance, real pages in points, user units, the size text and the groups). Pass.
- **Open**: the interface's parts (Properties › Paper and Size, the Sheets list's size line and By size grouping, the
  Pages dialog label, the workbook's Paper size column and Page sizes worksheet, the report's line).

## 2026-12-14 — MarkupCraft 0.14.0 forward-port: the Field tab

- **The Field tab** (`studio/ui-egui/src/markupfield.rs`, `field-ui.js`): filters (type, status, due date, the open sheet,
  text, Assigned to me), the count line, the list, the detail form (title, text, status, assignee, due, the daily
  log's date, weather and crew), attachments by name, the thread and its reply box, status notes on the thread, teardown
  and remove (one undo step each). Pins are drawn on the sheet as a teardrop with the type's letter (overdue red, done
  green), hit-tested with the Select tool, and placed or moved by the next click (Esc cancels). CSV export of the listed
  records, and Merge of another copy of the set through the host's file picker (the merge's own undo step).
- **`markup.record`** in `pdfcmd.rs`: `add:rfi|submittal|log`, `select:ID`, `title:…`, `text:…`, `assignee:…`,
  `due:…`, `date:…`, `weather:…`, `crew:…`, `status:…`, `reply:…`, `pin:x,y`, `remove`, `export:csv`, `merge:PATH`,
  `close` — the same methods the panel calls. `markup.tab` accepts `field`.
- **Records throughout the PDF view** (`pdfview.rs`): the file's records are loaded into the store on open, saved in
  Info `/MarkupCraftRecords` on save, and not sent over Studio Live (`markuplive.rs` ignores the record op, as live.js's
  `opsOf` does).
- `cargo check -p cc-ui-egui` clean. Open (see `docs/gaps.md`): BCF export of records, the remove confirmation, the
  attachment file picker and the author prompt.

## 2026-12-14 — MarkupCraft 0.14.0 forward-port: field records (model and file)

- **Field records, the model** (`apps/markupcraft/markup/src/records.rs`): ported from MarkupCraft 0.14.0's
  `app/records.js` (0.7 LC.7) — RFIs, submittals and daily logs with their own numbers, status lists, assignees, due
  dates, threads and attachment names; cleaning of untrusted input with the JS's caps and coercions, numbering by
  type, overdue and the log filters, CSV rows and the BCF topic. `model.rs`'s `Store` keeps the records with
  `tx.set_record` as one undo step (`op: 'rec'`), `load_records`, `live_records`, `on_sheet_records`, and
  `drop_sheets` forgets a closed file's records.
- **In the file** (`apps/markupcraft/io-markup`): `/MarkupCraftRecords` in the Info entry — `pack_records` by page
  index on save, `unpack_records` (untrusted, cleaned, capped) on open, and the key removed when a set has none. The
  PDF view loads a file's records into the store on open and writes the open set's records on save.
- **Words** (`assets/lang/markupcraft/0.14.0/en.json` and `es-MX.json`): the 1,247 English and 1,198 Spanish (draft)
  keys MarkupCraft 0.14.0's catalogs (`getcadcraft/markupcraft`, tag `markupcraft-v0.14.0`, Apache-2.0) add to the
  frozen 0.5 ones, keys and texts unchanged, laid over the 0.5 catalogs at run time (`cc_markup::i18n::LATER`,
  `ui_egui::lang::MARKUPCRAFT_0140`). The record slice was the first user; later slices take their words from here.
- **Tests**: `apps/markupcraft/markup/tests/field_records.rs` (6 tests, the non-PDF sections of the JS
  `tests/bin/test-markupcraft-field.mjs`) and `apps/markupcraft/io-markup/tests/field_records.rs` (3 tests, the PDF
  round trip, the cleaned hand-made entry and a merge through two saved files). Both pass.
- **Open** (the plan is [`docs/forward-port-markupcraft-0.14.md`](docs/forward-port-markupcraft-0.14.md)): the Field
  tab and the editing UI (M.2), and the rest of the 0.14.0 delta.
## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the scope, the package body and the invitees

- **`cc_takeoff::bidsend`** (`apps/takeoffcraft/takeoff/src/bidsend.rs`, TakeoffCraft 0.14.0's `bidsend.js`, the pure
  part): `scope_lines` (the package's lines as the site wants them: item id, name, csi, qty to 4 decimals, unit, the
  sheet names — no prices), `package_payload` (the POST body: trimmed title/project/message, pkg, trade fallback,
  takeoff, sender_name, ISO due/opens with an empty opening time and the UTC zone default, the lines) and
  `parse_invitees` (names in angle brackets, quoted names with commas, lines/semicolons/commas as separators, the
  address check, lower-cased dedupe, the bad entries back).
- **Tests**: `tests/bidsend.rs` — 2 tests pinned against the JS module run under node. The full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: packages sent to the site and the prices that come back

- **`cc_takeoff::level`** further (0.7 LC.13 B4 + B6): `clean_requests` (the packages sent to the site, untrusted: uuid,
  pkg, title, ISO at/due/opens, n), `add_request` (one undo step; a repeat by uuid updates it and n only grows) and
  `merge_review` (the review: `waiting` unanswered invitations, sealed stops the merge, declined counted, each bid
  matched by `src.r` added or replaced when its revision grew, the estimator's own edit kept until a new revision,
  `late` kept; one undo step, none when nothing changed).
- **Tests**: `tests/level.rs` — now 4 tests (the fourth: requests, the tampered list, the sealed review, the opened
  merge, the unchanged re-merge, an own edit kept, a new revision, the award moving the estimate, a bad package, a forged
  src). The full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the tag schedule as quantities

- **`cc_takeoff::tagqty`** (`apps/takeoffcraft/takeoff/src/tagqty.rs`, TakeoffCraft 0.14.0's `tagqty.js`, 0.8 SU.915):
  `parse_num` (commas, signs, unit suffixes), `read_schedule` (the CSV header/rows, 100,000-row cap), `guess` (a
  tag/mark/type column for the line, a mostly numeric area/length/volume/qty column for the number, the unit and mm
  multiplier), `build` (distinct names grouped by slug `tags:<slug>`, summed and counted, sorted by qty, 500 cap, the
  `cadcraft-quantities` file with the label prefix and the "N rows" note, skips, errors).
- **Tests**: `tests/tagqty.rs` — 2 tests pinned against the JS module run under node (the numbers/read/guess and the
  built file, round-tripped through `read_quantities`). The full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: the chosen bid in the estimate

- **`cc_takeoff::level::apply_awards`** (`level.js`, 0.7 LC.13 B3): the base bid with the chosen bids — the awarded
  packages' item rows drop their extensions (opening `ownTotal` and `awarded` in their place), the items a bid leaves out
  stay at our own cost, one `subcontract` row per award carries the bid's amount (`subExt`, `total`), and the totals
  (matTotal, labTotal, subTotal, total, errors, incomplete, hours, workerHours, days) are recomputed. Without awards the
  estimate is returned as it is.
- **Tests**: `tests/level.rs` — now 3 tests (the third: the estimate with an awarded bid, a bid leaving paint out, the
  totals). The full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: bid packages, leveling and awards

- **`cc_takeoff::level`** (`apps/takeoffcraft/takeoff/src/level.rs`, TakeoffCraft 0.14.0's `level.js`, 0.6 LC.13):
  `pkg_of`, `clean_bid`/`clean_bids`, `bid_packages` (by CSI division, items with qty/unit/cost and their sheets, sorted
  with the no-CSI package last), `leveling` (plugs for the left-out items at our cost, leveled amount, diff, the low
  bid), `package_csv` (a subcontractor's scope with no prices, guarded cells), `add_bid` / `update_bid` / `remove_bid`
  (one undo step each; the package cannot change; an award on a removed bid goes), `clean_awards` and `set_award`.
- **Tests**: `tests/level.rs` — 2 tests (packages and the scope CSV; bids, leveling, undo, tampered list, awards). The
  full cc-takeoff suite passes.
- **Open**: `apply_awards` (the chosen bid in the estimate), `merge_review`/the requests, the bid panel and commands.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: quantities from another app

- **`cc_takeoff::fixedqty`** (`apps/takeoffcraft/takeoff/src/fixedqty.rs`, TakeoffCraft 0.14.0's `fixedqty.js`, 0.6 TK.5+ /
  0.12 CL): `read_quantities` (the `cadcraft-quantities` file validated: format, version, app, made time, item keys, the
  fixed unit list, qty bounds, whole numbers for `as: count`, duplicates, the skipped count, the 500-item cap),
  `find_imported`, `import_quantities` (ONE undo step: a new key becomes a typed quantity or a count item with `given`,
  each carrying the origin; a known key updates its qty and unit in place and keeps the estimator's name; a count item
  follows the file's name/count; `added`/`updated`/`same`/`unitChanged`/`ids`; nothing new → no undo step) and
  `origin_text` ("From CivilCraft, Flat site (earthwork:cut), 2026-10-18"). `units_for("fixed")` takes the full 0.14
  list (incl. lb, TON, kg, t, ac, ha).
- **Tests**: `tests/fixedqty.rs` — 2 tests pinned against the JS module run under node (the read cases and the import/
  update/re-run/count cases). The full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: given counts and the typed quantity in its bid area

- **`cc_takeoff::model`** further: `quantities` sets `Q.fixed` for a typed quantity — its qty unless the bid area /
  exclude filter leaves it out (the same rule marks follow), and `estimate` / `item_vars_q` use it; a 0.12 count item's
  `given` (whole number 0..1e12, with its cleaned origin) is kept by `normal_item`, added to the count before the marks
  (dropped while an area filter is on), carried on the estimate row as `given`/`origin`, and removed when a type change
  drops it.
- **Tests**: `tests/fixed_items.rs` — now 4 tests (a count with given, the area / exclude filter on typed quantities and
  on given counts, the filtered estimate). The full cc-takeoff suite passes.

## 2026-12-15 — TakeoffCraft 0.14.0 forward-port: typed quantities (the fixed item type)

- **`cc_takeoff::model`** gains the typed-quantity item (0.6 TK.5+): `fixed` is a fourth type; it has no kinds of mark
  (a mark on it is refused, an item with marks cannot become one), `vars_of` gives `Q`, `normal_item` keeps its `qty`
  (0..1e12), a valid bid `area`, and a cleaned `origin` (`clean_origin`, exported), and takes no second conditions; the
  estimate emits the row at that quantity with waste and the origin on it; `update_item` validates the area and clears
  `qty`/`area`/`origin` on a type change; `remove_area` clears the typed quantities' area; `units_for("fixed")` is
  `LS EA CY m³ LF m SF SY SQ m²` with default `LS`; the library's `type_of_unit` skips `fixed`.
- **Tests**: `tests/fixed_items.rs` — 3 tests (the item, the estimate at its quantity with waste, guards, areas, origin,
  save/read round trip). The full cc-takeoff suite passes.

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: length arithmetic (the shared lencalc)

- **`cc_takeoff::lencalc`** (`apps/takeoffcraft/takeoff/src/lencalc.rs`, the shared `lencalc.js`, 0.6 DF.3): arithmetic
  over typed lengths — `calc` with the tokenizer that keeps a length's own marks (mixed numbers, feet-inches, fractions,
  exponents, spaces), the × ÷ − – aliases, the abs/round/ceil/floor table keeping the unit, plain numbers as a factor or
  a length by `plain`, the unit powers (an area and a plain/length ratio refused), the depth and length limits, the
  optional name lookup with `=`, `broken`/`name` and `number`; `names_in`, `has_arithmetic` and the error codes with
  their position and text. Three tests (`tests/lencalc.rs`) pinned against the JS module run under node.
- **Open**: using it in the typed-length entries (the app's own atom and fast path).

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: the carbon calculation and the 5D price table

- **`cc_takeoff::carbon`** (`apps/takeoffcraft/takeoff/src/carbon.rs`, TakeoffCraft 0.14.0's `carbon.js`, 0.8 EG.14 and
  EG.17): `empty_carbon` / `read_carbon` / `write_carbon` (the `carbon` file part, untrusted data cleansed),
  `table_of`, `basis_of` (the TakeoffCraft units → the factor basis and multiplier), `in_basis` (linear/area/volume to
  the basis; a wall line's wall area; a density for kg), `calc_carbon` (one line per counted item or condition: the
  matched row, a1a3/a4/a5 by the modules, kg, auto/checked; left with nofactor/unit/noqty; the total and the unchecked
  count; lines sorted by kg), `carbon_csv`; and the 5D price table — `price_rows` (the takeoff's rates per item,
  unit/norate skips, slugs, waste bounded 0–5), `price_table_json` and `price_table_csv`.
- **Tests**: `tests/carbon.rs` — 3 tests (calculation, the price table, reading the file part) pinned against the JS
  module run under node. Pass.
- **Open**: the carbon/5D UI panel and the commands.

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: the carbon factor table
The CivilCraft catch-up features are ported from **CivilCraft 0.14.0** — `github.com/getcadcraft/civilcraft`, tag
`civilcraft-v0.14.0`, Apache-2.0 — its `app/*.js` modules, its own `tests/bin/test-civilcraft-*.mjs` tests and its
`app/lang/{en,es-MX}.json` catalogs. The strings it adds to 0.5 are in `assets/lang/civilcraft/0.14.0/` (see
`ASSETS.md`).

The features under "0.14.0 forward-port" are ported in the same way from **CadCraft 0.14.0** — the same repository, tag
`cadcraft-v0.14.0` (published 2026-12-11), Apache-2.0. The strings that release added are in
`assets/lang/cadcraft/0.14.0/en.json` (see `ASSETS.md`); where that release's own tests had no case for a command, the
expected values in this repository's tests come from running the release's modules under `node` on the same input.

- **`cc_takeoff::carbon_factors`** (`apps/takeoffcraft/takeoff/src/carbon_factors.rs`, TakeoffCraft 0.14.0's
  `carbon-factors.js`, 0.8 EG.14): the 19 starter rows (generic, unchecked, `STARTER_LABEL`), `clean_row` with its
  error codes (row, bad-id, match, classes, basis, density, a1a3, a4, a5 and the ranges), `merge_table` laying the
  person's rows over the starter ones (origin starter/edited/yours), the JSON and CSV table writers and readers (the
  guarded formula-looking cells, the reader's own CSV with line numbers, duplicates, the header check), `match_row`
  (longest keyword at a word boundary with plural s/es; classes must fit, the standard-case suffix stripped), `norm`,
  `guard`/`unguard`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/carbon_factors.rs` — 3 tests pinned against the JS module run under node.
  Pass.
- **Open**: `carbon.rs` (the calculation, the `carbon` file part, the CSV of results, the 5D price table) and the panel.

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: quantity changes in a CSV and worksheet rows

- **`cc_takeoff::qchanges`** further: `table` (the word table with the caller's overrides, the head, the item rows —
  component names as "owner: name", new/gone/changed/unchanged words, before/now/difference/percent/money, money to two
  decimals), `changes_csv` (the CSV with the title, the two revisions and the worked-out date, the table, the foot with
  the net change, the net change per unit, the counts and the two totals; CRLF; quotes around commas/quotes/formula
  signs) and `changes_rows` (the worksheet rows with bold/head/qty/money/boldMoney cell styles), with the word overrides
  (`words`) and the currency suffix. One more test (`tests/qchanges.rs`).
- **Open**: `changesPdf`, the compare panel, the project storage and the commands.

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: quantity changes, the model

- **`cc_takeoff::qchanges`** (`apps/takeoffcraft/takeoff/src/qchanges.rs`, TakeoffCraft 0.14.0's `qchanges.js`, MW.354):
  `snapshot_of` (the estimate's lines: key per item/condition/component, qty to 6 decimals, total in cents, rated, the
  owner of a component, the condition); `diff` (matched by key and, between two different files, by name and unit;
  `new` / `gone` / `changed` / `same`; difference, percent, money null when no rate; totals: net money, before/after,
  counts, net change per unit; `hide_unchanged`); `clean_qchg` (the record the project file keeps: before lines sliced
  to 8,000, kind fallback, strings cut, revisions cleaned, untrusted input refused).
- **Tests**: `apps/takeoffcraft/takeoff/tests/qchanges.rs` — 2 tests pinned against the JS module run under node on the
  same estimates. Pass.
- **Open**: the CSV / worksheet / PDF writers, the compare panel, the project storage and the commands.

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: the supplier check, its problems and prices into the Library

- **`cc_takeoff::supply`** continues (`check`, `problems_of`, `library_prices`, `same_unit`): each need against the
  supplier rows — the best row by same name (3), SKU in the name (2) or one name inside the other (1), the most stock on
  a tie; status ok / short / late / unknown / unit; the unmatched needs; the critical wait (the longest short or late
  one); the problems in the shared shape (supply.short warning, supply.lead note, the backorder key); and supplier
  prices into the price Library — the entry's material rate from the matching row, the note saying where it came from,
  untouched labour/waste, and the skipped reasons (noprice, unit, similar). 2 more tests.
- **Tests**: `apps/takeoffcraft/takeoff/tests/supply.rs` — 5 tests now, all pinned against the JS module run under
  node. Pass.
- **Open**: the Supply panel, the order list CSV and the project storage.

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: supplier stock files, in part

- **`cc_takeoff::supply`** (`apps/takeoffcraft/takeoff/src/supply.rs`, TakeoffCraft 0.14.0's `supply.js`, 0.8 EG.51), so
  far: `parse_stock` (`1,200`, `OOS`, `In stock`, `> 5`, `2.5 kg`) and `parse_lead` (`2-3 wks`, `3 months`,
  `3 business days`, `same day`, `backorder`, the bare unit); `read_supply_csv` / `read_supply_rows` (the header
  columns by their words, quoted money in 1/10000 $, the semicolon file, the refusals and the warnings);
  `empty_supply` / `read_supply` (untrusted data validated) / `write_supply` / `add_source` (the file's rows join the
  project's list, matching rows first, 5 files and 2,000 rows); `needs_of` (the estimate's rows with waste, fixed items,
  errors and zero quantities left out). The JSON string of a missing value is empty, not "undefined".
- **Tests**: `apps/takeoffcraft/takeoff/tests/supply.rs` — 3 tests pinned against the JS module run under node on the
  same cases. Pass.
- **Open**: `check` (short/late/unknown/unit, unmatched, critical), `problems_of`, `library_prices` (prices into the
  Library), the Supply panel, the order list CSV and the project storage.

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: price memory from past jobs

- **`cc_takeoff::prices`** (`apps/takeoffcraft/takeoff/src/prices.rs`, TakeoffCraft 0.14.0's `prices.js`, 0.8 EG.68): the
  price memory as plain data — `key_of` (lower case, NFKD, no combining marks), the project's store (`empty_store`,
  `read_store` validating untrusted storage, `write_store`), `used_priced` (priced and used: a mark, a typed quantity, a
  fixed quantity), `record_job` (a saved takeoff's items become this job's observations; saving it again replaces its
  own; up to 12 jobs per name), `stats_of` (last, median, min, max, jobs, at), `find` (the same name and type, and
  similar names), `plan` (what applying the memory would set, mode last/median, only unpriced or all, similar names;
  items of another unit are skipped and reported), `forget`, `clear` and `count`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/prices.rs` — 3 tests pinned against the JS module run under node on the
  same cases (recording, replacing, stats, find, plan, skipped units, readStore on hostile data, forget, clear). Pass.
- **Open**: the Prices panel, Use last / Use typical / Price unpriced from memory, Learn from a past takeoff
  (`learn.js`), the project-file storage and the commands.

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: pick linework and measure the path

- **`cc_takeoff::pickpath`** (`apps/takeoffcraft/takeoff/src/pickpath.rs`, TakeoffCraft 0.14.0's `pickpath.js`, 0.8
  SU.880): pick a drawing's own vector linework and measure the whole connected path — `candidates_at` (paths near the
  pointer), `chain_from` (the seed and everything joined end to end within the gap; a clean junction beats a gap and
  the smaller bend wins), `loops_around` (closed paths with a point inside, smallest first), `trim_last`,
  `path_points`, `path_length` (bridged gaps included), `path_area` (shoelace) and `step_gap`. It reads the existing
  `SnapIndex` (`seg_at` added).
- **Tests**: `apps/takeoffcraft/takeoff/tests/pickpath.rs` — 2 tests ported from the JS "Pick linework to measure"
  section (the connected path, gaps, the T junction, undo per segment, candidates, nested loops, tolerance steps, a
  2,000-segment run). Pass.
- **Open**: the pick tool in the sheet view, DWG/DXF opening as sheets, the CAD count and set tools (the rest of K.7).

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: the ten arc methods, the engine

- **`cc_takeoff::arcs`** (`apps/takeoffcraft/takeoff/src/arcs.rs`, the shared `arcs/arcs.js`): the eleven ways to draw an
  arc — `circle3`, `arc_through`, `solve` (3P, SCE, SCA, SCL, SEA, SED, SER, CSE, CSA, CSL and Continue), `pointer_value`,
  `drag`, `sweep`, `start_point`/`mid_point`/`end_point`/`three_points`, `end_tangent`. Every arc CCW from start to end;
  negative angle or chord is the clockwise arc, a negative radius the major arc.
- **`cc_takeoff::arcmethods`** (`arcmethods.js`): the ten methods the run's last point starts from, `asks` and
  `next_role`, `finish` (other end, mid and bulge via `geom::bulge_through` — the saved format is unchanged), `preview`
  and `click_value` (the pointer's meaning for the step), `typed_value` (typed angles in degrees, lengths and radii
  in the sheet's calibrated units, directions as the sheet looks; a mirrored sheet reflected before solving),
  `handedness`.
- **Tests**: `apps/takeoffcraft/takeoff/tests/arcmethods.rs` — 4 tests ported from the JS "Ten arc methods" section
  (every method draws the quarter circle, the negative cases and refusals, the mirrored sheet, preview/click, typed
  values on a calibrated sheet, the arc words). Pass.
- **Open**: the sheet bar's Arc method box and the ten-method tool (`arc-mode-ui.js`), the prompt words in the
  drawing tool, and the run/area/cut-out drawing using it.

## 2026-12-14 — TakeoffCraft 0.14.0 forward-port: page sizes and paper names

- **`cc_takeoff::pagesize`** (`apps/takeoffcraft/takeoff/src/pagesize.rs`, TakeoffCraft 0.14.0's `pagesize.js`): the
  named paper sizes (ISO 216 A and B, ISO 269 C, ANSI A–E, ARCH A–E), `pt_to_mm`, `page_size` (millimetres and inches,
  orientation, the nearest named size and its distance, `custom`), `size_text` and `group_by_size`. The same canonical
  module MarkupCraft carries. Three tests (`tests/pagesize.rs`).
- **The Sheets list** (TakeoffCraft mode, `pdfview.rs`): every row has its size line ("A4 · 210 × 297 mm"), and the
  header has "By size": the list gathers the sheets under one heading per size, the biggest group first, with the odd
  groups marked.
- **Catalogs**: `assets/lang/takeoffcraft/0.14.0/{en,es-MX}.json` — the 1,532 English and 1,441 es-MX keys
  TakeoffCraft 0.14.0's catalogs (`getcadcraft/takeoffcraft`, tag `takeoffcraft-v0.14.0`, Apache-2.0) add to the 0.5
  ones, laid over at run time (`cc_takeoff::i18n::LATER`, `ui_egui::lang::TAKEOFFCRAFT_0140`; the language-key check
  knows the overlay).
- `cargo test -p cc-takeoff --test pagesize` 3/3, `cargo check -p cc-ui-egui` clean. Open: the Properties/Pages labels
  and the workbook/report columns.
## 2026-12-15 — ModelCraft forward-port to 0.14.0: slice 116

- `FP14.modelcraft.116`: **Catmull-Clark subdivision** (0.7 MD.4): new `cc_m3d::subdiv` ports `mesh/subdiv.js` —
  `SHARP_SCALE`, `crease_of` (open edge infinite, else the `crease` layer × 4), the one-level `step` (face points
  averaged, edge points midpoint on open/sharp/flat else the smooth blend by sharpness, vertex points with the
  (F + 2R + (n−3)V)/n rule, crease/border (6V+a+b)/8, corners staying, semi-sharp creases by the average sharpness,
  each n-gon to n quads, corner/vertex/face layers interpolated, paint/hidden/face material copied, sharp flags and
  the residual crease layer carried), `subdivide(levels, flat)` and `limit_positions` (interior (n²V+4ΣE+ΣF)/(n(n+5)),
  crease (4V+a+b)/6, corners stay, non-quad neighbourhoods stay). JS-oracle test `subdiv` (node against
  app/mesh/subdiv.js at the tag): cube 1 level 26/24/96 area 2.881936078 volume 0.416666667, 2 levels 98/96/384
  area 2.431929488 volume 0.350117206, flat 26/24/96 area 6 volume 1, limit v0 0.25 and v8 0.195216049; open quad
  9/4/16 area 1; crease edge sharpness 4 gives the 0.75 layer at indices 3/12/32/39, crease1 2 levels area 2.54736332
  volume 0.369161179; uv/vertex/face layers, face material and sharp flags carried. Passing. Open: mesh/relief.js,
  pattern-skin.js, applyMod/evaluate; sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh.

## 2026-12-15 — ModelCraft forward-port to 0.14.0: slice 115

- `FP14.modelcraft.115`: **mesh ops: subdivide, loop cut, bridge, spin, bisect, knife, grid fill** (0.7 MD.2): `cc_m3d::mesh_ops`
  completes `mesh/ops.js` with `subdivide` (cut edges; quads become a Coons grid when all four edges are cut, triangles a
  four-triangle grid at one cut, other faces gain the points), `loop_cut`/`ring_from` (edge ring through quads, strips,
  `slide`, new loop edges), `bridge_loops` (two open border loops paired by rotation/direction for the shortest quads,
  `need_two_loops`/`loops_differ`/`bridge_dir`), `spin` (extrude region or open edges round an axis, caps, full-turn
  weld), `bisect` (plane cut, shared points, split at two points), `knife` (points on edges or vertices, walk across
  faces in the plane through the points and the eye) and `grid_fill` (open border loop to a quad grid via a Coons
  patch, `span`/`offset`, `need_even_loop`). JS-oracle test `mesh_ops_subdiv` (node against app/mesh/ops.js at the
  tag): subdivide cube face 5/4/8 and 2 cuts 12/9/13, quad 2 cuts 12/9, triangle 1 cut 3/4, triangle 2 cuts 6/0,
  ring 4/4, loopCut 4/4 and cuts2 8/12, slide 0.3 x 0.35/0.65, bridge 4 faces 8/6/6/12 area 6 volume -1, spin full
  4/24/21/42 area 13, half 4/20/15/30 area 8.267766953, edge spins, bisect all 4/4 and one 2/1, knife edge midpoints
  3/2 and vertices 0/1, gridFill hole default 4 faces 25/16/32 and span1 off1 3 faces 24/15/30. Passing. Open:
  mesh/subdiv.js, relief.js, pattern-skin.js, applyMod/evaluate; then sculpt, lassoPick/picker/camera, UV, mesh curves,
  divide, shading, remesh.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 111

- `FP14.modelcraft.111`: **mesh ops, first part** (0.7 MD.2): new `cc_m3d::mesh_ops` ports the ops.js helpers the modifier
  stack needs now — `new_vert` (vertex layers copied), `vertex_normals` (area-weighted face normals summed per vertex,
  optional face subset, unit), `delete_elems` (faces/edges/vertices, removeFaces, dead loose vertices), `merge_verts`
  (centre/first/last/point with remap), `merge_by_distance` (grid hashing, 27-cell neighbourhood, remap) and
  `smooth_verts` (Laplacian, border vertices using the two border neighbours, repeat), plus `remap` (replaceFaces with the
  surviving corners, drop repeated corners/small faces) and Mesh accessors half_edge_vertex/next/prev/next_v/vertex_half_edge/
  face_mat_index. JS-oracle test (node against app/mesh/ops.js at the tag): tetra vertex normals (-0.57735… for v0, unit
  axes for v1–v3), newVert id 4/nv 5, smooth v0 → (0.166667,0.166667,0.166667), mergeByDistance of an extra (1e-4,0,0)
  vertex → 1 merged, 4 verts/4 faces. Passing. Open from ops.js: extrude/inset/dissolve/fill/subdivide/loopCut/ringFrom/
  bridgeLoops/bevel/flipFaces/spin/bisect/knife/gridFill/slideRails/shrinkFatten/creases/falloffWeights; then subdiv.js,
  relief.js, pattern-skin.js and applyMod/evaluate; sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading,
  remesh; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 110

- `FP14.modelcraft.110`: **modifier stack configuration and combine** (0.7 MD.3): `mesh_modifiers` gains MOD_TYPES,
  `clean_params` for all 17 modifier types (scale/mirror/array/subsurf/bevel/solidify/boolean/displace/weld/decimate/
  smooth/lattice/curve/deform/shrinkwrap/relief/pattern with the JS num/int/bool/one/vec3/facs/ref clamps, deform lo/hi
  swap, relief image regex), `clean_mods` (<=32, bad type dropped, on/view/render, control-stripped name <=60),
  `new_mod`, `refs_of` (boolean/shrinkwrap object, lattice, relief picture, curve/array-mode-curve) and `combine`
  (copies of meshes with optional point maps and flip — mirrored faces reverse corners and shift edge flags — paints
  merged by table, flags and the layers every part shares carried). JS-oracle test (node against app/mesh/modifiers.js
  at the tag): cleanMods on a 6-entry sample (scale off/name "a b"/factors, array count 1000 mode curve ref, boolean
  union d2, deform stretch factor -0.95 lo 0.2 hi 0.8, nope dropped, smooth factor 2), refsOf two refs, MOD_TYPES, and
  combine square + mapped flipped triangle (7 verts, 2 faces, area 1.5, 3 tris, uv [0,0.5] and [0,0.2], fm [-1,-1]).
  Passing. Open: applyMod/evaluate (need mesh/ops.js, subdiv.js, relief.js, pattern-skin.js), sculpt, lassoPick/
  picker/camera, UV, mesh curves, divide, shading, remesh; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 109

- `FP14.modelcraft.109`: **modifiers decimateTris** (0.7 MD.3): `mesh_modifiers::decimate_tris(pos, tri, target,
  DecimateOpts{lock, manifold})` ports app/mesh/modifiers.js — per-vertex quadrics from face normals, open-border square
  planes (×10, ×4), a lazy min-heap of edges by the cost of the merged quadric at the midpoint (a locked end stays), stale
  entries re-pushed at today's cost, the optional link condition and the flip guard, collapse with parent union, dead
  degenerate triangles, neighbour re-push, and the compact output {pos, tri, keep, vsrc}. JS-ORACLE TEST (node against
  the module): pos/tri of 5 points/5 triangles, target 3 → keep [0,3,4], vsrc [0,1,2,4], tri [0,1,2,1,2,0,1,2,3] and
  positions; target 2 → keep [4], vsrc [1,2,4], tri [0,1,2] and positions; locked first vertex target 2 → keep [0,3],
  vsrc [0,1,2], tri [0,1,2,1,2,0], positions. All 3 mesh_modifiers tests pass. Open: applyMod/evaluate, sculpt,
  lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 108

- `FP14.modelcraft.108`: **modifiers nearestOnTris** (0.7 MD.3): `mesh_modifiers::NearestOnTris::new(pos, tri)` builds the
  triangle boxes and BoxTree (size = diagonal or 1) and `nearest(p)` searches with a radius growing from size/64 in up
  to 30 steps (accepting a hit only when d ≤ r), using Ericson's closest-on-triangle point; returns NearHit {q, d, t}.
  JS-oracle test (node against app/mesh/modifiers.js at the tag): for the two triangles of the modular test, p
  (0.2,0.2,0.1) → q (0.2,0.2,0) d 0.1 t 0; p (2,2,2) → q (0.5,0.5,0) d 2.915476 t 0; p (0,0,0.5) → d 0 t 1. Passing.
  Open: decimateTris and applyMod/evaluate, then sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading,
  remesh; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 107

- `FP14.modelcraft.107`: **bvh** (0.11 PERF foundation): new `cc_m3d::bvh` ports app/bvh.js — `BoxTree::new` with the
  median split on the longest centre axis (LEAF 6, select), `walk`, `box_query`, `ray` (slab test with the side
  handling and fixed tmax) and `boxes_of` (6 numbers per item with pad); min/max of the whole tree. JS-oracle test (node
  against app/bvh.js at the tag): boxesOf pad 0.1 for three unit cubes (values [-0.1,-0.1,-0.1,1.1,1.1,1.1] etc),
  min/max, box query [0,1,2], ray query [0,1,2], walk [] for lo.x>1.5, a point query hitting only cube 2. Passing.
  Open: dynamic tmax in ray (the {t} object form), then the mesh modules (lassoPick/picker/camera, sculpt, UV,
  modifiers applyMod/evaluate + decimateTris/nearestOnTris, mesh curves, divide, shading, remesh); print-split and the
  live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 106

- `FP14.modelcraft.106`: **mesh primitives** (0.7 MD.2): new `cc_m3d::mesh_primitives` ports app/mesh/primitives.js —
  `make_primitive(name, PrimOpts)` for PRIMITIVES plane, grid, cube, circle (ring or fan), cylinder, cone, uvsphere,
  icosphere (midpoint subdivision) and torus, with the JS clamps, the uv corner layer, sharp edges where faces bend
  past 30° (cube) and the cylinder/cone rims (cap vs side), and the new Mesh accessors half_edge_twin/half_edge_face/
  half_edge_flag/or_half_edge_flag. JS-oracle test (node against app/mesh/primitives.js at the tag) checks each
  primitive's verts/faces/edges/tris, area, volume, bounds, first uv and sharp-edge count (e.g. cube area 24 volume 8
  sharp 24; cylinder area 17.1962 volume 5.1962 sharp 24; uvsphere 26/32/56; icosphere 42/80/120; torus area 7.9373).
  Passing. Open: lassoPick/picker/camera, sculpt, UV, modifiers applyMod/evaluate + decimateTris/nearestOnTris, mesh
  curves, divide, shading, remesh; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 105

- `FP14.modelcraft.105`: **mesh sets** (0.14): new `cc_m3d::mesh_sets` ports app/mesh/sets.js — `clean_name` (lowercase,
  spaces to -, allowed a–z0–9/-_.:, leading non-alnum dropped, 48 max), set layers `set.<v|e|f>.<name>` on the Mesh
  attribute API, `list_sets` (sorted, live member counts), `members`, `create_set`/`assign_set`/`add_to_set`/
  `take_from_set`/`delete_set`/`rename_set`/`drop_empty` with the JS codes (set_name, set_exists, set_missing, bad).
  JS-oracle test (node against app/mesh/sets.js at the tag): cleanName ["my-set","a-bc","123abc",""], sets list with
  attr/count, members, add/take/assign, rename/dropEmpty names, delete, duplicate set_exists. Passing. Open: lassoPick/
  picker/camera, sculpt, UV, modifiers applyMod/evaluate + decimateTris/nearestOnTris, mesh curves, divide, shading,
  remesh, primitives; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 104

- `FP14.modelcraft.104`: **Mesh helpers** (0.7 MD.1): `slot_copy` (toState cut to slots in use, dead included),
  `slot_hash` (FNV-1a over counts/corners/faces/flags with base36, "17mirr3.8.24.6"), `path_steps` (the journal steps
  from a state to the current one: base columns plus named attribute columns, paint ops, None for open edits/lost
  states/layer ops) and `apply_steps` (replay those steps on a fresh mesh, no journal). JS-ORACLE TEST: slotCopy shape
  and hash, two edits (move v1, remove face 0 + paint a) give two dir=1 steps (first c [0,0,0], i [3,4,5], val [2,3,4];
  second 18 writes and paint op at 17 "a"), pathSteps(current) [], apply on a fresh cube gives pos [2,3,4], 5 faces,
  paint a and hash "1eabsic.8.24.6". All 3 mesh_ws tests pass. Open: the mesh modules on top (lassoPick/picker/camera,
  sculpt, UV, sets, modifiers applyMod/evaluate/decimateTris/nearestOnTris, mesh curves, divide, shading, remesh,
  primitives); print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 103

- `FP14.modelcraft.103`: **Mesh file side and earcut** (0.7 MD.1): in `mesh_ws`, `bulk` (_bulk: fill an empty mesh from
  arrays, dropping repeated-vertex faces, pairing twins, splitting extra fans with vertFrom), `from_lists`, `to_arrays`
  (compact, renumbered; fm/ff/vf/hf and attrs in file order), `from_arrays`, `to_json` (format 1, base64 little-endian
  f64/i32/f32/u8, optional fm/paints/ff/vf/hf, attrs) / `from_json` (validated counts, bounds, corners, paints via
  isPaint, flags kept on both halves, attrs checked and mapped), `append_mesh` (vertices, paints, missing layers, faces via
  replaceFaces, flags and layer values copied), `clone_mesh`, `to_state`/`from_state` (slot-exact columns, no history),
  and a new `earcut` module porting app/earcut.js (holes, ear clipping, local-intersection cure, split polygon) wired
  into triangulate for n-gons and unsplittable quads. JS-ORACLE TESTS: JSON keys/roundtrip (8 verts, 6 faces, uv [0.25,
  0.5], paint a, hidden face), arrays (fc 4s, fi first face 0,3,2,1, fm/ff, 48 uv numbers), append to empty (6 faces, area
  6, volume 1, 12 tris), state (8/24/6) and fromState info; earcut concave pentagon area 3 and square-with-hole area 12
  (8 triangles). All pass. Open: pathSteps/applySteps/slotCopy/slotHash, the mesh modules on top (lassoPick/picker/camera,
  sculpt, UV, sets, modifiers applyMod/evaluate/decimateTris/nearestOnTris, mesh curves, divide, shading, remesh,
  primitives); print-split and live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 102

- `FP14.modelcraft.102`: **Mesh workspace core** (0.7 MD.1): new `cc_m3d::mesh_ws` ports app/mesh.js — the column-based
  half-edge storage (P/vHe/vFl, hV/hNx/hPv/hTw/hF/hFl, fHe/fFl/fMat), reserve growth, journaled writes, dead/flag and
  count queries, faceCorners/faceVerts/outgoing/findHe/isBoundaryVert/fixV, addVertex/addFace (validation: bad,
  nonmanifold; twin pairing, sharp/seam and edge attributes carried), removeFaces + splitFans (fans split with copied
  vertex layers), replaceFaces (remove then add, opening pairs, edge/face/corner/edge layers and flags, vertex fan
  splitting), setEdgeFlag/setFaceFlag/setVertFlag/setFaceMat, paints, the attribute API (add/remove/has/info/names/array/
  get/set, uv/setUv), Newell normals/area/center/planar, triangulate (triangles and quads directly, larger faces fan —
  earcut open), cornerNormals (custom normal layer, flat, sharp-split fans), bounds, info, and the delta undo journal
  (begin/end/cancel/goto/hasState/stateCount/journalBytes/gc with paint and attribute ops). JS-ORACLE TEST (node against
  app/mesh.js at the tag): cube counts 8/12/24/6, findHe(0,1)=8, twin sharp, uv [0.25,0.5], normal (0,0,-1), center
  (0.5,0.5,0), info area 6 volume 1 tris 12; removeFaces([0]) gives 8 verts/5 faces/4 boundary/open; undo state 1
  (8,5,4) -> state 0 (8,6,0) -> state 1 (8,5,4), moved pos (2,3,4); replaceFaces splitting a quad into four triangles
  creates faces 6..9, no split vertices, 9 verts/9 faces/closed. Open: toJSON/fromJSON/_bulk, appendMesh, clone,
  toArrays/toState, earcut n-gons; then lassoPick/picker/camera, sculpt, UV, sets, modifiers applyMod/evaluate,
  decimateTris/nearestOnTris, mesh curves, divide, shading, remesh, primitives.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 101

- `FP14.modelcraft.101`: **mesh modifier geometry helpers** (0.7 MD.3): `cc_m3d::mesh_modifiers` ports the parts of
  app/mesh/modifiers.js that do not need the mesh workspace — `noise3` (the int32/imul hash lattice value noise, with JS
  ToInt32), `lattice_displace` (the cage's bilinear face, linear edge and corner blend over the displacement map) and
  `curve_frames` (polyline frames by arc length with the up-vector choice). JS-oracle test (node against the module):
  noise −0.233469494569 / −0.353120029644, lattice (0.025, 0.1, 0.225), curve length 2 and frames at 0.5/1.5. Open: the
  Mesh workspace class (lassoPick, sculpt, UV, sets, applyMod/evaluate, nearestOnTris and mesh edit ops depend on it),
  the rest of the mesh modules; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 100

- `FP14.modelcraft.100`: **mesh lasso loop** (0.14): `cc_m3d::mesh_lasso` ports thin, makeLoop and inLoop from
  app/mesh/lasso-select.js (the loop with points closer than step px dropped, the bounds and the scanline even-odd
  point test); the JS-oracle test (node against the module) pins the thinned loop, bounds and inside [true,false,true]
  for (5,5), (15,5), (0,0). Open: lassoPick (needs mesh/picker/camera), the remaining mesh modules (sculpt, mesh
  curves, divide, modifiers, UV, shading, sets, remesh); print-split splitForPrint/connectors/numbers/sheet/zip and the
  live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 99

- `FP14.modelcraft.99`: **loop cut** (0.12 DC.118): `cc_m3d::loopcut` ports loopcut.js — `ring_of` (faces by edge,
  quad-and-convex test, across to the opposite edge, forward/back walks closing on the picked edge or ending at a cap,
  ring edges/steps/faces), `fractions_for` (one t or equal parts, LOOP_MAX), the checks (mesh object, no ring, bad
  ratios, too close to the corners), `loop_plan` (the cross lines without changing the def), `loop_cut` (splits each
  ring edge at the ratios, chains the corners, rewrites each ring face as strips with the original winding and creates
  the other strips through fresh_face, adds the cross edges in ring order, returns verts/edges/faces) and `ratio_at_ray`.
  Test builds a cube Def, checks the closed 4-face ring, the 4-line plan at 0.5, the cut (4 new corners at edge
  midpoints, 4 new faces, 4 cross edges), the invalid ratio and the ray ratio. Open: the remaining mesh modules (sculpt,
  mesh curves, divide, modifiers, UV, shading, sets/remesh); print-split splitForPrint/connectors/numbers/sheet/zip and
  the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 98

- `FP14.modelcraft.98`: **mesh-reduce** (0.14 MW.149, first of the mesh modules): `cc_m3d::mesh_reduce` ports
  app/mesh-reduce.js — read/weld on a 1e-9 box grid and normalise to a unit box, per-vertex quadrics (area-weighted
  face planes), border/UV-seam/paint planes (BORDER_WEIGHT), the binary heap of edge candidates by quadric error
  (ties by vertex numbers), the candidate order end/end/mid/least-error, joinable (2 shared faces, border guards,
  no doubled faces), keepsFaces (no flip > 90°, no flattening, no degenerate), collapse with UV transfer and version
  bumps, and the SAMPLES=2000 grid nearest-triangle deviation report; `reduce(input, share | triangles, keepBorders)`
  returns positions/indices/paints/uvs/stats or the codes bad/too-small. JS-oracle test on the Cube: triangles 8 →
  after 8, deviation 0.40090381368774364 (1e-9), pos 18/idx 24; triangles 4 and 3 → after 4, deviation
  0.655369644267239, pos 12/idx 12; share 0.5 → 6; bad share / target ≥ before refused. Open: the remaining mesh
  modules (sculpt, loop cut, mesh curves, divide, modifiers, UV, shading, sets/remesh).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 97

- `FP14.modelcraft.97`: **cc-nurbs fit: the tolerance rebuild pass** (0.8 SU.747b): `far_between` (samples both ways plus
  golden-section refinement of the three worst places), `rebuild_smooth` (straight-line shortcut with end-tangent check,
  bend-measured bentKnots alternative, handle-aware least-squares fitWith with end tangents at degree > 1, spare-knot
  thinning, early found curve, the JS control-count search 2..40 then ×1.12) and `rebuild_to_tolerance` (corners split
  and join, error bounds, None when no fewer points fit); `curve_from_polyline` now uses the JS tolerance thinning
  (rebuildToTolerance at 0.9·tol) in place of the earlier direct interpolation. The new test fit_tolerance_oracle pins
  the JS module's outputs (16-point sine cubic at tol 0.01 → 14 points, maxDeviation 0.007406493764375389; the
  q polyline → degree 2, 5 control points, maxDeviation 0, knot ~0.5041). All 4 nurbs_fit tests pass. Open: the mesh
  modules; print-split splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 96

- `FP14.modelcraft.96`: **cc-nurbs fit: corners, straightness and curveFromPolyline** (0.8 SU.747b): `corners` (split at
  interior knots of multiplicity ≥ degree and compare end tangents), `straightness` (furthest offset along the chord if
  the run never turns back), and `curve_from_polyline` (dedup points, detect a closed run and rotate it to a corner, split
  at turns > corner, straight runs as lines, degree-3 interpolation per smooth run with a smooth seam for a closed run,
  join the pieces); test covers an L polyline (two joined lines, corner kept), a collinear run (one line) and a closed
  square (starts and ends together). The JS's rebuild-to-tolerance pass (rebuildSmooth/rebuildToTolerance) inside
  curveFromPolyline and rebuild_to_tolerance itself remain open, as documented. All 3 nurbs_fit tests pass.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 95

- `FP14.modelcraft.95`: **cc-nurbs construct extend** (0.8 SU.747b): `extend(s, edge, length)` — validate the edge, swap to u
  and flip for the u0 edge, reparam to [0,1], split at the last interior knot to get the last span, extend its polynomial
  with de Casteljau past u=1 (both directions of the extension piece), add the new knot row and reparam, find the
  parameter du by secant steps on the mid iso-curve's arc length, then restore the flip/direction; returns (surface,
  length reached, joint). Test extends the unit square past u1, u0 and v1 by 1 (2×1 / 1×2 rectangles, area 2, far end
  points), and refuses length 0 and a bad edge. All 7 nurbs_construct tests pass. Open: fit rebuildToTolerance/
  curveFromPolyline, the mesh modules; print-split splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 94

- `FP14.modelcraft.94`: **cc-nurbs construct network** (0.8 SU.747b): `network(profiles, guides, tol, fitTol)` — order
  guides along the first profile and profiles along the first guide by curveCurve, check the gap (nurbs.err.network_gap),
  turn curves running backwards, measure own parameters at the crossings, average/normalise them, trim the curves, refit
  each family onto shared parameters with pchip (fitTo), blend with lofts along u and v plus the tensor-interpolated
  crossing points (make_same + sum_nets), measure the deviation; test builds the unit square from two profiles and two
  guides (midpoint, area 1, small gap/deviation), refuses too few curves and a gap. All 6 nurbs_construct tests pass.
  Open: construct extend, fit rebuildToTolerance/curveFromPolyline, the mesh modules; print-split splitForPrint/
  connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 93

- `FP14.modelcraft.93`: cc-nurbs **closestPoint pole handling** (0.8 SU.747b): in `nurbs_surface::closest_point`, sampling
  detects an iso-curve that is a single point at a domain boundary (three points within 1e-12 of the surface size) and
  skips that sample unless it is the target point itself (the JS pole rule); test checks a revolved cone: the axis point
  at z=0.5 gives the expected closest point (radius 0.25, z 0.25, d=sqrt(0.125)) and an on-surface point gives 0. All 4
  nurbs_surface tests pass. Open: construct network/extend, fit rebuildToTolerance/curveFromPolyline, the mesh modules;
  print-split splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 92

- `FP14.modelcraft.92`: **cc-nurbs curveCurve** (0.8 SU.747b): `nurbs_curve::curve_curve` (closest pair of parameters:
  97 samples along A, each with closest_param on B, then up to 40 Newton steps on |A(s) − B(t)|² with partial
  derivatives, clamped; keeps the better) returning CurvePair {s, t, d}; test checks parallel lines 1 apart, crossing
  lines (distance 0 at s=0.5) and a separated segment (endpoint gap 1). All 7 nurbs_curve tests pass. Open: construct
  network/extend, fit rebuildToTolerance/curveFromPolyline, closestPoint pole handling, the mesh modules; print-split
  splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 91

- `FP14.modelcraft.91`: **cc-nurbs construct offset and rebuild** (0.8 SU.747b): `offset(s, d, tol, maxCvs)` (reparametrise
  to [0,1], evaluate point + normal·d, fitSurfaceTo at degree max(3, deg), starting from the surface's control counts) and
  `rebuild_surface(s, nu, nv, du, dv)` (resample nu*4/nv*4 at least 16 each way, fitSurfaceGrid on clamped uniform
  knots, midpoint deviation); test offsets the flat unit square by 1 along +Z (midpoint z=1, area 1, deviation < 1e-7),
  offsets by 0 and rebuilds the square with 2×2 degree-1 controls exactly. All 5 nurbs_construct tests pass. Open:
  construct network/extend/curveCurve, fit rebuildToTolerance/curveFromPolyline, closestPoint pole handling, the mesh
  modules; print-split splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 90

- `FP14.modelcraft.90`: **cc-nurbs construct polynomial and Coons** (0.8 SU.747b): `polynomial` (a rational curve fitted
  as polynomial within tol by fitTo of its [0,1] reparameterisation, 0 deviation for a polynomial) and `coons` (orient
  the four boundary curves a/b/l/r to meet, corner-gap check nurbs.err.corners, convert each to polynomial, blend with
  ruled(a,b) + swap(ruled(l,r)) − planarPatch for the bilinear term, with make_same net elevation/knot union and
  sum_nets); test checks the unit-square Coons patch (midpoint, area 1), an off-corner boundary refused and polynomial of
  a line. All 4 nurbs_construct tests pass. Open: construct network/offset/extend/curveCurve/rebuild, fit
  rebuildToTolerance/curveFromPolyline, closestPoint pole handling, the mesh modules; print-split splitForPrint/
  connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 89

- `FP14.modelcraft.89`: **cc-nurbs construct frames and sweeps** (0.8 SU.747b): `nurbs_construct` gains `frames`
  (rotation-minimising double reflection or 'fixed', start normal from `up`, curvature vector or perp), `place_profile`
  (profile coordinates in the start frame turned/scaled into a frame), `sweep_by` (sections doubled until the mid-section
  deviation ≤ tol, lofted degree 3), `sweep1` (rmf/fixed, optional scale/twist closures, up, maxSections) and `sweep2`
  (rails 1/2 frame with X along the rail gap and Z from both tangents, profile-on-rails check, keepHeight); test sweeps a
  vertical unit profile along the X rail and between two parallel rails (unit squares, deviation < 1e-9) and refuses an
  off-rail profile. All 3 nurbs_construct tests pass. Open: construct network/coons/offset/extend/curveCurve/polynomial/
  rebuild, fit rebuildToTolerance/curveFromPolyline, closestPoint pole handling, the mesh modules; print-split
  splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 88

- `FP14.modelcraft.88`: **cc-nurbs loft** (0.8 SU.747b): `nurbs_construct::loft` with skinParams (v parameters averaged over
  the control-point columns by chord or centripetal), compatible sections, one interpolate_many over the columns (shared
  homogeneous values so rational sections stay exact), sections/sections_order errors; test lofts two parallel unit lines
  into the unit square (area 1, midpoint) and a three-section loft with degree 2 passing the middle section at t=0.5,
  plus the errors. Both nurbs_construct tests pass. Open: construct frames/sweep1/sweep2/network/coons/offset/extend/
  curveCurve/polynomial/rebuild and the MW.408 function end tangents, fit rebuildToTolerance/curveFromPolyline,
  closestPoint pole handling, the meshes; print-split splitForPrint/connectors/numbers/sheet/zip and the live print
  stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 87

- `FP14.modelcraft.87`: **cc-nurbs fit: many lists and surface fits** (0.8 SU.747b): `interpolate_many` (one interpolation
  matrix for many homogeneous lists, optional end derivatives, InterpMany rows), `lsq_many` (shared least-squares with
  ends fixed, the two-control case returning the ends), `fit_surface_grid` (rows along v then columns along u, tensor
  least squares), `fit_surface_to` (refine control counts until the sampled deviation within tol), and `fit_to` (fit a
  parametric function on [0,1]); test checks two homogeneous lists' quadratic interpolation control (1,2) passing (1,1)
  at t=0.5, an exact bilinear surface fit, fitSurfaceTo on u·v with deviation < 1e-9, and fitTo on a quadratic. Both
  nurbs_fit tests pass. Open: rebuildToTolerance, curveFromPolyline, closestPoint pole handling, construct
  loft/frames/sweep1/sweep2/network/coons/offset/extend/curveCurve/polynomial/rebuild, the meshes; print-split
  splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 86

- `FP14.modelcraft.86`: **cc-nurbs construct core** (0.8 SU.747b): `cc_m3d::nurbs_construct` with compatible (degree raise to
  max, [0,1] reparam, union knots, insert missing multiplicities, snap to one vector), extrude, ruled, revolve (A8.1:
  profile in u, rotation in v, rational quadratic arcs, axis/on-axis errors) and planarPatch; test checks the extruded
  unit square (area 1), ruled interpolation, compatible lifting a quadratic and a line to one knot vector with the
  endpoints kept, a quarter cylinder from a vertical profile (endpoints, 45° midpoint, area π/2) and the axis errors,
  and planarPatch (area 2). Open: loft, frames, sweep1/sweep2, network, coons, offset, extend, curveCurve, polynomial,
  rebuild, interpolateMany/fitSurface*/fitTo/rebuildToTolerance/curveFromPolyline, closestPoint pole handling, the
  meshes; print-split splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 85

- `FP14.modelcraft.85`: **cc-nurbs fit core** (0.8 SU.747b): `cc_m3d::nurbs_fit` with `params` (chord/centripetal/uniform),
  `averaged_knots` (eq. 9.8/A9.1), `interpolate` (A9.1 with optional end derivatives, each adding one control point and
  one parameter copy), `fit_fixed_knots` (least squares with ends fixed, § 9.4.1), `approximate`, `deviation` and
  `rebuild`; test checks chords, averaged knots [0,0,0,0.25,0.75,1,1,1], interpolation through a quadratic's three
  points, end tangents honoured with d0/d1, the exact least-squares line through 5 collinear points, rebuild deviation
  and the count error. Open: interpolateMany, fitSurfaceGrid/fitSurfaceTo, fitTo, rebuildToTolerance, curveFromPolyline,
  construct.js, closestPoint pole handling, the meshes; print-split splitForPrint/connectors/numbers/sheet/zip and the
  live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 84

- `FP14.modelcraft.84`: **cc-nurbs analysis** (0.8 SU.747b): `nurbs_analysis` gains `maps` (tessellation with K, H, kmax from
  |H ± sqrt(H²−K)| and ranges), `comb` (curvature comb teeth q = p − scale·κN and max curvature), `iso_lines` (exact
  iso-curves evenly spaced in u and v) and `deviation` (closest-point distances: max, mean, rms, at, per-point d); test
  checks the flat patch's zero K/H/kmax, the quadratic Bézier's comb (max curvature 1 at u=0.5, tooth pointing away from
  the centre), 3×2 iso-lines and the deviation of two points (max 2, mean 1, rms sqrt 2). All 2 nurbs_vec tests pass.
  Open: construct/fit, closestPoint pole handling, the mesh modules; print-split splitForPrint/connectors/numbers/sheet/
  zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 83

- `FP14.modelcraft.83`: **cc-nurbs surface closestPoint and tessellation** (0.8 SU.747b): `closest_point` (sample every
  span at deg+2 in each direction, seam-wrap detection by comparing the direction's ends, up to 40 damped Newton steps
  with clamping and half-step fallback) and `tessellate` (parameter lines per span from the second-derivative bound
  n ≥ h·sqrt(M/(4·tol)), clamp 2..maxPerSpan, analytic normals/uVs, triangle indices, optional K/H); test checks closest
  point on a flat patch (u 0.3, v 0.4, height 5), clamping outside, and the 2×2 tessellation with indices, normals, uvs
  and zero K/H. All 3 nurbs_surface tests pass. Open: closestPoint's pole handling, construct/fit,
  maps/comb/isoLines/deviation, the mesh modules; print-split splitForPrint/connectors/numbers/sheet/zip and the live
  print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 82

- `FP14.modelcraft.82`: **cc-nurbs surface operations and edges** (0.8 SU.747b): `nurbs_surface` gains rowsOf/fromRows helpers,
  insert_knot/refine/elevate/reverse (row-wise through the curve operations), swap, split, reparam, transform, bbox, size,
  area (5 × 5 Gauss–Legendre over 2 × 2 pieces per knot-span cell), and edge_params/edge_uv/edge_curve for u0/u1/v0/v1;
  test checks knot insertion/refinement/elevation shape, reverse, swap, split, reparam, transform, bbox/size, area 1 for
  the unit square, edge params/UV/curve and the edge error. Both nurbs_surface tests pass. Open: closestPoint/tessellate,
  construct/fit, maps/comb/isoLines/deviation, the mesh modules; print-split splitForPrint/connectors/numbers/sheet/zip
  and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 81

- `FP14.modelcraft.81`: **cc-nurbs surface core** (0.8 SU.747b): `cc_m3d::nurbs_surface` ports cleanSurface (nurbs.err.*
  codes), domainU/domainV, hgrid, fromHGrid, point (A4.3), derivs (A3.6/A4.4 with the homogeneous quotient), normal (Su×Sv
  with the collapsed-edge limits and interior fallback), forms (E,F,G,L,M,N), curvature (K,H,k1,k2 and principal
  directions), normalCurvature and isoCurve; test checks a flat bilinear patch (point, derivatives, normal, forms,
  curvature 0, normal curvature 0, iso-curves along u/v, hgrid roundtrip, degree/cv-count codes). Open: surface
  insertKnot/refine/elevate/split/area/closestPoint/tessellate, edges/construct/fit, maps/comb/isoLines/deviation and the
  meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 80

- `FP14.modelcraft.80`: **cc-nurbs join** (0.8 SU.747b): `join(curves, tol)` joins curves end to start (turning each next
  one round when its far end is the near one, or reversing the first when that makes the meet), raises each piece to
  the highest degree, reparameterises by arc length, scales homogeneous weights so the shared weight matches and
  averages the shared control point, with `nurbs.err.cv_count`/`join_gap`; test joins two lines end to end (length 2,
  endpoints), joins a reversed piece to the first, and refuses a gap / empty list. All 6 nurbs_curve tests pass. Open:
  surface.js, construct/fit, maps/comb/isoLines/deviation, the meshes; print-split splitForPrint/connectors/numbers/
  sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 79

- `FP14.modelcraft.79`: **cc-nurbs removeKnot and the knot-removal pass** (0.8 SU.747b): `remove_knot` (A5.8: homogeneous
  tolerance § 5.4, copies removed while the curve stays within tol, `Removed { curve, removed }`) and the post-pass in
  `elevate` and `reduce` that removes `p − m` copies of each original interior knot (elevate tol 1e-10 × curve size,
  reduce the remaining tol); test checks removing an inserted knot from a line keeps the line, no-knot removal returns
  0, and a split quadratic raised to degree 3 has one copy removed (multiplicity 2, C1) with matching points. All 5
  nurbs_curve tests pass. Open: join, surface.js, construct/fit, maps/comb/isoLines/deviation, the meshes; print-split
  splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 78

- `FP14.modelcraft.78`: **cc-nurbs decompose, elevate and reduce** (0.8 SU.747b): `decompose` (Bézier pieces of each span),
  `elevate` (eq. 5.36 degree raise per piece, assembled) and `reduce` (eq. 5.41/5.42 piece reduction with the
  re-elevation error bound, None over tol); test checks one-piece decomposition, an elevated quadratic's points, the
  reduced cubic recovering the quadratic (error < 1e-12), a real quadratic refusing to reduce, and MAX_DEG. Open:
  removeKnot (A5.8) and the knot-removal pass after elevate/reduce, join, surface.js, maps/comb/isoLines/deviation and
  the meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 77

- `FP14.modelcraft.77`: **cc-nurbs closestParam and curve constructors** (0.8 SU.747b): `closest_param` (samples every
  span then up to 30 Newton steps, keeping the better), `polyline`, `arc` (A7.1 rational quadratic with 1–4 pieces),
  `circle` and `same_curve`; test checks the closest point on a line, starting guess improved, polyline knots/points,
  quarter arc endpoints/midpoint/length, circle radius/rational knots, and sameCurve on a line and its reverse. Open:
  removeKnot/elevate/reduce, join, surface.js, maps/comb/isoLines/deviation and the meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 76

- `FP14.modelcraft.76`: **cc-nurbs curve operations** (0.8 SU.747b): `insert_knot` (A5.1), `refine`, `split`, `segment`,
  `reverse`, `reparam`, `transform`, `ends_of`, `bbox`, `arc_length` (Gauss–Legendre 8 points on 4 pieces per span),
  `param_at_length` (bracketed Newton) and `tessellate` (quarter-point chord check); test checks knot insertion on a
  line, split/segment/reverse/reparam/transform/ends/bbox, length 2, half-length parameter, and tessellation. Open:
  removeKnot/elevate/reduce, closestParam, arc/circle/join, surface.js, maps/comb/isoLines/deviation and the meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 75

- `FP14.modelcraft.75`: **cc-nurbs curve data and evaluation** (0.8 SU.747b): `cc_m3d::nurbs_curve` with `Curve`,
  `clean_curve` (the nurbs.err.* codes), `domain`, `is_rational`, `hcvs`, `from_h`, `point` (A4.1), `derivs`
  (A3.2/A4.2), `tangent`, `curvature`, `curvature_vector`, `torsion` and `line`; test checks a line, a quadratic Bézier
  at its apex (point, tangent, curvature 1, curvature vector down, torsion 0), the homogeneous roundtrip and the
  cleanCurve codes. Open: surface.js, knot insertion/elevation/reduction, closestParam/arcLength/bbox/tessellate,
  arc/circle/join, maps/comb/isoLines/deviation and the meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 74

- `FP14.modelcraft.74`: **cc-nurbs vec and zebra** (0.8 SU.747b): `cc_m3d::nurbs_vec` ports vec.js (add, sub, mul, dot,
  len, dist, cross, norm, lerp, comb, angle via atan2 of |a×b| and a·b, perp, xform, Gaussian solve with partial
  pivoting); `cc_m3d::nurbs_analysis` begins analysis.js with `zebra_value`, `zebra` and `ranges`; test checks the
  vector helpers, tiny angle accuracy, perp, xform point/direction, solve and singular, a zebra phase in [0,1), the
  band choice and finite ranges. Open: curve/surface evaluation, maps/comb/isoLines/deviation and the meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 73

- `FP14.modelcraft.73`: **cc-nurbs basis (Priority 2 start)** (0.8 SU.747b): `cc_m3d::nurbs_basis` ports nurbs/basis.js —
  `find_span` (A2.1), `basis_funs` (A2.2), `ders_basis_funs` (A2.3), `multiplicity`, `distinct_knots`,
  `clamped_uniform`, `knot_problem` codes, `greville`, `binomial` and `KTOL`; test checks the clamped uniform knots,
  span ends, partition of unity, derivatives summing to 1/0, multiplicity/distinct knots, Greville values, the knot
  problem codes and binomial. Open: the rest of cc-nurbs and the mesh modules.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 72

- `FP14.modelcraft.72`: **split for printing: the bed grid** (0.8 SU.929): `cc_io_m3d::print_split` with `grid_for_bed`
  (fewest pieces, the six orientations, extra on cut axes, slack, no-turning preference) and `grid_planes` (the cut
  planes of a grid); the split08 grid assertions are ported (300 cube → 2×2×2 of 150, 300 bed whole, 500 rod → 3,
  240 plank turned perm 2,0,1, bad bed None, three planes at 150). Open: `splitForPrint` (manifold cuts, connectors,
  numbers), the assembly sheet and zip, and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 71

- `FP14.modelcraft.71`: **model add-on data and the grid bin's stage/plates** (0.14 MW.474): `Model::addons` (JSON carried by
  the model file as `"addons"`, written only when not null; load reads it) and a roundtrip test; the grid bin per-plate
  layout reads `print3d › plates › bed` when the model has one within 10–5000 mm (stageBed) else the dialog's bed, counts
  the plates already in use, and on Make stores `{count (never lowered), current, bed}` in `print3d › plates` like
  plate-pieces-mc.js keep; the preview and plan apply the same plated offsets. Open: the live print stage and
  print-split.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 70

- `FP14.modelcraft.70`: **sweeping a multi-part group as the union of its solids** (0.14 MW.122): `wrap::placement_parts_tris`
  lists one triangle list per face definition in the placement; the swept dialog takes the flat list for a single part,
  refuses over 60000 triangles, and otherwise unions the parts through `ManifoldBool::join` before sweeping; test covers
  the two-part group listing (24 triangles). Open: print-split/stage and grid bin stage pieces.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 69

- `FP14.modelcraft.69`: the swept dialog's **two-point picks** (0.14 MW.122): the `sweptpts` tool (33 in the tool list)
  takes two snapped clicks with the dialog's first/second hints and hands back to Select keeping
  `Tools::swept_pick_pts/_done`; the dialog's From two points button sets the slide X/Y/Z from the two points and Pick two
  points sets the turn axis to the line through them (axis "pts" with a second point pair); tool test added. Open:
  sweeping a multi-part group as the union of its solids.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 68

- `FP14.modelcraft.68`: the **Swept solid dialog** (0.14 MW.122): `mcswept.rs` and `model.edit=swept-solid`,
  `swept-cancel`, `swept-make`; one selected closed solid, Move Slide (X/Y/Z) or Turn (axis Z/X/Y, through X/Y/Z, angle,
  largest gap), the live volume/steps/gap line and a turnable preview of the result, and Make keeping the triangles
  through `wrap::keep_solid` (else a mesh) in one undo step, selecting the new placement. Open: two-point slide/axis
  picking and sweeping a multi-part group as the union of its solids.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 67

- `FP14.modelcraft.67`: swept solid's **keepSolid** (0.14 MW.122): `cc_m3d::wrap::keep_solid` builds the group of faces
  with `solid_from_tris` first, reads the result back as closed with the triangles' volume (0.1 %), falls back to the
  triangles kept as a mesh group, softens at 30°; None when neither is closed. Test: a cube's swept triangles are kept
  as a closed group with the cube's volume and an open shell is refused. Open: the swept-solid dialog/UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 66

- `FP14.modelcraft.66`: the sweep **output shell tidy** (0.14 MW.122): `clean_tris` welds the result triangles by corner
  position, runs `tidy`, `solid_shells` and `widen`, and both `slide_solid` and `turn_solid` use it before their closed
  and volume checks (the turn still does its `apart` nudging first). The slide, turn and helper tests pass.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 65

- `FP14.modelcraft.65`: the swept solid's **shell tidy helpers** (0.14 MW.122): `swept::solid_shells` (drops shells thinner
  than a micrometre), `swept::widen` (steps the middle corner of a flat triangle aside) and `swept::tidy` (collapses
  edges under 4 µm and flips flat triangles only where the surface stays closed), ported from swept-solid.js; a helper
  test checks the thin duplicate shell drop, the flat triangle opened and a clean box kept. Not yet wired into the
  slide/turn output (the turn uses its own `apart` nudging). Open: `keepSolid` and the swept-solid UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 64

- `FP14.modelcraft.64`: **swept solid: the turn** (0.14 MW.122): `swept::turn_steps` (the sagitta rule, 45° cap and
  360-step cap) and `swept::turn_solid` (axis frame, forward face parts, `cut_narrow` halving, hulls per piece, one step
  solid/end/hulls, binary-exponent union of turned copies, `apart` corner nudging, closed and volume checks; Turn has
  steps, gap, outside and widest); the JS turn assertions are ported (90° and finer gap with the 10-step sagitta rule,
  -90°, X/Y, full 360° ring, step-rule assertions, zero-turn/axis/not-solid guards). Open: `keepSolid`, `solidShells`/
  `tidy`/`widen`, and the swept-solid UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 63

- `FP14.modelcraft.63`: **swept solid: the straight slide** (0.14 MW.122): `cc_io_m3d::swept` (`slide_solid`,
  `is_closed`, `signed_volume`, ready guards and the hulls/union through the manifold kernel, corners on the binary
  grid, output snapped to 1 µm, closed and volume checks); the JS slide assertions are ported (30, diagonal, negative,
  slanted, short, L with the notch kept, zero-slide/not-solid/too-fine, inside-out copy) with 1 mm³ volume tolerances
  for the Rust kernel's output precision. Open: `turnSolid`, `keepSolid`, `turnSteps`, the shell tidy/apart/widen and
  the swept-solid UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 62

- `FP14.modelcraft.62`: **grid bin used plates and placement units** (0.14 MW.474): `gb_used_plates` counts the plates
  already holding something from the open context's placement boxes (model metres → bed mm, plate step and centre test
  like ps-plates.js usedPlates) and the per-plate layout starts after them; the grid bin, picture frame and vase dialogs
  now divide their mm geometry by 1000 when placing (the JS placeParts) instead of creating raw-mm parts. Open: the
  print stage's live bed and storing the plate count with the model.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 61

- `FP14.modelcraft.61`: the grid bin dialog's **preview and plan show the per-plate offsets** (0.14 MW.474): when One piece
  per plate is on with Split, the built parts are cloned and shifted by the same layout before the preview and plan are
  drawn. Open: the print stage's live bed, counting plates already in use, storing the plate count with the model.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 60

- `FP14.modelcraft.60`: the grid bin's **One piece per plate** option (0.14 MW.474): a `per_plate` checkbox under Split
  (serde default so older saved settings still load); on Make the split pieces are laid out one in the middle of a
  bed-sized plate each (plates in a row to the right, plateStep = bedW + max(30, 20 %)), an oversize piece beside the
  plates, using the dialog's Bed width/depth; preview/plan keep their own offsets. Open: the print stage's live bed and
  the count of plates already in use (the layout starts at plate 0).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 59

- `FP14.modelcraft.59`: **drag for letters and kept shapes** from the Shapes shelf (0.14 MW.445): letters are now 36 px
  clickable/draggable tiles, and each kept shape has a ⠿ drag handle; dragging starts `shapes-drag:letter:<ch>` (typed
  letter sizes when chosen) or `shapes-drag:mine:<id>` (the kept clip), which sets the Shapes tool state and uses the
  same drop path through the Shapes tool at the pointer, restoring the previous tool.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 58

- `FP14.modelcraft.58`: **drag from the Shapes shelf** (0.14 MW.445): dragging a recipe or starter tile starts a placement
  (the tile sets the Shapes tool state, switches to the Shapes tool, remembers the previous tool); releasing over the
  view runs the Shapes tool at the drop point (snap and place through its `down`), then returns to the previous tool;
  dragging outside cancels. Open: dragging letters and kept shapes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 57

- `FP14.modelcraft.57`: **dialog settings and My shapes persistence** (0.14): `McSet` gains `extras` (carried in settings.json
  as `modelcraft.extras`, the counterpart of the JS localStorage keys, merged from the open ModelView's `ui_prefs`);
  the grid bin, picture frame, vase and Shapes panel state (serde derive) and the My shapes store are saved there each
  frame and restored when a dialog or the shelf opens; `cc-ui-egui` depends on serde (Cargo.lock updated). Open: the
  grid bin per-piece bed option.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 56

- `FP14.modelcraft.56`: the vase profile canvas gains **add a point on the line** (0.13 MW.101): a click on the polyline
  (within 12 px of the interpolated radius, up to 12 points) inserts a point between its two sorted neighbours; the
  points text field follows. Open: the turnable vase preview and localStorage settings.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 55

- `FP14.modelcraft.55`: the vase dialog's **drawn-profile canvas editor** (0.13 MW.101): the fraction/radius profile is
  drawn in a 220×200 box with axes and a polyline; dragging a point changes its radius (endpoints keep f = 0/1),
  double-clicking a point removes it while more than 3 remain; the points text field follows every change. Open: adding
  a point on the line, the turnable preview and localStorage settings.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 54

- `FP14.modelcraft.54`: the dialogs' **pointer-turn previews** (grid bin, picture frame, vase): `mcpreview::draw` now
  takes the dialogs' ids, tracks yaw/pitch in memory, turns on drag, projects orthographically and draws the triangles
  depth-sorted with flat shading (no backface cull). Open: localStorage settings and the grid bin per-piece bed option.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 53

- `FP14.modelcraft.53`: the grid bin **baseplate plan canvas** (0.13 MW.102): the built baseplate pieces are drawn in
  plan (their xy boxes, scaled to the extents, numbered like the JS plan) beside the preview picture. Open: the
  pointer-turn preview, localStorage settings, the per-piece bed option.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 52

- `FP14.modelcraft.52`: **dialog preview pictures** (0.13/0.14): `mcpreview` draws the built triangles' icon faces (same
  flat-shaded look as the Shapes shelf) in a 300 × 150 box inside the grid bin, picture frame and vase dialogs. Open: the
  pointer-turn and plan canvases, localStorage settings, the grid bin per-piece bed option.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 51

- `FP14.modelcraft.51`: **My shapes rename and tool placement** (0.14 MW.445): `shapes-mine-rename:<id>` renames a kept
  shape from the panel's name field (with a ✎ button beside ×); `Tools` carries `shapes_mine`/`shapes_mine_name` and the
  Shapes tool pastes the kept clip at the click with its box centred in one undo step; the tool test covers the kept
  shape as well as box, starter and letter. Open: browser localStorage persistence and drag from the panel.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 50

- `FP14.modelcraft.50`: **My shapes** in the Shapes shelf (0.14 MW.445): a session store (`SessionMine` implementing
  shapesextra's MineStorage); Keep selection copies the selected placements with `copy_clip` under the typed name; the
  My shapes tab lists them (pick/delete); Insert pastes the kept clip at the view middle with its box centred through
  `paste_clip` in one undo step; the JS localStorage store, rename and tool placement of kept shapes are open.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 49

- `FP14.modelcraft.49`: the Shapes shelf's **icon pictures** (0.14 MW.445): each recipe and starter is drawn as a 52 px
  clickable tile from `shapesplace::icon_faces` (flat-shaded faces, a selection border), the label underneath, and the
  letters are larger buttons. Open: drag from the panel and My shapes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 48

- `FP14.modelcraft.48`: the Vase dialog's **drawn profile entry and outline picker** (0.13 MW.101): a text field of
  fraction:radius pairs used when the body is drawn (refused as profile when unreadable), and `vase-pick-outline` takes a
  selected face's outer loop (mm) as the outline and sets the cross-section to outline; errors for a missing outline.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 47

- `FP14.modelcraft.47`: the **Shapes tool places letters and starter models** (0.14 MW.445): ShapesTool reads the panel's
  chosen kind (recipe / letter / starter), places a letter through `text3d::text_def` (centred by its bounding box, the
  typed height/depth) or a starter as a group of its parts on the clicked ground/face, snapping and along the face
  normal, one undo step and selection; Tools carries shapes_kind/shapes_letter/shapes_start and the panel picks feed
  them; `cc-m3d-tools` now depends on `cc-io-m3d` (Cargo.lock updated). Tool test extended with a starter and letter.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 46

- `FP14.modelcraft.46`: the Shapes shelf's **letters and starter models** (0.14 MW.445): the panel gains the Letters and
  Starters tabs, the A–Z/0–9 list with Height/Depth sizes, the five starters, and Insert places a letter as a text3d solid
  (`text_def`, one undo step) or a starter as a group of its mesh parts; panel actions shapes-letter and shapes-start.
  Open: drag from the panel, tool placement of letters/starters, My shapes and icon pictures.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 45

- `FP14.modelcraft.45`: the **Shapes tool** (0.14 MW.445): `cc_m3d_tools::ShapesTool` in the tool list (32) — a click on
  the ground or a face snaps there, stands the chosen recipe along the face normal (toward the viewer), places it as a
  group in one undo step and selects it; the shelf panel's pick and sizes feed `Tools::shapes_id`/`shapes_sizes`; a
  palette and toolbar entry, the `sh.*`/`ui.tool.shapes` catalog strings, and a click test. Open: letters, starter
  models, My shapes, icon pictures, drag from the panel and text3d letter solids.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 44

- `FP14.modelcraft.44`: the **Shapes shelf panel** (0.14 MW.445): `mcshapes.rs`, `model.edit=shapes`, `shapes-pick`,
  `shapes-cancel` and `shapes-insert`; the basic/flat/building groups, search over names and ids, the recipe list, the
  sizes of the chosen recipe (typed lengths, ratios as percent, integer counts) and Insert at the view middle with
  `make_shape` and the placing matrix, as a group definition in one undo step. Open: the click-on-view/drag tool, the
  letters and starter models, My shapes, the icon pictures and text3d letter solids.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 43

- `FP14.modelcraft.43`: the wood joint dialog's **side picture** (0.13 MW.106): the host and tongue rectangles seen along
  the seat's v axis, the tenon and the pocket drawn from the current figures and joint, fitted into the dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 42

- `FP14.modelcraft.42`: the remaining **vase assertions** (0.13 MW.101): the polygon-8-to-round twist-90 case (mouth ring
  of 96 at radius ~35, turned a quarter), the star case (closed, thinnest under the wall at the tips, a star mouth for
  the lip), ribs/rings/diamond patterns closed with the ribs wall check, and the star and plain lids; extended in
  `m3d/tests/vase.rs`.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 41

- `FP14.modelcraft.41`: the **Wood joint dialog** (0.13 MW.106): `mcwoodjoint.rs`, `model.edit=woodjoint` (and
  `wood-joint`), `woodjoint-swap`, `woodjoint-cancel` and `woodjoint-make`; exactly two selected solids and the seat
  found through `findSeat`, start figures from the seat and the thickness probe, Kind (tenon/housing/rebate), shoulders
  (one or four), length/depth, Through, gap and bottom gap; the stats line and refusal codes; Swap re-runs the seat
  search with the other tongue; Make replaces both boards by new group definitions from the joint triangles in one undo
  step and prints `wj.done.*`. Open: the SVG side picture.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 40

- `FP14.modelcraft.40`: the wood joint **solids** (0.13 MW.106 `jointSolids`): `io_m3d::woodjoint_solid` builds the tongue
  from the seat and shoulders, probes the other board's thickness, adds the tongue and cuts the pocket (gap, bottomGap,
  through), tests whether the pocket splits the board, and reports the added/removed volumes and stats; the JS
  jointSolids assertions are ported in `io-m3d/tests/wood_joint_solid.rs` (rail/leg tenon, gap, bottomGap, through,
  too-big/too-long/bad, housing, not-edge, splits, turned and far, shelf/side). Open: non-rectangular shoulders (the
  CrossSection offset is not in the kernel), the wood joint dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 39

- `FP14.modelcraft.39`: the wood joint **seat** (0.13 MW.106): `cc_m3d::woodjoint::find_seat` with flat sides (connected
  coplanar triangles and boundary loops), candidate seats, the frame and outlines, the turned-rectangle frame, the
  ambiguous/swapped tongue choice and the refusal codes apart/not-flat/overlap/open/no-swap; `SeatOps` reports the
  overlap through `ManifoldBool`; the JS findSeat assertions ported. Open: `jointSolids` and the wood joint dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 38

- `FP14.modelcraft.38`: the **Vase and pot dialog** (0.13 MW.101): `mcvase.rs`, `model.edit=vase`, `vase-cancel` and
  `vase-make`; body, height/width, foot/mouth widths, cross-section and top section (sides, rounding, star/wave),
  twist, pattern, wall/floor, drain holes (middle/ring/circle/start), foot height/inset, saucer and lid options; the
  size, thinnest/overhang/held lines; Make builds through `vase_solid` + `saucer_solid` + `lid_solid` with
  `ManifoldBool`, lifts the vase by the saucer floor and places the lid beside it, one undo step. Open: the
  drawn-profile editor, outline picking, the turnable preview canvas and localStorage settings.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 37

- `FP14.modelcraft.37`: the vase **drain-hole cuts** (0.13 MW.101) through `ManifoldBool`: three 8 mm holes drop the
  volume, the middle + 6-hole ring at 35 mm, start angle 30, 25×10 on a 40 circle left out for neighbours, a big middle
  hole leaving the ring out, a circle beyond the floor, >25 refused, nothing-fits refused, the old forms equal to the
  new ones, plan-only unchanged, and the no-ops cut refusal; ported in `io-m3d/tests/vase_csg.rs`. Open: the vase dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 36

- `FP14.modelcraft.36`: the vase's **saucer and lid** (0.13 MW.101): `saucer_solid` (the floor `gap` wider than the foot,
  wall/floor/rim/flare, inner and innerTop rings) and `lid_solid` (the lip inside the mouth, plate, cap, optional knob,
  solid-vase and lip-depth refusals); the JS saucer/lid assertions extended in `m3d/tests/vase.rs`. Open: the hole-cut
  CSG assertions and the vase dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 35

- `FP14.modelcraft.35`: the **vaseSolid mesh** (0.13 MW.101): `vase_solid` with the outer rings, foot bevel/recess,
  hollow inner rings (wall offset corrected by the profile slope), patterns ribs/rings/diamond and twist, the measured
  thinnest wall against the outer skin, overhang, the drain holes planned and cut through `BoolOps`, stats and rings;
  the base mesh cases (belly/straight/ribs/diamond/foot/solid) and refusals from the JS test ported. Open: the hole-cut
  CSG assertions, saucerSolid and lidSolid, the vase dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 34

- `FP14.modelcraft.34`: the vase's **drain-hole layout** (0.13 MW.101): `normalize_holes` (current {mid, midDia, count,
  dia, circle, start} and the older {count, dia} form; count 1 is the middle hole; more than 25 refused) and
  `plan_holes` (the middle hole first, the ring every 360/count degrees from the start angle at the typed or automatic
  circle, leaving holes out with reason edge/middle/neighbour, returning the asked count, made holes, left-outs, min
  radius and circle); the JS hole-layout assertions extended in `m3d/tests/vase.rs`. Open: vaseSolid's mesh, the cut of
  the holes, saucerSolid and lidSolid.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 33

- `FP14.modelcraft.33`: the vase and pot **body profile and sections** (0.13 MW.101): `cc_m3d::vase` with BODIES,
  SECTIONS, PATTERNS, `max_rows`, the Fritsch–Carlson monotone body profile (straight/cone/barrel/belly/tulip/bottle/
  drawn with 3–12 points, points held at wall + 1 and said so), sampling at the rows and the widest control point, the
  cross-sections (round, polygon, star, wave, outline turned round its middle, twice-crossed outline refused) and
  `offset_ring` mitres; the JS body/section assertions ported. Open: vaseSolid's rings/patterns mesh, drain holes,
  saucerSolid and lidSolid.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 32

- `FP14.modelcraft.32`: the **Picture frame dialog** (0.14 MW.463): `mcpframe.rs`, `model.edit=picture-frame` (and
  `pframe`), `pframe-cancel` and `pframe-make`; the paper size choice, picture, outline, corner radius, moulding
  profile/size/edge, rabbet, overhang limit, tabs/hang/split fields; the size line and the flattened/bridge warnings;
  refusals in words; Make builds through `ManifoldBool` (tabs, hang, split) and places the frame or the four pieces laid
  apart in one undo step. Also adds the JS action aliases `picture-frame` and `grid-bin`. Open: the turnable preview
  canvas and localStorage settings.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 31

- `FP14.modelcraft.31`: the **Grid bin and baseplate dialog** (0.13 MW.102): `mcgridbin.rs`, `model.edit=gridbin`,
  `gridbin-cancel` and `gridbin-make`; kinds Bin/Open box/Baseplate with their fields, the Fit page (clearance and hole
  sizes, Reset), the size line and baseplate pieces line, refusals in words; Make builds through `ManifoldBool` and
  places each solid in one undo step (group definitions from `mesh_def`, mesh over the group triangle cap), selecting
  the placed parts and printing the JS done line. Open: the turnable preview and plan canvases, saved settings,
  per-piece bed option.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 30

- `FP14.modelcraft.30`: the picture frame's **split** (0.14 MW.463 `splitFrame`): the four mitred pieces (rect/rounded,
  arch and oval cut families with their half-planes), pegs on one piece and sockets in the next cut and joined through
  `BoolOps`, the key places and radius, the pieces laid apart by the gap, split stats; the JS split test ported for all
  four outlines in `io-m3d/tests/pictureframe_split.rs`. Open: the picture frame dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 29

- `FP14.modelcraft.29`: the picture frame's **turn tabs and keyhole hanging slot** (0.14 MW.463): `frame_solid_ops` takes
  the `BoolOps` pair, `FrameSpots` reports where the recesses are, `prism`/`cylinder` cutters and `tab_spots` follow the
  JS; the CSG assertions are ported in `io-m3d/tests/pictureframe_csg.rs`. Open: `split_frame` and the dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 28

- `FP14.modelcraft.28`: the picture frame **base** (0.14 MW.463): `cc_m3d::pictureframe` with the nine moulding
  profiles, the section (rabbet, edge treatments, overhang flattening, self-crossing check), the four outlines with
  offsets, `frame_solid` (skin, extent, volume, stats, triangle cap), `paper_size` and `simple_polygon`; the base part
  of the JS test ported (all 180 profile × outline × edge frames, known volumes and sizes, flags, refusals). Open: turn
  tabs, the hanging keyhole and `split_frame` (the cut/join booleans), and the dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 27

- `FP14.modelcraft.27`: the grid bin/baseplate **solids** (0.13 MW.102): `cc_m3d::gridbin::bin_solid` and
  `baseplate_solids` behind a `BoolOps` join/cut trait (bins with lip, scoop, shelf, compartments and holes; baseplates
  with floors, holes, margins, bed splitting and tabs/sockets), stats and the JS refusal codes; the manifold wrapper
  `cc_io_m3d::gridbin_bool::ManifoldBool`; the CSG half of the JS test ported in `io-m3d/tests/gridbin_solid.rs`. Open:
  the dialog and a few remaining JS test assertions (union overlap checks, the 12×12 size-limit case).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 26

- `FP14.modelcraft.26`: the grid bin/baseplate **cutters and split** (0.13 MW.102): `split_cells` (fewest pieces to fit the
  bed, margins and tabs), `margin_of` (0–30, number or sides), `prism_yz`, `hole_skin` (magnet/screw/both holes),
  `plate_hole`, `dove` (tab and socket trapezoids) and `cell_cut` (a baseplate socket cutter); the split/margin tests
  and closed-skin checks extended in `m3d/tests/gridbin.rs`. Open: binSolid/baseplateSolids with the join/cut booleans.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 25

- `FP14.modelcraft.25`: the grid bin/baseplate **layout** (0.13 MW.102): `cc_m3d::gridbin` with the 42 mm GRID table,
  cleanFit's clamped fit values, rounded-rectangle and circle rings, the foot/socket/lip heights, half widths and levels,
  fitClearances, loft skins, volume and extent; the table/fit/ring/clearance assertions of the JS test ported. Open:
  binSolid and baseplateSolids (the join/cut booleans), plate holes/tabs and the dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 24

- `FP14.modelcraft.24`: the Shapes shelf's **extras** (0.14 MW.445, lane 3): `cc_m3d::shapesextra` with the 36 letters
  and digits and their sizes, five starter models (name tag, key ring, phone stand, small house, pot) as parts with
  their placing matrices and as one picture solid, the convex picture outline (`hull2`), and My shapes in the browser
  store (clean names, clip checks, 1.5 MB cap, 60 kept, damaged entries dropped, load/keep/rename/delete); the JS
  lane-3 test ported. Open: the text3d letter solids and the shelf panel/tool.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 23

- `FP14.modelcraft.23`: the Shapes shelf **placing maths** (0.14 MW.445, lane 2): `cc_m3d::shapesplace` with the mesh
  from a recipe, the column-major placing matrix (a shape standing on a point along a normal, x following a hint,
  never mirrored), the small picture's faces (Newell normals, front faces only, shade, box fitted to 0..1) and typed
  sizes (unreadable ones named, values clamped); the JS lane-2 test ported.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 22

- `FP14.modelcraft.22`: the **Shapes shelf recipes** (0.14 MW.445, lane 1): `cc_m3d::shapeshelf` with the 42 basic,
  flat and building recipes (boxes, turned forms, frames, stars, gears, letters' flats, stairs, arches, columns,
  ziggurats, I-beams), each with its named sizes, limits and defaults; `clamp_sizes`, `make_shape` and `solid_check`
  (closed, outward, finite, no collapsed face); the JS lane-1 test ported. Open: placement math, shelf panel and the
  letters/starters/My shapes lane.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 21

- `FP14.modelcraft.21`: the ModelCraft toolbar's Modify group gains **Set face angle** and **Freehand** entries (the
  palette rows were the only way to pick them); titles come from the merged `ui.tool.*` strings.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 20

- `FP14.modelcraft.20`: the **Set face angle tool** (0.14 `face-angle-tool.js`): pick a face (a single selected face starts
  picked), the offered lowest edge or the nearest edge as hinge, pointer turn preview, click to set, or type an angle,
  pitch or change at once (a new `ToolImpl::raw_value` hook reads it before the length parser), one undo step, the
  refusal words on the message and tip lines; palette row, JS message strings in the catalog and a tool test.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 19

- `FP14.modelcraft.19`: **Set face angle** geometry (0.14 MW.505): `cc_m3d::faceangle` with angle/pitch parsing, angle
  from level, offered hinge, the plan that moves the face's corners to where the turned plane meets the neighbor planes
  at each corner, flatness/curved/coplanar/hinge checks, vanish, inside-out, edge-lost, self-crossing and solid-crossing
  refusals, and no change when refused; the JS `face-angle-test.mjs` ported. Open: the FaceAngle tool itself.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 18

- `FP14.modelcraft.18`: the **Cut list panel** (0.14 `cut-list-panel.js`) in `mccutlist.rs`: whole model or selection
  scope, settings (Look inside levels, Lumber names, sheet thickness, sheet size, stock lengths, waste, prices), the
  boards/sheets/to-buy/totals tables with notes and click-a-line-to-select, Copy (TSV), Save as CSV
  (`pending_save`), Close and Place in the model as 3D text; `model.edit=cut-list` plus `cutl-*` actions and a module
  test. Open: settings persistence under the model file's `addons.cutlist`.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 17

- `FP14.modelcraft.17`: the **cut list** engine (0.14 MW.247): `cc_m3d::cutlist` with `lumber-sizes.js`'s 17 named
  sizes, `read_parts` (boxes in each part's own axes, folders, Look inside groups, hidden placements/tags, material by
  painted area), `group_parts`, `cut_report` (boards, sheet goods, board feet nominal/measured, sticks and over-length
  pieces, sheets to buy, waste, prices, totals and materials), `cut_csv` and text helpers; `cut-list-test.mjs` ported.
  Open: the Cut list panel and its settings/commands, Place text.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 16

- `FP14.modelcraft.16`: the IFC export's status line (0.14 `export-ui.js`): after an IFC export, `bc.export` lists the
  written elements as their `bc.count.*` class words and the generic elements (`mcact::ifc_export_message`, unit test).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 15

- `FP14.modelcraft.15`: variable names **complete in the value box** while typing (Tab takes the first match; a clickable
  list shows over the view; a word that reads as a unit is left alone) and the Variables panel's **Last used** column
  fills from the value box and the length fields.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 14

- `FP14.modelcraft.14`: the Freehand tool's **options panel** (Smoothing 1–10, Pull up after drawing, Snap; shown over
  the view while the tool is on, editing `Tools::freehand`) and the **Pull up hand-off**: a closed stroke with Pull up
  on hands its new face to Push/Pull (`PushTool::begin_face`, queued after the event), which then follows the pointer
  or takes a typed height.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 13

- `FP14.modelcraft.13`: the **Soften edges preview** is drawn: `model3d::scene_of_with` takes definition overrides and
  the ModelCraft view rebuilds its scene from `shadow_defs` while the panel is open, whenever the model or the angle,
  Smooth shading or Edges in one plane changes; closing the panel restores the model's own definitions.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 12

- `FP14.modelcraft.12`: **Variables and lencalc** (0.14 MW.274; also the 0.7 arithmetic `lencalc.js`): `cc_m3d::lencalc`
  (typed-length arithmetic tokenizer/parser, functions, refusal codes, Unicode nameKey), `cc_m3d::variables` (name rules,
  evalAll order and loops, lookup, closest, usedIn, add/set/rename/remove/importRows, CSV), the model's optional
  `variables` key (saved, cleaned on load, reset, undo), arithmetic and variable names in `cc_m3d_tools::units`
  `parseLength`/`parseValue` (and the km/um/yd/mi/mil suffixes), the value box and ModelCraft length fields reading the
  model's names, and the Variables panel (`mcvars.rs`; `model.edit=variables` plus `vars-*` actions; module test). The JS
  `test-variables.mjs` is ported in `m3d-tools/tests/variables.rs`. Open: the completion list/preview while typing and
  the last-used column.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 11

- `FP14.modelcraft.11`: the **Freehand tool** (0.14 `freehand-tool.js`) in `cc_m3d_tools`: press and drag on the ground,
  the moved axes or a flat face, the plane fixed by the first point, the stroke fitted (line, circle, closed or open
  smooth curve) and placed with the JS undo label and done messages, a closed curve's face selected; palette row and
  catalog strings; test `freehand_stroke_draws`. Open: the Smoothing / Pull up / Snap options panel (defaults used) and
  the Pull up hand-off to Push/Pull.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 10

- `FP14.modelcraft.10`: **Soften edges** complete in the model and panel — `cc_m3d::soften` (`soften_targets`,
  `soften_prep`, `soften_plan`, `shadow_defs`, `write_soften`) with the JS panel counts/preview/write/undo/coplanar
  tests, and `mcsoften.rs` (`model.edit=soften-edges`, `softp-apply:{deg,smooth,coplanar}`, `softp-cancel`, angle
  slider, Smooth shading, Edges in one plane, count and notes, Apply one undo step; Entity info's Slider… link; the
  selection is cleared and restored). Open: the view does not paint the preview copies yet; no mesh-object branch (the
  kernel has no mesh object).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 9

- `FP14.modelcraft.9`: the **Model report panel** (0.14 `model-report-panel.js`) in `mcmodelreport.rs`: whole model or
  captured selection scope, grouping by tag/material/component, Count hidden things, the live table with units, click a
  line to select its refs, Copy (tab-separated) and Save as CSV (`pending_save`, UTF-8 BOM), the note lines and close;
  `model.edit=model-report` plus `report-*` actions and module tests.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 8

- `FP14.modelcraft.8`: **Wrap** finished — `cc_m3d::wrap` collects the selected objects' triangles in the open group's
  coordinates and places the hull/box as one new solid face group (mesh-def, coplanar merge, closed and volume check,
  30° soften; keep or replace the originals and their dead edges), and `mcwrap.rs` is the dialog (`model.edit=wrap`,
  `wrap-apply:{shape,margin,keep}`, `wrap-cancel`) with the hull/box stats line and length margin; tests from the JS
  placement checks. Open: Wrap's toolbar/menu row and the JS mesh fallback for very large hulls.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 7

- `FP14.modelcraft.7`: Entity info's **Building class** and **Status** pickers (0.14 `building-class-ui.js`): shown for one
  or several selected groups/components under Tag, mixed/plain/none choices, `bc.*` words, one undo step per choice
  through `model.edit=class`; the `bc.cleared` status uses the plural entry; `explode-curve` matches the JS action id and
  `weld-edges` is accepted beside `weld`.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 6

- `FP14.modelcraft.6`: `model.edit=weld` and `model.edit=explode` (0.14 `soften-panel.js`'s Weld edges / Explode curve on
  the selected edges: one undo step, the selection becomes the resulting edges, the reference's status words), with
  `weld_and_explode_actions` in `mcact`'s tests.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 5

- `FP14.modelcraft.5`: `cc_m3d::weld` — Weld edges and Explode curve (0.14 MW.237 `soften-weld.js`): join end-to-end
  edges into one curve per chain (rings too), leave branches, take curve tags off whole touched curves; the JS checks
  ported; the Soften panel's planning and preview are open.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 4

- `FP14.modelcraft.4`: `cc_m3d::freehand` — turning a hand-drawn stroke into a line, circle or smooth curve with few
  points (0.14 MW.347 `freehand.js`), with the JS fitting test ported; the Freehand tool is open.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 3

- `FP14.modelcraft.3`: `cc_m3d::hull` — the convex hull and axis-aligned box of a point cloud (0.13 MW.105
  `convex-hull.js`), ported function for function with its known-answer test; Wrap's dialog and placement are open.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 2

- `FP14.modelcraft.2`: ModelCraft 0.14.0's English help topics (110: the 61 the 0.5 tree lacked, including the 0.12.1 and
  0.14.0 additions, and the 49 existing ones brought to the 0.14.0 text) compiled into `help_files.rs`; ModelCraft
  0.14.0's en and es-MX language catalogs merged into `assets/lang/modelcraft/` (all missing keys added: 6,979 en,
  5,814 es-MX; 0.5 keys keep their 0.5 text).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 1

- `FP14.modelcraft.1`: ModelCraft's **building class and status** on groups and components (0.14.0
  `building-class.js`): the 13 classes and 3 statuses, cleaned on load, saved with the placement only when set, copied
  and undone with it; IFC4 export writes the matching element (`IFCWALL` …), its `Status` in the common property set,
  its measured `BaseQuantities` (area, volume, and length/thickness/height only for upright square blocks), and a folder
  of classed groups as its groups; `export_ifc_report` returns the text and the counts.
- **Model report** (0.14.0 `model-report.js`): `cc_m3d::report` counts area, volume, groups, components, meshes, open
  shapes and loose faces by tag, material or component, with hidden handling, selection scope, inherited tags, refs and
  CSV/tab output; `model.edit=report:<by>[|count]` and `model.report` print it.
- Commands `model.edit=class:<sel>|<cls>|<status>`, lang keys `bc.*` and `mrep.*` in en and es-MX (Spanish written for
  this port), tests ported from `test-modelcraft-report.mjs` and `test-modelcraft-bclass.mjs` plus the IFC export
  checks. Plan and the remaining slices: `docs/forward-port-modelcraft-0.14.md`.
## 2026-12-14 — BimCraft 0.14.0 forward-port: shared engines, curtains, snap, daylight, energy, full catalog/help, MEP pipe specs, duct sizing, fixtures, network, carriers, spools solar PV, development appraisal and ASCE 7 structure loads wiring helpers and electrical wire and MEP flow, climate, electrical loads, carbon factors/engine and carbon model core, MEP connection helpers and carbon IFC reader/writer model wrapper and energy U-values and electrical device reads daylight geometry gatherRooms, gatherEnergy energy setup command and daylight/carbon panel commands and MEP equipment, OEM families and OEM model read/write and equipmentItem and equipment read/schedule and port writing, types/sets/removal and placement and changeEquipment and MEP systems and equipment kind replacement and wind/seismic values and steel stair shape and pipe tables and BR/ACR pipes wrapper and ports and run following the router the network router the reroute planner, the steel stair build, the MEP run model read/write and the MEP run layout engine and the pipe-spec/family model store, MEP-against-structure openings, the run part writer geometry/types, its element/pset/port writer, the port plumbing, the planning/fingerprint/write loop, regenMep, the run operations, run schedules and the drainage/slope modules and the drain plan/sizing/reslope wrappers, the Connections check, fuel-gas sizing and the flex/standard/loose-fittings modules, spool sheets, the model's spool sheets and photometry with the duct cut list of the model, the shared PCF interop crate PCF in and out of the pipe runs, and the calculation units, the MEP results as Problems and cable fills with carrier problems, HVAC line sets with capacities and routing, the HVAC equipment pack, the plant pack with its property sets, line-set planning, the underfloor-loop read half with the loose-loop check, the UFH geometry core and the UFH loop planner, gravity drainage, the domestic water supply, the refrigerant lines, the route-systems adapter, fee against time, the heating manifold zone, the 3D MEP router adapter, the 2D drawing import, the PV yearly yield, the PV shading, the fire weather index, the future climate EPW morphing and the climate futures data pack (FP14.bimcraft.1–104, 201–234)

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
- **Steel stair build** (FP14.bimcraft.58): `cc_bim::steel_stair` (`app/steelstair/steelstair.js`: `build` parts, welds,
  flights, landings, rails, steps and stats; stringer floor/plumb end-cut planes; landing posts on base plates with
  anchor holes; `cutList`/`cutListCsv`; `treadDetail`; `bimElement`).
  Tests: `cc_bim --lib` 139 passed (93 new).
- **MEP run model read/write** (FP14.bimcraft.59): `cc_bim::mep_model` (`app/mep-model.js`: `readRuns` over
  `CadCraft_MepRun` with untrusted JSON checked, `writeDef`/`instText`/`relabel`/`setRunIn`, `sectionOf` with flexible
  round duct and carrier minimum, `carrierOf`/`ductTypeOf`/`inlineFits`, `runDefaults`/`drainMinimum`, `syncMepData` of
  the project's pipe specs and families).
  Tests: `cc_bim --lib` 142 passed (101 new).
- **MEP run layout engine** (FP14.bimcraft.60): `cc_bim::mep_layout` (`app/mep-model.js`: `mepLayout` segments,
  elbows, tees/wyes, reducers, valves and their ports; `runVertices` with slope; width sides and bend radius;
  `mep.err.points`/`back`/`short` with `detail`/`valve`).
  Tests: `cc_bim --lib` 144 passed (103 new).
- **Pipe specs and families in the model** (FP14.bimcraft.61): `cc_bim::pipe_specs_model`
  (`app/mep/pipe-specs-model.js`: `specUse`/`familyUse` counts, `saveSpecs`/`saveFamily`/`removeFamily` with the
  in-use refusals, the project's `CadCraft_MepPipeSpecs` psets and the storeys to remake). Also fixes the `storey_of`
  lookups in the MEP reads (`mep_model`, `mep_equipment`, `mep_ports`, `res_elec`): they used `id as u64` against the
  map's `id_key` keys, so run and equipment storeys were always null.
  Tests: `cc_bim --lib` 146 passed (105 new).
- **MEP against the structure** (FP14.bimcraft.62): `cc_bim::mep_structure` (`app/mep/structure.js`: clash sets and
  `setKeys`, soft `clearances` from triangles, `openings` where a run's centre line crosses walls and slabs,
  `openingsCsv` and BCF `openingTopics`).
  Tests: `cc_bim --lib` 147 passed (106 new).
- **MEP run part writer: geometry and types** (FP14.bimcraft.63): `cc_bim::mep_write` (`app/mep-model.js` writer half:
  `profileFor`/`ovalOutline`/`outlinePts`, `bodyOf`/`inlineBody`/`loft` swept solids and meshes, `typeOf`,
  `specSegmentType`, `inlineDef`, `portsOfParts`, `sameSec`, `hexRgb`).
  Tests: `cc_bim --lib` 148 passed (107 new).
- **MEP run part writer** (FP14.bimcraft.64): `cc_bim::mep_write::write_part` (`app/mep-model.js` `writePart`: element
  lines in IFC4/IFC2X3, placement under the storey, Body/Axis representations, surface style, type/spec-type relation,
  material, `CadCraft_Pipe`/`Duct`/`Valve`/`MepFitting` and spec psets, QTO, distribution ports and nests).
  Tests: `cc_bim --lib` 149 passed (108 new).
- **MEP port plumbing and `along`** (FP14.bimcraft.65): `cc_bim::mep_write` (`connectedPorts`, `portAt`/`portOwner`,
  `placeIn`, `readFixturePorts` over `CadCraft_Connector`, `linkTouching`, `joinPorts`, `connectPorts`, `along`,
  `runLength`).
  Tests: `cc_bim --lib` 150 passed (109 new).
- **MEP run planning, fingerprint and writeChanged** (FP14.bimcraft.66): `cc_bim::mep_write` (`planLayout` with spool
  cuts/breaks, `refuseLayout` with `mep.err.short.at` fills, `fingerprint` as the JS JSON string hashed FNV-1a,
  `writeChanged` writing changed runs' parts/aggregates/spool psets/QTO/Layout/system assignment).
  Tests: `cc_bim --lib` 151 passed (110 new).
- **MEP regenMep** (FP14.bimcraft.67): `cc_bim::mep_write` (`regen_mep`: equipment-fixed ends moved to their ports via
  `mep_follow` or re-routed via `mep_reroute`, open ends with `OpenWhy` and notes, `take_mep_notes`, `make_run_element`).
  Tests: `cc_bim --lib` 152 passed (111 new).
- **MEP run operations** (FP14.bimcraft.68): `cc_bim::mep_write` (`place_run_in`, `change_run`, `remove_runs`, `add_valve`,
  `set_regulator_kpa`, `remove_valve`, `replace_valve`; `run_from_json`/`apply_run_json`; `regen_mep_opt`).
  Tests: `cc_bim --lib` 153 passed (112 new).
- **MEP run schedules** (FP14.bimcraft.69): `cc_bim::mep_write::run_schedules` (pipe, duct and fitting rows with counts,
  lengths, duct areas, `pipeSize` records and part ids).
  Tests: `cc_bim --lib` 154 passed (113 new).
- **MEP drainage and slope modules** (FP14.bimcraft.70): `cc_bim::mep_drainage` (`capacity`, `smallest_size`,
  `drain_network`, `upstream_first`, `MAIN_MIN_DN`) and `cc_bim::mep_slope` (`horiz_len`, `vertex_heights`,
  `end_heights`, `slope_of_ends`, `with_slope`, `with_end_heights`, `height_along`, `reslope`).
  Tests: `cc_bim --lib` 156 passed (115 new).
- **MEP drain plan, sizing and reslope wrappers** (FP14.bimcraft.71): `cc_bim::mep_write` (`drain_plan`, `size_drains`,
  `plan_reslope`, `reslope_drains`).
  Tests: `cc_bim --lib` 157 passed (116 new).
- **MEP Connections check with the run side** (FP14.bimcraft.72): `cc_bim::mep_check::check_connections` (open ports and
  ends with the move's reason, kind/system/size, fixed-gone, spec-fitting, family-gone/family-size, no-source).
  Tests: `cc_bim --lib` 158 passed (117 new).
- **Fuel-gas pipe sizing** (FP14.bimcraft.73): `cc_bim::mep_gas` (flow equations, presets and gas factor, `TYPICAL`, and
  `size_gas` with zones behind regulators, longest-length sizing, path pressures, problems and proposals).
  Tests: `cc_bim --lib` 159 passed (118 new).
- **Flexible-duct limit, plumbing standard and loose fittings** (FP14.bimcraft.74): `cc_bim::mep_flex` (`flex_max`,
  `save_flex_max`), `cc_bim::mep_standard` (`read_model_standard`, `save_model_standard`), `cc_bim::mep_loose`
  (`find_loose`, `read_loose`, `remove_loose`), and `flex-long`/`loose` raised by `mep_check::check_connections`.
  Tests: `cc_bim --lib` 163 passed (122 new).
- **Spool sheets as PDF and CSV** (FP14.bimcraft.75): `cc_bim::mep_spool_sheet` (`spool_pdf`, `spool_csv_rows`).
  Tests: `cc_bim --lib` 164 passed (123 new).
- **Spool sheets of the model** (FP14.bimcraft.76): `cc_bim::mep_spools::spool_sheet` and `sheets_for` (cuts, fittings,
  welds, bill of materials and centre lines per spool).
  Tests: `cc_bim --lib` 165 passed (124 new).
- **Photometry and the model's duct cut list** (FP14.bimcraft.77): `cc_bim::mep_photometry` (IES LM-63 and EULUMDAT
  files, candela, direct illuminance, grid, statistics, target checks, CSV/heat map, lighting report) and
  `cc_bim::mep_spools::duct_cut_list_of`.
  Tests: `cc_bim --lib` 167 passed (126 new).
- **Shared PCF interop** (FP14.bimcraft.78): new shared crate `lib/interop` (`cc-interop`, layer 3):
  `cc_interop::pcf` (`read_pcf`, `write_pcf`, `connect`, `length_of`, `component_rule`, `clean`, `fmt`, the PCF model).
  Tests: `cc_interop --lib` 1 passed; `cc_bim --lib` 167 passed (unchanged).
- **PCF in and out of the pipe runs** (FP14.bimcraft.79): `cc_bim::mep_pcf` (`export_pcf`, `import_pcf`, `dn_of_nps`,
  `nps_of_dn`) over `cc-interop`.
  Tests: `cc_bim --lib` 168 passed (127 new); `cc_interop --lib` 1 passed (unchanged).
- **Calc units and MEP problems** (FP14.bimcraft.80): `cc_bim::mep_calc_units` (value, mark, show, field, read,
  duct_size_text) and `cc_bim::mep_problems` (network, pipe, duct and lighting problems, the lighting note, the
  sprinkler helper).
  Tests: `cc_bim --lib` 170 passed (129 new).
- **Cable fills by carrier run and carrier problems** (FP14.bimcraft.81): `cc_bim::mep_carrier::fill_by_run` and
  `cc_bim::mep_problems::carrier_problems`.
  Tests: `cc_bim --lib` 171 passed (130 new).
- **HVAC line sets, capacities and routing** (FP14.bimcraft.82): `cc_bim::mep_hvac` (the line-set table and its
  clean-up, capacities, tube choices, roleOf and routeBetween).
  Tests: `cc_bim --lib` 172 passed (131 new).
- **HVAC equipment pack** (FP14.bimcraft.83): the seven HVAC kinds (split-wall, split-cassette, split-ducted,
  split-outdoor, vrf-outdoor, refnet, fancoil) in `cc_bim::mep_equipment`.
  Tests: `cc_bim --lib` 173 passed (132 new).
- **Plant pack** (FP14.bimcraft.84): `cc_bim::mep_plant` (flows, pipe_for, water_size, clearances_of, plant_info,
  plant_sets) and `chiller-air`/`chiller-water`/`heatpump-aw` in `cc_bim::mep_equipment` with their property sets (and
  the VRF unit's `CadCraft_HvacPlant`).
  Tests: `cc_bim --lib` 175 passed (134 new).
- **Line-set planning** (FP14.bimcraft.85): `cc_bim::mep_hvac::plan_line_set` (the liquid and gas runs between two
  placed pieces: port pairing, downstream size, ACR class, route, refusals).
  Tests: `cc_bim --lib` 176 passed (135 new).
- **UFH loop reading half and the loose-loop check** (FP14.bimcraft.86): `cc_bim::mep_ufh_model` (`read_loops`,
  `pipe_of_size`, `size_text`, `ufh_defaults`) and `ufh-loose` in `cc_bim::mep_check`.
  Tests: `cc_bim --lib` 178 passed (137 new).
- **UFH geometry core** (FP14.bimcraft.87): `cc_bim::mep_ufh_geom` (in_poly, poly_area/room_area, clip_band/
  band_area, rect_seg_dist, tidy_path, bends_of, fillet_path, path_clash).
  Tests: `cc_bim --lib` 179 passed (138 new).
- **UFH planner** (FP14.bimcraft.88): `cc_bim::mep_ufh_geom::plan_ufh` (grid, flood, planar order, heap route
  search, lead offsets, feature lines, coil blocks/tree/cycle, join, retry loop, refusals; deterministic budget unit
  for the JS time budget).
  Tests: `cc_bim --lib` 180 passed (139 new).
- **Gravity drainage** (FP14.bimcraft.89): `cc_bim::mep_route_gravity` (`plan_drainage`, `gravity_tree`, `arc_of`,
  `slope_rise`) over `mep_route_network`; compared with the Node oracle of `mep-route/gravity.js`. Also fixes a
  parallel-test race in `mep_hvac` (the process-global line-set table).
  Tests: `cc_bim --lib` 181 passed (140 new).
- **Domestic water supply** (FP14.bimcraft.90): `cc_bim::mep_route_water` (`plan_water`, `boxes_of_runs`, `hot_from`)
  over `mep_route_network` and `mep_route`; compared with the Node oracle of `mep-route/water.js` (plain supply and
  recirculation loop).
  Tests: `cc_bim --lib` 182 passed (141 new).
- **Refrigerant lines** (FP14.bimcraft.91): `cc_bim::mep_route_refrigerant` (`plan_refrigerant` with branch kits,
  lengths, checks and heights; `lateral0`, `stacked_lateral`, `offset_path`, `lateral_at`, `port_lateral`) over
  `mep_route_network`; compared with the Node oracle of `mep-route/refrigerant.js`.
  Tests: `cc_bim --lib` 183 passed (142 new).
- **Route systems adapter** (FP14.bimcraft.92): `cc_bim::mep_route_systems` (`plan_drain`, `plan_water_systems`,
  `plan_refrigerant`, `drain_fixtures`, `water_fixtures`, `hot_ports`, `size_table`, `joint_spec`).
  Tests: `cc_bim --lib` 184 passed (143 new).
- **Fee against time** (FP14.bimcraft.93): `cc_bim::fee_time` (`Clock`, `totals`, `by_day`, `add_edit`, `to_csv`,
  `from_csv`, `merge_records`, `clean_record`, `day_of` over `cc-clock`); `cc-bim` depends on `cc-clock`.
  Tests: `cc_bim --lib` 185 passed (144 new).
- **Heating manifold zone** (FP14.bimcraft.94): `cc_bim::mep_manifold` (`plan_manifold`, `radiators_for`,
  `generators_for`; `connectManifold` waits on the model-ops layer).
  Tests: `cc_bim --lib` 186 passed (145 new).
- **3D MEP router adapter** (FP14.bimcraft.95): `cc_bim::mep_autoroute` (`plan_ducts`, `obstacles_from`,
  `to_plan_of`, `loads_of`; `place_network` waits on the model-ops layer); the duct network is checked against the
  Node oracle of `mep-route/network.js`.
  Tests: `cc_bim --lib` 187 passed (146 new).
- **Build 3D from a 2D drawing** (FP14.bimcraft.96): `cc_bim::mep_from2d` (`plan_from2d`, `record_of`,
  `entities_from_json`, `map_eq`, `ifc_guid`; `build_from2d` and `entities_from_model` wait on the model-ops layer and
  a DXF model reader); the plan is checked against the Node oracle of `app/mep/from2d.js`.
  Tests: `cc_bim --lib` 188 passed (147 new).
- **PV array yearly yield** (FP14.bimcraft.97): `cc_bim::pv_yield` (`yield_of`, `cell_temperature`, `module_dc`,
  `sky_year`, `sun_grid_of`); three cases checked against the Node oracle of `app/pv-yield.js`.
  Tests: `cc_bim --lib` 189 passed (148 new).
- **PV array shading** (FP14.bimcraft.98): `cc_bim::pv_shade` (`shade_grid`, `blocked`, `sample_points`,
  `beam_loss`, `obstructions`); checked against the Node oracle of `app/pv-shade.js`.
  Tests: `cc_bim --lib` 190 passed (149 new).
- **Fire weather index** (FP14.bimcraft.99): `cc_bim::climate_fwi` (`fwi_day`, `fwi_series`, the Canadian FWI
  system); checked against the Node oracle of `app/climate/fwi.js`.
  Tests: `cc_bim --lib` 191 passed (150 new).
- **Future climate EPW morphing** (FP14.bimcraft.100): `cc_bim::climate_morph` (`morph_epw`, `epw_columns`,
  `monthly_stats`, `dew_point`); checked against the Node oracle of `app/climate/morph.js`.
  Tests: `cc_bim --lib` 192 passed (151 new).
- **Future-climate data pack** (FP14.bimcraft.101): `cc_bim::climate_pack` (`read_pack_json`, `read_pack_str`,
  `future_at`, `nearest`, `distance_km`); checked against the Node oracle of `app/climate/pack.js`.
  Tests: `cc_bim --lib` 193 passed (152 new).
- **ASCE 7 design response spectrum** (FP14.bimcraft.102): `cc_bim::frame_spectrum` (`design_spectrum`, `spectrum_points`); checked against the Node oracle of `app/frame/spectrum-asce7.js`.
  Tests: `cc_bim --lib` 194 passed (1 new).
- **Beams cut back at columns** (FP14.bimcraft.103): `cc_bim::beam_cuts` (`column_span`, `beam_pieces`, `near_miss`); checked against the Node oracle of `app/beam-cuts.js`.
  Tests: `cc_bim --lib` 195 passed (1 new).
- **Frame analysis charts** (FP14.bimcraft.104): `cc_bim::frame_chart` (`line_chart`, `bar_chart`, `thin`); checked against the Node oracle of `app/frame/frame-chart.js`.
  Tests: `cc_bim --lib` 196 passed (1 new).
- **Guide lines** (FP14.bimcraft.201): `cc_bim::arch_guides` (`clean_guides`, line maths, clip/snap, view/plane guides, style, grips).
  Tests: `cc_bim --lib` 170 passed (2 new).
- **Room acoustics** (FP14.bimcraft.202): `cc_bim::ctx_acoustics` (Sabine/Eyring octave-band reverberation, ISO 9613-1 air absorption, materials/furnishings, `rt_problems`).
  Tests: `cc_bim --lib` 172 passed (2 new).
- **Planting placement** (FP14.bimcraft.203): `cc_bim::arch_planting` (mulberry32, `plant_area`/`plant_line`, keep-outs, pinned, `count_by`).
  Tests: `cc_bim --lib` 174 passed (2 new).
- **Rooms and building outline geometry** (FP14.bimcraft.204): `cc_bim::arch_rooms` (`plan_loops`, `loop_at`, `ceiling_loop`, area/perimeter/centroid/label points).
  Tests: `cc_bim --lib` 176 passed (2 new).
- **Floor by outline** (FP14.bimcraft.205): `cc_bim::arch_floor_outline` (`resolve_face`, `wall_edge`, `join_edges`, `outline_of`, `check_outline`).
  Tests: `cc_bim --lib` 178 passed (2 new).
- **Permit package** (FP14.bimcraft.206): `cc_bim::doc_permit_package` (`review_comments`, `problem_comments`, `permit_markdown`, `comments_csv`, `package_entries`, `package_files`).
  Tests: `cc_bim --lib` 180 passed (2 new).
- **Trim profiles** (FP14.bimcraft.207): `cc_bim::arch_profiles` (`flatten_loop`, `validate_profile`, `clean_profiles`, `starting_profiles`, `triangulate`, `profile_text`/`profile_from_text`).
  Tests: `cc_bim --lib` 182 passed (2 new).
- **Floor falls to drains** (FP14.bimcraft.208): `cc_bim::arch_floor_falls` (`clean_falls`, `on_floor`/`drain_on_floor`, `nearest`/`height_at`, `falls_mesh` with ridges/arrows/stats, `parse_fall`/`ratio_text`/`percent_text`).
  Tests: `cc_bim --lib` 184 passed (2 new).
- **Sweeps along paths** (FP14.bimcraft.209): `cc_bim::arch_sweeps` (`wall_face`, `chain_segments`, `loop_run`, `gaps_for`, `cut_run`, `sweep_mesh`, `plan_outlines`).
  Tests: `cc_bim --lib` 186 passed (2 new).
- **Room impulse response** (FP14.bimcraft.210): `cc_bim::ctx_acoustics_ir` (`fft`, `band_filter`, `synth_ir`, `measure_rt`, `dry_sample`, `convolve`, `listen`, `wav_bytes`).
  Tests: `cc_bim --lib` 188 passed (2 new).
- **Markdown blocks and DOCX** (FP14.bimcraft.211): `cc_bim::doc_docx` (`inline`, `parse_markdown`, `doc_docx` WordprocessingML zip parts).
  Tests: `cc_bim --lib` 190 passed (2 new).
- **Document templates and field registry** (FP14.bimcraft.212): `cc_bim::doc_templates` (`templates`, `template_tags`, `missing_tags`, `DocFields` registry/figures, `md_escape`/`md_table`).
  Tests: `cc_bim --lib` 192 passed (2 new).
- **Guides on the project** (FP14.bimcraft.213): `cc_bim::guides_model` (`read_guide_set`/`read_guides`, `save_guides`, `CadCraft_Guides` pset with `guides.err.*` refusals).
  Tests: `cc_bim --lib` 194 passed (2 new).
- **Furnish rooms** (FP14.bimcraft.214): `cc_bim::ctx_furnish` (`plan_furnish`, `furnish_problems`, `footprint`/`boxes_overlap`/`room_edges`/`door_zones`/`window_zones`).
  Tests: `cc_bim --lib` 196 passed (2 new).
- **Furniture fit check** (FP14.bimcraft.215): `cc_bim::ctx_fit_check` (`check_fit`, `will_it_fit`, `passes_door`, `fit_problems`).
  Tests: `cc_bim --lib` 198 passed (2 new).
- **Point-cloud crop box** (FP14.bimcraft.216): `cc_bim::ctx_cloud_crop` (`normalize_crop`, `keeps`, `box_to_model`/`model_to_box`, `fit_bounds`/`union_bounds`, `move_face`, `encode_crop`/`decode_crop`).
  Tests: `cc_bim --lib` 199 passed (1 new).
- **Point-cloud slice and square-up** (FP14.bimcraft.217): `cc_bim::ctx_cloud_slice` (`plan_matrix`, `slice_points`, `SliceGrid`, `square_angle`, `floor_z`, `rot_z`/`move_z`/`plan_adjust`).
  Tests: `cc_bim --lib` 201 passed (2 new).
- **Curtain roof cut** (FP14.bimcraft.218): `cc_bim::arch_curtain_roof_cut` (`top_line`, `cut_curtain`, sliver join, heads/horizontals/uprights, totals).
  Tests: `cc_bim --lib` 203 passed (2 new).
- **Sheet marks** (FP14.bimcraft.219): `cc_bim::doc_sheet_marks` (revision clouds/arcs/items, revision rows/table, scale bar, north mark, hull, key plan).
  Tests: `cc_bim --lib` 205 passed (2 new).
- **Query language and evaluator** (FP14.bimcraft.220): `cc_bim::doc_query` (kinds, parser/describe, resolver, joins, conditions/units, aggregates/grouping/ordering, CSV, completions, kept reports).
  Tests: `cc_bim --lib` 207 passed (2 new).
- **Sheet keynotes, standard notes and saved view positions** (FP14.bimcraft.221): `cc_bim::doc_keynotes` (keynote file, legend, text, wrapped layout and items), `cc_bim::doc_sheet_notes` (clean, pick, height, items), `cc_bim::doc_sheet_positions` (clean, area/anchor, make, apply).
  Tests: `cc_bim --lib` 210 passed (3 new).
- **Plan symbol sets** (FP14.bimcraft.222): `cc_bim::arch_symbol_sets` (readSet, registry/search, problems, bounds/plan/svg, favourites).
  Tests: `cc_bim --lib` 212 passed (1 new).
- **Collada 1.4.1 writer** (FP14.bimcraft.223): `cc_bim::export_collada` (escaping/numbers/names, geometry/instance/node, effects/materials, geo extra, document parts and text, KML).
  Tests: `cc_bim --lib` 213 passed (1 new).
- **Sheet sets, publish receipts and file names** (FP14.bimcraft.224): `cc_bim::doc_sheet_sets` (set cleaning/operations, file-name patterns, unique names, byte print, receipts and issue matching, advice, project pset read/save).
  Tests: `cc_bim --lib` 214 passed (2 new).
- **Issue fields, views and made issues** (FP14.bimcraft.225): `cc_bim::doc_issue_fields` (closed/late, lists, filterSort, editTopic, views, IDS/clash items, mergeMade).
  Tests: `cc_bim --lib` 216 passed (2 new).
- **View folders (model half)** (FP14.bimcraft.226): `cc_bim::doc_view_folders` (cleanFolders, folderTree, add/rename/delete/move, dropViewsIn/placeBesideIn, psets).
  Tests: `cc_bim --lib` 218 passed (2 new).
- **View browser schemes** (FP14.bimcraft.227): `cc_bim::doc_view_schemes` (cleanScheme/cleanProps, ready-made, save/delete/setViewProps, passes/groupViews).
  Tests: `cc_bim --lib` 220 passed (2 new).
- **Shared issue history** (FP14.bimcraft.228): `cc_bim::doc_issue_history` (revisions, prints, cleaning, pack/compare, plan/changes/records, changelog table/CSV/Markdown, JSON/merge/fromSheetIssues).
  Tests: `cc_bim --lib` 221 passed (1 new).
- **Ready looks, colour schemes and view looks** (FP14.bimcraft.229): `cc_bim::doc_view_looks` (kindOf, lookBy white/pastel × light/dark, scheme read/apply, fill, faces far-to-near, resolver; view keys, cleanSpec, CadCraft_ViewLooks pset read/save/copy).
  Tests: `cc_bim --lib` 223 passed (2 new).
- **Linked models and link looks** (FP14.bimcraft.230): `cc_bim::model_links` (cleanTable/cleanLook/lookFor/isAsIs/kindOfClass/paleMix/penOf, `CadCraft_LinkLooks` per-view looks, readLinks/addLink/changeLink/removeLink, mapMatrix/pairsMatrix/sceneAdjust/fileOfScene).
  Tests: `cc_bim --lib` 225 passed (2 new).
- **Pin core and drawn floors (read half)** (FP14.bimcraft.231): `cc_bim::pin_core` (PIN_PSET, pinKindOf, isPinned, pinnedAmong, pinWho, pinGuard) and `cc_bim::model_floors` (polyProblem, inside, ptsOf/ptsText, readDrawnFloors with voided openings and area).
  Tests: `cc_bim --lib` 227 passed (2 new).
- **Floor finish with falls (model half)** (FP14.bimcraft.232): `cc_bim::floor_falls_model` (readFalls, fallsOf, setFalls with IfcCovering/mesh/pset/QTO and refusals, rigidMap, syncFloorFalls).
  Tests: `cc_bim --lib` 229 passed (2 new).
- **People rooms and furnishing room rows** (FP14.bimcraft.233): `cc_bim::people_model` (UNOCCUPIED, namedRooms, roomCounts) and `cc_bim::furnish_model` (guessKind, levelRooms).
  Tests: `cc_bim --lib` 231 passed (2 new).
- **Acoustics rooms from the model** (FP14.bimcraft.234): `cc_bim::acoustics_model` (MODEL_FINISH, DEFAULT_FINISHES, furnishings, acousticsRooms with model finishes/openings/people/furniture and reverb results).
  Tests: `cc_bim --lib` 232 passed (1 new).
## 2026-12-14 — CivilCraft against its 0.12.1 and 0.14.0 JavaScript

- **Underground utility networks from OpenStreetMap** (`FP14.civilcraft.136`, C12): new `cc_civil::utilnet` (utilnet.js) — `ATTRIBUTION`, `services` (`SERVICES`: the six services with layer / ACI / cable), `NODE_KINDS`, `layer_defs` (`LAYER_DEFS`), `defaults` (`DEFAULTS`: the placeholder depths, size, clearance, minClear), `empty_utilities`, `clean_utilities` (`cleanUtilities`: the untrusted network — `ur…` runs of two points or more and `un…` nodes with a service and a kind, ids unique across both, every text cleaned and bounded, the depths / sizes defaulted, the OSM attribution block), `run_length` (`runLength`), `diameter_mm` (`diameterMm`: mm unless the tag says in / " / ft / \' / cm / m), `from_overpass` (`fromOverpass`: the Overpass answer — hydrant / manhole / valve nodes, pipeline / power / telecom / drain ways with their diameter and depth from the tags, the `skipped` counters, the `nextId` ids), `crossings` (`crossings`: where two runs cross in plan, the clear height between the lower one\'s top and the upper one\'s bottom from `zAt`, flagged under minClear, the levels), `crossings_along` (`crossingsAlong`), `trench` (`trench`: diameter + clearance each side, side slope, area, volume), `scene_items` (`sceneItems`: the run and node layers, the 1.4 mm node squares, the names, the OSM attribution text) and `ifc_model` (`ifcModel`); 1 more test (`utilnet.rs`, against the reference JS in Node).
- **Water mains as drawn things** (`FP14.civilcraft.137`, C12): new `cc_civil::water_objects` (water-objects.js) — `FITTING_KINDS`, `MAX_FITTINGS`, `cover_of` (`COVER`), `layer_defs` (`LAYER_DEFS`), `clean_fittings` (`cleanFittings`: untrusted placed fittings — known kind, a `wf1..16` id unique, a host on a node (a hydrant only) or along a pipe with `t` clamped 0..1 default 0.5, a numeric positive `dia`, the name / note cleaned and cut), `layout` (`layout`: the mains `cover` under the ground from the node z else `zAt`, a reservoir or tank at its ground, the placed fittings and the fittings the layout implies at junctions — cross, tee, bend with its angle, reducer, cap), `schedule` / `schedule_csv` (`schedule` / `scheduleCsv`: the fittings and pipes take-off sorted, the CSV with the formula guard), `scene_items` (`sceneItems`: the C-WATR-MAIN / -HYDR / -VALV / -FITT / -TEXT layers, the size and kind texts, the hydrant circle and cross, the valve bow-tie, the fitting symbols), `water_network` (`waterNetwork`: the mains as a LandXML pipe network — structures with their rims and the hydrant `desc`, pipes with inverts) and `water_from_network` (`waterFromNetwork`: the network back as mains with the ground from the rim or the highest invert plus the cover); 1 more test (`water_objects.rs`, against the reference JS in Node).
- **Water mains solver** (`FP14.civilcraft.138`, C12): new `cc_civil::water` (water.js part 1) — `PSI_PER_FT`, `KPA_PER_M`, `limits` (`LIMITS`), `defaults`, `empty_water`, `clean_water` (`cleanWater`: untrusted nodes / pipes / settings with every clamp — tank levels put in order, ids unique, `wf…` fittings via the water-objects cleaner), `pump_curve` (`pumpCurve`: one point → shutoff 1.33334 H and 2 Q at 0 head; three points with or without the shutoff point → the power law), `hw_loss` (`hwLoss`), `solve` (`solve`: the global gradient method over (node, link) — the Hazen–Williams head loss with the minor-loss form, pumps, PRVs, check valves and closed links, the active-status checks, reachability from the fixed heads, the sparse SPD system solved by dense Cholesky up to 250 unknowns else Jacobi-preconditioned conjugate gradient, results in project units, problems `noelev` / `pumpcurve` / `nodiameter` / `nolength` / `noconverge` / `isolated` / `lowp` / `highp` / `negp` / `fast` / `pumpfar`, totals, inflows); 1 more test (`water.rs`, against the reference JS in Node: one pipe ft / m, a ring, a two-loop network, the pump curves and operating points, PRV / check valve / closed pipe, untrusted input / tanks / empty, and the 600-node grid on the PCG path).
- **Water mains fire flow, extended period and EPANET text** (`FP14.civilcraft.139`, C12): `cc_civil::water` gains `fire_flow` (`fireFlow`: the pressures with a draw at a node, the available flow that brings the lowest pressure to the residual by bisection with the upper bound doubling up to six times, `node` refused for a non-junction), `extended` (`extended`: the tank levels and the demand pattern over the states, the pumps' on/off pattern, the tank clamps named `tankfull` / `tankempty`), `write_inp` (`writeInp`: the EPANET sections, the pattern in rows of six, the timestep text, the pipe length from the plan distance when unset) and `read_inp` (`readInp`: the untrusted text — comments and whitespace, section headers, the units option (GPM / LPS only; others refused with a note), Darcy–Weisbach and non-PRV valves and pump power noted, junctions / reservoirs / tanks, pipes with their status and check, curves, pumps, PRVs, patterns, coordinates, and the Pattern Timestep repeated to fill the hydraulic step); 1 more test (`water.rs`: fire flow at a node / without a draw / at a reservoir / in metres, the tank and pumped extended periods and the dry tank, the EPANET text in ft and m out and back, the unknown units and head-loss note, the pattern expansion, the pump-power / non-PRV notes, the too-big file and the odd pattern / 1-minute step / computed-length writer case).
- **Make it rain: the grid, painting, depressions and the design storm** (`FP14.civilcraft.140`, C12): new `cc_civil::rain` (rain.js part 1) — `G`, `Dem` / `dem_from_grid` `from_grid`, `dem_from_surface` (`demFromSurface`: the cell centres over the surface's bounds, the cell coarsened by 1.25 while over `maxCells`, the mask turning cells to NaN), `dem_json`, `paint` (`paint`: cells whose centres lie in any polygon, block / n / loss fields), `cell_at`, `find_depressions` (`findDepressions`: the Priority-Flood fill with the edge and no-ground cells as outlets and walls unused; each pond's cells, area, volume, deepest water, sill, lowest cell and its coordinate; `depressions_json`), `rain_at` (`rainAt`), `hyeto_depth` (`hyetoDepth`) and `alternating_block` (`alternatingBlock`); 1 more test (`rain.rs`, against the reference JS in Node: the pyramid basin, the mixed grid with a pit and NaN holes, paint counts and arrays, rainAt / hyetoDepth / alternatingBlock, and demFromSurface in ft, m with bounds and mask, automatic cell, maxCells coarsening and the null cases).
- **Make it rain: the simulation** (`FP14.civilcraft.141`, C12): `cc_civil::rain::RainSim` (rain.js part 2) — the constructor's options and defaults, the live cells, drain and gauge cells, the ponds and their rims; `step` (the local inertial face flows on x and y faces with the Froude cap, the edge / hole / side openings with their closed or open edges, rain and losses with depression storage then the infiltration rate, the continuity limiter scaling shared faces, the max depth / speed / first-wet tracking, drains, the edge / rim spill, the pond overtopping checks, the hydrograph and gauge recording, the pond volumes and the frames); `advance`, `run`, `result` (volumes with the mass error, hydrograph, max depth / speed, first wet, end depth, frames, ponds with peak / end volume / overtopping, drains with bypass, gauges, the peak outflow and the problems negative / balance / overtop) and `run_sliced`; 1 more test (`rain.rs`: the closed pyramid pit against the Node oracle, the plane with a drain, gauges, frames and slices against the oracle plus the kinematic-wave rising limb and equilibrium, and the overtopping basin against the oracle).
- **Storm-drain inlets** (`FP14.civilcraft.135`, C12): new `cc_civil::inlet` (inlet.js) — `KINDS`, `LOCATIONS`, `inlet_defaults` (ft / m), `gutter_flow` (`gutterFlow`: T·Sx^(5/3) or the depressed section's wedge then Sx), `gutter` (`gutter`: the spread by bisection over 100 steps, kerb depth, flow area, velocity, frontal-flow ratio and Sw; the gutter's own `units` override), `frontal_flow`, `inlet_on_grade` (`inletOnGrade`: grate efficiency Eo·Rf + Rs·(1−Eo), the curb / slotted opening against LT = Kc·Q^0.42·SL^0.3·(1/(n·Se))^0.6, the combined inlet — the grate alone at Lc ≤ L, else a sweeper's curb opening upstream of the grate — the capture cut by clogging; null for an unknown kind or a gutter that cannot be worked with), `inlet_in_sag` (`inletInSag`: the ponded depth by bisection over the weir / orifice capacity, the spread at that depth), `run_inlet` (`runInlet`: on grade by location, in a sag by location or a flat gutter), `bypass_loop` (`bypassLoop`) and `clean_inlet` (`cleanInlet`); 1 more test (`inlet.rs`, against the reference JS in Node).
- **Sanitary sewer design: the flows and the sizing** (`FP14.civilcraft.134`, C12 start): new `cc_civil::sewer` (sewer.js) — `GAL_FT3`, `sewer_sizes` (`SEWER_SIZES`: inches for ft projects, millimetres for m), `sewer_defaults`, `clean_sewer` (every bound; pfMin / pfMax put in order), `clean_sew_load` (a structure's `{ pop, area }` or null), `peaking_factor` (Harmon 1 + 14 / (4 + √(P/1000)), Babbitt 5 / (P/1000)^0.2, held between pfMin and pfMax; zero people pfMax), `flow_text` (L/s or gpm and cfs), `sewer_flows` (`sewerFlows`: the structures' populations and areas accumulated downstream in the network's `flowOrder`, each pipe's domestic flow × peaking factor + infiltration, the slope from the inverts, the full capacity and velocity (`hydro::manning_full`), the normal depth and velocity, and the problems `san.p.flat` / `.over` / `.slow` / `.fast` and `hy.loop`) and `size_sewers` (`sizeSewers`: the least diameter on the sizes list carrying the flow at `maxFull`, refused at the largest when none does or the pipe has no slope); 1 more test (`sewer.rs`, against the reference JS in Node).
- **Swept paths: the swept envelope and its dense grid** (`FP14.civilcraft.133`, C11): `cc_civil::swept` gains `swept_envelope` (swept-envelope.js, FX.351: the sparse envelope — only the cells the bodies touch kept, as runs per row of a fine cell, default the tolerance 0.04 of the narrowest body at most 0.1 over 2.2, coarsened only when the rows touched exceed `maxRuns` (6 million); the boundary edges joined into loops with the swept side on the left — a pinch takes the left turn — collinear points dropped and Douglas–Peucker at 1.5 cells; `{ loops, area, cell, cells, error }`), `envelope` (`envelope`: the frames\' body rectangles — 1 + trailers each — to the sparse envelope unless `grid` is set) and `envelope_grid` (`envelopeGrid`: the 0.6 dense grid over the whole bounding box, the cell the narrowest width / 40 unless given, coarsened by 1.5 until it fits `maxCells` (4 million), the filled cells\' outline loops thinned at half a cell, `{ loops, area, cell, cells }`); 1 more test (`swept_envelope.rs`, against the reference JS in Node).
- **Swept paths: the plan items of a swept path** (`FP14.civilcraft.132`, C11): `cc_civil::swept::swept_items` (`sweptItems`): the envelope's outline loops of three points or more (`C-ROAD-SWPT`, closed), the wheel paths furthest out on each side (the first tractor wheel pair's outer ones and the last unit's — the first, second, last-but-one and last paths, the JS's list kept as it is — thinned to at most 600 points, dashed) and the name at the tractor's first frame (`C-ROAD-SWPT`, text, mm 1.8); 1 more test (`swept_items.rs`, against the reference JS in Node).
- **Swept paths: vehicles, the drive and the path** (`FP14.civilcraft.131`, C11 start): new `cc_civil::swept` (swept.js, 0.6 WL.28) — `MAX_TRAILERS` (3), `vehicles` (`VEHICLES`: the named placeholder design vehicles in project units — car, SU, bus, semi and their trailers, ft or m scaled by 0.3048 and rounded), `clean_vehicle` (`cleanVehicle`: the untrusted vehicle of a project file with every length bound), `steady_radii` (`steadyRadii`: the front axle on a circle for ever → each rear axle\'s radius about the same centre, √(R² − L²), and each hitch\'s), `clean_swept` (`cleanSwept`: the swept-path record `{ id, name, vehicle, mode, from }` with its `w*` / `f*` / `a*` ids and the vehicle\'s name as the default), `alignment_path` (`alignmentPath`: the alignment\'s lines and arcs as a path with bulges, + left), `simulate` (`simulate`: the tractor and up to three trailers driven forward or in reverse at the step — the front axle on the path, the tractor\'s rear axle by the tractrix, each hitch dragging the next trailer, the steering and articulation extremes and the problems for the tight turns), `body_outline` (`bodyOutline`: a body\'s four corners in a frame); `cc_civil::featureline` gains `OnSeg` and `point_on_seg` (`pointOnSeg`: the plan point and travel direction at fraction u of a line or arc); 8 more tests (`tests/swept_vehicle.rs` 4 and `tests/swept_sim.rs` 4, against the reference JS in Node).
- **Railway turnouts placed on an alignment** (`FP14.civilcraft.130`, C10): new `cc_civil::rail_turnouts` (rail-turnouts.js, CV.1) — `place_turnout` (`placeTurnout`: the turnout item placed at its station, clamped to the alignment, in project coordinates along the alignment's point and direction — toe, frog point, centreline from the toe past the frog by `tail` (default half the lead, 0 for a crossover), the stations abreast of its points, the two rails ± gauge / 2 along each point's normal, the diverging speed from the closure radius and the rail's cant deficiency limit, the crossover (the second turnout turned half a turn about the middle: spacing, straight, length, centre, far), the branch PIs (switch straight, closure curve of radius R, on at the frog angle); `tur.noalignment` without an alignment, the turnout's problems when it does not build), `place_all` (`placeAll`: the items of one alignment), `turnout_checks` (`turnoutChecks`: `rail.turnout.geometry`, `.spacing`, `.range`, `.curve` from the non-line elements, `.cant` from the cant plan at the toe / middle / end, `.vertical` from the profile's vertical curves, the `.speed` note when the diverging speed is under the line's by more than 0.5 km/h, `.overlap`), `turnout_scene_items` (`C-RAIL-TURN` rails, dashed centreline, ticks at the toe and the frog, the label) and `turnout_lines_3d` (the rails at the profile's elevation, stations without one left out) with `default_label`; 1 more test (`rail_turnouts.rs`, against the reference JS in Node).
- **Railway clearance sweep, check and plan items** (`FP14.civilcraft.129`, C10): `cc_civil::rail_clearance` gains `sweep` (`sweep(al, cl, opts)`: the clearance section at each station — key stations, the step stations rounded to 6 places, the start and end — per track centre: the outline tilted by the cant and widened by the curvature, the total left / right reach, the top, one track's reach and the centres; the automatic step = length / 400, at least 5 ft, or the clearance's own step), `check` (`check(al, rows, opts)`: obstacles densified and placed by station / offset, inside a track's polygon when the height is known else inside the envelope's reach, the worst point of each as a hit with `what` / `sta` / `off` / `u` words, `rail.clear.hit` or `rail.clear.track` for a track obstacle; the least spacing of this alignment's own tracks by bisection with `rail.clear.spacing` when they overlap or the centres are short; the platform edge's gap to the envelope with `rail.clear.platform` when negative), `clearance_scene_items` (`C-RAIL-CLRN` edges and the crosses at the hits) and `other_track_obstacles` (other tracks as obstacles with their reach); the alignment is the `RailAlign` closure set; 1 more test (`rail_clearance_check.rs`, against the reference JS in Node).
- **Turnout geometry** (`FP14.civilcraft.128`, C10): new `cc_civil::turnout` (turnout.js, 0.8 CV.1) — `frog_angle` / `frog_number` (θ = 2·atan(1/(2N))), `turnout` (the straight switch then the circular closure to the frog point, the centreline points, θ / β / R / lead / tfp / heel / length, the `tur.geometry` refusal), `crossover` (the straight at θ between parallel tracks, `tur.spacing` when negative), `diverging_speed` (V = √(R·(E+D)/(rail/127.12))), `curve_allowance` (b²/8R inside, (L²−b²)/8R outside), `envelope_at` (the outline tilted about the low rail, widened by the curve allowance toward the inside / pushed out on the outside), and the polygon tests `pip` / `seg_x` / `overlap` / `clashes` / `min_spacing` (bisection) with `points_of`; 1 more test (`tests/turnout.rs`, against the reference JS in Node).
- **Railway track geometry checks** (`FP14.civilcraft.127`): new `cc_civil::rail_checks` — `check_limits(units)` (`CHECK_LIMITS`: the placeholders for metres / feet), `curvature_at(al, sta)` (the signed 1/R along the line), `track_checks(al, prof, rail, speed, units, id, name, plan)` (`trackChecks`: the least horizontal radius, the shortest arc and the shortest straight at line speed, the rate of change of cant deficiency over the transitions, the profile's grades in mm/m, the vertical curves' radius and length and whether a vertical curve lies under a cant ramp, with the warnings `rail.horiz.radius` / `.arc` / `.straight`, `rail.cant.defrate`, `rail.vert.grade` / `.radius` / `.length` / `.ontransition` / `.none`, the rail limits overriding the placeholders, the empty answer when the alignment is broken or the rail is off); 3 more tests (`tests/rail_checks.rs`, against the reference JS in Node).
- **Railway cant plan** (`FP14.civilcraft.126`): `cc_civil::alignment::Pi` carries `tr` and `cant` (read through `trOf`, written when non-default) and `Alignment::curves()` returns the circular arcs' curve records (`CurveRec`: piIndex, r, ccw, d, ls1 / ls2 0, tr clothoid, ts = sc, cs = st); `cc_civil::rail` gains `cant_plan` (cantPlan: the curve records with equilibrium cant, deficiency and excess at line / minimum speed, the ramps on the transition or on the straight where there is none, the cant gradient and its rate over the limits, the `rail.cant.notransition` / `.gradient` / `.rate` / `.max` / `.deficiency` / `.excess` warnings, `rail.speed.none`, the ramp overlap, the IFC cant segments with rail heights for the low / inner / centre pivot and the stations) and `cant_at` (cantAt: `{E, L, R}` at a station); 4 more tests (`tests/rail_cant.rs`, against the reference JS in Node).
- **Railway track section, quantities and plan items** (`FP14.civilcraft.125`): `cc_civil::rail` gains `track_shape` (`trackShape`: the rails, sleepers, ballast top and slope, sub-ballast crown and areas, z0 — one to three tracks, positive and negative cant, ft units), `track_quantities` (`trackQuantities`: the corridor sections' average end areas, track and rail lengths along each line, sleepers, volumes and the ballast displaced at the crib) and `rail_scene_items` (`railSceneItems`: the C-RAIL-TRAK rails and the C-RAIL-CNTR centres); 1 more test (`rail_track.rs`).
- **Railway settings, standards and clearance envelope** (`FP14.civilcraft.124`, C10 start): new `cc_civil::rail_standard` — `standards` (`STANDARDS`), `CITE_KEYS`, `clean_std`, `clean_cites`, `cite_of`; new `cc_civil::rail_clearance` — `outlines` (`OUTLINES`), `clean_clearance`, `outline_of`, `envelope_on`, `envelope_edges`; new `cc_civil::rail` — `gauges`, `rail_profiles`, `sleepers`, `pivots`, `MAX_TRACKS`, `more_limits`, `rail_defaults`, `clean_rail`, `base_of`, `kmh`, `to_m`, `mm_to`, `equilibrium_cant`, `ramp_shape`, `ramp_peak`, `shape_of`, `cant_type` (rail.js / rail-standard.js / rail-clearance.js's pure parts); 1 more test (`rail_settings.rs`).
- **Point table freeze / thaw** (`FP14.civilcraft.123`): `cc_civil::point_table::PointTable` gains `freeze` (the autosave's token — a copy of the table as it is now, so later row edits do not change what it holds) and `thaw` (the JS frees its blocks; here the tokens are copies and stay snapshots); 1 more test (`point_table.rs`: the freeze token holds its rows, block JSON and version through append / set_row / remove_at / truncate, a second token, and an empty table).
- **Point table Worker blocks** (`FP14.civilcraft.122`): `cc_civil::point_table` gains `Block`, `Parts` (`transfer_lengths`, `to_json`), `BlockWriter` (`new`, `add`, `close`, `done`), `point_blocks` (`pointBlocks`: the point columns with names / descs as arrays or NUL-joined, `blk` pairs) and `PointTable::from_parts` (`PointTable.fromParts`: rows rebuilt from the blocks' dict, the UTF-16 name offsets, z NaN and the block references); 1 more test (`point_table_parts.rs`).
- **Compressed LAZ fixture test** (`FP14.civilcraft.121`): `cc-io-civil` `tests/cloud_laz.rs` builds a LAZ 1.2 point-format-3 file in the test with the `laz` crate's compressor (the LAS header with the compressed format bit, the `laszip encoded` VLR 22204 carrying the LazVlr record, the compressed points with their chunk table recorded as the file offset), checks `las_info` (kind `laz`, the count from the compressed header, `compressed: true`, format 3) and `load_cloud_any` (the three records decoded through `las::scan_records`: the same points as the raw file, colours, intensities, classes, class counts, no note); 1 more test.
- **E57 cloud load** (`FP14.civilcraft.120`): new `cc_io_civil::cloud_e57` — `e57_note_key` (`E57_NOTES`), `load_e57` (`loadE57`: `decode_e57_native` feeding the viewer's Keeper / Bounds, the rate-1 keeper fill, the reader's bounds, the info updated with the points read / flags / `e57` scans and images, the notes in the viewer's words, the `coordinateMetadata` WKT named through `crs::crs_from_prj` or the `pc.e57.crs` note, `finish`) and the failure messages (`pc.e57.bad`, `pc.empty`, `pc.e57.load` with the 6,000,000-point cap); `cloud_las::load_cloud_any` now dispatches e57 there; 1 more test (`cloud_e57.rs`, cc-io-civil).
- **LAS / LAZ cloud info and load** (`FP14.civilcraft.119`): new `cc_io_civil::cloud_las` — `color_at`, `las_info` (`lasInfo` over `io_civil::las::read_las_header_lenient`: the 2000 MB limit, the 1024 MB LAZ limit, kind las / laz, the count, the bounds, the format and version, the colour / intensity / class flags, the CRS, code, crsNote, unit / zUnit and the `pc.degrees` note, the header as `las`), `scan_las` (`scanLas` via `las::scan_records` and pointcloud.js's `recordDecoder`: intensity, class, RGB, the class counts, the keeper) and `load_cloud_any` (`loadCloud` for every kind — LAS / LAZ here, the rest through `cc_civil::pointcloud::load_cloud`); 1 more test (`cloud_las.rs`, cc-io-civil).
- **PTX scan and the cloud load** (`FP14.civilcraft.118`): `pointcloud_scan::scan_ptx` (`scanPtx`: the 10-line scan headers, the 4 × 4 transform, the missing zero rows, the skipped lines, several scans, a broken header) and `pointcloud_load::load_cloud` (`loadCloud`: the 1000..20,000,000 budget clamp, the keep rate, the keeper with the info's colour / intensity / class flags, the text / PLY / PCD / PTX dispatch, `pc.empty`, `finish`); 1 more test (`pointcloud_ptx.rs`).
- **Point cloud PLY and PCD scan loaders** (`FP14.civilcraft.117`): `cc_civil::pointcloud::scan_ply` (`scanPly`: ascii rows with the elements before the vertices stepped over and lists stepped over; binary little / big endian with the fixed-stride fast path; the colour rules, the intensity column and the `pc.nan` / `pc.read_short` notes) and `scan_pcd` (`scanPcd`: ascii rows, the packed colour's bits or r g b, the stride, offsets and views of the binary records, the cut-off note); shared change: `pointcloud.rs` split into `pointcloud` (core, with the re-exports), `pointcloud_info`, `pointcloud_load` and `pointcloud_scan`; 1 more test (`pointcloud_scan.rs`).
- **Point cloud loading core** (`FP14.civilcraft.116`): `cc_civil::pointcloud` gains `Keeper` (`new`, `want`, `halve`, `put`), `Bounds`, `clamp16`, `intensities`, `ptx_info`, `scan_text`, `CloudRead` (with `to_cloud`) and `finish` (the origin, the float32 positions, the 8-bit colours with the 16-bit shift and the `pc.no_color` note, the 0..65535 intensity stretch, the classes, the units and the short-LAS note); 1 more test (`pointcloud_load.rs`).
- **Point cloud header parsers** (`FP14.civilcraft.115`): `cc_civil::pointcloud` gains `plain_info`, `us_num`, `text_info`, `ply_info` and `pcd_info` (textInfo / plyInfo / pcdInfo — the PTS count line, the column layout and the estimate, the PLY header with its elements, properties, xyz / colour / intensity and the faces note, the PCD header with its field arrays, data encoding, record layout and viewpoint note); 1 more test (`pointcloud_info.rs`).
- **E57 scans** (`FP14.civilcraft.114`): new `cc_civil::e57` — `E57_MAX_POINTS`, `parse_xml` / `XmlNode`, `e57_contents`, `e57_detail` (field kinds, limits, pictures, `unsupported` for an unknown field type), `E57Error`, `E57Read` and the native in-process reader `decode_e57_native` (the paged file, CompressedVector data packets with the bit-packed codecs, poses, colours / intensity stretching, pictures, notes, budget thinning); 1 more test (`e57.rs`).
- **Point table and visible point groups** (`FP14.civilcraft.113`): new `cc_civil::point_table` — `BLOCK` / `MAX_BLOCK`, `PointTable` (`from_points`, `get`, `at`, `x` / `y` / `z` / `name` / `desc`, `count_with_z`, `names` / `name_set`, `index_of_name`, `where_name` / `indexes_where_name`, `to_array`, `rows`, `block_count` / `block_range` / `block_rows_json` / `block_rows_pretty`, `append`, `set_row`, `remove_at`, `insert_at`, `truncate`, `set_xy`, `get_xy`) and `point_groups::visible_table`; 1 more test (`point_table.rs`).
- **Create points from survey arithmetic** (`FP14.civilcraft.112`): new `cc_civil::point_create` — `PARALLEL` / `TANGENT` / `MAX_ROWS`, `polar`, `turned`, `bearing_bearing`, `distance_distance`, `bearing_distance`, `slope_z`, `station_offset_point`, `at_interval`, `between`, `number_for` and `add_points` (point-create.js); es-MX catalog: authored `cp.err.none`, `cp.undo.one`, `cp.undo.many` (the 0.14.0 es-MX draft has no cp.* keys); 1 more test (`point_create.rs`).
- **Point cloud model and colouring** (`FP14.civilcraft.111`): new `cc_civil::pointcloud` — `limits`, `sniff_cloud`, `native_error`, `native_card`, `text_columns`, `class_colors`, `class_name`, `Cloud`, `colorize`, `color_modes`, `slice_of`, `point_at`, `nearest_on_screen`, `cloud_summary` and `numbers` (pointcloud.js); 1 more test (`pointcloud.rs`).
- **Design points** (`FP14.civilcraft.110`): new `cc_civil::design_points` — `design_blk`, `is_design`, `source_of`, `number_of`, `clean_range`, `next_number`, `check_design_point`, `add_design_point`, `design_points` and `set_source` (design-points.js); 1 more test (`design_points.rs`).
- **Point group editing and reports** (`FP14.civilcraft.109`): `cc_civil::point_groups` gains `add_group`, `update_group`, `rename_group`, `delete_group`, `bulk_edit`, `report_rows`, `report_csv` and `pnezd_csv`; shared core: `points::write_points` now carries the 0.14 formula guard and CR/LF quoting; 1 more test (`point_groups.rs`).
- **Point groups model** (`FP14.civilcraft.108`): new `cc_civil::point_groups` — `MAX_GROUPS`, `parse_ranges`, `ranges_text`, `clean_rules`, `clean_group`, `clean_groups`, `has_rules`, `is_design` / `point_source`, `matcher`, `by_number`, `members`, `member_names` and `group_count` (point-groups.js); 1 more test (`point_groups.rs`).
- **Point cloud file types** (`FP14.civilcraft.107`): new `cc_civil::cloud_types` — `CLOUD_READ`, `cloud_native`, `cloud_accept`, `cloud_signature`, `native_cloud` and `is_cloud_file` (cloud-types.js); 1 more test (`cloud_types.rs`).
- **Parking record cleaners** (`FP14.civilcraft.106`): new `cc_civil::parking_apply` — `MAX_LOTS`, `clean_opts` and `clean_parking` (parking-apply.js); 1 more test (`parking_apply.rs`).
- **Parking scene items and schedule** (`FP14.civilcraft.105`): `cc_civil::parking` gains `layer_defs`, `scene_items`, `schedule_rows` and `schedule_csv`; 1 more test (`parking.rs`).
- **Parking drains and dish grading** (`FP14.civilcraft.104`): `cc_civil::parking` gains `pick_drains` and `dish_grade`; 1 more test (`parking.rs`).
- **Parking layout** (`FP14.civilcraft.103`): `cc_civil::parking::layout` (the stall / aisle / island layout search, accessible assignment, counts, areas and checks); 1 more test (`parking.rs`).
- **Parking defaults and accessible counts** (`FP14.civilcraft.102`): `cc_civil::parking` gains `tables`, `region_ids`, `region_of`, `defaults`, `accessible_count`, `van_count` and `poly_area`; 1 more test (`parking.rs`).
- **Parking regional tables** (`FP14.civilcraft.101`): new `cc_civil::parking_regions` — `regions`, `ids`, `cited_for` and `for_units` (landscape/parking-regions.js); 1 more test (`parking_regions.rs`).
- **PV string design** (`FP14.civilcraft.100`): new `cc_civil::pv_string` — `default_string`, `voc_at`, `vmp_at`, `string_window` and `design_strings`; 1 more test (`pv_string.rs`).
- **Named time zones for the sun hours** (`FP14.civilcraft.99`): `cc_clock::zone_offset_seconds` (shared core, jiff's tzdb) and `cc_civil::sunhours::utc_offset_for` resolving named IANA zones for the date; 1 more test (`sunhours.rs`).
- **PV array on the project** (`FP14.civilcraft.98`): new `cc_civil::solar_run` (`ground_of`, `site_of`, `plan_array`) and `cc_io_civil::solar_run::crs_site`; shared core: `Project::memo` / `surface_deps` / `grade_deps` are `pub(crate)`; 3 tests (`solar_run.rs` in civil and io-civil).
- **PV ground yield** (`FP14.civilcraft.97`): `cc_civil::solar` gains `yield_ground` (the year's energy of the planned tables with the tables' self-shading, the horizon profile and the no-array refusal); 1 more test (`solar.rs`).
- **PV shadows** (`FP14.civilcraft.96`): new `cc_civil::pv_shade` — `obstructions`, `table_tris`, `blocked`, `sample_points`, `shade_grid`, `frac_json` and `beam_loss`; 1 more test (`pv.rs`).
- **PV year energy** (`FP14.civilcraft.95`): new `cc_civil::pv_yield` — `DEFAULT_LOSSES` / `losses_of`, `DEFAULT_TAMB`, `cell_temperature`, `module_dc`, `sky_year`, `sun_grid_of` and `yield_of`; 1 more test (`pv.rs`).
- **PV sun, sky and hour light** (`FP14.civilcraft.94`): `cc_civil::pv` gains `pv_site`, `sun_at`, `daily_extraterrestrial`, `monthly_diffuse_fraction`, `climate_for`, `clear_sky`, `day_irradiance` (with `Sky` / `sky_of` and `PvHour` / `DayIrradiance`) and `poa`; 1 more test (`pv.rs`).
- **PV horizon profile and table rows** (`FP14.civilcraft.93`): `cc_civil::solar` gains `horizon_profile` and `table_rows`; 1 more test (`solar.rs`).
- **PV ground planner and table modules** (`FP14.civilcraft.92`): `cc_civil::solar` gains `plan_ground` and `module_geometry`; 1 more test (`solar.rs`).
- **PV winter pitch and ground rows** (`FP14.civilcraft.91`): `cc_civil::pv` gains `day_of_year`, `pv_sun_position`, `solar_to_clock`, `winter_pitch` and `ground_layout`; 1 more test (`pv.rs`).
- **PV roof module packing** (`FP14.civilcraft.90`): `cc_civil::pv::fit_face` / `in_union` (modules inside a roof face); 1 more test (`pv.rs`).
- **PV roof faces** (`FP14.civilcraft.89`): `cc_civil::pv::roof_faces` (upward triangles clustered into roof faces); 1 more test (`pv.rs`).
- **Solar-run helpers** (`FP14.civilcraft.88`): `cc_civil::solar` gains `region_of`, `keep_outs_of`, `summary_of`; 1 more test (`solar.rs`).
- **Solar array project state** (`FP14.civilcraft.87`): `cc_civil::solar` gains `clean_solar_array` and `clean_solar`
  (solar-state.js); 1 more test (`solar.rs`).
- **PV module CSV and array kWp** (`FP14.civilcraft.86`): `cc_civil::pv` gains `modules_csv`, `parse_modules_csv` and
  `array_kwp`; 1 more test (`pv.rs`).
- **PV site frame and plane geometry** (`FP14.civilcraft.85`): `cc_civil::pv` gains `frame_of`, `bearing`, `plane_normal`,
  `tilt_azimuth_of`, `basis_of`, `basis_of_normal`; 1 more test (`pv.rs`).
- **PV inverter and module list** (`FP14.civilcraft.84`): `cc_civil::pv` gains `starter_inverter()` and `clean_modules`
  (`{ modules, errors }`, duplicates and bad rows listed); 1 more test (`pv.rs`).
- **PV module table** (`FP14.civilcraft.83`): new `cc_civil::pv` — `starter_module()` and `clean_module` (`{ ok, module,
  errors }`); 1 test (`pv.rs`).
- **Solar array options model** (`FP14.civilcraft.82`): new `cc_civil::solar` — `defaults()` and `clean_options` (the 15
  PV options bounded, coerced and rounded); 1 test (`solar.rs`).
- **Sun hours worker split** (`FP14.civilcraft.81`): `cc_civil::sunhours::run_sun_hours` (the days dealt round-robin
  to up to `workers` jobs, each `sun_hours`, then `merge_results`; one day runs whole); 1 more test (`sunhours.rs`).
- **Sun hours analysis** (`FP14.civilcraft.80`): `cc_civil::sunhours` `sun_hours` (the ground grid, masked cells,
  wall points per edge / floor, the day loop, means), `merge_results`, `facade_summary`, `facade_csv`, `ground_csv`,
  the `Ground` / `Facade` / `FacadePoint` / `SunResult` structures; 1 more test (`sunhours.rs` — the site a day oracle).
- **Sun hours core** (`FP14.civilcraft.79`): new `cc_civil::sunhours` — `utc_offset_for` (typed offsets; named zones
  open), `sun_samples` (the day's above-horizon sun directions, altitudes and hours from drive.js's sun), the
  `Raster` / `terrain_raster` / `sample_raster` terrain grid, `make_world` (building prisms + shifted terrain), `is_lit`
  (exact footprint crossings and the terrain marched a cell at a time); 4 tests (`sunhours.rs`).
- **Target picking** (`FP14.civilcraft.78`): `cc_civil::target_lines::seg_dist` (the distance to a plan polyline) and
  `target_near(project, wx, wy, tol, kinds)` (the nearest feature line, alignment or offset alignment within the
  tolerance, the kinds limit, a tie in feature / alignment / offset order); 2 tests (`target_near.rs`).
- **Corridor pavement courses** (`FP14.civilcraft.77`): `CP` carries `part` / `layers` (the point of a part with
  courses); `corridor_patch` builds `info.courses` (each part with courses, its inner / outer edges at every section);
  `corridor_parts::course_quantities` (plan area, volume, length per course); `Info.courses`; 1 test
  (`corridor_courses.rs`).
- **Corridor WL.25 targets and target lines** (`FP14.civilcraft.76`): new `cc_civil::target_lines` (`seg_of`,
  `alignment_line`, `offset_line`, `target_ids`); `Assembly.targets`; `compute_graded` resolves feature / alignment /
  offset target lines and template use `u.lines`; `corridor_patch` counts targets (`found`/`of`/`missing`/`noz`) and
  applies the width / elevation targets in the simple path, the parts path (`walk_side` lane run and last width part)
  and the template sweep (`u.lines` hit); `info.targets`; 4 tests (`corridor_targets.rs`).
- **Corridor parts path** (`FP14.civilcraft.75`): `Assembly` reads `corridor.parts` (`clean_sides`); `corridor_patch`
  picks the custom path (templates off, a side has parts), `nc_of` / `lane_run_width` feed the super plan and section
  slopes; `walk_side` walks the parts from the centre out (lanes, shoulder, gutter, curb TOC / BOC / BC, strip, walk,
  codes, the daylight cut / fill, a `noEnd` edge); lines include the per-code lines (CL_L, FL_L, TOC_L, WALK_L …);
  3 tests (`corridor_parts_path.rs`).
- **Corridor parts and targets model** (`FP14.civilcraft.74`): new `cc_civil::corridor_parts` — `default_part`,
  `preset_parts` (urban / rural, ft / m), `clean_layers` / `default_layer` (pavement courses), `clean_parts` /
  `clean_sides` (the untrusted side parts, one daylight last, 12 cap), `nc_of`, `lane_run_width`, `clean_targets`
  (one per side / kind / point, feature / corridor line / alignment / offset), `section_hit` (the ray crossing of a 3D
  polyline); 2 node-oracle tests (`corridor_parts.rs`).
- **Corridor named values and assembly noEnd** (`FP14.civilcraft.73`): `read_assembly` reads `corridor.named` (cleaned,
  only with regions) and `corridor.noEnd`'s exact L / R sides and stores the project's units; `walk_templates_side`
  merges `named_at` at the station over the use's own params; `corridor_patch` sections at a named row's `sta0` / `sta1`
  and the simple lane / shoulder path stops a `noEnd` side at the edge (flat, eps out); the region side `noEnd` fallback
  uses the edge point; 2 tests (`corridor_named.rs`).
- **Template binding check and named values** (`FP14.civilcraft.72`): `cc_civil::templates` `binding_check` (the draft's
  binding report: each param's key / kind / value / uses and badkey / dupkey / missing / kind / unused problems in the
  JS order), `clean_named` / `named_value_at` / `named_at` (named values by station: untrusted cleaning, linear ramp,
  held stop between rows, a stop before its start becomes a point); 2 node-oracle tests (`templates_named.rs`).
- **Best-route window** (`FP14.civilcraft.71`): `civilroute.rs` — `civil.route` (open / settings / run / make an alignment
  in one undo / pick / finish), `civil.route.csv`, the `eg71` prefs, the `eg-route` tool and the best-route window over
  the `.70` model; 4 UI command tests; UI check pending (not built on this host).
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
## 2026-12-14 — DetailCraft 0.14.0 forward-port

- `FP14.detailcraft.131`: USDC binary layer writer (`writeUsdc`): value packing/dedupe, FIELDS/FIELDSETS/SPECS, TOKENS/STRINGS, PATHS tree, sections + TOC; byte-exact 1 node-oracle test.
- `FP14.detailcraft.130`: USDZ packages (readUsdz/writeUsdz/isZip/crc32) with 64-byte alignment, ZIP64/compression refusals and limits; 1 node-oracle test.
- `FP14.detailcraft.129`: Mitre build (`buildMitre`: planes, plates/bolts/welds/stiffeners/checks/info) and build.js cut planes → `part.endCuts`; `Built.infos`; 1 node-oracle test (13 scenarios).
- `FP14.detailcraft.128`: Mitre connection model wiring: `addConnection`/read/param defaults/typed `bEnd`/mitre `membersOf`; reference `to_json` gains `formatVersion: 3` and the version 3/4 rules (fixes `.127` reference parity).
- `FP14.detailcraft.127`: RC model/file wiring: Tx `addRc`/`updateRc`/`removeRc`/`saveMeshType`/`deleteMeshType`/`setRcSettings`/`addLoose`/`removeLoose`, rc phases and version 4 / formatVersion 3 on save, file read keeping cleaned `rc`.
- `FP14.detailcraft.126`: `readRebar` over IFC (`cc_io_detail::read_rebar`): `IfcReinforcingBar` bodies that are `IfcSweptDiskSolid` / `IfcSweptDiskSolidPolygonal` (or through `IfcMappedItem` with a `CartesianTransformationOperator`), directrix curves as polylines, indexed polycurves (arc segments as their tangent-intersection vertex, the radius kept) and composite curves (polyline + trimmed circle with `SenseAgreement`), nominal or swept diameter, tag/name, `BarLength`, hosts from `IfcRelAggregates`/`IfcRelNests` (spatial containers skipped) and the skip reasons (`curve`, `trim-params`, `half-circle`, `no-shape`, `not-swept-disk`, `far`).
- `FP14.detailcraft.125`: `rcBuild(state, t)` — the RC structure built: each element's `elementBars` and `checkElement` items with a by-id map, the loose-bar groups, the bar schedule over the structure (loose bars as an `X` element when any), the mesh sheets marked together with `meshList`, the settings and the element labels (default settings and empty lists when the state has no `rc`).
- `FP14.detailcraft.124`: RC element checks: `checkElement` (lap size and lap length, refused set-out rules, lap-plan issues, anchorage at the supports and hook room; beams: cover, clear spacing, stirrup spacing, As,min, As,max, skin bars, tail note; columns: cover, rho limits, bar count, clear spacing, tie spacing/size/zones, crossties, base lap from a footing or the column below; slabs and walls: per-layer cover/clear/spacing, trim notes, mesh cover/edge/lap/dropped/many, replaced layers, dropped meshes, minimum steel per direction) in ACI 318-19 and EN 1992 as the code branch chooses, and `startersBelow` (a footing's starters or the spliced column below).
- `FP14.detailcraft.122`: USD geometry (`usd_geom`: matrices, transform ops, values at a time, stage/world matrices, visibility/purpose, meshes with their primvars, built-in shapes, units/up axis), the SDF layer model (`usd_sdf`: type table and kinds, identifier/property names, paths, layer/field edits, attribute/relationship/variant specs) and the USDA text writer (`usd_usda`: values, metadata, prim and layer text).
- `FP14.detailcraft.121`: RC element bars: `elementBars`/`panelBars` — beam layers (supports found at columns or typed, hooked/straight ends, lap runs with the lap plan, lap marks, anchors, skin bars, stirrups by zones/rules), column bars (perimeter positions, splice/hook tops, laps, ties), slab and wall mats (mesh-replaced layers, rules, openings cut with trims, edge U-bars, splice extensions), the bar collector grouping (role/bar/shape/dims/length), lap and set-out issue lists.
- `FP14.detailcraft.123`: USD foundation (`ccusd.*` messages, limits/errors, half floats, byte reader/writer, LZ4 block+chunk wrapper, 32/64-bit integer coding).
- `FP14.detailcraft.120`: RC element bodies (`bodyOf`: beam/column box, slab/wall panel frame with opening rectangles) and `rcAnchor` (a loose bar's middle point or the middle of an element body's top face; null for unknown references).
- `FP14.detailcraft.119`: `cleanRc` (untrusted rc file: settings, cleaned elements with default ids and phases 1..999, loose bars with auto `Ø<d>` names and dropped count, mesh sheet types, warnings; null when empty), `errText`; `rc::loose::bar_of` public and `table_sizes` for the loose-bar table.
- `FP14.detailcraft.118`: RC elements part 1: cleanSettings and cleanElement (beam/column/slab/wall untrusted input with set-out rules, lap plans and mesh layers), layout, stations/stationsByRule (refused rules noted), trueSpacing, pieces, codeOpts, beam/column/panel frames and aciCover; `cleanMesh`/`cleanSheetType`/`cleanMeshLayers` accept arrays as JS objects do (they refused them with a different code).
- `FP14.detailcraft.117`: framing shop sheet — `panelPage` (A3 landscape page list: border, pieces to scale with marks, rafters as lines, dashed openings, overall dimensions, cut-list band in two columns, title block, note) and `panelsPdf` (one page per panel, titles from `names`, default "Framing panels"); the panel generators now return `{ spec, pieces, issues, … }` with the spec nested as the JS does.
- `FP14.detailcraft.116`: erection picks (weight, centre of gravity, boxes per assembly), the supports/sequence (phases, tiers, type rank, cycle fallback) and the crane plan (radius, capacity, util, hook, travel/time, statuses, issues, summary).
- `FP14.detailcraft.115`: framing constants (MATERIALS, TIMBER_DENSITY).
- `FP14.detailcraft.114`: erection problems list and movie data.
- `FP14.detailcraft.113`: RC adapter tail: roleText, looseGroups, checkText, rcProblems.
- `FP14.detailcraft.112`: RC adapter helpers: barOf custom sizes, mergeInto, cleanMeshTypes, rcLabels, mergeSchedule, meshTable.
- `FP14.detailcraft.111`: constructability engine: bolt wrench access, bolt spacing, fillet weld limits, torch access to all-round welds and hollow-section water/galvanising rules.
- `FP14.detailcraft.110`: mitre discovery: defaults, bEnd on connections, mitre membersOf, findMitres/freeMitres/similarMitres.
- `FP14.detailcraft.109`: switched DetailCraft point-in-polygon/shoelace overlaps to the shared cc_cad_geom::geom2d.
- `FP14.detailcraft.108`: shared lencalc evaluator (cc-cad) and numtext readNum (cc-detail).
- `FP14.detailcraft.107`: shared geometry helpers (geom2d + geom-vec) consolidated in the shared cc-cad-geom crate.
- `FP14.detailcraft.106`: My objects object-picture engine: itemPlanBounds and plan strokes (line/circle/arc/poly with bulges).
- `FP14.detailcraft.105`: Studio Live state-diff core: stateCore diff/apply/invert/touched/keyOf/get/idsOf/strip and canonical.
- `FP14.detailcraft.104`: IFC file → IDS source adapter: IfcSourceFile over cc-io-ifc::IfcFile for the IDS access model and checker.
- `FP14.detailcraft.103`: IDS problems (stable ids, found hashes, more notes, summary) and session (remembered record, run, summary, view, changed detection).
- `FP14.detailcraft.102`: IDS checker: facetMatch for entity/attribute/property/classification/material/partOf, candidates, and checkIds with failures, spec.none/spec.prohibited, versionMismatch and counts.
- `FP14.detailcraft.101`: IDS access model: value conversion, predefined types, property sets/quantities/bounded values, SI units, classifications, materials, partOf parents and labels over an IfcSource trait.
- `FP14.detailcraft.100`: IFC schema tables (type codes, entities, subtypes, CONSTANTS) and IDS reader (parameters, facets, audit, facetText).
- `FP14.detailcraft.99`: IDS foundations: XML reader, XSD regex matcher with block/category escapes, and value matching/paramText/valueText.
- `FP14.detailcraft.98`: unit-prefs: stored on/star preferences, unitsOn/isOn/starOf, setOn/setStar/resetUnits, choices, defaultUnit and optionText.
- `FP14.detailcraft.97`: reference pictures engine: areaclip (clip/PNG/overlay/fit), ids record (cyrb53 hash, record/ref, text store) and picture (clean/fromClip/readPictures/corners/clipboard recency).
- `FP14.detailcraft.96`: steel stair generator: rule sets with citations, defaults/clean/solve, build (parts, holes, end cuts, treads, landings, rails, welds), cut list/CSV, tread detail and BIM element.
- `FP14.detailcraft.95`: issuelog/history part 2: changelog/table/CSV/Markdown, historyJson/readHistoryJson, mergeHistory, fromSheetIssues.
- `FP14.detailcraft.94`: issuelog/history part 1: nextRev, text/sheet/element prints, clean history/records, pack/unpack/compare prints, plan/add/remove issues, changesSince, records.
- `FP14.detailcraft.93`: unit-table: the 69-unit table, conversions with exact fractions, mark lookup, parse/parseTo (ft-in, DMS, slopes), format and DXF $INSUNITS.
- `FP14.detailcraft.92`: frame-design designTables report tables (assumptions, summary, clauses, service, governing member checks).
- `FP14.detailcraft.91`: frame-concrete concreteTables report tables; cleanConcrete defaults for missing/null numeric fields.
- `FP14.detailcraft.90`: app/frame plate-draw: plateGeometry, plateEdgesDeflected and plateTables for plate result views and reports.
- `FP14.detailcraft.89`: app/frame plate-bim addPlates/floorLoadCases and fem slabsAndWalls (slabs/walls meshed into plates, cleaned and converted to a FEM model).
- `FP14.detailcraft.88`: app/fem frame-dyn: response spectrum (modal combinations, base shear, scale modes) and time history (modal superposition and direct Newmark).
- `FP14.detailcraft.87`: app/fem frame-push drivers: pushoverOfFrame (bordered Newton, load pattern, curve/events/hinges) and nlTimeHistoryOfFrame (Newmark + Newton, Rayleigh damping, series/drifts/residual).
- `FP14.detailcraft.86`: app/fem frame-push core: nlSystem (hinges, releases, P-delta, gravity), newState, closest-point hinge return mapping and tangent, assemble, linSolve and fixControl.
- `FP14.detailcraft.85`: app/fem dyn-core: spectrumFn, ccqc/combine/directional, influence/csrComb, parseGroundMotion/resample/syntheticMotion, sdofStep/modalDamping/modalHistory and Newmark integration.
- `FP14.detailcraft.84`: app/fem bim (fromFrame, frameLoads, resolveAreaLoads) and frame-fem (modalOfFrame with effective modal masses and warnings, modeSolution mode result set).
- `FP14.detailcraft.83`: app/fem mixed model: beam/shell/solid build with rigid links, diaphragms, springs and releases, solveStatic/reactions, subspace modal, shellResult/solidStress/beamEnds.
- `FP14.detailcraft.82`: app/fem tet10: shapes/dMatrix, tetVolume, tetK (Stroud rule), tetM, tetStress/vonMises and faceLoad pressure.
- `FP14.detailcraft.81`: app/fem shell: shellAxes, shellK (MITC4/DKQ bending, Taylor incompatible membrane, drilling), toLocal, shellMass, rotaryLump, shellResultants and areaLoad.
- `FP14.detailcraft.80`: app/fem linalg: Coo/Csr with duplicate summing, IC(0) PCG (ic0/jacobi/none), cyclic Jacobi eigenproblem and dense solve.
- `FP14.detailcraft.79`: app/fem hinge `rectBiaxial` (exact tilted-neutral-axis plastic N/My/Mz).
- `FP14.detailcraft.78`: plate mesher (`plate-mesh.js`): meshOutline grid/transfinite/split with quality, slabPlates and wallPlates.
- `FP14.detailcraft.77`: frame-solve `combine` wrapper (linear combination of sets, plate results and rigid-floor masters via combineShell).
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
## 2026-12-14 — 0.14.0 forward-port: PartCraft

The plan and the measured gap are in `docs/forward-port-partcraft-0.14.md`; what each item leaves open is in
`docs/gaps.md` ("PartCraft against 0.14.0"). Task ids `FP14.partcraft.<n>`. The strings come from PartCraft 0.14.0's
catalog (`getcadcraft/partcraft`, tag `partcraft-v0.14.0`, Apache-2.0).

- **Lip and groove** (FP14.partcraft.114): new `cc_part::lipgroove` ports `lipgroove.js` — `LIP_MODES`, `LIP_SIDES`,
  `LIP_FITS`, `MAX_TAPER`, `MIN_WALL_LEFT`, `SIZE_KEYS`, `LIPGROOVE_BASE`, `LIPGROOVE_ICONS`, `lipgroove_defaults`,
  `lipgroove_problem` (mode, side, sizes, gap, taper, chamfer, the lip's chamfer / tip and the groove's tip),
  `cut_sizes`, `wall_beside` (the wall left inside / outside), `sizes_of`, `good_sizes`, `read_lipgroove` (one face
  with the name / at checks, the sizes, mode, the six sizes copied) and `uses_lipgroove`; `lipgroove` joins
  `part::TYPES` (47), `base_name`, `defaults` and `read_part`; checked against the JS under Node by
  `tests/asm_part_lipgroove_oracle.mjs` (9 hashes); 2 tests. Open: `lipgroove-mesh.js` and the kernel call.
- **Cutter from outline** (FP14.partcraft.113): new `cc_part::cutter` ports `cutter.js` — `CUTTER_SIDES`, `CUTTER_BASE`,
  `CUTTER_ICONS`, `cutter_default_pairs`, `field_key`, `in_poly`, `nest_of` (depth and smallest holder), `nearest_on`,
  `clean_cutter`, `cutter_problem` (side, positive sizes, bridges, edge vs wall, edge height vs height),
  `cutter_facts` (the ring, wall and exact volume of a round cutter), `read_cutter` (sizes, side, bridges with at most
  200 points, the cleared sketch set by `read_part`) and `uses_cutter`; `cutter` joins `part::TYPES` (46), `base_name`,
  `defaults`, `depends_on` and `read_part`; checked against the JS under Node by `tests/asm_part_cutter_oracle.mjs`
  (10 hashes); 2 tests. Open: `cutter-mesh.js` and the kernel call.
- **Kerf bend and deform features** (FP14.partcraft.112): new `cc_part::kerfbend` ports `kerfbend.js` — the constants,
  `kerfbend_default_pairs`, `kerfbend_problem`, `saw_numbers` (cut depth, the per-cut closing angle, cuts, zone length,
  radius, spacing, land, minimum radius, the `thin` warning and the `length_short` / `radius_small` / `too_many_cuts` /
  `skin_thick` errors), `saw_centers`, `slot_layout` (rows and staggered slots, edge margins, `tooMany`), `wrap_point`,
  `bent_triangles` (split along the zone and wrapped), `read_kerfbend` (one face, optional edge, defaults, the field
  range and problem checks) and `uses_kerfbend`; new `cc_part::deform_body` ports `deform-body.js` — `deform_defaults`,
  `deform_amount`, `deform_problem` (limits, amount ranges per kind, turn, fineness), `read_deform`, `deform_deps`,
  `uses_deform`, `deform_frame`, `DeformMap` (twist / taper / bulge / stretch / bend, symmetric, the JS developer
  errors), `deform_points`, `bend_reach`, `refine` (edge splitting at `lo` / `hi` and midpoints with parent triangles,
  `RefineErr` with the triangle count), `auto_fineness` and `face_axis_dir`; both types join `part::TYPES` (45),
  `base_name`, `defaults`, `depends_on` and the part reader; checked against the JS under Node by
  `tests/asm_part_kerfbend_deform_oracle.mjs` (24 hashes); 5 tests. Open: their mesh-kernel builders.
- **Helix and coil features** (FP14.partcraft.111): new `cc_part::helix` ports `helix.js` — the constants and defaults
  (`HELIX_TYPES` / `HELIX_BASE` / `HELIX_HANDS` / `HELIX_BY` / `HELIX_ICONS`, `helix_defaults`), `coil_ends`, the
  closed / ground end path `coil_path` (total turns, centre-line rise, `rise_at`, errors `end_pitch` / `end_turns` /
  `end_blend`), `coil_lengths`, `helix_dims`, `helix_problem`, `helix_frame`, `helix_point`, `helix_polyline`,
  `helix_length` (closed form, tapered sum, closed-end rise sum), `circle_loop`, `coil_volume` (Pappus) and
  `read_helix` / `helix_deps` / `uses_helix` / `uses_coil_ends`; both types join `part::TYPES` (43), `base_name`,
  `defaults`, `depends_on`, `file_version` (`uses_helix`) and the part reader; `readers::ref_deps_each`; checked
  against the JS under Node by `tests/asm_part_helix_oracle.mjs` (19 hashes); 4 tests. Open: `earClip` / `coilMesh` (the
  mesh kernel builder) and the kernel call.
- **Print-plate orientation and plate core** (FP14.partcraft.110): new `cc_part::asm_print_plate` ports the pure core of
  `asm-print-plate.js` — `downRot` (the shortest turn taking a face normal to −Z, the Z-up turn and the quarter turns),
  `suggestDown` (flat-face normals clustered on a 1° grid by normal and offset, the largest supporting face, else the
  thinnest bounding-box side, with `mw62.reason.flat` / `.box`), `orientMesh` (Z up, lowest point at Z 0, f32
  positions as the JS Float32Array), `boxOf`, `layPlates` (shelf packing on plates, biggest depth first, turned items,
  `tooBig`) and `meshVolumeOf` (signed tetrahedra); checked against the JS under Node by
  `tests/asm_print_plate_oracle.mjs` (5 hashes); 1 test.
- **Emboss and gear features** (FP14.partcraft.109): new `cc_part::emboss` ports `emboss.js` (`EMBOSS_MODES`,
  `EMBOSS_METHODS`, `EMBOSS_WAYS`, `HEX_COLOUR` / `hex_colour`, `emboss_problem`, `read_emboss`, `inlays_of` for Flush
  inlays, `uses_emboss`, `ref_axes`, `wrap_map` with cylinder / cone `at` / `normal` / `angle_of`, `up_flip`, `place_of`,
  `angle_gap`) and new `cc_part::gear` ports the data half of `gear.js` (`GEAR_KINDS`, `GEAR_OPS`, `GEAR_HANDS`,
  `FORM_KINDS`, `PAIR_KINDS`, `BORE_SHAPES`, `gear_fields` / `gear_fields_shown`, `USUAL_SHAFTS`, `gear_defaults`,
  `read_gear` with every kind, field range, face-coupling check, the optional 0.14 fields, `gear_deps`, `uses_gear`,
  `uses_gear_bore`, `uses_gear_more`); both types join `part::TYPES` (41), `base_name`, `defaults` and the part reader
  (emboss reads its sketch first, gear's plane face is a dependency); checked against the JS under Node by
  `tests/asm_part_emboss_gear_oracle.mjs` (13 hashes); 1 test.
- **Dome, knurl, scale face, corner relief and defeature models and readers** (FP14.partcraft.108): new
  `cc_part::dome` (`DOME_SHAPES`, `dome_problem`, `dome_profile`, `dome_share`, `read_dome`, `uses_dome`), `cc_part::knurl`
  (`KNURL_STYLES`, `knurl_problem`, `groove_count`, `read_knurl`, `uses_knurl`), `cc_part::scaleface` (`SCALEFACE_MODES`,
  `SCALEFACE_AXES`, `scaleface_problem`, `read_scaleface`, `uses_scaleface`), `cc_part::corner_relief` (`RELIEF_STYLES`,
  `RELIEF_SIDES`, `relief_problem`, `read_corner_relief`, `uses_corner_relief`, `relief_deps`, `tool_diameters`) and
  `cc_part::defeature_model` (`DEFEATURE_KINDS`, `read_defeature`, `uses_defeature`); the five types join `part::TYPES`,
  `base_name`, `defaults` and the part reader, and a corner relief's `from` is a dependency; checked against the JS under
  Node by `tests/asm_part_p9_oracle.mjs` (9 hashes); 1 test.
- **Part mate rules, standard parts and reference pictures** (FP14.partcraft.107): new `cc_part::mate_read` ports
  `mate-read.js` (`MATE_INTO`, `MATE_JOINTS`, `read_mate` — into / joint, diameter bounds, the face through
  `readers::read_plane`, angle / offset defaults, axis feature with integer index or `at`, thread — and `read_std_part`
  with family / size / length / modelled thread / clearance / check); new `cc_part::fastener_check` starts
  `fastener-check.js` (`CLASSES`, `CONDITIONS`, `SHARE`, `PROOF_OF_YIELD`, `WRENCH`, `MIN_ENGAGE_D`, `SHEAR`, `KSI`,
  `TAPS`, `default_class`, `series_of_class`, `class_data`, `stress_area`, `clean_check`); new `cc_part::refpic`
  (`MAX_PICS`, `MAX_PIC_BYTES`, `MAX_TOTAL_BYTES`, `MAX_SIDE`, `plane_frame`, `clean_pics` with dropped reasons) and
  `cc_part::refpic_file` (`uses_ref_pics`, `pics_of`, `set_pics`, `read_ref_pics`, `take_dropped`); `part::read_part`
  reads `mate`, `stdPart` and `refpics` / `refpicData`; compared with the JS under Node in 11 hashed cases
  (`tests/asm_part_mate_refpic_oracle.mjs`); 1 test.
- **Print lists complete** (FP14.partcraft.106): `cc_part::print_lists` gains the lists clean and file text, reading and
  loading/saving through storage callbacks, the choice helpers, bed fit, masses and costs, weights, bed migration and the
  list edits, completing print-lists.js; compared with the JS under Node in 16 hashed cases
  (`tests/asm_print_lists_oracle.mjs`); 1 test.
- **Print choice** (FP14.partcraft.105): new `cc_part::print_lists` starts print-lists.js with `clean_printer`,
  `clean_material`, `clean_choice` and `choice_nozzle`, read as `printChoice` by `part::read_part`; compared with the JS
  under Node in 7 hashed cases (`tests/asm_part_print_choice_oracle.mjs`); 1 test.
- **Print clearance and follow fields** (FP14.partcraft.104): `cc_part::threads` gains `good_print_clearance`, `followers`,
  `hole_followers`, `hole_made`, `made_size`, `read_hole_gap`, `sync_clearance` and `set_print_clearance`; the thread and
  hole readers keep `followClearance` and `holeGap`; `part::read_part` reads `printClearance`; compared with the JS under
  Node in 13 hashed cases (`tests/asm_part_clearance_oracle.mjs`); 1 test.
- **Sheet limits and make rules** (FP14.partcraft.103): new `cc_part::sheet_limits` and `cc_part::make_rules` complete
  sheet-limits.js and make-rules.js, read as `sheetCheck` and `makeRules` by `part::read_part`; compared with the JS under
  Node in 10 hashed cases (`tests/asm_part_sheet_rules_oracle.mjs`); 1 test.
- **Expectation checking** (FP14.partcraft.102): `cc_part::expect` gains `shown`, `describe`, `check_expects`, `failed` and
  `side_from_text`; compared with the JS under Node in 6 hashed cases (`tests/asm_expect_check_oracle.mjs`); 1 test.
- **Clean expectations** (FP14.partcraft.101): new `cc_part::expect` starts expect.js with `clean_expects` (kinds, ops,
  expression parse, tolerance, note and id rules), read as `expects` by `part::read_part`; compared with the JS under Node in
  9 hashed cases (`tests/asm_part_expects_oracle.mjs`); 1 test.
- **Code part, build when and print findings** (FP14.partcraft.100): `part::read_part` gains `codePart`, feature `buildWhen`
  and `printFindings` (with the JS height coercion and KEPT_FIELDS order); compared with the JS under Node in 4 hashed
  cases (`tests/asm_part_more_oracle.mjs`); 1 test.
- **Saved views in the part reader** (FP14.partcraft.99): `part::read_part` reads `savedViews` through `read_views` and cleans
  the hide lists with `clean_views` (body ids through `body_features`, sketch ids against the file's features); compared
  with the JS under Node in 6 hashed cases (`tests/asm_part_views_oracle.mjs`); 1 test.
- **Kept part-file settings** (FP14.partcraft.98): `part::read_part` gains `combView`, `mirrored`, `webPage`, `paramSweep`,
  `deleted` (with the ISO date parse and `toISOString` form) and `exportOnSave`; compared with the JS under Node in 7
  hashed cases (`tests/asm_part_keep_oracle.mjs`); 1 test.
- **Small part-file keys** (FP14.partcraft.97): `part::read_part` gains `fileColours`, `exportVisibleOnly`, `measureUnits` and
  `nozzle`; compared with the JS under Node in 7 hashed cases (`tests/asm_part_extra_oracle.mjs`); 1 test.
- **Notes after a rebuild and note tables** (FP14.partcraft.96): `cc_part::part_notes` gains `resolve_items`, `resolve_notes`,
  `resolve_asm_notes`, `part_notes_in`, `on_label` and `notes_csv`, completing part-notes.js; compared with the JS under Node
  in 11 hashed cases (`tests/asm_notes_resolve_oracle.mjs`); 1 test.
- **Topo-ref tables and lookup** (FP14.partcraft.95): `cc_part::topo_refs` gains `tables` (faces, edges, the vertex table),
  `ref_of`, `find`, `nearest`, `describe` and `resolve_list`, completing topo-refs.js; compared with the JS under Node in 6
  hashed cases (`tests/asm_topo_refs_oracle.mjs`); 1 test.
- **Laser controller forms** (FP14.partcraft.94): `cc_part::laser` gains the whole of laser-controllers.js (`FORMS`,
  `CONTROLLERS`, `form_of`, `is_grbl`, `s_range`, `power_word`, `top_power`, `can_do`, with `clean_lines` shared); compared
  with the JS under Node in 8 hashed cases (`tests/asm_laser_controllers_oracle.mjs`); 1 test.
- **Assembly link core** (FP14.partcraft.93): `cc_part::asm_links` gains `file_hash`, `link_of`, `is_edited`, `list_links`,
  `touch_link`, `break_link` and `seen_of` (with the link stamp); compared with the JS under Node in 10 hashed cases
  (`tests/asm_links_oracle.mjs`); 1 test.
- **Drag solve pins and path** (FP14.partcraft.92): `cc_part::asm_drag` starts `asm-drag-solve.js` with `read_pins`,
  `is_pinned`, `set_pinned` and `path_joints` (plus the drag limits); compared with the JS under Node in 5 hashed cases
  (`tests/asm_drag_pins_oracle.mjs`); 1 test.
- **Offcut stock** (FP14.partcraft.91): `cc_part::nest` starts nest.js with `flatten`, `loop_area` and `region_area`;
  `cc_part::nest_stock` starts nest-stock.js with `new_stock`, `stock_id` and `clean_stock`; `read_assembly` reads `stock`
  (out of the verbatim list) and `part::read_part` reads it before `laser`; compared with the JS under Node in 4 hashed
  cases (`tests/asm_stock_oracle.mjs`) plus a reader test; 2 tests.
- **Stack-up CSV** (FP14.partcraft.90): `cc_part::stackup` gains `csv` and `csv_vector` with the RFC 4180 cell guard,
  `f4` formatting, the CSV catalog texts, the instance-name callback and the per-direction blocks, completing stackup.js;
  compared with the JS under Node in 6 hashed cases (`tests/asm_stackup_csv_oracle.mjs`); 1 test.
- **Stack-up analysis** (FP14.partcraft.89): `cc_part::stackup` gains `normal_tail`, `analyze` (rows, shares, ranks,
  spec conformance, normal tail and ppm), `from_picks`, `from_picks3`, `directions_for`, `projected` (swing links),
  `analyze_vector`, `GDT_CHAR` / `from_gdt`, `ISO2768` / `general_tol`; compared with the JS under Node in 10 hashed cases
  (`tests/asm_stackup_analysis_oracle.mjs`); 1 test.
- **Note follow helpers** (FP14.partcraft.88): `cc_part::part_notes` gains `nearest_on` (vertex, face plane, edge circle
  or segment) and `sketch_holds` (a sketch note holds while its step and item are there); compared with the JS under Node
  in 2 hashed cases (`tests/asm_notes_follow_oracle.mjs`); 1 test.
- **Note editing helpers** (FP14.partcraft.87): `cc_part::part_notes` gains `by_id`, `add_note`, `edit_note`,
  `add_reply`, `remove_note`, `renumber`, `counts`, `state_of` and `filtered` (UTC today / now helpers included);
  compared with the JS under Node in 8 hashed cases (`tests/asm_notes_edit_oracle.mjs`); 1 test.
- **Notes and stable references** (FP14.partcraft.86): `cc_part::topo_refs` starts `topo-refs.js` with `clean_ref`,
  `kind_of_ref`, `features_of` and the limits; `cc_part::part_notes` starts `part-notes.js` with `clean_on`, `clean_notes`
  and `clean_asm_notes`; `read_assembly` reads `notes` (out of the verbatim list) and `part::read_part` reads them too;
  compared with the JS under Node in 5 hashed cases (`tests/asm_notes_oracle.mjs`); 1 test.
- **Code templates: reading and writing a code** (FP14.partcraft.85): `cc_part::code_template` gains `flat_fields`,
  `read_code`, `write_code`, `match_code` and `read_code_part` (fixed text with the flex whitespace rule, numbers with
  scale / range / step, choices longest first with backtracking, optional groups, the JS number text with decimals and
  padded digits, strict choice values, failure codes and offsets); compared with the JS under Node in 5 hashed cases
  (`tests/asm_code_template_code_oracle.mjs`); 1 test.
- **Laser model: the rest** (FP14.partcraft.84): `cc_part::laser` gains `job_for`, `s_value`, `rotary_scale`,
  `rotary_circumference`, `layer_ops`, `set_layer_ops`, `burn_order`, `move_in_order`, `settings_of`, `paste_settings`,
  `sent_state`, `turn_all_off`, `put_back` and `only_this`; compared with the JS under Node in 10 hashed cases
  (`tests/asm_laser_rest_oracle.mjs`); 1 test.
- **Part reader: code templates and laser** (FP14.partcraft.83): `part::read_part` now reads `codeTemplates` through
  `code_template::read_templates` and `laser` through `laser::clean_job` (each kept only when non-empty after cleaning);
  1 test.
- **Laser program settings** (FP14.partcraft.82): `cc_part::laser` starts `laser/laser-model.js` with `clean_job`
  (machine, zAxis, plasma, controllers, start / end lines, rotary; layers with per-mode operations, `more`, image screens,
  mask, depth; starts, tabAt, order, place, register), `new_layer`, `default_machine`, `clean_lines`, the constants and
  `DEFAULTS`; `read_assembly` reads `laser`; compared with the JS under Node in 7 hashed cases
  (`tests/asm_laser_oracle.mjs`); 1 test.
- **Code templates** (FP14.partcraft.81): `cc_part::code_template` starts `code-template.js` with `checkTemplate`
  (untrusted text or object, every refusal code, targets standard / generator / partfile, fields text / number / choice /
  group with all option checks) and `readTemplates` (up to 40, unique names); `read_assembly` reads `codeTemplates`;
  compared with the JS under Node in 4 hashed cases (`tests/asm_code_template_oracle.mjs`); 1 test.
- **View turns and part ids** (FP14.partcraft.80): `cc_part::viewcube` ports viewcube.js `basis`, `slerpView` and
  `viewAngle`, `named_views::blend_frame` ports named-views.js `blendFrame`, and the part-level feature-id, face-name and
  body-id regexes accept 16 digits as the JS does; compared with the JS under Node in 5 hashed cases
  (`tests/asm_viewcube_oracle.mjs`); 1 test.
- **Stack-ups** (FP14.partcraft.79): `cc_part::stackup` starts `stackup.js` with `read_stackups` (links, directions,
  sources, tolerances, specs, ids and defaults), `unit`, `is_vector`, `LIMITS` and `SOURCES`; `read_assembly` reads
  `stackups` and `grids` / `stackups` are no longer copied verbatim; compared with the JS under Node in 4 hashed cases
  (`tests/asm_stackups_oracle.mjs`); 1 test.
- **Grids of positions** (FP14.partcraft.78): `cc_part::asm_place::read_grids` ports `readGrids` from `asm-place.js` and
  `read_assembly` reads `grids` (out of the verbatim list); `re::feature_id16` makes the assembly, mirror and grid plane
  readers accept up to 16-digit feature ids as the JS does; compared with the JS under Node in 6 hashed cases
  (`tests/asm_grids_oracle.mjs`) and the `read_assembly` test now covers a good and a bad grid; 1 test.
- **Preserved blocks: named views, motion, traces, pins** (FP14.partcraft.77): `cc_part::named_views` ports
  `named-views.js` (view list, unique names, `goodCam`, add / rename / update / move / remove, `clean_views`, `read_views`,
  `cam_frame`), `cc_part::motion_trace_read` ports `motion-trace-read.js` (`read_traces` with `maxRef`), and
  `cc_part::asm_motion` ports `readMotionSpec`; `read_assembly` reads `savedViews`, `motion`, `traces` and `pins`
  (and no longer copies the raw `mirrors` block over its reader's result); compared with the JS under Node in 10 hashed
  cases (`tests/asm_preserved_oracle.mjs`) and a `read_assembly` test; 2 tests.
- **Mutable placement entry point** (FP14.partcraft.76): `asm::place_all_mut` walks the joints and then runs
  `asm_pattern::place_patterns`, `asm_mirror::place_mirrors` and `asm_holeset::place_hole_sets` so pattern, mirror and
  hole-set copies get their world matrices and stored places written as in the JS `placeAll`; 1 test.
- **Mirrored components** (FP14.partcraft.75): `cc_part::asm_mirror` ports `asm-mirror.js` — the symmetry plane from
  surface moments and the BVH sample test, opposite-hand and same-part mirrors, sub-assembly mirror sets, break /
  delete / drop, `world_plane`, `mirror_place`, `place_mirrors`, `sync_mirrors` and `read_mirrors`; wired into
  `asm::remove_instance` (with the remaining JS drop hooks) and `read_assembly` (mirrors read); compared with the JS under
  Node in 13 hashed cases (`tests/asm_mirror_oracle.mjs`); 1 test.
- **Component patterns** (FP14.partcraft.74): `cc_part::asm_pattern` ports `asm-pattern.js` — the linear (rows / skip),
  circular and path `pattern_matrix`, `add_pattern`, `edit_pattern`, `sync_path_patterns`, `break_pattern`,
  `delete_pattern`, `pattern_drop`, `place_patterns`, `read_patterns` and `is_copy`, plus the helper queries; wired into
  `asm::remove_instance` and `read_assembly` (patterns are read and leave the verbatim list); compared with the JS under
  Node in 19 hashed cases (`tests/asm_pattern_oracle.mjs`); 1 test.
- **Component-pattern paths** (FP14.partcraft.73): `cc_part::asm_path` ports `asm-path.js` — `curve_of` over the
  sketch's one run (lines / arcs / circles closed form, splines and conics by 64-piece Gauss quadrature with Newton,
  clamped or wrapped `at`), `world_path` (frame, world matrix, normal and world tangent), `path_choices` (sketches that
  can be a path, unused first), `fit_count` and `turn_between`; compared with the JS under Node in 9 hashed cases
  (`tests/asm_path_oracle.mjs`); 1 test.
- **Clearance distance, closest points and clash** (FP14.partcraft.72): `cc_part::asm_clash` ports
  `asm-clearance.js`'s check — the local exact `bvh.js` `BoxTree`, `closest_points`, `check_clearance` (interference
  with touching faces, solids through `cc-manifold` and `min_gap`, box-gap prefilter, sorted rows), `view_clearance`,
  `clash_points` and `csv_text`; compared with the JS under Node in 5 hashed cases (`tests/asm_clash_oracle.mjs`) and
  checked in Rust with `cc-manifold`; 1 test.
- **Simplified assembly copy** (FP14.partcraft.71): `cc_part::asm_simplify` ports `asm-simplify.js` — the 26-direction
  look (`seen_from`, depth buffer with pixel owners, `MIN_PIXELS`, extreme-face keeping), `weld` / `cancel_flaps`,
  `inner_shells` (closed hollows dropped, open meshes as given), `simplify` / `simplify_steps` with their stats,
  `box_of` and `directions`, and `joined` merging the kept solids through `cc-manifold`; compared with the JS under
  Node in 12 hashed cases (`tests/asm_simplify_oracle.mjs`), `joined` tested in Rust; 1 test.
- **The packing worker op** (FP14.partcraft.70): `cc_part::asm_pack_ops` ports `asm-pack-ops.js` — `pack_opts` and
  `op_pack_volume` (pieces `{ id, copy, positions, indices }`, the `Packer` options a worker message carries, progress
  messages `{ done, total, cell, placed }` and the answer `{ placed, notFitted, cell }`); compared with
  `worker-ops.js`'s `OPS.packVolume` under Node in 8 hashed cases (`tests/asm_pack_ops_oracle.mjs`); 1 test.
- **Assembly Parts tree rows** (FP14.partcraft.69): `cc_part::asm_tree` ports `asm-tree.js` — `family_name`, `asm_rows`
  (nested sub-assembly rows, copies folded into `family` rows, patterns and rigid groups gathered, search keeping the
  groups above with their `all` members, flipped / open rules and every group open while searching) and `reveal_flips`;
  compared with the JS under Node in 21 hashed cases (`tests/asm_tree_oracle.mjs`); 1 test.
- **Placed-part configurations** (FP14.partcraft.68): `cc_part::asm_config` ports `asm-config-read.js` (`read_entry_cfg`,
  `label_of`, `restore_saved`, `base_of`, `has_name`, `missing_configs`); `read_assembly` cleans each part's `cfg`,
  restores the saved part when the configuration name is gone, keeps `handedOf` only for a mirrored part and orders
  `box` / `cfg` / `link` / `handedOf` as the JS does; compared with the JS under Node in 8 hashed cases
  (`tests/asm_config_oracle.mjs`); 1 test.
- **Joint rest positions** (FP14.partcraft.67): `cc_part::asm_rest` ports `assembly.js`'s rest helpers (`rest_of`,
  `rest_problem`, `read_rest` / `read_rest_safe`, `rest_problems`, `away_from_rest`) and `asm-rest.js` (`rest_targets`,
  `drag_returns`, `apply_targets`, `away_count`); `read_assembly` keeps a joint's `rest` / `restReturn` only when the
  shape-only reader accepts them; compared with the JS under Node in 16 hashed cases (`tests/asm_rest_oracle.mjs`); 1 test.
- **What makes an assembly slow** (FP14.partcraft.66): `cc_part::asm_slow` ports `asm-slow.js` — the build-time and
  triangle report over an assembly (`tris_of`, `slow_report`: per-part rows with shares, heavy rows, totals, and the
  advice rules many-tris-many-copies / slow-build / detail-in-copies / loose-copies / joints-open / lightweight-off /
  nothing), the plain text `table` and `csv` with the dash and percent formatting; compared with the JS under Node in
  10 hashed cases (`tests/asm_slow_oracle.mjs`); 1 test.
- **Hole sets: the light half** (FP14.partcraft.65): `cc_part::asm_holeset` ports `asm-holeset-read.js` — `hole_set_of`,
  `forget_hole_set`, `hole_set_drop` (the host takes its screws, a screw removed alone leaves the set, a repeated part's
  source takes its copies), `place_hole_sets`, `read_opts` and `read_hole_sets` (ids, seed, holes / face, off, opts,
  items up to 8 each, `repeat` sources, the `hs` marks); `read_assembly` reads `holeSets` and it left the verbatim list,
  `remove_instance` drops the set's other copies recursively and `place_all` places the set copies after the joint
  walk; checked against the JS under Node by `tests/asm_holeset_oracle.mjs` (10 hashes); 2 tests.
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
The features under "0.16.0 forward-port" are ported in the same way from **CadCraft 0.16.0** — the same repository, tag
`cadcraft-v0.16.0` (published 2026-12-22), Apache-2.0. The strings that release added are in
`assets/lang/cadcraft/0.16.0/en.json` (see `ASSETS.md`).

The features under "0.15.0 forward-port" are ported in the same way from **CadCraft 0.15.0** — the same repository, tag
`cadcraft-v0.15.0` (published 2026-12-16), Apache-2.0. The strings that release added are in
`assets/lang/cadcraft/0.15.0/en.json` (see `ASSETS.md`).

The rest of the port follows CadCraft 0.5 (the build this fork started from), and the applications, names and marks are
CadCraft's own. Third-party code and assets are listed in `THIRD_PARTY.md` and `ASSETS.md` respectively.

## 2026-12-22 — 0.16.0 forward-port

Chosen parts of CadCraft 0.16.0. The plan and what is left for later: `docs/forward-port-0.16.0.md`; open items:
`docs/gaps.md`, "Against 0.16.0". The version is 0.16.0 (`FP16.90`).

- `FP16.10` LEADER (LEAD): a leader with its arrowhead, bends and note; Format (arrow or none, straight or spline); leaders
  draw dot and open arrowheads and curves.
- `FP16.11` ATTOUT and ATTIN write block attribute values to a text file (tab or comma) and read them back by handle, one
  undo step each.
- `FP16.12` MLEADERSTYLE (MLS) lists the multileader styles with the current one and how many multileaders use each.
- `FP16.20` UCSICON (ON, OFF, Origin, Noorigin, Selectable) and UCSMAN; the saved coordinate systems of UCS Named and the
  manager go through one set of functions.
- `FP16.21` the snap list Tab steps through: every candidate at the pointer, one per kind and place, best first.
- `FP16.22` NEWTEMPLATE keeps a drawing as the template every new drawing starts from.
- `FP16.30` DIMREBUILD finds angular dimensions and rebuilds them with the same digits.
- `FP16.31` PBTABLE (SIZETABLE, LOOKUPTABLE) edits the size tables of parametric blocks.
- `FP16.32` Block matching can match copies that differ only in a plain text; a pattern anchored on a text is found.
- `FP16.1` the 665 strings 0.16.0 adds and the 9 it changes.

## 2026-12-16 — 0.15.0 forward-port

Chosen parts of CadCraft 0.15.0. The plan and what is left for later: `docs/forward-port-0.15.0.md`; open items:
`docs/gaps.md`, "Against 0.15.0". The version is 0.15.0 (`FP15.90`).

- `FP15.10` LAYMCH (MOVETOLAYER) moves the selected objects to a layer named, picked or newly made; COPYTOLAYER copies
  them there in place.
- `FP15.11` LAYDUP (DUPLICATELAYER) duplicates a layer with its settings and objects.
- `FP15.12` CHPROP and CHANGE set color, layer, linetype, scale, lineweight, thickness and transparency at the command
  line.
- `FP15.13` MOCORO moves, copies, rotates and scales the same objects in one command.
- `FP15.20`, `FP15.23` US survey feet as a drawing unit, kept in DWG and DXF; insert, attach and paste convert between
  feet, survey feet and metric, and a pasted copy keeps its real size between drawings of different units.
- `FP15.21` SCRIPT runs a command script (.scr) on the drawing; one Undo takes it all back.
- `FP15.22` BESTFIT (BFIT) moves a drawing onto surveyed points over any number of point pairs and shows each pair's
  error.
- `FP15.30` QR codes keep the two timing squares beside the corner marks.
- `FP15.31` Counts of a mixed selection read "2 lines".
- `FP15.32` A dropped .pgp file that is a plain list of short names and commands is read as aliases.
- `FP15.40` SCRIPT asks for its file in Studio and in the SerenityOS window; a .scr dropped on a drawing in Studio runs.
- `FP15.41` A script or a command is one undo step, and U inside a command works, when the undo list is full.
- `FP15.42` A long script, or a LISP expression typed over many lines, no longer freezes the app.
- `FP15.43` U and UNDO inside a script take back only what the script did.
- `FP15.1` the 704 strings 0.15.0 adds.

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
