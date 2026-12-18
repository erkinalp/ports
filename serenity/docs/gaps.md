# Gaps against CadCraft 0.5, 0.12.1, 0.14.0 and 0.14.2

> **Cross-app test note (from BimCraft, 2026-12-15):** the shell's locale is `tr_TR.UTF-8` after the host restart, and
> four translation-dependent BimCraft tests fail under it (`draw::tr`, `draw::place`, `draw::job`, `libitem`); with
> `LANG=C LC_ALL=C` all pass. Run the suites (and the integration runner) with `LANG=C LC_ALL=C`, or make the catalog
> expectations locale-independent.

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
  Open: the image parts of `match.js` (`to_ink`, `crop`, `rotate`, `blur`, `trim`, `template_problem`, `integrals`,
  `find_symbol`), `legend.js`'s `strip_rules`/`read_legend`/`search_sheet` and `distinct_turns`, `run_count_all` (the
  async run), the review panel, `learn*.js`.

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
  Open: the Prices panel, Use last / Use typical / Price unpriced from memory, Learn from a past takeoff (`learn.js`),
  the project-file storage and the commands.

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
