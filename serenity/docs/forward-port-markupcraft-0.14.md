# Forward-porting MarkupCraft to 0.14.0

Status: started 2026-12-14. The Rust app is complete at 0.5 (`docs/gaps.md` item 7); this plan brings it
to the JavaScript MarkupCraft 0.14.0 (tag `markupcraft-v0.14.0` in `getcadcraft/markupcraft`).
The measured delta is in [`other-apps-vs-js.md`](other-apps-vs-js.md): 46 → 172 code files
(0.5 → 0.14.0), +23 English help topics. The JavaScript release notes are in the reference checkout's
`app/help/whats-new.md` (0.12.1) and `whats-new-0-7.md`, `whats-new-0-9.md` (0.8–0.9),
`whats-new-0-10.md`, `whats-new-0-11.md`, `whats-new-0-12.md`.

Reference checkout: `/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/markupcraft`
(0.14.0 working tree; `markupcraft-v0.12.1` and `v0.5.0` tags present for diffs). The JS tests are
`tests/bin/test-markupcraft*.mjs` (run with `node devshell/test.mjs --only <file>`).

The 0.12.1 → 0.14.0 hop for this app is mostly refactoring plus `split-view`; its feature work is
the 0.5 → 0.12.1 hop (194 new app modules, 24,056 added lines excluding the help translations).
The slices follow the release notes, one commit each:

| # | Slice | JS modules | State |
|---|---|---|---|
| M.1 | **Field records, model and file** (0.7) — RFIs, submittals, daily logs: cleaning, numbering, filtering, overdue, merge of two copies, CSV rows and BCF topics, `/MarkupCraftRecords` in the Info entry, store ops with undo | `records.js`, `model.js` (`records`, `setRecord`, `loadRecords`, `liveRecords`, `dropSheets`) | landed 2026-12-14 (FP14.markupcraft.1): `records.rs`, `Store` ops, Info pack/unpack, PDF view load/save, 121 catalog strings, 9 tests. Open: the Field tab UI (M.2) |
| M.2 | **Field records UI** — Field tab, pins, list and filters, add/edit/answer/delete, CSV export, Merge | `field-ui.js` | landed in part 2026-12-14 (FP14.markupcraft.2): the Field tab (filters, count, list, detail form, thread, attachments by name, status, remove), pins on the sheet (drawn, hit-tested with Select, placed with the next click), CSV export, Merge through the host picker, `markup.record` commands. Open: BCF export of records (`bcf.js` record topics; the Rust `build_bcf` is markups-only), the remove confirmation, the file picker for attachment names, the author prompt |
| M.3 | **Tasks and the sidecar** (0.8) — a markup that is a task, `cleanTask`/`isTask`, the `.markups.json` sidecar build/read/apply | `tasks.js`, `sidecar.js`, `model.js` task fields | landed in part 2026-12-15 (FP14.markupcraft.5): `tasks.rs` — the pure model (clean_assignee, clean_element_state, clean_link, clean_task, clip_segments, region_snapshot, compare_region, compare_element, is_task, is_overdue, today), 2 tests with the JS module as oracle. landed further in FP14.markupcraft.6: the store operations (set_task, clear_task, adopt_baselines, close_changed, check_tasks with the baseline/gone/missing cases), the task rows (task_row, filter_tasks, task_csv_row); the task travels in the markup's extra map and round-trips through the JSON. The engine of M.3 is complete with FP14.markupcraft.7: `sidecar.rs` — build_sidecar, sidecar_text (one property per line, number lists on one line, saved last), read_sidecar (the refusals: json/format/other/version/newer/size; the rule worked out again; bad ids dropped), apply_sidecar (added/updated/kept/orphans, the thread gains what it lacks, newer side wins, one undo step; no markup made or moved), last_activity. Open: the Tasks tab UI, the task tools/commands (`tasks_set`, `tasks_check`, `tasks_list`), `markup.sidecar` save/open commands |
| M.4 | **Tasks UI and Check now** — Tasks tab, assignment, due days, states, `Check now` against a newer sheet | `tasks-ui.js`, `act-ui.js`, `compare.js` changes | planned |
| M.5 | **Notes, pasteboard, private notes** (0.9) — notes not printed, pasted/snapshot notes, passphrase-encrypted private notes, clean copy; `/MarkupCraftNotes` catalog stream | `notes-ui.js`, `private-notes.js`, `spaces-ui.js`, `content-clip.js`, `pdf-write.js` / `pdf-read.js` | planned |
| M.6 | **Batch links** (0.9) — sheet list from title blocks, callouts found, link in one undo step | `batchlink.js`, `links-ui.js` | planned |
| M.7 | **Arc tool, ten methods** (0.9) — arc methods box, typed/clicked angle/length/radius/direction | `arc-tool.js`, `arcs/arcs.js`, `arc-draw-ui.js` | planned |
| M.8 | **Issues, revisions, drawing changelog** (0.10) — revision clouds, changelog of drawing changes | `issues-markup.js`, `issuelog/*`, `changes.js`, `redline.js` | planned |
| M.9 | **Page sizes and paper names** (0.11) — size in mm or inches, A/B/C, ANSI, ARCH names, list by size | `pagesize.js`, `pages-ui.js` | landed in part 2026-12-14 (FP14.markupcraft.3/.4): the model `pagesize.rs` with its 3 tests; the Properties Paper (name, orientation) and Size (mm and inches; nearest named size when custom) rows; the Sheets list's size line and the "By size" grouping (biggest group first, odd groups marked). Open: the Pages dialog label, the summary workbook/report columns |
| M.10 | **PDF form fields** (0.11) — filled fields shown and edited, new fields added | `forms.js`, `form-ui.js`, PDF reader/writer | planned |
| M.11 | **My objects** (0.12) — the Library objects the user keeps, Stamp it | `myobjects/my-objects.js`, `chevron`... | planned |
| M.12 | **Live: follow, presence, classroom** (0.8–0.9) — follow a reviewer, the people list, class view | `live-follow.js`, `live-presence.js`, `live-classroom.js`, `live-ui.js` | planned |
| M.13 | **Shared 0.12.1 shell pieces** — unit lists (`unit-prefs/settings/table`), workspace, viewports, undo hook/report, shell mount, wheel pad, pointer/keys/tools/settings UI, util | `unit-*.js`, `workspace-markupcraft.js`, `viewports-markupcraft.js`, `undo-*.js`, `shell-mount*.js`, `wheel-pad.js`, `pointer-ui.js`, `keys-ui.js`, `tools-ui.js`, `settings-panel-ui.js`, `util.js` | planned |
| M.14 | **Records, history, bundle, report, tables, sidecar shells, review links, redlines, permits, OCR, voice, pen/stroke clean, progress marks, addon worker, changes** — progress marks landed 2026-12-15 (FP14.markupcraft.8): `progress.rs` (progress_from_json, progress_line, progress_notes); permits landed (FP14.markupcraft.9): `permit.rs` (parse_csv, comments_from_csv, permit_notes); voice notes and decisions landed (FP14.markupcraft.10): `voice.rs` (base_mime, clean_voice, clean_decision, recording_budget, voice_from_bytes, pinned, pin_row, add_decision); review links landed (FP14.markupcraft.11): `review_link.rs` (build_pack, plan_sheets, comment_notes); the drawing changes list landed (FP14.markupcraft.12): `changes.rs` (where_on, size_words, diff_text, describe_changes, changes_lines, changes_text, changes_csv_rows); redline to revision landed (FP14.markupcraft.13): `redline.rs` (build_redline, redline_file_name, clean_answers, apply_answers); 2 tests each with the JS module as oracle | `records.js`, `history/*`, `bundle/*`, `report/*`, `tables/*`, `permit.js`, `review-link.js`, `redline.js`, `ocr*.js`, `voice.js`, `pen-clean.js`, `stroke-clean.js`, `progress-marks.js`, `changes.js`, `addon-job-worker.js` | planned |
| M.15 | **0.14.0 changes** — `split-view`, the 0.14 module changes, catalogs | the 0.12.1 → 0.14.0 diff | planned |

Every slice: port the JS tests under `tests/bin/` first, implement the model/commands/UI, add the
catalog keys (`assets/lang/markupcraft/0.12.1/en.json` and `0.14.0/en.json`, es-MX too), update
`docs/gaps.md`, `ROADMAP.md` and `CHANGELOG.md`, and commit as `FP14.markupcraft.<n>`.
