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

- **M.14 (in part), site progress marks (0.8 EG.39).** `cc_markup::progress` is `progress-marks.js`: `progress_from_json`
  (the array itself, `{ progress }` or CivilCraft's `state.progress`; of the first 400 entries a row needs a YYYY-MM-DD
  date and a finite pct, else it counts in `bad`; the volumes clamp to 0 unless finite and >= 0, pct to 0..100, within
  < 2; newest first), `progress_line` (the words: pct to 1 decimal under 10 else whole, the cut/fill/over-dug/
  over-filled/stockpile/dig/within parts, volumes rounded with thousands separators and " m³"; `words` overrides the
  English labels), `progress_notes` (one `note` field per survey down the left margin: x = view x0 + 24, y = y1 − 24 −
  i·step; subject `words.subject` or "Site progress"; status Open when over-cut, over-filled or stockpile > 0.5 else
  Accepted). Two tests (`tests/progress.rs`) pinned against the JS module run under node (FP14.markupcraft.8).
- **M.14 (in part), permit review comments (0.8 round 3).** `cc_markup::permit` is `permit.js`: `parse_csv` (RFC 4180 with
  quotes, doubled quotes and line breaks inside quotes; a leading `'` before `=`, `+`, `-` or `@` dropped as the formula
  guard), `comments_from_csv` (the header names kind, where, rule, clause, required, found, source, comment and "what to
  do" as columns; kind must be fail/heads-up/question/problem and the comment non-empty, else the row counts in `bad`;
  at most 2000 rows; the sizes each field keeps) and `permit_notes` (one note per comment down the left margin: head
  "Kind: rule or where", the comment, and the citation "(clause, needs X, found Y, where)" in the text; the fix goes in
  the note's comment; the page's words override the English labels; Open). Two tests (`tests/permit.rs`) pinned against
  the JS module run under node (FP14.markupcraft.9).
- **M.14 (in part), voice notes and decisions (0.8 EG.66).** `cc_markup::voice` is `voice.js`: `base_mime` (the MIME
  without its codec, only the four kept types), `clean_voice` (mime/data/dur bounded: base64 only, at most 700,000
  chars, dur > 0 rounded to 0.1 up to 120 s; by and the `at` ISO fallback), `clean_decision` (words required, state
  Decided/Superseded, a valid supersededBy or empty), `recording_budget` (120 s for the 24 kbit/s default),
  `voice_from_bytes` (the bytes to base64, the same cleaning, the refusal sentence), `pinned` (voice or decision
  markups, newest modified first), `pin_row` (never the audio, transcript null, the decision in full) and
  `add_decision` (a note with subject Decision, author, the decision extra, the green colour overridable, an earlier
  decision superseded, one undo step). Two tests (`tests/voice.rs`) pinned against the JS module run under node
  (FP14.markupcraft.10).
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
  (FP14.markupcraft.12). Open: the comparison UI that feeds it, the shared issuelog (M.8).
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
  JS module run under node (FP14.markupcraft.13). Open: the redline export/import commands and panel, the shared
  issuelog (M.8).
- **M.14 (in part), HAZOP marks (0.8 CH.14).** `cc_markup::hazop` is `hazop-marks.js`: `markers_from_json` (the CadCraft
  P&ID add-on's `cadcraft-hazop-markers` version 1 file: format/version/nodes checked, up to 500 nodes, each box four
  finite numbers with x1 > x0 and y1 > y0 and a name; equipment/lines up to 60 strings of 40 characters; the sheet name
  and the bad count; a wrong file gives no nodes) and `hazop_markers` (a rectangle field per node: mm × 72/25.4 (× scale
  when the sheet was printed at another scale) from the lower left of the view, clamped to the view; nodes whose box
  falls outside are counted; the text "HAZOP node <id>: <name>. equipment … lines …", subject HAZOP, Open; the page's
  words override). One test (`tests/hazop.rs`) pinned against the JS module run under node (FP14.markupcraft.14).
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
  ellipse_points, shape_box, overlay_pixels, pixels_for, fit_two_points, turned_size; 9 node-oracle tests. Open:
  areacopy-ui.js and clipboard-ui.js wiring.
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
