# Changelog

This repository is the Rust port of CadCraft: the same applications, the same file formats, the same words, for the
desktop, the browser and SerenityOS. Entries below follow the milestones in `ROADMAP.md`; the reference for every
behaviour is the CadCraft JavaScript application this port derives from.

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
