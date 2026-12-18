# Changelog

This repository is the Rust port of CadCraft: the same applications, the same file formats, the same words, for the
desktop, the browser and SerenityOS. Entries below follow the milestones in `ROADMAP.md`; the reference for every
behaviour is the CadCraft JavaScript application this port derives from.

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
